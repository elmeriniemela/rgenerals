//! Retaliation mode: `ActiveBody::attemptDamage`'s call for help. When a human
//! player's object is hit by a nearby enemy, idle mobile friends around it that can
//! attack the damager guard-retaliate against it (`aiGuardRetaliate`, see
//! ai/guard.rs). Original source copyright Electronic Arts; see docs/LICENSE.md and
//! docs/NOTICE.md.
use super::*;

/// AIData settings the world reads (retaliation and automatic targeting).
#[derive(Debug, Clone, Copy, Serialize)]
pub struct AiConfig {
    /// `MaxRetaliationDistance` (TAiData default 210): farther damagers are ignored.
    pub max_distance: f32,
    /// `RetaliationFriendsRadius` (TAiData default 120): friends within this plus
    /// the victim's bounding circle radius help.
    pub friends_radius: f32,
    /// `AttackIgnoreInsignificantBuildings` (TAiData default false): automatic
    /// targeting skips PartitionFilterInsignificantBuildings' empty civilian buildings.
    pub ignore_insignificant_buildings: bool,
    /// `RepulsedDistance` (TAiData default 0): how far past its vision range a
    /// repulsed object runs.
    pub repulsed_distance: f32,
    /// `AICrushesInfantry` (TAiData default true; campaign map.ini files turn it
    /// off): a computer player's turreted vehicle chases infantry it can crush.
    pub crushes_infantry: bool,
}
impl Default for AiConfig {
    fn default() -> Self {
        Self {
            max_distance: 210.0,
            friends_radius: 120.0,
            ignore_insignificant_buildings: false,
            repulsed_distance: 0.0,
            crushes_infantry: true,
        }
    }
}

impl World {
    pub fn set_ai_config(&mut self, config: AiConfig) -> Result<(), String> {
        if self.tick != 0
            || ![
                config.max_distance,
                config.friends_radius,
                config.repulsed_distance,
            ]
            .iter()
            .all(|v| v.is_finite() && (0.0..=100_000.0).contains(v))
        {
            return Err("AI config is set once, with finite values".into());
        }
        self.ai_config = config;
        Ok(())
    }
    /// `Player::isLogicalRetaliationModeEnabled`.
    pub fn retaliation_mode(&self, player: u32) -> bool {
        self.retaliation.contains(&player)
    }
    /// `isLogicalRetaliationModeEnabled` (set by MSG_ENABLE_RETALIATION_MODE) and the
    /// player is PLAYER_HUMAN.
    fn retaliating_player(&self, player: u32) -> bool {
        self.retaliation.contains(&player)
            && self
                .players
                .as_ref()
                .and_then(|r| r.player(player))
                .is_some_and(|p| p.kind == crate::players::Kind::Human)
    }
    /// The end of `ActiveBody::attemptDamage`, even when the victim died.
    pub(super) fn retaliate_on_damage(&mut self, j: usize, source: u32) {
        let Some(victim) = self.objects[j].as_ref() else {
            return;
        };
        let player = victim.actor.player;
        if !self.retaliating_player(player) || !self.should_retaliate_against(victim, source) {
            return;
        }
        let Some(partition) = self.partition.as_ref() else {
            return;
        };
        let center = victim.position;
        let radius = self.ai_config.friends_radius
            + self.bounding_circle_radius(victim.template).unwrap_or(0.0);
        let damager = self.object(source).unwrap();
        let mut helpers = vec![];
        for (id, _) in partition.in_range(center, radius, |other| {
            let o = self.object(other)?;
            let (dx, dy) = (o.position[0] - center[0], o.position[1] - center[1]);
            Some(dx * dx + dy * dy)
        }) {
            let Some(them) = self.object(id) else {
                continue;
            };
            // PartitionFilterPlayerAffiliation(ALLOW_ALLIES, true).
            let friend = them.actor.player == player
                || self.player_object_relationship(player, them)
                    == crate::players::Relationship::Allies;
            if friend
                && self.should_retaliate(them)
                && self
                    .able_to_attack(them, damager, false, CommandSource::Ai)
                    .possible()
            {
                helpers.push((id, them.position));
            }
        }
        // ITER_FASTEST lists the last encountered first.
        for (id, position) in helpers.into_iter().rev() {
            let cmd = JetCommand::GuardRetaliate(source, position);
            if !self.jet_gate(id, CommandSource::Ai, cmd) {
                self.guard_retaliate_order(id, source, position);
            }
        }
    }
    /// `ActiveBody::shouldRetaliateAgainstAggressor`.
    fn should_retaliate_against(&self, victim: &Object, source: u32) -> bool {
        let Some(damager) = self.object(source) else {
            return false;
        };
        if damager.airborne_target || !self.hostile(damager, victim) {
            return false; // aircraft and non-enemies are not retaliated against
        }
        let radius = |o: &Object| self.bounding_circle_radius(o.template).unwrap_or(0.0);
        let (distance, _) = geometry::boundary_distance(
            victim.position,
            damager.position,
            radius(victim),
            radius(damager),
        );
        distance <= self.ai_config.max_distance * self.ai_config.max_distance
            && !self.templates[victim.template].is_kind_of("DRONE")
    }
    /// `ActiveBody::shouldRetaliate`: idle mobile units with an AI that are neither
    /// stealthed (undetected) nor using an ability.
    fn should_retaliate(&self, o: &Object) -> bool {
        let t = &self.templates[o.template];
        if ["CANNOT_RETALIATE", "IMMOBILE", "DRONE"]
            .iter()
            .any(|k| t.is_kind_of(k))
        {
            return false;
        }
        // JetAIUpdate::isIdle: a pending command is not idle.
        let idle = o.ai.as_ref().is_some_and(|ai| ai.is_idle())
            && o.jet.as_ref().is_none_or(|j| j.pending.is_none());
        idle && !(o.stealthed && self.tick >= o.detected_until) && !World::using_ability_status(o)
    }
    /// `aiGuardRetaliate(victim, pos, NO_MAX_SHOTS_LIMIT, CMD_FROM_AI)`.
    pub(super) fn guard_retaliate_order(&mut self, id: u32, victim: u32, position: [f32; 3]) {
        if self.object(victim).is_none() {
            return;
        }
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.guard_retaliate(view, id, rng, effects, ctx, victim, position)
        });
    }
}
