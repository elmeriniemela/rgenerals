//! Save games and replays in rgenerals's own JSON formats (D32: not the original `.sav`
//! xfer blocks or `GENREP` files), under the game client's user data in `artifacts/`:
//! `Save/NNNNNNNN.sav` as GameState names them, and `Replays/<name>.rep` with
//! RecorderClass's "Last Replay" `00000000.rep`. A save is three JSON lines: its
//! SaveGameInfo, the setup scenario and `World::save`; a replay two: its header and
//! the scenario with the recorded messages, ending at the recorded frame.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub const SAVE_DIR: &str = "artifacts/Save";
pub const REPLAY_DIR: &str = "artifacts/Replays";
const SAVE_EXTENSION: &str = "sav";
const REPLAY_EXTENSION: &str = "rep";
/// RecorderClass `lastReplayFileName`.
pub const LAST_REPLAY: &str = "00000000";
const MAX_SAVE_FILE_NUMBER: u32 = 99_999_999;

/// SaveDate: the local time a save or replay was written. Field order is
/// `SaveDate::isNewerThan`'s comparison order; the weekday never decides it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct SaveDate {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub milliseconds: u16,
    pub day_of_week: u16,
}
impl SaveDate {
    /// GetLocalTime.
    pub fn now() -> Self {
        let t = jiff::Zoned::now();
        Self {
            year: t.year() as u16,
            month: t.month() as u16,
            day: t.day() as u16,
            hour: t.hour() as u16,
            minute: t.minute() as u16,
            second: t.second() as u16,
            milliseconds: t.millisecond() as u16,
            day_of_week: t.weekday().to_sunday_zero_offset() as u16,
        }
    }
    /// getUnicodeDateBuffer: DATE_SHORTDATE of the default (English) locale.
    pub fn date_text(&self) -> String {
        format!("{}/{}/{}", self.month, self.day, self.year)
    }
    /// getUnicodeTimeBuffer: TIME_NOSECONDS of the default (English) locale.
    pub fn time_text(&self) -> String {
        let hour = match self.hour % 12 {
            0 => 12,
            h => h,
        };
        let marker = if self.hour < 12 { "AM" } else { "PM" };
        format!("{hour}:{:02} {marker}", self.minute)
    }
}

/// SaveGameInfo: what the save list shows without loading the world.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct SaveInfo {
    pub description: String,
    pub date: SaveDate,
    /// The map's leaf file name (`GameState::xfer`'s fallback; the world dict's
    /// `mapName` is not read).
    pub map_label: String,
    /// CampaignManager's block: the campaign game the save belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign: Option<crate::campaign::State>,
    /// `missionMapName` of a SAVE_FILE_TYPE_MISSION save (GameState::missionSave):
    /// loading it starts this map's mission afresh; empty for a normal save.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mission_map: String,
    /// CHUNK_TacticalView (`View::xfer`): the camera angle and look-at point, which
    /// loading restores with setAngle and lookAt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<[f32; 3]>,
}
/// One AvailableGameInfo.
#[derive(Clone, Debug, PartialEq)]
pub struct SaveEntry {
    pub file: String,
    pub info: SaveInfo,
}

/// The leaf name of a map path, `maps/x/x.map` -> `x.map`.
pub fn map_leaf(map: &str) -> &str {
    map.rsplit(['/', '\\']).next().unwrap_or(map)
}
/// The scenario's map path.
pub fn scenario_map(scenario: &Value) -> String {
    scenario["terrain"]["map"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

fn files(dir: &Path, extension: &str) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| {
            Path::new(n)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(extension))
        })
        .collect();
    names.sort();
    names
}
fn lines(path: &Path, count: usize) -> Result<Vec<Value>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let values: Vec<Value> = text
        .lines()
        .take(count)
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())?;
    if values.len() < count {
        return Err(format!("{}: truncated", path.display()));
    }
    Ok(values)
}

/// `findNextSaveFilename` (LOWEST_NUMBER): the first `%08d.sav` not on disk.
pub fn next_save_name(dir: &Path) -> Option<String> {
    (0..=MAX_SAVE_FILE_NUMBER)
        .map(|i| format!("{i:08}.{SAVE_EXTENSION}"))
        .find(|name| !dir.join(name).exists())
}
/// `GameState::saveGame`: `file` overwrites a listed save, else the next free name.
pub fn write_save(
    dir: &Path,
    file: Option<&str>,
    info: &SaveInfo,
    scenario: &Value,
    world: &str,
) -> Result<PathBuf, String> {
    write_save_with(dir, file, info, scenario, world, None)
}
/// `write_save` with the game client's own blocks (the ghost objects) on a fourth
/// line.
pub fn write_save_with(
    dir: &Path,
    file: Option<&str>,
    info: &SaveInfo,
    scenario: &Value,
    world: &str,
    client: Option<&Value>,
) -> Result<PathBuf, String> {
    let file = match file {
        Some(file) => file.to_owned(),
        None => next_save_name(dir).ok_or("no save file name is free")?,
    };
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join(file);
    let mut text = format!(
        "{}\n{}\n{world}\n",
        serde_json::to_string(info).map_err(|e| e.to_string())?,
        serde_json::to_string(scenario).map_err(|e| e.to_string())?,
    );
    if let Some(client) = client {
        text += &serde_json::to_string(client).map_err(|e| e.to_string())?;
        text.push('\n');
    }
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    Ok(path)
}
/// `GameState::getSaveGameInfoFromFile`: only the first line is read.
pub fn read_save_info(path: &Path) -> Result<SaveInfo, String> {
    let first = lines(path, 1)?.remove(0);
    serde_json::from_value(first).map_err(|e| e.to_string())
}
/// The setup scenario and the world state of a save.
pub fn read_save(path: &Path) -> Result<(Value, String), String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut lines = text.lines().skip(1);
    let (Some(scenario), Some(world)) = (lines.next(), lines.next()) else {
        return Err(format!("{}: truncated", path.display()));
    };
    let scenario = serde_json::from_str(scenario).map_err(|e| e.to_string())?;
    Ok((scenario, world.to_owned()))
}
/// A save's game client blocks (`write_save_with`), if it has them.
pub fn read_save_client(path: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(text.lines().nth(3)?).ok()
}
/// `iterateSaveFiles` with `addGameToAvailableList`: readable saves, newest first
/// (an equal date goes after the ones already listed).
pub fn saves(dir: &Path) -> Vec<SaveEntry> {
    let mut list: Vec<SaveEntry> = files(dir, SAVE_EXTENSION)
        .into_iter()
        .filter_map(|file| {
            let info = read_save_info(&dir.join(&file)).ok()?;
            Some(SaveEntry { file, info })
        })
        .collect();
    list.sort_by_key(|e| std::cmp::Reverse(e.info.date));
    list
}

/// RecorderClass::ReplayHeader in rgenerals's terms: the version stands for the
/// original's version strings, exe and ini CRCs.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct ReplayHeader {
    /// Unix seconds at `startRecording` and at the last write (`logGameEnd`).
    pub start_time: u64,
    pub end_time: u64,
    /// The frames recorded (`m_frameDuration`).
    pub frames: u32,
    /// The local time at `startRecording` (`timeVal`).
    pub time: SaveDate,
    pub version: String,
    pub map: String,
    /// The local player's slot (`localPlayerIndex`; 0 in a skirmish).
    pub local: i32,
}
/// `TheVersion->getUnicodeVersion()`.
pub fn version() -> String {
    format!("rgenerals {}", env!("CARGO_PKG_VERSION"))
}
pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
/// The replay file of a list name (`GetReplayFilenameFromListbox` after the
/// "Last Replay" translation).
pub fn replay_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.{REPLAY_EXTENSION}"))
}
pub fn write_replay(path: &Path, header: &ReplayHeader, scenario: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = format!(
        "{}\n{}\n",
        serde_json::to_string(header).map_err(|e| e.to_string())?,
        serde_json::to_string(scenario).map_err(|e| e.to_string())?,
    );
    std::fs::write(path, text).map_err(|e| e.to_string())
}
pub fn read_replay_header(path: &Path) -> Result<ReplayHeader, String> {
    serde_json::from_value(lines(path, 1)?.remove(0)).map_err(|e| e.to_string())
}
/// `readReplayHeader` for playback: the header and the recorded scenario.
pub fn read_replay(path: &Path) -> Result<(ReplayHeader, Value), String> {
    let mut values = lines(path, 2)?;
    let scenario = values.pop().unwrap();
    let header = serde_json::from_value(values.pop().unwrap()).map_err(|e| e.to_string())?;
    Ok((header, scenario))
}
/// One readable replay: its name without the extension and its header.
#[derive(Clone, Debug, PartialEq)]
pub struct ReplayEntry {
    pub name: String,
    pub header: ReplayHeader,
}
/// `getFileListInDirectory` (a sorted set) with each readable header.
pub fn replays(dir: &Path) -> Vec<ReplayEntry> {
    files(dir, REPLAY_EXTENSION)
        .into_iter()
        .filter_map(|file| {
            let header = read_replay_header(&dir.join(&file)).ok()?;
            let name = file[..file.len() - REPLAY_EXTENSION.len() - 1].to_owned();
            Some(ReplayEntry { name, header })
        })
        .collect()
}
/// `testVersionPlayback`: the replay was recorded by another version.
pub fn replay_differs(header: &ReplayHeader) -> bool {
    header.version != version()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saves_take_the_lowest_free_number_and_list_newest_first() {
        let dir = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/persist-test/saves"
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let date = |minute| SaveDate {
            year: 2026,
            month: 11,
            day: 26,
            hour: 21,
            minute,
            ..SaveDate::default()
        };
        let info = |description: &str, minute| SaveInfo {
            description: description.into(),
            date: date(minute),
            map_label: "tournament desert.map".into(),
            ..Default::default()
        };
        let scenario = serde_json::json!({"terrain": {"map": "maps/a/a.map"}});
        let first = write_save(&dir, None, &info("old", 1), &scenario, "{}").unwrap();
        assert!(first.ends_with("00000000.sav"));
        write_save(&dir, None, &info("new", 5), &scenario, "{\"tick\":3}").unwrap();
        // A deleted file's number is reused first.
        std::fs::remove_file(&first).unwrap();
        assert_eq!(next_save_name(&dir).as_deref(), Some("00000000.sav"));
        write_save(&dir, None, &info("middle", 3), &scenario, "{}").unwrap();
        let list = saves(&dir);
        let names: Vec<_> = list.iter().map(|e| e.info.description.as_str()).collect();
        assert_eq!(names, ["new", "middle"]);
        assert_eq!(list[0].file, "00000001.sav");
        let (back, world) = read_save(&dir.join("00000001.sav")).unwrap();
        assert_eq!((back, world.as_str()), (scenario, "{\"tick\":3}"));
        assert_eq!(date(5).time_text(), "9:05 PM");
        assert_eq!(date(5).date_text(), "11/26/2026");
        assert_eq!(
            map_leaf("maps/tournament desert/tournament desert.map"),
            "tournament desert.map"
        );
    }
}
