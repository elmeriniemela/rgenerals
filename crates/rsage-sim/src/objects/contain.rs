//! `TransportContain` on `OpenContain`: entering by collision, riding (held, out of the
//! world, regenerating) and leaving through the exit paths. See docs/TRANSPORT.md.
use super::*;

/// `TransportContainModuleData` with its `OpenContainModuleData` base.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransportData {
    pub slots: i32,
    /// `HealthRegen%PerSec`.
    pub health_regen: f32,
    /// `DamagePercentToUnits` (a fraction).
    pub damage_percent: f32,
    pub allow_inside: Vec<String>,
    pub forbid_inside: Vec<String>,
    pub allow_allies: bool,
    pub allow_enemies: bool,
    pub allow_neutral: bool,
    pub exit_delay: u32,
    pub exit_paths: i32,
    pub go_aggressive: bool,
    pub reset_mood: bool,
    /// Pristine (start, end) positions of the exit-path bones, path 1 first
    /// (host-prepared from the model; empty when the bones are missing).
    #[serde(default)]
    pub exit_bones: Vec<([f32; 3], [f32; 3])>,
    /// Fields whose behavior is not ported (reported when they would act).
    #[serde(default)]
    pub unported: Vec<String>,
}

/// `OpenContain`/`TransportContain` runtime state.
#[derive(Debug, Clone, Default)]
pub struct ContainState {
    pub riders: Vec<u32>,
    pub extra_slots: i32,
    pub exit_not_busy: u32,
    pub which_exit: i32,
}

impl World {
    pub(super) fn transport_data(&self, index: usize) -> Option<TransportData> {
        self.objects[index]
            .as_ref()?
            .modules
            .iter()
            .find_map(|m| match m {
                ModuleData::Transport { data, .. } => Some(data.clone()),
                _ => None,
            })
    }
    /// The riders of a container, in contain-list order.
    pub fn riders(&self, id: u32) -> Vec<u32> {
        self.object(id)
            .and_then(|o| o.contain.as_ref())
            .map_or(vec![], |c| c.riders.clone())
    }
    pub fn contained_by(&self, id: u32) -> Option<u32> {
        self.object(id)?.contained_by
    }
    fn under_construction(&self, id: u32) -> bool {
        self.construction
            .as_ref()
            .and_then(|c| c.report.sites.get(&id))
            .is_some_and(|s| s.under_construction)
    }
    /// `TransportContain::isValidContainerFor` (with OpenContain's tests).
    fn valid_container_for(&self, container: u32, rider: u32, check_capacity: bool) -> bool {
        let (Some(c), Some(r)) = (self.object(container), self.object(rider)) else {
            return false;
        };
        let Some(data) = self.transport_data(self.index(container).unwrap()) else {
            return false;
        };
        let t = &self.templates[r.template];
        if !data.allow_inside.iter().any(|k| t.is_kind_of(k))
            || data.forbid_inside.iter().any(|k| t.is_kind_of(k))
        {
            return false;
        }
        let allowed = if r.actor.player == c.actor.player {
            data.allow_allies
        } else if relationship_enemies(r.actor.player, c.actor.player) {
            data.allow_enemies
        } else {
            data.allow_neutral
        };
        if !allowed || r.actor.player != c.actor.player {
            return false;
        }
        let slots = t.transport_slots;
        if slots == 0 {
            return false;
        }
        if !check_capacity {
            return true;
        }
        let state = c.contain.clone().unwrap_or_default();
        state.extra_slots + state.riders.len() as i32 + slots <= data.slots
    }
    /// `ActionManager::canEnterObject` for a transport.
    pub(super) fn can_enter_object(&self, id: u32, target: u32, check_capacity: bool) -> bool {
        let (Some(o), Some(t)) = (self.object(id), self.object(target)) else {
            return false;
        };
        if id == target || Self::effectively_dead(t) {
            return false;
        }
        if self.under_construction(id) || self.under_construction(target) || t.sold {
            return false;
        }
        let (ot, tt) = (&self.templates[o.template], &self.templates[t.template]);
        if ot.is_kind_of("IGNORED_IN_GUI")
            || ot.is_kind_of("MOB_NEXUS")
            || tt.is_kind_of("IGNORED_IN_GUI")
        {
            return false;
        }
        if ot.is_kind_of("STRUCTURE") || ot.is_kind_of("IMMOBILE") {
            return false;
        }
        if self.transport_data(self.index(target).unwrap()).is_none() {
            return false;
        }
        let riders = t.contain.as_ref().map_or(0, |c| c.riders.len());
        let mut check = check_capacity;
        if o.actor.player != t.actor.player {
            // No stealth garrisons are contained: every rider is non-stealth.
            if riders > 0 || tt.kind_of.iter().any(|k| k.starts_with("FS_")) {
                return false;
            }
            check = check_capacity;
        }
        if check && ot.transport_slots == 0 {
            return false;
        }
        self.valid_container_for(target, id, check)
    }
    /// `TransportContain::reserveDoorForExit` after `isExitBusy`.
    pub(super) fn exit_door(&self, id: u32, container: u32) -> Option<ai::ExitDoor> {
        let c = self.object(container)?;
        let state = c.contain.as_ref()?;
        self.transport_data(self.index(container)?)?;
        if self.tick < state.exit_not_busy {
            return Some(ai::ExitDoor::Busy);
        }
        // isSpecificRiderFreeToExit (TransportAIUpdate is always FREE_TO_EXIT): the
        // rider's AI checks its locomotor against the terrain at this position.
        let _ = id;
        Some(ai::ExitDoor::Ready(c.position))
    }
    /// `OpenContain::onCollide` for a container touched by `other`.
    pub(super) fn contain_on_collide(&mut self, container: u32, other: u32) {
        let Some(o) = self.object(other) else { return };
        if o.ai.as_ref().and_then(Ai::enter_target) != Some(container) {
            return;
        }
        // Riders of other players would be ordered out; own transports hold only
        // their owner's riders.
        if !self.valid_container_for(container, other, true) {
            return;
        }
        self.add_to_contain(container, other);
    }
    /// `OpenContain::addToContain` with `TransportContain::onContaining` and
    /// `Object::onContainedBy`.
    pub(super) fn add_to_contain(&mut self, container: u32, rider: u32) {
        let (Some(ci), Some(ri)) = (self.index(container), self.index(rider)) else {
            return;
        };
        if self.objects[ri].as_ref().unwrap().contained_by.is_some() {
            return;
        }
        let slots = self.templates[self.objects[ri].as_ref().unwrap().template].transport_slots;
        let state = self.objects[ci]
            .as_mut()
            .unwrap()
            .contain
            .get_or_insert_with(|| ContainState {
                which_exit: 1,
                ..Default::default()
            });
        state.riders.push(rider);
        state.extra_slots += slots - 1;
        // addOrRemoveObjFromWorld(rider, false): out of the partition and the
        // pathfinder (AI groups are per command here, so leaveGroup has nothing to do).
        if let Some(p) = &mut self.partition {
            if let Some(entry) = p.entry(rider) {
                let angle = entry.angle;
                self.objects[ri].as_mut().unwrap().angle = angle;
            }
            p.unregister(rider);
        }
        if let (Some(mover), Some(finder)) = (self.mover(ri), self.pathfinder.as_mut()) {
            finder.remove_pos(&mover);
            finder.remove_goal(&mover);
        }
        let o = self.objects[ri].as_mut().unwrap();
        o.held = true;
        o.contained_by = Some(container);
        // OBJECT_STATUS_UNSELECTABLE: the client drops it from the selection.
        for selection in self.selections.values_mut() {
            selection.retain(|&s| s != rider);
        }
    }
    /// `TransportContain::update`: passengers regenerate; OpenContain's door timer
    /// and wanters list are presentation/unported.
    pub(super) fn update_transport(&mut self, index: usize) -> u32 {
        let data = self.transport_data(index).unwrap();
        let id = self.objects[index].as_ref().unwrap().actor.id;
        if data.health_regen != 0.0 {
            for rider in self.riders(id) {
                let Some(ri) = self.index(rider) else {
                    continue;
                };
                let o = self.objects[ri].as_ref().unwrap();
                if o.actor.health < o.max_health {
                    let regen = o.max_health * data.health_regen / 100.0 * (1.0 / 30.0);
                    self.heal_object(ri, regen, id);
                }
            }
        }
        SLEEP_NONE
    }
    /// `OpenContain::exitObjectViaDoor` (DOOR_1).
    pub(super) fn exit_via_door(&mut self, container: u32, rider: u32) {
        let (Some(ci), Some(ri)) = (self.index(container), self.index(rider)) else {
            return;
        };
        let data = self.transport_data(ci).unwrap();
        // removeFromContain: back into the world at the container's position.
        let state = self.objects[ci].as_mut().unwrap().contain.as_mut().unwrap();
        let Some(slot) = state.riders.iter().position(|&r| r == rider) else {
            return;
        };
        state.riders.remove(slot);
        let c = self.objects[ci].as_ref().unwrap();
        let (container_position, container_template) = (c.position, c.template);
        let container_angle = self
            .partition
            .as_ref()
            .unwrap()
            .entry(container)
            .unwrap()
            .angle;
        let template = self.objects[ri].as_ref().unwrap().template;
        let immobile = self.templates[template].is_kind_of("IMMOBILE");
        let angle = self.objects[ri].as_ref().unwrap().angle;
        let geometry = self.retained.geometries[template];
        let position = self.objects[ri].as_ref().unwrap().position;
        self.partition
            .as_mut()
            .unwrap()
            .register(rider, position, angle, geometry, immobile)
            .expect("re-registered rider");
        self.set_position(rider, container_position)
            .expect("container position");
        // TransportContain::onRemoving.
        let now = self.tick;
        let slots = self.templates[template].transport_slots;
        let state = self.objects[ci].as_mut().unwrap().contain.as_mut().unwrap();
        state.extra_slots -= slots - 1;
        state.exit_not_busy = now + data.exit_delay;
        let o = self.objects[ri].as_mut().unwrap();
        o.held = false;
        o.contained_by = None;
        // ResetMoodCheckTimeOnExit: wakeUpAndAttemptToTarget acts only on an idle AI,
        // and the rider is still in AI_EXIT.
        if data.go_aggressive {
            self.boundary(
                rider,
                "transport: AI attitude (GoAggressiveOnExit) not ported",
            );
        }
        // Exit paths: ExitStartNN/ExitEndNN bones, cycling 1..n.
        let n = data.exit_paths;
        if n <= 0 {
            if let Some(fp) = self.footprint(ri)
                && let Some(finder) = self.pathfinder.as_mut()
            {
                let _ = finder.classify_object_footprint(&fp, true, now);
            }
            return;
        }
        let state = self.objects[ci].as_mut().unwrap().contain.as_mut().unwrap();
        let path_index = if n > 1 {
            let which = state.which_exit;
            state.which_exit = (state.which_exit % n) + 1;
            which as usize - 1
        } else {
            0
        };
        let Some(&(start, end)) = data.exit_bones.get(path_index) else {
            self.boundary(
                container,
                "transport: exit path bones missing from the model",
            );
            return;
        };
        let world = |p: [f32; 3]| {
            let (s, c) = container_angle.sin_cos();
            [
                container_position[0] + p[0] * c - p[1] * s,
                container_position[1] + p[0] * s + p[1] * c,
                container_position[2] + p[2],
            ]
        };
        let (start, mut end) = (world(start), world(end));
        self.set_position(rider, start).expect("exit start");
        self.set_orientation(rider, container_angle)
            .expect("exit orientation");
        let _ = container_template;
        let mover = self.mover(ri);
        let mut finder = self.pathfinder.take().unwrap();
        if let Some(fp) = self.footprint(ri) {
            let _ = finder.classify_object_footprint(&fp, true, now);
        }
        if let Some(m) = &mover {
            finder.update_pos(m, start);
        }
        // An idle vehicle container gives its cell back to the pathfinder.
        let idle_vehicle = self.objects[ci]
            .as_ref()
            .unwrap()
            .ai
            .as_ref()
            .is_some_and(|a| a.state() == Some(ai::AI_IDLE))
            && self.templates[self.objects[ci].as_ref().unwrap().template].is_kind_of("VEHICLE");
        if idle_vehicle && let Some(cm) = self.mover(ci) {
            finder.remove_pos(&cm);
            finder.update_pos(&cm, container_position);
            finder.update_goal(&cm, container_position, crate::route::LAYER_GROUND);
        }
        if let Some(m) = &mover {
            let mut m = *m;
            m.ignored_obstacle = 0;
            finder.adjust_to_possible_destination(&m, &UnitsView(self), start, &mut end);
        }
        self.pathfinder = Some(finder);
        // setIgnoreCollisionTime: collision responses are not ported anyway.
        let path = vec![end, end];
        self.command(
            rider,
            CommandSource::Ai,
            |ai, view, rng, effects, _, ctx| {
                ai.follow_exit_path(view, rider, rng, effects, ctx, path, container, true, false)
            },
        );
        if let (Some(m), Some(finder)) = (mover, self.pathfinder.as_mut()) {
            finder.update_goal(&m, end, crate::route::LAYER_GROUND);
        }
    }
    /// `OpenContain::onDie` with riders aboard (damage, kills and scatter).
    pub(super) fn contain_on_die(&mut self, index: usize) {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        if !self.riders(id).is_empty() {
            self.boundary(id, "transport: riders of a dying container not ported");
        }
    }
    /// `ActiveBody::attemptHealing`.
    fn heal_object(&mut self, index: usize, amount: f32, source: u32) {
        self.heal(index, amount, source);
    }
}
