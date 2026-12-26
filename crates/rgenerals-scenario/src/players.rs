//! Players and teams of a game, in startNewGame's order. A skirmish runs
//! SidesList::prepareForMP_or_Skirmish (keep the civilian side, load
//! SkirmishScripts.scb when no skirmish side has scripts) and adds one side and default
//! team per lobby slot; a game without lobby slots (single player or the shell map)
//! keeps the map's sides, teams and scripts. Then the replay observer,
//! SidesList::validateSides,
//! PlayerList::newGame / Player::initFromDict (a skirmish AI takes its skirmish side's
//! qualified name and teams) and TeamFactory::initFromSides.
use crate::{Seat as Slot, templates::Store};
use rgenerals_assets::map::objects::Dict;
use rgenerals_assets::map::scripts::{self, ScriptList};
use rgenerals_assets::{Error, Result, map, vfs::VirtualFileSystem};
use rgenerals_sim::objects::MAP_PLAYER_BASE;
use rgenerals_sim::players::{Kind, Player, Registry, Relationship, Team};
use serde::Serialize;
use std::collections::BTreeMap;

/// Where a player's script list comes from (not yet qualified or run).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum ScriptSource {
    /// The map's list for this side index.
    Map(usize),
    /// SkirmishScripts.scb's list of this skirmish player name.
    Skirmish(String),
}
#[derive(Debug, Clone, Serialize)]
pub struct Skirmish {
    pub registry: Registry,
    /// Each player's color (`Player::initFromDict`): the side's playerColor, else
    /// its PlayerTemplate's PreferredColor, else the neutral player's white. A lobby
    /// slot's color replaces it.
    pub colors: Vec<(u32, [i32; 3])>,
    /// m_nightColor: playerNightColor, else the color.
    pub night_colors: Vec<(u32, [i32; 3])>,
    /// Per player ID: its script list's source.
    pub scripts: Vec<(u32, ScriptSource)>,
    /// The same lists, qualified for their players, as the sim runs them.
    pub lists: Vec<rgenerals_sim::scripts::List>,
    pub production: Vec<rgenerals_sim::teams::Spec>,
    /// The map's polygon triggers in ThePolygonTriggerListPtr order: the reader
    /// prepends each one it keeps.
    pub triggers: Vec<rgenerals_sim::triggers::TriggerArea>,
    /// The map's waypoints in TerrainLogic's list order.
    pub waypoints: Vec<rgenerals_sim::triggers::Waypoint>,
    /// Without lobby slots, each map player's starting money (Player::initFromDict:
    /// the PlayerTemplate's StartMoney, else DefaultStartingCash, plus the side's
    /// playerStartMoney). A skirmish sets the money from its lobby instead.
    pub money: Vec<(u32, u32)>,
    /// Per map side's player ID: its SidesList build list (PlayerList::newGame's
    /// setBuildList), which a mission computer player's AIPlayer builds from.
    pub build_lists: Vec<(u32, Vec<rgenerals_sim::objects::skirmish_ai::Structure>)>,
}

#[derive(Debug, Clone)]
struct Side {
    id: u32,
    name: String,
    faction: String,
    human: bool,
    skirmish: bool,
    start: Option<u32>,
    list: Option<ScriptSource>,
    allies: String,
    enemies: String,
    start_money: Option<i32>,
    /// The side dict's playerColor and playerNightColor (0xRRGGBB).
    color: Option<i32>,
    night_color: Option<i32>,
}
#[derive(Debug, Clone)]
struct TeamInfo {
    name: String,
    owner: String,
    singleton: bool,
    attitude: i8,
    production: rgenerals_sim::teams::Spec,
    home: String,
}
fn team_info(d: &Dict) -> TeamInfo {
    TeamInfo {
        name: d.ascii("teamName").unwrap_or_default().into(),
        owner: d.ascii("teamOwner").unwrap_or_default().into(),
        singleton: d.boolean("teamIsSingleton").unwrap_or(false),
        attitude: d.int("teamAggressiveness").unwrap_or(0) as i8,
        production: production(d),
        home: d.ascii("teamHome").unwrap_or_default().into(),
    }
}
/// TeamTemplateInfo(Dict*): seven numbered unit slots in source order.
fn production(d: &Dict) -> rgenerals_sim::teams::Spec {
    let text = |key: &str| d.ascii(key).unwrap_or_default().to_string();
    rgenerals_sim::teams::Spec {
        units: (1..=7)
            .filter_map(|i| {
                let name = d.ascii(&format!("teamUnitType{i}"))?;
                let max = d.int(&format!("teamUnitMaxCount{i}")).unwrap_or(0);
                (max > 0).then(|| rgenerals_sim::teams::Unit {
                    name: name.into(),
                    min: d.int(&format!("teamUnitMinCount{i}")).unwrap_or(0),
                    max,
                })
            })
            .collect(),
        priority: d.int("teamProductionPriority").unwrap_or(0),
        priority_success: d.int("teamProductionPrioritySuccessIncrease").unwrap_or(0),
        priority_failure: d.int("teamProductionPriorityFailureDecrease").unwrap_or(0),
        max_instances: d.int("teamMaxInstances").unwrap_or(0),
        idle_frames: d.int("teamInitialIdleFrames").unwrap_or(0),
        condition: text("teamProductionCondition"),
        execute_actions: d.boolean("teamExecutesActionsOnCreate").unwrap_or(false),
        on_create: text("teamOnCreateScript"),
        recruitable: d.boolean("teamIsAIRecruitable").unwrap_or(false),
        reinforce: d.boolean("teamAutoReinforce").unwrap_or(false),
        on_idle: text("teamOnIdleScript"),
        on_destroyed: text("teamOnDestroyedScript"),
        destroyed_threshold: d.real("teamDestroyedThreshold").unwrap_or(0.0),
        on_unit_destroyed: text("teamOnUnitDestroyedScript"),
        on_enemy_sighted: text("teamEnemySightedScript"),
        on_all_clear: text("teamAllClearScript"),
        generic_hooks: (0..16)
            .map(|i| text(&format!("teamGenericScriptHook{i}")))
            .collect(),
        attack_common_target: d.boolean("teamAttackCommonTarget").unwrap_or(false),
        transport: text("teamTransport"),
        starts_full: d.boolean("teamStartsFull").unwrap_or(false),
        reinforcement_origin: text("teamReinforcementOrigin"),
        transports_exit: d.boolean("teamTransportsExit").unwrap_or(false),
        ..Default::default()
    }
}
/// TerrainLogic::addWaypointLink over the map's links: each ID names the last
/// waypoint with it; a bidirectional first waypoint links back unless that link
/// exists.
fn waypoint_links(ids: &[i32], both: &[bool], pairs: &[[i32; 2]]) -> Vec<Vec<usize>> {
    let mut links = vec![vec![]; ids.len()];
    let find = |id: i32| ids.iter().rposition(|&i| i == id);
    for &[a, b] in pairs {
        let (Some(a), Some(b)) = (find(a), find(b)) else {
            continue;
        };
        if a == b || links[a].contains(&b) {
            continue; // already linked
        }
        links[a].push(b);
        if both[a] && !links[b].contains(&a) {
            links[b].push(a);
        }
    }
    links
}
/// TerrainLogic's trigger areas and waypoints (with their links) of a decoded map.
pub fn triggers_and_waypoints(
    map: &map::HeightMap,
) -> (
    Vec<rgenerals_sim::triggers::TriggerArea>,
    Vec<rgenerals_sim::triggers::Waypoint>,
) {
    let triggers = map
        .polygons
        .iter()
        .flat_map(|p| p.triggers.iter().rev())
        .map(|t| rgenerals_sim::triggers::TriggerArea {
            name: t.name.clone(),
            points: t.points.clone(),
        })
        .collect();
    // MapUtil marks objects with an integer waypointID; addWaypoint prepends each.
    let objects: Vec<_> = map
        .world
        .objects
        .iter()
        .rev()
        .filter(|o| o.properties.int("waypointID").is_some())
        .collect();
    let mut waypoints: Vec<rgenerals_sim::triggers::Waypoint> = objects
        .iter()
        .map(|o| rgenerals_sim::triggers::Waypoint {
            position: [o.position[0], o.position[1]],
            name: o
                .properties
                .ascii("waypointName")
                .unwrap_or_default()
                .to_string(),
            labels: [1, 2, 3].map(|i| {
                let key = format!("waypointPathLabel{i}");
                o.properties.ascii(&key).unwrap_or_default().to_string()
            }),
            links: vec![],
        })
        .collect();
    let ids: Vec<i32> = objects
        .iter()
        .filter_map(|o| o.properties.int("waypointID"))
        .collect();
    let both: Vec<bool> = objects
        .iter()
        .map(|o| o.properties.boolean("waypointPathBiDirectional") == Some(true))
        .collect();
    for (w, links) in
        waypoints
            .iter_mut()
            .zip(waypoint_links(&ids, &both, &map.world.waypoint_links))
    {
        w.links = links;
    }
    (triggers, waypoints)
}
fn has_scripts(list: &ScriptList) -> bool {
    !list.scripts.is_empty() || !list.groups.is_empty()
}

pub fn skirmish(
    vfs: &VirtualFileSystem,
    map_path: &str,
    store: &Store,
    slots: &[Slot],
    global: rgenerals_sim::scripts::Difficulty,
) -> Result<Skirmish> {
    game(vfs, map_path, store, slots, global, false)
}
/// A Generals' Challenge game: TheChallengeGameInfo's one human slot joins the map's
/// own sides (no AI slot, so no prepareForMP_or_Skirmish).
pub fn challenge(
    vfs: &VirtualFileSystem,
    map_path: &str,
    store: &Store,
    slots: &[Slot],
    global: rgenerals_sim::scripts::Difficulty,
) -> Result<Skirmish> {
    game(vfs, map_path, store, slots, global, true)
}
fn game(
    vfs: &VirtualFileSystem,
    map_path: &str,
    store: &Store,
    slots: &[Slot],
    global: rgenerals_sim::scripts::Difficulty,
    challenge: bool,
) -> Result<Skirmish> {
    let (map, _) = map::decode(&vfs.read(map_path)?)?;
    let (triggers, map_waypoints) = triggers_and_waypoints(&map);
    let sides_list = map
        .world
        .sides
        .ok_or_else(|| Error("a skirmish map needs a SidesList".into()))?;
    let map_side = |i: usize, d: &Dict| Side {
        id: MAP_PLAYER_BASE + i as u32,
        name: d.ascii("playerName").unwrap_or_default().into(),
        faction: d.ascii("playerFaction").unwrap_or_default().into(),
        human: d.boolean("playerIsHuman").unwrap_or(false),
        skirmish: false,
        start: None,
        list: (i < sides_list.scripts.len()).then_some(ScriptSource::Map(i)),
        allies: d.ascii("playerAllies").unwrap_or_default().into(),
        enemies: d.ascii("playerEnemies").unwrap_or_default().into(),
        start_money: d.int("playerStartMoney"),
        color: d.int("playerColor"),
        night_color: d.int("playerNightColor"),
    };
    let map_list = |s: &Side| match &s.list {
        Some(ScriptSource::Map(i)) => sides_list.scripts.get(*i),
        _ => None,
    };
    let neutral_id = sides_list
        .sides
        .iter()
        .position(|s| {
            s.properties
                .ascii("playerName")
                .unwrap_or_default()
                .is_empty()
        })
        .map(|i| MAP_PLAYER_BASE + i as u32)
        .ok_or_else(|| Error("map SidesList has no neutral side".into()))?;

    // prepareForMP_or_Skirmish: every side is a skirmish side; only civilian sides stay.
    let multiplayer = !slots.is_empty() && !challenge;
    let mut sides: Vec<Side> = sides_list
        .sides
        .iter()
        .enumerate()
        .map(|(i, s)| map_side(i, &s.properties))
        .collect();
    let mut skirmish_sides = sides.clone();
    if !multiplayer {
        skirmish_sides.clear();
    }
    let mut i = 0;
    while multiplayer && i < sides.len() {
        if sides[i].faction == "FactionCivilian" {
            i += 1;
            continue;
        }
        if sides.len() == 1 {
            break;
        }
        sides.remove(i);
    }
    let mut skirmish_teams: Vec<TeamInfo> = sides_list.teams.iter().map(team_info).collect();
    let got_scripts = skirmish_sides
        .iter()
        .filter(|s| s.faction != "FactionCivilian")
        .any(|s| map_list(s).is_some_and(has_scripts));
    let mut skirmish_file = None;
    if multiplayer && !got_scripts {
        let file = scripts::decode(&vfs.read("data/scripts/skirmishscripts.scb")?)?;
        skirmish_teams = file
            .teams
            .iter()
            .map(team_info)
            .filter(|t| skirmish_sides.iter().any(|s| s.name == t.owner))
            .collect();
        for (i, _) in file.lists.iter().enumerate() {
            let Some(name) = file.players.get(i) else {
                continue;
            };
            if let Some(side) = skirmish_sides.iter_mut().find(|s| &s.name == name) {
                side.list = Some(ScriptSource::Skirmish(name.clone()));
            }
        }
        skirmish_file = Some(file);
    }

    // startNewGame: a side and singleton default team per occupied slot, then the
    // replay observer. A skirmish cleared the map's own teams.
    let mut teams: Vec<TeamInfo> = if multiplayer {
        vec![]
    } else {
        sides_list.teams.iter().map(team_info).collect()
    };
    let add_team = |teams: &mut Vec<TeamInfo>, owner: &str| {
        teams.push(TeamInfo {
            name: format!("team{owner}"),
            owner: owner.into(),
            singleton: true,
            attitude: 0,
            production: Default::default(),
            home: String::new(),
        })
    };
    for (i, slot) in slots.iter().enumerate() {
        let name = format!("player{i}");
        sides.push(Side {
            id: slot.player,
            name: name.clone(),
            faction: slot.template.clone(),
            human: !slot.ai,
            skirmish: true,
            start: Some(slot.start - 1),
            list: None,
            allies: String::new(),
            enemies: String::new(),
            start_money: None,
            color: None,
            night_color: None,
        });
        add_team(&mut teams, &name);
    }
    let observer_id = MAP_PLAYER_BASE + sides_list.sides.len() as u32;
    sides.push(Side {
        id: observer_id,
        name: "ReplayObserver".into(),
        faction: "FactionObserver".into(),
        human: true,
        skirmish: false,
        start: Some(0),
        list: None,
        allies: String::new(),
        enemies: String::new(),
        start_money: None,
        color: None,
        night_color: None,
    });
    add_team(&mut teams, "ReplayObserver");

    // validateSides: a neutral side, a default team per side, no team named like a
    // player, and teams of unknown owners reparented to neutral.
    if !sides.iter().any(|s| s.name.is_empty()) {
        sides.push(Side {
            id: neutral_id,
            name: String::new(),
            faction: String::new(),
            human: false,
            skirmish: false,
            start: None,
            list: None,
            allies: String::new(),
            enemies: String::new(),
            start_money: None,
            color: None,
            night_color: None,
        });
        add_team(&mut teams, "");
    }
    for s in &sides {
        let name = format!("team{}", s.name);
        match teams.iter_mut().find(|t| t.name == name) {
            Some(t) => {
                t.owner = s.name.clone();
                t.singleton = true;
            }
            None => add_team(&mut teams, &s.name),
        }
    }
    teams.retain(|t| !sides.iter().any(|s| s.name == t.name));
    for t in &mut teams {
        if !sides.iter().any(|s| s.name == t.owner) || t.owner == t.name {
            t.owner = String::new();
        }
    }

    // PlayerList::newGame: the neutral player, then each named side in order.
    // Player::init(NULL) for a faction without a PlayerTemplate (an obsolete map,
    // only a debug assertion in the original): no side.
    let side_of = |faction: &str| -> Result<String> {
        if faction.is_empty() {
            return Ok(String::new());
        }
        Ok(store.player_side(faction).unwrap_or_default())
    };
    let mut players = vec![Player {
        id: neutral_id,
        name: String::new(),
        key: String::new(),
        display_name: None,
        faction: String::new(),
        side: String::new(),
        base_side: String::new(),
        beacon: None,
        playable: false,
        kind: Kind::Computer,
        skirmish: false,
        difficulty: global,
        start_index: None,
        default_team: 0,
    }];
    let mut sources = vec![];
    if let Some(s) = sides.iter().find(|s| s.name.is_empty())
        && let Some(list) = &s.list
    {
        sources.push((neutral_id, list.clone()));
    }
    for s in sides.iter().filter(|s| !s.name.is_empty()) {
        let side = side_of(&s.faction)?;
        let mut skirmish = false;
        let mut force_human = false;
        if s.skirmish {
            skirmish = skirmish_sides
                .iter()
                .any(|k| side_of(&k.faction).is_ok_and(|k| k == side));
            force_human = !skirmish;
        }
        let mut player = Player {
            id: s.id,
            name: s.name.clone(),
            key: s.name.clone(),
            display_name: slots
                .iter()
                .find(|slot| slot.player == s.id && !slot.ai)
                .and_then(|slot| slot.name.clone()),
            faction: s.faction.clone(),
            side: side.clone(),
            base_side: store.player_base_side(&s.faction),
            beacon: store.player_beacon(&s.faction),
            playable: store.player_playable(&s.faction),
            kind: Kind::Computer,
            skirmish: false,
            difficulty: slots
                .iter()
                .find(|slot| slot.player == s.id && slot.ai)
                .map_or(global, |slot| slot.difficulty.simulation()),
            start_index: s.start,
            default_team: 0,
        };
        let mut list = s.list.clone();
        let matching = |sides: &[Side], wanted: &str| {
            sides
                .iter()
                .position(|k| side_of(&k.faction).is_ok_and(|k| k == wanted))
        };
        if s.human || force_human {
            player.kind = Kind::Human;
            // Player::getPlayerDifficulty without an AI: the global difficulty.
            player.difficulty = global;
            // A human player takes the civilian skirmish side's scripts (the first
            // human only: the skirmish side's list is consumed).
            if multiplayer
                && let Some(k) = matching(&skirmish_sides, "Civilian")
                && let Some(taken) = skirmish_sides[k].list.take()
            {
                list = Some(taken);
            }
            skirmish = false;
        }
        if skirmish && let Some(k) = matching(&skirmish_sides, &side) {
            let k = &skirmish_sides[k];
            let start = s.start.unwrap_or(0);
            player.skirmish = true;
            player.name = format!("{}{start}", k.name);
            list = k.list.clone();
            teams.retain(|t| t.owner != s.name);
            for t in skirmish_teams.iter().filter(|t| t.owner == k.name) {
                let name = format!("{}{start}", t.name);
                if teams.iter().any(|u| u.name == name) {
                    continue;
                }
                teams.push(TeamInfo {
                    name,
                    owner: s.name.clone(),
                    singleton: t.singleton,
                    attitude: t.attitude,
                    home: t.home.clone(),
                    production: {
                        let mut data = t.production.clone();
                        for name in std::iter::once(&mut data.condition)
                            .chain(std::iter::once(&mut data.on_create))
                            .chain(std::iter::once(&mut data.on_idle))
                            .chain(std::iter::once(&mut data.on_destroyed))
                            .chain(std::iter::once(&mut data.on_unit_destroyed))
                            .chain(std::iter::once(&mut data.on_enemy_sighted))
                            .chain(std::iter::once(&mut data.on_all_clear))
                            .chain(data.generic_hooks.iter_mut())
                        {
                            if !name.is_empty() {
                                name.push_str(&start.to_string());
                            }
                        }
                        data
                    },
                });
            }
        }
        if let Some(list) = list {
            sources.push((s.id, list));
        }
        players.push(player);
    }

    // TeamFactory::initFromSides; unknown owners belong to the neutral player.
    let registry_teams: Vec<Team> = teams
        .iter()
        .map(|t| Team {
            name: t.name.clone(),
            owner: players
                .iter()
                .find(|p| p.key == t.owner)
                .map_or(neutral_id, |p| p.id),
            singleton: t.singleton,
            attitude: t.attitude,
        })
        .collect();
    for p in &mut players {
        let name = format!("team{}", p.name);
        p.default_team = registry_teams
            .iter()
            .position(|t| t.name == name)
            .ok_or_else(|| Error(format!("player {} has no default team {name}", p.key)))?;
    }
    // GameLogic::startNewGame's lobby teams and PlayerList::newGame's directed
    // relationships. Map side names use the unqualified playerNameKey.
    let mut relationships: BTreeMap<u32, BTreeMap<u32, Relationship>> = sides
        .iter()
        .map(|side| {
            let mut row = BTreeMap::new();
            if let Some(slot) = slots.iter().find(|slot| slot.player == side.id) {
                for other in slots.iter().filter(|other| other.player != slot.player) {
                    let allied = slot.team.is_some_and(|team| team >= 0) && slot.team == other.team;
                    row.insert(
                        other.player,
                        if allied {
                            Relationship::Allies
                        } else {
                            Relationship::Enemies
                        },
                    );
                }
            } else {
                // Enemies first; an ally entry overrides it, as in PlayerList.
                for (names, relation) in [
                    (&side.enemies, Relationship::Enemies),
                    (&side.allies, Relationship::Allies),
                ] {
                    for name in names.split_whitespace() {
                        if let Some(player) = players.iter().find(|player| player.key == name) {
                            row.insert(player.id, relation);
                        }
                    }
                }
            }
            row.insert(side.id, Relationship::Allies);
            if side.id != neutral_id {
                row.insert(neutral_id, Relationship::Neutral);
            }
            (side.id, row)
        })
        .collect();
    // PlayerList::newGame: the human slot is `multiplayerIsLocal`.
    let local = slots.iter().find(|s| !s.ai).map(|s| s.player);
    if challenge && let Some(local) = local {
        // startNewGame: the local player takes the placeholder "ThePlayer"'s enemies,
        // or without one is the enemy of all but the neutral and PlyrCivilian players.
        let the_player = players.iter().find(|p| p.key == "ThePlayer").map(|p| p.id);
        let set = |rel: &mut BTreeMap<u32, BTreeMap<u32, Relationship>>, a, b, r| {
            rel.entry(a).or_default().insert(b, r);
        };
        match the_player {
            Some(the_player) => {
                let enemies: Vec<u32> = players
                    .iter()
                    .map(|p| p.id)
                    .filter(|&p| {
                        p != the_player
                            && relationships.get(&the_player).and_then(|row| row.get(&p))
                                == Some(&Relationship::Enemies)
                    })
                    .collect();
                for enemy in enemies {
                    set(&mut relationships, enemy, local, Relationship::Enemies);
                    set(&mut relationships, local, enemy, Relationship::Enemies);
                }
            }
            None => {
                for p in &players {
                    let r = if p.id == local {
                        Relationship::Allies
                    } else if p.id != neutral_id && p.key != "PlyrCivilian" {
                        Relationship::Enemies
                    } else {
                        Relationship::Neutral
                    };
                    set(&mut relationships, p.id, local, r);
                    set(&mut relationships, local, p.id, r);
                }
            }
        }
    }
    let registry = Registry {
        players,
        teams: registry_teams,
        relationships,
        local,
        challenge,
        single_player: false,
        max_beacons: store.max_beacons(),
    };
    registry.validate().map_err(Error)?;
    // Player::initFromDict: a skirmish list is copied with duplicateAndQualify.
    let mut lists = vec![];
    for (id, source) in &sources {
        let player = registry.player(*id).unwrap();
        let (name, list) = match source {
            ScriptSource::Map(i) => (
                sides_list.sides[*i]
                    .properties
                    .ascii("playerName")
                    .unwrap_or_default()
                    .to_string(),
                &sides_list.scripts[*i],
            ),
            ScriptSource::Skirmish(name) => {
                let file = skirmish_file.as_ref().unwrap();
                let i = file.players.iter().position(|p| p == name).unwrap();
                (name.clone(), &file.lists[i])
            }
        };
        // Only lobby players copy a skirmish side's list; map sides keep their own.
        let qualify = player.start_index.map(|start| crate::scripts::Qualify {
            qualifier: start.to_string(),
            template: format!("{name}{start}"),
            player: player.key.clone(),
        });
        lists.push(crate::scripts::list(
            *id,
            list,
            qualify.as_ref(),
            player.difficulty,
        ));
    }
    // startNewGame: with two or more lobby teams, MultiplayerScripts.scb's first list
    // goes into side 0's (the neutral side's) list, each script added at the front.
    let (mut count, mut last) = (0, -1);
    for slot in slots {
        let team = slot.team.unwrap_or(-1);
        if team == -1 || team != last {
            count += 1;
            last = team;
        }
    }
    if count > 1 {
        let file = scripts::decode(&vfs.read("data/scripts/multiplayerscripts.scb")?)?;
        if let Some(source) = file.lists.first() {
            let neutral = registry.player(neutral_id).unwrap();
            let added = crate::scripts::list(neutral_id, source, None, neutral.difficulty);
            let at = match lists.iter().position(|l| l.player == neutral_id) {
                Some(at) => at,
                None => {
                    lists.insert(
                        0,
                        rgenerals_sim::scripts::List {
                            player: neutral_id,
                            difficulty: neutral.difficulty,
                            scripts: vec![],
                            groups: vec![],
                        },
                    );
                    0
                }
            };
            for script in added.scripts {
                lists[at].scripts.insert(0, script);
            }
        }
    }
    let waypoints = crate::map_objects::waypoints(vfs, map_path)?;
    let production = teams
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let mut data = t.production.clone();
            data.prototype = i;
            data.home = waypoints.get(&t.home).copied();
            data
        })
        .collect();
    let money = if multiplayer {
        vec![]
    } else {
        sides
            .iter()
            .filter(|s| !s.name.is_empty())
            .map(|s| {
                let template = store.player_template(&s.faction).map_or(0, |(_, _, m)| m);
                let base = if template == 0 {
                    store.default_starting_cash()
                } else {
                    template
                };
                (s.id, base.saturating_add_signed(s.start_money.unwrap_or(0)))
            })
            .collect()
    };
    let build_lists = sides_list
        .sides
        .iter()
        .enumerate()
        .map(|(i, side)| {
            let list = side
                .build_list
                .iter()
                .map(|b| rgenerals_sim::objects::skirmish_ai::Structure {
                    template: b.template_name.clone(),
                    location: [b.location[0], b.location[1]],
                    // -1 is UNLIMITED_REBUILDS.
                    rebuilds: b.num_rebuilds as u32,
                    angle: b.angle,
                    initially_built: b.initially_built,
                    automatic: true,
                    name: b.building_name.clone(),
                    health: b.health,
                    unsellable: b.unsellable,
                })
                .collect();
            (MAP_PLAYER_BASE + i as u32, list)
        })
        .collect();
    let rgb = |c: i32| [(c >> 16) & 0xff, (c >> 8) & 0xff, c & 0xff];
    let colors: Vec<(u32, [i32; 3])> = sides
        .iter()
        .map(|s| {
            let color = match s.color {
                Some(c) => rgb(c),
                None => store.player_color(&s.faction).unwrap_or([255; 3]),
            };
            (s.id, color)
        })
        .collect();
    let night_colors = sides
        .iter()
        .zip(&colors)
        .map(|(s, &(id, color))| (id, s.night_color.map_or(color, rgb)))
        .collect();
    Ok(Skirmish {
        colors,
        night_colors,
        build_lists,
        money,
        registry,
        production,
        scripts: sources,
        lists,
        triggers,
        waypoints: map_waypoints,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn waypoint_links_follow_add_waypoint_link() {
        // Waypoints 7, 8, 9 in list order; 8 is bidirectional.
        let links = super::waypoint_links(
            &[7, 8, 9],
            &[false, true, false],
            &[[7, 8], [8, 9], [8, 9], [9, 9], [9, 4], [9, 8]],
        );
        assert_eq!(links, [vec![1], vec![2], vec![1]]);
    }
}
