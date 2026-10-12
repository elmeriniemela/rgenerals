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
    /// Object ID of the producer (barracks).
    pub producer: u32,
    pub unit: String,
    pub rally: [f32; 3],
    /// Idle units needed before a wave leaves.
    pub group_size: u32,
    /// Decide every this many frames.
    pub period: u32,
    /// Keep at most this many entries queued.
    pub queue_target: u32,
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
    rallied: bool,
}
impl Controller {
    pub fn new(config: Config) -> Self {
        let Config::Rush(config) = config;
        Self {
            config,
            next_production: 1,
            rallied: false,
        }
    }
    pub fn config(&self) -> &Rush {
        &self.config
    }
    /// Reject configurations that cannot work in `core` (checked once at load).
    pub fn validate(&self, core: &objects::World) -> Result<(), String> {
        let c = &self.config;
        let producer = core
            .object(c.producer)
            .ok_or("controller producer is not in the initial world")?;
        if c.player == 0 || producer.actor.player != c.player || c.period == 0 || c.group_size == 0
        {
            return Err("invalid controller player, period or group size".into());
        }
        if c.rally.iter().any(|v| !v.is_finite()) {
            return Err("invalid controller rally point".into());
        }
        Ok(())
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
        if core
            .object(c.producer)
            .is_none_or(|o| o.actor.health <= 0.0)
        {
            return out;
        }
        if !self.rallied {
            self.rallied = true;
            say(
                &mut out,
                Message::SetRallyPoint {
                    object: c.producer,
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
            .and_then(|p| p.queues.get(&c.producer))
            .map_or(0, |q| q.entries.len() as u32);
        if queued < c.queue_target {
            say(&mut out, select(vec![c.producer]));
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
                    o.actor.player != c.player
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
