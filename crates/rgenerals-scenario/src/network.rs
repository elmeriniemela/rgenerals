//! The lockstep network core (GameNetwork) between rgenerals peers: each peer runs the
//! same world and exchanges frame-delayed GameMessages, per-frame command counts and
//! logic CRCs. Host-side: the simulation never sees the network, only the command
//! list each frame releases (`World::queue_message`). See docs/NETWORK.md.
//!
//! Ported: Network's run-ahead and execution frames (`getExecutionFrame`,
//! `processCommand`'s frame infos, `RelayCommandsToCommandList`), FrameData's command
//! counting, NetCommandList's command order, ConnectionManager's `updateRunAhead`,
//! `processPlayerLeave` and packet-router fallback, `sendChat`/`processChat`,
//! DisconnectManager (the stall timer, keep-alives, per-player timeouts, votes,
//! disconnect frames with `sendFrameDataToPlayer`'s relay, and the packet router's
//! disconnect and NETCOMMANDTYPE_DESTROYPLAYER) and GameLogic's MSG_LOGIC_CRC check
//! (`processCommandList`). The wire format and its delivery (sequence numbers with
//! cumulative acks, resent until acknowledged) are rgenerals's own (D32).
use crate::World;
use rgenerals_sim::Event;
use rgenerals_sim::objects::{Message, MessageRecord};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// NetworkUtil's MAX_FRAMES_AHEAD, MIN_RUNAHEAD and FRAMES_TO_KEEP.
pub const MAX_FRAMES_AHEAD: u32 = 128;
pub const MIN_RUNAHEAD: u32 = 10;
pub const FRAMES_TO_KEEP: u32 = MAX_FRAMES_AHEAD / 2 + 1;
/// GameInfo's default CRC interval (release NET_CRC_INTERVAL); `setCRCInterval`
/// caps a game's interval at 100.
pub const NET_CRC_INTERVAL: u32 = 100;
/// GameData.ini's NetworkRunAheadSlack (percent of the computed run-ahead added).
pub const RUN_AHEAD_SLACK: u32 = 10;
/// GameData.ini's NetworkDisconnectTime: a frame stalled this long (ms) brings up
/// the disconnect screen.
pub const DISCONNECT_TIME: u64 = 5000;
/// GameData.ini's NetworkPlayerTimeoutTime: a player unheard this long (ms) on the
/// disconnect screen is dropped.
pub const PLAYER_TIMEOUT_TIME: u64 = 60000;
/// GameData.ini's NetworkDisconnectScreenNotifyTime (ms).
pub const DISCONNECT_SCREEN_NOTIFY_TIME: u64 = 15000;
/// GameData.ini's NetworkFPSHistoryLength, NetworkLatencyHistoryLength,
/// NetworkCushionHistoryLength and NetworkRunAheadMetricsTime (ms).
const FPS_HISTORY: usize = 30;
const LATENCY_HISTORY: usize = 200;
const CUSHION_HISTORY: usize = 10;
const RUN_AHEAD_METRICS_TIME: u64 = 5000;

/// `FrameMetrics`: the running averages of the display frame rate (sampled once a
/// second) and of the round trip of each frame's FrameInfo, and the smallest
/// packet arrival cushion of the last CUSHION_HISTORY frames that completed.
#[derive(Debug, Clone)]
struct FrameMetrics {
    fps: Vec<f32>,
    fps_index: usize,
    average_fps: f32,
    last_fps_time: u64,
    latency: Vec<f32>,
    average_latency: f32,
    /// When each frame's FrameInfo went out, by frame % MAX_FRAMES_AHEAD.
    pending: Vec<u64>,
    cushion_index: usize,
    /// None until a cushion is measured (-1, which reads as huge unsigned).
    minimum_cushion: Option<u32>,
}
impl Default for FrameMetrics {
    /// `FrameMetrics::init`.
    fn default() -> Self {
        Self {
            fps: vec![30.0; FPS_HISTORY],
            fps_index: 0,
            average_fps: 30.0,
            last_fps_time: 0,
            latency: vec![0.2; LATENCY_HISTORY],
            average_latency: 0.2,
            pending: vec![0; MAX_FRAMES_AHEAD as usize],
            cushion_index: 0,
            minimum_cushion: None,
        }
    }
}
impl FrameMetrics {
    /// `doPerFrameMetrics`, as `processFrameTick` sends `frame`'s FrameInfo.
    fn per_frame(&mut self, frame: u32, now: u64, display_fps: f32) {
        if now.saturating_sub(self.last_fps_time) >= 1000 {
            let n = FPS_HISTORY as f32;
            self.average_fps -= self.fps[self.fps_index] / n;
            self.fps[self.fps_index] = display_fps;
            self.average_fps += display_fps / n;
            self.fps_index = (self.fps_index + 1) % FPS_HISTORY;
            self.last_fps_time = now;
        }
        self.pending[(frame % MAX_FRAMES_AHEAD) as usize] = now;
    }
    /// `processLatencyResponse`: a remote acknowledged `frame`'s FrameInfo.
    fn latency_response(&mut self, frame: u32, now: u64) {
        let sent = self.pending[(frame % MAX_FRAMES_AHEAD) as usize];
        let i = frame as usize % LATENCY_HISTORY;
        let n = LATENCY_HISTORY as f32;
        self.average_latency -= self.latency[i] / n;
        self.latency[i] = now.saturating_sub(sent) as f32 / 1000.0;
        self.average_latency += self.latency[i] / n;
    }
    /// `addCushion`: the history restarts every CUSHION_HISTORY samples.
    fn add_cushion(&mut self, cushion: u32) {
        self.cushion_index = (self.cushion_index + 1) % CUSHION_HISTORY;
        if self.cushion_index == 0 {
            self.minimum_cushion = None;
        }
        if self.minimum_cushion.is_none_or(|m| cushion < m) {
            self.minimum_cushion = Some(cushion);
        }
    }
}

/// `DisconnectManager::sendKeepAlive`'s interval (ms).
const KEEP_ALIVE_MS: u64 = 500;

/// A frame-synchronized GameMessage payload (NETCOMMANDTYPE_GAMECOMMAND).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Payload {
    Message(Message),
    /// MSG_LOGIC_CRC: the sender's world checksum at the start of `frame`.
    LogicCrc {
        crc: u32,
        frame: u32,
    },
}

/// One NetCommandMsg. Synchronized commands execute on `frame`; the others act on
/// arrival.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    /// NETCOMMANDTYPE_FRAMEINFO: the sender queued `count` commands for `frame`.
    FrameInfo { frame: u32, count: u32 },
    /// NETCOMMANDTYPE_GAMECOMMAND.
    Game {
        frame: u32,
        id: u16,
        payload: Payload,
    },
    /// NETCOMMANDTYPE_PLAYERLEAVE: the sender leaves on `frame`.
    PlayerLeave { frame: u32, id: u16 },
    /// NETCOMMANDTYPE_RUNAHEADMETRICS: a client's averages, to the packet router.
    RunAheadMetrics { latency: f32, fps: u32 },
    /// NETCOMMANDTYPE_RUNAHEAD: from the packet router.
    RunAhead {
        frame: u32,
        id: u16,
        run_ahead: u32,
        frame_rate: u32,
    },
    /// NETCOMMANDTYPE_DESTROYPLAYER: the packet router self-destructs a dropped
    /// slot's player on `frame`.
    DestroyPlayer { frame: u32, id: u16, slot: usize },
    /// NETCOMMANDTYPE_CHAT to the slots in `mask`.
    Chat { text: String, mask: u32 },
    /// NETCOMMANDTYPE_DISCONNECTCHAT: the disconnect screen's chat.
    DisconnectChat { text: String },
    /// NETCOMMANDTYPE_DISCONNECTKEEPALIVE.
    DisconnectKeepAlive,
    /// NETCOMMANDTYPE_DISCONNECTPLAYER: `slot` leaves now.
    DisconnectPlayer { slot: usize, frame: u32 },
    /// NETCOMMANDTYPE_DISCONNECTVOTE: the sender votes `slot` out on `frame`.
    DisconnectVote { slot: usize, frame: u32 },
    /// NETCOMMANDTYPE_DISCONNECTFRAME: the sender is stalled on `frame`.
    DisconnectFrame { frame: u32 },
    /// NETCOMMANDTYPE_DISCONNECTSCREENOFF: the sender went on to `frame`.
    DisconnectScreenOff { frame: u32 },
    /// A frame command or count of `slot`'s relayed by the sender
    /// (`sendSingleFrameToPlayer`).
    Relay { slot: usize, command: Box<Command> },
    /// NETCOMMANDTYPE_FILEANNOUNCE: `file` (a virtual path) goes to the slots in `mask`
    /// as command `id`.
    FileAnnounce { id: u16, file: String, mask: u32 },
    /// One NETCOMMANDTYPE_WRAPPER chunk of NETCOMMANDTYPE_FILE `id`: chunk `chunk` of
    /// `chunks`, its bytes in hex.
    FileChunk {
        id: u16,
        chunk: u32,
        chunks: u32,
        data: String,
    },
    /// NETCOMMANDTYPE_FILEPROGRESS: the sender has `progress` percent of file `id`.
    FileProgress { id: u16, progress: i32 },
}
impl Command {
    /// NetCommandList's order within a sender's frame: NetCommandType, then ID.
    fn order(&self) -> Option<(u32, u8, u16)> {
        match *self {
            Command::Game { frame, id, .. } => Some((frame, 4, id)),
            Command::PlayerLeave { frame, id } => Some((frame, 5, id)),
            Command::RunAhead { frame, id, .. } => Some((frame, 7, id)),
            Command::DestroyPlayer { frame, id, .. } => Some((frame, 8, id)),
            _ => None,
        }
    }
    /// The frame a frame command or count belongs to.
    fn frame(&self) -> Option<u32> {
        match *self {
            Command::FrameInfo { frame, .. } => Some(frame),
            ref c => c.order().map(|(frame, ..)| frame),
        }
    }
}

/// What the client shows of the network (ConnectionManager's in-game messages).
#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    /// `processChat`: `from`'s chat to the slots in `mask` (the local slot's own too).
    Chat {
        from: usize,
        text: String,
        mask: u32,
    },
    /// `processDisconnectChat`.
    DisconnectChat { from: usize, text: String },
    /// `disconnectPlayer`: Network:PlayerLeftGame.
    Left { slot: usize },
    /// `processFile`: a transferred file arrived whole; the client writes it.
    File { file: String, data: Vec<u8> },
}

/// The wrapped chunk size of a file command (rgenerals's own, D32).
pub const FILE_CHUNK: usize = 4096;
/// A datagram carries unacknowledged commands up to about this many encoded bytes.
const PACKET_BUDGET: usize = 24 * 1024;

/// ConnectionManager's file transfer tables (`s_fileCommandMap`,
/// `s_fileRecipientMaskMap`, `s_fileProgressMap`) and NetCommandWrapperList's
/// partial files.
#[derive(Debug, Clone, Default)]
struct Files {
    paths: BTreeMap<u16, String>,
    /// Each slot's percent of each file.
    progress: Vec<BTreeMap<u16, i32>>,
    /// The chunks of each file being received.
    partial: BTreeMap<u16, (u32, BTreeMap<u32, Vec<u8>>)>,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn unhex(text: &str) -> Option<Vec<u8>> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

/// DisconnectManager's state; slots are absolute, not the menu's translated rows.
#[derive(Debug, Clone, Default)]
struct Disconnect {
    last_frame: u32,
    last_frame_time: Option<u64>,
    screen_on: bool,
    /// `m_timeOfDisconnectScreenOn`; 0 when not counting.
    screen_on_time: u64,
    last_keep_alive: Option<u64>,
    /// `m_playerTimeouts`: when each slot was last heard.
    timeouts: Vec<u64>,
    /// `m_playerVotes[slot][from]`: the frame of a standing vote.
    votes: Vec<Vec<Option<u32>>>,
    frames: Vec<u32>,
    frames_received: Vec<bool>,
    notified: bool,
}

/// One datagram from `from`: the commands it has not seen acknowledged, and the next
/// sequence number it expects from the receiver.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Packet {
    pub from: usize,
    pub ack: u32,
    pub commands: Vec<(u32, Command)>,
}
impl Packet {
    pub fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("packets serialize")
    }
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        serde_json::from_slice(bytes).ok()
    }
}

/// A CRC mismatch (`Network::setSawCRCMismatch`): the frame whose command list held
/// the disagreeing CRCs, the frame they were taken at, and each player's CRC.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Desync {
    pub frame: u32,
    pub crc_frame: u32,
    pub crcs: Vec<(u32, u32)>,
}

/// NetLocalStatus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    InGame,
    Leaving,
    Left,
}

/// One sender's FrameDataManager: commands by execution frame, and the command
/// counts its frame infos announced.
#[derive(Debug, Default, Clone)]
struct FrameData {
    commands: BTreeMap<(u32, u8, u16), Command>,
    counts: BTreeMap<u32, u32>,
}
impl FrameData {
    fn count(&self, frame: u32) -> u32 {
        self.commands
            .range((frame, 0, 0)..=(frame, u8::MAX, u16::MAX))
            .count() as u32
    }
}

/// Reliable delivery to one remote slot.
#[derive(Debug, Default, Clone)]
struct Link {
    unacked: VecDeque<(u32, Command)>,
    next_seq: u32,
    /// The next sequence number expected from the remote.
    received: u32,
    early: BTreeMap<u32, Command>,
    ack_sent: Option<u32>,
}

/// One rgenerals client in a lockstep game.
#[derive(Debug, Clone)]
pub struct Peer {
    local: usize,
    /// Each slot's player ID; `None` for an empty slot.
    players: Vec<Option<u32>>,
    connected: Vec<bool>,
    data: Vec<FrameData>,
    links: Vec<Link>,
    run_ahead: u32,
    frame_rate: u32,
    fps_limit: u32,
    last_execution_frame: u32,
    last_frame_completed: u32,
    next_id: u16,
    crc_interval: u32,
    desync: Option<Desync>,
    status: Status,
    /// The packet router's per-slot averages (`m_latencyAverages`, `m_fpsAverages`).
    metrics: Vec<Option<(f32, u32)>>,
    frame_metrics: FrameMetrics,
    /// The host's display frame rate (`TheDisplay->getAverageFPS`).
    display_fps: f32,
    /// When `updateRunAhead` last sent metrics (`lasttimesent`).
    metrics_sent: Option<u64>,
    /// `m_packetRouterFallback`: the slots in router order.
    router_fallback: Vec<usize>,
    /// The logic frame being waited on (TheGameLogic->getFrame()).
    logic_frame: u32,
    /// Each executed frame's commands by sender, kept FRAMES_TO_KEEP frames for
    /// relaying.
    history: BTreeMap<u32, Vec<Vec<Command>>>,
    notices: Vec<Notice>,
    disconnect: Disconnect,
    /// The host clock (ms) of the last update.
    now: u64,
    files: Files,
}

impl Peer {
    /// `Network::init` and `parseUserList` for the local slot of a game whose slots
    /// hold `players` (`None` for an empty slot). Frames up to the first run-ahead
    /// hold no commands (`zeroFrames`).
    pub fn new(local: usize, players: Vec<Option<u32>>, crc_interval: u32, fps_limit: u32) -> Self {
        let run_ahead = 30.clamp(MIN_RUNAHEAD, MAX_FRAMES_AHEAD / 2);
        let slots = players.len();
        let connected: Vec<bool> = players.iter().map(Option::is_some).collect();
        let mut data = vec![FrameData::default(); slots];
        for (slot, d) in data.iter_mut().enumerate() {
            if slot != local {
                d.counts.extend((0..run_ahead).map(|f| (f, 0)));
            }
        }
        Self {
            local,
            router_fallback: (0..slots).filter(|&s| connected[s]).collect(),
            players,
            connected,
            data,
            links: vec![Link::default(); slots],
            run_ahead,
            frame_rate: 30,
            fps_limit: if fps_limit == 0 { 30 } else { fps_limit },
            last_execution_frame: run_ahead - 1,
            last_frame_completed: run_ahead - 1,
            next_id: 0,
            crc_interval: crc_interval.clamp(1, 100),
            desync: None,
            status: Status::InGame,
            metrics: vec![None; slots],
            frame_metrics: FrameMetrics::default(),
            display_fps: 30.0,
            metrics_sent: None,
            logic_frame: 0,
            history: BTreeMap::new(),
            notices: vec![],
            disconnect: Disconnect {
                timeouts: vec![0; slots],
                votes: vec![vec![None; slots]; slots],
                frames: vec![0; slots],
                frames_received: vec![false; slots],
                ..Disconnect::default()
            },
            now: 0,
            files: Files {
                progress: vec![BTreeMap::new(); slots],
                ..Files::default()
            },
        }
    }
    pub fn local(&self) -> usize {
        self.local
    }
    pub fn run_ahead(&self) -> u32 {
        self.run_ahead
    }
    /// The logic frame rate the packet router last set (host pacing).
    pub fn frame_rate(&self) -> u32 {
        self.frame_rate
    }
    /// `Network::timeForNewFrame`'s self-slug: the host stretches each frame by a
    /// tenth while the smallest packet arrival cushion is under NetworkRunAheadSlack
    /// percent of the run-ahead.
    pub fn slugged(&self) -> bool {
        let slack = self.run_ahead as f32 * RUN_AHEAD_SLACK as f32 / 100.0;
        (self.frame_metrics.minimum_cushion).is_some_and(|c| (c as f32) < slack)
    }
    /// The host's display frame rate for the run-ahead metrics
    /// (`W3DDisplay::getAverageFPS`).
    pub fn set_display_fps(&mut self, fps: f32) {
        self.display_fps = fps;
    }
    /// The host clock (ms) for the datagrams the next exchange takes.
    pub fn set_clock(&mut self, now_ms: u64) {
        self.now = now_ms;
    }
    pub fn status(&self) -> Status {
        self.status
    }
    pub fn desync(&self) -> Option<&Desync> {
        self.desync.as_ref()
    }
    pub fn connected(&self, slot: usize) -> bool {
        self.connected.get(slot).copied().unwrap_or(false)
    }
    /// Every command sent so far has been acknowledged (a host may stop exchanging).
    pub fn settled(&self) -> bool {
        self.links.iter().all(|l| l.unacked.is_empty())
    }
    /// The packet router: the first remaining slot of the fallback plan.
    pub fn packet_router(&self) -> Option<usize> {
        self.router_fallback.first().copied()
    }
    fn generate_id(&mut self) -> u16 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        id
    }
    /// `Network::getExecutionFrame`: never earlier than a frame already promised.
    fn execution_frame(&mut self, tick: u32) -> u32 {
        let frame = tick + self.run_ahead;
        if frame > self.last_execution_frame {
            self.last_execution_frame = frame;
        }
        self.last_execution_frame
    }
    /// `sendLocalCommand`: into the local frame data when the mask includes the
    /// local slot, and to every connected remote slot in the mask.
    fn send_command(&mut self, command: Command, mask: u32) {
        if mask & (1 << self.local) != 0
            && let Some(key) = command.order()
        {
            self.data[self.local].commands.insert(key, command.clone());
        }
        for slot in 0..self.players.len() {
            if slot != self.local && self.connected[slot] && mask & (1 << slot) != 0 {
                let link = &mut self.links[slot];
                link.unacked.push_back((link.next_seq, command.clone()));
                link.next_seq += 1;
            }
        }
    }
    /// `sendLocalGameMessage`: a local GameMessage issued during logic frame `tick`
    /// executes `run_ahead` frames later on every peer.
    pub fn send(&mut self, tick: u32, message: Message) {
        self.send_payload(tick, Payload::Message(message));
    }
    fn send_payload(&mut self, tick: u32, payload: Payload) {
        if self.status != Status::InGame {
            return;
        }
        let id = self.generate_id();
        let frame = self.execution_frame(tick);
        self.send_command(Command::Game { frame, id, payload }, u32::MAX);
    }
    /// `Network::processCommand` on a new logic frame: announce the local command
    /// count of every frame before the next execution frame.
    pub fn frame_tick(&mut self, tick: u32) {
        if self.status != Status::InGame {
            return;
        }
        let execution = self.execution_frame(tick);
        for frame in self.last_frame_completed + 1..execution {
            self.process_frame_tick(frame);
            self.last_frame_completed = frame;
        }
    }
    /// `ConnectionManager::processFrameTick`.
    fn process_frame_tick(&mut self, frame: u32) {
        let count = self.data[self.local].count(frame);
        (self.frame_metrics).per_frame(frame, self.now, self.display_fps);
        self.generate_id();
        self.send_command(Command::FrameInfo { frame, count }, !(1 << self.local));
    }
    /// `handleLocalPlayerLeaving` through `processCommand`'s MSG_CLEAR_GAME_DATA: the
    /// local player leaves on the frame after the next execution frame, announcing
    /// both frames' counts.
    pub fn leave(&mut self, tick: u32) {
        if self.status != Status::InGame {
            return;
        }
        self.frame_tick(tick);
        let execution = self.execution_frame(tick);
        let id = self.generate_id();
        self.send_command(
            Command::PlayerLeave {
                frame: execution + 1,
                id,
            },
            u32::MAX,
        );
        for frame in self.last_frame_completed + 1..=execution + 1 {
            self.process_frame_tick(frame);
        }
        self.last_frame_completed = execution + 1;
        self.status = Status::Leaving;
    }
    /// `ConnectionManager::updateRunAhead`, every NetworkRunAheadMetricsTime with the
    /// host's average latency (seconds) and frame rate. The packet router computes a
    /// new run-ahead from the largest latencies and the slowest frame rate (which
    /// runs 10% faster); a client sends its averages to the router.
    pub fn update_run_ahead(&mut self, tick: u32, latency: f32, fps: u32) {
        if self.status != Status::InGame {
            return;
        }
        let Some(router) = self.packet_router() else {
            return;
        };
        if router != self.local {
            self.generate_id();
            let command = Command::RunAheadMetrics { latency, fps };
            self.send_command(command, 1 << router);
            return;
        }
        self.metrics[self.local] = Some((latency, fps));
        let mut min: Option<(u32, usize)> = None;
        let (mut lat1, mut lat2) = (0.0f32, 0.0f32);
        for slot in 0..self.players.len() {
            let Some((latency, fps)) = self.metrics[slot].filter(|_| self.connected[slot]) else {
                continue;
            };
            if min.is_none_or(|(m, _)| fps < m) {
                min = Some((fps, slot));
            }
            if latency != 0.0 {
                if latency > lat1 {
                    lat2 = lat1;
                    lat1 = latency;
                } else if latency > lat2 {
                    lat2 = latency;
                }
            }
        }
        let Some((mut min_fps, slowest)) = min else {
            return;
        };
        if min_fps >= self.frame_rate * 9 / 10 && min_fps < self.frame_rate {
            min_fps = self.frame_rate;
        }
        min_fps = min_fps.max(5).min(self.fps_limit);
        let mut run_ahead = ((lat1 + lat2) / 2.0 * min_fps as f32) as u32;
        run_ahead += run_ahead * RUN_AHEAD_SLACK / 100;
        let run_ahead = run_ahead.clamp(MIN_RUNAHEAD, MAX_FRAMES_AHEAD / 2);
        let old = tick + self.run_ahead;
        let next = self.execution_frame(tick);
        let frame = next.max(old);
        let id = self.generate_id();
        let command = |frame_rate| Command::RunAhead {
            frame,
            id,
            run_ahead,
            frame_rate,
        };
        self.send_command(command(min_fps), !(1 << slowest));
        let faster = (min_fps * 11 / 10).max(min_fps + 1).min(30);
        self.send_command(command(faster), 1 << slowest);
    }
    /// Takes one datagram: acknowledged commands stop resending; new ones apply in
    /// sequence order.
    pub fn receive(&mut self, packet: Packet) {
        let from = packet.from;
        if from >= self.players.len() || from == self.local {
            return;
        }
        let link = &mut self.links[from];
        while link
            .unacked
            .front()
            .is_some_and(|(seq, _)| *seq < packet.ack)
        {
            // processAckStage1: an acknowledged FrameInfo is a latency sample.
            if let Some((_, Command::FrameInfo { frame, .. })) = link.unacked.pop_front() {
                self.frame_metrics.latency_response(frame, self.now);
            }
        }
        for (seq, command) in packet.commands {
            if seq >= link.received {
                link.early.insert(seq, command);
            }
        }
        let mut ready = vec![];
        while let Some(command) = link.early.remove(&link.received) {
            ready.push(command);
            link.received += 1;
        }
        for command in ready {
            self.process(from, command);
        }
    }
    /// `ConnectionManager::processNetCommand` for a remote sender's command.
    fn process(&mut self, from: usize, command: Command) {
        if !self.connected[from] {
            return;
        }
        // sendRemoteCommand: a synchronized command that completes its frame
        // measures the packet arrival cushion.
        let synchronized = match &command {
            Command::FrameInfo { frame, .. } => Some(*frame),
            c => c.order().map(|(frame, ..)| frame),
        };
        self.process_command(from, command);
        if let Some(frame) = synchronized
            && self.ready(frame)
        {
            let cushion = frame.wrapping_sub(self.logic_frame);
            self.frame_metrics.add_cushion(cushion);
        }
    }
    fn process_command(&mut self, from: usize, command: Command) {
        match command {
            Command::FrameInfo { frame, count } => {
                self.data[from].counts.insert(frame, count);
            }
            Command::RunAheadMetrics { latency, fps } => {
                self.metrics[from] = Some((latency, fps));
            }
            Command::Chat { text, mask } => self.notices.push(Notice::Chat { from, text, mask }),
            Command::DisconnectChat { text } => {
                self.notices.push(Notice::DisconnectChat { from, text })
            }
            Command::DisconnectKeepAlive => self.disconnect.timeouts[from] = self.now,
            Command::DisconnectPlayer { slot, .. } => self.disconnect_player(slot),
            Command::DisconnectVote { slot, frame } => {
                if self.in_game(from) && slot < self.players.len() {
                    self.disconnect.votes[slot][from] = Some(frame);
                }
            }
            Command::DisconnectFrame { frame } => self.process_disconnect_frame(from, frame),
            Command::FileAnnounce { id, file, mask } => self.process_file_announce(id, file, mask),
            Command::FileChunk {
                id,
                chunk,
                chunks,
                data,
            } => self.process_file_chunk(id, chunk, chunks, &data),
            Command::FileProgress { id, progress } => {
                self.process_file_progress(from, id, progress)
            }
            Command::DisconnectScreenOff { frame } => self.process_screen_off(from, frame),
            Command::Relay { slot, command } => {
                // Only frame commands and counts of frames still to run.
                if slot < self.players.len()
                    && slot != self.local
                    && !matches!(*command, Command::Relay { .. })
                    && command.frame().is_some_and(|f| f >= self.logic_frame)
                {
                    self.process(slot, *command);
                }
            }
            command => {
                let key = command.order().expect("synchronized");
                self.data[from].commands.insert(key, command);
            }
        }
    }
    /// The datagrams to send now: each connected remote's unacknowledged commands,
    /// or a bare acknowledgement when only that changed.
    pub fn outgoing(&mut self) -> Vec<(usize, Packet)> {
        let mut out = vec![];
        for slot in 0..self.players.len() {
            if slot == self.local || !self.connected[slot] {
                continue;
            }
            let link = &mut self.links[slot];
            if link.unacked.is_empty() && link.ack_sent == Some(link.received) {
                continue;
            }
            link.ack_sent = Some(link.received);
            // A large file's chunks go a datagram's worth at a time.
            let mut budget = 0;
            let commands = (link.unacked.iter())
                .take_while(|(_, c)| {
                    let fits = budget < PACKET_BUDGET;
                    budget += match c {
                        Command::FileChunk { data, .. } => data.len() + 64,
                        _ => 256,
                    };
                    fits
                })
                .cloned()
                .collect();
            let packet = Packet {
                from: self.local,
                ack: link.received,
                commands,
            };
            out.push((slot, packet));
        }
        out
    }
    /// Whether every connected sender's commands for `frame` have arrived
    /// (`ConnectionManager::allCommandsReady`; the local sender always has).
    pub fn ready(&self, frame: u32) -> bool {
        if self.status == Status::Left {
            return true;
        }
        (0..self.players.len()).all(|slot| {
            slot == self.local
                || !self.connected[slot]
                || self.data[slot].counts.get(&frame) == Some(&self.data[slot].count(frame))
        })
    }
    /// `RelayCommandsToCommandList` and `GameLogic::processCommandList` for a ready
    /// `frame`: each sender's commands in slot order (type, then ID), run-ahead and
    /// leave commands applied, and the GameMessages returned for the command list.
    /// The CRCs are compared when the local player's own is among them.
    pub fn take_frame(&mut self, frame: u32) -> Vec<MessageRecord> {
        let mut messages = vec![];
        let mut crcs: BTreeMap<u32, u32> = BTreeMap::new();
        let mut crc_frame = None;
        let mut validate = false;
        for slot in 0..self.players.len() {
            let range = (frame, 0, 0)..=(frame, u8::MAX, u16::MAX);
            let keys: Vec<_> = self.data[slot]
                .commands
                .range(range)
                .map(|(k, _)| *k)
                .collect();
            let commands: Vec<Command> = keys
                .iter()
                .filter_map(|k| self.data[slot].commands.remove(k))
                .collect();
            self.data[slot].counts.remove(&frame);
            if !self.connected[slot] {
                continue;
            }
            self.history
                .entry(frame)
                .or_insert_with(|| vec![vec![]; self.players.len()])[slot] = commands.clone();
            let Some(player) = self.players[slot] else {
                continue;
            };
            for command in commands {
                match command {
                    Command::Game {
                        payload: Payload::Message(message),
                        ..
                    } => messages.push(MessageRecord {
                        tick: frame,
                        player,
                        message,
                    }),
                    Command::Game {
                        payload: Payload::LogicCrc { crc, frame: at },
                        ..
                    } => {
                        validate |= slot == self.local;
                        crcs.insert(player, crc);
                        crc_frame = Some(at);
                    }
                    Command::PlayerLeave { .. } => self.player_leave(slot),
                    Command::RunAhead {
                        run_ahead,
                        frame_rate,
                        ..
                    } => {
                        self.run_ahead = run_ahead;
                        self.frame_rate = frame_rate;
                    }
                    Command::DestroyPlayer { slot: target, .. } => {
                        // processDestroyPlayerCommand: MSG_SELF_DESTRUCT(FALSE) as the
                        // dropped slot's player.
                        if let Some(Some(player)) = self.players.get(target) {
                            messages.push(MessageRecord {
                                tick: frame,
                                player: *player,
                                message: Message::SelfDestruct { transfer: false },
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
        self.logic_frame = frame + 1;
        let keep = self.logic_frame.saturating_sub(FRAMES_TO_KEEP);
        self.history = self.history.split_off(&keep);
        if validate && self.desync.is_none() {
            let players = (0..self.players.len())
                .filter(|&s| self.connected(s))
                .count();
            let mut values = crcs.values();
            let first = values.next();
            if crcs.len() < players || values.any(|v| Some(v) != first) {
                self.desync = Some(Desync {
                    frame,
                    crc_frame: crc_frame.unwrap_or(frame),
                    crcs: crcs.into_iter().collect(),
                });
            }
        }
        messages
    }
    /// `processPlayerLeave` and `disconnectPlayer`: the slot stops counting, and a
    /// leaving packet router hands over to the next slot of the fallback plan.
    fn player_leave(&mut self, slot: usize) {
        if slot == self.local {
            self.status = Status::Left;
            self.connected.iter_mut().for_each(|c| *c = false);
            self.router_fallback.clear();
            return;
        }
        if !self.connected[slot] {
            return;
        }
        self.notices.push(Notice::Left { slot });
        self.connected[slot] = false;
        self.data[slot] = FrameData::default();
        self.links[slot].unacked.clear();
        self.router_fallback.retain(|&s| s != slot);
    }
    /// `ConnectionManager::sendChat`: to every other slot, and shown locally.
    pub fn send_chat(&mut self, text: String, mask: u32) {
        if self.status != Status::InGame {
            return;
        }
        let command = Command::Chat {
            text: text.clone(),
            mask,
        };
        self.send_command(command, !(1 << self.local));
        let from = self.local;
        self.notices.push(Notice::Chat { from, text, mask });
    }
    /// `sendDisconnectChat`.
    pub fn send_disconnect_chat(&mut self, text: String) {
        let command = Command::DisconnectChat { text: text.clone() };
        self.send_command(command, !(1 << self.local));
        let from = self.local;
        self.notices.push(Notice::DisconnectChat { from, text });
    }
    /// `ConnectionManager::sendFileAnnounce`: `file` will go to the slots in `mask`;
    /// the announce goes to every other slot. Returns the file's command ID.
    pub fn send_file_announce(&mut self, file: &str, mask: u32) -> u16 {
        let id = self.generate_id();
        self.process_file_announce(id, file.to_owned(), mask);
        let command = Command::FileAnnounce {
            id,
            file: file.to_owned(),
            mask,
        };
        self.send_command(command, !(1 << self.local));
        id
    }
    /// `ConnectionManager::sendFile`: the file's bytes to the slots in `mask`, wrapped
    /// in chunks (NetCommandWrapperList).
    pub fn send_file(&mut self, data: &[u8], mask: u32, id: u16) {
        let chunks = data.len().div_ceil(FILE_CHUNK).max(1) as u32;
        for chunk in 0..chunks {
            let at = chunk as usize * FILE_CHUNK;
            let bytes = &data[at.min(data.len())..(at + FILE_CHUNK).min(data.len())];
            let command = Command::FileChunk {
                id,
                chunk,
                chunks,
                data: hex(bytes),
            };
            self.send_command(command, mask & !(1 << self.local));
        }
    }
    /// `getFileTransferProgress`: `slot`'s percent of `file` (0 before its announce).
    pub fn file_transfer_progress(&self, slot: usize, file: &str) -> i32 {
        (self.files.paths.iter())
            .find(|(_, f)| f.as_str() == file)
            .and_then(|(id, _)| self.files.progress.get(slot)?.get(id).copied())
            .unwrap_or(0)
    }
    /// `processFileAnnounce`: the slots outside the mask need nothing, so are done.
    fn process_file_announce(&mut self, id: u16, file: String, mask: u32) {
        self.files.paths.insert(id, file);
        for (slot, progress) in self.files.progress.iter_mut().enumerate() {
            progress.insert(id, if mask & (1 << slot) != 0 { 0 } else { 100 });
        }
    }
    /// `processWrapper` and, once whole, `processFile`: the local progress goes to
    /// every other slot whenever it rises (99 at most until the file is whole).
    fn process_file_chunk(&mut self, id: u16, chunk: u32, chunks: u32, data: &str) {
        let Some(bytes) = unhex(data) else {
            return;
        };
        if chunks == 0 || chunk >= chunks {
            return;
        }
        let local = self.local;
        let old = self.files.progress[local].get(&id).copied().unwrap_or(0);
        let entry = self
            .files
            .partial
            .entry(id)
            .or_insert((chunks, BTreeMap::new()));
        if entry.0 != chunks {
            return;
        }
        entry.1.insert(chunk, bytes);
        let present = entry.1.len() as u32;
        let new = if present == chunks {
            100
        } else {
            (present as f32 / chunks as f32 * 100.0).min(99.0) as i32
        };
        if new == 100 {
            let (_, parts) = self.files.partial.remove(&id).unwrap_or_default();
            let data = parts.into_values().flatten().collect();
            if let Some(file) = self.files.paths.get(&id).cloned() {
                self.notices.push(Notice::File { file, data });
            }
        }
        if new > old {
            self.process_file_progress(local, id, new);
            let command = Command::FileProgress { id, progress: new };
            self.send_command(command, !(1 << local));
        }
    }
    /// `processFileProgress`: progress never goes back.
    fn process_file_progress(&mut self, slot: usize, id: u16, progress: i32) {
        if let Some(p) = self.files.progress.get_mut(slot) {
            let old = p.get(&id).copied().unwrap_or(0);
            p.insert(id, old.max(progress));
        }
    }
    /// The chats, disconnect chats and departures since the last call.
    pub fn take_notices(&mut self) -> Vec<Notice> {
        std::mem::take(&mut self.notices)
    }
    /// The disconnect screen is up (`DisconnectMenu::isScreenVisible`).
    pub fn disconnect_screen(&self) -> bool {
        self.disconnect.screen_on
    }
    /// A remote slot's countdown on the disconnect screen (ms, at least 0).
    pub fn timeout_left(&self, slot: usize) -> u64 {
        let heard = self.disconnect.timeouts[slot];
        PLAYER_TIMEOUT_TIME.saturating_sub(self.now.saturating_sub(heard))
    }
    /// `countVotesForPlayer`: the votes against `slot` cast on the current frame.
    pub fn votes(&self, slot: usize) -> u32 {
        let frame = self.logic_frame;
        self.disconnect.votes[slot]
            .iter()
            .filter(|v| **v == Some(frame))
            .count() as u32
    }
    /// `voteForPlayerDisconnect`: the disconnect screen's vote button for `slot`.
    pub fn vote(&mut self, slot: usize) {
        if slot >= self.players.len() || self.disconnect.votes[slot][self.local].is_some() {
            return;
        }
        let frame = self.logic_frame;
        self.disconnect.votes[slot][self.local] = Some(frame);
        let command = Command::DisconnectVote { slot, frame };
        self.send_command(command, !(1 << self.local));
    }
    /// `ConnectionManager::quitGame` (the disconnect screen's Quit): every other slot
    /// drops the local one now; nothing more runs here.
    pub fn quit(&mut self) {
        if self.status == Status::Left {
            return;
        }
        let command = Command::DisconnectPlayer {
            slot: self.local,
            frame: self.logic_frame,
        };
        self.send_command(command, !(1 << self.local));
        self.status = Status::Left;
        self.disconnect.screen_on = false;
    }
    /// `DisconnectManager::update`: a frame stalled past NetworkDisconnectTime turns
    /// the screen on and sends keep-alives; on screen, each slot's countdown runs.
    fn update_disconnect(&mut self) {
        let now = self.now;
        let d = &mut self.disconnect;
        if d.last_frame_time.is_none() {
            d.last_frame_time = Some(now);
            d.timeouts.iter_mut().for_each(|t| *t = now);
        }
        let since = now.saturating_sub(d.last_frame_time.unwrap_or(now));
        if self.logic_frame == d.last_frame {
            if since > DISCONNECT_TIME {
                if !d.screen_on {
                    self.turn_on_screen();
                }
                self.send_keep_alive();
            }
        } else {
            d.last_frame = self.logic_frame;
            d.last_frame_time = Some(now);
            d.timeouts.iter_mut().for_each(|t| *t = now);
        }
        if self.disconnect.screen_on {
            self.update_disconnect_status();
        }
    }
    fn turn_on_screen(&mut self) {
        let d = &mut self.disconnect;
        d.screen_on = true;
        d.last_keep_alive = None;
        d.timeouts.iter_mut().for_each(|t| *t = self.now);
        d.notified = false;
        d.screen_on_time = self.now;
    }
    fn send_keep_alive(&mut self) {
        let now = self.now;
        if self
            .disconnect
            .last_keep_alive
            .is_none_or(|last| now.saturating_sub(last) > KEEP_ALIVE_MS)
        {
            self.send_command(Command::DisconnectKeepAlive, !(1 << self.local));
            self.disconnect.last_keep_alive = Some(now);
        }
    }
    /// `updateDisconnectStatus`: the current frame goes to the others once a
    /// countdown is a third gone, a slot is voted out or the screen has been up for
    /// NetworkDisconnectScreenNotifyTime; a slot timed out or voted out is dropped by
    /// the next packet router once every peer stalls on the same frame.
    fn update_disconnect_status(&mut self) {
        for slot in 0..self.players.len() {
            if slot == self.local || !self.connected[slot] {
                continue;
            }
            let now = self.now;
            let left = PLAYER_TIMEOUT_TIME as i64
                - now.saturating_sub(self.disconnect.timeouts[slot]) as i64;
            let voted_out = self.voted_out(slot);
            if !self.disconnect.notified {
                if left < (PLAYER_TIMEOUT_TIME / 3) as i64 || voted_out {
                    self.notify_current_frame();
                }
                let on = self.disconnect.screen_on_time;
                if on != 0 && now.saturating_sub(on) > DISCONNECT_SCREEN_NOTIFY_TIME {
                    self.notify_current_frame();
                }
            }
            if (left < 0 || voted_out) && self.all_on_same_frame() && self.local_next_router() {
                let frame = self.disconnect.frames.iter().copied().max().unwrap_or(0);
                let command = Command::DisconnectPlayer { slot, frame };
                self.send_command(command, !(1 << self.local));
                self.disconnect_player(slot);
                // sendPlayerDestruct.
                let id = self.generate_id();
                let frame = self.execution_frame(self.logic_frame) + 1;
                self.send_command(Command::DestroyPlayer { frame, id, slot }, u32::MAX);
            }
        }
    }
    /// `notifyOthersOfCurrentFrame`, processed locally too.
    fn notify_current_frame(&mut self) {
        let frame = self.logic_frame;
        self.send_command(Command::DisconnectFrame { frame }, !(1 << self.local));
        self.process_disconnect_frame(self.local, frame);
        self.disconnect.notified = true;
    }
    /// `processDisconnectFrame`: a peer behind the local frame gets the frames it
    /// lacks (`sendFrameDataToPlayer`).
    fn process_disconnect_frame(&mut self, from: usize, frame: u32) {
        if self.disconnect.frames[from] >= frame {
            return;
        }
        self.reset_votes(from, frame - 1);
        self.disconnect.frames[from] = frame;
        self.disconnect.frames_received[from] = true;
        let frames = self.disconnect.frames.clone();
        let received = self.disconnect.frames_received.clone();
        if from == self.local {
            for slot in 0..self.players.len() {
                if slot != from && self.in_game(slot) && frames[slot] < frame && received[slot] {
                    self.send_frame_data(slot, frames[slot]);
                }
            }
        } else if frames[from] < frames[self.local] && received[from] {
            self.send_frame_data(from, frames[from]);
        }
    }
    /// `processDisconnectScreenOff`.
    fn process_screen_off(&mut self, from: usize, frame: u32) {
        if frame >= self.disconnect.frames[from] {
            self.disconnect.frames_received[from] = false;
            self.disconnect.frames[from] = frame;
            self.reset_votes(from, frame);
        }
    }
    /// `resetPlayersVotes`: `from`'s votes cast up to `frame` lapse.
    fn reset_votes(&mut self, from: usize, frame: u32) {
        for votes in &mut self.disconnect.votes {
            if votes[from].is_some_and(|f| f <= frame) {
                votes[from] = None;
            }
        }
    }
    /// `sendFrameDataToPlayer`: every other slot's commands and counts of the frames
    /// from `start` that ran, while still kept. The unsigned FRAMES_TO_KEEP test sends
    /// nothing before frame 65.
    fn send_frame_data(&mut self, to: usize, start: u32) {
        for frame in start..self.logic_frame {
            if self.logic_frame.wrapping_sub(FRAMES_TO_KEEP) > frame {
                continue;
            }
            let Some(commands) = self.history.get(&frame).cloned() else {
                continue;
            };
            for (slot, commands) in commands.into_iter().enumerate() {
                if slot == to || !(self.connected[slot] || slot == self.local) {
                    continue;
                }
                let count = commands.len() as u32;
                let relayed = commands
                    .into_iter()
                    .chain([Command::FrameInfo { frame, count }]);
                for command in relayed {
                    let command = Command::Relay {
                        slot,
                        command: Box::new(command),
                    };
                    self.send_command(command, 1 << to);
                }
            }
        }
    }
    /// `allCommandsReady`'s disconnect part: the screen goes off and the others learn
    /// the new frame; the local votes lapse.
    fn all_commands_ready(&mut self) {
        if !self.disconnect.screen_on {
            return;
        }
        self.disconnect.screen_on = false;
        let frame = self.logic_frame;
        self.send_command(Command::DisconnectScreenOff { frame }, !(1 << self.local));
        self.process_screen_off(self.local, frame);
        let local = self.local;
        self.disconnect
            .votes
            .iter_mut()
            .for_each(|v| v[local] = None);
        self.disconnect.screen_on_time = 0;
    }
    /// `isPlayerVotedOut`: every other connected player voted this frame.
    fn voted_out(&self, slot: usize) -> bool {
        let players = self.connected.iter().filter(|c| **c).count() as u32;
        slot != self.local && self.votes(slot) >= players.saturating_sub(1)
    }
    fn timed_out(&self, slot: usize) -> bool {
        slot != self.local
            && self.now.saturating_sub(self.disconnect.timeouts[slot]) >= PLAYER_TIMEOUT_TIME
    }
    /// `isPlayerInGame`: connected, not voted out and not timed out.
    fn in_game(&self, slot: usize) -> bool {
        (slot == self.local || self.connected(slot))
            && !self.voted_out(slot)
            && !self.timed_out(slot)
    }
    /// `allOnSameFrame`: every remote still in the game reported the local frame.
    fn all_on_same_frame(&self) -> bool {
        let d = &self.disconnect;
        (0..self.players.len()).all(|slot| {
            slot == self.local
                || !self.connected[slot]
                || !self.in_game(slot)
                || (d.frames_received[slot] && d.frames[slot] == d.frames[self.local])
        })
    }
    /// `isLocalPlayerNextPacketRouter`: the first slot of the fallback plan from the
    /// router on that is still in the game, or the local one.
    fn local_next_router(&self) -> bool {
        self.router_fallback
            .iter()
            .find(|&&slot| slot == self.local || self.in_game(slot))
            == Some(&self.local)
    }
    /// `DisconnectManager::disconnectPlayer`: the local slot ignores its own.
    fn disconnect_player(&mut self, slot: usize) {
        if slot < self.players.len() && slot != self.local {
            self.player_leave(slot);
        }
    }
    /// `Network::update` up to the command check for logic frame `tick` at host time
    /// `now_ms`: the frame infos, the disconnect manager, and whether the frame's
    /// commands are all in (which turns the disconnect screen off).
    pub fn poll(&mut self, tick: u32, now_ms: u64) -> bool {
        self.now = now_ms;
        self.logic_frame = tick;
        self.frame_tick(tick);
        // updateRunAhead's own clock: every NetworkRunAheadMetricsTime.
        if self.status == Status::InGame
            && self
                .metrics_sent
                .is_none_or(|t| now_ms.saturating_sub(t) > RUN_AHEAD_METRICS_TIME)
        {
            let m = &self.frame_metrics;
            let (latency, fps) = (m.average_latency, m.average_fps as u32);
            self.update_run_ahead(tick, latency, fps);
            self.metrics_sent = Some(now_ms);
        }
        if self.status == Status::InGame {
            self.update_disconnect();
        }
        if !self.ready(tick) {
            return false;
        }
        self.all_commands_ready();
        true
    }
    /// One pass of `Network::update` and the logic frame it allows: the frame infos,
    /// then, once every command for the world's frame is in, the frame's GameMessages
    /// on the command list, one world step, and every `crc_interval` frames the new
    /// state's MSG_LOGIC_CRC. Returns whether the world stepped.
    pub fn update(&mut self, world: &mut World, now_ms: u64, emit: impl FnMut(Event)) -> bool {
        let tick = world.tick();
        if !self.poll(tick, now_ms) {
            return false;
        }
        let saw = self.desync.is_some();
        for record in self.take_frame(tick) {
            world
                .core_mut()
                .queue_message(record)
                .expect("released messages belong to the current frame");
        }
        if !saw && self.desync.is_some() {
            // Network::setSawCRCMismatch: closeWindows(TRUE) and the end-game timer.
            world.core_mut().crc_mismatch();
        }
        world.step(emit);
        let tick = world.tick();
        if tick.is_multiple_of(self.crc_interval) {
            let crc = world.logic_crc();
            self.send_payload(tick, Payload::LogicCrc { crc, frame: tick });
        }
        true
    }
    /// Sends `outgoing` over UDP to each slot's address and applies every datagram
    /// already waiting. A remote's address becomes known from its first datagram.
    pub fn exchange_udp(
        &mut self,
        socket: &std::net::UdpSocket,
        addresses: &mut [Option<std::net::SocketAddr>],
    ) -> std::io::Result<()> {
        for (slot, packet) in self.outgoing() {
            if let Some(address) = addresses[slot] {
                socket.send_to(&packet.encode(), address)?;
            } else {
                // Not yet heard from: resend everything once it is.
                self.links[slot].ack_sent = None;
            }
        }
        let mut buffer = vec![0; 65536];
        loop {
            match socket.recv_from(&mut buffer) {
                Ok((size, from)) => {
                    if let Some(packet) = Packet::decode(&buffer[..size]) {
                        if let Some(address) = addresses.get_mut(packet.from) {
                            address.get_or_insert(from);
                        }
                        self.receive(packet);
                    }
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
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

    fn pair() -> [Peer; 2] {
        let players = vec![Some(1), Some(2)];
        [
            Peer::new(0, players.clone(), 1, 30),
            Peer::new(1, players, 1, 30),
        ]
    }
    fn deliver(peers: &mut [Peer]) {
        deliver_between(peers, |_, _| true);
    }
    /// Delivers the datagrams `link` lets through until none carries a command.
    fn deliver_between(peers: &mut [Peer], link: impl Fn(usize, usize) -> bool) {
        loop {
            let mut sent = false;
            for from in 0..peers.len() {
                for (to, packet) in peers[from].outgoing() {
                    if !link(from, to) {
                        continue;
                    }
                    if !packet.commands.is_empty() {
                        sent = true;
                    }
                    peers[to].receive(packet);
                }
            }
            if !sent {
                return;
            }
        }
    }
    fn stop() -> Message {
        Message::DoStop
    }

    /// Source-derived (sendFileAnnounce, sendFile, processWrapper, processFile,
    /// processFileProgress, getFileTransferProgress): the host announces a map file
    /// to the one guest without it; the file crosses in datagram-sized pieces, the
    /// guest gets it whole and every peer sees both guests at 100 percent.
    #[test]
    fn a_file_transfers_to_the_guest_without_it() {
        let players = vec![Some(1), Some(2), Some(3)];
        let mut peers: Vec<Peer> = (0..3)
            .map(|s| Peer::new(s, players.clone(), 1, 30))
            .collect();
        let data: Vec<u8> = (0..100_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let file = "user/maps/mine/mine.map";
        let id = peers[0].send_file_announce(file, 0b010);
        deliver(&mut peers);
        assert_eq!(peers[1].file_transfer_progress(1, file), 0);
        assert_eq!(peers[1].file_transfer_progress(2, file), 100);
        assert!(peers[0].settled());
        peers[0].send_file(&data, 0b010, id);
        let first = peers[0].outgoing();
        let sizes: Vec<usize> = first.iter().map(|(_, p)| p.encode().len()).collect();
        assert!(first.len() == 1 && sizes[0] < 60_000, "{sizes:?}");
        peers[1].receive(first.into_iter().next().unwrap().1);
        let partial = peers[1].file_transfer_progress(1, file);
        assert!((1..100).contains(&partial), "{partial}");
        deliver(&mut peers);
        let notices = peers[1].take_notices();
        assert_eq!(
            notices,
            [Notice::File {
                file: file.into(),
                data
            }]
        );
        for peer in &peers {
            assert_eq!(peer.file_transfer_progress(1, file), 100);
            assert_eq!(peer.file_transfer_progress(2, file), 100);
        }
        assert!(peers[2].take_notices().is_empty());
    }

    /// Source-derived (Network::init, getExecutionFrame): the run-ahead starts at 30,
    /// so a message sent on frame 5 executes on frame 35, and frames before the first
    /// run-ahead are ready without any frame info (zeroFrames).
    #[test]
    fn messages_execute_run_ahead_frames_later() {
        let mut peers = pair();
        assert_eq!(peers[0].run_ahead(), 30);
        for tick in 0..30 {
            assert!(peers[0].ready(tick) && peers[1].ready(tick));
            assert!(peers[0].take_frame(tick).is_empty());
            peers[1].take_frame(tick);
        }
        peers[0].send(5, stop());
        // Two sends in one frame keep their order; a later frame never goes earlier.
        peers[0].send(5, Message::SetMineClearingDetail);
        peers[0].frame_tick(5);
        peers[1].frame_tick(5);
        // Frame 35's count is announced only once a later frame begins.
        deliver(&mut peers);
        assert!(!peers[1].ready(35));
        for tick in 6..=36 {
            peers[0].frame_tick(tick);
            peers[1].frame_tick(tick);
        }
        deliver(&mut peers);
        for tick in 30..35 {
            assert!(peers[1].take_frame(tick).is_empty());
        }
        assert!(peers[1].ready(35));
        let records = peers[1].take_frame(35);
        assert_eq!(
            records,
            [
                MessageRecord {
                    tick: 35,
                    player: 1,
                    message: stop()
                },
                MessageRecord {
                    tick: 35,
                    player: 1,
                    message: Message::SetMineClearingDetail
                },
            ]
        );
        assert_eq!(peers[0].take_frame(35), records);
    }

    /// Source-derived (FrameData::allCommandsReady): a frame waits until each sender's
    /// announced count matches the commands received, then plays them in slot order.
    #[test]
    fn frames_wait_for_every_command_and_play_in_slot_order() {
        let mut peers = pair();
        for tick in 0..30 {
            peers[0].take_frame(tick);
            peers[1].take_frame(tick);
        }
        peers[1].send(0, stop());
        peers[0].send(0, Message::SetMineClearingDetail);
        peers[0].frame_tick(1);
        peers[1].frame_tick(1);
        // The frame info arrives but the command is lost: not ready.
        let (_, mut packet) = peers[1].outgoing().remove(0);
        let info = packet.commands.pop().unwrap();
        assert!(matches!(
            info.1,
            Command::FrameInfo {
                frame: 30,
                count: 1
            }
        ));
        peers[0].receive(Packet {
            commands: vec![info],
            ..packet
        });
        assert!(!peers[0].ready(30));
        // Resent until acknowledged, the command arrives with the next datagram.
        deliver(&mut peers);
        assert!(peers[0].ready(30) && peers[1].ready(30));
        let records = peers[0].take_frame(30);
        let players: Vec<u32> = records.iter().map(|r| r.player).collect();
        assert_eq!(players, [1, 2]);
        assert_eq!(peers[1].take_frame(30), records);
        // Everything was acknowledged.
        deliver(&mut peers);
        assert!(
            peers
                .iter_mut()
                .all(|p| p.outgoing().iter().all(|(_, p)| p.commands.is_empty()))
        );
    }

    /// Source-derived (GameLogic::processCommandList): differing CRCs on one frame are
    /// a mismatch, reported once with the frame they were taken at.
    #[test]
    fn differing_crcs_report_a_desync() {
        let mut peers = pair();
        for tick in 0..30 {
            peers[0].take_frame(tick);
            peers[1].take_frame(tick);
        }
        peers[0].send_payload(1, Payload::LogicCrc { crc: 7, frame: 1 });
        peers[1].send_payload(1, Payload::LogicCrc { crc: 8, frame: 1 });
        for tick in 1..=32 {
            peers[0].frame_tick(tick);
            peers[1].frame_tick(tick);
        }
        deliver(&mut peers);
        assert!(peers[0].ready(31));
        peers[0].take_frame(31);
        assert_eq!(
            peers[0].desync(),
            Some(&Desync {
                frame: 31,
                crc_frame: 1,
                crcs: vec![(1, 7), (2, 8)]
            })
        );
    }

    /// Source-derived (updateRunAhead, processRunAheadCommand): the router's new
    /// run-ahead (half the summed largest latencies times the slowest frame rate,
    /// plus 10% slack, at least MIN_RUNAHEAD) applies on every peer on one frame; the
    /// slowest peer's rate is 10% higher.
    #[test]
    fn the_packet_router_sets_the_run_ahead_on_one_frame() {
        let mut peers = pair();
        for tick in 0..30 {
            peers[0].take_frame(tick);
            peers[1].take_frame(tick);
        }
        peers[1].update_run_ahead(0, 1.0, 20);
        deliver(&mut peers);
        peers[0].update_run_ahead(0, 0.5, 30);
        for tick in 0..=31 {
            peers[0].frame_tick(tick);
            peers[1].frame_tick(tick);
        }
        deliver(&mut peers);
        assert!(peers[1].ready(30));
        peers[0].take_frame(30);
        peers[1].take_frame(30);
        // (1.0 + 0.5) / 2 * 20 = 15, plus 10% = 16.
        assert_eq!((peers[0].run_ahead(), peers[0].frame_rate()), (16, 20));
        assert_eq!((peers[1].run_ahead(), peers[1].frame_rate()), (16, 22));
    }

    /// Source-derived (handleLocalPlayerLeaving, processPlayerLeave): a leaving peer
    /// stops counting after its leave frame, and the next slot routes packets.
    #[test]
    fn a_leaving_peer_stops_counting() {
        let mut peers = pair();
        for tick in 0..30 {
            peers[0].take_frame(tick);
            peers[1].take_frame(tick);
        }
        peers[0].leave(0);
        peers[1].frame_tick(0);
        deliver(&mut peers);
        for frame in 30..=31 {
            assert!(peers[1].ready(frame));
            peers[1].take_frame(frame);
        }
        assert!(!peers[1].connected(0));
        assert_eq!(peers[1].packet_router(), Some(1));
        // Nothing more is expected from slot 0.
        assert!(peers[1].ready(500));
        assert_eq!(peers[0].status(), Status::Leaving);
        peers[0].take_frame(30);
        peers[0].take_frame(31);
        assert_eq!(peers[0].status(), Status::Left);
    }

    /// Source-derived (ConnectionManager::sendChat, processChat): chat goes to every
    /// other slot at once, outside the frame commands, and the sender sees its own.
    #[test]
    fn chat_reaches_every_slot_with_its_mask() {
        let mut peers = pair();
        peers[1].send_chat("gg".into(), 0b10);
        deliver(&mut peers);
        let chat = Notice::Chat {
            from: 1,
            text: "gg".into(),
            mask: 0b10,
        };
        assert_eq!(peers[1].take_notices(), std::slice::from_ref(&chat));
        assert_eq!(peers[0].take_notices(), [chat]);
        assert!(peers[0].ready(0) && peers[0].take_frame(0).is_empty());
    }

    /// Source-derived (FrameMetrics): the display rate enters the 30-sample average
    /// once a second, an acknowledged FrameInfo's round trip the 200-sample latency
    /// average, and the cushion minimum restarts every 10 samples; a minimum under
    /// a tenth of the run-ahead slugs the host.
    #[test]
    fn frame_metrics_average_rates_latencies_and_cushions() {
        let mut m = FrameMetrics::default();
        m.per_frame(5, 1000, 60.0);
        m.per_frame(6, 1500, 90.0);
        assert!((m.average_fps - 31.0).abs() < 1e-4, "{}", m.average_fps);
        m.latency_response(5, 1300);
        assert!((m.average_latency - (0.2 + 0.1 / 200.0)).abs() < 1e-6);
        for c in [7, 3, 9] {
            m.add_cushion(c);
        }
        assert_eq!(m.minimum_cushion, Some(3));
        for _ in 0..7 {
            m.add_cushion(8);
        }
        assert_eq!(m.minimum_cushion, Some(8), "restarted on the tenth sample");
        let mut peers = pair();
        assert!(!peers[0].slugged(), "no cushion measured yet");
        peers[0].frame_metrics.minimum_cushion = Some(2);
        assert!(
            peers[0].slugged(),
            "2 frames is under 10% of the run-ahead of 30"
        );
        // The first in-game poll sends metrics: the packet router sets a run-ahead
        // from its own 0.2 s average latency.
        peers[0].poll(0, 0);
        assert_eq!(peers[0].metrics_sent, Some(0));
    }

    /// Source-derived (DisconnectManager): slot 2 sends a command (for frame 70 plus
    /// the run-ahead the metrics set) to slot 0 only, then goes silent. Both stall, show the disconnect screen after
    /// NetworkDisconnectTime and report their frames when a countdown is a third gone;
    /// slot 0, ahead, relays the frames up to that one to slot 1 (sendFrameDataToPlayer). Once both
    /// report the same frame, slot 0, the packet router, drops slot 2 and destroys
    /// its player on the same frame for both.
    #[test]
    fn a_silent_slot_is_relayed_then_dropped() {
        let players = vec![Some(1), Some(2), Some(3)];
        let mut peers: Vec<Peer> = (0..3)
            .map(|s| Peer::new(s, players.clone(), 100, 30))
            .collect();
        let mut ticks = [0u32; 3];
        let mut now = 0;
        let mut taken: Vec<Vec<MessageRecord>> = vec![vec![]; 3];
        let mut step = |peers: &mut Vec<Peer>, ticks: &mut [u32; 3], now: u64, live: &[usize]| {
            for &s in live {
                if peers[s].poll(ticks[s], now) {
                    taken[s].extend(peers[s].take_frame(ticks[s]));
                    ticks[s] += 1;
                }
            }
        };
        while ticks.iter().any(|t| *t < 70) {
            step(&mut peers, &mut ticks, now, &[0, 1, 2]);
            deliver(&mut peers);
            now += 33;
        }
        peers[2].send(ticks[2], stop());
        let frame = ticks[2] + peers[2].run_ahead();
        // The frame's count goes out with the next frame's tick.
        for _ in 0..2 {
            step(&mut peers, &mut ticks, now, &[2]);
        }
        deliver_between(&mut peers, |from, to| from != 2 || to == 0);
        let silent = |from: usize, to: usize| from != 2 && to != 2;
        let start = now;
        while !peers[1].ready(frame + 40) || ticks[1] < frame + 40 {
            step(&mut peers, &mut ticks, now, &[0, 1]);
            deliver_between(&mut peers, silent);
            if now == start + 2 * DISCONNECT_TIME {
                assert!(peers[0].disconnect_screen() && peers[1].disconnect_screen());
                assert!(ticks[0] == frame + 1 && ticks[1] < frame, "{ticks:?}");
            }
            now += 100;
            assert!(now < start + 200_000, "stalled at {ticks:?}");
        }
        let stopped = |records: &[MessageRecord]| {
            records
                .iter()
                .find(|r| r.player == 3)
                .map(|r| (r.tick, r.message.clone()))
        };
        assert_eq!(stopped(&taken[0]), Some((frame, stop())));
        assert_eq!(stopped(&taken[1]), Some((frame, stop())));
        let destroyed = |records: &[MessageRecord]| {
            records
                .iter()
                .filter(|r| r.player == 3 && r.message == Message::SelfDestruct { transfer: false })
                .map(|r| r.tick)
                .collect::<Vec<_>>()
        };
        assert_eq!(destroyed(&taken[0]).len(), 1);
        assert_eq!(destroyed(&taken[0]), destroyed(&taken[1]));
        for peer in &mut peers[..2] {
            assert!(!peer.connected(2) && !peer.disconnect_screen());
            assert!(peer.take_notices().contains(&Notice::Left { slot: 2 }));
        }
    }

    /// Source-derived (voteForPlayerDisconnect, isPlayerVotedOut): on the disconnect
    /// screen every other player's vote on the current frame drops a slot at once.
    #[test]
    fn votes_drop_a_stalled_slot() {
        let mut peers = pair();
        let mut now = 0;
        assert!(!peers[0].poll(30, now));
        now += DISCONNECT_TIME + 1;
        assert!(!peers[0].poll(30, now));
        assert!(peers[0].disconnect_screen());
        assert_eq!(peers[0].votes(1), 0);
        peers[0].vote(1);
        assert_eq!(peers[0].votes(1), 1);
        assert!(peers[0].poll(30, now + 1));
        assert!(!peers[0].connected(1) && !peers[0].disconnect_screen());
        assert_eq!(peers[0].take_notices(), [Notice::Left { slot: 1 }]);
    }
}
