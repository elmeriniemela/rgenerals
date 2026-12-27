//! Object/module world: ThingFactory::newObject / Object::Object construction order,
//! GameLogic object registration, GameLogic::update's command list and sleepy-update
//! heap, and logicMessageDispatcher -> AIGroup -> AIUpdateInterface for the ported
//! commands. Ported modules run; every other original module is an explicit inert
//! stub whose constructor effects on shared state (wake frames, random draws) are
//! still applied. No scope switches; frozen probes live separately in probe.rs.
use crate::ai::{self, Ai, CommandSource};
use crate::motion::{self, LocoCommand, Motion};
use crate::route::{Footprint, Mover, Pathfinder, Units};
use crate::{Actor, Definitions, Event, RULES, attack, geometry, scheduler};
use rgenerals_compat::numeric::real_to_int_floor;
use rgenerals_compat::{checksum::Crc, random::RandomStreams};
use scheduler::{Handle, Phase, SLEEP_FOREVER, SLEEP_NONE};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub mod ability;
mod assault;
pub mod battle_bus;
mod beacon;
mod button_hunt;
pub mod checkpoint;
mod collide;
mod command;
mod construction;
mod contain;
pub mod cooldown_ocl;
pub mod death;
pub mod demo_trap;
pub mod deploy;
mod deposit;
pub mod flight_deck;
mod group;
pub mod hack;
mod heal;
pub mod hijack;
pub mod railed;
pub mod steering;
pub mod tensile;
mod value_map;
pub use contain::{FirePointState, GarrisonData, GarrisonGun, OverlordData, TransportData};
pub use heal::{AutoFindHealingData, AutoHealData};
pub mod academy;
mod attack_position;
pub mod battle_plan;
pub mod body;
pub mod bonus;
pub mod cleanup;
pub mod countermeasures;
pub mod damage_weapon;
pub mod emp;
pub mod firestorm;
mod firing_tracker;
mod height_die;
pub mod landmark;
pub mod launcher;
mod leaflet;
mod mine_clearing;
pub mod minefield;
mod missile;
pub mod mob;
pub mod neutron;
mod ocl;
pub mod overcharge;
pub mod payload;
mod pilot;
pub mod point_defense;
mod poison;
mod production;
mod projectile;
pub mod railroad;
mod rappel;
mod rebuild;
mod repulsor;
pub mod retaliate;
mod science;
pub mod score;
mod scripts;
mod sell;
mod shroud;
pub mod skirmish_ai;
pub mod slaved;
pub mod spawn;
mod special_power;
pub mod spectre;
mod spy_vision;
mod start;
pub mod stealth;
pub mod stream;
pub mod structure_death;
mod supply;
mod targeting;
pub use targeting::CanAttack;
mod team_scripts;
mod teams;
pub mod topple;
mod triggers;
mod upgrade;
mod veterancy;
mod victory;
pub mod water;
pub mod wave_guide;
pub use body::MapProperties;
pub use collide::CollideConfig;
pub use group::GroupConfig;
pub use projectile::{Barrels, LaunchVariant, ProjectileSpec, System as ProjectileSystem};
pub use retaliate::AiConfig;
pub use shroud::DynamicShroudData;
pub use start::Start;

pub const MODULEINTERFACE_UPDATE: u32 = 0x1;
pub const MODULEINTERFACE_BODY: u32 = 0x20;
/// Bounded like GameLogic's object lookup vector; IDs index it directly.
pub const MAX_OBJECT_ID: u32 = 1 << 20;

/// PartitionManager::getRelativeAngle2D for the turret's target point.
/// `getRelativeAngle2D` from a heading to a 2D offset.
pub fn relative_angle(dx: f32, dy: f32, yaw: f32) -> f32 {
    relative_angle_2d(dx, dy, yaw)
}
fn relative_angle_2d(dx: f32, dy: f32, yaw: f32) -> f32 {
    let distance = (dx * dx + dy * dy).sqrt();
    if distance == 0.0 {
        return 0.0;
    }
    let inverse = 1.0 / distance;
    let (direction_x, direction_y) = (
        rgenerals_compat::numeric::cos(yaw),
        rgenerals_compat::numeric::sin(yaw),
    );
    let (vector_x, vector_y) = (dx * inverse, dy * inverse);
    let cosine = (direction_x * vector_x + direction_y * vector_y).clamp(-1.0, 1.0);
    let value = rgenerals_compat::numeric::acos(cosine);
    if direction_x * vector_y - direction_y * vector_x < 0.0 {
        -value
    } else {
        value
    }
}

#[cfg(test)]
mod turret_angle_tests {
    use super::relative_angle_2d;
    #[test]
    fn partition_relative_angle_matches_the_extracted_source_arithmetic() {
        // C++ getRelativeAngle2D fragment, compiled with float sqrt/cos/sin/acos.
        for (dx, dy, yaw, bits) in [
            (50.0, 0.0, 0.0, 0x0000_0000),
            (0.0, 50.0, 0.0, 0x3fc9_0fdb),
            (-50.0, 0.0, 0.0, 0x4049_0fdb),
            (0.0, -50.0, 0.0, 0xbfc9_0fdb),
            (166.0, 96.0, 0.0, 0x3f06_39e3),
            (166.0, 96.0, 0.5, 0x3cc7_3e53),
        ] {
            assert_eq!(relative_angle_2d(dx, dy, yaw).to_bits(), bits);
        }
    }
}

/// DozerAIUpdateModuleData fields beyond the bored time.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DozerData {
    pub repair_health_percent_per_second: f32,
    pub bored_range: f32,
    /// getBoredRange for a computer player's unit: a DozerAIUpdate's BoredRange times
    /// AIData's AIDozerBoredRadiusModifier; a WorkerAIUpdate's BoredRange unscaled.
    #[serde(default)]
    pub ai_bored_range: f32,
}
/// How a body treats damage that would kill it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub enum BodyLife {
    #[default]
    Normal,
    /// ImmortalBody: never below one hit point.
    Immortal,
    /// HighlanderBody: one hit point left, except from unresistable damage.
    Highlander,
    /// UndeadBody: the killing blow starts a second life with this health and the
    /// ARMORSET_SECOND_LIFE armor set.
    Undead { max_health: f32 },
}
/// CrushDieModuleData's default sound percents.
fn crush_percents() -> [i32; 3] {
    [100; 3]
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ModuleData {
    ActiveBody {
        tag: String,
        max_health: f32,
        initial_health: f32,
        /// HiveStructureBody's PropagateDamageTypesToSlavesWhenExisting.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        hive: Vec<crate::damage_types::DamageType>,
        /// HiveStructureBody's SwallowDamageTypesIfSlavesNotExisting.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        swallow: Vec<crate::damage_types::DamageType>,
        /// SubdualDamageCap, SubdualDamageHealRate (frames) and SubdualDamageHealAmount.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subdual: Option<(f32, u32, f32)>,
        /// ImmortalBody, HighlanderBody or UndeadBody.
        #[serde(default)]
        life: BodyLife,
    },
    /// AIUpdateInterface: the ported main AI state machine subset.
    AiUpdate {
        tag: String,
        /// DozerAIUpdate idle-search period; None for the base AI subclass.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dozer_bored_frames: Option<f32>,
        /// DozerAIUpdate `RepairHealthPercentPerSecond` and `BoredRange`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dozer: Option<DozerData>,
        /// AIUpdateModuleData ForbidPlayerCommands.
        forbid_player_commands: bool,
        /// doLocomotor's sleep while holding position: FOREVER for immobile objects
        /// and locomotors that need no constant calling, else NONE.
        locomotor_sleep: u32,
        /// AIData ForceIdleMSEC in frames.
        force_idle_frames: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mood: Option<ai::Mood>,
        /// TurretAIData of `Turret`, then `AltTurret`.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        turrets: Vec<crate::turret::Data>,
        /// JetAIUpdateModuleData: its update never sleeps.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        jet: Option<JetData>,
        #[serde(default)]
        chinook: Option<ai::chinook::Data>,
        /// HackInternetAIUpdateModuleData.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hack: Option<hack::HackData>,
        /// DeployStyleAIUpdateModuleData.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        deploy: Option<deploy::DeployData>,
        /// AssaultTransportAIUpdate `MembersGetHealedAtLifeRatio`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        assault: Option<f32>,
        /// WanderAIUpdate: an idle object walks off to a random nearby point.
        #[serde(default)]
        wander: bool,
        /// DeliverPayloadAIUpdate: its delivery machine runs before the AI, and it
        /// never sleeps.
        #[serde(default)]
        deliver: bool,
        /// DeliverPayloadAIUpdate's module data as deliverPayloadViaModuleData's
        /// DeliverPayloadData (scripted reinforcements).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        script_delivery: Option<Box<crate::ocl::Delivery>>,
        /// RailedTransportAIUpdate `PathPrefixName`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        railed: Option<String>,
        /// FlightDeckBehavior: the carrier's AI only passes orders to its aircraft.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        flight_deck: bool,
        /// TransportAIUpdate: direct attack orders also go to the passengers.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        transport: bool,
    },
    SlowDeath {
        tag: String,
        data: Arc<death::SlowDeath>,
    },
    DestroyDie {
        tag: String,
        mux: death::DieMux,
    },
    /// CreateCrateDie: the creation-chance draw and the killer tests.
    CrateDie {
        tag: String,
        mux: death::DieMux,
        crates: Vec<death::Crate>,
    },
    /// An upgrade module (`UpgradeMux`): fires once when its triggers are complete.
    Upgrade {
        tag: String,
        trigger: crate::upgrade::Trigger,
        effect: crate::upgrade::Effect,
    },
    /// CreateObjectDie: run an ObjectCreationList when the object dies.
    CreateObjectDie {
        tag: String,
        mux: death::DieMux,
        ocl: String,
        transfer_health: bool,
    },
    /// FireWeaponWhenDeadBehavior with no upgrade trigger.
    FireWeaponWhenDead {
        tag: String,
        starts_active: bool,
        trigger: crate::upgrade::Trigger,
        mux: death::DieMux,
        weapon: String,
    },
    /// BattlePlanUpdate on a Strategy Center.
    BattlePlan {
        tag: String,
        data: battle_plan::Data,
    },
    /// BaseRegenerateUpdate: GameData's percent per frame and delay.
    BaseRegenerate {
        tag: String,
        rate: f32,
        delay: u32,
    },
    /// GrantUpgradeCreate: `UpgradeToGrant` when built (or created built).
    GrantUpgrade {
        tag: String,
        upgrade: String,
    },
    /// LockWeaponCreate: `SlotToLock` is locked permanently when built.
    LockWeapon {
        tag: String,
        slot: usize,
    },
    /// RebuildHoleBehavior: `WorkerObjectName`, `WorkerRespawnDelay`, regen per second.
    RebuildHole {
        tag: String,
        worker: String,
        delay: u32,
        regen: f32,
    },
    /// RebuildHoleExposeDie.
    RebuildHoleExpose {
        tag: String,
        mux: death::DieMux,
        hole: String,
        max_health: f32,
    },
    /// LeafletDropBehavior: DISABLED_EMP for nearby enemy infantry and vehicles. See
    /// docs/AIRCRAFT.md#leaflet-drop.
    LeafletDrop {
        tag: String,
        /// Delay and DisabledDuration in frames.
        delay: u32,
        disabled: u32,
        radius: f32,
    },
    /// HeightDieUpdate: the object dies once it falls below its target height. See
    /// docs/AIRCRAFT.md#payload-delivery.
    HeightDie {
        tag: String,
        /// TargetHeight above the terrain (or bridge deck).
        target_height: f32,
        includes_structures: bool,
        only_moving_down: bool,
        snap_to_ground: bool,
        /// InitialDelay in frames.
        initial_delay: u32,
    },
    /// SpectreGunshipDeploymentUpdate: the Command Center deployment module.
    SpectreDeployment {
        tag: String,
        data: spectre::Deployment,
    },
    SpectreGunship {
        tag: String,
        data: spectre::Data,
    },
    /// HelixContain's separate, non-enclosing portable-structure attachment.
    HelixPortable {
        tag: String,
    },
    /// DeletionUpdate: destroyed (not killed) at its random wake.
    Deletion {
        tag: String,
    },
    /// RailroadBehavior: a train car on the waypoint track. It is a PhysicsBehavior
    /// subclass, but `Object::m_physics` only takes modules named PhysicsBehavior,
    /// so a train has no physics others can push.
    Railroad {
        tag: String,
        data: railroad::Data,
    },
    /// BridgeBehavior: a landmark bridge, its towers and its timed death effects.
    Bridge {
        tag: String,
        data: Box<landmark::Data>,
    },
    /// BridgeTowerBehavior: shares damage and healing with its bridge.
    BridgeTower {
        tag: String,
    },
    /// FireWeaponWhenDamagedBehavior: reaction and continuous weapons by damage state.
    FireWeaponWhenDamaged {
        tag: String,
        data: Box<damage_weapon::Data>,
    },
    /// TensileFormationUpdate: an avalanche chunk (`Enabled`; CrackSound is the
    /// client's).
    TensileFormation {
        tag: String,
        enabled: bool,
    },
    /// FloatUpdate: with `Enabled` (or an OCL's FLOATING disposition) the object
    /// sits on the water surface; the client sway is the game client's.
    Float {
        tag: String,
        enabled: bool,
    },
    /// CommandButtonHuntUpdate: hunts with a script's command button.
    CommandButtonHunt {
        tag: String,
        scan_frames: u32,
        scan_range: f32,
    },
    /// ParticleUplinkCannonUpdate.
    ParticleCannon {
        tag: String,
        data: payload::CannonData,
    },
    /// FlammableUpdate.
    Flammable {
        tag: String,
        data: payload::FlameData,
    },
    /// FireWeaponCollide: fires at what touches it while every RequiredStatus and no
    /// ForbiddenStatus holds; a FireOnce module fires once ever (`m_everFired`).
    FireWeaponCollide {
        tag: String,
        weapon: String,
        required: Vec<String>,
        forbidden: Vec<String>,
        fire_once: bool,
        #[serde(default)]
        ever_fired: bool,
    },
    /// FireSpreadUpdate (runs with its object's FlammableUpdate).
    FireSpread {
        tag: String,
        data: payload::FireSpreadData,
    },
    /// SpecialAbilityUpdate.
    SpecialAbility {
        tag: String,
        data: ability::AbilityData,
    },
    /// StickyBombUpdate: a charge riding its target.
    StickyBomb {
        tag: String,
        data: ability::StickyData,
    },
    /// SlavedUpdate: a drone serving the object that created it.
    Slaved {
        tag: String,
        data: slaved::Data,
    },
    /// OCLUpdate: the list on a timer, or with `FactionTriggered` the controlling
    /// playable side's FactionOCL (side name, list).
    OclUpdate {
        tag: String,
        ocl: String,
        min_delay: u32,
        max_delay: u32,
        at_edge: bool,
        #[serde(default)]
        faction: Option<Vec<(String, String)>>,
    },
    /// A crate's CrateCollide module.
    Crate {
        tag: String,
        data: payload::CrateData,
    },
    /// StealthUpdate.
    Stealth {
        tag: String,
        /// StealthDelay in frames.
        delay: u32,
        /// StealthForbiddenConditions bits.
        forbidden: u32,
        innate: bool,
        /// DisguisesAsTeam and RevealDistanceFromTarget.
        #[serde(default)]
        disguises: bool,
        #[serde(default)]
        reveal_distance: f32,
        /// FriendlyOpacityMin (`getFriendlyOpacity`; presentation).
        #[serde(default = "half")]
        friendly_opacity: f32,
        /// HintDetectableConditions holds IS_FIRING_WEAPON or USING_ABILITY (the
        /// stock statuses).
        #[serde(default)]
        hint_firing: bool,
        #[serde(default)]
        hint_ability: bool,
        /// OrderIdleEnemiesToAttackMeUponReveal.
        #[serde(default)]
        order_idle_attack: bool,
        /// UseRiderStealth: the first rider's stealth rules decide (`calcStealthOwner`).
        #[serde(default)]
        use_rider_stealth: bool,
        /// MoveThresholdSpeed per frame: MOVING forbids stealth above this speed.
        #[serde(default)]
        move_threshold: f32,
        /// DisguiseFX and DisguiseRevealFX (`doFXPos` at the model swap) and
        /// DisguiseTransitionTime and DisguiseRevealTransitionTime in frames.
        #[serde(default)]
        disguise_fx: Option<String>,
        #[serde(default)]
        reveal_fx: Option<String>,
        #[serde(default)]
        transition: u32,
        #[serde(default)]
        reveal_transition: u32,
    },
    /// StealthDetectorUpdate.
    StealthDetector {
        tag: String,
        data: stealth::DetectorData,
    },
    /// PoisonedBehavior: POISON damage repeats (frames).
    Poisoned {
        tag: String,
        interval: u32,
        duration: u32,
    },
    /// FireWeaponUpdate: the weapon at the object's own position.
    FireWeaponUpdate {
        tag: String,
        weapon: String,
        /// ExclusiveWeaponDelay in frames: the object's own shots suppress it this long.
        #[serde(default)]
        exclusive_delay: u32,
    },
    /// SmartBombTargetHomingUpdate: once a delivery hands it a target, the falling bomb
    /// slides toward it each frame by `1 - CourseCorrectionScalar`.
    SmartBombHoming {
        tag: String,
        course_correction: f32,
    },
    /// BunkerBusterBehavior: a missile remembers the AI victim it first had; when it
    /// dies with UpgradeRequired done, the victim's bustable container ejects its
    /// riders hurt by 100 of OccupantDamageWeaponTemplate (or kills them), and
    /// ShockwaveWeaponTemplate fires from the victim (or the missile).
    BunkerBuster {
        tag: String,
        upgrade: Option<String>,
        shockwave: Option<String>,
        occupant_weapon: Option<String>,
        /// DetonationFX (on the victim, else the missile), CrashThroughBunkerFX and
        /// CrashThroughBunkerFXFrequency (frames).
        #[serde(default)]
        detonation_fx: Option<String>,
        #[serde(default)]
        crash_fx: Option<String>,
        #[serde(default = "default_crash_fx_frequency")]
        crash_fx_frequency: u32,
    },
    /// DynamicShroudClearingRangeUpdate: the shroud clearing range grows from zero to
    /// the object's own over GrowTime, holds, then shrinks to FinalVision (frames).
    DynamicShroud {
        tag: String,
        data: shroud::DynamicShroudData,
        /// GridDecalTemplate.
        #[serde(default)]
        grid: RadiusDecalTemplate,
    },
    /// CleanupHazardUpdate: acquire hazards and attack through the unit's weapon.
    CleanupHazard {
        tag: String,
        data: cleanup::Data,
    },
    /// PointDefenseLaserUpdate: shoots down enemy missiles nearby.
    PointDefenseLaser {
        tag: String,
        data: point_defense::PointDefenseData,
    },
    /// CountermeasuresBehavior: flare volleys that divert missiles.
    Countermeasures {
        tag: String,
        data: countermeasures::CountermeasuresData,
    },
    StructureCollapse {
        tag: String,
        data: structure_death::CollapseData,
    },
    StructureTopple {
        tag: String,
        data: structure_death::ToppleData,
    },
    /// ToppleUpdate: a crusher topples the object.
    Topple {
        tag: String,
        data: topple::ToppleData,
    },
    /// PilotFindVehicleUpdate: an idle AI pilot enters a nearby vehicle.
    PilotFindVehicle {
        tag: String,
        scan_frames: u32,
        scan_range: f32,
        min_health: f32,
    },
    /// UpgradeDie: the producer loses `UpgradeToRemove` (the drone it bought).
    UpgradeDie {
        tag: String,
        mux: death::DieMux,
        upgrade: String,
    },
    /// A module with no simulation effect: its only effects are client FX and
    /// particles (FXListDie, TransitionDamageFX without OCLs), drawable model
    /// conditions (RadarUpdate, PreorderCreate, ObjectWeaponStatusHelper) or none
    /// (KeepObjectDie). An update one sleeps forever.
    ClientOnly {
        tag: String,
        name: String,
    },
    /// FXListDie: the DeathFX list played where (and, with OrientToObject, as) the
    /// object dies.
    FxListDie {
        tag: String,
        mux: death::DieMux,
        starts_active: bool,
        trigger: crate::upgrade::Trigger,
        fx: String,
        orient: bool,
    },
    /// EjectPilotDie: the air or ground ObjectCreationList (the pilot).
    EjectPilot {
        tag: String,
        mux: death::DieMux,
        air: Option<String>,
        ground: Option<String>,
    },
    /// VeterancyGainCreate: at least `level` on creation (with the science, if any).
    VeterancyGain {
        tag: String,
        level: u8,
        science: Option<String>,
    },
    /// SpecialPowerCompletionDie: tells the script engine the power completed when a
    /// delivery set this object's creator.
    PowerCompletionDie {
        tag: String,
        mux: death::DieMux,
        power: String,
    },
    /// CrushDie: a crush death crushes the end nearest the crusher (or all of it) and
    /// may sound a car alarm; `sounds` tells which crush types have one and `percents`
    /// their chance.
    CrushDie {
        tag: String,
        mux: death::DieMux,
        sounds: [bool; 3],
        #[serde(default = "crush_percents")]
        percents: [i32; 3],
    },
    /// DamDie: enables every waveguide.
    DamDie {
        tag: String,
        mux: death::DieMux,
    },
    /// WaveGuideUpdate.
    WaveGuide {
        tag: String,
        data: wave_guide::Data,
    },
    DiagnosticSleep {
        tag: String,
        frames: u32,
    },
    /// DumbProjectileBehavior: the ported projectile flight.
    Projectile {
        tag: String,
        data: crate::projectile::Data,
    },
    /// MissileAIUpdate: the ported guided missile.
    Missile {
        tag: String,
        data: crate::missile::Data,
    },
    /// TransportContain: riders enter, regenerate and leave by exit paths.
    Transport {
        tag: String,
        /// Shared: the contain code reads it while it changes the world.
        data: Arc<contain::TransportData>,
    },
    /// ParachuteContain: canopy descent and the rider's release on death.
    Parachute {
        tag: String,
        free_fall_damage_percent: f32,
        damage_percent: f32,
        burned_death: bool,
        mux: death::DieMux,
        #[serde(default)]
        data: payload::ParachuteData,
    },
    /// AutoHealBehavior: healing pulses (an update and upgrade module).
    AutoHeal {
        tag: String,
        data: heal::AutoHealData,
    },
    /// TempWeaponBonusHelper: clears its temporary bonus when it wakes.
    TempWeaponBonus {
        tag: String,
    },
    /// ObjectRepulsorHelper: clears the REPULSOR status when it wakes. `vision` is
    /// the template's VisionRange (the repulsor search range).
    RepulsorHelper {
        tag: String,
        vision: f32,
    },
    /// WeaponBonusUpdate.
    WeaponBonus {
        tag: String,
        data: bonus::WeaponBonusData,
    },
    /// HordeUpdate.
    Horde {
        tag: String,
        data: bonus::HordeData,
    },
    /// PropagandaTowerBehavior.
    PropagandaTower {
        tag: String,
        data: bonus::PropagandaData,
    },
    /// GrantStealthBehavior.
    GrantStealth {
        tag: String,
        data: stealth::GrantData,
    },
    /// MinefieldBehavior: one mine.
    Minefield {
        tag: String,
        data: minefield::MineData,
    },
    /// GenerateMinefieldBehavior (an update, die and upgrade module).
    GenerateMinefield {
        tag: String,
        data: minefield::GeneratorData,
    },
    /// ProjectileStreamUpdate.
    ProjectileStream {
        tag: String,
    },
    /// DemoTrapUpdate.
    /// FireOCLAfterWeaponCooldownUpdate.
    CooldownOcl {
        tag: String,
        data: cooldown_ocl::CooldownOclData,
    },
    DemoTrap {
        tag: String,
        data: demo_trap::DemoTrapData,
    },
    /// MobMemberSlavedUpdate: an Angry Mob member.
    MobMember {
        tag: String,
        data: mob::MobData,
    },
    /// HijackerUpdate: ParachuteName for an airborne vehicle's Hijacker.
    Hijacker {
        tag: String,
        parachute: String,
    },
    /// FirestormDynamicGeometryInfoUpdate.
    Firestorm {
        tag: String,
        data: firestorm::FirestormData,
    },
    /// NeutronMissileUpdate: the Nuke Silo missile's flight.
    NeutronMissile {
        tag: String,
        data: neutron::NeutronMissileData,
    },
    /// NeutronBlastBehavior (a die module).
    NeutronBlast {
        tag: String,
        data: neutron::NeutronBlastData,
    },
    /// MissileLauncherBuildingUpdate.
    MissileLauncher {
        tag: String,
        data: launcher::LauncherData,
    },
    /// EMPUpdate.
    Emp {
        tag: String,
        data: emp::EmpData,
    },
    /// PowerPlantUpdate: RodsExtendTime in frames.
    PowerPlant {
        tag: String,
        extend: u32,
    },
    /// OverchargeBehavior.
    Overcharge {
        tag: String,
        data: overcharge::OverchargeData,
    },
    /// InstantDeathBehavior: its FX lists, OCLs and the choice count of its weapons.
    InstantDeath {
        tag: String,
        mux: death::DieMux,
        fx: Vec<String>,
        ocl: Vec<String>,
        weapons: u32,
    },
    /// PhysicsBehavior: forces and motion from the template's physics definition.
    Physics {
        tag: String,
        /// The module names a BounceSound (`getBounceSound`).
        #[serde(default)]
        bounce: bool,
    },
    /// ProductionUpdate: the producer's queue, doors and exits.
    Production {
        tag: String,
        /// DisabledTypesToProcess holds DISABLED_UNDERPOWERED (the Nuclear Missile
        /// Launcher): production goes on without power.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        underpowered: bool,
    },
    /// Detached, free-willed one-shot SpawnBehavior (one unit through an exit).
    OneShotSpawn {
        tag: String,
        unit: String,
    },
    /// SpawnBehavior: slaves or free-willed units kept up to SpawnNumber.
    Spawner {
        tag: String,
        data: spawn::SpawnData,
    },
    /// SupplyCenterDockUpdate / SupplyWarehouseDockUpdate / RepairDockUpdate.
    Dock {
        tag: String,
        dock: crate::supply::DockKind,
    },
    /// LifetimeUpdate: killed when its random lifetime wakes it.
    Lifetime {
        tag: String,
    },
    /// The FiringTracker helper: forced reloads.
    FiringTracker {
        tag: String,
    },
    /// StatusDamageHelper: clears a STATUS hit's object status when it wakes.
    StatusDamageHelper {
        tag: String,
    },
    /// ParkingPlaceBehavior: parking spaces and runways; its update stays awake.
    ParkingPlace {
        tag: String,
    },
    /// SupplyWarehouseCripplingBehavior: `SelfHealSupression` and `SelfHealDelay`
    /// frames and `SelfHealAmount`.
    WarehouseCrippling {
        tag: String,
        suppression: u32,
        delay: u32,
        amount: f32,
    },
    /// AutoDepositUpdate: `DepositTiming` frames, `DepositAmount`, `InitialCaptureBonus`,
    /// `ActualMoney` and the `UpgradedBoost` (upgrade, amount) pairs.
    /// CheckpointUpdate: the gate opens for near allies while no enemy is near.
    Checkpoint {
        tag: String,
    },
    /// AnimationSteeringUpdate: the turn lean conditions, `MinTransitionTime` frames.
    AnimationSteering {
        tag: String,
        transition: u32,
    },
    /// EnemyNearUpdate: ENEMYNEAR while a seen enemy is in vision range, checked
    /// every `ScanDelayTime` frames.
    EnemyNear {
        tag: String,
        delay: u32,
    },
    AutoDeposit {
        tag: String,
        frames: u32,
        amount: i32,
        capture_bonus: i32,
        actual_money: bool,
        boost: Vec<(String, i32)>,
    },
    /// SpyVisionUpdate: `SpyOnKindof` (None is every kind), driven by its
    /// SpyVisionSpecialPower, or with NeedsUpgrade by its upgrade and SelfPowered by
    /// its own SelfPoweredDuration and SelfPoweredInterval timers (frames).
    SpyVision {
        tag: String,
        kinds: Option<Vec<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        needs_upgrade: Option<crate::upgrade::Trigger>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        self_powered: Option<[u32; 2]>,
    },
    /// AutoFindHealingUpdate: a computer player's hurt idle unit seeks a heal pad.
    AutoFindHealing {
        tag: String,
        data: AutoFindHealingData,
    },
    /// InactiveBody: no damage, and a kill runs the die modules directly.
    InactiveBody {
        tag: String,
    },
    /// AssistedTargetingUpdate: marks the object as free to assist (Patriot).
    AssistedTargeting {
        tag: String,
        clip_size: i32,
        weapon_slot: usize,
    },
    /// TechBuildingBehavior: CAPTURED while a playable side owns it (`model_flags`),
    /// when it plays PulseFX every PulseFXRate frames (no stock building sets one);
    /// dying returns it to the neutral player.
    TechBuilding {
        tag: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pulse_fx: Option<String>,
        #[serde(default)]
        pulse_rate: u32,
    },
    /// An original module that is not ported: constructed and registered, inert.
    /// It records a boundary once it would act (`World::stub_reached`).
    Stub {
        tag: String,
        name: String,
    },
    /// An original module whose behavior a world system ports from the template's
    /// data (special powers, production exits, supply registration, payloads,
    /// parachutes, crushing): the module itself only keeps its constructor effects
    /// and its place in the update order, and its update sleeps forever.
    Delegated {
        tag: String,
        name: String,
        role: Delegate,
    },
}
/// What the world reads a `Delegated` module for; host-projected ones are `Data`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Delegate {
    /// Template data the host projects into a world system.
    Data,
    /// `SquishCollide`: the object can be crushed (`objects/collide.rs`).
    SquishCollide,
}
impl ModuleData {
    pub fn tag(&self) -> &str {
        match self {
            Self::ActiveBody { tag, .. }
            | Self::AiUpdate { tag, .. }
            | Self::SlowDeath { tag, .. }
            | Self::DestroyDie { tag, .. }
            | Self::CrateDie { tag, .. }
            | Self::Upgrade { tag, .. }
            | Self::CreateObjectDie { tag, .. }
            | Self::FireWeaponWhenDead { tag, .. }
            | Self::FireWeaponUpdate { tag, .. }
            | Self::PointDefenseLaser { tag, .. }
            | Self::CleanupHazard { tag, .. }
            | Self::SmartBombHoming { tag, .. }
            | Self::DynamicShroud { tag, .. }
            | Self::BunkerBuster { tag, .. }
            | Self::PilotFindVehicle { tag, .. }
            | Self::Topple { tag, .. }
            | Self::StructureCollapse { tag, .. }
            | Self::StructureTopple { tag, .. }
            | Self::Countermeasures { tag, .. }
            | Self::Poisoned { tag, .. }
            | Self::Stealth { tag, .. }
            | Self::OclUpdate { tag, .. }
            | Self::Slaved { tag, .. }
            | Self::SpecialAbility { tag, .. }
            | Self::StickyBomb { tag, .. }
            | Self::Flammable { tag, .. }
            | Self::FireSpread { tag, .. }
            | Self::FireWeaponCollide { tag, .. }
            | Self::GrantUpgrade { tag, .. }
            | Self::LockWeapon { tag, .. }
            | Self::Deletion { tag }
            | Self::Float { tag, .. }
            | Self::Railroad { tag, .. }
            | Self::Bridge { tag, .. }
            | Self::BridgeTower { tag }
            | Self::FireWeaponWhenDamaged { tag, .. }
            | Self::TensileFormation { tag, .. }
            | Self::LeafletDrop { tag, .. }
            | Self::HeightDie { tag, .. }
            | Self::SpectreDeployment { tag, .. }
            | Self::SpectreGunship { tag, .. }
            | Self::HelixPortable { tag }
            | Self::CommandButtonHunt { tag, .. }
            | Self::RebuildHole { tag, .. }
            | Self::RebuildHoleExpose { tag, .. }
            | Self::ParticleCannon { tag, .. }
            | Self::BaseRegenerate { tag, .. }
            | Self::BattlePlan { tag, .. }
            | Self::Crate { tag, .. }
            | Self::StealthDetector { tag, .. }
            | Self::UpgradeDie { tag, .. }
            | Self::DamDie { tag, .. }
            | Self::WaveGuide { tag, .. }
            | Self::PowerCompletionDie { tag, .. }
            | Self::CrushDie { tag, .. }
            | Self::ClientOnly { tag, .. }
            | Self::FxListDie { tag, .. }
            | Self::EjectPilot { tag, .. }
            | Self::VeterancyGain { tag, .. }
            | Self::DiagnosticSleep { tag, .. }
            | Self::Projectile { tag, .. }
            | Self::Missile { tag, .. }
            | Self::AutoHeal { tag, .. }
            | Self::Transport { tag, .. }
            | Self::Parachute { tag, .. }
            | Self::InstantDeath { tag, .. }
            | Self::Physics { tag, .. }
            | Self::OneShotSpawn { tag, .. }
            | Self::Spawner { tag, .. }
            | Self::Production { tag, .. }
            | Self::Dock { tag, .. }
            | Self::Lifetime { tag }
            | Self::FiringTracker { tag }
            | Self::StatusDamageHelper { tag }
            | Self::TempWeaponBonus { tag }
            | Self::RepulsorHelper { tag, .. }
            | Self::WeaponBonus { tag, .. }
            | Self::Horde { tag, .. }
            | Self::Overcharge { tag, .. }
            | Self::PowerPlant { tag, .. }
            | Self::ProjectileStream { tag }
            | Self::Emp { tag, .. }
            | Self::MissileLauncher { tag, .. }
            | Self::NeutronBlast { tag, .. }
            | Self::NeutronMissile { tag, .. }
            | Self::Firestorm { tag, .. }
            | Self::Hijacker { tag, .. }
            | Self::MobMember { tag, .. }
            | Self::DemoTrap { tag, .. }
            | Self::CooldownOcl { tag, .. }
            | Self::PropagandaTower { tag, .. }
            | Self::GrantStealth { tag, .. }
            | Self::Minefield { tag, .. }
            | Self::GenerateMinefield { tag, .. }
            | Self::ParkingPlace { tag }
            | Self::AutoFindHealing { tag, .. }
            | Self::SpyVision { tag, .. }
            | Self::AutoDeposit { tag, .. }
            | Self::Checkpoint { tag }
            | Self::AnimationSteering { tag, .. }
            | Self::EnemyNear { tag, .. }
            | Self::WarehouseCrippling { tag, .. }
            | Self::InactiveBody { tag }
            | Self::AssistedTargeting { tag, .. }
            | Self::TechBuilding { tag, .. }
            | Self::Stub { tag, .. }
            | Self::Delegated { tag, .. } => tag,
        }
    }
}
/// Constructor side effects on shared deterministic state, in source order.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case", deny_unknown_fields)]
pub enum ConstructStep {
    /// setWakeFrame(obj, delay) with the phase virtual-dispatched in that constructor.
    Wake {
        phase: Phase,
        delay: u32,
    },
    /// setWakeFrame(obj, UPDATE_SLEEP(GameLogicRandomValue(lo, hi))); `at_least_one`
    /// is the calcSleepDelay clamp.
    WakeRandom {
        phase: Phase,
        lo: i32,
        hi: i32,
        at_least_one: bool,
    },
    LogicInt {
        lo: i32,
        hi: i32,
    },
    LogicReal {
        lo: f32,
        hi: f32,
    },
    ClientReal {
        lo: f32,
        hi: f32,
    },
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleSpec {
    pub data: ModuleData,
    pub interfaces: u32,
    pub phase: Phase,
    #[serde(default)]
    pub construct: Vec<ConstructStep>,
    /// onObjectCreated effects of stub modules (e.g. a stub AI entering AIIdleState).
    #[serde(default)]
    pub created: Vec<ConstructStep>,
    /// Object::Object helper module, created before template behaviors.
    #[serde(default)]
    pub helper: bool,
}
fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawData {
    /// W3DModelDrawModuleData::m_animationsRequirePower (default true).
    #[serde(default = "draw_requires_power")]
    pub animations_require_power: bool,
    /// W3DModelDraw projectile feedback, indexed by WeaponSlotType.
    #[serde(default)]
    pub projectile_feedback: [bool; 3],
    #[serde(default)]
    pub recoil: DrawRecoil,
    #[serde(default)]
    pub animated_particles: bool,
    /// W3DModelDrawModuleData::m_minLODRequired (StaticGameLODLevel, LOW = 0).
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub min_lod: u8,
    pub model: String,
    pub primary_animation: Option<String>,
    pub primary_mode: Option<String>,
    /// Plain FIRING_A rather than the broader USING_WEAPON_A condition.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub primary_firing_only: bool,
    /// BETWEEN_FIRING_SHOTS_A may finish this animation's TransitionKey.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub primary_finish_between: bool,
    /// ConditionState MOVING: clip and its DistanceCovered (W3DAnimationInfo).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moving_animation: Option<(String, f32)>,
    /// DefaultConditionState's first IdleAnimation or Animation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_animation: Option<String>,
    /// ConditionState REALLYDAMAGED's and RUBBLE's Model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damaged_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rubble_model: Option<String>,
    /// Bounded DYING ONCE clip preview; full Drawable random matching is deferred.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dying_animation: Option<String>,
    /// Every ConditionState in order: its condition flag sets (AliasConditionState
    /// lines add sets) and Model (inherited from DefaultConditionState when absent),
    /// for `W3DModelDrawModuleData::findBestInfo`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub condition_models: Vec<ConditionModel>,
    /// TransitionState entries, separate from ordinary condition matching.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transitions: Vec<ConditionModel>,
    /// IgnoreConditionStates: flags cleared before matching.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ignore_conditions: Vec<String>,
    /// The default condition state's Turret and TurretPitch bones with
    /// TurretArtAngle and TurretArtPitch (radians).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turret: Option<DrawTurret>,
    /// W3DSupplyDrawModuleData::m_supplyBonePrefix.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supply_bone_prefix: Option<String>,
    /// W3DTruckDraw or W3DTankDraw module data (client presentation only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vehicle: Option<DrawVehicle>,
    /// W3DDependencyModelDrawModuleData::m_attachToDrawableBoneInContainer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attach_bone: Option<String>,
    /// W3DModelDrawModuleData::m_attachToDrawableBone (lowercase): a further module
    /// drawn offset by that bone's pristine translation in the drawable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attach_to_bone: Option<String>,
    /// W3DScienceModelDrawModuleData::m_requiredScience.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required_science: Option<String>,
    /// The template's `Scale` (ThingTemplate::m_assetScale), each drawable's initial
    /// instance scale.
    #[serde(default = "unit_scale")]
    pub asset_scale: f32,
    /// W3DModelDrawModuleData::m_okToChangeModelColor: a later indicator color
    /// (`replaceIndicatorColor`) recolors the model; without it the model keeps the
    /// house color it was made with.
    #[serde(default)]
    pub ok_to_change_color: bool,
}
fn unit_scale() -> f32 {
    1.0
}
fn draw_requires_power() -> bool {
    true
}
/// A `RadiusDecalTemplate`, client presentation only: InGameUI's radius cursors and
/// the decals SpectreGunshipUpdate, DeliverPayloadAIUpdate and
/// DynamicShroudClearingRangeUpdate create.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RadiusDecalTemplate {
    /// `Texture`, lower case with the `.tga` the decal texture loads (empty: none).
    pub texture: String,
    /// `OpacityMin`, `OpacityMax` and `OpacityThrobTime` in frames.
    pub opacity: [f32; 2],
    pub throb: u32,
    /// `Color` as R, G, B; `None` (0) takes the owner's player color.
    pub color: Option<[u8; 3]>,
    /// `OnlyVisibleToOwningPlayer`.
    pub owner_only: bool,
    /// `Style` SHADOW_ADDITIVE_DECAL (else SHADOW_ALPHA_DECAL).
    pub additive: bool,
}
impl Default for RadiusDecalTemplate {
    fn default() -> Self {
        Self {
            texture: String::new(),
            opacity: [1.0, 1.0],
            throb: 0,
            color: None,
            owner_only: false,
            additive: false,
        }
    }
}
/// One live `RadiusDecal`: its template, owner, position and radius, and the opacity
/// its creator set (`None`: `RadiusDecal::update` throbs it).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RadiusDecal<'a> {
    pub template: &'a RadiusDecalTemplate,
    pub owner: u32,
    pub position: [f32; 3],
    pub radius: f32,
    pub opacity: Option<f32>,
    /// The frame its throb was last updated: a dead Spectre's decals stop updating
    /// and keep the opacity of the frame it died (None: this frame).
    pub frame: Option<u32>,
}
impl Default for DrawData {
    fn default() -> Self {
        Self {
            animations_require_power: true,
            projectile_feedback: [false; 3],
            recoil: DrawRecoil::default(),
            animated_particles: false,
            min_lod: 0,
            model: String::new(),
            primary_animation: None,
            primary_mode: None,
            primary_firing_only: false,
            primary_finish_between: false,
            moving_animation: None,
            idle_animation: None,
            damaged_model: None,
            rubble_model: None,
            dying_animation: None,
            condition_models: vec![],
            transitions: vec![],
            ignore_conditions: vec![],
            turret: None,
            supply_bone_prefix: None,
            vehicle: None,
            attach_bone: None,
            attach_to_bone: None,
            required_science: None,
            asset_scale: 1.0,
            ok_to_change_color: false,
        }
    }
}
/// The truck and tank draw modules' fields; only the client reads them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum DrawVehicle {
    /// W3DTruckDrawModuleData (also W3DOverlordTruckDraw and W3DPoliceCarDraw).
    Truck(Box<DrawTruck>),
    /// W3DTankDrawModuleData (also W3DOverlordTankDraw).
    Tank(DrawTank),
    /// W3DTankTruckDrawModuleData: a truck's tires and emitters with tank treads.
    TankTruck(Box<DrawTruck>, DrawTank),
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DrawTruck {
    /// `Dust`, `DirtSpray` and `PowerslideSpray` particle systems.
    pub dust: String,
    pub dirt: String,
    pub powerslide: String,
    /// Left/right tire bones: front, rear, mid front, mid rear and mid mid.
    pub tires: [[String; 2]; 5],
    /// `TireRotationMultiplier`.
    pub rotation: f32,
    /// `PowerslideRotationAddition`.
    pub powerslide_rotation: f32,
    /// W3DPoliceCarDraw: the flashing lights' clip and dynamic light.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub police: bool,
    /// `CabBone` and `TrailerBone` (read only with a cab bone).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cab: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub trailer: String,
    /// `CabRotationMultiplier`, `TrailerRotationMultiplier` and `RotationDamping`.
    pub cab_rotation: f32,
    pub trailer_rotation: f32,
    pub damping: f32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DrawTank {
    /// `TreadDebrisLeft` and `TreadDebrisRight`.
    pub debris: [String; 2],
    /// `TreadAnimationRate` (texture widths per frame).
    pub rate: f32,
    pub pivot_fraction: f32,
    pub drive_fraction: f32,
}
/// The W3DTankDrawModuleData constructor's defaults.
impl Default for DrawTank {
    fn default() -> Self {
        Self {
            debris: ["TrackDebrisDirtLeft".into(), "TrackDebrisDirtRight".into()],
            rate: 0.0,
            pivot_fraction: 0.6,
            drive_fraction: 0.3,
        }
    }
}
/// W3DModelDraw's client recoil distances and per-frame rates.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DrawRecoil {
    pub initial: f32,
    pub maximum: f32,
    pub damping: f32,
    pub settle: f32,
}
impl Default for DrawRecoil {
    fn default() -> Self {
        Self {
            initial: 2.0,
            maximum: 3.0,
            damping: 0.4,
            settle: 0.065,
        }
    }
}
/// Ported Object::isDisabledByType flags at a simulation frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DisabledTypes {
    pub underpowered: bool,
    /// DISABLED_SCRIPT_UNDERPOWERED (tinted like any disable).
    pub script_underpowered: bool,
    /// DISABLED_SCRIPT_DISABLED (setDisabled leaves the tint alone).
    pub script_disabled: bool,
    pub hacked: bool,
    pub paralyzed: bool,
    pub emp: bool,
    pub subdued: bool,
    pub unmanned: bool,
}
/// Object::m_scriptStatus bits a map object's properties or a script set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct ScriptStatus {
    pub disabled: bool,
    pub unpowered: bool,
    pub unsellable: bool,
    pub targetable: bool,
}
/// One `ModelConditionInfo` for model selection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ConditionModel {
    /// `m_conditionsYesVec`: the state's flag sets.
    pub flags: Vec<Vec<String>>,
    pub model: String,
    /// `m_hideShowVec`: lowercase sub-object names and whether they are hidden.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hide_show: Vec<(String, bool)>,
    /// Lowercase WeaponLaunchBone prefixes and optional WeaponHideShowBone names.
    pub projectile_launch: [String; 3],
    pub projectile_hide_show: [String; 3],
    pub fire_fx: [String; 3],
    pub recoil: [String; 3],
    pub muzzle: [String; 3],
    pub particles: Vec<(String, String)>,
    pub animations: Vec<DrawAnimation>,
    pub animation_mode: String,
    pub animation_flags: Vec<String>,
    pub speed_factor: [f32; 2],
    pub transition_key: Option<String>,
    pub finish_key: Option<String>,
    pub transition: Option<(String, String)>,
    /// The state's own Turret and TurretPitch bones and art angles
    /// (`ModelConditionInfo::m_turrets[0]`), inherited from the default state.
    #[serde(default, skip_serializing_if = "DrawTurret::is_none")]
    pub turret: DrawTurret,
    /// AltTurret, AltTurretPitch and their art angles (`m_turrets[1]`, TURRET_ALT).
    #[serde(default, skip_serializing_if = "DrawTurret::is_none")]
    pub alt_turret: DrawTurret,
}
impl Default for ConditionModel {
    fn default() -> Self {
        Self {
            flags: vec![],
            model: String::new(),
            hide_show: vec![],
            projectile_launch: Default::default(),
            projectile_hide_show: Default::default(),
            fire_fx: Default::default(),
            recoil: Default::default(),
            muzzle: Default::default(),
            particles: vec![],
            animations: vec![],
            animation_mode: "ONCE".into(),
            animation_flags: vec![],
            speed_factor: [1.0; 2],
            transition_key: None,
            finish_key: None,
            transition: None,
            turret: DrawTurret::default(),
            alt_turret: DrawTurret::default(),
        }
    }
}
/// `W3DAnimationInfo`; repeated entries encode INI random-choice weighting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawAnimation {
    pub name: String,
    pub idle: bool,
    pub distance: f32,
}
/// `ModelConditionInfo::TurretInfo` of the main turret.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawTurret {
    pub angle_bone: Option<String>,
    pub pitch_bone: Option<String>,
    pub art_angle: f32,
    pub art_pitch: f32,
}
impl DrawTurret {
    pub fn is_none(&self) -> bool {
        self.angle_bone.is_none() && self.pitch_bone.is_none()
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct ThingTemplate {
    pub name: String,
    /// `m_weaponTemplateSets` in INI order; objects pick one by their WeaponSetFlags.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weapon_sets: Vec<crate::weapon_set::SetSpec>,
    /// `m_armorTemplateSets` in INI order; bodies pick one by their ArmorSetFlags.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub armor_sets: Vec<crate::armor::SetSpec>,
    /// Behavior array in Object::Object order: helpers first, then template modules.
    pub modules: Vec<ModuleSpec>,
    /// ThingFactory::newObject picks one of these (logic random) when present.
    #[serde(default)]
    pub build_variations: Vec<String>,
    /// UnitSpecificFX (`getPerUnitFX`): the FX list a code name plays for this unit.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub unit_fx: BTreeMap<String, String>,
    /// ObjectReskin's original template (`m_reskinnedFrom`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reskinned_from: Option<String>,
    /// KindOf names the ported logic tests.
    #[serde(default)]
    pub kind_of: Vec<String>,
    /// ExperienceValue / ExperienceRequired of a trainable template.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub experience: Option<crate::veterancy::Experience>,
    /// A StealthUpdate with InnateStealth sets OBJECT_STATUS_CAN_STEALTH.
    #[serde(default)]
    pub can_stealth: bool,
    /// TransportSlotCount (`getRawTransportSlotCount`).
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub transport_slots: i32,
    /// `CrusherLevel` and `CrushableLevel` (ThingTemplate defaults 0 and 255).
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub crusher_level: i32,
    #[serde(default = "uncrushable")]
    pub crushable_level: i32,
    /// FenceWidth: Pathfinder::classifyFence footprints.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fence_width: f32,
    /// VisionRange (the template default; `Object::setVisionRange` changes override it).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub vision_range: f32,
    /// FenceXOffset.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fence_x_offset: f32,
    /// EnterGuard and HijackGuard: guarding enters (or hijacks) instead of attacking.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub enter_guard: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hijack_guard: bool,
    pub draw: Option<DrawData>,
    /// A parachutist's PARA_MAN bone (pristine, default model), else the geometry's
    /// height above its position (`ParachuteContain::updateBonePositions`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub para_man: Option<[f32; 3]>,
}
impl ThingTemplate {
    pub fn is_kind_of(&self, kind: &str) -> bool {
        self.kind_of.iter().any(|k| k == kind)
    }
    /// `ThingTemplate::isEquivalentTo`: the same template, a reskin of the other (or
    /// both of one original), or a build variation of the other.
    pub fn is_equivalent_to(&self, other: &ThingTemplate) -> bool {
        let variation = |a: &ThingTemplate, b: &ThingTemplate| {
            a.build_variations
                .iter()
                .any(|v| v.eq_ignore_ascii_case(&b.name))
        };
        self.name == other.name
            || self.reskinned_from.as_deref() == Some(other.name.as_str())
            || other.reskinned_from.as_deref() == Some(self.name.as_str())
            || (self.reskinned_from.is_some() && self.reskinned_from == other.reskinned_from)
            || variation(self, other)
            || variation(other, self)
    }
    /// `findWeaponTemplateSet`: the set an object with `flags` uses.
    pub fn weapon_set(&self, flags: u32) -> Option<usize> {
        crate::weapon_set::best_match(self.weapon_sets.iter().map(|s| s.conditions), flags)
    }
    /// `findArmorTemplateSet`: the set a body with `flags` uses.
    pub fn armor_set(&self, flags: u32) -> Option<usize> {
        crate::weapon_set::best_match(self.armor_sets.iter().map(|s| s.conditions), flags)
    }
    /// The weapons of weapon set `set` (an object's current one).
    pub fn weapons(&self, set: Option<usize>) -> Option<&Definitions> {
        self.weapon_sets.get(set?)?.definitions.as_ref()
    }
    /// The armor of armor set `set`.
    pub fn armor(&self, set: Option<usize>) -> Option<&crate::armor::ArmorTable> {
        self.armor_sets.get(set?)?.armor.as_ref()
    }
    /// The weapons an object of this template starts with (no set flags).
    pub fn default_weapons(&self) -> Option<&Definitions> {
        self.weapons(self.weapon_set(0))
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AimInputs {
    pub relative_angle: f32,
    pub aim_delta: f32,
    pub preventing_aim: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    /// Explicit setup identity; omitted IDs come from GameLogic::allocateObjectID.
    #[serde(default)]
    pub id: Option<u32>,
    pub player: u32,
    pub unit: String,
    pub position: [f32; 3],
    /// Initial orientation (Object::setOrientation), radians.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub angle: f32,
    /// Explicit setup provider until original locomotor/turret facing is ported.
    pub aim_inputs: AimInputs,
    /// None means all template modules; a subset is privileged diagnostic setup.
    /// Object helpers are always created.
    pub module_tags: Option<Vec<String>>,
    /// The team to join (a map object's validated owner team); None joins the
    /// player's default team. Requires host players.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
}
fn is_zero(v: &f32) -> bool {
    *v == 0.0
}
fn is_zero_i32(v: &i32) -> bool {
    *v == 0
}
/// `NUM_HOTKEY_SQUADS`.
pub const NUM_HOTKEY_SQUADS: usize = 10;
/// The ported GameMessage types (logicMessageDispatcher cases).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Message {
    /// MSG_DOZER_CONSTRUCT, template ID resolved to its catalog name by the host.
    DozerConstruct {
        unit: String,
        position: [f32; 3],
        angle: f32,
    },
    /// MSG_RESUME_CONSTRUCTION.
    ResumeConstruction { target: u32 },
    /// MSG_DOZER_CANCEL_CONSTRUCT: target is the single selected structure.
    DozerCancelConstruct,
    /// MSG_CREATE_SELECTED_GROUP: argument 0 is "create new group", then object IDs.
    CreateSelectedGroup { new_group: bool, objects: Vec<u32> },
    /// MSG_DESTROY_SELECTED_GROUP: clear the selection.
    DestroySelectedGroup,
    /// MSG_CREATE_TEAM0..9 (Ctrl+digit): `Player::processCreateTeamGameMessage` empties
    /// the hotkey squad and moves each found object into it from any other squad.
    CreateTeam { hotkey: usize, objects: Vec<u32> },
    /// MSG_SELECT_TEAM0..9: `processSelectTeamGameMessage` replaces the selection with
    /// the squad's selectable objects.
    SelectTeam { hotkey: usize },
    /// MSG_ADD_TEAM0..9: `processAddTeamGameMessage` appends them.
    AddTeam { hotkey: usize },
    /// MSG_REMOVE_FROM_SELECTED_GROUP: deselect these objects.
    RemoveFromSelectedGroup { objects: Vec<u32> },
    /// MSG_PURCHASE_SCIENCE.
    PurchaseScience { science: String },
    /// MSG_DO_SPECIAL_POWER: the source object, else the selected group.
    /// `option`: the button's OPTION_ONE..THREE (1..3), 0 for none.
    DoSpecialPower {
        power: String,
        source: Option<u32>,
        #[serde(default)]
        option: u8,
    },
    /// MSG_DO_SPECIAL_POWER_AT_LOCATION.
    DoSpecialPowerAtLocation {
        power: String,
        position: [f32; 3],
        angle: f32,
        source: Option<u32>,
    },
    /// MSG_DO_SPECIAL_POWER_AT_OBJECT.
    DoSpecialPowerAtObject {
        power: String,
        target: u32,
        source: Option<u32>,
    },
    /// MSG_DO_ATTACK_OBJECT.
    DoAttackObject { target: u32 },
    /// MSG_DO_FORCE_ATTACK_OBJECT: attack any object, friend or foe.
    DoForceAttackObject { target: u32 },
    /// MSG_DO_SPECIAL_POWER_OVERRIDE_DESTINATION.
    DoSpecialPowerOverrideDestination {
        power: String,
        position: [f32; 3],
        source: Option<u32>,
    },
    /// MSG_DO_FORCE_ATTACK_GROUND.
    DoForceAttackGround { position: [f32; 3] },
    /// MSG_DO_MOVETO.
    DoMoveTo { position: [f32; 3] },
    /// MSG_DO_SALVAGE: a right click on a salvage crate with a SALVAGER selected moves
    /// the group to the crate exactly as MSG_DO_MOVETO does.
    DoSalvage { position: [f32; 3] },
    /// MSG_ADD_WAYPOINT: waypoint mode (Alt held) appends to each member's path.
    AddWaypoint { position: [f32; 3] },
    /// MSG_DO_ATTACKMOVETO.
    DoAttackMoveTo { position: [f32; 3] },
    /// MSG_DO_GUARD_POSITION: argument 1 is the `GuardMode` (0 normal, 1 without
    /// pursuit, 2 flying units only).
    DoGuardPosition { position: [f32; 3], mode: u8 },
    /// MSG_DO_GUARD_OBJECT: guard the object in that `GuardMode`.
    DoGuardObject { target: u32, mode: u8 },
    /// MSG_SELL: the selected structures.
    Sell,
    /// MSG_DO_CHEER (MSG_META_ALL_CHEER in a network game): the selected group cheers.
    DoCheer,
    /// MSG_TOGGLE_OVERCHARGE: the selected group's reactors.
    ToggleOvercharge,
    /// MSG_DO_REPAIR: the selected group repairs a structure (one dozer does it).
    DoRepair { target: u32 },
    /// MSG_DO_STOP.
    DoStop,
    /// MSG_DO_SCATTER: the selected group steps away from its center.
    DoScatter,
    /// MSG_CREATE_FORMATION: the selected group keeps its offsets (or drops them).
    CreateFormation,
    /// MSG_ENTER: the selected group enters a transport.
    Enter { target: u32 },
    /// MSG_EVACUATE: selected containers order their riders out.
    Evacuate,
    /// MSG_EXECUTE_RAILED_TRANSPORT: selected railed transports start their next leg.
    ExecuteRailedTransport,
    /// MSG_COMBAT_DROP: selected transports rappel eligible passengers.
    CombatDrop {
        target: Option<u32>,
        position: [f32; 3],
    },
    /// MSG_INTERNET_HACK: the selected Hackers start hacking.
    InternetHack,
    /// MSG_ENABLE_RETALIATION_MODE: the sending player's logical retaliation mode
    /// (`Player::setLogicalRetaliationModeEnabled`), which its client posts once a
    /// second while its option differs (`Player::update`).
    EnableRetaliationMode { enabled: bool },
    /// MSG_DOCK: the selected group docks with a supply warehouse or center.
    Dock { target: u32 },
    /// MSG_GET_REPAIRED: the selected vehicles dock at a repair pad.
    GetRepaired { target: u32 },
    /// MSG_GET_HEALED: the selected infantry enter a heal pad.
    GetHealed { target: u32 },
    /// MSG_EXIT: `object` leaves the single selected container.
    Exit { object: u32 },
    /// MSG_SWITCH_WEAPONS: the selected group locks a weapon slot until switched again.
    SwitchWeapons { slot: usize },
    /// MSG_SET_MINE_CLEARING_DETAIL: a USES_MINE_CLEARING_WEAPONSET button gives the
    /// selected group its mine-clearing weapon set.
    SetMineClearingDetail,
    /// MSG_DO_WEAPON_AT_LOCATION / MSG_DO_WEAPON_AT_OBJECT: lock a slot until the attack
    /// ends, then attack with at most `max_shots` shots.
    DoWeaponAtLocation {
        slot: usize,
        position: [f32; 3],
        max_shots: i32,
    },
    DoWeaponAtObject {
        slot: usize,
        target: u32,
        max_shots: i32,
    },
    /// MSG_DO_WEAPON: a target-less FIRE_WEAPON button (the Bomb Truck's Detonate
    /// Now): lock the slot, then each member attacks its own location.
    DoWeapon { slot: usize, max_shots: i32 },
    /// MSG_QUEUE_UNIT_CREATE: template ID resolved to its catalog name by the host.
    QueueUnitCreate { unit: String, production_id: u32 },
    /// MSG_CANCEL_UNIT_CREATE.
    CancelUnitCreate { production_id: u32 },
    /// MSG_QUEUE_UPGRADE: every selected producer that can research it tries to queue it.
    QueueUpgrade { upgrade: String },
    /// MSG_CANCEL_UPGRADE: the single selected producer.
    CancelUpgrade { upgrade: String },
    /// MSG_SET_RALLY_POINT: object ID and location argument; no selection involved.
    SetRallyPoint { object: u32, position: [f32; 3] },
    /// MSG_SELF_DESTRUCT: a quitting LAN player (`exitQuitMenu`) or a surrender
    /// (`transfer`), or the network's DestroyPlayer (not `transfer`).
    SelfDestruct { transfer: bool },
    /// MSG_PLACE_BEACON (ButtonPlaceBeacon, then a click on the terrain).
    PlaceBeacon { position: [f32; 3] },
    /// MSG_REMOVE_BEACON (ButtonDeleteBeacon or the REMOVE_BEACON key).
    RemoveBeacon,
    /// MSG_SET_BEACON_TEXT (EditBeaconText's GEM_EDIT_DONE).
    SetBeaconText { text: String },
    /// MSG_SET_REPLAY_CAMERA (LookAtTranslator with SaveCameraInReplays): the
    /// player's view location for a replay's observer to follow; the logic ignores it.
    SetReplayCamera {
        target: [f32; 3],
        yaw: f32,
        pitch: f32,
        zoom: f32,
    },
}
/// One recorded command-list entry, executed on `tick` for player index `player`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageRecord {
    pub tick: u32,
    pub player: u32,
    pub message: Message,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainSetup {
    pub map: String,
    #[serde(default)]
    pub active_boundary: usize,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub schema_version: u32,
    pub rules: String,
    pub seed: u32,
    pub tick_limit: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terrain: Option<TerrainSetup>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub construction: Option<crate::construction::Setup>,
    /// Multiplayer victory conditions (VICTORY_NOBUILDINGS) and player defeat.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub victory: bool,
    /// Spawn the terrain map's ObjectsList before `objects` (host-prepared).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub map_objects: bool,
    pub objects: Vec<Setup>,
    pub messages: Vec<MessageRecord>,
    /// Players and teams the host derived for a skirmish (never read from JSON).
    #[serde(skip)]
    pub players: Option<crate::players::Registry>,
}
/// Object::adjustModelConditionForWeaponStatus / WeaponSetConditionType.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
pub enum WeaponCondition {
    #[default]
    None,
    Firing,
    Between,
    Reloading,
    PreAttack,
}
fn default_crash_fx_frequency() -> u32 {
    4
}
fn no_lift(z: &f32) -> bool {
    *z == 0.0
}
#[derive(Debug, Clone, Default, Serialize, serde::Deserialize)]
pub struct Conditions {
    pub attacking: bool,
    pub aiming: bool,
    pub firing: bool,
    pub using_primary: bool,
    pub primary_shot: bool,
    pub between_primary: bool,
    /// Published per-slot weapon draw conditions, independent of client animation.
    pub weapons: [WeaponCondition; 3],
    /// Remaining Weapon::getPreAttackFinishedFrame delay when PRE_ATTACK is selected.
    pub pre_attack_frames: Option<u32>,
    #[serde(default)]
    pub dying: bool,
    pub constructing: bool,
    /// PowerPlantUpdate's MODELCONDITION_POWER_PLANT_UPGRADING and UPGRADED.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub power_plant_upgrading: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub power_plant_upgraded: bool,
    /// MODELCONDITION_BURNED: a neutron scorch blast reached it, or a burned tree's
    /// stump.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub burned: bool,
    /// MODELCONDITION_FRONTCRUSHED and BACKCRUSHED, set by CrushDie.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub front_crushed: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub back_crushed: bool,
    /// JetAIUpdate's published pre-base-AI exhaust predicate.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub jet_exhaust: bool,
    /// JetAIUpdate's drawable instance matrix: a local Z lift up to MinHeight.
    #[serde(default, skip_serializing_if = "no_lift")]
    pub instance_z: f32,
    /// JetAIUpdate/SpectreGunshipUpdate friend_enableAfterburners events.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub jet_afterburner: bool,
    /// HelicopterSlowDeathUpdate's ground-impact state.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub special_damaged: bool,
    /// Spectre's orbit opens the gun door; insertion/departure closes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spectre_door_open: Option<bool>,
    /// DeliveringState opens the payload doors; its onExit closes them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery_door_open: Option<bool>,
    /// BaikonurLaunchPower's DOOR_1_OPENING, never cleared.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub launch_door_open: bool,
    /// RailedTransportDockUpdate's MOVING while it pulls a docker in or pushes a rider
    /// out, cleared on arrival.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dock_moving: bool,
    /// TransportContain's first/last rider transitions (not generic OpenContain).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub loaded: bool,
    /// OpenContain's exit-door countdown; closing remains set after expiry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contain_door_open: Option<bool>,
    /// AIRappelState entry/exit, including interrupted combat drops.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rappelling: bool,
    /// A rider before canopy opening, or falling after canopy destruction.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub freefall: bool,
    /// ParachuteContain's opened canopy and its rider until removal.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub parachuting: bool,
    /// SlowDeathBehavior's flung corpse: EXPLODED_FLAILING in the air (false), then
    /// EXPLODED_BOUNCING once it touched the ground (true).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exploded: Option<bool>,
    /// MODELCONDITION_PANICKING: AIPanicState and AIMoveAwayFromRepulsorsState.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub panicking: bool,
    /// MODELCONDITION_STUNNED_FLAILING: a shockwave's victim until it lands stunned.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stunned_flailing: bool,
    /// MODELCONDITION_STUNNED: a stunned victim on the ground.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stunned: bool,
    /// MODELCONDITION_SECOND_LIFE: the landed Battle Bus hulk.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub second_life: bool,
    /// MODELCONDITION_OVER_WATER (RailroadBehavior's sunk carriage, a HOVER
    /// locomotor's move over water).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub over_water: bool,
    /// Drawable::setDrawableHidden (a train off its non-looping track).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// `Object::m_smcUntil`: setSpecialModelConditionState's SPECIAL_CHEERING lasts
    /// until ObjectSMCHelper wakes on this frame and clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cheering_until: Option<u32>,
}
fn rank_level_limit() -> i32 {
    1000
}
/// A place where the original would continue into a subsystem not ported yet.
/// Diagnostic only: not part of authoritative state or checksums.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Boundary {
    pub tick: u32,
    pub object: u32,
    pub note: Cow<'static, str>,
}
/// GlobalData's DefaultOcclusionDelay (GameData.ini 3000 ms; no stock template sets
/// its own OcclusionDelay).
pub const OCCLUSION_DELAY: u32 = 90;
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Object {
    pub actor: Actor,
    /// `m_safeOcclusionFrame`: the frame from which the client may draw the object's
    /// behind-building marker (creation or leaving a garrison plus OcclusionDelay).
    #[serde(default)]
    pub occlusion_safe: u32,
    /// Index into the player registry's teams (None without host players).
    pub team: Option<usize>,
    pub team_instance: Option<u32>,
    /// When the object last joined `team_instance`: Object::setTeam prepends it to
    /// the team's member list, so the newest member iterates first.
    #[serde(default)]
    team_joined: u64,
    /// AIUpdateInterface::getAttackInfo: a named attack priority set (None: default).
    pub attack_info: Option<usize>,
    pub position: [f32; 3],
    /// Entered/exited trigger areas once the world has them.
    triggers: crate::triggers::Flags,
    /// Setup orientation, used when the partition registers the object.
    angle: f32,
    pub template: usize,
    pub modules: Vec<ModuleData>,
    pub conditions: Conditions,
    /// Scheduler handles of this object's update modules, in behavior order.
    handles: Vec<Handle>,
    has_body: bool,
    aim: AimInputs,
    ai: Option<Ai>,
    reloading: bool,
    last_shot: Option<u32>,
    death: Option<(usize, death::State)>,
    dozer_idle_since: Option<u32>,
    /// ExperienceTracker: current experience and VeterancyLevel.
    experience: i32,
    level: u8,
    /// ActiveBody::m_maxHealth (veterancy scales it).
    max_health: f32,
    /// ActiveBody::m_initialHealth once setMaxHealth replaced the template's.
    #[serde(default)]
    initial_health: Option<f32>,
    /// A map object's objectVisualRange over the template's VisionRange.
    #[serde(default)]
    vision_range: Option<f32>,
    /// W3DDebrisDraw model name of an OCL debris object.
    debris_model: Option<String>,
    /// W3DDebrisDraw's AnimationSet, when the creating nugget had any.
    #[serde(default)]
    debris_anim: Option<Box<crate::ocl::DebrisAnim>>,
    /// ActiveBody `m_lastDamageInfo` source and `m_lastDamageTimestamp`
    /// (0xFFFFFFFF until damaged); `m_lastDamageCleared` is cleared by AI callbacks
    /// that only see a read-only world.
    last_damage_source: Option<u32>,
    /// The last recorded damage's `m_sourcePlayerMask` player.
    #[serde(default)]
    last_damage_player: Option<u32>,
    /// Object::m_indicatorColor set by NAMED_CUSTOM_COLOR (0 is none).
    #[serde(default)]
    pub custom_color: Option<u32>,
    /// OBJECT_STATUS_SCRIPT_UNSTEALTHED: a script forbids stealth.
    #[serde(default)]
    pub script_unstealthed: bool,
    /// `!AIUpdateInterface::m_isRecruitable` (the "AI Recruitable" panel flag).
    #[serde(default)]
    pub unrecruitable: bool,
    /// The dozer's disabledness at its last update, for `Object::onDisabledEdge`.
    #[serde(default)]
    dozer_disabled: bool,
    /// The last recorded damage's `m_sourceTemplate`.
    #[serde(default)]
    last_damage_template: Option<usize>,
    last_damage_type: Option<crate::damage_types::DamageType>,
    last_damage_frame: u32,
    last_damage_cleared: std::cell::Cell<bool>,
    /// ActiveBody `m_lastHealingTimestamp` (0xFFFFFFFF until healed): the frame of the
    /// last `attemptHealing` that added health, which the healing icon reads.
    last_healing_frame: u32,
    /// The frame the object was made.
    #[serde(default)]
    born: u32,
    /// SpecialPowerCompletionDie::setCreator: set once (None: not yet set).
    #[serde(with = "crate::nested_option")]
    power_creator: Option<Option<u32>>,
    /// OBJECT_STATUS_SOLD.
    sold: bool,
    /// Upgrade module slots that already fired, and the ExperienceTracker scalar.
    upgraded: Vec<usize>,
    experience_scalar: f32,
    /// Ordered `Drawable::showSubObject` requests from fired upgrade modules.
    subobject_visibility: Vec<(String, bool)>,
    /// Model condition flags ModelConditionUpgrades set (never cleared).
    upgrade_conditions: Vec<String>,
    /// RadarUpdate's `m_extendDoneFrame` once `extendRadar` ran.
    radar_extend: Option<u32>,
    /// `m_objectUpgradesCompleted`: OBJECT upgrades this object researched.
    object_upgrades: std::collections::BTreeSet<String>,
    /// One ready-frame state per special power module.
    special_powers: Vec<crate::special_power::Timer>,
    /// `m_partitionLastLook` and `m_partitionRevealAllLastLook`.
    last_look: Option<shroud::Look>,
    /// `m_partitionLastValue`.
    #[serde(default)]
    last_value: Option<value_map::ValueMark>,
    last_reveal_all: Option<shroud::Look>,
    /// Whether the last look skipped ShroudRevealToAllRange as stealthed and
    /// undetected (the stealth status bits Object::setStatus relooks on).
    #[serde(default)]
    reveal_hidden: bool,
    /// `m_shroudClearingRange` once `setShroudClearingRange` changed it.
    shroud_clearing_range: Option<f32>,
    /// The battle plans' product of sight range scalars on the vision and shroud
    /// clearing ranges.
    sight_scalar: f32,
    /// `StealthDetectorUpdate::m_enabled` once `setSDEnabled` changed it.
    detector_enabled: Option<bool>,
    /// `m_soleHealingBenefactorID` and its expiration frame.
    healer: Option<u32>,
    healer_until: u32,
    /// `Weapon::m_whenPreAttackFinished` of the current weapon.
    pre_attack_until: u32,
    /// `Weapon::m_leechWeaponRangeActive` per weapon slot.
    leech: [bool; 3],
    /// `Weapon::m_scatterTargetsUnused` per weapon slot.
    scatter_unused: [Vec<u8>; 3],
    /// `PhysicsBehavior::m_lastCollidee` (never cleared).
    last_collidee: Option<u32>,
    /// DISABLED_UNDERPOWERED (a POWERED object of a player without enough power).
    underpowered: bool,
    /// `Object::m_isReceivingDifficultyBonus`.
    #[serde(default)]
    difficulty_bonus: bool,
    /// BattlePlanUpdate's status, and DISABLED_PARALYZED's end frame.
    battle_plan: battle_plan::State,
    paralyzed_until: u32,
    /// DISABLED_EMP's end frame.
    emp_until: u32,
    /// LeafletDropBehavior's `m_startFrame`; EMPUpdate's creation frame.
    leaflet_start: u32,
    emp_start: Option<u32>,
    /// EMPUpdate's `m_targetScale` (the constructor's first draw).
    #[serde(default)]
    emp_target_scale: f32,
    /// Killed in the air by an EMP pulse (painted black).
    #[serde(default)]
    emp_downed: bool,
    /// MissileLauncherBuildingUpdate's door.
    launcher: launcher::Launcher,
    /// `Object::m_formationID` (0 is NO_FORMATION_ID) and `m_formationOffset`.
    pub formation_id: u32,
    formation_offset: [f32; 2],
    /// HeightDieUpdate's state.
    height_die: height_die::State,
    spectre: Option<spectre::Run>,
    portable_rider: Option<u32>,
    /// SmartBombTargetHomingUpdate's m_target once received.
    homing_target: Option<[f32; 3]>,
    /// ExperienceTracker::m_experienceSink.
    experience_sink: Option<u32>,
    /// NeutronMissileUpdate's flight once fired.
    neutron: Option<Box<neutron::NeutronMissile>>,
    /// NeutronMissileSlowDeathBehavior's blast progress once its slow death runs.
    neutron_waves: Option<neutron::NeutronWaves>,
    firestorm: Option<firestorm::Firestorm>,
    /// OBJECT_STATUS_IS_CARBOMB.
    car_bomb: bool,
    /// Whether `Object::onDisabledEdge` last ran for becoming disabled.
    #[serde(default)]
    disabled_edge: bool,
    /// `Drawable::setShadowsEnabled(FALSE)` from a neutron scorch blast on shrubbery.
    #[serde(default)]
    shadows_disabled: bool,
    /// OBJECT_STATUS_HIJACKED.
    hijacked: bool,
    /// HijackerUpdate's vehicle while riding in it.
    hijack: Option<hijack::Hijack>,
    /// MobMemberSlavedUpdate's state.
    mob: Option<mob::Member>,
    /// `m_healthBoxOffset`: a mob nexus's members' mean position from it.
    #[serde(default)]
    health_box_offset: [f32; 3],
    /// DemoTrapUpdate's state.
    demo_trap: demo_trap::DemoTrap,
    /// BattleBusSlowDeathBehavior's first-death and empty-hulk state.
    bus: Option<battle_bus::Bus>,
    /// UndeadBody's second life began in this hit (the damage dealt): `finish_hit`
    /// runs startSecondLife's slow-death roll with the death type.
    second_life_pending: Option<f32>,
    /// Each FireOCLAfterWeaponCooldownUpdate's state, by module slot.
    cooldown_ocl: BTreeMap<usize, cooldown_ocl::CooldownOcl>,
    /// BunkerBusterBehavior's m_victimID.
    bunker_victim: Option<u32>,
    /// DynamicShroudClearingRangeUpdate's countdowns and ranges.
    dynamic_shroud: Option<shroud::DynamicShroud>,
    /// Object::m_visionSpiedBy: players looking through this object's eyes (signed
    /// reference counts, as in the original).
    vision_spied: BTreeMap<u32, i32>,
    /// Each SpyVisionUpdate's state, by module slot.
    spy: BTreeMap<usize, spy_vision::Spy>,
    /// RebuildHoleBehavior's state, and OBJECT_STATUS_UNSELECTABLE.
    hole: Option<rebuild::Hole>,
    /// AutoDepositUpdate's state.
    deposit: deposit::Deposit,
    /// CheckpointUpdate's state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    checkpoint: Option<checkpoint::Checkpoint>,
    /// EnemyNearUpdate's state.
    enemy_near: Option<checkpoint::EnemyNear>,
    /// AnimationSteeringUpdate's state.
    #[serde(default, skip_serializing_if = "steering::Steering::is_straight")]
    steering: steering::Steering,
    /// RailedTransportAIUpdate's state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    railed: Option<Box<railed::RailedAi>>,
    /// OBJECT_STATUS_DECK_HEIGHT_OFFSET, OBJECT_STATUS_REASSIGN_PARKING and
    /// OBJECT_STATUS_NO_ATTACK.
    #[serde(default)]
    on_deck: bool,
    #[serde(default)]
    reassign_parking: bool,
    #[serde(default)]
    no_attack: bool,
    unselectable: bool,
    /// `m_isSelectable`.
    selectable: bool,
    /// UndeadBody's `m_isSecondLife`, and TurretAI's `m_enabled` (BattlePlanUpdate).
    second_life: bool,
    /// `m_curWeaponSetFlags` (WEAPONSET_* bits) and the WeaponSet's current template
    /// set (`m_curWeaponTemplateSet`).
    pub weapon_set_flags: u32,
    pub weapon_set: Option<usize>,
    /// OBJECT_STATUS_IGNORING_STEALTH: a disarming attack may target stealthed mines.
    #[serde(default)]
    ignoring_stealth: bool,
    /// The body's `m_curArmorSetFlags` (ARMORSET_* bits) and current armor set.
    armor_set_flags: u32,
    armor_set: Option<usize>,
    turret_disabled: bool,
    /// `Object::setCommandSetStringOverride`, WEAPONBONUSCONDITION_PLAYER_UPGRADE,
    /// OBJECT_STATUS_CAN_STEALTH, `setLocomotorUpgrade`, `setPassengerAllowedToFire`.
    command_set_override: Option<String>,
    can_stealth: bool,
    /// `m_weaponBonusCondition` bits from PLAYER_UPGRADE and the bonus modules, and
    /// TempWeaponBonusHelper's `m_currentBonus`.
    bonus_condition: u32,
    temp_bonus: Option<u32>,
    horde: bonus::Horde,
    /// The terrain decal a logic call site gave the drawable.
    #[serde(default)]
    decal_mark: Option<DecalMark>,
    propaganda: bonus::Propaganda,
    /// StealthUpdate `m_framesGranted`; GrantStealthBehavior `m_currentScanRadius`.
    stealth_granted: u32,
    grant_radius: Option<f32>,
    /// MinefieldBehavior and GenerateMinefieldBehavior state.
    mine: Option<minefield::Mine>,
    minefield: minefield::Generator,
    /// AutoHealBehavior `m_stopped`.
    heal_stopped: bool,
    /// A StartsActive AutoHealBehavior slot whose self-given upgrade was undone
    /// (`AutoHealBehavior::undoUpgrade` on a sniped vehicle); it never re-executes.
    #[serde(default)]
    heal_undone: Vec<usize>,
    /// OverchargeBehavior `m_overchargeActive`.
    overcharge: bool,
    /// PowerPlantUpdate `m_extended`.
    #[serde(default)]
    rods_extended: bool,
    /// Each weapon slot's `m_projectileStreamID`, and a stream object's own state.
    streams: [Option<u32>; 3],
    stream: Option<stream::Stream>,
    locomotor_upgrade: bool,
    passengers_fire_upgrade: bool,
    /// ParticleUplinkCannonUpdate's beam in progress.
    beam: Option<payload::Beam>,
    cannon_status: payload::CannonStatus,
    cannon_beam_sound: bool,
    /// FlammableUpdate's state.
    flame: payload::FlameState,
    /// The running SpecialAbilityUpdate.
    abilities: Vec<ability::Ability>,
    /// The disabled edge has paused the special power countdowns (pauseAllSpecialPowers).
    powers_paused: bool,
    /// CommandButtonHuntUpdate's m_commandButtonName.
    hunt_button: Option<String>,
    /// DISABLED_HACKED and its end frame.
    hacked: bool,
    hacked_until: u32,
    /// HackInternetAIUpdate's state machine.
    hacking: Option<hack::Hacking>,
    /// SpecialAbilityUpdate `m_specialObjectIDList` by module slot.
    special_objects: BTreeMap<usize, Vec<u32>>,
    /// A laser special object's LaserUpdate state.
    #[serde(default)]
    ability_laser: Option<ability::AbilityLaser>,
    /// RiderChangeContain `m_scuttledOnFrame` + ScuttleDelay.
    scuttle_at: Option<u32>,
    /// StealthUpdate `m_disguiseAsTemplate` and `m_enabled` of a disguiser.
    disguise: Option<usize>,
    /// `m_disguiseAsPlayerIndex`: whose unit the disguise copies (`None` is -1; kept
    /// through a reveal until the model swaps back).
    #[serde(default)]
    disguise_player: Option<u32>,
    disguise_enabled: bool,
    /// `m_disguised` (OBJECT_STATUS_DISGUISED) with the template and player the
    /// swapped drawable shows (`changeVisualDisguise`).
    #[serde(default)]
    disguised: Option<(usize, u32)>,
    /// `m_disguiseTransitionFrames`, `m_transitioningToDisguise` and
    /// `m_disguiseHalfpointReached`.
    #[serde(default)]
    disguise_transition: (u32, bool, bool),
    /// The transition's `setEffectiveOpacity(|1 - 2 factor|, ...)` this frame
    /// (presentation; none outside a transition).
    #[serde(default)]
    disguise_fade: Option<f32>,
    /// Object::m_layer for an object without a mover (a parachute, a mine, debris);
    /// a mover keeps its own (`Mover::layer`). Zero is the ground layer.
    #[serde(default)]
    plain_layer: u8,
    /// TransportContain `m_payloadCreated`.
    payload_created: bool,
    /// AssaultTransportAIUpdate's members and orders.
    assault: assault::State,
    /// DeployStyleAIUpdate `m_state` and `m_frameToWaitForDeploy`.
    deploy: (deploy::State, u32),
    /// The animation frame DeployStyleAIUpdate last set with ManualDeployAnimations
    /// while (un)packing (`Drawable::setAnimationFrame`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    deploy_frame: Option<u32>,
    /// The locked slot (`m_curWeapon` while `m_curWeaponLockedStatus` is set) and
    /// whether the lock is LOCKED_PERMANENTLY.
    weapon_lock: Option<(usize, bool)>,
    /// Weapon::m_maxShotCount (None is NO_MAX_SHOTS_LIMIT), separately per slot.
    max_shots: [Option<i32>; 3],
    /// Weapon::m_curBarrel and m_numShotsForCurBarrel per slot (0 shots: not yet set).
    barrel: [(u32, u32); 3],
    /// StickyBombUpdate `m_targetID`, and OBJECT_STATUS_BOOBY_TRAPPED.
    sticky_target: Option<u32>,
    /// OBJECT_STATUS_MASKED (`maskObject`): a rebuilding GLA hole, neither selectable
    /// nor a valid target.
    #[serde(default)]
    masked: bool,
    /// StickyBombUpdate `m_dieFrame` (its LifetimeUpdate's, 0 for a remote charge) and
    /// the frame `initStickyBomb` ran (where the over-unit icon starts).
    sticky_frames: (u32, u32),
    /// StickyBombUpdate `m_nextPingFrame`: the next UnitBombPing.
    #[serde(default)]
    sticky_ping: u32,
    /// ParachuteContain's constructor draws: its initial pitch and roll rates.
    para_rates: [f32; 2],
    booby_trapped: bool,
    /// SlavedUpdate::m_slaver.
    slaver: Option<u32>,
    slave: slaved::State,
    drone_spotting: bool,
    unmanned: bool,
    /// GarrisonContain::m_evacDisposition (NAMED_SET_EVAC_LEFT_OR_RIGHT): 1 left,
    /// 2 right, anything else bursts from the center.
    #[serde(default)]
    evac: i32,
    /// OCLUpdate::m_nextCreationFrame.
    next_ocl: u32,
    /// OCLUpdate::m_timerStartedFrame.
    #[serde(default)]
    ocl_started: u32,
    /// OCLUpdate::m_currentPlayerColor while not `m_isFactionNeutral` (the
    /// controlling player stands in for its unique color).
    #[serde(default)]
    ocl_faction: Option<u32>,
    /// FloatUpdate::m_enabled (None: the module data's).
    #[serde(default)]
    float_enabled: Option<bool>,
    /// TensileFormationUpdate's state.
    #[serde(default)]
    tensile: tensile::State,
    /// RailroadBehavior's state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rail: Option<Box<railroad::State>>,
    /// BridgeBehavior's towers and death frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bridge: Option<Box<landmark::State>>,
    /// BridgeTowerBehavior::m_bridgeID (0 = none).
    #[serde(default)]
    tower_of: u32,
    /// FireWeaponWhenDamagedBehavior weapons by module slot.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    damage_weapons: BTreeMap<usize, damage_weapon::Clocks>,
    /// OBJECT_STATUS_STEALTHED, `m_stealthAllowedFrame`, `m_detectionExpiresFrame`.
    stealthed: bool,
    /// OBJECT_STATUS_REPULSOR.
    #[serde(default)]
    repulsor: bool,
    stealth_allowed: u32,
    detected_until: u32,
    /// OBJECT_STATUS_AIRBORNE_TARGET, refreshed by each AIUpdate's doLocomotor.
    airborne_target: bool,
    /// ObjectDefectionHelper's `m_defectionDetectionEnd` while UNDETECTED_DEFECTOR.
    defector_until: u32,
    /// ObjectDefectionHelper's `m_defectionDetectionEnd` while it waits to end
    /// with its defector FX.
    defector_fx: Option<u32>,
    /// PointDefenseLaserUpdate state by module slot.
    point_defense: BTreeMap<usize, point_defense::PointDefense>,
    cleanup: BTreeMap<usize, cleanup::State>,
    /// CountermeasuresBehavior state by module slot.
    countermeasures: BTreeMap<usize, countermeasures::Countermeasures>,
    /// ToppleUpdate's falling state.
    topple: Option<topple::Topple>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    structure_death: BTreeMap<usize, structure_death::State>,
    /// PilotFindVehicleUpdate's `m_didMoveToBase`.
    moved_to_base: bool,
    /// PoisonedBehavior state by module slot.
    poison: BTreeMap<usize, poison::Poison>,
    /// `ActiveBody::m_currentSubdualDamage` (healing may leave it below zero).
    subdual_damage: f32,
    /// SubdualDamageHelper's `m_healingStepCountdown`.
    #[serde(default)]
    subdual_countdown: u32,
    /// TINT_STATUS_GAINING_SUBDUAL_DAMAGE: the last notifySubdualDamage was a gain.
    #[serde(default)]
    gaining_subdual: bool,
    /// DISABLED_SUBDUED: maximum health is not above the subdual damage.
    subdued: bool,
    /// ActiveBody::m_indestructible (the map's objectIndestructible).
    #[serde(default)]
    indestructible: bool,
    /// Object::m_scriptStatus: OBJECT_STATUS_SCRIPT_DISABLED (DISABLED_SCRIPT_DISABLED),
    /// _UNPOWERED (DISABLED_SCRIPT_UNDERPOWERED), _UNSELLABLE and _TARGETABLE.
    #[serde(default)]
    script_status: ScriptStatus,
    /// PhysicsBehavior IS_IN_FREEFALL has applied DISABLED_FREEFALL.
    freefall_disabled: bool,
    /// DISABLED_DEFAULT (a waveguide until its dam dies).
    #[serde(default)]
    default_disabled: bool,
    /// DISABLED_DEFAULT until this frame (`setDisabledUntil`; a DelayDeliveryMax
    /// transport's late start).
    #[serde(default)]
    default_disabled_until: u32,
    /// OBJECT_STATUS_DETECTED as StealthUpdate last set it (the stealth sounds).
    #[serde(default)]
    detected_status: bool,
    /// An OCL FadeIn/FadeOut on the drawable: (start frame, FadeTime, fading in).
    #[serde(default)]
    drawable_fade: Option<(u32, u32, bool)>,
    /// PhysicsBehavior `m_ignoreCollisionsWith` (an OCL IgnorePrimaryObstacle source).
    #[serde(default)]
    ignore_collisions_with: Option<u32>,
    /// OBJECT_STATUS_WET: a dam-break wave flooded it (MODELCONDITION_FLOODED).
    #[serde(default)]
    pub wet: bool,
    /// WaveGuideUpdate's state.
    #[serde(default)]
    wave_guide: Option<Box<wave_guide::State>>,
    /// AutoHealBehavior `m_soonestHealFrame` by module slot.
    heal_soonest: BTreeMap<usize, u32>,
    /// AutoFindHealingUpdate::m_nextScanFrames.
    heal_scan: u32,
    spawn_states: BTreeMap<usize, spawn::State>,
    /// SpawnPointProductionExitUpdate's m_spawnPointOccupier (0 = free).
    spawn_point_occupiers: Vec<u32>,
    /// DISABLED_HELD and `m_containedBy` (a transport rider), `m_containedByFrame`,
    /// and WEAPONBONUSCONDITION_GARRISONED.
    held: bool,
    contained_by: Option<u32>,
    contained_frame: u32,
    garrisoned: bool,
    /// The contain module's riders and counters.
    contain: Option<contain::ContainState>,
    /// WeaponSet `m_curWeapon`: `chooseWeapon` sets it during read-only AI updates.
    current_slot: std::cell::Cell<usize>,
    /// SECONDARY/TERTIARY `Weapon` state (the PRIMARY's lives in `actor`).
    slots: [SlotState; 2],
    /// FiringTracker `m_frameToForceReload` (0 = none).
    force_reload_at: u32,
    /// StatusDamageHelper `m_statusToHeal`: the object status a STATUS hit set.
    status_damage: Option<String>,
    /// WEAPONBONUSCONDITION_TARGET_FAERIE_FIRE, set by FiringTracker::shotFired.
    target_faerie_fire: bool,
    /// FiringTracker `m_victimID` and `m_consecutiveShots`.
    firing_victim: Option<u32>,
    consecutive_shots: u32,
    /// FiringTracker `m_frameToStartCooldown` (0 = none).
    #[serde(default)]
    cooldown_at: u32,
    /// Object::isCaptured (OBJECT_STATUS CAPTURED): crewed from unmanned by an enemy.
    #[serde(default)]
    captured: bool,
    /// MODELCONDITION_CONTINUOUS_FIRE_SLOW/MEAN/FAST: 0 none, then 1–3.
    #[serde(default)]
    continuous_fire: u8,
    /// The current locomotor set is SET_TAXIING.
    /// The current locomotor set (`m_curLocomotorSet`).
    loco_set: u8,
    /// `Object::getProducerID` (0 = none).
    producer: u32,
    /// JetAIUpdate flags.
    jet: Option<JetFlags>,
}
/// `JetAIUpdateModuleData` (durations in frames).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct JetData {
    pub needs_runway: bool,
    pub keeps_parking_space: bool,
    pub parking_offset: f32,
    pub takeoff_pause: u32,
    pub takeoff_dist_for_max_lift: f32,
    pub min_height: f32,
    pub out_of_ammo_damage_per_second: f32,
    pub return_to_base_idle: u32,
    /// AttackLocomotorType and ReturnForAmmoLocomotorType (`LOCOMOTORSET_*`).
    pub attacking_set: u8,
    pub returning_set: u8,
    /// AttackLocomotorPersistTime and AttackersMissPersistTime in frames.
    pub attack_loco_persist: u32,
    pub attackers_miss_persist: u32,
    pub sneaky_offset: f32,
}
/// LocomotorSetType (TheLocomotorSetNames order).
pub const LOCOMOTORSET_NORMAL: u8 = 0;
pub const LOCOMOTORSET_FREEFALL: u8 = 2;
pub const LOCOMOTORSET_PANIC: u8 = 4;
pub const LOCOMOTORSET_TAXIING: u8 = 5;
pub const LOCOMOTORSET_SUPERSONIC: u8 = 6;
pub const LOCOMOTORSET_SLUGGISH: u8 = 7;
/// JetAIUpdate's ALLOW_AIR_LOCO, HAS_PRODUCER_LOCATION and HAS_PENDING_COMMAND
/// (m_mostRecentCommand) flags.
#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
struct JetFlags {
    allow_air_loco: bool,
    has_producer_location: bool,
    pending: Option<(JetCommand, CommandSource)>,
    /// m_returnToBaseFrame (0 = unset).
    return_to_base: u32,
    /// m_producerLocation.
    producer_location: [f32; 3],
    /// m_attackLocoExpireFrame and m_attackersMissExpireFrame (0 = unset).
    attack_loco_expire: u32,
    attackers_miss_expire: u32,
    /// USE_SPECIAL_RETURN_LOCO.
    special_return: bool,
    /// ALLOW_INTERRUPT_AND_RESUME_OF_CUR_STATE_FOR_RELOAD, with m_mostRecentCommand:
    /// the guard order an empty jet leaves to reload and resumes afterwards.
    resume: Option<(JetCommand, CommandSource)>,
}
/// The ported commands a jet can hold as pending.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) enum JetCommand {
    MoveTo([f32; 3]),
    /// AICMD_FOLLOW_PATH_APPEND (MSG_ADD_WAYPOINT).
    AppendWaypoint([f32; 3]),
    Attack(u32),
    AttackPosition([f32; 3]),
    GuardPosition([f32; 3], u8),
    GuardObject(u32, u8),
    /// A script's area guard: the trigger area and its center point.
    GuardArea(usize, [f32; 3]),
    Hunt,
    /// AICMD_IDLE (a stop).
    Idle,
    /// AICMD_ENTER and AICMD_GET_REPAIRED at an airfield (privateEnter,
    /// privateGetRepaired).
    Enter(u32),
    GetRepaired(u32),
    /// AICMD_GUARD_RETALIATE: the aggressor and the position to guard.
    GuardRetaliate(u32, [f32; 3]),
    /// AICMD_ATTACKMOVE_TO_POSITION.
    AttackMove([f32; 3]),
    /// AICMD_FOLLOW_WAYPOINT_PATH(_AS_TEAM)(_EXACT) from a script: the first
    /// waypoint, as a team, exact.
    FollowWaypoints(usize, bool, bool),
    /// AICMD_ATTACK_TEAM from a script: the victim team instance.
    AttackTeam(u32),
    /// AICMD_ATTACK_AREA from a script: the trigger area.
    AttackArea(usize),
    /// AICMD_FORCE_ATTACK_OBJECT from a script.
    ForceAttack(u32),
    /// AICMD_MOVE_AWAY_FROM_UNIT (a blocked ally's aiMoveAwayFromUnit).
    MoveAway(u32),
}
/// One extra weapon slot's `Weapon` state: ammo in clip, `m_whenWeCanFireAgain`,
/// whether the delay is a clip reload, and the last shot frame.
#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
struct SlotState {
    ammo: u32,
    ready_at: u32,
    reloading: bool,
    last_shot: Option<u32>,
    pre_attack_until: u32,
}
impl SlotState {
    /// The extra slots' new weapons, their clips full (`loadAmmoNow`).
    fn loaded(definitions: Option<&Definitions>) -> [Self; 2] {
        std::array::from_fn(|i| Self {
            ammo: definitions.and_then(|d| d.weapon(i + 1)).map_or(0, |w| {
                if w.clip_size == 0 {
                    i32::MAX as u32
                } else {
                    w.clip_size
                }
            }),
            ..Default::default()
        })
    }
}
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct ModuleRef {
    pub object: u32,
    pub slot: usize,
}
impl Object {
    /// Object::setTeam's member-list side: a changed team takes the next join stamp.
    fn set_team_instance(&mut self, instance: Option<u32>, joins: &mut u64) {
        if self.team_instance != instance {
            *joins += 1;
            self.team_joined = *joins;
        }
        self.team_instance = instance;
    }
    /// The weapons of the object's current weapon set.
    pub fn weapons<'a>(&self, templates: &'a [ThingTemplate]) -> Option<&'a Definitions> {
        templates[self.template].weapons(self.weapon_set)
    }
    /// The body's current armor (`m_curArmor`); None passes damage unadjusted.
    fn armor<'a>(&self, templates: &'a [ThingTemplate]) -> Option<&'a crate::armor::ArmorTable> {
        templates[self.template].armor(self.armor_set)
    }
    fn pre_attack_finished(&self) -> u32 {
        match self.current_slot() {
            0 => self.pre_attack_until,
            slot => self.slots[slot - 1].pre_attack_until,
        }
    }
    fn set_pre_attack_finished(&mut self, frame: u32) {
        match self.current_slot() {
            0 => self.pre_attack_until = frame,
            slot => self.slots[slot - 1].pre_attack_until = frame,
        }
    }
    /// Weapon::m_lastShotFrame across all three slots (also projectile launches).
    pub fn last_shot(&self) -> Option<u32> {
        self.last_shot
            .into_iter()
            .chain(self.slots.iter().filter_map(|s| s.last_shot))
            .max()
    }
    /// WeaponSet::m_curWeapon, the slot fired last or chosen next.
    pub fn current_slot(&self) -> usize {
        self.current_slot.get()
    }
    /// `Object::isDisabled`: power, damage, hacking, unmanned or freefall disables.
    /// `Drawable::setDrawableOpacity` from an OCL fade at frame `now`: elapsed over
    /// FadeTime fading in, the rest fading out; `None` is fully opaque. A finished fade
    /// out stays transparent.
    pub fn drawable_opacity(&self, now: u32) -> Option<f32> {
        let (start, frames, fade_in) = self.drawable_fade?;
        let elapsed = now.saturating_sub(start);
        if elapsed > frames {
            return (!fade_in).then_some(0.0);
        }
        let numer = if fade_in { elapsed } else { frames - elapsed };
        Some(numer as f32 / frames.max(1) as f32)
    }
    pub fn disabled(&self, now: u32) -> bool {
        self.underpowered
            || self.script_status.disabled
            || self.script_status.unpowered
            || self.subdued
            || self.freefall_disabled
            || self.default_disabled
            || self.default_disabled_until > now
            || self.paralyzed_until > now
            || self.emp_until > now
            || self.hacked
            || self.unmanned
    }
    pub fn disabled_types(&self, now: u32) -> DisabledTypes {
        DisabledTypes {
            underpowered: self.underpowered,
            script_underpowered: self.script_status.unpowered,
            script_disabled: self.script_status.disabled,
            hacked: self.hacked,
            paralyzed: self.paralyzed_until > now,
            emp: self.emp_until > now,
            subdued: self.subdued,
            unmanned: self.unmanned,
        }
    }
    /// Object::testScriptStatusBit.
    pub fn script_status(&self) -> ScriptStatus {
        self.script_status
    }
    /// OBJECT_STATUS_SOLD.
    pub fn sold(&self) -> bool {
        self.sold
    }
    /// DISABLED_HACKED (the game client's disabled tint).
    pub fn hacked(&self) -> bool {
        self.hacked
    }
    /// DISABLED_SUBDUED.
    pub fn subdued(&self) -> bool {
        self.subdued
    }
    pub fn attack_snapshot(&self) -> attack::Snapshot {
        self.ai
            .as_ref()
            .map(Ai::attack_snapshot)
            .unwrap_or_else(|| attack::Attack::default().snapshot())
    }
    pub fn ai(&self) -> Option<&Ai> {
        self.ai.as_ref()
    }
    /// The object's sight scalar (veterancy and upgrades scale its vision).
    pub fn sight(&self) -> f32 {
        self.sight_scalar
    }
    /// The model a debris object (OCL `CreateDebris`) draws.
    pub fn debris_model(&self) -> Option<&str> {
        self.debris_model.as_deref()
    }
    /// The debris's AnimationSet clips and FXFinal.
    pub fn debris_anim(&self) -> Option<&crate::ocl::DebrisAnim> {
        self.debris_anim.as_deref()
    }
}
/// An FXList the logic plays this frame; the client draws its particles.
#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
    pub object: Option<u32>,
    pub fx: String,
    pub position: [f32; 3],
    /// The object's facing for `doFXObj`; `None` for `doFXPos`.
    pub angle: Option<f32>,
    /// The object's controlling player for `doFXObj` (its sounds' player index).
    pub player: Option<u32>,
    /// Players other than `player` see none of it while one of these objects is
    /// stealthed and undetected (PropagandaTowerBehavior's `doFX`).
    pub concealed_by: Vec<u32>,
    /// `doFXPos` overrideRadius (a UseCallersRadius particle nugget's emission
    /// radius); zero for none.
    pub radius: f32,
}
/// One `onBodyDamageStateChange`, with the object's transform at the time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transition {
    pub damage_type: Option<crate::damage_types::DamageType>,
    pub object: u32,
    pub template: usize,
    pub old: body::BodyDamage,
    pub new: body::BodyDamage,
    pub transform: crate::matrix::Matrix,
}
/// Client feedback that the original's logic code starts (`addAudioEvent`,
/// `Eva::setShouldPlay`, radar events); the client decides whether its local player
/// hears it. Nothing here feeds back into the world.
#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    /// BuildAssistant::clearRemovableForConstruction also clears client scenery.
    ClearScenery {
        position: [f32; 3],
        geometry: crate::partition::Geometry,
        height: f32,
        angle: f32,
    },
    /// HelicopterSlowDeathBehavior::beginSlowDeath attaches its crash trail.
    HelicopterCrash { object: u32 },
    /// `TheGameClient->addScorch` from a logic module (the firestorm turning back,
    /// the neutron missile's first damaging blast): SCORCH_1..4 as 0..3.
    Scorch {
        position: [f32; 3],
        radius: f32,
        kind: i32,
    },
    /// EMPUpdate::doDisableAttack's DisableFXParticleSystem emitters on a victim: each
    /// attached at its offset after its initial delay, living `lifetime` frames.
    EmpSparks {
        object: u32,
        system: String,
        lifetime: u32,
        emitters: Vec<([f32; 3], u32)>,
    },
    /// SlavedUpdate's weld start: RepairWeldingSys at RepairWeldingFXBone, its
    /// particles living `frames * LOGICFRAMES_PER_SECOND` frames (setLifetimeRange).
    RepairWelding { object: u32, frames: u32 },
    /// SpectreGunshipUpdate advances the gunner target and emits its strafe system.
    SpectreStrafe { object: u32, position: [f32; 3] },
    /// FlightDeckBehavior fired runway `runway`'s catapult (CatapultFireDelay after a
    /// launch): its Runway<n>CatapultSystem at the runway start, facing `angle`.
    DeckCatapult {
        object: u32,
        runway: usize,
        position: [f32; 3],
        angle: f32,
    },
    /// ProductionUpdate brought a unit out; `first` is the first object of its queue
    /// entry (a quantity entry makes several).
    Produced { object: u32, first: bool },
    /// `Object::attemptDamage` dealt actual damage or killed (`onDie`), with the victim
    /// as it was.
    Damaged {
        amount: f32,
        armor_set: Option<usize>,
        source_level: u8,
        source_position: Option<[f32; 3]>,
        transform: crate::matrix::Matrix,
        object: u32,
        template: usize,
        player: u32,
        position: [f32; 3],
        source_player: Option<u32>,
        damage_type: crate::damage_types::DamageType,
        died: bool,
        self_inflicted: bool,
    },
    /// ProductionUpdate finished researching an upgrade.
    UpgradeComplete { object: u32, upgrade: String },
    /// `Player::onStructureConstructionComplete`, with the dozer that finished it.
    StructureComplete { object: u32, builder: u32 },
    /// ActiveBody::attemptDamage changed the body damage state.
    DamageState {
        object: u32,
        state: body::BodyDamage,
    },
    /// ActiveBody::attemptDamage's fear roll came up (`VoiceFear`).
    Fear {
        object: u32,
        position: [f32; 3],
        player: u32,
    },
    /// `OpenContain::addToContain`; `sounds` is `m_loadSoundsEnabled`.
    Contained {
        container: u32,
        rider: u32,
        sounds: bool,
    },
    /// `OpenContain::removeFromContainViaIterator`.
    Removed { container: u32, rider: u32 },
    /// An `addAudioEvent` call site: the object (its template as it was), the sound's
    /// source, and a position and player index when the site sets them.
    Sound {
        object: u32,
        template: usize,
        source: SoundSource,
        at: Option<[f32; 3]>,
        player: Option<u32>,
        /// `AudioEventRTS::setVolume`, else the definition's volume.
        volume: Option<f32>,
    },
    /// An `addAudioEvent` call site that first checks the controlling player is the
    /// local player (`isLocalPlayer`).
    LocalSound {
        object: u32,
        template: usize,
        source: SoundSource,
        owner: u32,
    },
    /// A call site's looping sound started or stopped (its playing handle per object).
    Loop {
        object: u32,
        template: usize,
        source: SoundSource,
        on: bool,
    },
    /// `SpecialPowerModule::aboutToDoSpecialPower`.
    PowerTriggered {
        object: u32,
        power: String,
        location: Option<[f32; 3]>,
    },
    /// `Radar::tryInfiltrationEvent` for the target, against `player` (its owner when
    /// called). `radar_data`: only when the target is on the radar
    /// (`Object::defect`'s `friend_getRadarData` test).
    Infiltration {
        target: u32,
        player: u32,
        radar_data: bool,
    },
    /// StealthDetectorUpdate found a stealthed enemy that was not detected yet: the
    /// detector's player discovers it and the target's player sees it neutralized.
    StealthDetected { detector: u32, target: u32 },
    /// BattlePlanUpdate::setStatus(TRANSITIONSTATUS_UNPACKING): the plan's radar
    /// event in its player's color (`createPlayerEvent`) and its message label to
    /// every player (`plan`: 1 bombardment, 2 hold the line, 3 search and destroy).
    BattlePlan { object: u32, plan: u8 },
    /// A message and RADAR_EVENT_INFORMATION at the object for its owner alone
    /// (OverchargeBehavior's GUI:OverchargeExhausted).
    Information { object: u32, label: &'static str },
    /// MSG_PLACE_BEACON created `player`'s beacon (`object`).
    BeaconPlaced { player: u32, object: u32 },
    /// MSG_PLACE_BEACON refused: GUI:TooManyBeacons at the limit, else
    /// GUI:BeaconPlacementFailed.
    BeaconRefused {
        player: u32,
        position: [f32; 3],
        too_many: bool,
    },
    /// MSG_REMOVE_BEACON by `player` on another player's beacon: hidden for it alone.
    BeaconHidden { player: u32, object: u32 },
    /// `doEnableObjectSound`: the object's drawable `enableAmbientSoundFromScript`.
    ObjectSound { object: u32, enable: bool },
    /// `CrateCollide::onCollide`: `picker` picked up the crate (its template and
    /// position given) and its collide module's MiscAudio pickup sound, if any.
    CrateCollected {
        picker: u32,
        template: usize,
        position: [f32; 3],
        sound: Option<&'static str>,
    },
    /// `setSecondMaterialPassOpacity(1)`: StealthDetectorUpdate's scan of a detected
    /// non-mine, or `hintDetectableWhileUnstealthed` (seen only by the owner).
    HeatVision { object: u32, owner_only: bool },
    /// `AssistedTargetingUpdate::assistAttack`'s feedback lasers: `helper` assists
    /// `requester` against a victim then at `target`.
    AssistLaser {
        helper: u32,
        requester: u32,
        target: [f32; 3],
    },
    /// `TheEva->setShouldPlay(message)` when `player` is the local player.
    Eva { player: u32, message: &'static str },
    /// `flashAsSelected` of the target: in `player`'s color (continuePreparation's
    /// DoCaptureFX, Object::defect), or white (None: ObjectDefectionHelper's end).
    CaptureFlash { target: u32, player: Option<u32> },
    /// StealthDetectorUpdate's scan: `found` when a stealthed enemy was in range (the
    /// bright ping and LoudPingSound), and the IRGridParticleSysName positions of
    /// each one found (above the detector, snapped to 12).
    DetectorPing {
        detector: u32,
        found: bool,
        grid: Vec<[f32; 3]>,
    },
    /// `flashAsSelected()` without a color (GrantStealthBehavior's grant): white, or the
    /// object's indicator color with GameData's SelectionFlashHouseColor.
    SelectionFlash { target: u32 },
    /// MSG_SET_RALLY_POINT: set, or refused for want of a path.
    RallyPoint {
        object: u32,
        position: [f32; 3],
        set: bool,
    },
    /// `Object::onVeterancyLevelChanged` gained a level above REGULAR on an object not
    /// IGNORED_IN_GUI: GameData's LevelGainAnimation at the object plus its health
    /// box offset, and MiscAudio UnitPromoted. The client skips both for another
    /// player's stealthed, undetected and undisguised object, or with drawIconUI off.
    LevelGained { object: u32, position: [f32; 3] },
    /// A SingleBurst AutoHealBehavior healed the object: GameData's
    /// GetHealedAnimation at its top (`addWorldAnimation`, with drawIconUI on).
    HealedBurst { object: u32, position: [f32; 3] },
    /// DozerAIUpdate's repair task found its target at full health. The original
    /// shows `DOZER:RepairComplete` whoever owns the dozer.
    RepairComplete { dozer: u32 },
    /// `InGameUI::addFloatingText` of `GUI:AddCash` in the owner's color: a Supply
    /// Center paid for a docker's boxes (at the ground under the docker), or an
    /// AutoDepositUpdate paid its deposit or capture bonus (10 above the object).
    /// The text jitters by 30% of the `scatter` object's radii (a depositing
    /// structure, a hacker's Internet Center). With `stealth`, the client skips it
    /// when `object` or the `scatter` object is stealthed, not its own and not
    /// detected. Other call sites give a fixed opaque `color`; `lose` shows
    /// `GUI:LoseCash` instead.
    Cash {
        object: u32,
        player: u32,
        amount: i32,
        position: [f32; 3],
        scatter: Option<u32>,
        stealth: bool,
        color: Option<[u8; 3]>,
        lose: bool,
    },
}
/// A terrain decal set by a logic call site (`Drawable::setTerrainDecal`): ArmorUpgrade's
/// TERRAIN_DECAL_CHEMSUIT for Upgrade_AmericaChemicalSuits, CreateCrateDie's
/// TERRAIN_DECAL_CRATE, and NeutronBlastBehavior's TERRAIN_DECAL_NONE on a vehicle it
/// leaves crewless (`None`, until a crew takes the vehicle over).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DecalMark {
    ChemSuit,
    Crate,
    None,
}
/// Where a call site's sound comes from; the client resolves the event name.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SoundSource {
    /// A ThingTemplate Voice*/Sound* field.
    Field(&'static str),
    /// A UnitSpecificSounds entry.
    PerUnit(&'static str),
    /// A MiscAudio field.
    Misc(&'static str),
    /// A field of the template's first module of this name, played only when the
    /// `require` field names an event (the original tests that field).
    Module {
        module: &'static str,
        field: &'static str,
        require: &'static str,
    },
    /// An event by name.
    Named(String),
}
impl SoundSource {
    /// A module field tested by itself.
    pub fn module(module: &'static str, field: &'static str) -> Self {
        SoundSource::Module {
            module,
            field,
            require: field,
        }
    }
}
/// What the client reads each frame for an object's sounds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sounding {
    /// AIInternalMoveToState: the move sounds started so far and whether the move is on.
    pub move_sounds: u32,
    pub moving: bool,
    /// TurretAI's rotation or pitch sound.
    pub turret: bool,
    /// JetAIUpdate's engines (`enableAmbientSound`), for a jet not produced at a
    /// helipad.
    pub engines: Option<bool>,
    /// LANDING_IN_PROGRESS, and whether the jet is at or below the ground (the
    /// landing state's zSlop 0.25).
    pub landing: Option<bool>,
}
/// A weapon fired by name: which, by whom, at where, and when the Weapon was made.
#[derive(Debug, Clone, PartialEq)]
pub struct TempShot {
    pub weapon: String,
    pub source: u32,
    pub target: [f32; 3],
    /// The victim of a shot at an object.
    pub victim: Option<u32>,
    /// The frame the Weapon was made (`m_suspendFXFrame` less SuspendFXDelay).
    pub created: u32,
}
/// One `fireWeaponTemplate` call: who fired which slot at where.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    pub source: u32,
    pub slot: usize,
    /// `m_curBarrel`, the barrel fired.
    pub barrel: u32,
    pub target: [f32; 3],
    /// The victim of a shot at an object rather than a position.
    pub victim: Option<u32>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct World {
    /// Host-derived players and teams (skirmish worlds).
    #[serde(skip)]
    players: Option<Arc<crate::players::Registry>>,
    objects: Vec<Option<Object>>,
    /// GameLogic::m_objVector: object ID -> index into `objects`.
    lookup: Vec<Option<u32>>,
    next_object_id: u32,
    #[serde(skip)]
    templates: Arc<[ThingTemplate]>,
    scheduler: scheduler::Scheduler,
    module_refs: Vec<ModuleRef>,
    random: RandomStreams,
    messages: Vec<MessageRecord>,
    /// Player::m_currentSelection (Squad object IDs in order), per player index.
    selections: BTreeMap<u32, Vec<u32>>,
    /// Player::m_squads: the ten hotkey squads' object IDs in order, per player index.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    squads: BTreeMap<u32, [Vec<u32>; NUM_HOTKEY_SQUADS]>,
    /// AI::m_nextGroupID (AIGroups are created per network message and selection).
    next_group_id: u32,
    /// Team joins so far, stamping `Object::team_joined`.
    #[serde(default)]
    team_joins: u64,
    tick: u32,
    /// Steps whose time was frozen (`GameLogic::update`'s early return), which leave
    /// the logic frame where it was.
    #[serde(default)]
    frozen_steps: u32,
    next_message: usize,
    config_crc: u32,
    terrain: Option<Arc<crate::terrain::Terrain>>,
    partition: Option<crate::partition::Partition>,
    /// Per-player cell shroud, with the partition.
    shroud: Option<crate::shroud::Shroud>,
    physics_enabled: bool,
    physics: BTreeMap<u32, (Handle, crate::physics::Physics)>,
    locomotors: BTreeMap<u32, crate::locomotor::Locomotor>,
    /// The other locomotors of a several-locomotor set (`m_locomotorSet`).
    #[serde(default)]
    spare_locomotors: BTreeMap<u32, SpareLocomotors>,
    /// TheAI->pathfinder() when ground movement is enabled (lent out during callbacks).
    pathfinder: Option<Pathfinder>,
    movement_enabled: bool,
    /// GlobalData m_partitionCellSize (setGoalPositionClipped's fudge).
    partition_cell_size: f32,
    /// Per template: max height above position, center offset and attack
    /// line-of-sight requirement (movement).
    #[serde(skip)]
    attack_geometry: Arc<[(f32, f32, bool)]>,
    /// Per template: has a movement spec (AI objects of it are ground movers).
    #[serde(skip)]
    movers: Arc<[bool]>,
    #[serde(skip)]
    move_priorities: Arc<[i32]>,
    #[serde(skip)]
    group_config: GroupConfig,
    /// `AI::m_nextFormationID`.
    next_formation_id: u32,
    #[serde(skip)]
    collide_config: CollideConfig,
    #[serde(skip)]
    ai_config: AiConfig,
    construction: Option<crate::construction::System>,
    #[serde(skip)]
    retained: RetainedSpecs,
    production: Option<crate::production::System>,
    /// Supply docks and manager lists; interior mutability lets AI callbacks that
    /// only see a read-only world view reserve and release docking slots.
    hub: std::cell::RefCell<crate::supply::Hub>,
    supply_enabled: bool,
    projectiles: Option<projectile::System>,
    /// This frame's `FXList::doFXObj`/`doFXPos` calls from death modules.
    #[serde(skip)]
    effects: Vec<Effect>,
    /// This frame's weapon shots, for the client's FireFX.
    #[serde(skip)]
    shots: Vec<Shot>,
    /// The weapons fired by name this frame, for their FireFX.
    #[serde(skip)]
    temp_shots: Vec<TempShot>,
    /// This frame's client feedback started by logic code (sounds, EVA).
    #[serde(skip)]
    notices: Vec<Notice>,
    /// This frame's body damage state changes.
    #[serde(skip)]
    transitions: Vec<Transition>,
    #[serde(skip)]
    veterancy: Option<crate::veterancy::Rules>,
    pending_destroy: Vec<u32>,
    /// `DeliverPayloadAIUpdate`s and `ParachuteContain`s in flight.
    flights: BTreeMap<u32, payload::Flight>,
    parachutes: BTreeMap<u32, payload::Parachute>,
    pending_blasts: Vec<payload::PendingBlast>,
    /// `WeaponStore::m_weaponDDI`: shots whose damage is still on its way.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    delayed_damage: Vec<projectile::DelayedDamage>,
    /// `WeaponTemplate::m_historicDamage` by weapon: detonation frames and positions.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    historic: BTreeMap<String, Vec<(u32, [f32; 3])>>,
    /// Objects burning (FlammableUpdate awake).
    burning: Vec<u32>,
    /// Objects with subdual damage to heal.
    subdual_healing: Vec<u32>,
    /// `BuildAssistant::m_sellList`, newest first.
    sell_list: Vec<sell::SellInfo>,
    /// `Player::m_upgradesCompleted` / `m_upgradesInProgress` by player index.
    player_upgrades: BTreeMap<u32, crate::upgrade::PlayerState>,
    deposit_upgrade: Option<String>,
    /// Players whose `m_logicalRetaliationModeEnabled` is on (off until a message).
    retaliation: BTreeSet<u32>,
    /// Each player's `ScoreKeeper`.
    scores: BTreeMap<u32, score::ScoreKeeper>,
    /// Each player's `AcademyStats`.
    #[serde(default)]
    academy: BTreeMap<u32, academy::AcademyStats>,
    /// `Player::m_specialPowerReadyTimerList`: (player, power) -> ready frame, in
    /// insertion order per player.
    shared_power_timers: Vec<(u32, String, u32)>,
    /// `Player::changeBattlePlan` counts and bonuses by player.
    battle_plans: BTreeMap<u32, battle_plan::PlayerPlans>,
    /// AISideInfo's SkillSets and the skirmish AI's chosen one, by player.
    ai_skills: BTreeMap<u32, (Option<usize>, Vec<Vec<String>>)>,
    /// `Player` rank and sciences by player.
    ranks: BTreeMap<u32, crate::science::PlayerRank>,
    /// `!ScriptEngine::m_objectsShouldReceiveDifficultyBonus` (OBJECT_ALLOW_BONUSES off).
    #[serde(default)]
    no_difficulty_bonus: bool,
    /// GameLogic m_rankLevelLimit (PLAYER_SET_RANKLEVELLIMIT; 1000 each game).
    #[serde(default = "rank_level_limit")]
    rank_level_limit: i32,
    /// ScriptConditions' s_transportStatuses for UNIT_EMPTIED: (object, frame of the
    /// last check, riders then).
    #[serde(default)]
    transport_statuses: Vec<(u32, u32, usize)>,
    /// ScriptEngine's triggered and completed special power notes (player, power,
    /// source object), taken once read.
    powers_triggered: Vec<(u32, String, u32)>,
    powers_completed: Vec<(u32, String, u32)>,
    /// Player `m_canBuildBase` / `m_canBuildUnits` a script turned off: [base, units].
    #[serde(default)]
    build_disabled: BTreeMap<u32, [bool; 2]>,
    /// The damage type of the hit whose onDie is running is DAMAGE_CRUSH.
    dying_from_crush: bool,
    /// `enableLoadSounds(FALSE)` while a transport creates its payload.
    quiet_loads: bool,
    /// RiderChangeContain `m_containing` while a new rider replaces the old one.
    #[serde(default)]
    rider_containing: bool,
    /// The victory conditions once enabled, and `Player::m_isPlayerDead` flags.
    victory: Option<victory::Victory>,
    dead_players: std::collections::BTreeSet<u32>,
    /// Drawable caption texts (MSG_SET_BEACON_TEXT).
    #[serde(default)]
    captions: BTreeMap<u32, String>,
    /// Players with `!m_listInScoreScreen` (PLAYER_EXCLUDE_FROM_SCORE_SCREEN).
    #[serde(default)]
    unlisted_players: std::collections::BTreeSet<u32>,
    /// Players with `m_unitsShouldHunt` (PLAYER_HUNT).
    #[serde(default)]
    hunting_players: std::collections::BTreeSet<u32>,
    /// GameLogic `m_hulkMaxLifetimeOverride` in frames (SCRIPTING_OVERRIDE_HULK_LIFETIME).
    #[serde(default)]
    hulk_lifetime: Option<i32>,
    /// `!GameLogic::m_isScoringEnabled` (DISABLE_SCORING): the ScoreKeeper counts nothing.
    #[serde(default)]
    scoring_disabled: bool,
    /// ScriptEngine `m_toppleDirections`: a named object's scripted topple direction.
    #[serde(default)]
    topple_directions: Vec<(String, [f32; 3])>,
    /// Each player's TunnelTracker `m_curNemesisID` and `m_nemesisTimestamp`.
    #[serde(default)]
    tunnel_nemesis: BTreeMap<u32, (u32, u32)>,
    /// `Radar::m_radarForceOn`.
    radar_forced: bool,
    /// `Radar::m_radarHidden` (RADAR_DISABLE).
    #[serde(default)]
    radar_hidden: bool,
    /// REFRESH_RADAR calls (`Radar::refreshTerrain`), for the client's radar image.
    #[serde(default)]
    radar_refreshes: u32,
    /// TerrainLogic's m_waterToUpdate (at most MAX_DYNAMIC_WATER).
    #[serde(default)]
    water_updates: Vec<water::Update>,
    stub_updates: u64,
    /// Damage events raised inside death callbacks (which have no event sink),
    /// emitted at the end of the frame in order.
    deferred_events: Vec<Event>,
    #[serde(skip)]
    boundaries: Vec<Boundary>,
    /// Stub module names already recorded as a boundary (once per name).
    #[serde(skip)]
    stubs_reached: BTreeSet<String>,
    /// TheScriptEngine's lists, counters and flags once enabled.
    scripts: Option<Box<crate::scripts::Engine>>,
    /// ScriptEngine::m_namedObjects: map object names in creation order.
    named: Vec<(String, u32)>,
    /// GameLogic::m_controlBarOverrides: ((command set, 1-based slot), button; None
    /// empties the slot).
    #[serde(default)]
    control_bar_overrides: Vec<((String, usize), Option<String>)>,
    /// GameLogic::m_thingTemplateBuildableOverrides (TECHTREE_MODIFY_BUILDABILITY_OBJECT).
    #[serde(default)]
    buildable_overrides: Vec<(String, u8)>,
    /// Player::m_attackedBy: (player, attacker's player) pairs.
    #[serde(default)]
    attacked_by: Vec<(u32, u32)>,
    /// Player::m_attackedFrame by player.
    #[serde(default)]
    attacked_frames: BTreeMap<u32, u32>,
    /// Team instances whose member died while the scripts ran (onUnitDestroyed).
    #[serde(default)]
    team_unit_deaths: Vec<u32>,
    /// The skirmish AI players once enabled.
    skirmish: Option<Box<skirmish_ai::System>>,
    teams: Option<Box<crate::teams::System>>,
    /// ThePolygonTriggerListPtr once enabled, and
    /// GameLogic::m_frameObjectsChangedTriggerAreas.
    #[serde(skip)]
    trigger_areas: Option<Arc<[crate::triggers::TriggerArea]>>,
    triggers_changed: u32,
    /// ScriptEngine `m_frameObjectCountChanged` (notifyOfObjectCreationOrDestruction).
    object_count_changed: u32,
    #[serde(skip)]
    body_rules: body::BodyRules,
    #[serde(skip)]
    waypoints: Arc<[crate::triggers::Waypoint]>,
    /// TerrainLogic's per-bridge damage states, in terrain bridge order.
    #[serde(default)]
    bridge_infos: Vec<landmark::Info>,
    /// TerrainLogic::m_bridgeDamageStatesChanged.
    #[serde(default)]
    bridges_changed: bool,
}

/// One victim's health change from `hit`.
#[derive(Debug, Clone, Copy)]
struct Hit {
    damage_type: crate::damage_types::DamageType,
    /// DamageInfo::in.m_amount, before armor.
    requested: f32,
    damage: f32,
    before: f32,
    health: f32,
    maximum: f32,
    died: bool,
}

/// Immutable template catalogs used by setup and runtime-created objects.
#[derive(Debug, Clone, Default)]
struct RetainedSpecs {
    /// Per-template host specs retained so objects created during play (production)
    /// are registered like setup objects.
    geometries: Arc<[crate::partition::Geometry]>,
    physics_defs: Arc<[Option<crate::physics::Definition>]>,
    move_specs: Arc<[Option<MoveSpec>]>,
    /// Weapons fired by name (`WeaponStore`).
    temp_weapons: Arc<BTreeMap<String, payload::TempWeapon>>,
    /// `ScienceStore` and `RankInfoStore`.
    science: Arc<crate::science::Rules>,
    truck_specs: Arc<[Option<crate::supply::TruckSpec>]>,
    dock_specs: Arc<[Option<Arc<crate::supply::DockSpec>>]>,
    /// `Upgrade` definitions by name.
    upgrades: Arc<BTreeMap<String, crate::upgrade::Template>>,
    /// `CommandButton` definitions by name.
    command_buttons: Arc<BTreeMap<String, crate::command::Button>>,
    /// Each template's `CommandSet` buttons and every set by its own name.
    command_sets: Arc<crate::command::Sets>,
    /// `SpecialPower` definitions by name and each template's special power modules.
    special_powers: Arc<BTreeMap<String, crate::special_power::Template>>,
    special_power_specs: Arc<[crate::special_power::Spec]>,
    /// GameData SpecialPowerViewObject's template.
    view_object: Option<usize>,
    /// Per template: (shroud clearing range, ShroudRevealToAllRange).
    shroud_ranges: Arc<[(f32, f32)]>,
    /// ObjectCreationLists by name.
    ocls: Arc<BTreeMap<String, crate::ocl::Ocl>>,
    /// The THRUST locomotor of each missile template.
    missile_locomotors: Arc<[Option<crate::locomotor::Definition>]>,
}

/// A locomotor set's locomotors besides the current one: each one's Surfaces, and
/// the locomotor itself while it is not current (`current`).
#[derive(Debug, Clone, Serialize, Deserialize)]
struct SpareLocomotors {
    current: usize,
    surfaces: Vec<u32>,
    idle: Vec<Option<crate::locomotor::Locomotor>>,
}
/// Host-prepared ground movement inputs for one template.
#[derive(Debug, Clone, Serialize)]
pub struct MoveSpec {
    pub locomotor: crate::locomotor::Definition,
    /// CrusherLevel.
    #[serde(default)]
    pub crusher_level: i32,
    /// Locomotor CloseEnoughDist.
    pub close_enough: f32,
    #[serde(default)]
    pub close_enough_3d: bool,
    pub crusher: bool,
    /// Locomotor GroupMovementPriority, generated index (back/middle/front).
    pub group_priority: i32,
    /// Locomotor Surfaces mask (the union over the set).
    pub surfaces: u32,
    /// A set of several locomotors (the cliff climbers'): each one's Surfaces and
    /// definition in set order; `locomotor` is the first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternates: Vec<(u32, crate::locomotor::Definition)>,
    pub bounding_radius: f32,
    pub infantry: bool,
    /// KINDOF_ATTACK_NEEDS_LINE_OF_SIGHT && AIData AttackUsesLineOfSight.
    pub line_of_sight: bool,
    /// The SET_TAXIING locomotor set (aircraft on the ground), as its own spec.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taxi: Option<Box<MoveSpec>>,
    /// The SET_NORMAL_UPGRADED locomotor set (`LocomotorSetUpgrade`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upgraded: Option<Box<MoveSpec>>,
    /// Battle drones use SET_PANIC while changing repair spots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panic: Option<Box<MoveSpec>>,
    /// The SET_SUPERSONIC and SET_SLUGGISH sets (jet attack and return runs).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supersonic: Option<Box<MoveSpec>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sluggish: Option<Box<MoveSpec>>,
    /// SET_FREEFALL (an unopened parachute).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freefall: Option<Box<MoveSpec>>,
    /// SET_WANDER (Angry Mob members while ahead of their nexus).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wander: Option<Box<MoveSpec>>,
}

/// Map sides become players MAP_PLAYER_BASE + side index (scenario players stay below).
pub const MAP_PLAYER_BASE: u32 = 1000;
fn uncrushable() -> i32 {
    255
}
impl World {
    /// `UpdateModule::getDisabledTypesToProcess`: whether a module of a disabled object
    /// still runs (`GameLogic::update` runs it when any of the object's disabled types
    /// is in its mask). PhysicsBehavior is checked by its handle.
    fn processes_disabled(module: &ModuleData, d: DisabledTypes) -> bool {
        match module {
            // DISABLEDMASK_ALL.
            ModuleData::SlowDeath { .. }
            | ModuleData::FiringTracker { .. }
            | ModuleData::TempWeaponBonus { .. }
            | ModuleData::StatusDamageHelper { .. }
            | ModuleData::PropagandaTower { .. }
            | ModuleData::Poisoned { .. }
            | ModuleData::OclUpdate { .. } => true,
            // BaseRegenerateUpdate: DISABLED_UNDERPOWERED.
            ModuleData::BaseRegenerate { .. } => d.underpowered,
            // The Spectre and Particle Cannon updates: SUBDUED, UNDERPOWERED, EMP, HACKED.
            ModuleData::SpectreGunship { .. }
            | ModuleData::SpectreDeployment { .. }
            | ModuleData::ParticleCannon { .. } => d.subdued || d.underpowered || d.emp || d.hacked,
            // ProductionUpdate's DisabledTypesToProcess (HELD is not a gate here).
            ModuleData::Production { underpowered, .. } => *underpowered && d.underpowered,
            // AIUpdate, AutoHeal, Countermeasures, Stealth and the rest: HELD or nothing.
            _ => false,
        }
    }
    pub fn player_relationship(&self, from: u32, to: u32) -> crate::players::Relationship {
        use crate::players::Relationship;
        self.players
            .as_ref()
            .and_then(|players| players.relationship(from, to))
            .unwrap_or({
                if from == to {
                    Relationship::Allies
                } else if from < MAP_PLAYER_BASE && to < MAP_PLAYER_BASE {
                    Relationship::Enemies
                } else {
                    Relationship::Neutral
                }
            })
    }
    /// `Player::getRelationship(that->getDefaultTeam())`: the player's override for
    /// the other player's default team, else the players' relationship.
    pub fn player_team_relationship(&self, from: u32, to: u32) -> crate::players::Relationship {
        let team = self
            .players
            .as_ref()
            .and_then(|r| r.player(to))
            .map(|p| p.default_team as u32);
        self.teams
            .as_ref()
            .zip(team)
            .and_then(|(system, team)| system.player_team_relations.get(&from)?.get(&team))
            .copied()
            .unwrap_or_else(|| self.player_relationship(from, to))
    }
    /// `Player::getRelationship(o->getTeam())`: the player's override for the
    /// object's team, else the players' relationship.
    pub(super) fn player_object_relationship(
        &self,
        player: u32,
        o: &Object,
    ) -> crate::players::Relationship {
        self.teams
            .as_ref()
            .zip(o.team_instance)
            .and_then(|(system, team)| system.player_team_relations.get(&player)?.get(&team))
            .copied()
            .unwrap_or_else(|| self.player_relationship(player, o.actor.player))
    }
    /// `Object::getRelationship`: an undetected defector is neutral to all and
    /// everyone's ally; otherwise Team::getRelationship.
    pub(super) fn object_relationship(
        &self,
        a: &Object,
        b: &Object,
    ) -> crate::players::Relationship {
        if self.undetected_defector(a) {
            crate::players::Relationship::Neutral
        } else if self.undetected_defector(b) {
            crate::players::Relationship::Allies
        } else {
            self.team_relationship(a, b)
        }
    }
    pub fn player_allies(&self, from: u32, to: u32) -> bool {
        self.player_relationship(from, to) == crate::players::Relationship::Allies
    }
    pub fn player_enemies(&self, from: u32, to: u32) -> bool {
        self.player_relationship(from, to) == crate::players::Relationship::Enemies
    }
    /// `getIsUndetectedDefector`: ObjectDefectionHelper keeps the status until its
    /// timer ends or the object dies or fires.
    pub(super) fn undetected_defector(&self, o: &Object) -> bool {
        self.tick < o.defector_until && !Self::effectively_dead(o)
    }
    /// Team::getRelationship: `a`'s team override for `b`'s team, then for `b`'s
    /// player; else Player::getRelationship: `a`'s player override for `b`'s team,
    /// then the players' relationship.
    fn team_relationship(&self, a: &Object, b: &Object) -> crate::players::Relationship {
        self.team_relationship_to(a, b.team_instance, b.actor.player)
    }
    /// Team::getRelationship from `a`'s team to `team`, which `player` controls.
    fn team_relationship_to(
        &self,
        a: &Object,
        team: Option<u32>,
        player: u32,
    ) -> crate::players::Relationship {
        if let (Some(system), Some(tb)) = (self.teams.as_ref(), team) {
            if let Some(t) = a
                .team_instance
                .and_then(|ta| system.instances.get(ta as usize))
                && let Some(r) = t
                    .relations
                    .get(&tb)
                    .or_else(|| t.player_relations.get(&player))
            {
                return *r;
            }
            if let Some(r) = system
                .player_team_relations
                .get(&a.actor.player)
                .and_then(|m| m.get(&tb))
            {
                return *r;
            }
        }
        self.player_relationship(a.actor.player, player)
    }
    /// `a->getTeam()->getRelationship(player->getDefaultTeam())`.
    pub(super) fn team_relationship_to_player(
        &self,
        a: &Object,
        player: u32,
    ) -> crate::players::Relationship {
        let team = self
            .players
            .as_ref()
            .and_then(|r| r.player(player))
            .map(|p| p.default_team as u32);
        self.team_relationship_to(a, team, player)
    }
    /// `getRelationship(other) == ALLIES`.
    fn allied(&self, a: &Object, b: &Object) -> bool {
        !self.undetected_defector(a)
            && (self.undetected_defector(b)
                || self.team_relationship(a, b) == crate::players::Relationship::Allies)
    }
    /// `Object::getRelationship` between two objects is ALLIES.
    pub fn objects_allied(&self, a: u32, b: u32) -> bool {
        UnitsView(self).allies(a, b)
    }
    /// `Object::getRelationship` between two objects is ENEMIES.
    pub fn objects_hostile(&self, a: u32, b: u32) -> bool {
        UnitsView(self).enemies(a, b)
    }
    /// `a->getRelationship(b) == ENEMIES`: an undetected defector is NEUTRAL to
    /// everyone and everyone's ally.
    pub(super) fn hostile(&self, a: &Object, b: &Object) -> bool {
        !self.undetected_defector(a)
            && !self.undetected_defector(b)
            && self.team_relationship(a, b) == crate::players::Relationship::Enemies
    }
}
/// The pathfinder's object queries.
struct UnitsView<'a>(&'a World);
impl Units for UnitsView<'_> {
    fn exists(&self, id: u32) -> bool {
        self.0.object(id).is_some()
    }
    fn allies(&self, a: u32, b: u32) -> bool {
        match (self.0.object(a), self.0.object(b)) {
            (Some(a), Some(b)) => self.0.allied(a, b),
            _ => false,
        }
    }
    fn enemies(&self, a: u32, b: u32) -> bool {
        match (self.0.object(a), self.0.object(b)) {
            (Some(a), Some(b)) => self.0.hostile(a, b),
            _ => false,
        }
    }
    fn infantry(&self, id: u32) -> bool {
        self.0
            .object(id)
            .is_some_and(|o| self.0.templates[o.template].is_kind_of("INFANTRY"))
    }
    fn has_ai(&self, id: u32) -> bool {
        // The updating object's module is lent out, but the pathfinder skips itself.
        self.0.object(id).is_some_and(|o| o.ai.is_some())
    }
    fn can_crush_or_squish(&self, a: u32, b: u32) -> bool {
        self.0
            .can_crush_or_squish(a, b, collide::CrushTest::CrushOrSquish)
    }
    fn idle(&self, id: u32) -> bool {
        self.0
            .object(id)
            .and_then(|o| o.ai.as_ref())
            .is_some_and(|a| a.state() == Some(ai::AI_IDLE))
    }
    fn position(&self, id: u32) -> Option<[f32; 3]> {
        self.0.object(id).map(|o| o.position)
    }
    fn path_around(&self, id: u32) -> Option<([f32; 3], f32)> {
        let o = self.0.object(id)?;
        if !self.0.templates[o.template].is_kind_of("AIRCRAFT_PATH_AROUND") {
            return None;
        }
        Some((o.position, self.0.bounding_circle_radius(o.template)?))
    }
    fn closest_path_around(&self, position: [f32; 3], radius: f32) -> Option<u32> {
        self.0.partition.as_ref()?.closest(
            0,
            position,
            radius,
            |other| {
                let (center, bounding) = self.path_around(other)?;
                Some(crate::geometry::boundary_distance(position, center, 0.0, bounding).0)
            },
            |_| true,
        )
    }
    fn can_move_aside(&self, id: u32) -> bool {
        self.0.object(id).is_some_and(|o| {
            o.ai.as_ref()
                .is_some_and(|a| !a.is_moving() && !a.in_attack_state() && !a.is_busy())
                && o.abilities.is_empty()
        })
    }
    fn idle_for_destination(&self, id: u32) -> bool {
        self.0.object(id).is_some_and(|o| {
            o.ai.as_ref()
                .is_some_and(|a| !a.is_moving() && !a.is_busy())
                && o.abilities.is_empty()
        })
    }
}

/// Outputs of the movement services after one AI callback chain.
struct MotionOutcome {
    set_position: Option<[f32; 3]>,
    wake_after: Option<u32>,
    wake_now: bool,
    boundaries: Vec<&'static str>,
    move_away: Vec<u32>,
    allies_depth: u32,
}

/// Read-only world view for AI callbacks.
struct View<'a>(&'a World);
impl ai::World for View<'_> {
    fn closest_repulsor(&self, id: u32, ctx: Option<&motion::Ctx>) -> Option<u32> {
        let position = ctx
            .map(|c| c.position)
            .or(self.0.object(id).map(|o| o.position))?;
        self.0.closest_repulsor(id, position)
    }
    fn repulsed_radius(&self, id: u32) -> f32 {
        self.0.repulsed_radius(id)
    }
    fn wander_about_point_radius(&self, id: u32) -> Option<f32> {
        self.0.wander_about_point_radius(id)
    }
    fn wander_width(&self, id: u32) -> f32 {
        self.0
            .locomotors
            .get(&id)
            .map_or(0.0, |l| l.definition().wander_width)
    }
    fn closest_enemy(
        &self,
        id: u32,
        range: f32,
        qualifiers: ai::Qualifiers,
        ctx: Option<&motion::Ctx>,
    ) -> Option<u32> {
        self.0.find_closest_enemy(id, range, qualifiers, ctx)
    }
    fn squad_live(&self, squad: &[u32]) -> Vec<u32> {
        squad
            .iter()
            .copied()
            .filter(|&id| self.0.selectable(id))
            .collect()
    }
    fn closest_on_squad(&self, id: u32, squad: &[u32]) -> Option<u32> {
        let me = self.0.object(id)?;
        let off = self.0.off_map(me.position);
        let mut best: Option<(u32, f32)> = None;
        for &other in squad {
            let Some(o) = self.0.object(other) else {
                continue;
            };
            if other == id || self.0.off_map(o.position) != off {
                continue;
            }
            let d = rgenerals_compat::numeric::hypot(
                o.position[0] - me.position[0],
                o.position[1] - me.position[1],
            );
            if best.is_none_or(|(_, b)| d < b) {
                best = Some((other, d));
            }
        }
        best.map(|(other, _)| other)
    }
    fn choose_victim_always_normal(&self) -> bool {
        self.0
            .scripts
            .as_ref()
            .is_some_and(|e| e.choose_victim_always_normal)
    }
    fn hunt_target(&self, id: u32, ctx: Option<&motion::Ctx>) -> Option<u32> {
        let found = self
            .0
            .find_closest_enemy(id, 9999.9, ai::Qualifiers::default(), ctx);
        if found.is_some() || !self.units_should_hunt(id) {
            return found;
        }
        let q = ai::Qualifiers {
            no_attack_info: true,
            ..Default::default()
        };
        self.0.find_closest_enemy(id, 9999.9, q, ctx)
    }
    fn units_should_hunt(&self, id: u32) -> bool {
        self.0
            .object(id)
            .is_some_and(|o| self.0.hunting_players.contains(&o.actor.player))
    }
    fn area_target(&self, id: u32, area: usize, ctx: Option<&motion::Ctx>) -> Option<u32> {
        // getAttackInfo applies as in findClosestEnemy.
        let q = ai::Qualifiers {
            area: Some(area),
            ..Default::default()
        };
        self.0.find_closest_enemy(id, 9999.9, q, ctx)
    }
    fn team_attacks_common_target(&self, id: u32) -> bool {
        let Some(instance) = self.0.object(id).and_then(|o| o.team_instance) else {
            return false;
        };
        self.0
            .teams
            .as_ref()
            .is_some_and(|t| t.specs[t.instances[instance as usize].prototype].attack_common_target)
    }
    fn team_target(&self, id: u32) -> Option<u32> {
        let instance = self.0.object(id)?.team_instance?;
        self.0.teams.as_ref()?.instances[instance as usize].common_target
    }
    fn team_target_valid(&self, target: u32) -> bool {
        let w = self.0;
        w.object(target).is_some_and(|o| {
            !(w.stealthed_undetected(target) && o.disguised.is_none())
                && !World::effectively_dead(o)
                && w.contained_by(target).is_none()
                && !w.templates[o.template].is_kind_of("AIRCRAFT")
        })
    }
    fn attack_priority(&self, id: u32, target: u32) -> Option<i32> {
        let info = self.0.object(id)?.attack_info?;
        let target = self.0.object(target)?;
        let set = &self.0.teams.as_ref()?.attack_sets[info];
        Some(set.priority(&self.0.templates[target.template].name))
    }
    fn team_identity(&self, id: u32) -> Option<u32> {
        let o = self.0.object(id)?;
        o.team_instance.or_else(|| o.team.map(|t| t as u32))
    }
    fn can_attack_object_from(&self, id: u32, target: u32, source: CommandSource) -> bool {
        match (self.0.object(id), self.0.object(target)) {
            (Some(me), Some(victim)) => {
                id != target
                    && !World::effectively_dead(me)
                    && !World::effectively_dead(victim)
                    && self.0.able_to_attack(me, victim, false, source).possible()
            }
            _ => false,
        }
    }
    fn able_to_attack_new(&self, id: u32, target: u32) -> bool {
        let (Some(me), Some(victim)) = (self.0.object(id), self.0.object(target)) else {
            return false;
        };
        self.0
            .able_to_attack(me, victim, false, CommandSource::Ai)
            .possible()
    }
    fn waypoint(&self, index: usize) -> Option<([f32; 3], Vec<usize>)> {
        let w = self.0.waypoints.get(index)?;
        let [x, y] = w.position;
        Some(([x, y, self.0.ground_height(x, y)], w.links.clone()))
    }
    fn team_waypoint(&self, id: u32) -> Option<usize> {
        self.0.team_waypoint(id)
    }
    fn team_group_motion(&self, id: u32) -> Option<(f32, [f32; 3])> {
        self.0.team_group_motion(id)
    }
    fn skirmish_team_arrival(&self, id: u32) -> Option<([f32; 3], f32)> {
        self.0.skirmish_team_arrival(id)
    }
    fn guard_target(
        &self,
        id: u32,
        center: [f32; 3],
        range: f32,
        flying_only: bool,
        area: Option<usize>,
        reject_buildings: bool,
    ) -> Option<u32> {
        self.0
            .guard_target(id, center, range, flying_only, area, reject_buildings)
    }
    fn ai_controlled(&self, id: u32) -> bool {
        self.0.ai_controlled(id)
    }
    fn difficulty(&self, id: u32) -> crate::scripts::Difficulty {
        self.0
            .object(id)
            .map_or_default(|o| self.0.player_difficulty(o.actor.player))
    }
    fn sight_scalar(&self, id: u32) -> f32 {
        self.0.object(id).map_or(1.0, |o| o.sight_scalar)
    }
    fn mood_adjusts(&self, id: u32) -> bool {
        let Some(o) = self.0.object(id) else {
            return false;
        };
        let t = &self.0.templates[o.template];
        self.0.ai_controlled(id) && !(t.is_kind_of("INFANTRY") && t.is_kind_of("IGNORED_IN_GUI"))
    }
    fn trigger_area(&self, area: usize) -> Option<([f32; 3], f32)> {
        self.0.trigger_area_shape(area)
    }
    fn triggers_changed(&self) -> u32 {
        self.0.triggers_changed()
    }
    fn attacker_to_return_fire(&self, id: u32) -> Option<u32> {
        self.0.attacker_to_return_fire(id)
    }
    fn last_damage_source(&self, id: u32) -> Option<u32> {
        self.0.object(id).and_then(|o| o.last_damage_source)
    }
    fn now(&self) -> u32 {
        self.0.tick
    }
    fn effectively_dead(&self, id: u32) -> bool {
        self.0.object(id).is_some_and(World::effectively_dead)
    }
    fn exists(&self, id: u32) -> bool {
        self.0.object(id).is_some()
    }
    fn attack_inputs(&self, id: u32, victim: u32) -> attack::Inputs {
        self.0.attack_inputs(id, victim)
    }
    fn position_attack_inputs(&self, id: u32, position: [f32; 3]) -> attack::Inputs {
        self.0.position_attack_inputs(id, position)
    }
    fn position_attack_target(&self, id: u32, position: [f32; 3]) -> Option<motion::AttackTarget> {
        self.0.position_attack_target(id, position)
    }
    fn choose_position_weapon(&self, id: u32) -> Option<usize> {
        self.0.choose_position_weapon(id)
    }
    fn position_turret_inputs(&self, id: u32, position: [f32; 3]) -> Option<crate::turret::Inputs> {
        self.0.position_turret_inputs(id, position)
    }
    fn turret_inputs(&self, id: u32, victim: u32) -> Option<crate::turret::Inputs> {
        self.0.turret_inputs(id, victim)
    }
    fn turret_enabled(&self, id: u32) -> bool {
        self.0.turret_enabled(id)
    }
    fn can_attack(&self, id: u32) -> bool {
        self.0
            .object(id)
            .is_some_and(|o| self.0.is_able_to_attack(o))
    }
    fn choose_weapon(&self, id: u32, victim: u32, from: ai::CommandSource) -> Option<usize> {
        self.0.choose_weapon(id, victim, from)
    }
    fn weapon_lock(&self, id: u32) -> Option<usize> {
        self.0.object(id)?.weapon_lock.map(|(slot, _)| slot)
    }
    fn max_shots(&self, id: u32, slot: usize) -> i32 {
        self.0
            .object(id)
            .and_then(|o| o.max_shots[slot])
            .unwrap_or(ai::NO_MAX_SHOTS_LIMIT)
    }
    fn slot_fires(&self, id: u32, slot: usize) -> bool {
        self.0.object(id).is_some_and(|o| {
            o.weapons(&self.0.templates)
                .is_some_and(|d| d.slot(slot).is_some())
        })
    }
    fn hub(&self) -> Option<std::cell::RefMut<'_, crate::supply::Hub>> {
        self.0.supply_enabled.then(|| self.0.hub.borrow_mut())
    }
    fn facts(&self, id: u32) -> Option<ai::Facts> {
        self.0.object_facts(id)
    }
    fn supply_dock_refused(&self, truck: u32, dock: u32) -> bool {
        if self.0.object(dock).is_some_and(|o| o.sold) {
            return true;
        }
        let Some(player) = self.0.object(truck).map(|o| o.actor.player) else {
            return false;
        };
        !self.0.ai_controlled(truck) && self.0.fully_shrouded_to(dock, player)
    }
    fn has_parking(&self, id: u32) -> bool {
        self.0.parking_spec(id).is_some()
    }
    fn my_drone(&self, id: u32) -> Option<u32> {
        let player = self.0.object(id)?.actor.player;
        self.0
            .objects()
            .find(|o| {
                o.actor.player == player
                    && o.producer == id
                    && self.0.templates[o.template].is_kind_of("DRONE")
            })
            .map(|o| o.actor.id)
    }
    fn rally_point(&self, id: u32) -> Option<[f32; 3]> {
        self.0.production.as_ref()?.queues.get(&id)?.rally
    }
    fn ai_path(&self, id: u32) -> Option<&crate::route::Path> {
        self.0.object(id)?.ai.as_ref()?.motion()?.path()
    }
    fn path_radius(&self, id: u32) -> Option<(i32, bool)> {
        let mover = self.0.mover(self.0.index(id)?)?;
        Some(Pathfinder::radius_and_center(&mover))
    }
    fn enter_guard(&self, id: u32) -> bool {
        self.0
            .object(id)
            .is_some_and(|o| self.0.templates[o.template].enter_guard)
    }
    fn can_enter(&self, id: u32, target: u32, check_capacity: bool, source: CommandSource) -> bool {
        self.0.can_enter_object(id, target, check_capacity, source)
    }
    fn valid_container_for(&self, container: u32, rider: u32, check_capacity: bool) -> bool {
        self.0.valid_container_for(container, rider, check_capacity)
    }
    fn held(&self, id: u32) -> bool {
        self.0.object(id).is_some_and(|o| o.held)
    }
    fn airborne_aircraft(&self, id: u32) -> bool {
        self.0.object(id).is_some_and(|o| {
            o.airborne_target && self.0.templates[o.template].is_kind_of("AIRCRAFT")
        })
    }
    fn unarmed(&self, id: u32) -> bool {
        self.0.object(id).is_some_and(|o| {
            let t = &self.0.templates[o.template];
            o.weapon_set
                .and_then(|s| t.weapon_sets.get(s))
                .is_none_or(|s| s.definitions.is_none() && s.unported.is_none())
        })
    }
    fn contained(&self, id: u32) -> bool {
        self.0.contained_by(id).is_some()
    }
    fn tunnels(&self, id: u32) -> Vec<(u32, [f32; 3])> {
        let Some(o) = self.0.object(id) else {
            return vec![];
        };
        self.0
            .player_tunnels(o.actor.player)
            .into_iter()
            .map(|t| (t, self.0.object(t).unwrap().position))
            .collect()
    }
    fn tunnel_nemesis(&self, id: u32) -> Option<(u32, u32)> {
        let player = self.0.object(id)?.actor.player;
        self.0.tunnel_nemesis.get(&player).copied()
    }
    fn nemesis_valid(&self, target: u32) -> bool {
        self.0.nemesis_valid(target)
    }
    fn nemesis_kind(&self, target: u32) -> bool {
        self.0.nemesis_kind(target)
    }
    fn goal_object_of(&self, id: u32) -> Option<u32> {
        self.0.object(id)?.ai.as_ref()?.goal_object()
    }
    fn tunnel_attacker(&self, id: u32, tunnel: u32, frames: u32) -> Option<u32> {
        let w = self.0;
        let t = w.object(tunnel)?;
        let source = t.last_damage_source?;
        if t.last_damage_frame + frames <= w.tick {
            return None;
        }
        let (me, attacker) = (w.object(id)?, w.object(source)?);
        (w.hostile(me, attacker)
            && w.able_to_attack_as(me, attacker, false, CommandSource::Ai, true)
                .possible())
        .then_some(source)
    }
    fn transport_wanters(&self, id: u32) -> bool {
        self.0.objects.iter().flatten().any(|o| {
            !World::effectively_dead(o) && o.ai.as_ref().and_then(Ai::enter_exit_target) == Some(id)
        })
    }
    fn transport_empty(&self, id: u32) -> bool {
        self.0
            .object(id)
            .is_some_and(|o| World::transport_data_of(o).is_some())
            && self.0.riders(id).is_empty()
    }
    fn above_terrain(&self, id: u32) -> bool {
        self.0
            .object(id)
            .is_some_and(|o| self.0.height_above_terrain(o) > 0.0)
    }
    fn structure_height(&self, id: u32) -> Option<f32> {
        let o = self.0.object(id)?;
        (!World::effectively_dead(o) && self.0.templates[o.template].is_kind_of("STRUCTURE"))
            .then(|| self.0.object_height(id).unwrap_or(0.0))
    }
    fn can_rappel(&self, id: u32) -> bool {
        self.0.can_rappel(id)
    }
    fn can_combat_drop(&self, id: u32, target: u32) -> bool {
        self.0.can_combat_drop(id, target)
    }
    fn rappellers(&self, id: u32) -> Vec<u32> {
        self.0
            .riders(id)
            .into_iter()
            .filter(|&r| self.0.can_rappel(r))
            .collect()
    }
    fn gravity(&self, id: u32) -> f32 {
        self.0
            .physics
            .get(&id)
            .map_or(-1.0, |(_, p)| p.definition().gravity)
    }
    fn transform(&self, id: u32) -> crate::matrix::Matrix {
        let o = self.0.object(id).unwrap();
        let mut m = self
            .0
            .physics
            .get(&id)
            .and_then(|(_, p)| p.rotation())
            .copied()
            .unwrap_or_else(|| crate::matrix::Matrix::from_yaw(o.position, o.angle));
        for (row, v) in m.0.iter_mut().zip(o.position) {
            row[3] = v;
        }
        m
    }
    fn preferred_height(&self, id: u32) -> f32 {
        if self
            .0
            .object(id)
            .is_some_and(|o| o.loco_set != LOCOMOTORSET_TAXIING)
            && let Some(a) = self
                .0
                .locomotors
                .get(&id)
                .and_then(|l| l.definition().air.as_ref())
        {
            return a.preferred_height;
        }
        self.0
            .index(id)
            .and_then(|i| self.0.set_spec(i, LOCOMOTORSET_NORMAL))
            .and_then(|s| s.locomotor.air)
            .map_or(0.0, |a| a.preferred_height)
    }
    fn exit_door(&self, id: u32, container: u32) -> Option<ai::ExitDoor> {
        self.0.exit_door(id, container)
    }
    fn enemies(&self, a: u32, b: u32) -> bool {
        match (self.0.object(a), self.0.object(b)) {
            (Some(a), Some(b)) => self.0.hostile(a, b),
            _ => false,
        }
    }
    fn computer_controlled(&self, id: u32) -> bool {
        self.0
            .object(id)
            .and_then(|o| self.0.players.as_ref()?.player(o.actor.player))
            .is_some_and(|p| p.kind == crate::players::Kind::Computer)
    }
    fn player(&self, id: u32) -> Option<u32> {
        self.0.object(id).map(|o| o.actor.player)
    }
    fn producer(&self, id: u32) -> u32 {
        self.0.object(id).map_or(0, |o| o.producer)
    }
    fn parking_info(&self, id: u32) -> Option<crate::production::PpInfo> {
        let producer = self.0.parking_airfield(self.producer(id))?;
        self.0.pp_info(producer, id)
    }
    fn parking_approach_height(&self, id: u32) -> Option<f32> {
        let producer = self.0.parking_airfield(self.producer(id))?;
        self.0.parking_spec(producer).map(|s| s.approach_height)
    }
    fn touched_down(&self, id: u32) -> bool {
        let (Some(o), Some(t)) = (self.0.object(id), self.0.terrain.as_ref()) else {
            return false;
        };
        let p = o.position;
        let layer = t.highest_layer_for_destination(p);
        let ground = t.layer_height(p[0], p[1], layer) + self.0.carrier_deck_height(id);
        p[2] - 0.25 <= ground
    }
    fn producer_location(&self, id: u32) -> [f32; 3] {
        self.0
            .object(id)
            .and_then(|o| o.jet)
            .map_or([0.0; 3], |j| j.producer_location)
    }
    fn suitable_airfield(&self, id: u32) -> bool {
        self.0.suitable_airfield(id).0.is_some()
    }
    fn object_position(&self, id: u32) -> Option<[f32; 3]> {
        self.0.object(id).map(|o| o.position)
    }
    fn turns_in_place(&self, id: u32) -> bool {
        self.0.turns_in_place(id)
    }
    fn mobile(&self, id: u32) -> bool {
        self.0.object(id).is_some_and(|o| self.0.is_mobile(o))
    }
    fn orientation(&self, id: u32) -> f32 {
        self.0
            .partition
            .as_ref()
            .and_then(|p| p.entry(id))
            .map_or(0.0, |e| e.angle)
    }
    fn hidden_victim(&self, id: u32) -> bool {
        self.0.stealthed_undetected(id) && self.0.disguised_as(id).is_none()
    }
    fn last_attacker(&self, id: u32) -> Option<u32> {
        let o = self.0.object(id)?;
        o.last_damage_source
            .filter(|_| o.last_damage_type != Some(crate::damage_types::DamageType::Healing))
    }
    fn using_ability(&self, id: u32) -> bool {
        self.0.object(id).is_some_and(World::using_ability_status)
    }
    fn clip_goal(&self, id: u32, position: [f32; 3]) -> [f32; 3] {
        self.0.clip_goal_position(id, position)
    }
    fn guard_point_on_map(&self, position: [f32; 3]) -> [f32; 3] {
        self.0.guard_point_on_map(position)
    }
    fn current_slot(&self, id: u32) -> usize {
        self.0.object(id).map_or(0, |o| o.current_slot.get())
    }
    fn contained_weapon_range(&self, id: u32) -> Option<f32> {
        let o = self.0.object(id)?;
        o.contained_by?;
        let Some(weapons) = o.weapons(&self.0.templates) else {
            return Some(-1.0);
        };
        let bonus = self.0.range_bonus(id);
        Some(
            (0..3)
                .filter_map(|slot| weapons.slot_range(slot))
                .map(|r| geometry::effective_range(r.attack_range * bonus))
                .fold(-1.0, f32::max),
        )
    }
    fn container_radius(&self, id: u32) -> f32 {
        self.0
            .object(id)
            .and_then(|o| o.contained_by)
            .and_then(|c| self.0.object(c))
            .and_then(|c| self.0.bounding_circle_radius(c.template))
            .unwrap_or(0.0)
    }
    fn stealth_holds_fire(&self, id: u32) -> bool {
        self.0.object(id).is_some_and(|o| {
            o.stealthed && !(o.contained_by.is_some() && self.0.passenger_may_fire(id))
        })
    }
    fn out_of_ammo(&self, id: u32) -> bool {
        self.0
            .index(id)
            .is_some_and(|index| self.0.out_of_ammo(index))
    }
    fn out_of_special_reload_ammo(&self, id: u32) -> bool {
        self.0
            .index(id)
            .is_some_and(|index| self.0.out_of_special_reload_ammo(index))
    }
    fn reload_data(&self, id: u32) -> Vec<ai::jet::ReloadData> {
        self.0.reload_data(id)
    }
    fn upgrade_complete(&self, id: u32, upgrade: &str) -> bool {
        self.0.object(id).is_some_and(|o| {
            self.0
                .player_upgrades
                .get(&o.actor.player)
                .is_some_and(|s| s.completed.contains(upgrade))
        })
    }
    fn runway_available(&self, id: u32, landing: bool) -> bool {
        self.0.parking_airfield(self.producer(id)).is_some_and(|p| {
            if self.0.deck_spec(p).is_some() {
                self.0.deck_runway_available(p, id, landing)
            } else {
                self.0.runway_available(p, id)
            }
        })
    }
    fn on_deck(&self, id: u32) -> bool {
        self.0.object(id).is_some_and(|o| o.on_deck)
    }
    fn reassign_parking(&self, id: u32) -> bool {
        self.0.object(id).is_some_and(|o| o.reassign_parking)
    }
    fn deck_taxi(&self, id: u32) -> Option<Vec<[f32; 3]>> {
        let producer = self.0.parking_airfield(self.producer(id))?;
        self.0.deck_taxi(producer, id)
    }
    fn deck_creation(&self, id: u32) -> Option<Vec<[f32; 3]>> {
        let producer = self.0.parking_airfield(self.producer(id))?;
        self.0.deck_creation(producer, id)
    }
    fn deck_best_parking(&self, id: u32) -> Option<([f32; 3], bool)> {
        let producer = self.0.parking_airfield(self.producer(id))?;
        self.0.deck_spec(producer)?;
        let (pos, swap) = self.0.deck_best(producer, id)?;
        Some((pos, swap.is_some()))
    }
    fn runway_takeoff_waiter(&self, id: u32) -> Option<u32> {
        let producer = self.0.parking_airfield(self.producer(id))?;
        let p = self.0.production.as_ref()?.parking.get(&producer)?;
        p.runways.iter().map(|r| r.0).find(|&other| {
            other != 0
                && other != id
                && self
                    .0
                    .object(other)
                    .and_then(|o| o.ai.as_ref())
                    .is_some_and(|a| a.state() == Some(ai::jet::TAXI_TO_TAKEOFF))
        })
    }
    fn locomotor_set(&self, id: u32, taxi: bool) -> Option<ai::jet::LocoSet> {
        let index = self.0.index(id)?;
        // The takeoff and landing states allow air locomotion as they choose the set.
        let set = if taxi {
            LOCOMOTORSET_TAXIING
        } else {
            self.0.flying_set(index, LOCOMOTORSET_NORMAL)
        };
        let spec = self.0.set_spec(index, set)?;
        let d = &spec.locomotor;
        Some(ai::jet::LocoSet {
            surfaces: spec.surfaces,
            downhill_only: d.downhill_only,
            close_enough: spec.close_enough,
            max_speed: d.speed,
            min_speed: d
                .air
                .as_ref()
                .and_then(|a| a.wings.as_ref())
                .map_or(0.0, |w| w.min_speed),
            works_when_dead: d.works_when_dead,
            lift: d.air.as_ref().map_or(0.0, |a| a.lift),
        })
    }
    fn closest_of_kind(&self, id: u32, kind: &str) -> Option<u32> {
        self.0.closest_of_kind(id, kind)
    }
    fn find_position_around(
        &self,
        center: [f32; 3],
        options: &crate::supply::FindOptions,
        rng: &mut rgenerals_compat::random::Random,
        ctx: &motion::Ctx,
    ) -> Option<[f32; 3]> {
        self.0
            .find_position_around(center, options, rng, ctx.finder)
    }
    fn attack_target(&self, id: u32, victim: u32) -> Option<motion::AttackTarget> {
        self.0.attack_target(id, victim)
    }
    fn fixed_attack_target(
        &self,
        id: u32,
        victim: u32,
        position: Option<[f32; 3]>,
    ) -> Option<motion::AttackTarget> {
        let o = self.0.object(id)?;
        if self.0.movers.get(o.template).copied().unwrap_or(false) {
            return None;
        }
        match position {
            Some(p) => self.0.any_position_attack_target(id, p),
            None => self.0.any_attack_target(id, victim),
        }
    }
}

impl World {
    pub fn new(s: &Scenario, templates: Arc<[ThingTemplate]>) -> Result<Self, String> {
        Self::with_terrain(s, templates, None)
    }
    pub fn with_terrain(
        s: &Scenario,
        templates: Arc<[ThingTemplate]>,
        terrain: Option<Arc<crate::terrain::Terrain>>,
    ) -> Result<Self, String> {
        if s.terrain.is_some() != terrain.is_some()
            || s.terrain
                .as_ref()
                .zip(terrain.as_ref())
                .is_some_and(|(setup, data)| setup.active_boundary != data.info().active_boundary)
        {
            return Err(
                "scenario terrain must be prepared by the host with its active boundary".into(),
            );
        }
        if s.schema_version != 2
            || s.rules != RULES
            || !(1..=1_000_000).contains(&s.tick_limit)
            || s.objects.is_empty()
            || s.objects.len() > 4096
        {
            return Err("unsupported object scenario version/rules/size".into());
        }
        let maximum_damage = templates
            .iter()
            .flat_map(|t| &t.weapon_sets)
            .filter_map(|s| s.definitions.as_ref())
            .map(|d| d.lead().damage)
            .fold(0.0_f32, f32::max);
        for (index, template) in templates.iter().enumerate() {
            for set in &template.weapon_sets {
                if let Some(d) = &set.definitions {
                    d.validate()?;
                }
            }
            for armor in template.armor_sets.iter().filter_map(|s| s.armor.as_ref()) {
                if !armor.validate() {
                    return Err("invalid armor table".into());
                }
                if armor.0.iter().any(|v| !(maximum_damage * v).is_finite()) {
                    return Err("unsupported cross-template damage numeric domain".into());
                }
            }
            if templates[..index].iter().any(|t| t.name == template.name) {
                return Err(format!("duplicate template {}", template.name));
            }
            for module in &template.modules {
                validate_module(module).map_err(|e| format!("{}: {e}", template.name))?;
            }
        }
        // Configuration identity is serialized once; per-tick checksums are binary.
        let mut config = Crc::default();
        // Presentation draw data is excluded from simulation identity.
        let identity: Vec<_> = templates
            .iter()
            .map(|t| {
                (
                    &t.name,
                    &t.weapon_sets,
                    &t.armor_sets,
                    &t.modules,
                    &t.build_variations,
                    &t.kind_of,
                    t.can_stealth,
                )
            })
            .collect();
        // GameMessages are inputs, not configuration: a session's interactive commands
        // replay from an exported scenario under the same identity.
        let setup = Scenario {
            messages: vec![],
            ..s.clone()
        };
        config.update(&serde_json::to_vec(&(&setup, identity)).map_err(|e| e.to_string())?);
        if let Some(t) = &terrain {
            config.update(b"logical-terrain-v1");
            config.update(&t.identity().to_le_bytes());
        }
        if let Some(r) = &s.players {
            r.validate()?;
            config.update(b"players-v1");
            // Which player this client controls is not shared configuration: every
            // network peer plays the same game from its own seat.
            let shared = crate::players::Registry {
                local: None,
                ..r.clone()
            };
            config.update(&serde_json::to_vec(&shared).map_err(|e| e.to_string())?);
        }
        let mut world = Self {
            players: s.players.clone().map(Arc::new),
            objects: vec![],
            lookup: vec![],
            next_object_id: 1,
            templates: templates.clone(),
            scheduler: Default::default(),
            module_refs: vec![],
            random: RandomStreams::new(s.seed),
            messages: s.messages.clone(),
            selections: BTreeMap::new(),
            squads: BTreeMap::new(),
            next_group_id: 0,
            team_joins: 0,
            tick: 0,
            frozen_steps: 0,
            next_message: 0,
            config_crc: config.value(),
            terrain,
            partition: None,
            shroud: None,
            physics_enabled: false,
            physics: BTreeMap::new(),
            locomotors: BTreeMap::new(),
            spare_locomotors: BTreeMap::new(),
            pathfinder: None,
            movement_enabled: false,
            partition_cell_size: 0.0,
            attack_geometry: Arc::new([]),
            movers: Arc::new([]),
            move_priorities: Arc::new([]),
            group_config: GroupConfig::default(),
            next_formation_id: 1,
            collide_config: CollideConfig::default(),
            ai_config: AiConfig::default(),
            construction: None,
            retained: RetainedSpecs::default(),
            production: None,
            hub: Default::default(),
            supply_enabled: false,
            projectiles: None,
            effects: vec![],
            shots: vec![],
            temp_shots: vec![],
            notices: vec![],
            transitions: vec![],
            veterancy: None,
            pending_destroy: vec![],
            flights: BTreeMap::new(),
            parachutes: BTreeMap::new(),
            pending_blasts: vec![],
            delayed_damage: vec![],
            historic: BTreeMap::new(),
            subdual_healing: vec![],
            burning: vec![],
            sell_list: vec![],
            player_upgrades: BTreeMap::new(),
            deposit_upgrade: None,
            retaliation: BTreeSet::new(),
            scores: BTreeMap::new(),
            academy: BTreeMap::new(),
            shared_power_timers: vec![],
            battle_plans: BTreeMap::new(),
            ai_skills: BTreeMap::new(),
            ranks: BTreeMap::new(),
            no_difficulty_bonus: false,
            rank_level_limit: rank_level_limit(),
            transport_statuses: vec![],
            powers_triggered: vec![],
            powers_completed: vec![],
            build_disabled: BTreeMap::new(),
            dying_from_crush: false,
            quiet_loads: false,
            rider_containing: false,
            victory: None,
            dead_players: Default::default(),
            captions: Default::default(),
            unlisted_players: Default::default(),
            hunting_players: Default::default(),
            hulk_lifetime: None,
            scoring_disabled: false,
            topple_directions: vec![],
            tunnel_nemesis: BTreeMap::new(),
            // A replay's startNewGame: `Radar::forceOn` for its ReplayObserver.
            radar_forced: s.players.as_ref().is_some_and(|r| {
                r.local
                    .and_then(|l| r.player(l))
                    .is_some_and(|p| p.key == "ReplayObserver")
            }),
            radar_hidden: false,
            radar_refreshes: 0,
            water_updates: vec![],
            stub_updates: 0,
            deferred_events: vec![],
            boundaries: vec![],
            stubs_reached: BTreeSet::new(),
            scripts: None,
            named: vec![],
            control_bar_overrides: vec![],
            buildable_overrides: vec![],
            attacked_by: vec![],
            attacked_frames: BTreeMap::new(),
            team_unit_deaths: vec![],
            skirmish: None,
            teams: None,
            trigger_areas: None,
            triggers_changed: 0,
            object_count_changed: 0,
            body_rules: Default::default(),
            waypoints: Arc::new([]),
            bridge_infos: vec![],
            bridges_changed: false,
        };
        for setup in &s.objects {
            let id = world.new_object(setup)?;
            // GameLogic::startNewGame: a map object takes getLayerForDestination's
            // layer, so one placed on a bridge starts on the deck.
            if let (Some(t), Some(index)) = (world.terrain.clone(), world.index(id)) {
                let layer =
                    t.layer_for_destination(world.objects[index].as_ref().unwrap().position);
                world.set_object_layer(index, layer);
            }
        }
        if s.victory {
            let mut players: Vec<u32> = s
                .objects
                .iter()
                .map(|o| o.player)
                .filter(|&p| p < MAP_PLAYER_BASE)
                .collect();
            if let Some(c) = &s.construction {
                players.extend(c.players.iter().map(|p| p.player));
            }
            world.enable_victory(players);
        }
        let mut previous = 0;
        for m in &s.messages {
            if m.tick < previous || m.tick >= s.tick_limit || m.player == 0 {
                return Err("invalid message order/tick/player".into());
            }
            previous = m.tick;
        }
        Ok(world)
    }
    /// ThingFactory::newObject -> Object::Object -> GameLogic::registerObject.
    fn new_object(&mut self, setup: &Setup) -> Result<u32, String> {
        // An object answers to its team's controlling player: a default team handed
        // over by doTransferTeamToPlayer makes its player's new objects (death debris
        // and OCL creations on getDefaultTeam) the new owner's.
        let transferred;
        let setup = match self.players.as_ref() {
            Some(r) if setup.team.is_none() => match r.player(setup.player) {
                Some(p) if r.teams[p.default_team].owner != setup.player => {
                    transferred = Setup {
                        player: r.teams[p.default_team].owner,
                        team: Some(r.teams[p.default_team].name.clone()),
                        ..setup.clone()
                    };
                    &transferred
                }
                _ => setup,
            },
            _ => setup,
        };
        // Object::setTeam: "to prevent spawning useful units for a player after he
        // dies", a dead player's new objects join the neutral player's default team.
        let neutral;
        let setup = if self.dead_players.contains(&setup.player) {
            neutral = Setup {
                player: MAP_PLAYER_BASE,
                team: None,
                ..setup.clone()
            };
            &neutral
        } else {
            setup
        };
        if setup.player == 0
            || setup
                .position
                .iter()
                .any(|v| !v.is_finite() || v.abs() > 100_000.0)
            || !setup.aim_inputs.relative_angle.is_finite()
            || !setup.aim_inputs.aim_delta.is_finite()
            || !setup.angle.is_finite()
            || setup.angle.abs() > 100.0
        {
            return Err("invalid object player, position or aim setup".into());
        }
        let id = match setup.id {
            Some(id) if id == 0 || id >= MAX_OBJECT_ID || self.object(id).is_some() => {
                return Err(format!("invalid/duplicate object identity {id}"));
            }
            // Explicit setup identities advance the allocator past themselves.
            Some(id) => {
                self.next_object_id = self.next_object_id.max(id + 1);
                id
            }
            None => {
                let id = self.next_object_id;
                if id >= MAX_OBJECT_ID {
                    return Err("object identities exhausted".into());
                }
                self.next_object_id += 1;
                id
            }
        };
        let find = |name: &str| self.templates.iter().position(|t| t.name == name);
        let mut template =
            find(&setup.unit).ok_or_else(|| format!("unknown template {}", setup.unit))?;
        // ThingFactory::newObject: a random build variation replaces the template
        // when that variation exists.
        let variations = &self.templates[template].build_variations;
        if !variations.is_empty() {
            let which = self.random.logic.int(0, variations.len() as i32 - 1) as usize;
            if let Some(found) = find(&variations[which]) {
                template = found;
            }
        }
        let data = self.templates[template].clone();
        if let Some(tags) = &setup.module_tags {
            for (index, tag) in tags.iter().enumerate() {
                if tags[..index].contains(tag)
                    || !data
                        .modules
                        .iter()
                        .any(|m| !m.helper && m.data.tag() == tag)
                {
                    return Err(format!("unknown/duplicate module tag {tag}"));
                }
            }
        }
        let specs: Vec<&ModuleSpec> = data
            .modules
            .iter()
            .filter(|m| {
                m.helper
                    || setup
                        .module_tags
                        .as_ref()
                        .is_none_or(|tags| tags.iter().any(|t| t == m.data.tag()))
            })
            .collect();
        // Body: the first module with a body interface (duplicates are a debug crash).
        let body = specs
            .iter()
            .find(|m| m.interfaces & MODULEINTERFACE_BODY != 0);
        // WeaponSet::updateWeaponSet and ActiveBody::validateArmorAndDamageFX with no
        // set flags; the body's health comes from its own module.
        let (weapon_set, armor_set) = (data.weapon_set(0), data.armor_set(0));
        let weapons = data.weapons(weapon_set);
        let (health, max_health) = match body.map(|m| &m.data) {
            Some(ModuleData::ActiveBody {
                initial_health,
                max_health,
                ..
            }) => (*initial_health, *max_health),
            _ => (0.0, 0.0),
        };
        let active = matches!(body.map(|m| &m.data), Some(ModuleData::ActiveBody { .. }));
        let ammo = match weapons.and_then(|d| d.weapon(0)) {
            Some(w) if active && w.clip_size == 0 => i32::MAX as u32,
            Some(w) if active => w.clip_size,
            _ => 0,
        };
        // Object::Object: modules are constructed in behavior order; constructor
        // effects run as each module is created, before registration.
        let now = self.tick;
        let mut handles = vec![];
        let mut para_rates = [0.0; 2];
        let mut emp_target_scale = 1.0;
        let mut enemy_scan = None;
        let mut ai = None;
        for (slot, spec) in specs.iter().enumerate() {
            let handle = (spec.interfaces & MODULEINTERFACE_UPDATE != 0).then(|| {
                let handle = self.scheduler.create(spec.phase);
                assert_eq!(handle, self.module_refs.len());
                self.module_refs.push(ModuleRef { object: id, slot });
                handle
            });
            let mut draws = vec![];
            // LifetimeUpdate's constructor: a HULK under the script's hulk lifetime
            // override lives exactly that long.
            let hulk = match (&spec.data, self.hulk_lifetime) {
                (ModuleData::Lifetime { .. }, Some(frames)) if data.is_kind_of("HULK") => {
                    Some(frames)
                }
                _ => None,
            };
            for step in &spec.construct {
                let step = match (step, hulk) {
                    (
                        &ConstructStep::WakeRandom {
                            phase,
                            at_least_one,
                            ..
                        },
                        Some(frames),
                    ) => ConstructStep::WakeRandom {
                        phase,
                        lo: frames,
                        hi: frames,
                        at_least_one,
                    },
                    _ => step.clone(),
                };
                draws.extend(self.apply_step(&step, handle, now));
            }
            if matches!(spec.data, ModuleData::Parachute { .. }) && draws.len() == 2 {
                para_rates = [draws[0], draws[1]];
            }
            if matches!(spec.data, ModuleData::Emp { .. }) && !draws.is_empty() {
                emp_target_scale = draws[0];
            }
            if matches!(spec.data, ModuleData::EnemyNear { .. }) && !draws.is_empty() {
                enemy_scan = Some(draws[0] as u32);
            }
            if let ModuleData::AiUpdate {
                force_idle_frames,
                mood,
                ref turrets,
                ..
            } = spec.data
            {
                let mut module = Ai::new(force_idle_frames);
                module.set_mood(mood);
                if let ModuleData::AiUpdate {
                    chinook: Some(ref data),
                    ..
                } = spec.data
                {
                    module.set_chinook(data.clone());
                }
                if let ModuleData::AiUpdate {
                    railed: Some(_), ..
                } = spec.data
                {
                    module.set_railed();
                }
                if let ModuleData::AiUpdate {
                    flight_deck: true, ..
                } = spec.data
                {
                    module.set_deck();
                }
                if let ModuleData::AiUpdate { jet: Some(j), .. } = &spec.data {
                    let helipad = self.templates[template].is_kind_of("PRODUCED_AT_HELIPAD");
                    module.set_jet(j, helipad);
                }
                let t = &self.templates[template];
                if t.is_kind_of("PORTABLE_STRUCTURE")
                    && t.is_kind_of("CAN_ATTACK")
                    && !t.is_kind_of("IMMOBILE")
                {
                    module.set_portable();
                }
                for &data in turrets {
                    module.set_turret(data, now, &mut self.random.logic);
                }
                ai = Some(module);
            }
            if let Some(handle) = handle {
                handles.push(handle);
            }
        }
        let team = match &self.players {
            None if setup.team.is_some() => return Err("object team without players".into()),
            None => None,
            Some(r) => {
                let player = r
                    .player(setup.player)
                    .ok_or_else(|| format!("object player {} is not registered", setup.player))?;
                let team = match &setup.team {
                    Some(name) => r.team(name).ok_or_else(|| format!("unknown team {name}"))?,
                    None => player.default_team,
                };
                if r.teams[team].owner != setup.player {
                    return Err(format!(
                        "team {} belongs to another player",
                        r.teams[team].name
                    ));
                }
                Some(team)
            }
        };
        let index = self.objects.len() as u32;
        self.team_joins += 1;
        self.objects.push(Some(Object {
            occlusion_safe: self.tick + OCCLUSION_DELAY,
            team,
            team_instance: team.filter(|_| self.teams.is_some()).map(|t| t as u32),
            team_joined: self.team_joins,
            attack_info: None,
            actor: Actor {
                id,
                player: setup.player,
                health,
                ammo,
                ready_at: 0,
                target: None,
                shots: 0,
                death_tick: None,
            },
            position: setup.position,
            triggers: Default::default(),
            angle: setup.angle,
            template,
            modules: specs.iter().map(|m| m.data.clone()).collect(),
            conditions: Default::default(),
            handles: handles.clone(),
            has_body: body.is_some(),
            aim: setup.aim_inputs.clone(),
            ai: None,
            reloading: false,
            last_shot: None,
            death: None,
            experience: 0,
            level: 0,
            max_health,
            initial_health: None,
            vision_range: None,
            dozer_idle_since: specs
                .iter()
                .any(|s| {
                    matches!(
                        s.data,
                        ModuleData::AiUpdate {
                            dozer_bored_frames: Some(_),
                            ..
                        }
                    )
                })
                .then_some(self.tick),
            debris_model: None,
            debris_anim: None,
            last_damage_source: None,
            last_damage_player: None,
            last_damage_template: None,
            custom_color: None,
            script_unstealthed: false,
            unrecruitable: false,
            dozer_disabled: false,
            last_damage_type: None,
            last_damage_frame: u32::MAX,
            last_damage_cleared: std::cell::Cell::new(false),
            last_healing_frame: u32::MAX,
            born: self.tick,
            power_creator: None,
            sold: false,
            healer: None,
            healer_until: 0,
            pre_attack_until: 0,
            leech: [false; 3],
            scatter_unused: Default::default(),
            last_collidee: None,
            underpowered: false,
            difficulty_bonus: false,
            battle_plan: Default::default(),
            paralyzed_until: 0,
            emp_until: 0,
            leaflet_start: 0,
            emp_start: None,
            emp_target_scale,
            emp_downed: false,
            launcher: Default::default(),
            formation_id: 0,
            formation_offset: [0.0; 2],
            height_die: Default::default(),
            spectre: None,
            portable_rider: None,
            homing_target: None,
            bunker_victim: None,
            experience_sink: None,
            neutron: None,
            neutron_waves: None,
            firestorm: None,
            car_bomb: false,
            disabled_edge: false,
            shadows_disabled: false,
            hijacked: false,
            hijack: None,
            mob: None,
            health_box_offset: [0.0; 3],
            rail: specs.iter().find_map(|m| match &m.data {
                ModuleData::Railroad { data, .. } => Some(Box::new(railroad::State::new(data))),
                _ => None,
            }),
            bridge: specs
                .iter()
                .any(|m| matches!(m.data, ModuleData::Bridge { .. }))
                .then(Box::default),
            tower_of: 0,
            damage_weapons: specs
                .iter()
                .enumerate()
                .filter(|(_, m)| matches!(m.data, ModuleData::FireWeaponWhenDamaged { .. }))
                .map(|(slot, _)| (slot, damage_weapon::Clocks::new(self.tick)))
                .collect(),
            demo_trap: Default::default(),
            cooldown_ocl: BTreeMap::new(),
            bus: None,
            second_life_pending: None,
            dynamic_shroud: specs.iter().find_map(|m| match &m.data {
                ModuleData::DynamicShroud { data, .. } => {
                    Some(shroud::DynamicShroud::new(data, self.tick))
                }
                _ => None,
            }),
            vision_spied: BTreeMap::new(),
            spy: BTreeMap::new(),
            hacked: false,
            hacked_until: 0,
            hacking: None,
            special_objects: BTreeMap::new(),
            ability_laser: None,
            sticky_target: None,
            masked: false,
            sticky_frames: (0, 0),
            sticky_ping: 0,
            para_rates,
            // BattlePlanUpdate's constructor: "lock it just till the weapon is empty or
            // the attack is done" (LOCKED_TEMPORARILY, PRIMARY).
            weapon_lock: specs
                .iter()
                .any(|m| matches!(m.data, ModuleData::BattlePlan { .. }))
                .then_some((0, false)),
            max_shots: [None; 3],
            barrel: [(0, 0); 3],
            deploy: (deploy::State::ReadyToMove, 0),
            deploy_frame: None,
            assault: Default::default(),
            payload_created: false,
            disguise: None,
            disguise_player: None,
            disguise_enabled: false,
            disguised: None,
            disguise_transition: (0, false, false),
            disguise_fade: None,
            plain_layer: 0,
            scuttle_at: None,
            booby_trapped: false,
            hole: None,
            checkpoint: None,
            enemy_near: enemy_scan.map(checkpoint::EnemyNear::new),
            steering: Default::default(),
            on_deck: false,
            reassign_parking: false,
            no_attack: false,
            railed: specs.iter().find_map(|m| match &m.data {
                ModuleData::AiUpdate {
                    railed: Some(prefix),
                    ..
                } => Some(Box::new(railed::RailedAi::new(prefix))),
                _ => None,
            }),
            deposit: deposit::Deposit::new(
                self.tick,
                specs.iter().find_map(|m| match m.data {
                    ModuleData::AutoDeposit { frames, .. } => Some(frames),
                    _ => None,
                }),
            ),
            unselectable: false,
            selectable: self.templates[template].is_kind_of("SELECTABLE"),
            second_life: false,
            // A DeployStyleAIUpdate's turret works only once deployed.
            turret_disabled: specs.iter().any(|m| {
                matches!(m.data, ModuleData::BattlePlan { .. })
                    || matches!(&m.data, ModuleData::AiUpdate { deploy: Some(d), .. } if d.turrets_only_when_deployed)
            }),
            command_set_override: None,
            can_stealth: false,
            bonus_condition: 0,
            temp_bonus: None,
            horde: Default::default(),
            decal_mark: None,
            propaganda: Default::default(),
            stealth_granted: 0,
            grant_radius: None,
            mine: None,
            minefield: Default::default(),
            heal_stopped: false,
            heal_undone: Vec::new(),
            overcharge: false,
            rods_extended: false,
            streams: [None; 3],
            stream: None,
            locomotor_upgrade: false,
            passengers_fire_upgrade: false,
            beam: None,
            cannon_status: payload::CannonStatus::default(),
            cannon_beam_sound: false,
            flame: Default::default(),
            abilities: vec![],
            powers_paused: false,
            hunt_button: None,
            slaver: None,
            slave: Default::default(),
            drone_spotting: false,
            unmanned: false,
            evac: 0,
            next_ocl: 0,
            ocl_started: 0,
            ocl_faction: None,
            float_enabled: None,
            tensile: Default::default(),
            stealthed: false,
            repulsor: false,
            stealth_allowed: 0,
            detected_until: 0,
            airborne_target: false,
            defector_until: 0,
            defector_fx: None,
            point_defense: BTreeMap::new(),
            cleanup: BTreeMap::new(),
            countermeasures: specs
                .iter()
                .enumerate()
                .filter_map(|(slot, m)| match &m.data {
                    ModuleData::Countermeasures { data, .. } => {
                        Some((slot, countermeasures::Countermeasures::new(data)))
                    }
                    _ => None,
                })
                .collect(),
            moved_to_base: false,
            topple: None,
            structure_death: BTreeMap::new(),
            poison: BTreeMap::new(),
            subdual_damage: 0.0,
            subdual_countdown: 0,
            gaining_subdual: false,
            subdued: false,
            indestructible: false,
            script_status: ScriptStatus::default(),
            freefall_disabled: false,
            default_disabled: false,
            default_disabled_until: 0,
            ignore_collisions_with: None,
            drawable_fade: None,
            detected_status: false,
            wet: false,
            wave_guide: None,
            heal_soonest: BTreeMap::new(),
            heal_scan: 0,
            spawn_states: BTreeMap::new(),
            spawn_point_occupiers: Vec::new(),
            held: false,
            contained_by: None,
            contained_frame: 0,
            garrisoned: false,
            contain: None,
            upgraded: vec![],
            experience_scalar: 1.0,
            subobject_visibility: vec![],
            upgrade_conditions: vec![],
            radar_extend: None,
            object_upgrades: Default::default(),
            special_powers: vec![],
            last_look: None,
            last_value: None,
            last_reveal_all: None,
            reveal_hidden: false,
            shroud_clearing_range: None,
            sight_scalar: 1.0,
            detector_enabled: None,
            current_slot: std::cell::Cell::new(weapons.map_or(0, Definitions::lead_slot)),
            slots: SlotState::loaded(weapons),
            weapon_set_flags: 0,
            weapon_set,
            ignoring_stealth: false,
            armor_set_flags: 0,
            armor_set,
            force_reload_at: 0,
            status_damage: None,
            target_faerie_fire: false,
            firing_victim: None,
            consecutive_shots: 0,
            cooldown_at: 0,
            captured: false,
            continuous_fire: 0,
            loco_set: LOCOMOTORSET_NORMAL,
            producer: 0,
            jet: None,
        }));
        if self.lookup.len() <= id as usize {
            self.lookup.resize(id as usize + 1, None);
        }
        self.lookup[id as usize] = Some(index);
        // The constructor's unit-count notice, then the placement's position change.
        self.trigger_object_changed(index as usize);
        self.trigger_moved(index as usize);
        // onObjectCreated in behavior order: the ported AI builds its state machine
        // and enters AIIdleState; stubs apply their recorded effects.
        for spec in &specs {
            if matches!(spec.data, ModuleData::AiUpdate { .. }) {
                let mut module = ai.take().unwrap();
                // The constructor's setAttitude and attack priority set from the team
                // prototype.
                if let Some(t) = team {
                    module.set_attitude(self.players.as_ref().unwrap().teams[t].attitude);
                    if let Some(set) = self.prototype_attack_set(t) {
                        self.objects[index as usize].as_mut().unwrap().attack_info = Some(set);
                    }
                }
                let mut rng = self.random.logic.clone();
                module.on_object_created(&View(self), id, &mut rng);
                self.random.logic = rng;
                self.objects[index as usize].as_mut().unwrap().ai = Some(module);
            }
            if matches!(spec.data, ModuleData::Transport { .. }) {
                self.create_contain_payloads(index as usize);
            }
            for step in &spec.created {
                self.apply_step(step, None, now);
            }
        }
        // Object::initObject: the difficulty bonus, then the battle plan bonuses.
        if !self.no_difficulty_bonus {
            self.set_receiving_difficulty_bonus(index as usize, true);
        }
        self.battle_plan_new_object(index as usize);
        if self.objects[index as usize]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .any(|m| matches!(m, ModuleData::MobMember { .. }))
        {
            self.create_mob_member(index as usize);
        }
        let trap = self.objects[index as usize]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .find_map(|m| match m {
                ModuleData::DemoTrap { data, .. } => Some(data.clone()),
                _ => None,
            });
        if let Some(data) = trap {
            self.create_demo_trap(index as usize, &data);
        }
        // StealthUpdate's constructor: m_stealthAllowedFrame = frame + StealthDelay
        // (unsigned: the UINT_MAX default wraps to the frame before).
        let tick = self.tick;
        let o = self.objects[index as usize].as_mut().unwrap();
        if let Some(delay) = o.modules.iter().find_map(|m| match m {
            ModuleData::Stealth { delay, .. } => Some(*delay),
            _ => None,
        }) {
            o.stealth_allowed = tick.wrapping_add(delay);
        }
        self.create_special_powers(index as usize);
        // Object::onObjectCreated: run the upgrade modules with the owner's upgrades.
        self.update_upgrade_modules(index as usize);
        self.veterancy_gain_create(index as usize);
        // BattlePlanUpdate and CleanupHazardUpdate::onObjectCreated set WEAPONSET_VETERAN.
        if specs.iter().any(|m| {
            matches!(
                m.data,
                ModuleData::BattlePlan { .. } | ModuleData::CleanupHazard { .. }
            )
        }) {
            self.set_weapon_set_flag(index as usize, crate::weapon_set::WEAPONSET_VETERAN, true);
        }
        self.cleanup_created(index as usize);
        if !self.objects[index as usize]
            .as_ref()
            .unwrap()
            .conditions
            .constructing
        {
            self.lock_weapon_build_complete(index as usize);
        }
        if let Some(p) = &mut self.production
            && p.specs[template].is_some()
        {
            p.queues.insert(id, Default::default());
        }
        // GameLogic::registerObject: unscheduled updates wake now (frame >= 1).
        for &handle in &handles {
            self.scheduler.register(handle, now);
        }
        // A stub without an update acts through its object's events (create, collide,
        // contain, damage, special power): it is reachable once the object exists.
        for spec in &specs {
            if let ModuleData::Stub { name, .. } = &spec.data
                && spec.interfaces & MODULEINTERFACE_UPDATE == 0
            {
                self.stub_reached(id, name);
            }
        }
        Ok(id)
    }
    /// One constructor effect; a logic real draw returns its value.
    fn apply_step(
        &mut self,
        step: &ConstructStep,
        handle: Option<Handle>,
        now: u32,
    ) -> Option<f32> {
        match *step {
            ConstructStep::Wake { phase, delay } => {
                self.scheduler
                    .construct_wake(handle.unwrap(), now, delay, phase);
            }
            ConstructStep::WakeRandom {
                phase,
                lo,
                hi,
                at_least_one,
            } => {
                let mut delay = self.random.logic.int(lo, hi) as u32;
                if at_least_one && delay < 1 {
                    delay = 1;
                }
                self.scheduler
                    .construct_wake(handle.unwrap(), now, delay, phase);
            }
            ConstructStep::LogicInt { lo, hi } => {
                return Some(self.random.logic.int(lo, hi) as f32);
            }
            ConstructStep::LogicReal { lo, hi } => {
                return Some(self.random.logic.real(lo, hi));
            }
            ConstructStep::ClientReal { lo, hi } => {
                self.random.client.real(lo, hi);
            }
        }
        None
    }
    /// Drops destroyed objects' empty slots between frames once they outnumber the
    /// living, keeping creation order, so walking the objects costs the living
    /// count (as GameLogic's object list does) rather than every object ever made.
    fn compact_objects(&mut self) {
        let live = self.objects.iter().filter(|o| o.is_some()).count();
        if self.objects.len() < 2 * live + 64 {
            return;
        }
        self.objects.retain(Option::is_some);
        for (index, o) in self.objects.iter().enumerate() {
            let id = o.as_ref().unwrap().actor.id;
            self.lookup[id as usize] = Some(index as u32);
        }
    }
    pub fn objects(&self) -> impl Iterator<Item = &Object> {
        self.objects.iter().flatten()
    }
    pub fn templates(&self) -> &[ThingTemplate] {
        &self.templates
    }
    pub fn scheduler(&self) -> &scheduler::Scheduler {
        &self.scheduler
    }
    pub fn module_refs(&self) -> &[ModuleRef] {
        &self.module_refs
    }
    pub fn random(&self) -> &RandomStreams {
        &self.random
    }
    /// `AIGuardMachine::getStdGuardRange` of an object with an AI.
    pub fn std_guard_range(&self, id: u32) -> Option<f32> {
        let o = self.object(id)?;
        Some(o.ai()?.std_guard_range(self.ai_controlled(id), o.sight()))
    }
    /// Whether a non-human player controls the object (no registry: human).
    fn ai_controlled(&self, id: u32) -> bool {
        let player = self.object(id).map(|o| o.actor.player);
        self.players
            .as_ref()
            .zip(player)
            .and_then(|(r, p)| r.player(p))
            .is_some_and(|p| p.kind != crate::players::Kind::Human)
    }
    /// Player::getPlayerDifficulty; worlds without a registry use global Normal.
    fn player_difficulty(&self, player: u32) -> crate::scripts::Difficulty {
        self.players
            .as_ref()
            .and_then(|r| r.player(player))
            .map_or_default(|p| p.difficulty)
    }
    /// Host-derived players and teams (skirmish worlds).
    pub fn players(&self) -> Option<&crate::players::Registry> {
        self.players.as_deref()
    }
    /// The name of an object's team.
    pub fn team_name(&self, id: u32) -> Option<&str> {
        let team = self.object(id)?.team?;
        Some(&self.players.as_ref()?.teams[team].name)
    }
    /// The name of an object's attack priority set (None: the default set).
    pub fn attack_set_name(&self, id: u32) -> Option<&str> {
        let set = self.object(id)?.attack_info?;
        Some(&self.teams.as_ref()?.attack_sets[set].name)
    }
    pub fn messages(&self) -> &[MessageRecord] {
        &self.messages
    }
    /// Append a host GameMessage (interactive input) to the current frame's command
    /// list, after the frame's recorded messages, under the scenario message rules.
    /// A scenario listing the resulting `messages()` replays it exactly.
    pub fn queue_message(&mut self, record: MessageRecord) -> Result<(), String> {
        if record.tick != self.tick || record.player == 0 {
            return Err("messages are queued for the current frame of a real player".into());
        }
        let at = self.next_message
            + self.messages[self.next_message..]
                .iter()
                .take_while(|m| m.tick <= record.tick)
                .count();
        self.messages.insert(at, record);
        Ok(())
    }
    pub fn selection(&self, player: u32) -> &[u32] {
        self.selections.get(&player).map_or(&[], Vec::as_slice)
    }
    /// `Squad::getLiveObjects` of a hotkey squad: its existing, selectable objects
    /// (`getAllObjects` prunes the missing ones).
    pub fn squad_live_objects(&self, player: u32, hotkey: usize) -> Vec<u32> {
        self.squads
            .get(&player)
            .and_then(|s| s.get(hotkey))
            .into_iter()
            .flatten()
            .copied()
            .filter(|&id| self.selectable(id))
            .collect()
    }
    /// `Player::getSquadNumberForObject`: the first hotkey squad holding the object.
    pub fn squad_number(&self, player: u32, id: u32) -> Option<usize> {
        self.squads
            .get(&player)?
            .iter()
            .position(|s| s.contains(&id))
    }
    pub fn next_group_id(&self) -> u32 {
        self.next_group_id
    }
    /// Stub update calls so far (diagnostic; not part of the checksum).
    pub fn stub_updates(&self) -> u64 {
        self.stub_updates
    }
    /// Unported continuations reached so far (diagnostic; not in the checksum).
    pub fn boundaries(&self) -> &[Boundary] {
        &self.boundaries
    }
    fn index(&self, id: u32) -> Option<usize> {
        self.lookup
            .get(id as usize)
            .copied()
            .flatten()
            .map(|i| i as usize)
    }
    /// OBJECT_STATUS_BURNED.
    pub fn burned(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| o.flame.burned)
    }
    pub fn object(&self, id: u32) -> Option<&Object> {
        self.objects[self.index(id)?].as_ref()
    }
    fn effectively_dead(o: &Object) -> bool {
        o.has_body && o.actor.health <= 0.0
    }
    /// `Object::isEffectivelyDead` for the client: dead once killed; an InactiveBody
    /// (a beacon, health 0) lives until then.
    pub fn is_effectively_dead(&self, id: u32) -> bool {
        self.object(id).is_none_or(|o| {
            let inactive = (o.modules.iter()).any(|m| matches!(m, ModuleData::InactiveBody { .. }));
            o.actor.death_tick.is_some() || (!inactive && Self::effectively_dead(o))
        })
    }
    /// The model conditions this object's modules set beyond the damage state, weapon
    /// set and the game client's own: PowerPlantUpdate's rods, FlammableUpdate's AFLAME and
    /// SMOLDERING (set with OBJECT_STATUS_BURNED, never cleared) and BURNED.
    pub fn module_flags(&self, id: u32) -> Vec<&'static str> {
        let Some(o) = self.object(id) else {
            return vec![];
        };
        let c = &o.conditions;
        [
            (c.power_plant_upgrading, "POWER_PLANT_UPGRADING"),
            (c.power_plant_upgraded, "POWER_PLANT_UPGRADED"),
            (o.flame.aflame, "AFLAME"),
            (o.flame.burned, "SMOLDERING"),
            (c.burned, "BURNED"),
            (
                c.cheering_until.is_some_and(|t| self.tick < t),
                "SPECIAL_CHEERING",
            ),
        ]
        .into_iter()
        .filter_map(|(on, flag)| on.then_some(flag))
        .collect()
    }
    /// `Weapon::createLaser`'s end point: a victim object's position, raised 10 unless
    /// it is a projectile or an airborne target so the beam misses its feet, else the
    /// shot's destination.
    pub fn laser_end(&self, victim: Option<u32>, destination: [f32; 3]) -> [f32; 3] {
        let Some(o) = victim.and_then(|v| self.object(v)) else {
            return destination;
        };
        let [x, y, z] = o.position;
        if self.templates[o.template].is_kind_of("PROJECTILE") || o.airborne_target {
            [x, y, z]
        } else {
            [x, y, z + 10.0]
        }
    }
    /// `Object::isAboveTerrain`.
    pub fn above_terrain(&self, id: u32) -> bool {
        self.object(id)
            .is_some_and(|o| self.height_above_terrain(o) > 0.0)
    }
    /// `Object::isUsingAirborneLocomotor`: the current locomotor's legal surfaces,
    /// including changes between taxiing and flying sets.
    pub fn using_airborne_locomotor(&self, id: u32) -> bool {
        self.locomotors.contains_key(&id)
            && self
                .index(id)
                .and_then(|i| self.mover(i))
                .is_some_and(|m| m.surfaces & crate::pathfinding::LOCOMOTORSURFACE_AIR != 0)
    }
    /// `Thing::isAboveTerrainOrWater`: water Z when submerged terrain has water,
    /// otherwise height above the object's terrain/bridge layer.
    pub fn above_terrain_or_water(&self, id: u32) -> bool {
        let Some(o) = self.object(id) else {
            return false;
        };
        let [x, y, z] = o.position;
        match self.pathfinder.as_ref().and_then(|p| p.water_height(x, y)) {
            Some(water) if water > self.ground_height(x, y) => z > water,
            _ => self.height_above_terrain(o) > 0.0,
        }
    }
    /// GameData PartitionCellSize, retained when the host installs the partition.
    pub fn partition_cell_size(&self) -> f32 {
        self.partition_cell_size
    }
    pub fn terrain(&self) -> Option<&crate::terrain::Terrain> {
        self.terrain.as_deref()
    }
    /// The shared terrain, for a client's camera to follow its heights.
    pub fn terrain_arc(&self) -> Option<Arc<crate::terrain::Terrain>> {
        self.terrain.clone()
    }
    /// Host projects original geometry and GameData cell size; core owns all
    /// registration, transforms, deferred coverage and destruction thereafter.
    pub fn enable_partition(
        &mut self,
        cell_size: f32,
        geometries: &[crate::partition::Geometry],
    ) -> Result<(), String> {
        if self.partition.is_some() || self.tick != 0 || geometries.len() != self.templates.len() {
            return Err("partition must be prepared once before simulation".into());
        }
        let extent = self
            .terrain
            .as_ref()
            .ok_or("partition requires terrain extent")?
            .info()
            .extent;
        let mut partition = crate::partition::Partition::new(
            [extent.lo[0], extent.lo[1]],
            [extent.hi[0], extent.hi[1]],
            cell_size,
        )?;
        self.partition_cell_size = cell_size;
        self.retained.geometries = geometries.into();
        for o in self.objects() {
            partition.register(
                o.actor.id,
                o.position,
                o.angle,
                geometries[o.template],
                self.templates[o.template].is_kind_of("IMMOBILE"),
            )?;
        }
        // GameLogic::startNewGame primes coverage before the first frame.
        partition.update();
        let mut identity = Crc::default();
        identity.update(&self.config_crc.to_le_bytes());
        identity.update(b"partition-position-v1");
        identity.update(
            &serde_json::to_vec(&(partition.report().config, geometries))
                .map_err(|e| e.to_string())?,
        );
        self.config_crc = identity.value();
        self.partition = Some(partition);
        Ok(())
    }
    pub fn partition(&self) -> Option<&crate::partition::Partition> {
        self.partition.as_ref()
    }
    pub fn enable_physics(
        &mut self,
        definitions: &[Option<crate::physics::Definition>],
    ) -> Result<(), String> {
        if self.partition.is_none()
            || self.physics_enabled
            || self.tick != 0
            || definitions.len() != self.templates.len()
        {
            return Err(
                "physics must be prepared once with terrain/partition before simulation".into(),
            );
        }
        let mut modules = BTreeMap::new();
        for (handle, reference) in self.module_refs.iter().enumerate() {
            let o = self.object(reference.object).unwrap();
            if matches!(o.modules[reference.slot], ModuleData::Physics { .. }) {
                let d = definitions[o.template]
                    .clone()
                    .ok_or("missing physics definition")?;
                if modules
                    .insert(o.actor.id, (handle, crate::physics::Physics::new(d)?))
                    .is_some()
                {
                    return Err("multiple PhysicsBehavior modules not supported".into());
                }
            }
        }
        let mut identity = Crc::default();
        identity.update(&self.config_crc.to_le_bytes());
        identity.update(b"ground-physics-v1");
        identity.update(&serde_json::to_vec(&definitions).map_err(|e| e.to_string())?);
        self.config_crc = identity.value();
        self.physics_enabled = true;
        self.retained.physics_defs = definitions.into();
        self.physics = modules;
        Ok(())
    }
    /// `Drawable::calcPhysicsXform` inputs for a FOUR_WHEELS, TREADS, HOVER or WINGS
    /// current locomotor; None for other appearances and while DISABLED_HELD
    /// (`applyPhysicsXform`).
    /// The object has a FloatUpdate, whose update rocks its drawable like a buoy.
    pub fn floats(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| {
            o.modules
                .iter()
                .any(|m| matches!(m, ModuleData::Float { .. }))
        })
    }
    pub fn client_physics(&self, id: u32) -> Option<crate::locomotor::ClientPhysics<'_>> {
        use crate::locomotor::{Appearance, Overlap};
        let locomotor = self.locomotors.get(&id)?;
        let d = locomotor.definition();
        let appearance = if d.thrust.is_some() {
            Appearance::Thrust
        } else if d.air.is_some() || d.ground_hover.is_some() {
            Appearance::HoverOrWings
        } else if d.treads {
            Appearance::Treads
        } else {
            match d.wheels.as_ref()? {
                w if w.motorcycle => Appearance::Motorcycle(w),
                w => Appearance::Wheels(w),
            }
        };
        let (_, physics) = self.physics.get(&id)?;
        let o = self.object(id)?;
        if o.held {
            return None;
        }
        let angle = self.orientation(id)?;
        let state = physics.snapshot();
        // getLayerHeight(pos, obj->getLayer(), &normal): a bridge deck's normal.
        let normal = self
            .terrain
            .as_ref()
            .filter(|t| t.sample(o.position[0], o.position[1]).is_ok())
            .map_or([0.0, 0.0, 1.0], |t| {
                t.layer_height_normal(o.position[0], o.position[1], Self::object_layer(o))
                    .1
            });
        let geometry = self.retained.geometries[o.template];
        let damaged = self
            .body_damage(id)
            .is_some_and(|b| b >= body::BodyDamage::ReallyDamaged);
        // calcPhysicsXformTreads smashes through shrubbery.
        let overlap = state
            .current_overlap
            .and_then(|other| self.object(other))
            .filter(|t| !self.templates[t.template].is_kind_of("SHRUBBERY"))
            .map(|t| {
                let kind = &self.templates[t.template];
                Overlap {
                    offset: [t.position[0] - o.position[0], t.position[1] - o.position[1]],
                    radius: ability::bounding_circle(self.retained.geometries[t.template]),
                    height: self.attack_geometry.get(t.template).map_or(0.0, |g| g.0),
                    flat: kind.is_kind_of("LOW_OVERLAPPABLE")
                        || kind.is_kind_of("INFANTRY")
                        || (t.conditions.front_crushed && t.conditions.back_crushed),
                }
            });
        Some(crate::locomotor::ClientPhysics {
            sway: &d.sway,
            appearance,
            direction: [
                rgenerals_compat::numeric::cos(angle),
                rgenerals_compat::numeric::sin(angle),
            ],
            velocity: state.velocity,
            acceleration: state.previous_acceleration,
            motive: physics.motive(self.tick),
            normal,
            height: self.height_above_terrain(o),
            airborne: self.significantly_above_terrain(o),
            major: geometry.major,
            minor: geometry.minor,
            bounding_radius: ability::bounding_circle(geometry),
            max_speed: if damaged { d.damaged_speed } else { d.speed },
            turning: locomotor.snapshot().turning,
            overlap,
            previous_overlap: state.previous_overlap.is_some(),
        })
    }
    pub fn physics_report(&self) -> Option<crate::physics::Report> {
        self.physics_enabled.then(|| crate::physics::Report {
            objects: self
                .physics
                .iter()
                .map(|(&id, (_, p))| crate::physics::ObjectReport {
                    id,
                    definition: p.definition().clone(),
                    state: p.snapshot().clone(),
                })
                .collect(),
            locomotors: (!self.locomotors.is_empty()).then(|| crate::locomotor::Report {
                objects: self
                    .locomotors
                    .iter()
                    .map(|(&id, l)| crate::locomotor::ObjectReport {
                        id,
                        definition: l.definition().clone(),
                        state: l.snapshot().clone(),
                        object_braking: self.physics[&id].1.locomotor_braking(),
                    })
                    .collect(),
            }),
        })
    }
    /// Ground movement for every AI object whose template has a spec: legs
    /// locomotor (three constructor draws, object-ID order, after creation),
    /// AIUpdateInterface movement state and the original Pathfinder with each
    /// mover's initial position occupancy.
    pub fn enable_movement(
        &mut self,
        specs: &[Option<MoveSpec>],
        heights: &[[f32; 2]],
        grid: &crate::pathfinding::GroundGrid,
    ) -> Result<(), String> {
        if !self.physics_enabled
            || self.tick != 0
            || self.movement_enabled
            || specs.len() != self.templates.len()
            || heights.len() != self.templates.len()
            || heights.iter().flatten().any(|h| !h.is_finite())
            || self.terrain.as_ref().map(|t| t.identity()) != Some(grid.terrain().identity())
        {
            return Err("movement requires a fresh physics world on the same terrain".into());
        }
        let mut finder = Pathfinder::new(grid)?;
        let mut identity = Crc::default();
        identity.update(&self.config_crc.to_le_bytes());
        identity.update(b"ground-movement-v1");
        identity.update(&grid.summary().identity.to_le_bytes());
        identity.update(&serde_json::to_vec(&(specs, heights)).map_err(|e| e.to_string())?);
        self.attack_geometry = heights
            .iter()
            .zip(specs)
            .map(|(&[top, center], s)| (top, center, s.as_ref().is_some_and(|s| s.line_of_sight)))
            .collect();
        self.movers = specs.iter().map(Option::is_some).collect();
        self.move_priorities = specs
            .iter()
            .map(|s| s.as_ref().map_or(1, |s| s.group_priority))
            .collect();
        // Locomotor set changes during attachment read the retained specs.
        self.retained.move_specs = specs.into();
        for index in 0..self.objects.len() {
            let Some(o) = &self.objects[index] else {
                continue;
            };
            let id = o.actor.id;
            // startNewGame: addObjectToPathfindMap as each object is created.
            if let Some(fp) = self.footprint(index) {
                finder.classify_object_footprint(&fp, true, self.tick);
            }
            let o = self.objects[index].as_ref().unwrap();
            let Some(spec) = &specs[o.template] else {
                continue;
            };
            if o.ai.is_none() || !self.physics.contains_key(&id) {
                continue;
            }
            self.attach_mover(&mut finder, index, spec)?;
        }
        self.config_crc = identity.value();
        self.pathfinder = Some(finder);
        self.movement_enabled = true;
        Ok(())
    }
    /// A mover's locomotor, motion state and initial pathfinder occupancy.
    fn attach_mover(
        &mut self,
        finder: &mut Pathfinder,
        index: usize,
        spec: &MoveSpec,
    ) -> Result<(), String> {
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        if !spec.locomotor.validate() || !(0..=2).contains(&spec.group_priority) {
            return Err("invalid legs locomotor definition".into());
        }
        let position = o.position;
        let locomotor = self.new_locomotors(id, spec)?;
        let o = self.objects[index].as_ref().unwrap();
        let mover = Mover {
            id,
            bounding_radius: spec.bounding_radius,
            crusher: spec.crusher,
            human: true,
            infantry: spec.infantry,
            vehicle: self.templates[o.template].is_kind_of("VEHICLE"),
            dozer: self.templates[o.template].is_kind_of("DOZER"),
            harvester: self.templates[o.template].is_kind_of("HARVESTER"),
            no_collide: self.templates[o.template].is_kind_of("NO_COLLIDE"),
            surfaces: spec.surfaces,
            downhill_only: spec.locomotor.downhill_only,
            ignored_obstacle: 0,
            can_path_through_units: false,
            // JetAIUpdate::isDoingGroundMovement is false even while taxiing.
            airborne: spec.locomotor.air.is_some() || self.jet_module(index),
            aircraft: self.templates[o.template].is_kind_of("AIRCRAFT"),
            adjusts_aircraft_destination: spec.locomotor.air.is_some(),
            wings: spec
                .locomotor
                .air
                .as_ref()
                .is_some_and(|a| a.wings.is_some()),
            not_path_around: 0,
            // Object::m_layer as set before the mover existed (a map object on a deck).
            layer: Self::object_layer(o),
            minor_radius: self.partition.as_ref().and_then(|p| p.entry(id)).map_or(
                spec.bounding_radius,
                |e| match e.geometry.shape {
                    crate::partition::Shape::Box => e.geometry.minor,
                    _ => e.geometry.major,
                },
            ),
        };
        let max_speed = locomotor.max_speed(false);
        self.objects[index]
            .as_mut()
            .unwrap()
            .ai
            .as_mut()
            .unwrap()
            .set_motion({
                let mut motion = Motion::new(mover, spec.close_enough, max_speed);
                motion.works_when_dead = locomotor.works_when_dead();
                motion.mover.adjusts_aircraft_destination = spec.locomotor.air.is_some();
                motion.set_close_enough_3d(spec.close_enough_3d);
                motion
            });
        self.locomotors.insert(id, locomotor);
        finder.update_pos(&mover, position);
        if self.jet_module(index) {
            // JetAIUpdate::onObjectCreated: no air locomotion, the taxiing set.
            self.objects[index].as_mut().unwrap().jet = Some(JetFlags::default());
            self.choose_locomotor_set(index, true)?;
        }
        Ok(())
    }
    /// Each firing weapon slot's clip for JetOrHeliReloadAmmoState
    /// (`getClipReloadTime` with the weapon bonus).
    fn reload_data(&self, id: u32) -> Vec<ai::jet::ReloadData> {
        let Some(index) = self.index(id) else {
            return vec![];
        };
        let o = self.objects[index].as_ref().unwrap();
        let Some(d) = o.weapons(&self.templates) else {
            return vec![];
        };
        let bonus = self.weapon_bonus(o, self.weapon_bonus_flags(index));
        let rate = bonus.field(crate::veterancy::RATE_OF_FIRE);
        (0..3)
            .filter_map(|slot| {
                let w = d.slot(slot)?;
                let remaining = if slot == 0 {
                    o.actor.ammo
                } else {
                    o.slots[slot - 1].ammo
                };
                Some(ai::jet::ReloadData {
                    slot,
                    remaining: if w.clip_size == 0 {
                        remaining
                    } else {
                        remaining.min(w.clip_size)
                    },
                    clip: w.clip_size,
                    reload_frames: real_to_int_floor(w.reload_frames as f32 / rate) as u32,
                })
            })
            .collect()
    }
    /// The object's JetAIUpdateModuleData.
    pub(super) fn jet_data(&self, index: usize) -> Option<JetData> {
        self.objects[index]
            .as_ref()?
            .modules
            .iter()
            .find_map(|m| match m {
                ModuleData::AiUpdate { jet, .. } => *jet,
                _ => None,
            })
    }
    /// The object's AI is a JetAIUpdate.
    fn jet_module(&self, index: usize) -> bool {
        self.objects[index]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .any(|m| matches!(m, ModuleData::AiUpdate { jet: Some(_), .. }))
    }
    /// `AIUpdateInterface::chooseLocomotorSet` (JetAIUpdate's override forces the
    /// taxiing set without air locomotion): a new current locomotor, constructed with
    /// its random draws.
    fn choose_locomotor_set(&mut self, index: usize, taxi: bool) -> Result<(), String> {
        let set = if taxi {
            LOCOMOTORSET_TAXIING
        } else {
            LOCOMOTORSET_NORMAL
        };
        self.choose_set(index, set)
    }
    /// JetAIUpdate::chooseLocomotorSet's override: the taxiing set without air
    /// locomotion, else the attack set while it persists, else the return set.
    fn effective_set(&self, index: usize, set: u8) -> u8 {
        let o = self.objects[index].as_ref().unwrap();
        if o.ai.as_ref().is_some_and(Ai::chinook_landed) {
            return LOCOMOTORSET_TAXIING;
        }
        let (Some(j), Some(d)) = (o.jet, self.jet_data(index)) else {
            return set;
        };
        if !j.allow_air_loco {
            LOCOMOTORSET_TAXIING
        } else if j.attack_loco_expire != 0 {
            d.attacking_set
        } else if j.special_return {
            d.returning_set
        } else {
            set
        }
    }
    /// `effective_set` with air locomotion allowed.
    fn flying_set(&self, index: usize, set: u8) -> u8 {
        let o = self.objects[index].as_ref().unwrap();
        match (o.jet, self.jet_data(index)) {
            (Some(j), Some(d)) if j.attack_loco_expire != 0 => d.attacking_set,
            (Some(j), Some(d)) if j.special_return => d.returning_set,
            _ => set,
        }
    }
    /// The template's locomotor set `set` (None: the template has no such set).
    fn set_spec(&self, index: usize, set: u8) -> Option<MoveSpec> {
        let o = self.objects[index].as_ref().unwrap();
        let normal = self.retained.move_specs[o.template].as_ref()?;
        if o.slave.panic {
            return Some(normal.panic.as_deref().unwrap_or(normal).clone());
        }
        match set {
            LOCOMOTORSET_TAXIING => normal.taxi.as_deref().cloned(),
            LOCOMOTORSET_SUPERSONIC => normal.supersonic.as_deref().cloned(),
            LOCOMOTORSET_SLUGGISH => normal.sluggish.as_deref().cloned(),
            LOCOMOTORSET_PANIC => normal.panic.as_deref().cloned(),
            mob::LOCOMOTORSET_WANDER => normal.wander.as_deref().cloned(),
            LOCOMOTORSET_FREEFALL => normal.freefall.as_deref().cloned(),
            _ => Some(match (&normal.upgraded, o.locomotor_upgrade) {
                (Some(u), true) => (**u).clone(),
                _ => normal.clone(),
            }),
        }
    }
    /// `chooseLocomotorSet(set)`: a template without the set keeps its locomotor.
    fn choose_set(&mut self, index: usize, set: u8) -> Result<(), String> {
        let set = self.effective_set(index, set);
        if self.objects[index].as_ref().unwrap().loco_set == set {
            return Ok(());
        }
        self.install_locomotor(index, set)
    }
    fn install_locomotor(&mut self, index: usize, set: u8) -> Result<(), String> {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        let Some(spec) = self.set_spec(index, set) else {
            return Ok(());
        };
        let locomotor = self.new_locomotors(id, &spec)?;
        let max_speed = locomotor.max_speed(false);
        let works_when_dead = locomotor.works_when_dead();
        let o = self.objects[index].as_mut().unwrap();
        o.loco_set = set;
        if let Some(motion) = o.ai.as_mut().and_then(Ai::motion_mut) {
            motion.mover.adjusts_aircraft_destination = spec.locomotor.air.is_some();
            motion.mover.wings = spec
                .locomotor
                .air
                .as_ref()
                .is_some_and(|a| a.wings.is_some());
            motion.set_close_enough_3d(spec.close_enough_3d);
            motion.set_locomotor(
                spec.surfaces,
                spec.locomotor.downhill_only,
                spec.close_enough,
                max_speed,
                works_when_dead,
            );
        }
        self.locomotors.insert(id, locomotor);
        self.choose_good_locomotor(index);
        Ok(())
    }
    /// `LocomotorSet::addLocomotor` for each of the set's locomotors in order (each
    /// constructed with its draws). Returns the first; the others wait as spares.
    fn new_locomotors(
        &mut self,
        id: u32,
        spec: &MoveSpec,
    ) -> Result<crate::locomotor::Locomotor, String> {
        let first =
            crate::locomotor::Locomotor::new(spec.locomotor.clone(), &mut self.random.logic)?;
        self.spare_locomotors.remove(&id);
        if spec.alternates.len() > 1 {
            let mut idle = vec![None];
            for (_, d) in &spec.alternates[1..] {
                idle.push(Some(crate::locomotor::Locomotor::new(
                    d.clone(),
                    &mut self.random.logic,
                )?));
            }
            let surfaces = spec.alternates.iter().map(|a| a.0).collect();
            self.spare_locomotors.insert(
                id,
                SpareLocomotors {
                    current: 0,
                    surfaces,
                    idle,
                },
            );
        }
        Ok(first)
    }
    /// `AIUpdateInterface::chooseGoodLocomotorFromCurrentSet`: the set's first
    /// locomotor legal on the object's pathfind cell (a cliff climber's cliff
    /// locomotor on a cliff); none legal keeps the current one. A new locomotor
    /// drops precise-Z, ultra-accurate and no-slow-down movement.
    fn choose_good_locomotor(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        let (Some(spare), Some(finder)) =
            (self.spare_locomotors.get_mut(&id), self.pathfinder.as_ref())
        else {
            return;
        };
        let layer =
            o.ai.as_ref()
                .and_then(Ai::motion)
                .map_or(crate::route::LAYER_GROUND, |m| m.mover.layer);
        let acceptable = finder.surfaces_at(layer, o.position);
        let Some(pick) = spare.surfaces.iter().position(|s| s & acceptable != 0) else {
            return;
        };
        if pick == spare.current {
            return;
        }
        let Some(mut next) = spare.idle[pick].take() else {
            return;
        };
        next.set_ultra_accurate(false);
        next.set_precise_z(false);
        let (downhill_only, works_when_dead) =
            (next.definition().downhill_only, next.works_when_dead());
        let previous = self.locomotors.insert(id, next);
        spare.idle[spare.current] = previous;
        spare.current = pick;
        if let Some(m) = self.objects[index]
            .as_mut()
            .unwrap()
            .ai
            .as_mut()
            .and_then(Ai::motion_mut)
        {
            m.locomotor_changed(downhill_only, works_when_dead);
        }
    }
    /// `AIUpdateInterface::setLocomotorUpgrade`: SET_NORMAL_UPGRADED on the next choice,
    /// which the original makes at once for an object on its normal set.
    pub(super) fn upgrade_locomotor(&mut self, index: usize) {
        let o = self.objects[index].as_mut().unwrap();
        o.locomotor_upgrade = true;
        if o.loco_set == LOCOMOTORSET_NORMAL && o.ai.is_some() {
            let _ = self.install_locomotor(index, LOCOMOTORSET_NORMAL);
        }
    }
    /// `JetAIUpdate::getProducerLocation`: a jet holding a parking space at its
    /// (living, unsold) airfield stays on the taxiing set; otherwise air locomotion is
    /// allowed and the normal set chosen.
    pub(super) fn jet_producer_location(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let Some(jet) = o.jet else {
            return;
        };
        if jet.has_producer_location {
            return;
        }
        let (id, producer) = (o.actor.id, o.producer);
        let producer_location = self.object(producer).unwrap_or(o).position;
        let parked =
            self.parking_airfield(producer).is_some() && self.has_reserved_space(producer, id);
        self.objects[index].as_mut().unwrap().jet = Some(JetFlags {
            allow_air_loco: !parked,
            has_producer_location: true,
            producer_location,
            ..jet
        });
        self.choose_locomotor_set(index, parked)
            .expect("validated locomotor set");
    }
    /// aiDoCommand's overrides for one script or AI order: JetAIUpdate (a parked jet
    /// takes off first; one taking off or landing waits) and HackInternetAIUpdate (a
    /// hacking Hacker packs up first). True when the order was held.
    pub(super) fn order_held(&mut self, id: u32, source: CommandSource, cmd: JetCommand) -> bool {
        self.jet_gate(id, source, cmd) || self.hack_gate(id, source, cmd)
    }
    /// JetAIUpdate::aiDoCommand's interception: true when the command was stored as
    /// pending (taking off or landing, or parked: then the takeoff starts).
    pub(super) fn jet_gate(&mut self, id: u32, source: CommandSource, cmd: JetCommand) -> bool {
        let Some(index) = self.index(id) else {
            return false;
        };
        if self.objects[index].as_ref().unwrap().jet.is_none() {
            return false;
        }
        self.jet_producer_location(index);
        let o = self.objects[index].as_ref().unwrap();
        let jet = o.jet.unwrap();
        let Some(ai) = o.ai.as_ref() else {
            return false;
        };
        if !ai.allowed(&View(self), o.actor.id, false, source) {
            return true;
        }
        let set_pending = |w: &mut Self| {
            w.objects[index]
                .as_mut()
                .unwrap()
                .jet
                .as_mut()
                .unwrap()
                .pending = Some((cmd, source));
        };
        if ai.jet_takeoff_or_landing() {
            set_pending(self);
            return true;
        }
        let idle = matches!(cmd, JetCommand::Idle);
        // Told to idle while reloading: keep reloading, idle afterward.
        if idle && ai.state() == Some(ai::jet::RELOAD_AMMO) {
            set_pending(self);
            return true;
        }
        // Told to idle in the air: go home and land.
        if idle
            && o.airborne_target
            && !self.templates[o.template].is_kind_of("PRODUCED_AT_HELIPAD")
        {
            self.jet_rehome_for_landing(index);
            self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
                ai.jet_return_for_landing(view, id, rng, effects, ctx)
            });
            return true;
        }
        // ENTER/GET_REPAIRED at the airfield it is already parked at: ignored.
        if let JetCommand::Enter(target) | JetCommand::GetRepaired(target) = cmd
            && self.jet_parked_at(index, target)
        {
            return true;
        }
        if !jet.allow_air_loco && !idle {
            set_pending(self);
            self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
                ai.jet_take_off(view, id, rng, effects, ctx)
            });
            return true;
        }
        // aiDoCommand: guard orders may be interrupted to reload and resumed.
        let j = self.objects[index].as_mut().unwrap().jet.as_mut().unwrap();
        j.pending = None;
        j.resume = matches!(
            cmd,
            JetCommand::GuardPosition(..)
                | JetCommand::GuardObject(..)
                | JetCommand::GuardArea(..)
                | JetCommand::Hunt
                | JetCommand::GuardRetaliate(..)
        )
        .then_some((cmd, source));
        false
    }
    /// `privateGuardPosition` for one object.
    pub(super) fn guard_position_order(
        &mut self,
        id: u32,
        position: [f32; 3],
        mode: u8,
        source: CommandSource,
    ) {
        let Some(o) = self.object(id) else { return };
        let t = &self.templates[o.template];
        let mobile = self.is_mobile(o) && !t.is_kind_of("PROJECTILE");
        self.command(id, source, |ai, view, rng, effects, data, ctx| {
            let ModuleData::AiUpdate {
                forbid_player_commands,
                ..
            } = *data
            else {
                unreachable!()
            };
            ai.guard_position(
                view,
                id,
                rng,
                effects,
                ctx,
                position,
                mode,
                mobile,
                forbid_player_commands,
                source,
            )
        });
    }
    /// aiGuardObject for one unit.
    pub(super) fn guard_object_order(
        &mut self,
        id: u32,
        target: u32,
        mode: u8,
        source: CommandSource,
    ) {
        let Some(o) = self.object(id) else { return };
        if self.object(target).is_none() {
            return;
        }
        let t = &self.templates[o.template];
        let mobile = self.is_mobile(o) && !t.is_kind_of("PROJECTILE");
        self.command(id, source, |ai, view, rng, effects, data, ctx| {
            let ModuleData::AiUpdate {
                forbid_player_commands,
                ..
            } = *data
            else {
                unreachable!()
            };
            ai.guard_object(
                view,
                id,
                rng,
                effects,
                ctx,
                target,
                mode,
                mobile,
                forbid_player_commands,
                source,
            )
        });
    }
    /// `Object::isOutOfAmmo` (`WeaponSet::isOutOfAmmo`) of a non-PROJECTILE: every
    /// weapon is empty; an auto-reloading clip refills as it empties.
    fn out_of_ammo(&self, index: usize) -> bool {
        let o = self.objects[index].as_ref().unwrap();
        if self.templates[o.template].is_kind_of("PROJECTILE") {
            return false;
        }
        o.weapons(&self.templates).is_none_or(|d| {
            (0..3).filter(|&slot| d.slot(slot).is_some()).all(|slot| {
                if slot == 0 {
                    o.actor.ammo == 0
                } else {
                    o.slots[slot - 1].ammo == 0
                }
            })
        })
    }
    /// `JetAIUpdate::isOutOfSpecialReloadAmmo`.
    fn out_of_special_reload_ammo(&self, index: usize) -> bool {
        let o = self.objects[index].as_ref().unwrap();
        let Some(d) = o.weapons(&self.templates) else {
            return false;
        };
        let (mut specials, mut out) = (0, 0);
        for slot in 0..3 {
            let Some(w) = d.slot(slot) else { continue };
            if !w.return_to_base {
                continue;
            }
            specials += 1;
            let remaining = if slot == 0 {
                o.actor.ammo
            } else {
                o.slots[slot - 1].ammo
            };
            if remaining == 0 {
                out += 1;
            }
        }
        specials > 0 && out == specials
    }
    /// `findSuitableAirfield`'s closest allied, living, finished and unsold FS_AIRFIELD
    /// (center 2D) where the jet can reserve a space, and every airfield whose
    /// PartitionFilterHasParkingPlace test passed on the way: that filter reserves.
    fn suitable_airfield(&self, id: u32) -> (Option<u32>, Vec<u32>) {
        let (Some(jet), Some(partition)) = (self.object(id), self.partition.as_ref()) else {
            return (None, vec![]);
        };
        let mut reserved = vec![];
        let found = partition.closest(
            id,
            jet.position,
            crate::partition::HUGE_DIST,
            |other| {
                let o = self.object(other)?;
                let (dx, dy) = (
                    o.position[0] - jet.position[0],
                    o.position[1] - jet.position[1],
                );
                Some(dx * dx + dy * dy)
            },
            |other| {
                let Some(o) = self.object(other) else {
                    return false;
                };
                // Map status is the same for every object on the map.
                let pass = self.templates[o.template].is_kind_of("FS_AIRFIELD")
                    && !o.conditions.constructing
                    && !o.sold
                    && self.allied(jet, o)
                    && !Self::effectively_dead(o)
                    && self.parking_airfield(other).is_some()
                    && self.can_reserve_space(other, id);
                if pass {
                    reserved.push(other);
                }
                pass
            },
        );
        (found, reserved)
    }
    /// `findSuitableAirfield` with its reservations.
    fn find_suitable_airfield(&mut self, id: u32) -> Option<u32> {
        let (found, reserved) = self.suitable_airfield(id);
        for airfield in reserved {
            self.reserve_space(airfield, id, 0.0);
        }
        found
    }
    /// JetOrHeliCirclingDeadAirfieldState's `setProducer(findSuitableAirfield())`.
    fn jet_rehome(&mut self, id: u32) {
        if let Some(airfield) = self.find_suitable_airfield(id)
            && let Some(index) = self.index(id)
        {
            self.objects[index].as_mut().unwrap().producer = airfield;
        }
    }
    /// JetOrHeliReturnForLandingState::onEnter's dead-airfield step, before the state
    /// is entered: nuke the dead producer and take the suitable airfield, if any.
    fn jet_rehome_for_landing(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let (id, producer) = (o.actor.id, o.producer);
        if self.parking_airfield(producer).is_some() {
            return;
        }
        let airfield = self.find_suitable_airfield(id).unwrap_or(0);
        self.objects[index].as_mut().unwrap().producer = airfield;
    }
    /// `JetAIUpdate::isParkedAt`: a parked runway aircraft at its own airfield.
    fn jet_parked_at(&self, index: usize, airfield: u32) -> bool {
        let o = self.objects[index].as_ref().unwrap();
        o.jet.is_some_and(|j| !j.allow_air_loco)
            && !self.templates[o.template].is_kind_of("PRODUCED_AT_HELIPAD")
            && self.parking_airfield(o.producer) == Some(airfield)
    }
    /// MSG_ENTER or MSG_GET_REPAIRED for a JetAIUpdate member: `aiDoCommand`'s gate,
    /// then `privateEnter`/`privateGetRepaired`.
    pub(super) fn jet_land_command(&mut self, id: u32, airfield: u32, repair: bool) {
        let source = CommandSource::Player;
        let cmd = if repair {
            JetCommand::GetRepaired(airfield)
        } else {
            JetCommand::Enter(airfield)
        };
        if !self.jet_gate(id, source, cmd) {
            self.jet_land_order(id, airfield, repair, source);
        }
    }
    /// `JetAIUpdate::privateEnter` / `privateGetRepaired`: unless already landing, an
    /// aircraft that may enter (or be repaired at) the airfield lands there.
    fn jet_land_order(&mut self, id: u32, airfield: u32, repair: bool, source: CommandSource) {
        let Some(o) = self.object(id) else { return };
        if o.ai.as_ref().and_then(|a| a.jet_landing()) == Some(true) {
            return;
        }
        let allowed = if repair {
            self.can_get_repaired_at(id, airfield)
        } else {
            self.can_enter_object(id, airfield, false, source)
        };
        if allowed {
            self.jet_landing_command(id, airfield, source);
        }
    }
    /// `JetAIUpdate::doLandingCommand`: a helipad aircraft picks a free spot around
    /// the airfield, a runway aircraft reserves a space; then the airfield becomes its
    /// producer (any other airfield's space is released) and it returns for landing.
    fn jet_landing_command(&mut self, id: u32, airfield: u32, source: CommandSource) {
        let Some(index) = self.index(id) else { return };
        let o = self.objects[index].as_ref().unwrap();
        let helipad = self.templates[o.template].is_kind_of("PRODUCED_AT_HELIPAD");
        let old = o.producer;
        let Some(a) = self.object(airfield) else {
            return;
        };
        let mut landing = a.position;
        if helipad && let Some(pathfinder) = self.pathfinder.as_ref() {
            let options = crate::supply::FindOptions {
                min_radius: 0.0,
                max_radius: self.bounding_circle_radius(a.template).unwrap_or(0.0) * 10.0,
                ignore: 0,
                source_to_path: 0,
                max_z_delta: 1e10,
                ally_units_of: 0,
                clear_cells_only: false,
            };
            let mut rng = self.random.logic.clone();
            let found = self.find_position_around(landing, &options, &mut rng, pathfinder);
            self.random.logic = rng;
            if let Some(at) = found {
                landing = at;
            }
        }
        if self.parking_airfield(airfield).is_none() {
            return;
        }
        let offset = self.jet_data(index).map_or(0.0, |d| d.parking_offset);
        if !helipad && self.reserve_space(airfield, id, offset).is_none() {
            return;
        }
        if old != airfield && self.parking_airfield(old).is_some() {
            self.release_space(old, id);
        }
        let o = self.objects[index].as_mut().unwrap();
        o.producer = airfield;
        if let Some(j) = &mut o.jet {
            j.special_return = false;
            j.resume = None;
        }
        if let Some(ai) = &mut o.ai {
            ai.set_jet_landing_pos(landing);
        }
        self.command(id, source, |ai, view, rng, effects, _, ctx| {
            ai.jet_return_for_landing_from(view, id, rng, effects, ctx, source)
        });
    }
    /// `ParkingPlaceBehavior::killAllParkedUnits` (onDie): every living occupant that
    /// is on the ground, or taking off or landing, is killed.
    pub(super) fn kill_all_parked_units(&mut self, airfield: u32) {
        let Some(p) = self.parking_state(airfield) else {
            return;
        };
        let occupants: Vec<u32> = p.spaces.iter().map(|s| s.0).filter(|&o| o != 0).collect();
        for occupant in occupants {
            let Some(o) = self.object(occupant) else {
                continue;
            };
            if Self::effectively_dead(o) {
                continue;
            }
            let landing = o.ai.as_ref().is_some_and(|a| a.jet_takeoff_or_landing());
            let above = self.height_above_terrain(o) > 0.0;
            if above && !landing {
                continue;
            }
            self.kill_object(occupant);
        }
        self.parking_state(airfield);
    }
    /// `JetAIUpdate::getSneakyTargetingOffset`: within the attackers' miss window, the
    /// 2D heading times SneakyOffsetWhenAttacking.
    pub(super) fn sneaky_offset(&self, id: u32) -> Option<[f32; 2]> {
        let index = self.index(id)?;
        let j = self.objects[index].as_ref()?.jet?;
        if j.attackers_miss_expire == 0 || self.tick >= j.attackers_miss_expire {
            return None;
        }
        let offset = self.jet_data(index)?.sneaky_offset;
        let angle = self
            .partition
            .as_ref()
            .and_then(|p| p.entry(id))
            .map_or(self.objects[index].as_ref()?.angle, |e| e.angle);
        Some([
            rgenerals_compat::numeric::cos(angle) * offset,
            rgenerals_compat::numeric::sin(angle) * offset,
        ])
    }
    /// JetAIUpdate::update after its idle branch: attacking keeps the attack set and the
    /// attackers' miss window alive for their persist times, then the attack set (or,
    /// returning for ammo, the return set) is chosen.
    fn jet_attack_locomotor(&mut self, index: usize) {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let (Some(_), Some(d)) = (o.jet, self.jet_data(index)) else {
            return;
        };
        let attacking = o.ai.as_ref().is_some_and(Ai::attacking);
        let j = self.objects[index].as_mut().unwrap().jet.as_mut().unwrap();
        if attacking {
            j.attack_loco_expire = now + d.attack_loco_persist;
            j.attackers_miss_expire = now + d.attackers_miss_persist;
        } else {
            if j.attack_loco_expire != 0 && now >= j.attack_loco_expire {
                j.attack_loco_expire = 0;
            }
            if j.attackers_miss_expire != 0 && now >= j.attackers_miss_expire {
                j.attackers_miss_expire = 0;
            }
        }
        let set = if j.attack_loco_expire != 0 {
            d.attacking_set
        } else if j.special_return {
            d.returning_set
        } else {
            return;
        };
        self.choose_set(index, set)
            .expect("validated locomotor set");
    }
    /// JetAIUpdate::update's idle branch: an idle jet re-issues its pending command.
    fn jet_idle_update(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let (Some(jet), Some(ai)) = (o.jet, o.ai.as_ref()) else {
            return;
        };
        let state = ai.state();
        let (id, producer) = (o.actor.id, o.producer);
        let pp = self.parking_airfield(producer);
        if state != Some(ai::AI_IDLE) && state != Some(ai::jet::RELOAD_AMMO) {
            if let Some(pp) = pp {
                self.set_healee(pp, id, false);
            }
            // Not idle: m_returnToBaseFrame = 0.
            self.objects[index]
                .as_mut()
                .unwrap()
                .jet
                .as_mut()
                .unwrap()
                .return_to_base = 0;
            // A guarding jet out of RETURN_TO_BASE ammo leaves to reload, keeping the
            // guard as its pending command.
            if jet.allow_air_loco && jet.resume.is_some() && self.out_of_special_reload_ammo(index)
            {
                let j = self.objects[index].as_mut().unwrap().jet.as_mut().unwrap();
                j.special_return = true;
                j.pending = j.resume.take();
                self.jet_rehome_for_landing(index);
                self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
                    ai.jet_return_for_landing(view, id, rng, effects, ctx)
                });
            }
            return;
        }
        // Calling RELOAD_AMMO idle lets parked aircraft heal while reloading.
        if let Some(pp) = pp {
            let o = self.objects[index].as_ref().unwrap();
            if !jet.allow_air_loco
                && jet.pending.is_none()
                && self.templates[o.template].is_kind_of("PRODUCED_AT_HELIPAD")
                && o.actor.health == o.max_health
            {
                // Completely healed: take off again.
                self.set_healee(pp, id, false);
                self.objects[index]
                    .as_mut()
                    .unwrap()
                    .jet
                    .as_mut()
                    .unwrap()
                    .allow_air_loco = true;
                self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
                    ai.jet_take_off(view, id, rng, effects, ctx)
                });
                return;
            } else {
                self.set_healee(pp, id, !jet.allow_air_loco);
            }
        }
        // isOutOfSpecialReloadAmmo: every RETURN_TO_BASE weapon is empty.
        if jet.allow_air_loco && self.out_of_special_reload_ammo(index) {
            let j = self.objects[index].as_mut().unwrap().jet.as_mut().unwrap();
            j.return_to_base = 0;
            j.special_return = true;
            self.jet_rehome_for_landing(index);
            self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
                ai.jet_return_for_landing(view, id, rng, effects, ctx)
            });
            return;
        }
        let o = self.objects[index].as_ref().unwrap();
        let Some((cmd, source)) = jet.pending.filter(|_| state != Some(ai::jet::RELOAD_AMMO))
        else {
            // m_returnToBaseFrame: an idle flying jet heads home after ReturnToBaseIdleTime.
            let idle = self.jet_data(index).map_or(0, |d| d.return_to_base_idle);
            let now = self.tick;
            let id = o.actor.id;
            let j = self.objects[index].as_mut().unwrap().jet.as_mut().unwrap();
            if j.return_to_base != 0 && now >= j.return_to_base && j.allow_air_loco {
                j.return_to_base = 0;
                j.special_return = false;
                self.jet_rehome_for_landing(index);
                self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
                    ai.jet_return_for_landing(view, id, rng, effects, ctx)
                });
            } else if j.return_to_base == 0 && idle > 0 && j.allow_air_loco {
                j.return_to_base = now + idle;
            }
            return;
        };
        let id = o.actor.id;
        let j = self.objects[index].as_mut().unwrap().jet.as_mut().unwrap();
        j.pending = None;
        j.return_to_base = 0;
        // aiDoCommand(m_mostRecentCommand): a parked jet takes off first.
        if self.jet_gate(id, source, cmd) {
            return;
        }
        self.issue_jet_command(id, source, cmd);
    }
    /// A stored command given again (`aiDoCommand(m_mostRecentCommand)`), past
    /// JetAIUpdate's interception.
    pub(super) fn issue_jet_command(&mut self, id: u32, source: CommandSource, cmd: JetCommand) {
        let mobile = true;
        match cmd {
            JetCommand::FollowWaypoints(waypoint, as_team, exact) => {
                self.follow_path_order(id, waypoint, as_team, exact)
            }
            JetCommand::AttackTeam(instance) => self.attack_team_command(id, instance),
            JetCommand::AttackArea(area) => self.attack_area_command(id, area),
            JetCommand::ForceAttack(target) => self.force_attack_command(id, target),
            JetCommand::MoveAway(unit) => self.move_away_from_unit(id, unit, 0),
            JetCommand::AttackPosition(position) => {
                self.attack_position_order(id, position, source, ai::NO_MAX_SHOTS_LIMIT)
            }
            JetCommand::GuardPosition(position, mode) => {
                self.guard_position_order(id, position, mode, source)
            }
            JetCommand::GuardArea(area, center) => self.guard_area_order(id, area, center),
            JetCommand::GuardObject(target, mode) => {
                self.guard_object_order(id, target, mode, source)
            }
            JetCommand::Hunt => self.hunt_order(id, source),
            JetCommand::GuardRetaliate(victim, position) => {
                self.guard_retaliate_order(id, victim, position)
            }
            JetCommand::Enter(target) => self.jet_land_order(id, target, false, source),
            JetCommand::GetRepaired(target) => self.jet_land_order(id, target, true, source),
            JetCommand::AppendWaypoint(position) => {
                self.append_waypoint_order(id, position, source)
            }
            JetCommand::AttackMove(position) => self.attack_move_order(id, position, source),
            JetCommand::Idle => {
                self.command(id, source, |ai, view, rng, effects, data, ctx| {
                    let ModuleData::AiUpdate {
                        forbid_player_commands,
                        ..
                    } = *data
                    else {
                        unreachable!()
                    };
                    ai.idle(
                        view,
                        id,
                        rng,
                        effects,
                        ctx,
                        false,
                        forbid_player_commands,
                        source,
                    )
                });
            }
            JetCommand::MoveTo(position) => {
                self.command(id, source, |ai, view, rng, effects, data, ctx| {
                    let ModuleData::AiUpdate {
                        forbid_player_commands,
                        ..
                    } = *data
                    else {
                        unreachable!()
                    };
                    ai.move_to_position(
                        view,
                        id,
                        rng,
                        effects,
                        ctx,
                        position,
                        mobile,
                        forbid_player_commands,
                        source,
                    )
                });
            }
            JetCommand::Attack(target) => {
                self.command(id, source, |ai, view, rng, effects, data, ctx| {
                    let ModuleData::AiUpdate {
                        forbid_player_commands,
                        ..
                    } = *data
                    else {
                        unreachable!()
                    };
                    ai.attack_object(
                        view,
                        id,
                        rng,
                        effects,
                        ctx,
                        target,
                        false,
                        forbid_player_commands,
                        source,
                    )
                });
            }
        }
    }
    /// AIGroup::groupAttackMoveToPosition: every member gets the destination; those
    /// unable to attack plainly move.
    pub(super) fn group_attack_move(
        &mut self,
        members: &[u32],
        position: [f32; 3],
        source: CommandSource,
    ) {
        for &id in members {
            let o = self.object(id).unwrap();
            let mobile = self.is_mobile(o);
            let attacker = self.is_able_to_attack(o);
            // aiDoCommand: a runway jet takes off first and a packed Hacker
            // unpacks, holding the order.
            let cmd = if attacker {
                JetCommand::AttackMove(position)
            } else {
                JetCommand::MoveTo(position)
            };
            if self.jet_gate(id, source, cmd) || self.hack_gate(id, source, cmd) {
                continue;
            }
            self.command(id, source, |ai, view, rng, effects, data, ctx| {
                let ModuleData::AiUpdate {
                    forbid_player_commands,
                    ..
                } = *data
                else {
                    unreachable!()
                };
                if attacker {
                    ai.attack_move_to_position(
                        view,
                        id,
                        rng,
                        effects,
                        ctx,
                        position,
                        mobile,
                        forbid_player_commands,
                        source,
                    )
                } else {
                    ai.move_to_position(
                        view,
                        id,
                        rng,
                        effects,
                        ctx,
                        position,
                        mobile,
                        forbid_player_commands,
                        source,
                    )
                }
            });
        }
    }
    /// aiAttackMoveToPosition for one unit.
    pub(super) fn attack_move_order(&mut self, id: u32, position: [f32; 3], source: CommandSource) {
        let Some(o) = self.object(id) else { return };
        let mobile = self.is_mobile(o);
        self.command(id, source, |ai, view, rng, effects, data, ctx| {
            let ModuleData::AiUpdate {
                forbid_player_commands,
                ..
            } = *data
            else {
                unreachable!()
            };
            ai.attack_move_to_position(
                view,
                id,
                rng,
                effects,
                ctx,
                position,
                mobile,
                forbid_player_commands,
                source,
            )
        });
    }
    /// aiFollowPathAppend for one unit (a held MSG_ADD_WAYPOINT).
    pub(super) fn append_waypoint_order(
        &mut self,
        id: u32,
        position: [f32; 3],
        source: CommandSource,
    ) {
        let Some(o) = self.object(id) else { return };
        let mobile = self.is_mobile(o);
        self.command(id, source, |ai, view, rng, effects, data, ctx| {
            let ModuleData::AiUpdate {
                forbid_player_commands,
                ..
            } = *data
            else {
                unreachable!()
            };
            ai.follow_path_append(
                view,
                id,
                rng,
                effects,
                ctx,
                position,
                mobile,
                forbid_player_commands,
                source,
            )
        });
    }
    /// `getPP`: the producer when it is a living, unsold FS_AIRFIELD with parking.
    pub(super) fn parking_airfield(&self, producer: u32) -> Option<u32> {
        let o = self.object(producer)?;
        (!Self::effectively_dead(o)
            && !o.sold
            && self.templates[o.template].is_kind_of("FS_AIRFIELD")
            && self
                .production
                .as_ref()
                .and_then(|s| s.specs[o.template].as_ref())
                .is_some_and(|s| matches!(s.exit, crate::production::Exit::Parking(_))))
        .then_some(producer)
    }
    pub fn pathfinder(&self) -> Option<&Pathfinder> {
        self.pathfinder.as_ref()
    }
    /// The classifyObjectFootprint inputs of object `index`.
    fn footprint(&self, index: usize) -> Option<Footprint> {
        let o = self.objects[index].as_ref()?;
        let entry = self.partition.as_ref()?.entry(o.actor.id)?;
        let t = &self.templates[o.template];
        let ground = self
            .terrain
            .as_ref()?
            .sample(o.position[0], o.position[1])
            .ok()?
            .height;
        Some(Footprint {
            id: o.actor.id,
            position: o.position,
            angle: entry.angle,
            shape: entry.geometry.shape,
            major: entry.geometry.major,
            minor: entry.geometry.minor,
            small: entry.geometry.small,
            structure: t.is_kind_of("STRUCTURE"),
            // isMobile: IMMOBILE, or disabled (no ported disabled states).
            mobile: !t.is_kind_of("IMMOBILE"),
            height_above_terrain: o.position[2] - ground,
            blast_crater: t.is_kind_of("BLAST_CRATER"),
            mine: t.is_kind_of("MINE"),
            projectile: t.is_kind_of("PROJECTILE"),
            bridge_tower: t.is_kind_of("BRIDGE_TOWER"),
            // DEFENSIVE_WALL fences take the ordinary footprint path.
            fence_width: if t.is_kind_of("DEFENSIVE_WALL") {
                0.0
            } else {
                t.fence_width
            },
            fence_x_offset: t.fence_x_offset,
            walk_on_top_of_wall: t.is_kind_of("WALK_ON_TOP_OF_WALL"),
            rubble: self.damage_state(o) == body::BodyDamage::Rubble,
            transparent: t.is_kind_of("CAN_SEE_THROUGH_STRUCTURE"),
        })
    }
    /// add/removeObjectFromPathfindMap's footprint part.
    pub(super) fn classify_footprint(&mut self, index: usize, insert: bool) {
        let Some(fp) = self.footprint(index) else {
            return;
        };
        if !insert && fp.walk_on_top_of_wall {
            self.remove_wall_piece(fp.position);
        }
        let tick = self.tick;
        if let Some(finder) = &mut self.pathfinder {
            finder.classify_object_footprint(&fp, insert, tick);
        }
    }
    /// classifyObjectFootprint's removal of a WALK_ON_TOP_OF_WALL piece: the piece
    /// leaves the wall, everything on LAYER_WALL standing on that piece falls to its
    /// death (HUGE_DAMAGE_AMOUNT of DAMAGE_FALLING, DEATH_SPLATTED, from itself), and
    /// the wall cells are classified again. The piece is matched by position, since
    /// the wall keeps the map objects' geometry rather than their IDs.
    fn remove_wall_piece(&mut self, position: [f32; 3]) {
        let Some(terrain) = self.terrain.as_mut() else {
            return;
        };
        let Some(piece) = Arc::make_mut(terrain).remove_wall_piece([position[0], position[1]])
        else {
            return;
        };
        let terrain = terrain.clone();
        let fallen: Vec<u32> = self
            .objects()
            .filter(|o| Self::object_layer(o) == crate::route::LAYER_WALL)
            .filter(|o| piece.contains([o.position[0], o.position[1]]))
            .map(|o| o.actor.id)
            .collect();
        for victim in fallen {
            self.damage_from(
                victim,
                victim,
                landmark::HUGE_DAMAGE_AMOUNT,
                crate::damage_types::DamageType::Falling,
                "SPLATTED",
            );
        }
        if let Some(finder) = &mut self.pathfinder {
            finder.reclassify_wall(terrain);
        }
    }
    fn mover(&self, index: usize) -> Option<Mover> {
        self.objects[index]
            .as_ref()?
            .ai
            .as_ref()?
            .motion()
            .map(|m| m.mover)
    }
    /// The AIUpdateInterface module handle of an object.
    fn ai_handle(&self, index: usize) -> Option<Handle> {
        let o = self.objects[index].as_ref()?;
        o.handles.iter().copied().find(|&h| {
            matches!(
                o.modules[self.module_refs[h].slot],
                ModuleData::AiUpdate { .. }
            )
        })
    }
    /// Run `f` with the pathfinder lent as movement services for object `index`.
    fn with_motion<R>(
        &mut self,
        index: usize,
        in_update: bool,
        f: impl FnOnce(&World, Option<&mut motion::Ctx>) -> R,
    ) -> (R, Option<MotionOutcome>) {
        let mut finder = self.pathfinder.take();
        let position = self.objects[index].as_ref().unwrap().position;
        let units = UnitsView(self);
        let mut ctx = finder.as_mut().map(|finder| motion::Ctx {
            finder,
            units: &units,
            position,
            now: self.tick,
            in_update,
            set_position: None,
            wake_after: None,
            wake_now: false,
            boundaries: vec![],
            move_away: vec![],
            allies_depth: 0,
        });
        let r = f(self, ctx.as_mut());
        let outcome = ctx.map(|c| MotionOutcome {
            set_position: c.set_position,
            wake_after: c.wake_after,
            wake_now: c.wake_now,
            boundaries: c.boundaries,
            move_away: c.move_away,
            allies_depth: c.allies_depth,
        });
        self.pathfinder = finder;
        (r, outcome)
    }
    /// Apply movement-service outputs that wake or move the object.
    fn apply_motion(&mut self, index: usize, outcome: Option<MotionOutcome>) {
        let Some(outcome) = outcome else { return };
        let id = self.objects[index].as_ref().unwrap().actor.id;
        for note in outcome.boundaries {
            self.boundary(id, note);
        }
        if let Some(p) = outcome.set_position {
            self.set_position(id, p).expect("bounded settle position");
        }
        if let Some(handle) = self.ai_handle(index) {
            if let Some(frames) = outcome.wake_after
                && self.scheduler.wake_delay(handle, self.tick) > frames
                && self.scheduler.current() != Some(handle)
            {
                self.scheduler.set_wake_delay(handle, self.tick, frames);
            }
            if outcome.wake_now {
                self.scheduler.wake_ai(handle, self.tick);
            }
        }
        // moveAllies' aiMoveAwayFromUnit calls, after the mover's callback chain.
        for ally in outcome.move_away {
            self.move_away_from_unit(ally, id, outcome.allies_depth + 1);
        }
    }
    /// aiMoveAwayFromUnit(CMD_FROM_AI) for an ally on `unit`'s path, from a moveAllies
    /// `depth` deep.
    pub(super) fn move_away_from_unit(&mut self, ally: u32, unit: u32, depth: u32) {
        // A hacking Hacker packs up first (HackInternetAIUpdate::aiDoCommand).
        if self.hack_gate(ally, CommandSource::Ai, JetCommand::MoveAway(unit)) {
            return;
        }
        let Some(o) = self.object(ally) else { return };
        let jet_parked = o.jet.is_some_and(|j| !j.allow_air_loco)
            || o.ai.as_ref().is_some_and(|a| a.jet_takeoff_or_landing());
        let allowed = !self.templates[o.template].is_kind_of("IMMOBILE") && !jet_parked;
        self.command(ally, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            let Some(ctx) = ctx else { return false };
            ctx.allies_depth = depth;
            ai.move_away_from_unit(view, ally, rng, effects, ctx, unit, allowed)
        });
    }
    /// TheAI->UPDATE: Pathfinder::processPathfindQueue after the module updates.
    fn process_pathfind_queue(&mut self) {
        let Some(finder) = self.pathfinder.as_mut() else {
            return;
        };
        // A frame that recalculates zones processes no requests.
        if finder
            .recalculate_zones_if_needed(self.tick)
            .expect("zone budget")
        {
            return;
        }
        finder.begin_queue_frame();
        while let Some(id) = self.pathfinder.as_mut().unwrap().begin_queued() {
            if let Some(index) = self.index(id)
                && let Some(mut module) = self.objects[index].as_mut().unwrap().ai.take()
            {
                let target = module
                    .position_target()
                    .and_then(|p| self.position_attack_target(id, p))
                    .or_else(|| {
                        module
                            .motion()
                            .and_then(|m| m.requested_victim())
                            .and_then(|v| self.attack_target(id, v))
                    });
                let ((), outcome) = self.with_motion(index, false, |_, ctx| {
                    if let Some(ctx) = ctx {
                        module.do_pathfind(ctx, target.as_ref());
                    }
                });
                self.objects[index].as_mut().unwrap().ai = Some(module);
                self.apply_motion(index, outcome);
            }
            self.pathfinder.as_mut().unwrap().finish_queued();
        }
    }
    /// Execute doLocomotor's command with the object's ground locomotor and physics.
    /// Returns the locomotor's `blocked` result for a Move.
    fn run_locomotor(&mut self, id: u32, command: LocoCommand) -> bool {
        let index = self.index(id).expect("locomotor object");
        let mover = self.mover(index);
        let damaged = self.movement_damaged(id);
        let deck_offset = self.deck_ground_offset(id);
        let Some(loco) = self.locomotors.get_mut(&id) else {
            return false;
        };
        // A transport rider is out of the world: its locomotor only turns it in place
        // (an enclosed rider launches along its own orientation).
        let Some(p) = self.partition.as_ref().unwrap().entry(id) else {
            if let LocoCommand::Turn { angle: goal } = command {
                let o = self.objects[index].as_ref().unwrap();
                let turned = loco.turn_held(o.position, o.angle, goal, damaged);
                self.set_orientation(id, turned).expect("rider orientation");
            }
            return Default::default();
        };
        let (position, angle) = (p.position, p.angle);
        let mut layer = mover.map_or(crate::route::LAYER_GROUND, |m| m.layer);
        // Z_SMOOTH_RELATIVE_TO_HIGHEST_LAYER: never find the ground layer when off it;
        // on it, the surface is the highest layer below.
        if layer == crate::route::LAYER_GROUND
            && loco
                .definition()
                .air
                .as_ref()
                .is_some_and(|a| a.highest_layer)
            && let Some(t) = self.terrain.as_ref()
        {
            layer = t.highest_layer_for_destination(position);
        }
        // Z_SURFACE_RELATIVE_HEIGHT flies over the water where the ground is under it.
        let water_surface = loco
            .definition()
            .air
            .as_ref()
            .is_some_and(|a| !a.highest_layer)
            .then(|| {
                Self::surface_height(
                    self.terrain.as_deref(),
                    self.pathfinder.as_ref(),
                    position[0],
                    position[1],
                )
            });
        let (handle, physics) = self.physics.get_mut(&id).unwrap();
        let allow_invalid = self.objects[index]
            .as_ref()
            .and_then(|o| o.ai.as_ref())
            .and_then(Ai::motion)
            .is_some_and(|m| m.allows_invalid_position());
        let move_started = self.objects[index]
            .as_ref()
            .and_then(|o| o.ai.as_ref())
            .and_then(Ai::motion)
            .map_or(0, |m| m.move_started);
        loco.restart_donut(move_started);
        if command == LocoCommand::Maintain {
            loco.restart_donut(self.tick);
        }
        // Locomotor::setPhysicsOptions.
        physics.set_extra_friction(loco.extra_friction());
        match command {
            LocoCommand::Move {
                goal,
                path_distance,
                speed,
                blocked,
                no_slow_down,
            } => {
                let ground =
                    self.terrain
                        .as_ref()
                        .unwrap()
                        .layer_height(position[0], position[1], layer);
                let finder = self.pathfinder.as_ref().unwrap();
                // Locomotor::fixInvalidPosition pushes ground movers back out of
                // illegal terrain before pursuing the next path point. Dozers
                // deliberately skip this recovery in the original.
                if !allow_invalid
                    && !self.templates[self.objects[index].as_ref().unwrap().template]
                        .is_kind_of("DOZER")
                    && mover.is_some_and(|m| {
                        m.surfaces & crate::pathfinding::LOCOMOTORSURFACE_AIR == 0
                            && !finder.valid_movement_terrain_on(m.layer, m.surfaces, position)
                    })
                    && crate::locomotor::fix_invalid_position(
                        self.tick,
                        position,
                        angle,
                        physics,
                        |p| {
                            mover.is_none_or(|m| {
                                finder.valid_movement_terrain_on(m.layer, m.surfaces, p)
                            })
                        },
                    )
                {
                    self.scheduler
                        .set_wake_delay(*handle, self.tick, SLEEP_NONE);
                    return blocked;
                }
                // moveTowardsPositionClimb's look-ahead: the ground one unit toward
                // the goal (Coord3D::normalize leaves a zero vector alone).
                let ahead_ground = if loco.definition().climber {
                    let (dx, dy) = (goal[0] - position[0], goal[1] - position[1]);
                    let length = (dx * dx + dy * dy).sqrt();
                    let (dx, dy) = if length > 0.0 {
                        (dx / length, dy / length)
                    } else {
                        (dx, dy)
                    };
                    (self.terrain.as_ref())
                        .and_then(|t| t.sample(position[0] + dx, position[1] + dy).ok())
                        .map_or(0.0, |s| s.height)
                } else {
                    0.0
                };
                let r = loco.step_on_ground(
                    self.tick,
                    position,
                    angle,
                    physics,
                    ground,
                    crate::locomotor::Inputs {
                        goal,
                        path_distance,
                        desired_speed: speed,
                        damaged,
                        blocked,
                        stunned: physics.stunned(),
                        no_slow_down,
                        deck_offset,
                        surface: water_surface.unwrap_or(ground),
                        ahead_ground,
                    },
                    // moveTowardsPositionWheels' turn projection: validMovementTerrain, so
                    // structure footprints (obstacle cells) never block the turn.
                    |p| {
                        mover.is_none_or(|m| {
                            finder.valid_movement_terrain_on(m.layer, m.surfaces, p)
                        })
                    },
                );
                let handle = *handle;
                // moveTowardsPositionHover: OVER_WATER while TerrainLogic::isUnderwater
                // at the new position (it also flags the model condition).
                if r.hovered {
                    let [x, y, _] = r.position;
                    let under = (self.pathfinder.as_ref().and_then(|p| p.water_height(x, y)))
                        .is_some_and(|w| w > self.ground_height(x, y));
                    let loco = self.locomotors.get_mut(&id).unwrap();
                    if loco.over_water != under {
                        loco.over_water = under;
                        let o = self.objects[index].as_mut().unwrap();
                        o.conditions.over_water = under;
                    }
                }
                self.set_position(id, r.position)
                    .expect("bounded locomotor position");
                self.set_orientation(id, r.angle)
                    .expect("bounded locomotor angle");
                self.scheduler.set_wake_delay(handle, self.tick, SLEEP_NONE);
                return r.blocked;
            }
            LocoCommand::Maintain if loco.definition().air.is_some() => {
                let ground =
                    self.terrain
                        .as_ref()
                        .unwrap()
                        .layer_height(position[0], position[1], layer);
                let surface = water_surface.unwrap_or(ground);
                let turned =
                    loco.maintain_air(self.tick, position, angle, physics, surface, damaged);
                let handle = *handle;
                if turned != angle {
                    self.set_orientation(id, turned)
                        .expect("bounded locomotor angle");
                }
                self.scheduler.set_wake_delay(handle, self.tick, SLEEP_NONE);
            }
            LocoCommand::Turn { angle: goal } => {
                let ground =
                    self.terrain
                        .as_ref()
                        .unwrap()
                        .layer_height(position[0], position[1], layer);
                let (moved, turned) = loco
                    .move_towards_angle(self.tick, position, angle, goal, physics, ground, damaged);
                let handle = *handle;
                if moved != position {
                    self.set_position(id, moved)
                        .expect("bounded locomotor position");
                }
                self.set_orientation(id, turned)
                    .expect("bounded locomotor angle");
                self.scheduler.set_wake_delay(handle, self.tick, SLEEP_NONE);
            }
            LocoCommand::Maintain => loco.maintain(self.tick, physics),
            LocoCommand::Wait | LocoCommand::Nothing => {}
        }
        false
    }
    /// An AIUpdate frame without a locomotor command maintains the current position.
    fn maintain_locomotor(&mut self, id: u32) -> u32 {
        let Some(loco) = self.locomotors.get_mut(&id) else {
            return SLEEP_FOREVER;
        };
        // A transport rider is out of the world: its locomotor has nothing to move.
        if self.partition.as_ref().unwrap().entry(id).is_none() {
            return Default::default();
        }
        let (_, physics) = self.physics.get_mut(&id).unwrap();
        // doLocomotor calls Locomotor::setPhysicsOptions whatever the goal type.
        physics.set_extra_friction(loco.extra_friction());
        let alive = self.objects[self.lookup[id as usize].unwrap() as usize]
            .as_ref()
            .unwrap()
            .actor
            .health
            > 0.0;
        if alive {
            loco.maintain(self.tick, physics);
        }
        SLEEP_FOREVER
    }
    pub fn checksum_schema(&self) -> &'static str {
        if self.movement_enabled {
            "rgenerals-object-world-movement-v2"
        } else if self.physics_enabled {
            "rgenerals-object-world-physics-v2"
        } else if self.partition.is_some() {
            "rgenerals-object-world-spatial-v2"
        } else {
            "rgenerals-object-world-state-v4"
        }
    }
    /// Authoritative position setter for the future PhysicsBehavior path.
    /// Range reads this position immediately; cell membership changes at update.
    pub fn set_position(&mut self, id: u32, position: [f32; 3]) -> Result<(), String> {
        if position.iter().any(|v| !v.is_finite()) {
            return Err("invalid object position".into());
        }
        let index = self.index(id).ok_or("missing object")?;
        if let Some(p) = &mut self.partition
            && let Some(entry) = p.entry(id)
        {
            let angle = entry.angle;
            p.set_transform(id, position, angle)?;
        }
        self.objects[index].as_mut().unwrap().position = position;
        self.container_moved(id);
        self.trigger_moved(index);
        // setTriggerAreaFlagsForChangeInPosition -> Pathfinder::updatePos.
        if let Some(mover) = self.mover(index)
            && let Some(finder) = &mut self.pathfinder
        {
            finder.update_pos(&mover, position);
        }
        Ok(())
    }
    /// Object::reactToTransformChange -> containReactToTransformChange.
    fn container_moved(&mut self, id: u32) {
        if self
            .object(id)
            .is_some_and(|o| o.contain.as_ref().is_some_and(|c| !c.riders.is_empty()))
        {
            self.redeploy_occupants(id);
        }
    }
    /// `Object::getAmmoPipShowingInfo`: (clip size, remaining ammo) of the first
    /// weapon slot whose weapon `ShowsAmmoPips` (`findAmmoPipShowingWeapon`).
    pub fn ammo_pips(&self, id: u32) -> Option<(u32, u32)> {
        let o = self.object(id)?;
        let d = o.weapons(&self.templates)?;
        (0..3).find_map(|slot| {
            let w = d.slot(slot).filter(|w| w.shows_ammo_pips)?;
            let (remaining, _) = self.weapon_clip(id, slot)?;
            Some((w.clip_size, remaining.min(w.clip_size)))
        })
    }
    /// `Drawable::drawHealing`'s showHealing: a damaged object healed within the last
    /// three seconds (`HEALING_ICON_DISPLAY_TIME`), never in the first three seconds,
    /// nor for KINDOF_NO_HEAL_ICON or sold objects.
    pub fn healing_icon(&self, id: u32) -> bool {
        const HEALING_ICON_DISPLAY_TIME: u32 = 30 * 3;
        self.object(id).is_some_and(|o| {
            !self.templates[o.template].is_kind_of("NO_HEAL_ICON")
                && !o.sold
                && o.actor.health != o.max_health
                && self.tick > HEALING_ICON_DISPLAY_TIME
                && self.tick.wrapping_sub(o.last_healing_frame) <= HEALING_ICON_DISPLAY_TIME
        })
    }
    /// `Weapon::getRemainingAmmo` and `getClipSize`, for every installed slot.
    /// Reloading reports zero even though reloadAmmo fills the internal counter.
    pub fn weapon_clip(&self, id: u32, slot: usize) -> Option<(u32, u32)> {
        let o = self.object(id)?;
        let d = o.weapons(&self.templates)?;
        let (size, ammo, ready, reloading, pre_attack) = match slot {
            0 => (
                d.weapon(0)?.clip_size,
                o.actor.ammo,
                o.actor.ready_at,
                o.reloading,
                o.pre_attack_until,
            ),
            1 | 2 => {
                let size = d.weapon(slot)?.clip_size;
                let s = o.slots[slot - 1];
                (size, s.ammo, s.ready_at, s.reloading, s.pre_attack_until)
            }
            _ => return None,
        };
        let remaining = if self.tick >= pre_attack && reloading && self.tick < ready {
            0
        } else {
            ammo
        };
        Some((remaining, size))
    }
    /// `getOrientation`: the partition yaw, or a rider's stored orientation.
    pub fn orientation(&self, id: u32) -> Option<f32> {
        let o = self.object(id)?;
        Some(
            self.partition
                .as_ref()
                .and_then(|p| p.entry(id))
                .map_or(o.angle, |e| e.angle),
        )
    }
    pub fn set_orientation(&mut self, id: u32, angle: f32) -> Result<(), String> {
        let position = self.object(id).ok_or("missing object")?.position;
        // Thing::setOrientation stands the object straight up again.
        if let Some((_, physics)) = self.physics.get_mut(&id) {
            physics.clear_rotation();
        }
        let partition = self
            .partition
            .as_mut()
            .ok_or("orientation requires partition")?;
        if partition.entry(id).is_none() {
            // A transport rider: its stored orientation is used when it registers.
            let index = self.index(id).ok_or("missing object")?;
            self.objects[index].as_mut().unwrap().angle = angle;
            return Ok(());
        }
        partition.set_transform(id, position, angle)?;
        self.container_moved(id);
        Ok(())
    }
    pub fn tick(&self) -> u32 {
        self.tick
    }
    /// Every `step` so far, frozen or not: the client's clock for script camera
    /// requests, which keep moving while time is frozen.
    pub fn steps(&self) -> u32 {
        self.tick + self.frozen_steps
    }
    /// A saved game (GameState's snapshot, in rgenerals's own format): the world's live
    /// state between frames. The setup catalogs are not saved; `restore` takes them
    /// from a world freshly built from the same setup.
    pub fn save(&self) -> String {
        serde_json::to_string(self).expect("world state serializes")
    }
    /// Loads a `save` of a world built from the same setup as this fresh one.
    pub fn restore(&self, saved: &str) -> Result<Self, String> {
        let mut w: Self = serde_json::from_str(saved).map_err(|e| e.to_string())?;
        if w.config_crc != self.config_crc {
            return Err("the save was made with another setup".into());
        }
        w.players = self.players.clone();
        w.templates = self.templates.clone();
        w.attack_geometry = self.attack_geometry.clone();
        w.movers = self.movers.clone();
        w.move_priorities = self.move_priorities.clone();
        w.group_config = self.group_config;
        w.collide_config = self.collide_config;
        w.ai_config = self.ai_config;
        w.retained = self.retained.clone();
        w.veterancy = self.veterancy.clone();
        w.body_rules = self.body_rules;
        w.waypoints = self.waypoints.clone();
        w.trigger_areas = self.trigger_areas.clone();
        w.boundaries = self.boundaries.clone();
        w.stubs_reached = self.stubs_reached.clone();
        Ok(w)
    }
    /// GeometryInfo::getBoundingCircleRadius of a template: the range projection's value
    /// for armed templates (every set shares the geometry), else from the partition.
    /// A Chinook landing, taking off or landed (`m_flightStatus`), for its rotor wash.
    pub fn chinook_near_ground(&self, id: u32) -> bool {
        self.object(id)
            .and_then(|o| o.ai())
            .is_some_and(Ai::chinook_near_ground)
    }
    /// A Chinook's combat drop ropes, their style and the Chinook's gravity, for the
    /// GenericRope drawables (W3DRopeDraw).
    pub fn combat_drop_ropes(
        &self,
        id: u32,
    ) -> Option<(
        &crate::ai::chinook::Data,
        Vec<crate::ai::chinook::RopeView>,
        f32,
    )> {
        let (data, ropes) = self.object(id)?.ai()?.chinook_ropes()?;
        let gravity = self
            .physics
            .get(&id)
            .map_or(-1.0, |(_, p)| p.definition().gravity);
        Some((data, ropes, gravity))
    }
    /// `GeometryInfo::getMajorRadius` and `getMinorRadius` of a template.
    pub fn geometry_radii(&self, template: usize) -> Option<(f32, f32)> {
        let g = self.retained.geometries.get(template)?;
        Some((g.major, g.minor))
    }
    pub fn bounding_circle_radius(&self, template: usize) -> Option<f32> {
        if let Some(r) = self.templates[template]
            .weapon_sets
            .iter()
            .find_map(|s| s.definitions.as_ref()?.lead().range.as_ref())
        {
            return Some(r.bounding_circle_radius);
        }
        let g = self.retained.geometries.get(template)?;
        Some(match g.shape {
            crate::partition::Shape::Box => (g.major * g.major + g.minor * g.minor).sqrt(),
            _ => g.major,
        })
    }
    pub fn query(&self, source: u32, target: u32) -> Option<geometry::Query> {
        let a = self.object(source)?;
        let b = self.object(target)?;
        let r = self.current_range(a)?;
        let rb = self.bounding_circle_radius(b.template)?;
        let (distance_squared, vector) = match self.bridge_attack_points(target) {
            // Weapon::isWithinAttackRange: a bridge is in range at either attack
            // point, the second tried when the first is too far.
            Some([first, second]) => {
                let near =
                    geometry::boundary_distance(a.position, first, r.bounding_circle_radius, 0.0);
                let range = geometry::effective_range(r.attack_range * self.range_bonus(source));
                if near.0 > range * range {
                    geometry::boundary_distance(a.position, second, r.bounding_circle_radius, 0.0)
                } else {
                    near
                }
            }
            None => {
                geometry::boundary_distance(a.position, b.position, r.bounding_circle_radius, rb)
            }
        };
        Some(geometry::Query {
            source,
            target,
            distance_squared,
            vector,
            within_range: geometry::within_range(
                distance_squared,
                r.attack_range * self.range_bonus(source),
                r.minimum_range,
            ),
        })
    }
    /// `Weapon::getAttackRange`'s RANGE bonus (GARRISONED is the stock source).
    pub(super) fn range_bonus(&self, id: u32) -> f32 {
        let Some(index) = self.index(id) else {
            return 1.0;
        };
        let o = self.objects[index].as_ref().unwrap();
        self.weapon_bonus(o, self.weapon_bonus_flags(index))
            .field(crate::veterancy::RANGE)
    }
    /// WeaponSet::setWeaponLock: an existing slot becomes the current, locked one; a
    /// temporary lock never replaces a permanent one.
    pub(super) fn set_weapon_lock(&mut self, index: usize, slot: usize, permanent: bool) {
        let o = self.objects[index].as_ref().unwrap();
        let exists = o.weapons(&self.templates).is_some_and(|d| d.has_slot(slot));
        if exists && (permanent || !o.weapon_lock.is_some_and(|(_, p)| p)) {
            o.current_slot.set(slot);
            self.objects[index].as_mut().unwrap().weapon_lock = Some((slot, permanent));
        }
    }
    /// WeaponSet::releaseWeaponLock: LOCKED_PERMANENTLY releases every lock,
    /// LOCKED_TEMPORARILY only a temporary one.
    pub(super) fn release_weapon_lock(&mut self, index: usize, permanent: bool) {
        let o = self.objects[index].as_mut().unwrap();
        if permanent || o.weapon_lock.is_some_and(|(_, p)| !p) {
            o.weapon_lock = None;
        }
    }
    /// AIGroup::setWeaponLockForGroup(LOCKED_TEMPORARILY): whether any member locked.
    fn weapon_lock_for_group(&mut self, members: &[u32], slot: usize) -> bool {
        let mut any = false;
        for &id in members {
            let Some(index) = self.index(id) else {
                continue;
            };
            self.set_weapon_lock(index, slot, false);
            any |= self.objects[index]
                .as_ref()
                .unwrap()
                .weapon_lock
                .is_some_and(|(s, _)| s == slot);
        }
        any
    }
    /// The attack command's `setMaxShotCount` on each member's current weapon.
    fn set_max_shots_for_group(&mut self, members: &[u32], max_shots: i32) {
        for &id in members {
            let Some(index) = self.index(id) else {
                continue;
            };
            let o = self.objects[index].as_mut().unwrap();
            o.max_shots[o.current_slot.get()] =
                (max_shots != ai::NO_MAX_SHOTS_LIMIT).then_some(max_shots);
        }
    }
    /// LockWeaponCreate::onBuildComplete.
    pub(super) fn lock_weapon_build_complete(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let slots: Vec<usize> = o
            .modules
            .iter()
            .filter_map(|m| match m {
                ModuleData::LockWeapon { slot, .. } => Some(*slot),
                _ => None,
            })
            .collect();
        for slot in slots {
            self.set_weapon_lock(index, slot, true);
        }
    }
    fn choose_weapon(&self, source: u32, target: u32, from: ai::CommandSource) -> Option<usize> {
        let owner = self.object(source)?;
        let victim = self.object(target)?;
        let definition = owner.weapons(&self.templates)?;
        // A disabled turret still chooses its weapon; it just cannot aim or fire.
        if !self.within_target_pitch(owner, victim) {
            return None;
        }
        // A weapon that would do no damage is skipped (unresistable ones may do none).
        let Some(slots) = &definition.weapon_slots else {
            let slot = definition.lead_slot();
            let unresistable = self.slot_damage_type(owner, slot)
                == Some(crate::damage_types::DamageType::Unresistable);
            return (unresistable
                || self.armor_unported(victim)
                || self.estimate_weapon_damage(owner, victim, slot) > 0.0)
                .then_some(slot);
        };
        let victim_template = &self.templates[victim.template];
        if self.armor_unported(victim) {
            return None;
        }
        let body = self.body_victim(victim);
        let kind = self.victim_anti_mask(victim);
        let from = match from {
            ai::CommandSource::Player => crate::weapon_set::FROM_PLAYER,
            ai::CommandSource::Script => crate::weapon_set::FROM_SCRIPT,
            ai::CommandSource::Ai => crate::weapon_set::FROM_AI,
            ai::CommandSource::Dozer => crate::weapon_set::FROM_DOZER,
        };
        // A locked weapon stays the current one.
        if let Some((slot, _)) = owner
            .weapon_lock
            .filter(|&(s, _)| definition.slot(s).is_some())
        {
            owner.current_slot.set(slot);
            return Some(slot);
        }
        let ready = std::array::from_fn(|slot| self.tick >= Self::slot_ready_at(owner, slot));
        let chosen =
            crate::weapon_set::choose(slots, kind, body, ready, from, &victim_template.kind_of);
        // WeaponSet::chooseBestWeaponForTarget sets m_curWeapon; only firing slots
        // are representable.
        if let Some(slot) = chosen
            && definition.slot(slot).is_some()
        {
            owner.current_slot.set(slot);
        }
        chosen
    }
    /// `Weapon::m_whenWeCanFireAgain` of weapon slot `slot`.
    pub(super) fn slot_ready_at(o: &Object, slot: usize) -> u32 {
        match slot {
            0 => o.actor.ready_at,
            _ => o.slots[slot - 1].ready_at,
        }
    }
    /// `TurretAI::m_enabled` is off: a packed DeployStyleAIUpdate unit or a Strategy
    /// Center outside Bombardment.
    fn packed(o: &Object) -> bool {
        o.turret_disabled
    }
    fn turret_enabled(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| !Self::packed(o))
    }
    /// The current weapon's next-shot frame.
    pub(super) fn ready_at(o: &Object) -> u32 {
        Self::slot_ready_at(o, o.current_slot.get())
    }
    /// The current weapon's range data.
    pub(super) fn current_range(&self, o: &Object) -> Option<&geometry::RangeDefinition> {
        o.weapons(&self.templates)?.slot_range(o.current_slot.get())
    }
    /// computeAttackPath/approach/condition inputs for a ground mover's attack.
    fn attack_target(&self, id: u32, victim: u32) -> Option<motion::AttackTarget> {
        // The AI module may be lent out during its own update: use the template.
        let o = self.object(id)?;
        if !self.movers.get(o.template).copied().unwrap_or(false) || !self.physics.contains_key(&id)
        {
            return None;
        }
        self.any_attack_target(id, victim)
    }
    /// The attack inputs of any armed attacker, mobile or not.
    pub(super) fn any_attack_target(&self, id: u32, victim: u32) -> Option<motion::AttackTarget> {
        let o = self.object(id)?;
        let range = self.current_range(o)?;
        let (shooter_height, _, line_of_sight) = self
            .attack_geometry
            .get(o.template)
            .copied()
            .unwrap_or_default();
        let mut query = crate::route::AttackQuery {
            shooter: id,
            attack_range: geometry::effective_range(range.attack_range * self.range_bonus(id)),
            minimum_range: geometry::effective_range(range.minimum_range),
            shooter_radius: range.bounding_circle_radius,
            shooter_height,
            line_of_sight,
            victim: None,
            victim_pos: [0.0; 3],
            container: o.contained_by.unwrap_or(0),
            slaver: o.slaver.unwrap_or(0),
        };
        let leech = o.leech[o.current_slot.get()];
        let Some(v) = self.object(victim) else {
            return Some(motion::AttackTarget {
                victim,
                exists: false,
                query,
                within_range: false,
                leech,
                center: [0.0; 3],
                orientation: 0.0,
                victim_immobile: false,
                turn_in_place: self.turns_in_place(id),
                cannot_attack: false,
                pursuit: Default::default(),
            });
        };
        let mut victim_radius = self.bounding_circle_radius(v.template).unwrap_or(0.0);
        let mut center_offset = self.attack_geometry.get(v.template).map_or(0.0, |g| g.1);
        // computeAttackPath's localVictimPos: a bridge's nearer attack point, else the
        // victim; its goal tests reach that point (isGoalPosWithinAttackRange).
        let mut at = v.position;
        if let Some(point) = self.nearer_bridge_point(o.position, victim, true) {
            (at, victim_radius, center_offset) = (point, 0.0, 0.0);
        }
        // Victim XY at its layer (ground) height.
        let ground = self
            .terrain
            .as_ref()
            .and_then(|t| t.sample(at[0], at[1]).ok())
            .map_or(0.0, |s| s.height);
        query.victim = Some(crate::route::Victim {
            id: victim,
            position: at,
            bounding_radius: victim_radius,
            center_offset,
            slaver: v.slaver.unwrap_or(0),
            above_terrain: self.significantly_above_terrain(v),
        });
        query.victim_pos = [at[0], at[1], ground];
        Some(motion::AttackTarget {
            victim,
            exists: true,
            query,
            within_range: self.query(id, victim).is_some_and(|q| q.within_range),
            leech,
            center: [v.position[0], v.position[1], v.position[2] + center_offset],
            orientation: self
                .partition
                .as_ref()
                .and_then(|p| p.entry(id))
                .map_or(o.angle, |e| e.angle),
            victim_immobile: self.templates[v.template].is_kind_of("IMMOBILE"),
            turn_in_place: self.turns_in_place(id),
            cannot_attack: v.masked,
            pursuit: self.pursuit(id, victim),
        })
    }
    /// canPursue and wantToSquishTarget (AIStates.cpp) without their turret tests.
    fn pursuit(&self, id: u32, victim: u32) -> motion::Pursuit {
        let (Some(o), Some(v)) = (self.object(id), self.object(victim)) else {
            return Default::default();
        };
        let crush = self.can_crush_or_squish(id, victim, collide::CrushTest::CrushOrSquish);
        // AIData AICrushesInfantry: a computer player's vehicle tries to crush.
        let crushes = self.ai_config.crushes_infantry && self.ai_controlled(id) && crush;
        let squish = crushes
            && v.contained_by.is_none()
            && !self.templates[o.template].is_kind_of("DONT_AUTO_CRUSH_INFANTRY");
        let Some((_, physics)) = self.physics.get(&victim) else {
            return motion::Pursuit {
                squish,
                crush,
                ..Default::default()
            };
        };
        let angle = self
            .partition
            .as_ref()
            .and_then(|p| p.entry(victim))
            .map_or(v.angle, |e| e.angle);
        let direction = [
            rgenerals_compat::numeric::cos(angle),
            rgenerals_compat::numeric::sin(angle),
        ];
        let victim_speed = physics.forward_speed_2d(direction);
        let can_pursue = crushes || {
            let too_close = self.current_range(o).is_some_and(|r| {
                r.minimum_range != 0.0
                    && self
                        .query(id, victim)
                        .is_some_and(|q| q.distance_squared < r.minimum_range * r.minimum_range)
            });
            let ours = self
                .locomotors
                .get(&id)
                .map_or(0.0, |l| l.max_speed(self.movement_damaged(id)));
            let (dx, dy) = (v.position[0] - o.position[0], v.position[1] - o.position[1]);
            // Faster than us, barely moving, or coming toward us: no chase.
            !too_close
                && victim_speed < ours
                && victim_speed >= ours / 10.0
                && dx * direction[0] + dy * direction[1] >= 0.0
        };
        motion::Pursuit {
            can_pursue,
            squish,
            crush,
            victim_speed,
            victim_physics: true,
        }
    }
    /// `m_canTurnInPlace`: the current locomotor's `getMinSpeed() == 0`.
    fn turns_in_place(&self, id: u32) -> bool {
        self.locomotors
            .get(&id)
            .is_none_or(|l| l.min_speed() == 0.0)
    }
    fn attack_inputs(&self, id: u32, victim: u32) -> attack::Inputs {
        let o = self.object(id).unwrap();
        // Ground movers leave range to the attack machine's conditions and approach.
        // A held transport rider is not mobile: it needs its victim in range.
        let mobile = self.movers.get(o.template).copied().unwrap_or(false)
            && self.physics.contains_key(&id)
            && !o.held;
        // Attackers without movement leave range to the immobile graph's condition.
        let fixed = !self.movers.get(o.template).copied().unwrap_or(false);
        let victim_alive = self.object(victim).is_some_and(|t| t.actor.health > 0.0)
            && (mobile || fixed || self.query(id, victim).is_some_and(|q| q.within_range));
        // A mover aims with its body: getRelativeAngle2D to the victim and the
        // current weapon's AcceptableAimDelta. A held rider, out of the partition,
        // turns its stored orientation. Others keep the fixture angle.
        let turns = (mobile || o.held) && self.locomotors.contains_key(&id);
        let entry = self.partition.as_ref().and_then(|p| p.entry(id));
        let yaw = entry.map_or(o.angle, |e| e.angle);
        let aim = match self.object(victim) {
            Some(v) if turns => {
                let delta = o
                    .weapons(&self.templates)
                    .and_then(|d| d.slot(o.current_slot.get()))
                    .map_or(0.0, |w| w.aim_delta);
                Some((
                    relative_angle_2d(
                        v.position[0] - o.position[0],
                        v.position[1] - o.position[1],
                        yaw,
                    ),
                    delta,
                    yaw,
                ))
            }
            _ => None,
        };
        attack::Inputs {
            victim_alive,
            relative_angle: aim.map_or(o.aim.relative_angle, |a| a.0),
            aim_delta: aim.map_or(o.aim.aim_delta, |a| a.1),
            preventing_aim: o.aim.preventing_aim,
            orientation: aim.map(|a| a.2),
            weapon_status: if self.tick < o.pre_attack_finished() {
                attack::WeaponStatus::PreAttack
            } else if self.tick >= Self::ready_at(o) && !Self::packed(o) {
                attack::WeaponStatus::Ready
            } else {
                attack::WeaponStatus::NotReady
            },
            slot: o.current_slot.get(),
        }
    }
    fn turret_inputs(&self, id: u32, victim: u32) -> Option<crate::turret::Inputs> {
        let source = self.object(id)?;
        let target = self.object(victim)?;
        let yaw = self.partition.as_ref()?.entry(id)?.angle;
        // TurretAIAimTurretState: a bridge's nearer attack point.
        let at = self
            .nearer_bridge_point(source.position, victim, true)
            .unwrap_or(target.position);
        let dx = at[0] - source.position[0];
        let dy = at[1] - source.position[1];
        let angle = relative_angle_2d(dx, dy, yaw);
        // getVectorTo(FROM_CENTER_3D), from half the owner's height.
        let half_height = self
            .attack_geometry
            .get(source.template)
            .map_or(0.0, |g| g.0)
            / 2.0;
        let pitch_vector = [dx, dy, at[2] - source.position[2] - half_height];
        let index = self.index(victim)?;
        let ground_target = self.templates[target.template].is_kind_of("IMMOBILE")
            || (target.ai.is_some() && self.mover(index).is_some_and(|m| !m.airborne));
        let range = self.current_range(source).map_or(0.0, |r| r.attack_range);
        let source_index = self.index(id)?;
        let bonus = self.weapon_bonus(source, self.weapon_bonus_flags(source_index));
        Some(crate::turret::Inputs {
            relative_angle: angle,
            // TurretAI's aim also fails when getAbleToAttackSpecificObject is not
            // possible: a masked victim.
            victim_alive: target.actor.health > 0.0 && !target.masked,
            in_range: self.query(id, victim)?.within_range,
            preventing_aim: target.aim.preventing_aim,
            weapon_ready: self.tick >= Self::ready_at(source) && !Self::packed(source),
            pre_attack: self.tick < source.pre_attack_finished(),
            pitch_vector,
            ground_target,
            attack_range: range * bonus.field(crate::veterancy::RANGE),
            slot: source.current_slot.get(),
        })
    }
    /// The object status bits this port tracks, by ObjectStatusMaskType name.
    pub(super) fn status_names(&self, id: u32) -> Vec<&'static str> {
        let mut status = self.death_status(id);
        let Some(o) = self.object(id) else {
            return status;
        };
        if o.flame.aflame {
            status.push("AFLAME");
        }
        if Self::using_ability_status(o) {
            status.push("USING_ABILITY");
        }
        if o.repulsor {
            status.push("REPULSOR");
        }
        if o.ai.as_ref().is_some_and(|ai| ai.firing()) {
            status.push("IS_FIRING_WEAPON");
        }
        if o.ai.as_ref().is_some_and(|ai| ai.attacking()) {
            status.push("IS_ATTACKING");
        }
        if o.car_bomb {
            status.push("IS_CARBOMB");
        }
        status
    }
    fn death_status(&self, id: u32) -> Vec<&'static str> {
        let mut status = vec![];
        if self
            .construction
            .as_ref()
            .and_then(|c| c.report.sites.get(&id))
            .is_some_and(|s| s.under_construction)
        {
            status.push("UNDER_CONSTRUCTION");
        }
        if self.pending_destroy.contains(&id) {
            status.push("DESTROYED");
        }
        let Some(o) = self.object(id) else {
            return status;
        };
        // ConvertToHijackedVehicleCrateCollide claims the vehicle for good.
        if o.hijacked {
            status.push("HIJACKED");
        }
        // RiderChangeContain sets STATUS_RIDERn with WEAPON_RIDERn and clears both
        // together, except for a dead bike's rider (destroyed, its status kept).
        const RIDERS: [&str; 8] = [
            "STATUS_RIDER1",
            "STATUS_RIDER2",
            "STATUS_RIDER3",
            "STATUS_RIDER4",
            "STATUS_RIDER5",
            "STATUS_RIDER6",
            "STATUS_RIDER7",
            "STATUS_RIDER8",
        ];
        for (n, name) in RIDERS.into_iter().enumerate() {
            if o.weapon_set_flags & (1 << (crate::weapon_set::WEAPONSET_RIDER1 + n as u32)) != 0 {
                status.push(name);
            }
        }
        status
    }
    fn queue_destroy(&mut self, id: u32) {
        if self.object(id).is_some() && !self.pending_destroy.contains(&id) {
            self.pending_destroy.push(id);
        }
    }
    /// Destroy at an explicit lifecycle boundary; health zero alone retains modules.
    pub fn destroy(&mut self, id: u32) -> Result<(), String> {
        if self.scheduler.current().is_some() {
            return Err("defer destruction until update completes".into());
        }
        let index = self.index(id).ok_or("missing object")?;
        // OpenContain::onDelete destroys any riders still inside a parachute.
        if self.is_parachute(id) {
            for rider in self.riders(id) {
                self.destroy(rider)?;
            }
            self.parachutes.remove(&id);
        }
        self.flights.remove(&id);
        if let Some(rider) = self.objects[index].as_mut().unwrap().portable_rider.take() {
            let _ = self.destroy(rider);
        }
        if let Some(parent) = self.objects[index]
            .as_ref()
            .unwrap()
            .contained_by
            .and_then(|id| self.index(id))
            && self.objects[parent].as_ref().unwrap().portable_rider == Some(id)
        {
            self.objects[parent].as_mut().unwrap().portable_rider = None;
        }
        // Object::onDestroy's cleanUpContain safeguard: a rider leaves its container
        // (removeFromContain) so nothing looks it up there, when that container has a
        // contain module (a Hijacker hidden in a stolen tank has none to leave).
        if let Some(container) = self.objects[index].as_ref().unwrap().contained_by
            && self.object(container).is_some_and(|c| c.contain.is_some())
        {
            self.remove_from_contain(container, id, false);
        }
        // JetAIUpdate::onDelete: release the parking space at the producer.
        if self.objects[index].as_ref().unwrap().jet.is_some() {
            let producer = self.objects[index].as_ref().unwrap().producer;
            if self.parking_airfield(producer).is_some() {
                self.release_space(producer, id);
            }
        }
        self.remove_construction_power(index);
        self.remove_power_bonus(index);
        self.overcharge_deleted(index);
        self.spy_vision_deleted(index);
        self.abilities_destroyed(index);
        // PropagandaTowerBehavior::onDelete.
        self.remove_all_influence(index);
        // Object::onDestroy: handlePartitionCellMaintenance unlooks a destroyed object.
        self.unlook(id);
        if let Some(p) = &mut self.production {
            p.queues.remove(&id);
            p.parking.remove(&id);
        }
        self.pending_destroy.retain(|&pending| pending != id);
        self.trigger_object_changed(index);
        // Object::~Object -> removeObjectFromPathfindMap -> removeUnitFromPathfindMap.
        if let Some(mover) = self.mover(index)
            && let Some(finder) = &mut self.pathfinder
        {
            finder.remove_pos(&mover);
            finder.remove_goal(&mover);
        }
        self.classify_footprint(index, false);
        for &handle in &self.objects[index].as_ref().unwrap().handles {
            if self.scheduler.modules()[handle].index().is_some() {
                self.scheduler.remove(handle);
            }
        }
        for selection in self.selections.values_mut() {
            selection.retain(|&object| object != id);
        }
        self.objects[index] = None;
        self.lookup[id as usize] = None;
        if let Some(p) = &mut self.partition {
            p.unregister(id);
        }
        if let Some(c) = &mut self.construction {
            c.report.sites.remove(&id);
            c.report.tasks.retain(|&builder, _| builder != id);
            c.report.pending.retain(|&builder, _| builder != id);
        }
        self.physics.remove(&id);
        self.locomotors.remove(&id);
        self.spare_locomotors.remove(&id);
        if let Some(p) = &mut self.projectiles {
            p.flights.remove(&id);
            p.missiles.remove(&id);
        }
        // AIDockState's destructor halts the dock machine: say goodbye to every dock.
        let hub = self.hub.get_mut();
        hub.docks.remove(&id);
        hub.stages.remove(&id);
        let docks: Vec<u32> = hub.docks.keys().copied().collect();
        for dock in docks {
            hub.cancel(dock, id);
        }
        Ok(())
    }
    /// Host setup steps record their unported original effects here.
    pub fn record_boundary(&mut self, object: u32, note: &'static str) {
        self.boundary(object, note);
    }
    fn boundary(&mut self, object: u32, note: impl Into<Cow<'static, str>>) {
        self.boundaries.push(Boundary {
            tick: self.tick,
            object,
            note: note.into(),
        });
    }
    /// A stubbed module reached the point where the original module would act: its
    /// update ran, or (for modules without an update) its object entered the game.
    /// Recorded once per module name.
    fn stub_reached(&mut self, object: u32, name: &str) {
        if self.stubs_reached.insert(name.to_owned()) {
            self.boundary(object, format!("module: {name} is not ported"));
        }
    }
    /// TheAI->createGroup(): only the ID counter is observable state here.
    fn create_group(&mut self) {
        self.next_group_id = self.next_group_id.wrapping_add(1);
    }
    /// logicMessageDispatcher preamble: the player's current selection as an AIGroup.
    /// Groups with an object the player does not own are discarded entirely.
    fn selected_group(&mut self, player: u32) -> Option<Vec<u32>> {
        self.create_group();
        let members: Vec<u32> = self
            .selection(player)
            .iter()
            .copied()
            .filter(|&id| self.object(id).is_some())
            .collect();
        if members.is_empty() {
            return None;
        }
        if members
            .iter()
            .any(|&id| self.object(id).unwrap().actor.player != player)
        {
            return None; // removeAnyObjectsNotOwnedByPlayer
        }
        Some(members)
    }
    /// Run an AI command on one object (aiDoCommand), then wake it if notified.
    fn command(
        &mut self,
        id: u32,
        source: CommandSource,
        f: impl FnOnce(
            &mut Ai,
            &View,
            &mut rgenerals_compat::random::Random,
            &mut ai::Effects,
            &ModuleData,
            Option<&mut motion::Ctx>,
        ) -> bool,
    ) {
        let Some(index) = self.index(id) else { return };
        // JetAIUpdate::aiDoCommand starts with getProducerLocation.
        self.jet_producer_location(index);
        // DeliverPayloadAIUpdate::isAllowedToRespondToAiCommands.
        if self.flights.get(&id).is_some_and(|f| !f.accepting) {
            return;
        }
        let o = self.objects[index].as_ref().unwrap();
        if o.dozer_idle_since.is_some() {
            let allowed = self.dozer_command_allowed(id, source);
            self.objects[index]
                .as_mut()
                .unwrap()
                .conditions
                .constructing = false;
            if !allowed {
                return;
            }
            if source == CommandSource::Player && self.build_task_current(id) {
                self.cancel_build_task(id);
            }
        }
        let o = self.objects[index].as_mut().unwrap();
        let Some(mut module) = o.ai.take() else {
            // The original module exists but is not the ported AIUpdateInterface.
            let stub_ai = |name: &str| name == "AIUpdateInterface" || name.ends_with("AIUpdate");
            if o.modules
                .iter()
                .any(|m| matches!(m, ModuleData::Stub { name, .. } if stub_ai(name)))
            {
                self.boundary(id, "command: this AI module type is not ported");
            }
            return;
        };
        let data = self.objects[index]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .find(|m| matches!(m, ModuleData::AiUpdate { .. }))
            .cloned()
            .unwrap();
        let mut rng = self.random.logic.clone();
        let mut effects = ai::Effects::default();
        let (notified, outcome) = self.with_motion(index, false, |world, ctx| {
            f(
                &mut module,
                &View(world),
                &mut rng,
                &mut effects,
                &data,
                ctx,
            )
        });
        self.random.logic = rng;
        let o = self.objects[index].as_mut().unwrap();
        o.actor.target = module.victim();
        o.ai = Some(module);
        if notified && let Some(idle) = &mut o.dozer_idle_since {
            *idle = self.tick;
        }
        self.apply_supply_effects(&mut effects);
        self.apply_contain_effects(id, &effects);
        for &slot in &effects.reset_max_shots {
            self.objects[index].as_mut().unwrap().max_shots[slot] = None;
        }
        if effects.count_changed {
            self.object_count_changed = self.tick;
        }
        for note in effects.boundaries {
            self.boundary(id, note);
        }
        for call in effects.weapon_calls {
            self.weapon_call(index, call);
        }
        if effects.clear_leech {
            self.objects[index].as_mut().unwrap().leech = [false; 3];
        }
        self.chinook_share_victim(index);
        self.apply_motion(index, outcome);
        if notified {
            // friend_notifyStateMachineChanged -> wakeUpNow on the AI update module.
            if let Some(handle) = self.ai_handle(index) {
                self.scheduler.wake_ai(handle, self.tick);
            }
        }
    }
    fn dispatch(&mut self, record: MessageRecord) {
        let player = record.player;
        let group = self.selected_group(player);
        // GameLogicDispatch: these orders release the group's temporary weapon locks
        // first (releaseWeaponLockForGroup); guard and stop orders keep them, and an
        // attack or enter order on an object already gone is dropped before it.
        let target_gone = match record.message {
            Message::DoAttackObject { target }
            | Message::DoForceAttackObject { target }
            | Message::Enter { target } => self.object(target).is_none(),
            _ => false,
        };
        if !target_gone
            && matches!(
                record.message,
                Message::DoAttackObject { .. }
                    | Message::DoForceAttackObject { .. }
                    | Message::DoAttackMoveTo { .. }
                    | Message::DoMoveTo { .. }
                    | Message::DoSalvage { .. }
                    | Message::AddWaypoint { .. }
                    | Message::Enter { .. }
                    | Message::Evacuate
                    | Message::InternetHack
            )
        {
            for &id in group.iter().flatten() {
                if let Some(i) = self.index(id) {
                    self.release_weapon_lock(i, false);
                }
            }
        }
        match record.message {
            Message::ResumeConstruction { target } => {
                if self.object(target).is_some()
                    && let Some(members) = group
                {
                    for id in members {
                        self.resume_construction(id, target, CommandSource::Player);
                    }
                }
            }
            Message::QueueUnitCreate {
                unit,
                production_id,
            } => {
                if let Some(group) = group
                    && group.len() == 1
                {
                    self.queue_unit(group[0], &unit, production_id);
                }
            }
            Message::QueueUpgrade { upgrade } => {
                for id in group.unwrap_or_default() {
                    self.queue_upgrade(id, &upgrade);
                }
            }
            Message::CancelUpgrade { upgrade } => {
                if let Some(group) = group
                    && group.len() == 1
                {
                    self.cancel_upgrade(player, group[0], &upgrade);
                }
            }
            Message::SetRallyPoint { object, position } => {
                self.set_rally_point(object, position);
            }
            Message::SelfDestruct { transfer } => self.self_destruct(player, transfer),
            Message::PlaceBeacon { position } => self.place_beacon(player, position),
            Message::RemoveBeacon => self.remove_beacons(player),
            Message::SetBeaconText { text } => self.set_beacon_text(group.clone(), text),
            Message::SetReplayCamera { .. } => {}
            Message::CancelUnitCreate { production_id } => {
                if let Some(group) = group
                    && group.len() == 1
                {
                    self.cancel_unit(player, group[0], production_id);
                }
            }
            Message::DozerCancelConstruct => {
                if let Some(members) = group
                    && members.len() == 1
                {
                    self.cancel_construction(player, members[0]);
                }
            }
            Message::DozerConstruct {
                unit,
                position,
                angle,
            } => {
                if let Some(group) = group
                    && group.len() == 1
                {
                    let known = self.templates.iter().any(|t| t.name == unit);
                    self.construct(group[0], &unit, position, angle);
                    // GameLogicDispatch: the PlaceBuilding sound at the constructor,
                    // whether or not the build went ahead.
                    if known {
                        self.sound(
                            group[0],
                            SoundSource::Named("PlaceBuilding".into()),
                            None,
                            None,
                        );
                    }
                }
            }
            Message::PurchaseScience { science } => self.purchase_science(player, &science),
            Message::DoSpecialPower {
                power,
                source,
                option,
            } => {
                // BattlePlanUpdate::initiateIntentToDoSpecialPower reads the option.
                for id in source
                    .map(|id| vec![id])
                    .or_else(|| group.clone())
                    .unwrap_or_default()
                {
                    self.choose_battle_plan(id, &power, option);
                }
                self.group_special_power(group, source, &power, crate::special_power::Target::None);
            }
            Message::DoSpecialPowerAtLocation {
                power,
                position,
                angle,
                source,
            } => {
                self.group_special_power(
                    group,
                    source,
                    &power,
                    crate::special_power::Target::At(position, angle),
                );
            }
            Message::DoSpecialPowerAtObject {
                power,
                target,
                source,
            } => {
                self.group_special_power(
                    group,
                    source,
                    &power,
                    crate::special_power::Target::Object(target),
                );
            }
            Message::DestroySelectedGroup => {
                self.selections.remove(&player);
            }
            Message::CreateTeam { hotkey, objects } => {
                if hotkey >= NUM_HOTKEY_SQUADS {
                    return;
                }
                let found: Vec<u32> = objects
                    .into_iter()
                    .filter(|&id| self.object(id).is_some())
                    .collect();
                let squads = self.squads.entry(player).or_default();
                squads[hotkey].clear();
                for id in found {
                    // removeObjectFromHotkeySquad: each squad loses its first copy.
                    for squad in squads.iter_mut() {
                        if let Some(at) = squad.iter().position(|&s| s == id) {
                            squad.remove(at);
                        }
                    }
                    squads[hotkey].push(id);
                }
            }
            Message::SelectTeam { hotkey } | Message::AddTeam { hotkey } => {
                if hotkey >= NUM_HOTKEY_SQUADS {
                    return;
                }
                let live = self.squad_live_objects(player, hotkey);
                let selection = self.selections.entry(player).or_default();
                if matches!(record.message, Message::SelectTeam { .. }) {
                    selection.clear();
                }
                selection.extend(live);
            }
            Message::RemoveFromSelectedGroup { objects } => {
                // GameLogic::deselectObject: each found object leaves a fresh group.
                for id in objects {
                    if self.object(id).is_none() {
                        continue;
                    }
                    self.create_group();
                    if let Some(selection) = self.selections.get_mut(&player) {
                        selection.retain(|&s| s != id);
                    }
                }
            }
            Message::CreateSelectedGroup { new_group, objects } => {
                let mut first = true;
                for id in objects {
                    let Some(o) = self.object(id) else { continue };
                    // GameLogic::selectObject: adding needs a mass-selectable object.
                    let t = &self.templates[o.template];
                    if o.unselectable {
                        continue;
                    }
                    let mass_selectable = o.selectable && !t.is_kind_of("STRUCTURE");
                    let replace = new_group && first;
                    first = false;
                    if !mass_selectable && !replace {
                        continue;
                    }
                    self.create_group();
                    let selection = self.selections.entry(player).or_default();
                    if replace {
                        selection.clear();
                    }
                    if !selection.contains(&id) {
                        selection.push(id);
                    }
                }
            }
            Message::DoSpecialPowerOverrideDestination {
                power,
                position,
                source,
            } => {
                let members = source.map_or_else(|| group.unwrap_or_default(), |id| vec![id]);
                for id in members {
                    if self.object(id).is_some_and(|o| o.actor.player == player) {
                        self.override_destination(id, &power, position);
                    }
                }
            }
            Message::DoAttackObject { target } | Message::DoForceAttackObject { target } => {
                // groupForceAttackObject is groupAttackObjectPrivate(forced).
                let forced = matches!(record.message, Message::DoForceAttackObject { .. });
                let Some(members) = group else {
                    return;
                };
                self.group_attack_object(&members, target, forced, CommandSource::Player);
            }
            Message::DoForceAttackGround { position } => {
                let Some(members) = group else { return };
                // MSG_DO_FORCE_ATTACK_GROUND temporarily locks primary for a busy
                // group; permanent locks (e.g. Ranger flashbangs) take precedence.
                let busy = members.iter().any(|&id| {
                    self.object(id)
                        .and_then(|o| o.ai.as_ref())
                        .is_some_and(|a| !a.is_idle())
                });
                for &id in &members {
                    if let Some(i) = self.index(id) {
                        if busy {
                            self.set_weapon_lock(i, 0, false);
                        } else {
                            self.release_weapon_lock(i, false);
                        }
                    }
                }
                self.group_attack_position(
                    &members,
                    Some(position),
                    CommandSource::Player,
                    ai::NO_MAX_SHOTS_LIMIT,
                );
                if busy {
                    for id in members {
                        if let Some(i) = self.index(id) {
                            self.release_weapon_lock(i, false);
                        }
                    }
                }
            }
            Message::Dock { target } => {
                if let Some(members) = group {
                    self.group_dock(&members, target);
                }
            }
            Message::GetRepaired { target } => {
                if let Some(members) = group {
                    self.group_get_repaired(&members, target);
                }
            }
            Message::Exit { object } => {
                // getSingleObjectFromSelection; the rider must be the player's own.
                let Some(&[container]) = group.as_deref() else {
                    return;
                };
                let Some(index) = self.index(object) else {
                    return;
                };
                if self.objects[index].as_ref().unwrap().actor.player != player {
                    return;
                }
                self.release_weapon_lock(index, false);
                self.command(
                    object,
                    CommandSource::Player,
                    |ai, view, rng, effects, _, ctx| {
                        ai.exit_object(
                            view,
                            object,
                            rng,
                            effects,
                            ctx,
                            container,
                            CommandSource::Player,
                        )
                    },
                );
            }
            Message::SwitchWeapons { slot } => {
                for id in group.unwrap_or_default() {
                    if let Some(index) = self.index(id) {
                        self.set_weapon_lock(index, slot, true);
                    }
                }
            }
            Message::SetMineClearingDetail => {
                for id in group.unwrap_or_default() {
                    if let Some(index) = self.index(id) {
                        self.set_mine_clearing_detail(index, true);
                    }
                }
            }
            Message::DoWeaponAtLocation {
                slot,
                position,
                max_shots,
            } => {
                let members = group.unwrap_or_default();
                if self.weapon_lock_for_group(&members, slot) {
                    self.group_attack_position(
                        &members,
                        Some(position),
                        CommandSource::Player,
                        max_shots,
                    );
                }
            }
            Message::DoWeapon { slot, max_shots } => {
                let members = group.unwrap_or_default();
                if self.weapon_lock_for_group(&members, slot) {
                    self.group_attack_position(&members, None, CommandSource::Player, max_shots);
                }
            }
            Message::DoWeaponAtObject {
                slot,
                target,
                max_shots,
            } => {
                let members = group.unwrap_or_default();
                if self.object(target).is_some() && self.weapon_lock_for_group(&members, slot) {
                    for &id in &members {
                        if id == target {
                            continue;
                        }
                        self.command(
                            id,
                            CommandSource::Player,
                            |ai, view, rng, effects, _, ctx| {
                                ai.attack_object(
                                    view,
                                    id,
                                    rng,
                                    effects,
                                    ctx,
                                    target,
                                    false,
                                    false,
                                    CommandSource::Player,
                                )
                            },
                        );
                    }
                    self.set_max_shots_for_group(&members, max_shots);
                }
            }
            Message::GetHealed { target } => {
                // groupGetHealed: every member's aiGetHealed.
                for id in group.unwrap_or_default() {
                    self.get_healed(id, target, CommandSource::Player);
                }
            }
            Message::DoMoveTo { position } | Message::DoSalvage { position } => {
                let Some(members) = group else { return };
                self.group_move_to_position(&members, position, CommandSource::Player);
            }
            Message::AddWaypoint { position } => {
                let Some(members) = group else { return };
                self.group_add_waypoint(&members, position);
            }
            Message::DoAttackMoveTo { position } => {
                let Some(members) = group else { return };
                self.group_attack_move(&members, position, CommandSource::Player);
            }
            Message::DoGuardPosition { position, mode } => {
                // groupGuardPosition: every member with an AI guards the point.
                let Some(members) = group else { return };
                for id in members {
                    let source = CommandSource::Player;
                    let cmd = JetCommand::GuardPosition(position, mode);
                    if !self.jet_gate(id, source, cmd) && !self.hack_gate(id, source, cmd) {
                        self.guard_position_order(id, position, mode, source);
                    }
                }
            }
            Message::DoGuardObject { target, mode } => {
                // groupGuardObject: every member with an AI guards the object.
                let Some(members) = group else { return };
                if self.object(target).is_none() {
                    return;
                }
                for id in members {
                    let source = CommandSource::Player;
                    let cmd = JetCommand::GuardObject(target, mode);
                    if !self.jet_gate(id, source, cmd) && !self.hack_gate(id, source, cmd) {
                        self.guard_object_order(id, target, mode, source);
                    }
                }
            }
            Message::DoRepair { target } => {
                // groupRepair: every member's aiRepair; dozers take the task.
                let Some(members) = group else { return };
                if self.object(target).is_none() {
                    return;
                }
                for id in members {
                    self.repair_object(id, target, CommandSource::Player);
                }
            }
            Message::Enter { target } => {
                // groupEnter: every member's aiEnter.
                let Some(members) = group else { return };
                if self.object(target).is_none() {
                    return;
                }
                for id in members {
                    let o = self.object(id).unwrap();
                    if o.jet.is_some() {
                        self.jet_land_command(id, target, false);
                        continue;
                    }
                    let mobile = self.is_mobile(o);
                    self.command(
                        id,
                        CommandSource::Player,
                        |ai, view, rng, effects, _, ctx| {
                            ai.enter_object(
                                view,
                                id,
                                rng,
                                effects,
                                ctx,
                                target,
                                mobile,
                                CommandSource::Player,
                            )
                        },
                    );
                }
            }
            Message::CombatDrop { target, position } => {
                for id in group.unwrap_or_default() {
                    self.command(
                        id,
                        CommandSource::Player,
                        |ai, view, rng, effects, _, ctx| {
                            ai.combat_drop(
                                view,
                                id,
                                rng,
                                effects,
                                ctx,
                                target,
                                position,
                                CommandSource::Player,
                            )
                        },
                    );
                }
            }
            Message::EnableRetaliationMode { enabled } => {
                if enabled {
                    self.retaliation.insert(player);
                } else {
                    self.retaliation.remove(&player);
                }
            }
            Message::InternetHack => {
                for id in group.unwrap_or_default() {
                    self.hack_internet(id, CommandSource::Player);
                }
            }
            Message::ExecuteRailedTransport => {
                let members = group.unwrap_or_default();
                self.group_execute_railed_transport(&members);
            }
            Message::Evacuate => {
                for container in group.unwrap_or_default() {
                    if self.object(container).is_some_and(|o| o.ai.is_some()) {
                        self.command(
                            container,
                            CommandSource::Player,
                            |ai, view, rng, effects, _, ctx| {
                                ai.evacuate(
                                    view,
                                    container,
                                    rng,
                                    effects,
                                    ctx,
                                    CommandSource::Player,
                                )
                            },
                        );
                    } else {
                        self.order_passengers_out(container, CommandSource::Player);
                    }
                }
            }
            Message::DoCheer => {
                // AIGroup::groupCheer: setSpecialModelConditionState(SPECIAL_CHEERING,
                // LOGICFRAMES_PER_SECOND * 3) on each member.
                let until = self.tick + 3 * 30;
                for id in group.unwrap_or_default() {
                    if let Some(o) = self.index(id).and_then(|i| self.objects[i].as_mut()) {
                        o.conditions.cheering_until = Some(until);
                    }
                }
            }
            Message::Sell => {
                // groupSell
                for id in group.unwrap_or_default() {
                    self.sell_object(id);
                }
            }
            Message::ToggleOvercharge => {
                // groupToggleOvercharge
                for id in group.unwrap_or_default() {
                    self.toggle_overcharge(id);
                }
            }
            Message::DoScatter => {
                let Some(members) = group else { return };
                self.group_scatter(&members, CommandSource::Player);
            }
            Message::CreateFormation => {
                let Some(members) = group else { return };
                self.group_create_formation(&members);
            }
            Message::DoStop => {
                let Some(members) = group else { return };
                // AIGroup::groupIdle: a container without its own AI (a
                // garrisoned building) forwards stop to all occupants.
                let members: Vec<_> = members
                    .into_iter()
                    .flat_map(|id| {
                        let mut stop = vec![id];
                        if self.object(id).is_some_and(|o| o.ai.is_none()) {
                            stop.extend(self.riders(id));
                        }
                        stop
                    })
                    .collect();
                let now = self.tick;
                for id in members {
                    let o = self.object(id).unwrap();
                    let projectile = self.templates[o.template].is_kind_of("PROJECTILE");
                    // A CAN_STEALTH unit neither STEALTHED nor DETECTED: its StealthDelay.
                    let stealth_delay = o
                        .modules
                        .iter()
                        .find_map(|m| match *m {
                            ModuleData::Stealth { delay, innate, .. } => Some((delay, innate)),
                            _ => None,
                        })
                        .filter(|&(_, innate)| innate || o.can_stealth)
                        .filter(|_| !o.stealthed && now >= o.detected_until)
                        .map(|(delay, _)| delay);
                    // JetAIUpdate::aiDoCommand may defer the stop or send the jet home.
                    let gated = self.jet_gate(id, CommandSource::Player, JetCommand::Idle);
                    self.command(
                        id,
                        CommandSource::Player,
                        |ai, view, rng, effects, data, ctx| {
                            let ModuleData::AiUpdate {
                                forbid_player_commands,
                                ..
                            } = *data
                            else {
                                unreachable!()
                            };
                            let idled = !gated
                                && ai.idle(
                                    view,
                                    id,
                                    rng,
                                    effects,
                                    ctx,
                                    projectile,
                                    forbid_player_commands,
                                    CommandSource::Player,
                                );
                            if let Some(delay) = stealth_delay {
                                ai.delay_mood_for_stealth(now, delay, rng);
                            }
                            idled
                        },
                    );
                    self.order_slaves(id, mob::SlaveOrder::Idle, CommandSource::Player);
                }
            }
        }
    }
    /// GameLogic::update for the ported subsystems: command list, sleepy updates,
    /// partition position coverage, frame increment. Scripts, players, radar and victory
    /// updates are not ported.
    pub fn step(&mut self, mut emit: impl FnMut(Event)) {
        if let Some(p) = &mut self.projectiles {
            p.detonations.clear();
        }
        self.effects.clear();
        self.shots.clear();
        self.temp_shots.clear();
        self.notices.clear();
        self.transitions.clear();
        self.compact_objects();
        // GameLogic::update: TheScriptEngine->UPDATE() before the command list.
        self.update_scripts();
        // A script freeze, or a camera movement under CAMERA_MOD_FREEZE_TIME, returns
        // before the command list and every object, keeping the logic frame. The
        // view still updates, as the client keeps drawing.
        let exists = |w: &Self, id: u32| w.object(id).is_some();
        let frozen = self
            .scripts
            .as_ref()
            .is_some_and(|e| e.freeze_by_script || (e.motion.freeze && !e.motion.finished()));
        if let Some(mut engine) = self.scripts.take() {
            engine.motion.step(|id| exists(self, id));
            self.scripts = Some(engine);
        }
        if frozen {
            self.frozen_steps += 1;
            return;
        }
        // TerrainLogic::update after the scripts, before the commands and objects.
        self.update_water();
        while let Some(record) = self
            .messages
            .get(self.next_message)
            .filter(|m| m.tick == self.tick)
            .cloned()
        {
            self.dispatch(record);
            self.next_message += 1;
        }
        let mut destroy_list = Vec::new();
        while let Some(handle) = self.scheduler.begin_due(self.tick) {
            let reference = &self.module_refs[handle];
            let index = self
                .index(reference.object)
                .expect("destroy unregisters modules");
            let slot = reference.slot;
            // GameLogic::update: a disabled object's module runs only if it processes
            // one of the object's disabled types (else it is retried next frame).
            // PhysicsBehavior and SlowDeathBehavior process every type.
            let o = self.objects[index].as_ref().unwrap();
            if o.disabled(self.tick) {
                let physics = self
                    .physics
                    .get(&reference.object)
                    .is_some_and(|(h, _)| *h == handle);
                if !physics
                    && !Self::processes_disabled(&o.modules[slot], o.disabled_types(self.tick))
                {
                    if matches!(
                        o.modules[slot],
                        ModuleData::AiUpdate {
                            dozer_bored_frames: Some(_),
                            ..
                        }
                    ) {
                        self.dozer_disabled_edge(index);
                    }
                    self.scheduler.finish_update(self.tick, SLEEP_NONE as i32);
                    continue;
                }
            }
            let sleep = match self.objects[index].as_ref().unwrap().modules[slot] {
                ModuleData::DiagnosticSleep { frames, .. } => frames,
                ModuleData::AiUpdate {
                    locomotor_sleep,
                    dozer_bored_frames,
                    dozer,
                    jet,
                    ref deploy,
                    assault,
                    wander,
                    deliver,
                    ref railed,
                    flight_deck,
                    ..
                } => {
                    // FlightDeckBehavior::update replaces AIUpdateInterface::update
                    // and never sleeps.
                    if flight_deck {
                        let id = self.objects[index].as_ref().unwrap().actor.id;
                        self.update_deck(id);
                        SLEEP_NONE
                    } else {
                        let deploy = deploy.clone();
                        let railed = railed.is_some();
                        let id = self.objects[index].as_ref().unwrap().actor.id;
                        if railed {
                            self.railed_ai_load(id);
                        }
                        // DeliverPayloadAIUpdate::update: the delivery machine and the dive
                        // run before AIUpdateInterface::update.
                        if deliver {
                            self.update_delivery(id, &mut emit);
                        }
                        if wander {
                            self.wander(index);
                        }
                        if let Some(ratio) = assault {
                            self.update_assault(index, ratio);
                        }
                        // DeployStyleAIUpdate::update runs before the AI update.
                        if let Some(d) = &deploy {
                            self.update_deploy(index, d);
                        }
                        let sleep = self.update_ai(index, locomotor_sleep, &mut emit);
                        // RailedTransportAIUpdate::update never sleeps either.
                        if railed {
                            self.railed_ai_update(id);
                        }
                        // JetAIUpdate::update: "for now, must not sleep".
                        // AssaultTransportAIUpdate, DeployStyleAIUpdate, WanderAIUpdate and
                        // DeliverPayloadAIUpdate never sleep either.
                        let sleep = if jet.is_some()
                            || assault.is_some()
                            || deploy.is_some()
                            || wander
                            || deliver
                            || railed
                        {
                            SLEEP_NONE
                        } else {
                            sleep
                        };
                        if let Some(bored) = dozer_bored_frames {
                            // WorkerAIUpdate runs its dozer machine only in AS_DOZER.
                            if !self.objects[index]
                                .as_ref()
                                .unwrap()
                                .ai
                                .as_ref()
                                .is_some_and(|ai| ai.truck().is_some_and(|t| t.acting_as_truck))
                            {
                                self.update_construction(index);
                                let id = self.objects[index].as_ref().unwrap().actor.id;
                                let range = dozer.map_or(0.0, |d| {
                                    if self.ai_controlled(id) {
                                        d.ai_bored_range
                                    } else {
                                        d.bored_range
                                    }
                                });
                                self.update_dozer_idle(index, bored, range);
                            } else if self.objects[index].is_some() {
                                // "If we are harvesting, we can be diverted to clear mines."
                                self.set_mine_clearing_detail(index, true);
                            }
                            SLEEP_NONE
                        } else {
                            sleep
                        }
                    }
                }
                ModuleData::SlowDeath { ref data, .. } => {
                    let o = self.objects[index].as_ref().unwrap();
                    if o.death.is_none()
                        && o.bus.is_some()
                        && let Some(bus) = data.bus.clone()
                    {
                        self.update_bus(index, &bus)
                    } else if !o.death.as_ref().is_some_and(|(active, _)| *active == slot) {
                        self.scheduler
                            .finish_update(self.tick, SLEEP_FOREVER as i32);
                        continue;
                    } else {
                        if self.update_death(index, slot) {
                            destroy_list.push(self.objects[index].as_ref().unwrap().actor.id);
                        }
                        SLEEP_NONE
                    }
                }
                ModuleData::FireWeaponUpdate { .. } => self.update_fire_weapon(index, slot),
                ModuleData::PointDefenseLaser { .. } => self.update_point_defense(index, slot),
                ModuleData::CleanupHazard { .. } => self.update_cleanup(index, slot),
                ModuleData::SmartBombHoming {
                    course_correction, ..
                } => self.update_smart_bomb(index, course_correction),
                ModuleData::BunkerBuster {
                    ref crash_fx,
                    crash_fx_frequency,
                    ..
                } => {
                    let crash_fx = crash_fx.clone();
                    let o = self.objects[index].as_ref().unwrap();
                    let id = o.actor.id;
                    if o.bunker_victim.is_none() {
                        let victim = self.missile(id).and_then(|m| m.victim);
                        self.objects[index].as_mut().unwrap().bunker_victim = victim;
                    }
                    // CrashThroughBunkerFX on a missile killing itself in a bunker,
                    // every CrashThroughBunkerFXFrequency frames ("not too much").
                    if let Some(fx) = crash_fx
                        && crash_fx_frequency != 0
                        && self.tick % crash_fx_frequency == 1
                        && self.missile(id).is_some_and(|m| m.no_collisions)
                    {
                        self.death_fx(id, &fx, true);
                    }
                    SLEEP_NONE
                }
                ModuleData::DynamicShroud { data, .. } => self.update_dynamic_shroud(index, data),
                ModuleData::PilotFindVehicle { .. } => self.update_pilot_find_vehicle(index, slot),
                ModuleData::Topple { .. } => self.update_topple(index, slot),
                ModuleData::StructureCollapse { .. } | ModuleData::StructureTopple { .. } => {
                    self.update_structure_death(index, slot)
                }
                ModuleData::Countermeasures { .. } => self.update_countermeasures(index, slot),
                ModuleData::Poisoned { .. } => self.update_poisoned(index, slot),
                ModuleData::OclUpdate { .. } => self.update_ocl(index, slot),
                ModuleData::Slaved { .. } => self.update_slaved(index, slot),
                ModuleData::SpecialAbility { .. }
                | ModuleData::StickyBomb { .. }
                | ModuleData::Flammable { .. }
                | ModuleData::FireSpread { .. }
                | ModuleData::ParticleCannon { .. } => SLEEP_FOREVER,
                ModuleData::BaseRegenerate { rate, delay, .. } => {
                    self.update_base_regenerate(index, rate, delay)
                }
                ModuleData::BattlePlan { .. } => self.update_battle_plan(index, slot),
                ModuleData::Stealth { .. } => self.update_stealth(index, slot),
                ModuleData::StealthDetector { .. } => self.update_stealth_detector(index, slot),
                ModuleData::Projectile { .. } => self.update_projectile(index, &mut emit),
                ModuleData::Missile { .. } => self.update_missile(index, &mut emit),
                ModuleData::OneShotSpawn { .. } => self.update_one_shot_spawn(index, slot),
                ModuleData::Spawner { .. } => self.update_spawner(index, slot),
                ModuleData::AutoHeal { .. } => self.update_auto_heal(index, slot),
                // TempWeaponBonusHelper::update: sleep driven, so the timer is done.
                ModuleData::TempWeaponBonus { .. } => {
                    self.clear_temp_weapon_bonus(index);
                    SLEEP_FOREVER
                }
                ModuleData::RepulsorHelper { .. } => self.update_repulsor_helper(index),
                ModuleData::WeaponBonus { ref data, .. } => {
                    let data = data.clone();
                    self.update_weapon_bonus(index, &data)
                }
                ModuleData::Horde { ref data, .. } => {
                    let data = data.clone();
                    self.update_horde(index, &data)
                }
                ModuleData::Overcharge { data, .. } => self.update_overcharge(index, &data),
                ModuleData::PowerPlant { .. } => self.update_power_plant(index),
                ModuleData::ProjectileStream { .. } => self.update_projectile_stream(index),
                ModuleData::Emp { ref data, .. } => {
                    let data = data.clone();
                    self.update_emp(index, &data)
                }
                ModuleData::MissileLauncher { ref data, .. } => {
                    let data = data.clone();
                    self.update_missile_launcher(index, &data)
                }
                ModuleData::PropagandaTower { ref data, .. } => {
                    let data = data.clone();
                    self.update_propaganda(index, &data)
                }
                ModuleData::GrantStealth { ref data, .. } => {
                    let data = data.clone();
                    self.update_grant_stealth(index, &data)
                }
                ModuleData::Minefield { ref data, .. } => {
                    let data = data.clone();
                    self.update_mine(index, &data)
                }
                ModuleData::GenerateMinefield { ref data, .. } => {
                    let data = data.clone();
                    self.update_minefield_generator(index, &data)
                }
                ModuleData::Transport { .. } => self.update_transport(index),
                ModuleData::Physics { .. }
                    if self
                        .physics
                        .get(&reference.object)
                        .is_some_and(|(h, _)| *h == handle) =>
                {
                    self.update_physics(index, &mut emit)
                }
                // LifetimeUpdate::update: kill (not destroy) when time is up.
                ModuleData::RebuildHole { .. } => self.update_rebuild_hole(index, slot),
                ModuleData::CommandButtonHunt { .. } => {
                    self.update_command_button_hunt(index, slot)
                }
                ModuleData::LeafletDrop { .. } => self.update_leaflet_drop(index, slot),
                ModuleData::HeightDie { .. } => self.update_height_die(index, slot),
                ModuleData::SpectreGunship { .. } => self.update_spectre(index, slot),
                ModuleData::HelixPortable { .. } => self.update_helix_portable(index),
                ModuleData::SpectreDeployment { .. } => {
                    let o = self.objects[index].as_ref().unwrap();
                    if o.sold
                        || Self::effectively_dead(o)
                        || self.under_construction_site(o.actor.id)
                    {
                        SLEEP_FOREVER
                    } else {
                        SLEEP_NONE
                    }
                }
                ModuleData::Float { .. } => self.update_float(index),
                ModuleData::TensileFormation { .. } => self.update_tensile(index),
                ModuleData::Railroad { .. } => self.update_railroad(index),
                ModuleData::Bridge { .. } => self.update_landmark(index),
                ModuleData::FireWeaponWhenDamaged { .. } => self.update_damage_weapon(index, slot),
                ModuleData::Deletion { .. } => {
                    destroy_list.push(self.objects[index].as_ref().unwrap().actor.id);
                    SLEEP_FOREVER
                }
                ModuleData::Lifetime { .. } => {
                    self.kill_object(reference.object);
                    SLEEP_FOREVER
                }
                // ParkingPlaceBehavior::update runs every frame.
                ModuleData::ParkingPlace { .. } => {
                    self.update_parking(reference.object);
                    SLEEP_NONE
                }
                ModuleData::SpyVision { .. } => self.update_spy_vision(index, slot),
                ModuleData::AutoDeposit { .. } => self.update_auto_deposit(index, slot),
                ModuleData::Checkpoint { .. } => self.update_checkpoint(index),
                ModuleData::AnimationSteering { transition, .. } => {
                    self.update_steering(index, transition)
                }
                ModuleData::EnemyNear { delay, .. } => self.update_enemy_near(index, delay),
                ModuleData::WarehouseCrippling { .. } => {
                    self.update_warehouse_crippling(index, slot)
                }
                ModuleData::AutoFindHealing { ref data, .. } => {
                    let data = data.clone();
                    self.update_auto_find_healing(index, &data)
                }
                ModuleData::FiringTracker { .. } => self.update_firing_tracker(index),
                ModuleData::WaveGuide { ref data, .. } => {
                    let data = data.clone();
                    self.update_wave_guide(index, &data)
                }
                ModuleData::StatusDamageHelper { .. } => {
                    // StatusDamageHelper::update: sleep driven, so the timer is done.
                    self.objects[index].as_mut().unwrap().status_damage = None;
                    SLEEP_FOREVER
                }
                ModuleData::Dock { .. } if self.is_dock_module(reference.object, handle) => {
                    self.update_dock(reference.object)
                }
                ModuleData::Production { .. } if self.is_production_module(reference.object) => {
                    self.update_production(index)
                }
                // An unported module, or a ported one whose system this world does not
                // run: do nothing and sleep until something wakes it.
                ModuleData::Stub { ref name, .. } => {
                    let name = name.clone();
                    self.stub_updates += 1;
                    self.stub_reached(reference.object, &name);
                    SLEEP_FOREVER
                }
                ModuleData::Physics { .. }
                | ModuleData::Dock { .. }
                | ModuleData::Production { .. }
                | ModuleData::AssistedTargeting { .. }
                | ModuleData::Delegated { .. } => {
                    self.stub_updates += 1;
                    SLEEP_FOREVER
                }
                ModuleData::ClientOnly { .. } => SLEEP_FOREVER,
                ModuleData::Parachute { .. } => self.update_parachute(index),
                ModuleData::TechBuilding {
                    ref pulse_fx,
                    pulse_rate,
                    ..
                } => {
                    let fx = pulse_fx.clone();
                    self.update_tech_building(index, fx, pulse_rate)
                }
                // NeutronBlastBehavior::update does nothing.
                ModuleData::NeutronBlast { .. } => SLEEP_FOREVER,
                ModuleData::NeutronMissile { ref data, .. } => {
                    let data = data.clone();
                    self.update_neutron_missile(index, &data)
                }
                ModuleData::Firestorm { data, .. } => self.update_firestorm(index, &data),
                ModuleData::MobMember { data, .. } => self.update_mob_member(index, &data),
                ModuleData::DemoTrap { ref data, .. } => {
                    let data = data.clone();
                    self.update_demo_trap(index, &data)
                }
                ModuleData::CooldownOcl { ref data, .. } => {
                    let data = data.clone();
                    self.update_cooldown_ocl(index, slot, &data)
                }
                ModuleData::Hijacker { ref parachute, .. } => {
                    let parachute = parachute.clone();
                    self.update_hijacker(index, &parachute)
                }
                ModuleData::ActiveBody { .. }
                | ModuleData::DestroyDie { .. }
                | ModuleData::CrateDie { .. }
                | ModuleData::CreateObjectDie { .. }
                | ModuleData::FireWeaponWhenDead { .. }
                | ModuleData::Crate { .. }
                | ModuleData::FireWeaponCollide { .. }
                | ModuleData::Upgrade { .. }
                | ModuleData::GrantUpgrade { .. }
                | ModuleData::LockWeapon { .. }
                | ModuleData::InstantDeath { .. }
                | ModuleData::FxListDie { .. }
                | ModuleData::InactiveBody { .. }
                | ModuleData::RebuildHoleExpose { .. }
                | ModuleData::UpgradeDie { .. }
                | ModuleData::EjectPilot { .. }
                | ModuleData::VeterancyGain { .. }
                | ModuleData::DamDie { .. }
                | ModuleData::PowerCompletionDie { .. }
                | ModuleData::CrushDie { .. }
                | ModuleData::BridgeTower { .. } => {
                    unreachable!("non-update module")
                }
            };
            self.scheduler.finish_update(self.tick, sleep as i32);
        }
        self.process_pathfind_queue();
        // AI::update: ThePlayerList->UPDATE() after the pathfind queue.
        self.update_players();
        // TheBuildAssistant->UPDATE(), after the AI update and before the partition.
        self.update_sell();
        let update = self.partition.as_mut().map(|p| {
            let u = p.update();
            let changed: Vec<u32> = u.cell_changes.iter().map(|c| c.id).collect();
            (u.possible_contacts.clone(), changed)
        });
        // Object::onPartitionCellChange looks again; then the undo queue runs.
        let contacts = update.map(|(contacts, changed)| {
            self.update_shroud(&changed);
            contacts
        });
        if let (Some(contacts), true) = (contacts, self.projectiles.is_some()) {
            self.process_contacts(&contacts, &mut emit);
        }
        self.update_power_pauses();
        self.update_defectors();
        self.update_payloads();
        self.update_subdual_healing();
        self.update_flames(&mut emit);
        self.update_beams(&mut emit);
        self.flush_temp_weapons(&mut emit);
        self.update_hacked();
        self.update_power_sabotage();
        self.update_scuttle();
        for id in destroy_list {
            self.queue_destroy(id);
        }
        let pending = std::mem::take(&mut self.pending_destroy);
        for id in pending {
            if self.object(id).is_some() {
                self.destroy(id).expect("deferred destruction");
            }
        }
        // TheWeaponStore->UPDATE() after processDestroyList.
        self.update_delayed_damage(&mut emit);

        for event in std::mem::take(&mut self.deferred_events) {
            emit(event);
        }
        self.update_victory();

        // Source condition input projection after updates; Drawable matching stays client-side.
        for o in self.objects.iter_mut().flatten() {
            let a = o.attack_snapshot();
            o.conditions.dying =
                o.ai.as_ref()
                    .is_some_and(|a| a.state() == Some(ai::AI_DEAD));
            o.conditions.attacking =
                !o.conditions.dying && o.ai.as_ref().is_some_and(Ai::attacking);
            o.conditions.exploded = o
                .death
                .as_ref()
                .filter(|(_, d)| d.flung)
                .map(|(_, d)| d.bounced);
            o.conditions.aiming = !o.conditions.dying && a.aiming;
            o.conditions.firing = !o.conditions.dying && a.firing;
            o.conditions.weapons = [WeaponCondition::None; 3];
            o.conditions.pre_attack_frames = None;
            let slot = o.current_slot();
            let has_weapon = o
                .weapons(&self.templates)
                .and_then(|d| d.slot(slot))
                .is_some();
            if o.actor.health > 0.0 && has_weapon {
                let (ammo, ready, reloading, last) = if slot == 0 {
                    (o.actor.ammo, o.actor.ready_at, o.reloading, o.last_shot)
                } else {
                    let w = &o.slots[slot - 1];
                    (w.ammo, w.ready_at, w.reloading, w.last_shot)
                };
                let pre_attack = o.pre_attack_finished();
                let phase = if last == Some(self.tick) {
                    WeaponCondition::Firing
                } else if !o.conditions.attacking {
                    WeaponCondition::None
                } else if self.tick < pre_attack {
                    o.conditions.pre_attack_frames = Some(pre_attack - self.tick);
                    WeaponCondition::PreAttack
                } else if self.tick < ready {
                    if reloading {
                        WeaponCondition::Reloading
                    } else if ammo == 0 {
                        WeaponCondition::None
                    } else {
                        WeaponCondition::Between
                    }
                } else if ammo > 0 && (a.aiming || a.firing) {
                    // Preserve the firing pose on ready frames between burst shots.
                    WeaponCondition::Between
                } else {
                    WeaponCondition::None
                };
                o.conditions.weapons[slot] = phase;
            }
            o.conditions.using_primary = o.conditions.weapons[0] != WeaponCondition::None;
            o.conditions.primary_shot = o.conditions.weapons[0] == WeaponCondition::Firing;
            o.conditions.between_primary = o.conditions.weapons[0] == WeaponCondition::Between;
        }
        self.tick += 1;
    }
    /// `Object::kill()`: UNRESISTABLE damage of the maximum health, NORMAL death.
    /// An InactiveBody only processes its die modules, once.
    pub(super) fn kill_object(&mut self, id: u32) {
        self.kill_object_as(id, crate::damage_types::DamageType::Unresistable, "NORMAL");
    }
    /// `Object::kill(damageType, deathType)`.
    pub(super) fn kill_object_as(
        &mut self,
        id: u32,
        damage_type: crate::damage_types::DamageType,
        death: &str,
    ) {
        let Some(index) = self.index(id) else { return };
        let o = self.objects[index].as_mut().unwrap();
        let inactive = o
            .modules
            .iter()
            .any(|m| matches!(m, ModuleData::InactiveBody { .. }));
        if inactive {
            if o.actor.death_tick.is_none() {
                o.actor.death_tick = Some(self.tick);
                self.on_die(index, None, death, 0.0, 0.0, 0.0);
            }
        } else if o.actor.health > 0.0 {
            let maximum = o.max_health;
            let Some(hit) = self.hit_or_kill(index, maximum, damage_type, true) else {
                return;
            };
            // ActiveBody::attemptDamage: the damage modules' onDamage precede onDie, so
            // a killed (or immortal) body still fires its FireWeaponWhenDamaged weapon.
            self.auto_heal_on_damage(index);
            self.warehouse_crippling_on_damage(index);
            if hit.health < hit.before {
                self.damage_weapon_on_damage(index, damage_type, hit.damage);
            }
            if hit.died {
                self.on_die(
                    index,
                    None,
                    death,
                    hit.damage,
                    hit.before - hit.health,
                    hit.maximum,
                );
            }
        }
    }
    /// `Object::attemptDamage` without a source: the body's damage, then its die
    /// modules when it kills.
    pub(super) fn attempt_damage(
        &mut self,
        id: u32,
        amount: f32,
        damage_type: crate::damage_types::DamageType,
        death: &str,
    ) {
        let Some(index) = self.index(id) else { return };
        if let Some(hit) = self.hit(index, amount, damage_type)
            && hit.died
        {
            self.on_die(
                index,
                None,
                death,
                hit.damage,
                hit.before - hit.health,
                hit.maximum,
            );
        }
    }
    fn update_physics(&mut self, index: usize, emit: &mut impl FnMut(Event)) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        // A transport rider is held and out of the world: no physics step.
        let Some(entry) = self.partition.as_ref().unwrap().entry(id) else {
            return SLEEP_NONE;
        };
        let angle = entry.angle;
        let terrain = self.terrain.as_ref().unwrap();
        let mut inputs = crate::physics::Inputs {
            held: o.held || o.death.as_ref().is_some_and(|(_, s)| s.held),
            ..Default::default()
        };
        if let Some(l) = self.locomotors.get(&id) {
            inputs.stick_to_ground = l.definition().stick_to_ground;
            // applyFrictionalForces: a jet taxiing on a carrier deck brakes as if
            // grounded.
            inputs.friction_when_airborne = l.definition().airborne_friction
                || (o.on_deck && o.ai.is_some() && o.loco_set == LOCOMOTORSET_TAXIING);
            inputs.braking = self.physics[&id].1.locomotor_braking();
        }
        // The deck's height lifts the ground of the jets parked on it.
        let deck = self.deck_ground_offset(id);
        // PhysicsBehavior's ground is getLayerHeight on the object's layer.
        let layer = Self::object_layer(o);
        let in_freefall = self.physics[&id].1.snapshot().in_freefall;
        let result = self.physics.get_mut(&id).unwrap().1.step(
            self.tick,
            o.position,
            [
                rgenerals_compat::numeric::cos(angle),
                rgenerals_compat::numeric::sin(angle),
            ],
            inputs,
            |x, y| {
                terrain.sample(x, y).expect("finite core position");
                terrain.layer_height(x, y, layer) + deck
            },
        );
        {
            let c = &mut self.objects[index].as_mut().unwrap().conditions;
            if result.stun_cleared {
                c.stunned = false;
            }
            if result.stun_grounded {
                c.stunned_flailing = false;
                c.stunned = true;
            }
        }
        if in_freefall && self.physics[&id].1.snapshot().was_airborne {
            let o = self.objects[index].as_mut().unwrap();
            o.freefall_disabled = true;
            o.conditions.freefall = true;
        }
        // A tumbling shell keeps its physics rotation: its flight sets only the position.
        let tumbling = self.objects[index]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .any(|m| matches!(m, ModuleData::Projectile { data, .. } if data.tumble_randomly));
        let projectile = self
            .projectiles
            .as_ref()
            .is_some_and(|p| p.flights.contains_key(&id) || p.missiles.contains_key(&id));
        let oriented = projectile && !tumbling;
        // PhysicsBehavior::update destroys invalid transforms; spent missiles may
        // continue flying outside the map at MinSpeed.
        if result.position.iter().any(|v| !v.is_finite()) {
            self.queue_destroy(id);
            return SLEEP_NONE;
        }
        self.set_position(id, result.position)
            .expect("finite physics position");
        if let Some(tumble) = result.orientation.filter(|_| !oriented) {
            self.partition
                .as_mut()
                .unwrap()
                .set_transform(id, result.position, tumble)
                .expect("physics transform yaw");
        } else if !oriented {
            let refreshed_angle = self.locomotors.get_mut(&id).map_or_else(
                || {
                    rgenerals_compat::numeric::atan2(
                        rgenerals_compat::numeric::sin(angle),
                        rgenerals_compat::numeric::cos(angle),
                    )
                },
                |l| l.orientation_after_physics(angle),
            );
            self.set_orientation(id, refreshed_angle)
                .expect("physics transform yaw");
        }
        // PhysicsBehavior::testStunnedUnitForDestruction on a stunned bounce: upside
        // down, off the map, or on a cliff or in water it has no locomotor for.
        if let Some(upside_down) = result.stun_landing {
            let p = result.position;
            let surfaces = self.mover(index).map(|m| m.surfaces);
            let lacks = |bit: u32| surfaces.is_some_and(|s| s & bit == 0);
            let cliff = self
                .terrain
                .as_ref()
                .and_then(|t| t.sample(p[0], p[1]).ok())
                .is_some_and(|s| s.cliff);
            if upside_down
                || self.off_map(p)
                || (cliff && lacks(crate::pathfinding::LOCOMOTORSURFACE_CLIFF))
                || (self.underwater(p) && lacks(crate::pathfinding::LOCOMOTORSURFACE_WATER))
            {
                self.kill_object(id);
            }
        }
        // obj->onCollide(NULL) for anything else: every collide module but
        // ParachuteContain ignores the ground; doBounceSound is audio.
        if result.landed && self.is_parachute(id) {
            self.parachute_landed(id);
        }
        if result.landed && projectile {
            // obj->onCollide(NULL, ...) -> projectileHandleCollision(NULL), skipped once
            // a detonation set OBJECT_STATUS_NO_COLLISIONS.
            let system = self.projectiles.as_ref().unwrap();
            if let Some(m) = system.missiles.get(&id) {
                if !m.no_collisions {
                    self.missile_collide(id, None, emit);
                }
            } else if system.flights.get(&id).is_some_and(|f| !f.no_collisions) {
                self.projectile_collide(id, None, emit);
            }
        }
        if result.kill
            && (!self.templates[self.objects[index].as_ref().unwrap().template].is_kind_of("DRONE")
                || Self::effectively_dead(self.objects[index].as_ref().unwrap())
                || self.objects[index].as_ref().unwrap().unmanned)
        {
            self.kill_object(id);
        }
        // Projectiles carry a projectile-update interface: no falling damage. Otherwise
        // attemptDamage(DAMAGE_FALLING, DEATH_SPLATTED) from the object itself; the
        // SPLATTED model condition on death is presentation.
        if result.falling_damage > 0.0 && !projectile {
            let o = self.objects[index].as_ref().unwrap();
            if o.has_body
                && !Self::effectively_dead(o)
                && let Some(hit) = self.hit(
                    index,
                    result.falling_damage,
                    crate::damage_types::DamageType::Falling,
                )
            {
                self.finish_hit(id, index, hit, "SPLATTED", emit);
            }
        }
        // PhysicsBehavior clears freefall after landing damage and callbacks.
        if !self.physics[&id].1.snapshot().was_airborne {
            let o = self.objects[index].as_mut().unwrap();
            o.freefall_disabled = false;
            o.conditions.freefall = false;
        }
        result.sleep
    }
    fn update_ai(
        &mut self,
        index: usize,
        locomotor_sleep: u32,
        emit: &mut impl FnMut(Event),
    ) -> u32 {
        // JetAIUpdate::update starts with getProducerLocation, then its idle branch.
        self.jet_producer_location(index);
        self.jet_idle_update(index);
        // JetAIUpdate publishes this after its idle branch and before base AI can
        // change locomotion/velocity. Do not reconstruct it from post-frame speed.
        if let Some(jet) = self.objects[index].as_ref().unwrap().jet {
            let o = self.objects[index].as_ref().unwrap();
            let id = o.actor.id;
            // The drawable's instance matrix lifts a jet on the ground, in any jet
            // state or on a carrier deck, to MinHeight plus its airfield's landing
            // deck offset above the terrain.
            let min_height =
                self.jet_data(index).map_or(0.0, |d| d.min_height) + self.carrier_deck_height(id);
            let on_deck = o.on_deck;
            let in_jet_state = o.ai.as_ref().and_then(|a| a.state()).is_some_and(|s| {
                (ai::jet::TAXI_FROM_HANGAR..=ai::jet::CIRCLING_DEAD_AIRFIELD).contains(&s)
            });
            let above = self.height_above_terrain(o);
            let above_terrain = above > 0.0;
            let lift = if in_jet_state || !above_terrain || !jet.allow_air_loco || on_deck {
                let ht = if above_terrain { above } else { 0.0 };
                if ht < min_height {
                    min_height - ht
                } else {
                    0.0
                }
            } else {
                0.0
            };
            self.objects[index].as_mut().unwrap().conditions.instance_z = lift;
            let moving = self.physics.get(&id).is_some_and(|(_, p)| {
                let v = p.snapshot().velocity;
                (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() > 0.0
            });
            self.objects[index].as_mut().unwrap().conditions.jet_exhaust =
                moving && jet.allow_air_loco;
        }
        self.jet_attack_locomotor(index);
        let id = self.objects[index].as_ref().unwrap().actor.id;
        if self.objects[index]
            .as_ref()
            .unwrap()
            .ai
            .as_ref()
            .is_some_and(|a| a.state() == Some(ai::AI_DEAD))
            && self.templates[self.objects[index].as_ref().unwrap().template].is_kind_of("INFANTRY")
            && let Some((_, physics)) = self.physics.get_mut(&id)
        {
            let v = physics.snapshot().velocity;
            let speed = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            physics.scrub_velocity_2d(speed * 0.8);
        }
        // doLocomotor's chooseGoodLocomotorFromCurrentSet, made before the state
        // machine reads the speed.
        self.choose_good_locomotor(index);
        // getMaxSpeedForCondition with the current damage state.
        let max_speed = self
            .locomotors
            .get(&id)
            .map(|l| l.max_speed(self.movement_damaged(id)));
        let mut module = self.objects[index].as_mut().unwrap().ai.take().unwrap();
        if let (Some(speed), Some(motion)) = (max_speed, module.motion_mut()) {
            motion.set_max_speed(speed);
        }
        let mut rng = self.random.logic.clone();
        let mut effects = ai::Effects::default();
        let (sleep, outcome) = self.with_motion(index, true, |world, ctx| {
            module.update(
                &View(world),
                id,
                &mut rng,
                locomotor_sleep,
                &mut effects,
                ctx,
            )
        });
        self.random.logic = rng;
        let o = self.objects[index].as_mut().unwrap();
        o.actor.target = module.victim();
        o.ai = Some(module);
        self.apply_supply_effects(&mut effects);
        self.apply_contain_effects(id, &effects);
        for &slot in &effects.reset_max_shots {
            self.objects[index].as_mut().unwrap().max_shots[slot] = None;
        }
        if effects.count_changed {
            self.object_count_changed = self.tick;
        }
        for note in effects.boundaries {
            self.boundary(id, note);
        }
        if let Some(on) = effects.ignoring_stealth {
            let on = on && self.continue_attack_range(self.objects[index].as_ref().unwrap()) > 0.0;
            self.objects[index].as_mut().unwrap().ignoring_stealth = on;
        }
        if let Some(target) = effects.fired {
            self.fire(index, target, emit);
            if self.objects[index].is_some() {
                self.continue_attack(index, target);
            }
        }
        if let Some(position) = effects.fired_position {
            self.fire_at_position(index, position, emit);
            if let Some(o) = self.objects[index].as_mut() {
                o.ignoring_stealth = false;
            }
        }
        for call in effects.weapon_calls {
            self.weapon_call(index, call);
        }
        if effects.clear_leech {
            self.objects[index].as_mut().unwrap().leech = [false; 3];
        }
        // Both body and turret fire inside AIUpdate before doLocomotor.
        self.apply_motion(index, outcome);
        let sleep = match effects.loco {
            Some((command, _)) => {
                let moved = matches!(command, LocoCommand::Move { .. });
                let blocked = self.run_locomotor(id, command);
                if moved
                    && let Some(m) = self.objects[index]
                        .as_mut()
                        .unwrap()
                        .ai
                        .as_mut()
                        .and_then(|a| a.motion_mut())
                {
                    m.after_move(blocked);
                }
                sleep
            }
            None => sleep.min(self.maintain_locomotor(id)),
        };
        let dead = self.objects[index]
            .as_ref()
            .unwrap()
            .ai
            .as_ref()
            .is_some_and(|a| a.state() == Some(ai::AI_DEAD));
        if !dead
            || self
                .locomotors
                .get(&id)
                .is_some_and(|l| l.definition().works_when_dead)
        {
            self.update_airborne_target(index);
        }
        sleep
    }
    /// doLocomotor's last step: an object higher above the terrain than its
    /// locomotor's AirborneTargetingHeight is an AIRBORNE_TARGET.
    pub(super) fn update_airborne_target(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let Some(l) = self.locomotors.get(&o.actor.id) else {
            return;
        };
        let airborne = self.height_above_terrain(o) > l.definition().airborne_targeting_height;
        self.objects[index].as_mut().unwrap().airborne_target = airborne;
    }
    /// SmartBombTargetHomingUpdate::update: while significantly above the terrain, x/y
    /// move to `target * (1 - c) + position * c` with c clamped to 0..1; z is kept.
    fn update_smart_bomb(&mut self, index: usize, course_correction: f32) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let Some(target) = o.homing_target else {
            return SLEEP_NONE;
        };
        if !self.significantly_above_terrain(o) {
            return SLEEP_NONE;
        }
        let status = course_correction.clamp(0.0, 1.0);
        let goal = 1.0 - status;
        let p = o.position;
        let id = o.actor.id;
        let pos = [
            target[0] * goal + p[0] * status,
            target[1] * goal + p[1] * status,
            p[2],
        ];
        let _ = self.set_position(id, pos);
        SLEEP_NONE
    }
    /// WanderAIUpdate::update: an idle object moves 5..50 along each axis (x drawn
    /// first), as an AI command, before the base AI update.
    fn wander(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        if !o.ai.as_ref().is_some_and(|ai| ai.is_idle()) {
            return;
        }
        let (id, mut dest) = (o.actor.id, o.position);
        dest[0] += self.random.logic.int(5, 50) as f32;
        dest[1] += self.random.logic.int(5, 50) as f32;
        self.command(id, CommandSource::Ai, |ai, world, rng, effects, _, ctx| {
            ai.move_to_position(
                world,
                id,
                rng,
                effects,
                ctx,
                dest,
                true,
                false,
                CommandSource::Ai,
            )
        });
    }
    /// InGameUI's idle worker list: living dozers in their primary idle state.
    pub fn idle_workers(&self, player: u32) -> impl Iterator<Item = &Object> {
        self.objects().filter(move |o| {
            o.actor.player == player
                && o.actor.health > 0.0
                && self.templates[o.template].is_kind_of("DOZER")
                && o.ai
                    .as_ref()
                    .is_some_and(|a| a.state() == Some(ai::AI_IDLE))
                && self.construction.as_ref().is_none_or(|c| {
                    !c.report
                        .tasks
                        .get(&o.actor.id)
                        .is_some_and(|t| t.target != 0)
                })
        })
    }
    fn update_dozer_idle(&mut self, index: usize, bored: f32, bored_range: f32) {
        let o = self.objects[index].as_mut().unwrap();
        if o.actor.health <= 0.0 {
            return;
        }
        let since = o.dozer_idle_since.as_mut().unwrap();
        if o.ai
            .as_ref()
            .is_some_and(|a| a.state() != Some(ai::AI_IDLE))
        {
            *since = self.tick;
        }
        if (self.tick - *since) as f32 > bored
            && self.construction.as_ref().is_none_or(|c| {
                !c.report
                    .tasks
                    .get(&o.actor.id)
                    .is_some_and(|t| t.target != 0)
            })
        {
            *since = self.tick;
            let id = o.actor.id;
            if let Some(target) = self.find_object_to_repair(id, bored_range) {
                self.repair_object(id, target, CommandSource::Ai);
            } else {
                // findMine, then aiAttackObject(mine, 1, CMD_FROM_DOZER).
                self.set_mine_clearing_detail(index, true);
                if let Some(mine) = self.find_mine(id, bored_range) {
                    self.attack_object_from(id, mine, false, CommandSource::Dozer);
                    self.set_max_shots_for_group(&[id], 1);
                }
            }
        }
    }
    /// Object::onDie dispatches in behavior order with the damage's death type.
    fn on_die(
        &mut self,
        index: usize,
        killer: Option<u32>,
        death: &str,
        actual: f32,
        clipped: f32,
        maximum: f32,
    ) {
        let level = ["REGULAR", "VETERAN", "ELITE", "HEROIC"]
            [usize::from(self.objects[index].as_ref().unwrap().level)];
        let modules = self.objects[index].as_ref().unwrap().modules.clone();
        let id = self.objects[index].as_ref().unwrap().actor.id;
        // Object::onDie: a booby trap on the dying object goes off.
        self.check_and_detonate_booby_trap(id, None);
        // handlePartitionCellMaintenance; the dead object stops looking.
        self.handle_shroud(id);
        self.cancel_all_production(id);
        self.spawn_member_died(index);
        // BattleBusSlowDeathBehavior::onDie: a real death ends the first death.
        self.objects[index].as_mut().unwrap().bus = None;
        let mut handled = false;
        let mut slow_started = false;
        for (slot, module) in modules.into_iter().enumerate() {
            let status = self.death_status(id);
            match module {
                ModuleData::OneShotSpawn { .. } => self.orphan_one_shot_spawns(index),
                ModuleData::ParkingPlace { .. }
                | ModuleData::AiUpdate {
                    flight_deck: true, ..
                } => self.kill_all_parked_units(id),
                ModuleData::LeafletDrop { .. } => self.leaflet_disable_attack(index),
                ModuleData::NeutronBlast { data, .. } => self.neutron_blast(index, &data),
                ModuleData::HelixPortable { .. } => {
                    if let Some(rider) = self.objects[index].as_mut().unwrap().portable_rider.take()
                    {
                        self.kill_object(rider);
                    }
                }
                ModuleData::Spawner { .. } => self.spawner_died(index),
                ModuleData::BunkerBuster {
                    upgrade,
                    shockwave,
                    occupant_weapon,
                    detonation_fx,
                    ..
                } => self.bust_the_bunker(id, upgrade, shockwave, occupant_weapon, detonation_fx),
                ModuleData::TechBuilding { .. } => self.tech_building_died(index),
                ModuleData::Bridge { .. } | ModuleData::BridgeTower { .. } => {
                    self.landmark_on_die(index)
                }
                ModuleData::PropagandaTower { .. } => self.remove_all_influence(index),
                ModuleData::GenerateMinefield { data, .. } => self.minefield_on_die(index, &data),
                // MinefieldBehavior::onDie.
                ModuleData::Minefield { .. } => {
                    self.queue_destroy(id);
                    handled = true;
                }
                ModuleData::DestroyDie { mux, .. } if mux.applicable(death, level, &status) => {
                    self.queue_destroy(id);
                    handled = true;
                }
                ModuleData::FxListDie {
                    mux,
                    starts_active,
                    trigger,
                    fx,
                    orient,
                    ..
                } if mux.applicable(death, level, &status)
                    && !fx.is_empty()
                    && self.death_weapon_active(index, starts_active, &trigger) =>
                {
                    self.death_fx(id, &fx, orient);
                }
                ModuleData::CrateDie { mux, crates, .. }
                    if mux.applicable(death, level, &status) =>
                {
                    self.crate_die(index, killer, &crates);
                }
                ModuleData::FireWeaponWhenDead {
                    mux,
                    weapon,
                    starts_active,
                    trigger,
                    ..
                } if mux.applicable(death, level, &status)
                    && self.death_weapon_active(index, starts_active, &trigger)
                    // Never until built: a cancelled or killed site doesn't go off.
                    && !self.under_construction(id) =>
                {
                    let position = self.objects[index].as_ref().unwrap().position;
                    self.fire_temp_weapon(&weapon, id, position);
                }
                ModuleData::CreateObjectDie {
                    mux,
                    ocl,
                    transfer_health,
                    ..
                } if mux.applicable(death, level, &status) => {
                    let created = self.create_ocl(&ocl, id);
                    if transfer_health && let Some(new) = created {
                        self.transfer_previous_health(index, new, clipped);
                    }
                }
                // RebuildHoleBehavior::onDie: the worker and the hole go.
                ModuleData::RebuildHole { .. } => {
                    let worker = self.objects[index].as_ref().unwrap().hole.as_ref();
                    if let Some(worker) = worker.map(|h| h.worker).filter(|&w| w != 0) {
                        self.queue_destroy(worker);
                    }
                    self.queue_destroy(id);
                    handled = true;
                }
                ModuleData::RebuildHoleExpose {
                    mux,
                    hole,
                    max_health,
                    ..
                } if mux.applicable(death, level, &status) => {
                    self.expose_rebuild_hole(index, &hole, max_health);
                }
                ModuleData::UpgradeDie { mux, upgrade, .. }
                    if mux.applicable(death, level, &status) =>
                {
                    let producer = self.objects[index].as_ref().unwrap().producer;
                    if let Some(p) = self.index(producer)
                        && self.objects[p]
                            .as_ref()
                            .unwrap()
                            .object_upgrades
                            .contains(&upgrade)
                    {
                        self.remove_object_upgrades(p, &[upgrade]);
                    }
                }
                ModuleData::EjectPilot {
                    mux, air, ground, ..
                } if mux.applicable(death, level, &status) => {
                    // isSignificantlyAboveTerrain.
                    let o = self.objects[index].as_ref().unwrap();
                    let p = o.position;
                    let gravity = self.retained.physics_defs[o.template]
                        .as_ref()
                        .map_or(-1.0, |d| d.gravity);
                    let airborne = self.height_above_terrain(o) > -9.0 * gravity;
                    if let Some(list) = if airborne { air } else { ground } {
                        self.create_ocl(&list, id);
                        // EjectPilotDie: VoiceEject (the owner hears it) and SoundEject.
                        let player = self.object(id).map(|o| o.actor.player);
                        self.sound(id, SoundSource::PerUnit("VoiceEject"), Some(p), player);
                        self.sound(id, SoundSource::PerUnit("SoundEject"), Some(p), None);
                    }
                }
                ModuleData::DamDie { mux, .. } if mux.applicable(death, level, &status) => {
                    self.dam_die();
                }
                ModuleData::CrushDie {
                    mux,
                    sounds,
                    percents,
                    ..
                } if mux.applicable(death, level, &status) && self.dying_from_crush => {
                    self.crush_die(index, killer, sounds, percents);
                }
                ModuleData::PowerCompletionDie { mux, power, .. }
                    if mux.applicable(death, level, &status) =>
                {
                    // ScriptEngine::notifyOfCompletedSpecialPower (by the owner).
                    let o = self.objects[index].as_ref().unwrap();
                    if let Some(creator) = o.power_creator.flatten() {
                        self.powers_completed.push((o.actor.player, power, creator));
                    }
                }
                ModuleData::Parachute {
                    free_fall_damage_percent,
                    damage_percent,
                    burned_death,
                    mux,
                    ..
                } => {
                    self.parachute_on_die(index, killer, free_fall_damage_percent);
                    if mux.applicable(death, level, &status) {
                        self.damage_contained(index, damage_percent, burned_death);
                        for rider in self.riders(id) {
                            self.remove_from_contain(id, rider, false);
                        }
                    }
                }
                ModuleData::Transport { data, .. }
                    if data.mux.applicable(death, level, &status) =>
                {
                    self.contain_on_die(index);
                }
                ModuleData::InstantDeath {
                    mux,
                    fx,
                    ocl,
                    weapons,
                    ..
                } if mux.applicable(death, level, &status) => {
                    // Another InstantDeathBehavior already handled an AI object.
                    let had_ai = self.missile(id).is_some()
                        || self.objects[index].as_ref().unwrap().ai.is_some();
                    if had_ai && self.ai_dead_for_instant_death(index) {
                        continue;
                    }
                    if !fx.is_empty() {
                        let pick = self.random.logic.int(0, fx.len() as i32 - 1) as usize;
                        self.death_fx(id, &fx[pick], true);
                    }
                    if !ocl.is_empty() {
                        let pick = self.random.logic.int(0, ocl.len() as i32 - 1) as usize;
                        self.create_ocl(&ocl[pick], id);
                    }
                    if weapons > 0 {
                        self.random.logic.int(0, weapons as i32 - 1);
                        self.boundary(id, "death: instant-death weapons not ported");
                    }
                    self.queue_destroy(id);
                    handled = true;
                }
                ModuleData::StructureCollapse { data, .. }
                    if data.mux.applicable(death, level, &status) =>
                {
                    self.begin_structure_death(index, slot, killer);
                    handled = true;
                }
                ModuleData::StructureTopple { data, .. }
                    if data.mux.applicable(death, level, &status) =>
                {
                    self.begin_structure_death(index, slot, killer);
                    handled = true;
                }
                // JetSlowDeathBehavior::onDie: a jet not significantly above the
                // ground, or on a carrier deck, blows up at once, applicable or not.
                ModuleData::SlowDeath { data, .. }
                    if data.jet.is_some()
                        && (!self.significantly_above_terrain(
                            self.objects[index].as_ref().unwrap(),
                        ) || self.objects[index].as_ref().unwrap().on_deck) =>
                {
                    self.objects[index].as_mut().unwrap().on_deck = false;
                    let jet = data.jet.as_ref().unwrap();
                    if let Some(fx) = &jet.fx[0] {
                        self.death_fx(id, fx, true);
                    }
                    if let Some(ocl) = &jet.ocl_on_ground {
                        self.create_ocl(ocl, id);
                    }
                    self.queue_destroy(id);
                    handled = true;
                }
                ModuleData::SlowDeath { data, .. }
                    if !slow_started && data.mux.applicable(death, level, &status) =>
                {
                    self.begin_slow_death(index, death, actual, clipped, maximum);
                    slow_started = true;
                    handled = true;
                }
                _ => {}
            }
        }
        // Without a destroying die module the original keeps the dead object.
        let stubbed = self.objects[index].as_ref().unwrap().modules.iter().any(
            |m| matches!(m, ModuleData::Stub { name, .. } if name.contains("Die") || name.contains("Death")),
        );
        if !handled && stubbed {
            self.boundary(id, "death: an unported die module may handle this death");
        }
        // A lost reconstruction sends its attackers back to the hole.
        self.reconstruction_died(id);
        // The end of onDie: Team::notifyTeamOfObjectDeath.
        if let Some(team) = self.objects[index].as_ref().and_then(|o| o.team_instance) {
            self.team_unit_died(team);
        }
    }
    /// CrushDie::onDie with crushLocationCheck: the crush point (center, front or back
    /// at half the major radius along the victim's heading) nearest the crusher, among
    /// the uncrushed ones; a crushed end makes the other a total crush.
    fn crush_die(
        &mut self,
        index: usize,
        killer: Option<u32>,
        sounds: [bool; 3],
        percents: [i32; 3],
    ) {
        const TOTAL: usize = 0;
        const BACK: usize = 1;
        const FRONT: usize = 2;
        let o = self.objects[index].as_ref().unwrap();
        let (id, template, (front, back)) = (
            o.actor.id,
            o.template,
            (o.conditions.front_crushed, o.conditions.back_crushed),
        );
        let crush = match killer.and_then(|k| self.object(k)).map(|k| k.position) {
            None => Some(TOTAL),
            Some(pos) => {
                let at = o.position;
                let dir = self.heading(id);
                let offset = self.retained.geometries[template].major * 0.5;
                let dist = |sign: f32| {
                    let dx = at[0] + sign * dir[0] * offset - pos[0];
                    let dy = at[1] + sign * dir[1] * offset - pos[1];
                    dx * dx + dy * dy
                };
                let (mut best, mut crush) = (99999.0, None);
                if !front && !back {
                    (best, crush) = (dist(0.0), Some(TOTAL));
                }
                if !front && dist(1.0) < best {
                    (best, crush) = (dist(1.0), Some(if back { TOTAL } else { FRONT }));
                }
                if !back && dist(-1.0) < best {
                    crush = Some(if front { TOTAL } else { BACK });
                }
                crush
            }
        };
        let Some(crush) = crush else { return };
        if sounds[crush] && self.random.logic.int(0, 99) < percents[crush] {
            let field = ["TotalCrushSound", "BackEndCrushSound", "FrontEndCrushSound"][crush];
            self.sound(id, SoundSource::module("CrushDie", field), None, None);
        }
        let c = &mut self.objects[index].as_mut().unwrap().conditions;
        c.front_crushed = crush == TOTAL || crush == FRONT;
        c.back_crushed = crush == TOTAL || crush == BACK;
    }
    /// `TechBuildingBehavior::update`: while a playable side owns it, its PulseFX
    /// plays every PulseFXRate frames; otherwise it sleeps until a capture wakes it.
    fn update_tech_building(&mut self, index: usize, fx: Option<String>, rate: u32) -> u32 {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        let captured = self.model_flags(id).contains(&"CAPTURED");
        match fx {
            Some(fx) if rate > 0 && captured => {
                self.death_fx(id, &fx, true);
                rate
            }
            _ => SLEEP_FOREVER,
        }
    }
    /// `TechBuildingBehavior::onCapture`: setWakeFrame(UPDATE_SLEEP_NONE).
    fn wake_tech_building(&mut self, index: usize) {
        let slots: Vec<usize> = self.objects[index]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .enumerate()
            .filter(|(_, m)| matches!(m, ModuleData::TechBuilding { .. }))
            .map(|(slot, _)| slot)
            .collect();
        for slot in slots {
            self.wake_module(index, slot);
        }
    }
    /// TechBuildingBehavior::onDie: setTeam(the neutral player's default team), so no
    /// player keeps a bonus from the dead building.
    fn tech_building_died(&mut self, index: usize) {
        let team = self
            .players
            .as_ref()
            .and_then(|r| r.player(MAP_PLAYER_BASE).map(|p| p.default_team));
        let teams = self.teams.is_some();
        let o = self.objects[index].as_mut().unwrap();
        let old = o.actor.player;
        o.actor.player = MAP_PLAYER_BASE;
        o.team = team;
        o.set_team_instance(
            team.filter(|_| teams).map(|t| t as u32),
            &mut self.team_joins,
        );
        if old != MAP_PLAYER_BASE {
            let id = o.actor.id;
            // Object::onCapture: the new owner's score keeper.
            self.score_captured(id, MAP_PLAYER_BASE);
        }
    }
    /// InstantDeathBehavior::onDie's `isAiInDeadState` test, then `markAsDead`.
    fn ai_dead_for_instant_death(&mut self, index: usize) -> bool {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        if self.missile(id).is_some() {
            return self.missile_mark_dead(id);
        }
        let o = self.objects[index].as_mut().unwrap();
        let ai = o.ai.as_mut().unwrap();
        if ai.is_dead() {
            return true;
        }
        ai.mark_as_dead();
        if let Some(handle) = self.ai_handle(index) {
            self.scheduler.wake_ai(handle, self.tick);
        }
        false
    }
    /// `CreateCrateDie::onDie`: no crate for killing an ally; each named template
    /// draws its creation chance first, then runs its veterancy and killer tests.
    fn crate_die(&mut self, index: usize, killer: Option<u32>, crates: &[death::Crate]) {
        let me = self.objects[index].as_ref().unwrap();
        let (player, level) = (me.actor.player, me.level);
        let killer = killer
            .and_then(|k| self.object(k))
            .map(|k| (k.actor.player, k.template));
        // getRelationship(me) == ALLIES: no crate for killing an ally.
        if killer.is_some_and(|(p, _)| self.player_allies(p, player)) {
            return;
        }
        let killer_player = killer.map(|(p, _)| p);
        for template in crates {
            if self.random.logic.real(0.0, 1.0) >= template.chance {
                continue;
            }
            if template.veterancy.is_some_and(|v| v != level) {
                continue;
            }
            if !template.killed_by.is_empty()
                && !killer.is_some_and(|(_, t)| {
                    template
                        .killed_by
                        .iter()
                        .all(|kind| self.templates[t].is_kind_of(kind))
                })
            {
                continue;
            }
            if let Some(science) = &template.killer_science
                && !killer_player.is_some_and(|p| self.has_science(p, science))
            {
                continue;
            }
            if let Some(crate_id) = self.create_crate(index, template)
                && template.owned_by_maker
            {
                self.set_object_team(crate_id, player);
            }
            // The killer AI's notifyCrate is never acted on: checkForCrateToPickup
            // clears m_crateCreated before looking it up.
        }
    }
    /// `CreateCrateDie::createCrate`: one CrateObject by its contiguous chances, within
    /// 5 of the dead object ignoring its friends' units, else within 125, facing a
    /// random way. Neutral unless OwnedByMaker.
    fn create_crate(&mut self, index: usize, data: &death::Crate) -> Option<u32> {
        let o = self.objects[index].as_ref().unwrap();
        let (me, center, layer) = (o.actor.id, o.position, Self::object_layer(o));
        let pick = self.random.logic.real(0.0, 1.0);
        let mut total = 0.0;
        let name = data.objects.iter().find_map(|(name, chance)| {
            total += chance;
            (total > pick).then_some(name.clone())
        })?;
        self.templates.iter().position(|t| t.name == name)?;
        let mut options = crate::supply::FindOptions {
            min_radius: 0.0,
            max_radius: 5.0,
            ignore: 0,
            source_to_path: 0,
            max_z_delta: 1e10,
            ally_units_of: me,
            clear_cells_only: false,
        };
        let finder = self.pathfinder.as_ref()?;
        // On a bridge the crate appears right where the victim died.
        let spot = if layer != crate::route::LAYER_GROUND {
            center
        } else {
            let mut rng = self.random.logic.clone();
            let mut spot = self.find_position_around(center, &options, &mut rng, finder);
            if spot.is_none() {
                options.max_radius = 125.0;
                options.ally_units_of = 0;
                spot = self.find_position_around(center, &options, &mut rng, finder);
            }
            self.random.logic = rng;
            spot?
        };
        let angle = self.random.logic.real(0.0, 2.0 * std::f32::consts::PI);
        let id = self.new_payload_object(&name, MAP_PLAYER_BASE, spot, angle)?;
        if let Some(i) = self.index(id) {
            self.objects[i].as_mut().unwrap().decal_mark = Some(DecalMark::Crate);
            self.set_object_layer(i, layer);
        }
        Some(id)
    }
    fn begin_slow_death(
        &mut self,
        index: usize,
        death: &str,
        actual: f32,
        clipped: f32,
        maximum: f32,
    ) {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        let o = self.objects[index].as_ref().unwrap();
        let status = self.death_status(id);
        let level = ["REGULAR", "VETERAN", "ELITE", "HEROIC"][usize::from(o.level)];
        let candidates: Vec<_> = o
            .modules
            .iter()
            .enumerate()
            .filter_map(|(slot, m)| {
                if let ModuleData::SlowDeath { data, .. } = m
                    && data.mux.applicable(death, level, &status)
                {
                    Some((slot, data.clone(), data.weight(actual, clipped, maximum)))
                } else {
                    None
                }
            })
            .collect();
        let o = self.objects[index].as_mut().unwrap();
        if let Some(ai) = &mut o.ai {
            ai.mark_as_dead();
        }
        if let Some(handle) = self.ai_handle(index) {
            self.scheduler.wake_ai(handle, self.tick);
        }
        for selection in self.selections.values_mut() {
            selection.retain(|&o| o != id);
        }
        let total = candidates.iter().map(|(_, _, weight)| weight).sum();
        let mut roll = self.random.logic.int(1, total);
        for (slot, data, weight) in candidates {
            roll -= weight;
            if roll > 0 {
                continue;
            }
            let hulk = self.hulk_lifetime.is_some()
                && self.templates[self.objects[index].as_ref().unwrap().template]
                    .is_kind_of("HULK");
            let mut state = data.begin(self.tick, &mut self.random.logic, hulk);
            if let Some(fling) = data.fling {
                state.wake_delay = SLEEP_NONE;
                state.flung = self.fling_corpse(index, fling);
            }
            let handle = self.objects[index]
                .as_ref()
                .unwrap()
                .handles
                .iter()
                .copied()
                .find(|&h| self.module_refs[h].slot == slot)
                .unwrap();
            self.scheduler
                .set_wake_delay(handle, self.tick, state.wake_delay.max(SLEEP_NONE));
            self.objects[index].as_mut().unwrap().death = Some((slot, state));
            self.slow_death_phase(id, &data, 0);
            if let Some(heli) = &data.heli {
                self.begin_heli_death(index, heli);
            }
            if let Some(jet) = &data.jet {
                self.begin_jet_death(index, jet);
            }
            return;
        }
    }
    /// `SlowDeathBehavior::beginSlowDeath`'s fling: a corpse with physics is lifted to
    /// at least 1 above the ground and thrown by a random force, falling, bouncing and
    /// with less ground friction, turned to the throw. Returns FLUNG_INTO_AIR.
    fn fling_corpse(&mut self, index: usize, fling: [f32; 4]) -> bool {
        const MIN_ALTITUDE: f32 = 1.0;
        let o = self.objects[index].as_ref().unwrap();
        // "Just in case this is a stingersoldier or other HELD object, lets set them
        // free so they will fly": SlavedUpdate::onSlaverDie.
        if o.held
            && o.modules
                .iter()
                .any(|m| matches!(m, ModuleData::Slaved { .. }))
        {
            self.stop_slaved_effects(index);
        }
        let o = self.objects[index].as_ref().unwrap();
        let (id, mut position) = (o.actor.id, o.position);
        if !self.physics.contains_key(&id) {
            return false;
        }
        if position[2] - self.ground_height(position[0], position[1]) < MIN_ALTITUDE {
            position[2] += MIN_ALTITUDE;
            self.set_position(id, position)
                .expect("bounded flung corpse");
        }
        let [force, variance, pitch, pitch_variance] = fling;
        let force = self.random_force(force, force + variance, pitch, pitch + pitch_variance);
        let physics = &mut self.physics.get_mut(&id).unwrap().1;
        physics.set_allow_to_fall(true);
        self.physics_force(id, force);
        let physics = &mut self.physics.get_mut(&id).unwrap().1;
        // setExtraBounciness(-1) is never read; -3 * SECONDS_PER_LOGICFRAME_REAL.
        physics.set_extra_friction(-3.0 / 30.0);
        physics.set_allow_bounce(true);
        self.set_angles(
            id,
            rgenerals_compat::numeric::atan2(force[1], force[0]),
            0.0,
            0.0,
        );
        true
    }
    /// `HelicopterSlowDeathBehavior::beginSlowDeath` after the base class: the blade
    /// fly-off draw, the spiral start and the locomotor's lowered lift and braking.
    fn begin_heli_death(&mut self, index: usize, heli: &death::HeliDeath) {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        // UnsignedInt m_bladeFlyOffFrame = GameLogicRandomValueReal(...).
        let blade = self
            .random
            .logic
            .real(heli.blade_delay[0], heli.blade_delay[1]) as u32;
        let angle = self
            .partition
            .as_ref()
            .and_then(|p| p.entry(id))
            .map_or(0.0, |e| e.angle);
        // The death loop (SoundDeathLoop) until the ground is hit.
        let source = SoundSource::module("HelicopterSlowDeathBehavior", "SoundDeathLoop");
        self.sound_loop(id, source, true);
        self.notices.push(Notice::HelicopterCrash { object: id });
        if let Some((_, state)) = &mut self.objects[index].as_mut().unwrap().death {
            state.heli = Some(death::HeliState {
                orbit: 1,
                forward_angle: angle,
                forward_speed: heli.spiral_forward_speed,
                self_spin: heli.min_self_spin,
                towards_max: true,
                last_spin_frame: 0,
                blade_fly_off: blade,
                hit_ground_frame: 0,
            });
        }
        if self.objects[index].as_ref().unwrap().ai.is_none() {
            return;
        }
        let gravity = self
            .physics
            .get(&id)
            .map_or(0.0, |(_, p)| p.definition().gravity);
        if let Some(locomotor) = self.locomotors.get_mut(&id) {
            locomotor.set_max_lift(-gravity * (1.0 - heli.fall_how_fast));
            locomotor.set_max_braking(heli.max_braking);
        }
    }
    /// `HelicopterSlowDeathBehavior::update` after the base class: spin and spiral
    /// until the ground is hit, then the final blow-up, rubble hull and destruction.
    /// Returns whether the copter is destroyed.
    fn update_heli_death(&mut self, index: usize, heli: &death::HeliDeath) -> bool {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        let level = o.level;
        let Some((_, state)) = &o.death else {
            return false;
        };
        let Some(mut h) = state.heli else {
            return false;
        };
        if h.hit_ground_frame == 0 {
            // xfrm.In_Place_Pre_Rotate_Z(selfSpin * orbitDirection).
            let angle = self
                .partition
                .as_ref()
                .and_then(|p| p.entry(id))
                .map_or(0.0, |e| e.angle);
            if self.partition.is_some() {
                self.set_orientation(id, angle + h.self_spin * h.orbit as f32)
                    .expect("bounded helicopter spin");
            }
            if heli.self_spin_update_delay != 0.0
                && now.wrapping_sub(h.last_spin_frame) as f32 > heli.self_spin_update_delay
            {
                if h.towards_max {
                    h.self_spin += heli.self_spin_update_amount / 30.0;
                    if h.self_spin > heli.max_self_spin {
                        h.self_spin = heli.max_self_spin;
                        h.towards_max = false;
                    }
                } else {
                    h.self_spin -= heli.self_spin_update_amount / 30.0;
                    if h.self_spin < heli.min_self_spin {
                        h.self_spin = heli.min_self_spin;
                        h.towards_max = true;
                    }
                }
                h.last_spin_frame = now;
            }
            let force = [
                rgenerals_compat::numeric::cos(h.forward_angle) * h.forward_speed,
                rgenerals_compat::numeric::sin(h.forward_angle) * h.forward_speed,
                0.0,
            ];
            self.physics_motive_force(id, force);
            h.forward_angle += heli.spiral_turn_rate * h.orbit as f32;
            h.forward_speed *= heli.spiral_damping;
            if h.blade_fly_off > 0 {
                h.blade_fly_off -= 1;
                if h.blade_fly_off == 0 {
                    // The blade bone's pristine position in the world
                    // (convertBonePosToWorldPos); the FX (doFXPos) and OCL start there.
                    let position = self.objects[index].as_ref().unwrap().position;
                    let at = match heli.blade_offset {
                        Some(offset) => {
                            let transform = self.object_transform(id).unwrap_or_else(|| {
                                let angle = self.object(id).map_or(0.0, |o| o.angle);
                                crate::matrix::Matrix::from_yaw(position, angle)
                            });
                            let v = transform.rotate_vector(offset);
                            let t = transform.translation();
                            std::array::from_fn(|k| t[k] + v[k])
                        }
                        None => position,
                    };
                    if let Some(fx) = &heli.fx[0] {
                        self.effects.push(Effect {
                            object: None,
                            fx: fx.clone(),
                            position: at,
                            angle: None,
                            player: None,
                            concealed_by: vec![],
                            radius: 0.0,
                        });
                    }
                    if let Some(ocl) = &heli.ocl_blade {
                        self.create_ocl_at(ocl, id, at, at, 0.0);
                    }
                    // EjectPilotDie::ejectPilot (its sounds are client side).
                    if let Some(ocl) = heli.ocl_eject_pilot.as_ref().filter(|_| level > 0) {
                        self.create_ocl(ocl, id);
                    }
                }
            }
        }
        let position = self.objects[index].as_ref().unwrap().position;
        let mut destroyed = false;
        if h.hit_ground_frame == 0 {
            // Until it hits, the copter takes the highest layer over it so it crashes
            // on bridges (getHighestLayerForDestination at z 99999).
            let (layer, ground) = match self.terrain.clone() {
                Some(t) => {
                    let layer =
                        t.highest_layer_for_destination([position[0], position[1], 99999.0]);
                    (layer, t.layer_height(position[0], position[1], layer))
                }
                None => (
                    crate::route::LAYER_GROUND,
                    self.ground_height(position[0], position[1]),
                ),
            };
            self.set_object_layer(index, layer);
            if position[2] <= ground + 1.0 || self.hit_a_tree(id) {
                h.hit_ground_frame = now;
                let source = SoundSource::module("HelicopterSlowDeathBehavior", "SoundDeathLoop");
                self.sound_loop(id, source, false);
                self.objects[index]
                    .as_mut()
                    .unwrap()
                    .conditions
                    .special_damaged = true;
                if let Some(fx) = &heli.fx[1] {
                    self.death_fx(id, fx, true);
                }
                if let Some(ocl) = &heli.ocl_hit_ground {
                    self.create_ocl(ocl, id);
                }
                if let Some((_, state)) = &mut self.objects[index].as_mut().unwrap().death {
                    state.held = true;
                }
            }
        }
        if h.hit_ground_frame != 0
            && now.wrapping_sub(h.hit_ground_frame) as f32 > heli.ground_to_final
        {
            if let Some(fx) = &heli.fx[2] {
                self.death_fx(id, fx, true);
            }
            if let Some(ocl) = &heli.ocl_final {
                self.create_ocl(ocl, id);
            }
            if let Some(rubble) = &heli.final_rubble {
                self.create_rubble(id, rubble);
            }
            destroyed = true;
        }
        if let Some((_, state)) = &mut self.objects[index].as_mut().unwrap().death {
            state.heli = Some(h);
        }
        destroyed
    }
    /// `JetSlowDeathBehavior::beginSlowDeath` after the base class: the initial OCL,
    /// the roll, and the locomotor's lift lowered below gravity with no turning.
    fn begin_jet_death(&mut self, index: usize, jet: &death::JetDeath) {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        if let Some((_, state)) = &mut self.objects[index].as_mut().unwrap().death {
            state.jet = Some(death::JetState {
                death_frame: self.tick,
                on_ground_frame: 0,
                roll_rate: jet.roll_rate,
            });
        }
        if let Some(fx) = &jet.fx[1] {
            self.death_fx(id, fx, true);
        }
        if let Some(ocl) = &jet.ocl_initial {
            self.create_ocl(ocl, id);
        }
        self.sound_loop(
            id,
            SoundSource::module("JetSlowDeathBehavior", "DeathLoopSound"),
            true,
        );
        if self.objects[index].as_ref().unwrap().ai.is_none() {
            return;
        }
        let gravity = self
            .physics
            .get(&id)
            .map_or(0.0, |(_, p)| p.definition().gravity);
        if let Some(locomotor) = self.locomotors.get_mut(&id) {
            locomotor.set_max_lift(-gravity * (1.0 - jet.fall_how_fast));
            locomotor.set_max_turn_rate(0.0);
        }
    }
    /// `JetSlowDeathBehavior::update` after the base class: roll (the rate scaled by
    /// RollRateDelta each frame) until the ground is hit, with the secondary OCL after
    /// its delay; on the ground pitch, then the final blow-up and destruction.
    /// Returns whether the jet is destroyed.
    fn update_jet_death(&mut self, index: usize, jet: &death::JetDeath) -> bool {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let (id, position) = (o.actor.id, o.position);
        let Some(mut j) = o.death.as_ref().and_then(|(_, s)| s.jet) else {
            return false;
        };
        if let Some((_, physics)) = self.physics.get_mut(&id) {
            physics.set_roll_rate(j.roll_rate);
        }
        j.roll_rate *= jet.roll_rate_delta;
        let mut destroyed = false;
        if j.on_ground_frame == 0 {
            // The falling jet takes the layer closest to its height; a fraction above
            // a bridge deck counts as on it.
            let layer = self
                .terrain
                .as_ref()
                .map_or(crate::route::LAYER_GROUND, |t| {
                    t.layer_for_destination(position)
                });
            self.set_object_layer(index, layer);
            let height = if layer == crate::route::LAYER_GROUND {
                position[2] - self.ground_height(position[0], position[1])
            } else {
                let deck =
                    self.terrain
                        .as_ref()
                        .unwrap()
                        .layer_height(position[0], position[1], layer);
                let h = position[2] - deck;
                if (0.0..=1.0).contains(&h) { 0.0 } else { h }
            };
            if height <= 0.0 || self.hit_a_tree(id) {
                self.sound_loop(
                    id,
                    SoundSource::module("JetSlowDeathBehavior", "DeathLoopSound"),
                    false,
                );
                if let Some(fx) = &jet.fx[3] {
                    self.death_fx(id, fx, true);
                }
                if let Some(ocl) = &jet.ocl_hit_ground {
                    self.create_ocl(ocl, id);
                }
                j.on_ground_frame = now;
                if let Some((_, physics)) = self.physics.get_mut(&id) {
                    physics.set_pitch_rate(jet.pitch_rate);
                }
            }
            if j.death_frame != 0 && now - j.death_frame >= jet.delay_secondary {
                if let Some(fx) = &jet.fx[2] {
                    self.death_fx(id, fx, true);
                }
                if let Some(ocl) = &jet.ocl_secondary {
                    self.create_ocl(ocl, id);
                }
                j.death_frame = 0;
            }
        } else if now - j.on_ground_frame >= jet.delay_final {
            if let Some(fx) = &jet.fx[4] {
                self.death_fx(id, fx, true);
            }
            if let Some(ocl) = &jet.ocl_final {
                self.create_ocl(ocl, id);
            }
            destroyed = true;
        }
        if let Some((_, state)) = &mut self.objects[index].as_mut().unwrap().death {
            state.jet = Some(j);
        }
        destroyed
    }
    /// The slow deaths' hitATree: the last object physics collided with is SHRUBBERY,
    /// so a falling aircraft that clipped a tree crashes at once.
    fn hit_a_tree(&self, id: u32) -> bool {
        self.object(id)
            .and_then(|o| o.last_collidee)
            .and_then(|tree| self.object(tree))
            .is_some_and(|tree| self.templates[tree.template].is_kind_of("SHRUBBERY"))
    }
    /// The final rubble object with the copter's transform and team.
    fn create_rubble(&mut self, id: u32, name: &str) {
        let o = self.object(id).unwrap();
        let (player, position) = (o.actor.player, o.position);
        let angle = self
            .partition
            .as_ref()
            .and_then(|p| p.entry(id))
            .map_or(0.0, |e| e.angle);
        if !self.templates.iter().any(|t| t.name == name) {
            self.boundary(id, "death: rubble template unavailable");
            return;
        }
        let setup = Setup {
            id: None,
            player,
            unit: name.into(),
            position,
            angle,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
            team: None,
        };
        let rubble = self.new_object(&setup).expect("validated rubble template");
        self.register_spawned(rubble)
            .expect("validated rubble registration");
    }
    /// `PhysicsBehavior::applyMotiveForce` from outside the physics update (wakes it).
    fn physics_motive_force(&mut self, id: u32, force: [f32; 3]) {
        let angle = self.partition.as_ref().unwrap().entry(id).unwrap().angle;
        let tick = self.tick;
        let Some((handle, physics)) = self.physics.get_mut(&id) else {
            return;
        };
        physics
            .apply_motive_force(
                force,
                [
                    rgenerals_compat::numeric::cos(angle),
                    rgenerals_compat::numeric::sin(angle),
                ],
                tick,
            )
            .expect("bounded helicopter force");
        self.scheduler.set_wake_delay(*handle, tick, SLEEP_NONE);
    }
    /// An `addAudioEvent` call for the object (`Notice::Sound`).
    pub(super) fn sound(
        &mut self,
        object: u32,
        source: SoundSource,
        at: Option<[f32; 3]>,
        player: Option<u32>,
    ) {
        self.sound_of(object, object, source, at, player);
    }
    /// An `addAudioEvent` call for `object` with a sound of `owner`'s template.
    pub(super) fn sound_of(
        &mut self,
        object: u32,
        owner: u32,
        source: SoundSource,
        at: Option<[f32; 3]>,
        player: Option<u32>,
    ) {
        let Some(template) = self.object(owner).map(|o| o.template) else {
            return;
        };
        self.notices.push(Notice::Sound {
            object,
            template,
            source,
            at,
            player,
            volume: None,
        });
    }
    /// A looping sound's `addAudioEvent` or `removeAudioEvent` (`Notice::Loop`).
    pub(super) fn sound_loop(&mut self, object: u32, source: SoundSource, on: bool) {
        let Some(template) = self.object(object).map(|o| o.template) else {
            return;
        };
        self.notices.push(Notice::Loop {
            object,
            template,
            source,
            on,
        });
    }
    /// The object's sound state for the client (`Sounding`).
    pub fn sounding(&self, id: u32) -> Option<Sounding> {
        let o = self.object(id)?;
        let Some(ai) = o.ai.as_ref() else {
            return Some(Sounding::default());
        };
        let motion = ai.motion();
        let moving = motion.is_some_and(|m| m.is_moving());
        let landing = ai.jet_landing();
        let helipad = self.templates[o.template].is_kind_of("PRODUCED_AT_HELIPAD");
        let ground = self.ground_height(o.position[0], o.position[1]);
        Some(Sounding {
            move_sounds: motion.map_or(0, |m| m.move_sounds()),
            moving,
            turret: ai.turret_sound(),
            engines: landing.filter(|_| !helipad).map(|_| {
                ai.jet_takeoff_or_landing()
                    || self.significantly_above_terrain(o)
                    || moving
                    || motion.is_some_and(|m| m.waiting_for_path())
            }),
            landing: landing
                .filter(|&l| l)
                .map(|_| o.position[2] - 0.25 <= ground),
        })
    }
    /// `FXList::doFXObj` (oriented) or `doFXPos` at the object.
    fn death_fx(&mut self, id: u32, fx: &str, orient: bool) {
        let Some(o) = self.object(id) else { return };
        let (position, player) = (o.position, o.actor.player);
        let angle = self
            .partition
            .as_ref()
            .and_then(|p| p.entry(id))
            .map(|e| e.angle);
        self.effects.push(Effect {
            object: orient.then_some(id),
            fx: fx.to_owned(),
            position,
            angle: angle.filter(|_| orient),
            player: orient.then_some(player),
            concealed_by: vec![],
            radius: 0.0,
        });
    }
    /// The weapon shots fired this frame.
    pub fn shots(&self) -> &[Shot] {
        &self.shots
    }
    /// The weapons fired by name this frame.
    pub fn temp_shots(&self) -> &[TempShot] {
        &self.temp_shots
    }
    /// The client feedback the logic started this frame.
    pub fn notices(&self) -> &[Notice] {
        &self.notices
    }
    /// The object's special power templates.
    pub fn special_powers_of(&self, id: u32) -> impl Iterator<Item = &str> {
        self.object(id)
            .into_iter()
            .flat_map(|o| o.special_powers.iter().map(|t| t.power.as_str()))
    }
    /// The FX lists the logic played this frame.
    pub fn effects(&self) -> &[Effect] {
        &self.effects
    }
    /// `SlowDeathBehavior::doPhaseStuff`: the FX choice, then the OCL choice and its
    /// creation.
    fn slow_death_phase(&mut self, id: u32, data: &death::SlowDeath, phase: usize) {
        let fx = &data.fx[phase];
        if !fx.is_empty() {
            let pick = self.random.logic.int(0, fx.len() as i32 - 1) as usize;
            self.death_fx(id, &fx[pick], true);
        }
        let lists = &data.ocl[phase];
        if !lists.is_empty() {
            let pick = self.random.logic.int(0, lists.len() as i32 - 1) as usize;
            self.create_ocl(&lists[pick], id);
        }
        let weapons = &data.weapons[phase];
        if !weapons.is_empty() {
            let pick = self.random.logic.int(0, weapons.len() as i32 - 1) as usize;
            if let Some(position) = self.object(id).map(|o| o.position) {
                self.fire_temp_weapon(&weapons[pick], id, position);
            }
        }
    }
    fn update_death(&mut self, index: usize, slot: usize) -> bool {
        // isAboveTerrain: over getLayerHeight, so a corpse lands on a bridge deck.
        let altitude = self.height_above_terrain(self.objects[index].as_ref().unwrap());
        let o = self.objects[index].as_mut().unwrap();
        let Some((active, state)) = &mut o.death else {
            return false;
        };
        if *active != slot {
            return false;
        }
        let ModuleData::SlowDeath { data, .. } = o.modules[slot].clone() else {
            unreachable!()
        };
        let (sink_frame, midpoint, destruction, midpoint_done) = (
            state.sink,
            state.midpoint,
            state.destruction,
            state.midpoint_done,
        );
        let mut position = o.position;
        let id = o.actor.id;
        // A flung corpse's timers wait until it first touches the ground.
        let (mut sink_frame, mut midpoint, mut destruction) = (sink_frame, midpoint, destruction);
        if state.flung && !state.bounced {
            state.sink += 1;
            state.midpoint += 1;
            state.destruction += 1;
            (sink_frame, midpoint, destruction) = (state.sink, state.midpoint, state.destruction);
            state.bounced = altitude <= 0.0;
        }
        let sink = self.tick >= sink_frame && data.sink_rate > 0.0;
        if sink {
            if let Some((_, state)) = &mut self.objects[index].as_mut().unwrap().death {
                state.held = true;
            }
            position[2] -= data.sink_rate;
            self.set_position(id, position)
                .expect("bounded sinking corpse");
        }
        if self.tick >= midpoint && !midpoint_done {
            self.slow_death_phase(id, &data, 1);
            if let Some((_, state)) = &mut self.objects[index].as_mut().unwrap().death {
                state.midpoint_done = true;
            }
        }
        let destroy = self.tick >= destruction;
        if destroy {
            self.slow_death_phase(id, &data, 2);
        }
        if let Some(heli) = &data.heli
            && !destroy
        {
            return self.update_heli_death(index, heli);
        }
        if let Some(jet) = &data.jet
            && !destroy
        {
            return self.update_jet_death(index, jet);
        }
        if !data.neutron.is_empty() {
            self.neutron_waves(index, &data.neutron, data.neutron_scorch);
        }
        destroy
    }
    /// AIEnterState's forced entry and AIExitState's door exit.
    fn apply_contain_effects(&mut self, id: u32, effects: &ai::Effects) {
        if effects.railed_evacuate {
            self.railed_evacuate(id);
        }
        if let Some(order) = effects.deck_order {
            self.deck_command(id, order);
        }
        if let Some((state, goal)) = effects.assault_order {
            self.assault_order(id, state, goal);
        }
        if let Some(waypoint) = effects.team_waypoint {
            self.set_team_waypoint(id, waypoint);
        }
        if let Some(target) = effects.team_target
            && let Some(instance) = self.object(id).and_then(|o| o.team_instance)
            && let Some(teams) = self.teams.as_mut()
        {
            teams.instances[instance as usize].common_target = target;
        }
        // AIEnterState::update: only when within the container's minor radius (a
        // box) or major radius (else) of its center.
        if let Some(container) = effects.force_contain
            && self
                .index(container)
                .and_then(|i| self.transport_data(i))
                .is_some()
            && let (Some(rider), Some(goal), Some(entry)) = (
                self.object(id),
                self.object(container),
                self.partition.as_ref().and_then(|p| p.entry(container)),
            )
            && {
                let radius = match entry.geometry.shape {
                    crate::partition::Shape::Box => entry.geometry.minor,
                    _ => entry.geometry.major,
                };
                let dx = rider.position[0] - goal.position[0];
                let dy = rider.position[1] - goal.position[1];
                dx * dx + dy * dy < radius * radius
            }
        {
            self.add_to_contain(container, id);
        }
        if let Some(container) = effects.exit_via_door {
            self.exit_via_door(container, id);
        }
        if effects.remove_all_contained {
            for rider in self.riders(id) {
                self.remove_from_contain(id, rider, false);
            }
        }
        if effects.team_active
            && let Some(instance) = self.object(id).and_then(|o| o.team_instance)
            && self.teams.is_some()
        {
            self.activate_instance(instance);
        }
        if let Some(nemesis) = effects.tunnel_nemesis
            && let Some(player) = self.object(id).map(|o| o.actor.player)
        {
            match nemesis {
                Some(n) => self.tunnel_nemesis.insert(player, n),
                None => self.tunnel_nemesis.remove(&player),
            };
        }
        if let Some(tunnel) = effects.exit_in_a_hurry {
            self.exit_in_a_hurry(tunnel, id);
        }
        if let Some(source) = effects.evacuate {
            self.order_passengers_out(id, source);
        }
        self.apply_jet_effects(id, effects);
        self.apply_rappel_effects(id, effects);
    }
    fn order_passengers_out(&mut self, container: u32, source: CommandSource) {
        for rider in self.riders(container) {
            self.command(rider, source, |ai, view, rng, effects, _, ctx| {
                ai.exit_object(view, rider, rng, effects, ctx, container, source)
            });
        }
    }
    /// The jet states' world changes, in the order the states make them.
    fn apply_jet_effects(&mut self, id: u32, effects: &ai::Effects) {
        for source in &effects.sounds {
            self.sound(id, source.clone(), None, None);
        }
        let Some(index) = self.index(id) else { return };
        if effects.reload_countermeasures {
            self.reload_countermeasures(index);
        }
        if effects.out_of_ammo_damage {
            let rate = self
                .jet_data(index)
                .map_or(0.0, |d| d.out_of_ammo_damage_per_second);
            if rate > 0.0 {
                let max = self.objects[index].as_ref().unwrap().max_health;
                let amount = rate * (1.0 / 30.0) * max;
                self.damage_from(
                    id,
                    0,
                    amount,
                    crate::damage_types::DamageType::Unresistable,
                    "NORMAL",
                );
            }
        }
        if effects.rehome {
            self.jet_rehome(id);
        }
        let Some(index) = self.index(id) else { return };
        if let Some(on) = effects.jet_afterburner {
            self.objects[index]
                .as_mut()
                .unwrap()
                .conditions
                .jet_afterburner = on;
            // friend_enableAfterburners: the Afterburner loop.
            self.sound_loop(id, SoundSource::PerUnit("Afterburner"), on);
        }
        if let Some(set) = effects.locomotor_set {
            self.choose_set(index, set)
                .expect("validated locomotor set");
        }
        if let Some(allow) = effects.jet_air_loco {
            if let Some(j) = &mut self.objects[index].as_mut().unwrap().jet {
                j.allow_air_loco = allow;
            }
            self.choose_locomotor_set(index, !allow)
                .expect("validated locomotor set");
        }
        if let Some(held) = effects.held {
            self.objects[index].as_mut().unwrap().held = held;
        }
        if let Some(height) = effects.preferred_height
            && let Some(loco) = self.locomotors.get_mut(&id)
        {
            loco.set_preferred_height(height);
        }
        if let Some(lift) = effects.loco_max_lift
            && let Some(loco) = self.locomotors.get_mut(&id)
        {
            loco.set_max_lift(lift);
        }
        if let Some(speed) = effects.loco_max_speed
            && let Some(loco) = self.locomotors.get_mut(&id)
        {
            loco.set_max_speed(speed);
        }
        let producer = self.objects[index].as_ref().unwrap().producer;
        if self.parking_airfield(producer).is_some() {
            if let Some(landing) = effects.reserve_runway {
                self.reserve_runway(producer, id, landing);
            }
            if effects.transfer_runway {
                self.transfer_runway(producer, id);
            }
            if effects.release_space {
                self.release_space(producer, id);
            }
            if effects.release_runway {
                self.release_runway(producer, id);
            }
            if effects.deck_promote {
                self.deck_promote(producer, id);
            }
        }
        if effects.return_to_base_now
            && let Some(j) = self.objects[index].as_mut().unwrap().jet.as_mut()
        {
            j.return_to_base = self.tick;
        }
        if effects.release_temporary_lock {
            self.release_weapon_lock(index, false);
        }
        if effects.clear_reassign {
            self.objects[index].as_mut().unwrap().reassign_parking = false;
        }
        if let Some(on) = effects.ultra_accurate
            && let Some(loco) = self.locomotors.get_mut(&id)
        {
            loco.set_ultra_accurate(on);
        }
        for &(airfield, add) in &effects.healees {
            self.set_healee(airfield, id, add);
        }
        if let Some(at) = effects.park_at {
            if let Some((_, physics)) = self.physics.get_mut(&id) {
                physics.scrub_velocity_2d(0.0);
            }
            self.set_position(id, at).expect("bounded parking position");
        }
        let now = self.tick;
        let o = self.objects[index].as_mut().unwrap();
        for &(slot, ammo) in &effects.clip_refill {
            // Weapon::setClipPercentFull: the clip, then ready at once.
            let (a, ready, reloading) = if slot == 0 {
                (&mut o.actor.ammo, &mut o.actor.ready_at, &mut o.reloading)
            } else {
                let s = &mut o.slots[slot - 1];
                (&mut s.ammo, &mut s.ready_at, &mut s.reloading)
            };
            *a = ammo;
            *ready = now;
            *reloading = false;
        }
    }
    /// `Weapon::processRequestAssistance`: equivalent objects of the player within the
    /// 2D range that have an AssistedTargetingUpdate and are free to assist.
    fn request_assistance(&mut self, id: u32, victim: u32, range: f32) {
        let me = self.object(id).unwrap();
        let (player, template, position) = (me.actor.player, me.template, me.position);
        let tick = self.tick;
        let helpers: Vec<u32> = self
            .objects()
            .filter(|o| {
                o.actor.id != id
                    && o.actor.player == player
                    && self.equivalent(o.template, template)
            })
            .filter(|o| {
                let (dx, dy) = (o.position[0] - position[0], o.position[1] - position[1]);
                dx * dx + dy * dy <= range * range
            })
            .filter(|o| {
                o.modules
                    .iter()
                    .any(|m| matches!(m, ModuleData::AssistedTargeting { .. }))
            })
            // isFreeToAssist: able to attack and the current weapon READY_TO_FIRE.
            .filter(|o| {
                o.actor.health > 0.0
                    && self.is_able_to_attack(o)
                    && !o.disabled(tick)
                    && tick >= Self::ready_at(o)
                    && tick >= o.pre_attack_finished()
            })
            .map(|o| o.actor.id)
            .collect();
        for helper in helpers {
            let index = self.index(helper).unwrap();
            let (slot, clip) = self.objects[index]
                .as_ref()
                .unwrap()
                .modules
                .iter()
                .find_map(|m| match m {
                    ModuleData::AssistedTargeting {
                        weapon_slot,
                        clip_size,
                        ..
                    } => Some((*weapon_slot, *clip_size)),
                    _ => None,
                })
                .unwrap();
            if self.objects[index].as_ref().unwrap().ai.is_none() {
                continue;
            }
            self.set_weapon_lock(index, slot, false);
            self.command(
                helper,
                CommandSource::Ai,
                |ai, world, rng, effects, _, ctx| {
                    ai.attack_object(
                        world,
                        helper,
                        rng,
                        effects,
                        ctx,
                        victim,
                        false,
                        false,
                        CommandSource::Ai,
                    )
                },
            );
            let o = self.objects[index].as_mut().unwrap();
            o.max_shots[o.current_slot.get()] = (clip != ai::NO_MAX_SHOTS_LIMIT).then_some(clip);
            if let Some(target) = self.object(victim).map(|o| o.position) {
                self.notices.push(Notice::AssistLaser {
                    helper,
                    requester: id,
                    target,
                });
            }
        }
    }
    /// `Weapon::preFireWeapon` and the FIRE state's pre-attack reset.
    fn weapon_call(&mut self, index: usize, call: crate::turret::Fire) {
        let tick = self.tick;
        if call.cancel_pre_attack {
            let o = self.objects[index].as_mut().unwrap();
            if tick < o.pre_attack_finished() {
                o.set_pre_attack_finished(0);
            }
        }
        if !call.pre_fire {
            return;
        }
        let o = self.objects[index].as_ref().unwrap();
        // Object::preFireCurrentWeapon only sets up a shot that can fire next frame.
        if tick.saturating_add(1) < Self::ready_at(o) {
            return;
        }
        let slot = o.current_slot.get();
        let Some(d) = o.weapons(&self.templates).and_then(|d| d.slot(slot)) else {
            return;
        };
        let ammo = if slot == 0 {
            o.actor.ammo
        } else {
            o.slots[slot - 1].ammo
        };
        // getPreAttackDelay: PER_CLIP delays only the first shot of a clip, PER_ATTACK
        // only the first at this victim (getNumConsecutiveShotsFiredAtTarget).
        if d.pre_attack_per_clip && d.clip_size > 0 && ammo < d.clip_size {
            return;
        }
        let victim = o.ai.as_ref().and_then(|a| a.goal_object());
        if d.pre_attack_per_attack
            && victim.is_some()
            && o.firing_victim == victim
            && o.consecutive_shots > 0
        {
            return;
        }
        let base = d.pre_attack_delay;
        let bonus = self.weapon_bonus(o, self.weapon_bonus_flags(index));
        // Int * Real, truncated back to Int.
        let delay = (base as f32 * bonus.field(crate::veterancy::PRE_ATTACK)) as i32;
        if delay > 0 {
            let o = self.objects[index].as_mut().unwrap();
            o.set_pre_attack_finished(tick + delay as u32);
            o.leech[slot] |= d.leech_range;
        }
    }
    /// AIAttackFireWeaponState at a position: `fireCurrentWeapon`, or with linked
    /// turrets every weapon slot in order (`fireWeapon` without a readiness check).
    fn fire_at_position(&mut self, index: usize, position: [f32; 3], emit: &mut impl FnMut(Event)) {
        let o = self.objects[index].as_ref().unwrap();
        let linked = o.ai.as_ref().is_some_and(|a| a.turrets_linked());
        if !linked {
            self.fire_at(index, 0, Some(position), emit);
            return;
        }
        let current = o.current_slot.get();
        for slot in 0..3 {
            let Some(o) = self.objects[index].as_ref() else {
                return;
            };
            if o.weapons(&self.templates)
                .and_then(|d| d.slot(slot))
                .is_none()
            {
                continue;
            }
            o.current_slot.set(slot);
            self.fire_at(index, 0, Some(position), emit);
        }
        if let Some(o) = self.objects[index].as_ref() {
            o.current_slot.set(current);
        }
    }
    /// doNamedFireWeaponFollowingWaypointPath: the unit's last CapableOfFollowingWaypoints
    /// weapon (findWaypointFollowingCapableWeapon, from the highest slot) is force-fired
    /// at the unit's own position (Weapon::forceFireWeapon), and its missile follows
    /// the path from the waypoint closest to the unit. The shot's event log entry is
    /// not reported.
    pub(super) fn named_fire_weapon_following_path(&mut self, unit: &str, path: &str) {
        let Some(o) = self.unit_named(unit) else {
            return;
        };
        let (id, position) = (o.actor.id, o.position);
        let Some(waypoint) = self.closest_waypoint_on_path(position, path) else {
            return;
        };
        let o = self.object(id).unwrap();
        let Some(slot) = (0..3).rev().find(|&s| {
            o.weapons(&self.templates)
                .and_then(|d| d.weapon(s))
                .is_some_and(|w| w.follows_waypoints)
        }) else {
            return;
        };
        let index = self.index(id).unwrap();
        let before: Vec<u32> = self
            .projectiles
            .as_ref()
            .map_or(vec![], |p| p.missiles.keys().copied().collect());
        let o = self.objects[index].as_ref().unwrap();
        let current = o.current_slot.get();
        o.current_slot.set(slot);
        self.fire_at(index, 0, Some(position), &mut |_| {});
        if let Some(o) = self.objects[index].as_ref() {
            o.current_slot.set(current);
        }
        let missile = self.projectiles.as_ref().and_then(|p| {
            p.missiles
                .iter()
                .find(|(k, m)| !before.contains(k) && m.launcher == id)
                .map(|(k, _)| *k)
        });
        if let Some(missile) = missile {
            self.missile_follow_path(missile, waypoint);
        }
    }
    /// The ported weapon/body arithmetic for one shot.
    fn fire(&mut self, index: usize, target: u32, emit: &mut impl FnMut(Event)) {
        self.fire_at(index, target, None, emit);
    }
    fn fire_at(
        &mut self,
        index: usize,
        target: u32,
        position: Option<[f32; 3]>,
        emit: &mut impl FnMut(Event),
    ) {
        // OBJECT_STATUS_IS_FIRING_WEAPON blows an undetected defector's cover.
        self.objects[index].as_mut().unwrap().defector_until = 0;
        let tick = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        let slot = o.current_slot.get();
        let d = o
            .weapons(&self.templates)
            .unwrap()
            .slot(slot)
            .expect("the current weapon slot fires");
        let damage_type = d.damage_type;
        if damage_type == crate::damage_types::DamageType::Disarm {
            self.fire_disarm(index, slot, position.is_none().then_some(target));
            return;
        }
        let template = o.template;
        let (damage, reload_base, delay_base, clip) =
            (d.damage, d.reload_frames, d.delay_frames, d.clip_size);
        let projectile = d.projectile.is_some();
        let blast = d.blast.clone();
        let blast_at_self = d.blast_at_self;
        let delay_max = d.delay_max;
        let death_type = d.death_type.clone();
        let request_assist_range = d.request_assist_range;
        let reload_time_shared = o.weapons(&self.templates).unwrap().reload_time_shared;
        let return_to_base = d.return_to_base;
        let damage_status = d.damage_status.clone();
        let scatter_targets = d.scatter_targets.clone();
        let weapon_speed = d.weapon_speed;
        let laser_scatter = d.laser_scatter;
        // Weapon::privateFireWeapon: a LeechRangeWeapon has unlimited range for the
        // rest of the attack.
        if d.leech_range {
            self.objects[index].as_mut().unwrap().leech[slot] = true;
        }
        // Weapon::computeBonus: the veterancy rate of fire shortens delays (floor of
        // the quotient) and the damage bonus scales the dealt damage.
        let bonus = self.weapon_bonus(
            self.objects[index].as_ref().unwrap(),
            self.weapon_bonus_flags(index),
        );
        let rate = bonus.field(crate::veterancy::RATE_OF_FIRE);
        let raw_damage = damage * bonus.field(crate::veterancy::DAMAGE);
        let reload = real_to_int_floor(reload_base as f32 / rate) as u32;
        // WeaponTemplate::getDelayBetweenShots: a range draws per shot.
        let delay_base = if delay_max > delay_base {
            self.random.logic.int(delay_base as i32, delay_max as i32) as u32
        } else {
            delay_base
        };
        let delay = real_to_int_floor(delay_base as f32 / rate) as u32;
        // Weapon::privateFireWeapon: a DEPLOY shot begins an assault transport's assault;
        // at a position (`beginAssault(NULL)`) it is an ordinary shot.
        if damage_type == crate::damage_types::DamageType::Deploy && position.is_none() {
            self.begin_assault(index, target);
        }
        if request_assist_range > 0.0 && position.is_none() {
            self.request_assistance(id, target, request_assist_range);
        }
        let mut j = self.index(target);
        // Weapon::privateFireWeapon: a ScatterTarget table turns the shot into one at
        // the victim's position plus an offset not yet used since the last reload
        // (rebuildScatterTargets refills the table with the clip), on the ground.
        let scattered = if scatter_targets.is_empty() {
            None
        } else {
            let o = self.objects[index].as_mut().unwrap();
            let full = if clip == 0 { i32::MAX as u32 } else { clip };
            let ammo = if slot == 0 {
                o.actor.ammo
            } else {
                o.slots[slot - 1].ammo
            };
            if ammo == full {
                o.scatter_unused[slot] = (0..scatter_targets.len() as u8).collect();
            }
            let count = o.scatter_unused[slot].len();
            let base = position.or_else(|| j.map(|j| self.objects[j].as_ref().unwrap().position));
            match base {
                Some(base) if count > 0 => {
                    let pick = self.random.logic.int(0, count as i32 - 1) as usize;
                    let o = self.objects[index].as_mut().unwrap();
                    let offset = scatter_targets[o.scatter_unused[slot].swap_remove(pick) as usize];
                    let (x, y) = (base[0] + offset[0], base[1] + offset[1]);
                    let z = self
                        .terrain
                        .as_ref()
                        .and_then(|t| t.sample(x, y).ok())
                        .map_or(0.0, |s| s.height);
                    Some([x, y, z])
                }
                _ => None,
            }
        };
        // A sneaky targeting offset turns the shot into one at a position behind the jet.
        let aim = scattered.or(position).or_else(|| {
            self.sneaky_offset(target).map(|offset| {
                let p = self.objects[j.unwrap()].as_ref().unwrap().position;
                [p[0] + offset[0], p[1] + offset[1], p[2]]
            })
        });
        // fireWeaponTemplate: a scattering laser draws a miss distance and angle; past
        // its damage radius the beam burns the ground there rather than the victim, and a
        // shot at a position always lands on the drawn point.
        let aim = match laser_scatter {
            Some([scatter, inaccuracy]) => {
                let victim = j
                    .filter(|_| aim.is_none())
                    .map(|j| self.objects[j].as_ref().unwrap());
                let kind =
                    |k: &str| victim.is_some_and(|v| self.templates[v.template].is_kind_of(k));
                let infantry = kind("INFANTRY");
                if scatter > 0.0 || (inaccuracy > 0.0 && infantry) {
                    let mut destination = aim
                        .or_else(|| {
                            victim.map(|v| {
                                if kind("STRUCTURE") {
                                    self.center_position(v)
                                } else {
                                    v.position
                                }
                            })
                        })
                        .unwrap_or(self.objects[index].as_ref().unwrap().position);
                    let layer = victim.map_or(crate::route::LAYER_GROUND, Self::object_layer);
                    let limit = scatter + if infantry { inaccuracy } else { 0.0 };
                    let radius = self.random.logic.real(0.0, limit);
                    let angle = self.random.logic.real(0.0, 2.0 * std::f32::consts::PI);
                    destination[0] += radius * rgenerals_compat::numeric::cos(angle);
                    destination[1] += radius * rgenerals_compat::numeric::sin(angle);
                    destination[2] = self.terrain.as_ref().map_or(0.0, |t| {
                        t.layer_height(destination[0], destination[1], layer)
                    });
                    let close = blast.as_ref().is_some_and(|b| {
                        radius <= b.primary_radius || radius <= b.secondary_radius
                    });
                    if close && victim.is_some() {
                        aim
                    } else {
                        Some(destination)
                    }
                } else {
                    aim
                }
            }
            None => aim,
        };
        // Weapon::privateFireWeapon: past the drawable's barrel count, back to the first.
        let barrels = self.projectiles.as_ref().map_or(Default::default(), |p| {
            let held = self.logic_conditions(self.objects[index].as_ref().unwrap(), slot);
            p.specs[template].for_state(slot, &held).1
        });
        {
            let b = &mut self.objects[index].as_mut().unwrap().barrel[slot];
            if b.0 >= barrels.count {
                *b = (0, barrels.shots);
            } else if b.1 == 0 {
                b.1 = barrels.shots;
            }
        }
        let barrel = self.objects[index].as_ref().unwrap().barrel[slot].0;
        // Weapon::privateFireWeapon: the FireOCL of the shooter's veterancy level.
        let o = self.objects[index].as_ref().unwrap();
        let ocl = (o.weapons(&self.templates).unwrap().slot(slot))
            .and_then(|d| d.fire_ocl[usize::from(o.level)].clone());
        if let Some(ocl) = ocl {
            self.create_ocl(&ocl, id);
        }
        // fireWeaponTemplate's handleWeaponFireFX at the victim's center.
        if let Some(at) =
            aim.or_else(|| j.map(|j| self.center_position(self.objects[j].as_ref().unwrap())))
        {
            self.shots.push(Shot {
                source: id,
                slot,
                barrel,
                target: at,
                victim: j.filter(|_| aim.is_none()).map(|_| target),
            });
        }
        // fireWeaponTemplate without a projectile or laser: the damage lands after the
        // distance over WeaponSpeed, when that is a frame or more
        // (`WeaponStore::setDelayedDamage`, ceiling of the fractional delay).
        let travel = weapon_speed.filter(|_| !projectile).and_then(|speed| {
            let to = aim.or_else(|| j.map(|j| self.objects[j].as_ref().unwrap().position))?;
            let from = self.objects[index].as_ref().unwrap().position;
            let length =
                ((to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2) + (to[2] - from[2]).powi(2))
                    .sqrt();
            let frames = length / speed;
            (frames >= 1.0).then(|| frames.ceil() as u32)
        });
        if let Some(frames) = travel
            && !projectile
            && blast.is_none()
            && aim.is_none()
            && let Some(j) = j
        {
            let position = self.objects[j].as_ref().unwrap().position;
            self.delayed_damage.push(projectile::DelayedDamage {
                frame: tick + frames,
                source: id,
                victim: Some(target),
                position,
                hit: projectile::DelayedHit::Direct {
                    damage: raw_damage,
                    damage_type,
                    death_type: death_type.clone(),
                    status: damage_status.clone(),
                },
            });
        }
        // A projectile weapon deals no damage until its shell detonates; an instant
        // shot at a position without a radius hits nothing.
        let hit = if projectile || blast.is_some() || aim.is_some() || travel.is_some() {
            None
        } else {
            // A swallowed hive hit fires the weapon but has no effect.
            match self.hive_redirect(j.expect("object shot has a victim"), id, damage_type) {
                None => None,
                Some(k) => {
                    j = Some(k);
                    match self.hit(k, raw_damage, damage_type) {
                        Some(hit) => Some(hit),
                        // ActiveBody ignores the damage, but privateFireWeapon
                        // still consumes ammunition and schedules the next shot.
                        None if self.objects[k].as_ref().unwrap().indestructible => None,
                        None => return,
                    }
                }
            }
        };
        if let (Some(hit), Some(status)) = (&hit, &damage_status)
            && damage_type == crate::damage_types::DamageType::Status
            && !hit.died
        {
            self.do_status_damage(j.unwrap(), status, hit.damage);
        }
        let source = self.objects[index].as_mut().unwrap();
        source.actor.shots += 1;
        if let Some(left) = &mut source.max_shots[slot] {
            *left -= 1;
        }
        let (ammo, ready_at, reloading, last_shot) = if slot == 0 {
            (
                &mut source.actor.ammo,
                &mut source.actor.ready_at,
                &mut source.reloading,
                &mut source.last_shot,
            )
        } else {
            let s = &mut source.slots[slot - 1];
            (
                &mut s.ammo,
                &mut s.ready_at,
                &mut s.reloading,
                &mut s.last_shot,
            )
        };
        *ammo -= 1;
        let reloaded = *ammo == 0 && !return_to_base;
        *last_shot = Some(tick);
        if *ammo == 0 && return_to_base {
            // Weapon::privateFireWeapon without AutoReloadsClip: OUT_OF_AMMO.
            *ready_at = 0x7fff_ffff;
            *reloading = false;
        } else if *ammo == 0 {
            *ammo = if clip == 0 { i32::MAX as u32 } else { clip };
            *ready_at = tick + reload;
            *reloading = true;
        } else {
            *ready_at = tick + delay;
            *reloading = false;
        }
        if reload_time_shared {
            let (ready, loading) = (*ready_at, *reloading);
            source.actor.ready_at = ready;
            source.reloading = loading;
            for weapon in &mut source.slots {
                weapon.ready_at = ready;
                weapon.reloading = loading;
            }
        }
        if reloaded && source.weapon_lock.is_some_and(|(_, permanent)| !permanent) {
            // Object::fireCurrentWeapon releases temporary locks on clip reload.
            source.weapon_lock = None;
        }
        self.shot_fired(index, slot, j.map(|_| target));
        match (hit, blast) {
            (Some(hit), _) => self.finish_hit(id, j.unwrap(), hit, &death_type, emit),
            (None, Some(weapon)) => self.fire_blast(
                index,
                target,
                blast_at_self,
                weapon,
                damage,
                damage_type,
                death_type,
                aim,
                travel.map(|frames| tick + frames),
                emit,
            ),
            (None, None) if projectile => self.launch_projectile(index, target, slot, aim),
            (None, None) => {}
        }
        // --m_numShotsForCurBarrel; at zero the next barrel.
        if let Some(o) = self.objects[index].as_mut() {
            let b = &mut o.barrel[slot];
            b.1 = b.1.saturating_sub(1);
            if b.1 == 0 {
                *b = (b.0 + 1, barrels.shots);
            }
        }
    }
    /// `Object::reloadAllAmmo(TRUE)`: every weapon not on a full clip reloads now.
    pub(super) fn reload_all_ammo(&mut self, index: usize) {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let definitions = o.weapons(&self.templates).cloned();
        let o = self.objects[index].as_mut().unwrap();
        for slot in 0..3 {
            let Some(w) = definitions.as_ref().and_then(|d| d.slot(slot)) else {
                continue;
            };
            let (ammo, ready_at, reloading) = if slot == 0 {
                (&mut o.actor.ammo, &mut o.actor.ready_at, &mut o.reloading)
            } else {
                let s = &mut o.slots[slot - 1];
                (&mut s.ammo, &mut s.ready_at, &mut s.reloading)
            };
            // Weapon::reloadWithBonus(loadInstantly): a full clip keeps its delay.
            if w.clip_size > 0 && *ammo == w.clip_size {
                continue;
            }
            *ammo = if w.clip_size == 0 {
                i32::MAX as u32
            } else {
                w.clip_size
            };
            *ready_at = now;
            *reloading = true;
        }
    }
    /// ActiveBody::attemptDamage's health change for one victim: armor adjustment
    /// by the victim's own table, clamp to its own maximum. `None` when the victim's
    /// armor is not representable (recorded as a boundary).
    /// `HiveStructureBody::attemptDamage`: a propagated damage type from an existing
    /// shooter goes to the slave (SpawnBehavior), else the rider, closest to it (2D
    /// centers; the first wins ties). Without one, a swallowed type deals nothing
    /// (None); anything else hits the hive itself.
    pub(super) fn hive_redirect(
        &self,
        j: usize,
        source: u32,
        damage_type: crate::damage_types::DamageType,
    ) -> Option<usize> {
        let hive = self.objects[j].as_ref().unwrap();
        let template = &self.templates[hive.template];
        let Some(swallow) = template.modules.iter().find_map(|m| match &m.data {
            ModuleData::ActiveBody { hive, swallow, .. } if hive.contains(&damage_type) => {
                Some(swallow)
            }
            _ => None,
        }) else {
            return Some(j);
        };
        let Some(shooter) = self.object(source) else {
            return Some(j);
        };
        let spawner = hive
            .modules
            .iter()
            .position(|m| matches!(m, ModuleData::Spawner { .. }));
        let candidates = match spawner {
            Some(slot) => hive
                .spawn_states
                .get(&slot)
                .map_or(vec![], |s| s.members().to_vec()),
            None if hive.contain.is_some() => self.riders(hive.actor.id),
            None => return Some(j),
        };
        let at = shooter.position;
        let mut closest: Option<(usize, f32)> = None;
        for id in candidates {
            let Some(k) = self.index(id) else { continue };
            let p = self.objects[k].as_ref().unwrap().position;
            let distance = (p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2);
            if closest.is_none_or(|(_, d)| d > distance) {
                closest = Some((k, distance));
            }
        }
        match closest {
            Some((k, _)) => Some(k),
            None if swallow.contains(&damage_type) => None,
            None => Some(j),
        }
    }
    /// `attemptDamage` from `source`: the hive redirect, then the hit, with the index
    /// of the object actually damaged.
    fn hit_from(
        &mut self,
        source: u32,
        j: usize,
        raw_damage: f32,
        damage_type: crate::damage_types::DamageType,
    ) -> Option<(usize, Hit)> {
        let j = self.hive_redirect(j, source, damage_type)?;
        self.hit(j, raw_damage, damage_type).map(|hit| (j, hit))
    }
    fn hit(
        &mut self,
        j: usize,
        raw_damage: f32,
        damage_type: crate::damage_types::DamageType,
    ) -> Option<Hit> {
        self.hit_or_kill(j, raw_damage, damage_type, false)
    }
    /// ActiveBody::attemptDamage; `kill` is DamageInfo's m_kill (`Object::kill`): the
    /// whole remaining health is taken whatever the armor and damage scalar.
    fn hit_or_kill(
        &mut self,
        j: usize,
        raw_damage: f32,
        damage_type: crate::damage_types::DamageType,
        kill: bool,
    ) -> Option<Hit> {
        let tick = self.tick;
        let victim = self.objects[j].as_ref().unwrap();
        // ActiveBody::attemptDamage ignores everything on an indestructible body.
        if victim.indestructible {
            return None;
        }
        let template = &self.templates[victim.template];
        // Victim's armor and (veterancy-scaled) maximum, not the shooter's.
        let maximum = victim.max_health;
        let life = template.modules.iter().find_map(|m| match &m.data {
            ModuleData::ActiveBody { life, .. } => Some(life.clone()),
            _ => None,
        });
        let armor = victim.armor(&self.templates);
        // Armor::adjustDamage: no armor template leaves the amount as it is.
        let adjusted = match armor {
            Some(armor) => armor.adjust_damage(damage_type, raw_damage),
            None => raw_damage,
        };
        // The damage scalar (a Hold the Line battle plan) never adjusts unresistable
        // damage, just like the armor code can't.
        let damage = if damage_type == crate::damage_types::DamageType::Unresistable {
            adjusted
        } else {
            adjusted * self.battle_plan_armor_scalar(victim)
        };
        // DAMAGE_STATUS: the (armor-adjusted) amount is the status duration in msec;
        // health is untouched. The firing weapon starts the status.
        if damage_type == crate::damage_types::DamageType::Status {
            let health = victim.actor.health;
            return Some(Hit {
                damage_type,
                requested: raw_damage,
                damage,
                before: health,
                health,
                maximum,
                died: false,
            });
        }
        if damage_type.is_subdual() {
            return Some(self.subdual_hit(j, damage, damage_type));
        }
        // DAMAGE_KILL_GARRISONED is alreadyHandled: no health change; `finish_hit`
        // kills the riders with the raw amount. DAMAGE_KILLPILOT returns before any
        // damage whatever the armor; `finish_hit` takes the pilot.
        if matches!(
            damage_type,
            crate::damage_types::DamageType::KillGarrisoned
                | crate::damage_types::DamageType::KillPilot
        ) {
            let health = victim.actor.health;
            return Some(Hit {
                damage_type,
                requested: raw_damage,
                damage: raw_damage,
                before: health,
                health,
                maximum,
                died: false,
            });
        }
        if matches!(
            damage_type,
            crate::damage_types::DamageType::Flame | crate::damage_types::DamageType::ParticleBeam
        ) {
            self.flammable_on_damage(j, damage);
        }
        let victim = self.objects[j].as_mut().unwrap();
        let before = victim.actor.health;
        let unresistable = damage_type == crate::damage_types::DamageType::Unresistable;
        // "If the object is going to die, make sure we damage all remaining health."
        let damage = if kill { before } else { damage };
        let mut second_life = None;
        let damage = match life {
            Some(BodyLife::Immortal) => damage.min((before - 1.0).max(0.0)),
            Some(BodyLife::Highlander) if !unresistable => damage.min((before - 1.0).max(0.0)),
            Some(BodyLife::Undead { max_health, .. })
                if !unresistable && !victim.second_life && damage >= before =>
            {
                second_life = Some(max_health);
                (before - 1.0).max(0.0)
            }
            _ => damage,
        };
        if damage > 0.0 {
            victim.actor.health = (before + -damage).clamp(0.0, maximum);
        }
        // UndeadBody::startSecondLife: fully healed at the second life's maximum.
        if let Some(max_health) = second_life {
            victim.second_life = true;
            victim.second_life_pending = Some(damage);
            victim.max_health = max_health;
            victim.actor.health = max_health;
        }
        let health = victim.actor.health;
        if second_life.is_some() {
            self.set_armor_set_flag(j, crate::armor::ARMORSET_SECOND_LIFE, true);
        }
        let victim = self.objects[j].as_mut().unwrap();
        let died = before > 0.0 && health == 0.0;
        if died {
            victim.actor.death_tick = Some(tick);
        }
        if damage > 0.0
            && let Some(state) = self.body_state_changed(j, before, maximum)
        {
            let object = self.objects[j].as_ref().unwrap().actor.id;
            self.notices.push(Notice::DamageState { object, state });
        }
        let victim = self.objects[j].as_ref().unwrap();
        // setCorrectDamageState: a structure turning to rubble pathfinds as rubble
        // (NO_COLLISIONS follows from its damage state; the rubble height is not ported).
        if died && self.templates[victim.template].is_kind_of("STRUCTURE") {
            self.classify_footprint(j, false);
            self.classify_footprint(j, true);
        }
        Some(Hit {
            damage_type,
            requested: raw_damage,
            damage,
            before,
            health,
            maximum,
            died,
        })
    }
    /// ActiveBody::attemptDamage's `m_lastDamageInfo` bookkeeping: damage in the same
    /// or the next frame keeps the earlier record unless the new source is a vehicle,
    /// infantry or faction structure (or the old source is gone).
    fn record_damage(
        &mut self,
        j: usize,
        source: u32,
        damage_type: crate::damage_types::DamageType,
    ) {
        let tick = self.tick;
        let victim = self.objects[j].as_ref().unwrap();
        let record = if victim.last_damage_frame != tick
            && victim.last_damage_frame != tick.wrapping_sub(1)
        {
            true
        } else {
            let previous = victim.last_damage_source.and_then(|s| self.object(s));
            match (self.object(source), previous) {
                (Some(new), Some(_)) => {
                    let t = &self.templates[new.template];
                    t.is_kind_of("VEHICLE")
                        || t.is_kind_of("INFANTRY")
                        || t.kind_of.iter().any(|k| k.starts_with("FS_"))
                }
                (Some(_), None) => true,
                (None, _) => false,
            }
        };
        if record {
            let player = self.object(source).map(|o| o.actor.player);
            let template = self.object(source).map(|o| o.template);
            let victim = self.objects[j].as_mut().unwrap();
            victim.last_damage_source = Some(source);
            victim.last_damage_player = player;
            victim.last_damage_template = template;
            victim.last_damage_type = Some(damage_type);
            victim.last_damage_frame = tick;
            victim.last_damage_cleared.set(false);
        }
        // ActiveBody::attemptDamage: the victim's player was attacked by the recorded
        // source's (Player::setAttackedBy).
        let victim = self.objects[j].as_ref().unwrap();
        if let Some(by) = victim.last_damage_source.and_then(|s| self.object(s)) {
            let pair = (victim.actor.player, by.actor.player);
            if !self.attacked_by.contains(&pair) {
                self.attacked_by.push(pair);
            }
            self.attacked_frames.insert(pair.0, tick);
        }
    }
    /// CreateObjectDie's TransferPreviousHealth: the dying object's subdual damage,
    /// then its missing health before the killing blow (`clipped` restores it) as
    /// UNRESISTABLE damage from its last attacker, and every AI's attack moves over.
    fn transfer_previous_health(&mut self, index: usize, new: u32, clipped: f32) {
        use crate::damage_types::DamageType;
        let o = self.objects[index].as_ref().unwrap();
        let (old, subdual, source) = (o.actor.id, o.subdual_damage, o.last_damage_source);
        let missing = o.max_health - (o.actor.health.max(0.0) + clipped);
        let body = |o: &Object| {
            o.modules
                .iter()
                .any(|m| matches!(m, ModuleData::ActiveBody { .. }))
        };
        if body(o) && self.object(new).is_some_and(body) {
            let j = self.index(new).unwrap();
            if subdual > 0.0 {
                self.subdual_hit(j, subdual, DamageType::SubdualUnresistable);
            }
            if missing > 0.0
                && let Some(hit) = self.hit(j, missing, DamageType::Unresistable)
            {
                let mut events = vec![];
                self.finish_hit(source.unwrap_or(0), j, hit, "NORMAL", &mut |e| {
                    events.push(e)
                });
                self.deferred_events.extend(events);
            }
        }
        self.transfer_attack(old, new);
    }
    /// Every AI's `transferAttack(old, new)`.
    pub(super) fn transfer_attack(&mut self, old: u32, new: u32) {
        let target = self.object(new).map(|_| new);
        let now = self.tick;
        for k in 0..self.objects.len() {
            let Some(ai) = self.objects[k].as_mut().and_then(|o| o.ai.as_mut()) else {
                continue;
            };
            let calls = ai.transfer_attack(old, new, target, now, &mut self.random.logic);
            let o = self.objects[k].as_mut().unwrap();
            o.actor.target = o.ai.as_ref().unwrap().victim();
            for call in calls {
                self.weapon_call(k, call);
            }
        }
    }
    /// The event, ActiveBody's fear check and the death callbacks of one hit.
    /// `ActiveBody::attemptDamage` DAMAGE_KILLPILOT: no damage, and nothing else of
    /// the hit happens. A vehicle loses its pilot: a moving combat bike
    /// (RiderChangeContain) is blown up, a stopped one drops its rider, who dies, so
    /// it scuttles; any other vehicle goes unmanned to the neutral player.
    /// recordVehicleSniped is not kept (docs/OBJECTS.md#war-school-advice).
    fn kill_pilot(&mut self, source: u32, j: usize) {
        let o = self.objects[j].as_ref().unwrap();
        let id = o.actor.id;
        if !self.templates[o.template].is_kind_of("VEHICLE") {
            return;
        }
        self.academy_vehicle_sniped();
        let o = self.objects[j].as_ref().unwrap();
        let bike = self
            .transport_data(j)
            .is_some_and(|d| !d.rider_change.is_empty());
        if !bike {
            self.make_unmanned(id);
            return;
        }
        let moving = o
            .ai()
            .and_then(|ai| ai.motion())
            .is_some_and(|m| m.is_moving());
        if moving {
            self.score_the_kill(source, j);
            self.kill_object(id);
            return;
        }
        let Some(rider) = self.riders(id).first().copied() else {
            return;
        };
        // aiEvacuateInstantly: removing the rider scuttles the bike.
        for r in self.riders(id) {
            self.remove_from_contain(id, r, false);
        }
        if let Some(k) = self.index(rider) {
            self.score_the_kill(source, k);
        }
        self.kill_object(rider);
    }
    fn finish_hit(
        &mut self,
        source: u32,
        j: usize,
        mut hit: Hit,
        death: &str,
        emit: &mut impl FnMut(Event),
    ) {
        if hit.damage_type == crate::damage_types::DamageType::KillPilot {
            self.kill_pilot(source, j);
            return;
        }
        // MinefieldBehavior::onDamage runs before the death check and may keep a
        // regenerating mine alive.
        if hit.health < hit.before
            && self.objects[j]
                .as_ref()
                .unwrap()
                .modules
                .iter()
                .any(|m| matches!(m, ModuleData::Minefield { .. }))
        {
            self.mine_on_damage(j, hit.damage_type, source);
            let o = self.objects[j].as_mut().unwrap();
            hit.health = o.actor.health;
            if hit.died && hit.health > 0.0 {
                hit.died = false;
                o.actor.death_tick = None;
            }
        }
        let Hit {
            damage_type,
            requested,
            damage,
            before,
            health,
            maximum,
            died,
        } = hit;
        emit(Event {
            tick: self.tick,
            source,
            target: self.objects[j].as_ref().unwrap().actor.id,
            damage,
            clipped_damage: before - health,
            health,
            died,
        });
        if before > health || died {
            let o = self.objects[j].as_ref().unwrap();
            let object = o.actor.id;
            let notice = Notice::Damaged {
                amount: damage,
                armor_set: o.armor_set,
                source_level: self.object(source).map_or(0, |s| s.level),
                source_position: self.object(source).map(|s| s.position),
                transform: self
                    .object_transform(object)
                    .unwrap_or(crate::matrix::IDENTITY),
                object,
                template: o.template,
                player: o.actor.player,
                position: o.position,
                source_player: self.object(source).map(|s| s.actor.player),
                damage_type,
                died,
                self_inflicted: source == object,
            };
            self.notices.push(notice);
        }
        if damage_type == crate::damage_types::DamageType::KillGarrisoned {
            self.kill_garrisoned(source, j, damage);
        }
        if damage > 0.0 {
            self.record_damage(j, source, damage_type);
            // hit records the health transition before this source-priority
            // bookkeeping. Publish the same lastDamageInfo the original callback
            // reads, including when another hit retained the previous source.
            let o = self.objects[j].as_ref().unwrap();
            if self.calc_damage_state(before, maximum) != self.damage_state(o)
                && let Some(t) = self
                    .transitions
                    .iter_mut()
                    .rev()
                    .find(|t| t.object == o.actor.id)
            {
                t.damage_type = o.last_damage_type;
            }
        }
        self.helix_damage_state_changed(j, before, maximum);
        // BodyModule onDamage reaches the damage modules (AutoHealBehavior).
        self.auto_heal_on_damage(j);
        self.warehouse_crippling_on_damage(j);
        if health < before {
            self.landmark_on_damage(j, source, requested, damage_type, death);
            self.damage_weapon_on_damage(j, damage_type, damage);
        }
        if health < before && damage_type == crate::damage_types::DamageType::Poison {
            self.poison_on_damage(j, damage, death);
        }
        // ActiveBody::attemptDamage's fear check precedes onDie; a 25% roll plays
        // VoiceFear. Exact threshold hits intentionally consume no draw.
        if before / maximum > 0.25
            && health / maximum < 0.25
            && health > 0.0
            && self.random.logic.int(0, 99) < 25
        {
            let o = self.objects[j].as_ref().unwrap();
            let (object, position, player) = (o.actor.id, o.position, o.actor.player);
            self.notices.push(Notice::Fear {
                object,
                position,
                player,
            });
        }
        if died {
            // ActiveBody::attemptDamage: the killer is credited before onDie.
            self.score_the_kill(source, j);
            self.dying_from_crush = damage_type == crate::damage_types::DamageType::Crush;
            self.on_die(j, Some(source), death, damage, before - health, maximum);
            self.dying_from_crush = false;
        }
        // UndeadBody::attemptDamage: startSecondLife after the damage is taken.
        if let Some(dealt) = self.objects[j].as_mut().unwrap().second_life_pending.take() {
            self.start_second_life(j, death, dealt);
        }
        // Damaged repulsible objects scare (repulse) others.
        if damage > 0.0 || died {
            self.repulsor_on_damage(j);
        }
        // Retaliate even when dead: nearby friends still get revenge.
        self.retaliate_on_damage(j, source);
    }
    /// Diagnostic fixture schema v4: word CRC of authoritative state, NOT retail
    /// snapshot/XferCRC compatibility.
    pub fn checksum(&self) -> u32 {
        self.hash_state(true)
    }
    /// GameLogic::getCRC's scope for MSG_LOGIC_CRC: the checksum without the
    /// ScriptEngine, whose `<Local Player>` conditions differ between network peers.
    pub fn logic_crc(&self) -> u32 {
        self.hash_state(false)
    }
    fn hash_state(&self, scripts: bool) -> u32 {
        let mut crc = Crc::default();
        crc.update(b"rgenerals-object-world-state-v4");
        let mut word = |v: u32| crc.update(&v.to_le_bytes());
        let opt = |v: Option<u32>| v.unwrap_or(u32::MAX);
        word(self.config_crc);
        word(self.tick);
        word(self.next_message as u32);
        word(self.next_object_id);
        word(self.next_group_id);
        word(
            self.deposit_upgrade
                .as_ref()
                .map_or(0, |name| name.len() as u32),
        );
        if let Some(name) = &self.deposit_upgrade {
            for byte in name.bytes() {
                word(u32::from(byte));
            }
        }
        word(self.retaliation.len() as u32);
        for &player in &self.retaliation {
            word(player);
        }
        for v in self.hash_upgrades() {
            word(v);
        }
        let mut shroud = vec![];
        self.hash_shroud(&mut shroud);
        self.hash_ranks(&mut shroud);
        self.hash_payloads(&mut shroud);
        self.hash_stealth(&mut shroud);
        for v in shroud {
            word(v);
        }
        for s in self.selling() {
            word(s.0);
            word(s.1.to_bits());
        }
        if let Some(v) = self.victory_report() {
            word(v.defeated.len() as u32);
            for (player, tick) in v.defeated {
                word(player);
                word(tick);
            }
            word(v.end_frame.unwrap_or(u32::MAX));
        }
        word(self.selections.len() as u32);
        for (player, ids) in &self.selections {
            word(*player);
            word(ids.len() as u32);
            ids.iter().for_each(|&id| word(id));
        }
        word(opt(self.scheduler.current().map(|h| h as u32)));
        word(self.scheduler.modules().len() as u32);
        for (m, r) in self.scheduler.modules().iter().zip(&self.module_refs) {
            word(m.priority());
            word(m.phase() as u32);
            word(opt(m.index().map(|i| i as u32)));
            word(r.object);
            word(r.slot as u32);
        }
        word(self.scheduler.heap().len() as u32);
        for &h in self.scheduler.heap() {
            word(h as u32);
        }
        for stream in [&self.random.logic, &self.random.client, &self.random.audio] {
            word(stream.base_seed);
            for v in stream.state() {
                word(v);
            }
        }
        // The living objects in creation order; the storage's empty slots are not
        // state.
        word(self.objects().count() as u32);
        for o in self.objects() {
            let a = &o.actor;
            for v in [
                1,
                a.id,
                a.player,
                a.health.to_bits(),
                a.ammo,
                a.ready_at,
                opt(a.target),
                a.shots,
                opt(a.death_tick),
                o.position[0].to_bits(),
                o.position[1].to_bits(),
                o.position[2].to_bits(),
                o.template as u32,
                o.weapon_set_flags,
                opt(o.weapon_set.map(|s| s as u32)),
                o.armor_set_flags,
                opt(o.armor_set.map(|s| s as u32)),
                u32::from(o.conditions.attacking),
                u32::from(o.conditions.aiming),
                u32::from(o.conditions.firing),
                u32::from(o.conditions.using_primary),
                u32::from(o.conditions.dying),
                o.aim.relative_angle.to_bits(),
                o.aim.aim_delta.to_bits(),
                u32::from(o.aim.preventing_aim),
                u32::from(o.reloading),
                opt(o.last_shot),
                o.pre_attack_until,
                u32::from(o.underpowered),
                o.heal_soonest.len() as u32,
                o.heal_scan,
                u32::from(o.held),
                u32::from(o.freefall_disabled),
                u32::from(o.garrisoned),
                opt(o.contained_by),
                u32::from(o.spy.values().any(|s| s.active)),
                o.spy.values().map(|s| s.deactivate).max().unwrap_or(0),
                o.deposit.on_frame,
                u32::from(o.deposit.award) | u32::from(o.deposit.initialized) << 1,
                o.vision_spied.values().filter(|&&n| n > 0).count() as u32,
                opt(o.team.map(|t| t as u32)),
                opt(o.team_instance),
                o.producer,
                opt(o.slaver),
                u32::from(o.drone_spotting),
                u32::from(o.unmanned),
            ] {
                word(v);
            }
            if o.weapons(&self.templates)
                .is_some_and(|d| d.slots[1..].iter().any(Option::is_some))
            {
                word(o.current_slot.get() as u32);
                for s in &o.slots {
                    [
                        s.ammo,
                        s.ready_at,
                        u32::from(s.reloading),
                        opt(s.last_shot),
                        s.pre_attack_until,
                    ]
                    .into_iter()
                    .for_each(&mut word);
                }
                word(o.force_reload_at);
                word(o.cooldown_at);
            }
            for (&slot, state) in &o.structure_death {
                word(slot as u32);
                state.hash_state(&mut word);
            }
            word(u32::from(o.indestructible));
            word(
                u32::from(o.script_status.disabled)
                    | u32::from(o.script_status.unpowered) << 1
                    | u32::from(o.script_status.unsellable) << 2
                    | u32::from(o.script_status.targetable) << 3,
            );
            for (&slot, state) in &o.cleanup {
                word(slot as u32);
                state.hash_state(&mut word);
            }
            if let Some(c) = &o.contain {
                word(c.riders.len() as u32);
                c.riders.iter().for_each(|&r| word(r));
                word(c.extra_slots as u32);
                word(c.exit_not_busy);
                word(c.which_exit as u32);
            }
            if let Some(model) = &o.debris_model {
                for byte in model.bytes() {
                    word(u32::from(byte));
                }
            }
            if let Some((slot, s)) = &o.death {
                for v in [
                    1,
                    *slot as u32,
                    s.sink,
                    s.midpoint,
                    s.destruction,
                    u32::from(s.midpoint_done),
                    u32::from(s.held),
                    s.wake_delay,
                ] {
                    word(v);
                }
            } else {
                word(0);
            }
            if let Some(since) = o.dozer_idle_since {
                word(0x445a4552);
                word(since);
            }
            match &o.ai {
                None => word(0),
                Some(ai) => {
                    let s = ai.snapshot();
                    for v in [
                        1,
                        opt(s.state),
                        s.sleep_till,
                        u32::from(s.initialized),
                        u32::from(s.dead),
                        u32::from(s.locked),
                        u32::from(s.idle_inited),
                        opt(s.goal_object),
                        s.goal_position[0].to_bits(),
                        s.goal_position[1].to_bits(),
                        s.goal_position[2].to_bits(),
                        opt(s.current_victim),
                        s.next_mood_check,
                        u32::from(s.idle_sleep_offset),
                        u32::from(s.attacking),
                        opt(s.last_source.map(|c| c as u32)),
                        opt(s.attack.machine.current),
                        s.attack.machine.sleep_till,
                        u32::from(s.attack.machine.initialized),
                        u32::from(s.attack.aiming),
                        u32::from(s.attack.firing),
                    ] {
                        word(v);
                    }
                }
            }
        }
        for o in self.objects.iter().flatten() {
            if o.max_shots.iter().any(Option::is_some) {
                crc.update(b"max-shots");
                for count in o.max_shots {
                    crc.update(&count.unwrap_or(ai::NO_MAX_SHOTS_LIMIT).to_le_bytes());
                }
            }
            if o.spectre.is_some() || o.portable_rider.is_some() {
                crc.update(b"spectre-v1");
                crc.update(
                    &serde_json::to_vec(&(&o.spectre, o.portable_rider))
                        .expect("finite Spectre state"),
                );
            }
            if let Some(v) = o.bunker_victim {
                crc.update(b"bunker-victim-v1");
                crc.update(&v.to_le_bytes());
            }
            if let Some(sink) = o.experience_sink {
                crc.update(b"experience-sink-v1");
                crc.update(&sink.to_le_bytes());
            }
            if let Some(d) = &o.dynamic_shroud {
                crc.update(b"dynamic-shroud-v1");
                crc.update(&serde_json::to_vec(d).expect("finite dynamic shroud state"));
            }
            if let Some(target) = o.homing_target {
                crc.update(b"homing-v1");
                for v in target {
                    crc.update(&v.to_bits().to_le_bytes());
                }
            }
            o.slave.hash_state(&mut crc);
            if let Some(ai) = &o.ai {
                ai.hash_mood(&mut crc);
                ai.hash_turret(&mut crc);
                ai.hash_jet(&mut crc);
            }
        }
        if let Some(p) = &self.partition {
            crc.update(b"partition-position-v1");
            p.hash_state(&mut crc);
        }
        if self.physics_enabled {
            crc.update(b"ground-physics-v1");
            for (&id, (handle, physics)) in &self.physics {
                crc.update(&id.to_le_bytes());
                crc.update(&(*handle as u32).to_le_bytes());
                physics.hash_state(&mut crc);
            }
        }
        if self.movement_enabled {
            crc.update(b"ground-movement-v1");
            self.pathfinder.as_ref().unwrap().hash_state(&mut crc);
            for (&id, l) in &self.locomotors {
                crc.update(&id.to_le_bytes());
                l.hash_state(&mut crc);
                crc.update(&[u8::from(self.physics[&id].1.locomotor_braking())]);
                if let Some(ai) = self.object(id).and_then(|o| o.ai.as_ref()) {
                    ai.hash_motion(&mut crc);
                }
            }
        }
        if self.supply_enabled {
            self.hub.borrow().hash_state(&mut crc);
            for o in self.objects() {
                if let Some(ai) = &o.ai {
                    ai.hash_supply(&mut crc);
                }
            }
        }
        self.hash_triggers(&mut crc);
        if let Some(t) = &self.teams {
            crc.update(b"team-instances-v1");
            crc.update(&serde_json::to_vec(t).expect("serializable teams"));
        }
        if let Some(e) = self.scripts.as_ref().filter(|_| scripts) {
            crc.update(b"script-state-v1");
            let state = (&e.counters, &e.flags, &e.sequential, e.condition_team);
            crc.update(&serde_json::to_vec(&state).expect("serializable script state"));
        }
        if let Some(s) = &self.skirmish {
            crc.update(b"skirmish-ai-state-v1");
            crc.update(&serde_json::to_vec(s).expect("serializable AI state"));
        }
        for o in self.objects() {
            if !o.spawn_states.is_empty() {
                crc.update(&o.actor.id.to_le_bytes());
                crc.update(&serde_json::to_vec(&o.spawn_states).expect("serializable spawn state"));
            }
        }
        if let Some(p) = &self.production {
            p.hash_state(&mut crc);
        }
        if let Some(p) = &self.projectiles {
            p.hash_state(&mut crc);
        }
        if self.veterancy.is_some() {
            crc.update(b"veterancy-v1");
            for o in self.objects() {
                crc.update(&o.experience.to_le_bytes());
                crc.update(&[o.level]);
                crc.update(&o.max_health.to_bits().to_le_bytes());
            }
        }
        if let Some(c) = &self.construction {
            for o in self.objects() {
                crc.update(&[u8::from(o.conditions.constructing)]);
            }
            c.hash_state(&mut crc);
            crc.update(&self.terrain.as_ref().unwrap().identity().to_le_bytes());
        }
        if !self.pending_destroy.is_empty() {
            crc.update(b"destroy-list-v1");
            for id in &self.pending_destroy {
                crc.update(&id.to_le_bytes());
            }
        }
        crc.value()
    }
}

fn validate_module(m: &ModuleSpec) -> Result<(), String> {
    let update = m.interfaces & MODULEINTERFACE_UPDATE != 0;
    let ok = match &m.data {
        ModuleData::ActiveBody {
            max_health,
            initial_health,
            ..
        } => {
            m.interfaces & MODULEINTERFACE_BODY != 0
                && max_health.is_finite()
                && initial_health.is_finite()
        }
        ModuleData::AiUpdate {
            locomotor_sleep, ..
        } => update && (*locomotor_sleep == SLEEP_NONE || *locomotor_sleep == SLEEP_FOREVER),
        ModuleData::SlowDeath { data, .. } => {
            update
                && data.sink_rate.is_finite()
                && data.sink_rate >= 0.0
                && data.overkill_bonus.is_finite()
                && data.sink_delay <= 1_000_000
                && data.sink_variance <= 1_000_000
                // A "never" delay such as the Comanche's 99999999 ms stays in range.
                && data.destruction_delay <= 10_000_000
                && data.destruction_variance <= 1_000_000
                && data.heli.as_ref().is_none_or(|h| {
                    [
                        h.spiral_turn_rate,
                        h.spiral_forward_speed,
                        h.spiral_damping,
                        h.min_self_spin,
                        h.max_self_spin,
                        h.self_spin_update_delay,
                        h.self_spin_update_amount,
                        h.fall_how_fast,
                        h.blade_delay[0],
                        h.blade_delay[1],
                        h.max_braking,
                        h.ground_to_final,
                    ]
                    .iter()
                    .all(|v| v.is_finite())
                        && h.blade_delay[0] >= 0.0
                        && h.blade_delay[1] >= h.blade_delay[0]
                })
        }
        ModuleData::DestroyDie { .. }
        | ModuleData::CrateDie { .. }
        | ModuleData::CreateObjectDie { .. }
        | ModuleData::FireWeaponWhenDead { .. }
        | ModuleData::Crate { .. }
        | ModuleData::FireWeaponCollide { .. }
        | ModuleData::Upgrade { .. }
        | ModuleData::GrantUpgrade { .. }
        | ModuleData::LockWeapon { .. }
        | ModuleData::InstantDeath { .. }
        | ModuleData::FxListDie { .. }
        | ModuleData::RebuildHoleExpose { .. }
        | ModuleData::UpgradeDie { .. }
        | ModuleData::DamDie { .. }
        | ModuleData::PowerCompletionDie { .. }
        | ModuleData::CrushDie { .. }
        | ModuleData::BridgeTower { .. } => !update,
        ModuleData::ClientOnly { name, .. } => !name.is_empty(),
        ModuleData::EjectPilot { .. } => !update,
        ModuleData::VeterancyGain { level, .. } => !update && usize::from(*level) < 4,
        ModuleData::OclUpdate { .. }
        | ModuleData::SpectreGunship { .. }
        | ModuleData::SpectreDeployment { .. }
        | ModuleData::HelixPortable { .. }
        | ModuleData::ParticleCannon { .. }
        | ModuleData::BaseRegenerate { .. }
        | ModuleData::Flammable { .. }
        | ModuleData::FireSpread { .. }
        | ModuleData::SpecialAbility { .. }
        | ModuleData::StickyBomb { .. }
        | ModuleData::BattlePlan { .. }
        | ModuleData::Slaved { .. }
        | ModuleData::FireWeaponUpdate { .. }
        | ModuleData::Stealth { .. }
        | ModuleData::StealthDetector { .. } => update,
        ModuleData::Poisoned { .. } => update,
        ModuleData::WaveGuide { data, .. } => {
            update
                && [
                    data.delay,
                    data.y_size,
                    data.spacing,
                    data.bend,
                    data.damage_radius,
                ]
                .iter()
                .all(|v| v.is_finite())
        }
        ModuleData::Countermeasures { data, .. } => {
            update
                && data.arc_angle.is_finite()
                && data.velocity_factor.is_finite()
                && data.evasion_rate.is_finite()
                && data.volleys.checked_mul(data.volley_size).is_some()
        }
        ModuleData::StructureCollapse { data, .. } => {
            update
                && data.delay[0] <= data.delay[1]
                && data.burst_delay[0] <= data.burst_delay[1]
                && [data.height, data.gravity, data.damping, data.shudder]
                    .iter()
                    .all(|v| v.is_finite())
        }
        ModuleData::StructureTopple { data, .. } => {
            update
                && data.delay[0] <= data.delay[1]
                && data.burst_delay[0] <= data.burst_delay[1]
                && [data.height, data.integrity, data.decay]
                    .iter()
                    .all(|v| v.is_finite())
        }
        ModuleData::Topple { data, .. } => {
            update
                && [
                    data.initial_velocity,
                    data.initial_accel,
                    data.bounce_velocity,
                ]
                .iter()
                .all(|v| v.is_finite())
        }
        ModuleData::PilotFindVehicle {
            scan_range,
            min_health,
            ..
        } => update && scan_range.is_finite() && min_health.is_finite(),
        ModuleData::SmartBombHoming {
            course_correction, ..
        } => update && course_correction.is_finite(),
        ModuleData::DynamicShroud { data, .. } => update && data.final_vision.is_finite(),
        ModuleData::BunkerBuster { .. } | ModuleData::PowerPlant { .. } => update,
        ModuleData::CleanupHazard { data, .. } => {
            update && data.weapon_slot < 3 && data.scan_range.is_finite() && data.scan_range >= 0.0
        }
        ModuleData::PointDefenseLaser { data, .. } => {
            update && data.scan_range.is_finite() && data.scan_frames <= 1_000_000
        }
        ModuleData::Parachute {
            free_fall_damage_percent,
            damage_percent,
            ..
        } => update && free_fall_damage_percent.is_finite() && damage_percent.is_finite(),
        ModuleData::Transport { data, .. } => update && data.slots >= 0,
        ModuleData::AutoDeposit { .. }
        | ModuleData::Checkpoint { .. }
        | ModuleData::AnimationSteering { .. }
        | ModuleData::EnemyNear { .. } => update,
        ModuleData::WarehouseCrippling { amount, .. } => update && amount.is_finite(),
        ModuleData::AutoHeal { data, .. } => {
            update && data.healing_delay >= 1 && data.radius.is_finite() && data.radius >= 0.0
        }
        ModuleData::Missile { data, .. } => {
            update
                && [
                    data.initial_velocity,
                    data.initial_distance,
                    data.dive_distance,
                    data.lock_distance,
                    data.close_enough,
                ]
                .iter()
                .all(|v| *v >= 0.0 && (v * v).is_finite())
                && data.fuel_lifetime < 1 << 30
                && data.ignition_delay < 1 << 30
                && data.kill_self_delay < 1 << 30
        }
        ModuleData::DiagnosticSleep { frames, .. } => update && (1..=1_000_000).contains(frames),
        ModuleData::Projectile { data, .. } => {
            update
                && data.max_lifespan > 0
                && [
                    data.first_height,
                    data.second_height,
                    data.first_percent_indent,
                    data.second_percent_indent,
                    data.adjust_per_frame,
                ]
                .iter()
                .all(|v| v.is_finite())
        }
        ModuleData::InactiveBody { .. } => !update,
        ModuleData::RepulsorHelper { vision, .. } => update && vision.is_finite(),
        ModuleData::TempWeaponBonus { .. }
        | ModuleData::Horde { .. }
        | ModuleData::GenerateMinefield { .. } => update,
        ModuleData::WeaponBonus { data, .. } => update && data.range.is_finite(),
        ModuleData::PropagandaTower { data, .. } => update && data.radius.is_finite(),
        ModuleData::GrantStealth { data, .. } => {
            update && data.grow_rate.is_finite() && data.final_radius.is_finite()
        }
        ModuleData::Minefield { data, .. } => update && data.virtual_mines > 0,
        ModuleData::ProjectileStream { .. } => update,
        ModuleData::Emp { data, .. } => update && data.radius.is_finite(),
        ModuleData::MissileLauncher { data, .. } => update && !data.power.is_empty(),
        ModuleData::NeutronBlast { data, .. } => update && data.radius.is_finite(),
        ModuleData::Hijacker { .. } => update,
        ModuleData::MobMember { data, .. } => update && data.catch_up.is_finite(),
        ModuleData::DemoTrap { data, .. } => update && data.range.is_finite(),
        ModuleData::CooldownOcl { data, .. } => update && data.slot < 3,
        ModuleData::Firestorm { data, .. } => {
            update
                && data.transition > 0
                && data.damage.is_finite()
                && data.damage_delay.is_finite()
        }
        ModuleData::NeutronMissile { data, .. } => {
            update && data.relative_speed.is_finite() && data.max_turn_rate.is_finite()
        }
        ModuleData::Overcharge { data, .. } => {
            update && data.drain.is_finite() && data.floor.is_finite()
        }
        ModuleData::Physics { .. }
        | ModuleData::Production { .. }
        | ModuleData::Dock { .. }
        | ModuleData::Lifetime { .. }
        | ModuleData::Deletion { .. }
        | ModuleData::Float { .. }
        | ModuleData::TensileFormation { .. }
        | ModuleData::Railroad { .. }
        | ModuleData::Bridge { .. }
        | ModuleData::FireWeaponWhenDamaged { .. }
        | ModuleData::CommandButtonHunt { .. }
        | ModuleData::FiringTracker { .. }
        | ModuleData::StatusDamageHelper { .. }
        | ModuleData::TechBuilding { .. }
        | ModuleData::ParkingPlace { .. }
        | ModuleData::AutoFindHealing { .. }
        | ModuleData::SpyVision { .. }
        | ModuleData::AssistedTargeting { .. } => update,
        ModuleData::OneShotSpawn { unit, .. } => update && !unit.is_empty(),
        ModuleData::Spawner { .. } | ModuleData::RebuildHole { .. } => update,
        ModuleData::LeafletDrop {
            delay,
            disabled,
            radius,
            ..
        } => update && *delay < 1 << 30 && *disabled < 1 << 30 && radius.is_finite(),
        ModuleData::HeightDie {
            target_height,
            initial_delay,
            ..
        } => update && *initial_delay < 1 << 30 && target_height.is_finite(),
        ModuleData::Stub { name, .. } | ModuleData::Delegated { name, .. } => !name.is_empty(),
    };
    let wakes = |steps: &[ConstructStep]| {
        steps.iter().any(|s| {
            matches!(
                s,
                ConstructStep::Wake { .. } | ConstructStep::WakeRandom { .. }
            )
        })
    };
    if !ok || m.data.tag().is_empty() || (wakes(&m.construct) && !update) || wakes(&m.created) {
        return Err(format!("invalid module {}", m.data.tag()));
    }
    Ok(())
}

fn half() -> f32 {
    0.5
}

#[cfg(test)]
mod selection_tests {
    use super::*;

    /// Source-derived GameLogicDispatch MSG_REMOVE_FROM_SELECTED_GROUP: a Shift click on
    /// a selected unit takes it out of the selection and keeps the rest.
    #[test]
    fn remove_from_selected_group_deselects_only_those_objects() {
        let unit = ThingTemplate {
            name: "unit".into(),
            kind_of: vec!["SELECTABLE".into()],
            ..Default::default()
        };
        let sphere = crate::partition::Geometry {
            shape: crate::partition::Shape::Sphere,
            small: true,
            major: 1.0,
            minor: 1.0,
        };
        let mut w = bonus::tests::world(
            vec![unit],
            &[sphere],
            &[("unit", [40.0, 40.0, 0.0]), ("unit", [60.0, 60.0, 0.0])],
        );
        let send = |w: &mut World, message| {
            w.dispatch(MessageRecord {
                tick: w.tick,
                player: 1,
                message,
            })
        };
        send(
            &mut w,
            Message::CreateSelectedGroup {
                new_group: true,
                objects: vec![1, 2],
            },
        );
        assert_eq!(w.selection(1), [1, 2]);
        send(
            &mut w,
            Message::RemoveFromSelectedGroup { objects: vec![1] },
        );
        assert_eq!(w.selection(1), [2]);
    }
}

#[cfg(test)]
mod equivalence_tests {
    use super::*;

    /// Source-derived ThingTemplate::isEquivalentTo: the Technical's chassis are
    /// reskins of chassis one and build variations of the Technical.
    #[test]
    fn technical_chassis_are_equivalent() {
        let t = |name: &str, from: Option<&str>, variations: &[&str]| ThingTemplate {
            name: name.into(),
            reskinned_from: from.map(Into::into),
            build_variations: variations.iter().map(|v| (*v).into()).collect(),
            ..Default::default()
        };
        let technical = t("Technical", None, &["ChassisOne", "ChassisTwo"]);
        let one = t("ChassisOne", None, &[]);
        let two = t("ChassisTwo", Some("ChassisOne"), &[]);
        let three = t("ChassisThree", Some("ChassisOne"), &[]);
        let ranger = t("Ranger", None, &[]);
        assert!(two.is_equivalent_to(&three));
        assert!(one.is_equivalent_to(&three));
        assert!(three.is_equivalent_to(&one));
        assert!(technical.is_equivalent_to(&two));
        assert!(two.is_equivalent_to(&technical));
        assert!(!ranger.is_equivalent_to(&one));
        assert!(!one.is_equivalent_to(&ranger));
    }
}
