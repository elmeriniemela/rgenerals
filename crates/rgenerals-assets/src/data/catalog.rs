//! Stock definition loading: original file order and INI::load block dispatch.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use super::parse::{self, Entry, OBJECT_TABLE, RESKIN_TABLE, Reader, Stats};
use super::{table, tables};
use crate::Result;
use crate::ini::DEFAULT_SEPARATORS;
use crate::vfs::VirtualFileSystem;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

/// One INI load step. Directories use INI::loadDirectory (children, then descendants).
#[derive(Clone, Copy, Debug)]
pub enum Load {
    File(&'static str),
    Directory(&'static str),
}
use Load::{Directory, File};

/// Retail load sequence. Logic stores follow GameEngine::init; client stores
/// follow their subsystem init() calls (GameClient::init, ControlBar, Shell...).
/// GameDataDebug/CommandMapDebug/CommandMapDemo are debug/internal builds only.
/// Language-specific files use the English registry language.
pub const LOAD_ORDER: &[(&str, Load)] = &[
    ("GameLODManager::init", File("Data/INI/GameLOD.ini")),
    ("GameLODManager::init", File("Data/INI/GameLODPresets.ini")),
    (
        "TheWritableGlobalData",
        File("Data/INI/Default/GameData.ini"),
    ),
    ("TheWritableGlobalData", File("Data/INI/GameData.ini")),
    ("GameEngine::init water", File("Data/INI/Default/Water.ini")),
    ("GameEngine::init water", File("Data/INI/Water.ini")),
    (
        "GameEngine::init weather",
        File("Data/INI/Default/Weather.ini"),
    ),
    ("GameEngine::init weather", File("Data/INI/Weather.ini")),
    ("TheScienceStore", File("Data/INI/Default/Science.ini")),
    ("TheScienceStore", File("Data/INI/Science.ini")),
    (
        "TheMultiplayerSettings",
        File("Data/INI/Default/Multiplayer.ini"),
    ),
    ("TheMultiplayerSettings", File("Data/INI/Multiplayer.ini")),
    ("TheTerrainTypes", File("Data/INI/Default/Terrain.ini")),
    ("TheTerrainTypes", File("Data/INI/Terrain.ini")),
    ("TheTerrainRoads", File("Data/INI/Default/Roads.ini")),
    ("TheTerrainRoads", File("Data/INI/Roads.ini")),
    ("TheGlobalLanguageData", File("Data/English/Language.ini")),
    ("TheAudio", File("Data/INI/AudioSettings.ini")),
    ("TheAudio", File("Data/INI/Default/Music.ini")),
    ("TheAudio", File("Data/INI/Music.ini")),
    ("TheAudio", File("Data/INI/Default/SoundEffects.ini")),
    ("TheAudio", File("Data/INI/SoundEffects.ini")),
    ("TheAudio", File("Data/INI/Default/Speech.ini")),
    ("TheAudio", File("Data/INI/Speech.ini")),
    ("TheAudio", File("Data/INI/Default/Voice.ini")),
    ("TheAudio", File("Data/INI/Voice.ini")),
    ("TheAudio", File("Data/INI/MiscAudio.ini")),
    ("TheRankInfoStore", File("Data/INI/Rank.ini")),
    (
        "ThePlayerTemplateStore",
        File("Data/INI/Default/PlayerTemplate.ini"),
    ),
    (
        "ThePlayerTemplateStore",
        File("Data/INI/PlayerTemplate.ini"),
    ),
    (
        "TheParticleSystemManager",
        File("Data/INI/ParticleSystem.ini"),
    ),
    ("TheFXListStore", File("Data/INI/Default/FXList.ini")),
    ("TheFXListStore", File("Data/INI/FXList.ini")),
    ("TheWeaponStore", File("Data/INI/Weapon.ini")),
    (
        "TheObjectCreationListStore",
        File("Data/INI/Default/ObjectCreationList.ini"),
    ),
    (
        "TheObjectCreationListStore",
        File("Data/INI/ObjectCreationList.ini"),
    ),
    ("TheLocomotorStore", File("Data/INI/Locomotor.ini")),
    (
        "TheSpecialPowerStore",
        File("Data/INI/Default/SpecialPower.ini"),
    ),
    ("TheSpecialPowerStore", File("Data/INI/SpecialPower.ini")),
    ("TheDamageFXStore", File("Data/INI/DamageFX.ini")),
    ("TheArmorStore", File("Data/INI/Armor.ini")),
    ("TheThingFactory", File("Data/INI/Default/Object.ini")),
    ("TheThingFactory", Directory("Data/INI/Object")),
    ("TheUpgradeCenter", File("Data/INI/Default/Upgrade.ini")),
    ("TheUpgradeCenter", File("Data/INI/Upgrade.ini")),
    ("TheGameClient", File("Data/INI/DrawGroupInfo.ini")),
    (
        "TheMappedImageCollection",
        Directory("Data/INI/MappedImages/TextureSize_512"),
    ),
    (
        "TheMappedImageCollection",
        Directory("Data/INI/MappedImages/HandCreated"),
    ),
    ("TheAnim2DCollection", File("Data/INI/Animation2D.ini")),
    ("TheVideoPlayer", File("Data/INI/Default/Video.ini")),
    ("TheVideoPlayer", File("Data/INI/Video.ini")),
    ("TheInGameUI", File("Data/INI/InGameUI.ini")),
    ("TheControlBar", File("Data/INI/Default/CommandButton.ini")),
    ("TheControlBar", File("Data/INI/CommandButton.ini")),
    ("TheControlBar", File("Data/INI/CommandSet.ini")),
    (
        "ControlBarSchemeManager",
        File("Data/INI/Default/ControlBarScheme.ini"),
    ),
    (
        "ControlBarSchemeManager",
        File("Data/INI/ControlBarScheme.ini"),
    ),
    ("TheMouse", File("Data/INI/Mouse.ini")),
    ("TheEva", File("Data/INI/Eva.ini")),
    (
        "ShellMenuSchemeManager",
        File("Data/INI/Default/ShellMenuScheme.ini"),
    ),
    (
        "ShellMenuSchemeManager",
        File("Data/INI/ShellMenuScheme.ini"),
    ),
    (
        "TheTransitionHandler",
        File("Data/INI/WindowTransitions.ini"),
    ),
    (
        "TheHeaderTemplateManager",
        File("Data/English/HeaderTemplate.ini"),
    ),
    ("TheCampaignManager", File("Data/INI/Campaign.ini")),
    ("TheChallengeGenerals", File("Data/INI/ChallengeMode.ini")),
    ("TheCredits", File("Data/INI/Credits.ini")),
    ("TheAI", File("Data/INI/Default/AIData.ini")),
    ("TheAI", File("Data/INI/AIData.ini")),
    ("TheCrateSystem", File("Data/INI/Default/Crate.ini")),
    ("TheCrateSystem", File("Data/INI/Crate.ini")),
    ("TheMetaMap", File("Data/English/CommandMap.ini")),
    ("TheMetaMap", File("Data/INI/CommandMap.ini")),
    ("TheWebBrowser", File("Data/INI/Webpages.ini")),
];
/// Blocks whose data drives game logic; everything else is presentation/UI.
pub const GAMEPLAY_BLOCKS: &[&str] = &[
    "GameData",
    "Weapon",
    "Armor",
    "Locomotor",
    "Object",
    "ObjectReskin",
    "Upgrade",
    "Science",
    "SpecialPower",
    "ObjectCreationList",
    "CommandButton",
    "CommandSet",
    "PlayerTemplate",
    "AIData",
    "Rank",
    "CrateData",
    "DamageFX",
    "FXList",
    "Terrain",
    "Bridge",
    "Road",
    "MultiplayerSettings",
];

#[derive(Clone, Debug, Serialize)]
pub struct Block {
    pub kind: &'static str,
    pub file: String,
    pub line: usize,
    pub args: Vec<String>,
    pub fields: Vec<Entry>,
}
impl Block {
    pub fn name(&self) -> &str {
        self.args.first().map_or("", String::as_str)
    }
}

#[derive(Default, Debug, Serialize)]
pub struct Report {
    pub source_sha256: &'static str,
    pub files: Vec<(String, usize)>,
    pub missing_files: Vec<String>,
    pub blocks: BTreeMap<&'static str, usize>,
    pub redefinitions: BTreeMap<&'static str, usize>,
    pub modules: BTreeMap<String, usize>,
    pub stats: Stats,
}

pub struct Catalog {
    pub blocks: Vec<Block>,
    index: HashMap<(&'static str, String), Vec<usize>>,
    pub report: Report,
}
impl Catalog {
    pub fn empty() -> Self {
        Catalog {
            blocks: vec![],
            index: HashMap::new(),
            report: Report {
                source_sha256: tables::SOURCE_SHA256,
                ..Default::default()
            },
        }
    }
    /// Load the whole retail sequence. Missing optional files are reported.
    pub fn load(vfs: &VirtualFileSystem) -> Result<Self> {
        let mut c = Catalog::empty();
        for (_, step) in LOAD_ORDER {
            let paths = match step {
                File(p) => {
                    let key = crate::normalize_path(p)?;
                    if vfs.source(&key).is_err() {
                        c.report.missing_files.push((*p).into());
                        continue;
                    }
                    vec![key]
                }
                Directory(d) => vfs.ini_load_order(d)?,
            };
            for path in paths {
                c.load_file(&vfs.read(&path)?, &path)?;
            }
        }
        c.load_overrides(vfs)?;
        Ok(c)
    }
    /// The player's `assets/Overrides/Data/INI` files (no original counterpart): loaded
    /// after the whole sequence, so like a map.ini each block's fields override the
    /// game's and the mod's (a `GameData` with only `MaxCameraHeight`).
    pub fn load_overrides(&mut self, vfs: &VirtualFileSystem) -> Result<()> {
        let dir = format!("{}data/ini", crate::vfs::OVERRIDES);
        for path in vfs.ini_load_order(&dir)? {
            self.load_file(&vfs.read(&path)?, &path)?;
        }
        Ok(())
    }
    /// GameLogic::startNewGame: the map.ini beside `map`, when present, loads over the
    /// retail definitions (INI_LOAD_CREATE_OVERRIDES: an existing definition takes
    /// the new fields, as a redefinition does).
    pub fn load_map_overrides(&mut self, vfs: &VirtualFileSystem, map: &str) -> Result<()> {
        let path = format!("{}/map.ini", map.rsplit_once('/').map_or("", |(d, _)| d));
        match vfs.read(&path) {
            Ok(bytes) => self.load_file(&bytes, &path),
            Err(_) => Ok(()),
        }
    }
    /// INI::load with INI_LOAD_OVERWRITE.
    pub fn load_file(&mut self, bytes: &[u8], path: &str) -> Result<()> {
        let mut r = Reader::new(bytes, path)?;
        let before = self.blocks.len();
        while !r.eof {
            r.read_line();
            let Some(token) = r.token_or_null(DEFAULT_SEPARATORS) else {
                continue;
            };
            // findBlockParse: case-sensitive strcmp against theTypeTable.
            let Some((kind, _, subs)) = tables::BLOCKS.iter().find(|(k, _, _)| *k == token) else {
                return Err(r.error(format!("unknown block '{token}'")));
            };
            let line = r.line;
            let args = r.rest();
            let list: Vec<&'static table::Table> = match *kind {
                "Object" => vec![table::table(OBJECT_TABLE)],
                "ObjectReskin" => vec![table::table(RESKIN_TABLE)],
                _ => {
                    let mut list: Vec<&'static table::Table> = vec![];
                    for (k, id) in subs.iter() {
                        let add = match *k {
                            "table" => vec![table::table(id)],
                            "chain" => table::chain(id),
                            _ => {
                                return Err(
                                    r.error(format!("block {kind} uses unported parser {k} {id}"))
                                );
                            }
                        };
                        for t in add {
                            if !list.iter().any(|x| std::ptr::eq(*x, t)) {
                                list.push(t);
                            }
                        }
                    }
                    list
                }
            };
            // Parsers with no table (MapData, LODPreset, ...) consume only their line.
            let fields = if list.is_empty() {
                vec![]
            } else {
                parse::init_from_ini(&mut r, &list, &mut self.report.stats)?
            };
            let block = Block {
                kind,
                file: path.into(),
                line,
                args,
                fields,
            };
            let key = (block.kind, block.name().to_owned());
            let slot = self.index.entry(key).or_default();
            if !slot.is_empty() {
                *self.report.redefinitions.entry(kind).or_default() += 1;
            }
            slot.push(self.blocks.len());
            *self.report.blocks.entry(kind).or_default() += 1;
            for e in &block.fields {
                count_modules(e, &mut self.report.modules);
            }
            self.blocks.push(block);
        }
        self.report
            .files
            .push((path.into(), self.blocks.len() - before));
        Ok(())
    }
    /// All definitions of one named block, in load order (later ones load over earlier).
    pub fn definitions(&self, kind: &str, name: &str) -> Vec<&Block> {
        self.index
            .iter()
            .filter(|((k, n), _)| *k == kind && n == name)
            .flat_map(|(_, v)| v.iter().map(|&i| &self.blocks[i]))
            .collect()
    }
    pub fn of_kind<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a Block> + 'a {
        self.blocks.iter().filter(move |b| b.kind == kind)
    }
}
fn count_modules(e: &Entry, out: &mut BTreeMap<String, usize>) {
    match &e.value {
        parse::Value::Module(m) => *out.entry(m.name.clone()).or_default() += 1,
        parse::Value::Block { fields, .. } => fields.iter().for_each(|f| count_modules(f, out)),
        _ => {}
    }
}
