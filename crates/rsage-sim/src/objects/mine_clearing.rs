//! Mine clearing: the WEAPONSET_MINE_CLEARING_DETAIL weapon set of dozers and
//! workers, the DISARM shot (`Weapon::privateFireWeapon`), a disarming attack's
//! ContinueAttackRange (`AIAttackFireWeaponState::update`,
//! `AIUpdateInterface::privateAttackPosition`) and the bored dozer's `findMine`.
//! See docs/ATTACK.md#mine-clearing.
use super::*;
use crate::weapon_set::WEAPONSET_MINE_CLEARING_DETAIL;

impl World {
    /// `setWeaponSetFlag` / `clearWeaponSetFlag(WEAPONSET_MINE_CLEARING_DETAIL)`.
    pub(super) fn set_mine_clearing_detail(&mut self, index: usize, on: bool) {
        let o = self.objects[index].as_ref().unwrap();
        if (o.weapon_set_flags & (1 << WEAPONSET_MINE_CLEARING_DETAIL) != 0) != on {
            self.set_weapon_set_flag(index, WEAPONSET_MINE_CLEARING_DETAIL, on);
        }
    }
    /// The ContinueAttackRange of the object's current weapon.
    pub(super) fn continue_attack_range(&self, o: &Object) -> f32 {
        o.weapons(&self.templates)
            .and_then(|d| d.weapon(o.current_slot.get()))
            .map_or(0.0, |w| w.continue_attack_range)
    }
    /// `DozerAIUpdate`'s `findMine`: the closest enemy or neutral object within the
    /// bored range the dozer may attack (CMD_FROM_DOZER), off the map only if the
    /// dozer is.
    pub(super) fn find_mine(&self, id: u32, range: f32) -> Option<u32> {
        let me = self.object(id)?;
        let center = me.position;
        self.partition.as_ref()?.closest(
            id,
            center,
            range,
            |other| {
                let o = self.object(other)?;
                let (dx, dy) = (o.position[0] - center[0], o.position[1] - center[1]);
                Some(dx * dx + dy * dy)
            },
            |other| {
                self.object(other).is_some_and(|o| {
                    !self.allied(me, o)
                        && self.off_map(me.position) == self.off_map(o.position)
                        && self
                            .able_to_attack(me, o, false, CommandSource::Dozer)
                            .possible()
                })
            },
        )
    }
    /// The closest object around `center` within `range` that `id` may attack as a
    /// new target from `command` (with the same map status), of `player` if given.
    fn closest_attackable(
        &self,
        id: u32,
        center: [f32; 3],
        range: f32,
        command: CommandSource,
        player: Option<u32>,
    ) -> Option<u32> {
        let me = self.object(id)?;
        self.partition.as_ref()?.closest(
            id,
            center,
            range,
            |other| {
                let o = self.object(other)?;
                let (dx, dy) = (o.position[0] - center[0], o.position[1] - center[1]);
                Some(dx * dx + dy * dy)
            },
            |other| {
                self.object(other).is_some_and(|o| {
                    player.is_none_or(|p| o.actor.player == p)
                        && self.off_map(me.position) == self.off_map(o.position)
                        && self.able_to_attack(me, o, false, command).possible()
                })
            },
        )
    }
    /// `privateAttackPosition`'s "rather grody hack for disarming stuff": with a
    /// ContinueAttackRange, ignoring stealth for the search, the closest object the
    /// weapon may attack near the position is attacked instead.
    pub(super) fn attack_position_victim(
        &mut self,
        id: u32,
        position: [f32; 3],
        source: CommandSource,
    ) -> Option<Option<u32>> {
        let index = self.index(id)?;
        let o = self.objects[index].as_ref().unwrap();
        let range = self.continue_attack_range(o);
        if range <= 0.0 {
            return None;
        }
        self.objects[index].as_mut().unwrap().ignoring_stealth = true;
        let victim = self.closest_attackable(id, position, range, source, None);
        self.objects[index].as_mut().unwrap().ignoring_stealth = false;
        Some(victim)
    }
    /// `AIAttackFireWeaponState::update` after a shot at an object: IGNORING_STEALTH
    /// is cleared, and a weapon with a ContinueAttackRange whose victim is gone (or a
    /// mine with nothing left to disarm) takes the closest object of the victim's
    /// player around the original victim position that may be attacked from the last
    /// command source as its new victim.
    pub(super) fn continue_attack(&mut self, index: usize, victim: u32) {
        let o = self.objects[index].as_mut().unwrap();
        o.ignoring_stealth = false;
        let id = o.actor.id;
        let range = self.continue_attack_range(self.objects[index].as_ref().unwrap());
        if range <= 0.0 {
            return;
        }
        let Some(v) = self.object(victim) else {
            return;
        };
        let masked_mine = self.templates[v.template].is_kind_of("MINE")
            && v.mine.as_ref().is_some_and(|m| m.masked);
        if !(self.pending_destroy.contains(&victim) || Self::effectively_dead(v) || masked_mine) {
            return;
        }
        let player = v.actor.player;
        let ai = self.objects[index].as_ref().unwrap().ai.as_ref();
        let (Some(center), source) = (
            ai.and_then(Ai::original_victim_pos),
            ai.and_then(Ai::last_source).unwrap_or(CommandSource::Ai),
        ) else {
            return;
        };
        let Some(next) = self.closest_attackable(id, center, range, source, Some(player)) else {
            return;
        };
        let now = self.tick;
        let ai = self.objects[index].as_mut().unwrap().ai.as_mut().unwrap();
        let calls = ai.transfer_attack(victim, next, Some(next), now, &mut self.random.logic);
        let o = self.objects[index].as_mut().unwrap();
        o.actor.target = o.ai.as_ref().unwrap().victim();
        for call in calls {
            self.weapon_call(index, call);
        }
    }
    /// `Weapon::privateFireWeapon` DAMAGE_DISARM: a land mine is disarmed, any other
    /// mine, booby trap or demo trap destroyed, each with the weapon's FireFX at the
    /// victim; the shot then only spends ammunition (no delay between shots, the
    /// clip reload when empty).
    pub(super) fn fire_disarm(&mut self, index: usize, slot: usize, victim: Option<u32>) {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        if let Some(target) = victim
            && let Some(j) = self.index(target)
        {
            let v = self.objects[j].as_ref().unwrap();
            let t = &self.templates[v.template];
            let land_mine = self.mine_data_of(v).is_some();
            let mine = t.is_kind_of("MINE");
            let trap = t.is_kind_of("BOOBY_TRAP") || t.is_kind_of("DEMOTRAP");
            let at = self.center_position(v);
            let shot = Shot {
                source: id,
                slot,
                barrel: 0,
                target: at,
                victim: Some(target),
            };
            if land_mine {
                self.shots.push(shot);
                self.disarm_mine(j);
            }
            // `!found && MINE || BOOBY_TRAP || DEMOTRAP`.
            if (!land_mine && mine) || trap {
                self.shots.push(shot);
                self.queue_destroy(target);
            }
        }
        let bonus = self.weapon_bonus(
            self.objects[index].as_ref().unwrap(),
            self.weapon_bonus_flags(index),
        );
        let o = self.objects[index].as_ref().unwrap();
        let w = o.weapons(&self.templates).unwrap().weapon(slot).unwrap();
        let (clip, return_to_base) = (w.clip_size, w.return_to_base);
        let reload =
            real_to_int_floor(w.reload_frames as f32 / bonus.field(crate::veterancy::RATE_OF_FIRE))
                as u32;
        let tick = self.tick;
        let source = self.objects[index].as_mut().unwrap();
        source.actor.shots += 1;
        if let Some(left) = &mut source.max_shots[slot] {
            *left -= 1;
        }
        let (ammo, ready_at, reloading) = if slot == 0 {
            (
                &mut source.actor.ammo,
                &mut source.actor.ready_at,
                &mut source.reloading,
            )
        } else {
            let s = &mut source.slots[slot - 1];
            (&mut s.ammo, &mut s.ready_at, &mut s.reloading)
        };
        *ammo -= 1;
        let reloaded = *ammo == 0 && !return_to_base;
        if *ammo == 0 && return_to_base {
            *ready_at = 0x7fff_ffff;
            *reloading = false;
        } else if reloaded {
            *ammo = if clip == 0 { i32::MAX as u32 } else { clip };
            *ready_at = tick + reload;
            *reloading = true;
        }
        if reloaded && source.weapon_lock.is_some_and(|(_, permanent)| !permanent) {
            source.weapon_lock = None;
        }
        // FiringTracker::shotFired.
        if victim == source.firing_victim {
            source.consecutive_shots += 1;
        } else {
            (source.firing_victim, source.consecutive_shots) = (victim, 1);
        }
    }
}
