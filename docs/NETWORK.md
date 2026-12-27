# Lockstep network core

rgenerals peers play one match by running the same world and exchanging the
GameMessages each player gives, as the original's GameNetwork does (`network::Peer`).
The simulation never sees the network: a peer releases each frame's command list into
`World::queue_message` before the frame runs (D25, D26). The wire format is rgenerals's
own (D32). Evidence: source-derived unit tests in `network::tests` and `lan::tests`,
plus installed tests that keep two peers' checksums identical in one process and over
UDP loopback, report a forced divergence, start identical worlds from a LAN lobby and
time out a silent peer.

## Frames and commands

A command given on frame *t* executes on *t* + run-ahead (30 at start) on every peer.
A frame runs once every connected peer's announced command count has arrived; commands
are ordered by slot, then NetCommandType, then ID. The packet router adjusts run-ahead
from the peers' latency and frame rate (`updateRunAhead`, every 5 s): each host
averages its display frame rate each second and the round trip of each frame's
count (`FrameMetrics`), and runs a tenth slower while the smallest packet arrival
cushion is under 10% of the run-ahead (`timeForNewFrame`). Leaving players announce
their last frames; a quitting LAN player self-destructs and hands assets to the first
living mutual ally. Observer slots see the whole map and get the observer bar. Chat,
the language filter (`langdata.dat`), mutes, `/host`, beacons (Ctrl+B, captions,
radar pulses) and the all-cheer (Ctrl+C) follow the original.

## Disconnects

`DisconnectManager`: a frame stalled 5 s shows the disconnect screen, peers exchange
keep-alives, a 60 s timeout or every other player's vote drops a slot once all
remaining peers agree on the frame, and the dropped player self-destructs a run-ahead
later. Quit drops the local slot everywhere.

## LAN lobby

`lan::Lan` is one client's LANAPI: lobby and game announcements, create, join, the
host-checked options string (`GameInfoToAsciiString`), accept and the 5-second start
countdown, map availability and transfers, and LanGameOptionsMenu's slot rules.
Messages carry the sender's login and machine names cut to one character each
(g_lanLoginNameLength and g_lanHostNameLength), which the lobby's and game options'
player tooltips show (`TOOLTIP:LANPlayer`).

## Desync check

Every CRC interval (100 frames) each peer sends its logic CRC (the world checksum
without the ScriptEngine). Differing or missing CRCs record one `Desync` and end the
game to the CRCMismatch score screen.

## Delivery

Numbered datagrams resent until a cumulative acknowledgement, sent directly to each
peer over one UDP socket rather than through the packet router.

## Boundaries

- The disconnect screen has no ping servers or packet-router wait (commented out in
  the original).
- Several game clients on one machine each need their own `ip` in
  `artifacts/lan-options.json` (127.0.0.1 to 127.0.0.8) and their own working
  directory.
- The LAN lobby ports no serial or login checks, MOTD or the host's ping display; a
  game slot's login and machine names come from its player's last message, not the
  options string.
- No packet-router relaying of ordinary traffic, frame resend requests, Targa
  compression in file transfers or NAT traversal.
- The two-process check runs one build; different build profiles rely on D37.
