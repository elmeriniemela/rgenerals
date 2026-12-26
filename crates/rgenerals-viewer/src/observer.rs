//! The observer command bar (`ControlBarObserver.cpp`): an inactive local player's
//! list of the game's players and the info window of the one it looks at, whose
//! money, power and local sounds the interface then follows. See
//! docs/VIEWER.md#stock-interface.
use crate::playback::Playback;

/// ControlBar.wnd's MAX_BUTTONS player rows.
pub const ROWS: usize = 8;

/// `ControlBar::m_observerLookAtPlayer` and the info window's last counts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Observer {
    /// The player a ButtonPlayer click chose; None shows the list.
    pub look: Option<u32>,
    /// `populateObserverInfoWindow`: units, buildings, units killed and units lost.
    pub counts: [i32; 4],
    /// A replay with UseCameraInReplays (on unless Options.ini says otherwise): the
    /// looked-at player's recorded camera and selection drive the view.
    pub follow: bool,
    /// MoneyDisplay's last amount: `InGameUI::update` leaves the text alone while the
    /// bar looks at no player.
    pub money: Option<u32>,
}
impl Observer {
    /// ButtonPlayer: look at the row's player and fill its info window.
    pub fn look_at(&mut self, core: &rgenerals_sim::objects::World, id: u32) {
        self.look = Some(id);
        self.counts = counts(core, id);
    }
    /// ButtonCancel: back to the list.
    pub fn cancel(&mut self) {
        self.look = None;
    }
    /// `ControlBar::update`: the info window refreshes every half second of logic.
    pub fn update(&mut self, core: &rgenerals_sim::objects::World) {
        if let Some(id) = self.look
            && core.tick().is_multiple_of(15)
        {
            self.counts = counts(core, id);
        }
        if let Some(id) = self.look
            && let Some(p) = core.construction_report().and_then(|r| r.players.get(&id))
        {
            self.money = Some(p.money);
        }
    }
}

/// `Player::isPlayerActive`: neither an observer nor dead.
pub fn active(player: &Playback, id: u32) -> bool {
    let core = player.world.core();
    let observer = core
        .players()
        .and_then(|r| r.player(id))
        .is_none_or(|p| p.faction == "FactionObserver");
    !observer && !core.player_defeated(id)
}
/// `isObserverControlBarOn`: `setControlBarSchemeByPlayer` gave an inactive local
/// player (an observer slot, or killed while others play on) the observer bar.
pub fn bar_on(player: &Playback) -> bool {
    let known = |l| (player.world.core().players()).is_some_and(|r| r.player(l).is_some());
    player.local.is_some_and(|l| known(l) && !active(player, l))
}
/// The player whose money, power and local sounds the interface shows: the looked-at
/// player under the observer bar (`getObserverLookAtPlayer`, possibly none), else
/// the local player.
pub fn shown_player(player: &Playback) -> Option<u32> {
    if bar_on(player) {
        player.observer.look
    } else {
        player.local
    }
}

/// One ButtonPlayer/StaticTextPlayer row (`populateObserverList`).
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub player: u32,
    /// The PlayerTemplate's EnabledImage.
    pub image: Option<String>,
    /// The button's tooltip, `getPlayerDisplayName`.
    pub name: String,
    /// CONTROLBAR:ObsPlayerLabel with the name and team.
    pub label: String,
    pub color: [f32; 3],
}
/// `populateObserverList` in a multiplayer game: `player0`..`player7` except
/// observers. The team is read from the game slot of the row's button index, as the
/// original's `getConstSlot(currentButton)` does: `Team:<n+1>`, or `Team:AI` for a
/// teamless AI.
pub fn rows(player: &Playback) -> Vec<Row> {
    let core = player.world.core();
    let Some(registry) = core.players() else {
        return vec![];
    };
    let bar = &player.control_bar;
    let text = |label: &str| crate::ingame::text(bar, label).to_owned();
    let mut rows = vec![];
    for i in 0..ROWS {
        let key = format!("player{i}");
        let Some(p) = registry.players.iter().find(|p| p.key == key) else {
            continue;
        };
        if p.faction == "FactionObserver" || rows.len() >= ROWS {
            continue;
        }
        let name = crate::scene::player_name(core, bar, p.id).unwrap_or_else(|| p.name.clone());
        let team = player.seats.get(rows.len()).map_or_else(
            || "Team:0".to_owned(),
            |s| match s.team {
                None if s.ai => "Team:AI".to_owned(),
                team => format!("Team:{}", team.unwrap_or(-1) + 1),
            },
        );
        let label = crate::ingame::format(
            &text("CONTROLBAR:ObsPlayerLabel"),
            &[
                crate::ingame::Arg::Str(&name),
                crate::ingame::Arg::Str(&text(&team)),
            ],
        );
        rows.push(Row {
            player: p.id,
            image: bar.enabled_images.get(&p.faction).cloned(),
            name,
            label,
            color: crate::presentation::house(player, p.id),
        });
    }
    rows
}
/// `populateObserverInfoWindow`'s counts of the player's objects: SCORE non-structures;
/// SCORE, SCORE_CREATE and SCORE_DESTROY structures (one counted per kind it has);
/// and its ScoreKeeper's units destroyed (its own included) and lost.
pub fn counts(core: &rgenerals_sim::objects::World, id: u32) -> [i32; 4] {
    let templates = core.templates();
    let (mut units, mut buildings) = (0, 0);
    for o in core.objects().filter(|o| o.actor.player == id) {
        let t = &templates[o.template];
        if t.is_kind_of("STRUCTURE") {
            for kind in ["SCORE", "SCORE_CREATE", "SCORE_DESTROY"] {
                buildings += i32::from(t.is_kind_of(kind));
            }
        } else if t.is_kind_of("SCORE") {
            units += 1;
        }
    }
    let score = core.score(id);
    let killed = score.map_or(0, |s| s.units_destroyed.values().sum());
    let lost = score.map_or(0, |s| s.units_lost);
    [units, buildings, killed, lost]
}

/// The last MSG_SET_REPLAY_CAMERA the followed player's frames since `from` ran, in a
/// replay with UseCameraInReplays (`GameLogicDispatch`).
pub fn replay_camera(player: &Playback, from: u32) -> Option<crate::camera::Location> {
    let look = player.observer.look.filter(|_| player.observer.follow)?;
    let core = player.world.core();
    let messages = core.messages();
    let start = messages.partition_point(|m| m.tick < from);
    let end = messages.partition_point(|m| m.tick < core.tick());
    messages[start..end]
        .iter()
        .rev()
        .find_map(|m| match m.message {
            rgenerals_sim::objects::Message::SetReplayCamera {
                target,
                yaw,
                pitch,
                zoom,
            } if m.player == look => Some((target, yaw, pitch, zoom)),
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use crate::playback::Playback;

    /// Local integration (startNewGame in GAME_REPLAY, GameLogicDispatch's
    /// MSG_SET_REPLAY_CAMERA and replay selection): a recorded skirmish replayed with
    /// ReplayObserver as the local player gets the observer bar naming both players,
    /// the revealed map and a forced radar. Looking at player 1 follows its recorded
    /// camera and selected group; player 2's camera is ignored.
    #[test]
    fn stock_replay_watches_as_the_replay_observer() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let camera = |tick: u32, player: u32, x: f32| {
            serde_json::json!({"tick": tick, "player": player, "message": {
                "type": "set_replay_camera", "target": [x, 10.0, 500.0], "yaw": 0.5,
                "pitch": 0.6, "zoom": 1.0}})
        };
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 600,
            "map_objects": true, "replay": true,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "skirmish": {"money": 10000, "local": 1, "players": [
                {"player": 1, "template": "FactionAmerica", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2}]},
            "objects": [{"id": 900, "player": 1, "unit": "AmericaInfantryRanger",
                "position": [1250.0, 700.0, 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [
                {"tick": 3, "player": 1, "message": {"type": "create_selected_group",
                    "new_group": true, "objects": [900]}},
                camera(5, 1, 300.0),
                camera(6, 2, 900.0),
            ],
        });
        let prepared = rgenerals_scenario::load_value(vfs, scenario).unwrap();
        let mut player = Playback::new(prepared, false);
        player.observer.follow = true;
        let core = player.world.core();
        let local = player.local.unwrap();
        assert_eq!(
            core.players().unwrap().player(local).unwrap().key,
            "ReplayObserver"
        );
        assert!(core.radar_forced());
        assert!(super::bar_on(&player));
        let names: Vec<u32> = super::rows(&player).iter().map(|r| r.player).collect();
        assert_eq!(names, [1, 2]);
        let far = core
            .objects()
            .find(|o| o.actor.player == 2)
            .unwrap()
            .position;
        assert_eq!(
            core.shroud_status(local, [far[0], far[1]]),
            Some(rgenerals_sim::shroud::Status::Clear)
        );
        while player.world.tick() < 4 {
            player.single_step();
        }
        assert!(
            crate::input::selection(&player).is_empty(),
            "nobody looked at yet"
        );
        player.observer.look_at(player.world.core(), 1);
        assert_eq!(crate::input::selection(&player), [900]);
        let from = player.world.tick();
        while player.world.tick() < 8 {
            player.single_step();
        }
        let (target, ..) = super::replay_camera(&player, from).unwrap();
        assert_eq!(target[0], 300.0);
        player.observer.follow = false;
        assert_eq!(super::replay_camera(&player, from), None);
        // TOGGLE_FAST_FORWARD_REPLAY: one redraw runs to the next frame % 30 == 1.
        (player.fast_forward, player.paused) = (true, false);
        player.advance(std::time::Duration::ZERO, 1);
        assert_eq!(player.world.tick(), 31);
        player.advance(std::time::Duration::ZERO, 1);
        assert_eq!(player.world.tick(), 61);
    }
}
