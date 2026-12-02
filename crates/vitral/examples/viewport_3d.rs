//! Application-owned `wgpu` viewport composited inside a Vitral UI.
//!
//! Run with: `cargo run -p vitral --example viewport_3d`

use std::{cell::Cell, rc::Rc, time::Instant};
use vitral::{prelude::*, render::wgpu};

const TRIANGLE_WGSL: &str = r#"
struct Uniforms { angle: f32, _p0: f32, _p1: f32, _p2: f32 };
@group(0) @binding(0) var<uniform> u: Uniforms;

struct Out {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec3<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> Out {
    var pts = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 0.65),
        vec2<f32>(-0.6, -0.45),
        vec2<f32>(0.6, -0.45),
    );
    var cols = array<vec3<f32>, 3>(
        vec3<f32>(1.0, 0.3, 0.4),
        vec3<f32>(0.2, 0.85, 0.6),
        vec3<f32>(0.25, 0.55, 1.0),
    );
    let p = pts[idx];
    let c = cos(u.angle);
    let s = sin(u.angle);
    let rot = vec2<f32>(p.x * c - p.y * s, p.x * s + p.y * c);
    var out: Out;
    out.pos = vec4<f32>(rot, 0.0, 1.0);
    out.color = cols[idx];
    return out;
}

@fragment
fn fs_main(in: Out) -> @location(0) vec4<f32> {
    return vec4<f32>(in.color, 1.0);
}
"#;

struct SpinningTriangle {
    pipeline: Option<wgpu::RenderPipeline>,
    uniform_buffer: Option<wgpu::Buffer>,
    bind_group: Option<wgpu::BindGroup>,
    started: Instant,
    manual_angle: Rc<Cell<f32>>,
    spinning: Signal<bool>,
}

impl GpuPainter for SpinningTriangle {
    fn paint(&mut self, cx: &mut GpuFrameContext<'_>) {
        if self.pipeline.is_none() {
            let shader = cx
                .device
                .create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: Some("triangle shader"),
                    source: wgpu::ShaderSource::Wgsl(TRIANGLE_WGSL.into()),
                });
            let uniform_buffer = cx.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("angle uniform"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bgl = cx
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("angle bgl"),
                    entries: &[wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    }],
                });
            let bind_group = cx.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("angle bg"),
                layout: &bgl,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                }],
            });
            let layout = cx
                .device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("triangle layout"),
                    bind_group_layouts: &[Some(&bgl)],
                    immediate_size: 0,
                });
            let pipeline = cx
                .device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("triangle pipeline"),
                    layout: Some(&layout),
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
                            format: cx.format,
                            blend: Some(wgpu::BlendState::REPLACE),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    multiview_mask: None,
                    cache: None,
                });
            self.pipeline = Some(pipeline);
            self.uniform_buffer = Some(uniform_buffer);
            self.bind_group = Some(bind_group);
        }

        let angle = if self.spinning.get_untracked() {
            self.started.elapsed().as_secs_f32() * 1.2 + self.manual_angle.get()
        } else {
            self.manual_angle.get()
        };
        let bytes: [u8; 16] = [angle, 0.0, 0.0, 0.0]
            .iter()
            .flat_map(|f| f.to_ne_bytes())
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        cx.queue
            .write_buffer(self.uniform_buffer.as_ref().unwrap(), 0, &bytes);

        let mut pass = cx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("viewport 3d pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: cx.target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.07,
                        g: 0.09,
                        b: 0.14,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(self.pipeline.as_ref().unwrap());
        pass.set_bind_group(0, self.bind_group.as_ref().unwrap(), &[]);
        pass.draw(0..3, 0..1);
    }
}

fn main() -> vitral::Result {
    App::new()
        .window(
            WindowOptions::new("Vitral — Custom wgpu Viewport").size(720.0, 480.0),
            viewport_app,
        )
        .run()
}

fn viewport_app() -> impl View {
    let spinning = signal(true);
    let handle = GpuSurfaceHandle::new();
    let manual_angle = Rc::new(Cell::new(0.0_f32));
    let step_angle = manual_angle.clone();

    column((
        row((
            text("Custom wgpu Surface").font_size(16.0),
            empty().grow(1.0),
            button(text(move || if spinning.get() { "Pause" } else { "Play" }))
                .on_click(move || spinning.update(|s| *s = !*s)),
            button("Step +15°").on_click(move || {
                step_angle.set(step_angle.get() + 15.0_f32.to_radians());
                handle.request_redraw();
            }),
        ))
        .gap(10.0)
        .align_items(Align::Center),
        gpu_surface(SpinningTriangle {
            pipeline: None,
            uniform_buffer: None,
            bind_group: None,
            started: Instant::now(),
            manual_angle,
            spinning,
        })
        .continuous(move || spinning.get())
        .surface_handle(handle)
        .corner_radius(14.0)
        .grow(1.0),
    ))
    .gap(12.0)
    .padding(16.0)
    .size(Length::Percent(1.0), Length::Percent(1.0))
}
