//! `HackInternetAIUpdate`: the Hacker unpacks, then earns cash every CashUpdateDelay
//! (CashUpdateDelayFast inside an Internet Center) until an order makes him pack up.
//! See docs/PRODUCTION.md#internet-hacking.
use super::*;

/// `HackInternetAIUpdateModuleData`, durations in frames.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HackData {
    pub unpack: u32,
    pub pack: u32,
    pub variation: f32,
    pub delay: u32,
    pub delay_fast: u32,
    /// Regular, veteran, elite and heroic cash amounts.
    pub cash: [u32; 4],
    pub xp: i32,
}
/// `HackInternetStateMachine`'s states.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Stage {
    Unpacking,
    Hacking,
    Packing,
}
/// The running hack state and `m_pendingCommand`.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Hacking {
    pub stage: Stage,
    pub frames: u32,
    pub(crate) pending: Option<(JetCommand, CommandSource)>,
}

impl World {
    fn hack_data(&self, index: usize) -> Option<HackData> {
        self.objects[index]
            .as_ref()?
            .modules
            .iter()
            .find_map(|m| match m {
                ModuleData::AiUpdate { hack, .. } => hack.clone(),
                _ => None,
            })
    }
    /// The hack machine's state, mirrored on the AI (not idle while it runs).
    fn set_hacking(&mut self, index: usize, hacking: Option<Hacking>) {
        let o = self.objects[index].as_mut().unwrap();
        o.hacking = hacking;
        if let Some(ai) = o.ai.as_mut() {
            ai.set_hack_machine(hacking.is_some());
        }
    }
    /// `isHackingPackingOrUnpacking` (the button is restricted meanwhile).
    pub fn hacking(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| o.hacking.is_some())
    }
    /// `AIUpdateInterface::privateHackInternet`: the machine clears, then UNPACKING.
    pub(super) fn hack_internet(&mut self, id: u32, source: CommandSource) {
        let Some(index) = self.index(id) else {
            return;
        };
        let Some(data) = self.hack_data(index) else {
            return;
        };
        let o = self.objects[index].as_ref().unwrap();
        if o.hacking.is_some()
            || o.ai
                .as_ref()
                .is_none_or(|ai| !ai.allowed(&View(self), o.actor.id, false, source))
        {
            return;
        }
        self.command(id, source, |ai, view, rng, effects, _, ctx| {
            ai.idle(view, id, rng, effects, ctx, false, false, source)
        });
        let v = self
            .random
            .logic
            .real(1.0 - data.variation, 1.0 + data.variation);
        self.set_hacking(
            index,
            Some(Hacking {
                stage: Stage::Unpacking,
                frames: (data.unpack as f32 * v) as u32,
                pending: None,
            }),
        );
        // UnpackingState::onEnter.
        self.sound(id, SoundSource::PerUnit("UnitUnpack"), None, None);
    }
    /// `HackInternetAIUpdate::aiDoCommand` while hacking or packing: the order waits
    /// until the Hacker has packed up. True when the order was held.
    pub(super) fn hack_gate(&mut self, id: u32, source: CommandSource, cmd: JetCommand) -> bool {
        let Some(index) = self.index(id) else {
            return false;
        };
        let o = self.objects[index].as_ref().unwrap();
        let Some(h) = o.hacking.filter(|h| h.stage != Stage::Unpacking) else {
            return false;
        };
        if o.ai
            .as_ref()
            .is_none_or(|ai| !ai.allowed(&View(self), o.actor.id, false, source))
        {
            return true;
        }
        let contained = o.contained_by.is_some();
        let mut h = Hacking {
            pending: Some((cmd, source)),
            ..h
        };
        if h.stage == Stage::Hacking {
            let data = self.hack_data(index).unwrap();
            let v = self
                .random
                .logic
                .real(1.0 - data.variation, 1.0 + data.variation);
            // getPackTime: no packing when leaving a building.
            let pack = if contained { 0 } else { data.pack };
            h.stage = Stage::Packing;
            h.frames = (pack as f32 * v) as u32;
            // PackingState::onEnter.
            self.sound(id, SoundSource::PerUnit("UnitPack"), None, None);
        }
        self.set_hacking(index, Some(h));
        true
    }
    /// The HackInternetStateMachine states, once a frame.
    pub(super) fn update_hacking(&mut self) {
        let now = self.tick;
        let active: Vec<usize> = (0..self.objects.len())
            .filter(|&i| {
                self.objects[i]
                    .as_ref()
                    .is_some_and(|o| o.hacking.is_some() && !o.disabled(now))
            })
            .collect();
        for index in active {
            self.update_hack(index);
        }
    }
    fn update_hack(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let mut h = o.hacking.unwrap();
        let id = o.actor.id;
        // Any other order clears the machine (only moves and attacks wait).
        if Self::effectively_dead(o) || !o.ai.as_ref().is_some_and(Ai::in_idle_state) {
            self.set_hacking(index, None);
            return;
        }
        let data = self.hack_data(index).unwrap();
        let contained = o.contained_by.is_some();
        if h.frames > 0 {
            h.frames -= 1;
            self.set_hacking(index, Some(h));
            return;
        }
        match h.stage {
            Stage::Unpacking => {
                h.stage = Stage::Hacking;
                h.frames = if contained {
                    data.delay_fast
                } else {
                    data.delay
                };
            }
            Stage::Hacking => {
                // The veterancy amount, falling back to lower levels, else 1.
                let level = o.level.min(3) as usize;
                let amount = (0..=level)
                    .rev()
                    .map(|l| data.cash[l])
                    .find(|&a| a > 0)
                    .unwrap_or(1);
                let (player, at, container) = (o.actor.player, o.position, o.contained_by);
                if let Some(p) = self
                    .construction
                    .as_mut()
                    .and_then(|c| c.report.players.get_mut(&player))
                {
                    p.money = p.money.wrapping_add(amount);
                    p.earned = p.earned.wrapping_add(amount);
                }
                if amount > 0 {
                    self.academy_income(player);
                }
                self.add_experience_points(index, data.xp, true);
                // The green GUI:AddCash 20 above the hacker, jittered over his
                // Internet Center; hidden from others while he or it is stealthed and
                // undetected. Then UnitCashPing.
                self.notices.push(Notice::Cash {
                    object: id,
                    player,
                    amount: amount as i32,
                    position: [at[0], at[1], at[2] + 20.0],
                    scatter: container,
                    stealth: true,
                    color: Some([0, 255, 0]),
                    lose: false,
                });
                self.sound(id, SoundSource::PerUnit("UnitCashPing"), None, None);
                h.frames = if contained {
                    data.delay_fast
                } else {
                    data.delay
                };
            }
            Stage::Packing => {
                // PACKING succeeds to AI_IDLE; the idle Hacker runs the held order.
                self.set_hacking(index, None);
                if let Some((cmd, source)) = h.pending {
                    match cmd {
                        JetCommand::AttackPosition(p) => {
                            self.attack_position_order(id, p, source, ai::NO_MAX_SHOTS_LIMIT)
                        }
                        JetCommand::MoveTo(p) => self.group_move_to_position(&[id], p, source),
                        JetCommand::GuardPosition(p, mode) => {
                            self.guard_position_order(id, p, mode, source)
                        }
                        JetCommand::GuardArea(area, center) => {
                            self.guard_area_order(id, area, center)
                        }
                        JetCommand::Hunt => self.hunt_order(id, source),
                        JetCommand::GuardRetaliate(victim, p) => {
                            self.guard_retaliate_order(id, victim, p)
                        }
                        JetCommand::GuardObject(t, mode) => {
                            self.guard_object_order(id, t, mode, source)
                        }
                        JetCommand::AppendWaypoint(p) => self.append_waypoint_order(id, p, source),
                        JetCommand::AttackMove(p) => self.attack_move_order(id, p, source),
                        JetCommand::FollowWaypoints(..)
                        | JetCommand::AttackTeam(_)
                        | JetCommand::AttackArea(_)
                        | JetCommand::ForceAttack(_) => self.issue_jet_command(id, source, cmd),
                        // Stops and airfield landings are not held by the hacker.
                        JetCommand::Idle | JetCommand::Enter(_) | JetCommand::GetRepaired(_) => {}
                        JetCommand::MoveAway(unit) => self.move_away_from_unit(id, unit, 0),
                        JetCommand::Attack(t) => {
                            self.command(id, source, |ai, view, rng, effects, _, ctx| {
                                ai.attack_object(
                                    view, id, rng, effects, ctx, t, false, false, source,
                                )
                            });
                        }
                    }
                }
                return;
            }
        }
        self.set_hacking(index, Some(h));
    }
}
