//! `ScriptActions::doTeamHuntWithCommandButton` and `CommandButtonHuntUpdate`: a team
//! member keeps scanning for the best target of a script's command button and uses
//! it while its AI is idle. See docs/SCRIPTS.md#command-buttons.
use super::*;
use crate::scripts::Engine;
use crate::special_power::Target;

/// COMMAND_OPTION_NEED_OBJECT_TARGET.
pub(super) const NEED_OBJECT_TARGET: [&str; 3] = [
    "NEED_TARGET_ENEMY_OBJECT",
    "NEED_TARGET_NEUTRAL_OBJECT",
    "NEED_TARGET_ALLY_OBJECT",
];
/// The enter hunts (hijack, car bomb, sabotage).
const ENTER: [&str; 3] = ["HIJACK_VEHICLE", "CONVERT_TO_CARBOMB", "SABOTAGE_BUILDING"];

impl World {
    /// doTeamHuntWithCommandButton: object-target special powers, weapons and enter
    /// buttons; every member with an AI whose command set has the button and that has
    /// a CommandButtonHuntUpdate starts hunting with it.
    pub(super) fn team_hunt_with_button(&mut self, engine: &Engine, team: &str, ability: &str) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let Some(button) = self.retained.command_buttons.get(ability) else {
            return;
        };
        let valid = match button.command.as_str() {
            "SPECIAL_POWER" => {
                button.special_power.is_some()
                    && NEED_OBJECT_TARGET.iter().any(|o| button.has_option(o))
            }
            "SWITCH_WEAPON" | "FIRE_WEAPON" => true,
            kind => ENTER.contains(&kind),
        };
        if !valid {
            return;
        }
        for id in self.team_members(instance) {
            let Some(index) = self.index(id) else {
                continue;
            };
            let o = self.objects[index].as_ref().unwrap();
            if o.ai.is_none() || !self.in_command_set(id, ability) {
                continue;
            }
            let slot = o
                .modules
                .iter()
                .position(|m| matches!(m, ModuleData::CommandButtonHunt { .. }));
            if let Some(slot) = slot {
                self.set_hunt_button(index, slot, ability);
            }
        }
    }
    /// Whether the object's current `CommandSet` holds the button.
    pub(super) fn in_command_set(&self, id: u32, button: &str) -> bool {
        self.command_set_buttons(id)
            .iter()
            .any(|(_, b)| b == button)
    }
    /// `CommandButtonHuntUpdate::setCommandButton`: stop, update once, then wake.
    fn set_hunt_button(&mut self, index: usize, slot: usize, button: &str) {
        let o = self.objects[index].as_mut().unwrap();
        o.hunt_button = Some(button.to_owned());
        let id = o.actor.id;
        let projectile = self.templates[o.template].is_kind_of("PROJECTILE");
        self.command(
            id,
            CommandSource::Ai,
            |ai, view, rng, effects, data, ctx| {
                let ModuleData::AiUpdate {
                    forbid_player_commands,
                    ..
                } = *data
                else {
                    unreachable!()
                };
                ai.idle(
                    view,
                    id,
                    rng,
                    effects,
                    ctx,
                    projectile,
                    forbid_player_commands,
                    CommandSource::Ai,
                )
            },
        );
        self.update_command_button_hunt(index, slot);
        if let Some(h) = self.module_handle(index, slot) {
            self.scheduler.set_wake_delay(h, self.tick, SLEEP_NONE);
        }
    }
    /// `CommandButtonHuntUpdate::update`: a command from a script or the player ends
    /// the hunt.
    pub(super) fn update_command_button_hunt(&mut self, index: usize, slot: usize) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let ModuleData::CommandButtonHunt {
            scan_frames,
            scan_range,
            ..
        } = o.modules[slot]
        else {
            return SLEEP_FOREVER;
        };
        let (Some(ai), Some(name)) = (&o.ai, &o.hunt_button) else {
            return SLEEP_FOREVER;
        };
        let Some(button) = self.retained.command_buttons.get(name).cloned() else {
            return SLEEP_FOREVER;
        };
        if ai.last_source() != Some(CommandSource::Ai) {
            self.objects[index].as_mut().unwrap().hunt_button = None;
            return SLEEP_FOREVER;
        }
        let (id, idle) = (o.actor.id, ai.is_idle());
        match button.command.as_str() {
            "SPECIAL_POWER" => {
                // huntSpecialPower: only while idle and the ability is not running.
                if !idle {
                    return scan_frames;
                }
                let Some(power) = button.special_power.as_deref() else {
                    return SLEEP_FOREVER;
                };
                let Some(ability) = self.ability_slot(id, power) else {
                    if o.modules.iter().any(
                        |m| matches!(m, ModuleData::SpecialAbility { data, .. } if data.power == power),
                    ) {
                        self.boundary(id, "command button hunt: ability kind not ported");
                    }
                    return SLEEP_FOREVER;
                };
                if o.abilities.iter().any(|a| a.slot == ability) {
                    return scan_frames;
                }
                if let Some(victim) = self.scan_hunt_target(index, power, scan_range)
                    && !self.object(id).unwrap().disabled(self.tick)
                {
                    // doCommandButtonAtObject(CMD_FROM_AI): doSpecialPowerAtObject.
                    self.do_special_power(id, power, Target::Object(victim), false);
                }
                scan_frames
            }
            // huntWeapon: hunt while idle, the button's slot locked till the weapon is
            // empty or the attack done.
            "SWITCH_WEAPON" | "FIRE_WEAPON" => {
                if idle {
                    self.hunt_order(id, CommandSource::Ai);
                }
                self.set_weapon_lock(index, button.weapon_slot, false);
                SLEEP_NONE
            }
            // huntEnter: only while idle, enter the first valid victim (aiEnter).
            kind if ENTER.contains(&kind) => {
                if !idle {
                    return scan_frames;
                }
                if let Some(victim) = self.scan_enter_target(index, kind, scan_range) {
                    let o = self.object(id).unwrap();
                    let mobile = self.is_mobile(o);
                    if !o.disabled(self.tick) {
                        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
                            ai.enter_object(
                                view,
                                id,
                                rng,
                                effects,
                                ctx,
                                victim,
                                mobile,
                                CommandSource::Ai,
                            )
                        });
                    }
                }
                scan_frames
            }
            _ => SLEEP_FOREVER,
        }
    }
    /// `CommandButtonHuntUpdate::scanClosestTarget` for an enter button: the nearest
    /// live, not undetected-stealthed enemy (a neutral for a car bomb) within
    /// ScanRange that canHijackVehicle, canSabotageBuilding or
    /// canConvertObjectToCarBomb accepts. A computer player's action is never
    /// shrouded (isObjectShroudedForAction); a human's hunting unit is not checked.
    fn scan_enter_target(&self, index: usize, kind: &str, scan_range: f32) -> Option<u32> {
        let me = self.objects[index].as_ref().unwrap();
        let id = me.actor.id;
        let partition = self.partition.as_ref()?;
        let mut found = partition.in_range(me.position, scan_range, |other| {
            let p = self.object(other)?.position;
            Some((p[0] - me.position[0]).powi(2) + (p[1] - me.position[1]).powi(2))
        });
        found.retain(|&(other, _)| other != id);
        found.reverse();
        found.sort_by(|a, b| a.1.total_cmp(&b.1));
        let relationship = if kind == "CONVERT_TO_CARBOMB" {
            crate::players::Relationship::Neutral
        } else {
            crate::players::Relationship::Enemies
        };
        found.into_iter().map(|(other, _)| other).find(|&other| {
            let o = self.object(other).unwrap();
            let t = &self.templates[o.template];
            let enemies = self.hostile(me, o);
            !Self::effectively_dead(o)
                && self.off_map(o.position) == self.off_map(me.position)
                && !self.stealthed_undetected(other)
                && !self.stealth_garrisoned_for(o, me.actor.player)
                && self.object_relationship(me, o) == relationship
                && match kind {
                    "HIJACK_VEHICLE" => {
                        enemies
                            && t.is_kind_of("VEHICLE")
                            && !t.is_kind_of("AIRCRAFT")
                            && !t.is_kind_of("DRONE")
                            && self.would_like_to_collide_as(me, o, |k| {
                                matches!(k, payload::CrateKind::Hijack)
                            })
                    }
                    "SABOTAGE_BUILDING" => {
                        enemies
                            && self.would_like_to_collide_as(me, o, |k| {
                                matches!(k, payload::CrateKind::Sabotage { .. })
                            })
                    }
                    _ => self.would_like_to_collide_as(me, o, |k| {
                        matches!(k, payload::CrateKind::CarBomb { .. })
                    }),
                }
        })
    }
    /// `ActionManager::canHijackVehicle`, `canConvertObjectToCarBomb` and
    /// `canSabotageBuilding` (`kind` is the button command) for a player's click: the
    /// target is alive and not in the clicker's black shroud; a hijack takes an enemy
    /// ground vehicle (no aircraft or drone) and a sabotage an enemy; then a collide
    /// module of that kind would like to collide with it.
    pub fn can_do_enter_action(&self, id: u32, target: u32, kind: &str) -> bool {
        self.can_do_enter_action_from(id, target, kind, CommandSource::Player)
    }
    /// `ActionManager::canHijackVehicle`.
    pub(super) fn can_hijack_vehicle(&self, id: u32, target: u32, source: CommandSource) -> bool {
        self.can_do_enter_action_from(id, target, "HIJACK_VEHICLE", source)
    }
    fn can_do_enter_action_from(
        &self,
        id: u32,
        target: u32,
        kind: &str,
        source: CommandSource,
    ) -> bool {
        let (Some(me), Some(o)) = (self.object(id), self.object(target)) else {
            return false;
        };
        if Self::effectively_dead(o) || self.shrouded_for_action(id, target, source) {
            return false;
        }
        let t = &self.templates[o.template];
        let enemies = self.hostile(me, o);
        match kind {
            "HIJACK_VEHICLE" => {
                enemies
                    && t.is_kind_of("VEHICLE")
                    && !t.is_kind_of("AIRCRAFT")
                    && !t.is_kind_of("DRONE")
                    && self.would_like_to_collide_as(me, o, |k| {
                        matches!(k, payload::CrateKind::Hijack)
                    })
            }
            "SABOTAGE_BUILDING" => {
                enemies
                    && self.would_like_to_collide_as(me, o, |k| {
                        matches!(k, payload::CrateKind::Sabotage { .. })
                    })
            }
            "CONVERT_TO_CARBOMB" => self.would_like_to_collide_as(me, o, |k| {
                matches!(k, payload::CrateKind::CarBomb { .. })
            }),
            _ => false,
        }
    }
    /// A collide module of the kind that would like to collide with `other`.
    fn would_like_to_collide_as(
        &self,
        me: &Object,
        other: &Object,
        kind: impl Fn(&payload::CrateKind) -> bool,
    ) -> bool {
        me.modules.iter().any(|m| match m {
            ModuleData::Crate { data, .. } => kind(&data.kind) && self.crate_valid(me, data, other),
            _ => false,
        })
    }
    /// `CommandButtonHuntUpdate::scanClosestTarget` for an object-target special power:
    /// live, not undetected-stealthed enemies (any owner but its own and allies' for a
    /// building capture) within ScanRange, near to far, that canDoSpecialPowerAtObject
    /// accepts, weighed like findClosestEnemy's priorities (ScanRange less the distance
    /// without attack info). The original's near-mine check for charges is unreachable.
    fn scan_hunt_target(&self, index: usize, power: &str, scan_range: f32) -> Option<u32> {
        let me = self.objects[index].as_ref().unwrap();
        let id = me.actor.id;
        // getPercentReady() < 1 fails every target (checkSourceRequirements).
        if !self.special_power_status(id, power).is_some_and(|s| s.0) {
            return None;
        }
        let kind = self.power_kind(power);
        let capture = kind == "SPECIAL_INFANTRY_CAPTURE_BUILDING";
        let vehicle_hack = kind == "SPECIAL_BLACKLOTUS_DISABLE_VEHICLE_HACK";
        let partition = self.partition.as_ref()?;
        let mut found = partition.in_range(me.position, scan_range, |other| {
            let p = self.object(other)?.position;
            Some((p[0] - me.position[0]).powi(2) + (p[1] - me.position[1]).powi(2))
        });
        found.retain(|&(other, _)| other != id);
        found.reverse();
        found.sort_by(|a, b| a.1.total_cmp(&b.1));
        let teams = self.teams.as_ref();
        let info = me
            .attack_info
            .and_then(|i| teams.map(|t| &t.attack_sets[i]));
        let distance_modifier = teams.map_or(1.0, |t| t.rules.attack_priority_distance);
        let radius = |template: usize| ability::bounding_circle(self.retained.geometries[template]);
        let (mut best, mut effective, mut actual) = (None, 0, 0);
        for (other, _) in found {
            let o = self.object(other).unwrap();
            if Self::effectively_dead(o)
                || self.stealthed_undetected(other)
                || self.stealth_garrisoned_for(o, me.actor.player)
                || (!capture && !self.hostile(me, o))
                || (vehicle_hack && o.disabled(self.tick))
                || (capture && o.actor.player == me.actor.player)
                || !self.can_do_ability_at(id, power, other)
            {
                continue;
            }
            let center = rgenerals_compat::numeric::hypot(
                o.position[0] - me.position[0],
                o.position[1] - me.position[1],
            );
            let dist = (center - radius(me.template) - radius(o.template)).max(0.0);
            let current = match info {
                Some(info) => info.priority(&self.templates[o.template].name),
                None => (scan_range - dist) as i32,
            };
            if current == 0 {
                continue; // don't attack 0 priority targets
            }
            let modified = (current - (dist / distance_modifier) as i32).max(1);
            if modified > effective || (modified == effective && current > actual) {
                (best, effective, actual) = (Some(other), modified, current);
            }
        }
        best
    }
}
