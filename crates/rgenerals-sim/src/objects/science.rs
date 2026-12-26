//! Player rank and sciences in the world: `Object::scoreTheKill`'s
//! `addSkillPointsForKill` and MSG_PURCHASE_SCIENCE. See docs/UPGRADES.md#generals-promotions.
use super::*;
use crate::science::{PlayerRank, Rules};

impl World {
    /// Prepare the science and rank stores and each player's start, once.
    pub fn enable_sciences(
        &mut self,
        rules: Rules,
        players: Vec<(u32, Vec<String>, i32)>,
    ) -> Result<(), String> {
        if self.tick != 0 || !self.ranks.is_empty() {
            return Err("sciences must be prepared once before simulation".into());
        }
        let mut identity = Crc::default();
        identity.update(&self.config_crc.to_le_bytes());
        identity.update(b"sciences-v1");
        identity.update(&serde_json::to_vec(&(&rules, &players)).map_err(|e| e.to_string())?);
        self.config_crc = identity.value();
        for (player, intrinsic, points) in players {
            self.ranks
                .insert(player, PlayerRank::new(&rules, &intrinsic, points));
        }
        self.retained.science = Arc::new(rules);
        Ok(())
    }
    pub fn rank_of(&self, player: u32) -> Option<&PlayerRank> {
        self.ranks.get(&player)
    }
    /// `Player::getSkillPointsLevelDown`: the points the current rank required.
    pub fn skill_points_level_down(&self, player: u32) -> Option<i32> {
        let level = self.ranks.get(&player)?.level;
        Some(self.retained.science.rank(level).map_or(0, |r| r.needed))
    }
    /// `Player::hasScience`.
    pub fn has_science(&self, player: u32, science: &str) -> bool {
        self.ranks.get(&player).is_some_and(|r| r.has(science))
    }
    /// `isCapableOfPurchasingScience`.
    pub fn can_purchase_science(&self, player: u32, science: &str) -> bool {
        self.ranks
            .get(&player)
            .is_some_and(|r| r.can_purchase(&self.retained.science, science))
    }
    /// `ScienceStore::playerHasRootPrereqsForScience`: an unknown science has none.
    pub fn has_root_prerequisites(&self, player: u32, science: &str) -> bool {
        self.retained
            .science
            .sciences
            .get(science)
            .is_some_and(|s| s.roots.iter().all(|r| self.has_science(player, r)))
    }
    /// `ScienceStore::getSciencePurchaseCost` (zero for an unknown science).
    pub fn science_cost(&self, science: &str) -> i32 {
        self.retained
            .science
            .sciences
            .get(science)
            .map_or(0, |s| s.cost)
    }
    /// The AI's AISideInfo SkillSets. A mission AI always takes the first
    /// (`m_skillsetSelector = 0`); a skirmish AI picks one at random.
    pub fn set_ai_skill_sets(&mut self, player: u32, sets: Vec<Vec<String>>) {
        let selector = self
            .ai_index(player)
            .filter(|&i| self.ai_ref(i).mission)
            .map(|_| 0);
        self.ai_skills.insert(player, (selector, sets));
    }
    /// `AIPlayer::doUpgradesAndSkills`: spend points on the chosen set, in order.
    pub(super) fn ai_do_upgrades_and_skills(&mut self, player: u32) {
        if self.tick < 2
            || self
                .ranks
                .get(&player)
                .is_none_or(|r| r.purchase_points <= 0)
            || !self.ai_skills.contains_key(&player)
        {
            return;
        }
        let limit = self.ai_skills[&player]
            .1
            .iter()
            .filter(|s| !s.is_empty())
            .count();
        if self.ai_skills[&player].0.is_none() {
            let choice = self.random.logic.int(0, limit.saturating_sub(1) as i32) as usize;
            self.ai_skills.get_mut(&player).unwrap().0 = Some(choice);
        }
        let (choice, sets) = &self.ai_skills[&player];
        let Some(set) = sets.get(choice.unwrap_or(0)).cloned() else {
            return;
        };
        for science in set {
            self.purchase_science(player, &science);
        }
    }
    /// `Player::grantScience` (scripts and GrantScienceUpgrade): only an IsGrantable
    /// science is added.
    pub fn grant_science(&mut self, player: u32, science: &str) {
        let grantable = self
            .retained
            .science
            .sciences
            .get(science)
            .is_some_and(|s| s.grantable);
        if grantable {
            self.add_science(player, science);
        }
    }
    /// `Player::addScience`: a new science runs its special powers' creation hooks.
    pub fn add_science(&mut self, player: u32, science: &str) {
        if let Some(rank) = self.ranks.get_mut(&player)
            && rank.sciences.insert(science.to_owned())
        {
            self.science_added(player, science);
        }
    }
    /// `setScienceAvailability` (PLAYER_SCIENCE_AVAILABILITY): out of both lists, then
    /// into the disabled or hidden one ("Available" leaves it in neither).
    pub(super) fn set_science_availability(&mut self, player: u32, science: &str, kind: &str) {
        if !self.retained.science.sciences.contains_key(science) {
            return;
        }
        let Some(rank) = self.ranks.get_mut(&player) else {
            return;
        };
        let kind = kind.to_ascii_lowercase();
        if !matches!(kind.as_str(), "available" | "disabled" | "hidden") {
            return;
        }
        if !rank.disabled.remove(science) {
            rank.hidden.remove(science);
        }
        match kind.as_str() {
            "disabled" => rank.disabled.insert(science.to_owned()),
            "hidden" => rank.hidden.insert(science.to_owned()),
            _ => false,
        };
    }
    /// Rank sciences gained since `before` go through `science_added`.
    pub(super) fn rank_sciences_added(&mut self, player: u32, before: &BTreeSet<String>) {
        let added: Vec<String> = self
            .ranks
            .get(&player)
            .map_or_default(|r| r.sciences.difference(before).cloned().collect());
        for science in added {
            self.science_added(player, &science);
        }
    }
    /// MSG_PURCHASE_SCIENCE.
    pub(super) fn purchase_science(&mut self, player: u32, science: &str) {
        let rules = self.retained.science.clone();
        if let Some(rank) = self.ranks.get_mut(&player)
            && rank.purchase(&rules, science)
        {
            let cost = rules.sciences[science].cost;
            self.academy_generals_points(player, cost);
            self.science_added(player, science);
        }
    }
    /// `Player::addSkillPoints` at game start (a campaign's carried rank points).
    pub fn add_rank_points(&mut self, player: u32, points: i32) {
        self.add_skill_points_for_kill(player, points);
    }
    /// `addSkillPointsForKill` of `Object::scoreTheKill`, at the victim's level.
    pub(super) fn add_skill_points_for_kill(&mut self, player: u32, value: i32) {
        let rules = self.retained.science.clone();
        if let Some(rank) = self.ranks.get_mut(&player) {
            let before = rank.sciences.clone();
            rank.add_skill_points(&rules, value, self.rank_level_limit);
            self.rank_sciences_added(player, &before);
        }
    }
    pub(super) fn hash_ranks(&self, words: &mut Vec<u32>) {
        for (&player, rank) in &self.ranks {
            words.push(player);
            rank.hash_state(words);
        }
    }
}
