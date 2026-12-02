//! Application-owned `wgpu` rendering surfaces composited inside Vitral scenes.

use std::{
    cell::RefCell,
    fmt,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};
use vitral_core::Size;

/// Context handed to a [`GpuPainter`] for one frame.
///
/// The renderer owns the offscreen target texture (`target`) sized to `physical_size` in
/// `format`, and composites it into the Vitral scene with rounded corners, clipping,
/// opacity and any overlays above it.
pub struct GpuFrameContext<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub target: &'a wgpu::TextureView,
    pub format: wgpu::TextureFormat,
    pub physical_size: [u32; 2],
    pub logical_size: Size,
    pub scale: f32,
}

/// Custom `wgpu` renderer embedded inside a Vitral interface (for games, 3D, CAD or video).
///
/// Implementations may lazily create and cache their own `wgpu::RenderPipeline`, buffers,
/// bind groups and depth textures on `self` across frames.
pub trait GpuPainter: 'static {
    fn paint(&mut self, cx: &mut GpuFrameContext<'_>);
}

impl<F: FnMut(&mut GpuFrameContext<'_>) + 'static> GpuPainter for F {
    fn paint(&mut self, cx: &mut GpuFrameContext<'_>) {
        self(cx);
    }
}

/// A handle to an application-owned [`GpuPainter`], cheap to clone and place in a [`Scene`](crate::Scene).
#[derive(Clone)]
pub struct GpuSurface {
    id: u64,
    painter: Rc<RefCell<dyn GpuPainter>>,
}

impl GpuSurface {
    pub fn new(painter: impl GpuPainter) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            painter: Rc::new(RefCell::new(painter)),
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub(crate) fn paint(&self, cx: &mut GpuFrameContext<'_>) {
        if let Ok(mut painter) = self.painter.try_borrow_mut() {
            painter.paint(cx);
        }
    }
}

impl PartialEq for GpuSurface {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for GpuSurface {}

impl fmt::Debug for GpuSurface {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "GpuSurface({})", self.id)
    }
}
