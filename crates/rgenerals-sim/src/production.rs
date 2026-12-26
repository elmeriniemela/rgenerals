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
    /// FlightDeckBehavior (an aircraft carrier) instead of ParkingPlaceBehavior.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deck: Option<Box<DeckSpec>>,
}
/// FlightDeckBehaviorModuleData with the carrier model's pristine bones (model space;
/// angles are Z rotations); durations in frames.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct DeckSpec {
    /// NumSpacesPerRunway x NumRunways spaces as buildInfo sorts them: runway 1
    /// space 1, runway 2 space 1, runway 1 space 2, ...
    pub spaces: Vec<DeckSpace>,
    pub runways: Vec<DeckRunway>,
    /// PayloadTemplate.
    pub payload: String,
    /// LandingDeckHeightOffset.
    pub deck_offset: f32,
    pub cleanup_frames: u32,
    pub human_follow_frames: u32,
    pub replacement_frames: u32,
    pub dock_animation_frames: u32,
    pub launch_wave_frames: u32,
    pub launch_ramp_frames: u32,
    pub lower_ramp_frames: u32,
    pub catapult_fire_frames: u32,
}
/// One deck space: its `RunwayNSpaces` bone and runway.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct DeckSpace {
    pub prep: [f32; 3],
    pub angle: f32,
    pub runway: usize,
}
/// One deck runway's takeoff and landing strips, taxi and creation bones, and the
/// first creation bone's Z rotation.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct DeckRunway {
    pub start: [f32; 3],
    pub end: [f32; 3],
    pub landing_start: [f32; 3],
    pub landing_end: [f32; 3],
    pub taxi: Vec<[f32; 3]>,
    pub creation: Vec<[f32; 3]>,
    pub start_angle: f32,
}
/// The order FlightDeckBehavior::aiDoCommand designates for its aircraft.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, serde::Deserialize)]
pub enum DeckOrder {
    #[default]
    None,
    Guard([f32; 3]),
    AttackPosition([f32; 3]),
    Attack(u32),
    AttackMove([f32; 3]),
    Idle,
}
/// FlightDeckBehavior's timers, ramps and designated order (per runway arrays).
#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
pub struct Deck {
    pub next_cleanup: u32,
    pub started_production: u32,
    pub next_allowed_production: u32,
    pub next_launch_wave: Vec<u32>,
    pub ramp_up_frame: Vec<u32>,
    pub catapult_frame: Vec<u32>,
    pub lower_ramp_frame: Vec<u32>,
    pub ramp_up: Vec<bool>,
    /// The DOOR_2.. animation each runway's ramp last set (true: opening).
    pub ramp_door: Vec<Option<bool>>,
    pub order: DeckOrder,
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
    /// A flight deck's state; its runways hold (takeoff, landing, unused).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deck: Option<Box<Deck>>,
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
    /// runwayExit (an airfield's is its approach) and a carrier's landing strip.
    pub runway_exit: [f32; 3],
    pub runway_landing_start: [f32; 3],
    pub runway_landing_end: [f32; 3],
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
    /// A DefaultProductionExitUpdate with UseSpawnRallyPoint and no ProductionUpdate
    /// (the Reinforcement Pad): it produces nothing, but keeps a rally point and lets
    /// the riders its deliveries parachute down leave by its door.
    #[serde(default)]
    pub spawn_rally: bool,
    /// Only a ProductionExitUpdate, no ProductionUpdate (the Reinforcement Pad, the
    /// Stinger Sites without one): an exit interface for spawns and deliveries.
    #[serde(default)]
    pub exit_only: bool,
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
    pub fn hash_state(&self, crc: &mut rgenerals_compat::checksum::Crc) {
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
            if let Some(d) = &p.deck {
                [
                    d.next_cleanup,
                    d.started_production,
                    d.next_allowed_production,
                ]
                .into_iter()
                .for_each(&mut word);
                for i in 0..d.ramp_up.len() {
                    [
                        d.next_launch_wave[i],
                        d.ramp_up_frame[i],
                        d.catapult_frame[i],
                        d.lower_ramp_frame[i],
                        u32::from(d.ramp_up[i]),
                    ]
                    .into_iter()
                    .for_each(&mut word);
                }
                let (kind, a, b) = match d.order {
                    DeckOrder::None => (0, 0, [0.0; 3]),
                    DeckOrder::Guard(p) => (1, 0, p),
                    DeckOrder::AttackPosition(p) => (2, 0, p),
                    DeckOrder::Attack(t) => (3, t, [0.0; 3]),
                    DeckOrder::AttackMove(p) => (4, 0, p),
                    DeckOrder::Idle => (5, 0, [0.0; 3]),
                };
                word(kind);
                word(a);
                b.iter().for_each(|v| word(v.to_bits()));
            }
        }
    }
}
