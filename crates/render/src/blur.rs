//! Blurring what has been drawn, for translucent surfaces.
//!
//! The part of the frame behind a surface is shrunk until the blur it needs is small, then
//! blurred across and down, so the cost does not grow with the blur radius.

use std::collections::VecDeque;

/// The widest blur, as a Gaussian's standard deviation, applied to the shrunk copy.
const MAX_LOCAL_SIGMA: f32 = 4.0;
/// The most the copy is shrunk.
const MAX_SHRINK: u32 = 8;

/// What blurring behind one surface takes, all in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Plan {
    /// The corner of the part of the frame copied, a multiple of `shrink`.
    pub origin: [u32; 2],
    /// How many frame pixels one pixel of the copy covers, along each side.
    pub shrink: u32,
    /// The size of the copy.
    pub size: [u32; 2],
    /// The Gaussian's standard deviation, in pixels of the copy.
    pub sigma: f32,
}

impl Plan {
    /// Where the corners of `area` (x, y, width, height in frame pixels) fall in the copy,
    /// as texture coordinates.
    pub fn uv(&self, area: [f32; 4]) -> [f32; 4] {
        let along = |position: f32, axis: usize| {
            (position - self.origin[axis] as f32) / (self.shrink * self.size[axis]) as f32
        };
        [
            along(area[0], 0),
            along(area[1], 1),
            along(area[0] + area[2], 0),
            along(area[1] + area[3], 1),
        ]
    }
}

/// Plans the blur of standard deviation `sigma` behind `shape` (x, y, width, height), cut
/// to `clip` (left, top, right, bottom), in a frame of `viewport` pixels. `None` when
/// nothing of it shows.
pub(crate) fn plan(
    shape: [f32; 4],
    clip: [f32; 4],
    sigma: f32,
    viewport: [u32; 2],
) -> Option<Plan> {
    let left = shape[0].max(clip[0]).max(0.0);
    let top = shape[1].max(clip[1]).max(0.0);
    let right = (shape[0] + shape[2]).min(clip[2]).min(viewport[0] as f32);
    let bottom = (shape[1] + shape[3]).min(clip[3]).min(viewport[1] as f32);
    if !(right > left && bottom > top) {
        return None;
    }
    let sigma = if sigma.is_finite() {
        sigma.max(0.0)
    } else {
        0.0
    };
    let mut shrink = 1;
    while shrink < MAX_SHRINK && sigma / shrink as f32 > MAX_LOCAL_SIGMA {
        shrink *= 2;
    }
    // What is just outside bleeds in, as far as the blur reaches.
    let reach = (sigma * 2.5).ceil() + shrink as f32;
    let start = |edge: f32| ((edge - reach).max(0.0) as u32 / shrink) * shrink;
    let end = |edge: f32, limit: u32| ((edge + reach).ceil() as u32).min(limit);
    let origin = [start(left), start(top)];
    let extent = [
        end(right, viewport[0]) - origin[0],
        end(bottom, viewport[1]) - origin[1],
    ];
    Some(Plan {
        origin,
        shrink,
        size: [
            extent[0].div_ceil(shrink).max(1),
            extent[1].div_ceil(shrink).max(1),
        ],
        sigma: (sigma / shrink as f32).min(MAX_LOCAL_SIGMA * 2.0),
    })
}

/// The values the blur shader reads for one pass.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Pass {
    /// Where in the source the target's top-left corner is, in source pixels.
    pub source_origin: [f32; 2],
    /// How many source pixels one target pixel covers.
    pub step: f32,
    /// The Gaussian's standard deviation along `direction`, in source pixels; zero only
    /// copies.
    pub sigma: f32,
    pub direction: [f32; 2],
    pub _pad: [f32; 2],
}

impl Pass {
    /// Shrinks the part of the frame a plan copies.
    pub fn shrink(plan: &Plan) -> Self {
        Pass {
            source_origin: [plan.origin[0] as f32, plan.origin[1] as f32],
            step: plan.shrink as f32,
            sigma: 0.0,
            direction: [0.0, 0.0],
            _pad: [0.0; 2],
        }
    }

    /// Blurs the copy along one axis.
    pub fn blur(plan: &Plan, direction: [f32; 2]) -> Self {
        Pass {
            source_origin: [0.0, 0.0],
            step: 1.0,
            sigma: plan.sigma,
            direction,
            _pad: [0.0; 2],
        }
    }

    /// Copies a frame as it is.
    pub fn copy() -> Self {
        Pass {
            source_origin: [0.0, 0.0],
            step: 1.0,
            sigma: 0.0,
            direction: [0.0, 0.0],
            _pad: [0.0; 2],
        }
    }
}

/// Textures reused from frame to frame while their size stays the same.
pub(crate) struct Pool<T> {
    free: VecDeque<([u32; 2], T)>,
    used: Vec<([u32; 2], T)>,
}

impl<T> Default for Pool<T> {
    fn default() -> Self {
        Self {
            free: VecDeque::new(),
            used: Vec::new(),
        }
    }
}

impl<T: Clone> Pool<T> {
    /// Starts a frame: everything taken before may be taken again, and what the last
    /// frame did not take is dropped.
    pub fn begin_frame(&mut self) {
        self.free = std::mem::take(&mut self.used).into();
    }

    /// One of `size` not taken yet this frame, made with `make` when there is none.
    pub fn take(&mut self, size: [u32; 2], make: impl FnOnce() -> T) -> T {
        let item = match self.free.iter().position(|(free, _)| *free == size) {
            Some(index) => self.free.remove(index).map(|(_, item)| item),
            None => None,
        };
        let item = item.unwrap_or_else(make);
        self.used.push((size, item.clone()));
        item
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [f32; 4] = [-1.0e9, -1.0e9, 1.0e9, 1.0e9];

    #[test]
    fn small_blurs_keep_every_pixel_and_large_ones_shrink() {
        let small = plan([100.0, 100.0, 50.0, 40.0], ALL, 3.0, [800, 600]).expect("shows");
        assert_eq!(small.shrink, 1);
        assert_eq!(small.sigma, 3.0);
        assert_eq!(small.origin, [91, 91]);
        assert_eq!(small.size, [68, 58]);
        let large = plan([100.0, 100.0, 50.0, 40.0], ALL, 24.0, [800, 600]).expect("shows");
        assert_eq!(large.shrink, 8);
        assert_eq!(large.sigma, 3.0);
        assert_eq!(large.origin, [32, 32]);
        let huge = plan([0.0, 0.0, 800.0, 600.0], ALL, 500.0, [800, 600]).expect("shows");
        assert_eq!(huge.shrink, MAX_SHRINK);
        assert_eq!(huge.sigma, MAX_LOCAL_SIGMA * 2.0);
        assert_eq!(huge.size, [100, 75]);
    }

    #[test]
    fn the_copy_stays_inside_the_frame_and_the_clip() {
        let edge = plan([-20.0, 580.0, 100.0, 100.0], ALL, 2.0, [800, 600]).expect("shows");
        assert_eq!(edge.origin[0], 0);
        assert!(edge.origin[1] + edge.size[1] <= 600);
        assert_eq!(plan([900.0, 0.0, 10.0, 10.0], ALL, 2.0, [800, 600]), None);
        assert_eq!(
            plan(
                [0.0, 0.0, 10.0, 10.0],
                [20.0, 0.0, 30.0, 10.0],
                2.0,
                [800, 600]
            ),
            None
        );
        assert!(plan([0.0, 0.0, 10.0, 10.0], ALL, f32::NAN, [800, 600]).is_some());
    }

    #[test]
    fn texture_coordinates_follow_the_copy() {
        let plan = Plan {
            origin: [8, 16],
            shrink: 4,
            size: [10, 20],
            sigma: 2.0,
        };
        assert_eq!(plan.uv([8.0, 16.0, 40.0, 80.0]), [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(plan.uv([28.0, 56.0, 20.0, 40.0]), [0.5, 0.5, 1.0, 1.0]);
    }

    #[test]
    fn textures_are_reused_while_their_size_stays() {
        let mut pool = Pool::default();
        let mut made = 0;
        for _ in 0..3 {
            pool.begin_frame();
            for size in [[4, 4], [4, 4], [8, 8]] {
                pool.take(size, || {
                    made += 1;
                    made
                });
            }
        }
        assert_eq!(made, 3);
        pool.begin_frame();
        assert_eq!(pool.take([16, 16], || 99), 99);
        pool.begin_frame();
        // Dropped: the last frame did not use it.
        assert_eq!(pool.take([4, 4], || 7), 7);
    }
}
