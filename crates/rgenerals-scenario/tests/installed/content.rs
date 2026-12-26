//! Installed content decoding (local integration). Skips without the local game
//! data.
use crate::common::vfs;

const MAP: &str = "maps/tournament desert/tournament desert.map";

/// Tournament Desert's GlobalLighting (version 3): a MORNING map whose first terrain
/// light is warm and low; the two extra terrain lights are zero.
#[test]
fn map_global_lighting_decodes() {
    let Some(vfs) = vfs() else { return };
    let map = rgenerals_assets::map::load(vfs, MAP).unwrap();
    let lighting = map.terrain.world.lighting.as_ref().unwrap();
    assert_eq!(lighting.time_of_day, 1);
    let (terrain, objects) = lighting.current().unwrap();
    assert_eq!(terrain[0].ambient, [0.5, 0.39, 0.3]);
    assert_eq!(terrain[0].diffuse, [0.9, 0.71, 0.6]);
    assert_eq!(terrain[0].light_pos, [-0.96, 0.05, -0.29]);
    assert_eq!(terrain[1].diffuse, [0.0; 3]);
    assert_eq!(objects[0].diffuse, [0.9, 0.7, 0.6]);
    assert!(lighting.shadow_color.is_some());
}

/// Source-derived AnimatedParticleSysBoneClientUpdate: a template with it keeps its
/// first model draw's ParticleSysBone systems on the animated bones, as
/// ParticlesAttachedToAnimatedBones does. All 32 stock templates with the client
/// update (rocket pads, the train bridge, cinematic aircraft) also set the field.
#[test]
fn animated_bone_client_update_follows_animated_bones() {
    let Some(vfs) = vfs() else { return };
    let catalog = rgenerals_assets::data::Catalog::load(vfs).unwrap();
    let things = rgenerals_assets::data::Things::build(&catalog).unwrap();
    let mut updated = vec![];
    for t in &things.templates {
        let Ok(Some(draw)) = rgenerals_scenario::templates::draw(t) else {
            continue;
        };
        let client = t
            .client_updates
            .iter()
            .any(|m| m.module.name == rgenerals_scenario::templates::ANIMATED_BONE_UPDATE);
        let field = t.draws.iter().any(|m| {
            m.module
                .fields
                .iter()
                .any(|e| e.token == "ParticlesAttachedToAnimatedBones")
        });
        assert_eq!(draw.animated_particles, client || field, "{}", t.name);
        if client {
            updated.push(t.name.as_str());
        }
    }
    assert_eq!(updated.len(), 32, "{updated:?}");
    assert!(updated.contains(&"BaikonurRocketPad"));
}

/// The milestone 10 depth inventory: stock module fields that no port reads. A field
/// counts as read when a string literal in the crates' sources outside the generated
/// FieldParse tables names it (`{..}` format placeholders match any name part), it
/// joins such names of four or more characters, or it is one or more of them (or
/// nothing) before a slot number (prefix-matched fields such as
/// `ReallyDamagedParticleSystem1`, `Alpha3` or a CommandSet's `14`). A name one module reads hides the
/// same name on another, so this approximates use; it does not prove it. Each line is `<templates> <Module>::<Field>`, most templates first; fields
/// that change nothing in the original's stock play are in `EXEMPT`. Porting a field
/// shrinks the list.
#[test]
fn module_field_backlogs() {
    let Some(vfs) = vfs() else { return };
    let catalog = rgenerals_assets::data::Catalog::load(vfs).unwrap();
    let things = rgenerals_assets::data::Things::build(&catalog).unwrap();
    let read = field_reader();
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    for t in &things.templates {
        let mut seen = std::collections::BTreeSet::new();
        for m in t.modules() {
            for e in &m.module.fields {
                let key = format!("{}::{}", m.module.name, e.token);
                if !EXEMPT.iter().any(|(k, _)| *k == key) && !read(&e.token) {
                    seen.insert(key);
                }
            }
        }
        for key in seen {
            *counts.entry(key).or_default() += 1;
        }
    }
    let mut ranked: Vec<_> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let actual: String = ranked
        .iter()
        .map(|(k, n)| format!("{n:>4} {k}\n"))
        .collect();
    assert_eq!(actual, &FIELD_BACKLOGS[1..], "\n{actual}");
}

/// Whether some port reads a field name, by the `module_field_backlogs` measure.
fn field_reader() -> impl Fn(&str) -> bool {
    let (exact, patterns) = source_literals();
    move |token: &str| {
        let stem = token.trim_end_matches(|c: char| c.is_ascii_digit());
        exact.contains(token)
            || stem.is_empty()
            || patterns.iter().any(|p| matches_pattern(p, token))
            || joins_names(&exact, stem, usize::from(stem.len() < token.len()))
    }
}

/// Whether `token` is source names of four or more characters, end to end: two or more,
/// or one after a stripped slot number (`depth` starts at 1 then).
fn joins_names(names: &std::collections::BTreeSet<String>, token: &str, depth: usize) -> bool {
    if token.is_empty() {
        return depth > 1;
    }
    (4..=token.len()).any(|n| {
        token.is_char_boundary(n)
            && names.contains(&token[..n])
            && joins_names(names, &token[n..], depth + 1)
    })
}

/// A format literal's fixed parts in order; each `{..}` between them matches one or more
/// name characters.
fn matches_pattern(parts: &[String], token: &str) -> bool {
    let Some(tail) = token.strip_prefix(parts[0].as_str()) else {
        return false;
    };
    match &parts[1..] {
        [] => tail.is_empty(),
        rest => {
            (1..=tail.len()).any(|n| tail.is_char_boundary(n) && matches_pattern(rest, &tail[n..]))
        }
    }
}

/// The string literals of the workspace crates' sources, except the generated tables:
/// plain names, and format literals of name characters split at their placeholders.
fn source_literals() -> (std::collections::BTreeSet<String>, Vec<Vec<String>>) {
    fn literals(text: &str, out: &mut Vec<String>) {
        let b = text.as_bytes();
        let mut i = 0;
        while i < b.len() {
            match b[i] {
                b'/' if b.get(i + 1) == Some(&b'/') => {
                    i = text[i..].find('\n').map_or(b.len(), |n| i + n);
                }
                b'\'' if b.get(i + 1) == Some(&b'\\') => {
                    i = text[i + 3..].find('\'').map_or(b.len(), |n| i + 4 + n);
                }
                b'\'' if b.get(i + 2) == Some(&b'\'') => i += 3,
                b'r' if matches!(b.get(i + 1), Some(b'"' | b'#'))
                    && !b[i.saturating_sub(1)].is_ascii_alphanumeric() =>
                {
                    let hashes = b[i + 1..].iter().take_while(|&&c| c == b'#').count();
                    let open = i + 1 + hashes;
                    if b.get(open) != Some(&b'"') {
                        i += 1;
                        continue;
                    }
                    let close = format!("\"{}", "#".repeat(hashes));
                    let end = text[open + 1..]
                        .find(&close)
                        .map_or(b.len(), |n| open + 1 + n);
                    out.push(text[open + 1..end].to_owned());
                    i = end + close.len();
                }
                b'"' => {
                    let mut j = i + 1;
                    while j < b.len() && b[j] != b'"' {
                        j += if b[j] == b'\\' { 2 } else { 1 };
                    }
                    out.push(text[i + 1..j.min(b.len())].to_owned());
                    i = j + 1;
                }
                _ => i += 1,
            }
        }
    }
    fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs")
                && !path.ends_with("data/tables.rs")
            {
                literals(&std::fs::read_to_string(&path).unwrap(), out);
            }
        }
    }
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut all = vec![];
    for entry in std::fs::read_dir(crates).unwrap() {
        walk(&entry.unwrap().path().join("src"), &mut all);
    }
    let name = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'%')
    };
    let mut exact = std::collections::BTreeSet::new();
    let mut patterns = vec![];
    for s in all {
        if name(&s) {
            exact.insert(s);
        } else if s.contains('{') {
            let parts: Vec<String> = s
                .split('{')
                .enumerate()
                .map(|(i, p)| {
                    if i == 0 {
                        p
                    } else {
                        p.split_once('}').map_or("", |x| x.1)
                    }
                })
                .map(str::to_owned)
                .collect();
            if parts.iter().all(|p| p.is_empty() || name(p)) && parts.iter().any(|p| p.len() > 3) {
                patterns.push(parts);
            }
        }
    }
    (exact, patterns)
}

/// Stock-set fields that change nothing in the original's stock play, with the source
/// that shows it.
const EXEMPT: &[(&str, &str)] = &[
    (
        "Object::EditorSorting",
        "W3DView.cpp: only the debug audio-location overlay reads it",
    ),
    (
        "Terrain::Class",
        "TerrainTypes.cpp: copied between terrain types, otherwise WorldBuilder only",
    ),
    (
        "Object::BuildCompletion",
        "ThingTemplate.cpp calcTimeToBuild: it only selects the MultipleFactory bonus, 1.0 in stock data",
    ),
    (
        "ParticleSystem::IsOneShot",
        "ParticleSys.cpp: copied into m_isOneShot, never read",
    ),
    (
        "AIData::ForceSkirmishAI",
        "AI.cpp: a development switch, No in stock data",
    ),
    (
        "AIData::InfantryPathfindDiameter",
        "AI.cpp: m_infantryPathfindDiameter is parsed, never read",
    ),
    (
        "AIData::VehiclePathfindDiameter",
        "AI.cpp: m_vehiclePathfindDiameter is parsed, never read",
    ),
    (
        "AudioEvent::MinVolume",
        "AudioEventInfo.h: m_minVolume is read only by WorldBuilder",
    ),
    (
        "Video::Comment",
        "Video.cpp: m_commentForWB is for WorldBuilder only",
    ),
    (
        "Object::VoiceGroupSelect",
        "ThingTemplate.cpp: TTAUDIO_voiceGroupSelect has no reader",
    ),
    (
        "Object::VoiceMeetEnemy",
        "ThingTemplate.cpp: TTAUDIO_voiceMeetEnemy has no reader",
    ),
    (
        "Object::VoiceSelectElite",
        "ThingTemplate.cpp: TTAUDIO_voiceSelectElite has no reader",
    ),
    (
        "Object::VoiceTaskUnable",
        "ThingTemplate.cpp: TTAUDIO_voiceTaskUnable has no reader",
    ),
    (
        "Object::SoundCreated",
        "ThingTemplate.cpp: TTAUDIO_soundCreated has no reader",
    ),
    (
        "Object::UnitSpecificSounds::TurretMoveStart",
        "TurretAI.cpp asks only for TurretMoveLoop",
    ),
    (
        "Object::UnitSpecificSounds::VoiceCrush",
        "CommandXlat.cpp: only in force-move mode, whose CommandMap entries stock data comments out",
    ),
    (
        "StealthUpdate::FriendlyOpacityMax",
        "StealthUpdate.cpp: m_friendlyOpacityMax is parsed, never read",
    ),
    (
        "StealthUpdate::PulseFrequency",
        "StealthUpdate.cpp: m_pulseFrames is parsed, never read",
    ),
    (
        "GenerateMinefieldBehavior::UpgradedTriggeredBy",
        "GenerateMinefieldBehavior.cpp: m_mineUpgradeTrigger is parsed, never read",
    ),
    (
        "CountermeasuresBehavior::FlareBoneBaseName",
        "CountermeasuresBehavior.h: m_flareBoneBaseName is parsed, never read",
    ),
    (
        "HelicopterSlowDeathBehavior::BladeObjectName",
        "HelicopterSlowDeathUpdate.cpp: m_bladeObjectName is parsed, never read",
    ),
    (
        "SpecialAbilityUpdate::UniqueSpecialObjectTargets",
        "SpecialAbilityUpdate.h: m_uniqueSpecialObjectTargets is parsed, never read",
    ),
    (
        "SpecialAbilityUpdate::EffectValue",
        "SpecialAbilityUpdate.h: m_effectValue is parsed, never read",
    ),
    (
        "MoneyCrateCollide::ExecuteAnimationFades",
        "CrateCollide.cpp: m_executeAnimationFades is parsed, never read",
    ),
    (
        "RailroadBehavior::CrashFXTemplateName",
        "RailroadGuideAIUpdate.cpp: m_CrashFXTemplateName is parsed, never read",
    ),
    (
        "SalvageCrateCollide::MoneyChance",
        "SalvageCrateCollide.h: m_moneyChance is parsed, never read",
    ),
    (
        "MobMemberSlavedUpdate::NoNeedToCatchUpRadius",
        "MobMemberSlavedUpdate.cpp: only doCatchUpLogic reads it, and nothing calls that",
    ),
    (
        "PointDefenseLaserUpdate::PredictTargetVelocityFactor",
        "PointDefenseLaserUpdate.cpp: the predicted position is computed, then unused",
    ),
    (
        "HordeUpdate::Action",
        "HordeUpdate.h: HORDEACTION_HORDE, the default, is the only action",
    ),
    (
        "VeterancyCrateCollide::EffectRange",
        "VeterancyCrateCollide.cpp: only the AI-less level-up crates set a range, and their goal test always fails",
    ),
    (
        "HeightDieUpdate::DestroyAttachedParticlesAtHeight",
        "HeightDieUpdate.cpp: no stock gas object that sets it carries an attached particle system",
    ),
    (
        "LaserUpdate::PunchThroughScalar",
        "LaserUpdate.cpp: every stock initLaser passes an end position, so m_targetID is never set",
    ),
    (
        "AssistedTargetingUpdate::LaserFromAssisted",
        "AssistedTargetingUpdate.cpp: initLaser's parent moves the start onto the end, so it draws with no length",
    ),
    (
        "BridgeBehavior::LateralScaffoldSpeed",
        "BridgeBehavior.cpp: scaffolds only rise for a repair, and canRepairObject refuses bridges",
    ),
    (
        "BridgeBehavior::VerticalScaffoldSpeed",
        "BridgeBehavior.cpp: scaffolds only rise for a repair, and canRepairObject refuses bridges",
    ),
    (
        "BunkerBusterBehavior::SeismicEffectMagnitude",
        "BunkerBusterBehavior.cpp: DO_SEISMIC_SIMULATIONS is never defined",
    ),
    (
        "BunkerBusterBehavior::SeismicEffectRadius",
        "BunkerBusterBehavior.cpp: DO_SEISMIC_SIMULATIONS is never defined",
    ),
    (
        "WaveGuideUpdate::BridgeParticleAngleFudge",
        "WaveGuideUpdate.cpp client effect: only the Generals chi03 map has a waveguide, and no Zero Hour campaign or skirmish list starts it",
    ),
    (
        "WaveGuideUpdate::LoopingSound",
        "WaveGuideUpdate.cpp client effect: only the Generals chi03 map has a waveguide, and no Zero Hour campaign or skirmish list starts it",
    ),
    (
        "WaveGuideUpdate::ShorelineEffectDistance",
        "WaveGuideUpdate.cpp client effect: only the Generals chi03 map has a waveguide, and no Zero Hour campaign or skirmish list starts it",
    ),
    (
        "WaveGuideUpdate::WaterVelocity",
        "WaveGuideUpdate.cpp client effect: only the Generals chi03 map has a waveguide, and no Zero Hour campaign or skirmish list starts it",
    ),
    (
        "W3DModelDraw::ExtraPublicBone",
        "W3DModelDraw.cpp: it makes a bone public to name lookups; rgenerals finds every bone by name",
    ),
    (
        "W3DTruckDraw::ExtraPublicBone",
        "W3DModelDraw.cpp: it makes a bone public to name lookups; rgenerals finds every bone by name",
    ),
    (
        "W3DTankDraw::ExtraPublicBone",
        "W3DModelDraw.cpp: it makes a bone public to name lookups; rgenerals finds every bone by name",
    ),
    (
        "W3DOverlordTruckDraw::ExtraPublicBone",
        "W3DModelDraw.cpp: it makes a bone public to name lookups; rgenerals finds every bone by name",
    ),
    (
        "W3DDependencyModelDraw::ExtraPublicBone",
        "W3DModelDraw.cpp: it makes a bone public to name lookups; rgenerals finds every bone by name",
    ),
    (
        "W3DSupplyDraw::ExtraPublicBone",
        "W3DModelDraw.cpp: it makes a bone public to name lookups; rgenerals finds every bone by name",
    ),
    (
        "ControlBarScheme::GenBarButtonIn",
        "ControlBarScheme.cpp: m_genBarButtonIn is parsed, never read",
    ),
    (
        "ControlBarScheme::GenBarButtonOn",
        "ControlBarScheme.cpp: m_genBarButtonOn is parsed, never read",
    ),
    (
        "ControlBarScheme::UAttackButtonPushed",
        "ControlBarScheme.cpp: m_uAttackButtonPushed is parsed, never read",
    ),
    (
        "FXList::FXListAtBonePos::OrientToBone",
        "FXList.cpp: m_orientToBone is parsed, never read",
    ),
    (
        "DynamicGameLOD::MinParticlePriority",
        "GameLOD.cpp: m_minDynamicParticlePriority is parsed, never read",
    ),
    (
        "DynamicGameLOD::MinParticleSkipPriority",
        "GameLOD.cpp: m_minDynamicParticleSkipPriority is parsed, never read",
    ),
    (
        "DynamicGameLOD::SlowDeathScale",
        "GameLOD.cpp: m_slowDeathScale is parsed, never read",
    ),
    (
        "ObjectCreationList::DeliverPayload::StrafeLength",
        "ObjectCreationList.cpp: m_strafeLength is parsed, never read",
    ),
    (
        "StaticGameLOD::MinimumProcessorFps",
        "GameLOD.cpp: m_minProcessorFPS is parsed, never read",
    ),
    (
        "StaticGameLOD::UseEmissiveNightMaterials",
        "GameLOD.cpp: m_useEmissiveNightMaterials is parsed, never read",
    ),
    (
        "AudioSettings::TimeBetweenDrawableSounds",
        "GameAudio.cpp: m_drawableAmbientFrames is parsed, never read",
    ),
    (
        "GameData::BuildSpeed",
        "GlobalData.cpp: m_BuildSpeed is parsed, never read",
    ),
    (
        "GameData::CameraAudibleRadius",
        "GlobalData.cpp: m_cameraAudibleRadius is parsed, never read",
    ),
    (
        "GameData::CommandCenterHealAmount",
        "GlobalData.cpp: m_commandCenterHealAmount is parsed, never read",
    ),
    (
        "GameData::CommandCenterHealRange",
        "GlobalData.cpp: m_commandCenterHealRange is parsed, never read",
    ),
    (
        "GameData::ContainerPipScaleFactor",
        "GlobalData.cpp: m_containerPipScaleFactor is parsed, never read",
    ),
    (
        "GameData::DebugAIObstacles",
        "GlobalData.cpp: m_debugAIObstacles is parsed, never read",
    ),
    (
        "GameData::GroupSelectMinSelectSize",
        "GlobalData.cpp: m_groupSelectMinSelectSize is parsed, never read",
    ),
    (
        "GameData::GroupSelectVolumeBase",
        "GlobalData.cpp: m_groupSelectVolumeBase is parsed, never read",
    ),
    (
        "GameData::GroupSelectVolumeIncrement",
        "GlobalData.cpp: m_groupSelectVolumeIncrement is parsed, never read",
    ),
    (
        "GameData::MaxShellScreens",
        "GlobalData.cpp: m_maxShellScreens is parsed, never read",
    ),
    (
        "GameData::MaxUnitSelectSounds",
        "GlobalData.cpp: m_maxUnitSelectSounds is parsed, never read",
    ),
    (
        "GameData::TerrainHeightAtEdgeOfMap",
        "GlobalData.cpp: m_terrainHeightAtEdgeOfMap is parsed, never read",
    ),
    (
        "GameData::VideoOn",
        "GlobalData.cpp: m_videoOn is parsed, never read",
    ),
    (
        "InGameUI::MilitaryCaptionRandomizeTyping",
        "InGameUI.cpp: m_militaryCaptionRandomizeTyping is parsed, never read",
    ),
    (
        "MiscAudio::RadarNotifyUnderAttackSound",
        "MiscAudio.cpp: m_radarUnderAttackSound is parsed, never read",
    ),
    (
        "MiscAudio::RadarNotifyUnitUnderAttackSound",
        "MiscAudio.cpp: m_radarUnitUnderAttackSound is parsed, never read",
    ),
    (
        "Object::IsForbidden",
        "ThingTemplate.cpp: m_isForbidden is parsed, never read",
    ),
    (
        "GameData::MultipleFactory",
        "ThingTemplate.cpp calcTimeToBuild: the stock 1.0 multiplies each extra factory by one",
    ),
    (
        "InGameUI::MaxSelectionSize",
        "InGameUI.cpp: the stock 0 disables the cap",
    ),
    (
        "GameData::HistoricDamageLimit",
        "Weapon.cpp: the stock 5000 ms outlasts every stock HistoricBonusTime, which already expires the history",
    ),
    (
        "ObjectCreationList::CreateDebris::ExtraBounciness",
        "PhysicsUpdate.cpp: setExtraBounciness's m_extraBounciness is never read",
    ),
    (
        "ObjectCreationList::CreateObject::ExtraBounciness",
        "PhysicsUpdate.cpp: setExtraBounciness's m_extraBounciness is never read",
    ),
];

const FIELD_BACKLOGS: &str = r"
";

/// The depth inventory for the other stock INI definitions: each `<Kind>::<Field>`
/// (nested blocks as `<Kind>::<Block>::<Field>`) that a stock block sets and no port
/// reads, by the `module_field_backlogs` measure, with the number of blocks setting it.
/// Object modules are left to `module_field_backlogs`.
#[test]
fn definition_field_backlogs() {
    fn walk(
        prefix: &str,
        fields: &[rgenerals_assets::data::Entry],
        read: &dyn Fn(&str) -> bool,
        out: &mut std::collections::BTreeSet<String>,
    ) {
        for e in fields {
            match &e.value {
                rgenerals_assets::data::Value::Module(_) => {}
                rgenerals_assets::data::Value::Block { fields, .. } => {
                    walk(&format!("{prefix}::{}", e.token), fields, read, out);
                }
                _ => {
                    let key = format!("{prefix}::{}", e.token);
                    if !EXEMPT.iter().any(|(k, _)| *k == key) && !read(&e.token) {
                        out.insert(key);
                    }
                }
            }
        }
    }
    let Some(vfs) = vfs() else { return };
    let catalog = rgenerals_assets::data::Catalog::load(vfs).unwrap();
    let read = field_reader();
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    for b in &catalog.blocks {
        let mut seen = std::collections::BTreeSet::new();
        walk(b.kind, &b.fields, &read, &mut seen);
        for key in seen {
            *counts.entry(key).or_default() += 1;
        }
    }
    let mut ranked: Vec<_> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let actual: String = ranked
        .iter()
        .map(|(k, n)| format!("{n:>4} {k}\n"))
        .collect();
    assert_eq!(actual, &DEFINITION_BACKLOGS[1..], "\n{actual}");
}

const DEFINITION_BACKLOGS: &str = r"
  96 CommandMap::Key
  96 CommandMap::Modifiers
  96 CommandMap::Transition
  96 CommandMap::UseableIn
  73 CommandMap::Category
  56 WindowTransition::Window::FrameDelay
  54 WindowTransition::Window::WinName
  39 Locomotor::MaximumWheelCompression
  27 Bridge::ScaffoldObjectName
  27 Bridge::ScaffoldSupportObjectName
  15 ControlBarScheme::BeaconButtonPushed
  15 ControlBarScheme::BeaconLR
  15 ControlBarScheme::BeaconUL
  15 ControlBarScheme::BuddyButtonPushed
  15 ControlBarScheme::ChatLR
  15 ControlBarScheme::ChatUL
  15 ControlBarScheme::CommandBarBorderColor
  15 ControlBarScheme::CommandMarkerImage
  15 ControlBarScheme::GeneralLR
  15 ControlBarScheme::GeneralUL
  15 ControlBarScheme::IdleWorkerButtonPushed
  15 ControlBarScheme::MinMaxButtonPushed
  15 ControlBarScheme::MinMaxLR
  15 ControlBarScheme::MinMaxUL
  15 ControlBarScheme::MoneyLR
  15 ControlBarScheme::MoneyUL
  15 ControlBarScheme::OptionsButtonPushed
  15 ControlBarScheme::OptionsLR
  15 ControlBarScheme::OptionsUL
  15 ControlBarScheme::PowerBarLR
  15 ControlBarScheme::PowerBarUL
  15 ControlBarScheme::ToggleButtonDownPushed
  15 ControlBarScheme::ToggleButtonUpPushed
  15 ControlBarScheme::UAttackLR
  15 ControlBarScheme::UAttackUL
  15 ControlBarScheme::WorkerLR
  15 ControlBarScheme::WorkerUL
  15 PlayerTemplate::OldFaction
  14 Animation::NumberImages
  14 PlayerTemplate::LoadScreenImage
   6 WebpageURL::URL
   5 Object::InstanceScaleFuzziness
   4 DynamicGameLOD::DebrisSkipMask
   4 DynamicGameLOD::MinimumFPS
   4 DynamicGameLOD::ParticleSkipMask
   4 WaterSet::SkyTexelsPerUnit
   4 WaterSet::SkyTexture
   4 WaterSet::TransparentDiffuseColor
   4 WaterSet::UScrollPerMS
   4 WaterSet::VScrollPerMS
   4 WaterSet::Vertex00Color
   4 WaterSet::Vertex01Color
   4 WaterSet::Vertex10Color
   4 WaterSet::Vertex11Color
   4 WaterSet::WaterRepeatCount
   4 WaterSet::WaterTexture
   3 StaticGameLOD::MinimumFPS
   3 StaticGameLOD::StreamCount
   2 Bridge::DamagedToSound
   2 Bridge::NumFXPerType
   2 Bridge::RepairedToSound
   2 Bridge::TransitionToFX
   2 Bridge::TransitionToOCL
   2 GameData::MapName
   1 AudioSettings::AudioFootprintInBytes
   1 AudioSettings::Default2DSpeakerType
   1 AudioSettings::Default3DSpeakerType
   1 AudioSettings::OutputBits
   1 AudioSettings::OutputChannels
   1 AudioSettings::OutputRate
   1 AudioSettings::Preferred3DHW1
   1 AudioSettings::Preferred3DHW2
   1 AudioSettings::Preferred3DSW
   1 AudioSettings::StreamCount
   1 AudioSettings::UseDigital
   1 AudioSettings::UseMidi
   1 Campaign::FinalVictoryMovie
   1 Campaign::Mission::BriefingVoice
   1 Campaign::Mission::LocationNameLabel
   1 Campaign::Mission::ObjectiveLine0
   1 Campaign::Mission::ObjectiveLine1
   1 Campaign::Mission::ObjectiveLine2
   1 Campaign::Mission::ObjectiveLine3
   1 Campaign::Mission::UnitNames0
   1 Campaign::Mission::UnitNames1
   1 Campaign::Mission::UnitNames2
   1 ChallengeGenerals::GeneralPersona0::BioBirthplaceString
   1 ChallengeGenerals::GeneralPersona0::BioClassNumberString
   1 ChallengeGenerals::GeneralPersona0::BioDOBString
   1 ChallengeGenerals::GeneralPersona0::SelectionSound
   1 ChallengeGenerals::GeneralPersona10::BioBirthplaceString
   1 ChallengeGenerals::GeneralPersona10::BioClassNumberString
   1 ChallengeGenerals::GeneralPersona10::BioDOBString
   1 ChallengeGenerals::GeneralPersona10::SelectionSound
   1 ChallengeGenerals::GeneralPersona11::BioBirthplaceString
   1 ChallengeGenerals::GeneralPersona11::BioClassNumberString
   1 ChallengeGenerals::GeneralPersona11::BioDOBString
   1 ChallengeGenerals::GeneralPersona11::SelectionSound
   1 ChallengeGenerals::GeneralPersona1::BioBirthplaceString
   1 ChallengeGenerals::GeneralPersona1::BioClassNumberString
   1 ChallengeGenerals::GeneralPersona1::BioDOBString
   1 ChallengeGenerals::GeneralPersona1::SelectionSound
   1 ChallengeGenerals::GeneralPersona2::BioBirthplaceString
   1 ChallengeGenerals::GeneralPersona2::BioClassNumberString
   1 ChallengeGenerals::GeneralPersona2::BioDOBString
   1 ChallengeGenerals::GeneralPersona2::SelectionSound
   1 ChallengeGenerals::GeneralPersona3::BioBirthplaceString
   1 ChallengeGenerals::GeneralPersona3::BioClassNumberString
   1 ChallengeGenerals::GeneralPersona3::BioDOBString
   1 ChallengeGenerals::GeneralPersona3::SelectionSound
   1 ChallengeGenerals::GeneralPersona4::BioBirthplaceString
   1 ChallengeGenerals::GeneralPersona4::BioClassNumberString
   1 ChallengeGenerals::GeneralPersona4::BioDOBString
   1 ChallengeGenerals::GeneralPersona4::SelectionSound
   1 ChallengeGenerals::GeneralPersona5::BioBirthplaceString
   1 ChallengeGenerals::GeneralPersona5::BioClassNumberString
   1 ChallengeGenerals::GeneralPersona5::BioDOBString
   1 ChallengeGenerals::GeneralPersona5::SelectionSound
   1 ChallengeGenerals::GeneralPersona6::BioBirthplaceString
   1 ChallengeGenerals::GeneralPersona6::BioClassNumberString
   1 ChallengeGenerals::GeneralPersona6::BioDOBString
   1 ChallengeGenerals::GeneralPersona6::SelectionSound
   1 ChallengeGenerals::GeneralPersona7::BioBirthplaceString
   1 ChallengeGenerals::GeneralPersona7::BioClassNumberString
   1 ChallengeGenerals::GeneralPersona7::BioDOBString
   1 ChallengeGenerals::GeneralPersona7::SelectionSound
   1 ChallengeGenerals::GeneralPersona8::BioBirthplaceString
   1 ChallengeGenerals::GeneralPersona8::BioClassNumberString
   1 ChallengeGenerals::GeneralPersona8::BioDOBString
   1 ChallengeGenerals::GeneralPersona8::SelectionSound
   1 ChallengeGenerals::GeneralPersona9::BioBirthplaceString
   1 ChallengeGenerals::GeneralPersona9::BioClassNumberString
   1 ChallengeGenerals::GeneralPersona9::BioDOBString
   1 ChallengeGenerals::GeneralPersona9::SelectionSound
   1 DrawGroupInfo::ColorForText
   1 DrawGroupInfo::ColorForTextDropShadow
   1 DrawGroupInfo::DrawPositionYPixel
   1 DrawGroupInfo::DropShadowOffsetX
   1 DrawGroupInfo::DropShadowOffsetY
   1 DrawGroupInfo::FontIsBold
   1 DrawGroupInfo::UsePlayerColor
   1 GameData::AmmoPipScaleFactor
   1 GameData::AudioOn
   1 GameData::AutoAflameParticleMax
   1 GameData::AutoFireParticleLargeMax
   1 GameData::AutoFireParticleMediumMax
   1 GameData::AutoFireParticleSmallMax
   1 GameData::AutoSmokeParticleLargeMax
   1 GameData::AutoSmokeParticleMediumMax
   1 GameData::AutoSmokeParticleSmallMax
   1 GameData::ChipsetType
   1 GameData::ClearAlpha
   1 GameData::DebugAI
   1 GameData::DefaultOcclusionDelay
   1 GameData::DrawEntireTerrain
   1 GameData::DrawSkyBox
   1 GameData::FogAlpha
   1 GameData::ForceModelsToFollowTimeOfDay
   1 GameData::ForceModelsToFollowWeather
   1 GameData::FramesPerSecondLimit
   1 GameData::GetHealedAnimationTime
   1 GameData::GetHealedAnimationZRise
   1 GameData::HideGarrisonFlags
   1 GameData::KeyboardScrollSpeedFactor
   1 GameData::MakeTrackMarks
   1 GameData::MaxFieldParticleCount
   1 GameData::MaxLineBuildObjects
   1 GameData::MaxRoadIndex
   1 GameData::MaxRoadSegments
   1 GameData::MaxRoadTypes
   1 GameData::MaxRoadVertex
   1 GameData::MaxTerrainTracks
   1 GameData::MultiPassTerrain
   1 GameData::MusicOn
   1 GameData::NetworkCushionHistoryLength
   1 GameData::NetworkDisconnectScreenNotifyTime
   1 GameData::NetworkDisconnectTime
   1 GameData::NetworkFPSHistoryLength
   1 GameData::NetworkKeepAliveDelay
   1 GameData::NetworkLatencyHistoryLength
   1 GameData::NetworkPlayerTimeoutTime
   1 GameData::NetworkRunAheadMetricsTime
   1 GameData::NetworkRunAheadSlack
   1 GameData::OccludedColorLuminanceScale
   1 GameData::ScrollAmountCutoff
   1 GameData::ShowObjectHealth
   1 GameData::ShroudAlpha
   1 GameData::ShroudColor
   1 GameData::SoundsOn
   1 GameData::SpeechOn
   1 GameData::StandardPublicBone
   1 GameData::StealthFriendlyOpacity
   1 GameData::StretchTerrain
   1 GameData::TerrainLOD
   1 GameData::TerrainLODTargetTimeMS
   1 GameData::TerrainLightingAfternoonAmbient
   1 GameData::TerrainLightingAfternoonAmbient2
   1 GameData::TerrainLightingAfternoonAmbient3
   1 GameData::TerrainLightingAfternoonDiffuse
   1 GameData::TerrainLightingAfternoonDiffuse2
   1 GameData::TerrainLightingAfternoonDiffuse3
   1 GameData::TerrainLightingAfternoonLightPos
   1 GameData::TerrainLightingAfternoonLightPos2
   1 GameData::TerrainLightingAfternoonLightPos3
   1 GameData::TerrainLightingEveningAmbient
   1 GameData::TerrainLightingEveningDiffuse
   1 GameData::TerrainLightingEveningLightPos
   1 GameData::TerrainLightingMorningAmbient
   1 GameData::TerrainLightingMorningDiffuse
   1 GameData::TerrainLightingMorningLightPos
   1 GameData::TerrainLightingNightAmbient
   1 GameData::TerrainLightingNightDiffuse
   1 GameData::TerrainLightingNightLightPos
   1 GameData::TerrainObjectsLightingAfternoonAmbient
   1 GameData::TerrainObjectsLightingAfternoonAmbient2
   1 GameData::TerrainObjectsLightingAfternoonAmbient3
   1 GameData::TerrainObjectsLightingAfternoonDiffuse
   1 GameData::TerrainObjectsLightingAfternoonDiffuse2
   1 GameData::TerrainObjectsLightingAfternoonDiffuse3
   1 GameData::TerrainObjectsLightingAfternoonLightPos
   1 GameData::TerrainObjectsLightingAfternoonLightPos2
   1 GameData::TerrainObjectsLightingAfternoonLightPos3
   1 GameData::TerrainObjectsLightingEveningAmbient
   1 GameData::TerrainObjectsLightingEveningDiffuse
   1 GameData::TerrainObjectsLightingEveningLightPos
   1 GameData::TerrainObjectsLightingMorningAmbient
   1 GameData::TerrainObjectsLightingMorningDiffuse
   1 GameData::TerrainObjectsLightingMorningLightPos
   1 GameData::TerrainObjectsLightingNightAmbient
   1 GameData::TerrainObjectsLightingNightDiffuse
   1 GameData::TerrainObjectsLightingNightLightPos
   1 GameData::TimeOfDay
   1 GameData::Use3WayTerrainBlends
   1 GameData::UseBehindBuildingMarker
   1 GameData::UseCloudPlane
   1 GameData::UseFPSLimit
   1 GameData::UseHalfHeightMap
   1 GameData::UseTrees
   1 GameData::UseWaterPlane
   1 GameData::VertexWaterAngle1
   1 GameData::VertexWaterAngle2
   1 GameData::VertexWaterAngle3
   1 GameData::VertexWaterAngle4
   1 GameData::VertexWaterAttenuationA1
   1 GameData::VertexWaterAttenuationA2
   1 GameData::VertexWaterAttenuationA3
   1 GameData::VertexWaterAttenuationA4
   1 GameData::VertexWaterAttenuationB1
   1 GameData::VertexWaterAttenuationB2
   1 GameData::VertexWaterAttenuationB3
   1 GameData::VertexWaterAttenuationB4
   1 GameData::VertexWaterAttenuationC1
   1 GameData::VertexWaterAttenuationC2
   1 GameData::VertexWaterAttenuationC3
   1 GameData::VertexWaterAttenuationC4
   1 GameData::VertexWaterAttenuationRange1
   1 GameData::VertexWaterAttenuationRange2
   1 GameData::VertexWaterAttenuationRange3
   1 GameData::VertexWaterAttenuationRange4
   1 GameData::VertexWaterAvailableMaps1
   1 GameData::VertexWaterAvailableMaps2
   1 GameData::VertexWaterAvailableMaps3
   1 GameData::VertexWaterAvailableMaps4
   1 GameData::VertexWaterGridSize1
   1 GameData::VertexWaterGridSize2
   1 GameData::VertexWaterGridSize3
   1 GameData::VertexWaterGridSize4
   1 GameData::VertexWaterHeightClampHi1
   1 GameData::VertexWaterHeightClampHi2
   1 GameData::VertexWaterHeightClampHi3
   1 GameData::VertexWaterHeightClampHi4
   1 GameData::VertexWaterHeightClampLow1
   1 GameData::VertexWaterHeightClampLow2
   1 GameData::VertexWaterHeightClampLow3
   1 GameData::VertexWaterHeightClampLow4
   1 GameData::VertexWaterXGridCells1
   1 GameData::VertexWaterXGridCells2
   1 GameData::VertexWaterXGridCells3
   1 GameData::VertexWaterXGridCells4
   1 GameData::VertexWaterXPosition1
   1 GameData::VertexWaterXPosition2
   1 GameData::VertexWaterXPosition3
   1 GameData::VertexWaterXPosition4
   1 GameData::VertexWaterYGridCells1
   1 GameData::VertexWaterYGridCells2
   1 GameData::VertexWaterYGridCells3
   1 GameData::VertexWaterYGridCells4
   1 GameData::VertexWaterYPosition1
   1 GameData::VertexWaterYPosition2
   1 GameData::VertexWaterYPosition3
   1 GameData::VertexWaterYPosition4
   1 GameData::VertexWaterZPosition1
   1 GameData::VertexWaterZPosition2
   1 GameData::VertexWaterZPosition3
   1 GameData::VertexWaterZPosition4
   1 GameData::WaterExtentX
   1 GameData::WaterExtentY
   1 GameData::WaterPositionX
   1 GameData::WaterPositionY
   1 GameData::WaterPositionZ
   1 GameData::WaterType
   1 InGameUI::DrawRMBScrollAnchor
   1 InGameUI::MoveRMBScrollAnchor
   1 Language::NativeDebugDisplay
   1 Language::UnicodeFontName
   1 MiscAudio::BattleCrySound
   1 MiscAudio::CrateShroud
   1 MiscAudio::LockonTickSound
   1 Mouse::AdjustTooltipAltColor
   1 Mouse::DragTolerance
   1 Mouse::DragTolerance3D
   1 Mouse::DragToleranceMS
   1 Mouse::OrthoCamera
   1 Mouse::OrthoZoom
   1 Mouse::TooltipAnimateBackground
   1 Mouse::TooltipBackgroundColor
   1 Mouse::TooltipBorderColor
   1 Mouse::TooltipDelayTime
   1 Mouse::TooltipFillTime
   1 Mouse::TooltipFontIsBold
   1 Mouse::TooltipFontSize
   1 Mouse::TooltipHighlightColor
   1 Mouse::TooltipShadowColor
   1 Mouse::TooltipTextColor
   1 Mouse::TooltipWidth
   1 Mouse::UseTooltipAltBackColor
   1 Mouse::UseTooltipAltTextColor
   1 MultiplayerSettings::ShowRandomColor
   1 MultiplayerSettings::ShowRandomPlayerTemplate
   1 MultiplayerSettings::StartCountdownTimer
   1 Object::DisplayColor
   1 Object::IsPrerequisite
   1 OnlineChatColors::AcceptFalse
   1 OnlineChatColors::AcceptTrue
   1 OnlineChatColors::ChatBuddy
   1 OnlineChatColors::ChatEmote
   1 OnlineChatColors::ChatOwner
   1 OnlineChatColors::ChatOwnerEmote
   1 OnlineChatColors::ChatPriv
   1 OnlineChatColors::ChatPrivEmote
   1 OnlineChatColors::ChatPrivOwner
   1 OnlineChatColors::ChatPrivOwnerEmote
   1 OnlineChatColors::ChatRoom
   1 OnlineChatColors::ChatSelf
   1 OnlineChatColors::CurrentRoom
   1 OnlineChatColors::Game
   1 OnlineChatColors::GameCRCMismatch
   1 OnlineChatColors::GameFull
   1 OnlineChatColors::MOTD
   1 OnlineChatColors::MOTDHeading
   1 OnlineChatColors::MapSelected
   1 OnlineChatColors::MapUnselected
   1 OnlineChatColors::PlayerBuddy
   1 OnlineChatColors::PlayerIgnored
   1 OnlineChatColors::PlayerOwner
   1 OnlineChatColors::PlayerSelf
   1 PlayerTemplate::IsObserver
   1 Terrain::BlendEdges
";

/// Source-derived DeliverPayloadAIUpdate VisibleDropBoneBaseName: the A-10 Missile
/// Strike's missiles start at the jet's WeaponA01 and WeaponA02 wing bones
/// (`getPristineBonePositions("WeaponA", n)`), on either side of its center; the
/// Artillery Barrage's invisible cannon has no RootTransform01 and drops from its
/// position.
#[test]
fn delivery_drop_bones_resolve_on_the_transport_model() {
    let Some(vfs) = vfs() else { return };
    let store = rgenerals_scenario::templates::Store::new(vfs).unwrap();
    let bones = |name: &str| {
        let mut list = rgenerals_scenario::ocl::load(store.catalog(), name)
            .unwrap()
            .unwrap();
        store.prepare_deliveries(vfs, &mut list);
        list.nuggets
            .iter()
            .find_map(|n| match n {
                rgenerals_sim::ocl::Nugget::DeliverPayload(d) => Some(d.drop_bones.clone()),
                _ => None,
            })
            .unwrap()
    };
    let a10 = bones("SUPERWEAPON_A10ThunderboltMissileStrike1");
    assert!(a10.len() >= 2, "{a10:?}");
    let (left, right) = (a10[0].unwrap(), a10[1].unwrap());
    assert!(left[1] * right[1] < 0.0, "{left:?} {right:?}");
    assert!(
        bones("SUPERWEAPON_ArtilleryBarrage1")
            .iter()
            .all(Option::is_none)
    );
}
