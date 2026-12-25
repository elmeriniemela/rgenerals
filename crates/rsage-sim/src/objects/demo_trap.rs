//! `DemoTrapUpdate`: the Demolitions general's demo trap. Its weapon slot is the mode
//! (proximity, manual, or detonate now); in proximity mode it scans for enemies on
//! the ground. See docs/ATTACK.md#demo-traps.
use super::*;

/// `DemoTrapUpdateModuleData`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DemoTrapData {
    /// DefaultProximityMode.
    pub proximity_default: bool,
    /// DetonationWeaponSlot, ProximityModeWeaponSlot and ManualModeWeaponSlot.
    pub detonation_slot: usize,
    pub proximity_slot: usize,
    pub manual_slot: usize,
    /// TriggerDetonationRange.
    pub range: f32,
    /// IgnoreTargetTypes.
    pub ignore: Vec<String>,
    /// ScanRate.
    pub scan: u32,
    /// AutoDetonationWithFriendsInvolved.
    pub friendly: bool,
    /// DetonationWeapon.
    pub weapon: Option<String>,
    /// DetonateWhenKilled.
    pub when_killed: bool,
}

/// m_nextScanFrames and m_detonated.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct DemoTrap {
    pub next_scan: u32,
    pub detonated: bool,
}

impl World {
    /// `DemoTrapUpdate::onObjectCreated`: the VETERAN weapon set and the default mode's
    /// slot, locked temporarily.
    pub(super) fn create_demo_trap(&mut self, index: usize, data: &DemoTrapData) {
        self.set_weapon_set_flag(index, crate::weapon_set::WEAPONSET_VETERAN, true);
        let slot = if data.proximity_default {
            data.proximity_slot
        } else {
            data.manual_slot
        };
        self.set_weapon_lock(index, slot, false);
    }
    /// `DemoTrapUpdate::update`, every frame.
    pub(super) fn update_demo_trap(&mut self, index: usize, data: &DemoTrapData) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        if o.demo_trap.detonated || self.under_construction_site(id) || o.sold {
            return SLEEP_NONE;
        }
        if Self::effectively_dead(o) {
            if data.when_killed {
                self.detonate_demo_trap(index, data);
            }
            return SLEEP_NONE;
        }
        let slot = o.current_slot.get();
        if slot == data.detonation_slot {
            self.detonate_demo_trap(index, data);
            return SLEEP_NONE;
        }
        if o.demo_trap.next_scan > 0 {
            self.objects[index].as_mut().unwrap().demo_trap.next_scan -= 1;
            return SLEEP_NONE;
        }
        if slot == data.manual_slot {
            return SLEEP_NONE;
        }
        self.objects[index].as_mut().unwrap().demo_trap.next_scan = data.scan;
        let o = self.objects[index].as_ref().unwrap();
        let center = o.position;
        let range = data.range * data.range;
        let mut detonate = false;
        // iterateObjectsInRange (FROM_CENTER_2D), in id order here.
        for other in self.objects() {
            let (dx, dy) = (other.position[0] - center[0], other.position[1] - center[1]);
            if other.actor.id == id || other.contained_by.is_some() || dx * dx + dy * dy > range {
                continue;
            }
            let t = &self.templates[other.template];
            if data.ignore.iter().any(|k| t.is_kind_of(k)) || Self::effectively_dead(other) {
                continue;
            }
            // A dozer disarming (attacking with a DISARM weapon) is no trigger.
            let disarming = other
                .weapons(&self.templates)
                .and_then(|d| d.slot(other.current_slot.get()))
                .is_some_and(|w| w.damage_type == crate::damage_types::DamageType::Disarm);
            if t.is_kind_of("DOZER") && disarming && other.conditions.attacking {
                continue;
            }
            if self.object_relationship(self.objects[index].as_ref().unwrap(), other)
                != crate::players::Relationship::Enemies
            {
                // Without AutoDetonationWithFriendsInvolved a friend near ends the scan.
                if !data.friendly {
                    return SLEEP_NONE;
                }
                continue;
            }
            if other.position[2] - self.ground_height_clamped(other.position) > 2.0 {
                continue;
            }
            detonate = true;
            if data.friendly {
                break;
            }
        }
        if detonate {
            self.detonate_demo_trap(index, data);
        }
        SLEEP_NONE
    }
    /// `DemoTrapUpdate::detonate`: its DetonationWeapon (when finished and unsold),
    /// then it dies.
    fn detonate_demo_trap(&mut self, index: usize, data: &DemoTrapData) {
        let o = self.objects[index].as_ref().unwrap();
        let (id, position) = (o.actor.id, o.position);
        if let Some(weapon) = &data.weapon
            && !self.under_construction_site(id)
            && !o.sold
        {
            self.fire_temp_weapon(weapon, id, position);
        }
        self.kill_object(id);
        if let Some(o) = self.objects[index].as_mut() {
            o.demo_trap.detonated = true;
        }
    }
}
