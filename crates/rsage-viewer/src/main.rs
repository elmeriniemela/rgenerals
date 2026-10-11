mod font;
mod playback;
mod render;
mod scene;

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
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};
#[derive(Parser)]
#[command(about = "Live viewer for the same deterministic scenarios as rsage sim run")]
struct Args {
    #[arg(long)]
    profile: PathBuf,
    #[arg(default_value = "scenarios/ranger-scheduled-duel.json")]
    scenario: PathBuf,
    #[arg(long, help = "Start paused for inspection/single stepping")]
    paused: bool,
    #[arg(
        long,
        help = "Render at 8x, exit at tick limit and emit per-tick checksums as JSON"
    )]
    smoke_test: bool,
}
struct App {
    player: Playback,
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
        match action {
            Action::Pause => self.player.toggle_pause(),
            Action::Step => self.player.single_step(),
            Action::Restart => self.player.restart(),
            Action::Slower => self.player.slower(),
            Action::Faster => self.player.faster(),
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
            let renderer = pollster::block_on(Renderer::new(window.clone()))?;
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
                    self.cursor = renderer.logical_position(position.x, position.y);
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                if let Some(action) = scene::hit_test(self.cursor) {
                    self.action(action);
                }
            }
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !event.repeat =>
            {
                if event.physical_key == PhysicalKey::Code(KeyCode::Escape) {
                    event_loop.exit();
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
                self.player.advance(now.duration_since(self.last));
                self.last = now;
                let canvas = scene::draw(&self.player, &self.name);
                if let Some(renderer) = &mut self.renderer {
                    match renderer.draw(&canvas) {
                        Ok(true) => self.frames += 1,
                        Ok(false) => {}
                        Err(error) => {
                            self.fail(event_loop, error);
                            return;
                        }
                    }
                }
                if self.smoke_test && self.player.finished() && self.frames > 0 {
                    println!(
                        "{}",
                        serde_json::json!({"ticks":self.player.world.tick(),"checksum":self.player.world.checksum(),
                        "passed":self.player.passed(),"tick_checksums":self.player.checksums,"rendered_frames":self.frames,
                        "adapter":self.renderer.as_ref().map(|r| &r.adapter)})
                    );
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
    let prepared = rsage_scenario::load(&args.profile, &args.scenario)?;
    let mut player = Playback::new(prepared, args.smoke_test);
    player.paused = args.paused;
    if args.smoke_test {
        for _ in 0..3 {
            player.faster();
        }
    }
    let mut app = App {
        player,
        name: args
            .scenario
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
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
    if args.smoke_test && (!app.reported || !app.player.passed()) {
        return Err("viewer smoke test did not finish successfully".into());
    }
    Ok(())
}
