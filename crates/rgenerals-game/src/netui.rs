//! The in-game network windows of a LAN game: InGameChat.wnd (InGameChat.cpp),
//! DisconnectScreen.wnd (DisconnectMenu, DisconnectWindow) and CRCMismatch.wnd
//! (`Network::setSawCRCMismatch`). The network itself is `rgenerals_scenario::network`.
use crate::playback::Playback;
use crate::render::Canvas;
use crate::scene::{self, Look, Skin, bar_label, draw_layout_with, draw_window, inside, rect};
use rgenerals_scenario::network::{Notice, Peer};
use rgenerals_scenario::templates::ControlBar;

pub const CHAT: &str = "InGameChat.wnd:";
pub const DISCONNECT: &str = "DisconnectScreen.wnd:";
pub const CRC: &str = "CRCMismatch.wnd:";
/// TextEntryChat's and the disconnect screen's TextEntry MAXLEN.
const CHAT_LENGTH: usize = 64;
const DISCONNECT_CHAT_LENGTH: usize = 128;
/// DisconnectMenu's `chatNormalColor`.
const RED: [u8; 4] = [255, 0, 0, 255];
/// The rows the disconnect screen has (every slot but the local one).
const ROWS: usize = 7;

/// InGameChatType; INGAME_CHAT_PLAYERS has no key (MSG_META_CHAT_PLAYERS is
/// commented out).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChatType {
    #[default]
    Everyone,
    Allies,
}

/// What a click on the network windows does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    /// InGameChat's ButtonClear.
    Clear,
    /// ButtonKickPlayerN: a vote against the slot.
    Vote(usize),
    /// ButtonQuitGame.
    Quit,
    /// Elsewhere on a window.
    Panel,
}

#[derive(Debug, Default)]
pub struct NetUi {
    /// InGameChat.wnd is shown (`IsInGameChatActive`).
    pub chat_open: bool,
    pub chat_type: ChatType,
    /// TextEntryChat; kept while hidden (`s_savedChat`).
    pub entry: String,
    /// DisconnectScreen.wnd is up.
    pub disconnect: bool,
    /// ListboxTextDisplay's lines.
    lines: Vec<(String, [u8; 4])>,
    scroll: crate::listbox::Scroll,
    /// The rows whose vote button was pressed since the screen came up.
    voted: [bool; ROWS],
    quit_pressed: bool,
    disconnect_entry: String,
}

use crate::observer::active;
/// The slot's player (`player%d`): its ID in a LAN game is the slot plus one.
fn slot_player(player: &Playback, slot: usize) -> Option<&rgenerals_sim::players::Player> {
    let id = slot as u32 + 1;
    player.world.core().players()?.player(id)
}
fn slot_name(player: &Playback, slot: usize) -> String {
    slot_player(player, slot)
        .map(|p| p.display_name.clone().unwrap_or_else(|| p.name.clone()))
        .unwrap_or_default()
}
/// The disconnect screen's row of a slot (`translatedSlotPosition`).
fn row_of(slot: usize, local: usize) -> Option<usize> {
    match slot.cmp(&local) {
        std::cmp::Ordering::Less => Some(slot),
        std::cmp::Ordering::Equal => None,
        std::cmp::Ordering::Greater => Some(slot - 1),
    }
}
/// `untranslatedSlotPosition`.
fn slot_of(row: usize, local: usize) -> usize {
    if row < local { row } else { row + 1 }
}

impl NetUi {
    /// MSG_META_CHAT_EVERYONE (Enter) and MSG_META_CHAT_ALLIES (Backspace) with the
    /// chat hidden: ShowInGameChat, then SetInGameChatType.
    pub fn open(&mut self, kind: ChatType) {
        self.chat_open = true;
        self.chat_type = kind;
    }
    /// HideInGameChat: the line stays for the next show.
    pub fn hide(&mut self) {
        self.chat_open = false;
    }
    /// The chat line's keys while it is shown: Escape hides it, Enter sends the
    /// trimmed line (GEM_EDIT_DONE's ToggleInGameChat) and hides it.
    pub fn chat_key(
        &mut self,
        escape: bool,
        enter: bool,
        backspace: bool,
        text: Option<&str>,
    ) -> Option<String> {
        if escape {
            self.hide();
        } else if enter {
            let line = std::mem::take(&mut self.entry).trim().to_owned();
            self.hide();
            return (!line.is_empty()).then_some(line);
        } else {
            edit(&mut self.entry, backspace, text, CHAT_LENGTH);
        }
        None
    }
    /// The disconnect screen's TextEntry: Enter sends the trimmed line.
    pub fn disconnect_key(
        &mut self,
        enter: bool,
        backspace: bool,
        text: Option<&str>,
    ) -> Option<String> {
        if enter {
            let line = std::mem::take(&mut self.disconnect_entry).trim().to_owned();
            return (!line.is_empty()).then_some(line);
        }
        edit(
            &mut self.disconnect_entry,
            backspace,
            text,
            DISCONNECT_CHAT_LENGTH,
        );
        None
    }
    /// ToggleInGameChat's send: `handleInGameSlashCommands` answers `/host` with the
    /// hosting status (no GameSpy hosting in a LAN game) and sends nothing; any other
    /// line goes out language filtered.
    pub fn outgoing(player: &mut Playback, line: &str) -> Option<String> {
        let command = line.strip_prefix('/').map(|rest| {
            let token = rest.split([' ', '\t', '\n', '\r']).find(|t| !t.is_empty());
            token.unwrap_or_default().to_ascii_lowercase()
        });
        if command.as_deref() == Some("host") {
            let frame = player.world.tick();
            let bar = &player.control_bar;
            let text = "Hosting qr2:0 thread:0".to_owned();
            player.in_game.add_message_text(bar, text, frame);
            return None;
        }
        Some(player.control_bar.language_filter.filter_line(line))
    }
    /// The chat's player mask (ToggleInGameChat): everyone not muted, or mutual allies
    /// and the local player.
    pub fn mask(&self, player: &Playback, local: usize) -> u32 {
        let core = player.world.core();
        let Some(registry) = core.players() else {
            return 0;
        };
        let me = local as u32 + 1;
        let allied = |a: u32, b: u32| {
            registry.relationship(a, b) == Some(rgenerals_sim::players::Relationship::Allies)
        };
        (0..rgenerals_scenario::lan::MAX_SLOTS)
            .filter(|&slot| {
                let id = slot as u32 + 1;
                registry.player(id).is_some()
                    && match self.chat_type {
                        ChatType::Everyone => !player.muted[slot],
                        ChatType::Allies => id == me || (allied(id, me) && allied(me, id)),
                    }
            })
            .fold(0, |mask, slot| mask | 1 << slot)
    }
    /// Follows the peer: the disconnect screen comes up (`DisconnectMenu::showScreen`,
    /// which hides the chat; the caller hides the quit menu and diplomacy) or goes.
    /// True when it just came up.
    pub fn follow(&mut self, bar: &ControlBar, peer: &Peer) -> bool {
        let on = peer.disconnect_screen();
        let shown = on && !self.disconnect;
        if shown {
            self.hide();
            self.voted = [false; ROWS];
            self.quit_pressed = false;
            self.lines = vec![(
                bar_label(bar, "GUI:InternetDisconnectionMenuBody1").to_owned(),
                [255; 4],
            )];
            self.scroll = Default::default();
        }
        self.disconnect = on;
        shown
    }
    /// The peer's notices: chat lines go to the message area in the sender's color
    /// with GUICommunicatorIncoming when they are for the local slot and visible
    /// (an observer's chat only reaches observers); disconnect chat and departures
    /// go to the disconnect screen's list, departures also to the message area.
    pub fn notices(&mut self, player: &mut Playback, notices: Vec<Notice>, local: usize) {
        let frame = player.world.tick();
        for notice in notices {
            match notice {
                Notice::Chat { from, text, mask } => {
                    let line = format!("[{}] {text}", slot_name(player, from));
                    let Some(sender) = slot_player(player, from).map(|p| p.id) else {
                        let bar = &player.control_bar;
                        player.in_game.add_message_text(bar, line, frame);
                        continue;
                    };
                    let me = local as u32 + 1;
                    let observer = !active(player, me);
                    // canSeeChat: observers see everything, the rest only unmuted
                    // active players.
                    let seen = observer || (active(player, sender) && !player.muted[from]);
                    if mask & (1 << local) != 0 && seen {
                        let [r, g, b] = crate::presentation::house(player, sender)
                            .map(|v| (v * 255.0).round() as u8);
                        let bar = &player.control_bar;
                        player
                            .in_game
                            .add_message_color(bar, line, Some([r, g, b, 255]), frame);
                        player.in_game.sounds.push("GUICommunicatorIncoming");
                    }
                }
                Notice::DisconnectChat { from, text } => {
                    let line = format!("[{}] {text}", slot_name(player, from));
                    self.lines.push((line, RED));
                }
                Notice::Left { slot } => {
                    let name = slot_name(player, slot);
                    let bar = &player.control_bar;
                    let text = crate::ingame::format(
                        crate::ingame::text(bar, "Network:PlayerLeftGame"),
                        &[crate::ingame::Arg::Str(&name)],
                    );
                    self.lines.push((text.clone(), RED));
                    if !name.is_empty() {
                        player.in_game.add_message_text(bar, text, frame);
                        player.in_game.sounds.push("GUIMessageReceived");
                    }
                }
                // Files only cross before the game (the map transfer screen).
                Notice::File { .. } => {}
            }
        }
    }
    /// The vote button's row was pressed (DisconnectControlSystem disables it).
    pub fn press_vote(&mut self, row: usize) {
        self.voted[row] = true;
    }
    pub fn press_quit(&mut self) {
        self.quit_pressed = true;
    }
    /// The network window under the cursor.
    pub fn hit(&self, bar: &ControlBar, peer: &Peer, cursor: [f32; 2]) -> Option<Click> {
        let at = |name: &str| scene::bar_window(bar, name).map(rect);
        let on = |name: &str| at(name).is_some_and(|r| inside(cursor, r));
        if self.disconnect {
            if on(&format!("{DISCONNECT}ButtonQuitGame")) && !self.quit_pressed {
                return Some(Click::Quit);
            }
            for row in 0..ROWS {
                let slot = slot_of(row, peer.local());
                if peer.connected(slot)
                    && !self.voted[row]
                    && on(&format!("{DISCONNECT}ButtonKickPlayer{}", row + 1))
                {
                    return Some(Click::Vote(slot));
                }
            }
            return on(&format!("{DISCONNECT}DisconnectWindow")).then_some(Click::Panel);
        }
        if self.chat_open {
            if on(&format!("{CHAT}ButtonClear")) {
                return Some(Click::Clear);
            }
            return on(&format!("{CHAT}ParentInGameChat")).then_some(Click::Panel);
        }
        None
    }
    /// The row of a slot's vote button.
    pub fn row(peer: &Peer, slot: usize) -> Option<usize> {
        row_of(slot, peer.local())
    }
    /// The chat line, the disconnect screen and the CRC mismatch window, over the
    /// game's windows.
    pub fn draw(&self, c: &mut Canvas, skin: &Skin, player: &Playback, peer: &Peer, frame: u32) {
        let bar = skin.bar;
        let blink = (frame / 15).is_multiple_of(2);
        if self.chat_open {
            let observer = !active(player, peer.local() as u32 + 1);
            let kind = match self.chat_type {
                ChatType::Everyone if observer => "Chat:Observers",
                ChatType::Everyone => "Chat:Everyone",
                ChatType::Allies => "Chat:Allies",
            };
            draw_layout_with(
                c,
                bar,
                CHAT,
                |w| w.has("HIDDEN"),
                |c, name, w| {
                    match name {
                        "TextEntryChat" => {
                            let text = if blink {
                                format!("{}_", self.entry)
                            } else {
                                self.entry.clone()
                            };
                            crate::shell::text_entry(c, skin, w, rect(w), 0, &text, None);
                        }
                        "StaticTextChatType" => {
                            let look = Look {
                                text: Some(bar_label(bar, kind).to_owned()),
                                ..Look::default()
                            };
                            draw_window(c, skin, w, &look);
                        }
                        _ => draw_window(c, skin, w, &Look::default()),
                    }
                    Some(())
                },
            );
        }
        if self.disconnect {
            self.draw_disconnect(c, skin, peer, player, blink);
        }
        if peer.desync().is_some() {
            draw_layout_with(
                c,
                bar,
                CRC,
                |w| w.has("HIDDEN"),
                |c, _, w| {
                    if !w.has("SEE_THRU") {
                        draw_window(c, skin, w, &Look::default());
                    }
                    Some(())
                },
            );
        }
    }
    fn draw_disconnect(
        &self,
        c: &mut Canvas,
        skin: &Skin,
        peer: &Peer,
        player: &Playback,
        blink: bool,
    ) {
        let bar = skin.bar;
        let local = peer.local();
        // The row a control belongs to and its slot, while the slot is connected.
        let row = |name: &str| {
            let digits = name.trim_start_matches(|ch: char| !ch.is_ascii_digit());
            let n: usize = digits.chars().next()?.to_digit(10)? as usize;
            let slot = slot_of(n.checked_sub(1)?, local);
            Some((n - 1, slot))
        };
        draw_layout_with(
            c,
            bar,
            DISCONNECT,
            |w| {
                let name = w.name.strip_prefix(DISCONNECT).unwrap_or_default();
                // hidePacketRouterTimeout; setPlayerName/removePlayer hide the rows
                // of empty and departed slots.
                if name.starts_with("StaticPacketRouterTimeout") {
                    return true;
                }
                if name.starts_with("StaticPlayer") || name.starts_with("ButtonKickPlayer") {
                    return row(name).is_none_or(|(_, slot)| !peer.connected(slot));
                }
                w.has("HIDDEN")
            },
            |c, name, w| {
                let at = rect(w);
                match name {
                    "ListboxTextDisplay" => {
                        let font = scene::bar_font(bar, w);
                        let width = at[2] - crate::listbox::WIDTH - 5.0;
                        let rows: Vec<crate::saveload::Row> = self
                            .lines
                            .iter()
                            .flat_map(|(text, color)| {
                                crate::text::wrap(&font, text, width)
                                    .into_iter()
                                    .map(|l| (vec![l], *color))
                            })
                            .collect();
                        let g = crate::saveload::geometry(bar, w, rows.len());
                        let mut scroll = self.scroll;
                        scroll.autoscroll(&g);
                        crate::saveload::draw_list(c, skin, w, &rows, None, &scroll, false);
                    }
                    "TextEntry" => {
                        let entry = &self.disconnect_entry;
                        let text = if blink {
                            format!("{entry}_")
                        } else {
                            entry.clone()
                        };
                        crate::shell::text_entry(c, skin, w, at, 0, &text, None);
                    }
                    _ => {
                        let mut look = Look::default();
                        if let Some((n, slot)) = row(name) {
                            if name.ends_with("Name") {
                                look.text = Some(slot_name(player, slot));
                            } else if name.ends_with("Timeout") {
                                look.text = Some(peer.timeout_left(slot).to_string());
                            } else if name.ends_with("Votes") {
                                look.text = Some(peer.votes(slot).to_string());
                            } else if name.starts_with("ButtonKickPlayer") {
                                look.disabled = self.voted[n];
                            }
                        }
                        if name == "ButtonQuitGame" {
                            look.disabled = self.quit_pressed;
                        }
                        if !w.has("SEE_THRU") {
                            draw_window(c, skin, w, &look);
                        }
                    }
                }
                Some(())
            },
        );
    }
}
/// A text entry's typing up to its MAXLEN.
pub(crate) fn edit(entry: &mut String, backspace: bool, text: Option<&str>, max: usize) {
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
