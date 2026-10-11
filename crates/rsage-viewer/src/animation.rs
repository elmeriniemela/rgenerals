//! Explicit preview clip timing; never part of authoritative simulation.
use rsage_assets::w3d::animation::advance_loop;
#[derive(Default)]
pub struct Clock {
    pub frame: f32,
    tick: u32,
}
impl Clock {
    pub fn seek_tick(&mut self, tick: u32, fps: u32, frames: u32) {
        if tick < self.tick {
            self.frame = 0.0;
            self.tick = 0;
        }
        while self.tick < tick {
            self.frame = advance_loop(self.frame, fps as f32 / 30.0, frames);
            self.tick += 1;
        }
    }
    pub fn advance_seconds(&mut self, seconds: f32, fps: u32, frames: u32) {
        self.frame = advance_loop(self.frame, fps as f32 * seconds, frames);
    }
}
#[derive(serde::Serialize)]
pub struct Frame {
    pub tick: u32,
    pub requested_frame: f32,
    pub sampled_frame: i32,
    pub geometry_sha256: String,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pause_skipped_redraws_speed_restart_and_single_steps_sample_same_ticks() {
        for fps in [24, 30, 60] {
            let mut per_tick = Clock::default();
            let mut batched = Clock::default();
            for tick in 0..400 {
                per_tick.seek_tick(tick, fps, 168);
                if tick % 7 == 0 {
                    batched.seek_tick(tick, fps, 168);
                    assert_eq!(per_tick.frame.to_bits(), batched.frame.to_bits());
                    let held = batched.frame.to_bits();
                    batched.seek_tick(tick, fps, 168);
                    assert_eq!(held, batched.frame.to_bits());
                }
            }
            batched.seek_tick(0, fps, 168);
            assert_eq!(batched.frame, 0.0);
            let mut restarted = Clock::default();
            for tick in 0..400 {
                batched.seek_tick(tick, fps, 168);
                restarted.seek_tick(tick, fps, 168);
                assert_eq!(batched.frame.to_bits(), restarted.frame.to_bits());
            }
        }
    }
}
