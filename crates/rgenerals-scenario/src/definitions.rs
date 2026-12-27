//! Weapon, armor and range definitions of a stock template for the object world.
//! Values come from the original FieldParse port; this module selects the ported
//! weapon subset and rejects anything the object world cannot represent.
use rgenerals_assets::data::{Catalog, Entry, ThingTemplate, Value, table};
use rgenerals_assets::{Error, Result};
use rgenerals_sim::{Definitions, SlotWeapon, armor::ArmorTable, damage_types::DamageType};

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

/// The ported TurretAIData fields: yaw, pitch, sweeps and idle scans.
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

/// Whether a WeaponSet names any weapon (`Weapon = <slot> None` names none).
pub(crate) fn names_weapon(set: &[Entry]) -> bool {
    set.iter().any(|e| {
        e.token == "Weapon"
            && !matches!(&e.value, Value::Slot(_, n) if n.eq_ignore_ascii_case("None"))
    })
}

/// A set's last `Conditions` line as WEAPONSET_*/ARMORSET_* bits (`names` is the
/// flag list); NONE (or no line) is the empty mask.
pub(crate) fn set_conditions(set: &[Entry], names: &str) -> Result<u32> {
    let names = table::bit_names(names).unwrap_or_default();
    let Some(e) = set.iter().rev().find(|e| e.token == "Conditions") else {
        return Ok(0);
    };
    let Value::Flags(flags) = &e.value else {
        return Err(Error("unsupported set Conditions".into()));
    };
    let mut mask = 0;
    for flag in flags {
        if flag.eq_ignore_ascii_case("NONE") {
            return Ok(0);
        }
        let bit = names
            .iter()
            .position(|n| n == flag)
            .ok_or_else(|| Error(format!("unsupported set condition {flag}")))?;
        mask |= 1 << bit;
    }
    Ok(mask)
}

/// The weapons of one `WeaponTemplateSet`: None when it names no weapon, an error when
/// it is outside the ported subset.
pub fn load_weapon_set(
    catalog: &Catalog,
    template: &ThingTemplate,
    weapon_set: &[Entry],
) -> Result<Option<Definitions>> {
    let unit = template.name.as_str();
    if !names_weapon(weapon_set) {
        return Ok(None);
    }
    // ShareWeaponReloadTime only links slots that fire.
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
        return Err(Error("unsupported WeaponSet field".into()));
    }
    // WeaponTemplateSet::m_template: the named weapons by slot.
    let mut named: Vec<(usize, String)> = weapon_set
        .iter()
        .filter_map(|e| match &e.value {
            Value::Slot(slot, name)
                if e.token == "Weapon" && !name.eq_ignore_ascii_case("None") && *slot < 3 =>
            {
                Some((*slot as usize, name.clone()))
            }
            _ => None,
        })
        .collect();
    named.sort_by_key(|(slot, _)| *slot);
    named.dedup_by_key(|(slot, _)| *slot);
    let one = |kind: &str, name: &str| -> Result<Vec<Entry>> {
        weapon_fields(catalog, name).ok_or_else(|| Error(format!("expected one {kind} {name}")))
    };
    // The lead slot (PRIMARY, else the first named slot) always fires: a weapon
    // outside the ported subset there leaves the whole set unported.
    let (lead_slot, lead_name) = named[0].clone();
    let mut lead = blank_weapon(&lead_name);
    apply_weapon(&one("Weapon", &lead_name)?, &mut lead)?;
    if !lead.damage_type.supported_health_damage() {
        return Err(Error(format!(
            "unsupported weapon damage type {:?}",
            lead.damage_type
        )));
    }
    let others: Vec<(usize, String)> = named[1..].to_vec();
    let mut d = Definitions {
        unit: unit.into(),
        slots: [None, None, None],
        weapon_slots: None,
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
        excluded_modules: declared_behaviors(catalog, unit),
    };
    // Other slots fire too when their whole weapon is in the ported subset and deals
    // damage (a spray's is secondary radius damage only, a SUICIDE weapon's the end of
    // its wielder: the Demo Rebel's TerroristSuicideNotARealWeapon); otherwise they
    // only take part in weapon choice.
    for (slot, name) in &others {
        let mut w = blank_weapon(name);
        if apply_weapon(&one("Weapon", name)?, &mut w).is_ok()
            && w.damage_type.supported_health_damage()
            && (w.damage > 0.0
                || w.projectile
                    .as_ref()
                    .or(w.blast.as_ref())
                    .is_some_and(|p| p.secondary_damage > 0.0)
                || w.blast.as_ref().is_some_and(|b| {
                    b.affects & rgenerals_sim::projectile::AFFECTS_KILLS_SELF != 0
                }))
        {
            d.slots[*slot] = Some(w);
        }
    }
    if !others.is_empty() {
        use rgenerals_sim::weapon_set::Candidate;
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
                anti: anti_mask(&fields),
                auto_choose: auto_choose(slot)?,
                preferred: slot_tokens("PreferredAgainst", slot).unwrap_or_default(),
                attack_garrisoned: get_bool("AllowAttackGarrisonedBldgs").unwrap_or(false),
            })
        };
        let mut slots: [Option<Candidate>; 3] = Default::default();
        slots[lead_slot] = Some(Candidate {
            damage: lead.damage,
            damage_type: lead.damage_type,
            anti: lead.anti,
            auto_choose: auto_choose(lead_slot)?,
            preferred: slot_tokens("PreferredAgainst", lead_slot).unwrap_or_default(),
            attack_garrisoned: lead.attack_garrisoned,
        });
        for (slot, name) in &others {
            slots[*slot] = Some(candidate(name, *slot)?);
        }
        d.weapon_slots = Some(slots);
    }
    let geometry = index_name(
        "GeometryNames",
        template.field("Geometry").unwrap_or(&Value::Int(-1)),
    );
    let major = finite(
        "GeometryMajorRadius",
        template.field("GeometryMajorRadius").and_then(Value::real),
    )?;
    let radius = match geometry {
        // GeometryInfo::calcBoundingStuff: a sphere's bounding circle is its radius.
        Some("CYLINDER" | "SPHERE") => major,
        Some("BOX") => {
            let minor = finite(
                "GeometryMinorRadius",
                template.field("GeometryMinorRadius").and_then(Value::real),
            )?;
            (major * major + minor * minor).sqrt()
        }
        _ => {
            return Err(Error(
                "weapon range needs a sphere, cylinder or box geometry".into(),
            ));
        }
    };
    lead.range.as_mut().unwrap().bounding_circle_radius = radius;
    for w in d.slots.iter_mut().flatten() {
        if let Some(r) = &mut w.range {
            r.bounding_circle_radius = radius;
        }
    }
    d.slots[lead_slot] = Some(lead);
    // Original WeaponTemplate constructor default minimum range is zero.
    d.validate().map_err(Error)?;
    Ok(Some(d))
}

/// The armor of one `ArmorTemplateSet`: None without one (`Armor = None` or no
/// Armor line), whose damage passes unadjusted; DamageFX is presentation.
pub fn load_armor_set(catalog: &Catalog, set: &[Entry]) -> Result<Option<ArmorTable>> {
    if set
        .iter()
        .any(|e| !matches!(e.token.as_str(), "Conditions" | "Armor" | "DamageFX"))
    {
        return Err(Error("unsupported ArmorSet field".into()));
    }
    match set
        .iter()
        .rev()
        .find(|e| e.token == "Armor")
        .map(|e| &e.value)
    {
        None => Ok(None),
        Some(Value::Str(name)) if name.eq_ignore_ascii_case("None") => Ok(None),
        Some(Value::Str(name)) => load_armor(catalog, name).map(Some),
        Some(_) => Err(Error("unsupported Armor value".into())),
    }
}
/// A `WeaponTemplate` as its constructor leaves it: no damage, EXPLOSION, a zero
/// AttackRange and ANTI_GROUND.
fn blank_weapon(name: &str) -> SlotWeapon {
    SlotWeapon {
        weapon: name.into(),
        damage: 0.0,
        damage_type: DamageType::Explosion,
        delay_frames: 0,
        reload_frames: 0,
        clip_size: 0,
        pre_attack_delay: 0,
        pre_attack_per_clip: false,
        pre_attack_per_attack: false,
        leech_range: false,
        scatter_targets: vec![],
        request_assist_range: 0.0,
        continue_attack_range: 0.0,
        death_type: "NORMAL".into(),
        projectile: None,
        blast: None,
        blast_at_self: false,
        delay_max: 0,
        anti: rgenerals_sim::weapon_set::ANTI_GROUND,
        bonus: None,
        range: Some(rgenerals_sim::geometry::RangeDefinition {
            attack_range: 0.0,
            minimum_range: 0.0,
            bounding_circle_radius: 0.0,
        }),
        auto_reload_when_idle: 0,
        follows_waypoints: false,
        continuous_fire: [i32::MAX; 2],
        continuous_fire_coast: 0,
        aim_delta: 0.0,
        return_to_base: false,
        shows_ammo_pips: false,
        damage_status: None,
        weapon_speed: None,
        laser_scatter: None,
        fire_ocl: Default::default(),
        attack_garrisoned: false,
    }
}
/// A `parsePerVetLevelAsciiString` value: the TheVeterancyNames level and the string.
fn vet_level_string(v: &Value) -> Option<(usize, String)> {
    let Value::Tokens(t) = v else {
        return None;
    };
    let level = ["REGULAR", "VETERAN", "ELITE", "HEROIC"]
        .iter()
        .position(|n| t.first().is_some_and(|f| f.eq_ignore_ascii_case(n)))?;
    Some((level, t.get(1).cloned().unwrap_or_default()))
}
/// One weapon template's fields into `d`.
fn apply_weapon(fields: &[Entry], d: &mut SlotWeapon) -> Result<()> {
    // Projectile weapons: the shell and its detonation parameters.
    let mut projectile_name = None;
    let (mut primary_radius, mut secondary_radius, mut secondary_damage) = (0.0, 0.0, 0.0);
    let (mut scatter, mut scatter_infantry, mut speed) = (0.0, 0.0, None);
    let (mut min_pitch, mut max_pitch) = (-std::f32::consts::PI, std::f32::consts::PI);
    let mut detonation_ocl = None;
    let mut stream = None;
    let mut historic = (0, 0, 0.0, String::new());
    let mut scatter_target_scalar = 0.0;
    // ShockWaveAmount, ShockWaveRadius and ShockWaveTaperOff.
    let mut shock = [0.0f32; 3];
    // MinWeaponSpeed (WeaponTemplate's raw 999999 default) and ScaleWeaponSpeed.
    let (mut min_speed, mut scale_speed) = (999_999.0f32, false);
    let mut laser = false;
    let mut calls_on_die = false;
    let (mut collide_mask, mut affects) = (
        rgenerals_sim::projectile::COLLIDE_STRUCTURES,
        rgenerals_sim::projectile::AFFECTS_ALLIES
            | rgenerals_sim::projectile::AFFECTS_ENEMIES
            | rgenerals_sim::projectile::AFFECTS_NEUTRALS,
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
                        "ALLIES" => rgenerals_sim::projectile::COLLIDE_ALLIES,
                        "ENEMIES" => rgenerals_sim::projectile::COLLIDE_ENEMIES,
                        "STRUCTURES" => rgenerals_sim::projectile::COLLIDE_STRUCTURES,
                        "SHRUBBERY" => rgenerals_sim::projectile::COLLIDE_SHRUBBERY,
                        "PROJECTILES" => rgenerals_sim::projectile::COLLIDE_PROJECTILE,
                        "WALLS" => rgenerals_sim::projectile::COLLIDE_WALLS,
                        "SMALL_MISSILES" => rgenerals_sim::projectile::COLLIDE_SMALL_MISSILES,
                        "BALLISTIC_MISSILES" => {
                            rgenerals_sim::projectile::COLLIDE_BALLISTIC_MISSILES
                        }
                        "CONTROLLED_STRUCTURES" => {
                            rgenerals_sim::projectile::COLLIDE_CONTROLLED_STRUCTURES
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
                        "ALLIES" => rgenerals_sim::projectile::AFFECTS_ALLIES,
                        "ENEMIES" => rgenerals_sim::projectile::AFFECTS_ENEMIES,
                        "NEUTRALS" => rgenerals_sim::projectile::AFFECTS_NEUTRALS,
                        "SELF" => rgenerals_sim::projectile::AFFECTS_SELF,
                        "NOT_SIMILAR" => rgenerals_sim::projectile::AFFECTS_NOT_SIMILAR,
                        "SUICIDE" => rgenerals_sim::projectile::AFFECTS_KILLS_SELF,
                        "NOT_AIRBORNE" => rgenerals_sim::projectile::AFFECTS_NOT_AIRBORNE,
                        other => return Err(Error(format!("unsupported damage affects {other}"))),
                    };
                }
            }
            "PreAttackDelay" => {
                let frames = match v {
                    Value::UInt(x) => *x,
                    _ => return Err(Error(format!("unsupported {}", e.token))),
                };
                d.pre_attack_delay = frames;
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
            "CapableOfFollowingWaypoints" => d.follows_waypoints = matches!(v, Value::Bool(true)),
            "AttackRange" => {
                let value = finite(&e.token, v.real())?;
                if value < 0.0 {
                    return Err(Error("invalid attack range".into()));
                }
                d.range
                    .get_or_insert(rgenerals_sim::geometry::RangeDefinition {
                        attack_range: value,
                        minimum_range: 0.0,
                        bounding_circle_radius: 0.0,
                    })
                    .attack_range = value;
            }
            "MinimumAttackRange" => {
                let value = finite(&e.token, v.real())?;
                if value < 0.0 {
                    return Err(Error("invalid minimum attack range".into()));
                }
                d.range
                    .get_or_insert(rgenerals_sim::geometry::RangeDefinition {
                        attack_range: 0.0,
                        minimum_range: 0.0,
                        bounding_circle_radius: 0.0,
                    })
                    .minimum_range = value;
            }
            "WeaponSpeed" => {
                let value = finite(&e.token, v.real())?;
                if value < 0.0 {
                    return Err(Error("invalid range/speed".into()));
                }
                // A zero speed is the original's instant delivery.
                speed = (value > 0.0).then_some(value);
            }
            "MinWeaponSpeed" => min_speed = finite(&e.token, v.real())?,
            "ScaleWeaponSpeed" => scale_speed = matches!(v, Value::Bool(true)),
            "DamageDealtAtSelfPosition" => d.blast_at_self = matches!(v, Value::Bool(true)),
            // parseAllVetLevelsAsciiString stays raw tokens in the catalog.
            "ProjectileDetonationOCL" => {
                detonation_ocl = match v {
                    Value::Str(s) => Some(s.clone()),
                    Value::Tokens(t) => t.first().cloned(),
                    _ => None,
                }
                .filter(|s| !s.is_empty());
            }
            // A detonating projectile never gains veterancy, so only its REGULAR entry
            // (getProjectileDetonationOCL of the projectile's level) is ever used.
            "VeterancyProjectileDetonationOCL" => {
                if let Some((0, name)) = vet_level_string(v) {
                    detonation_ocl = Some(name).filter(|s| !s.is_empty());
                }
            }
            // parseAllVetLevelsAsciiString / parsePerVetLevelAsciiString.
            "FireOCL" => {
                let name = match v {
                    Value::Str(s) => Some(s.clone()),
                    Value::Tokens(t) => t.first().cloned(),
                    _ => None,
                };
                d.fire_ocl = std::array::from_fn(|_| name.clone().filter(|s| !s.is_empty()));
            }
            "VeterancyFireOCL" => {
                if let Some((level, name)) = vet_level_string(v) {
                    d.fire_ocl[level] = Some(name).filter(|s| !s.is_empty());
                }
            }
            "ProjectileStreamName" => stream = v.str().map(str::to_owned),
            "HistoricBonusTime" => match v {
                Value::UInt(x) => historic.0 = *x,
                _ => return Err(Error(format!("unsupported {}", e.token))),
            },
            "HistoricBonusCount" => match v {
                Value::Int(x) => historic.1 = *x,
                _ => return Err(Error(format!("unsupported {}", e.token))),
            },
            "HistoricBonusRadius" => historic.2 = finite(&e.token, v.real())?,
            "HistoricBonusWeapon" => match v {
                Value::Str(x) => historic.3 = x.clone(),
                Value::Tokens(t) if t.len() == 1 => historic.3 = t[0].clone(),
                _ => return Err(Error(format!("unsupported {}", e.token))),
            },
            "AcceptableAimDelta" => d.aim_delta = finite(&e.token, v.real())?,
            "ShowsAmmoPips" => d.shows_ammo_pips = matches!(v, Value::Bool(true)),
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
                use rgenerals_sim::weapon_set as w;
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
                add_weapon_bonus(&mut d.bonus, t)?;
            }
            // Presentation, or status effects with no ported reaction yet.
            // isLaser: the beam hits at once.
            "LaserName" => laser = v.str().is_some_and(|s| !s.is_empty() && s != "NONE"),
            "FireFX" | "VeterancyFireFX" | "FireSound" | "FireSoundLoopTime" | "LaserBoneName"
            | "HitStoredTarget" | "SuspendFXDelay" | "ScatterLength" => {}
            "MissileCallsOnDie" => calls_on_die = matches!(v, Value::Bool(true)),
            "ContinuousFireOne" | "ContinuousFireTwo" => match v {
                Value::Int(n) => {
                    d.continuous_fire[usize::from(e.token == "ContinuousFireTwo")] = *n
                }
                _ => return Err(Error(format!("unsupported {}", e.token))),
            },
            "ContinuousFireCoast" => match v {
                Value::UInt(frames) => d.continuous_fire_coast = *frames,
                _ => return Err(Error(format!("unsupported {}", e.token))),
            },
            "ScatterTarget" => match v {
                Value::Reals(xy) => d.scatter_targets.push([xy[0], xy[1]]),
                _ => return Err(Error(format!("unsupported {}", e.token))),
            },
            "ScatterTargetScalar" => scatter_target_scalar = finite(&e.token, v.real())?,
            "ShockWaveAmount" => shock[0] = finite(&e.token, v.real())?,
            "ShockWaveRadius" => shock[1] = finite(&e.token, v.real())?,
            "ShockWaveTaperOff" => shock[2] = finite(&e.token, v.real())?,
            "LeechRangeWeapon" => d.leech_range = matches!(v, Value::Bool(true)),
            "RequestAssistRange" => d.request_assist_range = finite(&e.token, v.real())?,
            "ContinueAttackRange" => d.continue_attack_range = finite(&e.token, v.real())?,
            "AllowAttackGarrisonedBldgs" => d.attack_garrisoned = matches!(v, Value::Bool(true)),
            _ => return Err(Error(format!("unsupported weapon field {}", e.token))),
        }
    }
    for target in &mut d.scatter_targets {
        *target = [
            target[0] * scatter_target_scalar,
            target[1] * scatter_target_scalar,
        ];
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
            d.projectile = Some(rgenerals_sim::projectile::Weapon {
                template,
                // WeaponTemplate's "effectively instant" default.
                speed: speed.unwrap_or(999_999.0),
                scale_speed: scale_speed.then(|| {
                    let range = d.range.as_ref();
                    [
                        range.map_or(0.0, |r| r.minimum_range),
                        range.map_or(0.0, |r| r.attack_range),
                        min_speed,
                    ]
                }),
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
                stream,
                shock: (shock[0] > 0.0).then_some(shock),
                calls_on_die,
                historic: (historic.1 > 0).then(|| rgenerals_sim::projectile::Historic {
                    name: d.weapon.clone(),
                    time: historic.0,
                    count: historic.1,
                    radius: historic.2,
                    weapon: historic.3.clone(),
                }),
            });
        }
        None => {
            // fireWeaponTemplate: a shot without a projectile or laser deals its damage
            // after the distance over WeaponSpeed (a zero speed stays instant).
            d.weapon_speed = speed.filter(|_| !laser);
            d.laser_scatter = (laser && (scatter > 0.0 || scatter_infantry > 0.0))
                .then_some([scatter, scatter_infantry]);
            // dealDamageInternal without a projectile: the radius at the victim or the
            // weapon's own position, and SUICIDE's end of the source.
            if primary_radius > 0.0
                || secondary_radius > 0.0
                || affects & rgenerals_sim::projectile::AFFECTS_KILLS_SELF != 0
            {
                d.blast = Some(rgenerals_sim::projectile::Weapon {
                    template: String::new(),
                    speed: 0.0,
                    scale_speed: None,
                    scatter: 0.0,
                    scatter_infantry: 0.0,
                    primary_radius,
                    secondary_radius,
                    secondary_damage,
                    collide_mask: 0,
                    affects,
                    // isWithinTargetPitch holds for every pitch-limited weapon (the
                    // Laser General's tank guns).
                    pitch: (min_pitch > -std::f32::consts::PI || max_pitch < std::f32::consts::PI)
                        .then_some([min_pitch, max_pitch]),
                    detonation_ocl: None,
                    historic: None,
                    stream: None,
                    shock: (shock[0] > 0.0).then_some(shock),
                    calls_on_die: false,
                });
            }
        }
    }
    Ok(())
}

/// A weapon's fields: WeaponStore::parseWeaponTemplateDefinition makes a redefinition
/// (a map.ini's, INI_LOAD_CREATE_OVERRIDES) an override copied from the existing
/// weapon and parsed over it, so later fields win.
pub fn weapon_fields(catalog: &Catalog, name: &str) -> Option<Vec<Entry>> {
    let blocks = catalog.definitions("Weapon", name);
    (!blocks.is_empty()).then(|| blocks.iter().flat_map(|b| b.fields.clone()).collect())
}

/// A weapon fired by name, unless it has unported data.
pub fn temp_weapon(
    catalog: &Catalog,
    name: &str,
) -> Option<rgenerals_sim::objects::payload::TempWeapon> {
    let fields = weapon_fields(catalog, name)?;
    let last = |token: &str| fields.iter().rev().find(|e| e.token == token);
    let real = |token: &str| last(token).and_then(|e| e.value.real()).unwrap_or(0.0);
    let frames = |token: &str| match last(token).map(|e| &e.value) {
        Some(Value::UInt(v)) => *v,
        _ => 0,
    };
    let projectile = last("ProjectileObject")
        .and_then(|e| e.value.str())
        .filter(|s| !s.eq_ignore_ascii_case("NONE"))
        .map(str::to_owned);
    // WeaponTemplate's default DamageType is EXPLOSION.
    let damage_type = match last("DamageType") {
        Some(e) => {
            index_name("DamageTypeFlags::parseFromINI", &e.value).and_then(DamageType::from_name)?
        }
        None => DamageType::Explosion,
    };
    let death_type = last("DeathType")
        .and_then(|e| index_name("TheDeathNames", &e.value))
        .unwrap_or("NORMAL")
        .to_owned();
    use rgenerals_sim::projectile as p;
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
    // FireOCL (parseAllVetLevelsAsciiString, raw tokens in the catalog) sets every
    // level; VeterancyFireOCL (parsePerVetLevelAsciiString) one, in INI order.
    let mut fire_ocl: [Option<String>; 4] = Default::default();
    for e in &fields {
        match e.token.as_str() {
            "FireOCL" => {
                let name = match &e.value {
                    Value::Str(s) => Some(s.clone()),
                    Value::Tokens(t) => t.first().cloned(),
                    _ => None,
                };
                fire_ocl = std::array::from_fn(|_| name.clone().filter(|s| !s.is_empty()));
            }
            "VeterancyFireOCL" => {
                if let Some((level, name)) = vet_level_string(&e.value) {
                    fire_ocl[level] = Some(name).filter(|s| !s.is_empty());
                }
            }
            _ => {}
        }
    }
    // The slot weapon parse gives the shell's flight data; a weapon it cannot
    // parse keeps only the other shell kinds.
    let mut slot = blank_weapon(name);
    let shell = apply_weapon(&fields, &mut slot).ok().and(slot.projectile);
    Some(rgenerals_sim::objects::payload::TempWeapon {
        projectile,
        shell,
        fire_ocl,
        damage: real("PrimaryDamage"),
        damage_type,
        death_type,
        primary_radius: real("PrimaryDamageRadius"),
        secondary_radius: real("SecondaryDamageRadius"),
        secondary_damage: real("SecondaryDamage"),
        shock: (real("ShockWaveAmount") > 0.0).then(|| {
            [
                real("ShockWaveAmount"),
                real("ShockWaveRadius"),
                real("ShockWaveTaperOff"),
            ]
        }),
        affects,
        // WeaponTemplate::parseShotDelay gives a [min, max] frame pair.
        delay_frames: match last("DelayBetweenShots").map(|e| &e.value) {
            Some(Value::Ints(f)) => f.first().copied().unwrap_or(0).max(0) as u32,
            _ => 0,
        },
        clip_size: match last("ClipSize").map(|e| &e.value) {
            Some(Value::Int(n)) => (*n).max(0) as u32,
            _ => 0,
        },
        reload_frames: frames("ClipReloadTime"),
        attack_range: real("AttackRange"),
        anti: anti_mask(&fields),
        bonus: fields
            .iter()
            .try_fold(None, |mut bonus, e| match (&*e.token, &e.value) {
                ("WeaponBonus", Value::Tokens(t)) => {
                    add_weapon_bonus(&mut bonus, t).map(|()| bonus)
                }
                _ => Ok(bonus),
            })
            .ok()?,
    })
}

/// `WeaponBonusSet::parseWeaponBonusSet`: each WeaponBonus line sets one field of
/// the weapon's ExtraBonus table.
fn add_weapon_bonus(
    bonus: &mut Option<rgenerals_sim::veterancy::BonusSet>,
    t: &[String],
) -> Result<()> {
    let conditions = table::names("TheWeaponBonusNames").unwrap_or_default();
    let fields = table::names("TheWeaponBonusFieldNames").unwrap_or_default();
    let (Some(condition), Some(field), 3) = (
        conditions.iter().position(|c| *c == t[0]),
        fields.iter().position(|f| *f == t[1]),
        t.len(),
    ) else {
        return Err(Error(format!("unsupported bonus: {t:?}")));
    };
    let table = bonus.get_or_insert_with(|| {
        rgenerals_sim::veterancy::BonusSet(vec![Default::default(); conditions.len()])
    });
    table.0[condition].0[field] = rgenerals_assets::ini::scan_percent(&t[2])?;
    Ok(())
}

/// `WeaponTemplate`'s anti mask: WEAPON_ANTI_GROUND unless the Anti* fields say otherwise.
fn anti_mask(fields: &[Entry]) -> u32 {
    use rgenerals_sim::weapon_set as w;
    fields.iter().fold(w::ANTI_GROUND, |anti, e| {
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
    use rgenerals_assets::data::Things;
    /// Source-derived (WeaponStore::createAndFireTempWeapon): a temp weapon with a
    /// ProjectileObject keeps its shell's flight data (speed, scatter, radii), as a
    /// mod's B1LancerClusterWeapon fired as a DeathWeapon needs.
    #[test]
    fn temp_weapon_keeps_its_shell_flight_data() {
        let mut c = Catalog::empty();
        let text = "Weapon Cluster\nPrimaryDamage = 150\nPrimaryDamageRadius = 20\nScatterRadius = 80\nWeaponSpeed = 90\nProjectileObject = ClusterMissile\nEnd\n";
        c.load_file(text.as_bytes(), "synthetic.ini").unwrap();
        let w = temp_weapon(&c, "Cluster").unwrap();
        assert_eq!(w.projectile.as_deref(), Some("ClusterMissile"));
        let shell = w.shell.unwrap();
        assert_eq!(shell.template, "ClusterMissile");
        assert_eq!(shell.scatter, 80.0);
        assert_eq!(shell.primary_radius, 20.0);
        assert!((shell.speed - 3.0).abs() < 1e-5, "{}", shell.speed);
    }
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
    /// FireOCL sets every veterancy level and a later VeterancyFireOCL replaces one
    /// (`parseAllVetLevelsAsciiString`, `parsePerVetLevelAsciiString`, in INI order).
    #[test]
    fn veterancy_fire_ocl_replaces_one_level() {
        let mut c = Catalog::empty();
        let text = "Weapon boom\nPrimaryDamage = 15.0\nPrimaryDamageRadius = 10.0\nFireOCL = OCL_A\nVeterancyFireOCL = HEROIC OCL_B\nEnd\n";
        c.load_file(text.as_bytes(), "synthetic.ini").unwrap();
        let w = temp_weapon(&c, "boom").unwrap();
        let a = Some("OCL_A".to_string());
        assert_eq!(w.fire_ocl, [a.clone(), a.clone(), a, Some("OCL_B".into())]);
    }
    /// The stock Particle Cannon trail remnant's weapon: FireWeaponUpdate waits
    /// DelayBetweenShots (250 ms = 8 frames) between shots, not one frame.
    #[test]
    fn temp_weapon_reads_the_shot_delay_range() {
        let mut c = Catalog::empty();
        let text = "Weapon trail\nPrimaryDamage = 15.0\nPrimaryDamageRadius = 10.0\nDamageType = PARTICLE_BEAM\nDelayBetweenShots = 250\nEnd\n";
        c.load_file(text.as_bytes(), "synthetic.ini").unwrap();
        let w = temp_weapon(&c, "trail").unwrap();
        assert_eq!(w.delay_frames, 8);
        assert_eq!(w.damage, 15.0);
    }
    /// Source-derived Weapon::computeBonus: a temporary weapon (a death weapon) keeps
    /// its WeaponBonus lines, as the stock BombTruckHighExplosionBombDamage declares.
    #[test]
    fn temp_weapon_keeps_its_extra_bonus() {
        let mut c = Catalog::empty();
        let text =
            "Weapon bomb\nPrimaryDamage = 2000.0\nWeaponBonus = PLAYER_UPGRADE DAMAGE 125%\nEnd\n";
        c.load_file(text.as_bytes(), "synthetic.ini").unwrap();
        let w = temp_weapon(&c, "bomb").unwrap();
        let conditions = table::names("TheWeaponBonusNames").unwrap();
        let fields = table::names("TheWeaponBonusFieldNames").unwrap();
        let upgrade = conditions
            .iter()
            .position(|c| *c == "PLAYER_UPGRADE")
            .unwrap();
        let damage = fields.iter().position(|f| *f == "DAMAGE").unwrap();
        assert_eq!(w.bonus.unwrap().0[upgrade].0[damage], 1.25);
    }
    /// Source-derived WeaponStore::parseWeaponTemplateDefinition: a map.ini's
    /// redefinition overrides the stock weapon field by field (GLA04's HumveeGun).
    #[test]
    fn a_redefined_weapon_overrides_the_stock_fields() {
        let mut c = Catalog::empty();
        let stock =
            "Weapon gun\nPrimaryDamage = 8.0\nAttackRange = 100\nDelayBetweenShots = 250\nEnd\n";
        c.load_file(stock.as_bytes(), "data/ini/weapon.ini")
            .unwrap();
        let map = "Weapon gun\nPrimaryDamage = 12.0\nEnd\n";
        c.load_file(map.as_bytes(), "maps/test/map.ini").unwrap();
        let w = temp_weapon(&c, "gun").unwrap();
        assert_eq!(w.damage, 12.0);
        assert_eq!(w.delay_frames, 8);
        assert_eq!(w.attack_range, 100.0);
    }
    #[test]
    fn projection_loads_all_coefficients_in_order_and_original_weapon_default() {
        let (c, t) = catalog(
            None,
            "Armor = SMALL_ARMS 25%\nArmor = Default 50%\nArmor = COMANCHE_VULCAN 200%",
            "",
        );
        let d = load_weapon_set(&c, &t, &t.weapon_sets[0]).unwrap().unwrap();
        assert_eq!(d.lead().damage_type, DamageType::Explosion);
        let armor = load_armor_set(&c, &t.armor_sets[0]).unwrap().unwrap();
        assert_eq!(armor.adjust_damage(DamageType::SmallArms, 8.0), 4.0);
        assert_eq!(armor.adjust_damage(DamageType::ComancheVulcan, 8.0), 16.0);
        let (c, t) = catalog(Some("COMANCHE_VULCAN"), "Armor = Default 25%", "");
        let d = load_weapon_set(&c, &t, &t.weapon_sets[0]).unwrap().unwrap();
        assert_eq!(d.lead().damage_type, DamageType::ComancheVulcan);
    }
    #[test]
    fn special_damage_types_reject_instead_of_using_health_subtraction() {
        for d in DamageType::ALL
            .into_iter()
            .filter(|d| !d.supported_health_damage())
        {
            let (c, t) = catalog(Some(DamageType::NAMES[d as usize]), "", "");
            assert!(
                load_weapon_set(&c, &t, &t.weapon_sets[0])
                    .unwrap_err()
                    .0
                    .contains("weapon damage type")
            );
        }
        // TurretAIData's fields no longer gate the weapon set.
        let (c, t) = catalog(
            Some("COMANCHE_VULCAN"),
            "",
            "Turret\nTurretTurnRate = 180\nEnd",
        );
        assert!(
            load_weapon_set(&c, &t, &t.weapon_sets[0])
                .unwrap()
                .is_some()
        );
    }
    fn set(weapons: &str, defs: &str) -> Result<Option<Definitions>> {
        let mut c = Catalog::empty();
        let text = format!(
            "Object Test\nBody = ActiveBody body\nMaxHealth = 100\nInitialHealth = 100\nEnd\nWeaponSet\nConditions = None\n{weapons}End\nGeometry = CYLINDER\nGeometryMajorRadius = 2\nEnd\n{defs}"
        );
        c.load_file(text.as_bytes(), "synthetic.ini").unwrap();
        let things = Things::build(&c).unwrap();
        let t = things.get("Test").unwrap().clone();
        load_weapon_set(&c, &t, &t.weapon_sets[0])
    }
    /// Source-derived (WeaponSet, WeaponTemplate): a set without a PRIMARY (the Battle
    /// Bus's SECONDARY, a Demolition unit's TERTIARY suicide) fires its first named
    /// slot; zero damage and a zero AttackRange are valid, and an empty weapon block
    /// (`DummyWeapon`) keeps the constructor's zero range.
    #[test]
    fn slot_only_sets_zero_damage_and_default_range_load() {
        let d = set(
            "Weapon = PRIMARY None\nWeapon = SECONDARY bus\n",
            "Weapon bus\nPrimaryDamage = 0.0001\nAttackRange = 320\nEnd\n",
        )
        .unwrap()
        .unwrap();
        assert_eq!(d.lead_slot(), 1);
        assert!(d.slot(0).is_none());
        assert_eq!(d.lead().weapon, "bus");
        assert_eq!(d.slot_range(1).unwrap().attack_range, 320.0);
        assert_eq!(d.slot_range(1).unwrap().bounding_circle_radius, 2.0);
        let d = set(
            "Weapon = TERTIARY suicide\n",
            "Weapon suicide\nPrimaryDamage = 0.0\nAttackRange = 0.0\nLeechRangeWeapon = Yes\nEnd\n",
        )
        .unwrap()
        .unwrap();
        assert_eq!(d.lead_slot(), 2);
        assert_eq!(d.lead().damage, 0.0);
        assert!(d.lead().leech_range);
        let d = set(
            "Weapon = PRIMARY dummy\nWeapon = SECONDARY dummy\n",
            "Weapon dummy\nEnd\n",
        )
        .unwrap()
        .unwrap();
        assert_eq!(d.lead_slot(), 0);
        assert_eq!(d.lead().range.as_ref().unwrap().attack_range, 0.0);
        // A huge stock sentinel range (Scud Storm's 999999) is in the domain.
        assert!(
            set(
                "Weapon = PRIMARY scud\n",
                "Weapon scud\nPrimaryDamage = 0\nAttackRange = 999999\nEnd\n"
            )
            .unwrap()
            .is_some()
        );
        assert!(set("Weapon = PRIMARY None\n", "").unwrap().is_none());
    }
}
