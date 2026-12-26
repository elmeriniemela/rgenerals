//! `FirestormDynamicGeometryInfoUpdate` over `DynamicGeometryInfoUpdate`: the
//! firestorm's geometry grows and shrinks, and it burns what it covers. See
//! docs/ATTACK.md#firestorms.
use super::*;

/// `FirestormDynamicGeometryInfoUpdateModuleData` (frames). The particle systems,
/// FX list and ParticleOffsetZ are client side.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FirestormData {
    pub initial_delay: u32,
    /// Height, major and minor radius.
    pub initial: [f32; 3],
    pub last: [f32; 3],
    pub transition: u32,
    pub reverse: bool,
    pub damage_delay: f32,
    pub damage: f32,
    pub max_height: f32,
    /// ScorchSize.
    #[serde(default)]
    pub scorch: f32,
}

/// The update's instance state.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Firestorm {
    pub countdown: u32,
    pub active: u32,
    pub started: bool,
    pub finished: bool,
    pub reverse: bool,
    pub from: [f32; 3],
    pub to: [f32; 3],
    /// The current geometry (height, major, minor).
    pub geometry: [f32; 3],
    pub last_damage: u32,
    /// `m_switchedDirections` and `m_scorchPlaced`.
    #[serde(default)]
    pub switched: bool,
    #[serde(default)]
    pub scorched: bool,
}

impl Firestorm {
    pub fn new(data: &FirestormData) -> Self {
        Self {
            countdown: data.initial_delay.max(1),
            active: 0,
            started: false,
            finished: false,
            reverse: data.reverse,
            from: data.initial,
            to: data.last,
            geometry: [0.0; 3],
            last_damage: 0,
            switched: false,
            scorched: false,
        }
    }
    /// `DynamicGeometryInfoUpdate::update`: after InitialDelay the geometry moves
    /// linearly from the initial to the final values over TransitionTime, then back
    /// once with ReverseAtTransitionTime.
    fn step(&mut self, data: &FirestormData, geometry: &mut [f32; 3]) {
        if self.finished {
            return;
        }
        if !self.started {
            self.countdown -= 1;
            if self.countdown > 0 {
                return;
            }
            self.started = true;
        }
        let ratio = self.active as f32 / data.transition as f32;
        *geometry = std::array::from_fn(|i| self.from[i] + ratio * (self.to[i] - self.from[i]));
        self.active += 1;
        if self.active > data.transition {
            if self.reverse {
                self.active = 0;
                self.reverse = false;
                self.switched = true;
                (self.from, self.to) = (data.last, data.initial);
            } else {
                self.finished = true;
            }
        }
    }
}

impl World {
    /// The firestorm state of an object with FirestormDynamicGeometryInfoUpdate.
    pub fn firestorm(&self, id: u32) -> Option<&Firestorm> {
        self.object(id)?.firestorm.as_ref()
    }
    /// `FirestormDynamicGeometryInfoUpdate::update`: once started, every
    /// DelayBetweenDamageFrames it deals DamageAmount FLAME damage (BURNED deaths) to
    /// everything within its current bounding circle (FROM_BOUNDINGSPHERE_2D) that is
    /// not more than MaxHeightForDamage above it.
    pub(super) fn update_firestorm(&mut self, index: usize, data: &FirestormData) -> u32 {
        let now = self.tick;
        let o = self.objects[index].as_mut().unwrap();
        let (id, position, player) = (o.actor.id, o.position, o.actor.player);
        let mut state = o.firestorm.unwrap_or_else(|| Firestorm::new(data));
        let waiting = !state.started;
        let mut geometry = state.geometry;
        state.step(data, &mut geometry);
        // The first frame past InitialDelay fires the effects and records it.
        if waiting && state.started {
            self.academy_firestorm(player);
        }
        state.geometry = geometry;
        let started = state.countdown == 0;
        // When it first runs backward, TheGameClient->addScorch(SCORCH_1).
        let scorch = started && state.switched && !state.scorched;
        if scorch {
            state.scorched = true;
            self.notices.push(Notice::Scorch {
                position,
                radius: data.scorch,
                kind: 0,
            });
        }
        let scan = started && (now - state.last_damage) as f32 >= data.damage_delay;
        if scan {
            state.last_damage = now;
        }
        self.objects[index].as_mut().unwrap().firestorm = Some(state);
        if scan {
            // GeometryInfo::getBoundingCircleRadius of the cylinder: its major radius.
            self.firestorm_damage(id, position, geometry[1], data);
        }
        SLEEP_NONE
    }
    fn firestorm_damage(&mut self, id: u32, position: [f32; 3], radius: f32, data: &FirestormData) {
        if radius == 0.0 {
            return;
        }
        let Some(partition) = self.partition.as_ref() else {
            return;
        };
        let victims = partition.in_range(position, radius, |other| {
            let o = self.object(other)?;
            let r = self.bounding_circle_radius(o.template).unwrap_or(0.0);
            let d = rgenerals_compat::numeric::hypot(
                o.position[0] - position[0],
                o.position[1] - position[1],
            ) - r;
            Some(d.max(0.0).powi(2))
        });
        for (victim, _) in victims {
            if self
                .object(victim)
                .is_some_and(|o| o.position[2] <= position[2] + data.max_height)
            {
                self.damage_from(
                    victim,
                    id,
                    data.damage,
                    crate::damage_types::DamageType::Flame,
                    "BURNED",
                );
            }
        }
    }
}
