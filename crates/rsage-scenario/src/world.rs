//! Host facade: legacy probes and object worlds share clients, never simulation logic.
use rsage_compat::random::RandomStreams;
use rsage_sim::{
    Actor, Assertion, Command, Definitions, Event, attack, geometry, objects, scheduler,
};
#[derive(Clone)]
pub enum World {
    Probe(Box<rsage_sim::World>),
    Objects {
        core: Box<objects::World>,
        actors: Vec<Actor>,
        positions: Vec<[f32; 3]>,
        /// Scripted opponents, run before each frame's commands (see controller.rs).
        controllers: Vec<crate::controller::Controller>,
    },
}
impl From<rsage_sim::World> for World {
    fn from(w: rsage_sim::World) -> Self {
        Self::Probe(Box::new(w))
    }
}
impl From<objects::World> for World {
    fn from(core: objects::World) -> Self {
        let actors = core.objects().map(|o| o.actor.clone()).collect();
        let positions = core.objects().map(|o| o.position).collect();
        Self::Objects {
            core: Box::new(core),
            actors,
            positions,
            controllers: vec![],
        }
    }
}
#[derive(serde::Serialize)]
pub struct ConditionFrame {
    pub tick: u32,
    pub objects: Vec<objects::Conditions>,
}
/// Per-object AI state for reports and presentation (read from the core).
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct AiView {
    pub id: u32,
    /// AI_IDLE / AI_MOVE_TO / AI_ATTACK_OBJECT / AI_DEAD, or None without a ported AI.
    pub state: Option<&'static str>,
    pub goal_object: Option<u32>,
    pub goal_position: Option<[f32; 3]>,
    pub selected: bool,
    /// MODELCONDITION_MOVING as the AI maintains it (presentation input).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub moving: bool,
}
impl World {
    /// Attach scripted opponents (fresh worlds only; clones carry their state).
    pub fn set_controllers(&mut self, list: Vec<crate::controller::Controller>) {
        if let Self::Objects { controllers, .. } = self {
            *controllers = list;
        }
    }
    pub fn core_mut(&mut self) -> Option<&mut objects::World> {
        match self {
            Self::Probe(_) => None,
            Self::Objects { core, .. } => Some(core),
        }
    }
    pub fn core(&self) -> Option<&objects::World> {
        match self {
            Self::Probe(_) => None,
            Self::Objects { core, .. } => Some(core),
        }
    }
    pub fn terrain_report(&self) -> Option<crate::terrain::Report> {
        let core = self.core()?;
        let terrain = core.terrain()?;
        let points: Vec<_> = core
            .objects()
            .map(|o| [o.position[0], o.position[1]])
            .collect();
        let rays: Vec<_> = core
            .objects()
            .filter_map(|o| {
                let target = core.object(o.actor.target?)?;
                Some([
                    o.position[0],
                    o.position[1],
                    o.position[2],
                    target.position[0],
                    target.position[1],
                    target.position[2],
                ])
            })
            .collect();
        Some(crate::terrain::inspect(terrain, &points, &rays).expect("validated core coordinates"))
    }
    pub fn partition_report(&self) -> Option<rsage_sim::partition::Report> {
        Some(self.core()?.partition()?.report())
    }
    pub fn physics_report(&self) -> Option<rsage_sim::physics::Report> {
        self.core()?.physics_report()
    }
    pub fn ai_views(&self) -> Option<Vec<AiView>> {
        let core = self.core()?;
        Some(
            core.objects()
                .map(|o| {
                    let ai = o.ai();
                    let state = ai.and_then(|a| a.state()).map(|s| match s {
                        rsage_sim::ai::AI_IDLE => "AI_IDLE",
                        rsage_sim::ai::AI_MOVE_TO => "AI_MOVE_TO",
                        rsage_sim::ai::AI_FOLLOW_PATH => "AI_FOLLOW_PATH",
                        rsage_sim::ai::AI_FOLLOW_EXITPRODUCTION_PATH => {
                            "AI_FOLLOW_EXITPRODUCTION_PATH"
                        }
                        rsage_sim::ai::AI_MOVE_AND_TIGHTEN => "AI_MOVE_AND_TIGHTEN",
                        rsage_sim::ai::AI_ATTACK_OBJECT => "AI_ATTACK_OBJECT",
                        rsage_sim::ai::AI_ATTACK_MOVE_TO => "AI_ATTACK_MOVE_TO",
                        rsage_sim::ai::AI_GUARD => "AI_GUARD",
                        rsage_sim::ai::AI_DEAD => "AI_DEAD",
                        rsage_sim::ai::AI_DOCK => "AI_DOCK",
                        rsage_sim::ai::AI_ENTER => "AI_ENTER",
                        rsage_sim::ai::jet::TAXI_FROM_HANGAR => "TAXI_FROM_HANGAR",
                        rsage_sim::ai::jet::ORIENT_FOR_PARKING_PLACE => "ORIENT_FOR_PARKING_PLACE",
                        rsage_sim::ai::jet::RELOAD_AMMO => "RELOAD_AMMO",
                        rsage_sim::ai::jet::TAKING_OFF_AWAIT_CLEARANCE => {
                            "TAKING_OFF_AWAIT_CLEARANCE"
                        }
                        rsage_sim::ai::jet::TAXI_TO_TAKEOFF => "TAXI_TO_TAKEOFF",
                        rsage_sim::ai::jet::PAUSE_BEFORE_TAKEOFF => "PAUSE_BEFORE_TAKEOFF",
                        rsage_sim::ai::jet::TAKING_OFF => "TAKING_OFF",
                        rsage_sim::ai::AI_EXIT => "AI_EXIT",
                        _ => "AI_OTHER",
                    });
                    AiView {
                        id: o.actor.id,
                        state,
                        goal_object: ai.and_then(|a| a.victim()),
                        goal_position: matches!(
                            state,
                            Some(
                                "AI_MOVE_TO"
                                    | "AI_ATTACK_MOVE_TO"
                                    | "AI_GUARD"
                                    | "AI_FOLLOW_PATH"
                                    | "AI_FOLLOW_EXITPRODUCTION_PATH"
                                    | "AI_MOVE_AND_TIGHTEN"
                            )
                        )
                        .then(|| ai.unwrap().goal_position()),
                        selected: core.selection(o.actor.player).contains(&o.actor.id),
                        moving: ai
                            .and_then(|a| a.motion())
                            .is_some_and(|m| m.snapshot().model_moving),
                    }
                })
                .collect(),
        )
    }
    pub fn module_refs(&self) -> Option<&[objects::ModuleRef]> {
        match self {
            Self::Probe(_) => None,
            Self::Objects { core, .. } => Some(core.module_refs()),
        }
    }

    pub fn tick(&self) -> u32 {
        match self {
            Self::Probe(w) => w.tick(),
            Self::Objects { core, .. } => core.tick(),
        }
    }
    pub fn checksum(&self) -> u32 {
        match self {
            Self::Probe(w) => w.checksum(),
            Self::Objects { core, .. } => core.checksum(),
        }
    }
    pub fn checksum_schema(&self) -> &'static str {
        match self {
            Self::Probe(_) => "rsage-weapon-body-state-v1",
            Self::Objects { core, .. } => core.checksum_schema(),
        }
    }
    pub fn actors(&self) -> &[Actor] {
        match self {
            Self::Probe(w) => w.actors(),
            Self::Objects { actors, .. } => actors,
        }
    }
    pub fn positions(&self) -> Option<&[[f32; 3]]> {
        match self {
            Self::Probe(w) => w.positions(),
            Self::Objects { positions, .. } => Some(positions),
        }
    }
    /// Body maximum health of one actor (probe definitions or its ported ActiveBody).
    pub fn max_health(&self, actor: u32) -> f32 {
        match self {
            Self::Probe(w) => w.definitions().max_health,
            Self::Objects { core, .. } => core
                .object(actor)
                .and_then(|o| {
                    o.modules.iter().find_map(|m| match m {
                        rsage_sim::objects::ModuleData::ActiveBody { max_health, .. } => {
                            Some(*max_health)
                        }
                        _ => None,
                    })
                })
                .unwrap_or(0.0),
        }
    }
    /// Unit name of one actor.
    pub fn unit(&self, actor: u32) -> &str {
        match self {
            Self::Probe(w) => &w.definitions().unit,
            Self::Objects { core, .. } => core
                .object(actor)
                .map_or("", |o| core.templates()[o.template].name.as_str()),
        }
    }
    /// Probe definitions; for object worlds, the first template that has them.
    pub fn definitions(&self) -> Option<&Definitions> {
        match self {
            Self::Probe(w) => Some(w.definitions()),
            Self::Objects { core, .. } => {
                core.templates().iter().find_map(|t| t.definitions.as_ref())
            }
        }
    }
    pub fn commands(&self) -> &[Command] {
        match self {
            Self::Probe(w) => w.commands(),
            Self::Objects { .. } => &[],
        }
    }
    pub fn random(&self) -> &RandomStreams {
        match self {
            Self::Probe(w) => w.random(),
            Self::Objects { core, .. } => core.random(),
        }
    }
    pub fn scheduler(&self) -> Option<&scheduler::Scheduler> {
        match self {
            Self::Probe(w) => w.scheduler(),
            Self::Objects { core, .. } => Some(core.scheduler()),
        }
    }
    pub fn attack_states(&self) -> Option<Vec<attack::Snapshot>> {
        match self {
            Self::Probe(w) => w.attack_states(),
            Self::Objects { core, .. } => {
                Some(core.objects().map(|o| o.attack_snapshot()).collect())
            }
        }
    }
    pub fn range_queries(&self) -> Option<Vec<geometry::Query>> {
        match self {
            Self::Probe(w) => w.range_queries(),
            Self::Objects { core, .. } => Some(
                core.objects()
                    .filter_map(|o| o.actor.target.and_then(|t| core.query(o.actor.id, t)))
                    .collect(),
            ),
        }
    }
    pub fn conditions(&self) -> Option<Vec<objects::Conditions>> {
        match self {
            Self::Probe(_) => None,
            Self::Objects { core, .. } => {
                Some(core.objects().map(|o| o.conditions.clone()).collect())
            }
        }
    }
    pub fn check_assertion(&self, a: &Assertion) -> bool {
        match self {
            Self::Probe(w) => w.check_assertion(a),
            Self::Objects { core, .. } => core.check_assertion(a),
        }
    }
    pub fn step(&mut self, emit: impl FnMut(Event)) {
        match self {
            Self::Probe(w) => w.step(emit),
            Self::Objects {
                core,
                actors,
                positions,
                controllers,
            } => {
                // Controllers see the frame's world and queue ordinary GameMessages.
                for controller in controllers.iter_mut() {
                    for record in controller.decide(core) {
                        // Refusals are invalid commands, like any other player's.
                        let _ = core.queue_message(record);
                    }
                }
                core.step(emit);
                actors.clear();
                positions.clear();
                for o in core.objects() {
                    actors.push(o.actor.clone());
                    positions.push(o.position);
                }
            }
        }
    }
}
