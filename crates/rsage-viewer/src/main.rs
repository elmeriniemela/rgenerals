mod animation;
mod font;
mod input;
mod model;
mod playback;
mod presentation;
mod render;
mod rifle;
mod scene;
mod terrain;

use clap::Parser;
use playback::Playback;
use render::Renderer;
use scene::Action;
use std::{
    error::Error,
    io::BufRead,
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
/// Explicit raw idle clip (D16): the template's idle draw state is not parsed yet.
const IDLE_CLIP: &str = "art/w3d/airngr_sta.w3d";

#[derive(Parser)]
#[command(about = "Live scenario viewer: the scenario's map and units over the shared simulation")]
struct Args {
    /// Scenario with a map; scenarios without one are headless-only (`rsage sim run`).
    scenario: Option<PathBuf>,
    #[arg(long, default_value = "artifacts/stock.json")]
    profile: PathBuf,
    #[arg(long, help = "Start paused for single stepping")]
    paused: bool,
    #[arg(
        long,
        conflicts_with = "paused",
        help = "Run the scenario and presentation preparation without a window, GPU or playback clock"
    )]
    headless_run: bool,
    #[arg(long, help = "Read headless-only JSON-line argument arrays from stdin")]
    headless_batch: bool,
    #[arg(
        long,
        requires = "headless_run",
        help = "Headless sandbox input script (JSON list of {tick, button, at})"
    )]
    input: Option<PathBuf>,
    #[arg(
        long,
        help = "Session scenario written by the P key (or after a headless input run)",
        default_value = "artifacts/sessions/session.json"
    )]
    export: PathBuf,
}
#[derive(serde::Serialize)]
struct AiFrame {
    tick: u32,
    objects: Vec<rsage_scenario::AiView>,
}

#[derive(serde::Serialize)]
struct ScenarioReport<'a> {
    terrain_draw_plan: &'a terrain::Plan,
    checksum_schema: &'static str,
    conditions: Option<Vec<rsage_sim::objects::Conditions>>,
    tick_conditions: Vec<rsage_scenario::ConditionFrame>,
    ai: Option<Vec<rsage_scenario::AiView>>,
    tick_ai: Vec<AiFrame>,
    terrain: Option<rsage_scenario::terrain::Report>,
    tick_terrain: Vec<rsage_scenario::terrain::Frame>,
    partition: Option<rsage_sim::partition::Report>,
    tick_partition: Vec<rsage_sim::partition::Frame>,
    physics: Option<rsage_sim::physics::Report>,
    tick_physics: Vec<rsage_sim::physics::Frame>,
    messages: Option<&'a [rsage_sim::objects::MessageRecord]>,
    boundaries: Option<&'a [rsage_sim::objects::Boundary]>,
    module_refs: Option<&'a [rsage_sim::objects::ModuleRef]>,
    review: &'a str,
    expectations: &'a [rsage_scenario::expect::Outcome],
    ticks: u32,
    checksum: u32,
    passed: bool,
    tick_checksums: &'a Option<Vec<u32>>,
    rendered_frames: u32,
    adapter: Option<&'a str>,
    map: &'a rsage_assets::map::LoadedMap,
    model: Option<&'a rsage_assets::w3d::LoadedModel>,
    model_draw_plan: Option<&'a model::Plan>,
    animation: Option<&'a rsage_assets::w3d::animation::LoadedClip>,
    animation_pose: Option<&'a rsage_assets::w3d::animation::Pose>,
    animation_trace: &'a [animation::Frame],
    rifle_clip: Option<&'a rsage_assets::w3d::animation::LoadedClip>,
    actor_animation_trace: &'a [rifle::TickReport],
    actor_poses: &'a [rifle::PoseReport],
    actors: Vec<presentation::ActorView>,
    instances: Vec<terrain::Instance>,
    tick_instances: Vec<InstanceFrame>,
}
#[derive(serde::Serialize)]
struct InstanceFrame {
    tick: u32,
    instances: Vec<terrain::Instance>,
}
struct App {
    player: Playback,
    terrain: terrain::View,
    dragging: [bool; 2],
    name: String,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    last: Instant,
    next_redraw: Instant,
    cursor: [f32; 2],
    /// Cursor at the last button press (left, right): a release nearby is a click.
    pressed: [[f32; 2]; 2],
    shift: bool,
    scenario: PathBuf,
    export: PathBuf,
    error: Option<String>,
}
impl App {
    fn fail(&mut self, event_loop: &ActiveEventLoop, error: impl ToString) {
        self.error = Some(error.to_string());
        event_loop.exit();
    }
    fn action(&mut self, action: Action) {
        let player = &mut self.player;
        match action {
            Action::Pause => player.toggle_pause(),
            Action::Step => player.single_step(),
            Action::Restart => player.restart(),
            Action::Slower => player.slower(),
            Action::Faster => player.faster(),
        }
        self.last = Instant::now();
    }
    /// Sandbox input on the shared world (queued for the current frame).
    fn input(&mut self, button: input::Button) {
        let pick = input::pick(&self.terrain, &self.player, self.cursor);
        match input::press(&mut self.player, button, pick) {
            Ok(Some(record)) => eprintln!("{}", presentation::message_text(&record)),
            Ok(None) => {}
            Err(error) => eprintln!("input rejected: {error}"),
        }
    }
    fn focus(&mut self) {
        let positions = presentation::positions(&self.player).unwrap_or_default();
        self.terrain.focus_positions(&positions);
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
                        .with_title(format!("rsage / {}", self.name))
                        .with_inner_size(LogicalSize::new(1200.0, 800.0))
                        .with_min_inner_size(LogicalSize::new(720.0, 480.0)),
                )?,
            );
            let mut renderer = pollster::block_on(Renderer::new(window.clone()))?;
            renderer.set_terrain(&self.terrain);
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
                    let dx = next[0] - self.cursor[0];
                    let dy = next[1] - self.cursor[1];
                    if self.dragging[0] {
                        self.terrain.camera.orbit(dx, dy);
                    }
                    if self.dragging[1] {
                        self.terrain.camera.pan(dx / 1200.0, dy / 800.0);
                    }
                    self.cursor = next;
                }
            }
            WindowEvent::Focused(false) => {
                self.dragging = [false; 2];
                self.terrain.camera.clear_keys();
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let amount = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 80.0,
                };
                self.terrain.camera.zoom(amount);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                let index = match button {
                    MouseButton::Left => 0,
                    MouseButton::Right => 1,
                    _ => return,
                };
                // A press released within 4 logical pixels is a click, not a drag.
                let moved = (self.cursor[0] - self.pressed[index][0])
                    .hypot(self.cursor[1] - self.pressed[index][1]);
                if down {
                    self.pressed[index] = self.cursor;
                } else if self.dragging[index] && moved < 4.0 {
                    self.input(if index == 0 && self.shift {
                        input::Button::AddSelect
                    } else {
                        [input::Button::Select, input::Button::Command][index]
                    });
                }
                self.dragging[index] = down;
                if down
                    && button == MouseButton::Left
                    && let Some(action) = scene::hit_test(self.cursor)
                {
                    self.dragging[0] = false;
                    self.action(action);
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.shift = modifiers.state().shift_key();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let down = event.state == ElementState::Pressed;
                if let PhysicalKey::Code(code) = event.physical_key {
                    if code == KeyCode::Escape && down {
                        event_loop.exit();
                        return;
                    }
                    self.terrain.camera.key(code, down);
                }
                if !down || event.repeat {
                    return;
                }
                let action = match event.physical_key {
                    PhysicalKey::Code(KeyCode::KeyC) => {
                        self.focus();
                        None
                    }
                    PhysicalKey::Code(KeyCode::KeyG) => {
                        self.terrain.show_grid = !self.terrain.show_grid;
                        if let Some(renderer) = &mut self.renderer {
                            renderer.set_terrain(&self.terrain);
                        }
                        None
                    }
                    PhysicalKey::Code(KeyCode::KeyX) => {
                        self.input(input::Button::Stop);
                        None
                    }
                    PhysicalKey::Code(KeyCode::KeyP) => {
                        match input::export(&self.scenario, &self.player, &self.export) {
                            Ok(path) => eprintln!("Session saved: {}", path.display()),
                            Err(error) => eprintln!("Session export failed: {error}"),
                        }
                        None
                    }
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
                self.player.advance(elapsed);
                let t = &mut self.terrain;
                t.camera.advance(elapsed.as_secs_f32());
                if let Err(error) = t
                    .update_animation(Some(self.player.world.tick()), elapsed.as_secs_f32())
                    .and_then(|()| t.update_actor_poses(&self.player))
                {
                    self.fail(event_loop, error);
                    return;
                }
                self.last = now;
                let mut canvas = scene::draw(&self.player, &self.name);
                self.terrain.draw_pathfind_legend(&mut canvas);
                if let Some(renderer) = &mut self.renderer {
                    let instances = self.terrain.instances(&self.player);
                    if let Err(error) = renderer.draw(
                        &canvas,
                        Some(&self.terrain.camera),
                        &instances,
                        self.terrain.animated_vertices(),
                    ) {
                        self.fail(event_loop, error);
                    }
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
    let mut session = rsage_scenario::Session::default();
    if args.headless_batch {
        for line in std::io::stdin().lock().lines() {
            let arguments: Vec<String> = serde_json::from_str(&line?)?;
            let request =
                Args::try_parse_from(std::iter::once("rsage-viewer".to_owned()).chain(arguments))?;
            require_headless_request(&request)?;
            execute(request, &mut session)?;
        }
        return Ok(());
    }
    execute(args, &mut session)
}

fn require_headless_request(args: &Args) -> Result<(), Box<dyn Error>> {
    if args.headless_batch || !args.headless_run {
        return Err("batch requires --headless-run".into());
    }
    Ok(())
}

/// The scenario's map, its units' shared model and their condition-driven clips.
fn prepare(
    args: &Args,
    path: &std::path::Path,
    session: &mut rsage_scenario::Session,
) -> Result<(Playback, terrain::View), Box<dyn Error>> {
    let vfs = session.mount(&args.profile)?;
    let prepared = rsage_scenario::load_with_vfs(vfs, path)?;
    let map = prepared.map.clone().ok_or_else(|| {
        format!(
            "{} has no map and is headless-only; run it with `rsage sim run`",
            path.display()
        )
    })?;
    let mut player = Playback::new(prepared, args.headless_run);
    player.paused = args.paused;
    let core = player
        .world
        .core()
        .ok_or("the viewer needs a schema-2 object world")?;
    let presented: Vec<_> = player
        .world
        .actors()
        .iter()
        .filter(|a| presentation::presented(a))
        .map(|a| (a.id, core.object(a.id).unwrap().template))
        .collect();
    let draws: Vec<_> = presented
        .iter()
        .map(|&(_, t)| player.templates[t].draw.clone())
        .collect();
    let draw = draws
        .first()
        .cloned()
        .flatten()
        .ok_or("the scenario presents no unit with a W3D draw")?;
    let model_name =
        |d: &Option<rsage_sim::objects::DrawData>| d.as_ref().map(|d| d.model.to_ascii_lowercase());
    if draws
        .iter()
        .any(|d| model_name(d) != Some(draw.model.to_ascii_lowercase()))
    {
        return Err(
            "the viewer draws one shared model; heterogeneous templates need draw groups".into(),
        );
    }
    let obstacles = core.pathfinder().map(|f| f.obstacles());
    let model = rsage_assets::w3d::load(
        vfs,
        &format!("art/w3d/{}.w3d", draw.model.to_ascii_lowercase()),
    )?;
    let mut view = terrain::View::new(rsage_assets::map::load(vfs, &map)?, Some(model));
    view.inspect = args.headless_run;
    view.enable_pathfind_grid()?;
    if let Some(cells) = &obstacles {
        view.show_obstacles(cells);
    }
    let load = |path: &str, view: &terrain::View| {
        rsage_assets::w3d::animation::load(vfs, path, view.model.as_ref().unwrap())
    };
    view.attach_animation(load(IDLE_CLIP, &view)?)?;
    let fire = load(
        &rifle::resolve(&draw, &view.model.as_ref().unwrap().name)?,
        &view,
    )?;
    let run = match &draw.moving_animation {
        Some((name, distance)) => Some((load(&rifle::clip_path(name)?, &view)?, *distance)),
        None => None,
    };
    let idle = &view.animation.as_ref().unwrap().clip;
    player.rifle = Some(rifle::Binding::new(
        presented.iter().map(|&(id, _)| id),
        rifle::Config {
            idle_fps: idle.frame_rate,
            idle_frames: idle.frame_count,
            fire_fps: fire.clip.frame_rate,
            fire_frames: fire.clip.frame_count,
            run: run
                .as_ref()
                .map(|(r, d)| (r.clip.frame_rate, r.clip.frame_count, *d)),
        },
    ));
    view.rifle_clip = Some(fire);
    view.run_clip = run.map(|(r, _)| r);
    view.update_actor_poses(&player)?;
    view.focus_positions(&presentation::positions(&player).unwrap_or_default());
    Ok((player, view))
}

fn execute(args: Args, session: &mut rsage_scenario::Session) -> Result<(), Box<dyn Error>> {
    let path = args.scenario.clone().ok_or("a scenario path is required")?;
    let script: Vec<input::Scripted> = match &args.input {
        Some(path) => serde_json::from_slice(&std::fs::read(path)?)?,
        None => vec![],
    };
    let (mut player, mut terrain) = prepare(&args, &path, session)?;
    if args.input.is_some() {
        // Scripted clicks make a new session; the source's expectations no longer apply.
        player.checker = rsage_scenario::expect::Checker::new(&[]);
    }
    let name = path.display().to_string();
    if args.headless_run {
        let mut animation_trace = vec![];
        let mut actor_animation_trace = vec![];
        let mut condition_trace = vec![];
        let mut ai_trace = vec![];
        let mut terrain_trace = vec![];
        let mut partition_trace = vec![];
        let mut physics_trace = vec![];
        let mut instance_trace = vec![];
        // Exercise the actual paused-start presentation before any command runs.
        terrain.update_animation(Some(0), 0.0)?;
        terrain.update_actor_poses(&player)?;
        let _ = terrain.instances(&player);
        let _ = terrain.camera.uniform();
        let _ = scene::draw(&player, &name);
        while !player.finished() {
            let tick = player.world.tick();
            for entry in script.iter().filter(|e| e.tick == tick) {
                input::script(&terrain, &mut player, entry)?;
            }
            player.single_step();
            let tick = player.world.tick();
            if let Some(report) = player.world.physics_report() {
                physics_trace.push(rsage_sim::physics::Frame { tick, report });
            }
            instance_trace.push(InstanceFrame {
                tick,
                instances: terrain.instances(&player),
            });
            if let Some(report) = player.world.partition_report() {
                partition_trace.push(rsage_sim::partition::Frame { tick, report });
            }
            if let Some(report) = player.world.terrain_report() {
                terrain_trace.push(rsage_scenario::terrain::Frame { tick, report });
            }
            if let Some(objects) = player.world.ai_views() {
                ai_trace.push(AiFrame { tick, objects });
            }
            if let Some(objects) = player.world.conditions() {
                condition_trace.push(rsage_scenario::ConditionFrame { tick, objects });
            }
            terrain.update_animation(Some(tick), 0.0)?;
            terrain.update_actor_poses(&player)?;
            actor_animation_trace.push(rifle::TickReport {
                tick,
                actors: terrain.actor_poses.clone(),
            });
            if let Some(pose) = &terrain.animation_pose {
                animation_trace.push(animation::Frame {
                    tick,
                    requested_frame: pose.requested_frame,
                    sampled_frame: pose.sampled_frame,
                    geometry_sha256: pose.geometry_sha256.clone(),
                });
            }
            let _ = terrain.camera.uniform();
            let _ = scene::draw(&player, &name);
        }
        println!(
            "{}",
            serde_json::to_string(&ScenarioReport {
                checksum_schema: player.world.checksum_schema(),
                conditions: player.world.conditions(),
                tick_conditions: condition_trace,
                ai: player.world.ai_views(),
                tick_ai: ai_trace,
                terrain: player.world.terrain_report(),
                tick_terrain: terrain_trace,
                partition: player.world.partition_report(),
                tick_partition: partition_trace,
                physics: player.world.physics_report(),
                tick_physics: physics_trace,
                messages: player.world.core().map(|w| w.executed_messages()),
                boundaries: player.world.core().map(|w| w.boundaries()),
                module_refs: player.world.module_refs(),
                review: &player.review,
                expectations: &player.checker.outcomes,
                ticks: player.world.tick(),
                checksum: player.world.checksum(),
                passed: player.passed(),
                tick_checksums: &player.checksums,
                rendered_frames: 0,
                adapter: None,
                terrain_draw_plan: &terrain.plan,
                map: &terrain.map,
                model: terrain.model.as_ref(),
                model_draw_plan: terrain.model_plan.as_ref(),
                animation: terrain.animation.as_ref(),
                animation_pose: terrain.animation_pose.as_ref(),
                animation_trace: &animation_trace,
                rifle_clip: terrain.rifle_clip.as_ref(),
                actor_animation_trace: &actor_animation_trace,
                actor_poses: &terrain.actor_poses,
                actors: presentation::actors(&player),
                instances: terrain.instances(&player),
                tick_instances: instance_trace,
            })?
        );
        if !player.passed() {
            return Err("headless scenario assertions or expectations failed".into());
        }
        if args.input.is_some() {
            input::export(&path, &player, &args.export)?;
        }
        return Ok(());
    }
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
        pressed: [[0.0; 2]; 2],
        shift: false,
        scenario: path,
        export: args.export,
        error: None,
    };
    EventLoop::new()?.run_app(&mut app)?;
    if let Some(error) = app.error {
        return Err(error.into());
    }
    Ok(())
}

#[cfg(test)]
mod shader_tests {
    #[test]
    fn batch_gate_rejects_graphical_and_nested_requests_before_execution() {
        use clap::Parser;
        for (flags, allowed) in [
            (vec![], false),
            (vec!["--paused"], false),
            (vec!["--headless-batch"], false),
            (vec!["--headless-run"], true),
        ] {
            let args = super::Args::try_parse_from(
                ["viewer", "--profile", "missing.json", "example.json"]
                    .into_iter()
                    .chain(flags),
            )
            .unwrap();
            assert_eq!(super::require_headless_request(&args).is_ok(), allowed);
        }
    }

    #[test]
    fn shaders_parse_and_validate_without_a_device() {
        for source in [include_str!("terrain.wgsl"), include_str!("shader.wgsl")] {
            let module = naga::front::wgsl::parse_str(source).unwrap();
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap();
        }
    }
}
