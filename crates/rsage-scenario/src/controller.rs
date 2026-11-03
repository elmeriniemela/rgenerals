//! Scripted opponent controllers. A controller is a deterministic function of the
//! authoritative world that can only queue original GameMessages for its player; the
//! simulation core never sees controller code. This is NOT the stock skirmish AI and
//! its runs are not stock-compatibility evidence. See docs/CONTROLLER.md.
use rsage_sim::objects::{self, Message, MessageRecord};
use serde::{Deserialize, Serialize};

/// Configuration of a scripted rush: the producer builds `unit`, rallies, and waves of
/// idle units attack the closest enemy structure (no fog of war is ported).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rush {
    pub player: u32,
    /// The producer (barracks): an object ID, or a template the controller builds.
    pub producer: Producer,
    pub unit: String,
    pub rally: [f32; 3],
    /// Idle units needed before a wave leaves.
    pub group_size: u32,
    /// Decide every this many frames.
    pub period: u32,
    /// Keep at most this many entries queued.
    pub queue_target: u32,
    /// Structures the player's first dozer builds, one at a time and in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub build: Vec<Build>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Producer {
    Id(u32),
    /// The player's lowest-ID finished structure of this template.
    Template(String),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Build {
    pub unit: String,
    pub position: [f32; 3],
    #[serde(default)]
    pub angle: f32,
    /// A unit queued once at each finished structure of this entry (a supply truck).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Config {
    Rush(Rush),
}
#[derive(Debug, Clone)]
pub struct Controller {
    config: Rush,
    /// Next ProductionID to request.
    next_production: u32,
    /// The producer whose rally point is set.
    rallied: Option<u32>,
    /// Finished structures that were given their build entry's unit.
    trained: std::collections::BTreeSet<u32>,
}

/// A living object of `player` that has finished construction.
fn built(core: &objects::World, o: &objects::Object, player: u32) -> bool {
    o.actor.player == player
        && o.actor.health > 0.0
        && core
            .construction_report()
            .and_then(|c| c.sites.get(&o.actor.id))
            .is_none_or(|s| !s.under_construction)
}
impl Controller {
    pub fn new(config: Config) -> Self {
        let Config::Rush(config) = config;
        Self {
            config,
            next_production: 1,
            rallied: None,
            trained: Default::default(),
        }
    }
    pub fn config(&self) -> &Rush {
        &self.config
    }
    /// Reject configurations that cannot work in `core` (checked once at load).
    pub fn validate(&self, core: &objects::World) -> Result<(), String> {
        let c = &self.config;
        match &c.producer {
            Producer::Id(id) => {
                let producer = core
                    .object(*id)
                    .ok_or("controller producer is not in the initial world")?;
                if producer.actor.player != c.player {
                    return Err("controller producer belongs to another player".into());
                }
            }
            Producer::Template(name) if !c.build.iter().any(|b| &b.unit == name) => {
                return Err("controller producer template is not in its build list".into());
            }
            Producer::Template(_) => {}
        }
        if c.player == 0 || c.period == 0 || c.group_size == 0 {
            return Err("invalid controller player, period or group size".into());
        }
        if !c.build.is_empty() && self.dozer(core).is_none() {
            return Err("controller build list without a dozer".into());
        }
        if c.rally.iter().any(|v| !v.is_finite())
            || c.build
                .iter()
                .any(|b| b.position.iter().any(|v| !v.is_finite()))
        {
            return Err("invalid controller rally point or build position".into());
        }
        Ok(())
    }
    /// The units and structures the controller asks for.
    pub fn templates(&self) -> impl Iterator<Item = &str> {
        let c = &self.config;
        std::iter::once(c.unit.as_str()).chain(
            c.build
                .iter()
                .flat_map(|b| std::iter::once(b.unit.as_str()).chain(b.queue.as_deref())),
        )
    }
    /// The player's lowest-ID living dozer.
    fn dozer(&self, core: &objects::World) -> Option<u32> {
        core.objects()
            .find(|o| {
                o.actor.player == self.config.player
                    && o.actor.health > 0.0
                    && core.templates()[o.template].is_kind_of("DOZER")
            })
            .map(|o| o.actor.id)
    }
    fn producer(&self, core: &objects::World) -> Option<u32> {
        let c = &self.config;
        match &c.producer {
            Producer::Id(id) => core
                .object(*id)
                .filter(|o| o.actor.health > 0.0)
                .map(|o| o.actor.id),
            Producer::Template(name) => core
                .objects()
                .find(|o| core.templates()[o.template].name == *name && built(core, o, c.player))
                .map(|o| o.actor.id),
        }
    }
    /// The next missing structure of the build list, when nothing is being built and
    /// the dozer stands idle.
    fn next_build(&self, core: &objects::World) -> Option<(u32, &Build)> {
        let c = &self.config;
        let own = |o: &&objects::Object| o.actor.player == c.player && o.actor.health > 0.0;
        if core
            .objects()
            .filter(own)
            .any(|o| !built(core, o, c.player))
        {
            return None;
        }
        let dozer = self.dozer(core)?;
        if core.object(dozer)?.ai().and_then(|a| a.state()) != Some(rsage_sim::ai::AI_IDLE) {
            return None;
        }
        let have = |name: &str| {
            core.objects()
                .filter(own)
                .filter(|o| core.templates()[o.template].name == name)
                .count()
        };
        // Entry i is missing when fewer than (its rank among same-template entries
        // + 1) such structures stand.
        c.build
            .iter()
            .enumerate()
            .find(|(i, b)| {
                c.build[..=*i].iter().filter(|e| e.unit == b.unit).count() > have(&b.unit)
            })
            .map(|(_, b)| (dozer, b))
    }
    /// Messages to queue for the current frame, in order.
    pub fn decide(&mut self, core: &objects::World) -> Vec<MessageRecord> {
        let c = &self.config;
        let tick = core.tick();
        let mut out = vec![];
        let say = |out: &mut Vec<MessageRecord>, message| {
            out.push(MessageRecord {
                tick,
                player: c.player,
                message,
            })
        };
        let select = |ids: Vec<u32>| Message::CreateSelectedGroup {
            new_group: true,
            objects: ids,
        };
        if tick != 0
            && tick.is_multiple_of(c.period)
            && let Some((dozer, b)) = self.next_build(core)
        {
            say(&mut out, select(vec![dozer]));
            say(
                &mut out,
                Message::DozerConstruct {
                    unit: b.unit.clone(),
                    position: b.position,
                    angle: b.angle,
                },
            );
        }
        if tick != 0 && tick.is_multiple_of(c.period) {
            for b in &c.build {
                let Some(unit) = &b.queue else { continue };
                let fresh: Vec<u32> = core
                    .objects()
                    .filter(|o| core.templates()[o.template].name == b.unit)
                    .filter(|o| built(core, o, c.player) && !self.trained.contains(&o.actor.id))
                    .map(|o| o.actor.id)
                    .collect();
                for id in fresh {
                    self.trained.insert(id);
                    say(&mut out, select(vec![id]));
                    say(
                        &mut out,
                        Message::QueueUnitCreate {
                            unit: unit.clone(),
                            production_id: self.next_production,
                        },
                    );
                    self.next_production += 1;
                }
            }
        }
        let Some(producer) = self.producer(core) else {
            return out;
        };
        if self.rallied != Some(producer) {
            self.rallied = Some(producer);
            say(
                &mut out,
                Message::SetRallyPoint {
                    object: producer,
                    position: c.rally,
                },
            );
        }
        if tick == 0 || !tick.is_multiple_of(c.period) {
            return out;
        }
        // Keep the queue topped up; the command itself refuses what is unaffordable.
        let queued = core
            .production_report()
            .and_then(|p| p.queues.get(&producer))
            .map_or(0, |q| q.entries.len() as u32);
        if queued < c.queue_target {
            say(&mut out, select(vec![producer]));
            say(
                &mut out,
                Message::QueueUnitCreate {
                    unit: c.unit.clone(),
                    production_id: self.next_production,
                },
            );
            self.next_production += 1;
        }
        // Send a wave when enough own units stand idle.
        let idle: Vec<u32> = core
            .objects()
            .filter(|o| {
                o.actor.player == c.player
                    && o.actor.health > 0.0
                    && core.templates()[o.template].name == c.unit
                    && o.ai().and_then(|a| a.state()) == Some(rsage_sim::ai::AI_IDLE)
            })
            .map(|o| o.actor.id)
            .collect();
        if idle.len() as u32 >= c.group_size {
            let from = core.object(idle[0]).map_or(c.rally, |o| o.position);
            let target = core
                .objects()
                .filter(|o| {
                    objects::relationship_enemies(c.player, o.actor.player)
                        && o.actor.player != 0
                        && o.actor.health > 0.0
                        && core.templates()[o.template].is_kind_of("STRUCTURE")
                })
                .min_by(|a, b| {
                    let d = |o: &objects::Object| {
                        (o.position[0] - from[0]).powi(2) + (o.position[1] - from[1]).powi(2)
                    };
                    d(a).total_cmp(&d(b)).then(a.actor.id.cmp(&b.actor.id))
                })
                .map(|o| o.actor.id);
            if let Some(target) = target {
                say(&mut out, select(idle));
                say(&mut out, Message::DoAttackObject { target });
            }
        }
        out
    }
}
