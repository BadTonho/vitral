//! Selection and presentation of a native window's drawing backend.

use crate::RendererPreference;
use std::sync::Arc;
use vitral_core::Color;
use vitral_render::{RenderError, Renderer, Scene, WindowSurface};
use vitral_text::TextSystem;
use winit::{event_loop::ActiveEventLoop, window::Window};

pub(crate) enum WindowRenderer {
    Gpu {
        renderer: Box<Renderer>,
        surface: WindowSurface,
    },
    #[cfg(feature = "software-renderer")]
    Software(Box<software::SoftwareWindow>),
}

fn choose<T>(
    preference: RendererPreference,
    transparent: bool,
    gpu: impl FnOnce() -> Result<T, RenderError>,
    software: impl FnOnce() -> Result<T, RenderError>,
) -> Result<T, RenderError> {
    match preference {
        RendererPreference::Gpu => gpu(),
        RendererPreference::Software if transparent => Err(RenderError::SoftwareTransparency),
        RendererPreference::Software => software(),
        RendererPreference::Auto => gpu().or_else(|gpu| {
            if transparent || !cfg!(feature = "software-renderer") {
                Err(gpu)
            } else {
                software().map_err(|software| RenderError::Backends {
                    gpu: Box::new(gpu),
                    software: Box::new(software),
                })
            }
        }),
    }
}

impl WindowRenderer {
    pub fn new(
        event_loop: &ActiveEventLoop,
        window: Arc<Window>,
        preference: RendererPreference,
        transparent: bool,
    ) -> Result<Self, RenderError> {
        choose(
            preference,
            transparent,
            || {
                let size = window.inner_size();
                let (renderer, surface) =
                    Renderer::for_window(window.clone(), size.width, size.height)?;
                Ok(Self::Gpu {
                    renderer: Box::new(renderer),
                    surface,
                })
            },
            || {
                #[cfg(feature = "software-renderer")]
                {
                    software::SoftwareWindow::new(event_loop, window.clone())
                        .map(|window| Self::Software(Box::new(window)))
                }
                #[cfg(not(feature = "software-renderer"))]
                {
                    let _ = event_loop;
                    Err(RenderError::SoftwareUnavailable)
                }
            },
        )
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        match self {
            Self::Gpu { renderer, surface } => surface.resize(renderer, width, height),
            #[cfg(feature = "software-renderer")]
            Self::Software(surface) => surface.set_size(width, height),
        }
    }

    pub fn draw(
        &mut self,
        scene: &Scene,
        text: &mut TextSystem,
        scale: f32,
        background: Color,
    ) -> Result<Vec<u64>, RenderError> {
        match self {
            Self::Gpu { renderer, surface } => {
                renderer.draw(surface, scene, text, scale, background);
                Ok(Vec::new())
            }
            #[cfg(feature = "software-renderer")]
            Self::Software(surface) => surface.draw(scene, text, scale, background),
        }
    }
}

#[cfg(feature = "software-renderer")]
mod software {
    use super::*;
    use std::{collections::HashSet, num::NonZeroU32};
    use vitral_render::{Primitive, SoftwareRenderer};
    use winit::event_loop::OwnedDisplayHandle;

    pub(crate) struct SoftwareWindow {
        surface: softbuffer::Surface<OwnedDisplayHandle, Arc<Window>>,
        renderer: SoftwareRenderer,
        size: (u32, u32),
        configured: (u32, u32),
        reported: HashSet<u64>,
    }

    impl SoftwareWindow {
        pub fn new(event_loop: &ActiveEventLoop, window: Arc<Window>) -> Result<Self, RenderError> {
            let context =
                softbuffer::Context::new(event_loop.owned_display_handle()).map_err(error)?;
            let size = window.inner_size();
            let surface = softbuffer::Surface::new(&context, window).map_err(error)?;
            let mut window = Self {
                surface,
                renderer: SoftwareRenderer::new(),
                size: (size.width, size.height),
                configured: (0, 0),
                reported: HashSet::new(),
            };
            window.configure()?;
            Ok(window)
        }

        pub fn set_size(&mut self, width: u32, height: u32) {
            self.size = (width, height);
        }

        fn configure(&mut self) -> Result<(), RenderError> {
            if self.configured != self.size
                && let (Some(width), Some(height)) =
                    (NonZeroU32::new(self.size.0), NonZeroU32::new(self.size.1))
            {
                self.surface.resize(width, height).map_err(error)?;
                self.configured = self.size;
            }
            Ok(())
        }

        pub fn draw(
            &mut self,
            scene: &Scene,
            text: &mut TextSystem,
            scale: f32,
            background: Color,
        ) -> Result<Vec<u64>, RenderError> {
            let (width, height) = self.size;
            if width == 0 || height == 0 {
                return Ok(Vec::new());
            }
            self.configure()?;
            let image = self
                .renderer
                .render(scene, text, width, height, scale, background)?;
            let mut buffer = self.surface.buffer_mut().map_err(error)?;
            for (output, pixel) in buffer.iter_mut().zip(image.as_chunks::<4>().0) {
                *output = u32::from_be_bytes([0, pixel[0], pixel[1], pixel[2]]);
            }
            buffer.present().map_err(error)?;
            Ok(scene
                .items()
                .iter()
                .filter_map(|item| match &item.primitive {
                    Primitive::Surface { surface, .. } if self.reported.insert(surface.id()) => {
                        Some(surface.id())
                    }
                    _ => None,
                })
                .collect())
        }
    }

    fn error(error: softbuffer::SoftBufferError) -> RenderError {
        RenderError::Software(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice_honors_explicit_modes_and_transparency() {
        let gpu = || Err(RenderError::NoAdapter(String::new()));
        let cpu = || Ok("CPU");
        assert_eq!(
            choose(RendererPreference::Software, false, gpu, cpu),
            Ok("CPU")
        );
        assert_eq!(
            choose(RendererPreference::Software, true, gpu, cpu),
            Err(RenderError::SoftwareTransparency)
        );
        assert_eq!(choose(RendererPreference::Auto, true, gpu, cpu), gpu());
        assert_eq!(choose(RendererPreference::Gpu, false, gpu, cpu), gpu());
        assert_eq!(
            choose(RendererPreference::Auto, false, || Ok("GPU"), cpu),
            Ok("GPU")
        );
        if cfg!(feature = "software-renderer") {
            assert_eq!(choose(RendererPreference::Auto, false, gpu, cpu), Ok("CPU"));
            assert!(matches!(
                choose(RendererPreference::Auto, false, gpu, || Err(
                    RenderError::SoftwareUnavailable
                )),
                Err(RenderError::Backends { .. })
            ));
        } else {
            assert_eq!(choose(RendererPreference::Auto, false, gpu, cpu), gpu());
        }
    }
}
