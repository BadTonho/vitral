use vitral_core::{Bitmap, Color, Corners, ImageFilter, Point, Rect};

#[derive(Clone, Copy)]
pub(super) struct Pixel([f32; 4]);

impl Pixel {
    pub fn from_bytes(bytes: [u8; 4]) -> Self {
        Self(bytes.map(|channel| f32::from(channel) / 255.0))
    }

    pub fn straight(bytes: [u8; 4]) -> Self {
        let [r, g, b, a] = Self::from_bytes(bytes).0;
        Self([r * a, g * a, b * a, a])
    }

    fn bytes(self) -> [u8; 4] {
        self.0
            .map(|value| (value.clamp(0.0, 1.0) * 255.0).round() as u8)
    }

    pub fn scale(self, factor: f32) -> Self {
        Self(self.0.map(|channel| channel * factor))
    }

    pub fn add(self, other: Self) -> Self {
        Self(std::array::from_fn(|i| self.0[i] + other.0[i]))
    }

    pub fn over(self, behind: Self) -> Self {
        self.add(behind.scale(1.0 - self.0[3]))
    }
}

pub(super) fn premultiplied(color: Color) -> Pixel {
    let [r, g, b, a] = [color.r, color.g, color.b, color.a].map(|channel| channel.clamp(0.0, 1.0));
    Pixel([r * a, g * a, b * a, a])
}

pub(super) struct Area {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl Area {
    pub fn from_rect(rect: Rect, width: usize, height: usize) -> Option<Self> {
        let x = (rect.origin.x.floor() as usize).min(width);
        let y = (rect.origin.y.floor() as usize).min(height);
        let right = (rect.right().ceil() as usize).min(width);
        let bottom = (rect.bottom().ceil() as usize).min(height);
        (right > x && bottom > y).then(|| Self {
            x,
            y,
            width: right - x,
            height: bottom - y,
        })
    }
}

pub(super) struct Shape {
    pub rect: Rect,
    corners: Corners,
}

impl Shape {
    pub fn new(rect: Rect, corners: Corners) -> Self {
        Self {
            rect,
            corners: corners.clamped(rect.size.width, rect.size.height),
        }
    }

    pub fn distance(&self, point: Point) -> f32 {
        let w = self.rect.size.width / 2.0;
        let h = self.rect.size.height / 2.0;
        let x = point.x - self.rect.origin.x - w;
        let y = point.y - self.rect.origin.y - h;
        let radius = match (x >= 0.0, y >= 0.0) {
            (false, false) => self.corners.top_left,
            (true, false) => self.corners.top_right,
            (true, true) => self.corners.bottom_right,
            (false, true) => self.corners.bottom_left,
        };
        let dx = x.abs() - w + radius;
        let dy = y.abs() - h + radius;
        dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
    }

    pub fn coverage(&self, point: Point) -> f32 {
        (0.5 - self.distance(point)).clamp(0.0, 1.0)
    }
}

pub(super) fn distance_to_segment(point: Point, a: Point, b: Point) -> f32 {
    let delta = b - a;
    let p = point - a;
    let squared = delta.x * delta.x + delta.y * delta.y;
    let t = if squared > 0.0 {
        ((p.x * delta.x + p.y * delta.y) / squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.x - delta.x * t).hypot(p.y - delta.y * t)
}

// Abramowitz and Stegun approximation, also used in the GPU shader.
pub(super) fn erf(x: f32) -> f32 {
    let a = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * a);
    let poly = ((((1.061_405_4 * t - 1.453_152_1) * t + 1.421_413_8) * t - 0.284_496_72) * t
        + 0.254_829_6)
        * t;
    x.signum() * (1.0 - poly * (-a * a).exp())
}

pub(super) struct Frame<'a> {
    data: &'a mut [[u8; 4]],
    pub width: usize,
    pub height: usize,
}

impl<'a> Frame<'a> {
    pub fn new(pixmap: &'a mut tiny_skia::Pixmap, background: Pixel) -> Self {
        let width = pixmap.width() as usize;
        let height = pixmap.height() as usize;
        let data = pixmap.data_mut().as_chunks_mut::<4>().0;
        data.fill(background.bytes());
        Self {
            data,
            width,
            height,
        }
    }

    pub fn draw(&mut self, rect: Rect, clip: Rect, opacity: f32, source: impl Fn(Point) -> Pixel) {
        let Some(area) = rect
            .intersect(clip)
            .and_then(|rect| Area::from_rect(rect, self.width, self.height))
        else {
            return;
        };
        for y in area.y..area.y + area.height {
            let offset = y * self.width;
            for x in area.x..area.x + area.width {
                let point = Point::new(x as f32 + 0.5, y as f32 + 0.5);
                if clip.contains(point) && rect.contains(point) {
                    let pixel = source(point).scale(opacity);
                    if pixel.0[3] > 0.0 {
                        let dest = &mut self.data[offset + x];
                        *dest = pixel.over(Pixel::from_bytes(*dest)).bytes();
                    }
                }
            }
        }
    }

    pub fn image(&mut self, shape: Shape, clip: Rect, opacity: f32, texture: Texture<'_>) {
        let rect = shape.rect;
        if rect.size.is_empty() {
            return;
        }
        self.draw(rect.expanded(1.0), clip, opacity, |p| {
            let u = (p.x - rect.origin.x) / rect.size.width;
            let v = (p.y - rect.origin.y) / rect.size.height;
            texture.sample(u, v).scale(shape.coverage(p))
        });
    }
}

pub(super) struct Texture<'a> {
    width: usize,
    height: usize,
    pixels: &'a [[u8; 4]],
    source: Rect,
    filter: ImageFilter,
    tint: Pixel,
    straight: bool,
}

impl<'a> Texture<'a> {
    pub fn bitmap(bitmap: &'a Bitmap, source: Rect, filter: ImageFilter, tint: Color) -> Self {
        Self {
            width: bitmap.width() as usize,
            height: bitmap.height() as usize,
            pixels: bitmap.pixels().as_chunks::<4>().0,
            source,
            filter,
            tint: premultiplied(tint),
            straight: true,
        }
    }

    pub fn canvas(width: u32, height: u32, pixels: &'a [u8]) -> Self {
        Self {
            width: width as usize,
            height: height as usize,
            pixels: pixels.as_chunks::<4>().0,
            source: Rect::new(0.0, 0.0, 1.0, 1.0),
            filter: ImageFilter::Linear,
            tint: premultiplied(Color::WHITE),
            straight: false,
        }
    }

    fn at(&self, x: f32, y: f32) -> Pixel {
        let x = (x as usize).min(self.width - 1);
        let y = (y as usize).min(self.height - 1);
        let pixel = self.pixels[y * self.width + x];
        if self.straight {
            Pixel::straight(pixel)
        } else {
            Pixel::from_bytes(pixel)
        }
    }

    fn sample(&self, u: f32, v: f32) -> Pixel {
        let x = (self.source.origin.x + u * self.source.size.width) * self.width as f32;
        let y = (self.source.origin.y + v * self.source.size.height) * self.height as f32;
        let pixel = match self.filter {
            ImageFilter::Nearest => self.at(x.floor(), y.floor()),
            ImageFilter::Linear => {
                let x = x - 0.5;
                let y = y - 0.5;
                let left = x.floor();
                let top = y.floor();
                let dx = x - left;
                let dy = y - top;
                let a = self
                    .at(left, top)
                    .scale(1.0 - dx)
                    .add(self.at(left + 1.0, top).scale(dx));
                let b = self
                    .at(left, top + 1.0)
                    .scale(1.0 - dx)
                    .add(self.at(left + 1.0, top + 1.0).scale(dx));
                a.scale(1.0 - dy).add(b.scale(dy))
            }
        };
        Pixel(std::array::from_fn(|channel| {
            pixel.0[channel] * self.tint.0[channel]
        }))
    }
}

pub(super) fn blurred(frame: &Frame<'_>, area: &Area, radius: usize) -> Vec<[u8; 4]> {
    let mut pixels = Vec::with_capacity(area.width * area.height);
    for y in area.y..area.y + area.height {
        let start = y * frame.width + area.x;
        pixels.extend_from_slice(&frame.data[start..start + area.width]);
    }
    if radius != 0 {
        let mut horizontal = vec![[0; 4]; pixels.len()];
        blur_axis(&pixels, &mut horizontal, area, radius, false);
        blur_axis(&horizontal, &mut pixels, area, radius, true);
    }
    pixels
}

fn blur_axis(source: &[[u8; 4]], dest: &mut [[u8; 4]], area: &Area, radius: usize, vertical: bool) {
    let (lines, length, line_step, pixel_step) = if vertical {
        (area.width, area.height, 1, area.width)
    } else {
        (area.height, area.width, area.width, 1)
    };
    for line in 0..lines {
        let start = line * line_step;
        let mut total = [0u64; 4];
        let mut right = 0;
        let mut left = 0;
        for position in 0..length {
            let max = position.saturating_add(radius).min(length - 1);
            while right <= max {
                let pixel = source[start + right * pixel_step];
                for (sum, value) in total.iter_mut().zip(pixel) {
                    *sum += u64::from(value);
                }
                right += 1;
            }
            if left < position.saturating_sub(radius) {
                let pixel = source[start + left * pixel_step];
                for (sum, value) in total.iter_mut().zip(pixel) {
                    *sum -= u64::from(value);
                }
                left += 1;
            }
            let count = (right - left) as u64;
            dest[start + position * pixel_step] =
                total.map(|sum| ((sum + count / 2) / count) as u8);
        }
    }
}
