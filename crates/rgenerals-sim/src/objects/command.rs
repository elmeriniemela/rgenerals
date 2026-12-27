//! Command buttons scripts press: `ScriptActions::doTeamUseCommandButtonAbility` ->
//! `AIGroup::groupDoCommandButton` -> `Object::doCommandButton`, and
//! `doSetWarehouseValue`. See docs/SCRIPTS.md#command-buttons.
use super::*;
use crate::command::{Availability, Button};
use crate::scripts::Engine;

/// ScriptActions' REALLY_FAR (100000 * MAP_XY_FACTOR).
const REALLY_FAR: f32 = 100_000.0 * 10.0;
/// canDoSpecialPowerAtLocation's powers that may not land in water.
const PARADROPS: &[&str] = &[
    "SPECIAL_PARADROP_AMERICA",
    "INFA_SPECIAL_PARADROP_AMERICA",
    "SPECIAL_CRATE_DROP",
    "SPECIAL_TANK_PARADROP",
];
/// canDoSpecialPowerAtLocation's "damaging" powers, kept out of shrouded areas.
const DAMAGING: &[&str] = &[
    "SPECIAL_DAISY_CUTTER",
    "AIRF_SPECIAL_DAISY_CUTTER",
    "SPECIAL_PARADROP_AMERICA",
    "SPECIAL_TANK_PARADROP",
    "INFA_SPECIAL_PARADROP_AMERICA",
    "SPECIAL_CARPET_BOMB",
    "SPECIAL_CHINA_CARPET_BOMB",
    "SPECIAL_LEAFLET_DROP",
    "EARLY_SPECIAL_LEAFLET_DROP",
    "EARLY_SPECIAL_CHINA_CARPET_BOMB",
    "AIRF_SPECIAL_CARPET_BOMB",
    "SUPR_SPECIAL_CRUISE_MISSILE",
    "SPECIAL_CLUSTER_MINES",
    "NUKE_SPECIAL_CLUSTER_MINES",
    "SPECIAL_EMP_PULSE",
    "SPECIAL_CRATE_DROP",
    "SPECIAL_NAPALM_STRIKE",
    "SPECIAL_BLACK_MARKET_NUKE",
    "SPECIAL_ANTHRAX_BOMB",
    "SPECIAL_TERROR_CELL",
    "SPECIAL_AMBUSH",
    "SPECIAL_NEUTRON_MISSILE",
    "NUKE_SPECIAL_NEUTRON_MISSILE",
    "SUPW_SPECIAL_NEUTRON_MISSILE",
    "SPECIAL_SCUD_STORM",
    "SPECIAL_A10_THUNDERBOLT_STRIKE",
    "AIRF_SPECIAL_A10_THUNDERBOLT_STRIKE",
    "SPECIAL_SPECTRE_GUNSHIP",
    "AIRF_SPECIAL_SPECTRE_GUNSHIP",
    "SPECIAL_REPAIR_VEHICLES",
    "EARLY_SPECIAL_REPAIR_VEHICLES",
    "SPECIAL_GPS_SCRAMBLER",
    "SLTH_SPECIAL_GPS_SCRAMBLER",
    "SPECIAL_ARTILLERY_BARRAGE",
    "SPECIAL_FRENZY",
    "EARLY_SPECIAL_FRENZY",
    "SPECIAL_PARTICLE_UPLINK_CANNON",
    "SUPW_SPECIAL_PARTICLE_UPLINK_CANNON",
    "LAZR_SPECIAL_PARTICLE_UPLINK_CANNON",
    "SPECIAL_CLEANUP_AREA",
    "SPECIAL_SNEAK_ATTACK",
    "SPECIAL_BATTLESHIP_BOMBARDMENT",
];
/// canDoSpecialPowerAtLocation's powers usable anywhere on the map.
const ANYWHERE: &[&str] = &[
    "SPECIAL_SPY_SATELLITE",
    "SPECIAL_RADAR_VAN_SCAN",
    "SPECIAL_SPY_DRONE",
    "SPECIAL_HELIX_NAPALM_BOMB",
];

impl World {
    /// Prepare the stock `CommandButton` definitions once, before simulation.
    pub fn enable_command_buttons(
        &mut self,
        buttons: Vec<Button>,
        sets: crate::command::Sets,
    ) -> Result<(), String> {
        if self.tick != 0 || !self.retained.command_buttons.is_empty() {
            return Err("command buttons must be prepared once before simulation".into());
        }
        let mut identity = Crc::default();
        identity.update(&self.config_crc.to_le_bytes());
        identity.update(b"command-buttons-v1");
        identity.update(&serde_json::to_vec(&buttons).map_err(|e| e.to_string())?);
        identity.update(&serde_json::to_vec(&sets).map_err(|e| e.to_string())?);
        self.config_crc = identity.value();
        self.retained.command_sets = Arc::new(sets);
        self.retained.command_buttons =
            Arc::new(buttons.into_iter().map(|b| (b.name.clone(), b)).collect());
        Ok(())
    }
    /// The stock buttons, by name (`ControlBar::findCommandButton`).
    pub fn command_button(&self, name: &str) -> Option<&Button> {
        self.retained.command_buttons.get(name)
    }
    /// `ControlBar::getCommandAvailability` for the ported button kinds; the others are
    /// restricted until their systems exist.
    pub fn command_availability(&self, id: u32, button: &Button) -> Availability {
        self.availability(id, button, false)
    }
    /// `getCommandAvailability` with `forceDisabledEvaluation`: a disabled object's
    /// buttons are evaluated in full only to learn whether they are hidden.
    fn availability(&self, id: u32, button: &Button, force: bool) -> Availability {
        let Some(o) = self.object(id) else {
            return Availability::Hidden;
        };
        // A script-disabled, script-unpowered or unmanned object offers nothing.
        if o.script_status.disabled || o.script_status.unpowered || o.unmanned {
            return Availability::Hidden;
        }
        let player = o.actor.player;
        let queue = self.production.as_ref().and_then(|p| p.queues.get(&id));
        let moving = o
            .ai()
            .and_then(|ai| ai.motion())
            .is_some_and(|m| m.is_moving());
        if button.has_option("MUST_BE_STOPPED") && moving {
            return Availability::Restricted;
        }
        let exempt = matches!(
            button.command.as_str(),
            "SELL"
                | "EVACUATE"
                | "EXIT_CONTAINER"
                | "BEACON_DELETE"
                | "SET_RALLY_POINT"
                | "STOP"
                | "SWITCH_WEAPON"
        );
        // Any disabled type grays the button out (IGNORES_UNDERPOWERED forgives being
        // only underpowered), unless the full evaluation would hide it.
        let now = self.tick;
        let others = o.held
            || {
                let mut types = o.disabled_types(now);
                types.underpowered = false;
                types != Default::default()
            }
            || o.freefall_disabled
            || o.default_disabled
            || o.default_disabled_until > now;
        let disabled = others || (o.underpowered && !button.has_option("IGNORES_UNDERPOWERED"));
        if disabled && !force && !exempt {
            if self.availability(id, button, true) == Availability::Hidden {
                return Availability::Hidden;
            }
            return Availability::Restricted;
        }
        let upgrades = self.upgrades_of(player);
        if button.has_option("NEED_UPGRADE")
            && let Some(upgrade) = &button.upgrade
            && !upgrades.is_some_and(|u| u.completed.contains(upgrade))
            && !o.object_upgrades.contains(upgrade)
        {
            return Availability::Restricted;
        }
        if button.has_option("NOT_QUEUEABLE") && queue.is_some_and(|q| !q.entries.is_empty()) {
            return Availability::Restricted;
        }
        let spec = self
            .production
            .as_ref()
            .and_then(|p| p.specs[o.template].as_ref());
        let maxed = queue
            .zip(spec)
            .is_some_and(|(q, s)| q.entries.len() >= s.max_queue as usize);
        let money = self
            .construction
            .as_ref()
            .and_then(|c| c.report.players.get(&player))
            .map_or(0, |p| p.money);
        let thing = button
            .object
            .as_deref()
            .and_then(|n| self.templates.iter().position(|t| t.name == n));
        match button.command.as_str() {
            "DOZER_CONSTRUCT" | "UNIT_BUILD" => {
                let (Some(thing), Some(c)) = (thing, &self.construction) else {
                    return Availability::Hidden;
                };
                let spec = &c.specs[thing];
                let owner = self.object(id).map_or(0, |o| o.actor.player);
                if !self.can_build_status(owner, thing) {
                    return Availability::Hidden;
                }
                let busy = button.command == "DOZER_CONSTRUCT" && self.build_task_pending(id);
                if busy
                    || (button.command == "UNIT_BUILD" && maxed)
                    || !self.prerequisites_met(player, thing)
                    || !self.can_build_more_of_type(player, thing)
                    || spec.cost as u32 > money
                {
                    return Availability::Restricted;
                }
                Availability::Ready
            }
            "PLAYER_UPGRADE" | "OBJECT_UPGRADE" => {
                let Some(name) = &button.upgrade else {
                    return Availability::Hidden;
                };
                let Some(template) = self.retained.upgrades.get(name) else {
                    return Availability::Hidden;
                };
                if maxed {
                    return Availability::Restricted;
                }
                let player_upgrade = button.command == "PLAYER_UPGRADE";
                let done = if player_upgrade {
                    upgrades.is_some_and(|u| {
                        u.completed.contains(name) || u.in_production.contains(name)
                    })
                } else {
                    o.object_upgrades.contains(name)
                        || queue.is_some_and(|q| {
                            q.entries.iter().any(|e| e.upgrade.as_deref() == Some(name))
                        })
                        || !self.affected_by_upgrade(id, name)
                };
                if done {
                    return Availability::Done;
                }
                if (money as i64) < i64::from(template.cost)
                    || button.sciences.iter().any(|s| !self.has_science(player, s))
                {
                    return Availability::Restricted;
                }
                Availability::Ready
            }
            "SELL" if o.script_status.unsellable => Availability::Hidden,
            "SELL" if o.subdued => Availability::Restricted,
            "SELL"
            | "ATTACK_MOVE"
            | "GUARD"
            | "GUARD_WITHOUT_PURSUIT"
            | "GUARD_FLYING_UNITS_ONLY"
            | "SET_RALLY_POINT" => Availability::Ready,
            "HACK_INTERNET" => {
                if self.hacking(id) {
                    Availability::Restricted
                } else {
                    Availability::Ready
                }
            }
            "COMBATDROP" => {
                if self.riders(id).iter().any(|&r| self.can_rappel(r)) {
                    Availability::Ready
                } else {
                    Availability::Restricted
                }
            }
            // The dock must be present and open.
            "EXECUTE_RAILED_TRANSPORT" => {
                if self
                    .hub
                    .borrow()
                    .docks
                    .get(&id)
                    .is_some_and(|d| d.is_open())
                {
                    Availability::Ready
                } else {
                    Availability::Restricted
                }
            }
            "EVACUATE" => {
                if self.riders(id).is_empty() || o.subdued {
                    Availability::Restricted
                } else {
                    Availability::Ready
                }
            }
            // A shortcut is evaluated on findMostReadyShortcutSpecialPowerOfType's object.
            "SPECIAL_POWER"
            | "SPECIAL_POWER_FROM_SHORTCUT"
            | "SPECIAL_POWER_CONSTRUCT"
            | "SPECIAL_POWER_CONSTRUCT_FROM_SHORTCUT" => {
                let Some(power) = &button.special_power else {
                    return Availability::Hidden;
                };
                if self.special_power_locked(player, power) {
                    return Availability::Hidden;
                }
                // CHECK_LIKE: the chosen plan shows checked.
                let option = [(1, "OPTION_ONE"), (2, "OPTION_TWO"), (3, "OPTION_THREE")]
                    .into_iter()
                    .find(|(_, name)| button.has_option(name));
                if let (Some((plan, _)), Some(desired)) = (option, self.battle_plan_desired(id))
                    && plan == desired
                {
                    return Availability::Done;
                }
                match self.special_power_status(id, power) {
                    None => Availability::Hidden,
                    Some((false, _)) => Availability::NotReady,
                    Some((true, _))
                        if self.power_in_use(
                            id,
                            power,
                            button.has_option("CONTEXTMODE_COMMAND"),
                        ) =>
                    {
                        Availability::Restricted
                    }
                    Some((true, _)) => Availability::Ready,
                }
            }
            // The weapon in the button's slot: SWITCH_WEAPON shows active while it is
            // current; FIRE_WEAPON needs an AI and a weapon ready to fire.
            // A mine-clearing button without the mine-clearing weapon set is
            // available: the press switches sets.
            "SWITCH_WEAPON" | "FIRE_WEAPON" => {
                let exists = o
                    .weapons(&self.templates)
                    .is_some_and(|d| d.slot(button.weapon_slot).is_some());
                let switches = button.has_option("USES_MINE_CLEARING_WEAPONSET")
                    && o.weapon_set_flags
                        & (1 << crate::weapon_set::WEAPONSET_MINE_CLEARING_DETAIL)
                        == 0;
                if !exists && switches && o.ai.is_some() {
                    Availability::Ready
                } else if !exists || (button.command == "FIRE_WEAPON" && o.ai.is_none()) {
                    Availability::Restricted
                } else if button.command == "SWITCH_WEAPON"
                    && o.current_slot.get() == button.weapon_slot
                {
                    Availability::Done
                } else if button.command == "FIRE_WEAPON"
                    && self.weapon_clock(id, button.weapon_slot).is_some()
                {
                    Availability::NotReady
                } else {
                    Availability::Ready
                }
            }
            // CHECK_LIKE: checked while overcharging.
            "TOGGLE_OVERCHARGE" => {
                if o.overcharge {
                    Availability::Done
                } else {
                    Availability::Ready
                }
            }
            // The rider portraits need riders (and the MSG_EXIT path, not ported).
            "EXIT_CONTAINER" => Availability::Hidden,
            // Command_StrategyCenter_Stop (OPTION_ONE) stops only a bombardment (plan 1).
            "STOP"
                if button.has_option("OPTION_ONE")
                    && self.active_battle_plan(id).is_some_and(|plan| plan != 1) =>
            {
                Availability::Restricted
            }
            // The other kinds (hijack, car bomb, sabotage, select all of a type, the
            // beacon, combat drop's peers) are always available.
            _ => Availability::Ready,
        }
    }
    /// The inverse build-up clock `getCommandAvailability` draws on a not-ready
    /// button, in whole percent: a recharging special power's `getPercentReady`, or a
    /// FIRE_WEAPON weapon's `getPercentReadyToFire` while it reloads its clip (none
    /// merely between shots).
    pub fn command_clock(&self, id: u32, button: &Button) -> Option<f32> {
        // A disabled object's hidden-test evaluation draws the clock too, so a
        // grayed-out, paused superweapon still shows it.
        if self.availability(id, button, true) != Availability::NotReady {
            return None;
        }
        let fraction = match button.command.as_str() {
            "FIRE_WEAPON" => self.weapon_clock(id, button.weapon_slot)??,
            _ => {
                self.special_power_status(id, button.special_power.as_deref()?)?
                    .1
            }
        };
        Some((fraction * 100.0).trunc())
    }
    /// FIRE_WEAPON's not-ready test: a weapon with a clip reload time that is not
    /// READY_TO_FIRE, or whose next shot is this frame or was the last
    /// (`getPossibleNextShotFrame`, the button-flicker guards). `Some(Some(fraction))`
    /// while RELOADING_CLIP (`getPercentReadyToFire`), `Some(None)` otherwise.
    fn weapon_clock(&self, id: u32, slot: usize) -> Option<Option<f32>> {
        let o = self.object(id)?;
        let w = o.weapons(&self.templates)?.weapon(slot)?;
        if w.reload_frames == 0 {
            return None;
        }
        let (ready_at, reloading, last_shot, pre_attack) = match slot {
            0 => (
                o.actor.ready_at,
                o.reloading,
                o.last_shot,
                o.pre_attack_until,
            ),
            _ => {
                let s = o.slots[slot - 1];
                (s.ready_at, s.reloading, s.last_shot, s.pre_attack_until)
            }
        };
        let now = self.tick;
        let ready = now >= pre_attack && now >= ready_at;
        if ready && ready_at != now && ready_at.wrapping_add(1) != now {
            return None;
        }
        if now < pre_attack || now >= ready_at || !reloading {
            return Some(None);
        }
        // m_whenLastReloadStarted is the frame of the shot that emptied the clip.
        let started = last_shot.unwrap_or(now).min(now);
        let total = ready_at - started;
        Some(Some(if total == 0 {
            1.0
        } else {
            (now - started) as f32 / total as f32
        }))
    }
    /// The money a button spends (`calcCostToBuild`, `calcCostToBuild` of the upgrade).
    pub fn command_cost(&self, player: u32, button: &Button) -> Option<i32> {
        if let Some(upgrade) = &button.upgrade {
            return self.retained.upgrades.get(upgrade).map(|t| t.cost);
        }
        let thing = self
            .templates
            .iter()
            .position(|t| Some(t.name.as_str()) == button.object.as_deref())?;
        self.construction.as_ref()?;
        Some(self.build_cost(player, thing) as i32)
    }
    /// `ThingTemplate::calcCostToBuild` of a template for `player`.
    pub fn build_cost_of(&self, player: u32, template: usize) -> i32 {
        if self.construction.is_none() {
            return 0;
        }
        self.build_cost(player, template) as i32
    }
    /// The object's geometry height (`GeometryInfo::getMaxHeightAbovePosition`).
    pub fn object_height(&self, id: u32) -> Option<f32> {
        let o = self.object(id)?;
        Some(self.construction.as_ref()?.specs[o.template].height)
    }
    /// isLocationLegalToBuild for the placement preview: what `construct` will accept.
    pub fn placement_legal(&self, builder: u32, unit: &str, p: [f32; 3], angle: f32) -> bool {
        self.placement_refusal(builder, unit, p, angle).is_none()
    }
    /// PlaceEventTranslator's isLocationLegalToBuild on release, as
    /// `InGameUI::displayCantBuildMessage` names its LegalBuildCode; None when legal.
    pub fn placement_refusal(
        &self,
        builder: u32,
        unit: &str,
        p: [f32; 3],
        angle: f32,
    ) -> Option<&'static str> {
        const THERE: &str = "GUI:CantBuildThere";
        let Some(o) = self.object(builder) else {
            return Some(THERE);
        };
        let Some(template) = self.templates.iter().position(|t| t.name == unit) else {
            return Some(THERE);
        };
        if self.construction.is_none() {
            return Some(THERE);
        }
        let error = self
            .shroud_revealed(o.actor.player, p)
            .and_then(|_| self.legal_build(o.actor.player, Some(builder), template, p, angle))
            .err()?;
        Some(match error.trim_start_matches("construction: ") {
            "restricted terrain" | "too close to map edge" => "GUI:CantBuildRestrictedTerrain",
            "not flat enough" => "GUI:CantBuildNotFlatEnough",
            "objects in the way" | "structure bib overlap" | "factory exit overlap" => {
                "GUI:CantBuildObjectsInTheWay"
            }
            "too close to supplies" => "GUI:CantBuildTooCloseToSupplies",
            "no clear path" | "no ground mover" => "GUI:CantBuildNoClearPath",
            "shroud" => "GUI:CantBuildShroud",
            _ => THERE,
        })
    }
    /// The placement ghost's legality (`InGameUI` with IGNORE_STEALTHED): an unseen
    /// stealthed enemy does not turn it red. Placing there still fails, without
    /// telling why (FAIL_STEALTHED_WITHOUT_FEEDBACK). An illegal spot also names the
    /// object the original highlights with a red bib and the bib's extra width.
    pub fn placement_preview(
        &self,
        builder: u32,
        unit: &str,
        p: [f32; 3],
        angle: f32,
    ) -> (bool, Option<(u32, f32)>) {
        let Some(o) = self.object(builder) else {
            return (false, None);
        };
        let Some(template) = self.templates.iter().position(|t| t.name == unit) else {
            return (false, None);
        };
        let mut bib = None;
        let legal = self.construction.is_some()
            && self
                .shroud_revealed(o.actor.player, p)
                .and_then(|_| {
                    self.legal_build_ignoring(
                        o.actor.player,
                        Some(builder),
                        template,
                        p,
                        angle,
                        true,
                        &mut bib,
                    )
                })
                .is_ok();
        (legal, bib)
    }
    /// `W3DTerrainVisual::addFactionBib` (an object, its geometry and transform) or
    /// `addFactionBibDrawable` (a template placed at `at`, its template geometry): the
    /// footprint's corners grown by FactoryExtraBibWidth plus `extra`, the front edge
    /// also by FactoryExitWidth (a non-box uses its major radius both ways), through
    /// the transform.
    pub fn bib_corners(
        &self,
        of: Result<u32, (&str, [f32; 3], f32)>,
        extra: f32,
    ) -> Option<[[f32; 3]; 4]> {
        let c = self.construction.as_ref()?;
        let (template, geometry, m) = match of {
            Ok(id) => {
                let o = self.object(id)?;
                let e = self.partition.as_ref()?.entry(id)?;
                (o.template, e.geometry, self.object_transform(id)?)
            }
            Err((unit, at, angle)) => {
                let template = self.templates.iter().position(|t| t.name == unit)?;
                let mut m = crate::matrix::IDENTITY;
                let (s, co) = (
                    rgenerals_compat::numeric::sin(angle),
                    rgenerals_compat::numeric::cos(angle),
                );
                m.0[0] = [co, -s, 0.0, at[0]];
                m.0[1] = [s, co, 0.0, at[1]];
                m.0[2] = [0.0, 0.0, 1.0, at[2]];
                (template, c.specs[template].geometry, m)
            }
        };
        let spec = &c.specs[template];
        Some(bib_quad(
            geometry,
            spec.exit_width,
            spec.bib_width + extra,
            &m,
        ))
    }
    /// `BuildAssistant::canMakeUnit` without side effects, in its order: the player's
    /// count limit, prerequisites, then `canQueueCreateUnit`'s queue room and runway
    /// parking for a producer, then money.
    pub fn can_make_unit(&self, builder: u32, unit: &str) -> crate::command::CanMake {
        use crate::command::CanMake;
        let (Some(o), Some(c)) = (self.object(builder), &self.construction) else {
            return CanMake::NoPrereq;
        };
        let Some(template) = self.templates.iter().position(|t| t.name == unit) else {
            return CanMake::NoPrereq;
        };
        let player = o.actor.player;
        if !self.can_build_more_of_type(player, template) {
            return CanMake::MaxedOutForPlayer;
        }
        if !self.can_build_status(player, template) || !self.prerequisites_met(player, template) {
            return CanMake::NoPrereq;
        }
        if let Some(spec) = self
            .production
            .as_ref()
            .and_then(|p| p.specs[o.template].as_ref())
        {
            let queue = &self.production.as_ref().unwrap().queues;
            if queue
                .get(&builder)
                .is_some_and(|q| q.entries.len() >= spec.max_queue as usize)
            {
                return CanMake::QueueFull;
            }
            let parking = matches!(spec.exit, crate::production::Exit::Parking(_));
            let helipad = self.templates[template].is_kind_of("PRODUCED_AT_HELIPAD");
            let free = self
                .production
                .as_ref()
                .unwrap()
                .parking
                .get(&builder)
                .is_none_or(|p| p.spaces.iter().any(|s| s.0 == 0 && !s.1));
            if parking && !helipad && !free {
                return CanMake::ParkingPlacesFull;
            }
        }
        let money = c.report.players.get(&player).map_or(0, |p| p.money);
        if self.build_cost(player, template) > money {
            return CanMake::NoMoney;
        }
        CanMake::Ok
    }
    /// `ProductionPrerequisite::getRequiresList`'s input: each `Object` prerequisite
    /// line (an OR group of template names) the player owns no complete, living object
    /// of, and the number of `Science` prerequisites it lacks.
    pub fn missing_prerequisites(&self, player: u32, unit: &str) -> (Vec<Vec<String>>, usize) {
        let (Some(c), Some(template)) = (
            &self.construction,
            self.templates.iter().position(|t| t.name == unit),
        ) else {
            return (vec![], 0);
        };
        let spec = &c.specs[template];
        let owned = |group: &[String]| {
            self.objects().any(|o| {
                o.actor.player == player
                    && o.actor.health > 0.0
                    && group.contains(&self.templates[o.template].name)
                    && c.report
                        .sites
                        .get(&o.actor.id)
                        .is_none_or(|s| !s.under_construction)
            })
        };
        let groups = spec
            .prerequisites
            .iter()
            .filter(|g| !owned(g))
            .cloned()
            .collect();
        let sciences = spec
            .sciences
            .iter()
            .filter(|s| !self.has_science(player, s))
            .count();
        (groups, sciences)
    }
    /// BuildAssistant::canMakeUnit's money test: CANMAKE_NO_MONEY when the player has
    /// less than the build cost.
    pub fn can_afford_build(&self, player: u32, unit: &str) -> bool {
        let Some(c) = &self.construction else {
            return false;
        };
        let Some(template) = self.templates.iter().position(|t| t.name == unit) else {
            return false;
        };
        let money = c.report.players.get(&player).map_or(0, |p| p.money);
        c.specs[template].cost as u32 <= money
    }
    /// doTeamUseCommandButtonAbility: every member of the team presses the button.
    pub(super) fn team_use_command_button(&mut self, engine: &Engine, team: &str, ability: &str) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let Some(button) = self.retained.command_buttons.get(ability).cloned() else {
            return;
        };
        for id in self.team_group(instance) {
            self.do_command_button(id, &button);
        }
    }
    /// doTeamUseCommandButtonOnNearestObjectType: the team's source of the button
    /// The team's AI group, the button, its source (getSpecialPowerSourceObject, else
    /// getCommandButtonSourceObject) and the group's center, as each
    /// TEAM_ALL_USE_COMMANDBUTTON action starts.
    fn team_button_source(
        &self,
        engine: &Engine,
        team: &str,
        ability: &str,
    ) -> Option<(Vec<u32>, Button, u32, [f32; 3])> {
        let instance = self.script_team(engine, team)?;
        let group = self.team_group(instance);
        let button = self.retained.command_buttons.get(ability).cloned()?;
        let source = group
            .iter()
            .copied()
            .find(|&id| match &button.special_power {
                Some(power) => self
                    .object(id)
                    .is_some_and(|o| o.special_powers.iter().any(|t| &t.power == power)),
                None => self.command_set_has_kind(id, &button.command),
            })?;
        let center = self.group_center(&group)?;
        Some((group, button, source, center))
    }
    /// doTeamUseCommandButtonOnNamed: every member presses the button at the named
    /// unit when the source may use it there.
    pub(super) fn team_all_use_command_button_on_named(
        &mut self,
        engine: &Engine,
        team: &str,
        ability: &str,
        unit: &str,
    ) {
        let Some((group, button, source, _)) = self.team_button_source(engine, team, ability)
        else {
            return;
        };
        let Some(target) = self.unit_named(unit).map(|o| o.actor.id) else {
            return;
        };
        if self.command_button_valid_on(source, &button, target) {
            for id in group {
                self.do_command_button_at_object(id, &button, target);
            }
        }
    }
    /// doTeamUseCommandButtonOnNearestEnemy / ...GarrisonedBuilding / ...Kindof /
    /// ...Building / ...BuildingClass: the enemy nearest the team's center (2D) that
    /// the button may target, on the source's side of the map edge, optionally a
    /// STRUCTURE, a garrisonable one (PartitionFilterGarrisonable) or of a KindOf.
    pub(super) fn team_use_command_button_on_nearest_enemy(
        &mut self,
        engine: &Engine,
        team: &str,
        ability: &str,
        filter: &crate::scripts::EnemyFilter,
    ) {
        let Some((group, button, source, center)) = self.team_button_source(engine, team, ability)
        else {
            return;
        };
        let player = self.object(source).unwrap().actor.player;
        let Some(partition) = self.partition.as_ref() else {
            return;
        };
        let distance = |id: u32| {
            let p = self.object(id)?.position;
            Some((p[0] - center[0]).powi(2) + (p[1] - center[1]).powi(2))
        };
        let found = partition.closest(0, center, REALLY_FAR, distance, |id| {
            let (Some(o), Some(s)) = (self.object(id), self.object(source)) else {
                return false;
            };
            let t = &self.templates[o.template];
            // PartitionFilterPlayerAffiliation(ALLOW_ENEMIES): one's own pass too.
            (o.actor.player == player
                || self.player_object_relationship(player, o)
                    == crate::players::Relationship::Enemies)
                && (!filter.structure || t.is_kind_of("STRUCTURE"))
                && (!filter.garrisonable || self.garrisonable(id))
                && filter.kind.as_ref().is_none_or(|k| t.is_kind_of(k))
                && self.command_button_valid_on(source, &button, id)
                && self.off_map(o.position) == self.off_map(s.position)
        });
        let Some(target) = found else { return };
        for id in group {
            self.do_command_button_at_object(id, &button, target);
        }
    }
    /// doSkirmishCommandButtonOnMostValuable: the enemy within `range` (2D) of the
    /// team's center the button may target with the highest BuildCost (the stable
    /// ITER_SORTED_EXPENSIVE_TO_CHEAP keeps the first of equals); every member presses
    /// the button at it. The all-members parameter is unused, as in the original.
    pub(super) fn skirmish_command_button_on_most_valuable(
        &mut self,
        engine: &Engine,
        team: &str,
        ability: &str,
        range: f32,
    ) {
        let Some((group, button, source, center)) = self.team_button_source(engine, team, ability)
        else {
            return;
        };
        let s = self.object(source).unwrap();
        let (player, side) = (s.actor.player, self.off_map(s.position));
        let costs = &self.construction.as_ref().unwrap().specs;
        let mut best: Option<(u32, i64)> = None;
        for o in self.objects() {
            let (dx, dy) = (o.position[0] - center[0], o.position[1] - center[1]);
            if dx * dx + dy * dy <= range * range
                && (o.actor.player == player
                    || self.player_object_relationship(player, o)
                        == crate::players::Relationship::Enemies)
                && self.off_map(o.position) == side
                && self.command_button_valid_on(source, &button, o.actor.id)
            {
                let cost = i64::from(costs[o.template].cost);
                if best.is_none_or(|(_, c)| cost > c) {
                    best = Some((o.actor.id, cost));
                }
            }
        }
        let Some((target, _)) = best else { return };
        for id in group {
            self.do_command_button_at_object(id, &button, target);
        }
    }
    /// picks the enemy, neutral or own object of the type (a template, else each type
    /// of an object list) nearest the team's center that the button may target, and
    /// every member presses the button at it.
    pub(super) fn team_use_command_button_on_nearest_type(
        &mut self,
        engine: &Engine,
        team: &str,
        ability: &str,
        object_type: &str,
    ) {
        let Some((group, button, source, center)) = self.team_button_source(engine, team, ability)
        else {
            return;
        };
        let player = self.object(source).unwrap().actor.player;
        let template = self.templates.iter().any(|t| t.name == object_type);
        let types = if template {
            vec![object_type.to_owned()]
        } else {
            engine.types(object_type)
        };
        // Each type's closest object FROM_CENTER_2D within REALLY_FAR; a nearer type's
        // replaces it.
        let mut best: Option<(u32, f32)> = None;
        for name in types {
            let Some(wanted) = self.template_index(&name) else {
                continue;
            };
            let Some(partition) = self.partition.as_ref() else {
                return;
            };
            let distance = |id: u32| {
                let p = self.object(id)?.position;
                Some((p[0] - center[0]).powi(2) + (p[1] - center[1]).powi(2))
            };
            let found = partition.closest(0, center, REALLY_FAR, distance, |id| {
                let (Some(o), Some(s)) = (self.object(id), self.object(source)) else {
                    return false;
                };
                // PartitionFilterPlayerAffiliation(ALLOW_ENEMIES | ALLOW_NEUTRAL): any
                // owner but an ally other than the player itself.
                (o.actor.player == player
                    || self.player_object_relationship(player, o)
                        != crate::players::Relationship::Allies)
                    && self.equivalent(o.template, wanted)
                    && self.command_button_valid_on(source, &button, id)
                    && self.off_map(o.position) == self.off_map(s.position)
            });
            if let Some(id) = found {
                let d = distance(id).unwrap();
                if best.is_none_or(|(_, b)| d < b) {
                    best = Some((id, d));
                }
            }
        }
        // With no target the stock buttons' special powers do nothing (OCLSpecialPower
        // and SpecialAbility::doSpecialPowerAtObject return on a null object).
        let Some((target, _)) = best else { return };
        for id in group {
            self.do_command_button_at_object(id, &button, target);
        }
    }
    /// doNamedUseCommandButtonAbility: each button of the unit's command set with the
    /// name, pressed.
    pub(super) fn named_use_command_button(&mut self, unit: &str, ability: &str) {
        let Some(o) = self.unit_named(unit) else {
            return;
        };
        let id = o.actor.id;
        let count = self
            .command_set_buttons(id)
            .iter()
            .filter(|(_, b)| b == ability)
            .count();
        let Some(button) = self.retained.command_buttons.get(ability).cloned() else {
            return;
        };
        for _ in 0..count {
            self.do_command_button(id, &button);
        }
    }
    /// doNamedUseCommandButtonAbilityOnNamed: each button of the unit's command set
    /// with the name, pressed at the target.
    pub(super) fn named_use_command_button_on_named(
        &mut self,
        unit: &str,
        ability: &str,
        target: &str,
    ) {
        let (Some(o), Some(target)) = (
            self.unit_named(unit),
            self.unit_named(target).map(|t| t.actor.id),
        ) else {
            return;
        };
        let id = o.actor.id;
        let count = self
            .command_set_buttons(id)
            .iter()
            .filter(|(_, b)| b == ability)
            .count();
        let Some(button) = self.retained.command_buttons.get(ability).cloned() else {
            return;
        };
        for _ in 0..count {
            self.do_command_button_at_object(id, &button, target);
        }
    }
    /// doNamedUseCommandButtonAbilityAtWaypoint: each button of the unit's command
    /// set with the name, pressed at the waypoint.
    pub(super) fn named_use_command_button_at_waypoint(
        &mut self,
        unit: &str,
        ability: &str,
        waypoint: &str,
    ) {
        let Some(id) = self.unit_named(unit).map(|o| o.actor.id) else {
            return;
        };
        let Some(at) = self
            .waypoint_named(waypoint)
            .map(|w| self.waypoint_location(w))
        else {
            return;
        };
        let count = self
            .command_set_buttons(id)
            .iter()
            .filter(|(_, b)| b == ability)
            .count();
        let Some(button) = self.retained.command_buttons.get(ability).cloned() else {
            return;
        };
        for _ in 0..count {
            self.do_command_button_at_position(id, &button, at);
        }
    }
    /// doTeamUseCommandButtonAbilityAtWaypoint: the team's group presses the button
    /// at the waypoint (groupDoCommandButtonAtPosition).
    pub(super) fn team_use_command_button_at_waypoint(
        &mut self,
        engine: &Engine,
        team: &str,
        ability: &str,
        waypoint: &str,
    ) {
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let Some(at) = self
            .waypoint_named(waypoint)
            .map(|w| self.waypoint_location(w))
        else {
            return;
        };
        let Some(button) = self.retained.command_buttons.get(ability).cloned() else {
            return;
        };
        for id in self.team_group(instance) {
            self.do_command_button_at_position(id, &button, at);
        }
    }
    /// `Object::doCommandButtonAtPosition` with CMD_FROM_SCRIPT: a special power
    /// button's doSpecialPowerAtLocation (forced), attack-move, stop, dozer
    /// construction or location-based weapon. Disabled objects ignore it.
    pub(super) fn do_command_button_at_position(&mut self, id: u32, button: &Button, at: [f32; 3]) {
        if self.object(id).is_none_or(|o| o.disabled(self.tick)) {
            return;
        }
        let has_ai = self.object(id).is_some_and(|o| o.ai.is_some());
        match (button.command.as_str(), &button.special_power) {
            ("SPECIAL_POWER", Some(power)) => {
                let power = power.clone();
                let target = crate::special_power::Target::At(at, 0.0);
                self.do_special_power(id, &power, target, true);
            }
            ("ATTACK_MOVE", _) if has_ai => {
                self.attack_move_order(id, at, CommandSource::Script);
                self.set_max_shots_for_group(&[id], button.max_shots);
            }
            ("STOP", _) => self.script_button_stop(id),
            // buildObjectNow: the dozer constructs the button's object at the spot.
            ("DOZER_CONSTRUCT", _) => {
                if let Some(unit) = button.object.clone() {
                    self.construct(id, &unit, at, 0.0);
                }
            }
            // A location-based weapon attacks the spot with its slot locked
            // temporarily; any other weapon button cannot fire at a position.
            ("FIRE_WEAPON", _) if has_ai && button.has_option("NEED_TARGET_POS") => {
                let index = self.index(id).unwrap();
                self.set_weapon_lock(index, button.weapon_slot, false);
                self.attack_position_order(id, at, CommandSource::Script, ai::NO_MAX_SHOTS_LIMIT);
                self.set_max_shots_for_group(&[id], button.max_shots);
            }
            // The other kinds (and these without an AI) do nothing.
            _ => {}
        }
    }
    /// Whether the object's command set holds a button of the command kind.
    fn command_set_has_kind(&self, id: u32, command: &str) -> bool {
        self.command_set_buttons(id).iter().any(|(_, b)| {
            self.retained
                .command_buttons
                .get(b)
                .is_some_and(|b| b.command == command)
        })
    }
    /// The object's current `CommandSet` (an upgrade's override, else its template's)
    /// as (1-based slot, button), with GameLogic's control bar overrides applied
    /// (`CommandSet::getCommandButton`).
    pub fn command_set_buttons(&self, id: u32) -> Vec<(usize, String)> {
        let Some(o) = self.object(id) else {
            return vec![];
        };
        let sets = &self.retained.command_sets;
        // Object::getCommandSetString: an empty override (a CommandSetUpgrade without
        // a CommandSet, used only for its FX) leaves the template's set.
        let Some(name) = (o.command_set_override.as_ref())
            .filter(|s| !s.is_empty())
            .or_else(|| sets.templates.get(&self.templates[o.template].name))
        else {
            return vec![];
        };
        self.command_set_slots(name).into_iter().collect()
    }
    /// The named set's slots with the control bar overrides applied.
    fn command_set_slots(&self, name: &str) -> std::collections::BTreeMap<usize, String> {
        let sets = &self.retained.command_sets;
        let mut slots: std::collections::BTreeMap<usize, String> = sets
            .named
            .get(name)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .collect();
        for ((set, slot), button) in &self.control_bar_overrides {
            if set == name {
                match button {
                    Some(b) => slots.insert(*slot, b.clone()),
                    None => slots.remove(slot),
                };
            }
        }
        slots
    }
    /// `GameLogic::setControlBarOverride` from COMMANDBAR_REMOVE_BUTTON_OBJECTTYPE (the
    /// button's first slot in the template's set, emptied) or
    /// COMMANDBAR_ADD_BUTTON_OBJECTTYPE_SLOT (slot 1-18, the button placed).
    pub(super) fn command_bar_button(&mut self, button: &str, template: &str, slot: Option<i32>) {
        let Some(t) = self.template_index(template) else {
            return;
        };
        let sets = &self.retained.command_sets;
        let Some(name) = sets.templates.get(&self.templates[t].name).cloned() else {
            return;
        };
        let (slot, value) = match slot {
            None => {
                // CommandSet::getCommandButton sees earlier overrides.
                let slots = self.command_set_slots(&name);
                let Some(slot) = slots.iter().find(|(_, b)| *b == button).map(|(s, _)| *s) else {
                    return;
                };
                (slot, None)
            }
            Some(slot) => {
                if !self.retained.command_buttons.contains_key(button) || !(1..=18).contains(&slot)
                {
                    return;
                }
                (slot as usize, Some(button.to_owned()))
            }
        };
        let key = (name, slot);
        match self
            .control_bar_overrides
            .iter_mut()
            .find(|(k, _)| *k == key)
        {
            Some(entry) => entry.1 = value,
            None => self.control_bar_overrides.push((key, value)),
        }
    }
    /// `CommandButton::isValidToUseOn(source, target, NULL, CMD_FROM_SCRIPT)` for a
    /// special power button: canDoSpecialPowerAtObject for an object-target button,
    /// canDoSpecialPowerAtLocation at the target's position for a position one,
    /// without the source requirements.
    fn command_button_valid_on(&self, source: u32, button: &Button, target: u32) -> bool {
        let Some(power) = &button.special_power else {
            return false;
        };
        if button.upgrade.is_some() {
            return false;
        }
        if button_hunt::NEED_OBJECT_TARGET
            .iter()
            .any(|o| button.has_option(o))
        {
            return self.can_do_ability_at(source, power, target);
        }
        if button.has_option("NEED_TARGET_POS") {
            let at = self.object(target).unwrap().position;
            return self.can_do_special_power_at_location(source, power, at);
        }
        false
    }
    /// `ActionManager::canDoSpecialPowerAtLocation` without the source requirements:
    /// the source has the module, paradrops avoid water, damaging powers need an
    /// unshrouded spot and the anywhere powers one on the map.
    fn can_do_special_power_at_location(&self, source: u32, power: &str, at: [f32; 3]) -> bool {
        if !self
            .object(source)
            .is_some_and(|o| o.special_powers.iter().any(|t| t.power == power))
        {
            return false;
        }
        let kind = self.power_kind(power);
        if PARADROPS.contains(&kind) && self.underwater(at) {
            return false;
        }
        let player = self.object(source).unwrap().actor.player;
        if DAMAGING.contains(&kind) {
            return self.shroud_status(player, [at[0], at[1]])
                != Some(crate::shroud::Status::Shrouded);
        }
        if ANYWHERE.contains(&kind) {
            return !self.off_map(at);
        }
        kind == "SPECIAL_LAUNCH_BAIKONUR_ROCKET"
    }
    /// `Object::doCommandButtonAtObject` with CMD_FROM_SCRIPT for a special power
    /// button: doSpecialPowerAtObject, forced; members without the power do nothing.
    pub(super) fn do_command_button_at_object(&mut self, id: u32, button: &Button, target: u32) {
        let Some(o) = self.object(id) else {
            return;
        };
        if o.disabled(self.tick) {
            return;
        }
        match (button.command.as_str(), &button.special_power) {
            ("SPECIAL_POWER", Some(power)) => {
                let power = power.clone();
                self.do_special_power(
                    id,
                    &power,
                    crate::special_power::Target::Object(target),
                    true,
                );
            }
            ("COMBATDROP", _) => {
                let Some(position) = self.object(target).map(|t| t.position) else {
                    return;
                };
                self.command(
                    id,
                    CommandSource::Script,
                    |ai, view, rng, effects, _, ctx| {
                        ai.combat_drop(
                            view,
                            id,
                            rng,
                            effects,
                            ctx,
                            Some(target),
                            position,
                            CommandSource::Script,
                        )
                    },
                );
            }
            ("STOP", _) => self.script_button_stop(id),
            // An object-target weapon button (isValidObjectTarget: the button's
            // relationship options) attacks the object, or with
            // ATTACK_OBJECTS_POSITION its position, with the slot locked temporarily.
            ("FIRE_WEAPON", _) => {
                let Some(index) = self.index(id) else { return };
                if self.objects[index].as_ref().unwrap().ai.is_none()
                    || !super::button_hunt::NEED_OBJECT_TARGET
                        .iter()
                        .any(|o| button.has_option(o))
                {
                    return;
                }
                let (Some(me), Some(victim)) = (self.object(id), self.object(target)) else {
                    return;
                };
                use crate::players::Relationship;
                let valid = match self.team_relationship(me, victim) {
                    Relationship::Enemies => button.has_option("NEED_TARGET_ENEMY_OBJECT"),
                    Relationship::Neutral => button.has_option("NEED_TARGET_NEUTRAL_OBJECT"),
                    Relationship::Allies => button.has_option("NEED_TARGET_ALLY_OBJECT"),
                };
                if !valid {
                    return;
                }
                let position = victim.position;
                self.set_weapon_lock(index, button.weapon_slot, false);
                if button.has_option("ATTACK_OBJECTS_POSITION") {
                    self.attack_position_order(
                        id,
                        position,
                        CommandSource::Script,
                        ai::NO_MAX_SHOTS_LIMIT,
                    );
                } else {
                    self.attack_object_from(id, target, false, CommandSource::Script);
                }
                self.set_max_shots_for_group(&[id], button.max_shots);
            }
            ("HIJACK_VEHICLE" | "CONVERT_TO_CARBOMB" | "SABOTAGE_BUILDING", _) => {
                let o = self.object(id).unwrap();
                if o.ai.is_none() {
                    return;
                }
                let mobile = self.is_mobile(o);
                self.command(
                    id,
                    CommandSource::Script,
                    |ai, view, rng, effects, _, ctx| {
                        ai.enter_object(
                            view,
                            id,
                            rng,
                            effects,
                            ctx,
                            target,
                            mobile,
                            CommandSource::Script,
                        )
                    },
                );
            }
            // Every other kind is "not implemented. Doing nothing." in the original.
            _ => {}
        }
    }
    /// GUI_COMMAND_STOP: aiIdle(CMD_FROM_SCRIPT).
    fn script_button_stop(&mut self, id: u32) {
        if self.object(id).is_some_and(|o| o.ai.is_some())
            && !self.order_held(id, CommandSource::Script, JetCommand::Idle)
        {
            self.command(
                id,
                CommandSource::Script,
                |ai, view, rng, effects, _, ctx| {
                    ai.idle(
                        view,
                        id,
                        rng,
                        effects,
                        ctx,
                        false,
                        false,
                        CommandSource::Script,
                    )
                },
            );
        }
    }
    /// `Object::doCommandButton` with CMD_FROM_SCRIPT for the button kinds that have no
    /// target. Disabled objects ignore it; DISABLED_UNDERPOWERED is the only disabled
    /// state ported.
    pub(super) fn do_command_button(&mut self, id: u32, button: &Button) {
        let Some(o) = self.object(id) else {
            return;
        };
        if o.disabled(self.tick) {
            return;
        }
        match button.command.as_str() {
            "OBJECT_UPGRADE" | "PLAYER_UPGRADE" => {
                if let Some(upgrade) = &button.upgrade {
                    self.queue_upgrade(id, upgrade);
                }
            }
            "UNIT_BUILD" | "DOZER_CONSTRUCT" => {
                let Some(unit) = &button.object else { return };
                let Some(q) = self.production.as_ref().and_then(|p| p.queues.get(&id)) else {
                    return;
                };
                // ProductionUpdate::requestUniqueUnitID.
                let production_id = q.entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
                self.queue_unit(id, unit, production_id);
            }
            "SELL" => self.sell_object(id),
            "HACK_INTERNET" => self.hack_internet(id, CommandSource::Script),
            "SPECIAL_POWER" => {
                let Some(power) = &button.special_power else {
                    return;
                };
                // BattlePlanUpdate::initiateIntentToDoSpecialPower reads the option.
                self.choose_battle_plan(id, power, button.option());
                self.do_special_power(id, power, crate::special_power::Target::None, true);
            }
            "STOP" => self.script_button_stop(id),
            "SWITCH_WEAPON" => {
                let index = self.index(id).unwrap();
                self.set_weapon_lock(index, button.weapon_slot, true);
            }
            // A weapon button without a target position: aiAttackPosition(NULL)
            // dereferences the missing position in the original.
            "FIRE_WEAPON"
                if self.object(id).unwrap().ai.is_some()
                    && !super::button_hunt::NEED_OBJECT_TARGET
                        .iter()
                        .any(|o| button.has_option(o))
                    && !button.has_option("NEED_TARGET_POS") =>
            {
                self.boundary(id, "command button: a weapon fired at no position");
            }
            // Every other kind is "not implemented. Doing nothing." in the original.
            _ => {}
        }
    }
    /// doSetWarehouseValue: the named warehouse stores ceil(cash / box value) boxes.
    pub(super) fn warehouse_set_value(&mut self, name: &str, cash: i32) {
        let Some(id) = self.unit_named(name).map(|o| o.actor.id) else {
            return;
        };
        let hub = self.hub.get_mut();
        let value = hub.box_value as f32;
        if let Some(dock) = hub.docks.get_mut(&id)
            && dock.spec.kind == crate::supply::DockKind::Warehouse
        {
            dock.boxes = (cash as f32 / value).ceil() as i32;
        }
    }
}

/// The bib's corners: the footprint grown by `grow`, the front (+x) edge also by
/// `exit`, through `m` (a non-box uses its major radius both ways).
fn bib_quad(
    geometry: crate::partition::Geometry,
    exit: f32,
    grow: f32,
    m: &crate::matrix::Matrix,
) -> [[f32; 3]; 4] {
    let x = geometry.major;
    let y = if geometry.shape == crate::partition::Shape::Box {
        geometry.minor
    } else {
        x
    };
    let front = x + exit + grow;
    let t = m.translation();
    [
        [-x - grow, -y - grow],
        [front, -y - grow],
        [front, y + grow],
        [-x - grow, y + grow],
    ]
    .map(|[cx, cy]| {
        let r = m.rotate_vector([cx, cy, 0.0]);
        [r[0] + t[0], r[1] + t[1], r[2] + t[2]]
    })
}

#[cfg(test)]
mod bib_tests {
    use super::*;

    /// Source-derived (W3DTerrainVisual::addFactionBib): a box factory's bib reaches
    /// FactoryExitWidth further out its front, here turned to face +y.
    #[test]
    fn faction_bib_grows_the_footprint_and_reaches_out_the_exit() {
        let geometry = crate::partition::Geometry {
            shape: crate::partition::Shape::Box,
            small: false,
            major: 30.0,
            minor: 20.0,
        };
        let mut m = crate::matrix::IDENTITY;
        m.0[0] = [0.0, -1.0, 0.0, 100.0];
        m.0[1] = [1.0, 0.0, 0.0, 200.0];
        m.0[2] = [0.0, 0.0, 1.0, 5.0];
        let q = bib_quad(geometry, 15.0, 2.0, &m);
        assert_eq!(
            q,
            [
                [122.0, 168.0, 5.0],
                [122.0, 247.0, 5.0],
                [78.0, 247.0, 5.0],
                [78.0, 168.0, 5.0],
            ]
        );
        let round = crate::partition::Geometry {
            shape: crate::partition::Shape::Cylinder,
            ..geometry
        };
        assert_eq!(
            bib_quad(round, 0.0, 0.0, &crate::matrix::IDENTITY)[2][1],
            30.0
        );
    }
}
