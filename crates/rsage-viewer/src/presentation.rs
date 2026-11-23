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
/// Everything with a model draws; map objects without one (W3DTreeDraw trees draw
/// with the terrain's tree buffer) are not drawn as models.
pub fn presented(core: &rsage_sim::objects::World, actor: &rsage_sim::Actor) -> bool {
    actor.player < rsage_sim::objects::MAP_PLAYER_BASE
        || core
            .object(actor.id)
            .is_none_or(|o| core.templates()[o.template].draw.is_some())
}
/// What the local player sees of an object (`getShroudedStatus` at most PARTIAL_CLEAR):
/// their own always, others when a cell they touch is clear; a fogged structure draws its
/// ghost instead. `reveal` drops the fog (spectating).
pub fn visible(
    player: &Playback,
    view: &crate::terrain::View,
    o: &rsage_sim::objects::Object,
) -> bool {
    let core = player.world.core();
    let Some(local) = player.local else {
        return true;
    };
    if view.reveal || o.actor.player == local {
        return true;
    }
    // A disguised stealther shows as its disguise.
    if core.stealthed_undetected(o.actor.id) && core.disguised_as(o.actor.id).is_none() {
        return false;
    }
    if core.shroud().is_none() {
        return true;
    }
    if core.templates()[o.template].is_kind_of("ALWAYS_VISIBLE") {
        return true;
    }
    let status = if crate::ghost::ghosted(core, o) {
        view.ghosts.status(o.actor.id)
    } else {
        Some(crate::ghost::mobile_status(core, local, o.actor.id))
    };
    status.is_some_and(|s| s <= crate::ghost::Status::Partial)
}
/// Remaining supplies are public only while the live warehouse is visible.
/// A fog ghost retains geometry, not a live view into off-screen harvesting.
pub fn supply_cash(player: &Playback, view: &crate::terrain::View, id: u32) -> Option<u64> {
    let core = player.world.core();
    let object = core.object(id)?;
    if object.actor.health <= 0.0 || !visible(player, view, object) {
        return None;
    }
    core.warehouse_cash(id)
}
pub fn actors(player: &Playback) -> Vec<ActorView> {
    let states = player.world.attack_states();
    let queries = player.world.range_queries();
    let core = player.world.core();
    player
        .world
        .actors()
        .iter()
        .enumerate()
        .filter(|(_, a)| presented(core, a))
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
                shot_flash: core
                    .object(a.id)
                    .and_then(|o| o.last_shot())
                    .is_some_and(|tick| Some(tick) == player.world.tick().checked_sub(1)),
                hit_flash: recent(false),
            }
        })
        .collect()
}
/// The local player's actor positions, else every presented actor's (camera focus).
pub fn positions(player: &Playback) -> Option<Vec<[f32; 3]>> {
    let actors = actors(player);
    let own = actors.iter().filter(|a| Some(a.player) == player.local);
    if own.clone().next().is_some() {
        return own.map(|a| a.position).collect();
    }
    actors.iter().map(|a| a.position).collect()
}
/// Object worlds tint the textured model by side (local player blue, others red)
/// and brighten the local selection; probes keep the plain texture.
pub fn tint(player: &Playback, actor: &ActorView) -> [f32; 3] {
    let core = player.world.core();
    let selected = player
        .local
        .is_some_and(|p| core.selection(p).contains(&actor.id));
    [if selected { 1.35 } else { 1.0 }; 3]
}
/// `Drawable::getSelectionColor` of a capture flash: TintEnvelope::play(color, 0, 4)
/// reaches the saturated house color on its first update, holds one more while
/// switching to decay, then loses a quarter per frame.
pub fn selection_tint(player: &Playback, id: u32) -> [f32; 3] {
    let Some(&(tick, capturer)) = player.flashes.get(&id) else {
        return [0.0; 3];
    };
    let scale = match player.world.tick().saturating_sub(tick) {
        0 | 1 => 1.0,
        2 => 0.75,
        3 => 0.5,
        4 => 0.25,
        _ => return [0.0; 3],
    };
    let house = house(player, capturer);
    if house == crate::ghost::NO_HOUSE {
        return [0.0; 3];
    }
    // Drawable::saturateRGB.
    let factor = player.control_bar.selection_flash_saturation;
    house.map(|c| (c * factor - factor * 0.5) * scale)
}
/// The owner's house color: the stock `ColorBlue` for the local player and `ColorRed`
/// for every other skirmish player; map players keep their materials.
pub fn house(player: &Playback, owner: u32) -> [f32; 3] {
    house_of(&player.control_bar, player.local, owner)
}
pub fn house_of(
    bar: &rsage_scenario::templates::ControlBar,
    local: Option<u32>,
    owner: u32,
) -> [f32; 3] {
    // A lobby slot's color (GameSlot::getColor); scenarios without a lobby keep the
    // local player blue and the others red.
    if let Some(c) = bar.house_colors.get(&owner) {
        return c.map(|v| v as f32 / 255.0);
    }
    let name = if Some(owner) == local {
        "ColorBlue"
    } else if owner < rsage_sim::objects::MAP_PLAYER_BASE {
        "ColorRed"
    } else {
        return crate::ghost::NO_HOUSE;
    };
    bar.multiplayer_colors
        .get(name)
        .map_or(crate::ghost::NO_HOUSE, |c| c.map(|v| v as f32 / 255.0))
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
        Message::DestroySelectedGroup => "DESELECT".into(),
        Message::PurchaseScience { science } => format!("PURCHASE {science}"),
        Message::DoSpecialPower { power, .. } => format!("POWER {power}"),
        Message::DoSpecialPowerAtLocation {
            power, position, ..
        } => format!("POWER {power} AT {:.0} {:.0}", position[0], position[1]),
        Message::DoSpecialPowerAtObject { power, target, .. } => {
            format!("POWER {power} AT #{target}")
        }
        Message::DoSpecialPowerOverrideDestination {
            power, position, ..
        } => format!("RETARGET {power} AT {:.0} {:.0}", position[0], position[1]),
        Message::DoAttackObject { target } => format!("ATTACK OBJECT {target}"),
        Message::DoForceAttackObject { target } => format!("FORCE ATTACK OBJECT {target}"),
        Message::DoForceAttackGround { position } => {
            format!("FORCE FIRE AT {:.0} {:.0}", position[0], position[1])
        }
        Message::DoMoveTo { position } => format!("MOVE TO {:.0} {:.0}", position[0], position[1]),
        Message::AddWaypoint { position } => {
            format!("ADD WAYPOINT {:.0} {:.0}", position[0], position[1])
        }
        Message::CombatDrop { target, position } => match target {
            Some(id) => format!("COMBAT DROP AT #{id}"),
            None => format!("COMBAT DROP AT {:.0} {:.0}", position[0], position[1]),
        },
        Message::DoAttackMoveTo { position } => {
            format!("ATTACK MOVE TO {:.0} {:.0}", position[0], position[1])
        }
        Message::DoGuardPosition { position, .. } => {
            format!("GUARD {:.0} {:.0}", position[0], position[1])
        }
        Message::DoGuardObject { target, .. } => format!("GUARD #{target}"),
        Message::ResumeConstruction { target } => format!("RESUME #{target}"),
        Message::DozerCancelConstruct => "CANCEL CONSTRUCTION".into(),
        Message::DozerConstruct { unit, position, .. } => {
            format!("BUILD {unit} AT {:.0} {:.0}", position[0], position[1])
        }
        Message::DoStop => "STOP".into(),
        Message::DoScatter => "SCATTER".into(),
        Message::CreateFormation => "CREATE FORMATION".into(),
        Message::Sell => "SELL".into(),
        Message::QueueUpgrade { upgrade } => format!("QUEUE UPGRADE {upgrade}"),
        Message::CancelUpgrade { upgrade } => format!("CANCEL UPGRADE {upgrade}"),
        Message::DoRepair { target } => format!("REPAIR #{target}"),
        Message::Dock { target } => format!("DOCK {target}"),
        Message::GetRepaired { target } => format!("GET_REPAIRED {target}"),
        Message::GetHealed { target } => format!("GET_HEALED {target}"),
        Message::SwitchWeapons { slot } => format!("SWITCH_WEAPONS {slot}"),
        Message::Exit { object } => format!("EXIT {object}"),
        Message::DoWeaponAtLocation { slot, position, .. } => {
            format!("DO_WEAPON {slot} AT {:.0},{:.0}", position[0], position[1])
        }
        Message::DoWeaponAtObject { slot, target, .. } => format!("DO_WEAPON {slot} AT {target}"),
        Message::Enter { target } => format!("ENTER #{target}"),
        Message::Evacuate => "EVACUATE".into(),
        Message::InternetHack => "INTERNET HACK".into(),
        Message::EnableRetaliationMode { enabled } => format!("RETALIATION {enabled}"),
        Message::QueueUnitCreate {
            unit,
            production_id,
        } => format!("QUEUE {unit} #{production_id}"),
        Message::SetRallyPoint { object, position } => {
            format!("RALLY #{object} {:.0} {:.0}", position[0], position[1])
        }
        Message::CancelUnitCreate { production_id } => format!("CANCEL QUEUED #{production_id}"),
    };
    format!("T{} P{} {}", r.tick, r.player, body)
}
