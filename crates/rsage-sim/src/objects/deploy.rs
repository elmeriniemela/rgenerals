//! `DeployStyleAIUpdate` (Nuke Cannon, Sentry Drone): the unit unpacks before it can fire
//! and packs before it can move. See docs/ATTACK.md#deploying-units.
use super::*;

/// `DeployStyleAIUpdateModuleData`, in frames.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DeployData {
    pub unpack: u32,
    pub pack: u32,
    pub turrets_only_when_deployed: bool,
    #[serde(default)]
    pub turrets_must_center: bool,
    /// `ManualDeployAnimations`: (un)packing poses the clip by progress.
    #[serde(default)]
    pub manual: bool,
}
/// `DeployStateTypes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum State {
    #[default]
    ReadyToMove,
    Deploy,
    ReadyToAttack,
    Undeploy,
    AligningTurrets,
}

impl World {
    /// The clip frame ManualDeployAnimations last set, while the unit (un)packs.
    pub fn deploy_animation_frame(&self, id: u32) -> Option<u32> {
        let o = self.object(id)?;
        matches!(o.deploy.0, State::Deploy | State::Undeploy)
            .then_some(o.deploy_frame)
            .flatten()
    }
    /// `DeployStyleAIUpdate::update` before the AI runs: while (un)packing or aligning
    /// its turret the machine is held busy (setTemporaryState(AI_BUSY)) and the
    /// locomotor goal cleared; the AI update itself still runs (its turret turns).
    pub(super) fn update_deploy(&mut self, index: usize, data: &DeployData) {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        let slot = o.current_slot.get();
        let has_weapon = self.current_range(o).is_some();
        let Some(ai) = o.ai.as_ref() else {
            return;
        };
        let moving = ai
            .motion()
            .is_some_and(|m| m.waiting_for_path() || m.path().is_some());
        // isWithinAttackRange of the current victim, else of getCurrentVictimPos.
        let in_range = has_weapon
            && ai.attacking()
            && match ai.current_victim() {
                Some(v) => self.query(id, v).is_some_and(|q| q.within_range),
                None => ai
                    .position_target()
                    .is_some_and(|p| self.position_in_range(id, p)),
            };
        let guard_idle = ai.in_guard_idle();
        let turret = ai.turret_controls(slot);
        let natural = ai.turret_natural();
        let (mut state, mut wait) = o.deploy;
        if wait != 0 && now >= wait {
            match state {
                State::Deploy => self.set_deploy(index, data, State::ReadyToAttack, false),
                State::Undeploy => self.set_deploy(index, data, State::ReadyToMove, false),
                _ => {}
            }
            (state, wait) = self.objects[index].as_ref().unwrap().deploy;
        }
        if in_range || guard_idle {
            match state {
                State::ReadyToMove => self.set_deploy(index, data, State::Deploy, false),
                State::Undeploy if wait != 0 => self.set_deploy(index, data, State::Deploy, true),
                State::AligningTurrets => self.set_deploy(index, data, State::ReadyToAttack, false),
                _ => {}
            }
        } else if moving {
            match state {
                State::ReadyToAttack if turret && data.turrets_must_center => {
                    self.set_deploy(index, data, State::AligningTurrets, false)
                }
                State::ReadyToAttack => self.set_deploy(index, data, State::Undeploy, false),
                State::Deploy if wait != 0 => self.set_deploy(index, data, State::Undeploy, true),
                // Without a turret on the current weapon the unit stays aligning.
                State::AligningTurrets if turret && natural => {
                    self.set_deploy(index, data, State::Undeploy, false)
                }
                _ => {}
            }
        }
        // ManualDeployAnimations: DEPLOY shows getPackTime() minus the frames left (the
        // pack time even when unpacking, wrapping as the unsigned original does past
        // it), UNDEPLOY the frames left.
        let o = self.objects[index].as_mut().unwrap();
        let (state, wait) = o.deploy;
        if data.manual {
            let left = wait.wrapping_sub(now);
            match state {
                State::Deploy => o.deploy_frame = Some(data.pack.wrapping_sub(left)),
                State::Undeploy => o.deploy_frame = Some(left),
                _ => {}
            }
        }
        if matches!(
            state,
            State::Deploy | State::Undeploy | State::AligningTurrets
        ) {
            self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
                ai.busy_for_a_frame(view, id, rng, effects, ctx);
                false
            });
            if let Some(m) = self.objects[index]
                .as_mut()
                .unwrap()
                .ai
                .as_mut()
                .and_then(|ai| ai.motion_mut())
            {
                m.set_goal_none();
            }
        }
    }
    /// `setMyState`; a reversed deploy keeps the progress made so far.
    fn set_deploy(&mut self, index: usize, data: &DeployData, state: State, reverse: bool) {
        let now = self.tick;
        let o = self.objects[index].as_mut().unwrap();
        let (_, wait) = o.deploy;
        let total = match state {
            State::Deploy => data.unpack,
            _ => data.pack,
        };
        let wait = match state {
            // getUnpackTime in both reversals, as the source does.
            State::Deploy | State::Undeploy if reverse => {
                now + data.unpack - wait.saturating_sub(now).min(data.unpack)
            }
            State::Deploy | State::Undeploy => now + total,
            _ => 0,
        };
        let slot = o.current_slot.get();
        o.deploy = (state, wait);
        let id = o.actor.id;
        if data.turrets_only_when_deployed {
            match state {
                State::ReadyToAttack => o.turret_disabled = false,
                State::Undeploy => o.turret_disabled = true,
                _ => {}
            }
        }
        // ALIGNING_TURRETS recenters the current weapon's turret.
        if state == State::AligningTurrets {
            self.command(id, CommandSource::Ai, |ai, _, rng, _, _, _| {
                if ai.turret_controls(slot) {
                    ai.recenter_turret(now, rng);
                }
                false
            });
        }
        // DeployStyleAIUpdate::setMyState: the Deploy and Undeploy sounds.
        match state {
            State::Deploy => self.sound(id, SoundSource::PerUnit("Deploy"), None, None),
            State::Undeploy => self.sound(id, SoundSource::PerUnit("Undeploy"), None, None),
            _ => {}
        }
    }
}

/// `setMyState`'s model conditions: DEPLOY sets UNPACKING, READY_TO_ATTACK swaps it for
/// DEPLOYED (kept while aligning), UNDEPLOY clears both for PACKING and READY_TO_MOVE
/// clears PACKING.
pub(super) fn flag(state: State) -> Option<&'static str> {
    match state {
        State::ReadyToMove => None,
        State::Deploy => Some("UNPACKING"),
        State::ReadyToAttack | State::AligningTurrets => Some("DEPLOYED"),
        State::Undeploy => Some("PACKING"),
    }
}
