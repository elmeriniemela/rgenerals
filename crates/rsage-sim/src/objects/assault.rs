//! `AssaultTransportAIUpdate` (Troop Crawler): its DEPLOY weapon designates a target, the
//! healthy riders jump out to fight it and wounded ones climb back in to heal.
//! See docs/TRANSPORT.md#assault-transports.
use super::*;

/// One member: (id, healing, new). New members ride along until the next order.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct State {
    pub members: Vec<(u32, bool, bool)>,
    pub designated: Option<u32>,
    pub attack_move: Option<[f32; 3]>,
    pub attack_object: bool,
    pub new_occupants_are_new: bool,
}

impl World {
    /// `aiDoCommand` with a non-AI source: an attack order arms the assault, idle calls the
    /// riders back, anything else forgets it.
    pub(super) fn assault_order(&mut self, id: u32, message: &Message) {
        let Some(index) = self.index(id) else {
            return;
        };
        if !self.objects[index]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .any(|m| {
                matches!(
                    m,
                    ModuleData::AiUpdate {
                        assault: Some(_),
                        ..
                    }
                )
            })
        {
            return;
        }
        if matches!(message, Message::DoStop) {
            self.retrieve_members(index);
        }
        let o = self.objects[index].as_mut().unwrap();
        o.assault = State::default();
        match message {
            Message::DoAttackMoveTo { position } => o.assault.attack_move = Some(*position),
            Message::DoAttackObject { .. } => o.assault.attack_object = true,
            _ => {}
        }
    }
    /// `beginAssault`, from a DEPLOY damage weapon's shot.
    pub(super) fn begin_assault(&mut self, index: usize, target: u32) {
        self.objects[index].as_mut().unwrap().assault.designated = Some(target);
    }
    fn set_chase(&mut self, id: u32, allowed: bool) {
        if let Some(ai) = self
            .index(id)
            .and_then(|i| self.objects[i].as_mut().unwrap().ai.as_mut())
        {
            ai.set_allowed_to_chase(allowed);
        }
    }
    fn member_ratio(&self, id: u32) -> Option<f32> {
        self.object(id)
            .map(|o| o.actor.health / o.max_health.max(1e-6))
    }
    /// Outside members are ordered back in.
    fn retrieve_members(&mut self, index: usize) {
        let transport = self.objects[index].as_ref().unwrap().actor.id;
        let members: Vec<u32> = self.objects[index]
            .as_ref()
            .unwrap()
            .assault
            .members
            .iter()
            .map(|m| m.0)
            .collect();
        for member in members {
            self.enter_transport(member, transport);
        }
    }
    fn enter_transport(&mut self, member: u32, transport: u32) {
        let Some(o) = self.object(member) else {
            return;
        };
        if o.contained_by.is_some()
            || o.ai
                .as_ref()
                .is_some_and(|ai| ai.state() == Some(ai::AI_ENTER))
        {
            return;
        }
        self.command(
            member,
            CommandSource::Ai,
            |ai, view, rng, effects, _, ctx| {
                ai.enter_object(
                    view,
                    member,
                    rng,
                    effects,
                    ctx,
                    transport,
                    true,
                    CommandSource::Ai,
                )
            },
        );
    }
    /// `AssaultTransportAIUpdate::update` before the AI runs.
    pub(super) fn update_assault(&mut self, index: usize, ratio: f32) {
        let o = self.objects[index].as_ref().unwrap();
        let transport = o.actor.id;
        let mut s = o.assault.clone();
        if Self::effectively_dead(o) {
            // giveFinalOrders: the outside members take over the original order.
            let target = s.designated.filter(|&t| self.object(t).is_some());
            for &(member, ..) in &s.members {
                match (s.attack_object, target, s.attack_move) {
                    (true, Some(t), _) => self.command(
                        member,
                        CommandSource::Player,
                        |ai, view, rng, effects, _, ctx| {
                            ai.attack_object(
                                view,
                                member,
                                rng,
                                effects,
                                ctx,
                                t,
                                false,
                                false,
                                CommandSource::Player,
                            )
                        },
                    ),
                    (_, _, Some(p)) => self.command(
                        member,
                        CommandSource::Player,
                        |ai, view, rng, effects, _, ctx| {
                            ai.attack_move_to_position(
                                view,
                                member,
                                rng,
                                effects,
                                ctx,
                                p,
                                true,
                                false,
                                CommandSource::Player,
                            )
                        },
                    ),
                    _ => {}
                }
                self.set_chase(member, false);
            }
            self.objects[index]
                .as_mut()
                .unwrap()
                .assault
                .members
                .clear();
            return;
        }
        // Members that died or took another order leave the list (and stop chasing).
        let leaving: Vec<u32> = s
            .members
            .iter()
            .map(|m| m.0)
            .filter(|&member| {
                !self.object(member).is_some_and(|m| {
                    !Self::effectively_dead(m)
                        // m_lastCommandSource starts as CMD_FROM_AI.
                        && m.ai.as_ref().is_some_and(|ai| {
                            ai.last_source().is_none_or(|s| s == CommandSource::Ai)
                        })
                })
            })
            .collect();
        s.members.retain(|m| !leaving.contains(&m.0));
        for member in leaving {
            self.set_chase(member, false);
        }
        // New passengers join.
        for rider in self.riders(transport) {
            if s.members.iter().any(|m| m.0 == rider) {
                continue;
            }
            let wounded = self.member_ratio(rider).is_some_and(|r| r < ratio);
            s.members.push((rider, wounded, s.new_occupants_are_new));
            self.set_chase(rider, true);
        }
        s.new_occupants_are_new = true;
        // isAttackPointless: attacking with only new members.
        let attacking = self.objects[index]
            .as_ref()
            .unwrap()
            .ai
            .as_ref()
            .is_some_and(Ai::attacking);
        if attacking && s.members.iter().all(|m| m.2) {
            self.objects[index].as_mut().unwrap().assault = s;
            self.command(
                transport,
                CommandSource::Ai,
                |ai, view, rng, effects, _, ctx| {
                    ai.idle(
                        view,
                        transport,
                        rng,
                        effects,
                        ctx,
                        false,
                        false,
                        CommandSource::Ai,
                    )
                },
            );
            return;
        }
        let target = s
            .designated
            .filter(|&t| self.object(t).is_some_and(|t| !Self::effectively_dead(t)));
        match target {
            Some(target) => {
                for &(member, _, new) in &s.members.clone() {
                    let Some(m) = self.object(member) else {
                        continue;
                    };
                    let contained = m.contained_by.is_some();
                    let r = self.member_ratio(member).unwrap_or(0.0);
                    if contained && r >= 1.0 && !new {
                        self.command(
                            member,
                            CommandSource::Ai,
                            |ai, view, rng, effects, _, ctx| {
                                ai.exit_object(
                                    view,
                                    member,
                                    rng,
                                    effects,
                                    ctx,
                                    transport,
                                    CommandSource::Ai,
                                )
                            },
                        );
                    }
                    if !contained {
                        if r < ratio {
                            self.enter_transport(member, transport);
                        } else {
                            let m = self.object(member).unwrap();
                            let ai = m.ai.as_ref();
                            let moving =
                                ai.and_then(|a| a.motion()).is_some_and(|mo| mo.is_moving());
                            if !moving && ai.and_then(Ai::goal_object) != Some(target) {
                                self.command(
                                    member,
                                    CommandSource::Ai,
                                    |ai, view, rng, effects, _, ctx| {
                                        ai.attack_object(
                                            view,
                                            member,
                                            rng,
                                            effects,
                                            ctx,
                                            target,
                                            false,
                                            false,
                                            CommandSource::Ai,
                                        )
                                    },
                                );
                            }
                        }
                    }
                }
            }
            None => {
                let state = self.objects[index]
                    .as_ref()
                    .unwrap()
                    .ai
                    .as_ref()
                    .and_then(Ai::state);
                if let Some(p) = s
                    .attack_move
                    .filter(|_| state != Some(ai::AI_ATTACK_MOVE_TO))
                {
                    self.command(
                        transport,
                        CommandSource::Ai,
                        |ai, view, rng, effects, _, ctx| {
                            ai.attack_move_to_position(
                                view,
                                transport,
                                rng,
                                effects,
                                ctx,
                                p,
                                true,
                                false,
                                CommandSource::Ai,
                            )
                        },
                    );
                } else if s.attack_object {
                    self.objects[index].as_mut().unwrap().assault = s.clone();
                    self.retrieve_members(index);
                }
            }
        }
        self.objects[index].as_mut().unwrap().assault = s;
    }
}
