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
    /// `Options` tokens (`ButtonOptions`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// `Science` requirements of an upgrade button.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sciences: Vec<String>,
    /// `WeaponSlot` (0 primary) and `MaxShotsToFire` of a weapon button.
    #[serde(default)]
    pub weapon_slot: usize,
    #[serde(default = "no_max_shots")]
    pub max_shots: i32,
}
fn no_max_shots() -> i32 {
    0x7fff_ffff
}

impl Button {
    pub fn has_option(&self, option: &str) -> bool {
        self.options.iter().any(|o| o == option)
    }
    /// The button's OPTION_ONE..OPTION_THREE as 1..3, 0 for none.
    pub fn option(&self) -> u8 {
        ["OPTION_ONE", "OPTION_TWO", "OPTION_THREE"]
            .iter()
            .position(|o| self.has_option(o))
            .map_or(0, |i| i as u8 + 1)
    }
}

/// `CommandSet`s: each template's `CommandSet` name, and every set's (1-based slot,
/// button) entries by its name.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Sets {
    pub templates: std::collections::BTreeMap<String, String>,
    pub named: std::collections::BTreeMap<String, Vec<(usize, String)>>,
}

/// `CanMakeType`: why `BuildAssistant::canMakeUnit` refuses a build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanMake {
    Ok,
    NoPrereq,
    NoMoney,
    QueueFull,
    ParkingPlacesFull,
    MaxedOutForPlayer,
}

/// `CommandAvailability`: how the control bar shows a button for one object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    /// COMMAND_HIDDEN.
    Hidden,
    /// COMMAND_RESTRICTED: gray, not pressable.
    Restricted,
    /// COMMAND_CANT_AFFORD as upgrade buttons use it: already done or in production.
    Done,
    /// COMMAND_NOT_READY: a recharging special power.
    NotReady,
    /// COMMAND_AVAILABLE.
    Ready,
}
