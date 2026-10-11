//! Object/module world: ThingFactory::newObject / Object::Object construction order,
//! GameLogic object registration and the sleepy-update heap. Ported modules run;
//! every other original module is an explicit inert stub whose constructor effects
//! on shared state (wake frames, random draws) are still applied.
//! No scope switches; frozen probes live separately in probe.rs.
use crate::{
    Actor, Assertion, Command, Definitions, Event, Order, RULES, attack, geometry, scheduler,
};
use rsage_compat::{checksum::Crc, random::RandomStreams};
use scheduler::{Handle, Phase};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const MODULEINTERFACE_UPDATE: u32 = 0x1;
pub const MODULEINTERFACE_BODY: u32 = 0x20;
/// Bounded like GameLogic's object lookup vector; IDs index it directly.
pub const MAX_OBJECT_ID: u32 = 1 << 20;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ModuleData {
    ActiveBody {
        tag: String,
        max_health: f32,
        initial_health: f32,
    },
    AttackUpdate {
        tag: String,
    },
    DiagnosticSleep {
        tag: String,
        frames: u32,
    },
    /// An original module that is not ported: constructed and registered, inert.
    Stub {
        tag: String,
        name: String,
    },
}
impl ModuleData {
    pub fn tag(&self) -> &str {
        match self {
            Self::ActiveBody { tag, .. }
            | Self::AttackUpdate { tag }
            | Self::DiagnosticSleep { tag, .. }
            | Self::Stub { tag, .. } => tag,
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
    /// Object::Object helper module, created before template behaviors.
    #[serde(default)]
    pub helper: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawData {
    pub model: String,
    pub primary_animation: Option<String>,
    pub primary_mode: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThingTemplate {
    pub name: String,
    /// Weapon/body probe projection; required only for the ported attack subset.
    pub definitions: Option<Definitions>,
    /// Behavior array in Object::Object order: helpers first, then template modules.
    pub modules: Vec<ModuleSpec>,
    /// ThingFactory::newObject picks one of these (logic random) when present.
    #[serde(default)]
    pub build_variations: Vec<String>,
    pub draw: Option<DrawData>,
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
    /// Explicit setup provider until original locomotor/outer AI are ported.
    pub aim_inputs: AimInputs,
    /// None means all template modules; a subset is privileged diagnostic setup.
    /// Object helpers are always created.
    pub module_tags: Option<Vec<String>>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub schema_version: u32,
    pub rules: String,
    pub content_fingerprint: String,
    pub seed: u32,
    pub tick_limit: u32,
    pub objects: Vec<Setup>,
    pub commands: Vec<Command>,
    #[serde(default)]
    pub assertions: Vec<Assertion>,
}
#[derive(Debug, Clone, Default, Serialize)]
pub struct Conditions {
    pub attacking: bool,
    pub aiming: bool,
    pub firing: bool,
    pub using_primary: bool,
}
#[derive(Debug, Clone)]
pub struct Object {
    pub actor: Actor,
    pub position: [f32; 3],
    pub template: usize,
    pub modules: Vec<ModuleData>,
    pub conditions: Conditions,
    /// Scheduler handles of this object's update modules, in behavior order.
    handles: Vec<Handle>,
    aim: AimInputs,
    attack: attack::Attack,
    reloading: bool,
    last_shot: Option<u32>,
}
#[derive(Debug, Clone, Serialize)]
pub struct ModuleRef {
    pub object: u32,
    pub slot: usize,
}
impl Object {
    pub fn attack_snapshot(&self) -> attack::Snapshot {
        self.attack.snapshot()
    }
}
#[derive(Debug, Clone)]
pub struct World {
    objects: Vec<Option<Object>>,
    /// GameLogic::m_objVector: object ID -> index into `objects`.
    lookup: Vec<Option<u32>>,
    next_object_id: u32,
    templates: Arc<[ThingTemplate]>,
    scheduler: scheduler::Scheduler,
    module_refs: Vec<ModuleRef>,
    random: RandomStreams,
    commands: Vec<Command>,
    tick: u32,
    next_command: usize,
    config_crc: u32,
    stub_updates: u64,
}
impl World {
    pub fn new(
        s: &Scenario,
        templates: Arc<[ThingTemplate]>,
        fingerprint: &str,
    ) -> Result<Self, String> {
        if s.schema_version != 2
            || s.rules != RULES
            || s.content_fingerprint != fingerprint
            || !(1..=1_000_000).contains(&s.tick_limit)
            || s.objects.is_empty()
            || s.objects.len() > 4096
        {
            return Err("unsupported object scenario version/rules/fingerprint/size".into());
        }
        for (index, template) in templates.iter().enumerate() {
            if let Some(d) = &template.definitions {
                d.validate()?;
            }
            if templates[..index].iter().any(|t| t.name == template.name) {
                return Err(format!("duplicate template {}", template.name));
            }
            for module in &template.modules {
                validate_module(module)?;
            }
        }
        // Configuration identity is serialized once; per-tick checksums are binary.
        let mut config = Crc::default();
        // Presentation draw data is excluded from simulation identity.
        let identity: Vec<_> = templates
            .iter()
            .map(|t| (&t.name, &t.definitions, &t.modules))
            .collect();
        config.update(&serde_json::to_vec(&(s, identity)).map_err(|e| e.to_string())?);
        let mut world = Self {
            objects: vec![],
            lookup: vec![],
            next_object_id: 1,
            templates: templates.clone(),
            scheduler: Default::default(),
            module_refs: vec![],
            random: RandomStreams::new(s.seed),
            commands: s.commands.clone(),
            tick: 0,
            next_command: 0,
            config_crc: config.value(),
            stub_updates: 0,
        };
        for setup in &s.objects {
            world.new_object(setup)?;
        }
        let mut previous = 0;
        for c in &s.commands {
            let object = world.object(c.actor).ok_or("missing command actor")?;
            if c.tick < previous || c.tick >= s.tick_limit || c.player != object.actor.player {
                return Err("invalid command order/ownership/tick".into());
            }
            if !object
                .modules
                .iter()
                .any(|m| matches!(m, ModuleData::AttackUpdate { .. }))
            {
                return Err("command actor has no ported attack update".into());
            }
            if let Order::Engage { target } = c.order
                && !world.object(target).is_some_and(|t| {
                    t.actor.player != c.player && world.templates[t.template].definitions.is_some()
                })
            {
                return Err("missing/friendly/unsupported command target".into());
            }
            previous = c.tick;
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
                        return Err("invalid death assertion".into());
                    }
                    *actor
                }
                Assertion::Shots { actor, .. } => *actor,
            };
            if world.object(id).is_none() {
                return Err("missing assertion object".into());
            }
        }
        Ok(world)
    }
    /// ThingFactory::newObject -> Object::Object -> GameLogic::registerObject.
    fn new_object(&mut self, setup: &Setup) -> Result<u32, String> {
        if setup.player == 0
            || setup
                .position
                .iter()
                .any(|v| !v.is_finite() || v.abs() > 100_000.0)
            || !setup.aim_inputs.relative_angle.is_finite()
            || !setup.aim_inputs.aim_delta.is_finite()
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
        let attack = specs
            .iter()
            .any(|m| matches!(m.data, ModuleData::AttackUpdate { .. }));
        if attack && data.definitions.as_ref().is_none_or(|d| d.range.is_none()) {
            return Err(format!(
                "{}: the ported attack subset needs weapon/range definitions",
                data.name
            ));
        }
        // Body: the first module with a body interface (duplicates are a debug crash).
        let (health, ammo) = match (
            &data.definitions,
            specs.iter().find_map(|m| match m.data {
                ModuleData::ActiveBody { initial_health, .. } => Some(initial_health),
                _ => None,
            }),
        ) {
            (Some(d), Some(_)) => (
                d.initial_health,
                if d.clip_size == 0 {
                    i32::MAX as u32
                } else {
                    d.clip_size
                },
            ),
            (None, Some(initial)) => (initial, 0),
            (_, None) => (0.0, 0),
        };
        // Object::Object: modules are constructed in behavior order; constructor
        // effects run as each module is created, before registration.
        let now = self.tick;
        let mut handles = vec![];
        let mut slots = vec![];
        for (slot, spec) in specs.iter().enumerate() {
            let handle = (spec.interfaces & MODULEINTERFACE_UPDATE != 0).then(|| {
                let handle = self.scheduler.create(spec.phase);
                assert_eq!(handle, self.module_refs.len());
                self.module_refs.push(ModuleRef { object: id, slot });
                handle
            });
            for step in &spec.construct {
                match *step {
                    ConstructStep::Wake { phase, delay } => {
                        self.scheduler
                            .construct_wake(handle.unwrap(), now, delay, phase)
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
                            .construct_wake(handle.unwrap(), now, delay, phase)
                    }
                    ConstructStep::LogicInt { lo, hi } => {
                        self.random.logic.int(lo, hi);
                    }
                    ConstructStep::LogicReal { lo, hi } => {
                        self.random.logic.real(lo, hi);
                    }
                    ConstructStep::ClientReal { lo, hi } => {
                        self.random.client.real(lo, hi);
                    }
                }
            }
            if let Some(handle) = handle {
                handles.push(handle);
                slots.push(slot);
            }
        }
        // GameLogic::registerObject: unscheduled updates wake now (frame >= 1).
        for &handle in &handles {
            self.scheduler.register(handle, now);
        }
        let index = self.objects.len() as u32;
        self.objects.push(Some(Object {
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
            template,
            modules: specs.iter().map(|m| m.data.clone()).collect(),
            conditions: Default::default(),
            handles,
            aim: setup.aim_inputs.clone(),
            attack: Default::default(),
            reloading: false,
            last_shot: None,
        }));
        if self.lookup.len() <= id as usize {
            self.lookup.resize(id as usize + 1, None);
        }
        self.lookup[id as usize] = Some(index);
        Ok(id)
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
    pub fn commands(&self) -> &[Command] {
        &self.commands
    }
    /// Stub update calls so far (diagnostic; not part of the checksum).
    pub fn stub_updates(&self) -> u64 {
        self.stub_updates
    }
    fn index(&self, id: u32) -> Option<usize> {
        self.lookup
            .get(id as usize)
            .copied()
            .flatten()
            .map(|i| i as usize)
    }
    pub fn object(&self, id: u32) -> Option<&Object> {
        self.objects[self.index(id)?].as_ref()
    }
    pub fn tick(&self) -> u32 {
        self.tick
    }
    pub fn query(&self, source: u32, target: u32) -> Option<geometry::Query> {
        let a = self.object(source)?;
        let b = self.object(target)?;
        let r = self.templates[a.template]
            .definitions
            .as_ref()?
            .range
            .as_ref()?;
        let rb = self.templates[b.template]
            .definitions
            .as_ref()?
            .range
            .as_ref()?;
        let (distance_squared, vector) = geometry::boundary_distance(
            a.position,
            b.position,
            r.bounding_circle_radius,
            rb.bounding_circle_radius,
        );
        Some(geometry::Query {
            source,
            target,
            distance_squared,
            vector,
            within_range: geometry::within_range(distance_squared, r.attack_range, r.minimum_range),
        })
    }
    fn input(&self, id: u32) -> attack::Inputs {
        let o = self.object(id).unwrap();
        let victim_alive = o
            .actor
            .target
            .and_then(|t| self.object(t))
            .is_some_and(|t| t.actor.health > 0.0)
            && o.actor
                .target
                .and_then(|t| self.query(id, t))
                .is_some_and(|q| q.within_range);
        attack::Inputs {
            victim_alive,
            relative_angle: o.aim.relative_angle,
            aim_delta: o.aim.aim_delta,
            preventing_aim: o.aim.preventing_aim,
            weapon_status: if self.tick >= o.actor.ready_at {
                attack::WeaponStatus::Ready
            } else {
                attack::WeaponStatus::NotReady
            },
        }
    }
    /// Destroy at an explicit lifecycle boundary; health zero alone retains modules.
    pub fn destroy(&mut self, id: u32) -> Result<(), String> {
        if self.scheduler.current().is_some() {
            return Err("defer destruction until update completes".into());
        }
        let index = self.index(id).ok_or("missing object")?;
        for &handle in &self.objects[index].as_ref().unwrap().handles {
            if self.scheduler.modules()[handle].index().is_some() {
                self.scheduler.remove(handle);
            }
        }
        self.objects[index] = None;
        self.lookup[id as usize] = None;
        Ok(())
    }
    pub fn step(&mut self, mut emit: impl FnMut(Event)) {
        while let Some(c) = self
            .commands
            .get(self.next_command)
            .filter(|c| c.tick == self.tick)
            .cloned()
        {
            if let Some(index) = self.index(c.actor) {
                let tick = self.tick;
                let o = self.objects[index].as_mut().unwrap();
                if o.actor.health > 0.0 {
                    o.actor.target = match c.order {
                        Order::Engage { target } => Some(target),
                        Order::Stop => None,
                    };
                    o.conditions.attacking = o.actor.target.is_some();
                    let mut attack =
                        std::mem::take(&mut self.objects[index].as_mut().unwrap().attack);
                    let context = ObjectContext {
                        world: self,
                        id: c.actor,
                    };
                    match c.order {
                        Order::Engage { .. } => attack.start_with(tick, &context),
                        Order::Stop => attack.stop_with(tick, &context),
                    }
                    let o = self.objects[index].as_mut().unwrap();
                    o.attack = attack;
                    let attack_handles: Vec<Handle> = o
                        .handles
                        .iter()
                        .copied()
                        .filter(|&h| {
                            matches!(
                                o.modules[self.module_refs[h].slot],
                                ModuleData::AttackUpdate { .. }
                            )
                        })
                        .collect();
                    for handle in attack_handles {
                        self.scheduler.wake_ai(handle, tick);
                    }
                }
            }
            self.next_command += 1;
        }
        while let Some(handle) = self.scheduler.begin_due(self.tick) {
            let reference = &self.module_refs[handle];
            let index = self
                .index(reference.object)
                .expect("destroy unregisters modules");
            let slot = reference.slot;
            let sleep = match self.objects[index].as_ref().unwrap().modules[slot] {
                ModuleData::DiagnosticSleep { frames, .. } => frames as i32,
                ModuleData::AttackUpdate { .. } => self.update(index, &mut emit),
                // Unported module: do nothing and sleep until something wakes it.
                ModuleData::Stub { .. } => {
                    self.stub_updates += 1;
                    scheduler::SLEEP_FOREVER as i32
                }
                ModuleData::ActiveBody { .. } => unreachable!("bodies are not update modules"),
            };
            self.scheduler.finish_update(self.tick, sleep);
        }
        // Source condition input projection after updates; Drawable matching stays client-side.
        for o in self.objects.iter_mut().flatten() {
            let a = o.attack.snapshot();
            o.conditions.aiming = a.aiming;
            o.conditions.firing = a.firing;
            o.conditions.using_primary = o.actor.health > 0.0
                && (o.last_shot == Some(self.tick)
                    || (o.conditions.attacking
                        && (self.tick < o.actor.ready_at || a.aiming || a.firing)));
        }
        self.tick += 1;
    }
    fn update(&mut self, index: usize, emit: &mut impl FnMut(Event)) -> i32 {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        let tick = self.tick;
        let mut attack = std::mem::take(&mut self.objects[index].as_mut().unwrap().attack);
        let context = ObjectContext { world: self, id };
        let alive = self.object(id).unwrap().actor.health > 0.0;
        let fired = if alive {
            attack.update_with(tick, &context)
        } else {
            attack.stop_with(tick, &context);
            false
        };
        let sleep = attack
            .snapshot()
            .machine
            .sleep_till
            .saturating_sub(tick)
            .max(1) as i32;
        self.objects[index].as_mut().unwrap().attack = attack;
        let o = self.objects[index].as_mut().unwrap();
        if !fired {
            return sleep;
        }
        let target = o.actor.target.unwrap();
        let d = self.templates[o.template].definitions.as_ref().unwrap();
        let raw_damage = d.damage;
        let reload = d.reload_frames;
        let delay = d.delay_frames;
        let clip = d.clip_size;
        let j = self.index(target).unwrap();
        let victim = self.objects[j].as_mut().unwrap();
        // Victim's body maximum, not the shooter's maximum.
        let victim_definition = self.templates[victim.template]
            .definitions
            .as_ref()
            .unwrap();
        let maximum = victim_definition.max_health;
        let damage = (raw_damage * victim_definition.small_arms_coefficient).max(0.0);
        let before = victim.actor.health;
        if damage > 0.0 {
            victim.actor.health = (before + -damage).clamp(0.0, maximum);
        }
        let health = victim.actor.health;
        let died = before > 0.0 && health == 0.0;
        if died {
            victim.actor.death_tick = Some(tick);
        }
        let source = self.objects[index].as_mut().unwrap();
        source.actor.shots += 1;
        source.actor.ammo -= 1;
        source.last_shot = Some(tick);
        if source.actor.ammo == 0 {
            source.actor.ammo = if clip == 0 { i32::MAX as u32 } else { clip };
            source.actor.ready_at = tick + reload;
            source.reloading = true;
        } else {
            source.actor.ready_at = tick + delay;
            source.reloading = false;
        }
        emit(Event {
            tick,
            source: id,
            target,
            damage,
            clipped_damage: before - health,
            health,
            died,
        });
        sleep
    }
    /// Diagnostic fixture schema v2: word CRC of authoritative state, NOT retail
    /// snapshot/XferCRC compatibility.
    pub fn checksum(&self) -> u32 {
        let mut crc = Crc::default();
        crc.update(b"rsage-object-world-state-v2");
        let mut word = |v: u32| crc.update(&v.to_le_bytes());
        let opt = |v: Option<u32>| v.unwrap_or(u32::MAX);
        word(self.config_crc);
        word(self.tick);
        word(self.next_command as u32);
        word(self.next_object_id);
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
        word(self.objects.len() as u32);
        for o in &self.objects {
            let Some(o) = o else {
                word(0);
                continue;
            };
            let a = &o.actor;
            let s = o.attack.snapshot();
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
                u32::from(o.conditions.attacking),
                u32::from(o.conditions.aiming),
                u32::from(o.conditions.firing),
                u32::from(o.conditions.using_primary),
                o.aim.relative_angle.to_bits(),
                o.aim.aim_delta.to_bits(),
                u32::from(o.aim.preventing_aim),
                u32::from(o.reloading),
                opt(o.last_shot),
                opt(s.machine.current),
                s.machine.sleep_till,
                u32::from(s.machine.initialized),
                u32::from(s.aiming),
                u32::from(s.firing),
            ] {
                word(v);
            }
        }
        crc.value()
    }
    pub fn check_assertion(&self, a: &Assertion) -> bool {
        match *a {
            Assertion::Health { actor, value } => self
                .object(actor)
                .is_some_and(|o| o.actor.health.to_bits() == value.to_bits()),
            Assertion::DeathTick { actor, tick } => self
                .object(actor)
                .is_some_and(|o| o.actor.death_tick == Some(tick)),
            Assertion::Shots { actor, count } => {
                self.object(actor).is_some_and(|o| o.actor.shots == count)
            }
        }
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
        ModuleData::AttackUpdate { .. } => update,
        ModuleData::DiagnosticSleep { frames, .. } => update && (1..=1_000_000).contains(frames),
        ModuleData::Stub { name, .. } => !name.is_empty(),
    };
    let wakes = m.construct.iter().any(|s| {
        matches!(
            s,
            ConstructStep::Wake { .. } | ConstructStep::WakeRandom { .. }
        )
    });
    if !ok || m.data.tag().is_empty() || (wakes && !update) {
        return Err(format!("invalid module {}", m.data.tag()));
    }
    Ok(())
}

struct ObjectContext<'a> {
    world: &'a World,
    id: u32,
}
impl attack::Context for ObjectContext<'_> {
    fn inputs(&self) -> attack::Inputs {
        self.world.input(self.id)
    }
}
