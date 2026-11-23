//! Read-only catalog/map preparation for the shared construction core.
use crate::templates::Store;
use rsage_assets::{
    Result,
    data::{Entry, Value},
    map,
    vfs::VirtualFileSystem,
};
use rsage_sim::construction::{Rules, Spec};
fn name(v: &Value) -> Option<&str> {
    match v {
        Value::Str(s) => Some(s),
        Value::Tokens(v) => v.first().map(String::as_str),
        _ => None,
    }
}
impl Store {
    pub fn construction_spec(&self, unit: &str) -> Result<Spec> {
        let t = self.thing(unit)?;
        let real = |key, default| t.field(key).and_then(Value::real).unwrap_or(default);
        let integer = |key, default| match t.field(key) {
            Some(Value::Int(v)) => *v,
            Some(Value::UInt(v)) => *v as i32,
            _ => default,
        };
        let mut allowed = vec![];
        if let Some(set) = t.field("CommandSet").and_then(name) {
            for e in self
                .catalog
                .definitions("CommandSet", set)
                .iter()
                .flat_map(|b| &b.fields)
            {
                let Some(button) = name(&e.value) else {
                    continue;
                };
                let fields: Vec<&Entry> = self
                    .catalog
                    .definitions("CommandButton", button)
                    .iter()
                    .flat_map(|b| &b.fields)
                    .collect();
                let get = |key| {
                    fields
                        .iter()
                        .rev()
                        .find(|e| e.token == key)
                        .and_then(|e| name(&e.value))
                };
                if matches!(get("Command"), Some("DOZER_CONSTRUCT" | "UNIT_BUILD"))
                    && let Some(target) = get("Object")
                {
                    allowed.push(target.into());
                }
            }
        }
        let ignore_prerequisites = matches!(t.field("Buildable"), Some(Value::Index(1)));
        let sciences: Vec<String> = t
            .prerequisites
            .iter()
            .filter(|e| e.token == "Science")
            .filter_map(|e| match &e.value {
                Value::Tokens(v) | Value::Strings(v) => v.first().cloned(),
                Value::Str(v) => Some(v.clone()),
                _ => None,
            })
            .collect();
        let prerequisites = if ignore_prerequisites {
            vec![]
        } else {
            t.prerequisites
                .iter()
                .filter(|e| e.token == "Object")
                .filter_map(|e| match &e.value {
                    Value::Tokens(v) | Value::Strings(v) => Some(v.clone()),
                    Value::Str(v) => Some(vec![v.clone()]),
                    _ => None,
                })
                .collect()
        };
        Ok(Spec {
            geometry: self.geometry(unit)?,
            height: self.geometry_heights(unit)?[0],
            cost: integer("BuildCost", 0),
            seconds: real("BuildTime", 0.0),
            energy: integer("EnergyProduction", 0),
            energy_bonus: integer("EnergyBonus", 0),
            allowed,
            prerequisites,
            sciences: if ignore_prerequisites {
                vec![]
            } else {
                sciences
            },
            buildable: !matches!(t.field("Buildable"), Some(Value::Index(2 | 3))),
            // ThingTemplate::parseMaxSimultaneous and getMaxSimultaneousOfType.
            maximum: match t.field("MaxSimultaneousOfType") {
                Some(v)
                    if name(v).is_some_and(|n| {
                        n.eq_ignore_ascii_case("DeterminedBySuperweaponRestriction")
                    }) =>
                {
                    self.superweapon_restriction
                }
                _ => integer("MaxSimultaneousOfType", 0).max(0) as u32,
            },
            link: t
                .field("MaxSimultaneousLinkKey")
                .and_then(name)
                .map(str::to_owned),
            exit_width: real("FactoryExitWidth", 0.0),
            bib_width: real("FactoryExtraBibWidth", 0.0),
        })
    }
    pub fn construction_rules(&self) -> Result<Rules> {
        let real = |key| {
            self.catalog
                .of_kind("GameData")
                .flat_map(|b| &b.fields)
                .filter(|e| e.token == key)
                .last()
                .and_then(|e| e.value.real())
                .ok_or_else(|| rsage_assets::Error(format!("missing construction GameData {key}")))
        };
        Ok(Rules {
            height_variation: real("AllowedHeightVariationForBuilding")?,
            edge_distance: real("MinDistFromEdgeOfMapForBuild")?,
            // Optional in GameData: the engine default is zero (no rule).
            supply_border: real("SupplyBuildBorder").unwrap_or(0.0),
            low_energy_penalty: real("LowEnergyPenaltyModifier")?,
            min_low_energy_speed: real("MinLowEnergyProductionSpeed")?,
            max_low_energy_speed: real("MaxLowEnergyProductionSpeed")?,
            // GlobalData default 100%.
            sell_percentage: real("SellPercentage").unwrap_or(1.0),
        })
    }
    pub fn construction_tiles(
        &self,
        vfs: &VirtualFileSystem,
        path: &str,
    ) -> Result<(Vec<bool>, usize, i32)> {
        let (map, _) = map::decode(&vfs.read(path)?)?;
        let blend = map.blend.as_ref().unwrap();
        // RestrictConstruction per texture class, resolved once rather than per cell.
        let class_restricted: Vec<bool> = blend
            .classes
            .iter()
            .map(|class| {
                self.catalog
                    .definitions("Terrain", &class.name)
                    .iter()
                    .flat_map(|b| &b.fields)
                    .rfind(|e| e.token == "RestrictConstruction")
                    .is_some_and(|e| matches!(e.value, Value::Bool(true)))
            })
            .collect();
        let restricted = blend
            .indices
            .iter()
            .map(|i| {
                let tile = (*i as u16 as usize) / 4;
                blend
                    .classes
                    .iter()
                    .position(|c| tile >= c.first_tile && tile < c.first_tile + c.num_tiles)
                    .is_some_and(|c| class_restricted[c])
            })
            .collect();
        Ok((restricted, map.width as usize, map.border as i32))
    }
}
