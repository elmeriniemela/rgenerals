//! Deterministic weapon/body, attack-state, scheduled and fixed-position range probes; incomplete object/AI simulation.
//! Timing/damage translations derive from EA's Weapon.cpp, Armor.cpp and ActiveBody.cpp.
//! See docs/LICENSE.md, docs/NOTICE.md and docs/COMBAT.md for scope and attribution.
use crate::{attack, geometry, scheduler, state_machine};
use rsage_compat::{checksum::Crc, random::RandomStreams};
use serde::{Deserialize, Serialize};

pub const SCOPE: &str = "weapon_body_probe_v1";
pub const ATTACK_SCOPE: &str = "attack_state_probe_v1";
pub const SCHEDULED_SCOPE: &str = "scheduled_attack_probe_v1";
pub const RANGE_SCOPE: &str = "positioned_weapon_range_probe_v1";
pub const RULES: &str = "zero_hour_1_04_source_subset_v1";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definitions {
    pub unit: String,
    pub weapon: String,
    pub armor: String,
    pub max_health: f32,
    pub initial_health: f32,
    pub damage: f32,
    pub damage_type: crate::damage_types::DamageType,
    pub armor_table: crate::armor::ArmorTable,
    pub delay_frames: u32,
    pub reload_frames: u32,
    pub clip_size: u32,
    /// `PreAttackDelay` in frames and whether `PreAttackType` is PER_CLIP (else
    /// PER_SHOT; PER_ATTACK is not ported).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub pre_attack_delay: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pre_attack_per_clip: bool,
    /// `RequestAssistRange`: on firing, equal objects this close are asked to assist.
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub request_assist_range: f32,
    /// `DeathType` dealt by this weapon (TheDeathNames).
    #[serde(default = "normal_death", skip_serializing_if = "is_normal_death")]
    pub death_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon_slots: Option<[Option<crate::weapon_set::Candidate>; 3]>,
    /// ProjectileObject weapons: the shell is launched and damages on detonation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projectile: Option<crate::projectile::Weapon>,
    /// `m_antiMask` of the (primary) weapon; the template default is ANTI_GROUND.
    #[serde(default = "default_anti")]
    pub anti: u32,
    /// The weapon's own `WeaponBonus` lines (`WeaponTemplate::m_extraBonus`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bonus: Option<crate::veterancy::BonusSet>,
    pub excluded_modules: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<geometry::RangeDefinition>,
    /// `AutoReloadWhenIdle` in frames (FiringTracker's forced reload; 0 = never).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub auto_reload_when_idle: u32,
    /// `AcceptableAimDelta` in radians.
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub aim_delta: f32,
    /// `AutoReloadsClip = RETURN_TO_BASE`: an empty clip stays OUT_OF_AMMO.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub return_to_base: bool,
    /// SECONDARY and TERTIARY weapons in the ported subset (others only take part
    /// in weapon choice).
    #[serde(default, skip_serializing_if = "no_extra_weapons")]
    pub extra_weapons: [Option<SlotWeapon>; 2],
}
fn no_extra_weapons(v: &[Option<SlotWeapon>; 2]) -> bool {
    v.iter().all(Option::is_none)
}
/// The firing data of one weapon slot (`WeaponTemplate`), as `Definitions` flattens
/// it for the PRIMARY weapon.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotWeapon {
    pub weapon: String,
    pub damage: f32,
    pub damage_type: crate::damage_types::DamageType,
    pub delay_frames: u32,
    pub reload_frames: u32,
    pub clip_size: u32,
    pub pre_attack_delay: u32,
    pub pre_attack_per_clip: bool,
    pub request_assist_range: f32,
    pub death_type: String,
    pub projectile: Option<crate::projectile::Weapon>,
    pub anti: u32,
    pub bonus: Option<crate::veterancy::BonusSet>,
    pub range: Option<geometry::RangeDefinition>,
    pub auto_reload_when_idle: u32,
    pub aim_delta: f32,
    pub return_to_base: bool,
}
impl SlotWeapon {
    /// The flattened weapon part of `d`.
    pub fn of(d: &Definitions) -> Self {
        Self {
            weapon: d.weapon.clone(),
            damage: d.damage,
            damage_type: d.damage_type,
            delay_frames: d.delay_frames,
            reload_frames: d.reload_frames,
            clip_size: d.clip_size,
            pre_attack_delay: d.pre_attack_delay,
            pre_attack_per_clip: d.pre_attack_per_clip,
            request_assist_range: d.request_assist_range,
            death_type: d.death_type.clone(),
            projectile: d.projectile.clone(),
            anti: d.anti,
            bonus: d.bonus.clone(),
            range: d.range.clone(),
            auto_reload_when_idle: d.auto_reload_when_idle,
            aim_delta: d.aim_delta,
            return_to_base: d.return_to_base,
        }
    }
}
impl Definitions {
    /// The firing data of weapon slot `slot` (0 = PRIMARY), if it fires.
    pub fn slot(&self, slot: usize) -> Option<SlotWeapon> {
        if slot == 0 {
            Some(SlotWeapon::of(self))
        } else {
            self.extra_weapons.get(slot - 1)?.clone()
        }
    }
    /// The range of weapon slot `slot`.
    pub fn slot_range(&self, slot: usize) -> Option<&geometry::RangeDefinition> {
        if slot == 0 {
            self.range.as_ref()
        } else {
            self.extra_weapons.get(slot - 1)?.as_ref()?.range.as_ref()
        }
    }
}
fn is_zero_f32(v: &f32) -> bool {
    *v == 0.0
}
fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}
fn normal_death() -> String {
    "NORMAL".into()
}
fn is_normal_death(v: &String) -> bool {
    v == "NORMAL"
}
fn default_anti() -> u32 {
    crate::weapon_set::ANTI_GROUND
}
impl Definitions {
    pub fn validate(&self) -> Result<(), String> {
        if self.range.as_ref().is_some_and(|r| !r.validate())
            || !self.max_health.is_finite()
            || self.max_health <= 0.0
            || !self.initial_health.is_finite()
            || self.initial_health <= 0.0
            || self.initial_health > self.max_health
            || !self.damage.is_finite()
            || self.damage <= 0.0
            || !self.damage_type.supported_health_damage()
            || !self.armor_table.validate()
            || self
                .armor_table
                .0
                .iter()
                .any(|v| !(self.damage * v).is_finite())
            || self.clip_size > i32::MAX as u32
            || self.delay_frames > 1_000_000
            || self.reload_frames > 1_000_000
            || self.weapon_slots.as_ref().is_some_and(|slots| {
                slots[0].as_ref().is_none_or(|primary| {
                    primary.damage != self.damage || primary.damage_type != self.damage_type
                }) || slots
                    .iter()
                    .flatten()
                    .any(|candidate| !candidate.damage.is_finite() || candidate.damage <= 0.0)
            })
        {
            return Err("unsupported weapon/body numeric domain".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub schema_version: u32,
    pub scope: String,
    pub rules: String,
    pub content_fingerprint: String,
    pub seed: u32,
    pub tick_limit: u32,
    pub actors: Vec<ActorSetup>,
    pub commands: Vec<Command>,
    #[serde(default)]
    pub assertions: Vec<Assertion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub positions: Option<Vec<geometry::Placement>>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActorSetup {
    pub id: u32,
    pub player: u32,
    pub unit: String,
}
/// Explicit fixture commands for weapon/attack bindings, not original player messages.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Order {
    Engage { target: u32 },
    Stop,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub tick: u32,
    pub player: u32,
    pub actor: u32,
    pub order: Order,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Assertion {
    Health { actor: u32, value: f32 },
    DeathTick { actor: u32, tick: u32 },
    Shots { actor: u32, count: u32 },
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Actor {
    pub id: u32,
    pub player: u32,
    pub health: f32,
    pub ammo: u32,
    pub ready_at: u32,
    pub target: Option<u32>,
    pub shots: u32,
    pub death_tick: Option<u32>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Event {
    pub tick: u32,
    pub source: u32,
    pub target: u32,
    pub damage: f32,
    pub clipped_damage: f32,
    pub health: f32,
    pub died: bool,
}
#[derive(Debug, Clone)]
pub struct World {
    tick: u32,
    config_crc: Crc,
    actors: Vec<Actor>,
    attacks: Option<Vec<attack::Attack>>,
    scheduler: Option<scheduler::Scheduler>,
    random: RandomStreams,
    definitions: Definitions,
    commands: Vec<Command>,
    next_command: usize,
    positions: Option<Vec<[f32; 3]>>,
}
impl World {
    pub fn new(s: &Scenario, definitions: Definitions, fingerprint: &str) -> Result<Self, String> {
        definitions.validate()?;
        if s.schema_version != 1
            || !matches!(
                s.scope.as_str(),
                SCOPE | ATTACK_SCOPE | SCHEDULED_SCOPE | RANGE_SCOPE
            )
            || s.rules != RULES
        {
            return Err(
                "unsupported scenario schema/scope/rules; only documented weapon/body, attack, scheduler and positioned range probes are implemented"
                    .into(),
            );
        }
        if s.content_fingerprint != fingerprint {
            return Err("scenario content fingerprint differs from mounted profile".into());
        }
        if !(1..=1_000_000).contains(&s.tick_limit) || s.actors.len() != 2 {
            return Err("probe requires two actors and 1..=1000000 ticks".into());
        }
        let mut actors = Vec::new();
        for a in &s.actors {
            if a.id == 0
                || a.id == u32::MAX
                || a.player == 0
                || a.unit != definitions.unit
                || actors.iter().any(|b: &Actor| b.id == a.id)
            {
                return Err("unsupported unit, player or duplicate/reserved actor ID".into());
            }
            actors.push(Actor {
                id: a.id,
                player: a.player,
                health: definitions.initial_health,
                // Explicit fixture setup: Weapon::loadAmmoNow, not normal object creation.
                ammo: if definitions.clip_size == 0 {
                    i32::MAX as u32
                } else {
                    definitions.clip_size
                },
                ready_at: 0,
                target: None,
                shots: 0,
                death_tick: None,
            });
        }
        actors.sort_by_key(|a| a.id);
        if actors[0].player == actors[1].player {
            return Err("probe requires opposing player IDs".into());
        }
        if s.commands.len() > 1_000_000 {
            return Err("too many commands".into());
        }
        let mut previous = 0;
        for c in &s.commands {
            let actor = actors
                .iter()
                .find(|a| a.id == c.actor)
                .ok_or("command refers to missing actor")?;
            if c.tick < previous || c.tick >= s.tick_limit || c.player != actor.player {
                return Err(
                    "command ticks must be sorted/in range and ownership must match".into(),
                );
            }
            previous = c.tick;
            if let Order::Engage { target } = c.order
                && !actors
                    .iter()
                    .any(|a| a.id == target && a.player != actor.player)
            {
                return Err("command target must be a present enemy".into());
            }
        }
        for a in &s.assertions {
            let id = match a {
                Assertion::Health { actor, value } => {
                    if !value.is_finite() || *value < 0.0 {
                        return Err("invalid health assertion".into());
                    }
                    *actor
                }
                Assertion::DeathTick { actor, tick } => {
                    if *tick >= s.tick_limit {
                        return Err("death assertion tick outside run".into());
                    }
                    *actor
                }
                Assertion::Shots { actor, .. } => *actor,
            };
            if !actors.iter().any(|a| a.id == id) {
                return Err("assertion refers to missing actor".into());
            }
        }
        let positions = if s.scope == RANGE_SCOPE {
            if definitions.range.is_none() {
                return Err("positioned range probe requires range definitions".into());
            }
            let placements = s
                .positions
                .as_ref()
                .ok_or("positioned range probe requires positions")?;
            if placements.len() != actors.len() {
                return Err("requires one position per actor".into());
            }
            let mut result = vec![];
            for actor in &actors {
                let matches: Vec<_> = placements.iter().filter(|p| p.actor == actor.id).collect();
                if matches.len() != 1
                    || matches[0]
                        .position
                        .iter()
                        .any(|v| !v.is_finite() || v.abs() > 100_000.0)
                {
                    return Err(
                        "duplicate/missing actor position or unsupported coordinate domain".into(),
                    );
                }
                result.push(matches[0].position);
            }
            Some(result)
        } else {
            if s.positions.is_some() || definitions.range.is_some() {
                return Err("positions/range definitions require positioned range scope".into());
            }
            None
        };
        let config_identity =
            serde_json::to_vec(&(&s.rules, &s.scope, fingerprint, &definitions, &s.commands))
                .map_err(|e| e.to_string())?;
        let mut config_crc = Crc::default();
        config_crc.update(b"rsage-weapon-body-state-v1");
        config_crc.update(&config_identity);
        if let Some(positions) = &positions {
            config_crc.update(b"positioned-range-v1");
            for p in positions {
                for v in p {
                    config_crc.update(&v.to_bits().to_le_bytes());
                }
            }
        }
        let attacks = matches!(s.scope.as_str(), ATTACK_SCOPE | SCHEDULED_SCOPE)
            .then(|| vec![attack::Attack::default(); actors.len()]);
        let scheduler = if s.scope == SCHEDULED_SCOPE {
            // Fixture module registration follows the declared creation order.
            // Include it in configuration identity; old scopes keep their CRCs.
            config_crc.update(&serde_json::to_vec(&s.actors).map_err(|e| e.to_string())?);
            let mut scheduler = scheduler::Scheduler::default();
            for _ in &actors {
                scheduler.create(scheduler::Phase::Normal);
            }
            for setup in &s.actors {
                let index = actors.iter().position(|a| a.id == setup.id).unwrap();
                scheduler.register(index, 0);
            }
            Some(scheduler)
        } else {
            None
        };
        Ok(Self {
            tick: 0,
            config_crc,
            actors,
            attacks,
            scheduler,
            random: RandomStreams::new(s.seed),
            definitions,
            commands: s.commands.clone(),
            next_command: 0,
            positions,
        })
    }
    pub fn tick(&self) -> u32 {
        self.tick
    }
    pub fn actors(&self) -> &[Actor] {
        &self.actors
    }
    pub fn positions(&self) -> Option<&[[f32; 3]]> {
        self.positions.as_deref()
    }
    pub fn range_queries(&self) -> Option<Vec<geometry::Query>> {
        let positions = self.positions.as_ref()?;
        let range = self.definitions.range.as_ref()?;
        Some(
            self.actors
                .iter()
                .enumerate()
                .map(|(i, actor)| {
                    let j = 1 - i; // This scope explicitly validates exactly two actors.
                    let (distance_squared, vector) = geometry::boundary_distance(
                        positions[i],
                        positions[j],
                        range.bounding_circle_radius,
                        range.bounding_circle_radius,
                    );
                    geometry::Query {
                        source: actor.id,
                        target: self.actors[j].id,
                        distance_squared,
                        vector,
                        within_range: geometry::within_range(
                            distance_squared,
                            range.attack_range,
                            range.minimum_range,
                        ),
                    }
                })
                .collect(),
        )
    }
    pub fn attack_states(&self) -> Option<Vec<attack::Snapshot>> {
        self.attacks
            .as_ref()
            .map(|a| a.iter().map(attack::Attack::snapshot).collect())
    }
    pub fn scheduler(&self) -> Option<&scheduler::Scheduler> {
        self.scheduler.as_ref()
    }
    pub fn random(&self) -> &RandomStreams {
        &self.random
    }
    pub fn definitions(&self) -> &Definitions {
        &self.definitions
    }
    pub fn commands(&self) -> &[Command] {
        &self.commands
    }
    /// One exact 30 Hz logic frame. Event sink belongs to caller, never feeds state.
    /// Scheduled scope uses the original heap; earlier probes use ascending IDs.
    pub fn step(&mut self, mut emit: impl FnMut(Event)) {
        while let Some(c) = self
            .commands
            .get(self.next_command)
            .filter(|c| c.tick == self.tick)
        {
            let i = self.actors.iter().position(|a| a.id == c.actor).unwrap();
            if self.actors[i].health > 0.0 {
                self.actors[i].target = match c.order {
                    Order::Engage { target } => Some(target),
                    Order::Stop => None,
                };
                let alive = self.actors[i]
                    .target
                    .and_then(|target| self.actors.iter().find(|a| a.id == target))
                    .is_some_and(|a| a.health > 0.0);
                if let Some(attacks) = &mut self.attacks {
                    let input = fixture_input(alive, self.tick, self.actors[i].ready_at);
                    match c.order {
                        Order::Engage { .. } => attacks[i].start(self.tick, input),
                        Order::Stop => attacks[i].stop(self.tick, input),
                    }
                }
                if let Some(scheduler) = &mut self.scheduler {
                    scheduler.wake_ai(i, self.tick);
                }
            }
            self.next_command += 1;
        }
        if self.scheduler.is_some() {
            while let Some(i) = self.scheduler.as_mut().unwrap().begin_due(self.tick) {
                self.update_actor(i, &mut emit);
                // Only the fixture attack binding is registered, with a one-frame
                // return. Full AIUpdateInterface sleep computation is not ported.
                self.scheduler.as_mut().unwrap().finish_update(self.tick, 1);
            }
        } else {
            for i in 0..self.actors.len() {
                self.update_actor(i, &mut emit);
            }
        }
        self.tick += 1;
    }
    fn update_actor(&mut self, i: usize, emit: &mut impl FnMut(Event)) {
        let source = &self.actors[i];
        if source.health <= 0.0 {
            if let Some(attacks) = &mut self.attacks {
                attacks[i].stop(self.tick, fixture_input(false, self.tick, source.ready_at));
            }
            return;
        }
        let Some(j) = source
            .target
            .and_then(|id| self.actors.iter().position(|a| a.id == id))
        else {
            return;
        };
        if let Some(attacks) = &mut self.attacks {
            if !attacks[i].update(
                self.tick,
                fixture_input(self.actors[j].health > 0.0, self.tick, source.ready_at),
            ) {
                return;
            }
        } else if self.tick < source.ready_at || self.actors[j].health <= 0.0 {
            return;
        }
        // Explicit positioned weapon-probe fire-attempt gate, not full attack AI.
        if self
            .range_queries()
            .is_some_and(|queries| !queries[i].within_range)
        {
            return;
        }
        // ArmorTemplate::adjustDamage followed by ActiveBody damage scalar 1.
        let amount = self
            .definitions
            .armor_table
            .adjust_damage(self.definitions.damage_type, self.definitions.damage);
        let victim = &mut self.actors[j];
        let before = victim.health;
        if amount > 0.0 {
            victim.health = (victim.health + -amount).clamp(0.0, self.definitions.max_health);
        }
        let died = before > 0.0 && victim.health == 0.0;
        if died {
            victim.death_tick = Some(self.tick);
        }
        let event = Event {
            tick: self.tick,
            source: self.actors[i].id,
            target: self.actors[j].id,
            damage: amount,
            clipped_damage: before - self.actors[j].health,
            health: self.actors[j].health,
            died,
        };
        // Weapon::privateFireWeapon: clip exhaustion replaces inter-shot delay.
        let a = &mut self.actors[i];
        a.shots += 1;
        a.ammo -= 1;
        if a.ammo == 0 {
            a.ammo = if self.definitions.clip_size == 0 {
                i32::MAX as u32
            } else {
                self.definitions.clip_size
            };
            a.ready_at = self.tick + self.definitions.reload_frames;
        } else {
            a.ready_at = self.tick + self.definitions.delay_frames;
        }
        emit(event);
    }
    /// Probe-specific canonical schema, NOT retail snapshot/XferCRC compatibility.
    pub fn checksum(&self) -> u32 {
        let mut crc = self.config_crc;
        let mut word = |v: u32| crc.update(&v.to_le_bytes());
        word(self.tick);
        word(self.next_command as u32);
        for a in &self.actors {
            for v in [
                a.id,
                a.player,
                a.health.to_bits(),
                a.ammo,
                a.ready_at,
                a.target.unwrap_or(0),
                a.shots,
                a.death_tick.unwrap_or(u32::MAX),
            ] {
                word(v);
            }
        }
        if let Some(attacks) = &self.attacks {
            word(0x41545431); // Separate versioned attack-binding state extension.
            for a in attacks {
                let s = a.snapshot();
                for v in [
                    s.machine.current.unwrap_or(state_machine::DONE),
                    s.machine.sleep_till,
                    u32::from(s.machine.initialized),
                    u32::from(s.aiming),
                    u32::from(s.firing),
                ] {
                    word(v);
                }
            }
        }
        if let Some(scheduler) = &self.scheduler {
            word(0x53434831); // SCH1: slots and resident heap order are authoritative.
            word(scheduler.current().map_or(u32::MAX, |id| id as u32));
            word(scheduler.modules().len() as u32);
            for module in scheduler.modules() {
                word(module.priority());
                word(module.phase() as u32);
                word(module.index().map_or(u32::MAX, |index| index as u32));
            }
            word(scheduler.heap().len() as u32);
            for &id in scheduler.heap() {
                word(id as u32);
            }
        }
        for stream in [&self.random.logic, &self.random.client, &self.random.audio] {
            word(stream.base_seed);
            for v in stream.state() {
                word(v);
            }
        }
        crc.value()
    }
    pub fn check_assertion(&self, a: &Assertion) -> bool {
        match *a {
            Assertion::Health { actor, value } => self
                .actors
                .iter()
                .find(|a| a.id == actor)
                .is_some_and(|a| a.health.to_bits() == value.to_bits()),
            Assertion::DeathTick { actor, tick } => self
                .actors
                .iter()
                .find(|a| a.id == actor)
                .is_some_and(|a| a.death_tick == Some(tick)),
            Assertion::Shots { actor, count } => self
                .actors
                .iter()
                .find(|a| a.id == actor)
                .is_some_and(|a| a.shots == count),
        }
    }
}

fn fixture_input(victim_alive: bool, tick: u32, ready_at: u32) -> attack::Inputs {
    attack::Inputs {
        victim_alive,
        relative_angle: 0.0,
        aim_delta: 0.0,
        preventing_aim: false,
        orientation: None,
        weapon_status: if tick >= ready_at {
            attack::WeaponStatus::Ready
        } else {
            attack::WeaponStatus::NotReady
        },
    }
}
