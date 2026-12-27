//! Host frame timing (`perf.log` beside the session export) for diagnosing lag in
//! game client sessions. It reads clocks only on the host and never feeds the world.
use std::io::Write;
use std::time::{Duration, Instant};

/// A frame whose work or redraw gap reaches this is logged with its phases.
const SLOW: Duration = Duration::from_millis(40);
/// Summary interval in wall time.
const SUMMARY: Duration = Duration::from_secs(10);

/// Named phase durations accumulated since the last `take`.
#[derive(Default)]
pub struct Laps {
    mark: Option<Instant>,
    phases: Vec<(&'static str, Duration)>,
}
impl Laps {
    pub fn start(&mut self) {
        self.mark = Some(Instant::now());
    }
    /// Adds the time since the previous `start`/`lap` to `name`.
    pub fn lap(&mut self, name: &'static str) {
        let now = Instant::now();
        let spent = self.mark.map_or(Duration::ZERO, |m| now - m);
        self.mark = Some(now);
        self.add(name, spent);
    }
    /// `lap`, with the `parts` measured inside it reported separately.
    pub fn lap_parts(&mut self, name: &'static str, parts: &mut Laps) {
        let now = Instant::now();
        let spent = self.mark.map_or(Duration::ZERO, |m| now - m);
        self.mark = Some(now);
        let parts = parts.take();
        self.add(name, spent.saturating_sub(parts.iter().map(|p| p.1).sum()));
        for (part, d) in parts {
            self.add(part, d);
        }
    }
    pub fn add(&mut self, name: &'static str, spent: Duration) {
        match self.phases.iter_mut().find(|(n, _)| *n == name) {
            Some((_, d)) => *d += spent,
            None => self.phases.push((name, spent)),
        }
    }
    pub fn take(&mut self) -> Vec<(&'static str, Duration)> {
        self.mark = None;
        std::mem::take(&mut self.phases)
    }
}

/// What one redraw did besides its phases.
pub struct Frame {
    pub tick: u32,
    pub ticks: u32,
    /// The slowest single `World::step` in this frame.
    pub worst_step: Duration,
    pub objects: usize,
    pub particles: usize,
    pub systems: usize,
}

#[derive(Default)]
struct Window {
    frames: u32,
    ticks: u32,
    slow: u32,
    work: Duration,
    worst: Duration,
    worst_gap: Duration,
    worst_step: Duration,
    phases: Laps,
}

pub struct Perf {
    out: Option<Box<dyn Write>>,
    last: Option<Instant>,
    since: Instant,
    window: Window,
}
impl Perf {
    /// Truncates `path`; a log that cannot be created stays silent.
    pub fn create(path: &std::path::Path) -> Self {
        let out = std::fs::File::create(path)
            .map(|f| Box::new(std::io::LineWriter::new(f)) as Box<dyn Write>)
            .map_err(|error| crate::report!("Perf log {}: {error}", path.display()))
            .ok();
        Self::to(out)
    }
    /// No perf log.
    pub fn none() -> Self {
        Self::to(None)
    }
    fn to(out: Option<Box<dyn Write>>) -> Self {
        Self {
            out,
            last: None,
            since: Instant::now(),
            window: Window::default(),
        }
    }
    fn write(&mut self, line: String) {
        if let Some(out) = &mut self.out
            && writeln!(out, "{line}").is_err()
        {
            self.out = None;
        }
    }
    /// Ends a redraw that began at `start`: host phases then playback phases.
    pub fn frame(&mut self, start: Instant, host: &mut Laps, play: &mut Laps, frame: Frame) {
        let now = Instant::now();
        let gap = self.last.map_or(Duration::ZERO, |l| start - l);
        self.last = Some(start);
        let work = now - start;
        let phases: Vec<_> = play.take().into_iter().chain(host.take()).collect();
        let w = &mut self.window;
        w.frames += 1;
        w.ticks += frame.ticks;
        w.work += work;
        w.worst = w.worst.max(work);
        w.worst_gap = w.worst_gap.max(gap);
        w.worst_step = w.worst_step.max(frame.worst_step);
        for &(name, spent) in &phases {
            w.phases.add(name, spent);
        }
        let counts = format!(
            "objects {} systems {} particles {}",
            frame.objects, frame.systems, frame.particles
        );
        if work >= SLOW || gap >= SLOW {
            self.window.slow += 1;
            self.write(format!(
                "T{} slow frame {} gap {} ticks {} worst step {} | {} | {counts}",
                frame.tick,
                ms(work),
                ms(gap),
                frame.ticks,
                ms(frame.worst_step),
                list(&phases, 1),
            ));
        }
        if now - self.since >= SUMMARY {
            let w = std::mem::take(&mut self.window);
            let frames = w.frames.max(1);
            let wall = now - self.since;
            // Wall time outside redraws, input handling and the event loop's sleep:
            // blocking in the windowing system or compositor.
            let outside: Duration = (w.phases.phases.iter())
                .filter(|(n, _)| matches!(*n, "events" | "idle"))
                .map(|p| p.1)
                .sum();
            let other = wall.saturating_sub(w.work + outside);
            let mut phases = w.phases.phases;
            phases.sort_by_key(|p| std::cmp::Reverse(p.1));
            self.write(format!(
                "T{} summary {:.1}s: frames {} slow {} ticks {} avg frame {} other {} worst {} worst gap {} worst step {} | avg {} | {counts}",
                frame.tick,
                wall.as_secs_f32(),
                w.frames,
                w.slow,
                w.ticks,
                ms(w.work / frames),
                ms(other / frames),
                ms(w.worst),
                ms(w.worst_gap),
                ms(w.worst_step),
                list(&phases, frames),
            ));
            self.since = now;
        }
    }
}
fn ms(d: Duration) -> String {
    format!("{:.1}ms", d.as_secs_f64() * 1e3)
}
fn list(phases: &[(&'static str, Duration)], per: u32) -> String {
    phases
        .iter()
        .map(|(n, d)| format!("{n} {}", ms(*d / per)))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    struct Shared(Arc<Mutex<Vec<u8>>>);
    impl Write for Shared {
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(data);
            Ok(data.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    #[test]
    fn slow_frames_log_their_phases() {
        let buffer = Arc::new(Mutex::new(vec![]));
        let mut perf = Perf::to(Some(Box::new(Shared(buffer.clone()))));
        let (mut host, mut play) = (Laps::default(), Laps::default());
        let frame = |tick| Frame {
            tick,
            ticks: 1,
            worst_step: Duration::from_millis(45),
            objects: 3,
            particles: 0,
            systems: 0,
        };
        let start = Instant::now();
        play.add("sim", Duration::from_millis(45));
        host.add("draw", Duration::from_millis(2));
        perf.frame(start - SLOW, &mut host, &mut play, frame(7));
        perf.frame(Instant::now(), &mut host, &mut play, frame(8));
        let text = String::from_utf8(buffer.lock().unwrap().clone()).unwrap();
        let first = text.lines().next().unwrap();
        assert!(first.starts_with("T7 slow frame "), "{first}");
        assert!(first.contains("| sim 45.0ms draw 2.0ms |"), "{first}");
        // The second frame is fast but follows a long gap.
        assert!(text.lines().nth(1).unwrap().starts_with("T8 slow frame"));
    }
    /// Synthetic: the summary charges wall time outside redraws, input handling and
    /// the event loop's sleep to `other`.
    #[test]
    fn summaries_report_unattributed_wall_time() {
        let buffer = Arc::new(Mutex::new(vec![]));
        let mut perf = Perf::to(Some(Box::new(Shared(buffer.clone()))));
        let (mut host, mut play) = (Laps::default(), Laps::default());
        // 10 s of wall time: one redraw of almost no work, 4 s asleep, 1 s of input.
        perf.since = Instant::now() - SUMMARY;
        host.add("idle", Duration::from_secs(4));
        host.add("events", Duration::from_secs(1));
        let frame = Frame {
            tick: 3,
            ticks: 1,
            worst_step: Duration::ZERO,
            objects: 0,
            particles: 0,
            systems: 0,
        };
        perf.frame(Instant::now(), &mut host, &mut play, frame);
        let text = String::from_utf8(buffer.lock().unwrap().clone()).unwrap();
        let summary = text.lines().find(|l| l.contains("summary")).unwrap();
        let other = summary.split(" other ").nth(1).unwrap();
        let other: f64 = other.split("ms").next().unwrap().parse().unwrap();
        assert!((4990.0..5100.0).contains(&other), "{summary}");
    }
}
