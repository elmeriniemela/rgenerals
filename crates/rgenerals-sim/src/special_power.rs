//! `SpecialPowerTemplate` data and the `SpecialPowerModule` ready-frame state; world
//! lifecycle in `objects/special_power.rs`. See docs/SCRIPTS.md#special-power-readiness.
use serde::{Deserialize, Serialize};

/// One `SpecialPower` definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Template {
    pub name: String,
    /// `ReloadTime` in frames.
    pub reload: u32,
    /// `SharedSyncedTimer`: the ready frame lives in the player.
    pub shared: bool,
    /// `RequiredScience`.
    pub science: Option<String>,
    /// `RadiusCursorRadius`.
    #[serde(default)]
    pub radius: f32,
    /// `Enum`: the SpecialPowerType name (SPECIAL_...).
    #[serde(default)]
    pub kind: String,
    /// `ViewObjectRange` and `ViewObjectDuration` (frames) of the view object.
    #[serde(default)]
    pub view_range: f32,
    #[serde(default)]
    pub view_duration: u32,
    /// `ShortcutPower`: the side-bar shortcut may fire it.
    #[serde(default)]
    pub shortcut: bool,
    /// `AcademyClassify` ACT_SUPERPOWER.
    #[serde(default)]
    pub academy_superpower: bool,
}

/// The special power modules of one object template (`MODULEINTERFACE_SPECIAL_POWER`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    /// Each module's `SpecialPowerTemplate` and `StartsPaused`.
    pub modules: Vec<(String, bool)>,
    /// A `SpecialPowerCreate` module runs `onSpecialPowerCreation` on build complete.
    pub create: bool,
    /// What each module (same order as `modules`) does when fired.
    #[serde(default)]
    pub kinds: Vec<Kind>,
    /// Each module's `ScriptedSpecialPowerOnly` (same order as `modules`).
    #[serde(default)]
    pub script_only: Vec<bool>,
}

/// `OCLSpecialPowerModuleData::m_createLoc`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CreateLocation {
    EdgeNearSource,
    EdgeNearTarget,
    AtLocation,
    UseOwnerObject,
    AboveLocation,
    EdgeFarthestFromTarget,
}
/// The module behind a special power.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Kind {
    /// `CashBountyPower`: Bounty (parsePercentToReal) of a killed enemy's build cost.
    CashBounty { bounty: f32 },
    /// `OCLSpecialPower`: the default list, science upgrades of it and where it starts.
    Ocl {
        ocl: String,
        upgrades: Vec<(String, String)>,
        location: CreateLocation,
        /// OCLAdjustPositionToPassable: a location target moves to the nearest clear
        /// pathfind cell within 500 (Paradrop, Rebel Ambush).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        adjust_to_passable: bool,
        /// ReferenceObject: the structure a scripted Sneak Attack must find room for
        /// (`getReferenceThingTemplate`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reference: Option<String>,
    },
    /// `SpyVisionSpecialPower`: BaseDuration, BonusDurationPerCaptured and MaxDuration
    /// in frames.
    SpyVision { base: u32, bonus: u32, max: u32 },
    /// CleanupAreaPower::MaxMoveDistanceFromLocation.
    CleanupArea { move_range: f32 },
    /// `CashHackSpecialPower`: MoneyAmount, and UpgradeMoneyAmount science pairs
    /// (the first one held wins).
    CashHack {
        amount: u32,
        upgrades: Vec<(String, u32)>,
    },
    /// `FireWeaponPower`: every weapon reloads and the AI attacks the target with at
    /// most MaxShotsToFire shots.
    FireWeapon { max_shots: i32 },
    /// `SpecialAbility`: the object's SpecialAbilityUpdate (or Particle Cannon,
    /// Spectre deployment) carries out the power.
    SpecialAbility,
    /// `BaikonurLaunchPower`: the launch opens the gantry door; fired at a location,
    /// it creates the DetonationObject there on the launcher's team.
    BaikonurLaunch { detonation: String },
    /// A module type that is not ported.
    Unported { name: String },
}

/// What a fired power aims at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    None,
    At([f32; 3], f32),
    Object(u32),
}

/// `SpecialPowerModule::m_availableOnFrame`, `m_pausedCount` and `m_pausedOnFrame`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Timer {
    pub power: String,
    pub starts_paused: bool,
    pub available_on: u32,
    pub paused: u32,
    pub paused_on: u32,
    /// `m_pausedPercent`: getPercentReady when the first pause began.
    #[serde(default)]
    pub paused_percent: f32,
}
impl Timer {
    /// `pauseCountdown`; `percent` is getPercentReady before the call.
    pub fn pause(&mut self, pause: bool, now: u32, percent: f32) {
        if pause {
            if self.paused == 0 {
                self.paused_on = now;
                self.paused_percent = percent;
            }
            self.paused += 1;
        } else if self.paused > 0 {
            self.paused -= 1;
            if self.paused == 0 {
                self.available_on += now - self.paused_on;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_credits_only_the_outer_pause() {
        let mut t = Timer {
            available_on: 100,
            ..Default::default()
        };
        t.pause(true, 10, 0.0);
        t.pause(true, 20, 0.0);
        t.pause(false, 30, 0.0);
        assert_eq!((t.paused, t.available_on), (1, 100));
        t.pause(false, 40, 0.0);
        assert_eq!((t.paused, t.available_on), (0, 130));
        t.pause(false, 50, 0.0);
        assert_eq!((t.paused, t.available_on), (0, 130));
    }
}
