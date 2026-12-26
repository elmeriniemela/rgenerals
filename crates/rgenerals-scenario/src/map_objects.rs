//! GameLogic::startNewGame's map-object pass for a new (not loaded) game:
//! which ObjectsList entries become logic objects, their teams, positions,
//! orientations and the ported map properties. The world creates them in file order
//! before the scenario's own objects.
use crate::templates::Store;
use rgenerals_assets::map::objects::{Dict, MapObject, Value};
use rgenerals_assets::{Error, Result, map, vfs::VirtualFileSystem};
use rgenerals_sim::objects::{AimInputs, Setup};
use rgenerals_sim::players::Registry;
use rgenerals_sim::terrain::Terrain;
use serde::Serialize;
use std::collections::BTreeMap;

pub use rgenerals_sim::objects::MAP_PLAYER_BASE;
pub(crate) const FLAG_ROAD_FLAGS: i32 = 0x2 | 0x4;
pub(crate) const FLAG_BRIDGE_FLAGS: i32 = 0x10 | 0x20;

/// startNewGame's map props: `m_useTrees`, and forceFluffToProp (removable fluff
/// as client props rather than logic objects). A multiplayer game (a skirmish) keeps
/// both on; a single player or shell game takes the options' detail settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MapProps {
    pub trees: bool,
    pub fluff_to_props: bool,
}
impl Default for MapProps {
    fn default() -> Self {
        MapProps {
            trees: true,
            fluff_to_props: true,
        }
    }
}
impl MapProps {
    /// A single player game's settings: removable fluff becomes logic objects at the
    /// High static level (3 is Custom), or at Custom with shadow volumes on.
    pub fn single_player(trees: bool, level: u8, shadow_volumes: bool) -> Self {
        MapProps {
            trees,
            fluff_to_props: level != 2 && !(level == 3 && shadow_volumes),
        }
    }
    /// Whether the map object of `class` is skipped (no logic object and no drawable).
    pub fn skips(&self, shrubbery: bool) -> bool {
        shrubbery && !self.trees
    }
}

#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub map_objects: usize,
    pub spawned: usize,
    pub road_or_bridge_pieces: usize,
    pub no_template: usize,
    pub optimized_trees: usize,
    pub client_props: usize,
    pub client_fluff: usize,
    /// SHRUBBERY skipped with trees off.
    pub skipped_shrubbery: usize,
    /// Players by side: (player id, side playerName).
    pub players: Vec<(u32, String)>,
    /// Unported original effects, with the number of spawned objects affected.
    pub boundaries: BTreeMap<&'static str, usize>,
}

pub struct Spawn {
    pub setups: Vec<Setup>,
    /// Per setup: notes for unported effects of that object.
    pub notes: Vec<Vec<&'static str>>,
    /// Per setup: its map objectName (ScriptEngine::addObjectToCache).
    pub names: Vec<Option<String>>,
    /// Per setup: its objectAggressiveness (AIUpdateInterface::setAttitude).
    pub attitudes: Vec<Option<i32>>,
    /// Per setup: its objectInitialHealth percentage (ActiveBody::setInitialHealth).
    pub initial_health: Vec<Option<i32>>,
    /// Per setup: its objectVeterancy level (ExperienceTracker::setVeterancyLevel).
    pub veterancy: Vec<Option<i32>>,
    /// Per setup: its objectIndestructible (BodyModule::setIndestructible).
    pub indestructible: Vec<bool>,
    /// Per setup: objectEnabled, objectPowered, objectUnsellable and objectTargetable
    /// (Object::setScriptStatus).
    pub script_status: Vec<rgenerals_sim::objects::ScriptStatus>,
    /// Per setup: its objectSelectable (Object::setSelectable).
    pub selectable: Vec<Option<bool>>,
    /// Per setup: its other map properties.
    pub properties: Vec<rgenerals_sim::objects::MapProperties>,
    /// Per setup: its ambient sound customization (presentation only).
    pub ambient: Vec<Option<MapAmbient>>,
    pub report: Report,
}

/// normalizeAngle (GameCommon.cpp).
pub(crate) fn normalize_angle(mut angle: f32) -> f32 {
    use std::f32::consts::PI;
    if angle.is_nan() {
        return 0.0;
    }
    while angle > PI {
        angle -= 2.0 * PI;
    }
    while angle <= -PI {
        angle += 2.0 * PI;
    }
    angle
}

/// handleNameChange.
fn renamed(name: &str) -> &str {
    match name {
        "AmericaTankLeopard" => "AmericaTankCrusader",
        "AmericaVehicleHumVee" => "AmericaVehicleHumvee",
        other => other,
    }
}

/// Teams by name -> owning side index; the neutral side owns unknown teams.
struct Teams {
    by_name: BTreeMap<String, usize>,
    neutral: usize,
}
impl Teams {
    fn new(world: &map::objects::World) -> Result<(Self, Vec<(u32, String)>)> {
        let sides = world
            .sides
            .as_ref()
            .ok_or_else(|| Error("map objects require a SidesList".into()))?;
        let names: Vec<String> = sides
            .sides
            .iter()
            .map(|s| {
                s.properties
                    .ascii("playerName")
                    .unwrap_or_default()
                    .to_string()
            })
            .collect();
        let neutral = names
            .iter()
            .position(String::is_empty)
            .ok_or_else(|| Error("map SidesList has no neutral side".into()))?;
        let mut by_name = BTreeMap::new();
        for team in &sides.teams {
            let (Some(name), Some(owner)) = (team.ascii("teamName"), team.ascii("teamOwner"))
            else {
                return Err(Error("map team without name/owner".into()));
            };
            let side = names
                .iter()
                .position(|n| n == owner)
                .ok_or_else(|| Error(format!("map team {name} has no owner side")))?;
            by_name.entry(name.to_string()).or_insert(side);
        }
        let players = names
            .into_iter()
            .enumerate()
            .map(|(i, n)| (MAP_PLAYER_BASE + i as u32, n))
            .collect();
        Ok((Self { by_name, neutral }, players))
    }
    /// PlayerList::validateTeam.
    fn validate(&self, owner: &str) -> usize {
        self.by_name.get(owner).copied().unwrap_or(self.neutral)
    }
}

/// `updateObjValuesFromMapProperties`' ambient sound keys, presentation only:
/// objectSoundAmbient (an empty name turns the ambient off), objectSoundAmbientEnabled
/// and, with objectSoundAmbientCustomized, the DynamicAudioEventInfo overrides.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MapAmbient {
    pub sound: Option<String>,
    pub enabled: Option<bool>,
    pub customized: bool,
    pub looping: Option<bool>,
    pub loop_count: Option<i32>,
    pub min_volume: Option<f32>,
    pub volume: Option<f32>,
    pub min_range: Option<f32>,
    pub max_range: Option<f32>,
    pub priority: Option<i32>,
}
fn ambient(d: &Dict) -> Option<MapAmbient> {
    let a = MapAmbient {
        sound: d.ascii("objectSoundAmbient").map(str::to_owned),
        enabled: d.boolean("objectSoundAmbientEnabled"),
        customized: d.boolean("objectSoundAmbientCustomized") == Some(true),
        looping: d.boolean("objectSoundAmbientLooping"),
        loop_count: d.int("objectSoundAmbientLoopCount"),
        min_volume: d.real("objectSoundAmbientMinVolume"),
        volume: d.real("objectSoundAmbientVolume"),
        min_range: d.real("objectSoundAmbientMinRange"),
        max_range: d.real("objectSoundAmbientMaxRange"),
        priority: d.int("objectSoundAmbientPriority"),
    };
    (a != MapAmbient::default()).then_some(a)
}

/// The rest of Object::updateObjValuesFromMapProperties.
fn properties(d: &Dict) -> rgenerals_sim::objects::MapProperties {
    let mut upgrades = vec![];
    while let Some(name) = d.ascii(&format!("objectGrantUpgrade{}", upgrades.len())) {
        if name.is_empty() {
            break;
        }
        upgrades.push(name.to_owned());
    }
    rgenerals_sim::objects::MapProperties {
        max_hps: d.int("objectMaxHPs"),
        recruitable: d.boolean("objectRecruitableAI"),
        stopping_distance: d.real("objectStoppingDistance"),
        visual_range: d.int("objectVisualRange"),
        shroud_clearing: d.int("objectShroudClearingDistance"),
        upgrades,
    }
}

/// The map's named waypoints (TerrainLogic::findNamedWaypoint): name -> position.
pub fn waypoints(vfs: &VirtualFileSystem, path: &str) -> Result<BTreeMap<String, [f32; 3]>> {
    let (map, _) = map::decode(&vfs.read(path)?)?;
    let mut found = BTreeMap::new();
    for o in &map.world.objects {
        if let Some(name) = o.properties.ascii("waypointName") {
            found.entry(name.to_string()).or_insert(o.position);
        }
    }
    Ok(found)
}

/// The ObjectsList pass of startNewGame (not loading a save) with `props`.
pub fn spawn(
    vfs: &VirtualFileSystem,
    (path, props): (&str, MapProps),
    terrain: &Terrain,
    store: &Store,
    registry: Option<&Registry>,
) -> Result<Spawn> {
    let (map, _) = map::decode(&vfs.read(path)?)?;
    let world = &map.world;
    if registry.is_none()
        && world.sides.as_ref().is_some_and(|sides| {
            sides.sides.iter().any(|side| {
                ["playerAllies", "playerEnemies"]
                    .iter()
                    .any(|key| side.properties.ascii(key).is_some_and(|v| !v.is_empty()))
            })
        })
    {
        return Err(Error(
            "map side allies/enemies require skirmish players".into(),
        ));
    }
    let (teams, players) = Teams::new(world)?;
    let mut report = Report {
        map_objects: world.objects.len(),
        players,
        ..Default::default()
    };
    let flagged = |o: &MapObject| o.flags & (FLAG_BRIDGE_FLAGS | FLAG_ROAD_FLAGS) != 0;
    // Landmark bridges and wall pieces are created first, on the neutral team.
    let mut first = vec![];
    for o in world
        .objects
        .iter()
        .filter(|o| !flagged(o) && !o.is_light())
    {
        if store
            .spawn_class(&o.name)?
            .is_some_and(|c| c.bridge || c.wall)
        {
            first.push(o);
        }
    }
    let is_first = |o: &MapObject| first.iter().any(|b| std::ptr::eq(*b, o));
    let (mut setups, mut notes, mut names) = (vec![], vec![], vec![]);
    let (mut attitudes, mut initial_health, mut veterancy) = (vec![], vec![], vec![]);
    let mut selectable = vec![];
    let mut map_properties = vec![];
    let mut indestructible = vec![];
    let mut script_status = vec![];
    let mut ambients = vec![];
    let order = first
        .iter()
        .copied()
        .chain(world.objects.iter().filter(|o| !is_first(o)));
    for o in order {
        if o.is_light() {
            continue; // Device-level light, never a game object.
        }
        let neutral = is_first(o);
        if flagged(o) {
            report.road_or_bridge_pieces += 1;
            continue;
        }
        let name = renamed(&o.name);
        let Some(class) = store.spawn_class(name)? else {
            report.no_template += 1;
            continue;
        };
        // Bridges and walls were added earlier; then trees and shrubs with the option off.
        if props.skips(class.shrubbery) {
            report.skipped_shrubbery += 1;
            continue;
        }
        if class.optimized_tree {
            report.optimized_trees += 1; // client Drawable only
            continue;
        }
        if class.prop {
            report.client_props += 1; // TheTerrainVisual->addProp
            continue;
        }
        if class.fluff && props.fluff_to_props {
            report.client_fluff += 1; // forceFluffToProp
            continue;
        }
        // A missing owner (obsolete map files) is the empty name, which validates to
        // the neutral default team (Dict::getAsciiString, PlayerList::validateTeam).
        let owner = match o.properties.get("originalOwner") {
            Some(Value::Ascii(s)) if !neutral => s.as_str(),
            _ => "",
        };
        // A skirmish validates against its own teams (the map's were replaced); an
        // unknown team falls back to the neutral default team (PlayerList::validateTeam).
        let (player, team) = match registry {
            Some(r) => match r.team(owner) {
                Some(t) => (r.teams[t].owner, Some(owner.to_string())),
                None => {
                    let neutral = &r.players[0];
                    let team = r.teams[neutral.default_team].name.clone();
                    (neutral.id, Some(team))
                }
            },
            None => (MAP_PLAYER_BASE + teams.validate(owner) as u32, None),
        };
        let object_notes: Vec<&'static str> = vec![];
        // onBuildComplete and team->setActive() run when the special power, supply,
        // upgrade and team systems are enabled (PreorderCreate is presentation only).
        let ground = terrain
            .sample(o.position[0], o.position[1])
            .map_err(Error)?
            .height;
        setups.push(Setup {
            id: None,
            player,
            unit: name.to_string(),
            position: [o.position[0], o.position[1], o.position[2] + ground],
            angle: normalize_angle(o.angle),
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
            team,
        });
        for n in &object_notes {
            *report.boundaries.entry(n).or_insert(0) += 1;
        }
        notes.push(object_notes);
        names.push(o.properties.ascii("objectName").map(str::to_string));
        attitudes.push(o.properties.int("objectAggressiveness"));
        initial_health.push(o.properties.int("objectInitialHealth"));
        veterancy.push(o.properties.int("objectVeterancy"));
        indestructible.push(o.properties.boolean("objectIndestructible") == Some(true));
        let flag = |key| o.properties.boolean(key);
        script_status.push(rgenerals_sim::objects::ScriptStatus {
            disabled: flag("objectEnabled") == Some(false),
            unpowered: flag("objectPowered") == Some(false),
            unsellable: flag("objectUnsellable") == Some(true),
            targetable: flag("objectTargetable") == Some(true),
        });
        selectable.push(o.properties.boolean("objectSelectable"));
        map_properties.push(properties(&o.properties));
        ambients.push(ambient(&o.properties));
    }
    report.spawned = setups.len();
    Ok(Spawn {
        setups,
        notes,
        names,
        attitudes,
        initial_health,
        veterancy,
        indestructible,
        script_status,
        selectable,
        properties: map_properties,
        ambient: ambients,
        report,
    })
}
