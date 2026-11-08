use crate::input::Mode;
use crate::terrain::Fog;
use crate::{playback::Playback, render::Canvas};
use rsage_sim::command::Availability;
const WHITE: [f32; 3] = [0.80, 0.87, 0.92];
const MUTED: [f32; 3] = [0.36, 0.49, 0.58];
const PANEL: [f32; 3] = [0.032, 0.055, 0.075];
const RED: [f32; 3] = [0.86, 0.28, 0.19];
const GREEN: [f32; 3] = [0.20, 0.75, 0.43];
const GOLD: [f32; 3] = [0.95, 0.65, 0.18];
const BUTTON: [f32; 3] = [0.075, 0.13, 0.18];
const BUTTON_OFF: [f32; 3] = [0.05, 0.065, 0.08];
const BUTTON_DONE: [f32; 3] = [0.09, 0.2, 0.13];
const BUTTON_HOT: [f32; 3] = [0.14, 0.24, 0.32];
/// The bottom panel: minimap, selection, command grid, playback.
const PANEL_TOP: f32 = 640.0;
const TOP_BAR: f32 = 24.0;
const MINIMAP: [f32; 3] = [6.0, 646.0, 148.0];
const GRID: [f32; 2] = [450.0, 660.0];
const CELL: [f32; 2] = [84.0, 50.0];
const GAP: f32 = 2.0;
const QUEUE: [f32; 2] = [160.0, 700.0];
const QUEUE_ROW: f32 = 16.0;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Pause,
    Step,
    Restart,
    Slower,
    Faster,
    /// Command grid slot (1-based, `CommandSet` numbering).
    Slot(usize),
    /// Production queue row.
    Queue(usize),
    /// Minimap click: the world position to look at.
    Look([f32; 2]),
    /// Toggle the generals' promotions panel.
    Generals,
    /// A promotions button, by position in `purchase_slots`.
    Purchase(usize),
    /// Inside the interface, no effect: keeps the click off the world.
    Panel,
}
const BUTTONS: [(f32, f32, f32, Action, &str); 5] = [
    (1056.0, 660.0, 66.0, Action::Pause, "PAUSE"),
    (1126.0, 660.0, 66.0, Action::Step, "STEP"),
    (1056.0, 690.0, 66.0, Action::Slower, "SLOWER"),
    (1126.0, 690.0, 66.0, Action::Faster, "FASTER"),
    (1056.0, 720.0, 136.0, Action::Restart, "RESTART (F5)"),
];
/// Odd slots along the top row, even along the bottom, as the original grid.
fn slot_rect(slot: usize) -> [f32; 4] {
    let (col, row) = ((slot - 1) / 2, (slot - 1) % 2);
    [
        GRID[0] + col as f32 * (CELL[0] + GAP),
        GRID[1] + row as f32 * (CELL[1] + GAP),
        CELL[0],
        CELL[1],
    ]
}
fn inside([x, y]: [f32; 2], [rx, ry, w, h]: [f32; 4]) -> bool {
    x >= rx && x <= rx + w && y >= ry && y <= ry + h
}
fn queue_rect(row: usize) -> [f32; 4] {
    [
        QUEUE[0],
        QUEUE[1] + row as f32 * QUEUE_ROW,
        280.0,
        QUEUE_ROW - 2.0,
    ]
}
const GENERALS_BUTTON: [f32; 4] = [530.0, 3.0, 120.0, 18.0];
const GENERALS: [f32; 2] = [300.0, 396.0];
const GENERALS_CELL: [f32; 2] = [84.0, 42.0];
fn purchase_rect(cell: [usize; 2]) -> [f32; 4] {
    [
        GENERALS[0] + cell[0] as f32 * (GENERALS_CELL[0] + GAP),
        GENERALS[1] + cell[1] as f32 * (GENERALS_CELL[1] + GAP),
        GENERALS_CELL[0],
        GENERALS_CELL[1],
    ]
}
pub fn hit_test(player: &Playback, fog: &Fog, generals: bool, cursor: [f32; 2]) -> Option<Action> {
    if inside(cursor, GENERALS_BUTTON) && player.local_template.is_some() {
        return Some(Action::Generals);
    }
    if cursor[1] < TOP_BAR {
        return Some(Action::Panel);
    }
    if generals {
        for (index, (cell, _)) in crate::input::purchase_slots(player).iter().enumerate() {
            if inside(cursor, purchase_rect(*cell)) {
                return Some(Action::Purchase(index));
            }
        }
    }
    if cursor[1] < PANEL_TOP {
        return None;
    }
    for (x, y, w, action, _) in BUTTONS {
        if inside(cursor, [x, y, w, 26.0]) {
            return Some(action);
        }
    }
    for slot in crate::input::command_slots(player) {
        if inside(cursor, slot_rect(slot.slot)) {
            return Some(Action::Slot(slot.slot));
        }
    }
    for row in 0..crate::input::queue_rows(player).len() {
        if inside(cursor, queue_rect(row)) {
            return Some(Action::Queue(row));
        }
    }
    let [mx, my, size] = MINIMAP;
    if inside(cursor, [mx, my, size, size]) && fog.inv > 0.0 {
        let u = (cursor[0] - mx) / size;
        let v = 1.0 - (cursor[1] - my) / size;
        return Some(Action::Look([
            fog.lo[0] + u * fog.counts[0] as f32 / fog.inv,
            fog.lo[1] + v * fog.counts[1] as f32 / fog.inv,
        ]));
    }
    Some(Action::Panel)
}
/// What the interface draws besides the world state.
pub struct Hud<'a> {
    pub player: &'a Playback,
    pub view: Option<&'a crate::terrain::View>,
    pub mode: &'a Mode,
    pub cursor: [f32; 2],
    /// Box-select drag start.
    pub drag: Option<[f32; 2]>,
    /// The promotions panel is open.
    pub generals: bool,
}
impl<'a> Hud<'a> {
    #[cfg(test)]
    pub fn idle(player: &'a Playback) -> Self {
        Self {
            player,
            view: None,
            mode: &Mode::Normal,
            cursor: [0.0; 2],
            drag: None,
            generals: false,
        }
    }
}
/// The one viewer HUD: the command bar over the rendered world.
pub fn draw(hud: &Hud, name: &str) -> Canvas {
    let player = hud.player;
    let mut c = Canvas::default();
    if let Some(view) = hud.view {
        world_markers(&mut c, hud, view);
    }
    top_bar(&mut c, player, name);
    if let Some(report) = player.world.core().victory_report() {
        let mut line: Vec<String> = report
            .defeated
            .iter()
            .map(|(p, t)| format!("PLAYER {p} DEFEATED T{t}"))
            .collect();
        if !report.winners.is_empty() {
            line.push(format!(
                "WINNER {}",
                report
                    .winners
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(" ")
            ));
        }
        c.text(24.0, 610.0, 2.0, &line.join(" / "), RED);
    }
    if let Some(note) = crate::presentation::boundary_notes(player, 1).first() {
        let note: String = format!("NOT PORTED: {note}").chars().take(140).collect();
        c.text(160.0, 626.0, 1.0, &note, MUTED);
    }
    c.rect(0.0, PANEL_TOP, 1200.0, 160.0, PANEL);
    // The original faction panel art sits behind the existing input regions.
    // Keep those regions stable while replacing flat command buttons with stock art.
    if let Some(view) = hud.view {
        let faction = player.local_template.as_deref().unwrap_or("");
        let name = if faction.contains("China") {
            "InGameUIChinaBase"
        } else if faction.contains("GLA") {
            "InGameUIGLABase"
        } else {
            "InGameUIAmericaBase"
        };
        if let Some(&uv) = view.art.regions.get(name) {
            c.image([0.0, PANEL_TOP, 1200.0, 160.0], uv, [1.0; 3]);
            // Dark inset keeps selection and playback text legible over the frame.
            c.rect(158.0, 646.0, 286.0, 148.0, PANEL);
            c.rect(1052.0, 646.0, 146.0, 148.0, PANEL);
        }
    }
    if let Some(view) = hud.view {
        minimap(&mut c, player, view);
    }
    selection_panel(&mut c, hud);
    command_grid(&mut c, hud);
    controls(&mut c, hud);
    if hud.generals {
        generals_panel(&mut c, hud);
    }
    c
}
/// The generals' promotions: rank, points and the purchasable sciences.
fn generals_panel(c: &mut Canvas, hud: &Hud) {
    let player = hud.player;
    let rank = player
        .local
        .and_then(|local| player.world.core().rank_of(local));
    c.rect(GENERALS[0] - 8.0, GENERALS[1] - 30.0, 620.0, 250.0, PANEL);
    if let Some(rank) = rank {
        let next = if rank.level_up == i32::MAX {
            "TOP RANK".to_owned()
        } else {
            format!("{} / {} XP", rank.skill_points, rank.level_up)
        };
        c.text(
            GENERALS[0],
            GENERALS[1] - 22.0,
            1.4,
            &format!(
                "GENERAL RANK {} / {} POINTS TO SPEND / {next}",
                rank.level, rank.purchase_points
            ),
            GOLD,
        );
    }
    for (cell, slot) in crate::input::purchase_slots(player) {
        let rect = purchase_rect(cell);
        let [x, y, w, h] = rect;
        let (back, text) = match slot.availability {
            Availability::Ready => (
                if inside(hud.cursor, rect) {
                    BUTTON_HOT
                } else {
                    BUTTON
                },
                WHITE,
            ),
            Availability::Done => (BUTTON_DONE, GREEN),
            _ => (BUTTON_OFF, MUTED),
        };
        c.rect(x, y, w, h, back);
        let image = hud.view.and_then(|view| {
            let name = hud
                .player
                .control_bar
                .button_images
                .get(&slot.button.name)?;
            view.art.regions.get(name).copied()
        });
        if let Some(uv) = image {
            let tint = match slot.availability {
                Availability::Ready if inside(hud.cursor, rect) => [1.2; 3],
                Availability::Ready => [1.0; 3],
                Availability::Done => [0.55, 0.8, 0.55],
                _ => [0.3; 3],
            };
            c.image([x + 2.0, y + 2.0, w - 4.0, h - 4.0], uv, tint);
        } else {
            for (line, words) in wrap(&slot.label, 13).iter().take(3).enumerate() {
                c.text(x + 3.0, y + 4.0 + line as f32 * 9.0, 1.0, words, text);
            }
        }
        if inside(hud.cursor, rect) {
            c.text(GENERALS[0], GENERALS[1] + 202.0, 1.1, &slot.label, WHITE);
        }
    }
}
fn top_bar(c: &mut Canvas, player: &Playback, name: &str) {
    c.rect(0.0, 0.0, 1200.0, TOP_BAR, PANEL);
    let seconds = player.world.tick() / 30;
    let status = if player.finished() {
        if player.passed() {
            "COMPLETE / PASS"
        } else {
            "COMPLETE / FAIL"
        }
    } else if player.paused {
        "PAUSED"
    } else {
        "RUNNING"
    };
    c.text(
        10.0,
        8.0,
        1.2,
        &format!("{:02}:{:02} / {status}", seconds / 60, seconds % 60),
        GOLD,
    );
    if let (Some(report), Some(local)) = (player.world.core().construction_report(), player.local)
        && let Some(p) = report.players.get(&local)
    {
        c.text(240.0, 6.0, 1.5, &format!("${}", p.money), GOLD);
        let color = if p.production < p.consumption {
            RED
        } else {
            GREEN
        };
        c.text(
            360.0,
            6.0,
            1.5,
            &format!("POWER {} / {}", p.consumption, p.production),
            color,
        );
    }
    if player.local_template.is_some() {
        let rank = player
            .local
            .and_then(|local| player.world.core().rank_of(local));
        let [x, y, w, h] = GENERALS_BUTTON;
        c.rect(x, y, w, h, BUTTON);
        let label = rank.map_or("GENERAL".to_owned(), |r| {
            format!("GENERAL R{} ({})", r.level, r.purchase_points)
        });
        c.text(x + 4.0, y + 6.0, 1.0, &label, GOLD);
    }
    let name: String = name.chars().take(60).collect();
    c.text(660.0, 8.0, 1.2, &name, MUTED);
}
/// Health bars over the selection, the build rectangle and the drag box.
fn world_markers(c: &mut Canvas, hud: &Hud, view: &crate::terrain::View) {
    let player = hud.player;
    let core = player.world.core();
    for id in crate::input::selection(player) {
        let Some(o) = core.object(id) else { continue };
        let height = core.object_height(id).unwrap_or(0.0).max(16.0);
        let top = [o.position[0], o.position[2] + height, o.position[1]];
        let Some([x, y]) = view.camera.project(top) else {
            continue;
        };
        if y < TOP_BAR || y > PANEL_TOP {
            continue;
        }
        let ratio = (o.actor.health / player.world.max_health(id)).clamp(0.0, 1.0);
        c.rect(x - 16.0, y - 6.0, 32.0, 4.0, [0.05, 0.05, 0.05]);
        let color = if ratio > 0.5 {
            GREEN
        } else if ratio > 0.25 {
            GOLD
        } else {
            RED
        };
        c.rect(x - 16.0, y - 6.0, 32.0 * ratio, 4.0, color);
    }
    // Warehouses include piles and docks; centers are delivery points, not stockpiles.
    // Read only visible live objects so fog cannot disclose off-screen harvesting.
    for o in core.objects() {
        let Some(cash) = crate::presentation::supply_cash(player, view, o.actor.id) else {
            continue;
        };
        let height = core.object_height(o.actor.id).unwrap_or(0.0).max(16.0);
        let Some([x, y]) =
            view.camera
                .project([o.position[0], o.position[2] + height + 8.0, o.position[1]])
        else {
            continue;
        };
        if !(TOP_BAR + 14.0..PANEL_TOP).contains(&y) || !(0.0..1200.0).contains(&x) {
            continue;
        }
        let label = format!("${cash}");
        let w = label.len() as f32 * 7.2;
        c.rect(x - w / 2.0 - 3.0, y - 3.0, w + 6.0, 14.0, PANEL);
        c.text(x - w / 2.0, y, 1.2, &label, GOLD);
    }
    shot_lines(c, player, view);
    for at in player.world.core().beams() {
        let (top, bottom) = (
            view.camera.project([at[0], at[2] + 400.0, at[1]]),
            view.camera.project([at[0], at[2], at[1]]),
        );
        if let (Some(top), Some(bottom)) = (top, bottom) {
            let steps = 40;
            for i in 0..steps {
                let f = i as f32 / steps as f32;
                c.rect(
                    top[0] + (bottom[0] - top[0]) * f - 3.0,
                    top[1] + (bottom[1] - top[1]) * f,
                    6.0,
                    (bottom[1] - top[1]).abs() / steps as f32 + 1.0,
                    [0.8, 0.9, 1.0],
                );
            }
        }
    }
    if let Some(start) = hud.drag {
        let [x0, y0] = start;
        let [x1, y1] = hud.cursor;
        let (x, y, w, h) = (x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs());
        c.rect(x, y, w, 1.5, GREEN);
        c.rect(x, y + h, w, 1.5, GREEN);
        c.rect(x, y, 1.5, h, GREEN);
        c.rect(x + w, y, 1.5, h, GREEN);
    }
    let hint = match hud.mode {
        Mode::Normal => None,
        Mode::Place { unit, .. } => Some(format!(
            "PLACE {}: CLICK TO BUILD, DRAG TO ROTATE, RIGHT CLICK CANCELS",
            player.control_bar.names.get(unit).unwrap_or(unit)
        )),
        Mode::AttackMove => Some("ATTACK MOVE: CLICK THE GROUND".to_owned()),
        Mode::Guard(_) => Some("GUARD: CLICK THE GROUND".to_owned()),
        Mode::Rally(_) => Some("RALLY POINT: CLICK THE GROUND".to_owned()),
        Mode::Power { .. } => {
            Some("SPECIAL POWER: CLICK THE TARGET, RIGHT CLICK CANCELS".to_owned())
        }
    };
    if let Some(hint) = hint {
        c.text(24.0, 610.0, 1.5, &hint, GOLD);
    }
}
/// A dotted line along each recent shot, in the shooter's side color. No original
/// weapon FX is ported; this only makes fights readable.
fn shot_lines(c: &mut Canvas, player: &Playback, view: &crate::terrain::View) {
    let core = player.world.core();
    let tick = player.world.tick();
    for e in &player.recent {
        if tick.saturating_sub(e.tick) > 3 {
            continue;
        }
        let (Some(a), Some(b)) = (core.object(e.source), core.object(e.target)) else {
            continue;
        };
        if !crate::presentation::visible(player, view, a)
            && !crate::presentation::visible(player, view, b)
        {
            continue;
        }
        let at = |o: &rsage_sim::objects::Object| {
            view.camera
                .project([o.position[0], o.position[2] + 6.0, o.position[1]])
        };
        let (Some(from), Some(to)) = (at(a), at(b)) else {
            continue;
        };
        let color = if Some(a.actor.player) == player.local {
            [0.6, 0.9, 1.0]
        } else {
            [1.0, 0.7, 0.3]
        };
        let length = (to[0] - from[0]).hypot(to[1] - from[1]);
        let dots = ((length / 6.0) as usize).clamp(1, 120);
        for i in 0..=dots {
            let f = i as f32 / dots as f32;
            c.rect(
                from[0] + (to[0] - from[0]) * f - 0.75,
                from[1] + (to[1] - from[1]) * f - 0.75,
                1.5,
                1.5,
                color,
            );
        }
        c.rect(to[0] - 3.0, to[1] - 3.0, 6.0, 6.0, [1.0, 0.85, 0.3]);
    }
}
fn minimap(c: &mut Canvas, player: &Playback, view: &crate::terrain::View) {
    let [mx, my, size] = MINIMAP;
    c.rect(mx - 2.0, my - 2.0, size + 4.0, size + 4.0, MUTED);
    let fog = &view.fog;
    // Player::hasRadar: without a radar the minimap stays dark.
    let radar = player
        .local
        .is_none_or(|p| player.world.core().has_radar(p));
    if fog.inv <= 0.0 || !radar {
        c.rect(mx, my, size, size, [0.05, 0.08, 0.05]);
        return;
    }
    let (cw, ch) = (size / fog.counts[0] as f32, size / fog.counts[1] as f32);
    for y in 0..fog.counts[1] {
        for x in 0..fog.counts[0] {
            let v = f32::from(fog.pixels[(y * fog.counts[0] + x) as usize]) / 255.0;
            c.rect(
                mx + x as f32 * cw,
                my + size - (y + 1) as f32 * ch,
                cw + 0.5,
                ch + 0.5,
                [0.22 * v, 0.27 * v, 0.14 * v],
            );
        }
    }
    let to_map = |p: [f32; 2]| {
        [
            mx + (p[0] - fog.lo[0]) * fog.inv * cw,
            my + size - (p[1] - fog.lo[1]) * fog.inv * ch,
        ]
    };
    let core = player.world.core();
    for o in core.objects() {
        let neutral = o.actor.player >= rsage_sim::objects::MAP_PLAYER_BASE;
        if neutral && !player.templates[o.template].is_kind_of("STRUCTURE")
            || core.contained_by(o.actor.id).is_some()
            || o.actor.health <= 0.0
            || !crate::presentation::visible(player, view, o)
        {
            continue;
        }
        let color = if Some(o.actor.player) == player.local {
            [0.3, 0.7, 1.0]
        } else if neutral {
            [0.7, 0.7, 0.7]
        } else {
            [1.0, 0.25, 0.2]
        };
        let [x, y] = to_map([o.position[0], o.position[1]]);
        c.rect(x - 1.0, y - 1.0, 2.5, 2.5, color);
    }
    // Where the camera looks.
    let [x, y] = to_map([view.camera.look_at()[0], view.camera.look_at()[1]]);
    c.rect(x - 3.0, y - 0.5, 6.0, 1.0, WHITE);
    c.rect(x - 0.5, y - 3.0, 1.0, 6.0, WHITE);
}
fn selection_panel(c: &mut Canvas, hud: &Hud) {
    let player = hud.player;
    let core = player.world.core();
    let selected = crate::input::selection(player);
    let (x, mut y) = (160.0, 648.0);
    let shown = &selected;
    if selected.len() > 3 {
        c.text(
            x,
            y,
            1.5,
            &format!("{} UNITS SELECTED", selected.len()),
            WHITE,
        );
        return;
    }
    for &id in shown.iter().take(3) {
        let Some(o) = core.object(id) else { continue };
        let template = &player.templates[o.template].name;
        let title = player.control_bar.names.get(template).unwrap_or(template);
        let title: String = format!("{title} #{id}").chars().take(44).collect();
        c.text(x, y, 1.1, &title, WHITE);
        let ratio = (o.actor.health / player.world.max_health(id)).clamp(0.0, 1.0);
        c.rect(x, y + 11.0, 200.0, 4.0, MUTED);
        c.rect(x, y + 11.0, 200.0 * ratio, 4.0, GREEN);
        c.text(
            x + 206.0,
            y + 10.0,
            1.0,
            &format!("{:.0}/{:.0}", o.actor.health, player.world.max_health(id)),
            WHITE,
        );
        let mut status = String::new();
        if let Some(site) = core.construction_report().and_then(|r| r.sites.get(&id))
            && site.under_construction
        {
            status = format!("CONSTRUCTION {:.1}%", site.percent);
        } else if let Some(cash) = core.warehouse_cash(id) {
            status = format!("SUPPLIES ${cash}");
        } else if let Some((label, _)) = crate::presentation::ai_label(player, id) {
            status = label;
            if let Some(boxes) = core.truck_boxes(id) {
                status += &format!(" / BOXES {boxes}");
            }
        }
        let status: String = status.chars().take(44).collect();
        c.text(x, y + 18.0, 1.0, &status, GOLD);
        y += 30.0;
    }
    for (row, entry) in crate::input::queue_rows(player).iter().take(5).enumerate() {
        let [rx, ry, w, h] = queue_rect(row);
        c.rect(rx, ry, w, h, BUTTON);
        c.rect(rx, ry, w * entry.percent / 100.0, h, BUTTON_DONE);
        let label: String = entry.label.chars().take(38).collect();
        c.text(rx + 4.0, ry + 3.0, 1.1, &label, WHITE);
    }
}
fn command_grid(c: &mut Canvas, hud: &Hud) {
    let slots = crate::input::command_slots(hud.player);
    let cursor = hud.cursor;
    let mut tooltip = None;
    for slot in &slots {
        let rect = slot_rect(slot.slot);
        let [x, y, w, h] = rect;
        let hot = inside(cursor, rect);
        let (back, text) = match slot.availability {
            Availability::Ready => (if hot { BUTTON_HOT } else { BUTTON }, WHITE),
            Availability::Done => (BUTTON_DONE, GREEN),
            _ => (BUTTON_OFF, MUTED),
        };
        c.rect(x, y, w, h, back);
        let image = hud.view.and_then(|view| {
            let name = hud
                .player
                .control_bar
                .button_images
                .get(&slot.button.name)?;
            view.art.regions.get(name).copied()
        });
        if let Some(uv) = image {
            let tint = match slot.availability {
                Availability::Ready if inside(hud.cursor, rect) => [1.2; 3],
                Availability::Ready => [1.0; 3],
                Availability::Done => [0.55, 0.8, 0.55],
                _ => [0.3; 3],
            };
            c.image([x + 2.0, y + 2.0, w - 4.0, h - 4.0], uv, tint);
            c.rect(x + 2.0, y + h - 13.0, w - 4.0, 11.0, PANEL);
        } else {
            for (line, words) in wrap(&slot.label, 13).iter().take(3).enumerate() {
                c.text(x + 3.0, y + 4.0 + line as f32 * 9.0, 1.0, words, text);
            }
        }
        if let Some(cost) = slot.cost.filter(|&cost| cost > 0) {
            c.text(x + 3.0, y + h - 10.0, 1.0, &format!("${cost}"), GOLD);
        }
        if let Some(key) = slot.hotkey {
            c.text(x + w - 9.0, y + h - 10.0, 1.0, &key.to_string(), GREEN);
        }
        if hot {
            tooltip = Some(slot);
        }
    }
    if let Some(slot) = tooltip {
        let text = match slot.availability {
            Availability::Ready => slot.label.clone(),
            Availability::NotReady => format!("{} (RECHARGING)", slot.label),
            Availability::Done => format!("{} (DONE OR IN PROGRESS)", slot.label),
            _ => format!("{} (UNAVAILABLE)", slot.label),
        };
        c.text(GRID[0], 646.0, 1.2, &text, WHITE);
    }
}
/// Greedy word wrap for the 6-pixel-per-character font.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = vec![];
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.len() + 1 + word.len() <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.chars().take(width).collect()),
        }
    }
    lines
}
fn controls(c: &mut Canvas, hud: &Hud) {
    let player = hud.player;
    for (x, y, width, action, label) in BUTTONS {
        let hot = inside(hud.cursor, [x, y, width, 26.0]);
        c.rect(x, y, width, 26.0, if hot { BUTTON_HOT } else { BUTTON });
        let label = match action {
            Action::Pause if player.paused => "PLAY",
            _ => label,
        };
        c.text(x + 6.0, y + 9.0, 1.1, label, WHITE);
    }
    c.text(
        1056.0,
        648.0,
        1.2,
        &format!("SPEED {}", player.speed_label()),
        GOLD,
    );
    for (row, line) in [
        "LEFT SELECT/DRAG BOX",
        "RIGHT COMMAND/DRAG PAN",
        "MIDDLE DRAG/Q E ORBIT",
        "WASD ARROWS WHEEL",
    ]
    .iter()
    .enumerate()
    {
        c.text(1056.0, 752.0 + 10.0 * row as f32, 0.95, line, MUTED);
    }
    c.text(
        160.0,
        786.0,
        1.0,
        "CTRL+0-9 GROUP / 0-9 RECALL / C HOME / F FOG / G GRID / X STOP / DEL SELL / P SAVE / SPACE PAUSE / ESC CANCEL OR EXIT",
        MUTED,
    );
}
