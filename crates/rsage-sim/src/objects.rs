//! Object/module foundation. Original algorithms with explicit incomplete providers.
//! No scope switches; frozen probes live separately in probe.rs.
use crate::{
    Actor, Assertion, Command, Definitions, Event, Order, RULES, attack, geometry, scheduler,
};
use rsage_compat::{checksum::Crc, random::RandomStreams};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ModuleData {
    ActiveBody { tag: String },
    AttackUpdate { tag: String },
    DiagnosticSleep { tag: String, frames: u32 },
    Unsupported { tag: String, name: String },
}
impl ModuleData {
    pub fn tag(&self) -> &str {
        match self {
            Self::ActiveBody { tag }
            | Self::AttackUpdate { tag }
            | Self::DiagnosticSleep { tag, .. }
            | Self::Unsupported { tag, .. } => tag,
        }
    }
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
    pub definitions: Definitions,
    pub modules: Vec<ModuleData>,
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
    pub id: u32,
    pub player: u32,
    pub unit: String,
    pub position: [f32; 3],
    /// Explicit setup provider until original locomotor/outer AI are ported.
    pub aim_inputs: AimInputs,
    /// None means all modules; named subset is privileged diagnostic setup only.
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
    templates: Arc<[ThingTemplate]>,
    scheduler: scheduler::Scheduler,
    module_refs: Vec<ModuleRef>,
    random: RandomStreams,
    commands: Vec<Command>,
    tick: u32,
    next_command: usize,
    config: Vec<u8>,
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
            template.definitions.validate()?;
            if templates[..index]
                .iter()
                .any(|t| t.definitions.unit == template.definitions.unit)
            {
                return Err(format!("duplicate template {}", template.definitions.unit));
            }
            for (slot, module) in template.modules.iter().enumerate() {
                if module.tag().is_empty()
                    || template.modules[..slot]
                        .iter()
                        .any(|m| m.tag() == module.tag())
                {
                    return Err(format!(
                        "empty/duplicate template module tag {}",
                        module.tag()
                    ));
                }
            }
        }
        let mut world = Self {
            objects: vec![],
            templates: templates.clone(),
            scheduler: Default::default(),
            module_refs: vec![],
            random: RandomStreams::new(s.seed),
            commands: s.commands.clone(),
            tick: 0,
            next_command: 0,
            config: serde_json::to_vec(&(
                s,
                templates
                    .iter()
                    .map(|t| (&t.definitions, &t.modules))
                    .collect::<Vec<_>>(),
            ))
            .map_err(|e| e.to_string())?,
        };
        for setup in &s.objects {
            if setup.id == 0
                || setup.id == u32::MAX
                || setup.player == 0
                || world.object(setup.id).is_some()
                || setup
                    .position
                    .iter()
                    .any(|v| !v.is_finite() || v.abs() > 100_000.0)
                || !setup.aim_inputs.relative_angle.is_finite()
                || !setup.aim_inputs.aim_delta.is_finite()
            {
                return Err("invalid/duplicate object identity, position or aim setup".into());
            }
            let template = world
                .templates
                .iter()
                .position(|t| t.definitions.unit == setup.unit)
                .ok_or_else(|| format!("unknown template {}", setup.unit))?;
            let data = &world.templates[template];
            if let Some(tags) = &setup.module_tags {
                for (index, tag) in tags.iter().enumerate() {
                    if tags[..index].contains(tag) || !data.modules.iter().any(|m| m.tag() == tag) {
                        return Err(format!("unknown/duplicate module tag {tag}"));
                    }
                }
            }
            let modules: Vec<_> = data
                .modules
                .iter()
                .filter(|m| {
                    setup
                        .module_tags
                        .as_ref()
                        .is_none_or(|tags| tags.iter().any(|t| t == m.tag()))
                })
                .cloned()
                .collect();
            let mut bodies = 0;
            let mut updates = 0;
            for m in &modules {
                match m {
                    ModuleData::Unsupported { name, .. } => {
                        return Err(format!("unsupported module {name}"));
                    }
                    ModuleData::ActiveBody { .. } => bodies += 1,
                    ModuleData::AttackUpdate { .. } => updates += 1,
                    ModuleData::DiagnosticSleep { frames, .. }
                        if *frames == 0 || *frames > 1_000_000 =>
                    {
                        return Err("invalid diagnostic sleep".into());
                    }
                    _ => {}
                }
            }
            if bodies != 1 || updates != 1 || data.definitions.range.is_none() {
                return Err("object requires one body/attack update and range data".into());
            }
            let d = &data.definitions;
            let object = Object {
                actor: Actor {
                    id: setup.id,
                    player: setup.player,
                    health: d.initial_health,
                    ammo: if d.clip_size == 0 {
                        i32::MAX as u32
                    } else {
                        d.clip_size
                    },
                    ready_at: 0,
                    target: None,
                    shots: 0,
                    death_tick: None,
                },
                position: setup.position,
                template,
                modules,
                conditions: Default::default(),
                aim: setup.aim_inputs.clone(),
                attack: Default::default(),
                reloading: false,
                last_shot: None,
            };
            for (slot, module) in object.modules.iter().enumerate() {
                if matches!(
                    module,
                    ModuleData::AttackUpdate { .. } | ModuleData::DiagnosticSleep { .. }
                ) {
                    let handle = world.scheduler.create(scheduler::Phase::Normal);
                    assert_eq!(handle, world.module_refs.len());
                    world.module_refs.push(ModuleRef {
                        object: setup.id,
                        slot,
                    });
                    world.scheduler.register(handle, 0);
                }
            }
            world.objects.push(Some(object));
        }
        let mut previous = 0;
        for c in &s.commands {
            let object = world.object(c.actor).ok_or("missing command actor")?;
            if c.tick < previous || c.tick >= s.tick_limit || c.player != object.actor.player {
                return Err("invalid command order/ownership/tick".into());
            }
            if let Order::Engage { target } = c.order
                && !world
                    .object(target)
                    .is_some_and(|t| t.actor.player != c.player)
            {
                return Err("missing/friendly command target".into());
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
    pub fn object(&self, id: u32) -> Option<&Object> {
        self.objects.iter().flatten().find(|o| o.actor.id == id)
    }
    fn index(&self, id: u32) -> Option<usize> {
        self.objects
            .iter()
            .position(|o| o.as_ref().is_some_and(|o| o.actor.id == id))
    }
    pub fn tick(&self) -> u32 {
        self.tick
    }
    pub fn query(&self, source: u32, target: u32) -> Option<geometry::Query> {
        let a = self.object(source)?;
        let b = self.object(target)?;
        let r = self.templates[a.template].definitions.range.as_ref()?;
        let rb = self.templates[b.template].definitions.range.as_ref()?;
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
        for (handle, m) in self.module_refs.iter().enumerate() {
            if m.object == id && self.scheduler.modules()[handle].index().is_some() {
                self.scheduler.remove(handle);
            }
        }
        self.objects[index] = None;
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
                    self.objects[index].as_mut().unwrap().attack = attack;
                    for (handle, m) in self.module_refs.iter().enumerate() {
                        if m.object == c.actor
                            && matches!(
                                self.object(c.actor).unwrap().modules[m.slot],
                                ModuleData::AttackUpdate { .. }
                            )
                        {
                            self.scheduler.wake_ai(handle, tick);
                        }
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
                _ => unreachable!("only update modules enter heap"),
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
        let d = &self.templates[o.template].definitions;
        let raw_damage = d.damage;
        let reload = d.reload_frames;
        let delay = d.delay_frames;
        let clip = d.clip_size;
        let j = self.index(target).unwrap();
        let victim = self.objects[j].as_mut().unwrap();
        // Victim's body maximum, not the shooter's maximum.
        let victim_definition = &self.templates[victim.template].definitions;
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
    pub fn checksum(&self) -> u32 {
        let mut crc = Crc::default();
        crc.update(b"rsage-object-world-state-v1");
        crc.update(&self.config);
        crc.update(
            &serde_json::to_vec(&(
                self.tick,
                self.next_command,
                &self.scheduler,
                &self.module_refs,
                &self.random,
            ))
            .unwrap(),
        );
        for o in &self.objects {
            match o {
                None => crc.update(&[0]),
                Some(o) => {
                    crc.update(&[1]);
                    crc.update(
                        &serde_json::to_vec(&(
                            &o.actor,
                            o.position,
                            o.template,
                            &o.conditions,
                            &o.aim,
                            o.reloading,
                            o.last_shot,
                            o.attack.snapshot(),
                        ))
                        .unwrap(),
                    );
                }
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

struct ObjectContext<'a> {
    world: &'a World,
    id: u32,
}
impl attack::Context for ObjectContext<'_> {
    fn inputs(&self) -> attack::Inputs {
        self.world.input(self.id)
    }
}
