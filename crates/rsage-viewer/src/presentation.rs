//! Read-only combat indicators. No display placement enters World or its checksum.
use crate::playback::Playback;

#[derive(Debug, PartialEq, serde::Serialize)]
pub struct ActorView {
    pub id: u32,
    pub player: u32,
    pub health: f32,
    pub shots: u32,
    pub ammo: u32,
    pub phase: &'static str,
    pub shot_flash: bool,
    pub hit_flash: bool,
    pub position: Option<[f32; 3]>,
    pub within_range: Option<bool>,
}
/// Map ObjectsList objects are simulated but not drawn (their presentation is not
/// ported); only scenario-placed actors are presented.
pub fn presented(actor: &rsage_sim::Actor) -> bool {
    actor.player < rsage_sim::objects::MAP_PLAYER_BASE
}
pub fn actors(player: &Playback) -> Vec<ActorView> {
    let states = player.world.attack_states();
    let queries = player.world.range_queries();
    player
        .world
        .actors()
        .iter()
        .enumerate()
        .filter(|(_, a)| presented(a))
        .map(|(i, a)| {
            let recent = |source: bool| {
                player.recent.iter().any(|e| {
                    player.world.tick().saturating_sub(e.tick) <= 4
                        && if source {
                            e.source == a.id
                        } else {
                            e.target == a.id
                        }
                })
            };
            ActorView {
                position: player.world.positions().map(|p| p[i]),
                within_range: queries
                    .as_ref()
                    .and_then(|q| q.iter().find(|q| q.source == a.id).map(|q| q.within_range)),
                id: a.id,
                player: a.player,
                health: a.health,
                shots: a.shots,
                ammo: a.ammo,
                phase: if a.health == 0.0 {
                    "HEALTH ZERO"
                } else if let Some(s) = &states {
                    if s[i].firing {
                        "FIRE"
                    } else if s[i].aiming {
                        "AIM"
                    } else {
                        "IDLE"
                    }
                } else {
                    "WEAPON PROBE"
                },
                shot_flash: recent(true),
                hit_flash: recent(false),
            }
        })
        .collect()
}
/// Presented actor positions (camera focus).
pub fn positions(player: &Playback) -> Option<Vec<[f32; 3]>> {
    actors(player).iter().map(|a| a.position).collect()
}
/// Object worlds tint the textured model by side (local player blue, others red)
/// and brighten the local selection; probes keep the plain texture.
pub fn tint(player: &Playback, actor: &ActorView) -> [f32; 3] {
    let Some(core) = player.world.core() else {
        return [1.0; 3];
    };
    let local = actors(player).first().map(|a| a.player);
    let selected = local.is_some_and(|p| core.selection(p).contains(&actor.id));
    let base = if Some(actor.player) == local {
        [0.75, 0.9, 1.2]
    } else {
        [1.2, 0.8, 0.75]
    };
    base.map(|c| if selected { c * 1.35 } else { c })
}
pub fn color(actor: &ActorView, index: usize) -> [f32; 3] {
    if actor.health == 0.0 {
        [0.32, 0.34, 0.36]
    } else if actor.hit_flash {
        [1.0, 0.8, 0.25]
    } else if actor.shot_flash {
        [0.95, 0.95, 0.8]
    } else if index == 0 {
        [0.25, 0.65, 1.0]
    } else {
        [0.95, 0.3, 0.2]
    }
}

/// One line describing an original GameMessage, e.g. `T120 P1 MOVE TO 900 1300`.
pub fn message_text(r: &rsage_sim::objects::MessageRecord) -> String {
    use rsage_sim::objects::Message;
    let body = match &r.message {
        Message::CreateSelectedGroup { new_group, objects } => format!(
            "SELECT [{}]{}",
            objects
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(" "),
            if *new_group { "" } else { " ADD" }
        ),
        Message::DoAttackObject { target } => format!("ATTACK OBJECT {target}"),
        Message::DoMoveTo { position } => format!("MOVE TO {:.0} {:.0}", position[0], position[1]),
        Message::DoStop => "STOP".into(),
    };
    format!("T{} P{} {}", r.tick, r.player, body)
}
/// AI state label for an object world actor, or None for legacy probes.
pub fn ai_label(player: &Playback, id: u32) -> Option<(String, Option<&'static str>)> {
    let view = player.world.ai_views()?.into_iter().find(|v| v.id == id)?;
    let mut label = match view.state {
        None => ("AI NOT PORTED".into(), None),
        Some("AI_ATTACK_OBJECT") => (
            format!("AI ATTACK > {}", view.goal_object.unwrap_or(0)),
            None,
        ),
        Some("AI_MOVE_TO" | "AI_FOLLOW_PATH" | "AI_MOVE_AND_TIGHTEN") => {
            let p = view.goal_position.unwrap_or_default();
            (
                format!(
                    "{} {:.0} {:.0}",
                    match view.state {
                        Some("AI_FOLLOW_PATH") => "AI FOLLOW PATH",
                        Some("AI_MOVE_AND_TIGHTEN") => "AI GATHER",
                        _ => "AI MOVE TO",
                    },
                    p[0],
                    p[1]
                ),
                if player.world.core()?.object(id)?.ai()?.motion().is_some() {
                    None
                } else {
                    Some("HOLDING: MOVEMENT NOT PORTED")
                },
            )
        }
        Some(state) => (
            state
                .trim_start_matches("AI_")
                .replace('_', " ")
                .to_string()
                + "",
            None,
        ),
    };
    if let Some(goal) = player.world.core()?.locomotor_probe_goal(id) {
        label.0 += if goal.is_some() {
            " / LOCO GOAL"
        } else {
            " / LOCO HOLD"
        };
    }
    Some(label)
}
pub fn selected(player: &Playback, id: u32) -> bool {
    player
        .world
        .ai_views()
        .is_some_and(|v| v.iter().any(|v| v.id == id && v.selected))
}
/// The command list so far (last `count` executed) and the next pending message.
pub type CommandFeed = (Vec<(String, bool)>, Option<String>);

pub fn command_feed(player: &Playback, count: usize) -> Option<CommandFeed> {
    let core = player.world.core()?;
    let done = core.executed_messages();
    let now = player.world.tick().saturating_sub(1);
    let force_text = |f: &rsage_sim::physics::ForceRecord| {
        format!(
            "T{} FORCE {} [{:.0} {:.0} {:.0}] / PROBE",
            f.tick, f.object, f.force[0], f.force[1], f.force[2]
        )
    };
    let loco_text = |p: &rsage_sim::locomotor::ProbeRecord| match p.goal {
        Some(g) => format!(
            "T{} LOCO {} GOAL {:.0} {:.0} / PROBE",
            p.tick, p.object, g[0], g[1]
        ),
        None => format!("T{} LOCO {} HOLD / PROBE", p.tick, p.object),
    };
    let mut executed: Vec<_> = done.iter().map(|m| (m.tick, message_text(m))).collect();
    executed.extend(
        core.force_inputs()
            .iter()
            .filter(|f| f.tick < player.world.tick())
            .map(|f| (f.tick, force_text(f))),
    );
    executed.extend(
        core.locomotor_probes()
            .iter()
            .filter(|p| p.tick < player.world.tick())
            .map(|p| (p.tick, loco_text(p))),
    );
    executed.sort_by_key(|(tick, _)| *tick);
    let lines = executed
        .iter()
        .skip(executed.len().saturating_sub(count))
        .map(|(tick, text)| (text.clone(), *tick == now && player.world.tick() > 0))
        .collect();
    let mut pending: Vec<_> = core
        .messages()
        .get(done.len())
        .map(|m| (m.tick, message_text(m)))
        .into_iter()
        .collect();
    pending.extend(
        core.force_inputs()
            .iter()
            .find(|f| f.tick >= player.world.tick())
            .map(|f| (f.tick, force_text(f))),
    );
    pending.extend(
        core.locomotor_probes()
            .iter()
            .find(|p| p.tick >= player.world.tick())
            .map(|p| (p.tick, loco_text(p))),
    );
    pending.sort_by_key(|(tick, _)| *tick);
    let next = pending.into_iter().next().map(|(_, text)| text);
    Some((lines, next))
}
/// Distinct "not ported yet" notes reached so far, newest first.
pub fn boundary_notes(player: &Playback, count: usize) -> Vec<String> {
    let Some(core) = player.world.core() else {
        return vec![];
    };
    let mut out: Vec<String> = vec![];
    for b in core.boundaries().iter().rev() {
        let line = format!(
            "T{} OBJECT {}: {}",
            b.tick,
            b.object,
            b.note.to_ascii_uppercase()
        );
        if !out
            .iter()
            .any(|o| o.ends_with(&b.note.to_ascii_uppercase()))
        {
            out.push(line);
        }
        if out.len() == count {
            break;
        }
    }
    out
}
