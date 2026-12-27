//! Superweapon deliveries: the `DeliverPayload` nugget (`DeliverPayloadNugget::create`),
//! `DeliverPayloadAIUpdate`'s state machine, `ParachuteContain` and weapons fired by name
//! (`WeaponStore::createAndFireTempWeapon`). See docs/AIRCRAFT.md#payload-delivery.
//! The transport flies on its own AI, locomotor and physics: the delivery machine
//! only gives it move orders.
use super::projectile::Blast;
use super::*;
use crate::ocl::Delivery;
use crate::projectile as proj;
use std::f32::consts::PI;

/// `DeliverPayloadStateMachine`'s states.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
enum State {
    Approach,
    Delivering,
    ConsiderNewApproach,
    RecoverFromOffMap {
        reenter: u32,
    },
    HeadOffMap,
    CleanUp,
    /// The machine has exited (after CLEAN_UP).
    Done,
}
/// A state's update or onEnter result.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    Continue,
    Success,
    Failure,
}

/// One transport's `DeliverPayloadAIUpdate`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Flight {
    data: Arc<Delivery>,
    move_to: [f32; 3],
    target: [f32; 3],
    state: State,
    drop_delay_left: u32,
    visible_delivered: i32,
    /// ConsiderNewApproachState::m_numberEntriesToState.
    attempts: i32,
    previous_distance_squared: f32,
    dive: Dive,
    /// `m_acceptingCommands`: HeadOffMapState refuses later AI commands.
    pub(super) accepting: bool,
    /// HeadOffMapState's facingDirectionUponDelivery.
    facing: [f32; 3],
}
/// DeliverPayloadAIUpdate's m_diveState.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
enum Dive {
    Pre,
    Diving,
    Post,
}
/// ParachuteContainModuleData, with the canopy's pristine PARA_COG and PARA_ATTCH.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParachuteData {
    pub open_distance: f32,
    pub low_altitude_damping: f32,
    #[serde(default)]
    pub cog: [f32; 3],
    #[serde(default)]
    pub attach: [f32; 3],
    /// OpenContain's AllowInsideKindOf and ForbidInsideKindOf.
    #[serde(default)]
    pub allow_inside: Vec<String>,
    #[serde(default)]
    pub forbid_inside: Vec<String>,
}
/// One `ParachuteContain`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Parachute {
    pub(super) rider: u32,
    start_z: Option<f32>,
    pub(super) opened: bool,
    /// The sway spring (m_pitch, m_roll and their rates).
    pitch: f32,
    roll: f32,
    pitch_rate: f32,
    roll_rate: f32,
    /// setOverrideDestination (ParachuteDirectly).
    pub(super) landing: Option<[f32; 3]>,
}
impl Parachute {
    /// The constructor's random PitchRateMax/RollRateMax rates.
    pub(super) fn new(rider: u32, rates: [f32; 2]) -> Self {
        Self {
            rider,
            start_z: None,
            opened: false,
            pitch: 0.0,
            roll: 0.0,
            pitch_rate: rates[0],
            roll_rate: rates[1],
            landing: None,
        }
    }
}
/// A weapon fired by name; the host prepares every stock definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TempWeapon {
    /// ProjectileObject: fired as a shell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projectile: Option<String>,
    /// The projectile firing data, as a slot weapon has it, for a shell that flies
    /// as a DumbProjectileBehavior or MissileAIUpdate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shell: Option<crate::projectile::Weapon>,
    /// FireOCL: created at the firing object.
    /// FireOCL/VeterancyFireOCL per veterancy level.
    #[serde(default)]
    pub fire_ocl: [Option<String>; 4],
    pub damage: f32,
    pub damage_type: crate::damage_types::DamageType,
    pub death_type: String,
    pub primary_radius: f32,
    pub secondary_radius: f32,
    pub secondary_damage: f32,
    /// ShockWaveAmount, ShockWaveRadius and ShockWaveTaperOff, with a positive amount.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shock: Option<[f32; 3]>,
    pub affects: u32,
    pub delay_frames: u32,
    /// Shots between `reload_frames` waits.
    pub clip_size: u32,
    pub reload_frames: u32,
    #[serde(default)]
    pub attack_range: f32,
    /// The WeaponBonus lines (ExtraBonus) that `computeBonus` appends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bonus: Option<crate::veterancy::BonusSet>,
    /// `WEAPON_ANTI_*` bits.
    #[serde(default)]
    pub anti: u32,
}
/// A temp weapon to fire at the end of the frame's updates.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct PendingBlast {
    weapon: String,
    source: u32,
    player: u32,
    position: [f32; 3],
    /// `fireWeapon(source, victim)`: the blast's primary victim.
    primary: Option<u32>,
}
/// `ParticleUplinkCannonUpdateModuleData`, in frames.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CannonData {
    pub power: String,
    #[serde(default)]
    pub begin_charge: u32,
    #[serde(default)]
    pub raise_antenna: u32,
    #[serde(default)]
    pub ready_delay: u32,
    pub firing: u32,
    pub travel: u32,
    pub grow: u32,
    pub damage_per_second: f32,
    pub pulses: u32,
    pub damage_type: crate::damage_types::DamageType,
    pub death_type: String,
    pub radius: f32,
    pub swath_distance: f32,
    pub swath_amplitude: f32,
    pub remnant: Option<String>,
    /// ManualDrivingSpeed and ManualFastDrivingSpeed (per second) and
    /// DoubleClickToFastDriveDelay (frames).
    #[serde(default)]
    pub driving_speed: f32,
    #[serde(default)]
    pub fast_driving_speed: f32,
    #[serde(default)]
    pub double_click_delay: u32,
    /// TotalScorchMarks and RevealRange: at each scorch mark the owner gets a look
    /// at the beam's position.
    #[serde(default)]
    pub scorch_marks: u32,
    #[serde(default)]
    pub reveal_range: f32,
}
impl CannonData {
    /// LaserUpdate's WidthGrowTime growth and decay, evaluated by the simulation.
    pub fn damage_radius(&self, age: u32) -> f32 {
        let scale = if self.grow == 0 {
            1.0
        } else if age >= self.firing {
            (self.firing + self.grow).saturating_sub(age) as f32 / self.grow as f32
        } else {
            (age as f32 / self.grow as f32).min(1.0)
        };
        self.radius * scale
    }
}
/// ParticleUplinkCannonUpdate's logical status for client effects and sound.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum CannonStatus {
    #[default]
    Idle,
    Charging,
    Preparing,
    AlmostReady,
    Ready,
    Firing,
    Postfire,
    Packing,
}
/// One firing: frames of the beam's life, its aim and current ground point.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Beam {
    pub target: [f32; 3],
    pub birth: u32,
    pub death: u32,
    pub next_pulse: u32,
    pub pulses: u32,
    pub current: [f32; 3],
    /// `m_manualTargetMode`: a player drives the beam toward this destination.
    pub driving: Option<Driving>,
    /// `m_scorchMarksMade` and `m_nextScorchMarkFrame`.
    #[serde(default)]
    pub scorches: u32,
    #[serde(default)]
    pub next_scorch: u32,
}
/// A player-driven beam's `m_overrideTargetDestination` and its last two
/// driving-click frames; a script's beam follows a waypoint path instead
/// (`m_scriptedWaypointMode`, `m_nextDestWaypointID`).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Driving {
    pub destination: [f32; 3],
    pub last_click: u32,
    pub second_last_click: u32,
    #[serde(default)]
    pub waypoint: Option<usize>,
}
/// `FlammableUpdateModuleData`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FlameData {
    pub burned_delay: u32,
    pub aflame_duration: u32,
    pub damage_delay: u32,
    pub damage_amount: i32,
    pub limit: f32,
    pub expiration: u32,
}
/// `FireSpreadUpdateModuleData`, delays in frames.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FireSpreadData {
    pub embers: Option<String>,
    pub min_delay: u32,
    pub max_delay: u32,
    pub range: f32,
}
/// `FlammableStatusType` and the frames around it; `burned` is OBJECT_STATUS_BURNED.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FlameState {
    pub aflame: bool,
    pub burned: bool,
    pub aflame_end: u32,
    pub burned_end: u32,
    pub damage_end: u32,
    /// `m_flameDamageLimit` used so far.
    pub taken: f32,
    pub last_damage: u32,
    /// FireSpreadUpdate's wake frame while aflame (0: asleep).
    pub spread_at: u32,
}
/// One `CrateCollide`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CrateData {
    pub kind: CrateKind,
    pub required: Vec<String>,
    pub forbidden: Vec<String>,
    pub building_pickup: bool,
    pub forbid_owner: bool,
    /// PickupScience the picker's player must have.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub science: Option<String>,
    /// HumanOnly: only a PLAYER_HUMAN picker (a mission crate).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub human_only: bool,
    /// ExecuteFX, played at the picker (`doFXObj`) when the crate is spent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execute_fx: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum CrateKind {
    /// MoneyCrateCollide: MoneyProvided, plus its UpgradedBoost with the upgrade.
    Money {
        money: u32,
        boost: Option<(String, u32)>,
    },
    /// HealCrateCollide: every object of the picker's player heals fully.
    Heal,
    /// UnitCrateCollide: UnitCount objects of UnitName for the picker's player.
    Unit { unit: String, count: u32 },
    /// SalvageCrateCollide (a SALVAGER picks it up): an armor upgrade, else a weapon
    /// upgrade by WeaponChance, else a level by LevelChance, else MinMoney..MaxMoney.
    Salvage {
        weapon: f32,
        level: f32,
        money: [i32; 2],
    },
    /// VeterancyCrateCollide: the picker gains a level, or (`AddsOwnerVeterancy`) the
    /// crate's own levels; `IsPilot` limits it to its player's ground vehicles.
    Veterancy { owner_levels: bool, pilot: bool },
    /// The Saboteur's `Sabotage*CrateCollide` modules against an enemy building:
    /// `frames` is SabotagePowerDuration or SabotageDuration, `steal` StealCashAmount.
    Sabotage {
        victim: SabotageVictim,
        frames: u32,
        steal: u32,
    },
    /// ConvertToCarBombCrateCollide: the Terrorist makes the vehicle a car bomb,
    /// playing `FXList` on it.
    CarBomb { fx: Option<String> },
    /// ConvertToHijackedVehicleCrateCollide: the Hijacker steals the enemy vehicle.
    Hijack,
}
/// Which `Sabotage*CrateCollide` and so which buildings it takes.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SabotageVictim {
    /// FS_POWER: the player's power is gone for `frames`.
    PowerPlant,
    /// COMMANDCENTER: its special powers restart their recharge.
    CommandCenter,
    /// FS_SUPERWEAPON or FS_STRATEGY_CENTER: the same.
    Superweapon,
    /// FS_SUPPLY_CENTER: `steal` of the owner's money moves to the saboteur's.
    SupplyCenter,
    /// FS_BARRACKS, FS_WARFACTORY or FS_AIRFIELD (no carrier): hacked for `frames`.
    MilitaryFactory,
    /// FS_FAKE: destroyed.
    FakeBuilding,
    /// FS_INTERNET_CENTER: hacked with its hackers, and every one of the owner's
    /// Internet Centers loses its spy vision, for `frames`.
    InternetCenter,
}
impl SabotageVictim {
    /// The kind test of each module's `isValidToExecute`.
    pub fn takes(self, t: &ThingTemplate) -> bool {
        match self {
            Self::PowerPlant => t.is_kind_of("FS_POWER"),
            Self::CommandCenter => t.is_kind_of("COMMANDCENTER"),
            Self::Superweapon => {
                t.is_kind_of("FS_SUPERWEAPON") || t.is_kind_of("FS_STRATEGY_CENTER")
            }
            Self::SupplyCenter => t.is_kind_of("FS_SUPPLY_CENTER"),
            Self::MilitaryFactory => {
                !t.is_kind_of("AIRCRAFT_CARRIER")
                    && ["FS_BARRACKS", "FS_WARFACTORY", "FS_AIRFIELD"]
                        .iter()
                        .any(|k| t.is_kind_of(k))
            }
            Self::FakeBuilding => t.is_kind_of("FS_FAKE"),
            Self::InternetCenter => t.is_kind_of("FS_INTERNET_CENTER"),
        }
    }
}
/// `LEVEL_LAST` (heroic).
const LEVEL_LAST: usize = 3;
/// ParachuteContain::update damps the sway from this height above the terrain.
const ALTITUDE_DAMP_START: f32 = 20.0;

impl World {
    pub fn enable_temp_weapons(
        &mut self,
        weapons: BTreeMap<String, TempWeapon>,
    ) -> Result<(), String> {
        if self.tick != 0 || !self.retained.temp_weapons.is_empty() {
            return Err("temp weapons must be prepared once before simulation".into());
        }
        let mut identity = Crc::default();
        identity.update(&self.config_crc.to_le_bytes());
        identity.update(b"temp-weapons-v1");
        identity.update(&serde_json::to_vec(&weapons).map_err(|e| e.to_string())?);
        self.config_crc = identity.value();
        self.retained.temp_weapons = Arc::new(weapons);
        Ok(())
    }
    /// `ActiveBody::internalAddSubdualDamage` and `onSubdualChange`: an object whose
    /// maximum health is not above its subdual damage is DISABLED_SUBDUED. Then
    /// `notifySubdualDamage`: the helper's heal countdown restarts at the body's
    /// SubdualDamageHealRate and the drawable gains TINT_STATUS_GAINING_SUBDUAL_DAMAGE.
    pub(super) fn subdual_hit(
        &mut self,
        j: usize,
        damage: f32,
        damage_type: crate::damage_types::DamageType,
    ) -> Hit {
        let projectile =
            self.templates[self.objects[j].as_ref().unwrap().template].is_kind_of("PROJECTILE");
        let o = self.objects[j].as_mut().unwrap();
        let body = o.modules.iter().find_map(|m| match m {
            ModuleData::ActiveBody { subdual, .. } => *subdual,
            _ => None,
        });
        if let Some((cap, rate, _)) = body
            && damage > 0.0
        {
            let was = o.max_health <= o.subdual_damage;
            o.subdual_damage = (o.subdual_damage + damage).min(cap);
            let now = o.max_health <= o.subdual_damage;
            // onSubdualChange: a projectile is never DISABLED_SUBDUED; it is jammed.
            if projectile {
                if now && !was {
                    let id = o.actor.id;
                    self.missile_jammed(id);
                }
            } else {
                if now != was {
                    self.power_disable_sound(j, super::emp::PowerDisable::Subdued, now);
                }
                let o = self.objects[j].as_mut().unwrap();
                o.subdued = now;
                let id = o.actor.id;
                self.sync_disabled_edge(j);
                if now != was {
                    self.carry_subdued(j, now);
                }
                // onSubdualChange: a newly subdued container idles its passengers.
                if now && !was {
                    for rider in self.riders(id) {
                        // A hacker packs up first (HackInternetAIUpdate::aiDoCommand).
                        if !self.hack_gate(rider, CommandSource::Ai, JetCommand::Idle) {
                            self.idle_object(rider);
                        }
                    }
                }
            }
            let o = self.objects[j].as_mut().unwrap();
            o.subdual_countdown = rate;
            o.gaining_subdual = true;
            let id = o.actor.id;
            if !self.subdual_healing.contains(&id) {
                self.subdual_healing.push(id);
            }
        }
        let o = self.objects[j].as_ref().unwrap();
        Hit {
            damage_type,
            requested: damage,
            damage: 0.0,
            before: o.actor.health,
            health: o.actor.health,
            maximum: o.max_health,
            died: false,
        }
    }
    /// SubdualDamageHelper::update: SubdualDamageHealRate frames after the last hit,
    /// and every rate frames after that, the body takes SubdualDamageHealAmount of
    /// negative DAMAGE_SUBDUAL_UNRESISTABLE (unclamped below, as in the original),
    /// which clears the subdual tint; it sleeps once no subdual damage is left.
    pub(super) fn update_subdual_healing(&mut self) {
        for id in std::mem::take(&mut self.subdual_healing) {
            let Some(index) = self.index(id) else {
                continue;
            };
            let o = self.objects[index].as_mut().unwrap();
            let Some((_, rate, amount)) = o.modules.iter().find_map(|m| match m {
                ModuleData::ActiveBody { subdual, .. } => *subdual,
                _ => None,
            }) else {
                continue;
            };
            let projectile = self.templates[o.template].is_kind_of("PROJECTILE");
            o.subdual_countdown = o.subdual_countdown.saturating_sub(1);
            if o.subdual_countdown == 0 {
                o.subdual_countdown = rate;
                o.subdual_damage -= amount;
                let was = o.subdued;
                let subdued = !projectile && o.max_health <= o.subdual_damage;
                if subdued != was {
                    self.power_disable_sound(index, super::emp::PowerDisable::Subdued, subdued);
                }
                let o = self.objects[index].as_mut().unwrap();
                o.subdued = subdued;
                o.gaining_subdual = false;
                let now = o.subdued;
                if now != was {
                    self.carry_subdued(index, now);
                }
                let o = self.objects[index].as_mut().unwrap();
                // onSubdualChange (patch 1.01): a recovered internet center sends
                // its hackers back to hacking.
                if was && !o.subdued && self.templates[o.template].is_kind_of("FS_INTERNET_CENTER")
                {
                    for rider in self.riders(id) {
                        if self.kind(rider, "MONEY_HACKER") {
                            self.hack_internet(rider, CommandSource::Ai);
                        }
                    }
                }
            }
            let o = self.objects[index].as_mut().unwrap();
            if o.subdual_damage > 0.0 {
                self.subdual_healing.push(id);
            }
        }
    }
    /// onSubdualChange's setDisabled / clearDisabled(DISABLED_SUBDUED), a FOREVER
    /// type: the rider and weapon spawns are subdued and released with the body.
    fn carry_subdued(&mut self, index: usize, subdued: bool) {
        self.disable_dependents(index, subdued, move |w, i| {
            w.objects[i].as_mut().unwrap().subdued = subdued;
            w.sync_disabled_edge(i);
            w.carry_subdued(i, subdued);
        });
    }
    /// `SquishCollide::onCollide`: a crusher that is not the victim's ally, whose geometry
    /// reaches the victim's center and which is moving toward it, kills it.
    pub(super) fn squish_collide(&mut self, id: u32, crusher: u32, emit: &mut impl FnMut(Event)) {
        let (Some(j), Some(k)) = (self.index(id), self.index(crusher)) else {
            return;
        };
        let (me, other) = (
            self.objects[j].as_ref().unwrap(),
            self.objects[k].as_ref().unwrap(),
        );
        // A victim busy with its crusher as goal is not crushed while hijacking it or
        // placing TNT on it.
        if me.ai.as_ref().and_then(|a| a.goal_object()) == Some(crusher)
            && (me
                .modules
                .iter()
                .any(|m| matches!(m, ModuleData::Hijacker { .. }))
                || self.placing_tnt(me))
        {
            return;
        }
        let crushes = self
            .retained
            .move_specs
            .get(other.template)
            .and_then(|s| s.as_ref())
            .is_some_and(|s| s.crusher);
        // Whether the crusher considers the victim an ally (not the usual direction).
        if !crushes
            || self.allied(other, me)
            || Self::effectively_dead(me)
            || Self::effectively_dead(other)
            || !me.modules.iter().any(|m| {
                matches!(
                    m,
                    ModuleData::Delegated {
                        role: Delegate::SquishCollide,
                        ..
                    }
                )
            })
        {
            return;
        }
        let Some(e) = self.partition.as_ref().and_then(|p| p.entry(crusher)) else {
            return;
        };
        let (dx, dy) = (
            me.position[0] - other.position[0],
            me.position[1] - other.position[1],
        );
        // The victim counts as a 1.0 radius point against the crusher's geometry.
        let (c, s) = (
            rgenerals_compat::numeric::cos(e.angle),
            rgenerals_compat::numeric::sin(e.angle),
        );
        let (fwd, side) = (dx * c + dy * s, -dx * s + dy * c);
        let hit = if e.geometry.shape == crate::partition::Shape::Box {
            fwd.abs() <= e.geometry.major + 1.0 && side.abs() <= e.geometry.minor + 1.0
        } else {
            rgenerals_compat::numeric::hypot(dx, dy) <= e.geometry.major + 1.0
        };
        if !hit {
            return;
        }
        let Some(velocity) = self
            .physics
            .get(&crusher)
            .map(|(_, p)| p.snapshot().velocity)
        else {
            return;
        };
        if dx * velocity[0] + dy * velocity[1] <= 0.0 {
            return;
        }
        if let Some(hit) = self.hit(j, 1_000_000.0, crate::damage_types::DamageType::Crush) {
            self.finish_hit(crusher, j, hit, "CRUSHED", emit);
        }
        // friend_setUndetectedDefector(FALSE): the secret is out.
        if let Some(o) = self.objects[j].as_mut() {
            o.defector_until = 0;
        }
    }
    /// `FlammableUpdate::onDamage` and `tryToIgnite`.
    pub(super) fn flammable_on_damage(&mut self, j: usize, damage: f32) {
        let now = self.tick;
        let o = self.objects[j].as_mut().unwrap();
        let Some(data) = o.modules.iter().find_map(|m| match m {
            ModuleData::Flammable { data, .. } => Some(*data),
            _ => None,
        }) else {
            return;
        };
        if now.saturating_sub(data.expiration) > o.flame.last_damage {
            o.flame.taken = 0.0;
        }
        o.flame.last_damage = now;
        if o.flame.aflame || o.flame.burned {
            return;
        }
        o.flame.taken += damage;
        if o.flame.taken < data.limit {
            return;
        }
        self.try_to_ignite(j, data);
    }
    /// `FlammableUpdate::tryToIgnite` for an object that is not aflame or burned, with
    /// `FireSpreadUpdate::startFireSpreading`.
    fn try_to_ignite(&mut self, j: usize, data: FlameData) {
        let now = self.tick;
        let spread = self.objects[j]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .find_map(|m| match m {
                ModuleData::FireSpread { data, .. } => Some((data.min_delay, data.max_delay)),
                _ => None,
            });
        let spread_at = spread.map_or(0, |(lo, hi)| now + self.spread_delay(lo, hi));
        let o = self.objects[j].as_mut().unwrap();
        o.flame.spread_at = spread_at;
        o.flame.aflame = true;
        o.flame.aflame_end = now + data.aflame_duration;
        o.flame.burned_end = if data.burned_delay > 0 {
            now + data.burned_delay
        } else {
            0
        };
        o.flame.damage_end = if data.damage_delay > 0 {
            now + data.damage_delay
        } else {
            0
        };
        let id = o.actor.id;
        if !self.burning.contains(&id) {
            self.burning.push(id);
        }
        // FlammableUpdate::startBurningSound.
        let source = SoundSource::module("FlammableUpdate", "BurningSoundName");
        self.sound_loop(id, source, true);
    }
    /// `FlammableUpdate::update`: burn on a timer, mark burned, go out.
    pub(super) fn update_flames(&mut self, emit: &mut impl FnMut(Event)) {
        let now = self.tick;
        for id in std::mem::take(&mut self.burning) {
            let Some(j) = self.index(id) else { continue };
            let o = self.objects[j].as_mut().unwrap();
            let Some(data) = o.modules.iter().find_map(|m| match m {
                ModuleData::Flammable { data, .. } => Some(*data),
                _ => None,
            }) else {
                continue;
            };
            // doAflameDamage comes first, while the object is still aflame, so its own
            // flame damage never relights it.
            if o.flame.damage_end != 0 && now >= o.flame.damage_end {
                o.flame.damage_end = now + data.damage_delay;
                if let Some(hit) = self.hit(
                    j,
                    data.damage_amount as f32,
                    crate::damage_types::DamageType::Flame,
                ) {
                    self.finish_hit(id, j, hit, "BURNED", emit);
                }
            }
            let Some(j) = self.index(id) else { continue };
            let o = self.objects[j].as_mut().unwrap();
            if o.flame.burned_end != 0 && now >= o.flame.burned_end {
                o.flame.burned = true;
            }
            if now >= o.flame.aflame_end {
                o.flame.aflame = false;
                let source = SoundSource::module("FlammableUpdate", "BurningSoundName");
                self.sound_loop(id, source, false);
            } else {
                self.burning.push(id);
            }
            self.update_fire_spread(id);
        }
    }
    /// `FireSpreadUpdate::calcNextSpreadDelay`.
    fn spread_delay(&mut self, lo: u32, hi: u32) -> u32 {
        (self.random.logic.int(lo as i32, hi as i32) as u32).max(1)
    }
    /// `FireSpreadUpdate::update` at its wake frame: while aflame, drop embers and light
    /// the closest flammable object (3D center distance) that would ignite.
    fn update_fire_spread(&mut self, id: u32) {
        let Some(j) = self.index(id) else { return };
        let o = self.objects[j].as_ref().unwrap();
        if o.flame.spread_at == 0 || self.tick < o.flame.spread_at {
            return;
        }
        let Some(data) = o.modules.iter().find_map(|m| match m {
            ModuleData::FireSpread { data, .. } => Some(data.clone()),
            _ => None,
        }) else {
            return;
        };
        if !o.flame.aflame {
            self.objects[j].as_mut().unwrap().flame.spread_at = 0;
            return; // not on fire -- sleep forever
        }
        if let Some(embers) = &data.embers {
            self.create_ocl(embers, id);
        }
        if data.range != 0.0 {
            let center = |w: &World, o: &Object| {
                let mut p = o.position;
                p[2] += w.attack_geometry.get(o.template).map_or(0.0, |g| g.1);
                p
            };
            let me = center(self, self.objects[j].as_ref().unwrap());
            let mut best: Option<(f32, usize, FlameData)> = None;
            for (k, other) in self.objects.iter().enumerate() {
                let Some(other) = other else { continue };
                if k == j
                    || other.contained_by.is_some()
                    || other.flame.aflame
                    || other.flame.burned
                {
                    continue;
                }
                let Some(flame) = other.modules.iter().find_map(|m| match m {
                    ModuleData::Flammable { data, .. } => Some(*data),
                    _ => None,
                }) else {
                    continue;
                };
                let p = center(self, other);
                let d = (p[0] - me[0]).powi(2) + (p[1] - me[1]).powi(2) + (p[2] - me[2]).powi(2);
                if d <= data.range * data.range && best.is_none_or(|b| d < b.0) {
                    best = Some((d, k, flame));
                }
            }
            if let Some((_, k, flame)) = best {
                self.try_to_ignite(k, flame);
            }
        }
        let next = self.tick + self.spread_delay(data.min_delay, data.max_delay);
        if let Some(o) = self.objects[j].as_mut() {
            o.flame.spread_at = next;
        }
    }
    /// `BaseRegenerateUpdate::update` (three frames at a time); damage within the delay
    /// holds it (its onDamage sleep).
    pub(super) fn update_base_regenerate(&mut self, index: usize, rate: f32, delay: u32) -> u32 {
        const HEAL_RATE: u32 = 3;
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        if self.under_construction_site(id) || Self::effectively_dead(o) {
            return HEAL_RATE;
        }
        // A structure being sold stops for good.
        if o.sold {
            return SLEEP_FOREVER;
        }
        if o.last_damage_source.is_some() && now < o.last_damage_frame + delay {
            return HEAL_RATE;
        }
        let o = self.objects[index].as_mut().unwrap();
        if o.actor.health < o.max_health {
            let (before, maximum) = (o.actor.health, o.max_health);
            let amount = HEAL_RATE as f32 * o.max_health * rate;
            o.actor.health = (o.actor.health + amount).min(o.max_health);
            // BaseRegenerateUpdate's attemptHealing.
            o.last_healing_frame = now;
            self.body_state_changed(index, before, maximum);
        }
        HEAL_RATE
    }
    /// ParticleUplinkCannonUpdate presentation state; this never accepts client input.
    pub fn particle_cannon_state(&self, id: u32) -> Option<(CannonStatus, Option<Beam>)> {
        let o = self.object(id)?;
        o.modules
            .iter()
            .any(|m| matches!(m, ModuleData::ParticleCannon { .. }))
            .then_some((o.cannon_status, o.beam))
    }
    /// Beam ground points in flight, for the game client.
    pub fn beams(&self) -> Vec<[f32; 3]> {
        self.objects()
            .filter_map(|o| o.beam.filter(|b| self.tick >= b.birth).map(|b| b.current))
            .collect()
    }
    /// Position of the orbital laser drawable that owns the beam sound.
    pub fn particle_beam_position(&self, id: u32) -> Option<[f32; 3]> {
        let b = self.object(id)?.beam?;
        (self.tick >= b.birth && self.tick < b.death).then_some(b.current)
    }
    /// `initiateIntentToDoSpecialPower` for the Particle Cannon.
    pub(super) fn fire_particle_cannon(&mut self, index: usize, target: [f32; 3]) {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let Some(data) = o.modules.iter().find_map(|m| match m {
            ModuleData::ParticleCannon { data, .. } => Some(data),
            _ => None,
        }) else {
            return;
        };
        let birth = now + data.travel;
        let death = birth + data.firing + data.grow;
        self.objects[index].as_mut().unwrap().beam = Some(Beam {
            target,
            birth,
            death,
            next_pulse: birth,
            pulses: 0,
            current: target,
            driving: None,
            scorches: 0,
            next_scorch: birth,
        });
    }
    /// `initiateIntentToDoSpecialPower` without COMMAND_FIRED_BY_SCRIPT: a human
    /// player's beam fired this frame is driven manually from its target.
    pub(super) fn drive_particle_beam(&mut self, id: u32) {
        let now = self.tick;
        let Some(index) = self.index(id) else { return };
        let o = self.objects[index].as_mut().unwrap();
        let Some(beam) = &mut o.beam else { return };
        let started = o.modules.iter().any(|m| {
            matches!(m, ModuleData::ParticleCannon { data, .. } if beam.birth == now + data.travel)
        });
        if started && beam.driving.is_none() {
            beam.driving = Some(Driving {
                destination: beam.target,
                last_click: 0,
                second_last_click: 0,
                waypoint: None,
            });
        }
    }
    /// `doesSpecialPowerHaveOverridableDestinationActive`: PREFIRE, FIRING or POSTFIRE.
    pub(super) fn particle_beam_overridable(&self, id: u32) -> Option<String> {
        let o = self.object(id)?;
        let data = o.modules.iter().find_map(|m| match m {
            ModuleData::ParticleCannon { data, .. } => Some(data),
            _ => None,
        })?;
        matches!(
            o.cannon_status,
            CannonStatus::Firing | CannonStatus::Postfire
        )
        .then(|| data.power.clone())
    }
    /// `ParticleUplinkCannonUpdate::setSpecialPowerOverridableDestination`.
    pub(super) fn override_particle_beam(&mut self, id: u32, at: [f32; 3]) {
        let now = self.tick;
        let Some(index) = self.index(id) else { return };
        let o = self.objects[index].as_mut().unwrap();
        if o.disabled(now) {
            return;
        }
        if let Some(beam) = &mut o.beam {
            let last = beam.driving.map_or(0, |d| d.last_click);
            beam.driving = Some(Driving {
                destination: at,
                last_click: now,
                second_last_click: last,
                waypoint: None,
            });
        }
    }
    /// `initiateIntentToDoSpecialPower` fired by a script along a waypoint path: the
    /// beam starts at the waypoint and drives at its fast speed toward a random
    /// link, and on from each waypoint it reaches.
    pub(super) fn fire_particle_cannon_on_path(&mut self, index: usize, waypoint: usize) {
        let at = self.waypoint_location(waypoint);
        self.fire_particle_cannon(index, at);
        let next = self.random_waypoint_link(waypoint);
        let destination = next.map_or(at, |w| self.waypoint_location(w));
        if let Some(beam) = &mut self.objects[index].as_mut().unwrap().beam {
            beam.driving = Some(Driving {
                destination,
                last_click: 0,
                second_last_click: 0,
                waypoint: Some(next.unwrap_or(waypoint)),
            });
        }
    }
    /// `way->getLink(GameLogicRandomValue(0, linkCount - 1))`.
    fn random_waypoint_link(&mut self, waypoint: usize) -> Option<usize> {
        let links = self.waypoints[waypoint].links.clone();
        let which = self.random.logic.int(0, links.len() as i32 - 1);
        links.get(which as usize).copied()
    }
    /// The beam's swath across its target and the damage pulses
    /// (`ParticleUplinkCannonUpdate::update`).
    pub(super) fn update_beams(&mut self, emit: &mut impl FnMut(Event)) {
        self.update_cannon_sounds();
        let now = self.tick;
        let firing: Vec<usize> = (0..self.objects.len())
            .filter(|&i| self.objects[i].as_ref().is_some_and(|o| o.beam.is_some()))
            .collect();
        for index in firing {
            let o = self.objects[index].as_ref().unwrap();
            let (id, player, position) = (o.actor.id, o.actor.player, o.position);
            let mut beam = o.beam.unwrap();
            let data = o.modules.iter().find_map(|m| match m {
                ModuleData::ParticleCannon { data, .. } => Some(data.clone()),
                _ => None,
            });
            let Some(data) = data else { continue };
            if now >= beam.death || Self::effectively_dead(o) || o.subdued || o.underpowered {
                self.objects[index].as_mut().unwrap().beam = None;
                continue;
            }
            if now < beam.birth {
                continue;
            }
            let (x, y) = if let Some(d) = beam.driving {
                // Manual driving: toward the destination at ManualDrivingSpeed, or
                // ManualFastDrivingSpeed after a double click (always on a script's
                // path), never overshooting.
                let fast = d.waypoint.is_some()
                    || d.last_click.wrapping_sub(d.second_last_click) < data.double_click_delay;
                let mut speed = if fast {
                    data.fast_driving_speed
                } else {
                    data.driving_speed
                } / 30.0;
                let v = [
                    d.destination[0] - beam.current[0],
                    d.destination[1] - beam.current[1],
                    d.destination[2] - beam.current[2],
                ];
                let distance = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                if distance < speed {
                    speed = distance;
                    // A scripted beam heads on to a random link of the waypoint.
                    if let Some(w) = d.waypoint
                        && let Some(next) = self.random_waypoint_link(w)
                    {
                        let destination = self.waypoint_location(next);
                        beam.driving = Some(Driving {
                            destination,
                            waypoint: Some(next),
                            ..d
                        });
                    }
                }
                let scale = if distance > 0.0 {
                    speed / distance
                } else {
                    0.0
                };
                (
                    beam.current[0] + v[0] * scale,
                    beam.current[1] + v[1] * scale,
                )
            } else {
                let factor = (now - beam.birth) as f32 / (beam.death - beam.birth) as f32;
                let along = factor * data.swath_distance - data.swath_distance * 0.5;
                let across =
                    rgenerals_compat::numeric::sin((factor * 2.0 * PI) - PI) * data.swath_amplitude;
                let (dx, dy) = (beam.target[0] - position[0], beam.target[1] - position[1]);
                let length = rgenerals_compat::numeric::hypot(dx, dy).max(1.0);
                let (ux, uy) = (dx / length, dy / length);
                (
                    beam.target[0] + ux * along - uy * across,
                    beam.target[1] + uy * along + ux * across,
                )
            };
            beam.current = [x, y, self.ground_height_clamped([x, y, 0.0])];
            // Each scorch mark (its scorch and GroundHitFX are the game client's) also
            // reveals the beam's position to its owner: doShroudReveal then
            // undoShroudReveal, which leaves the cells fogged.
            if beam.next_scorch <= now {
                beam.scorches += 1;
                let next = beam.scorches as f32 / data.scorch_marks as f32;
                beam.next_scorch = beam.birth + (next * (beam.death - beam.birth) as f32) as u32;
                if let Some(shroud) = &mut self.shroud {
                    shroud.reveal([x, y], data.reveal_range, &[player]);
                    shroud.undo_reveal([x, y], data.reveal_range, &[player]);
                }
            }
            if beam.next_pulse <= now {
                beam.pulses += 1;
                let per_pulse =
                    data.firing as f32 / 30.0 * data.damage_per_second / data.pulses.max(1) as f32;
                let squared = data.damage_radius(now - beam.birth).powi(2);
                let victims: Vec<usize> = (0..self.objects.len())
                    .filter(|&i| {
                        self.objects[i].as_ref().is_some_and(|v| {
                            let (vx, vy) = (v.position[0] - x, v.position[1] - y);
                            v.has_body
                                && !Self::effectively_dead(v)
                                && v.contained_by.is_none()
                                && vx * vx + vy * vy <= squared
                        })
                    })
                    .collect();
                for j in victims {
                    if let Some((j, hit)) = self.hit_from(id, j, per_pulse, data.damage_type) {
                        self.finish_hit(id, j, hit, &data.death_type, emit);
                    }
                }
                if let Some(remnant) = &data.remnant {
                    let _ = self.new_payload_object(remnant, player, beam.current, 0.0);
                }
                let next = beam.pulses as f32 / data.pulses.max(1) as f32;
                beam.next_pulse = beam.birth + (next * (beam.death - beam.birth) as f32) as u32;
            }
            if let Some(o) = self.objects[index].as_mut() {
                o.beam = Some(beam);
            }
        }
    }
    /// `setLogicalStatus` and the orbital laser's birth/decay audio call sites.
    fn update_cannon_sounds(&mut self) {
        use CannonStatus::*;
        const M: &str = "ParticleUplinkCannonUpdate";
        const POWER: &str = "PoweringUpSoundLoop";
        const UNPACK: &str = "UnpackToIdleSoundLoop";
        const FIRE: &str = "FiringToPackSoundLoop";
        const BEAM: &str = "GroundAnnihilationSoundLoop";
        let now = self.tick;
        let cannons: Vec<_> = self
            .objects()
            .filter_map(|o| {
                o.modules.iter().find_map(|m| match m {
                    ModuleData::ParticleCannon { data, .. } => Some((o.actor.id, data.clone())),
                    _ => None,
                })
            })
            .collect();
        for (id, data) in cannons {
            let o = self.object(id).unwrap();
            if self.under_construction_site(id) {
                continue;
            }
            let old = o.cannon_status;
            let beam = o.beam;
            let alive = !Self::effectively_dead(o) && !o.sold;
            let completed = beam.is_some_and(|b| now >= b.death)
                || (beam.is_none() && matches!(old, Firing | Postfire | Packing));
            let status = if !alive || completed {
                // The orbital laser's death calls setLogicalStatus(IDLE), stopping
                // every loop, before the next recharge cycle.
                Idle
            } else if let Some(b) = beam {
                let decay = b.birth - data.travel + data.firing;
                if now >= decay + data.grow {
                    Packing
                } else if now >= decay {
                    Postfire
                } else {
                    Firing
                }
            } else if let Some(t) = o.special_powers.iter().find(|t| t.power == data.power) {
                let ready = t.available_on + if t.paused > 0 { now - t.paused_on } else { 0 };
                let almost = ready.wrapping_sub(data.ready_delay);
                let raise = almost.wrapping_sub(data.raise_antenna);
                let charge = raise.wrapping_sub(data.begin_charge);
                if t.paused == 0 && now >= ready {
                    Ready
                } else if now >= almost {
                    AlmostReady
                } else if now >= raise {
                    Preparing
                } else if now >= charge {
                    Charging
                } else if old == Ready {
                    Packing
                } else {
                    old
                }
            } else {
                Idle
            };
            let beam_on = alive
                && !o.subdued
                && !o.underpowered
                && beam.is_some_and(|b| now >= b.birth && now <= b.death.saturating_sub(data.grow));
            let old_beam = o.cannon_beam_sound;
            if status != old {
                let (start, stop): (Option<&str>, &[&str]) = match status {
                    Idle => (None, &[POWER, UNPACK, FIRE, BEAM]),
                    Charging => (Some(POWER), &[UNPACK, FIRE, BEAM]),
                    Preparing => (Some(UNPACK), &[FIRE, BEAM]),
                    Ready => (None, &[POWER, FIRE, BEAM]),
                    Firing => (Some(FIRE), &[POWER, UNPACK, BEAM]),
                    _ => (None, &[]),
                };
                for field in stop {
                    self.sound_loop(id, SoundSource::module(M, field), false);
                }
                if let Some(field) = start {
                    self.sound_loop(id, SoundSource::module(M, field), true);
                }
            }
            if old_beam != beam_on {
                self.sound_loop(id, SoundSource::module(M, BEAM), beam_on);
            }
            let i = self.index(id).unwrap();
            let o = self.objects[i].as_mut().unwrap();
            o.cannon_status = status;
            o.cannon_beam_sound = beam_on;
        }
    }
    /// OBJECT_STATUS_AFLAME.
    pub fn aflame(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| o.flame.aflame)
    }
    /// OCLUpdate::update.
    pub(super) fn update_ocl(&mut self, index: usize, slot: usize) -> u32 {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let ModuleData::OclUpdate {
            ocl,
            min_delay,
            max_delay,
            at_edge,
            faction,
            ..
        } = &o.modules[slot]
        else {
            return SLEEP_FOREVER;
        };
        let (ocl, delay, at_edge, faction) = (
            ocl.clone(),
            (*min_delay, *max_delay),
            *at_edge,
            faction.clone(),
        );
        let (id, position, player) = (o.actor.id, o.position, o.actor.player);
        if o.disabled(now) {
            self.objects[index].as_mut().unwrap().next_ocl += 1;
            return SLEEP_NONE;
        }
        // A FactionTriggered pad waits for a playable controller (isPlayableSide: a
        // mission's playable map side counts) and restarts its timer whenever control
        // passes to another one.
        let playable = if player < MAP_PLAYER_BASE {
            self.playable_side(player)
        } else {
            self.players
                .as_ref()
                .and_then(|r| r.player(player))
                .is_some_and(|p| p.playable)
        };
        if faction.is_some() {
            let current = o.ocl_faction;
            let restart = playable && current != Some(player);
            self.objects[index].as_mut().unwrap().ocl_faction = playable.then_some(player);
            if restart {
                self.next_ocl_frame(index, delay);
            }
            if !playable {
                return SLEEP_NONE;
            }
        }
        let next = self.objects[index].as_ref().unwrap().next_ocl;
        if now < next || self.under_construction_site(id) {
            return SLEEP_NONE;
        }
        // "You don't get to actually spread the first try, you start on a timer".
        if next == 0 {
            self.next_ocl_frame(index, delay);
            return SLEEP_NONE;
        }
        self.next_ocl_frame(index, delay);
        let creation = if at_edge {
            self.closest_edge_point(position)
        } else {
            position
        };
        let list = match &faction {
            None => Some(ocl),
            Some(lists) => {
                let side = self
                    .players
                    .as_ref()
                    .and_then(|r| r.player(player))
                    .map(|p| p.side.clone())
                    .unwrap_or_default();
                lists
                    .iter()
                    .find(|(s, _)| *s == side)
                    .map(|(_, l)| l.clone())
            }
        };
        if let Some(list) = list {
            let angle = self.partition_angle(id);
            self.create_ocl_at(&list, id, creation, position, angle);
        }
        SLEEP_NONE
    }
    /// OCLUpdate::setNextCreationFrame.
    fn next_ocl_frame(&mut self, index: usize, (min, max): (u32, u32)) {
        let delay = self.random.logic.int(min as i32, max as i32) as u32;
        let o = self.objects[index].as_mut().unwrap();
        o.ocl_started = self.tick;
        o.next_ocl = self.tick + delay;
    }
    /// The control bar's OCL timer for an object with an OCLUpdate:
    /// `getRemainingFrames` and `getCountdownPercent` (unsigned frame arithmetic).
    pub fn ocl_timer(&self, id: u32) -> Option<(u32, f32)> {
        let o = self.object(id)?;
        o.modules
            .iter()
            .any(|m| matches!(m, ModuleData::OclUpdate { .. }))
            .then_some(())?;
        let remaining = o.next_ocl.wrapping_sub(self.tick);
        let total = o.next_ocl.wrapping_sub(o.ocl_started);
        Some((remaining, 1.0 - remaining as f32 / total as f32))
    }
    /// `CrateCollide::onCollide`: `id` (a crate, or a Pilot, Hijacker, Terrorist or
    /// Saboteur) touched by `other` executes this collide module when it is valid and
    /// its goal test passes; one that succeeds destroys `id`.
    pub(super) fn crate_on_collide(&mut self, id: u32, other: u32, data: &CrateData) {
        let (Some(me), Some(o)) = (self.object(id), self.object(other)) else {
            return;
        };
        if !(self.crate_valid(me, data, o) && self.crate_goal(&data.kind, id, o)) {
            return;
        }
        let (template, position, player) = (me.template, me.position, o.actor.player);
        let spent = self.execute_crate(&data.kind, id, other, player);
        // MoneyCrateCollide's CrateMoney and HealCrateCollide's CrateHeal.
        let sound = match data.kind {
            CrateKind::Money { .. } => Some("CrateMoney"),
            CrateKind::Heal => Some("CrateHeal"),
            CrateKind::Unit { .. } => Some("CrateFreeUnit"),
            _ => None,
        };
        self.notices.push(Notice::CrateCollected {
            picker: other,
            template,
            position,
            sound,
        });
        if spent {
            // The picker, not the neutral crate, so only its player sees it.
            if let Some(fx) = &data.execute_fx {
                self.death_fx(other, fx, true);
            }
            self.queue_destroy(id);
        }
    }
    /// `executeCrateBehavior`: true when the crate (or the unit) is spent.
    fn execute_crate(&mut self, kind: &CrateKind, crate_id: u32, picker: u32, player: u32) -> bool {
        match kind {
            CrateKind::Money { money, boost } => {
                let mut amount = *money;
                if let Some((upgrade, more)) = boost
                    && self
                        .upgrades_of(player)
                        .is_some_and(|u| u.completed.contains(upgrade))
                {
                    amount += more;
                }
                if let Some(p) = self
                    .construction
                    .as_mut()
                    .and_then(|c| c.report.players.get_mut(&player))
                {
                    p.money = p.money.wrapping_add(amount);
                    p.earned = p.earned.wrapping_add(amount);
                }
                if amount > 0 {
                    self.academy_income(player);
                }
            }
            CrateKind::Heal => {
                for slot in self.objects.iter_mut().flatten() {
                    if slot.actor.player == player && slot.actor.health > 0.0 {
                        slot.actor.health = slot.max_health;
                    }
                }
            }
            CrateKind::Unit { unit, count } => {
                // Each unit on the picker's default team within 20 of it, facing as
                // it does (findPositionAround keeps the picker's spot when it fails).
                if self.template_index(unit).is_none() {
                    return false;
                }
                let Some(o) = self.object(picker) else {
                    return false;
                };
                let (center, angle) = (o.position, o.angle);
                for _ in 0..*count {
                    let options = crate::supply::FindOptions {
                        min_radius: 0.0,
                        max_radius: 20.0,
                        ignore: 0,
                        source_to_path: 0,
                        max_z_delta: 1e10,
                        ally_units_of: 0,
                        clear_cells_only: false,
                    };
                    let mut at = center;
                    if let Some(finder) = self.pathfinder.as_ref() {
                        let mut rng = self.random.logic.clone();
                        let found = self.find_position_around(center, &options, &mut rng, finder);
                        self.random.logic = rng;
                        at = found.unwrap_or(center);
                    }
                    self.new_payload_object(unit, player, at, angle);
                }
            }
            CrateKind::Veterancy {
                owner_levels,
                pilot,
            } => {
                let Some(index) = self.index(picker) else {
                    return false;
                };
                // EffectRange 0: gainExpForLevel on the collider. The level-up crates with a
                // range have no AI, so their goal test never passes.
                let levels = self.crate_levels(crate_id, *owner_levels);
                let o = self.objects[index].as_ref().unwrap();
                let level = (usize::from(o.level) + levels).min(LEVEL_LAST);
                let required = self.templates[o.template].experience.unwrap().required[level];
                self.add_experience_points(index, required - o.experience, !pilot);
                // The pilot's map name moves to the vehicle for the scripts.
                if *pilot {
                    self.transfer_object_name(crate_id, picker);
                }
            }
            CrateKind::Sabotage {
                victim,
                frames,
                steal,
            } => self.sabotage(*victim, *frames, *steal, crate_id, picker),
            CrateKind::Salvage {
                weapon,
                level,
                money,
            } => self.salvage(crate_id, picker, player, *weapon, *level, *money),
            CrateKind::CarBomb { fx } => {
                return self.convert_to_car_bomb(crate_id, picker, fx.as_deref());
            }
            CrateKind::Hijack => return self.hijack_vehicle(crate_id, picker),
        }
        true
    }
    /// Each `Sabotage*CrateCollide::executeCrateBehavior` past its goal test:
    /// `tryInfiltrationEvent`, `doSabotageFeedbackFX` (sound and flash, none for a
    /// fake) and EVA BuildingSabotaged (CashStolen when cash moves), then the effect.
    fn sabotage(&mut self, victim: SabotageVictim, frames: u32, steal: u32, id: u32, other: u32) {
        let Some(index) = self.index(other) else {
            return;
        };
        let o = self.objects[index].as_ref().unwrap();
        let (theirs, at, health) = (o.actor.player, o.position, o.max_health);
        let powers: Vec<String> = o.special_powers.iter().map(|t| t.power.clone()).collect();
        let until = self.tick + frames;
        self.infiltration(other);
        let sound = match victim {
            SabotageVictim::FakeBuilding => None,
            SabotageVictim::CommandCenter | SabotageVictim::Superweapon => {
                Some("SabotageResetTimeBuilding")
            }
            SabotageVictim::SupplyCenter => Some("MoneyWithdrawSound"),
            _ => Some("SabotageShutDownBuilding"),
        };
        if let Some(sound) = sound {
            self.sound(other, SoundSource::Misc(sound), Some(at), None);
            self.notices.push(Notice::CaptureFlash {
                target: other,
                player: Some(theirs),
            });
        }
        let mut message = Some("BuildingSabotaged");
        match victim {
            SabotageVictim::PowerPlant => {
                if let Some(p) = self
                    .construction
                    .as_mut()
                    .and_then(|c| c.report.players.get_mut(&theirs))
                {
                    p.sabotaged_until = until;
                    self.power_brown_out(theirs, true);
                }
            }
            SabotageVictim::CommandCenter | SabotageVictim::Superweapon => {
                for (slot, power) in powers.iter().enumerate() {
                    self.start_power_recharge(other, slot, power);
                }
                message = None;
            }
            SabotageVictim::SupplyCenter => {
                if self.steal_cash(id, other, steal) > 0 {
                    message = Some("CashStolen");
                }
            }
            SabotageVictim::MilitaryFactory => self.set_hacked_until(index, until),
            SabotageVictim::FakeBuilding => {
                let unresistable = crate::damage_types::DamageType::Unresistable;
                self.damage_from(other, id, health, unresistable, "DETONATED");
                message = None;
            }
            SabotageVictim::InternetCenter => {
                let centers: Vec<usize> = self
                    .objects
                    .iter()
                    .enumerate()
                    .filter_map(|(i, slot)| {
                        let c = slot.as_ref()?;
                        (c.actor.player == theirs
                            && self.templates[c.template].is_kind_of("FS_INTERNET_CENTER"))
                        .then_some(i)
                    })
                    .collect();
                for i in centers {
                    self.spy_vision_disabled_until(i, until);
                }
                self.set_hacked_until(index, until);
                for rider in self.riders(other) {
                    if let Some(i) = self.index(rider) {
                        self.set_hacked_until(i, until);
                    }
                }
            }
        }
        if let Some(message) = message {
            self.notices.push(Notice::Eva {
                player: theirs,
                message,
            });
        }
    }
    /// `getLevelsToGain`: the crate's own level with `AddsOwnerVeterancy`, else one.
    fn crate_levels(&self, crate_id: u32, owner_levels: bool) -> usize {
        if owner_levels {
            self.object(crate_id).map_or(0, |o| usize::from(o.level))
        } else {
            1
        }
    }
    /// `executeCrateBehavior`'s goal test: a Veterancy crate runs only while its AI is
    /// entering the collider, a Saboteur's only on the building it was sent into
    /// (money and heal crates always run).
    /// `Object::isSalvageCrate`: it has a SalvageCrateCollide.
    pub fn is_salvage_crate(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| {
            o.modules.iter().any(|m| {
                matches!(m, ModuleData::Crate { data, .. } if matches!(data.kind, CrateKind::Salvage { .. }))
            })
        })
    }
    fn crate_goal(&self, kind: &CrateKind, crate_id: u32, other: &Object) -> bool {
        let goal = self
            .object(crate_id)
            .and_then(|o| o.ai.as_ref())
            .map(|a| a.goal_object() == Some(other.actor.id));
        match kind {
            CrateKind::Veterancy { .. } => goal == Some(true),
            CrateKind::Sabotage { .. } | CrateKind::CarBomb { .. } | CrateKind::Hijack => {
                goal != Some(false)
            }
            CrateKind::Money { .. }
            | CrateKind::Heal
            | CrateKind::Unit { .. }
            | CrateKind::Salvage { .. } => true,
        }
    }
    /// `SalvageCrateCollide::executeCrateBehavior`. Each chance below 100% draws.
    fn salvage(
        &mut self,
        crate_id: u32,
        picker: u32,
        player: u32,
        weapon: f32,
        level: f32,
        money: [i32; 2],
    ) {
        use crate::weapon_set::{
            WEAPONSET_CRATEUPGRADE_ONE as W1, WEAPONSET_CRATEUPGRADE_TWO as W2,
        };
        const A1: u32 = 6; // ARMORSET_CRATE_UPGRADE_ONE
        const A2: u32 = 7; // ARMORSET_CRATE_UPGRADE_TWO
        let Some(index) = self.index(picker) else {
            return;
        };
        let o = self.objects[index].as_ref().unwrap();
        let t = &self.templates[o.template];
        let armor = t.is_kind_of("ARMOR_SALVAGER") && o.armor_set_flags & (1 << A2) == 0;
        let weapons = t.is_kind_of("WEAPON_SALVAGER") && o.weapon_set_flags & (1 << W2) == 0;
        let trainable = t.experience.is_some_and(|e| e.trainable);
        let levels = usize::from(o.level) < LEVEL_LAST && trainable;
        let (armor_flags, weapon_flags) = (o.armor_set_flags, o.weapon_set_flags);
        let chance = |c: f32, w: &mut Self| c == 1.0 || w.random.logic.real(0.0, 1.0) < c;
        let sound = |w: &mut Self, name: &'static str| {
            w.sound(picker, SoundSource::Misc(name), None, None);
        };
        if armor {
            if armor_flags & (1 << A1) != 0 {
                self.set_armor_set_flag(index, A1, false);
                self.set_armor_set_flag(index, A2, true);
            } else {
                self.set_armor_set_flag(index, A1, true);
            }
            sound(self, "CrateSalvage");
        } else if weapons && chance(weapon, self) {
            if weapon_flags & (1 << W1) != 0 {
                self.set_weapon_set_flag(index, W1, false);
                self.set_weapon_set_flag(index, W2, true);
            } else {
                self.set_weapon_set_flag(index, W1, true);
            }
            sound(self, "CrateSalvage");
        } else if levels && chance(level, self) {
            // gainExpForLevel(1).
            let o = self.objects[index].as_ref().unwrap();
            let next = (usize::from(o.level) + 1).min(LEVEL_LAST);
            let required = self.templates[o.template].experience.unwrap().required[next];
            self.add_experience_points(index, required - o.experience, true);
        } else {
            let amount = if money[0] != money[1] {
                self.random.logic.int(money[0], money[1])
            } else {
                money[0]
            };
            if amount > 0
                && let Some(p) = self
                    .construction
                    .as_mut()
                    .and_then(|c| c.report.players.get_mut(&player))
            {
                p.money = p.money.wrapping_add(amount as u32);
                p.earned = p.earned.wrapping_add(amount as u32);
                // doMoney: GUI:AddCash in the picker's color, 10 above the crate.
                if let Some(c) = self.object(crate_id) {
                    let at = c.position;
                    self.notices.push(Notice::Cash {
                        object: crate_id,
                        player,
                        amount,
                        position: [at[0], at[1], at[2] + 10.0],
                        scatter: None,
                        stealth: false,
                        color: None,
                        lose: false,
                    });
                }
            }
            sound(self, "CrateMoney");
        }
        self.academy_salvage(player);
    }
    /// `VeterancyCrateCollide::isValidToExecute` past the CrateCollide checks.
    pub(super) fn veterancy_crate_valid(
        &self,
        crate_id: u32,
        other: &Object,
        owner_levels: bool,
        pilot: bool,
    ) -> bool {
        let levels = self.crate_levels(crate_id, owner_levels);
        let trainable = self.templates[other.template]
            .experience
            .is_some_and(|e| e.trainable);
        let airborne_locomotor = self
            .index(other.actor.id)
            .and_then(|i| self.mover(i))
            .is_some_and(|m| m.surfaces & crate::pathfinding::LOCOMOTORSURFACE_AIR != 0);
        !Self::effectively_dead(other)
            && !self.significantly_above_terrain(other)
            && levels > 0
            && trainable
            && usize::from(other.level) < LEVEL_LAST
            && (!pilot
                || (self.object(crate_id).map(|o| o.actor.player) == Some(other.actor.player)
                    && !airborne_locomotor))
    }
    /// An object with a `ParachuteContain`.
    pub(super) fn is_parachute(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| {
            o.modules
                .iter()
                .any(|m| matches!(m, ModuleData::Parachute { .. }))
        })
    }
    /// ParachuteContain::onRemoving/onDie: allow gravity to override ground sticking
    /// and apply a zero force to wake the rider's physics.
    pub(super) fn wake_falling_rider(&mut self, rider: u32, freefall: bool) {
        let Some(angle) = self.object(rider).map(|o| o.angle) else {
            return;
        };
        if let Some((handle, physics)) = self.physics.get_mut(&rider) {
            physics.set_allow_to_fall(true);
            if freefall {
                physics.set_in_freefall(true);
            }
            physics
                .apply_force(
                    [0.0; 3],
                    [
                        rgenerals_compat::numeric::cos(angle),
                        rgenerals_compat::numeric::sin(angle),
                    ],
                    self.tick,
                )
                .expect("zero wake force");
            self.scheduler
                .set_wake_delay(*handle, self.tick, SLEEP_NONE);
        }
    }
    /// ParachuteContain::onDie runs its airborne release before OpenContain's DieMux.
    pub(super) fn parachute_on_die(&mut self, index: usize, killer: Option<u32>, percent: f32) {
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        let airborne = self.significantly_above_terrain(o);
        self.parachutes.remove(&id);
        if !airborne {
            return;
        }
        let Some(rider) = self.riders(id).first().copied() else {
            return;
        };
        for rider in self.riders(id) {
            self.remove_from_contain(id, rider, false);
        }
        if let Some(ri) = self.index(rider) {
            let amount = self.objects[ri].as_ref().unwrap().max_health * percent;
            if percent > 0.0
                && let Some(hit) = self.hit(ri, amount, crate::damage_types::DamageType::Falling)
            {
                let mut events = vec![];
                self.finish_hit(killer.unwrap_or(0), ri, hit, "SPLATTED", &mut |e| {
                    events.push(e)
                });
                self.deferred_events.extend(events);
            }
            self.wake_falling_rider(rider, true);
        }
    }
    /// A rider under a parachute draws with it, unlike any other contained object.
    pub fn parachuting(&self, id: u32) -> bool {
        self.parachutes.values().any(|p| p.rider == id)
    }
    /// A parachute object: drawn only when open (`setDrawableHidden(!m_opened)`).
    pub fn parachute_closed(&self, id: u32) -> bool {
        self.parachutes.get(&id).is_some_and(|p| !p.opened)
    }
    pub(super) fn hash_payloads(&self, words: &mut Vec<u32>) {
        for (&id, f) in &self.flights {
            words.extend([id, f.visible_delivered as u32, f.attempts as u32]);
            words.push(u32::from(f.accepting));
        }
        for (&id, p) in &self.parachutes {
            words.extend([id, p.rider, u32::from(p.opened)]);
        }
    }
    /// `WeaponStore::createAndFireTempWeapon`, run after the frame's updates: dying
    /// objects call it from callbacks that cannot deal damage themselves.
    pub(super) fn fire_temp_weapon(&mut self, weapon: &str, source: u32, position: [f32; 3]) {
        self.fire_temp_weapon_made(weapon, source, position, self.tick);
    }
    /// `fire_temp_weapon` with a Weapon made at frame `made` (a module's own weapon).
    pub(super) fn fire_temp_weapon_made(
        &mut self,
        weapon: &str,
        source: u32,
        position: [f32; 3],
        made: u32,
    ) {
        let Some(player) = self.object(source).map(|o| o.actor.player) else {
            return;
        };
        self.temp_shots.push(TempShot {
            weapon: weapon.to_owned(),
            source,
            target: position,
            victim: None,
            created: made,
        });
        self.fire_ocl(weapon, source);
        self.pending_blasts.push(PendingBlast {
            weapon: weapon.to_owned(),
            source,
            player,
            position,
            primary: None,
        });
    }
    /// `Weapon::fireWeapon(source, victim)` of an instant weapon at the victim.
    pub(super) fn fire_temp_weapon_at(&mut self, weapon: &str, source: u32, victim: u32) {
        let (Some(player), Some(position)) = (
            self.object(source).map(|o| o.actor.player),
            self.object(victim).map(|o| o.position),
        ) else {
            return;
        };
        self.temp_shots.push(TempShot {
            weapon: weapon.to_owned(),
            source,
            target: position,
            victim: Some(victim),
            created: self.tick,
        });
        self.fire_ocl(weapon, source);
        self.pending_blasts.push(PendingBlast {
            weapon: weapon.to_owned(),
            source,
            player,
            position,
            primary: Some(victim),
        });
    }
    /// `fireWeaponTemplate`'s FireOCL: `ObjectCreationList::create(ocl, source)`, at
    /// the firing object whatever the target.
    fn fire_ocl(&mut self, weapon: &str, source: u32) {
        // getFireOCL of the firing object's veterancy level.
        let level = self.object(source).map_or(0, |o| usize::from(o.level));
        if let Some(ocl) = self
            .retained
            .temp_weapons
            .get(weapon)
            .and_then(|w| w.fire_ocl[level].clone())
        {
            self.create_ocl(&ocl, source);
        }
    }
    pub(super) fn flush_temp_weapons(&mut self, emit: &mut impl FnMut(Event)) {
        for blast in std::mem::take(&mut self.pending_blasts) {
            let shell = self
                .retained
                .temp_weapons
                .get(&blast.weapon)
                .and_then(|w| w.projectile.clone());
            if let Some(shell) = shell {
                self.fire_temp_projectile(blast.source, &blast.weapon, &shell, blast.position);
                continue;
            }
            let Some(blast_data) = self.temp_blast(&blast) else {
                let note = format!("weapon: temp weapon {} is unsupported", blast.weapon);
                self.boundary(blast.source, note);
                continue;
            };
            self.blast_damage(&blast_data, blast.position, emit);
        }
    }
    fn temp_blast(&self, blast: &PendingBlast) -> Option<Blast> {
        let w = self.retained.temp_weapons.get(&blast.weapon)?;
        Some(Blast {
            source: blast.source,
            launcher: blast.source,
            player: blast.player,
            weapon: proj::Weapon {
                template: String::new(),
                stream: None,
                speed: 0.0,
                scale_speed: None,
                scatter: 0.0,
                scatter_infantry: 0.0,
                primary_radius: w.primary_radius,
                secondary_radius: w.secondary_radius,
                secondary_damage: w.secondary_damage,
                collide_mask: 0,
                affects: w.affects,
                pitch: None,
                detonation_ocl: None,
                historic: None,
                shock: w.shock,
                calls_on_die: false,
            },
            damage: w.damage,
            damage_type: w.damage_type,
            death_type: w.death_type.clone(),
            bonus_flags: 0,
            bonus_set: w.bonus.clone(),
            primary: blast.primary,
            orphan: false,
        })
    }
    /// FireWeaponUpdate: the weapon at the object's own position, on its firing cadence.
    pub(super) fn update_fire_weapon(&mut self, index: usize, slot: usize) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let (id, position) = (o.actor.id, o.position);
        let ModuleData::FireWeaponUpdate {
            weapon,
            exclusive_delay,
            ..
        } = &o.modules[slot]
        else {
            return SLEEP_FOREVER;
        };
        let weapon = weapon.clone();
        let weapon = weapon.as_str();
        if o.actor.health <= 0.0 {
            return SLEEP_FOREVER;
        }
        // isOkayToFire: not on a site under construction, and not within
        // ExclusiveWeaponDelay of the object's own last shot (getLastShotFiredFrame,
        // 0 before any).
        if self.under_construction(id)
            || (*exclusive_delay > 0
                && self.tick < o.last_shot().unwrap_or(0).saturating_add(*exclusive_delay))
        {
            return 1;
        }
        let Some(w) = self.retained.temp_weapons.get(weapon).cloned() else {
            return SLEEP_FOREVER;
        };
        // FireWeaponUpdate's Weapon is made with the module.
        let made = self.objects[index].as_ref().unwrap().born;
        self.fire_temp_weapon_made(weapon, id, position, made);
        if w.clip_size > 1 {
            w.delay_frames.max(1)
        } else {
            w.reload_frames.max(w.delay_frames).max(1)
        }
    }
    /// `DeliverPayloadNugget::create`: the transports of one formation.
    pub(super) fn create_delivery(
        &mut self,
        d: &Delivery,
        source: u32,
        primary: [f32; 3],
        secondary: [f32; 3],
    ) {
        let Some(player) = self.object(source).map(|o| o.actor.player) else {
            return;
        };
        let (mut ccw, mut cw) = ([0.0; 2], [0.0; 2]);
        if d.formation_size > 1 {
            let (dx, dy) = (primary[0] - secondary[0], primary[1] - secondary[1]);
            let length = (dx * dx + dy * dy).sqrt().max(1.0);
            let (dx, dy) = (dx / length, dy / length);
            ccw = [-dy + dx, dx + dy];
            cw = [dy + dx, -dx + dy];
        }
        let data = Arc::new(d.clone());
        for formation in 0..d.formation_size {
            let multiplier = (((formation + 1) / 2) as f32 * d.formation_spacing) as i32 as f32;
            let side = if formation % 2 == 1 { ccw } else { cw };
            let offset = [side[0] * multiplier, side[1] * multiplier];
            let mut start = primary;
            let mut move_to = secondary;
            let mut target = secondary;
            start[0] += offset[0];
            start[1] += offset[1];
            move_to[0] += offset[0];
            move_to[1] += offset[1];
            target[0] += offset[0] * (1.0 - d.convergence_factor);
            target[1] += offset[1] * (1.0 - d.convergence_factor);
            if d.error_radius > 1.0 && formation > 0 {
                let radius = self.random.logic.real(0.0, d.error_radius);
                let angle = self.random.logic.real(0.0, PI * 2.0);
                target[0] += radius * rgenerals_compat::numeric::cos(angle);
                target[1] += radius * rgenerals_compat::numeric::sin(angle);
            }
            let orient =
                rgenerals_compat::numeric::atan2(move_to[1] - start[1], move_to[0] - start[0]);
            if d.distance_to_target > 0.0 {
                start[0] -= rgenerals_compat::numeric::cos(orient) * d.distance_to_target * 1.5;
                start[1] -= rgenerals_compat::numeric::sin(orient) * d.distance_to_target * 1.5;
            }
            let Some(transport) = self.new_payload_object(&d.transport, player, start, orient)
            else {
                return;
            };
            let at = self.index(transport).unwrap();
            let now = self.tick;
            let o = self.objects[at].as_mut().unwrap();
            o.producer = source;
            // Enemy players may target it manually.
            o.script_status.targetable = true;
            if d.delay_max > 0 {
                let delay = self.random.logic.int(0, d.delay_max as i32) as u32;
                self.objects[at].as_mut().unwrap().default_disabled_until = now + delay;
            }
            // Notify special power tracking: only the first formation's.
            self.set_power_creator(transport, (formation == 0).then_some(source));
            if d.start_at_max_speed {
                self.start_at_max_speed(transport);
            }
            self.deliver_payload(transport, data.clone(), move_to, target);
            if d.start_at_preferred_height {
                start[2] = self.ground_height(start[0], start[1])
                    + self
                        .locomotors
                        .get(&transport)
                        .map_or(0.0, |l| l.preferred_height());
                let _ = self.set_position(transport, start);
            }
            for (name, count) in &d.payload {
                for i in 0..*count {
                    let Some(item) = self.new_payload_object(name, player, start, orient) else {
                        continue;
                    };
                    let at = self.index(item).unwrap();
                    self.objects[at].as_mut().unwrap().producer = transport;
                    self.set_power_creator(item, (formation == 0 && i == 0).then_some(source));
                    let rider = match &d.put_in_container {
                        Some(container) => {
                            let Some(chute) =
                                self.new_payload_object(container, player, start, orient)
                            else {
                                continue;
                            };
                            let at = self.index(chute).unwrap();
                            self.objects[at].as_mut().unwrap().producer = transport;
                            self.add_to_contain(chute, item);
                            let rates = self.objects[at].as_ref().unwrap().para_rates;
                            self.parachutes.insert(chute, Parachute::new(item, rates));
                            chute
                        }
                        None => item,
                    };
                    self.add_to_contain(transport, rider);
                }
            }
        }
    }
    /// `DeliverPayloadAIUpdate::deliverPayload`: a new delivery machine whose default
    /// state, APPROACH, enters at once.
    fn deliver_payload(
        &mut self,
        transport: u32,
        data: Arc<Delivery>,
        move_to: [f32; 3],
        target: [f32; 3],
    ) {
        let dive = if data.dive_start_distance <= 0.0 {
            Dive::Post
        } else {
            Dive::Pre
        };
        self.flights.insert(
            transport,
            Flight {
                data,
                move_to,
                target,
                state: State::Approach,
                drop_delay_left: 0,
                visible_delivered: 0,
                dive,
                attempts: 0,
                previous_distance_squared: 0.0,
                accepting: true,
                facing: [0.0; 3],
            },
        );
        // Each visible bone's subobject shows until its payload drops.
        let flight = &self.flights[&transport].data;
        if let (Some(base), Some(index)) = (flight.sub_object.clone(), self.index(transport)) {
            for n in 1..=flight.visible_bones {
                self.show_sub_object(index, &format!("{base}{n:02}"), true);
            }
        }
        self.enter_delivery_state(transport, State::Approach);
    }
    /// The transport's DeliverPayloadAIUpdate module data, if it has the module.
    pub(super) fn script_delivery(&self, id: u32) -> Option<Delivery> {
        self.object(id)?.modules.iter().find_map(|m| match m {
            ModuleData::AiUpdate {
                script_delivery: Some(d),
                ..
            } => Some((**d).clone()),
            _ => None,
        })
    }
    /// `deliverPayloadViaModuleData`: move to and drop the contained payload at the
    /// position, with the module's data.
    pub(super) fn deliver_via_module_data(&mut self, transport: u32, position: [f32; 3]) {
        let Some(data) = self.script_delivery(transport) else {
            return;
        };
        self.deliver_payload(transport, Arc::new(data), position, position);
    }
    /// SpecialPowerCompletionDie::setCreator, for objects that have the module.
    fn set_power_creator(&mut self, id: u32, creator: Option<u32>) {
        let Some(index) = self.index(id) else { return };
        let o = self.objects[index].as_mut().unwrap();
        let has = o
            .modules
            .iter()
            .any(|m| matches!(m, ModuleData::PowerCompletionDie { .. }));
        if has && o.power_creator.is_none() {
            o.power_creator = Some(creator);
        }
    }
    pub(super) fn ground_height_clamped(&self, p: [f32; 3]) -> f32 {
        let e = self
            .terrain
            .as_ref()
            .unwrap()
            .info()
            .maximum_pathfind_extent;
        self.ground_height(p[0].clamp(e.lo[0], e.hi[0]), p[1].clamp(e.lo[1], e.hi[1]))
    }
    pub(super) fn new_payload_object(
        &mut self,
        unit: &str,
        player: u32,
        position: [f32; 3],
        angle: f32,
    ) -> Option<u32> {
        // Spawned objects register in the partition; a world without one creates none.
        self.partition.as_ref()?;
        let setup = Setup {
            id: None,
            player,
            unit: unit.to_owned(),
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
        let id = self.new_object(&setup).ok()?;
        self.register_spawned(id).ok()?;
        Some(id)
    }
    /// The transports and parachutes in flight, once a frame.
    pub(super) fn update_payloads(&mut self) {
        // SpecialAbilityUpdate's constructor sleeps until the ability starts: running the
        // started ones here is the same frame's work.
        self.update_special_abilities();
        self.update_hacking();
        self.update_sticky_bombs();
    }
    /// `StartAtMaxSpeed`: a motive force of the locomotor's speed times the mass along
    /// the transport's direction.
    fn start_at_max_speed(&mut self, id: u32) {
        let Some(speed) = self
            .locomotors
            .get(&id)
            .map(|l| l.max_speed(self.movement_damaged(id)))
        else {
            return;
        };
        let angle = self.object(id).map_or(0.0, |o| o.angle);
        let direction = [
            rgenerals_compat::numeric::cos(angle),
            rgenerals_compat::numeric::sin(angle),
        ];
        let now = self.tick;
        if let Some((_, physics)) = self.physics.get_mut(&id) {
            let factor = speed * physics.mass();
            let force = [direction[0] * factor, direction[1] * factor, 0.0];
            let _ = physics.apply_motive_force(force, direction, now);
        }
    }
    /// An AI move order from the delivery machine (`aiMoveToPosition`, CMD_FROM_AI).
    /// "A lot of bombs don't have locomotors" (`Locomotor = SET_NORMAL None`): their
    /// computePath finds no path for no surfaces, so nothing happens.
    fn delivery_move(&mut self, id: u32, position: [f32; 3]) {
        if self
            .object(id)
            .and_then(|o| o.ai.as_ref())
            .and_then(Ai::motion)
            .is_none()
        {
            return;
        }
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.move_to_position(
                view,
                id,
                rng,
                effects,
                ctx,
                position,
                true,
                false,
                CommandSource::Ai,
            )
        });
    }
    fn delivery_ai_state(&self, id: u32) -> Option<u32> {
        self.object(id)?.ai.as_ref()?.state()
    }
    fn delivery_ai_dead(&self, id: u32) -> bool {
        self.object(id)
            .and_then(|o| o.ai.as_ref())
            .is_none_or(Ai::is_dead)
    }
    /// The 2D unit direction (`getUnitDirectionVector2D`).
    fn delivery_direction(&self, id: u32) -> [f32; 2] {
        let angle = self
            .partition
            .as_ref()
            .and_then(|p| p.entry(id))
            .map_or_else(|| self.object(id).map_or(0.0, |o| o.angle), |e| e.angle);
        [
            rgenerals_compat::numeric::cos(angle),
            rgenerals_compat::numeric::sin(angle),
        ]
    }
    /// `getUnitDirectionVector3D`: the transform's x axis (physics pitch and roll).
    fn delivery_direction_3d(&self, id: u32) -> [f32; 3] {
        if let Some(m) = self.physics.get(&id).and_then(|(_, p)| p.rotation()) {
            let x = [m.0[0][0], m.0[1][0], m.0[2][0]];
            let length = (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt();
            if length > 0.0 {
                return x.map(|v| v / length);
            }
        }
        let [x, y] = self.delivery_direction(id);
        [x, y, 0.0]
    }
    /// `DeliverPayloadAIUpdate::calcMinTurnRadius` and the frames to travel it.
    fn min_turn_radius(&self, id: u32) -> (f32, f32) {
        let damaged = self.movement_damaged(id);
        let Some(l) = self.locomotors.get(&id) else {
            return (999_999.0, 0.0);
        };
        let (speed, turn) = (l.max_speed(damaged), l.max_turn_rate(damaged));
        let radius = if turn > 0.0 { speed / turn } else { 999_999.0 };
        (radius, radius / speed)
    }
    /// `DeliverPayloadAIUpdate::update`: the delivery machine (unless the AI is dead),
    /// then the dive logic in every state. The AI update follows.
    pub(super) fn update_delivery(&mut self, id: u32, emit: &mut impl FnMut(Event)) {
        if !self.flights.contains_key(&id) {
            return;
        }
        if !self.delivery_ai_dead(id) {
            self.update_delivery_machine(id, emit);
        }
        if self.flights.contains_key(&id) && self.object(id).is_some() {
            self.update_dive(id, emit);
        }
    }
    /// `StateMachine::updateStateMachine`: the state's conditions, then its update; a
    /// success or failure moves to the defined next state at once.
    fn update_delivery_machine(&mut self, id: u32, emit: &mut impl FnMut(Event)) {
        let state = self.flights[&id].state;
        // ConsiderNewApproachState's only condition: isOffMap -> RECOVER_FROM_OFF_MAP.
        if state == State::ConsiderNewApproach
            && self.object(id).is_some_and(|o| self.off_map(o.position))
        {
            self.exit_delivery_state(id, state);
            self.enter_delivery_state(id, State::RecoverFromOffMap { reenter: 0 });
            return;
        }
        let step = match state {
            State::Approach => self.approach_update(id),
            State::Delivering => self.update_delivering(id, emit),
            State::ConsiderNewApproach => {
                if self.delivery_ai_state(id) != Some(ai::AI_MOVE_TO) {
                    Step::Success
                } else {
                    Step::Continue
                }
            }
            State::RecoverFromOffMap { reenter } => self.recover_update(id, reenter),
            State::HeadOffMap => self.head_off_map_update(id),
            State::CleanUp | State::Done => Step::Continue,
        };
        if step != Step::Continue {
            self.delivery_transition(id, state, step);
        }
    }
    fn delivery_transition(&mut self, id: u32, mut state: State, mut step: Step) {
        while step != Step::Continue {
            let next = match (state, step) {
                (State::Approach, Step::Success) => State::Delivering,
                (State::Approach, _) => State::ConsiderNewApproach,
                (State::Delivering, Step::Success) => State::HeadOffMap,
                (State::Delivering, _) => State::ConsiderNewApproach,
                (State::ConsiderNewApproach, Step::Success) => State::Approach,
                (State::ConsiderNewApproach, _) => State::HeadOffMap,
                (State::RecoverFromOffMap { .. }, _) => State::Approach,
                (State::HeadOffMap, _) => State::CleanUp,
                _ => State::Done,
            };
            self.exit_delivery_state(id, state);
            if !self.flights.contains_key(&id) {
                return;
            }
            step = self.enter_delivery_state(id, next);
            state = next;
        }
    }
    fn exit_delivery_state(&mut self, id: u32, state: State) {
        // DeliveringState::onExit: no more exits; the doors close.
        if state == State::Delivering
            && let Some(i) = self.index(id)
        {
            self.objects[i]
                .as_mut()
                .unwrap()
                .conditions
                .delivery_door_open = Some(false);
        }
    }
    /// The states' onEnter.
    fn enter_delivery_state(&mut self, id: u32, state: State) -> Step {
        let Some(f) = self.flights.get_mut(&id) else {
            return Step::Continue;
        };
        f.state = state;
        let data = f.data.clone();
        let move_to = f.move_to;
        match state {
            // Give the move command.
            State::Approach => {
                if self.delivery_ai_dead(id) {
                    return Step::Failure;
                }
                self.delivery_move(id, move_to);
                Step::Continue
            }
            // Open the pod bay doors.
            State::Delivering => {
                let f = self.flights.get_mut(&id).unwrap();
                f.drop_delay_left = data.door_delay;
                if let Some(i) = self.index(id) {
                    self.objects[i]
                        .as_mut()
                        .unwrap()
                        .conditions
                        .delivery_door_open = Some(true);
                }
                Step::Continue
            }
            // Increment the counter of futility, then turn around ahead.
            State::ConsiderNewApproach => {
                let f = self.flights.get_mut(&id).unwrap();
                f.attempts += 1;
                if f.attempts > data.max_attempts {
                    return Step::Failure;
                }
                let distance = self.min_turn_radius(id).0 * 2.2;
                let p = self.object(id).unwrap().position;
                let [x, y] = self.delivery_direction(id);
                self.delivery_move(id, [p[0] + x * distance, p[1] + y * distance, 0.0]);
                Step::Continue
            }
            State::RecoverFromOffMap { .. } => {
                let p = self.object(id).unwrap().position;
                self.delivery_move(id, p);
                let frames = self.min_turn_radius(id).1;
                let reenter = self.tick + frames.ceil() as u32;
                self.flights.get_mut(&id).unwrap().state = State::RecoverFromOffMap { reenter };
                if let Some((_, physics)) = self.physics.get_mut(&id) {
                    physics.reset_dynamic_physics();
                }
                if let Some(p) = &mut self.partition {
                    p.unregister(id);
                }
                Step::Continue
            }
            // Give the move order out of town.
            State::HeadOffMap => {
                if data.self_destruct {
                    self.queue_destroy(id);
                    return Step::Continue;
                }
                let mut exit = self.object(id).unwrap().position;
                let [x, y] = self.delivery_direction(id);
                let e = self.terrain.as_ref().unwrap().info().extent;
                let huge = 1.2 * ((e.hi[0] - e.lo[0]).powi(2) + (e.hi[1] - e.lo[1]).powi(2)).sqrt();
                exit[0] += x * huge;
                exit[1] += y * huge;
                // setAllowInvalidPosition and setUltraAccurate, so the AI won't adjust
                // the destination.
                if let Some(l) = self.locomotors.get_mut(&id) {
                    l.set_ultra_accurate_only(true);
                }
                if let Some(m) = self
                    .index(id)
                    .and_then(|i| self.objects[i].as_mut().unwrap().ai.as_mut())
                    .and_then(Ai::motion_mut)
                {
                    m.set_precise_air_movement(true);
                }
                self.delivery_move(id, exit);
                let facing = self.delivery_direction_3d(id);
                let f = self.flights.get_mut(&id).unwrap();
                f.accepting = false;
                f.facing = facing;
                Step::Continue
            }
            // Delete my successful butt.
            State::CleanUp => {
                self.queue_destroy(id);
                Step::Continue
            }
            State::Done => {
                self.flights.remove(&id);
                Step::Continue
            }
        }
    }
    fn approach_update(&mut self, id: u32) -> Step {
        if self.delivery_ai_dead(id) {
            return Step::Failure;
        }
        if self.close_enough(id) {
            return Step::Success;
        }
        match self.delivery_ai_state(id) {
            Some(ai::AI_MOVE_TO) => {}
            Some(ai::AI_IDLE) => return Step::Failure,
            _ => {
                // "bailed from moveto state early": move again.
                let move_to = self.flights[&id].move_to;
                self.delivery_move(id, move_to);
            }
        }
        Step::Continue
    }
    fn recover_update(&mut self, id: u32, reenter: u32) -> Step {
        if self.tick < reenter {
            return Step::Continue;
        }
        let (position, angle) = {
            let o = self.object(id).unwrap();
            (o.position, o.angle)
        };
        let template = self.object(id).unwrap().template;
        let geometry = self.retained.geometries[template];
        if let Some(p) = &mut self.partition
            && p.entry(id).is_none()
        {
            let _ = p.register(id, position, angle, geometry, false);
        }
        let mut enter = self.closest_edge_point(position);
        if self.height_above_terrain(self.object(id).unwrap()) > 0.0 {
            enter[2] = position[2];
        }
        let _ = self.set_position(id, enter);
        let move_to = self.flights[&id].move_to;
        let angle = rgenerals_compat::numeric::atan2(move_to[1] - enter[1], move_to[0] - enter[0]);
        let _ = self.set_orientation(id, angle);
        if let Some((_, physics)) = self.physics.get_mut(&id) {
            physics.reset_dynamic_physics();
        }
        Step::Success
    }
    /// DeliverPayloadAIUpdate's m_deliveryDecal: created at the target by
    /// deliverToPosition, killed on entering HeadOffMapState.
    pub(super) fn delivery_decal(&self, id: u32) -> Option<(&RadiusDecalTemplate, f32, [f32; 3])> {
        let f = self.flights.get(&id)?;
        let (template, radius) = f.data.decal.as_ref()?;
        (!matches!(f.state, State::HeadOffMap | State::CleanUp | State::Done))
            .then_some((template, *radius, f.target))
    }
    fn head_off_map_update(&mut self, id: u32) -> Step {
        let Some(position) = self.object(id).map(|o| o.position) else {
            return Step::Continue;
        };
        if self.off_map(position) {
            return Step::Success;
        }
        // Turning away from the delivery heading kills it (it would circle forever).
        let turning = self
            .locomotors
            .get(&id)
            .is_some_and(|l| l.snapshot().turning != 0);
        if turning {
            let facing = self.flights[&id].facing;
            let current = self.delivery_direction_3d(id);
            let dot = facing[0] * current[0] + facing[1] * current[1] + facing[2] * current[2];
            if dot < 0.3 {
                self.kill_object(id);
            }
        }
        Step::Continue
    }
    /// DeliverPayloadAIUpdate::update's dive logic, after the state machine: within
    /// DiveStartDistance (2D) of the target the transport dives (setUsePreciseZPos)
    /// until DiveEndDistance (3D), strafing a point that sweeps toward the target with
    /// its strafing weapon while it is not climbing.
    fn update_dive(&mut self, id: u32, emit: &mut impl FnMut(Event)) {
        let f = &self.flights[&id];
        let (data, target) = (f.data.clone(), f.target);
        let Some(position) = self.object(id).map(|o| o.position) else {
            return;
        };
        let velocity = self
            .physics
            .get(&id)
            .map_or([0.0; 3], |(_, p)| p.snapshot().velocity);
        let d = [
            position[0] - target[0],
            position[1] - target[1],
            position[2] - target[2],
        ];
        match f.dive {
            Dive::Post => {}
            Dive::Pre => {
                let start = data.dive_start_distance;
                if d[0] * d[0] + d[1] * d[1] <= start * start {
                    self.flights.get_mut(&id).unwrap().dive = Dive::Diving;
                    if let Some(l) = self.locomotors.get_mut(&id) {
                        l.set_precise_z(true);
                    }
                    // The StartDive per-unit sound at the aircraft's position.
                    self.sound(id, SoundSource::PerUnit("StartDive"), Some(position), None);
                }
            }
            Dive::Diving => {
                let end_squared = data.dive_end_distance * data.dive_end_distance;
                let current_squared = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                if current_squared <= end_squared {
                    self.flights.get_mut(&id).unwrap().dive = Dive::Post;
                    if let Some(l) = self.locomotors.get_mut(&id) {
                        l.set_precise_z(false);
                    }
                }
                let Some(slot) = data.strafing_slot else {
                    return;
                };
                if velocity[2] >= 5.0 {
                    return;
                }
                let ratio = (data.dive_start_distance - current_squared.sqrt())
                    / (data.dive_start_distance - end_squared.sqrt());
                let length = rgenerals_compat::numeric::hypot(velocity[0], velocity[1]);
                let (vx, vy) = if length > 0.0 {
                    (
                        velocity[0] / length * ratio * 100.0,
                        velocity[1] / length * ratio * 100.0,
                    )
                } else {
                    (0.0, 0.0)
                };
                let (x, y) = (target[0] - vx * 0.33 + vx, target[1] - vy * 0.33 + vy);
                let point = [x, y, self.ground_height(x, y)];
                // Locked until the weapon is empty or the attack is done.
                let index = self.index(id).unwrap();
                self.set_weapon_lock(index, slot, false);
                // Object::fireCurrentWeapon: only a READY_TO_FIRE weapon fires.
                let o = self.objects[index].as_ref().unwrap();
                if self.tick >= Self::ready_at(o) {
                    self.fire_at(index, 0, Some(point), emit);
                }
                // FXList::doFXPos(m_strafeFX, &strafePoint), fired or not.
                if let Some(fx) = data.strafe_fx.clone() {
                    self.effects.push(Effect {
                        object: None,
                        fx,
                        position: point,
                        angle: None,
                        player: None,
                        concealed_by: vec![],
                        radius: 0.0,
                    });
                }
            }
        }
    }
    /// `isOffMap`: outside the terrain extent including its border (never without
    /// terrain).
    pub(super) fn off_map(&self, position: [f32; 3]) -> bool {
        let Some(terrain) = self.terrain.as_ref() else {
            return false;
        };
        let [lo, hi] = terrain.info().extent_including_border;
        position[0] < lo[0] || position[1] < lo[1] || position[0] > hi[0] || position[1] > hi[1]
    }
    /// `DeliverPayloadAIUpdate::isCloseEnoughToTarget`.
    fn close_enough(&mut self, id: u32) -> bool {
        let Some(position) = self.object(id).map(|o| o.position) else {
            return false;
        };
        let f = self.flights.get_mut(&id).unwrap();
        let (dx, dy) = (position[0] - f.target[0], position[1] - f.target[1]);
        let distance = dx * dx + dy * dy;
        let inbound = f.previous_distance_squared > distance;
        f.previous_distance_squared = distance;
        let allowed = if inbound {
            f.data.distance_to_target + f.data.pre_open_distance
        } else {
            f.data.distance_to_target
        };
        allowed * allowed > distance
    }
    /// `DeliveringState::update`: kick a dude out every so often.
    fn update_delivering(&mut self, id: u32, emit: &mut impl FnMut(Event)) -> Step {
        let f = self.flights.get_mut(&id).unwrap();
        if f.drop_delay_left > 0 {
            f.drop_delay_left -= 1;
            return Step::Continue;
        }
        let data = f.data.clone();
        f.drop_delay_left = data.drop_delay;
        if !self.close_enough(id) {
            return Step::Failure;
        }
        let riders = self.riders(id);
        let delivered = self.flights[&id].visible_delivered;
        if riders.is_empty() && delivered == data.visible_bones {
            return Step::Success;
        }
        let (target, move_to) = (self.flights[&id].target, self.flights[&id].move_to);
        if let Some(&item) = riders.first() {
            if data.fire_weapon {
                // Object::fireCurrentWeapon at the target plus DropOffset (only a
                // READY_TO_FIRE weapon fires); the payload item is spent either way.
                let mut at = target;
                for (v, o) in at.iter_mut().zip(data.drop_offset) {
                    *v += o;
                }
                let index = self.index(id).unwrap();
                let o = self.objects[index].as_ref().unwrap();
                if self.tick >= Self::ready_at(o) {
                    self.fire_at(index, 0, Some(at), emit);
                }
                self.queue_destroy(item);
            } else {
                // aiExit: the rider leaves at once (TransportContain's exit).
                self.remove_from_contain(id, item, false);
                let variance = |r: &mut World, v: f32| {
                    if v > 0.0 {
                        r.random.logic.real(-v, v)
                    } else {
                        0.0
                    }
                };
                let mut drop = self.object(item).unwrap().position;
                drop[0] += variance(self, data.drop_variance[0]);
                drop[1] += variance(self, data.drop_variance[1]);
                drop[2] += variance(self, data.drop_variance[2]);
                for (v, o) in drop.iter_mut().zip(data.drop_offset) {
                    *v += o;
                }
                let _ = self.set_position(item, drop);
                if self.parachutes.contains_key(&item) && data.parachute_directly {
                    // setOverrideDestination: go for the direct hit.
                    self.parachutes.get_mut(&item).unwrap().landing = Some(target);
                } else if self.object(item).is_some_and(|o| o.ai.is_some()) {
                    self.delivery_move(item, move_to);
                }
                // SmartBombTargetHomingUpdate::SetTargetPosition (a zero target is ignored).
                let homing = self.object(item).is_some_and(|o| {
                    o.modules
                        .iter()
                        .any(|m| matches!(m, ModuleData::SmartBombHoming { .. }))
                });
                if homing && move_to.iter().map(|v| v * v).sum::<f32>().sqrt() > 0.0 {
                    let i = self.index(item).unwrap();
                    self.objects[i].as_mut().unwrap().homing_target = Some(move_to);
                }
                if data.inherit_velocity {
                    // applyForce(velocity): the transport's velocity as a force.
                    let velocity = self
                        .physics
                        .get(&id)
                        .map_or([0.0; 3], |(_, p)| p.snapshot().velocity);
                    let direction = self.delivery_direction(item);
                    let now = self.tick;
                    if let Some((_, physics)) = self.physics.get_mut(&item) {
                        let _ = physics.apply_force(velocity, direction, now);
                    }
                }
            }
        }
        let mut drops = data.visible_per_interval;
        while drops > 0 && self.flights[&id].visible_delivered < data.visible_bones {
            drops -= 1;
            let n = self.flights[&id].visible_delivered + 1;
            if let (Some(base), Some(index)) = (&data.sub_object, self.index(id)) {
                self.show_sub_object(index, &format!("{base}{n:02}"), false);
            }
            self.drop_visible(id, &data, target, n);
            self.flights.get_mut(&id).unwrap().visible_delivered += 1;
        }
        Step::Continue
    }
    /// The visible payload: a missile fired at the target, or a bomb let go with the
    /// transport's velocity as a motive force, set back by one frame's movement.
    /// The `n`th drops at the transport's VisibleDropBoneBaseName bone, if it has one.
    fn drop_visible(&mut self, id: u32, data: &Delivery, target: [f32; 3], n: i32) {
        let Some(name) = &data.visible_template else {
            return;
        };
        let Some((player, mut position)) = self.object(id).map(|o| (o.actor.player, o.position))
        else {
            return;
        };
        if let Some(Some(bone)) = data.drop_bones.get(n as usize - 1) {
            let m = self.object_transform(id).unwrap_or(crate::matrix::IDENTITY);
            let r = m.rotate_vector(*bone);
            position = [position[0] + r[0], position[1] + r[1], position[2] + r[2]];
        }
        let angle = self.object(id).map_or(0.0, |o| o.angle);
        let angle = self
            .partition
            .as_ref()
            .and_then(|p| p.entry(id))
            .map_or(angle, |e| e.angle);
        let Some(payload) = self.new_payload_object(name, player, position, angle) else {
            self.boundary(id, "payload: visible template not available");
            return;
        };
        let index = self.index(payload).unwrap();
        self.objects[index].as_mut().unwrap().producer = id;
        let velocity = self
            .physics
            .get(&id)
            .map_or([0.0; 3], |(_, p)| p.snapshot().velocity);
        if data.inherit_velocity {
            let direction = self.delivery_direction(payload);
            let now = self.tick;
            if let Some((_, physics)) = self.physics.get_mut(&payload) {
                let mass = physics.mass();
                let _ = physics.apply_motive_force(velocity.map(|v| v * mass), direction, now);
            }
            let back = [
                position[0] - velocity[0],
                position[1] - velocity[1],
                position[2] - velocity[2],
            ];
            let _ = self.set_position(payload, back);
        }
        if self.missile_data(index).is_some() {
            let start = self.object(payload).unwrap().position;
            let blast = data.visible_weapon.as_ref().and_then(|w| {
                self.temp_blast(&PendingBlast {
                    weapon: w.clone(),
                    source: payload,
                    player,
                    position: start,
                    primary: None,
                })
            });
            let Some(mut blast) = blast else {
                self.boundary(id, "payload: visible weapon unsupported");
                self.queue_destroy(payload);
                return;
            };
            blast.launcher = id;
            let heading = [
                rgenerals_compat::numeric::cos(angle),
                rgenerals_compat::numeric::sin(angle),
                0.0,
            ];
            self.missile_fire(payload, id, None, target, heading, blast);
        } else {
            // A bomb that needs to pitch does so now.
            if data.exit_pitch_rate != 0.0
                && let Some((_, physics)) = self.physics.get_mut(&payload)
            {
                let rate = physics.definition().center_of_mass_offset * data.exit_pitch_rate;
                physics.set_pitch_rate(rate);
            }
            if self.object(payload).is_none_or(|o| o.ai.is_none()) {
                return;
            }
            let move_to = self.flights[&id].move_to;
            self.delivery_move(payload, move_to);
        }
    }
    pub(super) fn parachute_data(&self, id: u32) -> ParachuteData {
        self.object(id)
            .and_then(|o| {
                o.modules.iter().find_map(|m| match m {
                    ModuleData::Parachute { data, .. } => Some(data.clone()),
                    _ => None,
                })
            })
            .unwrap_or_default()
    }
    /// `convertBonePosToWorldPos` relative to the object's position (its yaw only).
    fn bone_offset(&self, id: u32, bone: [f32; 3]) -> [f32; 3] {
        let angle = self.object(id).map_or(0.0, |o| o.angle);
        let (s, c) = rgenerals_compat::numeric::sin_cos(angle);
        [
            bone[0] * c - bone[1] * s,
            bone[0] * s + bone[1] * c,
            bone[2],
        ]
    }
    /// `ParachuteContain::positionRider`: the rider hangs from the canopy's PARA_ATTCH
    /// by its PARA_MAN, never below the ground, facing like the canopy.
    pub(super) fn position_rider(&mut self, chute: u32, rider: u32) {
        let Some(o) = self.object(chute) else { return };
        let (position, angle) = (o.position, o.angle);
        let attach = self.bone_offset(chute, self.parachute_data(chute).attach);
        let Some(r) = self.object(rider) else { return };
        let man = self.bone_offset(
            rider,
            self.templates[r.template].para_man.unwrap_or_default(),
        );
        let mut at = [
            position[0] + attach[0] - man[0],
            position[1] + attach[1] - man[1],
            position[2] + attach[2] - man[2],
        ];
        let ri = self.index(rider).unwrap();
        let o = self.objects[ri].as_mut().unwrap();
        o.position = at;
        let alt = self.height_above_terrain(self.objects[ri].as_ref().unwrap());
        if alt < 0.0 {
            at[2] -= alt;
        }
        if self
            .partition
            .as_ref()
            .is_some_and(|p| p.entry(rider).is_some())
        {
            let _ = self.set_position(rider, at);
            let _ = self.set_orientation(rider, angle);
        } else {
            let o = self.objects[ri].as_mut().unwrap();
            o.position = at;
            o.angle = angle;
        }
    }
    /// `ParachuteContain::calcSwayMtx`, the drawable instance matrix: the canopy swings
    /// about its PARA_COG and a held rider about the same point (positionRider).
    pub(super) fn sway_matrix(&self, id: u32) -> Option<crate::matrix::Matrix> {
        let o = self.object(id)?;
        let (chute, offset) = match self.parachutes.get(&id) {
            Some(_) => (id, self.bone_offset(id, self.parachute_data(id).cog)),
            None => {
                let chute = o
                    .contained_by
                    .filter(|&c| self.parachutes.contains_key(&c))?;
                let data = self.parachute_data(chute);
                let cog = self.bone_offset(chute, data.cog);
                let attach = self.bone_offset(chute, data.attach);
                let man = self.bone_offset(id, self.templates[o.template].para_man?);
                (
                    chute,
                    std::array::from_fn(|i| cog[i] - (attach[i] - man[i])),
                )
            }
        };
        let p = &self.parachutes[&chute];
        let mut m = crate::matrix::IDENTITY;
        m.translate(offset[0], offset[1], offset[2]);
        m.in_place_pre_rotate_x(p.roll);
        m.in_place_pre_rotate_y(p.pitch);
        m.translate(-offset[0], -offset[1], -offset[2]);
        Some(m)
    }
    /// `ParachuteContain::update`: fall to ParachuteOpenDist, open (the canopy AI moves
    /// to the override destination or a free spot within 100), choose the free-fall or
    /// parachute locomotor, sway, and carry the rider. An empty canopy dies.
    pub(super) fn update_parachute(&mut self, index: usize) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        // Still aboard the transport (DISABLED_HELD).
        if o.held || o.contained_by.is_some() {
            return SLEEP_NONE;
        }
        let Some(p) = self.parachutes.get(&id) else {
            return SLEEP_NONE;
        };
        let data = self.parachute_data(id);
        let position = o.position;
        let rider = self.riders(id).first().copied();
        let ground = self.ground_height(position[0], position[1]);
        let start = match p.start_z {
            Some(z) => z,
            None => {
                // Ejected too close to the ground to open: fudge it.
                let z = position[2].max(ground + 2.0 * data.open_distance);
                self.parachutes.get_mut(&id).unwrap().start_z = Some(z);
                z
            }
        };
        let opened = self.parachutes[&id].opened;
        if !opened {
            if (start - position[2]).abs() >= data.open_distance {
                self.parachutes.get_mut(&id).unwrap().opened = true;
                let c = &mut self.objects[index].as_mut().unwrap().conditions;
                c.freefall = false;
                c.parachuting = true;
                if let Some(rider) = rider {
                    let ri = self.index(rider).unwrap();
                    let c = &mut self.objects[ri].as_mut().unwrap().conditions;
                    c.freefall = false;
                    c.parachuting = true;
                    let source = SoundSource::module("ParachuteContain", "ParachuteOpenSound");
                    self.sound_of(rider, id, source, None, None);
                }
                // Look for a good place to land: the delivery's, else any clear spot.
                let landing = self.parachutes[&id].landing;
                let target = match landing {
                    Some(target) => {
                        if let Some(l) = self.locomotors.get_mut(&id) {
                            l.set_ultra_accurate_only(true);
                        }
                        if let Some(m) = self.objects[index]
                            .as_mut()
                            .unwrap()
                            .ai
                            .as_mut()
                            .and_then(Ai::motion_mut)
                        {
                            m.set_ultra_accurate(true);
                        }
                        Some(target)
                    }
                    None => {
                        let options = crate::supply::FindOptions {
                            min_radius: 0.0,
                            max_radius: 100.0,
                            ignore: 0,
                            source_to_path: 0,
                            max_z_delta: 1e10,
                            ally_units_of: 0,
                            clear_cells_only: false,
                        };
                        let mut rng = self.random.logic.clone();
                        let found = self.pathfinder.as_ref().map(|finder| {
                            self.find_position_around(position, &options, &mut rng, finder)
                        });
                        self.random.logic = rng;
                        Some(found.flatten().unwrap_or(position))
                    }
                };
                if let Some(target) = target
                    && self.objects[index].as_ref().unwrap().ai.is_some()
                {
                    self.delivery_move(id, target);
                }
            } else if let Some(rider) = rider {
                let ri = self.index(rider).unwrap();
                let c = &mut self.objects[ri].as_mut().unwrap().conditions;
                c.parachuting = false;
                c.freefall = true;
            }
        }
        let opened = self.parachutes[&id].opened;
        let o = self.objects[index].as_ref().unwrap();
        if o.ai.is_some() && !Self::effectively_dead(o) {
            let set = if opened {
                LOCOMOTORSET_NORMAL
            } else {
                LOCOMOTORSET_FREEFALL
            };
            self.choose_set(index, set)
                .expect("validated parachute locomotor set");
            if let Some(l) = self.locomotors.get(&id) {
                let d = l
                    .definition()
                    .air
                    .as_ref()
                    .map(|_| l.definition().sway.clone());
                // Damp the swaying near the ground, so that things land vertically.
                let damping = rider
                    .and_then(|r| self.object(r))
                    .filter(|r| self.height_above_terrain(r) <= ALTITUDE_DAMP_START)
                    .map_or(0.0, |_| data.low_altitude_damping);
                if opened && let Some(sway) = d {
                    let p = self.parachutes.get_mut(&id).unwrap();
                    p.pitch_rate += -sway.pitch_stiffness * p.pitch
                        - (sway.pitch_damping + damping) * p.pitch_rate;
                    p.roll_rate +=
                        -sway.roll_stiffness * p.roll - (sway.roll_damping + damping) * p.roll_rate;
                    p.pitch += p.pitch_rate;
                    p.roll += p.roll_rate;
                }
                if opened && self.parachutes[&id].landing.is_some() {
                    // setCloseEnoughDist(10), not 3D, once the parachute locomotor runs.
                    if let Some(m) = self.objects[index]
                        .as_mut()
                        .unwrap()
                        .ai
                        .as_mut()
                        .and_then(Ai::motion_mut)
                    {
                        m.set_close_enough(10.0, false);
                    }
                }
            }
            if let Some(rider) = rider {
                self.position_rider(id, rider);
            }
        }
        // Allow landing on bridges: the canopy and its rider take the highest layer
        // at or below the canopy.
        if let Some(t) = self.terrain.clone() {
            let layer =
                t.highest_layer_for_destination(self.objects[index].as_ref().unwrap().position);
            self.set_object_layer(index, layer);
            if let Some(ri) = rider.and_then(|r| self.index(r)) {
                self.set_object_layer(ri, layer);
            }
        }
        // Lost its passenger: die early.
        if rider.is_none() {
            self.kill_object(id);
        }
        // The collide system doesn't always collide a canopy falling into water with
        // the ground, so a ground-layer canopy within the slop of the water dies.
        let o = self.objects[index].as_ref().unwrap();
        let p = o.position;
        if !Self::effectively_dead(o)
            && Self::object_layer(o) == crate::route::LAYER_GROUND
            && self
                .water_level(p[0], p[1])
                .is_some_and(|w| p[2] - w < KILL_WHEN_LANDING_IN_WATER_SLOP)
        {
            self.kill_object(id);
        }
        SLEEP_NONE
    }
    /// `ParachuteContain::onCollide(NULL)`: outside a container the canopy lets its
    /// rider go on the ground and dies (its SlowDeath plays).
    pub(super) fn parachute_landed(&mut self, id: u32) {
        let Some(o) = self.object(id) else { return };
        if o.contained_by.is_some() {
            return;
        }
        for rider in self.riders(id) {
            self.remove_from_contain(id, rider, false);
        }
        self.parachutes.remove(&id);
        self.kill_object(id);
    }
    /// `ParachuteContain::onRemoving` after OpenContain's: the rider is placed, its AI
    /// hunts for a skirmish AI player and idles otherwise, and a rider off the map or
    /// on a cliff, water or impassable cell dies.
    pub(super) fn parachute_on_removing(&mut self, chute: u32, rider: u32) {
        self.position_rider(chute, rider);
        let Some(ri) = self.index(rider) else { return };
        if self.objects[ri].as_ref().unwrap().ai.is_some() {
            if self.ai_controlled(rider) {
                self.hunt_order(rider, CommandSource::Ai);
            } else if !self.exit_via_spawn_rally(rider) {
                self.build_idle(rider);
            }
        }
        // Landing in the water drowns the rider (DEATH_FLOODED).
        if let Some(o) = self.object(rider) {
            let p = o.position;
            if Self::object_layer(o) == crate::route::LAYER_GROUND
                && self
                    .water_level(p[0], p[1])
                    .is_some_and(|w| p[2] <= w + KILL_WHEN_LANDING_IN_WATER_SLOP)
            {
                self.damage_from(
                    rider,
                    0,
                    super::projectile::HUGE_DAMAGE,
                    crate::damage_types::DamageType::Water,
                    "FLOODED",
                );
            }
        }
        self.kill_on_bad_land(rider);
    }
    /// `TerrainLogic::isUnderwater`: the water surface where it is above the ground.
    fn water_level(&self, x: f32, y: f32) -> Option<f32> {
        let ground = self.terrain.as_ref()?.sample(x, y).ok()?.height;
        self.pathfinder
            .as_ref()?
            .water_height(x, y)
            .filter(|&w| ground < w)
    }
    /// The bad-land kill ParachuteContain::onRemoving and an OCL's DiesOnBadLand share:
    /// off the map or on a cliff, water or impassable pathfind cell, the object dies.
    pub(super) fn kill_on_bad_land(&mut self, id: u32) {
        let Some((p, layer)) = self.object(id).map(|o| (o.position, Self::object_layer(o))) else {
            return;
        };
        // The cell on the object's layer: a bridge deck over water is good land.
        let cell = self.pathfinder.as_ref().and_then(|f| {
            f.cell_kind_on(
                layer,
                (p[0] / crate::pathfinding::CELL_SIZE) as i32,
                (p[1] / crate::pathfinding::CELL_SIZE) as i32,
            )
        });
        // A missing cell is impassable; a world without a pathfinder (synthetic) has
        // no cells to check.
        let bad = self.pathfinder.is_some()
            && cell.is_none_or(|(k, _)| {
                matches!(
                    k,
                    crate::pathfinding::CELL_CLIFF
                        | crate::pathfinding::CELL_WATER
                        | crate::pathfinding::CELL_IMPASSABLE
                )
            });
        if self.off_map(p) || bad {
            self.kill_object(id);
        }
    }
}

/// ParachuteContainModuleData's KillWhenLandingInWaterSlop default (no stock
/// template sets it).
const KILL_WHEN_LANDING_IN_WATER_SLOP: f32 = 10.0;

#[cfg(test)]
mod tests {
    use super::*;

    // Synthetic bodies isolate the source-derived ParachuteContain death path.
    fn world(height: f32, percent: f32, accepts_death: bool) -> World {
        let module = |data, interfaces, phase, construct| ModuleSpec {
            data,
            interfaces,
            phase,
            construct,
            created: vec![],
            helper: false,
        };
        let body = || {
            module(
                ModuleData::ActiveBody {
                    tag: "body".into(),
                    max_health: 100.0,
                    initial_health: 100.0,
                    hive: vec![],
                    swallow: vec![],
                    subdual: None,
                    life: Default::default(),
                },
                MODULEINTERFACE_BODY,
                Phase::Normal,
                vec![],
            )
        };
        let chute = ThingTemplate {
            name: "chute".into(),
            modules: vec![
                body(),
                module(
                    ModuleData::Parachute {
                        tag: "contain".into(),
                        free_fall_damage_percent: percent,
                        damage_percent: 0.25,
                        burned_death: true,
                        mux: death::DieMux {
                            death_types: if accepts_death {
                                vec!["NORMAL".into()]
                            } else {
                                vec![]
                            },
                            veterancy_levels: vec!["REGULAR".into()],
                            exempt_status: vec![],
                            required_status: vec![],
                        },
                        data: Default::default(),
                    },
                    MODULEINTERFACE_UPDATE,
                    Phase::Normal,
                    vec![],
                ),
            ],
            ..Default::default()
        };
        let rider = ThingTemplate {
            name: "rider".into(),
            transport_slots: 1,
            modules: vec![
                body(),
                module(
                    ModuleData::Physics {
                        tag: "physics".into(),
                        bounce: false,
                    },
                    MODULEINTERFACE_UPDATE,
                    Phase::Physics,
                    vec![ConstructStep::Wake {
                        phase: Phase::Physics,
                        delay: 1,
                    }],
                ),
            ],
            ..Default::default()
        };
        let scenario = Scenario {
            schema_version: 2,
            rules: RULES.into(),
            seed: 7,
            tick_limit: 200,
            terrain: Some(TerrainSetup {
                map: "synthetic.map".into(),
                active_boundary: 0,
            }),
            objects: ["chute", "rider"]
                .into_iter()
                .enumerate()
                .map(|(i, unit)| Setup {
                    id: Some(i as u32 + 1),
                    player: 1,
                    unit: unit.into(),
                    position: [100.0, 100.0, height],
                    angle: 0.0,
                    aim_inputs: AimInputs {
                        relative_angle: 0.0,
                        aim_delta: 0.0,
                        preventing_aim: false,
                    },
                    module_tags: None,
                    team: None,
                })
                .collect(),
            ..Default::default()
        };
        let terrain = Arc::new(
            crate::terrain::Terrain::new(16, 16, 0, vec![0; 256], vec![0; 32], vec![[15, 15]], 0)
                .unwrap(),
        );
        let mut w =
            World::with_terrain(&scenario, vec![chute, rider].into(), Some(terrain)).unwrap();
        let geometry = crate::partition::Geometry {
            shape: crate::partition::Shape::Sphere,
            small: true,
            major: 1.0,
            minor: 1.0,
        };
        w.enable_partition(40.0, &[geometry; 2]).unwrap();
        w.enable_physics(&[
            None,
            Some(crate::physics::Definition {
                mass: 5.0,
                gravity: -0.1,
                forward_friction: 0.15,
                lateral_friction: 0.15,
                aerodynamic_friction: 0.0,
                min_fall_speed: 2.0,
                fall_damage_factor: 1.0,
                allow_bounce: false,
                kill_when_resting: false,
                pitch_roll_yaw_factor: 2.0,
                shock: crate::physics::DEFAULT_SHOCK,
                center_of_mass_offset: 0.0,
                ground_stiffness: 0.5,
                no_collide_force: false,
            }),
        ])
        .unwrap();
        w.add_to_contain(1, 2);
        w.parachutes.insert(1, Parachute::new(2, [0.0; 2]));
        w
    }

    fn shoot_down(w: &mut World) {
        let i = w.index(1).unwrap();
        let hit = w
            .hit(i, 100.0, crate::damage_types::DamageType::Unresistable)
            .unwrap();
        w.finish_hit(99, i, hit, "NORMAL", &mut |_| {});
    }

    #[test]
    fn destroyed_airborne_canopy_releases_damages_and_disables_rider_until_landing() {
        // Airborne release runs even when OpenContain's DieMux rejects this death.
        let mut w = world(100.0, 0.5, false);
        let ri = w.index(2).unwrap();
        w.objects[ri].as_mut().unwrap().actor.health = 80.0;
        shoot_down(&mut w);
        let rider = w.object(2).unwrap();
        assert_eq!(rider.actor.health, 30.0);
        assert_eq!(rider.contained_by, None);
        assert!(!rider.held);
        assert!(!rider.conditions.parachuting);
        assert!(!w.parachuting(2));
        assert!(w.partition().unwrap().entry(2).is_some());
        assert!(
            w.deferred_events
                .iter()
                .any(|e| e.source == 99 && e.target == 2 && e.damage == 50.0)
        );
        w.destroy(1).unwrap(); // Released riders survive deletion of their old canopy.
        w.step(|_| {});
        w.step(|_| {});
        let rider = w.object(2).unwrap();
        assert!(rider.position[2] > 0.0 && rider.position[2] < 100.0);
        assert!(rider.conditions.freefall && rider.disabled(w.tick));
        let mut ground_damage = vec![];
        for _ in 0..100 {
            w.step(|e| ground_damage.push(e));
        }
        let rider = w.object(2).unwrap();
        assert_eq!(rider.position[2], 0.0);
        assert!(rider.actor.health > 0.0 && rider.actor.health < 30.0);
        assert!(!rider.conditions.freefall && !rider.disabled(w.tick));
        assert!(!w.physics[&2].1.snapshot().in_freefall);
        assert!(!w.physics[&2].1.snapshot().allow_to_fall);
        assert!(
            ground_damage
                .iter()
                .any(|e| e.source == 2 && e.target == 2 && e.damage > 0.0)
        );
        assert!(w.boundaries().is_empty(), "{:?}", w.boundaries());
    }

    #[test]
    fn canopy_death_respects_damage_percent_ground_mux_and_delete_cleanup() {
        for percent in [0.0, -0.5, 1.0] {
            let mut w = world(100.0, percent, true);
            shoot_down(&mut w);
            assert_eq!(
                w.object(2).unwrap().actor.health,
                if percent > 0.0 { 0.0 } else { 100.0 }
            );
            assert_eq!(w.object(2).unwrap().contained_by, None);
            assert!(w.physics[&2].1.snapshot().in_freefall);
        }
        for accepts_death in [false, true] {
            let mut w = world(0.0, 0.5, accepts_death);
            shoot_down(&mut w);
            let rider = w.object(2).unwrap();
            assert_eq!(rider.actor.health, if accepts_death { 75.0 } else { 100.0 });
            assert_eq!(
                rider.contained_by,
                if accepts_death { None } else { Some(1) }
            );
            assert!(!w.physics[&2].1.snapshot().in_freefall);
            w.destroy(1).unwrap();
            assert_eq!(w.object(2).is_some(), accepts_death);
        }
        let mut w = world(100.0, 0.5, true);
        w.destroy(1).unwrap(); // onDelete removes an unreleased rider, without a death callback.
        assert!(w.object(2).is_none());
        assert!(w.parachutes.is_empty());
    }
}
