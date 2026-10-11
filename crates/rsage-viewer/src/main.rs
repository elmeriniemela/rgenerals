mod font;
mod playback;
mod render;
mod scene;
mod terrain;

use clap::Parser;
use playback::Playback;
use render::Renderer;
use scene::Action;
use std::{
    error::Error,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};
#[derive(Parser)]
#[command(about = "Live scenario playback and stock terrain/model inspection")]
struct Args {
    #[arg(long)]
    profile: PathBuf,
    #[arg(conflicts_with = "map")]
    scenario: Option<PathBuf>,
    #[arg(long, conflicts_with = "paused")]
    map: Option<String>,
    #[arg(
        long,
        requires = "map",
        help = "Place an untextured W3D base pose on the map"
    )]
    model: Option<String>,
    #[arg(long, help = "Start paused for inspection/single stepping")]
    paused: bool,
    #[arg(
        long,
        help = "Render scenarios at 8x or map/model for 30 frames, then emit JSON and exit"
    )]
    smoke_test: bool,
}
#[derive(serde::Serialize)]
struct InspectionReport<'a> {
    map: &'a rsage_assets::map::LoadedMap,
    model: Option<&'a rsage_assets::w3d::LoadedModel>,
    rendered_frames: u32,
    adapter: Option<&'a str>,
    passed: bool,
}
struct App {
    player: Option<Playback>,
    terrain: Option<terrain::View>,
    dragging: [bool; 2],
    name: String,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    last: Instant,
    next_redraw: Instant,
    cursor: [f32; 2],
    smoke_test: bool,
    frames: u32,
    error: Option<String>,
    reported: bool,
}
impl App {
    fn fail(&mut self, event_loop: &ActiveEventLoop, error: impl ToString) {
        self.error = Some(error.to_string());
        event_loop.exit();
    }
    fn action(&mut self, action: Action) {
        let Some(player) = &mut self.player else {
            return;
        };
        match action {
            Action::Pause => player.toggle_pause(),
            Action::Step => player.single_step(),
            Action::Restart => player.restart(),
            Action::Slower => player.slower(),
            Action::Faster => player.faster(),
        }
        self.last = Instant::now();
    }
}
impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let result = (|| -> Result<_, Box<dyn Error>> {
            let window = Arc::new(
                event_loop.create_window(
                    Window::default_attributes()
                        .with_title("rsage / live scenario viewer")
                        .with_inner_size(LogicalSize::new(1200.0, 800.0))
                        .with_min_inner_size(LogicalSize::new(720.0, 480.0)),
                )?,
            );
            let mut renderer = pollster::block_on(Renderer::new(window.clone()))?;
            if let Some(terrain) = &self.terrain {
                renderer.set_terrain(&terrain.map.terrain, terrain.model.as_ref());
            }
            Ok((window, renderer))
        })();
        match result {
            Ok((window, renderer)) => {
                eprintln!("Viewer adapter: {}", renderer.adapter);
                self.window = Some(window);
                self.renderer = Some(renderer);
                self.last = Instant::now();
            }
            Err(error) => self.fail(event_loop, error),
        }
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(renderer) = &self.renderer {
                    let next = renderer.logical_position(position.x, position.y);
                    if let Some(terrain) = &mut self.terrain {
                        let dx = next[0] - self.cursor[0];
                        let dy = next[1] - self.cursor[1];
                        if self.dragging[0] {
                            terrain.camera.orbit(dx, dy);
                        }
                        if self.dragging[1] {
                            terrain.camera.pan(dx / 1200.0, dy / 800.0);
                        }
                    }
                    self.cursor = next;
                }
            }
            WindowEvent::Focused(false) => {
                self.dragging = [false; 2];
                if let Some(t) = &mut self.terrain {
                    t.camera.clear_keys();
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if let Some(t) = &mut self.terrain {
                    let amount = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y,
                        MouseScrollDelta::PixelDelta(p) => p.y as f32 / 80.0,
                    };
                    t.camera.zoom(amount);
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                match button {
                    MouseButton::Left => self.dragging[0] = down,
                    MouseButton::Right => self.dragging[1] = down,
                    _ => {}
                }
                if self.terrain.is_none()
                    && down
                    && button == MouseButton::Left
                    && let Some(action) = scene::hit_test(self.cursor)
                {
                    self.action(action);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let down = event.state == ElementState::Pressed;
                if let PhysicalKey::Code(code) = event.physical_key {
                    if code == KeyCode::Escape && down {
                        event_loop.exit();
                        return;
                    }
                    if let Some(t) = &mut self.terrain {
                        t.camera.key(code, down);
                        if code == KeyCode::KeyR && down {
                            t.reset_camera();
                        }
                        return;
                    }
                }
                if !down || event.repeat {
                    return;
                }
                let action = match event.physical_key {
                    PhysicalKey::Code(KeyCode::Space) => Some(Action::Pause),
                    PhysicalKey::Code(KeyCode::ArrowRight) => Some(Action::Step),
                    PhysicalKey::Code(KeyCode::KeyR) => Some(Action::Restart),
                    PhysicalKey::Code(KeyCode::Equal | KeyCode::NumpadAdd) => Some(Action::Faster),
                    PhysicalKey::Code(KeyCode::Minus | KeyCode::NumpadSubtract) => {
                        Some(Action::Slower)
                    }
                    _ => None,
                };
                if let Some(action) = action {
                    self.action(action);
                }
            }
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let elapsed = now.duration_since(self.last);
                if let Some(player) = &mut self.player {
                    player.advance(elapsed);
                }
                if let Some(t) = &mut self.terrain {
                    t.camera.advance(elapsed.as_secs_f32());
                    if self.smoke_test {
                        t.camera.orbit(0.5, 0.1);
                        t.camera.zoom(0.01);
                        t.camera.pan(0.0001, 0.0);
                    }
                }
                self.last = now;
                let canvas = if let Some(t) = &self.terrain {
                    t.canvas()
                } else {
                    scene::draw(self.player.as_ref().unwrap(), &self.name)
                };
                if let Some(renderer) = &mut self.renderer {
                    match renderer.draw(&canvas, self.terrain.as_ref().map(|t| &t.camera)) {
                        Ok(true) => self.frames += 1,
                        Ok(false) => {}
                        Err(error) => {
                            self.fail(event_loop, error);
                            return;
                        }
                    }
                }
                if self.smoke_test
                    && self.frames > 0
                    && (self.player.as_ref().is_some_and(|p| p.finished())
                        || (self.terrain.is_some() && self.frames >= 30))
                {
                    let report = if let Some(p) = &self.player {
                        serde_json::to_string(
                            &serde_json::json!({"ticks":p.world.tick(),"checksum":p.world.checksum(),"passed":p.passed(),"tick_checksums":p.checksums,"rendered_frames":self.frames,"adapter":self.renderer.as_ref().map(|r| &r.adapter)}),
                        )
                    } else {
                        let t = self.terrain.as_ref().unwrap();
                        serde_json::to_string(&InspectionReport {
                            map: &t.map,
                            model: t.model.as_ref(),
                            rendered_frames: self.frames,
                            adapter: self.renderer.as_ref().map(|r| r.adapter.as_str()),
                            passed: true,
                        })
                    };
                    match report {
                        Ok(report) => println!("{report}"),
                        Err(error) => {
                            self.fail(event_loop, error);
                            return;
                        }
                    }
                    self.reported = true;
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.next_redraw {
            if let Some(window) = &self.window
                && window.inner_size().width > 0
                && window.inner_size().height > 0
            {
                window.request_redraw();
            }
            self.next_redraw = now + Duration::from_millis(16);
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_redraw));
    }
}
fn main() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();
    if args.paused && args.smoke_test {
        return Err("--paused and --smoke-test cannot be combined".into());
    }
    let (player, terrain, name) = if let Some(path) = args.map {
        let profile = rsage_assets::profile::Profile::load(&args.profile)?;
        let vfs = rsage_assets::vfs::VirtualFileSystem::mount(&profile)?;
        let loaded = rsage_assets::map::load(&vfs, &path)?;
        let model = args
            .model
            .as_deref()
            .map(|p| rsage_assets::w3d::load(&vfs, p))
            .transpose()?;
        (None, Some(terrain::View::new(loaded, model)), path)
    } else {
        let path = args
            .scenario
            .unwrap_or_else(|| "scenarios/ranger-scheduled-duel.json".into());
        let prepared = rsage_scenario::load(&args.profile, &path)?;
        let mut player = Playback::new(prepared, args.smoke_test);
        player.paused = args.paused;
        if args.smoke_test {
            for _ in 0..3 {
                player.faster();
            }
        }
        (Some(player), None, path.display().to_string())
    };
    let mut app = App {
        player,
        terrain,
        name,
        dragging: [false; 2],
        window: None,
        renderer: None,
        last: Instant::now(),
        next_redraw: Instant::now(),
        cursor: [0.0; 2],
        smoke_test: args.smoke_test,
        frames: 0,
        error: None,
        reported: false,
    };
    EventLoop::new()?.run_app(&mut app)?;
    if let Some(error) = app.error {
        return Err(error.into());
    }
    if args.smoke_test && (!app.reported || app.player.as_ref().is_some_and(|p| !p.passed())) {
        return Err("viewer smoke test did not finish successfully".into());
    }
    Ok(())
}
