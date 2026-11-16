//! Original ArmorTemplate table/adjustDamage and the supported ActiveBody domain.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use crate::damage_types::DamageType;
use serde::{Deserialize, Serialize};

/// `ArmorSetType` bits (`ArmorSetFlags::s_bitNameList` order).
pub const ARMORSET_VETERAN: u32 = 0;
pub const ARMORSET_PLAYER_UPGRADE: u32 = 3;
pub const ARMORSET_SECOND_LIFE: u32 = 5;

/// One `ArmorTemplateSet` of a template: its Conditions bits and its armor.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetSpec {
    pub conditions: u32,
    /// None for `Armor = None` (damage passes unadjusted) or an unported armor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armor: Option<ArmorTable>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unported: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ArmorTable(pub Vec<f32>);
impl Default for ArmorTable {
    fn default() -> Self {
        Self(vec![1.0; DamageType::ALL.len()])
    }
}
impl ArmorTable {
    /// INI order matters: Default replaces every coefficient, including prior overrides.
    pub fn set(&mut self, name: &str, coefficient: f32) -> Result<(), String> {
        if !coefficient.is_finite() || !self.validate() {
            return Err("invalid armor coefficient/table".into());
        }
        if name.eq_ignore_ascii_case("Default") {
            self.0.fill(coefficient);
        } else {
            let kind = DamageType::from_name(name)
                .ok_or_else(|| format!("unknown armor damage type {name}"))?;
            self.0[kind as usize] = coefficient;
        }
        Ok(())
    }
    pub fn validate(&self) -> bool {
        self.0.len() == DamageType::ALL.len() && self.0.iter().all(|v| v.is_finite())
    }
    pub fn adjust_damage(&self, kind: DamageType, mut damage: f32) -> f32 {
        if matches!(
            kind,
            DamageType::Unresistable | DamageType::SubdualUnresistable
        ) {
            return damage;
        }
        damage *= self.0[kind as usize];
        if damage < 0.0 {
            damage = 0.0;
        }
        damage
    }
}
impl DamageType {
    /// These types require other ActiveBody paths, not health subtraction.
    pub fn supported_health_damage(self) -> bool {
        !matches!(self, Self::Healing | Self::KillPilot)
    }
    /// `IsSubdualDamage`.
    pub fn is_subdual(self) -> bool {
        matches!(
            self,
            Self::SubdualMissile
                | Self::SubdualVehicle
                | Self::SubdualBuilding
                | Self::SubdualUnresistable
        )
    }
}
