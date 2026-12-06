//! Drawing for the Vitral UI framework.
//!
//! A [`Scene`] lists what to draw, in order: boxes with rounded corners and borders, soft
//! shadows, lines through three points, images and text, each optionally clipped to a
//! rectangle. A [`Renderer`] draws a scene with
//! `wgpu`, either into a window ([`WindowSurface`]) or into an [`Image`] in memory, which is
//! how tests check the result without a window.
//!
//! Scenes are described in logical pixels; the renderer multiplies by the display scale, so the
//! same scene is sharp on every screen.

mod atlas;
mod blur;
mod canvas;
mod gpu;
mod images;
mod instance;
mod scene;
#[cfg(feature = "software-renderer")]
mod software;
mod surface;
#[cfg(feature = "svg")]
mod svg;

pub use canvas::{
    CanvasCommand, CanvasDrawing, ColorStop, FillRule, LineCap, LineJoin, Paint, Painter, Path,
    PathBuilder, PathSegment, StrokeStyle, Transform2D,
};
pub use gpu::{Image, RenderError, Renderer, WindowSurface};
pub use scene::{BoxPaint, NativeArea, Primitive, Scene, SceneItem};
#[cfg(feature = "software-renderer")]
pub use software::SoftwareRenderer;
pub use surface::{GpuFrameContext, GpuPainter, GpuSurface};
#[cfg(feature = "svg")]
pub use svg::{Svg, SvgError};
pub use wgpu;
