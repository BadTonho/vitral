//! Turns a scene into the per-instance data the shader reads. No GPU code.

#[cfg(feature = "svg")]
use crate::svg::Svg;
use crate::{
    atlas::{ATLAS_SIZE, AtlasKind, GlyphAtlas, Lookup},
    canvas::CanvasDrawing,
    scene::{Primitive, Scene},
    surface::GpuSurface,
};
use vitral_core::{Bitmap, Color, Corners, ImageFilter, Point, Rect, Size};
use vitral_text::TextSystem;

/// What the shader draws for an instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum Kind {
    Box = 0,
    Shadow = 1,
    MaskGlyph = 2,
    ColorGlyph = 3,
    /// A line through three points: `shape` holds the first two, `radii` starts with the
    /// third.
    Stroke = 4,
    /// Part of an image: `uv` covers the drawn area, and the shadow sigma holds the mip
    /// level.
    Image = 5,
    /// A translucent surface: samples the blurred copy of what is behind it, with the
    /// color as a tint over it.
    Backdrop = 6,
}

/// Which texture a batch binds at `@group(1)`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum BatchTexture {
    Bitmap {
        bitmap: Bitmap,
        filter: ImageFilter,
    },
    #[cfg(feature = "svg")]
    Svg {
        svg: Svg,
        width: u32,
        height: u32,
    },
    Canvas {
        drawing: CanvasDrawing,
        width: u32,
        height: u32,
    },
    Surface {
        surface_id: u64,
    },
}

/// An application-owned `wgpu` surface waiting to be rendered into its offscreen texture.
#[derive(Clone, Debug)]
pub(crate) struct SurfaceJob {
    pub surface: GpuSurface,
    pub physical_size: [u32; 2],
    pub logical_size: Size,
    pub scale: f32,
}

impl PartialEq for SurfaceJob {
    fn eq(&self, other: &Self) -> bool {
        self.surface == other.surface
            && self.physical_size == other.physical_size
            && self.logical_size == other.logical_size
            && self.scale == other.scale
    }
}

/// A run of instances drawn together: those that sample the same texture, or none.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Batch {
    pub texture: Option<BatchTexture>,
    /// The blur this batch starts with: it needs what was drawn before it.
    pub backdrop: Option<usize>,
    pub instances: std::ops::Range<u32>,
}

/// One drawn rectangle. Every field is four floats, in physical pixels.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Instance {
    /// The area covered: x, y, width, height.
    pub area: [f32; 4],
    /// The box whose distance field is evaluated: x, y, width, height.
    pub shape: [f32; 4],
    /// Corner radii: top left, top right, bottom right, bottom left.
    pub radii: [f32; 4],
    /// Fill, glyph or shadow color (straight alpha).
    pub color: [f32; 4],
    pub border_color: [f32; 4],
    /// Atlas texture coordinates: left, top, right, bottom.
    pub uv: [f32; 4],
    /// Clip rectangle: left, top, right, bottom.
    pub clip: [f32; 4],
    /// Kind, border or stroke width, shadow sigma or image mip level, opacity.
    pub params: [f32; 4],
}

/// A clip that never cuts anything.
const NO_CLIP: [f32; 4] = [-1.0e9, -1.0e9, 1.0e9, 1.0e9];

/// How far boxes are drawn past their edges, so the antialiased edge is not cut off.
const EDGE_MARGIN: f32 = 1.0;

fn scaled(rect: Rect, scale: f32) -> Rect {
    Rect::new(
        rect.origin.x * scale,
        rect.origin.y * scale,
        rect.size.width * scale,
        rect.size.height * scale,
    )
}

fn xywh(rect: Rect) -> [f32; 4] {
    [
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
    ]
}

fn radii(corners: Corners) -> [f32; 4] {
    [
        corners.top_left,
        corners.top_right,
        corners.bottom_right,
        corners.bottom_left,
    ]
}

fn rgba(color: Color) -> [f32; 4] {
    [color.r, color.g, color.b, color.a]
}

/// The result of converting a scene.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Built {
    /// Glyphs left out because the atlas ran out of room.
    pub missing_glyphs: usize,
    /// The instances in painting order, split where the texture they sample changes.
    pub batches: Vec<Batch>,
    /// The translucent surfaces, in painting order.
    pub backdrops: Vec<BackdropJob>,
    /// Application-owned `wgpu` surfaces to render before compositing.
    pub surfaces: Vec<SurfaceJob>,
}

/// A translucent surface waiting for its blur to be planned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BackdropJob {
    /// Its instance, whose texture coordinates the plan decides.
    pub instance: usize,
    /// The surface: x, y, width, height in physical pixels.
    pub shape: [f32; 4],
    pub clip: [f32; 4],
    /// The Gaussian's standard deviation in physical pixels.
    pub sigma: f32,
}

/// Appends the instances for `scene` drawn at `scale` to `out`, placing glyphs in `atlas`.
pub(crate) fn build(
    scene: &Scene,
    scale: f32,
    text: &mut TextSystem,
    atlas: &mut GlyphAtlas,
    out: &mut Vec<Instance>,
) -> Built {
    let mut built = Built::default();
    for item in scene.items() {
        let clip = item.clip.map_or(NO_CLIP, |clip| {
            let clip = scaled(clip, scale);
            [
                clip.origin.x,
                clip.origin.y,
                clip.origin.x + clip.size.width,
                clip.origin.y + clip.size.height,
            ]
        });
        let first = out.len() as u32;
        let mut texture = None;
        let mut backdrop = None;
        match &item.primitive {
            Primitive::Backdrop {
                rect,
                corners,
                blur,
                tint,
            } => {
                let shape = scaled(*rect, scale);
                backdrop = Some(built.backdrops.len());
                built.backdrops.push(BackdropJob {
                    instance: out.len(),
                    shape: xywh(shape),
                    clip,
                    // As for shadows, the radius spans two standard deviations.
                    sigma: blur * scale / 2.0,
                });
                out.push(Instance {
                    area: xywh(shape.expanded(EDGE_MARGIN)),
                    shape: xywh(shape),
                    radii: radii(
                        corners
                            .scaled(scale)
                            .clamped(shape.size.width, shape.size.height),
                    ),
                    color: rgba(*tint),
                    border_color: [0.0; 4],
                    uv: [0.0; 4],
                    clip,
                    params: [Kind::Backdrop as u32 as f32, 0.0, 0.0, 0.0],
                });
            }
            Primitive::Image {
                rect,
                corners,
                bitmap,
                source,
                filter,
                tint,
            } => {
                let shape = scaled(*rect, scale);
                if shape.size.is_empty() {
                    continue;
                }
                let area = shape.expanded(EDGE_MARGIN);
                // The same mapping over the larger area, so the edges stay in place.
                let per_x = source.size.width / shape.size.width;
                let per_y = source.size.height / shape.size.height;
                let uv = [
                    source.origin.x - EDGE_MARGIN * per_x,
                    source.origin.y - EDGE_MARGIN * per_y,
                    source.right() + EDGE_MARGIN * per_x,
                    source.bottom() + EDGE_MARGIN * per_y,
                ];
                // How many image pixels fall on each screen pixel picks the smaller copy.
                let level = match filter {
                    ImageFilter::Linear => {
                        let texels =
                            (per_x * bitmap.width() as f32).max(per_y * bitmap.height() as f32);
                        texels.max(1.0).log2()
                    }
                    ImageFilter::Nearest => 0.0,
                };
                texture = Some(BatchTexture::Bitmap {
                    bitmap: bitmap.clone(),
                    filter: *filter,
                });
                out.push(Instance {
                    area: xywh(area),
                    shape: xywh(shape),
                    radii: radii(
                        corners
                            .scaled(scale)
                            .clamped(shape.size.width, shape.size.height),
                    ),
                    color: rgba(*tint),
                    border_color: [0.0; 4],
                    uv,
                    clip,
                    params: [Kind::Image as u32 as f32, 0.0, level, 0.0],
                });
            }
            #[cfg(feature = "svg")]
            Primitive::Svg {
                rect,
                corners,
                svg,
                source,
                tint,
            } => {
                let shape = scaled(*rect, scale);
                if shape.size.is_empty() || source.size.is_empty() {
                    continue;
                }
                let area = shape.expanded(EDGE_MARGIN);
                let per_x = source.size.width / shape.size.width;
                let per_y = source.size.height / shape.size.height;
                let uv = [
                    source.origin.x - EDGE_MARGIN * per_x,
                    source.origin.y - EDGE_MARGIN * per_y,
                    source.right() + EDGE_MARGIN * per_x,
                    source.bottom() + EDGE_MARGIN * per_y,
                ];
                let width = (shape.size.width / source.size.width)
                    .ceil()
                    .clamp(1.0, 4096.0) as u32;
                let height = (shape.size.height / source.size.height)
                    .ceil()
                    .clamp(1.0, 4096.0) as u32;
                texture = Some(BatchTexture::Svg {
                    svg: svg.clone(),
                    width,
                    height,
                });
                out.push(Instance {
                    area: xywh(area),
                    shape: xywh(shape),
                    radii: radii(
                        corners
                            .scaled(scale)
                            .clamped(shape.size.width, shape.size.height),
                    ),
                    color: rgba(*tint),
                    border_color: [0.0; 4],
                    uv,
                    clip,
                    params: [Kind::Image as u32 as f32, 0.0, 0.0, 0.0],
                });
            }
            Primitive::Canvas {
                rect,
                corners,
                drawing,
            } => {
                let shape = scaled(*rect, scale);
                if shape.size.is_empty() {
                    continue;
                }
                let area = shape.expanded(EDGE_MARGIN);
                let per_x = 1.0 / shape.size.width;
                let per_y = 1.0 / shape.size.height;
                let uv = [
                    -EDGE_MARGIN * per_x,
                    -EDGE_MARGIN * per_y,
                    1.0 + EDGE_MARGIN * per_x,
                    1.0 + EDGE_MARGIN * per_y,
                ];
                let width = shape.size.width.ceil().clamp(1.0, 4096.0) as u32;
                let height = shape.size.height.ceil().clamp(1.0, 4096.0) as u32;
                texture = Some(BatchTexture::Canvas {
                    drawing: drawing.clone(),
                    width,
                    height,
                });
                out.push(Instance {
                    area: xywh(area),
                    shape: xywh(shape),
                    radii: radii(
                        corners
                            .scaled(scale)
                            .clamped(shape.size.width, shape.size.height),
                    ),
                    color: rgba(Color::WHITE),
                    border_color: [0.0; 4],
                    uv,
                    clip,
                    params: [Kind::Image as u32 as f32, 0.0, 0.0, 0.0],
                });
            }
            Primitive::Surface {
                rect,
                corners,
                surface,
            } => {
                let shape = scaled(*rect, scale);
                if shape.size.is_empty() {
                    continue;
                }
                let area = shape.expanded(EDGE_MARGIN);
                let per_x = 1.0 / shape.size.width;
                let per_y = 1.0 / shape.size.height;
                let uv = [
                    -EDGE_MARGIN * per_x,
                    -EDGE_MARGIN * per_y,
                    1.0 + EDGE_MARGIN * per_x,
                    1.0 + EDGE_MARGIN * per_y,
                ];
                let width = shape.size.width.ceil().clamp(1.0, 8192.0) as u32;
                let height = shape.size.height.ceil().clamp(1.0, 8192.0) as u32;
                let surface_id = surface.id();
                built.surfaces.push(SurfaceJob {
                    surface: surface.clone(),
                    physical_size: [width, height],
                    logical_size: rect.size,
                    scale,
                });
                texture = Some(BatchTexture::Surface { surface_id });
                out.push(Instance {
                    area: xywh(area),
                    shape: xywh(shape),
                    radii: radii(
                        corners
                            .scaled(scale)
                            .clamped(shape.size.width, shape.size.height),
                    ),
                    color: rgba(Color::WHITE),
                    border_color: [0.0; 4],
                    uv,
                    clip,
                    params: [Kind::Image as u32 as f32, 0.0, 0.0, 0.0],
                });
            }
            Primitive::Box { rect, paint } => {
                let shape = scaled(*rect, scale);
                let corners = paint
                    .corners
                    .scaled(scale)
                    .clamped(shape.size.width, shape.size.height);
                let border = if paint.border.is_visible() {
                    paint.border.width * scale
                } else {
                    0.0
                };
                out.push(Instance {
                    area: xywh(shape.expanded(EDGE_MARGIN)),
                    shape: xywh(shape),
                    radii: radii(corners),
                    color: rgba(paint.background),
                    border_color: rgba(paint.border.color),
                    uv: [0.0; 4],
                    clip,
                    params: [Kind::Box as u32 as f32, border, 0.0, 0.0],
                });
            }
            Primitive::Shadow {
                rect,
                corners,
                shadow,
                hollow,
            } => {
                let spread = shadow.spread * scale;
                let shape = scaled(rect.translated(shadow.offset), scale).expanded(spread);
                let grown = Corners {
                    top_left: corners.top_left * scale + spread,
                    top_right: corners.top_right * scale + spread,
                    bottom_right: corners.bottom_right * scale + spread,
                    bottom_left: corners.bottom_left * scale + spread,
                };
                let blur = shadow.blur.max(0.0) * scale;
                out.push(Instance {
                    area: xywh(shape.expanded(blur * 1.5 + EDGE_MARGIN)),
                    shape: xywh(shape),
                    radii: radii(grown.clamped(shape.size.width, shape.size.height)),
                    color: rgba(shadow.color),
                    // For a hollow shadow, the box left out of it; its corners are
                    // taken to be the shadow's.
                    border_color: if *hollow {
                        xywh(scaled(*rect, scale))
                    } else {
                        [0.0; 4]
                    },
                    uv: [0.0; 4],
                    clip,
                    // The blur is the distance over which the shadow fades; a Gaussian
                    // covers it with two standard deviations.
                    params: [
                        Kind::Shadow as u32 as f32,
                        f32::from(u8::from(*hollow)),
                        blur / 2.0,
                        0.0,
                    ],
                });
            }
            Primitive::Stroke {
                points,
                width,
                color,
            } => {
                let width = width * scale;
                let [a, b, c] = points.map(|point| Point::new(point.x * scale, point.y * scale));
                let reach = width / 2.0 + EDGE_MARGIN;
                let left = a.x.min(b.x).min(c.x) - reach;
                let top = a.y.min(b.y).min(c.y) - reach;
                let right = a.x.max(b.x).max(c.x) + reach;
                let bottom = a.y.max(b.y).max(c.y) + reach;
                out.push(Instance {
                    area: [left, top, right - left, bottom - top],
                    shape: [a.x, a.y, b.x, b.y],
                    radii: [c.x, c.y, 0.0, 0.0],
                    color: rgba(*color),
                    border_color: [0.0; 4],
                    uv: [0.0; 4],
                    clip,
                    params: [Kind::Stroke as u32 as f32, width, 0.0, 0.0],
                });
            }
            Primitive::Text {
                layout,
                origin,
                color,
            } => {
                for glyph in layout.glyphs(*origin, scale) {
                    let found = match atlas.lookup(glyph.key, || text.rasterize(glyph.key)) {
                        Lookup::Found(found) => found,
                        Lookup::Empty => continue,
                        Lookup::Full => {
                            built.missing_glyphs += 1;
                            continue;
                        }
                    };
                    let slot = found.slot;
                    let x = (glyph.x + found.left) as f32;
                    let y = (glyph.y - found.top) as f32;
                    let size = ATLAS_SIZE as f32;
                    let kind = match found.kind {
                        AtlasKind::Mask => Kind::MaskGlyph,
                        AtlasKind::Color => Kind::ColorGlyph,
                    };
                    out.push(Instance {
                        area: [x, y, slot.width as f32, slot.height as f32],
                        shape: [0.0; 4],
                        radii: [0.0; 4],
                        color: rgba(*color),
                        border_color: [0.0; 4],
                        uv: [
                            slot.x as f32 / size,
                            slot.y as f32 / size,
                            (slot.x + slot.width) as f32 / size,
                            (slot.y + slot.height) as f32 / size,
                        ],
                        clip,
                        params: [kind as u32 as f32, 0.0, 0.0, 0.0],
                    });
                }
            }
        }
        for instance in &mut out[first as usize..] {
            instance.params[3] = item.opacity;
        }
        add_to_batches(
            &mut built.batches,
            texture,
            backdrop,
            first..out.len() as u32,
        );
    }
    built
}

/// Extends the last batch when it can take the instances, keeping the painting order.
fn add_to_batches(
    batches: &mut Vec<Batch>,
    texture: Option<BatchTexture>,
    backdrop: Option<usize>,
    new: std::ops::Range<u32>,
) {
    if new.is_empty() {
        return;
    }
    match batches.last_mut() {
        // Glyphs and shapes sample no texture, so they join whatever batch comes before.
        Some(last) if backdrop.is_none() && (texture.is_none() || last.texture == texture) => {
            last.instances.end = new.end;
        }
        _ => batches.push(Batch {
            texture,
            backdrop,
            instances: new,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::BoxPaint;
    use vitral_core::{Border, Shadow};
    use vitral_text::TextStyle;

    fn text_system() -> TextSystem {
        let inter = include_bytes!("../../../testdata/fonts/Inter-Regular.ttf");
        TextSystem::with_fonts([inter.to_vec()])
    }

    fn build_scene(scene: &Scene, scale: f32) -> (Vec<Instance>, Built) {
        let mut out = Vec::new();
        let built = build(
            scene,
            scale,
            &mut text_system(),
            &mut GlyphAtlas::new(),
            &mut out,
        );
        (out, built)
    }

    #[test]
    fn boxes_are_scaled_clamped_and_clipped() {
        let mut scene = Scene::new();
        scene.push_clip(Rect::new(0.0, 0.0, 50.0, 40.0));
        scene.draw_box(
            Rect::new(10.0, 20.0, 30.0, 10.0),
            BoxPaint {
                background: Color::rgba(1.0, 0.0, 0.0, 1.0),
                corners: Corners::all(20.0),
                border: Border::new(2.0, Color::BLACK),
            },
        );
        let (instances, _) = build_scene(&scene, 2.0);
        let instance = instances[0];
        assert_eq!(instance.shape, [20.0, 40.0, 60.0, 20.0]);
        assert_eq!(instance.area, [19.0, 39.0, 62.0, 22.0]);
        // 20 logical px becomes 40 physical, then is limited to half the height.
        assert_eq!(instance.radii, [10.0; 4]);
        assert_eq!(instance.clip, [0.0, 0.0, 100.0, 80.0]);
        assert_eq!(instance.params, [0.0, 4.0, 0.0, 1.0]);
    }

    #[test]
    fn shadows_are_offset_spread_and_cover_their_blur() {
        let mut scene = Scene::new();
        scene.draw_shadow(
            Rect::new(10.0, 10.0, 20.0, 20.0),
            Corners::all(4.0),
            Shadow::new(Point::new(0.0, 3.0), 8.0, 2.0, Color::BLACK.with_alpha(0.5)),
        );
        let (instances, _) = build_scene(&scene, 1.0);
        let instance = instances[0];
        assert_eq!(instance.shape, [8.0, 11.0, 24.0, 24.0]);
        assert_eq!(instance.radii, [6.0; 4]);
        assert_eq!(instance.area, [-5.0, -2.0, 50.0, 50.0]);
        assert_eq!(instance.params, [1.0, 0.0, 4.0, 1.0]);
        assert_eq!(instance.clip, NO_CLIP);
    }

    #[test]
    fn text_becomes_one_instance_per_visible_glyph() {
        let mut text = text_system();
        let layout = text.layout("a b", &TextStyle::default(), None);
        let mut scene = Scene::new();
        scene.draw_text(layout, Point::new(5.0, 5.0), Color::WHITE);
        let mut atlas = GlyphAtlas::new();
        let mut out = Vec::new();
        let built = build(&scene, 1.0, &mut text, &mut atlas, &mut out);
        // The space draws nothing.
        assert_eq!(out.len(), 2);
        assert_eq!(built.missing_glyphs, 0);
        for instance in &out {
            assert_eq!(instance.params[0], Kind::MaskGlyph as u32 as f32);
            assert!(instance.area[2] > 0.0 && instance.area[3] > 0.0);
            assert!(instance.uv[2] > instance.uv[0]);
            assert!(instance.area[0] >= 5.0);
        }
        assert_eq!(atlas.take_uploads().len(), 2);
    }

    #[test]
    fn strokes_cover_their_points_and_width() {
        let mut scene = Scene::new();
        scene.draw_stroke(
            [
                Point::new(2.0, 8.0),
                Point::new(6.0, 12.0),
                Point::new(14.0, 4.0),
            ],
            2.0,
            Color::BLACK,
        );
        let (instances, _) = build_scene(&scene, 2.0);
        let instance = instances[0];
        assert_eq!(instance.shape, [4.0, 16.0, 12.0, 24.0]);
        assert_eq!(instance.radii, [28.0, 8.0, 0.0, 0.0]);
        // Half the width of 4 physical pixels, plus the margin.
        assert_eq!(instance.area, [1.0, 5.0, 30.0, 22.0]);
        assert_eq!(instance.params, [4.0, 4.0, 0.0, 1.0]);
    }

    #[test]
    fn batches_follow_the_painting_order_and_the_images() {
        let first = Bitmap::from_rgba8(4, 4, vec![255; 64]).expect("valid");
        let second = Bitmap::from_rgba8(4, 4, vec![255; 64]).expect("valid");
        let all = Rect::new(0.0, 0.0, 1.0, 1.0);
        let area = Rect::new(0.0, 0.0, 10.0, 10.0);
        let fill = BoxPaint {
            background: Color::BLACK,
            ..BoxPaint::default()
        };
        let mut scene = Scene::new();
        scene.draw_box(area, fill);
        scene.draw_image(area, Corners::default(), first.clone(), all);
        scene.draw_box(area, fill);
        scene.draw_image(area, Corners::default(), first.clone(), all);
        scene.draw_image(area, Corners::default(), second.clone(), all);
        let (_, built) = build_scene(&scene, 1.0);
        let batches: Vec<_> = built
            .batches
            .iter()
            .map(|batch| (batch.texture.clone(), batch.instances.clone()))
            .collect();
        assert_eq!(
            batches,
            [
                (None, 0..1),
                (
                    Some(BatchTexture::Bitmap {
                        bitmap: first,
                        filter: ImageFilter::Linear
                    }),
                    1..4
                ),
                (
                    Some(BatchTexture::Bitmap {
                        bitmap: second,
                        filter: ImageFilter::Linear
                    }),
                    4..5
                ),
            ]
        );
    }

    #[test]
    fn translucent_surfaces_start_a_batch_of_their_own() {
        let area = Rect::new(10.0, 10.0, 20.0, 20.0);
        let fill = BoxPaint {
            background: Color::BLACK,
            ..BoxPaint::default()
        };
        let mut scene = Scene::new();
        scene.draw_box(area, fill);
        scene.draw_hollow_shadow(
            area,
            Corners::all(4.0),
            Shadow::new(Point::new(0.0, 2.0), 8.0, 0.0, Color::BLACK),
        );
        scene.draw_backdrop(area, Corners::all(4.0), 12.0, Color::WHITE.with_alpha(0.7));
        scene.draw_box(area, fill);
        // An opaque tint needs nothing of what is behind.
        scene.draw_backdrop(area, Corners::default(), 12.0, Color::WHITE);
        let (instances, built) = build_scene(&scene, 2.0);
        assert_eq!(instances[1].params[1], 1.0);
        assert_eq!(instances[1].border_color, [20.0, 20.0, 40.0, 40.0]);
        assert_eq!(instances[2].params[0], Kind::Backdrop as u32 as f32);
        assert_eq!(instances[4].params[0], Kind::Box as u32 as f32);
        let batches: Vec<_> = built
            .batches
            .iter()
            .map(|batch| (batch.backdrop, batch.instances.clone()))
            .collect();
        assert_eq!(batches, [(None, 0..2), (Some(0), 2..5)]);
        assert_eq!(built.backdrops.len(), 1);
        assert_eq!(built.backdrops[0].instance, 2);
        assert_eq!(built.backdrops[0].sigma, 12.0);
    }

    #[test]
    fn images_drawn_small_use_smaller_copies() {
        let image = Bitmap::from_rgba8(64, 64, vec![255; 64 * 64 * 4]).expect("valid");
        let mut scene = Scene::new();
        scene.draw_image(
            Rect::new(0.0, 0.0, 16.0, 16.0),
            Corners::default(),
            image,
            Rect::new(0.0, 0.0, 1.0, 1.0),
        );
        let (instances, _) = build_scene(&scene, 1.0);
        assert_eq!(instances[0].params[2], 2.0);
        assert_eq!(instances[0].area, [-1.0, -1.0, 18.0, 18.0]);
        assert_eq!(instances[0].uv, [-0.0625, -0.0625, 1.0625, 1.0625]);
    }

    #[test]
    fn instances_keep_a_fixed_layout() {
        assert_eq!(std::mem::size_of::<Instance>(), 128);
    }
}
