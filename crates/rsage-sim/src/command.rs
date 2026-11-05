//! `CommandButton` definitions as `Object::doCommandButton` uses them; the dispatch
//! lives in `objects/command.rs`. See docs/SCRIPTS.md#command-buttons.
use serde::{Deserialize, Serialize};

/// One `CommandButton`: its `Command` type token and the targets it names.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Button {
    pub name: String,
    /// The `Command` token, for example `OBJECT_UPGRADE` or `UNIT_BUILD`.
    pub command: String,
    /// `Upgrade`, `Object` and `SpecialPower`.
    pub upgrade: Option<String>,
    pub object: Option<String>,
    pub special_power: Option<String>,
}
