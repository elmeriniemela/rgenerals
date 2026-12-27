//! `PilotFindVehicleUpdate`: an idle computer-player pilot enters the closest healthy
//! vehicle its `VeterancyCrateCollide` would collide with, else walks to its AI base
//! once. See docs/OBJECTS.md#pilots.
use super::*;

impl World {
    /// `PilotFindVehicleUpdate::update`.
    pub(super) fn update_pilot_find_vehicle(&mut self, index: usize, slot: usize) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let (id, player, moved) = (o.actor.id, o.actor.player, o.moved_to_base);
        let mobile = !self.templates[o.template].is_kind_of("IMMOBILE");
        let ModuleData::PilotFindVehicle {
            scan_frames,
            scan_range,
            min_health,
            ..
        } = o.modules[slot]
        else {
            return SLEEP_FOREVER;
        };
        // An AI-only behavior.
        if !self.ai_controlled(id) {
            return SLEEP_FOREVER;
        }
        let Some(ai) = o.ai.as_ref() else {
            return SLEEP_FOREVER;
        };
        if ai.state() != Some(ai::AI_IDLE) {
            return scan_frames;
        }
        if let Some(vehicle) = self.pilot_scan(index, scan_range, min_health) {
            self.command(id, CommandSource::Ai, |a, v, r, e, _, ctx| {
                a.enter_object(v, id, r, e, ctx, vehicle, mobile, CommandSource::Ai)
            });
            self.objects[index].as_mut().unwrap().moved_to_base = false;
        } else if !moved && let Some(center) = self.ai_base_center(player) {
            let home = [center[0], center[1], 0.0];
            self.command(id, CommandSource::Ai, |a, v, r, e, _, ctx| {
                a.move_to_position(v, id, r, e, ctx, home, true, false, CommandSource::Ai)
            });
            self.objects[index].as_mut().unwrap().moved_to_base = true;
        }
        scan_frames
    }
    /// `scanClosestTarget`: own living vehicles near to far, at least `MinHealth` of
    /// their maximum, that the pilot's collide modules would like to collide with.
    fn pilot_scan(&self, index: usize, range: f32, min_health: f32) -> Option<u32> {
        let me = self.objects[index].as_ref().unwrap();
        let partition = self.partition.as_ref()?;
        let mut found = partition.in_range(me.position, range, |other| {
            let p = self.object(other)?.position;
            Some((p[0] - me.position[0]).powi(2) + (p[1] - me.position[1]).powi(2))
        });
        found.reverse();
        found.sort_by(|a, b| a.1.total_cmp(&b.1));
        found.into_iter().map(|(other, _)| other).find(|&other| {
            let o = self.object(other).unwrap();
            other != me.actor.id
                && o.actor.player == me.actor.player
                && self.templates[o.template].is_kind_of("VEHICLE")
                && !Self::effectively_dead(o)
                && self.off_map(o.position) == self.off_map(me.position)
                && o.actor.health >= o.max_health * min_health
                && self.would_like_to_collide(me.actor.id, o)
        })
    }
    /// `CollideModuleInterface::wouldLikeToCollideWith` over the object's collide
    /// modules: a crate's `isValidToExecute`.
    pub(super) fn would_like_to_collide(&self, id: u32, other: &Object) -> bool {
        let Some(me) = self.object(id) else {
            return false;
        };
        me.modules.iter().any(|m| match m {
            ModuleData::Crate { data, .. } => self.crate_valid(me, data, other),
            _ => false,
        })
    }
    /// One `CrateCollide::isValidToExecute` with its subclass's own tests.
    pub(super) fn crate_valid(
        &self,
        me: &Object,
        data: &payload::CrateData,
        other: &Object,
    ) -> bool {
        let t = &self.templates[other.template];
        let building = data.building_pickup && t.is_kind_of("STRUCTURE");
        let airborne = me.position[2] - self.ground_height_clamped(me.position) > 2.0;
        let valid = !self.neutral_controlled(other.actor.player)
            && (other.ai.is_some() || building)
            && data.required.iter().all(|k| t.is_kind_of(k))
            && !data.forbidden.iter().any(|k| t.is_kind_of(k))
            && !Self::effectively_dead(other)
            && (!airborne || building)
            && !(data.forbid_owner && other.actor.player == me.actor.player)
            && !(data.human_only
                && self
                    .players
                    .as_ref()
                    .and_then(|r| r.player(other.actor.player))
                    .is_some_and(|p| p.kind != crate::players::Kind::Human))
            && !t.is_kind_of("PARACHUTE")
            && data
                .science
                .as_ref()
                .is_none_or(|s| self.has_science(other.actor.player, s));
        valid
            && match data.kind {
                payload::CrateKind::Veterancy {
                    owner_levels,
                    pilot,
                } => self.veterancy_crate_valid(me.actor.id, other, owner_levels, pilot),
                payload::CrateKind::CarBomb { .. } => self.car_bomb_valid(other),
                payload::CrateKind::Salvage { .. } => t.is_kind_of("SALVAGER"),
                payload::CrateKind::Hijack => self.hijack_valid(me, other),
                payload::CrateKind::Sabotage { victim, .. } => {
                    victim.takes(t) && self.hostile(me, other)
                }
                _ => true,
            }
    }
    /// `Player::getAiBaseCenter`: set once the AI's build list names a template.
    fn ai_base_center(&self, player: u32) -> Option<[f32; 2]> {
        let ai = self.ai_ref(self.ai_index(player)?);
        ai.build_list
            .iter()
            .any(|e| self.template_index(&e.template).is_some())
            .then_some(ai.base_center)
    }
}
