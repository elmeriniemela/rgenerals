//! Command buttons scripts press: `ScriptActions::doTeamUseCommandButtonAbility` ->
//! `AIGroup::groupDoCommandButton` -> `Object::doCommandButton`, and
//! `doSetWarehouseValue`. See docs/SCRIPTS.md#command-buttons.
use super::*;
use crate::command::Button;
use crate::scripts::Engine;

impl World {
    /// Prepare the stock `CommandButton` definitions once, before simulation.
    pub fn enable_command_buttons(&mut self, buttons: Vec<Button>) -> Result<(), String> {
        if self.tick != 0 || !self.retained.command_buttons.is_empty() {
            return Err("command buttons must be prepared once before simulation".into());
        }
        let mut identity = Crc::default();
        identity.update(&self.config_crc.to_le_bytes());
        identity.update(b"command-buttons-v1");
        identity.update(&serde_json::to_vec(&buttons).map_err(|e| e.to_string())?);
        self.config_crc = identity.value();
        self.retained.command_buttons =
            Arc::new(buttons.into_iter().map(|b| (b.name.clone(), b)).collect());
        Ok(())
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
        if o.underpowered {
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
            "SPECIAL_POWER" => self.boundary(id, "command button: special powers not ported"),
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
