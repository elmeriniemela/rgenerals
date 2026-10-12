use crate::{playback::Playback, render::Canvas};
const WHITE: [f32; 3] = [0.80, 0.87, 0.92];
const MUTED: [f32; 3] = [0.36, 0.49, 0.58];
const PANEL: [f32; 3] = [0.032, 0.055, 0.075];
const RED: [f32; 3] = [0.86, 0.28, 0.19];
const GREEN: [f32; 3] = [0.20, 0.75, 0.43];
const GOLD: [f32; 3] = [0.95, 0.65, 0.18];
#[derive(Clone, Copy)]
pub enum Action {
    Pause,
    Step,
    Restart,
    Slower,
    Faster,
}
const BUTTONS: [(f32, f32, Action); 5] = [
    (40.0, 180.0, Action::Pause),
    (236.0, 180.0, Action::Step),
    (432.0, 180.0, Action::Restart),
    (880.0, 128.0, Action::Slower),
    (1024.0, 136.0, Action::Faster),
];
pub fn hit_test([x, y]: [f32; 2]) -> Option<Action> {
    BUTTONS
        .iter()
        .find(|(left, width, _)| x >= *left && x <= left + width && (674.0..=722.0).contains(&y))
        .map(|(_, _, action)| *action)
}
/// The one viewer HUD: scenario review text and expectations over the rendered world.
pub fn draw(player: &Playback, name: &str) -> Canvas {
    let mut c = Canvas::default();
    let top = 64.0 + 16.0 * player.checker.outcomes.len().min(6) as f32;
    c.rect(0.0, 0.0, 1200.0, top + 8.0, PANEL);
    c.text(24.0, 12.0, 2.0, name, WHITE);
    c.text(
        24.0,
        34.0,
        1.5,
        &format!(
            "TICK {} / {} / STATE {:08X} / {}",
            player.world.tick(),
            player.scenario.tick_limit,
            player.world.checksum(),
            if player.finished() {
                if player.passed() {
                    "COMPLETE / PASS"
                } else {
                    "COMPLETE / FAIL"
                }
            } else if player.paused {
                "PAUSED"
            } else {
                "RUNNING"
            }
        ),
        GOLD,
    );
    let review: String = player.review.chars().take(125).collect();
    c.text(24.0, 52.0, 1.3, &review, MUTED);
    // Expectations nearest the current tick first: due or failed, then upcoming.
    let tick = player.world.tick();
    let mut shown: Vec<_> = player.checker.outcomes.iter().collect();
    shown.sort_by_key(|o| (o.passed == Some(true), o.expectation.tick.abs_diff(tick)));
    shown.truncate(6);
    shown.sort_by_key(|o| o.expectation.tick);
    for (row, o) in shown.iter().enumerate() {
        let (label, color) = match o.passed {
            Some(true) => ("PASS", GREEN),
            Some(false) => ("FAIL", RED),
            None => ("    ", MUTED),
        };
        let e = &o.expectation;
        let line: String = format!("{label} T{} #{} {}", e.tick, e.object, e.see)
            .chars()
            .take(120)
            .collect();
        c.text(24.0, 72.0 + 16.0 * row as f32, 1.3, &line, color);
    }
    if let Some(report) = player.world.core().and_then(|c| c.construction_report())
        && let Some((&id, p)) = report.players.iter().next()
    {
        c.text(
            24.0,
            554.0,
            1.3,
            &format!(
                "PLAYER {id} / ${} / POWER {} - {}",
                p.money, p.production, p.consumption
            ),
            GOLD,
        );
    }
    if let Some(report) = player.world.core().and_then(|c| c.victory_report()) {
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
        c.text(24.0, 572.0, 1.3, &line.join(" / "), RED);
    }
    c.rect(0.0, 600.0, 1200.0, 200.0, PANEL);
    let views = crate::presentation::actors(player);
    let span = 1120.0 / views.len().clamp(1, 4) as f32;
    for (i, actor) in views.iter().take(4).enumerate() {
        let x = 40.0 + i as f32 * span;
        let bar = (span - 40.0).min(500.0);
        c.text(
            x,
            610.0,
            1.5,
            &format!("UNIT {} / PLAYER {}", actor.id, actor.player),
            crate::presentation::color(actor, i),
        );
        c.text(
            x,
            628.0,
            1.3,
            &format!(
                "HEALTH {:.0} / {:.0} / SHOTS {}",
                actor.health,
                player.world.max_health(actor.id),
                actor.shots
            ),
            WHITE,
        );
        c.rect(x, 644.0, bar, 5.0, MUTED);
        c.rect(
            x,
            644.0,
            bar * (actor.health / player.world.max_health(actor.id)).clamp(0.0, 1.0),
            5.0,
            GREEN,
        );
        if let Some(site) = player
            .world
            .core()
            .and_then(|c| c.construction_report())
            .and_then(|r| r.sites.get(&actor.id))
        {
            c.text(
                x,
                656.0,
                1.3,
                &if site.under_construction {
                    format!("CONSTRUCTION {:.1}%", site.percent)
                } else {
                    "CONSTRUCTION COMPLETE".into()
                },
                GOLD,
            );
        }
        if let Some((label, _)) = crate::presentation::ai_label(player, actor.id) {
            let selected = if crate::presentation::selected(player, actor.id) {
                " / SELECTED"
            } else {
                ""
            };
            let carrying = player
                .world
                .core()
                .and_then(|core| core.truck_boxes(actor.id))
                .map_or(String::new(), |b| format!(" / BOXES {b}"));
            c.text(x, 656.0, 1.3, &format!("{label}{selected}{carrying}"), GOLD);
        }
    }
    controls(&mut c, player);
    if let Some(note) = crate::presentation::boundary_notes(player, 1).first() {
        let note: String = format!("NOT PORTED: {note}").chars().take(125).collect();
        c.text(24.0, 734.0, 1.3, &note, GOLD);
    }
    c.text(
        24.0,
        754.0,
        1.3,
        "SPACE PAUSE / RIGHT STEP / R RESTART / - + SPEED / C CAMERA / G PATHFIND GRID / ESC EXIT",
        WHITE,
    );
    c.text(
        24.0,
        772.0,
        1.2,
        "WASD/RIGHT DRAG PAN / Q E/LEFT DRAG ORBIT / WHEEL ZOOM / CLICK SELECT / SHIFT ADD / RIGHT CLICK MOVE OR ATTACK / X STOP / P SAVE",
        MUTED,
    );
    c
}

fn controls(c: &mut Canvas, player: &Playback) {
    for (x, width, action) in BUTTONS {
        c.rect(x, 674.0, width, 48.0, [0.065, 0.11, 0.15]);
        let label = match action {
            Action::Pause => {
                if player.paused {
                    "PLAY"
                } else {
                    "PAUSE"
                }
            }
            Action::Step => "STEP",
            Action::Restart => "RESTART",
            Action::Slower => "SLOWER",
            Action::Faster => "FASTER",
        };
        c.text(x + 14.0, 690.0, 2.0, label, WHITE);
    }
    c.text(
        670.0,
        690.0,
        2.0,
        &format!("SPEED {}", player.speed_label()),
        GOLD,
    );
}
