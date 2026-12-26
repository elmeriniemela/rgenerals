//! SupplyTruckAIUpdate (SupplyTruckAIUpdate.cpp): the idle/busy/wanting/regrouping/
//! docking state machine that sends a Chinook between warehouses and supply centers,
//! with ResourceGatheringManager's dock selection. Original source copyright
//! Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
//!
//! Explicit boundaries: WorkerAIUpdate's idle hook and
//! slave army behavior. Computer players use the original doubled scan radius.
use super::{AI_DOCK, AI_IDLE, Ai, CommandSource, Effects, World};
use crate::geometry::boundary_distance;
use crate::motion;
use crate::state_machine::{self as sm, Bindings, Definition, Machine, Transition};
use crate::supply::{DockKind, FindOptions, Hub, NONE, Truck};
use rgenerals_compat::random::Random;

const ST_BUSY: u32 = 0;
const ST_IDLE: u32 = 1;
const ST_WANTING: u32 = 2;
const ST_REGROUPING: u32 = 3;
const ST_DOCKING: u32 = 4;

const FORCED_WANTING: u32 = 0;
const FORCED_BUSY: u32 = 1;
const OWNER_DOCKING: u32 = 2;
const OWNER_PLAYER_COMMANDED: u32 = 3;
const OWNER_IDLE: u32 = 4;
const OWNER_AVAILABLE: u32 = 5;
const OWNER_NOT_DOCKING_OR_IDLE: u32 = 6;
/// REGROUP_SUCCESS_DISTANCE_SQUARED.
const REGROUP_SUCCESS_DISTANCE_SQUARED: f32 = 225.0;

/// SupplyTruckStateMachine's graph; BUSY is the default state.
pub(super) fn machine() -> Machine {
    let state = |id, success, failure, conditions: &[(u32, u32)]| Definition {
        id,
        success,
        failure,
        transitions: conditions
            .iter()
            .map(|&(condition, destination)| Transition {
                condition,
                destination,
            })
            .collect(),
    };
    Machine::new(vec![
        state(
            ST_BUSY,
            ST_BUSY,
            ST_BUSY,
            &[(OWNER_IDLE, ST_IDLE), (OWNER_DOCKING, ST_DOCKING)],
        ),
        state(
            ST_IDLE,
            ST_BUSY,
            ST_BUSY,
            &[
                (FORCED_BUSY, ST_BUSY),
                (FORCED_WANTING, ST_WANTING),
                (OWNER_DOCKING, ST_DOCKING),
                (OWNER_NOT_DOCKING_OR_IDLE, ST_BUSY),
            ],
        ),
        state(
            ST_WANTING,
            ST_BUSY,
            ST_REGROUPING,
            &[
                (OWNER_DOCKING, ST_DOCKING),
                (OWNER_NOT_DOCKING_OR_IDLE, ST_BUSY),
            ],
        ),
        state(
            ST_REGROUPING,
            ST_WANTING,
            ST_BUSY,
            &[(OWNER_PLAYER_COMMANDED, ST_BUSY)],
        ),
        state(
            ST_DOCKING,
            ST_BUSY,
            ST_BUSY,
            &[
                (FORCED_BUSY, ST_BUSY),
                (OWNER_AVAILABLE, ST_WANTING),
                (OWNER_NOT_DOCKING_OR_IDLE, ST_BUSY),
            ],
        ),
    ])
    .unwrap()
}

/// FLT_MAX stands for "cannot".
fn relative_cost<W: World>(
    world: &W,
    hub: &Hub,
    truck: &Truck,
    query: u32,
    position: [f32; 3],
    dest: u32,
) -> Option<f32> {
    let dock = hub.docks.get(&dest)?;
    let (q, d) = (world.facts(query)?, world.facts(dest)?);
    // ActionManager::canTransferSuppliesAt.
    if d.dead || q.constructing || d.constructing {
        return None;
    }
    match dock.spec.kind {
        DockKind::Warehouse => {
            if dock.boxes == 0 || world.enemies(query, dest) {
                return None;
            }
        }
        DockKind::Center => {
            if truck.boxes == 0 || d.player != q.player {
                return None;
            }
        }
        // Not a supply dock.
        DockKind::Repair | DockKind::Railed => return None,
    }
    // A dock being sold refuses; a human player's gatherer ignores docks it has
    // never uncovered.
    if world.supply_dock_refused(query, dest) {
        return None;
    }
    if !dock.is_clear_to_approach(query) {
        return None;
    }
    let delta = [
        position[0] - d.position[0],
        position[1] - d.position[1],
        position[2] - d.position[2],
    ];
    Some(delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2])
}

/// ResourceGatheringManager::findBestSupplyWarehouse / findBestSupplyCenter.
pub(super) fn find_best<W: World>(
    world: &W,
    truck: &Truck,
    query: u32,
    position: [f32; 3],
    kind: DockKind,
) -> Option<u32> {
    let mut hub = world.hub()?;
    let preferred = truck.preferred_dock;
    if preferred != NONE
        && hub
            .docks
            .get(&preferred)
            .is_some_and(|d| d.spec.kind == kind)
        && relative_cost(world, &hub, truck, query, position, preferred).is_some()
    {
        return Some(preferred);
    }
    let max_distance_squared = match kind {
        DockKind::Warehouse => {
            let distance = truck.spec.scan_distance
                * if world.computer_controlled(query) {
                    2.0
                } else {
                    1.0
                };
            distance * distance
        }
        DockKind::Center | DockKind::Repair | DockKind::Railed => 100_000.0,
    };
    let list = match kind {
        DockKind::Warehouse => hub.warehouses.clone(),
        DockKind::Center => hub.centers.clone(),
        DockKind::Repair | DockKind::Railed => vec![],
    };
    let mut best = None;
    let mut best_cost = f32::MAX;
    let mut missing = vec![];
    for id in list {
        if world.facts(id).is_none() {
            missing.push(id);
            continue;
        }
        let Some(cost) = relative_cost(world, &hub, truck, query, position, id) else {
            continue;
        };
        // For warehouses the cost is also the distance that the scan limit bounds.
        let within = kind == DockKind::Center || cost < max_distance_squared;
        if cost < best_cost && within {
            best = Some(id);
            best_cost = cost;
        }
    }
    if kind == DockKind::Warehouse {
        hub.warehouses.retain(|id| !missing.contains(id));
    }
    best
}

struct TruckBound<'a, 'c, W: World> {
    ai: &'a mut Ai,
    world: &'a W,
    id: u32,
    rng: &'a mut Random,
    effects: &'a mut Effects,
    ctx: Option<&'a mut motion::Ctx<'c>>,
    /// Construction runs the machine quietly: the owner's AI does not exist yet.
    quiet: bool,
}
impl<W: World> TruckBound<'_, '_, W> {
    fn position(&self) -> [f32; 3] {
        self.ctx.as_deref().map_or_else(
            || self.world.facts(self.id).map_or([0.0; 3], |f| f.position),
            |c| c.position,
        )
    }
    fn dock(&mut self, target: u32) {
        let (world, id) = (self.world, self.id);
        self.ai.dock_command(
            world,
            id,
            self.rng,
            self.effects,
            self.ctx.as_deref_mut(),
            target,
            CommandSource::Ai,
        );
    }
    fn regroup(&mut self) -> i32 {
        // The nearest friendly cash generator, then command center, then structure.
        let mut destination = None;
        for kind in ["CASH_GENERATOR", "COMMANDCENTER", "STRUCTURE"] {
            destination = self.world.closest_of_kind(self.id, kind);
            if destination.is_some() {
                break;
            }
        }
        let Some(destination) = destination else {
            return sm::FAILURE;
        };
        let (Some(me), Some(them)) = (self.world.facts(self.id), self.world.facts(destination))
        else {
            return sm::FAILURE;
        };
        let (gap, _) = boundary_distance(
            me.position,
            them.position,
            me.bounding_radius,
            them.bounding_radius,
        );
        if gap < REGROUP_SUCCESS_DISTANCE_SQUARED {
            return sm::CONTINUE; // don't spin the machine; one update later we go back
        }
        let options = FindOptions {
            min_radius: 0.0,
            max_radius: 100.0,
            ignore: NONE,
            source_to_path: NONE,
            max_z_delta: 1e10,
            ally_units_of: 0,
            clear_cells_only: false,
        };
        let Some(ctx) = self.ctx.as_deref() else {
            return sm::FAILURE;
        };
        let Some(position) =
            self.world
                .find_position_around(them.position, &options, self.rng, ctx)
        else {
            return sm::FAILURE;
        };
        // aiMoveToPosition from the AI: a busy truck takes a 20-second temporary
        // AI_MOVE_TO, and the dead ignore it.
        let (world, id) = (self.world, self.id);
        self.ai.move_command(
            world,
            id,
            self.rng,
            self.effects,
            self.ctx.as_deref_mut(),
            position,
        );
        sm::CONTINUE
    }
}
impl<W: World> Bindings for TruckBound<'_, '_, W> {
    fn enter(&mut self, state: u32) -> i32 {
        if self.quiet {
            return sm::CONTINUE;
        }
        match state {
            ST_BUSY => self.ai.s.truck.as_mut().unwrap().force_busy = false,
            // One go at Wanting per force, or a failure could stick forever.
            ST_WANTING | ST_DOCKING => self.ai.s.truck.as_mut().unwrap().force_wanting = false,
            ST_REGROUPING => {
                self.ai.ignore_obstacle(0);
                return self.regroup();
            }
            _ => {}
        }
        sm::CONTINUE
    }
    fn update(&mut self, state: u32) -> i32 {
        match state {
            ST_WANTING => {
                let truck = self.ai.s.truck.clone().unwrap();
                let position = self.position();
                // A truck holding boxes wants a center, otherwise a warehouse.
                let kind = if truck.boxes > 0 {
                    DockKind::Center
                } else {
                    DockKind::Warehouse
                };
                match find_best(self.world, &truck, self.id, position, kind) {
                    Some(target) => {
                        self.dock(target);
                        sm::SUCCESS
                    }
                    None => sm::FAILURE,
                }
            }
            ST_REGROUPING => {
                if self.ai.state() == Some(AI_IDLE) {
                    sm::SUCCESS
                } else {
                    sm::CONTINUE
                }
            }
            _ => sm::CONTINUE,
        }
    }
    fn exit(&mut self, _: u32) {}
    fn condition(&mut self, _: u32, condition: u32) -> bool {
        if self.quiet {
            return false;
        }
        let idle = self.ai.state() == Some(AI_IDLE);
        let docking = self.ai.state() == Some(AI_DOCK);
        let truck = self.ai.s.truck.as_ref().unwrap();
        match condition {
            FORCED_WANTING => truck.force_wanting,
            FORCED_BUSY => truck.force_busy,
            OWNER_DOCKING => docking,
            OWNER_PLAYER_COMMANDED => self.ai.last_source == Some(CommandSource::Player),
            OWNER_IDLE => idle,
            // isAvailableForSupplying: a Chinook with an empty contain module.
            OWNER_AVAILABLE => {
                idle && (!self.ai.is_chinook()
                    || (self.world.transport_empty(self.id)
                        && !self.world.transport_wanters(self.id)))
            }
            OWNER_NOT_DOCKING_OR_IDLE => !idle && !docking,
            _ => false,
        }
    }
}

impl Ai {
    /// Give this AI SupplyTruckAIUpdate's state; its machine starts quietly in BUSY.
    pub fn set_truck(&mut self, truck: Truck) {
        self.s.truck = Some(truck);
        self.supply = Some(machine());
    }
    pub fn truck(&self) -> Option<&Truck> {
        self.s.truck.as_ref()
    }
    /// SupplyTruckAIUpdate::isCurrentlyFerryingSupplies.
    pub fn ferrying_supplies(&self) -> bool {
        self.supply
            .as_ref()
            .is_some_and(|m| matches!(m.snapshot().current, Some(ST_WANTING | ST_DOCKING)))
    }
    pub fn truck_mut(&mut self) -> Option<&mut Truck> {
        self.s.truck.as_mut()
    }
    pub(crate) fn init_truck<W: World>(&mut self, world: &W, id: u32, rng: &mut Random) {
        let Some(mut machine) = self.supply.take() else {
            return;
        };
        let mut effects = Effects::default();
        let mut bound = TruckBound {
            ai: self,
            world,
            id,
            rng,
            effects: &mut effects,
            ctx: None,
            quiet: true,
        };
        machine.initialize(world.now(), &mut bound);
        self.supply = Some(machine);
    }
    /// WorkerStateMachine: whether this AI's supply brain runs this frame. Ordinary trucks
    /// always; a Worker enters on a forced want or a dock and leaves once its machine is
    /// back to BUSY (supplyTruckSubMachineWantsToEnter/ReadyToLeave).
    pub(super) fn truck_brain_active(&mut self) -> bool {
        let docking = self.state() == Some(AI_DOCK);
        let busy = self
            .supply
            .as_ref()
            .is_some_and(|m| m.snapshot().current == Some(ST_BUSY));
        let Some(truck) = self.s.truck.as_mut() else {
            return false;
        };
        if !truck.spec.worker {
            return true;
        }
        let wants = truck.force_wanting || docking;
        if truck.acting_as_truck {
            if !wants && busy {
                truck.acting_as_truck = false;
            }
        } else if wants {
            truck.acting_as_truck = true;
        }
        truck.acting_as_truck
    }
    /// SupplyTruckAIUpdate::update's machine step; returns its sleep.
    pub(super) fn update_truck<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
    ) -> u32 {
        let Some(mut machine) = self.supply.take() else {
            return crate::scheduler::SLEEP_NONE;
        };
        let status = {
            let mut bound = TruckBound {
                ai: self,
                world,
                id,
                rng,
                effects,
                ctx,
                quiet: false,
            };
            machine.update(world.now(), &mut bound)
        };
        self.supply = Some(machine);
        if status > 0 {
            status as u32
        } else {
            crate::scheduler::SLEEP_NONE
        }
    }
    /// privateDock, with SupplyTruckAIUpdate remembering a player's choice.
    #[allow(clippy::too_many_arguments)]
    pub fn dock_command<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        target: u32,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, false, source) || self.motion.is_none() {
            return false;
        }
        self.command(world, id, rng, effects, ctx, source, AI_DOCK, |s| {
            s.goal_object = Some(target)
        });
        // Not a separate Warehouse and Center memory, by design.
        if source == CommandSource::Player
            && let Some(truck) = self.s.truck.as_mut()
        {
            truck.preferred_dock = target;
        }
        true
    }
    fn move_command<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        position: [f32; 3],
    ) {
        self.move_to_position(
            world,
            id,
            rng,
            effects,
            ctx,
            position,
            true,
            false,
            CommandSource::Ai,
        );
    }
}
