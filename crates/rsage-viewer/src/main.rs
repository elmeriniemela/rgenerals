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
#[derive(Parser)]
#[command(about = "Live scenario playback and stock terrain/model inspection")]
struct Args {
    #[arg(long, help = "Read headless-only JSON-line argument arrays from stdin")]
    headless_batch: bool,
    #[arg(long)]
    profile: PathBuf,
    #[arg(
        long,
        conflicts_with = "map",
        help = "Show live scenario Rangers on stock terrain; legacy probes use display-only placement"
    )]
    world_view: bool,
    #[arg(
        long,
        help = "Overlay ground classification and map structure footprints; polygon water only, no routes"
    )]
    pathfind_grid: bool,
    #[arg(
        long,
        requires_all = ["world_view", "headless_run"],
        help = "Headless sandbox input script (JSON list of {tick, button, at})"
    )]
    input: Option<PathBuf>,
    #[arg(
        long,
        help = "Session scenario written by the P key (or after a headless run)",
        default_value = "artifacts/sessions/session.json"
    )]
    export: PathBuf,
    #[arg(
        long,
        requires = "world_view",
        default_value = "maps/tournament desert/tournament desert.map"
    )]
    scene_map: String,
    #[arg(
        long,
        requires = "world_view",
        default_value = "art/w3d/airngr_skn.w3d"
    )]
    scene_model: String,
    #[arg(
        long,
        requires = "world_view",
        conflicts_with = "headless_run",
        help = "Emit typed scene asset metadata without a window or GPU"
    )]
    inspect_scene: bool,
    #[arg(conflicts_with = "map")]
    scenario: Option<PathBuf>,
    #[arg(long, conflicts_with = "paused")]
    map: Option<String>,
    #[arg(
        long,
        requires = "map",
        help = "Place a textured W3D base pose on the map"
    )]
    model: Option<String>,
    #[arg(
        long,
        help = "Explicit raw idle clip; preview loop, no original state selection"
    )]
    animation: Option<String>,
    #[arg(long, requires_all = ["animation", "world_view"], help = "Per-actor shot-event rifle preview; not original draw-state matching")]
    rifle_fire: bool,
    #[arg(long, help = "Start paused for inspection/single stepping")]
    paused: bool,
    #[arg(long, conflicts_with_all = ["map", "paused"], help = "Run the scenario and presentation preparation without a window, GPU or playback clock")]
    headless_run: bool,
}
#[derive(serde::Serialize)]
struct InspectionReport<'a> {
    terrain_draw_plan: &'a terrain::Plan,
    map: &'a rsage_assets::map::LoadedMap,
    model: Option<&'a rsage_assets::w3d::LoadedModel>,
    model_draw_plan: Option<&'a model::Plan>,
    animation: Option<&'a rsage_assets::w3d::animation::LoadedClip>,
    animation_pose: Option<&'a rsage_assets::w3d::animation::Pose>,
    rendered_frames: u32,
    adapter: Option<&'a str>,
    passed: bool,
}
#[derive(serde::Serialize)]
struct AiFrame {
    tick: u32,
    objects: Vec<rsage_scenario::AiView>,
}

#[derive(serde::Serialize)]
struct ScenarioReport<'a> {
    terrain_draw_plan: Option<&'a terrain::Plan>,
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
    ticks: u32,
    checksum: u32,
    passed: bool,
    tick_checksums: &'a Option<Vec<u32>>,
    rendered_frames: u32,
    adapter: Option<&'a str>,
    map: Option<&'a rsage_assets::map::LoadedMap>,
    model: Option<&'a rsage_assets::w3d::LoadedModel>,
    model_draw_plan: Option<&'a model::Plan>,
    animation: Option<&'a rsage_assets::w3d::animation::LoadedClip>,
    animation_pose: Option<&'a rsage_assets::w3d::animation::Pose>,
    animation_trace: &'a [animation::Frame],
    rifle_clip: Option<&'a rsage_assets::w3d::animation::LoadedClip>,
    actor_animation_trace: &'a [rifle::TickReport],
    actor_poses: &'a [rifle::PoseReport],
    animation_binding: &'static str,
    actors: Vec<presentation::ActorView>,
    placement: &'static str,
    range_queries: Option<Vec<rsage_sim::geometry::Query>>,
    instances: Vec<terrain::Instance>,
    tick_instances: Vec<InstanceFrame>,
}
#[derive(serde::Serialize)]
struct InstanceFrame {
    tick: u32,
    instances: Vec<terrain::Instance>,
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
    /// Cursor at the last button press (left, right): a release nearby is a click.
    pressed: [[f32; 2]; 2],
    shift: bool,
    scenario: Option<PathBuf>,
    export: PathBuf,
    error: Option<String>,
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
    /// Sandbox input on the shared world (queued for the current frame).
    fn input(&mut self, button: input::Button) {
        let (Some(player), Some(view)) = (&mut self.player, &self.terrain) else {
            return;
        };
        let pick = input::pick(view, player, self.cursor);
        match input::press(player, button, pick) {
            Ok(Some(record)) => eprintln!("{}", presentation::message_text(&record)),
            Ok(None) => {}
            Err(error) => eprintln!("input rejected: {error}"),
        }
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
                renderer.set_terrain(terrain);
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
                if self.player.is_some()
                    && down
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
                    if let Some(t) = &mut self.terrain {
                        t.camera.key(code, down);
                        if down
                            && (code == KeyCode::KeyC
                                || (code == KeyCode::KeyR && self.player.is_none()))
                        {
                            t.focus_positions(
                                self.player
                                    .as_ref()
                                    .and_then(presentation::positions)
                                    .as_deref(),
                            );
                        }
                    }
                }
                if !down || event.repeat {
                    return;
                }
                let action = match event.physical_key {
                    PhysicalKey::Code(KeyCode::KeyX) => {
                        self.input(input::Button::Stop);
                        None
                    }
                    PhysicalKey::Code(KeyCode::KeyP) => {
                        if let (Some(player), Some(source)) = (&self.player, &self.scenario) {
                            match input::export(source, player, &self.export) {
                                Ok(path) => eprintln!("Session saved: {}", path.display()),
                                Err(error) => eprintln!("Session export failed: {error}"),
                            }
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
                if let Some(player) = &mut self.player {
                    player.advance(elapsed);
                }
                if let Some(t) = &mut self.terrain {
                    t.camera.advance(elapsed.as_secs_f32());
                    if let Err(error) = t
                        .update_animation(
                            self.player.as_ref().map(|p| p.world.tick()),
                            elapsed.as_secs_f32(),
                        )
                        .and_then(|()| {
                            if let Some(player) = &self.player {
                                t.update_actor_poses(player)?;
                            }
                            Ok(())
                        })
                    {
                        self.fail(event_loop, error);
                        return;
                    }
                }
                self.last = now;
                let mut canvas = if let (Some(_), Some(player)) = (&self.terrain, &self.player) {
                    scene::draw_combat(
                        player,
                        &self.name,
                        self.terrain.as_ref().is_some_and(|t| t.animation.is_some()),
                    )
                } else if let Some(t) = &self.terrain {
                    t.canvas()
                } else {
                    scene::draw(self.player.as_ref().unwrap(), &self.name)
                };
                if let Some(t) = &self.terrain {
                    t.draw_pathfind_legend(&mut canvas, self.player.is_some());
                }
                if let Some(renderer) = &mut self.renderer {
                    let instances = self
                        .terrain
                        .as_ref()
                        .map(|t| t.instances(self.player.as_ref()))
                        .unwrap_or_default();
                    match renderer.draw(
                        &canvas,
                        self.terrain.as_ref().map(|t| &t.camera),
                        &instances,
                        self.terrain.as_ref().and_then(|t| t.animated_vertices()),
                    ) {
                        Ok(_) => {}
                        Err(error) => {
                            self.fail(event_loop, error);
                        }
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
    if args.headless_batch || !(args.inspect_scene || args.headless_run) {
        return Err("batch requires --inspect-scene or --headless-run".into());
    }
    Ok(())
}

fn execute(args: Args, session: &mut rsage_scenario::Session) -> Result<(), Box<dyn Error>> {
    if args.animation.is_some() && !args.world_view && args.model.is_none() {
        return Err("--animation requires --model or --world-view".into());
    }
    if args.pathfind_grid && args.map.is_none() && !args.world_view {
        return Err("--pathfind-grid requires --map or --world-view".into());
    }
    let scenario_path = (args.map.is_none()).then(|| {
        args.scenario
            .clone()
            .unwrap_or_else(|| "scenarios/ranger-scheduled-duel.json".into())
    });
    let script: Vec<input::Scripted> = match &args.input {
        Some(path) => serde_json::from_slice(&std::fs::read(path)?)?,
        None => vec![],
    };
    let (player, mut terrain, name) = if let Some(path) = args.map {
        let vfs = session.mount(&args.profile)?;
        let loaded = rsage_assets::map::load(vfs, &path)?;
        let model = args
            .model
            .as_deref()
            .map(|p| rsage_assets::w3d::load(vfs, p))
            .transpose()?;
        let mut view = terrain::View::new(loaded, model);
        view.inspect = args.headless_run || args.inspect_scene;
        if args.pathfind_grid {
            view.enable_pathfind_grid()?;
        }
        if let Some(path) = &args.animation {
            let model = view.model.as_ref().ok_or("--animation requires a model")?;
            view.attach_animation(rsage_assets::w3d::animation::load(vfs, path, model)?)?;
        }
        (None, Some(view), path)
    } else {
        let path = args
            .scenario
            .unwrap_or_else(|| "scenarios/ranger-scheduled-duel.json".into());
        let prepared = rsage_scenario::load_with_vfs(session.mount(&args.profile)?, &path)?;
        let mut player = Playback::new(prepared, args.headless_run);
        player.paused = args.paused;
        let terrain = if args.world_view {
            let vfs = session.mount(&args.profile)?;
            let map = rsage_assets::map::load(vfs, &args.scene_map)?;
            let model = rsage_assets::w3d::load(vfs, &args.scene_model)?;
            let mut view = terrain::View::new(map, Some(model));
            view.inspect = args.headless_run || args.inspect_scene;
            if args.pathfind_grid {
                view.enable_pathfind_grid()?;
                if let Some(finder) = player.world.core().and_then(|c| c.pathfinder()) {
                    view.show_obstacles(&finder.obstacles());
                }
            }
            if let Some(path) = &args.animation {
                view.attach_animation(rsage_assets::w3d::animation::load(
                    vfs,
                    path,
                    view.model.as_ref().unwrap(),
                )?)?;
            }
            if args.rifle_fire {
                // Templates of presented actors (legacy worlds have one template).
                let shown: Vec<_> = match player.world.core() {
                    Some(core) => player
                        .world
                        .actors()
                        .iter()
                        .filter(|a| presentation::presented(a))
                        .map(|a| &player.templates[core.object(a.id).unwrap().template])
                        .collect(),
                    None => player.templates.iter().collect(),
                };
                let model = |t: &rsage_sim::objects::ThingTemplate| {
                    t.draw.as_ref().map(|d| d.model.to_ascii_lowercase())
                };
                if shown.iter().any(|t| model(t) != model(shown[0])) {
                    return Err("viewer requires one shared model; heterogeneous templates need separate draw groups".into());
                }

                let model = view.model.as_ref().unwrap();
                let clip = rsage_assets::w3d::animation::load(
                    vfs,
                    &rifle::resolve(
                        shown[0].draw.as_ref().ok_or("template has no W3D draw")?,
                        &model.name,
                    )?,
                    model,
                )?;
                // ConditionState MOVING: object worlds only (probes never move).
                let run = match shown[0]
                    .draw
                    .as_ref()
                    .and_then(|d| d.moving_animation.as_ref())
                {
                    Some((name, distance)) if player.world.core().is_some() => {
                        let path = rifle::clip_path(name)?;
                        Some((
                            rsage_assets::w3d::animation::load(vfs, &path, model)?,
                            *distance,
                        ))
                    }
                    _ => None,
                };
                let idle = &view.animation.as_ref().unwrap().clip;
                player.rifle = Some(rifle::Binding::new(
                    player
                        .world
                        .actors()
                        .iter()
                        .filter(|a| presentation::presented(a))
                        .map(|a| a.id),
                    rifle::Config {
                        idle_fps: idle.frame_rate,
                        idle_frames: idle.frame_count,
                        fire_fps: clip.clip.frame_rate,
                        fire_frames: clip.clip.frame_count,
                        run: run
                            .as_ref()
                            .map(|(r, d)| (r.clip.frame_rate, r.clip.frame_count, *d)),
                    },
                ));
                view.rifle_clip = Some(clip);
                view.run_clip = run.map(|(r, _)| r);
                view.update_actor_poses(&player)?;
            }
            view.combat = true;
            view.absolute_z = player.world.core().is_some_and(|w| w.has_physics());
            view.focus_positions(presentation::positions(&player).as_deref());
            if player
                .world
                .core()
                .is_some_and(|w| !w.force_inputs().is_empty() || !w.locomotor_probes().is_empty())
            {
                view.widen_for_force_demo();
            }
            Some(view)
        } else {
            None
        };
        (Some(player), terrain, path.display().to_string())
    };
    if args.inspect_scene {
        let t = terrain.as_ref().unwrap();
        println!(
            "{}",
            serde_json::to_string(&InspectionReport {
                terrain_draw_plan: &t.plan,
                map: &t.map,
                model: t.model.as_ref(),
                model_draw_plan: t.model_plan.as_ref(),
                animation: t.animation.as_ref(),
                animation_pose: t.animation_pose.as_ref(),
                rendered_frames: 0,
                adapter: None,
                passed: true,
            })?
        );
        return Ok(());
    }
    if args.headless_run {
        let mut player = player.unwrap();
        let mut animation_trace = vec![];
        let mut actor_animation_trace = vec![];
        let mut condition_trace = vec![];
        let mut ai_trace = vec![];
        let mut terrain_trace = vec![];
        let mut partition_trace = vec![];
        let mut physics_trace = vec![];
        let mut instance_trace = vec![];
        // Exercise the actual paused-start presentation before any command runs.
        if let Some(t) = &mut terrain {
            t.update_animation(Some(0), 0.0)?;
            t.update_actor_poses(&player)?;
            let _ = t.instances(Some(&player));
            let _ = t.camera.uniform();
            let _ = scene::draw_combat(&player, &name, t.animation.is_some());
        } else {
            let _ = scene::draw(&player, &name);
        }
        while !player.finished() {
            let tick = player.world.tick();
            for entry in script.iter().filter(|e| e.tick == tick) {
                input::script(terrain.as_ref().unwrap(), &mut player, entry)?;
            }
            player.single_step();
            if let Some(report) = player.world.physics_report() {
                physics_trace.push(rsage_sim::physics::Frame {
                    tick: player.world.tick(),
                    report,
                });
            }
            if player.world.core().is_some_and(|w| w.has_physics())
                && let Some(t) = &terrain
            {
                instance_trace.push(InstanceFrame {
                    tick: player.world.tick(),
                    instances: t.instances(Some(&player)),
                });
            }
            if let Some(report) = player.world.partition_report() {
                partition_trace.push(rsage_sim::partition::Frame {
                    tick: player.world.tick(),
                    report,
                });
            }
            if let Some(report) = player.world.terrain_report() {
                terrain_trace.push(rsage_scenario::terrain::Frame {
                    tick: player.world.tick(),
                    report,
                });
            }
            if let Some(objects) = player.world.ai_views() {
                ai_trace.push(AiFrame {
                    tick: player.world.tick(),
                    objects,
                });
            }
            if let Some(objects) = player.world.conditions() {
                condition_trace.push(rsage_scenario::ConditionFrame {
                    tick: player.world.tick(),
                    objects,
                });
            }
            if let Some(t) = &mut terrain {
                t.update_animation(Some(player.world.tick()), 0.0)?;
                t.update_actor_poses(&player)?;
                if t.rifle_clip.is_some() {
                    actor_animation_trace.push(rifle::TickReport {
                        tick: player.world.tick(),
                        actors: t.actor_poses.clone(),
                    });
                }
                if let Some(pose) = &t.animation_pose {
                    animation_trace.push(animation::Frame {
                        tick: player.world.tick(),
                        requested_frame: pose.requested_frame,
                        sampled_frame: pose.sampled_frame,
                        geometry_sha256: pose.geometry_sha256.clone(),
                    });
                }
                let _ = t.instances(Some(&player));
                let _ = t.camera.uniform();
                let _ = scene::draw_combat(&player, &name, t.animation.is_some());
            } else {
                let _ = scene::draw(&player, &name);
            }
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
                ticks: player.world.tick(),
                checksum: player.world.checksum(),
                passed: player.passed(),
                tick_checksums: &player.checksums,
                rendered_frames: 0,
                adapter: None,
                terrain_draw_plan: terrain.as_ref().map(|t| &t.plan),
                map: terrain.as_ref().map(|t| &t.map),
                model: terrain.as_ref().and_then(|t| t.model.as_ref()),
                model_draw_plan: terrain.as_ref().and_then(|t| t.model_plan.as_ref()),
                animation: terrain.as_ref().and_then(|t| t.animation.as_ref()),
                animation_pose: terrain.as_ref().and_then(|t| t.animation_pose.as_ref()),
                animation_trace: &animation_trace,
                rifle_clip: terrain.as_ref().and_then(|t| t.rifle_clip.as_ref()),
                actor_animation_trace: &actor_animation_trace,
                actor_poses: terrain.as_ref().map_or(&[], |t| t.actor_poses.as_slice()),
                animation_binding: if player.world.conditions().is_some() && player.rifle.is_some()
                {
                    "object condition projection: primary LOOP; original outer AI/Drawable transition machinery excluded"
                } else if player.rifle.is_some() {
                    "shot-event preview: per-actor LOOP, one clip-length hold after last shot; no original condition matching/transitions"
                } else {
                    "explicit shared clip/base pose"
                },
                actors: presentation::actors(&player),
                range_queries: player.world.range_queries(),
                instances: terrain
                    .as_ref()
                    .map_or_else(Vec::new, |t| t.instances(Some(&player))),
                tick_instances: instance_trace,
                placement: if player.world.core().is_some_and(|w| w.has_physics()) {
                    "authoritative physics XY/Z; model-foot offset only"
                } else if player.world.positions().is_some() {
                    "authoritative fixed XY/Z; common terrain display height offset only"
                } else if terrain.is_some() {
                    "display-only grid samples; no gameplay positions"
                } else {
                    "diagram only"
                },
            })?
        );
        if !player.passed() {
            return Err("headless scenario assertions failed".into());
        }
        if args.input.is_some() {
            input::export(scenario_path.as_deref().unwrap(), &player, &args.export)?;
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
        scenario: scenario_path,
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
            (vec!["--map", "example.map"], false),
            (vec!["--headless-batch"], false),
            (vec!["--headless-run"], true),
            (vec!["--world-view", "--inspect-scene"], true),
        ] {
            let args = super::Args::try_parse_from(
                ["viewer", "--profile", "missing.json"]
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
