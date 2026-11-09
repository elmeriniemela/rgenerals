//! Narrow probe projection of the shared stock-definition catalog.
//! Values come from the original FieldParse port; this module only selects the
//! Ranger probe subset and rejects anything the probe cannot represent.
use rsage_assets::data::{Catalog, Entry, ThingTemplate, Value, table};
use rsage_assets::{Error, Result};
use rsage_sim::{Definitions, armor::ArmorTable, damage_types::DamageType};

fn finite(token: &str, value: Option<f32>) -> Result<f32> {
    match value {
        Some(n) if n.is_finite() => Ok(n),
        Some(_) => Err(Error("non-finite definition value".into())),
        None => Err(Error(format!("unsupported field syntax: {token}"))),
    }
}
fn index_name(parser_names: &str, value: &Value) -> Option<&'static str> {
    let names = table::bit_names(parser_names).or_else(|| table::names(parser_names))?;
    match value {
        Value::Index(i) => names.get(*i as usize).copied(),
        _ => None,
    }
}
/// The one set whose Conditions are None (WeaponSet/ArmorSet).
fn default_set<'a>(sets: &'a [Vec<Entry>], kind: &str) -> Result<&'a [Entry]> {
    let found: Vec<_> = sets
        .iter()
        .filter(|set| {
            // An omitted Conditions line is the empty mask too.
            let mut conditions = set.iter().filter(|e| e.token == "Conditions").peekable();
            conditions.peek().is_none()
                || conditions.any(|e| {
                    matches!(&e.value, Value::Flags(f) if f.len() == 1
                        && f[0].eq_ignore_ascii_case("NONE"))
                })
        })
        .collect();
    if found.len() != 1 {
        return Err(Error(format!("expected one unconditional {kind}")));
    }
    Ok(found[0])
}
/// Behavior lines of the object's own definition, as "Name Tag" in file order.
pub(crate) fn declared_behaviors(catalog: &Catalog, unit: &str) -> Vec<String> {
    fn walk(entries: &[Entry], out: &mut Vec<String>) {
        for e in entries {
            match &e.value {
                Value::Module(m) if e.token == "Behavior" => {
                    out.push(format!("{} {}", m.name, m.tag))
                }
                Value::Block { fields, .. } => walk(fields, out),
                _ => {}
            }
        }
    }
    let mut out = vec![];
    for block in catalog.definitions("Object", unit) {
        walk(&block.fields, &mut out);
    }
    out
}

/// A turreted vehicle the ported turret AI can drive: one Turret block with only
/// the supported fields and exactly one weapon set holding a lone PRIMARY gun.
/// The ported TurretAIData fields: yaw, pitch and idle scans.
pub(crate) fn supported_turret_fields(fields: &[Entry]) -> bool {
    fields.iter().all(|e| {
        matches!(
            e.token.as_str(),
            "TurretTurnRate"
                | "RecenterTime"
                | "ControlledWeaponSlots"
                | "TurretPitchRate"
                | "AllowsPitch"
                | "FirePitch"
                | "NaturalTurretPitch"
                | "NaturalTurretAngle"
                | "FiresWhileTurning"
                | "InitiallyDisabled"
                | "TurretFireAngleSweep"
                | "TurretSweepSpeedModifier"
                | "MinPhysicalPitch"
                | "GroundUnitPitch"
                | "MinIdleScanInterval"
                | "MaxIdleScanInterval"
                | "MinIdleScanAngle"
                | "MaxIdleScanAngle"
        )
    })
}

pub(crate) fn single_gun_turret(template: &ThingTemplate) -> bool {
    let turrets: Vec<_> = template
        .behaviors
        .iter()
        .flat_map(|m| &m.module.fields)
        .filter(|e| matches!(e.token.as_str(), "Turret" | "AltTurret"))
        .collect();
    let [turret] = turrets.as_slice() else {
        return false;
    };
    let Value::Block { fields, .. } = &turret.value else {
        return false;
    };
    turret.token == "Turret"
        && ["TurretTurnRate", "ControlledWeaponSlots"]
            .iter()
            .all(|t| fields.iter().any(|e| e.token == *t))
        && supported_turret_fields(fields)
        // Conditioned sets (upgrades) are never selected: nothing ported sets their flags.
        // Only the PRIMARY weapon fires; other slots join weapon choice.
        && default_set(&template.weapon_sets, "WeaponSet")
            .is_ok_and(|set| set.iter().any(|e| matches!(&e.value, Value::Slot(0, _))))
}

pub fn load_named(
    catalog: &Catalog,
    template: &ThingTemplate,
    positioned: bool,
) -> Result<Definitions> {
    let unit = template.name.as_str();
    let default_humvee = unit == "AmericaVehicleHumvee";
    if positioned
        && template.behaviors.iter().any(|m| {
            m.module
                .fields
                .iter()
                .any(|e| matches!(e.token.as_str(), "Turret" | "AltTurret"))
        })
        && !default_humvee
        && !single_gun_turret(template)
    {
        return Err(Error("turret aiming/weapon selection unsupported".into()));
    }

    let bodies: Vec<_> = template
        .behaviors
        .iter()
        .filter(|m| m.interfaces & table::MODULEINTERFACE_BODY != 0)
        .collect();
    // StructureBody is an ActiveBody that also remembers its builder.
    if bodies.len() != 1
        || !matches!(
            bodies[0].module.name.as_str(),
            "ActiveBody"
                | "StructureBody"
                | "HiveStructureBody"
                | "ImmortalBody"
                | "HighlanderBody"
                | "UndeadBody"
        )
    {
        return Err(Error("probe requires one ActiveBody".into()));
    }
    let mut max_health = None;
    let mut initial_health = None;
    for e in &bodies[0].module.fields {
        match e.token.as_str() {
            "MaxHealth" => max_health = Some(finite(&e.token, e.value.real())?),
            "InitialHealth" => initial_health = Some(finite(&e.token, e.value.real())?),
            // Subdual damage and the hive's slave propagation do not change firing.
            "SubdualDamageCap"
            | "SubdualDamageHealRate"
            | "SubdualDamageHealAmount"
            | "PropagateDamageTypesToSlavesWhenExisting"
            | "SwallowDamageTypesIfSlavesNotExisting"
            | "SecondLifeMaxHealth"
            | "SwarmDamageTypes" => {}
            _ => return Err(Error(format!("unsupported ActiveBody field: {}", e.token))),
        }
    }
    let weapon_set = default_set(&template.weapon_sets, "WeaponSet")?;
    // ShareWeaponReloadTime only links slots that fire; only PRIMARY fires here.
    if weapon_set.iter().any(|e| {
        !matches!(
            e.token.as_str(),
            "Conditions"
                | "Weapon"
                | "AutoChooseSources"
                | "PreferredAgainst"
                | "ShareWeaponReloadTime"
                | "WeaponLockSharedAcrossSets"
        )
    }) {
        return Err(Error("unsupported unconditional WeaponSet field".into()));
    }
    let weapons: Vec<_> = weapon_set
        .iter()
        .filter(|e| {
            e.token == "Weapon"
                && !matches!(&e.value, Value::Slot(_, n) if n.eq_ignore_ascii_case("None"))
        })
        .collect();
    // The PRIMARY weapon is fired; other slots only take part in weapon choice.
    let weapon = weapons
        .iter()
        .find_map(|e| match &e.value {
            Value::Slot(0, name) => Some(name.clone()),
            _ => None,
        })
        .ok_or_else(|| Error("probe needs a primary weapon".into()))?;
    let others: Vec<(usize, String)> = weapons
        .iter()
        .filter_map(|e| match &e.value {
            Value::Slot(slot, name) if (1..3).contains(slot) => {
                Some((*slot as usize, name.clone()))
            }
            _ => None,
        })
        .collect();
    let armor_set = default_set(&template.armor_sets, "ArmorSet")?;
    if armor_set
        .iter()
        .any(|e| !matches!(e.token.as_str(), "Conditions" | "Armor" | "DamageFX"))
    {
        return Err(Error("unsupported unconditional ArmorSet field".into()));
    }
    let armors: Vec<_> = armor_set.iter().filter(|e| e.token == "Armor").collect();
    let armor = match armors.as_slice() {
        [
            Entry {
                value: Value::Str(name),
                ..
            },
        ] => name.clone(),
        _ => return Err(Error("probe requires one armor".into())),
    };
    let one = |kind: &str, name: &str| -> Result<Vec<Entry>> {
        match catalog.definitions(kind, name).as_slice() {
            [block] => Ok(block.fields.clone()),
            _ => Err(Error(format!("expected one {kind} {name}"))),
        }
    };
    let mut d = Definitions {
        unit: unit.into(),
        weapon: weapon.clone(),
        armor: armor.clone(),
        max_health: max_health.ok_or_else(|| Error("missing MaxHealth".into()))?,
        initial_health: initial_health.ok_or_else(|| Error("missing InitialHealth".into()))?,
        damage: 0.0,
        damage_type: DamageType::Explosion,
        armor_table: load_armor(catalog, &armor)?,
        delay_frames: 0,
        reload_frames: 0,
        clip_size: 0,
        pre_attack_delay: 0,
        pre_attack_per_clip: false,
        pre_attack_per_attack: false,
        request_assist_range: 0.0,
        death_type: "NORMAL".into(),
        weapon_slots: None,
        projectile: None,
        blast: None,
        blast_at_self: false,
        delay_max: 0,
        bonus: None,
        anti: rsage_sim::weapon_set::ANTI_GROUND,
        range: None,
        auto_reload_when_idle: 0,
        aim_delta: 0.0,
        return_to_base: false,
        damage_status: None,
        extra_weapons: [None, None],
        weapon_lock_shared: weapon_set
            .iter()
            .rev()
            .find(|e| e.token == "WeaponLockSharedAcrossSets")
            .is_some_and(|e| matches!(e.value, Value::Bool(true))),
        reload_time_shared: weapon_set
            .iter()
            .rev()
            .find(|e| e.token == "ShareWeaponReloadTime")
            .is_some_and(|e| matches!(e.value, Value::Bool(true))),
        attack_garrisoned: false,
        excluded_modules: declared_behaviors(catalog, unit),
    };
    apply_weapon(template, &one("Weapon", &weapon)?, positioned, &mut d)?;
    // Other slots fire too when their whole weapon is in the ported subset; otherwise
    // they only take part in weapon choice.
    for (slot, name) in &others {
        let mut w = d.clone();
        w.damage = 0.0;
        w.damage_type = DamageType::Explosion;
        w.delay_frames = 0;
        w.reload_frames = 0;
        w.clip_size = 0;
        w.pre_attack_delay = 0;
        w.pre_attack_per_clip = false;
        w.pre_attack_per_attack = false;
        w.request_assist_range = 0.0;
        w.death_type = "NORMAL".into();
        w.projectile = None;
        w.blast = None;
        w.blast_at_self = false;
        w.delay_max = 0;
        w.bonus = None;
        w.anti = rsage_sim::weapon_set::ANTI_GROUND;
        w.range = None;
        w.auto_reload_when_idle = 0;
        w.aim_delta = 0.0;
        w.return_to_base = false;
        w.damage_status = None;
        w.attack_garrisoned = false;
        w.weapon = name.clone();
        if apply_weapon(template, &one("Weapon", name)?, positioned, &mut w).is_ok()
            && w.damage_type.supported_health_damage()
            && w.damage > 0.0
        {
            d.extra_weapons[*slot - 1] = Some(rsage_sim::SlotWeapon::of(&w));
        }
    }
    if !others.is_empty() {
        use rsage_sim::weapon_set::{ANTI_AIRBORNE_INFANTRY, ANTI_AIRBORNE_VEHICLE, Candidate};
        // WeaponTemplateSet per-slot AutoChooseSources and PreferredAgainst.
        let slot_tokens = |token: &str, slot: usize| -> Option<Vec<String>> {
            let names = table::names("TheWeaponSlotTypeNames")?;
            weapon_set.iter().rev().find_map(|e| match &e.value {
                Value::Tokens(t)
                    if e.token == token
                        && t.first().map(String::as_str) == names.get(slot).copied() =>
                {
                    Some(t[1..].to_vec())
                }
                _ => None,
            })
        };
        let auto_choose = |slot: usize| -> Result<u32> {
            let Some(tokens) = slot_tokens("AutoChooseSources", slot) else {
                return Ok(u32::MAX);
            };
            let names = table::names("TheCommandSourceMaskNames").unwrap_or_default();
            let mut mask = 0;
            for t in &tokens {
                if t.eq_ignore_ascii_case("NONE") {
                    mask = 0;
                    continue;
                }
                let bit = names
                    .iter()
                    .position(|n| n == t)
                    .ok_or_else(|| Error(format!("unsupported AutoChooseSources {t}")))?;
                mask |= 1 << bit;
            }
            Ok(mask)
        };
        let candidate = |name: &str, slot: usize| -> Result<Candidate> {
            let fields = one("Weapon", name)?;
            let get_bool = |token: &str| {
                fields
                    .iter()
                    .rev()
                    .find(|e| e.token == token)
                    .and_then(|e| match e.value {
                        Value::Bool(value) => Some(value),
                        _ => None,
                    })
            };
            let damage = fields
                .iter()
                .rev()
                .find(|e| e.token == "PrimaryDamage")
                .and_then(|e| e.value.real())
                .unwrap_or(0.0);
            let damage_type = fields
                .iter()
                .rev()
                .find(|e| e.token == "DamageType")
                .and_then(|e| index_name("DamageTypeFlags::parseFromINI", &e.value))
                .and_then(DamageType::from_name)
                .unwrap_or(DamageType::Explosion);
            Ok(Candidate {
                damage,
                damage_type,
                anti_ground: get_bool("AntiGround").unwrap_or(true),
                anti_air: get_bool("AntiAirborneVehicle").unwrap_or(false)
                    || get_bool("AntiAirborneInfantry").unwrap_or(false),
                auto_choose: auto_choose(slot)?,
                preferred: slot_tokens("PreferredAgainst", slot).unwrap_or_default(),
                attack_garrisoned: get_bool("AllowAttackGarrisonedBldgs").unwrap_or(false),
            })
        };
        let mut slots: [Option<Candidate>; 3] = Default::default();
        slots[0] = Some(Candidate {
            damage: d.damage,
            damage_type: d.damage_type,
            anti_ground: d.anti & rsage_sim::weapon_set::ANTI_GROUND != 0,
            anti_air: d.anti & (ANTI_AIRBORNE_VEHICLE | ANTI_AIRBORNE_INFANTRY) != 0,
            auto_choose: auto_choose(0)?,
            preferred: slot_tokens("PreferredAgainst", 0).unwrap_or_default(),
            attack_garrisoned: d.attack_garrisoned,
        });
        for (slot, name) in &others {
            slots[*slot] = Some(candidate(name, *slot)?);
        }
        d.weapon_slots = Some(slots);
    }
    if !d.damage_type.supported_health_damage() {
        return Err(Error(format!(
            "unsupported ActiveBody damage type {:?}",
            d.damage_type
        )));
    }
    if positioned {
        let geometry = index_name(
            "GeometryNames",
            template.field("Geometry").unwrap_or(&Value::Int(-1)),
        );
        let major = finite(
            "GeometryMajorRadius",
            template.field("GeometryMajorRadius").and_then(Value::real),
        )?;
        let radius = match geometry {
            Some("CYLINDER") => major,
            Some("BOX") => {
                let minor = finite(
                    "GeometryMinorRadius",
                    template.field("GeometryMinorRadius").and_then(Value::real),
                )?;
                (major * major + minor * minor).sqrt()
            }
            _ => return Err(Error("range probe supports stock cylinder/box only".into())),
        };
        d.range
            .as_mut()
            .ok_or_else(|| Error("missing AttackRange".into()))?
            .bounding_circle_radius = radius;
        for w in d.extra_weapons.iter_mut().flatten() {
            if let Some(r) = &mut w.range {
                r.bounding_circle_radius = radius;
            }
        }
        // Original WeaponTemplate constructor default minimum range is zero.
    }
    d.validate().map_err(Error)?;
    Ok(d)
}

/// Full default ArmorSet table, independent of whether the weapon is supported.
/// An unrepresentable set remains an explicit unsupported boundary.
pub fn default_armor(catalog: &Catalog, template: &ThingTemplate) -> Result<ArmorTable> {
    let set = default_set(&template.armor_sets, "ArmorSet")?;
    let armors: Vec<_> = set.iter().filter(|e| e.token == "Armor").collect();
    let [
        Entry {
            value: Value::Str(name),
            ..
        },
    ] = armors.as_slice()
    else {
        return Err(Error("expected one default armor".into()));
    };
    load_armor(catalog, name)
}
/// The `SECOND_LIFE` ArmorSet of an UndeadBody's template.
pub fn second_life_armor(catalog: &Catalog, template: &ThingTemplate) -> Option<ArmorTable> {
    let set = template.armor_sets.iter().find(|set| {
        set.iter().any(|e| {
            e.token == "Conditions"
                && matches!(&e.value, Value::Flags(f) if f.iter().any(|n| n == "SECOND_LIFE"))
        })
    })?;
    let name = set.iter().find_map(|e| match (&e.token[..], &e.value) {
        ("Armor", Value::Str(name)) => Some(name),
        _ => None,
    })?;
    load_armor(catalog, name).ok()
}
/// One weapon template's fields into the flattened weapon part of `d` (the primary
/// weapon, or a scratch copy for another slot).
fn apply_weapon(
    template: &ThingTemplate,
    fields: &[Entry],
    positioned: bool,
    d: &mut Definitions,
) -> Result<()> {
    // Projectile weapons: the shell and its detonation parameters.
    let mut projectile_name = None;
    let (mut primary_radius, mut secondary_radius, mut secondary_damage) = (0.0, 0.0, 0.0);
    let (mut scatter, mut scatter_infantry, mut speed) = (0.0, 0.0, None);
    let (mut min_pitch, mut max_pitch) = (-std::f32::consts::PI, std::f32::consts::PI);
    let mut detonation_ocl = None;
    let (mut collide_mask, mut affects) = (
        rsage_sim::projectile::COLLIDE_STRUCTURES,
        rsage_sim::projectile::AFFECTS_ALLIES
            | rsage_sim::projectile::AFFECTS_ENEMIES
            | rsage_sim::projectile::AFFECTS_NEUTRALS,
    );
    for e in fields {
        let v = &e.value;
        match e.token.as_str() {
            "PrimaryDamage" => d.damage = finite(&e.token, v.real())?,
            "DelayBetweenShots" => match v {
                Value::Ints(f) if f.len() == 2 && f[0] <= f[1] && f[0] >= 0 => {
                    d.delay_frames = f[0] as u32;
                    d.delay_max = f[1] as u32;
                }
                _ => return Err(Error("unsupported DelayBetweenShots range".into())),
            },
            "ClipReloadTime" => match v {
                Value::UInt(frames) => d.reload_frames = *frames,
                _ => return Err(Error("unsupported ClipReloadTime".into())),
            },
            "ClipSize" => match v {
                Value::Int(n) if *n >= 0 => d.clip_size = *n as u32,
                _ => return Err(Error("unsupported ClipSize".into())),
            },
            "DamageType" => {
                d.damage_type = index_name("DamageTypeFlags::parseFromINI", v)
                    .and_then(DamageType::from_name)
                    .ok_or_else(|| Error("invalid DamageType".into()))?;
            }
            "DeathType" => {
                d.death_type = index_name("TheDeathNames", v)
                    .ok_or_else(|| Error("invalid DeathType".into()))?
                    .to_owned();
            }
            "ProjectileObject" => match v.str() {
                Some(s) if s.eq_ignore_ascii_case("NONE") => {}
                Some(s) => projectile_name = Some(s.to_owned()),
                None => return Err(Error(format!("unsupported projectile/death: {}", e.token))),
            },
            "PrimaryDamageRadius" => primary_radius = finite(&e.token, v.real())?,
            "SecondaryDamage" => secondary_damage = finite(&e.token, v.real())?,
            "SecondaryDamageRadius" => secondary_radius = finite(&e.token, v.real())?,
            "ScatterRadius" => scatter = finite(&e.token, v.real())?,
            "ScatterRadiusVsInfantry" => scatter_infantry = finite(&e.token, v.real())?,
            "MinTargetPitch" => min_pitch = finite(&e.token, v.real())?,
            "MaxTargetPitch" => max_pitch = finite(&e.token, v.real())?,
            "ProjectileCollidesWith" => {
                let Value::Flags(names) = v else {
                    return Err(Error("unsupported ProjectileCollidesWith".into()));
                };
                collide_mask = 0;
                for name in names {
                    collide_mask |= match name.as_str() {
                        "ALLIES" => rsage_sim::projectile::COLLIDE_ALLIES,
                        "ENEMIES" => rsage_sim::projectile::COLLIDE_ENEMIES,
                        "STRUCTURES" => rsage_sim::projectile::COLLIDE_STRUCTURES,
                        "SHRUBBERY" => rsage_sim::projectile::COLLIDE_SHRUBBERY,
                        "PROJECTILES" => rsage_sim::projectile::COLLIDE_PROJECTILE,
                        "WALLS" => rsage_sim::projectile::COLLIDE_WALLS,
                        "SMALL_MISSILES" => rsage_sim::projectile::COLLIDE_SMALL_MISSILES,
                        "BALLISTIC_MISSILES" => rsage_sim::projectile::COLLIDE_BALLISTIC_MISSILES,
                        "CONTROLLED_STRUCTURES" => {
                            rsage_sim::projectile::COLLIDE_CONTROLLED_STRUCTURES
                        }
                        other => {
                            return Err(Error(format!("unsupported projectile collision {other}")));
                        }
                    };
                }
            }
            "RadiusDamageAffects" => {
                let Value::Flags(names) = v else {
                    return Err(Error("unsupported RadiusDamageAffects".into()));
                };
                affects = 0;
                for name in names {
                    affects |= match name.as_str() {
                        "ALLIES" => rsage_sim::projectile::AFFECTS_ALLIES,
                        "ENEMIES" => rsage_sim::projectile::AFFECTS_ENEMIES,
                        "NEUTRALS" => rsage_sim::projectile::AFFECTS_NEUTRALS,
                        "SELF" => rsage_sim::projectile::AFFECTS_SELF,
                        "NOT_SIMILAR" => rsage_sim::projectile::AFFECTS_NOT_SIMILAR,
                        "SUICIDE" => rsage_sim::projectile::AFFECTS_KILLS_SELF,
                        "NOT_AIRBORNE" => rsage_sim::projectile::AFFECTS_NOT_AIRBORNE,
                        other => return Err(Error(format!("unsupported damage affects {other}"))),
                    };
                }
            }
            "PreAttackDelay" => {
                let frames = match v {
                    Value::UInt(x) => *x,
                    _ => return Err(Error(format!("unsupported {}", e.token))),
                };
                // Only the turret FIRE state calls preFireCurrentWeapon in the port;
                // an unturreted weapon fires without the aiming pause.
                d.pre_attack_delay = if single_gun_turret(template) {
                    frames
                } else {
                    0
                };
            }
            "PreAttackType" => match index_name("TheWeaponPrefireNames", v) {
                Some("PER_SHOT") => {
                    (d.pre_attack_per_clip, d.pre_attack_per_attack) = (false, false)
                }
                Some("PER_CLIP") => {
                    (d.pre_attack_per_clip, d.pre_attack_per_attack) = (true, false)
                }
                Some("PER_ATTACK") => {
                    (d.pre_attack_per_clip, d.pre_attack_per_attack) = (false, true)
                }
                _ => return Err(Error(format!("unsupported {}", e.token))),
            },
            // The default of one shot per barrel keeps the first barrel (see PROJECTILE.md).
            "ShotsPerBarrel" => {
                if !matches!(v, Value::Int(1)) {
                    return Err(Error(format!("unsupported {}", e.token)));
                }
            }
            // Client-side recoil / FX / exhaust particles only.
            "WeaponRecoil"
            | "ProjectileDetonationFX"
            | "ProjectileExhaust"
            | "VeterancyProjectileExhaust" => {}
            // Waypoint attacks are not ported; the flag only matters to them.
            "CapableOfFollowingWaypoints" => {}
            "AttackRange" => {
                let value = finite(&e.token, v.real())?;
                if value <= 0.0 {
                    return Err(Error("invalid attack range".into()));
                }
                if positioned {
                    d.range
                        .get_or_insert(rsage_sim::geometry::RangeDefinition {
                            attack_range: value,
                            minimum_range: 0.0,
                            bounding_circle_radius: 0.0,
                        })
                        .attack_range = value;
                }
            }
            "MinimumAttackRange" => {
                let value = finite(&e.token, v.real())?;
                if value < 0.0 {
                    return Err(Error("invalid minimum attack range".into()));
                }
                if positioned {
                    d.range
                        .get_or_insert(rsage_sim::geometry::RangeDefinition {
                            attack_range: 0.0,
                            minimum_range: 0.0,
                            bounding_circle_radius: 0.0,
                        })
                        .minimum_range = value;
                }
            }
            "WeaponSpeed" => {
                let value = finite(&e.token, v.real())?;
                if value < 0.0 {
                    return Err(Error("invalid range/speed".into()));
                }
                // A zero speed is the original's instant delivery.
                speed = (value > 0.0).then_some(value);
            }
            "DamageDealtAtSelfPosition" => d.blast_at_self = matches!(v, Value::Bool(true)),
            "ProjectileDetonationOCL" => detonation_ocl = v.str().map(str::to_owned),
            "AcceptableAimDelta" => d.aim_delta = finite(&e.token, v.real())?,
            "AutoReloadWhenIdle" => match v {
                Value::UInt(frames) => d.auto_reload_when_idle = *frames,
                _ => return Err(Error(format!("unsupported {}", e.token))),
            },
            "DamageStatusType" => {
                d.damage_status =
                    index_name("ObjectStatusMaskType::parseSingleBitFromINI", v).map(str::to_owned)
            }
            "AutoReloadsClip" => match index_name("TheWeaponReloadNames", v) {
                Some("YES") => d.return_to_base = false,
                Some("RETURN_TO_BASE") => d.return_to_base = true,
                // No reload at all behaves as an empty clip nothing refills.
                Some("NO") => d.return_to_base = true,
                _ => return Err(Error("manual reload unsupported".into())),
            },
            "AntiGround"
            | "AntiAirborneVehicle"
            | "AntiAirborneInfantry"
            | "AntiProjectile"
            | "AntiSmallMissile"
            | "AntiMine"
            | "AntiParachute"
            | "AntiBallisticMissile" => {
                let Value::Bool(on) = v else {
                    return Err(Error(format!("unsupported {}", e.token)));
                };
                use rsage_sim::weapon_set as w;
                let bit = match e.token.as_str() {
                    "AntiGround" => w::ANTI_GROUND,
                    "AntiAirborneVehicle" => w::ANTI_AIRBORNE_VEHICLE,
                    "AntiAirborneInfantry" => w::ANTI_AIRBORNE_INFANTRY,
                    "AntiProjectile" => w::ANTI_PROJECTILE,
                    "AntiSmallMissile" => w::ANTI_SMALL_MISSILE,
                    "AntiMine" => w::ANTI_MINE,
                    "AntiParachute" => w::ANTI_PARACHUTE,
                    _ => w::ANTI_BALLISTIC_MISSILE,
                };
                d.anti = if *on { d.anti | bit } else { d.anti & !bit };
            }
            "WeaponBonus" => {
                let Value::Tokens(t) = v else { unreachable!() };
                let conditions = table::names("TheWeaponBonusNames").unwrap_or_default();
                let fields = table::names("TheWeaponBonusFieldNames").unwrap_or_default();
                let (Some(condition), Some(field), 3) = (
                    conditions.iter().position(|c| *c == t[0]),
                    fields.iter().position(|f| *f == t[1]),
                    t.len(),
                ) else {
                    return Err(Error(format!("unsupported bonus: {t:?}")));
                };
                // WeaponBonusSet::parseWeaponBonusSet: each line sets one field.
                let table = d.bonus.get_or_insert_with(|| {
                    rsage_sim::veterancy::BonusSet(vec![Default::default(); conditions.len()])
                });
                table.0[condition].0[field] = rsage_assets::ini::scan_percent(&t[2])?;
            }
            // Presentation, or status effects with no ported reaction yet.
            "FireFX"
            | "VeterancyFireFX"
            | "FireSound"
            | "FireSoundLoopTime"
            | "ShowsAmmoPips"
            | "LaserName"
            | "LaserBoneName"
            | "ProjectileStreamName"
            | "ContinueAttackRange"
            | "MinWeaponSpeed"
            | "ScaleWeaponSpeed"
            | "HitStoredTarget"
            | "SuspendFXDelay"
            | "HistoricBonusTime"
            | "HistoricBonusRadius"
            | "HistoricBonusCount"
            | "HistoricBonusWeapon"
            | "ShockWaveAmount"
            | "ShockWaveRadius"
            | "ShockWaveTaperOff"
            | "MissileCallsOnDie"
            | "ScatterTarget"
            | "ScatterTargetScalar"
            | "ScatterLength"
            | "LeechRangeWeapon"
            | "ContinuousFireOne"
            | "ContinuousFireTwo"
            | "ContinuousFireCoast" => {}
            "RequestAssistRange" => d.request_assist_range = finite(&e.token, v.real())?,
            "AllowAttackGarrisonedBldgs" => d.attack_garrisoned = matches!(v, Value::Bool(true)),
            _ => return Err(Error(format!("unsupported weapon field {}", e.token))),
        }
    }
    match projectile_name {
        Some(template) => {
            if primary_radius < 0.0
                || secondary_radius < 0.0
                || scatter < 0.0
                || scatter_infantry < 0.0
            {
                return Err(Error("invalid projectile weapon radius".into()));
            }
            d.projectile = Some(rsage_sim::projectile::Weapon {
                template,
                // WeaponTemplate's "effectively instant" default.
                speed: speed.unwrap_or(999_999.0),
                scatter,
                scatter_infantry,
                primary_radius,
                secondary_radius,
                secondary_damage,
                collide_mask,
                affects,
                pitch: (min_pitch > -std::f32::consts::PI || max_pitch < std::f32::consts::PI)
                    .then_some([min_pitch, max_pitch]),
                detonation_ocl,
            });
        }
        None => {
            // dealDamageInternal without a projectile: the radius at the victim or the
            // weapon's own position, and SUICIDE's end of the source.
            if primary_radius > 0.0
                || secondary_radius > 0.0
                || affects & rsage_sim::projectile::AFFECTS_KILLS_SELF != 0
            {
                d.blast = Some(rsage_sim::projectile::Weapon {
                    template: String::new(),
                    speed: 0.0,
                    scatter: 0.0,
                    scatter_infantry: 0.0,
                    primary_radius,
                    secondary_radius,
                    secondary_damage,
                    collide_mask: 0,
                    affects,
                    pitch: None,
                    detonation_ocl: None,
                });
            }
        }
    }
    Ok(())
}

/// A weapon fired by name, unless it launches a projectile or has unported data.
pub fn temp_weapon(
    catalog: &Catalog,
    name: &str,
) -> Option<rsage_sim::objects::payload::TempWeapon> {
    let blocks = catalog.definitions("Weapon", name);
    let block = blocks.last()?;
    let last = |token: &str| block.fields.iter().rev().find(|e| e.token == token);
    let real = |token: &str| last(token).and_then(|e| e.value.real()).unwrap_or(0.0);
    let frames = |token: &str| match last(token).map(|e| &e.value) {
        Some(Value::UInt(v)) => *v,
        _ => 0,
    };
    if last("ProjectileObject")
        .and_then(|e| e.value.str())
        .is_some_and(|s| !s.eq_ignore_ascii_case("NONE"))
    {
        return None;
    }
    let damage_type = last("DamageType")
        .and_then(|e| index_name("DamageTypeFlags::parseFromINI", &e.value))
        .and_then(DamageType::from_name)?;
    let death_type = last("DeathType")
        .and_then(|e| index_name("TheDeathNames", &e.value))
        .unwrap_or("NORMAL")
        .to_owned();
    use rsage_sim::projectile as p;
    use rsage_sim::weapon_set as w;
    let affects = match last("RadiusDamageAffects").map(|e| &e.value) {
        Some(Value::Flags(names)) => names.iter().fold(0, |bits, name| {
            bits | match name.as_str() {
                "ALLIES" => p::AFFECTS_ALLIES,
                "ENEMIES" => p::AFFECTS_ENEMIES,
                "NEUTRALS" => p::AFFECTS_NEUTRALS,
                "SELF" => p::AFFECTS_SELF,
                "NOT_SIMILAR" => p::AFFECTS_NOT_SIMILAR,
                _ => 0,
            }
        }),
        _ => p::AFFECTS_ALLIES | p::AFFECTS_ENEMIES | p::AFFECTS_NEUTRALS,
    };
    Some(rsage_sim::objects::payload::TempWeapon {
        damage: real("PrimaryDamage"),
        damage_type,
        death_type,
        primary_radius: real("PrimaryDamageRadius"),
        secondary_radius: real("SecondaryDamageRadius"),
        secondary_damage: real("SecondaryDamage"),
        affects,
        delay_frames: frames("DelayBetweenShots"),
        clip_size: match last("ClipSize").map(|e| &e.value) {
            Some(Value::Int(n)) => (*n).max(0) as u32,
            _ => 0,
        },
        reload_frames: frames("ClipReloadTime"),
        attack_range: real("AttackRange"),
        anti: block.fields.iter().fold(w::ANTI_GROUND, |anti, e| {
            let bit = match e.token.as_str() {
                "AntiGround" => w::ANTI_GROUND,
                "AntiAirborneVehicle" => w::ANTI_AIRBORNE_VEHICLE,
                "AntiAirborneInfantry" => w::ANTI_AIRBORNE_INFANTRY,
                "AntiProjectile" => w::ANTI_PROJECTILE,
                "AntiSmallMissile" => w::ANTI_SMALL_MISSILE,
                "AntiMine" => w::ANTI_MINE,
                "AntiParachute" => w::ANTI_PARACHUTE,
                "AntiBallisticMissile" => w::ANTI_BALLISTIC_MISSILE,
                _ => return anti,
            };
            match e.value {
                Value::Bool(true) => anti | bit,
                _ => anti & !bit,
            }
        }),
    })
}

fn load_armor(catalog: &Catalog, name: &str) -> Result<ArmorTable> {
    let blocks = catalog.definitions("Armor", name);
    let [block] = blocks.as_slice() else {
        return Err(Error(format!("expected one Armor {name}")));
    };
    let mut armor = ArmorTable::default();
    for e in &block.fields {
        let Value::Keyed(damage, value) = &e.value else {
            return Err(Error("unsupported armor field".into()));
        };
        armor.set(damage, *value).map_err(Error)?;
    }
    Ok(armor)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsage_assets::data::Things;
    fn catalog(kind: Option<&str>, armor: &str, extra: &str) -> (Catalog, ThingTemplate) {
        let mut c = Catalog::empty();
        let damage = kind
            .map(|s| format!("DamageType = {s}\n"))
            .unwrap_or_default();
        let text = format!(
            "Object Test\nBody = ActiveBody body\nMaxHealth = 100\nInitialHealth = 100\nEnd\nBehavior = AIUpdateInterface ai\n{extra}\nEnd\nWeaponSet\nConditions = None\nWeapon = PRIMARY gun\nEnd\nArmorSet\nConditions = None\nArmor = armor\nEnd\nGeometry = CYLINDER\nGeometryMajorRadius = 2\nEnd\nWeapon gun\nPrimaryDamage = 8\n{damage}AttackRange = 100\nEnd\nArmor armor\n{armor}\nEnd\n"
        );
        c.load_file(text.as_bytes(), "synthetic.ini").unwrap();
        let things = Things::build(&c).unwrap();
        let t = things.get("Test").unwrap().clone();
        (c, t)
    }
    #[test]
    fn projection_loads_all_coefficients_in_order_and_original_weapon_default() {
        let (c, t) = catalog(
            None,
            "Armor = SMALL_ARMS 25%\nArmor = Default 50%\nArmor = COMANCHE_VULCAN 200%",
            "",
        );
        let d = load_named(&c, &t, true).unwrap();
        assert_eq!(d.damage_type, DamageType::Explosion);
        assert_eq!(d.armor_table.adjust_damage(DamageType::SmallArms, 8.0), 4.0);
        assert_eq!(
            d.armor_table.adjust_damage(DamageType::ComancheVulcan, 8.0),
            16.0
        );
        let (c, t) = catalog(Some("COMANCHE_VULCAN"), "Armor = Default 25%", "");
        let d = load_named(&c, &t, true).unwrap();
        assert_eq!(d.damage_type, DamageType::ComancheVulcan);
    }
    #[test]
    fn special_body_damage_and_turrets_reject_instead_of_using_health_subtraction() {
        for d in DamageType::ALL
            .into_iter()
            .filter(|d| !d.supported_health_damage())
        {
            let (c, t) = catalog(Some(DamageType::NAMES[d as usize]), "", "");
            assert!(
                load_named(&c, &t, true)
                    .unwrap_err()
                    .0
                    .contains("ActiveBody damage type")
            );
        }
        let (c, t) = catalog(
            Some("COMANCHE_VULCAN"),
            "",
            "Turret\nTurretTurnRate = 180\nEnd",
        );
        assert!(load_named(&c, &t, true).unwrap_err().0.contains("turret"));
    }
}
