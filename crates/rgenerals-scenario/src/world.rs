//! Host facade over the object world: clients share it, never simulation logic.
use rgenerals_compat::random::RandomStreams;
use rgenerals_sim::{Actor, Definitions, Event, attack, geometry, objects, scheduler};
#[derive(Clone)]
pub struct World {
    core: Box<objects::World>,
    actors: Vec<Actor>,
    positions: Vec<[f32; 3]>,
}
impl From<objects::World> for World {
    fn from(core: objects::World) -> Self {
        let actors = core.objects().map(|o| o.actor.clone()).collect();
        let positions = core.objects().map(|o| o.position).collect();
        Self {
            core: Box::new(core),
            actors,
            positions,
        }
    }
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
    pub fn core_mut(&mut self) -> &mut objects::World {
        &mut self.core
    }
    pub fn core(&self) -> &objects::World {
        &self.core
    }
    /// Loads a `core().save()` into a world freshly built from the same setup.
    pub fn restore(&self, saved: &str) -> Result<Self, String> {
        Ok(self.core.restore(saved)?.into())
    }
    pub fn physics_report(&self) -> Option<rgenerals_sim::physics::Report> {
        self.core().physics_report()
    }
    pub fn ai_views(&self) -> Option<Vec<AiView>> {
        let core = self.core();
        Some(
            core.objects()
                .map(|o| {
                    let ai = o.ai();
                    let state = ai.and_then(|a| a.state()).map(|s| match s {
                        rgenerals_sim::ai::AI_IDLE => "AI_IDLE",
                        rgenerals_sim::ai::AI_BUSY => "AI_BUSY",
                        rgenerals_sim::ai::AI_FACE_OBJECT => "AI_FACE_OBJECT",
                        rgenerals_sim::ai::AI_FACE_POSITION => "AI_FACE_POSITION",
                        rgenerals_sim::ai::AI_MOVE_TO => "AI_MOVE_TO",
                        rgenerals_sim::ai::AI_FOLLOW_PATH => "AI_FOLLOW_PATH",
                        rgenerals_sim::ai::AI_FOLLOW_EXITPRODUCTION_PATH => {
                            "AI_FOLLOW_EXITPRODUCTION_PATH"
                        }
                        rgenerals_sim::ai::AI_MOVE_AND_TIGHTEN => "AI_MOVE_AND_TIGHTEN",
                        rgenerals_sim::ai::AI_MOVE_AWAY_FROM_REPULSORS => {
                            "AI_MOVE_AWAY_FROM_REPULSORS"
                        }
                        rgenerals_sim::ai::AI_WANDER_IN_PLACE => "AI_WANDER_IN_PLACE",
                        rgenerals_sim::ai::AI_WANDER => "AI_WANDER",
                        rgenerals_sim::ai::AI_PANIC => "AI_PANIC",
                        rgenerals_sim::ai::AI_ATTACK_OBJECT => "AI_ATTACK_OBJECT",
                        rgenerals_sim::ai::AI_FORCE_ATTACK_OBJECT => "AI_FORCE_ATTACK_OBJECT",
                        rgenerals_sim::ai::AI_ATTACK_POSITION => "AI_ATTACK_POSITION",
                        rgenerals_sim::ai::AI_ATTACK_MOVE_TO => "AI_ATTACK_MOVE_TO",
                        rgenerals_sim::ai::AI_GUARD => "AI_GUARD",
                        rgenerals_sim::ai::AI_GUARD_RETALIATE => "AI_GUARD_RETALIATE",
                        rgenerals_sim::ai::AI_HUNT => "AI_HUNT",
                        rgenerals_sim::ai::AI_ATTACK_AREA => "AI_ATTACK_AREA",
                        rgenerals_sim::ai::AI_FOLLOW_WAYPOINT_PATH_AS_TEAM => {
                            "AI_FOLLOW_WAYPOINT_PATH_AS_TEAM"
                        }
                        rgenerals_sim::ai::AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_TEAM => {
                            "AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_TEAM"
                        }
                        rgenerals_sim::ai::AI_FOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS => {
                            "AI_FOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS"
                        }
                        rgenerals_sim::ai::AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS => {
                            "AI_ATTACKFOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS"
                        }
                        rgenerals_sim::ai::AI_DEAD => "AI_DEAD",
                        rgenerals_sim::ai::AI_DOCK => "AI_DOCK",
                        rgenerals_sim::ai::AI_RAPPEL_INTO => "AI_RAPPEL_INTO",
                        rgenerals_sim::ai::chinook::MOVE_TO_COMBAT_DROP
                            if ai.is_some_and(|a| a.is_chinook()) =>
                        {
                            "CHINOOK_MOVE_TO_COMBAT_DROP"
                        }
                        rgenerals_sim::ai::chinook::DO_COMBAT_DROP
                            if ai.is_some_and(|a| a.is_chinook()) =>
                        {
                            "CHINOOK_COMBAT_DROP"
                        }
                        rgenerals_sim::ai::AI_ENTER => "AI_ENTER",
                        rgenerals_sim::ai::chinook::TAKING_OFF
                            if ai.is_some_and(|a| a.is_chinook()) =>
                        {
                            "CHINOOK_TAKING_OFF"
                        }
                        rgenerals_sim::ai::chinook::LANDING
                            if ai.is_some_and(|a| a.is_chinook()) =>
                        {
                            "CHINOOK_LANDING"
                        }
                        rgenerals_sim::ai::chinook::MOVE_TO_AND_LAND
                            if ai.is_some_and(|a| a.is_chinook()) =>
                        {
                            "MOVE_TO_AND_LAND"
                        }
                        rgenerals_sim::ai::jet::TAXI_FROM_HANGAR => "TAXI_FROM_HANGAR",
                        rgenerals_sim::ai::jet::ORIENT_FOR_PARKING_PLACE => {
                            "ORIENT_FOR_PARKING_PLACE"
                        }
                        rgenerals_sim::ai::jet::RELOAD_AMMO => "RELOAD_AMMO",
                        rgenerals_sim::ai::jet::TAKING_OFF_AWAIT_CLEARANCE => {
                            "TAKING_OFF_AWAIT_CLEARANCE"
                        }
                        rgenerals_sim::ai::jet::TAXI_TO_TAKEOFF => "TAXI_TO_TAKEOFF",
                        rgenerals_sim::ai::jet::PAUSE_BEFORE_TAKEOFF => "PAUSE_BEFORE_TAKEOFF",
                        rgenerals_sim::ai::jet::TAKING_OFF => "TAKING_OFF",
                        rgenerals_sim::ai::jet::RETURNING_FOR_LANDING => "RETURNING_FOR_LANDING",
                        rgenerals_sim::ai::jet::LANDING => "LANDING",
                        rgenerals_sim::ai::AI_EXIT => "AI_EXIT",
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
        let core = &self.core;
        Some(core.module_refs())
    }

    pub fn tick(&self) -> u32 {
        self.core.tick()
    }
    pub fn checksum(&self) -> u32 {
        self.core.checksum()
    }
    /// MSG_LOGIC_CRC's checksum (GameLogic::getCRC: no ScriptEngine state).
    pub fn logic_crc(&self) -> u32 {
        self.core.logic_crc()
    }
    pub fn checksum_schema(&self) -> &'static str {
        self.core.checksum_schema()
    }
    pub fn actors(&self) -> &[Actor] {
        &self.actors
    }
    pub fn positions(&self) -> Option<&[[f32; 3]]> {
        Some(&self.positions)
    }
    /// Body maximum health of one actor (its ported ActiveBody).
    pub fn max_health(&self, actor: u32) -> f32 {
        let core = &self.core;
        core.object(actor)
            .and_then(|o| {
                o.modules.iter().find_map(|m| match m {
                    rgenerals_sim::objects::ModuleData::ActiveBody { max_health, .. } => {
                        Some(*max_health)
                    }
                    _ => None,
                })
            })
            .unwrap_or(0.0)
    }
    /// Unit name of one actor.
    pub fn unit(&self, actor: u32) -> &str {
        let core = &self.core;
        core.object(actor)
            .map_or("", |o| core.templates()[o.template].name.as_str())
    }
    /// The default weapons of the first template that has them.
    pub fn definitions(&self) -> Option<&Definitions> {
        self.core
            .templates()
            .iter()
            .find_map(|t| t.default_weapons())
    }
    pub fn random(&self) -> &RandomStreams {
        self.core.random()
    }
    pub fn scheduler(&self) -> Option<&scheduler::Scheduler> {
        let core = &self.core;
        Some(core.scheduler())
    }
    pub fn attack_states(&self) -> Option<Vec<attack::Snapshot>> {
        let core = &self.core;
        Some(core.objects().map(|o| o.attack_snapshot()).collect())
    }
    pub fn range_queries(&self) -> Option<Vec<geometry::Query>> {
        let core = &self.core;
        Some(
            core.objects()
                .filter_map(|o| o.actor.target.and_then(|t| core.query(o.actor.id, t)))
                .collect(),
        )
    }
    pub fn conditions(&self) -> Option<Vec<objects::Conditions>> {
        let core = &self.core;
        Some(core.objects().map(|o| o.conditions.clone()).collect())
    }
    pub fn step(&mut self, emit: impl FnMut(Event)) {
        let Self {
            core,
            actors,
            positions,
        } = self;
        core.step(emit);
        actors.clear();
        positions.clear();
        for o in core.objects() {
            actors.push(o.actor.clone());
            positions.push(o.position);
        }
    }
}
