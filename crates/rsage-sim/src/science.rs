//! Generals' promotions: `RankInfoStore`, `ScienceStore` and the Player's rank state
//! (`Player::addSkillPoints`, `setRankLevel`, `attemptToPurchaseScience`). World
//! integration lives in `objects/science.rs`.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// One `Science` definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Science {
    pub prerequisites: Vec<String>,
    /// `SciencePurchasePointCost`; zero means not purchasable.
    pub cost: i32,
    /// `m_rootSciences`: the prerequisite-free sciences its prerequisites lead to.
    #[serde(default)]
    pub roots: Vec<String>,
    /// `IsGrantable`: scripts may grant it (PLAYER_GRANT_SCIENCE).
    pub grantable: bool,
}

/// `ScienceInfo::addRootSciences` at parse time: a science without prerequisites is
/// its own root, else the roots of its prerequisites. Only sciences parsed before it
/// are found (`findScienceInfo`), so a later-defined prerequisite adds no roots.
pub fn root_sciences(rules: &Rules, name: &str, prerequisites: &[String]) -> Vec<String> {
    fn add(rules: &Rules, name: &str, prerequisites: &[String], roots: &mut Vec<String>) {
        if prerequisites.is_empty() {
            if !roots.iter().any(|r| r == name) {
                roots.push(name.to_owned());
            }
            return;
        }
        for p in prerequisites {
            if let Some(s) = rules.sciences.get(p) {
                add(rules, p, &s.prerequisites, roots);
            }
        }
    }
    let mut roots = vec![];
    add(rules, name, prerequisites, &mut roots);
    roots
}
/// One `Rank` definition (1-based by position).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rank {
    pub needed: i32,
    pub sciences: Vec<String>,
    pub points: i32,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub sciences: BTreeMap<String, Science>,
    pub ranks: Vec<Rank>,
}
impl Rules {
    pub(crate) fn rank(&self, level: i32) -> Option<&Rank> {
        usize::try_from(level - 1)
            .ok()
            .and_then(|i| self.ranks.get(i))
    }
}
/// `Player::m_rankLevel` and the fields around it.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct PlayerRank {
    pub level: i32,
    pub skill_points: i32,
    pub level_up: i32,
    pub purchase_points: i32,
    pub sciences: BTreeSet<String>,
    /// `m_sciencesDisabled` / `m_sciencesHidden` (PLAYER_SCIENCE_AVAILABILITY): the
    /// control bar greys out or hides these purchase buttons.
    #[serde(default)]
    pub disabled: BTreeSet<String>,
    #[serde(default)]
    pub hidden: BTreeSet<String>,
    /// `m_skillPointsModifier` (PLAYER_AFFECT_RECEIVING_EXPERIENCE; None is 1).
    #[serde(default)]
    pub skill_modifier: Option<f32>,
    /// The PlayerTemplate's IntrinsicSciences and IntrinsicSciencePurchasePoints,
    /// which `resetRank` restores.
    #[serde(default)]
    pub intrinsic: Vec<String>,
    #[serde(default)]
    pub intrinsic_points: i32,
}
impl PlayerRank {
    /// `resetRank`: rank one with its grants and the template's intrinsic sciences.
    pub fn new(rules: &Rules, intrinsic: &[String], intrinsic_points: i32) -> Self {
        let mut sciences: BTreeSet<String> = intrinsic.iter().cloned().collect();
        let first = rules.rank(1);
        sciences.extend(first.iter().flat_map(|r| r.sciences.iter().cloned()));
        Self {
            level: 1,
            skill_points: 0,
            level_up: rules.rank(2).map_or(i32::MAX, |r| r.needed),
            purchase_points: intrinsic_points + first.map_or(0, |r| r.points),
            sciences,
            disabled: BTreeSet::new(),
            hidden: BTreeSet::new(),
            skill_modifier: None,
            intrinsic: intrinsic.to_vec(),
            intrinsic_points,
        }
    }
    pub fn has(&self, science: &str) -> bool {
        self.sciences.contains(science)
    }
    /// `addSkillPoints`: the points stop at the lowest point of the
    /// capped level, GameLogic's RankLevelLimit or the store's count.
    pub fn add_skill_points(&mut self, rules: &Rules, delta: i32, limit: i32) {
        // REAL_TO_INT_CEIL(m_skillPointsModifier * delta).
        let delta = match self.skill_modifier {
            Some(m) => (m * delta as f32).ceil() as i32,
            None => delta,
        };
        if delta == 0 {
            return;
        }
        let cap_level = limit.min(rules.ranks.len() as i32);
        let cap = rules.rank(cap_level).map_or(0, |r| r.needed);
        self.skill_points = cap.min(self.skill_points + delta);
        while self.skill_points >= self.level_up {
            self.set_level(rules, self.level + 1);
        }
    }
    /// `setRankLevel` clamped to the ranks and RankLevelLimit. A lower rank first
    /// loses everything (`resetRank`: rank one, its points and the intrinsic and
    /// rank-one sciences; the disabled and hidden sciences and the experience
    /// modifier stay), then climbs to the new rank.
    pub fn set_rank_level(&mut self, rules: &Rules, level: i32, limit: i32) {
        let level = level.clamp(1, rules.ranks.len() as i32).min(limit);
        if level < self.level {
            let mut reset = Self::new(rules, &self.intrinsic, self.intrinsic_points);
            reset.disabled = std::mem::take(&mut self.disabled);
            reset.hidden = std::mem::take(&mut self.hidden);
            reset.skill_modifier = self.skill_modifier;
            *self = reset;
        }
        if level > self.level {
            self.set_level(rules, level);
        }
    }
    /// `setRankLevel` upward.
    fn set_level(&mut self, rules: &Rules, level: i32) {
        let level = level.min(rules.ranks.len() as i32);
        for i in self.level + 1..=level {
            let rank = rules.rank(i).unwrap();
            self.purchase_points = (self.purchase_points + rank.points).max(0);
            self.skill_points = self.skill_points.max(rank.needed);
            self.sciences.extend(rank.sciences.iter().cloned());
        }
        self.level_up = rules.rank(level + 1).map_or(i32::MAX, |r| r.needed);
        self.level = level;
    }
    /// `isCapableOfPurchasingScience`.
    pub fn can_purchase(&self, rules: &Rules, science: &str) -> bool {
        let Some(s) = rules.sciences.get(science) else {
            return false;
        };
        !self.has(science)
            && s.prerequisites.iter().all(|p| self.has(p))
            && s.cost != 0
            && s.cost <= self.purchase_points
    }
    /// `attemptToPurchaseScience`.
    pub fn purchase(&mut self, rules: &Rules, science: &str) -> bool {
        if !self.can_purchase(rules, science) {
            return false;
        }
        self.purchase_points -= rules.sciences[science].cost;
        self.sciences.insert(science.to_owned());
        true
    }
    pub fn hash_state(&self, words: &mut Vec<u32>) {
        words.push(self.level as u32);
        words.push(self.skill_points as u32);
        words.push(self.purchase_points as u32);
        words.push(self.sciences.len() as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rules() -> Rules {
        let rank = |needed, science: &str, points| Rank {
            needed,
            sciences: vec![science.into()],
            points,
        };
        Rules {
            sciences: [
                (
                    "Tank".to_owned(),
                    Science {
                        prerequisites: vec!["Rank1".into()],
                        cost: 1,
                        roots: vec![],
                        grantable: true,
                    },
                ),
                (
                    "Better".to_owned(),
                    Science {
                        prerequisites: vec!["Tank".into(), "Rank2".into()],
                        cost: 1,
                        roots: vec![],
                        grantable: true,
                    },
                ),
                (
                    "Free".to_owned(),
                    Science {
                        prerequisites: vec![],
                        cost: 0,
                        roots: vec![],
                        grantable: true,
                    },
                ),
            ]
            .into(),
            ranks: vec![
                rank(0, "Rank1", 1),
                rank(100, "Rank2", 1),
                rank(300, "Rank3", 3),
            ],
        }
    }
    /// Source-derived ScienceInfo::addRootSciences: roots come from the prerequisites
    /// already parsed, so a later-defined prerequisite contributes none.
    #[test]
    fn root_sciences_follow_the_already_parsed_prerequisites() {
        let mut rules = Rules::default();
        let add = |rules: &mut Rules, name: &str, prereqs: &[&str]| {
            let prerequisites: Vec<String> = prereqs.iter().map(|p| p.to_string()).collect();
            let roots = root_sciences(rules, name, &prerequisites);
            rules.sciences.insert(
                name.into(),
                Science {
                    prerequisites,
                    cost: 1,
                    roots,
                    grantable: true,
                },
            );
        };
        add(&mut rules, "America", &[]);
        add(&mut rules, "Rank1", &[]);
        add(&mut rules, "Tank", &["America", "Rank1"]);
        add(&mut rules, "Better", &["Tank", "Later"]);
        add(&mut rules, "Later", &[]);
        assert_eq!(rules.sciences["America"].roots, ["America"]);
        assert_eq!(rules.sciences["Tank"].roots, ["America", "Rank1"]);
        assert_eq!(rules.sciences["Better"].roots, ["America", "Rank1"]);
    }
    #[test]
    fn kills_promote_grant_points_and_purchases_follow_prerequisites() {
        let rules = rules();
        let mut p = PlayerRank::new(&rules, &["Faction".into()], 0);
        assert_eq!((p.level, p.purchase_points), (1, 1));
        assert!(p.has("Faction") && p.has("Rank1"));
        assert!(!p.can_purchase(&rules, "Better"));
        assert!(!p.can_purchase(&rules, "Free"));
        assert!(p.purchase(&rules, "Tank"));
        assert!(!p.purchase(&rules, "Tank"));
        assert_eq!(p.purchase_points, 0);
        p.add_skill_points(&rules, 99, 1000);
        assert_eq!(p.level, 1);
        p.add_skill_points(&rules, 1, 1000);
        assert_eq!((p.level, p.purchase_points), (2, 1));
        assert!(p.purchase(&rules, "Better"));
        // One kill worth two ranks walks both, and the top rank caps the points.
        p.add_skill_points(&rules, 10_000, 1000);
        assert_eq!((p.level, p.skill_points, p.purchase_points), (3, 300, 3));
        assert_eq!(p.level_up, i32::MAX);
        // PLAYER_SET_RANKLEVELLIMIT 1 holds a new player at rank 1, its points at the
        // rank's lowest.
        let mut q = PlayerRank::new(&rules, &["Faction".into()], 0);
        q.add_skill_points(&rules, 10_000, 1);
        assert_eq!(
            (q.level, q.skill_points),
            (1, rules.rank(1).unwrap().needed)
        );
        q.set_rank_level(&rules, 3, 1);
        assert_eq!(q.level, 1);
        // Lowering the rank loses the purchases and points, then climbs again.
        p.set_rank_level(&rules, 2, 1000);
        assert_eq!((p.level, p.purchase_points), (2, 2));
        assert!(p.has("Faction") && p.has("Rank1") && !p.has("Tank") && !p.has("Better"));
        // PLAYER_AFFECT_RECEIVING_EXPERIENCE: the points scale, rounded up; 0 stops them.
        let mut r = PlayerRank::new(&rules, &["Faction".into()], 0);
        r.skill_modifier = Some(0.5);
        r.add_skill_points(&rules, 3, 1000);
        assert_eq!(r.skill_points, 2);
        r.skill_modifier = Some(0.0);
        r.add_skill_points(&rules, 50, 1000);
        assert_eq!(r.skill_points, 2);
    }
}
