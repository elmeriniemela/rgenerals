//! `MobMemberSlavedUpdate`: an Angry Mob member follows its nexus, catches up when it
//! strays, and fights the nexus's victim or (within the Squirrelliness share) its own.
//! SpawnBehavior's aggregate states keep the nexus's health and level. See
//! docs/ATTACK.md#angry-mob.
use super::*;

/// `LOCOMOTORSET_WANDER`.
pub const LOCOMOTORSET_WANDER: u8 = 3;
/// `MAX_SQUIRRELLINESS`.
const MAX_SQUIRRELLINESS: f32 = 1.0;
/// `PATHFIND_CELL_SIZE_F`.
const CELL: f32 = 10.0;

/// `MobMemberSlavedUpdateModuleData`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MobData {
    /// MustCatchUpRadius (an integer).
    pub catch_up: f32,
    /// Squirrelliness.
    pub squirrelliness: f32,
    /// CatchUpCrisisBailTime, in calls to the update.
    pub bail: u32,
}

/// The member's m_slaver, m_framesToWait, m_primaryVictimID, m_isSelfTasking and
/// m_catchUpCrisisTimer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub slaver: Option<u32>,
    pub frames_to_wait: i32,
    pub primary_victim: Option<u32>,
    pub self_tasking: bool,
    pub crisis: u32,
}

impl World {
    /// The constructor's draws: m_framesToWait, then the personal color.
    pub(super) fn create_mob_member(&mut self, index: usize) {
        let wait = self.random.logic.int(0, 20);
        for _ in 0..3 {
            self.random.logic.real(0.2, 0.4);
        }
        self.objects[index].as_mut().unwrap().mob = Some(Member {
            frames_to_wait: wait,
            ..Default::default()
        });
    }
    /// `onEnslave` (`startSlavedEffects`).
    pub(super) fn enslave_mob_member(&mut self, index: usize, master: u32) {
        if let Some(m) = self.objects[index].as_mut().unwrap().mob.as_mut() {
            m.slaver = Some(master);
        }
    }
    /// `onSlaverDie` (`stopSlavedEffects`).
    pub(super) fn free_mob_member(&mut self, index: usize) {
        if let Some(m) = self.objects[index].as_mut().unwrap().mob.as_mut() {
            m.slaver = None;
        }
    }
    /// `MobMemberSlavedUpdate::update`, every frame; the decisions every 16th.
    pub(super) fn update_mob_member(&mut self, index: usize, data: &MobData) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        let Some(mut m) = o.mob else {
            return SLEEP_NONE;
        };
        let Some(master) = m.slaver.and_then(|s| self.object(s)) else {
            self.free_mob_member(index);
            self.kill_object(id);
            return SLEEP_NONE;
        };
        if o.ai.is_none() || master.ai.is_none() {
            return SLEEP_NONE;
        }
        let master_id = master.actor.id;
        m.frames_to_wait += 1;
        let wait = m.frames_to_wait;
        if wait >= 16 {
            m.frames_to_wait = 0;
        }
        self.objects[index].as_mut().unwrap().mob = Some(m);
        if wait < 16 || !self.locomotors.contains_key(&id) {
            return SLEEP_NONE;
        }
        let o = self.objects[index].as_ref().unwrap();
        let master = self.object(master_id).unwrap();
        let (my_ai, master_ai) = (o.ai.as_ref().unwrap(), master.ai.as_ref().unwrap());
        let victim = my_ai.current_victim();
        if let Some(v) = master_ai.current_victim() {
            m.primary_victim = Some(v);
        }
        let primary = m.primary_victim.filter(|&v| self.object(v).is_some());
        let to_goal = |o: &Object| {
            o.ai.as_ref()
                .filter(|a| a.is_moving())
                .and_then(Ai::motion)
                .and_then(|m| m.path())
                .map_or(0.0, |p| {
                    let end = p.last().pos;
                    rgenerals_compat::numeric::hypot(end[0] - o.position[0], end[1] - o.position[1])
                })
        };
        let (master_to_goal, my_to_goal) = (to_goal(master), to_goal(o));
        let (dx, dy, dz) = (
            o.position[0] - master.position[0],
            o.position[1] - master.position[1],
            o.position[2] - master.position[2],
        );
        let apart = dx * dx + dy * dy + dz * dz;
        let (master_moving, master_idle, master_goal) = (
            master_ai.is_moving(),
            master_ai.is_idle(),
            master_ai.goal_position(),
        );
        let (my_moving, my_goal, my_source) = (
            my_ai.is_moving(),
            my_ai.goal_position(),
            my_ai.last_source(),
        );
        let master_position = master.position;
        let spawner = self.mob_spawner_slot(master_id);
        let mut result = m;
        if apart > data.catch_up * data.catch_up {
            if master_moving {
                // Ahead of the nexus slows down; lagging snaps to it.
                let set = if master_to_goal > my_to_goal {
                    LOCOMOTORSET_WANDER
                } else {
                    LOCOMOTORSET_PANIC
                };
                self.choose_set(index, set).ok();
                let length = (master_goal[0] * master_goal[0]
                    + master_goal[1] * master_goal[1]
                    + master_goal[2] * master_goal[2])
                    .sqrt();
                if length < 1.0 {
                    self.mob_move(id, master_position);
                } else {
                    let (gx, gy, gz) = (
                        my_goal[0] - master_goal[0],
                        my_goal[1] - master_goal[1],
                        my_goal[2] - master_goal[2],
                    );
                    if (gx * gx + gy * gy + gz * gz).sqrt() > 5.0 * CELL {
                        self.mob_move(id, master_goal);
                    }
                }
            } else {
                self.choose_set(index, LOCOMOTORSET_PANIC).ok();
                self.mob_move(id, master_position);
            }
            if apart > (data.catch_up * 3.0) * (data.catch_up * 3.0) {
                result.crisis += 1;
                if result.crisis > data.bail {
                    self.store_mob(index, result);
                    self.kill_object(id);
                    return SLEEP_NONE;
                } else if result.crisis > data.bail / 3 {
                    self.mob_move(id, master_position);
                }
            }
        } else if my_moving {
            result.crisis = 0;
            let set = match self.random.logic.int(0, 10) {
                1 => Some(LOCOMOTORSET_WANDER),
                2 => Some(LOCOMOTORSET_PANIC),
                3 => Some(LOCOMOTORSET_NORMAL),
                _ => None,
            };
            if let Some(set) = set {
                self.choose_set(index, set).ok();
            }
        } else if spawner.is_some() {
            result.crisis = 0;
            // A stopped nexus (the player pressed stop) stops the mob.
            if master_idle {
                result.primary_victim = None;
                self.store_mob(index, result);
                self.mob_idle(id);
                return SLEEP_NONE;
            }
            let mut victim = victim;
            if self.may_spawn_self_task(
                master_id,
                data.squirrelliness.clamp(0.0, MAX_SQUIRRELLINESS),
            ) && my_source != Some(CommandSource::Ai)
                && let Some(target) = self.mob_mood_target(id)
                && Some(target) != victim
            {
                victim = Some(target);
                self.mob_attack(id, target);
                result.self_tasking = true;
            }
            if victim.is_none() {
                if let Some(p) = primary {
                    self.mob_attack(id, p);
                }
                result.self_tasking = false;
            }
        }
        // A kill above may have removed the member.
        if self.index(id).is_some() {
            self.store_mob(index, result);
        }
        SLEEP_NONE
    }
    fn store_mob(&mut self, index: usize, m: Member) {
        if let Some(o) = self.objects[index].as_mut() {
            o.mob = Some(m);
        }
    }
    /// The master's first SpawnBehavior slot (`getSpawnBehaviorInterface`).
    fn mob_spawner_slot(&self, master: u32) -> Option<usize> {
        self.object(master)?
            .modules
            .iter()
            .position(|m| matches!(m, ModuleData::Spawner { .. }))
    }
    /// `SpawnBehavior::maySpawnSelfTaskAI`: only while the nexus's last command came
    /// from its own AI, and below the self-tasking share.
    fn may_spawn_self_task(&self, master: u32, ratio: f32) -> bool {
        let Some(o) = self.object(master) else {
            return false;
        };
        let Some(slot) = self.mob_spawner_slot(master) else {
            return false;
        };
        let members = o.spawn_states.get(&slot).map_or(&[][..], |s| s.members());
        if members.is_empty() || ratio == 0.0 {
            return false;
        }
        if o.ai.as_ref().and_then(Ai::last_source) != Some(CommandSource::Ai) {
            return false;
        }
        let tasking = members
            .iter()
            .filter(|&&m| {
                self.object(m)
                    .and_then(|o| o.mob)
                    .is_some_and(|m| m.self_tasking)
            })
            .count();
        (tasking as f32 / members.len() as f32) < ratio
    }
    fn mob_move(&mut self, id: u32, goal: [f32; 3]) {
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.move_to_position(
                view,
                id,
                rng,
                effects,
                ctx,
                goal,
                true,
                false,
                CommandSource::Ai,
            )
        });
    }
    fn mob_idle(&mut self, id: u32) {
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.idle(view, id, rng, effects, ctx, false, false, CommandSource::Ai)
        });
    }
    /// `aiAttackObject(target, 999, CMD_FROM_AI)`.
    fn mob_attack(&mut self, id: u32, target: u32) {
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.attack_object(
                view,
                id,
                rng,
                effects,
                ctx,
                target,
                false,
                false,
                CommandSource::Ai,
            )
        });
    }
    /// `getNextMoodTarget(FALSE, FALSE)`.
    fn mob_mood_target(&mut self, id: u32) -> Option<u32> {
        let mut found = None;
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            found = ai.mood_target(view, id, rng, effects, ctx, false, false);
            false
        });
        found
    }
    /// `SpawnBehavior::computeAggregateStates` (AggregateHealth, every frame): the
    /// nexus and its members share the highest veterancy level, and the nexus's
    /// health is the members' share of SpawnNumber full-health members. When the
    /// owner has any member selected, the rest of the mob and the nexus join its
    /// selection (an added MSG_CREATE_SELECTED_GROUP). The health box sits at the
    /// members' mean position.
    pub(super) fn aggregate_spawn_states(&mut self, index: usize, slot: usize, number: u32) {
        let o = self.objects[index].as_ref().unwrap();
        let (id, player, center) = (o.actor.id, o.actor.player, o.position);
        let members: Vec<u32> = o
            .spawn_states
            .get(&slot)
            .map(|s| s.members().to_vec())
            .unwrap_or_default();
        let selection = self.selection(player);
        let living: Vec<u32> = members
            .iter()
            .copied()
            .filter(|&m| self.object(m).is_some())
            .collect();
        if living.iter().any(|m| selection.contains(m)) {
            let mut add: Vec<u32> = living
                .iter()
                .copied()
                .filter(|m| !selection.contains(m))
                .collect();
            if !selection.contains(&id) {
                add.push(id);
            }
            if !add.is_empty() {
                self.dispatch(MessageRecord {
                    tick: self.tick,
                    player,
                    message: Message::CreateSelectedGroup {
                        new_group: false,
                        objects: add,
                    },
                });
            }
        }
        let (mut count, mut health, mut max) = (0, 0.0, 0.0);
        let mut sum = [0.0f32; 3];
        for member in members {
            let Some(mi) = self.index(member) else {
                continue;
            };
            let (level, theirs) = (
                self.objects[index].as_ref().unwrap().level,
                self.objects[mi].as_ref().unwrap().level,
            );
            if theirs > level {
                self.set_veterancy_level(index, theirs, false);
            } else if theirs < level {
                self.set_veterancy_level(mi, level, false);
            }
            let m = self.objects[mi].as_ref().unwrap();
            for (s, p) in sum.iter_mut().zip(m.position) {
                *s += p;
            }
            health += m.actor.health;
            max += m.max_health;
            count += 1;
        }
        let o = self.objects[index].as_mut().unwrap();
        // With no member the mean is undefined; the nexus dies with its last one.
        if count > 0 {
            o.health_box_offset = std::array::from_fn(|i| sum[i] / count as f32 - center[i]);
        }
        // setInitialHealth(percent) of the ImmortalBody's maximum.
        let percent = if count > 0 {
            let perfect = max / count as f32 * number as f32;
            100.0 * (health / perfect)
        } else {
            0.0
        };
        // ImmortalBody: never below one hit point.
        o.actor.health = (o.max_health * percent / 100.0).max(1.0);
    }
}

/// What SpawnBehavior relays to slaves without free will.
pub(super) enum SlaveOrder {
    /// `orderSlavesToAttackTarget`: aiForceAttackObject.
    Attack(u32),
    /// `orderSlavesToAttackPosition`.
    AttackPosition([f32; 3]),
    /// `orderSlavesToGoIdle`.
    Idle,
}

impl World {
    /// AIGroup's `orderSlavesTo*` calls: a spawner whose slaves lack free will
    /// (`doSlavesHaveFreedom`) passes the group order on to each of them.
    pub(super) fn order_slaves(&mut self, id: u32, order: SlaveOrder, source: CommandSource) {
        let Some(o) = self.object(id) else { return };
        let slot = o
            .modules
            .iter()
            .position(|m| matches!(m, ModuleData::Spawner { data, .. } if !data.free_will));
        let Some(slot) = slot else { return };
        let slaves = o
            .spawn_states
            .get(&slot)
            .map(|s| s.members().to_vec())
            .unwrap_or_default();
        for slave in slaves {
            if self.object(slave).is_none_or(|s| s.ai.is_none()) {
                continue;
            }
            self.command(
                slave,
                source,
                |ai, view, rng, effects, _, ctx| match order {
                    SlaveOrder::Attack(target) => ai
                        .attack_object(view, slave, rng, effects, ctx, target, true, false, source),
                    SlaveOrder::AttackPosition(p) => {
                        ai.attack_position(view, slave, rng, effects, ctx, p, false, source)
                    }
                    SlaveOrder::Idle => {
                        ai.idle(view, slave, rng, effects, ctx, false, false, source)
                    }
                },
            );
        }
    }
}

impl World {
    /// A mob member's nexus (`MobMemberSlavedUpdate::getSlaverID`).
    pub fn mob_slaver(&self, id: u32) -> Option<u32> {
        self.object(id)?.mob?.slaver
    }
    /// `Object::getHealthBoxPosition`'s offset: `m_healthBoxOffset`, plus 20 up for a
    /// MOB_NEXUS ("dear God, I confess my kluge").
    pub fn health_box_offset(&self, id: u32) -> [f32; 3] {
        let Some(o) = self.object(id) else {
            return [0.0; 3];
        };
        let mut offset = o.health_box_offset;
        if self.templates[o.template].is_kind_of("MOB_NEXUS") {
            offset[2] += 20.0;
        }
        offset
    }
}
