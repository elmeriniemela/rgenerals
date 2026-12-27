//! Target selection: `AI::findClosestEnemy` with its partition filters and
//! `WeaponSet::getAbleToAttackSpecificObject` / `getAbleToUseWeaponAgainstTarget`.
//! See docs/ATTACK.md.
use super::*;
use crate::weapon_set as w;

/// `CanAttackResult` of the ported subset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanAttack {
    Possible,
    PossibleAfterMoving,
    InvalidShot,
    NotPossible,
}
impl CanAttack {
    /// `PartitionFilterPossibleToAttack`.
    pub fn possible(self) -> bool {
        matches!(self, Self::Possible | Self::PossibleAfterMoving)
    }
}

impl World {
    /// `getVictimAntiMask`.
    pub(super) fn victim_anti_mask(&self, victim: &Object) -> u32 {
        let t = &self.templates[victim.template];
        if t.is_kind_of("SMALL_MISSILE") {
            w::ANTI_SMALL_MISSILE
        } else if t.is_kind_of("BALLISTIC_MISSILE") {
            w::ANTI_BALLISTIC_MISSILE
        } else if t.is_kind_of("PROJECTILE") {
            w::ANTI_PROJECTILE
        } else if t.is_kind_of("MINE") || t.is_kind_of("DEMOTRAP") {
            w::ANTI_MINE | w::ANTI_GROUND
        } else if victim.airborne_target {
            if t.is_kind_of("VEHICLE") {
                w::ANTI_AIRBORNE_VEHICLE
            } else if t.is_kind_of("INFANTRY") {
                w::ANTI_AIRBORNE_INFANTRY
            } else if t.is_kind_of("PARACHUTE") {
                w::ANTI_PARACHUTE
            } else {
                0
            }
        } else {
            w::ANTI_GROUND
        }
    }
    /// `m_totalAntiMask` of the object's weapon set.
    pub(super) fn total_anti_mask(&self, o: &Object) -> u32 {
        let Some(d) = o.weapons(&self.templates) else {
            return 0;
        };
        match &d.weapon_slots {
            None => d.lead().anti,
            Some(slots) => slots.iter().flatten().fold(0, |mask, c| mask | c.anti),
        }
    }
    /// `Object::isMobile`: not IMMOBILE and not disabled; a held transport rider
    /// (DISABLED_HELD) ignores move, follow-path, hunt, guard and enter orders.
    pub(super) fn is_mobile(&self, o: &Object) -> bool {
        !self.templates[o.template].is_kind_of("IMMOBILE") && !o.held && !o.disabled(self.tick)
    }
    /// `Object::isAbleToAttack`.
    pub(super) fn is_able_to_attack(&self, o: &Object) -> bool {
        let t = &self.templates[o.template];
        // OBJECT_STATUS_NO_ATTACK (a carrier without aircraft); a rider fires only
        // where isPassengerAllowedToFire; never under construction, sold or subdued.
        if o.no_attack
            || !self.passenger_may_fire(o.actor.id)
            || self.under_construction_site(o.actor.id)
            || o.sold
            || o.subdued
        {
            return false;
        }
        // A portable structure (the Avenger's turret) or the weapon spawns are
        // disabled by hacking or EMP; an infantry one also by its subdued slaver.
        if (t.is_kind_of("PORTABLE_STRUCTURE") || t.is_kind_of("SPAWNS_ARE_THE_WEAPONS"))
            && (o.hacked
                || o.emp_until > self.tick
                || (t.is_kind_of("INFANTRY")
                    && o.slaver
                        .and_then(|s| self.object(s))
                        .is_some_and(|s| s.subdued)))
        {
            return false;
        }
        let has_ai = t
            .modules
            .iter()
            .any(|m| matches!(m.data, ModuleData::AiUpdate { .. }));
        let has_weapon = o
            .weapons(&self.templates)
            .is_some_and(|d| d.lead().range.is_some());
        // Every weapon on a disabled turret (a Strategy Center outside Bombardment;
        // CAN_ATTACK spares the deploying Nuke Cannon and Sentry Drone).
        if has_ai && has_weapon && o.turret_disabled && !t.is_kind_of("CAN_ATTACK") {
            return false;
        }
        // CAN_ATTACK; OBJECT_STATUS_CAN_ATTACK, a garrison with soldiers inside; a
        // container whose passengers may fire with riders inside (asked with the
        // container's own ID); AI with a weapon; a slave able to attack; EnterGuard.
        let riders = o.contain.as_ref().is_some_and(|c| !c.riders.is_empty());
        let data = Self::transport_data_of(o);
        t.is_kind_of("CAN_ATTACK")
            || (riders && data.is_some_and(|d| d.garrison.is_some()))
            || (riders
                && data.is_some()
                && o.contained_by.is_none()
                && self.passenger_may_fire_in(o.actor.id, o.actor.id))
            || (has_ai && has_weapon)
            || self.spawn_slaves(o).is_some_and(|slaves| {
                slaves
                    .iter()
                    .any(|&s| self.object(s).is_some_and(|s| self.is_able_to_attack(s)))
            })
            || t.enter_guard
    }
    /// `WeaponSet::getAbleToAttackSpecificObject` (a new target, no container or
    /// special-power cases).
    pub(super) fn able_to_attack(
        &self,
        source: &Object,
        victim: &Object,
        forced: bool,
        command: CommandSource,
    ) -> CanAttack {
        self.able_to_attack_as(source, victim, forced, command, false)
    }
    /// `able_to_attack` with ATTACK_TUNNEL_NETWORK_GUARD (`tunnel_guard`), which spares
    /// a contained source the weapon-in-range requirement.
    pub(super) fn able_to_attack_as(
        &self,
        source: &Object,
        victim: &Object,
        forced: bool,
        command: CommandSource,
        tunnel_guard: bool,
    ) -> CanAttack {
        let from_player = command == CommandSource::Player;
        let victim_template = &self.templates[victim.template];
        if source.actor.id == victim.actor.id
            || Self::effectively_dead(source)
            || Self::effectively_dead(victim)
            // isDestroyed.
            || self.pending_destroy.contains(&victim.actor.id)
            // OBJECT_STATUS_MASKED: a mine with no virtual mines left, a rebuilding
            // hole.
            || victim.mine.as_ref().is_some_and(|m| m.masked)
            || victim.masked
            || victim_template.is_kind_of("UNATTACKABLE")
            // MinefieldBehavior's OBJECT_STATUS_NO_ATTACK_FROM_AI.
            || (command == CommandSource::Ai && self.mine_data_of(victim).is_some())
            // Inside an enclosing container it cannot be attacked directly.
            || self.enclosed(victim.actor.id)
        {
            return CanAttack::NotPossible;
        }
        // A stealthed, undetected victim is not a valid target, unless the source is
        // OBJECT_STATUS_IGNORING_STEALTH, force-attacks its own unit, or force-attacks
        // an OBJECT_STATUS_DISGUISED disguiser. An undetected disguiser stays a target
        // unless its disguise passes for a player that is not the source's enemy.
        let disguiser = victim_template.is_kind_of("DISGUISER");
        let stealth_prevents = !source.ignoring_stealth
            && !(forced && source.actor.player == victim.actor.player)
            && !(forced && disguiser && victim.disguised.is_some());
        if stealth_prevents && victim.stealthed && self.tick >= victim.detected_until {
            if !disguiser {
                return CanAttack::NotPossible;
            }
            if victim.disguise.is_some()
                && let Some(player) = victim.disguise_player
                && player != 0
                && self.player_team_relationship(source.actor.player, player)
                    != crate::players::Relationship::Enemies
            {
                return CanAttack::NotPossible;
            }
        }
        let r = self.object_relationship(source, victim);
        let allies = r == crate::players::Relationship::Allies;
        let mine = victim_template.is_kind_of("MINE");
        // A player may still target a map object marked objectTargetable that is not
        // an ally.
        if r != crate::players::Relationship::Enemies
            && !forced
            && !(mine && !allies)
            && from_player
            && (!victim.script_status.targetable || allies)
        {
            return CanAttack::NotPossible;
        }
        // A player may not attack a container whose apparent owner is not an enemy
        // (a stealth garrison passing for its original owner).
        if !forced
            && from_player
            && self
                .apparent_controller(victim, source.actor.player)
                .is_some_and(|a| {
                    self.team_relationship_to_player(source, a)
                        != crate::players::Relationship::Enemies
                })
            && (!victim.script_status.targetable || allies)
        {
            return CanAttack::NotPossible;
        }
        self.able_to_use_weapon_against(source, victim, tunnel_guard)
    }
    /// The current weapon's range test of getAbleToUseWeaponAgainstTarget: a rider of
    /// an enclosing garrison stands, for the test, at the free garrison point closest
    /// to the victim (`calcBestGarrisonPosition`, `isSourceObjectWithGoalPosition
    /// WithinAttackRange`); with none free it is not in range.
    fn weapon_in_range(&self, source: &Object, victim: &Object) -> bool {
        let id = source.actor.id;
        if let Some(ci) = source.contained_by.and_then(|c| self.index(c))
            && self
                .transport_data(ci)
                .is_some_and(|d| d.garrison.as_ref().is_some_and(|g| g.enclosing))
        {
            let Some(at) = self
                .closest_free_point(ci, victim.position)
                .and_then(|i| self.garrison_point(ci, i))
            else {
                return false;
            };
            let (Some(r), Some(rb)) = (
                self.current_range(source),
                self.bounding_circle_radius(victim.template),
            ) else {
                return false;
            };
            let (d, _) =
                geometry::boundary_distance(at, victim.position, r.bounding_circle_radius, rb);
            return geometry::within_range(
                d,
                r.attack_range * self.range_bonus(id),
                r.minimum_range,
            );
        }
        self.query(id, victim.actor.id)
            .is_some_and(|q| q.within_range)
    }
    /// `WeaponSet::getAbleToUseWeaponAgainstTarget` for an object victim.
    fn able_to_use_weapon_against(
        &self,
        source: &Object,
        victim: &Object,
        tunnel_guard: bool,
    ) -> CanAttack {
        let source_template = &self.templates[source.template];
        let Some(definition) = source.weapons(&self.templates) else {
            return CanAttack::InvalidShot;
        };
        let target_mask = self.victim_anti_mask(victim);
        let total = self.total_anti_mask(source);
        let has_weapon = definition.lead().range.is_some();
        // The range loop tests the current weapon for as long as the mask matches.
        let within_range =
            has_weapon && total & target_mask != 0 && self.weapon_in_range(source, victim);
        // Immobile sources, spawn-weapon hives (the Stinger Site) and contained ones
        // must already be in range, except for a tunnel network guard.
        let fixed = source_template.is_kind_of("IMMOBILE")
            || source_template.is_kind_of("SPAWNS_ARE_THE_WEAPONS")
            || source.contained_by.is_some();
        if fixed && has_weapon && !within_range && !tunnel_guard {
            return CanAttack::InvalidShot;
        }
        let ok = if within_range {
            CanAttack::Possible
        } else {
            CanAttack::PossibleAfterMoving
        };
        if has_weapon {
            if total & target_mask == 0 {
                return CanAttack::InvalidShot;
            }
            if !self.within_target_pitch(source, victim) {
                return CanAttack::InvalidShot;
            }
            // The weapons from TERTIARY down (only a locked one) until one does damage.
            let slots = match source.weapon_lock {
                Some((slot, _)) => slot..slot + 1,
                None => 0..3,
            };
            // "Surgical fix so Jarmen Kell doesn't get a targeting cursor on enemy
            // vehicles unless he is in snipe mode": a hero's KILL_PILOT weapon counts
            // only while it is not on PRIMARY.
            let unsniping = source.weapon_lock.is_none()
                && source_template.is_kind_of("HERO")
                && source.current_slot() == 0;
            if slots.rev().any(|slot| {
                !(unsniping
                    && self.slot_damage_type(source, slot)
                        == Some(crate::damage_types::DamageType::KillPilot))
                    && self.estimate_weapon_damage(source, victim, slot) > 0.0
            }) {
                return ok;
            }
        }
        CanAttack::InvalidShot
    }
    /// The body's current armor set is outside the ported subset.
    pub(super) fn armor_unported(&self, victim: &Object) -> bool {
        victim.armor_set.is_some_and(|set| {
            self.templates[victim.template].armor_sets[set]
                .unported
                .is_some()
        })
    }
    /// The victim's `ActiveBody::estimateDamage` inputs.
    pub(super) fn body_victim(&self, victim: &Object) -> crate::weapon_set::Victim<'_> {
        crate::weapon_set::Victim {
            armor: victim.armor(&self.templates),
            subduable: victim.modules.iter().any(|m| {
                matches!(m, ModuleData::ActiveBody { subdual: Some((cap, ..)), .. } if *cap > 0.0)
            }),
            clearable_garrison: self.clearable_garrison(victim.actor.id),
            structure_under_construction: self.templates[victim.template]
                .is_kind_of("STRUCTURE")
                && self.under_construction(victim.actor.id),
        }
    }
    /// The damage type of weapon slot `slot`.
    pub(super) fn slot_damage_type(
        &self,
        source: &Object,
        slot: usize,
    ) -> Option<crate::damage_types::DamageType> {
        let d = source.weapons(&self.templates)?;
        match &d.weapon_slots {
            Some(slots) => slots.get(slot)?.as_ref().map(|c| c.damage_type),
            None => d.weapon(slot).map(|w| w.damage_type),
        }
    }
    /// `Weapon::estimateWeaponDamage` of weapon slot `slot` against `victim`.
    pub(super) fn estimate_weapon_damage(
        &self,
        source: &Object,
        victim: &Object,
        slot: usize,
    ) -> f32 {
        let Some(d) = source.weapons(&self.templates) else {
            return 0.0;
        };
        let (damage, damage_type, garrisons) = match &d.weapon_slots {
            Some(slots) => match slots.get(slot) {
                Some(Some(c)) => (c.damage, c.damage_type, c.attack_garrisoned),
                _ => return 0.0,
            },
            None => match d.weapon(slot) {
                Some(w) => (w.damage, w.damage_type, w.attack_garrisoned),
                None => return 0.0,
            },
        };
        // WeaponTemplate::estimateWeaponTemplateDamage: shrubbery only burns.
        let t = &self.templates[victim.template];
        if t.is_kind_of("SHRUBBERY") {
            return 0.0;
        }
        // DISARM only "damages" mines, booby traps and demo traps.
        if damage_type == crate::damage_types::DamageType::Disarm {
            let trap = ["MINE", "BOOBY_TRAP", "DEMOTRAP"]
                .iter()
                .any(|k| t.is_kind_of(k));
            return if trap { 1.0 } else { 0.0 };
        }
        // InactiveBody::estimateDamage: no damage but UNRESISTABLE.
        if victim
            .modules
            .iter()
            .any(|m| matches!(m, ModuleData::InactiveBody { .. }))
        {
            return 0.0;
        }
        // An armor set outside the ported subset estimates nothing.
        if self.armor_unported(victim) {
            return 0.0;
        }
        let body = self.body_victim(victim);
        let flags = self
            .veterancy
            .as_ref()
            .map_or(0, |rules| rules.flags(source.level));
        let bonus = self.weapon_bonus(source, flags);
        body.estimate(
            damage_type,
            damage * bonus.field(crate::veterancy::DAMAGE),
            garrisons,
        )
    }
    /// `AIGuardMachine::lookForInnerTarget`'s closest-object query: enemies the weapon
    /// can attack (new target), by 2D center distance from `center`, no range,
    /// sight or building filters; PartitionFilterPolygonTrigger when guarding `area`.
    /// AIGuardRetaliateMachine adds PartitionFilterRejectBuildings.
    pub(super) fn guard_target(
        &self,
        id: u32,
        center: [f32; 3],
        range: f32,
        flying_only: bool,
        area: Option<usize>,
        reject_buildings: bool,
    ) -> Option<u32> {
        let computer = self.ai_controlled(id);
        let area = match area {
            Some(a) => Some(self.trigger_areas()?.get(a)?),
            None => None,
        };
        let me = self.object(id)?;
        if !self.is_able_to_attack(me) {
            return None;
        }
        // EnterGuard: PartitionFilterPossibleToEnter (no capacity check), then for a
        // HijackGuard enemies canHijackVehicle accepts, otherwise neutrals.
        let template = &self.templates[me.template];
        let (enter, hijack) = (template.enter_guard, template.hijack_guard);
        self.partition.as_ref()?.closest(
            id,
            center,
            range,
            |other| {
                let target = self.object(other)?;
                let (dx, dy) = (
                    target.position[0] - center[0],
                    target.position[1] - center[1],
                );
                Some(dx * dx + dy * dy)
            },
            |other| {
                let Some(target) = self.object(other) else {
                    return false;
                };
                // PartitionFilterIsFlying: isUsingAirborneLocomotor, so a jet taxiing
                // on its ground locomotor is no flying target; PartitionFilterSameMapStatus.
                (!flying_only || self.using_airborne_locomotor(other))
                    && self.off_map(target.position) == self.off_map(me.position)
                    && area.is_none_or(|a| {
                        a.contains([target.position[0] as i32, target.position[1] as i32])
                    })
                    && if enter {
                        self.can_enter_object(id, other, false, CommandSource::Ai)
                            && if hijack {
                                self.hostile(me, target)
                                    && self.can_hijack_vehicle(id, other, CommandSource::Ai)
                            } else {
                                self.object_relationship(me, target)
                                    == crate::players::Relationship::Neutral
                            }
                    } else {
                        self.hostile(me, target)
                            && self
                                .able_to_attack(me, target, false, CommandSource::Ai)
                                .possible()
                            && !(reject_buildings && self.rejected_building(me, target, computer))
                    }
            },
        )
    }
    /// PartitionFilterRejectBuildings: a structure whose apparent owner is not an
    /// enemy is rejected; a computer player's units acquire the rest, a human's only
    /// base defenses and garrisons that can attack.
    pub(super) fn rejected_building(&self, me: &Object, target: &Object, computer: bool) -> bool {
        let t = &self.templates[target.template];
        if !t.is_kind_of("STRUCTURE") {
            return false;
        }
        let owner = self
            .apparent_controller(target, me.actor.player)
            .unwrap_or(target.actor.player);
        if self.player_team_relationship(me.actor.player, owner)
            != crate::players::Relationship::Enemies
        {
            return true;
        }
        !computer && !t.is_kind_of("FS_BASE_DEFENSE") && !self.garrison_can_attack(target)
    }
    /// PartitionFilterInsignificantBuildings(false, true) rejects: a civilian
    /// (non-faction) structure with a contain module that is not a garrison with
    /// occupants.
    fn insignificant_building(&self, target: &Object) -> bool {
        let t = &self.templates[target.template];
        t.is_kind_of("STRUCTURE")
            && !t.kind_of.iter().any(|k| k.starts_with("FS_"))
            && Self::transport_data_of(target).is_some_and(|d| {
                d.garrison.is_none() || target.contain.as_ref().is_none_or(|c| c.riders.is_empty())
            })
    }
    /// `hasAttackedMeAndICanReturnFire`: consumes the clearable last attacker and
    /// returns it when it is a live enemy this object can attack.
    pub(super) fn attacker_to_return_fire(&self, id: u32) -> Option<u32> {
        let me = self.object(id)?;
        if me.last_damage_cleared.get() {
            return None;
        }
        let source = me.last_damage_source?;
        me.last_damage_cleared.set(true);
        let target = self.object(source)?;
        if !self.hostile(me, target)
            || Self::effectively_dead(target)
            || !self.is_able_to_attack(me)
        {
            return None;
        }
        self.able_to_attack(me, target, false, CommandSource::Ai)
            .possible()
            .then_some(source)
    }
    /// `AI::findClosestEnemy` with CAN_ATTACK: live enemies the weapon can attack,
    /// within attack range and in line of sight when asked (and the unit needs it),
    /// structures only when allowed.
    pub(super) fn find_closest_enemy(
        &self,
        id: u32,
        range: f32,
        q: ai::Qualifiers,
        ctx: Option<&motion::Ctx>,
    ) -> Option<u32> {
        let me = self.object(id)?;
        let position = ctx.map_or(me.position, |c| c.position);
        // CAN_ATTACK: PartitionFilterPossibleToAttack filters everything otherwise.
        if !self.is_able_to_attack(me) {
            return None;
        }
        let definition = me.weapons(&self.templates)?;
        let range_definition = definition.lead().range.as_ref()?;
        let my_radius = range_definition.bounding_circle_radius;
        let computer = self.ai_controlled(id);
        let distance = |other: u32| {
            let target = self.object(other)?;
            let radius = self.bounding_circle_radius(target.template)?;
            Some(geometry::boundary_distance(position, target.position, my_radius, radius).0)
        };
        let allow = |other: u32| {
            let Some(target) = self.object(other) else {
                return false;
            };
            // PartitionFilterLiveMapEnemies: on the same side of the map edge.
            if Self::effectively_dead(target)
                || self.off_map(target.position) != self.off_map(me.position)
                || !self.hostile(me, target)
            {
                return false;
            }
            // PartitionFilterPolygonTrigger
            if q.area
                .is_some_and(|area| !self.point_in_area(area, target.position))
            {
                return false;
            }
            // PartitionFilterRejectBuildings: a computer player's units acquire
            // enemy buildings.
            if !q.attack_buildings && self.rejected_building(me, target, computer) {
                return false;
            }
            if q.ignore_insignificant
                && self.ai_config.ignore_insignificant_buildings
                && self.insignificant_building(target)
            {
                return false;
            }
            // PartitionFilterWithinAttackRange: any slot's weapon in range (the
            // Quad Cannon's anti-air gun outranges its ground gun).
            let radius = self.bounding_circle_radius(target.template).unwrap_or(0.0);
            let distance =
                geometry::boundary_distance(position, target.position, my_radius, radius).0;
            if q.within_attack_range
                && !definition.slots.iter().flatten().any(|w| {
                    w.range.as_ref().is_some_and(|r| {
                        geometry::within_range(
                            distance,
                            r.attack_range * self.range_bonus(id),
                            r.minimum_range,
                        )
                    })
                })
            {
                return false;
            }
            // PartitionFilterUnfogged
            if q.unfogged && !self.clear_to(other, me.actor.player) {
                return false;
            }
            // PartitionFilterLineOfSight
            if q.can_see
                && let Some(ctx) = ctx
            {
                let (top, _, los) = self.attack_geometry[me.template];
                if los {
                    let from = [position[0], position[1], position[2] + top];
                    let to = [
                        target.position[0],
                        target.position[1],
                        target.position[2] + self.attack_geometry[target.template].0,
                    ];
                    let clear = self.terrain.as_ref().is_some_and(|terrain| {
                        terrain.clear_line_of_sight(from, to).unwrap_or(true)
                    }) && self.attack_target(id, other).is_some_and(|mut t| {
                        // isViewBlockedByObstacle never checks flying targets.
                        t.query.line_of_sight = true;
                        !t.query.checks_view()
                            || !ctx.finder.attack_view_blocked(&t.query, position)
                    });
                    if !clear {
                        return false;
                    }
                }
            }
            // PartitionFilterPossibleToAttack (CMD_FROM_AI, new target) and the
            // stealth filter (stealth-capable targets are never acquired, nor a
            // container hiding undetected stealth riders under an enemy owner).
            !self.stealth_garrisoned_for(target, me.actor.player)
                && self
                    .able_to_attack(me, target, false, CommandSource::Ai)
                    .possible()
        };
        let partition = self.partition.as_ref()?;
        let teams = self.teams.as_ref();
        let Some((info, rules)) = me
            .attack_info
            .filter(|_| !q.no_attack_info)
            .and_then(|i| teams.map(|t| (&t.attack_sets[i], &t.rules)))
        else {
            // No additional attack info, so just the closest one.
            return partition.closest(id, position, range, distance, allow);
        };
        // ITER_SORTED_NEAR_TO_FAR: the best effective priority (priority less one per
        // AttackPriorityDistanceModifier of distance, at least 1); ties go to the
        // higher actual priority. A zero priority is never attacked; a container
        // counts its highest-priority rider.
        let mut found = partition.in_range(position, range, distance);
        found.retain(|&(other, _)| other != id);
        found.reverse();
        found.sort_by(|a, b| a.1.total_cmp(&b.1));
        let candidates =
            found
                .into_iter()
                .filter(|&(enemy, _)| allow(enemy))
                .map(|(enemy, squared)| {
                    let target = self.object(enemy).unwrap();
                    let mut priority = info.priority(&self.templates[target.template].name);
                    if priority != 0 {
                        for rider in self.riders(enemy) {
                            if let Some(r) = self.object(rider) {
                                priority =
                                    priority.max(info.priority(&self.templates[r.template].name));
                            }
                        }
                    }
                    (enemy, priority, squared.sqrt())
                });
        choose_by_priority(candidates, rules.attack_priority_distance)
    }
}

/// findClosestEnemy's priority loop over (object, priority, distance), near to far.
fn choose_by_priority(
    candidates: impl Iterator<Item = (u32, i32, f32)>,
    distance_modifier: f32,
) -> Option<u32> {
    let mut best = None;
    let (mut effective, mut actual) = (0, 0);
    for (enemy, priority, distance) in candidates {
        if priority == 0 {
            continue;
        }
        let modified = (priority - (distance / distance_modifier) as i32).max(1);
        if modified > effective || (modified == effective && priority > actual) {
            (effective, actual, best) = (modified, priority, Some(enemy));
        }
    }
    best
}

impl World {
    /// SpawnBehavior::getClosestSlave (non-free-willed spawner) or the contain's
    /// `getClosestRider`: the closest of `candidates` to `to` (2D).
    fn closest_of(&self, candidates: Vec<u32>, to: [f32; 3]) -> Option<u32> {
        candidates
            .into_iter()
            .filter_map(|c| self.object(c).filter(|o| !Self::effectively_dead(o)))
            .map(|o| {
                let (dx, dy) = (o.position[0] - to[0], o.position[1] - to[1]);
                (dx * dx + dy * dy, o.actor.id)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id)
    }
    fn spawn_slaves(&self, o: &Object) -> Option<Vec<u32>> {
        let slot = o
            .modules
            .iter()
            .position(|m| matches!(m, ModuleData::Spawner { data, .. } if !data.free_will))?;
        Some(
            o.spawn_states
                .get(&slot)
                .map(|s| s.members().to_vec())
                .unwrap_or_default(),
        )
    }
    /// `WeaponSet::getAbleToUseWeaponAgainstTarget` for a ground position
    /// (ATTACK_NEW_TARGET, CMD_FROM_PLAYER), with its fallback to the riders of a
    /// container whose passengers may fire.
    fn able_to_attack_position(&self, o: &Object, position: [f32; 3]) -> bool {
        let t = &self.templates[o.template];
        let has_weapon = o
            .weapons(&self.templates)
            .is_some_and(|d| d.lead().range.is_some());
        let ground = self.total_anti_mask(o) & crate::weapon_set::ANTI_GROUND != 0;
        let fixed = t.is_kind_of("IMMOBILE")
            || t.is_kind_of("SPAWNS_ARE_THE_WEAPONS")
            || o.contained_by.is_some();
        let in_range = ground
            && if o.contained_by.is_some() {
                self.passenger_can_attack_position(o.actor.id, position)
            } else {
                self.position_in_range(o.actor.id, position)
            };
        if fixed && has_weapon && !in_range {
            return false;
        }
        if has_weapon {
            return ground;
        }
        self.riders(o.actor.id).into_iter().any(|r| {
            self.passenger_may_fire(r)
                && self.object(r).is_some_and(|r| {
                    self.is_able_to_attack(r) && self.able_to_attack_position(r, position)
                })
        })
    }
    /// CommandXlat's `canObjectForceAttack` (ATTACK_NEW_TARGET_FORCED, CMD_FROM_PLAYER):
    /// whether a Ctrl+click on `victim` (or on the ground at `position`) is a force
    /// attack for this unit. A Stinger Site asks its slave closest to the target, the
    /// Firebase its closest rider.
    /// `getAbleToAttackSpecificObject(ATTACK_NEW_TARGET)` from the player without
    /// force: POSSIBLE or POSSIBLE_AFTER_MOVING (`getCanSelectedObjectsAttack`).
    pub fn can_attack_object(&self, id: u32, target: u32) -> bool {
        match (self.object(id), self.object(target)) {
            (Some(o), Some(t)) => self
                .able_to_attack(o, t, false, CommandSource::Player)
                .possible(),
            _ => false,
        }
    }
    /// `ActionManager::getCanAttackObject(ATTACK_NEW_TARGET, CMD_FROM_PLAYER)`.
    pub fn attack_result(&self, id: u32, target: u32) -> CanAttack {
        match (self.object(id), self.object(target)) {
            (Some(o), Some(t)) if self.is_able_to_attack(o) => {
                self.able_to_attack(o, t, false, CommandSource::Player)
            }
            _ => CanAttack::NotPossible,
        }
    }
    pub fn can_force_attack(&self, id: u32, victim: Option<u32>, position: [f32; 3]) -> bool {
        self.force_attack_result(id, victim, position).possible()
    }
    /// `canObjectForceAttack`'s CanAttackResult: NOT_POSSIBLE only for a unit that
    /// is not able to attack at all; a refused ground shot is INVALID_SHOT
    /// (`getAbleToUseWeaponAgainstTarget`).
    pub fn force_attack_result(
        &self,
        id: u32,
        victim: Option<u32>,
        position: [f32; 3],
    ) -> CanAttack {
        let Some(o) = self.object(id) else {
            return CanAttack::NotPossible;
        };
        if !self.is_able_to_attack(o) {
            return CanAttack::NotPossible;
        }
        let t = &self.templates[o.template];
        let spawns = t.is_kind_of("SPAWNS_ARE_THE_WEAPONS");
        match victim.and_then(|v| self.object(v)) {
            Some(v) => {
                let able = |s: &Object| self.able_to_attack(s, v, true, CommandSource::Player);
                let result = able(o);
                if result.possible() || !spawns {
                    return result;
                }
                if let Some(slaves) = self.spawn_slaves(o) {
                    return self
                        .closest_of(slaves, v.position)
                        .and_then(|s| self.object(s))
                        .map_or(result, able);
                }
                // The Firebase: its closest rider answers unless it cannot at all.
                match self
                    .closest_of(self.riders(id), v.position)
                    .and_then(|r| self.object(r))
                    .map(able)
                {
                    Some(r) if r != CanAttack::NotPossible => r,
                    _ => result,
                }
            }
            None => {
                let mut test = o;
                if t.is_kind_of("IMMOBILE") || spawns {
                    if let Some(slaves) = self.spawn_slaves(o) {
                        if let Some(s) = self
                            .closest_of(slaves, position)
                            .and_then(|s| self.object(s))
                        {
                            test = s;
                        }
                    } else if !self.able_to_attack_position(o, position)
                        && let Some(r) = self
                            .closest_of(self.riders(id), position)
                            .and_then(|r| self.object(r))
                    {
                        test = r;
                    }
                }
                if self.able_to_attack_position(test, position) {
                    CanAttack::Possible
                } else {
                    CanAttack::InvalidShot
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::choose_by_priority;

    #[test]
    fn priority_choice_trades_distance_for_priority() {
        // 29 at 50 beats 27 at 10; 100 units cost one point, so 29 at 250 (27)
        // ties 27 at 10 on effective priority and the higher actual wins.
        assert_eq!(
            choose_by_priority([(1, 27, 10.0), (2, 29, 50.0)].into_iter(), 100.0),
            Some(2)
        );
        assert_eq!(
            choose_by_priority([(1, 27, 10.0), (2, 29, 250.0)].into_iter(), 100.0),
            Some(2)
        );
        assert_eq!(
            choose_by_priority([(1, 27, 10.0), (2, 29, 350.0)].into_iter(), 100.0),
            Some(1)
        );
        // Zero priority is never chosen; far targets keep at least priority 1, and
        // among equals the nearest (first) stays.
        assert_eq!(choose_by_priority([(1, 0, 1.0)].into_iter(), 100.0), None);
        assert_eq!(
            choose_by_priority([(1, 2, 900.0), (2, 2, 950.0)].into_iter(), 100.0),
            Some(1)
        );
    }
}
