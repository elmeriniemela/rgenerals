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
    /// `Player::grantScience` (scripts).
    pub fn grant_science(&mut self, player: u32, science: &str) {
        if let Some(rank) = self.ranks.get_mut(&player) {
            rank.sciences.insert(science.to_owned());
        }
    }
    /// MSG_PURCHASE_SCIENCE.
    pub(super) fn purchase_science(&mut self, player: u32, science: &str) {
        let rules = self.retained.science.clone();
        if let Some(rank) = self.ranks.get_mut(&player) {
            rank.purchase(&rules, science);
        }
    }
    /// `addSkillPointsForKill` of `Object::scoreTheKill`, at the victim's level.
    pub(super) fn add_skill_points_for_kill(&mut self, player: u32, value: i32) {
        let rules = self.retained.science.clone();
        if let Some(rank) = self.ranks.get_mut(&player) {
            rank.add_skill_points(&rules, value);
        }
    }
    pub(super) fn hash_ranks(&self, words: &mut Vec<u32>) {
        for (&player, rank) in &self.ranks {
            words.push(player);
            rank.hash_state(words);
        }
    }
}
