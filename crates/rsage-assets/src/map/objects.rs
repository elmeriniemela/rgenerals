//! Bounded readers for the map chunks that place the game world: ObjectsList
//! (WorldHeightMap::ParseObjectData), SidesList (SidesList::ParseSidesDataChunk),
//! WaypointsList (TerrainLogic::parseWaypointData), WorldInfo and GlobalLighting
//! (WorldHeightMap::ParseLightingDataChunk), with DataChunkInput::readDict. Player
//! scripts are counted, not parsed.
use super::Reader;
use crate::{Error, Result};
use serde::Serialize;
use std::collections::BTreeMap;

/// Dict::DataType values, in DataChunkInput::readDict.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Value {
    Bool(bool),
    Int(i32),
    Real(f32),
    Ascii(String),
    Unicode(String),
}
/// Dict entries in file order, keyed by symbol-table names.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Dict(pub Vec<(String, Value)>);
impl Dict {
    pub fn get(&self, key: &str) -> Option<&Value> {
        // A later duplicate key replaces the earlier value in Dict::set*.
        self.0.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v)
    }
    pub fn ascii(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(Value::Ascii(s)) => Some(s),
            _ => None,
        }
    }
    pub fn int(&self, key: &str) -> Option<i32> {
        match self.get(key) {
            Some(Value::Int(v)) => Some(*v),
            _ => None,
        }
    }
    pub fn real(&self, key: &str) -> Option<f32> {
        match self.get(key) {
            Some(Value::Real(v)) => Some(*v),
            _ => None,
        }
    }
    pub fn boolean(&self, key: &str) -> Option<bool> {
        match self.get(key) {
            Some(Value::Bool(v)) => Some(*v),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MapObject {
    pub position: [f32; 3],
    pub angle: f32,
    pub flags: i32,
    pub name: String,
    pub properties: Dict,
}
impl MapObject {
    /// `MapObject::isLight`: the typed height property identifies a light,
    /// independently of its name and flags.
    pub fn is_light(&self) -> bool {
        self.properties.real("lightHeightAboveTerrain").is_some()
    }
    /// `W3DTerrainVisual::load`: colors use `RGBColor::setFromInt` (0xRRGGBB).
    pub fn light(&self) -> Option<MapLight> {
        let height = self.properties.real("lightHeightAboveTerrain")?;
        let color = |key| {
            let packed = self.properties.int(key).unwrap_or(0);
            [16, 8, 0].map(|shift| ((packed >> shift) & 255) as f32 / 255.0)
        };
        Some(MapLight {
            position: self.position,
            height,
            ambient: color("lightAmbientColor"),
            diffuse: color("lightDiffuseColor"),
            inner: self.properties.real("lightInnerRadius").unwrap_or(0.0),
            outer: self.properties.real("lightOuterRadius").unwrap_or(0.0),
        })
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapLight {
    pub position: [f32; 3],
    /// Added to terrain height only when position.z is negative.
    pub height: f32,
    pub ambient: [f32; 3],
    pub diffuse: [f32; 3],
    pub inner: f32,
    pub outer: f32,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BuildListEntry {
    pub building_name: String,
    pub template_name: String,
    /// The reader forces Z to ground level (0).
    pub location: [f32; 3],
    pub angle: f32,
    pub initially_built: bool,
    pub num_rebuilds: i32,
    /// Version 3 fields.
    pub script: String,
    pub health: i32,
    pub whiner: bool,
    pub unsellable: bool,
    pub repairable: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Side {
    pub properties: Dict,
    pub build_list: Vec<BuildListEntry>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Sides {
    pub version: u16,
    pub sides: Vec<Side>,
    pub teams: Vec<Dict>,
    /// Bytes of the nested PlayerScriptsList chunk.
    pub script_bytes: usize,
    /// Its script lists; list i belongs to side i.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub scripts: Vec<super::scripts::ScriptList>,
}
#[derive(Debug, Clone, Default, Serialize)]
pub struct World {
    pub info: Option<Dict>,
    pub lighting: Option<Lighting>,
    pub objects: Vec<MapObject>,
    pub sides: Option<Sides>,
    pub waypoint_links: Vec<[i32; 2]>,
}
#[derive(Debug, Serialize)]
pub struct Summary {
    pub objects: usize,
    pub object_templates: BTreeMap<String, usize>,
    pub waypoints: usize,
    pub waypoint_links: usize,
    pub sides: usize,
    pub teams: usize,
    pub build_list_entries: usize,
    pub script_bytes: usize,
}
impl World {
    pub fn summary(&self) -> Summary {
        let mut object_templates = BTreeMap::new();
        for o in &self.objects {
            *object_templates.entry(o.name.clone()).or_insert(0) += 1;
        }
        let sides = self.sides.clone().unwrap_or_default();
        Summary {
            objects: self.objects.len(),
            object_templates,
            waypoints: self
                .objects
                .iter()
                .filter(|o| matches!(o.properties.get("waypointID"), Some(Value::Int(_))))
                .count(),
            waypoint_links: self.waypoint_links.len(),
            sides: sides.sides.len(),
            teams: sides.teams.len(),
            build_list_entries: sides.sides.iter().map(|s| s.build_list.len()).sum(),
            script_bytes: sides.script_bytes,
        }
    }
}

const MAX_ENTRIES: usize = 1 << 20;
/// MAX_PLAYER_COUNT in the original sides reader.
const MAX_PLAYER_COUNT: i32 = 16;

pub(super) fn count(r: &mut Reader<'_>, what: &str) -> Result<usize> {
    let n = r.i32()?;
    if !(0..MAX_ENTRIES as i32).contains(&n) {
        return Err(Error(format!("invalid {what} count")));
    }
    Ok(n as usize)
}
pub(super) fn real(r: &mut Reader<'_>) -> Result<f32> {
    Ok(f32::from_bits(r.u32()?))
}
pub(super) fn ascii(r: &mut Reader<'_>) -> Result<String> {
    let len = usize::from(r.u16()?);
    Ok(r.take(len)?.iter().map(|b| char::from(*b)).collect())
}
fn unicode(r: &mut Reader<'_>) -> Result<String> {
    let len = usize::from(r.u16()?);
    let bytes = r.take(len * 2)?;
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect();
    Ok(String::from_utf16_lossy(&units))
}
/// DataChunkInput::readDict.
pub(super) fn dict(r: &mut Reader<'_>, symbols: &BTreeMap<u32, String>) -> Result<Dict> {
    let len = r.u16()?;
    let mut entries = Vec::with_capacity(usize::from(len));
    for _ in 0..len {
        let key_and_type = r.i32()?;
        let kind = key_and_type & 0xff;
        let key = (key_and_type >> 8) as u32;
        let name = symbols
            .get(&key)
            .ok_or_else(|| Error("unknown dict key symbol".into()))?
            .clone();
        let value = match kind {
            0 => Value::Bool(r.byte()? != 0),
            1 => Value::Int(r.i32()?),
            2 => Value::Real(real(r)?),
            3 => Value::Ascii(ascii(r)?),
            4 => Value::Unicode(unicode(r)?),
            _ => return Err(Error("corrupt dict value type".into())),
        };
        entries.push((name, value));
    }
    Ok(Dict(entries))
}
/// Nested chunks: (symbol name, version, payload).
pub(super) fn chunks<'a>(
    data: &'a [u8],
    symbols: &BTreeMap<u32, String>,
) -> Result<Vec<(String, u16, &'a [u8])>> {
    let mut r = Reader::new(data);
    let mut out = vec![];
    while !r.done() {
        if out.len() >= MAX_ENTRIES {
            return Err(Error("too many nested map chunks".into()));
        }
        let id = r.u32()?;
        let version = r.u16()?;
        let size = r.i32()?;
        if size < 0 {
            return Err(Error("negative nested chunk size".into()));
        }
        let payload = r.take(size as usize)?;
        let name = symbols
            .get(&id)
            .ok_or_else(|| Error("unknown nested chunk symbol".into()))?
            .clone();
        out.push((name, version, payload));
    }
    Ok(out)
}

/// ObjectsList: one nested "Object" chunk per map object, in file order.
pub fn objects(
    data: &[u8],
    version: u16,
    symbols: &BTreeMap<u32, String>,
) -> Result<Vec<MapObject>> {
    if !(1..=3).contains(&version) {
        return Err(Error("unsupported ObjectsList version".into()));
    }
    let mut out = vec![];
    for (name, v, payload) in chunks(data, symbols)? {
        if name != "Object" {
            continue; // the original parser has no handler for other labels
        }
        let mut r = Reader::new(payload);
        let mut position = [real(&mut r)?, real(&mut r)?, real(&mut r)?];
        if v <= 2 {
            position[2] = 0.0;
        }
        let angle = real(&mut r)?;
        let flags = r.i32()?;
        let name = ascii(&mut r)?;
        let properties = if v >= 2 {
            dict(&mut r, symbols)?
        } else {
            Dict::default()
        };
        if !r.done() {
            return Err(Error("trailing map object data".into()));
        }
        // minZ = -100*MAP_XY_FACTOR, maxZ = (255*10)*MAP_HEIGHT_SCALE.
        if position[2] < -1000.0 || position[2] > 2550.0 * (10.0 / 16.0) {
            continue;
        }
        out.push(MapObject {
            position,
            angle,
            flags,
            name,
            properties,
        });
    }
    Ok(out)
}

/// SidesList v1–3.
pub fn sides(data: &[u8], version: u16, symbols: &BTreeMap<u32, String>) -> Result<Sides> {
    if !(1..=3).contains(&version) {
        return Err(Error("unsupported SidesList version".into()));
    }
    let mut r = Reader::new(data);
    let n = r.i32()?;
    if !(0..=MAX_PLAYER_COUNT).contains(&n) {
        return Err(Error("invalid side count".into()));
    }
    let mut sides = vec![];
    for _ in 0..n {
        let properties = dict(&mut r, symbols)?;
        let entries = count(&mut r, "build list")?;
        let mut build_list = vec![];
        for _ in 0..entries {
            let building_name = ascii(&mut r)?;
            let template_name = ascii(&mut r)?;
            let location = [real(&mut r)?, real(&mut r)?, {
                real(&mut r)?;
                0.0
            }];
            let angle = real(&mut r)?;
            let initially_built = r.byte()? != 0;
            let num_rebuilds = r.i32()?;
            let (mut script, mut health, mut whiner, mut unsellable, mut repairable) =
                (String::new(), 100, false, false, false);
            if version >= 3 {
                script = ascii(&mut r)?;
                health = r.i32()?;
                whiner = r.byte()? != 0;
                unsellable = r.byte()? != 0;
                repairable = r.byte()? != 0;
            }
            build_list.push(BuildListEntry {
                building_name,
                template_name,
                location,
                angle,
                initially_built,
                num_rebuilds,
                script,
                health,
                whiner,
                unsellable,
                repairable,
            });
        }
        sides.push(Side {
            properties,
            build_list,
        });
    }
    let mut teams = vec![];
    if version >= 2 {
        for _ in 0..count(&mut r, "team")? {
            teams.push(dict(&mut r, symbols)?);
        }
    }
    let rest = &data[r_pos(&r)..];
    let (mut script_bytes, mut scripts) = (0, vec![]);
    for (name, _, payload) in chunks(rest, symbols)? {
        if name == "PlayerScriptsList" {
            script_bytes += payload.len();
            scripts = super::scripts::player_scripts(payload, symbols)?;
        }
    }
    Ok(Sides {
        version,
        sides,
        teams,
        script_bytes,
        scripts,
    })
}
fn r_pos(r: &Reader<'_>) -> usize {
    r.pos
}

/// WaypointsList: waypoint ID links.
pub fn waypoint_links(data: &[u8], version: u16) -> Result<Vec<[i32; 2]>> {
    if version != 1 {
        return Err(Error("unsupported WaypointsList version".into()));
    }
    let mut r = Reader::new(data);
    let n = count(&mut r, "waypoint link")?;
    let mut links = vec![];
    for _ in 0..n {
        links.push([r.i32()?, r.i32()?]);
    }
    if !r.done() {
        return Err(Error("trailing waypoint data".into()));
    }
    Ok(links)
}

/// WorldInfo: the map's world Dict.
pub fn world_info(data: &[u8], symbols: &BTreeMap<u32, String>) -> Result<Dict> {
    let mut r = Reader::new(data);
    let d = dict(&mut r, symbols)?;
    if !r.done() {
        return Err(Error("trailing WorldInfo data".into()));
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn symbols() -> BTreeMap<u32, String> {
        [
            (1, "Object"),
            (2, "waypointID"),
            (3, "objectName"),
            (4, "originalOwner"),
            (5, "playerScriptsList"),
            (6, "PlayerScriptsList"),
            (7, "flag"),
            (8, "radius"),
            (9, "label"),
        ]
        .into_iter()
        .map(|(k, v)| (k, v.to_string()))
        .collect()
    }
    fn ascii_bytes(s: &str) -> Vec<u8> {
        let mut v = (s.len() as u16).to_le_bytes().to_vec();
        v.extend(s.as_bytes());
        v
    }
    fn chunk(id: u32, version: u16, payload: &[u8]) -> Vec<u8> {
        let mut v = id.to_le_bytes().to_vec();
        v.extend(version.to_le_bytes());
        v.extend((payload.len() as i32).to_le_bytes());
        v.extend(payload);
        v
    }
    fn dict_bytes(entries: &[(u32, u8, Vec<u8>)]) -> Vec<u8> {
        let mut v = (entries.len() as u16).to_le_bytes().to_vec();
        for (key, kind, value) in entries {
            v.extend(((key << 8) | u32::from(*kind)).to_le_bytes());
            v.extend(value);
        }
        v
    }
    fn object(version: u16, xyz: [f32; 3], name: &str, dict: Option<Vec<u8>>) -> Vec<u8> {
        let mut p = vec![];
        for v in xyz {
            p.extend(v.to_le_bytes());
        }
        p.extend(1.5f32.to_le_bytes());
        p.extend(7i32.to_le_bytes());
        p.extend(ascii_bytes(name));
        if let Some(d) = dict {
            p.extend(d);
        }
        chunk(1, version, &p)
    }

    #[test]
    fn objects_dict_types_versions_and_height_filter() {
        let unicode = {
            let mut v = 2u16.to_le_bytes().to_vec();
            v.extend([0x41, 0, 0xe4, 0]);
            v
        };
        let d = dict_bytes(&[
            (2, 1, 9i32.to_le_bytes().to_vec()),
            (3, 3, ascii_bytes("Unit1")),
            (7, 0, vec![1]),
            (8, 2, 2.5f32.to_le_bytes().to_vec()),
            (9, 4, unicode),
            (2, 1, 11i32.to_le_bytes().to_vec()),
        ]);
        let mut data = object(3, [10.0, 20.0, 30.0], "Tank", Some(d));
        data.extend(object(1, [1.0, 2.0, 99.0], "OldStyle", None)); // v1: z forced 0, no dict
        data.extend(object(
            3,
            [0.0, 0.0, 1594.0],
            "TooHigh",
            Some(dict_bytes(&[])),
        ));
        data.extend(object(
            3,
            [0.0, 0.0, -1000.0],
            "Lowest",
            Some(dict_bytes(&[])),
        ));
        data.extend(chunk(9, 1, &[1, 2, 3])); // unhandled label is skipped
        let objects = objects(&data, 3, &symbols()).unwrap();
        assert_eq!(
            objects.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(),
            ["Tank", "OldStyle", "Lowest"]
        );
        let tank = &objects[0];
        assert_eq!(
            (tank.position, tank.angle, tank.flags),
            ([10.0, 20.0, 30.0], 1.5, 7)
        );
        assert_eq!(tank.properties.int("waypointID"), Some(11)); // later key wins
        assert_eq!(tank.properties.ascii("objectName"), Some("Unit1"));
        assert_eq!(tank.properties.boolean("flag"), Some(true));
        assert_eq!(tank.properties.real("radius"), Some(2.5));
        assert_eq!(
            tank.properties.get("label"),
            Some(&Value::Unicode("Aä".into()))
        );
        assert_eq!(objects[1].position, [1.0, 2.0, 0.0]);
        // Corrupt type, unknown key, truncation and trailing bytes are rejected.
        let bad = object(3, [0.0; 3], "x", Some(dict_bytes(&[(2, 5, vec![])])));
        assert!(super::objects(&bad, 3, &symbols()).is_err());
        let bad = object(3, [0.0; 3], "x", Some(dict_bytes(&[(99, 1, vec![0; 4])])));
        assert!(super::objects(&bad, 3, &symbols()).is_err());
        assert!(super::objects(&data[..data.len() - 1], 3, &symbols()).is_err());
        let mut trailing = object(3, [0.0; 3], "x", Some(dict_bytes(&[])));
        let n = trailing.len();
        trailing[6..10].copy_from_slice(&((n - 10 + 1) as i32).to_le_bytes());
        trailing.push(0);
        assert!(super::objects(&trailing, 3, &symbols()).is_err());
        assert!(super::objects(&data, 4, &symbols()).is_err());
    }

    #[test]
    fn sides_build_lists_teams_and_waypoint_links() {
        let mut data = 1i32.to_le_bytes().to_vec();
        data.extend(dict_bytes(&[(4, 3, ascii_bytes("ThePlayer"))]));
        data.extend(1i32.to_le_bytes());
        data.extend(ascii_bytes("Building"));
        data.extend(ascii_bytes("AmericaBarracks"));
        for v in [5.0f32, 6.0, 7.0, 0.25] {
            data.extend(v.to_le_bytes());
        }
        data.push(1);
        data.extend(3i32.to_le_bytes());
        data.extend(ascii_bytes("script"));
        data.extend(80i32.to_le_bytes());
        data.extend([0, 1, 1]);
        data.extend(1i32.to_le_bytes());
        data.extend(dict_bytes(&[(3, 3, ascii_bytes("teamThePlayer"))]));
        // A PlayerScriptsList holding one skipped (non-ScriptList) chunk.
        data.extend(chunk(6, 1, &chunk(7, 1, &[0; 2])));
        let sides = sides(&data, 3, &symbols()).unwrap();
        assert_eq!(
            sides.sides[0].properties.ascii("originalOwner"),
            Some("ThePlayer")
        );
        let b = &sides.sides[0].build_list[0];
        assert_eq!(
            (b.location, b.angle, b.initially_built, b.num_rebuilds),
            ([5.0, 6.0, 0.0], 0.25, true, 3)
        );
        assert_eq!(
            (b.health, b.whiner, b.unsellable, b.repairable),
            (80, false, true, true)
        );
        assert_eq!(sides.teams[0].ascii("objectName"), Some("teamThePlayer"));
        assert_eq!((sides.script_bytes, sides.scripts.len()), (12, 0));
        let mut too_many = 17i32.to_le_bytes().to_vec();
        too_many.extend([0; 8]);
        assert!(super::sides(&too_many, 3, &symbols()).is_err());

        let mut links = 2i32.to_le_bytes().to_vec();
        for v in [1i32, 2, 2, 3] {
            links.extend(v.to_le_bytes());
        }
        assert_eq!(waypoint_links(&links, 1).unwrap(), [[1, 2], [2, 3]]);
        assert!(waypoint_links(&links[..links.len() - 1], 1).is_err());
        assert!(waypoint_links(&links, 2).is_err());
    }
}

/// One `GlobalData::TerrainLighting`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Light {
    pub ambient: [f32; 3],
    pub diffuse: [f32; 3],
    pub light_pos: [f32; 3],
}
/// GlobalLighting: the map's TimeOfDay and, per time of day (MORNING, AFTERNOON,
/// EVENING, NIGHT), three terrain and three object lights.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Lighting {
    pub time_of_day: i32,
    pub terrain: [[Light; 3]; 4],
    pub objects: [[Light; 3]; 4],
    pub shadow_color: Option<u32>,
}
impl Lighting {
    /// The lights of the map's time of day (TIME_OF_DAY_FIRST is 1).
    pub fn current(&self) -> Option<(&[Light; 3], &[Light; 3])> {
        let i = usize::try_from(self.time_of_day - 1)
            .ok()
            .filter(|&i| i < 4)?;
        Some((&self.terrain[i], &self.objects[i]))
    }
}
/// `WorldHeightMap::ParseLightingDataChunk`: missing extra lights keep the initial
/// zero colors and a (0, 0, -1) direction.
pub fn lighting(payload: &[u8], version: u16) -> Result<Lighting> {
    let mut r = Reader::new(payload);
    let real = |r: &mut Reader| -> Result<f32> { Ok(f32::from_bits(r.u32()?)) };
    let light = |r: &mut Reader| -> Result<Light> {
        let mut v = [0.0; 9];
        for x in &mut v {
            *x = real(r)?;
        }
        Ok(Light {
            ambient: [v[0], v[1], v[2]],
            diffuse: [v[3], v[4], v[5]],
            light_pos: [v[6], v[7], v[8]],
        })
    };
    let initial = Light {
        light_pos: [0.0, 0.0, -1.0],
        ..Light::default()
    };
    let time_of_day = r.i32()?;
    let mut terrain = [[initial; 3]; 4];
    let mut objects = [[initial; 3]; 4];
    for i in 0..4 {
        terrain[i][0] = light(&mut r)?;
        objects[i][0] = light(&mut r)?;
        if version >= 2 {
            for extra in &mut objects[i][1..] {
                *extra = light(&mut r)?;
            }
        }
        if version >= 3 {
            for extra in &mut terrain[i][1..] {
                *extra = light(&mut r)?;
            }
        }
    }
    let shadow_color = if r.done() { None } else { Some(r.u32()?) };
    if !r.done() {
        return Err(Error("unexpected data after GlobalLighting".into()));
    }
    Ok(Lighting {
        time_of_day,
        terrain,
        objects,
        shadow_color,
    })
}
