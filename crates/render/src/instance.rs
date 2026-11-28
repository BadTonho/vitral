//! Turns a scene into the per-instance data the shader reads. No GPU code.

use crate::{
    atlas::{ATLAS_SIZE, AtlasKind, GlyphAtlas, Lookup},
    scene::{Primitive, Scene},
};
use vitral_core::{Color, Corners, Rect};
use vitral_text::TextSystem;

/// What the shader draws for an instance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum Kind {
    Box = 0,
    Shadow = 1,
    MaskGlyph = 2,
    ColorGlyph = 3,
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
    /// Kind, border width, shadow sigma, unused.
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
        match &item.primitive {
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
                    border_color: [0.0; 4],
                    uv: [0.0; 4],
                    clip,
                    // The blur is the distance over which the shadow fades; a Gaussian
                    // covers it with two standard deviations.
                    params: [Kind::Shadow as u32 as f32, 0.0, blur / 2.0, 0.0],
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
    }
    built
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::BoxPaint;
    use vitral_core::{Border, Point, Shadow};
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
        assert_eq!(instance.params, [0.0, 4.0, 0.0, 0.0]);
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
        assert_eq!(instance.params, [1.0, 0.0, 4.0, 0.0]);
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
        assert_eq!(built, Built::default());
        for instance in &out {
            assert_eq!(instance.params[0], Kind::MaskGlyph as u32 as f32);
            assert!(instance.area[2] > 0.0 && instance.area[3] > 0.0);
            assert!(instance.uv[2] > instance.uv[0]);
            assert!(instance.area[0] >= 5.0);
        }
        assert_eq!(atlas.take_uploads().len(), 2);
    }

    #[test]
    fn instances_keep_a_fixed_layout() {
        assert_eq!(std::mem::size_of::<Instance>(), 128);
    }
}
