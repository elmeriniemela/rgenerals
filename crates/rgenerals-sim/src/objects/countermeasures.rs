//! `CountermeasuresBehavior`: an upgraded aircraft reports the missiles fired at it,
//! launches flare volleys and diverts some missiles to its newest flare. See
//! docs/AIRCRAFT.md#countermeasures.
use super::*;

/// `CountermeasuresBehaviorModuleData`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CountermeasuresData {
    pub flare: String,
    pub volley_size: u32,
    /// VolleyArcAngle in radians.
    pub arc_angle: f32,
    pub velocity_factor: f32,
    /// DelayBetweenVolleys, ReloadTime, MissileDecoyDelay and ReactionLaunchLatency in frames.
    pub frames_between_volleys: u32,
    pub volleys: u32,
    pub reload_frames: u32,
    pub evasion_rate: f32,
    pub decoy_frames: u32,
    pub reaction_frames: u32,
    pub trigger: crate::upgrade::Trigger,
}

/// The behavior's counters.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Countermeasures {
    /// `m_counterMeasures`: the launched flares, oldest first.
    pub flares: Vec<u32>,
    pub available: u32,
    pub active: u32,
    pub diverted: u32,
    pub incoming: u32,
    pub reaction_frame: u32,
    pub next_volley_frame: u32,
    /// `m_reloadFrame` (never initialized in the original; zero here).
    pub reload_frame: u32,
}

impl Countermeasures {
    pub fn new(data: &CountermeasuresData) -> Self {
        Self {
            available: data.volleys * data.volley_size,
            ..Self::default()
        }
    }
}

impl World {
    fn countermeasures_data(&self, index: usize, slot: usize) -> CountermeasuresData {
        let ModuleData::Countermeasures { data, .. } =
            &self.objects[index].as_ref().unwrap().modules[slot]
        else {
            unreachable!()
        };
        data.clone()
    }
    /// The object's first countermeasures module (`getCountermeasuresBehaviorInterface`).
    fn countermeasures_slot(&self, index: usize) -> Option<usize> {
        self.objects[index]
            .as_ref()?
            .modules
            .iter()
            .position(|m| matches!(m, ModuleData::Countermeasures { .. }))
    }
    /// `Object::hasCountermeasures`: the first module is upgraded.
    pub(super) fn has_countermeasures(&self, victim: u32) -> bool {
        let Some(index) = self.index(victim) else {
            return false;
        };
        self.countermeasures_slot(index).is_some_and(|slot| {
            self.objects[index]
                .as_ref()
                .unwrap()
                .upgraded
                .contains(&slot)
        })
    }
    /// `upgradeImplementation`: wake at once.
    pub(super) fn activate_countermeasures(&mut self, index: usize, slot: usize) {
        if let Some(h) = self.module_handle(index, slot) {
            self.scheduler.set_wake_delay(h, self.tick, SLEEP_NONE);
        }
    }
    /// The SMALL_MISSILE check of `fireWeaponTemplate` after launching `projectile` at
    /// `victim`, then `Object::reportMissileForCountermeasures` to every module. Returns
    /// the frame count after which the missile diverts (`setFramesTillCountermeasureDiversionOccurs`).
    pub(super) fn report_missile(&mut self, projectile: u32, victim: u32) -> Option<u32> {
        let small_missile = self
            .object(projectile)
            .is_some_and(|o| self.templates[o.template].is_kind_of("SMALL_MISSILE"));
        // A victim with an AI, not on its SUPERSONIC set.
        if !small_missile
            || !self.has_countermeasures(victim)
            || self
                .object(victim)
                .is_none_or(|o| o.ai.is_none() || o.loco_set == LOCOMOTORSET_SUPERSONIC)
        {
            return None;
        }
        let index = self.index(victim).unwrap();
        let slots: Vec<usize> = (0..self.objects[index].as_ref().unwrap().modules.len())
            .filter(|&s| {
                matches!(
                    self.objects[index].as_ref().unwrap().modules[s],
                    ModuleData::Countermeasures { .. }
                )
            })
            .collect();
        let now = self.tick;
        let mut divert = None;
        for slot in slots {
            let data = self.countermeasures_data(index, slot);
            let o = self.objects[index].as_mut().unwrap();
            let c = o.countermeasures.get_mut(&slot).unwrap();
            c.incoming += 1;
            if c.available + c.active == 0 {
                continue;
            }
            if self.random.logic.real(0.0, 1.0) < data.evasion_rate {
                // Every projectile has a ProjectileUpdateInterface.
                divert = Some(data.decoy_frames);
                c.diverted += 1;
                if c.active == 0 && c.reaction_frame == 0 {
                    c.reaction_frame = now + data.reaction_frames;
                }
            }
        }
        divert
    }
    /// `calculateCountermeasureToDivertTo` of the victim's first module: from the newest
    /// flare back, skipping removed ones. A live flare is not stepped past, so it is the
    /// one chosen.
    pub(super) fn countermeasure_to_divert_to(&self, victim: u32) -> Option<u32> {
        let index = self.index(victim)?;
        let slot = self.countermeasures_slot(index)?;
        let data = self.countermeasures_data(index, slot);
        let o = self.objects[index].as_ref().unwrap();
        let flares = &o.countermeasures.get(&slot)?.flares;
        let mut closest = (1e15_f32, None);
        let mut at = flares.len().checked_sub(1)?;
        for _ in 0..data.volley_size.max(1) {
            match self.object(flares[at]) {
                Some(flare) => {
                    let (dx, dy) = (
                        flare.position[0] - o.position[0],
                        flare.position[1] - o.position[1],
                    );
                    let distance = dx * dx + dy * dy;
                    if distance < closest.0 {
                        closest = (distance, Some(flares[at]));
                    }
                }
                // The original steps before the first element here; stop instead.
                None => match at.checked_sub(1) {
                    Some(previous) => at = previous,
                    None => break,
                },
            }
        }
        closest.1
    }
    /// `reloadCountermeasures` on every module (a jet taxiing to its parking space).
    pub(super) fn reload_countermeasures(&mut self, index: usize) {
        let Some(slot) = self.countermeasures_slot(index) else {
            return;
        };
        let data = self.countermeasures_data(index, slot);
        let c = self.objects[index]
            .as_mut()
            .unwrap()
            .countermeasures
            .get_mut(&slot)
            .unwrap();
        c.available = data.volleys * data.volley_size;
        c.reload_frame = 0;
    }
    /// `CountermeasuresBehavior::update`.
    pub(super) fn update_countermeasures(&mut self, index: usize, slot: usize) -> u32 {
        let now = self.tick;
        let data = self.countermeasures_data(index, slot);
        let o = self.objects[index].as_ref().unwrap();
        if Self::effectively_dead(o) || !o.upgraded.contains(&slot) {
            return SLEEP_FOREVER;
        }
        let airborne = o.airborne_target;
        let flares = o.countermeasures[&slot].flares.clone();
        let live: Vec<u32> = flares
            .into_iter()
            .filter(|&f| self.object(f).is_some())
            .collect();
        let c = self.objects[index]
            .as_mut()
            .unwrap()
            .countermeasures
            .get_mut(&slot)
            .unwrap();
        c.active -= c.flares.len() as u32 - live.len() as u32;
        c.flares = live;
        if airborne && c.available != 0 {
            if c.reaction_frame != 0 && c.reaction_frame == now {
                self.launch_volley(index, slot, &data);
                let c = self.countermeasures_mut(index, slot);
                c.next_volley_frame = now + data.frames_between_volleys;
                c.reaction_frame = 0;
            }
            if self.countermeasures_mut(index, slot).next_volley_frame == now {
                self.launch_volley(index, slot, &data);
                self.countermeasures_mut(index, slot).next_volley_frame =
                    now + data.frames_between_volleys;
            }
        }
        let c = self.countermeasures_mut(index, slot);
        if c.available == 0 && data.reload_frames != 0 {
            if c.reload_frame != 0 {
                if c.reload_frame <= now {
                    self.reload_countermeasures(index);
                }
            } else {
                c.reload_frame = now + data.reload_frames;
            }
        }
        SLEEP_NONE
    }
    fn countermeasures_mut(&mut self, index: usize, slot: usize) -> &mut Countermeasures {
        self.objects[index]
            .as_mut()
            .unwrap()
            .countermeasures
            .get_mut(&slot)
            .unwrap()
    }
    /// `launchVolley`: VolleySize flares spread over the arc around the heading, each
    /// given the aircraft's velocity plus a push of its speed times VolleyVelocityFactor
    /// (backwards at 20 when nearly still).
    fn launch_volley(&mut self, index: usize, slot: usize, data: &CountermeasuresData) {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let (id, player, position) = (o.actor.id, o.actor.player, o.position);
        let angle = self
            .partition
            .as_ref()
            .and_then(|p| p.entry(id))
            .map_or(o.angle, |e| e.angle);
        let size = data.volley_size as f32;
        for i in 0..data.volley_size {
            let ratio = if size != 1.0 {
                i as f32 / (size - 1.0) * 2.0 - 1.0
            } else {
                0.0
            };
            let turn = ratio * data.arc_angle;
            // getUnitDirectionVector3D's XY, normalized and rotated (Vector2::Rotate).
            let (x, y) = (
                rgenerals_compat::numeric::cos(angle),
                rgenerals_compat::numeric::sin(angle),
            );
            let (s, c) = rgenerals_compat::numeric::sin_cos(turn);
            let direction = [x * c - y * s, x * s + y * c];
            let Some((_, physics)) = self.physics.get(&id) else {
                return;
            };
            let (velocity, transferred) =
                (physics.velocity_magnitude(), physics.snapshot().velocity);
            let speed = if velocity < 1.0 { -10.0 } else { velocity } * data.velocity_factor;
            let force = [direction[0] * speed, direction[1] * speed, 0.0];
            let Some(flare) = self.new_payload_object(&data.flare, player, position, angle) else {
                continue;
            };
            if let Some((_, physics)) = self.physics.get_mut(&flare) {
                physics.add_velocity(transferred);
                physics
                    .apply_motive_force(
                        force,
                        [
                            rgenerals_compat::numeric::cos(angle),
                            rgenerals_compat::numeric::sin(angle),
                        ],
                        now,
                    )
                    .expect("bounded flare force");
            }
            let c = self.countermeasures_mut(index, slot);
            c.active += 1;
            c.available -= 1;
            c.flares.push(flare);
        }
    }
}
