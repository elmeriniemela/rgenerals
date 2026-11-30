//! `FireWeaponWhenDamagedBehavior`: weapons an object fires at its own position, by
//! its current body damage state: a reaction weapon when a hit of a listed damage
//! type deals at least DamageAmount, a continuous weapon whenever it is ready. Each
//! weapon keeps its own clip and shot delay (`Weapon::getStatus() == READY_TO_FIRE`).
use super::*;
use crate::damage_types::DamageType;

/// FireWeaponWhenDamagedBehaviorModuleData. Weapons are indexed by BodyDamageType
/// (pristine, damaged, really damaged, rubble).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Data {
    pub starts_active: bool,
    pub trigger: crate::upgrade::Trigger,
    pub reaction: [Option<String>; 4],
    pub continuous: [Option<String>; 4],
    /// DamageTypes (every type by default).
    pub damage_types: Vec<DamageType>,
    pub damage_amount: f32,
}

/// The module's weapons' clips and next ready frames; reaction weapons first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Clocks {
    /// The frame the weapons were allocated and reloaded (`reloadAmmo`).
    created: u32,
    loaded: bool,
    ready: [u32; 8],
    left: [u32; 8],
}
impl Clocks {
    pub fn new(created: u32) -> Self {
        Self {
            created,
            loaded: false,
            ready: [0; 8],
            left: [0; 8],
        }
    }
}

fn state_index(state: body::BodyDamage) -> usize {
    match state {
        body::BodyDamage::Pristine => 0,
        body::BodyDamage::Damaged => 1,
        body::BodyDamage::ReallyDamaged => 2,
        body::BodyDamage::Rubble => 3,
    }
}

impl World {
    fn damage_weapon_data(&self, index: usize, slot: usize) -> Option<Data> {
        match &self.objects[index].as_ref()?.modules[slot] {
            ModuleData::FireWeaponWhenDamaged { data, .. } => Some((**data).clone()),
            _ => None,
        }
    }
    /// Fire weapon `k` (0..4 reaction, 4..8 continuous) if it is ready to fire.
    fn fire_damage_weapon(&mut self, index: usize, slot: usize, k: usize, name: &str) {
        let Some(w) = self.retained.temp_weapons.get(name).cloned() else {
            return;
        };
        let clip = |w: &payload::TempWeapon| {
            if w.clip_size == 0 {
                u32::MAX
            } else {
                w.clip_size
            }
        };
        let tick = self.tick;
        let o = self.objects[index].as_mut().unwrap();
        let (id, position) = (o.actor.id, o.position);
        let Some(clocks) = o.damage_weapons.get_mut(&slot) else {
            return;
        };
        if !clocks.loaded {
            // Weapon::reloadAmmo at construction: a clip reload from creation.
            clocks.loaded = true;
            let data = match &o.modules[slot] {
                ModuleData::FireWeaponWhenDamaged { data, .. } => data.clone(),
                _ => return,
            };
            let names = data.reaction.iter().chain(&data.continuous);
            for (j, n) in names.enumerate() {
                if let Some(t) = n.as_ref().and_then(|n| self.retained.temp_weapons.get(n)) {
                    clocks.ready[j] = clocks.created + t.reload_frames;
                    clocks.left[j] = clip(t);
                }
            }
        }
        if tick < clocks.ready[k] {
            return;
        }
        if w.clip_size > 0 {
            clocks.left[k] = clocks.left[k].saturating_sub(1);
            if clocks.left[k] == 0 {
                clocks.left[k] = clip(&w);
                clocks.ready[k] = tick + w.reload_frames;
            } else {
                clocks.ready[k] = tick + w.delay_frames;
            }
        } else {
            clocks.ready[k] = tick + w.delay_frames;
        }
        let made = clocks.created;
        self.fire_temp_weapon_made(name, id, position, made);
    }
    fn damage_weapons_active(&self, index: usize, data: &Data) -> bool {
        self.death_weapon_active(index, data.starts_active, &data.trigger)
    }
    /// `FireWeaponWhenDamagedBehavior::onDamage`.
    pub(super) fn damage_weapon_on_damage(
        &mut self,
        index: usize,
        damage_type: DamageType,
        dealt: f32,
    ) {
        let slots: Vec<usize> = self.objects[index]
            .as_ref()
            .unwrap()
            .damage_weapons
            .keys()
            .copied()
            .collect();
        for slot in slots {
            let Some(data) = self.damage_weapon_data(index, slot) else {
                continue;
            };
            if !self.damage_weapons_active(index, &data)
                || !data.damage_types.contains(&damage_type)
                || dealt < data.damage_amount
            {
                continue;
            }
            let state = state_index(self.damage_state(self.objects[index].as_ref().unwrap()));
            if let Some(name) = &data.reaction[state] {
                self.fire_damage_weapon(index, slot, state, name);
            }
        }
    }
    /// `FireWeaponWhenDamagedBehavior::update`: the continuous weapon of the current
    /// damage state, every frame it is ready.
    pub(super) fn update_damage_weapon(&mut self, index: usize, slot: usize) -> u32 {
        let Some(data) = self.damage_weapon_data(index, slot) else {
            return SLEEP_FOREVER;
        };
        if data.continuous.iter().all(Option::is_none) || !self.damage_weapons_active(index, &data)
        {
            return SLEEP_FOREVER;
        }
        let state = state_index(self.damage_state(self.objects[index].as_ref().unwrap()));
        if let Some(name) = &data.continuous[state] {
            self.fire_damage_weapon(index, slot, 4 + state, name);
        }
        SLEEP_NONE
    }
}
