//! `WaterTracksRenderSystem`: the breaking waves that a map's `.wak` file (beside the
//! `.map`) places along its shores. Each record is a start and end point and a
//! `waveType`. The wave starts `m_waveDistance` behind the start, travels along
//! start->end at `m_initialVelocity` while its front widens to `m_finalWidth`, and
//! reaches the beach. Its front then decelerates to a stop and retreats while the
//! back keeps compressing forward, and the wave fades out over `m_fadeMs`. Types with
//! a second-wave offset add a mirrored second wave half a cycle later. Every drawn
//! frame advances each wave 33 ms (`update` replaces the measured time), so waves keep
//! moving while the game is paused. They draw as alpha-blended quads 1.5 above the
//! water under the wave's tail, two-sided and shrouded, after the water and the sky
//! box, only while the soft water edge is on and the transparent water depth is not
//! zero (`flush`). Original source copyright Electronic Arts; see docs/LICENSE.md and
//! docs/NOTICE.md.

/// `waveInfo`: final width, final height, start distance from the beach, velocity
/// (per ms), fade ms, initial width fraction, initial height/width fraction, time to
/// compress (ms) and the second wave's time offset (ms).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Info {
    final_width: f32,
    final_height: f32,
    distance: f32,
    velocity: f32,
    fade_ms: i32,
    initial_width_fraction: f32,
    initial_height_fraction: f32,
    compress_ms: i32,
    second_offset: i32,
}
/// `waveTypeInfo`: Pond, Ocean, Close Ocean, Close Ocean Double and Radial, all on
/// wave256.tga.
const INFO: [Info; 5] = [
    info(28.0, 18.0, 25.0, 0.018, 900, 0.01, 0.18, 1500, 0),
    info(55.0, 36.0, 80.0, 0.015, 2000, 0.5, 0.18, 1000, 6267),
    info(55.0, 36.0, 80.0, 0.015, 2000, 0.05, 0.18, 1000, 6267),
    info(55.0, 36.0, 80.0, 0.015, 4000, 0.01, 0.18, 2000, 6267),
    info(55.0, 27.0, 80.0, 0.015, 2000, 0.01, 8.0, 2000, 5367),
];
#[allow(clippy::too_many_arguments)]
const fn info(
    final_width: f32,
    final_height: f32,
    distance: f32,
    velocity: f32,
    fade_ms: i32,
    initial_width_fraction: f32,
    initial_height_fraction: f32,
    compress_ms: i32,
    second_offset: i32,
) -> Info {
    Info {
        final_width,
        final_height,
        distance,
        velocity,
        fade_ms,
        initial_width_fraction,
        initial_height_fraction,
        compress_ms,
        second_offset,
    }
}
pub const TEXTURE: &str = "wave256.tga";
/// The system's 2000 pre-allocated WaterTracksObj.
const MODULES: usize = 2000;
/// `update`'s fixed step: `1.0f / 30.0f * 1000.0f` into an Int.
const STEP_MS: i32 = 33;

/// One `WaterTracksObj`.
#[derive(Debug, Clone, PartialEq)]
struct Wave {
    /// m_startPos, m_perpDir and m_waveDir (scaled to m_waveDistance).
    start: [f32; 2],
    perp: [f32; 2],
    dir: [f32; 2],
    velocity: f32,
    fade_ms: i32,
    total_ms: i32,
    elapsed_ms: i32,
    initial_width: f32,
    initial_height: f32,
    final_width: f32,
    final_height: f32,
    reach_ms: f32,
    front_acc: f32,
    stop_ms: f32,
    back_acc: f32,
    compress_ms: f32,
    flip_u: bool,
}
fn rotate([x, y]: [f32; 2], theta: f32) -> [f32; 2] {
    let (s, c) = (theta.sin(), theta.cos());
    [x * c - y * s, x * s + y * c]
}
fn normalize([x, y]: [f32; 2]) -> [f32; 2] {
    let length = (x * x + y * y).sqrt();
    if length > 0.0 {
        [x / length, y / length]
    } else {
        [x, y]
    }
}
impl Wave {
    /// `WaterTracksObj::init(width = m_finalHeight, length = m_finalWidth, ...)`.
    fn new(info: &Info, start: [f32; 2], end: [f32; 2], offset: i32, flip_u: bool) -> Self {
        let perp = normalize(rotate(
            [end[0] - start[0], end[1] - start[1]],
            -std::f32::consts::FRAC_PI_2,
        ));
        let unit = rotate(perp, std::f32::consts::PI / 2.0);
        let dir = [unit[0] * info.distance, unit[1] * info.distance];
        let velocity = info.velocity;
        let initial_width = info.final_width * info.initial_width_fraction;
        let final_height = info.final_height;
        let reach_ms = (info.distance - final_height) / velocity;
        let front_acc = -(velocity * velocity) / (2.0 * final_height);
        let stop_ms = -velocity / front_acc;
        let retreat_ms = (2.0 * final_height / front_acc).abs().sqrt();
        let initial_height = initial_width * info.initial_height_fraction;
        Wave {
            start: [start[0] - dir[0], start[1] - dir[1]],
            perp,
            dir,
            velocity,
            fade_ms: info.fade_ms,
            total_ms: (reach_ms + stop_ms + retreat_ms) as i32,
            elapsed_ms: offset,
            initial_width,
            initial_height,
            final_width: info.final_width,
            final_height,
            reach_ms,
            front_acc,
            stop_ms,
            back_acc: 2.0 * initial_height / (stop_ms * stop_ms),
            compress_ms: info.compress_ms as f32,
            flip_u,
        }
    }
    /// `render`'s moving-wave branch: the tail and front left edges, the width
    /// fraction and the alpha at the current time.
    fn shape(&self) -> ([f32; 2], [f32; 2], f32, f32) {
        let e = self.elapsed_ms as f32;
        let length = (self.dir[0] * self.dir[0] + self.dir[1] * self.dir[1]).sqrt();
        let along = |d: f32| [self.dir[0] / length * d, self.dir[1] / length * d];
        let add = |a: [f32; 2], b: [f32; 2]| [a[0] + b[0], a[1] + b[1]];
        let sub = |a: [f32; 2], b: [f32; 2]| [a[0] - b[0], a[1] - b[1]];
        let side = |w: f32| [self.perp[0] * w, self.perp[1] * w];
        if e < self.reach_ms {
            let alpha = e / self.reach_ms;
            let width = (self.initial_width + alpha * (self.final_width - self.initial_width))
                / self.final_width;
            let front = sub(
                add(self.start, along(self.velocity * e)),
                side(self.final_width * 0.5 * width),
            );
            let tail = sub(front, along(self.initial_height));
            return (tail, front, width, alpha);
        }
        let beach = add(self.start, along(self.velocity * self.reach_ms));
        let t = e - self.reach_ms;
        let front = sub(
            add(
                beach,
                along(self.velocity * t + 0.5 * self.front_acc * t * t),
            ),
            side(self.final_width * 0.5),
        );
        let backtrack = (e - self.reach_ms - self.stop_ms).max(0.0);
        let alpha = 1.0 - (backtrack / self.fade_ms as f32).min(1.0);
        let mut tail = sub(beach, along(self.initial_height));
        if e > self.reach_ms + self.stop_ms + self.compress_ms {
            let held = self.stop_ms + self.compress_ms;
            tail = add(tail, along(0.5 * self.back_acc * held * held));
            let after = e - (self.reach_ms + self.stop_ms + self.compress_ms);
            tail = add(tail, along(0.5 * self.front_acc * after * after));
        } else {
            tail = add(tail, along(0.5 * self.back_acc * t * t));
        }
        (sub(tail, side(self.final_width * 0.5)), front, 1.0, alpha)
    }
}

/// The map's waves.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Waves {
    waves: Vec<Wave>,
}
impl Waves {
    /// `loadTracks`: 20-byte records (start, end, waveType) counted by the file's
    /// last four bytes. A record matching a bound wave is skipped and still uses up
    /// one count (`goto tryagain` reads the next record without the loop's test).
    /// Types past Radial are not loaded (the original reads past its table).
    pub fn parse(bytes: &[u8]) -> Self {
        let mut out = Self::default();
        let Some(tail) = bytes.len().checked_sub(4) else {
            return out;
        };
        let count = i32::from_le_bytes(bytes[tail..].try_into().unwrap()).max(0) as usize;
        let real = |at: usize| {
            bytes
                .get(at..at + 4)
                .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        };
        let mut seen: Vec<([f32; 2], [f32; 2], i32)> = vec![];
        let mut flip = false;
        let mut at = 0;
        let mut read = || {
            let record = (
                [real(at)?, real(at + 4)?],
                [real(at + 8)?, real(at + 12)?],
                bytes
                    .get(at + 16..at + 20)
                    .map(|b| i32::from_le_bytes(b.try_into().unwrap()))?,
            );
            at += 20;
            Some(record)
        };
        let mut i = 0;
        'records: while i < count {
            let Some(mut record) = read() else { break };
            // tryagain: a duplicate of a bound wave uses up a count and reads on.
            while seen.contains(&record) {
                i += 1;
                let Some(next) = read() else { break 'records };
                record = next;
            }
            i += 1;
            let (start, end, kind) = record;
            let Some(info) = usize::try_from(kind).ok().and_then(|k| INFO.get(k)) else {
                continue;
            };
            if out.waves.len() >= MODULES {
                continue;
            }
            seen.push(record);
            flip = !flip;
            out.waves.push(Wave::new(info, start, end, 0, flip));
            if info.second_offset != 0 && out.waves.len() < MODULES {
                out.waves
                    .push(Wave::new(info, start, end, info.second_offset, !flip));
            }
        }
        out
    }
    pub fn is_empty(&self) -> bool {
        self.waves.is_empty()
    }
    /// One drawn frame: `update`'s fixed step, then `render`'s restart of a wave
    /// whose cycle is over.
    pub fn advance(&mut self) {
        for w in &mut self.waves {
            w.elapsed_ms += STEP_MS;
            if w.elapsed_ms >= w.total_ms {
                w.elapsed_ms = 0;
            }
        }
    }
    /// The waves' quads in game space: tail left, tail right, front left and front
    /// right, each at the water height under the tail plus 1.5 (a wave whose tail is
    /// over no water is skipped), the alpha in the last field; two strip triangles
    /// each.
    pub fn mesh(
        &self,
        water: impl Fn(f32, f32) -> Option<f32>,
    ) -> (Vec<crate::tracks::MeshVertex>, Vec<u32>) {
        let (mut vertices, mut indices) = (vec![], vec![]);
        for w in &self.waves {
            let (tail, front, width, alpha) = w.shape();
            let Some(height) = water(tail[0], tail[1]) else {
                continue;
            };
            let z = height + 1.5;
            let across = [
                w.perp[0] * w.final_width * width,
                w.perp[1] * w.final_width * width,
            ];
            let alpha = ((alpha * 255.0) as i32 & 0xff) as f32 / 255.0;
            let (u0, u1) = if w.flip_u { (1.0, 0.0) } else { (0.0, 1.0) };
            let base = vertices.len() as u32;
            for (p, uv) in [
                (tail, [u0, 0.0]),
                ([tail[0] + across[0], tail[1] + across[1]], [u1, 0.0]),
                (front, [u0, 1.0]),
                ([front[0] + across[0], front[1] + across[1]], [u1, 1.0]),
            ] {
                vertices.push(([p[0], p[1], z], uv, alpha));
            }
            // The 2x2 strip's indices 2, 0, 3, 1.
            indices.extend([2, 0, 3, 0, 3, 1].map(|i| base + i));
        }
        (vertices, indices)
    }
    /// Most quads `mesh` can return.
    pub const MAX_WAVES: usize = MODULES;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(start: [f32; 2], end: [f32; 2], kind: i32) -> Vec<u8> {
        [start[0], start[1], end[0], end[1]]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .chain(kind.to_le_bytes())
            .collect()
    }

    /// Source-derived WaterTracksObj: a pond wave starts 25 behind its start point
    /// and moves along start->end at 0.018 a ms, widening from 1% of 28; it reaches
    /// the beach after (25 - 18) / 0.018 ms, stops at the start point and fades out. An ocean
    /// wave adds a flipped second wave 6267 ms in. A duplicate record uses up a
    /// count.
    #[test]
    fn wak_waves_travel_to_the_beach_and_fade() {
        let mut bytes = record([100.0, 50.0], [100.0, 150.0], 0);
        bytes.extend(record([100.0, 50.0], [100.0, 150.0], 0));
        bytes.extend(record([0.0, 0.0], [0.0, 10.0], 1));
        bytes.extend(record([0.0, 0.0], [10.0, 0.0], 1));
        bytes.extend(3i32.to_le_bytes());
        let waves = Waves::parse(&bytes);
        // The pond wave and the first ocean pair; the duplicate used up the count
        // the second ocean record needed.
        assert_eq!(waves.waves.len(), 3);
        let pond = &waves.waves[0];
        assert!((pond.start[0] - 100.0).abs() < 1e-3 && (pond.start[1] - 25.0).abs() < 1e-3);
        let reach = (25.0 - 18.0) / 0.018;
        assert!((pond.reach_ms - reach).abs() < 1e-2);
        let (tail, front, width, alpha) = pond.shape();
        assert_eq!((width, alpha), (0.01, 0.0));
        // The front's left edge: half of 1% of 28 along -perp.
        assert!((front[0] - 99.86).abs() < 1e-3, "{front:?}");
        assert!((front[1] - 25.0).abs() < 1e-3);
        assert!((tail[1] - (25.0 - 0.28 * 0.18)).abs() < 1e-3, "{tail:?}");
        let mut later = pond.clone();
        later.elapsed_ms = reach as i32 + 1;
        let (_, front, width, alpha) = later.shape();
        assert_eq!((width, alpha), (1.0, 1.0));
        // At the beach, 7 on; it then decelerates over the last 18 to the start point.
        assert!((front[1] - 32.0).abs() < 0.1, "{front:?}");
        later.elapsed_ms = (reach + later.stop_ms) as i32;
        assert!((later.shape().1[1] - 50.0).abs() < 0.1);
        later.elapsed_ms = later.total_ms - 1;
        assert!(later.shape().3 < 1.0);
        let mut ocean = record([0.0, 0.0], [0.0, 10.0], 1);
        ocean.extend(1i32.to_le_bytes());
        let ocean = Waves::parse(&ocean);
        assert_eq!(ocean.waves.len(), 2);
        assert_eq!(ocean.waves[1].elapsed_ms, 6267);
        assert_ne!(ocean.waves[0].flip_u, ocean.waves[1].flip_u);
        let mut stepped = ocean.clone();
        stepped.advance();
        assert_eq!(stepped.waves[0].elapsed_ms, 33);
        let total = stepped.waves[0].total_ms;
        stepped.waves[0].elapsed_ms = total - 10;
        stepped.advance();
        assert_eq!(stepped.waves[0].elapsed_ms, 0);
        let (vertices, indices) = ocean.mesh(|_, _| Some(5.0));
        assert_eq!((vertices.len(), indices.len()), (8, 12));
        assert!(vertices.iter().all(|v| v.0[2] == 6.5));
        assert!(ocean.mesh(|_, _| None).0.is_empty());
    }

    /// Local integration: Tournament Desert's `.wak` holds one wave; Tournament
    /// Island's lie on its water.
    #[test]
    fn stock_wak_files_load() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let desert = Waves::parse(
            &vfs.read("maps/tournament desert/tournament desert.wak")
                .unwrap(),
        );
        assert!(
            !desert.is_empty() && desert.waves.len() <= 2,
            "{}",
            desert.waves.len()
        );
        let island = Waves::parse(
            &vfs.read("maps/tournament island/tournament island.wak")
                .unwrap(),
        );
        assert!(island.waves.len() > 100, "{}", island.waves.len());
    }
}
