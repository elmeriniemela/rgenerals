//! JetAIUpdate's jet states (JetAIUpdate.cpp): taxiing from the hangar to the
//! parking space, orienting in it and reloading. Original source copyright
//! Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
//!
//! Explicit boundaries: runway takeoff and landing, returning for ammo, the
//! dead-airfield states and aircraft carriers (flight-deck taxi locations).
use super::{Bound, World};
use crate::motion::MoveState;
use crate::route::Path;
use crate::state_machine as sm;

/// JetAIStateType (distinct from AIStateType).
pub const TAXI_FROM_HANGAR: u32 = 1001;
pub const ORIENT_FOR_PARKING_PLACE: u32 = 1009;
pub const RELOAD_AMMO: u32 = 1010;

/// JetAIUpdate's per-object state used by the ported jet states.
#[derive(Debug, Clone, Default)]
pub struct Jet {
    pub needs_runway: bool,
    pub helipad: bool,
    pub parking_offset: f32,
    /// TAKEOFF_IN_PROGRESS, LANDING_IN_PROGRESS, TAXI_IN_PROGRESS.
    pub takeoff: bool,
    pub landing: bool,
    pub taxi: bool,
    /// The taxi state's AIInternalMoveToState.
    pub taxi_move: MoveState,
    /// JetOrHeliReloadAmmoState::m_reloadTime/m_reloadDoneFrame.
    pub reload_time: u32,
    pub reload_done: u32,
}
impl Jet {
    pub fn hash_state(&self, crc: &mut rsage_compat::checksum::Crc) {
        crc.update(b"jet-v1");
        for v in [self.takeoff, self.landing, self.taxi] {
            crc.update(&[v as u8]);
        }
        crc.update(&self.reload_time.to_le_bytes());
        crc.update(&self.reload_done.to_le_bytes());
        self.taxi_move.hash_state(crc);
    }
}

/// The jet states' transitions: JetAIStateMachine for runway jets,
/// HeliAIStateMachine for helipad aircraft.
pub fn definitions(needs_runway: bool) -> Vec<sm::Definition> {
    let d = |id, success, failure| sm::Definition {
        id,
        success,
        failure,
        transitions: vec![],
    };
    if needs_runway {
        vec![
            d(TAXI_FROM_HANGAR, ORIENT_FOR_PARKING_PLACE, super::AI_IDLE),
            d(ORIENT_FOR_PARKING_PLACE, RELOAD_AMMO, super::AI_IDLE),
            d(RELOAD_AMMO, super::AI_IDLE, super::AI_IDLE),
        ]
    } else {
        vec![d(TAXI_FROM_HANGAR, super::AI_IDLE, super::AI_IDLE)]
    }
}

impl<W: World> Bound<'_, '_, W> {
    fn jet(&mut self) -> &mut Jet {
        self.ai.jet.as_mut().expect("jet AI")
    }
    /// JetOrHeliTaxiState(FROM_HANGAR)::onEnter at an airfield.
    pub(super) fn jet_taxi_enter(&mut self) -> i32 {
        let id = self.id;
        if let Some(m) = self.motion.as_deref_mut() {
            m.mover.can_path_through_units = true;
        }
        let j = self.jet();
        j.takeoff = true;
        j.landing = false;
        j.taxi = true;
        self.effects.jet_air_loco = Some(false);
        let Some(info) = self.world.parking_info(id) else {
            return sm::SUCCESS; // no airfield? just skip this step.
        };
        let producer = self.world.producer(id);
        let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) else {
            return sm::FAILURE;
        };
        // Airfield FROM_HANGAR: straight to the parking space.
        let path = Path::preset(c.position, &[info.parking_space]);
        self.effects.ultra_accurate = Some(true);
        m.mover.ignored_obstacle = producer;
        let mut st = std::mem::take(&mut self.ai.jet.as_mut().unwrap().taxi_move);
        let code = m.enter_out_of_the_way(&mut st, c, path);
        self.jet().taxi_move = st;
        code
    }
    /// JetOrHeliTaxiState::update (the base parking behavior never finds a better
    /// space).
    pub(super) fn jet_taxi_update(&mut self) -> i32 {
        if self.world.effectively_dead(self.id) {
            return sm::FAILURE;
        }
        let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) else {
            return sm::FAILURE;
        };
        let mut st = std::mem::take(&mut self.ai.jet.as_mut().unwrap().taxi_move);
        let code = m.update_out_of_the_way(&mut st, c);
        self.jet().taxi_move = st;
        code
    }
    /// JetOrHeliTaxiState::onExit.
    pub(super) fn jet_taxi_exit(&mut self) {
        self.effects.ultra_accurate = Some(false);
        let j = self.jet();
        j.takeoff = false;
        j.landing = false;
        j.taxi = false;
        if let Some(m) = self.motion.as_deref_mut() {
            m.mover.can_path_through_units = false;
            let mut st = std::mem::take(&mut self.ai.jet.as_mut().unwrap().taxi_move);
            m.exit_out_of_the_way(&mut st);
            self.ai.jet.as_mut().unwrap().taxi_move = st;
        }
    }
    /// JetOrHeliParkOrientState::onEnter.
    pub(super) fn jet_orient_enter(&mut self) -> i32 {
        if self.jet().helipad {
            return sm::SUCCESS;
        }
        let j = self.jet();
        j.takeoff = false;
        j.landing = true;
        let producer = self.world.producer(self.id);
        if let Some(m) = self.motion.as_deref_mut() {
            m.mover.ignored_obstacle = producer;
        }
        sm::CONTINUE
    }
    /// JetOrHeliParkOrientState::update: magically placed on the space, then turned
    /// to the space's orientation.
    pub(super) fn jet_orient_update(&mut self) -> i32 {
        if self.world.effectively_dead(self.id) {
            return sm::FAILURE;
        }
        let Some(info) = self.world.parking_info(self.id) else {
            return sm::FAILURE;
        };
        let orientation = self.world.orientation(self.id);
        const THRESH: f32 = 0.001;
        if crate::locomotor::normalize(orientation - info.parking_orientation).abs() <= THRESH {
            return sm::SUCCESS;
        }
        let z = self
            .ctx
            .as_deref()
            .map_or(info.parking_space[2], |c| c.position[2]);
        self.effects.park_at = Some([info.parking_space[0], info.parking_space[1], z]);
        if let Some(m) = self.motion.as_deref_mut() {
            m.set_goal_orientation(info.parking_orientation);
        }
        sm::CONTINUE
    }
    /// JetOrHeliParkOrientState::onExit.
    pub(super) fn jet_orient_exit(&mut self) {
        let j = self.jet();
        j.takeoff = false;
        j.landing = false;
        if let Some(m) = self.motion.as_deref_mut() {
            m.mover.ignored_obstacle = 0;
        }
    }
    /// JetOrHeliReloadAmmoState::onEnter: the longest clip reload, biased by how
    /// empty each clip is.
    pub(super) fn jet_reload_enter(&mut self) -> i32 {
        let now = self.world.now();
        let mut time = 0i32;
        for w in self.world.reload_data(self.id) {
            let mut rt = w.reload_frames as i32;
            if w.clip > 0 {
                let needed = w.clip as i32 - w.remaining as i32;
                rt = (rt * needed) / w.clip as i32;
            }
            time = time.max(rt);
        }
        let time = time.max(1) as u32;
        let j = self.jet();
        j.takeoff = false;
        j.landing = false;
        j.reload_time = time;
        j.reload_done = time + now;
        sm::CONTINUE
    }
    /// JetOrHeliReloadAmmoState::update: refill every clip in proportion.
    pub(super) fn jet_reload_update(&mut self) -> i32 {
        let now = self.world.now();
        let (time, done) = (self.jet().reload_time, self.jet().reload_done);
        let percent = if now >= done {
            1.0
        } else {
            (time - (done - now)) as f32 / time as f32
        };
        let mut all = true;
        for w in self.world.reload_data(self.id) {
            // Weapon::setClipPercentFull (no reduction); a clip-less weapon never
            // reports a full clip.
            let ammo = if w.clip == 0 {
                w.remaining
            } else {
                let a = (w.clip as f32 * percent) as u32;
                if a > w.remaining {
                    self.effects.clip_refill.push((w.slot, a));
                }
                a.max(w.remaining)
            };
            if ammo != w.clip {
                all = false;
            }
        }
        if all { sm::SUCCESS } else { sm::CONTINUE }
    }
    /// JetOrHeliReloadAmmoState::onExit.
    pub(super) fn jet_reload_exit(&mut self) {
        let j = self.jet();
        j.takeoff = false;
        j.landing = false;
    }
}

/// One weapon slot's clip state for the reload state.
#[derive(Debug, Clone, Copy)]
pub struct ReloadData {
    pub slot: usize,
    pub remaining: u32,
    pub clip: u32,
    /// getClipReloadTime with the object's weapon bonus.
    pub reload_frames: u32,
}
