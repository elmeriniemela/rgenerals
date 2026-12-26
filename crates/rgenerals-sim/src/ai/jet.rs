//! JetAIUpdate's jet states (JetAIUpdate.cpp): taxiing from the hangar to the
//! parking space, orienting in it and reloading. Original source copyright
//! Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
//!
//! Explicit boundary: aircraft carriers (flight-deck taxi locations).
use super::{Bound, World};
use crate::motion::MoveState;
use crate::route::Path;
use crate::state_machine as sm;

/// JetAIStateType (distinct from AIStateType).
pub const TAXI_FROM_HANGAR: u32 = 1001;
pub const TAKING_OFF_AWAIT_CLEARANCE: u32 = 1002;
pub const TAXI_TO_TAKEOFF: u32 = 1003;
pub const PAUSE_BEFORE_TAKEOFF: u32 = 1004;
pub const TAKING_OFF: u32 = 1005;
pub const RETURNING_FOR_LANDING: u32 = 1006;
pub const LANDING_AWAIT_CLEARANCE: u32 = 1007;
pub const LANDING: u32 = 1008;
pub const ORIENT_FOR_PARKING_PLACE: u32 = 1009;
pub const RELOAD_AMMO: u32 = 1010;
pub const TAXI_FROM_LANDING: u32 = 1011;
pub const RETURN_TO_DEAD_AIRFIELD: u32 = 1012;
pub const CIRCLING_DEAD_AIRFIELD: u32 = 1013;
/// JetOrHeliCirclingDeadAirfieldState's HOW_OFTEN_TO_CHECK.
const HOW_OFTEN_TO_CHECK: i32 = 30;

/// JetAIUpdate's per-object state used by the ported jet states.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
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
    pub takeoff_pause: u32,
    pub keeps_parking_space: bool,
    /// ALLOW_CIRCLING.
    pub circling: bool,
    /// JetPauseBeforeTakeoffState fields.
    pub pause: Pause,
    /// JetTakeoffOrLandingState: its AIFollowPathState, goal path and limits.
    pub takeoff_follow: crate::motion::Follow,
    pub takeoff_path: Vec<[f32; 3]>,
    pub max_lift: f32,
    /// JetTakeoffOrLandingState::m_landingSoundPlayed.
    #[serde(default)]
    pub landing_sound_played: bool,
    /// JetOrHeliCirclingDeadAirfieldState::m_checkAirfield.
    pub check_airfield: i32,
    /// m_landingPosForHelipadStuff (doLandingCommand).
    pub landing_pos: [f32; 3],
    /// HeliTakeoffOrLandingState::m_path and m_index.
    pub heli_path: [[f32; 3]; 2],
    pub heli_index: usize,
}
#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
pub struct Pause {
    pub when: u32,
    pub when_transfer: u32,
    pub waited_for: u32,
    pub reset_timer: bool,
    pub afterburners: bool,
}
impl Jet {
    pub fn hash_state(&self, crc: &mut rgenerals_compat::checksum::Crc) {
        crc.update(b"jet-v1");
        for v in [self.takeoff, self.landing, self.taxi] {
            crc.update(&[v as u8]);
        }
        crc.update(&self.reload_time.to_le_bytes());
        crc.update(&self.reload_done.to_le_bytes());
        self.taxi_move.hash_state(crc);
        let p = self.pause;
        for v in [p.when, p.when_transfer, p.waited_for] {
            crc.update(&v.to_le_bytes());
        }
        crc.update(&[
            self.circling as u8,
            p.reset_timer as u8,
            p.afterburners as u8,
        ]);
        self.takeoff_follow.hash_state(crc);
        crc.update(&self.max_lift.to_bits().to_le_bytes());
        crc.update(&[self.landing_sound_played as u8]);
        crc.update(&self.check_airfield.to_le_bytes());
        for v in self.heli_path.iter().flatten().chain(&self.landing_pos) {
            crc.update(&v.to_bits().to_le_bytes());
        }
        crc.update(&(self.heli_index as u32).to_le_bytes());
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
            d(TAKING_OFF_AWAIT_CLEARANCE, TAXI_TO_TAKEOFF, super::AI_IDLE),
            d(TAXI_TO_TAKEOFF, PAUSE_BEFORE_TAKEOFF, super::AI_IDLE),
            d(PAUSE_BEFORE_TAKEOFF, TAKING_OFF, super::AI_IDLE),
            d(TAKING_OFF, super::AI_IDLE, super::AI_IDLE),
            d(
                RETURNING_FOR_LANDING,
                LANDING_AWAIT_CLEARANCE,
                RETURN_TO_DEAD_AIRFIELD,
            ),
            d(LANDING_AWAIT_CLEARANCE, LANDING, super::AI_IDLE),
            d(LANDING, TAXI_FROM_LANDING, super::AI_IDLE),
            d(TAXI_FROM_LANDING, ORIENT_FOR_PARKING_PLACE, super::AI_IDLE),
            d(TAXI_FROM_HANGAR, ORIENT_FOR_PARKING_PLACE, super::AI_IDLE),
            d(ORIENT_FOR_PARKING_PLACE, RELOAD_AMMO, super::AI_IDLE),
            d(RELOAD_AMMO, super::AI_IDLE, super::AI_IDLE),
            d(
                RETURN_TO_DEAD_AIRFIELD,
                CIRCLING_DEAD_AIRFIELD,
                RETURN_TO_DEAD_AIRFIELD,
            ),
            d(CIRCLING_DEAD_AIRFIELD, super::AI_IDLE, super::AI_IDLE),
        ]
    } else {
        vec![
            d(
                RETURNING_FOR_LANDING,
                LANDING_AWAIT_CLEARANCE,
                RETURN_TO_DEAD_AIRFIELD,
            ),
            d(TAKING_OFF_AWAIT_CLEARANCE, TAKING_OFF, super::AI_IDLE),
            d(TAKING_OFF, super::AI_IDLE, super::AI_IDLE),
            d(
                LANDING_AWAIT_CLEARANCE,
                ORIENT_FOR_PARKING_PLACE,
                super::AI_IDLE,
            ),
            d(ORIENT_FOR_PARKING_PLACE, LANDING, super::AI_IDLE),
            d(LANDING, RELOAD_AMMO, super::AI_IDLE),
            d(RELOAD_AMMO, super::AI_IDLE, super::AI_IDLE),
            d(
                RETURN_TO_DEAD_AIRFIELD,
                CIRCLING_DEAD_AIRFIELD,
                RETURN_TO_DEAD_AIRFIELD,
            ),
            d(CIRCLING_DEAD_AIRFIELD, super::AI_IDLE, super::AI_IDLE),
            d(TAXI_FROM_HANGAR, super::AI_IDLE, super::AI_IDLE),
        ]
    }
}

impl<W: World> Bound<'_, '_, W> {
    fn jet(&mut self) -> &mut Jet {
        self.ai.jet.as_mut().expect("jet AI")
    }
    /// HeliAIStateMachine (NeedsRunway = No) rather than JetAIStateMachine.
    pub(super) fn heli_machine(&self) -> bool {
        self.ai.jet.as_ref().is_some_and(|j| !j.needs_runway)
    }
    /// JetOrHeliTaxiState(FROM_HANGAR or FROM_PARKING)::onEnter at an airfield.
    pub(super) fn jet_taxi_enter(&mut self, from_parking: bool) -> i32 {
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
        let deck = self.world.on_deck(id);
        let deck_points = if !deck {
            None
        } else if from_parking {
            // A carrier's runway start, unless the space is already at it.
            Some(if info.runway_start == info.runway_prep {
                vec![]
            } else {
                vec![info.runway_start]
            })
        } else if self.world.reassign_parking(id) {
            // Reassigned by FlightDeckBehavior::update: straight to the new space.
            self.effects.clear_reassign = true;
            Some(vec![info.runway_prep])
        } else {
            // The creation bones after the first (where the jet was made), then the
            // space.
            let Some(mut points) = self.world.deck_creation(id) else {
                return sm::FAILURE;
            };
            if !points.is_empty() {
                points.remove(0);
            }
            points.push(info.runway_prep);
            Some(points)
        };
        let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) else {
            return sm::FAILURE;
        };
        let path = if let Some(points) = deck_points {
            Path::preset(c.position, &points)
        } else if from_parking {
            // FROM_PARKING: (the intermediate point,) the runway prep and start.
            let orient = rgenerals_compat::numeric::atan2(
                info.runway_prep[1] - info.parking_space[1],
                info.runway_prep[0] - info.parking_space[0],
            );
            let mut points = vec![];
            if crate::locomotor::normalize(orient - info.parking_orientation).abs()
                > std::f32::consts::PI / 128.0
                && let Some([x, y]) = intersect_infinite_lines(
                    [info.parking_space[0], info.parking_space[1]],
                    info.parking_orientation,
                    [info.runway_prep[0], info.runway_prep[1]],
                    info.parking_orientation + std::f32::consts::PI / 2.0,
                )
            {
                points.push([x, y, (info.parking_space[2] + info.runway_prep[2]) * 0.5]);
            }
            points.push(info.runway_prep);
            points.push(info.runway_start);
            Path::preset(c.position, &points)
        } else {
            // Airfield FROM_HANGAR: straight to the parking space.
            Path::preset(c.position, &[info.parking_space])
        };
        self.effects.ultra_accurate = Some(true);
        m.mover.ignored_obstacle = producer;
        let mut st = std::mem::take(&mut self.ai.jet.as_mut().unwrap().taxi_move);
        let code = m.enter_out_of_the_way(&mut st, c, path);
        self.jet().taxi_move = st;
        code
    }
    /// JetOrHeliTaxiState(TO_PARKING)::onEnter on a normal airfield: runway prep, the
    /// turn point, the parking space. Grounded: no more air locomotion.
    pub(super) fn jet_taxi_to_parking_enter(&mut self) -> i32 {
        let id = self.id;
        if let Some(m) = self.motion.as_deref_mut() {
            m.mover.can_path_through_units = true;
        }
        let j = self.jet();
        j.takeoff = false;
        j.landing = true;
        j.taxi = true;
        // Instantly reload flares.
        self.effects.reload_countermeasures = true;
        self.effects.jet_air_loco = Some(false);
        let Some(info) = self.world.parking_info(id) else {
            return sm::SUCCESS;
        };
        let producer = self.world.producer(id);
        let taxi = self.world.locomotor_set(id, true);
        let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) else {
            return sm::FAILURE;
        };
        if let Some(set) = taxi {
            m.set_locomotor(
                set.surfaces,
                set.downhill_only,
                set.close_enough,
                set.max_speed,
                set.works_when_dead,
            );
        }
        let points = if self.world.on_deck(id) {
            // A carrier: its taxi bones, then the best space forward so the jet
            // does not stop at its first assignment.
            let mut points = self.world.deck_taxi(id).unwrap_or_default();
            if let Some((pos, promoted)) = self.world.deck_best_parking(id) {
                self.effects.deck_promote = promoted;
                points.push(pos);
            }
            points
        } else {
            let orient = rgenerals_compat::numeric::atan2(
                info.runway_prep[1] - info.parking_space[1],
                info.runway_prep[0] - info.parking_space[0],
            );
            let mut points = vec![info.runway_prep];
            if crate::locomotor::normalize(orient - info.parking_orientation).abs()
                > std::f32::consts::PI / 128.0
                && let Some([x, y]) = intersect_infinite_lines(
                    [info.parking_space[0], info.parking_space[1]],
                    info.parking_orientation,
                    [info.runway_prep[0], info.runway_prep[1]],
                    info.parking_orientation + std::f32::consts::PI / 2.0,
                )
            {
                points.push([x, y, (info.parking_space[2] + info.runway_prep[2]) * 0.5]);
            }
            points.push(info.parking_space);
            points
        };
        let path = Path::preset(c.position, &points);
        self.effects.ultra_accurate = Some(true);
        m.mover.ignored_obstacle = producer;
        let mut st = std::mem::take(&mut self.ai.jet.as_mut().unwrap().taxi_move);
        let code = m.enter_out_of_the_way(&mut st, c, path);
        self.jet().taxi_move = st;
        code
    }
    /// JetOrHeliReturnForLandingState::onEnter: fly to the space's runway approach.
    /// A helipad aircraft flies to its landing spot near the airfield.
    pub(super) fn jet_return_enter(&mut self) -> i32 {
        let goal = if self.jet().helipad {
            if self.world.parking_approach_height(self.id).is_none() {
                return sm::FAILURE;
            }
            self.jet().landing_pos
        } else {
            let Some(info) = self.world.parking_info(self.id) else {
                return sm::FAILURE;
            };
            if self.jet().needs_runway {
                info.runway_approach
            } else {
                info.parking_space
            }
        };
        let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) else {
            return sm::FAILURE;
        };
        let mut st = std::mem::take(&mut self.ai.jet.as_mut().unwrap().taxi_move);
        // setAdjustsDestination(false): precision is necessary.
        let code = m.enter_move_with(&mut st, c, goal, false);
        self.jet().taxi_move = st;
        code
    }
    pub(super) fn jet_return_update(&mut self) -> i32 {
        if self.world.effectively_dead(self.id) {
            return sm::FAILURE;
        }
        let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) else {
            return sm::FAILURE;
        };
        let mut st = std::mem::take(&mut self.ai.jet.as_mut().unwrap().taxi_move);
        let code = m.update_move_to(&mut st, c);
        self.jet().taxi_move = st;
        code
    }
    /// JetOrHeliReturningToDeadAirfieldState::onEnter: fly (adjusting the destination)
    /// to where the airfield was when the jet first updated.
    pub(super) fn jet_dead_airfield_return_enter(&mut self) -> i32 {
        let goal = self.world.producer_location(self.id);
        let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) else {
            return sm::FAILURE;
        };
        let mut st = std::mem::take(&mut self.ai.jet.as_mut().unwrap().taxi_move);
        let code = m.enter_move_with(&mut st, c, goal, true);
        self.jet().taxi_move = st;
        code
    }
    /// JetOrHeliCirclingDeadAirfieldState::onEnter: a placed jet without an airfield
    /// that only came back from idling goes idle; otherwise it circles where it is.
    pub(super) fn jet_circling_enter(&mut self) -> i32 {
        if !self.world.out_of_special_reload_ammo(self.id) && self.world.producer(self.id) == 0 {
            return sm::FAILURE;
        }
        if let Some(m) = self.motion.as_deref_mut() {
            m.set_goal_none();
        }
        self.jet().check_airfield = HOW_OFTEN_TO_CHECK;
        // The "low fuel" voice whenever the craft circles above the airfield.
        self.effects
            .sounds
            .push(crate::objects::SoundSource::PerUnit("VoiceLowFuel"));
        sm::CONTINUE
    }
    /// JetOrHeliCirclingDeadAirfieldState::update: out-of-ammo damage every frame and a
    /// search for a new airfield every second.
    pub(super) fn jet_circling_update(&mut self) -> i32 {
        if let Some(m) = self.motion.as_deref_mut() {
            m.set_goal_none();
        }
        self.effects.out_of_ammo_damage = true;
        let j = self.jet();
        j.check_airfield -= 1;
        if j.check_airfield <= 0 {
            j.check_airfield = HOW_OFTEN_TO_CHECK;
            if self.world.suitable_airfield(self.id) {
                self.effects.rehome = true;
                return sm::SUCCESS;
            }
        }
        sm::CONTINUE
    }
    /// JetAwaitingRunwayState(landing): circle until the runway is free.
    pub(super) fn jet_await_landing_enter(&mut self) -> i32 {
        let j = self.jet();
        j.takeoff = false;
        j.landing = true;
        j.circling = true;
        sm::CONTINUE
    }
    pub(super) fn jet_await_landing_update(&mut self) -> i32 {
        if self.world.effectively_dead(self.id) {
            return sm::FAILURE;
        }
        if self.world.parking_info(self.id).is_none() {
            return sm::SUCCESS; // no producer? just skip this step.
        }
        let granted = self.world.runway_available(self.id, true);
        self.effects.reserve_runway = Some(true);
        if granted {
            return sm::SUCCESS;
        }
        if let Some(m) = self.motion.as_deref_mut() {
            m.set_goal_none();
        }
        sm::CONTINUE
    }
    /// JetTakeoffOrLandingState(landing)::onEnter: approach, runway end, runway start,
    /// at minimum speed with full lift.
    pub(super) fn jet_landing_enter(&mut self) -> i32 {
        if self.world.effectively_dead(self.id) {
            return sm::FAILURE;
        }
        let j = self.jet();
        j.takeoff = false;
        j.landing = true;
        j.landing_sound_played = false;
        self.effects.jet_air_loco = Some(true);
        let Some(set) = self.world.locomotor_set(self.id, false) else {
            return sm::FAILURE;
        };
        if let Some(m) = self.motion.as_deref_mut() {
            m.set_locomotor(
                set.surfaces,
                set.downhill_only,
                set.close_enough,
                set.min_speed,
                set.works_when_dead,
            );
        }
        // setMaxSpeed(getMinSpeed()): the jet slows to MinSpeed for the landing.
        self.effects.loco_max_speed = Some(set.min_speed);
        self.effects.loco_max_lift = Some(crate::locomotor::BIGNUM);
        self.effects.ultra_accurate = Some(true);
        let producer = self.world.producer(self.id);
        if let Some(m) = self.motion.as_deref_mut() {
            m.mover.ignored_obstacle = producer;
        }
        let Some(info) = self.world.parking_info(self.id) else {
            return sm::SUCCESS;
        };
        // A carrier lands on its separate strip; an airfield's landing strip is its
        // runway in reverse.
        let path = vec![
            info.runway_approach,
            info.runway_landing_start,
            info.runway_landing_end,
        ];
        let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) else {
            return sm::FAILURE;
        };
        let j = self.ai.jet.as_mut().unwrap();
        j.takeoff_path = path.clone();
        j.takeoff_follow.enter_with(m, c, &path, false, false)
    }
    pub(super) fn jet_landing_update(&mut self) -> i32 {
        if self.world.effectively_dead(self.id) {
            return sm::FAILURE;
        }
        self.effects.loco_max_lift = Some(crate::locomotor::BIGNUM);
        // The wheels screech once the jet is within 0.25 of the ground (or deck).
        if !self.jet().landing_sound_played && self.world.touched_down(self.id) {
            self.jet().landing_sound_played = true;
            self.effects
                .sounds
                .push(crate::objects::SoundSource::Misc("AircraftWheelScreech"));
        }
        let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) else {
            return sm::FAILURE;
        };
        let j = self.ai.jet.as_mut().unwrap();
        let path = j.takeoff_path.clone();
        let mut goal = [0.0; 3];
        j.takeoff_follow.update(m, c, &path, &mut goal)
    }
    /// JetTakeoffOrLandingState(landing)::onExit: the space stays, the runway goes.
    pub(super) fn jet_landing_exit(&mut self) {
        self.effects.jet_afterburner = Some(false);
        if let Some(m) = self.motion.as_deref_mut() {
            self.ai.jet.as_mut().unwrap().takeoff_follow.exit(m);
            m.mover.ignored_obstacle = 0;
        }
        let j = self.jet();
        j.takeoff = false;
        j.landing = false;
        self.effects.ultra_accurate = Some(false);
        self.effects.release_runway = true;
    }
    /// JetOrHeliTaxiState::update (the base parking behavior never finds a better
    /// space).
    pub(super) fn jet_taxi_update(&mut self, to_parking: bool) -> i32 {
        if self.world.effectively_dead(self.id) {
            return sm::FAILURE;
        }
        // TO_PARKING and FROM_HANGAR keep moving up to a better deck space.
        let best = if to_parking {
            self.world.deck_best_parking(self.id)
        } else {
            None
        };
        let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) else {
            return sm::FAILURE;
        };
        if let Some((pos, true)) = best {
            self.effects.deck_promote = true;
            m.append_goal(pos);
        }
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
        // A carrier space parks at its prep bone.
        let at = if self.world.on_deck(self.id) {
            info.runway_prep
        } else {
            info.parking_space
        };
        self.effects.park_at = Some([at[0], at[1], z]);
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
    /// JetAwaitingRunwayState(takeoff)::onEnter.
    pub(super) fn jet_await_runway_enter(&mut self) -> i32 {
        let j = self.jet();
        j.takeoff = true;
        j.landing = false;
        j.circling = true;
        sm::CONTINUE
    }
    /// JetAwaitingRunwayState::update: reserve the space's runway (or queue for it).
    pub(super) fn jet_await_runway_update(&mut self) -> i32 {
        if self.world.effectively_dead(self.id) {
            return sm::FAILURE;
        }
        if self.world.parking_info(self.id).is_none() {
            return sm::SUCCESS; // no producer? just skip this step.
        }
        let granted = self.world.runway_available(self.id, false);
        self.effects.reserve_runway = Some(false);
        if granted {
            return sm::SUCCESS;
        }
        // A carrier's takeoff waits for the front of its queue: move up whenever a
        // better space frees.
        if self.world.on_deck(self.id)
            && let Some((_, true)) = self.world.deck_best_parking(self.id)
        {
            self.effects.deck_promote = true;
            self.jet().taxi = true;
            self.effects.jet_air_loco = Some(false);
            if let Some(set) = self.world.locomotor_set(self.id, true)
                && let Some(m) = self.motion.as_deref_mut()
            {
                m.set_locomotor(
                    set.surfaces,
                    set.downhill_only,
                    set.close_enough,
                    set.max_speed,
                    set.works_when_dead,
                );
            }
            self.effects.ultra_accurate = Some(true);
        }
        // can't get a runway? gotta wait.
        if let Some(m) = self.motion.as_deref_mut() {
            m.set_goal_none();
        }
        sm::CONTINUE
    }
    /// JetAwaitingRunwayState::onExit.
    pub(super) fn jet_await_runway_exit(&mut self) {
        let j = self.jet();
        j.takeoff = false;
        j.landing = false;
        j.circling = false;
    }
    /// JetPauseBeforeTakeoffState::onEnter (an AIFaceState toward the runway end).
    pub(super) fn jet_pause_enter(&mut self) -> i32 {
        let j = self.jet();
        j.takeoff = true;
        j.landing = false;
        j.pause = Pause::default();
        let Some(info) = self.world.parking_info(self.id) else {
            return sm::SUCCESS; // no airfield? just skip this step.
        };
        self.ai.goal_position = info.runway_end;
        sm::CONTINUE
    }
    /// AIFaceState::update toward the machine goal position.
    fn face_update(&mut self) -> i32 {
        let goal = self.ai.goal_position;
        let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref()) else {
            return sm::FAILURE;
        };
        let orientation = self.world.orientation(self.id);
        let (dx, dy) = (goal[0] - c.position[0], goal[1] - c.position[1]);
        let rel = crate::objects::relative_angle(dx, dy, orientation);
        if rel.abs() < 0.035 {
            return sm::SUCCESS;
        }
        // Every ported taxiing locomotor turns in place.
        m.set_goal_orientation(orientation + rel);
        sm::CONTINUE
    }
    /// JetPauseBeforeTakeoffState::update: face the runway, wait for any jet still
    /// taxiing to takeoff, then hold for TakeoffPause with afterburners lit.
    pub(super) fn jet_pause_update(&mut self) -> i32 {
        if self.world.effectively_dead(self.id) {
            return sm::FAILURE;
        }
        let status = self.face_update();
        let now = self.world.now();
        if let Some(waiter) = self.world.runway_takeoff_waiter(self.id) {
            let p = &mut self.jet().pause;
            if p.waited_for == 0 {
                p.waited_for = waiter;
            }
            return sm::CONTINUE;
        }
        let id = self.id;
        let j = self.jet();
        if !j.pause.reset_timer {
            j.pause.when = now + j.takeoff_pause;
            if j.pause.waited_for == 0 {
                j.pause.waited_for = id;
                j.pause.when_transfer = now + 1;
            } else {
                j.pause.when_transfer = now + 2; // "2 seems odd, but is correct"
            }
            j.pause.reset_timer = true;
        }
        let afterburners = !j.pause.afterburners;
        j.pause.afterburners = true;
        let (when, transfer) = (j.pause.when, j.pause.when_transfer);
        if afterburners {
            self.effects.jet_afterburner = Some(true);
        }
        if now >= transfer {
            self.effects.transfer_runway = true;
        }
        if now >= when { status } else { sm::CONTINUE }
    }
    /// JetPauseBeforeTakeoffState::onExit.
    pub(super) fn jet_pause_exit(&mut self) {
        let j = self.jet();
        j.takeoff = false;
        j.landing = false;
    }
    /// JetTakeoffOrLandingState(takeoff)::onEnter: the normal (WINGS) set without
    /// lift, then the runway end and exit as an AIFollowPathState.
    pub(super) fn jet_takeoff_enter(&mut self) -> i32 {
        if self.world.effectively_dead(self.id) {
            return sm::FAILURE;
        }
        let j = self.jet();
        j.takeoff = true;
        j.landing = false;
        self.effects.jet_air_loco = Some(true);
        let Some(set) = self.world.locomotor_set(self.id, false) else {
            return sm::FAILURE;
        };
        if let Some(m) = self.motion.as_deref_mut() {
            m.set_locomotor(
                set.surfaces,
                set.downhill_only,
                set.close_enough,
                set.max_speed,
                set.works_when_dead,
            );
        }
        self.jet().max_lift = set.lift;
        self.effects.loco_max_lift = Some(0.0);
        self.effects.ultra_accurate = Some(true);
        let producer = self.world.producer(self.id);
        if let Some(m) = self.motion.as_deref_mut() {
            m.mover.ignored_obstacle = producer;
        }
        let Some(info) = self.world.parking_info(self.id) else {
            return sm::SUCCESS; // no airfield? just skip this step
        };
        let mut end = info.runway_end;
        end[2] = info.runway_approach[2];
        let path = vec![end, info.runway_exit];
        let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) else {
            return sm::FAILURE;
        };
        let j = self.ai.jet.as_mut().unwrap();
        j.takeoff_path = path.clone();
        j.takeoff_follow.enter_with(m, c, &path, false, false)
    }
    /// JetTakeoffOrLandingState(takeoff)::update: lift grows with the squared
    /// fraction of the runway covered.
    pub(super) fn jet_takeoff_update(&mut self) -> i32 {
        if self.world.effectively_dead(self.id) {
            return sm::FAILURE;
        }
        self.effects.transfer_runway = true;
        if let Some(info) = self.world.parking_info(self.id)
            && let Some(c) = self.ctx.as_deref()
        {
            let v = [
                info.runway_end[0] - c.position[0],
                info.runway_end[1] - c.position[1],
                info.runway_end[2] - c.position[2],
            ];
            let dist = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            let mut ratio = 1.0 - dist / info.runway_takeoff_dist;
            ratio *= ratio;
            let ratio = ratio.clamp(0.0, 1.0);
            self.effects.loco_max_lift = Some(self.jet().max_lift * ratio);
        }
        let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) else {
            return sm::FAILURE;
        };
        let j = self.ai.jet.as_mut().unwrap();
        let path = j.takeoff_path.clone();
        let mut goal = [0.0; 3];
        j.takeoff_follow.update(m, c, &path, &mut goal)
    }
    /// JetTakeoffOrLandingState(takeoff)::onExit.
    pub(super) fn jet_takeoff_exit(&mut self) {
        self.effects.jet_afterburner = Some(false);
        let dead = self.world.effectively_dead(self.id);
        if let Some(m) = self.motion.as_deref_mut() {
            self.ai.jet.as_mut().unwrap().takeoff_follow.exit(m);
            m.mover.ignored_obstacle = 0;
        }
        let j = self.jet();
        j.takeoff = false;
        j.landing = false;
        let keeps = j.keeps_parking_space;
        self.effects.ultra_accurate = Some(false);
        if !dead {
            self.effects.loco_max_lift = Some(crate::locomotor::BIGNUM);
        }
        if !keeps {
            self.effects.release_space = true;
        }
        self.effects.release_runway = true;
    }
    /// HeliTakeoffOrLandingState::onEnter: the normal set with precise height, then a
    /// two-point path between the spot and the airfield's approach height above it.
    pub(super) fn heli_takeoff_or_landing_enter(&mut self, landing: bool) -> i32 {
        let j = self.jet();
        j.takeoff = !landing;
        j.landing = landing;
        self.effects.jet_air_loco = Some(true);
        self.effects.ultra_accurate = Some(true);
        let producer = self.world.producer(self.id);
        if let Some(m) = self.motion.as_deref_mut() {
            m.mover.ignored_obstacle = producer;
        }
        let Some(height) = self.world.parking_approach_height(self.id) else {
            return sm::SUCCESS; // no airfield? just skip this step
        };
        let Some(here) = self.ctx.as_deref().map(|c| c.position) else {
            return sm::FAILURE;
        };
        let parking = if self.jet().helipad {
            if landing {
                self.jet().landing_pos
            } else {
                here
            }
        } else {
            // Not stock: a runway-less aircraft without the helipad kind uses its space.
            let Some(info) = self.world.parking_info(self.id) else {
                return sm::FAILURE;
            };
            info.parking_space
        };
        let mut approach = parking;
        approach[2] += height;
        let j = self.jet();
        j.heli_path = if landing {
            [approach, parking]
        } else {
            [parking, approach]
        };
        j.heli_index = 0;
        sm::CONTINUE
    }
    /// HeliTakeoffOrLandingState::update: steer explicitly to each point in turn,
    /// within 3 units in 3D.
    pub(super) fn heli_takeoff_or_landing_update(&mut self) -> i32 {
        if self.world.effectively_dead(self.id) {
            return sm::FAILURE;
        }
        let j = self.jet();
        let goal = j.heli_path[j.heli_index.min(1)];
        if let Some(m) = self.motion.as_deref_mut() {
            m.set_goal_position_explicit(goal);
        }
        let Some(here) = self.ctx.as_deref().map(|c| c.position) else {
            return sm::FAILURE;
        };
        let d = [here[0] - goal[0], here[1] - goal[1], here[2] - goal[2]];
        const THRESH: f32 = 3.0;
        let j = self.jet();
        if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= THRESH * THRESH {
            j.heli_index += 1;
        }
        if j.heli_index >= 2 {
            sm::SUCCESS
        } else {
            sm::CONTINUE
        }
    }
    /// HeliTakeoffOrLandingState::onExit: landed, the taxiing set without air
    /// locomotion; taken off, the space goes unless it is kept.
    pub(super) fn heli_takeoff_or_landing_exit(&mut self, landing: bool) {
        let dead = self.world.effectively_dead(self.id);
        let j = self.jet();
        let keeps = j.keeps_parking_space;
        j.takeoff = false;
        j.landing = false;
        self.effects.ultra_accurate = Some(false);
        if !dead {
            self.effects.loco_max_lift = Some(crate::locomotor::BIGNUM);
        }
        if let Some(m) = self.motion.as_deref_mut() {
            m.mover.ignored_obstacle = 0;
        }
        if landing {
            self.effects.jet_air_loco = Some(false);
        } else if !keeps {
            self.effects.release_space = true;
        }
    }
    /// JetOrHeliReloadAmmoState::onExit.
    pub(super) fn jet_reload_exit(&mut self) {
        let j = self.jet();
        j.takeoff = false;
        j.landing = false;
    }
}

/// `intersectInfiniteLine2D`: lines through `a` along `ao` and `c` along `co`.
fn intersect_infinite_lines(a: [f32; 2], ao: f32, c: [f32; 2], co: f32) -> Option<[f32; 2]> {
    let (bx, by) = (
        a[0] + rgenerals_compat::numeric::cos(ao),
        a[1] + rgenerals_compat::numeric::sin(ao),
    );
    let (dx, dy) = (
        c[0] + rgenerals_compat::numeric::cos(co),
        c[1] + rgenerals_compat::numeric::sin(co),
    );
    let denom = (bx - a[0]) * (dy - c[1]) - (by - a[1]) * (dx - c[0]);
    if denom == 0.0 {
        return None;
    }
    let r = ((a[1] - c[1]) * (dx - c[0]) - (a[0] - c[0]) * (dy - c[1])) / denom;
    Some([a[0] + r * (bx - a[0]), a[1] + r * (by - a[1])])
}

/// One locomotor set's movement inputs (`chooseLocomotorSet`).
#[derive(Debug, Clone, Copy)]
pub struct LocoSet {
    pub surfaces: u32,
    pub downhill_only: bool,
    pub close_enough: f32,
    pub max_speed: f32,
    /// Locomotor MinSpeed (wings).
    pub min_speed: f32,
    pub works_when_dead: bool,
    /// getMaxLift of a fresh locomotor.
    pub lift: f32,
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
