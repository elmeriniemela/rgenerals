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
}
impl Observer {
    /// ButtonPlayer: look at the row's player and fill its info window.
    pub fn look_at(&mut self, core: &rsage_sim::objects::World, id: u32) {
        self.look = Some(id);
        self.counts = counts(core, id);
    }
    /// ButtonCancel: back to the list.
    pub fn cancel(&mut self) {
        self.look = None;
    }
    /// `ControlBar::update`: the info window refreshes every half second of logic.
    pub fn update(&mut self, core: &rsage_sim::objects::World) {
        if let Some(id) = self.look
            && core.tick().is_multiple_of(15)
        {
            self.counts = counts(core, id);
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
pub fn counts(core: &rsage_sim::objects::World, id: u32) -> [i32; 4] {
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
