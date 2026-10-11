//! One source-backed typed template/module-data catalog for both hosts.
use crate::definitions::{self, Sources};
use rsage_assets::{Error, Result, vfs::VirtualFileSystem};
use rsage_sim::objects::{DrawData, ModuleData, ThingTemplate};
use std::collections::BTreeMap;

pub struct Store<'a> {
    sources: Sources<'a>,
    templates: BTreeMap<(String, String, bool), ThingTemplate>,
}
impl<'a> Store<'a> {
    pub fn new(vfs: &'a VirtualFileSystem) -> Self {
        Self {
            sources: Sources::new(vfs),
            templates: Default::default(),
        }
    }
    pub fn load_unit(&mut self, name: &str) -> Result<&ThingTemplate> {
        let path = self.sources.locate(name)?;
        self.load(name, &path)
    }
    pub fn load(&mut self, name: &str, path: &str) -> Result<&ThingTemplate> {
        self.load_projection(name, path, true)
    }
    pub fn load_projection(
        &mut self,
        name: &str,
        path: &str,
        positioned: bool,
    ) -> Result<&ThingTemplate> {
        let key = (
            name.to_owned(),
            rsage_assets::normalize_path(path)?,
            positioned,
        );
        if !self.templates.contains_key(&key) {
            let definitions = definitions::load_named(&mut self.sources, name, path, positioned)?;
            let object = self.sources.object(name, path)?;
            let mut modules = vec![];
            for row in &object {
                if row[0].eq_ignore_ascii_case("Body") || row[0].eq_ignore_ascii_case("Behavior") {
                    if row.len() != 3 {
                        return Err(Error("module requires type and tag".into()));
                    }
                    modules.push(match row[1].as_str() {
                        "ActiveBody" => ModuleData::ActiveBody {
                            tag: row[2].clone(),
                        },
                        "AIUpdateInterface" => ModuleData::AttackUpdate {
                            tag: row[2].clone(),
                        },
                        name => ModuleData::Unsupported {
                            tag: row[2].clone(),
                            name: name.into(),
                        },
                    });
                }
            }
            let draw = draw(&object)?;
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
/// Draw data is collected by the same object-span reader as weapon/body/module data.
fn draw(rows: &[definitions::Row]) -> Result<Option<DrawData>> {
    let Some(start) = rows
        .iter()
        .position(|r| r[0] == "Draw" && r.get(1).is_some_and(|s| s == "W3DModelDraw"))
    else {
        return Ok(None);
    };
    let mut state = "";
    let mut model = None;
    let mut animation = None;
    let mut mode = None;
    for row in &rows[start + 1..] {
        match row[0].as_str() {
            "DefaultConditionState" => state = "default",
            "ConditionState" | "TransitionState" => {
                state =
                    if row.len() == 2 && row[0] == "ConditionState" && row[1] == "USING_WEAPON_A" {
                        "fire"
                    } else {
                        "other"
                    }
            }
            "End" => {
                if state.is_empty() {
                    break;
                }
                state = "";
            }
            "Model" if state == "default" && row.len() == 2 => model = Some(row[1].clone()),
            "Animation" if state == "fire" => {
                if row.len() != 2 || animation.is_some() {
                    return Err(Error("ambiguous primary animation".into()));
                }
                animation = Some(row[1].clone());
            }
            "AnimationMode" if state == "fire" && row.len() == 2 => mode = Some(row[1].clone()),
            _ => {}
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
    fn named_templates_share_cached_data_and_reject_unsupported_inheritance() {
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
            object("First", 180) + &object("Second", 300) + "ChildObject Child First\nEnd\n",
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
        let mut store = Store::new(&vfs);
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
        assert!(
            store
                .load_unit("Child")
                .unwrap_err()
                .0
                .contains("ChildObject")
        );
        assert!(store.load_unit("Missing").is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
