//! The stock in-game interface over the rendered world, placed from the original
//! `ControlBar.wnd`, `GeneralsExpPoints.wnd` and `ControlBarPopupDescription.wnd`
//! layouts and the local side's `ControlBarScheme` (`ControlBarScheme::init`), at the
//! 800x600 creation resolution. Only stock windows draw; nothing here enters the world.
use crate::input::Slot;
use crate::radar::{CELLS, Radar};
use crate::render::{Canvas, HEIGHT, WIDTH};
use crate::text::Font;
use crate::ui_art::Region;
use crate::{playback::Playback, terrain::View};
use rgenerals_assets::data::{Entry, Value};
use rgenerals_assets::wnd::Window;
use rgenerals_sim::command::Availability;
use rgenerals_sim::objects::body::BodyDamage;
use rgenerals_sim::partition::Shape;

/// White text with a black drop (`Drawable::drawConstructPercent`).
const TEXT: [[f32; 4]; 2] = [[1.0; 4], [0.0, 0.0, 0.0, 1.0]];
/// `drawTooltip`'s HIGHLIGHT_WIDTH, in window pixels.
const TIP_HIGHLIGHT_WIDTH: f32 = 15.0;
/// `WIN_STATUS_ALWAYS_COLOR` disabled buttons: color multiplier 0xff909090.
const ALWAYS_COLOR: [f32; 3] = [144.0 / 255.0; 3];
const BAR: &str = "ControlBar.wnd:";
const PROMOTIONS: &str = "GeneralsExpPoints.wnd:";
const POPUP: &str = "ControlBarPopupDescription.wnd:";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Pause,
    Step,
    Restart,
    Slower,
    Faster,
    /// Command button (1-based, `CommandSet` numbering).
    Slot(usize),
    /// Production queue button.
    Queue(usize),
    /// Radar click: the world position to look at.
    Look([f32; 2]),
    IdleWorker,
    /// ButtonPlaceBeacon: arm Command_PlaceBeacon.
    PlaceBeacon,
    /// ButtonDeleteBeacon: MSG_REMOVE_BEACON.
    DeleteBeacon,
    /// ButtonClearBeaconText: EditBeaconText emptied (nothing is sent).
    ClearBeaconText,
    /// ButtonPlayer<n>: look at the observer list's row (`setObserverLookAtPlayer`).
    ObserverPlayer(usize),
    /// The observer info window's ButtonCancel: back to the list.
    ObserverCancel,
    /// Diplomacy's ButtonMute (true) or ButtonUnMute (false) for a slot.
    Mute(usize, bool),
    /// ButtonGeneral and the promotions window's exit.
    Generals,
    /// A promotions button, by position in `purchase_slots`.
    Purchase(usize),
    /// A special power shortcut, by position in `shortcut_slots`.
    Shortcut(usize),
    Options,
    /// ToggleQuitMenu (Escape, ControlBar ButtonOptions, QuitMenu ButtonReturn).
    Quit,
    /// QuitMenu ButtonExit.
    Exit,
    /// QuitMenu ButtonSaveLoad: PopupSaveLoad.wnd.
    SaveLoad,
    /// ToggleDiplomacy (Tab, PopupCommunicator, Diplomacy ButtonHide).
    Diplomacy,
    Volume(usize, f32),
    /// An options menu check box, by position in `CHECKS`.
    Check(usize),
    /// An options combo box (by position in `COMBOS`) opens or closes its list.
    Combo(usize),
    /// A row of the open combo box's list.
    Pick(usize, usize),
    /// A click off the open list closes it.
    CloseCombo,
    /// The advanced display options' ButtonAdvanceAccept and ButtonAdvanceBack.
    AdvancedAccept,
    AdvancedBack,
    AcceptOptions,
    CancelOptions,
    DefaultOptions,
    /// ButtonLarge: `ControlBar::toggleControlBarStage`.
    ToggleBar,
    /// Inside the interface, no effect: keeps the click off the world.
    Panel,
}
/// `setLowControlBarConfig` moves ControlBarParent down to 90% of the screen height
/// (`setDefaultControlBarConfig` puts it back); every control bar window, scheme image
/// and the radar move with it.
pub fn bar_offset(player: &Playback) -> f32 {
    // ShowControlBar's WIN_ANIMATION_SLIDE_BOTTOM moves ControlBarParent up from a
    // screen width below its rest position.
    let slide = player.bar_slide.offset as f32;
    match window(player, &format!("{BAR}ControlBarParent")) {
        Some(w) if player.bar_low => HEIGHT * 0.9 - w.rect[1] as f32 + slide,
        _ => slide,
    }
}

/// The shortcut bar's slide offset to the right of its rest position.
fn shortcut_offset(player: &Playback) -> f32 {
    player.shortcut_slide.offset as f32
}
pub fn rect(w: &Window) -> [f32; 4] {
    let [x0, y0, x1, y1] = w.rect.map(|v| v as f32);
    [x0, y0, x1 - x0, y1 - y0]
}
pub fn inside([x, y]: [f32; 2], [rx, ry, w, h]: [f32; 4]) -> bool {
    x >= rx && x <= rx + w && y >= ry && y <= ry + h
}
fn window<'a>(player: &'a Playback, name: &str) -> Option<&'a Window> {
    bar_window(&player.control_bar, name)
}
pub fn bar_window<'a>(
    bar: &'a rgenerals_scenario::templates::ControlBar,
    name: &str,
) -> Option<&'a Window> {
    bar.windows.iter().find(|w| w.name == name)
}

/// The local side's `ControlBarScheme` fields.
struct Scheme<'a>(&'a [Entry]);
impl<'a> Scheme<'a> {
    fn of(player: &'a Playback) -> Option<Self> {
        let bar = &player.control_bar;
        // setControlBarSchemeByPlayerTemplate(FactionObserver) for the observer bar.
        let template = if crate::observer::bar_on(player) {
            "FactionObserver"
        } else {
            player.local_template.as_deref()?
        };
        let side = bar.sides.get(template)?;
        bar.schemes.get(side).map(|f| Self(f))
    }
    fn get(&self, key: &str) -> Option<&'a Value> {
        self.0
            .iter()
            .rev()
            .find(|e| e.token == key)
            .map(|e| &e.value)
    }
    fn image(&self, key: &str) -> Option<&'a str> {
        self.get(key)?.str()
    }
    fn ints(&self, key: &str) -> Option<&'a [i32]> {
        match self.get(key)? {
            Value::Ints(v) => Some(v),
            _ => None,
        }
    }
    fn color(&self, key: &str) -> Option<[f32; 4]> {
        let v = self.ints(key)?;
        Some(std::array::from_fn(|i| {
            v.get(i).copied().unwrap_or(255) as f32 / 255.0
        }))
    }
    /// `ControlBarScheme::init` moves a window to the scheme's upper left and lower
    /// right corners.
    fn corners(&self, [ul, lr]: [&str; 2]) -> Option<[f32; 4]> {
        let (ul, lr) = (self.ints(ul)?, self.ints(lr)?);
        let (x, y) = (ul[0] as f32, ul[1] as f32);
        Some([x, y, lr[0] as f32 - x, lr[1] as f32 - y])
    }
    /// `ImagePart` (position, size, image) entries of layers `range`, deepest first.
    fn parts(&self, layers: std::ops::RangeInclusive<i32>) -> Vec<([f32; 4], &'a str)> {
        let mut parts = vec![];
        for layer in layers.rev() {
            for e in self.0.iter().filter(|e| e.token == "ImagePart") {
                let Value::Block { fields, .. } = &e.value else {
                    continue;
                };
                let field = |key| {
                    fields
                        .iter()
                        .rev()
                        .find(|f| f.token == key)
                        .map(|f| &f.value)
                };
                let (Some(Value::Ints(p)), Some(Value::Ints(s)), Some(name)) = (
                    field("Position"),
                    field("Size"),
                    field("ImageName").and_then(Value::str),
                ) else {
                    continue;
                };
                let deep = match field("Layer") {
                    Some(Value::Int(l)) => *l,
                    _ => 0,
                };
                if deep == layer {
                    parts.push(([p[0] as f32, p[1] as f32, s[0] as f32, s[1] as f32], name));
                }
            }
        }
        parts
    }
}
/// Windows the scheme repositions (`ControlBarScheme::init`), with its corner fields.
const PLACED: [(&str, [&str; 2]); 9] = [
    ("PopupCommunicator", ["ChatUL", "ChatLR"]),
    ("ButtonIdleWorker", ["WorkerUL", "WorkerLR"]),
    ("ButtonOptions", ["OptionsUL", "OptionsLR"]),
    ("ButtonPlaceBeacon", ["BeaconUL", "BeaconLR"]),
    ("MoneyDisplay", ["MoneyUL", "MoneyLR"]),
    ("PowerWindow", ["PowerBarUL", "PowerBarLR"]),
    ("ButtonGeneral", ["GeneralUL", "GeneralLR"]),
    ("ButtonLarge", ["MinMaxUL", "MinMaxLR"]),
    ("WinUAttack", ["UAttackUL", "UAttackLR"]),
];
/// A control bar window's screen rectangle after the scheme's placement.
fn placed(player: &Playback, scheme: Option<&Scheme>, short: &str) -> Option<[f32; 4]> {
    if short == "ButtonPlaceBeacon" && !beacon_button(player) {
        return None;
    }
    // The observer bar hides ButtonIdleWorker.
    if short == "ButtonIdleWorker" && crate::observer::bar_on(player) {
        return None;
    }
    if let (Some(scheme), Some((_, key))) = (scheme, PLACED.iter().find(|(name, _)| *name == short))
        && let Some(r) = scheme.corners(*key)
    {
        return Some(r);
    }
    window(player, &format!("{BAR}{short}")).map(rect)
}

/// `setControlBarSchemeByPlayer`: ButtonPlaceBeacon shows in a LAN game for an
/// active local player.
pub fn beacon_button(player: &Playback) -> bool {
    player.network.is_some()
        && player
            .local
            .is_some_and(|l| crate::observer::active(player, l))
}
/// ButtonGeneral is enabled for a local player with a template, but not under the
/// observer bar.
fn general_enabled(player: &Playback) -> bool {
    player.local_template.is_some() && !crate::observer::bar_on(player)
}
/// ButtonPlaceBeacon is enabled below MaxBeaconsPerPlayer.
pub fn beacon_enabled(player: &Playback) -> bool {
    player
        .local
        .is_some_and(|l| player.world.core().beacon_allowed(l))
}
/// What the control bar shows for the selection (`ControlBar::evaluateContextUI`).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Context {
    None,
    /// One object: its commands, and its queue when producing, else its portrait.
    Command {
        id: u32,
        queue: bool,
    },
    UnderConstruction(u32),
    /// CB_CONTEXT_OCL_TIMER: a structure with an OCLUpdate.
    OclTimer(u32),
    /// CB_CONTEXT_BEACON: a player's PlayerTemplate BeaconName object.
    Beacon(u32),
    MultiSelect,
    /// CB_CONTEXT_OBSERVER_LIST (or its info window): the observer bar, whatever the
    /// selection, with the first selected object's portrait.
    Observer,
}
/// The selected beacon the control bar shows (CB_CONTEXT_BEACON).
pub fn selected_beacon(player: &Playback) -> Option<u32> {
    match context(player) {
        Context::Beacon(id) => Some(id),
        _ => None,
    }
}
fn context(player: &Playback) -> Context {
    if crate::observer::bar_on(player) {
        return Context::Observer;
    }
    let group = crate::input::bar_selection(player);
    match group.as_slice() {
        [] => Context::None,
        &[id] => {
            let core = player.world.core();
            if core
                .construction_report()
                .and_then(|r| r.sites.get(&id))
                .is_some_and(|s| s.under_construction)
            {
                return Context::UnderConstruction(id);
            }
            // evaluateContextUI: a sold object shows nothing; a garrison without a
            // command set keeps its inventory; an OCLUpdate shows its timer.
            if core.object(id).is_some_and(|o| o.sold()) {
                return Context::None;
            }
            if crate::input::ocl_timer_context(player, id) {
                return Context::OclTimer(id);
            }
            // A beacon has no command set: its owner's BeaconName shows the beacon
            // window.
            if core.object(id).is_some_and(|o| {
                core.beacon_template(o.actor.player)
                    == Some(player.templates[o.template].name.as_str())
            }) {
                return Context::Beacon(id);
            }
            let queue = !crate::input::queue_rows(player).is_empty();
            Context::Command { id, queue }
        }
        _ => Context::MultiSelect,
    }
}
fn command_window(slot: usize) -> String {
    format!("{BAR}ButtonCommand{slot:02}")
}
fn queue_window(index: usize) -> String {
    format!("{BAR}ButtonQueue{:02}", index + 1)
}

/// `LeftHUDInput`: a click on the radar image looks at `Radar::localPixelToRadar`'s
/// world point. Without a radar (and not forced on) the window eats the click.
pub fn radar_look(player: &Playback, radar: Option<&Radar>, cursor: [f32; 2]) -> Option<[f32; 2]> {
    let w = window(player, &format!("{BAR}LeftHUD"))?;
    if !inside(cursor, rect(w)) {
        return None;
    }
    if player.local.is_some() && !player.world.core().radar_on(player.local) {
        return None;
    }
    let [x0, y0, x1, y1] = w.rect;
    let pixel = [cursor[0] as i32 - x0, cursor[1] as i32 - y0];
    radar?.local_pixel_to_world(pixel, [x1 - x0, y1 - y0])
}

/// ReplayControl.wnd during a replay (`showReplayControls`: isInReplayGame). The
/// parent and every child are SEE_THRU, so nothing draws, but the four enabled push
/// buttons still take a left press (GadgetPushButtonInput plays GUIClick and the
/// window manager grabs it) and select nothing (ReplayControlSystem ignores
/// GBM_SELECTED). The parent's ReplayControlInput ignores input, and the buttons
/// ignore the right button, so those clicks reach the world.
pub fn replay_button_hit(player: &Playback, cursor: [f32; 2]) -> bool {
    [
        "ButtonSlower",
        "ButtonFaster",
        "ButtonPause",
        "ButtonNextFrame",
    ]
    .iter()
    .filter_map(|name| window(player, &format!("ReplayControl.wnd:{name}")))
    .any(|w| inside(cursor, rect(w)))
}
pub fn hit_test(
    player: &Playback,
    radar: Option<&Radar>,
    generals: bool,
    cursor: [f32; 2],
) -> Option<Action> {
    let scheme = Scheme::of(player);
    if generals {
        for (index, (name, _)) in crate::input::purchase_slots(player).iter().enumerate() {
            if window(player, name).is_some_and(|w| inside(cursor, rect(w))) {
                return Some(Action::Purchase(index));
            }
        }
        if window(player, &format!("{PROMOTIONS}ButtonExit"))
            .is_some_and(|w| inside(cursor, rect(w)))
        {
            return Some(Action::Generals);
        }
        if window(player, &format!("{PROMOTIONS}GenExpParent"))
            .is_some_and(|w| inside(cursor, rect(w)))
        {
            return Some(Action::Panel);
        }
    }
    if player.bar_hidden {
        return None;
    }
    let slid = [cursor[0] - shortcut_offset(player), cursor[1]];
    let shortcuts = if player.shortcut_slide.shown {
        crate::input::shortcut_slots(player)
    } else {
        vec![]
    };
    for (index, shortcut) in shortcuts.iter().enumerate() {
        let cursor = slid;
        if window(player, &shortcut.window).is_some_and(|w| inside(cursor, rect(w))) {
            return Some(Action::Shortcut(index));
        }
        // ButtonParent's GameWinBlockInput keeps the tray's clicks off the world.
        if window(player, &shortcut.parent).is_some_and(|w| inside(cursor, rect(w))) {
            return Some(Action::Panel);
        }
    }
    // The rest belongs to the (possibly lowered) control bar.
    let cursor = [cursor[0], cursor[1] - bar_offset(player)];
    if placed(player, scheme.as_ref(), "ButtonLarge").is_some_and(|r| inside(cursor, r)) {
        return Some(Action::ToggleBar);
    }
    match context(player) {
        Context::UnderConstruction(_) => {
            if window(player, &format!("{BAR}ButtonCancelConstruction"))
                .is_some_and(|w| inside(cursor, rect(w)))
            {
                return Some(Action::Slot(1));
            }
        }
        Context::OclTimer(_) => {
            if !crate::input::command_slots(player).is_empty()
                && window(player, &format!("{BAR}OCLTimerSellButton"))
                    .is_some_and(|w| inside(cursor, rect(w)))
            {
                return Some(Action::Slot(1));
            }
        }
        Context::Beacon(id) => {
            let hit = |name: &str| {
                window(player, &format!("{BAR}{name}")).is_some_and(|w| inside(cursor, rect(w)))
            };
            if hit("ButtonDeleteBeacon") && player.network.is_some() {
                return Some(Action::DeleteBeacon);
            }
            if own_beacon(player, id) && hit("ButtonClearBeaconText") && player.network.is_some() {
                return Some(Action::ClearBeaconText);
            }
        }
        Context::Observer => {
            let hit = |name: &str| {
                window(player, &format!("{BAR}{name}")).is_some_and(|w| inside(cursor, rect(w)))
            };
            if player.observer.look.is_some() {
                if hit("ButtonCancel") {
                    return Some(Action::ObserverCancel);
                }
            } else {
                for row in 0..crate::observer::rows(player).len() {
                    if hit(&format!("ButtonPlayer{row}")) {
                        return Some(Action::ObserverPlayer(row));
                    }
                }
            }
        }
        Context::None => {}
        Context::Command { .. } | Context::MultiSelect => {
            for slot in crate::input::command_slots(player) {
                if window(player, &command_window(slot.slot))
                    .is_some_and(|w| inside(cursor, rect(w)))
                {
                    return Some(Action::Slot(slot.slot));
                }
            }
        }
    }
    if let Context::Command { queue: true, .. } = context(player) {
        for row in 0..crate::input::queue_rows(player).len() {
            if window(player, &queue_window(row)).is_some_and(|w| inside(cursor, rect(w))) {
                return Some(Action::Queue(row));
            }
        }
    }
    if general_enabled(player)
        && placed(player, scheme.as_ref(), "ButtonGeneral").is_some_and(|r| inside(cursor, r))
    {
        return Some(Action::Generals);
    }
    if placed(player, scheme.as_ref(), "ButtonOptions").is_some_and(|r| inside(cursor, r)) {
        return Some(Action::Quit);
    }
    if placed(player, scheme.as_ref(), "PopupCommunicator").is_some_and(|r| inside(cursor, r)) {
        return Some(Action::Diplomacy);
    }
    if placed(player, scheme.as_ref(), "ButtonIdleWorker").is_some_and(|r| inside(cursor, r)) {
        return Some(Action::IdleWorker);
    }
    if placed(player, scheme.as_ref(), "ButtonPlaceBeacon").is_some_and(|r| inside(cursor, r)) {
        return Some(if beacon_enabled(player) {
            Action::PlaceBeacon
        } else {
            Action::Panel
        });
    }
    if let Some(at) = radar_look(player, radar, cursor) {
        return Some(Action::Look(at));
    }
    // GameWinBlockInput backgrounds and the radar keep clicks off the world.
    let blocks = player.control_bar.windows.iter().any(|w| {
        w.name.starts_with(BAR)
            && (w.input == "GameWinBlockInput" || w.input == "LeftHUDInput")
            && inside(cursor, rect(w))
    });
    let buttons = PLACED
        .iter()
        .any(|(name, _)| placed(player, scheme.as_ref(), name).is_some_and(|r| inside(cursor, r)));
    (blocks || buttons).then_some(Action::Panel)
}

/// What the interface draws besides the world state.
pub struct Hud<'a> {
    pub player: &'a Playback,
    pub view: Option<&'a View>,
    pub cursor: [f32; 2],
    /// Milliseconds the cursor has stood still (`now - Mouse::m_stillTime`).
    pub still_ms: u32,
    /// Box-select drag start.
    pub drag: Option<[f32; 2]>,
    /// Where the held left button went down.
    pub held: Option<[f32; 2]>,
    /// The promotions window is open.
    pub generals: bool,
    pub options: Option<&'a Options>,
    /// `Radar::m_event`.
    pub radar_events: &'a [crate::sounds::RadarEvent],
    /// WinUAttack is disabled by the radar attack glow.
    pub attack_glow: bool,
    /// InGameUI's script movie frame (MOVIE_PLAY_RADAR), drawn in LeftHUD.
    pub radar_movie: Option<&'a std::sync::Arc<crate::movie::Frame>>,
    /// QuitMenu.wnd is up (ToggleQuitMenu).
    pub quit: bool,
    /// The quit menu's layout: QuitMenu.wnd, or a replay's QuitNoSave.wnd.
    pub quit_prefix: &'static str,
    /// ButtonSaveLoad and ButtonOptions are enabled (the game's input is).
    pub save_enabled: bool,
    /// Diplomacy.wnd is up (ToggleDiplomacy).
    pub diplomacy: bool,
    /// ListboxSolo's scroll.
    pub solo: crate::listbox::Scroll,
    /// The quit menu's transitions (QuitFull, QuitFullBack) and their window changes.
    pub transitions: Option<(
        &'a crate::transition::Handler,
        &'a crate::transition::Windows,
    )>,
}
impl<'a> Hud<'a> {
    #[cfg(test)]
    pub fn idle(player: &'a Playback) -> Self {
        Self {
            player,
            view: None,
            cursor: [0.0; 2],
            still_ms: u32::MAX,
            drag: None,
            held: None,
            generals: false,
            options: None,
            radar_events: &[],
            attack_glow: false,
            radar_movie: None,
            quit: false,
            quit_prefix: QUIT,
            save_enabled: true,
            diplomacy: false,
            solo: Default::default(),
            transitions: None,
        }
    }
    fn art(&self, name: &str) -> Option<Region> {
        self.view?.art.regions.get(name).copied()
    }
    fn image(&self, c: &mut Canvas, name: Option<&str>, at: [f32; 4]) {
        if let Some(region) = name.and_then(|n| self.art(n)) {
            c.image(at, region.uv, [1.0; 3]);
        }
    }
    fn hot(&self, at: [f32; 4]) -> bool {
        inside(self.cursor, at)
    }
    pub fn skin(&self) -> Skin<'a> {
        Skin {
            bar: &self.player.control_bar,
            art: self.view.map(|v| &v.art),
            cursor: self.cursor,
            held: self.held,
        }
    }
}
/// What the window layer draws with: a layout set's interface data, its packed
/// images and the mouse (`GameWindowManager` with its window images).
#[derive(Clone, Copy)]
pub struct Skin<'a> {
    pub bar: &'a rgenerals_scenario::templates::ControlBar,
    pub art: Option<&'a crate::ui_art::Art>,
    pub cursor: [f32; 2],
    /// Where the held left button went down.
    pub held: Option<[f32; 2]>,
}
impl Skin<'_> {
    pub fn art(&self, name: &str) -> Option<Region> {
        self.art?.regions.get(name).copied()
    }
    pub fn hot(&self, at: [f32; 4]) -> bool {
        inside(self.cursor, at)
    }
}

/// The one game client HUD: the stock control bar over the rendered world.
pub fn draw(hud: &Hud) -> Canvas {
    let original = hud;
    let player = hud.player;
    let scheme = Scheme::of(player);
    let mut c = Canvas {
        fade: (player.world.core().script_engine())
            .and_then(|e| e.fade.as_ref())
            .map(|f| (f.kind, f.value)),
        ..Default::default()
    };
    if let Some(view) = hud.view {
        world_markers(&mut c, hud, view);
        floating_text(&mut c, player, view);
        world_animations(&mut c, hud, view);
    }
    in_game_text(&mut c, player);
    // The control bar's windows draw at its stage's offset.
    let lowered = Hud {
        cursor: [hud.cursor[0], hud.cursor[1] - bar_offset(player)],
        ..*hud
    };
    let hud = &lowered;
    c.offset = [0.0, bar_offset(player)];
    let mut tooltip: Option<Tooltip> = None;
    if !player.bar_hidden {
        // BackgroundMarker: scheme layers 5..3 (W3DCommandBarBackgroundDraw).
        if let Some(s) = &scheme {
            for (at, name) in s.parts(3..=5) {
                hud.image(&mut c, Some(name), at);
            }
        }
        // W3DLeftHUDDraw: InGameUI's video buffer replaces the radar.
        if let (Some(frame), Some(w)) = (hud.radar_movie, window(player, &format!("{BAR}LeftHUD")))
        {
            let [x0, y0, x1, y1] = w.rect;
            let [dx, dy] = c.offset;
            c.videos.push(crate::render::VideoDraw {
                rect: [
                    x0 as f32 + dx,
                    y0 as f32 + dy,
                    (x1 - x0) as f32,
                    (y1 - y0) as f32,
                ],
                after: c.vertices.len(),
                frame: frame.clone(),
            });
        } else if let Some(view) = hud.view {
            radar(&mut c, player, view, hud.radar_events);
        }
        let context = context(player);
        match context {
            Context::None => {}
            Context::UnderConstruction(id) => under_construction(&mut c, hud, id, &mut tooltip),
            Context::OclTimer(id) => ocl_timer(&mut c, hud, id, &mut tooltip),
            Context::Beacon(id) => beacon_window(&mut c, hud, id),
            Context::Observer => observer_window(&mut c, hud),
            Context::Command { .. } | Context::MultiSelect => {
                commands(&mut c, hud, scheme.as_ref(), &mut tooltip);
            }
        }
        right_hud(&mut c, hud, scheme.as_ref(), context);
        generals_experience(&mut c, hud, scheme.as_ref());
        system_buttons(&mut c, hud, scheme.as_ref());
        // ForegroundMarker: scheme layers 2..0 (W3DCommandBarForegroundDraw).
        if let Some(s) = &scheme {
            for (at, name) in s.parts(0..=2) {
                hud.image(&mut c, Some(name), at);
            }
        }
        general_button(&mut c, hud, scheme.as_ref());
        money(&mut c, hud, scheme.as_ref());
        power(&mut c, hud, scheme.as_ref());
        if tooltip.is_none() {
            tooltip = bar_window_tooltip(hud, scheme.as_ref());
        }
    }
    let hud = original;
    if !player.bar_hidden && player.shortcut_slide.shown {
        let slid = Hud {
            cursor: [hud.cursor[0] - shortcut_offset(player), hud.cursor[1]],
            ..*hud
        };
        c.offset = [shortcut_offset(player), 0.0];
        shortcuts(&mut c, &slid, scheme.as_ref(), &mut tooltip);
    }
    c.offset = [0.0; 2];
    if hud.generals {
        promotions(&mut c, hud, scheme.as_ref(), &mut tooltip);
    }
    // The window manager draws the transitions (the ControlBarArrow) over its windows;
    // the quit menu draws them over itself.
    if !hud.quit
        && let Some((handler, _)) = hud.transitions
    {
        handler.draw(&mut c, &hud.skin());
    }
    if let Some(tip) = tooltip {
        // showBuildTooltipLayout: none while tooltips are disabled or the game ends.
        let core = player.world.core();
        let ending = core
            .script_engine()
            .is_some_and(|e| e.ending.end_timer.is_some());
        if !ending && !player.in_game.tooltips_disabled(core.tick()) {
            build_tooltip(&mut c, hud, &tip);
        }
    } else if let Some(name) = observer_tip(hud).filter(|_| c.fade.is_none()) {
        let bar = &player.control_bar;
        let tip = CursorTip::new(name);
        draw_cursor_tooltip(&mut c, bar, &tip, hud.cursor, hud.still_ms, None);
    } else if let Some(view) = hud.view {
        cursor_tooltip(&mut c, hud, view);
    }
    ending(&mut c, hud);
    if hud.diplomacy {
        diplomacy(&mut c, hud);
    }
    if hud.quit {
        quit_menu(&mut c, hud);
    }
    if let Some(values) = hud.options {
        options(&mut c, &hud.skin(), values);
        let bar = &hud.player.control_bar;
        let under = window_under(
            bar,
            OPTIONS,
            |w| w.has("HIDDEN") && !w.name.ends_with(ADVANCED),
            |name, w| options_shown(name, w, values).then(|| rect(w)),
            hud.cursor,
        );
        // Mouse::drawTooltip draws nothing during a script fade.
        if let Some(label) = under
            .filter(|_| c.fade.is_none())
            .and_then(|i| bar.windows[i].tooltip.as_deref())
        {
            let tip = CursorTip::new(bar_label(bar, label));
            draw_cursor_tooltip(&mut c, bar, &tip, hud.cursor, hud.still_ms, None);
        }
    }
    c
}

pub const QUIT: &str = "QuitMenu.wnd:";
pub const QUIT_NO_SAVE: &str = "QuitNoSave.wnd:";
const DIPLOMACY: &str = "Diplomacy.wnd:";
const POPUP_MESSAGE: &str = "InGamePopupMessage.wnd:";
/// A layout's translated label.
fn label<'a>(player: &'a Playback, label: &'a str) -> &'a str {
    bar_label(&player.control_bar, label)
}
pub fn bar_label<'a>(
    bar: &'a rgenerals_scenario::templates::ControlBar,
    label: &'a str,
) -> &'a str {
    bar.text
        .get(&label.to_ascii_lowercase())
        .map_or(label, String::as_str)
}
pub fn rgba(c: [u8; 4]) -> [f32; 4] {
    c.map(|v| f32::from(v) / 255.0)
}
/// A window's font (`parseGameWindow`): its HeaderTemplate's, grown with the
/// resolution (`HeaderTemplateManager::populateGameFonts`), else its own `FONT`, else
/// Language.ini's `DefaultWindowFont`.
pub(crate) fn window_font(player: &Playback, w: &Window) -> Font {
    bar_font(&player.control_bar, w)
}
pub fn bar_font(bar: &rgenerals_scenario::templates::ControlBar, w: &Window) -> Font {
    if let Some(font) = w.header.as_ref().and_then(|h| bar.header_fonts.get(h)) {
        return crate::text::adjust(font, bar.font_adjustment);
    }
    w.font
        .clone()
        .unwrap_or_else(|| bar_language_font(bar, "DefaultWindowFont", false))
}
/// A Language.ini font; `adjusted` ones grow with the resolution (`adjustFontSize`).
fn language_font(player: &Playback, key: &str, adjusted: bool) -> Font {
    bar_language_font(&player.control_bar, key, adjusted)
}
pub fn bar_language_font(
    bar: &rgenerals_scenario::templates::ControlBar,
    key: &str,
    adjusted: bool,
) -> Font {
    let font = bar.language_fonts.get(key).cloned().unwrap_or(Font {
        name: "Times New Roman".into(),
        size: 14,
        bold: false,
    });
    if adjusted {
        crate::text::adjust(&font, bar.font_adjustment)
    } else {
        font
    }
}
/// `winOpenRect`/`winFillRect` with one window pixel lines: the border, then the fill
/// inside it; undefined (zero alpha) colors draw nothing.
pub fn box_and_border(c: &mut Canvas, [x, y, w, h]: [f32; 4], color: [u8; 4], border: [u8; 4]) {
    let [px, py] = crate::text::pixel();
    if border[3] > 0 {
        let b = rgba(border);
        c.fill([x, y, w, py], b);
        c.fill([x, y + h - py, w, py], b);
        c.fill([x, y, px, h], b);
        c.fill([x + w - px, y, px, h], b);
    }
    if color[3] > 0 {
        c.fill([x + px, y + py, w - 2.0 * px, h - 2.0 * py], rgba(color));
    }
}
/// What a menu's callbacks change on one of its windows.
#[derive(Default, Clone)]
pub struct Look {
    pub disabled: bool,
    /// `GadgetStaticTextSetText`/`GadgetButtonSetText`, else the WND `TEXT`.
    pub text: Option<String>,
    /// `winSetEnabledTextColors`.
    pub colors: Option<[[u8; 4]; 2]>,
    /// A slider's position, 0 to 1.
    pub value: f32,
    /// A check box's WIN_STATE_SELECTED.
    pub checked: bool,
    /// `winSetPosition`/`winSetSize` moves.
    pub rect: Option<[f32; 4]>,
    /// The image the window's state draws, set by code (`winSetEnabledImage` and
    /// friends) over its WND draw data.
    pub image: Option<String>,
    /// `GadgetProgressBarSetEnabledBarColor` (`winSetEnabledColor(4, ..)`).
    pub bar_color: Option<[u8; 4]>,
    /// A progress bar's enabled image 6 (`winSetEnabledImage(6, ...)`): its fill.
    pub bar_image: Option<String>,
}
#[derive(Clone, Copy, PartialEq)]
enum State {
    Enabled,
    Disabled,
    Hilite,
}
/// `GameWindowManager::drawWindow` over one layout in file order: hidden windows and
/// the ones `look` hides skip their children, see-through windows skip only their own
/// draw.
pub fn draw_layout(
    c: &mut Canvas,
    skin: &Skin,
    prefix: &str,
    look: impl Fn(&str, &Window) -> Option<Look>,
) {
    draw_layout_with(
        c,
        skin.bar,
        prefix,
        |w| w.has("HIDDEN"),
        |c, name, w| {
            let look = look(name, w)?;
            if !w.has("SEE_THRU") {
                draw_window(c, skin, w, &look);
            }
            Some(())
        },
    );
}
/// The layout walk of `draw_layout` with the caller's hidden flags (`winHide`
/// overrides) and draw: `each` returning None skips the window's children.
pub fn draw_layout_with(
    c: &mut Canvas,
    bar: &rgenerals_scenario::templates::ControlBar,
    prefix: &str,
    hidden: impl Fn(&Window) -> bool,
    mut each: impl FnMut(&mut Canvas, &str, &Window) -> Option<()>,
) {
    let windows = &bar.windows;
    let mut skipped = vec![false; windows.len()];
    for (i, w) in windows.iter().enumerate() {
        let Some(name) = w.name.strip_prefix(prefix) else {
            continue;
        };
        if hidden(w) || w.parent.is_some_and(|p| skipped[p]) || each(c, name, w).is_none() {
            skipped[i] = true;
        }
    }
}
/// `MessageBoxYesNo`/`MessageBoxOk` and the logo `QuitMessageBoxYesNo`
/// (`GameWindowManager::gogoMessageBox`): the title and message, Yes at the Ok
/// button's place and No at Cancel's, or Ok alone.
#[derive(Debug, Clone, PartialEq)]
pub struct MessageBox {
    /// `MessageBox.wnd:` or `QuitMessageBox.wnd:`.
    pub prefix: &'static str,
    pub title: String,
    pub message: String,
    pub yes_no: bool,
    /// MessageBoxOkCancel: Ok and Cancel (answering No).
    pub cancel: bool,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Answer {
    Yes,
    No,
    Ok,
}
impl MessageBox {
    pub fn new(
        bar: &rgenerals_scenario::templates::ControlBar,
        quit: bool,
        title: &str,
        message: &str,
        yes_no: bool,
    ) -> Self {
        Self {
            prefix: if quit {
                "QuitMessageBox.wnd:"
            } else {
                "MessageBox.wnd:"
            },
            title: bar_label(bar, title).to_owned(),
            message: bar_label(bar, message).to_owned(),
            yes_no,
            cancel: false,
        }
    }
    /// MessageBoxOkCancel.
    pub fn ok_cancel(mut self) -> Self {
        self.cancel = true;
        self
    }
    /// The shown buttons: name, rectangle and answer.
    fn buttons(
        &self,
        bar: &rgenerals_scenario::templates::ControlBar,
    ) -> Vec<(&'static str, [f32; 4], Answer)> {
        let at = |name: &str| bar_window(bar, &format!("{}{name}", self.prefix)).map(rect);
        let mut buttons = vec![];
        if self.yes_no {
            buttons.extend(at("ButtonOk").map(|r| ("ButtonYes", r, Answer::Yes)));
            buttons.extend(at("ButtonCancel").map(|r| ("ButtonNo", r, Answer::No)));
        } else {
            buttons.extend(at("ButtonOk").map(|r| ("ButtonOk", r, Answer::Ok)));
            if self.cancel {
                buttons.extend(at("ButtonCancel").map(|r| ("ButtonCancel", r, Answer::No)));
            }
        }
        buttons
    }
    pub fn draw(&self, c: &mut Canvas, skin: &Skin) {
        let buttons = self.buttons(skin.bar);
        draw_layout_with(
            c,
            skin.bar,
            self.prefix,
            |w| {
                let short = w.name.strip_prefix(self.prefix).unwrap_or_default();
                if short.starts_with("Button") {
                    !buttons.iter().any(|(n, ..)| *n == short)
                } else {
                    w.has("HIDDEN")
                }
            },
            |c, name, w| {
                let look = Look {
                    text: match name {
                        "StaticTextTitle" => Some(self.title.clone()),
                        "StaticTextMessage" => Some(self.message.clone()),
                        _ => None,
                    },
                    rect: buttons
                        .iter()
                        .find(|(n, ..)| *n == name)
                        .map(|(_, r, _)| *r),
                    ..Look::default()
                };
                if !w.has("SEE_THRU") {
                    draw_window(c, skin, w, &look);
                }
                Some(())
            },
        );
    }
    /// The answer under the cursor; the modal box keeps every other click.
    pub fn hit(
        &self,
        bar: &rgenerals_scenario::templates::ControlBar,
        cursor: [f32; 2],
    ) -> Option<Answer> {
        self.buttons(bar)
            .into_iter()
            .find(|(_, r, _)| inside(cursor, *r))
            .map(|(.., a)| a)
    }
}
/// InGamePopupMessage.wnd as `InGamePopupMessageInit` lays it out around a popup
/// message: the parent at the popup's corner and width, the message wrapped at the
/// width less 14 pixels in StaticTextMessage two pixels in, and ButtonOk under it at
/// the right. Rectangles: parent, message, Ok.
pub fn popup_rects(
    bar: &rgenerals_scenario::templates::ControlBar,
    popup: &crate::ingame::Popup,
) -> Option<[[f32; 4]; 3]> {
    let text = bar_window(bar, &format!("{POPUP_MESSAGE}StaticTextMessage"))?;
    let ok = rect(bar_window(bar, &format!("{POPUP_MESSAGE}ButtonOk"))?);
    let [px, py] = crate::text::pixel();
    let font = bar_font(bar, text);
    let width = popup.width as f32;
    let lines = crate::text::wrap(&font, &popup.message, (width - 14.0) * px).len();
    let height = (lines as f32 * crate::text::height(&font) / py).round();
    let [ok_w, ok_h] = [(ok[2] / px).round(), (ok[3] / py).round()];
    let [x, y] = [
        (crate::render::WIDTH * popup.at[0] as f32 / 100.0 / px).trunc() * px,
        (crate::render::HEIGHT * popup.at[1] as f32 / 100.0 / py).trunc() * py,
    ];
    Some([
        [x, y, width * px, (height + 13.0 + ok_h) * py],
        [
            x + 2.0 * px,
            y + 2.0 * py,
            (width - 4.0) * px,
            (height + 7.0) * py,
        ],
        [
            x + (width - ok_w - 2.0) * px,
            y + (height + 11.0) * py,
            ok_w * px,
            ok_h * py,
        ],
    ])
}
/// The popup message window with the popup's text color.
pub fn popup(c: &mut Canvas, skin: &Skin, popup: &crate::ingame::Popup) {
    let Some([parent, message, ok]) = popup_rects(skin.bar, popup) else {
        return;
    };
    draw_layout(c, skin, POPUP_MESSAGE, |name, _| {
        Some(match name {
            "InGamePopupMessageParent" => Look {
                rect: Some(parent),
                ..Look::default()
            },
            "StaticTextMessage" => Look {
                rect: Some(message),
                text: Some(popup.message.clone()),
                colors: Some([popup.color, [0; 4]]),
                ..Look::default()
            },
            "ButtonOk" => Look {
                rect: Some(ok),
                ..Look::default()
            },
            _ => Look::default(),
        })
    });
}
/// Whether the cursor is on the popup's Ok button, and on the popup at all.
pub fn popup_hit(
    bar: &rgenerals_scenario::templates::ControlBar,
    popup: &crate::ingame::Popup,
    cursor: [f32; 2],
) -> (bool, bool) {
    popup_rects(bar, popup).map_or((false, false), |[parent, _, ok]| {
        (inside(cursor, ok), inside(cursor, parent))
    })
}
/// The gadget draws rgenerals ports, by window type and `IMAGE` status
/// (`W3DGameWindowManager`'s per-gadget draw functions): `draw_window` draws the
/// first six, the shell its combo boxes, radio buttons, list boxes and entry fields,
/// and every USER window takes W3DGameWinDefaultDraw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gadget {
    ProgressBar,
    ProgressBarImage,
    PushButton,
    StaticText,
    HorzSlider,
    CheckBox,
    ComboBox,
    RadioButton,
    ListBox,
    EntryField,
    Default,
}
/// The ported draw of a window's type and `IMAGE` status; None: no port (vertical
/// sliders and tab controls), so `draw_window` falls back to W3DGameWinDefaultDraw.
pub fn gadget_draw(w: &Window) -> Option<Gadget> {
    Some(match w.kind.as_str() {
        "PROGRESSBAR" if !w.has("IMAGE") => Gadget::ProgressBar,
        "PROGRESSBAR" => Gadget::ProgressBarImage,
        "PUSHBUTTON" => Gadget::PushButton,
        "STATICTEXT" => Gadget::StaticText,
        "HORZSLIDER" => Gadget::HorzSlider,
        "CHECKBOX" => Gadget::CheckBox,
        "COMBOBOX" => Gadget::ComboBox,
        "RADIOBUTTON" => Gadget::RadioButton,
        "SCROLLLISTBOX" => Gadget::ListBox,
        "ENTRYFIELD" => Gadget::EntryField,
        "USER" => Gadget::Default,
        _ => return None,
    })
}
/// Whether hovering sets WIN_STATE_HILITED: a MOUSETRACK window whose gadget input
/// sets it on GWM_MOUSE_ENTERING. Static text, progress bars and user windows ignore
/// the mouse (GadgetStaticTextInput, GameWinDefaultInput), so they never hilite.
pub fn hilites(w: &Window) -> bool {
    const HOVERED: [&str; 8] = [
        "PUSHBUTTON",
        "CHECKBOX",
        "RADIOBUTTON",
        "COMBOBOX",
        "HORZSLIDER",
        "VERTSLIDER",
        "SCROLLLISTBOX",
        "ENTRYFIELD",
    ];
    w.style.iter().any(|s| s == "MOUSETRACK") && HOVERED.contains(&w.kind.as_str())
}
/// The window's default draw function for its type and `IMAGE` status.
pub fn draw_window(c: &mut Canvas, hud: &Skin, w: &Window, look: &Look) {
    let at = look.rect.unwrap_or_else(|| rect(w));
    let state = if !w.has("ENABLED") || look.disabled {
        State::Disabled
    } else if hilites(w) && hud.hot(at) {
        State::Hilite
    } else {
        State::Enabled
    };
    // WIN_STATE_SELECTED: the left button went down on the hilited window.
    let selected = state == State::Hilite && hud.held.is_some_and(|p| inside(p, at));
    let data = match state {
        State::Enabled => &w.enabled,
        State::Disabled => &w.disabled,
        State::Hilite => &w.hilite,
    };
    let entry = |i: usize| data.get(i).cloned().unwrap_or_default();
    let image = |i: usize| entry(i).image.and_then(|n| hud.art(&n));
    let text = look
        .text
        .clone()
        .or_else(|| w.text.as_deref().map(|t| bar_label(hud.bar, t).to_owned()));
    let text_colors = |i: usize| {
        look.colors
            .unwrap_or([w.text_colors[i], w.text_colors[i + 1]])
    };
    if w.draw == "W3DCommandBarHelpPopupDraw" {
        help_popup(c, hud, at);
        return;
    }
    match gadget_draw(w) {
        // W3DGadgetProgressBarDraw: the background box, then GadgetProgressBarSetProgress's
        // whole percent of the width in the bar colors, lit white along its top and
        // light gray down its left.
        Some(Gadget::ProgressBar) => {
            let (back, mut bar) = (entry(0), entry(4));
            if let Some(color) = look.bar_color {
                bar.color = color;
            }
            box_and_border(c, at, back.color, back.border);
            let progress = (look.value * 100.0) as i32;
            let [px, py] = crate::text::pixel();
            let [x, y, width, height] = at;
            let length = ((width / px).round() as i32 * progress / 100) as f32;
            if progress != 0 && bar.border[3] > 0 && length > 1.0 {
                box_and_border(c, [x, y, length * px, height], [0; 4], bar.border);
            }
            let fill = length - 2.0;
            if progress != 0 && bar.color[3] > 0 && fill > 1.0 {
                let inner = [x + px, y + py, fill * px, height - 2.0 * py];
                c.fill(inner, rgba(bar.color));
                c.fill([inner[0], inner[1], inner[2], py], [1.0; 4]);
                c.fill(
                    [inner[0], inner[1], px, inner[3]],
                    rgba([200, 200, 200, 255]),
                );
            }
        }
        Some(Gadget::ProgressBarImage) => {
            let mut images = [0, 1, 2, 5, 6].map(image);
            if let Some(fill) = look.bar_image.as_deref().and_then(|n| hud.art(n)) {
                images[4] = Some(fill);
            }
            progress_image(c, at, images, (look.value * 100.0) as i32);
        }
        Some(Gadget::PushButton) => {
            let pair = match state {
                State::Enabled => 0,
                State::Disabled => 2,
                State::Hilite => 4,
            };
            if !w.has("IMAGE") {
                let e = entry(usize::from(selected));
                box_and_border(c, at, e.color, e.border);
            } else if w.enabled.get(5).is_some_and(|d| d.image.is_some()) {
                // W3DGadgetPushButtonImageDrawThree: the ends at their pixel widths
                // and the middle repeated between them, the last piece clipped.
                let [l, m, r] = if selected { [1, 3, 4] } else { [0, 5, 6] };
                if let (Some(left), Some(middle), Some(right)) = (image(l), image(m), image(r)) {
                    three_piece(c, at, [left, middle, right]);
                }
            } else if let Some(name) = &look.image {
                if let Some(region) = hud.art(name) {
                    c.image(at, region.uv, [1.0; 3]);
                }
            } else {
                // W3DGadgetPushButtonImageDrawOne: the state's own image, or the
                // hilite-selected one while an enabled button is held.
                let one = match (state, selected) {
                    (State::Enabled, true) => w.hilite.get(1),
                    (_, selected) => data.get(usize::from(selected)),
                };
                if let Some(region) = one
                    .and_then(|d| d.image.as_deref())
                    .and_then(|n| hud.art(n))
                {
                    c.image(at, region.uv, [1.0; 3]);
                }
            }
            if let Some(text) = text.filter(|t| !t.is_empty()) {
                // drawButtonText: centered on the button.
                let font = bar_font(hud.bar, w);
                let x = at[0] + at[2] / 2.0 - crate::text::width(&font, &text) / 2.0;
                let y = at[1] + at[3] / 2.0 - crate::text::height(&font) / 2.0;
                c.text_dropped(x, y, &font, &text, text_colors(pair).map(rgba));
            }
        }
        Some(Gadget::StaticText) => {
            let e = entry(0);
            if w.has("IMAGE") {
                if let Some(region) = image(0) {
                    c.image(at, region.uv, [1.0; 3]);
                }
            } else {
                box_and_border(c, at, e.color, e.border);
            }
            let pair = if state == State::Disabled { 2 } else { 0 };
            if let Some(text) = text {
                static_text(c, hud.bar, w, at, &text, text_colors(pair));
            }
        }
        Some(Gadget::HorzSlider) => slider(c, hud, w, at, state, look.value),
        Some(Gadget::CheckBox) => {
            // W3DGadgetCheckBoxImageDraw: the state's unchecked (1) or checked (2)
            // image in a square three window pixels inside the height, then
            // drawCheckBoxText from one height in, vertically centered.
            let [px, py] = crate::text::pixel();
            let side = at[3] / py - 6.0;
            if let Some(region) = image(if look.checked { 2 } else { 1 }) {
                c.image(
                    [at[0], at[1] + 3.0 * py, side * px, side * py],
                    region.uv,
                    [1.0; 3],
                );
            }
            let pair = match state {
                State::Enabled => 0,
                State::Disabled => 2,
                State::Hilite => 4,
            };
            if let Some(text) = text.filter(|t| !t.is_empty()) {
                let font = bar_font(hud.bar, w);
                let x = at[0] + at[3] / py * px;
                let y = at[1] + at[3] / 2.0 - crate::text::height(&font) / 2.0;
                c.text_dropped(x, y, &font, &text, text_colors(pair).map(rgba));
            }
        }
        _ => {
            // W3DGameWinDefaultDraw.
            if w.has("IMAGE") {
                let set = look.image.as_deref().and_then(|n| hud.art(n));
                if let Some(region) = set.or_else(|| image(0)) {
                    c.image(at, region.uv, [1.0; 3]);
                }
            } else {
                let e = entry(0);
                box_and_border(c, at, e.color, e.border);
            }
        }
    }
}
/// `W3DCommandBarHelpPopupDraw`: Helpbox-top at the top and Helpbox-bottom at the
/// bottom at their pixel heights, Helpbox-middle repeated between them with the last
/// piece clipped; a window too short for a middle stacks the top on the bottom.
fn help_popup(c: &mut Canvas, hud: &Skin, [x, y, w, h]: [f32; 4]) {
    let (Some(top), Some(bottom), Some(middle)) = (
        hud.art("Helpbox-top"),
        hud.art("Helpbox-bottom"),
        hud.art("Helpbox-middle"),
    ) else {
        return;
    };
    let [_, py] = crate::text::pixel();
    let [th, bh, mh] = [top, bottom, middle].map(|r| r.size[1] * py);
    let bottom_y = y + h - bh;
    if h - th - bh <= 0.0 {
        c.image([x, bottom_y, w, bh], bottom.uv, [1.0; 3]);
        c.image([x, bottom_y - th, w, th], top.uv, [1.0; 3]);
        return;
    }
    let mut start = y + th;
    while start + mh <= bottom_y {
        c.image([x, start, w, mh], middle.uv, [1.0; 3]);
        start += mh;
    }
    if bottom_y > start {
        let [u0, v0, u1, v1] = middle.uv;
        let cut = (bottom_y - start) / mh;
        c.image(
            [x, start, w, bottom_y - start],
            [u0, v0, u1, v0 + (v1 - v0) * cut],
            [1.0; 3],
        );
    }
    c.image([x, bottom_y, w, bh], bottom.uv, [1.0; 3]);
    c.image([x, y, w, th], top.uv, [1.0; 3]);
}
/// `W3DGadgetPushButtonImageDrawThree`: images keep their pixel widths at any display
/// size while the window stretches.
pub fn three_piece(c: &mut Canvas, [x, y, w, h]: [f32; 4], [left, middle, right]: [Region; 3]) {
    let [px, _] = crate::text::pixel();
    let [lw, mw, rw] = [left, middle, right].map(|r| r.size[0] * px);
    let (left_end, right_start) = (x + lw, x + w - rw);
    if right_start - left_end <= 0.0 {
        c.image([x, y, w / 2.0, h], left.uv, [1.0; 3]);
        c.image([x + w / 2.0, y, w / 2.0, h], right.uv, [1.0; 3]);
        return;
    }
    let mut start = left_end;
    while start + mw <= right_start {
        c.image([start, y, mw, h], middle.uv, [1.0; 3]);
        start += mw;
    }
    if right_start > start {
        let [u0, v0, u1, v1] = middle.uv;
        let cut = (right_start - start) / mw;
        c.image(
            [start, y, right_start - start, h],
            [u0, v0, u0 + (u1 - u0) * cut, v1],
            [1.0; 3],
        );
    }
    c.image([x, y, lw, h], left.uv, [1.0; 3]);
    c.image([right_start, y, rw, h], right.uv, [1.0; 3]);
}
/// `W3DGadgetProgressBarImageDraw` (stock layouts have no image offset) from the
/// state's left, right and center images and its bar's right and center: the center
/// repeated between the ends with the last piece clipped, then the ends; the bar is
/// inset 10 pixels across and 5 down and up, its whole center pieces cover the
/// progress percent of the inset width, and right pieces fill the count of center
/// pieces the inset width holds.
fn progress_image(
    c: &mut Canvas,
    [x, y, w, h]: [f32; 4],
    images: [Option<Region>; 5],
    progress: i32,
) {
    let [
        Some(left),
        Some(right),
        Some(center),
        Some(bar_right),
        Some(bar_center),
    ] = images
    else {
        return;
    };
    let [px, py] = crate::text::pixel();
    let width = |r: Region| r.size[0] as i32;
    let left_end = x + width(left) as f32 * px;
    let right_start = x + w - width(right) as f32 * px;
    let cw = width(center).max(1);
    let mut start = left_end;
    for _ in 0..((right_start - left_end) / px).round() as i32 / cw {
        c.image([start, y, cw as f32 * px, h], center.uv, [1.0; 3]);
        start += cw as f32 * px;
    }
    if right_start > start {
        let [u0, v0, u1, v1] = center.uv;
        let cut = (right_start - start) / (cw as f32 * px);
        c.image(
            [start, y, right_start - start, h],
            [u0, v0, u0 + (u1 - u0) * cut, v1],
            [1.0; 3],
        );
    }
    c.image([x, y, left_end - x, h], left.uv, [1.0; 3]);
    c.image(
        [right_start, y, width(right) as f32 * px, h],
        right.uv,
        [1.0; 3],
    );
    let inset = (w / px).round() as i32 - 20;
    let bw = width(bar_center).max(1);
    let pieces = inset * progress / 100 / bw;
    let (top, height) = (y + 5.0 * py, h - 10.0 * py);
    let mut start = x + 10.0 * px;
    for _ in 0..pieces {
        c.image(
            [start, top, bw as f32 * px, height],
            bar_center.uv,
            [1.0; 3],
        );
        start += bw as f32 * px;
    }
    for _ in 0..inset / bw - pieces {
        let rw = width(bar_right) as f32 * px;
        c.image([start, top, rw, height], bar_right.uv, [1.0; 3]);
        start += rw;
    }
}
/// `drawStaticTextText`: wrapped at the width less 10 pixels, centered or at the
/// 7 pixel left margin, and centered vertically.
pub fn static_text(
    c: &mut Canvas,
    bar: &rgenerals_scenario::templates::ControlBar,
    w: &Window,
    [x, y, width, height]: [f32; 4],
    text: &str,
    colors: [[u8; 4]; 2],
) {
    let font = bar_font(bar, w);
    let [px, _] = crate::text::pixel();
    let lines = crate::text::wrap(&font, text, width - 10.0 * px);
    let line = crate::text::height(&font);
    let top = y + height / 2.0 - lines.len() as f32 * line / 2.0;
    for (row, l) in lines.iter().enumerate() {
        let left = if w.centered {
            x + width / 2.0 - crate::text::width(&font, l) / 2.0
        } else {
            x + 7.0 * px
        };
        c.text_dropped(left, top + row as f32 * line, &font, l, colors.map(rgba));
    }
}
/// `W3DGadgetHorizontalSliderImageDraw`: square boxes of the fill image's width times
/// the display scale, two pixels apart and centered, filled up to the position, over
/// a row of hilite boxes while moused over.
fn slider(c: &mut Canvas, hud: &Skin, w: &Window, at: [f32; 4], state: State, value: f32) {
    let image = |data: &[rgenerals_assets::wnd::DrawData], i: usize| {
        data.get(i)
            .and_then(|d| d.image.as_deref())
            .and_then(|n| hud.art(n))
    };
    let (Some(fill), Some(blank)) = (image(&w.disabled, 0), image(&w.disabled, 1)) else {
        return;
    };
    let [px, py] = crate::text::pixel();
    let [sx, sy] = [1.0 / px, 1.0 / py];
    let [mut ox, oy] = [(at[0] * sx).round(), (at[1] * sy).round()];
    let size = (at[2] * sx).round();
    let boxed = (fill.size[0] * sx).floor();
    let pad = 2.0;
    let max_selected = ox + (value * size).floor();
    let (mut start, mut end, mut boxes, mut selected) = (ox, ox + boxed, 0, 0);
    while end < ox + size {
        if start <= max_selected && value > 0.0 {
            selected += 1;
        }
        start = end + pad;
        end = start + boxed;
        boxes += 1;
    }
    ox += ((size - (end - ox - boxed)) / 2.0).floor();
    let to_canvas = |[x, y, w, h]: [f32; 4]| [x * px, y * py, w * px, h * py];
    if state == State::Hilite
        && let Some(hilite) = image(&w.hilite, 0)
    {
        let [hx, hy] = [-((boxed + pad) / 2.0).floor(), (boxed / 3.0).floor()];
        for i in 0..=boxes {
            let x = ox + hx + i as f32 * (boxed + pad);
            let rect = to_canvas([x, oy + hy, boxed + pad, boxed + pad]);
            c.image(rect, hilite.uv, [1.0; 3]);
        }
    }
    for i in 0..boxes {
        let square = if i < selected { fill } else { blank };
        let rect = to_canvas([ox + i as f32 * (boxed + pad), oy, boxed, boxed]);
        c.image(rect, square.uv, [1.0; 3]);
    }
}
/// QuitMenu.wnd (the skirmish `fullQuitMenuLayout`): Save/Load, Options, Restart,
/// Exit and Return to Game; a replay's QuitNoSave.wnd has no Save/Load. With the
/// game's input disabled Save/Load and Options are disabled.
fn quit_menu(c: &mut Canvas, hud: &Hud) {
    let skin = hud.skin();
    let windows = hud.transitions.map(|(_, w)| w);
    draw_layout_with(
        c,
        skin.bar,
        hud.quit_prefix,
        |w| {
            windows
                .and_then(|o| o.hidden.get(&w.name).copied())
                .unwrap_or_else(|| w.has("HIDDEN"))
        },
        |c, name, w| {
            // A multiplayer game's Restart reads Surrender (InitQuitMenu); a
            // mission's (neither skirmish nor replay) Restart and Exit read
            // RestartMission and ExitMission.
            let mission = hud.quit_prefix == QUIT
                && hud
                    .player
                    .world
                    .core()
                    .players()
                    .is_some_and(|r| r.single_player);
            let text = match name {
                "ButtonRestart" if hud.player.network.is_some() => Some("GUI:Surrender"),
                "ButtonRestart" if mission => Some("GUI:RestartMission"),
                "ButtonExit" if mission => Some("GUI:ExitMission"),
                _ => None,
            };
            let look = Look {
                disabled: matches!(name, "ButtonSaveLoad" | "ButtonOptions") && !hud.save_enabled,
                text: text.map(|t| label(hud.player, t).to_owned()),
                ..Look::default()
            };
            if !w.has("SEE_THRU") {
                draw_window(c, &skin, w, &look);
            }
            Some(())
        },
    );
    if let Some((handler, _)) = hud.transitions {
        handler.draw(c, &skin);
    }
}
pub fn quit_hit_test(
    player: &Playback,
    cursor: [f32; 2],
    prefix: &str,
    save_enabled: bool,
) -> Action {
    for (name, action) in [
        ("ButtonSaveLoad", Action::SaveLoad),
        ("ButtonOptions", Action::Options),
        ("ButtonRestart", Action::Restart),
        ("ButtonExit", Action::Exit),
        ("ButtonReturn", Action::Quit),
    ] {
        if !save_enabled && matches!(action, Action::SaveLoad | Action::Options) {
            continue;
        }
        if window(player, &format!("{prefix}{name}")).is_some_and(|w| inside(cursor, rect(w))) {
            return action;
        }
    }
    Action::Panel
}
/// One `PopulateInGameDiplomacyPopup` row: name, side, team and status, with the
/// player's color (the status green alive, red defeated).
pub struct DiplomacyRow {
    pub name: String,
    pub side: String,
    pub team: String,
    pub status: String,
    pub color: [f32; 3],
    pub alive: bool,
    pub observer: bool,
    /// The slot's player is still connected (`isPlayerConnected`; always for a
    /// skirmish or an AI); a gone player reads GUI:PlayerGone/PlayerObserverGone.
    pub in_game: bool,
    /// The slot's ButtonMute/ButtonUnMute: Some(muted) for another connected human
    /// of a network game.
    pub mute: Option<(usize, bool)>,
}
/// The occupied skirmish slots in order. An AI slot is named by its difficulty; a
/// slot's team is its lobby team plus one (`Team:0` none, `Team:AI` a teamless AI).
pub fn diplomacy_rows(player: &Playback) -> Vec<DiplomacyRow> {
    let core = player.world.core();
    let Some(registry) = core.players() else {
        return vec![];
    };
    let bar = &player.control_bar;
    let mut slots: Vec<_> = registry
        .players
        .iter()
        // The replay observer PlayerList adds holds no game slot.
        .filter(|p| p.start_index.is_some() && p.key != "ReplayObserver")
        .collect();
    slots.sort_by_key(|p| p.id);
    slots
        .into_iter()
        .map(|p| {
            let ai = p.kind == rgenerals_sim::players::Kind::Computer;
            let name = slot_name(bar, p);
            // hasSinglePlayerBeenDefeated holds for an observer, whose status is
            // GUI:PlayerObserver.
            let observer = p.is_observer();
            let alive = !core.player_defeated(p.id) && !observer;
            // A network human slot is in the game while its connection lasts; a
            // skirmish's human and every AI always are.
            let in_game = ai
                || player
                    .network
                    .as_ref()
                    .is_none_or(|n| n.peer.connected(p.id as usize - 1));
            // The slot's `Team:%d` (team + 1), Team:AI for a teamless AI.
            let seat = player.seats.iter().find(|s| s.player == p.id);
            // A LAN game's slot `i` plays as player `i + 1`.
            let slot = p.id as usize - 1;
            let mute = player
                .network
                .as_ref()
                .filter(|n| {
                    !ai && Some(p.id) != player.local
                        && slot < player.muted.len()
                        && n.peer.connected(slot)
                })
                .map(|_| (slot, player.muted[slot]));
            let team = match seat.map(|s| s.team) {
                Some(Some(t)) => format!("Team:{}", t + 1),
                _ if ai => "Team:AI".to_owned(),
                _ => "Team:0".to_owned(),
            };
            DiplomacyRow {
                name,
                side: bar
                    .faction_names
                    .get(&p.faction)
                    .cloned()
                    .unwrap_or_else(|| p.faction.clone()),
                team: label(player, &team).to_owned(),
                status: label(
                    player,
                    match (in_game, alive, observer) {
                        (false, _, true) => "GUI:PlayerObserverGone",
                        (false, _, false) => "GUI:PlayerGone",
                        (true, true, _) => "GUI:PlayerAlive",
                        (true, false, true) => "GUI:PlayerObserver",
                        (true, false, false) => "GUI:PlayerDead",
                    },
                )
                .to_owned(),
                color: crate::presentation::house(player, p.id),
                alive,
                observer,
                in_game,
                mute,
            }
        })
        .collect()
}
/// A skirmish slot's name (`GameSlot::getName`): an AI's difficulty, else the
/// lobby's player name, else the scenario's.
fn slot_name(
    bar: &rgenerals_scenario::templates::ControlBar,
    p: &rgenerals_sim::players::Player,
) -> String {
    if p.kind != rgenerals_sim::players::Kind::Computer {
        return p.display_name.clone().unwrap_or_else(|| p.name.clone());
    }
    let key = match p.difficulty {
        rgenerals_sim::scripts::Difficulty::Easy => "GUI:EasyAI",
        rgenerals_sim::scripts::Difficulty::Normal => "GUI:MediumAI",
        rgenerals_sim::scripts::Difficulty::Hard => "GUI:HardAI",
    };
    crate::ingame::text(bar, key).to_owned()
}
/// `Player::getPlayerDisplayName` of a skirmish slot's player.
pub(crate) fn player_name(
    core: &rgenerals_sim::objects::World,
    bar: &rgenerals_scenario::templates::ControlBar,
    id: u32,
) -> Option<String> {
    let p = core.players()?.player(id)?;
    p.start_index.is_some().then(|| slot_name(bar, p))
}
/// The in-game mission briefing history (`UpdateDiplomacyBriefingText`): the labels
/// of the scripts' military subtitles and popup messages in the order they came,
/// each once, empty ones skipped. It belongs to the game, so a loaded save keeps it.
pub fn briefing_history(ui: &[(u32, rgenerals_sim::scripts::UiRequest)]) -> Vec<&str> {
    let mut labels: Vec<&str> = vec![];
    for (_, request) in ui {
        let label = match request {
            rgenerals_sim::scripts::UiRequest::Caption { label, .. }
            | rgenerals_sim::scripts::UiRequest::Popup { label, .. } => label.as_str(),
            _ => continue,
        };
        if !label.is_empty() && !labels.contains(&label) {
            labels.push(label);
        }
    }
    labels
}
/// Diplomacy.wnd (`ShowDiplomacy`). A multiplayer or skirmish game shows the in-game
/// page: the column titles and a row per slot. Mute buttons stay hidden (the local
/// player and AI players cannot be muted); the buddy page is not ported. A
/// single-player game (`RecorderClass::isMultiplayer` false) shows the solo page
/// instead: ListboxSolo's briefing history, each entry word wrapped in
/// `getMessageColor` by its index and the list kept scrolled to its end as entries
/// arrive (AUTOSCROLL).
fn diplomacy(c: &mut Canvas, hud: &Hud) {
    let core = hud.player.world.core();
    let solo = core.players().is_some_and(|r| r.single_player);
    let rows = if solo {
        vec![]
    } else {
        diplomacy_rows(hud.player)
    };
    let black = [0, 0, 0, 255];
    let skin = hud.skin();
    let bar = skin.bar;
    draw_layout_with(
        c,
        bar,
        DIPLOMACY,
        |w| {
            let name = w.name.strip_prefix(DIPLOMACY).unwrap_or_default();
            match name {
                "SoloParent" => !solo,
                "InGameParent" => solo,
                // Without GameSpy both page buttons and the buddy page hide.
                "BuddiesParent" | "RadioButtonInGame" | "RadioButtonBuddies" => true,
                _ => {
                    // The mute buttons show for the rows that offer them.
                    let mute = |prefix: &str| {
                        let row = name.strip_prefix(prefix)?.parse::<usize>().ok()?;
                        Some(rows.get(row).and_then(|r| r.mute).map(|(_, m)| m))
                    };
                    match (mute("ButtonMute"), mute("ButtonUnMute")) {
                        (Some(muted), _) => muted != Some(false),
                        (_, Some(muted)) => muted != Some(true),
                        _ => w.has("HIDDEN"),
                    }
                }
            }
        },
        |c, name, w| {
            if name == "ListboxSolo" {
                let (_, lines) = solo_list(hud.player)?;
                crate::saveload::draw_list(c, &skin, w, &lines, None, &hud.solo, false);
                return Some(());
            }
            let mut look = Look::default();
            for column in ["Player", "Side", "Team", "Status"] {
                let Some(i) = name
                    .strip_prefix("StaticText")
                    .and_then(|n| n.strip_prefix(column))
                    .and_then(|n| n.parse::<usize>().ok())
                else {
                    continue;
                };
                let row = rows.get(i)?;
                let color = match column {
                    "Status" if !row.in_game && row.observer => [196, 196, 196, 255],
                    "Status" if !row.in_game => [196, 0, 0, 255],
                    "Status" if row.alive => [0, 255, 0, 255],
                    "Status" if row.observer => [255; 4],
                    "Status" => [255, 0, 0, 255],
                    _ => {
                        let [r, g, b] = row.color.map(|v| (v * 255.0).round() as u8);
                        [r, g, b, 255]
                    }
                };
                let text = match column {
                    "Player" => &row.name,
                    "Side" => &row.side,
                    "Team" => &row.team,
                    _ => &row.status,
                };
                look = Look {
                    text: Some(text.clone()),
                    colors: Some([color, black]),
                    ..Look::default()
                };
            }
            if !w.has("SEE_THRU") {
                draw_window(c, &skin, w, &look);
            }
            Some(())
        },
    );
}
/// ListboxSolo's layout and rows: the briefing history (`UpdateDiplomacyBriefingText`),
/// each entry word wrapped in `getMessageColor` of its index.
pub fn solo_list(
    player: &Playback,
) -> Option<(crate::listbox::Geometry, Vec<crate::saveload::Row>)> {
    let w = window(player, &format!("{DIPLOMACY}ListboxSolo"))?;
    let bar = &player.control_bar;
    let font = bar_font(bar, w);
    let width = rect(w)[2] - crate::listbox::WIDTH - 5.0;
    let colors = bar.in_game_ui.message_colors;
    let mut lines: Vec<crate::saveload::Row> = vec![];
    let core = player.world.core();
    let ui = core.script_engine().map_or(&[][..], |e| &e.ui[..]);
    for (i, label) in briefing_history(ui).into_iter().enumerate() {
        let text = bar_label(bar, label);
        for line in crate::text::wrap(&font, text, width) {
            lines.push((vec![line], colors[i % 2]));
        }
    }
    Some((crate::saveload::geometry(bar, w, lines.len()), lines))
}
/// Diplomacy's ButtonHide closes it; the rest of its parent keeps clicks.
pub fn diplomacy_hit_test(player: &Playback, cursor: [f32; 2]) -> Option<Action> {
    if window(player, &format!("{DIPLOMACY}ButtonHide")).is_some_and(|w| inside(cursor, rect(w))) {
        return Some(Action::Diplomacy);
    }
    // ButtonMute/ButtonUnMute: GameSlot::mute for the row's slot.
    for (i, row) in diplomacy_rows(player).iter().enumerate() {
        let Some((slot, muted)) = row.mute else {
            continue;
        };
        let button = if muted { "ButtonUnMute" } else { "ButtonMute" };
        if window(player, &format!("{DIPLOMACY}{button}{i}"))
            .is_some_and(|w| inside(cursor, rect(w)))
        {
            return Some(Action::Mute(slot, !muted));
        }
    }
    window(player, &format!("{DIPLOMACY}Parent"))
        .is_some_and(|w| inside(cursor, rect(w)))
        .then_some(Action::Panel)
}
/// OptionsMenu slider positions and labels come from the installed WND, in SFX,
/// voice, music order, matching Audio's preferences.
pub const OPTIONS: &str = "OptionsMenu.wnd:";
/// The volume sliders, then the scroll speed's.
const SLIDERS: [&str; 7] = [
    "SliderSFXVolume",
    "SliderVoiceVolume",
    "SliderMusicVolume",
    "SliderScrollSpeed",
    "SliderGamma",
    "LowResSlider",
    "ParticleCapSlider",
];
/// The first advanced display options slider and check box.
const ADVANCED_SLIDERS: usize = 5;
const ADVANCED_CHECKS: usize = 3;
/// OptionsMenu.wnd's WinAdvancedDisplayOptions (`showAdvancedOptions`).
const ADVANCED: &str = "WinAdvancedDisplayOptions";
/// The video panel's combo boxes and the network panel's LAN address.
const COMBOS: [&str; 4] = [
    "ComboBoxDetail",
    "ComboBoxResolution",
    "ComboBoxAntiAliasing",
    "ComboBoxIP",
];
/// The network panel's online-only windows (GameSpy's address, NAT and proxy).
const ONLINE_OPTIONS: [&str; 6] = [
    "StaticTextOnlineIpAddresses",
    "ButtonFirewallRefresh",
    "StaticTextHTTPProxy",
    "StaticTextFirewallPortOverride",
    "CheckSendDelay",
    "ComboBoxOnlineIP",
];
/// SliderScrollSpeed's SLIDERDATA MINVALUE and MAXVALUE: the scroll factor in percent.
const SCROLL_RANGE: [f32; 2] = [10.0, 145.0];
pub fn volume_at(
    bar: &rgenerals_scenario::templates::ControlBar,
    index: usize,
    cursor: [f32; 2],
) -> Option<f32> {
    let w = bar_window(bar, &format!("{OPTIONS}{}", SLIDERS.get(index)?))?;
    let [x, _, width, _] = rect(w);
    Some(((cursor[0] - x) / width).clamp(0.0, 1.0))
}
/// The ScrollParent check boxes the game client applies, in `Controls` order, then the
/// advanced display options'.
const CHECKS: [&str; 14] = [
    "CheckAlternateMouse",
    "Retaliation",
    "CheckDoubleClickAttackMove",
    "Check3DShadows",
    "Check2DShadows",
    "CheckCloudShadows",
    "CheckGroundLighting",
    "CheckSmoothWater",
    "CheckExtraAnimations",
    "CheckNoDynamicLOD",
    "CheckUnlockFPS",
    "CheckHeatEffects",
    "CheckBehindBuilding",
    "CheckShowProps",
];
/// `OptionsMenu`'s mouse mode check boxes (`saveOptions`): the alternate mouse setup,
/// retaliation and double click guard, with `setDefaults`' values.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Controls {
    pub alternate_mouse: bool,
    pub retaliation: bool,
    pub double_click_guard: bool,
    /// `m_keyboardScrollFactor` (Options.ini ScrollFactor), from SliderScrollSpeed's
    /// position in percent; GlobalData's KeyboardDefaultScrollSpeedFactor by default.
    pub scroll_factor: f32,
}
impl Default for Controls {
    fn default() -> Self {
        Self {
            alternate_mouse: false,
            retaliation: true,
            double_click_guard: false,
            scroll_factor: 0.5,
        }
    }
}
impl Controls {
    pub fn get(&self, index: usize) -> bool {
        [
            self.alternate_mouse,
            self.retaliation,
            self.double_click_guard,
        ][index]
    }
    pub fn toggle(&mut self, index: usize) {
        let flag = match index {
            0 => &mut self.alternate_mouse,
            1 => &mut self.retaliation,
            _ => &mut self.double_click_guard,
        };
        *flag = !*flag;
    }
}
/// The options menu's values while it is open: SFX, voice and music volume, the
/// mouse check boxes and scroll speed, and the video panel with its advanced display
/// options.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Options {
    pub volumes: [f32; 3],
    pub controls: Controls,
    /// The saved display options; gamma and anti-aliasing change here directly.
    pub display: crate::display::Display,
    /// ComboBoxDetail's entry.
    pub detail: crate::display::Detail,
    /// The advanced display options' gadgets (`OptionsMenuInit` fills them from
    /// GlobalData).
    pub advanced: crate::display::Settings,
    pub advanced_shown: bool,
    /// The open combo box, by position in `COMBOS`.
    pub dropped: Option<usize>,
    /// In a game rather than the shell, the detail and resolution combo boxes are
    /// disabled (`OptionsMenuInit`).
    pub in_game: bool,
    /// ComboBoxResolution's one mode: the window's size.
    pub resolution: [u32; 2],
    /// ComboBoxIP's entries (`IPEnumeration`) and selected row.
    pub lan_ips: Vec<std::net::Ipv4Addr>,
    pub lan_ip: usize,
    /// GlobalData's `m_useFpsLimit`: saveOptions leaves the unlock-FPS box unread,
    /// and setDefaults shows this again.
    fps_limit: bool,
}
impl Options {
    /// `OptionsMenuInit` over the saved options.
    pub fn new(
        volumes: [f32; 3],
        controls: Controls,
        display: crate::display::Display,
        presets: &crate::display::Presets,
        in_game: bool,
        resolution: [u32; 2],
    ) -> Self {
        Options {
            volumes,
            controls,
            display,
            detail: display.detail,
            advanced: display.settings(presets),
            advanced_shown: false,
            dropped: None,
            in_game,
            resolution,
            lan_ips: vec![],
            lan_ip: 0,
            fps_limit: display.settings(presets).fps_limit,
        }
    }
    /// `OptionsMenuInit`'s ComboBoxIP: the saved LAN address's row, else the first.
    pub fn with_lan_ips(mut self, ips: Vec<std::net::Ipv4Addr>, saved: &str) -> Self {
        self.lan_ip = ips
            .iter()
            .position(|ip| ip.to_string() == saved)
            .unwrap_or(0);
        self.lan_ips = ips;
        self
    }
    /// `saveOptions`' LAN address (`setLANIPAddress`): the selected row, if any.
    pub fn accepted_lan_ip(&self) -> Option<std::net::Ipv4Addr> {
        self.lan_ips.get(self.lan_ip).copied()
    }
    /// `setDefaults`: the volumes and mouse options; outside a game also the
    /// recommended detail level (High) and its settings; gamma to the middle.
    pub fn defaults(
        &mut self,
        volumes: [f32; 3],
        scroll_factor: f32,
        presets: &crate::display::Presets,
    ) {
        self.volumes = volumes;
        self.controls = Controls {
            scroll_factor,
            ..Controls::default()
        };
        self.display.gamma = (crate::display::GAMMA_RANGE[0] + crate::display::GAMMA_RANGE[1]) / 2;
        if !self.in_game {
            self.detail = crate::display::Detail::High;
            let high = crate::display::Display {
                detail: crate::display::Detail::High,
                behind_building: self.advanced.behind_building,
                ..self.display
            };
            self.advanced = crate::display::Settings {
                fps_limit: self.fps_limit,
                ..high.settings(presets)
            };
        }
    }
    /// A slider's thumb position as a fraction of its track.
    pub fn slider(&self, index: usize) -> f32 {
        let fraction =
            |v: i32, [lo, hi]: [i32; 2]| ((v - lo) as f32 / (hi - lo) as f32).clamp(0.0, 1.0);
        match index {
            0..3 => self.volumes[index],
            3 => {
                let percent = (self.controls.scroll_factor * 100.0).trunc();
                ((percent - SCROLL_RANGE[0]) / (SCROLL_RANGE[1] - SCROLL_RANGE[0])).clamp(0.0, 1.0)
            }
            4 => fraction(self.display.gamma, crate::display::GAMMA_RANGE),
            5 => fraction(
                2 - self.advanced.texture_reduction,
                crate::display::TEXTURE_RANGE,
            ),
            _ => fraction(self.advanced.max_particles, crate::display::PARTICLE_RANGE),
        }
    }
    /// A slider dragged to a fraction of its track: a volume, or a whole position
    /// (the scroll speed in percent, `saveOptions`' `val / 100`; gamma; the texture
    /// resolution, `2 - val` reduction; the particle cap).
    pub fn set_slider(&mut self, index: usize, value: f32) {
        let position = |[lo, hi]: [i32; 2]| lo + (value * (hi - lo) as f32).round() as i32;
        match index {
            0..3 => self.volumes[index] = value,
            3 => {
                let [lo, hi] = SCROLL_RANGE;
                self.controls.scroll_factor = (lo + value * (hi - lo)).round() / 100.0;
            }
            4 => self.display.gamma = position(crate::display::GAMMA_RANGE),
            5 => self.advanced.texture_reduction = 2 - position(crate::display::TEXTURE_RANGE),
            _ => self.advanced.max_particles = position(crate::display::PARTICLE_RANGE),
        }
    }
    /// A check box's state, by position in `CHECKS`.
    pub fn checked(&self, index: usize) -> bool {
        let a = &self.advanced;
        match index {
            0..ADVANCED_CHECKS => self.controls.get(index),
            3 => a.shadow_volumes,
            4 => a.shadow_decals,
            5 => a.cloud_map,
            6 => a.light_map,
            7 => a.soft_water,
            8 => !a.draw_module_lod,
            9 => !a.dynamic_lod,
            10 => !a.fps_limit,
            11 => a.heat_effects,
            12 => a.behind_building,
            _ => a.trees,
        }
    }
    pub fn toggle(&mut self, index: usize) {
        let a = &mut self.advanced;
        let flag = match index {
            0..ADVANCED_CHECKS => return self.controls.toggle(index),
            3 => &mut a.shadow_volumes,
            4 => &mut a.shadow_decals,
            5 => &mut a.cloud_map,
            6 => &mut a.light_map,
            7 => &mut a.soft_water,
            8 => &mut a.draw_module_lod,
            9 => &mut a.dynamic_lod,
            10 => &mut a.fps_limit,
            11 => &mut a.heat_effects,
            12 => &mut a.behind_building,
            _ => &mut a.trees,
        };
        *flag = !*flag;
    }
    /// A combo box's entries (label or text) and selected row.
    pub fn combo(
        &self,
        bar: &rgenerals_scenario::templates::ControlBar,
        index: usize,
    ) -> (Vec<String>, usize) {
        match index {
            0 => (
                crate::display::Detail::ALL
                    .iter()
                    .map(|d| bar_label(bar, d.label()).to_owned())
                    .collect(),
                self.detail as usize,
            ),
            1 => (
                vec![format!("{} x {}", self.resolution[0], self.resolution[1])],
                0,
            ),
            2 => (
                (0..crate::display::ALIASING_MODES)
                    .map(|i| bar_label(bar, &format!("GUI:AntiAliasing{i}")).to_owned())
                    .collect(),
                self.display.anti_aliasing.max(0) as usize,
            ),
            _ => (
                self.lan_ips.iter().map(|ip| ip.to_string()).collect(),
                self.lan_ip,
            ),
        }
    }
    /// Whether a combo box takes clicks (`winEnable`): in a game only the
    /// anti-aliasing one does.
    fn combo_enabled(&self, index: usize) -> bool {
        index == 2 || !self.in_game
    }
    /// The options menu's own actions: sliders, check boxes, combo boxes and the
    /// advanced window's buttons. Whether it was one.
    pub fn act(&mut self, action: Action) -> bool {
        match action {
            Action::Volume(index, value) => self.set_slider(index, value),
            Action::Check(index) => self.toggle(index),
            Action::Combo(index) => {
                self.dropped = (self.dropped != Some(index)).then_some(index);
            }
            Action::CloseCombo => self.dropped = None,
            // GCM_SELECTED: choosing Custom shows the advanced display options.
            Action::Pick(index, row) => {
                self.dropped = None;
                match index {
                    0 => {
                        self.detail = crate::display::Detail::ALL[row.min(3)];
                        if self.detail == crate::display::Detail::Custom {
                            self.advanced_shown = true;
                        }
                    }
                    2 => self.display.anti_aliasing = row as i32,
                    _ => self.lan_ip = row,
                }
            }
            Action::AdvancedAccept => self.advanced_shown = false,
            // cancelAdvancedOptions: the detail goes back to the current level.
            Action::AdvancedBack => {
                self.detail = self.display.detail;
                self.advanced_shown = false;
            }
            _ => return false,
        }
        true
    }
    /// `saveOptions`' display part: the detail level (a Custom one keeping the
    /// advanced gadgets' values), gamma and anti-aliasing.
    pub fn accepted_display(&self) -> crate::display::Display {
        let mut display = self.display;
        let advanced = crate::display::Settings {
            fps_limit: self.fps_limit,
            ..self.advanced
        };
        display.accept(self.detail, advanced);
        display
    }
}
/// The open combo box's list: its rectangle, row height and rows.
fn combo_list_rect(
    bar: &rgenerals_scenario::templates::ControlBar,
    w: &Window,
    rows: usize,
) -> ([f32; 4], f32) {
    let at = rect(w);
    let line = crate::text::height(&bar_font(bar, w)) + 2.0;
    (
        [at[0], at[1] + at[3], at[2], line * rows as f32 + 4.0],
        line,
    )
}
pub fn options_hit_test(
    bar: &rgenerals_scenario::templates::ControlBar,
    values: &Options,
    cursor: [f32; 2],
) -> Action {
    let at = |name: &str| bar_window(bar, &format!("{OPTIONS}{name}"));
    let hit = |name: &str| at(name).is_some_and(|w| inside(cursor, rect(w)));
    // A dropped list takes the next click: a row picks, anything else closes it.
    if let Some(i) = values.dropped {
        if let Some(w) = at(COMBOS[i]) {
            let rows = values.combo(bar, i).0.len();
            let (list, line) = combo_list_rect(bar, w, rows);
            if inside(cursor, list) {
                let row = ((cursor[1] - list[1] - 2.0) / line).floor().max(0.0) as usize;
                return Action::Pick(i, row.min(rows.saturating_sub(1)));
            }
        }
        return Action::CloseCombo;
    }
    // The advanced window is on top of the menu while it shows.
    let (sliders, checks) = if values.advanced_shown {
        for (name, action) in [
            ("ButtonAdvanceAccept", Action::AdvancedAccept),
            ("ButtonAdvanceBack", Action::AdvancedBack),
        ] {
            if hit(name) {
                return action;
            }
        }
        (
            ADVANCED_SLIDERS..SLIDERS.len(),
            ADVANCED_CHECKS..CHECKS.len(),
        )
    } else {
        (0..ADVANCED_SLIDERS, 0..ADVANCED_CHECKS)
    };
    for i in sliders {
        if hit(SLIDERS[i]) {
            return Action::Volume(i, volume_at(bar, i, cursor).unwrap_or(0.0));
        }
    }
    for i in checks {
        if hit(CHECKS[i]) {
            return Action::Check(i);
        }
    }
    if values.advanced_shown {
        return Action::Panel;
    }
    for (i, name) in COMBOS.iter().enumerate() {
        if values.combo_enabled(i) && hit(name) {
            return Action::Combo(i);
        }
    }
    for (name, action) in [
        ("ButtonAccept", Action::AcceptOptions),
        ("ButtonBack", Action::CancelOptions),
        ("ButtonDefaults", Action::DefaultOptions),
    ] {
        if hit(name) {
            return action;
        }
    }
    Action::Panel
}
/// The options menu's windows rgenerals shows: none of the network panel's online
/// windows, radio buttons, entries or unported check boxes; the advanced display
/// options only while shown.
pub fn options_shown(name: &str, w: &Window, values: &Options) -> bool {
    let check = CHECKS.iter().position(|c| *c == name);
    !(ONLINE_OPTIONS.contains(&name)
        || (name == ADVANCED && !values.advanced_shown)
        || matches!(w.kind.as_str(), "RADIOBUTTON" | "ENTRYFIELD")
        || (w.kind == "COMBOBOX" && !COMBOS.contains(&name))
        || (w.kind == "CHECKBOX" && check.is_none()))
}
/// `GameWindowManager::winProcessMouseEvent`'s tooltip window: from the layout's top
/// windows down, the topmost (last) shown child under `at` (`winPointInAnyChild`,
/// enabled or not), each at the rect `place` gives it (None: not shown).
pub fn window_under(
    bar: &rgenerals_scenario::templates::ControlBar,
    prefix: &str,
    hidden: impl Fn(&Window) -> bool,
    mut place: impl FnMut(&str, &Window) -> Option<[f32; 4]>,
    at: [f32; 2],
) -> Option<usize> {
    let windows = &bar.windows;
    let mut rects: Vec<Option<[f32; 4]>> = vec![None; windows.len()];
    for (i, w) in windows.iter().enumerate() {
        let Some(name) = w.name.strip_prefix(prefix) else {
            continue;
        };
        if hidden(w) || w.parent.is_some_and(|p| rects[p].is_none()) {
            continue;
        }
        rects[i] = place(name, w);
    }
    let mut under = None;
    while let Some(i) = (0..windows.len())
        .rev()
        .find(|&i| windows[i].parent == under && rects[i].is_some_and(|r| inside(at, r)))
    {
        under = Some(i);
    }
    under
}
pub fn options(c: &mut Canvas, skin: &Skin, values: &Options) {
    draw_layout_with(
        c,
        skin.bar,
        OPTIONS,
        |w| w.has("HIDDEN") && !w.name.ends_with(ADVANCED),
        |c, name, w| {
            if !options_shown(name, w, values) {
                return None;
            }
            if let Some(i) = COMBOS.iter().position(|n| *n == name) {
                let (entries, selected) = values.combo(skin.bar, i);
                let state = if !values.combo_enabled(i) {
                    1
                } else if skin.hot(rect(w)) {
                    2
                } else {
                    0
                };
                let entry = entries.get(selected).map(|t| (t.clone(), [255; 4], 0));
                crate::shell::combo_closed(
                    c,
                    skin,
                    w,
                    rect(w),
                    state,
                    entry.as_ref(),
                    values.dropped == Some(i),
                );
                return Some(());
            }
            let look = Look {
                value: SLIDERS
                    .iter()
                    .position(|s| *s == name)
                    .map_or(0.0, |i| values.slider(i)),
                checked: CHECKS
                    .iter()
                    .position(|c| *c == name)
                    .is_some_and(|i| values.checked(i)),
                disabled: values.advanced_shown && !is_advanced(skin.bar, w),
                text: (name == "LabelVersion").then(|| options_version(skin.bar)),
                ..Look::default()
            };
            if !w.has("SEE_THRU") {
                draw_window(c, skin, w, &look);
            }
            Some(())
        },
    );
    if let Some(i) = values.dropped
        && let Some(w) = bar_window(skin.bar, &format!("{OPTIONS}{}", COMBOS[i]))
    {
        options_combo_list(c, skin, w, values, i);
    }
}
/// OptionsMenuInit's LabelVersion: Version:Format2 of GetRegistryVersion's high and
/// low words, Zero Hour 1.04's registry Version 0x10004 (showFullVersion is off in
/// release builds).
pub fn options_version(bar: &rgenerals_scenario::templates::ControlBar) -> String {
    crate::ingame::format(
        bar_label(bar, "Version:Format2"),
        &[crate::ingame::Arg::Num(1.0), crate::ingame::Arg::Num(4.0)],
    )
}
/// Whether a window is the advanced display options window or inside it.
fn is_advanced(bar: &rgenerals_scenario::templates::ControlBar, w: &Window) -> bool {
    let mut at = Some(w);
    while let Some(w) = at {
        if w.name.ends_with(ADVANCED) {
            return true;
        }
        at = w.parent.and_then(|p| bar.windows.get(p));
    }
    false
}
/// The open combo box's drop-down list box: its rows in the window font over the list
/// box's fill and image, the selected row (or the one under the cursor) highlighted.
fn options_combo_list(c: &mut Canvas, skin: &Skin, w: &Window, values: &Options, index: usize) {
    let (entries, selected) = values.combo(skin.bar, index);
    let (list, line) = combo_list_rect(skin.bar, w, entries.len());
    let data = w.draw_data("COMBOBOXLISTBOXENABLED");
    if let Some(d) = data.first() {
        c.fill(list, rgba(d.color));
        c.open_rect(list, rgba(d.border));
    }
    if let Some(r) = data
        .first()
        .and_then(|d| d.image.as_deref())
        .and_then(|n| skin.art(n))
    {
        c.image(list, r.uv, [1.0; 3]);
    }
    let font = bar_font(skin.bar, w);
    let hot = inside(skin.cursor, list)
        .then(|| ((skin.cursor[1] - list[1] - 2.0) / line).floor() as usize);
    for (n, text) in entries.iter().enumerate() {
        let y = list[1] + 2.0 + n as f32 * line;
        let row = [list[0] + 1.0, y, list[2] - 2.0, line];
        let highlight = if hot == Some(n) {
            Some(w.draw_data("COMBOBOXLISTBOXHILITE"))
        } else if n == selected && hot.is_none() {
            Some(w.draw_data("COMBOBOXLISTBOXENABLED"))
        } else {
            None
        };
        if let Some(data) = highlight {
            let piece = |i: usize| {
                data.get(i)
                    .and_then(|d| d.image.as_deref())
                    .and_then(|n| skin.art(n))
            };
            if let (Some(l), Some(r), Some(m)) = (piece(1), piece(2), piece(3)) {
                three_piece(c, row, [l, m, r]);
            }
        }
        c.text_dropped(
            row[0] + 2.0,
            y + 1.0,
            &font,
            text,
            [[1.0; 4], [0.0, 0.0, 0.0, 1.0]],
        );
    }
}

/// The build tooltip's contents (`ControlBar::populateBuildTooltipLayout`).
pub(crate) struct Tooltip {
    pub name: String,
    pub cost: Option<String>,
    pub description: String,
}
pub(crate) fn slot_tooltip(player: &Playback, slot: &Slot, science: bool) -> Tooltip {
    let bar = &player.control_bar;
    let format = if science {
        "tooltip:sciencecost"
    } else {
        "tooltip:cost"
    };
    // populateBuildTooltipLayout: a purchase button shows its first science the player
    // lacks (else its last) with ScienceStore::getNameAndDescription.
    let text = science
        .then(|| {
            let core = player.world.core();
            let owned = |s: &String| player.local.is_some_and(|p| core.has_science(p, s));
            let sciences = &slot.button.sciences;
            sciences
                .iter()
                .find(|s| !owned(s))
                .or(sciences.last())
                .and_then(|s| bar.sciences.get(s))
        })
        .flatten();
    let (name, description, cost) = match text {
        Some((name, description)) => (name.clone(), description.clone(), slot.cost),
        None => build_description(player, slot),
    };
    Tooltip {
        name,
        cost: cost.filter(|&c| c > 0).map(|cost| {
            bar.text
                .get(format)
                .map_or_else(|| format!("{cost}"), |f| printf(f, &[cost as f64]))
        }),
        description,
    }
}
/// `populateBuildTooltipLayout` for a button that is not a science purchase: its
/// label and `DescriptLabel`, then with a described button and a selection the reason
/// `canMakeUnit` refuses a build (or an upgrade's full queue or missing money), then
/// the prerequisites still missing (`CONTROLBAR:Requirements`). An upgrade button
/// already purchased or conflicting shows its `PurchasedLabel`/`ConflictingLabel` (else
/// the default) without a cost; one missing its science requires a General's
/// Promotion. Returns the name, description and cost.
fn build_description(player: &Playback, slot: &Slot) -> (String, String, Option<i32>) {
    use crate::ingame::{Arg, format, text};
    use rgenerals_sim::command::CanMake;
    let bar = &player.control_bar;
    let core = player.world.core();
    let button = &slot.button;
    let mut description = bar
        .descriptions
        .get(&button.name)
        .cloned()
        .unwrap_or_default();
    let selected = crate::input::bar_selection(player).first().copied();
    let local = player.local;
    let upgrades = local.and_then(|p| core.upgrades_of(p));
    let upgrade_buttons = matches!(button.command.as_str(), "PLAYER_UPGRADE" | "OBJECT_UPGRADE");
    let money = local
        .and_then(|p| core.construction_report()?.players.get(&p).map(|p| p.money))
        .unwrap_or(0);
    if !description.is_empty()
        && let Some(id) = selected
    {
        let mut warn = |label: &str| {
            description += "\n\n";
            description += text(bar, label);
        };
        if button.command == "TOGGLE_OVERCHARGE" {
            // The China power plant's overcharge state.
            if let Some(on) = core.overcharge_active(id) {
                description += "\n";
                description += text(
                    bar,
                    if on {
                        "TOOLTIP:TooltipNukeReactorOverChargeIsOn"
                    } else {
                        "TOOLTIP:TooltipNukeReactorOverChargeIsOff"
                    },
                );
            }
        } else if let Some(unit) = &button.object {
            match core.can_make_unit(id, unit) {
                CanMake::NoMoney => warn("TOOLTIP:TooltipNotEnoughMoneyToBuild"),
                CanMake::QueueFull => warn("TOOLTIP:TooltipCannotPurchaseBecauseQueueFull"),
                CanMake::ParkingPlacesFull => {
                    warn("TOOLTIP:TooltipCannotBuildUnitBecauseParkingFull")
                }
                CanMake::MaxedOutForPlayer => {
                    let structure = player
                        .templates
                        .iter()
                        .find(|t| t.name == *unit)
                        .is_some_and(|t| t.is_kind_of("STRUCTURE"));
                    warn(if structure {
                        "TOOLTIP:TooltipCannotBuildBuildingBecauseMaximumNumber"
                    } else {
                        "TOOLTIP:TooltipCannotBuildUnitBecauseMaximumNumber"
                    })
                }
                CanMake::Ok | CanMake::NoPrereq => {}
            }
        } else if let Some(upgrade) = &button.upgrade
            && !upgrades.is_some_and(|u| u.in_production.contains(upgrade))
            && upgrade_buttons
        {
            // MAX_BUILD_QUEUE_BUTTONS entries, then canAffordUpgrade.
            let queued = core
                .production_report()
                .and_then(|p| p.queues.get(&id))
                .map_or(0, |q| q.entries.len());
            if queued == 9 {
                warn("TOOLTIP:TooltipCannotPurchaseBecauseQueueFull");
            } else if slot.cost.is_some_and(|c| i64::from(c) > i64::from(money)) {
                warn("TOOLTIP:TooltipNotEnoughMoneyToBuild");
            }
        }
    }
    let requires = |list: &str| format(text(bar, "CONTROLBAR:Requirements"), &[Arg::Str(list)]);
    let mut cost = slot.cost;
    if let Some(unit) = &button.object {
        // ProductionPrerequisite::getRequiresList per prerequisite, joined by ", ":
        // an unowned OR chain names only its last two.
        let (groups, sciences) = local.map_or((vec![], 0), |p| core.missing_prerequisites(p, unit));
        let name = |t: &String| bar.names.get(t).cloned().unwrap_or_default();
        let mut missing: Vec<String> = groups
            .iter()
            .filter_map(|g| match g.as_slice() {
                [] => None,
                [only] => Some(name(only)),
                [.., a, b] => Some(format!(
                    "{} {} {}",
                    name(a),
                    text(bar, "CONTROLBAR:OrRequirement"),
                    name(b)
                )),
            })
            .collect();
        missing.extend((0..sciences).map(|_| text(bar, "CONTROLBAR:GeneralsPromotion").to_owned()));
        if !missing.is_empty() {
            if !description.is_empty() {
                description += "\n";
            }
            description += &requires(&missing.join(", "));
        }
    } else if let Some(upgrade) = &button.upgrade {
        let mut done = upgrades.is_some_and(|u| u.completed.contains(upgrade));
        let mut conflicting = false;
        if !done && let Some(id) = selected {
            done = core.object_has_upgrade(id, upgrade);
            conflicting =
                button.command == "OBJECT_UPGRADE" && !core.affected_by_upgrade(id, upgrade);
        }
        if conflicting && !done {
            description = bar
                .conflicting_labels
                .get(&button.name)
                .cloned()
                .unwrap_or_else(|| text(bar, "TOOLTIP:HasConflictingUpgradeDefault").to_owned());
            cost = None;
        } else if done && upgrade_buttons {
            description = bar
                .purchased_labels
                .get(&button.name)
                .cloned()
                .unwrap_or_else(|| text(bar, "TOOLTIP:AlreadyUpgradedDefault").to_owned());
            cost = None;
        } else if done {
            cost = None;
        } else if button
            .sciences
            .iter()
            .any(|s| local.is_none_or(|p| !core.has_science(p, s)))
        {
            if !description.is_empty() {
                description += "\n";
            }
            description += &requires(text(bar, "CONTROLBAR:GeneralsPromotion"));
        }
    }
    (slot.label.clone(), description, cost)
}
/// The `%d`/`%.0f`/`%%` subset of `UnicodeString::format` the interface strings use.
pub fn printf(format: &str, args: &[f64]) -> String {
    let mut out = String::new();
    let mut args = args.iter();
    let mut chars = format.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            out.push(ch);
            continue;
        }
        let mut spec = String::new();
        while let Some(&next) = chars.peek() {
            chars.next();
            if next.is_ascii_alphabetic() || next == '%' {
                spec.push(next);
                break;
            }
            spec.push(next);
        }
        match spec.chars().last() {
            Some('%') => out.push('%'),
            Some('d' | 'f' | 'i' | 'u') => {
                out += &format!("{:.0}", args.next().copied().unwrap_or(0.0).trunc())
            }
            _ => {}
        }
    }
    out
}

/// Command button look (`W3DGadgetPushButtonImageDrawOne` with `WIN_STATUS_USE_OVERLAY_STATES`):
/// restricted buttons draw grayscale, done ones dimmed (ALWAYS_COLOR), recharging ones in
/// color; then the border in the scheme's command type color and the hilite overlay.
#[allow(clippy::too_many_arguments)]
fn cameo(
    c: &mut Canvas,
    hud: &Hud,
    at: [f32; 4],
    image: Option<&str>,
    availability: Availability,
    border: Option<[f32; 4]>,
    clock: Option<(f32, [f32; 4])>,
    flashing: bool,
) {
    if let Some(region) = image.and_then(|n| hud.art(n)) {
        match availability {
            Availability::Restricted | Availability::Hidden => c.image_gray(at, region.uv),
            Availability::Done => c.image(at, region.uv, ALWAYS_COLOR),
            _ => c.image(at, region.uv, [1.0; 3]),
        }
    }
    if let Some((percent, color)) = clock {
        remaining_clock(c, at, percent, color);
    }
    if let Some(color) = border {
        let [x, y, w, h] = at;
        c.open_rect([x - 1.0, y - 1.0, w + 2.0, h + 2.0], color);
    }
    // WIN_STATUS_FLASHING stacks the pushed overlay under the hover states.
    if flashing {
        hud.image(c, Some("Cameo_push"), at);
    }
    if availability == Availability::Ready && hud.hot(at) {
        hud.image(c, Some("Cameo_hilited"), at);
    }
}
/// `W3DDisplay::drawRemainingRectClock`: darken the part of the button not yet swept
/// clockwise from twelve o'clock. Each eighth of the sweep runs linearly along one half
/// edge, as the original's per-quadrant triangles do.
fn remaining_clock(c: &mut Canvas, [x, y, w, h]: [f32; 4], percent: f32, color: [f32; 4]) {
    let percent = percent.floor();
    if !(0.0..=99.0).contains(&percent) {
        return;
    }
    let (mx, my) = (x + w / 2.0, y + h / 2.0);
    let path = [
        [mx, y],
        [x + w, y],
        [x + w, my],
        [x + w, y + h],
        [mx, y + h],
        [x, y + h],
        [x, my],
        [x, y],
        [mx, y],
    ];
    let edge = |t: f32| {
        let at = (t * 8.0).min(8.0);
        let i = (at.floor() as usize).min(7);
        let f = at - i as f32;
        let (a, b) = (path[i], path[i + 1]);
        [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f]
    };
    let start = percent / 100.0;
    let mut stops = vec![start];
    stops.extend((1..=8).map(|k| k as f32 / 8.0).filter(|&t| t > start));
    for pair in stops.windows(2) {
        c.triangle([[mx, my], edge(pair[0]), edge(pair[1])], color);
    }
}

fn border_color(scheme: Option<&Scheme>, player: &Playback, button: &str) -> Option<[f32; 4]> {
    let key = match player.control_bar.borders.get(button)?.as_str() {
        "BUILD" => "ButtonBorderBuildColor",
        "ACTION" => "ButtonBorderActionColor",
        "UPGRADE" => "ButtonBorderUpgradeColor",
        "SYSTEM" => "ButtonBorderSystemColor",
        _ => return None,
    };
    scheme?.color(key)
}
/// `ControlBar::calculateVeterancyOverlayForObject`: the rank chevron, none for regulars.
fn veterancy_overlay(player: &Playback, id: u32) -> Option<&'static str> {
    let level = (player.world.core().veterancy_of(id)).map_or(0, |(_, level)| level);
    rank_chevron(level)
}
/// `calculateVeterancyOverlayForThing`: the chevron a local player's new `template`
/// would start with.
fn creation_overlay(player: &Playback, template: &str) -> Option<&'static str> {
    let local = player.local?;
    rank_chevron(player.world.core().creation_veterancy(local, template))
}
pub(crate) fn rank_chevron(level: u8) -> Option<&'static str> {
    match level {
        1 => Some("SSChevron1L"),
        2 => Some("SSChevron2L"),
        3 => Some("SSChevron3L"),
        _ => None,
    }
}
/// A command button's image: an occupied exit slot shows its rider; the exit buttons
/// otherwise show the local scheme's CommandMarkerImage (`updateSlotExitImage`).
pub(crate) fn button_image<'a>(player: &'a Playback, slot: &Slot) -> Option<&'a str> {
    if slot.button.command == "EXIT_CONTAINER"
        && let Some(rider) = slot.rider
    {
        let rider = player.world.core().object(rider)?;
        return player
            .control_bar
            .template_images
            .get(&player.templates[rider.template].name)
            .map(String::as_str);
    }
    const EXITS: [&str; 4] = [
        "Command_StructureExit",
        "Command_TransportExit",
        "Command_BunkerExit",
        "Command_FireBaseExit",
    ];
    if EXITS.contains(&slot.button.name.as_str())
        && let Some(image) = Scheme::of(player).and_then(|s| s.image("CommandMarkerImage"))
    {
        return Some(image);
    }
    player
        .control_bar
        .button_images
        .get(&slot.button.name)
        .map(String::as_str)
}

/// CommandWindow (`populateCommand`, `populateMultiSelect`): the selection's command set.
fn commands(c: &mut Canvas, hud: &Hud, scheme: Option<&Scheme>, tooltip: &mut Option<Tooltip>) {
    let player = hud.player;
    let clock = scheme
        .and_then(|s| s.color("BuildUpClockColor"))
        .unwrap_or([0.0, 0.0, 0.0, 160.0 / 255.0]);
    for slot in crate::input::command_slots(player) {
        let Some(w) = window(player, &command_window(slot.slot)) else {
            continue;
        };
        let at = rect(w);
        cameo(
            c,
            hud,
            at,
            button_image(player, &slot),
            slot.availability,
            border_color(scheme, player, &slot.button.name),
            slot.clock.map(|p| (p, clock)),
            player.cameo_flash.flashing(&slot.button.name),
        );
        // populateInvDataCallback: a rider's slot shows its veterancy chevron.
        if slot.button.command == "EXIT_CONTAINER" {
            if let Some(rider) = slot.rider {
                hud.image(c, veterancy_overlay(player, rider), at);
            }
        } else if let Some(object) = &slot.button.object {
            // updateContextCommand: what the button builds would start ranked.
            hud.image(c, creation_overlay(player, object), at);
        }
        if hud.hot(at) {
            *tooltip = Some(slot_tooltip(player, &slot, false));
        }
    }
}

/// The special power shortcut bar's AnimateWindowManager with one
/// WIN_ANIMATION_SLIDE_RIGHT window (`ProcessAnimateWindowSlideFromRight`): it enters
/// from a screen width to the right at 40 pixels a client frame, slowing by 0.67 a
/// frame within 80 pixels of rest (never below 1), and leaves the same way reversed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slide {
    /// The bar's window is shown (`m_specialPowerShortcutParent` not hidden).
    pub shown: bool,
    /// The current x offset from the rest position, in layout pixels.
    pub offset: i32,
    velocity: f32,
    reverse: bool,
    finished: bool,
}
impl Default for Slide {
    fn default() -> Self {
        Self {
            shown: false,
            offset: 0,
            velocity: 0.0,
            reverse: false,
            finished: true,
        }
    }
}
const SLIDE_SPEED: f32 = 40.0;
const SLIDE_SLOW_DOWN: i32 = 80;
const SLIDE_SLOW_RATIO: f32 = 0.67;
impl Slide {
    /// One client frame of `updateSpecialPowerShortcut` and the manager's update:
    /// a valid bar under a shown control bar slides in when hidden; an invalid one
    /// slides out once the last animation finished. Hiding the control bar hides it.
    pub fn update(&mut self, valid: bool, bar_shown: bool) {
        if valid && !self.shown && bar_shown {
            self.enter();
        } else if !valid && self.shown && self.finished {
            self.velocity = -self.velocity;
            self.reverse = true;
            self.finished = false;
        }
        if !bar_shown {
            self.shown = false;
        }
        self.advance();
    }
    /// `registerGameWindow`'s `initAnimateWindow`: the window starts a screen width
    /// from rest, moving toward it at the top speed.
    pub fn enter(&mut self) {
        *self = Self {
            shown: true,
            offset: WIDTH as i32,
            velocity: -SLIDE_SPEED,
            reverse: false,
            finished: false,
        };
    }
    /// One client frame of `updateAnimateWindow` (or `reverseAnimateWindow`).
    pub fn advance(&mut self) {
        let width = WIDTH as i32;
        if self.finished {
            return;
        }
        self.offset += self.velocity as i32;
        if !self.reverse {
            if self.offset < 0 {
                self.offset = 0;
                self.finished = true;
                return;
            }
            if self.offset <= SLIDE_SLOW_DOWN {
                self.velocity *= SLIDE_SLOW_RATIO;
            }
            if self.velocity >= -1.0 {
                self.velocity = -1.0;
            }
        } else {
            if self.offset > width {
                self.offset = width;
                self.finished = true;
                self.shown = false;
                return;
            }
            if self.offset <= SLIDE_SLOW_DOWN {
                self.velocity *= 2.0 - SLIDE_SLOW_RATIO;
            } else {
                self.velocity = SLIDE_SPEED;
            }
            self.velocity = self.velocity.min(SLIDE_SPEED);
        }
    }
}

/// GenPowersShortcutBar (`populateSpecialPowerShortcut`, `updateSpecialPowerShortcut`):
/// each shown button's ButtonParent tray, then its cameo with the recharge clock and,
/// for more than one ready source, the count top left (`drawSpecialPowerShortcutMultiplierText`).
fn shortcuts(c: &mut Canvas, hud: &Hud, scheme: Option<&Scheme>, tooltip: &mut Option<Tooltip>) {
    let player = hud.player;
    let clock = scheme
        .and_then(|s| s.color("BuildUpClockColor"))
        .unwrap_or([0.0, 0.0, 0.0, 160.0 / 255.0]);
    for shortcut in crate::input::shortcut_slots(player) {
        let Some(w) = window(player, &shortcut.window) else {
            continue;
        };
        if let Some(parent) = window(player, &shortcut.parent) {
            hud.image(c, parent.image(), rect(parent));
        }
        if shortcut.slot.availability == Availability::Hidden {
            continue;
        }
        let at = rect(w);
        let image = player
            .control_bar
            .button_images
            .get(&shortcut.art)
            .map(String::as_str);
        cameo(
            c,
            hud,
            at,
            image,
            shortcut.slot.availability,
            border_color(scheme, player, &shortcut.slot.button.name),
            shortcut.percent.map(|p| (p, clock)),
            false,
        );
        if shortcut.ready > 1 {
            // drawButtonText's shortcut button case: the window's font and enabled
            // colors at its origin plus two pixels.
            c.text_dropped(
                at[0] + 2.0 * crate::text::pixel()[0],
                at[1],
                &window_font(player, w),
                &shortcut.ready.to_string(),
                [w.text_colors[0], w.text_colors[1]].map(rgba),
            );
        }
        if hud.hot(at) {
            let mut tip = slot_tooltip(player, &shortcut.slot, false);
            if let Some(description) = player.control_bar.descriptions.get(&shortcut.art) {
                tip.description.clone_from(description);
            }
            *tooltip = Some(tip);
        }
    }
}

/// OCLTimerWindow (`populateOCLTimer`, `updateContextOCLTimer`): the sell button (a
/// rally point button on an AUTO_RALLYPOINT tech building, none on another tech
/// building) and the minutes and seconds to the next creation over a progress bar.
/// Both change only when the whole seconds do, so the bar steps once a second.
/// The beacon is the local player's (`isLocallyControlled`).
fn own_beacon(player: &Playback, id: u32) -> bool {
    let core = player.world.core();
    core.object(id)
        .is_some_and(|o| Some(o.actor.player) == player.local)
}
/// BeaconWindow (`populateBeacon`): ButtonDeleteBeacon, and for the local player's own
/// beacon StaticTextBeaconLabel, EditBeaconText with its focus cursor and
/// ButtonClearBeaconText.
fn beacon_window(c: &mut Canvas, hud: &Hud, id: u32) {
    let player = hud.player;
    let skin = hud.skin();
    let own = own_beacon(player, id);
    for name in [
        "ButtonDeleteBeacon",
        "StaticTextBeaconLabel",
        "EditBeaconText",
        "ButtonClearBeaconText",
    ] {
        if name != "ButtonDeleteBeacon" && !own {
            continue;
        }
        let Some(w) = window(player, &format!("{BAR}{name}")) else {
            continue;
        };
        if name == "EditBeaconText" {
            let typed = (player.beacons.entry.as_ref())
                .filter(|(e, _)| *e == id)
                .map_or("", |(_, t)| t.as_str());
            let blink = (player.world.tick() / 15).is_multiple_of(2);
            let text = if blink {
                format!("{typed}_")
            } else {
                typed.to_owned()
            };
            crate::shell::text_entry(c, &skin, w, rect(w), 0, &text, None);
            continue;
        }
        draw_window(c, &skin, w, &Look::default());
    }
}
/// Whether ControlBar.wnd's window `i` lies inside the window named `root`.
fn within(bar: &rgenerals_scenario::templates::ControlBar, i: usize, root: &str) -> bool {
    let windows = &bar.windows;
    let mut at = Some(i);
    while let Some(j) = at {
        if windows[j].name == root {
            return true;
        }
        at = windows[j].parent;
    }
    false
}
/// The observer bar's context (`ControlBarObserver.cpp`): ObserverPlayerListWindow's
/// rows (`populateObserverList`: each player's EnabledImage button and its label in
/// the player's color over black), or for a looked-at player ObserverPlayerInfoWindow
/// (`populateObserverInfoWindow`: the counts, the name in its color, its
/// FlagWaterMark and the shown WinGeneralPortrait) with ButtonCancel.
fn observer_window(c: &mut Canvas, hud: &Hud) {
    let player = hud.player;
    let bar = &player.control_bar;
    let skin = hud.skin();
    let black = [0, 0, 0, 255];
    let colored = |rgb: [f32; 3]| {
        let [r, g, b] = rgb.map(|v| (v * 255.0).round() as u8);
        [[r, g, b, 255], black]
    };
    let Some(look) = player.observer.look else {
        let rows = crate::observer::rows(player);
        let root = format!("{BAR}ObserverPlayerListWindow");
        for (i, w) in bar.windows.iter().enumerate() {
            if w.name == root || !within(bar, i, &root) {
                continue;
            }
            let short = &w.name[BAR.len()..];
            let row = |prefix: &str| {
                short
                    .strip_prefix(prefix)
                    .and_then(|n| n.parse::<usize>().ok())
                    .map(|n| rows.get(n))
            };
            if let Some(row) = row("ButtonPlayer") {
                let Some(row) = row else { continue };
                let image = row.image.as_deref();
                let at = rect(w);
                cameo(c, hud, at, image, Availability::Ready, None, None, false);
            } else if let Some(row) = row("StaticTextPlayer") {
                let Some(row) = row else { continue };
                let look = Look {
                    text: Some(row.label.clone()),
                    colors: Some(colored(row.color)),
                    ..Look::default()
                };
                draw_window(c, &skin, w, &look);
            } else {
                draw_window(c, &skin, w, &Look::default());
            }
        }
        return;
    };
    let root = format!("{BAR}ObserverPlayerInfoWindow");
    let core = player.world.core();
    let faction = core
        .players()
        .and_then(|r| r.player(look))
        .map(|p| p.faction.clone())
        .unwrap_or_default();
    let counts = player.observer.counts;
    for (i, w) in bar.windows.iter().enumerate() {
        if w.name == root || !within(bar, i, &root) {
            continue;
        }
        let mut shown = Look::default();
        match &w.name[BAR.len()..] {
            "StaticTextNumberOfUnits" => shown.text = Some(counts[0].to_string()),
            "StaticTextNumberOfBuildings" => shown.text = Some(counts[1].to_string()),
            "StaticTextNumberOfUnitsKilled" => shown.text = Some(counts[2].to_string()),
            "StaticTextNumberOfUnitsLost" => shown.text = Some(counts[3].to_string()),
            "StaticTextPlayerName" => {
                shown.text = Some(player_name(core, bar, look).unwrap_or_default());
                shown.colors = Some(colored(crate::presentation::house(player, look)));
            }
            "WinFlag" => shown.image = bar.flag_watermarks.get(&faction).cloned(),
            // winHide(FALSE): its WND image shows.
            "WinGeneralPortrait" => {}
            _ if w.has("HIDDEN") => continue,
            _ => {}
        }
        draw_window(c, &skin, w, &shown);
    }
}
/// The tooltip of the observer list's moused-over ButtonPlayer (`winSetTooltip`).
fn observer_tip(hud: &Hud) -> Option<String> {
    let player = hud.player;
    if player.bar_hidden || context(player) != Context::Observer || player.observer.look.is_some() {
        return None;
    }
    let cursor = [hud.cursor[0], hud.cursor[1] - bar_offset(player)];
    let rows = crate::observer::rows(player);
    rows.iter().enumerate().find_map(|(i, row)| {
        window(player, &format!("{BAR}ButtonPlayer{i}"))
            .filter(|w| inside(cursor, rect(w)))
            .map(|_| row.name.clone())
    })
}
fn ocl_timer(c: &mut Canvas, hud: &Hud, id: u32, tooltip: &mut Option<Tooltip>) {
    let player = hud.player;
    let core = player.world.core();
    if let (Some(w), Some(slot)) = (
        window(player, &format!("{BAR}OCLTimerSellButton")),
        crate::input::command_slots(player).into_iter().next(),
    ) {
        let at = rect(w);
        cameo(
            c,
            hud,
            at,
            button_image(player, &slot),
            slot.availability,
            border_color(Scheme::of(player).as_ref(), player, &slot.button.name),
            None,
            false,
        );
        if hud.hot(at) {
            *tooltip = Some(slot_tooltip(player, &slot, false));
        }
    }
    let Some((frames, _)) = core.ocl_timer(id) else {
        return;
    };
    let seconds = frames / 30;
    let (_, percent) = ocl_timer_shown(core, id);
    if let Some(w) = window(player, &format!("{BAR}OCLTimerProgressBar")) {
        let look = Look {
            value: percent,
            ..Look::default()
        };
        draw_window(c, &hud.skin(), w, &look);
    }
    if let Some(w) = window(player, &format!("{BAR}OCLTimerStaticText")) {
        let key = if seconds % 60 < 10 {
            "controlbar:ocltimerdescwithpadding"
        } else {
            "controlbar:ocltimerdesc"
        };
        let format = player
            .control_bar
            .text
            .get(key)
            .map_or("%d:%d", String::as_str);
        let minutes = seconds / 60;
        let text = printf(
            format,
            &[f64::from(minutes), f64::from(seconds - minutes * 60)],
        );
        let look = Look {
            text: Some(text),
            ..Look::default()
        };
        draw_window(c, &hud.skin(), w, &look);
    }
}
/// The OCL timer's shown seconds and percent: `updateOCLTimerTextDisplay` runs only
/// when the whole seconds change, so the percent is the one from the frame they
/// changed (the first with that many, a counting-down timer's `seconds * 30 + 29`).
fn ocl_timer_shown(core: &rgenerals_sim::objects::World, id: u32) -> (u32, f32) {
    let Some((frames, percent)) = core.ocl_timer(id) else {
        return (0, 0.0);
    };
    let seconds = frames / 30;
    let first = seconds * 30 + 29;
    if frames >= first || percent >= 1.0 {
        return (seconds, percent);
    }
    // percent = 1 - frames / total, so total = frames / (1 - percent).
    let total = frames as f32 / (1.0 - percent);
    (seconds, 1.0 - first as f32 / total)
}
/// UnderConstructionWindow: the cancel button and `CONTROLBAR:UnderConstructionDesc`.
fn under_construction(c: &mut Canvas, hud: &Hud, id: u32, tooltip: &mut Option<Tooltip>) {
    let player = hud.player;
    let core = player.world.core();
    if let (Some(w), Some(slot)) = (
        window(player, &format!("{BAR}ButtonCancelConstruction")),
        crate::input::command_slots(player).into_iter().next(),
    ) {
        let at = rect(w);
        cameo(
            c,
            hud,
            at,
            button_image(player, &slot),
            slot.availability,
            border_color(Scheme::of(player).as_ref(), player, &slot.button.name),
            None,
            false,
        );
        if hud.hot(at) {
            let mut tip = slot_tooltip(player, &slot, false);
            if let Some(label) = player.control_bar.labels.get(&slot.button.name) {
                tip.name = label.replace('&', "");
            }
            *tooltip = Some(tip);
        }
    }
    if let (Some(w), Some(site)) = (
        window(player, &format!("{BAR}UnderConstructionDesc")),
        core.construction_report().and_then(|r| r.sites.get(&id)),
    ) {
        let format = player
            .control_bar
            .text
            .get("controlbar:underconstructiondesc")
            .map_or("%.0f%%", String::as_str);
        let text = printf(format, &[f64::from(site.percent)]);
        draw_window(
            c,
            &hud.skin(),
            w,
            &Look {
                text: Some(text),
                ..Look::default()
            },
        );
    }
}

/// RightHUD: the scheme logo, or the selection portrait with its veterancy and upgrade
/// cameos (`setPortraitByObject`), or the production queue (`populateBuildQueue`).
fn right_hud(c: &mut Canvas, hud: &Hud, scheme: Option<&Scheme>, context: Context) {
    let player = hud.player;
    let core = player.world.core();
    let portrait = match context {
        Context::Command { id, queue: false }
        | Context::UnderConstruction(id)
        | Context::OclTimer(id)
        | Context::Beacon(id) => Some(id),
        // populateMultiSelect: setPortraitByObject of the first unsold member.
        Context::MultiSelect => crate::input::multi_select_portrait(player),
        // ControlBar::update's observer branch: setPortraitByObject of the first.
        Context::Observer => crate::input::bar_selection(player).first().copied(),
        _ => None,
    };
    let Some(id) = portrait else {
        if let (Some(w), Some(s)) = (window(player, &format!("{BAR}RightHUD")), scheme) {
            hud.image(c, s.image("RightHUDImage"), rect(w));
        }
        if let Context::Command { queue: true, .. } = context {
            queue(c, hud, scheme);
        }
        return;
    };
    let Some(o) = core.object(id) else { return };
    if let Some(w) = window(player, &format!("{BAR}WinUnitSelected")) {
        unit_selected_grid(c, w, scheme);
    }
    let template = &player.templates[o.template].name;
    let bar = &player.control_bar;
    if let Some(w) = window(player, &format!("{BAR}CameoWindow")) {
        let at = rect(w);
        hud.image(c, bar.portraits.get(template).map(String::as_str), at);
        hud.image(c, veterancy_overlay(player, id), at);
    }
    for (slot, upgrade) in bar.upgrade_cameos.get(template).into_iter().flatten() {
        let Some(w) = window(player, &format!("{BAR}UnitUpgrade{slot}")) else {
            continue;
        };
        let done = core.object_has_upgrade(id, upgrade)
            || core
                .upgrades_of(o.actor.player)
                .is_some_and(|u| u.completed.contains(upgrade));
        let availability = if done {
            Availability::Ready
        } else {
            Availability::Restricted
        };
        let image = bar.upgrade_images.get(upgrade).map(String::as_str);
        if let Some(region) = image.and_then(|n| hud.art(n)) {
            match availability {
                Availability::Ready => c.image(rect(w), region.uv, [1.0; 3]),
                _ => c.image_gray(rect(w), region.uv),
            }
        }
    }
}
/// `W3DCommandBarGridDraw` on the portrait's WinUnitSelected parent, shown while a
/// portrait is: the window's fill inside a border of the scheme's
/// CommandBarBorderColor (ControlBar's own default is black at 100 alpha), then
/// that color's lines at a third and two thirds of each side.
fn unit_selected_grid(c: &mut Canvas, w: &Window, scheme: Option<&Scheme>) {
    let color = scheme
        .and_then(|s| s.color("CommandBarBorderColor"))
        .unwrap_or([0.0, 0.0, 0.0, 100.0 / 255.0]);
    let border = color.map(|v| (v * 255.0).round() as u8);
    let fill = w.enabled.first().map_or([0; 4], |d| d.color);
    let [x, y, width, height] = rect(w);
    box_and_border(c, [x, y, width, height], fill, border);
    let thin = crate::text::pixel()[0];
    for t in [0.33, 0.66] {
        c.line(
            [x, y + height * t],
            [x + width, y + height * t],
            thin,
            color,
            color,
        );
        c.line(
            [x + width * t, y],
            [x + width * t, y + height],
            thin,
            color,
            color,
        );
    }
}
fn queue(c: &mut Canvas, hud: &Hud, scheme: Option<&Scheme>) {
    let player = hud.player;
    let rows = crate::input::queue_rows(player);
    let clock = scheme
        .and_then(|s| s.color("BuildUpClockColor"))
        .unwrap_or([0.0, 0.0, 0.0, 160.0 / 255.0]);
    for index in 0..9 {
        let Some(w) = window(player, &queue_window(index)) else {
            continue;
        };
        let at = rect(w);
        match rows.get(index) {
            Some(row) => {
                cameo(
                    c,
                    hud,
                    at,
                    row.image.as_deref(),
                    Availability::Ready,
                    None,
                    (index == 0).then_some((row.percent, clock)),
                    false,
                );
                // populateBuildQueue: a queued unit shows the rank it will start at.
                if let Some(unit) = &row.unit {
                    hud.image(c, creation_overlay(player, unit), at);
                }
            }
            // Empty queue buttons are disabled with the scheme's QueueButtonImage.
            None => hud.image(c, scheme.and_then(|s| s.image("QueueButtonImage")), at),
        }
    }
}

/// `W3DCommandBarGenExpDraw` and ExpBarForeground: the rank progress, bottom up.
fn generals_experience(c: &mut Canvas, hud: &Hud, scheme: Option<&Scheme>) {
    let player = hud.player;
    let core = player.world.core();
    if let (Some(local), Some(w)) = (player.local, window(player, &format!("{BAR}GeneralsExp")))
        && let Some(rank) = core.rank_of(local)
    {
        let down = core.skill_points_level_down(local).unwrap_or(0);
        let progress = if rank.level_up == i32::MAX {
            100
        } else {
            ((rank.skill_points - down) * 100 / (rank.level_up - down).max(1)).min(100)
        };
        let (bottom, top, center) = (
            hud.art("GenExpBarBottom1"),
            hud.art("GenExpBarTop1"),
            hud.art("GenExpBar1"),
        );
        if let (true, Some(bottom), Some(top), Some(center)) = (progress > 0, bottom, top, center) {
            let [x, y, width, height] = rect(w);
            let range = (height * progress as f32 / 100.0).floor();
            let bottom_end = y + height - bottom.size[1];
            let top_start = y + height - range - top.size[1];
            // The repeating center from the top start down to the bottom end, clipped.
            let mut at = top_start;
            while at < bottom_end {
                let piece = center.size[1].min(bottom_end - at);
                let [u0, v0, u1, v1] = center.uv;
                let v1 = v0 + (v1 - v0) * piece / center.size[1];
                c.image([x, at, width, piece], [u0, v0, u1, v1], [1.0; 3]);
                at += center.size[1];
            }
            c.image([x, bottom_end, width, bottom.size[1]], bottom.uv, [1.0; 3]);
            let top_at = (y + height - range - top.size[1]).min(bottom_end - top.size[1]);
            c.image([x, top_at, width, top.size[1]], top.uv, [1.0; 3]);
        }
    }
    if let (Some(w), Some(s)) = (window(player, &format!("{BAR}ExpBarForeground")), scheme) {
        hud.image(c, s.image("ExpBarForegroundImage"), rect(w));
    }
}

/// A plain image push button (`W3DGadgetPushButtonImageDrawOne` without overlay states).
/// The hilite-selected image shows while the left button, pressed on it, is held
/// over it.
fn gadget(
    c: &mut Canvas,
    hud: &Hud,
    at: [f32; 4],
    [enabled, hilite, pushed, disabled]: [Option<&str>; 4],
    on: bool,
) {
    let held = hud.held.is_some_and(|p| inside(p, at));
    let image = if !on {
        disabled
    } else if hud.hot(at) && held {
        pushed.or(hilite)
    } else if hud.hot(at) {
        hilite
    } else {
        enabled
    };
    hud.image(c, image, at);
}
/// Options, idle worker, beacon and communicator, with their scheme images.
fn system_buttons(c: &mut Canvas, hud: &Hud, scheme: Option<&Scheme>) {
    let Some(s) = scheme else { return };
    for (window, prefix, on) in [
        (
            "ButtonIdleWorker",
            "IdleWorkerButton",
            crate::input::next_idle_worker(hud.player).is_some(),
        ),
        (
            "ButtonPlaceBeacon",
            "BeaconButton",
            beacon_enabled(hud.player),
        ),
        ("PopupCommunicator", "BuddyButton", true),
        ("ButtonOptions", "OptionsButton", true),
    ] {
        if let Some(at) = placed(hud.player, Some(s), window) {
            let image = |state: &str| s.image(&format!("{prefix}{state}"));
            gadget(
                c,
                hud,
                at,
                [
                    image("Enable"),
                    image("Hightlited"),
                    image("Pushed"),
                    image("Disabled"),
                ],
                on,
            );
        }
    }
}
/// `commandButtonTooltip` on the control bar's own windows
/// (`populateBuildTooltipLayout`): the NonCommand buttons show their command button's
/// label and description; MoneyDisplay, PowerWindow (its production and consumption)
/// and GeneralsExp show their CONTROLBAR texts.
fn bar_window_tooltip(hud: &Hud, scheme: Option<&Scheme>) -> Option<Tooltip> {
    use crate::ingame::text;
    let player = hud.player;
    let bar = &player.control_bar;
    let core = player.world.core();
    // setControlCommandBarSchemeByPlayer: the briefing history outside multiplayer.
    let communicator = if core.players().is_some_and(|r| r.single_player) {
        "NonCommand_BriefingHistory"
    } else {
        "NonCommand_Communicator"
    };
    for (window, button) in [
        ("ButtonOptions", "NonCommand_Options"),
        ("ButtonIdleWorker", "NonCommand_IdleWorker"),
        ("ButtonPlaceBeacon", "NonCommand_Beacon"),
        ("PopupCommunicator", communicator),
        ("ButtonGeneral", "NonCommand_GeneralsExperience"),
        ("ButtonLarge", "NonCommand_UpDown"),
    ] {
        if placed(player, scheme, window).is_some_and(|at| hud.hot(at)) {
            let name = bar
                .labels
                .get(button)
                .map(|l| crate::input::split_label(l).0);
            return Some(Tooltip {
                name: name.unwrap_or_default(),
                cost: None,
                description: bar.descriptions.get(button).cloned().unwrap_or_default(),
            });
        }
    }
    let tip = |name: &str, description: String| Tooltip {
        name: text(bar, name).to_owned(),
        cost: None,
        description,
    };
    if placed(player, scheme, "MoneyDisplay").is_some_and(|at| hud.hot(at)) {
        return Some(tip(
            "CONTROLBAR:Money",
            text(bar, "CONTROLBAR:MoneyDescription").into(),
        ));
    }
    if placed(player, scheme, "PowerWindow").is_some_and(|at| hud.hot(at)) {
        // The observer bar's looked-at player, else the local one.
        let energy = crate::observer::shown_player(player)
            .and_then(|p| core.construction_report()?.players.get(&p))
            .map_or((0, 0), |p| (p.production, p.consumption));
        let description = printf(
            text(bar, "CONTROLBAR:PowerDescription"),
            &[f64::from(energy.0), f64::from(energy.1)],
        );
        return Some(tip("CONTROLBAR:Power", description));
    }
    if window(player, &format!("{BAR}GeneralsExp")).is_some_and(|w| hud.hot(rect(w))) {
        let description = text(bar, "CONTROLBAR:GeneralsExpDescription").into();
        return Some(tip("CONTROLBAR:GeneralsExp", description));
    }
    None
}
/// `ControlBar`'s general button flash: `m_genStarFlash` and
/// `m_lastFlashedAtPointValue` (`getStarImage`, `onPlayerRankChanged`,
/// `onPlayerSciencePurchasePointsChanged`, `showPurchaseScience`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeneralStar {
    pub flash: bool,
    last: i32,
    /// The local rank level and purchase points seen last client frame.
    seen: Option<(i32, i32)>,
}
impl Default for GeneralStar {
    fn default() -> Self {
        Self {
            flash: true,
            last: -1,
            seen: None,
        }
    }
}
impl GeneralStar {
    /// One client frame. A rank or point change since the last frame sets the flash
    /// and asks for the ControlBarArrow transition unless the points fell below the
    /// last flashed value. Then `getStarImage` stops the flash once the points are
    /// spent or fell, else remembers them.
    pub fn update(&mut self, level: i32, points: i32) -> bool {
        let mut arrow = false;
        if self.seen.is_some_and(|seen| seen != (level, points)) {
            arrow = self.last <= points;
            self.flash = true;
        }
        self.seen = Some((level, points));
        if self.last > points || points <= 0 {
            self.flash = false;
        } else {
            self.last = points;
        }
        arrow
    }
    /// `showPurchaseScience`.
    pub fn opened(&mut self) {
        self.flash = false;
    }
    /// The button shows its highlight image over the second half of each logic second.
    pub fn lit(&self, tick: u32) -> bool {
        self.flash && tick % 30 > 15
    }
}
/// CAMEO_FLASH: CommandButton flash counts and the command windows' FLASHING
/// status (`ControlBar::update` with `m_flash`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CameoFlash {
    /// Each button's remaining flash count and whether its window flashes.
    buttons: std::collections::BTreeMap<String, (i32, bool)>,
    /// The script requests already taken.
    seen: usize,
}
impl CameoFlash {
    /// A loaded game's earlier CAMEO_FLASH requests stay taken.
    pub fn skip(&mut self, core: &rgenerals_sim::objects::World) {
        *self = Self::default();
        self.seen = core.script_engine().map_or(0, |e| e.cameo_flashes.len());
    }
    /// One client frame: new requests set their buttons' counts; every tenth
    /// frame each shown button with a count steps it, an even count turning the
    /// flash on and an odd one off.
    pub fn update(&mut self, requests: &[(u32, String, i32)], shown: &[String], frame: u32) {
        for (_, button, count) in requests.iter().skip(self.seen) {
            self.buttons.entry(button.clone()).or_default().0 = *count;
        }
        self.seen = requests.len();
        if !frame.is_multiple_of(10) {
            return;
        }
        for name in shown {
            if let Some((count, flashing)) = self.buttons.get_mut(name)
                && *count > 0
            {
                *flashing = *count % 2 == 0;
                *count -= 1;
            }
        }
    }
    /// The button's window has WIN_STATUS_FLASHING.
    pub fn flashing(&self, button: &str) -> bool {
        self.buttons.get(button).is_some_and(|b| b.1)
    }
}
/// The local scheme's GenArrow (`ControlBarScheme::init`'s `setArrowImage`).
pub fn arrow_image(player: &Playback) -> Option<String> {
    Scheme::of(player)?.image("GenArrow").map(str::to_owned)
}
fn general_button(c: &mut Canvas, hud: &Hud, scheme: Option<&Scheme>) {
    let Some(s) = scheme else { return };
    let player = hud.player;
    if let Some(at) = placed(player, Some(s), "ButtonGeneral") {
        let pushed = hud
            .generals
            .then(|| s.image("GeneralButtonPushed"))
            .flatten();
        let enabled = if player.general_star.lit(player.world.tick()) {
            "GeneralButtonHightlited"
        } else {
            "GeneralButtonEnable"
        };
        let images = [
            pushed.or(s.image(enabled)),
            pushed.or(s.image("GeneralButtonHightlited")),
            s.image("GeneralButtonPushed"),
            s.image("GeneralButtonDisabled"),
        ];
        gadget(c, hud, at, images, general_enabled(player));
    }
    // ButtonLarge (setUpDownImages): the up images while the bar is low.
    if let Some(at) = placed(player, Some(s), "ButtonLarge") {
        let images = if player.bar_low {
            [
                s.image("ToggleButtonUpOn"),
                s.image("ToggleButtonUpIn"),
                s.image("ToggleButtonUpPushed"),
                None,
            ]
        } else {
            [
                s.image("ToggleButtonDownOn"),
                s.image("ToggleButtonDownIn"),
                s.image("ToggleButtonDownPushed"),
                None,
            ]
        };
        gadget(c, hud, at, images, true);
    }
    // ControlBarScheme::init: the enabled image, and UAttackButtonHightlited while
    // the radar attack glow disables the window.
    if let Some(at) = placed(player, Some(s), "WinUAttack") {
        let image = if hud.attack_glow {
            "UAttackButtonHightlited"
        } else {
            "UAttackButtonEnable"
        };
        hud.image(c, s.image(image), at);
    }
}
/// MoneyDisplay: `GUI:ControlBarMoneyDisplay`, centered (`InGameUI::update`).
fn money(c: &mut Canvas, hud: &Hud, scheme: Option<&Scheme>) {
    let player = hud.player;
    let shown = crate::observer::shown_player(player);
    let Some(report) = player.world.core().construction_report() else {
        return;
    };
    // The observer bar looking at nobody keeps the last money text.
    let money = match shown {
        Some(id) => report.players.get(&id).map(|p| p.money),
        None if crate::observer::bar_on(player) => player.observer.money,
        None => None,
    };
    let (Some(money), Some(at), Some(w)) = (
        money,
        placed(player, scheme, "MoneyDisplay"),
        window(player, &format!("{BAR}MoneyDisplay")),
    ) else {
        return;
    };
    let format = player
        .control_bar
        .text
        .get("gui:controlbarmoneydisplay")
        .map_or("$ %d", String::as_str);
    let text = printf(format, &[f64::from(money)]);
    draw_window(
        c,
        &hud.skin(),
        w,
        &Look {
            text: Some(text),
            rect: Some(at),
            ..Look::default()
        },
    );
}
/// `W3DPowerDraw`: a log-scale production bar of repeating PowerPoint images in
/// green/yellow/red and the consumption slider (GlobalData PowerBarBase 7,
/// PowerBarIntervals 3, PowerBarYellowRange 5).
fn power(c: &mut Canvas, hud: &Hud, scheme: Option<&Scheme>) {
    const BASE: f32 = 7.0;
    const INTERVALS: f32 = 3.0;
    const YELLOW: i32 = 5;
    let player = hud.player;
    let shown = crate::observer::shown_player(player);
    let (Some(report), Some(local)) = (player.world.core().construction_report(), shown) else {
        return;
    };
    let (Some(p), Some([x, y, w, h])) = (
        report.players.get(&local),
        placed(player, scheme, "PowerWindow"),
    ) else {
        return;
    };
    let (production, consumption) = (p.production, p.consumption);
    let center = if consumption > production - YELLOW && consumption <= production {
        "PowerPointY"
    } else if consumption > production {
        "PowerPointR"
    } else {
        "PowerPointG"
    };
    let (Some(center), Some(slider)) = (hud.art(center), hud.art("PowerBarSlider")) else {
        return;
    };
    // Integer pixels as the original: static `size.x / intervals` truncates.
    let interval = (w / INTERVALS).floor();
    let log = |v: f32| v.log10() / BASE.log10();
    let range = ((log(production as f32) * interval) as i32).min(w as i32) as f32;
    let mut center_width = range;
    if center_width > 0.0 {
        let piece = center.size[0];
        let pieces = (center_width / piece).floor() as i32;
        let mut at = x;
        for _ in 0..pieces {
            c.image([at, y, piece, h], center.uv, [1.0; 3]);
            at += piece;
        }
        // The last piece clips at the window edge (not at the range).
        center_width = x + w - at;
        if center_width > 0.0 {
            let shown = piece.min(center_width);
            let [u0, v0, u1, v1] = center.uv;
            c.image(
                [at, y, shown, h],
                [u0, v0, u0 + (u1 - u0) * shown / piece, v1],
                [1.0; 3],
            );
        }
    }
    let needle = if consumption == 1 {
        1.5
    } else {
        consumption as f32
    };
    let range = (log(needle) * interval) as i32 as f32;
    if center_width <= 0.0 && range <= 0.0 {
        return;
    }
    let sw = slider.size[0];
    let mut start = if range >= w {
        x + w - sw
    } else {
        x + range - (sw / 2.0).floor()
    };
    if start <= x {
        start = x;
    }
    c.image(
        [start, y + h - slider.size[1], sw, slider.size[1]],
        slider.uv,
        [1.0; 3],
    );
}

/// GeneralsExpPoints.wnd: the scheme's PowerPurchaseImage, rank title, points and the
/// rank 1/3/8 science buttons (`ControlBar::populatePurchaseScience`).
fn promotions(c: &mut Canvas, hud: &Hud, scheme: Option<&Scheme>, tooltip: &mut Option<Tooltip>) {
    let player = hud.player;
    let Some(parent) = window(player, &format!("{PROMOTIONS}GenExpParent")) else {
        return;
    };
    let [px, py, mut pw, mut ph] = rect(parent);
    let background = scheme.and_then(|s| s.image("PowerPurchaseImage"));
    if let Some(region) = background.and_then(|n| hud.art(n)) {
        [pw, ph] = region.size;
    }
    hud.image(c, background, [px, py, pw, ph]);
    let core = player.world.core();
    let rank = player.local.and_then(|l| core.rank_of(l));
    // GadgetStaticTextSetText on a window of the layout.
    let centered = |c: &mut Canvas, name: &str, text: &str| {
        if let Some(w) = window(player, &format!("{PROMOTIONS}{name}")) {
            let look = Look {
                text: Some(text.to_owned()),
                ..Look::default()
            };
            draw_window(c, &hud.skin(), w, &look);
        }
    };
    if let Some(rank) = rank {
        let title = player
            .control_bar
            .text
            .get(&format!("science:rank{}", rank.level))
            .cloned()
            .unwrap_or_default();
        centered(c, "StaticTextTitle", &title);
        centered(
            c,
            "StaticTextRankPointsAvailable",
            &rank.purchase_points.to_string(),
        );
        if let (Some(w), Some(local)) = (
            window(player, &format!("{PROMOTIONS}ProgressBarExperience")),
            player.local,
        ) {
            let down = core.skill_points_level_down(local).unwrap_or(0);
            let fraction = if rank.level_up == i32::MAX {
                1.0
            } else {
                ((rank.skill_points - down) as f32 / (rank.level_up - down).max(1) as f32)
                    .clamp(0.0, 1.0)
            };
            let [x, y, width, height] = rect(w);
            if let Some(region) = w.image().and_then(|n| hud.art(n)) {
                let [u0, v0, u1, v1] = region.uv;
                c.image(
                    [x, y, width * fraction, height],
                    [u0, v0, u0 + (u1 - u0) * fraction, v1],
                    [1.0; 3],
                );
            }
        }
    }
    for (name, slot) in crate::input::purchase_slots(player) {
        let Some(w) = window(player, &name) else {
            continue;
        };
        let at = rect(w);
        cameo(
            c,
            hud,
            at,
            button_image(player, &slot),
            slot.availability,
            None,
            None,
            false,
        );
        if hud.hot(at) {
            *tooltip = Some(slot_tooltip(player, &slot, true));
        }
    }
    // The window's fixed captions and the exit button (WND `TEXT`); the title and
    // points take their text above.
    for w in player.control_bar.windows.iter().filter(|w| {
        w.name.starts_with(PROMOTIONS)
            && !w.has("HIDDEN")
            && !w.name.ends_with(":StaticTextTitle")
            && !w.name.ends_with(":StaticTextRankPointsAvailable")
            && w.text.as_ref().is_some_and(|t| {
                player
                    .control_bar
                    .text
                    .contains_key(&t.to_ascii_lowercase())
            })
    }) {
        draw_window(c, &hud.skin(), w, &Look::default());
    }
}

/// ControlBarPopupDescription.wnd: name, cost and wrapped description, growing upward
/// from its bottom edge to at least 102 pixels.
fn build_tooltip(c: &mut Canvas, hud: &Hud, tip: &Tooltip) {
    let player = hud.player;
    let (Some(parent), Some(desc)) = (
        window(player, &format!("{POPUP}Parent")),
        window(player, &format!("{POPUP}StaticTextDescription")),
    ) else {
        return;
    };
    let [px, py, pw, ph] = rect(parent);
    let [_, _, dw, dh] = rect(desc);
    // The description's wrapped height less its window's, at least 102 tall in all.
    let font = window_font(player, desc);
    let lines = crate::text::wrap(&font, &tip.description, dw - 10.0 * crate::text::pixel()[0]);
    let mut diff = lines.len() as f32 * crate::text::height(&font) - dh;
    if ph + diff < 102.0 {
        diff = 102.0 - ph;
    }
    let parent_look = Look {
        rect: Some([px, py - diff, pw, ph + diff]),
        ..Look::default()
    };
    draw_window(c, &hud.skin(), parent, &parent_look);
    let mut child = |name: &str, text: &str, grow: f32| {
        if let Some(w) = window(player, &format!("{POPUP}{name}")) {
            let [x, y, width, height] = rect(w);
            let look = Look {
                text: Some(text.to_owned()),
                rect: Some([x, y - diff, width, height + grow]),
                ..Look::default()
            };
            draw_window(c, &hud.skin(), w, &look);
        }
    };
    child("StaticTextName", &tip.name, 0.0);
    if let Some(cost) = &tip.cost {
        child("StaticTextCost", cost, 0.0);
    }
    child("StaticTextDescription", &tip.description, diff);
}

/// `InGameUI::drawFloatingText`: each text centered over its world point, risen
/// `FloatingTextMoveUpSpeed` window pixels a frame, in Language.ini's
/// `DefaultDisplayStringFont`, while the local player sees the cell clear.
fn floating_text(c: &mut Canvas, player: &Playback, view: &View) {
    let state = &player.in_game;
    if state.floating.is_empty() {
        return;
    }
    let core = player.world.core();
    let font = language_font(player, "DefaultDisplayStringFont", false);
    let rise = player.control_bar.in_game_ui.floating_move_up * crate::text::pixel()[1];
    for f in &state.floating {
        let clear = view.reveal
            || player.local.is_none_or(|local| {
                core.shroud_status(local, [f.position[0], f.position[1]])
                    .is_none_or(|s| s == rgenerals_sim::shroud::Status::Clear)
            });
        let at = [f.position[0], f.position[2], f.position[1]];
        let Some(p) = view.camera.project(at).filter(|_| clear) else {
            continue;
        };
        let width = crate::text::width(&font, &f.text);
        let colors = [rgba(f.color), rgba(crate::ingame::drop(f.color))];
        c.text_dropped(
            p[0] - width / 2.0,
            p[1] - f.frames as f32 * rise,
            &font,
            &f.text,
            colors,
        );
    }
}
/// `updateAndDrawWorldAnimations`' draw: each animation's current frame centered on its
/// point at its image size scaled by the zoom, skipped where the local player's cell is
/// not clear, fading over its last second.
fn world_animations(c: &mut Canvas, hud: &Hud, view: &View) {
    let player = hud.player;
    let state = &player.in_game;
    let core = player.world.core();
    let tick = player.world.tick();
    let scale = [
        WIDTH / view.camera.screen[0],
        HEIGHT / view.camera.screen[1],
    ];
    for w in &state.world_animations {
        let clear = view.reveal
            || player.local.is_none_or(|local| {
                core.shroud_status(local, [w.position[0], w.position[1]])
                    .is_none_or(|s| s == rgenerals_sim::shroud::Status::Clear)
            });
        let Some(anim) = crate::ui_art::Anim::of(&player.control_bar, &w.animation) else {
            continue;
        };
        let at = [w.position[0], w.position[2], w.position[1]];
        let Some(p) = view.camera.project(at).filter(|_| clear) else {
            continue;
        };
        let frame = anim.frame(0, tick.saturating_sub(w.start) / anim.delay.max(1));
        let Some(region) = hud.art(anim.images[frame]) else {
            continue;
        };
        let left = w.expire.saturating_sub(tick);
        let alpha = if left < crate::ingame::FRAMES_BEFORE_EXPIRE_TO_FADE {
            left as f32 / crate::ingame::FRAMES_BEFORE_EXPIRE_TO_FADE as f32
        } else {
            1.0
        };
        let zoom = 1.0 / view.camera.zoom_ratio();
        let [w, h] = region.size.map(|s| (s * zoom).trunc());
        let x = (p[0] / scale[0] - w / 2.0).trunc();
        let y = (p[1] / scale[1] - h / 2.0).trunc();
        c.image_rgba(
            [x * scale[0], y * scale[1], w * scale[0], h * scale[1]],
            region.uv,
            [1.0, 1.0, 1.0, alpha],
        );
    }
}
/// `InGameUI::postDraw`: the message lines from `MessagePosition` downward, oldest
/// first, in the adjusted `MessageFont`; then from frame 1 the superweapon countdowns,
/// each name right-aligned to `SuperweaponCountdownPosition` and its time left-aligned
/// there, until a line would start below 82% of the view, where "..." stands instead.
/// The military subtitle draws after the messages, the named timers after the
/// superweapons.
fn in_game_text(c: &mut Canvas, player: &Playback) {
    let bar = &player.control_bar;
    let ui = &bar.in_game_ui;
    let state = &player.in_game;
    let [px, py] = crate::text::pixel();
    let font = crate::text::adjust(&ui.message_font, bar.font_adjustment);
    let x = ui.message_position[0] as f32 * px;
    let mut y = ui.message_position[1] as f32 * py;
    for line in state.lines.iter().rev().flatten() {
        let colors = [rgba(line.color), rgba(crate::ingame::drop(line.color))];
        c.text_dropped(x, y, &font, &line.text, colors);
        y += crate::text::height(&font);
    }
    if let Some(caption) = &state.caption {
        military_subtitle(c, bar, caption);
    }
    let normal = crate::text::adjust(&ui.superweapon_normal_font, bar.font_adjustment);
    let ready = crate::text::adjust(&ui.superweapon_ready_font, bar.font_adjustment);
    let x = ui.superweapon_position[0] * WIDTH;
    let mut y = ui.superweapon_position[1] * HEIGHT;
    let black = [0.0, 0.0, 0.0, 1.0];
    for &i in &state.shown {
        let Some(t) = state.timers.get(i) else {
            continue;
        };
        if y >= HEIGHT * 0.82 {
            let flash = rgba(ui.superweapon_flash_color);
            c.text_dropped(x, y, &ready, "...", [flash, black]);
            break;
        }
        let font = if t.bold { &ready } else { &normal };
        let color = rgba(t.color);
        let name = crate::text::width(font, &t.name);
        c.text_dropped(x - name, y, font, &t.name, [color, black]);
        c.text_dropped(x, y, font, &t.time, [color, black]);
        y += crate::text::height(font);
    }
    if state.named_shown {
        named_timers(c, bar, &state.named);
    }
}
/// `postDraw`'s military subtitle: its lines down from MilitaryCaptionPosition (in
/// 800x600 pixels), the first in the title font, with black drops at the text's
/// alpha, and the blinking block after the last letter, as tall as its line's font
/// and 0.8 of that wide.
fn military_subtitle(
    c: &mut Canvas,
    bar: &rgenerals_scenario::templates::ControlBar,
    caption: &crate::ingame::Caption,
) {
    let ui = &bar.in_game_ui;
    let fonts = [
        crate::text::adjust(&ui.caption_title_font, bar.font_adjustment),
        crate::text::adjust(&ui.caption_font, bar.font_adjustment),
    ];
    let [x, mut y] = ui.caption_position.map(|v| v as f32);
    let colors = [
        rgba(caption.color),
        rgba(crate::ingame::drop(caption.color)),
    ];
    let mut block = [x, y, 0.0];
    for (i, line) in caption.lines.iter().enumerate() {
        let font = &fonts[usize::from(i > 0)];
        c.text_dropped(x, y, font, line, colors);
        block = [
            x + crate::text::width(font, line),
            y,
            crate::text::height(font),
        ];
        y += crate::text::height(font);
    }
    if caption.block_drawn {
        let [px, py] = crate::text::pixel();
        let [bx, by, height] = block;
        let width = (height / py * 0.8).trunc() * px;
        c.fill([bx, by, width, height], colors[0]);
    }
}
/// `postDraw`'s named timers: from NamedTimerCountdownPosition upward, right-aligned
/// there when it is right of center, over black drops.
fn named_timers(
    c: &mut Canvas,
    bar: &rgenerals_scenario::templates::ControlBar,
    named: &[crate::ingame::NamedLine],
) {
    let ui = &bar.in_game_ui;
    let normal = crate::text::adjust(&ui.timer_normal_font, bar.font_adjustment);
    let ready = crate::text::adjust(&ui.timer_ready_font, bar.font_adjustment);
    let reverse = ui.timer_position[0] >= 0.5;
    let [x, mut y] = [ui.timer_position[0] * WIDTH, ui.timer_position[1] * HEIGHT];
    for line in named {
        let font = if line.ready { &ready } else { &normal };
        let left = if reverse {
            x - crate::text::width(font, &line.text)
        } else {
            x
        };
        c.text_dropped(
            left,
            y,
            font,
            &line.text,
            [rgba(line.color), [0.0, 0.0, 0.0, 1.0]],
        );
        y -= crate::text::height(font);
    }
}
/// `Mouse::m_highlightPos` in window pixels once the cursor has stood still for the
/// delay: `width * (now - m_highlightUpdateStart) / TooltipFillTime`. It stops growing
/// once past the width and the highlight band, where it no longer shows. None while
/// still delayed.
fn tooltip_sweep(still_ms: u32, delay: u32, fill: u32, width: f32) -> Option<f32> {
    let shown = still_ms.checked_sub(delay)?.min(10 * fill);
    Some((width * shown as f32 / fill as f32).floor())
}
/// A `Mouse::setCursorTooltip` call: the text, its delay in milliseconds (the window's
/// TOOLTIPDELAY, else TooltipDelayTime) and its width factor.
#[derive(Debug, Clone, PartialEq)]
pub struct CursorTip {
    pub text: String,
    /// None for TooltipDelayTime.
    pub delay: Option<u32>,
    pub width: f32,
}
impl CursorTip {
    /// The default delay and width.
    pub fn new(text: impl Into<String>) -> Self {
        CursorTip {
            text: text.into(),
            delay: None,
            width: 1.0,
        }
    }
}
/// `setCursorTooltip`'s word wrap in window pixels: TooltipWidth of the display width
/// times the call's width, 120 when under 10 and at most the display width.
fn tooltip_wrap(display: f32, share: f32, width: f32) -> f32 {
    let pixels = (display * share * width).trunc();
    if pixels < 10.0 {
        120.0
    } else {
        pixels.min(display)
    }
}
/// `Mouse::drawTooltip` in window pixels: the text wrapped at `tooltip_wrap`, 20 right
/// of the cursor (left of it near the right edge, above it near the bottom), in a box
/// two pixels larger, once the cursor has stood still for the tip's delay. The text
/// shows up to m_highlightPos, which sweeps across the width over TooltipFillTime from
/// when the tooltip appeared, under a 15-pixel highlight band; an animated background
/// grows with it. A tooltip given `color` (an object's) uses it as Mouse.ini's
/// alternate text and back colors allow (`setCursorTooltip`).
pub fn draw_cursor_tooltip(
    c: &mut Canvas,
    bar: &rgenerals_scenario::templates::ControlBar,
    tip: &CursorTip,
    cursor: [f32; 2],
    still_ms: u32,
    color: Option<[f32; 3]>,
) {
    let style = &bar.tooltip;
    let delay = tip.delay.unwrap_or(style.delay);
    if tip.text.is_empty() || tooltip_sweep(still_ms, delay, style.fill, 0.0).is_none() {
        return;
    }
    let font = &tooltip_font(bar);
    let (mut text, mut back) = (style.text, style.background);
    if let Some(c) = color {
        let channel = |f: &dyn Fn(f32) -> f32| c.map(|v| f(v) as u8);
        if style.alt_text {
            let [r, g, b] = if style.adjust_alt {
                channel(&|v| (v + 1.0) * 255.0 / 2.0)
            } else {
                channel(&|v| v * 255.0)
            };
            text = [r, g, b, style.text[3]];
        }
        if style.alt_back {
            let [r, g, b] = if style.adjust_alt {
                channel(&|v| (v * 255.0 * 0.5).round())
            } else {
                channel(&|v| v * 255.0)
            };
            back = [r, g, b, style.background[3]];
        }
    }
    let [px, py] = crate::text::pixel();
    let wrap = tooltip_wrap(crate::render::WIDTH / px, style.width, tip.width) * px;
    let lines: Vec<String> = tip
        .text
        .lines()
        .flat_map(|l| crate::text::wrap(font, l.trim(), wrap))
        .collect();
    let width = lines
        .iter()
        .map(|l| crate::text::width(font, l))
        .fold(0.0, f32::max);
    let line = crate::text::height(font);
    let height = lines.len() as f32 * line;
    let [mut x, mut y] = [cursor[0] + 20.0 * px, cursor[1]];
    if x + width + 4.0 * px > crate::render::WIDTH {
        x -= 20.0 * px + width;
    }
    if y + height + 4.0 * py > crate::render::HEIGHT {
        y -= height;
    }
    let sweep = tooltip_sweep(still_ms, delay, style.fill, width / px).unwrap_or(0.0) * px;
    let box_width = if style.animate_background {
        width.min(sweep)
    } else {
        width
    };
    let size = [box_width + 2.0 * px, height + 2.0 * py];
    c.fill([x, y, size[0], size[1]], rgba(back));
    box_and_border(c, [x, y, size[0], size[1]], [0; 4], style.border);
    let left = x + 2.0 * px;
    let band = [left + sweep - TIP_HIGHLIGHT_WIDTH * px, left + sweep];
    let shadow = rgba(style.shadow);
    for (row, l) in lines.iter().enumerate() {
        let at = [left, y + py + row as f32 * line];
        c.text_dropped_clipped(at, font, l, [rgba(text), shadow], [left, left + sweep]);
        c.text_dropped_clipped(at, font, l, [rgba(style.highlight), shadow], band);
    }
}
/// The tooltip font (`Mouse::reset`): Language.ini's TooltipFontName, else Mouse.ini's
/// font, grown with the resolution.
pub fn tooltip_font(bar: &rgenerals_scenario::templates::ControlBar) -> Font {
    match bar.language_fonts.contains_key("TooltipFontName") {
        true => bar_language_font(bar, "TooltipFontName", true),
        false => crate::text::adjust(&bar.tooltip.font, bar.font_adjustment),
    }
}
/// `InGameUI` mouse-over: the object's display name, with a warehouse's remaining cash
/// (`TOOLTIP:SupplyWarehouse`) and, in a skirmish, a playable owner's name on a second
/// line, drawn as `Mouse::drawTooltip` while its cell is clear and the cursor has
/// stood still for TooltipDelayTime.
fn cursor_tooltip(c: &mut Canvas, hud: &Hud, view: &View) {
    let player = hud.player;
    if hud.drag.is_some()
        || c.fade.is_some()
        || tooltip_sweep(hud.still_ms, player.control_bar.tooltip.delay, 1, 0.0).is_none()
        || hit_test(player, view.radar.as_ref(), hud.generals, hud.cursor).is_some()
    {
        return;
    }
    let Some(crate::input::Pick::Actor(picked)) = crate::input::pick(view, player, hud.cursor)
    else {
        return;
    };
    let core = player.world.core();
    if !core
        .object(picked)
        .is_some_and(|o| crate::presentation::visible(player, view, o))
    {
        return;
    }
    // A mob member's hint is its nexus's.
    let Some(id) = crate::input::moused_over(view, player, hud.cursor) else {
        return;
    };
    let Some(o) = core.object(id) else { return };
    // Neutrals and enemies see a disguise's name, owner and color.
    let template = core
        .disguised_as(id)
        .filter(|_| crate::presentation::sees_disguise(player, o))
        .unwrap_or(o.template);
    let owner = crate::presentation::apparent_owner(player, o);
    let template = &player.templates[template].name;
    let Some(name) = player
        .control_bar
        .names
        .get(template)
        .filter(|n| !n.is_empty())
    else {
        return;
    };
    let mut text = name.clone();
    if let Some(cash) = crate::presentation::supply_cash(player, view, id)
        && let Some(format) = player.control_bar.text.get("tooltip:supplywarehouse")
    {
        text += &printf(format, &[cash as f64]);
    }
    let core = player.world.core();
    if let Some(owner) = player_name(core, &player.control_bar, owner) {
        text = format!("{text}\n{owner}");
    }
    // UseTooltipAltBackColor with AdjustTooltipAltColor: half the tooltip color, at
    // TooltipBackgroundColor's alpha. A disguise shows its player's color and a
    // garrisonable container its apparent controller's; anything else its indicator
    // color (a script's custom color, else its owner's, at night the night color).
    let disguised = core
        .disguised_player(id)
        .filter(|_| crate::presentation::sees_disguise(player, o));
    let house = if let Some(p) = disguised {
        crate::presentation::house(player, p)
    } else if core.garrisonable(id) {
        crate::presentation::house(player, owner)
    } else if let Some(c) = o.custom_color {
        [16, 8, 0].map(|s| ((c >> s) & 0xff) as f32 / 255.0)
    } else {
        crate::presentation::model_house(player, o.actor.player, view.night())
    };
    let color = (house != crate::ghost::NO_HOUSE).then_some(house);
    let tip = CursorTip::new(text);
    draw_cursor_tooltip(
        c,
        &player.control_bar,
        &tip,
        hud.cursor,
        hud.still_ms,
        color,
    );
}

/// `GUI:Victory` or `GUI:Defeat` once the local player's match is decided.
/// The end-of-game message window the scripts opened (`ScriptActions::doVictory`,
/// `doDefeat`, `doLocalDefeat`): Victorious.wnd, Defeat.wnd, LocalDefeat.wnd or
/// ObserverQuit.wnd over the game.
fn ending(c: &mut Canvas, hud: &Hud) {
    use rgenerals_sim::scripts::Outcome;
    let Some((outcome, _)) = hud
        .player
        .world
        .core()
        .script_engine()
        .and_then(|e| e.ending.window)
    else {
        return;
    };
    let prefix = match outcome {
        Outcome::Victory => "Victorious.wnd:",
        Outcome::Defeat => "Defeat.wnd:",
        Outcome::LocalDefeat => "LocalDefeat.wnd:",
        Outcome::Observer => "ObserverQuit.wnd:",
    };
    draw_layout(c, &hud.skin(), prefix, |_, _| Some(Look::default()));
}

/// Health bars over the selection and the moused-over object, and the drag box.
fn world_markers(c: &mut Canvas, hud: &Hud, view: &View) {
    let player = hud.player;
    let mut ids = crate::input::selection(player);
    if let Some(id) = crate::input::moused_over(view, player, hud.cursor)
        && !ids.contains(&id)
    {
        ids.push(id);
    }
    // Drawable::drawIconUI order: health bar, healing icon, ammo and container pips,
    // then veterancy over them; none while a script fade is on or after
    // OPTIONS_SET_DRAWICON_UI_MODE turned GameLogic's drawIconUI off.
    let icons = (player.world.core().script_engine()).and_then(|e| e.presentation.draw_icon_ui)
        != Some(false);
    if c.fade.is_none() && icons {
        for &id in &ids {
            health_bar(c, player, view, id);
        }
        emoticons(c, hud, view);
        captions(c, hud, view);
        construct_percents(c, hud, view);
        healing_icons(c, hud, view);
        bombed_icons(c, hud, view);
        enthusiastic_icons(c, hud, view);
        disabled_icons(c, hud, view);
        for &id in &ids {
            ammo_pips(c, hud, view, id);
            container_pips(c, hud, view, id);
        }
        veterancy_icons(c, hud, view);
    }
    // GameClient::flushTextBearingDrawables draws group numerals last, over the bars.
    // drawsAnyUIText: selected units with a control group or a formation.
    // Drawable::drawUIText: the controlling player's getSquadNumberForObject.
    let core = player.world.core();
    for id in crate::input::selection(player) {
        let digit = core
            .object(id)
            .and_then(|o| core.squad_number(o.actor.player, id));
        group_number(c, player, view, id, digit);
    }
    if let Some(start) = hud.drag {
        let [x0, y0] = start;
        let [x1, y1] = hud.cursor;
        let at = [x0.min(x1), y0.min(y1), (x1 - x0).abs(), (y1 - y0).abs()];
        c.open_rect(at, [0.0, 1.0, 0.0, 1.0]);
    }
}
/// `computeHealthRegion`: the health box's top-left corner and width in display pixels,
/// and the canvas units per display pixel.
fn health_region(player: &Playback, view: &View, id: u32) -> Option<([f32; 2], f32, [f32; 2])> {
    let core = player.world.core();
    let o = core.object(id)?;
    let g = core.partition()?.entry(id)?.geometry;
    if player.templates[o.template].is_kind_of("IGNORED_IN_GUI") {
        return None;
    }
    // getHealthBoxPosition: 10 above the geometry's top, moved by the health box
    // offset (a mob's members' mean position).
    let height = core.object_height(id).unwrap_or(0.0) + 10.0;
    let [dx, dy, dz] = core.health_box_offset(id);
    let center = view.camera.project([
        o.position[0] + dx,
        o.position[2] + height + dz,
        o.position[1] + dy,
    ])?;
    // getHealthBoxDimensions adds the major and minor radii; widths scale by 1 / zoom.
    let minor = if g.shape == Shape::Box {
        g.minor
    } else {
        g.major
    };
    let width = (g.major + minor).clamp(20.0, 150.0) * 2.0 / view.camera.zoom_ratio();
    let scale = [
        WIDTH / view.camera.screen[0],
        HEIGHT / view.camera.screen[1],
    ];
    let origin = [
        center[0] / scale[0] - width * 0.45,
        center[1] / scale[1] - 1.5,
    ];
    Some((origin, width, scale))
}
/// `Drawable::drawUIText`: the `NUMBER:n` numeral at DrawGroupInfo's pixel or
/// health-box-width offset from the health box, in its text color (or the owner's)
/// over its drop shadow, in Language.ini's DrawGroupInfoFont else its own font.
fn group_number(c: &mut Canvas, player: &Playback, view: &View, id: u32, digit: Option<usize>) {
    let core = player.world.core();
    let Some(o) = core.object(id) else {
        return;
    };
    if o.actor.health <= 0.0 {
        return;
    }
    let Some((origin, width, scale)) = health_region(player, view, id) else {
        return;
    };
    let info = &player.control_bar.draw_group;
    let font = match player.control_bar.language_fonts.get("DrawGroupInfoFont") {
        Some(_) => language_font(player, "DrawGroupInfoFont", false),
        None => info.font.clone(),
    };
    let color = if info.use_player_color {
        let [r, g, b] = crate::presentation::house(player, o.actor.player);
        [r, g, b, 1.0]
    } else {
        rgba(info.colors[0])
    };
    let [px, py] = crate::text::pixel();
    let [dx, dy] = info.shadow_offset.map(|v| v as f32);
    let mut draw = |x: f32, y: f32, text: &str| {
        c.text(x + dx * px, y + dy * py, &font, text, rgba(info.colors[1]));
        c.text(x, y, &font, text, color);
    };
    if let Some(digit) = digit {
        let offset = |(pixel, v): (bool, f32)| if pixel { v } else { width * v };
        let x = (origin[0] + offset(info.position[0])) * scale[0];
        let y = (origin[1] + offset(info.position[1])) * scale[1];
        draw(x, y, &digit.to_string());
    }
    if o.formation_id != 0 {
        // LABEL:FORMATION right of the health box center: half its width at the
        // 1.3 / zoom icon scale, plus 10 pixels.
        let x = origin[0] + width * 0.45 + width * 1.3 * 0.5 + 10.0;
        let y = origin[1] + 1.5;
        let letter = crate::ingame::text(&player.control_bar, "LABEL:FORMATION");
        draw(x * scale[0], y * scale[1], letter);
    }
}
/// `Drawable::drawHealthBar` in `computeHealthRegion`'s display-pixel box, drawn on the
/// stretched canvas.
fn health_bar(c: &mut Canvas, player: &Playback, view: &View, id: u32) {
    let core = player.world.core();
    let (Some(o), Some((origin, width, scale))) =
        (core.object(id), health_region(player, view, id))
    else {
        return;
    };
    let max = player.world.max_health(id);
    if player.templates[o.template].is_kind_of("FORCEATTACKABLE")
        || max == 0.0
        || o.actor.health == 0.0
    {
        return;
    }
    let rect = |x: f32, y: f32, w: f32, h: f32| {
        [
            (origin[0] + x) * scale[0],
            (origin[1] + y) * scale[1],
            w * scale[0],
            h * scale[1],
        ]
    };
    let ratio = o.actor.health / max;
    let site = core
        .construction_report()
        .and_then(|r| r.sites.get(&id))
        .is_some_and(|s| s.under_construction);
    let (color, outline) = if site || o.disabled(player.world.tick()) {
        // Blue to cyan.
        ([0.0, ratio, 1.0], [0.0, ratio * 0.5, 0.5])
    } else {
        let mut inner = if ratio >= 0.5 {
            [1.0 - (ratio - 0.5) / 0.5, 1.0]
        } else {
            [1.0, 1.0 - (0.5 - ratio) / 0.5]
        };
        let outer = [inner[0] * 0.5, inner[1] * 0.5, 0.0];
        match core.body_damage(id) {
            // Averaged with red, or with green while pristine.
            Some(BodyDamage::ReallyDamaged) => inner = [(1.0 + inner[0]) * 0.5, inner[1] * 0.5],
            Some(BodyDamage::Damaged) => {}
            _ => inner = [inner[0] * 0.5, (1.0 + inner[1]) * 0.5],
        }
        ([inner[0], inner[1], 0.0], outer)
    };
    let outline = [outline[0], outline[1], outline[2], 1.0];
    c.fill(rect(0.0, 0.0, width, 1.0), outline);
    c.fill(rect(0.0, 2.0, width, 1.0), outline);
    c.fill(rect(0.0, 1.0, 1.0, 1.0), outline);
    c.fill(rect(width - 1.0, 1.0, 1.0, 1.0), outline);
    c.fill(
        rect(1.0, 1.0, (width - 2.0) * ratio, 1.0),
        [color[0], color[1], color[2], 1.0],
    );
}
/// `Drawable::drawEmoticon` for every drawn object, dead or alive, with a script
/// emoticon: its Anim2D from the frame it was set, at the frame's own size, centered
/// on the health box and standing on its bottom edge.
fn emoticons(c: &mut Canvas, hud: &Hud, view: &View) {
    let player = hud.player;
    let core = player.world.core();
    let tick = player.world.tick();
    for (&id, (name, since, _)) in &player.in_game.emoticons {
        let Some(o) = core.object(id) else {
            continue;
        };
        if !crate::presentation::presented(core, &o.actor)
            || !crate::presentation::visible(player, view, o)
        {
            continue;
        }
        let (Some(anim), Some((origin, width, scale))) = (
            crate::ui_art::Anim::of(&player.control_bar, name),
            health_region(player, view, id),
        ) else {
            continue;
        };
        let frame = anim.frame(0, tick.saturating_sub(*since) / anim.delay.max(1));
        let Some(region) = hud.art(anim.images[frame]) else {
            continue;
        };
        let [w, h] = region.size;
        // The health box is three pixels high.
        let x = (origin[0] + width * 0.5 - w * 0.5) as i32 as f32;
        let y = origin[1] + 3.0 - h;
        c.image(
            [x * scale[0], y * scale[1], w * scale[0], h * scale[1]],
            region.uv,
            [1.0; 3],
        );
    }
}
/// `Drawable::drawHealing` for every drawn, living object: its `TheDrawableIconNames`
/// animation (StructureHeal, VehicleHeal or DefaultHeal, the wrench or cross) at the
/// frame's own size (SCALE_ICONS_WITH_ZOOM_ML is off), centered at three quarters of
/// the health box width and standing on it. The randomized start frame is the
/// object's ID rather than a client random draw.
fn healing_icons(c: &mut Canvas, hud: &Hud, view: &View) {
    let player = hud.player;
    let core = player.world.core();
    let tick = player.world.tick();
    for o in core.objects() {
        let id = o.actor.id;
        if o.actor.health <= 0.0
            || !core.healing_icon(id)
            || !crate::presentation::presented(core, &o.actor)
            || !crate::presentation::visible(player, view, o)
        {
            continue;
        }
        let t = &player.templates[o.template];
        let name = if t.is_kind_of("STRUCTURE") {
            "StructureHeal"
        } else if t.is_kind_of("VEHICLE") {
            "VehicleHeal"
        } else {
            "DefaultHeal"
        };
        let (Some(anim), Some((origin, width, scale))) = (
            crate::ui_art::Anim::of(&player.control_bar, name),
            health_region(player, view, id),
        ) else {
            continue;
        };
        let start = if anim.randomize {
            id as usize % anim.images.len()
        } else {
            0
        };
        let frame = anim.frame(start, tick / anim.delay.max(1));
        let Some(region) = hud.art(anim.images[frame]) else {
            continue;
        };
        let [w, h] = region.size;
        let x = origin[0] + width * 0.75 - w * 0.5;
        let y = origin[1] - h;
        c.image(
            [x * scale[0], y * scale[1], w * scale[0], h * scale[1]],
            region.uv,
            [1.0; 3],
        );
    }
}
/// `Drawable::drawEnthusiastic`: a living unit in a propaganda tower's range
/// (ENTHUSIASTIC, with the Subliminal art once SUBLIMINAL) shows its PING_PONG cross
/// below the health box, a quarter of the way in: full size for a structure or huge
/// vehicle, three quarters for a vehicle, half for the rest.
fn enthusiastic_icons(c: &mut Canvas, hud: &Hud, view: &View) {
    use rgenerals_sim::objects::bonus::{ENTHUSIASTIC, SUBLIMINAL};
    let player = hud.player;
    let core = player.world.core();
    let tick = player.world.tick();
    for o in core.objects() {
        let id = o.actor.id;
        let flags = core.weapon_bonus_conditions(id).unwrap_or(0);
        if o.actor.health <= 0.0
            || flags & (1 << ENTHUSIASTIC) == 0
            || !crate::presentation::presented(core, &o.actor)
            || !crate::presentation::visible(player, view, o)
        {
            continue;
        }
        let name = if flags & (1 << SUBLIMINAL) != 0 {
            "Subliminal"
        } else {
            "Enthusiastic"
        };
        let (Some(anim), Some((origin, width, scale))) = (
            crate::ui_art::Anim::of(&player.control_bar, name),
            health_region(player, view, id),
        ) else {
            continue;
        };
        let start = if anim.randomize {
            id as usize % anim.images.len()
        } else {
            0
        };
        let Some(region) = hud.art(anim.images[anim.frame(start, tick / anim.delay.max(1))]) else {
            continue;
        };
        let t = &player.templates[o.template];
        let size = if t.is_kind_of("STRUCTURE") || t.is_kind_of("HUGE_VEHICLE") {
            1.0
        } else if t.is_kind_of("VEHICLE") {
            0.75
        } else {
            0.5
        };
        let [w, h] = region.size.map(|v| (v * size) as i32 as f32);
        let x = (origin[0] + (width as i32 as f32) * 0.25 - w * 0.5) as i32 as f32;
        // The health box is three pixels high.
        let y = (origin[1] + 3.0 + h * 0.25) as i32 as f32;
        c.image(
            [x * scale[0], y * scale[1], w * scale[0], h * scale[1]],
            region.uv,
            [1.0; 3],
        );
    }
}
/// `Drawable::drawBombed` on every drawn charge (StickyBombUpdate) with a target: its own
/// health box holds the BombRemote light, and for a timed bomb the BombTimed countdown
/// over it, both 65% of the box wide and centered 5 pixels below its middle. The
/// countdown starts at the seconds left (at most the animation's last frame) and ticks
/// down once a second from the frame the bomb was set (the icon's creation when drawn
/// at once).
fn bombed_icons(c: &mut Canvas, hud: &Hud, view: &View) {
    const BOMB_ICON_EXTRA_OFFSET: i32 = 5;
    let player = hud.player;
    let core = player.world.core();
    let tick = player.world.tick();
    let (Some(remote), Some(timed)) = (
        crate::ui_art::Anim::of(&player.control_bar, "BombRemote"),
        crate::ui_art::Anim::of(&player.control_bar, "BombTimed"),
    ) else {
        return;
    };
    // The local player's car bomb carries the CarBomb clock, half the box wide.
    if let Some(car) = crate::ui_art::Anim::of(&player.control_bar, "CarBomb") {
        for o in core.objects() {
            let id = o.actor.id;
            if o.actor.health <= 0.0
                || !core.car_bomb(id)
                || Some(o.actor.player) != player.local
                || !crate::presentation::presented(core, &o.actor)
                || !crate::presentation::visible(player, view, o)
            {
                continue;
            }
            let Some((origin, width, scale)) = health_region(player, view, id) else {
                continue;
            };
            let Some(region) = hud.art(car.images[car.frame(0, tick / car.delay.max(1))]) else {
                continue;
            };
            let [w, h] = region.size;
            let size = (width * 0.5) as i32 as f32;
            let height = (size / w * h) as i32 as f32;
            let x = (origin[0] + width * 0.5 - size * 0.5) as i32 as f32;
            let y = ((origin[1] + 1.5) as i32 + BOMB_ICON_EXTRA_OFFSET) as f32;
            c.image(
                [
                    x * scale[0],
                    y * scale[1],
                    size * scale[0],
                    height * scale[1],
                ],
                region.uv,
                [1.0; 3],
            );
        }
    }
    for o in core.objects() {
        let id = o.actor.id;
        let Some((_, die, since)) = core.sticky_bomb(id) else {
            continue;
        };
        if o.actor.health <= 0.0
            || !crate::presentation::presented(core, &o.actor)
            || !crate::presentation::visible(player, view, o)
        {
            continue;
        }
        let Some((origin, width, scale)) = health_region(player, view, id) else {
            continue;
        };
        let steps = |anim: &crate::ui_art::Anim| tick.saturating_sub(since) / anim.delay.max(1);
        let mut frames = vec![(&remote, remote.frame(0, steps(&remote)))];
        if let Some(die) = die {
            let last = timed.images.len() - 1;
            let seconds = (die.saturating_sub(since) as f32 / 30.0).ceil() as usize;
            let start = last - seconds.min(last);
            frames.push((&timed, timed.frame(start, steps(&timed))));
        }
        // A timed charge sizes both images from its clock's current frame.
        let Some([w, h]) = frames
            .last()
            .and_then(|(anim, frame)| hud.art(anim.images[*frame]))
            .map(|r| r.size)
        else {
            continue;
        };
        let size = (width * 0.65) as i32 as f32;
        let height = (size / w * h) as i32 as f32;
        let x = (origin[0] + width * 0.5 - size * 0.5) as i32 as f32;
        let y = ((origin[1] + 1.5) as i32 + BOMB_ICON_EXTRA_OFFSET) as f32;
        for (anim, frame) in frames {
            let Some(region) = hud.art(anim.images[frame]) else {
                continue;
            };
            c.image(
                [
                    x * scale[0],
                    y * scale[1],
                    size * scale[0],
                    height * scale[1],
                ],
                region.uv,
                [1.0; 3],
            );
        }
    }
}
/// `Drawable::drawAmmo` for the local player's selected or moused-over object: one
/// `SCPAmmoFull` pip per remaining shot and `SCPAmmoEmpty` for the rest of the clip of
/// its ShowsAmmoPips weapon, left-aligned with the health box, one pixel apart, at
/// GameData's AmmoPipWorldOffset above the object's top and AmmoPipScreenOffset
/// (times the bounding sphere) below it, at the images' own size.
fn ammo_pips(c: &mut Canvas, hud: &Hud, view: &View, id: u32) {
    let player = hud.player;
    let core = player.world.core();
    let (Some(o), Some((origin, _, scale)), Some((total, full))) = (
        core.object(id),
        health_region(player, view, id),
        core.ammo_pips(id),
    ) else {
        return;
    };
    if player.local != Some(o.actor.player) || o.actor.health <= 0.0 {
        return;
    }
    let (Some(full_image), Some(empty_image), Some(g)) = (
        hud.art("SCPAmmoFull"),
        hud.art("SCPAmmoEmpty"),
        core.partition()
            .and_then(|p| p.entry(id))
            .map(|e| e.geometry),
    ) else {
        return;
    };
    let (world, screen) = player.control_bar.ammo_pip_offsets;
    let height = core.object_height(id).unwrap_or(0.0);
    let Some(center) = view.camera.project([
        o.position[0] + world[0],
        o.position[2] + world[2] + height,
        o.position[1] + world[1],
    ]) else {
        return;
    };
    let sphere = rgenerals_sim::projectile::bounds(g.shape, g.major, g.minor, height).sphere;
    let [w, h] = empty_image.size;
    let mut x = origin[0];
    let y = center[1] / scale[1] + (screen[1] * sphere).trunc() + 1.0;
    for i in 0..total {
        let region = if i < full { full_image } else { empty_image };
        c.image(
            [x * scale[0], y * scale[1], w * scale[0], h * scale[1]],
            region.uv,
            [1.0; 3],
        );
        x += w + 1.0;
    }
}
/// `Drawable::drawCaption` for every shown beacon with MSG_SET_BEACON_TEXT's text:
/// centered on the geometry's center over a translucent black box with a dark border,
/// in InGameUI's DrawableCaptionColor with a black drop shadow.
fn captions(c: &mut Canvas, hud: &Hud, view: &View) {
    let player = hud.player;
    let core = player.world.core();
    let font = language_font(player, "DrawableCaptionFont", true);
    let color = rgba(player.control_bar.in_game_ui.drawable_caption_color);
    for o in core.objects() {
        let id = o.actor.id;
        let Some(text) = core.caption(id) else {
            continue;
        };
        // Drawable::setCaptionText filters the caption it shows.
        let text = &player.control_bar.language_filter.filter_line(text);
        if player.beacons.hidden.contains(&id)
            || !crate::presentation::presented(core, &o.actor)
            || !crate::presentation::visible(player, view, o)
        {
            continue;
        }
        let height = core.object_height(id).unwrap_or(0.0);
        let center = (core.partition().and_then(|p| p.entry(id))).map_or(0.0, |e| {
            let g = e.geometry;
            rgenerals_sim::projectile::bounds(g.shape, g.major, g.minor, height).center
        });
        let Some(at) = view
            .camera
            .project([o.position[0], o.position[2] + center, o.position[1]])
        else {
            continue;
        };
        let (width, tall) = (crate::text::width(&font, text), crate::text::height(&font));
        let [x, y] = [(at[0] - (width / 2.0).trunc()).trunc(), at[1].trunc()];
        box_and_border(
            c,
            [x - 1.0, y - 1.0, width + 2.0, tall + 2.0],
            [0, 0, 0, 125],
            [20, 20, 20, 255],
        );
        c.text_dropped(x, y, &font, text, [color, TEXT[1]]);
    }
}
/// `Drawable::drawConstructPercent` for every drawn structure under construction and not
/// sold: CONTROLBAR:UnderConstructionDesc, white with a black drop shadow, centered on the
/// geometry's center.
fn construct_percents(c: &mut Canvas, hud: &Hud, view: &View) {
    let player = hud.player;
    let core = player.world.core();
    let Some(report) = core.construction_report() else {
        return;
    };
    let format = player
        .control_bar
        .text
        .get("controlbar:underconstructiondesc")
        .map_or("%.0f%%", String::as_str);
    let font = language_font(player, "DrawableCaptionFont", true);
    for (&id, site) in &report.sites {
        let Some(o) = core.object(id) else { continue };
        if !site.under_construction
            || o.sold()
            || !crate::presentation::presented(core, &o.actor)
            || !crate::presentation::visible(player, view, o)
        {
            continue;
        }
        let height = core.object_height(id).unwrap_or(0.0);
        let Some(g) = core
            .partition()
            .and_then(|p| p.entry(id))
            .map(|e| e.geometry)
        else {
            continue;
        };
        let center = rgenerals_sim::projectile::bounds(g.shape, g.major, g.minor, height).center;
        let Some(at) = view
            .camera
            .project([o.position[0], o.position[2] + center, o.position[1]])
        else {
            continue;
        };
        let text = printf(format, &[f64::from(site.percent)]);
        c.text_dropped(
            at[0] - crate::text::width(&font, &text) / 2.0,
            at[1],
            &font,
            &text,
            TEXT,
        );
    }
}
/// `Drawable::drawDisabled`: the looping Disabled lightning on the health box's left,
/// standing on it, while DISABLED_HACKED, PARALYZED, EMP, SUBDUED or UNDERPOWERED. The
/// animation runs from the logic clock rather than from the icon's creation.
fn disabled_icons(c: &mut Canvas, hud: &Hud, view: &View) {
    let player = hud.player;
    let core = player.world.core();
    let tick = player.world.tick();
    let Some(anim) = crate::ui_art::Anim::of(&player.control_bar, "Disabled") else {
        return;
    };
    for o in core.objects() {
        let d = o.disabled_types(tick);
        if !(d.hacked || d.paralyzed || d.emp || d.subdued || d.underpowered)
            || o.actor.health <= 0.0
            || !crate::presentation::presented(core, &o.actor)
            || !crate::presentation::visible(player, view, o)
        {
            continue;
        }
        let Some((origin, _, scale)) = health_region(player, view, o.actor.id) else {
            continue;
        };
        let frame = anim.frame(0, tick / anim.delay.max(1));
        let Some(region) = hud.art(anim.images[frame]) else {
            continue;
        };
        let [w, h] = region.size;
        c.image(
            [
                origin[0] * scale[0],
                (origin[1] - h) * scale[1],
                w * scale[0],
                h * scale[1],
            ],
            region.uv,
            [1.0; 3],
        );
    }
}
/// `Drawable::drawContained` for the local player's selected or moused-over, non-empty
/// container: getContainMax pips (`getContainerPipsToShow`), left-aligned with the
/// health box, one pixel apart, at GameData's ContainerPipWorldOffset above the
/// object's top and ContainerPipScreenOffset bounding spheres down. Full pips are
/// tinted green for the infantry riders, then blue; empty ones sit a pixel lower.
fn container_pips(c: &mut Canvas, hud: &Hud, view: &View, id: u32) {
    let player = hud.player;
    let core = player.world.core();
    let (Some(o), Some((origin, _, scale)), Some((total, full, infantry))) = (
        core.object(id),
        health_region(player, view, id),
        core.container_pips(id),
    ) else {
        return;
    };
    if player.local != Some(o.actor.player) || o.actor.health <= 0.0 || full == 0 {
        return;
    }
    let (Some(full_image), Some(empty_image), Some(g)) = (
        hud.art("SCPPipFull"),
        hud.art("SCPPipEmpty"),
        core.partition()
            .and_then(|p| p.entry(id))
            .map(|e| e.geometry),
    ) else {
        return;
    };
    let (world, screen) = player.control_bar.container_pip_offsets;
    let height = core.object_height(id).unwrap_or(0.0);
    let Some(center) = view.camera.project([
        o.position[0] + world[0],
        o.position[2] + world[2] + height,
        o.position[1] + world[1],
    ]) else {
        return;
    };
    let sphere = rgenerals_sim::projectile::bounds(g.shape, g.major, g.minor, height).sphere;
    let [w, h] = empty_image.size;
    let mut x = origin[0];
    let y = center[1] / scale[1] + (screen[1] * sphere).trunc();
    for i in 0..total {
        let (region, dy, tint) = if i < full {
            let tint = if i < infantry {
                [0.0, 1.0, 0.0]
            } else {
                [0.0, 0.0, 1.0]
            };
            (full_image, 0.0, tint)
        } else {
            (empty_image, 1.0, [1.0; 3])
        };
        c.image(
            [
                x * scale[0],
                (y + dy) * scale[1],
                w * scale[0],
                h * scale[1],
            ],
            region.uv,
            tint,
        );
        x += w + 1.0;
    }
}
/// `Drawable::drawVeterancy` for every drawn, living object with a rank: SCVeter1-3 at
/// its own size, its top-left corner a pixel right of and below the health box
/// position plus 1.3 x half the zoomed box width (drawn last, over the pips).
fn veterancy_icons(c: &mut Canvas, hud: &Hud, view: &View) {
    let player = hud.player;
    let core = player.world.core();
    for o in core.objects() {
        let id = o.actor.id;
        let image = match core.veterancy_of(id).map_or(0, |(_, level)| level) {
            1 => "SCVeter1",
            2 => "SCVeter2",
            3 => "SCVeter3",
            _ => continue,
        };
        if o.actor.health <= 0.0
            || !crate::presentation::presented(core, &o.actor)
            || !crate::presentation::visible(player, view, o)
        {
            continue;
        }
        let (Some(region), Some((origin, width, scale))) =
            (hud.art(image), health_region(player, view, id))
        else {
            continue;
        };
        let x = origin[0] + width * 0.45 + width * 1.3 * 0.5 + 1.0;
        let y = origin[1] + 1.5 + 1.0;
        let [w, h] = region.size;
        c.image(
            [x * scale[0], y * scale[1], w * scale[0], h * scale[1]],
            region.uv,
            [1.0; 3],
        );
    }
}
/// `W3DLeftHUDDraw` and `W3DRadar::draw` inside LeftHUD's one-pixel frame while the
/// player has a radar (`Player::hasRadar`): map-aspect bars, the terrain image, object
/// blips, the shroud, hero icons, radar events and the view box.
fn radar(c: &mut Canvas, player: &Playback, view: &View, events: &[crate::sounds::RadarEvent]) {
    let (Some(r), Some(w)) = (&view.radar, window(player, &format!("{BAR}LeftHUD"))) else {
        return;
    };
    let core = player.world.core();
    if player.local.is_some() && !core.radar_on(player.local) {
        return;
    }
    let f = |v: i32| v as f32;
    let [x0, y0, x1, y1] = w.rect;
    let area @ [px, py, width, height] = [x0 + 1, y0 + 1, x1 - x0 - 2, y1 - y0 - 2];
    let (ul, lr) = r.draw_positions(area);
    let (black, gray) = (
        [0.0, 0.0, 0.0, 1.0],
        [50.0 / 255.0, 50.0 / 255.0, 50.0 / 255.0, 1.0],
    );
    let bars = if r.wide(area) {
        [
            [px, py, width, ul[1] - py - 1],
            [px, lr[1] + 1, width, py + height - lr[1] - 1],
            [px, ul[1], width, 1],
            [px, lr[1] + 1, width, 1],
        ]
    } else {
        [
            [px, py, ul[0] - px - 1, height],
            [lr[0] + 1, py, width - (lr[0] - px) - 1, height],
            [ul[0], py, 1, height],
            [lr[0] + 1, py, 1, height],
        ]
    };
    for (i, [x, y, w, h]) in bars.into_iter().enumerate() {
        if w > 0 && h > 0 {
            c.fill([f(x), f(y), f(w), f(h)], if i < 2 { black } else { gray });
        }
    }
    let image = [f(ul[0]), f(ul[1]), f(lr[0] - ul[0]), f(lr[1] - ul[1])];
    if let Some(region) = view.art.regions.get(crate::radar::IMAGE) {
        c.image(image, region.uv, [1.0; 3]);
    }
    // A radar texel (y up) on the screen.
    let (cw, ch) = (image[2] / CELLS as f32, image[3] / CELLS as f32);
    let texel = |[x, y]: [i32; 2]| {
        [
            image[0] + f(x) * cw,
            image[1] + f(CELLS - 1 - y) * ch,
            cw,
            ch,
        ]
    };
    let sample = [r.size[0] / CELLS as f32, r.size[1] / CELLS as f32];
    let to_radar = |p: [f32; 2]| [0, 1].map(|i| (p[i] / sample[i]).clamp(-1e6, 1e6) as i32);
    let legal = |[x, y]: [i32; 2]| (0..CELLS).contains(&x) && (0..CELLS).contains(&y);
    // Radar::addObject: other players' objects, then the local player's, each list
    // ascending by RadarPriority with the newest first.
    let fogged = |id| {
        player.local.is_some_and(|local| {
            !view.reveal
                && crate::ghost::mobile_status(core, local, id) > crate::ghost::Status::Partial
        })
    };
    let mut blips = vec![];
    let mut heroes = vec![];
    for o in core.objects() {
        let template = &player.templates[o.template];
        let priority = player.control_bar.radar_priorities.get(&template.name);
        let id = o.actor.id;
        // isPriorityVisible: RADAR_PRIORITY_INVALID and NOT_ON_RADAR never show.
        let Some(&priority) = priority.filter(|&&p| p >= 2) else {
            continue;
        };
        let local = Some(o.actor.player) == player.local;
        if core.contained_by(id).is_some() {
            continue;
        }
        if local && template.is_kind_of("HERO") {
            heroes.push(o.position);
        }
        // RADAR_PRIORITY_LOCAL_UNIT_ONLY shows only to its owner.
        if fogged(id) || priority == 4 && !local && player.local.is_some() {
            continue;
        }
        let mut alpha = 1.0;
        if core.stealthed(id) {
            let enemy = player
                .local
                .is_some_and(|l| core.player_enemies(l, o.actor.player));
            if enemy && core.stealthed_undetected(id) && core.disguised_as(id).is_none() {
                continue;
            }
            // Stealthed blips twinkle over a second, from alpha 32.
            let scale = (player.world.tick() % 30) as f32 / 15.0;
            let a = if scale > 0.0 {
                (scale - 1.0) * 223.0 + 32.0
            } else {
                32.0
            };
            alpha = f32::from(a as i32 as u8) / 255.0;
        }
        // Radar::addObject: the controlling player's color, a mission's map players
        // included, or for neutrals and enemies a disguise's player's. A script's
        // custom indicator color comes first (getIndicatorColor). A player without
        // any color (a scenario without map sides) shows gray.
        let owner = crate::presentation::apparent_owner(player, o);
        let [red, green, blue] = if o.custom_color.is_some() {
            crate::presentation::indicator_color(
                player.world.core(),
                &player.control_bar,
                player.local,
                o,
            )
        } else {
            match crate::presentation::house(player, owner) {
                crate::ghost::NO_HOUSE => [0.7, 0.7, 0.7],
                house => house,
            }
        };
        let key = (local, priority, std::cmp::Reverse(id));
        blips.push((
            key,
            to_radar([o.position[0], o.position[1]]),
            [red, green, blue, alpha],
        ));
    }
    blips.sort_by_key(|b| b.0);
    for (_, [x, y], color) in blips {
        for p in [[x, y], [x + 1, y], [x + 1, y + 1], [x, y + 1]] {
            if legal(p) {
                c.fill(texel(p), color);
            }
        }
    }
    // W3DRadar::setShroudLevel: black, alpha 255 shrouded and 127 fogged, per texel.
    let fog = &view.fog;
    if player.local.is_some() && core.shroud().is_some() && !view.reveal && fog.inv > 0.0 {
        let mut shroud = vec![0u8; (CELLS * CELLS) as usize];
        for sy in 0..fog.counts[1] {
            for sx in 0..fog.counts[0] {
                let level = fog.pixels[(sy * fog.counts[0] + sx) as usize];
                let alpha = if level == fog.levels[2] {
                    0
                } else if level == fog.levels[1] {
                    127
                } else {
                    255
                };
                let corner = |i: u32, j: u32| {
                    r.world_to_radar([
                        fog.lo[0] + i as f32 / fog.inv,
                        fog.lo[1] + j as f32 / fog.inv,
                    ])
                };
                let ([lx, ly], [hx, hy]) = (corner(sx, sy), corner(sx + 1, sy + 1));
                for y in ly..=hy {
                    for x in lx..=hx {
                        shroud[(y * CELLS + x) as usize] = alpha;
                    }
                }
            }
        }
        for y in 0..CELLS {
            let row = &shroud[(y * CELLS) as usize..][..CELLS as usize];
            let mut x = 0;
            while x < CELLS {
                let alpha = row[x as usize];
                let run = row[x as usize..]
                    .iter()
                    .take_while(|&&a| a == alpha)
                    .count() as i32;
                if alpha > 0 {
                    let [tx, ty, _, _] = texel([x, y]);
                    c.fill(
                        [tx, ty, cw * f(run), ch],
                        [0.0, 0.0, 0.0, f32::from(alpha) / 255.0],
                    );
                }
                x += run;
            }
        }
    }
    // radarToPixel: integer radar cells to pixels of the scaled image.
    let (sw, sh) = (lr[0] - ul[0], lr[1] - ul[1]);
    let to_pixel = |[x, y]: [i32; 2]| {
        [
            f(x * sw / CELLS + ul[0]),
            f((CELLS - 1 - y) * sh / CELLS + ul[1]),
        ]
    };
    // drawHeroIcon: HeroReticle centered on the local player's heroes.
    if let Some(icon) = view.art.regions.get("HeroReticle") {
        let [iw, ih] = icon.size.map(|v| v as i32);
        for p in heroes {
            let [x, y] = to_pixel(to_radar([p[0], p[1]]));
            let at = [x - f(iw / 2 - 1), y - f(ih / 2), f(iw), f(ih)];
            c.image(at, icon.uv, [1.0; 3]);
        }
    }
    // drawSingleGenericEvent: a triangle that shrinks from half the image width to
    // six radar cells over 1.5 seconds while spinning a full turn, fading out over
    // its last half second; drawSingleBeaconEvent's beacon pulse starts at a tenth
    // of the width.
    let frame = player.world.tick();
    let region = [f(ul[0]), f(ul[1]), f(ul[0] + sw), f(ul[1] + sh)];
    for e in events.iter().filter(|e| e.drawn()) {
        let age = frame.wrapping_sub(e.created) as f32;
        let largest = sw as f32 / if e.beacon() { 10.0 } else { 2.0 };
        let size = (largest * (1.0 - age / 45.0)) as i32;
        let size = size.max(6) as f32;
        let spin = std::f32::consts::TAU * (age / 45.0);
        let at = r.world_to_radar([e.at[0], e.at[1]]);
        let corner = |angle: f32| {
            to_pixel([
                (angle.cos() * size + f(at[0])) as i32,
                (angle.sin() * size + f(at[1])) as i32,
            ])
        };
        let third = std::f32::consts::TAU / 3.0;
        let tri = [corner(-spin), corner(third - spin), corner(-third - spin)];
        let fade = if frame > e.fade {
            1.0 - (frame - e.fade) as f32 / (e.die - e.fade) as f32
        } else {
            1.0
        };
        let house = |owner| crate::presentation::house(player, owner).map(|v| (v * 255.0) as u8);
        let [a, b] = e.colors(house).map(|[r, g, b, a]| {
            let alpha = (f32::from(a) * fade).clamp(0.0, 255.0) as u8;
            [r, g, b, alpha].map(|v| f32::from(v) / 255.0)
        });
        for (p, q) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
            if let Some((p, q)) = clip_line(p, q, region) {
                c.line(p, q, 1.0, a, b);
            }
        }
    }
    // drawViewBox: the screen corners at the terrain average Z, clipped to LeftHUD.
    let z = r.terrain_average_z;
    let corners = [[0.0, 0.0], [WIDTH, 0.0], [WIDTH, HEIGHT], [0.0, HEIGHT]].map(|at| {
        let (eye, dir) = view.camera.ray(at);
        let t = (z - eye[1]) / dir[1];
        (t > 0.0).then(|| to_pixel(to_radar([eye[0] + t * dir[0], eye[2] + t * dir[2]])))
    });
    let [Some(a), Some(b), Some(d), Some(e)] = corners else {
        return;
    };
    let (top, bottom) = (
        [225.0 / 255.0, 225.0 / 255.0, 0.0, 1.0],
        [158.0 / 255.0, 158.0 / 255.0, 0.0, 1.0],
    );
    let clip = [f(x0), f(y0), f(x1), f(y1)];
    for (from, to, start, end) in [
        (a, b, top, top),
        (b, d, top, bottom),
        (d, e, bottom, bottom),
        (e, a, bottom, top),
    ] {
        if let Some((p, q)) = clip_line(from, to, clip) {
            c.line(p.map(|v| v + 0.5), q.map(|v| v + 0.5), 1.0, start, end);
        }
    }
}
/// `ClipLine2D` against the region `[x0, y0, x1, y1]` (Liang-Barsky).
fn clip_line(a: [f32; 2], b: [f32; 2], [x0, y0, x1, y1]: [f32; 4]) -> Option<([f32; 2], [f32; 2])> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for (p, q) in [
        (-d[0], a[0] - x0),
        (d[0], x1 - a[0]),
        (-d[1], a[1] - y0),
        (d[1], y1 - a[1]),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else if p < 0.0 {
            lo = lo.max(q / p);
        } else {
            hi = hi.min(q / p);
        }
    }
    let at = |t: f32| [a[0] + d[0] * t, a[1] + d[1] * t];
    (lo <= hi).then(|| (at(lo), at(hi)))
}

#[cfg(test)]
mod tests {
    /// Source-derived W3DGadgetProgressBarImageDraw: a 200 pixel bar holds 18 ten
    /// pixel bar pieces; at half progress nine are the bar's center image and the
    /// other nine its right image, and a full bar is all center.
    #[test]
    fn image_progress_bar_fills_whole_pieces() {
        use super::{Canvas, Region};
        let region = |u: f32, width: f32| {
            Some(Region {
                uv: [u, 0.0, u + 0.05, 1.0],
                size: [width, 20.0],
            })
        };
        let images = [
            region(0.1, 10.0),
            region(0.2, 10.0),
            region(0.3, 30.0),
            region(0.7, 10.0),
            region(0.5, 10.0),
        ];
        let [px, py] = crate::text::pixel();
        let count = |progress: i32, u: f32| {
            let mut c = Canvas::default();
            super::progress_image(&mut c, [0.0, 0.0, 200.0 * px, 20.0 * py], images, progress);
            let mut one = Canvas::default();
            one.image([0.0; 4], [u, 0.0, u + 0.05, 1.0], [1.0; 3]);
            let per = one.vertices.iter().filter(|v| v.uv()[0] == u).count();
            c.vertices.iter().filter(|v| v.uv()[0] == u).count() / per
        };
        assert_eq!((count(50, 0.5), count(50, 0.7)), (9, 9));
        assert_eq!((count(100, 0.5), count(100, 0.7)), (18, 0));
        assert_eq!((count(0, 0.5), count(0, 0.7)), (0, 18));
        // The back: 180 / 30 whole center pieces between the 10 pixel ends.
        assert_eq!(count(0, 0.3), 6);
    }
    /// Source-derived UpdateDiplomacyBriefingText: military subtitles and popup
    /// messages join the briefing history once each, in order; empty labels and
    /// DISPLAY_TEXT messages do not.
    #[test]
    fn briefing_history_keeps_each_caption_and_popup_once() {
        use rgenerals_sim::scripts::UiRequest;
        let caption = |label: &str| UiRequest::Caption {
            label: label.into(),
            milliseconds: 3000,
        };
        let ui = vec![
            (1, caption("SCRIPT:Objective1")),
            (
                2,
                UiRequest::Message {
                    label: "SCRIPT:Status".into(),
                },
            ),
            (3, caption("")),
            (
                4,
                UiRequest::Popup {
                    label: "SCRIPT:Hint".into(),
                    x: 50,
                    y: 50,
                    width: 300,
                    pause: true,
                },
            ),
            (5, caption("SCRIPT:Objective1")),
            (6, caption("SCRIPT:Objective2")),
        ];
        assert_eq!(
            crate::scene::briefing_history(&ui),
            ["SCRIPT:Objective1", "SCRIPT:Hint", "SCRIPT:Objective2"]
        );
    }
    /// Source-derived Mouse::createStreamMessages and drawTooltip with the stock
    /// Mouse.ini: nothing for 800 ms of stillness, then the text sweeps out over its
    /// width in 250 ms.
    #[test]
    fn tooltip_waits_then_sweeps_across_its_width() {
        let sweep = |ms| super::tooltip_sweep(ms, 800, 250, 100.0);
        assert_eq!(sweep(799), None);
        assert_eq!(sweep(800), Some(0.0));
        assert_eq!(sweep(925), Some(50.0));
        assert_eq!(sweep(1050), Some(100.0));
        assert!(sweep(u32::MAX).unwrap() > 115.0);
        // A window's own delay (playerTemplateListBoxTooltip's 0) shows it at once.
        assert_eq!(super::tooltip_sweep(0, 0, 250, 100.0), Some(0.0));
    }

    /// Source-derived Mouse::setCursorTooltip: the word wrap is TooltipWidth (20%) of
    /// the display width times the call's width, 120 when tiny, at most the display.
    #[test]
    fn tooltip_wraps_at_its_share_of_the_display() {
        assert_eq!(super::tooltip_wrap(800.0, 0.2, 1.0), 160.0);
        assert_eq!(super::tooltip_wrap(1920.0, 0.2, 1.5), 576.0);
        assert_eq!(super::tooltip_wrap(40.0, 0.2, 1.0), 120.0);
        assert_eq!(super::tooltip_wrap(800.0, 0.2, 10.0), 800.0);
    }

    /// Source-derived winPointInAnyChild: the deepest shown window under the point,
    /// the later sibling on top, enabled or not; a hidden window hides its children.
    #[test]
    fn window_under_finds_the_deepest_shown_window() {
        use rgenerals_assets::wnd::Window;
        let window = |name: &str, rect: [i32; 4], parent: Option<usize>, hidden: bool| Window {
            name: format!("T.wnd:{name}"),
            rect,
            creation: [800, 600],
            parent,
            status: if hidden {
                vec!["HIDDEN".into()]
            } else {
                vec![]
            },
            ..Window::default()
        };
        let bar = rgenerals_scenario::templates::ControlBar {
            windows: vec![
                window("Parent", [0, 0, 800, 600], None, false),
                window("A", [10, 10, 100, 100], Some(0), false),
                window("B", [50, 50, 200, 200], Some(0), false),
                window("Hidden", [300, 300, 400, 400], Some(0), true),
                window("Child", [310, 310, 320, 320], Some(3), false),
            ],
            ..Default::default()
        };
        let under = |at| {
            super::window_under(
                &bar,
                "T.wnd:",
                |w| w.has("HIDDEN"),
                |_, w| Some(super::rect(w)),
                at,
            )
        };
        assert_eq!(under([20.0, 20.0]), Some(1));
        assert_eq!(under([60.0, 60.0]), Some(2));
        assert_eq!(under([315.0, 315.0]), Some(0));
        assert_eq!(under([900.0, 900.0]), None);
    }
    /// Source-derived ControlBar::getStarImage and its notices: the button flashes
    /// while points stay unspent, stops when they are spent, the panel opens or they
    /// fall, and a rise asks for the arrow.
    #[test]
    fn cameo_flash_steps_shown_buttons_every_tenth_frame() {
        // doCameoFlash for 1 second: 30 / 15 = 2 flashes.
        let requests = vec![(0, "Fire".to_string(), 2)];
        let mut flash = super::CameoFlash::default();
        let shown = vec!["Fire".to_string()];
        flash.update(&requests, &[], 10);
        assert!(!flash.flashing("Fire"));
        flash.update(&requests, &shown, 11);
        assert!(!flash.flashing("Fire"));
        flash.update(&requests, &shown, 20);
        assert!(flash.flashing("Fire"));
        flash.update(&requests, &shown, 30);
        assert!(!flash.flashing("Fire"));
        flash.update(&requests, &shown, 40);
        assert!(!flash.flashing("Fire"));
    }
    #[test]
    fn general_star_flashes_while_points_wait() {
        let mut star = super::GeneralStar::default();
        assert!(!star.update(1, 1) && star.flash);
        assert!(star.lit(16) && !star.lit(15) && !star.lit(30));
        // Spending the point: a change, but below the last flashed value.
        assert!(!star.update(1, 0) && !star.flash);
        // A promotion with new points flashes and asks for the arrow.
        assert!(star.update(2, 1) && star.flash);
        star.opened();
        assert!(!star.lit(16));
        assert!(!star.update(2, 1) && !star.flash);
        assert!(star.update(3, 4) && star.flash);
        assert!(!star.update(3, 3) && !star.flash);
    }
    /// Source-derived: ProcessAnimateWindowSlideFromRight's entry from a screen width
    /// away (40 a frame, slowing near rest) and its reversed exit, which hides the bar.
    #[test]
    fn shortcut_bar_slides_in_and_out() {
        let mut slide = super::Slide::default();
        slide.update(false, true);
        assert!(!slide.shown);
        slide.update(true, true);
        assert_eq!((slide.shown, slide.offset), (true, 760));
        let mut offsets = vec![];
        for _ in 0..60 {
            slide.update(true, true);
            offsets.push(slide.offset);
        }
        assert_eq!((offsets[16], offsets[17]), (80, 54));
        assert!(offsets.windows(2).all(|w| w[1] <= w[0]));
        assert_eq!(*offsets.last().unwrap(), 0);
        let mut frames = 0;
        while slide.shown {
            slide.update(false, true);
            frames += 1;
        }
        assert_eq!(slide.offset, 800);
        assert!(frames > 20 && frames < 40, "{frames}");
        // Hiding the control bar hides the shortcuts; showing it slides them in again.
        slide.update(true, false);
        assert!(!slide.shown);
        slide.update(true, true);
        assert_eq!(slide.offset, 760);
    }
    /// Source-derived OptionsMenu SliderScrollSpeed: the track maps to whole
    /// percents 10 to 145 (its SLIDERDATA), the factor is the percent over 100, and
    /// the stock default 0.5 sits at (50 - 10) / 135 of the track.
    #[test]
    fn scroll_speed_slider_maps_whole_percents() {
        use super::*;
        let mut options = Options {
            volumes: [1.0; 3],
            ..Options::default()
        };
        assert!((options.slider(3) - 40.0 / 135.0).abs() < 1e-6);
        options.set_slider(3, 0.0);
        assert_eq!(options.controls.scroll_factor, 0.10);
        options.set_slider(3, 1.0);
        assert_eq!(options.controls.scroll_factor, 1.45);
        options.set_slider(3, 0.5);
        assert_eq!(options.controls.scroll_factor, 0.78);
        assert_eq!(options.volumes, [1.0; 3]);
        options.set_slider(1, 0.25);
        assert_eq!(options.volumes, [1.0, 0.25, 1.0]);
    }
    /// Source-derived gadget input: only gadgets that set WIN_STATE_HILITED on
    /// GWM_MOUSE_ENTERING hilite under the mouse, and only with MOUSETRACK; static
    /// text (the quit message, the money) and user windows keep their enabled look.
    #[test]
    fn only_hilitable_gadgets_hilite_under_the_mouse() {
        use super::*;
        let window = |kind: &str, track: bool| Window {
            kind: kind.into(),
            style: if track {
                vec!["MOUSETRACK".into()]
            } else {
                vec![]
            },
            ..Window::default()
        };
        assert!(hilites(&window("PUSHBUTTON", true)));
        assert!(hilites(&window("SCROLLLISTBOX", true)));
        assert!(!hilites(&window("PUSHBUTTON", false)));
        assert!(!hilites(&window("STATICTEXT", true)));
        assert!(!hilites(&window("USER", true)));
        assert!(!hilites(&window("PROGRESSBAR", true)));
    }
    /// Source-derived InGamePopupMessageInit: the parent at the popup's corner in
    /// percent of the screen and its width, the message two pixels in and seven
    /// taller than its wrapped text, Ok two pixels in from the right under it, and the
    /// parent two pixels below Ok; only Ok closes it.
    #[test]
    fn popup_message_lays_out_around_its_text() {
        use super::*;
        let mut bar = rgenerals_scenario::templates::ControlBar::default();
        for (name, rect) in [
            ("InGamePopupMessageParent", [164, 124, 336, 280]),
            ("StaticTextMessage", [168, 128, 332, 252]),
            ("ButtonOk", [272, 256, 332, 276]),
        ] {
            bar.windows.push(Window {
                name: format!("{POPUP_MESSAGE}{name}"),
                rect,
                ..Window::default()
            });
        }
        let popup = crate::ingame::Popup {
            message: "Hold the bridge".into(),
            at: [50, 25],
            width: 200,
            color: [255; 4],
            pause: true,
        };
        let [px, py] = crate::text::pixel();
        let [parent, message, ok] = popup_rects(&bar, &popup).unwrap();
        assert_eq!([parent[0], parent[1]], [400.0, 150.0]);
        assert!((parent[2] - 200.0 * px).abs() < 1e-3);
        assert!((message[0] - (parent[0] + 2.0 * px)).abs() < 1e-3);
        assert!((message[2] - 196.0 * px).abs() < 1e-3);
        assert!((ok[0] + ok[2] - (parent[0] + parent[2] - 2.0 * px)).abs() < 1e-3);
        assert!((ok[1] - (message[1] + message[3] + 2.0 * py)).abs() < 1e-3);
        assert!((parent[1] + parent[3] - (ok[1] + ok[3] + 2.0 * py)).abs() < 1e-3);
        let center = |r: [f32; 4]| [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0];
        assert_eq!(popup_hit(&bar, &popup, center(ok)), (true, true));
        assert_eq!(popup_hit(&bar, &popup, center(message)), (false, true));
        assert_eq!(popup_hit(&bar, &popup, [10.0, 10.0]), (false, false));
    }
    /// Synthetic rectangles: slider dragging clamps at both ends and the modal
    /// consumes clicks outside its controls.
    #[test]
    fn audio_options_hit_controls_and_clamp_dragging() {
        use super::*;
        let mut player = crate::playback::tests::playback();
        for (i, name) in SLIDERS.iter().enumerate() {
            let y = i as i32 * 40;
            player.control_bar.windows.push(Window {
                name: format!("{OPTIONS}{name}"),
                rect: [100, y, 300, y + 20],
                ..Window::default()
            });
        }
        player.control_bar.windows.push(Window {
            name: format!("{OPTIONS}ButtonAccept"),
            rect: [100, 200, 200, 230],
            ..Window::default()
        });
        for i in 0..3 {
            assert_eq!(
                options_hit_test(
                    &player.control_bar,
                    &Options::default(),
                    [200.0, i as f32 * 40.0 + 10.0]
                ),
                Action::Volume(i, 0.5)
            );
            assert_eq!(volume_at(&player.control_bar, i, [0.0; 2]), Some(0.0));
            assert_eq!(volume_at(&player.control_bar, i, [400.0; 2]), Some(1.0));
        }
        assert_eq!(
            options_hit_test(&player.control_bar, &Options::default(), [150.0, 210.0]),
            Action::AcceptOptions
        );
        assert_eq!(
            options_hit_test(&player.control_bar, &Options::default(), [700.0, 500.0]),
            Action::Panel
        );
    }
    /// Source-derived OptionsMenu video panel: the detail combo box drops its four
    /// levels and choosing Custom shows the advanced display options over the menu,
    /// whose check boxes and sliders edit the GlobalData settings; Back returns the
    /// detail to the saved level, while Accept keeps Custom for the menu's Accept to
    /// save. In a game the detail and resolution combo boxes are disabled.
    #[test]
    fn video_panel_picks_the_detail_and_advanced_options() {
        use super::*;
        use crate::display::{Detail, Presets};
        let mut bar = rgenerals_scenario::templates::ControlBar::default();
        for (name, rect) in [
            ("ComboBoxDetail", [100, 100, 300, 120]),
            ("ComboBoxResolution", [100, 140, 300, 160]),
            ("ComboBoxAntiAliasing", [100, 180, 300, 200]),
            ("ComboBoxIP", [100, 220, 300, 240]),
            ("Check3DShadows", [400, 100, 420, 120]),
            ("ParticleCapSlider", [400, 140, 600, 160]),
            ("ButtonAdvanceAccept", [400, 300, 450, 320]),
            ("ButtonAdvanceBack", [500, 300, 550, 320]),
            ("ButtonAccept", [100, 500, 150, 520]),
        ] {
            bar.windows.push(Window {
                name: format!("{OPTIONS}{name}"),
                rect,
                ..Window::default()
            });
        }
        let presets = Presets::default();
        let mut values = Options::new(
            [1.0; 3],
            Controls::default(),
            crate::display::Display::default(),
            &presets,
            false,
            [1024, 768],
        )
        .with_lan_ips(
            vec![[10, 0, 0, 2].into(), [192, 168, 1, 5].into()],
            "192.168.1.5",
        );
        let click = |values: &mut Options, at: [f32; 2]| {
            let action = options_hit_test(&bar, values, at);
            values.act(action);
            action
        };
        // The advanced gadgets take no clicks until shown.
        assert_eq!(click(&mut values, [410.0, 110.0]), Action::Panel);
        assert_eq!(click(&mut values, [200.0, 110.0]), Action::Combo(0));
        assert_eq!(values.dropped, Some(0));
        let (entries, selected) = values.combo(&bar, 0);
        assert_eq!(entries, ["GUI:High", "GUI:Medium", "GUI:Low", "GUI:Custom"]);
        assert_eq!(selected, 0);
        // The list drops under the box; the fourth row is Custom.
        let (list, line) = combo_list_rect(
            &bar,
            bar_window(&bar, &format!("{OPTIONS}ComboBoxDetail")).unwrap(),
            4,
        );
        let row = [200.0, list[1] + 2.0 + 3.5 * line];
        assert_eq!(click(&mut values, row), Action::Pick(0, 3));
        assert_eq!(values.detail, Detail::Custom);
        assert!(values.advanced_shown && values.dropped.is_none());
        // Over the advanced window the menu's own controls are out of reach.
        assert_eq!(click(&mut values, [125.0, 510.0]), Action::Panel);
        assert_eq!(click(&mut values, [410.0, 110.0]), Action::Check(3));
        assert!(!values.advanced.shadow_volumes);
        assert_eq!(click(&mut values, [600.0, 150.0]), Action::Volume(6, 1.0));
        assert_eq!(values.advanced.max_particles, 5000);
        assert_eq!(click(&mut values, [525.0, 310.0]), Action::AdvancedBack);
        assert_eq!(values.detail, Detail::High);
        assert!(!values.advanced_shown);
        click(&mut values, [200.0, 110.0]);
        click(&mut values, row);
        assert_eq!(click(&mut values, [425.0, 310.0]), Action::AdvancedAccept);
        let saved = values.accepted_display();
        assert_eq!(saved.detail, Detail::Custom);
        assert_eq!(saved.settings(&presets).max_particles, 5000);
        assert!(!saved.settings(&presets).shadow_volumes);
        // saveOptions never reads the unlock-FPS box.
        values.toggle(10);
        assert!(values.accepted_display().settings(&presets).fps_limit);
        assert_eq!(values.combo(&bar, 1).0, ["1024 x 768"]);
        // ComboBoxIP lists the addresses with the saved one selected; a pick is the
        // LAN address saveOptions keeps.
        assert_eq!(
            values.combo(&bar, 3),
            (vec!["10.0.0.2".to_owned(), "192.168.1.5".to_owned()], 1)
        );
        assert_eq!(click(&mut values, [200.0, 230.0]), Action::Combo(3));
        let ip = bar_window(&bar, &format!("{OPTIONS}ComboBoxIP")).unwrap();
        let (list, line) = combo_list_rect(&bar, ip, 2);
        let first = [200.0, list[1] + 2.0 + 0.5 * line];
        assert_eq!(click(&mut values, first), Action::Pick(3, 0));
        assert_eq!(values.accepted_lan_ip(), Some([10, 0, 0, 2].into()));
        // In a game only anti-aliasing drops.
        values.in_game = true;
        assert_eq!(click(&mut values, [200.0, 230.0]), Action::Panel);
        assert_eq!(click(&mut values, [200.0, 110.0]), Action::Panel);
        assert_eq!(click(&mut values, [200.0, 190.0]), Action::Combo(2));
    }
    #[test]
    fn interface_strings_format_like_the_original() {
        assert_eq!(super::printf("$ %d", &[10000.0]), "$ 10000");
        assert_eq!(super::printf("Building: %.0f%%", &[45.7]), "Building: 45%");
        assert_eq!(super::printf("\n $%d remain", &[750.0]), "\n $750 remain");
    }
    #[test]
    fn the_build_clock_darkens_only_the_remaining_sweep() {
        let mut c = crate::render::Canvas::default();
        super::remaining_clock(&mut c, [0.0, 0.0, 50.0, 44.0], 100.0, [0.0; 4]);
        assert!(c.vertices.is_empty(), "complete builds draw no clock");
        super::remaining_clock(&mut c, [0.0, 0.0, 50.0, 44.0], 0.0, [0.0; 4]);
        // Eight half edges cover the whole button.
        assert_eq!(c.vertices.len(), 8 * 3);
        let mut c = crate::render::Canvas::default();
        super::remaining_clock(&mut c, [0.0, 0.0, 50.0, 44.0], 50.0, [0.0; 4]);
        assert_eq!(c.vertices.len(), 4 * 3, "half built: the left half remains");
        assert_eq!(c.vertices[1].position().map(f32::round), [25.0, 44.0]);
    }
    /// Source-derived evaluateContextUI, populateOCLTimer and updateContextOCLTimer
    /// with stock data: a selected Supply Drop Zone shows its OCL timer with a sell
    /// button, counting down its 120 s MinDelay with a bar that steps once a second; a
    /// Reinforcement Pad (TECH_BUILDING, AUTO_RALLYPOINT) offers its rally point.
    #[test]
    fn stock_ocl_structures_show_their_timer_and_button() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let object = |id: u32, unit: &str, x: f32| {
            serde_json::json!({
                "id": id, "player": 1, "unit": unit, "position": [x, 1000.0, 40.0],
                "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let select = |tick: u32, id: u32| {
            serde_json::json!({"tick": tick, "player": 1, "message":
            {"type": "create_selected_group", "new_group": true, "objects": [id]}})
        };
        let prepared = rgenerals_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": 200,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, "AmericaSupplyDropZone", 1000.0),
                object(2, "TechReinforcementPad", 1300.0)],
            "messages": [select(2, 1), select(100, 2)],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let mut player = crate::playback::Playback::new(prepared, false);
        let names = |player: &crate::playback::Playback| -> Vec<String> {
            crate::input::command_slots(player)
                .into_iter()
                .map(|s| s.button.name)
                .collect()
        };
        let mut seen = vec![];
        while player.world.tick() < 95 {
            player.single_step();
            if player.world.tick() >= 3 {
                assert_eq!(super::context(&player), super::Context::OclTimer(1));
                let (frames, percent) = player.world.core().ocl_timer(1).unwrap();
                seen.push((
                    frames,
                    super::ocl_timer_shown(player.world.core(), 1),
                    percent,
                ));
            }
        }
        assert_eq!(names(&player), ["Command_Sell"]);
        let (frames, (seconds, shown), percent) = *seen.last().unwrap();
        assert_eq!(seconds, frames / 30);
        assert!(shown <= percent && shown > 0.0, "{seen:?}");
        // The shown percent holds within a second and steps when it changes.
        let steps: Vec<_> = seen.windows(2).filter(|w| w[0].1 != w[1].1).collect();
        assert!(steps.iter().all(|w| w[0].1.0 != w[1].1.0), "{steps:?}");
        assert!(!steps.is_empty() && steps.len() <= 4, "{steps:?}");
        while player.world.tick() < 102 {
            player.single_step();
        }
        assert_eq!(super::context(&player), super::Context::OclTimer(2));
        assert_eq!(names(&player), ["Command_SetRallyPoint"]);
    }
}
