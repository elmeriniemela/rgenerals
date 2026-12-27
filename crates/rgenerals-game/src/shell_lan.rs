//! LanLobbyMenu, LanGameOptionsMenu and LanMapSelectMenu over one client's
//! `rgenerals_scenario::lan::Lan` (TheLAN). The game options and map list layouts share
//! the skirmish lobby's gadget names, so the skirmish code draws and handles them
//! with the slots mirrored from the LAN game; choices go to the LAN instead.
use super::*;
use rgenerals_scenario::lan::{self, ChatType, Choice, Event, Lan, Limits, Text};

pub(super) const LAN_LOBBY: &str = "LanLobbyMenu.wnd:";
pub(super) const LAN_GAME: &str = "LanGameOptionsMenu.wnd:";
pub(super) const LAN_SELECT: &str = "LanMapSelectMenu.wnd:";
pub(super) const DIRECT: &str = "NetworkDirectConnect.wnd:";
/// GameInfoWindow.wnd, over the lobby's StaticTextGameInfo.
pub(super) const GAME_INFO: &str = "GameInfoWindow.wnd:";
/// EditPlayerName's MAXLEN and the remote address box's typing limit.
const DIRECT_NAME_LENGTH: usize = 12;
const REMOTE_LENGTH: usize = 32;
/// LANPreferences (`Network.ini`) with Options.ini's `IPAddress`.
pub(super) const LAN_PREFS: &str = "lan-options.json";
/// The scenario a LAN game's start writes.
const LAN_SCENARIO: &str = "lan.json";
/// LANAPICallbacks' list colors.
const WHITE: [u8; 4] = [255, 255, 255, 255];
const GAME_IN_PROGRESS: [u8; 4] = [128, 128, 128, 255];
const CHAT_EMOTE: [u8; 4] = [255, 0, 255, 255];
const CHAT_LOCAL_EMOTE: [u8; 4] = [128, 255, 255, 255];
/// MultiplayerSettings' StartCountdownTimer.
const START_COUNTDOWN: i32 = 5;

/// The skirmish and LAN layouts' shared gadget names: LAN windows take the skirmish
/// lobby's and map list's looks and handlers.
pub(super) fn canonical(prefix: &str) -> &str {
    match prefix {
        LAN_GAME => LOBBY,
        LAN_SELECT => SELECT,
        p => p,
    }
}

/// A LAN game's seat in TheNetwork: the local slot, each slot's player and game
/// address, the address to bind and GameInfo's CRC interval.
#[derive(Debug, Clone, PartialEq)]
pub struct NetworkStart {
    pub local: usize,
    pub players: Vec<Option<u32>>,
    pub addresses: Vec<Option<std::net::SocketAddr>>,
    pub bind: std::net::SocketAddr,
    pub crc_interval: u32,
}

/// LANPreferences and the LAN address (OptionPreferences::getLANIPAddress; empty is
/// the default route's interface).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub name: String,
    pub ip: String,
    pub color: i32,
    pub template: i32,
    pub map: String,
    pub cash: u32,
    pub superweapons: bool,
    /// LANPreferences' RemoteIP0.. (NumRemoteIPs): the direct-connect addresses,
    /// latest first.
    pub remote_ips: Vec<String>,
    /// LANPreferences' UseSystemMapDir "no": the map select lists the user's maps.
    pub user_maps: bool,
}
/// Options.ini's `IPAddress` (OptionPreferences::getLANIPAddress) in `dir`.
pub fn saved_lan_ip(dir: &std::path::Path) -> String {
    read_json::<Prefs>(&dir.join(LAN_PREFS)).ip
}
/// OptionPreferences::setLANIPAddress: the options menu's accepted LAN address.
pub(super) fn save_lan_ip(dir: &std::path::Path, ip: std::net::Ipv4Addr) {
    let mut prefs: Prefs = read_json(&dir.join(LAN_PREFS));
    prefs.ip = ip.to_string();
    write_json(dir, LAN_PREFS, &prefs);
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            name: String::new(),
            ip: String::new(),
            color: -1,
            template: -1,
            map: String::new(),
            cash: 0,
            superweapons: false,
            remote_ips: vec![],
            user_maps: false,
        }
    }
}

/// TheLAN and the LAN screens' own state.
pub(super) struct Session {
    lan: Lan,
    socket: Option<lan::Socket>,
    pub(super) prefs: Prefs,
    /// LanLobbyMenu's default name (`LANPreferences::getUserName`).
    default_name: String,
    lobby_chat: Vec<(String, [u8; 4])>,
    game_chat: Vec<(String, [u8; 4])>,
    chat_scroll: Scroll,
    games_scroll: Scroll,
    players_scroll: Scroll,
    /// ListboxGames' selected row.
    selected: Option<usize>,
    /// TextEntryChat's text, and whether it has the keyboard focus.
    entry: String,
    pub(super) chatting: bool,
    /// LANbuttonPushed: a leave is under way, input waits.
    pushed: bool,
    /// The skirmish lobby's choices, restored when the LAN screens close.
    skirmish: ([LobbySlot; MAX_SLOTS], String, u32, bool),
    /// NetworkDirectConnect's EditPlayerName and ComboboxRemoteIP text, the list
    /// entry it was picked from, and whether the address box has the focus.
    direct_name: String,
    remote: String,
    remote_selected: Option<usize>,
    remote_focus: bool,
    /// The game was entered from NetworkDirectConnect, which its leave pops back to.
    direct: bool,
}

impl Shell {
    pub(super) fn lobby_prefix(&self) -> &'static str {
        if self.lan.is_some() { LAN_GAME } else { LOBBY }
    }
    pub(super) fn select_prefix(&self) -> &'static str {
        if self.lan.is_some() {
            LAN_SELECT
        } else {
            SELECT
        }
    }
    /// The local player's slot: a LAN game's, else the skirmish's first.
    pub(super) fn local_slot(&self) -> usize {
        self.lan
            .as_ref()
            .and_then(|s| s.lan.game())
            .and_then(|g| g.local_slot())
            .unwrap_or(0)
    }
    pub(super) fn lan_host(&self) -> bool {
        self.lan.as_ref().is_some_and(|s| s.lan.am_i_host())
    }
    fn lan_game(&self) -> Option<&lan::GameInfo> {
        self.lan.as_ref().and_then(|s| s.lan.game())
    }
    /// A human LAN slot's name.
    pub(super) fn lan_player_name(&self, i: usize) -> Option<String> {
        let slot = &self.lan_game()?.slots[i];
        slot.human().then(|| slot.name.clone())
    }

    /// LanLobbyMenuInit: TheLAN at the chosen address, the preferred name, and
    /// RequestLocations.
    pub(super) fn enter_lan_lobby(&mut self) {
        let prefs: Prefs = read_json(&self.dir.join(LAN_PREFS));
        let ip = prefs.ip.parse().unwrap_or_else(|_| lan::default_ip());
        let limits = Limits {
            colors: self.colors.len() as i32,
            templates: self.factions.len() as i32,
        };
        let default_name = if prefs.name.is_empty() {
            if self.name.is_empty() {
                "Player".into()
            } else {
                self.name.clone()
            }
        } else {
            prefs.name.clone()
        };
        let default_name: String = default_name.chars().take(lan::PLAYER_NAME_LENGTH).collect();
        let mut l = self.build_lan(&prefs, &default_name, ip, limits);
        let mut lobby_chat = vec![];
        let socket = match lan::Socket::bind(ip, lan::LOBBY_PORT) {
            Ok(socket) => Some(socket),
            Err(error) => {
                // LANSocketErrorDetected.
                let text = bar_label(&self.bar, "LAN:ErrorNoSocket").to_owned();
                lobby_chat.push((format!("{text} ({ip}: {error})"), WHITE));
                None
            }
        };
        l.request_set_name(&default_name);
        l.request_locations();
        let skirmish = (
            self.slots,
            self.map.clone(),
            self.money,
            self.superweapon_limit,
        );
        self.lan = Some(Box::new(Session {
            lan: l,
            socket,
            prefs,
            default_name,
            lobby_chat,
            game_chat: vec![],
            chat_scroll: Scroll::default(),
            games_scroll: Scroll::default(),
            players_scroll: Scroll::default(),
            selected: None,
            entry: String::new(),
            chatting: true,
            pushed: false,
            skirmish,
            direct_name: String::new(),
            remote: String::new(),
            remote_selected: None,
            remote_focus: false,
            direct: false,
        }));
        self.show_lan_lobby();
    }
    /// The multiplayer maps TheLAN finds by path.
    fn lan_map_list(&self) -> std::collections::BTreeMap<String, usize> {
        (self.maps.iter())
            .filter(|m| m.multiplayer)
            .map(|m| (m.path().to_lowercase(), m.players))
            .collect()
    }
    /// TheLAN's maps after `MapCache::updateCache`.
    pub(super) fn lan_maps(&mut self) {
        let maps = self.lan_map_list();
        let masks = self.lan_map_masks();
        if let Some(s) = &mut self.lan {
            s.lan.maps = maps;
            s.lan.map_masks = masks;
        }
    }
    fn lan_map_masks(&self) -> std::collections::BTreeMap<String, i32> {
        (self.maps.iter())
            .map(|m| (m.path().to_lowercase(), m.contents))
            .collect()
    }
    /// A new TheLAN at `ip` with the preferences and the multiplayer maps.
    fn build_lan(&self, prefs: &Prefs, name: &str, ip: std::net::Ipv4Addr, limits: Limits) -> Lan {
        let mut l = Lan::new(name, u32::from(ip), limits);
        l.maps = self.lan_map_list();
        l.map_masks = self.lan_map_masks();
        l.prefs = lan::Preferences {
            template: prefs.template,
            color: prefs.color,
            map: if prefs.map.is_empty() {
                self.map_info().map(|m| m.path()).unwrap_or_default()
            } else {
                prefs.map.clone()
            },
            starting_cash: if prefs.cash == 0 {
                self.money
            } else {
                prefs.cash
            },
            superweapon_restricted: prefs.superweapons,
        };
        l.countdown = START_COUNTDOWN;
        l.default_cash = self.money;
        l
    }
    fn show_lan_lobby(&mut self) {
        self.screen = Screen::LanLobby;
        self.w = Windows::default();
        self.select = false;
        self.dropped = None;
        self.typing = false;
        self.lobby_entered = Some(2);
        // LanLobbyMenuInit hides GadgetParent until LanLobbyFade shows it.
        self.hide(&format!("{LAN_LOBBY}GadgetParent"), true);
        if let Some(s) = &mut self.lan {
            s.chatting = true;
            s.pushed = false;
            s.selected = None;
        }
    }
    fn show_lan_game(&mut self) {
        self.screen = Screen::Lobby;
        self.w = Windows::default();
        self.select = false;
        self.dropped = None;
        self.typing = false;
        self.lobby_entered = Some(2);
        self.hide(&format!("{LAN_GAME}GadgetParent"), true);
        if let Some(s) = &mut self.lan {
            s.game_chat.clear();
            s.chatting = true;
            s.pushed = false;
        }
        self.lan_sync();
    }
    /// LanLobbyMenuUpdate / LanGameOptionsMenuUpdate: TheLAN->update, then the
    /// callbacks it raised.
    pub(super) fn lan_update(&mut self) {
        // timeGetTime at the shell's 30 frames a second.
        let now = u64::from(self.frame) * 100 / 3;
        let Some(s) = &mut self.lan else {
            return;
        };
        s.lan.update(now);
        if let Some(socket) = &s.socket
            && let Err(error) = socket.exchange(&mut s.lan)
        {
            crate::report!("LAN: {error}");
        }
        let events = std::mem::take(&mut s.lan.events);
        for event in events {
            self.lan_event(event);
        }
        self.lan_sync();
    }
    fn lan_event(&mut self, event: Event) {
        match event {
            Event::GameList => {
                if let Some(s) = &mut self.lan {
                    let games = s.lan.games.len();
                    s.selected = s.selected.filter(|&r| r < games);
                }
            }
            Event::EnterGame => {
                let direct = self.screen == Screen::DirectConnect;
                self.show_lan_game();
                if let Some(s) = &mut self.lan {
                    s.direct = direct;
                }
            }
            Event::CreateFailed(ret) => {
                let text = bar_label(&self.bar, ret.label()).to_owned();
                self.lan_chat(text, WHITE);
            }
            Event::JoinFailed(ret) => {
                // OnGameJoin: LAN:JoinFailed with getErrorStringFromReturnType.
                let mut message = MessageBox::new(&self.bar, false, "LAN:JoinFailed", "", false);
                message.message = bar_label(&self.bar, ret.label()).to_owned();
                self.message = Some((message, Then::Close));
            }
            Event::LeaveGame => self.lan_leave_game(),
            Event::Chat {
                name,
                ip,
                text,
                kind,
            } => self.lan_on_chat(&name, ip, text, kind),
            Event::GameStart => self.lan_start(),
            Event::PlayerList
            | Event::SlotList
            | Event::GameOptions
            | Event::StartButtonDisabled => {}
        }
    }
    /// OnChat's line: a system line, an emote or `[name] text` in the player's color.
    fn lan_on_chat(&mut self, name: &str, ip: u32, text: Text, kind: ChatType) {
        let text = match text {
            Text::Plain(t) => t,
            Text::Label(label, args) => {
                let args: Vec<crate::ingame::Arg> =
                    args.iter().map(|a| crate::ingame::Arg::Str(a)).collect();
                crate::ingame::format(bar_label(&self.bar, label), &args)
            }
        };
        let Some(s) = &self.lan else {
            return;
        };
        let local = ip == s.lan.local_ip;
        let (line, color) = match kind {
            ChatType::System => (text, WHITE),
            ChatType::Emote => (
                format!("{name} {text}"),
                if local { CHAT_LOCAL_EMOTE } else { CHAT_EMOTE },
            ),
            ChatType::Normal => {
                // OnChat's language filtering of normal lines.
                let text = self.bar.language_filter.filter_line(&text);
                let color = s
                    .lan
                    .game()
                    .and_then(|g| g.slot_of(name).map(|i| g.slots[i].color))
                    .and_then(|c| usize::try_from(c).ok())
                    .and_then(|c| self.colors.get(c))
                    .map_or(WHITE, |c| {
                        let [r, g, b] = c.rgb.map(|v| v.clamp(0, 255) as u8);
                        [r, g, b, 255]
                    });
                (format!("[{name}] {text}"), color)
            }
        };
        self.lan_chat(line, color);
    }
    /// A line in the current chat window (the lobby's or the game's), scrolled to it.
    fn lan_chat(&mut self, line: String, color: [u8; 4]) {
        let window = if self.screen == Screen::LanLobby {
            format!("{LAN_LOBBY}ListboxChatWindowLanLobby")
        } else {
            format!("{LAN_GAME}ListboxChatWindowLanGame")
        };
        let w = bar_window(&self.bar, &window).cloned();
        let lobby = self.screen == Screen::LanLobby;
        let Some(s) = &mut self.lan else {
            return;
        };
        let lines = if lobby {
            &mut s.lobby_chat
        } else {
            &mut s.game_chat
        };
        lines.push((line, color));
        if let Some(w) = w {
            let g = saveload::geometry(&self.bar, &w, lines.len());
            s.chat_scroll.show(&g, lines.len());
        }
    }
    /// The LAN game's slots and options into the lobby fields the skirmish code
    /// draws.
    fn lan_sync(&mut self) {
        let Some(game) = self.lan_game().cloned() else {
            return;
        };
        for (i, slot) in game.slots.iter().enumerate() {
            let state = match slot.state {
                lan::SlotState::Open => SlotState::Open,
                lan::SlotState::Closed => SlotState::Closed,
                lan::SlotState::EasyAi => SlotState::EasyAi,
                lan::SlotState::MediumAi => SlotState::MediumAi,
                lan::SlotState::HardAi => SlotState::HardAi,
                lan::SlotState::Player => SlotState::Player,
            };
            self.slots[i] = LobbySlot {
                state,
                color: slot.color,
                template: slot.template,
                start: slot.start,
                team: slot.team,
            };
        }
        if let Some(map) = self
            .maps
            .iter()
            .find(|m| m.path().eq_ignore_ascii_case(&game.map))
        {
            self.map = map.key.clone();
        }
        self.money = game.starting_cash;
        self.superweapon_limit = game.superweapon_restriction > 0;
    }
    /// LANPreferences written as OnPlayerLeave and the lobby's Back do.
    fn lan_save_prefs(&mut self) {
        let Some(s) = &mut self.lan else {
            return;
        };
        s.prefs.name = s.lan.name.clone();
        if let Some(game) = s.lan.game()
            && let Some(local) = game.local_slot()
        {
            s.prefs.template = game.slots[local].template;
            s.prefs.color = game.slots[local].color;
            if game.am_i_host() {
                s.prefs.map = game.map.clone();
                s.prefs.cash = game.starting_cash;
                s.prefs.superweapons = game.superweapon_restriction > 0;
            }
        }
        write_json(&self.dir, LAN_PREFS, &s.prefs);
    }
    /// OnPlayerLeave of the local player or OnHostLeave: the shell pops back to the
    /// lobby, whose init resets TheLAN.
    fn lan_leave_game(&mut self) {
        self.lan_save_prefs();
        if let Some(s) = &mut self.lan {
            let prefs = &s.prefs;
            s.lan.prefs.template = prefs.template;
            s.lan.prefs.color = prefs.color;
            if !prefs.map.is_empty() {
                s.lan.prefs.map = prefs.map.clone();
            }
            s.lan.reset();
        }
        if self.lan.as_ref().is_some_and(|s| s.direct) {
            self.enter_direct_connect();
        } else {
            self.show_lan_lobby();
        }
    }
    /// After a LAN game: the lobby again, its init resetting TheLAN.
    pub(super) fn lan_return_to_lobby(&mut self) {
        if let Some(s) = &mut self.lan {
            s.lan.reset();
        }
        self.show_lan_lobby();
    }
    /// The LAN screens' Back: LanGameOptionsMenu's RequestGameLeave, or the lobby's
    /// pop to the main menu (TheLAN is deleted).
    pub(super) fn lan_back(&mut self) {
        if self.lan.as_ref().is_some_and(|s| s.pushed) {
            return;
        }
        if self.screen == Screen::Lobby {
            if let Some(s) = &mut self.lan {
                s.pushed = true;
                s.lan.request_game_leave();
            }
            return;
        }
        self.lan_save_prefs();
        if let Some(mut s) = self.lan.take() {
            s.lan.request_lobby_leave();
            if let Some(socket) = &s.socket {
                let _ = socket.exchange(&mut s.lan);
            }
            (self.slots, self.map, self.money, self.superweapon_limit) = s.skirmish;
        }
        self.dropped = None;
        self.typing = false;
        self.reverse("LanLobbyFade");
        self.leaving = Some(Next::Main);
    }

    // LanLobbyMenu ---------------------------------------------------------

    /// The lobby windows' text and state.
    pub(super) fn lan_lobby_look(&self, short: &str, look: &mut Look) {
        if short == "StaticTextGameInfo" {
            look.text = Some(String::new());
        }
    }
    /// `TOOLTIP:LANPlayer` formatted with a player's name, login and machine names
    /// (the stock "%ls@%ls" shows the first two).
    fn lan_player_tip(&self, lan: &Lan, name: &str, ip: u32) -> String {
        let (login, host) = lan.user(ip).unwrap_or_default();
        let mut tip = scene::bar_label(&self.bar, "TOOLTIP:LANPlayer").to_owned();
        for arg in [name, login, host] {
            tip = tip.replacen("%ls", arg, 1).replacen("%s", arg, 1);
        }
        tip
    }
    /// LanLobbyMenu's and LanGameOptionsMenu's playerTooltip: the lobby list's player
    /// under the cursor, or a game slot's human (an empty tip for any other slot).
    pub(super) fn lan_tooltip(&self, prefix: &str, short: &str, w: &Window) -> Option<String> {
        let s = self.lan.as_ref()?;
        if prefix == LAN_LOBBY && short == "ListboxPlayers" {
            let (rows, _, scroll) = self.lobby_rows(short)?;
            let g = saveload::geometry(&self.bar, w, rows.len());
            let p = s.lan.players.get(scroll.row_at(&g, self.cursor)?)?;
            return Some(self.lan_player_tip(&s.lan, &p.name, p.ip));
        }
        if prefix != LAN_GAME {
            return None;
        }
        if short.starts_with("ButtonAccept") {
            return Some(scene::bar_label(&self.bar, "TOOLTIP:GameAcceptance").to_owned());
        }
        let i: usize = short.strip_prefix("ComboBoxPlayer")?.parse().ok()?;
        let slot = s.lan.game()?.slots.get(i)?;
        Some(if slot.human() {
            self.lan_player_tip(&s.lan, &slot.name, slot.ip)
        } else {
            String::new()
        })
    }
    fn lobby_rows(&self, short: &str) -> Option<(Vec<saveload::Row>, Option<usize>, &Scroll)> {
        let s = self.lan.as_ref()?;
        Some(match short {
            "ListboxPlayers" => (
                s.lan
                    .players
                    .iter()
                    .map(|p| (vec![p.name.clone()], WHITE))
                    .collect(),
                None,
                &s.players_scroll,
            ),
            "ListboxGames" => (
                // LANDisplayGameList: the host's name, bracketed and gray in progress.
                s.lan
                    .games
                    .iter()
                    .map(|g| {
                        let host = g.slots[0].name.clone();
                        if g.in_progress {
                            (vec![format!("[{host}]")], GAME_IN_PROGRESS)
                        } else {
                            (vec![host], WHITE)
                        }
                    })
                    .collect(),
                s.selected,
                &s.games_scroll,
            ),
            "ListboxChatWindowLanLobby" => (
                s.lobby_chat
                    .iter()
                    .map(|(t, c)| (vec![t.clone()], *c))
                    .collect(),
                None,
                &s.chat_scroll,
            ),
            "ListboxChatWindowLanGame" => (
                s.game_chat
                    .iter()
                    .map(|(t, c)| (vec![t.clone()], *c))
                    .collect(),
                None,
                &s.chat_scroll,
            ),
            _ => return None,
        })
    }
    /// The LAN layouts' list boxes and text entries; true when drawn here.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lan_gadget(
        &self,
        c: &mut Canvas,
        skin: &Skin,
        prefix: &str,
        short: &str,
        w: &Window,
        at: [f32; 4],
        state: usize,
    ) -> bool {
        let Some(s) = &self.lan else {
            return false;
        };
        if prefix == DIRECT {
            return self.direct_gadget(c, skin, short, w, at, state);
        }
        if prefix != LAN_LOBBY && prefix != LAN_GAME {
            return false;
        }
        if let Some((rows, selected, scroll)) = self.lobby_rows(short) {
            saveload::draw_list(c, skin, w, &rows, selected, scroll, false);
            return true;
        }
        let blink = (self.frame / 15).is_multiple_of(2);
        let text = match short {
            "TextEntryChat" => {
                if s.chatting && !self.typing && blink {
                    format!("{}_", s.entry)
                } else {
                    s.entry.clone()
                }
            }
            "TextEntryPlayerName" if prefix == LAN_LOBBY => {
                if self.typing && blink {
                    format!("{}_", s.lan.name)
                } else {
                    s.lan.name.clone()
                }
            }
            _ => return false,
        };
        text_entry(c, skin, w, at, state, &text, None);
        true
    }
    pub(super) fn lan_lobby_click(&mut self, short: &str) {
        if self.lan.as_ref().is_none_or(|s| s.pushed) {
            return;
        }
        match short {
            "ButtonBack" => {
                self.sound("GUIClick");
                self.lan_back();
            }
            "ButtonHost" => {
                self.sound("GUIClick");
                if let Some(s) = &mut self.lan {
                    s.lan.request_game_create("", false);
                }
            }
            "ButtonClear" => {
                // Clears the name, whose GEM_UPDATE_TEXT falls back to the default.
                self.sound("GUIClick");
                self.lan_set_name(String::new());
            }
            "ButtonJoin" => {
                self.sound("GUIClick");
                self.lan_join();
            }
            "ButtonDirectConnect" => {
                self.sound("GUIClick");
                if let Some(s) = &mut self.lan {
                    s.lan.request_lobby_leave();
                }
                self.enter_direct_connect();
            }
            "ButtonEmote" => {
                self.sound("GUIClick");
                // The lobby's emote button sends normal chat.
                self.lan_send_chat(ChatType::Normal);
            }
            "ListboxGames" => {
                let Some(w) = bar_window(&self.bar, &format!("{LAN_LOBBY}ListboxGames")).cloned()
                else {
                    return;
                };
                let Some(s) = &mut self.lan else {
                    return;
                };
                let g = saveload::geometry(&self.bar, &w, s.lan.games.len());
                if let Some(Press::Row(row)) = s.games_scroll.press(&g, self.cursor) {
                    let again = s.selected == Some(row);
                    s.selected = Some(row);
                    // GLM_DOUBLE_CLICKED joins.
                    if self.double_click() && again {
                        self.lan_join();
                    }
                }
            }
            _ => {}
        }
    }
    fn lan_join(&mut self) {
        let Some(s) = &mut self.lan else {
            return;
        };
        match s.selected {
            Some(row) => s.lan.request_game_join(Some(row), 0),
            None => {
                let text = bar_label(&self.bar, "LAN:ErrorNoGameSelected").to_owned();
                self.lan_chat(text, WHITE);
            }
        }
    }
    /// TextEntryPlayerName's GEM_UPDATE_TEXT: no leading spaces, at most 12
    /// characters, no trailing `,`, `:` or `;`, and the default name when empty.
    fn lan_set_name(&mut self, name: String) {
        let Some(s) = &mut self.lan else {
            return;
        };
        let mut name: String = name
            .trim_start()
            .chars()
            .take(lan::PLAYER_NAME_LENGTH)
            .collect();
        for end in [',', ':', ';'] {
            if name.ends_with(end) {
                name.pop();
            }
        }
        if name.is_empty() {
            let default = s.default_name.clone();
            s.lan.request_set_name(&default);
        } else {
            s.lan.request_set_name(&name);
        }
        s.lan.name = name;
    }
    fn lan_send_chat(&mut self, kind: ChatType) {
        let Some(s) = &mut self.lan else {
            return;
        };
        let text = std::mem::take(&mut s.entry).trim().to_owned();
        if !text.is_empty() {
            s.lan.request_chat(&text, kind);
        }
    }
    /// The LAN screens' typing: the lobby's name, or the chat line (GEM_EDIT_DONE on
    /// Enter). True when the key was the LAN's.
    pub(super) fn lan_key(
        &mut self,
        escape: bool,
        enter: bool,
        backspace: bool,
        text: Option<&str>,
    ) -> bool {
        if self.screen == Screen::DirectConnect {
            self.direct_key(escape, enter, backspace, text);
            return true;
        }
        if !matches!(self.screen, Screen::LanLobby | Screen::Lobby) || self.select {
            return false;
        }
        let Some(s) = &mut self.lan else {
            return false;
        };
        if self.typing && self.screen == Screen::LanLobby {
            if escape || enter {
                self.typing = false;
                return true;
            }
            let mut name = s.lan.name.clone();
            if backspace {
                name.pop();
            } else if let Some(text) = text {
                name.extend(text.chars().filter(|c| !c.is_control()));
            }
            self.lan_set_name(name);
            return true;
        }
        if !s.chatting || escape {
            return false;
        }
        if enter {
            self.lan_send_chat(ChatType::Normal);
        } else if backspace {
            s.entry.pop();
        } else if let Some(text) = text {
            for ch in text.chars().filter(|c| !c.is_control()) {
                if s.entry.chars().count() < lan::MAX_CHAT_LENGTH {
                    s.entry.push(ch);
                }
            }
        }
        true
    }

    // LanGameOptionsMenu ---------------------------------------------------

    /// UpdateSlotList's enabled controls: the host's AI slots, and the local slot
    /// unless a client has accepted or lacks the map.
    pub(super) fn lan_slot_enabled(&self, i: usize) -> bool {
        let Some(game) = self.lan_game() else {
            return false;
        };
        let slot = &game.slots[i];
        let host = game.am_i_host();
        if host && slot.ai() {
            return true;
        }
        game.local_slot() == Some(i) && !(slot.accepted && !host) && slot.has_map
    }
    /// The LAN game's differences from the skirmish lobby; false hides the window.
    pub(super) fn lan_game_look(&self, short: &str, look: &mut Look) -> bool {
        let Some(game) = self.lan_game() else {
            return true;
        };
        let host = game.am_i_host();
        let local = game.local_slot();
        let digit = short
            .chars()
            .last()
            .and_then(|c| c.to_digit(10))
            .map(|d| d as usize);
        if let Some(i) = digit {
            let observer = game.slots[i].template == lan::OBSERVER;
            if short.starts_with("ButtonAccept") {
                // UpdateSlotList: shown for the other humans, lit once accepted.
                let slot = &game.slots[i];
                if i != 0 && !slot.human() {
                    return false;
                }
                look.disabled = !slot.accepted;
                return true;
            }
            if short.starts_with("ComboBoxPlayer") && !short.starts_with("ComboBoxPlayerTemplate") {
                look.disabled = !host;
            }
            if observer && (short.starts_with("ComboBoxColor") || short.starts_with("ComboBoxTeam"))
            {
                look.disabled = true;
            }
            if short.starts_with("ButtonMapStartPosition") {
                let mine = local.is_some_and(|l| game.slots[l].has_map);
                look.disabled |= !mine;
            }
        }
        match short {
            "ButtonStart" if !host => {
                look.text = Some(bar_label(&self.bar, "GUI:Accept").to_owned());
                look.disabled |= local.is_some_and(|l| game.slots[l].accepted);
            }
            "ButtonSelectMap" | "CheckboxLimitSuperweapons" | "ComboBoxStartingCash" if !host => {
                look.disabled = true;
            }
            "TextEntryMapDisplay" if self.map_info().is_none() => {
                // updateGameOptions: the map's path when it is not in the cache.
                look.text = Some(game.map.clone());
            }
            _ => {}
        }
        true
    }
    /// The LAN game's own buttons; true when handled here.
    pub(super) fn lan_game_click(&mut self, short: &str) -> bool {
        if self.lan.as_ref().is_some_and(|s| s.pushed) {
            return true;
        }
        match short {
            "ButtonBack" => {
                self.sound("GUIClick");
                self.lan_back();
            }
            "ButtonEmote" => {
                self.sound("GUIClick");
                self.lan_send_chat(ChatType::Emote);
            }
            "ButtonStart" => {
                // The host's StartPressed; a client's Start only accepts.
                self.sound("GUIClick");
                if let Some(s) = &mut self.lan {
                    if s.lan.am_i_host() {
                        s.lan.start_pressed();
                    } else {
                        s.lan.request_accept();
                    }
                }
            }
            "CheckboxLimitSuperweapons" => {
                // handleLimitSuperweaponsClick.
                self.sound("GUIClick");
                let limit = !self.superweapon_limit;
                if let Some(s) = &mut self.lan {
                    s.lan.set_game_options(None, None, Some(limit));
                }
            }
            "TextEntryChat" | "ListboxChatWindowLanGame" => {}
            _ => return false,
        }
        true
    }
    /// The combo boxes' GCM_SELECTED: the local or AI slot's choice, the host's slot
    /// states and starting cash.
    pub(super) fn lan_combo_selected(&mut self, short: &str, data: i32) {
        let digit = |prefix: &str| {
            short
                .strip_prefix(prefix)
                .and_then(|d| d.parse::<usize>().ok())
                .filter(|&i| i < MAX_SLOTS)
        };
        let Some(s) = &mut self.lan else {
            return;
        };
        if short == "ComboboxRemoteIP" {
            // GCM_SELECTED: the entry's text in the edit box.
            if let Some(entry) = s.prefs.remote_ips.get(data as usize) {
                s.remote = entry.clone();
                s.remote_selected = Some(data as usize);
            }
            return;
        }
        if short == "ComboBoxStartingCash" {
            s.lan.set_game_options(None, Some(data as u32), None);
        } else if let Some(i) = digit("ComboBoxPlayerTemplate") {
            self.lan_select(i, Choice::PlayerTemplate, data);
        } else if let Some(i) = digit("ComboBoxPlayer") {
            let state = match data {
                0 => lan::SlotState::Open,
                1 => lan::SlotState::Closed,
                2 => lan::SlotState::EasyAi,
                3 => lan::SlotState::MediumAi,
                4 => lan::SlotState::HardAi,
                _ => return,
            };
            s.lan.set_slot_state(i, state);
        } else if let Some(i) = digit("ComboBoxColor") {
            self.lan_select(i, Choice::Color, data);
        } else if let Some(i) = digit("ComboBoxTeam") {
            self.lan_select(i, Choice::Team, data);
        }
        self.lan_sync();
    }
    pub(super) fn lan_select(&mut self, slot: usize, choice: Choice, value: i32) {
        if let Some(s) = &mut self.lan {
            s.lan.select(slot, choice, value);
        }
        self.lan_sync();
    }
    /// LanMapSelectMenu's OK: the host's new map.
    pub(super) fn lan_select_map(&mut self, map: &str) {
        if let Some(s) = &mut self.lan {
            s.lan.set_game_options(Some(map), None, None);
        }
        self.lan_sync();
    }
    /// The player template list: a human LAN slot may also observe.
    pub(super) fn lan_observer_entry(&self, i: usize) -> Option<(String, [u8; 4], i32)> {
        let game = self.lan_game()?;
        (!game.slots[i].ai()).then(|| {
            (
                bar_label(&self.bar, "GUI:Observer").to_owned(),
                WHITE,
                lan::OBSERVER,
            )
        })
    }
    /// OnGameStart: DoAnyMapTransfers when a human slot lacks the map, then the
    /// agreed game written as the scenario every peer loads, and TheNetwork's seat.
    fn lan_start(&mut self) {
        self.lan_save_prefs();
        let Some(s) = &self.lan else {
            return;
        };
        let Some(game) = s.lan.game().cloned() else {
            return;
        };
        let mask = s.lan.map_transfer_mask();
        let network = network_start(&game);
        if mask == 0 {
            self.lan_launch(&game, network);
            return;
        }
        match crate::playback::Network::new(&network) {
            Ok(net) => {
                let transfer = transfer::Transfer::new(net, &game, mask, self.user_dir.clone());
                self.enter_map_transfer(&game, transfer);
            }
            Err(error) => {
                crate::report!("Network: {error}");
                self.finish_map_transfers(false);
            }
        }
    }
    /// MapTransferLoadScreen::init: a row for each human slot in its house color,
    /// the progress bar hidden for the host and the players with the map.
    fn enter_map_transfer(&mut self, game: &lan::GameInfo, transfer: transfer::Transfer) {
        let back = (self.screen, std::mem::take(&mut self.w));
        let prefix = transfer::MAP_TRANSFER;
        let mut w = Windows::default();
        let mut colors = HashMap::new();
        let humans: Vec<usize> = (0..MAX_SLOTS).filter(|&i| game.slots[i].human()).collect();
        for (row, &i) in humans.iter().enumerate() {
            let slot = &game.slots[i];
            let rgb = usize::try_from(slot.color)
                .ok()
                .and_then(|c| self.colors.get(c))
                .map_or([255; 3], |c| c.rgb.map(|v| v.clamp(0, 255) as u8));
            let house = [rgb[0], rgb[1], rgb[2], 255];
            for (name, text) in [
                ("StaticTextPlayer", slot.name.clone()),
                ("StaticTextProgress", String::new()),
            ] {
                let window = format!("{prefix}{name}{row}");
                let border =
                    bar_window(&self.bar, &window).map_or([0, 0, 0, 255], |w| w.text_colors[1]);
                colors.insert(window.clone(), [house, border]);
                w.text.insert(window, text);
            }
            if i == 0 || slot.has_map {
                w.hide(&format!("{prefix}ProgressLoad{row}"), true);
            }
        }
        for row in humans.len()..MAX_SLOTS {
            for name in ["ProgressLoad", "StaticTextPlayer", "StaticTextProgress"] {
                w.hide(&format!("{prefix}{name}{row}"), true);
            }
        }
        self.w = w;
        self.screen = Screen::Loading;
        self.dropped = None;
        self.load_screen = Some(LoadScreen {
            prefix,
            request: None,
            drawn: false,
            percent: 0,
            colors,
            bar_images: Default::default(),
            back,
        });
        self.transfer = Some(transfer);
    }
    /// doFileTransfer's loop, a pass a shell frame, and its screen's texts
    /// (`setCurrentFilename`, `processTimeout`, `processProgress`).
    pub(super) fn transfer_update(&mut self) {
        let now = u64::from(self.frame) * 100 / 3;
        let Some(t) = &mut self.transfer else {
            return;
        };
        let done = t.step(now);
        let prefix = transfer::MAP_TRANSFER;
        let leaf = t.file.rsplit('/').next().unwrap_or("").to_owned();
        let seconds = t.seconds_left;
        let progress = t.progress;
        let format = |label: &str, args: &[crate::ingame::Arg]| {
            crate::ingame::format(bar_label(&self.bar, label), args)
        };
        let file = format("MapTransfer:CurrentFile", &[crate::ingame::Arg::Str(&leaf)]);
        let timeout = format(
            "MapTransfer:Timeout",
            &[
                crate::ingame::Arg::Num((seconds / 60) as f64),
                crate::ingame::Arg::Num((seconds % 60) as f64),
            ],
        );
        let states: Vec<String> = (progress.iter())
            .map(|&(_, state)| {
                if state.is_empty() {
                    String::new()
                } else {
                    bar_label(&self.bar, state).to_owned()
                }
            })
            .collect();
        self.w
            .text
            .insert(format!("{prefix}StaticTextCurrentFile"), file);
        self.w
            .text
            .insert(format!("{prefix}StaticTextTimeout"), timeout);
        for (row, state) in states.into_iter().enumerate() {
            if !state.is_empty() {
                self.w
                    .text
                    .insert(format!("{prefix}StaticTextProgress{row}"), state);
            }
        }
        let Some(ok) = done else {
            return;
        };
        let network = self.transfer.take().map(|t| t.network);
        self.load_screen = None;
        self.transferred = network.filter(|_| ok);
        self.finish_map_transfers(ok);
    }
    /// OnGameStart after DoAnyMapTransfers: `updateCache`, then the game starts with
    /// the map found, or the local player leaves with GUI:CouldNotTransferMap.
    fn finish_map_transfers(&mut self, ok: bool) {
        self.update_cache();
        let Some(s) = &mut self.lan else {
            return;
        };
        s.lan.finish_map_transfers(ok);
        let started = s.lan.game().filter(|g| g.in_progress).cloned();
        match started {
            Some(game) => self.lan_launch(&game, network_start(&game)),
            None => {
                self.transferred = None;
                self.lan_update();
            }
        }
    }
    /// The agreed game written as the scenario every peer loads, on the multiplayer
    /// load screen.
    fn lan_launch(&mut self, game: &lan::GameInfo, network: NetworkStart) {
        let Some(map) = self
            .maps
            .iter()
            .find(|m| m.path().eq_ignore_ascii_case(&game.map))
            .cloned()
        else {
            return;
        };
        let names: Vec<String> = self.factions.iter().map(|f| f.name.clone()).collect();
        let scenario = game.scenario(&names);
        let path = self.dir.join(LAN_SCENARIO);
        let written = std::fs::create_dir_all(&self.dir)
            .and_then(|_| std::fs::write(&path, scenario.to_string()));
        if let Err(error) = written {
            crate::report!("LAN scenario: {error}");
            return;
        }
        self.launched = None;
        let request = Request::Start {
            scenario: path,
            fps: 30,
            network: Some(network),
        };
        self.enter_multiplayer_load(request, &map, game.seed as u32);
    }
}

/// TheNetwork's seat in `game`: the local slot, each human slot's game address.
fn network_start(game: &lan::GameInfo) -> NetworkStart {
    let local_ip = std::net::Ipv4Addr::from(game.local_ip);
    let local = game.local_slot().unwrap_or(0);
    NetworkStart {
        local,
        players: game.network_players(),
        addresses: game
            .slots
            .iter()
            .enumerate()
            .map(|(i, slot)| {
                (slot.human() && i != local).then(|| {
                    std::net::SocketAddr::from((std::net::Ipv4Addr::from(slot.ip), lan::GAME_PORT))
                })
            })
            .collect(),
        bind: lan::bind_address(local_ip, lan::GAME_PORT),
        crc_interval: game.crc_interval.max(1) as u32,
    }
}

impl Shell {
    // NetworkDirectConnect --------------------------------------------------

    /// NetworkDirectConnectInit: a new TheLAN that left the lobby, the preferred name
    /// (else GUI:Player) and the remote address list with its first entry.
    pub(super) fn enter_direct_connect(&mut self) {
        let limits = Limits {
            colors: self.colors.len() as i32,
            templates: self.factions.len() as i32,
        };
        let player = bar_label(&self.bar, "GUI:Player").to_owned();
        let Some(s) = &self.lan else {
            return;
        };
        let ip = std::net::Ipv4Addr::from(s.lan.local_ip);
        let mut prefs = s.prefs.clone();
        prefs.name = s.lan.name.clone();
        let mut l = self.build_lan(&prefs, &s.default_name, ip, limits);
        l.request_lobby_leave();
        let name = if s.prefs.name.is_empty() {
            player
        } else {
            s.prefs.name.clone()
        };
        let Some(s) = &mut self.lan else {
            return;
        };
        s.lan = l;
        s.direct_name = name;
        s.remote = s.prefs.remote_ips.first().cloned().unwrap_or_default();
        s.remote_selected = (!s.prefs.remote_ips.is_empty()).then_some(0);
        s.remote_focus = false;
        s.pushed = false;
        self.screen = Screen::DirectConnect;
        self.w = Windows::default();
        self.select = false;
        self.dropped = None;
        self.typing = false;
        self.lobby_entered = Some(2);
    }
    /// The name typed, saved and set, at most 12 characters (the buttons'
    /// RequestSetName).
    fn direct_set_name(&mut self) {
        let Some(s) = &mut self.lan else {
            return;
        };
        s.prefs.name = s.direct_name.clone();
        write_json(&self.dir, LAN_PREFS, &s.prefs);
        let name: String = s
            .direct_name
            .chars()
            .take(lan::PLAYER_NAME_LENGTH)
            .collect();
        s.lan.request_set_name(&name);
    }
    /// UpdateRemoteIPList: a typed or picked address (`a.b.c.d`, optionally with
    /// `:port` or a `(comment)`) goes first; the picked entry leaves its old place,
    /// and a typed one drops entries with the same address.
    fn update_remote_ips(s: &mut Session) {
        let address = |entry: &str| -> Option<[u32; 4]> {
            let ip = entry.split(':').next()?.split('(').next()?.trim();
            let parts: Vec<u32> = ip
                .split('.')
                .filter_map(|p| p.trim().parse().ok())
                .collect();
            <[u32; 4]>::try_from(parts).ok()
        };
        let Some(new) = address(&s.remote) else {
            return;
        };
        let mut list = vec![s.remote.clone()];
        for (i, entry) in s.prefs.remote_ips.iter().enumerate() {
            match s.remote_selected {
                Some(selected) if i == selected => {}
                None if address(entry) == Some(new) => {}
                _ => list.push(entry.clone()),
            }
        }
        s.prefs.remote_ips = list;
        s.remote_selected = Some(0);
    }
    /// The remote address as JoinDirectConnectGame reads it: up to `(`, then four
    /// numbers.
    fn remote_address(text: &str) -> u32 {
        let ip = text.split('(').next().unwrap_or_default();
        let parts: Vec<u32> = ip
            .split('.')
            .map(|p| {
                let digits: String = p.trim().chars().take_while(char::is_ascii_digit).collect();
                digits.parse().unwrap_or(0)
            })
            .collect();
        if parts.len() < 4 {
            return 0;
        }
        (parts[0] << 24) + (parts[1] << 16) + (parts[2] << 8) + parts[3]
    }
    pub(super) fn direct_click(&mut self, short: &str) {
        if self.lan.as_ref().is_none_or(|s| s.pushed) {
            return;
        }
        self.typing = short == "EditPlayerName";
        if let Some(s) = &mut self.lan {
            s.remote_focus = short == "ComboboxRemoteIP";
        }
        match short {
            "ButtonBack" => {
                self.sound("GUIClick");
                self.direct_back();
            }
            "ButtonHost" => {
                // HostDirectConnectGame: the game is named after the local address.
                self.sound("GUIClick");
                self.direct_set_name();
                if let Some(s) = &mut self.lan {
                    let name = std::net::Ipv4Addr::from(s.lan.local_ip).to_string();
                    s.lan.request_game_create(&name, true);
                }
            }
            "ButtonJoin" => {
                // JoinDirectConnectGame.
                self.sound("GUIClick");
                self.direct_set_name();
                if let Some(s) = &mut self.lan {
                    let ip = Self::remote_address(&s.remote);
                    Self::update_remote_ips(s);
                    write_json(&self.dir, LAN_PREFS, &s.prefs);
                    s.lan.request_game_join_direct_connect(ip);
                }
            }
            "ComboboxRemoteIP" => {
                self.sound("GUIClick");
                let Some(w) = bar_window(&self.bar, &format!("{DIRECT}{short}")).cloned() else {
                    return;
                };
                let entries = self.lan.as_ref().map_or(0, |s| s.prefs.remote_ips.len());
                if entries > 0 {
                    let selected = self.lan.as_ref().and_then(|s| s.remote_selected);
                    let mut scroll = Scroll::default();
                    scroll.show(
                        &combo_geometry(&self.bar, &w, entries),
                        selected.unwrap_or(0),
                    );
                    self.dropped = Some(Dropped {
                        window: w.name.clone(),
                        scroll,
                    });
                }
            }
            _ => {}
        }
    }
    /// NetworkDirectConnect's Back (and Escape): the name is saved and set, and the
    /// shell pops to the LAN lobby, whose init resets TheLAN.
    pub(super) fn direct_back(&mut self) {
        self.direct_set_name();
        if let Some(s) = &mut self.lan {
            s.pushed = true;
            s.direct = false;
            s.lan.name = s
                .direct_name
                .chars()
                .take(lan::PLAYER_NAME_LENGTH)
                .collect();
        }
        self.lan_return_to_lobby();
    }
    /// The direct-connect typing: the name or the remote address, Escape for Back.
    fn direct_key(&mut self, escape: bool, enter: bool, backspace: bool, text: Option<&str>) {
        if escape {
            if self.dropped.take().is_none() && self.lan.as_ref().is_some_and(|s| !s.pushed) {
                self.direct_back();
            }
            return;
        }
        let typing = self.typing;
        let Some(s) = &mut self.lan else {
            return;
        };
        let (entry, max) = if typing {
            (&mut s.direct_name, DIRECT_NAME_LENGTH)
        } else if s.remote_focus {
            s.remote_selected = None;
            (&mut s.remote, REMOTE_LENGTH)
        } else {
            return;
        };
        if enter {
            return;
        }
        if backspace {
            entry.pop();
        } else if let Some(text) = text {
            for ch in text.chars().filter(|c| !c.is_control()) {
                if entry.chars().count() < max {
                    entry.push(ch);
                }
            }
        }
    }
    pub(super) fn direct_look(&self, short: &str, look: &mut Look) {
        if short == "StaticLocalIP"
            && let Some(s) = &self.lan
        {
            look.text = Some(std::net::Ipv4Addr::from(s.lan.local_ip).to_string());
        }
    }
    /// The remote address list's entries (PopulateRemoteIPComboBox, white) and the
    /// picked one.
    pub(super) fn remote_combo(&self) -> Option<(Entries, i32)> {
        let s = self.lan.as_ref()?;
        let entries = s
            .prefs
            .remote_ips
            .iter()
            .enumerate()
            .map(|(i, e)| (e.clone(), WHITE, i as i32))
            .collect();
        Some((entries, s.remote_selected.map_or(-1, |i| i as i32)))
    }
    fn direct_gadget(
        &self,
        c: &mut Canvas,
        skin: &Skin,
        short: &str,
        w: &Window,
        at: [f32; 4],
        state: usize,
    ) -> bool {
        let Some(s) = &self.lan else {
            return false;
        };
        let blink = (self.frame / 15).is_multiple_of(2);
        let caret = |text: &str, focus: bool| {
            if focus && blink {
                format!("{text}_")
            } else {
                text.to_owned()
            }
        };
        match short {
            "EditPlayerName" => {
                text_entry(
                    c,
                    skin,
                    w,
                    at,
                    state,
                    &caret(&s.direct_name, self.typing),
                    None,
                );
                true
            }
            "ComboboxRemoteIP" => {
                let entry = (caret(&s.remote, s.remote_focus), WHITE, 0);
                let open = self.dropped.as_ref().is_some_and(|d| d.window == w.name);
                combo_closed(c, skin, w, at, state, Some(&entry), open);
                true
            }
            _ => false,
        }
    }

    // GameInfoWindow ---------------------------------------------------------

    /// RefreshGameInfoWindow over StaticTextGameInfo for the selected game: the
    /// host's name, the map's name and each occupied slot in its color with its side
    /// icon (GameinfoRANDOM, GameinfoOBSRVR); hidden without a selection.
    pub(super) fn lan_game_info(&self, c: &mut Canvas, skin: &Skin) {
        let Some(game) = self
            .lan
            .as_ref()
            .and_then(|s| s.selected.and_then(|r| s.lan.games.get(r)))
        else {
            return;
        };
        let (Some(target), Some(parent)) = (
            bar_window(&self.bar, &format!("{LAN_LOBBY}StaticTextGameInfo")),
            bar_window(&self.bar, &format!("{GAME_INFO}ParentGameInfo")),
        ) else {
            return;
        };
        let (to, from) = (rect(target), rect(parent));
        // winSetPosition and winSetSize of the parent; the children move with it.
        let offset = [to[0] - from[0], to[1] - from[1]];
        let map = self
            .maps
            .iter()
            .find(|m| m.path().eq_ignore_ascii_case(&game.map))
            .map(|m| m.display.clone())
            .unwrap_or_else(|| game.map.rsplit('\\').next().unwrap_or_default().to_owned());
        let mut rows: Vec<saveload::Row> = vec![];
        let mut icons: Vec<Option<String>> = vec![];
        for slot in game.slots.iter().filter(|s| s.occupied()) {
            let color = usize::try_from(slot.color)
                .ok()
                .and_then(|c| self.colors.get(c))
                .map_or(WHITE, |c| {
                    let [r, g, b] = c.rgb.map(|v| v.clamp(0, 255) as u8);
                    [r, g, b, 255]
                });
            let name = match slot.state {
                lan::SlotState::EasyAi => bar_label(&self.bar, "GUI:EasyAI").to_owned(),
                lan::SlotState::MediumAi => bar_label(&self.bar, "GUI:MediumAI").to_owned(),
                lan::SlotState::HardAi => bar_label(&self.bar, "GUI:HardAI").to_owned(),
                _ => slot.name.clone(),
            };
            rows.push((vec![String::new(), name], color));
            icons.push(Some(match usize::try_from(slot.template) {
                _ if slot.template == lan::OBSERVER => "GameinfoOBSRVR".into(),
                Ok(t) if t < self.factions.len() => self.factions[t].side_icon.clone(),
                _ => "GameinfoRANDOM".into(),
            }));
        }
        let saved = c.offset;
        c.offset = [saved[0] + offset[0], saved[1] + offset[1]];
        scene::draw_layout_with(
            c,
            &self.bar,
            GAME_INFO,
            |w| w.has("HIDDEN"),
            |c, short, w| {
                let mut look = Look::default();
                match short {
                    "ParentGameInfo" => {
                        look.rect = Some([from[0], from[1], to[2], to[3]]);
                    }
                    "StaticTextGameName" => look.text = Some(game.slots[0].name.clone()),
                    "StaticTextMapName" => look.text = Some(map.clone()),
                    "ListBoxPlayers" => {
                        let icon = |n: usize| icons[n].as_deref().and_then(|i| skin.art(i));
                        saveload::draw_list_icons(c, skin, w, &rows, &icon, [22.0, 25.0]);
                        return Some(());
                    }
                    _ => {}
                }
                if !w.has("SEE_THRU") {
                    scene::draw_window(c, skin, w, &look);
                }
                Some(())
            },
        );
        c.offset = saved;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(shells: &mut [Shell; 2], seconds: u32) {
        for _ in 0..seconds * 30 {
            for shell in shells.iter_mut() {
                shell.advance(FRAME);
            }
            // The LAN between the two clients, in process: broadcasts reach the other.
            for from in 0..2 {
                let Some(s) = shells[from].lan.as_mut() else {
                    continue;
                };
                let ip = s.lan.local_ip;
                let outbox = std::mem::take(&mut s.lan.outbox);
                if let Some(other) = shells[1 - from].lan.as_mut() {
                    for (to, message) in outbox {
                        let message = lan::Message::decode(&message.encode()).unwrap();
                        if to.is_none_or(|t| t == other.lan.local_ip) {
                            other.lan.receive(ip, message);
                        }
                    }
                }
            }
        }
    }
    fn click(shell: &mut Shell, name: &str) {
        let w = bar_window(&shell.bar, name).unwrap_or_else(|| panic!("{name}"));
        let [x, y, width, height] = rect(w);
        shell.mouse_move([x + width / 2.0, y + height / 2.0]);
        shell.press(false);
        shell.release();
    }

    /// Two shells named after their LAN addresses, in the LAN lobby, carrying the
    /// datagrams themselves.
    fn lobby_pair(vfs: &VirtualFileSystem, test: &str, ips: [&str; 2]) -> [Shell; 2] {
        let shell = |name: &str, ip: &str| {
            let dir = PathBuf::from(format!(
                "{}/../../target/shell-lan-{test}-{name}",
                env!("CARGO_MANIFEST_DIR")
            ));
            let _ = std::fs::remove_dir_all(&dir);
            let prefs = Prefs {
                name: name.into(),
                ip: ip.into(),
                ..Default::default()
            };
            write_json(&dir, LAN_PREFS, &prefs);
            Shell::load(vfs, dir).unwrap()
        };
        let mut shells = [shell("Alice", ips[0]), shell("Bob", ips[1])];
        run(&mut shells, 1);
        for shell in &mut shells {
            shell.key(false, false, false, Some("x"));
        }
        run(&mut shells, 3);
        for shell in &mut shells {
            click(shell, &format!("{MAIN}ButtonMultiplayer"));
        }
        run(&mut shells, 2);
        for shell in &mut shells {
            click(shell, &format!("{MAIN}ButtonNetwork"));
        }
        run(&mut shells, 3);
        for shell in &mut shells {
            assert_eq!(shell.screen, Screen::LanLobby);
            shell.lan.as_mut().unwrap().socket = None;
        }
        run(&mut shells, 1);
        shells
    }

    /// Local integration (GameInfoWindow, NetworkDirectConnect, LANAPI): Bob's
    /// selected game shows its game info window. Then both open Direct Connect; Alice
    /// hosts, Bob types her address and joins without the lobby's game list, the
    /// address heads his remote list, and his leave returns to Direct Connect.
    #[test]
    fn installed_lan_shells_direct_connect() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let mut shells = lobby_pair(vfs, "direct", ["127.0.0.3", "127.0.0.4"]);
        click(&mut shells[0], &format!("{LAN_LOBBY}ButtonHost"));
        run(&mut shells, 2);
        shells[1].lan.as_mut().unwrap().selected = Some(0);
        let mut canvas = Canvas::default();
        let skin = shells[1].skin([0.0; 2]);
        shells[1].lan_game_info(&mut canvas, &skin);
        assert!(!canvas.vertices.is_empty(), "the game info window draws");
        click(&mut shells[0], &format!("{LAN_GAME}ButtonBack"));
        run(&mut shells, 2);
        assert_eq!(shells[0].screen, Screen::LanLobby);
        for shell in &mut shells {
            click(shell, &format!("{LAN_LOBBY}ButtonDirectConnect"));
        }
        run(&mut shells, 2);
        for (shell, name) in shells.iter().zip(["Alice", "Bob"]) {
            assert_eq!(shell.screen, Screen::DirectConnect);
            assert_eq!(shell.lan.as_ref().unwrap().direct_name, name);
        }
        click(&mut shells[0], &format!("{DIRECT}ButtonHost"));
        run(&mut shells, 1);
        assert_eq!(shells[0].screen, Screen::Lobby);
        assert!(shells[0].lan_game().unwrap().direct_connect);
        click(&mut shells[1], &format!("{DIRECT}ComboboxRemoteIP"));
        shells[1].key(false, false, false, Some("127.0.0.3"));
        click(&mut shells[1], &format!("{DIRECT}ButtonJoin"));
        run(&mut shells, 2);
        assert_eq!(shells[1].screen, Screen::Lobby);
        assert_eq!(shells[1].local_slot(), 1);
        assert_eq!(shells[0].lan_player_name(1).as_deref(), Some("Bob"));
        assert_eq!(
            shells[1].lan.as_ref().unwrap().prefs.remote_ips,
            ["127.0.0.3"]
        );
        click(&mut shells[1], &format!("{LAN_GAME}ButtonBack"));
        run(&mut shells, 2);
        assert_eq!(shells[1].screen, Screen::DirectConnect);
        assert_eq!(shells[1].lan.as_ref().unwrap().remote, "127.0.0.3");
    }

    /// Local integration (LanLobbyMenu, LanGameOptionsMenu, LANAPI): two shells open
    /// the Network button's LAN lobby; Alice hosts and Bob joins from the game list,
    /// picks a faction and accepts; Alice's Start counts down to both loading the same
    /// game, each with its own seat in TheNetwork.
    #[test]
    fn installed_lan_shells_host_join_and_start() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let mut shells = lobby_pair(vfs, "test", ["127.0.0.7", "127.0.0.8"]);
        let players: Vec<String> = (shells[1].lan.as_ref().unwrap().lan.players.iter())
            .map(|p| p.name.clone())
            .collect();
        assert_eq!(players, ["Alice", "Bob"]);
        click(&mut shells[0], &format!("{LAN_LOBBY}ButtonHost"));
        run(&mut shells, 2);
        assert_eq!(shells[0].screen, Screen::Lobby);
        let rows = shells[1].lobby_rows("ListboxGames").unwrap().0;
        assert_eq!(rows, vec![(vec!["Alice".to_owned()], WHITE)]);
        shells[1].lan.as_mut().unwrap().selected = Some(0);
        click(&mut shells[1], &format!("{LAN_LOBBY}ButtonJoin"));
        run(&mut shells, 2);
        assert_eq!(shells[1].screen, Screen::Lobby);
        assert_eq!(shells[1].local_slot(), 1);
        let gla = shells[1]
            .factions
            .iter()
            .position(|f| f.name == "FactionGLA")
            .unwrap();
        shells[1].combo_selected("ComboBoxPlayerTemplate1", gla as i32);
        run(&mut shells, 1);
        assert_eq!(
            shells[0].slots[1].template, gla as i32,
            "the host granted Bob's side"
        );
        assert_eq!(shells[0].lan_player_name(1).as_deref(), Some("Bob"));
        // Bob's Start is Accept; Alice's starts the countdown.
        click(&mut shells[1], &format!("{LAN_GAME}ButtonStart"));
        run(&mut shells, 1);
        assert!(shells[0].lan_game().unwrap().slots[1].accepted);
        click(&mut shells[0], &format!("{LAN_GAME}ButtonStart"));
        run(&mut shells, 7);
        let starts: Vec<(PathBuf, NetworkStart)> = shells
            .iter()
            .map(|s| {
                s.requests
                    .iter()
                    .find_map(|r| match r {
                        Request::Start {
                            scenario,
                            network: Some(n),
                            ..
                        } => Some((scenario.clone(), n.clone())),
                        _ => None,
                    })
                    .expect("the LAN game started")
            })
            .collect();
        let read = |p: &PathBuf| -> serde_json::Value {
            serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap()
        };
        let (mut a, mut b) = (read(&starts[0].0), read(&starts[1].0));
        assert_eq!(a["skirmish"]["local"], 1);
        assert_eq!(b["skirmish"]["local"], 2);
        a["skirmish"]["local"] = serde_json::Value::Null;
        b["skirmish"]["local"] = serde_json::Value::Null;
        assert_eq!(a, b, "both peers load the same game");
        let (na, nb) = (&starts[0].1, &starts[1].1);
        assert_eq!((na.local, nb.local), (0, 1));
        assert_eq!(na.players, nb.players);
        assert_eq!(na.addresses[1], Some("127.0.0.8:8088".parse().unwrap()));
        assert_eq!(nb.addresses[0], Some("127.0.0.7:8088".parse().unwrap()));
        assert_eq!(nb.bind, "127.0.0.8:8088".parse().unwrap());
    }

    /// Local integration (LanMapSelectMenu, OnHasMap, DoAnyMapTransfers over UDP
    /// loopback): only Alice has a user map. Her map list's RadioButtonUserMaps lists
    /// it, Bob joins without it and is told it will transfer, and at the start the
    /// transfer screen sends him its files before both load the same game.
    #[test]
    fn installed_lan_shells_transfer_a_user_map() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let mut shells = lobby_pair(vfs, "transfer", ["127.0.0.11", "127.0.0.12"]);
        let root = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/shell-lan-transfer-maps"
        ));
        let _ = std::fs::remove_dir_all(&root);
        let (alice, bob) = (root.join("alice"), root.join("bob"));
        std::fs::create_dir_all(alice.join("mine")).unwrap();
        std::fs::create_dir_all(&bob).unwrap();
        let stock = "maps/tournament desert/tournament desert";
        let map = vfs.read(&format!("{stock}.map")).unwrap();
        std::fs::write(alice.join("mine/mine.map"), &map).unwrap();
        std::fs::write(
            alice.join("mine/mine.tga"),
            vfs.read(&format!("{stock}.tga")).unwrap(),
        )
        .unwrap();
        for (shell, dir) in shells.iter_mut().zip([&alice, &bob]) {
            shell.user_dir = Some(dir.clone());
            shell.update_cache();
        }
        let mine = "user\\maps\\mine\\mine.map";
        assert!(
            shells[0]
                .maps
                .iter()
                .any(|m| m.key == mine && m.contents == 3)
        );
        assert!(!shells[1].maps.iter().any(|m| m.key == mine));

        click(&mut shells[0], &format!("{LAN_LOBBY}ButtonHost"));
        run(&mut shells, 2);
        click(&mut shells[0], &format!("{LAN_GAME}ButtonSelectMap"));
        run(&mut shells, 1);
        assert!(shells[0].select && shells[0].map_rows().iter().all(|m| m.official));
        click(&mut shells[0], &format!("{LAN_SELECT}RadioButtonUserMaps"));
        let keys: Vec<&str> = shells[0]
            .map_rows()
            .iter()
            .map(|m| m.key.as_str())
            .collect();
        assert_eq!(keys, [mine]);
        shells[0].select_row = 0;
        click(&mut shells[0], &format!("{LAN_SELECT}ButtonOK"));
        run(&mut shells, 1);
        let game = shells[0].lan_game().unwrap();
        assert_eq!(
            (game.map.as_str(), game.map_mask),
            ("user/maps/mine/mine.map", 3)
        );

        shells[1].lan.as_mut().unwrap().selected = Some(0);
        click(&mut shells[1], &format!("{LAN_LOBBY}ButtonJoin"));
        run(&mut shells, 2);
        assert_eq!(shells[1].local_slot(), 1);
        assert!(!shells[0].lan_game().unwrap().slots[1].has_map);
        let told = crate::ingame::format(
            bar_label(&shells[1].bar, "GUI:LocalPlayerNoMapWillTransfer"),
            &[crate::ingame::Arg::Str("mine.map")],
        );
        let chat = &shells[1].lan.as_ref().unwrap().game_chat;
        assert!(chat.iter().any(|(line, _)| *line == told), "{chat:?}");

        click(&mut shells[1], &format!("{LAN_GAME}ButtonStart"));
        run(&mut shells, 1);
        click(&mut shells[0], &format!("{LAN_GAME}ButtonStart"));
        run(&mut shells, 6);
        for shell in &shells {
            assert!(shell.transfer.is_some(), "the transfer screen is up");
            assert_eq!(shell.screen, Screen::Loading);
        }
        let file = format!("{}StaticTextCurrentFile", transfer::MAP_TRANSFER);
        assert!(shells[1].w.text.get(&file).is_some_and(|t| !t.is_empty()));
        let mut started = [false; 2];
        for _ in 0..600 {
            run(&mut shells, 1);
            for (i, shell) in shells.iter().enumerate() {
                started[i] |= shell
                    .requests
                    .iter()
                    .any(|r| matches!(r, Request::Start { .. }));
            }
            if started == [true, true] {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(started, [true, true]);
        assert_eq!(std::fs::read(bob.join("mine/mine.map")).unwrap(), map);
        assert!(bob.join("mine/mine.tga").exists());
        assert!(shells[1].maps.iter().any(|m| m.key == mine));
        for shell in &shells {
            assert!(
                shell.transferred.is_some(),
                "the game keeps the transfer's network"
            );
            assert!(shell.lan_game().unwrap().in_progress);
        }
    }
}
