//! The LAN lobby (LANAPI): rgenerals clients find each other's games by broadcast, join
//! one, agree on its options (GameInfo's options string) and start it together.
//! Host-side: the transport, the clock and the menus belong to the host; this module
//! keeps the original's state machine and messages. See docs/NETWORK.md.
//!
//! Ported: LANAPI's requests, handlers, resend and timeout logic, the LANAPICallbacks
//! `On*` handlers that change game state, LANGameInfo's `ParseGameOptionsString`,
//! GameInfo's `GameInfoToAsciiString` and `ParseAsciiStringToGameInfo`, GameSlot's
//! states and LanGameOptionsMenu's StartPressed and slot handlers. The message
//! encoding and its UDP delivery are rgenerals's own (D32); serials and the MOTD are
//! not ported.
use serde::{Deserialize, Serialize};

/// GameInfo's MAX_SLOTS.
pub const MAX_SLOTS: usize = 8;
/// g_lanLoginNameLength and g_lanHostNameLength: messages carry one character of each.
const LOGIN_LENGTH: usize = 1;
const HOST_LENGTH: usize = 1;
/// LANAPI's `lobbyPort` (UDP).
pub const LOBBY_PORT: u16 = 8086;
/// NETWORK_BASE_PORT_NUMBER: each LAN slot's game port.
pub const GAME_PORT: u16 = 8088;
/// `WouldMapTransfer`: a map in the user's map folder can be sent to a player
/// without it (`DoAnyMapTransfers`); official maps cannot.
pub fn would_map_transfer(map: &str) -> bool {
    map.to_ascii_lowercase()
        .replace('\\', "/")
        .starts_with(rgenerals_assets::vfs::USER_MAPS)
}
/// LANAPI::s_resendDelta: how often a client announces itself (ms).
pub const RESEND_MS: u64 = 10_000;
/// LANAPI's `m_actionTimeout` (ms).
pub const ACTION_TIMEOUT_MS: u64 = 5_000;
/// LANAPIUpdateDelay (ms).
const UPDATE_MS: u64 = 200;
/// g_lanGameNameLength and g_lanPlayerNameLength.
pub const GAME_NAME_LENGTH: usize = 16;
pub const PLAYER_NAME_LENGTH: usize = 12;
/// g_lanMaxChatLength.
pub const MAX_CHAT_LENGTH: usize = 100;
/// m_lanMaxOptionsLength with MAX_PACKET_SIZE 476.
const MAX_OPTIONS_LENGTH: usize =
    476 - (8 + (GAME_NAME_LENGTH + 1) * 2 + 4 + (PLAYER_NAME_LENGTH + 1) * 2 + 2 + 2);
/// PLAYERTEMPLATE_OBSERVER, PLAYERTEMPLATE_RANDOM and PLAYERTEMPLATE_MIN.
pub const OBSERVER: i32 = -2;
pub const RANDOM: i32 = -1;
/// FirewallHelperClass::FIREWALL_TYPE_SIMPLE and FIREWALL_MAX.
const NAT_SIMPLE: i32 = 1;
const NAT_MAX: i32 = 128;

/// SlotState.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SlotState {
    Open,
    #[default]
    Closed,
    EasyAi,
    MediumAi,
    HardAi,
    Player,
}
impl SlotState {
    /// The lobby combo box's order (GameSlot's SlotState values).
    pub const ALL: [SlotState; 6] = [
        SlotState::Open,
        SlotState::Closed,
        SlotState::EasyAi,
        SlotState::MediumAi,
        SlotState::HardAi,
        SlotState::Player,
    ];
    pub fn ai(self) -> bool {
        matches!(
            self,
            SlotState::EasyAi | SlotState::MediumAi | SlotState::HardAi
        )
    }
    /// GameSlot::setState's names for the non-human states (generals.csf labels).
    pub fn label(self) -> &'static str {
        match self {
            SlotState::Open => "GUI:Open",
            SlotState::EasyAi => "GUI:EasyAI",
            SlotState::MediumAi => "GUI:MediumAI",
            SlotState::HardAi => "GUI:HardAI",
            SlotState::Closed | SlotState::Player => "GUI:Closed",
        }
    }
}

/// GameSlot and LANGameSlot: -1 is the lobby's random color, side, start and no team.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameSlot {
    pub state: SlotState,
    /// The human's name; a non-human slot's state label.
    pub name: String,
    pub ip: u32,
    pub port: u16,
    pub accepted: bool,
    pub has_map: bool,
    pub color: i32,
    pub template: i32,
    pub start: i32,
    pub team: i32,
    pub nat: i32,
    /// LANGameSlot::m_lastHeard (host's clock, ms).
    pub last_heard: u64,
}
impl Default for GameSlot {
    /// GameSlot::reset.
    fn default() -> Self {
        Self {
            state: SlotState::Closed,
            name: String::new(),
            ip: 0,
            port: 0,
            accepted: false,
            has_map: true,
            color: -1,
            template: -1,
            start: -1,
            team: -1,
            nat: NAT_SIMPLE,
            last_heard: 0,
        }
    }
}
impl GameSlot {
    /// GameSlot::setState: anything but one AI becoming another resets the choices; a
    /// human starts unaccepted, everything else accepted with the map.
    pub fn set_state(&mut self, state: SlotState, name: &str, ip: u32) {
        if !(self.state.ai() && state.ai()) {
            (self.color, self.start, self.template, self.team) = (-1, -1, -1, -1);
        }
        if state == SlotState::Player {
            *self = Self::default();
            self.state = state;
            self.name = name.to_owned();
        } else {
            self.state = state;
            self.accepted = true;
            self.has_map = true;
            self.name = state.label().to_owned();
        }
        self.ip = ip;
    }
    pub fn with_state(state: SlotState, name: &str, ip: u32) -> Self {
        let mut slot = Self::default();
        slot.set_state(state, name, ip);
        slot
    }
    pub fn human(&self) -> bool {
        self.state == SlotState::Player
    }
    pub fn ai(&self) -> bool {
        self.state.ai()
    }
    pub fn occupied(&self) -> bool {
        self.human() || self.ai()
    }
    pub fn open(&self) -> bool {
        self.state == SlotState::Open
    }
    /// GameSlot::unAccept: only humans un-accept.
    pub fn unaccept(&mut self) {
        if self.human() {
            self.accepted = false;
        }
    }
    pub fn set_map_availability(&mut self, has_map: bool) {
        if self.human() {
            self.has_map = has_map;
        }
    }
    fn is_player_ip(&self, ip: u32) -> bool {
        self.human() && self.ip == ip
    }
}

/// What ParseAsciiStringToGameInfo checks indices against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// TheMultiplayerSettings->getNumColors().
    pub colors: i32,
    /// ThePlayerTemplateStore->getPlayerTemplateCount().
    pub templates: i32,
}

/// GameInfo and LANGameInfo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameInfo {
    pub name: String,
    pub slots: [GameSlot; MAX_SLOTS],
    /// The map's VFS path (`maps/<name>/<name>.map`), or "NOMAP".
    pub map: String,
    pub map_mask: i32,
    pub map_crc: u32,
    pub map_size: u32,
    pub seed: i32,
    pub crc_interval: i32,
    pub use_stats: i32,
    pub superweapon_restriction: u16,
    pub starting_cash: u32,
    pub old_factions_only: bool,
    pub in_game: bool,
    pub in_progress: bool,
    pub direct_connect: bool,
    pub local_ip: u32,
    /// LANGameInfo::m_lastHeard (ms).
    pub last_heard: u64,
}
impl GameInfo {
    pub fn new(local_ip: u32, starting_cash: u32) -> Self {
        Self {
            name: String::new(),
            slots: Default::default(),
            map: "NOMAP".into(),
            map_mask: 0,
            map_crc: 0,
            map_size: 0,
            seed: 0,
            crc_interval: crate::network::NET_CRC_INTERVAL as i32,
            use_stats: 1,
            superweapon_restriction: 0,
            starting_cash,
            old_factions_only: false,
            in_game: false,
            in_progress: false,
            direct_connect: false,
            local_ip,
            last_heard: 0,
        }
    }
    /// GameInfo::reset (the seed is the caller's GetTickCount).
    fn reset(&mut self, seed: i32) {
        let keep = (
            self.name.clone(),
            self.local_ip,
            self.starting_cash,
            self.direct_connect,
            self.last_heard,
        );
        *self = Self::new(keep.1, keep.2);
        (self.name, self.direct_connect, self.last_heard) = (keep.0, keep.3, keep.4);
        self.seed = seed;
    }
    /// GameInfo::enterGame.
    pub fn enter_game(&mut self, seed: i32) {
        self.reset(seed);
        self.in_game = true;
        self.in_progress = false;
    }
    /// GameInfo::startGame: open slots close.
    pub fn start_game(&mut self) {
        self.close_open_slots();
        self.in_progress = true;
    }
    /// GameInfo::setSlot: slot 0 (the host) is always accepted with the map.
    pub fn set_slot(&mut self, index: usize, mut slot: GameSlot) {
        if index == 0 {
            slot.accepted = true;
            slot.has_map = true;
        }
        self.slots[index] = slot;
    }
    pub fn ip(&self, slot: usize) -> u32 {
        self.slots[slot].ip
    }
    /// GameInfo::getLocalSlotNum.
    pub fn local_slot(&self) -> Option<usize> {
        if !self.in_game {
            return None;
        }
        self.slots
            .iter()
            .position(|s| s.is_player_ip(self.local_ip))
    }
    /// GameInfo::amIHost.
    pub fn am_i_host(&self) -> bool {
        self.in_game && self.slots[0].is_player_ip(self.local_ip)
    }
    /// GameInfo::getSlotNum by name.
    pub fn slot_of(&self, name: &str) -> Option<usize> {
        if !self.in_game {
            return None;
        }
        self.slots
            .iter()
            .position(|s| s.human() && s.name.eq_ignore_ascii_case(name))
    }
    /// GameInfo::resetAccepted.
    pub fn reset_accepted(&mut self) {
        self.slots[0].accepted = true;
        for slot in &mut self.slots[1..] {
            slot.unaccept();
        }
    }
    /// GameInfo::adjustSlotsForMap: opens free slots up to the map's player count and
    /// closes the rest (nobody is kicked).
    pub fn adjust_slots_for_map(&mut self, players: usize) {
        let mut taken = self.slots.iter().filter(|s| s.occupied()).count();
        for i in 0..MAX_SLOTS {
            if self.slots[i].occupied() {
                continue;
            }
            let state = if players > taken {
                taken += 1;
                SlotState::Open
            } else {
                SlotState::Closed
            };
            self.set_slot(i, GameSlot::with_state(state, "", 0));
        }
    }
    /// GameInfo::closeOpenSlots.
    pub fn close_open_slots(&mut self) {
        for i in 0..MAX_SLOTS {
            if !self.slots[i].occupied() {
                self.set_slot(i, GameSlot::with_state(SlotState::Closed, "", 0));
            }
        }
    }
    /// The map's directory, as GameInfoToAsciiString's `M=` keeps it.
    fn map_directory(&self) -> String {
        let path = self.map.replace('\\', "/");
        match path.rfind('/') {
            Some(end) => path[..end].to_owned(),
            None => String::new(),
        }
    }
    /// GameInfoToAsciiString.
    pub fn to_options(&self) -> String {
        let mut out = format!(
            "US={};M={:02x}{};MC={:X};MS={};SD={};C={};SR={};SC={};O={};",
            self.use_stats,
            self.map_mask,
            self.map_directory(),
            self.map_crc,
            self.map_size,
            self.seed,
            self.crc_interval,
            self.superweapon_restriction,
            self.starting_cash,
            if self.old_factions_only { 'Y' } else { 'N' },
        );
        out.push_str("S=");
        for (i, slot) in self.slots.iter().enumerate() {
            let entry = if slot.human() {
                let tail = format!(
                    ",{:X},{},{}{},{},{},{},{},{}:",
                    slot.ip,
                    slot.port,
                    if slot.accepted { 'T' } else { 'F' },
                    if slot.has_map { 'T' } else { 'F' },
                    slot.color,
                    slot.template,
                    slot.start,
                    slot.team,
                    slot.nat
                );
                // Names share what is left of the options length.
                let used = tail.len() + out.len() + 2;
                let most = MAX_OPTIONS_LENGTH.saturating_sub(used) / (MAX_SLOTS - i);
                let name: String = slot.name.chars().take(most).collect();
                format!("H{name}{tail}")
            } else if slot.ai() {
                let c = match slot.state {
                    SlotState::EasyAi => 'E',
                    SlotState::MediumAi => 'M',
                    _ => 'H',
                };
                format!(
                    "C{c},{},{},{},{}:",
                    slot.color, slot.template, slot.start, slot.team
                )
            } else if slot.open() {
                "O:".into()
            } else {
                "X:".into()
            };
            out.push_str(&entry);
        }
        out.push(';');
        out
    }
    /// ParseAsciiStringToGameInfo: all keys must be present and every slot valid, or
    /// nothing changes.
    pub fn parse_options(&mut self, options: &str, limits: Limits) -> bool {
        let Some(parsed) = parse_options(options, limits) else {
            return false;
        };
        for (i, slot) in parsed.slots.into_iter().enumerate() {
            self.set_slot(i, slot);
        }
        self.map = parsed.map;
        self.map_crc = parsed.map_crc;
        self.map_size = parsed.map_size;
        self.map_mask = parsed.map_mask;
        self.seed = parsed.seed;
        self.crc_interval = parsed.crc_interval.min(100);
        self.use_stats = parsed.use_stats;
        self.superweapon_restriction = parsed.superweapon_restriction;
        self.starting_cash = parsed.starting_cash;
        self.old_factions_only = parsed.old_factions_only;
        true
    }
    /// The occupied slots as a skirmish scenario's players (GameLogic::startNewGame
    /// over TheGameInfo): slot `i` plays as player `i + 1`, random choices are left for
    /// `lobby::resolve` with the game's seed, and `local` names this client's player.
    pub fn scenario(&self, factions: &[String]) -> serde_json::Value {
        let players: Vec<crate::Slot> = self
            .slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.occupied())
            .map(|(i, s)| crate::Slot {
                player: i as u32 + 1,
                name: s.human().then(|| s.name.clone()),
                template: if s.template == OBSERVER {
                    Some(crate::lobby::OBSERVER.into())
                } else {
                    usize::try_from(s.template)
                        .ok()
                        .and_then(|t| factions.get(t).cloned())
                },
                start: (s.start >= 0).then(|| s.start as u32 + 1),
                color: usize::try_from(s.color).ok(),
                ai: s.ai(),
                difficulty: match s.state {
                    SlotState::EasyAi => crate::SkirmishDifficulty::Easy,
                    SlotState::HardAi => crate::SkirmishDifficulty::Hard,
                    _ => crate::SkirmishDifficulty::Medium,
                },
                team: (s.team >= 0).then_some(s.team),
            })
            .collect();
        serde_json::json!({
            "schema_version": 2,
            "rules": "zero_hour_1_04_source_subset_v1",
            "seed": self.seed as u32,
            "terrain": { "map": self.map, "active_boundary": 0 },
            "skirmish": {
                "money": self.starting_cash,
                "players": players,
                "superweapon_limit": self.superweapon_restriction > 0,
                "local": self.local_slot().map(|s| s as u32 + 1),
                "network": true,
            },
            "objects": [],
            "map_objects": true,
            "tick_limit": 432000,
            "messages": [],
        })
    }
    /// The network core's players by slot (`Network::parseUserList`): each human
    /// slot's player.
    pub fn network_players(&self) -> Vec<Option<u32>> {
        self.slots
            .iter()
            .enumerate()
            .map(|(i, s)| s.human().then_some(i as u32 + 1))
            .collect()
    }
}

struct Parsed {
    slots: Vec<GameSlot>,
    map: String,
    map_mask: i32,
    map_crc: u32,
    map_size: u32,
    seed: i32,
    crc_interval: i32,
    use_stats: i32,
    superweapon_restriction: u16,
    starting_cash: u32,
    old_factions_only: bool,
}

/// atoi.
fn atoi(s: &str) -> i64 {
    let s = s.trim_start();
    let (sign, digits) = match s.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, s.strip_prefix('+').unwrap_or(s)),
    };
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    sign * digits[..end].parse::<i64>().unwrap_or(0)
}
fn hex(s: &str) -> u32 {
    let end = s.find(|c: char| !c.is_ascii_hexdigit()).unwrap_or(s.len());
    u32::from_str_radix(&s[..end], 16).unwrap_or(0)
}

fn parse_options(options: &str, limits: Limits) -> Option<Parsed> {
    let mut p = Parsed {
        slots: vec![GameSlot::default(); MAX_SLOTS],
        map: String::new(),
        map_mask: 0,
        map_crc: 0,
        map_size: 0,
        seed: 0,
        crc_interval: 100,
        use_stats: 1,
        superweapon_restriction: 0,
        starting_cash: 0,
        old_factions_only: false,
    };
    let mut seen = 0u32;
    // strtok on ';' skips empty tokens.
    for pair in options.split(';').filter(|t| !t.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        if value.is_empty() {
            return None;
        }
        match key {
            "US" => (p.use_stats, seen) = (atoi(value) as i32, seen | 1),
            "M" => {
                if value.len() < 3 {
                    return None;
                }
                p.map_mask = i32::from_str_radix(&value[..2], 16).unwrap_or(0);
                let dir = value[2..].replace('\\', "/");
                let leaf = dir.rsplit('/').next().unwrap_or("").to_owned();
                p.map = format!("{dir}/{leaf}.map");
                seen |= 2;
            }
            "MC" => (p.map_crc, seen) = (hex(value), seen | 4),
            "MS" => (p.map_size, seen) = (atoi(value) as u32, seen | 8),
            "SD" => (p.seed, seen) = (atoi(value) as i32, seen | 16),
            "C" => (p.crc_interval, seen) = (atoi(value) as i32, seen | 32),
            "SR" => (p.superweapon_restriction, seen) = (atoi(value) as u16, seen | 64),
            "SC" => (p.starting_cash, seen) = (atoi(value) as u32, seen | 128),
            "O" => (p.old_factions_only, seen) = (value.eq_ignore_ascii_case("Y"), seen | 256),
            "S" => {
                p.slots = parse_slots(value, limits)?;
                seen |= 512;
            }
            _ => return None,
        }
    }
    (seen == 1023).then_some(p)
}

fn parse_slots(value: &str, limits: Limits) -> Option<Vec<GameSlot>> {
    let mut slots = vec![GameSlot::default(); MAX_SLOTS];
    let mut raw = value.split(':').filter(|t| !t.is_empty());
    let color_ok = |c: i64| c >= -1 && c < i64::from(limits.colors);
    let template_ok = |t: i64| t >= i64::from(OBSERVER) && t < i64::from(limits.templates);
    let team_ok = |t: i64| t >= -1 && t < (MAX_SLOTS / 2) as i64;
    for slot in &mut slots {
        let entry = raw.next().unwrap_or("");
        let mut fields = entry.split(',').filter(|t| !t.is_empty());
        let mut next = || fields.next();
        match entry.chars().next() {
            Some('H') => {
                let name = next()?.get(1..)?.to_owned();
                if name.is_empty() {
                    return None;
                }
                let ip = hex(next()?);
                slot.set_state(SlotState::Player, &name, ip);
                slot.port = atoi(next()?) as u16;
                let flags = next()?.as_bytes();
                if flags.len() != 2 {
                    return None;
                }
                match flags[0] {
                    b'T' => slot.accepted = true,
                    b'F' => slot.unaccept(),
                    _ => {}
                }
                slot.set_map_availability(flags[1] == b'T');
                let color = atoi(next()?);
                let template = atoi(next()?);
                let start = atoi(next()?);
                let team = atoi(next()?);
                let nat = atoi(next()?);
                if !color_ok(color)
                    || !template_ok(template)
                    || !(-1..MAX_SLOTS as i64).contains(&start)
                    || !team_ok(team)
                    || !(0..=i64::from(NAT_MAX)).contains(&nat)
                {
                    return None;
                }
                let s = &mut *slot;
                (s.color, s.template, s.start, s.team, s.nat) = (
                    color as i32,
                    template as i32,
                    start as i32,
                    team as i32,
                    nat as i32,
                );
            }
            Some('C') => {
                let state = match next()?.chars().nth(1) {
                    Some('E') => SlotState::EasyAi,
                    Some('M') => SlotState::MediumAi,
                    Some('H') => SlotState::HardAi,
                    _ => return None,
                };
                slot.set_state(state, "", 0);
                let color = atoi(next()?);
                let template = atoi(next()?);
                let start = atoi(next()?);
                let team = atoi(next()?);
                // The original compares the slot's own (unset) start, so only the
                // range check bites.
                if !color_ok(color)
                    || !template_ok(template)
                    || !(-1..MAX_SLOTS as i64).contains(&start)
                    || !team_ok(team)
                {
                    return None;
                }
                let s = &mut *slot;
                (s.color, s.template, s.start, s.team) =
                    (color as i32, template as i32, start as i32, team as i32);
            }
            Some('O') => slot.set_state(SlotState::Open, "", 0),
            Some('X') => slot.set_state(SlotState::Closed, "", 0),
            _ => return None,
        }
    }
    Some(slots)
}

/// LANAPIInterface::ReturnType.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ret {
    Ok,
    Timeout,
    GameFull,
    DuplicateName,
    CrcMismatch,
    SerialDupe,
    GameStarted,
    GameExists,
    GameGone,
    Busy,
    Unknown,
}
impl Ret {
    /// getErrorStringFromReturnType.
    pub fn label(self) -> &'static str {
        match self {
            Ret::Ok => "LAN:OK",
            Ret::Timeout => "LAN:ErrorTimeout",
            Ret::GameFull => "LAN:ErrorGameFull",
            Ret::DuplicateName => "LAN:ErrorDuplicateName",
            Ret::CrcMismatch => "LAN:ErrorCRCMismatch",
            Ret::GameStarted => "LAN:ErrorGameStarted",
            Ret::GameExists => "LAN:ErrorGameExists",
            Ret::GameGone => "LAN:ErrorGameGone",
            Ret::Busy => "LAN:ErrorBusy",
            Ret::SerialDupe => "WOL:ChatErrorSerialDup",
            Ret::Unknown => "LAN:ErrorUnknown",
        }
    }
}

/// LANAPIInterface::ChatType.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChatType {
    Normal,
    Emote,
    System,
}

/// One LANMessage's payload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Body {
    RequestLocations,
    GameAnnounce {
        game: String,
        in_progress: bool,
        options: String,
        direct_connect: bool,
    },
    LobbyAnnounce,
    RequestJoin {
        game_ip: u32,
    },
    JoinAccept {
        game: String,
        game_ip: u32,
        player_ip: u32,
        slot: usize,
    },
    JoinDeny {
        game: String,
        game_ip: u32,
        player_ip: u32,
        reason: Ret,
    },
    RequestGameLeave {
        game: String,
    },
    RequestLobbyLeave,
    SetAccept {
        game: String,
        accepted: bool,
    },
    MapAvailability {
        game: String,
        map: String,
        has_map: bool,
    },
    Chat {
        game: String,
        kind: ChatType,
        message: String,
    },
    GameStart,
    GameStartTimer {
        seconds: i32,
    },
    GameOptions {
        options: String,
    },
    Inactive,
    RequestGameInfo {
        ip: u32,
        player: String,
    },
}

/// LANMessage: the sender's name, login and machine names and the payload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub name: String,
    #[serde(default)]
    pub login: String,
    #[serde(default)]
    pub host: String,
    pub body: Body,
}
impl Message {
    pub fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("LAN messages serialize")
    }
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }
}

/// A system chat line: a generals.csf label and its `%ls`/`%d` arguments.
#[derive(Debug, Clone, PartialEq)]
pub enum Text {
    Label(&'static str, Vec<String>),
    Plain(String),
}

/// What the menus react to (the LANAPICallbacks that drive windows).
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// OnGameList: the lobby's game list changed.
    GameList,
    /// OnPlayerList / OnNameChange: the lobby's player list changed.
    PlayerList,
    /// OnGameCreate(RET_OK) / OnGameJoin(RET_OK): push LanGameOptionsMenu.
    EnterGame,
    /// OnGameCreate's failures go to the lobby chat; OnGameJoin's to a message box
    /// (LAN:JoinFailed).
    CreateFailed(Ret),
    JoinFailed(Ret),
    /// OnHostLeave, or OnPlayerLeave of the local player: pop back to the lobby.
    LeaveGame,
    /// lanUpdateSlotList.
    SlotList,
    /// updateGameOptions.
    GameOptions,
    /// OnChat.
    Chat {
        name: String,
        ip: u32,
        text: Text,
        kind: ChatType,
    },
    /// OnGameStart: TheNetwork starts with the game's slots.
    GameStart,
    /// LANEnableStartButton(false) after the host's StartPressed.
    StartButtonDisabled,
}

/// LANPlayer.
#[derive(Debug, Clone, PartialEq)]
pub struct LanPlayer {
    pub name: String,
    pub ip: u32,
    pub last_heard: u64,
}

/// LANAPI's pending action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pending {
    None,
    Join,
    JoinDirectConnect,
    Leave,
}

/// LANPreferences the protocol reads (the host's last map and options, the
/// player's faction and color).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Preferences {
    pub template: i32,
    pub color: i32,
    pub map: String,
    pub starting_cash: u32,
    pub superweapon_restricted: bool,
}

/// One client's LANAPI.
pub struct Lan {
    pub name: String,
    pub local_ip: u32,
    /// m_lobbyPlayers and m_games, kept sorted by name as `addPlayer`/`addGame` do.
    pub players: Vec<LanPlayer>,
    pub games: Vec<GameInfo>,
    /// m_currentGame: an index into `games`.
    current: Option<usize>,
    pub in_lobby: bool,
    pending: Pending,
    expiration: u64,
    direct_connect_ip: u32,
    last_resend: u64,
    last_update: u64,
    game_start_time: u64,
    game_start_seconds: i32,
    active: bool,
    now: u64,
    /// The datagrams to send: to an address, or broadcast (`None`).
    pub outbox: Vec<(Option<u32>, Message)>,
    pub events: Vec<Event>,
    pub limits: Limits,
    /// The local map cache: each map's VFS path (lower case) and player count.
    pub maps: std::collections::BTreeMap<String, usize>,
    /// Each cached map's contents mask (`GameInfo::setMap`'s `m_mapMask`: 1 the map,
    /// 2 its TGA preview, 4 map.ini, 8 map.str, 16 solo.ini, 32 assetusage.txt,
    /// 64 readme.txt).
    pub map_masks: std::collections::BTreeMap<String, i32>,
    pub prefs: Preferences,
    /// MultiplayerSettings' StartCountdownTimer (seconds).
    pub countdown: i32,
    /// GlobalData's m_netMinPlayers.
    pub min_players: usize,
    /// GlobalData's default starting cash.
    pub default_cash: u32,
    /// LANAPI's m_userName and m_hostName (GetUserName, GetComputerName).
    pub login: String,
    pub host: String,
    /// Each sender's login and machine names, from its last message.
    pub users: std::collections::HashMap<u32, (String, String)>,
}

impl Lan {
    pub fn new(name: &str, local_ip: u32, limits: Limits) -> Self {
        // "unknown" when GetUserName or GetComputerName fails.
        let env = |keys: &[&str]| {
            keys.iter()
                .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
                .unwrap_or_else(|| "unknown".into())
        };
        let host = std::fs::read_to_string("/proc/sys/kernel/hostname")
            .map(|h| h.trim().to_owned())
            .ok()
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| env(&["COMPUTERNAME", "HOSTNAME"]));
        Self {
            login: env(&["USER", "USERNAME", "LOGNAME"]),
            host,
            users: Default::default(),
            name: name.trim().to_owned(),
            local_ip,
            players: vec![],
            games: vec![],
            current: None,
            in_lobby: true,
            pending: Pending::None,
            expiration: 0,
            direct_connect_ip: 0,
            last_resend: 0,
            last_update: 0,
            game_start_time: 0,
            game_start_seconds: 0,
            active: true,
            now: 0,
            outbox: vec![],
            events: vec![],
            limits,
            maps: Default::default(),
            map_masks: Default::default(),
            prefs: Preferences {
                template: RANDOM,
                color: -1,
                ..Default::default()
            },
            countdown: 5,
            min_players: 1,
            default_cash: 10_000,
        }
    }
    /// LANAPI::reset, as LanLobbyMenuInit does on (re)entering the lobby: no players,
    /// games, pending action or countdown; then RequestSetName and RequestLocations.
    pub fn reset(&mut self) {
        self.players.clear();
        self.games.clear();
        self.current = None;
        self.in_lobby = true;
        self.pending = Pending::None;
        (self.expiration, self.direct_connect_ip) = (0, 0);
        self.reset_game_start_timer();
        let name = self.name.clone();
        self.request_set_name(&name);
        self.request_locations();
    }
    /// GetMyGame.
    pub fn game(&self) -> Option<&GameInfo> {
        self.current.map(|i| &self.games[i])
    }
    pub fn game_mut(&mut self) -> Option<&mut GameInfo> {
        self.current.map(|i| &mut self.games[i])
    }
    /// AmIHost.
    pub fn am_i_host(&self) -> bool {
        self.game().is_some_and(|g| g.ip(0) == self.local_ip)
    }
    fn message(&self, body: Body) -> Message {
        Message {
            name: self.name.chars().take(PLAYER_NAME_LENGTH).collect(),
            // fillInLANMessage cuts both names to their lengths.
            login: self.login.chars().take(LOGIN_LENGTH).collect(),
            host: self.host.chars().take(HOST_LENGTH).collect(),
            body,
        }
    }
    /// The login and machine names a player's messages carry (LANPlayer's
    /// getLogin and getHost), the local player's own for the local address.
    pub fn user(&self, ip: u32) -> Option<(&str, &str)> {
        if ip == self.local_ip {
            return Some((&self.login, &self.host));
        }
        self.users.get(&ip).map(|(l, h)| (l.as_str(), h.as_str()))
    }
    /// sendMessage: to one address, to each other human of a direct-connect game, or
    /// broadcast.
    fn send(&mut self, body: Body, ip: u32) {
        let message = self.message(body);
        if ip != 0 {
            self.outbox.push((Some(ip), message));
        } else if let Some(game) = self.game().filter(|g| g.direct_connect) {
            let local = game.local_slot();
            let targets: Vec<u32> = (0..MAX_SLOTS)
                .filter(|&i| Some(i) != local && game.slots[i].human())
                .map(|i| game.slots[i].ip)
                .collect();
            for ip in targets {
                self.outbox.push((Some(ip), message.clone()));
            }
        } else {
            self.outbox.push((None, message));
        }
    }
    fn chat(&mut self, name: &str, ip: u32, text: Text, kind: ChatType) {
        self.events.push(Event::Chat {
            name: name.to_owned(),
            ip,
            text,
            kind,
        });
    }
    fn system(&mut self, text: Text) {
        let ip = self.local_ip;
        self.chat("SYSTEM", ip, text, ChatType::System);
    }
    fn lookup_game(&self, name: &str) -> Option<usize> {
        self.games.iter().position(|g| g.name == name)
    }
    /// addGame: sorted by name, case-insensitively.
    fn add_game(&mut self, game: GameInfo) -> usize {
        let key = game.name.to_lowercase();
        let at = self
            .games
            .iter()
            .position(|g| g.name.to_lowercase() > key)
            .unwrap_or(self.games.len());
        self.games.insert(at, game);
        if let Some(c) = &mut self.current
            && *c >= at
        {
            *c += 1;
        }
        at
    }
    fn remove_game(&mut self, index: usize) {
        self.games.remove(index);
        self.current = match self.current {
            Some(c) if c == index => None,
            Some(c) if c > index => Some(c - 1),
            c => c,
        };
    }
    fn touch_player(&mut self, ip: u32, name: &str) {
        self.players.retain(|p| p.ip != ip);
        let key = name.to_lowercase();
        let at = self
            .players
            .iter()
            .position(|p| p.name.to_lowercase() > key)
            .unwrap_or(self.players.len());
        let now = self.now;
        self.players.insert(
            at,
            LanPlayer {
                name: name.to_owned(),
                ip,
                last_heard: now,
            },
        );
        self.events.push(Event::PlayerList);
    }

    // Requests ------------------------------------------------------------------

    /// RequestLocations.
    pub fn request_locations(&mut self) {
        self.send(Body::RequestLocations, 0);
    }
    /// RequestGameJoin.
    pub fn request_game_join(&mut self, game: Option<usize>, ip: u32) {
        if !matches!(self.pending, Pending::None | Pending::JoinDirectConnect) {
            self.events.push(Event::JoinFailed(Ret::Busy));
            return;
        }
        let Some(game) = game.and_then(|g| self.games.get(g)) else {
            self.events.push(Event::JoinFailed(Ret::GameGone));
            return;
        };
        let game_ip = game.ip(0);
        self.send(Body::RequestJoin { game_ip }, ip);
        self.pending = Pending::Join;
        self.expiration = self.now + ACTION_TIMEOUT_MS;
    }
    /// RequestGameJoinDirectConnect.
    pub fn request_game_join_direct_connect(&mut self, ip: u32) {
        if self.pending != Pending::None {
            self.events.push(Event::JoinFailed(Ret::Busy));
            return;
        }
        if ip == 0 {
            self.events.push(Event::JoinFailed(Ret::GameGone));
            return;
        }
        self.direct_connect_ip = ip;
        let player = self.name.clone();
        let local = self.local_ip;
        self.send(Body::RequestGameInfo { ip: local, player }, ip);
        self.pending = Pending::JoinDirectConnect;
        self.expiration = self.now + ACTION_TIMEOUT_MS;
    }
    /// RequestGameLeave.
    pub fn request_game_leave(&mut self) {
        let game = self.game().map(|g| g.name.clone()).unwrap_or_default();
        self.send(Body::RequestGameLeave { game }, 0);
        if self.game().is_some_and(|g| g.ip(0) == self.local_ip) {
            let name = self.name.clone();
            self.on_player_leave(&name);
            if let Some(c) = self.current {
                self.remove_game(c);
            }
            self.in_lobby = true;
        } else {
            self.pending = Pending::Leave;
            self.expiration = self.now + ACTION_TIMEOUT_MS;
        }
    }
    /// RequestGameAnnounce: the host's game for the lobbies.
    pub fn request_game_announce(&mut self) {
        let Some(game) = self.game().filter(|g| !g.direct_connect) else {
            return;
        };
        if game.ip(0) != self.local_ip {
            return;
        }
        let body = Body::GameAnnounce {
            game: game.name.clone(),
            in_progress: game.in_progress,
            options: game.to_options(),
            direct_connect: game.direct_connect,
        };
        self.send(body, 0);
    }
    /// RequestAccept.
    pub fn request_accept(&mut self) {
        let Some(game) = self.game().filter(|_| !self.in_lobby) else {
            return;
        };
        let game = game.name.clone();
        self.send(
            Body::SetAccept {
                game,
                accepted: true,
            },
            0,
        );
    }
    /// RequestHasMap: the local slot's map status.
    pub fn request_has_map(&mut self) {
        let Some(game) = self.game().filter(|_| !self.in_lobby) else {
            return;
        };
        let has_map = game.local_slot().is_some_and(|s| game.slots[s].has_map);
        let (name, map) = (game.name.clone(), game.map.clone());
        self.send(
            Body::MapAvailability {
                game: name,
                map: map.clone(),
                has_map,
            },
            0,
        );
        if !has_map {
            let leaf = map.rsplit('/').next().unwrap_or(&map).to_owned();
            let label = if would_map_transfer(&map) {
                "GUI:LocalPlayerNoMapWillTransfer"
            } else {
                "GUI:LocalPlayerNoMap"
            };
            self.system(Text::Label(label, vec![leaf]));
        }
    }
    /// RequestChat.
    pub fn request_chat(&mut self, message: &str, kind: ChatType) {
        let game = self.game().map(|g| g.name.clone()).unwrap_or_default();
        let message: String = message.chars().take(MAX_CHAT_LENGTH).collect();
        self.send(
            Body::Chat {
                game,
                kind,
                message: message.clone(),
            },
            0,
        );
        let (name, ip) = (self.name.clone(), self.local_ip);
        self.on_chat(&name, ip, Text::Plain(message), kind);
    }
    /// RequestGameStart (host only).
    pub fn request_game_start(&mut self) {
        if self.in_lobby || !self.am_i_host() {
            return;
        }
        self.send(Body::GameStart, 0);
        self.on_game_start();
    }
    /// ResetGameStartTimer.
    pub fn reset_game_start_timer(&mut self) {
        self.game_start_time = 0;
        self.game_start_seconds = 0;
    }
    /// RequestGameStartTimer (host only): counts down once a second.
    pub fn request_game_start_timer(&mut self, seconds: i32) {
        if self.in_lobby || !self.am_i_host() {
            return;
        }
        self.game_start_time = self.now + 1000;
        self.game_start_seconds = if seconds != 0 { seconds - 1 } else { 0 };
        self.send(Body::GameStartTimer { seconds }, 0);
        self.on_game_start_timer(seconds);
    }
    /// RequestGameOptions: then OnGameOptions for the local slot.
    pub fn request_game_options(&mut self, options: &str, ip: u32) {
        if self.current.is_none() {
            return;
        }
        let options: String = options.chars().take(MAX_OPTIONS_LENGTH).collect();
        self.send(
            Body::GameOptions {
                options: options.clone(),
            },
            ip,
        );
        let local = self.local_ip;
        if let Some(slot) = self
            .game()
            .and_then(|g| g.slots.iter().position(|s| s.ip == local))
        {
            self.on_game_options(local, slot, &options);
        }
    }
    /// GenerateGameOptionsString: the host's game, else nothing.
    pub fn game_options_string(&self) -> String {
        match self.game() {
            Some(g) if g.am_i_host() => g.to_options(),
            _ => String::new(),
        }
    }
    fn send_game_options(&mut self, ip: u32) {
        let options = self.game_options_string();
        self.request_game_options(&options, ip);
    }
    /// RequestGameCreate, then LanGameOptionsMenuInit's host setup from the
    /// preferences (map, cash, superweapons, faction and color; slots for the map).
    pub fn request_game_create(&mut self, name: &str, direct_connect: bool) {
        if (!self.in_lobby || self.current.is_some()) && !direct_connect {
            self.events.push(Event::CreateFailed(Ret::Busy));
            return;
        }
        if self.pending != Pending::None {
            self.events.push(Event::CreateFailed(Ret::Busy));
            return;
        }
        self.in_lobby = false;
        let mut game = GameInfo::new(self.local_ip, self.default_cash);
        let seed = self.now as i32;
        game.enter_game(seed);
        // The id (IP and seed) fills the whole name length.
        let mut title = format!("{:08X}{:08X}", self.local_ip, game.seed as u32);
        title.push_str(if name.is_empty() { &self.name } else { name });
        game.name = title.chars().take(GAME_NAME_LENGTH).collect();
        let mut slot = GameSlot::with_state(SlotState::Player, &self.name, self.local_ip);
        slot.port = GAME_PORT;
        game.set_slot(0, slot);
        game.direct_connect = direct_connect;
        game.last_heard = self.now;
        let index = self.add_game(game);
        self.current = Some(index);
        // OnGameCreate(RET_OK): the game options menu, and the lobby is left.
        self.events.push(Event::EnterGame);
        self.request_lobby_leave();
        self.host_menu_init();
    }
    /// LanGameOptionsMenuInit for the host.
    fn host_menu_init(&mut self) {
        let prefs = self.prefs.clone();
        let players = self.maps.get(&prefs.map.to_lowercase()).copied();
        let mask = self.map_mask(&prefs.map);
        let game = self.game_mut().unwrap();
        game.slots[0].color = prefs.color;
        game.slots[0].template = prefs.template;
        game.slots[0].nat = NAT_SIMPLE;
        game.map = prefs.map.clone();
        game.map_mask = mask;
        if prefs.starting_cash != 0 {
            game.starting_cash = prefs.starting_cash;
        }
        game.superweapon_restriction = u16::from(prefs.superweapon_restricted);
        if let Some(players) = players {
            game.slots[0].has_map = true;
            game.adjust_slots_for_map(players);
        }
        self.events.push(Event::SlotList);
        self.events.push(Event::GameOptions);
        self.send_game_options(0);
        self.request_game_announce();
    }
    /// RequestSetName.
    pub fn request_set_name(&mut self, name: &str) {
        let name = name.trim().to_owned();
        if self.pending != Pending::None {
            self.events.push(Event::PlayerList);
            return;
        }
        self.last_resend = self.now;
        if self.in_lobby {
            self.name = name.clone();
            self.send(Body::LobbyAnnounce, 0);
            let ip = self.local_ip;
            self.touch_player(ip, &name);
        }
    }
    /// RequestLobbyLeave.
    pub fn request_lobby_leave(&mut self) {
        self.send(Body::RequestLobbyLeave, 0);
    }
    /// setIsActive: alt-tabbing out of a game setup tells the others.
    pub fn set_active(&mut self, active: bool) {
        if active != self.active && !active && !self.in_lobby && self.current.is_some() {
            self.send(Body::Inactive, 0);
        }
        self.active = active;
    }

    // The game options menu --------------------------------------------------

    /// handleColorSelection / handlePlayerTemplateSelection /
    /// handleStartPositionSelection / handleTeamSelection: the local player's (or,
    /// for the host, any slot's) choice; a client asks the host.
    pub fn select(&mut self, slot: usize, key: Choice, value: i32) {
        let Some(game) = self.game_mut() else {
            return;
        };
        let s = &game.slots[slot];
        let current = match key {
            Choice::Color => s.color,
            Choice::PlayerTemplate => s.template,
            Choice::StartPos => s.start,
            Choice::Team => s.team,
        };
        if value == current {
            return;
        }
        let taken = |f: fn(&GameSlot) -> i32| {
            value != -1 && (0..MAX_SLOTS).any(|i| i != slot && f(&game.slots[i]) == value)
        };
        match key {
            Choice::Color => {
                if taken(|s| s.color) {
                    return;
                }
                game.slots[slot].color = value;
            }
            Choice::PlayerTemplate => {
                let old = game.slots[slot].template;
                game.slots[slot].template = value;
                if old == OBSERVER || value == OBSERVER {
                    (game.slots[slot].color, game.slots[slot].team) = (-1, -1);
                    game.slots[slot].start = -1;
                }
                game.reset_accepted();
            }
            Choice::StartPos => {
                if value >= 0 && taken(|s| s.start) {
                    return;
                }
                game.slots[slot].start = value;
                if game.am_i_host() {
                    game.reset_accepted();
                }
            }
            Choice::Team => {
                game.slots[slot].team = value;
                game.reset_accepted();
            }
        }
        if game.am_i_host() {
            self.send_game_options(0);
            self.events.push(Event::SlotList);
        } else if game.local_slot() == Some(slot) {
            let options = format!("{}={value}", key.key());
            self.request_game_options(&options, 0);
        }
    }
    /// The host's player combo box: kick a human or change an open, closed or AI slot.
    pub fn set_slot_state(&mut self, slot: usize, state: SlotState) {
        let Some(game) = self.game_mut().filter(|g| g.am_i_host()) else {
            return;
        };
        if Some(slot) == game.local_slot() || state == SlotState::Player {
            return;
        }
        if game.slots[slot].human() {
            let name = game.slots[slot].name.clone();
            game.slots[slot].set_state(state, "", 0);
            game.reset_accepted();
            self.on_player_leave(&name);
        } else if game.slots[slot].state != state {
            let was_ai = game.slots[slot].ai();
            game.slots[slot].set_state(state, "", 0);
            if was_ai || state.ai() {
                game.reset_accepted();
            }
            self.send_game_options(0);
            self.events.push(Event::SlotList);
        }
    }
    /// handleStartingCashSelection / handleLimitSuperweaponsClick / the map select
    /// menu's OK (the host's game options).
    pub fn set_game_options(
        &mut self,
        map: Option<&str>,
        cash: Option<u32>,
        superweapons: Option<bool>,
    ) {
        let players = map.and_then(|m| self.maps.get(&m.to_lowercase()).copied());
        let mask = map.map_or(0, |m| self.map_mask(m));
        let Some(game) = self.game_mut().filter(|g| g.am_i_host()) else {
            return;
        };
        if let Some(map) = map {
            game.map = map.to_owned();
            game.map_mask = mask;
            for slot in &mut game.slots {
                slot.start = -1;
            }
            if let Some(players) = players {
                game.adjust_slots_for_map(players);
            }
        }
        if let Some(cash) = cash {
            game.starting_cash = cash;
        }
        if let Some(limit) = superweapons {
            game.superweapon_restriction = u16::from(limit);
        }
        game.reset_accepted();
        self.send_game_options(0);
        self.events.push(Event::SlotList);
        self.events.push(Event::GameOptions);
    }
    /// StartPressed: the host checks the players and counts down once everyone has
    /// accepted; a client accepts.
    pub fn start_pressed(&mut self) {
        let host = self.am_i_host();
        let min_players = self.min_players;
        let maps = self.maps.clone();
        let Some(game) = self.game_mut() else {
            return;
        };
        game.slots[0].accepted = true;
        let playing = |s: &GameSlot| s.occupied() && s.template != OBSERVER;
        let users = game.slots.iter().filter(|s| playing(s)).count();
        let humans = game
            .slots
            .iter()
            .filter(|s| playing(s) && s.human())
            .count();
        let map_players = maps.get(&game.map.to_lowercase()).copied();
        let mut teams = std::collections::BTreeSet::new();
        let mut random = 0;
        for s in game.slots.iter().filter(|s| playing(s)) {
            if s.team >= 0 {
                teams.insert(s.team);
            } else {
                random += 1;
            }
        }
        let refusal = if map_players.is_none_or(|n| n < users) {
            Some(Text::Label(
                "LAN:TooManyPlayers",
                vec![map_players.unwrap_or(0).to_string()],
            ))
        } else if min_players > 0 && humans == 0 {
            Some(Text::Label("GUI:NeedHumanPlayers", vec![]))
        } else if users < min_players {
            Some(Text::Label("LAN:NeedMorePlayers", vec![users.to_string()]))
        } else if random + teams.len() < min_players {
            Some(Text::Label("LAN:NeedMoreTeams", vec![]))
        } else {
            None
        };
        if let Some(text) = refusal {
            if host {
                self.system(text);
            }
            return;
        }
        if random + teams.len() < 2 {
            self.system(Text::Label("GUI:SandboxMode", vec![]));
        }
        // An official map cannot be sent, so each unready player without it is named
        // and nobody accepts.
        let game = self.game().unwrap();
        let mut all_have_map = true;
        if !would_map_transfer(&game.map) {
            let leaf = game.map.rsplit('/').next().unwrap_or("").to_owned();
            let missing: Vec<String> = (game.slots.iter())
                .filter(|s| s.human() && !s.accepted && !s.has_map)
                .map(|s| s.name.clone())
                .collect();
            for name in missing {
                all_have_map = false;
                self.system(Text::Label("GUI:PlayerNoMap", vec![name, leaf.clone()]));
            }
        }
        let game = self.game_mut().unwrap();
        let ready = game.slots.iter().all(|s| !s.human() || s.accepted);
        if ready {
            for slot in &mut game.slots {
                if slot.open() {
                    slot.state = SlotState::Closed;
                }
            }
            let seconds = self.countdown;
            if seconds != 0 {
                self.request_game_start_timer(seconds);
            } else {
                self.request_game_start();
            }
            self.events.push(Event::StartButtonDisabled);
        } else if all_have_map {
            self.system(Text::Label("GUI:NotifiedStartIntent", vec![]));
            self.request_accept();
        }
    }

    // Handlers --------------------------------------------------------------

    /// LANAPI::update's dispatch of one datagram (our own broadcasts are dropped).
    pub fn receive(&mut self, sender: u32, message: Message) {
        if sender == self.local_ip {
            return;
        }
        self.users
            .insert(sender, (message.login.clone(), message.host.clone()));
        match message.body.clone() {
            Body::RequestLocations => self.handle_request_locations(&message, sender),
            Body::GameAnnounce {
                game,
                in_progress,
                options,
                direct_connect,
            } => self.handle_game_announce(sender, &game, in_progress, &options, direct_connect),
            Body::LobbyAnnounce => self.touch_player(sender, &message.name),
            Body::RequestGameInfo { .. } => self.handle_request_game_info(sender),
            Body::RequestJoin { game_ip } => {
                self.handle_request_join(&message.name, sender, game_ip)
            }
            Body::JoinAccept {
                game,
                player_ip,
                slot,
                ..
            } => self.handle_join_accept(&game, player_ip, slot),
            Body::JoinDeny {
                game,
                player_ip,
                reason,
                ..
            } => {
                if player_ip == self.local_ip && self.pending == Pending::Join {
                    let _ = game;
                    self.events.push(Event::JoinFailed(reason));
                    (self.pending, self.expiration) = (Pending::None, 0);
                }
            }
            Body::RequestGameLeave { game } => {
                self.handle_request_game_leave(&message.name, sender, &game)
            }
            Body::RequestLobbyLeave => {
                if self.in_lobby
                    && let Some(i) = self.players.iter().position(|p| p.ip == sender)
                {
                    self.players.remove(i);
                    self.events.push(Event::PlayerList);
                }
            }
            Body::SetAccept { accepted, .. } => {
                if let Some(game) = self.game().filter(|g| !self.in_lobby && !g.in_progress)
                    && game.slots.iter().any(|s| s.ip == sender)
                {
                    self.on_accept(sender, accepted);
                }
            }
            Body::MapAvailability { map, has_map, .. } => {
                if let Some(game) = self.game().filter(|_| !self.in_lobby)
                    && game.map.eq_ignore_ascii_case(&map)
                    && game.slots.iter().any(|s| s.ip == sender)
                {
                    self.on_has_map(sender, has_map);
                }
            }
            Body::Chat {
                game,
                kind,
                message: text,
            } => self.handle_chat(&message.name, sender, &game, kind, text),
            Body::GameStart => {
                if self.sent_by_host_in_setup(sender) {
                    self.on_game_start();
                }
            }
            Body::GameStartTimer { seconds } => {
                if self.sent_by_host_in_setup(sender) {
                    self.on_game_start_timer(seconds);
                }
            }
            Body::GameOptions { options } => {
                if let Some(game) = self.game().filter(|g| !self.in_lobby && !g.in_progress)
                    && let Some(slot) = game.slots.iter().position(|s| s.ip == sender)
                {
                    self.on_game_options(sender, slot, &options);
                }
            }
            Body::Inactive => self.handle_inactive(&message.name, sender),
        }
    }
    fn sent_by_host_in_setup(&self, sender: u32) -> bool {
        !self.in_lobby
            && self
                .game()
                .is_some_and(|g| g.ip(0) == sender && !g.in_progress)
    }
    /// handleRequestLocations.
    fn handle_request_locations(&mut self, message: &Message, sender: u32) {
        if self.in_lobby {
            self.send(Body::LobbyAnnounce, 0);
            self.last_resend = self.now;
        } else if self.am_i_host() {
            let game = self.game().unwrap();
            let body = Body::GameAnnounce {
                game: game.name.clone(),
                in_progress: game.in_progress,
                options: game.to_options(),
                direct_connect: false,
            };
            self.send(body, 0);
        }
        self.touch_player(sender, &message.name);
    }
    /// handleGameAnnounce.
    fn handle_game_announce(
        &mut self,
        sender: u32,
        name: &str,
        in_progress: bool,
        options: &str,
        direct: bool,
    ) {
        if self.game().is_some_and(|g| g.in_progress) {
            return;
        }
        let direct_reply = sender == self.direct_connect_ip;
        if direct_reply && self.current.is_some() {
            return;
        }
        let index = match self.lookup_game(name) {
            Some(i) => i,
            None => {
                let mut game = GameInfo::new(self.local_ip, self.default_cash);
                game.name = name.to_owned();
                self.add_game(game)
            }
        };
        let limits = self.limits;
        let now = self.now;
        let game = &mut self.games[index];
        let ok = parse_lan_options(game, options, limits);
        game.in_progress = in_progress;
        game.direct_connect = direct;
        game.last_heard = now;
        if !ok {
            self.remove_game(index);
            if direct_reply {
                return;
            }
        } else if direct_reply {
            self.request_game_join(Some(index), sender);
            return;
        }
        self.events.push(Event::GameList);
    }
    /// handleRequestGameInfo: a direct connect asks the host (or in-game packet
    /// router) for the game.
    fn handle_request_game_info(&mut self, sender: u32) {
        if let Some(game) = self.game().filter(|g| g.ip(0) == self.local_ip) {
            let body = Body::GameAnnounce {
                game: game.name.clone(),
                in_progress: game.in_progress,
                options: game.to_options(),
                direct_connect: game.direct_connect,
            };
            self.send(body, sender);
        }
    }
    /// handleRequestJoin: the host seats the joiner in the first open slot.
    fn handle_request_join(&mut self, name: &str, sender: u32, game_ip: u32) {
        if game_ip != self.local_ip {
            return;
        }
        let mut reply_to = sender;
        let now = self.now;
        let maps = self.maps.clone();
        let local = self.local_ip;
        let reply = match self.current.map(|c| &mut self.games[c]) {
            Some(game) if !self.in_lobby && game.ip(0) == local => {
                let deny = |reason| Body::JoinDeny {
                    game: String::new(),
                    game_ip: local,
                    player_ip: sender,
                    reason,
                };
                if game.in_progress {
                    deny(Ret::GameStarted)
                } else if game.slots.iter().any(|s| s.human() && s.name == name) {
                    deny(Ret::DuplicateName)
                } else {
                    let players = game
                        .slots
                        .iter()
                        .filter(|s| s.occupied() && s.template != OBSERVER)
                        .count();
                    let spots = maps
                        .get(&game.map.to_lowercase())
                        .copied()
                        .unwrap_or(MAX_SLOTS);
                    let open = (players < spots)
                        .then(|| game.slots.iter().position(|s| s.open()))
                        .flatten();
                    match open {
                        Some(slot) => {
                            let mut seat = GameSlot::with_state(SlotState::Player, name, sender);
                            seat.port = GAME_PORT;
                            seat.last_heard = now;
                            game.set_slot(slot, seat);
                            reply_to = 0;
                            let body = Body::JoinAccept {
                                game: game.name.clone(),
                                game_ip: local,
                                player_ip: sender,
                                slot,
                            };
                            self.on_player_join();
                            body
                        }
                        None => Body::JoinDeny {
                            game: game.name.clone(),
                            game_ip: local,
                            player_ip: sender,
                            reason: Ret::GameFull,
                        },
                    }
                }
            }
            _ => Body::JoinDeny {
                game: String::new(),
                game_ip: local,
                player_ip: sender,
                reason: Ret::GameGone,
            },
        };
        self.send(reply, reply_to);
        self.send_game_options(0);
    }
    /// handleJoinAccept.
    fn handle_join_accept(&mut self, name: &str, player_ip: u32, slot: usize) {
        if player_ip != self.local_ip || self.pending != Pending::Join {
            return;
        }
        match self.lookup_game(name) {
            None => self.events.push(Event::JoinFailed(Ret::Unknown)),
            Some(index) => {
                self.current = Some(index);
                self.in_lobby = false;
                let limits = self.limits;
                let seed = self.now as i32;
                let game = &mut self.games[index];
                let options = game.to_options();
                game.enter_game(seed);
                game.parse_options(&options, limits);
                let mut seat = GameSlot::with_state(SlotState::Player, &self.name, self.local_ip);
                seat.port = GAME_PORT;
                game.set_slot(slot, seat);
                self.on_game_join();
            }
        }
        (self.pending, self.expiration) = (Pending::None, 0);
    }
    /// handleRequestGameLeave.
    fn handle_request_game_leave(&mut self, name: &str, sender: u32, game_name: &str) {
        if !self.in_lobby && self.game().is_some_and(|g| !g.in_progress) {
            let Some(slot) = self
                .game()
                .unwrap()
                .slots
                .iter()
                .position(|s| s.ip == sender)
            else {
                return;
            };
            if slot == 0 {
                // OnHostLeave: back to the lobby.
                self.events.push(Event::LeaveGame);
                let c = self.current.unwrap();
                self.remove_game(c);
                self.in_lobby = true;
                let (ip, me) = (self.local_ip, self.name.clone());
                self.touch_player(ip, &me);
            } else {
                let host = self.am_i_host();
                let game = self.game_mut().unwrap();
                if host {
                    game.set_slot(slot, GameSlot::with_state(SlotState::Open, "", 0));
                }
                self.on_player_leave(name);
                let game = self.game_mut().unwrap();
                game.slots[slot].state = SlotState::Open;
                game.reset_accepted();
                self.send_game_options(sender);
            }
        } else if self.in_lobby
            && let Some(i) = self.lookup_game(game_name)
        {
            self.remove_game(i);
            self.events.push(Event::GameList);
        }
    }
    /// handleChat.
    fn handle_chat(
        &mut self,
        name: &str,
        sender: u32,
        game: &str,
        kind: ChatType,
        message: String,
    ) {
        if self.in_lobby {
            if let Some(p) = self.players.iter_mut().find(|p| p.ip == sender) {
                p.last_heard = self.now;
                let name = p.name.clone();
                self.on_chat(&name, sender, Text::Plain(message), kind);
            }
        } else if self.lookup_game(game) == self.current
            && self
                .game()
                .is_some_and(|g| g.slots.iter().any(|s| s.ip == sender))
        {
            self.on_chat(name, sender, Text::Plain(message), kind);
        }
    }
    /// handleInActive: the host un-accepts a player who alt-tabbed away.
    fn handle_inactive(&mut self, name: &str, sender: u32) {
        if self.in_lobby || self.game_start_time != 0 || sender == self.local_ip {
            return;
        }
        let Some(game) = self.game_mut().filter(|g| !g.in_progress && g.am_i_host()) else {
            return;
        };
        let Some(slot) = game.slot_of(name).filter(|&s| game.slots[s].ip == sender) else {
            return;
        };
        game.slots[slot].unaccept();
        self.send_game_options(0);
        self.events.push(Event::SlotList);
    }

    // Callbacks ---------------------------------------------------------------

    fn on_chat(&mut self, name: &str, ip: u32, text: Text, kind: ChatType) {
        self.chat(name, ip, text, kind);
    }
    /// OnAccept.
    fn on_accept(&mut self, ip: u32, accepted: bool) {
        if self.am_i_host() {
            let game = self.game_mut().unwrap();
            if let Some(slot) = game.slots.iter_mut().find(|s| s.ip == ip) {
                if accepted {
                    slot.accepted = true;
                } else {
                    slot.unaccept();
                }
                self.send_game_options(0);
                self.events.push(Event::SlotList);
            }
        } else if self.game().is_some_and(|g| g.ip(0) == ip) {
            self.system(Text::Label("GUI:HostWantsToStart", vec![]));
        }
    }
    /// OnHasMap.
    fn on_has_map(&mut self, ip: u32, has_map: bool) {
        if !self.am_i_host() {
            return;
        }
        let game = self.game_mut().unwrap();
        let Some(slot) = game.slots.iter_mut().find(|s| s.ip == ip) else {
            return;
        };
        slot.set_map_availability(has_map);
        let name = slot.name.clone();
        let leaf = game.map.rsplit('/').next().unwrap_or("").to_owned();
        let label = if would_map_transfer(&game.map) {
            "GUI:PlayerNoMapWillTransfer"
        } else {
            "GUI:PlayerNoMap"
        };
        if !has_map {
            self.system(Text::Label(label, vec![name, leaf]));
        }
        self.events.push(Event::SlotList);
    }
    /// OnGameStartTimer.
    fn on_game_start_timer(&mut self, seconds: i32) {
        let label = if seconds == 1 {
            "LAN:GameStartTimerSingular"
        } else {
            "LAN:GameStartTimerPlural"
        };
        self.system(Text::Label(label, vec![seconds.to_string()]));
    }
    /// OnGameStart: the game starts (open slots close) and the host's menu hands it
    /// to the network core. When a human slot lacks the map, DoAnyMapTransfers first
    /// sends it (`map_transfer_mask`) and `finish_map_transfers` starts the game
    /// afterwards; a missing official map cannot be sent, so that player leaves.
    fn on_game_start(&mut self) {
        let Some(game) = self.game() else {
            return;
        };
        let map = game.map.to_lowercase();
        if !self.maps.contains_key(&map) && !would_map_transfer(&map) {
            self.map_transfer_failed();
            return;
        }
        if self.map_transfer_mask() == 0 {
            self.game_mut().unwrap().start_game();
        }
        self.events.push(Event::GameStart);
    }
    /// `GameInfo::setMap`'s contents mask of a cached map (0 for an unknown one).
    fn map_mask(&self, map: &str) -> i32 {
        self.map_masks
            .get(&map.to_lowercase())
            .copied()
            .unwrap_or(0)
    }
    /// DoAnyMapTransfers' mask: the human slots after the host's without the map.
    pub fn map_transfer_mask(&self) -> u32 {
        let Some(game) = self.game() else {
            return 0;
        };
        (1..MAX_SLOTS)
            .filter(|&i| game.slots[i].human() && !game.slots[i].has_map)
            .fold(0, |mask, i| mask | 1 << i)
    }
    /// The rest of OnGameStart after DoAnyMapTransfers: with the files sent and the
    /// map in the cache (`updateCache`, `findMap`) the game starts, otherwise
    /// `map_transfer_failed`.
    pub fn finish_map_transfers(&mut self, files_ok: bool) {
        let Some(game) = self.game() else {
            return;
        };
        if files_ok && self.maps.contains_key(&game.map.to_lowercase()) {
            self.game_mut().unwrap().start_game();
        } else {
            self.map_transfer_failed();
        }
    }
    /// OnGameStart after DoAnyMapTransfers when the map still is not in the cache:
    /// the local player leaves the game for the lobby with GUI:CouldNotTransferMap.
    pub fn map_transfer_failed(&mut self) {
        if self.current.is_none() {
            return;
        }
        let name = self.name.clone();
        self.on_player_leave(&name);
        if let Some(c) = self.current {
            self.remove_game(c);
        }
        self.in_lobby = true;
        self.chat(
            "",
            0,
            Text::Label("GUI:CouldNotTransferMap", vec![]),
            ChatType::System,
        );
    }
    /// OnGameOptions.
    fn on_game_options(&mut self, ip: u32, slot: usize, options: &str) {
        let host = self.am_i_host();
        let (limits, now, local) = (self.limits, self.now, self.local_ip);
        let Some(game) = self.game_mut() else {
            return;
        };
        if game.ip(slot) != ip || game.in_progress {
            return;
        }
        if slot == 0 && !host {
            game.last_heard = now;
            let old = game.to_options();
            let was_in = game.local_slot().is_some();
            let old_crc = (game.map.clone(), game.map_crc);
            if parse_lan_options(game, options, limits) {
                let now_in = game.local_slot().is_some();
                let changed = (game.map.clone(), game.map_crc) != old_crc;
                if now_in && (changed || !was_in) {
                    let has = self
                        .maps
                        .contains_key(&self.game().unwrap().map.to_lowercase());
                    let game = self.game_mut().unwrap();
                    if let Some(s) = game.local_slot() {
                        game.slots[s].has_map = has;
                    }
                    self.request_has_map();
                }
                self.events.push(Event::SlotList);
                self.events.push(Event::GameOptions);
            }
            let game = self.game_mut().unwrap();
            let booted = !(1..MAX_SLOTS).any(|p| game.ip(p) == local);
            if booted {
                parse_lan_options(game, &old, limits);
                let name = self.name.clone();
                self.on_player_leave(&name);
            }
            return;
        }
        if options.starts_with("User=") || options.starts_with("Host=") {
            return;
        }
        if !(host && ip != local) {
            return;
        }
        game.slots[slot].last_heard = now;
        if options == "HELLO" {
            return;
        }
        let (key, value) = options.split_once('=').unwrap_or((options, ""));
        let val = atoi(value) as i32;
        let s = &game.slots[slot];
        let observer = s.template == OBSERVER;
        let mut change = false;
        let mut unaccept = false;
        match key {
            "Color" if (-1..limits.colors).contains(&val) && val != s.color && !observer => {
                let taken =
                    val != -1 && (0..MAX_SLOTS).any(|i| i != slot && game.slots[i].color == val);
                if !taken {
                    game.slots[slot].color = val;
                }
                change = true;
            }
            "PlayerTemplate"
                if (OBSERVER..limits.templates).contains(&val) && val != s.template =>
            {
                game.slots[slot].template = val;
                if val == OBSERVER {
                    let s = &mut game.slots[slot];
                    (s.color, s.start, s.team) = (-1, -1, -1);
                }
                (change, unaccept) = (true, true);
            }
            "StartPos" if !observer && (-1..MAX_SLOTS as i32).contains(&val) && val != s.start => {
                let taken =
                    val != -1 && (0..MAX_SLOTS).any(|i| i != slot && game.slots[i].start == val);
                if !taken {
                    game.slots[slot].start = val;
                }
                (change, unaccept) = (true, true);
            }
            "Team" if (-1..(MAX_SLOTS / 2) as i32).contains(&val) && val != s.team && !observer => {
                game.slots[slot].team = val;
                (change, unaccept) = (true, true);
            }
            "NAT" if (NAT_SIMPLE..=NAT_MAX).contains(&val) => {
                game.slots[slot].nat = val;
                change = true;
            }
            _ => {}
        }
        if change {
            if unaccept {
                game.reset_accepted();
            }
            self.send_game_options(0);
            self.events.push(Event::SlotList);
        }
    }
    /// OnPlayerJoin.
    fn on_player_join(&mut self) {
        if self.am_i_host() {
            self.game_mut().unwrap().reset_accepted();
            self.send_game_options(0);
        }
        self.events.push(Event::SlotList);
    }
    /// OnGameJoin(RET_OK): the game options menu, and the preferences sent to the host.
    fn on_game_join(&mut self) {
        self.events.push(Event::EnterGame);
        let prefs = self.prefs.clone();
        self.request_game_options(&format!("PlayerTemplate={}", prefs.template), 0);
        self.request_game_options(&format!("Color={}", prefs.color), 0);
        self.request_game_options(&format!("NAT={NAT_SIMPLE}"), 0);
        // LanGameOptionsMenuInit for a client: the map check.
        let has = self
            .game()
            .is_some_and(|g| self.maps.contains_key(&g.map.to_lowercase()));
        let game = self.game_mut().unwrap();
        if let Some(s) = game.local_slot() {
            game.slots[s].has_map = has;
        }
        self.request_has_map();
        self.events.push(Event::SlotList);
        self.events.push(Event::GameOptions);
    }
    /// OnPlayerLeave: the local player goes back to the lobby; a host resends.
    fn on_player_leave(&mut self, name: &str) {
        if self.in_lobby || self.game().is_none_or(|g| g.in_progress) {
            return;
        }
        if self.name == name {
            self.events.push(Event::LeaveGame);
        } else if self.am_i_host() {
            self.last_resend = 0;
            self.events.push(Event::SlotList);
            self.send_game_options(0);
        }
    }

    // Update ----------------------------------------------------------------

    /// LANAPI::update's periodic work (every 200 ms): announcing, forgetting silent
    /// players and games, dropping silent game members, pending timeouts and the
    /// start countdown.
    pub fn update(&mut self, now: u64) {
        self.now = now;
        if now <= self.last_update + UPDATE_MS {
            return;
        }
        self.last_update = now;
        if now > RESEND_MS + self.last_resend {
            self.last_resend = now;
            if self.in_lobby {
                let name = self.name.clone();
                self.request_set_name(&name);
            } else if self.game().is_some_and(|g| !g.in_progress) {
                if self.am_i_host() {
                    self.send_game_options(0);
                    self.request_game_announce();
                } else {
                    self.request_game_options("HELLO", 0);
                }
            } else if self.current.is_some() {
                self.request_game_announce();
            }
        }
        let before = self.players.len();
        self.players.retain(|p| p.last_heard + RESEND_MS * 2 >= now);
        if self.players.len() != before {
            self.events.push(Event::PlayerList);
        }
        let mut gone = false;
        let mut i = 0;
        while i < self.games.len() {
            if Some(i) != self.current && self.games[i].last_heard + RESEND_MS * 2 < now {
                self.remove_game(i);
                gone = true;
            } else {
                i += 1;
            }
        }
        if gone {
            self.events.push(Event::GameList);
        }
        if let Some(game) = self.game().filter(|g| !g.in_progress).cloned() {
            if !self.am_i_host() && game.last_heard + RESEND_MS * 16 < now {
                let host = game.slots[0].name.clone();
                self.handle_request_game_leave(&host, game.ip(0), &game.name);
                self.chat(
                    "",
                    self.local_ip,
                    Text::Label("LAN:HostNotResponding", vec![]),
                    ChatType::System,
                );
            } else if self.am_i_host() {
                for p in 1..MAX_SLOTS {
                    let slot = &game.slots[p];
                    if slot.ip != 0 && slot.last_heard + RESEND_MS * 8 < now {
                        let name = slot.name.clone();
                        self.handle_request_game_leave(&name, slot.ip, &game.name);
                        self.chat(
                            "",
                            self.local_ip,
                            Text::Label("LAN:PlayerDropped", vec![name]),
                            ChatType::System,
                        );
                    }
                }
            }
        }
        if self.pending != Pending::None && now > self.expiration {
            match self.pending {
                Pending::Join | Pending::JoinDirectConnect => {
                    self.events.push(Event::JoinFailed(Ret::Timeout));
                    self.current = None;
                    self.in_lobby = true;
                }
                Pending::Leave => {
                    let name = self.name.clone();
                    self.on_player_leave(&name);
                    self.current = None;
                    self.in_lobby = true;
                }
                Pending::None => {}
            }
            self.pending = Pending::None;
        }
        if self.game_start_time != 0 && self.game_start_time <= now {
            if self.game_start_seconds != 0 {
                let seconds = self.game_start_seconds;
                self.request_game_start_timer(seconds);
            } else {
                self.reset_game_start_timer();
                self.request_game_start();
            }
        }
    }
}

/// A slot choice a player asks the host for (LanGameOptionsMenu's combo boxes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Color,
    PlayerTemplate,
    StartPos,
    Team,
}
impl Choice {
    fn key(self) -> &'static str {
        match self {
            Choice::Color => "Color",
            Choice::PlayerTemplate => "PlayerTemplate",
            Choice::StartPos => "StartPos",
            Choice::Team => "Team",
        }
    }
}

/// ParseGameOptionsString for a LANGameInfo.
fn parse_lan_options(game: &mut GameInfo, options: &str, limits: Limits) -> bool {
    game.parse_options(options, limits)
}

/// IPEnumeration's first address: the interface of the default route (a UDP connect
/// sends nothing), else loopback.
pub fn default_ip() -> std::net::Ipv4Addr {
    use std::net::{IpAddr, Ipv4Addr, UdpSocket};
    UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .and_then(|s| {
            s.connect((Ipv4Addr::new(10, 254, 254, 254), 9))?;
            s.local_addr()
        })
        .ok()
        .and_then(|a| match a.ip() {
            IpAddr::V4(v) if !v.is_unspecified() => Some(v),
            _ => None,
        })
        .unwrap_or(Ipv4Addr::LOCALHOST)
}

/// `IPEnumeration::getAddresses`: the IPv4 addresses `gethostbyname` gives the
/// machine's host name, with the default route's interface, in ascending order.
pub fn local_ips() -> Vec<std::net::Ipv4Addr> {
    use std::net::{IpAddr, ToSocketAddrs};
    let host = std::fs::read_to_string("/proc/sys/kernel/hostname")
        .ok()
        .or_else(|| std::env::var("COMPUTERNAME").ok())
        .or_else(|| std::env::var("HOSTNAME").ok())
        .map(|h| h.trim().to_owned())
        .unwrap_or_default();
    let mut ips: Vec<_> = (host.as_str(), 0)
        .to_socket_addrs()
        .into_iter()
        .flatten()
        .filter_map(|a| match a.ip() {
            IpAddr::V4(v) => Some(v),
            IpAddr::V6(_) => None,
        })
        .chain([default_ip()])
        .collect();
    ips.sort();
    ips.dedup();
    ips
}

/// The addresses a broadcast reaches. A loopback client (several on one machine,
/// each on its own 127.0.0.x) reaches the first eight loopback addresses, which have
/// no broadcast; others use INADDR_BROADCAST.
fn broadcast_targets(local: std::net::Ipv4Addr) -> Vec<std::net::Ipv4Addr> {
    if local.is_loopback() {
        (1..=8)
            .map(|i| std::net::Ipv4Addr::new(127, 0, 0, i))
            .filter(|&a| a != local)
            .collect()
    } else {
        vec![std::net::Ipv4Addr::BROADCAST]
    }
}

/// The address a client's socket binds on `port`: its own loopback address, else
/// every interface (so broadcasts arrive).
pub fn bind_address(local: std::net::Ipv4Addr, port: u16) -> std::net::SocketAddr {
    let ip = if local.is_loopback() {
        local
    } else {
        std::net::Ipv4Addr::UNSPECIFIED
    };
    (ip, port).into()
}

/// A LAN client's UDP lobby socket: broadcasts and addressed datagrams on the lobby
/// port.
pub struct Socket {
    socket: std::net::UdpSocket,
    port: u16,
    broadcast: Vec<std::net::Ipv4Addr>,
}
impl Socket {
    /// Binds the lobby port for a client at `local`.
    pub fn bind(local: std::net::Ipv4Addr, port: u16) -> std::io::Result<Self> {
        let socket = std::net::UdpSocket::bind(bind_address(local, port))?;
        socket.set_broadcast(true)?;
        socket.set_nonblocking(true)?;
        Ok(Self {
            socket,
            port,
            broadcast: broadcast_targets(local),
        })
    }
    /// Sends `lan`'s outbox and hands it every datagram already waiting. A datagram
    /// that cannot go out (an unreachable address) is dropped, as UDP would.
    pub fn exchange(&self, lan: &mut Lan) -> std::io::Result<()> {
        for (to, message) in std::mem::take(&mut lan.outbox) {
            let bytes = message.encode();
            let targets = match to {
                Some(ip) => vec![std::net::Ipv4Addr::from(ip)],
                None => self.broadcast.clone(),
            };
            for address in targets {
                let _ = self.socket.send_to(&bytes, (address, self.port));
            }
        }
        let mut buffer = vec![0; 65536];
        loop {
            match self.socket.recv_from(&mut buffer) {
                Ok((size, std::net::SocketAddr::V4(from))) => {
                    if let Some(message) = Message::decode(&buffer[..size]) {
                        lan.receive(u32::from(*from.ip()), message);
                    }
                }
                Ok(_) => {}
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock
                            | std::io::ErrorKind::TimedOut
                            | std::io::ErrorKind::ConnectionRefused
                            | std::io::ErrorKind::ConnectionReset
                    ) =>
                {
                    return Ok(());
                }
                Err(e) => return Err(e),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: Limits = Limits {
        colors: 8,
        templates: 16,
    };
    const MAP: &str = "maps/tournament desert/tournament desert.map";

    /// Local integration: IPEnumeration's list holds the default route's address,
    /// ascending without repeats.
    #[test]
    fn local_ips_ascend_and_hold_the_default_address() {
        let ips = local_ips();
        assert!(ips.contains(&default_ip()));
        assert!(ips.windows(2).all(|w| w[0] < w[1]));
    }

    fn lan(name: &str, ip: u32) -> Lan {
        let mut lan = Lan::new(name, ip, LIMITS);
        lan.maps.insert(MAP.into(), 2);
        lan.prefs.map = MAP.into();
        lan
    }
    /// Delivers every queued datagram (broadcasts to everyone else) until quiet.
    fn deliver(lans: &mut [Lan]) {
        for _ in 0..50 {
            let mut sent = false;
            for from in 0..lans.len() {
                let ip = lans[from].local_ip;
                for (to, message) in std::mem::take(&mut lans[from].outbox) {
                    sent = true;
                    for other in lans.iter_mut() {
                        if other.local_ip != ip && to.is_none_or(|t| t == other.local_ip) {
                            other.receive(ip, message.clone());
                        }
                    }
                }
            }
            if !sent {
                return;
            }
        }
        panic!("the LAN never went quiet");
    }

    /// Source-derived (GameInfoToAsciiString, ParseAsciiStringToGameInfo): the
    /// options string round-trips every slot kind and game option.
    #[test]
    fn options_string_round_trips() {
        let mut game = GameInfo::new(0x0a00_0001, 10_000);
        game.enter_game(1234);
        game.map = MAP.into();
        game.map_crc = 0xDEAD;
        game.map_size = 777;
        let mut host = GameSlot::with_state(SlotState::Player, "Alice", 0x0a00_0001);
        (host.port, host.color, host.template, host.start, host.team) = (GAME_PORT, 3, 2, 1, 0);
        game.set_slot(0, host);
        let mut ai = GameSlot::with_state(SlotState::HardAi, "", 0);
        (ai.color, ai.template) = (1, 5);
        game.set_slot(1, ai);
        game.set_slot(2, GameSlot::with_state(SlotState::Open, "", 0));
        let options = game.to_options();
        assert!(options.starts_with("US=1;M=00maps/tournament desert;MC=DEAD;MS=777;SD=1234;C=100;SR=0;SC=10000;O=N;S=HAlice,A000001,8088,TT,3,2,1,0,1:CH,1,5,-1,-1:O:X:"));
        let mut copy = GameInfo::new(0, 0);
        assert!(copy.parse_options(&options, LIMITS));
        assert_eq!(copy.to_options(), options);
        assert_eq!(copy.slots[..3], game.slots[..3]);
        assert_eq!(
            (copy.map.as_str(), copy.seed, copy.starting_cash),
            (MAP, 1234, 10_000)
        );
        // A bad color rejects the whole string.
        assert!(!copy.parse_options(&options.replace(",3,2,1,0,1:", ",9,2,1,0,1:"), LIMITS));
    }

    /// Source-derived (LANAPI handlers and callbacks): a host creates a game, a
    /// second client sees it announced, joins the open slot, asks for its faction
    /// and color, accepts, and the host's start counts down to both games starting.
    #[test]
    fn two_clients_join_agree_and_start() {
        let mut lans = [lan("Alice", 1), lan("Bob", 2)];
        lans[1].prefs.template = 3;
        lans[1].prefs.color = 4;
        // LanLobbyMenuInit asks for everyone's location.
        lans[0].update(20_000);
        lans[1].request_locations();
        deliver(&mut lans);
        assert_eq!(lans[0].players.len(), 2, "lobby announces");
        // fillInLANMessage: a message carries one character of the login and host.
        lans[1].login = "bob".into();
        lans[1].host = "box".into();
        lans[1].request_locations();
        deliver(&mut lans);
        assert_eq!(lans[0].user(2), Some(("b", "b")));
        assert_eq!(lans[1].user(2), Some(("bob", "box")));
        lans[0].request_game_create("", false);
        assert!(lans[0].am_i_host());
        let host = lans[0].game().unwrap();
        assert_eq!(host.slots[1].state, SlotState::Open);
        assert_eq!(host.slots[2].state, SlotState::Closed, "two-player map");
        deliver(&mut lans);
        assert_eq!(
            lans[1].games.len(),
            1,
            "the client lists the announced game"
        );
        lans[1].request_game_join(Some(0), 0);
        deliver(&mut lans);
        let (a, b) = (lans[0].game().unwrap(), lans[1].game().unwrap());
        assert_eq!(b.local_slot(), Some(1));
        assert_eq!(a.slots[1].name, "Bob");
        assert_eq!(
            (a.slots[1].template, a.slots[1].color),
            (3, 4),
            "the host granted the client's preferences"
        );
        assert_eq!(a.to_options(), b.to_options());
        assert!(!a.slots[1].accepted);
        // Bob accepts; Alice presses start and the five-second countdown runs.
        lans[1].start_pressed();
        deliver(&mut lans);
        assert!(lans[0].game().unwrap().slots[1].accepted);
        lans[0].start_pressed();
        deliver(&mut lans);
        for t in 1..=6 {
            for l in lans.iter_mut() {
                l.update(20_000 + t * 1001);
            }
            deliver(&mut lans);
        }
        for l in &lans {
            assert!(l.events.contains(&Event::GameStart), "{} started", l.name);
            assert!(l.game().unwrap().in_progress);
        }
        let (a, b) = (lans[0].game().unwrap(), lans[1].game().unwrap());
        assert_eq!(a.seed, b.seed);
        assert_eq!(
            a.network_players(),
            vec![Some(1), Some(2), None, None, None, None, None, None]
        );
        let fa: Vec<String> = (0..16).map(|i| format!("F{i}")).collect();
        let (sa, sb) = (a.scenario(&fa), b.scenario(&fa));
        assert_eq!(sa["skirmish"]["local"], 1);
        assert_eq!(sb["skirmish"]["local"], 2);
        assert_eq!(sa["skirmish"]["players"], sb["skirmish"]["players"]);
    }

    /// Source-derived (handleRequestJoin, OnGameOptions): a duplicate name is denied,
    /// a taken color is refused, and the host kicking a player sends it back to the
    /// lobby.
    #[test]
    fn host_refuses_duplicates_and_kicks() {
        let mut lans = [lan("Alice", 1), lan("Alice", 2), lan("Carol", 3)];
        lans[0].maps.insert(MAP.into(), 3);
        lans[0].request_game_create("", false);
        deliver(&mut lans);
        lans[1].request_game_join(Some(0), 0);
        deliver(&mut lans);
        assert!(
            lans[1]
                .events
                .contains(&Event::JoinFailed(Ret::DuplicateName))
        );
        lans[2].request_game_join(Some(0), 0);
        deliver(&mut lans);
        assert_eq!(lans[2].game().unwrap().local_slot(), Some(1));
        lans[0].select(0, Choice::Color, 2);
        deliver(&mut lans);
        lans[2].select(1, Choice::Color, 2);
        deliver(&mut lans);
        assert_eq!(
            lans[0].game().unwrap().slots[1].color,
            -1,
            "the host's color is taken"
        );
        lans[0].set_slot_state(1, SlotState::Closed);
        deliver(&mut lans);
        assert!(lans[2].events.contains(&Event::LeaveGame));
    }
}
