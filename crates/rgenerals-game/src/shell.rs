//! The game shell over its shell map (`Shell::showShellMap`), or the BlankWindow
//! backdrop without one: MainMenu.wnd and its drop-down menus, the skirmish lobby
//! (SkirmishGameOptionsMenu with SkirmishMapSelectMenu over it), the skirmish score
//! screen with its replay save popup, the load and replay menus, the credits, the
//! options menu and the message boxes, driven by the window transitions at the shell's 30 frames
//! a second. See docs/GAME.md#game-shell.
use crate::credits::{Credits, Style as CreditStyle};
#[path = "shell_lan.rs"]
mod lan;
pub use lan::saved_lan_ip;
#[path = "shell_transfer.rs"]
mod transfer;
use crate::listbox::{Geometry, Press, Scroll};
use crate::persist;
use crate::render::Canvas;
use crate::saveload;
use crate::scene::{
    self, Answer, Look, MessageBox, Skin, bar_font, bar_label, bar_window, inside, rect, rgba,
    three_piece,
};
use crate::transition::{Handler, Windows};
use crate::ui_art::{Art, Region};
pub use lan::NetworkStart;
use lan::{DIRECT, LAN_GAME, LAN_LOBBY, LAN_SELECT, canonical};
use rgenerals_assets::vfs::VirtualFileSystem;
use rgenerals_assets::wnd::Window;
use rgenerals_scenario::lobby::{Color, Faction, MAX_SLOTS};
use rgenerals_scenario::templates::ControlBar;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

/// The raw picture region the selected map's preview is written into.
pub const PREVIEW: &str = "MapPreview";
const PREVIEW_SIZE: u32 = 128;
const BLANK: &str = "BlankWindow.wnd:";
const MAIN: &str = "MainMenu.wnd:";
const LOBBY: &str = "SkirmishGameOptionsMenu.wnd:";
const SELECT: &str = "SkirmishMapSelectMenu.wnd:";
const SCORE: &str = "ScoreScreen.wnd:";
const SAVE_LOAD: &str = "SaveLoad.wnd:";
const REPLAYS: &str = "ReplayMenu.wnd:";
const POPUP_REPLAY: &str = "PopupReplay.wnd:";
const CREDITS: &str = "CreditsMenu.wnd:";
const CHALLENGE: &str = "ChallengeMenu.wnd:";
const MP_LOAD: &str = "MultiplayerLoadScreen.wnd:";
const SP_LOAD: &str = "SinglePlayerLoadScreen.wnd:";
const SHELL_LOAD: &str = "ShellGameLoadScreen.wnd:";
const CHALLENGE_LOAD: &str = "ChallengeLoadScreen.wnd:";
/// ChallengeMenu's `TELETYPE_SKIP`: bio characters typed a frame.
const TELETYPE_SKIP: usize = 2;
/// SkirmishPreferences (`Skirmish.ini`) and SkirmishBattleHonors, kept with the
/// game client's other local preferences.
const PREFS: &str = "skirmish-options.json";
const STATS: &str = "skirmish-stats.json";
/// The scenario the lobby's Start writes and the game client then plays.
const SCENARIO: &str = "skirmish.json";
/// `GREATER_NO_FPS_LIMIT`.
const NO_FPS_LIMIT: i32 = 60;
/// The shell's frame (`GameEngine` at its 30 frames a second).
const FRAME: f32 = 1.0 / 30.0;
/// `SUPPLY_TECH_SIZE`.
const MARKER: f32 = 15.0;
/// `MAX_BATTLE_HONOR_IMAGE_WIDTH`/`HEIGHT`.
const HONOR: [f32; 2] = [40.0, 41.0];
/// The combo box drop button's width (`GadgetComboBox` creation).
const DROP: f32 = 21.0;
/// The main menu buttons rgenerals does not port: they draw disabled.
const UNPORTED: [&str; 1] = ["ButtonOnline"];
/// The scenario a campaign mission start writes.
const CAMPAIGN_SCENARIO: &str = "campaign.json";
/// The single player faction buttons: Campaign.ini campaign, faction logo group and
/// difficulty menu suffix (`showSide`).
const CAMPAIGN_SIDES: [(&str, &str, &str); 3] = [
    ("ButtonUSA", "USA", "US"),
    ("ButtonGLA", "GLA", "GLA"),
    ("ButtonChina", "China", "China"),
];

/// What the shell asks of the host.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// reallyDoStart: play the written lobby scenario at its FPS limit.
    Start {
        scenario: PathBuf,
        fps: u32,
        /// A LAN game's lockstep seat (TheNetwork's slots and addresses).
        network: Option<NetworkStart>,
    },
    Quit,
    /// SaveLoad.wnd's Load: `doLoadGame` of the save.
    Load(PathBuf),
    /// ReplayMenu.wnd's Load: `playbackFile` of the replay.
    Replay(PathBuf),
    Sound(String),
    /// The score screen's ScoreScreenMusic.
    Music(String),
    /// Stop every sound and the music.
    Silence,
    /// `removeAudioEvent` of a playing event by name.
    StopSound(String),
    /// `stopMovie` of the intro's sizzle: its sound track stops.
    StopMovieAudio,
    /// The options menu opens: the host fills `Shell::options` with its values.
    Options,
    ApplyOptions(scene::Options),
}

/// One `MapCache` entry (maps/MapCache.ini).
#[derive(Debug, Clone, PartialEq)]
pub struct MapInfo {
    /// The cache key, `maps\name\name.map` in lowercase.
    pub key: String,
    pub display: String,
    pub players: usize,
    pub multiplayer: bool,
    pub official: bool,
    /// extentMin and extentMax (x, y).
    pub extent: [f32; 4],
    /// `Player_N_Start` in order.
    pub starts: Vec<[f32; 2]>,
    pub techs: Vec<[f32; 2]>,
    pub supplies: Vec<[f32; 2]>,
    /// `GameInfo::setMap`'s contents mask: which of the map's files exist.
    pub contents: i32,
}
impl MapInfo {
    /// The installed file path.
    pub fn path(&self) -> String {
        self.key.replace('\\', "/")
    }
    /// The map's files (FileTransfer.cpp's `Get*FromMap`) with their contents mask
    /// bit, in DoAnyMapTransfers' order: the map itself last.
    pub fn files(&self) -> Vec<(i32, String)> {
        let path = self.path();
        let (dir, file) = path.rsplit_once('/').unwrap_or(("", &path));
        let base = file.strip_suffix(".map").unwrap_or(file);
        vec![
            (2, format!("{dir}/{base}.tga")),
            (4, format!("{dir}/map.ini")),
            (8, format!("{dir}/map.str")),
            (16, format!("{dir}/solo.ini")),
            (32, format!("{dir}/assetusage.txt")),
            (64, format!("{dir}/readme.txt")),
            (1, path.clone()),
        ]
    }
    /// `GameInfo::setMap`: the map, and each of its other files found.
    fn find_contents(&mut self, vfs: &VirtualFileSystem) {
        self.contents = (self.files().iter())
            .filter(|(bit, file)| *bit == 1 || vfs.source(file).is_ok())
            .fold(0, |mask, (bit, _)| mask | bit);
    }
}
/// MapCache.ini in key order (`std::map`), its names unescaped (`_XX` hex bytes) and
/// display names as `MapCache::addMap` builds them.
pub fn parse_map_cache(text: &str, bar: &ControlBar) -> Vec<MapInfo> {
    fn point(value: &str) -> [f32; 2] {
        let mut p = [0.0; 2];
        for part in value.split_whitespace() {
            if let Some(v) = part.strip_prefix("X:") {
                p[0] = v.parse().unwrap_or(0.0);
            } else if let Some(v) = part.strip_prefix("Y:") {
                p[1] = v.parse().unwrap_or(0.0);
            }
        }
        p
    }
    fn unescape(name: &str) -> String {
        let bytes = name.as_bytes();
        let mut out = vec![];
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'_'
                && i + 2 < bytes.len()
                && let Ok(b) = u8::from_str_radix(&name[i + 1..i + 3], 16)
            {
                out.push(b);
                i += 3;
            } else {
                out.push(bytes[i]);
                i += 1;
            }
        }
        String::from_utf8_lossy(&out).to_ascii_lowercase()
    }
    let mut maps = BTreeMap::new();
    let mut current: Option<(MapInfo, String, BTreeMap<usize, [f32; 2]>)> = None;
    for line in text.lines() {
        let line = line.split(';').next().unwrap_or_default().trim();
        if let Some(name) = line.strip_prefix("MapCache ") {
            current = Some((
                MapInfo {
                    key: unescape(name.trim()),
                    display: String::new(),
                    players: 0,
                    multiplayer: false,
                    official: false,
                    extent: [0.0; 4],
                    starts: vec![],
                    techs: vec![],
                    supplies: vec![],
                    contents: 0,
                },
                String::new(),
                BTreeMap::new(),
            ));
            continue;
        }
        if line.eq_ignore_ascii_case("END") {
            if let Some((mut map, tag, starts)) = current.take() {
                map.starts = starts.into_values().collect();
                let name = if tag.is_empty() {
                    map.key.rsplit('\\').next().unwrap_or_default().to_owned()
                } else {
                    bar_label(bar, &tag).to_owned()
                };
                map.display = if map.players >= 2 {
                    format!("{name} ({})", map.players)
                } else {
                    name
                };
                maps.insert(map.key.clone(), map);
            }
            continue;
        }
        let Some((map, tag, starts)) = &mut current else {
            continue;
        };
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        let yes = value.eq_ignore_ascii_case("yes");
        match key {
            "isOfficial" => map.official = yes,
            "isMultiplayer" => map.multiplayer = yes,
            "numPlayers" => map.players = value.parse().unwrap_or(0),
            "extentMin" => [map.extent[0], map.extent[1]] = point(value),
            "extentMax" => [map.extent[2], map.extent[3]] = point(value),
            "nameLookupTag" => *tag = value.to_owned(),
            "techPosition" => map.techs.push(point(value)),
            "supplyPosition" => map.supplies.push(point(value)),
            _ => {
                if let Some(n) = key
                    .strip_prefix("Player_")
                    .and_then(|k| k.strip_suffix("_Start"))
                    .and_then(|n| n.parse::<usize>().ok())
                {
                    starts.insert(n, point(value));
                }
            }
        }
    }
    maps.into_values().collect()
}

/// The virtual folder of the player's maps (`VirtualFileSystem::add_user_maps`), as
/// MapCache keys spell it.
pub const USER_MAPS: &str = "user\\maps\\";

/// `MapCache::loadUserMaps` and `addMap` for every `<folder>\\<folder>.map` of the user
/// map folder: the map's start waypoints (`WaypointMap::update`: Player_1_Start on
/// while consecutive, at least one), its TECH_BUILDING and
/// SUPPLY_SOURCE_ON_PREVIEW objects, the playable extent and the WorldInfo `mapName`
/// looked up in the game's strings and its map.str (else the file name with `.map`), with ` (N)` for two or more players.
pub fn user_maps(vfs: &VirtualFileSystem, kinds: &MapKinds, bar: &ControlBar) -> Vec<MapInfo> {
    let mut maps = vec![];
    for file in vfs.list("user/maps/").unwrap_or_default() {
        let parts: Vec<&str> = file.path.split('/').collect();
        let [_, _, folder, name] = parts[..] else {
            continue;
        };
        if name.strip_suffix(".map") != Some(folder) {
            continue;
        }
        let Ok(bytes) = vfs.read(&file.path) else {
            continue;
        };
        let Ok((map, _)) = rgenerals_assets::map::decode(&bytes) else {
            continue;
        };
        let mut waypoints: BTreeMap<String, [f32; 2]> = BTreeMap::new();
        let (mut techs, mut supplies) = (vec![], vec![]);
        for o in &map.world.objects {
            let at = [o.position[0], o.position[1]];
            if o.properties.int("waypointID").is_some() {
                let name = o.properties.ascii("waypointName").unwrap_or_default();
                waypoints.insert(name.to_owned(), at);
            } else if kinds.tech.contains(&o.name) {
                techs.push(at);
            } else if kinds.supply.contains(&o.name) {
                supplies.push(at);
            }
        }
        let starts: Vec<[f32; 2]> = (1..=MAX_SLOTS)
            .map_while(|i| waypoints.get(&format!("Player_{i}_Start")).copied())
            .collect();
        let players = starts.len().max(1);
        let dir = format!("user/maps/{folder}");
        let tag = (map.world.info.as_ref())
            .and_then(|d| d.ascii("mapName"))
            .filter(|t| !t.is_empty());
        // GameTextManager::fetch: the game's strings, then the map's map.str.
        let name = match tag {
            Some(tag) => (bar.text.get(&tag.to_ascii_lowercase()).cloned())
                .or_else(|| {
                    let b = vfs.read(&format!("{dir}/map.str")).ok()?;
                    let table =
                        rgenerals_assets::csf::parse_map_strings(&String::from_utf8_lossy(&b));
                    table.get(&tag.to_ascii_lowercase()).cloned()
                })
                .unwrap_or_else(|| format!("MISSING: '{tag}'")),
            None => name.to_owned(),
        };
        let size =
            |n: u32| (n.saturating_sub(2 * map.border)) as f32 * rgenerals_assets::map::XY_SCALE;
        maps.push(MapInfo {
            key: format!("{USER_MAPS}{folder}\\{folder}.map"),
            display: if players >= 2 {
                format!("{name} ({players})")
            } else {
                name
            },
            players,
            multiplayer: players >= 2,
            official: false,
            extent: [0.0, 0.0, size(map.width), size(map.height)],
            starts,
            techs,
            supplies,
            contents: 0,
        });
    }
    for m in &mut maps {
        m.find_contents(vfs);
    }
    maps
}

/// The templates MapCache::loadMap records on a map's preview: KINDOF_TECH_BUILDING
/// and KINDOF_SUPPLY_SOURCE_ON_PREVIEW.
#[derive(Default)]
pub struct MapKinds {
    tech: std::collections::HashSet<String>,
    supply: std::collections::HashSet<String>,
}

/// `SlotState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlotState {
    Open,
    Closed,
    EasyAi,
    MediumAi,
    HardAi,
    Player,
}
/// One `GameSlot`: -1 is the lobby's random color, side, start and no team.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LobbySlot {
    pub state: SlotState,
    pub color: i32,
    pub template: i32,
    pub start: i32,
    pub team: i32,
}
impl LobbySlot {
    fn new(state: SlotState) -> Self {
        Self {
            state,
            color: -1,
            template: -1,
            start: -1,
            team: -1,
        }
    }
    pub fn ai(&self) -> bool {
        matches!(
            self.state,
            SlotState::EasyAi | SlotState::MediumAi | SlotState::HardAi
        )
    }
    pub fn occupied(&self) -> bool {
        self.ai() || self.state == SlotState::Player
    }
    /// `GameSlot::setState`: anything but one AI becoming another resets the choices.
    fn set_state(&mut self, state: SlotState) {
        let ai = |s| {
            matches!(
                s,
                SlotState::EasyAi | SlotState::MediumAi | SlotState::HardAi
            )
        };
        if !(self.ai() && ai(state)) {
            *self = Self::new(state);
        }
        self.state = state;
    }
    fn difficulty(&self) -> rgenerals_scenario::SkirmishDifficulty {
        use rgenerals_scenario::SkirmishDifficulty as D;
        match self.state {
            SlotState::EasyAi => D::Easy,
            SlotState::HardAi => D::Hard,
            _ => D::Medium,
        }
    }
}
/// SkirmishPreferences.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub name: String,
    pub slots: Vec<LobbySlot>,
    pub map: String,
    pub money: Option<u32>,
    pub superweapon_limit: bool,
    pub fps: i32,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            name: String::new(),
            slots: vec![],
            map: String::new(),
            money: None,
            superweapon_limit: false,
            fps: 30,
        }
    }
}
/// SkirmishBattleHonors.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Stats {
    pub wins: i32,
    pub losses: i32,
    pub streak: i32,
    pub best_streak: i32,
    /// `BATTLE_HONOR_*` bits.
    pub honors: u32,
    pub built_scud: bool,
    pub built_particle_cannon: bool,
    pub built_nuke: bool,
    /// Per map key: the most easy, medium and hard opponents beaten at once.
    pub endurance: BTreeMap<String, [i32; 3]>,
    pub last_general: String,
    pub games_loyal: i32,
    /// `USACampaign_%d`, `CHINACampaign_%d`, `GLACampaign_%d` and
    /// `ChallengeCampaign%d_%d` by GameDifficulty: campaigns completed.
    pub campaigns: BTreeMap<String, i32>,
}
pub const HONOR_STREAK: u32 = 0x0002;
pub const HONOR_BATTLE_TANK: u32 = 0x0020;
pub const HONOR_AIR_WING: u32 = 0x0040;
pub const HONOR_APOCALYPSE: u32 = 0x0400;
pub const HONOR_BLITZ5: u32 = 0x0800;
pub const HONOR_BLITZ10: u32 = 0x1000;
impl Stats {
    fn endurance(&self, map: &str, index: usize) -> i32 {
        self.endurance.get(map).map_or(0, |e| e[index])
    }
    fn campaign_complete(&self, key: &str, difficulty: usize) -> bool {
        self.campaigns
            .get(&format!("{key}_{difficulty}"))
            .is_some_and(|&v| v != 0)
    }
    /// The gold, silver or bronze medal of the hardest completion, else a greyed
    /// bronze.
    fn campaign_medal(&self, keys: &[String], images: [&'static str; 3]) -> (&'static str, bool) {
        (0..3)
            .rev()
            .find(|&d| keys.iter().any(|k| self.campaign_complete(k, d)))
            .map_or((images[0], false), |d| (images[d], true))
    }
}
/// GameDifficulty's value (DIFFICULTY_EASY 0, NORMAL 1, HARD 2).
fn difficulty_index(d: rgenerals_sim::scripts::Difficulty) -> usize {
    use rgenerals_sim::scripts::Difficulty;
    match d {
        Difficulty::Easy => 0,
        Difficulty::Normal => 1,
        Difficulty::Hard => 2,
    }
}

/// What the host reports when a lobby game ends (ScoreScreen's skirmish data).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GameResult {
    pub rows: Vec<ScoreRow>,
    /// The local player won, lost, or neither (the game was quit).
    pub victory: Option<bool>,
    /// The game was decided (`TheVictoryConditions->isLocalAlliedVictory()` or
    /// defeat), or the local player is gone.
    pub decided: bool,
    pub frame: u32,
    /// The local player's built templates and their counts.
    pub built: BTreeMap<String, i32>,
    /// Non-aircraft vehicles and aircraft the local player built.
    pub vehicles: i32,
    pub aircraft: i32,
    /// The local PlayerTemplate's side and ScoreScreenMusic.
    pub side: String,
    pub music: String,
    /// The game recorded Last Replay (`canSaveReplay`), or was a replay.
    pub recorded: bool,
    pub replay: bool,
    /// `calculateAcademyAdvice`'s tip label for ListboxWarschoolAdvice.
    pub advice: Option<String>,
    /// The script engine's VICTORY rather than DEFEAT ended the game
    /// (`CampaignManager::SetVictorious`).
    pub script_victory: bool,
    /// The local player's skill points (`getSkillPoints`).
    pub rank_points: i32,
    /// grabSinglePlayerInfo's side rows after the local player's, each with its
    /// `GUI:<side>Allies`/`Enemies` label.
    pub sides: Vec<(String, ScoreRow)>,
}
/// The client-side AcademyStats counts of the local player: SelectionXlat's drag
/// selections, `processSelectTeamGameMessage`'s control groups and CommandXlat's
/// double click guard orders.
#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
pub struct ClientAcademy {
    pub drag_selections: u32,
    pub control_groups_used: u32,
    pub double_click_orders: u32,
}
/// `AcademyStats::calculateAcademyAdvice` (MAX_ADVICE_TIPS 1) for the local player:
/// the first tier with an applicable tip gives one. Each tier counts its tips, then
/// walks them again drawing `GameClientRandomValue(0, remaining - 1)` and takes the
/// first draw of 0, so every applicable tip is equally likely. Quirks kept: the
/// guard tip always applies (its record follows a `return`), the mine tip never
/// does (it reads the local player's count, which only the neutral player keeps),
/// the unmanned vehicle tip applies once any vehicle was sniped (nothing records a
/// recovery),
/// and the income gap runs backwards, so any income after the first wraps it high.
pub fn war_school_advice(
    player: &crate::playback::Playback,
    alternate_mouse: bool,
    random: &mut dyn FnMut(i32, i32) -> i32,
) -> Option<String> {
    let core = player.world.core();
    let local = player.local?;
    let a = core.academy(local)?;
    if a.unknown_side {
        return None;
    }
    let side = core
        .players()
        .and_then(|r| r.player(local))
        .map_or(String::new(), |p| p.base_side.clone());
    let client = player.academy;
    let sniped = core
        .academy(rgenerals_sim::objects::MAP_PLAYER_BASE)
        .map_or(0, |n| n.vehicles_sniped);
    let now = core.tick();
    const SECOND: u32 = 30;
    let idle = a
        .idle_building_units_max_frames
        .max(now.wrapping_sub(a.last_unit_built_frame));
    let power_out = if a.had_power_last_check {
        a.power_out_max_frames
    } else {
        a.power_out_max_frames
            .max(now.wrapping_sub(a.oldest_power_out_frame))
    };
    let income_gap = a
        .max_frames_between_income
        .max(a.last_income_frame.wrapping_sub(now));
    let tiers: [Vec<(bool, &str)>; 3] = [
        vec![
            (
                a.spent_cash_before_supply_center,
                "BuildSupplyCenterEarlier",
            ),
            (!a.researched_radar, "TryBuildingRadar"),
            (a.peons_built < 2, "BuildMorePeons"),
            (a.structures_captured == 0, "TryCapturingStructures"),
            (a.generals_points_spent == 0, "SpendGeneralsPoints"),
            (a.special_powers_used == 0, "TryUsingSuperweapons"),
            (a.structures_garrisoned == 0, "TryGarrisoningAStructure"),
            (
                idle > 300 * SECOND || a.last_unit_built_frame == 0,
                "IdleBuildingUnits",
            ),
            (client.drag_selections == 0, "TryDragSelectingUnits"),
            (a.upgrades_purchased == 0, "ResearchUpgrades"),
            (power_out > 600 * SECOND, "RanOutOfPower"),
            (a.gatherers_built == 0, "BuildMoreGatherers"),
            (a.heroes_built == 0, "BuildAHero"),
        ],
        vec![
            (
                a.had_strategy_center && !a.chose_strategy,
                "PickStrategyCenterPlan",
            ),
            (
                a.had_tunnel_network && a.units_entered_tunnel_network == 0,
                "UseTunnelNetwork",
            ),
            (client.control_groups_used == 0, "UseControlGroups"),
            (a.secondary_income_built == 0, "UseSecondaryIncomeMethods"),
            (a.cleared_garrisoned_buildings == 0, "ClearBuildings"),
            (
                side.eq_ignore_ascii_case("GLA") && a.salvage_collected == 0,
                "PickUpSalvage",
            ),
            (true, "UseGuardAbility"),
            (a.supply_centers_built < 2, "MultipleSupplyCenters"),
        ],
        vec![
            (!alternate_mouse, "AlternateMouseInterface"),
            (
                client.double_click_orders == 0,
                "DoubleClickAttackMoveGuard",
            ),
            (!a.built_barracks_within_five_minutes, "BuildBarracksSooner"),
            (
                !a.built_war_factory_within_ten_minutes,
                "BuildWarFactorySooner",
            ),
            (
                !a.built_tech_structure_within_fifteen_minutes,
                "BuildTechStructureSooner",
            ),
            (
                income_gap > 120 * SECOND || a.last_income_frame == 0,
                "NoIncome",
            ),
            // The recovered-vehicle count is never recorded.
            (sniped > 0, "UnmannedVehicles"),
            (
                a.disguisable_vehicles_built > 0 && a.vehicles_disguised == 0,
                "DisguisedUnits",
            ),
            (
                side.eq_ignore_ascii_case("China") && a.firestorms_created == 0,
                "Firestorm",
            ),
        ],
    ];
    for tier in tiers {
        let applicable: Vec<&str> = tier.iter().filter(|t| t.0).map(|t| t.1).collect();
        let mut remaining = applicable.len() as i32;
        for tip in applicable {
            if random(0, remaining - 1) < 1 {
                return Some(format!("ACADEMY:{tip}"));
            }
            remaining -= 1;
        }
    }
    None
}
/// One `populatePlayerInfo` row.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScoreRow {
    pub name: String,
    pub color: [u8; 4],
    pub score: i32,
    pub counts: [i32; 7],
    pub side_icon: String,
    /// `setObserverWindows`: a white name and StaticTextObserver instead of counts.
    pub observer: bool,
}
/// The score screen's count windows, in `ScoreRow::counts` order.
const COUNTS: [&str; 7] = [
    "StaticTextUnitsBuilt",
    "StaticTextUnitsLost",
    "StaticTextUnitsDestroyed",
    "StaticTextBuildingsBuilt",
    "StaticTextBuildingsLost",
    "StaticTextBuildingsDestroyed",
    "StaticTextResources",
];

/// A combo box's entries: text, color and item data.
type Entries = Vec<(String, [u8; 4], i32)>;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Screen {
    Main,
    /// SkirmishGameOptionsMenu.wnd, or LanGameOptionsMenu.wnd in a LAN game.
    Lobby,
    /// LanLobbyMenu.wnd.
    LanLobby,
    /// NetworkDirectConnect.wnd.
    DirectConnect,
    Score,
    /// SaveLoad.wnd (SLLT_LOAD_ONLY).
    SaveLoad,
    /// ReplayMenu.wnd.
    Replays,
    /// CreditsMenu.wnd.
    Credits,
    /// ChallengeMenu.wnd.
    Challenge,
    /// GameLogic::startNewGame's load screen, up until the game starts.
    Loading,
}
/// The load screen (`getLoadScreen`): MultiplayerLoadScreen for a skirmish,
/// SinglePlayerLoadScreen for a campaign mission. The game starts on the frame after
/// the screen is first drawn, as the original draws it before loading.
struct LoadScreen {
    prefix: &'static str,
    request: Option<Request>,
    drawn: bool,
    /// `GadgetProgressBarSetProgress` of ProgressLoad.
    percent: i32,
    /// `winSetEnabledTextColors` of the player rows (house colors).
    colors: HashMap<String, [[u8; 4]; 2]>,
    /// `winSetEnabledImage(6, ...)` of the progress bars: the house or campaign fill.
    bar_images: HashMap<String, String>,
    /// The screen and windows a failed start returns to.
    back: (Screen, Windows),
}
/// The intro before the shell shows (`GameClient::update` with m_playIntro, then
/// m_afterIntro): `playLogoMovie("EALogoMovie", 5000, 3000)`, then
/// `playMovie("Sizzle")`, each over the whole screen (`W3DDisplay::draw`).
struct Intro {
    stream: crate::movie::Stream,
    sizzle: bool,
    /// Seconds since the movie opened, and since the logo's copyright showed.
    elapsed: f32,
    copyright: Option<f32>,
}
/// SinglePlayerLoadScreen::init's and ChallengeLoadScreen::init's mission movie:
/// `shiftedPercent` and the frames already counted for the progress bar.
struct Briefing {
    stream: crate::movie::Stream,
    shifted: i32,
    counted: usize,
    /// The loop has reached the second last frame; a challenge keeps its last frame.
    done: bool,
}
/// ChallengeLoadScreen's generals: the player's (the campaign's persona) and the
/// mission's opponent.
struct Generals {
    player: crate::campaign::Persona,
    opponent: crate::campaign::Persona,
}
/// ChallengeLoadScreen's `activatePieces` frames.
const FRAME_TITLES_START: usize = 20;
const FRAME_TELETYPE_START: usize = 24;
const FRAME_PORTRAITS_START: usize = 35;
const FRAME_OUTER_CIRCLE_ALPHA_SHOW: usize = 63;
const FRAME_INNER_CIRCLE_ALPHA_SHOW: usize = 74;
const FRAME_INNER_BACKDROP_ALPHA_SHOW: usize = 80;
const FRAME_VS_ANIM_START: usize = 98;
const FRAME_RIGHT_VOICE: usize = 140;
const TELETYPE_UPDATE_FREQ: usize = 2;
#[derive(Debug, Clone, Copy, PartialEq)]
enum MovieUse {
    Sizzle,
    Briefing,
    /// The score screen's `PlayMovieAndBlock` of a campaign's FinalVictoryMovie.
    Final,
}
/// FRAME_FUDGE_ADD.
const FRAME_FUDGE_ADD: i32 = 30;
/// Where a shut-down menu goes once its transitions finish (`TheShell->push/pop`).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Next {
    Lobby,
    LanLobby,
    Main,
    SaveLoad,
    Replays,
    Credits,
    Challenge,
}
/// What a message box's Yes or Ok does.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Then {
    Quit,
    Close,
    /// ReplayMenu's deleteReplay, copyReplay and reallyLoadReplay.
    DeleteReplay,
    CopyReplay,
    LoadReplay,
    /// PopupReplay's reallySaveReplay over the pending file.
    OverwriteReplay,
}
/// PopulateReplayFileListbox's list: the readable replays, the selection and the
/// first shown row.
#[derive(Debug, Clone, Default)]
struct ReplayList {
    entries: Vec<persist::ReplayEntry>,
    selected: Option<usize>,
    scroll: crate::listbox::Scroll,
}
/// PopupReplay.wnd over the score screen: the list, TextEntryReplayName and the
/// frame the "Replay Saved" popup came up.
#[derive(Debug, Clone, Default)]
struct ReplayPopup {
    list: ReplayList,
    name: String,
    saved_at: Option<u32>,
}
/// MainMenu.cpp's statics.
#[derive(Debug, Clone, Default)]
struct MainMenu {
    not_shown: bool,
    first_mouse: Option<[f32; 2]>,
    just_entered: bool,
    delay: i32,
    dont_allow: bool,
    button_pushed: bool,
    campaign_selected: bool,
    /// showLogo's faction group.
    show_logo: Option<&'static str>,
    /// `showSide`'s campaign: the difficulty menu suffix of the chosen faction.
    side: Option<&'static str>,
    /// `startGame`: the campaign starts once the transitions finish.
    start_game: bool,
    /// `launchChallengeMenu`: the difficulty picked goes to the challenge menu.
    launch_challenge: bool,
}
/// ChallengeMenu.cpp's statics.
#[derive(Debug, Clone, Default)]
struct ChallengeMenu {
    /// `initialGadgetDelay` while `justEntered`.
    delay: Option<i32>,
    /// `lastButtonIndex`: the selected general.
    selected: Option<usize>,
    /// The bio's four lines, the characters typed so far and their total.
    bio: [String; 4],
    typed: usize,
    /// `introAudioMagicNumber` and `hasPlayedIntroAudio`.
    intro: i32,
    intro_played: bool,
}
/// One battle honor image in the lobby's ListboxInfo.
#[derive(Debug, Clone, PartialEq)]
struct HonorCell {
    image: &'static str,
    enabled: bool,
    /// BattleHonorTooltip's label.
    tip: String,
    /// The list box cell and the image in it.
    cell: [f32; 4],
    image_rect: [f32; 4],
}
/// The open combo box list: its window and the first shown entry.
#[derive(Debug, Clone, PartialEq)]
struct Dropped {
    window: String,
    scroll: Scroll,
}

pub struct Shell {
    pub bar: ControlBar,
    pub art: Art,
    /// The art changed (a new map preview) and needs uploading.
    pub art_dirty: bool,
    /// The shell map's game runs behind the menus, so no BlankWindow backdrop.
    pub shell_map: bool,
    /// The host is loading the shell map's world.
    pub shell_map_loading: bool,
    handler: Handler,
    w: Windows,
    screen: Screen,
    main: MainMenu,
    /// SkirmishGameOptionsMenu's shutdown: the transition back, then the pop.
    leaving: Option<Next>,
    lobby_entered: Option<i32>,
    select: bool,
    /// SkirmishMapSelectMenu lists the user's maps (RadioButtonUserMaps).
    user_maps: bool,
    /// The map list's selected row and first visible row.
    select_row: usize,
    select_scroll: Scroll,
    slots: [LobbySlot; MAX_SLOTS],
    name: String,
    map: String,
    money: u32,
    superweapon_limit: bool,
    fps: i32,
    dropped: Option<Dropped>,
    /// TextEntryPlayerName has the keyboard focus.
    typing: bool,
    pub maps: Vec<MapInfo>,
    /// DoAnyMapTransfers before a LAN game loads, and its network once done (the
    /// game takes it).
    transfer: Option<transfer::Transfer>,
    pub transferred: Option<crate::playback::Network>,
    map_kinds: MapKinds,
    /// The user map folder (`MapCache::getUserMapDir`), when the VFS has one.
    user_dir: Option<PathBuf>,
    pub factions: Vec<Faction>,
    pub colors: Vec<Color>,
    pub money_choices: Vec<u32>,
    pub stats: Stats,
    score: Option<GameResult>,
    pub options: Option<scene::Options>,
    pub option_defaults: [f32; 3],
    volume_drag: Option<usize>,
    message: Option<(MessageBox, Then)>,
    /// The main menu's SaveLoad.wnd, the replay list and the score screen's popup.
    save_load: Option<saveload::Menu>,
    replays: ReplayList,
    replay_popup: Option<ReplayPopup>,
    /// The file a message box's answer acts on.
    pending: Option<PathBuf>,
    /// The two frames before a load or replay menu fades in (`initialGadgetDelay`).
    menu_entered: Option<i32>,
    /// The map whose preview the art holds, and whether it has one.
    preview: Option<String>,
    preview_found: bool,
    /// The shell frame of the last map list click, for its double click.
    last_click: Option<u32>,
    /// The lobby game running, for the score screen's honors.
    launched: Option<(String, [LobbySlot; MAX_SLOTS])>,
    pub requests: Vec<Request>,
    pub cursor: [f32; 2],
    held: Option<[f32; 2]>,
    /// The window under the mouse at the last move (GBM_MOUSE_ENTERING/LEAVING).
    hot: Option<String>,
    credit: f32,
    /// Seconds since the mouse last moved (`Mouse::m_stillTime`).
    still: f32,
    frame: u32,
    /// Where the options, statistics and written scenario live.
    dir: PathBuf,
    /// Credits.ini as loaded, and the running CreditsManager.
    credits_data: Credits,
    credits: Option<Credits>,
    /// TheCampaignManager, and whether the running game is its mission.
    pub campaigns: crate::campaign::Manager,
    campaign_game: bool,
    /// The single player score screen's Continue ends the campaign
    /// (`buttonIsFinishCampaign`).
    finish_campaign: bool,
    /// TheChallengeGenerals' personas, the menu, and the chosen persona's
    /// PlayerTemplate (`setCurrentPlayerTemplateNum`) for every mission after.
    personas: Vec<crate::campaign::Persona>,
    load_screen: Option<LoadScreen>,
    /// TheVideoPlayer's Video.ini labels; the intro on the whole screen; a movie
    /// label (and its use) waiting for `load_movies`; the single player load
    /// screen's mission movie; a new movie's sound track for the host to play.
    videos: crate::movie::Library,
    intro: Option<Intro>,
    pending_movie: Option<(String, MovieUse)>,
    briefing: Option<Briefing>,
    generals: Option<Box<Generals>>,
    /// ShellGameLoadScreen's first load (`firstLoad`): seconds the TitleScreen with
    /// its legal text has held after the intro.
    title: Option<f32>,
    /// WindowVideoManager: movies playing in windows (WINDOW_PLAY_MOVIE_SHOW_LAST_FRAME),
    /// and those asked for until the host opens them.
    window_movies: Vec<(String, crate::movie::Stream)>,
    pending_windows: Vec<(String, String)>,
    pub movie_audio: Option<crate::mixer::Pcm>,
    challenge: ChallengeMenu,
    challenge_template: Option<String>,
    /// TheLAN with the LAN screens' state, from the Network button until Back.
    lan: Option<Box<lan::Session>>,
}

impl Shell {
    /// The saved LAN address (Options.ini `IPAddress`).
    pub fn saved_lan_ip(&self) -> String {
        saved_lan_ip(&self.dir)
    }
    pub fn load(vfs: &VirtualFileSystem, dir: PathBuf) -> Result<Self, String> {
        let store = rgenerals_scenario::templates::Store::new(vfs).map_err(|e| e.to_string())?;
        let bar = store.shell_bar(vfs);
        let factions = store.factions();
        let colors = store.multiplayer_colors();
        let (money_choices, default_money) = store.starting_money();
        let text = |path: &str| {
            vfs.read(path)
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default()
        };
        let handler = Handler::parse(&text("data/ini/windowtransitions.ini"));
        let mut maps = parse_map_cache(&text("maps/mapcache.ini"), &bar);
        let map_kinds = MapKinds {
            tech: store.names_of_kind("TECH_BUILDING"),
            supply: store.names_of_kind("SUPPLY_SOURCE_ON_PREVIEW"),
        };
        for m in &mut maps {
            m.find_contents(vfs);
        }
        maps.extend(user_maps(vfs, &map_kinds, &bar));
        maps.sort_by(|a, b| a.key.cmp(&b.key));
        let mut extra: Vec<&str> = vec![
            "MutiPlayer_ScoreScreen",
            "UnknownMap",
            "TecBuilding",
            "Cash",
            "Gradient",
            "FrameT",
            "FrameB",
            "FrameL",
            "FrameR",
            "FrameCornerUL",
            "FrameCornerUR",
            "FrameCornerLL",
            "FrameCornerLR",
            "Star-Bronze",
            "Star-Silver",
            "Star-Gold",
            "RedYell_Star",
            // GameInfoWindow's random and observer side icons.
            "GameinfoRANDOM",
            "GameinfoOBSRVR",
        ];
        extra.extend(HONOR_IMAGES);
        let icons: Vec<String> = factions.iter().map(|f| f.side_icon.clone()).collect();
        extra.extend(icons.iter().map(String::as_str));
        // ChallengeMenu's medallions and portraits and the score screen's challenge
        // win/loss art.
        let personas = crate::campaign::personas(store.catalog());
        let mut persona_art: Vec<String> = vec!["GeneralsChallengeWinLoss".into()];
        for p in &personas {
            persona_art.extend([
                p.portrait_small.clone(),
                p.defeated_image.clone(),
                p.victorious_image.clone(),
            ]);
            if let Some(f) = factions.iter().find(|f| f.name == p.template) {
                persona_art.extend(f.medallions.iter().cloned());
            }
        }
        // The load screens' portraits, logos and campaign backgrounds.
        for p in &personas {
            persona_art.push(p.portrait_large.clone());
        }
        persona_art.extend(
            [
                "SAFactionLogoLg_US",
                "SUFactionLogoLg_GLA",
                "SNFactionLogoLg_China",
                "MissionLoad_USA",
                "MissionLoad_GLA",
                "MissionLoad_China",
            ]
            .map(String::from),
        );
        extra.extend(persona_art.iter().map(String::as_str));
        let blank = vec![0u8; (PREVIEW_SIZE * PREVIEW_SIZE * 4) as usize];
        let art = Art::load_with(
            vfs,
            &bar,
            &extra,
            &[(PREVIEW, PREVIEW_SIZE, PREVIEW_SIZE, &blank)],
        )?;
        let mut credits_catalog = rgenerals_assets::data::Catalog::empty();
        if let Ok(bytes) = vfs.read("data/ini/credits.ini")
            && let Err(error) = credits_catalog.load_file(&bytes, "data/ini/credits.ini")
        {
            crate::report!("Credits.ini: {error}");
        }
        let credits_data = Credits::parse(
            credits_catalog
                .of_kind("Credits")
                .map(|b| b.fields.as_slice()),
            |label| scene::bar_label(&bar, label).to_owned(),
        );
        let prefs: Prefs = read_json(&dir.join(PREFS));
        let stats: Stats = read_json(&dir.join(STATS));
        let campaigns = crate::campaign::Manager::load(store.catalog());
        let mut shell = Self {
            bar,
            art,
            art_dirty: true,
            shell_map: false,
            shell_map_loading: false,
            handler,
            w: Windows::default(),
            screen: Screen::Main,
            main: MainMenu::default(),
            leaving: None,
            lobby_entered: None,
            select: false,
            user_maps: false,
            select_row: 0,
            select_scroll: Scroll::default(),
            slots: [LobbySlot::new(SlotState::Closed); MAX_SLOTS],
            name: String::new(),
            map: String::new(),
            money: default_money.unwrap_or(10000),
            superweapon_limit: false,
            fps: 30,
            dropped: None,
            typing: false,
            maps,
            transfer: None,
            transferred: None,
            map_kinds,
            user_dir: vfs.user_maps().map(PathBuf::from),
            factions,
            colors,
            money_choices,
            stats,
            score: None,
            options: None,
            option_defaults: [1.0; 3],
            volume_drag: None,
            message: None,
            save_load: None,
            replays: ReplayList::default(),
            replay_popup: None,
            pending: None,
            menu_entered: None,
            preview: None,
            preview_found: false,
            last_click: None,
            launched: None,
            requests: vec![],
            cursor: [-1.0; 2],
            held: None,
            hot: None,
            credit: 0.0,
            still: 0.0,
            frame: 0,
            dir,
            credits_data,
            credits: None,
            campaigns,
            campaign_game: false,
            finish_campaign: false,
            personas,
            challenge: ChallengeMenu::default(),
            challenge_template: None,
            lan: None,
            load_screen: None,
            videos: crate::movie::Library::load(vfs),
            intro: None,
            pending_movie: None,
            briefing: None,
            generals: None,
            title: None,
            window_movies: Vec::new(),
            pending_windows: Vec::new(),
            movie_audio: None,
        };
        shell.apply_prefs(&prefs);
        shell.enter_main(true);
        Ok(shell)
    }
    fn skin(&self, cursor: [f32; 2]) -> Skin<'_> {
        Skin {
            bar: &self.bar,
            art: Some(&self.art),
            cursor,
            held: self.held.filter(|&p| !self.over_list(p)),
        }
    }
    /// The open combo box list covers `at` (its modal list box takes the mouse).
    fn over_list(&self, at: [f32; 2]) -> bool {
        let Some(d) = &self.dropped else {
            return false;
        };
        let short = d.window.rsplit(':').next().unwrap_or_default();
        let entries = self.combo(short).map_or(0, |e| e.0.len());
        bar_window(&self.bar, &d.window)
            .is_some_and(|w| inside(at, combo_rect(&self.bar, w, entries).0))
    }
    fn sound(&mut self, name: &str) {
        self.requests.push(Request::Sound(name.to_owned()));
    }
    fn hide(&mut self, name: &str, hidden: bool) {
        self.w.hide(name, hidden);
    }
    /// `winIsHidden` of the window or any parent.
    fn shown(&self, index: usize) -> bool {
        let mut at = Some(index);
        while let Some(i) = at {
            let win = &self.bar.windows[i];
            if self
                .w
                .hidden
                .get(&win.name)
                .copied()
                .unwrap_or_else(|| win.has("HIDDEN"))
            {
                return false;
            }
            at = win.parent;
        }
        true
    }
    fn set_group(&mut self, name: &str, immediate: bool) {
        self.handler
            .set_group(name, immediate, &self.bar, &mut self.w);
    }
    fn reverse(&mut self, name: &str) {
        self.handler.reverse(name, &self.bar, &mut self.w);
    }
    fn remove(&mut self, name: &str) {
        self.handler.remove(name, false, &mut self.w);
    }

    // ----- Main menu (MainMenu.cpp) -----

    /// MainMenuInit: the drop-downs and faction logos hidden; the first run fades the
    /// whole screen in and waits for the mouse or a key, later entries fade the logo
    /// and the main drop-down in after two frames.
    fn enter_main(&mut self, first: bool) {
        self.screen = Screen::Main;
        self.w = Windows::default();
        for name in [
            "MapBorder",
            "MapBorder1",
            "MapBorder2",
            "MapBorder3",
            "MapBorder4",
        ] {
            self.hide(&format!("{MAIN}{name}"), true);
        }
        for side in ["Training", "Skirmish", "US", "GLA", "China"] {
            for size in ["", "Small", "Medium"] {
                self.hide(&format!("{MAIN}WinFaction{side}{size}"), true);
            }
        }
        self.hide(&format!("{MAIN}WinGrowMarker"), true);
        for button in [
            "ButtonUSARecentSave",
            "ButtonUSALoadGame",
            "ButtonGLARecentSave",
            "ButtonGLALoadGame",
            "ButtonChinaRecentSave",
            "ButtonChinaLoadGame",
        ] {
            self.hide(&format!("{MAIN}{button}"), true);
        }
        self.main = MainMenu::default();
        if first {
            self.hide(&format!("{MAIN}MainMenuRuler"), true);
            self.main.not_shown = true;
            self.reverse("FadeWholeScreen");
        } else {
            self.main.just_entered = true;
            self.main.delay = 2;
        }
    }
    /// The first run's GWM_MOUSE_POS (more than 20 pixels moved) or GWM_CHAR.
    fn reveal_main(&mut self) {
        if !self.main.not_shown {
            return;
        }
        self.main.delay = 1;
        self.hide(&format!("{MAIN}MapBorder2"), false);
        self.set_group("MainMenuFade", true);
        self.set_group("MainMenuDefaultMenu", false);
        self.main.not_shown = false;
    }
    fn main_update(&mut self) {
        let m = &mut self.main;
        if m.just_entered {
            if m.delay == 1 {
                m.delay = 2;
                m.just_entered = false;
                self.set_group("MainMenuDefaultMenuLogoFade", false);
            } else {
                m.delay -= 1;
            }
        }
        if self.main.dont_allow && self.handler.finished() {
            self.main.dont_allow = false;
        }
        if let Some(group) = self.main.show_logo
            && !self.main.dont_allow
        {
            self.set_group(group, false);
            self.main.show_logo = None;
        }
        // MainMenuUpdate: startGame once the shell's animations and transitions end.
        if self.main.start_game && self.handler.finished() {
            self.main.start_game = false;
            self.start_campaign_game();
            return;
        }
        if self.handler.finished() {
            match self.leaving {
                Some(Next::Lobby) => self.enter_lobby(),
                Some(Next::LanLobby) => self.enter_lan_lobby(),
                Some(Next::SaveLoad) => self.enter_save_load(),
                Some(Next::Replays) => self.enter_replays(),
                Some(Next::Credits) => self.enter_credits(),
                Some(Next::Challenge) => self.enter_challenge(),
                _ => return,
            }
            self.leaving = None;
        }
    }
    /// GBM_MOUSE_ENTERING/LEAVING of the Skirmish and campaign faction buttons.
    fn main_hover(&mut self, name: &str, entering: bool) {
        let group = match name {
            "ButtonSkirmish" => "MainMenuFactionSkirmish",
            "ButtonUSA" => "MainMenuFactionUS",
            "ButtonGLA" => "MainMenuFactionGLA",
            "ButtonChina" => "MainMenuFactionChina",
            // "we'll just use the training logo anim for now"
            "ButtonChallenge" => "MainMenuFactionTraining",
            _ => return,
        };
        let m = &mut self.main;
        if entering {
            if m.dont_allow && !m.campaign_selected {
                m.show_logo = Some(group);
            }
            if m.campaign_selected || m.dont_allow {
                return;
            }
            self.set_group(group, false);
        } else {
            if m.dont_allow && !m.campaign_selected && m.show_logo.is_some() {
                m.show_logo = None;
            }
            if m.campaign_selected || m.dont_allow {
                return;
            }
            self.reverse(group);
        }
    }
    fn main_button(&mut self, name: &str) {
        if self.main.button_pushed {
            return;
        }
        // Click slop during transitions must not unset the toggle; only the
        // difficulty buttons act on it.
        if self.handler.finished() && !matches!(name, "ButtonEasy" | "ButtonMedium" | "ButtonHard")
        {
            self.main.launch_challenge = false;
        }
        let border = |i: &str| format!("{MAIN}MapBorder{i}");
        match name {
            "ButtonSinglePlayer" => {
                if self.main.dont_allow {
                    return;
                }
                self.main.dont_allow = true;
                self.hide(&border(""), false);
                self.remove("MainMenuDefaultMenu");
                self.reverse("MainMenuDefaultMenuBack");
                self.set_group("MainMenuSinglePlayerMenu", false);
            }
            "ButtonSingleBack" => {
                if self.main.campaign_selected || self.main.dont_allow {
                    return;
                }
                self.hide(&border("2"), false);
                self.remove("MainMenuSinglePlayerMenu");
                self.reverse("MainMenuSinglePlayerMenuBack");
                self.set_group("MainMenuDefaultMenu", false);
                self.main.dont_allow = true;
            }
            "ButtonMultiplayer" => {
                if self.main.dont_allow {
                    return;
                }
                self.main.dont_allow = true;
                self.hide(&border("1"), false);
                self.remove("MainMenuDefaultMenu");
                self.reverse("MainMenuDefaultMenuBack");
                self.set_group("MainMenuMultiPlayerMenu", false);
            }
            "ButtonMultiBack" => {
                if self.main.dont_allow {
                    return;
                }
                self.main.dont_allow = true;
                self.hide(&border("2"), false);
                self.remove("MainMenuMultiPlayerMenu");
                self.reverse("MainMenuMultiPlayerMenuReverse");
                self.set_group("MainMenuDefaultMenu", false);
            }
            "ButtonLoadReplay" => {
                if self.main.dont_allow {
                    return;
                }
                self.main.dont_allow = true;
                self.hide(&border("3"), false);
                self.remove("MainMenuDefaultMenu");
                self.reverse("MainMenuDefaultMenuBack");
                self.set_group("MainMenuLoadReplayMenu", false);
            }
            "ButtonLoadReplayBack" => {
                if self.main.dont_allow {
                    return;
                }
                self.main.dont_allow = true;
                self.hide(&border("2"), false);
                self.remove("MainMenuLoadReplayMenu");
                self.reverse("MainMenuLoadReplayMenuBack");
                self.set_group("MainMenuDefaultMenu", false);
            }
            "ButtonLoadGame" | "ButtonReplay" => {
                // TheShell->push of SaveLoad.wnd or ReplayMenu.wnd once the load/replay
                // drop-down has gone.
                if self.main.dont_allow {
                    return;
                }
                self.main.dont_allow = true;
                self.main.button_pushed = true;
                self.hide(&border("3"), false);
                self.reverse("MainMenuLoadReplayMenuBackTransition");
                self.leaving = Some(if name == "ButtonLoadGame" {
                    Next::SaveLoad
                } else {
                    Next::Replays
                });
            }
            "ButtonNetwork" => {
                if self.main.dont_allow {
                    return;
                }
                self.main.dont_allow = true;
                self.main.button_pushed = true;
                self.hide(&border("1"), false);
                self.reverse("MainMenuMultiPlayerMenuTransitionToNext");
                self.leaving = Some(Next::LanLobby);
            }
            "ButtonSkirmish" => {
                self.main.button_pushed = true;
                self.main.campaign_selected = true;
                self.hide(&border(""), false);
                self.remove("MainMenuFactionSkirmish");
                self.reverse("MainMenuSinglePlayerMenuBackSkirmish");
                self.leaving = Some(Next::Lobby);
            }
            "ButtonUSA" | "ButtonGLA" | "ButtonChina" => {
                if self.main.campaign_selected || self.main.dont_allow {
                    return;
                }
                let &(_, campaign, side) = CAMPAIGN_SIDES.iter().find(|s| s.0 == name).unwrap();
                self.campaigns.set_campaign(campaign);
                let logo = format!("MainMenuFaction{side}");
                self.set_group(&logo, false);
                self.handler.remove(&logo, true, &mut self.w);
                self.hide(&format!("{MAIN}WinFaction{side}"), true);
                self.reverse(&format!("MainMenuSinglePlayerMenuBack{side}"));
                self.set_group(&format!("MainMenuDifficultyMenu{side}"), false);
                self.main.campaign_selected = true;
                self.main.show_logo = None;
                self.main.side = Some(side);
            }
            "ButtonChallenge" => {
                if self.main.campaign_selected || self.main.dont_allow {
                    return;
                }
                // Set up for the difficulty select into the challenge menu.
                self.set_group("MainMenuFactionTraining", false);
                self.hide(&format!("{MAIN}WinFactionTraining"), true);
                self.reverse("MainMenuSinglePlayerMenuBackTraining");
                self.set_group("MainMenuDifficultyMenuTraining", false);
                self.main.campaign_selected = true;
                self.main.show_logo = None;
                self.main.side = Some("Training");
                self.main.launch_challenge = true;
            }
            "ButtonEasy" | "ButtonMedium" | "ButtonHard" => {
                if self.main.dont_allow {
                    return;
                }
                // prepareCampaignGame: setGlobalDifficulty, then setupGameStart.
                use rgenerals_sim::scripts::Difficulty;
                self.campaigns.difficulty = match name {
                    "ButtonEasy" => Difficulty::Easy,
                    "ButtonMedium" => Difficulty::Normal,
                    _ => Difficulty::Hard,
                };
                self.campaigns.rank_points = 0;
                self.main.dont_allow = true;
                self.main.button_pushed = false;
                self.reverse("MainMenuDifficultyMenuBack");
                if self.main.launch_challenge {
                    // TheShell->push of ChallengeMenu.wnd.
                    self.main.campaign_selected = true;
                    self.reverse("MainMenuDifficultyMenuTraining");
                    self.leaving = Some(Next::Challenge);
                } else {
                    self.main.start_game = true;
                    self.set_group("FadeWholeScreen", false);
                }
            }
            "ButtonDiffBack" => {
                if self.main.dont_allow {
                    return;
                }
                self.main.dont_allow = true;
                self.campaigns.set_campaign("");
                // diffReverseSide.
                if let Some(side) = self.main.side {
                    let back = if side == "US" { "USA" } else { side };
                    self.reverse(&format!("MainMenuDifficultyMenu{side}Back"));
                    self.set_group(&format!("MainMenuSinglePlayer{back}MenuFromDiff"), false);
                }
                self.main.campaign_selected = false;
            }
            "ButtonCredits" => {
                // TheShell->push of CreditsMenu.wnd once the main drop-down has gone.
                if self.main.dont_allow {
                    return;
                }
                self.main.dont_allow = true;
                self.main.button_pushed = true;
                self.hide(&border(""), false);
                self.reverse("MainMenuDefaultMenu");
                self.leaving = Some(Next::Credits);
            }
            "ButtonOptions" => {
                if self.main.dont_allow {
                    return;
                }
                self.main.dont_allow = true;
                self.requests.push(Request::Options);
            }
            "ButtonExit" => {
                self.message = Some((
                    MessageBox::new(
                        &self.bar,
                        true,
                        "GUI:QuitPopupTitle",
                        "GUI:QuitPopupMessage",
                        true,
                    ),
                    Then::Quit,
                ));
            }
            _ => {}
        }
    }

    // ----- Skirmish lobby (SkirmishGameOptionsMenu.cpp) -----

    fn apply_prefs(&mut self, prefs: &Prefs) {
        // SkirmishGameOptionsMenuInit: slot 0 is the local player, slot 1 an AI by
        // the career wins, then the saved slot list.
        let player = if prefs.name.is_empty() {
            bar_label(&self.bar, "GUI:Player").to_owned()
        } else {
            prefs.name.clone()
        };
        self.name = player;
        self.slots = [LobbySlot::new(SlotState::Open); MAX_SLOTS];
        self.slots[0] = LobbySlot::new(SlotState::Player);
        let wins = self.stats.wins;
        self.slots[1] = LobbySlot::new(if wins > 10 {
            SlotState::HardAi
        } else if wins > 5 {
            SlotState::MediumAi
        } else {
            SlotState::EasyAi
        });
        for (i, s) in prefs.slots.iter().enumerate().take(MAX_SLOTS) {
            if i == 0 {
                let mut s = *s;
                s.state = SlotState::Player;
                self.slots[0] = s;
            } else if s.state != SlotState::Player {
                self.slots[i] = *s;
            }
        }
        let colors = self.colors.len() as i32;
        let templates = self.factions.len() as i32;
        for s in &mut self.slots {
            if s.color >= colors {
                s.color = -1;
            }
            if s.template >= templates
                || (s.template >= 0 && !self.factions[s.template as usize].playable())
            {
                s.template = -1;
            }
        }
        self.map = if self
            .maps
            .iter()
            .any(|m| m.key == prefs.map && m.multiplayer)
        {
            prefs.map.clone()
        } else {
            // getDefaultMap: the first multiplayer map in the cache.
            self.maps
                .iter()
                .find(|m| m.multiplayer)
                .map_or_else(String::new, |m| m.key.clone())
        };
        if let Some(money) = prefs.money.filter(|m| self.money_choices.contains(m)) {
            self.money = money;
        }
        self.superweapon_limit = prefs.superweapon_limit;
        self.fps = prefs.fps.clamp(15, 61);
    }
    fn prefs(&self) -> Prefs {
        Prefs {
            name: self.name.clone(),
            slots: self.slots.to_vec(),
            map: self.map.clone(),
            money: Some(self.money),
            superweapon_limit: self.superweapon_limit,
            fps: self.fps,
        }
    }
    fn enter_lobby(&mut self) {
        self.screen = Screen::Lobby;
        self.w = Windows::default();
        self.select = false;
        self.dropped = None;
        self.typing = false;
        self.lobby_entered = Some(2);
        // populateSkirmishBattleHonors' career numbers.
        let s = &self.stats;
        for (name, value) in [
            ("StaticTextStreakValue", s.streak),
            ("StaticTextBestStreakValue", s.best_streak),
            ("StaticTextWinsValue", s.wins),
            ("StaticTextLossesValue", s.losses),
        ] {
            self.w
                .text
                .insert(format!("{LOBBY}{name}"), value.to_string());
        }
    }
    fn map_info(&self) -> Option<&MapInfo> {
        self.maps.iter().find(|m| m.key == self.map)
    }
    fn lobby_update(&mut self) {
        if let Some(delay) = &mut self.lobby_entered {
            if *delay <= 1 {
                self.lobby_entered = None;
                let group = match (self.screen, self.lan.is_some()) {
                    (Screen::LanLobby, _) => "LanLobbyFade",
                    (Screen::DirectConnect, _) => "NetworkDirectConnectFade",
                    (_, true) => "LanGameOptionsFade",
                    _ => "SkirmishGameOptionsMenuFade",
                };
                self.set_group(group, false);
            } else {
                *delay -= 1;
            }
        }
        if self.leaving == Some(Next::Main) && self.handler.finished() {
            self.leaving = None;
            self.enter_main(false);
        }
    }
    /// The Back button and Escape (SkirmishGameOptionsMenuShutdown).
    fn leave_lobby(&mut self) {
        if self.leaving.is_some() {
            return;
        }
        if self.lan.is_some() {
            self.lan_back();
            return;
        }
        write_json(&self.dir, PREFS, &self.prefs());
        self.dropped = None;
        self.typing = false;
        self.reverse("SkirmishGameOptionsMenuFade");
        self.leaving = Some(Next::Main);
    }
    fn player_entries(&self, index: usize) -> Entries {
        let white = [255; 4];
        let mut entries = vec![];
        if let Some(name) = self.lan_player_name(index) {
            entries.push((name, white, SlotState::Player as i32));
        }
        for (label, state) in [
            ("GUI:Open", SlotState::Open),
            ("GUI:Closed", SlotState::Closed),
            ("GUI:EasyAI", SlotState::EasyAi),
            ("GUI:MediumAI", SlotState::MediumAi),
            ("GUI:HardAI", SlotState::HardAi),
        ] {
            entries.push((bar_label(&self.bar, label).to_owned(), white, state as i32));
        }
        let _ = index;
        entries
    }
    /// PopulateColorComboBox: `???`, then the colors no other slot holds.
    fn color_entries(&self, index: usize) -> Entries {
        let mut entries = vec![(bar_label(&self.bar, "GUI:???").to_owned(), [255; 4], -1)];
        for (c, color) in self.colors.iter().enumerate() {
            let taken = self
                .slots
                .iter()
                .enumerate()
                .any(|(i, s)| i != index && s.color == c as i32);
            if !taken {
                let [r, g, b] = color.rgb.map(|v| v.clamp(0, 255) as u8);
                entries.push((
                    bar_label(&self.bar, &color.tooltip).to_owned(),
                    [r, g, b, 255],
                    c as i32,
                ));
            }
        }
        entries
    }
    /// PopulatePlayerTemplateComboBox: Random, then one entry a side.
    fn template_entries(&self) -> Entries {
        let mut entries = vec![(bar_label(&self.bar, "GUI:Random").to_owned(), [255; 4], -1)];
        let mut seen = vec![];
        for (i, f) in self.factions.iter().enumerate() {
            if !f.playable() || seen.contains(&&f.side) {
                continue;
            }
            seen.push(&f.side);
            let label = format!("SIDE:{}", f.side);
            entries.push((bar_label(&self.bar, &label).to_owned(), [255; 4], i as i32));
        }
        entries
    }
    fn team_entries(&self) -> Entries {
        let mut entries = vec![(bar_label(&self.bar, "Team:0").to_owned(), [255; 4], -1)];
        for t in 1..=4 {
            let label = format!("Team:{t}");
            entries.push((bar_label(&self.bar, &label).to_owned(), [255; 4], t - 1));
        }
        entries
    }
    fn money_entries(&self) -> Entries {
        self.money_choices
            .iter()
            .map(|&m| {
                // formatMoneyForStartingCashComboBox.
                let text = crate::ingame::format(
                    bar_label(&self.bar, "GUI:StartingMoneyFormat"),
                    &[crate::ingame::Arg::Num(f64::from(m))],
                );
                (text, [255; 4], m as i32)
            })
            .collect()
    }
    /// A lobby combo box's entries and its selected item data.
    fn combo(&self, short: &str) -> Option<(Entries, i32)> {
        if short == "ComboboxRemoteIP" {
            return self.remote_combo();
        }
        if short == "ComboBoxStartingCash" {
            return Some((self.money_entries(), self.money as i32));
        }
        let digit = |prefix: &str| {
            short
                .strip_prefix(prefix)
                .and_then(|d| d.parse::<usize>().ok())
                .filter(|&i| i < MAX_SLOTS)
        };
        if let Some(i) = digit("ComboBoxPlayerTemplate") {
            let mut entries = self.template_entries();
            entries.extend(self.lan_observer_entry(i));
            return Some((entries, self.slots[i].template));
        }
        if let Some(i) = digit("ComboBoxPlayer") {
            return Some((self.player_entries(i), self.slots[i].state as i32));
        }
        if let Some(i) = digit("ComboBoxColor") {
            return Some((self.color_entries(i), self.slots[i].color));
        }
        if let Some(i) = digit("ComboBoxTeam") {
            return Some((self.team_entries(), self.slots[i].team));
        }
        None
    }
    /// GCM_SELECTED: handlePlayerSelection, handleColorSelection,
    /// handlePlayerTemplateSelection, handleTeamSelection, handleStartingCashSelection.
    fn combo_selected(&mut self, short: &str, data: i32) {
        if self.lan.is_some() {
            self.lan_combo_selected(short, data);
            return;
        }
        if short == "ComboBoxStartingCash" {
            self.money = data as u32;
            return;
        }
        let digit = |prefix: &str| {
            short
                .strip_prefix(prefix)
                .and_then(|d| d.parse::<usize>().ok())
                .filter(|&i| i < MAX_SLOTS)
        };
        if let Some(i) = digit("ComboBoxPlayerTemplate") {
            self.slots[i].template = data;
        } else if let Some(i) = digit("ComboBoxPlayer") {
            if i == 0 {
                return;
            }
            let state = [
                SlotState::Open,
                SlotState::Closed,
                SlotState::EasyAi,
                SlotState::MediumAi,
                SlotState::HardAi,
            ][data.clamp(0, 4) as usize];
            self.slots[i].set_state(state);
        } else if let Some(i) = digit("ComboBoxColor") {
            let taken = data >= 0
                && self
                    .slots
                    .iter()
                    .enumerate()
                    .any(|(j, s)| j != i && s.color == data);
            if !taken {
                self.slots[i].color = data;
            }
        } else if let Some(i) = digit("ComboBoxTeam") {
            self.slots[i].team = data;
        }
    }
    /// The slot's controls are enabled (UpdateSlotList's EnableAcceptControls: the
    /// local slot and AI slots).
    fn slot_enabled(&self, i: usize) -> bool {
        if self.lan.is_some() {
            return self.lan_slot_enabled(i);
        }
        i == 0 || self.slots[i].ai()
    }
    /// The start position button clicks (GBM_SELECTED and GBM_SELECTED_RIGHT).
    fn start_clicked(&mut self, spot: i32, right: bool) {
        let holder = self.slots.iter().position(|s| s.start == spot);
        // getNextSelectablePlayer: the local slot, or an AI slot the host controls.
        let (local, host) = (self.local_slot(), self.lan.is_none() || self.lan_host());
        let mine = |slots: &[LobbySlot; MAX_SLOTS], j: usize| j == local || (host && slots[j].ai());
        let next = |slots: &[LobbySlot; MAX_SLOTS], from: usize| {
            (from..MAX_SLOTS).find(|&j| slots[j].start == -1 && mine(slots, j))
        };
        match holder {
            Some(j) if mine(&self.slots, j) => {
                self.take_start(j, -1);
                if !right && let Some(n) = next(&self.slots, j + 1) {
                    self.take_start(n, spot);
                }
            }
            Some(_) => {}
            None if !right => {
                let n = next(&self.slots, 0).unwrap_or(local);
                self.take_start(n, spot);
            }
            None => {}
        }
    }
    /// handleStartPositionSelection.
    fn take_start(&mut self, index: usize, spot: i32) {
        if self.lan.is_some() {
            self.lan_select(index, rgenerals_scenario::lan::Choice::StartPos, spot);
            return;
        }
        if spot == -1 {
            self.slots[index].start = -1;
            return;
        }
        if self
            .slots
            .iter()
            .enumerate()
            .all(|(i, s)| i == index || s.start != spot)
        {
            self.slots[index].start = spot;
        }
    }
    /// startPressed: more players than the map's start spots refuse to start.
    fn start_pressed(&mut self) {
        let players = self.slots.iter().filter(|s| s.occupied()).count();
        let Some(map) = self.map_info().cloned() else {
            self.message = Some((
                MessageBox::new(
                    &self.bar,
                    false,
                    "GUI:ErrorStartingGame",
                    "GUI:CantFindMap",
                    false,
                ),
                Then::Close,
            ));
            return;
        };
        if players > map.players {
            let mut message = MessageBox::new(
                &self.bar,
                false,
                "GUI:ErrorStartingGame",
                "GUI:TooManyPlayers",
                false,
            );
            message.message = crate::ingame::format(
                bar_label(&self.bar, "GUI:TooManyPlayers"),
                &[crate::ingame::Arg::Num(map.players as f64)],
            );
            self.message = Some((message, Then::Close));
            return;
        }
        write_json(&self.dir, PREFS, &self.prefs());
        match self.write_scenario(&map) {
            Ok((path, seed)) => {
                // reallyDoStart: the slider's FPS limit, none past 60, at least 15.
                let fps = if self.fps > NO_FPS_LIMIT {
                    1000
                } else {
                    self.fps.max(15)
                };
                self.launched = Some((map.key.clone(), self.slots));
                let request = Request::Start {
                    scenario: path,
                    fps: fps as u32,
                    network: None,
                };
                self.enter_multiplayer_load(request, &map, seed);
            }
            Err(error) => crate::report!("Skirmish scenario: {error}"),
        }
    }
    /// The host could not prepare the written scenario (an unported boundary of the
    /// chosen sides or map): the lobby stays, with the error in the startPressed
    /// message box.
    pub fn start_failed(&mut self, error: &str) {
        self.launched = None;
        if let Some(load) = self.load_screen.take() {
            (self.screen, self.w) = load.back;
        }
        let mut message = MessageBox::new(&self.bar, false, "GUI:ErrorStartingGame", "", false);
        message.message = error.to_owned();
        self.message = Some((message, Then::Close));
    }
    /// The lobby as a skirmish scenario (GameInfo for GameLogic::startNewGame), the
    /// random choices left for the loader's `lobby::resolve`.
    fn write_scenario(&self, map: &MapInfo) -> Result<(PathBuf, u32), String> {
        let players: Vec<rgenerals_scenario::Slot> = self
            .slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.occupied())
            .map(|(i, s)| rgenerals_scenario::Slot {
                player: i as u32 + 1,
                name: (i == 0).then(|| self.name.clone()),
                template: (s.template >= 0)
                    .then(|| self.factions[s.template as usize].name.clone()),
                start: (s.start >= 0).then(|| s.start as u32 + 1),
                color: (s.color >= 0).then_some(s.color as usize),
                ai: s.ai(),
                difficulty: s.difficulty(),
                team: (s.team >= 0).then_some(s.team),
            })
            .collect();
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_millis() as u32);
        let scenario = serde_json::json!({
            "schema_version": 2,
            "rules": "zero_hour_1_04_source_subset_v1",
            "seed": seed,
            "terrain": { "map": map.path(), "active_boundary": 0 },
            "skirmish": {
                "money": self.money,
                "players": players,
                "superweapon_limit": self.superweapon_limit,
            },
            "objects": [],
            "map_objects": true,
            "tick_limit": 432000,
            "messages": [],
        });

        let path = self.dir.join(SCENARIO);
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let bytes = serde_json::to_vec_pretty(&scenario).map_err(|e| e.to_string())?;
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        Ok((path, seed))
    }
    /// positionStartSpots/positionStartSpotControls: the map's start buttons at their
    /// map positions (relative to MapWindow; the overlap nudge compares them with the
    /// earlier buttons' screen positions, as the original does).
    fn start_rects(&self, prefix: &str, map_window: &str) -> Vec<Option<[f32; 4]>> {
        let map = if canonical(prefix) == SELECT {
            self.select_map()
        } else {
            self.map_info()
        };
        let mut rects: Vec<Option<[f32; 4]>> = vec![None; MAX_SLOTS];
        let (Some(map), Some(window)) =
            (map, bar_window(&self.bar, &format!("{prefix}{map_window}")))
        else {
            return rects;
        };
        let [wx, wy, ww, wh] = rect(window);
        let [ul, lr] = draw_positions([0.0, 0.0, ww, wh], map.extent);
        let (small_w, small_h) = (lr[0] - ul[0], lr[1] - ul[1]);
        let mut screen: Vec<[f32; 2]> = vec![];
        for (i, start) in map.starts.iter().enumerate().take(MAX_SLOTS) {
            let Some(button) = bar_window(&self.bar, &format!("{prefix}ButtonMapStartPosition{i}"))
            else {
                continue;
            };
            let [bx, by, bw, bh] = rect(button);
            let [lx, ly, hx, hy] = map.extent;
            let px = (start[0] - lx) / (hx - lx);
            let py = (start[1] - ly) / (hy - ly);
            let mut x = (px * small_w).trunc() - (bw / 2.0).trunc() + ul[0];
            let mut y = ((1.0 - py) * small_h).trunc() - (bh / 2.0).trunc() + ul[1];
            x = x.trunc();
            y = y.trunc();
            for j in 0..i {
                let [tx, ty] = screen.get(j).copied().unwrap_or([bx, by]);
                if x > tx && x < tx + bw && y > ty && y < ty + bh {
                    let right = tx + bw - x;
                    let bottom = ty + bh - y;
                    if right < bottom {
                        x = tx + bw + 1.0;
                    } else if bottom < right {
                        y = ty + bh + 1.0;
                    } else {
                        x = tx + bw + 1.0;
                        y = ty + bh + 1.0;
                    }
                }
            }
            screen.push([wx + x, wy + y]);
            rects[i] = Some([wx + x, wy + y, bw, bh]);
        }
        rects
    }
    /// The map the preview shows: the map list's selection, else the lobby's map.
    fn select_map(&self) -> Option<&MapInfo> {
        if self.select {
            self.map_rows().get(self.select_row).copied()
        } else {
            self.map_info()
        }
    }
    /// The map select's list: the system multiplayer maps, or with RadioButtonUserMaps
    /// the user's maps: in SkirmishMapSelectMenu its single player maps followed by its
    /// multiplayer ones, in LanMapSelectMenu only the multiplayer ones.
    fn map_rows(&self) -> Vec<&MapInfo> {
        if !self.user_maps {
            self.map_group("maps\\", true)
        } else if self.lan.is_some() {
            self.map_group(USER_MAPS, true)
        } else {
            let mut rows = self.map_group(USER_MAPS, false);
            rows.extend(self.map_group(USER_MAPS, true));
            rows
        }
    }
    /// populateMapListboxNoReset: the maps under `dir` with that multiplayer flag,
    /// grouped by start spots, each group sorted by display name without case (equal
    /// names keep the last), Armored Fury and Scorched Earth left out.
    fn map_group(&self, dir: &str, multiplayer: bool) -> Vec<&MapInfo> {
        let mut rows = vec![];
        let most = self.maps.iter().map(|m| m.players).max().unwrap_or(0);
        for players in 0..=most {
            let mut group: BTreeMap<String, &MapInfo> = BTreeMap::new();
            for m in self.maps.iter().filter(|m| m.players == players) {
                group.insert(m.display.to_lowercase(), m);
            }
            for m in group.into_values() {
                if m.key == "maps\\armored fury\\armored fury.map"
                    || m.key == "maps\\scorched earth\\scorched earth.map"
                {
                    continue;
                }
                if m.key.starts_with(dir) && m.multiplayer == multiplayer && !m.display.is_empty() {
                    rows.push(m);
                }
            }
        }
        rows
    }
    /// The map list's star (column 0) by the endurance medals won on the map.
    fn map_star(&self, map: &MapInfo) -> Option<&'static str> {
        let [easy, medium, hard] = [0, 1, 2].map(|i| self.stats.endurance(&map.key, i));
        if hard > 0 {
            Some(if hard == map.players as i32 - 1 {
                "RedYell_Star"
            } else {
                "Star-Gold"
            })
        } else if medium > 0 {
            Some("Star-Silver")
        } else if easy > 0 {
            Some("Star-Bronze")
        } else {
            None
        }
    }
    /// `MapCache::updateCache`: the user map folder read again (a map added since,
    /// or received in a map transfer, joins the cache), and TheLAN's map list.
    pub(super) fn update_cache(&mut self) {
        let Some(dir) = &self.user_dir else {
            return;
        };
        let mut vfs = VirtualFileSystem::empty();
        vfs.set_user_maps(dir.clone());
        let user = user_maps(&vfs, &self.map_kinds, &self.bar);
        self.maps.retain(|m| m.official);
        self.maps.extend(user);
        self.maps.sort_by(|a, b| a.key.cmp(&b.key));
        self.lan_maps();
    }
    /// SkirmishMapSelectMenuInit: hides the lobby's map controls, selects the current
    /// map's row.
    fn open_select(&mut self) {
        self.update_cache();
        self.select = true;
        self.dropped = None;
        self.typing = false;
        // The current map's folder picks the radio button (`m_isOfficial`), else
        // LANPreferences' UseSystemMapDir.
        self.user_maps = match self.map_info() {
            Some(m) => !m.official,
            None => self.lan.as_ref().is_some_and(|s| s.prefs.user_maps),
        };
        self.select_list();
    }
    /// populateMapListbox's selection: the current map's row, else the first, scrolled
    /// into view.
    fn select_list(&mut self) {
        let rows = self.map_rows();
        self.select_row = rows.iter().position(|m| m.key == self.map).unwrap_or(0);
        let visible = self.list_visible(&format!("{}ListboxMap", self.select_prefix()));
        self.select_scroll = Scroll::default();
        if self.select_row >= visible
            && let Some(g) = self.map_geometry()
        {
            let top = self.select_row.saturating_sub((visible / 2).max(1));
            self.select_scroll.show(&g, top);
        }
    }
    fn close_select(&mut self, accept: bool) {
        if self.lan.is_some() {
            if accept && let Some(map) = self.map_rows().get(self.select_row).map(|m| m.path()) {
                self.lan_select_map(&map);
            }
            self.select = false;
            return;
        }
        if accept && let Some(map) = self.map_rows().get(self.select_row).map(|m| m.key.clone()) {
            if map != self.map {
                for s in &mut self.slots {
                    s.start = -1;
                }
            }
            self.map = map;
        }
        self.select = false;
    }
    /// The lobby windows SkirmishMapSelectMenu hides (`ShowUnderlyingGUIElements`).
    fn under_select(short: &str) -> bool {
        matches!(
            short,
            "MapWindow"
                | "StaticTextTeam"
                | "StaticTextFaction"
                | "StaticTextColor"
                | "TextEntryMapDisplay"
                | "ButtonSelectMap"
                | "ButtonStart"
                | "StaticTextMapPreview"
        ) || short.starts_with("ComboBoxTeam")
            || short.starts_with("ComboBoxColor")
            || short.starts_with("ComboBoxPlayerTemplate")
    }
    /// Writes the shown map's preview TGA into the art (getMapPreviewImage), or
    /// nothing when it has none (UnknownMap draws instead).
    pub fn load_preview(&mut self, vfs: &VirtualFileSystem) {
        let Some(map) = self.select_map().map(|m| m.key.clone()) else {
            return;
        };
        if self.preview.as_deref() == Some(map.as_str()) {
            return;
        }
        let path = format!("{}.tga", map.trim_end_matches(".map").replace('\\', "/"));
        let image = vfs
            .read(&path)
            .ok()
            .and_then(|b| rgenerals_assets::texture::decode_tga(&b).ok())
            .filter(|i| i.width == PREVIEW_SIZE && i.height == PREVIEW_SIZE);
        self.preview_found = image.is_some();
        if let Some(image) = image {
            self.art.write(PREVIEW, &image.rgba);
            self.art_dirty = true;
        }
        self.preview = Some(map);
    }

    // ----- Load and replay menus (PopupSaveLoad.cpp, ReplayMenu.cpp) -----

    /// SaveLoadMenuFullScreenInit: SLLT_LOAD_ONLY with the menu hidden until its
    /// fade two frames later.
    fn enter_save_load(&mut self) {
        self.screen = Screen::SaveLoad;
        self.w = Windows::default();
        let dir = self.dir.join("Save");
        self.save_load = Some(saveload::Menu::new(
            SAVE_LOAD,
            saveload::Layout::LoadOnly,
            &dir,
            String::new(),
        ));
        self.hide(&format!("{SAVE_LOAD}SaveLoadMenu"), true);
        self.menu_entered = Some(2);
    }
    /// ReplayMenuInit: the list populated, GadgetParent hidden until its fade.
    fn enter_replays(&mut self) {
        self.screen = Screen::Replays;
        self.w = Windows::default();
        self.replays = self.replay_list();
        self.hide(&format!("{REPLAYS}GadgetParent"), true);
        self.menu_entered = Some(2);
    }
    /// SaveLoadMenuUpdate and ReplayMenuUpdate: the fade after two frames, and the
    /// pop back to the main menu once the shutdown's fade is done.
    fn menu_update(&mut self) {
        if let Some(delay) = &mut self.menu_entered {
            if *delay <= 1 {
                self.menu_entered = None;
                self.remove("MainMenuDefaultMenuLogoFade");
                let fade = if self.screen == Screen::SaveLoad {
                    "SaveLoadMenuFade"
                } else {
                    "ReplayMenuFade"
                };
                self.set_group(fade, false);
            } else {
                *delay -= 1;
            }
        }
        if self.leaving == Some(Next::Main) && self.handler.finished() {
            self.leaving = None;
            self.save_load = None;
            self.enter_main(false);
        }
    }
    /// CreditsMenuInit: Shell::showShellMap(FALSE), a fresh CreditsManager and the
    /// Credits music.
    fn enter_credits(&mut self) {
        self.screen = Screen::Credits;
        self.w = Windows::default();
        self.credits = Some(self.credits_data.clone());
        self.requests.push(Request::Music("Credits".into()));
    }
    /// CreditsMenuUpdate: the credits scroll in display pixels; the list's end pops
    /// back to the main menu.
    fn credits_update(&mut self) {
        let Some(credits) = &mut self.credits else {
            return self.leave_credits();
        };
        let [px, py] = crate::text::pixel();
        let pixels = |w: f32, h: f32| [(w / px).round() as i32, (h / py).round() as i32];
        let fonts = credit_fonts(&self.bar);
        let size = |style: CreditStyle, text: &str| {
            let font = &fonts[credit_font(style)];
            pixels(crate::text::width(font, text), crate::text::height(font))
        };
        let blank = pixels(0.0, crate::text::height(&fonts[2]))[1];
        let display = pixels(crate::render::WIDTH, crate::render::HEIGHT);
        credits.update(display, size, blank);
        if credits.finished {
            self.leave_credits();
        }
    }
    /// TheShell->pop of the credits: CreditsMenuShutdown's showShellMap(TRUE) and
    /// MainMenuInit, without the credits music.
    fn leave_credits(&mut self) {
        self.credits = None;
        self.requests.push(Request::Silence);
        self.enter_main(false);
    }
    /// W3DCreditsMenuDraw: each shown line in its style's font, faded at the screen's
    /// top and bottom thirds over a black drop shadow; COLUMN's two texts centered on
    /// the screen's thirds.
    fn credits_draw(&self, c: &mut Canvas) {
        let Some(credits) = &self.credits else {
            return;
        };
        let [px, py] = crate::text::pixel();
        let fonts = credit_fonts(&self.bar);
        let [width, height] = [
            (crate::render::WIDTH / px).round() as i32,
            (crate::render::HEIGHT / py).round() as i32,
        ];
        for s in &credits.shown {
            let line = &credits.lines[s.line];
            let font = &fonts[credit_font(line.style)];
            let perc = Credits::fade(s.y, height);
            let a = (f32::from(s.color[3]) * perc) as u8;
            let color = scene::rgba([s.color[0], s.color[1], s.color[2], a]);
            let drop = scene::rgba([0, 0, 0, a]);
            let y = s.y as f32 * py;
            let mut draw = |x: i32, text: &str| {
                c.text_dropped(x as f32 * px, y, font, text, [color, drop]);
            };
            match line.style {
                CreditStyle::Blank => {}
                CreditStyle::Column => {
                    let chunk = width / 3;
                    for (k, text) in [(1, &line.text), (2, &line.second)] {
                        if !text.is_empty() {
                            let w = (crate::text::width(font, text) / px).round() as i32;
                            draw(k * chunk - w / 2, text);
                        }
                    }
                }
                _ if !line.text.is_empty() => draw(s.x, &line.text),
                _ => {}
            }
        }
    }
    // ----- Challenge menu (ChallengeMenu.cpp) -----

    /// ChallengeMenuInit: only the starting-enabled generals' buttons show, with no
    /// bio and no Play until one is picked; the fade comes two frames later.
    fn enter_challenge(&mut self) {
        self.screen = Screen::Challenge;
        self.w = Windows::default();
        self.challenge = ChallengeMenu {
            delay: Some(2),
            ..Default::default()
        };
        for i in 0..crate::campaign::GENERALS {
            let enabled = self.personas.get(i).is_some_and(|p| p.starts_enabled);
            self.hide(&format!("{CHALLENGE}GeneralPosition{i}"), !enabled);
        }
        for name in ["GeneralsBioParent", "ButtonPlay", "GadgetParent"] {
            self.hide(&format!("{CHALLENGE}{name}"), true);
        }
    }
    /// ChallengeMenuUpdate: the fade after two frames, Taunts_GCAnnouncer01 ten frames
    /// after the transitions end, the bio typed TELETYPE_SKIP characters a frame, and
    /// the pop once the shutdown's fade is done.
    fn challenge_update(&mut self) {
        if let Some(delay) = &mut self.challenge.delay {
            if *delay == 1 {
                self.challenge.delay = None;
                self.set_group("ChallengeMenuFade", false);
            } else {
                *delay -= 1;
            }
        }
        if !self.challenge.intro_played && self.handler.finished() {
            self.challenge.intro += 1;
            if self.challenge.intro == 10 {
                self.challenge.intro_played = true;
                self.sound("Taunts_GCAnnouncer01");
            }
        }
        let total: usize = self.challenge.bio.iter().map(|l| l.chars().count()).sum();
        self.challenge.typed = (self.challenge.typed + TELETYPE_SKIP).min(total);
        if self.leaving == Some(Next::Main) && self.handler.finished() {
            self.leaving = None;
            self.stop_preview();
            self.enter_main(false);
        }
    }
    /// The general button's position (`findPositionButton`).
    fn general_index(name: &str) -> Option<usize> {
        name.strip_prefix("GeneralPosition")?
            .parse()
            .ok()
            .filter(|&i| i < crate::campaign::GENERALS)
    }
    /// GBM_MOUSE_ENTERING previews a general's bio with GUILogoMouseOver; leaving
    /// goes back to the selected one's.
    fn challenge_hover(&mut self, name: &str, entering: bool) {
        let Some(i) = Self::general_index(name) else {
            return;
        };
        if Some(i) == self.challenge.selected {
            return;
        }
        if entering {
            self.set_bio(Some(i));
            self.sound("GUILogoMouseOver");
        } else {
            self.set_bio(self.challenge.selected);
        }
    }
    /// setGeneralBio: the portrait, and the name, rank, branch and strategy typed
    /// out again from the start.
    fn set_bio(&mut self, i: Option<usize>) {
        let Some(p) = i.and_then(|i| self.personas.get(i)).cloned() else {
            return;
        };
        self.hide(&format!("{CHALLENGE}GeneralsBioParent"), false);
        self.w
            .images
            .insert(format!("{CHALLENGE}BioPortrait"), p.portrait_small);
        self.challenge.bio = p.bio.map(|l| bar_label(&self.bar, &l).to_owned());
        self.challenge.typed = 0;
    }
    /// The bio window's typed part of its line.
    fn bio_text(&self, line: usize) -> String {
        let before: usize = self.challenge.bio[..line]
            .iter()
            .map(|l| l.chars().count())
            .sum();
        let shown = self.challenge.typed.saturating_sub(before);
        self.challenge.bio[line].chars().take(shown).collect()
    }
    /// GBM_SELECTED: a general becomes the one selection (the last preview sound
    /// stops and its own plays, and Play shows); Play starts its campaign; Back pops.
    fn challenge_click(&mut self, name: &str) {
        if let Some(i) = Self::general_index(name) {
            self.stop_preview();
            let sound = self.personas[i].preview_sound.clone();
            self.sound(&sound);
            self.challenge.selected = Some(i);
            self.hide(&format!("{CHALLENGE}ButtonPlay"), false);
            return;
        }
        match name {
            "ButtonPlay" => {
                self.sound("GUIClick");
                self.play_challenge();
            }
            "ButtonBack" => {
                self.sound("GUIClick");
                self.leave_challenge();
            }
            _ => {}
        }
    }
    /// ButtonPlay: setGeneralCampaign (the persona's campaign and PlayerTemplate),
    /// the challenge difficulty and a new single player game on its first map.
    fn play_challenge(&mut self) {
        // ChallengeMenuShutdown removes the preview sound.
        self.stop_preview();
        let Some(i) = self.challenge.selected.take() else {
            return;
        };
        let p = self.personas[i].clone();
        self.campaigns.set_campaign(&p.campaign);
        self.challenge_template = Some(p.template);
        self.start_campaign_game();
    }
    /// `removeAudioEvent(lastPreviewSound)`.
    fn stop_preview(&mut self) {
        if let Some(last) = self.challenge.selected {
            let sound = self.personas[last].preview_sound.clone();
            self.requests.push(Request::StopSound(sound));
        }
    }
    /// ChallengeMenuShutdown: the fade reverses, then the main menu.
    fn leave_challenge(&mut self) {
        if self.leaving.is_some() {
            return;
        }
        self.reverse("ChallengeMenuFade");
        self.leaving = Some(Next::Main);
    }
    /// The challenge menu's code-set looks: each general's medallion at its image
    /// width (`setEnabledButtons`), the selected one in its select image; the bio's
    /// typed lines.
    fn challenge_look(&self, short: &str, w: &Window, look: &mut Look) {
        if let Some(i) = Self::general_index(short) {
            let Some(f) = self
                .personas
                .get(i)
                .and_then(|p| self.factions.iter().find(|f| f.name == p.template))
            else {
                return;
            };
            let [normal, hilite, select] = &f.medallions;
            let [x, y, ..] = rect(w);
            if let Some(region) = self.art.regions.get(normal) {
                let [px, py] = crate::text::pixel();
                let side = region.size[0];
                look.rect = Some([x, y, side * px, side * py]);
            }
            let at = look.rect.unwrap_or_else(|| rect(w));
            let image = if self.challenge.selected == Some(i) {
                select
            } else if inside(self.cursor, at) {
                hilite
            } else {
                normal
            };
            look.image = Some(image.clone());
            return;
        }
        let line = match short {
            "BioNameEntry" => 0,
            "BioDOBEntry" => 1,
            "BioBirthplaceEntry" => 2,
            "BioStrategyEntry" => 3,
            _ => return,
        };
        look.text = Some(self.bio_text(line));
    }
    /// TheShell->pop: the menu's shutdown reverses its fade.
    fn leave_menu(&mut self) {
        if self.leaving.is_some() {
            return;
        }
        let fade = if self.screen == Screen::SaveLoad {
            "SaveLoadMenuFade"
        } else {
            "ReplayMenuFade"
        };
        self.reverse(fade);
        self.leaving = Some(Next::Main);
    }
    fn save_load_outcome(&mut self, outcome: saveload::Outcome) {
        match outcome {
            saveload::Outcome::Close => self.leave_menu(),
            saveload::Outcome::Load(path) => {
                // processLoadButtonPress in the shell: closeSaveMenu, doLoadGame.
                self.launched = None;
                self.save_load = None;
                self.load_save(path);
            }
            saveload::Outcome::Save { .. } => {}
        }
    }
    /// GameState::loadGame's failure: the main menu with GUI:ErrorLoadingGame.
    pub fn load_failed(&mut self, path: &str) {
        self.load_screen = None;
        self.save_load = None;
        self.replay_popup = None;
        self.leaving = None;
        self.enter_main(false);
        let mut message =
            MessageBox::new(&self.bar, false, "GUI:Error", "GUI:ErrorLoadingGame", false);
        message.message = message.message.replace("%s", path);
        self.message = Some((message, Then::Close));
    }
    /// A loaded save or a replay is not the lobby's game: no battle honors.
    pub fn forget_launch(&mut self) {
        self.launched = None;
        self.campaign_game = false;
    }
    /// doGameStart / startNextCampaignGame: GAME_SINGLE_PLAYER on the current
    /// mission's map at the campaign difficulty, with the carried rank points; a
    /// challenge campaign's TheChallengeGameInfo slot plays the chosen persona.
    fn start_campaign_game(&mut self) {
        let map = self.campaigns.current_map().to_owned();
        if map.is_empty() {
            return;
        }
        let challenge_game = self
            .campaigns
            .current_campaign()
            .is_some_and(|c| c.challenge);
        let challenge = challenge_game
            .then(|| self.challenge_template.clone())
            .flatten();
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_millis() as u32);
        let scenario = serde_json::json!({
            "schema_version": 2,
            "rules": "zero_hour_1_04_source_subset_v1",
            "seed": seed,
            "terrain": { "map": map, "active_boundary": 0 },
            "objects": [],
            "map_objects": true,
            "map_sides": true,
            "difficulty": self.campaigns.difficulty,
            "rank_points": self.campaigns.start_rank_points(),
            "tick_limit": 432000,
            "messages": [],
        });
        let mut scenario = scenario;
        if let Some(template) = challenge {
            scenario["challenge"] = serde_json::json!({ "template": template });
        }
        let path = self.dir.join(CAMPAIGN_SCENARIO);
        let written = std::fs::create_dir_all(&self.dir)
            .and_then(|_| std::fs::write(&path, scenario.to_string()));
        if let Err(error) = written {
            crate::report!("Campaign scenario: {error}");
            return;
        }
        self.campaign_game = true;
        let request = Request::Start {
            scenario: path,
            fps: 30,
            network: None,
        };
        if challenge_game {
            self.enter_challenge_load(request);
        } else {
            self.enter_single_load(request);
        }
    }
    /// The load screen replaces the shell's screen until its request starts the game.
    fn enter_load_screen(&mut self, prefix: &'static str, request: Request) {
        let back = (self.screen, std::mem::take(&mut self.w));
        self.screen = Screen::Loading;
        self.dropped = None;
        self.generals = None;
        self.window_movies.clear();
        self.pending_windows.clear();
        self.load_screen = Some(LoadScreen {
            prefix,
            request: Some(request),
            drawn: false,
            percent: 0,
            colors: HashMap::new(),
            bar_images: HashMap::new(),
            back,
        });
    }
    /// The quit menu's Load (`doLoadGame` from a game): the save's load screen over the
    /// shell left at its main menu.
    /// GameLogic::updateLoadProgress during the load: SinglePlayerLoadScreen and
    /// ChallengeLoadScreen show `(progress + FRAME_FUDGE_ADD) / 1.3` (the former also
    /// as its percent text), ShellGameLoadScreen the progress itself and
    /// MultiPlayerLoadScreen the local slot's bar up to 100.
    pub fn loading(&self) -> bool {
        self.load_screen.is_some()
    }
    pub fn load_progress(&mut self, progress: i32) {
        let Some(load) = &mut self.load_screen else {
            return;
        };
        match load.prefix {
            SP_LOAD | CHALLENGE_LOAD => {
                let percent = ((progress + FRAME_FUDGE_ADD) as f64 / 1.3) as i32;
                load.percent = percent;
                if load.prefix == SP_LOAD {
                    self.w
                        .text
                        .insert(format!("{SP_LOAD}Percent"), format!("{percent}%"));
                }
            }
            MP_LOAD if progress > 100 => {}
            _ => load.percent = progress,
        }
    }
    pub fn load_from_game(&mut self, path: PathBuf) {
        self.load_screen = None;
        self.screen = Screen::Main;
        self.w = Windows::default();
        self.message = None;
        self.options = None;
        self.load_save(path);
    }
    /// GameLogic::getLoadScreen for a loaded save: a skirmish (GAME_SKIRMISH) shows
    /// MultiPlayerLoadScreen over the saved lobby, anything else ShellGameLoadScreen.
    fn load_save(&mut self, path: PathBuf) {
        let lobby = persist::read_save(&path).ok().and_then(|(source, _)| {
            let seed = source["seed"].as_u64()? as u32;
            let map = source["terrain"]["map"].as_str()?.to_owned();
            let players: Vec<rgenerals_scenario::Slot> =
                serde_json::from_value(source["skirmish"]["players"].clone()).ok()?;
            let map = self.maps.iter().find(|m| m.path() == map)?.clone();
            Some((players, map, seed))
        });
        let Some((players, map, seed)) = lobby else {
            self.enter_load_screen(SHELL_LOAD, Request::Load(path));
            return;
        };
        let mut slots = [LobbySlot::new(SlotState::Closed); MAX_SLOTS];
        let mut name = self.name.clone();
        for p in &players {
            let Some(slot) = slots.get_mut(p.player as usize - 1) else {
                continue;
            };
            use rgenerals_scenario::SkirmishDifficulty as D;
            slot.state = match (p.ai, p.difficulty) {
                (false, _) => SlotState::Player,
                (true, D::Easy) => SlotState::EasyAi,
                (true, D::Medium) => SlotState::MediumAi,
                (true, D::Hard) => SlotState::HardAi,
            };
            let index = |v: Option<usize>| v.map_or(-1, |v| v as i32);
            slot.template = index(
                p.template
                    .as_ref()
                    .and_then(|t| self.factions.iter().position(|f| &f.name == t)),
            );
            slot.start = index(p.start.map(|s| s as usize - 1));
            slot.color = index(p.color);
            slot.team = p.team.unwrap_or(-1);
            if p.player == 1
                && let Some(n) = &p.name
            {
                name.clone_from(n);
            }
        }
        let lobby = std::mem::replace(&mut self.slots, slots);
        let local = std::mem::replace(&mut self.name, name);
        self.enter_multiplayer_load(Request::Load(path), &map, seed);
        self.slots = lobby;
        self.name = local;
    }
    /// MultiPlayerLoadScreen::init over the lobby: the local general's portrait
    /// (its persona's BioPortraitLarge, else the faction's large logo), Features and
    /// name, the side's LoadScreenMusic, one row per occupied slot in slot order
    /// (name, side and team in the apparent house color; AI rows without a progress
    /// bar) and the map preview with each slot's number on its apparent start. A
    /// random side, color or start shows as such outside the local player's team
    /// (MultiplayerSettings' ShowRandom* are on).
    fn enter_multiplayer_load(&mut self, request: Request, map: &MapInfo, seed: u32) {
        let slots: Vec<(usize, LobbySlot)> = self
            .slots
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, s)| s.occupied())
            .collect();
        let lobby: Vec<rgenerals_scenario::Slot> = slots
            .iter()
            .map(|&(i, s)| rgenerals_scenario::Slot {
                player: i as u32 + 1,
                name: None,
                template: (s.template >= 0)
                    .then(|| self.factions[s.template as usize].name.clone()),
                start: (s.start >= 0).then(|| s.start as u32 + 1),
                color: (s.color >= 0).then_some(s.color as usize),
                ai: s.ai(),
                difficulty: s.difficulty(),
                team: (s.team >= 0).then_some(s.team),
            })
            .collect();
        let starts: Vec<Option<[f32; 2]>> = map.starts.iter().map(|&p| Some(p)).collect();
        let seats = rgenerals_scenario::lobby::resolve(
            &lobby,
            &self.factions,
            self.colors.len(),
            &starts,
            seed,
        )
        .unwrap_or_default();
        self.enter_load_screen(MP_LOAD, request);
        let label = |key: &str| bar_label(&self.bar, key).to_owned();
        let seat = |i: usize| seats.iter().find(|s| s.player == i as u32 + 1);
        let me = self.local_slot();
        let local_team = self.slots[me].team;
        let ally = |i: usize| i == me || (local_team >= 0 && self.slots[i].team == local_team);
        // The local general.
        let local = seat(me).map(|s| s.template.clone()).unwrap_or_default();
        let faction = self.factions.iter().find(|f| f.name == local).cloned();
        let persona = self.personas.iter().find(|p| p.template == local).cloned();
        let (portrait, name) = match &persona {
            Some(p) => (p.portrait_large.clone(), label(&p.bio[0])),
            None => (
                match local.as_str() {
                    "FactionAmerica" => "SAFactionLogoLg_US",
                    "FactionGLA" => "SUFactionLogoLg_GLA",
                    _ => "SNFactionLogoLg_China",
                }
                .to_owned(),
                faction
                    .as_ref()
                    .map(|f| label(&f.display))
                    .unwrap_or_default(),
            ),
        };
        let mut w = Windows::default();
        w.images
            .insert(format!("{MP_LOAD}LocalGeneralPortrait"), portrait);
        let features = faction
            .as_ref()
            .map(|f| f.features.clone())
            .filter(|f| !f.is_empty())
            .unwrap_or_else(|| "GUI:PlayerObserver".into());
        w.text
            .insert(format!("{MP_LOAD}LocalGeneralFeatures"), label(&features));
        w.text.insert(format!("{MP_LOAD}LocalGeneralName"), name);
        if let Some(music) = faction.map(|f| f.load_music).filter(|m| !m.is_empty()) {
            self.requests.push(Request::Silence);
            self.requests.push(Request::Music(music));
        }
        let mut colors = HashMap::new();
        let mut bar_images = HashMap::new();
        for (row, &(i, slot)) in slots.iter().enumerate() {
            let seat = seat(i);
            let color = match (ally(i), seat) {
                (true, Some(s)) => Some(s.color),
                _ => usize::try_from(slot.color).ok(),
            };
            // MultiplayerSettings::getColor of PLAYERTEMPLATE_RANDOM is white.
            let rgb = color
                .and_then(|c| self.colors.get(c))
                .map_or([255; 3], |c| c.rgb.map(|v| v.clamp(0, 255) as u8));
            let house = [rgb[0], rgb[1], rgb[2], 255];
            let name = if let Some(name) = self.lan_player_name(i) {
                name
            } else if i == 0 {
                self.name.clone()
            } else {
                label(match slot.state {
                    SlotState::EasyAi => "GUI:EasyAI",
                    SlotState::HardAi => "GUI:HardAI",
                    _ => "GUI:MediumAI",
                })
            };
            let side = if slot.template < 0 && !ally(i) {
                label("GUI:Random")
            } else {
                seat.and_then(|s| self.factions.iter().find(|f| f.name == s.template))
                    .map_or_else(|| label("GUI:Random"), |f| label(&f.display))
            };
            let team = label(&format!("Team:{}", slot.team + 1));
            for (window, text) in [
                (format!("{MP_LOAD}StaticTextPlayer{row}"), name),
                (format!("{MP_LOAD}StaticTextSide{row}"), side),
                (format!("{MP_LOAD}StaticTextTeam{row}"), team),
            ] {
                let border =
                    bar_window(&self.bar, &window).map_or([0, 0, 0, 255], |w| w.text_colors[1]);
                colors.insert(window.clone(), [house, border]);
                w.text.insert(window, text);
            }
            if slot.ai() {
                w.hide(&format!("{MP_LOAD}ProgressLoad{row}"), true);
            }
            // MultiPlayerLoadScreen::init: the bar's fill in the apparent house color
            // (LoadingBar_Progress when no such image, as for a random color).
            let fill = color
                .map(|c| format!("LoadingBar_ProgressCenter{c}"))
                .filter(|n| self.bar.images.contains_key(n))
                .unwrap_or_else(|| "LoadingBar_Progress".into());
            bar_images.insert(format!("{MP_LOAD}ProgressLoad{row}"), fill);
            // updateMapStartSpots(onLoadScreen): the apparent start's number.
            let start = match (ally(i), seat) {
                (true, Some(s)) => s.start as i32 - 1,
                _ => slot.start,
            };
            if start >= 0 && (start as usize) < map.players {
                w.text.insert(
                    format!("{MP_LOAD}ButtonMapStartPosition{start}"),
                    label(&format!("NUMBER:{}", i + 1)),
                );
            }
        }
        for row in slots.len()..MAX_SLOTS {
            for name in [
                "ProgressLoad",
                "StaticTextPlayer",
                "StaticTextSide",
                "StaticTextTeam",
            ] {
                w.hide(&format!("{MP_LOAD}{name}{row}"), true);
            }
        }
        for i in 0..MAX_SLOTS {
            w.text
                .entry(format!("{MP_LOAD}ButtonMapStartPosition{i}"))
                .or_default();
        }
        self.w = w;
        if let Some(load) = &mut self.load_screen {
            load.colors = colors;
            load.bar_images = bar_images;
        }
    }
    /// ChallengeLoadScreen::init: the player's general (the campaign's persona) on
    /// the left and the mission's opponent (`GeneralName`) on the right, revealed by
    /// `activatePieces` as the mission's IntroMovie plays (`advance_briefing`); without
    /// the movie, `activatePiecesMinSpec`'s end state.
    fn enter_challenge_load(&mut self, request: Request) {
        let campaign = self
            .campaigns
            .current_campaign()
            .map_or_else(String::new, |c| c.name.clone());
        let general = self
            .campaigns
            .current_mission()
            .map_or_else(String::new, |m| m.general.clone());
        let player = self
            .personas
            .iter()
            .find(|p| p.campaign.eq_ignore_ascii_case(&campaign))
            .cloned();
        let opponent = self
            .personas
            .iter()
            .find(|p| p.bio[0].eq_ignore_ascii_case(&general))
            .cloned();
        self.enter_load_screen(CHALLENGE_LOAD, request);
        let (Some(player), Some(opponent)) = (player, opponent) else {
            return;
        };
        self.generals = Some(Box::new(Generals { player, opponent }));
        let movie = self.campaigns.current_mission().map(|m| m.movie.clone());
        match movie.filter(|l| !l.is_empty()) {
            Some(label) => self.pending_movie = Some((label, MovieUse::Briefing)),
            None => self.challenge_min_spec(),
        }
    }
    /// The bio texts of both generals: `(window, label)` per side.
    fn challenge_entries_of(g: &Generals) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for (side, p) in [("Left", &g.player), ("Right", &g.opponent)] {
            for (name, label) in [
                ("BigNameEntry", &p.bio[0]),
                ("BioNameEntry", &p.bio[0]),
                ("BioBirthplaceEntry", &p.bio[1]),
                ("BioStrategyEntry", &p.bio[3]),
            ] {
                out.push((format!("{CHALLENGE_LOAD}{name}{side}"), label.clone()));
            }
        }
        out
    }
    /// `activatePiecesMinSpec`: everything at once with the large portraits, the VS
    /// movie, then the opponent's taunt.
    fn challenge_min_spec(&mut self) {
        let Some(g) = self.generals.take() else {
            return;
        };
        for (window, label) in Self::challenge_entries_of(&g) {
            let text = bar_label(&self.bar, &label).to_owned();
            self.w.text.insert(window.clone(), text);
            self.hide(&window, false);
        }
        for (side, p) in [("Left", &g.player), ("Right", &g.opponent)] {
            for name in ["BioName", "BioBirthplace", "BioStrategy", "Portrait"] {
                self.hide(&format!("{CHALLENGE_LOAD}{name}{side}"), false);
            }
            self.w.images.insert(
                format!("{CHALLENGE_LOAD}Portrait{side}"),
                p.portrait_large.clone(),
            );
        }
        for name in [
            "CircleAlphaOuter",
            "CircleAlphaInner",
            "VersusBackdrop",
            "OverlayVs",
        ] {
            self.hide(&format!("{CHALLENGE_LOAD}{name}"), false);
        }
        self.pending_windows
            .push((format!("{CHALLENGE_LOAD}OverlayVs"), "VSSmall".into()));
        self.generals = Some(g);
        self.challenge_taunt();
    }
    /// The end of ChallengeLoadScreen::init: the opponent's random TauntSound
    /// (`rand() % 3`, here from the host's clock).
    fn challenge_taunt(&mut self) {
        let Some(g) = self.generals.take() else {
            return;
        };
        let i = (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos())
            % 3) as usize;
        let taunt = &g.opponent.taunts[i];
        if !taunt.is_empty() {
            self.sound(taunt);
        }
    }
    /// `activatePieces` for one movie frame.
    fn activate_pieces(&mut self, frame: usize) {
        let Some(g) = self.generals.take() else {
            return;
        };
        let load = |name: &str| format!("{CHALLENGE_LOAD}{name}");
        match frame {
            FRAME_TITLES_START => {
                for side in ["Left", "Right"] {
                    for name in ["BioName", "BioBirthplace", "BioStrategy"] {
                        self.hide(&load(&format!("{name}{side}")), false);
                    }
                }
            }
            FRAME_TELETYPE_START => {
                for (window, _) in Self::challenge_entries_of(&g) {
                    self.w.text.insert(window.clone(), String::new());
                    self.hide(&window, false);
                }
            }
            FRAME_PORTRAITS_START => {
                for (side, movie) in [
                    ("Left", &g.player.portrait_movies[0]),
                    ("Right", &g.opponent.portrait_movies[1]),
                ] {
                    let window = load(&format!("PortraitMovie{side}"));
                    self.pending_windows.push((window.clone(), movie.clone()));
                    self.hide(&window, false);
                }
                self.sound(&g.player.name_sound);
            }
            FRAME_OUTER_CIRCLE_ALPHA_SHOW => self.hide(&load("CircleAlphaOuter"), false),
            FRAME_INNER_CIRCLE_ALPHA_SHOW => self.hide(&load("CircleAlphaInner"), false),
            FRAME_INNER_BACKDROP_ALPHA_SHOW => self.hide(&load("VersusBackdrop"), false),
            FRAME_VS_ANIM_START => {
                self.hide(&load("VersusBackdrop"), false);
                self.hide(&load("OverlayVs"), false);
                self.pending_windows
                    .push((load("OverlayVs"), "VSSmall".into()));
                // "Versus".
                self.sound("Taunts_GCAnnouncer12");
            }
            FRAME_RIGHT_VOICE => self.sound(&g.opponent.name_sound),
            _ => {}
        }
        // The teletype readout: a character more of each text every other frame.
        if frame > FRAME_TELETYPE_START && frame.is_multiple_of(TELETYPE_UPDATE_FREQ) {
            let shown = (frame - FRAME_TELETYPE_START) / TELETYPE_UPDATE_FREQ;
            for (window, label) in Self::challenge_entries_of(&g) {
                let text: String = bar_label(&self.bar, &label).chars().take(shown).collect();
                self.w.text.insert(window, text);
            }
        }
        self.generals = Some(g);
    }
    /// SinglePlayerLoadScreen::init: the campaign's MissionLoad background and the bar
    /// at its start, the mission's IntroMovie over them with the percent while it
    /// plays (`load_movies`, `advance_briefing`); the objectives, location and unit
    /// texts stay hidden.
    fn enter_single_load(&mut self, request: Request) {
        // USA's bar blue, GLA's green, China's red.
        let (background, fill) = match self.campaigns.current_campaign().map(|c| c.name.as_str()) {
            Some("usa") => (Some("MissionLoad_USA"), Some("LoadingBar_ProgressCenter2")),
            Some("gla") => (Some("MissionLoad_GLA"), Some("LoadingBar_ProgressCenter3")),
            Some("china") => (
                Some("MissionLoad_China"),
                Some("LoadingBar_ProgressCenter1"),
            ),
            _ => (None, None),
        };
        self.enter_load_screen(SP_LOAD, request);
        if let (Some(fill), Some(load)) = (fill, &mut self.load_screen) {
            load.bar_images
                .insert(format!("{SP_LOAD}ProgressLoad"), fill.to_owned());
        }
        if let Some(image) = background {
            self.w.images.insert(
                format!("{SP_LOAD}ParentSinglePlayerLoadScreen"),
                image.to_owned(),
            );
        }
        for name in ["Percent", "ObjectivesWin", "StaticTextCameoText3"] {
            self.hide(&format!("{SP_LOAD}{name}"), true);
        }
        // TheVideoPlayer->open(m_movieLabel); without one the background shows at once.
        let movie = self.campaigns.current_mission().map(|m| m.movie.clone());
        if let Some(label) = movie.filter(|l| !l.is_empty()) {
            self.pending_movie = Some((label, MovieUse::Briefing));
        }
    }
    fn replay_dir(&self) -> PathBuf {
        self.dir.join("Replays")
    }
    /// PopulateReplayFileListbox, selecting the first row.
    fn replay_list(&self) -> ReplayList {
        let entries = persist::replays(&self.replay_dir());
        ReplayList {
            selected: (!entries.is_empty()).then_some(0),
            entries,
            scroll: Default::default(),
        }
    }
    /// The rows: the name ("Last Replay" for `00000000`), time, version and the map's
    /// MapCache name, grey when another version or content recorded it.
    fn replay_rows(&self, list: &ReplayList) -> Vec<saveload::Row> {
        list.entries
            .iter()
            .map(|e| {
                let name = if e.name.eq_ignore_ascii_case(persist::LAST_REPLAY) {
                    bar_label(&self.bar, "GUI:LastReplay").to_owned()
                } else {
                    e.name.clone()
                };
                let key = e.header.map.replace('/', "\\").to_ascii_lowercase();
                let map = self
                    .maps
                    .iter()
                    .find(|m| m.key == key)
                    .map_or_else(|| e.header.map.clone(), |m| m.display.clone());
                let color = if persist::replay_differs(&e.header) {
                    [128, 128, 128, 255]
                } else {
                    [255, 255, 255, 255]
                };
                let columns = vec![
                    name,
                    e.header.time.time_text(),
                    e.header.version.clone(),
                    map,
                ];
                (columns, color)
            })
            .collect()
    }
    fn selected_replay(&self) -> Option<&persist::ReplayEntry> {
        self.replays.entries.get(self.replays.selected?)
    }
    /// `MessageBoxOk(GUI:NoFileSelected, GUI:PleaseSelectAFile)`.
    fn no_file_selected(&mut self) {
        let message = MessageBox::new(
            &self.bar,
            false,
            "GUI:NoFileSelected",
            "GUI:PleaseSelectAFile",
            false,
        );
        self.message = Some((message, Then::Close));
    }
    fn error_box(&mut self, error: &str) {
        let mut message = MessageBox::new(&self.bar, false, "GUI:Error", "", false);
        message.message = error.to_owned();
        self.message = Some((message, Then::Close));
    }
    /// ReplayMenuSystem's GBM_SELECTED and the list's clicks.
    fn replays_click(&mut self, short: &str) {
        if self.leaving.is_some() {
            return;
        }
        let ask = |s: &mut Self, title: &str, text: &str, then: Then| {
            let path = s
                .selected_replay()
                .map(|e| persist::replay_path(&s.replay_dir(), &e.name));
            let Some(path) = path else {
                s.no_file_selected();
                return;
            };
            s.pending = Some(path);
            let message = MessageBox::new(&s.bar, false, title, text, true);
            s.message = Some((message, then));
        };
        match short {
            "ButtonLoadReplay" => {
                self.sound("GUIClick");
                let Some(entry) = self.selected_replay() else {
                    self.no_file_selected();
                    return;
                };
                let path = persist::replay_path(&self.replay_dir(), &entry.name);
                if persist::replay_differs(&entry.header) {
                    // testVersionPlayback: another version recorded it.
                    self.pending = Some(path);
                    let message = MessageBox::new(
                        &self.bar,
                        false,
                        "GUI:OlderReplayVersionTitle",
                        "GUI:OlderReplayVersion",
                        false,
                    )
                    .ok_cancel();
                    self.message = Some((message, Then::LoadReplay));
                } else {
                    self.enter_load_screen(SHELL_LOAD, Request::Replay(path));
                }
            }
            "ButtonBack" => {
                self.sound("GUIClick");
                self.leave_menu();
            }
            "ButtonDeleteReplay" => {
                self.sound("GUIClick");
                ask(
                    self,
                    "GUI:DeleteFile",
                    "GUI:AreYouSureDelete",
                    Then::DeleteReplay,
                );
            }
            "ButtonCopyReplay" => {
                self.sound("GUIClick");
                ask(
                    self,
                    "GUI:CopyReplay",
                    "GUI:AreYouSureCopy",
                    Then::CopyReplay,
                );
            }
            "ListboxReplayFiles" => {
                let skin = self.skin(self.cursor);
                let Some(w) = bar_window(&self.bar, &format!("{REPLAYS}ListboxReplayFiles")) else {
                    return;
                };
                let g = saveload::geometry(&self.bar, w, self.replays.entries.len());
                if let Some(Press::Row(row)) = self.replays.scroll.press(&g, skin.cursor) {
                    // GLM_DOUBLE_CLICKED plays the replay without the version test.
                    let again = self.replays.selected == Some(row) && self.double_click();
                    self.replays.selected = Some(row);
                    if again && let Some(entry) = self.selected_replay() {
                        let path = persist::replay_path(&self.replay_dir(), &entry.name);
                        self.enter_load_screen(SHELL_LOAD, Request::Replay(path));
                    }
                }
            }
            _ => {}
        }
    }
    /// A message box's Yes or Ok.
    fn answer(&mut self, then: Then) {
        let pending = self.pending.take();
        match then {
            Then::Quit => self.requests.push(Request::Quit),
            Then::Close => {}
            Then::LoadReplay => {
                if let Some(path) = pending {
                    self.enter_load_screen(SHELL_LOAD, Request::Replay(path));
                }
            }
            Then::DeleteReplay => {
                if let Some(path) = pending
                    && let Err(error) = std::fs::remove_file(&path)
                {
                    self.error_box(&error.to_string());
                }
                self.replays = self.replay_list();
            }
            Then::CopyReplay => {
                // copyReplay: to the desktop folder.
                if let Some(path) = pending {
                    let home = std::env::var_os("HOME").map(PathBuf::from);
                    let result = match (home, path.file_name()) {
                        (Some(home), Some(file)) => {
                            std::fs::copy(&path, home.join("Desktop").join(file)).map(|_| ())
                        }
                        _ => Err(std::io::Error::other("no desktop folder")),
                    };
                    if let Err(error) = result {
                        self.error_box(&error.to_string());
                    }
                }
            }
            Then::OverwriteReplay => {
                if let Some(path) = pending {
                    self.really_save_replay(&path);
                }
            }
        }
    }

    // ----- Replay save popup (PopupReplay.cpp) -----

    /// The score screen's ButtonSaveReplay: ScoreScreenEnableControls(FALSE) and
    /// PopupReplayInit with an empty name that has the focus.
    fn open_replay_popup(&mut self) {
        self.replay_popup = Some(ReplayPopup {
            list: self.replay_list(),
            ..ReplayPopup::default()
        });
        self.typing = true;
    }
    /// saveReplay: "Last Replay" names its own file; an existing file asks first.
    fn save_replay(&mut self) {
        let Some(popup) = &self.replay_popup else {
            return;
        };
        if popup.name.is_empty() {
            return;
        }
        let file = if popup.name == bar_label(&self.bar, "GUI:LastReplay") {
            persist::LAST_REPLAY.to_owned()
        } else {
            popup.name.clone()
        };
        let path = persist::replay_path(&self.replay_dir(), &file);
        if path.exists() {
            self.pending = Some(path);
            let message = MessageBox::new(
                &self.bar,
                false,
                "GUI:OverwriteReplayTitle",
                "GUI:OverwriteReplay",
                false,
            )
            .ok_cancel();
            self.message = Some((message, Then::OverwriteReplay));
        } else {
            self.really_save_replay(&path);
        }
    }
    /// reallySaveReplay: Last Replay copied over the name, the list refreshed and
    /// the "Replay Saved" popup up for a second.
    fn really_save_replay(&mut self, path: &std::path::Path) {
        let last = persist::replay_path(&self.replay_dir(), persist::LAST_REPLAY);
        if last == path {
            return;
        }
        let result = std::fs::copy(&last, path);
        let list = self.replay_list();
        let frame = self.frame;
        if let Err(error) = result {
            self.error_box(&error.to_string());
            return;
        }
        if let Some(popup) = &mut self.replay_popup {
            popup.list = list;
            popup.saved_at = Some(frame);
        }
    }
    fn close_replay_popup(&mut self) {
        self.replay_popup = None;
        self.typing = false;
    }
    fn replay_popup_click(&mut self, short: &str) {
        match short {
            "ButtonSave" => {
                self.sound("GUIClick");
                self.save_replay();
            }
            "ButtonBack" => {
                self.sound("GUIClick");
                self.close_replay_popup();
            }
            "TextEntryReplayName" => self.typing = true,
            "ListboxGames" => {
                let cursor = self.cursor;
                let Some(w) = bar_window(&self.bar, &format!("{POPUP_REPLAY}ListboxGames")) else {
                    return;
                };
                let Some(popup) = &self.replay_popup else {
                    return;
                };
                let rows = self.replay_rows(&popup.list);
                let g = saveload::geometry(&self.bar, w, rows.len());
                let popup = self.replay_popup.as_mut().unwrap();
                // GLM_SELECTED: the row's name into the text entry.
                if let Some(Press::Row(row)) = popup.list.scroll.press(&g, cursor) {
                    popup.list.selected = Some(row);
                    popup.name = rows[row].0[0].clone();
                }
            }
            _ => {}
        }
    }

    // ----- Score screen (ScoreScreen.cpp) -----

    /// ScoreScreenInit's skirmish screen with the game's results; a lobby game first
    /// updates the career (the score screen's SkirmishBattleHonors update).
    /// MainMenuInit's `showShellMap(TRUE)`: every screen but the score screen, which
    /// shows over its own BlankWindow while the finished game is cleared.
    /// The shell map loads from the title screen on (ShellGameLoadScreen shows while
    /// it loads).
    pub fn wants_shell_map(&self) -> bool {
        self.shows_shell_map()
            || (self.title.is_some() && self.intro.is_none() && self.pending_movie.is_none())
    }
    pub fn shows_shell_map(&self) -> bool {
        !self.in_intro()
            && !matches!(
                self.screen,
                Screen::Score | Screen::Credits | Screen::Loading
            )
    }
    pub fn show_score(&mut self, result: GameResult) {
        self.load_screen = None;
        self.screen = Screen::Score;
        self.w = Windows::default();
        self.message = None;
        self.options = None;
        if let Some((map, slots)) = self.launched.take()
            && (result.decided || result.victory.is_some())
        {
            self.update_honors(&result, &map, &slots);
            write_json(&self.dir, STATS, &self.stats);
        }
        for name in [
            "TextEntryChat",
            "ButtonEmote",
            "ButtonBuddy",
            "ButtonContinue",
            "ListboxChatWindowScoreScreen",
            "StaticTextGameSaveComplete",
        ] {
            self.hide(&format!("{SCORE}{name}"), true);
        }
        // A replay's score screen has no Save Replay.
        self.replay_popup = None;
        self.hide(&format!("{SCORE}ButtonSaveReplay"), result.replay);
        // hideWindows, then populatePlayerInfo for each row in score order.
        for i in 0..MAX_SLOTS {
            for prefix in ["StaticTextPlayer", "StaticTextObserver", "GameWindowWinner"]
                .into_iter()
                .chain(COUNTS)
            {
                self.hide(&format!("{SCORE}{prefix}{i}"), true);
            }
        }
        for (i, row) in self.ordered_rows(&result).into_iter().enumerate() {
            let name = format!("{SCORE}StaticTextPlayer{i}");
            self.w.text.insert(name.clone(), row.name.clone());
            self.hide(&name, false);
            if row.observer {
                self.hide(&format!("{SCORE}StaticTextObserver{i}"), false);
                continue;
            }
            for (window, value) in COUNTS.iter().zip(row.counts) {
                let name = format!("{SCORE}{window}{i}");
                self.w.text.insert(name.clone(), value.to_string());
                self.hide(&name, false);
            }
            // populateSideInfo shows the marker only with a side image.
            let side = i >= result.rows.len();
            self.hide(
                &format!("{SCORE}GameWindowWinner{i}"),
                side && row.side_icon.is_empty(),
            );
        }
        if self.campaign_game {
            self.single_player_score(&result);
        }
        if !result.music.is_empty() {
            self.requests.push(Request::Music(result.music.clone()));
        }
        self.score = Some(result);
        // The lobby's transitions ended with the shell; the score screen's play alone
        // (a challenge's win/loss screen has no ScoreScreenShow).
        self.set_group("", true);
        let challenge = self.campaign_game
            && self
                .campaigns
                .current_campaign()
                .is_some_and(|c| c.challenge);
        if !challenge {
            self.set_group("ScoreScreenShow", false);
        }
    }
    /// initSinglePlayer and finishSinglePlayerInit: the rank points carry on; a won
    /// mission moves on (Save & Continue with the automatic mission save, or End
    /// Campaign after the last, which records the campaign's completion at its
    /// difficulty, and first plays its FinalVictoryMovie over the whole screen with
    /// `PlayMovieAndBlock`), a lost one offers Retry.
    fn single_player_score(&mut self, result: &GameResult) {
        self.campaigns.rank_points = result.rank_points;
        self.finish_campaign = false;
        if self
            .campaigns
            .current_campaign()
            .is_some_and(|c| c.challenge)
        {
            self.challenge_win_loss(result.script_victory);
        }
        let label = if result.script_victory {
            let finished = self.campaigns.current_campaign().map(|c| c.name.clone());
            self.campaigns.goto_next_mission();
            if self.campaigns.current_map().is_empty() {
                self.finish_campaign = true;
                if let Some(name) = finished {
                    self.complete_campaign(&name);
                }
                let movie = self
                    .campaigns
                    .current_campaign()
                    .map(|c| c.final_movie.clone());
                if let Some(movie) = movie.filter(|m| !m.is_empty()) {
                    self.pending_movie = Some((movie, MovieUse::Final));
                }
                "GUI:EndCampaign"
            } else {
                self.mission_save();
                "GUI:SaveAndContinue"
            }
        } else {
            "GUI:Retry"
        };
        let continue_button = format!("{SCORE}ButtonContinue");
        self.w.text.insert(
            continue_button.clone(),
            bar_label(&self.bar, label).to_owned(),
        );
        // A finished campaign hides both buttons.
        self.hide(&continue_button, self.finish_campaign);
        self.hide(&format!("{SCORE}ButtonOk"), self.finish_campaign);
        self.hide(&format!("{SCORE}ButtonSaveReplay"), true);
    }
    /// The last mission won: SkirmishBattleHonors' setUSACampaignComplete (China,
    /// GLA) or setChallengeCampaignComplete of a `CHALLENGE_%d` campaign at the
    /// campaign difficulty, with its honor bit.
    fn complete_campaign(&mut self, name: &str) {
        let key = match name.to_ascii_lowercase().as_str() {
            "usa" => "USACampaign".to_owned(),
            "china" => "CHINACampaign".to_owned(),
            "gla" => "GLACampaign".to_owned(),
            other => match other
                .strip_prefix("challenge_")
                .and_then(|i| i.parse::<usize>().ok())
                .filter(|&i| i < crate::campaign::GENERALS)
            {
                Some(i) => format!("ChallengeCampaign{i}"),
                None => return,
            },
        };
        let difficulty = difficulty_index(self.campaigns.difficulty);
        self.stats
            .campaigns
            .insert(format!("{key}_{difficulty}"), 1);
        write_json(&self.dir, STATS, &self.stats);
    }
    /// GameState::missionSave after gotoNextMission: a SAVE_FILE_TYPE_MISSION save of
    /// the next mission, described by GUI:MissionSave with the campaign's name label
    /// and the mission number, then StaticTextGameSaveComplete.
    fn mission_save(&mut self) {
        let Some(campaign) = self.campaigns.current_campaign() else {
            return;
        };
        let number = self.campaigns.mission.map_or(0, |m| m + 1);
        let name = bar_label(&self.bar, &campaign.label).to_owned();
        let description = bar_label(&self.bar, "GUI:MissionSave")
            .replacen("%ls", &name, 1)
            .replacen("%s", &name, 1)
            .replacen("%d", &number.to_string(), 1);
        let map = self.campaigns.current_map().to_owned();
        let info = persist::SaveInfo {
            description,
            date: persist::SaveDate::now(),
            map_label: persist::map_leaf(&map).to_owned(),
            campaign: self.campaigns.state(self.challenge_template.clone()),
            mission_map: map,
            view: None,
        };
        match persist::write_save(
            &self.dir.join("Save"),
            None,
            &info,
            &serde_json::Value::Null,
            "{}",
        ) {
            Ok(_) => self.hide(&format!("{SCORE}StaticTextGameSaveComplete"), false),
            Err(error) => crate::report!("Mission save: {error}"),
        }
    }
    /// The running game's campaign state for its saves.
    pub fn campaign_state(&self) -> Option<crate::campaign::State> {
        self.campaign_game
            .then(|| self.campaigns.state(self.challenge_template.clone()))
            .flatten()
    }
    /// A loaded save's campaign block: the score screen continues its campaign; a
    /// mission save starts its mission.
    pub fn resume_campaign(&mut self, state: &crate::campaign::State, mission: bool) {
        self.campaigns.restore(state);
        self.challenge_template = state.challenge_template.clone();
        self.campaign_game = true;
        if mission {
            self.start_campaign_game();
        }
    }
    /// finishSinglePlayerInit's displayChallengeWinLoss: the mission's opponent
    /// (`GeneralName`) defeated or victorious over GeneralsChallengeWinLoss, with
    /// GUI:ChallengeWinText or GUI:ChallengeLossText and the persona's remark and
    /// WinSound or LossSound.
    fn challenge_win_loss(&mut self, won: bool) {
        let Some(name) = self.campaigns.current_mission().map(|m| m.general.clone()) else {
            return;
        };
        let Some(p) = self
            .personas
            .iter()
            .find(|p| p.bio[0].eq_ignore_ascii_case(&name))
            .cloned()
        else {
            return;
        };
        let (image, remark, header, sound) = if won {
            (
                p.defeated_image,
                p.defeated,
                "GUI:ChallengeWinText",
                p.win_sound,
            )
        } else {
            (
                p.victorious_image,
                p.victorious,
                "GUI:ChallengeLossText",
                p.loss_sound,
            )
        };
        for (window, hidden) in [
            ("MainBackdrop", true),
            ("GadgetParent", true),
            ("ChallengeWinLossText", false),
            ("GeneralRemarks", false),
            ("BigPortrait", false),
        ] {
            self.hide(&format!("{SCORE}{window}"), hidden);
        }
        self.w.images.insert(
            format!("{SCORE}ParentScoreScreen"),
            "GeneralsChallengeWinLoss".into(),
        );
        self.w.images.insert(format!("{SCORE}BigPortrait"), image);
        let general = bar_label(&self.bar, &name).to_owned();
        let header = bar_label(&self.bar, header)
            .replacen("%ls", &general, 1)
            .replacen("%s", &general, 1);
        self.w
            .text
            .insert(format!("{SCORE}ChallengeWinLossText"), header);
        self.w.text.insert(
            format!("{SCORE}GeneralRemarks"),
            bar_label(&self.bar, &remark).to_owned(),
        );
        self.sound(&sound);
    }
    fn score_row(&self, i: usize) -> Option<ScoreRow> {
        self.ordered_rows(self.score.as_ref()?).into_iter().nth(i)
    }
    /// The score screen's rows: the players in score order (`std::map` order with
    /// its tie `adder`), then a single player game's side rows.
    fn ordered_rows(&self, result: &GameResult) -> Vec<ScoreRow> {
        let mut sorted: BTreeMap<i32, &ScoreRow> = BTreeMap::new();
        let mut adder = 1;
        for row in &result.rows {
            let mut score = row.score;
            if sorted.contains_key(&score) {
                score += adder;
                adder += 1;
            }
            sorted.insert(score, row);
        }
        let mut rows: Vec<ScoreRow> = sorted.into_values().rev().cloned().collect();
        rows.extend(result.sides.iter().map(|(label, row)| ScoreRow {
            name: bar_label(&self.bar, label).to_owned(),
            ..row.clone()
        }));
        rows.truncate(MAX_SLOTS);
        rows
    }
    /// updateSkirmishBattleHonors with the win, loss and streak counts before it.
    fn update_honors(&mut self, result: &GameResult, map: &str, slots: &[LobbySlot; MAX_SLOTS]) {
        let s = &mut self.stats;
        if result.victory == Some(true) {
            s.wins += 1;
            s.streak += 1;
            s.best_streak = s.best_streak.max(s.streak);
        } else {
            s.losses += 1;
            s.streak = 0;
        }
        if s.last_general == result.side {
            s.games_loyal += 1;
        } else {
            s.last_general = result.side.clone();
            s.games_loyal = 1;
        }
        if result.victory != Some(true) {
            return;
        }
        if s.streak >= 5 {
            s.honors |= HONOR_STREAK;
        }
        let built = |names: &[&str]| {
            names
                .iter()
                .any(|n| result.built.get(*n).is_some_and(|&c| c > 0))
        };
        if built(&[
            "GLAScudStorm",
            "Boss_GLAScudStorm",
            "Chem_GLAScudStorm",
            "Slth_GLAScudStorm",
            "Demo_GLAScudStorm",
        ]) {
            s.built_scud = true;
        }
        if built(&[
            "AmericaParticleCannonUplink",
            "AirF_AmericaParticleCannonUplink",
            "Lazr_AmericaParticleCannonUplink",
            "SupW_AmericaParticleCannonUplink",
            "Boss_ParticleCannonUplink",
        ]) {
            s.built_particle_cannon = true;
        }
        if built(&[
            "ChinaNuclearMissileLauncher",
            "Boss_NuclearMissileLauncher",
            "Infa_ChinaNuclearMissileLauncher",
            "Nuke_ChinaNuclearMissileLauncher",
            "Tank_ChinaNuclearMissileLauncher",
        ]) {
            s.built_nuke = true;
        }
        if s.built_nuke && s.built_particle_cannon && s.built_scud {
            s.honors |= HONOR_APOCALYPSE;
        }
        if result.vehicles >= 50 {
            s.honors |= HONOR_BATTLE_TANK;
        }
        if result.aircraft >= 20 {
            s.honors |= HONOR_AIR_WING;
        }
        let minutes = result.frame / 30 / 60;
        if minutes < 5 {
            s.honors |= HONOR_BLITZ5;
        }
        if minutes < 10 {
            s.honors |= HONOR_BLITZ10;
        }
        // The endurance medal: the opponents (AI slots not on the local team) beaten.
        let ally = |slot: &LobbySlot| slot.team >= 0 && slot.team == slots[0].team;
        let mut counts = [0; 3];
        for slot in slots.iter().filter(|s| s.ai() && !ally(s)) {
            match slot.state {
                SlotState::EasyAi => counts[0] += 1,
                SlotState::MediumAi => counts[1] += 1,
                _ => counts[2] += 1,
            }
        }
        let [easy, medium, hard] = counts;
        if easy + medium + hard > 0 {
            let medal = s.endurance.entry(map.to_owned()).or_default();
            if easy > 0 {
                medal[0] = medal[0].max(easy + medium + hard);
            }
            if medium > 0 {
                medal[1] = medal[1].max(medium + hard);
            }
            if hard > 0 {
                medal[2] = medal[2].max(hard);
            }
        }
    }
    fn leave_score(&mut self) {
        self.remove("ScoreScreenShow");
        self.score = None;
        self.requests.push(Request::Silence);
        // A LAN game's score screen pops back to the LAN lobby.
        if self.lan.is_some() {
            self.lan_return_to_lobby();
            return;
        }
        self.enter_main(false);
    }

    // ----- Frames, drawing and input -----

    /// Runs the shell's 30 Hz frames for `elapsed` seconds.
    pub fn advance(&mut self, elapsed: f32) {
        // GameClient::update returns early during the intro: no windows update.
        if self.in_intro() {
            if self.intro.is_some() || self.pending_movie.is_some() {
                self.advance_intro(elapsed);
            } else if let Some(title) = &mut self.title {
                // ShellGameLoadScreen::init holds the title for three seconds, and
                // it stays until the shell map has loaded.
                *title += elapsed;
                if *title + 1e-3 >= 3.0 && !self.shell_map_loading {
                    self.title = None;
                    self.w
                        .hidden
                        .remove(&format!("{SHELL_LOAD}StaticTextLegal"));
                }
            }
            return;
        }
        self.advance_briefing(elapsed);
        self.still = (self.still + elapsed).min(60.0);
        self.credit = (self.credit + elapsed).min(0.25);
        while self.credit >= FRAME {
            self.credit -= FRAME;
            self.update();
        }
        // The load screen's game starts once a frame has drawn it and its movie
        // has played.
        let movie = self.briefing.as_ref().is_some_and(|b| !b.done) || self.pending_movie.is_some();
        if let Some(load) = &mut self.load_screen
            && load.request.is_some()
            && !movie
        {
            if load.drawn {
                self.requests.extend(load.request.take());
            } else {
                load.drawn = true;
            }
        }
    }
    /// The first shell of the run plays the intro (m_playIntro), from the EA logo.
    pub fn play_intro(&mut self, vfs: &VirtualFileSystem) {
        self.title = Some(0.0);
        self.hide(&format!("{SHELL_LOAD}StaticTextLegal"), false);
        self.intro = self.open_movie(vfs, "EALogoMovie").map(|stream| Intro {
            stream,
            sizzle: false,
            elapsed: 0.0,
            copyright: None,
        });
        if self.intro.is_none() {
            self.pending_movie = Some(("Sizzle".into(), MovieUse::Sizzle));
        }
    }
    fn in_intro(&self) -> bool {
        self.intro.is_some()
            || self.title.is_some()
            || self
                .pending_movie
                .as_ref()
                .is_some_and(|(_, u)| matches!(u, MovieUse::Sizzle | MovieUse::Final))
    }
    /// `TheVideoPlayer->open`, its sound track handed to the host.
    fn open_movie(&mut self, vfs: &VirtualFileSystem, label: &str) -> Option<crate::movie::Stream> {
        let mut stream = self.videos.open(vfs, label)?;
        self.movie_audio = stream.take_audio();
        Some(stream)
    }
    /// Opens the movie a screen asked for (the host calls this each frame).
    pub fn load_movies(&mut self, vfs: &VirtualFileSystem) {
        // WindowVideoManager::playMovie replaces the window's movie.
        for (window, label) in std::mem::take(&mut self.pending_windows) {
            self.window_movies.retain(|(w, _)| *w != window);
            if let Some(stream) = self.videos.open(vfs, &label) {
                self.window_movies.push((window, stream));
            }
        }
        let Some((label, use_)) = self.pending_movie.take() else {
            return;
        };
        let stream = self.open_movie(vfs, &label);
        match (use_, stream) {
            (MovieUse::Sizzle | MovieUse::Final, stream) => {
                self.intro = stream.map(|stream| Intro {
                    stream,
                    sizzle: true,
                    elapsed: 0.0,
                    copyright: None,
                });
            }
            (MovieUse::Briefing, Some(stream)) => {
                if self.generals.is_none() {
                    self.hide(&format!("{SP_LOAD}Percent"), false);
                }
                self.briefing = Some(Briefing {
                    stream,
                    shifted: -FRAME_FUDGE_ADD + 1,
                    counted: 0,
                    done: false,
                });
            }
            (MovieUse::Briefing, None) => self.challenge_min_spec(),
        }
    }
    /// `Display::update` for the intro: the logo's last frame shows GUI:EACopyright
    /// and holds until five seconds since the logo opened and three since the
    /// copyright showed; then the sizzle plays to its end and the shell shows.
    fn advance_intro(&mut self, elapsed: f32) {
        let Some(intro) = &mut self.intro else {
            return;
        };
        intro.stream.advance(elapsed);
        intro.elapsed += elapsed;
        let last = intro.stream.frame_index() >= intro.stream.frame_count();
        if intro.sizzle {
            if intro.stream.finished() {
                self.intro = None;
            }
        } else if last || intro.stream.finished() {
            let shown = *intro.copyright.get_or_insert(intro.elapsed);
            if intro.elapsed > 5.0 && intro.elapsed - shown > 3.0 {
                self.intro = None;
                // m_afterIntro with m_playSizzle.
                self.pending_movie = Some(("Sizzle".into(), MovieUse::Sizzle));
            }
        }
    }
    /// The load screens' movie loop: each frame after the first advances the bar
    /// every frameCount / FRAME_FUDGE_ADD frames (`shiftedPercent`, shown as
    /// `(shiftedPercent + FRAME_FUDGE_ADD) / 1.3`), until the second last frame. A
    /// challenge then runs `activatePieces` and steps its window movies
    /// (`WindowVideoManager::update`) each frame, keeps the movie's last frame and
    /// plays the taunt; a single player mission hides the percent and lets the
    /// background show through.
    fn advance_briefing(&mut self, elapsed: f32) {
        let Some(b) = &mut self.briefing else { return };
        if b.done {
            return;
        }
        b.stream.advance(elapsed);
        let count = b.stream.frame_count();
        let step = count / FRAME_FUDGE_ADD as usize;
        let index = b.stream.frame_index().min(count.saturating_sub(1));
        let (from, period) = (b.counted + 1, b.stream.frame_period());
        let mut percent = None;
        for i in from..=index {
            if step > 0 && i % step == 0 {
                b.shifted = (b.shifted + 1).min(0);
                percent = Some(((b.shifted + FRAME_FUDGE_ADD) as f64 / 1.3) as i32);
            }
        }
        b.counted = b.counted.max(index);
        let done = index + 1 >= count;
        b.done = done;
        if let Some(percent) = percent {
            if let Some(load) = &mut self.load_screen {
                load.percent = percent;
            }
            if self.generals.is_none() {
                self.w
                    .text
                    .insert(format!("{SP_LOAD}Percent"), format!("{percent}%"));
            }
        }
        if self.generals.is_some() {
            for frame in from..=index {
                self.activate_pieces(frame);
                for (_, stream) in &mut self.window_movies {
                    stream.advance(period);
                }
            }
            if done {
                self.challenge_taunt();
            }
        } else if done {
            self.briefing = None;
            self.hide(&format!("{SP_LOAD}Percent"), true);
        }
    }
    fn update(&mut self) {
        self.frame += 1;
        self.handler.update(&mut self.w);
        match self.screen {
            Screen::Main => self.main_update(),
            Screen::Lobby => {
                self.lobby_update();
                self.lan_update();
            }
            Screen::LanLobby | Screen::DirectConnect => {
                self.lobby_update();
                self.lan_update();
            }
            Screen::SaveLoad | Screen::Replays => self.menu_update(),
            Screen::Credits => self.credits_update(),
            Screen::Challenge => self.challenge_update(),
            Screen::Loading => self.transfer_update(),
            Screen::Score => {
                // PopupReplayUpdate: "Replay Saved" closes the popup after a second.
                if let Some(at) = self.replay_popup.as_ref().and_then(|p| p.saved_at)
                    && self.frame.saturating_sub(at) >= 30
                {
                    self.close_replay_popup();
                }
            }
        }
        for sound in std::mem::take(&mut self.w.sounds) {
            self.sound(&sound);
        }
    }
    /// `W3DDisplay::draw` during the intro: the movie over the whole screen, then the
    /// copyright in black, centered 20 pixels above the bottom (CopyrightFont).
    fn draw_intro(&self, c: &mut Canvas) {
        let Some(intro) = &self.intro else {
            if self.title.is_some() && self.pending_movie.is_none() {
                let skin = self.skin([-1.0; 2]);
                self.layout(c, &skin, SHELL_LOAD);
            }
            return;
        };
        c.videos.push(crate::render::VideoDraw {
            rect: [0.0, 0.0, crate::render::WIDTH, crate::render::HEIGHT],
            after: 0,
            frame: intro.stream.frame.clone(),
        });
        if intro.copyright.is_some() {
            let font = crate::scene::bar_language_font(&self.bar, "CopyrightFont", true);
            let text = bar_label(&self.bar, "GUI:EACopyright");
            let (width, height) = (crate::text::width(&font, text), crate::text::height(&font));
            let x = crate::render::WIDTH / 2.0 - width / 2.0;
            let y = crate::render::HEIGHT - height - 20.0 * crate::text::pixel()[1];
            c.text(x, y, &font, text, [0.0, 0.0, 0.0, 1.0]);
        }
    }
    fn modal(&self) -> bool {
        self.message.is_some() || self.options.is_some()
    }
    pub fn draw(&self) -> Canvas {
        let mut c = Canvas::default();
        if self.in_intro() {
            self.draw_intro(&mut c);
            return c;
        }
        let cursor = if self.modal() || self.over_list(self.cursor) {
            [-1.0; 2]
        } else {
            self.cursor
        };
        let skin = self.skin(cursor);
        if !self.shell_map {
            self.layout(&mut c, &skin, BLANK);
        }
        match self.screen {
            Screen::Main => self.layout(&mut c, &skin, MAIN),
            Screen::Loading => {
                if let Some(load) = &self.load_screen {
                    self.layout(&mut c, &skin, load.prefix);
                }
            }
            Screen::Lobby => {
                self.layout(&mut c, &skin, self.lobby_prefix());
                if self.select {
                    self.layout(&mut c, &skin, self.select_prefix());
                }
                if let Some(d) = &self.dropped {
                    self.combo_list(&mut c, &skin, d);
                }
            }
            Screen::Score => {
                self.layout(&mut c, &skin, SCORE);
                if self.replay_popup.is_some() {
                    self.layout(&mut c, &skin, POPUP_REPLAY);
                }
            }
            Screen::SaveLoad => {
                if let Some(menu) = &self.save_load {
                    let hidden = |w: &Window| self.w.hidden.get(&w.name).copied();
                    menu.draw(&mut c, &skin, self.frame, &hidden);
                }
            }
            Screen::LanLobby => {
                self.layout(&mut c, &skin, LAN_LOBBY);
                self.lan_game_info(&mut c, &skin);
            }
            Screen::DirectConnect => {
                self.layout(&mut c, &skin, DIRECT);
                if let Some(d) = &self.dropped {
                    self.combo_list(&mut c, &skin, d);
                }
            }
            Screen::Replays => self.layout(&mut c, &skin, REPLAYS),
            Screen::Credits => self.layout(&mut c, &skin, CREDITS),
            Screen::Challenge => self.layout(&mut c, &skin, CHALLENGE),
        }
        self.handler.draw(&mut c, &skin);
        let skin = self.skin(self.cursor);
        if let Some(values) = &self.options {
            scene::options(&mut c, &skin, values);
        }
        if let Some((message, _)) = &self.message {
            // gogoMessageBox's modal dimming under the box.
            c.fill(
                [0.0, 0.0, crate::render::WIDTH, crate::render::HEIGHT],
                [0.0, 0.0, 0.0, 0.5],
            );
            message.draw(&mut c, &skin);
        }
        if let Some(tip) = self.tooltip() {
            let still = (self.still * 1000.0) as u32;
            scene::draw_cursor_tooltip(&mut c, &self.bar, &tip, self.cursor, still, None);
        }
        c
    }
    /// The mouse tooltip GameWindowManager sets for the window under the cursor: its
    /// tooltip callback's text, else its TOOLTIPTEXT. Message boxes have none; the
    /// open player template list shows the hovered side's ArmyTooltip at once.
    fn tooltip(&self) -> Option<scene::CursorTip> {
        if self.message.is_some() {
            return None;
        }
        let label = |l: &str| scene::bar_label(&self.bar, l).to_owned();
        if let Some(d) = &self.dropped {
            if !self.over_list(self.cursor) {
                return None;
            }
            // playerTemplateListBoxTooltip, with no delay.
            let short = d.window.rsplit(':').next().unwrap_or_default();
            if !short.starts_with("ComboBoxPlayerTemplate") {
                return None;
            }
            let (entries, _) = self.combo(short)?;
            let row = self.combo_row(d)?;
            let tip = self.army_tooltip(entries.get(row)?.2);
            return Some(scene::CursorTip {
                delay: Some(0),
                ..scene::CursorTip::new(tip)
            });
        }
        let hidden = |w: &Window| {
            if self.options.is_some() && w.name.starts_with(scene::OPTIONS) {
                return w.has("HIDDEN") && !w.name.ends_with("WinAdvancedDisplayOptions");
            }
            self.w
                .hidden
                .get(&w.name)
                .copied()
                .unwrap_or_else(|| w.has("HIDDEN"))
        };
        let prefixes: &[&'static str] = match self.screen {
            _ if self.options.is_some() => &[scene::OPTIONS],
            Screen::Main => &[MAIN],
            Screen::Lobby if self.select && self.lan.is_some() => &[LAN_SELECT, LAN_GAME],
            Screen::Lobby if self.select => &[SELECT, LOBBY],
            Screen::Lobby if self.lan.is_some() => &[LAN_GAME],
            Screen::Lobby => &[LOBBY],
            Screen::LanLobby => &[LAN_LOBBY],
            Screen::DirectConnect => &[DIRECT],
            Screen::Score if self.replay_popup.is_some() => &[POPUP_REPLAY],
            Screen::Score => &[SCORE],
            Screen::Replays => &[REPLAYS],
            Screen::Challenge => &[CHALLENGE],
            Screen::SaveLoad | Screen::Credits | Screen::Loading => &[],
        };
        for &prefix in prefixes {
            let place = |short: &str, w: &Window| {
                if prefix == scene::OPTIONS {
                    let values = self.options.as_ref()?;
                    return scene::options_shown(short, w, values).then(|| rect(w));
                }
                let look = self.look(prefix, short, w)?;
                Some(look.rect.unwrap_or_else(|| rect(w)))
            };
            let Some(i) = scene::window_under(&self.bar, prefix, hidden, place, self.cursor) else {
                continue;
            };
            let w = &self.bar.windows[i];
            let short = w.name.strip_prefix(prefix).unwrap_or_default();
            if let Some(tip) = self.lan_tooltip(prefix, short, w) {
                return (!tip.is_empty()).then(|| scene::CursorTip::new(tip));
            }
            let text = match (canonical(prefix), short) {
                (LOBBY, s) if s.starts_with("ComboBoxPlayerTemplate") => {
                    // playerTemplateComboBoxTooltip: the chosen army's tooltip (none
                    // for an observer).
                    let i: usize = s
                        .trim_start_matches("ComboBoxPlayerTemplate")
                        .parse()
                        .ok()?;
                    match self.slots.get(i)?.template {
                        t if t < -1 => String::new(),
                        t => self.army_tooltip(t),
                    }
                }
                (LOBBY | SELECT, s) if s.starts_with("ButtonMapStartPosition") => {
                    // positionStartSpots: the taking slot's number, else any start.
                    let i: i32 = s
                        .trim_start_matches("ButtonMapStartPosition")
                        .parse()
                        .ok()?;
                    match self.slots.iter().position(|s| s.start == i) {
                        Some(j) => {
                            scene::printf(&label("TOOLTIP:StartPositionN"), &[(j + 1) as f64])
                        }
                        None => label("TOOLTIP:StartPosition"),
                    }
                }
                (LOBBY, "MapWindow") => label(self.marker_tooltip(rect(w))?),
                (LOBBY, "ListboxInfo") => {
                    // BattleHonorTooltip, wrapped half as wide again.
                    let tip = self
                        .honor_cells(w, rect(w))
                        .into_iter()
                        .find(|c| inside(self.cursor, c.cell))
                        .map_or_else(|| "TOOLTIP:BattleHonors".to_owned(), |c| c.tip);
                    return Some(scene::CursorTip {
                        width: 1.5,
                        ..scene::CursorTip::new(label(&tip))
                    });
                }
                (SELECT, "ListboxMap") if prefix == SELECT => {
                    // mapListTooltipFunc (LanMapSelectMenu sets none): the row's star.
                    let map = self.map_rows().get(self.map_list_row()?).copied()?;
                    let tip = match self.map_star(map) {
                        None => "TOOLTIP:MapNoSuccess",
                        Some("Star-Bronze") => "TOOLTIP:MapEasySuccess",
                        Some("Star-Silver") => "TOOLTIP:MapMediumSuccess",
                        Some("Star-Gold") => "TOOLTIP:MapHardSuccess",
                        Some(_) => "TOOLTIP:MapMaxBrutalSuccess",
                    };
                    label(tip)
                }
                _ => label(w.tooltip.as_deref()?),
            };
            return (!text.is_empty()).then(|| scene::CursorTip::new(text));
        }
        None
    }
    /// playerTemplateListBoxTooltip's ArmyTooltip, BioStrategyLong_Random for Random.
    fn army_tooltip(&self, template: i32) -> String {
        let label = match usize::try_from(template) {
            Ok(i) => self.factions.get(i).map_or("", |f| f.tooltip.as_str()),
            Err(_) => "TOOLTIP:BioStrategyLong_Random",
        };
        scene::bar_label(&self.bar, label).to_owned()
    }
    /// MapSelectorTooltip: a tech building's or supply dock's marker under the cursor
    /// in the lobby's map preview.
    fn marker_tooltip(&self, [x, y, w, h]: [f32; 4]) -> Option<&'static str> {
        let map = self.select_map()?;
        let ex = map.extent[2] - map.extent[0];
        let ey = map.extent[3] - map.extent[1];
        let [ul0, lr0] = draw_positions([0.0, 0.0, w, h], map.extent);
        let (sw, sh) = (lr0[0] - ul0[0], lr0[1] - ul0[1]);
        let over = |p: &[f32; 2]| {
            let px = (p[0] - map.extent[0]) / ex;
            let py = (p[1] - map.extent[1]) / ey;
            let mx = x + ((px * sw) - (MARKER / 2.0).trunc() + ul0[0]).trunc();
            let my = y + (((1.0 - py) * sh) - (MARKER / 2.0).trunc() + ul0[1]).trunc();
            let [cx, cy] = self.cursor;
            cx > mx && cx < mx + MARKER && cy > my && cy < my + MARKER
        };
        if map.techs.iter().any(over) {
            Some("TOOLTIP:TechBuilding")
        } else if map.supplies.iter().any(over) {
            Some("TOOLTIP:SupplyDock")
        } else {
            None
        }
    }
    /// ListboxMap's layout over the map rows.
    fn map_geometry(&self) -> Option<Geometry> {
        let w = bar_window(&self.bar, &format!("{}ListboxMap", self.select_prefix()))?;
        Some(saveload::geometry(&self.bar, w, self.map_rows().len()))
    }
    /// The map list row under the cursor, outside the scroll bar.
    fn map_list_row(&self) -> Option<usize> {
        let g = self.map_geometry()?;
        self.select_scroll.row_at(&g, self.cursor)
    }
    /// The screen's changes to one window (its text, enabled state and moves).
    fn look(&self, prefix: &str, short: &str, w: &Window) -> Option<Look> {
        let mut look = Look::default();
        if prefix == LAN_LOBBY {
            self.lan_lobby_look(short, &mut look);
            return Some(look);
        }
        if prefix == DIRECT {
            self.direct_look(short, &mut look);
            return Some(look);
        }
        match canonical(prefix) {
            MAIN => {
                look.disabled = UNPORTED.contains(&short);
            }
            LOBBY => {
                if self.select && Self::under_select(short) {
                    return None;
                }
                let digit = short
                    .chars()
                    .last()
                    .and_then(|c| c.to_digit(10))
                    .map(|d| d as usize);
                if let Some(i) = digit
                    && (short.starts_with("ComboBoxColor")
                        || short.starts_with("ComboBoxPlayerTemplate")
                        || short.starts_with("ComboBoxTeam"))
                {
                    look.disabled = !self.slot_enabled(i);
                }
                if short.starts_with("ButtonMapStartPosition") {
                    let i = digit?;
                    let rects = self.start_rects(self.lobby_prefix(), "MapWindow");
                    look.rect = Some(rects.get(i).copied().flatten()?);
                    // updateMapStartSpots: the slot number on its start.
                    look.text = Some(
                        self.slots
                            .iter()
                            .position(|s| s.start == i as i32)
                            .map(|j| bar_label(&self.bar, &format!("NUMBER:{}", j + 1)).to_owned())
                            .unwrap_or_default(),
                    );
                }
                match short {
                    "ButtonSelectMap" | "ButtonStart" | "ButtonBack" if self.select => {
                        look.disabled = true;
                    }
                    "ButtonReset" | "ButtonBack" if self.select => look.disabled = true,
                    "TextEntryMapDisplay" => {
                        look.text = Some(
                            self.map_info()
                                .map_or_else(String::new, |m| m.display.clone()),
                        );
                    }
                    "CheckboxLimitSuperweapons" => look.checked = self.superweapon_limit,
                    "SliderGameSpeed" => {
                        look.value = (self.fps - 15) as f32 / (61 - 15) as f32;
                    }
                    "StaticTextGameSpeed" => {
                        // setFPSTextBox: "--" past the limit, disabled at the default.
                        look.text = Some(if self.fps > NO_FPS_LIMIT {
                            "--".into()
                        } else {
                            format!("{:2}", self.fps)
                        });
                        look.disabled = self.fps == 30;
                    }
                    _ => {}
                }
                if self.lan.is_some() && !self.lan_game_look(short, &mut look) {
                    return None;
                }
            }
            SELECT => {
                if short.starts_with("ButtonMapStartPosition") {
                    let i = short.chars().last()?.to_digit(10)? as usize;
                    look.rect = Some(
                        self.start_rects(self.select_prefix(), "WinMapPreview")
                            .get(i)
                            .copied()
                            .flatten()?,
                    );
                    look.disabled = true;
                }
                look.checked = match short {
                    "RadioButtonSystemMaps" => !self.user_maps,
                    "RadioButtonUserMaps" => self.user_maps,
                    _ => false,
                };
            }
            SCORE => {
                // canSaveReplay, and ScoreScreenEnableControls(FALSE) under the popup.
                let popup = self.replay_popup.is_some();
                let recorded = self.score.as_ref().is_some_and(|r| r.recorded);
                match short {
                    "ButtonSaveReplay" => look.disabled = popup || !recorded,
                    "ButtonOk" => look.disabled = popup,
                    _ => {}
                }
                if let Some(i) = short
                    .strip_prefix("StaticTextPlayer")
                    .and_then(|d| d.parse().ok())
                    .or_else(|| {
                        COUNTS
                            .iter()
                            .find_map(|c| short.strip_prefix(c).and_then(|d| d.parse().ok()))
                    })
                    && let Some(row) = self.score_row(i)
                {
                    // winSetEnabledTextColors: the player's color (an observer's white)
                    // over the window's border.
                    let color = if row.observer { [255; 4] } else { row.color };
                    look.colors = Some([color, w.text_colors[1]]);
                }
            }
            CHALLENGE => self.challenge_look(short, w, &mut look),
            SHELL_LOAD if self.title.is_some() => {
                // The first load: TitleScreen with the legal text, no progress bar.
                match short {
                    "ParentShellGameLoadScreen" => look.image = Some("TitleScreen".into()),
                    "ProgressLoad" => return None,
                    _ => {}
                }
            }
            transfer::MAP_TRANSFER => {
                let load = self.load_screen.as_ref()?;
                look.colors = load.colors.get(&w.name).copied();
                if let Some(row) = short
                    .strip_prefix("ProgressLoad")
                    .and_then(|d| d.parse::<usize>().ok())
                {
                    let progress = self.transfer.as_ref().map_or(0, |t| t.progress[row].0);
                    look.value = progress as f32 / 100.0;
                    // MapTransferLoadScreen::init: the bar in the row's house color.
                    look.bar_color = load
                        .colors
                        .get(&format!("{}StaticTextPlayer{row}", transfer::MAP_TRANSFER))
                        .map(|c| c[0]);
                }
            }
            MP_LOAD | SP_LOAD | CHALLENGE_LOAD | SHELL_LOAD => {
                let load = self.load_screen.as_ref()?;
                look.colors = load.colors.get(&w.name).copied();
                look.bar_image = load.bar_images.get(&w.name).cloned();
                // MultiPlayerLoadScreen::processProgress: the local slot's (row 0) bar.
                if short == "ProgressLoad" || short == "ProgressLoad0" {
                    look.value = load.percent as f32 / 100.0;
                }
                if let Some(i) = short
                    .strip_prefix("ButtonMapStartPosition")
                    .and_then(|d| d.parse::<usize>().ok())
                {
                    let rects = self.start_rects(MP_LOAD, "WinMapPreview");
                    look.rect = Some(rects.get(i).copied().flatten()?);
                }
            }
            POPUP_REPLAY => {
                let popup = self.replay_popup.as_ref()?;
                if short == "PopupReplaySaved" {
                    return popup.saved_at.is_some().then(Look::default);
                }
                // GEM_UPDATE_TEXT: Save needs a name.
                look.disabled = short == "ButtonSave" && popup.name.is_empty();
            }
            _ => {}
        }
        Some(look)
    }
    /// One layout through `draw_layout_with`: the hidden overrides, the screen's look,
    /// the transition text and the shell's gadget draws.
    fn layout(&self, c: &mut Canvas, skin: &Skin, prefix: &str) {
        scene::draw_layout_with(
            c,
            &self.bar,
            prefix,
            |w| {
                self.w
                    .hidden
                    .get(&w.name)
                    .copied()
                    .unwrap_or_else(|| w.has("HIDDEN"))
            },
            |c, short, w| {
                let mut look = self.look(prefix, short, w)?;
                if let Some(text) = self.w.text.get(&w.name) {
                    look.text = Some(text.clone());
                }
                if look.image.is_none() {
                    look.image = self.w.images.get(&w.name).cloned();
                }
                let at = look.rect.unwrap_or_else(|| rect(w));
                if w.draw == "W3DNoDraw" || self.gadget(c, skin, prefix, short, w, &look, at) {
                    return Some(());
                }
                if !w.has("SEE_THRU") {
                    scene::draw_window(c, skin, w, &look);
                }
                // W3DGameWinDefaultDraw: the window's video buffer over its image.
                if let Some(frame) = self.window_video(prefix, short, w) {
                    c.videos.push(crate::render::VideoDraw {
                        rect: at,
                        after: c.vertices.len(),
                        frame,
                    });
                }
                Some(())
            },
        );
    }
    /// A window's video buffer: the load screens' mission movie on their parent
    /// window, and WindowVideoManager's movies.
    fn window_video(
        &self,
        prefix: &str,
        short: &str,
        w: &Window,
    ) -> Option<std::sync::Arc<crate::movie::Frame>> {
        match (prefix, short) {
            (SP_LOAD, "ParentSinglePlayerLoadScreen")
            | (CHALLENGE_LOAD, "ParentChallengeLoadScreen") => {
                self.briefing.as_ref().map(|b| b.stream.frame.clone())
            }
            _ => self
                .window_movies
                .iter()
                .find(|(name, _)| *name == w.name)
                .map(|(_, stream)| stream.frame.clone()),
        }
    }
    /// The gadgets `scene::draw_window` does not draw; true when drawn here.
    #[allow(clippy::too_many_arguments)]
    fn gadget(
        &self,
        c: &mut Canvas,
        skin: &Skin,
        prefix: &str,
        short: &str,
        w: &Window,
        look: &Look,
        at: [f32; 4],
    ) -> bool {
        let state = gadget_state(skin, w, look, at);
        if self.lan_gadget(c, skin, prefix, short, w, at, state) {
            return true;
        }
        match (canonical(prefix), short) {
            (SCORE, "ParentScoreScreen") => {
                // grabMultiPlayerInfo's MutiPlayer_ScoreScreen.
                if let Some(r) = skin.art("MutiPlayer_ScoreScreen") {
                    c.image(at, r.uv, [1.0; 3]);
                }
                true
            }
            (SCORE, s) if s.starts_with("GameWindowWinner") => {
                let i: usize = s["GameWindowWinner".len()..].parse().unwrap_or(0);
                if let Some(r) = self.score_row(i).and_then(|row| skin.art(&row.side_icon)) {
                    c.image(at, r.uv, [1.0; 3]);
                }
                true
            }
            (LOBBY, "MapWindow") | (SELECT, "WinMapPreview") => {
                self.map_preview(c, skin, at);
                true
            }
            (MP_LOAD, "WinMapPreview") => {
                // getMapPreviewImage as the window's image, else its plain draw.
                match skin.art(PREVIEW).filter(|_| self.preview_found) {
                    Some(r) => c.image(at, r.uv, [1.0; 3]),
                    None => scene::draw_window(c, skin, w, look),
                }
                true
            }
            (LOBBY, "ListboxInfo") => {
                self.honors(c, skin, w, at);
                true
            }
            (SCORE, "ListboxWarschoolAdvice") => {
                // GadgetListBoxAddEntryText of "\n\n" and the tip, word wrapped, in
                // GSCOLOR_DEFAULT white.
                scene::draw_window(c, skin, w, look);
                if let Some(label) = self.score.as_ref().and_then(|r| r.advice.as_deref()) {
                    let font = scene::bar_font(skin.bar, w);
                    let text = format!("\n\n{}", scene::bar_label(skin.bar, label));
                    let lines = crate::text::wrap(&font, &text, at[2] - 4.0);
                    let g = saveload::geometry(skin.bar, w, lines.len());
                    c.clip = Some([
                        at[0] + 1.0,
                        at[1] + 1.0,
                        at[0] + at[2] - 1.0,
                        at[1] + at[3] - 1.0,
                    ]);
                    for (n, dy) in Scroll::default().synced(&g).shown(&g) {
                        c.text_dropped(
                            at[0] + 2.0,
                            at[1] + 4.0 + dy,
                            &font,
                            &lines[n],
                            [[1.0; 4], [0.0, 0.0, 0.0, 1.0]],
                        );
                    }
                    c.clip = None;
                }
                true
            }
            (CREDITS, "WinTextDraw") => {
                self.credits_draw(c);
                true
            }
            (SELECT, "ListboxMap") => {
                self.map_list(c, skin, w, at, state);
                true
            }
            (REPLAYS, "ListboxReplayFiles") => {
                let rows = self.replay_rows(&self.replays);
                let list = &self.replays;
                saveload::draw_list(c, skin, w, &rows, list.selected, &list.scroll, false);
                true
            }
            (POPUP_REPLAY, "ListboxGames") => {
                if let Some(popup) = &self.replay_popup {
                    let rows = self.replay_rows(&popup.list);
                    let list = &popup.list;
                    saveload::draw_list(c, skin, w, &rows, list.selected, &list.scroll, false);
                }
                true
            }
            (POPUP_REPLAY, "TextEntryReplayName") => {
                let name = self.replay_popup.as_ref().map_or("", |p| p.name.as_str());
                let text = if self.typing && (self.frame / 15).is_multiple_of(2) {
                    format!("{name}_")
                } else {
                    name.to_owned()
                };
                text_entry(c, skin, w, at, state, &text, None);
                true
            }
            (LOBBY, "TextEntryPlayerName") => {
                let text = if self.typing && (self.frame / 15).is_multiple_of(2) {
                    format!("{}_", self.name)
                } else {
                    self.name.clone()
                };
                text_entry(c, skin, w, at, state, &text, None);
                true
            }
            _ if scene::gadget_draw(w) == Some(scene::Gadget::ComboBox) => {
                let (entries, selected) = self.combo(short).unwrap_or_default();
                let entry = entries.iter().find(|e| e.2 == selected);
                let open = self.dropped.as_ref().is_some_and(|d| d.window == w.name);
                combo_closed(c, skin, w, at, state, entry, open);
                true
            }
            _ if scene::gadget_draw(w) == Some(scene::Gadget::RadioButton) => {
                radio(c, skin, w, at, state, look);
                true
            }
            _ if scene::gadget_draw(w) == Some(scene::Gadget::ListBox) => {
                // An empty list box (the War School advice draws on its own).
                scene::box_and_border(c, at, w.enabled[0].color, w.enabled[0].border);
                true
            }
            _ => false,
        }
    }
    /// W3DDrawMapPreview with drawSkinnyBorder.
    fn map_preview(&self, c: &mut Canvas, skin: &Skin, [x, y, w, h]: [f32; 4]) {
        let Some(map) = self.select_map() else {
            skinny_border(c, skin, [x - 1.0, y - 1.0, w + 2.0, h + 2.0]);
            return;
        };
        let [ul, lr] = draw_positions([x, y, w, h], map.extent);
        let black = [0.0, 0.0, 0.0, 1.0];
        let line = rgba([50, 50, 50, 255]);
        let ex = map.extent[2] - map.extent[0];
        let ey = map.extent[3] - map.extent[1];
        if ex / w >= ey / h {
            c.fill([x, y, w, ul[1] - y - 1.0], black);
            c.fill([x, lr[1] + 1.0, w, y + h - lr[1] - 1.0], black);
            c.fill([x, ul[1], w, 1.0], line);
            c.fill([x, lr[1] + 1.0, w, 1.0], line);
        } else {
            c.fill([x, y, ul[0] - x - 1.0, h], black);
            c.fill([lr[0] + 1.0, y, w - (lr[0] - x) - 1.0, h], black);
            c.fill([ul[0], y, 1.0, h], line);
            c.fill([lr[0] + 1.0, y, 1.0, h], line);
        }
        let inner = [ul[0], ul[1], lr[0] - ul[0], lr[1] - ul[1]];
        let image = if self.preview_found {
            skin.art(PREVIEW)
        } else {
            skin.art("UnknownMap")
        };
        match image {
            Some(r) => c.image(inner, r.uv, [1.0; 3]),
            None => c.fill(inner, line),
        }
        // positionAdditionalImages: each marker pushed to the front of its list.
        let [ul0, lr0] = draw_positions([0.0, 0.0, w, h], map.extent);
        let (sw, sh) = (lr0[0] - ul0[0], lr0[1] - ul0[1]);
        let marker = |p: &[f32; 2]| {
            let px = (p[0] - map.extent[0]) / ex;
            let py = (p[1] - map.extent[1]) / ey;
            [
                x + ((px * sw) - (MARKER / 2.0).trunc() + ul0[0]).trunc(),
                y + (((1.0 - py) * sh) - (MARKER / 2.0).trunc() + ul0[1]).trunc(),
            ]
        };
        for (image, points) in [("TecBuilding", &map.techs), ("Cash", &map.supplies)] {
            if let Some(r) = skin.art(image) {
                for p in points.iter().rev() {
                    let [mx, my] = marker(p);
                    c.image([mx, my, MARKER, MARKER], r.uv, [1.0; 3]);
                }
            }
        }
        skinny_border(c, skin, [x - 1.0, y - 1.0, w + 2.0, h + 2.0]);
    }
    /// populateSkirmishBattleHonors in ListboxInfo's six columns.
    fn honors(&self, c: &mut Canvas, skin: &Skin, w: &Window, at: [f32; 4]) {
        scene::box_and_border(c, at, w.enabled[0].color, w.enabled[0].border);
        for cell in self.honor_cells(w, at) {
            if let Some(r) = skin.art(cell.image) {
                let color = if cell.enabled {
                    [1.0; 4]
                } else {
                    rgba([80, 80, 80, 255])
                };
                c.image_rgba(cell.image_rect, r.uv, color);
            }
        }
    }
    /// populateSkirmishBattleHonors' two rows of InsertBattleHonor images, each with
    /// its cell and BattleHonorTooltip's label (a `Disabled` one when not gained).
    fn honor_cells(&self, w: &Window, at: [f32; 4]) -> Vec<HonorCell> {
        let s = &self.stats;
        let has = |bit: u32| s.honors & bit != 0;
        let official: Vec<&MapInfo> = self
            .maps
            .iter()
            .filter(|m| m.official && m.multiplayer)
            .collect();
        let medal = |i: usize| {
            official
                .iter()
                .all(|m| (i..3).any(|j| s.endurance(&m.key, j) > 0))
        };
        let endurance = if medal(2) {
            ("Endurance_G", true)
        } else if medal(1) {
            ("Endurance_S", true)
        } else if medal(0) {
            ("Endurance_B", true)
        } else {
            ("Endurance_B", false)
        };
        let (blitz, blitz_tip) = if has(HONOR_BLITZ5) {
            (("HonorBlitz5", true), "Blitz5")
        } else if has(HONOR_BLITZ10) {
            (("HonorBlitz10", true), "Blitz10")
        } else {
            (("HonorBlitz10", false), "BlitzDisabled")
        };
        let best = s.best_streak;
        let (streak, streak_tip) = match best {
            n if n >= 1000 => (("HonorStreak_1000", true), "Streak1000"),
            n if n >= 500 => (("HonorStreak_500", true), "Streak500"),
            n if n >= 100 => (("HonorStreak_100", true), "Streak100"),
            n if n >= 25 => (("HonorStreak_G", true), "Streak25"),
            n if n >= 10 => (("HonorStreak_S", true), "Streak10"),
            n if n >= 3 => (("HonorStreak_B", true), "Streak3"),
            _ => (("HonorStreak_B", false), "StreakDisabled"),
        };
        let (wins, wins_tip) = match s.wins {
            n if n >= 10000 => (("Domination_10000", true), "Domination10000"),
            n if n >= 1000 => (("Domination_1000", true), "Domination1000"),
            n if n >= 500 => (("Domination_500", true), "Domination500"),
            n if n >= 100 => (("Domination_100", true), "Domination100"),
            _ => (("Domination_100", false), "DominationDisabled"),
        };
        let ultimate = official
            .iter()
            .all(|m| s.endurance(&m.key, 2) >= m.players as i32 - 1);
        let gained = |(image, enabled): (&'static str, bool), tip: &str| {
            let suffix = if enabled { "" } else { "Disabled" };
            (image, enabled, format!("TOOLTIP:BattleHonor{tip}{suffix}"))
        };
        let fixed = |(image, enabled): (&'static str, bool), tip: &str| {
            (image, enabled, format!("TOOLTIP:BattleHonor{tip}"))
        };
        let campaign = |key: &str, side: &'static str| match side {
            "China" => s.campaign_medal(
                &[key.into()],
                ["ChinaCampaign_B", "ChinaCampaign_S", "ChinaCampaign_G"],
            ),
            "GLA" => s.campaign_medal(
                &[key.into()],
                ["GLACampaign_B", "GLACampaign_S", "GLACampaign_G"],
            ),
            _ => s.campaign_medal(
                &[key.into()],
                ["USACampaign_B", "USACampaign_S", "USACampaign_G"],
            ),
        };
        let challenges: Vec<String> = (0..crate::campaign::GENERALS)
            .map(|i| format!("ChallengeCampaign{i}"))
            .collect();
        let challenge = s.campaign_medal(
            &challenges,
            ["Challenge_Bronz", "Challenge_Silver", "Challenge_Gold"],
        );
        let rows: [[(&str, bool, String); 6]; 2] = [
            [
                gained(campaign("CHINACampaign", "China"), "CampaignChina"),
                gained(campaign("GLACampaign", "GLA"), "CampaignGLA"),
                gained(campaign("USACampaign", "USA"), "CampaignUSA"),
                gained(challenge, "CampaignChallenge"),
                gained(("HonorAirWing", has(HONOR_AIR_WING)), "AirWing"),
                gained(("HonorBattleTank", has(HONOR_BATTLE_TANK)), "BattleTank"),
            ],
            [
                gained(endurance, "Endurance"),
                gained(("Apocalypse", has(HONOR_APOCALYPSE)), "Apocalypse"),
                fixed(blitz, blitz_tip),
                fixed(streak, streak_tip),
                fixed(wins, wins_tip),
                gained(("Ultimate", ultimate), "Ultimate"),
            ],
        ];
        // Rows 0 and 2 hold a 10 pixel spacer image (11 high with its pad).
        let [px, py] = crate::text::pixel();
        let widths: Vec<f32> = w
            .numbers("COLUMNSWIDTH")
            .iter()
            .map(|&p| (at[2] * p as f32 / 100.0 / px).trunc() * px)
            .collect();
        let mut cells = vec![];
        let mut row_y = at[1] + 4.0 * py + 12.0 * py;
        for row in rows {
            let height = HONOR[1] + 1.0;
            let mut column_x = at[0];
            for (j, (image, enabled, tip)) in row.into_iter().enumerate() {
                let column = widths.get(j).copied().unwrap_or(at[2] / 6.0);
                let mut width = HONOR[0];
                if j == 0 {
                    width -= 1.0;
                }
                let ox = if width < column {
                    column_x + ((column - width) / 2.0).trunc()
                } else {
                    column_x
                };
                cells.push(HonorCell {
                    image,
                    enabled,
                    tip,
                    cell: [column_x, row_y, column, height + 1.0],
                    image_rect: [ox.max(at[0] + 1.0), row_y + 1.0, width, HONOR[1]],
                });
                column_x += column;
            }
            row_y += height + 1.0 + 12.0 * py;
        }
        cells
    }
    /// ListboxMap: the star and map name rows with the selection's hilite bar.
    fn map_list(&self, c: &mut Canvas, skin: &Skin, w: &Window, at: [f32; 4], state: usize) {
        scene::box_and_border(c, at, w.enabled[0].color, w.enabled[0].border);
        let rows = self.map_rows();
        let font = bar_font(&self.bar, w);
        let g = saveload::geometry(&self.bar, w, rows.len());
        let line = g.line;
        let scroll = self.select_scroll.synced(&g);
        let width = at[2] - crate::listbox::WIDTH - 3.0;
        let widths = w.numbers("COLUMNSWIDTH");
        let star_w = (width * widths.first().copied().unwrap_or(5) as f32 / 100.0).trunc();
        let star = skin
            .art("Star-Gold")
            .map_or(10.0, |r| r.size[0])
            .min(star_w);
        let data = if state == 2 { &w.hilite } else { &w.enabled };
        let top = at[1] + 4.0;
        c.clip = Some([
            at[0] + 1.0,
            top - 3.0,
            at[0] + width - 1.0,
            at[1] + at[3] - 1.0,
        ]);
        for (n, dy) in scroll.shown(&g) {
            let map = rows[n];
            let y = top + dy;
            if n == self.select_row {
                let piece = |i: usize| {
                    data.get(i)
                        .and_then(|d| d.image.as_deref())
                        .and_then(|n| skin.art(n))
                };
                if let (Some(l), Some(r), Some(m)) = (piece(1), piece(2), piece(3)) {
                    three_piece(c, [at[0] + 1.0, y, width - 1.0, line], [l, m, r]);
                }
            }
            if let Some(r) = self.map_star(map).and_then(|n| skin.art(n)) {
                let offset = ((star_w - star) / 2.0).trunc().max(0.0);
                c.image(
                    [
                        at[0] + 1.0 + offset,
                        y + 1.0 + ((line - 1.0 - star) / 2.0).trunc(),
                        star - 1.0,
                        star,
                    ],
                    r.uv,
                    [1.0; 3],
                );
            }
            c.text_dropped(
                at[0] + star_w + 1.0,
                y,
                &font,
                &map.display,
                [[1.0; 4], [0.0, 0.0, 0.0, 1.0]],
            );
        }
        c.clip = None;
        scroll_bar(c, skin, w, &g, &scroll);
    }
    fn list_visible(&self, name: &str) -> usize {
        let Some(w) = bar_window(&self.bar, name) else {
            return 1;
        };
        let font = bar_font(&self.bar, w);
        let line = crate::text::height(&font).max(11.0) + 1.0;
        (((rect(w)[3] - 4.0) / line).floor() as usize).max(1)
    }
    /// The open combo box's list (GadgetComboBox's drop-down list box).
    fn combo_list(&self, c: &mut Canvas, skin: &Skin, d: &Dropped) {
        let Some(w) = bar_window(&self.bar, &d.window) else {
            return;
        };
        let short = d.window.rsplit(':').next().unwrap_or_default();
        let Some((entries, selected)) = self.combo(short) else {
            return;
        };
        let (list, rows) = combo_rect(&self.bar, w, entries.len());
        let data = w.draw_data("COMBOBOXLISTBOXENABLED");
        // The list box's fill and border color under its image.
        if let Some(d) = data.first() {
            c.fill(list, rgba(d.color));
            c.open_rect(list, rgba(d.border));
        }
        if let Some(r) = data
            .first()
            .and_then(|d| d.image.as_deref())
            .and_then(|n| skin.art(n))
        {
            c.image(list, r.uv, [1.0; 3]);
        }
        let font = bar_font(&self.bar, w);
        let g = combo_geometry(&self.bar, w, entries.len());
        let line = g.line;
        let scroll = d.scroll.synced(&g);
        let scrolled = entries.len() > rows;
        let bar_w = if scrolled {
            crate::listbox::WIDTH + 2.0
        } else {
            0.0
        };
        let hot = self.combo_row(d).filter(|_| inside(self.cursor, list));
        c.clip = Some([
            list[0] + 1.0,
            list[1] + 1.0,
            list[0] + list[2] - 1.0,
            list[1] + list[3] - 1.0,
        ]);
        for (n, dy) in scroll.shown(&g) {
            let (text, color, data_value) = &entries[n];
            let y = list[1] + 2.0 + dy;
            let row = [list[0] + 1.0, y, list[2] - bar_w - 2.0, line];
            let highlight = if hot == Some(n) {
                Some(w.draw_data("COMBOBOXLISTBOXHILITE"))
            } else if *data_value == selected && hot.is_none() {
                Some(w.draw_data("COMBOBOXLISTBOXENABLED"))
            } else {
                None
            };
            if let Some(data) = highlight {
                let piece = |i: usize| {
                    data.get(i)
                        .and_then(|d| d.image.as_deref())
                        .and_then(|n| skin.art(n))
                };
                if let (Some(l), Some(r), Some(m)) = (piece(1), piece(2), piece(3)) {
                    three_piece(c, row, [l, m, r]);
                }
            }
            c.text_dropped(
                row[0] + 2.0,
                y + 1.0,
                &font,
                text,
                [rgba(*color), [0.0, 0.0, 0.0, 1.0]],
            );
        }
        c.clip = None;
        if scrolled {
            scroll_bar(c, skin, w, &g, &scroll);
        }
    }
    /// The open list's row under the cursor; an unscrolled list's rows run its width.
    fn combo_row(&self, d: &Dropped) -> Option<usize> {
        let w = bar_window(&self.bar, &d.window)?;
        let short = d.window.rsplit(':').next().unwrap_or_default();
        let (entries, _) = self.combo(short)?;
        let (list, rows) = combo_rect(&self.bar, w, entries.len());
        if !inside(self.cursor, list) {
            return None;
        }
        let mut g = combo_geometry(&self.bar, w, entries.len());
        if entries.len() <= rows {
            g.rect[2] += crate::listbox::WIDTH + 2.0;
        }
        d.scroll.row_at(&g, self.cursor)
    }

    /// The topmost enabled, shown window of the screen's layouts under the cursor.
    fn hit(&self) -> Option<(String, &'static str)> {
        if self.over_list(self.cursor) {
            return None;
        }
        let prefixes: &[&'static str] = match self.screen {
            Screen::Main => &[MAIN],
            Screen::Lobby if self.select && self.lan.is_some() => &[LAN_SELECT, LAN_GAME],
            Screen::Lobby if self.select => &[SELECT, LOBBY],
            Screen::Lobby if self.lan.is_some() => &[LAN_GAME],
            Screen::Lobby => &[LOBBY],
            Screen::LanLobby => &[LAN_LOBBY],
            Screen::DirectConnect => &[DIRECT],
            Screen::Score if self.replay_popup.is_some() => &[POPUP_REPLAY],
            Screen::Score => &[SCORE],
            Screen::Replays => &[REPLAYS],
            Screen::Challenge => &[CHALLENGE],
            Screen::SaveLoad | Screen::Credits | Screen::Loading => &[],
        };
        for &prefix in prefixes {
            for (i, w) in self.bar.windows.iter().enumerate().rev() {
                let Some(short) = w.name.strip_prefix(prefix) else {
                    continue;
                };
                if !matches!(
                    w.kind.as_str(),
                    "PUSHBUTTON"
                        | "CHECKBOX"
                        | "COMBOBOX"
                        | "SCROLLLISTBOX"
                        | "ENTRYFIELD"
                        | "RADIOBUTTON"
                        | "HORZSLIDER"
                ) || !w.has("ENABLED")
                    || !self.shown(i)
                {
                    continue;
                }
                let Some(look) = self.look(prefix, short, w) else {
                    continue;
                };
                if look.disabled {
                    continue;
                }
                if inside(self.cursor, look.rect.unwrap_or_else(|| rect(w))) {
                    return Some((short.to_owned(), prefix));
                }
            }
            if canonical(prefix) == SELECT
                && bar_window(&self.bar, &format!("{prefix}WinGadgetBorder"))
                    .is_some_and(|w| inside(self.cursor, rect(w)))
            {
                return None;
            }
        }
        None
    }
    pub fn mouse_move(&mut self, at: [f32; 2]) {
        if at != self.cursor {
            self.still = 0.0;
        }
        self.cursor = at;
        if self.in_intro() {
            return;
        }
        if self.held.is_some() {
            self.drag_lists();
        }
        if let Some(i) = self.volume_drag
            && let Some(value) = scene::volume_at(&self.bar, i, at)
            && let Some(values) = &mut self.options
        {
            values.set_slider(i, value);
        }
        if self.screen == Screen::Main && self.main.not_shown {
            let first = *self.main.first_mouse.get_or_insert(at);
            // 20 window pixels in the original's 800x600 shell.
            if (at[0] - first[0]).abs() > 20.0 || (at[1] - first[1]).abs() > 20.0 {
                self.reveal_main();
            }
            return;
        }
        if self.held.is_some()
            && self.screen == Screen::Lobby
            && self.hot.as_deref() == Some("SliderGameSpeed")
        {
            self.slide(at);
        }
        let hot = if self.modal() {
            None
        } else {
            self.hit().map(|(n, _)| n)
        };
        if hot != self.hot {
            if self.screen == Screen::Main {
                if let Some(old) = self.hot.clone() {
                    self.main_hover(&old, false);
                }
                if let Some(new) = hot.clone() {
                    self.main_hover(&new, true);
                }
            }
            if self.screen == Screen::Challenge {
                if let Some(old) = self.hot.clone() {
                    self.challenge_hover(&old, false);
                }
                if let Some(new) = hot.clone() {
                    self.challenge_hover(&new, true);
                }
            }
            self.hot = hot;
        }
    }
    fn slide(&mut self, at: [f32; 2]) {
        if let Some(w) = bar_window(&self.bar, &format!("{LOBBY}SliderGameSpeed")) {
            let [x, _, width, _] = rect(w);
            let t = ((at[0] - x) / width).clamp(0.0, 1.0);
            self.fps = (15.0 + t * 46.0).round() as i32;
        }
    }
    pub fn wheel(&mut self, lines: f32) {
        if self.in_intro() {
            return;
        }
        let step = if lines > 0.0 { -1i32 } else { 1 };
        if let Some(d) = &self.dropped {
            let short = d.window.rsplit(':').next().unwrap_or_default().to_owned();
            if let (Some((entries, _)), Some(w)) =
                (self.combo(&short), bar_window(&self.bar, &d.window))
            {
                let g = combo_geometry(&self.bar, w, entries.len());
                if let Some(d) = &mut self.dropped {
                    d.scroll.wheel(&g, step < 0);
                }
            }
            return;
        }
        if let Some(menu) = &mut self.save_load {
            menu.wheel(&self.bar, step < 0);
            return;
        }
        if self.select {
            if let Some(g) = self.map_geometry() {
                self.select_scroll.wheel(&g, step < 0);
            }
            return;
        }
        // The list under the cursor takes the wheel.
        let cursor = self.cursor;
        if let Some((g, list)) = self.replay_lists()
            && inside(cursor, g.rect)
        {
            list.scroll.wheel(&g, step < 0);
        }
    }
    /// The shown replay list (the replay menu's, or the score screen's popup) and its
    /// layout.
    fn replay_lists(&mut self) -> Option<(Geometry, &mut ReplayList)> {
        if let Some(popup) = &mut self.replay_popup {
            let w = bar_window(&self.bar, &format!("{POPUP_REPLAY}ListboxGames"))?;
            let g = saveload::geometry(&self.bar, w, popup.list.entries.len());
            return Some((g, &mut popup.list));
        }
        if self.screen != Screen::Replays {
            return None;
        }
        let w = bar_window(&self.bar, &format!("{REPLAYS}ListboxReplayFiles"))?;
        let g = saveload::geometry(&self.bar, w, self.replays.entries.len());
        Some((g, &mut self.replays))
    }
    pub fn press(&mut self, right: bool) {
        if self.in_intro() {
            return;
        }
        if !right {
            self.held = Some(self.cursor);
        }
        if let Some((message, then)) = &self.message {
            if right {
                return;
            }
            let then = *then;
            match message.hit(&self.bar, self.cursor) {
                Some(Answer::Yes | Answer::Ok) => {
                    self.sound("GUIClick");
                    self.message = None;
                    self.answer(then);
                    self.main.dont_allow = false;
                }
                Some(Answer::No) => {
                    self.sound("GUIClick");
                    self.message = None;
                    self.pending = None;
                }
                None => {}
            }
            return;
        }
        if self.options.is_some() {
            if !right {
                let action = match &self.options {
                    Some(values) => scene::options_hit_test(&self.bar, values, self.cursor),
                    None => scene::Action::Panel,
                };
                self.options_action(action);
            }
            return;
        }
        if self.screen == Screen::Main && self.main.not_shown {
            return;
        }
        if self.screen == Screen::SaveLoad {
            if right || self.leaving.is_some() {
                return;
            }
            let skin = Skin {
                bar: &self.bar,
                art: Some(&self.art),
                cursor: self.cursor,
                held: None,
            };
            let frame = self.frame;
            let Some(menu) = &mut self.save_load else {
                return;
            };
            let (clicked, outcome) = menu.press(&skin, frame);
            if clicked {
                self.sound("GUIClick");
            }
            if let Some(outcome) = outcome {
                self.save_load_outcome(outcome);
            }
            return;
        }
        // A dropped list takes the next click: a row selects, anything else closes it.
        if let Some(d) = self.dropped.clone() {
            if right {
                return;
            }
            let row = self.combo_row(&d);
            let short = d.window.rsplit(':').next().unwrap_or_default().to_owned();
            if let Some(n) = row
                && let Some((entries, _)) = self.combo(&short)
                && let Some(entry) = entries.get(n)
            {
                self.combo_selected(&short, entry.2);
                self.dropped = None;
                return;
            }
            if let Some(w) = bar_window(&self.bar, &d.window) {
                let entries = self.combo(&short).map_or(0, |e| e.0.len());
                let (list, _) = combo_rect(&self.bar, w, entries);
                if inside(self.cursor, list) {
                    let g = combo_geometry(&self.bar, w, entries);
                    let cursor = self.cursor;
                    if let Some(d) = &mut self.dropped {
                        d.scroll.press(&g, cursor);
                    }
                    return;
                }
            }
            self.dropped = None;
            if self.hit().is_some_and(|(n, _)| n == short) {
                return;
            }
        }
        let Some((short, prefix)) = self.hit() else {
            self.typing = false;
            return;
        };
        if right {
            if canonical(prefix) == LOBBY
                && let Some(i) = short
                    .strip_prefix("ButtonMapStartPosition")
                    .and_then(|d| d.parse().ok())
            {
                self.start_clicked(i, true);
            }
            return;
        }
        self.typing = short == "TextEntryPlayerName" || prefix == POPUP_REPLAY;
        if let Some(session) = &mut self.lan
            && short.starts_with("TextEntry")
        {
            session.chatting = short == "TextEntryChat";
        }
        match prefix {
            LAN_LOBBY => self.lan_lobby_click(&short),
            DIRECT => self.direct_click(&short),
            LAN_GAME => self.lobby_click(&short),
            LAN_SELECT => self.select_click(&short),
            MAIN => {
                self.sound("GUIClick");
                self.main_button(&short);
            }
            LOBBY => self.lobby_click(&short),
            SELECT => self.select_click(&short),
            SCORE if short == "ButtonOk" => {
                self.sound("GUIClick");
                self.campaign_game = false;
                self.leave_score();
            }
            SCORE if short == "ButtonContinue" && self.campaign_game => {
                // The next (or retried) mission, or the main menu past the last.
                self.sound("GUIClick");
                if self.campaigns.current_map().is_empty() {
                    self.campaign_game = false;
                    self.leave_score();
                } else {
                    self.remove("ScoreScreenShow");
                    self.score = None;
                    self.start_campaign_game();
                }
            }
            SCORE if short == "ButtonSaveReplay" => {
                self.sound("GUIClick");
                self.open_replay_popup();
            }
            REPLAYS => self.replays_click(&short),
            POPUP_REPLAY => self.replay_popup_click(&short),
            CHALLENGE => self.challenge_click(&short),
            _ => {}
        }
    }
    pub fn release(&mut self) {
        if self.in_intro() {
            return;
        }
        self.held = None;
        self.volume_drag = None;
        self.select_scroll.release();
        self.replays.scroll.release();
        if let Some(popup) = &mut self.replay_popup {
            popup.list.scroll.release();
        }
        if let Some(d) = &mut self.dropped {
            d.scroll.release();
        }
        if let Some(menu) = &mut self.save_load {
            menu.release();
        }
    }
    /// The held left button drags a grabbed list thumb.
    fn drag_lists(&mut self) {
        let cursor = self.cursor;
        if let Some(g) = self.map_geometry() {
            self.select_scroll.drag(&g, cursor);
        }
        if let Some((g, list)) = self.replay_lists() {
            list.scroll.drag(&g, cursor);
        }
        if let Some(d) = &self.dropped
            && let Some(w) = bar_window(&self.bar, &d.window)
        {
            let short = d.window.rsplit(':').next().unwrap_or_default();
            let entries = self.combo(short).map_or(0, |e| e.0.len());
            let g = combo_geometry(&self.bar, w, entries);
            if let Some(d) = &mut self.dropped {
                d.scroll.drag(&g, cursor);
            }
        }
        if let Some(menu) = &mut self.save_load {
            menu.drag(&self.bar, cursor);
        }
    }
    fn lobby_click(&mut self, short: &str) {
        if self.leaving.is_some() {
            return;
        }
        if self.lan.is_some() && self.lan_game_click(short) {
            return;
        }
        let w = bar_window(&self.bar, &format!("{}{short}", self.lobby_prefix())).cloned();
        match w.as_ref().map(|w| w.kind.as_str()) {
            Some("COMBOBOX") => {
                self.sound("GUIClick");
                let entries = self.combo(short).map_or(0, |e| e.0.len());
                let w = w.unwrap();
                let selected = self
                    .combo(short)
                    .and_then(|(e, s)| e.iter().position(|x| x.2 == s))
                    .unwrap_or(0);
                // The selected row at the top (GLM_UPDATE_DISPLAY), short of the end.
                let mut scroll = Scroll::default();
                scroll.show(&combo_geometry(&self.bar, &w, entries), selected);
                self.dropped = Some(Dropped {
                    window: w.name.clone(),
                    scroll,
                });
                return;
            }
            Some("HORZSLIDER") => {
                self.slide(self.cursor);
                return;
            }
            _ => {}
        }
        if let Some(i) = short
            .strip_prefix("ButtonMapStartPosition")
            .and_then(|d| d.parse().ok())
        {
            self.sound("GUIClick");
            self.start_clicked(i, false);
            return;
        }
        match short {
            "ButtonBack" => {
                self.sound("GUIClick");
                self.leave_lobby();
            }
            "ButtonSelectMap" => {
                self.sound("GUIClick");
                self.open_select();
            }
            "ButtonStart" => {
                self.sound("GUIClick");
                self.start_pressed();
            }
            "CheckboxLimitSuperweapons" => {
                self.sound("GUIClick");
                self.superweapon_limit = !self.superweapon_limit;
            }
            _ => {}
        }
    }
    fn select_click(&mut self, short: &str) {
        match short {
            "ButtonOK" => {
                self.sound("GUIClick");
                self.close_select(true);
            }
            "ButtonBack" => {
                self.sound("GUIClick");
                self.close_select(false);
            }
            "RadioButtonSystemMaps" | "RadioButtonUserMaps" => {
                self.update_cache();
                self.user_maps = short == "RadioButtonUserMaps";
                self.select_list();
                // LanMapSelectMenu writes the choice (UseSystemMapDir).
                if let Some(s) = &mut self.lan {
                    s.prefs.user_maps = self.user_maps;
                    write_json(&self.dir, lan::LAN_PREFS, &s.prefs);
                }
            }
            "ListboxMap" => {
                let Some(g) = self.map_geometry() else {
                    return;
                };
                if let Some(Press::Row(row)) = self.select_scroll.press(&g, self.cursor) {
                    // A double click on a row is OK.
                    let again = row == self.select_row && self.double_click();
                    self.select_row = row;
                    if again {
                        self.close_select(true);
                    }
                }
            }
            _ => {}
        }
    }
    fn double_click(&mut self) -> bool {
        let now = self.frame;
        let double = self.last_click.is_some_and(|f| now.saturating_sub(f) <= 12);
        self.last_click = Some(now);
        double
    }
    fn options_action(&mut self, action: scene::Action) {
        use scene::Action;
        if let Action::Volume(index, _) = action {
            self.volume_drag = Some(index);
        }
        if matches!(
            action,
            Action::Combo(_) | Action::Pick(..) | Action::AdvancedAccept | Action::AdvancedBack
        ) {
            self.sound("GUIClick");
        }
        if let Some(values) = &mut self.options
            && values.act(action)
        {
            return;
        }
        match action {
            Action::AcceptOptions => {
                self.sound("GUIClick");
                if let Some(values) = self.options.take() {
                    if let Some(ip) = values.accepted_lan_ip() {
                        lan::save_lan_ip(&self.dir, ip);
                    }
                    self.requests.push(Request::ApplyOptions(values));
                }
                self.main.dont_allow = false;
            }
            Action::CancelOptions => {
                self.sound("GUIClick");
                self.options = None;
                self.main.dont_allow = false;
            }
            Action::DefaultOptions => {
                self.sound("GUIClick");
                let presets = crate::display::Presets::load(&self.bar);
                if let Some(values) = &mut self.options {
                    let scroll = self.bar.camera_control.default_scroll;
                    values.defaults(self.option_defaults, scroll, &presets);
                }
            }
            _ => {}
        }
    }
    /// A key press: `text` is its typed characters.
    pub fn key(&mut self, escape: bool, enter: bool, backspace: bool, text: Option<&str>) {
        // WindowXlat: Esc stops a movie once m_allowExitOutOfMovies (the sizzle).
        if self.in_intro() {
            if escape && self.intro.as_ref().is_some_and(|i| i.sizzle) {
                self.intro = None;
                self.requests.push(Request::StopMovieAudio);
            }
            return;
        }
        if self.message.is_some() {
            if escape || enter {
                let then = self.message.take().map(|(_, t)| t);
                match then {
                    Some(then) if enter => self.answer(then),
                    _ => self.pending = None,
                }
            }
            return;
        }
        if self.options.is_some() {
            if escape {
                self.options_action(scene::Action::CancelOptions);
            } else if enter {
                self.options_action(scene::Action::AcceptOptions);
            }
            return;
        }
        if self.screen == Screen::Main && self.main.not_shown {
            self.reveal_main();
            return;
        }
        if self.screen == Screen::SaveLoad {
            if let Some(outcome) = self
                .save_load
                .as_mut()
                .and_then(|m| m.key(escape, backspace, text))
            {
                self.save_load_outcome(outcome);
            }
            return;
        }
        if self.replay_popup.is_some() {
            // PopupReplayInput's Escape is Back; Enter is GEM_EDIT_DONE.
            if escape {
                self.close_replay_popup();
            } else if enter {
                self.save_replay();
            } else if let Some(popup) = &mut self.replay_popup {
                if backspace {
                    popup.name.pop();
                } else if let Some(text) = text {
                    for ch in text
                        .chars()
                        .filter(|c| !c.is_control() && !matches!(c, '/' | '\\'))
                    {
                        if popup.name.chars().count() < 64 {
                            popup.name.push(ch);
                        }
                    }
                }
            }
            return;
        }
        if self.lan_key(escape, enter, backspace, text) {
            return;
        }
        if self.typing && self.screen == Screen::Lobby {
            if backspace {
                self.name.pop();
            } else if escape || enter {
                self.typing = false;
            } else if let Some(text) = text {
                for ch in text.chars().filter(|c| !c.is_control()) {
                    if self.name.chars().count() < 12 {
                        self.name.push(ch);
                    }
                }
            }
            return;
        }
        if !escape {
            return;
        }
        if self.dropped.take().is_some() {
            return;
        }
        match self.screen {
            Screen::Lobby if self.select => self.close_select(false),
            Screen::Lobby | Screen::LanLobby => self.leave_lobby(),
            Screen::Score => self.leave_score(),
            Screen::Replays => self.leave_menu(),
            // CreditsMenuInput's KEY_ESC.
            Screen::Credits => self.leave_credits(),
            // ChallengeMenuInput's KEY_ESC presses Back.
            Screen::Challenge => self.leave_challenge(),
            // NetworkDirectConnect's keys are the LAN's.
            Screen::Main | Screen::SaveLoad | Screen::Loading | Screen::DirectConnect => {}
        }
    }
}

/// Language.ini's CreditsTitleFont, CreditsMinorTitleFont and CreditsNormalFont, grown
/// with the resolution (`adjustFontSize`).
fn credit_fonts(bar: &ControlBar) -> [crate::text::Font; 3] {
    [
        "CreditsTitleFont",
        "CreditsMinorTitleFont",
        "CreditsNormalFont",
    ]
    .map(|key| scene::bar_language_font(bar, key, true))
}
fn credit_font(style: CreditStyle) -> usize {
    match style {
        CreditStyle::Title => 0,
        CreditStyle::Position => 1,
        _ => 2,
    }
}
/// `findDrawPositions`: the extent letterboxed into the window, upper left and lower
/// right.
fn draw_positions([x, y, w, h]: [f32; 4], extent: [f32; 4]) -> [[f32; 2]; 2] {
    let (ex, ey) = (extent[2] - extent[0], extent[3] - extent[1]);
    let (rw, rh) = (ex / w, ey / h);
    let (ul, lr) = if rw >= rh {
        let my = ey / rw;
        let uy = ((h - my) / 2.0).trunc();
        ([0.0, uy], [(ex / rw).trunc(), (h - uy).trunc()])
    } else {
        let mx = ex / rh;
        let ux = ((w - mx) / 2.0).trunc();
        ([ux, 0.0], [(w - ux).trunc(), (ey / rh).trunc()])
    };
    [[ul[0] + x, ul[1] + y], [lr[0] + x, lr[1] + y]]
}
/// `drawSkinnyBorder`: 5 pixel frame pieces around the window.
fn skinny_border(c: &mut Canvas, skin: &Skin, [x, y, w, h]: [f32; 4]) {
    let size = 5.0;
    let piece = |n: &str| skin.art(n);
    let (max_x, max_y) = (x + w, y + h);
    if let (Some(t), Some(b)) = (piece("FrameT"), piece("FrameB")) {
        let mut px = x + 3.0;
        while px <= max_x - (5.0 + size) {
            c.image([px, y - 2.0, size, size], t.uv, [1.0; 3]);
            c.image([px, max_y - 5.0 + 2.0, size, size], b.uv, [1.0; 3]);
            px += size;
        }
    }
    if let (Some(l), Some(r)) = (piece("FrameL"), piece("FrameR")) {
        let mut py = y + 3.0;
        while py <= max_y - (5.0 + size) {
            c.image([x - 2.0, py, size, size], l.uv, [1.0; 3]);
            c.image([max_x - 5.0 + 2.0, py, size, size], r.uv, [1.0; 3]);
            py += size;
        }
    }
    for (name, at) in [
        ("FrameCornerUL", [x - 2.0, y - 2.0]),
        ("FrameCornerUR", [max_x - 3.0, y - 2.0]),
        ("FrameCornerLL", [x - 2.0, max_y - 3.0]),
        ("FrameCornerLR", [max_x - 3.0, max_y - 3.0]),
    ] {
        if let Some(r) = piece(name) {
            c.image([at[0], at[1], size, size], r.uv, [1.0; 3]);
        }
    }
}
/// The window's draw state: 0 enabled, 1 disabled, 2 hilited.
fn gadget_state(skin: &Skin, w: &Window, look: &Look, at: [f32; 4]) -> usize {
    if !w.has("ENABLED") || look.disabled {
        1
    } else if crate::scene::hilites(w) && skin.hot(at) {
        2
    } else {
        0
    }
}
fn data_of(w: &Window, state: usize) -> &[rgenerals_assets::wnd::DrawData] {
    match state {
        1 => &w.disabled,
        2 => &w.hilite,
        _ => &w.enabled,
    }
}
fn image_at<'a>(
    skin: &Skin<'a>,
    data: &[rgenerals_assets::wnd::DrawData],
    i: usize,
) -> Option<Region> {
    data.get(i)
        .and_then(|d| d.image.as_deref())
        .and_then(|n| skin.art(n))
}
/// W3DGadgetTextEntryImageDraw: the left and right ends with the center repeated,
/// then the text from the left.
pub(crate) fn text_entry(
    c: &mut Canvas,
    skin: &Skin,
    w: &Window,
    at: [f32; 4],
    state: usize,
    text: &str,
    color: Option<[u8; 4]>,
) {
    let data = data_of(w, state);
    if let (Some(l), Some(r), Some(m)) = (
        image_at(skin, data, 0),
        image_at(skin, data, 1),
        image_at(skin, data, 2),
    ) {
        three_piece(c, at, [l, m, r]);
    }
    let font = bar_font(skin.bar, w);
    let pair = [0, 2, 4][state];
    let colors = [
        color.unwrap_or(w.text_colors[pair]),
        w.text_colors[pair + 1],
    ];
    let y = at[1] + at[3] / 2.0 - crate::text::height(&font) / 2.0;
    c.text_dropped(at[0] + 4.0, y, &font, text, colors.map(rgba));
}
/// A closed combo box: the edit box with the selected entry and the drop button.
pub(crate) fn combo_closed(
    c: &mut Canvas,
    skin: &Skin,
    w: &Window,
    at: [f32; 4],
    state: usize,
    entry: Option<&(String, [u8; 4], i32)>,
    open: bool,
) {
    let edit = [
        "COMBOBOXEDITBOXENABLED",
        "COMBOBOXEDITBOXDISABLED",
        "COMBOBOXEDITBOXHILITE",
    ][state];
    let data = w.draw_data(edit);
    let box_at = [at[0], at[1], at[2] - DROP, at[3]];
    if let (Some(l), Some(r), Some(m)) = (
        image_at(skin, data, 0),
        image_at(skin, data, 1),
        image_at(skin, data, 2),
    ) {
        three_piece(c, box_at, [l, m, r]);
    }
    let button = [
        "COMBOBOXDROPDOWNBUTTONENABLED",
        "COMBOBOXDROPDOWNBUTTONDISABLED",
        "COMBOBOXDROPDOWNBUTTONHILITE",
    ][state];
    let data = w.draw_data(button);
    if let Some(r) =
        image_at(skin, data, usize::from(open && state != 1)).or_else(|| image_at(skin, data, 0))
    {
        c.image([at[0] + at[2] - DROP, at[1], DROP, at[3]], r.uv, [1.0; 3]);
    }
    if let Some((text, color, _)) = entry {
        let font = bar_font(skin.bar, w);
        let y = at[1] + at[3] / 2.0 - crate::text::height(&font) / 2.0;
        let color = if state == 1 {
            rgba(w.text_colors[2])
        } else {
            rgba(*color)
        };
        c.text_dropped(at[0] + 4.0, y, &font, text, [color, [0.0, 0.0, 0.0, 1.0]]);
    }
}
/// The drop-down list under a combo box and its shown rows (`MAXDISPLAY`).
/// The dropped list under a combo box: MAXDISPLAY rows of the font its rows draw
/// in (the header font grows with the resolution, `adjustFontSize`).
fn combo_rect(bar: &ControlBar, w: &Window, entries: usize) -> ([f32; 4], usize) {
    let at = rect(w);
    let rows = entries.min(w.number("MAXDISPLAY").unwrap_or(5).max(1) as usize);
    let font_height = crate::text::height(&bar_font(bar, w));
    let height = (font_height + 2.0) * rows as f32 + 4.0;
    ([at[0], at[1] + at[3], at[2], height], rows)
}
/// The drop-down list box's layout: rows of the font's height plus 2.
fn combo_geometry(bar: &ControlBar, w: &Window, entries: usize) -> Geometry {
    let (list, _) = combo_rect(bar, w, entries);
    Geometry {
        rect: list,
        line: crate::text::height(&bar_font(bar, w)) + 2.0,
        rows: entries,
    }
}
/// A list box's scroll bar: the up and down buttons and the slider's thumb (the
/// slider's own images are NoImage in the stock layouts).
pub(crate) fn scroll_bar(
    c: &mut Canvas,
    skin: &Skin,
    w: &Window,
    g: &crate::listbox::Geometry,
    scroll: &crate::listbox::Scroll,
) {
    let up = image_at(skin, w.draw_data("LISTBOXENABLEDUPBUTTON"), 0);
    let down = image_at(skin, w.draw_data("LISTBOXENABLEDDOWNBUTTON"), 0);
    let thumb = image_at(skin, w.draw_data("SLIDERTHUMBENABLED"), 0);
    if let Some(r) = up {
        c.image(g.up_button(), r.uv, [1.0; 3]);
    }
    if let Some(r) = down {
        c.image(g.down_button(), r.uv, [1.0; 3]);
    }
    if let (Some(r), Some(at)) = (thumb, scroll.thumb(g)) {
        c.image(at, r.uv, [1.0; 3]);
    }
}
/// W3DGadgetRadioButtonImageDraw with the button's centered text.
fn radio(c: &mut Canvas, skin: &Skin, w: &Window, at: [f32; 4], state: usize, look: &Look) {
    let (data, base) = if look.checked {
        (&w.hilite[..], 3)
    } else {
        (data_of(w, state), 0)
    };
    let piece = |i| image_at(skin, data, base + i).or_else(|| image_at(skin, &w.enabled, i));
    if let (Some(l), Some(m), Some(r)) = (piece(0), piece(1), piece(2)) {
        three_piece(c, at, [l, m, r]);
    }
    let text = look
        .text
        .clone()
        .or_else(|| w.text.as_deref().map(|t| bar_label(skin.bar, t).to_owned()))
        .unwrap_or_default();
    let font = bar_font(skin.bar, w);
    let pair = if state == 1 {
        2
    } else if look.checked || state == 2 {
        4
    } else {
        0
    };
    let x = at[0] + at[2] / 2.0 - crate::text::width(&font, &text) / 2.0;
    let y = at[1] + at[3] / 2.0 - crate::text::height(&font) / 2.0;
    c.text_dropped(
        x,
        y,
        &font,
        &text,
        [w.text_colors[pair], w.text_colors[pair + 1]].map(rgba),
    );
}
/// The battle honor images the lobby's ListboxInfo can show.
const HONOR_IMAGES: [&str; 26] = [
    "ChinaCampaign_B",
    "GLACampaign_B",
    "USACampaign_B",
    "Challenge_Bronz",
    "HonorAirWing",
    "HonorBattleTank",
    "Endurance_B",
    "Endurance_S",
    "Endurance_G",
    "Apocalypse",
    "HonorBlitz5",
    "HonorBlitz10",
    "HonorStreak_B",
    "HonorStreak_S",
    "HonorStreak_G",
    "HonorStreak_100",
    "HonorStreak_500",
    "HonorStreak_1000",
    "Domination_100",
    "Domination_500",
    "Domination_1000",
    "Domination_10000",
    "Ultimate",
    "ChinaCampaign_G",
    "GLACampaign_G",
    "USACampaign_G",
];
fn read_json<T: serde::de::DeserializeOwned + Default>(file: &std::path::Path) -> T {
    let path = file.display();
    match std::fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|error| {
            crate::report!("{path}: {error}");
            T::default()
        }),
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                crate::report!("{path}: {error}");
            }
            T::default()
        }
    }
}
fn write_json<T: serde::Serialize>(dir: &std::path::Path, name: &str, value: &T) {
    let path = dir.join(name);
    let result = std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::write(&path, serde_json::to_vec_pretty(value).unwrap_or_default()));
    if let Err(error) = result {
        crate::report!("{}: {error}", path.display());
    }
}

/// The score screen's rows and the honors' facts from a finished game.
pub fn game_result(player: &crate::playback::Playback, factions: &[Faction]) -> GameResult {
    let core = player.world.core();
    let bar = &player.control_bar;
    let mut result = GameResult {
        frame: core.tick(),
        ..GameResult::default()
    };
    result.script_victory = core.script_engine().is_some_and(|e| e.ending.victorious);
    let Some(registry) = core.players() else {
        return result;
    };
    let mut slots: Vec<_> = registry
        .players
        .iter()
        .filter(|p| p.start_index.is_some() && p.key != "ReplayObserver")
        .collect();
    let row = |p: &rgenerals_sim::players::Player| {
        let s = core.score(p.id);
        let sum = |m: Option<&BTreeMap<u32, i32>>| m.map_or(0, |m| m.values().sum());
        let [r, g, b] = crate::presentation::house(player, p.id).map(|v| (v * 255.0).round() as u8);
        ScoreRow {
            name: scene::player_name(core, bar, p.id).unwrap_or_else(|| p.name.clone()),
            color: [r, g, b, 255],
            score: core.calculate_score(p.id),
            counts: [
                s.map_or(0, |s| s.units_built),
                s.map_or(0, |s| s.units_lost),
                sum(s.map(|s| &s.units_destroyed)),
                s.map_or(0, |s| s.buildings_built),
                s.map_or(0, |s| s.buildings_lost),
                sum(s.map(|s| &s.buildings_destroyed)),
                core.money_earned(p.id),
            ],
            side_icon: factions
                .iter()
                .find(|f| f.name == p.faction)
                .map_or_else(String::new, |f| f.side_icon.clone()),
            observer: p.is_observer(),
        }
    };
    // grabSinglePlayerInfo: the local player, then the totals of the listed players
    // allied with it per side (USA, China, GLA), then of its enemies.
    if slots.is_empty()
        && let Some(local) = player.local.and_then(|l| registry.player(l))
    {
        slots.push(local);
        use rgenerals_sim::players::Relationship;
        for (relation, suffix) in [
            (Relationship::Allies, "Allies"),
            (Relationship::Enemies, "Enemies"),
        ] {
            for side in ["USA", "China", "GLA"] {
                let mut total: Option<ScoreRow> = None;
                for p in registry.players.iter().filter(|p| {
                    p.id != local.id
                        && p.base_side == side
                        && core.listed_in_score_screen(p.id)
                        && core.player_team_relationship(local.id, p.id) == relation
                }) {
                    let r = row(p);
                    let t = total.get_or_insert_with(ScoreRow::default);
                    for (sum, count) in t.counts.iter_mut().zip(r.counts) {
                        *sum += count;
                    }
                    // The last player's color and SideIconImage.
                    t.color = r.color;
                    t.side_icon = r.side_icon;
                }
                if let Some(total) = total {
                    result.sides.push((format!("GUI:{side}{suffix}"), total));
                }
            }
        }
    }
    slots.sort_by_key(|p| p.id);
    for p in slots {
        result.rows.push(row(p));
    }
    if let Some(local) = player.local {
        if let Some(s) = core.score(local) {
            result.built = s.objects_built.clone();
            for (name, count) in &s.objects_built {
                let Some(t) = core.templates().iter().find(|t| &t.name == name) else {
                    continue;
                };
                if t.is_kind_of("AIRCRAFT") {
                    result.aircraft += count;
                } else if t.is_kind_of("VEHICLE") {
                    result.vehicles += count;
                }
            }
        }
        if let Some(report) = core.victory_report() {
            if report.winners.contains(&local) {
                result.victory = Some(true);
            } else if report.defeated.iter().any(|(p, _)| *p == local) {
                result.victory = Some(false);
            }
        }
        result.decided = result.victory.is_some() || core.player_defeated(local);
        result.rank_points = core.rank_of(local).map_or(0, |r| r.skill_points);
        if let Some(p) = registry.player(local) {
            result.side = p.side.clone();
        }
        result.music = player
            .local_template
            .as_ref()
            .and_then(|t| factions.iter().find(|f| &f.name == t))
            .map_or_else(String::new, |f| f.score_music.clone());
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived: MapCache.ini names unescape, display names take the lookup tag
    /// and the start count, and the starts keep their order.
    #[test]
    fn map_cache_entries_unescape_and_name_their_maps() {
        let text = "MapCache maps_5Ctournament_20desert_5Ctournament_20desert_2Emap\n  isOfficial = yes\n  isMultiplayer = yes\n  numPlayers = 2\n  extentMin = X:0.00 Y:0.00 Z:0.00\n  extentMax = X:2000.00 Y:2700.00 Z:0.00\n  nameLookupTag = MAP:TourneyArena\n  Player_1_Start = X:1004.83 Y:583.63 Z:0.00\n  Player_2_Start = X:1010.81 Y:2102.69 Z:0.00\n  techPosition = X:1764.65 Y:1876.99 Z:0.00\nEND\nMapCache maps_5Cmine_5Cmine_2Emap\n  isMultiplayer = no\n  numPlayers = 1\n  nameLookupTag = \nEND\n";
        let mut bar = ControlBar::default();
        bar.text
            .insert("map:tourneyarena".into(), "Tournament Desert".into());
        let maps = parse_map_cache(text, &bar);
        assert_eq!(maps.len(), 2);
        assert_eq!(maps[0].key, "maps\\mine\\mine.map");
        assert_eq!(maps[0].display, "mine.map");
        let t = &maps[1];
        assert_eq!(t.key, "maps\\tournament desert\\tournament desert.map");
        assert_eq!(t.path(), "maps/tournament desert/tournament desert.map");
        assert_eq!(t.display, "Tournament Desert (2)");
        assert_eq!(t.starts, vec![[1004.83, 583.63], [1010.81, 2102.69]]);
        assert_eq!(t.extent, [0.0, 0.0, 2000.0, 2700.0]);
        assert_eq!(t.techs.len(), 1);
    }

    /// Source-derived: findDrawPositions letterboxes a tall map into a square window.
    #[test]
    fn map_previews_letterbox_their_extent() {
        let [ul, lr] = draw_positions([100.0, 50.0, 164.0, 136.0], [0.0, 0.0, 2000.0, 2700.0]);
        assert_eq!(ul, [100.0 + 31.0, 50.0]);
        assert_eq!(lr, [100.0 + 133.0, 50.0 + 136.0]);
    }

    /// Source-derived: GameSlot::setState keeps an AI's choices when it only changes
    /// difficulty and resets them otherwise.
    #[test]
    fn slot_states_reset_their_choices_like_game_slots() {
        let mut slot = LobbySlot {
            state: SlotState::EasyAi,
            color: 2,
            template: 3,
            start: 1,
            team: 0,
        };
        slot.set_state(SlotState::HardAi);
        assert_eq!(
            (slot.color, slot.template, slot.start, slot.team),
            (2, 3, 1, 0)
        );
        slot.set_state(SlotState::Closed);
        assert_eq!(slot, LobbySlot::new(SlotState::Closed));
    }

    /// Runs the shell's frames for `seconds`.
    fn run(shell: &mut Shell, seconds: u32) {
        for _ in 0..seconds * 30 {
            shell.advance(FRAME);
        }
    }
    /// Local integration: the intro plays EALogoMovie, then (Escape skipping the
    /// Sizzle) ShellGameLoadScreen's TitleScreen with the legal text holds three
    /// seconds, and until the shell map it starts loading has loaded, before the
    /// shell map and menus.
    #[test]
    fn installed_intro_ends_on_the_title_screen() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let dir = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/shell-intro-test"
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let mut shell = Shell::load(vfs, dir).unwrap();
        shell.play_intro(vfs);
        assert!(shell.intro.is_some() && !shell.shows_shell_map());
        shell.intro = None;
        shell.pending_movie = Some(("Sizzle".into(), MovieUse::Sizzle));
        shell.load_movies(vfs);
        shell.key(true, false, false, None);
        assert!(shell.intro.is_none());
        let canvas = shell.draw();
        assert!(canvas.videos.is_empty() && !canvas.vertices.is_empty());
        assert!(shell.wants_shell_map());
        shell.shell_map_loading = true;
        run(&mut shell, 4);
        assert!(!shell.shows_shell_map());
        shell.shell_map_loading = false;
        run(&mut shell, 1);
        assert!(shell.shows_shell_map());
        assert_eq!(shell.screen, Screen::Main);
    }
    /// Ends a load screen's movie early (playing a whole briefing is slow in tests).
    fn skip_movie(shell: &mut Shell) {
        shell.pending_movie = None;
        shell.briefing = None;
    }
    /// Clicks a window of the current screen at its centre.
    fn click(shell: &mut Shell, name: &str) {
        let w = bar_window(&shell.bar, name).unwrap_or_else(|| panic!("{name}"));
        let [x, y, width, height] = rect(w);
        shell.mouse_move([x + width / 2.0, y + height / 2.0]);
        shell.press(false);
        shell.release();
    }

    /// Local integration: the USA campaign button opens the difficulty menu, and
    /// Medium starts Campaign.ini's first USA mission at normal difficulty once the
    /// transitions end; a won mission's Continue starts the next one.
    #[test]
    fn installed_campaign_starts_and_continues() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let dir = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/shell-campaign-test"
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let mut shell = Shell::load(vfs, dir.clone()).unwrap();
        run(&mut shell, 1);
        shell.key(false, false, false, Some("x"));
        run(&mut shell, 3);
        click(&mut shell, &format!("{MAIN}ButtonSinglePlayer"));
        run(&mut shell, 3);
        click(&mut shell, &format!("{MAIN}ButtonUSA"));
        run(&mut shell, 3);
        click(&mut shell, &format!("{MAIN}ButtonMedium"));
        run(&mut shell, 3);
        // The mission's IntroMovie (MD_USA01) plays over the load screen with its
        // sound and the percent; the game waits for it.
        assert!(
            !shell
                .requests
                .iter()
                .any(|r| matches!(r, Request::Start { .. }))
        );
        shell.load_movies(vfs);
        assert!(shell.movie_audio.take().is_some());
        run(&mut shell, 2);
        let index = shell.briefing.as_ref().unwrap().stream.frame_index();
        assert!((60..=61).contains(&index), "{index}");
        assert!(!shell.w.hidden[&format!("{SP_LOAD}Percent")]);
        let canvas = shell.draw();
        assert_eq!(canvas.videos[0].rect, [0.0, 0.0, 799.0, 599.0]);
        assert!(
            !shell
                .requests
                .iter()
                .any(|r| matches!(r, Request::Start { .. }))
        );
        skip_movie(&mut shell);
        run(&mut shell, 1);
        let Some(Request::Start { scenario, .. }) = shell
            .requests
            .iter()
            .find(|r| matches!(r, Request::Start { .. }))
            .cloned()
        else {
            panic!("no campaign start");
        };
        let source: serde_json::Value =
            serde_json::from_slice(&std::fs::read(scenario).unwrap()).unwrap();
        assert_eq!(source["terrain"]["map"], "maps/md_usa01/md_usa01.map");
        assert_eq!(source["difficulty"], "normal");
        assert_eq!(source["map_sides"], true);
        shell.requests.clear();
        // grabSinglePlayerInfo: the player, then the side totals in their order.
        let side = |units, icon: &str| ScoreRow {
            counts: [units, 0, 0, 0, 0, 0, 0],
            side_icon: icon.into(),
            ..Default::default()
        };
        shell.show_score(GameResult {
            script_victory: true,
            rank_points: 300,
            rows: vec![ScoreRow {
                name: "Me".into(),
                ..Default::default()
            }],
            sides: vec![
                ("GUI:USAAllies".into(), side(4, "")),
                ("GUI:GLAEnemies".into(), side(9, "SSGLAIcon")),
            ],
            ..Default::default()
        });
        // The ScoreScreenShow transitions count the numbers up.
        run(&mut shell, 3);
        let text = |shell: &Shell, name: &str| shell.w.text[&format!("{SCORE}{name}")].clone();
        assert_eq!(text(&shell, "StaticTextPlayer0"), "Me");
        assert_eq!(
            text(&shell, "StaticTextPlayer2"),
            bar_label(&shell.bar, "GUI:GLAEnemies")
        );
        assert_eq!(text(&shell, "StaticTextUnitsBuilt1"), "4");
        assert!(shell.w.hidden[&format!("{SCORE}GameWindowWinner1")]);
        assert!(!shell.w.hidden[&format!("{SCORE}GameWindowWinner2")]);
        assert!(shell.w.hidden[&format!("{SCORE}StaticTextPlayer3")]);
        assert_eq!(shell.campaigns.current_map(), "maps/md_usa02/md_usa02.map");
        click(&mut shell, &format!("{SCORE}ButtonContinue"));
        // SinglePlayerLoadScreen with the USA background, then the next mission.
        assert_eq!(
            shell.w.images[&format!("{SP_LOAD}ParentSinglePlayerLoadScreen")],
            "MissionLoad_USA"
        );
        skip_movie(&mut shell);
        run(&mut shell, 1);
        let Some(Request::Start { scenario, .. }) = shell.requests.last().cloned() else {
            panic!("no next mission");
        };
        let source: serde_json::Value =
            serde_json::from_slice(&std::fs::read(scenario).unwrap()).unwrap();
        assert_eq!(source["terrain"]["map"], "maps/md_usa02/md_usa02.map");
        // getRankPoints: the next mission still starts at rank 0.
        assert_eq!(source["rank_points"], 0);
        // The won mission left a mission save of the next one; loading it in a fresh
        // shell starts that mission with the campaign's difficulty and keeps the rank points.
        let saves = persist::saves(&dir.join("Save"));
        assert_eq!(saves.len(), 1);
        let info = &saves[0].info;
        assert_eq!(info.mission_map, "maps/md_usa02/md_usa02.map");
        assert!(info.description.contains('2'), "{}", info.description);
        let state = info.campaign.clone().unwrap();
        assert_eq!((state.campaign.as_str(), state.rank_points), ("usa", 300));
        let mut fresh = Shell::load(vfs, dir.clone()).unwrap();
        fresh.resume_campaign(&state, true);
        skip_movie(&mut fresh);
        run(&mut fresh, 1);
        let Some(Request::Start { scenario, .. }) = fresh.requests.last().cloned() else {
            panic!("no mission save start");
        };
        let source: serde_json::Value =
            serde_json::from_slice(&std::fs::read(scenario).unwrap()).unwrap();
        assert_eq!(source["terrain"]["map"], "maps/md_usa02/md_usa02.map");
        assert_eq!(source["difficulty"], "normal");
        assert_eq!(fresh.campaign_state(), Some(state));
        // Winning the campaign's last mission records the silver USA medal.
        while !shell.campaigns.current_campaign().unwrap().missions
            [shell.campaigns.mission.unwrap()]
        .next
        .is_empty()
        {
            shell.campaigns.goto_next_mission();
        }
        shell.show_score(GameResult {
            script_victory: true,
            ..Default::default()
        });
        assert!(shell.finish_campaign);
        assert_eq!(
            shell.stats.campaign_medal(
                &["USACampaign".into()],
                ["USACampaign_B", "USACampaign_S", "USACampaign_G"]
            ),
            ("USACampaign_S", true)
        );
    }

    /// Local integration: the main menu's Challenge button opens the difficulty menu
    /// and Hard pushes ChallengeMenu.wnd with only the starting-enabled generals.
    /// Hovering a general types its bio; picking one shows Play, which starts its
    /// CHALLENGE campaign's first map with the persona's PlayerTemplate. A won mission
    /// shows the defeated opponent and continues with the same persona.
    #[test]
    fn installed_challenge_picks_a_general_and_plays_the_ladder() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let dir = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/shell-challenge-test"
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let mut shell = Shell::load(vfs, dir).unwrap();
        run(&mut shell, 1);
        shell.key(false, false, false, Some("x"));
        run(&mut shell, 3);
        click(&mut shell, &format!("{MAIN}ButtonSinglePlayer"));
        run(&mut shell, 3);
        click(&mut shell, &format!("{MAIN}ButtonChallenge"));
        run(&mut shell, 3);
        click(&mut shell, &format!("{MAIN}ButtonHard"));
        run(&mut shell, 3);
        assert_eq!(shell.screen, Screen::Challenge);
        let shown = |shell: &Shell, name: &str| !shell.w.is_hidden(&shell.bar, name);
        assert!(shown(&shell, &format!("{CHALLENGE}GeneralPosition0")));
        assert!(!shown(&shell, &format!("{CHALLENGE}GeneralPosition9")));
        assert!(!shown(&shell, &format!("{CHALLENGE}ButtonPlay")));
        let w = bar_window(&shell.bar, &format!("{CHALLENGE}GeneralPosition0")).unwrap();
        let [x, y, ..] = rect(w);
        shell.mouse_move([x + 2.0, y + 2.0]);
        run(&mut shell, 1);
        assert!(shown(&shell, &format!("{CHALLENGE}GeneralsBioParent")));
        let name = bar_label(&shell.bar, "GUI:BioNameEntry_Pos0").to_owned();
        assert_eq!(shell.bio_text(0), name);
        shell.press(false);
        shell.release();
        assert!(shown(&shell, &format!("{CHALLENGE}ButtonPlay")));
        click(&mut shell, &format!("{CHALLENGE}ButtonPlay"));
        // The shutdown stops the picked general's preview sound.
        let preview = shell.personas[0].preview_sound.clone();
        assert!(shell.requests.contains(&Request::StopSound(preview)));
        // ChallengeLoadScreen: the player's general against the first opponent,
        // revealed over GeneralsChallengeBackground (180 frames) by activatePieces.
        run(&mut shell, 1);
        assert_eq!(shell.screen, Screen::Loading);
        shell.requests.clear();
        let piece = |shell: &Shell, name: &str| {
            shell.w.hidden.get(&format!("{CHALLENGE_LOAD}{name}")) == Some(&false)
        };
        let air = shell
            .personas
            .iter()
            .find(|p| p.template == "FactionAmericaAirForceGeneral")
            .unwrap()
            .clone();
        let opponent = shell.personas[1].clone();
        let name = bar_label(&shell.bar, &opponent.bio[0]).to_owned();
        let mut frame = 0;
        let mut step = |shell: &mut Shell, to: usize| {
            while frame < to {
                shell.load_movies(vfs);
                shell.advance(FRAME);
                frame += 1;
            }
            shell.load_movies(vfs);
            shell.briefing.as_ref().unwrap().stream.frame_index()
        };
        assert_eq!(step(&mut shell, 20), 21);
        assert!(piece(&shell, "BioNameLeft") && !piece(&shell, "BigNameEntryRight"));
        step(&mut shell, 30);
        assert!(piece(&shell, "BigNameEntryRight"));
        // Frames 26, 28 and 30 each typed one more character.
        let typed: String = name.chars().take(3).collect();
        assert_eq!(
            shell.w.text[&format!("{CHALLENGE_LOAD}BigNameEntryRight")],
            typed
        );
        step(&mut shell, 40);
        assert!(piece(&shell, "PortraitMovieLeft") && !piece(&shell, "PortraitLeft"));
        assert_eq!(shell.window_movies.len(), 2);
        assert!(
            shell
                .requests
                .contains(&Request::Sound(air.name_sound.clone()))
        );
        assert!(!piece(&shell, "OverlayVs"));
        let canvas = shell.draw();
        assert_eq!(canvas.videos.len(), 3);
        step(&mut shell, 100);
        assert!(piece(&shell, "VersusBackdrop") && piece(&shell, "OverlayVs"));
        assert!(
            shell
                .requests
                .contains(&Request::Sound("Taunts_GCAnnouncer12".into()))
        );
        assert!(
            !shell
                .requests
                .iter()
                .any(|r| matches!(r, Request::Start { .. }))
        );
        step(&mut shell, 182);
        assert!(
            shell
                .requests
                .contains(&Request::Sound(opponent.name_sound.clone()))
        );
        assert_eq!(
            shell.w.text[&format!("{CHALLENGE_LOAD}BigNameEntryRight")],
            name
        );
        assert_eq!(shell.load_screen.as_ref().unwrap().percent, 23);
        // The load then scales its steps by the same fudge: (80 + 30) / 1.3.
        let before = shell.load_screen.as_ref().unwrap().percent;
        shell.load_progress(80);
        assert_eq!(shell.load_screen.as_ref().unwrap().percent, 84);
        shell.load_screen.as_mut().unwrap().percent = before;
        // The last frame stays up with the window movies' last frames.
        assert_eq!(shell.draw().videos.len(), 4);
        assert!(
            opponent
                .taunts
                .iter()
                .any(|t| shell.requests.contains(&Request::Sound(t.clone())))
        );
        let Some(Request::Start { scenario, .. }) = shell.requests.last().cloned() else {
            panic!("no challenge start");
        };
        let source: serde_json::Value =
            serde_json::from_slice(&std::fs::read(scenario).unwrap()).unwrap();
        assert_eq!(
            source["terrain"]["map"],
            "maps/gc_chemgeneral/gc_chemgeneral.map"
        );
        assert_eq!(source["difficulty"], "hard");
        assert_eq!(
            source["challenge"]["template"],
            "FactionAmericaAirForceGeneral"
        );
        shell.requests.clear();
        shell.show_score(GameResult {
            script_victory: true,
            ..Default::default()
        });
        assert!(shown(&shell, &format!("{SCORE}BigPortrait")));
        assert_eq!(
            shell.w.images[&format!("{SCORE}BigPortrait")],
            shell.personas[1].defeated_image
        );
        click(&mut shell, &format!("{SCORE}ButtonContinue"));
        run(&mut shell, 1);
        skip_movie(&mut shell);
        run(&mut shell, 1);
        let Some(Request::Start { scenario, .. }) = shell.requests.last().cloned() else {
            panic!("no next opponent");
        };
        let source: serde_json::Value =
            serde_json::from_slice(&std::fs::read(scenario).unwrap()).unwrap();
        assert_eq!(
            source["terrain"]["map"],
            "maps/gc_nukegeneral/gc_nukegeneral.map"
        );
        assert_eq!(
            source["challenge"]["template"],
            "FactionAmericaAirForceGeneral"
        );
    }

    /// Local integration: the stock shell's tooltips. A disabled campaign button and
    /// the lobby's starting cash show their TOOLTIPTEXT after TooltipDelayTime, the
    /// honors and start buttons their callbacks' text, and an open side list the
    /// hovered side's ArmyTooltip at once. Credits scroll and Escape leaves them.
    #[test]
    fn installed_shell_tooltips_and_credits() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let dir = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/shell-tooltip-test"
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let mut shell = Shell::load(vfs, dir).unwrap();
        let label = |shell: &Shell, l: &str| bar_label(&shell.bar, l).to_owned();
        let hover = |shell: &mut Shell, name: &str| {
            let [x, y, w, h] = rect(bar_window(&shell.bar, name).unwrap());
            shell.mouse_move([x + w / 2.0, y + h / 2.0]);
        };
        run(&mut shell, 1);
        shell.key(false, false, false, Some("x"));
        run(&mut shell, 3);
        hover(&mut shell, &format!("{MAIN}ButtonSinglePlayer"));
        shell.press(false);
        shell.release();
        run(&mut shell, 3);
        shell.mouse_move([0.0, 0.0]);
        hover(&mut shell, &format!("{MAIN}ButtonUSA"));
        let tip = shell.tooltip().unwrap();
        assert_eq!(
            (tip.text, tip.delay),
            (label(&shell, "TOOLTIP:Campaign3"), None)
        );
        assert!(shell.still < 0.8);
        run(&mut shell, 1);
        assert!(shell.still >= 0.8);
        click(&mut shell, &format!("{MAIN}ButtonSkirmish"));
        run(&mut shell, 3);
        assert_eq!(shell.screen, Screen::Lobby);
        hover(&mut shell, &format!("{LOBBY}ComboBoxStartingCash"));
        assert_eq!(
            shell.tooltip().unwrap().text,
            label(&shell, "TOOLTIP:StartingMoney")
        );
        let info = bar_window(&shell.bar, &format!("{LOBBY}ListboxInfo")).unwrap();
        let cells = shell.honor_cells(info, rect(info));
        let [x, y, w, h] = cells[4].cell;
        shell.mouse_move([x + w / 2.0, y + h / 2.0]);
        let tip = shell.tooltip().unwrap();
        assert_eq!(
            (tip.text, tip.width),
            (label(&shell, "TOOLTIP:BattleHonorAirWingDisabled"), 1.5)
        );
        let start = shell.slots[0].start;
        if start >= 0 {
            let rects = shell.start_rects(LOBBY, "MapWindow");
            let [x, y, w, h] = rects[start as usize].unwrap();
            shell.mouse_move([x + w / 2.0, y + h / 2.0]);
            assert!(shell.tooltip().unwrap().text.contains('1'));
        }
        click(&mut shell, &format!("{LOBBY}ComboBoxPlayerTemplate0"));
        assert!(shell.dropped.is_some());
        let w = bar_window(&shell.bar, &format!("{LOBBY}ComboBoxPlayerTemplate0")).unwrap();
        let (list, _) = combo_rect(&shell.bar, w, 5);
        let line = crate::text::height(&bar_font(&shell.bar, w)) + 2.0;
        shell.mouse_move([list[0] + 20.0, list[1] + 2.0 + 0.5 * line]);
        let tip = shell.tooltip().unwrap();
        assert_eq!(
            (tip.text, tip.delay),
            (label(&shell, "TOOLTIP:BioStrategyLong_Random"), Some(0))
        );
        shell.key(true, false, false, None);
        // playerTemplateComboBoxTooltip: the closed box shows the chosen army's.
        hover(&mut shell, &format!("{LOBBY}ComboBoxPlayerTemplate0"));
        let chosen = shell.army_tooltip(shell.slots[0].template);
        assert!(!chosen.is_empty());
        assert_eq!(shell.tooltip().unwrap().text, chosen);
        click(&mut shell, &format!("{LOBBY}ButtonBack"));
        run(&mut shell, 3);
        assert_eq!(shell.screen, Screen::Main);
        click(&mut shell, &format!("{MAIN}ButtonCredits"));
        run(&mut shell, 2);
        assert_eq!(shell.screen, Screen::Credits);
        assert!(!shell.shows_shell_map());
        assert!(shell.requests.contains(&Request::Music("Credits".into())));
        assert!(!shell.credits.as_ref().unwrap().shown.is_empty());
        shell.key(true, false, false, None);
        assert_eq!(shell.screen, Screen::Main);
        assert!(shell.shows_shell_map());
    }

    /// Local integration: stock maps copied into the user map folder join the map
    /// cache with the metadata the stock MapCache.ini records for the originals
    /// (MapCache::addMap), RadioButtonUserMaps lists the single player one before the
    /// multiplayer one, and the chosen user map starts a skirmish the loader prepares.
    #[test]
    fn installed_user_maps_list_and_start() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let dir = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/shell-user-maps-test"
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let user = dir.join("Maps");
        {
            let mut session = rgenerals_scenario::Session::default();
            let vfs = session.mount(&install).unwrap();
            for (from, to) in [
                ("maps/tournament desert/tournament desert.map", "my desert"),
                ("maps/md_usa01/md_usa01.map", "solo"),
            ] {
                std::fs::create_dir_all(user.join(to)).unwrap();
                std::fs::write(user.join(format!("{to}/{to}.map")), vfs.read(from).unwrap())
                    .unwrap();
            }
        }
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount_with_user_maps(&install, &user).unwrap();
        let mut shell = Shell::load(vfs, dir.clone()).unwrap();
        let find = |key: &str| shell.maps.iter().find(|m| m.key == key).unwrap().clone();
        let stock = find("maps\\tournament desert\\tournament desert.map");
        let mine = find("user\\maps\\my desert\\my desert.map");
        assert!(!mine.official && mine.multiplayer);
        assert_eq!(
            (&mine.display, mine.players, mine.extent),
            (&stock.display, stock.players, stock.extent)
        );
        let near = |a: &[[f32; 2]], b: &[[f32; 2]]| {
            a.len() == b.len()
                && a.iter()
                    .zip(b)
                    .all(|(p, q)| (p[0] - q[0]).abs() < 0.5 && (p[1] - q[1]).abs() < 0.5)
        };
        assert!(
            near(&mine.starts, &stock.starts),
            "{:?} {:?}",
            mine.starts,
            stock.starts
        );
        assert!(
            near(&mine.techs, &stock.techs),
            "{:?} {:?}",
            mine.techs,
            stock.techs
        );
        assert!(
            near(&mine.supplies, &stock.supplies),
            "{:?} {:?}",
            mine.supplies,
            stock.supplies
        );
        let solo = find("user\\maps\\solo\\solo.map");
        assert!(!solo.multiplayer && solo.players == 1);

        run(&mut shell, 1);
        shell.key(false, false, false, Some("x"));
        run(&mut shell, 3);
        click(&mut shell, &format!("{MAIN}ButtonSinglePlayer"));
        run(&mut shell, 3);
        click(&mut shell, &format!("{MAIN}ButtonSkirmish"));
        run(&mut shell, 3);
        click(&mut shell, &format!("{LOBBY}ButtonSelectMap"));
        run(&mut shell, 1);
        assert!(shell.select && !shell.user_maps);
        assert!(shell.map_rows().iter().all(|m| m.official));
        click(&mut shell, &format!("{SELECT}RadioButtonUserMaps"));
        assert!(shell.user_maps);
        let keys: Vec<&str> = shell.map_rows().iter().map(|m| m.key.as_str()).collect();
        assert_eq!(keys, [solo.key.as_str(), mine.key.as_str()]);
        assert_eq!(shell.select_row, 0);
        shell.select_row = 1;
        click(&mut shell, &format!("{SELECT}ButtonOK"));
        assert!(!shell.select);
        assert_eq!(shell.map, mine.key);
        click(&mut shell, &format!("{LOBBY}ButtonSelectMap"));
        run(&mut shell, 1);
        assert!(shell.user_maps && shell.select_row == 1);
        click(&mut shell, &format!("{SELECT}ButtonBack"));
        shell.draw();
        click(&mut shell, &format!("{LOBBY}ButtonStart"));
        shell.draw();
        shell.advance(FRAME);
        shell.draw();
        shell.advance(FRAME);
        let Some(Request::Start { scenario, .. }) = shell
            .requests
            .iter()
            .find(|r| matches!(r, Request::Start { .. }))
            .cloned()
        else {
            panic!("no start: {:?}", shell.requests);
        };
        let prepared = rgenerals_scenario::load_with_vfs(vfs, &scenario).unwrap();
        assert_eq!(
            prepared.map.as_deref(),
            Some("user/maps/my desert/my desert.map")
        );
        assert_eq!(prepared.seats.len(), 2);
    }
    /// Local integration: the stock shell reveals the main menu on a key, reaches the
    /// skirmish lobby through Single Player, writes a lobby scenario the loader
    /// prepares, and the score screen counts the victory into the career honors.
    #[test]
    fn installed_shell_reaches_a_skirmish_and_scores_it() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let dir = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/shell-test"
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let mut shell = Shell::load(vfs, dir.clone()).unwrap();
        assert!(shell.factions.iter().filter(|f| f.playable()).count() >= 12);
        let desert = "maps\\tournament desert\\tournament desert.map";
        assert!(shell.maps.iter().any(|m| m.key == desert && m.official));
        run(&mut shell, 1);
        shell.key(false, false, false, Some("x"));
        run(&mut shell, 3);
        click(&mut shell, &format!("{MAIN}ButtonSinglePlayer"));
        run(&mut shell, 3);
        click(&mut shell, &format!("{MAIN}ButtonSkirmish"));
        run(&mut shell, 3);
        assert_eq!(shell.screen, Screen::Lobby);
        assert_eq!(shell.slots[0].state, SlotState::Player);
        assert_eq!(shell.slots[1].state, SlotState::EasyAi);
        // An open list takes the click on its row, not the slot box under it; at a
        // large screen its header font grows and the list with it.
        crate::text::set_screen([1920, 1200]);
        click(&mut shell, &format!("{LOBBY}ComboBoxPlayer1"));
        assert!(shell.dropped.is_some());
        let w = bar_window(&shell.bar, &format!("{LOBBY}ComboBoxPlayer1")).unwrap();
        let (list, _) = combo_rect(&shell.bar, w, 5);
        let line = (list[3] - 4.0) / 5.0;
        assert_eq!(line, crate::text::height(&bar_font(&shell.bar, w)) + 2.0);
        assert!(line > crate::text::height(w.font.as_ref().unwrap()) + 2.0);
        shell.mouse_move([list[0] + 20.0, list[1] + 2.0 + 3.5 * line]);
        shell.press(false);
        shell.release();
        assert_eq!(
            (shell.dropped.clone(), shell.slots[1].state),
            (None, SlotState::MediumAi)
        );
        crate::text::set_screen([800, 600]);
        assert_eq!(
            shell.combo("ComboBoxStartingCash").map(|e| e.0.len()),
            Some(4)
        );
        shell.map = desert.into();
        // Fixed sides keep the load screen's checks deterministic.
        let usa = shell
            .factions
            .iter()
            .position(|f| f.name == "FactionAmerica");
        for slot in &mut shell.slots[..2] {
            slot.template = usa.unwrap() as i32;
        }
        shell.draw();
        click(&mut shell, &format!("{LOBBY}ButtonStart"));
        // MultiPlayerLoadScreen: the local American general's logo, name and
        // features, both rows, and the load music; the game starts the frame after.
        assert_eq!(shell.screen, Screen::Loading);
        assert!(
            !shell
                .requests
                .iter()
                .any(|r| matches!(r, Request::Start { .. }))
        );
        assert!(shell.requests.contains(&Request::Music("Load_USA".into())));
        assert_eq!(
            shell.w.images[&format!("{MP_LOAD}LocalGeneralPortrait")],
            "SAFactionLogoLg_US"
        );
        let america = &shell.factions[usa.unwrap()];
        assert_eq!(
            shell.w.text[&format!("{MP_LOAD}LocalGeneralFeatures")],
            bar_label(&shell.bar, &america.features)
        );
        assert_eq!(
            shell.w.text[&format!("{MP_LOAD}StaticTextPlayer0")],
            shell.name
        );
        assert_eq!(
            shell.w.text[&format!("{MP_LOAD}StaticTextPlayer1")],
            bar_label(&shell.bar, "GUI:MediumAI")
        );
        assert!(shell.w.hidden[&format!("{MP_LOAD}ProgressLoad1")]);
        assert!(shell.w.hidden[&format!("{MP_LOAD}StaticTextPlayer2")]);
        // The local bar fills in its house color's LoadingBar_ProgressCenter image.
        let fill =
            &shell.load_screen.as_ref().unwrap().bar_images[&format!("{MP_LOAD}ProgressLoad0")];
        assert!(fill.starts_with("LoadingBar_Progress"), "{fill}");
        assert!(shell.bar.images.contains_key(fill));
        shell.draw();
        shell.advance(FRAME);
        assert!(
            shell
                .requests
                .iter()
                .all(|r| !matches!(r, Request::Start { .. }))
        );
        shell.draw();
        shell.advance(FRAME);
        let Some(Request::Start { scenario, fps, .. }) = shell
            .requests
            .iter()
            .find(|r| matches!(r, Request::Start { .. }))
            .cloned()
        else {
            panic!("no start: {:?}", shell.requests);
        };
        assert_eq!(fps, 30);
        let prepared = rgenerals_scenario::load_with_vfs(vfs, &scenario).unwrap();
        assert_eq!(
            prepared.map.as_deref(),
            Some("maps/tournament desert/tournament desert.map")
        );
        assert_eq!(prepared.seats.len(), 2);
        assert!(prepared.seats[1].ai && !prepared.seats[0].ai);
        assert_ne!(prepared.seats[0].start, prepared.seats[1].start);
        shell.start_failed("unported");
        assert_eq!(shell.screen, Screen::Lobby);
        assert_eq!(
            shell.message.as_ref().map(|(m, _)| m.message.as_str()),
            Some("unported")
        );
        shell.draw();
        shell.key(false, true, false, None);
        assert!(shell.message.is_none() && shell.launched.is_none());
        click(&mut shell, &format!("{LOBBY}ButtonStart"));
        assert!(shell.launched.is_some());

        let row = |name: &str, score| ScoreRow {
            name: name.into(),
            score,
            ..ScoreRow::default()
        };
        shell.show_score(GameResult {
            rows: vec![row("Player", 500), row("AI", 500), row("Third", 900)],
            victory: Some(true),
            decided: true,
            frame: 30 * 60 * 7,
            side: "America".into(),
            ..GameResult::default()
        });
        let s = &shell.stats;
        assert_eq!((s.wins, s.losses, s.streak, s.best_streak), (1, 0, 1, 1));
        assert_eq!(s.honors & (HONOR_BLITZ5 | HONOR_BLITZ10), HONOR_BLITZ10);
        assert_eq!(s.endurance.get(desert), Some(&[0, 1, 0]));
        // The tied second score sorts above the first (std::map with the adder).
        let text = |i: usize| shell.w.text[&format!("{SCORE}StaticTextPlayer{i}")].clone();
        assert_eq!([text(0), text(1), text(2)], ["Third", "AI", "Player"]);
        shell.draw();
        let saved: Stats = read_json(&dir.join(STATS));
        assert_eq!(saved.wins, 1);
    }

    /// Local integration: the stock main menu's Load and Replay open SaveLoad.wnd and
    /// ReplayMenu.wnd over the shell's files and ask the host to play them; the score
    /// screen's PopupReplay.wnd saves Last Replay under a typed name; the quit menu's
    /// PopupSaveLoad.wnd saves, loads and deletes through its confirmations.
    #[test]
    fn installed_load_replay_and_save_menus() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let dir = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/shell-saveload-test"
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let map = "maps/tournament desert/tournament desert.map";
        let scenario = serde_json::json!({"terrain": {"map": map}});
        let info = persist::SaveInfo {
            description: "Desert".into(),
            ..Default::default()
        };
        let saves = dir.join("Save");
        let save = persist::write_save(&saves, None, &info, &scenario, "{}").unwrap();
        let header = persist::ReplayHeader {
            version: persist::version(),
            map: map.into(),
            ..Default::default()
        };
        let last = persist::replay_path(&dir.join("Replays"), persist::LAST_REPLAY);
        persist::write_replay(&last, &header, &scenario).unwrap();

        let mut shell = Shell::load(vfs, dir.clone()).unwrap();
        run(&mut shell, 1);
        shell.key(false, false, false, Some("x"));
        run(&mut shell, 3);
        let open = |shell: &mut Shell, button: &str| {
            click(shell, &format!("{MAIN}ButtonLoadReplay"));
            run(shell, 3);
            click(shell, &format!("{MAIN}{button}"));
            run(shell, 3);
        };
        open(&mut shell, "ButtonLoadGame");
        assert_eq!(shell.screen, Screen::SaveLoad);
        shell.draw();
        click(&mut shell, &format!("{SAVE_LOAD}ButtonLoad"));
        // ShellGameLoadScreen draws once with its bar before the load.
        assert_eq!(shell.screen, Screen::Loading);
        assert!(!shell.requests.contains(&Request::Load(save.clone())));
        shell.draw();
        run(&mut shell, 1);
        assert_eq!(shell.requests.last(), Some(&Request::Load(save.clone())));
        // A save that fails to load leaves the main menu with the error box.
        shell.load_failed("x.sav");
        assert_eq!(shell.screen, Screen::Main);
        assert!(shell.message.is_some());
        shell.key(false, true, false, None);
        // The quit menu's Load from a game shows the same screen first.
        shell.requests.clear();
        shell.load_from_game(save.clone());
        assert_eq!(shell.screen, Screen::Loading);
        assert!(shell.requests.is_empty());
        shell.draw();
        run(&mut shell, 1);
        assert_eq!(shell.requests.last(), Some(&Request::Load(save.clone())));
        shell.load_failed("x.sav");
        shell.key(false, true, false, None);
        run(&mut shell, 3);
        // A skirmish save shows MultiPlayerLoadScreen with its saved lobby's rows.
        let skirmish = serde_json::json!({"seed": 5, "terrain": {"map": map}, "skirmish": {
            "money": 10000, "players": [
                {"player": 1, "name": "Saved", "template": "FactionChina", "start": 1, "color": 2},
                {"player": 2, "ai": true, "difficulty": "hard", "start": 2}]}});
        let skirmish = persist::write_save(&saves, None, &info, &skirmish, "{}").unwrap();
        shell.load_from_game(skirmish.clone());
        assert_eq!(shell.load_screen.as_ref().map(|l| l.prefix), Some(MP_LOAD));
        let text = |shell: &Shell, name: &str| shell.w.text[&format!("{MP_LOAD}{name}")].clone();
        assert_eq!(text(&shell, "StaticTextPlayer0"), "Saved");
        assert_eq!(
            text(&shell, "StaticTextPlayer1"),
            bar_label(&shell.bar, "GUI:HardAI")
        );
        assert_ne!(shell.name, "Saved");
        // updateLoadProgress fills the local slot's bar, never past 100.
        shell.load_progress(80);
        shell.load_progress(101);
        assert_eq!(shell.load_screen.as_ref().unwrap().percent, 80);
        shell.draw();
        run(&mut shell, 1);
        assert_eq!(
            shell.requests.last(),
            Some(&Request::Load(skirmish.clone()))
        );
        shell.load_failed("x.sav");
        shell.key(false, true, false, None);
        run(&mut shell, 3);

        open(&mut shell, "ButtonReplay");
        assert_eq!(shell.screen, Screen::Replays);
        let rows = shell.replay_rows(&shell.replays);
        assert_eq!(rows[0].0[0], bar_label(&shell.bar, "GUI:LastReplay"));
        assert_ne!(rows[0].0[3], map, "the MapCache display name");
        assert_eq!(rows[0].1, [255; 4]);
        shell.draw();
        click(&mut shell, &format!("{REPLAYS}ButtonLoadReplay"));
        run(&mut shell, 1);
        assert_eq!(shell.requests.last(), Some(&Request::Replay(last.clone())));

        // The score screen saves Last Replay as "mine"; a replay's has no button.
        shell.show_score(GameResult {
            recorded: true,
            ..GameResult::default()
        });
        click(&mut shell, &format!("{SCORE}ButtonSaveReplay"));
        assert!(shell.replay_popup.is_some());
        shell.draw();
        shell.key(false, false, false, Some("mine"));
        shell.key(false, true, false, None);
        assert!(dir.join("Replays/mine.rep").exists());
        run(&mut shell, 2);
        assert!(shell.replay_popup.is_none());
        shell.show_score(GameResult {
            replay: true,
            ..GameResult::default()
        });
        assert_eq!(
            shell.w.hidden.get(&format!("{SCORE}ButtonSaveReplay")),
            Some(&true)
        );

        // In game: New Save Game asks for the description (the map name), an
        // existing save asks before loading, and Delete before deleting.
        let store = rgenerals_scenario::templates::Store::new(vfs).unwrap();
        let bar = store.control_bar(vfs, &[]);
        let prefix = "PopupSaveLoad.wnd:";
        let at = |name: &str| {
            let [x, y, w, h] = rect(bar_window(&bar, &format!("{prefix}{name}")).unwrap());
            [x + w / 2.0, y + h / 2.0]
        };
        let skin = |cursor| Skin {
            bar: &bar,
            art: None,
            cursor,
            held: None,
        };
        let mut menu = saveload::Menu::new(
            prefix,
            saveload::Layout::SaveAndLoad,
            &saves,
            "tournament desert".into(),
        );
        // Load and Delete need a saved game, not the New Save Game row.
        assert_eq!(menu.press(&skin(at("ButtonLoad")), 0), (false, None));
        assert_eq!(menu.press(&skin(at("ButtonSave")), 0), (true, None));
        assert_eq!(menu.confirm, Some(saveload::Confirm::SaveDesc));
        menu.key(false, false, Some(" 2"));
        let saved = menu.press(&skin(at("ButtonSaveDescConfirm")), 0).1;
        assert_eq!(
            saved,
            Some(saveload::Outcome::Save {
                file: None,
                description: "tournament desert 2".into()
            })
        );
        let list = bar_window(&bar, &format!("{prefix}ListboxGames")).unwrap();
        let line = crate::text::height(&bar_font(&bar, list)).max(11.0) + 1.0;
        let [x, y, _, _] = rect(list);
        menu.press(&skin([x + 20.0, y + 4.0 + 1.5 * line]), 0);
        assert_eq!(menu.press(&skin(at("ButtonLoad")), 0), (true, None));
        assert_eq!(menu.confirm, Some(saveload::Confirm::Load));
        let loaded = menu.press(&skin(at("ButtonLoadConfirm")), 0).1;
        assert_eq!(loaded, Some(saveload::Outcome::Load(save.clone())));
        menu.press(&skin(at("ButtonDelete")), 0);
        menu.press(&skin(at("ButtonDeleteConfirm")), 0);
        assert!(!save.exists());
        assert_eq!(menu.key(true, false, None), Some(saveload::Outcome::Close));
    }
}
