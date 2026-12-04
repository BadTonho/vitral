//! Draw a scene into a CPU framebuffer, independently of wgpu.

mod pixels;

use self::pixels::{
    Area, Frame, Pixel, Shape, Texture, blurred, distance_to_segment, erf, premultiplied,
};
use crate::{Primitive, RenderError, Scene};
use std::collections::HashMap;
use vitral_core::{Color, ImageFilter, Point, Rect};
use vitral_text::{GlyphContent, GlyphImage, GlyphKey, TextSystem};

/// A CPU renderer sharing the same logical scene and font system as the GPU renderer.
#[derive(Default)]
pub struct SoftwareRenderer {
    frame: Option<tiny_skia::Pixmap>,
    glyphs: HashMap<GlyphKey, Option<GlyphImage>>,
}

impl SoftwareRenderer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Draw a frame and borrow its tightly packed, premultiplied RGBA pixels.
    pub fn render(
        &mut self,
        scene: &Scene,
        text: &mut TextSystem,
        width: u32,
        height: u32,
        scale: f32,
        background: Color,
    ) -> Result<&[u8], RenderError> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err(RenderError::Software("invalid display scale".into()));
        }
        if self
            .frame
            .as_ref()
            .is_none_or(|frame| frame.width() != width || frame.height() != height)
        {
            // Keep peak allocations bounded before requesting a buffer from the rasterizer.
            if u64::from(width) * u64::from(height) > 64 * 1024 * 1024 {
                return Err(RenderError::Software(
                    "framebuffer dimensions are too large".into(),
                ));
            }
            self.frame = tiny_skia::Pixmap::new(width, height);
        }
        let pixmap = self
            .frame
            .as_mut()
            .ok_or_else(|| RenderError::Software("invalid framebuffer dimensions".into()))?;
        let background = premultiplied(background);
        let mut frame = Frame::new(pixmap, background);
        let screen = Rect::new(0.0, 0.0, width as f32, height as f32);
        if self.glyphs.len() >= 4096 {
            self.glyphs.clear();
        }
        let scaled = |rect: Rect| {
            Rect::new(
                rect.origin.x * scale,
                rect.origin.y * scale,
                rect.size.width * scale,
                rect.size.height * scale,
            )
        };
        for item in scene.items() {
            let clip = item
                .clip
                .map_or(Some(screen), |clip| screen.intersect(scaled(clip)));
            let Some(clip) = clip else { continue };
            let opacity = item.opacity;
            match &item.primitive {
                Primitive::Box { rect, paint } => {
                    let shape = Shape::new(scaled(*rect), paint.corners.scaled(scale));
                    let fill = premultiplied(paint.background);
                    let border = premultiplied(paint.border.color);
                    let thickness = (paint.border.width * scale).max(0.0);
                    frame.draw(shape.rect.expanded(1.0), clip, opacity, |p| {
                        let distance = shape.distance(p);
                        let outer = (0.5 - distance).clamp(0.0, 1.0);
                        let inner = (0.5 - distance - thickness).clamp(0.0, 1.0);
                        fill.scale(inner).add(border.scale(outer - inner))
                    });
                }
                Primitive::Stroke {
                    points,
                    width,
                    color,
                } => {
                    let points = points.map(|p| Point::new(p.x * scale, p.y * scale));
                    let min_x = points.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
                    let min_y = points.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
                    let max_x = points.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
                    let max_y = points.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
                    let radius = width * scale / 2.0;
                    let area = Rect::new(min_x, min_y, max_x - min_x, max_y - min_y)
                        .expanded(radius + 1.0);
                    let color = premultiplied(*color);
                    frame.draw(area, clip, opacity, |p| {
                        let distance = distance_to_segment(p, points[0], points[1])
                            .min(distance_to_segment(p, points[1], points[2]));
                        color.scale((0.5 + radius - distance).clamp(0.0, 1.0))
                    });
                }
                Primitive::Shadow {
                    rect,
                    corners,
                    shadow,
                    hollow,
                } => {
                    let own = Shape::new(scaled(*rect), corners.scaled(scale));
                    let spread = shadow.spread * scale;
                    let shifted = own
                        .rect
                        .expanded(spread)
                        .translated(Point::new(shadow.offset.x * scale, shadow.offset.y * scale));
                    if shifted.size.is_empty() {
                        continue;
                    }
                    let shape = Shape::new(shifted, corners.scaled(scale));
                    let sigma = shadow.blur * scale / 2.0;
                    let color = premultiplied(shadow.color);
                    frame.draw(shifted.expanded(sigma * 3.0 + 1.0), clip, opacity, |p| {
                        let alpha = if sigma > 0.01 {
                            0.5 * (1.0
                                - erf(shape.distance(p) / (sigma * std::f32::consts::SQRT_2)))
                        } else {
                            shape.coverage(p)
                        };
                        color.scale(if *hollow {
                            alpha * (1.0 - own.coverage(p))
                        } else {
                            alpha
                        })
                    });
                }
                Primitive::Backdrop {
                    rect,
                    corners,
                    blur,
                    tint,
                } => {
                    let shape = Shape::new(scaled(*rect), corners.scaled(scale));
                    let radius =
                        ((blur * scale * 0.85).round() as usize).min(frame.width.max(frame.height));
                    let Some(area) = Area::from_rect(
                        shape.rect.expanded(radius as f32 + 2.0),
                        frame.width,
                        frame.height,
                    ) else {
                        continue;
                    };
                    let behind = blurred(&frame, &area, radius);
                    let color = premultiplied(*tint);
                    frame.draw(shape.rect.expanded(1.0), clip, opacity, |p| {
                        let x = p.x as usize - area.x;
                        let y = p.y as usize - area.y;
                        color
                            .over(Pixel::from_bytes(behind[y * area.width + x]))
                            .scale(shape.coverage(p))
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
                    let shape = Shape::new(scaled(*rect), corners.scaled(scale));
                    frame.image(
                        shape,
                        clip,
                        opacity,
                        Texture::bitmap(bitmap, *source, *filter, *tint),
                    );
                }
                #[cfg(feature = "svg")]
                Primitive::Svg {
                    rect,
                    corners,
                    svg,
                    source,
                    tint,
                } => {
                    let shape = Shape::new(scaled(*rect), corners.scaled(scale));
                    if shape.rect.size.is_empty() || source.size.is_empty() {
                        continue;
                    }
                    let width = (shape.rect.size.width / source.size.width)
                        .ceil()
                        .clamp(1.0, 4096.0) as u32;
                    let height = (shape.rect.size.height / source.size.height)
                        .ceil()
                        .clamp(1.0, 4096.0) as u32;
                    let bitmap = svg
                        .rasterize(width, height)
                        .map_err(|error| RenderError::Software(error.to_string()))?;
                    frame.image(
                        shape,
                        clip,
                        opacity,
                        Texture::bitmap(&bitmap, *source, ImageFilter::Linear, *tint),
                    );
                }
                Primitive::Canvas {
                    rect,
                    corners,
                    drawing,
                } => {
                    let shape = Shape::new(scaled(*rect), corners.scaled(scale));
                    if shape.rect.size.is_empty()
                        || !shape.rect.size.width.is_finite()
                        || !shape.rect.size.height.is_finite()
                    {
                        continue;
                    }
                    let raster_scale = scale
                        .min(4096.0 / rect.size.width)
                        .min(4096.0 / rect.size.height);
                    let width = (rect.size.width * raster_scale).ceil().clamp(1.0, 4096.0) as u32;
                    let height = (rect.size.height * raster_scale).ceil().clamp(1.0, 4096.0) as u32;
                    let pixels = drawing
                        .rasterize_premultiplied(width, height, raster_scale)
                        .ok_or_else(|| RenderError::Software("cannot rasterize a canvas".into()))?;
                    frame.image(
                        shape,
                        clip,
                        opacity,
                        Texture::canvas(width, height, &pixels),
                    );
                }
                Primitive::Text {
                    layout,
                    origin,
                    color,
                } => {
                    let color = premultiplied(*color);
                    for glyph in layout.glyphs(*origin, scale) {
                        let image = self
                            .glyphs
                            .entry(glyph.key)
                            .or_insert_with(|| text.rasterize(glyph.key));
                        let Some(image) = image else { continue };
                        let left = glyph.x.saturating_add(image.left);
                        let top = glyph.y.saturating_sub(image.top);
                        let bounds = Rect::new(
                            left as f32,
                            top as f32,
                            image.width as f32,
                            image.height as f32,
                        );
                        frame.draw(bounds, clip, opacity, |p| {
                            let x = (p.x - bounds.origin.x) as usize;
                            let y = (p.y - bounds.origin.y) as usize;
                            let at = y * image.width as usize + x;
                            match &image.content {
                                GlyphContent::Mask(mask) => {
                                    color.scale(f32::from(mask[at]) / 255.0)
                                }
                                GlyphContent::Color(pixels) => {
                                    Pixel::straight(pixels[at * 4..at * 4 + 4].try_into().unwrap())
                                }
                            }
                        });
                    }
                }
                Primitive::Surface { .. } => {}
            }
        }
        Ok(pixmap.data())
    }
}
