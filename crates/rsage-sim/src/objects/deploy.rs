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
}
/// `DeployStateTypes` (ALIGNING_TURRETS is not reached: turrets do not recenter first).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    ReadyToMove,
    Deploy,
    ReadyToAttack,
    Undeploy,
}

impl World {
    /// `DeployStyleAIUpdate::update` before the AI runs; true while (un)packing holds
    /// the AI busy (setTemporaryState(AI_BUSY) and setLocomotorGoalNone).
    pub(super) fn update_deploy(&mut self, index: usize, data: &DeployData) -> bool {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        let Some(ai) = o.ai.as_ref() else {
            return false;
        };
        let moving = ai
            .motion()
            .is_some_and(|m| m.waiting_for_path() || m.path().is_some());
        let in_range = ai.attacking()
            && ai
                .current_victim()
                .and_then(|v| self.query(id, v))
                .is_some_and(|q| q.within_range);
        let (mut state, mut wait) = o.deploy;
        if wait != 0 && now >= wait {
            match state {
                State::Deploy => self.set_deploy(index, data, State::ReadyToAttack, false),
                State::Undeploy => self.set_deploy(index, data, State::ReadyToMove, false),
                _ => {}
            }
            (state, wait) = self.objects[index].as_ref().unwrap().deploy;
        }
        if in_range {
            match state {
                State::ReadyToMove => self.set_deploy(index, data, State::Deploy, false),
                State::Undeploy if wait != 0 => self.set_deploy(index, data, State::Deploy, true),
                _ => {}
            }
        } else if moving {
            match state {
                State::ReadyToAttack => self.set_deploy(index, data, State::Undeploy, false),
                State::Deploy if wait != 0 => self.set_deploy(index, data, State::Undeploy, true),
                _ => {}
            }
        }
        let state = self.objects[index].as_ref().unwrap().deploy.0;
        let busy = matches!(state, State::Deploy | State::Undeploy);
        if busy
            && let Some(m) = self.objects[index]
                .as_mut()
                .unwrap()
                .ai
                .as_mut()
                .and_then(|ai| ai.motion_mut())
        {
            m.set_goal_none();
        }
        busy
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
        o.deploy = (state, wait);
        let id = o.actor.id;
        if data.turrets_only_when_deployed {
            match state {
                State::ReadyToAttack => o.turret_disabled = false,
                State::Undeploy => o.turret_disabled = true,
                _ => {}
            }
        }
        // DeployStyleAIUpdate::setMyState: the Deploy and Undeploy sounds.
        match state {
            State::Deploy => self.sound(id, SoundSource::PerUnit("Deploy"), None, None),
            State::Undeploy => self.sound(id, SoundSource::PerUnit("Undeploy"), None, None),
            _ => {}
        }
    }
    /// OBJECT_STATUS_DEPLOYED (the viewer's DEPLOYED condition).
    pub fn deployed(&self, id: u32) -> bool {
        self.object(id)
            .is_some_and(|o| o.deploy.0 == State::ReadyToAttack)
    }
}
