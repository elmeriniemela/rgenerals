//! Multiplayer victory conditions: `VictoryConditions::update` with the skirmish rule
//! VICTORY_NOBUILDINGS, and `Player::killPlayer`. See docs/SCRIPTS.md.
use super::*;

/// The `VictoryConditions` singleton's state once enabled.
#[derive(Debug, Clone)]
pub(super) struct Victory {
    /// `m_players`: the cached participants, in player index order.
    players: Vec<u32>,
    /// `m_isDefeated` with the frame each player was eliminated.
    defeated: BTreeMap<u32, u32>,
    /// `m_singleAllianceRemaining` and `m_endFrame`.
    single_alliance: bool,
    end_frame: u32,
}

/// What the victory conditions have decided.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VictoryReport {
    /// (player, frame of elimination), in elimination order.
    pub defeated: Vec<(u32, u32)>,
    /// The frame the game was effectively over, once one side remained.
    pub end_frame: Option<u32>,
    /// The players still standing once the game is over.
    pub winners: Vec<u32>,
}

impl World {
    /// `VictoryConditions::cachePlayerPtrs` for a scenario's playable sides.
    pub(super) fn enable_victory(&mut self, mut players: Vec<u32>) {
        players.sort_unstable();
        players.dedup();
        self.victory = Some(Victory {
            players,
            defeated: BTreeMap::new(),
            single_alliance: false,
            end_frame: 0,
        });
    }
    pub fn victory_report(&self) -> Option<VictoryReport> {
        let v = self.victory.as_ref()?;
        let mut defeated: Vec<_> = v.defeated.iter().map(|(&p, &t)| (p, t)).collect();
        defeated.sort_by_key(|&(p, t)| (t, p));
        Some(VictoryReport {
            defeated,
            end_frame: v.single_alliance.then_some(v.end_frame),
            winners: if v.single_alliance {
                v.players
                    .iter()
                    .copied()
                    .filter(|p| !self.single_player_defeated(*p))
                    .collect()
            } else {
                vec![]
            },
        })
    }
    pub fn player_defeated(&self, player: u32) -> bool {
        self.victory
            .as_ref()
            .is_some_and(|v| v.defeated.contains_key(&player))
    }
    /// `VictoryConditions::hasSinglePlayerBeenDefeated` with VICTORY_NOBUILDINGS:
    /// no live structure that counts for victory.
    fn single_player_defeated(&self, player: u32) -> bool {
        !self.objects().any(|o| {
            o.actor.player == player
                && !Self::effectively_dead(o)
                && !self.pending_destroy.contains(&o.actor.id)
                && self.templates[o.template].is_kind_of("STRUCTURE")
                && self.templates[o.template].is_kind_of("MP_COUNT_FOR_VICTORY")
        })
    }
    /// `VictoryConditions::update`, run at the end of the frame after the destroy list.
    pub(super) fn update_victory(&mut self) {
        let Some(victory) = &self.victory else { return };
        let players = victory.players.clone();
        let alive: Vec<u32> = players
            .iter()
            .copied()
            .filter(|&p| !self.single_player_defeated(p))
            .collect();
        let tick = self.tick;
        let victory = self.victory.as_mut().unwrap();
        // Distinct players are never allies here: one survivor ends the game.
        if !victory.single_alliance && alive.len() <= 1 {
            victory.single_alliance = true;
            victory.end_frame = tick;
        }
        for player in players {
            let victory = self.victory.as_ref().unwrap();
            if victory.defeated.contains_key(&player) || !self.single_player_defeated(player) {
                continue;
            }
            self.victory.as_mut().unwrap().defeated.insert(player, tick);
            self.kill_player(player);
        }
    }
    /// `Player::killPlayer`: no more useful OCL spawns, every remaining object dies
    /// (tech buildings turn neutral), and the money is withdrawn.
    fn kill_player(&mut self, player: u32) {
        self.dead_players.insert(player);
        let doomed: Vec<u32> = self
            .objects()
            .filter(|o| o.actor.player == player && !Self::effectively_dead(o))
            .map(|o| o.actor.id)
            .collect();
        for id in doomed {
            // Team::killTeam: tech buildings go back to the neutral player.
            if self.templates[self.object(id).unwrap().template].is_kind_of("TECH_BUILDING") {
                self.set_object_team(id, MAP_PLAYER_BASE);
                continue;
            }
            self.kill_object(id);
        }
        if let Some(c) = &mut self.construction
            && let Some(p) = c.report.players.get_mut(&player)
        {
            p.money = 0;
        }
    }
}
