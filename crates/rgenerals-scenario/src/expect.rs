//! Tick-anchored scenario expectations, checked by the installed gameplay tests (D35).
//! Each one is checked once, after its tick is simulated; observation never feeds
//! back into the world.
use crate::World;
use serde::{Deserialize, Serialize};

/// One observable fact about one object after `tick`. Every given field must hold.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expectation {
    pub tick: u32,
    pub object: u32,
    /// What happens at this point, the failure message of a gameplay test.
    pub see: String,
    /// AI state name, for example `AI_MOVE_TO`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// Horizontal position within `within` (default 20) of this point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub near: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within: Option<f32>,
    /// Height above the logical terrain, within one unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub altitude: Option<f32>,
    /// Height above the logical terrain is at least this (airborne, or above a
    /// surface below).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_altitude: Option<f32>,
    /// Height above the logical terrain is at most this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_altitude: Option<f32>,
    /// The drawn model's height above the logical terrain (altitude plus the
    /// drawable's instance lift), within one unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawn_altitude: Option<f32>,
    /// Orientation in degrees (counterclockwise from +x), within five degrees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facing: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<f32>,
    /// Health is below the object's maximum (true) or at it (false).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub damaged: Option<bool>,
    /// Health is at least this (for damage or healing over time, whose exact sum
    /// moves with timing).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_health: Option<f32>,
    /// Health is at most this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_health: Option<f32>,
    /// Cumulative shots fired.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shots: Option<u32>,
    /// Shots fired is at least this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_shots: Option<u32>,
    /// `Drawable::drawHealing` shows the healing (repair wrench) icon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub healing_icon: Option<bool>,
    /// A StickyBombUpdate charge as `Drawable::drawBombed` shows it over its target:
    /// [target, whole seconds left on a timed charge's countdown (0 for a remote one)].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charge: Option<[u32; 2]>,
    /// Exactly these logic-set model conditions (`World::model_flags`), for example
    /// `DOCKING`, `CARRYING` or `EXPLODED_FLAILING`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flags: Option<Vec<String>>,
    /// [GarrisonGun drawables, those showing their FIRING_A muzzle flash] of an
    /// enclosing garrison.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub garrison_guns: Option<[usize; 2]>,
    /// Exactly the model conditions the weapon set flags mirror
    /// (`weapon_set::model_conditions`), for example `WEAPONSET_CRATEUPGRADE_ONE`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon_sets: Option<Vec<String>>,
    /// `getAmmoPipShowingInfo`: [clip size, remaining] of the ShowsAmmoPips weapon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ammo_pips: Option<[u32; 2]>,
    /// Persistent `SubObjectsUpgrade` overrides, in order; true hides a sub-object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subobjects: Option<Vec<(String, bool)>>,
    /// The current weapon slot (0 primary).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dead: Option<bool>,
    /// StructureCollapseUpdate or StructureToppleUpdate finished and keeps its rubble.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_collapse: Option<bool>,
    /// A surviving player reported as winner by the skirmish victory rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub winner: Option<u32>,
    /// Object is no longer in the authoritative world.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed: Option<bool>,
    /// Riding inside the given container (or, with 0, inside nothing).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inside: Option<u32>,
    /// The object's shroud status is clear to this player (it is seen).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clear_to: Option<u32>,
    /// The object is fogged or shrouded to this player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unseen_by: Option<u32>,
    /// The cell under the object is fogged (seen before, not black) for this player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fogged_to: Option<u32>,
    /// Controlling player (a garrisoned building takes its occupants' player).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<u32>,
    /// `Player::hasRadar` of this object's player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radar: Option<bool>,
    /// Team name (a skirmish's map objects, slot players and their AI teams).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
    /// Whether this object's runtime Team instance has activated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_active: Option<bool>,
    /// The object's attack priority set name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack_set: Option<String>,
    /// The AI's attitude (AttitudeType: -2 sleep to 2 aggressive).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attitude: Option<i8>,
    /// Thing template name (objects created during play).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub construction: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub money: Option<u32>,
    /// The object's player's `ScoreKeeper::calculateScore`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<i32>,
    /// The object's player's ACT_SUPERPOWER powers used
    /// (`AcademyStats::recordSpecialPowerUsed`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub powers_used: Option<u32>,
    /// The object's player's `Energy::getProduction` (zero while sabotaged).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<i32>,
    /// DISABLED_HACKED (a Hacker's or Black Lotus's hack).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hacked: Option<bool>,
    /// DISABLED_SUBDUED (subdual damage reached the maximum health).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subdued: Option<bool>,
    /// DISABLED_EMP now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emp: Option<bool>,
    /// OBJECT_STATUS_AFLAME (FlammableUpdate burning).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aflame: Option<bool>,
    /// The drawable's shadows were switched off (a neutron scorch blast's shrubbery).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadowless: Option<bool>,
    /// Supply boxes the object carries (a supply truck).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boxes: Option<i32>,
    /// Supply boxes a warehouse still stores.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stored: Option<i32>,
    /// Entries in the producer's production queue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queued: Option<u32>,
    /// Percent complete of the producer's head queue entry, within one point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<f32>,
    /// Experience points of a trainable object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub experience: Option<i32>,
    /// VeterancyLevel: 0 regular, 1 veteran, 2 elite, 3 heroic.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
    /// The object's owner has been defeated by the victory conditions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defeated: Option<bool>,
    /// The music track the scripts last started (MUSIC_SET_TRACK).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub music: Option<String>,
    /// The end-of-game scripts' state: the open window (`victory`, `defeat`,
    /// `local_defeat`, `observer`), `over` once MSG_CLEAR_GAME_DATA is sent, or `none`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ending: Option<String>,
    /// Move sounds started (`AIInternalMoveToState::startMoveSound` calls).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub move_sounds: Option<u32>,
    /// Whether the turret's TurretMoveLoop plays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turret_sound: Option<bool>,
    /// Exactly these weapon bonus conditions (`TheWeaponBonusNames`), for example
    /// `HORDE` or `ENTHUSIASTIC`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bonuses: Option<Vec<String>>,
    /// OBJECT_STATUS_STEALTHED, detected or not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stealthed: Option<bool>,
    /// The template a disguised object shows other players (`""` undisguised).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disguised_as: Option<String>,
    /// [CommandButton name, `ControlBar::getCommandAvailability` for the object]:
    /// `Hidden`, `Restricted`, `Done`, `NotReady` or `Ready`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub button: Option<[String; 2]>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Outcome {
    #[serde(flatten)]
    pub expectation: Expectation,
    /// None until the tick is reached.
    pub passed: Option<bool>,
    /// Observed values when checked.
    pub observed: String,
}

#[derive(Debug, Clone)]
pub struct Checker {
    pub outcomes: Vec<Outcome>,
}
impl Checker {
    pub fn new(expectations: &[Expectation]) -> Self {
        Self {
            outcomes: expectations
                .iter()
                .map(|e| Outcome {
                    expectation: e.clone(),
                    passed: None,
                    observed: String::new(),
                })
                .collect(),
        }
    }
    /// Call after every simulated tick.
    pub fn observe(&mut self, world: &World) {
        let tick = world.tick();
        if !self.outcomes.iter().any(|o| o.expectation.tick == tick) {
            return;
        }
        let ai = world.ai_views().unwrap_or_default();
        for o in self
            .outcomes
            .iter_mut()
            .filter(|o| o.expectation.tick == tick)
        {
            let e = &o.expectation;
            let object = world.core().object(e.object);
            let Some(object) = object else {
                let winners = world.core().victory_report().map(|v| v.winners);
                o.passed = Some(
                    e.removed == Some(true)
                        && e.winner
                            .is_none_or(|p| winners.as_ref().is_some_and(|w| w.contains(&p))),
                );
                o.observed = match winners.filter(|w| !w.is_empty()) {
                    Some(w) => format!("object missing, winners {w:?}"),
                    None => "object missing".into(),
                };
                continue;
            };
            let actor = &object.actor;
            let state = ai.iter().find(|v| v.id == e.object).and_then(|v| v.state);
            let [x, y, z] = object.position;
            let altitude_above_ground = world
                .core()
                .terrain()
                .and_then(|t| t.sample(x, y).ok())
                .map(|g| z - g.height);
            let distance = e
                .near
                .map(|[nx, ny]| ((x - nx).powi(2) + (y - ny).powi(2)).sqrt());
            let dead = actor.death_tick.is_some_and(|t| t <= tick);
            let construction = world.core().construction_report();
            let site = construction.and_then(|c| c.sites.get(&e.object));
            let player = construction.and_then(|c| c.players.get(&actor.player));
            let queue = world
                .core()
                .production_report()
                .and_then(|p| p.queues.get(&e.object));
            o.passed = Some(
                e.winner.is_none_or(|p| {
                    world
                        .core()
                        .victory_report()
                        .is_some_and(|v| v.winners.contains(&p))
                }) && e
                    .construction
                    .is_none_or(|p| site.is_some_and(|s| s.percent == p))
                    && e.money.is_none_or(|m| player.is_some_and(|p| p.money == m))
                    && e.score
                        .is_none_or(|s| world.core().calculate_score(actor.player) == s)
                    && e.powers_used
                        .is_none_or(|n| powers_used(world, actor.player) == n)
                    && e.radar
                        .is_none_or(|radar| world.core().has_radar(actor.player) == radar)
                    && e.team_active
                        .is_none_or(|active| world.core().team_active(e.object) == Some(active))
                    && e.attack_set
                        .as_deref()
                        .is_none_or(|set| world.core().attack_set_name(e.object) == Some(set))
                    && e.attitude
                        .is_none_or(|a| attitude(world, e.object) == Some(a))
                    && e.power
                        .is_none_or(|m| player.is_some_and(|p| p.output() == m))
                    && e.hacked.is_none_or(|h| object.hacked() == h)
                    && e.subdued.is_none_or(|h| object.subdued() == h)
                    && e.emp
                        .is_none_or(|h| world.core().emp_disabled(e.object) == h)
                    && e.aflame.is_none_or(|a| world.core().aflame(e.object) == a)
                    && e.shadowless
                        .is_none_or(|s| world.core().shadows_disabled(e.object) == s)
                    && e.boxes
                        .is_none_or(|b| world.core().truck_boxes(e.object) == Some(b))
                    && e.stored
                        .is_none_or(|b| world.core().warehouse_boxes(e.object) == Some(b))
                    && e.queued
                        .is_none_or(|n| queue.is_some_and(|q| q.entries.len() == n as usize))
                    && e.progress.is_none_or(|p| {
                        queue
                            .and_then(|q| q.entries.first())
                            .is_some_and(|h| (h.percent - p).abs() <= 1.0)
                    })
                    && e.removed != Some(true)
                    && e.inside
                        .is_none_or(|c| world.core().contained_by(e.object).unwrap_or(0) == c)
                    && e.clear_to
                        .is_none_or(|p| world.core().object_clear_to(e.object, p))
                    && e.unseen_by
                        .is_none_or(|p| !world.core().object_clear_to(e.object, p))
                    && e.fogged_to.is_none_or(|p| {
                        let at = [x, y];
                        world.core().shroud_status(p, at)
                            == Some(rgenerals_sim::shroud::Status::Fogged)
                    })
                    && e.player.is_none_or(|p| actor.player == p)
                    && e.team
                        .as_deref()
                        .is_none_or(|t| world.core().team_name(e.object) == Some(t))
                    && e.unit
                        .as_deref()
                        .is_none_or(|u| unit_name(world, e.object) == Some(u))
                    && e.state.as_deref().is_none_or(|s| state == Some(s))
                    && distance.is_none_or(|d| d <= e.within.unwrap_or(20.0))
                    && e.altitude.is_none_or(|a| {
                        altitude_above_ground.is_some_and(|h| (h - a).abs() <= 1.0)
                    })
                    && e.drawn_altitude.is_none_or(|a| {
                        altitude_above_ground
                            .is_some_and(|h| (h + object.conditions.instance_z - a).abs() <= 1.0)
                    })
                    && e.facing.is_none_or(|f| {
                        world.core().orientation(e.object).is_some_and(|a| {
                            let d = (a.to_degrees() - f).rem_euclid(360.0);
                            d.min(360.0 - d) <= 5.0
                        })
                    })
                    && e.health.is_none_or(|h| actor.health == h)
                    && e.damaged.is_none_or(|d| {
                        world
                            .core()
                            .max_health_of(e.object)
                            .is_some_and(|m| (actor.health < m) == d)
                    })
                    && e.min_health.is_none_or(|h| actor.health >= h)
                    && e.max_health.is_none_or(|h| actor.health <= h)
                    && e.min_altitude
                        .is_none_or(|a| altitude_above_ground.is_some_and(|h| h >= a))
                    && e.max_altitude
                        .is_none_or(|a| altitude_above_ground.is_some_and(|h| h <= a))
                    && e.shots.is_none_or(|s| actor.shots == s)
                    && e.min_shots.is_none_or(|s| actor.shots >= s)
                    && e.slot.is_none_or(|s| object.current_slot() == s)
                    && e.weapon_sets.as_ref().is_none_or(|w| {
                        rgenerals_sim::weapon_set::model_conditions(object.weapon_set_flags)
                            .eq(w.iter().map(String::as_str))
                    })
                    && e.healing_icon
                        .is_none_or(|h| world.core().healing_icon(e.object) == h)
                    && e.charge.is_none_or(|[target, seconds]| {
                        world
                            .core()
                            .sticky_bomb(e.object)
                            .is_some_and(|(t, die, _)| {
                                let now = world.core().tick();
                                t == target
                                    && die.map_or(0, |d| d.saturating_sub(now).div_ceil(30))
                                        == seconds
                            })
                    })
                    && e.button.as_ref().is_none_or(|[name, want]| {
                        world.core().command_button(name).is_some_and(|b| {
                            format!("{:?}", world.core().command_availability(e.object, b)) == *want
                        })
                    })
                    && e.flags
                        .as_ref()
                        .is_none_or(|f| world.core().model_flags(e.object) == *f)
                    && e.garrison_guns.is_none_or(|[n, flashing]| {
                        let guns = world.core().garrison_guns(e.object);
                        guns.len() == n
                            && guns.iter().filter(|g| g.flash_frame != 0).count() == flashing
                    })
                    && e.ammo_pips.is_none_or(|[total, full]| {
                        world.core().ammo_pips(e.object) == Some((total, full))
                    })
                    && e.subobjects.as_ref().is_none_or(|v| {
                        world.core().subobject_visibility(e.object) == v.as_slice()
                    })
                    && e.dead.is_none_or(|d| dead == d)
                    && e.post_collapse
                        .is_none_or(|d| world.core().post_collapse(e.object) == d)
                    && e.defeated
                        .is_none_or(|d| world.core().player_defeated(actor.player) == d)
                    && e.music
                        .as_ref()
                        .is_none_or(|m| music(world).is_some_and(|t| t == m))
                    && e.ending.as_ref().is_none_or(|m| ending(world) == m)
                    && e.bonuses
                        .as_ref()
                        .is_none_or(|b| *b == bonuses(world, e.object))
                    && e.stealthed
                        .is_none_or(|s| world.core().stealthed(e.object) == s)
                    && e.disguised_as
                        .as_ref()
                        .is_none_or(|d| disguised_as(world, e.object) == d)
                    && {
                        let s = world.core().sounding(e.object).unwrap_or_default();
                        e.move_sounds.is_none_or(|m| s.move_sounds == m)
                            && e.turret_sound.is_none_or(|t| s.turret == t)
                    }
                    && {
                        let veterancy = world.core().veterancy_of(e.object);
                        e.experience
                            .is_none_or(|x| veterancy.is_some_and(|(xp, _)| xp == x))
                            && e.level
                                .is_none_or(|l| veterancy.is_some_and(|(_, level)| level == l))
                    },
            );
            o.observed = describe(world, e.object);
        }
    }
}

/// The weapon bonus condition names an object holds, in `TheWeaponBonusNames` order.
fn bonuses(world: &World, id: u32) -> Vec<String> {
    let flags = world.core().weapon_bonus_conditions(id).unwrap_or(0);
    rgenerals_assets::data::table::names("TheWeaponBonusNames")
        .unwrap_or(&[])
        .iter()
        .enumerate()
        .filter(|(i, _)| flags & (1 << i) != 0)
        .map(|(_, n)| (*n).to_owned())
        .collect()
}

/// Reject expectations that can never be checked.
pub fn validate(expectations: &[Expectation], world: &World, tick_limit: u32) -> crate::Result<()> {
    for e in expectations {
        if e.removed == Some(true)
            && (e.state.is_some()
                || e.near.is_some()
                || e.altitude.is_some()
                || e.min_altitude.is_some()
                || e.max_altitude.is_some()
                || e.drawn_altitude.is_some()
                || e.facing.is_some()
                || e.health.is_some()
                || e.min_health.is_some()
                || e.damaged.is_some()
                || e.max_health.is_some()
                || e.shots.is_some()
                || e.min_shots.is_some()
                || e.slot.is_some()
                || e.ammo_pips.is_some()
                || e.subobjects.is_some()
                || e.healing_icon.is_some()
                || e.charge.is_some()
                || e.button.is_some()
                || e.flags.is_some()
                || e.garrison_guns.is_some()
                || e.weapon_sets.is_some()
                || e.dead.is_some()
                || e.post_collapse.is_some()
                || e.construction.is_some()
                || e.money.is_some()
                || e.score.is_some()
                || e.powers_used.is_some()
                || e.radar.is_some()
                || e.power.is_some()
                || e.hacked.is_some()
                || e.subdued.is_some()
                || e.emp.is_some()
                || e.aflame.is_some()
                || e.shadowless.is_some()
                || e.boxes.is_some()
                || e.stored.is_some()
                || e.queued.is_some()
                || e.progress.is_some()
                || e.experience.is_some()
                || e.level.is_some()
                || e.bonuses.is_some()
                || e.stealthed.is_some()
                || e.disguised_as.is_some()
                || e.defeated.is_some()
                || e.music.is_some()
                || e.ending.is_some()
                || e.move_sounds.is_some()
                || e.turret_sound.is_some()
                || e.inside.is_some()
                || e.clear_to.is_some()
                || e.unseen_by.is_some()
                || e.fogged_to.is_some()
                || e.player.is_some()
                || e.team.is_some()
                || e.team_active.is_some()
                || e.attack_set.is_some()
                || e.attitude.is_some()
                || e.unit.is_some())
        {
            return Err(crate::Error(
                "removed expectation cannot assert live object fields".into(),
            ));
        }
        if e.tick == 0 || e.tick > tick_limit {
            return Err(crate::Error(format!(
                "expectation tick {} outside 1..={tick_limit}",
                e.tick
            )));
        }
        if world.core().object(e.object).is_none() && world.core().construction_report().is_none() {
            return Err(crate::Error(format!(
                "expectation object {} is not in the initial world",
                e.object
            )));
        }
    }
    Ok(())
}

fn disguised_as(world: &World, id: u32) -> &str {
    let core = world.core();
    core.disguised_as(id)
        .map_or("", |t| core.templates()[t].name.as_str())
}

fn powers_used(world: &World, player: u32) -> u32 {
    world
        .core()
        .academy(player)
        .map_or(0, |a| a.special_powers_used)
}

fn ending(world: &World) -> &'static str {
    use rgenerals_sim::scripts::Outcome;
    let Some(e) = world.core().script_engine().map(|engine| &engine.ending) else {
        return "none";
    };
    if e.game_over() {
        return "over";
    }
    match e.window {
        Some((Outcome::Victory, _)) => "victory",
        Some((Outcome::Defeat, _)) => "defeat",
        Some((Outcome::LocalDefeat, _)) => "local_defeat",
        Some((Outcome::Observer, _)) => "observer",
        None => "none",
    }
}
fn music(world: &World) -> Option<&str> {
    let engine = world.core().script_engine()?;
    engine.music.as_ref().map(|m| m.track.as_str())
}

/// Read-only compact observation shared by probes and expectation reports.
fn unit_name(world: &World, id: u32) -> Option<&str> {
    let o = world.core().object(id)?;
    Some(world.core().templates()[o.template].name.as_str())
}
pub fn describe(world: &World, id: u32) -> String {
    let Some(object) = world.core().object(id) else {
        return "object missing".into();
    };
    let actor = &object.actor;
    let ai = world.ai_views().unwrap_or_default();
    let state = ai.iter().find(|v| v.id == id).and_then(|v| v.state);
    let [x, y, z] = object.position;
    let altitude_above_ground = world
        .core()
        .terrain()
        .and_then(|t| t.sample(x, y).ok())
        .map(|g| z - g.height);
    let dead = actor.death_tick.is_some_and(|t| t <= world.tick());
    let construction = world.core().construction_report();
    let site = construction.and_then(|c| c.sites.get(&id));
    let player = construction.and_then(|c| c.players.get(&actor.player));
    let queue = world
        .core()
        .production_report()
        .and_then(|p| p.queues.get(&id));
    let defeated = world.core().player_defeated(actor.player);
    let mut observed = format!(
        "state {} at ({x:.0}, {y:.0}) health {} shots {} slot {}{}",
        state.unwrap_or("-"),
        actor.health,
        actor.shots,
        object.current_slot(),
        if dead { " dead" } else { "" }
    );
    if let Some(h) = altitude_above_ground.filter(|h| *h > 0.0) {
        observed.push_str(&format!(" altitude {h:.1}"));
    }
    if let Some(a) = world.core().orientation(id) {
        observed.push_str(&format!(" facing {:.0}", a.to_degrees().rem_euclid(360.0)));
    }
    if object.conditions.instance_z != 0.0 {
        observed.push_str(&format!(
            " drawn {:.1} higher",
            object.conditions.instance_z
        ));
    }
    let flags = world.core().model_flags(id);
    if !flags.is_empty() {
        observed.push_str(&format!(" flags {}", flags.join(" ")));
    }
    if defeated {
        observed.push_str(" owner defeated");
    }
    let held = bonuses(world, id);
    if !held.is_empty() {
        observed.push_str(&format!(" bonuses {}", held.join(" ")));
    }
    if world.core().stealthed(id) {
        observed.push_str(" stealthed");
    }
    if world.core().disguised_as(id).is_some() {
        observed.push_str(&format!(" disguised as {}", disguised_as(world, id)));
    }
    if let Some(track) = music(world) {
        observed.push_str(&format!(" music {track}"));
    }
    observed.push_str(&format!(" ending {}", ending(world)));
    if let Some(s) = world.core().sounding(id) {
        observed.push_str(&format!(
            " move sounds {} turret sound {}",
            s.move_sounds, s.turret
        ));
    }
    if let Some(v) = world
        .core()
        .victory_report()
        .filter(|v| !v.winners.is_empty())
    {
        observed.push_str(&format!(" winners {:?}", v.winners));
    }
    if let Some(c) = world.core().contained_by(id) {
        observed.push_str(&format!(" inside {c}"));
    }
    if !world.core().subobject_visibility(id).is_empty() {
        observed.push_str(&format!(
            " subobjects {:?}",
            world.core().subobject_visibility(id)
        ));
    }
    observed.push_str(&format!(" player {}", actor.player));
    if let Some(t) = world.core().team_name(id) {
        observed.push_str(&format!(" team {t}"));
        if let Some(active) = world.core().team_active(id) {
            observed.push_str(if active { " active" } else { " inactive" });
        }
    }
    if let Some(set) = world.core().attack_set_name(id) {
        observed.push_str(&format!(" attack set {set}"));
    }
    if let Some(a) = attitude(world, id).filter(|&a| a != 0) {
        observed.push_str(&format!(" attitude {a}"));
    }
    if let Some(u) = unit_name(world, id) {
        observed.push_str(&format!(" unit {u}"));
    }
    if !world.core().riders(id).is_empty() {
        observed.push_str(&format!(" riders {:?}", world.core().riders(id)));
    }
    if let Some((xp, level)) = world.core().veterancy_of(id).filter(|(xp, _)| *xp > 0) {
        observed.push_str(&format!(" experience {xp} level {level}"));
    }
    if let Some(b) = world.core().truck_boxes(id) {
        observed.push_str(&format!(" carrying {b}"));
    }
    if let Some(b) = world.core().warehouse_boxes(id) {
        observed.push_str(&format!(" stored {b}"));
    }
    if let Some(s) = site {
        observed.push_str(&format!(" construction {}", s.percent));
    }
    if world.core().object(id).is_some_and(|o| o.hacked()) {
        observed.push_str(" hacked");
    }
    if world.core().object(id).is_some_and(|o| o.subdued()) {
        observed.push_str(" subdued");
    }
    if world.core().emp_disabled(id) {
        observed.push_str(" emp");
    }
    if world.core().aflame(id) {
        observed.push_str(" aflame");
    }
    if world.core().shadows_disabled(id) {
        observed.push_str(" shadowless");
    }
    if let Some(p) = player {
        observed.push_str(&format!(
            " money {} power {} score {} powers used {}",
            p.money,
            p.production,
            world.core().calculate_score(actor.player),
            powers_used(world, actor.player)
        ));
    }
    if let Some(q) = queue {
        observed.push_str(&format!(
            " queued {} progress {:.1}",
            q.entries.len(),
            q.entries.first().map_or(0.0, |h| h.percent)
        ));
    }
    observed
}

fn attitude(world: &crate::world::World, id: u32) -> Option<i8> {
    Some(world.core().object(id)?.ai()?.attitude())
}
