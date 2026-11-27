//! Command buttons scripts press: `ScriptActions::doTeamUseCommandButtonAbility` ->
//! `AIGroup::groupDoCommandButton` -> `Object::doCommandButton`, and
//! `doSetWarehouseValue`. See docs/SCRIPTS.md#command-buttons.
use super::*;
use crate::command::{Availability, Button};
use crate::scripts::Engine;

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
        let Some(o) = self.object(id) else {
            return Availability::Hidden;
        };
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
            "SELL" | "EVACUATE" | "EXIT_CONTAINER" | "SET_RALLY_POINT" | "STOP" | "SWITCH_WEAPON"
        );
        if (o.subdued || o.hacked) && !exempt {
            return Availability::Restricted;
        }
        if o.underpowered && !button.has_option("IGNORES_UNDERPOWERED") && !exempt {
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
                if !spec.buildable {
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
            "SELL"
            | "STOP"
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
            "EVACUATE" => {
                if self.riders(id).is_empty() {
                    Availability::Restricted
                } else {
                    Availability::Ready
                }
            }
            // A shortcut is evaluated on findMostReadyShortcutSpecialPowerOfType's object.
            "SPECIAL_POWER" | "SPECIAL_POWER_FROM_SHORTCUT" => {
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
            // current; FIRE_WEAPON needs an AI (the ready-to-fire clock is not shown).
            "SWITCH_WEAPON" | "FIRE_WEAPON" => {
                let exists = o
                    .weapons(&self.templates)
                    .is_some_and(|d| d.slot(button.weapon_slot).is_some());
                if !exists || (button.command == "FIRE_WEAPON" && o.ai.is_none()) {
                    Availability::Restricted
                } else if button.command == "SWITCH_WEAPON"
                    && o.current_slot.get() == button.weapon_slot
                {
                    Availability::Done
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
            _ => Availability::Restricted,
        }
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
        let Some(o) = self.object(builder) else {
            return false;
        };
        let Some(template) = self.templates.iter().position(|t| t.name == unit) else {
            return false;
        };
        self.construction.is_some()
            && self
                .shroud_revealed(o.actor.player, p)
                .and_then(|_| self.legal_build(o.actor.player, Some(builder), template, p, angle))
                .is_ok()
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
        if !c.specs[template].buildable || !self.prerequisites_met(player, template) {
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
            _ => self.boundary(id, "command button: kind not ported"),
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
