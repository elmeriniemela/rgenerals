//! Player input: mouse picks and command bar presses become original GameMessages
//! queued on the shared world's current frame. Picking is presentation; only the
//! messages reach the core. Mirrors the context evaluation of `CommandXlat` and the
//! press handling of `ControlBar::processCommandUI` for the ported commands.
use crate::playback::Playback;
use crate::terrain::View;
use rgenerals_sim::command::{Availability, Button};
use rgenerals_sim::objects::{Message, MessageRecord, Object};
use rgenerals_sim::partition::Shape;
use std::path::Path;

/// Smallest pick cylinder around an object's origin (view units).
const PICK_RADIUS: f32 = 8.0;
const PICK_BELOW: f32 = 4.0;
const PICK_ABOVE: f32 = 16.0;

/// What the next world click does (`InGameUI` GUI command and pending placement).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Mode {
    #[default]
    Normal,
    /// DOZER_CONSTRUCT: the next left press anchors the structure, a drag rotates it.
    Place {
        unit: String,
        builder: u32,
        angle: f32,
        anchor: Option<[f32; 3]>,
        /// SPECIAL_POWER_CONSTRUCT (`setSpecialPowerConstructionCommandButton`): the
        /// placement fires this power at the spot instead of building there.
        power: Option<String>,
    },
    AttackMove,
    CombatDrop,
    /// HIJACK_VEHICLE, CONVERT_TO_CARBOMB and SABOTAGE_BUILDING (the command): the next
    /// click on an object a selected unit can do it to sends MSG_ENTER
    /// (`createEnterMessage`).
    Enter(String),
    Guard(u8),
    Rally(u32),
    /// GUI_COMMAND_PLACE_BEACON (Command_PlaceBeacon): the next click on the
    /// terrain places a beacon (`doPlaceBeacon`).
    Beacon,
    /// A targeted special power: the next click at a location or on an object.
    Power {
        /// The armed CommandButton, for its RadiusCursorType.
        button: String,
        power: String,
        source: u32,
        at_object: bool,
        /// GUI_COMMAND_SPECIAL_POWER_FROM_SHORTCUT.
        shortcut: bool,
    },
    /// FIRE_WEAPON: the next click fires the slot at a location or an object.
    Weapon {
        /// The armed CommandButton, for its RadiusCursorType.
        button: String,
        slot: usize,
        max_shots: i32,
        at_object: bool,
        at_position: bool,
    },
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pick {
    Actor(u32),
    /// Game-space terrain point.
    Ground([f32; 3]),
}
/// One button in the command bar grid.
#[derive(Debug, Clone)]
pub struct Slot {
    /// 1-based `CommandSet` slot.
    pub slot: usize,
    pub button: Button,
    pub label: String,
    pub hotkey: Option<char>,
    pub availability: Availability,
    pub cost: Option<i32>,
    /// The rider an EXIT_CONTAINER slot lets out.
    pub rider: Option<u32>,
    /// The inverse build-up clock a not-ready special power or clip-reloading weapon
    /// draws, in whole percent (`GadgetButtonDrawInverseClock`).
    pub clock: Option<f32>,
}
/// One production queue row; pressing it cancels the entry.
#[derive(Debug, Clone)]
pub struct QueueRow {
    /// The unit's or upgrade's `ButtonImage` (`populateBuildQueue`).
    pub image: Option<String>,
    /// The queued unit's template (none for an upgrade).
    pub unit: Option<String>,
    pub percent: f32,
    pub cancel: Message,
}

/// The local player's living selection.
pub fn selection(player: &Playback) -> Vec<u32> {
    // GameLogicDispatch in a replay with UseCameraInReplays: the looked-at player's
    // selected group becomes the client's selection.
    let follow = (player.observer.look).filter(|_| player.observer.follow);
    let Some(local) = follow.or(player.local) else {
        return vec![];
    };
    let core = player.world.core();
    core.selection(local)
        .iter()
        .copied()
        .filter(|&id| !core.is_effectively_dead(id))
        .collect()
}
/// `InGameUI::evaluateSoloNexus`: the one MOB_NEXUS of a selection otherwise made of
/// IGNORED_IN_GUI objects only (an Angry Mob with its members).
pub fn solo_nexus(player: &Playback) -> Option<u32> {
    let core = player.world.core();
    let mut nexus = None;
    for id in selection(player) {
        let Some(o) = core.object(id) else { continue };
        if kind(player, o, "MOB_NEXUS") {
            if nexus.is_some() {
                return None;
            }
            nexus = Some(id);
        } else if !kind(player, o, "IGNORED_IN_GUI") {
            return None;
        }
    }
    nexus
}
/// The selection the control bar evaluates: a solo nexus stands for its whole mob
/// (`getSoloNexusSelectedDrawableID`), and `populateMultiSelect` ignores
/// IGNORED_IN_GUI objects.
pub fn bar_selection(player: &Playback) -> Vec<u32> {
    if let Some(nexus) = solo_nexus(player) {
        return vec![nexus];
    }
    let core = player.world.core();
    selection(player)
        .into_iter()
        .filter(|&id| {
            core.object(id)
                .is_some_and(|o| !kind(player, o, "IGNORED_IN_GUI"))
        })
        .collect()
}
/// MSG_MOUSEOVER_DRAWABLE_HINT's `m_mousedOverDrawableID`: the object under the
/// cursor, except that a mob member stands for its nexus.
pub fn moused_over(view: &View, player: &Playback, cursor: [f32; 2]) -> Option<u32> {
    let Some(Pick::Actor(id)) = pick(view, player, cursor) else {
        return None;
    };
    let core = player.world.core();
    if kind(player, core.object(id)?, "IGNORED_IN_GUI") {
        return core.mob_slaver(id);
    }
    Some(id)
}
fn kind(player: &Playback, o: &Object, kind: &str) -> bool {
    player.templates[o.template].is_kind_of(kind)
}
/// InGameUI::selectNextIdleWorker cycles the selection and looks at the worker.
pub fn next_idle_worker(player: &Playback) -> Option<(Message, [f32; 2])> {
    let core = player.world.core();
    let workers: Vec<_> = core.idle_workers(player.local?).collect();
    let selected = selection(player);
    let next = if selected.len() == 1 {
        workers
            .iter()
            .position(|o| core.contained_by(o.actor.id).unwrap_or(o.actor.id) == selected[0])
            .map_or(0, |i| (i + 1) % workers.len())
    } else {
        0
    };
    let worker = workers.get(next)?;
    Some((
        Message::CreateSelectedGroup {
            new_group: true,
            objects: vec![
                core.contained_by(worker.actor.id)
                    .unwrap_or(worker.actor.id),
            ],
        },
        [worker.position[0], worker.position[1]],
    ))
}
/// `CommandXlat`'s select next/previous unit (Ctrl+Right/Left) and worker (Ctrl+Up/Down):
/// the drawable list is newest first, so "next" walks to newer objects and wraps to the
/// oldest. Units must be mobile and not NO_SELECT, workers DOZERs; both local and not
/// contained. With nothing selected, "next" takes the oldest match and "previous" only
/// the newest object, if it matches (the original loop stops at the list head). Returns
/// the new selection message and the spot to look at.
pub fn cycle_selection(
    player: &Playback,
    forward: bool,
    workers: bool,
) -> Option<(Message, [f32; 2])> {
    let core = player.world.core();
    let local = player.local?;
    let tick = player.world.tick();
    let eligible = |o: &Object| {
        o.actor.player == local
            && core.contained_by(o.actor.id).is_none()
            && if workers {
                kind(player, o, "DOZER")
            } else {
                !kind(player, o, "IMMOBILE") && !o.disabled(tick) && !kind(player, o, "NO_SELECT")
            }
    };
    let mut ids: Vec<u32> = core.objects().map(|o| o.actor.id).collect();
    ids.sort_unstable();
    let selected = selection(player);
    let pick = match selected.first() {
        None if forward => ids
            .iter()
            .copied()
            .find(|&id| core.object(id).is_some_and(eligible)),
        None => ids
            .last()
            .copied()
            .filter(|&id| core.object(id).is_some_and(eligible)),
        Some(&first) => {
            if core.object(first)?.actor.player != local {
                return None;
            }
            let at = ids.iter().position(|&id| id == first)?;
            let n = ids.len();
            (1..n)
                .map(|k| {
                    if forward {
                        ids[(at + k) % n]
                    } else {
                        ids[(at + n - k) % n]
                    }
                })
                .find(|&id| core.object(id).is_some_and(eligible))
        }
    }?;
    let o = core.object(pick)?;
    Some((
        Message::CreateSelectedGroup {
            new_group: true,
            objects: vec![pick],
        },
        [o.position[0], o.position[1]],
    ))
}
/// MSG_META_SELECT_HERO (Ctrl+H): the local player's first HERO, or its container,
/// selected and looked at.
pub fn select_hero(player: &Playback) -> Option<(Message, [f32; 2])> {
    let core = player.world.core();
    let local = player.local?;
    let hero = core
        .objects()
        .find(|o| o.actor.player == local && kind(player, o, "HERO"))?;
    let id = core.contained_by(hero.actor.id).unwrap_or(hero.actor.id);
    let o = core.object(id)?;
    Some((
        Message::CreateSelectedGroup {
            new_group: true,
            objects: vec![id],
        },
        [o.position[0], o.position[1]],
    ))
}
/// `viewCommandCenter` (H): the last COMMANDCENTER the player owns, else its most
/// expensive structure.
pub fn command_center_view(player: &Playback) -> Option<[f32; 2]> {
    let core = player.world.core();
    let local = player.local?;
    let mut center = None;
    let mut best: Option<(i32, [f32; 2])> = None;
    for o in core.objects().filter(|o| o.actor.player == local) {
        let at = [o.position[0], o.position[1]];
        if kind(player, o, "COMMANDCENTER") {
            center = Some(at);
        } else if kind(player, o, "STRUCTURE") {
            let cost = core.build_cost_of(local, o.template);
            if best.is_none_or(|(c, _)| cost > c) {
                best = Some((cost, at));
            }
        }
    }
    center.or(best.map(|(_, at)| at))
}
/// `InGameUI::selectUnitsMatchingCurrentSelection` (E): add the not yet selected,
/// mass-selectable local units equivalent to the selection's templates on screen, or
/// across the map when the screen adds none, with the GUI message that says where.
pub fn select_matching(view: &View, player: &Playback) -> Matching {
    match matching(view, player, &selection(player), Some(true)) {
        Matching::Screen(None) => matching(view, player, &selection(player), Some(false)),
        found => found,
    }
}
/// What `selectMatchingAcrossRegion` found for `selected`: nothing useful selected
/// (GUI:NothingSelected), or the newly selected units on screen or across the map.
pub enum Matching {
    Nothing,
    Screen(Option<Message>),
    Map(Option<Message>),
}
impl Matching {
    /// selectMatchingAcrossScreen/AcrossMap's message; across the map, adding none
    /// still says so unless the first selected object is a structure.
    pub fn label(&self, player: &Playback) -> Option<&'static str> {
        match self {
            Matching::Nothing => Some("GUI:NothingSelected"),
            Matching::Screen(Some(_)) => Some("GUI:SelectedAcrossScreen"),
            Matching::Screen(None) => None,
            Matching::Map(Some(_)) => Some("GUI:SelectedAcrossMap"),
            Matching::Map(None) => {
                let core = player.world.core();
                let structure = ui_selection(player)
                    .first()
                    .and_then(|&id| core.object(id))
                    .is_some_and(|o| kind(player, o, "STRUCTURE"));
                (!structure).then_some("GUI:SelectedAcrossMap")
            }
        }
    }
    pub fn message(self) -> Option<Message> {
        match self {
            Matching::Screen(m) | Matching::Map(m) => m,
            Matching::Nothing => None,
        }
    }
}
/// `InGameUI::selectMatchingAcrossRegion` over the screen (`Some(true)`) or the map:
/// `similarUnitSelection` takes the local, uncontained, mass-selectable units not yet
/// selected whose template is equivalent to a selected one's (any car bomb when a car
/// bomb is selected).
pub fn matching(
    view: &View,
    player: &Playback,
    selected: &[u32],
    screen: Option<bool>,
) -> Matching {
    let core = player.world.core();
    let Some(local) = player.local else {
        return Matching::Nothing;
    };
    let mine: Vec<&Object> = selected
        .iter()
        .filter_map(|&id| core.object(id))
        .filter(|o| o.actor.player == local)
        .collect();
    if mine.is_empty() {
        return Matching::Nothing;
    }
    let car_bomb = mine.iter().any(|o| core.car_bomb(o.actor.id));
    let keep = |o: &Object| {
        let t = &player.templates[o.template];
        (mine
            .iter()
            .any(|m| t.is_equivalent_to(&player.templates[m.template]))
            || (car_bomb && core.car_bomb(o.actor.id)))
            && !selected.contains(&o.actor.id)
            && !kind(player, o, "STRUCTURE")
    };
    let found = if screen == Some(true) {
        on_screen(view, player, &keep)
    } else {
        across_map(player, &keep)
    };
    let message = (!found.is_empty()).then_some(Message::CreateSelectedGroup {
        new_group: false,
        objects: found,
    });
    if screen == Some(true) {
        Matching::Screen(message)
    } else {
        Matching::Map(message)
    }
}
/// MSG_META_SELECT_ALL (Q) and SELECT_ALL_AIRCRAFT (W): the selection is dropped when
/// any member does not fit (Patch 1.03), then `selectAllUnitsByType` adds the local,
/// mass-selectable units that are not DOZER, HARVESTER or IGNORES_SELECT_ALL (and are
/// AIRCRAFT for W), on screen, else across the map.
pub fn select_all(view: &View, player: &Playback, aircraft: bool) -> Vec<Message> {
    let core = player.world.core();
    let excluded = |o: &Object| {
        ["DOZER", "HARVESTER", "IGNORES_SELECT_ALL"]
            .iter()
            .any(|k| kind(player, o, k))
    };
    let mut selected = selection(player);
    let mut messages = vec![];
    if selected.iter().filter_map(|&id| core.object(id)).any(|o| {
        excluded(o)
            || if aircraft {
                !kind(player, o, "AIRCRAFT")
            } else {
                kind(player, o, "STRUCTURE")
            }
    }) {
        messages.push(Message::DestroySelectedGroup);
        selected.clear();
    }
    let keep = |o: &Object| {
        !excluded(o)
            && (!aircraft || kind(player, o, "AIRCRAFT"))
            && !kind(player, o, "STRUCTURE")
            && !selected.contains(&o.actor.id)
    };
    if let Some(objects) = mass_select(view, player, keep) {
        messages.push(Message::CreateSelectedGroup {
            new_group: selected.is_empty(),
            objects,
        });
    }
    messages
}
/// The local, living, selectable, uncontained units passing `keep` on screen, else
/// across the map; none when both are empty.
fn mass_select(view: &View, player: &Playback, keep: impl Fn(&Object) -> bool) -> Option<Vec<u32>> {
    let found = on_screen(view, player, &keep);
    if !found.is_empty() {
        return Some(found);
    }
    let all = across_map(player, &keep);
    (!all.is_empty()).then_some(all)
}
fn on_screen(view: &View, player: &Playback, keep: &impl Fn(&Object) -> bool) -> Vec<u32> {
    on_screen_units(view, player, |o, p| {
        keep(o)
            && (0.0..=crate::render::WIDTH).contains(&p[0])
            && (0.0..=crate::render::HEIGHT).contains(&p[1])
    })
}
fn across_map(player: &Playback, keep: &impl Fn(&Object) -> bool) -> Vec<u32> {
    let core = player.world.core();
    core.objects()
        .filter(|o| {
            Some(o.actor.player) == player.local
                && o.actor.health > 0.0
                && core.selectable(o.actor.id)
                && core.contained_by(o.actor.id).is_none()
                && keep(o)
        })
        .map(|o| o.actor.id)
        .collect()
}
fn under_construction(player: &Playback, id: u32) -> bool {
    player
        .world
        .core()
        .construction_report()
        .and_then(|r| r.sites.get(&id))
        .is_some_and(|s| s.under_construction)
}

/// `W3DView::pickDrawable`: the visible selectable or structure object whose drawn
/// geometry the cursor ray hits first, else the ground. An object drawn without a
/// loaded model takes its geometry footprint instead.
pub fn pick(view: &View, player: &Playback, cursor: [f32; 2]) -> Option<Pick> {
    let (eye, dir) = view.camera.ray(cursor);
    let core = player.world.core();
    let mut sources: std::collections::HashMap<u32, Vec<crate::terrain::PickSource>> =
        Default::default();
    for s in view.pick_sources(player) {
        sources.entry(s.id).or_default().push(s);
    }
    let mut best: Option<(f32, u32)> = None;
    // Salvage crates are SELECTABLE but dead: the context pick still finds them for
    // canSelectionSalvage (a selected SALVAGER), never for selection.
    let salvager = selection(player)
        .iter()
        .filter_map(|&id| core.object(id))
        .any(|m| kind(player, m, "SALVAGER"));
    for o in core.objects() {
        let p = [o.position[0], o.position[2], o.position[1]];
        let a = dir[0] * dir[0] + dir[2] * dir[2];
        let salvage = salvager && core.is_salvage_crate(o.actor.id);
        if (o.actor.health <= 0.0 && !salvage)
            || a == 0.0
            || core.contained_by(o.actor.id).is_some()
            || core.unselectable(o.actor.id)
            || !(core.selectable(o.actor.id) || kind(player, o, "STRUCTURE") || salvage)
            || !crate::presentation::visible(player, view, o)
        {
            continue;
        }
        if let Some(sources) = sources.get(&o.actor.id) {
            let hit = sources
                .iter()
                .filter_map(|s| view.pick_distance(player, s, eye, dir))
                .reduce(f32::min);
            if let Some(t) = hit
                && best.is_none_or(|(b, _)| t < b)
            {
                best = Some((t, o.actor.id));
            }
            continue;
        }
        let entry = core.partition().and_then(|p| p.entry(o.actor.id));
        let above = core
            .object_height(o.actor.id)
            .unwrap_or(0.0)
            .max(PICK_ABOVE);
        let shape = entry.map_or((Shape::Cylinder, 0.0, 0.0, 0.0), |e| {
            (
                e.geometry.shape,
                e.geometry.major,
                e.geometry.minor,
                e.angle,
            )
        });
        if let Some(t) = ray_hit(eye, dir, p, shape, [p[1] - PICK_BELOW, p[1] + above])
            && best.is_none_or(|(b, _)| t < b)
        {
            best = Some((t, o.actor.id));
        }
    }
    if let Some((_, id)) = best {
        return Some(Pick::Actor(id));
    }
    ground(view, player, cursor).map(Pick::Ground)
}
/// Where the view-space ray first enters the object's geometry footprint (a box turned
/// by its angle, else a circle of the major radius), extruded over `heights`; each
/// extent is at least `PICK_RADIUS`.
fn ray_hit(
    eye: [f32; 3],
    dir: [f32; 3],
    p: [f32; 3],
    (shape, major, minor, angle): (Shape, f32, f32, f32),
    heights: [f32; 2],
) -> Option<f32> {
    let (major, minor) = (major.max(PICK_RADIUS), minor.max(PICK_RADIUS));
    // Into the footprint's frame: view X/Z are game x/y.
    let (sin, cos) = angle.sin_cos();
    let local = |x: f32, y: f32| [cos * x + sin * y, -sin * x + cos * y];
    let origin = local(eye[0] - p[0], eye[2] - p[2]);
    let toward = local(dir[0], dir[2]);
    let (mut lo, mut hi) = (0.0f32, f32::INFINITY);
    let mut slab = |o: f32, d: f32, min: f32, max: f32| {
        if d == 0.0 {
            if o < min || o > max {
                hi = -1.0;
            }
            return;
        }
        let (a, b) = ((min - o) / d, (max - o) / d);
        lo = lo.max(a.min(b));
        hi = hi.min(a.max(b));
    };
    slab(eye[1], dir[1], heights[0], heights[1]);
    if shape == Shape::Box {
        slab(origin[0], toward[0], -major, major);
        slab(origin[1], toward[1], -minor, minor);
    } else {
        let a = toward[0] * toward[0] + toward[1] * toward[1];
        let b = origin[0] * toward[0] + origin[1] * toward[1];
        let c = origin[0] * origin[0] + origin[1] * origin[1] - major * major;
        let disc = b * b - a * c;
        if a == 0.0 || disc < 0.0 {
            if c > 0.0 {
                return None;
            }
        } else {
            let root = disc.sqrt();
            lo = lo.max((-b - root) / a);
            hi = hi.min((-b + root) / a);
        }
    }
    (lo <= hi).then_some(lo)
}
/// The logical terrain point under the cursor.
pub fn ground(view: &View, player: &Playback, cursor: [f32; 2]) -> Option<[f32; 3]> {
    let (eye, dir) = view.camera.ray(cursor);
    // March the ray in ~2-unit steps until it passes below the logical ground, then
    // bisect. View XYZ is game X, height, game Y.
    let terrain = player.world.core().terrain()?;
    let above = |t: f32| {
        let q: [f32; 3] = std::array::from_fn(|i| eye[i] + dir[i] * t);
        terrain.sample(q[0], q[2]).ok().map(|s| q[1] - s.height)
    };
    let length = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
    let step = 2.0 / length;
    let (mut lo, mut t) = (None, 0.0);
    while t < 50_000.0 / length {
        match above(t) {
            Some(h) if h <= 0.0 => {
                let mut lo = lo?;
                let mut hi = t;
                for _ in 0..24 {
                    let mid = (lo + hi) * 0.5;
                    if above(mid).is_some_and(|h| h > 0.0) {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let q: [f32; 3] = std::array::from_fn(|i| eye[i] + dir[i] * hi);
                let ground = terrain.sample(q[0], q[2]).ok()?.height;
                return Some([q[0], q[2], ground]);
            }
            Some(_) => lo = Some(t),
            None => lo = None,
        }
        t += step;
    }
    None
}

/// Queue one GameMessage for the local player on the current frame.
pub fn send(player: &mut Playback, message: Message) -> Result<MessageRecord, String> {
    let local = player.local.ok_or("no local player")?;
    let record = MessageRecord {
        tick: player.world.tick(),
        player: local,
        message,
    };
    // sendLocalGameMessage: a network game's orders run on every peer's frame.
    match &mut player.network {
        Some(network) => network.peer.send(record.tick, record.message.clone()),
        None => player.world.core_mut().queue_message(record.clone())?,
    }
    Ok(record)
}

/// Left click on the world: select the local unit under the cursor, else deselect.
pub fn select_message(player: &Playback, pick: Option<Pick>, add: bool) -> Option<Message> {
    let core = player.world.core();
    match pick {
        // SelectionXlat: a prefer-selection (Shift) click on an already selected
        // object deselects it.
        Some(Pick::Actor(id))
            if add
                && core.object(id)?.actor.player == player.local?
                && selection(player).contains(&id) =>
        {
            Some(Message::RemoveFromSelectedGroup { objects: vec![id] })
        }
        Some(Pick::Actor(id)) if core.object(id)?.actor.player == player.local? => {
            Some(Message::CreateSelectedGroup {
                new_group: !add,
                objects: vec![id],
            })
        }
        _ if add => None,
        _ => Some(Message::DestroySelectedGroup),
    }
}
/// Mobile local units whose origin projects into the drag rectangle.
pub fn box_select(view: &View, player: &Playback, from: [f32; 2], to: [f32; 2]) -> Vec<u32> {
    let (x0, x1) = (from[0].min(to[0]), from[0].max(to[0]));
    let (y0, y1) = (from[1].min(to[1]), from[1].max(to[1]));
    on_screen_units(view, player, |o, p| {
        !kind(player, o, "STRUCTURE") && (x0..=x1).contains(&p[0]) && (y0..=y1).contains(&p[1])
    })
}
/// A living local unit the player may mass-select (`isMassSelectable`, not a structure).
pub fn mass_selectable_local(player: &Playback, id: u32) -> bool {
    let core = player.world.core();
    core.object(id).is_some_and(|o| {
        Some(o.actor.player) == player.local
            && o.actor.health > 0.0
            && core.selectable(id)
            && !kind(player, o, "STRUCTURE")
    })
}
fn on_screen_units(
    view: &View,
    player: &Playback,
    keep: impl Fn(&Object, [f32; 2]) -> bool,
) -> Vec<u32> {
    let core = player.world.core();
    core.objects()
        .filter(|o| {
            Some(o.actor.player) == player.local
                && o.actor.health > 0.0
                && core.selectable(o.actor.id)
                && core.contained_by(o.actor.id).is_none()
                && view
                    .camera
                    .project([o.position[0], o.position[2], o.position[1]])
                    .is_some_and(|p| keep(o, p))
        })
        .map(|o| o.actor.id)
        .collect()
}

/// Ctrl+left click: MSG_DO_FORCE_ATTACK_OBJECT on an object, MSG_DO_FORCE_ATTACK_GROUND
/// on ground, when `canAnyForceAttack` passes: only the first selected unit is asked
/// (`canObjectForceAttack`).
pub fn force_fire_message(player: &Playback, pick: Option<Pick>) -> Option<Message> {
    let selected = selection(player);
    let &first = selected.first()?;
    let core = player.world.core();
    match pick? {
        Pick::Ground(position) => core
            .can_force_attack(first, None, position)
            .then_some(Message::DoForceAttackGround { position }),
        Pick::Actor(target) => {
            let position = core.object(target)?.position;
            core.can_force_attack(first, Some(target), position)
                .then_some(Message::DoForceAttackObject { target })
        }
    }
}

/// `evaluateForceAttack`'s DO_HINT: Some(true) for MSG_DO_FORCE_ATTACK_*_HINT,
/// Some(false) for MSG_IMPOSSIBLE_ATTACK_HINT (INVALID_SHOT), None for no hint.
pub fn force_attack_hint(player: &Playback, pick: Option<Pick>) -> Option<bool> {
    use rgenerals_sim::objects::CanAttack;
    let &first = selection(player).first()?;
    let core = player.world.core();
    let result = match pick? {
        Pick::Ground(position) => core.force_attack_result(first, None, position),
        Pick::Actor(target) => {
            let position = core.object(target)?.position;
            core.force_attack_result(first, Some(target), position)
        }
    };
    match result {
        CanAttack::Possible | CanAttack::PossibleAfterMoving => Some(true),
        CanAttack::InvalidShot => Some(false),
        CanAttack::NotPossible => None,
    }
}

/// `evaluateContextCommand`'s DO_HINT message, which picks the cursor (`InGameUI`'s
/// MOUSEMODE_DEFAULT hint switch).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hint {
    MoveTo,
    AttackObject,
    /// MSG_DO_ATTACK_OBJECT_AFTER_MOVING_HINT: OUTRANGE.
    AttackAfterMoving,
    ImpossibleAttack,
    ResumeConstruction,
    Dock,
    DoRepair,
    GetRepaired,
    GetHealed,
    /// MSG_HIJACK_HINT, MSG_CONVERT_TO_CARBOMB_HINT, MSG_SABOTAGE_HINT.
    EnterAggressively,
    Enter,
    Salvage,
    CaptureBuilding,
    Hack,
    SetRallyPoint,
    OverrideDestination,
    /// MSG_DO_INVALID_HINT: no selected unit can path to the clear spot.
    Invalid,
}
/// One `evaluateContextCommand` evaluation: its hint, and the message a click sends
/// (none for a move onto an object, nor for an impossible attack).
#[derive(Debug, Clone, PartialEq)]
pub struct Context {
    pub hint: Hint,
    pub message: Option<Message>,
}
/// `CommandXlat::evaluateContextCommand`'s DO_HINT for the ported commands, which
/// evaluates a moused-over object at its own position.
pub fn context(player: &Playback, pick: Option<Pick>) -> Option<Context> {
    context_at(player, pick, None)
}
/// `evaluateContextCommand`; `at` is a click's DO_COMMAND position, the terrain under
/// the cursor (`screenToTerrain`) even over an object.
fn context_at(player: &Playback, pick: Option<Pick>, at: Option<[f32; 3]>) -> Option<Context> {
    use rgenerals_sim::objects::CanAttack;
    let local = player.local?;
    let core = player.world.core();
    let group = selection(player);
    let members: Vec<&Object> = group.iter().filter_map(|&id| core.object(id)).collect();
    let first = *members.first()?;
    let hint = |hint, message| Some(Context { hint, message });
    if let Some(power) = core.special_power_override(first.actor.id) {
        let position = match pick? {
            Pick::Ground(p) => p,
            Pick::Actor(id) => match at {
                Some(at) => at,
                None => core.object(id)?.position,
            },
        };
        // ActionManager::canOverrideSpecialPowerDestination: not into the black
        // shroud of the controlling player; the click falls through instead.
        let shrouded = core.shroud_status(first.actor.player, [position[0], position[1]])
            == Some(rgenerals_sim::shroud::Status::Shrouded);
        if !shrouded {
            return hint(
                Hint::OverrideDestination,
                Some(Message::DoSpecialPowerOverrideDestination {
                    power,
                    position,
                    source: Some(first.actor.id),
                }),
            );
        }
    }
    let any = |test: &dyn Fn(&Object) -> bool| members.iter().any(|o| test(o));
    let structures = members.iter().all(|o| kind(player, o, "STRUCTURE"));
    // The final move: a hint only onto an object, and an invalid one where no
    // selected unit could path to a clear spot.
    let move_to = |position: [f32; 3], onto: bool| {
        let reachable = core.move_hint_reachable(local, &group, position);
        let message = (!onto).then_some(Message::DoMoveTo { position });
        hint(
            if reachable || onto {
                Hint::MoveTo
            } else {
                Hint::Invalid
            },
            message,
        )
    };
    let target = match pick? {
        Pick::Ground(position) => {
            if structures {
                let producer = core
                    .production_report()
                    .is_some_and(|p| p.queues.contains_key(&first.actor.id));
                if group.len() == 1 && producer {
                    return hint(
                        Hint::SetRallyPoint,
                        Some(Message::SetRallyPoint {
                            object: first.actor.id,
                            position,
                        }),
                    );
                }
            }
            return move_to(position, false);
        }
        Pick::Actor(target) => target,
    };
    let o = core.object(target)?;
    let own = o.actor.player == local;
    // CommandXlat's order: resume construction, dock, repair, get repaired, get
    // healed, the infiltrations, salvage and enter come before attacking.
    if any(&|m| core.can_resume_construction_of(m.actor.id, target)) {
        return hint(
            Hint::ResumeConstruction,
            Some(Message::ResumeConstruction { target }),
        );
    }
    if any(&|m| core.truck_boxes(m.actor.id).is_some())
        && (core.warehouse_boxes(target).is_some() || (own && kind(player, o, "FS_SUPPLY_CENTER")))
    {
        return hint(Hint::Dock, Some(Message::Dock { target }));
    }
    if any(&|m| core.can_player_repair(m.actor.id, target)) {
        return hint(Hint::DoRepair, Some(Message::DoRepair { target }));
    }
    if any(&|m| core.can_get_repaired_at(m.actor.id, target)) {
        return hint(Hint::GetRepaired, Some(Message::GetRepaired { target }));
    }
    if any(&|m| core.can_get_healed_at(m.actor.id, target)) {
        return hint(Hint::GetHealed, Some(Message::GetHealed { target }));
    }
    if ["HIJACK_VEHICLE", "CONVERT_TO_CARBOMB", "SABOTAGE_BUILDING"]
        .iter()
        .any(|kind| any(&|m| core.can_do_enter_action(m.actor.id, target, kind)))
    {
        return hint(Hint::EnterAggressively, Some(Message::Enter { target }));
    }
    // canSelectionSalvage: a salvage crate and any selected SALVAGER.
    if core.is_salvage_crate(target) && any(&|m| kind(player, m, "SALVAGER")) {
        return hint(
            Hint::Salvage,
            Some(Message::DoSalvage {
                position: o.position,
            }),
        );
    }
    if any(&|m| core.can_enter(m.actor.id, target)) {
        return hint(Hint::Enter, Some(Message::Enter { target }));
    }
    // getCanSelectedObjectsAttack(SELECTION_ANY): the best member's result.
    let rank = |r: CanAttack| match r {
        CanAttack::NotPossible => 0,
        CanAttack::InvalidShot => 1,
        CanAttack::PossibleAfterMoving => 2,
        CanAttack::Possible => 3,
    };
    let result = members
        .iter()
        .map(|m| core.attack_result(m.actor.id, target))
        .max_by_key(|&r| rank(r))
        .unwrap_or(CanAttack::NotPossible);
    match result {
        CanAttack::Possible => {
            return hint(Hint::AttackObject, Some(Message::DoAttackObject { target }));
        }
        CanAttack::PossibleAfterMoving => {
            return hint(
                Hint::AttackAfterMoving,
                Some(Message::DoAttackObject { target }),
            );
        }
        _ => {}
    }
    // Building capture, then the hacks.
    if let Some(power) = core.context_ability(&group, target) {
        let kind = if core.infantry_capture(&power) {
            Hint::CaptureBuilding
        } else {
            Hint::Hack
        };
        return hint(
            kind,
            Some(Message::DoSpecialPowerAtObject {
                power,
                target,
                source: None,
            }),
        );
    }
    if result == CanAttack::InvalidShot {
        return hint(Hint::ImpossibleAttack, None);
    }
    move_to(o.position, true)
}
/// The message `context` would send.
pub fn context_message(player: &Playback, pick: Option<Pick>) -> Option<Message> {
    context(player, pick)?.message
}
/// A click's command (`evaluateContextCommand` DO_COMMAND) at the terrain point `at`
/// under the cursor: a picked object with nothing more specific to do is no move
/// target, and a beam or gunship drives to `at`, not to the picked object.
pub fn click_message(
    player: &Playback,
    pick: Option<Pick>,
    at: Option<[f32; 3]>,
) -> Option<Message> {
    context_at(player, pick, at)?.message
}
/// SelectionInfo's `contextCommandForNewSelection` for a point left click on an object
/// in the default mouse scheme: whether the click commands the selection instead of
/// selecting the object. `prefer_selection` is the Shift selection modifier.
pub fn click_commands(player: &Playback, target: u32, prefer_selection: bool) -> bool {
    let (Some(local), core) = (player.local, player.world.core()) else {
        return false;
    };
    let mine: Vec<&Object> = selection(player)
        .iter()
        .filter_map(|&id| core.object(id))
        .filter(|o| o.actor.player == local)
        .collect();
    let Some(o) = core.object(target) else {
        return false;
    };
    if mine.is_empty() {
        return false;
    }
    let valid = || context_message(player, Some(Pick::Actor(target))).is_some();
    if core.player_enemies(local, o.actor.player) {
        return valid();
    }
    if o.actor.player == local {
        return !prefer_selection && valid();
    }
    if core.player_allies(local, o.actor.player) {
        return valid();
    }
    if mine.iter().any(|m| kind(player, m, "INFANTRY")) && core.garrisonable(target) {
        return true;
    }
    valid()
}
/// A left click while a command mode is armed; returns the message and the next mode.
pub fn mode_message(player: &Playback, mode: &Mode, pick: Option<Pick>) -> Option<Message> {
    if let Mode::Power {
        power,
        source,
        at_object,
        ..
    } = mode
    {
        let core = player.world.core();
        return match pick? {
            Pick::Actor(target) if *at_object => Some(Message::DoSpecialPowerAtObject {
                power: power.clone(),
                target,
                source: Some(*source),
            }),
            Pick::Actor(target) => Some(Message::DoSpecialPowerAtLocation {
                power: power.clone(),
                position: core.object(target)?.position,
                angle: 0.0,
                source: Some(*source),
            }),
            Pick::Ground(position) if !*at_object => Some(Message::DoSpecialPowerAtLocation {
                power: power.clone(),
                position,
                angle: 0.0,
                source: Some(*source),
            }),
            Pick::Ground(_) => None,
        };
    }
    if let &Mode::Weapon {
        slot,
        max_shots,
        at_object,
        at_position,
        ..
    } = mode
    {
        let core = player.world.core();
        return match pick? {
            Pick::Actor(target) if at_object => Some(Message::DoWeaponAtObject {
                slot,
                target,
                max_shots,
            }),
            Pick::Actor(target) if at_position => Some(Message::DoWeaponAtLocation {
                slot,
                position: core.object(target)?.position,
                max_shots,
            }),
            Pick::Ground(position) if at_position => Some(Message::DoWeaponAtLocation {
                slot,
                position,
                max_shots,
            }),
            _ => None,
        };
    }
    if let Mode::Enter(kind) = mode {
        let core = player.world.core();
        return match pick? {
            Pick::Actor(target)
                if selection(player)
                    .iter()
                    .any(|&id| core.can_do_enter_action(id, target, kind)) =>
            {
                Some(Message::Enter { target })
            }
            _ => None,
        };
    }
    if *mode == Mode::CombatDrop {
        let core = player.world.core();
        return match pick? {
            Pick::Actor(target)
                if selection(player)
                    .iter()
                    .any(|&id| core.can_combat_drop(id, target)) =>
            {
                Some(Message::CombatDrop {
                    target: Some(target),
                    position: core.object(target)?.position,
                })
            }
            Pick::Ground(position) => Some(Message::CombatDrop {
                target: None,
                position,
            }),
            _ => None,
        };
    }
    let position = match pick? {
        Pick::Ground(p) => p,
        Pick::Actor(_) => return None,
    };
    match mode {
        Mode::AttackMove => Some(Message::DoAttackMoveTo { position }),
        Mode::Guard(mode) => Some(Message::DoGuardPosition {
            position,
            mode: *mode,
        }),
        Mode::Rally(object) => Some(Message::SetRallyPoint {
            object: *object,
            position,
        }),
        Mode::Beacon => Some(Message::PlaceBeacon { position }),
        Mode::CombatDrop
        | Mode::Enter(_)
        | Mode::Normal
        | Mode::Place { .. }
        | Mode::Power { .. }
        | Mode::Weapon { .. } => None,
    }
}

/// `&` marks the hotkey letter in a translated label.
pub fn split_label(text: &str) -> (String, Option<char>) {
    let mut hotkey = None;
    let mut label = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '&' {
            if let Some(next) = chars.next() {
                hotkey = hotkey.or(Some(next.to_ascii_lowercase()));
                label.push(next);
            }
        } else {
            label.push(c);
        }
    }
    (label, hotkey)
}
/// The stock button's slot for one selected object, unless COMMAND_HIDDEN.
fn slot_of(player: &Playback, id: u32, slot: usize, name: &str) -> Option<Slot> {
    let core = player.world.core();
    let button = core.command_button(name)?.clone();
    let availability = core.command_availability(id, &button);
    if availability == Availability::Hidden {
        return None;
    }
    let (label, hotkey) = split_label(player.control_bar.labels.get(name).map_or(name, |s| s));
    let clock = core.command_clock(id, &button);
    Some(Slot {
        slot,
        cost: core.command_cost(core.object(id)?.actor.player, &button),
        button,
        label,
        hotkey,
        availability,
        rider: None,
        clock,
    })
}
/// `evaluateContextUI`'s CB_CONTEXT_OCL_TIMER: an unsold, finished object with an
/// OCLUpdate, unless it is a garrison without a command set (STRUCTURE_INVENTORY).
pub fn ocl_timer_context(player: &Playback, id: u32) -> bool {
    let core = player.world.core();
    let Some(o) = core.object(id) else {
        return false;
    };
    let command_set = !core.command_set_buttons(id).is_empty();
    core.ocl_timer(id).is_some()
        && !o.sold()
        && !under_construction(player, id)
        && !(core.garrisonable(id) && !command_set)
}
/// The command bar for the selection (`ControlBar::switchToContext`): a structure under
/// construction offers only its cancel; a group shares OK_FOR_MULTI_SELECT buttons.
pub fn command_slots(player: &Playback) -> Vec<Slot> {
    let group = bar_selection(player);
    let core = player.world.core();
    let Some(&first) = group.first() else {
        return vec![];
    };
    if group.len() > 1 {
        return multi_select_slots(player, &group);
    }
    // populateOCLTimer: Command_Sell, or Command_SetRallyPoint on an AUTO_RALLYPOINT
    // tech building; another tech building has no button.
    if group.len() == 1 && ocl_timer_context(player, first) {
        let Some(o) = core.object(first) else {
            return vec![];
        };
        let t = &player.templates[o.template];
        let name = if !t.is_kind_of("TECH_BUILDING") {
            "Command_Sell"
        } else if t.is_kind_of("AUTO_RALLYPOINT") {
            "Command_SetRallyPoint"
        } else {
            return vec![];
        };
        return slot_of(player, first, 1, name).into_iter().collect();
    }
    if group.len() == 1 && under_construction(player, first) {
        return vec![Slot {
            slot: 1,
            button: Button {
                name: "Command_CancelConstruction".into(),
                command: "DOZER_CONSTRUCT_CANCEL".into(),
                upgrade: None,
                object: None,
                special_power: None,
                options: vec![],
                sciences: vec![],
                weapon_slot: 0,
                max_shots: 0,
            },
            label: "Cancel Construction".into(),
            hotkey: None,
            availability: Availability::Ready,
            cost: None,
            rider: None,
            clock: None,
        }];
    }
    // ControlBar::switchToContext uses STRUCTURE_INVENTORY for garrisons without
    // a CommandSet. The last two buttons are Stop and Evacuate.
    static INVENTORY_SET: std::sync::LazyLock<Vec<(usize, String)>> =
        std::sync::LazyLock::new(|| {
            (1..=10)
                .map(|i| (i, "Command_StructureExit".to_owned()))
                .chain([(11, "Command_Stop".into()), (12, "Command_Evacuate".into())])
                .collect()
        });
    // CommandSet::getCommandButton applies the scripts' control bar overrides.
    let set = |id: u32| {
        let set = core.command_set_buttons(id);
        if set.is_empty() && core.garrisonable(id) {
            INVENTORY_SET.clone()
        } else {
            set
        }
    };
    let mut slots: Vec<Slot> = vec![];
    // populateCommand: EXIT_CONTAINER slots up to getContainMax, filled with the riders
    // in contain order; the rest show disabled.
    let riders = core.riders(first);
    let capacity = core.contain_max(first).unwrap_or(0).max(0) as usize;
    let mut inventory = 0;
    for (slot, name) in &set(first) {
        if let Some(button) = core
            .command_button(name)
            .filter(|b| b.command == "EXIT_CONTAINER" && group.len() == 1)
        {
            inventory += 1;
            if inventory > capacity {
                continue;
            }
            let rider = riders.get(inventory - 1).copied();
            let label = rider
                .and_then(|r| core.object(r))
                .map_or(String::new(), |o| {
                    let name = &player.templates[o.template].name;
                    player.control_bar.names.get(name).unwrap_or(name).clone()
                });
            slots.push(Slot {
                slot: *slot,
                button: button.clone(),
                label,
                hotkey: None,
                availability: if rider.is_some() {
                    Availability::Ready
                } else {
                    Availability::Restricted
                },
                cost: None,
                rider,
                clock: None,
            });
            continue;
        }
        let Some(entry) = slot_of(player, first, *slot, name) else {
            continue;
        };
        slots.push(entry);
    }
    slots
}
/// The selection in InGameUI's order: `selectDrawable` pushes to the front, so the
/// most recently selected object comes first.
pub fn ui_selection(player: &Playback) -> Vec<u32> {
    let mut group = bar_selection(player);
    group.reverse();
    group
}
/// The multi-select portrait object (`populateMultiSelect`): the first unsold member in
/// InGameUI's order.
pub fn multi_select_portrait(player: &Playback) -> Option<u32> {
    let core = player.world.core();
    ui_selection(player)
        .into_iter()
        .find(|&id| core.object(id).is_some_and(|o| !o.sold()))
}
/// `ControlBar::populateMultiSelect` and `updateContextMultiSelect`. Commands are common
/// per slot: the first unsold member (in InGameUI's order) offers its OK_FOR_MULTI_SELECT
/// buttons and every later one keeps a slot only with the same button there. A member
/// without a CommandSet clears every slot. ATTACK_MOVE is the exception: a member with it
/// fills an empty slot and a member without it keeps it (but a different first button
/// in that slot stays). A slot hides when any member's availability hides it; it is
/// enabled when any member can do it, else it shows the last member's state.
fn multi_select_slots(player: &Playback, group: &[u32]) -> Vec<Slot> {
    const MAX_COMMANDS: usize = 14;
    let core = player.world.core();
    let members: Vec<u32> = group
        .iter()
        .rev()
        .copied()
        .filter(|&id| core.object(id).is_some_and(|o| !o.sold()))
        .collect();
    let attack_move = |name: &Option<String>| {
        name.as_ref()
            .and_then(|n| core.command_button(n))
            .is_some_and(|b| b.command == "ATTACK_MOVE")
    };
    let mut common: [Option<String>; MAX_COMMANDS] = Default::default();
    for (index, &id) in members.iter().enumerate() {
        let set = core.command_set_buttons(id);
        if set.is_empty() {
            common = Default::default();
            continue;
        }
        let at = |slot: usize| {
            set.iter()
                .find(|(s, _)| *s == slot + 1)
                .map(|(_, n)| n.clone())
                .filter(|n| core.command_button(n).is_some())
        };
        for (i, entry) in common.iter_mut().enumerate() {
            let command = at(i);
            if index == 0 {
                *entry = command.filter(|n| {
                    core.command_button(n)
                        .is_some_and(|b| b.has_option("OK_FOR_MULTI_SELECT"))
                });
                continue;
            }
            let attack = attack_move(&command) || attack_move(entry);
            if attack && entry.is_none() {
                *entry = command;
            } else if command != *entry && !attack {
                *entry = None;
            }
        }
    }
    let mut slots = vec![];
    for (i, name) in common.iter().enumerate() {
        let Some(name) = name else { continue };
        let Some(button) = core.command_button(name).cloned() else {
            continue;
        };
        let mut hidden = false;
        let mut last = Availability::Ready;
        let mut any = false;
        // Each member's evaluation draws its clock on the shared button; the last wins.
        let mut clock = None;
        for &id in &members {
            let a = core.command_availability(id, &button);
            if a == Availability::Hidden {
                hidden = true;
                break;
            }
            any |= a == Availability::Ready;
            last = a;
            clock = core.command_clock(id, &button).or(clock);
        }
        if hidden {
            continue;
        }
        let first = members[0];
        let (label, hotkey) = split_label(player.control_bar.labels.get(name).map_or(name, |s| s));
        slots.push(Slot {
            slot: i + 1,
            cost: core
                .object(first)
                .and_then(|o| core.command_cost(o.actor.player, &button)),
            button,
            label,
            hotkey,
            availability: if any { Availability::Ready } else { last },
            rider: None,
            clock,
        });
    }
    slots
}
/// The generals' promotions panel: the local PlayerTemplate's PURCHASE_SCIENCE buttons
/// with their window: set slot N of rank 1, 3 or 8 is `ButtonRank<rank>Number<N-1>`.
pub fn purchase_slots(player: &Playback) -> Vec<(String, Slot)> {
    let (Some(local), Some(template)) = (player.local, &player.local_template) else {
        return vec![];
    };
    let core = player.world.core();
    let Some(sets) = player.control_bar.purchase_sets.get(template) else {
        return vec![];
    };
    let mut out = vec![];
    for (set, slots) in sets.iter().enumerate() {
        for (slot, name) in slots {
            // populatePurchaseScience hides missing and SCRIPT_ONLY buttons (the MOAB's
            // placeholder: the Strategy Center's upgrade grants it).
            let Some(button) = core
                .command_button(name)
                .filter(|b| !b.has_option("SCRIPT_ONLY"))
                .cloned()
            else {
                continue;
            };
            let rank = [1, 3, 8].get(set).copied().unwrap_or(8);
            let window = format!("GeneralsExpPoints.wnd:ButtonRank{rank}Number{}", slot - 1);
            // The button's state follows its first science; it hides without that
            // science's root prerequisites.
            let first = button.sciences.first();
            if first.is_none_or(|s| !core.has_root_prerequisites(local, s)) {
                continue;
            }
            // A script's PLAYER_SCIENCE_AVAILABILITY disables, else hides, the button.
            let (disabled, hidden) = science_gated(core, local, first);
            if hidden {
                continue;
            }
            let availability = match first {
                _ if disabled => Availability::Restricted,
                Some(s) if core.has_science(local, s) => Availability::Done,
                Some(s) if core.can_purchase_science(local, s) => Availability::Ready,
                _ => Availability::Restricted,
            };
            // The tooltip's TOOLTIP:ScienceCost: of the first science it lacks (else
            // its last).
            let shown = button
                .sciences
                .iter()
                .find(|s| !core.has_science(local, s))
                .or(button.sciences.last());
            let cost = shown.map(|s| core.science_cost(s));
            let (label, hotkey) =
                split_label(player.control_bar.labels.get(name).map_or(name, |s| s));
            out.push((
                window,
                Slot {
                    slot: *slot,
                    button,
                    label,
                    hotkey,
                    availability,
                    cost,
                    rider: None,
                    clock: None,
                },
            ));
        }
    }
    out
}
/// One shown special power shortcut (`ControlBar::populateSpecialPowerShortcut`).
#[derive(Debug, Clone)]
pub struct Shortcut {
    /// `<layout>:ButtonCommand<n>` and `ButtonParent<n>`; shown buttons fill 1 upward.
    pub window: String,
    pub parent: String,
    pub slot: Slot,
    /// `findMostReadyShortcutSpecialPowerOfType`: the object that fires it.
    pub source: u32,
    /// The button whose image and text it shows: `copyImagesFrom` the PURCHASE_SCIENCE
    /// button of the last owned science in its `Science` list, else its own.
    pub art: String,
    /// `countReadyShortcutSpecialPowersOfType`, drawn top left when above one.
    pub ready: usize,
    /// `getPercentReady` while recharging (`GadgetButtonDrawInverseClock`).
    pub percent: Option<f32>,
}
/// MAX_SPECIAL_POWER_SHORTCUTS.
const MAX_SHORTCUTS: usize = 11;
/// The local player's special power shortcut bar: `populateSpecialPowerShortcut` keeps
/// the buttons whose upgrade, power source and required science the player has, and
/// `updateSpecialPowerShortcut` shows the bar only while the player owns any
/// ShortcutPower module (`hasAnyShortcutSpecialPower`).
pub fn shortcut_slots(player: &Playback) -> Vec<Shortcut> {
    let (Some(local), Some(template)) = (player.local, &player.local_template) else {
        return vec![];
    };
    let Some(bar) = player.control_bar.shortcut_bars.get(template) else {
        return vec![];
    };
    let core = player.world.core();
    if core.most_ready_shortcut_power(local, None).is_none() {
        return vec![];
    }
    let mut out = vec![];
    for index in 0..bar.count.min(MAX_SHORTCUTS) {
        let Some((_, name)) = bar.slots.iter().find(|(slot, _)| *slot == index + 1) else {
            continue;
        };
        let Some(button) = core.command_button(name).cloned() else {
            continue;
        };
        // Shortcuts that need an upgrade the player lacks are not shown.
        if button.has_option("NEED_UPGRADE")
            && let Some(upgrade) = &button.upgrade
            && !core
                .upgrades_of(local)
                .is_some_and(|u| u.completed.contains(upgrade))
        {
            continue;
        }
        let Some(power) = button.special_power.clone() else {
            continue;
        };
        let Some(source) = core.most_ready_shortcut_power(local, Some(&power)) else {
            continue;
        };
        let mut art = name.clone();
        if button.has_option("NEED_SPECIAL_POWER_SCIENCE") {
            if core.special_power_locked(local, &power) {
                continue;
            }
            let best = button
                .sciences
                .iter()
                .take_while(|s| core.has_science(local, s))
                .last();
            if let Some(science) = best {
                let purchase = player
                    .control_bar
                    .purchase_sets
                    .get(template)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|(_, n)| n)
                    .find(|n| {
                        core.command_button(n).is_some_and(|b| {
                            b.command == "PURCHASE_SCIENCE" && b.sciences.first() == Some(science)
                        })
                    });
                if let Some(purchase) = purchase {
                    art.clone_from(purchase);
                }
            }
        }
        let availability = core.command_availability(source, &button);
        let percent = (availability == Availability::NotReady)
            .then(|| core.special_power_status(source, &power))
            .flatten()
            .map(|(_, fraction)| (fraction * 100.0).floor());
        let (label, hotkey) = split_label(player.control_bar.labels.get(&art).map_or(&art, |s| s));
        let n = out.len() + 1;
        out.push(Shortcut {
            window: format!("{}:ButtonCommand{n}", bar.layout),
            parent: format!("{}:ButtonParent{n}", bar.layout),
            slot: Slot {
                slot: index + 1,
                button,
                label,
                hotkey,
                availability,
                cost: None,
                rider: None,
                clock: None,
            },
            source,
            art,
            ready: core.count_ready_shortcut_powers(local, &power),
            percent,
        });
    }
    out
}
/// GUI_COMMAND_SPECIAL_POWER_FROM_SHORTCUT: SPECIAL_POWER from the most ready source;
/// SPECIAL_POWER_CONSTRUCT_FROM_SHORTCUT places the structure for that source.
pub fn press_shortcut(player: &Playback, shortcut: &Shortcut) -> (Option<Message>, Option<Mode>) {
    if shortcut.slot.availability != Availability::Ready {
        return (None, None);
    }
    let button = &shortcut.slot.button;
    if button.command == "SPECIAL_POWER_CONSTRUCT_FROM_SHORTCUT" {
        let power = button.special_power.clone();
        return (None, placement(player, button, shortcut.source, power));
    }
    special_power_press(button, shortcut.source, true)
}
/// `InGameUI::placeBuildAvailable` for the button's structure, starting at the
/// template's PlacementViewAngle.
fn placement(
    player: &Playback,
    button: &Button,
    builder: u32,
    power: Option<String>,
) -> Option<Mode> {
    let unit = button.object.clone()?;
    Some(Mode::Place {
        angle: player
            .control_bar
            .placement_angles
            .get(&unit)
            .copied()
            .unwrap_or(0.0),
        unit,
        builder,
        anchor: None,
        power,
    })
}
/// `Player::isScienceDisabled`, then `isScienceHidden`, for a button's first science.
fn science_gated(
    core: &rgenerals_sim::objects::World,
    local: u32,
    first: Option<&String>,
) -> (bool, bool) {
    let (Some(rank), Some(s)) = (core.rank_of(local), first) else {
        return (false, false);
    };
    let disabled = rank.disabled.contains(s);
    (disabled, !disabled && rank.hidden.contains(s))
}
/// The science the promotions button buys next.
pub fn purchase_message(player: &Playback, slot: &Slot) -> Option<Message> {
    let local = player.local?;
    let core = player.world.core();
    if science_gated(core, local, slot.button.sciences.first()) != (false, false) {
        return None;
    }
    let science = slot
        .button
        .sciences
        .iter()
        .find(|s| !core.has_science(local, s))?;
    core.can_purchase_science(local, science)
        .then(|| Message::PurchaseScience {
            science: science.clone(),
        })
}
/// The selected producer's queue; pressing a row cancels it.
pub fn queue_rows(player: &Playback) -> Vec<QueueRow> {
    let group = selection(player);
    let [id] = group.as_slice() else {
        return vec![];
    };
    let core = player.world.core();
    let Some(queue) = core.production_report().and_then(|p| p.queues.get(id)) else {
        return vec![];
    };
    queue
        .entries
        .iter()
        .map(|e| match &e.upgrade {
            Some(upgrade) => QueueRow {
                image: player.control_bar.upgrade_images.get(upgrade).cloned(),
                unit: None,
                percent: e.percent,
                cancel: Message::CancelUpgrade {
                    upgrade: upgrade.clone(),
                },
            },
            None => {
                let name = &player.templates[e.template].name;
                QueueRow {
                    image: player.control_bar.template_images.get(name).cloned(),
                    unit: Some(name.clone()),
                    percent: e.percent,
                    cancel: Message::CancelUnitCreate {
                        production_id: e.id,
                    },
                }
            }
        })
        .collect()
}
/// `ControlBar::processCommandUI`: a button press queues its message or arms a mode.
/// The returned mode replaces the current one; a restricted button does nothing.
pub fn press_slot(player: &mut Playback, slot: &Slot) -> (Option<Message>, Option<Mode>) {
    if slot.availability != Availability::Ready {
        return (None, None);
    }
    let group = selection(player);
    let Some(&first) = group.first() else {
        return (None, None);
    };
    let button = &slot.button;
    match button.command.as_str() {
        "DOZER_CONSTRUCT" => (None, placement(player, button, first, None)),
        "SPECIAL_POWER_CONSTRUCT" => (
            None,
            placement(player, button, first, button.special_power.clone()),
        ),
        "UNIT_BUILD" => {
            let id = player
                .world
                .core()
                .production_report()
                .and_then(|p| p.queues.get(&first))
                .map_or(0, |q| q.entries.iter().map(|e| e.id).max().unwrap_or(0))
                + 1;
            (
                button.object.clone().map(|unit| Message::QueueUnitCreate {
                    unit,
                    production_id: id,
                }),
                None,
            )
        }
        "PLAYER_UPGRADE" | "OBJECT_UPGRADE" => (
            button
                .upgrade
                .clone()
                .map(|upgrade| Message::QueueUpgrade { upgrade }),
            None,
        ),
        "SWITCH_WEAPON" => (
            Some(Message::SwitchWeapons {
                slot: button.weapon_slot,
            }),
            None,
        ),
        // A target-less FIRE_WEAPON (the Bomb Truck's Detonate Now) sends MSG_DO_WEAPON
        // with the press.
        "FIRE_WEAPON"
            if !button.has_option("NEED_TARGET_POS")
                && !button.has_option("NEED_TARGET_ENEMY_OBJECT")
                && !button.has_option("NEED_TARGET_NEUTRAL_OBJECT")
                && !button.has_option("NEED_TARGET_ALLY_OBJECT")
                && !button.has_option("USES_MINE_CLEARING_WEAPONSET") =>
        {
            (
                Some(Message::DoWeapon {
                    slot: button.weapon_slot,
                    max_shots: button.max_shots,
                }),
                None,
            )
        }
        // MSG_SET_MINE_CLEARING_DETAIL goes out with the press.
        "FIRE_WEAPON" => (
            button
                .has_option("USES_MINE_CLEARING_WEAPONSET")
                .then_some(Message::SetMineClearingDetail),
            Some(Mode::Weapon {
                button: button.name.clone(),
                slot: button.weapon_slot,
                max_shots: button.max_shots,
                at_object: button.has_option("NEED_TARGET_ENEMY_OBJECT")
                    || button.has_option("NEED_TARGET_NEUTRAL_OBJECT"),
                at_position: button.has_option("NEED_TARGET_POS"),
            }),
        ),
        "EXIT_CONTAINER" => (slot.rider.map(|object| Message::Exit { object }), None),
        "SELL" => (Some(Message::Sell), None),
        "TOGGLE_OVERCHARGE" => (Some(Message::ToggleOvercharge), None),
        "STOP" => (Some(Message::DoStop), None),
        "COMBATDROP" => (None, Some(Mode::CombatDrop)),
        "HIJACK_VEHICLE" | "CONVERT_TO_CARBOMB" | "SABOTAGE_BUILDING" => {
            (None, Some(Mode::Enter(button.command.clone())))
        }
        "EVACUATE" => (Some(Message::Evacuate), None),
        "EXECUTE_RAILED_TRANSPORT" => (Some(Message::ExecuteRailedTransport), None),
        "HACK_INTERNET" => (Some(Message::InternetHack), None),
        "DOZER_CONSTRUCT_CANCEL" => (Some(Message::DozerCancelConstruct), None),
        "ATTACK_MOVE" => (None, Some(Mode::AttackMove)),
        "GUARD" => (None, Some(Mode::Guard(0))),
        "GUARD_WITHOUT_PURSUIT" => (None, Some(Mode::Guard(1))),
        "GUARD_FLYING_UNITS_ONLY" => (None, Some(Mode::Guard(2))),
        "SET_RALLY_POINT" => (None, Some(Mode::Rally(first))),
        "SPECIAL_POWER" => special_power_press(button, first, false),
        _ => (None, None),
    }
}
/// `InGameUI::setRadiusCursor` for the armed mode: the InGameUI decal, its radius and
/// the owner whose color a 0 `Color` takes. GUARD buttons use GUARD_AREA with
/// `getStdGuardRange`; special power buttons their `RadiusCursorType` with the power's
/// `RadiusCursorRadius`; FIRE_WEAPON buttons theirs with the first selected unit's
/// weapon in the button's slot: its PrimaryDamageRadius (ATTACK_DAMAGE_AREA),
/// ScatterRadius plus ScatterTargetScalar (ATTACK_SCATTER_AREA) or ContinueAttackRange
/// (ATTACK_CONTINUE_AREA, CLEARMINES).
pub fn radius_cursor<'a>(
    player: &'a Playback,
    mode: &Mode,
) -> Option<(&'a rgenerals_scenario::templates::RadiusCursor, f32, u32)> {
    let core = player.world.core();
    let bar = &player.control_bar;
    let (kind, radius, source) = match mode {
        Mode::Guard(_) => {
            let first = *selection(player).first()?;
            ("GUARD_AREA", core.std_guard_range(first)?, first)
        }
        Mode::Power {
            button,
            power,
            source,
            ..
        } => (
            bar.radius_cursor_types.get(button)?.as_str(),
            core.special_power_template(power)?.radius,
            *source,
        ),
        Mode::Weapon { button, slot, .. } => {
            let kind = bar.radius_cursor_types.get(button)?.as_str();
            let first = *selection(player).first()?;
            let o = core.object(first)?;
            let weapon = &core.templates()[o.template]
                .weapons(o.weapon_set)?
                .slot(*slot)?
                .weapon;
            let radii = bar.weapon_radii.get(weapon).copied().unwrap_or_default();
            let radius = match kind {
                "ATTACK_DAMAGE_AREA" => radii[0],
                "ATTACK_SCATTER_AREA" => radii[1],
                "ATTACK_CONTINUE_AREA" | "CLEARMINES" => radii[2],
                _ => 0.0,
            };
            (kind, radius, first)
        }
        _ => return None,
    };
    let owner = core.object(source)?.actor.player;
    let cursor = bar.radius_cursors.get(kind)?;
    (radius > 0.0 && (!cursor.owner_only || Some(owner) == player.local))
        .then_some((cursor, radius, owner))
}
/// A SPECIAL_POWER button arms its targeting mode or fires at once from `source`.
fn special_power_press(
    button: &Button,
    source: u32,
    shortcut: bool,
) -> (Option<Message>, Option<Mode>) {
    let Some(power) = button.special_power.clone() else {
        return (None, None);
    };
    let at_object = button.has_option("NEED_TARGET_ENEMY_OBJECT")
        || button.has_option("NEED_TARGET_NEUTRAL_OBJECT")
        || button.has_option("NEED_TARGET_ALLY_OBJECT");
    if at_object || button.has_option("NEED_TARGET_POS") {
        (
            None,
            Some(Mode::Power {
                button: button.name.clone(),
                power,
                source,
                at_object,
                shortcut,
            }),
        )
    } else {
        (
            Some(Message::DoSpecialPower {
                power,
                source: Some(source),
                option: button.option(),
            }),
            None,
        )
    }
}

/// The source scenario with the session's full command list, ending at the tick
/// reached; `rgenerals-cli sim run` replays it to the same checksums, and a replay file holds
/// it.
pub fn session(source: &serde_json::Value, player: &Playback) -> serde_json::Value {
    let core = player.world.core();
    let mut scenario = source.clone();
    scenario["messages"] = serde_json::to_value(core.messages()).unwrap_or_default();
    // Commands queued this frame run on the next tick; the limit must pass them.
    let queued = core.messages().last().map_or(0, |m| m.tick + 1);
    scenario["tick_limit"] = core.tick().max(queued).into();
    // A recorded session has its own outcome; the source's expectations no longer apply.
    if let Some(object) = scenario.as_object_mut() {
        object.remove("expect");
    }
    scenario
}
pub fn write_session(session: &serde_json::Value, output: &Path) -> Result<(), String> {
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(session).map_err(|e| e.to_string())?;
    std::fs::write(output, text + "\n").map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use rgenerals_sim::partition::Shape;
    /// Source-derived SpawnBehavior::computeAggregateStates and InGameUI's
    /// evaluateSoloNexus: selecting one Angry Mob member selects the whole mob and
    /// its nexus, which the control bar then evaluates alone; the nexus's health box
    /// sits 20 above its members' mean position.
    #[test]
    fn stock_angry_mob_selects_together_as_its_nexus() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 100,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{
                "id": 1, "player": 1, "unit": "GLAInfantryAngryMobNexus", "position": [1000.0, 1000.0, 40.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            }],
            "messages": [{"tick": 60, "player": 1, "message":
                {"type": "create_selected_group", "new_group": true, "objects": [3]}}],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        while player.world.tick() < 62 {
            player.single_step();
        }
        let mut selected = super::selection(&player);
        selected.sort();
        assert_eq!(selected, [1, 2, 3, 4, 5, 6]);
        assert_eq!(super::solo_nexus(&player), Some(1));
        assert_eq!(super::bar_selection(&player), [1]);
        let core = player.world.core();
        let mut mean = [0.0f32; 3];
        for id in 2..=6 {
            let p = core.object(id).unwrap().position;
            for i in 0..3 {
                mean[i] += p[i] / 5.0;
            }
        }
        let nexus = core.object(1).unwrap().position;
        let offset = core.health_box_offset(1);
        for i in 0..2 {
            assert!((offset[i] - (mean[i] - nexus[i])).abs() < 1.0, "{offset:?}");
        }
        assert!(
            (offset[2] - (mean[2] - nexus[2]) - 20.0).abs() < 1.0,
            "{offset:?}"
        );
    }
    /// Source-derived populateMultiSelect on stock command sets: the pilot, selected
    /// last, leads InGameUI's list and gives the portrait; only its Stop is common, but
    /// the ranger's ATTACK_MOVE fills the pilot's empty slot 11.
    #[test]
    fn stock_multi_select_keeps_attack_move_from_any_member() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let unit = |id: u32, unit: &str, x: f32| {
            serde_json::json!({
                "id": id, "player": 1, "unit": unit, "position": [x, 1000.0, 40.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 100,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [unit(1, "AmericaInfantryRanger", 1000.0), unit(2, "AmericaInfantryPilot", 1020.0)],
            "messages": [{"tick": 2, "player": 1, "message":
                {"type": "create_selected_group", "new_group": true, "objects": [1, 2]}}],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        while player.world.tick() < 4 {
            player.single_step();
        }
        assert_eq!(super::ui_selection(&player), [2, 1]);
        assert_eq!(super::multi_select_portrait(&player), Some(2));
        let slots: Vec<(usize, String)> = super::command_slots(&player)
            .into_iter()
            .map(|s| (s.slot, s.button.name))
            .collect();
        assert_eq!(
            slots,
            [
                (11, "Command_AttackMove".into()),
                (14, "Command_Stop".into())
            ]
        );
    }

    #[test]
    fn a_ray_enters_the_turned_footprint_box_low_on_its_near_side() {
        // View space (x, height, y): a 40 x 20 box turned 90 degrees spans 20 in x
        // and 40 in y (its near wall at y -20), 30 high.
        let shape = (Shape::Box, 20.0, 10.0, std::f32::consts::FRAC_PI_2);
        let hit = |eye, dir| super::ray_hit(eye, dir, [0.0; 3], shape, [-4.0, 30.0]);
        // Descending toward +y, entering the near wall at its foot.
        let t = hit([0.0, 41.0, -100.0], [0.0, -0.5, 1.0]).unwrap();
        assert!((t - 80.0).abs() < 1e-3, "{t}");
        // Turned, the box is only 10 wide in x: this ray passes beside it.
        assert_eq!(hit([15.0, 10.0, -100.0], [0.0, 0.0, 1.0]), None);
        assert!(hit([5.0, 10.0, -100.0], [0.0, 0.0, 1.0]).is_some());
        let circle = (Shape::Cylinder, 20.0, 20.0, 0.0);
        let t = super::ray_hit(
            [0.0, 10.0, -100.0],
            [0.0, 0.0, 1.0],
            [0.0; 3],
            circle,
            [-4.0, 30.0],
        );
        assert!((t.unwrap() - 80.0).abs() < 1e-3);
    }
    #[test]
    fn labels_lose_the_hotkey_mark() {
        assert_eq!(
            super::split_label("&Build Power Plant"),
            ("Build Power Plant".to_owned(), Some('b'))
        );
        assert_eq!(super::split_label("Stop"), ("Stop".to_owned(), None));
    }
}
