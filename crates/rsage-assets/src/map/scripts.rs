//! Script files: SidesList::prepareForMP_or_Skirmish's reader for
//! `SkirmishScripts.scb` (PlayerScriptsList, ScriptsPlayers, ScriptTeams), with
//! Scripts.cpp's ScriptList/ScriptGroup/Script/OrCondition/Condition/ScriptAction/
//! Parameter readers and their load-time fix-ups. Condition and action templates
//! come from ScriptEngine::init (generated `tables`).
use super::Reader;
use super::objects::{Dict, ascii, chunks, count, dict, real};
use crate::{Error, Result};
use serde::Serialize;
use std::collections::BTreeMap;

#[rustfmt::skip]
mod tables;
pub use tables::{ACTIONS, CONDITIONS, PARAMETER_TYPES, SOURCE_SHA256};

/// Parameter::ParameterType, an index into PARAMETER_TYPES.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParameterType(pub u8);
impl ParameterType {
    pub fn name(self) -> &'static str {
        PARAMETER_TYPES
            .get(usize::from(self.0))
            .copied()
            .unwrap_or("?")
    }
    fn named(name: &str) -> Self {
        Self(PARAMETER_TYPES.iter().position(|t| *t == name).unwrap() as u8)
    }
}
impl Serialize for ParameterType {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(self.name())
    }
}
/// A condition or action template: its enum name, internal (file) name and
/// parameter types (None: declared but never set in ScriptEngine::init).
#[derive(Debug)]
pub struct Template {
    pub value: &'static str,
    pub internal: &'static str,
    pub parameters: &'static [Option<ParameterType>],
}
/// Index of a template by enum name.
pub fn index(templates: &[Template], value: &str) -> usize {
    templates.iter().position(|t| t.value == value).unwrap()
}

/// Scripts.h THIS_PLAYER.
pub const THIS_PLAYER: &str = "<This Player>";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Parameter {
    #[serde(rename = "type")]
    pub kind: ParameterType,
    pub int: i32,
    pub real: f32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub string: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coord: Option<[f32; 3]>,
}
impl Parameter {
    /// Parameter(type, val).
    fn new(kind: &str, int: i32) -> Self {
        Self {
            kind: ParameterType::named(kind),
            int,
            real: 0.0,
            string: String::new(),
            coord: None,
        }
    }
}
/// A condition or action: an index into CONDITIONS or ACTIONS.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Call {
    pub kind: usize,
    pub parameters: Vec<Parameter>,
    /// Loading replaced an unknown name or a parameter-count mismatch with
    /// CONDITION_FALSE / NO_OP (the original's "Invalid script" DEBUG_CRASH).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub invalid: bool,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Script {
    pub name: String,
    pub comment: String,
    pub condition_comment: String,
    pub action_comment: String,
    pub active: bool,
    pub one_shot: bool,
    pub easy: bool,
    pub normal: bool,
    pub hard: bool,
    pub subroutine: bool,
    pub delay_seconds: i32,
    /// OrConditions, each a list of AND-ed conditions.
    pub conditions: Vec<Vec<Call>>,
    pub actions: Vec<Call>,
    pub false_actions: Vec<Call>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Group {
    pub name: String,
    pub active: bool,
    pub subroutine: bool,
    pub scripts: Vec<Script>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ScriptList {
    pub scripts: Vec<Script>,
    pub groups: Vec<Group>,
}
/// A script file's lists, the player each belongs to (by index) and its teams.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ScriptFile {
    pub players: Vec<String>,
    pub lists: Vec<ScriptList>,
    pub teams: Vec<Dict>,
}

/// MAX_PLAYER_COUNT.
const MAX_PLAYERS: usize = 16;

/// The CkMp script file read by prepareForMP_or_Skirmish. Chunks other than the
/// three registered parsers are skipped, as DataChunkInput::parse does.
pub fn decode(data: &[u8]) -> Result<ScriptFile> {
    let mut r = Reader::new(data);
    let symbols = super::symbol_table(&mut r)?;
    let mut file = ScriptFile::default();
    for (name, version, payload) in chunks(&data[r.pos..], &symbols)? {
        match name.as_str() {
            "PlayerScriptsList" => file.lists = player_scripts(payload, &symbols)?,
            "ScriptsPlayers" => file.players = players(payload, version, &symbols)?,
            // ParseTeamsDataChunk keeps only teams whose owner is a skirmish side;
            // that filter belongs to the host that knows the sides.
            "ScriptTeams" => {
                let mut r = Reader::new(payload);
                while !r.done() {
                    file.teams.push(dict(&mut r, &symbols)?);
                }
            }
            _ => {}
        }
    }
    Ok(file)
}

/// ScriptList::ParseScriptsDataChunk: the lists, one per side in side order.
pub(super) fn player_scripts(
    data: &[u8],
    symbols: &BTreeMap<u32, String>,
) -> Result<Vec<ScriptList>> {
    let mut lists = vec![];
    for (name, _, payload) in chunks(data, symbols)? {
        if name == "ScriptList" {
            if lists.len() >= MAX_PLAYERS {
                return Err(Error("too many script lists".into()));
            }
            lists.push(script_list(payload, symbols)?);
        }
    }
    Ok(lists)
}

/// ParsePlayersDataChunk: player names (and unused dicts from version 2).
fn players(data: &[u8], version: u16, symbols: &BTreeMap<u32, String>) -> Result<Vec<String>> {
    let mut r = Reader::new(data);
    let dicts = version >= 2 && r.i32()? != 0;
    let mut names = vec![];
    for i in 0..count(&mut r, "script player")? {
        if i >= MAX_PLAYERS {
            break;
        }
        names.push(ascii(&mut r)?);
        if dicts {
            dict(&mut r, symbols)?;
        }
    }
    if !r.done() {
        return Err(Error("trailing ScriptsPlayers data".into()));
    }
    Ok(names)
}

fn script_list(data: &[u8], symbols: &BTreeMap<u32, String>) -> Result<ScriptList> {
    let mut list = ScriptList::default();
    for (name, version, payload) in chunks(data, symbols)? {
        match name.as_str() {
            "Script" => list.scripts.push(script(payload, version, symbols)?),
            "ScriptGroup" => {
                let mut r = Reader::new(payload);
                let mut group = Group {
                    name: ascii(&mut r)?,
                    active: r.byte()? != 0,
                    ..Default::default()
                };
                if version == 2 {
                    group.subroutine = r.byte()? != 0;
                }
                for (name, version, payload) in chunks(&payload[r.pos..], symbols)? {
                    if name == "Script" {
                        group.scripts.push(script(payload, version, symbols)?);
                    }
                }
                list.groups.push(group);
            }
            _ => {}
        }
    }
    Ok(list)
}

/// Script::ParseScript.
fn script(data: &[u8], version: u16, symbols: &BTreeMap<u32, String>) -> Result<Script> {
    let mut r = Reader::new(data);
    let mut s = Script {
        name: ascii(&mut r)?,
        comment: ascii(&mut r)?,
        condition_comment: ascii(&mut r)?,
        action_comment: ascii(&mut r)?,
        active: r.byte()? != 0,
        one_shot: r.byte()? != 0,
        easy: r.byte()? != 0,
        normal: r.byte()? != 0,
        hard: r.byte()? != 0,
        subroutine: r.byte()? != 0,
        ..Default::default()
    };
    if version >= 2 {
        s.delay_seconds = r.i32()?;
    }
    for (name, version, payload) in chunks(&data[r.pos..], symbols)? {
        match name.as_str() {
            "OrCondition" => {
                let mut and = vec![];
                for (name, version, payload) in chunks(payload, symbols)? {
                    if name == "Condition" {
                        and.push(condition(payload, version, symbols)?);
                    }
                }
                s.conditions.push(and);
            }
            "ScriptAction" => s.actions.push(action(payload, version, symbols)?),
            "ScriptActionFalse" => s.false_actions.push(action(payload, version, symbols)?),
            _ => {}
        }
    }
    Ok(s)
}

/// The template a stored type and (from `name_version`) internal name select,
/// literally: an unmatched name leaves the last template of the rematch loop.
fn select(
    r: &mut Reader<'_>,
    version: u16,
    name_version: u16,
    templates: &[Template],
    invalid: usize,
    symbols: &BTreeMap<u32, String>,
) -> Result<(usize, usize, bool)> {
    let stored = r.i32()?;
    let mut kind = usize::try_from(stored)
        .ok()
        .filter(|&k| k < templates.len())
        .ok_or_else(|| Error(format!("script type {stored} out of range")))?;
    let mut template = kind;
    let mut invalid_name = false;
    if version >= name_version {
        let key = (r.i32()? >> 8) as u32;
        let name = symbols
            .get(&key)
            .ok_or_else(|| Error("unknown script name key".into()))?;
        if templates[kind].internal != name {
            match templates.iter().position(|t| t.internal == name) {
                Some(i) => (kind, template) = (i, i),
                None => (kind, template, invalid_name) = (invalid, templates.len() - 1, true),
            }
        }
    }
    Ok((kind, template, invalid_name))
}

fn parameters(r: &mut Reader<'_>) -> Result<Vec<Parameter>> {
    let n = count(r, "script parameter")?;
    if n > 12 {
        return Err(Error("too many script parameters".into()));
    }
    (0..n).map(|_| parameter(r)).collect()
}

/// Condition::ParseConditionDataChunk.
fn condition(data: &[u8], version: u16, symbols: &BTreeMap<u32, String>) -> Result<Call> {
    let mut r = Reader::new(data);
    let invalid = index(CONDITIONS, "CONDITION_FALSE");
    let (mut kind, template, mut invalidated) =
        select(&mut r, version, 4, CONDITIONS, invalid, symbols)?;
    let mut parameters = parameters(&mut r)?;
    if !r.done() {
        return Err(Error("trailing condition data".into()));
    }
    const VERSION_2_SURFACES: [&str; 7] = [
        "TEAM_INSIDE_AREA_PARTIALLY",
        "TEAM_INSIDE_AREA_ENTIRELY",
        "TEAM_OUTSIDE_AREA_ENTIRELY",
        "TEAM_ENTERED_AREA_PARTIALLY",
        "TEAM_ENTERED_AREA_ENTIRELY",
        "TEAM_EXITED_AREA_ENTIRELY",
        "TEAM_EXITED_AREA_PARTIALLY",
    ];
    let value = CONDITIONS[kind].value;
    if version < 2 && VERSION_2_SURFACES.contains(&value) {
        // m_parms[m_numParms] = SURFACES_ALLOWED 3; m_numParms = 3: a third
        // parameter for two, the first three otherwise.
        match parameters.len() {
            2 => parameters.push(Parameter::new("SURFACES_ALLOWED", 3)),
            n if n > 2 => parameters.truncate(3),
            _ => {
                return Err(Error(
                    "version 1 area condition with too few parameters".into(),
                ));
            }
        }
    }
    if value == "SKIRMISH_SPECIAL_POWER_READY" && parameters.len() == 1 {
        let mut side = Parameter::new("SIDE", 0);
        side.string = THIS_PLAYER.into();
        parameters.insert(0, side);
    }
    if CONDITIONS[template].parameters.len() != parameters.len() {
        kind = invalid;
        parameters.clear();
        invalidated = true;
    }
    Ok(Call {
        kind,
        parameters,
        invalid: invalidated,
    })
}

/// ScriptAction::ParseAction.
fn action(data: &[u8], version: u16, symbols: &BTreeMap<u32, String>) -> Result<Call> {
    let mut r = Reader::new(data);
    let invalid = index(ACTIONS, "NO_OP");
    let (mut kind, template, mut invalidated) =
        select(&mut r, version, 2, ACTIONS, invalid, symbols)?;
    let mut p = parameters(&mut r)?;
    if !r.done() {
        return Err(Error("trailing action data".into()));
    }
    let side = || {
        let mut side = Parameter::new("SIDE", 0);
        side.string = THIS_PLAYER.into();
        side
    };
    // Heal old files.
    match (ACTIONS[kind].value, p.len()) {
        ("SKIRMISH_FIRE_SPECIAL_POWER_AT_MOST_COST", 1) => p.insert(0, side()),
        ("TEAM_FOLLOW_WAYPOINTS", 2) | ("SPEECH_PLAY", 1) => p.push(Parameter::new("BOOLEAN", 1)),
        ("SKIRMISH_BUILD_BASE_DEFENSE_FRONT", 1) => {
            if p[0].int != 0 {
                kind = index(ACTIONS, "SKIRMISH_BUILD_BASE_DEFENSE_FLANK");
            }
            p.clear();
        }
        ("NAMED_SET_ATTITUDE" | "TEAM_SET_ATTITUDE", n)
            if n >= 2 && p[1].kind == ParameterType::named("INT") =>
        {
            p[1] = Parameter::new("AI_MOOD", p[1].int);
        }
        ("MAP_REVEAL_AT_WAYPOINT" | "MAP_SHROUD_AT_WAYPOINT", 2) => {
            p.push(Parameter::new("SIDE", 0))
        }
        (
            "MAP_REVEAL_ALL"
            | "MAP_REVEAL_ALL_PERM"
            | "MAP_REVEAL_ALL_UNDO_PERM"
            | "MAP_SHROUD_ALL",
            0,
        ) => p.push(Parameter::new("SIDE", 0)),
        ("CAMERA_MOD_SET_FINAL_ZOOM" | "CAMERA_MOD_SET_FINAL_PITCH", 1) => {
            p.extend([Parameter::new("PERCENT", 0), Parameter::new("PERCENT", 0)])
        }
        ("MOVE_CAMERA_TO" | "MOVE_CAMERA_ALONG_WAYPOINT_PATH" | "CAMERA_LOOK_TOWARD_OBJECT", 3)
        | ("RESET_CAMERA" | "ZOOM_CAMERA" | "PITCH_CAMERA" | "ROTATE_CAMERA", 2) => {
            p.extend([Parameter::new("REAL", 0), Parameter::new("REAL", 0)])
        }
        ("CAMERA_LOOK_TOWARD_WAYPOINT", 2) => p.extend([
            Parameter::new("REAL", 0),
            Parameter::new("REAL", 0),
            Parameter::new("BOOLEAN", 0),
        ]),
        ("CAMERA_LOOK_TOWARD_WAYPOINT", 4) => p.push(Parameter::new("BOOLEAN", 0)),
        _ => {}
    }
    if ACTIONS[template].parameters.len() != p.len() {
        kind = invalid;
        p.clear();
        invalidated = true;
    }
    Ok(Call {
        kind,
        parameters: p,
        invalid: invalidated,
    })
}

/// Parameter::ReadParameter with its name fix-ups.
fn parameter(r: &mut Reader<'_>) -> Result<Parameter> {
    let stored = r.i32()?;
    let kind = u8::try_from(stored)
        .ok()
        .filter(|&k| usize::from(k) < PARAMETER_TYPES.len())
        .ok_or_else(|| Error(format!("script parameter type {stored} out of range")))?;
    let mut p = Parameter::new(PARAMETER_TYPES[usize::from(kind)], 0);
    if p.kind.name() == "COORD3D" {
        p.coord = Some([real(r)?, real(r)?, real(r)?]);
    } else {
        p.int = r.i32()?;
        p.real = real(r)?;
        p.string = ascii(r)?;
    }
    match p.kind.name() {
        "OBJECT_TYPE" => {
            if let Some(rest) = p.string.strip_prefix("Fundamentalist") {
                p.string = format!("GLA{rest}");
            }
        }
        "UPGRADE" => {
            if [
                "Upgrade_AmericaRangerCaptureBuilding",
                "Upgrade_ChinaRedguardCaptureBuilding",
                "Upgrade_GLARebelCaptureBuilding",
            ]
            .contains(&p.string.as_str())
            {
                p.string = "Upgrade_InfantryCaptureBuilding".into();
            }
        }
        // OBJECT_STATUS keeps its name; the status mask is resolved where it is used.
        "KIND_OF_PARAM" => kind_of(&mut p)?,
        _ => {}
    }
    Ok(p)
}

/// KIND_OF_PARAM: the name becomes its KindOfType index (case-insensitive). The
/// removed CRUSHER, CRUSHABLE and OVERLAPPABLE are tested inside the first loop
/// iteration and become index 0; MISSILE becomes SMALL_MISSILE. An empty name takes
/// the index's name instead.
fn kind_of(p: &mut Parameter) -> Result<()> {
    let names = crate::data::table::bit_names("KindOfMaskType::parseFromINI")
        .ok_or_else(|| Error("missing KindOf names".into()))?;
    if p.string.is_empty() {
        p.string = names
            .get(usize::try_from(p.int).unwrap_or(usize::MAX))
            .ok_or_else(|| Error("KIND_OF parameter out of range".into()))?
            .to_string();
        return Ok(());
    }
    let find = |s: &str| names.iter().position(|n| n.eq_ignore_ascii_case(s));
    let upper = p.string.to_ascii_uppercase();
    let found = match find(&p.string) {
        Some(i) => Some(i),
        None if ["CRUSHER", "CRUSHABLE", "OVERLAPPABLE"].contains(&upper.as_str()) => Some(0),
        None if upper == "MISSILE" => {
            p.string = "SMALL_MISSILE".into();
            find("SMALL_MISSILE")
        }
        None => None,
    };
    p.int = found.ok_or_else(|| Error(format!("unknown KindOf {}", p.string)))? as i32;
    Ok(())
}

/// Per player and overall: script counts and condition/action use by type.
#[derive(Debug, Serialize)]
pub struct Report {
    pub players: Vec<PlayerReport>,
    /// (enum name, uses) over every list, in template order.
    pub conditions: Usage,
    pub actions: Usage,
    /// Calls loading invalidated (see `Call::invalid`).
    pub invalid: usize,
}
#[derive(Debug, Serialize)]
pub struct PlayerReport {
    pub name: String,
    pub scripts: usize,
    pub groups: usize,
    pub conditions: Usage,
    pub actions: Usage,
}
impl Report {
    pub fn new(file: &ScriptFile) -> Self {
        let players = file
            .lists
            .iter()
            .enumerate()
            .map(|(i, list)| {
                let (conditions, actions) = usage([list]);
                PlayerReport {
                    name: file.players.get(i).cloned().unwrap_or_default(),
                    scripts: list.scripts.len()
                        + list.groups.iter().map(|g| g.scripts.len()).sum::<usize>(),
                    groups: list.groups.len(),
                    conditions,
                    actions,
                }
            })
            .collect();
        let (conditions, actions) = usage(&file.lists);
        let invalid = file
            .lists
            .iter()
            .flat_map(|l| {
                l.scripts
                    .iter()
                    .chain(l.groups.iter().flat_map(|g| &g.scripts))
            })
            .flat_map(|s| {
                s.conditions
                    .iter()
                    .flatten()
                    .chain(&s.actions)
                    .chain(&s.false_actions)
            })
            .filter(|c| c.invalid)
            .count();
        Self {
            players,
            conditions,
            actions,
            invalid,
        }
    }
}

/// (enum name, uses) per used type, in template order.
pub type Usage = Vec<(&'static str, usize)>;

/// Condition/action use per type: (enum name, count), in template order.
pub fn usage<'a>(lists: impl IntoIterator<Item = &'a ScriptList>) -> (Usage, Usage) {
    let (mut conditions, mut actions) = (vec![0; CONDITIONS.len()], vec![0; ACTIONS.len()]);
    for list in lists {
        let scripts = list
            .scripts
            .iter()
            .chain(list.groups.iter().flat_map(|g| &g.scripts));
        for s in scripts {
            s.conditions
                .iter()
                .flatten()
                .for_each(|c| conditions[c.kind] += 1);
            s.actions
                .iter()
                .chain(&s.false_actions)
                .for_each(|a| actions[a.kind] += 1);
        }
    }
    let used = |templates: &[Template], counts: Vec<usize>| {
        templates
            .iter()
            .zip(counts)
            .filter(|(_, n)| *n > 0)
            .map(|(t, n)| (t.value, n))
            .collect()
    };
    (used(CONDITIONS, conditions), used(ACTIONS, actions))
}

#[cfg(test)]
mod tests {
    use super::*;
    const SYMBOLS: [&str; 9] = [
        "PlayerScriptsList",
        "ScriptList",
        "Script",
        "OrCondition",
        "Condition",
        "ScriptAction",
        "ScriptsPlayers",
        "TEAM_FOLLOW_WAYPOINTS",
        "NOT_A_TEMPLATE",
    ];
    fn id(name: &str) -> u32 {
        SYMBOLS.iter().position(|s| *s == name).unwrap() as u32 + 1
    }
    fn ascii(s: &str) -> Vec<u8> {
        let mut v = (s.len() as u16).to_le_bytes().to_vec();
        v.extend(s.as_bytes());
        v
    }
    fn chunk(name: &str, version: u16, payload: &[u8]) -> Vec<u8> {
        let mut v = id(name).to_le_bytes().to_vec();
        v.extend(version.to_le_bytes());
        v.extend((payload.len() as i32).to_le_bytes());
        v.extend(payload);
        v
    }
    fn file(chunks: &[Vec<u8>]) -> Vec<u8> {
        let mut v = b"CkMp".to_vec();
        v.extend((SYMBOLS.len() as i32).to_le_bytes());
        for s in SYMBOLS {
            v.push(s.len() as u8);
            v.extend(s.as_bytes());
            v.extend(id(s).to_le_bytes());
        }
        chunks.iter().for_each(|c| v.extend(c));
        v
    }
    fn parameter(kind: &str, int: i32, string: &str) -> Vec<u8> {
        let mut v = (ParameterType::named(kind).0 as i32).to_le_bytes().to_vec();
        v.extend(int.to_le_bytes());
        v.extend(0f32.to_le_bytes());
        v.extend(ascii(string));
        v
    }
    /// A version-2 call: stored type, name key and parameters.
    fn call(stored: usize, name: &str, parameters: &[Vec<u8>]) -> Vec<u8> {
        let mut v = (stored as i32).to_le_bytes().to_vec();
        v.extend(((id(name) << 8) | 3).to_le_bytes());
        v.extend((parameters.len() as i32).to_le_bytes());
        parameters.iter().for_each(|p| v.extend(p));
        v
    }
    fn script(actions: &[Vec<u8>], condition: Vec<u8>) -> Vec<u8> {
        let mut v = vec![];
        for s in ["Opening", "", "", ""] {
            v.extend(ascii(s));
        }
        v.extend([1, 0, 1, 1, 1, 0]);
        v.extend(7i32.to_le_bytes());
        v.extend(chunk("OrCondition", 1, &chunk("Condition", 4, &condition)));
        actions
            .iter()
            .for_each(|a| v.extend(chunk("ScriptAction", 2, a)));
        v
    }

    #[test]
    fn names_rematch_heal_and_invalidate_like_the_original_loader() {
        let follow = index(ACTIONS, "TEAM_FOLLOW_WAYPOINTS");
        let actions = [
            // Stored as type 0 but named TEAM_FOLLOW_WAYPOINTS: rematched by name, and
            // the old two-parameter form gains its BOOLEAN.
            call(
                0,
                "TEAM_FOLLOW_WAYPOINTS",
                &[
                    parameter("TEAM", 0, "t"),
                    parameter("WAYPOINT_PATH", 0, "p"),
                ],
            ),
            // An unknown name becomes NO_OP.
            call(follow, "NOT_A_TEMPLATE", &[]),
            // A wrong parameter count becomes NO_OP.
            call(
                follow,
                "TEAM_FOLLOW_WAYPOINTS",
                &[parameter("TEAM", 0, "t")],
            ),
        ];
        let condition = call(index(CONDITIONS, "CONDITION_TRUE"), "NOT_A_TEMPLATE", &[]);
        let list = chunk(
            "ScriptList",
            1,
            &chunk("Script", 2, &script(&actions, condition)),
        );
        let mut players = 0i32.to_le_bytes().to_vec();
        players.extend(1i32.to_le_bytes());
        players.extend(ascii("SkirmishAmerica"));
        let data = file(&[
            chunk("PlayerScriptsList", 1, &list),
            chunk("ScriptsPlayers", 2, &players),
        ]);
        let decoded = decode(&data).unwrap();
        assert_eq!(decoded.players, ["SkirmishAmerica"]);
        let s = &decoded.lists[0].scripts[0];
        assert_eq!(
            (s.name.as_str(), s.delay_seconds, s.one_shot),
            ("Opening", 7, false)
        );
        let a = &s.actions;
        assert_eq!(
            (a[0].kind, a[0].parameters.len(), a[0].invalid),
            (follow, 3, false)
        );
        assert_eq!(a[0].parameters[2], Parameter::new("BOOLEAN", 1));
        let no_op = index(ACTIONS, "NO_OP");
        assert!(a[1].kind == no_op && a[1].invalid && a[2].kind == no_op && a[2].invalid);
        let c = &s.conditions[0][0];
        assert!(c.kind == index(CONDITIONS, "CONDITION_FALSE") && c.invalid);
    }

    #[test]
    fn parameter_names_are_fixed_up_on_read() {
        let read = |kind: &str, int: i32, s: &str| parameter_of(&parameter(kind, int, s));
        fn parameter_of(bytes: &[u8]) -> Parameter {
            super::parameter(&mut Reader::new(bytes)).unwrap()
        }
        assert_eq!(
            read("OBJECT_TYPE", 0, "FundamentalistRebel").string,
            "GLARebel"
        );
        assert_eq!(
            read("UPGRADE", 0, "Upgrade_GLARebelCaptureBuilding").string,
            "Upgrade_InfantryCaptureBuilding"
        );
        let kinds = crate::data::table::bit_names("KindOfMaskType::parseFromINI").unwrap();
        let at = |n: &str| kinds.iter().position(|k| *k == n).unwrap() as i32;
        assert_eq!(read("KIND_OF_PARAM", 0, "structure").int, at("STRUCTURE"));
        assert_eq!(read("KIND_OF_PARAM", 0, "CRUSHER").int, 0);
        let missile = read("KIND_OF_PARAM", 0, "MISSILE");
        assert_eq!(
            (missile.int, missile.string.as_str()),
            (at("SMALL_MISSILE"), "SMALL_MISSILE")
        );
        assert_eq!(read("KIND_OF_PARAM", at("DOZER"), "").string, "DOZER");
        assert!(
            super::parameter(&mut Reader::new(&parameter("KIND_OF_PARAM", 0, "NOPE"))).is_err()
        );
    }
}
