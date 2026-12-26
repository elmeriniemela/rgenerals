//! ScriptEngine::newMap/update/executeScript/evaluateConditions/executeActions over
//! the world: a condition this subset does not port stops that script for the frame
//! (neither branch runs) and is reported; an unported action is reported and skipped.
use super::*;
use crate::scripts::{Action, Condition, Engine, List, NamedAreaTest, UiRequest};

const LOGICFRAMES_PER_SECOND: u32 = 30;

const THIS_PLAYER: &str = "<This Player>";
const THIS_PLAYER_ENEMY: &str = "<This Player's Enemy>";
const THIS_OBJECT: &str = "<This Object>";
/// Scripts.h LOCAL_PLAYER.
const LOCAL_PLAYER: &str = "<Local Player>";
/// Scripts.h THE_PLAYER and TEAM_THE_PLAYER.
const THE_PLAYER: &str = "ThePlayer";
pub(super) const TEAM_THE_PLAYER: &str = "teamThePlayer";

enum Counted {
    /// Not a cached condition.
    No,
    /// A parameter is missing: false, the cache untouched.
    Invalid,
    Cached(bool),
    /// Evaluate and cache the answer.
    Stale,
}

pub(super) enum Eval {
    Value(bool),
    /// The condition (or the unported part it reached), by name.
    Unported(String),
}

impl World {
    /// ScriptEngine::newMap: checkConditionsForTeamNames gives every delayed script a
    /// random first frame within two seconds, in side order.
    pub fn enable_scripts(&mut self, lists: Vec<List>) -> Result<(), String> {
        let registry = self.players.clone().ok_or("scripts need players")?;
        let mut engine = Engine {
            lists,
            ..Default::default()
        };
        for list in &mut engine.lists {
            if registry.player(list.player).is_none() {
                return Err(format!("script list for unknown player {}", list.player));
            }
            let groups = list.groups.iter_mut().flat_map(|g| g.scripts.iter_mut());
            for script in list.scripts.iter_mut().chain(groups) {
                script.frame_to_evaluate = if script.delay_seconds > 0 {
                    self.random.logic.int(0, 2 * LOGICFRAMES_PER_SECOND as i32) as u32
                } else {
                    0
                };
            }
        }
        self.scripts = Some(Box::new(engine));
        Ok(())
    }
    /// The music tracks' play lengths for MUSIC_TRACK_HAS_COMPLETED (milliseconds).
    pub fn set_music_lengths(&mut self, lengths: Vec<(String, u32)>) {
        if let Some(engine) = &mut self.scripts {
            engine.music_lengths = lengths;
        }
    }
    /// The speech and sound events' play lengths for HAS_FINISHED_SPEECH/AUDIO.
    pub fn set_audio_lengths(&mut self, lengths: Vec<(String, u32)>) {
        if let Some(engine) = &mut self.scripts {
            engine.audio_lengths = lengths;
        }
    }
    pub fn script_engine(&self) -> Option<&Engine> {
        self.scripts.as_deref()
    }
    /// `Network::setSawCRCMismatch`'s logic part: `closeWindows(TRUE)` drops the open
    /// message window and `startEndGameTimer` ends the game. (Its window suppression
    /// never holds: doVictory and doDefeat call `closeWindows(FALSE)` first.)
    pub fn crc_mismatch(&mut self) {
        if let Some(engine) = &mut self.scripts {
            engine.ending.window = None;
            engine.ending.end_timer = Some(crate::scripts::FRAMES_TO_SHOW_WIN_LOSE_MESSAGE);
        }
    }
    /// `ScriptEngine::getBreezeInfo`.
    pub fn breeze(&self) -> crate::scripts::Breeze {
        self.scripts.as_ref().map(|e| e.breeze).unwrap_or_default()
    }
    /// ScriptEngine::update: countdown timers, then each side's scripts and active,
    /// non-subroutine groups.
    pub(super) fn update_scripts(&mut self) {
        let Some(mut engine) = self.scripts.take() else {
            return;
        };
        // ScriptEngine::update: the close-window and end-game countdowns, then no
        // script runs while the game is ending.
        let ending = &mut engine.ending;
        if let Some(t) = ending.close_timer.as_mut().filter(|t| **t > 0) {
            *t -= 1;
            if *t < 1 {
                ending.window = None;
                ending.close_timer = None;
            }
        }
        if let Some(t) = ending.end_timer.as_mut().filter(|t| **t > 0) {
            *t -= 1;
        }
        if let Some(f) = engine.fade.as_mut()
            && !f.update()
        {
            engine.fade = None;
        }
        let ending = &mut engine.ending;
        if ending.end_timer.is_some() {
            self.scripts = Some(engine);
            return;
        }
        for c in engine.counters.iter_mut().filter(|c| c.timer) {
            if c.value >= 0 {
                c.value -= 1;
            }
        }
        for l in 0..engine.lists.len() {
            let player = engine.lists[l].player;
            for s in 0..engine.lists[l].scripts.len() {
                if !engine.lists[l].scripts[s].subroutine {
                    self.execute_script(&mut engine, player, (l, None, s));
                }
            }
            for g in 0..engine.lists[l].groups.len() {
                let group = &engine.lists[l].groups[g];
                if !group.active || group.subroutine {
                    continue;
                }
                for s in 0..engine.lists[l].groups[g].scripts.len() {
                    if !engine.lists[l].groups[g].scripts[s].subroutine {
                        self.execute_script(&mut engine, player, (l, Some(g), s));
                    }
                }
            }
        }
        self.update_authored_team_states(&mut engine);
        self.update_sequential_scripts(&mut engine);
        self.scripts = Some(engine);
    }
    fn execute_script(
        &mut self,
        engine: &mut Engine,
        player: u32,
        at: (usize, Option<usize>, usize),
    ) {
        let difficulty = engine.lists[at.0].difficulty;
        let script = engine.script(at);
        let allowed = script.allows_difficulty(difficulty);
        if !script.active || !allowed || self.tick < script.frame_to_evaluate {
            return;
        }
        if script.delay_seconds > 0 {
            let frame = self.tick + script.delay_seconds as u32 * LOGICFRAMES_PER_SECOND;
            engine.script_mut(at).frame_to_evaluate = frame;
        }
        let script = engine.script(at).clone();
        let saved = engine.condition_team.take();
        let instances = self.condition_team_instances(&script);
        if instances.is_empty()
            && let Some(value) = self.evaluate_script_terms(engine, player, &script)
        {
            if value {
                self.fire_script(engine, player, &script);
            } else if !script.false_actions.is_empty() {
                self.execute_actions(engine, player, &script.false_actions);
            }
            if script.one_shot && (value || !script.false_actions.is_empty()) {
                engine.script_mut(at).active = false;
            }
        }
        // Each instance of the condition team in turn; a one-shot script still runs
        // for the rest, and its false actions never deactivate it here.
        for instance in instances {
            if self.teams.as_ref().unwrap().instances[instance as usize].removed {
                continue;
            }
            engine.condition_team = Some(instance);
            match self.evaluate_script_terms(engine, player, &script) {
                Some(true) => {
                    self.fire_script(engine, player, &script);
                    if script.one_shot {
                        engine.script_mut(at).active = false;
                    }
                }
                Some(false) => self.execute_actions(engine, player, &script.false_actions),
                None => {}
            }
        }
        engine.condition_team = saved;
    }
    fn fire_script(&mut self, engine: &mut Engine, player: u32, script: &crate::scripts::Script) {
        if !script.actions.is_empty() {
            engine.fired.push((self.tick, player, script.name.clone()));
            self.execute_actions(engine, player, &script.actions);
        }
    }
    /// checkConditionsForTeamNames: the conditions' last named singleton team (or one
    /// with teamMaxInstances under 2), unless a team with more instances is named,
    /// whose first such name wins. executeScript then evaluates the script once per
    /// existing instance, newest first, as the condition team.
    fn condition_team_instances(&self, script: &crate::scripts::Script) -> Vec<u32> {
        let (Some(registry), Some(system)) = (self.players.as_ref(), self.teams.as_ref()) else {
            return vec![];
        };
        let (mut single, mut multi) = (None, None);
        for name in script.conditions.iter().flatten().filter_map(|c| c.team()) {
            let Some(prototype) = registry.team(name) else {
                continue;
            };
            if registry.teams[prototype].singleton || system.specs[prototype].max_instances < 2 {
                single = Some(prototype);
            } else if multi.is_none() {
                multi = Some(prototype);
            }
        }
        let Some(prototype) = multi.or(single) else {
            return vec![];
        };
        (0..system.instances.len() as u32)
            .rev()
            .filter(|&i| {
                let t = &system.instances[i as usize];
                t.prototype == prototype && !t.removed
            })
            .collect()
    }
    pub(super) fn evaluate_script_terms(
        &mut self,
        engine: &mut Engine,
        player: u32,
        script: &crate::scripts::Script,
    ) -> Option<bool> {
        let mut value = false;
        for (t, term) in script.conditions.iter().enumerate() {
            if term.is_empty() {
                continue;
            }
            let mut and = true;
            for (i, c) in term.iter().enumerate() {
                match self.evaluate_condition(engine, player, (&script.name, t, i), c) {
                    Eval::Value(true) => {}
                    Eval::Value(false) => {
                        and = false;
                        break;
                    }
                    Eval::Unported(name) => {
                        self.script_boundary(engine, "condition", &name);
                        return None;
                    }
                }
            }
            if and {
                value = true;
                break;
            }
        }
        Some(value)
    }
    fn script_boundary(&mut self, engine: &mut Engine, kind: &str, name: &str) {
        let note = format!("{kind} {name}");
        if !engine.unported.iter().any(|(n, _)| *n == note) {
            self.boundary(0, format!("script: unported {note}"));
            engine.unported.push((note, self.tick));
        }
    }
    /// ThePlayerList->getLocalPlayer() when it plays (not the replay observer).
    pub fn local_player(&self) -> Option<u32> {
        let registry = self.players.as_ref()?;
        if registry.local.is_some() {
            return registry.local;
        }
        registry
            .players
            .iter()
            .find(|p| p.kind == crate::players::Kind::Human)
            .filter(|p| p.faction != "FactionObserver")
            .map(|p| p.id)
    }
    /// getPlayerFromAsciiString.
    /// The players a vision call affects: the named player, or with none every
    /// human player. (The original's waypoint calls AND an uninitialized mask with
    /// the human players' masks; this takes the evident intent.)
    fn vision_players(&self, current: u32, side: &str) -> Vec<u32> {
        let named = (!side.is_empty())
            .then(|| self.script_player(current, side))
            .flatten();
        match named {
            Some(p) => vec![p],
            None => self.players.as_ref().map_or_default(|r| {
                r.players
                    .iter()
                    .filter(|p| p.kind == crate::players::Kind::Human)
                    .map(|p| p.id)
                    .collect()
            }),
        }
    }
    /// `doNamedMapReveal` / `undoNamedMapReveal`: a lasting look for the reveal's
    /// player at its waypoint, if both still resolve.
    fn named_reveal(&mut self, engine: &Engine, current: u32, name: &str, look: bool) {
        let Some(r) = engine.named_reveals.iter().find(|r| r.name == name) else {
            return;
        };
        let Some(w) = self.waypoint_named(&r.waypoint) else {
            return;
        };
        let Some(player) = self.script_player(current, &r.player) else {
            return;
        };
        let at = self.waypoints[w].position;
        if let Some(shroud) = self.shroud.as_mut() {
            if look {
                shroud.reveal(at, r.radius, &[player]);
            } else {
                shroud.undo_reveal(at, r.radius, &[player]);
            }
        }
    }
    /// A body's last damage came from a source of the types: its recorded template,
    /// else the source object's.
    fn attacked_by_type(&self, o: &Object, types: &[String]) -> bool {
        if !o.has_body {
            return false;
        }
        let template = o.last_damage_template.or_else(|| {
            o.last_damage_source
                .and_then(|s| self.object(s))
                .map(|a| a.template)
        });
        template.is_some_and(|t| types.contains(&self.templates[t].name))
    }
    /// evaluateNamedDiscovered: not held, not stealthed unless detected or disguised,
    /// and at least partly clear to the player (getShroudedStatus CLEAR or
    /// PARTIAL_CLEAR).
    pub(super) fn discovered_by(&self, o: &Object, player: u32) -> bool {
        if o.held || (o.stealthed && self.tick >= o.detected_until && o.disguised.is_none()) {
            return false;
        }
        self.partly_clear_to(o.actor.id, player)
    }
    /// ContainModuleInterface::getPlayerWhoEntered as this script pass sees it.
    pub(super) fn player_who_entered(&self, o: &Object) -> Option<u32> {
        let (player, pass) = o.contain.as_ref()?.entered?;
        (pass == self.tick).then_some(player)
    }
    /// evaluateEnemySighted / evaluateTypeSighted: another object within `o`'s vision
    /// range (2-D from centres) that is alive, not stealthed unless detected or
    /// disguised, on the same map status, controlled by `player`, and either in
    /// `relation` to `o` (ENEMIES 0, NEUTRAL 1, ALLIES 2) or of one of `types`.
    fn sighted(
        &self,
        o: &Object,
        player: u32,
        relation: Option<i32>,
        types: Option<&[String]>,
    ) -> bool {
        use crate::players::Relationship;
        let range = o
            .vision_range
            .unwrap_or(self.templates[o.template].vision_range)
            * o.sight_scalar;
        let off = self.off_map(o.position);
        self.objects().any(|them| {
            if them.actor.id == o.actor.id
                || them.actor.player != player
                || World::effectively_dead(them)
                || self.off_map(them.position) != off
                || (them.stealthed && self.tick >= them.detected_until && them.disguised.is_none())
            {
                return false;
            }
            let d = rgenerals_compat::numeric::hypot(
                them.position[0] - o.position[0],
                them.position[1] - o.position[1],
            );
            if d > range {
                return false;
            }
            if let Some(relation) = relation {
                let want = match relation {
                    0 => Relationship::Enemies,
                    1 => Relationship::Neutral,
                    _ => Relationship::Allies,
                };
                if self.object_relationship(o, them) != want {
                    return false;
                }
            }
            types.is_none_or(|t| t.contains(&self.templates[them.template].name))
        })
    }
    /// `getCompletedWaypoint` carries one of the path's labels (case-sensitive).
    fn reached_path_end(&self, o: &Object, path: &str) -> bool {
        o.ai.as_ref()
            .and_then(|ai| ai.completed_waypoint())
            .is_some_and(|w| self.waypoints[w].labels.iter().any(|l| l == path))
    }
    pub(super) fn script_player(&self, current: u32, side: &str) -> Option<u32> {
        let registry = self.players.as_ref()?;
        match side {
            THIS_PLAYER => (current != 0).then_some(current),
            // ThePlayerList->getLocalPlayer(); a challenge map's "ThePlayer" too.
            LOCAL_PLAYER => self.local_player(),
            THE_PLAYER if registry.challenge => self.local_player(),
            THIS_PLAYER_ENEMY => (current != 0)
                .then(|| self.skirmish_enemy(current))
                .flatten(),
            name => registry
                .players
                .iter()
                .find(|p| p.key == name)
                .map(|p| p.id),
        }
    }
    /// ScriptEngine::getSkirmishEnemyPlayer: the AI's current enemy, else the first
    /// human player (in a challenge, not the dummy "ThePlayer").
    pub(super) fn skirmish_enemy(&self, current: u32) -> Option<u32> {
        if let Some(enemy) = self.ai_enemy(current) {
            return Some(enemy);
        }
        let registry = self.players.as_ref()?;
        registry
            .players
            .iter()
            .filter(|p| !(registry.challenge && p.key == THE_PLAYER))
            .find(|p| p.kind == crate::players::Kind::Human)
            .map(|p| p.id)
    }
    /// Player::countObjectsByThingTemplate (dead included, under construction not;
    /// equivalent templates count).
    pub(super) fn count_player_objects(&self, player: u32, types: &[String]) -> i32 {
        let sites = self.construction.as_ref().map(|c| &c.report.sites);
        let types = self.templates_named(types);
        self.objects()
            .filter(|o| o.actor.player == player)
            .filter(|o| types.iter().any(|&t| self.equivalent(o.template, t)))
            .filter(|o| {
                !sites
                    .and_then(|s| s.get(&o.actor.id))
                    .is_some_and(|s| s.under_construction)
            })
            .count() as i32
    }
    /// updateObjValuesFromMapProperties' objectAggressiveness: setAttitude on the AI.
    pub fn set_attitude(&mut self, id: u32, attitude: i8) {
        if let Some(ai) = self
            .index(id)
            .and_then(|i| self.objects[i].as_mut().unwrap().ai.as_mut())
        {
            ai.set_attitude(attitude);
        }
    }
    /// ScriptEngine::createNamedCache for a map object named at load, called in
    /// creation order: the cache walks GameLogic's object list newest first, so of two
    /// map objects sharing a name the later one answers to it. A map object whose
    /// objectName is empty stays unnamed.
    pub fn name_object(&mut self, id: u32, name: &str) {
        if name.is_empty() {
            return;
        }
        self.named.insert(0, (name.into(), id));
    }
    /// ScriptEngine::addObjectToCache: a name held by a destroyed object passes to
    /// `id`; one a living object holds stays with it.
    pub(super) fn cache_object_name(&mut self, id: u32, name: &str) {
        if name.is_empty() {
            return;
        }
        match self.named.iter().position(|(n, _)| n == name) {
            Some(i) if self.object(self.named[i].1).is_none() => self.named[i].1 = id,
            Some(_) => {}
            None => self.named.push((name.into(), id)),
        }
    }
    /// ScriptEngine::transferObjectName: the source's map name now names `to`.
    pub(super) fn transfer_object_name(&mut self, from: u32, to: u32) {
        for (_, id) in &mut self.named {
            if *id == from {
                *id = to;
            }
        }
    }
    /// The ID a map or script name (`objectName`, CREATE_NAMED_*) was given, while
    /// that object lives.
    pub fn object_named(&self, name: &str) -> Option<u32> {
        self.unit_named(name).map(|o| o.actor.id)
    }
    /// getUnitNamed: <This Object> is the calling or condition object, which only
    /// build-list and object sequential scripts set (neither is ported); a destroyed
    /// object's name stays cached without its object.
    pub(super) fn unit_named(&self, name: &str) -> Option<&Object> {
        if name == THIS_OBJECT {
            return None;
        }
        let (_, id) = self.named.iter().find(|(n, _)| n == name)?;
        self.object(*id)
    }
    /// ActiveBody::getInitialHealth: the body's InitialHealth.
    pub(super) fn initial_health(&self, o: &Object) -> f32 {
        if let Some(initial) = o.initial_health {
            return initial;
        }
        self.templates[o.template]
            .modules
            .iter()
            .find_map(|m| match &m.data {
                ModuleData::ActiveBody { initial_health, .. } => Some(*initial_health),
                _ => None,
            })
            .unwrap_or(0.0)
    }
    /// countObjectsByThingTemplate(ignoreDead): living, finished objects.
    fn count_living_objects(&self, player: u32, types: &[String]) -> i32 {
        let sites = self.construction.as_ref().map(|c| &c.report.sites);
        let types = self.templates_named(types);
        self.objects()
            .filter(|o| o.actor.player == player && !World::effectively_dead(o))
            .filter(|o| types.iter().any(|&t| self.equivalent(o.template, t)))
            .filter(|o| {
                !sites
                    .and_then(|s| s.get(&o.actor.id))
                    .is_some_and(|s| s.under_construction)
            })
            .count() as i32
    }
    fn player_energy(&self, player: u32) -> (i32, i32) {
        self.construction
            .as_ref()
            .and_then(|c| c.report.players.get(&player))
            .map_or((0, 0), |p| (p.output(), p.consumption))
    }
    pub(super) fn evaluate_condition(
        &mut self,
        engine: &mut Engine,
        current: u32,
        key: (&str, usize, usize),
        c: &Condition,
    ) -> Eval {
        if let Condition::SupplySourceSafe {
            player: side,
            minimum,
        } = c
        {
            return Eval::Value(self.supply_source_safe(engine, current, key, side, *minimum));
        }
        if let Condition::UnitEmptied { unit } = c {
            return Eval::Value(self.unit_emptied(unit));
        }
        if let Condition::SpecialPowerReady {
            player: side,
            power,
        } = c
        {
            // The power parameter's int, kept per condition like custom data.
            let key = (key.0.to_string(), key.1, key.2);
            let at = engine.condition_cache.iter().position(|(k, _)| *k == key);
            let mut cached = at.map_or(0, |i| engine.condition_cache[i].1.0 as i32);
            let ready = match self.script_player(current, side) {
                Some(p) => self.special_power_ready(p, power, &mut cached),
                None => false,
            };
            match at {
                Some(i) => engine.condition_cache[i].1 = (cached as u32, ready),
                None => engine.condition_cache.push((key, (cached as u32, ready))),
            }
            return Eval::Value(ready);
        }
        if let Condition::SupplySourceAttacked { player: side } = c {
            let attacked = self
                .script_player(current, side)
                .and_then(|p| self.ai_index(p))
                .and_then(|i| self.ai_supply_source_attacked(i));
            return Eval::Value(attacked.is_some());
        }
        if let Condition::CommandButtonReady { team, button, all } = c {
            return Eval::Value(self.team_command_button_ready(engine, team, button, *all));
        }
        if let Condition::SpecialPowerUsed {
            player: side,
            power,
            completed,
            source,
        } = c
        {
            // A named source that is gone no longer has an ID to match.
            let source = match source {
                Some(name) => match self.unit_named(name) {
                    Some(o) => Some(o.actor.id),
                    None => return Eval::Value(false),
                },
                None => None,
            };
            let Some(p) = self.script_player(current, side) else {
                return Eval::Value(false);
            };
            let notes = if *completed {
                &mut self.powers_completed
            } else {
                &mut self.powers_triggered
            };
            let at = notes
                .iter()
                .position(|(q, n, s)| *q == p && n == power && source.is_none_or(|x| x == *s));
            if let Some(at) = at {
                notes.remove(at);
            }
            return Eval::Value(at.is_some());
        }
        if let Condition::TechBuildingNear {
            player: side,
            distance,
            area,
        } = c
        {
            return Eval::Value(
                self.tech_building_near(engine, current, key, side, *distance, area),
            );
        }
        let counted = self.counted_condition(engine, current, key, c);
        match counted {
            Counted::No | Counted::Stale => {}
            Counted::Invalid => return Eval::Value(false),
            Counted::Cached(value) => return Eval::Value(value),
        }
        let this = &*self;
        let player = |side: &str| this.script_player(current, side);
        let registry = self.players.as_ref();
        let value = match c {
            Condition::True => true,
            Condition::CameraMovementFinished => engine.motion.finished(),
            Condition::TeamArea {
                team,
                area,
                surfaces,
                test,
            } => this.team_area(engine, current, team, area, *surfaces, *test),
            Condition::NamedArea { unit, area, test } => {
                match (
                    this.unit_named(unit),
                    this.qualified_trigger_area(current, area),
                ) {
                    (Some(o), Some(a)) => {
                        let inert = this.templates[o.template].is_kind_of("INERT");
                        match test {
                            // evaluateNamedInsideArea tests the truncated position.
                            NamedAreaTest::Inside | NamedAreaTest::Outside => {
                                let at = [o.position[0] as i32, o.position[1] as i32];
                                let inside = this.trigger_areas.as_ref().unwrap()[a].contains(at);
                                inside == (*test == NamedAreaTest::Inside)
                            }
                            NamedAreaTest::Entered => !inert && o.triggers.entered(a, this.tick),
                            NamedAreaTest::Exited => !inert && o.triggers.exited(a, this.tick),
                        }
                    }
                    // evaluateNamedOutsideArea negates evaluateNamedInsideArea.
                    _ => *test == NamedAreaTest::Outside,
                }
            }
            // evaluateTeamAttackedByPlayer: a member's last damage source, if it still
            // exists, is controlled by the player.
            Condition::TeamAttackedBy { team, player: side } => {
                let p = player(side);
                this.script_team(engine, team).is_some_and(|i| {
                    this.team_members(i).into_iter().any(|id| {
                        let o = this.object(id).unwrap();
                        o.has_body
                            && o.last_damage_source
                                .and_then(|s| this.object(s))
                                .is_some_and(|a| Some(a.actor.player) == p)
                    })
                })
            }
            // evaluateNamedAttackedByPlayer: the recorded source player, else the
            // source object's current player.
            Condition::NamedAttackedBy { unit, player: side } => {
                let p = player(side);
                this.unit_named(unit)
                    .filter(|o| o.has_body)
                    .is_some_and(|o| {
                        let attacker = o.last_damage_source.and_then(|s| this.object(s));
                        match (o.last_damage_player, attacker) {
                            (None, None) => false,
                            (recorded, _) if recorded.is_some() && recorded == p => true,
                            (_, attacker) => attacker.is_some_and(|a| Some(a.actor.player) == p),
                        }
                    })
            }
            // evaluateTeamAttackedByType / evaluateNamedAttackedByType: the recorded
            // source template, else the source object's (the attacker need not live).
            Condition::TeamAttackedByType { team, types } => {
                let types = engine.types(types);
                this.script_team(engine, team).is_some_and(|i| {
                    this.team_members(i)
                        .into_iter()
                        .any(|id| this.attacked_by_type(this.object(id).unwrap(), &types))
                })
            }
            Condition::NamedAttackedByType { unit, types } => {
                let types = engine.types(types);
                this.unit_named(unit)
                    .is_some_and(|o| this.attacked_by_type(o, &types))
            }
            // evaluateTeamReachedWaypointsEnd: any AI member completed a waypoint
            // labelled with the path this update.
            Condition::TeamReachedWaypointsEnd { team, path } => {
                this.script_team(engine, team).is_some_and(|i| {
                    this.team_members(i)
                        .into_iter()
                        .any(|id| this.reached_path_end(this.object(id).unwrap(), path))
                })
            }
            Condition::NamedReachedWaypointsEnd { unit, path } => this
                .unit_named(unit)
                .is_some_and(|o| this.reached_path_end(o, path)),
            Condition::AudioCompleted { event, speech } => {
                engine.audio_completed(event, *speech, this.tick)
            }
            Condition::NamedDiscovered { unit, player: side } => player(side)
                .zip(this.unit_named(unit))
                .is_some_and(|(p, o)| this.discovered_by(o, p)),
            Condition::TeamDiscovered { team, player: side } => player(side)
                .zip(this.script_team(engine, team))
                .is_some_and(|(p, i)| {
                    this.team_members(i)
                        .into_iter()
                        .any(|id| this.discovered_by(this.object(id).unwrap(), p))
                }),
            Condition::TeamCreated { team } => this
                .script_team(engine, team)
                .is_some_and(|i| this.teams.as_ref().unwrap().instances[i as usize].created),
            Condition::NamedBuildingIsEmpty { unit } => this
                .unit_named(unit)
                .and_then(|o| o.contain.as_ref())
                .is_some_and(|c| c.riders.is_empty()),
            Condition::NamedOwnedBy { unit, player: side } => player(side)
                .zip(this.unit_named(unit))
                .is_some_and(|(p, o)| o.actor.player == p),
            Condition::TeamOwnedBy { team, player: side } => player(side)
                .zip(this.script_team(engine, team))
                .is_some_and(|(p, i)| {
                    let prototype = this.teams.as_ref().unwrap().instances[i as usize].prototype;
                    registry.is_some_and(|r| r.teams[prototype].owner == p)
                }),
            Condition::UnitKindInArea {
                player: side,
                comparison,
                count,
                kind,
                area,
            } => match (this.qualified_trigger_area(current, area), player(side)) {
                (Some(area), Some(p)) => {
                    let n = this
                        .objects()
                        .filter(|o| o.actor.player == p && o.team_instance.is_some())
                        .filter(|o| o.triggers.inside(area))
                        .filter(|o| {
                            let t = &this.templates[o.template];
                            t.is_kind_of(kind)
                                && !(World::effectively_dead(o) || t.is_kind_of("INERT"))
                        })
                        .count() as i32;
                    comparison.test(n, *count)
                }
                _ => false,
            },
            Condition::PlayerFewBuildings {
                player: side,
                count,
                faction,
            } => player(side).is_some_and(|p| {
                let n = this
                    .objects()
                    .filter(|o| {
                        let t = &this.templates[o.template];
                        o.team
                            .zip(registry)
                            .is_some_and(|(t, r)| r.teams[t].owner == p)
                            && t.is_kind_of("STRUCTURE")
                            && (!*faction || t.is_kind_of("MP_COUNT_FOR_VICTORY"))
                    })
                    .count() as i32;
                *count >= n
            }),
            Condition::NamedHasStatus { unit, status } => this
                .unit_named(unit)
                .is_some_and(|o| this.has_status(o, *status)),
            Condition::TeamHasStatus { team, status, all } => {
                this.team_has_status(engine, team, *status, *all)
            }
            Condition::PlayerAttackedByPlayer {
                player: side,
                attacker,
            } => player(side)
                .zip(player(attacker))
                .is_some_and(|pair| this.attacked_by.contains(&pair)),
            Condition::BuildingEnteredBy { unit, player: side } => {
                let entered = this
                    .unit_named(unit)
                    .and_then(|o| this.player_who_entered(o));
                entered.is_some_and(|p| Some(p) == player(side))
            }
            Condition::Sighted {
                unit,
                player: side,
                relation,
                types,
            } => {
                let types = types.as_ref().map(|t| engine.types(t));
                player(side)
                    .zip(this.unit_named(unit))
                    .is_some_and(|(p, o)| this.sighted(o, p, *relation, types.as_deref()))
            }
            Condition::AllBuildFacilitiesDestroyed { player: side } => match player(side) {
                Some(p) => !this.objects().any(|o| {
                    o.team
                        .zip(registry)
                        .is_some_and(|(t, r)| r.teams[t].owner == p)
                        && this.is_build_facility(o.template)
                }),
                None => true,
            },
            Condition::False => false,
            Condition::Flag { flag, value } => *engine.flag(flag) == *value,
            Condition::Counter {
                counter,
                comparison,
                value,
            } => comparison.test(engine.counter(counter).value, *value),
            Condition::MusicCompleted { track, times } => {
                engine.music_completed(track, *times, self.tick)
            }
            Condition::TimerExpired { counter } => {
                let c = engine.counter(counter);
                c.timer && c.value < 1
            }
            Condition::PlayerHasObjects {
                player: side,
                comparison,
                count,
                types,
            } => player(side).is_some_and(|p| {
                comparison.test(self.count_player_objects(p, &engine.types(types)), *count)
            }),
            Condition::BuiltByPlayer {
                types,
                player: side,
            } => player(side).is_some_and(|p| {
                self.templates.iter().any(|t| t.name == *types)
                    && self.count_player_objects(p, &engine.types(types)) != 0
            }),
            Condition::Credits {
                credits,
                comparison,
                player: side,
            } => player(side).is_some_and(|p| {
                let money = self
                    .construction
                    .as_ref()
                    .and_then(|c| c.report.players.get(&p))
                    .map_or(0, |p| p.money as i64);
                comparison.test(*credits as i64, money)
            }),
            Condition::StartPosition {
                player: side,
                start,
            } => player(side).is_some_and(|p| {
                registry
                    .and_then(|r| r.player(p))
                    .and_then(|p| p.start_index)
                    .is_some_and(|s| s as i32 == start - 1)
            }),
            Condition::Faction {
                player: side,
                side: name,
            } => player(side).is_some_and(|p| {
                registry
                    .and_then(|r| r.player(p))
                    .is_some_and(|p| p.side == *name)
            }),
            Condition::PlayerBuiltUpgrade {
                player: side,
                upgrade,
                source,
            } => match (player(side), source.as_ref().map(|n| this.unit_named(n))) {
                // A named source that is gone no longer has an ID to match.
                (_, Some(None)) | (None, _) => false,
                // isUpgradeComplete(removeFromList, the source or any).
                (Some(p), source) => match engine.completed_upgrades.iter().position(|(q, n, s)| {
                    *q == p
                        && n == upgrade
                        && source.is_none_or(|o| o.is_some_and(|o| o.actor.id == *s))
                }) {
                    Some(at) => {
                        engine.completed_upgrades.remove(at);
                        true
                    }
                    None => false,
                },
            },
            Condition::CanPurchaseScience {
                player: side,
                science,
            } => player(side).is_some_and(|p| this.can_purchase_science(p, science)),
            Condition::SciencePurchasePoints {
                player: side,
                points,
            } => player(side).is_some_and(|p| {
                this.ranks
                    .get(&p)
                    .is_some_and(|r| r.purchase_points >= *points)
            }),
            Condition::NamedAreaExists { area } => {
                this.qualified_trigger_area(current, area).is_some()
            }
            Condition::CapturedUnits {
                player: side,
                comparison,
                count,
            } => player(side).is_some_and(|p| {
                let n = this
                    .objects()
                    .filter(|o| o.actor.player == p && o.team_instance.is_some() && o.captured)
                    .count() as i32;
                comparison.test(n, *count)
            }),
            Condition::DiscoveredPlayer { player: side, by } => match (player(side), player(by)) {
                (Some(p), Some(by)) => this.objects().any(|o| {
                    o.actor.player == p
                        && o.team_instance.is_some()
                        && this.partly_clear_to(o.actor.id, by)
                }),
                _ => false,
            },
            Condition::PrerequisiteToBuild {
                player: side,
                types,
            } => player(side).is_some_and(|p| {
                engine.types(types).iter().any(|name| {
                    this.template_index(name)
                        .is_some_and(|t| this.player_can_build(p, t))
                })
            }),
            Condition::SuppliesWithinDistance {
                player: side,
                distance,
                area,
                value,
            } => match (
                player(side),
                this.qualified_trigger_area(current, area)
                    .and_then(|a| this.trigger_area_shape(a)),
            ) {
                (Some(p), Some((center, radius))) => {
                    this.richest_neutral_warehouse(p, center, radius + distance) > *value
                }
                _ => false,
            },
            Condition::Power {
                player: side,
                sufficient,
            } => match player(side) {
                Some(p) => self.power_sufficient(p) == *sufficient,
                // evaluatePlayerHasPower is false without a player; NO_POWER negates it.
                None => !*sufficient,
            },
            Condition::PowerPercent {
                player: side,
                comparison,
                percent,
            } => player(side).is_some_and(|p| {
                let (production, consumption) = self.player_energy(p);
                let ratio = if consumption == 0 {
                    production as f32
                } else {
                    production as f32 / consumption as f32
                };
                comparison.test(ratio, *percent as f32 / 100.0)
            }),
            Condition::UnitHealth {
                unit,
                comparison,
                percent,
            } => match this.unit_named(unit).filter(|o| o.has_body) {
                Some(o) => {
                    let (health, initial) = (o.actor.health, this.initial_health(o));
                    let current = ((health * 100.0 + initial / 2.0) / initial) as i32;
                    comparison.test(current, *percent)
                }
                None => false,
            },
            Condition::NamedNotDestroyed { unit } => this
                .unit_named(unit)
                .is_some_and(|o| !World::effectively_dead(o)),
            // evaluateNamedUnitDestroyed: a destroyed unit's name stays known
            // (didUnitExist); a name that never existed is not destroyed.
            Condition::NamedDestroyed { unit } => match this.unit_named(unit) {
                Some(o) => World::effectively_dead(o),
                None => unit != THIS_OBJECT && this.named.iter().any(|(n, _)| n == unit),
            },
            Condition::NamedDying { unit } => {
                this.unit_named(unit).is_some_and(World::effectively_dead)
            }
            Condition::NamedTotallyDead { unit } => {
                this.unit_named(unit).is_none()
                    && unit != THIS_OBJECT
                    && this.named.iter().any(|(n, _)| n == unit)
            }
            Condition::NamedCreated { unit } => this.unit_named(unit).is_some(),
            // evaluateBridgeBroken / evaluateBridgeRepaired.
            Condition::BridgeChanged { bridge, broken } => {
                this.bridges_changed
                    && this.unit_named(bridge).is_some_and(|o| {
                        this.bridge_infos
                            .iter()
                            .find(|b| b.object == o.actor.id)
                            .is_some_and(|b| b.changed && b.rubble == *broken)
                    })
            }
            Condition::NamedHasFreeContainerSlots { unit } => this
                .unit_named(unit)
                .and_then(|o| this.contain_free_slots(o.actor.id))
                .is_some_and(|free| free > 0),
            Condition::ExcessPower {
                player: side,
                comparison,
                value,
            } => player(side).is_some_and(|p| {
                let (production, consumption) = this.player_energy(p);
                comparison.test(production - consumption, *value)
            }),
            Condition::Garrisoned {
                player: side,
                comparison,
                count,
            } => player(side).is_some_and(|p| {
                let n = this
                    .objects()
                    .filter(|o| {
                        o.actor.player == p
                            && this.garrisonable(o.actor.id)
                            && o.contain.as_ref().is_some_and(|c| !c.riders.is_empty())
                    })
                    .count() as i32;
                comparison.test(n, *count)
            }),
            Condition::NamedSelected { unit } => {
                match (this.local_player(), this.unit_named(unit)) {
                    (Some(p), Some(o)) => this.selection(p).contains(&o.actor.id),
                    _ => false,
                }
            }
            Condition::TeamStateIs { team, state, not } => this
                .script_team(engine, team)
                .and_then(|i| this.teams.as_ref()?.instances.get(i as usize))
                .is_some_and(|t| (t.state == *state) != *not),
            Condition::PlayerHasUnitsInArea {
                player: side,
                area,
                outside,
            } => match (this.qualified_trigger_area(current, area), player(side)) {
                (Some(area), Some(p)) => {
                    *outside
                        != this.objects().any(|o| {
                            let t = &this.templates[o.template];
                            o.actor.player == p
                                && o.team_instance.is_some()
                                && o.triggers.inside(area)
                                && !(World::effectively_dead(o)
                                    || t.is_kind_of("INERT")
                                    || t.is_kind_of("PROJECTILE"))
                        })
                }
                _ => false,
            },
            Condition::PlayerLostObjectType {
                player: side,
                types,
            } => match player(side) {
                Some(p) => {
                    let names = engine.types(types);
                    if !names.iter().any(|n| this.template_index(n).is_some()) {
                        return Eval::Value(false);
                    }
                    let count = this.count_living_objects(p, &names);
                    let key = (p, types.clone());
                    let at = engine.object_counts.iter().position(|(k, _)| *k == key);
                    let last = at.map_or(0, |at| engine.object_counts[at].1);
                    match at {
                        Some(at) => engine.object_counts[at].1 = count,
                        None => engine.object_counts.push((key, count)),
                    }
                    count < last
                }
                None => false,
            },
            Condition::ValueInArea {
                player: side,
                comparison,
                money,
                area,
            } => match (player(side), this.qualified_trigger_area(current, area)) {
                (Some(p), Some(area)) => {
                    let specs = this.construction.as_ref().map(|c| &c.specs);
                    let total: i32 = this
                        .objects()
                        .filter(|o| o.actor.player == p && !World::effectively_dead(o))
                        .filter(|o| !this.templates[o.template].is_kind_of("INERT"))
                        .filter(|o| o.triggers.inside(area))
                        .map(|o| specs.map_or(0, |s| s[o.template].cost))
                        .sum();
                    comparison.test(total, *money)
                }
                _ => false,
            },
            Condition::UnitTypeInArea {
                player: side,
                comparison,
                count,
                types,
                area,
            } => match (this.qualified_trigger_area(current, area), player(side)) {
                (Some(area), Some(p)) => {
                    let names = engine.types(types);
                    let n = this
                        .objects()
                        .filter(|o| o.actor.player == p && o.triggers.inside(area))
                        .filter(|o| names.iter().any(|t| *t == this.templates[o.template].name))
                        .filter(|o| {
                            let t = &this.templates[o.template];
                            !(World::effectively_dead(o) || t.is_kind_of("INERT"))
                                || t.is_kind_of("CRATE")
                        })
                        .count() as i32;
                    comparison.test(n, *count)
                }
                _ => false,
            },
            Condition::PlayerAllDestroyed { player: side } => {
                player(side).is_none_or(|p| !self.player_has_any_objects(p))
            }
            // evaluateSkirmishUnownedFactionUnitComparison: the neutral player's
            // DISABLED_UNMANNED team members.
            Condition::UnownedFactionUnits { comparison, count } => {
                let n = this
                    .objects()
                    .filter(|o| o.actor.player == MAP_PLAYER_BASE && o.unmanned)
                    .count() as i32;
                comparison.test(n, *count)
            }
            Condition::TeamHasUnits { team } => this.team_has_units(engine, team),
            // evaluateIsDestroyed: a nonexistent team is not destroyed.
            Condition::TeamDestroyed { team } => this
                .script_team(engine, team)
                .is_some_and(|i| !this.team_has_any_objects(i)),
            Condition::ScienceAcquired { player, science } => this
                .script_player(current, player)
                .and_then(|p| this.ranks.get(&p))
                .is_some_and(|r| r.sciences.contains(science)),
            Condition::SpecialPowerUsed { .. }
            | Condition::SupplySourceAttacked { .. }
            | Condition::CommandButtonReady { .. }
            | Condition::SupplySourceSafe { .. }
            | Condition::TechBuildingNear { .. }
            | Condition::SpecialPowerReady { .. }
            | Condition::UnitEmptied { .. } => {
                unreachable!()
            }
            Condition::LocalAlliedVictory => this.local_victory_state()[0],
            Condition::LocalAlliedDefeat => this.local_victory_state()[1],
            Condition::LocalDefeat => this.local_victory_state()[2],
            Condition::Unported { name } => return Eval::Unported(name.clone()),
        };
        if let Counted::Stale = counted {
            let key = (key.0.to_string(), key.1, key.2);
            let cache = (self.object_count_changed, value);
            match engine.condition_cache.iter().position(|(k, _)| *k == key) {
                Some(at) => engine.condition_cache[at].1 = cache,
                None => engine.condition_cache.push((key, cache)),
            }
        }
        Eval::Value(value)
    }
    /// The custom data/frame cache of BUILT_BY_PLAYER, PLAYER_HAS_OBJECT_COMPARISON,
    /// PLAYER_HAS_COMPARISON_UNIT_TYPE_IN_TRIGGER_AREA and SKIRMISH_VALUE_IN_AREA: the
    /// answer stands until notifyOfObjectCreationOrDestruction stamps a new frame (the
    /// area ones also recount when one of the player's teams entered or exited an
    /// area). Missing parameters answer false uncached.
    fn counted_condition(
        &self,
        engine: &Engine,
        current: u32,
        key: (&str, usize, usize),
        c: &Condition,
    ) -> Counted {
        let (side, area, types, newer) = match c {
            Condition::BuiltByPlayer { types, player } => (player, None, Some(types), false),
            Condition::PlayerHasObjects { player, .. } => (player, None, None, false),
            Condition::UnitTypeInArea { player, area, .. } => (player, Some(area), None, true),
            Condition::PlayerHasUnitsInArea { player, area, .. } => {
                (player, Some(area), None, true)
            }
            Condition::ValueInArea { player, area, .. } => (player, Some(area), None, false),
            _ => return Counted::No,
        };
        let Some(p) = self.script_player(current, side) else {
            return Counted::Invalid;
        };
        if area.is_some_and(|a| self.qualified_trigger_area(current, a).is_none())
            || types.is_some_and(|t| !self.templates.iter().any(|x| x.name == *t))
        {
            return Counted::Invalid;
        }
        let cached = engine
            .condition_cache
            .iter()
            .find(|(k, _)| k.0 == key.0 && k.1 == key.1 && k.2 == key.2)
            .map(|(_, v)| *v);
        let Some((frame, value)) = cached else {
            return Counted::Stale;
        };
        let changed = match area {
            None => self.object_count_changed != frame,
            // evaluatePlayerHasUnitTypeInArea tests for a newer frame only.
            Some(_) if newer => self.object_count_changed > frame,
            Some(_) => self.object_count_changed != frame,
        } || area.is_some() && self.player_team_entered_or_exited(p);
        if changed {
            Counted::Stale
        } else {
            Counted::Cached(value)
        }
    }
    /// Team::didEnterOrExit on any of the player's teams.
    fn player_team_entered_or_exited(&self, player: u32) -> bool {
        let (Some(teams), Some(registry)) = (self.teams.as_ref(), self.players.as_ref()) else {
            return false;
        };
        teams.instances.iter().any(|t| {
            !t.removed && t.entered_or_exited && registry.teams[t.prototype].owner == player
        })
    }
    /// evaluateSkirmishSuppliesWithinDistancePerimeter's search: structures neutral to
    /// the player or its own, on the map within `range` (2D from `center`); the largest
    /// warehouse cash (Player::getSupplyBoxValue is the GameData box value).
    fn richest_neutral_warehouse(&self, player: u32, center: [f32; 3], range: f32) -> f32 {
        self.objects()
            .filter(|o| {
                let (dx, dy) = (o.position[0] - center[0], o.position[1] - center[1]);
                self.templates[o.template].is_kind_of("STRUCTURE")
                    // PartitionFilterPlayerAffiliation(ALLOW_NEUTRAL): one's own pass.
                    && (o.actor.player == player
                        || self.player_object_relationship(player, o)
                            == crate::players::Relationship::Neutral)
                    && !self.off_map(o.position)
                    && dx * dx + dy * dy <= range * range
            })
            .filter_map(|o| self.warehouse_cash(o.actor.id))
            .fold(0.0, |max, cash| max.max(cash as f32))
    }
    /// evaluateSkirmishSupplySourceSafe: re-evaluated at most every two seconds;
    /// Player::isSupplySourceSafe is true for a non-AI player.
    fn supply_source_safe(
        &mut self,
        engine: &mut Engine,
        current: u32,
        key: (&str, usize, usize),
        side: &str,
        minimum: i32,
    ) -> bool {
        let key = (key.0.to_string(), key.1, key.2);
        let at = engine.condition_cache.iter().position(|(k, _)| *k == key);
        if let Some(at) = at
            && self.tick <= engine.condition_cache[at].1.0
        {
            return engine.condition_cache[at].1.1;
        }
        let frame = self.tick + 2 * LOGICFRAMES_PER_SECOND;
        let safe = match self.script_player(current, side) {
            Some(p) => self.ai_supply_source_safe(p, minimum),
            None => return false,
        };
        match at {
            Some(at) => engine.condition_cache[at].1 = (frame, safe),
            None => engine.condition_cache.push((key, (frame, safe))),
        }
        safe
    }
    /// evaluateSkirmishPlayerTechBuildingWithinDistancePerimeter: the first answer
    /// (with the player and area found) is kept in the condition's custom data.
    /// getClosestObject FROM_CENTER_2D with KINDOF_TECH_BUILDING, not allied, not the
    /// player's own; every object counts as on the map.
    fn tech_building_near(
        &mut self,
        engine: &mut Engine,
        current: u32,
        key: (&str, usize, usize),
        side: &str,
        distance: f32,
        area: &str,
    ) -> bool {
        let Some(p) = self.script_player(current, side) else {
            return false;
        };
        let key = (key.0.to_string(), key.1, key.2);
        if let Some((_, (_, cached))) = engine.condition_cache.iter().find(|(k, _)| *k == key) {
            return *cached;
        }
        let Some((center, radius)) = self
            .qualified_trigger_area(current, area)
            .and_then(|a| self.trigger_area_shape(a))
        else {
            return false;
        };
        let range = radius + distance;
        let found = self.objects().any(|o| {
            let (dx, dy) = (o.position[0] - center[0], o.position[1] - center[1]);
            o.actor.player != p
                && self.player_object_relationship(p, o) != crate::players::Relationship::Allies
                && self.templates[o.template].is_kind_of("TECH_BUILDING")
                && dx * dx + dy * dy < range * range
        });
        engine.condition_cache.push((key, (u32::MAX, found)));
        found
    }
    pub(super) fn execute_actions(
        &mut self,
        engine: &mut Engine,
        current: u32,
        actions: &[Action],
    ) {
        for a in actions {
            match a {
                Action::NoOp => {}
                Action::MusicSetTrack {
                    track,
                    fade_out,
                    fade_in,
                } => {
                    let serial = engine.music.as_ref().map_or(0, |m| m.serial + 1);
                    engine.music = Some(crate::scripts::Music {
                        track: track.clone(),
                        start: self.tick,
                        fade_out: *fade_out,
                        fade_in: *fade_in,
                        serial,
                    });
                }
                Action::SetTreeSway {
                    direction,
                    intensity,
                    lean,
                    period,
                    randomness,
                } => {
                    let b = &mut engine.breeze;
                    b.version = b.version.wrapping_add(1);
                    (b.direction, b.intensity, b.lean) = (*direction, *intensity, *lean);
                    b.period = (*period).max(1) as u32;
                    b.randomness = *randomness;
                }
                Action::SetFlag { flag, value } => *engine.flag(flag) = *value,
                Action::SetCounter { counter, value } => engine.counter(counter).value = *value,
                Action::AddCounter { counter, value } => engine.counter(counter).value += value,
                Action::SetTimer { counter, frames } => {
                    let c = engine.counter(counter);
                    c.value = *frames;
                    c.timer = true;
                }
                Action::SetSecondsTimer { counter, seconds } => {
                    // ConvertDurationFromMsecsToFrames(value*1000), rounded up.
                    let frames = seconds * 1000.0 * LOGICFRAMES_PER_SECOND as f32 / 1000.0;
                    let c = engine.counter(counter);
                    c.value = frames.ceil() as i32;
                    c.timer = true;
                }
                Action::SetRandomTimer { counter, low, high } => {
                    // GameLogicRandomValue over the seconds (in milliseconds of frames).
                    let low = (low * LOGICFRAMES_PER_SECOND as f32).ceil() as i32;
                    let high = (high * LOGICFRAMES_PER_SECOND as f32).ceil() as i32;
                    let frames = self.random.logic.int(low, high.max(low));
                    let c = engine.counter(counter);
                    c.value = frames;
                    c.timer = true;
                }
                Action::TeamStop { team, disband } => self.team_stop(engine, team, *disband),
                Action::TeamAttackArea { team, area } => {
                    self.team_attack_area(engine, current, team, area)
                }
                Action::SetRandomFrameTimer { counter, low, high } => {
                    let frames = self.random.logic.int(*low, (*high).max(*low));
                    let c = engine.counter(counter);
                    c.value = frames;
                    c.timer = true;
                }
                Action::NamedDamage { unit, amount } => {
                    let Some(j) = self.unit_named(unit).and_then(|o| self.index(o.actor.id)) else {
                        continue;
                    };
                    let damage_type = crate::damage_types::DamageType::Unresistable;
                    if let Some(hit) = self.hit(j, *amount as f32, damage_type) {
                        let mut events = vec![];
                        self.finish_hit(0, j, hit, "NORMAL", &mut |e| events.push(e));
                        self.deferred_events.extend(events);
                    }
                }
                Action::NamedDelete { unit } => {
                    if let Some(id) = self.unit_named(unit).map(|o| o.actor.id) {
                        self.queue_destroy(id);
                    }
                }
                Action::NamedKill { unit } => {
                    if let Some(id) = self.unit_named(unit).map(|o| o.actor.id) {
                        self.kill_object(id);
                    }
                }
                Action::CameraFade {
                    kind,
                    min,
                    max,
                    frames,
                } => {
                    engine.fade = crate::scripts::Fade::new(*kind, *min, *max, *frames);
                }
                Action::PlaySound { sound } => engine.sounds.push((self.tick, sound.clone())),
                Action::TeamWander { team, path } => self.team_wander(engine, team, path, false),
                Action::SetPresentation { setting } => engine.presentation.apply(*setting),
                Action::NamedUseCommandButtonAtWaypoint {
                    unit,
                    ability,
                    waypoint,
                } => self.named_use_command_button_at_waypoint(unit, ability, waypoint),
                Action::SetRankLevelLimit { level } => self.rank_level_limit = (*level).max(1),
                Action::TeamPanic { team, path } => self.team_wander(engine, team, path, true),
                Action::SetCaveIndex { .. } => {}
                Action::AudioVolume { event, percent } => {
                    engine
                        .volume_overrides
                        .push((event.clone(), percent / 100.0));
                }
                Action::NamedSetRepulsor { unit, on } => {
                    let ids = self.unit_named(unit).map(|o| o.actor.id);
                    self.script_set_repulsor(ids.into_iter().collect(), *on);
                }
                Action::TeamSetRepulsor { team, on } => {
                    let ids = self
                        .script_team(engine, team)
                        .map_or_default(|t| self.team_members(t));
                    self.script_set_repulsor(ids, *on);
                }
                Action::TeamSetOverrideRelationToTeam {
                    team,
                    other,
                    relation,
                } => {
                    if let (Some(a), Some(b)) = (
                        self.script_team(engine, team),
                        self.script_team(engine, other),
                    ) && let Some(t) = self.teams.as_mut()
                    {
                        t.instances[a as usize].relations.insert(b, *relation);
                    }
                }
                Action::TeamSetAttitude { team, attitude } => {
                    self.team_set_attitude(engine, team, *attitude)
                }
                Action::TeamStopSequential { team } => self.team_stop_sequential(engine, team),
                Action::RecruitTeam { team, radius } => self.recruit_team(engine, team, *radius),
                // Only a sequential step waits; elsewhere the original asserts and
                // does nothing.
                Action::WaitForCommandButtonAll { .. } => {}
                Action::BuildNearestTeam {
                    player,
                    object,
                    team,
                } => {
                    if let (Some(p), Some(instance)) = (
                        self.script_player(current, player),
                        self.script_team(engine, team),
                    ) {
                        self.ai_build_nearest_team(p, object, instance);
                    }
                }
                Action::TeamRecruitable { team, recruitable } => {
                    self.team_recruitable(engine, team, *recruitable)
                }
                Action::TeamPartialUseCommandButton {
                    percentage,
                    team,
                    ability,
                } => self.team_partial_use_command_button(engine, *percentage, team, ability),
                Action::TeamCaptureNearestUnmanned { team } => {
                    self.team_capture_nearest_unmanned(engine, team)
                }
                Action::TeamPriority { team, success } => {
                    self.team_priority(engine, team, *success)
                }
                Action::TeamMerge { source, target } => self.team_merge(engine, source, target),
                Action::TeamGarrisonNearest { team } => self.team_garrison_nearest(engine, team),
                Action::TeamMoveTowardsNearest { team, types, area } => {
                    self.team_move_towards_nearest(engine, current, team, types, area)
                }
                Action::SellEverything { player } => {
                    if let Some(player) = self.script_player(current, player) {
                        self.sell_everything(player);
                    }
                }
                Action::StopTimer { counter } => engine.counter(counter).timer = false,
                Action::RestartTimer { counter } => {
                    let c = engine.counter(counter);
                    if c.value > 0 {
                        c.timer = true;
                    }
                }
                Action::Enable { name } => {
                    if let Some((l, g)) = engine.find_group(name) {
                        engine.lists[l].groups[g].active = true;
                    }
                    if let Some(at) = engine.find_script(name) {
                        engine.script_mut(at).active = true;
                    }
                }
                Action::Disable { name } => {
                    if let Some(at) = engine.find_script(name) {
                        engine.script_mut(at).active = false;
                    }
                    if let Some((l, g)) = engine.find_group(name) {
                        engine.lists[l].groups[g].active = false;
                    }
                }
                Action::Call { name } => self.call_subroutine(engine, current, name),
                Action::AddObjectType {
                    list,
                    object,
                    remove,
                } => {
                    let i = match engine.object_lists.iter().position(|l| l.0 == *list) {
                        Some(i) => i,
                        None => {
                            engine.object_lists.push((list.clone(), vec![]));
                            engine.object_lists.len() - 1
                        }
                    };
                    let types = &mut engine.object_lists[i].1;
                    if *remove {
                        if let Some(at) = types.iter().position(|t| t == object) {
                            types.remove(at);
                        }
                    } else if !types.contains(object) {
                        types.push(object.clone());
                    }
                    if engine.object_lists[i].1.is_empty() {
                        engine.object_lists.remove(i);
                    }
                }
                Action::NamedAddSpecialPowerCountdown {
                    unit,
                    power,
                    seconds,
                } => self.named_add_special_power_countdown(unit, power, *seconds),
                Action::AddSkillPoints { player, points } => {
                    if let Some(p) = self.script_player(current, player) {
                        self.add_skill_points_for_kill(p, *points);
                    }
                }
                Action::TeamRemoveOverrideRelationToTeam { team, other } => {
                    if let (Some(a), Some(b)) = (
                        self.script_team(engine, team),
                        self.script_team(engine, other),
                    ) && let Some(t) = self.teams.as_mut()
                    {
                        t.instances[a as usize].relations.remove(&b);
                    }
                }
                Action::NamedReceiveUpgrade { unit, upgrade } => {
                    if let Some(index) = self.unit_named(unit).and_then(|o| self.index(o.actor.id))
                        && self.retained.upgrades.contains_key(upgrade)
                    {
                        let o = self.objects[index].as_mut().unwrap();
                        o.object_upgrades.insert(upgrade.clone());
                        self.update_upgrade_modules(index);
                    }
                }
                Action::PlayerObjectsEnabled {
                    player,
                    object,
                    enabled,
                } => {
                    if let Some(p) = self.script_player(current, player) {
                        let ids: Vec<u32> = self
                            .objects()
                            .filter(|o| {
                                o.actor.player == p
                                    && o.team_instance.is_some()
                                    && self.templates[o.template].name == *object
                            })
                            .map(|o| o.actor.id)
                            .collect();
                        for id in ids {
                            self.object_panel_flag(id, "Enabled", *enabled);
                        }
                    }
                }
                Action::QuickVictory => {
                    // closeWindows, doDisableInput, SetVictorious and
                    // startQuickEndGameTimer.
                    let e = &mut engine.ending;
                    e.window = None;
                    e.input_disabled = true;
                    e.victorious = true;
                    e.end_timer = Some(1);
                }
                Action::TeamSpinForFrames { team, frames } => {
                    if let Some(instance) = self.script_team(engine, team)
                        && let Some(chain) =
                            engine.sequential.iter_mut().find(|c| c[0].team == instance)
                    {
                        chain[0].frames_to_wait = *frames;
                    }
                }
                Action::UnitGuardForFrames { unit, frames } => {
                    if let Some(id) = self.unit_named(unit).map(|o| o.actor.id) {
                        self.named_guard(unit);
                        if let Some(chain) = engine
                            .sequential
                            .iter_mut()
                            .find(|c| c[0].object == Some(id))
                        {
                            chain[0].frames_to_wait = *frames;
                        }
                    }
                }
                Action::PlayerGarrisonAll { player } => {
                    if let Some(p) = self.script_player(current, player) {
                        self.player_garrison_all(p);
                    }
                }
                Action::TeamAllUseCommandButtonOnNamed {
                    team,
                    ability,
                    unit,
                } => self.team_all_use_command_button_on_named(engine, team, ability, unit),
                Action::TeamUseCommandButtonOnNearestEnemy {
                    team,
                    ability,
                    filter,
                } => self.team_use_command_button_on_nearest_enemy(engine, team, ability, filter),
                Action::NamedEmoticon {
                    unit,
                    emoticon,
                    seconds,
                } => {
                    if let Some(object) = self.unit_named(unit).map(|o| o.actor.id) {
                        let request = UiRequest::Emoticon {
                            object,
                            name: emoticon.clone(),
                            frames: (seconds * 30.0) as i32,
                        };
                        engine.ui.push((self.tick, request));
                    }
                }
                Action::TeamEmoticon {
                    team,
                    emoticon,
                    seconds,
                } => {
                    if let Some(instance) = self.script_team(engine, team) {
                        for object in self.team_members(instance) {
                            let request = UiRequest::Emoticon {
                                object,
                                name: emoticon.clone(),
                                frames: (seconds * 30.0) as i32,
                            };
                            engine.ui.push((self.tick, request));
                        }
                    }
                }
                Action::ForceSelect {
                    team,
                    template,
                    center,
                    sound,
                } => {
                    let best = self.script_team(engine, team).and_then(|instance| {
                        self.team_members(instance)
                            .into_iter()
                            .filter(|&id| {
                                self.object(id)
                                    .is_some_and(|o| self.templates[o.template].name == *template)
                            })
                            .min()
                    });
                    if let Some(object) = best {
                        let request = UiRequest::ForceSelect {
                            object,
                            center: *center,
                            sound: sound.clone(),
                        };
                        engine.ui.push((self.tick, request));
                    }
                }
                Action::NamedFireWeaponFollowingPath { unit, path } => {
                    self.named_fire_weapon_following_path(unit, path)
                }
                Action::AttackNearestValue { team, value } => {
                    self.skirmish_attack_nearest_value(engine, team, *value)
                }
                Action::CommandButtonOnMostValuable {
                    team,
                    ability,
                    range,
                } => self.skirmish_command_button_on_most_valuable(engine, team, ability, *range),
                Action::BuildTeam { team } => {
                    // doBuildTeam resolves a prototype literally; <This Team> is
                    // special only to getTeamNamed, which this action does not call.
                    let prototype = self.players.as_ref().and_then(|r| r.team(team));
                    if let Some(prototype) = prototype {
                        self.build_authored_team(prototype, true, Some(engine));
                    }
                }
                Action::BuildBuilding { template } => self.ai_build_specific(current, template),
                Action::BuildBaseDefense { flank } => self.ai_build_base_defense(current, *flank),
                Action::BuildBaseStructure { template, flank } => {
                    self.ai_build_base_defense_structure(current, template, *flank)
                }
                Action::SetAttackPriorityThing {
                    set,
                    types,
                    priority,
                } => self.set_attack_priority_thing(engine, set, types, *priority),
                Action::TeamApplyAttackPrioritySet { team, set } => {
                    self.team_apply_attack_priority_set(engine, team, set)
                }
                Action::BuildUpgrade { player, upgrade } => {
                    if let Some(p) = self.script_player(current, player) {
                        self.ai_build_upgrade(p, upgrade);
                    }
                }
                Action::TeamGuardArea { team, area } => {
                    self.team_guard_area(engine, current, team, area)
                }
                Action::TeamSequentialScript {
                    team,
                    script,
                    loops,
                } => self.team_start_sequential(engine, team, script, *loops),
                Action::TeamLoadTransports { team } => self.team_load_transports(engine, team),
                Action::MoveToApproachPath { team, path } => {
                    self.team_move_to_approach_path(engine, current, team, path)
                }
                Action::FollowApproachPath {
                    team,
                    path,
                    as_team,
                } => self.team_follow_approach_path(engine, current, team, path, *as_team),
                Action::TeamHunt { team } => self.team_hunt(engine, team),
                Action::TeamFollowWaypoints {
                    team,
                    path,
                    as_team,
                    exact,
                } => self.team_follow_waypoints(engine, team, path, *as_team, *exact),
                Action::NamedFollowWaypoints { unit, path, exact } => {
                    self.named_follow_waypoints(unit, path, *exact)
                }
                Action::NamedMoveTo { unit, waypoint } => self.named_move_to(unit, waypoint),
                Action::TransferTeam { team, player: side } => {
                    if let Some(p) = self.script_player(current, side) {
                        self.transfer_team(engine, team, p);
                    }
                }
                Action::CreateObject {
                    unit,
                    template,
                    team,
                    position,
                    angle,
                } => self.create_on_team(engine, unit, template, team, *position, *angle),
                Action::PlayerTeamRelation {
                    player: name,
                    team,
                    relation,
                } => {
                    // findPlayerWithNameKey: the side name itself.
                    let p = self
                        .players
                        .as_ref()
                        .and_then(|r| r.players.iter().find(|p| p.key == *name).map(|p| p.id));
                    if let (Some(p), Some(t)) = (p, self.script_team(engine, team))
                        && let Some(system) = self.teams.as_mut()
                    {
                        let row = system.player_team_relations.entry(p).or_default();
                        match relation {
                            Some(r) => row.insert(t, *r),
                            None => row.remove(&t),
                        };
                    }
                }
                Action::TeamPlayerRelation {
                    team,
                    player: name,
                    relation,
                } => {
                    let p = self
                        .players
                        .as_ref()
                        .and_then(|r| r.players.iter().find(|p| p.key == *name).map(|p| p.id));
                    if let (Some(p), Some(t)) = (p, self.script_team(engine, team))
                        && let Some(system) = self.teams.as_mut()
                    {
                        let row = &mut system.instances[t as usize].player_relations;
                        match relation {
                            Some(r) => row.insert(p, *r),
                            None => row.remove(&p),
                        };
                    }
                }
                Action::SetMoney {
                    player: side,
                    amount,
                } => {
                    // Withdraw everything, then deposit the amount as unsigned.
                    if let Some(p) = self.script_player(current, side)
                        && let Some(c) = self.construction.as_mut()
                        && let Some(m) = c.report.players.get_mut(&p)
                    {
                        m.money = *amount as u32;
                        if *amount != 0 {
                            self.academy_income(p);
                        }
                    }
                }
                Action::TeamAttackNamed { team, unit } => {
                    let target = self.unit_named(unit).map(|o| o.actor.id);
                    if let (Some(instance), Some(target)) = (self.script_team(engine, team), target)
                    {
                        let group = self.team_group(instance);
                        self.group_attack_object(&group, target, false, CommandSource::Script);
                    }
                }
                Action::TeamGarrisonBuilding { team, building } => {
                    self.team_garrison_building(engine, team, building)
                }
                Action::TeamIdleForFrames { team, frames } => {
                    self.team_idle_for_frames(engine, team, *frames)
                }
                // Only a sequential step waits; elsewhere the original asserts.
                Action::WaitForNotContained { .. } => {}
                Action::NamedUseCommandButton { unit, ability } => {
                    self.named_use_command_button(unit, ability)
                }
                Action::NamedUseCommandButtonOnNamed {
                    unit,
                    ability,
                    target,
                } => self.named_use_command_button_on_named(unit, ability, target),
                Action::NamedHunt { unit } => self.named_hunt(unit),
                Action::NamedCustomColor { unit, color } => {
                    if let Some(id) = self.unit_named(unit).map(|o| o.actor.id) {
                        let index = self.index(id).unwrap();
                        let o = self.objects[index].as_mut().unwrap();
                        o.custom_color = (*color != 0).then_some(*color as u32);
                    }
                }
                Action::RadarEvent { at, kind } => {
                    use crate::scripts::RadarAt;
                    let position = match at {
                        RadarAt::Unit { unit } => self.unit_named(unit).map(|o| o.position),
                        // getEstimateTeamPosition: the first member's position.
                        RadarAt::Team { team } => self
                            .script_team(engine, team)
                            .and_then(|i| self.team_members(i).first().copied())
                            .and_then(|id| self.object(id))
                            .map(|o| o.position),
                        RadarAt::Position { position } => Some(*position),
                    };
                    if let Some(position) = position {
                        engine.radar_events.push((self.tick, position, *kind));
                    }
                }
                Action::ScreenShake { intensity } => engine.camera.push((
                    self.tick,
                    crate::scripts::CameraRequest::ScreenShake {
                        intensity: *intensity,
                    },
                )),
                Action::Input { enabled } => engine.ending.input_disabled = !enabled,
                Action::CommandBarButton {
                    button,
                    template,
                    slot,
                } => self.command_bar_button(button, template, *slot),
                Action::PlaySoundAt { sound, waypoint } => {
                    if let Some(w) = self.waypoint_named(waypoint) {
                        let at = self.waypoint_location(w);
                        engine.sounds_at.push((self.tick, sound.clone(), at));
                    }
                }
                // doNamedFlash / doTeamFlash: a count of half-second flashes for the
                // drawable; a team stops at its first member without one.
                Action::Flash {
                    target,
                    team,
                    seconds,
                    white,
                } => {
                    let ids = if *team {
                        self.script_team(engine, target)
                            .map_or(vec![], |i| self.team_members(i))
                    } else {
                        self.unit_named(target)
                            .map(|o| o.actor.id)
                            .into_iter()
                            .collect()
                    };
                    let count = 30 * seconds / 15;
                    if *team || count > 0 {
                        for id in ids {
                            let color = white.then_some(0xffff_ffff);
                            engine.flashes.push((self.tick, id, count, color));
                        }
                    }
                }
                Action::TeamKill { team } => self.team_kill(engine, team),
                Action::IdleAllUnits => self.idle_all_units(),
                Action::NamedSetSpecialPowerCountdown {
                    unit,
                    power,
                    seconds,
                } => self.named_set_special_power_countdown(unit, power, *seconds),
                Action::NamedFireSpecialPowerAtWaypoint {
                    unit,
                    power,
                    waypoint,
                } => {
                    let id = self.unit_named(unit).map(|o| o.actor.id);
                    let at = self
                        .waypoint_named(waypoint)
                        .map(|w| self.waypoint_location(w));
                    if let (Some(id), Some(at)) = (id, at)
                        && self.retained.special_powers.contains_key(power)
                    {
                        let target = crate::special_power::Target::At(at, 0.0);
                        self.do_special_power(id, power, target, true);
                    }
                }
                Action::PlayerRelatesPlayer {
                    player: side,
                    other,
                    relation,
                } => {
                    let from = self.script_player(current, side);
                    if let (Some(from), Some(to)) = (from, self.script_player(current, other))
                        && let Some(registry) = self.players.as_mut()
                    {
                        let row = Arc::make_mut(registry).relationships.entry(from);
                        row.or_default().insert(to, *relation);
                    }
                }
                Action::GrantScience {
                    player: side,
                    science,
                } => {
                    if let Some(p) = self.script_player(current, side) {
                        self.grant_science(p, science);
                    }
                }
                Action::ScienceAvailability {
                    player: side,
                    science,
                    availability,
                } => {
                    if let Some(p) = self.script_player(current, side) {
                        self.set_science_availability(p, science, availability);
                    }
                }
                Action::TeamMoveTo { team, waypoint } => {
                    let goal = self
                        .waypoint_named(waypoint)
                        .map(|w| self.waypoint_location(w));
                    if let (Some(instance), Some(goal)) = (self.script_team(engine, team), goal) {
                        self.team_group_move(instance, goal);
                    }
                }
                Action::NamedAttackNamed { unit, victim } => self.named_attack(unit, victim),
                Action::NamedSetHeld { unit, held } => {
                    if let Some(index) = self.unit_named(unit).and_then(|o| self.index(o.actor.id))
                    {
                        self.objects[index].as_mut().unwrap().held = *held;
                    }
                }
                Action::TeamGuard { team } => self.team_guard(engine, team, None),
                Action::TeamGuardPosition { team, waypoint } => {
                    if let Some(w) = self.waypoint_named(waypoint) {
                        self.team_guard(engine, team, Some(self.waypoint_location(w)));
                    }
                }
                Action::TeamDelete { team, living } => self.team_delete(engine, team, *living),
                Action::TeamSetState { team, state } => {
                    if let Some(i) = self.script_team(engine, team) {
                        self.teams.as_mut().unwrap().instances[i as usize].state = state.clone();
                    }
                }
                Action::Face {
                    who,
                    team,
                    at,
                    waypoint,
                } => self.script_face(engine, who, *team, at, *waypoint),
                Action::NamedPauseSpecialPower { unit, power, pause } => {
                    self.named_pause_special_power(unit, power, *pause)
                }
                Action::AdjustSecondsTimer {
                    counter,
                    seconds,
                    add,
                } => {
                    let seconds = if *add { *seconds } else { -*seconds };
                    // REAL_TO_INT_CEIL(ConvertDurationFromMsecsToFrames(value*1000)).
                    let frames = seconds * 1000.0 * LOGICFRAMES_PER_SECOND as f32 / 1000.0;
                    engine.counter(counter).value += frames.ceil() as i32;
                }
                Action::UnitIdleForFrames { unit, frames } => {
                    self.unit_idle_for_frames(engine, unit, *frames)
                }
                Action::TeamGuardObject { team, unit } => {
                    self.team_guard_object(engine, team, unit)
                }
                Action::TeamDelaySeconds {
                    player: side,
                    seconds,
                } => {
                    if let Some(i) = self
                        .script_player(current, side)
                        .and_then(|p| self.ai_index(p))
                    {
                        self.ai(i).team_seconds = Some(*seconds);
                    }
                }
                Action::NamedUseCommandButtonOnPath {
                    unit,
                    ability,
                    path,
                } => self.named_use_command_button_on_path(unit, ability, path),
                Action::ExitBuilding { who, team } => self.exit_building(engine, who, *team),
                Action::PlayerExitAllBuildings { player: side } => {
                    if let Some(p) = self.script_player(current, side) {
                        self.player_exit_all_buildings(p);
                    }
                }
                Action::NamedGuard { unit } => self.named_guard(unit),
                Action::SetDefaultAttackPriority { set, priority } => {
                    if let Some(i) = self.attack_set_index(set) {
                        self.teams.as_mut().unwrap().attack_sets[i].default = *priority;
                    }
                }
                Action::NamedFireSpecialPowerAtNamed {
                    unit,
                    power,
                    target,
                } => {
                    let id = self.unit_named(unit).map(|o| o.actor.id);
                    let target = self.unit_named(target).map(|o| o.actor.id);
                    if let (Some(id), Some(target)) = (id, target)
                        && self.retained.special_powers.contains_key(power)
                    {
                        let target = crate::special_power::Target::Object(target);
                        self.do_special_power(id, power, target, true);
                    }
                }
                Action::PlayerPurchaseScience {
                    player: side,
                    science,
                } => {
                    if let Some(p) = self.script_player(current, side)
                        && self.retained.science.sciences.contains_key(science)
                    {
                        self.purchase_science(p, science);
                    }
                }
                Action::WaterChangeHeight {
                    water,
                    height,
                    seconds,
                    damage,
                } => self.script_water_height(water, *height, *seconds, *damage),
                Action::RadarHidden { hidden } => self.radar_hidden = *hidden,
                Action::PlayerRepairStructure { player, structure } => {
                    let id = self.unit_named(structure).map(|o| o.actor.id);
                    if let (Some(p), Some(id)) = (self.script_player(current, player), id) {
                        self.ai_repair_structure(p, id);
                    }
                }
                Action::RefreshRadar => self.radar_refreshes += 1,
                Action::SoundPlayNamed { sound, unit } => {
                    if let Some(id) = self.unit_named(unit).map(|o| o.actor.id) {
                        engine.sounds_named.push((self.tick, sound.clone(), id));
                    }
                }
                Action::SuspendSounds { suspend } => {
                    engine.sound_suspends.push((self.tick, *suspend));
                }
                // doCameoFlash: half-second flashes, made even so the cameo returns
                // to its own look (a missing button is a crash in the original).
                Action::CameoFlash { button, seconds } => {
                    if self.command_button(button).is_some() {
                        let mut count = LOGICFRAMES_PER_SECOND as i32 * seconds / 15;
                        if count % 2 == 1 {
                            count += 1;
                        }
                        engine
                            .cameo_flashes
                            .push((self.tick, button.clone(), count));
                    }
                }
                Action::ResumeSupplyTrucking => {
                    for id in self.human_units() {
                        let o = self.index(id).and_then(|i| self.objects[i].as_mut());
                        if let Some(ai) = o.and_then(|o| o.ai.as_mut())
                            && ai.is_idle()
                            && let Some(truck) = ai.truck_mut()
                        {
                            truck.force_wanting = true;
                        }
                    }
                }
                Action::NoEffect => {}
                Action::PlayerTransferOwnership { from, to } => {
                    if let (Some(from), Some(to)) = (
                        self.script_player(current, from),
                        self.script_player(current, to),
                    ) {
                        self.transfer_assets(from, to);
                    }
                }
                Action::SetTrainHeld { unit, held } => {
                    if let Some(id) = self.unit_named(unit).map(|o| o.actor.id) {
                        self.set_train_held(id, *held);
                    }
                }
                Action::SetUnmanned { target, team } => {
                    let ids = if *team {
                        self.script_team(engine, target)
                            .map_or(vec![], |i| self.team_members(i))
                    } else {
                        self.unit_named(target).map_or(vec![], |o| vec![o.actor.id])
                    };
                    for id in ids {
                        self.make_unmanned(id);
                    }
                }
                Action::DeleteAllUnmanned => {
                    let ids: Vec<u32> = self
                        .objects()
                        .filter(|o| o.unmanned)
                        .map(|o| o.actor.id)
                        .collect();
                    for id in ids {
                        self.queue_destroy(id);
                    }
                }
                Action::AddRankLevel { player, delta } => {
                    let rules = self.retained.science.clone();
                    if let Some(p) = self.script_player(current, player)
                        && let Some(rank) = self.ranks.get_mut(&p)
                    {
                        let before = rank.sciences.clone();
                        let level = rank.level + *delta;
                        rank.set_rank_level(&rules, level, self.rank_level_limit);
                        self.rank_sciences_added(p, &before);
                    }
                }
                Action::NamedSetEvacDisposition { unit, disposition } => {
                    let id = self.unit_named(unit).map(|o| o.actor.id);
                    if let Some(id) = id.filter(|&id| self.garrisonable(id))
                        && let Some(index) = self.index(id)
                    {
                        self.objects[index].as_mut().unwrap().evac = *disposition;
                    }
                }
                Action::SetStoppingDistance {
                    target,
                    team,
                    distance,
                } => {
                    let ids = if *team {
                        self.script_team(engine, target)
                            .map_or(vec![], |i| self.team_members(i))
                    } else {
                        self.unit_named(target).map_or(vec![], |o| vec![o.actor.id])
                    };
                    self.set_stopping_distance(&ids, *distance);
                }
                Action::DestroyAllContained { unit } => {
                    if let Some(id) = self.unit_named(unit).map(|o| o.actor.id) {
                        for rider in self.riders(id) {
                            self.kill_object(rider);
                        }
                    }
                }
                Action::DamageTeamMembers { team, amount } => {
                    if let Some(instance) = self.script_team(engine, team) {
                        for id in self.team_members(instance) {
                            if self.pending_destroy.contains(&id) {
                                continue;
                            }
                            if *amount < 0.0 {
                                self.kill_object(id);
                            } else {
                                self.attempt_damage(
                                    id,
                                    *amount,
                                    crate::damage_types::DamageType::Unresistable,
                                    "NORMAL",
                                );
                            }
                        }
                    }
                }
                Action::NamedSetBoobyTrapped { template, unit } => {
                    if self.template_index(template).is_some()
                        && let Some(id) = self.unit_named(unit).map(|o| o.actor.id)
                    {
                        self.booby_trap(template, id);
                    }
                }
                Action::TeamRemoveAllOverrideRelations { team } => {
                    if let Some(t) = self.script_team(engine, team)
                        && let Some(system) = self.teams.as_mut()
                    {
                        let instance = &mut system.instances[t as usize];
                        instance.relations.clear();
                        instance.player_relations.clear();
                    }
                }
                Action::NamedGarrisonNearest { unit } => self.named_garrison_nearest(unit),
                Action::UnitMoveTowardsNearest { unit, types, area } => {
                    self.unit_move_towards_nearest(engine, current, unit, types, area)
                }
                // doBorderSwitch: the replay observer's permanent reveal is redone
                // around the switch.
                Action::MapSwitchBorder { index } => {
                    let observer = self.players.as_ref().and_then(|r| {
                        r.players
                            .iter()
                            .find(|p| p.key == "ReplayObserver")
                            .map(|p| p.id)
                    });
                    if let (Some(p), Some(shroud)) = (observer, &mut self.shroud) {
                        shroud.undo_reveal_map_permanently(p);
                    }
                    if let Ok(index) = usize::try_from(*index) {
                        self.set_active_boundary(index);
                    }
                    if let (Some(p), Some(shroud)) = (observer, &mut self.shroud) {
                        shroud.reveal_map_permanently(p);
                    }
                }
                Action::TeamGuardSupplyCenter { team, supplies } => {
                    let enemy = self.skirmish_enemy(current);
                    if let Some(instance) = self.script_team(engine, team) {
                        let owner = self.team_owner(instance);
                        if let Some(at) = self.ai_guard_supply_center(owner, enemy, *supplies) {
                            self.team_guard(engine, team, Some(at));
                        }
                    }
                }
                Action::NamedGarrisonBuilding { unit, building } => {
                    self.named_garrison_building(unit, building)
                }
                Action::NamedAttackArea { unit, area } => {
                    self.named_attack_area(current, unit, area)
                }
                Action::NamedStop { unit } => self.named_stop(unit),
                Action::ExitSpecificBuilding { building } => self.exit_specific_building(building),
                // Real seconds to whole frames, truncated.
                Action::HulkLifetime { seconds } => {
                    self.hulk_lifetime = (*seconds >= 0.0)
                        .then_some((*seconds * LOGICFRAMES_PER_SECOND as f32) as i32);
                }
                Action::NamedToppleDirection { unit, direction } => {
                    if !unit.is_empty() {
                        self.topple_directions.retain(|(n, _)| n != unit);
                        self.topple_directions.insert(0, (unit.clone(), *direction));
                    }
                }
                Action::Scoring { enabled } => self.scoring_disabled = !*enabled,
                Action::TeamSetBoobyTrapped { template, team } => {
                    self.team_set_booby_trapped(engine, template, team)
                }
                Action::TeamUseCommandButtonOnNamed {
                    team,
                    ability,
                    target,
                } => {
                    let target = self.unit_named(target).map(|o| o.actor.id);
                    let button = self.retained.command_buttons.get(ability).cloned();
                    if let (Some(instance), Some(target), Some(button)) =
                        (self.script_team(engine, team), target, button)
                    {
                        for id in self.team_group(instance) {
                            self.do_command_button_at_object(id, &button, target);
                        }
                    }
                }
                Action::TeamWanderInPlace { team } => self.team_wander_in_place(engine, team),
                Action::PlayerSelectSkillset {
                    player: side,
                    skillset,
                } => {
                    if let Some(p) = self.script_player(current, side) {
                        self.player_select_skillset(p, *skillset);
                    }
                }
                Action::NamedExitAll { unit } => self.named_exit_all(unit),
                Action::MoveCameraTo {
                    waypoint,
                    seconds,
                    stutter,
                    ease_in,
                    ease_out,
                } => {
                    // The first waypoint of the name, at its own location.
                    if let Some(w) = self.waypoints.iter().find(|w| w.name == *waypoint) {
                        let [x, y] = w.position;
                        let destination = [x, y, self.ground_height(x, y)];
                        let request = crate::scripts::CameraRequest::MoveTo {
                            destination,
                            milliseconds: (seconds * 1000.0).trunc(),
                            shutter: (stutter * 1000.0).trunc(),
                            ease_in: ease_in * 1000.0,
                            ease_out: ease_out * 1000.0,
                        };
                        engine.push_camera((self.steps(), request));
                    }
                }
                Action::CameraShakerAt {
                    waypoint,
                    amplitude,
                    seconds,
                    radius,
                } => {
                    // A missing waypoint dereferences null in the original.
                    if let Some(w) = self.waypoint_named(waypoint) {
                        let request = crate::scripts::CameraRequest::Shaker {
                            at: self.waypoint_location(w),
                            radius: *radius,
                            seconds: *seconds,
                            degrees: *amplitude,
                        };
                        engine.push_camera((self.steps(), request));
                    }
                }
                Action::CameraMotionBlurJump { waypoint, saturate } => {
                    if let Some(w) = self.waypoint_named(waypoint) {
                        let request = crate::scripts::CameraRequest::MotionBlur {
                            zoom_in: true,
                            saturate: *saturate,
                            jump: Some(self.waypoint_location(w)),
                        };
                        engine.push_camera((self.steps(), request));
                    }
                }
                Action::CameraLookToward { waypoint } => {
                    if let Some(w) = self.waypoint_named(waypoint) {
                        let at = self.waypoint_location(w);
                        let request = crate::scripts::CameraRequest::LookToward { at };
                        engine.push_camera((self.steps(), request));
                    }
                }
                Action::MoveCameraAlongPath {
                    waypoint,
                    seconds,
                    stutter,
                    ease_in,
                    ease_out,
                } => {
                    if let Some(first) = self.waypoint_named(waypoint) {
                        engine.push_camera((
                            self.steps(),
                            crate::scripts::CameraRequest::MoveAlongPath {
                                first,
                                milliseconds: (seconds * 1000.0).trunc(),
                                shutter: (stutter * 1000.0).trunc(),
                                ease_in: ease_in * 1000.0,
                                ease_out: ease_out * 1000.0,
                            },
                        ));
                    }
                }
                Action::SetupCamera {
                    waypoint,
                    look_toward,
                    zoom,
                    pitch,
                } => {
                    if let (Some(w), Some(at)) = (
                        self.waypoint_named(waypoint),
                        self.waypoint_named(look_toward),
                    ) {
                        engine.push_camera((
                            self.steps(),
                            crate::scripts::CameraRequest::Setup {
                                destination: self.waypoint_location(w),
                                look_toward: self.waypoint_location(at),
                                zoom: *zoom,
                                pitch: *pitch,
                            },
                        ));
                    }
                }
                Action::ResetCamera {
                    waypoint,
                    seconds,
                    ease_in,
                    ease_out,
                } => {
                    if let Some(w) = self.waypoint_named(waypoint) {
                        engine.push_camera((
                            self.steps(),
                            crate::scripts::CameraRequest::Reset {
                                destination: self.waypoint_location(w),
                                milliseconds: (seconds * 1000.0).trunc(),
                                ease_in: ease_in * 1000.0,
                                ease_out: ease_out * 1000.0,
                            },
                        ));
                    }
                }
                Action::CameraFinalLookToward { waypoint } => {
                    if let Some(w) = self.waypoint_named(waypoint) {
                        engine.push_camera((
                            self.steps(),
                            crate::scripts::CameraRequest::FinalLookToward {
                                at: self.waypoint_location(w),
                            },
                        ));
                    }
                }
                Action::CameraRotateToward {
                    waypoint,
                    seconds,
                    ease_in,
                    ease_out,
                    reverse,
                } => {
                    if let Some(w) = self.waypoint_named(waypoint) {
                        engine.push_camera((
                            self.steps(),
                            crate::scripts::CameraRequest::RotateToward {
                                at: self.waypoint_location(w),
                                milliseconds: (seconds * 1000.0).trunc(),
                                ease_in: ease_in * 1000.0,
                                ease_out: ease_out * 1000.0,
                                reverse: *reverse,
                            },
                        ));
                    }
                }
                Action::CameraLookTowardObject {
                    unit,
                    seconds,
                    hold,
                    ease_in,
                    ease_out,
                } => {
                    if let Some(o) = self.unit_named(unit) {
                        engine.push_camera((
                            self.steps(),
                            crate::scripts::CameraRequest::RotateTowardObject {
                                object: o.actor.id,
                                milliseconds: (seconds * 1000.0).trunc(),
                                hold: (hold * 1000.0).trunc(),
                                ease_in: ease_in * 1000.0,
                                ease_out: ease_out * 1000.0,
                            },
                        ));
                    }
                }
                Action::CameraLock { unit, snap, tether } => {
                    if let Some(o) = self.unit_named(unit) {
                        engine.push_camera((
                            self.steps(),
                            crate::scripts::CameraRequest::Lock {
                                object: o.actor.id,
                                snap: *snap,
                                tether: *tether,
                            },
                        ));
                    }
                }
                Action::Camera { request } => engine.push_camera((self.steps(), request.clone())),
                Action::CameraSlave { unit, bone } => {
                    let object = self.unit_named(unit).map(|o| o.actor.id);
                    let request = crate::scripts::CameraRequest::Slave {
                        object,
                        bone: bone.clone(),
                    };
                    engine.push_camera((self.steps(), request));
                }
                Action::MapRevealAllPermanently { player } => {
                    let players = self.vision_players(current, player);
                    if let Some(shroud) = self.shroud.as_mut() {
                        for p in players {
                            shroud.reveal_map_permanently(p);
                        }
                    }
                }
                Action::MapEntire { player, change } => {
                    let players = self.vision_players(current, player);
                    if let Some(shroud) = self.shroud.as_mut() {
                        for p in players {
                            match change {
                                crate::scripts::MapChange::Reveal => shroud.reveal_map(p),
                                crate::scripts::MapChange::UndoPermanentReveal => {
                                    shroud.undo_reveal_map_permanently(p)
                                }
                                crate::scripts::MapChange::Shroud => shroud.shroud_map(p),
                            }
                        }
                    }
                }
                Action::MapAtWaypoint {
                    waypoint,
                    radius,
                    player,
                    shroud: cover,
                } => {
                    let players = self.vision_players(current, player);
                    let at = self
                        .waypoint_named(waypoint)
                        .map(|w| self.waypoints[w].position);
                    if let (Some(at), Some(shroud)) = (at, self.shroud.as_mut()) {
                        if *cover {
                            shroud.cover_pulse(at, *radius, &players);
                        } else {
                            // A quick look, so a radar jammer still works.
                            shroud.reveal(at, *radius, &players);
                            shroud.undo_reveal(at, *radius, &players);
                        }
                    }
                }
                Action::MapRevealNamed {
                    waypoint,
                    radius,
                    player,
                    name,
                } => {
                    // createNamedMapReveal keeps an existing reveal of the name.
                    if !engine.named_reveals.iter().any(|r| r.name == *name) {
                        engine.named_reveals.push(crate::scripts::NamedReveal {
                            name: name.clone(),
                            waypoint: waypoint.clone(),
                            radius: *radius,
                            player: player.clone(),
                        });
                    }
                    self.named_reveal(engine, current, name, true);
                }
                Action::MapUndoRevealNamed { name } => {
                    self.named_reveal(engine, current, name, false);
                    if let Some(i) = engine.named_reveals.iter().position(|r| r.name == *name) {
                        engine.named_reveals.remove(i);
                    }
                }
                Action::CreateReinforcementTeam { team, waypoint } => {
                    self.create_reinforcements(engine, team, waypoint)
                }
                Action::CreateNamedOnTeam {
                    unit,
                    template,
                    team,
                    waypoint,
                } => self.create_named_on_team(engine, unit, template, team, waypoint),
                Action::TeamGuardInTunnelNetwork { team } => {
                    self.team_guard_in_tunnel_network(engine, team)
                }
                Action::TeamEnterNamed { team, unit } => self.team_enter_named(engine, team, unit),
                Action::TeamExitAll { team } => self.team_exit_all(engine, team),
                Action::TeamUseCommandButton { team, ability } => {
                    self.team_use_command_button(engine, team, ability)
                }
                Action::TeamUseCommandButtonOnNearestType {
                    team,
                    ability,
                    object_type,
                } => {
                    self.team_use_command_button_on_nearest_type(engine, team, ability, object_type)
                }
                Action::TeamHuntWithButton { team, ability } => {
                    self.team_hunt_with_button(engine, team, ability)
                }
                Action::WarehouseSetValue { warehouse, cash } => {
                    self.warehouse_set_value(warehouse, *cash)
                }
                Action::BuildSupplyCenter {
                    player,
                    template,
                    cash,
                } => {
                    if let Some(p) = self.script_player(current, player) {
                        self.ai_build_by_supplies(p, *cash, template);
                    }
                }
                Action::FireSpecialPowerAtMostCost { player, power } => {
                    if let Some(p) = self.script_player(current, player) {
                        self.fire_special_power_at_most_cost(p, power);
                    }
                }
                Action::SetRankLevel { player, level } => {
                    let rules = self.retained.science.clone();
                    if let Some(p) = self.script_player(current, player)
                        && let Some(rank) = self.ranks.get_mut(&p)
                    {
                        let before = rank.sciences.clone();
                        rank.set_rank_level(&rules, *level, self.rank_level_limit);
                        self.rank_sciences_added(p, &before);
                    }
                }
                Action::GiveMoney { player, amount } => {
                    if let Some(p) = self.script_player(current, player)
                        && let Some(c) = self.construction.as_mut()
                        && let Some(m) = c.report.players.get_mut(&p)
                    {
                        m.money = m.money.saturating_add_signed(*amount);
                        if *amount > 0 {
                            self.academy_income(p);
                        }
                    }
                }
                Action::BaseConstruction { player, enabled } => {
                    if let Some(p) = self.script_player(current, player) {
                        self.set_can_build(p, Some(*enabled), None);
                    }
                }
                Action::UnitConstruction { player, enabled } => {
                    if let Some(p) = self.script_player(current, player) {
                        self.set_can_build(p, None, Some(*enabled));
                    }
                }
                Action::DrawSkyBox { draw } => engine.draw_sky_box = *draw,
                Action::FreezeTime { frozen } => engine.freeze_by_script = *frozen,
                Action::CameraFreezeTime => engine.motion.freeze = true,
                Action::RadarForce { on } => self.radar_forced = *on,
                Action::ObjectSound { unit, enable } => {
                    if let Some(object) = self.unit_named(unit).map(|o| o.actor.id) {
                        self.notices.push(Notice::ObjectSound {
                            object,
                            enable: *enable,
                        });
                    }
                }
                Action::SpeechPlay { dialog, .. } => {
                    engine.speech.push((self.tick, dialog.clone()));
                }
                Action::Ui { request } => engine.ui.push((self.tick, request.clone())),
                Action::ShowNamedTimer {
                    counter,
                    text,
                    countdown,
                } => {
                    let timer = crate::scripts::NamedTimer {
                        counter: counter.clone(),
                        text: text.clone(),
                        countdown: *countdown,
                    };
                    let timers = &mut engine.named_timers;
                    match timers.binary_search_by(|t| t.counter.as_str().cmp(counter)) {
                        Ok(i) => timers[i] = timer,
                        Err(i) => timers.insert(i, timer),
                    }
                }
                Action::HideNamedTimer { counter } => {
                    engine.named_timers.retain(|t| t.counter != *counter);
                }
                Action::NamedTimerDisplay { on } => engine.named_timers_hidden = !on,
                Action::EndGame { outcome } => {
                    use crate::scripts::{FRAMES_TO_SHOW_WIN_LOSE_MESSAGE, Outcome};
                    let tick = self.tick;
                    let observer = self.local_player().is_none();
                    let e = &mut engine.ending;
                    // closeWindows: the open message window goes first.
                    e.window = None;
                    match outcome {
                        Outcome::LocalDefeat => {
                            e.local_defeat_shown = true;
                            if !observer {
                                e.window = Some((Outcome::LocalDefeat, tick));
                            }
                            e.close_timer = Some(FRAMES_TO_SHOW_WIN_LOSE_MESSAGE);
                        }
                        _ => {
                            e.input_disabled = true;
                            e.victorious |= *outcome == Outcome::Victory;
                            let shown = if observer || e.local_defeat_shown {
                                Outcome::Observer
                            } else {
                                *outcome
                            };
                            e.window = Some((shown, tick));
                            e.end_timer = Some(FRAMES_TO_SHOW_WIN_LOSE_MESSAGE);
                        }
                    }
                }
                Action::ExcludeFromScoreScreen { player: side } => {
                    if let Some(p) = self.script_player(current, side) {
                        self.unlisted_players.insert(p);
                    }
                }
                Action::ObjectPanelFlag {
                    target,
                    team,
                    flag,
                    on,
                } => {
                    let ids = if *team {
                        self.script_team(engine, target)
                            .map_or(vec![], |i| self.team_members(i))
                    } else {
                        self.unit_named(target).map_or(vec![], |o| vec![o.actor.id])
                    };
                    for id in ids {
                        self.object_panel_flag(id, flag, *on);
                    }
                }
                // doEnableOrDisableObjectDifficultyBonuses: every object, then the
                // flag for new objects.
                Action::AllowBonuses { on } => {
                    for index in 0..self.objects.len() {
                        if self.objects[index].is_some() {
                            self.set_receiving_difficulty_bonus(index, *on);
                        }
                    }
                    self.no_difficulty_bonus = !*on;
                }
                Action::SkillPointsModifier {
                    player: side,
                    modifier,
                } => {
                    if let Some(p) = self.script_player(current, side)
                        && let Some(rank) = self.ranks.get_mut(&p)
                    {
                        rank.skill_modifier = Some(*modifier);
                    }
                }
                Action::NamedSetAttitude { unit, attitude } => {
                    let id = self.unit_named(unit).map(|o| o.actor.id);
                    if let Some(index) = id.and_then(|id| self.index(id))
                        && let Some(ai) = self.objects[index].as_mut().unwrap().ai.as_mut()
                    {
                        ai.set_attitude(*attitude as i8);
                    }
                }
                Action::PlayerHunt { player: side } => {
                    if let Some(p) = self.script_player(current, side) {
                        self.player_hunt(p);
                    }
                }
                Action::PlayerKill { player: side } => {
                    if let Some(p) = self.script_player(current, side) {
                        self.kill_player(p);
                    }
                }
                Action::NamedSpecialPowerDisplay { unit, show } => {
                    if let Some(id) = self.unit_named(unit).map(|o| o.actor.id) {
                        let request = UiRequest::SuperweaponHidden {
                            object: id,
                            hidden: !*show,
                        };
                        engine.ui.push((self.tick, request));
                    }
                }
                Action::AudioRemove { event } => engine.audio_removals.push(event.clone()),
                Action::TeamUseCommandButtonAtWaypoint {
                    team,
                    ability,
                    waypoint,
                } => self.team_use_command_button_at_waypoint(engine, team, ability, waypoint),
                Action::UnitSequentialScript {
                    unit,
                    script,
                    loops,
                } => self.unit_start_sequential(engine, unit, script, *loops),
                Action::UnitStopSequential { unit } => self.unit_stop_sequential(engine, unit),
                Action::SetAttackPriorityKindOf {
                    set,
                    kind,
                    priority,
                } => self.set_attack_priority_kind(set, kind, *priority),
                Action::NamedApplyAttackPrioritySet { unit, set } => {
                    self.named_apply_attack_priority_set(unit, set)
                }
                Action::AttackTeam {
                    attacker,
                    named,
                    victim,
                } => self.attack_team_order(engine, attacker, *named, victim),
                Action::NamedTransferOwnership { unit, player: side } => {
                    let id = self.unit_named(unit).map(|o| o.actor.id);
                    if let (Some(id), Some(p)) = (id, self.script_player(current, side)) {
                        self.named_transfer(id, p);
                    }
                }
                Action::NamedEnterNamed { unit, target } => {
                    let target = self.unit_named(target).map(|o| o.actor.id);
                    if let Some(target) = target
                        && let Some(id) = self.script_unit_normal(unit)
                    {
                        self.group_enter(&[id], target);
                    }
                }
                Action::ModifyBuildability { template, status } => {
                    if self.template_index(template).is_some() {
                        self.buildable_overrides.retain(|(t, _)| t != template);
                        self.buildable_overrides
                            .push((template.clone(), (*status).clamp(0, 3) as u8));
                    }
                }
                Action::SetStealthEnabled {
                    target,
                    team,
                    enabled,
                } => {
                    let ids = if *team {
                        self.script_team(engine, target)
                            .map_or(vec![], |i| self.team_members(i))
                    } else {
                        self.unit_named(target).map_or(vec![], |o| vec![o.actor.id])
                    };
                    for id in ids {
                        let index = self.index(id).unwrap();
                        self.objects[index].as_mut().unwrap().script_unstealthed = !*enabled;
                    }
                }
                Action::ChooseVictimAlwaysNormal { on } => engine.choose_victim_always_normal = *on,
                Action::Unported { name } => self.script_boundary(engine, "action", name),
            }
        }
    }
    /// ScriptEngine::callSubroutine: an active subroutine group's scripts, else a
    /// subroutine script; other names do nothing.
    fn call_subroutine(&mut self, engine: &mut Engine, current: u32, name: &str) {
        if let Some((l, g)) = engine.find_group(name) {
            let group = &engine.lists[l].groups[g];
            if group.subroutine && group.active {
                for s in 0..group.scripts.len() {
                    if !engine.lists[l].groups[g].scripts[s].subroutine {
                        self.execute_script(engine, current, (l, Some(g), s));
                    }
                }
            }
        } else if let Some(at) = engine.find_script(name)
            && engine.script(at).subroutine
        {
            self.execute_script(engine, current, at);
        }
    }
    /// TeamPrototype keeps a private duplicate, independent of the ordinary script's
    /// active/one-shot state. duplicate resets frameToEvaluate; first evaluation is immediate.
    pub(super) fn evaluate_team_production(&mut self, prototype: usize, player: u32) -> bool {
        let Some(mut engine) = self.scripts.take() else {
            return false;
        };
        let cache = self.teams.as_ref().unwrap().conditions[prototype].clone();
        let mut script = if cache.checked {
            cache.script
        } else {
            let name = &self.teams.as_ref().unwrap().specs[prototype].condition;
            engine
                .find_script(name)
                .map(|at| engine.script(at).clone())
                .filter(|s| s.allows_difficulty(self.player_difficulty(player)))
                .map(|mut s| {
                    s.frame_to_evaluate = 0;
                    s
                })
        };
        let mut result = false;
        if let Some(s) = &mut script
            && (!cache.checked || self.tick >= s.frame_to_evaluate)
        {
            if cache.checked && s.delay_seconds > 0 {
                s.frame_to_evaluate = self.tick + s.delay_seconds as u32 * 30;
            }
            result = self
                .evaluate_script_terms(&mut engine, player, s)
                .unwrap_or(false);
        }
        self.teams.as_mut().unwrap().conditions[prototype] = crate::teams::ConditionCopy {
            checked: true,
            script,
        };
        self.scripts = Some(engine);
        result
    }
    pub(super) fn team_script_has_actions(&self, name: &str) -> bool {
        self.scripts
            .as_ref()
            .and_then(|e| {
                e.find_script(name)
                    .map(|at| !e.script(at).actions.is_empty())
            })
            .unwrap_or(false)
    }
    pub(super) fn team_script_actions(&mut self, player: u32, instance: Option<u32>, name: &str) {
        let Some(mut engine) = self.scripts.take() else {
            return;
        };
        self.team_script_actions_in(&mut engine, player, instance, name);
        self.scripts = Some(engine);
    }
    pub(super) fn team_script_actions_in(
        &mut self,
        engine: &mut Engine,
        player: u32,
        instance: Option<u32>,
        name: &str,
    ) {
        if let Some(at) = engine.find_script(name) {
            let actions = engine.script(at).actions.clone();
            let old = engine.calling_team;
            engine.calling_team = instance;
            self.execute_actions(
                engine,
                if instance.is_some() { player } else { 0 },
                &actions,
            );
            engine.calling_team = old;
        }
    }
    /// ScriptEngine::runScript with the team as `<This Team>`.
    pub(super) fn run_team_script(
        &mut self,
        engine: &mut Engine,
        player: u32,
        instance: u32,
        name: &str,
    ) {
        let old = engine.calling_team;
        engine.calling_team = Some(instance);
        self.call_subroutine(engine, player, name);
        engine.calling_team = old;
    }
}
