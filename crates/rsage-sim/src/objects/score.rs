//! `ScoreKeeper`: each player's built, lost, destroyed and captured counts for the
//! score screen. Its money earned and spent are the construction report's `earned`
//! and `spent`. While scripts disable scoring (`GameLogic::enableScoring`) it counts
//! nothing. See docs/OBJECTS.md#score.
use super::*;

#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
pub struct ScoreKeeper {
    pub units_built: i32,
    pub units_lost: i32,
    pub buildings_built: i32,
    pub buildings_lost: i32,
    pub tech_buildings_captured: i32,
    pub faction_buildings_captured: i32,
    /// By the victim's player.
    pub units_destroyed: BTreeMap<u32, i32>,
    pub buildings_destroyed: BTreeMap<u32, i32>,
    /// Counts by template name.
    pub objects_built: BTreeMap<String, i32>,
    pub objects_lost: BTreeMap<String, i32>,
    pub objects_captured: BTreeMap<String, i32>,
    pub objects_destroyed: BTreeMap<u32, BTreeMap<String, i32>>,
}

impl World {
    /// `ScoreKeeper::calculateScore`: 100 a unit or building built or destroyed (other
    /// players' only), plus the money earned.
    pub fn calculate_score(&self, player: u32) -> i32 {
        let earned = self.money_earned(player);
        let Some(s) = self.scores.get(&player) else {
            return earned;
        };
        let destroyed: i32 = s
            .units_destroyed
            .iter()
            .chain(&s.buildings_destroyed)
            .filter(|&(&victim, _)| victim != player)
            .map(|(_, n)| n)
            .sum();
        s.units_built * 100 + earned + s.buildings_built * 100 + destroyed * 100
    }
    /// `Player::getListInScoreScreen`: false after PLAYER_EXCLUDE_FROM_SCORE_SCREEN.
    pub fn listed_in_score_screen(&self, player: u32) -> bool {
        !self.unlisted_players.contains(&player)
    }
    /// The player's ScoreKeeper, once anything scored.
    pub fn score(&self, player: u32) -> Option<&ScoreKeeper> {
        self.scores.get(&player)
    }
    /// `ScoreKeeper::getTotalMoneyEarned`.
    pub fn money_earned(&self, player: u32) -> i32 {
        self.construction
            .as_ref()
            .and_then(|c| c.report.players.get(&player))
            .map_or(0, |p| p.earned as i32)
    }
    /// The scoring class of a template: Some(true) a building, Some(false) a unit;
    /// `extra` is SCORE_CREATE or SCORE_DESTROY.
    fn score_class(&self, template: usize, extra: &str) -> Option<bool> {
        let t = &self.templates[template];
        if t.is_kind_of("STRUCTURE") && (t.is_kind_of("SCORE") || t.is_kind_of(extra)) {
            Some(true)
        } else if (t.is_kind_of("INFANTRY") || t.is_kind_of("VEHICLE"))
            && (t.is_kind_of("SCORE") || t.is_kind_of(extra))
        {
            Some(false)
        } else {
            None
        }
    }
    /// `addObjectBuilt` (`add`) and `removeObjectBuilt` for the object's player.
    pub(super) fn score_built(&mut self, id: u32, add: bool) {
        if self.scoring_disabled {
            return;
        }
        let Some(o) = self.object(id) else { return };
        let (player, template) = (o.actor.player, o.template);
        let Some(building) = self.score_class(template, "SCORE_CREATE") else {
            return;
        };
        let name = self.templates[template].name.clone();
        let step = if add { 1 } else { -1 };
        let s = self.scores.entry(player).or_default();
        if building {
            s.buildings_built += step;
        } else {
            s.units_built += step;
        }
        *s.objects_built.entry(name).or_default() += step;
    }
    /// `Player::onStructureConstructionComplete`'s scoring: a structure that is not a
    /// rebuild counts as built and its cost as spent.
    pub(super) fn score_structure_complete(&mut self, id: u32, rebuild: bool) {
        if rebuild {
            return;
        }
        self.score_built(id, true);
        let Some(o) = self.object(id) else { return };
        let (player, template) = (o.actor.player, o.template);
        if let Some(c) = self.construction.as_mut() {
            let cost = c.specs[template].cost as u32;
            if let Some(p) = c.report.players.get_mut(&player) {
                p.spent += cost;
            }
        }
    }
    /// `addObjectLost` for the victim's player, then (`killer` given) `addObjectDestroyed`
    /// for the killer's; nothing under construction counts.
    pub(super) fn score_lost_and_destroyed(&mut self, victim: usize, killer: Option<u32>) {
        let v = self.objects[victim].as_ref().unwrap();
        let (id, player, template) = (v.actor.id, v.actor.player, v.template);
        if self.scoring_disabled || self.under_construction_site(id) {
            return;
        }
        let Some(building) = self.score_class(template, "SCORE_DESTROY") else {
            return;
        };
        let name = self.templates[template].name.clone();
        let s = self.scores.entry(player).or_default();
        if building {
            s.buildings_lost += 1;
        } else {
            s.units_lost += 1;
        }
        *s.objects_lost.entry(name.clone()).or_default() += 1;
        let Some(killer) = killer else { return };
        let s = self.scores.entry(killer).or_default();
        let counts = if building {
            &mut s.buildings_destroyed
        } else {
            &mut s.units_destroyed
        };
        *counts.entry(player).or_default() += 1;
        *s.objects_destroyed
            .entry(player)
            .or_default()
            .entry(name)
            .or_default() += 1;
    }
    /// `addObjectCaptured` for the new owner: a structure, SCORE ones as faction
    /// buildings.
    pub(super) fn score_captured(&mut self, id: u32, player: u32) {
        // Object::onCapture lets the new owner sell what it stole.
        if let Some(index) = self.index(id) {
            self.objects[index]
                .as_mut()
                .unwrap()
                .script_status
                .unsellable = false;
        }
        let Some(o) = self.object(id).filter(|_| !self.scoring_disabled) else {
            return;
        };
        let t = &self.templates[o.template];
        if !t.is_kind_of("STRUCTURE") {
            return;
        }
        let (faction, name) = (t.is_kind_of("SCORE"), t.name.clone());
        let s = self.scores.entry(player).or_default();
        if faction {
            s.faction_buildings_captured += 1;
        } else {
            s.tech_buildings_captured += 1;
        }
        *s.objects_captured.entry(name).or_default() += 1;
    }
}
