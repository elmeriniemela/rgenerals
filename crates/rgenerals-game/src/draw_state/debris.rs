//! `W3DDebrisDraw`'s AnimationSet clips for OCL debris (riders thrown off GLA bikes
//! and Technicals, and terrorists): INITIAL plays once, FLYING loops, and FINAL plays
//! once after landing, which plays FXFinal. A FINAL of `STOP` holds the FLYING clip's
//! first frame. Every GenericDebris object of one model shares a binding whose
//! condition states are the model's sets and phases, selected by synthetic flags.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use super::{Binding, Track};
use rgenerals_sim::objects::{ConditionModel, DrawAnimation, DrawData};

/// The draw module this file ports.
#[cfg(test)]
pub const DRAW: &str = "W3DDebrisDraw";

/// W3DDebrisDraw's INITIAL, FLYING and FINAL.
const FINAL: u8 = 2;
/// `MIN_FINAL_FRAMES`.
const MIN_FINAL_FRAMES: u32 = 3;

/// The flag selecting set `set`'s phase `phase`.
fn flag(set: usize, phase: u8) -> String {
    format!("DEBRIS_{set}_{phase}")
}

/// A debris model's synthetic draw: one condition state per set and phase, in the
/// modes `doDrawModule` gives them (ONCE, LOOP, ONCE; MANUAL for STOP).
pub fn draw(model: &str, sets: &[[String; 3]]) -> DrawData {
    let mut states = vec![];
    for (k, [initial, flying, last]) in sets.iter().enumerate() {
        let stop = last.eq_ignore_ascii_case("STOP");
        let clips = [initial, flying, if stop { flying } else { last }];
        for (phase, clip) in clips.into_iter().enumerate() {
            let mode = match phase {
                1 => "LOOP",
                2 if stop => "MANUAL",
                _ => "ONCE",
            };
            states.push(ConditionModel {
                flags: vec![vec![flag(k, phase as u8)]],
                model: model.to_owned(),
                animations: (!clip.is_empty())
                    .then(|| DrawAnimation {
                        name: clip.clone(),
                        idle: false,
                        distance: 0.0,
                    })
                    .into_iter()
                    .collect(),
                animation_mode: mode.into(),
                ..Default::default()
            });
        }
    }
    DrawData {
        model: model.to_owned(),
        condition_models: states,
        ..Default::default()
    }
}

/// One debris drawable's `m_state` and `m_frames`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    phase: u8,
    frames: u32,
}

impl Binding {
    /// `W3DDebrisDraw::doDrawModule` for each debris of this binding's model: land
    /// into FINAL after MIN_FINAL_FRAMES, else advance when a ONCE clip completes;
    /// entering FINAL leaves FXFinal for the host to play.
    pub(super) fn step_debris(&mut self, world: &rgenerals_scenario::World, model: &str) {
        let core = world.core();
        let mut tracks = std::mem::take(&mut self.tracks);
        tracks.retain(|t| {
            core.object(t.id).is_some_and(|o| {
                o.debris_anim().is_some() && o.debris_model().is_some_and(|m| m == model)
            })
        });
        for actor in world.actors() {
            let Some(o) = core.object(actor.id) else {
                continue;
            };
            let Some(anim) = o.debris_anim() else {
                continue;
            };
            if o.debris_model() != Some(model) {
                continue;
            }
            let Some(set) = self.debris_sets.iter().position(|s| *s == anim.clips) else {
                continue;
            };
            let at = tracks
                .iter()
                .position(|t| t.id == actor.id)
                .unwrap_or_else(|| {
                    tracks.push(Track::new(actor.id));
                    tracks.len() - 1
                });
            let track = &mut tracks[at];
            let clips = &self.debris_sets[set];
            let clip = |phase: u8| match phase {
                FINAL if clips[2].eq_ignore_ascii_case("STOP") => &clips[1],
                p => &clips[p as usize],
            };
            // isAnimationComplete: an HLOD's ONCE clip on its last frame.
            let complete = track
                .current
                .is_some_and(|c| !self.states[c].animations.is_empty())
                && track.mode == "ONCE"
                && track.complete;
            let state = track.debris.get_or_insert_with(Default::default);
            let old = state.phase;
            if state.phase != FINAL
                && !core.above_terrain(actor.id)
                && state.frames > MIN_FINAL_FRAMES
            {
                state.phase = FINAL;
            } else if state.phase < FINAL && complete {
                state.phase += 1;
            }
            state.frames += 1;
            let phase = state.phase;
            // A missing clip keeps the render object's current one, and plays no FX.
            let has_clip = !clip(phase).is_empty();
            track.debris_fx = (has_clip && phase == FINAL && old != FINAL)
                .then(|| anim.fx_final.clone())
                .flatten();
            if has_clip || track.current.is_none() {
                let name = flag(set, phase);
                self.step_track_duration(track, &[name.as_str()], 0.0, None, false);
            } else if let Some(current) = track.current {
                let name = self.states[current].flags[0][0].clone();
                self.step_track_duration(track, &[name.as_str()], 0.0, None, false);
            }
        }
        tracks.sort_by_key(|t| {
            world
                .actors()
                .iter()
                .position(|a| a.id == t.id)
                .unwrap_or(usize::MAX)
        });
        self.tracks = tracks;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived W3DDebrisDraw: each set's phases are ONCE, LOOP and ONCE, and a
    /// FINAL of STOP holds the FLYING clip.
    #[test]
    fn debris_sets_play_once_loop_and_stop() {
        let sets = [
            ["S.A1".to_string(), "S.A2".to_string(), "S.A3".to_string()],
            ["S.B1".to_string(), "S.B2".to_string(), "STOP".to_string()],
        ];
        let d = draw("skin", &sets);
        let modes: Vec<_> = d
            .condition_models
            .iter()
            .map(|s| {
                (
                    s.flags[0][0].as_str(),
                    s.animation_mode.as_str(),
                    s.animations[0].name.as_str(),
                )
            })
            .collect();
        assert_eq!(
            modes,
            [
                ("DEBRIS_0_0", "ONCE", "S.A1"),
                ("DEBRIS_0_1", "LOOP", "S.A2"),
                ("DEBRIS_0_2", "ONCE", "S.A3"),
                ("DEBRIS_1_0", "ONCE", "S.B1"),
                ("DEBRIS_1_1", "LOOP", "S.B2"),
                ("DEBRIS_1_2", "MANUAL", "S.B2"),
            ]
        );
    }
}
