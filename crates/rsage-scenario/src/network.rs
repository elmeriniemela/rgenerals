//! The lockstep network core (GameNetwork) between rsage peers: each peer runs the
//! same world and exchanges frame-delayed GameMessages, per-frame command counts and
//! logic CRCs. Host-side: the simulation never sees the network, only the command
//! list each frame releases (`World::queue_message`). See docs/NETWORK.md.
//!
//! Ported: Network's run-ahead and execution frames (`getExecutionFrame`,
//! `processCommand`'s frame infos, `RelayCommandsToCommandList`), FrameData's command
//! counting, NetCommandList's command order, ConnectionManager's `updateRunAhead`,
//! `processPlayerLeave` and packet-router fallback, and GameLogic's MSG_LOGIC_CRC
//! check (`processCommandList`). The wire format and its delivery (sequence numbers
//! with cumulative acks, resent until acknowledged) are rsage's own (D32).
use crate::World;
use rsage_sim::Event;
use rsage_sim::objects::{Message, MessageRecord};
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
}
impl Command {
    /// NetCommandList's order within a sender's frame: NetCommandType, then ID.
    fn order(&self) -> Option<(u32, u8, u16)> {
        match *self {
            Command::Game { frame, id, .. } => Some((frame, 4, id)),
            Command::PlayerLeave { frame, id } => Some((frame, 5, id)),
            Command::RunAhead { frame, id, .. } => Some((frame, 7, id)),
            Command::FrameInfo { .. } | Command::RunAheadMetrics { .. } => None,
        }
    }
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

/// One rsage client in a lockstep game.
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
    /// `m_packetRouterFallback`: the slots in router order.
    router_fallback: Vec<usize>,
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
            link.unacked.pop_front();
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
        match command {
            Command::FrameInfo { frame, count } => {
                self.data[from].counts.insert(frame, count);
            }
            Command::RunAheadMetrics { latency, fps } => {
                self.metrics[from] = Some((latency, fps));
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
            let packet = Packet {
                from: self.local,
                ack: link.received,
                commands: link.unacked.iter().cloned().collect(),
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
                    Command::FrameInfo { .. } | Command::RunAheadMetrics { .. } => {}
                }
            }
        }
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
        self.connected[slot] = false;
        self.data[slot] = FrameData::default();
        self.links[slot].unacked.clear();
        self.router_fallback.retain(|&s| s != slot);
    }
    /// One pass of `Network::update` and the logic frame it allows: the frame infos,
    /// then, once every command for the world's frame is in, the frame's GameMessages
    /// on the command list, one world step, and every `crc_interval` frames the new
    /// state's MSG_LOGIC_CRC. Returns whether the world stepped.
    pub fn update(&mut self, world: &mut World, emit: impl FnMut(Event)) -> bool {
        let tick = world.tick();
        self.frame_tick(tick);
        if !self.ready(tick) {
            return false;
        }
        for record in self.take_frame(tick) {
            world
                .core_mut()
                .queue_message(record)
                .expect("released messages belong to the current frame");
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
        loop {
            let mut sent = false;
            for from in 0..peers.len() {
                for (to, packet) in peers[from].outgoing() {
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
}
