//! The viewer's debug log (`viewer.log` beside the session export): what the stock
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
                eprintln!("Debug log: {}", path.display());
                Self::to(Box::new(std::io::LineWriter::new(file)))
            }
            Err(error) => {
                eprintln!("Debug log {}: {error}", path.display());
                Self::default()
            }
        }
    }
    fn to(out: Box<dyn Write>) -> Self {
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
                let state = match (view.state, view.goal_object, view.goal_position) {
                    (None, ..) => "AI not ported".to_string(),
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
        if player.finished() {
            let verdict = if player.passed() { "pass" } else { "fail" };
            self.line(player, &format!("Tick limit: assertions {verdict}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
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
    }
}
