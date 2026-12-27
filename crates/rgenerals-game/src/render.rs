use std::{error::Error, sync::Arc};
use wgpu::util::DeviceExt;
use winit::window::Window;

/// The stock interface's creation resolution (`CREATIONRESOLUTION: 800 600`): the HUD,
/// picking and camera share this logical canvas, stretched to the window as
/// `GameWindowManager` scales layouts to the display resolution.
pub const WIDTH: f32 = 800.0;
pub const HEIGHT: f32 = 600.0;
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    position: [f32; 2],
    color: [f32; 4],
    uv: [f32; 2],
    /// 1 draws the texel as luminance (`Display::DRAW_IMAGE_GRAYSCALE`).
    gray: f32,
}
#[cfg(test)]
impl Vertex {
    pub fn uv(&self) -> [f32; 2] {
        self.uv
    }
    /// Back to logical canvas pixels.
    pub fn position(&self) -> [f32; 2] {
        [
            (self.position[0] + 1.0) / 2.0 * WIDTH,
            (1.0 - self.position[1]) / 2.0 * HEIGHT,
        ]
    }
}
#[derive(Default)]
pub struct Canvas {
    pub vertices: Vec<Vertex>,
    /// Screen offset of everything drawn (the moved control bar's windows).
    pub offset: [f32; 2],
    /// The scripts' camera fade and its value, drawn over the world under the HUD.
    pub fade: Option<(rgenerals_sim::scripts::FadeKind, f32)>,
    /// The tactical view's filter this frame, if on.
    pub view_filter: Option<crate::cinematic::ViewFilter>,
    /// Movie frames (`drawVideoBuffer`), each drawn after the first `after` vertices,
    /// in ascending `after`.
    pub videos: Vec<VideoDraw>,
    /// A clip rectangle (left, top, right, bottom) for quads, as a window's clip region.
    pub clip: Option<[f32; 4]>,
}
/// A movie's current frame stretched over a rectangle of the logical canvas.
pub struct VideoDraw {
    pub rect: [f32; 4],
    pub after: usize,
    pub frame: Arc<crate::movie::Frame>,
}
const WHITE_TEXEL: [f32; 2] = [
    0.5 / crate::ui_art::SIZE as f32,
    0.5 / crate::ui_art::HEIGHT as f32,
];
impl Canvas {
    fn push(&mut self, [px, py]: [f32; 2], color: [f32; 4], uv: [f32; 2], gray: bool) {
        let [px, py] = [px + self.offset[0], py + self.offset[1]];
        self.vertices.push(Vertex {
            position: [px / WIDTH * 2.0 - 1.0, 1.0 - py / HEIGHT * 2.0],
            color,
            uv,
            gray: f32::from(u8::from(gray)),
        });
    }
    fn quad(
        &mut self,
        [x, y, w, h]: [f32; 4],
        [u0, v0, u1, v1]: [f32; 4],
        color: [f32; 4],
        gray: bool,
    ) {
        let ([x, y, w, h], [u0, v0, u1, v1]) = match self.clip {
            None => ([x, y, w, h], [u0, v0, u1, v1]),
            Some([cx0, cy0, cx1, cy1]) => {
                let (left, right) = (x.max(cx0), (x + w).min(cx1));
                let (top, bottom) = (y.max(cy0), (y + h).min(cy1));
                if right <= left || bottom <= top {
                    return;
                }
                let u = |px: f32| u0 + (px - x) / w * (u1 - u0);
                let v = |py: f32| v0 + (py - y) / h * (v1 - v0);
                (
                    [left, top, right - left, bottom - top],
                    [u(left), v(top), u(right), v(bottom)],
                )
            }
        };
        for (p, uv) in [
            ([x, y], [u0, v0]),
            ([x + w, y], [u1, v0]),
            ([x, y + h], [u0, v1]),
            ([x, y + h], [u0, v1]),
            ([x + w, y], [u1, v0]),
            ([x + w, y + h], [u1, v1]),
        ] {
            self.push(p, color, uv, gray);
        }
    }
    pub fn fill(&mut self, rect: [f32; 4], color: [f32; 4]) {
        let [u, v] = WHITE_TEXEL;
        self.quad(rect, [u, v, u, v], color, false);
    }
    /// `Display::drawOpenRect` with a one pixel line.
    pub fn open_rect(&mut self, [x, y, w, h]: [f32; 4], color: [f32; 4]) {
        self.fill([x, y, w, 1.0], color);
        self.fill([x, y + h - 1.0, w, 1.0], color);
        self.fill([x, y + 1.0, 1.0, h - 2.0], color);
        self.fill([x + w - 1.0, y + 1.0, 1.0, h - 2.0], color);
    }
    pub fn triangle(&mut self, points: [[f32; 2]; 3], color: [f32; 4]) {
        for p in points {
            self.push(p, color, WHITE_TEXEL, false);
        }
    }
    /// `Display::drawLine`, shaded from `start` at `a` to `end` at `b`.
    pub fn line(&mut self, a: [f32; 2], b: [f32; 2], width: f32, start: [f32; 4], end: [f32; 4]) {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = dx.hypot(dy);
        if length == 0.0 {
            return;
        }
        let n = [-dy / length * width / 2.0, dx / length * width / 2.0];
        let corners = [
            [a[0] + n[0], a[1] + n[1]],
            [a[0] - n[0], a[1] - n[1]],
            [b[0] + n[0], b[1] + n[1]],
            [b[0] - n[0], b[1] - n[1]],
        ];
        for (i, color) in [
            (0, start),
            (1, start),
            (2, end),
            (2, end),
            (1, start),
            (3, end),
        ] {
            self.push(corners[i], color, WHITE_TEXEL, false);
        }
    }
    pub fn image(&mut self, rect: [f32; 4], uv: [f32; 4], [r, g, b]: [f32; 3]) {
        self.quad(rect, uv, [r, g, b, 1.0], false);
    }
    /// `Display::drawImage` with a color multiplier and alpha.
    pub fn image_rgba(&mut self, rect: [f32; 4], uv: [f32; 4], color: [f32; 4]) {
        self.quad(rect, uv, color, false);
    }
    /// `Display::drawOpenRect` one window pixel wide.
    pub fn open_rect_px(&mut self, [x, y, w, h]: [f32; 4], color: [f32; 4]) {
        let [px, py] = crate::text::pixel();
        self.fill([x, y, w, py], color);
        self.fill([x, y + h - py, w, py], color);
        self.fill([x, y + py, px, h - 2.0 * py], color);
        self.fill([x + w - px, y + py, px, h - 2.0 * py], color);
    }
    pub fn image_gray(&mut self, rect: [f32; 4], uv: [f32; 4]) {
        self.quad(rect, uv, [1.0; 4], true);
    }
    /// One line (or `\n`-separated lines) of `font` text with its top-left at `x, y`.
    pub fn text(&mut self, x: f32, y: f32, font: &crate::text::Font, text: &str, color: [f32; 4]) {
        for (rect, uv) in crate::text::quads(font, text, [x, y]) {
            self.quad(rect, uv, color, false);
        }
    }
    /// `W3DDisplayString::draw`: the drop color one window pixel down and right, then
    /// the text; an undefined (zero alpha) color draws nothing.
    pub fn text_dropped(
        &mut self,
        x: f32,
        y: f32,
        font: &crate::text::Font,
        text: &str,
        [color, drop]: [[f32; 4]; 2],
    ) {
        let pixel = crate::text::pixel();
        if drop[3] > 0.0 {
            self.text(x + pixel[0], y + pixel[1], font, text, drop);
        }
        if color[3] > 0.0 {
            self.text(x, y, font, text, color);
        }
    }
}
impl Canvas {
    /// `text_dropped` under `DisplayString::setClipRegion`'s horizontal extent: only
    /// the parts of the glyphs between `x0` and `x1`.
    pub fn text_dropped_clipped(
        &mut self,
        [x, y]: [f32; 2],
        font: &crate::text::Font,
        text: &str,
        [color, drop]: [[f32; 4]; 2],
        [x0, x1]: [f32; 2],
    ) {
        let pixel = crate::text::pixel();
        for (offset, color) in [(pixel, drop), ([0.0; 2], color)] {
            if color[3] <= 0.0 {
                continue;
            }
            let at = [x + offset[0], y + offset[1]];
            for ([rx, ry, rw, rh], [u0, v0, u1, v1]) in crate::text::quads(font, text, at) {
                let (left, right) = (rx.max(x0), (rx + rw).min(x1));
                if right <= left || rw <= 0.0 {
                    continue;
                }
                let u = |px: f32| u0 + (px - rx) / rw * (u1 - u0);
                self.quad(
                    [left, ry, right - left, rh],
                    [u(left), v0, u(right), v1],
                    color,
                    false,
                );
            }
        }
    }
}
/// Times whole frames on the GPU with two encoder timestamps. A frame is timed only
/// while the previous reading is not in flight, and each draw reports the latest
/// completed reading, so `gpu time` lags a frame or two (host timing only).
struct GpuTimer {
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    readback: wgpu::Buffer,
    /// Nanoseconds per tick.
    period: f64,
    /// 0 idle, 1 mapping, 2 mapped.
    state: Arc<std::sync::atomic::AtomicU8>,
    latest: Option<std::time::Duration>,
}
impl GpuTimer {
    const FEATURES: wgpu::Features =
        wgpu::Features::TIMESTAMP_QUERY.union(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(Self::FEATURES) {
            return None;
        }
        let buffer = |label, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: 16,
                usage,
                mapped_at_creation: false,
            })
        };
        use wgpu::BufferUsages as U;
        Some(Self {
            set: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("frame timestamps"),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            }),
            resolve: buffer("frame timestamps", U::QUERY_RESOLVE | U::COPY_SRC),
            readback: buffer("frame timestamp readback", U::COPY_DST | U::MAP_READ),
            period: f64::from(queue.get_timestamp_period()),
            state: Default::default(),
            latest: None,
        })
    }
    /// Collects a completed reading; returns the latest one.
    fn read(&mut self, device: &wgpu::Device) -> Option<std::time::Duration> {
        use std::sync::atomic::Ordering;
        if self.state.load(Ordering::Acquire) == 1 {
            let _ = device.poll(wgpu::PollType::Poll);
        }
        if self.state.load(Ordering::Acquire) == 2 {
            let ticks: [u64; 2] = {
                let view = self.readback.slice(..).get_mapped_range();
                bytemuck::pod_read_unaligned(&view)
            };
            self.readback.unmap();
            self.state.store(0, Ordering::Release);
            let nanos = ticks[1].saturating_sub(ticks[0]) as f64 * self.period;
            self.latest = Some(std::time::Duration::from_nanos(nanos as u64));
        }
        self.latest
    }
    /// Starts timing this frame unless a reading is in flight.
    fn begin(&mut self, encoder: &mut wgpu::CommandEncoder) -> bool {
        let idle = self.state.load(std::sync::atomic::Ordering::Acquire) == 0;
        if idle {
            encoder.write_timestamp(&self.set, 0);
        }
        idle
    }
    fn end(&self, encoder: &mut wgpu::CommandEncoder) {
        encoder.write_timestamp(&self.set, 1);
        encoder.resolve_query_set(&self.set, 0..2, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.readback, 0, 16);
    }
    /// After submitting a timed frame: maps its reading.
    fn map(&self) {
        use std::sync::atomic::Ordering;
        self.state.store(1, Ordering::Release);
        let state = self.state.clone();
        self.readback
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                // A failed mapping leaves the buffer unmapped; try again next frame.
                state.store(if result.is_ok() { 2 } else { 0 }, Ordering::Release);
            });
    }
}

/// Where frames go: the window, or (benchmarks) an offscreen texture.
enum Target {
    Window {
        window: Arc<Window>,
        surface: wgpu::Surface<'static>,
    },
    #[cfg(test)]
    Texture(wgpu::Texture),
}
pub struct Renderer {
    instance: wgpu::Instance,
    /// The last `draw`'s phases (host timing only).
    pub laps: crate::perf::Laps,
    target: Target,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    /// W3DStatusCircle's screen fade: add, subtract, saturate and multiply blends.
    fades: [wgpu::RenderPipeline; 4],
    hud_images: wgpu::BindGroup,
    /// ScreenBWFilter's monochrome pass and the view it draws from (rendered to a
    /// texture while the filter is on), with its size.
    monochrome: wgpu::RenderPipeline,
    /// ScreenMotionBlurFilter's opaque image, alpha copies and saturated copies.
    blur: [wgpu::RenderPipeline; 3],
    filter_target: Option<(wgpu::Texture, wgpu::TextureView, wgpu::BindGroup, [u32; 2])>,
    /// The HUD atlas, whose bottom band takes the glyphs `text` rasterizes.
    hud_texture: wgpu::Texture,
    /// The last movie frame uploaded: its serial, texture and bind group.
    /// A texture per video slot, rewritten when its frame's serial changes.
    videos: Vec<(u64, wgpu::Texture, wgpu::BindGroup)>,
    terrain: Option<crate::terrain::Gpu>,
    /// GPU frame time from timestamp queries, where the device supports them.
    timer: Option<GpuTimer>,
    pub adapter: String,
    /// `takeScreenShot`: copy the next drawn frame back (F12).
    pub capture: bool,
    /// The last captured frame: width, height and top-down RGB rows.
    pub captured: Option<(u32, u32, Vec<u8>)>,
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
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("rgenerals game client"),
                required_features: adapter.features() & GpuTimer::FEATURES,
                ..Default::default()
            })
            .await?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("no supported surface configuration")?;
        // F12 screenshots copy the frame back where the surface allows it.
        let caps = surface.get_capabilities(&adapter);
        if caps.usages.contains(wgpu::TextureUsages::COPY_SRC) {
            config.usage |= wgpu::TextureUsages::COPY_SRC;
        }
        // D3D8 writes shaded texels to the screen without gamma encoding. Skip formats
        // that need device features (16-bit normalized HDR surfaces) the device lacks.
        config.format = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(|format| {
                !format.is_srgb() && device.features().contains(format.required_features())
            })
            .unwrap_or(config.format);
        surface.configure(&device, &config);
        let target = Target::Window { window, surface };
        Ok(Self::with(
            instance, target, &adapter, device, queue, config,
        ))
    }
    /// Renders into a `width` x `height` texture instead of a window, so a benchmark
    /// can time the real GPU path without showing anything.
    #[cfg(test)]
    pub async fn offscreen(width: u32, height: u32) -> Result<Self, Box<dyn Error>> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("rgenerals offscreen game client"),
                required_features: adapter.features() & GpuTimer::FEATURES,
                ..Default::default()
            })
            .await?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: wgpu::TextureFormat::Bgra8Unorm,
            width,
            height,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen frame"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let target = Target::Texture(texture);
        Ok(Self::with(
            instance, target, &adapter, device, queue, config,
        ))
    }
    /// Blocks until the GPU finished every submitted frame.
    #[cfg(test)]
    pub fn wait(&self) {
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
    }
    fn with(
        instance: wgpu::Instance,
        target: Target,
        adapter: &wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
        config: wgpu::SurfaceConfiguration,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("diagnostic scene"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let hud_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("HUD images"),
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
        });
        crate::text::set_screen([config.width, config.height]);
        let (hud_texture, hud_images) =
            upload_art(&device, &queue, &hud_layout, &crate::ui_art::Art::default());
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("HUD"),
            bind_group_layouts: &[Some(&hud_layout)],
            immediate_size: 0,
        });
        let make_with = |label: &str, blend: wgpu::BlendState, entry: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0=>Float32x2,1=>Float32x4,2=>Float32x2,3=>Float32],
                }],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
        };
        let make = |label: &str, blend| make_with(label, blend, "fs_main");
        let pipeline = make("interface quads", wgpu::BlendState::ALPHA_BLENDING);
        let monochrome = make_with(
            "monochrome filter",
            wgpu::BlendState::REPLACE,
            "fs_monochrome",
        );
        let copies = |dst_factor| wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let blur = [
            make_with("motion blur image", wgpu::BlendState::REPLACE, "fs_blur"),
            make_with(
                "motion blur copies",
                copies(wgpu::BlendFactor::OneMinusSrcAlpha),
                "fs_blur",
            ),
            make_with(
                "motion blur saturate",
                copies(wgpu::BlendFactor::One),
                "fs_blur",
            ),
        ];
        let fade = |src_factor, dst_factor, operation| wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor,
                dst_factor,
                operation,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        use wgpu::{BlendFactor as F, BlendOperation as O};
        let fades = [
            make("fade add", fade(F::One, F::One, O::Add)),
            make("fade subtract", fade(F::One, F::One, O::ReverseSubtract)),
            make("fade saturate", fade(F::Dst, F::Src, O::Add)),
            make("fade multiply", fade(F::Zero, F::Src, O::Add)),
        ];
        let timer = GpuTimer::new(&device, &queue);
        Self {
            laps: Default::default(),
            terrain: None,
            instance,
            target,
            device,
            queue,
            config,
            pipeline,
            fades,
            hud_images,
            monochrome,
            blur,
            filter_target: None,
            hud_texture,
            videos: Vec::new(),
            timer,
            adapter: adapter.get_info().name,
            capture: false,
            captured: None,
        }
    }
    /// Uploads a window art atlas (the shell's, or a game's at `set_terrain`).
    pub fn set_art(&mut self, art: &crate::ui_art::Art) {
        (self.hud_texture, self.hud_images) = upload_art(
            &self.device,
            &self.queue,
            &self.pipeline.get_bind_group_layout(0),
            art,
        );
        crate::text::mark_dirty();
    }
    /// Leaves the 3D world (the shell draws windows only).
    pub fn clear_terrain(&mut self) {
        self.terrain = None;
    }
    pub fn set_terrain(&mut self, view: &crate::terrain::View) {
        self.set_art(&view.art);
        self.terrain = Some(crate::terrain::Gpu::new(
            &self.device,
            &self.queue,
            self.config.format,
            self.config.width,
            self.config.height,
            view,
        ));
    }
    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            if let Some(t) = &mut self.terrain {
                t.resize(&self.device, width, height);
            }
            self.config.width = width;
            self.config.height = height;
            crate::text::set_screen([width, height]);
            match &self.target {
                Target::Window { surface, .. } => surface.configure(&self.device, &self.config),
                #[cfg(test)]
                Target::Texture(_) => {}
            }
        }
    }
    pub fn logical_position(&self, x: f64, y: f64) -> [f32; 2] {
        [
            x as f32 * WIDTH / self.config.width as f32,
            y as f32 * HEIGHT / self.config.height as f32,
        ]
    }
    /// The window size in pixels; its ratio is the 3D camera's aspect (`W3DView::setWidth`).
    pub fn size(&self) -> [f32; 2] {
        [self.config.width as f32, self.config.height as f32]
    }
    pub fn draw(
        &mut self,
        canvas: &Canvas,
        scene: Option<(&crate::terrain::Camera, crate::terrain::ModelFrame<'_>)>,
    ) -> Result<bool, Box<dyn Error>> {
        self.laps.start();
        let (frame, suboptimal) = match &mut self.target {
            Target::Window { window, surface } => {
                let acquired = surface.get_current_texture();
                match acquired {
                    wgpu::CurrentSurfaceTexture::Success(frame) => (Some(frame), false),
                    wgpu::CurrentSurfaceTexture::Suboptimal(frame) => (Some(frame), true),
                    wgpu::CurrentSurfaceTexture::Outdated => {
                        surface.configure(&self.device, &self.config);
                        return Ok(false);
                    }
                    wgpu::CurrentSurfaceTexture::Lost => {
                        *surface = self.instance.create_surface(window.clone())?;
                        surface.configure(&self.device, &self.config);
                        return Ok(false);
                    }
                    wgpu::CurrentSurfaceTexture::Timeout
                    | wgpu::CurrentSurfaceTexture::Occluded => {
                        return Ok(false);
                    }
                    wgpu::CurrentSurfaceTexture::Validation => {
                        return Err("surface validation failed".into());
                    }
                }
            }
            #[cfg(test)]
            Target::Texture(_) => (None, false),
        };
        self.laps.lap("acquire");
        let view = match (&frame, &self.target) {
            (Some(frame), _) => frame.texture.create_view(&Default::default()),
            #[cfg(test)]
            (None, Target::Texture(texture)) => texture.create_view(&Default::default()),
            _ => unreachable!("a window frame is always acquired"),
        };
        if let Some(band) = crate::text::take_upload() {
            let size = crate::ui_art::SIZE;
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: crate::text::TOP,
                        z: 0,
                    },
                    ..self.hud_texture.as_image_copy()
                },
                &band,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(size * 4),
                    rows_per_image: Some(crate::text::ROWS),
                },
                wgpu::Extent3d {
                    width: size,
                    height: crate::text::ROWS,
                    depth_or_array_layers: 1,
                },
            );
        }
        let buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("game client frame geometry"),
                contents: bytemuck::cast_slice(&canvas.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            });
        if let Some(timer) = &mut self.timer
            && let Some(spent) = timer.read(&self.device)
        {
            self.laps.add("gpu time", spent);
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let timed = self.timer.as_mut().is_some_and(|t| t.begin(&mut encoder));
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
        // W3DView::draw: a view filter renders the scene to a texture, then its
        // postRender draws that over the view rectangle.
        let filter = canvas
            .view_filter
            .filter(|_| self.terrain.is_some() && scene.is_some());
        // ScreenDefaultFilter renders the scene to a texture while heat smudges show.
        let smudged = self.terrain.is_some()
            && scene
                .as_ref()
                .is_some_and(|(_, m)| m.particles.1.iter().any(|b| b.smudge));
        let offscreen = filter.is_some() || smudged;
        let size = [self.config.width, self.config.height];
        let fresh = offscreen && self.filter_target.as_ref().is_none_or(|t| t.3 != size);
        // A motion blur step's `m_skipRender` keeps the last rendered scene (a new
        // texture has none to keep).
        let skip = !fresh
            && matches!(
                filter,
                Some(crate::cinematic::ViewFilter::MotionBlur { skip: true, .. })
            );
        if fresh {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("view filter target"),
                size: wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.config.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let target = texture.create_view(&Default::default());
            let sampler = self.device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            });
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("view filter source"),
                layout: &self.monochrome.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&target),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                ],
            });
            self.filter_target = Some((texture, target, group, size));
        }
        if let (Some(terrain), Some((camera, models))) = (&mut self.terrain, scene) {
            let target = match (offscreen, &self.filter_target) {
                (true, Some((texture, target, _, _))) if skip => (target, Some(texture)),
                (true, Some((texture, target, _, _))) => {
                    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("view filter clear"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: target,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        ..Default::default()
                    });
                    (target, Some(texture))
                }
                _ => (&view, None),
            };
            if !skip {
                terrain.draw(
                    &mut encoder,
                    (&self.device, &self.queue),
                    target,
                    camera,
                    models,
                    &mut self.laps,
                );
            }
            if let (true, Some((_, _, group, _))) = (offscreen, &self.filter_target) {
                use crate::cinematic::ViewFilter;
                // The filters' postRender quads over the view, their texels mapped
                // 1:1 to the display before any zoom about the display's center.
                let rows = camera.view_rows();
                let mut quad = Canvas::default();
                let mut draws: Vec<(&wgpu::RenderPipeline, std::ops::Range<u32>)> = vec![];
                let mut add = |pipeline, [su, sv]: [f32; 2], [cu, cv]: [f32; 2], color| {
                    let u = |v: f32| (v - cu) * su + cu;
                    let v = |x: f32| (x - cv) * sv + cv;
                    let start = quad.vertices.len() as u32;
                    let uv = [u(0.0), v(0.0), u(1.0), v(rows / HEIGHT)];
                    quad.quad([0.0, 0.0, WIDTH, rows], uv, color, false);
                    draws.push((pipeline, start..quad.vertices.len() as u32));
                };
                const CENTER: [f32; 2] = [0.5, 0.5];
                match filter {
                    // ScreenDefaultFilter::postRender: the texture drawn opaque.
                    None => add(&self.blur[0], [1.0; 2], CENTER, [1.0; 4]),
                    // FM_VIEW_BW_BLACK_AND_WHITE multiplies by white.
                    Some(ViewFilter::BlackWhite(value)) => {
                        add(&self.monochrome, [1.0; 2], CENTER, [1.0, 1.0, 1.0, value]);
                    }
                    Some(ViewFilter::MotionBlur {
                        count,
                        additive,
                        pan,
                        ..
                    }) => {
                        // The image zooms by sqrt(1 - count / 60 * 0.9); up to 30 copies
                        // each zoom further (0.99, saturated 0.98) at alpha 0x15
                        // (saturated 0x09, more past 30 and at the peak). A pan draws
                        // the image unzoomed and stretches its copies about the pan's
                        // center (u by 0.006 more); one without a prior scroll has no
                        // direction, so it draws the image alone.
                        let center = pan.unwrap_or(CENTER);
                        let mut scale = if pan.is_some() {
                            1.0
                        } else {
                            (1.0 - count as f32 / 60.0 * 0.9).sqrt()
                        };
                        let mut stretch = scale;
                        add(&self.blur[0], [stretch, scale], center, [1.0; 4]);
                        let limit = match pan {
                            Some(c) if !c[0].is_finite() || !c[1].is_finite() => 0,
                            _ => count.clamp(0, 30),
                        };
                        let mut alpha = if additive { 0x09 } else { 0x15 };
                        if additive && count > limit {
                            alpha += (count - limit) / 5;
                        }
                        if additive && count == 60 {
                            alpha += 60;
                        }
                        let copies = &self.blur[if additive { 2 } else { 1 }];
                        let factor = if additive { 0.98 } else { 0.99 };
                        let extra = if pan.is_some() { 0.006 } else { 0.0 };
                        for _ in 0..limit {
                            scale *= factor;
                            stretch *= factor + extra;
                            let color = [1.0, 1.0, 1.0, alpha as f32 / 255.0];
                            add(copies, [stretch, scale], center, color);
                        }
                    }
                }
                let vertices = self
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("view filter quad"),
                        contents: bytemuck::cast_slice(&quad.vertices),
                        usage: wgpu::BufferUsages::VERTEX,
                    });
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("view filter"),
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
                pass.set_bind_group(0, group, &[]);
                pass.set_vertex_buffer(0, vertices.slice(..));
                for (pipeline, range) in draws {
                    pass.set_pipeline(pipeline);
                    pass.draw(range, 0..1);
                }
            }
        }
        if let Some((kind, value)) = canvas.fade {
            use rgenerals_sim::scripts::FadeKind;
            // The fade's vertex color: 255 * value in each channel.
            let v = (255.0 * value) as i32 as f32 / 255.0;
            let mut quad = Canvas::default();
            quad.fill([0.0, 0.0, WIDTH, HEIGHT], [v, v, v, 1.0]);
            let vertices = self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("screen fade"),
                    contents: bytemuck::cast_slice(&quad.vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                });
            let (index, draws) = match kind {
                FadeKind::Add => (0, 1),
                FadeKind::Subtract => (1, 1),
                // "4x multiply": the 2x blend drawn twice.
                FadeKind::Saturate => (2, 2),
                FadeKind::Multiply => (3, 1),
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("screen fade"),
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
            pass.set_pipeline(&self.fades[index]);
            pass.set_bind_group(0, &self.hud_images, &[]);
            pass.set_vertex_buffer(0, vertices.slice(..));
            for _ in 0..draws {
                pass.draw(0..quad.vertices.len() as u32, 0..1);
            }
        }
        self.videos.truncate(canvas.videos.len());
        let mut videos = Vec::new();
        for (slot, v) in canvas.videos.iter().enumerate() {
            let f = &v.frame;
            let current = self.videos.get(slot).is_some_and(|(serial, texture, _)| {
                *serial == f.serial && texture.width() == f.width && texture.height() == f.height
            });
            if !current {
                let reuse = self
                    .videos
                    .get(slot)
                    .filter(|(_, t, _)| t.width() == f.width && t.height() == f.height)
                    .map(|(_, t, g)| (t.clone(), g.clone()));
                let (texture, group) = match reuse {
                    Some((texture, group)) => {
                        write_rgba(&self.queue, &texture, &f.rgba);
                        (texture, group)
                    }
                    None => upload_rgba(
                        &self.device,
                        &self.queue,
                        &self.pipeline.get_bind_group_layout(0),
                        [f.width, f.height],
                        &f.rgba,
                    ),
                };
                let entry = (f.serial, texture, group);
                match self.videos.get_mut(slot) {
                    Some(old) => *old = entry,
                    None => self.videos.push(entry),
                }
            }
            let mut quad = Canvas::default();
            quad.quad(v.rect, [0.0, 0.0, 1.0, 1.0], [1.0; 4], false);
            let buffer = self
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("movie frame"),
                    contents: bytemuck::cast_slice(&quad.vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                });
            videos.push((v.after.min(canvas.vertices.len()) as u32, buffer));
        }
        if !canvas.vertices.is_empty() || !videos.is_empty() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("game client"),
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
            pass.set_pipeline(&self.pipeline);
            let count = canvas.vertices.len() as u32;
            let mut drawn = 0;
            for ((after, quad), (_, _, group)) in videos.iter().zip(&self.videos) {
                let after = (*after).max(drawn);
                if after > drawn {
                    pass.set_bind_group(0, &self.hud_images, &[]);
                    pass.set_vertex_buffer(0, buffer.slice(..));
                    pass.draw(drawn..after, 0..1);
                    drawn = after;
                }
                pass.set_bind_group(0, group, &[]);
                pass.set_vertex_buffer(0, quad.slice(..));
                pass.draw(0..6, 0..1);
            }
            if drawn < count {
                pass.set_bind_group(0, &self.hud_images, &[]);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(drawn..count, 0..1);
            }
        }
        if let (Some(timer), true) = (&self.timer, timed) {
            timer.end(&mut encoder);
        }
        let texture = match (&frame, &self.target) {
            (Some(frame), _) => Some(&frame.texture),
            #[cfg(test)]
            (None, Target::Texture(texture)) => Some(texture),
            _ => None,
        };
        let capture = std::mem::take(&mut self.capture)
            .then_some(texture)
            .flatten()
            .filter(|t| t.usage().contains(wgpu::TextureUsages::COPY_SRC))
            .map(|t| {
                let (width, height) = (t.width(), t.height());
                let texel = t.format().block_copy_size(None).unwrap_or(4);
                let row = (width * texel).div_ceil(256) * 256;
                let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("screenshot"),
                    size: u64::from(row * height),
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                });
                encoder.copy_texture_to_buffer(
                    t.as_image_copy(),
                    wgpu::TexelCopyBufferInfo {
                        buffer: &buffer,
                        layout: wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(row),
                            rows_per_image: Some(height),
                        },
                    },
                    t.size(),
                );
                (buffer, width, height, row)
            });
        self.laps.lap("encode");
        self.queue.submit([encoder.finish()]);
        if let Some(terrain) = &mut self.terrain {
            terrain.belt.recall();
        }
        if let Some((buffer, width, height, row)) = capture {
            buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
            let format = self.config.format;
            let texel = format.block_copy_size(None).unwrap_or(4);
            let data = buffer.slice(..).get_mapped_range();
            let mut rgb = Vec::with_capacity((width * height * 3) as usize);
            for y in 0..height {
                let line = &data[(y * row) as usize..][..(width * texel) as usize];
                for p in line.chunks(texel as usize) {
                    rgb.extend(texel_rgb(format, p));
                }
            }
            drop(data);
            buffer.unmap();
            self.captured = Some((width, height, rgb));
        }
        self.laps.lap("submit");
        if let (Some(timer), true) = (&self.timer, timed) {
            timer.map();
        }
        if let (Some(frame), Target::Window { window, surface }) = (frame, &self.target) {
            window.pre_present_notify();
            frame.present();
            if suboptimal {
                surface.configure(&self.device, &self.config);
            }
        }
        self.laps.lap("present");
        Ok(true)
    }
}

/// One captured surface texel as 8-bit RGB: the 8-bit RGBA and BGRA orders, the
/// packed 10-bit `Rgb10a2Unorm` (red in the low bits) and half-float `Rgba16Float`
/// that a window surface may use.
fn texel_rgb(format: wgpu::TextureFormat, p: &[u8]) -> [u8; 3] {
    use wgpu::TextureFormat as F;
    let unit = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    match format {
        F::Bgra8Unorm | F::Bgra8UnormSrgb => [p[2], p[1], p[0]],
        F::Rgb10a2Unorm => {
            let v = u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
            [0, 10, 20].map(|shift| ((v >> shift & 1023) >> 2) as u8)
        }
        F::Rgba16Float => [0, 2, 4].map(|i| unit(half(u16::from_le_bytes([p[i], p[i + 1]])))),
        _ => [p[0], p[1], p[2]],
    }
}
/// An IEEE half-precision float.
fn half(h: u16) -> f32 {
    let (sign, exponent, mantissa) = (h >> 15, i32::from(h >> 10 & 31), f32::from(h & 1023));
    let magnitude = match exponent {
        0 => mantissa * 2f32.powi(-24),
        31 => f32::INFINITY,
        e => (1.0 + mantissa / 1024.0) * 2f32.powi(e - 15),
    };
    if sign == 1 { -magnitude } else { magnitude }
}

fn upload_art(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    art: &crate::ui_art::Art,
) -> (wgpu::Texture, wgpu::BindGroup) {
    let size = [crate::ui_art::SIZE, crate::ui_art::HEIGHT];
    upload_rgba(device, queue, layout, size, &art.rgba)
}
fn write_rgba(queue: &wgpu::Queue, texture: &wgpu::Texture, rgba: &[u8]) {
    queue.write_texture(
        texture.as_image_copy(),
        rgba,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(texture.width() * 4),
            rows_per_image: Some(texture.height()),
        },
        texture.size(),
    );
}
/// An RGBA image as a linearly filtered texture in the HUD layout's bind group.
fn upload_rgba(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    [width, height]: [u32; 2],
    rgba: &[u8],
) -> (wgpu::Texture, wgpu::BindGroup) {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("HUD image"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    write_rgba(queue, &texture, rgba);
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("HUD images"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(
                    &texture.create_view(&Default::default()),
                ),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    });
    (texture, group)
}

#[cfg(test)]
mod tests {
    /// Synthetic: an F12 capture decodes each surface format's texels to the same
    /// orange, where reading a packed 10-bit texel as RGBA8 scrambled the colors.
    #[test]
    fn screenshot_texels_decode_every_surface_format() {
        use wgpu::TextureFormat as F;
        let orange = [255, 128, 0];
        assert_eq!(super::texel_rgb(F::Rgba8Unorm, &[255, 128, 0, 255]), orange);
        assert_eq!(super::texel_rgb(F::Bgra8Unorm, &[0, 128, 255, 255]), orange);
        let packed: u32 = 1023 | 513 << 10 | 3 << 30;
        assert_eq!(
            super::texel_rgb(F::Rgb10a2Unorm, &packed.to_le_bytes()),
            orange
        );
        // Half floats 1.0, 0.5, 0.0 and alpha 1.0.
        let half = [0x3c00u16, 0x3800, 0, 0x3c00]
            .map(u16::to_le_bytes)
            .concat();
        assert_eq!(super::texel_rgb(F::Rgba16Float, &half), orange);
    }
    /// Synthetic: clipped text keeps only the glyph parts inside the extent, with
    /// their texture coordinates cut to match.
    #[test]
    fn clipped_text_cuts_glyphs_at_the_extent() {
        let font = crate::text::Font {
            name: "Arial".into(),
            size: 12,
            bold: false,
        };
        let quads = crate::text::quads(&font, "Hi", [0.0, 0.0]);
        // Only with an Arial face installed.
        let Some(&([rx, _, rw, _], _)) = quads.first() else {
            return;
        };
        let mut c = super::Canvas::default();
        let cut = rx + rw / 2.0;
        c.text_dropped_clipped([0.0, 0.0], &font, "Hi", [[1.0; 4], [0.0; 4]], [rx, cut]);
        let xs: Vec<f32> = c.vertices.iter().map(|v| v.position()[0]).collect();
        assert!(!xs.is_empty());
        assert!(
            xs.iter().all(|&x| x >= rx - 1e-3 && x <= cut + 1e-3),
            "{xs:?}"
        );
    }
}
