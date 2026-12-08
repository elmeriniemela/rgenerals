//! `PointDefenseLaserUpdate`: a periodic scan picks the closest enemy airborne target
//! of the primary (else secondary) kinds, and the module's own weapon shoots it while
//! it stays within range. See docs/ATTACK.md#point-defense-lasers.
use super::*;

/// `PointDefenseLaserUpdateModuleData` (`PredictTargetVelocityFactor` changes no
/// decision: the original computes the predicted position and never uses it).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PointDefenseData {
    pub weapon: String,
    pub primary: Vec<String>,
    pub secondary: Vec<String>,
    /// `ScanRate` (frames).
    pub scan_frames: u32,
    pub scan_range: f32,
}
/// The tracked target and the scan and shot countdowns.
#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct PointDefense {
    target: Option<u32>,
    next_scan: u32,
    next_shot: u32,
    in_range: bool,
}

impl World {
    /// `PointDefenseLaserUpdate::update`.
    pub(super) fn update_point_defense(&mut self, index: usize, slot: usize) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        if Self::effectively_dead(o) {
            return SLEEP_FOREVER;
        }
        let ModuleData::PointDefenseLaser { data, .. } = &o.modules[slot] else {
            return SLEEP_FOREVER;
        };
        let data = data.clone();
        let Some(weapon) = self.retained.temp_weapons.get(&data.weapon).cloned() else {
            return SLEEP_FOREVER;
        };
        // getAttackRange with RATIONALIZE_ATTACK_RANGE: a quarter cell short.
        let range = (weapon.attack_range - 2.5).max(0.0);
        let mut s = o.point_defense.get(&slot).copied().unwrap_or_default();
        if s.next_scan > 0 {
            s.next_scan -= 1;
            self.point_defense_fire(index, &data, &weapon, range, &mut s);
        } else {
            s.next_scan = data.scan_frames;
            if self.point_defense_scan(index, &data, range, &mut s) {
                self.point_defense_fire(index, &data, &weapon, range, &mut s);
            }
        }
        if let Some(o) = self.objects[index].as_mut() {
            o.point_defense.insert(slot, s);
        }
        SLEEP_NONE
    }
    fn distance_2d(&self, index: usize, other: u32) -> Option<f32> {
        let p = self.objects[index].as_ref().unwrap().position;
        let q = self.object(other)?.position;
        Some(((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt())
    }
    /// `fireWhenReady`.
    fn point_defense_fire(
        &mut self,
        index: usize,
        data: &PointDefenseData,
        weapon: &payload::TempWeapon,
        range: f32,
        s: &mut PointDefense,
    ) {
        let mut target = s.target.filter(|&t| self.object(t).is_some());
        if let Some(t) = target {
            if self.distance_2d(index, t).unwrap() < range {
                s.in_range = true;
            } else if s.in_range {
                // The target left firing range: rescan now or within three frames.
                s.next_scan = self.random.logic.int(0, 3) as u32;
                s.target = None;
                if s.next_scan == 0 {
                    self.point_defense_scan(index, data, range, s);
                    s.next_scan = data.scan_frames;
                    target = None;
                }
            } else {
                s.in_range = false;
            }
        }
        if s.next_shot > 0 {
            s.next_shot -= 1;
            return;
        }
        let Some(t) = target.filter(|_| s.in_range) else {
            return;
        };
        let id = self.objects[index].as_ref().unwrap().actor.id;
        if !self.object(t).is_some_and(Self::effectively_dead) {
            // A fresh TERTIARY Weapon fires at the target: its FireFX and laser.
            let target = self.object(t).unwrap().position;
            self.temp_shots.push(super::TempShot {
                weapon: data.weapon.clone(),
                source: id,
                target,
                victim: Some(t),
                created: self.tick,
            });
            // A laser weapon without radius damages its victim at once.
            self.damage_from(t, id, weapon.damage, weapon.damage_type, &weapon.death_type);
            s.next_shot = weapon.delay_frames;
        }
        if self.object(t).is_none_or(Self::effectively_dead) {
            s.next_scan = self.random.logic.int(0, 3) as u32;
            s.target = None;
            if s.next_scan == 0 {
                self.point_defense_scan(index, data, range, s);
                s.next_scan = data.scan_frames;
            }
        }
    }
    /// `scanClosestTarget`: true when it found a target.
    fn point_defense_scan(
        &self,
        index: usize,
        data: &PointDefenseData,
        range: f32,
        s: &mut PointDefense,
    ) -> bool {
        let me = self.objects[index].as_ref().unwrap();
        let weapon = &self.retained.temp_weapons[&data.weapon];
        let partition = self.partition.as_ref().unwrap();
        let mut found = partition.in_range(me.position, data.scan_range, |other| {
            let p = self.object(other)?.position;
            Some((p[0] - me.position[0]).powi(2) + (p[1] - me.position[1]).powi(2))
        });
        found.reverse();
        // [primary, secondary] closest in range and out of range.
        let mut in_range: [Option<(u32, f32)>; 2] = [None; 2];
        let mut outside: [Option<(u32, f32)>; 2] = [None; 2];
        for (other, _) in found {
            let o = self.object(other).unwrap();
            let t = &self.templates[o.template];
            let kind = if data.primary.iter().any(|k| t.is_kind_of(k)) {
                0
            } else if data.secondary.iter().any(|k| t.is_kind_of(k)) {
                1
            } else {
                continue;
            };
            // Without a weapon set: an anti-air-only laser skips grounded targets.
            if (!o.airborne_target && weapon.anti & crate::weapon_set::ANTI_GROUND == 0)
                || !self.hostile(me, o)
                || (self.stealthed_undetected(other) && o.disguised.is_none())
            {
                continue;
            }
            let d = self.distance_2d(index, other).unwrap();
            if d <= range {
                if in_range[kind].is_none_or(|(_, best)| d < best) {
                    in_range[kind] = Some((other, d));
                }
            } else if in_range[kind].is_none() && outside[kind].is_none_or(|(_, best)| d < best) {
                outside[kind] = Some((other, d));
            }
        }
        let best = [
            (in_range[0], true),
            (in_range[1], true),
            (outside[0], false),
            (outside[1], false),
        ]
        .into_iter()
        .find_map(|(b, inside)| b.map(|(id, _)| (id, inside)));
        s.target = best.map(|b| b.0);
        s.in_range = best.is_some_and(|b| b.1);
        best.is_some()
    }
}
