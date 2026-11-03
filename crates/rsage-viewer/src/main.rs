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
        help = "Session scenario written by the P key",
        default_value = "artifacts/sessions/session.json"
    )]
    export: PathBuf,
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
    ctrl: bool,
    alt: bool,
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
                    } else if index == 1 && self.ctrl {
                        input::Button::AttackMove
                    } else if index == 1 && self.alt {
                        input::Button::Guard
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
                self.ctrl = modifiers.state().control_key();
                self.alt = modifiers.state().alt_key();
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
                    PhysicalKey::Code(KeyCode::Delete) => {
                        self.input(input::Button::Sell);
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
                if let Err(error) = t.update_actor_poses(&self.player) {
                    self.fail(event_loop, error);
                    return;
                }
                self.last = now;
                let mut canvas = scene::draw(&self.player, &self.name);
                self.terrain.draw_pathfind_legend(&mut canvas);
                if let Some(renderer) = &mut self.renderer {
                    let instances = self.terrain.instances(&self.player);
                    let extra = self.terrain.static_instances(&self.player);
                    if let Err(error) = renderer.draw(
                        &canvas,
                        Some(&self.terrain.camera),
                        self.terrain.frame(&instances, &extra),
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
    execute(Args::parse(), &mut rsage_scenario::Session::default())
}

/// The scenario's map, its units' shared model and their condition-driven clips.
/// `inspect` also hashes every sampled pose for headless tests.
fn prepare(
    vfs: &rsage_assets::vfs::VirtualFileSystem,
    path: &std::path::Path,
    inspect: bool,
) -> Result<(Playback, terrain::View), Box<dyn Error>> {
    let prepared = rsage_scenario::load_with_vfs(vfs, path)?;
    let map = prepared.map.clone().ok_or_else(|| {
        format!(
            "{} has no map and is headless-only; run it with `rsage sim run`",
            path.display()
        )
    })?;
    // The shared model is the Ranger skin when any loaded template animates with it
    // (also one created only during play), else the first presented template whose W3D
    // model loads; other templates draw as static bind poses. A presented template
    // without a draw, or any template whose model fails to load, stops the viewer.
    let mut order: Vec<usize> = vec![];
    {
        let core = prepared.initial.core();
        for a in prepared
            .initial
            .actors()
            .iter()
            .filter(|a| presentation::presented(prepared.map_objects, a))
        {
            let t = core.object(a.id).unwrap().template;
            if !order.contains(&t) {
                order.push(t);
            }
        }
    }
    let mut animated = animated_templates(&prepared.templates, &order);
    if let Some(&first) = animated.first() {
        order.retain(|&t| t != first);
        order.insert(0, first);
    }
    let mut drawable = vec![];
    for &t in &order {
        let template = &prepared.templates[t];
        let draw = template.draw.as_ref().ok_or_else(|| {
            format!(
                "{} has no supported draw module (W3DModelDraw family)",
                template.name
            )
        })?;
        drawable.push((t, load_model(vfs, template, draw)?));
    }
    if drawable.is_empty() {
        return Err("the scenario presents no unit".into());
    }
    let ids: Vec<(u32, usize)> = {
        let core = prepared.initial.core();
        prepared
            .initial
            .actors()
            .iter()
            .filter(|a| presentation::presented(prepared.map_objects, a))
            .map(|a| (a.id, core.object(a.id).unwrap().template))
            .collect()
    };
    let (primary_template, model) = drawable.remove(0);
    if animated.first() != Some(&primary_template) {
        animated = vec![primary_template];
    }
    drawable.retain(|(t, _)| !animated.contains(t));
    let draw = prepared.templates[primary_template].draw.clone().unwrap();
    let mut player = Playback::new(prepared, inspect);
    let presented: Vec<(u32, usize)> = ids;
    let core = player.world.core();
    let obstacles = core.pathfinder().map(|f| f.obstacles());
    let mut view = terrain::View::new(rsage_assets::map::load(vfs, &map)?, Some(model));
    for (t, model) in drawable {
        let plan = model::prepare(&model);
        view.static_models.push(terrain::StaticModel {
            unit: player.templates[t].name.clone(),
            model,
            plan,
        });
    }
    view.set_primary_units(
        animated
            .iter()
            .map(|&t| player.templates[t].name.clone())
            .collect(),
    );
    let mut focus = presentation::positions(&player).unwrap_or_default();
    // Structures placed and units produced during the run (recorded commands or a
    // scripted opponent) appear mid-run: every other loaded template with a draw is a
    // static model.
    for record in player.world.core().messages() {
        if let rsage_sim::objects::Message::DozerConstruct { position, .. } = &record.message {
            focus.push(*position);
        }
    }
    let pending: Vec<usize> = (0..player.templates.len())
        .filter(|&t| {
            !animated.contains(&t)
                && !view
                    .static_models
                    .iter()
                    .any(|m| m.unit == player.templates[t].name)
                && player.templates[t].draw.is_some()
        })
        .collect();
    for t in pending {
        let template = &player.templates[t];
        let draw = template.draw.as_ref().unwrap();
        let model = load_model(vfs, template, draw)?;
        let plan = model::prepare(&model);
        view.static_models.push(terrain::StaticModel {
            unit: template.name.clone(),
            model,
            plan,
        });
    }
    let debris: Vec<String> = player.world.core().debris_models().into_iter().collect();
    for name in debris {
        let loaded =
            rsage_assets::w3d::load(vfs, &format!("art/w3d/{}.w3d", name.to_ascii_lowercase()))
                .ok();
        if let Some(model) = loaded {
            let plan = model::prepare(&model);
            view.static_models.push(terrain::StaticModel {
                unit: format!("GenericDebris:{name}"),
                model,
                plan,
            });
        }
    }
    view.inspect = inspect;
    view.enable_pathfind_grid()?;
    if let Some(cells) = &obstacles {
        view.show_obstacles(cells);
    }
    let load = |path: &str, view: &terrain::View| {
        rsage_assets::w3d::animation::load(vfs, path, view.model.as_ref().unwrap())
    };
    // Only the Ranger clips are ported; other models (dozer, Chinook) show their
    // static bind pose, whatever their template animates.
    if !draw.model.eq_ignore_ascii_case("AIRngr_SKN")
        || (draw.primary_animation.is_none()
            && draw.moving_animation.is_none()
            && draw.dying_animation.is_none())
    {
        view.focus_positions(&focus);
        return Ok((player, view));
    }
    view.animation = Some(load(IDLE_CLIP, &view)?);
    let fire = load(
        &rifle::resolve(&draw, &view.model.as_ref().unwrap().name)?,
        &view,
    )?;
    let run = match &draw.moving_animation {
        Some((name, distance)) => Some((load(&rifle::clip_path(name)?, &view)?, *distance)),
        None => None,
    };
    let dying = draw
        .dying_animation
        .as_ref()
        .map(|name| load(&rifle::clip_path(name)?, &view))
        .transpose()?;
    let idle = &view.animation.as_ref().unwrap().clip;
    player.rifle = Some(rifle::Binding::new(
        presented
            .iter()
            .filter(|&&(_, t)| animated.contains(&t))
            .map(|&(id, _)| id),
        rifle::Config {
            idle_fps: idle.frame_rate,
            idle_frames: idle.frame_count,
            fire_fps: fire.clip.frame_rate,
            fire_frames: fire.clip.frame_count,
            dying: dying
                .as_ref()
                .map(|d| (d.clip.frame_rate, d.clip.frame_count)),
            run: run
                .as_ref()
                .map(|(r, d)| (r.clip.frame_rate, r.clip.frame_count, *d)),
        },
    ));
    player.rifle.as_mut().unwrap().templates = animated;
    view.dying_clip = dying;
    view.rifle_clip = Some(fire);
    view.run_clip = run.map(|(r, _)| r);
    view.update_actor_poses(&player)?;
    view.focus_positions(&focus);
    Ok((player, view))
}

/// A template's W3D model; a failure names the template and model.
fn load_model(
    vfs: &rsage_assets::vfs::VirtualFileSystem,
    template: &rsage_sim::objects::ThingTemplate,
    draw: &rsage_sim::objects::DrawData,
) -> Result<rsage_assets::w3d::LoadedModel, String> {
    rsage_assets::w3d::load(
        vfs,
        &format!("art/w3d/{}.w3d", draw.model.to_ascii_lowercase()),
    )
    .map_err(|e| format!("{}: model {} does not load: {e}", template.name, draw.model))
}
/// The Ranger skin's templates: the first presented one drawing `AIRngr_SKN` with an
/// animation (else the first loaded one), then every loaded template with the same
/// draw data, since they share its model and clips.
fn animated_templates(
    templates: &[rsage_sim::objects::ThingTemplate],
    order: &[usize],
) -> Vec<usize> {
    let ranger = |t: usize| {
        templates[t].draw.as_ref().is_some_and(|d| {
            d.model.eq_ignore_ascii_case("AIRngr_SKN")
                && (d.primary_animation.is_some()
                    || d.moving_animation.is_some()
                    || d.dying_animation.is_some())
        })
    };
    let Some(first) = order
        .iter()
        .copied()
        .chain(0..templates.len())
        .find(|&t| ranger(t))
    else {
        return vec![];
    };
    let mut animated = vec![first];
    animated.extend(
        (0..templates.len()).filter(|&t| t != first && templates[t].draw == templates[first].draw),
    );
    animated
}

fn execute(args: Args, session: &mut rsage_scenario::Session) -> Result<(), Box<dyn Error>> {
    let path = args.scenario.clone().ok_or("a scenario path is required")?;
    let (mut player, terrain) = prepare(session.mount(&args.profile)?, &path, false)?;
    player.paused = args.paused;
    let name = path.display().to_string();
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
        ctrl: false,
        alt: false,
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
mod animated_tests {
    use rsage_sim::objects::{DrawData, ThingTemplate};
    #[test]
    fn every_template_sharing_the_ranger_draw_animates_presented_first() {
        let draw = |model: &str, animation: Option<&str>| DrawData {
            model: model.into(),
            primary_animation: animation.map(Into::into),
            primary_mode: Some("LOOP".into()),
            moving_animation: None,
            dying_animation: None,
        };
        let template = |name: &str, d: Option<DrawData>| ThingTemplate {
            name: name.into(),
            draw: d,
            ..Default::default()
        };
        let ranger = draw("AIRngr_SKN", Some("AIRngr_SKL.AIRngr_ATA"));
        let templates = [
            template("AmericaCommandCenter", Some(draw("ABBarracks", None))),
            template("AmericaInfantryRanger", Some(ranger.clone())),
            template("AmericaVehicleDozer", Some(draw("AVDozer", None))),
            template("RangerCopy", Some(ranger)),
            template("StaticRanger", Some(draw("AIRngr_SKN", None))),
        ];
        // No Ranger at load (a skirmish start): the produced ones still animate.
        assert_eq!(super::animated_templates(&templates, &[0, 2]), [1, 3]);
        assert_eq!(super::animated_templates(&templates, &[3, 0]), [3, 1]);
        assert!(super::animated_templates(&templates[..1], &[0]).is_empty());
    }
}

#[cfg(test)]
mod shader_tests {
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

#[cfg(test)]
mod installed_team_preparation {
    /// Synthetic skirmish setup with stock data, not a shipped scenario (D34).
    /// prepare() is CPU-only: no EventLoop, window, device or GPU.
    #[test]
    fn stock_team_catalog_prepares_without_changing_the_authoritative_world() {
        let Some(profile) = std::env::var_os("RSAGE_PROFILE") else {
            eprintln!("skipped: set RSAGE_PROFILE for installed-content checks");
            return;
        };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut session = rsage_scenario::Session::default();
        let vfs = session.mount(&root.join(profile)).unwrap();
        let path = root.join(format!(
            "target/viewer-team-preparation-{}.json",
            std::process::id()
        ));
        let fixture = serde_json::json!({
            "schema_version":2,"rules":rsage_sim::RULES,"content_fingerprint":vfs.fingerprint,
            "seed":7,"tick_limit":30,"objects":[],"messages":[],"assertions":[],"map_objects":true,
            "terrain":{"map":"maps/tournament desert/tournament desert.map","active_boundary":0},
            "skirmish":{"money":10000,"players":[{"player":1,"template":"FactionAmerica","start":1},{"player":2,"template":"FactionAmerica","start":2,"ai":true}]},
            "review":"Synthetic installed-data team preparation contract","expect":[]
        });
        std::fs::write(&path, serde_json::to_vec(&fixture).unwrap()).unwrap();
        let expected = rsage_scenario::load_with_vfs(vfs, &path).unwrap();
        let (player, view) = super::prepare(vfs, &path, false).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(
            expected.initial.core().checksum(),
            player.world.core().checksum()
        );
        assert!(
            view.static_models
                .iter()
                .any(|m| m.unit == "AmericaVehicleHumvee")
        );
        assert!(
            player
                .world
                .core()
                .team_system()
                .unwrap()
                .specs
                .iter()
                .any(|s| s.units.iter().any(|u| u.name == "AmericaInfantryRanger"))
        );
    }
}
