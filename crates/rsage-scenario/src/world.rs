//! Host facade: legacy probes and object worlds share clients, never simulation logic.
use rsage_compat::random::RandomStreams;
use rsage_sim::{
    Actor, Assertion, Command, Definitions, Event, attack, geometry, objects, scheduler,
};
#[derive(Clone)]
pub enum World {
    Probe(rsage_sim::World),
    Objects {
        core: objects::World,
        actors: Vec<Actor>,
        positions: Vec<[f32; 3]>,
    },
}
impl From<rsage_sim::World> for World {
    fn from(w: rsage_sim::World) -> Self {
        Self::Probe(w)
    }
}
impl From<objects::World> for World {
    fn from(core: objects::World) -> Self {
        let actors = core.objects().map(|o| o.actor.clone()).collect();
        let positions = core.objects().map(|o| o.position).collect();
        Self::Objects {
            core,
            actors,
            positions,
        }
    }
}
#[derive(serde::Serialize)]
pub struct ConditionFrame {
    pub tick: u32,
    pub objects: Vec<objects::Conditions>,
}
impl World {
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
            Self::Objects { .. } => "rsage-object-world-state-v1",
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
    pub fn definitions(&self) -> &Definitions {
        match self {
            Self::Probe(w) => w.definitions(),
            Self::Objects { core, .. } => &core.templates()[0].definitions,
        }
    }
    pub fn commands(&self) -> &[Command] {
        match self {
            Self::Probe(w) => w.commands(),
            Self::Objects { core, .. } => core.commands(),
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
            } => {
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
