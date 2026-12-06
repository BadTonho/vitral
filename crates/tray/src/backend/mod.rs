//! The system side of the tray icon, one module per operating system.

use crate::{Tray, TrayError, TrayEvent};
use std::sync::Arc;
#[cfg_attr(target_os = "macos", allow(unused_imports))]
use vitral_core::Bitmap;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

/// Where the system side sends what the user did. Called from any thread.
pub(crate) type Sink = Arc<dyn Fn(TrayEvent) + Send + Sync>;

/// A tray icon the system shows.
pub(crate) trait Backend {
    /// Makes the system icon show `tray`.
    fn apply(&mut self, tray: &Tray) -> Result<(), TrayError>;
}

/// Creates the system icon, hidden until the first [`Backend::apply`].
pub(crate) fn create(sink: Sink) -> Result<Box<dyn Backend>, TrayError> {
    #[cfg(target_os = "windows")]
    return windows::WindowsTray::new(sink).map(|tray| Box::new(tray) as Box<dyn Backend>);
    #[cfg(target_os = "linux")]
    return linux::LinuxTray::new(sink).map(|tray| Box::new(tray) as Box<dyn Backend>);
    #[cfg(target_os = "macos")]
    return macos::MacTray::new(sink).map(|tray| Box::new(tray) as Box<dyn Backend>);
    #[allow(unreachable_code)]
    {
        let _ = sink;
        Err(TrayError::Unavailable(
            "this operating system has no supported tray".into(),
        ))
    }
}

/// `bitmap` resized to `size` by `size` pixels, keeping its proportions and centering it,
/// as straight RGBA. Each target pixel averages the source pixels it covers, weighted by
/// alpha, so small icons stay smooth.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) fn square_rgba(bitmap: &Bitmap, size: u32) -> Vec<u8> {
    let size = size.max(1);
    let (width, height) = (bitmap.width().max(1), bitmap.height().max(1));
    let scale = size as f32 / width.max(height) as f32;
    let (drawn_w, drawn_h) = (
        ((width as f32 * scale).round() as u32).clamp(1, size),
        ((height as f32 * scale).round() as u32).clamp(1, size),
    );
    let (left, top) = ((size - drawn_w) / 2, (size - drawn_h) / 2);
    let pixels = bitmap.pixels();
    let mut out = vec![0u8; (size * size * 4) as usize];
    for y in 0..drawn_h {
        for x in 0..drawn_w {
            let x0 = x as f32 * width as f32 / drawn_w as f32;
            let x1 = (x + 1) as f32 * width as f32 / drawn_w as f32;
            let y0 = y as f32 * height as f32 / drawn_h as f32;
            let y1 = (y + 1) as f32 * height as f32 / drawn_h as f32;
            let mut sum = [0f32; 4];
            let mut count = 0f32;
            let mut sy = y0.floor() as u32;
            while (sy as f32) < y1 && sy < height {
                let mut sx = x0.floor() as u32;
                while (sx as f32) < x1 && sx < width {
                    let at = ((sy * width + sx) * 4) as usize;
                    if let Some(pixel) = pixels.get(at..at + 4) {
                        let alpha = f32::from(pixel[3]) / 255.0;
                        for channel in 0..3 {
                            sum[channel] += f32::from(pixel[channel]) * alpha;
                        }
                        sum[3] += alpha;
                        count += 1.0;
                    }
                    sx += 1;
                }
                sy += 1;
            }
            let at = (((top + y) * size + left + x) * 4) as usize;
            if count > 0.0 && sum[3] > 0.0 {
                for channel in 0..3 {
                    out[at + channel] = (sum[channel] / sum[3]).round().clamp(0.0, 255.0) as u8;
                }
                out[at + 3] = (sum[3] / count * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_are_scaled_into_a_centered_square() {
        // A 4 by 2 red bitmap becomes a 2 by 2 square: red on the top... centered rows.
        let bitmap = Bitmap::from_rgba8(4, 2, [255, 0, 0, 255].repeat(8)).unwrap();
        let out = square_rgba(&bitmap, 2);
        assert_eq!(out.len(), 16);
        // Drawn as 2 by 1, centered: the row at y = 0 (top offset 0) is red.
        assert_eq!(&out[0..4], &[255, 0, 0, 255]);
        assert_eq!(&out[4..8], &[255, 0, 0, 255]);
        assert_eq!(&out[8..12], &[0, 0, 0, 0]);
    }

    #[test]
    fn transparent_pixels_do_not_darken_the_edges() {
        // Half transparent black, half opaque white: the average keeps white color.
        let mut pixels = vec![0, 0, 0, 0];
        pixels.extend([255, 255, 255, 255]);
        let bitmap = Bitmap::from_rgba8(2, 1, pixels).unwrap();
        let out = square_rgba(&bitmap, 1);
        assert_eq!(&out[0..3], &[255, 255, 255]);
        assert_eq!(out[3], 128);
    }
}
