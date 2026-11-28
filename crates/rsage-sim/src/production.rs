//! Original ProductionUpdate queue state and the production exit modules'
//! data. Asset lookup belongs to hosts; see docs/PRODUCTION.md.
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The ported ExitInterface implementations.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub enum Exit {
    /// SupplyCenterProductionExitUpdate.
    SupplyCenter,
    /// DefaultProductionExitUpdate.
    Default,
    /// QueueProductionExitUpdate: one unit per ExitDelay after an InitialBurst.
    Queue(QueueExit),
    /// ParkingPlaceBehavior (an airfield): helipad and parking spaces.
    Parking(Box<ParkingSpec>),
    /// SpawnPointProductionExitUpdate: the SpawnPointBoneName01.. pristine bones (model
    /// space, Z rotations), where SpawnBehavior's spawns stand held.
    SpawnPoint(Vec<([f32; 3], f32)>),
    /// No exit module: the producer only researches upgrades.
    None,
}

/// QueueProductionExitUpdateModuleData beyond the create and natural rally points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, serde::Deserialize)]
pub struct QueueExit {
    /// ExitDelay in frames.
    pub delay: u32,
    /// InitialBurst: exits that ignore the delay.
    pub initial_burst: u32,
    /// AllowAirborneCreation: keep a create point above the ground.
    pub airborne: bool,
}

/// `ExitDoorType`: DOOR_NONE_NEEDED and DOOR_NONE_AVAILABLE; doors are 0..4.
pub const DOOR_NONE_NEEDED: i32 = -1;
pub const DOOR_NONE_AVAILABLE: i32 = -2;
/// DOOR_COUNT_MAX.
pub const DOOR_COUNT: usize = 4;

/// ParkingPlaceBehaviorModuleData plus the airfield model's pristine bones (model
/// space; angles are Z rotations).
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct ParkingSpec {
    /// HeliPark01, where PRODUCED_AT_HELIPAD aircraft appear.
    pub heli_park: Option<([f32; 3], f32)>,
    /// NumRows x NumCols spaces, row-major as buildInfo creates them (door = index).
    pub spaces: Vec<Space>,
    /// RunwayStart/RunwayEnd per column (HasRunways).
    pub runways: Vec<([f32; 3], [f32; 3])>,
    pub approach_height: f32,
    pub park_in_hangars: bool,
    pub heal_amount: f32,
}
/// One parking space's bones: RunwayNParkMHan, RunwayNParkingM, RunwayNPrepM.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct Space {
    pub hangar: [f32; 3],
    pub hangar_angle: f32,
    pub location: [f32; 3],
    pub angle: f32,
    pub prep: [f32; 3],
    pub runway: usize,
}
/// ParkingPlaceBehavior's runtime spaces and runways.
#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
pub struct Parking {
    /// (m_objectInSpace (0 = none), m_reservedForExit) per space.
    pub spaces: Vec<(u32, bool)>,
    /// (m_inUseBy, m_nextInLineForTakeoff, m_wasInLine) per runway.
    pub runways: Vec<(u32, u32, bool)>,
    /// m_healing: the parked aircraft being healed, in insertion order.
    pub healing: Vec<u32>,
    /// m_nextHealFrame (u32::MAX: FOREVER).
    pub next_heal_frame: u32,
}

/// `ParkingPlaceBehaviorInterface::PPInfo` in world space.
#[derive(Debug, Clone, Copy, Default)]
pub struct PpInfo {
    pub parking_space: [f32; 3],
    pub parking_orientation: f32,
    pub runway_prep: [f32; 3],
    pub runway_start: [f32; 3],
    pub runway_end: [f32; 3],
    pub runway_approach: [f32; 3],
    pub hangar_internal: [f32; 3],
    pub hangar_internal_orient: f32,
    pub runway_takeoff_dist: f32,
}

/// ProductionUpdateModuleData door timing, in frames.
#[derive(Debug, Clone, Copy, Serialize, serde::Deserialize)]
pub struct Doors {
    /// NumDoorAnimations.
    pub count: u32,
    pub opening: u32,
    pub wait_open: u32,
    pub closing: u32,
}
/// ProductionUpdate's DoorInfo: frames the door opened, started waiting open, started
/// closing, and m_holdOpen.
#[derive(Debug, Clone, Copy, Default, Serialize, serde::Deserialize)]
pub struct Door {
    pub opened: u32,
    pub wait_open: u32,
    pub closed: u32,
    pub hold_open: bool,
}

/// Host-extracted module data of one producer template. Producers with several door
/// animations or any other exit module are not representable.
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct Spec {
    pub exit: Exit,
    pub doors: Option<Doors>,
    /// ProductionUpdateModuleData::m_maxQueueEntries.
    pub max_queue: u32,
    /// QuantityModifier: produced template name -> objects per queue entry.
    pub quantity: Vec<(String, i32)>,
    /// ConstructionCompleteDuration in frames.
    pub complete_frames: u32,
    /// SupplyCenterProductionExitUpdate UnitCreatePoint / NaturalRallyPoint (model space).
    pub create_point: [f32; 3],
    pub natural_rally: [f32; 3],
    /// Upgrades the producer's command set offers (`PLAYER_UPGRADE`/`OBJECT_UPGRADE`).
    pub upgrades: Vec<String>,
    /// SupplyCenterProductionExitUpdate GrantTemporaryStealth, in frames.
    #[serde(default)]
    pub grant_stealth: u32,
}

/// ProductionEntry for a unit.
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct Entry {
    pub id: u32,
    pub template: usize,
    pub percent: f32,
    pub frames: i32,
    pub total: i32,
    pub produced: i32,
    /// `PRODUCTION_UPGRADE` entries research this upgrade instead of making a unit.
    pub upgrade: Option<String>,
    /// ProductionEntry::m_exitDoor (DOOR_NONE_AVAILABLE until reserved).
    pub exit_door: i32,
}
impl Entry {
    pub fn remaining(&self) -> i32 {
        self.total - self.produced
    }
}

/// Read-only phase at ProductionUpdate's publication point, before queue progress.
/// This observation does not drive production and is excluded from its checksum.
#[derive(Debug, Clone, Copy, Default, Serialize, serde::Deserialize)]
pub struct Phase {
    pub active: bool,
    pub complete: bool,
    pub doors: [Door; DOOR_COUNT],
}
/// One ProductionUpdate's queue.
#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
pub struct Queue {
    pub phase: Phase,
    pub entries: Vec<Entry>,
    /// m_constructionCompleteFrame (zero when not in the state).
    pub complete_frame: u32,
    /// DoorInfo per exit door.
    pub doors: [Door; DOOR_COUNT],
    /// The exit interface's rally point (setRallyPoint), if set.
    pub rally: Option<[f32; 3]>,
    /// QueueProductionExitUpdate::m_currentDelay.
    pub exit_delay: u32,
    /// InitialBurst exits already used (m_currentBurstCount counts down from it).
    pub bursts_used: u32,
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct System {
    pub specs: Arc<[Option<Spec>]>,
    /// Producer object -> its queue.
    pub queues: BTreeMap<u32, Queue>,
    /// Airfield object -> its parking spaces and runways (after buildInfo).
    pub parking: BTreeMap<u32, Parking>,
    /// Surfaces of BasicHumanLocomotor, which `doSetRallyPoint` checks paths with.
    pub rally_surfaces: u32,
}
impl System {
    pub fn hash_state(&self, crc: &mut rsage_compat::checksum::Crc) {
        crc.update(b"production-v1");
        let mut word = |v: u32| crc.update(&v.to_le_bytes());
        word(self.queues.len() as u32);
        for (&id, q) in &self.queues {
            word(id);
            word(q.complete_frame);
            for d in &q.doors {
                [d.opened, d.wait_open, d.closed, u32::from(d.hold_open)]
                    .into_iter()
                    .for_each(&mut word);
            }
            if let Some(r) = q.rally {
                word(1);
                r.iter().for_each(|v| word(v.to_bits()));
            }
            word(q.entries.len() as u32);
            for e in &q.entries {
                for v in [
                    e.id,
                    e.template as u32,
                    e.percent.to_bits(),
                    e.frames as u32,
                    e.total as u32,
                    e.produced as u32,
                ] {
                    word(v);
                }
                word(e.exit_door as u32);
                if let Some(name) = &e.upgrade {
                    name.bytes().for_each(|b| word(u32::from(b)));
                }
            }
        }
        word(self.parking.len() as u32);
        for (&id, p) in &self.parking {
            word(id);
            for &(object, reserved) in &p.spaces {
                word(object);
                word(u32::from(reserved));
            }
            for &(in_use, next, was) in &p.runways {
                [in_use, next, u32::from(was)]
                    .into_iter()
                    .for_each(&mut word);
            }
            word(p.healing.len() as u32);
            p.healing.iter().copied().for_each(&mut word);
            word(p.next_heal_frame);
        }
    }
}
