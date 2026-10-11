//! Narrow stock-definition projection for the explicit weapon/body probe.
use rsage_assets::{Error, Result, ini, vfs::VirtualFileSystem};
use rsage_sim::Definitions;

pub(crate) type Row = Vec<String>;
pub struct Sources<'a> {
    vfs: &'a VirtualFileSystem,
    rows: std::collections::BTreeMap<String, Vec<Row>>,
}
impl<'a> Sources<'a> {
    pub fn new(vfs: &'a VirtualFileSystem) -> Self {
        Self {
            vfs,
            rows: Default::default(),
        }
    }
    fn rows(&mut self, path: &str) -> Result<Vec<Row>> {
        let key = rsage_assets::normalize_path(path)?;
        if !self.rows.contains_key(&key) {
            let rows = ini::lines(&self.vfs.read(&key)?, &key)?
                .iter()
                .map(|line| {
                    ini::Tokens::new(&line.text)
                        .map(str::to_owned)
                        .collect::<Row>()
                })
                .filter(|r| !r.is_empty())
                .collect();
            self.rows.insert(key.clone(), rows);
        }
        Ok(self.rows[&key].clone())
    }
    pub(crate) fn locate(&mut self, unit: &str) -> Result<String> {
        let mut found = None;
        for path in self.vfs.ini_load_order("data/ini/object")? {
            if self.rows(&path)?.iter().any(|r| {
                matches!(r[0].to_ascii_lowercase().as_str(), "object" | "childobject")
                    && r.get(1).is_some_and(|s| s == unit)
            }) {
                if found.is_some() {
                    return Err(Error(format!("duplicate object definition {unit}")));
                }
                found = Some(path);
            }
        }
        found.ok_or_else(|| Error(format!("missing object definition {unit}")))
    }
    pub(crate) fn object(&mut self, unit: &str, path: &str) -> Result<Vec<Row>> {
        let objects = self.rows(path)?;
        object_rows(&objects, unit)
    }
}
fn flat_blocks<'a>(rows: &'a [Row], kind: &str) -> Result<Vec<(&'a Row, &'a [Row])>> {
    let mut result = vec![];
    for (i, r) in rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r[0].eq_ignore_ascii_case(kind))
    {
        let end = rows[i + 1..]
            .iter()
            .position(|r| r[0].eq_ignore_ascii_case("End"))
            .ok_or_else(|| Error(format!("unterminated {kind} block")))?
            + i
            + 1;
        result.push((r, &rows[i + 1..end]));
    }
    Ok(result)
}
fn named<'a>(rows: &'a [Row], kind: &str, name: &str) -> Result<&'a [Row]> {
    let found: Vec<_> = flat_blocks(rows, kind)?
        .into_iter()
        .filter(|(r, _)| r.get(1).is_some_and(|s| s == name))
        .collect();
    if found.len() != 1 {
        return Err(Error(format!("expected one {kind} {name}")));
    }
    Ok(found[0].1)
}
fn one(row: &Row, count: usize) -> Result<&str> {
    if row.len() != count {
        return Err(Error(format!("unsupported field syntax: {row:?}")));
    }
    Ok(&row[1])
}
fn finite(token: &str) -> Result<f32> {
    let n = ini::scan_real(token)?;
    if !n.is_finite() {
        return Err(Error("non-finite definition value".into()));
    }
    Ok(n)
}
fn frames(token: &str) -> Result<u32> {
    let ms = ini::scan_unsigned_int(token)?;
    if ms > 10_000_000 {
        return Err(Error("duration outside probe domain".into()));
    }
    Ok(rsage_compat::numeric::milliseconds_to_frames(ms))
}

fn object_rows(objects: &[Row], unit: &str) -> Result<Vec<Row>> {
    let matching: Vec<_> = objects
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            (r[0].eq_ignore_ascii_case("Object") || r[0].eq_ignore_ascii_case("ChildObject"))
                && r.get(1).is_some_and(|n| n == unit)
        })
        .collect();
    if matching.len() != 1 {
        return Err(Error(format!("expected one Object definition for {unit}")));
    }
    let (start, header) = matching[0];
    if !header[0].eq_ignore_ascii_case("Object") {
        return Err(Error("ChildObject inheritance unsupported".into()));
    }
    // Only this stock object's known block grammar is supported. In particular,
    // Prerequisites/Object is a field, not another root object definition.
    let mut depth = 1_u32;
    let mut end = None;
    for (i, r) in objects.iter().enumerate().skip(start + 1) {
        match r[0].to_ascii_lowercase().as_str() {
            "draw"
            | "defaultconditionstate"
            | "conditionstate"
            | "transitionstate"
            | "weaponset"
            | "armorset"
            | "prerequisites"
            | "body"
            | "behavior"
            | "unitspecificsounds"
            | "unitspecificfx" => depth += 1,
            "end" => {
                depth -= 1;
                if depth == 0 {
                    end = Some(i);
                    break;
                }
            }
            _ => {}
        }
    }
    let end = end.ok_or_else(|| Error("unterminated object".into()))?;
    Ok(objects[start + 1..end].to_vec())
}
pub fn load_named(
    sources: &mut Sources<'_>,
    unit: &str,
    path: &str,
    positioned: bool,
) -> Result<Definitions> {
    let object = sources.object(unit, path)?;
    let object = object.as_slice();
    let bodies = flat_blocks(object, "Body")?;
    if bodies.len() != 1 || bodies[0].0.get(1).map(String::as_str) != Some("ActiveBody") {
        return Err(Error("probe requires one ActiveBody".into()));
    }
    let mut max_health = None;
    let mut initial_health = None;
    for r in bodies[0].1 {
        match r[0].to_ascii_lowercase().as_str() {
            "maxhealth" => max_health = Some(finite(one(r, 2)?)?),
            "initialhealth" => initial_health = Some(finite(one(r, 2)?)?),
            _ => return Err(Error(format!("unsupported ActiveBody field: {}", r[0]))),
        }
    }
    let default_set = |kind: &str| -> Result<&[Row]> {
        let sets: Vec<_> = flat_blocks(object, kind)?
            .into_iter()
            .filter(|(_, body)| {
                body.iter().any(|r| {
                    r.len() == 2
                        && r[0].eq_ignore_ascii_case("Conditions")
                        && r[1].eq_ignore_ascii_case("None")
                })
            })
            .collect();
        if sets.len() != 1 {
            return Err(Error(format!("expected one unconditional {kind}")));
        }
        Ok(sets[0].1)
    };
    let weapon_set = default_set("WeaponSet")?;
    let weapons: Vec<_> = weapon_set
        .iter()
        .filter(|r| r[0].eq_ignore_ascii_case("Weapon"))
        .collect();
    if weapons.len() != 1 || weapons[0].len() != 3 || weapons[0][1] != "PRIMARY" {
        return Err(Error("probe supports one primary weapon".into()));
    }
    if weapon_set
        .iter()
        .any(|r| !matches!(r[0].to_ascii_lowercase().as_str(), "conditions" | "weapon"))
    {
        return Err(Error("unsupported unconditional WeaponSet field".into()));
    }
    let armor_set = default_set("ArmorSet")?;
    if armor_set.iter().any(|r| {
        !matches!(
            r[0].to_ascii_lowercase().as_str(),
            "conditions" | "armor" | "damagefx"
        )
    }) {
        return Err(Error("unsupported unconditional ArmorSet field".into()));
    }
    let armors: Vec<_> = armor_set
        .iter()
        .filter(|r| r[0].eq_ignore_ascii_case("Armor"))
        .collect();
    if armors.len() != 1 {
        return Err(Error("probe requires one armor".into()));
    }
    let armor = one(armors[0], 2)?.to_owned();
    let weapon = weapons[0][2].clone();
    let weapon_rows = sources.rows("Data/INI/Weapon.ini")?;
    let w = named(&weapon_rows, "Weapon", &weapon)?;
    let mut d = Definitions {
        unit: unit.into(),
        weapon,
        armor,
        max_health: max_health.ok_or_else(|| Error("missing MaxHealth".into()))?,
        initial_health: initial_health.ok_or_else(|| Error("missing InitialHealth".into()))?,
        damage: 0.0,
        small_arms_coefficient: 1.0,
        delay_frames: 0,
        reload_frames: 0,
        clip_size: 0,
        range: None,
        excluded_modules: object
            .iter()
            .filter(|r| r[0].eq_ignore_ascii_case("Behavior"))
            .map(|r| r[1..].join(" "))
            .collect(),
    };
    let mut damage_type = String::new();
    for r in w {
        match r[0].to_ascii_lowercase().as_str() {
            "primarydamage" => d.damage = finite(one(r, 2)?)?,
            "delaybetweenshots" => d.delay_frames = frames(one(r, 2)?)?,
            "clipreloadtime" => d.reload_frames = frames(one(r, 2)?)?,
            "clipsize" => d.clip_size = ini::scan_unsigned_int(one(r, 2)?)?,
            "damagetype" => damage_type = one(r, 2)?.into(),
            "deathtype" | "projectileobject" => {
                let value = one(r, 2)?;
                if !(r[0].eq_ignore_ascii_case("DeathType") && value.eq_ignore_ascii_case("NORMAL")
                    || r[0].eq_ignore_ascii_case("ProjectileObject")
                        && value.eq_ignore_ascii_case("NONE"))
                {
                    return Err(Error(format!("unsupported projectile/death: {r:?}")));
                }
            }
            "primarydamageradius"
            | "secondarydamage"
            | "secondarydamageradius"
            | "preattackdelay" => {
                if finite(one(r, 2)?)? != 0.0 {
                    return Err(Error(format!("unsupported nonzero {}", r[0])));
                }
            }
            "attackrange" => {
                let value = finite(one(r, 2)?)?;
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
            "weaponspeed" => {
                if finite(one(r, 2)?)? <= 0.0 {
                    return Err(Error("invalid range/speed".into()));
                }
            }
            "autoreloadsclip" => {
                if !ini::scan_bool(one(r, 2)?)? {
                    return Err(Error("manual reload unsupported".into()));
                }
            }
            "weaponbonus" => {
                if r.len() != 4
                    || r[1] != "DRONE_SPOTTING"
                    || !["RATE_OF_FIRE", "RANGE", "DAMAGE"].contains(&r[2].as_str())
                {
                    return Err(Error(format!("unsupported bonus: {r:?}")));
                }
                ini::scan_percent(&r[3])?; // condition is explicitly inactive in this probe
            }
            "firefx" | "veterancyfirefx" | "firesound" | "radiusdamageaffects" => {}
            _ => return Err(Error(format!("unsupported weapon field {}", r[0]))),
        }
    }
    if damage_type != "SMALL_ARMS" {
        return Err(Error("probe only supports SMALL_ARMS".into()));
    }
    let armor_rows = sources.rows("Data/INI/Armor.ini")?;
    for r in named(&armor_rows, "Armor", &d.armor)? {
        if r.len() != 3 || !r[0].eq_ignore_ascii_case("Armor") {
            return Err(Error("unsupported armor field".into()));
        }
        let coefficient = ini::scan_percent(&r[2])?;
        if r[1].eq_ignore_ascii_case("Default") || r[1].eq_ignore_ascii_case("SMALL_ARMS") {
            d.small_arms_coefficient = coefficient;
        }
    }
    if positioned {
        let field = |name: &str| -> Result<&str> {
            let matching: Vec<_> = object
                .iter()
                .filter(|r| r[0].eq_ignore_ascii_case(name))
                .collect();
            if matching.len() != 1 {
                return Err(Error(format!("expected one Ranger {name}")));
            }
            one(matching[0], 2)
        };
        if field("Geometry")? != "CYLINDER" {
            return Err(Error("range probe supports stock cylinder only".into()));
        }
        let radius = finite(field("GeometryMajorRadius")?)?;
        d.range
            .as_mut()
            .ok_or_else(|| Error("missing AttackRange".into()))?
            .bounding_circle_radius = radius;
        // Original WeaponTemplate constructor default minimum range is zero.
    }
    d.validate().map_err(Error)?;
    Ok(d)
}
