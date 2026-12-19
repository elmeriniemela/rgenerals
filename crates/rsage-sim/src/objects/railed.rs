//! The railed transport (the GLA ferry): RailedTransportAIUpdate's waypoint legs,
//! RailedTransportDockUpdate's pull-inside and push-outside docking and
//! RailedTransportContain, from RailedTransportAIUpdate.cpp,
//! RailedTransportDockUpdate.cpp and RailedTransportContain.cpp.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
//!
//! See docs/TRANSPORT.md.
use super::*;
use crate::supply::{NONE, UNLOAD_ALL};

/// MAX_WAYPOINT_PATHS.
const MAX_WAYPOINT_PATHS: usize = 32;

/// RailedTransportAIUpdate's state: the `<Prefix>StartNN`/`<Prefix>EndNN` waypoint
/// pairs, the current leg and whether the transport is travelling it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RailedAi {
    prefix: String,
    paths: Vec<(usize, usize)>,
    current: Option<usize>,
    in_transit: bool,
    loaded: bool,
}
impl RailedAi {
    pub fn new(prefix: &str) -> Self {
        Self {
            prefix: prefix.into(),
            ..Default::default()
        }
    }
}

impl World {
    fn railed_ai(&mut self, id: u32) -> Option<&mut RailedAi> {
        let index = self.index(id)?;
        self.objects[index].as_mut().unwrap().railed.as_deref_mut()
    }
    fn waypoint_index(&self, name: &str) -> Option<usize> {
        self.waypoints.iter().position(|w| w.name == name)
    }
    /// RailedTransportAIUpdate::update's work before AIUpdateInterface::update:
    /// loadWaypointData on the first update.
    pub(super) fn railed_ai_load(&mut self, id: u32) {
        let Some(railed) = self.railed_ai(id) else {
            return;
        };
        if railed.loaded {
            return;
        }
        let prefix = railed.prefix.clone();
        let mut paths = vec![];
        for i in 0..MAX_WAYPOINT_PATHS {
            let start = self.waypoint_index(&format!("{prefix}Start{:02}", i + 1));
            let end = self.waypoint_index(&format!("{prefix}End{:02}", i + 1));
            if let (Some(start), Some(end)) = (start, end) {
                paths.push((start, end));
            }
        }
        let railed = self.railed_ai(id).unwrap();
        railed.paths = paths;
        railed.loaded = true;
    }
    /// The rest of RailedTransportAIUpdate::update after AIUpdateInterface::update:
    /// an ultra-accurate locomotor, the first leg to the closest end waypoint, and
    /// the end of a leg within 5 of its end waypoint or when the AI goes idle.
    pub(super) fn railed_ai_update(&mut self, id: u32) {
        let Some(railed) = self.railed_ai(id).cloned() else {
            return;
        };
        if let Some(loco) = self.locomotors.get_mut(&id) {
            loco.set_ultra_accurate(true);
        }
        let position = self.object(id).unwrap().position;
        if railed.current.is_none() && !railed.paths.is_empty() {
            // pickAndMoveToInitialLocation.
            let mut closest = None;
            let mut closest_distance = 99999999.9f32;
            for (i, &(_, end)) in railed.paths.iter().enumerate() {
                let at = self.waypoint_location(end);
                let d = (0..3)
                    .map(|k| (at[k] - position[k]).powi(2))
                    .sum::<f32>()
                    .sqrt();
                if d < closest_distance {
                    closest_distance = d;
                    closest = Some(i);
                }
            }
            let Some(closest) = closest else { return };
            self.railed_follow(id, railed.paths[closest].1);
            self.railed_ai(id).unwrap().current = Some(closest);
            self.railed_set_in_transit(id, true);
        }
        let railed = self.railed_ai(id).cloned().unwrap();
        if railed.in_transit
            && let Some(current) = railed.current
        {
            let at = self.waypoint_location(railed.paths[current].1);
            let distance = (0..3)
                .map(|k| (at[k] - position[k]).powi(2))
                .sum::<f32>()
                .sqrt();
            let idle = self
                .object(id)
                .and_then(|o| o.ai.as_ref())
                .is_some_and(|a| a.is_idle());
            if distance <= 5.0 || idle {
                self.railed_set_in_transit(id, false);
            }
        }
    }
    /// aiFollowWaypointPath(CMD_FROM_AI).
    fn railed_follow(&mut self, id: u32, waypoint: usize) {
        let mobile = self.is_mobile(self.object(id).unwrap());
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.follow_waypoint_path(
                view,
                id,
                rng,
                effects,
                ctx,
                waypoint,
                false,
                false,
                false,
                mobile,
                CommandSource::Ai,
            )
        });
    }
    /// setInTransit: the dock is open only while the transport waits.
    fn railed_set_in_transit(&mut self, id: u32, in_transit: bool) {
        if let Some(dock) = self.hub.get_mut().docks.get_mut(&id) {
            dock.set_open(!in_transit);
        }
        if let Some(railed) = self.railed_ai(id) {
            railed.in_transit = in_transit;
        }
    }
    fn railed_dock(&mut self, id: u32) -> Option<&mut crate::supply::Dock> {
        self.hub
            .get_mut()
            .docks
            .get_mut(&id)
            .filter(|d| d.spec.kind == crate::supply::DockKind::Railed)
    }
    /// The railed transport's dock state, for clients and tests.
    pub fn railed_dock_state(&self, id: u32) -> Option<(bool, crate::supply::Railed)> {
        let hub = self.hub.borrow();
        let dock = hub.docks.get(&id)?;
        (dock.spec.kind == crate::supply::DockKind::Railed).then_some((dock.is_open(), dock.railed))
    }
    /// MSG_EXECUTE_RAILED_TRANSPORT: AIGroup::groupExecuteRailedTransport.
    pub(super) fn group_execute_railed_transport(&mut self, members: &[u32]) {
        for &id in members {
            self.railed_execute(id);
        }
    }
    /// privateExecuteRailedTransport: unless loading or unloading, the next leg from
    /// its start waypoint.
    pub(super) fn railed_execute(&mut self, id: u32) {
        let allowed = {
            let Some(o) = self.object(id) else { return };
            o.ai.as_ref()
                .is_some_and(|a| a.railed_allowed(&View(self), id))
        };
        if !allowed || self.object(id).unwrap().railed.is_none() {
            return;
        }
        match self.railed_dock(id) {
            Some(d) if !d.loading_or_unloading() => {}
            _ => return,
        }
        let railed = self.railed_ai(id).unwrap();
        if railed.paths.is_empty() {
            return;
        }
        let next = railed.current.map_or(0, |c| c + 1);
        let next = if next >= railed.paths.len() { 0 } else { next };
        railed.current = Some(next);
        let start = railed.paths[next].0;
        self.railed_follow(id, start);
        self.railed_set_in_transit(id, true);
    }
    /// RailedTransportAIUpdate::privateEvacuate: the dock unloads everyone unless
    /// the transport is travelling, loading or unloading.
    pub(super) fn railed_evacuate(&mut self, id: u32) {
        if self.railed_ai(id).is_some_and(|r| r.in_transit) {
            return;
        }
        let Some(dock) = self.railed_dock(id) else {
            return;
        };
        if dock.loading_or_unloading() {
            return;
        }
        // unloadAll.
        dock.railed.unload_count = UNLOAD_ALL;
        self.railed_unload_next(id);
    }
    /// RailedTransportDockUpdate::action's start of a pull: the docker is deselected,
    /// held, unselectable and faces the dock.
    pub(super) fn railed_take_docker(&mut self, docker: u32, angle: f32) {
        let Some(index) = self.index(docker) else {
            return;
        };
        for selection in self.selections.values_mut() {
            selection.retain(|&o| o != docker);
        }
        let o = self.objects[index].as_mut().unwrap();
        o.unselectable = true;
        o.held = true;
        let _ = self.set_orientation(docker, angle);
    }
    /// RailedTransportDockUpdate::update after DockUpdate::update (the dock follows
    /// the moving transport here).
    pub(super) fn update_railed_dock(&mut self, id: u32) {
        let Some(o) = self.object(id) else { return };
        let position = o.position;
        let angle = self
            .partition
            .as_ref()
            .and_then(|p| p.entry(id))
            .map_or(o.angle, |e| e.angle);
        let Some(dock) = self.railed_dock(id) else {
            return;
        };
        dock.set_transform(position, angle);
        dock.update();
        self.railed_pull_in(id);
        self.railed_push_out(id);
    }
    /// The MOVING model condition the dock sets on a docker it slides, so it does not
    /// scoot along in its idle pose.
    fn set_dock_moving(&mut self, id: u32, on: bool) {
        if let Some(index) = self.index(id) {
            self.objects[index].as_mut().unwrap().conditions.dock_moving = on;
        }
    }
    /// doPullInDocking: the docker slides toward the dock's center and is contained
    /// within 6 of it.
    fn railed_pull_in(&mut self, id: u32) {
        let dock = self.railed_dock(id).unwrap();
        let (docking, rate, dock_position) = (
            dock.railed.docking,
            dock.railed.pull_per_frame,
            dock.position,
        );
        if docking == NONE {
            return;
        }
        let Some(docker) = self.object(docking) else {
            self.railed_dock(id).unwrap().railed.docking = NONE;
            return;
        };
        let at = docker.position;
        let v = normalized([0, 1, 2].map(|i| dock_position[i] - at[i]));
        let next = [at[0] + v[0] * rate, at[1] + v[1] * rate, at[2]];
        let _ = self.set_position(docking, next);
        self.set_dock_moving(docking, true);
        let distance_squared =
            (next[0] - dock_position[0]).powi(2) + (next[1] - dock_position[1]).powi(2);
        if distance_squared > 6.0 * 6.0 {
            return;
        }
        self.set_dock_moving(docking, false);
        let mut hub = self.hub.borrow_mut();
        hub.cancel(id, docking);
        drop(hub);
        self.railed_idle(docking);
        self.add_to_contain(id, docking);
        self.railed_dock(id).unwrap().railed.docking = NONE;
    }
    /// doPushOutDocking: the unloading rider slides out to the dock's exit position
    /// on the ground, then is released and walks to the DockWaiting07 bone.
    fn railed_push_out(&mut self, id: u32) {
        let dock = self.railed_dock(id).unwrap();
        let (unloading, rate) = (dock.railed.unloading, dock.railed.push_per_frame);
        if unloading == NONE {
            return;
        }
        let Some(unloader) = self.object(unloading) else {
            self.railed_unload_next(id);
            return;
        };
        let at = unloader.position;
        let mut dest = self.railed_dock(id).unwrap().exit_position(at);
        dest[2] = self.ground_height(dest[0], dest[1]);
        let v = normalized([0, 1, 2].map(|i| dest[i] - at[i]));
        let next = [at[0] + v[0] * rate, at[1] + v[1] * rate, dest[2]];
        let _ = self.set_position(unloading, next);
        self.set_dock_moving(unloading, true);
        let distance_squared: f32 = (0..3).map(|i| (dest[i] - next[i]).powi(2)).sum();
        if distance_squared > 3.0 * 3.0 {
            return;
        }
        self.set_dock_moving(unloading, false);
        let has_ai = self.object(unloading).unwrap().ai.is_some();
        self.railed_idle(unloading);
        let index = self.index(unloading).unwrap();
        let o = self.objects[index].as_mut().unwrap();
        o.held = false;
        o.unselectable = false;
        if has_ai {
            let target = self.railed_dock(id).unwrap().waiting_bone(6);
            let mobile = self.is_mobile(self.object(unloading).unwrap());
            self.command(
                unloading,
                CommandSource::Ai,
                |ai, view, rng, effects, _, ctx| {
                    ai.move_to_position(
                        view,
                        unloading,
                        rng,
                        effects,
                        ctx,
                        target,
                        mobile,
                        false,
                        CommandSource::Ai,
                    )
                },
            );
        }
        self.railed_unload_next(id);
    }
    /// unloadNext: the first rider leaves the contain at the transport's position
    /// and orientation, held, to be pushed out over PushOutsideDuration.
    fn railed_unload_next(&mut self, id: u32) {
        let dock = self.railed_dock(id).unwrap();
        dock.railed.unloading = NONE;
        if dock.railed.unload_count == 0 {
            return;
        }
        let Some(&rider) = self.riders(id).first() else {
            return;
        };
        self.remove_from_contain(id, rider, false);
        let container = self.object(id).unwrap();
        let (position, angle) = (container.position, container.angle);
        let _ = self.set_position(rider, position);
        let _ = self.set_orientation(rider, angle);
        if let Some(index) = self.index(rider) {
            self.objects[index].as_mut().unwrap().held = true;
        }
        let dock = self.railed_dock(id).unwrap();
        let exit = dock.exit_position(position);
        let mag = (0..3)
            .map(|i| (exit[i] - position[i]).powi(2))
            .sum::<f32>()
            .sqrt();
        dock.railed.push_per_frame = mag / dock.spec.push_frames as f32;
        dock.railed.unloading = rider;
        if dock.railed.unload_count != UNLOAD_ALL {
            dock.railed.unload_count -= 1;
        }
    }
    /// aiIdle(CMD_FROM_AI).
    fn railed_idle(&mut self, id: u32) {
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.idle(view, id, rng, effects, ctx, false, false, CommandSource::Ai)
        });
    }
    /// RailedTransportContain::onRemoving: the last rider out opens the dock.
    pub(super) fn railed_contain_removed(&mut self, container: u32) {
        if self.riders(container).is_empty()
            && let Some(dock) = self.hub.get_mut().docks.get_mut(&container)
        {
            dock.set_open(true);
        }
    }
    /// RailedTransportContain::isSpecificRiderFreeToExit: not while the dock is shut.
    pub(super) fn railed_dock_closed(&self, container: u32) -> bool {
        self.hub
            .borrow()
            .docks
            .get(&container)
            .is_some_and(|d| !d.is_open())
    }
}

/// Coord3D::normalize (a zero vector stays zero).
fn normalized(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length == 0.0 {
        return v;
    }
    v.map(|c| c / length)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::supply::{Dock, DockKind, DockSpec};
    use crate::triggers::Waypoint;

    fn world(ferry_ai: bool) -> World {
        let transport: contain::TransportData = serde_json::from_value(serde_json::json!({
            "slots": 10, "health_regen": 0.0, "damage_percent": 0.0,
            "allow_inside": ["INFANTRY", "VEHICLE"], "forbid_inside": [], "allow_allies": true,
            "allow_enemies": false, "allow_neutral": false, "exit_delay": 0,
            "exit_paths": 0, "go_aggressive": false, "reset_mood": false, "railed": true,
            "mux": {"death_types": [], "veterancy_levels": [],
                    "exempt_status": [], "required_status": []}
        }))
        .unwrap();
        let spec = |data| ModuleSpec {
            data,
            interfaces: MODULEINTERFACE_UPDATE,
            phase: Phase::Initial,
            construct: vec![],
            created: vec![],
            helper: false,
        };
        let mut modules = vec![spec(ModuleData::Transport {
            tag: "contain".into(),
            data: std::sync::Arc::new(transport),
        })];
        if ferry_ai {
            modules.push(spec(ModuleData::AiUpdate {
                tag: "ai".into(),
                dozer_bored_frames: None,
                dozer: None,
                forbid_player_commands: false,
                locomotor_sleep: crate::scheduler::SLEEP_FOREVER,
                force_idle_frames: 1,
                mood: None,
                turrets: vec![],
                jet: None,
                chinook: None,
                hack: None,
                deploy: None,
                assault: None,
                wander: false,
                deliver: false,
                script_delivery: None,
                railed: Some("Ferry".into()),
                flight_deck: false,
                transport: false,
            }));
        }
        let templates = vec![
            ThingTemplate {
                name: "Ferry".into(),
                kind_of: vec!["VEHICLE".into(), "BOAT".into()],
                modules,
                ..Default::default()
            },
            ThingTemplate {
                name: "Tank".into(),
                kind_of: vec!["VEHICLE".into()],
                transport_slots: 1,
                ..Default::default()
            },
        ];
        let setup = |id, unit: &str, at: [f32; 2]| Setup {
            id: Some(id),
            player: 2,
            unit: unit.into(),
            position: [at[0], at[1], 0.0],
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
            objects: vec![
                setup(1, "Ferry", [50.0, 50.0]),
                setup(2, "Tank", [60.0, 50.0]),
            ],
            ..Default::default()
        };
        let mut w = World::new(&s, templates.into(), "synthetic").unwrap();
        w.terrain = Some(Arc::new(
            crate::terrain::Terrain::new(16, 16, 0, vec![0; 256], vec![0; 32], vec![[15, 15]], 0)
                .unwrap(),
        ));
        let geometry = |major| crate::partition::Geometry {
            shape: crate::partition::Shape::Sphere,
            small: true,
            major,
            minor: major,
        };
        w.enable_partition(40.0, &[geometry(5.0), geometry(1.0)])
            .unwrap();
        let spec = Arc::new(DockSpec {
            kind: DockKind::Railed,
            approach_positions: 9,
            passthrough: true,
            starting_boxes: 0,
            delete_when_empty: false,
            ignore_docking_bones: false,
            enter: [10.0, 0.0, 0.0],
            dock: [0.0, 0.0, 0.0],
            exit: [30.0, 0.0, 0.0],
            waiting: (0..9).map(|i| [0.0, 10.0 * i as f32, 0.0]).collect(),
            major_radius: 5.0,
            bounding_radius: 5.0,
            full_heal_frames: 0.0,
            grant_stealth: 0,
            pull_frames: 10,
            push_frames: 10,
            tolerance: 400.0,
        });
        w.hub
            .get_mut()
            .docks
            .insert(1, Dock::new(spec, [50.0, 50.0, 0.0], 0.0, 2, 0));
        w
    }

    /// Source-derived RailedTransportDockUpdate and RailedTransportContain: a docker
    /// within ToleranceDistance is held, made unselectable and pulled in over
    /// PullInsideDuration until within 6 of the dock, then contained. Its rider
    /// cannot leave by itself (exitObjectViaDoor finds no dock), nor while the dock is
    /// shut; the evacuation pushes it out to the dock's exit position over
    /// PushOutsideDuration, releases it and opens the emptied dock. The slid object
    /// shows MOVING until it arrives.
    #[test]
    fn railed_dock_pulls_dockers_in_and_pushes_riders_out() {
        let mut w = world(false);
        let angle = w
            .railed_dock(1)
            .unwrap()
            .railed_action(2, [60.0, 50.0, 0.0])
            .unwrap();
        assert!((angle - std::f32::consts::PI).abs() < 1e-5);
        w.railed_take_docker(2, angle);
        assert!(w.object(2).unwrap().held && w.object(2).unwrap().unselectable);
        for _ in 0..3 {
            w.update_railed_dock(1);
        }
        assert!((w.object(2).unwrap().position[0] - 57.0).abs() < 1e-4);
        assert_eq!(w.contained_by(2), None);
        assert!(
            w.model_flags(2).contains(&"MOVING"),
            "slid in its moving pose"
        );
        w.update_railed_dock(1);
        assert_eq!(w.contained_by(2), Some(1), "within 6 of the dock");
        assert!(!w.model_flags(2).contains(&"MOVING"));
        assert_eq!(w.railed_dock_state(1).unwrap().1.docking, NONE);
        w.exit_via_door(1, 2);
        assert_eq!(w.contained_by(2), Some(1), "no rider leaves by the door");
        w.railed_dock(1).unwrap().set_open(false);
        assert!(!w.rider_free_to_exit(1, 2));
        w.railed_evacuate(1);
        assert_eq!(w.contained_by(2), None);
        assert!(w.railed_dock_state(1).unwrap().0, "the emptied dock opens");
        assert_eq!(w.railed_dock_state(1).unwrap().1.unloading, 2);
        assert!(w.object(2).unwrap().held);
        for _ in 0..8 {
            w.update_railed_dock(1);
        }
        assert!(w.object(2).unwrap().held, "still being pushed out");
        assert!(w.model_flags(2).contains(&"MOVING"));
        w.update_railed_dock(1);
        let o = w.object(2).unwrap();
        assert!(!o.held && !o.unselectable);
        assert!((o.position[0] - 77.0).abs() < 1e-3, "released within 3");
        assert_eq!(w.railed_dock_state(1).unwrap().1.unloading, NONE);
    }

    /// Source-derived Object::defect: a captured transport (OpenContain's default
    /// isKickOutOnCapture) drops its riders, which keep their owner.
    #[test]
    fn a_captured_transport_kicks_out_its_riders() {
        let mut w = world(false);
        w.add_to_contain(1, 2);
        assert_eq!(w.contained_by(2), Some(1));
        w.capture_object(1, 1, 0);
        assert_eq!(w.object(1).unwrap().actor.player, 1);
        assert_eq!(w.contained_by(2), None);
        assert!(w.riders(1).is_empty());
        assert_eq!(w.object(2).unwrap().actor.player, 2);
    }

    /// Source-derived RailedTransportAIUpdate: the first update loads the
    /// FerryStartNN/FerryEndNN pairs and heads for the closest end waypoint, a leg
    /// shuts the dock until it ends (here at once, as the immobile ferry stays idle),
    /// each execution takes the next leg's start (wrapping) unless the dock is loading,
    /// and the player may only execute or evacuate.
    #[test]
    fn railed_transport_cycles_its_waypoint_legs() {
        let mut w = world(true);
        let waypoint = |name: &str, position| Waypoint {
            position,
            name: name.into(),
            labels: Default::default(),
            links: vec![],
        };
        w.enable_waypoints(vec![
            waypoint("FerryStart01", [100.0, 50.0]),
            waypoint("FerryEnd01", [20.0, 50.0]),
            waypoint("FerryStart02", [20.0, 50.0]),
            waypoint("FerryEnd02", [100.0, 50.0]),
            waypoint("FerryStart04", [0.0, 0.0]),
        ]);
        w.railed_ai_load(1);
        w.railed_ai_update(1);
        let railed = |w: &World| w.object(1).unwrap().railed.as_deref().unwrap().clone();
        assert_eq!(railed(&w).paths, vec![(0, 1), (2, 3)]);
        assert_eq!(railed(&w).current, Some(0), "FerryEnd01 is closest");
        assert!(!railed(&w).in_transit, "the idle ferry ends its leg");
        assert!(w.railed_dock_state(1).unwrap().0);
        w.railed_execute(1);
        assert_eq!(railed(&w).current, Some(1));
        assert!(railed(&w).in_transit);
        assert!(!w.railed_dock_state(1).unwrap().0, "shut while in transit");
        w.railed_ai_update(1);
        w.railed_execute(1);
        assert_eq!(railed(&w).current, Some(0), "the legs wrap");
        w.railed_ai_update(1);
        w.railed_dock(1).unwrap().railed.docking = 2;
        w.railed_execute(1);
        assert_eq!(railed(&w).current, Some(0), "not while loading");
        let ai = w.object(1).unwrap().ai.as_ref().unwrap();
        assert!(!ai.allowed(&View(&w), 1, false, CommandSource::Player));
        assert!(ai.allowed(&View(&w), 1, false, CommandSource::Script));
    }
}
