//! `StealthUpdate` (innate stealth; disguises, grants and rider stealth are not ported)
//! and `StealthDetectorUpdate`. See docs/ATTACK.md#stealth.
use super::*;

/// `TheStealthLevelNames` the module tests.
pub const STEALTH_NOT_ATTACKING: u32 = 1 << 0;
pub const STEALTH_NOT_MOVING: u32 = 1 << 1;
pub const STEALTH_NOT_USING_ABILITY: u32 = 1 << 2;
pub const STEALTH_NOT_FIRING: u32 = 7 << 3;
pub const STEALTH_NOT_TAKING_DAMAGE: u32 = 1 << 7;

/// `StealthDetectorUpdateModuleData`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DetectorData {
    pub rate: u32,
    /// DetectionRange; zero uses the vision range.
    pub range: f32,
    /// The template's VisionRange (`Object::getVisionRange` before sight scalars).
    #[serde(default)]
    pub vision: f32,
    pub while_garrisoned: bool,
    pub while_contained: bool,
    pub initially_disabled: bool,
    /// ExtraRequiredKindOf / ExtraForbiddenKindOf (PartitionFilterAcceptByKindOf: all
    /// of the first, none of the second; a Dozer detects only mines).
    #[serde(default)]
    pub required: Vec<String>,
    #[serde(default)]
    pub forbidden: Vec<String>,
}

impl World {
    /// Stealthed and not detected: what `isAbleToAttack` and enemy drawing test.
    pub fn stealthed_undetected(&self, id: u32) -> bool {
        self.object(id)
            .is_some_and(|o| o.stealthed && self.tick >= o.detected_until)
    }
    /// The template a disguised object shows other players.
    pub fn disguised_as(&self, id: u32) -> Option<usize> {
        self.object(id)?.disguise
    }
    /// `disguiseAsObject`: the target's template (or its own disguise), stealth on.
    pub(super) fn disguise_as(&mut self, index: usize, target: u32) {
        let Some(t) = self.object(target) else {
            return;
        };
        let template = t.disguise.unwrap_or(t.template);
        let o = self.objects[index].as_mut().unwrap();
        o.disguise = Some(template);
        o.disguise_enabled = true;
        self.enable_stealth(index);
    }
    /// `disguiseAsObject(NULL)` from markAsDetected: the disguise and its stealth end
    /// (the reveal transition is presentation).
    pub(super) fn reveal_disguise(&mut self, index: usize) {
        let o = self.objects[index].as_mut().unwrap();
        if o.disguise.take().is_some() {
            o.disguise_enabled = false;
            o.stealthed = false;
        }
    }
    /// STEALTHED, whether or not detected (the owner's translucent draw).
    pub fn stealthed(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| o.stealthed)
    }
    /// `StealthUpdate::allowedToStealth`.
    fn allowed_to_stealth(&self, o: &Object, forbidden: u32) -> bool {
        if forbidden & STEALTH_NOT_ATTACKING != 0 && o.conditions.attacking {
            return false;
        }
        if forbidden & STEALTH_NOT_FIRING != 0 && o.conditions.firing {
            return false;
        }
        if forbidden & STEALTH_NOT_TAKING_DAMAGE != 0
            && o.last_damage_source.is_some()
            && o.last_damage_frame >= self.tick.saturating_sub(1)
        {
            return false;
        }
        let moving =
            o.ai.as_ref()
                .and_then(|ai| ai.motion())
                .is_some_and(|m| m.is_moving());
        !(forbidden & STEALTH_NOT_MOVING != 0 && moving)
    }
    /// `StealthUpgrade`: OBJECT_STATUS_CAN_STEALTH wakes the StealthUpdate.
    pub(super) fn enable_stealth(&mut self, index: usize) {
        let o = self.objects[index].as_mut().unwrap();
        o.can_stealth = true;
        let slot = o
            .modules
            .iter()
            .position(|m| matches!(m, ModuleData::Stealth { .. }));
        if let Some(h) = slot.and_then(|slot| self.module_handle(index, slot)) {
            self.scheduler.set_wake_delay(h, self.tick, 1);
        }
    }
    /// `StealthUpdate::update`.
    pub(super) fn update_stealth(&mut self, index: usize, slot: usize) -> u32 {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let ModuleData::Stealth {
            delay,
            forbidden,
            innate,
            reveal_distance,
            hint_firing,
            ..
        } = o.modules[slot]
        else {
            return SLEEP_FOREVER;
        };
        if !(innate || o.can_stealth || o.disguise_enabled) || Self::effectively_dead(o) {
            return SLEEP_FOREVER;
        }
        // RevealDistanceFromTarget: closing on the victim gives the disguise away.
        if reveal_distance > 0.0
            && let Some(victim) = o.ai.as_ref().and_then(Ai::current_victim)
            && let Some(v) = self.object(victim)
            && rsage_compat::numeric::hypot(
                v.position[0] - o.position[0],
                v.position[1] - o.position[1],
            ) <= reveal_distance
        {
            self.mark_detected(index);
            return SLEEP_NONE;
        }
        let allowed = self.allowed_to_stealth(o, forbidden);
        let o = self.objects[index].as_mut().unwrap();
        if allowed {
            if o.stealth_allowed <= now {
                o.stealthed = true;
            }
        } else {
            o.stealth_allowed = now + delay;
            o.stealthed = false;
            // hintDetectableWhileUnstealthed.
            if hint_firing && o.ai.as_ref().is_some_and(Ai::firing) {
                let object = o.actor.id;
                self.notices.push(Notice::HeatVision {
                    object,
                    owner_only: true,
                });
            }
        }
        SLEEP_NONE
    }
    /// `StealthDetectorUpdate::setSDEnabled`: wake now, or sleep forever.
    pub(super) fn set_detector_enabled(&mut self, index: usize, enabled: bool) {
        let o = self.objects[index].as_mut().unwrap();
        o.detector_enabled = Some(enabled);
        let o = self.objects[index].as_ref().unwrap();
        let handle = o.handles.iter().copied().find(|&h| {
            matches!(
                o.modules[self.module_refs[h].slot],
                ModuleData::StealthDetector { .. }
            )
        });
        if let Some(h) = handle {
            let delay = if enabled { SLEEP_NONE } else { SLEEP_FOREVER };
            self.scheduler.set_wake_delay(h, self.tick, delay);
        }
    }
    /// `StealthDetectorUpdate::update`: enemies stealthed in range stay detected until
    /// the next scan.
    pub(super) fn update_stealth_detector(&mut self, index: usize, slot: usize) -> u32 {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let ModuleData::StealthDetector { data, .. } = &o.modules[slot] else {
            return SLEEP_FOREVER;
        };
        let data = data.clone();
        if !o.detector_enabled.unwrap_or(!data.initially_disabled) || Self::effectively_dead(o) {
            return SLEEP_FOREVER;
        }
        let id = o.actor.id;
        if self.under_construction_site(id) {
            return SLEEP_NONE;
        }
        if let Some(container) = o.contained_by {
            let allowed = if self.garrisonable(container) {
                data.while_garrisoned
            } else {
                data.while_contained
            };
            if !allowed {
                return data.rate.max(1);
            }
        }
        let position = o.position;
        let range = if data.range > 0.0 {
            data.range
        } else {
            data.vision * o.sight_scalar
        };
        let squared = range * range;
        let found: Vec<usize> = self
            .objects
            .iter()
            .enumerate()
            .filter_map(|(i, other)| {
                let other = other.as_ref()?;
                let (dx, dy) = (
                    other.position[0] - position[0],
                    other.position[1] - position[1],
                );
                let t = &self.templates[other.template];
                (other.stealthed
                    && data.required.iter().all(|k| t.is_kind_of(k))
                    && !data.forbidden.iter().any(|k| t.is_kind_of(k))
                    && !self.allied(o, other)
                    && !Self::effectively_dead(other)
                    && dx * dx + dy * dy <= squared)
                    .then_some(i)
            })
            .collect();
        for i in found {
            let other = self.objects[i].as_ref().unwrap();
            if other.detected_until <= now {
                // Not detected before: the UI feedback for both players.
                let target = other.actor.id;
                self.notices.push(Notice::StealthDetected {
                    detector: id,
                    target,
                });
            }
            // markAsDetected(updateRate + 1); a disguise falls.
            let other = self.objects[i].as_mut().unwrap();
            other.detected_until = other.detected_until.max(now + data.rate + 1);
            let (object, mine) = (
                other.actor.id,
                self.templates[other.template].is_kind_of("MINE"),
            );
            if !mine {
                self.notices.push(Notice::HeatVision {
                    object,
                    owner_only: false,
                });
            }
            self.reveal_disguise(i);
        }
        data.rate.max(1)
    }
    pub(super) fn hash_stealth(&self, words: &mut Vec<u32>) {
        for o in self.objects() {
            if o.stealthed || o.detected_until > self.tick {
                words.extend([o.actor.id, u32::from(o.stealthed), o.detected_until]);
            }
        }
    }
}
