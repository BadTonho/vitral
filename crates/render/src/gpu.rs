//! The `wgpu` renderer: pipeline, atlas textures, window surfaces and offscreen images.

use crate::{
    atlas::{ATLAS_SIZE, AtlasKind, GlyphAtlas, Upload},
    blur,
    images::{self, Cache},
    instance::{self, BackdropJob, Batch, BatchTexture, Instance, SurfaceJob},
    scene::Scene,
    surface::GpuFrameContext,
};
use std::fmt;
use vitral_core::{Color, ImageFilter};
use vitral_text::TextSystem;

/// Why the renderer could not start or draw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderError {
    /// The window could not be turned into a drawing surface.
    Surface(String),
    /// No GPU or software adapter is available.
    NoAdapter(String),
    /// The adapter refused to create a device.
    Device(String),
    /// Reading an offscreen image back from the GPU failed.
    Readback(String),
    /// Either CPU rasterization or native presentation failed.
    Software(String),
    /// The binary was built without the optional CPU backend.
    SoftwareUnavailable,
    /// A transparent native window requires the GPU backend.
    SoftwareTransparency,
    /// Both available backends failed during startup.
    Backends { gpu: Box<Self>, software: Box<Self> },
    /// An application-owned GPU surface could not be drawn in CPU mode.
    GpuSurfaceUnavailable(u64),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RenderError::Surface(error) => write!(f, "cannot create a drawing surface: {error}"),
            RenderError::NoAdapter(error) => write!(f, "no graphics adapter is available: {error}"),
            RenderError::Device(error) => write!(f, "cannot open the graphics device: {error}"),
            RenderError::Readback(error) => write!(f, "cannot read the image back: {error}"),
            RenderError::Software(error) => write!(f, "software drawing failed: {error}"),
            RenderError::SoftwareUnavailable => write!(f, "the software renderer was not enabled"),
            RenderError::SoftwareTransparency => {
                write!(f, "transparent windows require GPU rendering")
            }
            RenderError::Backends { gpu, software } => {
                write!(f, "GPU: {gpu}; software: {software}")
            }
            RenderError::GpuSurfaceUnavailable(id) => {
                write!(f, "GPU surface {id} is unavailable in software mode")
            }
        }
    }
}

impl std::error::Error for RenderError {}

/// An image in memory: RGBA pixels, row by row, with premultiplied alpha.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Image {
    /// The RGBA value at `(x, y)`, or `None` outside the image.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let start = ((y * self.width + x) * 4) as usize;
        let pixel = self.pixels.get(start..start + 4)?;
        Some([pixel[0], pixel[1], pixel[2], pixel[3]])
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Globals {
    viewport: [f32; 2],
    _pad: [f32; 2],
}

/// A window's drawing surface. Keep it next to the window and resize it with the window.
pub struct WindowSurface {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

impl WindowSurface {
    /// Matches the surface to the window's new size in physical pixels.
    pub fn resize(&mut self, renderer: &Renderer, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&renderer.device, &self.config);
    }

    /// The surface size in physical pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }
}

/// Bind groups for a cached bitmap texture, one per sampling filter.
struct ImageEntry {
    linear: wgpu::BindGroup,
    nearest: wgpu::BindGroup,
}

impl ImageEntry {
    fn for_filter(&self, filter: ImageFilter) -> &wgpu::BindGroup {
        match filter {
            ImageFilter::Linear => &self.linear,
            ImageFilter::Nearest => &self.nearest,
        }
    }
}

/// Cache key for rasterized vector textures (SVGs and 2D canvas drawings).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum RasterKey {
    #[cfg(feature = "svg")]
    Svg {
        id: u64,
        width: u32,
        height: u32,
    },
    Canvas {
        id: u64,
        width: u32,
        height: u32,
    },
}

/// Offscreen target owned by the renderer for one application `GpuSurface`.
struct SurfaceTarget {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
    size: [u32; 2],
}

/// Draws scenes with the GPU.
pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    globals: wgpu::Buffer,
    mask_texture: wgpu::Texture,
    color_texture: wgpu::Texture,
    instance_buffer: wgpu::Buffer,
    instance_capacity: usize,
    instances: Vec<Instance>,
    atlas: GlyphAtlas,
    format: wgpu::TextureFormat,
    image_layout: wgpu::BindGroupLayout,
    image_sampler: wgpu::Sampler,
    nearest_sampler: wgpu::Sampler,
    /// Bound while drawing what samples no image.
    no_image: wgpu::BindGroup,
    images: Cache<u64, ImageEntry>,
    rasters: Cache<RasterKey, wgpu::BindGroup>,
    surface_targets: Cache<u64, SurfaceTarget>,
    batches: Vec<Batch>,
    backdrops: Vec<BackdropJob>,
    surfaces: Vec<SurfaceJob>,
    /// Made the first time a frame has a translucent surface.
    blur: Option<Blur>,
    max_image_size: u32,
}

/// What blurring behind translucent surfaces needs.
struct Blur {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// Where frames with translucent surfaces are drawn, so they can be read.
    frames: blur::Pool<wgpu::Texture>,
    copies: blur::Pool<wgpu::Texture>,
}

fn new_instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle())
}

impl Renderer {
    /// A renderer for the window behind `target` (such as an `Arc` of a `winit` window), with
    /// its surface sized `width` by `height` physical pixels.
    pub fn for_window(
        target: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Result<(Self, WindowSurface), RenderError> {
        let instance = new_instance();
        let surface = instance
            .create_surface(target)
            .map_err(|error| RenderError::Surface(error.to_string()))?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(|error| RenderError::NoAdapter(error.to_string()))?;
        let capabilities = surface.get_capabilities(&adapter);
        // A non-sRGB format shows colors exactly as authored, as other desktop toolkits do.
        let format = capabilities
            .formats
            .iter()
            .copied()
            .find(|format| !format.is_srgb())
            .or_else(|| capabilities.formats.first().copied())
            .ok_or_else(|| RenderError::Surface("the surface supports no format".into()))?;
        let alpha_mode = capabilities
            .alpha_modes
            .first()
            .copied()
            .unwrap_or(wgpu::CompositeAlphaMode::Auto);
        let renderer = Self::with_adapter(&adapter, format)?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: width.max(1),
            height: height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&renderer.device, &config);
        Ok((renderer, WindowSurface { surface, config }))
    }

    /// A renderer without a window, for [`Renderer::render_image`]. Falls back to a software
    /// adapter when there is no GPU.
    pub fn headless() -> Result<Self, RenderError> {
        let instance = new_instance();
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .or_else(|_| {
                    pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                        force_fallback_adapter: true,
                        ..Default::default()
                    }))
                })
                .map_err(|error| RenderError::NoAdapter(error.to_string()))?;
        Self::with_adapter(&adapter, wgpu::TextureFormat::Rgba8Unorm)
    }

    fn with_adapter(
        adapter: &wgpu::Adapter,
        format: wgpu::TextureFormat,
    ) -> Result<Self, RenderError> {
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("vitral"),
            // The smallest limits every backend supports, with the adapter's own texture size
            // limit so large windows still fit.
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .map_err(|error| RenderError::Device(error.to_string()))?;

        let atlas_texture = |label, format| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: ATLAS_SIZE,
                    height: ATLAS_SIZE,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let mask_texture = atlas_texture("glyph masks", wgpu::TextureFormat::R8Unorm);
        let color_texture = atlas_texture("color glyphs", wgpu::TextureFormat::Rgba8Unorm);
        // Glyphs are placed on whole pixels, so nearest sampling copies them exactly.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor::default());
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = bind_group_layout(&device);
        let mask_view = mask_texture.create_view(&Default::default());
        let color_view = color_texture.create_view(&Default::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("vitral bindings"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&mask_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&color_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let image_layout = image_layout(&device);
        // Images are scaled, so they are filtered, between mip levels too.
        let image_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("images"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let nearest_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("images nearest"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let no_image = {
            let empty = image_texture(&device, 1, 1, 1);
            image_bind_group(&device, &image_layout, &image_sampler, &empty)
        };
        let pipeline = render_pipeline(&device, &layout, &image_layout, format);
        let max_image_size = device.limits().max_texture_dimension_2d;
        let instance_capacity = 256;
        let instance_buffer = instance_buffer(&device, instance_capacity);
        Ok(Self {
            device,
            queue,
            pipeline,
            bind_group,
            globals,
            mask_texture,
            color_texture,
            instance_buffer,
            instance_capacity,
            instances: Vec::new(),
            atlas: GlyphAtlas::new(),
            format,
            image_layout,
            image_sampler,
            nearest_sampler,
            no_image,
            images: Cache::default(),
            rasters: Cache::default(),
            surface_targets: Cache::default(),
            batches: Vec::new(),
            backdrops: Vec::new(),
            surfaces: Vec::new(),
            blur: None,
            max_image_size,
        })
    }

    /// The `wgpu` device used by this renderer.
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// The `wgpu` command queue used by this renderer.
    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// The format of the textures this renderer draws into.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// Draws `scene` into the window at `scale` physical pixels per logical pixel. A lost or
    /// outdated surface is configured again and the frame skipped; draw again to show it.
    pub fn draw(
        &mut self,
        surface: &mut WindowSurface,
        scene: &Scene,
        text: &mut TextSystem,
        scale: f32,
        clear: Color,
    ) {
        let frame = match surface.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            _ => {
                surface.surface.configure(&self.device, &surface.config);
                return;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let (width, height) = surface.size();
        let encoder = self.encode(&view, width, height, scene, text, scale, clear);
        self.queue.submit(Some(encoder.finish()));
        self.queue.present(frame);
    }

    /// Draws `scene` into a `width` by `height` image at `scale` and reads it back.
    pub fn render_image(
        &mut self,
        scene: &Scene,
        text: &mut TextSystem,
        width: u32,
        height: u32,
        scale: f32,
        clear: Color,
    ) -> Result<Image, RenderError> {
        let (width, height) = (width.max(1), height.max(1));
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        let mut encoder = self.encode(&view, width, height, scene, text, scale, clear);
        // Rows copied to a buffer must start at multiples of 256 bytes.
        let row = width * 4;
        let padded_row =
            row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: u64::from(padded_row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row),
                    rows_per_image: Some(height),
                },
            },
            target.size(),
        );
        self.queue.submit(Some(encoder.finish()));
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| RenderError::Readback(error.to_string()))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| RenderError::Readback(error.to_string()))?;
        let mut pixels = Vec::with_capacity((row * height) as usize);
        for line in mapped.chunks_exact(padded_row as usize) {
            pixels.extend_from_slice(&line[..row as usize]);
        }
        Ok(Image {
            width,
            height,
            pixels,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn encode(
        &mut self,
        view: &wgpu::TextureView,
        width: u32,
        height: u32,
        scene: &Scene,
        text: &mut TextSystem,
        scale: f32,
        clear: Color,
    ) -> wgpu::CommandEncoder {
        self.prepare(scene, text, scale, [width, height]);
        self.queue.write_buffer(
            &self.globals,
            0,
            bytemuck::bytes_of(&Globals {
                viewport: [width as f32, height as f32],
                _pad: [0.0; 2],
            }),
        );
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        self.render_surfaces(&mut encoder);
        let clear = wgpu::Color {
            r: f64::from(clear.r * clear.a),
            g: f64::from(clear.g * clear.a),
            b: f64::from(clear.b * clear.a),
            a: f64::from(clear.a),
        };
        if self.backdrops.is_empty() {
            let load = wgpu::LoadOp::Clear(clear);
            self.draw_batches(&mut encoder, view, load, 0..self.batches.len(), None);
        } else {
            self.draw_translucent(&mut encoder, view, [width, height], clear);
        }
        encoder
    }

    /// Draws the batches in `range` in one pass. `behind` is the blurred copy the first of
    /// them samples, when it is a translucent surface.
    fn draw_batches(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        load: wgpu::LoadOp<wgpu::Color>,
        range: std::ops::Range<usize>,
        behind: Option<&wgpu::BindGroup>,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("vitral frame"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        if self.instances.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.instance_buffer.slice(..));
        for batch in &self.batches[range] {
            let image = match batch.backdrop {
                Some(_) => behind.unwrap_or(&self.no_image),
                None => match &batch.texture {
                    Some(BatchTexture::Bitmap { bitmap, filter }) => self
                        .images
                        .get(bitmap.id())
                        .map(|entry| entry.for_filter(*filter))
                        .unwrap_or(&self.no_image),
                    #[cfg(feature = "svg")]
                    Some(BatchTexture::Svg { svg, width, height }) => self
                        .rasters
                        .get(RasterKey::Svg {
                            id: svg.id(),
                            width: *width,
                            height: *height,
                        })
                        .unwrap_or(&self.no_image),
                    Some(BatchTexture::Canvas {
                        drawing,
                        width,
                        height,
                    }) => self
                        .rasters
                        .get(RasterKey::Canvas {
                            id: drawing.id(),
                            width: *width,
                            height: *height,
                        })
                        .unwrap_or(&self.no_image),
                    Some(BatchTexture::Surface { surface_id }) => self
                        .surface_targets
                        .get(*surface_id)
                        .map(|target| &target.bind_group)
                        .unwrap_or(&self.no_image),
                    None => &self.no_image,
                },
            };
            pass.set_bind_group(1, image, &[]);
            // Six vertices, two triangles, for every instance.
            pass.draw(0..6, batch.instances.clone());
        }
    }

    /// Draws a frame with translucent surfaces: into a texture of its own, stopping before
    /// each surface to blur what is behind it, then copied to `view`.
    fn draw_translucent(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size: [u32; 2],
        clear: wgpu::Color,
    ) {
        let Some(mut blur) = self.blur.take() else {
            return;
        };
        let frame = blur
            .frames
            .take(size, || self.target_texture("frame", size));
        let frame_view = frame.create_view(&Default::default());
        // The runs of batches between one translucent surface and the next.
        let mut starts = vec![0];
        starts.extend(
            self.batches
                .iter()
                .enumerate()
                .filter(|(index, batch)| *index > 0 && batch.backdrop.is_some())
                .map(|(index, _)| index),
        );
        starts.push(self.batches.len());
        let mut load = wgpu::LoadOp::Clear(clear);
        for run in starts.windows(2) {
            let (start, end) = (run[0], run[1]);
            let surface = self.batches.get(start).and_then(|batch| batch.backdrop);
            let behind = surface.and_then(|surface| {
                let job = self.backdrops[surface];
                let plan = blur::plan(job.shape, job.clip, job.sigma, size)?;
                if matches!(load, wgpu::LoadOp::Clear(_)) {
                    // Nothing was drawn yet; what is behind is the clear color.
                    self.draw_batches(encoder, &frame_view, load, 0..0, None);
                    load = wgpu::LoadOp::Load;
                }
                Some(self.blurred(encoder, &mut blur, &frame_view, &plan))
            });
            self.draw_batches(encoder, &frame_view, load, start..end, behind.as_ref());
            load = wgpu::LoadOp::Load;
        }
        self.blur_pass(encoder, &blur, &frame_view, view, blur::Pass::copy());
        self.blur = Some(blur);
    }

    /// The part of the frame a plan copies, blurred, ready for the surface to sample.
    fn blurred(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        blur: &mut Blur,
        frame: &wgpu::TextureView,
        plan: &blur::Plan,
    ) -> wgpu::BindGroup {
        let size = plan.size;
        let first = blur.copies.take(size, || self.target_texture("blur", size));
        let second = blur.copies.take(size, || self.target_texture("blur", size));
        let first_view = first.create_view(&Default::default());
        let second_view = second.create_view(&Default::default());
        self.blur_pass(encoder, blur, frame, &first_view, blur::Pass::shrink(plan));
        let across = blur::Pass::blur(plan, [1.0, 0.0]);
        self.blur_pass(encoder, blur, &first_view, &second_view, across);
        let down = blur::Pass::blur(plan, [0.0, 1.0]);
        self.blur_pass(encoder, blur, &second_view, &first_view, down);
        image_bind_group(
            &self.device,
            &self.image_layout,
            &self.image_sampler,
            &first,
        )
    }

    fn blur_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        blur: &Blur,
        source: &wgpu::TextureView,
        target: &wgpu::TextureView,
        values: blur::Pass,
    ) {
        // A buffer for each pass: writes reach the GPU before the commands run, so one
        // buffer would hold only the last values.
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("blur pass"),
            size: std::mem::size_of::<blur::Pass>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue
            .write_buffer(&buffer, 0, bytemuck::bytes_of(&values));
        let bindings = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("blur bindings"),
            layout: &blur.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(source),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&blur.sampler),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("vitral blur"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&blur.pipeline);
        pass.set_bind_group(0, &bindings, &[]);
        pass.draw(0..3, 0..1);
    }

    /// A texture to draw into and read back in a shader.
    fn target_texture(&self, label: &str, size: [u32; 2]) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    }

    /// Fills in where each translucent surface samples its blurred copy, and makes what
    /// blurring needs the first time.
    fn prepare_backdrops(&mut self, size: [u32; 2]) {
        if self.backdrops.is_empty() {
            return;
        }
        for job in &self.backdrops {
            let plan = blur::plan(job.shape, job.clip, job.sigma, size);
            if let (Some(plan), Some(instance)) = (plan, self.instances.get_mut(job.instance)) {
                instance.uv = plan.uv(instance.area);
            }
        }
        if self.blur.is_none() {
            self.blur = Some(blur_pipeline(&self.device, self.format));
        }
        if let Some(blur) = &mut self.blur {
            blur.frames.begin_frame();
            blur.copies.begin_frame();
        }
    }

    /// Builds the instances for `scene` and uploads them with any new glyphs. When the atlas
    /// runs out of room, it is emptied and the scene built again, so the glyphs it needs are
    /// placed from scratch.
    fn prepare(&mut self, scene: &Scene, text: &mut TextSystem, scale: f32, size: [u32; 2]) {
        self.instances.clear();
        let mut built = instance::build(scene, scale, text, &mut self.atlas, &mut self.instances);
        if built.missing_glyphs > 0 {
            self.atlas.reset();
            self.instances.clear();
            built = instance::build(scene, scale, text, &mut self.atlas, &mut self.instances);
        }
        self.batches = built.batches;
        self.backdrops = built.backdrops;
        self.surfaces = built.surfaces;
        // Before the instances are uploaded: it completes them.
        self.prepare_backdrops(size);
        self.prepare_images();
        self.prepare_rasters(scale);
        for upload in self.atlas.take_uploads() {
            self.upload(&upload);
        }
        if self.instances.len() > self.instance_capacity {
            self.instance_capacity = self.instances.len().next_power_of_two();
            self.instance_buffer = instance_buffer(&self.device, self.instance_capacity);
        }
        if !self.instances.is_empty() {
            self.queue.write_buffer(
                &self.instance_buffer,
                0,
                bytemuck::cast_slice(&self.instances),
            );
        }
    }

    /// Uploads the images of the frame that have no texture yet, and drops textures not
    /// drawn lately when there are too many.
    fn prepare_images(&mut self) {
        self.images.begin_frame();
        for batch in &self.batches {
            let Some(BatchTexture::Bitmap { bitmap: image, .. }) = &batch.texture else {
                continue;
            };
            if self.images.use_key(image.id()) {
                continue;
            }
            let levels = images::mip_chain(image, self.max_image_size);
            let Some(base) = levels.first() else { continue };
            let texture = image_texture(&self.device, base.width, base.height, levels.len() as u32);
            let mut bytes = 0;
            for (index, level) in levels.iter().enumerate() {
                bytes += level.pixels.len() as u64;
                self.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: index as u32,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    &level.pixels,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(level.width * 4),
                        rows_per_image: Some(level.height),
                    },
                    wgpu::Extent3d {
                        width: level.width,
                        height: level.height,
                        depth_or_array_layers: 1,
                    },
                );
            }
            let entry = ImageEntry {
                linear: image_bind_group(
                    &self.device,
                    &self.image_layout,
                    &self.image_sampler,
                    &texture,
                ),
                nearest: image_bind_group(
                    &self.device,
                    &self.image_layout,
                    &self.nearest_sampler,
                    &texture,
                ),
            };
            self.images.insert(image.id(), entry, bytes);
        }
        self.images.evict(images::CACHE_BUDGET);
    }

    /// Rasterizes and uploads any SVG or Canvas textures needed by this frame.
    fn prepare_rasters(&mut self, scale: f32) {
        self.rasters.begin_frame();
        for batch in &self.batches {
            match &batch.texture {
                #[cfg(feature = "svg")]
                Some(BatchTexture::Svg { svg, width, height }) => {
                    let (w, h) = (
                        (*width).min(self.max_image_size),
                        (*height).min(self.max_image_size),
                    );
                    let key = RasterKey::Svg {
                        id: svg.id(),
                        width: *width,
                        height: *height,
                    };
                    if self.rasters.use_key(key) {
                        continue;
                    }
                    let Some(pixels) = svg.rasterize_premultiplied(w, h) else {
                        continue;
                    };
                    let bind_group = self.upload_premultiplied(w, h, &pixels);
                    self.rasters.insert(key, bind_group, pixels.len() as u64);
                }
                Some(BatchTexture::Canvas {
                    drawing,
                    width,
                    height,
                }) => {
                    let (w, h) = (
                        (*width).min(self.max_image_size),
                        (*height).min(self.max_image_size),
                    );
                    let key = RasterKey::Canvas {
                        id: drawing.id(),
                        width: *width,
                        height: *height,
                    };
                    if self.rasters.use_key(key) {
                        continue;
                    }
                    let Some(pixels) = drawing.rasterize_premultiplied(w, h, scale) else {
                        continue;
                    };
                    let bind_group = self.upload_premultiplied(w, h, &pixels);
                    self.rasters.insert(key, bind_group, pixels.len() as u64);
                }
                _ => {}
            }
        }
        self.rasters.evict(images::CACHE_BUDGET);
    }

    /// Uploads premultiplied RGBA8 pixels into a single-mip texture and returns its bind group.
    fn upload_premultiplied(&self, width: u32, height: u32, pixels: &[u8]) -> wgpu::BindGroup {
        let texture = image_texture(&self.device, width, height, 1);
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        image_bind_group(
            &self.device,
            &self.image_layout,
            &self.image_sampler,
            &texture,
        )
    }

    /// Renders every application-owned `GpuSurface` into its offscreen texture before the
    /// main Vitral pass composites them.
    fn render_surfaces(&mut self, encoder: &mut wgpu::CommandEncoder) {
        self.surface_targets.begin_frame();
        for job in &self.surfaces {
            let id = job.surface.id();
            let size = [
                job.physical_size[0].min(self.max_image_size).max(1),
                job.physical_size[1].min(self.max_image_size).max(1),
            ];
            let needs_new = self
                .surface_targets
                .get(id)
                .is_none_or(|existing| existing.size != size);
            if needs_new {
                let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("vitral gpu surface"),
                    size: wgpu::Extent3d {
                        width: size[0],
                        height: size[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: self.format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_SRC
                        | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                let view = texture.create_view(&Default::default());
                let bind_group = image_bind_group(
                    &self.device,
                    &self.image_layout,
                    &self.image_sampler,
                    &texture,
                );
                let bytes = u64::from(size[0]) * u64::from(size[1]) * 4;
                self.surface_targets.insert(
                    id,
                    SurfaceTarget {
                        _texture: texture,
                        view,
                        bind_group,
                        size,
                    },
                    bytes,
                );
            } else {
                self.surface_targets.use_key(id);
            }
            if let Some(target) = self.surface_targets.get(id) {
                let mut cx = GpuFrameContext {
                    device: &self.device,
                    queue: &self.queue,
                    encoder,
                    target: &target.view,
                    format: self.format,
                    physical_size: size,
                    logical_size: job.logical_size,
                    scale: job.scale,
                };
                job.surface.paint(&mut cx);
            }
        }
        self.surface_targets.evict(images::CACHE_BUDGET);
    }

    fn upload(&self, upload: &Upload) {
        let (texture, bytes_per_pixel) = match upload.kind {
            AtlasKind::Mask => (&self.mask_texture, 1),
            AtlasKind::Color => (&self.color_texture, 4),
        };
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: upload.slot.x,
                    y: upload.slot.y,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &upload.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(upload.slot.width * bytes_per_pixel),
                rows_per_image: Some(upload.slot.height),
            },
            wgpu::Extent3d {
                width: upload.slot.width,
                height: upload.slot.height,
                depth_or_array_layers: 1,
            },
        );
    }
}

fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("instances"),
        size: (capacity * std::mem::size_of::<Instance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

pub(crate) const BLUR_SHADER: &str = include_str!("blur.wgsl");

fn blur_pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> Blur {
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("blur layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("vitral blur shader"),
        source: wgpu::ShaderSource::Wgsl(BLUR_SHADER.into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("blur pipeline layout"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("vitral blur pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });
    // Past the edges, the edge is repeated.
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("blur"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    Blur {
        pipeline,
        layout,
        sampler,
        frames: Default::default(),
        copies: Default::default(),
    }
}

fn bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let texture = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("vitral layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            texture(1),
            texture(2),
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

pub(crate) const SHADER: &str = include_str!("shader.wgsl");

fn image_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("image layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

fn image_texture(device: &wgpu::Device, width: u32, height: u32, levels: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("image"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn image_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    texture: &wgpu::Texture,
) -> wgpu::BindGroup {
    let view = texture.create_view(&Default::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("image bindings"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

fn render_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    images: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("vitral shader"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("vitral pipeline layout"),
        bind_group_layouts: &[Some(layout), Some(images)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("vitral pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Instance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![
                    0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4,
                    4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4,
                ],
            })],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_shaders_parse_and_validate() {
        for shader in [super::SHADER, super::BLUR_SHADER] {
            let module = wgpu::naga::front::wgsl::parse_str(shader).expect("the shader parses");
            wgpu::naga::valid::Validator::new(
                wgpu::naga::valid::ValidationFlags::all(),
                wgpu::naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .expect("the shader is valid");
        }
    }

    #[test]
    fn images_report_pixels_inside_their_bounds() {
        let image = super::Image {
            width: 2,
            height: 1,
            pixels: vec![1, 2, 3, 4, 5, 6, 7, 8],
        };
        assert_eq!(image.pixel(1, 0), Some([5, 6, 7, 8]));
        assert_eq!(image.pixel(2, 0), None);
        assert_eq!(image.pixel(0, 1), None);
    }
}
