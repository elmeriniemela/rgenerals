//! Shared read-only scenario preparation for command-line and graphical hosts.
//! Asset I/O belongs here; the authoritative simulation remains in rgenerals-sim.
pub mod bridge;
mod construction;
mod definitions;
pub mod expect;
pub mod factory;
pub mod lan;
pub mod lobby;
pub mod map_objects;
pub mod network;
pub mod ocl;
pub mod pathfinding;
pub mod players;
mod scripts;
pub mod suite;
pub mod templates;
pub mod terrain;

use rgenerals_assets::{Error, Result, install::Installation, vfs::VirtualFileSystem};
mod world;
use std::sync::Arc;
use std::{collections::BTreeMap, fs, path::Path};
pub use world::{AiView, World};

/// Host-local, read-only mounts, each installation mounted once.
/// Installation files must remain unchanged for the lifetime of the session.
#[derive(Default)]
pub struct Session {
    mounts: BTreeMap<Installation, VirtualFileSystem>,
}
impl Session {
    pub fn mount(&mut self, install: &Installation) -> Result<&VirtualFileSystem> {
        if !self.mounts.contains_key(install) {
            let vfs = VirtualFileSystem::mount(install)?;
            self.mounts.insert(install.clone(), vfs);
        }
        Ok(&self.mounts[install])
    }
    /// `mount` with the player's map directory (`MapCache::getUserMapDir`) added under
    /// `user/maps/` (read on each lookup).
    pub fn mount_with_user_maps(
        &mut self,
        install: &Installation,
        maps: &Path,
    ) -> Result<&VirtualFileSystem> {
        if !self.mounts.contains_key(install) {
            let mut vfs = VirtualFileSystem::mount(install)?;
            vfs.set_user_maps(maps.to_owned());
            self.mounts.insert(install.clone(), vfs);
        }
        Ok(&self.mounts[install])
    }
}

pub struct Prepared {
    pub tick_limit: u32,
    pub initial: World,
    pub templates: Arc<[rgenerals_sim::objects::ThingTemplate]>,
    /// Logical terrain map; scenarios without one are headless-only.
    pub map: Option<String>,
    pub expect: Vec<expect::Expectation>,
    /// Objects spawned from the map's ObjectsList (they take the first object IDs).
    pub map_objects: u32,
    /// startNewGame's trees and fluff settings.
    pub map_props: map_objects::MapProps,
    pub control_bar: templates::ControlBar,
    /// Each skirmish slot's player and PlayerTemplate.
    pub player_templates: Vec<(u32, String)>,
    /// The resolved lobby: each slot's side, start, color and team.
    pub seats: Vec<Seat>,
    /// Each skirmish player's house color (`MultiplayerColor` RGBColor).
    pub colors: Vec<(u32, [i32; 3])>,
    /// Map objects' ambient sound customization by object id (presentation only).
    pub map_ambient: std::collections::BTreeMap<u32, map_objects::MapAmbient>,
}

/// A skirmish lobby (GameInfo): the starting cash and each slot's player, PlayerTemplate
/// and start position. GameLogic::startNewGame places each slot's starting objects.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Skirmish {
    pub money: u32,
    pub players: Vec<Slot>,
    /// GameInfo `m_superweaponRestriction`: one of each superweapon type at a time.
    #[serde(default)]
    pub superweapon_limit: bool,
    /// The player this client controls (`multiplayerIsLocal`) in a network game;
    /// absent is the first human slot.
    #[serde(default)]
    pub local: Option<u32>,
    /// A LAN game (GAME_LAN): the players can place beacons.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub network: bool,
}
/// One occupied lobby slot (GameSlot). An absent template, start or color is the
/// lobby's Random choice, which `lobby::resolve` settles with the scenario seed.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Slot {
    pub player: u32,
    /// The human slot's lobby name (`TextEntryPlayerName`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    /// 1-based: the `Player_N_Start` and `Player_N_Rally` waypoints.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<u32>,
    /// A `MultiplayerColor` index in definition order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<usize>,
    /// A computer (skirmish AI) slot; otherwise human.
    #[serde(default)]
    pub ai: bool,
    /// Lobby label; human players keep the global Normal script difficulty.
    #[serde(default)]
    pub difficulty: SkirmishDifficulty,
    /// Equal nonnegative team numbers ally occupied slots; absent or -1 is solo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<i32>,
}
/// A Generals' Challenge game (TheChallengeGameInfo): the persona's PlayerTemplate
/// in the one human slot, on the map's own sides.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Challenge {
    pub template: String,
    /// A `MultiplayerColor` index; absent is the lobby's random color.
    #[serde(default)]
    pub color: Option<usize>,
}
/// A lobby slot with its random choices settled.
#[derive(Debug, Clone, PartialEq)]
pub struct Seat {
    pub player: u32,
    pub name: Option<String>,
    pub template: String,
    pub start: u32,
    pub color: usize,
    pub ai: bool,
    pub difficulty: SkirmishDifficulty,
    pub team: Option<i32>,
}

/// An AI slot's lobby difficulty: Easy, Medium and Hard Army (`GUI:EasyAI`,
/// `GUI:MediumAI`, `GUI:HardAI`; SLOT_EASY_AI, SLOT_MED_AI, SLOT_BRUTAL_AI).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SkirmishDifficulty {
    Easy,
    #[default]
    Medium,
    Hard,
}
impl SkirmishDifficulty {
    pub fn simulation(self) -> rgenerals_sim::scripts::Difficulty {
        use rgenerals_sim::scripts::Difficulty;
        match self {
            Self::Easy => Difficulty::Easy,
            Self::Medium => Difficulty::Normal,
            Self::Hard => Difficulty::Hard,
        }
    }
}

/// The product template of a recorded MSG_QUEUE_UNIT_CREATE.
fn queued_unit(m: &rgenerals_sim::objects::MessageRecord) -> Option<String> {
    match &m.message {
        rgenerals_sim::objects::Message::QueueUnitCreate { unit, .. } => Some(unit.clone()),
        _ => None,
    }
}

/// Reuse verified immutable content, but construct a fresh world for every request.
pub fn load_with_vfs(vfs: &VirtualFileSystem, scenario: &Path) -> Result<Prepared> {
    load_value(vfs, serde_json::from_slice(&fs::read(scenario)?)?)
}

/// A scenario already parsed as JSON (installed gameplay tests build them inline).
pub fn load_value(vfs: &VirtualFileSystem, mut header: serde_json::Value) -> Result<Prepared> {
    // Host-level expectations; the simulation scenario never sees them.
    let expectations: Vec<expect::Expectation> =
        match header.as_object_mut().and_then(|o| o.remove("expect")) {
            Some(v) => serde_json::from_value(v)?,
            None => vec![],
        };
    let skirmish: Option<Skirmish> = match header.as_object_mut().and_then(|o| o.remove("skirmish"))
    {
        Some(v) => Some(serde_json::from_value(v)?),
        None => None,
    };
    // A game without a lobby (single player or the shell map): the players, teams and
    // scripts of the map's SidesList.
    let map_sides = header
        .as_object_mut()
        .and_then(|o| o.remove("map_sides"))
        .is_some_and(|v| v == serde_json::Value::Bool(true));
    // GAME_REPLAY (`playbackFile`): the game is watched as ReplayObserver.
    let replay = header
        .as_object_mut()
        .and_then(|o| o.remove("replay"))
        .is_some_and(|v| v == serde_json::Value::Bool(true));
    if map_sides && skirmish.is_some() {
        return Err(Error("map_sides and skirmish are exclusive".into()));
    }
    let challenge: Option<Challenge> =
        match header.as_object_mut().and_then(|o| o.remove("challenge")) {
            Some(_) if !map_sides => {
                return Err(Error("a challenge needs a map_sides game".into()));
            }
            Some(v) => Some(serde_json::from_value(v)?),
            None => None,
        };
    // A single player game's difficulty (ScriptEngine::setGlobalDifficulty); the
    // shell map's GAME_SHELL game names none.
    let single_player = header.get("difficulty").is_some();
    let difficulty: rgenerals_sim::scripts::Difficulty =
        match header.as_object_mut().and_then(|o| o.remove("difficulty")) {
            Some(_) if !map_sides => {
                return Err(Error("a difficulty needs a map_sides game".into()));
            }
            Some(v) => serde_json::from_value(v)?,
            None => Default::default(),
        };
    let rank_points: i32 = match header.as_object_mut().and_then(|o| o.remove("rank_points")) {
        Some(_) if !map_sides => {
            return Err(Error("rank points need a map_sides game".into()));
        }
        Some(v) => serde_json::from_value(v)?,
        None => 0,
    };
    // A single player game's props settings (a multiplayer game's otherwise).
    let map_props: map_objects::MapProps =
        match header.as_object_mut().and_then(|o| o.remove("map_props")) {
            Some(_) if !map_sides => {
                return Err(Error("map_props need a map_sides game".into()));
            }
            Some(v) => serde_json::from_value(v)?,
            None => Default::default(),
        };
    let mut store =
        templates::Store::for_map(vfs, header.pointer("/terrain/map").and_then(|m| m.as_str()))?;
    // GameLogic::startNewGame: the lobby's random sides, colors and start spots.
    let lobby_slots = match (&skirmish, &challenge) {
        (Some(lobby), _) => Some(lobby.players.clone()),
        // ChallengeMenu's setGeneralCampaign: slot 0, a human of the persona's
        // template; its start and color stay random.
        (None, Some(c)) => Some(vec![Slot {
            player: 1,
            name: None,
            template: Some(c.template.clone()),
            start: None,
            color: c.color,
            ai: false,
            difficulty: Default::default(),
            team: None,
        }]),
        (None, None) => None,
    };
    let seats = match &lobby_slots {
        Some(lobby_slots) => {
            let map = header
                .pointer("/terrain/map")
                .and_then(|m| m.as_str())
                .ok_or_else(|| Error("a skirmish needs terrain".into()))?;
            let waypoints = map_objects::waypoints(vfs, map)?;
            let starts: Vec<Option<[f32; 2]>> = (1..=lobby::MAX_SLOTS)
                .map(|i| waypoints.get(&format!("Player_{i}_Start")))
                .take_while(Option::is_some)
                .map(|p| p.map(|p| [p[0], p[1]]))
                .collect();
            let seed = header.get("seed").and_then(|s| s.as_u64()).unwrap_or(0) as u32;
            let colors = store.multiplayer_colors().len();
            if let Some(lobby) = &skirmish {
                store.superweapon_restriction = u32::from(lobby.superweapon_limit);
            }
            lobby::resolve(lobby_slots, &store.factions(), colors, &starts, seed)?
        }
        None => vec![],
    };
    if header.get("schema_version").and_then(|v| v.as_u64()) != Some(2) {
        return Err(Error("scenarios are schema-2 object worlds".into()));
    }
    {
        let mut source: rgenerals_sim::objects::Scenario = serde_json::from_value(header)?;
        // One world: every ported system runs wherever it applies.
        let movement = source.terrain.is_some();
        if skirmish.is_some() && (!movement || source.construction.is_some()) {
            return Err(Error(
                "a skirmish needs terrain and sets the players' money itself".into(),
            ));
        }
        // Player::init: the PlayerTemplate's StartMoney, else the lobby's starting cash.
        let mut starts = vec![];
        let mut start_money = vec![];
        for slot in &seats {
            // GameInfo::init: a challenge keeps DefaultStartingCash.
            let lobby = skirmish
                .as_ref()
                .map_or_else(|| store.default_starting_cash(), |s| s.money);
            if slot.player == 0
                || slot.player >= rgenerals_sim::objects::MAP_PLAYER_BASE
                || start_money.iter().any(|&(p, _)| p == slot.player)
            {
                return Err(Error(format!("invalid skirmish player {}", slot.player)));
            }
            let (building, units, money) = store.player_template(&slot.template)?;
            start_money.push((slot.player, if money == 0 { lobby } else { money }));
            // An observer has no StartingBuilding and places nothing.
            if slot.template == lobby::OBSERVER {
                continue;
            }
            let map = &source.terrain.as_ref().unwrap().map;
            let waypoints = map_objects::waypoints(vfs, map)?;
            let at = |name: String| waypoints.get(&name).map(|p| [p[0], p[1]]);
            let start = at(format!("Player_{}_Start", slot.start))
                .ok_or_else(|| Error(format!("map has no Player_{}_Start", slot.start)))?;
            let angle = |name: &str| {
                store
                    .placement_view_angle(name)
                    .map(|a| (name.to_string(), a))
            };
            starts.push(rgenerals_sim::objects::Start {
                player: slot.player,
                sphere: store.bounding_sphere(&building)?,
                building: angle(&building)?,
                units: units.iter().map(|u| angle(u)).collect::<Result<_>>()?,
                start,
                rally: at(format!("Player_{}_Rally", slot.start)),
            });
        }
        if movement && source.construction.is_none() {
            // Scenario players without an explicit setup start with no money.
            let mut players: Vec<u32> = source
                .objects
                .iter()
                .map(|o| o.player)
                .filter(|&p| p < rgenerals_sim::objects::MAP_PLAYER_BASE)
                .collect();
            players.extend(start_money.iter().map(|&(p, _)| p));
            players.sort();
            players.dedup();
            source.construction = Some(rgenerals_sim::construction::Setup {
                players: players
                    .into_iter()
                    .map(|player| rgenerals_sim::construction::PlayerSetup {
                        player,
                        money: start_money
                            .iter()
                            .find(|&&(p, _)| p == player)
                            .map_or(0, |&(_, m)| m),
                    })
                    .collect(),
                // GameLogic::startNewGame: without UseShroud (stock: No) every skirmish
                // slot gets revealMapForPlayer, so the map starts fogged, not shrouded.
                shroud_disabled: (skirmish.is_some() || challenge.is_some()) && !store.use_shroud(),
            });
        }
        let (mut map_notes, mut map_names, mut map_attitudes) = (vec![], vec![], vec![]);
        let (mut map_health, mut map_veterancy, mut map_selectable) = (vec![], vec![], vec![]);
        let mut map_properties = vec![];
        let mut map_ambients = vec![];
        let mut map_indestructible = vec![];
        let mut map_script_status = vec![];
        // The skirmish AI players' build lists and every list's scripts.
        let mut script_lists = vec![];
        let mut ai_setups = vec![];
        let mut ai_rules = None;
        let mut team_specs = vec![];
        let mut triggers = None;
        let mut map_colors = vec![];
        let mut map_night_colors = vec![];
        if skirmish.is_some() {
            // GameLogic::startNewGame: every multiplayer/skirmish game plays to
            // VICTORY_NOBUILDINGS.
            source.victory = true;
            let map = &source.terrain.as_ref().unwrap().map;
            let mut game = players::skirmish(vfs, map, &store, &seats, Default::default())?;
            if let Some(local) = skirmish.as_ref().and_then(|s| s.local) {
                game.registry.local = Some(local);
            }
            for p in game.registry.players.iter().filter(|p| p.skirmish) {
                let (rules, build_list, gatherers, base_defense) =
                    store.skirmish_ai(&p.side, p.difficulty)?;
                ai_rules = Some(rules);
                ai_setups.push(rgenerals_sim::objects::skirmish_ai::Setup {
                    player: p.id,
                    build_list,
                    gatherers,
                    base_defense,
                    mission: false,
                });
            }
            mission_ai_setups(&store, &game, &mut ai_setups);
            map_colors = std::mem::take(&mut game.colors);
            map_night_colors = std::mem::take(&mut game.night_colors);
            team_specs = game.production;
            triggers = Some((game.triggers, game.waypoints));
            source.players = Some(game.registry);
            script_lists = game.lists;
        } else if map_sides {
            let map = &source
                .terrain
                .as_ref()
                .ok_or_else(|| Error("map sides need terrain".into()))?
                .map;
            let mut game = match &challenge {
                Some(_) => players::challenge(vfs, map, &store, &seats, difficulty)?,
                None => players::skirmish(vfs, map, &store, &[], difficulty)?,
            };
            // A mission or challenge is a GAME_SINGLE_PLAYER game.
            game.registry.single_player = single_player;
            if let Some(construction) = &mut source.construction {
                for &(player, money) in &game.money {
                    if !construction.players.iter().any(|p| p.player == player) {
                        construction
                            .players
                            .push(rgenerals_sim::construction::PlayerSetup { player, money });
                    }
                }
            }
            mission_ai_setups(&store, &game, &mut ai_setups);
            map_colors = std::mem::take(&mut game.colors);
            map_night_colors = std::mem::take(&mut game.night_colors);
            team_specs = game.production;
            triggers = Some((game.triggers, game.waypoints));
            source.players = Some(game.registry);
            script_lists = game.lists;
        }
        // startNewGame in GAME_REPLAY: setLocalPlayer(ReplayObserver).
        if replay && let Some(registry) = &mut source.players {
            registry.local = (registry.players.iter())
                .find(|p| p.key == "ReplayObserver")
                .map(|p| p.id);
        }
        // Player::setPlayerType gives every computer player an AIPlayer; it needs
        // construction to build with.
        if !ai_setups.is_empty() && source.construction.is_some() {
            ai_rules = Some(store.ai_rules());
        }
        let mut map_count = 0;
        if source.map_objects {
            let setup = source
                .terrain
                .as_ref()
                .ok_or_else(|| Error("map objects require terrain".into()))?;
            let logical = terrain::load(vfs, &setup.map, setup.active_boundary)?;
            let spawn = map_objects::spawn(
                vfs,
                (&setup.map, map_props),
                &logical,
                &store,
                source.players.as_ref(),
            )?;
            map_notes = spawn.notes;
            map_names = spawn.names;
            map_attitudes = spawn.attitudes;
            map_health = spawn.initial_health;
            map_veterancy = spawn.veterancy;
            map_indestructible = spawn.indestructible;
            map_script_status = spawn.script_status;
            map_selectable = spawn.selectable;
            map_properties = spawn.properties;
            map_ambients = spawn.ambient;
            map_count = spawn.setups.len() as u32;
            // TerrainLogic loads every map's trigger areas and waypoints.
            if triggers.is_none() {
                let (map, _) = rgenerals_assets::map::decode(&vfs.read(&setup.map)?)?;
                triggers = Some(players::triggers_and_waypoints(&map));
            }
            let own = std::mem::take(&mut source.objects);
            source.objects = spawn.setups;
            source.objects.extend(own);
        }
        let mut data: Vec<rgenerals_sim::objects::ThingTemplate> = vec![];
        let mut lists = std::collections::BTreeMap::new();
        let mut wanted: Vec<String> = source.objects.iter().map(|o| o.unit.clone()).collect();
        for spec in &mut team_specs {
            for unit in &spec.units {
                if !store.contains(&unit.name) {
                    continue;
                }
                // ThingFactory::newObject builds one of the BuildVariations (the
                // Technical's chassis), so their movement is what matters.
                let variations: Vec<String> = match store
                    .thing(&unit.name)
                    .ok()
                    .and_then(|t| t.field("BuildVariations"))
                {
                    Some(rgenerals_assets::data::Value::Strings(v)) => {
                        v.iter().filter(|v| store.contains(v)).cloned().collect()
                    }
                    _ => vec![],
                };
                let moves = |n: &str| matches!(store.move_spec(n), Ok(Some(_)));
                match store.move_spec(&unit.name) {
                    Ok(Some(_)) => wanted.push(unit.name.clone()),
                    Ok(None) if !variations.is_empty() && variations.iter().all(|v| moves(v)) => {
                        wanted.push(unit.name.clone());
                    }
                    Ok(None) => spec
                        .unavailable_products
                        .push((unit.name.clone(), "no supported movement".into())),
                    Err(e) => spec
                        .unavailable_products
                        .push((unit.name.clone(), e.to_string())),
                }
            }
        }
        // A mission's players build from what the map and its teams give them (the
        // original loads every template): follow their command sets.
        if single_player {
            let mut roots = wanted.clone();
            roots.sort();
            roots.dedup();
            wanted.extend(
                store
                    .tech_tree(&roots)
                    .into_iter()
                    .filter(|unit| store.move_spec(unit).is_ok()),
            );
        }
        for setup in &ai_setups {
            wanted.extend(
                setup
                    .build_list
                    .iter()
                    .map(|s| s.template.clone())
                    .chain(setup.base_defense.clone())
                    .filter(|t| store.contains(t)),
            );
        }
        wanted.extend(
            scripts::templates(&script_lists)
                .into_iter()
                .filter(|t| store.contains(t)),
        );
        // The objects of the buttons the scripts press (a dozer's construction).
        let abilities = scripts::abilities(&script_lists);
        wanted.extend(
            store
                .command_buttons()
                .into_iter()
                .filter(|b| abilities.contains(&b.name))
                .filter_map(|b| b.object)
                .filter(|t| store.contains(t)),
        );
        // A LAN game's beacons (PlayerTemplate BeaconName).
        if skirmish.as_ref().is_some_and(|s| s.network) {
            for seat in &seats {
                wanted.extend(store.player_beacon(&seat.template));
            }
        }
        for s in &starts {
            wanted.push(s.building.0.clone());
            wanted.extend(s.units.iter().map(|u| u.0.clone()));
            // Everything the players can build: the start's command sets, followed.
            let roots: Vec<String> = std::iter::once(s.building.0.clone())
                .chain(s.units.iter().map(|u| u.0.clone()))
                .collect();
            wanted.extend(
                store
                    .tech_tree(&roots)
                    .into_iter()
                    .filter(|unit| store.move_spec(unit).is_ok()),
            );
        }
        wanted.extend(source.messages.iter().filter_map(|m| match &m.message {
            rgenerals_sim::objects::Message::DozerConstruct { unit, .. } => Some(unit.clone()),
            _ => queued_unit(m),
        }));
        // A temp weapon's FireOCL creates its objects where it fires, and its
        // ProjectileObject is the shell it launches.
        let temp_weapons = store.temp_weapons();
        wanted.extend(
            temp_weapons
                .values()
                .filter_map(|w| w.projectile.clone())
                .filter(|t| store.contains(t) && store.move_spec(t).is_ok()),
        );
        for list_name in temp_weapons
            .values()
            .flat_map(|w| w.fire_ocl.iter().flatten().cloned())
        {
            if let Some(mut list) = ocl::load(&store.catalog, &list_name)? {
                store.prepare_deliveries(vfs, &mut list);
                wanted.extend(
                    ocl::templates(&store.catalog, &list)
                        .into_iter()
                        .filter(|t| store.move_spec(t).is_ok()),
                );
                lists.insert(list_name, list);
            }
        }
        while let Some(name) = wanted.pop() {
            if data.iter().any(|t| t.name == name) {
                continue;
            }
            let template = store.load_unit(&name)?.clone();
            for module in &template.modules {
                if let rgenerals_sim::objects::ModuleData::OneShotSpawn { unit, .. } = &module.data
                {
                    wanted.push(unit.clone());
                }
                if let rgenerals_sim::objects::ModuleData::Upgrade {
                    effect: rgenerals_sim::upgrade::Effect::ReplaceObject { object },
                    ..
                } = &module.data
                    && store.contains(object)
                {
                    wanted.push(object.clone());
                }
                match &module.data {
                    rgenerals_sim::objects::ModuleData::RebuildHoleExpose { hole, .. }
                        if store.contains(hole) =>
                    {
                        wanted.push(hole.clone());
                    }
                    rgenerals_sim::objects::ModuleData::RebuildHole { worker, .. }
                        if store.contains(worker) =>
                    {
                        wanted.push(worker.clone());
                    }
                    _ => {}
                }
                if let rgenerals_sim::objects::ModuleData::Spawner { data, .. } = &module.data {
                    wanted.extend(data.templates.iter().filter(|t| store.contains(t)).cloned());
                }
                // A GenerateMinefieldBehavior lays its mines.
                if let rgenerals_sim::objects::ModuleData::GenerateMinefield { data, .. } =
                    &module.data
                {
                    wanted.extend(
                        [&data.mine, &data.upgraded_mine]
                            .into_iter()
                            .filter(|t| store.contains(t))
                            .cloned(),
                    );
                }
                if let rgenerals_sim::objects::ModuleData::ParticleCannon { data, .. } =
                    &module.data
                {
                    wanted.extend(data.remnant.iter().filter(|t| store.contains(t)).cloned());
                }
                match &module.data {
                    rgenerals_sim::objects::ModuleData::SpectreDeployment { data, .. } => {
                        wanted.push(data.gunship.clone())
                    }
                    rgenerals_sim::objects::ModuleData::SpectreGunship { data, .. } => {
                        wanted.push(data.gunner.clone())
                    }
                    _ => {}
                }
                // A transport's InitialPayload rides out of the factory with it.
                if let rgenerals_sim::objects::ModuleData::Transport { data, .. } = &module.data
                    && let Some((unit, _)) = &data.initial_payload
                    && store.contains(unit)
                {
                    wanted.push(unit.clone());
                }
                // A GarrisonContain creates its InitialRoster.
                if let rgenerals_sim::objects::ModuleData::Transport { data, .. } = &module.data
                    && let Some((unit, _)) = data.garrison.as_ref().and_then(|g| g.roster.as_ref())
                    && store.contains(unit)
                {
                    wanted.push(unit.clone());
                }
                // A HelixContain creates its PayloadTemplateNames.
                if let rgenerals_sim::objects::ModuleData::Transport { data, .. } = &module.data {
                    wanted.extend(
                        data.helix_payload
                            .iter()
                            .filter(|t| store.contains(t))
                            .cloned(),
                    );
                }
                // An OverlordContain creates its PayloadTemplateNames.
                if let rgenerals_sim::objects::ModuleData::Transport { data, .. } = &module.data
                    && let Some(overlord) = &data.overlord
                {
                    wanted.extend(
                        overlord
                            .payload
                            .iter()
                            .filter(|t| store.contains(t))
                            .cloned(),
                    );
                }
                // A UnitCrateCollide gives its UnitName.
                if let rgenerals_sim::objects::ModuleData::Crate { data, .. } = &module.data
                    && let rgenerals_sim::objects::payload::CrateKind::Unit { unit, .. } =
                        &data.kind
                    && store.contains(unit)
                {
                    wanted.push(unit.clone());
                }
                // A SpecialAbilityUpdate creates its SpecialObject (charges, booby traps).
                if let rgenerals_sim::objects::ModuleData::SpecialAbility { data, .. } =
                    &module.data
                    && store.contains(&data.special_object)
                {
                    wanted.push(data.special_object.clone());
                }
            }
            // Every weapon set's projectile weapons.
            let projectiles: Vec<_> = template
                .weapon_sets
                .iter()
                .filter_map(|s| s.definitions.as_ref())
                .flat_map(|d| (0..3).filter_map(|slot| d.slot(slot)?.projectile))
                .collect();
            // A shell's detonation creates its weapon's list.
            let detonations: Vec<String> = projectiles
                .iter()
                .cloned()
                .filter_map(|p| p.detonation_ocl)
                .collect();
            for name in &detonations {
                if let Some(mut list) = ocl::load(&store.catalog, name)? {
                    store.prepare_deliveries(vfs, &mut list);
                    wanted.extend(
                        ocl::templates(&store.catalog, &list)
                            .into_iter()
                            .filter(|t| store.move_spec(t).is_ok()),
                    );
                    lists.insert(name.clone(), list);
                }
            }
            // A projectile weapon's shell (and its stream helper) is created when it
            // fires.
            for p in projectiles {
                wanted.extend(p.stream.filter(|s| store.contains(s)));
                wanted.push(p.template);
            }
            // A carrier's FlightDeckBehavior creates its payload aircraft.
            if let Some(payload) = store.flight_deck_payload(&name)?
                && store.contains(&payload)
            {
                wanted.push(payload);
            }
            // A special power's trigger creates the SpecialPowerViewObject.
            if !store.special_power_spec(&name)?.modules.is_empty()
                && let Some(view) = store.special_power_view_object()
                && store.contains(&view)
            {
                wanted.push(view);
            }
            // Death effects create objects from their lists.
            let powers = store.special_power_lists(&name)?;
            for list_name in &powers {
                if let Some(mut list) = ocl::load(&store.catalog, list_name)? {
                    store.prepare_deliveries(vfs, &mut list);
                    // A template the world cannot run stays out; the nugget reports it.
                    wanted.extend(
                        ocl::templates(&store.catalog, &list)
                            .into_iter()
                            .filter(|t| store.move_spec(t).is_ok()),
                    );
                    lists.insert(list_name.clone(), list);
                }
            }
            for module in &template.modules {
                let names: Vec<&String> = match &module.data {
                    rgenerals_sim::objects::ModuleData::SlowDeath { data, .. } => {
                        let mut names: Vec<&String> = data.ocl.iter().flatten().collect();
                        if let Some(h) = &data.heli {
                            names.extend(
                                [
                                    &h.ocl_blade,
                                    &h.ocl_eject_pilot,
                                    &h.ocl_hit_ground,
                                    &h.ocl_final,
                                ]
                                .into_iter()
                                .flatten(),
                            );
                            wanted.extend(h.final_rubble.iter().cloned());
                        }
                        if let Some(b) = &data.bus {
                            names.extend([&b.ocl_start, &b.ocl_hit_ground].into_iter().flatten());
                        }
                        if let Some(j) = &data.jet {
                            names.extend(
                                [
                                    &j.ocl_on_ground,
                                    &j.ocl_initial,
                                    &j.ocl_secondary,
                                    &j.ocl_hit_ground,
                                    &j.ocl_final,
                                ]
                                .into_iter()
                                .flatten(),
                            );
                        }
                        names
                    }
                    rgenerals_sim::objects::ModuleData::StructureCollapse { data, .. } => {
                        data.ocl.iter().flatten().collect()
                    }
                    rgenerals_sim::objects::ModuleData::StructureTopple { data, .. } => {
                        data.ocl.iter().flatten().collect()
                    }
                    rgenerals_sim::objects::ModuleData::CreateObjectDie { ocl, .. } => vec![ocl],
                    rgenerals_sim::objects::ModuleData::InstantDeath { ocl, .. } => {
                        ocl.iter().collect()
                    }
                    rgenerals_sim::objects::ModuleData::Countermeasures { data, .. } => {
                        wanted.extend(store.contains(&data.flare).then(|| data.flare.clone()));
                        vec![]
                    }
                    rgenerals_sim::objects::ModuleData::Topple { data, .. } => {
                        wanted.extend(data.stump.iter().filter(|t| store.contains(t)).cloned());
                        vec![]
                    }
                    rgenerals_sim::objects::ModuleData::EjectPilot { air, ground, .. } => {
                        air.iter().chain(ground).collect()
                    }
                    rgenerals_sim::objects::ModuleData::Railroad { data, .. } => {
                        wanted.extend(data.carriages.iter().filter(|n| store.contains(n)).cloned());
                        vec![]
                    }
                    rgenerals_sim::objects::ModuleData::Bridge { data, .. } => {
                        wanted.extend(data.towers.iter().filter(|n| store.contains(n)).cloned());
                        data.die_ocl.iter().map(|o| &o.name).collect()
                    }
                    rgenerals_sim::objects::ModuleData::CrateDie { crates, .. } => {
                        wanted.extend(
                            crates
                                .iter()
                                .flat_map(|c| c.objects.iter().map(|(n, _)| n.clone()))
                                .filter(|n| store.contains(n)),
                        );
                        vec![]
                    }
                    rgenerals_sim::objects::ModuleData::OclUpdate { ocl, faction, .. } => {
                        std::iter::once(ocl)
                            .chain(faction.iter().flatten().map(|(_, l)| l))
                            .filter(|l| !l.is_empty())
                            .collect()
                    }
                    rgenerals_sim::objects::ModuleData::CooldownOcl { data, .. } => {
                        data.ocl.iter().collect()
                    }
                    rgenerals_sim::objects::ModuleData::Minefield { data, .. } => {
                        data.ocl.iter().collect()
                    }
                    rgenerals_sim::objects::ModuleData::FireSpread { data, .. } => {
                        data.embers.iter().collect()
                    }
                    rgenerals_sim::objects::ModuleData::Upgrade {
                        effect: rgenerals_sim::upgrade::Effect::ObjectCreation { ocl },
                        ..
                    } => vec![ocl],
                    _ => vec![],
                };
                for name in names {
                    if let Some(mut list) = ocl::load(&store.catalog, name)? {
                        store.prepare_deliveries(vfs, &mut list);
                        wanted.extend(
                            ocl::templates(&store.catalog, &list)
                                .into_iter()
                                .filter(|t| store.move_spec(t).is_ok()),
                        );
                        lists.insert(name.clone(), list);
                    }
                }
            }
            // BuildVariations are chosen at creation; missing ones keep the original.
            wanted.extend(
                template
                    .build_variations
                    .iter()
                    .filter(|v| store.contains(v))
                    .cloned(),
            );
            // A RiderChangeContain's riders are created when they enter.
            for module in &template.modules {
                if let rgenerals_sim::objects::ModuleData::Transport { data, .. } = &module.data {
                    wanted.extend(
                        data.rider_change
                            .iter()
                            .filter(|r| store.contains(&r.0))
                            .map(|r| r.0.clone()),
                    );
                }
            }
            data.push(template);
        }
        for template in &mut data {
            // ParachuteContain::updateBonePositions: the rider's PARA_MAN, else its
            // geometry's height above its position.
            if template.is_kind_of("INFANTRY") || template.is_kind_of("PARACHUTABLE") {
                let [height, _] = store.geometry_heights(&template.name)?;
                template.para_man = Some(
                    store
                        .pristine_bone(vfs, &template.name, "para_man")?
                        .unwrap_or([0.0, 0.0, height]),
                );
            }
            for m in &mut template.modules {
                // BridgeBehavior's BridgeDieFX/OCL bones, from the dead (RUBBLE) model.
                if let rgenerals_sim::objects::ModuleData::Bridge { data, .. } = &mut m.data {
                    for effect in data.die_fx.iter_mut().chain(data.die_ocl.iter_mut()) {
                        if !effect.bone.is_empty() && effect.bone != "ParentObject" {
                            effect.offset =
                                store.state_bone(vfs, &template.name, "RUBBLE", &effect.bone)?;
                        }
                    }
                }
                if let rgenerals_sim::objects::ModuleData::Parachute { data, .. } = &mut m.data {
                    data.cog = store
                        .pristine_bone(vfs, &template.name, "para_cog")?
                        .unwrap_or_default();
                    data.attach = store
                        .pristine_bone(vfs, &template.name, "para_attch")?
                        .unwrap_or_default();
                }
                if let rgenerals_sim::objects::ModuleData::AiUpdate {
                    chinook: Some(data),
                    ..
                } = &mut m.data
                {
                    data.bones = store.rappel_bones(vfs, &template.name)?;
                }
                // HelicopterSlowDeathBehavior's blade bone (getPristineBonePositions) in
                // the dead copter's RUBBLE state, the Comanche's AVComanche_D.
                if let rgenerals_sim::objects::ModuleData::SlowDeath { data, .. } = &mut m.data
                    && let Some(heli) = &mut std::sync::Arc::make_mut(data).heli
                    && let Some(bone) = heli.blade_bone.clone()
                {
                    heli.blade_offset = store.state_bone(vfs, &template.name, "RUBBLE", &bone)?;
                }
                if let rgenerals_sim::objects::ModuleData::Transport { data, .. } = &mut m.data {
                    let data = std::sync::Arc::make_mut(data);
                    // Garrisons burst from their center and use garrison points.
                    if let Some(g) = &mut data.garrison {
                        (g.points, g.stations) = store.garrison_points(vfs, &template.name)?;
                        g.stations.truncate(data.slots.max(0) as usize);
                    } else {
                        (data.exit_bones, data.fire_points) =
                            store.exit_bones(vfs, &template.name, data.exit_paths)?;
                        if !data.fire_points.is_empty() {
                            data.fire_point_states =
                                store.fire_point_states(vfs, &template.name, &data.fire_points)?;
                        }
                        if let Some(bone) = data.exit_bone.clone() {
                            data.exit_bone_offset =
                                store.state_bone(vfs, &template.name, "", &bone)?;
                        }
                        if data.turret_pivot.is_some() {
                            data.turret_pivot = Some(store.turret_bone(vfs, &template.name)?);
                        }
                    }
                }
            }
        }
        data.sort_by(|a, b| a.name.cmp(&b.name));
        let templates: Arc<[_]> = data.into();
        let mut radar_bridges = vec![];
        let terrain = source
            .terrain
            .as_ref()
            .map(|s| {
                let mut t = terrain::load(vfs, &s.map, s.active_boundary)?;
                let bridges = bridge::logical(&store, vfs, &s.map, &t, source.map_objects)?;
                let (bridges, colors) = bridges.into_iter().unzip();
                radar_bridges = colors;
                t.set_bridges(bridges);
                if source.map_objects {
                    let (map, _) = rgenerals_assets::map::decode(&vfs.read(&s.map)?)?;
                    let walls = bridge::walls(&store, &map.world.objects)?;
                    t.set_walls(&walls, store.wall_height());
                }
                Ok::<_, Error>(Arc::new(t))
            })
            .transpose()?;
        let mut initial = rgenerals_sim::objects::World::with_terrain(
            &source,
            templates.clone(),
            terrain.clone(),
        )
        .map_err(Error)?;
        // Map objects are the first created objects, in spawn order.
        let ids: Vec<u32> = initial.objects().map(|o| o.actor.id).collect();
        for (id, notes) in ids.iter().zip(&map_notes) {
            for note in notes {
                initial.record_boundary(*id, note);
            }
        }
        // updateObjValuesFromMapProperties: objectMaxHPs precedes objectInitialHealth.
        for (id, properties) in ids.iter().zip(&map_properties) {
            if *properties != Default::default() {
                initial
                    .apply_map_properties(*id, properties)
                    .map_err(Error)?;
            }
        }
        for (id, name) in ids.iter().zip(&map_names) {
            if let Some(name) = name {
                initial.name_object(*id, name);
            }
        }
        for (id, attitude) in ids.iter().zip(&map_attitudes) {
            if let Some(attitude) = attitude {
                initial.set_attitude(*id, *attitude as i8);
            }
        }
        for (id, percent) in ids.iter().zip(&map_health) {
            if let Some(percent) = percent {
                initial.set_initial_health(*id, *percent).map_err(Error)?;
            }
        }
        for (id, _) in ids.iter().zip(&map_indestructible).filter(|(_, i)| **i) {
            initial.set_indestructible(*id);
        }
        for (id, status) in ids.iter().zip(&map_script_status) {
            if *status != rgenerals_sim::objects::ScriptStatus::default() {
                initial.set_script_status(*id, *status);
            }
        }
        let map_ambient = ids
            .iter()
            .zip(map_ambients)
            .filter_map(|(id, a)| Some((*id, a?)))
            .collect();
        for (id, selectable) in ids.iter().zip(&map_selectable) {
            if let Some(selectable) = selectable {
                initial.set_selectable(*id, *selectable);
            }
        }
        for (id, level) in ids.iter().zip(&map_veterancy) {
            if let Some(level) = level {
                initial.set_map_veterancy(*id, *level).map_err(Error)?;
            }
        }
        if source.terrain.is_some() {
            let geometries = templates
                .iter()
                .map(|t| store.geometry(&t.name))
                .collect::<Result<Vec<_>>>()?;
            initial
                .enable_partition(store.partition_cell_size(), &geometries)
                .map_err(Error)?;
            let ranges = templates
                .iter()
                .map(|t| store.shroud_ranges(&t.name))
                .collect::<Result<Vec<_>>>()?;
            // The lobby's shroud setting: revealMapForPlayer for every slot player.
            let revealed: Vec<u32> = source
                .construction
                .as_ref()
                .filter(|c| c.shroud_disabled)
                .map_or(vec![], |c| c.players.iter().map(|p| p.player).collect());
            initial
                .enable_shroud(ranges, store.unlook_persist(), &revealed)
                .map_err(Error)?;
            let physics = templates
                .iter()
                .map(|t| store.physics(&t.name))
                .collect::<Result<Vec<_>>>()?;
            initial.enable_physics(&physics).map_err(Error)?;
            if movement && let Some(setup) = &source.terrain {
                let grid = pathfinding::with_terrain(vfs, &setup.map, terrain.clone().unwrap())?;
                let specs = templates
                    .iter()
                    .map(|t| store.move_spec(&t.name))
                    .collect::<Result<Vec<_>>>()?;
                let heights = templates
                    .iter()
                    .map(|t| store.geometry_heights(&t.name))
                    .collect::<Result<Vec<_>>>()?;
                initial
                    .set_group_config(store.group_config())
                    .map_err(Error)?;
                initial
                    .set_collide_config(store.collide_config())
                    .map_err(Error)?;
                initial.set_ai_config(store.ai_config()).map_err(Error)?;
                initial
                    .enable_movement(&specs, &heights, &grid)
                    .map_err(Error)?;
            }
        }
        // TerrainLogic::addLandmarkBridgeToLogic: each landmark bridge's towers.
        initial.create_bridge_towers().map_err(Error)?;
        if let Some(setup) = &source.construction {
            let specs = templates
                .iter()
                .map(|t| store.construction_spec(&t.name))
                .collect::<Result<Vec<_>>>()?;
            let terrain_setup = source
                .terrain
                .as_ref()
                .ok_or_else(|| Error("construction requires terrain".into()))?;
            let (restricted, width, border) = store.construction_tiles(vfs, &terrain_setup.map)?;
            initial
                .enable_construction(
                    setup,
                    specs,
                    store.construction_rules()?,
                    restricted,
                    width,
                    border,
                )
                .map_err(Error)?;
        }
        for start in &starts {
            initial.place_start(start).map_err(Error)?;
        }
        // ThePlayerList->newMap: the skirmish AIs rebuild their start from their lists.
        if let Some(rules) = ai_rules {
            let angles = templates
                .iter()
                .map(|t| store.placement_view_angle(&t.name))
                .collect::<Result<Vec<_>>>()?;
            let producers = templates
                .iter()
                // AIPlayer::newMap's factories have a ProductionUpdate.
                .map(|t| {
                    Ok(store
                        .production_spec(vfs, &t.name)?
                        .is_some_and(|s| !s.exit_only))
                })
                .collect::<Result<Vec<_>>>()?;
            let ai_players: Vec<u32> = ai_setups.iter().map(|s| s.player).collect();
            initial
                .enable_skirmish_ai(rules, ai_setups, angles, producers)
                .map_err(Error)?;
            let sides: Vec<(u32, String)> = initial
                .players()
                .iter()
                .flat_map(|r| &r.players)
                .filter(|p| ai_players.contains(&p.id))
                .map(|p| (p.id, p.side.clone()))
                .collect();
            for (player, side) in sides {
                initial.set_ai_skill_sets(player, store.ai_skill_sets(&side));
            }
        }
        if !team_specs.is_empty() {
            initial
                .enable_team_production(team_specs, store.team_rules())
                .map_err(Error)?;
        }
        if let Some((areas, waypoints)) = triggers {
            initial.enable_trigger_areas(areas).map_err(Error)?;
            initial.enable_waypoints(waypoints);
        }
        if !script_lists.is_empty() {
            let music = scripts::music_lengths(vfs, &store.catalog, &script_lists);
            let audio = scripts::audio_lengths(vfs, &store.catalog, &script_lists);
            initial.enable_scripts(script_lists).map_err(Error)?;
            initial.set_music_lengths(music);
            initial.set_audio_lengths(audio);
        }
        if movement {
            let docks = templates
                .iter()
                .map(|t| store.dock_spec(vfs, t))
                .collect::<Result<Vec<_>>>()?;
            let trucks = templates
                .iter()
                .map(|t| store.truck_spec(&t.name))
                .collect::<Result<Vec<_>>>()?;
            initial
                .enable_supply(&docks, &trucks, store.supply_box_value())
                .map_err(Error)?;
        }
        initial
            .enable_veterancy(store.veterancy_rules()?)
            .map_err(Error)?;
        initial.set_body_rules(store.body_rules()).map_err(Error)?;
        if !lists.is_empty() {
            initial.enable_effects(lists).map_err(Error)?;
        }
        // Collision bounds serve projectiles, blasts from any weapon and entering transports.
        if !movement
            && templates.iter().any(|t| {
                t.weapon_sets
                    .iter()
                    .filter_map(|s| s.definitions.as_ref())
                    .any(|d| {
                        (0..3).any(|slot| d.slot(slot).is_some_and(|w| w.projectile.is_some()))
                    })
            })
        {
            return Err(Error("projectile weapons require ground movement".into()));
        }
        if movement {
            let specs = templates
                .iter()
                .map(|t| store.projectile_spec(vfs, t))
                .collect::<Result<Vec<_>>>()?;
            initial.enable_projectiles(specs).map_err(Error)?;
        }
        initial
            .enable_upgrades(store.upgrade_templates())
            .map_err(Error)?;
        let control_bar = store.control_bar(vfs, &templates);
        let sets = rgenerals_sim::command::Sets {
            templates: control_bar.set_names.clone(),
            named: control_bar.named_sets.clone(),
        };
        initial
            .enable_command_buttons(store.command_buttons(), sets)
            .map_err(Error)?;
        let powers = templates
            .iter()
            .map(|t| store.special_power_spec(&t.name))
            .collect::<Result<Vec<_>>>()?;
        initial
            .enable_special_powers(
                store.special_power_templates(),
                powers,
                store.special_power_view_object().as_deref(),
            )
            .map_err(Error)?;
        initial
            .enable_temp_weapons(store.temp_weapons())
            .map_err(Error)?;
        // Player::initFromDict: every named player's PlayerTemplate sciences.
        let sciences: Vec<(u32, Vec<String>, i32)> = match initial.players() {
            Some(registry) => registry
                .players
                .iter()
                .filter(|p| !p.faction.is_empty())
                .map(|p| {
                    let (intrinsic, points) = store.player_sciences(&p.faction);
                    (p.id, intrinsic, points)
                })
                .collect(),
            None => seats
                .iter()
                .map(|slot| {
                    let (intrinsic, points) = store.player_sciences(&slot.template);
                    (slot.player, intrinsic, points)
                })
                .collect(),
        };
        initial
            .enable_sciences(store.science_rules(), sciences)
            .map_err(Error)?;
        // startNewGame: a single player game's human players get the rank points
        // carried over from the previous mission.
        if rank_points != 0 {
            let humans: Vec<u32> = initial
                .players()
                .iter()
                .flat_map(|r| &r.players)
                .filter(|p| p.kind == rgenerals_sim::players::Kind::Human)
                .map(|p| p.id)
                .collect();
            for player in humans {
                initial.add_rank_points(player, rank_points);
            }
        }
        if movement {
            let specs = templates
                .iter()
                .map(|t| store.production_spec(vfs, &t.name))
                .collect::<Result<Vec<_>>>()?;
            initial
                .enable_production(specs, store.rally_surfaces()?)
                .map_err(Error)?;
        }
        let tick_limit = source.tick_limit;
        let initial: World = initial.into();
        expect::validate(&expectations, &initial, tick_limit)?;
        let player_templates = seats
            .iter()
            .map(|slot| (slot.player, slot.template.clone()))
            .collect();
        let palette = store.multiplayer_colors();
        let colors: Vec<_> = seats
            .iter()
            .filter_map(|s| palette.get(s.color).map(|c| (s.player, c.rgb)))
            .collect();
        let mut control_bar = control_bar;
        control_bar.radar_bridges = radar_bridges;
        // Every player's own color, then the lobby slots' colors over them.
        control_bar.house_colors = map_colors
            .into_iter()
            .chain(colors.iter().copied())
            .collect();
        // GameLogic::startNewGame's slot playerNightColor: the slot color's night one.
        control_bar.night_house_colors = map_night_colors
            .into_iter()
            .chain(seats.iter().filter_map(|s| {
                palette
                    .get(s.color)
                    .map(|c| (s.player, c.night.unwrap_or(c.rgb)))
            }))
            .collect();
        Ok(Prepared {
            tick_limit,
            initial,
            templates,
            map: source.terrain.map(|t| t.map),
            expect: expectations,
            map_objects: map_count,
            map_props,
            control_bar,
            player_templates,
            seats,
            colors,
            map_ambient,
        })
    }
}

/// Headless ThingFactory coverage: every stock template created in one world.
#[derive(serde::Serialize)]
pub struct FactoryReport {
    pub templates: usize,
    pub objects: usize,
    pub failures: Vec<(String, String)>,
    /// Why a template's weapon or armor set (or locomotor) is not representable ->
    /// those templates.
    pub definition_failures: BTreeMap<String, Vec<String>>,
    /// Module name -> [ported, stub] instance counts (helpers included).
    pub modules: BTreeMap<String, [usize; 2]>,
    pub update_modules: usize,
    pub frames: u32,
    pub stub_updates: u64,
    pub checksum: u32,
}
/// Every name an INI entry list holds (strings, tokens, slots and nested blocks).
fn entry_names(entries: &[rgenerals_assets::data::Entry], out: &mut Vec<String>) {
    use rgenerals_assets::data::Value;
    for e in entries {
        match &e.value {
            Value::Str(s) | Value::Slot(_, s) | Value::Keyed(s, _) => out.push(s.clone()),
            Value::Strings(v) | Value::Tokens(v) => out.extend(v.iter().cloned()),
            Value::Block { fields, .. } => entry_names(fields, out),
            Value::Module(m) => entry_names(&m.fields, out),
            _ => {}
        }
    }
}

/// Each weapon or armor set outside the ported subset, once per reason.
fn unported_sets(t: &rgenerals_sim::objects::ThingTemplate) -> std::collections::BTreeSet<String> {
    t.weapon_sets
        .iter()
        .filter_map(|s| s.unported.as_ref())
        .map(|why| format!("weapon set: {why}"))
        .chain(
            t.armor_sets
                .iter()
                .filter_map(|s| s.unported.as_ref())
                .map(|why| format!("armor set: {why}")),
        )
        .collect()
}

/// A faction's skirmish backlog: what a one-player skirmish of `faction` (a stock AI on
/// Tournament Desert, so its build list and scripts load too) reaches that is not
/// ported, each gap with the templates that reach it. The objects its objects create
/// (through OCLs, weapons and named spawns) count too. Gaps are stub and unported die
/// modules, unported upgrade effects and special power kinds, weapon/armor sets
/// outside the ported subset, tech-tree templates without supported movement, and a
/// start the loader refuses. ObjectDefectionHelper, on every object, is left out.
pub fn tech_tree_gaps(
    vfs: &VirtualFileSystem,
    faction: &str,
) -> Result<BTreeMap<String, Vec<String>>> {
    let mut gaps: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut store = templates::Store::new(vfs)?;
    let (building, units, _) = store.player_template(faction)?;
    let roots: Vec<String> = std::iter::once(building).chain(units).collect();
    for name in store.tech_tree(&roots) {
        if let Err(e) = store.move_spec(&name) {
            gaps.entry(format!("move spec: {}", e.0))
                .or_default()
                .push(name);
        }
    }
    let scenario = serde_json::json!({
        "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 1,
        "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [{"player": 1, "template": faction, "start": 1, "ai": true}]},
        "objects": [], "messages": [],
    });
    let world = match load_value(vfs, scenario) {
        Ok(prepared) => prepared.initial,
        Err(e) => {
            gaps.entry(format!("start: {}", e.0))
                .or_default()
                .push(faction.into());
            return Ok(gaps);
        }
    };
    world_gaps(&mut store, &world, &mut gaps)?;
    Ok(gaps)
}

/// A stock skirmish map's backlog: what loading it with two USA AI players reaches
/// that is not ported, keyed like [`tech_tree_gaps`], plus the unported conditions and
/// actions in its scripts (keyed `script: NAME`, listing the scripts).
pub fn map_gaps(vfs: &VirtualFileSystem, map: &str) -> Result<BTreeMap<String, Vec<String>>> {
    let scenario = serde_json::json!({
        "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 1,
        "terrain": {"map": map, "active_boundary": 0},
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1, "ai": true},
            {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}]},
        "objects": [], "messages": [],
    });
    scenario_gaps(vfs, map, scenario)
}

/// A campaign or challenge mission's backlog: `map_gaps` for the map loaded with its
/// own sides (`map_sides`), as the shell starts a Campaign.ini mission.
pub fn mission_gaps(vfs: &VirtualFileSystem, map: &str) -> Result<BTreeMap<String, Vec<String>>> {
    let scenario = serde_json::json!({
        "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 1,
        "terrain": {"map": map, "active_boundary": 0},
        "map_objects": true, "map_sides": true,
        "objects": [], "messages": [],
    });
    scenario_gaps(vfs, map, scenario)
}

fn scenario_gaps(
    vfs: &VirtualFileSystem,
    map: &str,
    scenario: serde_json::Value,
) -> Result<BTreeMap<String, Vec<String>>> {
    use rgenerals_sim::scripts::{Action, Condition};
    let mut gaps: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut store = templates::Store::new(vfs)?;
    let world = match load_value(vfs, scenario) {
        Ok(prepared) => prepared.initial,
        Err(e) => {
            gaps.entry(format!("start: {}", e.0))
                .or_default()
                .push(map.into());
            return Ok(gaps);
        }
    };
    if let Some(engine) = world.core().script_engine() {
        for list in &engine.lists {
            let scripts = list
                .scripts
                .iter()
                .chain(list.groups.iter().flat_map(|g| &g.scripts));
            for script in scripts {
                let mut names = std::collections::BTreeSet::new();
                for c in script.conditions.iter().flatten() {
                    if let Condition::Unported { name } = c {
                        names.insert(name.clone());
                    }
                }
                for a in script.actions.iter().chain(&script.false_actions) {
                    if let Action::Unported { name } = a {
                        names.insert(name.clone());
                    }
                }
                for name in names {
                    gaps.entry(format!("script: {name}"))
                        .or_default()
                        .push(script.name.clone());
                }
            }
        }
    }
    // The map objects' unported properties, recorded when they load.
    for b in world.core().boundaries() {
        let name = world.core().object(b.object).map_or_else(String::new, |o| {
            world.core().templates()[o.template].name.clone()
        });
        gaps.entry(b.note.to_string()).or_default().push(name);
    }
    world_gaps(&mut store, &world, &mut gaps)?;
    Ok(gaps)
}

/// The unported modules, upgrade effects and powers of a loaded world's templates and
/// of everything they create at run time.
fn world_gaps(
    store: &mut templates::Store,
    world: &World,
    gaps: &mut BTreeMap<String, Vec<String>>,
) -> Result<()> {
    use rgenerals_sim::objects::ModuleData;
    // What the original creates at run time from these objects: every name their INI
    // entries resolve as an Object, through the ObjectCreationLists and weapons they
    // name (special power, death and detonation lists, projectiles, spawns), whether or
    // not the port can already run it.
    let loaded: Vec<String> = world
        .core()
        .templates()
        .iter()
        .map(|t| t.name.clone())
        .collect();
    let mut objects: std::collections::BTreeSet<String> = loaded.iter().cloned().collect();
    let mut visited = std::collections::BTreeSet::new();
    let mut queue: Vec<(&str, String)> = loaded.iter().map(|n| ("Object", n.clone())).collect();
    let mut created = vec![];
    while let Some((kind, name)) = queue.pop() {
        if !visited.insert((kind, name.clone())) {
            continue;
        }
        let mut names = vec![];
        for block in store.catalog.definitions(kind, &name) {
            entry_names(&block.fields, &mut names);
        }
        for n in names {
            for kind in ["Object", "ObjectCreationList", "Weapon"] {
                if store.catalog.definitions(kind, &n).is_empty() {
                    continue;
                }
                if kind == "Object" && objects.insert(n.clone()) {
                    created.push(n.clone());
                }
                queue.push((kind, n.clone()));
            }
        }
    }
    let mut extra = vec![];
    for name in created {
        match store.load_unit(&name) {
            Ok(t) => extra.push(t.clone()),
            Err(e) => gaps.entry(format!("load: {}", e.0)).or_default().push(name),
        }
    }
    for t in world.core().templates().iter().chain(&extra) {
        let mut why: std::collections::BTreeSet<String> = unported_sets(t);
        for m in &t.modules {
            match &m.data {
                // Every object's defection helper acts only on script defection
                // (campaign, milestone 8).
                ModuleData::Stub { name, .. } if name == "ObjectDefectionHelper" => {}
                ModuleData::Stub { name, .. } => {
                    why.insert(name.clone());
                }
                ModuleData::Upgrade {
                    effect: rgenerals_sim::upgrade::Effect::Unported { name },
                    ..
                } => {
                    why.insert(name.clone());
                }
                _ => {}
            }
        }
        for kind in store.special_power_spec(&t.name)?.kinds {
            if let rgenerals_sim::special_power::Kind::Unported { name } = kind {
                why.insert(name);
            }
        }
        for why in why {
            gaps.entry(why).or_default().push(t.name.clone());
        }
    }
    Ok(())
}

pub fn factory_report(vfs: &VirtualFileSystem, frames: u32) -> Result<FactoryReport> {
    use rgenerals_sim::objects::{
        AimInputs, ModuleData, Scenario as Objects, Setup, World as Core,
    };
    let mut store = templates::Store::new(vfs)?;
    let names: Vec<String> = store.names().map(str::to_owned).collect();
    let mut templates = vec![];
    let mut failures = vec![];
    let mut definition_failures: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for name in &names {
        match store.move_spec(name) {
            Ok(Some(spec)) if !spec.locomotor.validate() => definition_failures
                .entry("invalid locomotor definition".into())
                .or_default()
                .push(name.clone()),
            Err(e) => definition_failures
                .entry(format!("move spec: {}", e.0))
                .or_default()
                .push(name.clone()),
            _ => {}
        }
        match store.load_unit(name) {
            Ok(t) => {
                for why in unported_sets(t) {
                    definition_failures
                        .entry(why)
                        .or_default()
                        .push(name.clone());
                }
                templates.push(t.clone());
            }
            Err(e) => failures.push((name.clone(), e.0)),
        }
    }
    let setups = templates
        .iter()
        .map(|t| Setup {
            angle: 0.0,
            id: None,
            player: 1,
            unit: t.name.clone(),
            position: [0.0; 3],
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
            team: None,
        })
        .collect();
    let scenario = Objects {
        schema_version: 2,
        rules: rgenerals_sim::RULES.into(),
        seed: 1,
        tick_limit: frames.max(1),
        objects: setups,
        ..Default::default()
    };
    let count = templates.len();
    let mut world = Core::new(&scenario, templates.into()).map_err(Error)?;
    let mut modules: BTreeMap<String, [usize; 2]> = BTreeMap::new();
    for o in world.objects() {
        for m in &o.modules {
            let (name, ported) = match m {
                ModuleData::Stub { name, .. } => (name.as_str(), false),
                ModuleData::Delegated { name, .. } => (name.as_str(), true),
                ModuleData::ActiveBody { .. } => ("ActiveBody", true),
                ModuleData::AiUpdate {
                    dozer_bored_frames: Some(_),
                    ..
                } => ("DozerAIUpdate", true),
                ModuleData::AiUpdate { .. } => ("AIUpdateInterface", true),
                ModuleData::SlowDeath { data, .. } if data.heli.is_some() => {
                    ("HelicopterSlowDeathBehavior", true)
                }
                ModuleData::SlowDeath { data, .. } if data.jet.is_some() => {
                    ("JetSlowDeathBehavior", true)
                }
                ModuleData::SlowDeath { data, .. } if data.bus.is_some() => {
                    ("BattleBusSlowDeathBehavior", true)
                }
                ModuleData::SlowDeath { .. } => ("SlowDeathBehavior", true),
                ModuleData::DestroyDie { .. } => ("DestroyDie", true),
                ModuleData::CrateDie { .. } => ("CreateCrateDie", true),
                ModuleData::CreateObjectDie { .. } => ("CreateObjectDie", true),
                ModuleData::FireWeaponWhenDead { .. } => ("FireWeaponWhenDeadBehavior", true),
                ModuleData::FireWeaponUpdate { .. } => ("FireWeaponUpdate", true),
                ModuleData::CleanupHazard { .. } => ("CleanupHazardUpdate", true),
                ModuleData::SmartBombHoming { .. } => ("SmartBombTargetHomingUpdate", true),
                ModuleData::DynamicShroud { .. } => ("DynamicShroudClearingRangeUpdate", true),
                ModuleData::BunkerBuster { .. } => ("BunkerBusterBehavior", true),
                ModuleData::PointDefenseLaser { .. } => ("PointDefenseLaserUpdate", true),
                ModuleData::Poisoned { .. } => ("PoisonedBehavior", true),
                ModuleData::PilotFindVehicle { .. } => ("PilotFindVehicleUpdate", true),
                ModuleData::AutoDeposit { .. } => ("AutoDepositUpdate", true),
                ModuleData::Checkpoint { .. } => ("CheckpointUpdate", true),
                ModuleData::AnimationSteering { .. } => ("AnimationSteeringUpdate", true),
                ModuleData::EnemyNear { .. } => ("EnemyNearUpdate", true),
                ModuleData::WarehouseCrippling { .. } => ("SupplyWarehouseCripplingBehavior", true),
                ModuleData::Topple { .. } => ("ToppleUpdate", true),
                ModuleData::StructureCollapse { .. } => ("StructureCollapseUpdate", true),
                ModuleData::StructureTopple { .. } => ("StructureToppleUpdate", true),
                ModuleData::Countermeasures { .. } => ("CountermeasuresBehavior", true),
                ModuleData::TempWeaponBonus { .. } => ("TempWeaponBonusHelper", true),
                ModuleData::RepulsorHelper { .. } => ("ObjectRepulsorHelper", true),
                ModuleData::WeaponBonus { .. } => ("WeaponBonusUpdate", true),
                ModuleData::Horde { .. } => ("HordeUpdate", true),
                ModuleData::Overcharge { .. } => ("OverchargeBehavior", true),
                ModuleData::PowerPlant { .. } => ("PowerPlantUpdate", true),
                ModuleData::ProjectileStream { .. } => ("ProjectileStreamUpdate", true),
                ModuleData::Emp { .. } => ("EMPUpdate", true),
                ModuleData::MissileLauncher { .. } => ("MissileLauncherBuildingUpdate", true),
                ModuleData::NeutronBlast { .. } => ("NeutronBlastBehavior", true),
                ModuleData::NeutronMissile { .. } => ("NeutronMissileUpdate", true),
                ModuleData::Firestorm { .. } => ("FirestormDynamicGeometryInfoUpdate", true),
                ModuleData::Hijacker { .. } => ("HijackerUpdate", true),
                ModuleData::MobMember { .. } => ("MobMemberSlavedUpdate", true),
                ModuleData::DemoTrap { .. } => ("DemoTrapUpdate", true),
                ModuleData::CooldownOcl { .. } => ("FireOCLAfterWeaponCooldownUpdate", true),
                ModuleData::PropagandaTower { .. } => ("PropagandaTowerBehavior", true),
                ModuleData::GrantStealth { .. } => ("GrantStealthBehavior", true),
                ModuleData::Minefield { .. } => ("MinefieldBehavior", true),
                ModuleData::GenerateMinefield { .. } => ("GenerateMinefieldBehavior", true),
                ModuleData::OclUpdate { .. } => ("OCLUpdate", true),
                ModuleData::Slaved { .. } => ("SlavedUpdate", true),
                ModuleData::Flammable { .. } => ("FlammableUpdate", true),
                ModuleData::FireSpread { .. } => ("FireSpreadUpdate", true),
                ModuleData::FireWeaponCollide { .. } => ("FireWeaponCollide", true),
                ModuleData::ParticleCannon { .. } => ("ParticleUplinkCannonUpdate", true),
                ModuleData::GrantUpgrade { .. } => ("GrantUpgradeCreate", true),
                ModuleData::LockWeapon { .. } => ("LockWeaponCreate", true),
                ModuleData::UpgradeDie { .. } => ("UpgradeDie", true),
                ModuleData::PowerCompletionDie { .. } => ("SpecialPowerCompletionDie", true),
                ModuleData::TechBuilding { .. } => ("TechBuildingBehavior", true),
                ModuleData::CrushDie { .. } => ("CrushDie", true),
                ModuleData::Deletion { .. } => ("DeletionUpdate", true),
                ModuleData::Float { .. } => ("FloatUpdate", true),
                ModuleData::TensileFormation { .. } => ("TensileFormationUpdate", true),
                ModuleData::Railroad { .. } => ("RailroadBehavior", true),
                ModuleData::Bridge { .. } => ("BridgeBehavior", true),
                ModuleData::BridgeTower { .. } => ("BridgeTowerBehavior", true),
                ModuleData::FireWeaponWhenDamaged { .. } => ("FireWeaponWhenDamagedBehavior", true),
                ModuleData::LeafletDrop { .. } => ("LeafletDropBehavior", true),
                ModuleData::HeightDie { .. } => ("HeightDieUpdate", true),
                ModuleData::SpectreGunship { .. } => ("SpectreGunshipUpdate", true),
                ModuleData::SpectreDeployment { .. } => ("SpectreGunshipDeploymentUpdate", true),
                ModuleData::HelixPortable { .. } => ("HelixContain", true),
                ModuleData::CommandButtonHunt { .. } => ("CommandButtonHuntUpdate", true),
                ModuleData::RebuildHole { .. } => ("RebuildHoleBehavior", true),
                ModuleData::RebuildHoleExpose { .. } => ("RebuildHoleExposeDie", true),
                ModuleData::BaseRegenerate { .. } => ("BaseRegenerateUpdate", true),
                ModuleData::SpecialAbility { .. } => ("SpecialAbilityUpdate", true),
                ModuleData::StickyBomb { .. } => ("StickyBombUpdate", true),
                ModuleData::BattlePlan { .. } => ("BattlePlanUpdate", true),
                ModuleData::Crate { .. } => ("CrateCollide", true),
                ModuleData::Stealth { .. } => ("StealthUpdate", true),
                ModuleData::StealthDetector { .. } => ("StealthDetectorUpdate", true),
                ModuleData::Upgrade { effect, .. } => match effect {
                    rgenerals_sim::upgrade::Effect::MaxHealth { .. } => ("MaxHealthUpgrade", true),
                    rgenerals_sim::upgrade::Effect::UnpausePower { .. } => {
                        ("UnpauseSpecialPowerUpgrade", true)
                    }
                    rgenerals_sim::upgrade::Effect::ObjectCreation { .. } => {
                        ("ObjectCreationUpgrade", true)
                    }
                    rgenerals_sim::upgrade::Effect::WeaponSet => ("WeaponSetUpgrade", true),
                    rgenerals_sim::upgrade::Effect::ArmorSet => ("ArmorUpgrade", true),
                    rgenerals_sim::upgrade::Effect::ExperienceScalar { .. } => {
                        ("ExperienceScalarUpgrade", true)
                    }
                    rgenerals_sim::upgrade::Effect::PowerPlant => ("PowerPlantUpgrade", true),
                    rgenerals_sim::upgrade::Effect::CommandSet { .. } => {
                        ("CommandSetUpgrade", true)
                    }
                    rgenerals_sim::upgrade::Effect::WeaponBonus => ("WeaponBonusUpgrade", true),
                    rgenerals_sim::upgrade::Effect::Stealth => ("StealthUpgrade", true),
                    rgenerals_sim::upgrade::Effect::LocomotorSet => ("LocomotorSetUpgrade", true),
                    rgenerals_sim::upgrade::Effect::Radar { .. } => ("RadarUpgrade", true),
                    rgenerals_sim::upgrade::Effect::GrantScience { .. } => {
                        ("GrantScienceUpgrade", true)
                    }
                    rgenerals_sim::upgrade::Effect::CostModifier { .. } => {
                        ("CostModifierUpgrade", true)
                    }
                    rgenerals_sim::upgrade::Effect::PassengersFire => {
                        ("PassengersFireUpgrade", true)
                    }
                    rgenerals_sim::upgrade::Effect::SubObjects { .. } => {
                        ("SubObjectsUpgrade", true)
                    }
                    rgenerals_sim::upgrade::Effect::ModelCondition { .. } => {
                        ("ModelConditionUpgrade", true)
                    }
                    rgenerals_sim::upgrade::Effect::ReplaceObject { .. } => {
                        ("ReplaceObjectUpgrade", true)
                    }
                    rgenerals_sim::upgrade::Effect::StatusBits { .. } => {
                        ("StatusBitsUpgrade", true)
                    }
                    rgenerals_sim::upgrade::Effect::ActiveShroud { .. } => {
                        ("ActiveShroudUpgrade", true)
                    }
                    rgenerals_sim::upgrade::Effect::Unported { name } => (name.as_str(), false),
                },
                ModuleData::DamDie { .. } => ("DamDie", true),
                ModuleData::WaveGuide { .. } => ("WaveGuideUpdate", true),
                ModuleData::ClientOnly { name, .. } => (name.as_str(), true),
                ModuleData::FxListDie { .. } => ("FXListDie", true),
                ModuleData::EjectPilot { .. } => ("EjectPilotDie", true),
                ModuleData::VeterancyGain { .. } => ("VeterancyGainCreate", true),
                ModuleData::DiagnosticSleep { .. } => ("DiagnosticSleep", true),
                ModuleData::Projectile { .. } => ("DumbProjectileBehavior", true),
                ModuleData::Missile { .. } => ("MissileAIUpdate", true),
                ModuleData::AutoHeal { .. } => ("AutoHealBehavior", true),
                ModuleData::Transport { .. } => ("TransportContain", true),
                ModuleData::Parachute { .. } => ("ParachuteContain", true),
                ModuleData::InstantDeath { .. } => ("InstantDeathBehavior", true),
                ModuleData::Physics { .. } => ("PhysicsBehavior", true),
                ModuleData::Production { .. } => ("ProductionUpdate", true),
                ModuleData::Dock {
                    dock: rgenerals_sim::supply::DockKind::Center,
                    ..
                } => ("SupplyCenterDockUpdate", true),
                ModuleData::Dock {
                    dock: rgenerals_sim::supply::DockKind::Repair,
                    ..
                } => ("RepairDockUpdate", true),
                ModuleData::Dock {
                    dock: rgenerals_sim::supply::DockKind::Railed,
                    ..
                } => ("RailedTransportDockUpdate", true),
                ModuleData::Dock { .. } => ("SupplyWarehouseDockUpdate", true),
                ModuleData::Lifetime { .. } => ("LifetimeUpdate", true),
                ModuleData::FiringTracker { .. } => ("FiringTracker", true),
                ModuleData::StatusDamageHelper { .. } => ("StatusDamageHelper", true),
                ModuleData::ParkingPlace { .. } => ("ParkingPlaceBehavior", true),
                ModuleData::AutoFindHealing { .. } => ("AutoFindHealingUpdate", true),
                ModuleData::SpyVision { .. } => ("SpyVisionUpdate", true),
                ModuleData::InactiveBody { .. } => ("InactiveBody", true),
                ModuleData::AssistedTargeting { .. } => ("AssistedTargetingUpdate", true),
                ModuleData::Spawner { .. } => ("SpawnBehavior", true),
                ModuleData::OneShotSpawn { .. } => ("SpawnBehavior", true),
            };
            modules.entry(name.into()).or_default()[usize::from(!ported)] += 1;
        }
    }
    for _ in 0..frames {
        world.step(|_| {});
    }
    Ok(FactoryReport {
        templates: count,
        objects: world.objects().count(),
        failures,
        definition_failures,
        modules,
        update_modules: world.module_refs().len(),
        frames,
        stub_updates: world.stub_updates(),
        checksum: world.checksum(),
    })
}

/// Player::setPlayerType: each named computer side that is not a skirmish slot gets
/// an AIPlayer with its map build list (the neutral player gets none).
fn mission_ai_setups(
    store: &templates::Store,
    game: &players::Skirmish,
    setups: &mut Vec<rgenerals_sim::objects::skirmish_ai::Setup>,
) {
    for p in game.registry.players.iter().filter(|p| {
        p.kind == rgenerals_sim::players::Kind::Computer && !p.skirmish && !p.name.is_empty()
    }) {
        let (gatherers, _) = store.ai_side_info(&p.side, p.difficulty);
        setups.push(rgenerals_sim::objects::skirmish_ai::Setup {
            player: p.id,
            build_list: game
                .build_lists
                .iter()
                .find(|(id, _)| *id == p.id)
                .map(|(_, list)| list.clone())
                .unwrap_or_default(),
            gatherers,
            base_defense: None,
            mission: true,
        });
    }
}
