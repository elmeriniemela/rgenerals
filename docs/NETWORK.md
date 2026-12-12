# Lockstep network core

rsage peers play one match by running the same world and exchanging the
GameMessages each player gives, as the original's GameNetwork does
(`crates/rsage-scenario/src/network.rs`, `network::Peer`). The simulation never sees
the network: a peer releases each frame's command list into `World::queue_message`
before the frame runs (D25, D26). Evidence is source-derived and local integration;
the wire format is rsage's own (D32).

## Frames and commands

- **Run-ahead** (`Network::init`, `getExecutionFrame`): a GameMessage given during
  logic frame *t* executes on frame *t* + run-ahead on every peer, starting at 30 and
  never earlier than a frame already promised. Frames before the first run-ahead hold
  no commands (`zeroFrames`).
- **Frame infos** (`Network::processCommand`, `ConnectionManager::processFrameTick`):
  on each new frame a peer announces how many commands it queued for every frame
  before its next execution frame.
- **Readiness** (`FrameData::allCommandsReady`): a frame runs once every connected
  peer's announced count matches the commands received; until then the peer waits on
  that frame.
- **Order** (`RelayCommandsToCommandList`, NetCommandList): each sender's commands in
  slot order, within a sender by NetCommandType (game command, leave, run-ahead), then
  command ID, so every world dispatches the same list.
- **Run-ahead changes** (`ConnectionManager::updateRunAhead`,
  `processRunAheadCommand`): the host reports its average latency and frame rate every
  metrics period; clients send theirs to the packet router, which sets the run-ahead to
  half the two largest latencies times the slowest frame rate, plus NetworkRunAheadSlack
  (10%), within MIN_RUNAHEAD (10) and MAX_FRAMES_AHEAD/2 (64). The change executes on
  one frame everywhere; the slowest peer's frame rate is 10% higher. Host pacing
  (`timeForNewFrame`) reads `Peer::frame_rate`.
- **Leaving** (`handleLocalPlayerLeaving`, `processPlayerLeave`, `disconnectPlayer`):
  a leaving peer announces its last two frames and a PlayerLeave on the second; on that
  frame every peer stops waiting for it, and a leaving packet router hands over to the
  next slot. A quitting LAN player first sends MSG_SELF_DESTRUCT (`exitQuitMenu`,
  `Message::SelfDestruct`): its assets go to the first living mutual ally in player
  order (`transferAssetsFromThat`), and it is killed (`killPlayer`).

## Desync check

Every CRC interval (GameInfo's default 100, capped at 100) each peer sends its world
checksum as MSG_LOGIC_CRC, which executes a run-ahead later. A frame whose command
list holds the local CRC compares all connected players' CRCs
(`GameLogic::processCommandList`); too few or differing CRCs record one `Desync` (the
frame, the frame the CRCs were taken at, and each player's CRC), as
`Network::setSawCRCMismatch` does once.

## Delivery

`Peer::outgoing` and `Peer::receive` carry commands in numbered datagrams, each resent
until a cumulative acknowledgement, applied in order (the role of the original's acks
and resend requests, not their format). `Peer::exchange_udp` sends and drains one UDP
socket; packets go directly to each peer rather than through the packet router.

## Evidence

- Synthetic, source-derived unit tests in `network::tests`: execution frames, waiting
  for lost commands and slot order, CRC mismatch, run-ahead change, leaving.
- `network::two_peers_in_one_process_keep_identical_checksums`: two human players'
  orders, each given on one peer, reach both worlds 30 frames later; 3,000 frames with
  equal checksums, exchanged and compared every frame.
- `network::a_forced_divergence_is_reported_as_a_desync`: an order queued in one world
  alone is reported by both peers with the first differing frame.
- `network::two_processes_over_udp_loopback_keep_identical_checksums`: the same match
  as two processes of the same build over UDP loopback.

## Boundaries

- No LAN lobby, direct-IP connect or in-game network UI (chat, disconnect screen,
  CRCMismatch.wnd) in the viewer; both peers load one scenario, so its local player is
  the first human slot on each (presentation only).
- No mid-game packet-router relaying, disconnect votes, frame resend after a router
  loss, file transfer or NAT traversal; the run-ahead metrics come from the host.
- The two-process check runs one build; different build profiles rely on D37.
