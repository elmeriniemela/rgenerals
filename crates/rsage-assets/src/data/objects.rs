//! ThingFactory/ThingTemplate load semantics over parsed Object/ObjectReskin blocks:
//! DefaultThingTemplate copies, module override rules, Add/Remove/ReplaceModule,
//! armor/weapon set replacement and KindOf +/- masks. INI_LOAD_OVERWRITE only.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use super::catalog::{Block, Catalog};
use super::parse::{Entry, Module, Value};
use super::table::{self, ModuleKind};
use crate::{Error, Result};
use serde::Serialize;
use std::collections::HashMap;

pub const DEFAULT_TEMPLATE: &str = "DefaultThingTemplate";

#[derive(Clone, Debug, Serialize)]
pub struct ModuleInfo {
    pub module: Module,
    pub interfaces: u32,
    pub ai: bool,
    pub copied_from_default: bool,
    pub inheritable: bool,
    pub overrideable_by_like_kind: bool,
}
#[derive(Clone, Debug, Default, Serialize)]
pub struct ThingTemplate {
    pub id: u32,
    pub name: String,
    pub file: String,
    pub reskinned_from: Option<String>,
    /// Last value of each plain field; flag fields hold the resolved set names.
    pub fields: Vec<(String, Value)>,
    pub behaviors: Vec<ModuleInfo>,
    pub draws: Vec<ModuleInfo>,
    pub client_updates: Vec<ModuleInfo>,
    pub armor_sets: Vec<Vec<Entry>>,
    pub weapon_sets: Vec<Vec<Entry>>,
    pub prerequisites: Vec<Entry>,
    /// AIUpdateModuleData::parseLocomotorSet entries (stored on the AI module data).
    pub locomotors: Vec<Vec<String>>,
    armor_copied_from_default: bool,
    weapons_copied_from_default: bool,
}
impl ThingTemplate {
    pub fn field(&self, token: &str) -> Option<&Value> {
        self.fields.iter().find(|(t, _)| t == token).map(|(_, v)| v)
    }
    pub fn kind_of(&self) -> &[String] {
        match self.field("KindOf") {
            Some(Value::Flags(f)) => f,
            _ => &[],
        }
    }
    pub fn is_kind_of(&self, kind: &str) -> bool {
        self.kind_of().iter().any(|k| k.eq_ignore_ascii_case(kind))
    }
    pub fn modules(&self) -> impl Iterator<Item = &ModuleInfo> {
        self.behaviors
            .iter()
            .chain(&self.draws)
            .chain(&self.client_updates)
    }
    fn set_copied_from_default(&mut self) {
        self.armor_copied_from_default = true;
        self.weapons_copied_from_default = true;
        for m in self
            .behaviors
            .iter_mut()
            .chain(&mut self.draws)
            .chain(&mut self.client_updates)
        {
            m.copied_from_default = true;
        }
    }
    fn list(&mut self, kind: ModuleKind) -> &mut Vec<ModuleInfo> {
        match kind {
            ModuleKind::Behavior => &mut self.behaviors,
            ModuleKind::Draw => &mut self.draws,
            ModuleKind::ClientUpdate => &mut self.client_updates,
        }
    }
    /// ThingTemplate::removeModuleInfo over all three lists.
    fn remove_module(&mut self, tag: &str) -> Option<String> {
        let mut removed = None;
        for list in [
            &mut self.behaviors,
            &mut self.draws,
            &mut self.client_updates,
        ] {
            if let Some(i) = list.iter().position(|m| m.module.tag == tag) {
                removed = Some(list.remove(i).module.name);
            }
        }
        removed
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Normal,
    AddRemoveReplace,
    Inheritable,
    OverrideableByLikeKind,
}
struct Parse<'a> {
    mode: Mode,
    replaced_name: Option<String>,
    replaced_tag: Option<String>,
    block: &'a Block,
}
fn err(block: &Block, line: usize, message: impl std::fmt::Display) -> Error {
    Error(format!(
        "{}:{line}: Object {}: {message}",
        block.file,
        block.name()
    ))
}

pub struct Things {
    pub templates: Vec<ThingTemplate>,
    index: HashMap<String, usize>,
}
impl Things {
    pub fn build(catalog: &Catalog) -> Result<Self> {
        let mut things = Things {
            templates: vec![],
            index: HashMap::new(),
        };
        for block in catalog
            .blocks
            .iter()
            .filter(|b| matches!(b.kind, "Object" | "ObjectReskin"))
        {
            things.parse_object_definition(block)?;
        }
        Ok(things)
    }
    pub fn get(&self, name: &str) -> Option<&ThingTemplate> {
        self.index.get(name).map(|&i| &self.templates[i])
    }
    /// ThingFactory::parseObjectDefinition under INI_LOAD_OVERWRITE.
    fn parse_object_definition(&mut self, block: &Block) -> Result<()> {
        let name = block.name().to_owned();
        let reskin_from =
            (block.kind == "ObjectReskin").then(|| block.args.get(1).cloned().unwrap_or_default());
        let i = match self.index.get(&name) {
            // Duplicate names load over the existing template (a debug-only crash).
            Some(&i) => i,
            None => {
                // ThingFactory::newTemplate copies DefaultThingTemplate when present.
                let mut t = match self.get(DEFAULT_TEMPLATE) {
                    Some(d) => {
                        let mut t = d.clone();
                        t.set_copied_from_default();
                        t.reskinned_from = None;
                        t
                    }
                    None => ThingTemplate::default(),
                };
                t.id = self.templates.len() as u32 + 1;
                t.name = name.clone();
                t.file = block.file.clone();
                self.index.insert(name, self.templates.len());
                self.templates.push(t);
                self.templates.len() - 1
            }
        };
        if let Some(from) = reskin_from {
            let source = self
                .get(&from)
                .ok_or_else(|| {
                    err(
                        block,
                        block.line,
                        format!("ObjectReskin must come after the original Object ({from})"),
                    )
                })?
                .clone();
            let t = &mut self.templates[i];
            let (id, name, file) = (t.id, t.name.clone(), t.file.clone());
            *t = source;
            t.id = id;
            t.name = name;
            t.file = file;
            t.set_copied_from_default();
            t.reskinned_from = Some(from);
        }
        let mut p = Parse {
            mode: Mode::Normal,
            replaced_name: None,
            replaced_tag: None,
            block,
        };
        apply(&mut self.templates[i], &block.fields, &mut p)
    }
}

fn apply(t: &mut ThingTemplate, entries: &[Entry], p: &mut Parse) -> Result<()> {
    for e in entries {
        let block = p.block;
        match (e.token.as_str(), &e.value) {
            (_, Value::Module(m)) => add_module(t, m, e.line, p)?,
            (
                "AddModule" | "InheritableModule" | "OverrideableByLikeKind",
                Value::Block { fields, .. },
            ) => {
                if p.mode != Mode::Normal {
                    return Err(err(block, e.line, format!("nested {}", e.token)));
                }
                p.mode = match e.token.as_str() {
                    "AddModule" => Mode::AddRemoveReplace,
                    "InheritableModule" => Mode::Inheritable,
                    _ => Mode::OverrideableByLikeKind,
                };
                apply(t, fields, p)?;
                p.mode = Mode::Normal;
            }
            ("RemoveModule", Value::Tokens(args)) => {
                if p.mode != Mode::Normal {
                    return Err(err(block, e.line, "nested RemoveModule"));
                }
                let tag = args
                    .first()
                    .ok_or_else(|| err(block, e.line, "RemoveModule needs a tag"))?;
                t.remove_module(tag).ok_or_else(|| {
                    err(block, e.line, format!("RemoveModule {tag} was not found"))
                })?;
            }
            ("ReplaceModule", Value::Block { args, fields }) => {
                if p.mode != Mode::Normal {
                    return Err(err(block, e.line, "nested ReplaceModule"));
                }
                let tag = args
                    .first()
                    .ok_or_else(|| err(block, e.line, "ReplaceModule needs a tag"))?;
                let name = t.remove_module(tag).ok_or_else(|| {
                    err(block, e.line, format!("ReplaceModule {tag} was not found"))
                })?;
                p.mode = Mode::AddRemoveReplace;
                p.replaced_name = Some(name);
                p.replaced_tag = Some(tag.clone());
                apply(t, fields, p)?;
                p.replaced_name = None;
                p.replaced_tag = None;
                p.mode = Mode::Normal;
            }
            ("ArmorSet", Value::Block { fields, .. }) => {
                if t.armor_copied_from_default {
                    t.armor_copied_from_default = false;
                    t.armor_sets.clear();
                }
                t.armor_sets.push(fields.clone());
            }
            ("WeaponSet", Value::Block { fields, .. }) => {
                if t.weapons_copied_from_default {
                    t.weapons_copied_from_default = false;
                    t.weapon_sets.clear();
                }
                t.weapon_sets.push(fields.clone());
            }
            ("Prerequisites", Value::Block { fields, .. }) => {
                t.prerequisites.extend(fields.iter().cloned())
            }
            ("Locomotor", Value::Tokens(args)) => {
                // friend_getAIModuleInfo: the first behavior whose data is AI module data.
                if !t.behaviors.iter().any(|m| m.ai) {
                    return Err(err(block, e.line, "Locomotor without an AIUpdate block"));
                }
                t.locomotors.push(args.clone());
            }
            (token, Value::Flags(tokens)) if token == "KindOf" => {
                let names = table::bit_names("KindOfMaskType::parseFromINI").unwrap_or_default();
                let previous = t.kind_of().to_vec();
                set_field(
                    t,
                    token,
                    Value::Flags(apply_flags(&previous, tokens, names)),
                );
            }
            (token, value) => set_field(t, token, value.clone()),
        }
    }
    Ok(())
}
fn set_field(t: &mut ThingTemplate, token: &str, value: Value) {
    match t.fields.iter_mut().find(|(k, _)| k == token) {
        Some(slot) => slot.1 = value,
        None => t.fields.push((token.to_owned(), value)),
    }
}
/// BitFlags::parse: NONE clears, plain names replace, +/- edit the previous mask.
pub fn apply_flags(previous: &[String], tokens: &[String], names: &[&str]) -> Vec<String> {
    let mut bits: Vec<bool> = names
        .iter()
        .map(|n| previous.iter().any(|p| p.eq_ignore_ascii_case(n)))
        .collect();
    let mut normal = false;
    for token in tokens {
        if token.eq_ignore_ascii_case("NONE") {
            bits.iter_mut().for_each(|b| *b = false);
            break;
        }
        let (set, name) = match token.as_bytes()[0] {
            b'+' => (true, &token[1..]),
            b'-' => (false, &token[1..]),
            _ => {
                if !normal {
                    bits.iter_mut().for_each(|b| *b = false);
                    normal = true;
                }
                (true, token.as_str())
            }
        };
        if let Some(i) = names.iter().position(|n| n.eq_ignore_ascii_case(name)) {
            bits[i] = set;
        }
    }
    names
        .iter()
        .zip(bits)
        .filter(|(_, b)| *b)
        .map(|(n, _)| (*n).to_owned())
        .collect()
}

/// ThingTemplate::parseModuleName after the module data has been parsed.
fn add_module(t: &mut ThingTemplate, m: &Module, line: usize, p: &Parse) -> Result<()> {
    let block = p.block;
    let entry = table::module(&m.name, m.kind)
        .ok_or_else(|| err(block, line, format!("unknown module {}", m.name)))?;
    // Not an override load: drop default-copied modules sharing an interface.
    for kind in [
        ModuleKind::Behavior,
        ModuleKind::Draw,
        ModuleKind::ClientUpdate,
    ] {
        clear_copied_from_default(t, kind, entry.interfaces, &m.name);
    }
    if p.mode == Mode::AddRemoveReplace {
        if p.replaced_name.as_ref().is_some_and(|n| n != &m.name) {
            return Err(err(
                block,
                line,
                format!(
                    "ReplaceModule must replace a {} with the same type, not {}",
                    p.replaced_name.as_ref().unwrap(),
                    m.name
                ),
            ));
        }
        if p.replaced_tag.as_ref() == Some(&m.tag) {
            return Err(err(
                block,
                line,
                format!("ReplaceModule must specify a new, unique tag for {}", m.tag),
            ));
        }
    }
    let list = t.list(m.kind);
    if entry.ai {
        list.retain(|x| !x.ai); // ModuleInfo::clearAiModuleInfo
    }
    list.push(ModuleInfo {
        module: m.clone(),
        interfaces: entry.interfaces,
        ai: entry.ai,
        copied_from_default: false,
        inheritable: p.mode == Mode::Inheritable,
        overrideable_by_like_kind: p.mode == Mode::OverrideableByLikeKind,
    });
    Ok(())
}

/// ModuleInfo::clearCopiedFromDefaultEntries.
fn clear_copied_from_default(
    t: &mut ThingTemplate,
    kind: ModuleKind,
    interfaces: u32,
    new_name: &str,
) {
    const IMMUNE: &[&str] = &[
        "AIRCRAFT",
        "SHRUBBERY",
        "OPTIMIZED_TREE",
        "STRUCTURE",
        "DRAWABLE_ONLY",
        "MOB_NEXUS",
        "IGNORED_IN_GUI",
        "CLEARED_BY_BUILD",
        "DEFENSIVE_WALL",
        "BALLISTIC_MISSILE",
        "SUPPLY_SOURCE",
        "BOAT",
        "INERT",
        "BRIDGE",
        "LANDMARK_BRIDGE",
        "BRIDGE_TOWER",
    ];
    const CANDIDATE: &[&str] = &["SCORE", "VEHICLE", "INFANTRY", "PORTABLE_STRUCTURE"];
    let disallowed = IMMUNE.iter().any(|k| t.is_kind_of(k));
    let candidate = CANDIDATE.iter().any(|k| t.is_kind_of(k));
    let trainable = matches!(t.field("IsTrainable"), Some(Value::Bool(true)));
    t.list(kind).retain(|it| {
        if it.interfaces & interfaces == 0 || !it.copied_from_default {
            return true;
        }
        if it.inheritable {
            !(it.module.tag == "ModuleTag_DefaultAutoHealBehavior" && !trainable)
        } else if it.overrideable_by_like_kind {
            !(it.module.name == new_name || disallowed || !candidate)
        } else {
            false
        }
    });
}
