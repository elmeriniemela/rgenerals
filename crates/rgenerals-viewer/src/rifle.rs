//! Shared animation asset names and client movement inputs.
use rgenerals_assets::{Error, Result};

/// Per-actor presentation inputs: MODELCONDITION_MOVING and physics speed (dist/frame).
pub fn motion_inputs(world: &rgenerals_scenario::World) -> Vec<(bool, f32)> {
    let core = world.core();
    let speeds: std::collections::BTreeMap<u32, f32> = core
        .physics_report()
        .map(|r| {
            r.objects
                .iter()
                .map(|o| {
                    let v = o.state.velocity;
                    (o.id, (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt())
                })
                .collect()
        })
        .unwrap_or_default();
    world
        .actors()
        .iter()
        .map(|a| {
            let moving = core
                .object(a.id)
                .and_then(|o| o.ai())
                .and_then(|ai| ai.motion())
                .is_some_and(|m| m.snapshot().model_moving)
                && !core.dock_clears_moving(a.id);
            (moving, speeds.get(&a.id).copied().unwrap_or(0.0))
        })
        .collect()
}
/// `SKL.ANIM` animation names live in `art/w3d/anim.w3d`.
pub fn clip_path(animation: &str) -> Result<String> {
    let name = animation
        .split_once('.')
        .map(|(_, a)| a)
        .filter(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'))
        .ok_or_else(|| Error("missing/unsupported animation name".into()))?;
    Ok(format!("art/w3d/{}.w3d", name.to_ascii_lowercase()))
}
#[derive(Clone, serde::Serialize)]
pub struct PoseReport {
    pub id: u32,
    pub clip: String,
    pub firing: bool,
    pub requested_frame: f32,
    pub sampled_frame: i32,
    pub vertex_offset: u32,
}
