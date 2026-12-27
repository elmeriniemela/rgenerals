//! The game client's debug log (`game.log` beside the session export): what the stock
//! interface does not show. It reads the world and never changes it.
use crate::playback::Playback;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;

#[derive(Default)]
pub struct Log {
    out: Option<Box<dyn Write>>,
    /// `World::boundaries` already read, and the notes already reported.
    boundaries: usize,
    notes: BTreeSet<String>,
    /// The last logged AI line of each selected object.
    ai: BTreeMap<u32, String>,
    tick: Option<u32>,
    outcome: bool,
    marks: usize,
}
/// A mark describes, and its trace follows, the AI objects this close to the marked
/// point (2D distance).
pub const MARK_RADIUS: f32 = 200.0;
/// The trace of a mark covers the ticks this long before it (15 s).
#[cfg(test)]
pub const TRACE_TICKS: u32 = 450;
/// The game client's own log (`client.log` beside the sessions, one per run): every
/// terminal message, timed, so a load error or crash outlives the terminal.
static CLIENT: std::sync::Mutex<Option<std::io::LineWriter<std::fs::File>>> =
    std::sync::Mutex::new(None);
/// Starts `client.log` at `path` for this run, and records panics in it.
pub fn open_client(path: &std::path::Path) {
    let created = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::File::create(path));
    match created {
        Ok(file) => {
            *CLIENT.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(std::io::LineWriter::new(file));
        }
        Err(error) => return eprintln!("Client log {}: {error}", path.display()),
    }
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        client_line(&format!("panic: {info}"));
        previous(info);
    }));
}
/// One `client.log` line, prefixed with the local time.
fn client_line(text: &str) {
    let mut client = CLIENT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(out) = client.as_mut() {
        let time = jiff::Zoned::now().strftime("%H:%M:%S");
        if writeln!(out, "{time} {text}").is_err() {
            *client = None;
        }
    }
}
/// A message for the terminal, also kept in `client.log`.
pub fn report(text: &str) {
    eprintln!("{text}");
    client_line(text);
}
/// `eprintln!` that also writes `client.log`.
#[macro_export]
macro_rules! report {
    ($($arg:tt)*) => {
        $crate::log::report(&format!($($arg)*))
    };
}
/// The game client's `--mod` folder, written at the top of every debug log so a
/// session replays with the same data (`setup_mod` reads it back).
pub static MOD: std::sync::OnceLock<Option<std::path::PathBuf>> = std::sync::OnceLock::new();
const SETUP_MOD: &str = "Setup: mod ";
/// The `--mod` folder a debug log's game ran with.
#[cfg(test)]
pub fn setup_mod(log: &str) -> Option<std::path::PathBuf> {
    log.lines()
        .next()?
        .strip_prefix(SETUP_MOD)
        .map(std::path::PathBuf::from)
}
impl Log {
    /// Truncates `path`; a log that cannot be created reports once and stays silent.
    pub fn create(path: &std::path::Path) -> Self {
        let file = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::File::create(path));
        match file {
            Ok(file) => {
                crate::report!("Debug log: {}", path.display());
                Self::to(Box::new(std::io::LineWriter::new(file)))
            }
            Err(error) => {
                crate::report!("Debug log {}: {error}", path.display());
                Self::default()
            }
        }
    }
    fn to(mut out: Box<dyn Write>) -> Self {
        if let Some(Some(path)) = MOD.get()
            && writeln!(out, "{SETUP_MOD}{}", path.display()).is_err()
        {
            return Self::default();
        }
        Self {
            out: Some(out),
            ..Default::default()
        }
    }
    /// One line, prefixed with the world tick unless it already starts with one.
    pub fn line(&mut self, player: &Playback, text: &str) {
        let Some(out) = &mut self.out else {
            return;
        };
        let line = if text.starts_with('T') && text[1..].starts_with(|c: char| c.is_ascii_digit()) {
            text.to_string()
        } else {
            format!("T{} {text}", player.world.tick())
        };
        if writeln!(out, "{line}").is_err() {
            self.out = None;
        }
    }
    /// A developer mark at the game-space point `at`: one `MARK` line listing the AI
    /// objects near it (`latest_session_traces_marks` reads it back), then each
    /// object's description. Returns the mark's number.
    pub fn mark(&mut self, player: &Playback, at: [f32; 2]) -> usize {
        self.marks += 1;
        let world = &player.world;
        let near = near(world, at);
        let ids: Vec<String> = near.iter().map(u32::to_string).collect();
        let line = format!(
            "MARK {} at {:.0} {:.0} objects {}",
            self.marks,
            at[0],
            at[1],
            ids.join(" ")
        );
        self.line(player, &line);
        let views = world.ai_views().unwrap_or_default();
        for id in near {
            if let Some(text) = describe(world, &views, id) {
                self.line(player, &text);
            }
        }
        self.marks
    }
    /// After playback advances: each unported boundary once, the selection's AI state
    /// changes, the match outcome and the scenario's tick limit result.
    pub fn observe(&mut self, player: &Playback) {
        let tick = player.world.tick();
        if self.tick == Some(tick) {
            return;
        }
        if self.tick.is_some_and(|t| tick < t) {
            *self = Self {
                out: self.out.take(),
                ..Default::default()
            };
            self.line(player, "Restarted");
        }
        self.tick = Some(tick);
        let core = player.world.core();
        let fresh: Vec<_> = core.boundaries()[self.boundaries.min(core.boundaries().len())..]
            .iter()
            .filter(|b| self.notes.insert(b.note.to_string()))
            .map(|b| format!("T{} object {}: not ported: {}", b.tick, b.object, b.note))
            .collect();
        self.boundaries = core.boundaries().len();
        for line in fresh {
            self.line(player, &line);
        }
        let selected = player.local.map(|p| core.selection(p)).unwrap_or_default();
        self.ai.retain(|id, _| selected.contains(id));
        if !selected.is_empty() {
            for view in player.world.ai_views().unwrap_or_default() {
                if !selected.contains(&view.id) {
                    continue;
                }
                // Objects without an AIUpdate (structures) have no state to log.
                let state = match (view.state, view.goal_object, view.goal_position) {
                    (None, ..) => continue,
                    (Some(s), Some(goal), _) => format!("{s} object {goal}"),
                    (Some(s), None, Some(p)) => format!("{s} {:.0} {:.0}", p[0], p[1]),
                    (Some(s), None, None) => s.to_string(),
                };
                if self.ai.get(&view.id) != Some(&state) {
                    self.line(player, &format!("object {}: {state}", view.id));
                    self.ai.insert(view.id, state);
                }
            }
        }
        if !self.outcome
            && let (Some(report), Some(local)) = (core.victory_report(), player.local)
        {
            let result = if report.winners.contains(&local) {
                Some("Victory")
            } else if report.defeated.iter().any(|(p, _)| *p == local) {
                Some("Defeat")
            } else {
                None
            };
            if let Some(result) = result {
                self.outcome = true;
                self.line(player, &format!("{result} for player {local}"));
            }
        }
    }
}

/// The files beside the session scenario that belong to its game.
const SESSION_FILES: [&str; 4] = ["game.log", "perf.log", "loaded.sav", "trace.log"];
/// Before a game (or restart) writes its session: keeps the previous game's session
/// scenario `export` and its files, moving them into a folder beside them named by
/// the local time (`20261220-124547`), so loads, restarts and later game client runs
/// never overwrite a marked game.
pub fn keep_previous(export: &std::path::Path) {
    let dir = export.parent().unwrap_or(std::path::Path::new("."));
    if !dir.join("game.log").exists() {
        return;
    }
    let kept = dir.join(jiff::Zoned::now().strftime("%Y%m%d-%H%M%S").to_string());
    if let Err(error) = std::fs::create_dir_all(&kept) {
        return crate::report!("Keeping the session in {}: {error}", kept.display());
    }
    let session = export.file_name().and_then(|n| n.to_str());
    for name in session.into_iter().chain(SESSION_FILES) {
        let from = dir.join(name);
        if from.exists()
            && let Err(error) = std::fs::rename(&from, kept.join(name))
        {
            crate::report!("Keeping {}: {error}", from.display());
        }
    }
}
/// The living objects with an AIUpdate within `MARK_RADIUS` of `at`, nearest first.
pub fn near(world: &rgenerals_scenario::World, at: [f32; 2]) -> Vec<u32> {
    let mut near: Vec<(f32, u32)> = (world.core().objects())
        .filter(|o| o.ai().is_some() && o.actor.health > 0.0)
        .map(|o| {
            let d = (o.position[0] - at[0]).hypot(o.position[1] - at[1]);
            (d, o.actor.id)
        })
        .filter(|(d, _)| *d <= MARK_RADIUS)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.into_iter().map(|(_, id)| id).collect()
}
/// One line of what an object is doing: template, owner, position, bridge layer,
/// facing and health; its AI state and goal, victim and position target, attack
/// aim/fire; its turret; its path. `views` is `World::ai_views` of the same frame.
pub fn describe(
    world: &rgenerals_scenario::World,
    views: &[rgenerals_scenario::AiView],
    id: u32,
) -> Option<String> {
    let core = world.core();
    let o = core.object(id)?;
    let p = o.position;
    let mut text = format!(
        "object {id} {} P{} at {:.1} {:.1} {:.1} layer {} facing {:.2} health {:.0}",
        core.templates()[o.template].name,
        o.actor.player,
        p[0],
        p[1],
        p[2],
        core.layer(id),
        core.orientation(id).unwrap_or(0.0),
        o.actor.health,
    );
    let Some(ai) = o.ai() else {
        return Some(text);
    };
    let s = ai.snapshot();
    if let Some(view) = views.iter().find(|v| v.id == id) {
        text += &format!(" | {}", view.state.unwrap_or("AI_NONE"));
    }
    let g = s.goal_position;
    text += &match s.goal_object {
        Some(goal) => format!(" goal object {goal}"),
        None => format!(" goal {:.0} {:.0} {:.0}", g[0], g[1], g[2]),
    };
    if let Some(victim) = ai.current_victim() {
        text += &format!(" victim {victim}");
        if let Some(v) = core.object(victim) {
            let v = v.position;
            text += &format!(" at {:.0} {:.0} {:.0}", v[0], v[1], v[2]);
        }
    }
    if let Some(t) = ai.position_target() {
        text += &format!(" attacking ground {:.0} {:.0} {:.0}", t[0], t[1], t[2]);
    }
    if s.attack.aiming {
        text += " aiming";
    }
    if s.attack.firing {
        text += " firing";
    }
    if let Some(t) = &s.turret {
        text += &format!(" | turret {:.2} pitch {:.2}", t.angle, t.pitch);
        if let Some(target) = t.target {
            text += &format!(" target {target}");
        }
    }
    if let Some(m) = &s.motion {
        text += &format!(" | path {} nodes", m.path_nodes);
        if let Some(l) = m.path_last {
            text += &format!(" to {:.0} {:.0} {:.0}", l[0], l[1], l[2]);
        }
        if m.waiting_for_path {
            text += " waiting";
        }
        if m.moving {
            text += " moving";
        }
    }
    Some(text)
}
/// The frame's shots by `ids`: slot, aim point and the victim with where it stands.
#[cfg(test)]
pub fn shots(world: &rgenerals_scenario::World, ids: &[u32]) -> Vec<String> {
    let core = world.core();
    let mut lines = vec![];
    for s in core.shots().iter().filter(|s| ids.contains(&s.source)) {
        let t = s.target;
        let mut line = format!(
            "object {} fires slot {} at {:.1} {:.1} {:.1}",
            s.source, s.slot, t[0], t[1], t[2]
        );
        if let Some(victim) = s.victim {
            line += &format!(" victim {victim}");
            if let Some(v) = core.object(victim) {
                let v = v.position;
                line += &format!(" standing at {:.1} {:.1} {:.1}", v[0], v[1], v[2]);
            }
        }
        lines.push(line);
    }
    for s in core.temp_shots().iter().filter(|s| ids.contains(&s.source)) {
        let t = s.target;
        lines.push(format!(
            "object {} fires {} at {:.1} {:.1} {:.1} victim {:?}",
            s.source, s.weapon, t[0], t[1], t[2], s.victim
        ));
    }
    lines
}
/// The `MARK` lines of a `game.log`: each mark's tick and object IDs.
#[cfg(test)]
pub fn marks(log: &str) -> Vec<(u32, Vec<u32>)> {
    log.lines()
        .filter_map(|line| {
            let (tick, rest) = line.strip_prefix('T')?.split_once(" MARK ")?;
            let (_, ids) = rest.split_once(" objects")?;
            let ids = ids.split_whitespace().filter_map(|i| i.parse().ok());
            Some((tick.parse().ok()?, ids.collect()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    /// Synthetic: a terminal message is also a timed `client.log` line.
    #[test]
    fn reports_reach_the_client_log() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let path = root.join("target/client-log-test/client.log");
        super::open_client(&path);
        crate::report!(
            "Loading {}: {}",
            "a.sav",
            "the save was made with another setup"
        );
        let text = std::fs::read_to_string(&path).unwrap();
        let line = text
            .lines()
            .find(|l| l.ends_with(" Loading a.sav: the save was made with another setup"))
            .unwrap();
        assert_eq!(line.as_bytes()[2], b':', "{line}");
    }
    struct Shared(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for Shared {
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(data);
            Ok(data.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    #[test]
    fn lines_carry_the_tick_and_restart_resets_what_was_reported() {
        let buffer = Arc::new(Mutex::new(vec![]));
        let mut log = super::Log::to(Box::new(Shared(buffer.clone())));
        let mut player = crate::playback::tests::playback();
        log.observe(&player);
        log.line(&player, "Playback speed 2x");
        log.line(&player, "T7 P1 STOP");
        player.single_step();
        player.single_step();
        log.observe(&player);
        player.restart();
        log.observe(&player);
        let text = String::from_utf8(buffer.lock().unwrap().clone()).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[..2], ["T0 Playback speed 2x", "T7 P1 STOP"]);
        assert_eq!(lines.last(), Some(&"T0 Restarted"));
        let mark = "T812 MARK 1 at 1030 760 objects 1286 2034";
        let read = super::marks(&format!("T5 P1 STOP\n{mark}\nT812 object 1286 x\n"));
        assert_eq!(read, [(812, vec![1286, 2034])]);
    }
    #[test]
    fn a_new_session_keeps_the_previous_one() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/keep_previous_session");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let export = dir.join("session.json");
        super::keep_previous(&export);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        for name in ["session.json", "game.log", "loaded.sav"] {
            std::fs::write(dir.join(name), name).unwrap();
        }
        super::keep_previous(&export);
        let kept: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
        assert_eq!(kept.len(), 1);
        let kept = kept[0].path();
        for name in ["session.json", "game.log", "loaded.sav"] {
            assert_eq!(std::fs::read_to_string(kept.join(name)).unwrap(), name);
        }
    }
}
