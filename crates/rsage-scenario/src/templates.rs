//! One source-backed typed template/module-data catalog for both hosts.
use crate::definitions;
use rsage_assets::data::{Catalog, Entry, Things, Value};
use rsage_assets::{Error, Result, vfs::VirtualFileSystem};
use rsage_sim::objects::{DrawData, ModuleData, ThingTemplate};
use std::collections::BTreeMap;

/// Stock definitions loaded once through the original INI tables, plus the
/// simulation projections built from them on demand.
pub struct Store {
    catalog: Catalog,
    things: Things,
    templates: BTreeMap<(String, bool), ThingTemplate>,
}
impl Store {
    pub fn new(vfs: &VirtualFileSystem) -> Result<Self> {
        let catalog = Catalog::load(vfs)?;
        let things = Things::build(&catalog)?;
        Ok(Self {
            catalog,
            things,
            templates: Default::default(),
        })
    }
    pub fn load_unit(&mut self, name: &str) -> Result<&ThingTemplate> {
        self.load_projection(name, true)
    }
    pub fn load_projection(&mut self, name: &str, positioned: bool) -> Result<&ThingTemplate> {
        let key = (name.to_owned(), positioned);
        if !self.templates.contains_key(&key) {
            let thing = self
                .things
                .get(name)
                .ok_or_else(|| Error(format!("missing object definition {name}")))?;
            let definitions = definitions::load_named(&self.catalog, thing, positioned)?;
            // Modules selected by scenarios: the object's own Body/Behavior lines.
            let modules = thing
                .behaviors
                .iter()
                .filter(|m| !m.copied_from_default)
                .map(|m| match m.module.name.as_str() {
                    "ActiveBody" => ModuleData::ActiveBody {
                        tag: m.module.tag.clone(),
                    },
                    "AIUpdateInterface" => ModuleData::AttackUpdate {
                        tag: m.module.tag.clone(),
                    },
                    name => ModuleData::Unsupported {
                        tag: m.module.tag.clone(),
                        name: name.into(),
                    },
                })
                .collect();
            let draw = draw(thing)?;
            self.templates.insert(
                key.clone(),
                ThingTemplate {
                    definitions,
                    modules,
                    draw,
                },
            );
        }
        Ok(&self.templates[&key])
    }
}
fn token(value: &Value) -> Option<&str> {
    match value {
        Value::Tokens(t) if t.len() == 1 => Some(&t[0]),
        _ => None,
    }
}
/// Default model and the USING_WEAPON_A animation of the first W3DModelDraw.
fn draw(thing: &rsage_assets::data::ThingTemplate) -> Result<Option<DrawData>> {
    let Some(module) = thing.draws.iter().find(|m| m.module.name == "W3DModelDraw") else {
        return Ok(None);
    };
    let mut model = None;
    let mut animation = None;
    let mut mode = None;
    for e in &module.module.fields {
        let Value::Block { args, fields } = &e.value else {
            continue;
        };
        let state: &[Entry] = fields;
        if e.token == "DefaultConditionState" {
            if let Some(m) = state
                .iter()
                .filter(|f| f.token == "Model")
                .find_map(|f| token(&f.value))
            {
                model = Some(m.to_owned());
            }
        } else if e.token == "ConditionState" && args.len() == 1 && args[0] == "USING_WEAPON_A" {
            for f in state {
                match f.token.as_str() {
                    "Animation" => {
                        let name = token(&f.value).filter(|_| animation.is_none());
                        animation = Some(
                            name.ok_or_else(|| Error("ambiguous primary animation".into()))?
                                .to_owned(),
                        );
                    }
                    "AnimationMode" => {
                        if let Value::Index(i) = f.value {
                            let names = rsage_assets::data::table::names("TheAnimModeNames")
                                .unwrap_or_default();
                            mode = names.get(i as usize).map(|n| (*n).to_owned());
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(model.map(|model| DrawData {
        model,
        primary_animation: animation,
        primary_mode: mode,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsage_assets::profile;
    #[test]
    fn named_templates_share_cached_data_and_reject_unknown_blocks() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
            "../../target/test-templates/{}",
            std::process::id()
        ));
        let zh = root.join("zh");
        let generals = root.join("generals");
        std::fs::create_dir_all(zh.join("data/ini/object")).unwrap();
        std::fs::create_dir_all(&generals).unwrap();
        let object = |unit: &str, health: u32| {
            format!(
                "Object {unit}\nBody = ActiveBody body\nMaxHealth = {health}\nInitialHealth = {health}\nEnd\nBehavior = AIUpdateInterface ai\nEnd\nWeaponSet\nConditions = None\nWeapon = PRIMARY gun\nEnd\nArmorSet\nConditions = None\nArmor = armor\nEnd\nGeometry = CYLINDER\nGeometryMajorRadius = 7\nDraw = W3DModelDraw draw\nDefaultConditionState\nModel = MODEL\nEnd\nConditionState = USING_WEAPON_A\nAnimation = MODEL.FIRE\nAnimationMode = LOOP\nEnd\nEnd\nEnd\n"
            )
        };
        std::fs::write(
            zh.join("data/ini/object/units.ini"),
            object("First", 180) + &object("Second", 300),
        )
        .unwrap();
        std::fs::write(zh.join("data/ini/weapon.ini"),"Weapon gun\nPrimaryDamage = 5\nDelayBetweenShots = 100\nClipReloadTime = 700\nClipSize = 3\nDamageType = SMALL_ARMS\nAttackRange = 100\nEnd\n").unwrap();
        std::fs::write(
            zh.join("data/ini/armor.ini"),
            "Armor armor\nArmor = Default 100%\nEnd\n",
        )
        .unwrap();
        let vfs = VirtualFileSystem::mount(
            &profile::audit(&generals, &zh, "synthetic templates".into())
                .unwrap()
                .profile,
        )
        .unwrap();
        let mut store = Store::new(&vfs).unwrap();
        let first = store.load_unit("First").unwrap();
        assert_eq!(first.definitions.initial_health, 180.0);
        assert_eq!(
            first.draw.as_ref().unwrap().primary_animation.as_deref(),
            Some("MODEL.FIRE")
        );
        assert_eq!(first.modules[1].tag(), "ai");
        let address = first as *const ThingTemplate;
        assert_eq!(store.load_unit("First").unwrap() as *const _, address);
        assert_eq!(
            store
                .load_unit("Second")
                .unwrap()
                .definitions
                .initial_health,
            300.0
        );
        assert!(store.load_unit("Missing").is_err());
        // Zero Hour's block table has no ChildObject: INI::load rejects it.
        std::fs::write(
            zh.join("data/ini/object/child.ini"),
            "ChildObject Child First\nEnd\n",
        )
        .unwrap();
        let vfs = VirtualFileSystem::mount(
            &profile::audit(&generals, &zh, "synthetic templates".into())
                .unwrap()
                .profile,
        )
        .unwrap();
        let error = Store::new(&vfs).err().unwrap().0;
        assert!(error.contains("unknown block 'ChildObject'"), "{error}");
        std::fs::remove_dir_all(root).unwrap();
    }
}
