//! AISkirmishPlayer's base building (AISkirmishPlayer.cpp / AIPlayer.cpp): newMap's
//! rotated SkirmishBuildList and replaced command center, doBaseBuilding's timers,
//! processBaseBuilding, buildStructureWithDozer's placement search, findDozer,
//! isLocationSafe, buildSpecificAIBuilding, buildBySupplies and acquireEnemy.
//! Mission computer players run the base AIPlayer on the same state (`mission`):
//! newMap's factories, the one-per-pass processBaseBuilding, the smaller placement
//! search, and no enemy, specific buildings or base defenses.
//! Economy work orders run through production; base defenses and upgrades are in
//! `defense`. Bridge repair remains a boundary.
use super::*;
use crate::construction::Stage;
mod defense;
pub(super) mod economy;
mod repair;

const LOGICFRAMES_PER_SECOND: i32 = 30;
const PATHFIND_CELL_SIZE: f32 = 10.0;
/// AIPlayer.cpp SUPPLY_CENTER_CLOSE_DIST.
const SUPPLY_CENTER_CLOSE_DIST: f32 = 20.0 * PATHFIND_CELL_SIZE;
/// PartitionManager.h HUGE_DIST.
const HUGE_DIST: f32 = 1000000.0;
/// BuildListInfo::UNLIMITED_REBUILDS.
const UNLIMITED_REBUILDS: u32 = 0xFFFF_FFFF;

/// The AIData values base building reads.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub structure_seconds: f32,
    pub resources_poor: i32,
    pub resources_wealthy: i32,
    pub structures_poor_mod: f32,
    pub structures_wealthy_mod: f32,
    pub rebuild_delay_seconds: i32,
    pub supply_center_safe_radius: f32,
    pub rotate_skirmish_bases: bool,
    /// SkirmishBaseDefenseExtraDistance.
    pub base_defense_extra_distance: f32,
}
/// One SkirmishBuildList `Structure` (angle in radians).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Structure {
    pub template: String,
    pub location: [f32; 2],
    pub rebuilds: u32,
    pub angle: f32,
    pub initially_built: bool,
    pub automatic: bool,
    /// A map build list's buildingName, initial health percent and unsellable flag.
    #[serde(default)]
    pub name: String,
    #[serde(default = "full_health")]
    pub health: i32,
    #[serde(default)]
    pub unsellable: bool,
}
fn full_health() -> i32 {
    100
}
/// One skirmish AI player: its side's build list and desired gatherers
/// (SideInfo ResourceGatherers for its difficulty).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    pub player: u32,
    pub build_list: Vec<Structure>,
    pub gatherers: i32,
    /// Its SideInfo's BaseDefenseStructure1 (None without a SideInfo).
    pub base_defense: Option<String>,
    /// A mission computer player (AIPlayer) with its map side's build list.
    #[serde(default)]
    pub mission: bool,
}
/// BuildListInfo.
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct Entry {
    pub template: String,
    pub location: [f32; 3],
    pub angle: f32,
    pub rebuilds: u32,
    pub initially_built: bool,
    pub automatic: bool,
    pub priority: bool,
    pub object: Option<u32>,
    pub timestamp: u32,
    pub under_construction: bool,
    /// checkForSupplyCenter's desired gatherers (supply centers only).
    pub gatherers: Option<i32>,
    pub current_gatherers: i32,
    #[serde(default)]
    pub name: String,
    #[serde(default = "full_health")]
    pub health: i32,
    #[serde(default)]
    pub unsellable: bool,
}
impl Entry {
    fn buildable(&self) -> bool {
        self.rebuilds > 0 || self.rebuilds == UNLIMITED_REBUILDS
    }
}
/// AISkirmishPlayer (with the Player flags it reads).
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct Player {
    pub player: u32,
    pub build_list: Vec<Entry>,
    pub structure_timer: i32,
    pub build_delay: i32,
    pub ready: bool,
    pub team_delay: i32,
    pub team_timer: i32,
    /// `m_teamSeconds` once a script set it (SET_BASE_CONSTRUCTION_SPEED); AIData's
    /// TeamSeconds otherwise.
    #[serde(default)]
    pub team_seconds: Option<i32>,
    /// `m_supplySourceAttackCheckFrame`.
    #[serde(default)]
    supply_attack_check: u32,
    pub team_ready: bool,
    pub build_queue: Vec<economy::Order>,
    pub ready_queue: Vec<economy::Order>,
    pub base_center: [f32; 2],
    pub base_radius: f32,
    pub enemy: Option<u32>,
    frame_to_check_enemy: u32,
    warehouse: Option<u32>,
    pub frame_last_building_built: u32,
    gatherers: i32,
    base_defense: Option<String>,
    pub defenses: defense::Defenses,
    /// AIPlayer's structure repair queue (PLAYER_REPAIR_NAMED_STRUCTURE).
    #[serde(default)]
    pub repair: repair::Repair,
    /// AIPlayer rather than AISkirmishPlayer.
    #[serde(default)]
    pub mission: bool,
}
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct System {
    pub rules: Rules,
    pub players: Vec<Player>,
    /// Per template: PlacementViewAngle.
    pub(super) angles: Arc<[f32]>,
}

fn normalize(v: [f32; 2]) -> [f32; 2] {
    let length = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if length == 0.0 {
        v
    } else {
        [v[0] / length, v[1] / length]
    }
}

impl World {
    pub fn skirmish_ai(&self) -> Option<&System> {
        self.skirmish.as_deref()
    }
    /// ThePlayerList->newMap for the AI players (after the starting buildings): a
    /// skirmish AI takes its side's build list, rotated to its start, and rebuilds
    /// its command center from it; a mission AI adds its factories to its map build
    /// list. `angles` are the templates' PlacementViewAngle, `producers` whether
    /// each template has a ProductionUpdate.
    pub fn enable_skirmish_ai(
        &mut self,
        rules: Rules,
        setups: Vec<Setup>,
        angles: Vec<f32>,
        producers: Vec<bool>,
    ) -> Result<(), String> {
        let registry = self.players.clone().ok_or("skirmish AI needs players")?;
        if self.tick != 0
            || self.skirmish.is_some()
            || self.construction.is_none()
            || self.pathfinder.is_none()
            || angles.len() != self.templates.len()
            || producers.len() != self.templates.len()
        {
            return Err("skirmish AI requires a fresh construction world".into());
        }
        let mut players = vec![];
        for p in &registry.players {
            let Some(setup) = setups
                .iter()
                .find(|s| s.player == p.id && s.mission != p.skirmish)
            else {
                continue;
            };
            players.push(Player {
                player: p.id,
                build_list: setup
                    .build_list
                    .iter()
                    .map(|s| Entry {
                        template: s.template.clone(),
                        location: [s.location[0], s.location[1], 0.0],
                        angle: s.angle,
                        rebuilds: s.rebuilds,
                        initially_built: s.initially_built,
                        automatic: s.automatic,
                        priority: false,
                        object: None,
                        timestamp: 0,
                        under_construction: false,
                        gatherers: None,
                        current_gatherers: 0,
                        name: s.name.clone(),
                        health: s.health,
                        unsellable: s.unsellable,
                    })
                    .collect(),
                structure_timer: 2,
                build_delay: 0,
                ready: false,
                team_delay: 0,
                team_seconds: None,
                supply_attack_check: 0,
                team_timer: 2,
                team_ready: false,
                build_queue: vec![],
                ready_queue: vec![],
                base_center: [0.0; 2],
                base_radius: 0.0,
                enemy: None,
                frame_to_check_enemy: 0,
                warehouse: None,
                frame_last_building_built: 0,
                gatherers: setup.gatherers,
                base_defense: setup.base_defense.clone(),
                defenses: Default::default(),
                repair: Default::default(),
                mission: setup.mission,
            });
        }
        if players.len() != setups.len() {
            return Err("AI setup for a player that is not of its kind".into());
        }
        self.skirmish = Some(Box::new(System {
            rules,
            players,
            angles: angles.into(),
        }));
        for i in 0..self.skirmish.as_ref().unwrap().players.len() {
            if self.ai_ref(i).mission {
                // AIPlayer::AIPlayer turns AI production off by default; a mission's
                // scripts turn it on (AISkirmishPlayer's leaves it on).
                self.set_can_build(self.ai_ref(i).player, None, Some(false));
                self.ai_mission_new_map(i, &producers)?;
            } else {
                self.ai_new_map(i)?;
            }
        }
        Ok(())
    }
    pub(super) fn ai(&mut self, i: usize) -> &mut Player {
        &mut self.skirmish.as_mut().unwrap().players[i]
    }
    pub(super) fn ai_ref(&self, i: usize) -> &Player {
        &self.skirmish.as_ref().unwrap().players[i]
    }
    pub(super) fn ai_index(&self, player: u32) -> Option<usize> {
        self.skirmish
            .as_ref()?
            .players
            .iter()
            .position(|p| p.player == player)
    }
    pub(super) fn ai_enemy(&self, player: u32) -> Option<u32> {
        let i = self.ai_index(player)?;
        self.skirmish.as_ref().unwrap().players[i].enemy
    }
    pub(super) fn template_index(&self, name: &str) -> Option<usize> {
        self.templates.iter().position(|t| t.name == name)
    }
    /// The templates `names` find (`TheThingFactory->findTemplate`), unknown ones dropped.
    pub(super) fn templates_named<S: AsRef<str>>(&self, names: &[S]) -> Vec<usize> {
        names
            .iter()
            .filter_map(|n| self.template_index(n.as_ref()))
            .collect()
    }
    /// `ThingTemplate::isEquivalentTo` between template indices.
    pub(super) fn equivalent(&self, a: usize, b: usize) -> bool {
        a == b || self.templates[a].is_equivalent_to(&self.templates[b])
    }
    fn ground(&self, x: f32, y: f32) -> f32 {
        self.terrain
            .as_ref()
            .and_then(|t| t.sample(x, y).ok())
            .map_or(0.0, |s| s.height)
    }
    /// AISkirmishPlayer::newMap.
    fn ai_new_map(&mut self, i: usize) -> Result<(), String> {
        self.ai_adjust_build_list(i);
        self.ai_compute_base_center(i);
        self.ai_initial_builds(i, 0)
    }
    /// AIPlayer::newMap: Player::addToBuildList prepends each of the player's
    /// producers (unrebuildable, already standing; the object list runs newest
    /// first, so the oldest ends up first), then only the map's own entries are
    /// built or get their extra rebuild.
    fn ai_mission_new_map(&mut self, i: usize, producers: &[bool]) -> Result<(), String> {
        let player = self.ai_ref(i).player;
        let added: Vec<Entry> = self
            .objects()
            .filter(|o| o.actor.player == player && producers[o.template])
            .map(|o| Entry {
                template: self.templates[o.template].name.clone(),
                location: o.position,
                angle: self.orientation(o.actor.id).unwrap_or(0.0),
                rebuilds: 0,
                initially_built: false,
                automatic: true,
                priority: false,
                object: Some(o.actor.id),
                timestamp: 0,
                under_construction: false,
                gatherers: None,
                current_gatherers: 0,
                name: String::new(),
                health: 100,
                unsellable: false,
            })
            .collect();
        let start = added.len();
        self.ai(i).build_list.splice(0..0, added);
        self.ai_compute_base_center(i);
        self.ai_initial_builds(i, start)
    }
    /// newMap's tail: build the initially built entries from `start` on; the others'
    /// first build consumes a rebuild, so they gain one.
    fn ai_initial_builds(&mut self, i: usize, start: usize) -> Result<(), String> {
        for k in start..self.ai_ref(i).build_list.len() {
            let e = &self.ai_ref(i).build_list[k];
            if e.template.is_empty() || self.template_index(&e.template).is_none() {
                continue;
            }
            if e.initially_built {
                self.ai_build_structure_now(i, k)?;
            } else if self.ai_ref(i).build_list[k].rebuilds != UNLIMITED_REBUILDS {
                self.ai(i).build_list[k].rebuilds += 1;
            }
        }
        Ok(())
    }
    /// AISkirmishPlayer::adjustBuildList: the start command center goes, and the list
    /// turns around its command center entry onto it. The rotation loop tests the
    /// list head's template, not each entry's (a source quirk: with a command center
    /// first, every entry moves).
    fn ai_adjust_build_list(&mut self, i: usize) {
        let player = self.ai(i).player;
        let Some(cc) = self
            .objects()
            .find(|o| {
                o.actor.player == player && self.templates[o.template].is_kind_of("COMMANDCENTER")
            })
            .map(|o| (o.actor.id, o.position))
        else {
            self.boundary(0, "skirmish AI: no starting command center");
            return;
        };
        let start = cc.1;
        // onStructureUndone: removeObjectBuilt (the spent money stays).
        self.score_built(cc.0, false);
        self.destroy(cc.0).expect("start command center");
        let is_cc = |w: &World, name: &str| {
            w.template_index(name)
                .is_some_and(|t| w.templates[t].is_kind_of("COMMANDCENTER"))
        };
        let mut build = [0.0f32; 3];
        for k in 0..self.ai_ref(i).build_list.len() {
            if is_cc(self, &self.ai_ref(i).build_list[k].template) {
                build = self.ai_ref(i).build_list[k].location;
                self.ai(i).build_list[k].initially_built = true;
            }
        }
        let bounds = self
            .terrain
            .as_ref()
            .unwrap()
            .info()
            .maximum_pathfind_extent;
        let (width, height) = (bounds.hi[0] - bounds.lo[0], bounds.hi[1] - bounds.lo[1]);
        let mut grid = 0;
        if start[0] > bounds.lo[0] + width / 3.0 {
            grid += 1;
        }
        if start[0] > bounds.lo[0] + 2.0 * width / 3.0 {
            grid += 1;
        }
        if start[1] > bounds.lo[1] + height / 3.0 {
            grid += 3;
        }
        if start[1] > bounds.lo[1] + 2.0 * height / 3.0 {
            grid += 3;
        }
        use std::f32::consts::PI;
        let mut angle = 0.0;
        if self.skirmish.as_ref().unwrap().rules.rotate_skirmish_bases {
            angle = [
                0.0,
                PI / 4.0,
                PI / 2.0,
                -PI / 4.0,
                0.0,
                3.0 * PI / 4.0,
                -PI / 2.0,
            ]
            .get(grid)
            .copied()
            .unwrap_or(if grid == 7 { -3.0 * PI / 4.0 } else { PI });
        }
        angle += 3.0 * PI / 4.0;
        let (s, c) = (
            rgenerals_compat::numeric::sin(angle),
            rgenerals_compat::numeric::cos(angle),
        );
        let head = self
            .ai_ref(i)
            .build_list
            .first()
            .map(|e| e.template.clone());
        if head.is_some_and(|h| is_cc(self, &h)) {
            for e in &mut self.ai(i).build_list {
                let x = e.location[0] - build[0];
                let y = e.location[1] - build[1];
                e.location[0] = x * c - y * s + start[0];
                e.location[1] = y * c + x * s + start[1];
            }
        }
    }
    /// AIPlayer::computeCenterAndRadiusOfBase.
    pub(super) fn ai_compute_base_center(&mut self, i: usize) {
        let entries: Vec<([f32; 3], usize)> = self
            .ai_ref(i)
            .build_list
            .iter()
            .filter_map(|e| Some((e.location, self.template_index(&e.template)?)))
            .collect();
        let mut center = [0.0f32; 2];
        for (p, _) in &entries {
            center[0] += p[0];
            center[1] += p[1];
        }
        if !entries.is_empty() {
            center[0] /= entries.len() as f32;
            center[1] /= entries.len() as f32;
        }
        let mut max = 0.0f32;
        for &(p, t) in &entries {
            let r = self.bounding_circle_radius(t).unwrap_or(0.0) * 0.4;
            let dx = (p[0] - center[0]).abs() + r;
            let dy = (p[1] - center[1]).abs() + r;
            max = max.max(dx * dx + dy * dy);
        }
        let ai = self.ai(i);
        ai.base_center = center;
        ai.base_radius = max.sqrt();
    }
    /// AIPlayer::buildStructureNow: a finished building, without a builder.
    fn ai_build_structure_now(&mut self, i: usize, k: usize) -> Result<(), String> {
        let player = self.ai(i).player;
        let e = self.ai(i).build_list[k].clone();
        let at = [
            e.location[0],
            e.location[1],
            self.ground(e.location[0], e.location[1]),
        ];
        let id = self.place_at(player, &(e.template.clone(), e.angle), at)?;
        // The build list's object name, initial health and unsellable flag.
        if !e.name.is_empty() {
            self.cache_object_name(id, &e.name);
        }
        if e.health != 100 {
            self.set_initial_health(id, e.health)?;
        }
        if e.unsellable {
            let index = self.index(id).unwrap();
            self.objects[index]
                .as_mut()
                .unwrap()
                .script_status
                .unsellable = true;
        }
        let tick = self.tick;
        let entry = &mut self.ai(i).build_list[k];
        entry.object = Some(id);
        entry.timestamp = tick + 1;
        self.ai_check_supply_center(i, k, id);
        Ok(())
    }
    /// AIPlayer::checkForSupplyCenter.
    fn ai_check_supply_center(&mut self, i: usize, k: usize, id: u32) {
        let center = self
            .hub
            .borrow()
            .docks
            .get(&id)
            .is_some_and(|d| d.spec.kind == crate::supply::DockKind::Center);
        if center {
            let gatherers = self.ai(i).gatherers;
            self.ai(i).build_list[k].gatherers = Some(gatherers + 1);
            self.ai(i).build_list[k].current_gatherers = -1;
        }
    }
    /// Player::onStructureConstructionComplete: notifyOfObjectCreationOrDestruction,
    /// then AIPlayer::onStructureProduced.
    pub(super) fn ai_structure_produced(&mut self, id: u32) {
        self.object_count_changed = self.tick;
        let Some(player) = self.object(id).map(|o| o.actor.player) else {
            return;
        };
        let Some(i) = self.ai_index(player) else {
            return;
        };
        self.ai(i).build_delay = 0;
        self.ai(i).team_delay = 0;
        // AI got rebuilt: the hole's entry takes the finished structure.
        let hole = self
            .objects()
            .find(|o| o.hole.as_ref().is_some_and(|h| h.reconstructing == id))
            .map(|o| o.actor.id);
        if let Some(k) = self
            .ai(i)
            .build_list
            .iter()
            .position(|e| e.object == Some(id) || (hole.is_some() && e.object == hole))
        {
            self.ai(i).build_list[k].object = Some(id);
            self.ai(i).build_list[k].under_construction = false;
            self.ai_check_supply_center(i, k, id);
        }
    }
    /// Player::setCanBuildBase / setCanBuildUnits.
    pub(super) fn set_can_build(&mut self, player: u32, base: Option<bool>, units: Option<bool>) {
        let flags = self.build_disabled.entry(player).or_default();
        if let Some(b) = base {
            flags[0] = !b;
        }
        if let Some(u) = units {
            flags[1] = !u;
        }
    }
    /// Player::getCanBuildBase (`structure`) / getCanBuildUnits.
    pub(super) fn can_build_kind(&self, player: u32, structure: bool) -> bool {
        self.build_disabled
            .get(&player)
            .is_none_or(|f| !f[usize::from(!structure)])
    }
    /// Player::allowedToBuild: a script may turn off structures or units.
    pub(super) fn allowed_to_build(&self, player: u32, template: usize) -> bool {
        self.can_build_kind(player, self.templates[template].is_kind_of("STRUCTURE"))
    }
    /// Player::update in player order, after the pathfind queue:
    /// AISkirmishPlayer::update (base building, ready/build queues, team
    /// production), then the player's teams' generic scripts.
    pub(super) fn update_players(&mut self) {
        let Some(players) = self
            .players
            .as_ref()
            .map(|r| r.players.iter().map(|p| p.id).collect::<Vec<_>>())
        else {
            return;
        };
        for player in players {
            if let Some(i) = self.ai_index(player) {
                self.ai_do_base_building(i);
                self.ai_update_economy(i);
                self.ai_do_upgrades_and_skills(player);
                self.ai_update_repair(i);
            }
            self.update_generic_team_scripts(player);
            self.update_academy(player);
        }
    }
    /// AISkirmishPlayer::doBaseBuilding (AIPlayer's lacks the three second cap).
    fn ai_do_base_building(&mut self, i: usize) {
        if !self.can_build_kind(self.ai_ref(i).player, true) {
            return;
        }
        let ai = self.ai(i);
        if !ai.ready {
            ai.structure_timer -= 1;
            if ai.structure_timer <= 0 {
                ai.ready = true;
                ai.build_delay = 0;
            }
            if !ai.mission && ai.structure_timer > 3 * LOGICFRAMES_PER_SECOND {
                ai.structure_timer = 3 * LOGICFRAMES_PER_SECOND;
            }
        }
        ai.build_delay -= 1;
        if ai.build_delay < 1 {
            if ai.ready && ai.mission {
                self.ai_mission_process_base_building(i);
            } else if ai.ready {
                self.ai_process_base_building(i);
            }
            let ai = self.ai(i);
            if ai.build_delay < 1 {
                ai.build_delay = 2 * LOGICFRAMES_PER_SECOND;
            }
        }
    }
    fn site_under_construction(&self, id: u32) -> bool {
        self.construction
            .as_ref()
            .and_then(|c| c.report.sites.get(&id))
            .is_some_and(|s| s.under_construction)
    }
    pub(super) fn power_sufficient(&self, player: u32) -> bool {
        self.construction
            .as_ref()
            .and_then(|c| c.report.players.get(&player))
            .is_none_or(|p| p.sufficient())
    }
    pub(super) fn money(&self, player: u32) -> u32 {
        self.construction
            .as_ref()
            .and_then(|c| c.report.players.get(&player))
            .map_or(0, |p| p.money)
    }
    /// AISkirmishPlayer::processBaseBuilding (USE_DOZER).
    fn ai_process_base_building(&mut self, i: usize) {
        let player = self.ai(i).player;
        let mut plan: Option<(usize, usize)> = None;
        let mut is_priority = false;
        let mut power_plan: Option<(usize, usize)> = None;
        let under_powered = !self.power_sufficient(player);
        let mut power_under_construction = false;
        let rebuild_delay = self.skirmish.as_ref().unwrap().rules.rebuild_delay_seconds;
        for k in 0..self.ai(i).build_list.len() {
            let e = self.ai(i).build_list[k].clone();
            if e.template.is_empty() {
                continue;
            }
            let Some(t) = self.template_index(&e.template) else {
                continue;
            };
            let built = e.object.filter(|&id| self.object(id).is_some());
            if let Some(id) = e.object {
                match self.object(id).map(|o| o.actor.player) {
                    None => {
                        let tick = self.tick;
                        let entry = &mut self.ai(i).build_list[k];
                        entry.object = None;
                        entry.timestamp = tick + 1;
                        // Scan for a GLA hole rebuilding it.
                        if let Some(hole) = self.hole_of_spawner(id) {
                            self.ai(i).build_list[k].object = Some(hole);
                        }
                    }
                    Some(owner) if owner == player => {
                        if self.site_under_construction(id) {
                            let kind = &self.templates[self.object(id).unwrap().template];
                            if kind.is_kind_of("FS_POWER") && !kind.is_kind_of("CASH_GENERATOR") {
                                power_under_construction = true;
                            }
                            let builder =
                                self.construction.as_ref().unwrap().report.sites[&id].builder;
                            let dozer = self
                                .object(builder)
                                .filter(|d| d.actor.player == player)
                                .map(|d| d.actor.id);
                            match dozer {
                                Some(d) => self.resume_construction(d, id, CommandSource::Ai),
                                None => {
                                    self.ai_queue_dozer(i);
                                    let at = self.object(id).unwrap().position;
                                    let Some(d) = self.ai_find_dozer(i, at) else {
                                        continue;
                                    };
                                    self.resume_construction(d, id, CommandSource::Ai);
                                }
                            }
                        }
                    }
                    Some(_) => {
                        let tick = self.tick;
                        let entry = &mut self.ai(i).build_list[k];
                        entry.object = None;
                        entry.timestamp = tick + 1;
                    }
                }
            }
            let e = self.ai(i).build_list[k].clone();
            if e.object.is_none() && e.timestamp > 0 {
                if e.timestamp + (rebuild_delay * LOGICFRAMES_PER_SECOND) as u32 > self.tick {
                    continue;
                }
                self.ai(i).build_list[k].timestamp = 0;
            }
            if built.is_some() {
                continue;
            }
            if !self.ai_location_safe(player, e.location, t) {
                continue;
            }
            if e.priority && !is_priority {
                plan = Some((k, t));
                is_priority = true;
            }
            let kind = &self.templates[t];
            if kind.is_kind_of("FS_POWER")
                && power_plan.is_none()
                && !kind.is_kind_of("CASH_GENERATOR")
                && (under_powered || e.automatic)
            {
                power_plan = Some((k, t));
            }
            if !e.automatic {
                continue;
            }
            let Some(dozer) = self.ai_find_dozer(i, e.location) else {
                if under_powered {
                    self.ai_queue_dozer(i);
                }
                continue;
            };
            // canMakeUnit is asked about the current plan, not this entry (source).
            if !plan.is_some_and(|(_, p)| self.ai_can_make(dozer, p)) {
                continue;
            }
            if e.buildable() && plan.is_none() {
                plan = Some((k, t));
            }
        }
        if let Some((pk, pt)) = power_plan
            && plan.is_none_or(|(_, t)| self.templates[t].name != self.templates[pt].name)
            && !power_under_construction
        {
            plan = Some((pk, pt));
        }
        let Some((k, t)) = plan else {
            return;
        };
        if let Some(site) = self.ai_build_with_dozer(i, k, t) {
            self.ai_structure_started(i, k, site);
        }
    }
    /// processBaseBuilding after a dozer took a build: the entry spends a rebuild and
    /// the structure timer restarts, shortened when poor or wealthy.
    fn ai_structure_started(&mut self, i: usize, k: usize, site: u32) {
        let player = self.ai_ref(i).player;
        let money = self.money(player) as i32;
        let rules = self.skirmish.as_ref().unwrap().rules.clone();
        let tick = self.tick;
        let ai = self.ai(i);
        let entry = &mut ai.build_list[k];
        entry.object = Some(site);
        if entry.rebuilds > 0 && entry.rebuilds != UNLIMITED_REBUILDS {
            entry.rebuilds -= 1;
        }
        ai.ready = false;
        ai.structure_timer = (rules.structure_seconds * LOGICFRAMES_PER_SECOND as f32) as i32;
        if money < rules.resources_poor {
            ai.structure_timer = (ai.structure_timer as f32 / rules.structures_poor_mod) as i32;
        } else if money > rules.resources_wealthy {
            ai.structure_timer = (ai.structure_timer as f32 / rules.structures_wealthy_mod) as i32;
        }
        ai.frame_last_building_built = tick;
    }
    /// AIPlayer::processBaseBuilding (USE_DOZER): the first buildable missing entry
    /// in list order goes to a dozer, one per pass, without the skirmish AI's
    /// location safety, automatic, priority, power or canMakeUnit checks. A
    /// structure whose builder died gets the nearest free dozer.
    fn ai_mission_process_base_building(&mut self, i: usize) {
        let player = self.ai_ref(i).player;
        let rebuild_delay = self.skirmish.as_ref().unwrap().rules.rebuild_delay_seconds;
        for k in 0..self.ai_ref(i).build_list.len() {
            let e = self.ai_ref(i).build_list[k].clone();
            if e.template.is_empty() {
                continue;
            }
            let Some(t) = self.template_index(&e.template) else {
                continue;
            };
            if let Some(id) = e.object {
                match self.object(id).map(|o| o.actor.player) {
                    None => {
                        let tick = self.tick;
                        let entry = &mut self.ai(i).build_list[k];
                        entry.object = None;
                        entry.timestamp = tick + 1;
                        if let Some(hole) = self.hole_of_spawner(id) {
                            self.ai(i).build_list[k].object = Some(hole);
                        }
                    }
                    Some(owner) if owner == player => {
                        if self.site_under_construction(id) {
                            let builder =
                                self.construction.as_ref().unwrap().report.sites[&id].builder;
                            let dozer = match self.object(builder) {
                                Some(d) => d.actor.id,
                                None => {
                                    let at = self.object(id).unwrap().position;
                                    let Some(d) = self.ai_find_dozer(i, at) else {
                                        continue;
                                    };
                                    d
                                }
                            };
                            self.resume_construction(dozer, id, CommandSource::Ai);
                        }
                    }
                    Some(_) => {
                        let tick = self.tick;
                        let entry = &mut self.ai(i).build_list[k];
                        entry.object = None;
                        entry.timestamp = tick + 1;
                    }
                }
            }
            let e = self.ai_ref(i).build_list[k].clone();
            if e.object.is_none() && e.timestamp > 0 {
                if e.timestamp + (rebuild_delay * LOGICFRAMES_PER_SECOND) as u32 > self.tick {
                    continue;
                }
                self.ai(i).build_list[k].timestamp = 0;
            }
            if !e.buildable() || e.object.is_some_and(|id| self.object(id).is_some()) {
                continue;
            }
            if let Some(site) = self.ai_build_with_dozer(i, k, t) {
                self.ai_structure_started(i, k, site);
                return;
            }
        }
    }
    /// BuildAssistant::canMakeUnit for a dozer: count limit, command set,
    /// prerequisites and money.
    fn ai_can_make(&self, dozer: u32, template: usize) -> bool {
        let Some(c) = &self.construction else {
            return false;
        };
        let Some(o) = self.object(dozer) else {
            return false;
        };
        let spec = &c.specs[template];
        let name = &self.templates[template].name;
        if spec.maximum > 0
            && self
                .objects()
                .filter(|x| x.actor.player == o.actor.player && x.template == template)
                .count()
                >= spec.maximum as usize
        {
            return false;
        }
        c.specs[o.template].allowed.iter().any(|n| n == name)
            && self.can_build_status(o.actor.player, template)
            && self.prerequisites_met(o.actor.player, template)
            && spec.cost.max(0) as u32 <= self.money(o.actor.player)
    }
    /// AIPlayer::findDozer: the closest idle dozer, else a busy one not building
    /// (GameLogic's object list, newest first: the newest such).
    fn ai_find_dozer(&mut self, i: usize, at: [f32; 3]) -> Option<u32> {
        let player = self.ai(i).player;
        let repair_dozer = self.ai_ref(i).repair.dozer;
        let tasks = &self.construction.as_ref()?.report.tasks;
        let mut dozer: Option<u32> = None;
        let mut need = true;
        let mut closest: Option<(u32, f32)> = None;
        for o in self.objects.iter().rev().flatten() {
            if o.actor.player != player
                || !self.templates[o.template].is_kind_of("DOZER")
                || o.ai.is_none()
                || o.dozer_idle_since.is_none()
            {
                continue;
            }
            let task = tasks
                .get(&o.actor.id)
                .filter(|t| t.stage != Stage::Idle || t.target != 0);
            // If it is gathering supplies, don't steal it.
            let ai = o.ai.as_ref().unwrap();
            if task.is_none()
                && ai
                    .truck()
                    .is_some_and(|t| ai.ferrying_supplies() || t.force_wanting)
            {
                continue;
            }
            // Don't steal the repair dozer.
            if repair_dozer == Some(o.actor.id) {
                continue;
            }
            need = false;
            // isTaskPending(DOZER_TASK_BUILD), worked on or waiting behind a repair.
            if self.build_task_pending(o.actor.id) {
                continue;
            }
            if task.is_none() {
                dozer = Some(o.actor.id);
            }
            if dozer.is_none() {
                dozer = Some(o.actor.id);
            }
            if task.is_none() {
                let dx = at[0] - o.position[0];
                let dy = at[1] - o.position[1];
                let d = dx * dx + dy * dy;
                if closest.is_none_or(|(_, c)| d < c) {
                    closest = Some((o.actor.id, d));
                }
            }
        }
        if need {
            self.ai_queue_dozer(i);
        }
        closest.map(|c| c.0).or(dozer)
    }
    pub(super) fn faction_structure(&self, o: &Object) -> bool {
        self.templates[o.template]
            .kind_of
            .iter()
            .any(|k| k.starts_with("FS_"))
    }
    /// AIPlayer::isLocationSafe: no living, visible, significant enemy (other than
    /// harvesters and dozers) within SupplyCenterSafeRadius plus the template's bounding circle.
    fn ai_location_safe(&self, player: u32, at: [f32; 3], template: usize) -> bool {
        let radius = self
            .skirmish
            .as_ref()
            .unwrap()
            .rules
            .supply_center_safe_radius
            + self.bounding_circle_radius(template).unwrap_or(0.0);
        !self.objects().any(|o| {
            let t = &self.templates[o.template];
            if self.player_object_relationship(player, o) != crate::players::Relationship::Enemies
                || Self::effectively_dead(o)
                || t.is_kind_of("HARVESTER")
                || t.is_kind_of("DOZER")
            {
                return false;
            }
            // PartitionFilterRejectByObjectStatus: STEALTHED unless DETECTED or
            // DISGUISED (a parked Spy Drone does not stop the AI building).
            if o.stealthed && self.tick >= o.detected_until && o.disguised.is_none() {
                return false;
            }
            // PartitionFilterInsignificantBuildings(true, false).
            if t.is_kind_of("STRUCTURE")
                && !self.faction_structure(o)
                && o.contain
                    .as_ref()
                    .is_some_and(|c| c.points.is_empty() || c.riders.is_empty())
            {
                return false;
            }
            let r = self.bounding_circle_radius(o.template).unwrap_or(0.0);
            let dx = o.position[0] - at[0];
            let dy = o.position[1] - at[1];
            (dx * dx + dy * dy).sqrt() - r <= radius
        })
    }
    /// Player::isSupplySourceSafe -> AIPlayer::isSupplySourceSafe: true without an
    /// AI or a supply center holding `minimum`, else whether the center is safe.
    pub(in crate::objects) fn ai_supply_source_safe(&mut self, player: u32, minimum: i32) -> bool {
        let Some(i) = self.ai_index(player) else {
            return true;
        };
        let Some(warehouse) = self.ai_find_supply_center(i, minimum) else {
            return true;
        };
        let o = self.object(warehouse).unwrap();
        self.ai_location_safe(player, o.position, o.template)
    }
    /// isLocationLegalToBuild(NO_ENEMY_OBJECT_OVERLAP).
    fn ai_enemy_overlap(&self, player: u32, template: usize, p: [f32; 3], angle: f32) -> bool {
        let spec = &self.construction.as_ref().unwrap().specs[template];
        self.objects().any(|o| {
            self.player_object_relationship(player, o) == crate::players::Relationship::Enemies
                && !Self::effectively_dead(o)
                && self.build_collision(p, spec.geometry, spec.height, angle, o)
        })
    }
    /// buildStructureWithDozer's placement search around `p`: a skirmish AI's rings
    /// grow by four cells out to 120, testing every other cell along each edge
    /// (its isSkirmishAI steps); a mission AI's grow by two out to ten, every cell.
    fn ai_spiral(
        &self,
        mission: bool,
        player: u32,
        builder: Option<u32>,
        template: usize,
        p: [f32; 3],
        angle: f32,
    ) -> Option<[f32; 3]> {
        let legal = |x: f32, y: f32| {
            let q = [x, y, p[2]];
            self.legal_build(player, builder, template, q, angle)
                .is_ok()
                .then_some(q)
        };
        let step = if mission { 0.0 } else { PATHFIND_CELL_SIZE };
        let limit = if mission { 10.0 } else { 120.0 } * PATHFIND_CELL_SIZE;
        let mut ring = 0.0;
        while ring < limit {
            ring += 2.0 * step;
            let offset = ring / 2.0;
            let y = p[1] - offset;
            let mut x = p[0] - offset;
            while x <= p[0] + offset {
                x += step;
                if let Some(q) = legal(x, y).or_else(|| legal(x, y + ring)) {
                    return Some(q);
                }
                x += PATHFIND_CELL_SIZE;
            }
            let x = p[0] - offset;
            let mut y = p[1] - offset;
            while y <= p[1] + offset {
                y += step;
                if let Some(q) = legal(x, y).or_else(|| legal(x + ring, y)) {
                    return Some(q);
                }
                y += PATHFIND_CELL_SIZE;
            }
            ring += 2.0 * PATHFIND_CELL_SIZE;
        }
        None
    }
    /// AIPlayer::buildStructureWithDozer.
    fn ai_build_with_dozer(&mut self, i: usize, k: usize, template: usize) -> Option<u32> {
        let player = self.ai(i).player;
        let e = self.ai(i).build_list[k].clone();
        let dozer = self.ai_find_dozer(i, e.location)?;
        let cost = self.construction.as_ref().unwrap().specs[template].cost;
        if (self.money(player) as i64) < cost as i64 {
            return None;
        }
        let mut pos = e.location;
        pos[2] += self.ground(pos[0], pos[1]);
        let angle = e.angle;
        if self.ai_enemy_overlap(player, template, pos, angle) {
            return None;
        }
        if self
            .legal_build(player, Some(dozer), template, pos, angle)
            .is_err()
        {
            let mission = self.ai_ref(i).mission;
            match self.ai_spiral(mission, player, Some(dozer), template, pos, angle) {
                Some(q) => pos = q,
                None if self.ai_enemy_overlap(player, template, pos, angle) => return None,
                None => {}
            }
        }
        // clientSafeQuickDoesPathExist fails: "Dozer unable to reach building.
        // Teleporting." The dozer is set down on the build spot.
        let unreachable = self.index(dozer).and_then(|d| {
            let mover = self.mover(d)?;
            let from = self.objects[d].as_ref()?.position;
            let finder = self.pathfinder.as_ref()?;
            Some(!finder.quick_does_path_exist(mover.surfaces, from, pos))
        });
        if unreachable == Some(true) {
            let _ = self.set_position(dozer, pos);
        }
        let site = self.construct(dozer, &self.templates[template].name.clone(), pos, angle)?;
        let tick = self.tick;
        let entry = &mut self.ai(i).build_list[k];
        entry.object = Some(site);
        entry.timestamp = tick + 1;
        entry.under_construction = true;
        Some(site)
    }
    /// Player::buildSpecificBuilding -> AISkirmishPlayer::buildSpecificAIBuilding: the
    /// first unbuilt, unqueued build-list entry of the template becomes a priority build.
    /// AIPlayer's only reports that the solo AI does not support it.
    pub(super) fn ai_build_specific(&mut self, player: u32, name: &str) {
        let Some(i) = self.ai_index(player).filter(|&i| !self.ai_ref(i).mission) else {
            return;
        };
        for k in 0..self.ai_ref(i).build_list.len() {
            let e = &self.ai_ref(i).build_list[k];
            if e.template != name || self.template_index(name).is_none() {
                continue;
            }
            if e.object.is_some_and(|id| self.object(id).is_some()) || e.priority {
                continue;
            }
            let ai = self.ai(i);
            ai.build_list[k].priority = true;
            ai.build_delay = 0;
            return;
        }
    }
    /// AIPlayer::isSupplySourceAttacked, checked at most every ten frames: the first
    /// cash generator, dozer or harvester of the player's teams damaged within the
    /// last ten frames, while the player was attacked within them.
    pub(in crate::objects) fn ai_supply_source_attacked(&mut self, i: usize) -> Option<u32> {
        const SCAN_RATE: u32 = 10;
        let now = self.tick;
        if now == 0 {
            self.ai(i).supply_attack_check = SCAN_RATE;
            return None;
        }
        let player = self.ai(i).player;
        let attacked = self.attacked_frames.get(&player).copied();
        if now < self.ai(i).supply_attack_check || attacked.is_none_or(|f| f + SCAN_RATE < now) {
            return None;
        }
        self.ai(i).supply_attack_check = now + SCAN_RATE;
        self.objects()
            .find(|o| {
                let t = &self.templates[o.template];
                o.actor.player == player
                    && o.team_instance.is_some()
                    && (t.is_kind_of("CASH_GENERATOR")
                        || t.is_kind_of("DOZER")
                        || t.is_kind_of("HARVESTER"))
                    && o.has_body
                    && o.last_damage_frame != u32::MAX
                    && o.last_damage_frame + SCAN_RATE > now
            })
            .map(|o| o.actor.id)
    }
    /// AIPlayer::guardSupplyCenter: the team guards the attacked supply gatherer, else
    /// the supply center holding at least `supplies`, from the side facing the
    /// script player's skirmish enemy (0.8 of its bounding circle out).
    pub(in crate::objects) fn ai_guard_supply_center(
        &mut self,
        player: u32,
        enemy: Option<u32>,
        supplies: i32,
    ) -> Option<[f32; 3]> {
        let i = self.ai_index(player)?;
        self.ai(i).supply_attack_check = 0;
        let warehouse = match self.ai_supply_source_attacked(i) {
            Some(w) => w,
            None => self.ai_find_supply_center(i, supplies)?,
        };
        let o = self.object(warehouse)?;
        let (mut location, template) = (o.position, o.template);
        let bounds = enemy.map_or([0.0; 4], |e| self.structure_bounds(e));
        let mut offset = [
            location[0] - (bounds[0] + bounds[2]) * 0.5,
            location[1] - (bounds[1] + bounds[3]) * 0.5,
        ];
        let length = (offset[0] * offset[0] + offset[1] * offset[1]).sqrt();
        if length > 0.0 {
            offset = [offset[0] / length, offset[1] / length];
        }
        let radius = self.bounding_circle_radius(template).unwrap_or(0.0) * 0.8;
        location[0] -= offset[0] * radius;
        location[1] -= offset[1] * radius;
        Some(location)
    }
    /// AIPlayer::getPlayerStructureBounds (not conservative): the player's structure
    /// positions (its "unit bounds" fallback also only grows over structures).
    pub(in crate::objects) fn structure_bounds(&self, player: u32) -> [f32; 4] {
        let mut bounds: Option<[f32; 4]> = None;
        for o in self.objects().filter(|o| {
            o.actor.player == player && self.templates[o.template].is_kind_of("STRUCTURE")
        }) {
            let p = o.position;
            bounds = Some(match bounds {
                None => [p[0], p[1], p[0], p[1]],
                Some(b) => [
                    b[0].min(p[0]),
                    b[1].min(p[1]),
                    b[2].max(p[0]),
                    b[3].max(p[1]),
                ],
            });
        }
        bounds.unwrap_or([0.0; 4])
    }
    /// Whether `template` keeps its owner able to build (Player::hasAnyBuildFacility):
    /// a command center or any structure's prerequisite.
    pub fn is_build_facility(&self, template: usize) -> bool {
        let name = &self.templates[template].name;
        self.templates[template].is_kind_of("COMMANDCENTER")
            || self.construction.as_ref().is_some_and(|c| {
                c.specs
                    .iter()
                    .any(|s| s.prerequisites.iter().flatten().any(|n| n == name))
            })
    }
    /// AISkirmishPlayer::acquireEnemy: the closest enemy base, crippled enemies and
    /// those other AIs already target ranked lower.
    fn ai_acquire_enemy(&mut self, i: usize) {
        let me = self.ai(i).player;
        let center = self.ai(i).base_center;
        let shape = |w: &World, p: u32| {
            let mine = || w.objects().filter(move |o| o.actor.player == p);
            let alive = |o: &&Object| !Self::effectively_dead(o);
            let kind = |o: &Object, k: &str| w.templates[o.template].is_kind_of(k);
            let units = mine()
                .filter(alive)
                .any(|o| !kind(o, "STRUCTURE") && !kind(o, "PROJECTILE") && !kind(o, "MINE"));
            let any = mine()
                .filter(alive)
                .any(|o| !kind(o, "PROJECTILE") && !kind(o, "INERT") && !kind(o, "MINE"));
            let facility = mine().any(|o| w.is_build_facility(o.template));
            (any, !units || !facility)
        };
        if let Some(e) = self.ai(i).enemy
            && !shape(self, e).1
        {
            return;
        }
        let registry = self.players.clone().unwrap();
        let mut best: Option<u32> = None;
        let mut best_distance = HUGE_DIST * HUGE_DIST;
        for cur in &registry.players {
            if self.player_team_relationship(me, cur.id) != crate::players::Relationship::Enemies {
                continue;
            }
            let (any, bad) = shape(self, cur.id);
            if !any {
                continue;
            }
            let b = self.structure_bounds(cur.id);
            let x = b[0] + (b[2] - b[0]) / 2.0;
            let y = b[1] + (b[3] - b[1]) / 2.0;
            let mut d = (x - center[0]).powi(2) + (y - center[1]).powi(2);
            if bad {
                d = HUGE_DIST * HUGE_DIST * 0.5;
            }
            for other in &self.skirmish.as_ref().unwrap().players {
                if other.player == cur.id {
                    continue;
                }
                if other.enemy == Some(cur.id) {
                    d += 500.0 * 500.0;
                }
                if other.enemy == Some(me) {
                    d -= 25.0 * 25.0;
                    if d < 0.0 {
                        d = 0.0;
                    }
                }
            }
            if d < best_distance {
                best = Some(cur.id);
                best_distance = d;
            }
        }
        if best.is_some() && best != self.ai(i).enemy {
            self.ai(i).enemy = best;
        }
    }
    /// AISkirmishPlayer::getAiEnemy: reconsidered every five seconds (AIPlayer has none).
    fn ai_get_enemy(&mut self, i: usize) -> Option<u32> {
        if self.ai_ref(i).mission {
            return None;
        }
        if self.tick >= self.ai(i).frame_to_check_enemy {
            self.ai(i).frame_to_check_enemy = self.tick + 5 * LOGICFRAMES_PER_SECOND as u32;
            self.ai_acquire_enemy(i);
        }
        self.ai(i).enemy
    }
    /// AIPlayer::findSupplyCenter: the warehouse nearest the base holding at least
    /// `cash`, without an own supply center, not on the enemy's side; the threshold
    /// halves until one is found.
    fn ai_find_supply_center(&mut self, i: usize, mut cash: i32) -> Option<u32> {
        let player = self.ai(i).player;
        let base = self.ai(i).base_center;
        let enemy = self.ai_get_enemy(i);
        let enemy_center = enemy.map(|e| {
            let b = self.structure_bounds(e);
            [(b[0] + b[2]) * 0.5, (b[1] + b[3]) * 0.5]
        });
        let hub = self.hub.borrow();
        loop {
            let mut best: Option<(u32, f32)> = None;
            // GameLogic's object list, newest first: the newest of equals.
            for o in self.objects.iter().rev().flatten() {
                let t = &self.templates[o.template];
                if !t.is_kind_of("STRUCTURE") || !t.is_kind_of("SUPPLY_SOURCE") {
                    continue;
                }
                let Some(dock) = hub
                    .docks
                    .get(&o.actor.id)
                    .filter(|d| d.spec.kind == crate::supply::DockKind::Warehouse)
                else {
                    continue;
                };
                if dock.boxes * (hub.box_value as i32) < cash
                    || self.player_object_relationship(player, o)
                        == crate::players::Relationship::Enemies
                {
                    continue;
                }
                let radius = SUPPLY_CENTER_CLOSE_DIST
                    + self.bounding_circle_radius(o.template).unwrap_or(0.0);
                let near = self.objects().any(|c| {
                    c.actor.player == player
                        && self.templates[c.template].is_kind_of("CASH_GENERATOR")
                        && {
                            let r = self.bounding_circle_radius(c.template).unwrap_or(0.0);
                            let dx = c.position[0] - o.position[0];
                            let dy = c.position[1] - o.position[1];
                            (dx * dx + dy * dy).sqrt() - r <= radius
                        }
                });
                if near {
                    continue;
                }
                let dx = o.position[0] - base[0];
                let dy = o.position[1] - base[1];
                let d = dx * dx + dy * dy;
                if let Some(e) = enemy_center {
                    let ex = o.position[0] - e[0];
                    let ey = o.position[1] - e[1];
                    if (d * 0.4) as f64 > ((ex * ex + ey * ey) * 0.6) as f64 {
                        continue;
                    }
                }
                if best.is_none_or(|(_, b)| b > d) {
                    best = Some((o.actor.id, d));
                }
            }
            if let Some((id, _)) = best {
                return Some(id);
            }
            cash /= 2;
            if cash <= 100 {
                return None;
            }
        }
    }
    /// AIPlayer::buildBySupplies: a priority build-list entry next to the chosen
    /// warehouse, toward the base (a supply center) or the enemy (anything else).
    pub(super) fn ai_build_by_supplies(&mut self, player: u32, cash: i32, name: &str) {
        let Some(i) = self.ai_index(player) else {
            return;
        };
        let mut best = self.ai_find_supply_center(i, cash);
        let Some(template) = self.template_index(name) else {
            self.boundary(0, "skirmish AI: buildBySupplies template not loaded");
            return;
        };
        let cash_generator = self.templates[template].is_kind_of("CASH_GENERATOR");
        if !cash_generator
            && let Some(w) = self.ai(i).warehouse.filter(|&w| self.object(w).is_some())
        {
            best = Some(w);
        }
        let Some(best) = best else {
            return;
        };
        let warehouse = self.object(best).unwrap();
        let mut location = warehouse.position;
        let base = self.ai_ref(i).base_center;
        let mut offset = normalize([location[0] - base[0], location[1] - base[1]]);
        let mut radius = 3.0 * PATHFIND_CELL_SIZE;
        if !cash_generator {
            let enemy = self.skirmish_enemy(player).unwrap_or(0);
            let b = self.structure_bounds(enemy);
            offset = normalize([
                location[0] - (b[0] + b[2]) * 0.5,
                location[1] - (b[1] + b[3]) * 0.5,
            ]);
            radius = self
                .bounding_circle_radius(warehouse.template)
                .unwrap_or(0.0);
        }
        location[0] -= offset[0] * radius;
        location[1] -= offset[1] * radius;
        let angle = self.skirmish.as_ref().unwrap().angles[template];
        // The first, overlap-only test leaves the location as it is on success.
        if self.ai_object_overlap(template, location, angle)
            && let Some(q) = self.ai_wiggle(player, template, location, angle)
        {
            location = q;
        }
        location[2] = 0.0;
        let ai = self.ai(i);
        ai.build_list.insert(
            0,
            Entry {
                template: name.into(),
                location,
                angle,
                rebuilds: 1,
                initially_built: false,
                automatic: false,
                priority: true,
                object: None,
                timestamp: 0,
                under_construction: false,
                gatherers: None,
                current_gatherers: 0,
                name: String::new(),
                health: 100,
                unsellable: false,
            },
        );
        ai.warehouse = Some(best);
    }
    /// isLocationLegalToBuild(NO_OBJECT_OVERLAP) without a builder.
    pub(super) fn ai_object_overlap(&self, template: usize, p: [f32; 3], angle: f32) -> bool {
        let spec = &self.construction.as_ref().unwrap().specs[template];
        self.objects().any(|o| {
            let t = &self.templates[o.template];
            !t.is_kind_of("MINE")
                && !t.is_kind_of("INERT")
                && !Self::effectively_dead(o)
                && self.build_collision(p, spec.geometry, spec.height, angle, o)
        })
    }
    /// buildBySupplies' search: rings growing by two cells, every cell along each edge.
    fn ai_wiggle(&self, player: u32, template: usize, p: [f32; 3], angle: f32) -> Option<[f32; 3]> {
        let legal = |x: f32, y: f32| {
            let q = [x, y, p[2]];
            self.legal_build(player, None, template, q, angle)
                .is_ok()
                .then_some(q)
        };
        let mut ring = 0.0;
        while ring < 2.0 * SUPPLY_CENTER_CLOSE_DIST {
            let offset = ring / 2.0;
            let y = p[1] - offset;
            let mut x = p[0] - offset;
            while x <= p[0] + offset {
                if let Some(q) = legal(x, y).or_else(|| legal(x, y + ring)) {
                    return Some(q);
                }
                x += PATHFIND_CELL_SIZE;
            }
            let x = p[0] - offset;
            let mut y = p[1] - offset;
            while y <= p[1] + offset {
                if let Some(q) = legal(x, y).or_else(|| legal(x + ring, y)) {
                    return Some(q);
                }
                y += PATHFIND_CELL_SIZE;
            }
            ring += 2.0 * PATHFIND_CELL_SIZE;
        }
        None
    }
}
