use crate::{playback::Playback, render::Canvas};
const WHITE: [f32; 3] = [0.80, 0.87, 0.92];
const MUTED: [f32; 3] = [0.36, 0.49, 0.58];
const PANEL: [f32; 3] = [0.032, 0.055, 0.075];
const BLUE: [f32; 3] = [0.12, 0.52, 0.85];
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
pub fn draw(player: &Playback, name: &str) -> Canvas {
    let mut c = Canvas::default();
    c.rect(0.0, 0.0, 1200.0, 6.0, BLUE);
    c.text(40.0, 32.0, 4.0, "RSAGE / SCENARIO VIEWER", WHITE);
    c.text(
        40.0,
        76.0,
        2.0,
        &name.chars().take(80).collect::<String>(),
        MUTED,
    );
    c.rect(40.0, 110.0, 1120.0, 40.0, PANEL);
    c.text(
        56.0,
        122.0,
        2.0,
        "LIVE SHARED SIMULATION / DIAGRAM LAYOUT - NO TERRAIN OR UNIT MODELS",
        GOLD,
    );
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
        40.0,
        176.0,
        3.0,
        status,
        if player.passed() { GREEN } else { WHITE },
    );
    c.text(
        520.0,
        180.0,
        2.0,
        &format!(
            "TICK {} / {}",
            player.world.tick(),
            player.scenario.tick_limit
        ),
        WHITE,
    );
    c.text(
        884.0,
        180.0,
        2.0,
        &format!("STATE {:08X}", player.world.checksum()),
        MUTED,
    );
    if player.world.core().is_some() {
        object_panels(&mut c, player);
    } else {
        let states = player.world.attack_states();
        for (index, actor) in player.world.actors().iter().enumerate() {
            let x = if index == 0 { 40.0 } else { 680.0 };
            let color = if index == 0 { BLUE } else { RED };
            c.rect(x, 218.0, 480.0, 280.0, PANEL);
            c.rect(x, 218.0, 480.0, 4.0, color);
            c.text(
                x + 24.0,
                242.0,
                3.0,
                &format!("ACTOR {} / PLAYER {}", actor.id, actor.player),
                color,
            );
            c.text(x + 24.0, 280.0, 2.0, player.world.unit(actor.id), WHITE);
            // Diagram symbol placement is presentation only, including positioned probes.
            let icon = if actor.health > 0.0 { color } else { MUTED };
            c.rect(x + 30.0, 332.0, 28.0, 28.0, icon);
            c.rect(x + 18.0, 366.0, 52.0, 52.0, icon);
            c.rect(x + 18.0, 424.0, 20.0, 28.0, icon);
            c.rect(x + 50.0, 424.0, 20.0, 28.0, icon);
            c.text(
                x + 100.0,
                326.0,
                2.0,
                &format!(
                    "HEALTH {:.0} / {:.0}",
                    actor.health,
                    player.world.max_health(actor.id)
                ),
                WHITE,
            );
            c.rect(x + 100.0, 352.0, 344.0, 16.0, [0.07, 0.11, 0.14]);
            c.rect(
                x + 100.0,
                352.0,
                344.0 * (actor.health / player.world.max_health(actor.id)),
                16.0,
                if actor.health > 0.0 { GREEN } else { RED },
            );
            c.text(
                x + 100.0,
                388.0,
                2.0,
                &format!("SHOTS {} / AMMO {}", actor.shots, actor.ammo),
                WHITE,
            );
            let state = if actor.health == 0.0 {
                "HEALTH ZERO"
            } else if let Some(states) = &states {
                if states[index].aiming {
                    "AIM"
                } else if states[index].firing {
                    "FIRE"
                } else {
                    "IDLE"
                }
            } else {
                "WEAPON PROBE"
            };
            c.text(x + 100.0, 422.0, 2.0, &format!("STATE {}", state), GOLD);
            c.text(
                x + 100.0,
                454.0,
                2.0,
                &format!("READY AT {}", actor.ready_at),
                MUTED,
            );
        }
        for event in player.recent.iter().rev().take(2) {
            if player.world.tick().saturating_sub(event.tick) <= 4 {
                let color = if event.source == player.world.actors()[0].id {
                    BLUE
                } else {
                    RED
                };
                let y = if event.source == player.world.actors()[0].id {
                    350.0
                } else {
                    410.0
                };
                c.rect(536.0, y, 128.0, 4.0, color);
                c.text(568.0, y - 24.0, 2.0, &format!("-{:.0}", event.damage), GOLD);
            }
        }
        c.text(40.0, 528.0, 2.0, "MOST RECENT DAMAGE", MUTED);
        if let Some(event) = player.recent.last() {
            c.text(
                40.0,
                558.0,
                2.0,
                &format!(
                    "FRAME {} / ACTOR {} > {} / DAMAGE {:.0} / HEALTH {:.0}",
                    event.tick, event.source, event.target, event.clipped_damage, event.health
                ),
                WHITE,
            );
        } else {
            c.text(40.0, 558.0, 2.0, "WAITING FOR FIRST SHOT", WHITE);
        }
        c.text(
            40.0,
            606.0,
            2.0,
            &format!(
                "PROGRESS / {:.2} SECONDS SIMULATED",
                player.world.tick() as f32 / 30.0
            ),
            MUTED,
        );
        c.rect(40.0, 634.0, 1120.0, 8.0, PANEL);
        c.rect(
            40.0,
            634.0,
            1120.0 * player.world.tick() as f32 / player.scenario.tick_limit as f32,
            8.0,
            BLUE,
        );
    }
    controls(&mut c, player);
    c.text(
        40.0,
        748.0,
        1.5,
        "SPACE PAUSE / RIGHT STEP / R RESTART / - + SPEED / ESC CLOSE",
        MUTED,
    );
    c.text(
        40.0,
        774.0,
        1.5,
        "SOURCE-DERIVED PROBE / STOCK EXECUTABLE UNVERIFIED / FULL GAMEPLAY PENDING",
        MUTED,
    );
    c
}

fn player_color(player: u32) -> [f32; 3] {
    if player == 1 { BLUE } else { RED }
}
/// Object worlds: one card per unit with its AI state, then the original
/// command list and the "not ported yet" boundaries reached so far.
fn object_panels(c: &mut Canvas, player: &Playback) {
    use crate::presentation::{ai_label, boundary_notes, command_feed, selected};
    let actors: Vec<_> = player
        .world
        .actors()
        .iter()
        .enumerate()
        .filter(|(_, a)| crate::presentation::presented(a))
        .collect();
    let states = player.world.attack_states();
    let columns = actors.len().clamp(1, 4);
    let width = (1120.0 - 16.0 * (columns - 1) as f32) / columns as f32;
    for (column, &(index, actor)) in actors.iter().take(4).enumerate() {
        let x = 40.0 + column as f32 * (width + 16.0);
        let color = player_color(actor.player);
        c.rect(x, 218.0, width, 252.0, PANEL);
        c.rect(x, 218.0, width, 4.0, color);
        c.text(
            x + 16.0,
            236.0,
            2.5,
            &format!("UNIT {} / PLAYER {}", actor.id, actor.player),
            color,
        );
        if selected(player, actor.id) {
            c.rect(x + width - 112.0, 232.0, 96.0, 24.0, GOLD);
            c.text(x + width - 106.0, 238.0, 1.8, "SELECTED", PANEL);
        }
        let name: String = player
            .world
            .unit(actor.id)
            .chars()
            .take(((width - 32.0) / 9.0) as usize)
            .collect();
        c.text(x + 16.0, 270.0, 1.5, &name, WHITE);
        let max = player.world.max_health(actor.id);
        c.text(
            x + 16.0,
            296.0,
            1.8,
            &format!("HEALTH {:.0} / {:.0}", actor.health, max),
            WHITE,
        );
        c.rect(x + 16.0, 318.0, width - 32.0, 12.0, [0.07, 0.11, 0.14]);
        if max > 0.0 {
            c.rect(
                x + 16.0,
                318.0,
                (width - 32.0) * (actor.health / max).clamp(0.0, 1.0),
                12.0,
                if actor.health > 0.0 { GREEN } else { RED },
            );
        }
        c.text(
            x + 16.0,
            342.0,
            1.8,
            &format!("SHOTS {} / AMMO {}", actor.shots, actor.ammo.min(999)),
            MUTED,
        );
        // The AI state machine state, as set by the original command path.
        let (label, note) = ai_label(player, actor.id).unwrap_or(("NO AI".into(), None));
        let badge = if actor.health == 0.0 {
            MUTED
        } else if label.contains("ATTACK") {
            RED
        } else if label.contains("MOVE") {
            GOLD
        } else {
            BLUE
        };
        c.rect(x + 16.0, 372.0, width - 32.0, 34.0, badge);
        c.text(x + 26.0, 381.0, 2.0, &label, PANEL);
        let sub = if actor.health == 0.0 {
            Some(("HEALTH ZERO / DEATH NOT PORTED", MUTED))
        } else if let Some(note) = note {
            Some((note, GOLD))
        } else if let Some(s) = states.as_ref().and_then(|s| s.get(index)) {
            if s.firing {
                Some(("FIRING", WHITE))
            } else if s.aiming {
                Some(("AIMING", WHITE))
            } else {
                None
            }
        } else {
            None
        };
        if let Some((text, color)) = sub {
            c.text(x + 16.0, 420.0, 1.6, text, color);
        }
        // Shot / hit flashes from recent events.
        for e in player.recent.iter().rev().take(4) {
            if player.world.tick().saturating_sub(e.tick) <= 4 {
                if e.source == actor.id {
                    c.text(x + 16.0, 446.0, 1.6, &format!("SHOT > {}", e.target), GOLD);
                } else if e.target == actor.id {
                    c.text(
                        x + width - 120.0,
                        446.0,
                        1.6,
                        &format!("HIT -{:.0}", e.damage),
                        RED,
                    );
                }
            }
        }
    }
    // Command list: original GameMessages, executed in GameLogic::update order.
    c.rect(40.0, 482.0, 680.0, 150.0, PANEL);
    c.text(
        56.0,
        494.0,
        1.8,
        "COMMAND LIST / GAMEMESSAGE > AIGROUP > AI",
        MUTED,
    );
    if let Some((lines, next)) = command_feed(player, 5) {
        for (row, (text, now)) in lines.iter().enumerate() {
            c.text(
                56.0,
                518.0 + row as f32 * 18.0,
                1.6,
                text,
                if *now { GOLD } else { WHITE },
            );
        }
        let next = next.map_or("NO MORE MESSAGES".into(), |n| format!("NEXT {n}"));
        c.text(56.0, 612.0, 1.6, &next, MUTED);
    }
    c.rect(736.0, 482.0, 424.0, 150.0, PANEL);
    c.text(752.0, 494.0, 1.8, "NOT PORTED YET (REACHED)", GOLD);
    let notes = boundary_notes(player, 5);
    if notes.is_empty() {
        c.text(752.0, 518.0, 1.4, "NONE SO FAR", MUTED);
    }
    for (row, note) in notes.iter().enumerate() {
        let note: String = note.chars().take(44).collect();
        c.text(752.0, 518.0 + row as f32 * 18.0, 1.4, &note, WHITE);
    }
    c.rect(40.0, 646.0, 1120.0, 8.0, PANEL);
    c.rect(
        40.0,
        646.0,
        1120.0 * player.world.tick() as f32 / player.scenario.tick_limit as f32,
        8.0,
        BLUE,
    );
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

pub fn draw_combat(player: &Playback, name: &str, animated: bool) -> Canvas {
    let mut c = Canvas::default();
    c.rect(0.0, 0.0, 1200.0, 154.0, PANEL);
    c.text(24.0, 16.0, 3.0, "RSAGE / LIVE RANGER COMBAT PROBE", WHITE);
    c.text(24.0, 48.0, 1.5, name, MUTED);
    c.text(
        24.0,
        72.0,
        1.5,
        if player
            .world
            .core()
            .is_some_and(|w| !w.locomotor_probes().is_empty())
        {
            "LEGS TURN / ACCELERATION / BRAKING / DIAGNOSTIC GOALS / ROUTE SEARCH NOT PORTED"
        } else if player.world.core().is_some_and(|w| w.has_physics()) {
            "AUTHORITATIVE PHYSICS / TERRAIN CONTACT / DIAGNOSTIC FORCES / MOVE ORDERS NOT PORTED"
        } else if player.world.positions().is_some() {
            "FIXED AUTHORITATIVE XY/Z / COMMON DISPLAY HEIGHT OFFSET / NO TERRAIN COLLISION"
        } else {
            "STOCK MAP / ORIGINAL BASE POSE / DISPLAY PLACEMENT ONLY / NO GAMEPLAY POSITIONS"
        },
        GOLD,
    );
    c.text(
        24.0,
        94.0,
        1.5,
        if player.rifle.is_some() && player.world.conditions().is_some() {
            "OBJECT CONDITION INPUTS / PRIMARY LOOP / OUTER AI AND DRAW TRANSITIONS INCOMPLETE"
        } else if player.rifle.is_some() {
            "PER-ACTOR IDLE/FIRE PREVIEW / SHOT-EVENT BINDING / NO ORIGINAL DRAW-STATE MATCHING"
        } else if animated {
            "EXPLICIT IDLE LOOP / GRAY = HEALTH ZERO / GOLD = HIT / NO COMBAT ANIMATION STATES"
        } else {
            "STOCK TEXTURES / GRAY = HEALTH ZERO / GOLD = HIT / MUZZLE = SHOT / STATIC POSE"
        },
        MUTED,
    );
    c.text(
        24.0,
        122.0,
        2.0,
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
        WHITE,
    );
    c.rect(0.0, 558.0, 1200.0, 242.0, PANEL);
    let views = crate::presentation::actors(player);
    let span = 1120.0 / views.len().clamp(1, 4) as f32;
    for (i, actor) in views.iter().take(4).enumerate() {
        let x = 40.0 + i as f32 * span;
        let bar = (span - 40.0).min(500.0);
        c.text(
            x,
            568.0,
            if span < 500.0 { 1.6 } else { 2.0 },
            &format!(
                "ACTOR {} / PLAYER {} / {}",
                actor.id, actor.player, actor.phase
            ),
            crate::presentation::color(actor, i),
        );
        c.text(
            x,
            590.0,
            1.4,
            &format!(
                "HEALTH {:.0} / {:.0} / SHOTS {} / AMMO {}",
                actor.health,
                player.world.max_health(actor.id),
                actor.shots,
                actor.ammo.min(999)
            ),
            WHITE,
        );
        c.rect(x, 608.0, bar, 6.0, MUTED);
        c.rect(
            x,
            608.0,
            bar * (actor.health / player.world.max_health(actor.id)).clamp(0.0, 1.0),
            6.0,
            GREEN,
        );
        if let Some((label, note)) = crate::presentation::ai_label(player, actor.id) {
            let selected = if crate::presentation::selected(player, actor.id) {
                " / SELECTED"
            } else {
                ""
            };
            c.text(x, 622.0, 1.4, &format!("{label}{selected}"), GOLD);
            if let Some(note) = note {
                c.text(x, 636.0, 1.2, note, MUTED);
            } else if let Some(report) = player.world.physics_report()
                && let Some(p) = report.objects.iter().find(|p| p.id == actor.id)
                && let Some(pos) = actor.position
            {
                c.text(
                    x,
                    636.0,
                    1.2,
                    &format!(
                        "XY {:.1} {:.1} / Z {:.1} / V {:.2} {:.2}",
                        pos[0], pos[1], pos[2], p.state.velocity[0], p.state.velocity[1]
                    ),
                    MUTED,
                );
            }
        }
    }
    // Original GameMessages as they execute.
    if let Some((lines, next)) = crate::presentation::command_feed(player, 4) {
        c.text(790.0, 16.0, 1.4, "COMMANDS / FORCE+LOCO = PROBES", MUTED);
        for (row, (text, now)) in lines.iter().enumerate() {
            c.text(
                790.0,
                36.0 + row as f32 * 16.0,
                1.2,
                text,
                if *now { GOLD } else { WHITE },
            );
        }
        if let Some(next) = next {
            c.text(790.0, 104.0, 1.2, &format!("NEXT {next}"), MUTED);
        }
        if let Some(note) = crate::presentation::boundary_notes(player, 1).first() {
            let note: String = note.chars().take(52).collect();
            c.text(790.0, 124.0, 1.2, &note, GOLD);
        }
    }
    if let Some(q) = player
        .world
        .range_queries()
        .as_ref()
        .and_then(|queries| queries.first())
    {
        let r = player
            .world
            .definitions()
            .and_then(|d| d.range.as_ref())
            .expect("range queries need range definitions");
        c.text(
            40.0,
            652.0,
            1.5,
            &format!(
                "EDGE DIST {:.5} / EFFECTIVE RANGE {:.2} / {} / {}",
                q.distance_squared.sqrt(),
                rsage_sim::geometry::effective_range(r.attack_range),
                if q.within_range {
                    "IN RANGE"
                } else {
                    "OUT OF RANGE"
                },
                if player.world.core().is_some_and(|w| w.has_physics()) {
                    "PHYSICS / NO APPROACH AI"
                } else {
                    "NO LOS OR MOVEMENT"
                }
            ),
            GOLD,
        );
    } else if let Some(e) = player.recent.last() {
        c.text(
            40.0,
            652.0,
            1.5,
            &format!(
                "LAST HIT / TICK {} / {} > {} / DAMAGE {:.0} / HEALTH {:.0}",
                e.tick, e.source, e.target, e.clipped_damage, e.health
            ),
            GOLD,
        );
    }
    controls(&mut c, player);
    c.text(
        24.0,
        742.0,
        1.5,
        "SPACE PAUSE / RIGHT STEP / R RESTART / - + SPEED / C CAMERA RESET / ESC EXIT",
        WHITE,
    );
    if player.world.core().is_some() {
        c.text(
            24.0,
            764.0,
            1.2,
            "WASD/RIGHT DRAG PAN / Q E/LEFT DRAG ORBIT / WHEEL ZOOM / CLICK SELECT / RIGHT CLICK MOVE OR ATTACK / X STOP / P SAVE",
            MUTED,
        );
    } else {
        c.text(
            24.0,
            764.0,
            1.5,
            "WASD PAN / Q E OR LEFT DRAG ORBIT / RIGHT DRAG PAN / WHEEL ZOOM",
            MUTED,
        );
    }
    c.text(
        24.0,
        786.0,
        1.2,
        "SOURCE-DERIVED PROBE / STOCK EXECUTABLE UNVERIFIED / HEALTH ZERO IS NOT ORIGINAL DEATH",
        MUTED,
    );
    c
}
