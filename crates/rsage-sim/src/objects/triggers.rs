//! Trigger areas in the world: object entered/exited tracking, the frame objects last
//! changed areas (GameLogic::updateObjectsChangedTriggerAreas), skirmish name
//! qualification and the TEAM_GUARD_AREA command path.
use super::*;
use crate::scripts::Engine;
use crate::triggers::{TriggerArea, Waypoint};

/// Scripts.h skirmish perimeter names.
const MY_INNER_PERIMETER: &str = "[Skirmish]MyInnerPerimeter";
const MY_OUTER_PERIMETER: &str = "[Skirmish]MyOuterPerimeter";
const ENEMY_INNER_PERIMETER: &str = "[Skirmish]EnemyInnerPerimeter";
const ENEMY_OUTER_PERIMETER: &str = "[Skirmish]EnemyOuterPerimeter";
const INNER_PERIMETER: &str = "InnerPerimeter";
const OUTER_PERIMETER: &str = "OuterPerimeter";
/// Scripts.h THIS_TEAM.
const THIS_TEAM: &str = "<This Team>";
/// GUARDMODE_NORMAL.
const GUARDMODE_NORMAL: u8 = 0;

impl World {
    /// The map's polygon triggers in list order. Objects already placed take their
    /// current position as their first position change.
    pub fn enable_trigger_areas(&mut self, areas: Vec<TriggerArea>) -> Result<(), String> {
        if self.tick != 0 || self.trigger_areas.is_some() {
            return Err("trigger areas are set once on a fresh world".into());
        }
        if areas.iter().any(|a| a.points.len() < 2) {
            return Err("a trigger area needs at least two points".into());
        }
        self.trigger_areas = Some(areas.into());
        for index in 0..self.objects.len() {
            self.trigger_moved(index);
        }
        Ok(())
    }
    /// The map's waypoints in TerrainLogic's list order.
    pub fn enable_waypoints(&mut self, waypoints: Vec<Waypoint>) {
        self.waypoints = waypoints.into();
    }
    /// Read-only map waypoint topology for clients (including scripted cameras).
    pub fn waypoints(&self) -> &[Waypoint] {
        &self.waypoints
    }
    /// TerrainLogic::getClosestWaypointOnPath: labels compare without case; the
    /// first of equally close waypoints wins.
    pub(super) fn closest_waypoint_on_path(&self, pos: [f32; 3], label: &str) -> Option<usize> {
        if label.is_empty() {
            return None;
        }
        let mut closest: Option<(usize, f32)> = None;
        for (i, w) in self.waypoints.iter().enumerate() {
            if !w.labels.iter().any(|l| l.eq_ignore_ascii_case(label)) {
                continue;
            }
            let [x, y] = w.position;
            let d = (x - pos[0]) * (x - pos[0]) + (y - pos[1]) * (y - pos[1]);
            if closest.is_none_or(|(_, best)| d < best) {
                closest = Some((i, d));
            }
        }
        closest.map(|(i, _)| i)
    }
    /// A waypoint's location snapped to the terrain.
    pub(super) fn waypoint_location(&self, index: usize) -> [f32; 3] {
        let [x, y] = self.waypoints[index].position;
        [x, y, self.ground_height(x, y)]
    }
    pub fn trigger_areas(&self) -> Option<&[TriggerArea]> {
        self.trigger_areas.as_deref()
    }
    /// Projectiles and inert objects neither trigger areas nor count as unit changes.
    fn tracks_triggers(&self, index: usize) -> bool {
        self.objects[index].as_ref().is_some_and(|o| {
            let t = &self.templates[o.template];
            !t.is_kind_of("PROJECTILE") && !t.is_kind_of("INERT")
        })
    }
    /// setTriggerAreaFlagsForChangeInPosition.
    pub(super) fn trigger_moved(&mut self, index: usize) {
        let Some(areas) = self.trigger_areas.clone() else {
            return;
        };
        if !self.tracks_triggers(index) {
            return;
        }
        let now = self.tick;
        let o = self.objects[index].as_mut().unwrap();
        if o.triggers.moved(&areas, o.position, now) {
            self.triggers_changed = now;
            // Team::setEnteredExited.
            if let Some(t) = o.team_instance
                && let Some(teams) = self.teams.as_mut()
            {
                teams.instances[t as usize].entered_or_exited = true;
            }
        }
    }
    /// The Object constructor and destructor's updateObjectsChangedTriggerAreas.
    /// The script engine's notifyOfObjectCreationOrDestruction too.
    pub(super) fn trigger_object_changed(&mut self, index: usize) {
        if self.tracks_triggers(index) {
            self.object_count_changed = self.tick;
            if self.trigger_areas.is_some() {
                self.triggers_changed = self.tick;
            }
        }
    }
    pub(super) fn hash_triggers(&self, crc: &mut rsage_compat::checksum::Crc) {
        if self.trigger_areas.is_none() {
            return;
        }
        crc.update(b"trigger-flags-v1");
        crc.update(&self.triggers_changed.to_le_bytes());
        for o in self.objects() {
            o.triggers.hash_state(crc);
        }
    }
    /// getCenterPoint (with the ground height) and getRadius.
    pub(super) fn trigger_area_shape(&self, area: usize) -> Option<([f32; 3], f32)> {
        let a = self.trigger_areas.as_ref()?.get(area)?;
        let [x, y] = a.center();
        Some(([x, y, self.ground_height(x, y)], a.radius()))
    }
    pub(super) fn triggers_changed(&self) -> u32 {
        self.triggers_changed
    }
    /// ScriptEngine::getQualifiedTriggerAreaByName, then TerrainLogic's first match.
    pub(super) fn qualified_trigger_area(&self, current: u32, name: &str) -> Option<usize> {
        let start = |player: u32| {
            self.players
                .as_ref()
                .and_then(|r| r.player(player))
                .map(|p| p.start_index.unwrap_or(0) as i32 + 1)
        };
        let name = match name {
            MY_INNER_PERIMETER | MY_OUTER_PERIMETER => {
                if current == 0 {
                    return None;
                }
                let base = if name == MY_INNER_PERIMETER {
                    INNER_PERIMETER
                } else {
                    OUTER_PERIMETER
                };
                format!("{base}{}", start(current)?)
            }
            ENEMY_INNER_PERIMETER | ENEMY_OUTER_PERIMETER => {
                // Player::getCurrentEnemy; without one the index stays -1.
                let index = (current != 0)
                    .then(|| self.ai_enemy(current))
                    .flatten()
                    .and_then(start)
                    .unwrap_or(-1);
                let base = if name == ENEMY_INNER_PERIMETER {
                    INNER_PERIMETER
                } else {
                    OUTER_PERIMETER
                };
                format!("{base}{index}")
            }
            name => name.to_string(),
        };
        self.trigger_areas
            .as_ref()?
            .iter()
            .position(|a| a.name == name)
    }
    /// ScriptEngine::getTeamNamed: the calling team, then the condition team.
    pub(super) fn script_team(&self, engine: &Engine, name: &str) -> Option<u32> {
        if name == THIS_TEAM {
            return engine.calling_team.or(engine.condition_team);
        }
        let registry = self.players.as_ref()?;
        // A challenge's "teamThePlayer" is the local player's default team.
        if name == super::scripts::TEAM_THE_PLAYER && registry.challenge {
            let local = self.local_player()?;
            let team = registry.player(local)?.default_team;
            let t = &self.teams.as_ref()?.instances[team];
            return (t.active && !t.removed).then_some(team as u32);
        }
        let system = self.teams.as_ref()?;
        for team in [engine.calling_team, engine.condition_team]
            .into_iter()
            .flatten()
        {
            let prototype = system.instances[team as usize].prototype;
            if registry.teams[prototype].name == name {
                return Some(team);
            }
        }
        let prototype = registry.team(name)?;
        if registry.teams[prototype].singleton {
            let t = &system.instances[prototype];
            return (t.active && !t.removed).then_some(prototype as u32);
        }
        // TeamPrototype::getFirstItemIn_TeamInstanceList: the newest instance.
        system
            .instances
            .iter()
            .enumerate()
            .rev()
            .find(|(_, t)| t.prototype == prototype && !t.removed)
            .map(|(i, _)| i as u32)
    }
    /// ScriptActions::doTeamGuardArea → AIGroup::groupGuardArea → aiGuardArea for
    /// every member with an AI (CMD_FROM_SCRIPT is not a player command).
    pub(super) fn team_guard_area(
        &mut self,
        engine: &Engine,
        current: u32,
        team: &str,
        area: &str,
    ) {
        let Some(area) = self.qualified_trigger_area(current, area) else {
            return;
        };
        let Some(instance) = self.script_team(engine, team) else {
            return;
        };
        let Some((center, _)) = self.trigger_area_shape(area) else {
            return;
        };
        for id in self.team_members(instance) {
            if self.object(id).unwrap().ai.is_none() {
                continue;
            }
            // aiGuardArea through the jet's and Hacker's aiDoCommand.
            let cmd = JetCommand::GuardArea(area, center);
            let source = CommandSource::Script;
            if !self.jet_gate(id, source, cmd) && !self.hack_gate(id, source, cmd) {
                self.guard_area_order(id, area, center);
            }
        }
    }
    /// `privateGuardArea` for one object (scripts only).
    pub(super) fn guard_area_order(&mut self, id: u32, area: usize, center: [f32; 3]) {
        let Some(o) = self.object(id) else { return };
        let t = &self.templates[o.template];
        let mobile = self.is_mobile(o) && !t.is_kind_of("PROJECTILE");
        self.command(
            id,
            CommandSource::Script,
            |ai, view, rng, effects, _, ctx| {
                ai.guard_area(
                    view,
                    id,
                    rng,
                    effects,
                    ctx,
                    area,
                    center,
                    GUARDMODE_NORMAL,
                    mobile,
                )
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::players::{Kind, Player, Registry, Team};

    fn area(name: &str, lo: i32, hi: i32) -> TriggerArea {
        TriggerArea {
            name: name.into(),
            points: vec![[lo, lo, 0], [hi, lo, 0], [hi, hi, 0], [lo, hi, 0]],
        }
    }
    fn world() -> World {
        let player = |id, name: &str, start, default_team| Player {
            id,
            name: name.into(),
            key: name.into(),
            display_name: None,
            faction: String::new(),
            side: String::new(),
            base_side: String::new(),
            beacon: None,
            playable: true,
            kind: Kind::Computer,
            skirmish: true,
            difficulty: Default::default(),
            start_index: start,
            default_team,
        };
        let team = |name: &str, owner| Team {
            name: name.into(),
            owner,
            singleton: true,
            attitude: 0,
        };
        let setup = |id, unit: &str| Setup {
            id: Some(id),
            player: 2,
            unit: unit.into(),
            position: [5.5, 5.5, 0.0],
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
            rules: RULES.into(),
            content_fingerprint: "synthetic".into(),
            seed: 7,
            tick_limit: 10,
            objects: vec![setup(1, "Rock"), setup(2, "Shell")],
            players: Some(Registry {
                relationships: Default::default(),
                local: None,
                challenge: false,
                single_player: false,
                max_beacons: 0,
                players: vec![player(1000, "", None, 0), player(2, "ai1", Some(1), 1)],
                teams: vec![team("team", 1000), team("teamai1", 2)],
            }),
            ..Default::default()
        };
        let template = |name: &str, kind: &str| ThingTemplate {
            name: name.into(),
            kind_of: vec![kind.into()],
            ..Default::default()
        };
        let templates = vec![
            template("Rock", "IMMOBILE"),
            template("Shell", "PROJECTILE"),
        ];
        World::new(&s, templates.into(), "synthetic").unwrap()
    }

    #[test]
    fn skirmish_names_qualify_by_start_index_and_missing_names_do_nothing() {
        let mut w = world();
        let areas = vec![
            area("InnerPerimeter2", 0, 10),
            area("OuterPerimeter2", 0, 20),
            area("InnerPerimeter-1", 0, 30),
            area("CombatZone", 0, 40),
            area("CombatZone", 0, 50),
        ];
        w.enable_trigger_areas(areas).unwrap();
        assert!(w.enable_trigger_areas(vec![]).is_err());
        let q = |current, name| w.qualified_trigger_area(current, name);
        assert_eq!(q(2, MY_INNER_PERIMETER), Some(0));
        assert_eq!(q(2, MY_OUTER_PERIMETER), Some(1));
        // No current player: "My" names do not resolve.
        assert_eq!(q(0, MY_INNER_PERIMETER), None);
        // No current enemy: the index stays -1.
        assert_eq!(q(2, ENEMY_INNER_PERIMETER), Some(2));
        assert_eq!(q(2, ENEMY_OUTER_PERIMETER), None);
        // Plain names match the first area in list order.
        assert_eq!(q(2, "CombatZone"), Some(3));
        assert_eq!(q(2, "Missing"), None);
        let engine = Engine::default();
        w.team_guard_area(&engine, 2, THIS_TEAM, MY_INNER_PERIMETER);
        w.team_guard_area(&engine, 2, "teamai1", "Missing");
        assert_eq!(w.object(1).unwrap().position, [5.5, 5.5, 0.0]);
    }

    #[test]
    fn area_changes_mark_the_frame_and_skip_projectiles() {
        let mut w = world();
        w.enable_trigger_areas(vec![area("a", 0, 10)]).unwrap();
        let shape = w.trigger_area_shape(0).unwrap();
        assert_eq!(shape.0[..2], [5.0, 5.0]);
        w.step(|_| {});
        w.step(|_| {});
        assert_eq!(w.triggers_changed(), 0);
        // A projectile leaving the area changes nothing.
        w.set_position(2, [50.0, 50.0, 0.0]).unwrap();
        w.set_position(2, [51.0, 50.0, 0.0]).unwrap();
        assert_eq!(w.triggers_changed(), 0);
        // The rock's exit is seen on its next integer move.
        w.set_position(1, [50.0, 50.0, 0.0]).unwrap();
        assert_eq!(w.triggers_changed(), 0);
        w.set_position(1, [51.0, 50.0, 0.0]).unwrap();
        assert_eq!(w.triggers_changed(), 2);
        w.step(|_| {});
        w.destroy(2).unwrap();
        assert_eq!(w.triggers_changed(), 2);
        w.destroy(1).unwrap();
        assert_eq!(w.triggers_changed(), 3);
    }
}
