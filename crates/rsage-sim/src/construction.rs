//! Original BuildAssistant / DozerAIUpdate construction state and arithmetic.
//! Asset lookup and presentation belong to hosts; see docs/CONSTRUCTION.md.
use crate::partition::{Geometry, Shape};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerSetup {
    pub player: u32,
    pub money: u32,
}
/// Explicit initial game setup. Fog-of-war gameplay is not yet ported.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    pub players: Vec<PlayerSetup>,
    pub shroud_disabled: bool,
}
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct Spec {
    pub geometry: Geometry,
    pub height: f32,
    pub cost: i32,
    pub seconds: f32,
    pub energy: i32,
    /// `EnergyBonus` that a PowerPlantUpgrade adds.
    pub energy_bonus: i32,
    pub allowed: Vec<String>,
    pub prerequisites: Vec<Vec<String>>,
    /// `Science` prerequisites (`ProductionPrerequisite`): all needed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sciences: Vec<String>,
    /// `Buildable` (BuildableStatus): 0 Yes, 1 Ignore_Prerequisites, 2 No, 3 Only_By_AI.
    pub buildable: u8,
    /// `getMaxSimultaneousOfType`: `MaxSimultaneousOfType`, or the lobby's superweapon
    /// restriction for `DeterminedBySuperweaponRestriction` (0 is unlimited).
    pub maximum: u32,
    /// `MaxSimultaneousLinkKey`: templates sharing it count as one type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    pub exit_width: f32,
    pub bib_width: f32,
    /// `RefundValue`: what selling pays instead of the SellPercentage of the cost
    /// (0: no override).
    #[serde(default)]
    pub refund: u32,
}
#[derive(Debug, Clone, Serialize, Default, serde::Deserialize)]
pub struct Rules {
    pub height_variation: f32,
    pub edge_distance: f32,
    /// GlobalData SupplyBuildBorder.
    pub supply_border: f32,
    pub low_energy_penalty: f32,
    pub min_low_energy_speed: f32,
    pub max_low_energy_speed: f32,
    /// GlobalData SellPercentage (`parsePercentToReal`).
    #[serde(default)]
    pub sell_percentage: f32,
}
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct Player {
    pub money: u32,
    pub production: i32,
    pub consumption: i32,
    pub built: u32,
    pub spent: u32,
    /// ScoreKeeper::addMoneyEarned.
    pub earned: u32,
    /// `Player::m_radarDisabled`: set by a power brown-out.
    pub radar_disabled: bool,
    /// `Energy::m_powerSabotagedTillFrame`: a Saboteur's power-plant sabotage takes
    /// the production away until the frame after it (zero: not sabotaged).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub sabotaged_until: u32,
    /// `Player::m_cashBountyPercent`.
    #[serde(default, skip_serializing_if = "is_zero_real")]
    pub cash_bounty: f32,
}
fn is_zero_real(v: &f32) -> bool {
    *v == 0.0
}
fn is_zero(v: &u32) -> bool {
    *v == 0
}
impl Player {
    /// `Energy::getProduction`: nothing while sabotaged.
    pub fn output(&self) -> i32 {
        if self.sabotaged_until != 0 {
            0
        } else {
            self.production
        }
    }
    /// `Energy::hasSufficientPower`.
    pub fn sufficient(&self) -> bool {
        self.sabotaged_until == 0 && self.production >= self.consumption
    }
}
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct Site {
    pub producer: u32,
    pub builder: u32,
    pub percent: f32,
    pub under_construction: bool,
    pub awaiting: bool,
    pub active: bool,
    pub partial: bool,
    pub complete_frame: Option<u32>,
}
#[derive(Debug, Clone, Copy, Serialize, PartialEq, serde::Deserialize)]
pub enum Stage {
    Idle,
    Pick,
    Move,
    Action,
}
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct Task {
    pub target: u32,
    pub order_frame: u32,
    pub stage: Stage,
    pub dock: [f32; 3],
    pub end: [f32; 3],
    pub subtask: u8,
    pub enter_frame: u32,
    /// DOZER_TASK_REPAIR instead of DOZER_TASK_BUILD.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repair: bool,
}
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct Report {
    pub players: BTreeMap<u32, Player>,
    pub sites: BTreeMap<u32, Site>,
    /// Each dozer's most recently ordered task (`getMostRecentCommand`), which its
    /// primary machine works on.
    pub tasks: BTreeMap<u32, Task>,
    /// The dozer's other pending task (`m_task`), taken up when the first is done.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pending: BTreeMap<u32, Task>,
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct System {
    pub specs: std::sync::Arc<[Spec]>,
    pub rules: Rules,
    pub report: Report,
    pub restricted: std::sync::Arc<[bool]>,
    pub map_width: usize,
    pub map_border: i32,
}
/// ThingTemplate::calcTimeToBuild, with neutral handicap/faction modifiers.
/// Keep compound integer assignments: each truncates independently.
pub fn frames(seconds: f32, player: &Player, rules: &Rules) -> i32 {
    let mut time = (seconds * 30.0) as i32;
    // Energy::getEnergySupplyRatio.
    let mut energy = if player.sabotaged_until != 0 {
        0.0
    } else if player.consumption == 0 {
        player.production as f32
    } else {
        player.production as f32 / player.consumption as f32
    };
    if energy > 1.0 {
        energy = 1.0;
    }
    let mut short = 1.0 - energy;
    short *= rules.low_energy_penalty;
    let mut rate = (1.0 - short).max(rules.min_low_energy_speed);
    if energy < 1.0 {
        rate = rate.min(rules.max_low_energy_speed);
    }
    if rate <= 0.0 {
        rate = 0.01;
    }
    time = (time as f32 / rate) as i32;
    time
}
/// rectToFourPoints: order and arithmetic match PartitionManager.cpp.
pub fn corners(p: [f32; 3], angle: f32, g: Geometry) -> [[f32; 2]; 4] {
    let c = rsage_compat::numeric::cos(angle);
    let s = rsage_compat::numeric::sin(angle);
    let exc = g.major * c;
    let eyc = g.minor * c;
    let exs = g.major * s;
    let eys = g.minor * s;
    [
        [p[0] - exc - eys, p[1] + eyc - exs],
        [p[0] + exc - eys, p[1] + eyc + exs],
        [p[0] - exc + eys, p[1] - eyc - exs],
        [p[0] + exc + eys, p[1] - eyc + exs],
    ]
}
fn rect_test(a: [f32; 3], ag: Geometry, aa: f32, b: [f32; 3], bg: Geometry, ba: f32) -> bool {
    let c = rsage_compat::numeric::cos(-ba);
    let s = rsage_compat::numeric::sin(-ba);
    let minor = if bg.shape == Shape::Sphere {
        bg.major
    } else {
        bg.minor
    };
    corners(a, aa, ag).iter().any(|p| {
        let x = p[0] - b[0];
        let y = p[1] - b[1];
        (x * c - y * s).abs() <= bg.major && (x * s + y * c).abs() <= minor
    })
}
/// Original narrow-phase boolean, including corner-only rectangle overlap and
/// the nonsphere close-center shortcut. Do not replace these with SAT tests.
#[allow(clippy::too_many_arguments)]
pub fn collides(
    a: [f32; 3],
    mut ag: Geometry,
    ah: f32,
    aa: f32,
    b: [f32; 3],
    mut bg: Geometry,
    bh: f32,
    ba: f32,
) -> bool {
    if !(a[2] + ah >= b[2] && a[2] <= b[2] + bh) {
        return false;
    }
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let d2 = dx * dx + dy * dy;
    if ag.shape == Shape::Sphere && bg.shape == Shape::Sphere {
        let z = a[2] - b[2];
        let r = ag.major + bg.major;
        return d2 + z * z <= r * r;
    }
    if ag.shape == Shape::Sphere {
        let z = if a[2] < b[2] {
            b[2] - a[2]
        } else if a[2] > b[2] + bh {
            a[2] - (b[2] + bh)
        } else {
            0.0
        };
        if z > ag.major {
            return false;
        }
        if z != 0.0 {
            ag.major = (ag.major * ag.major - z * z).sqrt();
        }
    } else if bg.shape == Shape::Sphere {
        return collides(b, bg, bh, ba, a, ag, ah, aa);
    } else {
        let r = ag.major.min(ag.minor).min(bg.major).min(bg.minor);
        if r * r > d2 {
            return true;
        }
    }
    if ag.shape != Shape::Box && bg.shape != Shape::Box {
        let r = ag.major + bg.major;
        return d2 <= r * r;
    }
    if ag.shape != Shape::Box {
        ag.minor = ag.major;
    }
    if bg.shape != Shape::Box {
        bg.minor = bg.major;
    }
    rect_test(a, ag, aa, b, bg, ba) || rect_test(b, bg, ba, a, ag, aa)
}
/// BuildAssistant::iterateFootprint. The final samples snap to the exact edges.
pub fn footprint(p: [f32; 3], angle: f32, g: Geometry, resolution: f32) -> Vec<[f32; 2]> {
    let width = g.major;
    let height = if g.shape == Shape::Box {
        g.minor
    } else {
        g.major
    };
    let c = rsage_compat::numeric::cos(angle);
    let s = rsage_compat::numeric::sin(angle);
    let mut out = vec![];
    let mut y = -height;
    while y < height + resolution {
        if y > height {
            y = height;
        }
        let mut x = -width;
        while x < width + resolution {
            if x > width {
                x = width;
            }
            let point = [c * x + -s * y + p[0], s * x + c * y + p[1]];
            let dx = point[0] - p[0];
            let dy = point[1] - p[1];
            if g.shape == Shape::Box || (dx * dx + dy * dy).sqrt() <= width {
                out.push(point);
            }
            x += resolution;
        }
        y += resolution;
    }
    out
}
impl System {
    pub fn hash_state(&self, crc: &mut rsage_compat::checksum::Crc) {
        crc.update(b"construction-v1");
        let mut word = |v: u32| crc.update(&v.to_le_bytes());
        word(self.report.players.len() as u32);
        for (&id, p) in &self.report.players {
            for v in [
                id,
                p.money,
                p.production as u32,
                p.consumption as u32,
                p.built,
                p.spent,
            ] {
                word(v);
            }
            if p.earned != 0 {
                word(p.earned);
            }
        }
        word(self.report.sites.len() as u32);
        for (&id, s) in &self.report.sites {
            for v in [
                id,
                s.producer,
                s.builder,
                s.percent.to_bits(),
                u32::from(s.under_construction),
                u32::from(s.awaiting),
                u32::from(s.active),
                u32::from(s.partial),
                s.complete_frame.unwrap_or(u32::MAX),
            ] {
                word(v);
            }
        }
        word(self.report.tasks.len() as u32);
        word(self.report.pending.len() as u32);
        for (&id, t) in self.report.tasks.iter().chain(&self.report.pending) {
            for v in [
                id,
                t.target,
                t.order_frame,
                t.stage as u32,
                u32::from(t.subtask),
                t.enter_frame,
            ] {
                word(v);
            }
            for v in t.dock.into_iter().chain(t.end) {
                word(v.to_bits());
            }
        }
    }
}
