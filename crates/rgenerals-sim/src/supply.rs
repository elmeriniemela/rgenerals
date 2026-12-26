//! Supply economy state: DockUpdate / SupplyCenterDockUpdate / SupplyWarehouseDockUpdate
//! (and RepairDockUpdate, which shares the dock machinery),
//! the player's ResourceGatheringManager lists and SupplyTruckAIUpdate's box fields.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
//!
//! Explicit boundaries: drawable supply status and DOCKING model conditions,
//! sabotage,
//! warehouse crippling, captured or destroyed centers, drone helpers and audio.
use rgenerals_compat::checksum::Crc;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

/// DockUpdate.h DYNAMIC_APPROACH_VECTOR_FLAG.
pub const DYNAMIC_APPROACH: i32 = -1;
const DEFAULT_APPROACH_VECTOR_SIZE: usize = 10;
/// Supply object IDs use 0 as INVALID_ID.
pub const NONE: u32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockKind {
    Center,
    Warehouse,
    /// RepairDockUpdate.
    Repair,
    /// RailedTransportDockUpdate: dockers are pulled inside and contained.
    Railed,
}

/// Host-prepared inputs of one dock template: module data and the pristine bone
/// positions the drawable returns (`DockStart`, `DockAction`, `DockEnd`, `DockWaiting01`..).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DockSpec {
    pub kind: DockKind,
    /// NumberApproachPositions; `-1` is the boneless dynamic dock.
    pub approach_positions: i32,
    pub passthrough: bool,
    pub starting_boxes: i32,
    pub delete_when_empty: bool,
    /// KINDOF_IGNORE_DOCKING_BONES.
    pub ignore_docking_bones: bool,
    pub enter: [f32; 3],
    pub dock: [f32; 3],
    pub exit: [f32; 3],
    /// Bones found, at most `approach_positions` of them.
    pub waiting: Vec<[f32; 3]>,
    /// Dock geometry major radius (boneless approach bias) and bounding circle radius.
    pub major_radius: f32,
    pub bounding_radius: f32,
    /// RepairDockUpdate TimeForFullHeal, in frames.
    #[serde(default)]
    pub full_heal_frames: f32,
    /// SupplyCenterDockUpdate GrantTemporaryStealth, in frames.
    #[serde(default)]
    pub grant_stealth: u32,
    /// RailedTransportDockUpdate PullInsideDuration and PushOutsideDuration (frames)
    /// and ToleranceDistance.
    #[serde(default)]
    pub pull_frames: u32,
    #[serde(default)]
    pub push_frames: u32,
    #[serde(default)]
    pub tolerance: f32,
}

/// SupplyTruckAIUpdateModuleData, in frames.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TruckSpec {
    pub max_boxes: i32,
    pub center_delay: u32,
    pub warehouse_delay: u32,
    pub scan_distance: f32,
    /// WorkerAIUpdate: a dozer that switches to this brain to gather.
    #[serde(default)]
    pub worker: bool,
    /// `UpgradedSupplyBoost` and the player upgrade that grants it.
    #[serde(default)]
    pub boost: i32,
    #[serde(default)]
    pub boost_upgrade: Option<BoostUpgrade>,
}

/// The upgrade `getUpgradedSupplyBoost` looks for.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum BoostUpgrade {
    AmericaSupplyLines,
    GlaWorkerShoes,
}
impl BoostUpgrade {
    pub fn name(self) -> &'static str {
        match self {
            Self::AmericaSupplyLines => "Upgrade_AmericaSupplyLines",
            Self::GlaWorkerShoes => "Upgrade_GLAWorkerShoes",
        }
    }
}

/// Matrix3D::Transform_Vector for a yaw-only object transform (Matrix3D row order),
/// as Thing::convertBonePosToWorldPos and the production exit modules use it.
pub fn to_world(p: [f32; 3], angle: f32, v: [f32; 3]) -> [f32; 3] {
    let (s, c) = (
        rgenerals_compat::numeric::sin(angle),
        rgenerals_compat::numeric::cos(angle),
    );
    [
        c * v[0] + -s * v[1] + 0.0 * v[2] + p[0],
        s * v[0] + c * v[1] + 0.0 * v[2] + p[1],
        0.0 * v[0] + 0.0 * v[1] + 1.0 * v[2] + p[2],
    ]
}

/// SupplyTruckAIUpdate's carried state.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Truck {
    pub spec: TruckSpec,
    pub boxes: i32,
    pub preferred_dock: u32,
    pub force_wanting: bool,
    pub force_busy: bool,
    /// WorkerStateMachine: AS_SUPPLY_TRUCK rather than AS_DOZER.
    pub acting_as_truck: bool,
}
impl Truck {
    pub fn new(spec: TruckSpec) -> Self {
        Self {
            spec,
            boxes: 0,
            preferred_dock: NONE,
            force_wanting: false,
            force_busy: false,
            acting_as_truck: false,
        }
    }
    pub fn lose_one_box(&mut self) -> bool {
        if self.boxes == 0 {
            return false;
        }
        self.boxes -= 1;
        true
    }
    /// gainOneBox; the dock action makes the depleted-voice scan.
    pub fn gain_one_box(&mut self) -> bool {
        if self.boxes >= self.spec.max_boxes {
            return false;
        }
        self.boxes += 1;
        true
    }
    pub fn hash_state(&self, crc: &mut Crc) {
        for v in [
            self.boxes as u32,
            self.preferred_dock,
            u32::from(self.force_wanting),
            u32::from(self.force_busy),
            u32::from(self.acting_as_truck),
        ] {
            crc.update(&v.to_le_bytes());
        }
    }
}

/// One dock module with its owning object's fixed transform.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Dock {
    pub spec: Arc<DockSpec>,
    pub position: [f32; 3],
    pub angle: f32,
    /// The player controlling the dock's object when it was made (deposits read the
    /// object's current player).
    pub owner: u32,
    /// Scheduler handle of the dock's update module.
    pub handle: usize,
    enter: [f32; 3],
    dock: [f32; 3],
    exit: [f32; 3],
    approach: Vec<[f32; 3]>,
    /// m_numberApproachPositionBones.
    bones: i32,
    owners: Vec<u32>,
    reached: Vec<bool>,
    active: u32,
    inside: bool,
    open: bool,
    crippled: bool,
    /// SupplyWarehouseDockUpdate::m_boxesStored.
    pub boxes: i32,
    /// RepairDockUpdate::m_lastRepair and m_healthToAddPerFrame.
    pub last_repair: u32,
    pub heal_per_frame: f32,
    /// RailedTransportDockUpdate's state.
    #[serde(default)]
    pub railed: Railed,
}

/// RailedTransportDockUpdate.cpp UNLOAD_ALL.
pub const UNLOAD_ALL: i32 = -1;
/// RailedTransportDockUpdate's docker being pulled in and rider being pushed out.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Railed {
    pub docking: u32,
    pub pull_per_frame: f32,
    pub unloading: u32,
    pub push_per_frame: f32,
    pub unload_count: i32,
}
impl Default for Railed {
    fn default() -> Self {
        Self {
            docking: NONE,
            pull_per_frame: 0.0,
            unloading: NONE,
            push_per_frame: 0.0,
            unload_count: UNLOAD_ALL,
        }
    }
}

impl Dock {
    /// DockUpdate constructor plus the first `loadDockPositions`.
    pub fn new(
        spec: Arc<DockSpec>,
        position: [f32; 3],
        angle: f32,
        owner: u32,
        handle: usize,
    ) -> Self {
        let n = spec.approach_positions;
        let size = if n == DYNAMIC_APPROACH {
            DEFAULT_APPROACH_VECTOR_SIZE
        } else {
            n.max(0) as usize
        };
        let mut approach = vec![[0.0; 3]; size];
        let (mut enter, mut dock, mut exit) = ([0.0; 3], [0.0; 3], [0.0; 3]);
        let mut bones = 0;
        if !spec.ignore_docking_bones {
            (enter, dock, exit) = (spec.enter, spec.dock, spec.exit);
            if n != DYNAMIC_APPROACH {
                bones = spec.waiting.len() as i32;
                for (slot, bone) in approach.iter_mut().zip(&spec.waiting) {
                    *slot = *bone;
                }
            }
        }
        Self {
            boxes: spec.starting_boxes,
            owners: vec![NONE; size],
            reached: vec![false; size],
            spec,
            position,
            angle,
            owner,
            handle,
            enter,
            dock,
            exit,
            approach,
            bones,
            active: NONE,
            inside: false,
            open: true,
            crippled: false,
            last_repair: NONE,
            heal_per_frame: 0.0,
            railed: Railed::default(),
        }
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    /// DockUpdateInterface::setDockOpen.
    pub fn set_open(&mut self, open: bool) {
        self.open = open;
    }
    /// A moving dock (the railed transport) follows its object.
    pub fn set_transform(&mut self, position: [f32; 3], angle: f32) {
        self.position = position;
        self.angle = angle;
    }
    /// A pristine bone (`DockWaitingNN` index) in world space.
    pub fn waiting_bone(&self, index: usize) -> [f32; 3] {
        self.to_world(self.spec.waiting.get(index).copied().unwrap_or_default())
    }
    /// RailedTransportDockUpdate::isLoadingOrUnloading.
    pub fn loading_or_unloading(&self) -> bool {
        self.railed.unloading != NONE || self.railed.docking != NONE
    }
    /// RailedTransportDockUpdate::action: a new docker within ToleranceDistance of the
    /// dock starts being pulled in. Returns the docker's new orientation then; the
    /// action always wants more.
    pub fn railed_action(&mut self, docker: u32, at: [f32; 3]) -> Option<f32> {
        if self.railed.docking == docker {
            return None;
        }
        let v = [0, 1, 2].map(|i| self.position[i] - at[i]);
        let mag = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        if mag > self.spec.tolerance {
            return None;
        }
        self.railed.docking = docker;
        self.railed.pull_per_frame = mag / self.spec.pull_frames as f32;
        Some(rgenerals_compat::numeric::atan2(v[1], v[0]))
    }
    fn to_world(&self, v: [f32; 3]) -> [f32; 3] {
        to_world(self.position, self.angle, v)
    }
    /// The start of computeApproachPosition, before findPositionAround.
    pub fn approach_origin(&self, index: usize, docker: [f32; 3]) -> [f32; 3] {
        let mut working = self.to_world(self.approach[index]);
        if self.bones == 0 {
            // A boneless building biases toward the caller.
            let mut offset = [
                docker[0] - self.position[0],
                docker[1] - self.position[1],
                docker[2] - self.position[2],
            ];
            let length_squared =
                offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2];
            if length_squared != 0.0 {
                let inverse = crate::terrain::inv_sqrt(length_squared);
                offset.iter_mut().for_each(|v| *v *= inverse);
            }
            let half = self.spec.major_radius / 2.0;
            for (w, o) in working.iter_mut().zip(offset) {
                *w += o * half;
            }
        }
        working
    }
    pub fn is_clear_to_approach(&self, docker: u32) -> bool {
        if self.spec.approach_positions == DYNAMIC_APPROACH {
            return true;
        }
        self.owners.iter().any(|&o| o == NONE || o == docker)
    }
    /// reserveApproachPosition's slot choice; dynamic docks grow a slot when full.
    pub fn reserve(&mut self, docker: u32) -> Option<usize> {
        for i in 0..self.owners.len() {
            if self.owners[i] == docker {
                return Some(i);
            }
            if self.owners[i] == NONE {
                self.owners[i] = docker;
                return Some(i);
            }
        }
        if self.spec.approach_positions == DYNAMIC_APPROACH {
            self.approach.push([0.0; 3]);
            self.owners.push(docker);
            self.reached.push(false);
            return Some(self.owners.len() - 1);
        }
        None
    }
    /// advanceApproachPosition's slot move; returns the new index.
    pub fn advance(&mut self, docker: u32, index: i32) -> Option<usize> {
        if index <= 0 || self.owners[index as usize - 1] != NONE {
            return None;
        }
        let (his, previous) = (index as usize, index as usize - 1);
        self.owners[previous] = docker;
        self.reached[previous] = false;
        self.owners[his] = NONE;
        self.reached[his] = false;
        Some(previous)
    }
    pub fn is_clear_to_enter(&self, docker: u32) -> bool {
        docker == self.active
    }
    pub fn is_clear_to_advance(&self, docker: u32, index: i32) -> bool {
        if index < 0 {
            return false;
        }
        let i = index as usize;
        let correct = self.owners.get(i) == Some(&docker);
        let reached = self.reached.get(i).copied().unwrap_or(false);
        let next_free = i > 0 && self.owners.get(i - 1) == Some(&NONE);
        correct && reached && next_free
    }
    /// Without an enter bone a flyer is recentered on the dock; others stay put.
    pub fn enter_position(&self, docker: [f32; 3], airborne: bool) -> [f32; 3] {
        if self.enter == [0.0; 3] {
            return if airborne { self.position } else { docker };
        }
        self.to_world(self.enter)
    }
    /// getDockPosition and getExitPosition both test the *enter* bone (original quirk).
    pub fn dock_position(&self, docker: [f32; 3]) -> [f32; 3] {
        if self.enter == [0.0; 3] {
            return docker;
        }
        self.to_world(self.dock)
    }
    pub fn exit_position(&self, docker: [f32; 3]) -> [f32; 3] {
        if self.enter == [0.0; 3] {
            return docker;
        }
        self.to_world(self.exit)
    }
    pub fn on_approach_reached(&mut self, docker: u32) {
        if let Some(i) = self.owners.iter().position(|&o| o == docker) {
            self.reached[i] = true;
        }
    }
    pub fn on_enter_reached(&mut self, docker: u32) {
        self.inside = true;
        if let Some(i) = self.owners.iter().position(|&o| o == docker) {
            self.owners[i] = NONE;
            self.reached[i] = false;
        }
    }
    pub fn on_exit_reached(&mut self, docker: u32) {
        self.inside = false;
        if docker == self.active {
            self.active = NONE;
        }
    }
    /// cancelDock; true when the docker was the active one (its conditions clear).
    pub fn cancel(&mut self, docker: u32) -> bool {
        for i in 0..self.owners.len() {
            if self.owners[i] == docker {
                self.owners[i] = NONE;
                self.reached[i] = false;
            }
        }
        if self.active == docker {
            self.active = NONE;
            self.inside = false;
            return true;
        }
        false
    }
    /// `setDockCrippled`: the docker between enter and exit, with whether it is
    /// inside, as SupplyWarehouseDockUpdate's override finds it.
    pub fn set_crippled(&mut self, crippled: bool) -> Option<(u32, bool)> {
        self.crippled = crippled;
        (self.active != NONE).then_some((self.active, self.inside))
    }
    /// DockUpdate::update: grant entry to the first approach that has arrived.
    pub fn update(&mut self) {
        if self.active == NONE && !self.crippled {
            for i in 0..self.reached.len() {
                if self.reached[i] {
                    self.active = self.owners[i];
                    return;
                }
            }
        }
    }
    pub fn hash_state(&self, crc: &mut Crc) {
        for v in [
            self.active,
            self.boxes as u32,
            u32::from(self.inside),
            u32::from(self.open),
            u32::from(self.crippled),
            self.owners.len() as u32,
            self.last_repair,
            self.heal_per_frame.to_bits(),
            self.railed.docking,
            self.railed.pull_per_frame.to_bits(),
            self.railed.unloading,
            self.railed.push_per_frame.to_bits(),
            self.railed.unload_count as u32,
        ] {
            crc.update(&v.to_le_bytes());
        }
        for (o, r) in self.owners.iter().zip(&self.reached) {
            crc.update(&o.to_le_bytes());
            crc.update(&[u8::from(*r)]);
        }
    }
}

/// Every player's ResourceGatheringManager receives the same registrations
/// (`SupplyCenterCreate`/`SupplyWarehouseCreate` add to each player), so one pair
/// of lists serves all.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Hub {
    /// GlobalData ValuePerSupplyBox.
    pub box_value: u32,
    pub docks: BTreeMap<u32, Dock>,
    pub warehouses: Vec<u32>,
    pub centers: Vec<u32>,
    /// DockUpdate's docking model conditions on docks and dockers. Presentation
    /// only (nothing in logic reads them), so it is not hashed.
    pub stages: BTreeMap<u32, DockStage>,
}
/// The DOCKING_* model conditions DockUpdate sets on both the dock and the docker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DockStage {
    /// onEnterReached: DOCKING_BEGINNING and DOCKING.
    Beginning,
    /// onDockReached: DOCKING and DOCKING_ACTIVE.
    Active,
    /// onExitReached: DOCKING_ENDING, kept until the next dock or cancel.
    Ending,
}
impl DockStage {
    pub fn flags(self) -> &'static [&'static str] {
        match self {
            Self::Beginning => &["DOCKING_BEGINNING", "DOCKING"],
            Self::Active => &["DOCKING", "DOCKING_ACTIVE"],
            Self::Ending => &["DOCKING_ENDING"],
        }
    }
}
impl Hub {
    /// Set a DockUpdate stage on the dock and its docker.
    pub fn stage(&mut self, dock: u32, docker: u32, stage: DockStage) {
        self.stages.insert(dock, stage);
        self.stages.insert(docker, stage);
    }
    /// DockUpdate::cancelDock, clearing both sides' conditions for the active docker.
    pub fn cancel(&mut self, dock: u32, docker: u32) {
        if self.docks.get_mut(&dock).is_some_and(|d| d.cancel(docker)) {
            self.stages.remove(&dock);
            self.stages.remove(&docker);
        }
    }
    pub fn hash_state(&self, crc: &mut Crc) {
        crc.update(b"supply-hub-v1");
        crc.update(&self.box_value.to_le_bytes());
        for (id, dock) in &self.docks {
            crc.update(&id.to_le_bytes());
            dock.hash_state(crc);
        }
        for list in [&self.warehouses, &self.centers] {
            crc.update(&(list.len() as u32).to_le_bytes());
            for id in list {
                crc.update(&id.to_le_bytes());
            }
        }
    }
}

/// PartitionManager::findPositionAround options the supply code uses.
#[derive(Debug, Clone, Copy)]
pub struct FindOptions {
    pub min_radius: f32,
    pub max_radius: f32,
    /// Objects the position search overlaps but ignores.
    pub ignore: u32,
    /// The object that must be able to path to the position.
    pub source_to_path: u32,
    /// Largest height difference from the center (FindPositionOptions::maxZDelta).
    pub max_z_delta: f32,
    /// FPF_IGNORE_ALLY_OR_NEUTRAL_UNITS with this relationship object (0: off):
    /// its non-enemy infantry and vehicles do not block.
    pub ally_units_of: u32,
    /// FPF_CLEAR_CELLS_ONLY: only CELL_CLEAR pathfind cells.
    pub clear_cells_only: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(approach: i32, waiting: usize) -> Arc<DockSpec> {
        Arc::new(DockSpec {
            kind: DockKind::Center,
            approach_positions: approach,
            passthrough: true,
            starting_boxes: 1,
            delete_when_empty: false,
            ignore_docking_bones: false,
            enter: [1.0, 0.0, 0.0],
            dock: [2.0, 0.0, 0.0],
            exit: [3.0, 0.0, 0.0],
            waiting: (0..waiting).map(|i| [10.0 + i as f32, 0.0, 0.0]).collect(),
            major_radius: 20.0,
            bounding_radius: 30.0,
            grant_stealth: 0,
            full_heal_frames: 0.0,
            pull_frames: 0,
            push_frames: 0,
            tolerance: 0.0,
        })
    }

    #[test]
    fn approach_slots_queue_advance_and_release() {
        let mut dock = Dock::new(spec(2, 2), [100.0, 50.0, 5.0], 0.0, 1, 0);
        assert!(dock.is_clear_to_approach(7));
        assert_eq!(dock.reserve(7), Some(0));
        assert_eq!(dock.reserve(8), Some(1));
        assert_eq!(dock.reserve(7), Some(0), "an owner keeps its slot");
        assert!(!dock.is_clear_to_approach(9));
        assert_eq!(dock.reserve(9), None, "a fixed dock can be full");
        // Nothing may enter before an approach has arrived.
        dock.update();
        assert!(!dock.is_clear_to_enter(7));
        dock.on_approach_reached(8);
        assert!(!dock.is_clear_to_advance(8, 1), "slot 0 is taken");
        dock.update();
        assert!(
            dock.is_clear_to_enter(8),
            "the first arrival is granted entry"
        );
        dock.on_approach_reached(7);
        dock.on_enter_reached(8);
        assert!(!dock.is_clear_to_advance(7, 0), "slot 0 has no predecessor");
        dock.on_exit_reached(8);
        assert!(!dock.is_clear_to_enter(8));
        dock.update();
        assert!(dock.is_clear_to_enter(7));
        dock.cancel(7);
        assert!(!dock.is_clear_to_enter(7));
        assert!(dock.is_clear_to_approach(9));
    }

    #[test]
    fn advance_moves_to_a_free_previous_slot_and_clears_reached() {
        let mut dock = Dock::new(spec(3, 3), [0.0; 3], 0.0, 1, 0);
        assert_eq!(dock.reserve(5), Some(0));
        assert_eq!(dock.reserve(6), Some(1));
        dock.on_approach_reached(6);
        assert!(!dock.is_clear_to_advance(6, 1));
        dock.on_enter_reached(5);
        assert!(dock.is_clear_to_advance(6, 1));
        assert_eq!(dock.advance(6, 1), Some(0));
        assert!(dock.is_clear_to_approach(9));
        assert_eq!(dock.advance(6, 0), None);
    }

    #[test]
    fn dynamic_docks_grow_and_boneless_approaches_bias_toward_the_caller() {
        let mut s = (*spec(DYNAMIC_APPROACH, 0)).clone();
        s.kind = DockKind::Warehouse;
        (s.enter, s.dock, s.exit) = ([0.0; 3], [0.0; 3], [0.0; 3]);
        let mut dock = Dock::new(Arc::new(s), [100.0, 100.0, 0.0], 0.0, 1, 0);
        for docker in 1..=12 {
            assert_eq!(dock.reserve(docker), Some(docker as usize - 1));
        }
        assert!(dock.is_clear_to_approach(99));
        // Offset = unit vector toward the caller times half the major radius (10).
        let origin = dock.approach_origin(0, [100.0, 200.0, 0.0]);
        assert!((origin[0] - 100.0).abs() < 0.001 && (origin[1] - 110.0).abs() < 0.01);
        // Boneless docks keep the caller's place: no enter bone means recentering flyers.
        assert_eq!(
            dock.enter_position([5.0, 6.0, 7.0], true),
            [100.0, 100.0, 0.0]
        );
        assert_eq!(dock.enter_position([5.0, 6.0, 7.0], false), [5.0, 6.0, 7.0]);
    }

    #[test]
    fn bone_positions_use_the_object_transform_in_row_order() {
        let dock = Dock::new(
            spec(1, 1),
            [100.0, 50.0, 5.0],
            std::f32::consts::FRAC_PI_2,
            1,
            0,
        );
        let p = dock.enter_position([0.0; 3], false);
        // Local +x rotated a quarter turn lands on +y.
        assert!((p[0] - 100.0).abs() < 0.001 && (p[1] - 51.0).abs() < 0.001 && p[2] == 5.0);
        let waiting = dock.approach_origin(0, [0.0; 3]);
        assert!((waiting[1] - 60.0).abs() < 0.001);
    }
}
