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
    assert_eq!(module_field_backlog(vfs), &FIELD_BACKLOGS[1..]);
}

/// The `module_field_backlogs` and `definition_field_backlogs` inventories with the
/// ShockWave mod mounted (local integration; skips without `assets/Mods/ShockWave`):
/// the mod sets fields stock data never does, and none is left unread.
#[test]
fn shockwave_field_backlogs() {
    let Some(vfs) = crate::common::shockwave_vfs() else {
        return;
    };
    assert_eq!(module_field_backlog(vfs), "");
    assert_eq!(definition_field_backlog(vfs), "");
}

fn module_field_backlog(vfs: &rgenerals_assets::vfs::VirtualFileSystem) -> String {
    let catalog = rgenerals_assets::data::Catalog::load(vfs).unwrap();
    let things = rgenerals_assets::data::Things::build(&catalog).unwrap();
    let read = field_reader();
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    for t in &things.templates {
        let mut seen = std::collections::BTreeSet::new();
        for m in t.modules() {
            for e in &m.module.fields {
                let key = format!("{}::{}", m.module.name, e.token);
                if !listed(&key) && !read(&e.token) {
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
    eprintln!("{actual}");
    actual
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

/// Whether `EXEMPT` or `HARD_CODED` lists a field key; a trailing `*` matches any rest.
fn listed(key: &str) -> bool {
    EXEMPT
        .iter()
        .chain(HARD_CODED)
        .any(|(k, _)| match k.strip_suffix('*') {
            Some(prefix) => key.starts_with(prefix),
            None => *k == key,
        })
}

/// Stock-set fields the port reproduces as constants equal to the stock value, with
/// where the constant lives.
const HARD_CODED: &[(&str, &str)] = &[
    (
        "MultiplayerSettings::ShowRandom*",
        "shell.rs: the lobby's apparent random side, color and start (stock Yes)",
    ),
    (
        "MultiplayerSettings::StartCountdownTimer",
        "lan.rs Lan::countdown, the stock 5 seconds",
    ),
    (
        "GameData::NetworkRunAheadSlack",
        "network.rs RUN_AHEAD_SLACK",
    ),
    (
        "GameData::NetworkDisconnectTime",
        "network.rs DISCONNECT_TIME",
    ),
    (
        "GameData::NetworkPlayerTimeoutTime",
        "network.rs PLAYER_TIMEOUT_TIME",
    ),
    (
        "GameData::NetworkDisconnectScreenNotifyTime",
        "network.rs DISCONNECT_SCREEN_NOTIFY_TIME",
    ),
    (
        "GameData::OccludedColorLuminanceScale",
        "terrain.rs OCCLUDED_LUMINANCE_SCALE",
    ),
    (
        "GameData::UseBehindBuildingMarker",
        "terrain.rs: occluded units always draw in their player's occluded color",
    ),
    (
        "GameData::DefaultOcclusionDelay",
        "sim objects.rs OCCLUSION_DELAY",
    ),
    ("GameData::MaxTerrainTracks", "tracks.rs MAX_TRACKS"),
    (
        "GameData::MakeTrackMarks",
        "tracks.rs: tread marks are always made",
    ),
    (
        "GameData::ShowObjectHealth",
        "scene.rs health_bar: always shown",
    ),
    (
        "InGameUI::MoveRMBScrollAnchor",
        "look_at.rs: the anchor always trails (shouldMoveRMBScrollAnchor)",
    ),
    (
        "InGameUI::DrawRMBScrollAnchor",
        "No in stock; the client never draws the anchor",
    ),
    (
        "PlayerTemplate::IsObserver",
        "lobby.rs: observers take FactionObserver, the one template that sets it",
    ),
    (
        "GameData::ShroudColor",
        "terrain.rs: the single-channel shroud texture is the stock white",
    ),
    (
        "GameData::ForceModelsToFollowTimeOfDay",
        "draw_state.rs: NIGHT is always set at night (Object.cpp:2995)",
    ),
    (
        "GameData::ForceModelsToFollowWeather",
        "draw_state.rs: SNOW is always set on snowy maps (Object.cpp:3000)",
    ),
    (
        "GameData::Use3WayTerrainBlends",
        "terrain.rs: the extra (three-way) blends always draw",
    ),
    (
        "GameData::FramesPerSecondLimit",
        "playback.rs fps 30: the logic rate, and the client frames the camera counts",
    ),
    (
        "GameData::UseFPSLimit",
        "display.rs fps_limit: the detail presets' limit",
    ),
    (
        "GameData::NetworkFPSHistoryLength",
        "network.rs FPS_HISTORY",
    ),
    (
        "GameData::NetworkLatencyHistoryLength",
        "network.rs LATENCY_HISTORY",
    ),
    (
        "GameData::NetworkCushionHistoryLength",
        "network.rs CUSHION_HISTORY",
    ),
    (
        "GameData::NetworkRunAheadMetricsTime",
        "network.rs RUN_AHEAD_METRICS_TIME",
    ),
];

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
        "W3DOverlordTankDraw::ExtraPublicBone",
        "W3DModelDraw.cpp: it makes a bone public to name lookups; rgenerals finds every bone by name",
    ),
    (
        "W3DOverlordAircraftDraw::ExtraPublicBone",
        "W3DModelDraw.cpp: it makes a bone public to name lookups; rgenerals finds every bone by name",
    ),
    (
        "UnitCrateCollide::ExecuteAnimationFades",
        "CrateCollide.cpp: m_executeAnimationFades is parsed, never read",
    ),
    (
        "SalvageCrateCollide::ExecuteAnimationFades",
        "CrateCollide.cpp: m_executeAnimationFades is parsed, never read",
    ),
    (
        "HealCrateCollide::ExecuteAnimationFades",
        "CrateCollide.cpp: m_executeAnimationFades is parsed, never read",
    ),
    (
        "VeterancyCrateCollide::ExecuteAnimationFades",
        "CrateCollide.cpp: m_executeAnimationFades is parsed, never read",
    ),
    (
        "EMPUpdate::VictimForbiddenKindOf",
        "EMPUpdate.cpp: the victim KindOf test that reads it is commented out",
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
        "DynamicGameLOD::SlowDeathScale",
        "SlowDeathBehavior reads it through getSlowDeathScale; 1.0 at every stock level",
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
    (
        "Locomotor::MaximumWheelCompression",
        "Drawable.cpp: its reads are commented out",
    ),
    (
        "Bridge::Scaffold*",
        "BridgeBehavior: canRepairObject refuses bridges, so no scaffold rises",
    ),
    (
        "Bridge::DamagedToSound",
        "GenericBridge is a 1-health ImmortalBody: bridges never change damage state",
    ),
    (
        "Bridge::RepairedToSound",
        "GenericBridge is a 1-health ImmortalBody: bridges never change damage state",
    ),
    (
        "Bridge::TransitionToOCL",
        "GenericBridge is a 1-health ImmortalBody: bridges never change damage state",
    ),
    (
        "Bridge::TransitionToFX",
        "GenericBridge is a 1-health ImmortalBody: bridges never change damage state",
    ),
    (
        "Bridge::NumFXPerType",
        "GenericBridge is a 1-health ImmortalBody: bridges never change damage state",
    ),
    ("CommandMap::Category", "KeyboardOptionsMenu only"),
    (
        "Object::InstanceScaleFuzziness",
        "W3DTreeDraw zeroes it and the Drawable read is commented out",
    ),
    (
        "Object::IsPrerequisite",
        "ThingTemplate.cpp: a debug assert only",
    ),
    ("Object::DisplayColor", "WorldBuilder only"),
    (
        "MiscAudio::BattleCrySound",
        "CommandXlat.cpp: the DEMO_BATTLE_CRY meta only",
    ),
    (
        "MiscAudio::CrateShroud",
        "no stock crate has a ShroudCrateCollide",
    ),
    (
        "MiscAudio::LockonTickSound",
        "no stock object plays the jet lock-on tick",
    ),
    (
        "Campaign::Mission::BriefingVoice",
        "LoadScreen.cpp:557: the moveWindows call that would use it is pulled",
    ),
    (
        "Campaign::Mission::LocationNameLabel",
        "LoadScreen.cpp:557: the moveWindows call that would use it is pulled",
    ),
    (
        "Campaign::Mission::ObjectiveLine*",
        "LoadScreen.cpp:557: the moveWindows call that would use it is pulled",
    ),
    (
        "Campaign::Mission::UnitNames*",
        "LoadScreen.cpp:557: the moveWindows call that would use it is pulled",
    ),
    (
        "ChallengeGenerals::GeneralPersona*",
        "ChallengeMenu.cpp: the Bio birthplace, class, DOB and SelectionSound reads are commented out",
    ),
    ("OnlineChatColors::*", "GameSpy lobby only"),
    (
        "ControlBarScheme::MinMaxButton*",
        "ControlBarScheme.cpp: the reads are commented out",
    ),
    (
        "PlayerTemplate::GeneralImage",
        "PopupPlayerInfo (GameSpy) only",
    ),
    (
        "PlayerTemplate::OldFaction",
        "GameSpy's limit-armies option only",
    ),
    (
        "PlayerTemplate::LoadScreenImage",
        "LoadScreen.cpp: its reads are commented out",
    ),
    (
        "GameData::StealthFriendlyOpacity",
        "StealthUpdate::getFriendlyOpacity always returns FriendlyOpacityMin",
    ),
    (
        "GameData::AmmoPipScaleFactor",
        "Drawable.cpp: under the undefined SCALE_ICONS_WITH_ZOOM_ML",
    ),
    (
        "GameData::HideGarrisonFlags",
        "_DEBUG/_INTERNAL builds only",
    ),
    (
        "GameData::KeyboardScrollSpeedFactor",
        "GlobalData.cpp:1227 overwrites it from OptionPreferences",
    ),
    (
        "GameData::MapName",
        "the map comes from the shell or the command line",
    ),
    ("GameData::AudioOn", "Yes in stock: audio is on"),
    ("GameData::MusicOn", "Yes in stock: music is on"),
    ("GameData::SoundsOn", "Yes in stock: sounds are on"),
    ("GameData::SpeechOn", "Yes in stock: speech is on"),
    ("GameData::ChipsetType", "a renderer device override"),
    ("GameData::DebugAI", "debug overlay only"),
    ("GameData::MaxRoad*", "W3DRoadBuffer allocation sizes"),
    (
        "GameData::StandardPublicBone",
        "the port resolves every bone by name",
    ),
    (
        "GameData::TerrainLighting*",
        "WorldHeightMap.cpp:791: the map's GlobalLighting chunk overwrites it",
    ),
    (
        "GameData::TerrainObjectsLighting*",
        "WorldHeightMap.cpp:791: the map's GlobalLighting chunk overwrites it",
    ),
    (
        "GameData::TimeOfDay",
        "the map's GlobalLighting chunk sets the time of day",
    ),
    (
        "GameData::VertexWater*",
        "TerrainLogic::enableWaterGrid: only the Generals CHI03, GLA01, USA06 and nVidia demo maps",
    ),
    (
        "GameData::WaterType",
        "0 in stock: the translucent water the port draws",
    ),
    (
        "GameData::WaterPosition*",
        "W3DTerrainVisual.cpp:260: the debug water plane's transform",
    ),
    (
        "GameData::WaterExtent*",
        "W3DDebugIcons and PolygonTrigger debug water only",
    ),
    (
        "GameData::UseWaterPlane",
        "HeightMap.cpp overwrites it for the debug water plane",
    ),
    (
        "GameData::StretchTerrain",
        "HeightMap.cpp overwrites it; No in stock",
    ),
    (
        "GameData::UseHalfHeightMap",
        "HeightMap.cpp overwrites it; No in stock",
    ),
    ("GameData::DrawEntireTerrain", "a renderer culling toggle"),
    ("GameData::MultiPassTerrain", "a renderer pass-count toggle"),
    ("GameData::TerrainLOD", "DISABLE in stock"),
    (
        "GameData::TerrainLODTargetTimeMS",
        "only under the disabled TerrainLOD",
    ),
    (
        "Mouse::OrthoZoom",
        "W3DMouse: scales the 3D cursor models only",
    ),
    (
        "StaticGameLOD::MinimumFPS",
        "GameLOD.cpp: benchmark recommendations for the options screen",
    ),
    ("Language::NativeDebugDisplay", "the debug display font"),
    (
        "Animation::NumberImages",
        "Anim2D.cpp: sizes the frame array; every stock animation lists that many Images",
    ),
    ("WebpageURL::URL", "the GameSpy browser only"),
    (
        "WaterSet::*",
        "W3DWater.cpp: with WaterType 0 only DiffuseColor is read; the rest feed the reflection, sea shader and vertex water grid paths",
    ),
    (
        "StaticGameLOD::StreamCount",
        "GameLOD.cpp:514: its use is commented out",
    ),
    (
        "AudioSettings::AudioFootprintInBytes",
        "MilesAudioManager's cache size",
    ),
    ("AudioSettings::Default2DSpeakerType", "Miles device setup"),
    ("AudioSettings::Default3DSpeakerType", "Miles device setup"),
    ("AudioSettings::OutputBits", "Miles device setup"),
    ("AudioSettings::OutputChannels", "Miles device setup"),
    ("AudioSettings::OutputRate", "Miles device setup"),
    ("AudioSettings::Preferred3DHW*", "Miles 3D provider choice"),
    ("AudioSettings::Preferred3DSW", "Miles 3D provider choice"),
    (
        "AudioSettings::UseDigital",
        "Yes in stock: Miles digital output",
    ),
    ("AudioSettings::UseMidi", "No in stock"),
    (
        "GameData::UseTrees",
        "GameLOD.cpp:359 overwrites it from the options' tree setting",
    ),
    (
        "Terrain::BlendEdges",
        "TerrainTypes.cpp: copied for WorldBuilder; maps store each tile's custom edge",
    ),
    (
        "Language::UnicodeFontName",
        "W3DGameFont: a fallback for glyphs the font lacks",
    ),
    (
        "GameData::DrawSkyBox",
        "W3DDisplay.cpp:866 clears it at startup; only the scripts' doSkyBoxSet draws the sky box",
    ),
    (
        "GameData::UseCloudPlane",
        "W3DWater.cpp:1684: the cloud layer draws only in the WaterType 2 sea shader",
    ),
    (
        "Mouse::OrthoCamera",
        "W3DMouse: only for 3D cursor models, which no stock cursor has",
    ),
    (
        "AudioSettings::StreamCount",
        "MilesAudioManager: only the debug audio listing reads getNumStreams",
    ),
    (
        "GameData::MaxLineBuildObjects",
        "InGameUI line placement: no stock command set holds a LINEBUILD wall button",
    ),
    (
        "GameData::NetworkKeepAliveDelay",
        "Network.cpp:356: only logged",
    ),
    ("DynamicGameLOD::DebrisSkipMask", "0 at every stock level"),
];

const FIELD_BACKLOGS: &str = r"
";

/// The depth inventory for the other stock INI definitions: each `<Kind>::<Field>`
/// (nested blocks as `<Kind>::<Block>::<Field>`) that a stock block sets and no port
/// reads, by the `module_field_backlogs` measure, with the number of blocks setting it.
/// Object modules are left to `module_field_backlogs`.
#[test]
fn definition_field_backlogs() {
    let Some(vfs) = vfs() else { return };
    assert_eq!(definition_field_backlog(vfs), &DEFINITION_BACKLOGS[1..]);
}

fn definition_field_backlog(vfs: &rgenerals_assets::vfs::VirtualFileSystem) -> String {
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
                    if !listed(&key) && !read(&e.token) {
                        out.insert(key);
                    }
                }
            }
        }
    }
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
    eprintln!("{actual}");
    actual
}

const DEFINITION_BACKLOGS: &str = r"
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
