//! `ConvertToCarBombCrateCollide` (the Terrorist turns a vehicle into a car bomb),
//! `ConvertToHijackedVehicleCrateCollide` (the Hijacker steals an enemy vehicle) and
//! `HijackerUpdate` (he rides hidden inside it and steps out when it is gone). See
//! docs/ATTACK.md#hijacking-and-car-bombs.
use super::*;

use crate::weapon_set::WEAPONSET_CARBOMB;

/// HijackerUpdate's m_targetID, m_wasTargetAirborne and m_ejectPos while in a vehicle.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Hijack {
    pub target: u32,
    pub airborne: bool,
    pub eject: [f32; 3],
}

impl World {
    /// OBJECT_STATUS_IS_CARBOMB.
    pub fn car_bomb(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| o.car_bomb)
    }
    /// `ConvertToCarBombCrateCollide::isValidToExecute` past the CrateCollide checks:
    /// no aircraft, boat or car bomb, and the vehicle has a CARBOMB weapon set that it
    /// does not use yet.
    pub(super) fn car_bomb_valid(&self, other: &Object) -> bool {
        let t = &self.templates[other.template];
        let flag = 1 << WEAPONSET_CARBOMB;
        !t.is_kind_of("AIRCRAFT")
            && !t.is_kind_of("BOAT")
            && !other.car_bomb
            && t.weapon_set(flag)
                .is_some_and(|s| t.weapon_sets[s].conditions & flag != 0)
            && other.weapon_set_flags & flag == 0
    }
    /// `ConvertToHijackedVehicleCrateCollide::isValidToExecute` past the CrateCollide
    /// checks: an enemy ground vehicle not immune to capture, not a drone, not
    /// hijacked already, and a transport only when empty.
    pub(super) fn hijack_valid(&self, me: &Object, other: &Object) -> bool {
        let t = &self.templates[other.template];
        !["IMMUNE_TO_CAPTURE", "AIRCRAFT", "BOAT", "DRONE"]
            .iter()
            .any(|k| t.is_kind_of(k))
            && !other.hijacked
            && self.player_enemies(me.actor.player, other.actor.player)
            && !(t.is_kind_of("TRANSPORT") && !self.riders(other.actor.id).is_empty())
    }
    /// `ConvertToCarBombCrateCollide::executeCrateBehavior`: a booby trap on the
    /// vehicle may kill either first; otherwise it takes the CARBOMB weapon set,
    /// plays its FXList (doFXObj, before the defection), then defects to the
    /// Terrorist's player with his map name, vision and shroud ranges and level.
    /// True when the Terrorist is spent.
    pub(super) fn convert_to_car_bomb(&mut self, id: u32, other: u32, fx: Option<&str>) -> bool {
        if self.check_and_detonate_booby_trap(other, Some(id))
            && [other, id]
                .iter()
                .any(|&o| self.object(o).is_none_or(Self::effectively_dead))
        {
            return false;
        }
        let (Some(index), Some(me)) = (self.index(other), self.object(id)) else {
            return false;
        };
        let (player, level) = (me.actor.player, me.level);
        let range = self.shroud_range_of(me);
        let vision = me
            .vision_range
            .unwrap_or(self.templates[me.template].vision_range);
        self.set_weapon_set_flag(index, WEAPONSET_CARBOMB, true);
        if let Some(fx) = fx {
            self.death_fx(other, fx, true);
        }
        self.defect(other, player, 0);
        self.transfer_object_name(id, other);
        self.set_vision_range(index, vision);
        self.set_shroud_clearing_range(other, range);
        self.objects[index].as_mut().unwrap().car_bomb = true;
        self.set_veterancy_level(index, level, false);
        true
    }
    /// `ConvertToHijackedVehicleCrateCollide::executeCrateBehavior`: the vehicle joins
    /// the Hijacker's player, stops (dozer tasks too) and both take the higher level.
    /// Without an EjectPilotDie the Hijacker is spent (true); otherwise he rides
    /// hidden inside, out of the world, with his shroud range on the vehicle.
    pub(super) fn hijack_vehicle(&mut self, id: u32, other: u32) -> bool {
        let (Some(me), Some(v)) = (self.object(id), self.object(other)) else {
            return false;
        };
        let (player, victim) = (me.actor.player, v.actor.player);
        let range = self.shroud_range_of(me);
        self.infiltration(other);
        self.notices.push(Notice::Eva {
            player: victim,
            message: "VehicleStolen",
        });
        self.set_object_team(other, player);
        let (index, ri) = (self.index(other).unwrap(), self.index(id).unwrap());
        self.objects[index].as_mut().unwrap().hijacked = true;
        self.idle_object(other);
        if self.construction.is_some() {
            self.cancel_task_kind(other, false);
            self.cancel_task_kind(other, true);
        }
        self.sound(id, SoundSource::Named("HijackDriver".into()), None, None);
        self.transfer_object_name(id, other);
        let highest = self.objects[index]
            .as_ref()
            .unwrap()
            .level
            .max(self.objects[ri].as_ref().unwrap().level);
        self.set_veterancy_level(ri, highest, false);
        self.set_veterancy_level(index, highest, false);
        let ejects = self.objects[index]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .any(|m| matches!(m, ModuleData::EjectPilot { .. }));
        if !ejects {
            return true;
        }
        let eject = self.objects[index].as_ref().unwrap().position;
        self.objects[ri].as_mut().unwrap().hijack = Some(Hijack {
            target: other,
            airborne: false,
            eject,
        });
        self.idle_object(id);
        self.set_shroud_clearing_range(other, range);
        self.leave_world(ri, other);
        false
    }
    /// `HijackerUpdate::update`: inside, the Hijacker follows the vehicle and both keep
    /// the higher level; once it is gone he steps back into the world where it was
    /// (in a ParachuteName container when it was airborne) and idles.
    pub(super) fn update_hijacker(&mut self, index: usize, parachute: &str) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let Some(hijack) = o.hijack else {
            return SLEEP_NONE;
        };
        let id = o.actor.id;
        if let Some(ti) = self.index(hijack.target) {
            let t = self.objects[ti].as_ref().unwrap();
            let (position, airborne) = (t.position, self.significantly_above_terrain(t));
            let highest = t.level.max(self.objects[index].as_ref().unwrap().level);
            let o = self.objects[index].as_mut().unwrap();
            o.position = position;
            o.hijack = Some(Hijack {
                target: hijack.target,
                airborne,
                eject: position,
            });
            self.set_veterancy_level(index, highest, false);
            self.set_veterancy_level(ti, highest, false);
            return SLEEP_NONE;
        }
        self.objects[index].as_mut().unwrap().hijack = None;
        self.enter_world(index, hijack.eject);
        self.idle_object(id);
        if hijack.airborne {
            let player = self.objects[index].as_ref().unwrap().actor.player;
            if let Some(container) = self.new_payload_object(parachute, player, hijack.eject, 0.0) {
                if self.valid_container_for(container, id, true) {
                    self.add_to_contain(container, id);
                } else {
                    self.boundary(id, "hijacker: parachute not valid for the hijacker");
                }
            }
        }
        SLEEP_NONE
    }
    /// The Hijacker's `unRegisterObject` and hidden drawable, held inside the vehicle.
    fn leave_world(&mut self, index: usize, vehicle: u32) {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        if let Some(p) = &mut self.partition {
            p.unregister(id);
        }
        if let (Some(mover), Some(finder)) = (self.mover(index), self.pathfinder.as_mut()) {
            finder.remove_pos(&mover);
            finder.remove_goal(&mover);
        }
        let o = self.objects[index].as_mut().unwrap();
        o.held = true;
        o.contained_by = Some(vehicle);
    }
    /// The Hijacker's `registerObject` at `position`, shown again.
    fn enter_world(&mut self, index: usize, position: [f32; 3]) {
        let o = self.objects[index].as_mut().unwrap();
        o.held = false;
        o.contained_by = None;
        o.position = position;
        let (id, template, angle) = (o.actor.id, o.template, o.angle);
        let immobile = self.templates[template].is_kind_of("IMMOBILE");
        let geometry = self.retained.geometries[template];
        if let Some(p) = &mut self.partition
            && p.entry(id).is_none()
        {
            p.register(id, position, angle, geometry, immobile)
                .expect("re-registered hijacker");
        }
        self.handle_shroud(id);
    }
    /// `Object::defect(team, detection)`: cancelled production, `detection` frames as
    /// an undetected defector (ObjectDefectionHelper), the new owner, an idle AI,
    /// VoiceDefect and the defection flash with DefectorTimerTickSound. Contained,
    /// sold or unfinished objects stay.
    pub(super) fn defect(&mut self, id: u32, player: u32, detection: u32) {
        let Some(o) = self.object(id) else { return };
        if o.contained_by.is_some()
            || o.actor.player == player
            || o.sold
            || self.under_construction_site(id)
        {
            return;
        }
        let end = self.tick + detection;
        if let Some(index) = self.index(id) {
            let o = self.objects[index].as_mut().unwrap();
            o.defector_until = if detection > 0 { end } else { 0 };
            o.defector_fx = (detection > 0).then_some(end);
        }
        self.capture_object(id, player, detection);
        self.idle_object(id);
        self.sound(id, SoundSource::Field("VoiceDefect"), None, None);
        self.notices.push(Notice::CaptureFlash {
            target: id,
            player: Some(player),
        });
        self.sound(id, SoundSource::Misc("DefectorTimerTickSound"), None, None);
    }
    /// ObjectDefectionHelper::update at its end frame: a defector still undetected
    /// flashes white with DefectorTimerDingSound. Fire or a crush that blew its cover
    /// ended it quietly.
    pub(super) fn update_defectors(&mut self) {
        let now = self.tick;
        let mut ended = vec![];
        for o in self.objects.iter_mut().flatten() {
            if let Some(end) = o.defector_fx
                && now >= end
            {
                o.defector_fx = None;
                if o.defector_until == end {
                    ended.push(o.actor.id);
                }
            }
        }
        for id in ended {
            self.notices.push(Notice::CaptureFlash {
                target: id,
                player: None,
            });
            self.sound(id, SoundSource::Misc("DefectorTimerDingSound"), None, None);
        }
    }
    /// `aiIdle(CMD_FROM_AI)`.
    pub(super) fn idle_object(&mut self, id: u32) {
        if self.object(id).is_some_and(|o| o.ai.is_some()) {
            self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
                ai.idle(view, id, rng, effects, ctx, false, false, CommandSource::Ai)
            });
        }
    }
    /// `getShroudClearingRange`.
    fn shroud_range_of(&self, o: &Object) -> f32 {
        o.shroud_clearing_range.unwrap_or(
            self.retained
                .shroud_ranges
                .get(o.template)
                .map_or(0.0, |r| r.0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Hijacker hidden in the tank he stole (HijackerUpdate, out of the world) is
    /// in no contain module: removing him (Object::onDestroy's cleanUpContain) leaves
    /// the tank alone.
    #[test]
    fn a_hidden_hijacker_leaves_no_contain_on_removal() {
        let setup = |id, unit: &str| Setup {
            id: Some(id),
            player: 1,
            unit: unit.into(),
            position: [20.0, 20.0, 0.0],
            angle: 0.0,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
            team: None,
        };
        let s = Scenario {
            schema_version: 2,
            rules: crate::RULES.into(),
            content_fingerprint: "synthetic".into(),
            seed: 1,
            tick_limit: 10,
            objects: vec![setup(1, "Tank"), setup(2, "Hijacker")],
            ..Default::default()
        };
        let template = |name: &str, kind: &str| ThingTemplate {
            name: name.into(),
            kind_of: vec![kind.into()],
            ..Default::default()
        };
        let templates = vec![
            template("Tank", "VEHICLE"),
            template("Hijacker", "INFANTRY"),
        ];
        let mut w = World::new(&s, templates.into(), "synthetic").unwrap();
        let index = w.index(2).unwrap();
        w.objects[index].as_mut().unwrap().contained_by = Some(1);
        w.destroy(2).unwrap();
        assert!(w.object(2).is_none());
        assert!(w.object(1).is_some_and(|t| t.contain.is_none()));
    }
}
