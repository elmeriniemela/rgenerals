//! `BoneFXUpdate` with `BoneFXDamage`: per body damage state, up to eight FX lists and
//! particle systems played at pristine model bones, each after a random delay and
//! then again after another one unless OnlyOnce. A damage state change destroys the
//! running systems and restarts the new state's timers (`changeBodyDamageState`); a
//! finished topple or collapse stops everything (`stopAllBoneFX`). No stock
//! BoneFXUpdate has an OCL entry (the scenario loader refuses those), so the whole
//! module is client presentation; its delays use client randomness.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use super::{Particles, Scene, tokens};
use rgenerals_assets::data::{Entry, Value};
use rgenerals_sim::matrix::IDENTITY;
use std::collections::HashMap;

/// A model's pristine bone positions by lowercase name.
type Bones = Vec<(String, [f32; 3])>;

/// One `BoneFXListInfo` or `BoneParticleSystemInfo` slot.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot {
    /// BodyDamageType (0 PRISTINE .. 3 RUBBLE).
    pub state: usize,
    /// The 1-8 slot number; FX lists play before particle systems of the same slot.
    pub number: usize,
    /// A `PSys:` particle system attached to the object, else an `FXList:`.
    pub system: bool,
    pub name: String,
    /// `getPristineBonePositions` of the bone in the model of the state's condition,
    /// zero when that model lacks it.
    pub at: [f32; 3],
    pub once: bool,
    /// The random delay range in frames (`parseDurationReal`).
    pub delay: [f32; 2],
}
impl Slot {
    /// `<State><FXList|ParticleSystem><n> = Bone:<name> OnlyOnce:<bool> <min> <max>
    /// <FXList|PSys>:<name>`.
    fn parse(token: &str, value: &Value, bones: &mut dyn FnMut(usize) -> Bones) -> Option<Self> {
        let (state, rest) = [
            ("Pristine", 0),
            ("ReallyDamaged", 2),
            ("Damaged", 1),
            ("Rubble", 3),
        ]
        .iter()
        .find_map(|(p, n)| Some((*n, token.strip_prefix(p)?)))?;
        let (system, digits) = if let Some(d) = rest.strip_prefix("ParticleSystem") {
            (true, d)
        } else {
            (false, rest.strip_prefix("FXList")?)
        };
        let number = digits.parse().ok()?;
        let joined = tokens(value).join(" ");
        let t: Vec<&str> = joined
            .split([' ', ':', '=', '\t'])
            .filter(|t| !t.is_empty())
            .collect();
        if !t.first()?.eq_ignore_ascii_case("bone") || !t.get(2)?.eq_ignore_ascii_case("onlyonce") {
            return None;
        }
        let bone = t.get(1)?.to_ascii_lowercase();
        let at = bones(state)
            .into_iter()
            .find(|(b, _)| *b == bone)
            .map_or([0.0; 3], |(_, p)| p);
        let frames = |n: usize| Some(t.get(n)?.parse::<f32>().ok()? * 30.0 / 1000.0);
        Some(Slot {
            state,
            number,
            system,
            name: t.get(7)?.to_string(),
            at,
            once: t.get(3)?.eq_ignore_ascii_case("yes"),
            delay: [frames(4)?, frames(5)?],
        })
    }
}

/// One template's BoneFXUpdate.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Spec {
    /// Slots in update order: state, slot number, FX list before particle system.
    pub slots: Vec<Slot>,
    /// DamageFXTypes and DamageParticleTypes bit masks.
    pub fx_types: u64,
    pub particle_types: u64,
}
impl Spec {
    pub fn parse(fields: &[Entry], bones: &mut dyn FnMut(usize) -> Bones) -> Self {
        let mut cache: [Option<Bones>; 4] = Default::default();
        let mut cached = |state: usize| cache[state].get_or_insert_with(|| bones(state)).clone();
        let mut slots: Vec<Slot> = fields
            .iter()
            .filter_map(|e| Slot::parse(&e.token, &e.value, &mut cached))
            .collect();
        slots.sort_by_key(|s| (s.state, s.number, s.system));
        slots.dedup_by_key(|s| (s.state, s.number, s.system));
        Spec {
            slots,
            fx_types: super::type_mask(fields, "DamageFXTypes"),
            particle_types: super::type_mask(fields, "DamageParticleTypes"),
        }
    }
}

/// One object's BoneFXUpdate state.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct State {
    state: usize,
    active: bool,
    stopped: bool,
    /// Per slot: the next frame it plays (-1 is `None`).
    next: Vec<Option<u32>>,
    /// `m_particleSystemIDs`.
    systems: Vec<u32>,
}

impl Particles {
    /// `initTimes` for the current damage state's slots.
    fn bone_fx_init(&mut self, id: u32, spec: &Spec, now: u32) {
        let state = self.bone_fx.get(&id).map_or(0, |s| s.state);
        let delays: Vec<_> = spec
            .slots
            .iter()
            .map(|s| (s.state == state).then(|| now + self.rng.real(s.delay[0], s.delay[1]) as u32))
            .collect();
        let s = self.bone_fx.get_mut(&id).unwrap();
        for (k, d) in delays.into_iter().enumerate() {
            if spec.slots[k].state == state {
                s.next[k] = d;
            }
        }
    }
    /// `killRunningParticleSystems`.
    fn bone_fx_kill(&mut self, id: u32) {
        let systems = self
            .bone_fx
            .get_mut(&id)
            .map(|s| std::mem::take(&mut s.systems));
        for system in systems.into_iter().flatten() {
            self.destroy(system);
        }
    }
    /// `BoneFXDamage::onBodyDamageStateChange`, `StructureToppleUpdate`'s and
    /// `StructureCollapseUpdate`'s `stopAllBoneFX` and `BoneFXUpdate::update`.
    pub(super) fn bone_fx_frame(&mut self, scene: &Scene) {
        let core = scene.core;
        let lib = self.lib.clone();
        let now = self.frame;
        let mut changes: HashMap<u32, Vec<usize>> = HashMap::new();
        for tr in core.transitions() {
            changes.entry(tr.object).or_default().push(tr.new as usize);
        }
        for o in core.objects() {
            let id = o.actor.id;
            let Some(spec) = lib
                .bone_fx_updates
                .get(o.template)
                .filter(|s| !s.slots.is_empty())
            else {
                continue;
            };
            self.bone_fx.entry(id).or_insert_with(|| State {
                next: vec![None; spec.slots.len()],
                ..Default::default()
            });
            for new in changes.remove(&id).into_iter().flatten() {
                self.bone_fx_kill(id);
                self.bone_fx.get_mut(&id).unwrap().state = new;
                self.bone_fx_init(id, spec, now);
            }
            let s = self.bone_fx.get_mut(&id).unwrap();
            if !s.stopped && core.post_collapse(id) {
                s.stopped = true;
                s.next.iter_mut().for_each(|n| *n = None);
                self.bone_fx_kill(id);
            }
            let s = self.bone_fx.get_mut(&id).unwrap();
            if !s.active {
                s.active = true;
                self.bone_fx_init(id, spec, now);
            }
            // getLastDamageInfo: the default DamageInfo is an explosion.
            let kind = core
                .last_damage_type(id)
                .unwrap_or(rgenerals_sim::damage_types::DamageType::Explosion);
            let state = self.bone_fx[&id].state;
            for (k, slot) in spec.slots.iter().enumerate() {
                let due = self.bone_fx[&id].next[k].is_some_and(|f| f <= now);
                if slot.state != state || !due {
                    continue;
                }
                let types = if slot.system {
                    spec.particle_types
                } else {
                    spec.fx_types
                };
                if types & (1 << kind as usize) != 0 {
                    if slot.system {
                        if let Some(system) = self.attach(&slot.name, id) {
                            let i = self.index(system).unwrap();
                            self.systems[i].set_position(slot.at);
                            self.bone_fx.get_mut(&id).unwrap().systems.push(system);
                        }
                    } else if let Some((m, _)) = scene.object(id) {
                        let r = m.rotate_vector(slot.at);
                        let t = m.translation();
                        let pos = [t[0] + r[0], t[1] + r[1], t[2] + r[2]];
                        self.fx_at(&slot.name, pos, &IDENTITY, scene, None);
                    }
                }
                // computeNextClientFXTime / computeNextLogicFXTime.
                let next =
                    (!slot.once).then(|| now + self.rng.real(slot.delay[0], slot.delay[1]) as u32);
                self.bone_fx.get_mut(&id).unwrap().next[k] = next;
            }
        }
        // ~BoneFXUpdate.
        let gone: Vec<u32> = self
            .bone_fx
            .keys()
            .filter(|id| core.object(**id).is_none())
            .copied()
            .collect();
        for id in gone {
            self.bone_fx_kill(id);
            self.bone_fx.remove(&id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bone_fx_slots_parse_bones_delays_and_order() {
        let entry = |token: &str, value: &str| Entry {
            token: token.into(),
            line: 0,
            value: Value::Str(value.into()),
        };
        let fields = vec![
            entry("DamageParticleTypes", "ALL -WATER"),
            entry(
                "RubbleParticleSystem1",
                "bone:Fire02 OnlyOnce:Yes 3000 3000 PSys:Smoke",
            ),
            entry(
                "RubbleFXList1",
                "bone:Smoke02 OnlyOnce:No 100 200 FXList:FX_Secondary",
            ),
            entry(
                "PristineParticleSystem2",
                "bone:NULL OnlyOnce:Yes 0 0 PSys:Trail",
            ),
        ];
        let mut bones = |state| vec![("fire02".to_string(), [state as f32, 2.0, 3.0])];
        let spec = Spec::parse(&fields, &mut bones);
        let water = rgenerals_sim::damage_types::DamageType::from_name("WATER").unwrap();
        assert_eq!(spec.particle_types & (1 << water as usize), 0);
        assert_eq!(spec.fx_types, u64::MAX);
        let order: Vec<_> = spec
            .slots
            .iter()
            .map(|s| (s.state, s.system, s.name.as_str()))
            .collect();
        assert_eq!(
            order,
            [
                (0, true, "Trail"),
                (3, false, "FX_Secondary"),
                (3, true, "Smoke")
            ]
        );
        assert_eq!(spec.slots[0].at, [0.0; 3]);
        assert_eq!(spec.slots[2].at, [3.0, 2.0, 3.0]);
        assert_eq!(spec.slots[2].delay, [90.0, 90.0]);
        assert!(spec.slots[2].once && !spec.slots[1].once);
        assert_eq!(spec.slots[1].delay, [3.0, 6.0]);
    }
}
