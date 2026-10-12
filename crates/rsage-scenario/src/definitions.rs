//! Narrow probe projection of the shared stock-definition catalog.
//! Values come from the original FieldParse port; this module only selects the
//! Ranger probe subset and rejects anything the probe cannot represent.
use rsage_assets::data::{Catalog, Entry, ThingTemplate, Value, table};
use rsage_assets::{Error, Result};
use rsage_sim::Definitions;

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
            set.iter().any(|e| {
                e.token == "Conditions"
                    && matches!(&e.value, Value::Flags(f) if f.len() == 1 && f[0].eq_ignore_ascii_case("None"))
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

pub fn load_named(
    catalog: &Catalog,
    template: &ThingTemplate,
    positioned: bool,
) -> Result<Definitions> {
    let unit = template.name.as_str();
    let bodies: Vec<_> = template
        .behaviors
        .iter()
        .filter(|m| m.interfaces & table::MODULEINTERFACE_BODY != 0)
        .collect();
    if bodies.len() != 1 || bodies[0].module.name != "ActiveBody" {
        return Err(Error("probe requires one ActiveBody".into()));
    }
    let mut max_health = None;
    let mut initial_health = None;
    for e in &bodies[0].module.fields {
        match e.token.as_str() {
            "MaxHealth" => max_health = Some(finite(&e.token, e.value.real())?),
            "InitialHealth" => initial_health = Some(finite(&e.token, e.value.real())?),
            _ => return Err(Error(format!("unsupported ActiveBody field: {}", e.token))),
        }
    }
    let weapon_set = default_set(&template.weapon_sets, "WeaponSet")?;
    if weapon_set
        .iter()
        .any(|e| !matches!(e.token.as_str(), "Conditions" | "Weapon"))
    {
        return Err(Error("unsupported unconditional WeaponSet field".into()));
    }
    let weapons: Vec<_> = weapon_set.iter().filter(|e| e.token == "Weapon").collect();
    let weapon = match weapons.as_slice() {
        [
            Entry {
                value: Value::Slot(0, name),
                ..
            },
        ] => name.clone(),
        _ => return Err(Error("probe supports one primary weapon".into())),
    };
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
        armor,
        max_health: max_health.ok_or_else(|| Error("missing MaxHealth".into()))?,
        initial_health: initial_health.ok_or_else(|| Error("missing InitialHealth".into()))?,
        damage: 0.0,
        small_arms_coefficient: 1.0,
        delay_frames: 0,
        reload_frames: 0,
        clip_size: 0,
        range: None,
        excluded_modules: declared_behaviors(catalog, unit),
    };
    let mut damage_type = "";
    for e in &one("Weapon", &weapon)? {
        let v = &e.value;
        match e.token.as_str() {
            "PrimaryDamage" => d.damage = finite(&e.token, v.real())?,
            "DelayBetweenShots" => match v {
                Value::Ints(f) if f.len() == 2 && f[0] == f[1] && f[0] >= 0 => {
                    d.delay_frames = f[0] as u32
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
                damage_type = index_name("DamageTypeFlags::parseFromINI", v).unwrap_or("");
            }
            "DeathType" => {
                if index_name("TheDeathNames", v) != Some("NORMAL") {
                    return Err(Error(format!("unsupported projectile/death: {}", e.token)));
                }
            }
            "ProjectileObject" => {
                if !v.str().is_some_and(|s| s.eq_ignore_ascii_case("NONE")) {
                    return Err(Error(format!("unsupported projectile/death: {}", e.token)));
                }
            }
            "PrimaryDamageRadius"
            | "SecondaryDamage"
            | "SecondaryDamageRadius"
            | "PreAttackDelay" => {
                let zero = match v {
                    Value::Real(x) => *x == 0.0,
                    Value::UInt(x) => *x == 0,
                    _ => false,
                };
                if !zero {
                    return Err(Error(format!("unsupported nonzero {}", e.token)));
                }
            }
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
            "WeaponSpeed" => {
                if finite(&e.token, v.real())? <= 0.0 {
                    return Err(Error("invalid range/speed".into()));
                }
            }
            "AutoReloadsClip" => {
                if index_name("TheWeaponReloadNames", v) != Some("YES") {
                    return Err(Error("manual reload unsupported".into()));
                }
            }
            "WeaponBonus" => {
                let Value::Tokens(t) = v else { unreachable!() };
                let conditions = table::names("TheWeaponBonusNames").unwrap_or_default();
                if t.len() != 3
                    || !conditions.contains(&t[0].as_str())
                    || !["RATE_OF_FIRE", "RANGE", "DAMAGE"].contains(&t[1].as_str())
                {
                    return Err(Error(format!("unsupported bonus: {t:?}")));
                }
                // Inactive: no weapon bonus condition provider is ported yet.
                rsage_assets::ini::scan_percent(&t[2])?;
            }
            "FireFX" | "VeterancyFireFX" | "FireSound" | "RadiusDamageAffects" => {}
            _ => return Err(Error(format!("unsupported weapon field {}", e.token))),
        }
    }
    if damage_type != "SMALL_ARMS" {
        return Err(Error("probe only supports SMALL_ARMS".into()));
    }
    for e in &one("Armor", &d.armor)? {
        let Value::Keyed(damage, coefficient) = &e.value else {
            return Err(Error("unsupported armor field".into()));
        };
        if damage.eq_ignore_ascii_case("Default") || damage.eq_ignore_ascii_case("SMALL_ARMS") {
            d.small_arms_coefficient = *coefficient;
        }
    }
    if positioned {
        if index_name(
            "GeometryNames",
            template.field("Geometry").unwrap_or(&Value::Int(-1)),
        ) != Some("CYLINDER")
        {
            return Err(Error("range probe supports stock cylinder only".into()));
        }
        let radius = finite(
            "GeometryMajorRadius",
            template.field("GeometryMajorRadius").and_then(Value::real),
        )?;
        d.range
            .as_mut()
            .ok_or_else(|| Error("missing AttackRange".into()))?
            .bounding_circle_radius = radius;
        // Original WeaponTemplate constructor default minimum range is zero.
    }
    d.validate().map_err(Error)?;
    Ok(d)
}

/// SMALL_ARMS (or Default) coefficient of the one unconditional armor of a template
/// outside the probe projection. None when the armor sets are not representable.
pub fn small_arms_armor(catalog: &Catalog, template: &ThingTemplate) -> Option<f32> {
    let set = default_set(&template.armor_sets, "ArmorSet").ok()?;
    let armors: Vec<_> = set.iter().filter(|e| e.token == "Armor").collect();
    let [
        Entry {
            value: Value::Str(name),
            ..
        },
    ] = armors.as_slice()
    else {
        return None;
    };
    let blocks = catalog.definitions("Armor", name);
    let [block] = blocks.as_slice() else {
        return None;
    };
    let mut coefficient = 1.0;
    for e in &block.fields {
        let Value::Keyed(damage, value) = &e.value else {
            return None;
        };
        if damage.eq_ignore_ascii_case("Default") || damage.eq_ignore_ascii_case("SMALL_ARMS") {
            coefficient = *value;
        }
    }
    Some(coefficient)
}
