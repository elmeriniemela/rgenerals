//! Multiplayer victory conditions: `VictoryConditions::update` with the skirmish rule
//! VICTORY_NOBUILDINGS, and `Player::killPlayer`. See docs/SCRIPTS.md.
use super::*;

/// The `VictoryConditions` singleton's state once enabled.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Victory {
    /// `m_players`: the cached participants, in player index order.
    players: Vec<u32>,
    /// `m_isDefeated` with the frame each player was eliminated.
    defeated: BTreeMap<u32, u32>,
    /// `m_singleAllianceRemaining` and `m_endFrame`.
    single_alliance: bool,
    end_frame: u32,
    /// `m_localPlayerDefeated` (also set for an observer), first decided on the
    /// first update, once the player registry is known (`cachePlayerPtrs`).
    local_defeated: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::players::{Registry, Relationship};

    /// Synthetic buildings isolate VictoryConditions::areAllies and killPlayer.
    fn world(mutual: bool) -> World {
        let scenario = Scenario {
            schema_version: 2,
            rules: RULES.into(),
            tick_limit: 10,
            victory: true,
            objects: (1..=3)
                .map(|id| Setup {
                    id: Some(id),
                    player: id,
                    unit: "building".into(),
                    position: [id as f32 * 100.0, 0.0, 0.0],
                    angle: 0.0,
                    aim_inputs: AimInputs {
                        relative_angle: 0.0,
                        aim_delta: 0.0,
                        preventing_aim: false,
                    },
                    module_tags: None,
                    team: None,
                })
                .collect(),
            ..Default::default()
        };
        let template = ThingTemplate {
            name: "building".into(),
            kind_of: vec!["STRUCTURE".into(), "MP_COUNT_FOR_VICTORY".into()],
            modules: vec![ModuleSpec {
                data: ModuleData::ActiveBody {
                    tag: "body".into(),
                    max_health: 100.0,
                    initial_health: 100.0,
                    hive: vec![],
                    swallow: vec![],
                    subdual: None,
                    life: Default::default(),
                },
                interfaces: MODULEINTERFACE_BODY,
                phase: Phase::Normal,
                construct: vec![],
                created: vec![],
                helper: false,
            }],
            ..Default::default()
        };
        let mut w = World::new(&scenario, vec![template].into()).unwrap();
        w.players = Some(Arc::new(Registry {
            relationships: [
                (1, [(2, Relationship::Allies)].into()),
                (
                    2,
                    [(
                        1,
                        if mutual {
                            Relationship::Allies
                        } else {
                            Relationship::Neutral
                        },
                    )]
                    .into(),
                ),
                (3, BTreeMap::new()),
            ]
            .into(),
            ..Default::default()
        }));
        w
    }

    #[test]
    fn victory_requires_mutual_allies_and_individual_buildings() {
        for mutual in [false, true] {
            let mut w = world(mutual);
            w.step(|_| {});
            assert_eq!(w.victory_report().unwrap().end_frame, None);
            // cachePlayerPtrs: no human player is an observer, whose radar is forced on.
            assert!(w.radar_forced());
            w.kill_object(3);
            w.step(|_| {});
            let report = w.victory_report().unwrap();
            assert_eq!(report.defeated, [(3, 1)]);
            assert_eq!(report.end_frame, mutual.then_some(1));
            assert_eq!(report.winners, if mutual { vec![1, 2] } else { vec![] });
            // An allied building does not save a player who loses their own last
            // building, and the first end frame remains recorded.
            w.kill_object(1);
            w.step(|_| {});
            let report = w.victory_report().unwrap();
            assert_eq!(report.defeated, [(3, 1), (1, 2)]);
            assert_eq!(report.winners, [2]);
            assert_eq!(report.end_frame, Some(if mutual { 1 } else { 2 }));
        }
    }
}

/// What the victory conditions have decided.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VictoryReport {
    /// (player, frame of elimination), in elimination order.
    pub defeated: Vec<(u32, u32)>,
    /// The frame the game was effectively over, once one alliance remained.
    pub end_frame: Option<u32>,
    /// The players still standing once the game is over.
    pub winners: Vec<u32>,
}

impl World {
    /// VictoryConditions' `areAllies`: each player counts the other's default team
    /// as an ally.
    fn are_allies(&self, a: u32, b: u32) -> bool {
        use crate::players::Relationship::Allies;
        self.player_team_relationship(a, b) == Allies
            && self.player_team_relationship(b, a) == Allies
    }
    /// `VictoryConditions::cachePlayerPtrs` for a scenario's playable sides.
    pub(super) fn enable_victory(&mut self, mut players: Vec<u32>) {
        players.sort_unstable();
        players.dedup();
        self.victory = Some(Victory {
            players,
            defeated: BTreeMap::new(),
            single_alliance: false,
            end_frame: 0,
            local_defeated: None,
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
    /// `isLocalAlliedVictory`, `isLocalAlliedDefeat` and `isLocalDefeat`: an observer
    /// (no local player) never wins or is defeated itself, and sees the allied defeat
    /// once one alliance remains.
    pub fn local_victory_state(&self) -> [bool; 3] {
        let Some(v) = &self.victory else {
            return [false; 3];
        };
        let Some(local) = self.local_player().filter(|p| v.players.contains(p)) else {
            return [false, v.single_alliance, false];
        };
        // hasAchievedVictory: a surviving player is the local one or its ally.
        let achieved = v.single_alliance
            && v.players.iter().any(|&p| {
                !self.single_player_defeated(p) && (p == local || self.are_allies(p, local))
            });
        [
            achieved,
            v.single_alliance && !achieved,
            v.defeated.contains_key(&local),
        ]
    }
    pub fn player_defeated(&self, player: u32) -> bool {
        self.victory
            .as_ref()
            .is_some_and(|v| v.defeated.contains_key(&player))
    }
    /// `VictoryConditions::hasSinglePlayerBeenDefeated` with VICTORY_NOBUILDINGS:
    /// no live structure that counts for victory.
    pub(super) fn single_player_defeated(&self, player: u32) -> bool {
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
        if victory.local_defeated.is_none() {
            // cachePlayerPtrs: observers take no part.
            let observers: Vec<u32> = (self.players.iter().flat_map(|r| &r.players))
                .filter(|p| p.is_observer())
                .map(|p| p.id)
                .collect();
            let v = self.victory.as_mut().unwrap();
            v.players.retain(|p| !observers.contains(p));
        }
        let Some(victory) = &self.victory else { return };
        let players = victory.players.clone();
        let alive: Vec<u32> = players
            .iter()
            .copied()
            .filter(|&p| !self.single_player_defeated(p))
            .collect();
        let tick = self.tick;
        let local = self.local_player().filter(|p| players.contains(p));
        if victory.local_defeated.is_none() {
            // cachePlayerPtrs: without a local player the radar is forced on.
            self.victory.as_mut().unwrap().local_defeated = Some(local.is_none());
            self.radar_forced |= local.is_none();
        }
        // VictoryConditions::areAllies requires both directions. As in the source,
        // compare every survivor to the first one rather than assuming transitivity.
        let single_alliance = alive.first().is_none_or(|&first| {
            alive
                .iter()
                .skip(1)
                .all(|&other| self.are_allies(first, other))
        });
        let victory = self.victory.as_mut().unwrap();
        if !victory.single_alliance && single_alliance {
            victory.single_alliance = true;
            victory.end_frame = tick;
        }
        for player in players {
            let victory = self.victory.as_ref().unwrap();
            if victory.defeated.contains_key(&player) || !self.single_player_defeated(player) {
                continue;
            }
            self.victory.as_mut().unwrap().defeated.insert(player, tick);
            // revealMapForPlayerPermanently, not for a player out on the first frames.
            if tick > 1
                && let Some(shroud) = self.shroud.as_mut()
            {
                shroud.reveal_map_permanently(player);
            }
            self.kill_player(player);
        }
        // The local player's elimination forces the radar on once.
        if let Some(local) = local
            && self.victory.as_ref().unwrap().local_defeated == Some(false)
            && self.single_player_defeated(local)
        {
            self.victory.as_mut().unwrap().local_defeated = Some(true);
            self.radar_forced = true;
        }
    }
    /// `Radar::isRadarForced`: the local defeat, an observer or RADAR_FORCE_ENABLE.
    pub fn radar_forced(&self) -> bool {
        self.radar_forced
    }
    /// The local player's radar shows (`isRadarForced() || (!isRadarHidden() &&
    /// hasRadar())`).
    pub fn radar_on(&self, local: Option<u32>) -> bool {
        self.radar_forced || (!self.radar_hidden && local.is_some_and(|p| self.has_radar(p)))
    }
    /// REFRESH_RADAR calls so far: the client rebuilds the radar terrain on a change.
    pub fn radar_refreshes(&self) -> u32 {
        self.radar_refreshes
    }
    /// GameLogicDispatch's MSG_SELF_DESTRUCT: with `transfer`, the first other player
    /// (in player list order) mutually allied and not defeated takes the player's
    /// assets (`transferAssetsFromThat`) before the player is killed; without one, or
    /// without `transfer`, the player is just killed.
    pub(super) fn self_destruct(&mut self, player: u32, transfer: bool) {
        if transfer {
            let ids: Vec<u32> = self
                .players
                .as_ref()
                .map(|r| r.players.iter().map(|p| p.id).collect())
                .unwrap_or_default();
            let heir = ids.into_iter().find(|&other| {
                other != player
                    && self.are_allies(player, other)
                    && !self.single_player_defeated(other)
            });
            if let Some(heir) = heir {
                self.transfer_assets(player, heir);
            }
        }
        self.kill_player(player);
    }
    /// `Player::killPlayer`: containers dump their riders (`Team::evacuateTeam`), no
    /// more useful OCL spawns, every remaining object dies (tech buildings turn
    /// neutral), and the money is withdrawn. A garrisoned civilian building returns to
    /// its owner as it empties, so it leaves the team and survives; its occupants die
    /// outside. Objects die in team-list order (`player_team_members`).
    /// The player's objects as killPlayer walks them: its team prototypes in order,
    /// each prototype's instances newest first, each team's members newest first.
    /// Objects without a team instance follow in ID order.
    fn player_team_members(&self, player: u32) -> Vec<u32> {
        let mut ids = vec![];
        if let (Some(registry), Some(system)) = (self.players.as_ref(), self.teams.as_ref()) {
            for (prototype, team) in registry.teams.iter().enumerate() {
                if team.owner != player {
                    continue;
                }
                for (instance, t) in system.instances.iter().enumerate().rev() {
                    if t.prototype == prototype && !t.removed {
                        ids.extend(self.team_members(instance as u32));
                    }
                }
            }
        }
        ids.retain(|&id| self.object(id).is_some_and(|o| o.actor.player == player));
        let listed: std::collections::HashSet<u32> = ids.iter().copied().collect();
        ids.extend(
            self.objects()
                .filter(|o| o.actor.player == player && !listed.contains(&o.actor.id))
                .map(|o| o.actor.id),
        );
        ids
    }
    pub(super) fn kill_player(&mut self, player: u32) {
        // Team::evacuateTeam: OpenContain::removeAllContained, no scatter while the
        // container lives. Every tunnel counts the network's riders
        // (TunnelContain::getContainCount); the first one empties the shared list,
        // each rider placed at that tunnel (TunnelContain::onRemoving).
        let full: Vec<u32> = self
            .player_team_members(player)
            .into_iter()
            .filter(|&id| {
                let o = self.object(id).unwrap();
                !Self::effectively_dead(o)
                    && (o.contain.as_ref().is_some_and(|c| !c.riders.is_empty())
                        || Self::transport_data_of(o).is_some_and(|d| d.tunnel.is_some()))
            })
            .collect();
        for container in full {
            let index = self.index(container).unwrap();
            if self
                .transport_data(index)
                .is_some_and(|d| d.tunnel.is_some())
            {
                let at = self.objects[index].as_ref().unwrap().position;
                for rider in self.riders(container) {
                    let Some(primary) = self.contained_by(rider) else {
                        continue;
                    };
                    self.remove_from_contain(primary, rider, false);
                    let _ = self.set_position(rider, at);
                }
                continue;
            }
            for rider in self.riders(container) {
                self.remove_from_contain(container, rider, false);
            }
        }
        self.dead_players.insert(player);
        let doomed: Vec<u32> = self
            .player_team_members(player)
            .into_iter()
            .filter(|&id| !Self::effectively_dead(self.object(id).unwrap()))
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
