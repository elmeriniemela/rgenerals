//! Simulation templates from the stock catalog: Object::Object's behavior array
//! (helpers, then template behaviors) with each module's ported constructor
//! effects on shared state. Original source copyright Electronic Arts; see
//! docs/LICENSE.md and docs/NOTICE.md.
use crate::definitions;
use rgenerals_assets::data::{Catalog, Entry, ThingTemplate as Thing, Value, table};
use rgenerals_assets::{Error, Result};
use rgenerals_sim::objects::{ConstructStep, ModuleData, ModuleSpec, ThingTemplate};
use rgenerals_sim::scheduler::{Phase, SLEEP_FOREVER, SLEEP_NONE};

// BaseType.h `3.14159265359f` rounds to the same f32.
const PI: f32 = std::f32::consts::PI;
const LOGICFRAMES_PER_SECOND: u32 = 30;

fn phase(name: &str) -> Result<Phase> {
    Ok(match name {
        "Initial" => Phase::Initial,
        "Physics" => Phase::Physics,
        "Normal" => Phase::Normal,
        "Final" => Phase::Final,
        _ => return Err(Error(format!("unknown update phase {name}"))),
    })
}
pub(crate) fn last<'a>(fields: &'a [Entry], token: &str) -> Option<&'a Value> {
    fields
        .iter()
        .rev()
        .find(|e| e.token == token)
        .map(|e| &e.value)
}
pub(crate) fn uint(fields: &[Entry], token: &str, default: u32) -> u32 {
    match last(fields, token) {
        Some(Value::UInt(v)) => *v,
        _ => default,
    }
}
pub(crate) fn int(fields: &[Entry], token: &str, default: i32) -> i32 {
    match last(fields, token) {
        Some(Value::Int(v)) => *v,
        _ => default,
    }
}
/// A TheLocomotorSetNames index (LOCOMOTORSET_NORMAL by default).
fn set_index(fields: &[Entry], token: &str) -> u8 {
    match last(fields, token) {
        Some(Value::Index(i)) => *i as u8,
        _ => 0,
    }
}
pub(crate) fn real(fields: &[Entry], token: &str, default: f32) -> f32 {
    last(fields, token).and_then(Value::real).unwrap_or(default)
}
pub(crate) fn boolean(fields: &[Entry], token: &str, default: bool) -> bool {
    match last(fields, token) {
        Some(Value::Bool(v)) => *v,
        _ => default,
    }
}

/// The detached one-shot mode used by stock supply centers. Other modes retain
/// their explicit inert stub, including slave armies, replacement and budding.
fn one_shot_spawn(fields: &[Entry]) -> Option<String> {
    if int(fields, "SpawnNumber", 0) != 1
        || !boolean(fields, "OneShot", false)
        || !boolean(fields, "SlavesHaveFreeWill", false)
        || boolean(fields, "CanReclaimOrphans", false)
        || boolean(fields, "AggregateHealth", false)
        || boolean(fields, "ExitByBudding", false)
        || boolean(fields, "SpawnedRequireSpawner", false)
        || int(fields, "InitialBurst", 0) != 0
        || fields.iter().any(|e| {
            ![
                "SpawnNumber",
                "SpawnReplaceDelay",
                "SpawnTemplateName",
                "OneShot",
                "SlavesHaveFreeWill",
                "CanReclaimOrphans",
                "AggregateHealth",
                "ExitByBudding",
                "SpawnedRequireSpawner",
                "InitialBurst",
            ]
            .contains(&e.token.as_str())
        })
    {
        return None;
    }
    let names: Vec<_> = fields
        .iter()
        .filter(|e| e.token == "SpawnTemplateName")
        .flat_map(|e| match &e.value {
            Value::Strings(v) => v.clone(),
            _ => vec![],
        })
        .collect();
    match names.as_slice() {
        [name] => Some(name.clone()),
        _ => None,
    }
}

/// (idle acquisition, may attack buildings, while stealthed, any bit) of
/// AutoAcquireEnemiesWhenIdle.
fn auto_acquire_idle(fields: &[Entry]) -> (bool, bool, bool, bool, bool) {
    let names = table::names("TheAutoAcquireEnemiesNames").expect("generated auto-acquire names");
    let mut flags = vec![];
    for e in fields
        .iter()
        .filter(|e| e.token == "AutoAcquireEnemiesWhenIdle")
    {
        if let Value::Flags(tokens) = &e.value {
            flags = rgenerals_assets::data::objects::apply_flags(&flags, tokens, names);
        }
    }
    (
        flags.iter().any(|s| s == "YES"),
        flags.iter().any(|s| s == "ATTACK_BUILDINGS"),
        flags.iter().any(|s| s == "STEALTHED"),
        !flags.is_empty(),
        flags.iter().any(|s| s == "NOTWHILEATTACKING"),
    )
}

/// The TurretAIData of an AIUpdate's `Turret` and `AltTurret` blocks (TURRET_MAIN,
/// then TURRET_ALT).
fn turrets(fields: &[Entry]) -> Result<Vec<rgenerals_sim::turret::Data>> {
    let mut out = vec![];
    for token in ["Turret", "AltTurret"] {
        let blocks: Vec<_> = fields.iter().filter(|e| e.token == token).collect();
        match blocks.as_slice() {
            [] => {}
            [turret] => {
                let Value::Block { fields: data, .. } = &turret.value else {
                    return Err(Error(format!("invalid {token} block")));
                };
                let mut turret = turret_data(data)?;
                turret.linked = boolean(fields, "TurretsLinked", false);
                out.push(turret);
            }
            _ => return Err(Error(format!("more than one {token} block"))),
        }
    }
    Ok(out)
}

/// One TurretAIData block (yaw, fire pitch, sweeps and idle scans).
fn turret_data(data: &[Entry]) -> Result<rgenerals_sim::turret::Data> {
    if !definitions::supported_turret_fields(data) {
        return Err(Error("unsupported turret field".into()));
    }
    // TurretAIData::TurretAIData: DEFAULT_TURN_RATE (0.01 radians per frame), a
    // two-second recenter and no controlled slots.
    let turn_rate = real(data, "TurretTurnRate", 0.01);
    let recenter_frames = uint(data, "RecenterTime", 60);
    let slots = match last(data, "ControlledWeaponSlots") {
        Some(Value::Tokens(slots)) => slots.clone(),
        _ => vec![],
    };
    let mut controlled_slots = 0u8;
    for slot in &slots {
        let bit = match slot.as_str() {
            "PRIMARY" => 0,
            "SECONDARY" => 1,
            "TERTIARY" => 2,
            _ => return Err(Error(format!("unknown turret weapon slot {slot}"))),
        };
        controlled_slots |= 1 << bit;
    }
    // A zero rate is a fake turret (the Comanche's) whose owner turns to aim.
    if !turn_rate.is_finite() || turn_rate < 0.0 {
        return Err(Error("invalid turret rate/slots".into()));
    }
    // TurretFireAngleSweep / TurretSweepSpeedModifier per weapon slot (defaults 0, 1).
    let mut sweep = [0.0; 3];
    let mut sweep_speed = [1.0; 3];
    for e in data {
        if let Value::Keyed(slot, v) = &e.value
            && let Ok(slot) = slot.parse::<usize>()
            && slot < 3
        {
            match e.token.as_str() {
                "TurretFireAngleSweep" => sweep[slot] = *v,
                "TurretSweepSpeedModifier" => sweep_speed[slot] = *v,
                _ => {}
            }
        }
    }
    Ok(rgenerals_sim::turret::Data {
        turn_rate,
        sweep,
        sweep_speed,
        natural_angle: real(data, "NaturalTurretAngle", 0.0),
        // TurretAIData defaults: no scan angle, an effectively endless interval.
        min_idle_scan_angle: real(data, "MinIdleScanAngle", 0.0),
        max_idle_scan_angle: real(data, "MaxIdleScanAngle", 0.0),
        min_idle_scan_interval: uint(data, "MinIdleScanInterval", 9_999_999),
        max_idle_scan_interval: uint(data, "MaxIdleScanInterval", 9_999_999),
        recenter_frames,
        controlled_slots,
        fires_while_turning: boolean(data, "FiresWhileTurning", false),
        // TurretAIData: DEFAULT_PITCH_RATE is 0.01 radians per frame; pitch angles
        // default to zero.
        pitch: boolean(data, "AllowsPitch", false).then(|| rgenerals_sim::turret::Pitch {
            pitch_rate: real(data, "TurretPitchRate", 0.01),
            natural_pitch: real(data, "NaturalTurretPitch", 0.0),
            fire_pitch: real(data, "FirePitch", 0.0),
            min_pitch: real(data, "MinPhysicalPitch", 0.0),
            ground_unit_pitch: real(data, "GroundUnitPitch", 0.0),
        }),
        // The AIUpdate's TurretsLinked, set by `turrets`.
        linked: false,
    })
}

/// MissileAIUpdateModuleData without AIUpdate base fields (a missile's AI is only
/// the projectile move subset), plus its locomotor's CloseEnoughDist.
fn missile_ai(
    thing: &Thing,
    catalog: &Catalog,
    fields: &[Entry],
) -> Option<rgenerals_sim::missile::Data> {
    const SUPPORTED: [&str; 17] = [
        "TryToFollowTarget",
        "FuelLifetime",
        "IgnitionDelay",
        "InitialVelocity",
        "DistanceToTravelBeforeTurning",
        "DistanceToTargetBeforeDiving",
        "DistanceToTargetForLock",
        "IgnitionFX",
        "UseWeaponSpeed",
        "DetonateOnNoFuel",
        "DistanceScatterWhenJammed",
        "GarrisonHitKillRequiredKindOf",
        "GarrisonHitKillForbiddenKindOf",
        "GarrisonHitKillCount",
        "GarrisonHitKillFX",
        "DetonateCallsKill",
        "KillSelfDelay",
    ];
    if fields
        .iter()
        .any(|e| !SUPPORTED.contains(&e.token.as_str()))
    {
        return None;
    }
    let loco = thing
        .locomotors
        .iter()
        .find(|s| s.first().is_some_and(|v| v == "SET_NORMAL"))
        .and_then(|s| s.get(1))?;
    let close_enough = catalog
        .definitions("Locomotor", loco)
        .iter()
        .flat_map(|b| b.fields.iter())
        .rev()
        .find(|e| e.token == "CloseEnoughDist")
        .map_or(Some(1.0), |e| e.value.real())?;
    Some(rgenerals_sim::missile::Data {
        try_to_follow_target: boolean(fields, "TryToFollowTarget", true),
        fuel_lifetime: uint(fields, "FuelLifetime", 0),
        ignition_delay: uint(fields, "IgnitionDelay", 0),
        initial_velocity: real(fields, "InitialVelocity", 0.0),
        initial_distance: real(fields, "DistanceToTravelBeforeTurning", 0.0),
        dive_distance: real(fields, "DistanceToTargetBeforeDiving", 0.0),
        lock_distance: real(fields, "DistanceToTargetForLock", 75.0),
        use_weapon_speed: boolean(fields, "UseWeaponSpeed", false),
        detonate_on_no_fuel: boolean(fields, "DetonateOnNoFuel", false),
        detonate_calls_kill: boolean(fields, "DetonateCallsKill", false),
        kill_self_delay: uint(fields, "KillSelfDelay", 3),
        garrison_hit_kill: garrison_hit_kill(fields),
        close_enough,
        jammed_scatter: real(fields, "DistanceScatterWhenJammed", 75.0),
    })
}

/// DumbProjectileBehaviorModuleData for the bounded tank-shell subset.
fn dumb_projectile(fields: &[Entry]) -> Result<rgenerals_sim::projectile::Data> {
    // The garrison hit FX is presentation.
    const SUPPORTED: [&str; 13] = [
        "TumbleRandomly",
        "GarrisonHitKillRequiredKindOf",
        "GarrisonHitKillForbiddenKindOf",
        "GarrisonHitKillCount",
        "GarrisonHitKillFX",
        "MaxLifespan",
        "OrientToFlightPath",
        "FirstHeight",
        "SecondHeight",
        "FirstPercentIndent",
        "SecondPercentIndent",
        "FlightPathAdjustDistPerSecond",
        "DetonateCallsKill",
    ];
    if let Some(e) = fields
        .iter()
        .find(|e| !SUPPORTED.contains(&e.token.as_str()))
    {
        return Err(Error(format!(
            "unsupported DumbProjectileBehavior field {}",
            e.token
        )));
    }
    Ok(rgenerals_sim::projectile::Data {
        max_lifespan: uint(
            fields,
            "MaxLifespan",
            rgenerals_sim::projectile::DEFAULT_MAX_LIFESPAN,
        ),
        detonate_calls_kill: boolean(fields, "DetonateCallsKill", false),
        orient_to_flight_path: boolean(fields, "OrientToFlightPath", true),
        tumble_randomly: boolean(fields, "TumbleRandomly", false),
        first_height: real(fields, "FirstHeight", 0.0),
        second_height: real(fields, "SecondHeight", 0.0),
        first_percent_indent: real(fields, "FirstPercentIndent", 0.0),
        second_percent_indent: real(fields, "SecondPercentIndent", 0.0),
        adjust_per_frame: real(fields, "FlightPathAdjustDistPerSecond", 0.0),
        garrison_hit_kill: garrison_hit_kill(fields),
    })
}

/// The projectile's `GarrisonHitKill*` fields (none without a count).
fn garrison_hit_kill(fields: &[Entry]) -> Option<rgenerals_sim::projectile::GarrisonHitKill> {
    let kinds = table::bit_names("KindOfMaskType::parseFromINI").unwrap_or(&[]);
    let count = uint(fields, "GarrisonHitKillCount", 0);
    (count > 0).then(|| rgenerals_sim::projectile::GarrisonHitKill {
        fx: last(fields, "GarrisonHitKillFX")
            .and_then(Value::str)
            .filter(|s| !s.eq_ignore_ascii_case("None"))
            .map(str::to_owned),
        count,
        required: flags(fields, "GarrisonHitKillRequiredKindOf", kinds, &[]),
        forbidden: flags(fields, "GarrisonHitKillForbiddenKindOf", kinds, &[]),
    })
}

/// An ObjectStatusMaskType field.
fn status_flags(fields: &[Entry], token: &str) -> Vec<String> {
    let names = table::bit_names("ObjectStatusMaskType::parseFromINI").unwrap_or(&[]);
    flags(fields, token, names, &[])
}
pub(crate) fn flags(
    fields: &[Entry],
    token: &str,
    names: &[&str],
    default: &[&str],
) -> Vec<String> {
    let mut flags: Vec<String> = default.iter().map(|s| (*s).into()).collect();
    for e in fields.iter().filter(|e| e.token == token) {
        if let Value::Flags(t) | Value::Tokens(t) = &e.value {
            flags = rgenerals_assets::data::objects::apply_flags(&flags, t, names);
        }
    }
    flags
}
// INI::parseDeathTypeFlags / parseVeterancyLevelFlags / parseDamageTypeFlags differ
// from BitFlags: every line starts with ALL; NONE does not terminate the following
// edits.
fn death_flags(fields: &[Entry], token: &str, names: &[&str]) -> Result<Vec<String>> {
    let mut bits = vec![true; names.len()];
    for e in fields.iter().filter(|e| e.token == token) {
        bits.fill(true);
        if let Value::Tokens(tokens) | Value::Flags(tokens) = &e.value {
            for t in tokens {
                if t.eq_ignore_ascii_case("ALL") {
                    bits.fill(true);
                } else if t.eq_ignore_ascii_case("NONE") {
                    bits.fill(false);
                } else if let Some(name) = t.strip_prefix('+').or_else(|| t.strip_prefix('-')) {
                    let i = names
                        .iter()
                        .position(|n| n.eq_ignore_ascii_case(name))
                        .ok_or_else(|| Error(format!("unknown {token}: {t}")))?;
                    bits[i] = t.starts_with('+');
                } else {
                    return Err(Error(format!("unknown {token}: {t}")));
                }
            }
        }
    }
    Ok(names
        .iter()
        .zip(bits)
        .filter(|(_, b)| *b)
        .map(|(n, _)| (*n).into())
        .collect())
}
fn die_mux(fields: &[Entry]) -> Result<rgenerals_sim::objects::death::DieMux> {
    use rgenerals_sim::objects::death::DieMux;
    let statuses = table::bit_names("ObjectStatusMaskType::parseFromINI").unwrap_or(&[]);
    Ok(DieMux {
        death_types: death_flags(fields, "DeathTypes", table::names("TheDeathNames").unwrap())?,
        veterancy_levels: death_flags(
            fields,
            "VeterancyLevels",
            table::names("TheVeterancyNames").unwrap(),
        )?,
        exempt_status: flags(fields, "ExemptStatus", statuses, &[]),
        required_status: flags(fields, "RequiredStatus", statuses, &[]),
    })
}
/// `parseUpgradePair`: each `UpgradedBoost = UpgradeType:<name> Boost:<amount>`.
fn upgrade_pairs(fields: &[Entry]) -> Result<Vec<(String, i32)>> {
    let mut pairs = vec![];
    for e in fields.iter().filter(|e| e.token == "UpgradedBoost") {
        let Value::Tokens(tokens) = &e.value else {
            continue;
        };
        let parts: Vec<&str> = tokens
            .iter()
            .flat_map(|t| t.split(':'))
            .filter(|t| !t.is_empty())
            .collect();
        let invalid = || Error(format!("UpgradedBoost {tokens:?} is not an upgrade pair"));
        let [kind, name, boost, amount] = parts[..] else {
            return Err(invalid());
        };
        if !kind.eq_ignore_ascii_case("UpgradeType") || !boost.eq_ignore_ascii_case("Boost") {
            return Err(invalid());
        }
        pairs.push((name.to_owned(), amount.parse().map_err(|_| invalid())?));
    }
    Ok(pairs)
}
/// OCLUpdate's `parseFactionObjectCreationList` entries: `Faction:<side> OCL:<list>`.
fn faction_ocls(fields: &[Entry]) -> Vec<(String, String)> {
    fields
        .iter()
        .filter(|e| e.token == "FactionOCL")
        .filter_map(|e| match &e.value {
            Value::Tokens(t) => {
                let parts: Vec<&str> = t.iter().flat_map(|t| t.split(':')).collect();
                match parts[..] {
                    [f, side, o, ocl]
                        if f.eq_ignore_ascii_case("Faction") && o.eq_ignore_ascii_case("OCL") =>
                    {
                        Some((side.to_owned(), ocl.to_owned()))
                    }
                    _ => None,
                }
            }
            _ => None,
        })
        .collect()
}
/// BridgeBehaviorModuleData and the template's Roads.ini `Bridge` entry
/// (`TheTerrainRoads->findBridge` by the template name).
fn bridge_behavior(
    catalog: &Catalog,
    thing: &Thing,
    fields: &[Entry],
) -> rgenerals_sim::objects::landmark::Data {
    let timed = |token: &str, label: &str| {
        fields
            .iter()
            .filter(|e| e.token == token)
            .filter_map(|e| match &e.value {
                Value::Tokens(t) => {
                    let parts: Vec<&str> = t
                        .iter()
                        .flat_map(|t| t.split(':'))
                        .filter(|p| !p.is_empty())
                        .collect();
                    let value = |key: &str| {
                        parts
                            .iter()
                            .position(|p| p.eq_ignore_ascii_case(key))
                            .and_then(|k| parts.get(k + 1).copied())
                    };
                    Some(rgenerals_sim::objects::landmark::Timed {
                        name: value(label)?.to_owned(),
                        delay: rgenerals_compat::numeric::milliseconds_to_frames(
                            value("Delay")?.parse().ok()?,
                        ),
                        bone: value("Bone").unwrap_or_default().to_owned(),
                        offset: None,
                    })
                }
                _ => None,
            })
            .collect()
    };
    let roads = catalog.definitions("Bridge", &thing.name).pop();
    let towers = roads.map_or(vec![], |b| {
        [
            "TowerObjectNameFromLeft",
            "TowerObjectNameFromRight",
            "TowerObjectNameToLeft",
            "TowerObjectNameToRight",
        ]
        .iter()
        .map(|t| field_text(&b.fields, t).unwrap_or_default())
        .collect()
    });
    rgenerals_sim::objects::landmark::Data {
        roads: roads.is_some(),
        towers,
        die_fx: timed("BridgeDieFX", "FX"),
        die_ocl: timed("BridgeDieOCL", "OCL"),
        effects_height: roads.map_or(0.0, |b| real(&b.fields, "TransitionEffectsHeight", 0.0)),
    }
}
/// `INI::parseRGBColor`: the last value of `token` scaled to 0..=1.
fn rgb(fields: &[Entry], token: &str, default: [f32; 3]) -> [f32; 3] {
    match last(fields, token) {
        Some(Value::Ints(c)) if c.len() == 3 => std::array::from_fn(|i| c[i] as f32 / 255.0),
        _ => default,
    }
}
/// The last value of `token` as one name.
fn field_text(fields: &[Entry], token: &str) -> Option<String> {
    match last(fields, token) {
        Some(Value::Str(s)) => Some(s.clone()),
        Some(Value::Tokens(t)) | Some(Value::Strings(t)) => t.first().cloned(),
        _ => None,
    }
}
/// `UpgradeMuxData` of an upgrade module.
fn upgrade_trigger(fields: &[Entry]) -> rgenerals_sim::upgrade::Trigger {
    let names = |token: &str| -> Vec<String> {
        fields
            .iter()
            .filter(|e| e.token == token)
            .flat_map(|e| match &e.value {
                Value::Strings(v) | Value::Tokens(v) => v.clone(),
                Value::Str(s) => vec![s.clone()],
                _ => vec![],
            })
            .collect()
    };
    rgenerals_sim::upgrade::Trigger {
        triggered_by: names("TriggeredBy"),
        conflicts_with: names("ConflictsWith"),
        removes: names("RemovesUpgrades"),
        requires_all: boolean(fields, "RequiresAllTriggers", false),
    }
}
/// The `CrateData` templates a CreateCrateDie names (unknown names are skipped).
fn crate_templates(
    catalog: &Catalog,
    fields: &[Entry],
) -> Vec<rgenerals_sim::objects::death::Crate> {
    fields
        .iter()
        .filter(|e| e.token == "CrateData")
        .filter_map(|e| match &e.value {
            Value::Tokens(t) => t.first(),
            Value::Str(s) => Some(s),
            _ => None,
        })
        .filter_map(|name| catalog.definitions("CrateData", name).pop())
        .map(|block| {
            let f = &block.fields;
            rgenerals_sim::objects::death::Crate {
                chance: real(f, "CreationChance", 0.0),
                veterancy: match last(f, "VeterancyLevel") {
                    Some(Value::Index(i)) => Some(*i as u8),
                    _ => None,
                },
                killed_by: flags(
                    f,
                    "KilledByType",
                    table::bit_names("KindOfMaskType::parseFromINI").unwrap_or(&[]),
                    &[],
                ),
                killer_science: field_text(f, "KillerScience"),
                objects: f
                    .iter()
                    .filter(|e| e.token == "CrateObject")
                    .filter_map(|e| match &e.value {
                        Value::Tokens(t) if t.len() == 2 => {
                            Some((t[0].clone(), t[1].parse().unwrap_or(0.0)))
                        }
                        _ => None,
                    })
                    .collect(),
                owned_by_maker: boolean(f, "OwnedByMaker", false),
            }
        })
        .collect()
}
fn phase_lists<const N: usize>(
    fields: &[Entry],
    token: &str,
    phases: [&str; N],
) -> [Vec<String>; N] {
    let mut lists: [Vec<String>; N] = std::array::from_fn(|_| vec![]);
    for e in fields.iter().filter(|e| e.token == token) {
        if let Value::Tokens(tokens) = &e.value
            && let Some(phase) = tokens
                .first()
                .and_then(|p| phases.iter().position(|n| n == p))
        {
            lists[phase].extend(tokens[1..].iter().cloned());
        }
    }
    lists
}
fn slow_death(fields: &[Entry]) -> Result<rgenerals_sim::objects::death::SlowDeath> {
    use rgenerals_sim::objects::death::SlowDeath;
    let mut fx: [Vec<String>; 3] = Default::default();
    for e in fields.iter().filter(|e| e.token == "FX") {
        if let Value::Tokens(t) = &e.value
            && let Some(phase) = t.first().and_then(|p| {
                ["INITIAL", "MIDPOINT", "FINAL"]
                    .iter()
                    .position(|n| *n == p)
            })
        {
            fx[phase].extend(t[1..].iter().cloned());
        }
    }
    let mut ocl: [Vec<String>; 3] = Default::default();
    for e in fields.iter().filter(|e| e.token == "OCL") {
        if let Value::Tokens(t) = &e.value
            && let Some(phase) = t.first().and_then(|p| {
                ["INITIAL", "MIDPOINT", "FINAL"]
                    .iter()
                    .position(|n| *n == p)
            })
        {
            ocl[phase].extend(t[1..].iter().cloned());
        }
    }
    let mut weapons: [Vec<String>; 3] = Default::default();
    for e in fields.iter().filter(|e| e.token == "Weapon") {
        if let Value::Tokens(t) = &e.value
            && let Some(phase) = t.first().and_then(|p| {
                ["INITIAL", "MIDPOINT", "FINAL"]
                    .iter()
                    .position(|n| *n == p)
            })
        {
            weapons[phase].extend(t[1..].iter().cloned());
        }
    }
    Ok(SlowDeath {
        mux: die_mux(fields)?,
        ocl,
        weapons,
        sink_rate: real(fields, "SinkRate", 0.0),
        sink_delay: uint(fields, "SinkDelay", 0),
        sink_variance: uint(fields, "SinkDelayVariance", 0),
        destruction_delay: uint(fields, "DestructionDelay", 0),
        destruction_variance: uint(fields, "DestructionDelayVariance", 0),
        probability: int(fields, "ProbabilityModifier", 10),
        overkill_bonus: real(fields, "ModifierBonusPerOverkillPercent", 0.0),
        fx,
        jet: None,
        fling: (real(fields, "FlingForce", 0.0) > 0.0).then(|| {
            [
                real(fields, "FlingForce", 0.0),
                real(fields, "FlingForceVariance", 0.0),
                real(fields, "FlingPitch", 0.0),
                real(fields, "FlingPitchVariance", 0.0),
            ]
        }),
        heli: None,
        neutron: vec![],
        neutron_scorch: 0.0,
        bus: None,
    })
}

/// Global data the constructors read (GameData / AIData, last definition wins).
pub struct Globals {
    base_regen_health_percent_per_second: f32,
    base_regen_delay: u32,
    /// GameData MaxTunnelCapacity.
    max_tunnel_capacity: i32,
    enable_repulsors: bool,
    /// AIData ForceIdleMSEC in frames (TAiData default 1).
    force_idle_frames: u32,
    guard_outer_human: f32,
    guard_inner_human: f32,
    guard_outer_ai: f32,
    /// AIData AIDozerBoredRadiusModifier.
    ai_dozer_bored_radius_modifier: f32,
    guard_inner_ai: f32,
    alert_range_modifier: f32,
    aggressive_range_modifier: f32,
    guard_scan_rate: u32,
    guard_return_scan_rate: u32,
    guard_chase_frames: u32,
    pub partition_cell_size: f32,
    pub gravity: f32,
    /// GameData GroundStiffness (GlobalData default 0.5).
    pub ground_stiffness: f32,
    /// GameData ValuePerSupplyBox (GlobalData default 100).
    pub supply_box_value: u32,
    /// AIData AttackUsesLineOfSight (TAiData default true).
    pub attack_uses_line_of_sight: bool,
    pub group: rgenerals_sim::objects::GroupConfig,
    pub collide: rgenerals_sim::objects::CollideConfig,
    pub ai_config: rgenerals_sim::objects::AiConfig,
    /// GameData UnitDamagedThreshold / UnitReallyDamagedThreshold.
    pub damage_thresholds: [f32; 2],
    /// GameData MovementPenaltyDamageState (GlobalData default REALLYDAMAGED).
    pub movement_penalty: rgenerals_sim::objects::body::BodyDamage,
    /// GameData StandardMinefieldDistance / StandardMinefieldDensity.
    minefield_distance: f32,
    minefield_density: f32,
    /// AIData WallHeight (Pathfinder::m_wallHeight).
    pub wall_height: f32,
}
impl Globals {
    pub fn new(catalog: &Catalog) -> Self {
        let all = |kind: &str| -> Vec<Entry> {
            catalog
                .of_kind(kind)
                .flat_map(|b| b.fields.iter().cloned())
                .collect()
        };
        let game = all("GameData");
        let ai = all("AIData");
        Self {
            base_regen_health_percent_per_second: real(
                &game,
                "BaseRegenHealthPercentPerSecond",
                0.0,
            ),
            base_regen_delay: uint(&game, "BaseRegenDelay", 0),
            max_tunnel_capacity: int(&game, "MaxTunnelCapacity", 0),
            enable_repulsors: boolean(&ai, "EnableRepulsors", false),
            force_idle_frames: uint(&ai, "ForceIdleMSEC", 1),
            guard_outer_human: real(&ai, "GuardOuterModifierHuman", 0.0),
            guard_inner_human: real(&ai, "GuardInnerModifierHuman", 0.0),
            guard_outer_ai: real(&ai, "GuardOuterModifierAI", 0.0),
            ai_dozer_bored_radius_modifier: real(&ai, "AIDozerBoredRadiusModifier", 0.0),
            guard_inner_ai: real(&ai, "GuardInnerModifierAI", 0.0),
            alert_range_modifier: real(&ai, "AlertRangeModifier", 0.0),
            aggressive_range_modifier: real(&ai, "AggressiveRangeModifier", 0.0),
            guard_scan_rate: uint(&ai, "GuardEnemyScanRate", 0),
            guard_return_scan_rate: uint(&ai, "GuardEnemyReturnScanRate", 0),
            guard_chase_frames: uint(&ai, "GuardChaseUnitsDuration", 0),
            partition_cell_size: real(&game, "PartitionCellSize", 0.0),
            gravity: real(&game, "Gravity", -1.0),
            damage_thresholds: [
                real(&game, "UnitDamagedThreshold", 0.7),
                real(&game, "UnitReallyDamagedThreshold", 0.35),
            ],
            movement_penalty: {
                use rgenerals_sim::objects::body::BodyDamage as B;
                match last(&game, "MovementPenaltyDamageState") {
                    Some(Value::Index(i)) => {
                        [B::Pristine, B::Damaged, B::ReallyDamaged, B::Rubble][(*i as usize).min(3)]
                    }
                    _ => B::ReallyDamaged,
                }
            },
            ground_stiffness: real(&game, "GroundStiffness", 0.5),
            minefield_distance: real(&game, "StandardMinefieldDistance", 40.0),
            minefield_density: real(&game, "StandardMinefieldDensity", 0.01),
            supply_box_value: int(&game, "ValuePerSupplyBox", 100) as u32,
            attack_uses_line_of_sight: boolean(&ai, "AttackUsesLineOfSight", true),
            wall_height: real(&ai, "WallHeight", 0.0),
            group: rgenerals_sim::objects::GroupConfig {
                min_infantry: int(&ai, "MinInfantryForGroup", 3),
                min_vehicles: int(&ai, "MinVehiclesForGroup", 4),
                min_distance: real(&ai, "MinDistanceForGroup", 100.0),
                distance_requires_group: real(&ai, "DistanceRequiresGroup", 0.0),
                click_to_gather: real(&game, "GroupMoveClickToGatherAreaFactor", 1.0),
                skirmish_fudge: real(&ai, "SkirmishGroupFudgeDistance", 0.0),
            },
            collide: rgenerals_sim::objects::CollideConfig {
                structure_stiffness: real(&game, "StructureStiffness", 0.5),
                structure_rubble_height: real(&game, "DefaultStructureRubbleHeight", 1.0),
            },
            ai_config: rgenerals_sim::objects::AiConfig {
                max_distance: real(&ai, "MaxRetaliationDistance", 210.0),
                friends_radius: real(&ai, "RetaliationFriendsRadius", 120.0),
                ignore_insignificant_buildings: boolean(
                    &ai,
                    "AttackIgnoreInsignificantBuildings",
                    false,
                ),
                repulsed_distance: real(&ai, "RepulsedDistance", 0.0),
                crushes_infantry: boolean(&ai, "AICrushesInfantry", true),
            },
        }
    }
}

/// Literal constructor effects of `class` (setWakeFrame / random draws).
fn constructor(
    class: &str,
    in_phase: Phase,
    f: &[Entry],
    thing: &Thing,
    globals: &Globals,
) -> Result<Vec<ConstructStep>> {
    use ConstructStep::*;
    let wake = |delay: u32| {
        vec![Wake {
            phase: in_phase,
            delay,
        }]
    };
    let random_wake = |lo: u32, hi: u32, at_least_one: bool| WakeRandom {
        phase: in_phase,
        lo: lo as i32,
        hi: hi as i32,
        at_least_one,
    };
    Ok(match class {
        "AIUpdateInterface"
        | "PhysicsBehavior"
        | "RailroadBehavior"
        | "GrantStealthBehavior"
        | "CountermeasuresBehavior"
        | "PropagandaTowerBehavior"
        | "BunkerBusterBehavior"
        | "ParkingPlaceBehavior"
        | "FlightDeckBehavior"
        | "TechBuildingBehavior"
        | "MinefieldBehavior"
        | "SmartBombTargetHomingUpdate"
        | "WeaponBonusUpdate"
        | "CleanupHazardUpdate"
        | "PointDefenseLaserUpdate"
        | "PilotFindVehicleUpdate"
        | "AutoDepositUpdate" => wake(SLEEP_NONE),
        "NeutronBlastBehavior"
        | "OverchargeBehavior"
        | "PoisonedBehavior"
        | "SupplyWarehouseCripplingBehavior"
        | "ToppleUpdate"
        | "RadiusDecalUpdate"
        | "FireSpreadUpdate"
        | "FlammableUpdate"
        | "CommandButtonHuntUpdate"
        | "DefaultProductionExitUpdate"
        | "QueueProductionExitUpdate"
        | "SpawnPointProductionExitUpdate"
        | "SpyVisionUpdate"
        | "SpecialAbilityUpdate"
        | "SupplyCenterProductionExitUpdate"
        | "StickyBombUpdate"
        | "StructureToppleUpdate"
        | "StructureCollapseUpdate"
        | "PowerPlantUpdate" => wake(SLEEP_FOREVER),
        "SlowDeathBehavior" | "BattleBusSlowDeathBehavior" => {
            if int(f, "ProbabilityModifier", 10) < 1 {
                return Err(Error("ProbabilityModifier must be >= 1".into()));
            }
            wake(SLEEP_FOREVER)
        }
        "AutoHealBehavior" => {
            if boolean(f, "StartsActive", false) {
                vec![random_wake(1, uint(f, "HealingDelay", u32::MAX), false)]
            } else {
                wake(SLEEP_FOREVER)
            }
        }
        "BaseRegenerateUpdate" => wake(if globals.base_regen_health_percent_per_second == 0.0 {
            SLEEP_FOREVER
        } else {
            SLEEP_NONE
        }),
        "StealthDetectorUpdate" => {
            if boolean(f, "InitiallyDisabled", false) {
                wake(SLEEP_FOREVER)
            } else {
                vec![random_wake(1, uint(f, "DetectionRate", 1), false)]
            }
        }
        "StealthUpdate" => vec![
            ClientReal { lo: 0.0, hi: PI },
            Wake {
                phase: in_phase,
                delay: if boolean(f, "GrantedBySpecialPower", false) {
                    SLEEP_FOREVER
                } else {
                    SLEEP_NONE
                },
            },
        ],
        // calcSleepDelay; LifetimeUpdate's hulk override defaults to -1 (unused).
        "DeletionUpdate" | "LifetimeUpdate" => {
            vec![random_wake(
                uint(f, "MinLifetime", 0),
                uint(f, "MaxLifetime", 0),
                true,
            )]
        }
        "HordeUpdate" => vec![random_wake(
            1,
            uint(f, "UpdateRate", LOGICFRAMES_PER_SECOND),
            false,
        )],
        "EnemyNearUpdate" | "CheckpointUpdate" => vec![LogicInt {
            lo: 0,
            hi: uint(f, "ScanDelayTime", LOGICFRAMES_PER_SECOND) as i32,
        }],
        "EMPUpdate" => vec![
            LogicReal {
                lo: real(f, "TargetScaleMin", 1.0),
                hi: real(f, "TargetScaleMax", 1.0),
            },
            LogicReal { lo: -PI, hi: PI },
        ],
        "ParachuteContain" => {
            let pitch = real(f, "PitchRateMax", 0.0);
            let roll = real(f, "RollRateMax", 0.0);
            vec![
                LogicReal {
                    lo: -pitch,
                    hi: pitch,
                },
                LogicReal {
                    lo: -roll,
                    hi: roll,
                },
            ]
        }
        "MobMemberSlavedUpdate" => vec![
            LogicInt { lo: 0, hi: 20 },
            LogicReal { lo: 0.2, hi: 0.4 },
            LogicReal { lo: 0.2, hi: 0.4 },
            LogicReal { lo: 0.2, hi: 0.4 },
        ],
        _ => {
            return Err(Error(format!(
                "{}: constructor effects of {class} are not ported",
                thing.name
            )));
        }
    })
}

/// Object::Object helper modules, in creation order. Each helper's ObjectHelper
/// base constructor wakes FOREVER while getUpdatePhase() still resolves to NORMAL.
fn helpers(thing: &Thing, catalog: &Catalog, globals: &Globals) -> Vec<ModuleSpec> {
    use ConstructStep::Wake;
    let helper = |name: &str, tag: &str, final_phase: Phase, derived: Option<(Phase, u32)>| {
        let mut construct = vec![Wake {
            phase: Phase::Normal,
            delay: SLEEP_FOREVER,
        }];
        construct.extend(derived.map(|(phase, delay)| Wake { phase, delay }));
        ModuleSpec {
            data: match name {
                "FiringTracker" => ModuleData::FiringTracker { tag: tag.into() },
                "StatusDamageHelper" => ModuleData::StatusDamageHelper { tag: tag.into() },
                "TempWeaponBonusHelper" => ModuleData::TempWeaponBonus { tag: tag.into() },
                "ObjectRepulsorHelper" => ModuleData::RepulsorHelper {
                    tag: tag.into(),
                    vision: thing
                        .field("VisionRange")
                        .and_then(Value::real)
                        .unwrap_or(0.0),
                },
                // Drawable model conditions only: adjustModelConditionForWeaponStatus
                // and clearSpecialModelConditionStates (SPECIAL_CHEERING).
                "ObjectWeaponStatusHelper" | "ObjectSMCHelper" => ModuleData::ClientOnly {
                    tag: tag.into(),
                    name: name.into(),
                },
                // Subdual healing runs from the world's healing list (ActiveBody);
                // the defection timer is the object's `defector_until`, which
                // `Object::defect`, `goInvulnerable` and the world's defector update
                // (its end-frame flash and ding) keep.
                "SubdualDamageHelper" | "ObjectDefectionHelper" => ModuleData::Delegated {
                    tag: tag.into(),
                    name: name.into(),
                    role: rgenerals_sim::objects::Delegate::Data,
                },
                _ => ModuleData::Stub {
                    tag: tag.into(),
                    name: name.into(),
                },
            },
            interfaces: rgenerals_sim::objects::MODULEINTERFACE_UPDATE,
            phase: final_phase,
            construct,
            created: vec![],
            helper: true,
        }
    };
    let n = Phase::Normal;
    let mut out = vec![helper("ObjectSMCHelper", "ModuleTag_SMCHelper", n, None)];
    if !thing
        .behaviors
        .iter()
        .any(|m| m.module.name == "InactiveBody")
    {
        out.push(helper(
            "StatusDamageHelper",
            "ModuleTag_StatusDamageHelper",
            n,
            Some((n, SLEEP_FOREVER)),
        ));
        out.push(helper(
            "SubdualDamageHelper",
            "ModuleTag_SubdualDamageHelper",
            n,
            Some((n, SLEEP_FOREVER)),
        ));
    }
    if globals.enable_repulsors && thing.is_kind_of("CAN_BE_REPULSED") {
        out.push(helper(
            "ObjectRepulsorHelper",
            "ModuleTag_RepulsorHelper",
            n,
            None,
        ));
    }
    if !thing.is_kind_of("SHRUBBERY") {
        out.push(helper(
            "ObjectDefectionHelper",
            "ModuleTag_DefectionHelper",
            n,
            None,
        ));
    }
    // canPossiblyHaveAnyWeapon: a weapon slot names an existing weapon template.
    let any_weapon = thing.weapon_sets.iter().flatten().any(|e| {
        matches!(&e.value, Value::Slot(_, name) if !catalog.definitions("Weapon", name).is_empty())
    });
    if any_weapon {
        let f = Phase::Final;
        out.push(helper(
            "ObjectWeaponStatusHelper",
            "ModuleTag_WeaponStatusHelper",
            f,
            Some((f, SLEEP_NONE)),
        ));
        out.push(helper(
            "FiringTracker",
            "ModuleTag_FiringTrackerHelper",
            f,
            Some((f, SLEEP_FOREVER)),
        ));
        out.push(helper(
            "TempWeaponBonusHelper",
            "ModuleTag_TempWeaponBonusHelper",
            n,
            Some((n, SLEEP_FOREVER)),
        ));
    }
    out
}

/// Modules a world system ports from the template's data rather than through the
/// module itself: special powers (`special_power_spec`), production exits
/// (`production_spec`), supply registration (the dock hub), bomb height death and
/// crushing.
const DELEGATED: &[&str] = &[
    "OCLSpecialPower",
    "CleanupAreaPower",
    "SpyVisionSpecialPower",
    "FireWeaponPower",
    "CashHackSpecialPower",
    "CashBountyPower",
    "BaikonurLaunchPower",
    "SpecialAbility",
    "SpecialPowerCreate",
    "DefaultProductionExitUpdate",
    "QueueProductionExitUpdate",
    "SupplyCenterProductionExitUpdate",
    "SpawnPointProductionExitUpdate",
    "SupplyWarehouseCreate",
    "SupplyCenterCreate",
    "SquishCollide",
];

/// Modules whose original effects are drawable model conditions only:
/// RADAR_EXTENDING/RADAR_UPGRADED (`RadarUpdate`, run from the RadarUpgrade effect)
/// and PREORDER (`PreorderCreate`),
/// plus `RadiusDecalUpdate`, which only holds an OCL delivery's target decal.
const CLIENT_ONLY: &[&str] = &["RadarUpdate", "PreorderCreate", "RadiusDecalUpdate"];

/// The simulation template for one catalog thing template.
/// doLocomotor's result for a unit holding position (no locomotor goal, not blocked):
/// FOREVER when immobile or when the current locomotor needs no constant calling.
/// handleBehaviorZ (which can force constant calling) needs physics: not ported.
/// AIUpdateInterface and its ported subclasses (`jet`: a helipad JetAIUpdate).
fn ai_update(
    m: &rgenerals_assets::data::objects::ModuleInfo,
    fields: &[Entry],
    thing: &Thing,
    catalog: &Catalog,
    globals: &Globals,
    jet: bool,
) -> Result<ModuleData> {
    let vision = thing
        .field("VisionRange")
        .and_then(Value::real)
        .unwrap_or(0.0);
    Ok(ModuleData::AiUpdate {
        tag: m.module.tag.clone(),
        dozer_bored_frames: matches!(m.module.name.as_str(), "DozerAIUpdate" | "WorkerAIUpdate")
            .then(|| real(fields, "BoredTime", 0.0)),
        dozer: matches!(m.module.name.as_str(), "DozerAIUpdate" | "WorkerAIUpdate").then(|| {
            rgenerals_sim::objects::DozerData {
                repair_health_percent_per_second: real(fields, "RepairHealthPercentPerSecond", 0.0),
                bored_range: real(fields, "BoredRange", 0.0),
                ai_bored_range: real(fields, "BoredRange", 0.0)
                    * if m.module.name == "DozerAIUpdate" {
                        globals.ai_dozer_bored_radius_modifier
                    } else {
                        1.0
                    },
            }
        }),
        forbid_player_commands: boolean(fields, "ForbidPlayerCommands", false),
        locomotor_sleep: locomotor_sleep(thing, catalog),
        force_idle_frames: globals.force_idle_frames,
        mood: Some(rgenerals_sim::ai::Mood {
            idle: auto_acquire_idle(fields).0,
            attack_buildings: auto_acquire_idle(fields).1,
            // canAutoAcquireWhileStealthed: AutoAcquireEnemiesWhenIdle Stealthed, or the
            // object's StealthUpdate is GrantedBySpecialPower (DefaultThingTemplate's
            // inherited one is, so units stealthed by a GPS Scrambler keep acquiring).
            stealthed: auto_acquire_idle(fields).2
                || thing.behaviors.iter().any(|b| {
                    b.module.name == "StealthUpdate"
                        && boolean(&b.module.fields, "GrantedBySpecialPower", false)
                }),
            auto_acquire: auto_acquire_idle(fields).3,
            not_while_attacking: auto_acquire_idle(fields).4,
            check_rate: uint(fields, "MoodAttackCheckRate", 60),
            vision_range: vision * globals.guard_outer_human,
            ai_vision_range: vision * globals.guard_outer_ai,
            alert: globals.alert_range_modifier,
            aggressive: globals.aggressive_range_modifier,
            guard: rgenerals_sim::ai::GuardData {
                inner_range: vision * globals.guard_inner_human,
                ai_inner_range: vision * globals.guard_inner_ai,
                scan_rate: globals.guard_scan_rate,
                return_scan_rate: globals.guard_return_scan_rate,
                chase_frames: globals.guard_chase_frames,
            },
        }),
        chinook: (m.module.name == "ChinookAIUpdate").then(|| rgenerals_sim::ai::chinook::Data {
            num_ropes: uint(fields, "NumRopes", 4),
            delay_min: uint(fields, "PerRopeDelayMin", i32::MAX as u32),
            delay_max: uint(fields, "PerRopeDelayMax", i32::MAX as u32),
            min_drop_height: real(fields, "MinDropHeight", 30.0),
            wait_for_ropes: boolean(fields, "WaitForRopesToDrop", true),
            rope_drop_speed: real(fields, "RopeDropSpeed", 1e10),
            rope_final_height: real(fields, "RopeFinalHeight", 0.0),
            rappel_speed: real(fields, "RappelSpeed", globals.gravity.abs() * 30.0 * 0.5),
            rope_width: real(fields, "RopeWidth", 0.5),
            rope_color: match last(fields, "RopeColor") {
                Some(Value::Ints(c)) if c.len() == 3 => [0, 1, 2].map(|i| c[i] as f32 / 255.0),
                _ => [0.9, 0.8, 0.7],
            },
            rope_wobble: [
                real(fields, "RopeWobbleLen", 10.0),
                real(fields, "RopeWobbleAmplitude", 1.0),
                real(fields, "RopeWobbleRate", 0.1),
            ],
            bones: vec![],
        }),
        jet: jet.then(|| rgenerals_sim::objects::JetData {
            needs_runway: boolean(fields, "NeedsRunway", true),
            keeps_parking_space: boolean(fields, "KeepsParkingSpaceWhenAirborne", true),
            parking_offset: real(fields, "ParkingOffset", 0.0),
            takeoff_pause: uint(fields, "TakeoffPause", 0),
            takeoff_dist_for_max_lift: real(fields, "TakeoffDistForMaxLift", 0.0),
            min_height: real(fields, "MinHeight", 0.0),
            out_of_ammo_damage_per_second: real(fields, "OutOfAmmoDamagePerSecond", 0.0),
            return_to_base_idle: uint(fields, "ReturnToBaseIdleTime", 0),
            attacking_set: set_index(fields, "AttackLocomotorType"),
            returning_set: set_index(fields, "ReturnForAmmoLocomotorType"),
            attack_loco_persist: uint(fields, "AttackLocomotorPersistTime", 0),
            attackers_miss_persist: uint(fields, "AttackersMissPersistTime", 0),
            sneaky_offset: real(fields, "SneakyOffsetWhenAttacking", 0.0),
        }),
        deploy: (m.module.name == "DeployStyleAIUpdate").then(|| {
            rgenerals_sim::objects::deploy::DeployData {
                unpack: uint(fields, "UnpackTime", 0),
                pack: uint(fields, "PackTime", 0),
                turrets_only_when_deployed: boolean(
                    fields,
                    "TurretsFunctionOnlyWhenDeployed",
                    false,
                ),
                turrets_must_center: boolean(fields, "TurretsMustCenterBeforePacking", false),
                manual: boolean(fields, "ManualDeployAnimations", false),
            }
        }),
        assault: (m.module.name == "AssaultTransportAIUpdate")
            .then(|| real(fields, "MembersGetHealedAtLifeRatio", 0.0)),
        wander: m.module.name == "WanderAIUpdate",
        deliver: m.module.name == "DeliverPayloadAIUpdate",
        script_delivery: (m.module.name == "DeliverPayloadAIUpdate")
            .then(|| Box::new(crate::ocl::module_delivery(fields))),
        railed: (m.module.name == "RailedTransportAIUpdate")
            .then(|| field_text(fields, "PathPrefixName").unwrap_or_default()),
        flight_deck: m.module.name == "FlightDeckBehavior",
        transport: m.module.name == "TransportAIUpdate",
        hack: (m.module.name == "HackInternetAIUpdate").then(|| {
            rgenerals_sim::objects::hack::HackData {
                unpack: uint(fields, "UnpackTime", 0),
                pack: uint(fields, "PackTime", 0),
                variation: real(fields, "PackUnpackVariationFactor", 0.0),
                delay: uint(fields, "CashUpdateDelay", 0),
                delay_fast: uint(fields, "CashUpdateDelayFast", 0),
                cash: [
                    uint(fields, "RegularCashAmount", 0),
                    uint(fields, "VeteranCashAmount", 0),
                    uint(fields, "EliteCashAmount", 0),
                    uint(fields, "HeroicCashAmount", 0),
                ],
                xp: uint(fields, "XpPerCashUpdate", 0) as i32,
            }
        }),
        turrets: turrets(fields)?,
    })
}

fn locomotor_sleep(thing: &Thing, catalog: &Catalog) -> u32 {
    if thing.is_kind_of("IMMOBILE") {
        return SLEEP_FOREVER;
    }
    // chooseLocomotorSet(LOCOMOTORSET_NORMAL): the first locomotor of SET_NORMAL.
    let Some(name) = thing
        .locomotors
        .iter()
        .find(|set| set.first().is_some_and(|s| s == "SET_NORMAL"))
        .and_then(|set| set.get(1))
    else {
        return SLEEP_NONE; // no current locomotor: requiresConstantCalling stays TRUE
    };
    let appearance = catalog
        .definitions("Locomotor", name)
        .iter()
        .flat_map(|b| b.fields.iter())
        .rev()
        .find(|e| e.token == "Appearance")
        .and_then(|e| match e.value {
            Value::Index(i) => table::names("TheLocomotorAppearanceNames")?
                .get(i as usize)
                .copied(),
            _ => None,
        })
        .unwrap_or("OTHER");
    match appearance {
        "TWO_LEGS" | "CLIMBER" | "FOUR_WHEELS" | "MOTORCYCLE" | "TREADS" => SLEEP_FOREVER,
        _ => SLEEP_NONE,
    }
}

/// ExperienceValue / ExperienceRequired / IsTrainable (ThingTemplate::parseIntList).
fn experience(thing: &Thing) -> Result<Option<rgenerals_sim::veterancy::Experience>> {
    let list = |token: &str| -> Result<Option<[i32; 4]>> {
        match thing.field(token) {
            None => Ok(None),
            // Exactly four tokens are read; any extras on the line are ignored.
            Some(Value::Tokens(t)) if t.len() >= 4 => {
                let mut out = [0; 4];
                for (slot, token) in out.iter_mut().zip(t) {
                    *slot = rgenerals_assets::ini::scan_int(token)?;
                }
                Ok(Some(out))
            }
            Some(_) => Err(Error(format!("unsupported {token} for {}", thing.name))),
        }
    };
    let (value, required) = (list("ExperienceValue")?, list("ExperienceRequired")?);
    let trainable = matches!(thing.field("IsTrainable"), Some(Value::Bool(true)));
    if value.is_none() && required.is_none() && !trainable {
        return Ok(None);
    }
    Ok(Some(rgenerals_sim::veterancy::Experience {
        required: required.unwrap_or([0; 4]),
        value: value.unwrap_or([0; 4]),
        skill_points: list("SkillPointValue")?,
        trainable,
    }))
}

/// The template's WeaponTemplateSets and ArmorTemplateSets in INI order; a set outside
/// the ported subset keeps its conditions and says why.
fn sets(
    catalog: &Catalog,
    thing: &Thing,
) -> Result<(
    Vec<rgenerals_sim::weapon_set::SetSpec>,
    Vec<rgenerals_sim::armor::SetSpec>,
)> {
    let mut weapon_sets = vec![];
    for set in &thing.weapon_sets {
        let conditions = definitions::set_conditions(set, "WeaponSetFlags::parseFromINI")?;
        let (definitions, unported) = match definitions::load_weapon_set(catalog, thing, set) {
            Ok(d) => (d, None),
            Err(e) => (None, Some(e.0)),
        };
        weapon_sets.push(rgenerals_sim::weapon_set::SetSpec {
            conditions,
            definitions,
            unported,
        });
    }
    let mut armor_sets = vec![];
    for set in &thing.armor_sets {
        let conditions = definitions::set_conditions(set, "ArmorSetFlags::parseFromINI")?;
        let (armor, unported) = match definitions::load_armor_set(catalog, set) {
            Ok(a) => (a, None),
            Err(e) => (None, Some(e.0)),
        };
        armor_sets.push(rgenerals_sim::armor::SetSpec {
            conditions,
            armor,
            unported,
        });
    }
    Ok((weapon_sets, armor_sets))
}

pub fn template(catalog: &Catalog, globals: &Globals, thing: &Thing) -> Result<ThingTemplate> {
    let (weapon_sets, armor_sets) = sets(catalog, thing)?;
    let mut modules = helpers(thing, catalog, globals);
    for m in &thing.behaviors {
        let entry = table::module(&m.module.name, m.module.kind)
            .ok_or_else(|| Error(format!("unregistered module {}", m.module.name)))?;
        let fields = &m.module.fields;
        let mut construct = vec![];
        for (class, in_phase) in entry.constructors {
            construct.extend(constructor(
                class,
                phase(in_phase)?,
                fields,
                thing,
                globals,
            )?);
        }
        let tag = m.module.tag.clone();
        let mut dumb_shell = (m.module.name == "DumbProjectileBehavior")
            .then(|| dumb_projectile(fields).ok())
            .flatten();
        let mut created = vec![];
        let data = match m.module.name.as_str() {
            "DestroyDie" => ModuleData::DestroyDie {
                tag,
                mux: die_mux(fields)?,
            },
            "PhysicsBehavior" => ModuleData::Physics {
                tag,
                bounce: field_text(fields, "BounceSound").is_some_and(|s| !s.is_empty()),
            },
            "RailroadBehavior" => ModuleData::Railroad {
                tag,
                data: rgenerals_sim::objects::railroad::Data {
                    locomotive: boolean(fields, "IsLocomotive", false),
                    carriages: fields
                        .iter()
                        .filter(|e| e.token == "CarriageTemplateName")
                        .flat_map(|e| match &e.value {
                            Value::Str(s) => vec![s.clone()],
                            Value::Strings(t) | Value::Tokens(t) => t.clone(),
                            _ => vec![],
                        })
                        .collect(),
                    running_garrison_speed_max: real(fields, "RunningGarrisonSpeedMax", 1.0),
                    kill_speed_min: real(fields, "KillSpeedMin", 1.0),
                    speed_max: real(fields, "SpeedMax", 4.0),
                    acceleration: real(fields, "Acceleration", 1.01),
                    braking: real(fields, "Braking", 0.99),
                    friction: real(fields, "Friction", 0.97),
                    wait_at_station: uint(fields, "WaitAtStationTime", 150),
                },
            },
            "ParachuteContain" => ModuleData::Parachute {
                tag,
                free_fall_damage_percent: real(fields, "FreeFallDamagePercent", 0.5),
                damage_percent: real(fields, "DamagePercentToUnits", 0.0),
                burned_death: boolean(fields, "BurnedDeathToUnits", true),
                mux: die_mux(fields)?,
                data: {
                    let kinds = table::bit_names("KindOfMaskType::parseFromINI").unwrap_or(&[]);
                    rgenerals_sim::objects::payload::ParachuteData {
                        open_distance: real(fields, "ParachuteOpenDist", 0.0),
                        low_altitude_damping: real(fields, "LowAltitudeDamping", 0.2),
                        allow_inside: flags(fields, "AllowInsideKindOf", kinds, &[]),
                        forbid_inside: flags(fields, "ForbidInsideKindOf", kinds, &[]),
                        ..Default::default()
                    }
                },
            },
            "ProductionUpdate" => ModuleData::Production {
                tag,
                underpowered: flags(
                    fields,
                    "DisabledTypesToProcess",
                    table::bit_names("DisabledMaskType::parseFromINI").unwrap_or(&[]),
                    &[],
                )
                .iter()
                .any(|n| n == "DISABLED_UNDERPOWERED"),
            },
            "SpawnBehavior" if one_shot_spawn(fields).is_none() => ModuleData::Spawner {
                tag,
                data: rgenerals_sim::objects::spawn::SpawnData {
                    number: int(fields, "SpawnNumber", 0).max(0) as u32,
                    replace_delay: uint(fields, "SpawnReplaceDelay", 0),
                    templates: fields
                        .iter()
                        .filter(|e| e.token == "SpawnTemplateName")
                        .flat_map(|e| match &e.value {
                            Value::Str(s) => vec![s.clone()],
                            Value::Tokens(t) | Value::Strings(t) => t.clone(),
                            _ => vec![],
                        })
                        .collect(),
                    one_shot: boolean(fields, "OneShot", false),
                    require_spawner: boolean(fields, "SpawnedRequireSpawner", false),
                    free_will: boolean(fields, "SlavesHaveFreeWill", false),
                    aggregate: boolean(fields, "AggregateHealth", false),
                    initial_burst: int(fields, "InitialBurst", 0).max(0) as u32,
                    budding: boolean(fields, "ExitByBudding", false),
                    // The spawner's own QueueProductionExitUpdate, which budding uses.
                    queue: thing
                        .behaviors
                        .iter()
                        .find(|b| b.module.name == "QueueProductionExitUpdate")
                        .map(|b| rgenerals_sim::production::QueueExit {
                            delay: uint(&b.module.fields, "ExitDelay", 0),
                            initial_burst: uint(&b.module.fields, "InitialBurst", 0),
                            airborne: boolean(&b.module.fields, "AllowAirborneCreation", false),
                        }),
                },
            },
            "SpawnBehavior" if one_shot_spawn(fields).is_some() => ModuleData::OneShotSpawn {
                tag,
                unit: one_shot_spawn(fields).unwrap(),
            },
            "SupplyCenterDockUpdate" => ModuleData::Dock {
                tag,
                dock: rgenerals_sim::supply::DockKind::Center,
            },
            "SupplyWarehouseDockUpdate" => ModuleData::Dock {
                tag,
                dock: rgenerals_sim::supply::DockKind::Warehouse,
            },
            "RepairDockUpdate" => ModuleData::Dock {
                tag,
                dock: rgenerals_sim::supply::DockKind::Repair,
            },
            "RailedTransportDockUpdate" => ModuleData::Dock {
                tag,
                dock: rgenerals_sim::supply::DockKind::Railed,
            },
            "LifetimeUpdate" => ModuleData::Lifetime { tag },
            "DeletionUpdate" => ModuleData::Deletion { tag },
            "BridgeBehavior" => ModuleData::Bridge {
                tag,
                data: Box::new(bridge_behavior(catalog, thing, fields)),
            },
            "BridgeTowerBehavior" => ModuleData::BridgeTower { tag },
            "FireWeaponWhenDamagedBehavior" => {
                let weapon = |token: &str| {
                    field_text(fields, token).filter(|w| !w.eq_ignore_ascii_case("NONE"))
                };
                let states = |kind: &str| {
                    ["Pristine", "Damaged", "ReallyDamaged", "Rubble"]
                        .map(|state| weapon(&format!("{kind}Weapon{state}")))
                };
                use rgenerals_sim::damage_types::DamageType;
                let damage_types = death_flags(fields, "DamageTypes", &DamageType::NAMES)?
                    .iter()
                    .filter_map(|n| DamageType::from_name(n))
                    .collect();
                ModuleData::FireWeaponWhenDamaged {
                    tag,
                    data: Box::new(rgenerals_sim::objects::damage_weapon::Data {
                        // An UpgradeMux: only StartsActive (giveSelfUpgrade) or a
                        // TriggeredBy upgrade turns it on (wouldUpgrade needs one).
                        starts_active: boolean(fields, "StartsActive", false),
                        trigger: upgrade_trigger(fields),
                        reaction: states("Reaction"),
                        continuous: states("Continuous"),
                        damage_types,
                        damage_amount: real(fields, "DamageAmount", 0.0),
                    }),
                }
            }
            "TensileFormationUpdate" => ModuleData::TensileFormation {
                tag,
                enabled: boolean(fields, "Enabled", false),
            },
            "FloatUpdate" => ModuleData::Float {
                tag,
                enabled: boolean(fields, "Enabled", false),
            },
            "LeafletDropBehavior" => ModuleData::LeafletDrop {
                tag,
                delay: uint(fields, "Delay", 1),
                disabled: uint(fields, "DisabledDuration", 0),
                radius: real(fields, "AffectRadius", 60.0),
            },
            "HeightDieUpdate" => ModuleData::HeightDie {
                tag,
                target_height: real(fields, "TargetHeight", 0.0),
                includes_structures: boolean(fields, "TargetHeightIncludesStructures", false),
                only_moving_down: boolean(fields, "OnlyWhenMovingDown", false),
                snap_to_ground: boolean(fields, "SnapToGroundOnDeath", false),
                initial_delay: uint(fields, "InitialDelay", 0),
            },
            "CommandButtonHuntUpdate" => ModuleData::CommandButtonHunt {
                tag,
                scan_frames: uint(fields, "ScanRate", 30),
                scan_range: real(fields, "ScanRange", 9999.0),
            },
            "SpectreGunshipDeploymentUpdate" => ModuleData::SpectreDeployment {
                tag,
                data: rgenerals_sim::objects::spectre::Deployment {
                    power: field_text(fields, "SpecialPowerTemplate").unwrap_or_default(),
                    gunship: field_text(fields, "GunshipTemplateName").unwrap_or_default(),
                    science: field_text(fields, "RequiredScience"),
                    location: match last(fields, "CreateLocation") {
                        Some(Value::Index(i)) => *i as u32,
                        _ => 3,
                    },
                },
            },
            "SpectreGunshipUpdate" => ModuleData::SpectreGunship {
                tag,
                data: rgenerals_sim::objects::spectre::Data {
                    power: field_text(fields, "SpecialPowerTemplate").unwrap_or_default(),
                    gunner: field_text(fields, "GattlingTemplateName").unwrap_or_default(),
                    howitzer: field_text(fields, "HowitzerWeaponTemplate").unwrap_or_default(),
                    firing_rate: uint(fields, "HowitzerFiringRate", 10),
                    orbit_frames: uint(fields, "OrbitTime", 0),
                    follow_lag: uint(fields, "HowitzerFollowLag", 0),
                    attack_radius: real(fields, "AttackAreaRadius", 200.0),
                    strafe_increment: real(fields, "StrafingIncrement", 20.0),
                    insertion_slope: real(fields, "OrbitInsertionSlope", 0.7),
                    scatter: real(fields, "RandomOffsetForHowitzer", 20.0),
                    reticle_radius: real(fields, "TargetingReticleRadius", 25.0),
                    orbit_radius: real(fields, "GunshipOrbitRadius", 250.0),
                    strafe_effect: field_text(fields, "GattlingStrafeFXParticleSystem")
                        .is_some_and(|s| !s.eq_ignore_ascii_case("None")),
                    decals: ["AttackAreaDecal", "TargetingReticleDecal"]
                        .map(|t| crate::templates::radius_decal_field(fields, t)),
                },
            },
            "HelixContain"
                if matches!(last(fields, "AllowInsideKindOf"), Some(Value::Flags(k)) if k == &["PORTABLE_STRUCTURE"])
                    && last(fields, "PayloadTemplateName").is_none() =>
            {
                ModuleData::HelixPortable { tag }
            }
            "ParkingPlaceBehavior" => ModuleData::ParkingPlace { tag },
            "SpyVisionUpdate" => {
                let kinds = table::bit_names("KindOfMaskType::parseFromINI").unwrap_or(&[]);
                ModuleData::SpyVision {
                    tag,
                    kinds: fields
                        .iter()
                        .any(|e| e.token == "SpyOnKindof")
                        .then(|| flags(fields, "SpyOnKindof", kinds, &[])),
                    needs_upgrade: boolean(fields, "NeedsUpgrade", false)
                        .then(|| upgrade_trigger(fields)),
                    self_powered: boolean(fields, "SelfPowered", false).then(|| {
                        [
                            uint(fields, "SelfPoweredDuration", 0),
                            uint(fields, "SelfPoweredInterval", 0),
                        ]
                    }),
                }
            }
            "AutoFindHealingUpdate" => ModuleData::AutoFindHealing {
                tag,
                data: rgenerals_sim::objects::AutoFindHealingData {
                    scan_frames: uint(fields, "ScanRate", 0),
                    scan_range: real(fields, "ScanRange", 0.0),
                    never_heal: real(fields, "NeverHeal", 0.95),
                    always_heal: real(fields, "AlwaysHeal", 0.25),
                },
            },
            "InactiveBody" => ModuleData::InactiveBody { tag },
            "AssistedTargetingUpdate" => ModuleData::AssistedTargeting {
                tag,
                clip_size: int(fields, "AssistingClipSize", 1),
                // INI::parseLookupList over TheWeaponSlotTypeNamesLookupList.
                weapon_slot: match last(fields, "AssistingWeaponSlot") {
                    Some(Value::Tokens(t)) if t.first().is_some_and(|t| t == "SECONDARY") => 1,
                    Some(Value::Tokens(t)) if t.first().is_some_and(|t| t == "TERTIARY") => 2,
                    _ => 0,
                },
            },
            "CreateCrateDie" => ModuleData::CrateDie {
                tag,
                mux: die_mux(fields)?,
                crates: crate_templates(catalog, fields),
            },
            "CreateObjectDie" => ModuleData::CreateObjectDie {
                tag,
                mux: die_mux(fields)?,
                ocl: match last(fields, "CreationList") {
                    Some(Value::Str(s)) => s.clone(),
                    _ => String::new(),
                },
                transfer_health: boolean(fields, "TransferPreviousHealth", false),
            },
            "FireWeaponWhenDeadBehavior" => {
                ModuleData::FireWeaponWhenDead {
                    tag,
                    // An UpgradeMux: only StartsActive (giveSelfUpgrade) or a
                    // TriggeredBy upgrade turns it on (wouldUpgrade needs one), so the
                    // Toxin General's base Terrorist toxin and the EMP Patriot missile's
                    // Scud Storm weapon never fire.
                    starts_active: boolean(fields, "StartsActive", false),
                    trigger: upgrade_trigger(fields),
                    mux: die_mux(fields)?,
                    weapon: match last(fields, "DeathWeapon") {
                        Some(Value::Str(s)) => s.clone(),
                        Some(Value::Tokens(t)) => t.first().cloned().unwrap_or_default(),
                        _ => String::new(),
                    },
                }
            }
            "BattlePlanUpdate" => ModuleData::BattlePlan {
                tag,
                data: {
                    let kinds = table::bit_names("KindOfMaskType::parseFromINI").unwrap_or(&[]);
                    rgenerals_sim::objects::battle_plan::Data {
                        power: match last(fields, "SpecialPowerTemplate") {
                            Some(Value::Str(s)) => s.clone(),
                            Some(Value::Tokens(t)) => t.first().cloned().unwrap_or_default(),
                            _ => String::new(),
                        },
                        animation: [
                            uint(fields, "BombardmentPlanAnimationTime", 0),
                            uint(fields, "HoldTheLinePlanAnimationTime", 0),
                            uint(fields, "SearchAndDestroyPlanAnimationTime", 0),
                        ],
                        idle: uint(fields, "TransitionIdleTime", 0),
                        valid: flags(fields, "ValidMemberKindOf", kinds, &[]),
                        invalid: flags(fields, "InvalidMemberKindOf", kinds, &[]),
                        paralyze: uint(fields, "BattlePlanChangeParalyzeTime", 0),
                        hold_armor: real(fields, "HoldTheLinePlanArmorDamageScalar", 1.0),
                        hold_max_health: real(
                            fields,
                            "StrategyCenterHoldTheLineMaxHealthScalar",
                            1.0,
                        ),
                        hold_change: match last(
                            fields,
                            "StrategyCenterHoldTheLineMaxHealthChangeType",
                        ) {
                            Some(Value::Index(i)) => *i as u8,
                            _ => 1,
                        },
                        sight: real(fields, "SearchAndDestroyPlanSightRangeScalar", 1.0),
                        center_sight: real(
                            fields,
                            "StrategyCenterSearchAndDestroySightRangeScalar",
                            1.0,
                        ),
                        center_detects: boolean(
                            fields,
                            "StrategyCenterSearchAndDestroyDetectsStealth",
                            false,
                        ),
                    }
                },
            },
            "StickyBombUpdate" => ModuleData::StickyBomb {
                tag,
                data: rgenerals_sim::objects::ability::StickyData {
                    offset_z: real(fields, "OffsetZ", 10.0),
                    weapon: match last(fields, "GeometryBasedDamageWeapon") {
                        Some(Value::Str(s)) if !s.is_empty() => Some(s.clone()),
                        Some(Value::Tokens(t)) => t.first().cloned(),
                        _ => None,
                    },
                    fx: field_text(fields, "GeometryBasedDamageFX"),
                },
            },
            "SpecialAbilityUpdate" => ModuleData::SpecialAbility {
                tag,
                data: rgenerals_sim::objects::ability::AbilityData {
                    power: match last(fields, "SpecialPowerTemplate") {
                        Some(Value::Str(s)) => s.clone(),
                        Some(Value::Tokens(t)) => t.first().cloned().unwrap_or_default(),
                        _ => String::new(),
                    },
                    // SPECIAL_ABILITY_HUGE_DISTANCE.
                    start_range: real(fields, "StartAbilityRange", 10_000_000.0),
                    abort_range: real(fields, "AbilityAbortRange", 10_000_000.0),
                    unpack: uint(fields, "UnpackTime", 0),
                    pack: uint(fields, "PackTime", 0),
                    variation: real(fields, "PackUnpackVariationFactor", 0.0),
                    preparation: uint(fields, "PreparationTime", 0),
                    persistent: uint(fields, "PersistentPrepTime", 0),
                    effect_duration: uint(fields, "EffectDuration", 0),
                    award_xp: int(fields, "AwardXPForTriggering", 0),
                    skill_points: int(fields, "SkillPointsForTriggering", -1),
                    flee_range: real(fields, "FleeRangeAfterCompletion", 0.0),
                    flip_after_pack: boolean(fields, "FlipOwnerAfterPacking", false),
                    flip_after_unpack: boolean(fields, "FlipOwnerAfterUnpacking", false),
                    skip_packing_with_no_target: boolean(fields, "SkipPackingWithNoTarget", false),
                    special_object: match last(fields, "SpecialObject") {
                        Some(Value::Str(s)) => s.clone(),
                        Some(Value::Tokens(t)) => t.first().cloned().unwrap_or_default(),
                        _ => String::new(),
                    },
                    max_special_objects: uint(fields, "MaxSpecialObjects", 1),
                    attach_bone: field_text(fields, "SpecialObjectAttachToBone")
                        .unwrap_or_default(),
                    special_objects_persistent: boolean(fields, "SpecialObjectsPersistent", false),
                    always_validate: boolean(fields, "AlwaysValidateSpecialObjects", false),
                    persist_when_owner_dies: boolean(
                        fields,
                        "SpecialObjectsPersistWhenOwnerDies",
                        false,
                    ),
                    lose_stealth_on_trigger: boolean(fields, "LoseStealthOnTrigger", false),
                    pre_trigger_unstealth: uint(fields, "PreTriggerUnstealthTime", 0),
                    persistence_requires_recharge: boolean(
                        fields,
                        "PersistenceRequiresRecharge",
                        false,
                    ),
                    do_capture_fx: boolean(fields, "DoCaptureFX", false),
                    need_to_face: boolean(fields, "NeedToFaceTarget", true),
                    approach_requires_los: boolean(fields, "ApproachRequiresLOS", true),
                    pack_sound: field_text(fields, "PackSound").unwrap_or_default(),
                    unpack_sound: field_text(fields, "UnpackSound").unwrap_or_default(),
                    prep_sound_loop: field_text(fields, "PrepSoundLoop").unwrap_or_default(),
                    trigger_sound: field_text(fields, "TriggerSound").unwrap_or_default(),
                },
            },
            "BaseRegenerateUpdate" if globals.base_regen_health_percent_per_second > 0.0 => {
                ModuleData::BaseRegenerate {
                    tag,
                    rate: globals.base_regen_health_percent_per_second / 30.0,
                    delay: globals.base_regen_delay,
                }
            }
            "LockWeaponCreate" => ModuleData::LockWeapon {
                tag,
                slot: match last(fields, "SlotToLock") {
                    Some(Value::Index(i)) => *i as usize,
                    _ => 0,
                },
            },
            "GrantUpgradeCreate" => ModuleData::GrantUpgrade {
                tag,
                upgrade: field_text(fields, "UpgradeToGrant").unwrap_or_default(),
            },
            "ParticleUplinkCannonUpdate" => ModuleData::ParticleCannon {
                tag,
                data: {
                    let text = |token: &str| match last(fields, token) {
                        Some(Value::Str(s)) => Some(s.clone()),
                        Some(Value::Tokens(t)) => t.first().cloned(),
                        _ => None,
                    };
                    rgenerals_sim::objects::payload::CannonData {
                        power: text("SpecialPowerTemplate").unwrap_or_default(),
                        begin_charge: uint(fields, "BeginChargeTime", 0),
                        raise_antenna: uint(fields, "RaiseAntennaTime", 0),
                        ready_delay: uint(fields, "ReadyDelayTime", 0),
                        firing: uint(fields, "TotalFiringTime", 0),
                        travel: uint(fields, "BeamTravelTime", 0),
                        grow: uint(fields, "WidthGrowTime", 0),
                        damage_per_second: real(fields, "DamagePerSecond", 0.0),
                        pulses: uint(fields, "TotalDamagePulses", 1),
                        damage_type: rgenerals_sim::damage_types::DamageType::ParticleBeam,
                        death_type: "LASERED".to_owned(),
                        // LaserUpdate::getCurrentLaserRadius reads the constant
                        // W3DLaserDraw template width, independent of rendering.
                        radius: text("ParticleBeamLaserName").map_or(0.0, |name| {
                            catalog
                                .definitions("Object", &name)
                                .into_iter()
                                .flat_map(|b| &b.fields)
                                .filter_map(|e| match &e.value {
                                    Value::Module(m) if m.name == "W3DLaserDraw" => Some(m),
                                    _ => None,
                                })
                                .next_back()
                                .map_or(0.0, |m| real(&m.fields, "OuterBeamWidth", 0.0) * 0.5)
                        }) * real(fields, "DamageRadiusScalar", 1.0),
                        swath_distance: real(fields, "SwathOfDeathDistance", 0.0),
                        swath_amplitude: real(fields, "SwathOfDeathAmplitude", 0.0),
                        remnant: text("DamagePulseRemnantObjectName"),
                        driving_speed: real(fields, "ManualDrivingSpeed", 0.0),
                        fast_driving_speed: real(fields, "ManualFastDrivingSpeed", 0.0),
                        double_click_delay: uint(fields, "DoubleClickToFastDriveDelay", 0),
                        scorch_marks: uint(fields, "TotalScorchMarks", 0),
                        reveal_range: real(fields, "RevealRange", 0.0),
                    }
                },
            },
            "FlammableUpdate" => ModuleData::Flammable {
                tag,
                data: rgenerals_sim::objects::payload::FlameData {
                    burned_delay: uint(fields, "BurnedDelay", 0),
                    aflame_duration: uint(fields, "AflameDuration", 0),
                    damage_delay: uint(fields, "AflameDamageDelay", 0),
                    damage_amount: int(fields, "AflameDamageAmount", 0),
                    limit: real(fields, "FlameDamageLimit", 20.0),
                    expiration: uint(fields, "FlameDamageExpiration", 60),
                },
            },
            // The status masks parse as flags (ObjectStatusMaskType).
            "FireWeaponCollide" => ModuleData::FireWeaponCollide {
                tag,
                weapon: field_text(fields, "CollideWeapon").unwrap_or_default(),
                required: status_flags(fields, "RequiredStatus"),
                forbidden: status_flags(fields, "ForbiddenStatus"),
                fire_once: boolean(fields, "FireOnce", false),
                ever_fired: false,
            },
            "FireSpreadUpdate" => ModuleData::FireSpread {
                tag,
                data: rgenerals_sim::objects::payload::FireSpreadData {
                    embers: field_text(fields, "OCLEmbers").filter(|n| n != "None"),
                    min_delay: uint(fields, "MinSpreadDelay", 0),
                    max_delay: uint(fields, "MaxSpreadDelay", 0),
                    range: real(fields, "SpreadTryRange", 0.0),
                },
            },
            "DemoTrapUpdate" => ModuleData::DemoTrap {
                tag,
                data: {
                    let slot = |field: &str| match field_text(fields, field).as_deref() {
                        Some("SECONDARY") => 1,
                        Some("TERTIARY") => 2,
                        _ => 0,
                    };
                    let kinds = table::bit_names("KindOfMaskType::parseFromINI").unwrap_or(&[]);
                    rgenerals_sim::objects::demo_trap::DemoTrapData {
                        proximity_default: boolean(fields, "DefaultProximityMode", false),
                        detonation_slot: slot("DetonationWeaponSlot"),
                        proximity_slot: slot("ProximityModeWeaponSlot"),
                        manual_slot: slot("ManualModeWeaponSlot"),
                        range: real(fields, "TriggerDetonationRange", 0.0),
                        ignore: flags(fields, "IgnoreTargetTypes", kinds, &[]),
                        scan: uint(fields, "ScanRate", 0),
                        friendly: boolean(fields, "AutoDetonationWithFriendsInvolved", false),
                        weapon: field_text(fields, "DetonationWeapon"),
                        when_killed: boolean(fields, "DetonateWhenKilled", false),
                    }
                },
            },
            "FireOCLAfterWeaponCooldownUpdate" => ModuleData::CooldownOcl {
                tag,
                data: rgenerals_sim::objects::cooldown_ocl::CooldownOclData {
                    trigger: upgrade_trigger(fields),
                    ocl: field_text(fields, "OCL"),
                    slot: match field_text(fields, "WeaponSlot").as_deref() {
                        Some("SECONDARY") => 1,
                        Some("TERTIARY") => 2,
                        _ => 0,
                    },
                    min_shots: uint(fields, "MinShotsToCreateOCL", 1),
                    per_second: uint(fields, "OCLLifetimePerSecond", 1000),
                    max_frames: uint(fields, "OCLLifetimeMaxCap", 1000),
                },
            },
            "MobMemberSlavedUpdate" => ModuleData::MobMember {
                tag,
                data: rgenerals_sim::objects::mob::MobData {
                    catch_up: int(fields, "MustCatchUpRadius", 0) as f32,
                    squirrelliness: real(fields, "Squirrelliness", 0.0),
                    bail: uint(fields, "CatchUpCrisisBailTime", 0),
                },
            },
            "SlavedUpdate" => ModuleData::Slaved {
                tag,
                data: rgenerals_sim::objects::slaved::Data {
                    guard_max: int(fields, "GuardMaxRange", 0) as f32,
                    guard_wander: int(fields, "GuardWanderRange", 0) as f32,
                    attack_range: int(fields, "AttackRange", 0) as f32,
                    attack_wander: int(fields, "AttackWanderRange", 0) as f32,
                    repair_rate: real(fields, "RepairRatePerSecond", 0.0) / 30.0,
                    repair_below: int(fields, "RepairWhenBelowHealth%", 0),
                    scout_range: int(fields, "ScoutRange", 0) as f32,
                    scout_wander: int(fields, "ScoutWanderRange", 0) as f32,
                    spotting_range: int(fields, "DistToTargetToGrantRangeBonus", 0) as f32,
                    repair_range: int(fields, "RepairRange", 0) as f32,
                    repair_min_altitude: real(fields, "RepairMinAltitude", 0.0),
                    repair_max_altitude: real(fields, "RepairMaxAltitude", 0.0),
                    min_ready: uint(fields, "RepairMinReadyTime", 0),
                    max_ready: uint(fields, "RepairMaxReadyTime", 0),
                    min_weld: uint(fields, "RepairMinWeldTime", 0),
                    max_weld: uint(fields, "RepairMaxWeldTime", 0),
                    welding: field_text(fields, "RepairWeldingSys").is_some(),
                    same_layer: boolean(fields, "StayOnSameLayerAsMaster", false),
                },
            },
            "OCLUpdate" => ModuleData::OclUpdate {
                tag,
                ocl: match last(fields, "OCL") {
                    Some(Value::Str(s)) => s.clone(),
                    Some(Value::Tokens(t)) => t.first().cloned().unwrap_or_default(),
                    _ => String::new(),
                },
                min_delay: uint(fields, "MinDelay", 0),
                max_delay: uint(fields, "MaxDelay", 0),
                at_edge: boolean(fields, "CreateAtEdge", false),
                faction: boolean(fields, "FactionTriggered", false).then(|| faction_ocls(fields)),
            },
            "MoneyCrateCollide"
            | "SalvageCrateCollide"
            | "HealCrateCollide"
            | "UnitCrateCollide"
            | "VeterancyCrateCollide"
            | "SabotagePowerPlantCrateCollide"
            | "SabotageCommandCenterCrateCollide"
            | "SabotageSuperweaponCrateCollide"
            | "SabotageSupplyCenterCrateCollide"
            | "SabotageMilitaryFactoryCrateCollide"
            | "SabotageFakeBuildingCrateCollide"
            | "SabotageInternetCenterCrateCollide"
            | "ConvertToCarBombCrateCollide"
            | "ConvertToHijackedVehicleCrateCollide" => ModuleData::Crate {
                tag,
                data: {
                    let kinds = table::bit_names("KindOfMaskType::parseFromINI").unwrap_or(&[]);
                    rgenerals_sim::objects::payload::CrateData {
                        required: flags(fields, "RequiredKindOf", kinds, &[]),
                        forbidden: flags(fields, "ForbiddenKindOf", kinds, &[]),
                        building_pickup: boolean(fields, "BuildingPickup", false),
                        forbid_owner: boolean(fields, "ForbidOwnerPlayer", false),
                        science: field_text(fields, "PickupScience"),
                        human_only: boolean(fields, "HumanOnly", false),
                        execute_fx: field_text(fields, "ExecuteFX"),
                        kind: match m.module.name.as_str() {
                            "MoneyCrateCollide" => {
                                rgenerals_sim::objects::payload::CrateKind::Money {
                                    money: uint(fields, "MoneyProvided", 0),
                                    boost: match last(fields, "UpgradedBoost") {
                                        Some(Value::Tokens(t)) => {
                                            t.first().zip(t.get(1)).map(|(u, b)| {
                                                (
                                                    u.trim_start_matches("UpgradeType:").to_owned(),
                                                    b.trim_start_matches("Boost:")
                                                        .parse()
                                                        .unwrap_or(0),
                                                )
                                            })
                                        }
                                        _ => None,
                                    },
                                }
                            }
                            "HealCrateCollide" => rgenerals_sim::objects::payload::CrateKind::Heal,
                            "UnitCrateCollide" => {
                                rgenerals_sim::objects::payload::CrateKind::Unit {
                                    unit: field_text(fields, "UnitName").unwrap_or_default(),
                                    count: uint(fields, "UnitCount", 0),
                                }
                            }
                            "SalvageCrateCollide" => {
                                rgenerals_sim::objects::payload::CrateKind::Salvage {
                                    weapon: real(fields, "WeaponChance", 1.0),
                                    level: real(fields, "LevelChance", 0.25),
                                    money: [
                                        int(fields, "MinMoney", 25),
                                        int(fields, "MaxMoney", 75),
                                    ],
                                }
                            }
                            "VeterancyCrateCollide" => {
                                rgenerals_sim::objects::payload::CrateKind::Veterancy {
                                    owner_levels: boolean(fields, "AddsOwnerVeterancy", false),
                                    pilot: boolean(fields, "IsPilot", false),
                                }
                            }
                            "ConvertToCarBombCrateCollide" => {
                                rgenerals_sim::objects::payload::CrateKind::CarBomb {
                                    fx: field_text(fields, "FXList")
                                        .filter(|f| !f.eq_ignore_ascii_case("None")),
                                }
                            }
                            "ConvertToHijackedVehicleCrateCollide" => {
                                rgenerals_sim::objects::payload::CrateKind::Hijack
                            }
                            name => {
                                use rgenerals_sim::objects::payload::SabotageVictim as V;
                                rgenerals_sim::objects::payload::CrateKind::Sabotage {
                                    victim: match name {
                                        "SabotagePowerPlantCrateCollide" => V::PowerPlant,
                                        "SabotageCommandCenterCrateCollide" => V::CommandCenter,
                                        "SabotageSuperweaponCrateCollide" => V::Superweapon,
                                        "SabotageSupplyCenterCrateCollide" => V::SupplyCenter,
                                        "SabotageMilitaryFactoryCrateCollide" => V::MilitaryFactory,
                                        "SabotageFakeBuildingCrateCollide" => V::FakeBuilding,
                                        _ => V::InternetCenter,
                                    },
                                    frames: uint(fields, "SabotagePowerDuration", 0).max(uint(
                                        fields,
                                        "SabotageDuration",
                                        0,
                                    )),
                                    steal: uint(fields, "StealCashAmount", 0),
                                }
                            }
                        },
                    }
                },
            },
            "StealthUpdate" => {
                let names = table::names("TheStealthLevelNames").unwrap_or(&[]);
                let forbidden = flags(fields, "StealthForbiddenConditions", names, &[])
                    .iter()
                    .filter_map(|n| names.iter().position(|m| m == n))
                    .fold(0, |bits, bit| bits | (1 << bit));
                let hint = flags(
                    fields,
                    "HintDetectableConditions",
                    table::bit_names("ObjectStatusMaskType::parseFromINI").unwrap_or(&[]),
                    &[],
                );
                ModuleData::Stealth {
                    tag,
                    delay: uint(fields, "StealthDelay", u32::MAX),
                    forbidden,
                    innate: boolean(fields, "InnateStealth", true)
                        && !boolean(fields, "DisguisesAsTeam", false),
                    disguises: boolean(fields, "DisguisesAsTeam", false),
                    disguise_fx: field_text(fields, "DisguiseFX"),
                    reveal_fx: field_text(fields, "DisguiseRevealFX"),
                    transition: uint(fields, "DisguiseTransitionTime", 0),
                    reveal_transition: uint(fields, "DisguiseRevealTransitionTime", 0),
                    reveal_distance: real(fields, "RevealDistanceFromTarget", 0.0),
                    friendly_opacity: real(fields, "FriendlyOpacityMin", 0.5),
                    hint_firing: hint.iter().any(|n| n == "IS_FIRING_WEAPON"),
                    hint_ability: hint.iter().any(|n| n == "USING_ABILITY"),
                    order_idle_attack: boolean(
                        fields,
                        "OrderIdleEnemiesToAttackMeUponReveal",
                        false,
                    ),
                    use_rider_stealth: boolean(fields, "UseRiderStealth", false),
                    // INI::parseVelocityReal: per second to per frame.
                    move_threshold: real(fields, "MoveThresholdSpeed", 0.0)
                        / LOGICFRAMES_PER_SECOND as f32,
                }
            }
            "StealthDetectorUpdate" => ModuleData::StealthDetector {
                tag,
                data: rgenerals_sim::objects::stealth::DetectorData {
                    required: flags(
                        fields,
                        "ExtraRequiredKindOf",
                        table::bit_names("KindOfMaskType::parseFromINI").unwrap_or(&[]),
                        &[],
                    ),
                    forbidden: flags(
                        fields,
                        "ExtraForbiddenKindOf",
                        table::bit_names("KindOfMaskType::parseFromINI").unwrap_or(&[]),
                        &[],
                    ),
                    rate: uint(fields, "DetectionRate", 1),
                    range: real(fields, "DetectionRange", 0.0),
                    vision: thing
                        .field("VisionRange")
                        .and_then(Value::real)
                        .unwrap_or(0.0),
                    while_garrisoned: boolean(fields, "CanDetectWhileGarrisoned", false),
                    while_contained: boolean(fields, "CanDetectWhileContained", false),
                    initially_disabled: boolean(fields, "InitiallyDisabled", false),
                },
            },
            "FireWeaponUpdate" => ModuleData::FireWeaponUpdate {
                tag,
                weapon: match last(fields, "Weapon") {
                    Some(Value::Str(s)) => s.clone(),
                    Some(Value::Tokens(t)) => t.first().cloned().unwrap_or_default(),
                    _ => String::new(),
                },
                exclusive_delay: uint(fields, "ExclusiveWeaponDelay", 0),
            },
            "PoisonedBehavior" => ModuleData::Poisoned {
                tag,
                interval: uint(fields, "PoisonDamageInterval", 0),
                duration: uint(fields, "PoisonDuration", 0),
            },
            "BunkerBusterBehavior" => ModuleData::BunkerBuster {
                tag,
                upgrade: field_text(fields, "UpgradeRequired"),
                shockwave: field_text(fields, "ShockwaveWeaponTemplate"),
                occupant_weapon: field_text(fields, "OccupantDamageWeaponTemplate"),
                detonation_fx: field_text(fields, "DetonationFX"),
                crash_fx: field_text(fields, "CrashThroughBunkerFX"),
                crash_fx_frequency: uint(fields, "CrashThroughBunkerFXFrequency", 4),
            },
            "DynamicShroudClearingRangeUpdate" => ModuleData::DynamicShroud {
                tag,
                data: rgenerals_sim::objects::DynamicShroudData {
                    shrink_delay: uint(fields, "ShrinkDelay", 0),
                    shrink_time: uint(fields, "ShrinkTime", 0),
                    grow_delay: uint(fields, "GrowDelay", 0),
                    grow_time: uint(fields, "GrowTime", 0),
                    final_vision: real(fields, "FinalVision", 0.0),
                    change_interval: uint(fields, "ChangeInterval", 0),
                    grow_interval: uint(fields, "GrowInterval", 0),
                },
                grid: crate::templates::radius_decal_field(fields, "GridDecalTemplate"),
            },
            "SmartBombTargetHomingUpdate" => ModuleData::SmartBombHoming {
                tag,
                course_correction: real(fields, "CourseCorrectionScalar", 0.99),
            },
            "CleanupHazardUpdate" => ModuleData::CleanupHazard {
                tag,
                data: rgenerals_sim::objects::cleanup::Data {
                    weapon_slot: match field_text(fields, "WeaponSlot").as_deref() {
                        Some("SECONDARY") => 1,
                        Some("TERTIARY") => 2,
                        _ => 0,
                    },
                    scan_frames: uint(fields, "ScanRate", 0),
                    scan_range: real(fields, "ScanRange", 0.0),
                },
            },
            "PointDefenseLaserUpdate" => {
                let kinds = table::bit_names("KindOfMaskType::parseFromINI").unwrap_or(&[]);
                ModuleData::PointDefenseLaser {
                    tag,
                    data: rgenerals_sim::objects::point_defense::PointDefenseData {
                        weapon: field_text(fields, "WeaponTemplate").unwrap_or_default(),
                        primary: flags(fields, "PrimaryTargetTypes", kinds, &[]),
                        secondary: flags(fields, "SecondaryTargetTypes", kinds, &[]),
                        scan_frames: uint(fields, "ScanRate", 0),
                        scan_range: real(fields, "ScanRange", 0.0),
                    },
                }
            }
            "CountermeasuresBehavior" => ModuleData::Countermeasures {
                tag,
                data: rgenerals_sim::objects::countermeasures::CountermeasuresData {
                    flare: field_text(fields, "FlareTemplateName").unwrap_or_default(),
                    volley_size: uint(fields, "VolleySize", 0),
                    arc_angle: real(fields, "VolleyArcAngle", 0.0),
                    velocity_factor: real(fields, "VolleyVelocityFactor", 0.0),
                    frames_between_volleys: uint(fields, "DelayBetweenVolleys", 0),
                    volleys: uint(fields, "NumberOfVolleys", 0),
                    reload_frames: uint(fields, "ReloadTime", 0),
                    evasion_rate: real(fields, "EvasionRate", 0.0),
                    decoy_frames: uint(fields, "MissileDecoyDelay", 0),
                    reaction_frames: uint(fields, "ReactionLaunchLatency", 0),
                    trigger: upgrade_trigger(fields),
                },
            },
            "StructureCollapseUpdate" => ModuleData::StructureCollapse {
                tag,
                data: rgenerals_sim::objects::structure_death::CollapseData {
                    mux: die_mux(fields)?,
                    delay: [
                        uint(fields, "MinCollapseDelay", 0),
                        uint(fields, "MaxCollapseDelay", 0),
                    ],
                    burst_delay: [
                        uint(fields, "MinBurstDelay", 9999),
                        uint(fields, "MaxBurstDelay", 9999),
                    ],
                    damping: real(fields, "CollapseDamping", 0.0),
                    shudder: real(fields, "MaxShudder", 0.0),
                    big_burst_frequency: int(fields, "BigBurstFrequency", 0),
                    height: if thing
                        .field("Geometry")
                        .is_none_or(|v| matches!(v, Value::Index(0)))
                    {
                        thing
                            .field("GeometryMajorRadius")
                            .and_then(Value::real)
                            .unwrap_or(0.0)
                    } else {
                        thing
                            .field("GeometryHeight")
                            .and_then(Value::real)
                            .unwrap_or(1.0)
                    },
                    gravity: globals.gravity,
                    fx: phase_lists(fields, "FXList", ["INITIAL", "DELAY", "BURST", "FINAL"]),
                    ocl: phase_lists(fields, "OCL", ["INITIAL", "DELAY", "BURST", "FINAL"]),
                },
            },
            "StructureToppleUpdate" => ModuleData::StructureTopple {
                tag,
                data: rgenerals_sim::objects::structure_death::ToppleData {
                    mux: die_mux(fields)?,
                    delay: [
                        uint(fields, "MinToppleDelay", 0),
                        uint(fields, "MaxToppleDelay", 0),
                    ],
                    burst_delay: [
                        uint(fields, "MinToppleBurstDelay", 0),
                        uint(fields, "MaxToppleBurstDelay", 0),
                    ],
                    integrity: real(fields, "StructuralIntegrity", 0.1),
                    decay: real(fields, "StructuralDecay", 0.0),
                    height: if thing
                        .field("Geometry")
                        .is_none_or(|v| matches!(v, Value::Index(0)))
                    {
                        thing
                            .field("GeometryMajorRadius")
                            .and_then(Value::real)
                            .unwrap_or(0.0)
                    } else {
                        thing
                            .field("GeometryHeight")
                            .and_then(Value::real)
                            .unwrap_or(1.0)
                    },
                    damage_fx_types: death_flags(
                        fields,
                        "DamageFXTypes",
                        &rgenerals_sim::damage_types::DamageType::NAMES,
                    )?,
                    start_fx: field_text(fields, "ToppleStartFX"),
                    delay_fx: field_text(fields, "ToppleDelayFX"),
                    done_fx: field_text(fields, "ToppleDoneFX"),
                    crushing_fx: field_text(fields, "CrushingFX"),
                    crushing_weapon: field_text(fields, "CrushingWeaponName").unwrap_or_default(),
                    angle_fx: fields
                        .iter()
                        .filter(|e| e.token == "AngleFX")
                        .filter_map(|e| {
                            let Value::Tokens(t) = &e.value else {
                                return None;
                            };
                            Some((
                                t.first()?.parse::<f32>().ok()?.to_radians(),
                                t.get(1)?.clone(),
                            ))
                        })
                        .collect(),
                    ocl: phase_lists(fields, "OCL", ["INITIAL", "DELAY", "FINAL"]),
                },
            },
            "ToppleUpdate" => ModuleData::Topple {
                tag,
                data: rgenerals_sim::objects::topple::ToppleData {
                    stump: field_text(fields, "StumpName"),
                    kill_when_start: boolean(fields, "KillWhenStartToppling", false),
                    kill_when_toppled: boolean(fields, "KillWhenFinishedToppling", true),
                    kill_stump: boolean(fields, "KillStumpWhenToppled", false),
                    left_or_right_only: boolean(fields, "ToppleLeftOrRightOnly", false),
                    initial_velocity: real(fields, "InitialVelocityPercent", 0.2),
                    initial_accel: real(fields, "InitialAccelPercent", 0.01),
                    bounce_velocity: real(fields, "BounceVelocityPercent", 0.3),
                    topple_fx: field_text(fields, "ToppleFX"),
                    bounce_fx: field_text(fields, "BounceFX"),
                    reorient: boolean(fields, "ReorientToppledRubble", false),
                },
            },
            "SupplyWarehouseCripplingBehavior" => ModuleData::WarehouseCrippling {
                tag,
                suppression: uint(fields, "SelfHealSupression", 0),
                delay: uint(fields, "SelfHealDelay", 0),
                amount: real(fields, "SelfHealAmount", 0.0),
            },
            "CheckpointUpdate" => ModuleData::Checkpoint { tag },
            "AnimationSteeringUpdate" => ModuleData::AnimationSteering {
                tag,
                transition: uint(fields, "MinTransitionTime", 0),
            },
            "EnemyNearUpdate" => ModuleData::EnemyNear {
                tag,
                delay: uint(fields, "ScanDelayTime", LOGICFRAMES_PER_SECOND),
            },
            "AutoDepositUpdate" => ModuleData::AutoDeposit {
                tag,
                frames: uint(fields, "DepositTiming", 0),
                amount: int(fields, "DepositAmount", 0),
                capture_bonus: int(fields, "InitialCaptureBonus", 0),
                actual_money: boolean(fields, "ActualMoney", true),
                boost: upgrade_pairs(fields)?,
            },
            "PilotFindVehicleUpdate" => ModuleData::PilotFindVehicle {
                tag,
                scan_frames: uint(fields, "ScanRate", 0),
                scan_range: real(fields, "ScanRange", 0.0),
                min_health: real(fields, "MinHealth", 0.0),
            },
            "RebuildHoleExposeDie" => ModuleData::RebuildHoleExpose {
                tag,
                mux: die_mux(fields)?,
                hole: field_text(fields, "HoleName").unwrap_or_default(),
                max_health: real(fields, "HoleMaxHealth", 0.0),
            },
            "RebuildHoleBehavior" => ModuleData::RebuildHole {
                tag,
                worker: field_text(fields, "WorkerObjectName").unwrap_or_default(),
                delay: real(fields, "WorkerRespawnDelay", 0.0) as u32,
                regen: real(fields, "HoleHealthRegen%PerSecond", 0.0),
            },
            "UpgradeDie" => ModuleData::UpgradeDie {
                tag,
                mux: die_mux(fields)?,
                upgrade: field_text(fields, "UpgradeToRemove").unwrap_or_default(),
            },
            // FX and particles only (no stock TransitionDamageFX creates an OCL).
            "TechBuildingBehavior" => ModuleData::TechBuilding {
                tag,
                pulse_fx: field_text(fields, "PulseFX"),
                pulse_rate: uint(fields, "PulseFXRate", 0),
            },
            "FXListDie" => ModuleData::FxListDie {
                tag,
                mux: die_mux(fields)?,
                // m_initiallyActive defaults to TRUE (the Patch 1.02 hack).
                starts_active: boolean(fields, "StartsActive", true),
                trigger: upgrade_trigger(fields),
                fx: field_text(fields, "DeathFX").unwrap_or_default(),
                orient: boolean(fields, "OrientToObject", true),
            },
            "KeepObjectDie" => ModuleData::ClientOnly {
                tag,
                name: m.module.name.clone(),
            },
            // BoneFXUpdate's FX lists and particle systems are client effects; only
            // its OCL entries create objects. BoneFXDamage just feeds it body states.
            "BoneFXUpdate" | "BoneFXDamage"
                if !thing.behaviors.iter().any(|b| {
                    b.module.name == "BoneFXUpdate"
                        && b.module.fields.iter().any(|e| e.token.contains("OCL"))
                }) =>
            {
                ModuleData::ClientOnly {
                    tag,
                    name: m.module.name.clone(),
                }
            }
            "TransitionDamageFX" if !fields.iter().any(|e| e.token.contains("OCL")) => {
                ModuleData::ClientOnly {
                    tag,
                    name: m.module.name.clone(),
                }
            }
            "EjectPilotDie" => ModuleData::EjectPilot {
                tag,
                mux: die_mux(fields)?,
                air: field_text(fields, "AirCreationList"),
                ground: field_text(fields, "GroundCreationList"),
            },
            "VeterancyGainCreate" => ModuleData::VeterancyGain {
                tag,
                level: match last(fields, "StartingLevel") {
                    Some(Value::Index(i)) => (*i).min(3) as u8,
                    _ => 0,
                },
                science: field_text(fields, "ScienceRequired"),
            },
            "SpecialPowerCompletionDie" => ModuleData::PowerCompletionDie {
                tag,
                mux: die_mux(fields)?,
                power: field_text(fields, "SpecialPowerTemplate").unwrap_or_default(),
            },
            // Whether each crush type (TOTAL, BACK, FRONT) has a sound; the percent only
            // decides whether the client plays it.
            "CrushDie" => ModuleData::CrushDie {
                tag,
                mux: die_mux(fields)?,
                sounds: ["TotalCrushSound", "BackEndCrushSound", "FrontEndCrushSound"]
                    .map(|sound| field_text(fields, sound).is_some_and(|s| !s.is_empty())),
                percents: [
                    "TotalCrushSoundPercent",
                    "BackEndCrushSoundPercent",
                    "FrontEndCrushSoundPercent",
                ]
                .map(|field| int(fields, field, 100)),
            },
            "DamDie" => ModuleData::DamDie {
                tag,
                mux: die_mux(fields)?,
            },
            "WaveGuideUpdate" => ModuleData::WaveGuide {
                tag,
                data: rgenerals_sim::objects::wave_guide::Data {
                    delay: real(fields, "WaveDelay", 0.0),
                    y_size: real(fields, "YSize", 0.0),
                    spacing: real(fields, "LinearWaveSpacing", 0.0),
                    bend: real(fields, "WaveBendMagnitude", 0.0),
                    preferred_height: real(fields, "PreferredHeight", 0.0),
                    damage_radius: real(fields, "DamageRadius", 0.0),
                    damage_amount: real(fields, "DamageAmount", 0.0),
                    topple_force: real(fields, "ToppleForce", 0.0),
                    splash_frequency: int(fields, "RandomSplashSoundFrequency", 0),
                    splash_sound: field_text(fields, "RandomSplashSound").unwrap_or_default(),
                },
            },
            "TransportContain"
            | "GarrisonContain"
            | "TunnelContain"
            | "InternetHackContain"
            | "RiderChangeContain"
            | "OverlordContain"
            | "HelixContain"
            | "RailedTransportContain"
            | "HealContain" => {
                let garrison = m.module.name == "GarrisonContain";
                let heal = m.module.name == "HealContain";
                let kinds = table::bit_names("KindOfMaskType::parseFromINI").unwrap_or(&[]);
                const PORTED: [&str; 47] = [
                    "ShouldDrawPips",
                    "PayloadTemplateName",
                    "KeepContainerVelocityOnExit",
                    "OrientLikeContainerOnExit",
                    "ExperienceSinkForRider",
                    "DelayExitInAir",
                    "DestroyRidersWhoAreNotFreeToExit",
                    "ContainMax",
                    "HealObjects",
                    "TimeForFullHeal",
                    "PassengersAllowedToFire",
                    "BurnedDeathToUnits",
                    "VeterancyLevels",
                    "ExemptStatus",
                    "RequiredStatus",
                    "Slots",
                    "HealthRegen%PerSec",
                    "DamagePercentToUnits",
                    "AllowInsideKindOf",
                    "ForbidInsideKindOf",
                    "AllowAlliesInside",
                    "AllowEnemiesInside",
                    "AllowNeutralInside",
                    "ExitDelay",
                    "NumberOfExitPaths",
                    "GoAggressiveOnExit",
                    "ResetMoodCheckTimeOnExit",
                    "EnterSound",
                    "ExitSound",
                    "DoorOpenTime",
                    "ScatterNearbyOnExit",
                    "DeathTypes",
                    "InitialPayload",
                    "Rider1",
                    "Rider2",
                    "Rider3",
                    "Rider4",
                    "Rider5",
                    "Rider6",
                    "Rider7",
                    "Rider8",
                    "ScuttleDelay",
                    "ScuttleStatus",
                    "ImmuneToClearBuildingAttacks",
                    "IsEnclosingContainer",
                    "MobileGarrison",
                    "InitialRoster",
                ];
                ModuleData::Transport {
                    tag,
                    data: std::sync::Arc::new(rgenerals_sim::objects::TransportData {
                        tunnel: (m.module.name == "TunnelContain")
                            .then(|| real(fields, "TimeForFullHeal", 1.0)),
                        // parseDurationUnsignedInt; zero heals at once.
                        heal: heal.then(|| uint(fields, "TimeForFullHeal", 0)),
                        slots: if m.module.name == "TunnelContain" {
                            globals.max_tunnel_capacity
                        } else if garrison || heal {
                            int(fields, "ContainMax", 0)
                        } else {
                            int(fields, "Slots", 0)
                        },
                        health_regen: real(fields, "HealthRegen%PerSec", 0.0),
                        damage_percent: real(fields, "DamagePercentToUnits", 0.0),
                        // TransportContain only lets infantry in by default.
                        allow_inside: flags(fields, "AllowInsideKindOf", kinds, &["INFANTRY"]),
                        forbid_inside: flags(fields, "ForbidInsideKindOf", kinds, &[]),
                        allow_allies: boolean(fields, "AllowAlliesInside", true),
                        allow_enemies: boolean(fields, "AllowEnemiesInside", true),
                        allow_neutral: boolean(fields, "AllowNeutralInside", true),
                        exit_delay: uint(fields, "ExitDelay", 0),
                        door_open_time: uint(fields, "DoorOpenTime", 1),
                        delay_exit_in_air: boolean(fields, "DelayExitInAir", false),
                        destroy_riders_not_free: boolean(
                            fields,
                            "DestroyRidersWhoAreNotFreeToExit",
                            false,
                        ),
                        exit_paths: int(fields, "NumberOfExitPaths", 1),
                        go_aggressive: boolean(fields, "GoAggressiveOnExit", false),
                        keep_velocity: boolean(fields, "KeepContainerVelocityOnExit", false),
                        exit_pitch_rate: real(fields, "ExitPitchRate", 0.0),
                        orient_like_container: boolean(fields, "OrientLikeContainerOnExit", false),
                        reset_mood: boolean(fields, "ResetMoodCheckTimeOnExit", true),
                        exit_bones: vec![],
                        fire_points: vec![],
                        fire_point_states: vec![],
                        exit_bone: field_text(fields, "ExitBone"),
                        exit_bone_offset: None,
                        turret_pivot: boolean(fields, "PassengersInTurret", false)
                            .then_some([0.0; 3]),
                        passengers_fire: boolean(fields, "PassengersAllowedToFire", false),
                        bonus_to_passengers: boolean(
                            fields,
                            "WeaponBonusPassedToPassengers",
                            false,
                        ),
                        armed_riders_upgrade: boolean(
                            fields,
                            "ArmedRidersUpgradeMyWeaponSet",
                            false,
                        ),
                        burned_death: boolean(fields, "BurnedDeathToUnits", true),
                        mux: die_mux(fields)?,
                        garrison: garrison.then(|| rgenerals_sim::objects::GarrisonData {
                            points: Default::default(),
                            heal_frames: boolean(fields, "HealObjects", false)
                                .then(|| real(fields, "TimeForFullHeal", 1.0)),
                            thresholds: globals.damage_thresholds,
                            immune_to_clear: boolean(fields, "ImmuneToClearBuildingAttacks", false),
                            enclosing: boolean(fields, "IsEnclosingContainer", true),
                            stations: vec![],
                            mobile: boolean(fields, "MobileGarrison", false),
                            // parseInitialRoster: a template name and a count.
                            roster: match last(fields, "InitialRoster") {
                                Some(Value::Tokens(t) | Value::Strings(t)) => {
                                    t.first().map(|name| {
                                        (
                                            name.clone(),
                                            t.get(1).and_then(|c| c.parse().ok()).unwrap_or(1),
                                        )
                                    })
                                }
                                _ => None,
                            },
                        }),
                        internet_hack: m.module.name == "InternetHackContain",
                        rider_change: (1..=8)
                            .filter_map(|i| match last(fields, &format!("Rider{i}")) {
                                Some(Value::Tokens(t) | Value::Strings(t)) if t.len() >= 5 => {
                                    let n = t[2].strip_prefix("WEAPON_RIDER")?.parse().ok()?;
                                    // TheLocomotorSetNames index (SET_NORMAL without one).
                                    let set = t.get(5).map_or(Some(0), |s| {
                                        let names = table::names("TheLocomotorSetNames").unwrap();
                                        names.iter().position(|n| n == s)
                                    })?;
                                    Some((t[0].clone(), n, t[4].clone(), set as u8))
                                }
                                _ => None,
                            })
                            .collect(),
                        scuttle_delay: uint(fields, "ScuttleDelay", 0),
                        initial_payload: match last(fields, "InitialPayload") {
                            Some(Value::Tokens(t) | Value::Strings(t)) => t.first().map(|name| {
                                (
                                    name.clone(),
                                    t.get(1).and_then(|c| c.parse().ok()).unwrap_or(1),
                                )
                            }),
                            _ => None,
                        },
                        overlord: (m.module.name == "OverlordContain").then(|| {
                            rgenerals_sim::objects::OverlordData {
                                // parseAsciiStringVectorAppend over every entry.
                                payload: fields
                                    .iter()
                                    .filter(|e| e.token == "PayloadTemplateName")
                                    .flat_map(|e| match &e.value {
                                        Value::Str(s) => vec![s.clone()],
                                        Value::Tokens(t) | Value::Strings(t) => t.clone(),
                                        _ => vec![],
                                    })
                                    .collect(),
                                experience_sink: boolean(fields, "ExperienceSinkForRider", true),
                            }
                        }),
                        helix: m.module.name == "HelixContain",
                        hides_pips: m.module.name == "HelixContain"
                            && !boolean(fields, "ShouldDrawPips", true),
                        helix_payload: if m.module.name == "HelixContain" {
                            // parseAsciiStringVectorAppend over every entry.
                            fields
                                .iter()
                                .filter(|e| e.token == "PayloadTemplateName")
                                .flat_map(|e| match &e.value {
                                    Value::Str(s) => vec![s.clone()],
                                    Value::Tokens(t) | Value::Strings(t) => t.clone(),
                                    _ => vec![],
                                })
                                .collect()
                        } else {
                            vec![]
                        },
                        railed: m.module.name == "RailedTransportContain",
                        unported: fields
                            .iter()
                            .map(|e| e.token.clone())
                            .filter(|t| !PORTED.contains(&t.as_str()))
                            .collect(),
                    }),
                }
            }
            "AutoHealBehavior" => {
                let kinds = table::bit_names("KindOfMaskType::parseFromINI").unwrap_or(&[]);
                ModuleData::AutoHeal {
                    tag,
                    data: rgenerals_sim::objects::AutoHealData {
                        starts_active: boolean(fields, "StartsActive", false),
                        single_burst: boolean(fields, "SingleBurst", false),
                        healing_amount: int(fields, "HealingAmount", 0),
                        healing_delay: uint(fields, "HealingDelay", u32::MAX),
                        start_healing_delay: uint(fields, "StartHealingDelay", 0),
                        radius: real(fields, "Radius", 0.0),
                        // m_kindOf starts with every bit set.
                        kind_of: flags(fields, "KindOf", kinds, kinds),
                        forbidden: flags(fields, "ForbiddenKindOf", kinds, &[]),
                        affects_whole_player: boolean(fields, "AffectsWholePlayer", false),
                        skip_self: boolean(fields, "SkipSelfForHealing", false),
                        trigger: upgrade_trigger(fields),
                    },
                }
            }
            "WeaponBonusUpdate" => {
                let kinds = table::bit_names("KindOfMaskType::parseFromINI").unwrap_or(&[]);
                ModuleData::WeaponBonus {
                    tag,
                    data: rgenerals_sim::objects::bonus::WeaponBonusData {
                        required: flags(fields, "RequiredAffectKindOf", kinds, &[]),
                        forbidden: flags(fields, "ForbiddenAffectKindOf", kinds, &[]),
                        duration: uint(fields, "BonusDuration", 0),
                        delay: uint(fields, "BonusDelay", 0),
                        range: real(fields, "BonusRange", 0.0),
                        condition: match last(fields, "BonusConditionType") {
                            Some(Value::Index(i)) => Some(*i as u32),
                            _ => None,
                        },
                    },
                }
            }
            "HordeUpdate" => {
                let kinds = table::bit_names("KindOfMaskType::parseFromINI").unwrap_or(&[]);
                ModuleData::Horde {
                    tag,
                    data: rgenerals_sim::objects::bonus::HordeData {
                        rate: uint(fields, "UpdateRate", LOGICFRAMES_PER_SECOND),
                        kind_of: flags(fields, "KindOf", kinds, &[]),
                        count: int(fields, "Count", 0),
                        radius: real(fields, "Radius", 0.0),
                        rub_off: real(fields, "RubOffRadius", 20.0),
                        allies_only: boolean(fields, "AlliesOnly", true),
                        exact_match: boolean(fields, "ExactMatch", false),
                        allowed_nationalism: boolean(fields, "AllowedNationalism", true),
                    },
                }
            }
            "ProjectileStreamUpdate" => ModuleData::ProjectileStream { tag },
            "NeutronBlastBehavior" => ModuleData::NeutronBlast {
                tag,
                data: rgenerals_sim::objects::neutron::NeutronBlastData {
                    radius: real(fields, "BlastRadius", 10.0),
                    airborne: boolean(fields, "AffectAirborne", true),
                    allies: boolean(fields, "AffectAllies", true),
                },
            },
            "MissileLauncherBuildingUpdate" => ModuleData::MissileLauncher {
                tag,
                data: rgenerals_sim::objects::launcher::LauncherData {
                    power: field_text(fields, "SpecialPowerTemplate").unwrap_or_default(),
                    open: uint(fields, "DoorOpenTime", 0),
                    wait_open: uint(fields, "DoorWaitOpenTime", 0),
                    closing: uint(fields, "DoorCloseTime", 0),
                    fx: [
                        "DoorClosedFX",
                        "DoorOpeningFX",
                        "DoorOpenFX",
                        "DoorWaitingToCloseFX",
                        "DoorClosingFX",
                    ]
                    .map(|f| field_text(fields, f).filter(|f| !f.eq_ignore_ascii_case("None"))),
                    idle_audio: field_text(fields, "DoorOpenIdleAudio")
                        .filter(|a| !a.is_empty() && !a.eq_ignore_ascii_case("NoSound")),
                },
            },
            "EMPUpdate" => ModuleData::Emp {
                tag,
                data: rgenerals_sim::objects::emp::EmpData {
                    life: uint(fields, "Lifetime", 1),
                    fade: uint(fields, "StartFadeTime", 0),
                    disabled: uint(fields, "DisabledDuration", 0),
                    radius: real(fields, "EffectRadius", 200.0),
                    spare_allies: matches!(last(fields, "DoesNotAffect"),
                        Some(Value::Flags(v)) if v.iter().any(|f| f == "ALLIES")),
                    spare_own_buildings: boolean(fields, "DoesNotAffectMyOwnBuildings", false),
                    start_scale: real(fields, "StartScale", 1.0),
                    start_color: rgb(fields, "StartColor", [1.0; 3]),
                    end_color: rgb(fields, "EndColor", [0.0; 3]),
                    sparks: field_text(fields, "DisableFXParticleSystem"),
                    sparks_per_cubic_foot: real(fields, "SparksPerCubicFoot", 0.001),
                },
            },
            "PowerPlantUpdate" => ModuleData::PowerPlant {
                tag,
                extend: uint(fields, "RodsExtendTime", 0),
            },
            "OverchargeBehavior" => ModuleData::Overcharge {
                tag,
                data: rgenerals_sim::objects::overcharge::OverchargeData {
                    drain: real(fields, "HealthPercentToDrainPerSecond", 0.0),
                    floor: real(fields, "NotAllowedWhenHealthBelowPercent", 0.0),
                },
            },
            "PropagandaTowerBehavior" => ModuleData::PropagandaTower {
                tag,
                data: rgenerals_sim::objects::bonus::PropagandaData {
                    radius: real(fields, "Radius", 1.0),
                    delay: uint(fields, "DelayBetweenUpdates", 100),
                    heal: real(fields, "HealPercentEachSecond", 0.01),
                    upgraded_heal: real(fields, "UpgradedHealPercentEachSecond", 0.02),
                    upgrade: field_text(fields, "UpgradeRequired"),
                    affects_self: boolean(fields, "AffectsSelf", false),
                    pulse_fx: field_text(fields, "PulseFX"),
                    upgraded_pulse_fx: field_text(fields, "UpgradedPulseFX"),
                },
            },
            "GrantStealthBehavior" => {
                let kinds = table::bit_names("KindOfMaskType::parseFromINI").unwrap_or(&[]);
                ModuleData::GrantStealth {
                    tag,
                    data: rgenerals_sim::objects::stealth::GrantData {
                        start_radius: real(fields, "StartRadius", 0.0),
                        final_radius: real(fields, "FinalRadius", 200.0),
                        grow_rate: real(fields, "RadiusGrowRate", 10.0),
                        // m_kindOf starts with every bit set.
                        kind_of: flags(fields, "KindOf", kinds, kinds),
                    },
                }
            }
            "MinefieldBehavior" => {
                use rgenerals_sim::objects::minefield as m;
                let names = table::names("TheRelationshipNames").unwrap_or(&[]);
                let detonated_by = flags(fields, "DetonatedBy", names, &["ENEMIES", "NEUTRAL"]);
                let bit = |name: &str, bit: u32| {
                    if detonated_by.iter().any(|d| d == name) {
                        bit
                    } else {
                        0
                    }
                };
                ModuleData::Minefield {
                    tag,
                    data: m::MineData {
                        weapon: field_text(fields, "DetonationWeapon"),
                        detonated_by: bit("ENEMIES", m::DETONATED_BY_ENEMIES)
                            | bit("NEUTRAL", m::DETONATED_BY_NEUTRAL)
                            | bit("ALLIES", m::DETONATED_BY_ALLIES),
                        stops_regen_after_creator_dies: boolean(
                            fields,
                            "StopsRegenAfterCreatorDies",
                            true,
                        ),
                        regenerates: boolean(fields, "Regenerates", false),
                        workers_detonate: boolean(fields, "WorkersDetonate", false),
                        creator_death_check_rate: uint(
                            fields,
                            "CreatorDeathCheckRate",
                            LOGICFRAMES_PER_SECOND,
                        ),
                        scoot_time: uint(fields, "ScootFromStartingPointTime", 0),
                        virtual_mines: uint(fields, "NumVirtualMines", 1),
                        repeat_detonate_move_thresh: real(fields, "RepeatDetonateMoveThresh", 1.0),
                        drain_per_second: real(
                            fields,
                            "DegenPercentPerSecondAfterCreatorDies",
                            0.0,
                        ),
                        ocl: field_text(fields, "CreationList"),
                        gravity: globals.gravity,
                    },
                }
            }
            "GenerateMinefieldBehavior" => ModuleData::GenerateMinefield {
                tag,
                data: rgenerals_sim::objects::minefield::GeneratorData {
                    mine: field_text(fields, "MineName").unwrap_or_default(),
                    upgraded_mine: field_text(fields, "UpgradedMineName").unwrap_or_default(),
                    distance: real(fields, "DistanceAroundObject", globals.minefield_distance),
                    density: real(fields, "MinesPerSquareFoot", globals.minefield_density),
                    on_death: boolean(fields, "GenerateOnlyOnDeath", false),
                    border_only: boolean(fields, "BorderOnly", true),
                    always_circular: boolean(fields, "AlwaysCircular", false),
                    upgradable: boolean(fields, "Upgradable", false),
                    smart_border: boolean(fields, "SmartBorder", false),
                    smart_border_skip_interior: boolean(fields, "SmartBorderSkipInterior", true),
                    jitter: real(fields, "RandomJitter", 0.0),
                    skip_under_structure: real(fields, "SkipIfThisMuchUnderStructure", 0.33),
                    trigger: upgrade_trigger(fields),
                    fx: field_text(fields, "GenerationFX")
                        .filter(|f| !f.eq_ignore_ascii_case("None")),
                },
            },
            // Pure upgrade modules (MODULEINTERFACE_UPGRADE only).
            name if entry.interfaces == 0x80 => ModuleData::Upgrade {
                tag,
                trigger: upgrade_trigger(fields),
                effect: match name {
                    "MaxHealthUpgrade" => rgenerals_sim::upgrade::Effect::MaxHealth {
                        add: real(fields, "AddMaxHealth", 0.0),
                        change: match last(fields, "ChangeType") {
                            Some(Value::Index(i)) => *i as u8,
                            _ => 0,
                        },
                    },
                    "ExperienceScalarUpgrade" => rgenerals_sim::upgrade::Effect::ExperienceScalar {
                        add: real(fields, "AddXPScalar", 0.0),
                    },
                    "PowerPlantUpgrade" => rgenerals_sim::upgrade::Effect::PowerPlant,
                    "WeaponSetUpgrade" => rgenerals_sim::upgrade::Effect::WeaponSet,
                    "ArmorUpgrade" => rgenerals_sim::upgrade::Effect::ArmorSet,
                    "UnpauseSpecialPowerUpgrade" => rgenerals_sim::upgrade::Effect::UnpausePower {
                        power: match last(fields, "SpecialPowerTemplate") {
                            Some(Value::Str(s)) => s.clone(),
                            Some(Value::Tokens(t)) => t.first().cloned().unwrap_or_default(),
                            _ => String::new(),
                        },
                    },
                    "ObjectCreationUpgrade" => rgenerals_sim::upgrade::Effect::ObjectCreation {
                        ocl: match last(fields, "UpgradeObject") {
                            Some(Value::Str(s)) => s.clone(),
                            Some(Value::Tokens(t)) => t.first().cloned().unwrap_or_default(),
                            _ => String::new(),
                        },
                    },
                    "CommandSetUpgrade" => rgenerals_sim::upgrade::Effect::CommandSet {
                        set: field_text(fields, "CommandSet").unwrap_or_default(),
                        trigger_alt: field_text(fields, "TriggerAlt"),
                        set_alt: field_text(fields, "CommandSetAlt"),
                    },
                    "WeaponBonusUpgrade" => rgenerals_sim::upgrade::Effect::WeaponBonus,
                    "StealthUpgrade" => rgenerals_sim::upgrade::Effect::Stealth,
                    "LocomotorSetUpgrade" => rgenerals_sim::upgrade::Effect::LocomotorSet,
                    "RadarUpgrade" => rgenerals_sim::upgrade::Effect::Radar {
                        disable_proof: boolean(fields, "DisableProof", false),
                        extend_time: thing
                            .behaviors
                            .iter()
                            .find(|b| b.module.name == "RadarUpdate")
                            .map(|b| real(&b.module.fields, "RadarExtendTime", 0.0)),
                    },
                    "GrantScienceUpgrade" => rgenerals_sim::upgrade::Effect::GrantScience {
                        science: field_text(fields, "GrantScience").unwrap_or_default(),
                    },
                    "CostModifierUpgrade" => rgenerals_sim::upgrade::Effect::CostModifier {
                        kinds: match last(fields, "EffectKindOf") {
                            Some(Value::Flags(v)) => v.clone(),
                            _ => vec![],
                        },
                        percent: real(fields, "Percentage", 0.0),
                    },
                    "SubObjectsUpgrade" => {
                        let names = |token| {
                            fields
                                .iter()
                                .filter(|e| e.token == token)
                                .flat_map(|e| match &e.value {
                                    Value::Strings(v) | Value::Tokens(v) => v.clone(),
                                    _ => vec![],
                                })
                                .collect()
                        };
                        rgenerals_sim::upgrade::Effect::SubObjects {
                            show: names("ShowSubObjects"),
                            hide: names("HideSubObjects"),
                        }
                    }
                    "PassengersFireUpgrade" => rgenerals_sim::upgrade::Effect::PassengersFire,
                    "ModelConditionUpgrade" => rgenerals_sim::upgrade::Effect::ModelCondition {
                        flag: field_text(fields, "ConditionFlag").unwrap_or_default(),
                    },
                    "ReplaceObjectUpgrade" => rgenerals_sim::upgrade::Effect::ReplaceObject {
                        object: field_text(fields, "ReplaceObject").unwrap_or_default(),
                    },
                    "StatusBitsUpgrade" => rgenerals_sim::upgrade::Effect::StatusBits {
                        set: status_flags(fields, "StatusToSet"),
                        clear: status_flags(fields, "StatusToClear"),
                    },
                    "ActiveShroudUpgrade" => rgenerals_sim::upgrade::Effect::ActiveShroud {
                        range: real(fields, "NewShroudRange", 0.0),
                    },
                    other => rgenerals_sim::upgrade::Effect::Unported {
                        name: other.to_owned(),
                    },
                },
            },
            "HelicopterSlowDeathBehavior" => ModuleData::SlowDeath {
                tag,
                data: {
                    let name = |token: &str| {
                        fields
                            .iter()
                            .rev()
                            .find(|e| e.token == token)
                            .and_then(|e| match &e.value {
                                Value::Str(s) => Some(s.clone()),
                                Value::Tokens(t) if t.len() == 1 => Some(t[0].clone()),
                                _ => None,
                            })
                    };
                    let mut data = slow_death(fields)?;
                    data.heli = Some(rgenerals_sim::objects::death::HeliDeath {
                        spiral_turn_rate: real(fields, "SpiralOrbitTurnRate", 0.0),
                        spiral_forward_speed: real(fields, "SpiralOrbitForwardSpeed", 0.0),
                        spiral_damping: real(fields, "SpiralOrbitForwardSpeedDamping", 1.0),
                        min_self_spin: real(fields, "MinSelfSpin", 0.0),
                        max_self_spin: real(fields, "MaxSelfSpin", 0.0),
                        self_spin_update_delay: real(fields, "SelfSpinUpdateDelay", 0.0),
                        self_spin_update_amount: real(fields, "SelfSpinUpdateAmount", 0.0),
                        fall_how_fast: real(fields, "FallHowFast", 0.0),
                        blade_delay: [
                            real(fields, "MinBladeFlyOffDelay", 0.0),
                            real(fields, "MaxBladeFlyOffDelay", 0.0),
                        ],
                        max_braking: real(fields, "MaxBraking", 99999.0),
                        ground_to_final: real(fields, "DelayFromGroundToFinalDeath", 0.0),
                        ocl_blade: name("OCLBlade"),
                        ocl_eject_pilot: name("OCLEjectPilot"),
                        ocl_hit_ground: name("OCLHitGround"),
                        ocl_final: name("OCLFinalBlowUp"),
                        fx: ["FXBlade", "FXHitGround", "FXFinalBlowUp"]
                            .map(|t| name(t).filter(|s| !s.eq_ignore_ascii_case("None"))),
                        blade_bone: name("BladeBoneName"),
                        blade_offset: None,
                        final_rubble: name("FinalRubbleObject"),
                    });
                    std::sync::Arc::new(data)
                },
            },
            "JetSlowDeathBehavior" => ModuleData::SlowDeath {
                tag,
                data: {
                    let name = |token: &str| {
                        fields
                            .iter()
                            .rev()
                            .find(|e| e.token == token)
                            .and_then(|e| match &e.value {
                                Value::Str(s) => Some(s.clone()),
                                Value::Tokens(t) if t.len() == 1 => Some(t[0].clone()),
                                _ => None,
                            })
                            .filter(|s| !s.eq_ignore_ascii_case("None"))
                    };
                    let mut data = slow_death(fields)?;
                    data.jet = Some(Box::new(rgenerals_sim::objects::death::JetDeath {
                        ocl_on_ground: name("OCLOnGroundDeath"),
                        ocl_initial: name("OCLInitialDeath"),
                        delay_secondary: uint(fields, "DelaySecondaryFromInitialDeath", 0),
                        ocl_secondary: name("OCLSecondary"),
                        ocl_hit_ground: name("OCLHitGround"),
                        delay_final: uint(fields, "DelayFinalBlowUpFromHitGround", 0),
                        ocl_final: name("OCLFinalBlowUp"),
                        fx: [
                            "FXOnGroundDeath",
                            "FXInitialDeath",
                            "FXSecondary",
                            "FXHitGround",
                            "FXFinalBlowUp",
                        ]
                        .map(name),
                        roll_rate: real(fields, "RollRate", 0.0),
                        roll_rate_delta: real(fields, "RollRateDelta", 1.0),
                        pitch_rate: real(fields, "PitchRate", 0.0),
                        fall_how_fast: real(fields, "FallHowFast", 0.0),
                    }));
                    std::sync::Arc::new(data)
                },
            },
            "SlowDeathBehavior" => ModuleData::SlowDeath {
                tag,
                data: std::sync::Arc::new(slow_death(fields)?),
            },
            "BattleBusSlowDeathBehavior" => ModuleData::SlowDeath {
                tag,
                data: {
                    let mut data = slow_death(fields)?;
                    let name = |token: &str| {
                        field_text(fields, token).filter(|s| !s.eq_ignore_ascii_case("None"))
                    };
                    data.bus = Some(Box::new(rgenerals_sim::objects::battle_bus::BusDeath {
                        fx_start: name("FXStartUndeath"),
                        ocl_start: name("OCLStartUndeath"),
                        fx_hit_ground: name("FXHitGround"),
                        ocl_hit_ground: name("OCLHitGround"),
                        throw_force: real(fields, "ThrowForce", 1.0),
                        passenger_damage: real(fields, "PercentDamageToPassengers", 0.0),
                        empty_delay: uint(fields, "EmptyHulkDestructionDelay", 0),
                    }));
                    std::sync::Arc::new(data)
                },
            },
            "NeutronMissileSlowDeathBehavior" => ModuleData::SlowDeath {
                tag,
                data: {
                    let mut data = slow_death(fields)?;
                    // Blast1..Blast9; the delays are parseDurationReal frames.
                    data.neutron = (1..=9)
                        .filter(|i| boolean(fields, &format!("Blast{i}Enabled"), false))
                        .map(|i| {
                            let r = |name: &str| real(fields, &format!("Blast{i}{name}"), 0.0);
                            rgenerals_sim::objects::neutron::NeutronWave {
                                delay: r("Delay"),
                                scorch_delay: r("ScorchDelay"),
                                inner: r("InnerRadius"),
                                outer: r("OuterRadius"),
                                max_damage: r("MaxDamage"),
                                min_damage: r("MinDamage"),
                                topple_speed: r("ToppleSpeed"),
                            }
                        })
                        .collect();
                    data.neutron_scorch = real(fields, "ScorchMarkSize", 0.0);
                    std::sync::Arc::new(data)
                },
            },
            "HijackerUpdate" => ModuleData::Hijacker {
                tag,
                parachute: match last(fields, "ParachuteName") {
                    Some(Value::Str(s)) => s.clone(),
                    Some(Value::Tokens(t)) => t.first().cloned().unwrap_or_default(),
                    _ => String::new(),
                },
            },
            "FirestormDynamicGeometryInfoUpdate" => ModuleData::Firestorm {
                tag,
                data: rgenerals_sim::objects::firestorm::FirestormData {
                    initial_delay: uint(fields, "InitialDelay", 0),
                    initial: [
                        real(fields, "InitialHeight", 0.0),
                        real(fields, "InitialMajorRadius", 0.0),
                        real(fields, "InitialMinorRadius", 0.0),
                    ],
                    last: [
                        real(fields, "FinalHeight", 0.0),
                        real(fields, "FinalMajorRadius", 0.0),
                        real(fields, "FinalMinorRadius", 0.0),
                    ],
                    transition: uint(fields, "TransitionTime", 1),
                    reverse: boolean(fields, "ReverseAtTransitionTime", false),
                    damage_delay: real(fields, "DelayBetweenDamageFrames", 0.0),
                    damage: real(fields, "DamageAmount", 0.0),
                    max_height: real(fields, "MaxHeightForDamage", 20.0),
                    scorch: real(fields, "ScorchSize", 0.0),
                },
            },
            "NeutronMissileUpdate" => ModuleData::NeutronMissile {
                tag,
                data: rgenerals_sim::objects::neutron::NeutronMissileData {
                    initial_dist: real(fields, "DistanceToTravelBeforeTurning", 0.0),
                    max_turn_rate: real(fields, "MaxTurnRate", 999.0),
                    forward_damping: real(fields, "ForwardDamping", 0.0),
                    relative_speed: real(fields, "RelativeSpeed", 1.0),
                    from_above: real(fields, "TargetFromDirectlyAbove", 0.0),
                    accel_factor: real(fields, "SpecialAccelFactor", 1.0),
                    special_time: uint(fields, "SpecialSpeedTime", 0),
                    special_height: real(fields, "SpecialSpeedHeight", 0.0),
                    jitter: real(fields, "SpecialJitterDistance", 0.0),
                    launch_fx: field_text(fields, "LaunchFX")
                        .filter(|f| !f.eq_ignore_ascii_case("None")),
                    ignition_fx: field_text(fields, "IgnitionFX")
                        .filter(|f| !f.eq_ignore_ascii_case("None")),
                    decal: fields.iter().any(|e| e.token == "DeliveryDecal").then(|| {
                        (
                            crate::templates::radius_decal_field(fields, "DeliveryDecal"),
                            real(fields, "DeliveryDecalRadius", 0.0),
                        )
                    }),
                },
            },
            "ActiveBody" | "StructureBody" | "ImmortalBody" | "HighlanderBody" | "UndeadBody"
            | "HiveStructureBody" => {
                use rgenerals_sim::damage_types::DamageType;
                // INI::parseDamageTypeFlags; HiveStructureBodyModuleData defaults to none.
                let damage_flags = |token: &str| -> Result<Vec<String>> {
                    if fields.iter().any(|e| e.token == token) {
                        death_flags(fields, token, &DamageType::NAMES)
                    } else {
                        Ok(vec![])
                    }
                };
                let hive = damage_flags("PropagateDamageTypesToSlavesWhenExisting")?;
                let swallow = damage_flags("SwallowDamageTypesIfSlavesNotExisting")?;
                ModuleData::ActiveBody {
                    tag,
                    max_health: real(fields, "MaxHealth", 0.0),
                    initial_health: real(fields, "InitialHealth", 0.0),
                    hive: hive
                        .iter()
                        .filter_map(|n| DamageType::from_name(n))
                        .collect(),
                    swallow: swallow
                        .iter()
                        .filter_map(|n| DamageType::from_name(n))
                        .collect(),
                    subdual: (real(fields, "SubdualDamageCap", 0.0) > 0.0).then(|| {
                        (
                            real(fields, "SubdualDamageCap", 0.0),
                            uint(fields, "SubdualDamageHealRate", 0),
                            real(fields, "SubdualDamageHealAmount", 0.0),
                        )
                    }),
                    life: match m.module.name.as_str() {
                        "ImmortalBody" => rgenerals_sim::objects::BodyLife::Immortal,
                        "HighlanderBody" => rgenerals_sim::objects::BodyLife::Highlander,
                        "UndeadBody" => rgenerals_sim::objects::BodyLife::Undead {
                            max_health: real(fields, "SecondLifeMaxHealth", 1.0),
                        },
                        _ => rgenerals_sim::objects::BodyLife::Normal,
                    },
                }
            }
            "AIUpdateInterface"
            | "DozerAIUpdate"
            | "WorkerAIUpdate"
            | "SupplyTruckAIUpdate"
            | "ChinookAIUpdate"
            | "TransportAIUpdate"
            | "HackInternetAIUpdate"
            | "DeployStyleAIUpdate"
            | "WanderAIUpdate"
            | "DeliverPayloadAIUpdate"
            | "RailedTransportAIUpdate"
            | "FlightDeckBehavior"
            | "AssaultTransportAIUpdate" => ai_update(m, fields, thing, catalog, globals, false)?,
            // A helipad helicopter's JetAIUpdate (runway jets stay stubs).
            // Helipad helicopters and runway jets (`NeedsRunway`).
            "JetAIUpdate"
                if boolean(fields, "NeedsRunway", true)
                    || thing.kind_of().iter().any(|k| k == "PRODUCED_AT_HELIPAD") =>
            {
                ai_update(m, fields, thing, catalog, globals, true)?
            }
            // Shells outside the bounded subset stay inert stubs (no weapon can use them).
            "DumbProjectileBehavior" if dumb_shell.is_some() => ModuleData::Projectile {
                tag,
                data: dumb_shell.take().unwrap(),
            },
            "InstantDeathBehavior" => {
                let count = |token: &str| {
                    fields
                        .iter()
                        .filter(|e| e.token == token)
                        .map(|e| match &e.value {
                            Value::Tokens(t) | Value::Strings(t) => t.clone(),
                            Value::Str(s) => vec![s.clone()],
                            _ => vec![],
                        })
                        .collect::<Vec<_>>()
                        .concat()
                };
                ModuleData::InstantDeath {
                    tag,
                    mux: die_mux(fields)?,
                    fx: count("FX"),
                    ocl: count("OCL"),
                    weapons: count("Weapon").len() as u32,
                }
            }
            "MissileAIUpdate" if missile_ai(thing, catalog, fields).is_some() => {
                // The AI state machine's idle entries still draw on creation.
                for _ in 0..=rgenerals_sim::ai::NESTED_IDLE_MACHINES {
                    created.push(ConstructStep::LogicInt {
                        lo: 0,
                        hi: rgenerals_sim::ai::IDLE_COUNTDOWN_DELAY as i32,
                    });
                }
                ModuleData::Missile {
                    tag,
                    data: missile_ai(thing, catalog, fields).unwrap(),
                }
            }
            name => {
                // Unported AI subclasses still build an AIStateMachine in
                // onObjectCreated: its nested attack-move machines and then the main
                // machine enter AIIdleState (one logic random draw each).
                if entry.ai {
                    for _ in 0..=rgenerals_sim::ai::NESTED_IDLE_MACHINES {
                        created.push(ConstructStep::LogicInt {
                            lo: 0,
                            hi: rgenerals_sim::ai::IDLE_COUNTDOWN_DELAY as i32,
                        });
                    }
                }
                if DELEGATED.contains(&name) {
                    use rgenerals_sim::objects::Delegate;
                    ModuleData::Delegated {
                        tag,
                        name: name.into(),
                        role: match name {
                            "SquishCollide" => Delegate::SquishCollide,
                            _ => Delegate::Data,
                        },
                    }
                } else if CLIENT_ONLY.contains(&name) {
                    ModuleData::ClientOnly {
                        tag,
                        name: name.into(),
                    }
                } else {
                    ModuleData::Stub {
                        tag,
                        name: name.into(),
                    }
                }
            }
        };
        modules.push(ModuleSpec {
            data,
            interfaces: entry.interfaces,
            phase: phase(entry.phase)?,
            construct,
            created,
            helper: false,
        });
    }
    Ok(ThingTemplate {
        name: thing.name.clone(),
        weapon_sets,
        armor_sets,
        modules,
        kind_of: thing.kind_of().to_vec(),
        // PARA_MAN comes from the model (lib.rs).
        para_man: None,
        // StealthUpdate's constructor sets CAN_STEALTH when InnateStealth (default Yes).
        can_stealth: thing.behaviors.iter().any(|m| {
            m.module.name == "StealthUpdate" && boolean(&m.module.fields, "InnateStealth", true)
        }),
        transport_slots: match thing.field("TransportSlotCount") {
            Some(Value::Int(n)) => *n,
            Some(Value::UInt(n)) => *n as i32,
            _ => 0,
        },
        crusher_level: match thing.field("CrusherLevel") {
            Some(Value::Int(n)) => *n,
            Some(Value::UInt(n)) => *n as i32,
            _ => 0,
        },
        crushable_level: match thing.field("CrushableLevel") {
            Some(Value::Int(n)) => *n,
            Some(Value::UInt(n)) => *n as i32,
            _ => 255,
        },
        fence_width: match thing.field("FenceWidth") {
            None => 0.0,
            Some(Value::Real(v)) => *v,
            _ => return Err(Error("unsupported FenceWidth".into())),
        },
        enter_guard: matches!(thing.field("EnterGuard"), Some(Value::Bool(true))),
        hijack_guard: matches!(thing.field("HijackGuard"), Some(Value::Bool(true))),
        fence_x_offset: match thing.field("FenceXOffset") {
            None => 0.0,
            Some(Value::Real(v)) => *v,
            _ => return Err(Error("unsupported FenceXOffset".into())),
        },
        vision_range: thing
            .field("VisionRange")
            .and_then(Value::real)
            .unwrap_or(0.0),
        experience: experience(thing)?,
        build_variations: match thing.field("BuildVariations") {
            Some(Value::Strings(v)) => v.clone(),
            _ => vec![],
        },
        reskinned_from: thing.reskinned_from.clone(),
        unit_fx: match thing.field("UnitSpecificFX") {
            Some(Value::Block { fields, .. }) => fields
                .iter()
                .filter_map(|e| {
                    Some((
                        e.token.clone(),
                        field_text(std::slice::from_ref(e), &e.token)?,
                    ))
                })
                .collect(),
            _ => Default::default(),
        },
        draw: crate::templates::draw(thing)?.map(|draw| rgenerals_sim::objects::DrawData {
            asset_scale: thing.field("Scale").and_then(Value::real).unwrap_or(1.0),
            ..draw
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn globals() -> Globals {
        Globals {
            base_regen_health_percent_per_second: 0.0,
            base_regen_delay: 0,
            max_tunnel_capacity: 0,
            enable_repulsors: false,
            force_idle_frames: 1,
            guard_outer_human: 0.0,
            guard_inner_human: 0.0,
            guard_outer_ai: 0.0,
            ai_dozer_bored_radius_modifier: 0.0,
            guard_inner_ai: 0.0,
            alert_range_modifier: 0.0,
            aggressive_range_modifier: 0.0,
            guard_scan_rate: 0,
            guard_return_scan_rate: 0,
            guard_chase_frames: 0,
            partition_cell_size: 0.0,
            gravity: -1.0,
            ground_stiffness: 0.5,
            supply_box_value: 100,
            attack_uses_line_of_sight: true,
            wall_height: 0.0,
            group: Default::default(),
            collide: Default::default(),
            ai_config: Default::default(),
            damage_thresholds: [0.7, 0.35],
            movement_penalty: rgenerals_sim::objects::body::BodyDamage::ReallyDamaged,
            minefield_distance: 40.0,
            minefield_density: 0.01,
        }
    }
    /// Source-derived (CrateCollide, TechBuildingBehavior): a crate's HumanOnly and
    /// ExecuteFX, and a tech building's PulseFX and PulseFXRate (a duration, in
    /// frames), as a mod sets them; no stock template does.
    #[test]
    fn crate_and_tech_building_fx_fields_parse() {
        let mut c = Catalog::empty();
        let text = "Object Box\nBehavior = MoneyCrateCollide c\nHumanOnly = Yes\nExecuteFX = FX_Box\nMoneyProvided = 50\nEnd\nEnd\nObject Tower\nBehavior = TechBuildingBehavior t\nPulseFX = FX_Pulse\nPulseFXRate = 1000\nEnd\nEnd\n";
        c.load_file(text.as_bytes(), "synthetic.ini").unwrap();
        let things = rgenerals_assets::data::objects::Things::build(&c).unwrap();
        let module = |name: &str| {
            template(&c, &globals(), things.get(name).unwrap())
                .unwrap()
                .modules
                .into_iter()
                .map(|m| m.data)
                .find(|m| {
                    matches!(
                        m,
                        ModuleData::Crate { .. } | ModuleData::TechBuilding { .. }
                    )
                })
                .unwrap()
        };
        let ModuleData::Crate { data, .. } = module("Box") else {
            panic!("crate")
        };
        assert!(data.human_only);
        assert_eq!(data.execute_fx.as_deref(), Some("FX_Box"));
        let ModuleData::TechBuilding {
            pulse_fx,
            pulse_rate,
            ..
        } = module("Tower")
        else {
            panic!("tech building")
        };
        assert_eq!(pulse_fx.as_deref(), Some("FX_Pulse"));
        assert_eq!(pulse_rate, 30);
    }
    #[test]
    fn every_generated_constructor_effect_is_ported() {
        let thing = Thing::default();
        let globals = globals();
        // Draw/client-update modules belong to the client Drawable (not built here;
        // W3DPoliceCarDraw draws from the client stream there).
        let behaviors = rgenerals_assets::data::tables::MODULES
            .iter()
            .filter(|m| m.kind == rgenerals_assets::data::table::ModuleKind::Behavior);
        for m in behaviors {
            for (class, in_phase) in m.constructors {
                let steps = constructor(class, phase(in_phase).unwrap(), &[], &thing, &globals)
                    .unwrap_or_else(|e| panic!("{}: {}", m.name, e.0));
                assert!(!steps.is_empty(), "{class}");
                if steps.iter().any(|s| {
                    matches!(
                        s,
                        ConstructStep::Wake { .. } | ConstructStep::WakeRandom { .. }
                    )
                }) {
                    assert!(
                        m.interfaces & rgenerals_sim::objects::MODULEINTERFACE_UPDATE != 0,
                        "{class}"
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod turret_tests {
    use super::*;
    /// Source-derived (TurretAIData, AIUpdateModuleData::parseTurret/parseAltTurret):
    /// `Turret` is TURRET_MAIN and `AltTurret` TURRET_ALT, each with its own slots; a
    /// block without TurretTurnRate turns at DEFAULT_TURN_RATE (0.01 rad/frame) and
    /// one without ControlledWeaponSlots controls none. TurretsLinked links both.
    #[test]
    fn main_and_alt_turrets_parse_with_original_defaults() {
        let mut c = Catalog::empty();
        let text = "Object Ship\nBehavior = AIUpdateInterface ai\nTurret\nTurretTurnRate = 180\nControlledWeaponSlots = PRIMARY\nEnd\nAltTurret\nControlledWeaponSlots = SECONDARY\nEnd\nTurretsLinked = Yes\nEnd\nEnd\nObject Bare\nBehavior = AIUpdateInterface ai\nTurret\nEnd\nEnd\nEnd\n";
        c.load_file(text.as_bytes(), "synthetic.ini").unwrap();
        let things = rgenerals_assets::data::objects::Things::build(&c).unwrap();
        let fields = |name: &str| things.get(name).unwrap().behaviors[0].module.fields.clone();
        let ship = turrets(&fields("Ship")).unwrap();
        assert_eq!(ship.len(), 2);
        assert_eq!(ship[0].controlled_slots, 0b001);
        assert_eq!(ship[1].controlled_slots, 0b010);
        assert_eq!(ship[1].turn_rate, 0.01);
        assert_eq!(ship[1].recenter_frames, 60);
        assert!(ship[0].linked && ship[1].linked, "TurretsLinked");
        let bare = turrets(&fields("Bare")).unwrap();
        assert_eq!(bare.len(), 1);
        assert_eq!(bare[0].controlled_slots, 0);
        assert_eq!(bare[0].turn_rate, 0.01);
        assert!(!bare[0].linked);
    }
}

#[cfg(test)]
mod death_tests {
    use super::*;
    #[test]
    fn source_derived_death_flags_continue_after_none_and_reset_each_line() {
        let entry = |tokens: &[&str]| Entry {
            token: "DeathTypes".into(),
            line: 1,
            value: Value::Tokens(tokens.iter().map(|s| (*s).into()).collect()),
        };
        let names = table::names("TheDeathNames").unwrap();
        assert_eq!(
            death_flags(
                &[entry(&["NONE", "+CRUSHED", "+SPLATTED"])],
                "DeathTypes",
                names
            )
            .unwrap(),
            vec!["CRUSHED", "SPLATTED"]
        );
        let normal = death_flags(
            &[entry(&["ALL", "-CRUSHED", "-SPLATTED"])],
            "DeathTypes",
            names,
        )
        .unwrap();
        assert!(normal.contains(&"NORMAL".into()) && !normal.contains(&"CRUSHED".into()));
        assert_eq!(
            death_flags(
                &[entry(&["NONE"]), entry(&["-NORMAL"])],
                "DeathTypes",
                names
            )
            .unwrap()
            .len(),
            names.len() - 1
        );
        assert!(death_flags(&[entry(&["NORMAL"])], "DeathTypes", names).is_err());
    }
}

/// Global veterancy data: GameData `WeaponBonus` lines and `HealthBonus_*`.
pub fn veterancy_rules(catalog: &Catalog) -> Result<rgenerals_sim::veterancy::Rules> {
    let conditions = table::names("TheWeaponBonusNames")
        .ok_or_else(|| Error("missing weapon bonus condition names".into()))?;
    let fields = table::names("TheWeaponBonusFieldNames")
        .ok_or_else(|| Error("missing weapon bonus field names".into()))?;
    let mut set = vec![rgenerals_sim::veterancy::Bonus::default(); conditions.len()];
    let game: Vec<Entry> = catalog
        .of_kind("GameData")
        .flat_map(|b| b.fields.iter().cloned())
        .collect();
    for e in game.iter().filter(|e| e.token == "WeaponBonus") {
        let Value::Tokens(t) = &e.value else {
            return Err(Error("unsupported GameData WeaponBonus".into()));
        };
        let (Some(condition), Some(field), 3) = (
            conditions.iter().position(|c| *c == t[0]),
            fields.iter().position(|f| *f == t[1]),
            t.len(),
        ) else {
            return Err(Error(format!("unsupported GameData WeaponBonus {t:?}")));
        };
        set[condition].0[field] = rgenerals_assets::ini::scan_percent(&t[2])?;
    }
    let bit = |name: &str| {
        conditions
            .iter()
            .position(|c| *c == name)
            .map(|i| i as u32)
            .ok_or_else(|| Error(format!("missing weapon bonus condition {name}")))
    };
    Ok(rgenerals_sim::veterancy::Rules {
        weapon_bonus: rgenerals_sim::veterancy::BonusSet(set),
        condition_bits: [bit("VETERAN")?, bit("ELITE")?, bit("HERO")?],
        health: [
            1.0,
            real(&game, "HealthBonus_Veteran", 1.0),
            real(&game, "HealthBonus_Elite", 1.0),
            real(&game, "HealthBonus_Heroic", 1.0),
        ],
        solo_health: ["Human", "AI"].map(|who| {
            ["Easy", "Normal", "Hard"]
                .map(|d| real(&game, &format!("{who}SoloPlayerHealthBonus_{d}"), 1.0))
        }),
        solo_bits: [
            [
                bit("SOLO_HUMAN_EASY")?,
                bit("SOLO_HUMAN_NORMAL")?,
                bit("SOLO_HUMAN_HARD")?,
            ],
            [
                bit("SOLO_AI_EASY")?,
                bit("SOLO_AI_NORMAL")?,
                bit("SOLO_AI_HARD")?,
            ],
        ],
    })
}
