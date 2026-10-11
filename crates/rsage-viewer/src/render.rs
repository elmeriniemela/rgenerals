use std::{error::Error, sync::Arc};
use wgpu::util::DeviceExt;
use winit::window::Window;

pub const WIDTH: f32 = 1200.0;
pub const HEIGHT: f32 = 800.0;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    position: [f32; 2],
    color: [f32; 3],
}
#[derive(Default)]
pub struct Canvas {
    pub vertices: Vec<Vertex>,
}
impl Canvas {
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 3]) {
        for [px, py] in [
            [x, y],
            [x + w, y],
            [x, y + h],
            [x, y + h],
            [x + w, y],
            [x + w, y + h],
        ] {
            self.vertices.push(Vertex {
                position: [px / WIDTH * 2.0 - 1.0, 1.0 - py / HEIGHT * 2.0],
                color,
            });
        }
    }
    pub fn text(&mut self, x: f32, y: f32, size: f32, text: &str, color: [f32; 3]) {
        for (index, ch) in text.to_ascii_uppercase().chars().enumerate() {
            let rows = crate::font::glyph(ch);
            for (row, bits) in rows.into_iter().enumerate() {
                for col in 0..5 {
                    if bits & (1 << (4 - col)) != 0 {
                        self.rect(
                            x + (index as f32 * 6.0 + col as f32) * size,
                            y + row as f32 * size,
                            size,
                            size,
                            color,
                        );
                    }
                }
            }
        }
    }
}

pub struct Renderer {
    instance: wgpu::Instance,
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    terrain: Option<crate::terrain::Gpu>,
    pub adapter: String,
}
impl Renderer {
    pub async fn new(window: Arc<Window>) -> Result<Self, Box<dyn Error>> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(window.clone())?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await?;
        let adapter_name = adapter.get_info().name;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("rsage viewer"),
                ..Default::default()
            })
            .await?;
        let size = window.inner_size();
        let config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("no supported surface configuration")?;
        surface.configure(&device, &config);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("diagnostic scene"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("diagnostic quads"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0=>Float32x2,1=>Float32x3],
                }],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(config.format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        Ok(Self {
            terrain: None,
            instance,
            window,
            surface,
            device,
            queue,
            config,
            pipeline,
            adapter: adapter_name,
        })
    }
    pub fn set_terrain(&mut self, view: &crate::terrain::View) {
        self.terrain = Some(crate::terrain::Gpu::new(
            &self.device,
            &self.queue,
            self.config.format,
            self.config.width,
            self.config.height,
            &view.map.terrain,
            view.model.as_ref().zip(view.model_plan.as_ref()),
        ));
    }
    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            if let Some(t) = &mut self.terrain {
                t.resize(&self.device, width, height);
            }
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
        }
    }
    pub fn logical_position(&self, x: f64, y: f64) -> [f32; 2] {
        let (scale, ox, oy) = self.viewport();
        [(x as f32 - ox) / scale, (y as f32 - oy) / scale]
    }
    fn viewport(&self) -> (f32, f32, f32) {
        let scale = (self.config.width as f32 / WIDTH).min(self.config.height as f32 / HEIGHT);
        (
            scale,
            (self.config.width as f32 - WIDTH * scale) / 2.0,
            (self.config.height as f32 - HEIGHT * scale) / 2.0,
        )
    }
    pub fn draw(
        &mut self,
        canvas: &Canvas,
        camera: Option<&crate::terrain::Camera>,
        instances: &[crate::terrain::Instance],
        animation_vertices: Option<&[crate::model::Vertex]>,
    ) -> Result<bool, Box<dyn Error>> {
        let (frame, suboptimal) = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => (frame, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => (frame, true),
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                self.surface = self.instance.create_surface(self.window.clone())?;
                self.surface.configure(&self.device, &self.config);
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err("surface validation failed".into());
            }
        };
        let view = frame.texture.create_view(&Default::default());
        let buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("viewer frame geometry"),
                contents: bytemuck::cast_slice(&canvas.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let _clear = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("background"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.018,
                            g: 0.025,
                            b: 0.038,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
        }
        let viewport = self.viewport();
        if let (Some(terrain), Some(camera)) = (&mut self.terrain, camera) {
            terrain.draw(
                &mut encoder,
                (&self.device, &self.queue),
                &view,
                camera,
                viewport,
                crate::terrain::ModelFrame {
                    instances,
                    vertices: animation_vertices,
                },
            );
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("viewer"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            let (scale, x, y) = self.viewport();
            pass.set_viewport(x, y, WIDTH * scale, HEIGHT * scale, 0.0, 1.0);
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..canvas.vertices.len() as u32, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        self.window.pre_present_notify();
        frame.present();
        if suboptimal {
            self.surface.configure(&self.device, &self.config);
        }
        Ok(true)
    }
}
