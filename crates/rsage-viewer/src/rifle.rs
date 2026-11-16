//! Client animation tracks driven by object condition inputs.
//! Full original Drawable model-condition matching remains unimplemented.
use rsage_assets::{Error, Result, w3d::animation::advance_loop};

#[derive(Clone, Copy)]
pub struct Config {
    pub idle_fps: u32,
    pub idle_frames: u32,
    pub fire_fps: u32,
    pub fire_frames: u32,
    pub fire_on_shot: bool,
    pub fire_once: bool,
    pub finish_between: bool,
    /// ConditionState MOVING clip: frame rate, frame count, DistanceCovered.
    pub run: Option<(u32, u32, f32)>,
    pub dying: Option<(u32, u32)>,
}
/// MSEC_PER_LOGICFRAME_REAL.
const MSEC_PER_LOGICFRAME: f32 = 1000.0 / 30.0;
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub id: u32,
    pub firing: bool,
    pub dying: bool,
    /// Playing the MOVING clip (not firing, MODELCONDITION_MOVING set).
    pub moving: bool,
    pub frame: f32,
    /// HLOD animation frame-rate multiplier (setCurAnimDurationInMsec).
    pub multiplier: f32,
}
/// Per-actor presentation inputs: MODELCONDITION_MOVING and physics speed (dist/frame).
pub fn motion_inputs(world: &rsage_scenario::World) -> Vec<(bool, f32)> {
    let core = world.core();
    let speeds: std::collections::BTreeMap<u32, f32> = core
        .physics_report()
        .map(|r| {
            r.objects
                .iter()
                .map(|o| {
                    let v = o.state.velocity;
                    (o.id, (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt())
                })
                .collect()
        })
        .unwrap_or_default();
    world
        .actors()
        .iter()
        .map(|a| {
            let moving = core
                .object(a.id)
                .and_then(|o| o.ai())
                .and_then(|ai| ai.motion())
                .is_some_and(|m| m.snapshot().model_moving);
            (moving, speeds.get(&a.id).copied().unwrap_or(0.0))
        })
        .collect()
}
pub struct Binding {
    pub tracks: Vec<Track>,
    config: Config,
    initial_ids: Vec<u32>,
    /// Only actors of these templates are drawn with the animated model, so only they
    /// get tracks (instance N uses track N).
    pub templates: Vec<usize>,
}
impl Binding {
    pub fn new(ids: impl Iterator<Item = u32>, config: Config) -> Self {
        let initial_ids: Vec<_> = ids.collect();
        Self {
            tracks: initial_ids
                .iter()
                .copied()
                .map(|id| Track {
                    id,
                    firing: false,
                    dying: false,
                    moving: false,
                    frame: 0.0,
                    multiplier: 1.0,
                })
                .collect(),
            config,
            initial_ids,
            templates: vec![],
        }
    }
    pub fn reset(&mut self) {
        let templates = std::mem::take(&mut self.templates);
        *self = Self::new(self.initial_ids.iter().copied(), self.config);
        self.templates = templates;
    }
    /// Tracks follow presented actors; `actors` gives each condition's actor and
    /// `motion` its (MOVING, speed) inputs. DYING wins, then USING_WEAPON_A, then MOVING.
    pub fn step_conditions(
        &mut self,
        actors: &[rsage_sim::Actor],
        conditions: &[rsage_sim::objects::Conditions],
        motion: &[(bool, f32)],
    ) {
        assert_eq!(actors.len(), conditions.len());
        assert_eq!(actors.len(), motion.len());
        // Destruction shrinks/reorders the presented actor list. Retain tracks by ID
        // so a survivor never inherits another actor's pose or animation time.
        self.tracks.retain(|t| actors.iter().any(|a| a.id == t.id));
        for (actor, (condition, &(moving, speed))) in
            actors.iter().zip(conditions.iter().zip(motion))
        {
            // Units created during play (production) start a fresh track.
            if !self.tracks.iter().any(|t| t.id == actor.id) {
                self.tracks.push(Track {
                    id: actor.id,
                    firing: false,
                    dying: false,
                    moving: false,
                    frame: 0.0,
                    multiplier: 1.0,
                });
            }
            let track = self
                .tracks
                .iter_mut()
                .find(|t| t.id == actor.id)
                .expect("track exists");
            let dying = condition.dying && self.config.dying.is_some();
            let firing = !dying
                && if self.config.fire_on_shot {
                    condition.primary_shot
                        || (self.config.finish_between
                            && condition.between_primary
                            && track.firing
                            && track.frame < self.config.fire_frames.saturating_sub(1) as f32)
                } else {
                    condition.using_primary
                };
            let moving = !dying && !firing && moving && self.config.run.is_some();
            if dying != track.dying || firing != track.firing || moving != track.moving {
                track.frame = 0.0;
                track.multiplier = 1.0;
            } else if dying {
                let (fps, frames) = self.config.dying.unwrap();
                track.frame =
                    (track.frame + fps as f32 / 30.0).min(frames.saturating_sub(1) as f32);
            } else if let (true, Some((fps, frames, distance))) = (moving, self.config.run) {
                // W3DModelDraw::adjustAnimSpeedToMovementSpeed.
                if distance > 0.0 && speed > 0.0 {
                    let desired = distance / speed * MSEC_PER_LOGICFRAME;
                    let natural = frames as f32 * 1000.0 / fps as f32;
                    if natural > 0.0 && desired > 0.0 {
                        track.multiplier = natural / desired;
                    }
                }
                track.frame =
                    advance_loop(track.frame, fps as f32 / 30.0 * track.multiplier, frames);
            } else {
                let (fps, frames) = if firing {
                    (self.config.fire_fps, self.config.fire_frames)
                } else {
                    (self.config.idle_fps, self.config.idle_frames)
                };
                track.frame = if firing && self.config.fire_once {
                    (track.frame + fps as f32 / 30.0).min(frames.saturating_sub(1) as f32)
                } else {
                    advance_loop(track.frame, fps as f32 / 30.0, frames)
                };
            }
            track.dying = dying;
            track.firing = firing;
            track.moving = moving;
        }
    }
}

/// Read the shared typed template; no second INI parser in the viewer.
pub fn resolve(draw: &rsage_sim::objects::DrawData, model: &str) -> Result<String> {
    if !draw.model.eq_ignore_ascii_case(model) || draw.primary_mode.as_deref() != Some("LOOP") {
        return Err(Error(
            "rifle preview requires Ranger model and primary LOOP condition".into(),
        ));
    }
    clip_path(
        draw.primary_animation
            .as_deref()
            .ok_or_else(|| Error("missing primary animation".into()))?,
    )
}
/// `SKL.ANIM` animation names live in `art/w3d/anim.w3d`.
pub fn clip_path(animation: &str) -> Result<String> {
    let name = animation
        .split_once('.')
        .map(|(_, a)| a)
        .filter(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'))
        .ok_or_else(|| Error("missing/unsupported animation name".into()))?;
    Ok(format!("art/w3d/{}.w3d", name.to_ascii_lowercase()))
}
#[derive(Clone, serde::Serialize)]
pub struct PoseReport {
    pub id: u32,
    pub clip: String,
    pub firing: bool,
    pub requested_frame: f32,
    pub sampled_frame: i32,
    pub vertex_offset: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moving_plays_the_run_clip_at_the_distance_covered_rate_and_firing_wins() {
        let actor = rsage_sim::Actor {
            id: 7,
            player: 1,
            health: 10.0,
            ammo: 1,
            ready_at: 0,
            target: None,
            shots: 0,
            death_tick: None,
        };
        let mut binding = Binding::new(
            [7].into_iter(),
            Config {
                dying: None,
                run: Some((30, 56, 30.0)),
                idle_fps: 30,
                idle_frames: 168,
                fire_fps: 30,
                fire_frames: 6,
                fire_on_shot: false,
                fire_once: false,
                finish_between: false,
            },
        );
        let idle = rsage_sim::objects::Conditions::default();
        let step = |b: &mut Binding, c: &rsage_sim::objects::Conditions, m: (bool, f32)| {
            b.step_conditions(std::slice::from_ref(&actor), std::slice::from_ref(c), &[m])
        };
        step(&mut binding, &idle, (true, 1.0));
        assert!(binding.tracks[0].moving && binding.tracks[0].frame == 0.0);
        // 30 units per cycle at 1 unit/frame: the 56-frame clip lasts 30 frames.
        step(&mut binding, &idle, (true, 1.0));
        assert!((binding.tracks[0].frame - 56.0 / 30.0).abs() < 1e-5);
        // Zero speed keeps the previous rate.
        step(&mut binding, &idle, (true, 0.0));
        assert!((binding.tracks[0].frame - 2.0 * 56.0 / 30.0).abs() < 1e-5);
        let firing = rsage_sim::objects::Conditions {
            using_primary: true,
            ..Default::default()
        };
        step(&mut binding, &firing, (true, 1.0));
        assert!(binding.tracks[0].firing && !binding.tracks[0].moving);
        assert_eq!(binding.tracks[0].frame, 0.0);
    }
    #[test]
    fn death_holds_the_final_pose_removal_preserves_survivor_time_and_reset_restores_ids() {
        let actor = |id| rsage_sim::Actor {
            id,
            player: 1,
            health: 0.0,
            ammo: 0,
            ready_at: 0,
            target: None,
            shots: 0,
            death_tick: Some(0),
        };
        let actors = [actor(1), actor(2)];
        let dying = rsage_sim::objects::Conditions {
            dying: true,
            using_primary: true,
            ..Default::default()
        };
        let idle = rsage_sim::objects::Conditions::default();
        let config = Config {
            idle_fps: 30,
            idle_frames: 168,
            fire_fps: 30,
            fire_frames: 6,
            fire_on_shot: false,
            fire_once: false,
            finish_between: false,
            run: Some((30, 56, 30.0)),
            dying: Some((30, 4)),
        };
        let mut binding = Binding::new([1, 2].into_iter(), config);
        for _ in 0..10 {
            binding.step_conditions(
                &actors,
                &[dying.clone(), idle.clone()],
                &[(true, 1.0), (false, 0.0)],
            );
        }
        assert!(binding.tracks[0].dying && !binding.tracks[0].firing && !binding.tracks[0].moving);
        assert_eq!(binding.tracks[0].frame, 3.0);
        assert_eq!(binding.tracks[1].frame, 10.0);
        binding.step_conditions(&actors[1..], std::slice::from_ref(&idle), &[(false, 0.0)]);
        assert_eq!(binding.tracks.len(), 1);
        assert_eq!((binding.tracks[0].id, binding.tracks[0].frame), (2, 11.0));
        binding.templates = vec![3];
        binding.reset();
        assert_eq!(binding.templates, [3]);
        assert_eq!(
            binding.tracks.iter().map(|t| t.id).collect::<Vec<_>>(),
            vec![1, 2]
        );
        binding.step_conditions(&actors, &[idle.clone(), idle], &[(false, 0.0); 2]);
        assert!(binding.tracks.iter().all(|t| !t.dying && t.frame == 1.0));
    }
    /// Synthetic: FIRING_A finishes only across a matching BETWEEN state.
    #[test]
    fn shot_clip_finishes_between_shots_and_stop_interrupts() {
        let mut actors = crate::playback::tests::playback().world.actors().to_vec();
        actors.truncate(1);
        let mut binding = Binding::new(
            actors.iter().map(|a| a.id),
            Config {
                idle_fps: 30,
                idle_frames: 20,
                fire_fps: 30,
                fire_frames: 4,
                fire_on_shot: true,
                fire_once: true,
                finish_between: true,
                run: None,
                dying: None,
            },
        );
        let shot = rsage_sim::objects::Conditions {
            primary_shot: true,
            ..Default::default()
        };
        let between = rsage_sim::objects::Conditions {
            between_primary: true,
            ..Default::default()
        };
        let idle = rsage_sim::objects::Conditions::default();
        let step = |binding: &mut Binding, c: &rsage_sim::objects::Conditions| {
            binding.step_conditions(&actors, std::slice::from_ref(c), &[(false, 0.0)]);
        };
        step(&mut binding, &shot);
        assert!(binding.tracks[0].firing);
        assert_eq!(binding.tracks[0].frame, 0.0);
        for frame in 1..=3 {
            step(&mut binding, &between);
            assert!(binding.tracks[0].firing);
            assert_eq!(binding.tracks[0].frame, frame as f32);
        }
        step(&mut binding, &between);
        assert!(!binding.tracks[0].firing);
        step(&mut binding, &shot);
        step(&mut binding, &idle);
        assert!(!binding.tracks[0].firing);
        assert_eq!(binding.tracks[0].frame, 0.0);
        // Without the matching transition key, BETWEEN does not retain FIRING.
        binding.config.finish_between = false;
        step(&mut binding, &shot);
        step(&mut binding, &between);
        assert!(!binding.tracks[0].firing);
    }
    #[test]
    fn shared_draw_data_resolves_and_rejects_other_modes_and_models() {
        let mut draw = rsage_sim::objects::DrawData {
            idle_animation: None,
            damaged_model: None,
            rubble_model: None,
            model: "AIRngr_SKN".into(),
            primary_animation: Some("AIRngr_SKL.AIRngr_ATA".into()),
            primary_mode: Some("LOOP".into()),
            primary_firing_only: false,
            primary_finish_between: false,
            moving_animation: None,
            dying_animation: None,
            attachments: vec![],
            turret: None,
            ..Default::default()
        };
        assert_eq!(
            resolve(&draw, "AIRNGR_SKN").unwrap(),
            "art/w3d/airngr_ata.w3d"
        );
        assert!(resolve(&draw, "Other").is_err());
        draw.primary_mode = Some("ONCE".into());
        assert!(resolve(&draw, "AIRngr_SKN").is_err());
    }
}
