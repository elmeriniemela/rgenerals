//! AIDockState and its AIDockMachine (AIDock.cpp): approach a reserved waiting spot,
//! wait for clearance, enter, dock, process the supply action, exit. Original source
//! copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
//!
//! RepairDockUpdate also docks through it, then sends the docker to its rally point.
//!
//! Explicit boundaries: the machine lock (it only blocks external commands) and model
//! conditions.
use super::{Bound, Effects, World};
use crate::geometry::boundary_distance;
use crate::motion::{self, Motion, MoveState};
use crate::state_machine::{self as sm, Bindings, Definition, Machine, Transition};
use crate::supply::{DockKind, FindOptions, Truck};
use rgenerals_compat::random::Random;

const APPROACH: u32 = 0;
const WAIT_FOR_CLEARANCE: u32 = 1;
const ADVANCE_POSITION: u32 = 2;
const MOVE_TO_ENTRY: u32 = 3;
const MOVE_TO_DOCK: u32 = 4;
const PROCESS_DOCK: u32 = 5;
const MOVE_TO_EXIT: u32 = 6;
const MOVE_TO_RALLY: u32 = 7;
const ABLE_TO_ADVANCE: u32 = 0;
const LOGICFRAMES_PER_SECOND: u32 = 30;
/// PATHFIND_CELL_SIZE_F.
const CELL: f32 = 10.0;

/// The per-state fields of one AIDockMachine.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Data {
    approach_position: i32,
    approach: MoveState,
    advance: MoveState,
    entry: MoveState,
    dock: MoveState,
    exit: MoveState,
    rally: MoveState,
    enter_frame: u32,
    next_action_frame: u32,
    /// AIDockProcessDockState's cached `m_droneID`.
    #[serde(default)]
    drone: Option<u32>,
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Run {
    machine: Machine,
    data: Data,
}
impl Run {
    fn new() -> Self {
        let state = |id, success, failure| Definition {
            id,
            success,
            failure,
            transitions: vec![],
        };
        let mut wait = state(WAIT_FOR_CLEARANCE, MOVE_TO_ENTRY, sm::EXIT_FAILURE);
        wait.transitions.push(Transition {
            condition: ABLE_TO_ADVANCE,
            destination: ADVANCE_POSITION,
        });
        Self {
            machine: Machine::new(vec![
                state(APPROACH, WAIT_FOR_CLEARANCE, sm::EXIT_FAILURE),
                wait,
                state(ADVANCE_POSITION, WAIT_FOR_CLEARANCE, sm::EXIT_FAILURE),
                state(MOVE_TO_ENTRY, MOVE_TO_DOCK, MOVE_TO_EXIT),
                state(MOVE_TO_DOCK, PROCESS_DOCK, MOVE_TO_EXIT),
                state(PROCESS_DOCK, MOVE_TO_EXIT, MOVE_TO_EXIT),
                state(MOVE_TO_EXIT, MOVE_TO_RALLY, sm::EXIT_FAILURE),
                state(MOVE_TO_RALLY, sm::EXIT_SUCCESS, sm::EXIT_FAILURE),
            ])
            .unwrap(),
            data: Data {
                approach_position: -1,
                approach: MoveState::default(),
                advance: MoveState::default(),
                entry: MoveState::default(),
                dock: MoveState::default(),
                exit: MoveState::default(),
                rally: MoveState::default(),
                enter_frame: 0,
                next_action_frame: 0,
                drone: None,
            },
        }
    }
    pub(super) fn hash_state(&self, crc: &mut rgenerals_compat::checksum::Crc) {
        let s = self.machine.snapshot();
        for v in [
            s.current.unwrap_or(u32::MAX),
            s.sleep_till,
            self.data.approach_position as u32,
            self.data.enter_frame,
            self.data.next_action_frame,
        ] {
            crc.update(&v.to_le_bytes());
        }
        for m in [
            &self.data.approach,
            &self.data.advance,
            &self.data.entry,
            &self.data.dock,
            &self.data.exit,
            &self.data.rally,
        ] {
            m.hash_state(crc);
        }
    }
}

struct DockBound<'a, 'c, W: World> {
    data: &'a mut Data,
    /// None for a docker without SupplyTruckAIUpdate (a vehicle at a repair dock).
    truck: Option<&'a mut Truck>,
    world: &'a W,
    id: u32,
    goal: u32,
    now: u32,
    rng: &'a mut Random,
    motion: &'a mut Motion,
    ctx: &'a mut motion::Ctx<'c>,
    effects: &'a mut Effects,
}
impl<W: World> DockBound<'_, '_, W> {
    /// Run `f` on the goal's dock module; None when the goal is gone or not a dock.
    fn with_dock<R>(&self, f: impl FnOnce(&mut crate::supply::Dock) -> R) -> Option<R> {
        let mut hub = self.world.hub()?;
        hub.docks.get_mut(&self.goal).map(f)
    }
    /// DockUpdate::cancelDock for this docker.
    fn cancel(&self) {
        if let Some(mut hub) = self.world.hub() {
            hub.cancel(self.goal, self.id);
        }
    }
    /// Advance the dock's and docker's DOCKING_* conditions.
    fn stage(&self, stage: crate::supply::DockStage) {
        if let Some(mut hub) = self.world.hub() {
            hub.stage(self.goal, self.id, stage);
        }
    }
    fn compute_approach_position(&mut self, index: usize) -> [f32; 3] {
        let origin = self
            .with_dock(|d| d.approach_origin(index, self.ctx.position))
            .unwrap();
        let options = FindOptions {
            min_radius: 0.0,
            max_radius: 100.0,
            // Flyers can approach right over the dock.
            ignore: if self.motion.mover.airborne {
                self.goal
            } else {
                0
            },
            source_to_path: self.id,
            max_z_delta: 1e10,
            ally_units_of: 0,
            clear_cells_only: false,
        };
        self.world
            .find_position_around(origin, &options, self.rng, self.ctx)
            .unwrap_or(origin)
    }
    /// The checks every move-to state's onEnter starts with: a live, open dock.
    fn open_dock(&mut self) -> bool {
        match self.with_dock(|d| d.is_open()) {
            None => false,
            Some(true) => true,
            Some(false) => {
                self.cancel();
                false
            }
        }
    }
    fn passthrough(&self) -> bool {
        self.with_dock(|d| d.spec.passthrough).unwrap_or(false)
    }
    /// setNextDockActionFrame: a supply truck's delay, else action right away.
    fn action_delay(&self) -> u32 {
        let Some(truck) = self.truck.as_deref() else {
            return 0;
        };
        self.with_dock(|d| match d.spec.kind {
            DockKind::Warehouse => truck.spec.warehouse_delay,
            DockKind::Center => truck.spec.center_delay,
            DockKind::Repair | DockKind::Railed => 0,
        })
        .unwrap_or(0)
    }
    /// SupplyWarehouseDockUpdate::action / SupplyCenterDockUpdate::action /
    /// RepairDockUpdate::action. Returns whether the dock wants another action.
    fn action(&mut self) -> bool {
        let Some(kind) = self.with_dock(|d| d.spec.kind) else {
            return false;
        };
        if kind == DockKind::Repair {
            return self.repair();
        }
        if kind == DockKind::Railed {
            let (id, at) = (self.id, self.ctx.position);
            if let Some(Some(angle)) = self.with_dock(|d| d.railed_action(id, at)) {
                self.effects.railed_docking = Some((self.goal, id, angle));
            }
            return true;
        }
        let Some(truck) = self.truck.as_deref_mut() else {
            return false;
        };
        match kind {
            DockKind::Repair | DockKind::Railed => unreachable!(),
            DockKind::Center => {
                let box_value = self.world.hub().map_or(0, |h| h.box_value);
                let mut value = 0;
                while truck.lose_one_box() {
                    value += box_value;
                }
                // Money boost from upgrades (getUpgradedSupplyBoost).
                let spec = truck.spec;
                if spec
                    .boost_upgrade
                    .is_some_and(|u| self.world.upgrade_complete(self.id, u.name()))
                {
                    value += spec.boost as u32;
                }
                if value > 0 {
                    // getObject()->getControllingPlayer(): the center's player now,
                    // which a transfer of its owner's assets changes.
                    let owner = self
                        .world
                        .player(self.goal)
                        .or_else(|| self.with_dock(|d| d.owner))
                        .unwrap();
                    self.effects.deposits.push((owner, value));
                    self.effects
                        .cash
                        .push((self.goal, self.ctx.position, owner, value));
                    if let Some(frames) = self.with_dock(|d| d.spec.grant_stealth) {
                        self.effects
                            .stealth_grants
                            .push((self.goal, self.id, frames));
                    }
                }
                false
            }
            DockKind::Warehouse => {
                if self.with_dock(|d| d.boxes) == Some(0) {
                    return false;
                }
                // The docker must be within one bounding diameter of the dock.
                let docker = self.ctx.position;
                let facts = self.world.facts(self.id);
                let radius = facts.map_or(0.0, |f| f.bounding_radius);
                let (position, dock_radius) = self
                    .with_dock(|d| (d.position, d.spec.bounding_radius))
                    .unwrap();
                let close_enough = (radius * 2.0) * (radius * 2.0);
                let (distance_squared, _) =
                    boundary_distance(docker, position, radius, dock_radius);
                if distance_squared > close_enough {
                    // Make it twitch a little.
                    let range = (0.4 * CELL) as i32;
                    let mut p = docker;
                    p[0] += self.rng.int(-range, range) as f32;
                    p[1] += self.rng.int(-range, range) as f32;
                    self.ctx.set_position = Some(p);
                    return false;
                }
                self.with_dock(|d| d.boxes -= 1);
                let remaining = self.with_dock(|d| d.boxes).unwrap_or(0);
                if self.truck.as_deref_mut().unwrap().gain_one_box() {
                    if remaining == 0 {
                        self.depleted_voice();
                    }
                    let destroy = self
                        .with_dock(|d| d.boxes == 0 && d.spec.delete_when_empty)
                        .unwrap();
                    if destroy {
                        self.effects.destroy.push(self.goal);
                        return false;
                    }
                    true
                } else {
                    // Take it back, since there was no one to gain the box.
                    self.with_dock(|d| d.boxes += 1);
                    false
                }
            }
        }
    }
    /// gainOneBox's last box: SuppliesDepletedVoice unless the best other warehouse
    /// is within a quarter of the scan distance.
    fn depleted_voice(&mut self) {
        let truck = self.truck.as_deref().unwrap().clone();
        let position = self.ctx.position;
        let best = super::truck::find_best(
            self.world,
            &truck,
            self.id,
            position,
            crate::supply::DockKind::Warehouse,
        );
        let scan = truck.spec.scan_distance
            * if self.world.computer_controlled(self.id) {
                2.0
            } else {
                1.0
            };
        let far = best.and_then(|b| self.world.facts(b)).is_none_or(|f| {
            let d: f32 = (0..3).map(|i| (position[i] - f.position[i]).powi(2)).sum();
            d.sqrt() > scan / 4.0
        });
        if far {
            let source = crate::objects::SoundSource::Module {
                module: "SupplyTruckAIUpdate|ChinookAIUpdate|WorkerAIUpdate",
                field: "SuppliesDepletedVoice",
                require: "SuppliesDepletedVoice",
            };
            self.effects.sounds.push(source);
        }
    }
    /// RepairDockUpdate::action: the rate is fixed by the first docker after the last
    /// completed repair (`m_lastRepair`), so a docker that left early leaves its rate
    /// to the next one. A docked drone is healed fully each action.
    fn repair(&mut self) -> bool {
        let Some(docker) = self.world.facts(self.id) else {
            return false;
        };
        let id = self.id;
        let rate = self
            .with_dock(|d| {
                if d.last_repair == crate::supply::NONE {
                    d.last_repair = id;
                    d.heal_per_frame =
                        (docker.max_health - docker.health) / d.spec.full_heal_frames;
                }
                if docker.health >= docker.max_health {
                    d.last_repair = crate::supply::NONE;
                    return None;
                }
                Some(d.heal_per_frame)
            })
            .flatten();
        let Some(rate) = rate else {
            return false;
        };
        self.effects.heals.push((id, rate, self.goal));
        // findMyDrone: the cached drone while it exists (whoever owns it now), else the
        // owner's drone, cached.
        let cached = self.data.drone.filter(|&d| self.world.facts(d).is_some());
        let drone = cached.or_else(|| self.world.my_drone(id));
        self.data.drone = drone.or(self.data.drone);
        if let Some(drone) = drone
            && let Some(f) = self.world.facts(drone)
        {
            self.effects.heals.push((drone, f.max_health, self.goal));
        }
        true
    }
    fn move_state(&mut self, state: u32) -> &mut MoveState {
        match state {
            APPROACH => &mut self.data.approach,
            ADVANCE_POSITION => &mut self.data.advance,
            MOVE_TO_ENTRY => &mut self.data.entry,
            MOVE_TO_DOCK => &mut self.data.dock,
            MOVE_TO_RALLY => &mut self.data.rally,
            _ => &mut self.data.exit,
        }
    }
    fn enter_move(&mut self, state: u32, goal: [f32; 3], adjusts: bool) -> i32 {
        let mut st = std::mem::take(self.move_state(state));
        let status = self
            .motion
            .enter_move_with(&mut st, self.ctx, goal, adjusts);
        *self.move_state(state) = st;
        status
    }
}

impl<W: World> Bindings for DockBound<'_, '_, W> {
    fn enter(&mut self, state: u32) -> i32 {
        match state {
            APPROACH => {
                if !self.open_dock() {
                    return sm::FAILURE;
                }
                let Some(Some(index)) = self.with_dock(|d| d.reserve(self.id)) else {
                    return sm::FAILURE; // dock is full
                };
                self.data.approach_position = index as i32;
                let position = self.compute_approach_position(index);
                self.motion.mover.ignored_obstacle = 0;
                self.enter_move(APPROACH, position, true)
            }
            WAIT_FOR_CLEARANCE => {
                self.data.enter_frame = self.now;
                sm::CONTINUE
            }
            ADVANCE_POSITION => {
                if !self.open_dock() {
                    return sm::FAILURE;
                }
                let index = self.data.approach_position;
                let Some(Some(previous)) = self.with_dock(|d| d.advance(self.id, index)) else {
                    return sm::FAILURE;
                };
                self.data.approach_position = previous as i32;
                let position = self.compute_approach_position(previous);
                self.motion.mover.ignored_obstacle = 0;
                self.enter_move(ADVANCE_POSITION, position, true)
            }
            MOVE_TO_ENTRY => {
                if !self.open_dock() {
                    return sm::FAILURE;
                }
                if self.passthrough() {
                    self.motion.mover.ignored_obstacle = self.goal;
                }
                let airborne = self.motion.mover.airborne;
                let docker = self.ctx.position;
                let position = self
                    .with_dock(|d| d.enter_position(docker, airborne))
                    .unwrap();
                self.data.approach_position = -1;
                self.enter_move(MOVE_TO_ENTRY, position, true)
            }
            MOVE_TO_DOCK => {
                if !self.open_dock() {
                    return sm::FAILURE;
                }
                let docker = self.ctx.position;
                let position = self.with_dock(|d| d.dock_position(docker)).unwrap();
                let mut adjusts = true;
                if self.passthrough() {
                    self.motion.mover.ignored_obstacle = self.goal;
                    adjusts = false;
                }
                self.enter_move(MOVE_TO_DOCK, position, adjusts)
            }
            PROCESS_DOCK => {
                if self.with_dock(|_| ()).is_none() {
                    return sm::FAILURE;
                }
                self.data.next_action_frame = self.now.wrapping_add(self.action_delay());
                sm::CONTINUE
            }
            MOVE_TO_EXIT => {
                let docker = self.ctx.position;
                let Some(position) = self.with_dock(|d| d.exit_position(docker)) else {
                    return sm::FAILURE;
                };
                let mut adjusts = true;
                if self.passthrough() {
                    self.motion.mover.ignored_obstacle = self.goal;
                    adjusts = false;
                }
                self.enter_move(MOVE_TO_EXIT, position, adjusts)
            }
            // Only a repair dock (isRallyPointAfterDockType) with a rally point set
            // sends the docker on.
            MOVE_TO_RALLY => {
                let Some(kind) = self.with_dock(|d| d.spec.kind) else {
                    return sm::FAILURE;
                };
                match self.world.rally_point(self.goal) {
                    Some(rally) if kind == DockKind::Repair => {
                        self.enter_move(MOVE_TO_RALLY, rally, true)
                    }
                    _ => sm::SUCCESS,
                }
            }
            _ => sm::CONTINUE,
        }
    }
    fn update(&mut self, state: u32) -> i32 {
        match state {
            WAIT_FOR_CLEARANCE => {
                if !self.open_dock() {
                    return sm::FAILURE;
                }
                // RailedTransportDockUpdate::isClearToEnter also asks its contain.
                let clear = self.with_dock(|d| {
                    (
                        d.is_clear_to_enter(self.id),
                        d.spec.kind == DockKind::Railed,
                    )
                });
                if let Some((true, railed)) = clear
                    && (!railed || self.world.valid_container_for(self.goal, self.id, true))
                {
                    return sm::SUCCESS;
                }
                if self.data.enter_frame + 30 * LOGICFRAMES_PER_SECOND < self.now {
                    return sm::FAILURE;
                }
                sm::CONTINUE
            }
            PROCESS_DOCK => {
                if self.with_dock(|_| ()).is_none() {
                    return sm::FAILURE;
                }
                if self.now < self.data.next_action_frame {
                    return sm::CONTINUE;
                }
                self.data.next_action_frame = self.now.wrapping_add(self.action_delay());
                let open = self.with_dock(|d| d.is_open()).unwrap();
                if !open || !self.action() {
                    sm::SUCCESS
                } else {
                    sm::CONTINUE
                }
            }
            APPROACH | ADVANCE_POSITION | MOVE_TO_ENTRY | MOVE_TO_EXIT | MOVE_TO_RALLY => {
                // The rally move is fine with the loss of the goal object.
                if state != MOVE_TO_RALLY && self.with_dock(|_| ()).is_none() {
                    return sm::FAILURE;
                }
                let mut st = std::mem::take(self.move_state(state));
                let status = self.motion.update_move_to(&mut st, self.ctx);
                *self.move_state(state) = st;
                status
            }
            MOVE_TO_DOCK => {
                if self.with_dock(|d| d.is_open()) != Some(true) {
                    return sm::FAILURE;
                }
                let mut st = std::mem::take(self.move_state(state));
                let status = self.motion.update_move_to(&mut st, self.ctx);
                *self.move_state(state) = st;
                status
            }
            _ => sm::CONTINUE,
        }
    }
    fn exit(&mut self, state: u32) {
        use crate::supply::DockStage;
        let id = self.id;
        let open = self.with_dock(|d| d.is_open());
        match (state, open) {
            (_, None) => {}
            (APPROACH | ADVANCE_POSITION, Some(true)) => {
                self.with_dock(|d| d.on_approach_reached(id));
            }
            (MOVE_TO_ENTRY, Some(true)) => {
                self.with_dock(|d| d.on_enter_reached(id));
                self.stage(DockStage::Beginning);
            }
            // onDockReached.
            (MOVE_TO_DOCK, Some(true)) => self.stage(DockStage::Active),
            (MOVE_TO_EXIT, _) => {
                self.with_dock(|d| d.on_exit_reached(id));
                self.stage(DockStage::Ending);
            }
            (
                APPROACH | ADVANCE_POSITION | WAIT_FOR_CLEARANCE | MOVE_TO_ENTRY | MOVE_TO_DOCK,
                Some(false),
            ) => self.cancel(),
            _ => {}
        }
        if matches!(
            state,
            APPROACH
                | ADVANCE_POSITION
                | MOVE_TO_ENTRY
                | MOVE_TO_DOCK
                | MOVE_TO_EXIT
                | MOVE_TO_RALLY
        ) {
            // AIInternalMoveToState::onExit.
            let mut st = std::mem::take(self.move_state(state));
            st.on_exit(self.motion);
            *self.move_state(state) = st;
        }
    }
    fn condition(&mut self, _: u32, condition: u32) -> bool {
        debug_assert_eq!(condition, ABLE_TO_ADVANCE);
        let index = self.data.approach_position;
        self.with_dock(|d| d.is_clear_to_advance(self.id, index)) == Some(true)
    }
}

/// Run `f` with the dock machine's bindings built from the AI's disjoint pieces.
fn run<W: World, R>(
    b: &mut Bound<W>,
    run: &mut Run,
    f: impl FnOnce(&mut Machine, &mut DockBound<W>) -> R,
) -> Option<R> {
    let goal = b.ai.goal_object?;
    let (motion, ctx, truck) = (
        b.motion.as_deref_mut()?,
        b.ctx.as_deref_mut()?,
        b.ai.truck.as_mut(),
    );
    let mut bound = DockBound {
        data: &mut run.data,
        truck,
        world: b.world,
        id: b.id,
        goal,
        now: b.world.now(),
        rng: b.rng,
        motion,
        ctx,
        effects: b.effects,
    };
    Some(f(&mut run.machine, &mut bound))
}

/// AIDockState::onEnter.
pub(super) fn enter<W: World>(b: &mut Bound<W>) -> i32 {
    let Some(goal) = b.ai.goal_object else {
        return sm::FAILURE;
    };
    if b.world.hub().is_none_or(|h| !h.docks.contains_key(&goal)) {
        return sm::FAILURE; // not a dock
    }
    let Some(m) = b.motion.as_deref_mut() else {
        return sm::FAILURE;
    };
    // Tell the pathfinder to ignore the object we are docking with.
    m.mover.ignored_obstacle = goal;
    let mut machine = Run::new();
    let now = b.world.now();
    let status = run(b, &mut machine, |m, bound| m.initialize(now, bound));
    b.ai.dock = Some(machine);
    status.unwrap_or(sm::FAILURE)
}
/// AIDockState::update: CONVERT_SLEEP_TO_CONTINUE over the sub-machine.
pub(super) fn update<W: World>(b: &mut Bound<W>) -> i32 {
    if let Some(m) = b.motion.as_deref_mut() {
        m.mover.can_path_through_units = true;
    }
    let Some(mut machine) = b.ai.dock.take() else {
        return sm::FAILURE;
    };
    let now = b.world.now();
    let status = run(b, &mut machine, |m, bound| m.update(now, bound));
    b.ai.dock = Some(machine);
    match status {
        Some(s) if s > 0 => sm::CONTINUE,
        Some(s) => s,
        None => sm::FAILURE,
    }
}
/// AIDockState::onExit: halt (say goodbye to the dock) and stop ignoring it.
pub(super) fn exit<W: World>(b: &mut Bound<W>) {
    if let (Some(goal), Some(_)) = (b.ai.goal_object, b.ai.dock.take())
        && let Some(mut hub) = b.world.hub()
    {
        hub.cancel(goal, b.id);
    }
    if let Some(m) = b.motion.as_deref_mut() {
        m.mover.can_path_through_units = false;
        m.mover.ignored_obstacle = 0;
    }
}
