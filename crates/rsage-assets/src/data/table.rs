//! Lookup over the generated FieldParse tables, module registry and name lists.
use super::tables;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::OnceLock;

pub struct Field {
    /// `None` is the original catch-all entry (`{ 0, parser, ... }`).
    pub token: Option<&'static str>,
    pub parser: &'static str,
    pub user: &'static str,
}
pub struct Table {
    pub id: &'static str,
    pub file: &'static str,
    pub fields: &'static [Field],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum ModuleKind {
    Behavior,
    Draw,
    ClientUpdate,
}
pub struct ModuleEntry {
    pub name: &'static str,
    pub kind: ModuleKind,
    pub interfaces: u32,
    pub ai: bool,
    pub data: &'static str,
    pub tables: &'static [&'static str],
    /// Virtual `getUpdatePhase()` of the module class.
    pub phase: &'static str,
    /// Base-to-derived constructors that set wake frames or draw random values,
    /// each with the update phase resolved while that constructor runs.
    pub constructors: &'static [(&'static str, &'static str)],
}
pub const MODULEINTERFACE_BODY: u32 = 0x20;

struct Index {
    tables: HashMap<&'static str, &'static Table>,
    modules: HashMap<(String, ModuleKind), &'static ModuleEntry>,
    names: HashMap<&'static str, &'static [&'static str]>,
    blocks: HashMap<&'static str, &'static [(&'static str, &'static str)]>,
    chains: HashMap<&'static str, &'static [&'static str]>,
}
fn index() -> &'static Index {
    static INDEX: OnceLock<Index> = OnceLock::new();
    INDEX.get_or_init(|| Index {
        tables: tables::TABLES.iter().map(|t| (t.id, t)).collect(),
        // ModuleFactory::makeDecoratedNameKey: names are case-sensitive per type.
        modules: tables::MODULES
            .iter()
            .map(|m| ((m.name.to_owned(), m.kind), m))
            .collect(),
        names: tables::NAME_LISTS.iter().map(|(k, v)| (*k, *v)).collect(),
        blocks: tables::BLOCK_PARSERS
            .iter()
            .map(|(k, v)| (*k, *v))
            .collect(),
        chains: tables::CHAINS.iter().map(|(k, v)| (*k, *v)).collect(),
    })
}

pub fn table(id: &str) -> &'static Table {
    index()
        .tables
        .get(id)
        .unwrap_or_else(|| panic!("generated table {id} missing"))
}
pub fn module(name: &str, kind: ModuleKind) -> Option<&'static ModuleEntry> {
    index().modules.get(&(name.to_owned(), kind)).copied()
}
pub fn chain(class: &str) -> Vec<&'static Table> {
    index()
        .chains
        .get(class)
        .map(|ids| ids.iter().map(|id| table(id)).collect())
        .unwrap_or_default()
}
/// Sub-table references of a parser that reads further lines, if it does.
pub fn block_parser(parser: &str) -> Option<&'static [(&'static str, &'static str)]> {
    index().blocks.get(parser).copied()
}
/// Resolve a FieldParse userData expression naming a `const char*[]` list.
pub fn names(user: &str) -> Option<&'static [&'static str]> {
    let key = user.trim().trim_start_matches("(void*)").trim();
    let key = key.trim_start_matches('&').trim();
    if let Some(class) = key.strip_suffix("::getBitNames()") {
        return bit_names(&format!("{class}::parseFromINI"));
    }
    let i = index();
    i.names.get(key).copied().or_else(|| {
        let mut hits = i
            .names
            .iter()
            .filter(|(k, _)| k.rsplit("::").next() == Some(key));
        match (hits.next(), hits.next()) {
            (Some((_, v)), None) => Some(*v),
            _ => None,
        }
    })
}
/// `BitFlags<N>::s_bitNameList` for a mask type's parseFromINI.
pub fn bit_names(parser: &str) -> Option<&'static [&'static str]> {
    let class = parser.rsplit_once("::")?.0;
    index()
        .names
        .get(format!("{class}::s_bitNameList").as_str())
        .copied()
}
