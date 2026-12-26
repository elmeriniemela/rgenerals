# Lockstep network core

rgenerals peers play one match by running the same world and exchanging the
GameMessages each player gives, as the original's GameNetwork does
(`crates/rgenerals-scenario/src/network.rs`, `network::Peer`). The simulation never sees
the network: a peer releases each frame's command list into `World::queue_message`
before the frame runs (D25, D26). Evidence is source-derived and local integration;
the wire format is rgenerals's own (D32).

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
- **Observers** (`startNewGame`'s PLAYERTEMPLATE_OBSERVER slots): an observer slot
  plays FactionObserver with no starting objects, starts on a random spot a player took
  (the first spot when nobody plays) after the players' spots are settled, sees the
  whole map (`revealMapForPlayerPermanently`, as the replay observer does), takes no
  part in the victory conditions and gets the observer command bar
  ([GAME](GAME.md#stock-interface)); its camera starts on its spot. Diplomacy
  calls it GUI:PlayerObserver and the score screen lists it with StaticTextObserver
  (`setObserverWindows`). Local integration:
  `playback::installed_network::lan_observer_lists_the_players_and_looks_at_one`.
- **Chat** (`ConnectionManager::sendChat`, `processChat`): NETCOMMANDTYPE_CHAT goes
  to every other slot at once, outside the frame commands, with a player mask; the
  sender sees its own line. The game client's InGameChat shows `[name] text` in the
  sender's color with GUICommunicatorIncoming when the mask holds the local slot
  (an observer's chat only reaches observers).
- **Language filter, mutes and slash commands** (`LanguageFilter`, InGameChat's
  `handleInGameSlashCommands`, Diplomacy's ButtonMute/ButtonUnMute, ConnectionManager's
  `canSeeChat`): `langdata.dat`'s words (UTF-16 between spaces, XORed with 0x5555)
  are matched without case after `unHaxor` (ph as f, 1 3 4 5 6 7 0 @ $ + as letters,
  `-_*'"` dropped), and `filterLine` stars each matching token's length at its first
  occurrence in the line. It always applies, as in Zero Hour (the options' check box is
  hidden): to sent in-game chat, received normal LAN lobby chat, sent beacon text and
  drawn captions. `/host` in the in-game chat answers `Hosting qr2:0 thread:0` (no
  GameSpy hosting on a LAN) and sends nothing. Diplomacy offers mute and unmute for
  every other connected human slot; a muted slot is left out of chat to everyone and
  its lines stay unseen unless the local player is an observer. Evidence:
  `langdata::tests::filter_stars_listed_words_and_their_spellings` (synthetic) and
  `playback::installed_network::lan_chat_filters_words_and_mutes`.
- **Beacons** (GameLogicDispatch's MSG_PLACE_BEACON, MSG_REMOVE_BEACON and
  MSG_SET_BEACON_TEXT; `BeaconClientUpdate`): a LAN game's ButtonPlaceBeacon arms
  Command_PlaceBeacon, and a terrain click places the PlayerTemplate's BeaconName
  object (off-map clicks move to the closest edge) until MaxBeaconsPerPlayer, which
  greys the button. Whoever the placer counts an ally sees GUI:BeaconPlaced, hears
  BeaconPlaced, gets an information radar event and EVA's BeaconDetected; anyone
  else's copy is hidden (`hideBeacon`). A refusal says GUI:TooManyBeacons to the
  placer or GUI:BeaconPlacementFailed to everyone. Each beacon trails its house
  color's BeaconSmoke (the white failsafe tinted to it, `tintAllColors`) and pulses
  on the radar every RadarPulseFrequency frames, a spinning triangle from a tenth of
  the radar's width (`drawSingleBeaconEvent`). A selected beacon shows BeaconWindow
  (`populateBeacon`): ButtonDeleteBeacon sends MSG_REMOVE_BEACON, and on the
  player's own beacon EditBeaconText takes the keyboard with its caption; Enter sends
  MSG_SET_BEACON_TEXT for a lone selection, Escape deselects, ButtonClearBeaconText
  empties the entry. Every player who sees the beacon draws its caption over a
  translucent box (`Drawable::drawCaption`). Ctrl+B (PLACE_BEACON) arms the placement
  below the limit and Delete (DELETE_BEACON) removes the selected beacons. Evidence:
  `network::lan_beacons_stop_at_the_limit` and
  `playback::installed_network::lan_beacon_takes_a_caption_and_is_deleted`. The
  caption text is language filtered when sent and when shown (below).
- **Cheer** (CommandXlat's MSG_META_ALL_CHEER, `AIGroup::groupCheer`): in a network
  game Ctrl+C (ALL_CHEER) plays MiscAudio's AllCheerSound and sends MSG_DO_CHEER;
  every member of the sender's selection takes SPECIAL_CHEERING for three seconds,
  until ObjectSMCHelper clears it. Evidence:
  `playback::installed_network::lan_cheer_sets_special_cheering_for_three_seconds`.

## Disconnects

`DisconnectManager` runs in `Peer::poll` with the host clock:

- A logic frame stalled longer than NetworkDisconnectTime (5 s) turns the disconnect
  screen on; while it is up the peer sends a keep-alive every 500 ms, and each
  remote's NetworkPlayerTimeoutTime (60 s) counts down from its last keep-alive.
  Every new frame resets the countdowns; the frame's commands arriving turn the screen
  off and tell the others the new frame (DISCONNECTSCREENOFF), and the local votes
  lapse.
- Once a countdown is a third gone, a slot is voted out, or the screen has been up
  for NetworkDisconnectScreenNotifyTime (15 s), the peer reports its frame
  (DISCONNECTFRAME). A peer behind gets every kept frame's commands and counts from
  the ones ahead (`sendFrameDataToPlayer`; like the original's unsigned test, not
  before frame 65).
- A vote counts on the frame it was cast; every other connected player's vote, or a
  run-out countdown, drops the slot once all remaining peers report the same frame:
  the first remaining slot of the packet-router plan sends DISCONNECTPLAYER and a
  DESTROYPLAYER that executes as the dropped player's MSG_SELF_DESTRUCT(FALSE) a
  run-ahead later.
- The screen's Quit (`ConnectionManager::quitGame`) drops the local slot on every
  other peer at once.

## LAN lobby

`lan::Lan` is one client's LANAPI: the lobby, game setup and start before the lockstep
core takes over. It ports the LANAPI requests and handlers, their resend and timeout
rules, the LANAPICallbacks that change game state, GameInfo's options string and slot
rules, and LanGameOptionsMenu's StartPressed and slot choices:

- **Lobby** (`RequestLocations`, `LobbyAnnounce`, `GameAnnounce`): every 10 s a lobby
  client announces itself and a host its game; players and games unheard for 20 s
  drop out of the lists.
- **Create** (`RequestGameCreate`, LanGameOptionsMenuInit): the game's name is the
  host's IP and seed in hex plus its name, cut to 16 characters. The host's last map,
  cash, superweapon limit, faction and color come from its preferences, and free
  slots open up to the map's player count.
- **Join** (`handleRequestJoin`, OnGameJoin): the first open slot within the map's
  player count; a started game, a taken name or a full game are refused. The joiner
  then asks the host for its preferred faction, color and NAT.
- **Options** (OnGameOptions, `GameInfoToAsciiString`): a client asks for
  `Color=`, `PlayerTemplate=`, `StartPos=` or `Team=`. The host checks the value
  (colors and starts must be free), un-accepts everyone on a faction, start or team
  change, and resends the whole options string, which every client parses
  (`ParseAsciiStringToGameInfo`: all keys present, every index in range). A client
  missing from the host's slots is booted back to the lobby.
- **Start** (StartPressed): the host needs enough slots on the map, a human and
  enough teams (one team plays in sandbox mode). Once every human has accepted, open
  slots close and a 5-second countdown (`StartCountdownTimer`) ends in `GameStart`;
  otherwise a client's Start accepts.
- **Map availability** (OnHasMap, RequestHasMap, `WouldMapTransfer`): a player
  without the game's map says so; for a user map the lobby says it will transfer
  (GUI:PlayerNoMapWillTransfer), for an official one the host's Start names each
  unready player without it and nobody accepts. The host's map choice carries
  `GameInfo::setMap`'s contents mask (the map, TGA preview, map.ini, map.str,
  solo.ini, assetusage.txt, readme.txt).
- **Map transfer** (DoAnyMapTransfers, `doFileTransfer`): when human slots lack the
  map, the game starts only after the host announces and sends each masked file
  (`Peer::send_file_announce`, `send_file`) and every such slot reports 100 percent
  (`file_transfer_progress`); each file has two minutes. Files cross as wrapped
  chunks whose progress each receiver reports whenever it rises
  (NetCommandWrapperList, `processFileProgress`), a datagram's worth at a time; a
  whole file is a `Notice::File` the client writes into its user map folder.
- **Timeouts**: a join or leave waits 5 s; a host silent for 160 s leaves its
  clients' setups, and a player silent for 80 s is dropped from the host's.

`GameInfo::scenario` turns the agreed options into the skirmish scenario every peer
loads: slot `i` plays as player `i + 1`, and `skirmish.local` names this client's
player (`multiplayerIsLocal`). `GameInfo::network_players` gives `Peer::new` the human
slots. The messages travel as JSON over UDP on lobby port 8086 (`lan::Socket`), not
in the original's packet layout (D32). The game client's LAN screens are in
[GAME](GAME.md#game-shell).

## Desync check

Every CRC interval (GameInfo's default 100, capped at 100) each peer sends its logic
CRC as MSG_LOGIC_CRC. Like `GameLogic::getCRC`, this is the world checksum without the
ScriptEngine, whose `<Local Player>` conditions (a map's faction music, for example)
run differently on each client. The CRC executes a run-ahead later. A frame whose command
list holds the local CRC compares all connected players' CRCs
(`GameLogic::processCommandList`); too few or differing CRCs record one `Desync` (the
frame, the frame the CRCs were taken at, and each player's CRC), as
`Network::setSawCRCMismatch` does once. That frame also drops the open game-end
window and starts the end-game timer (`closeWindows(TRUE)`, `startEndGameTimer`), so
the game ends to the score screen under CRCMismatch.wnd.

## Delivery

`Peer::outgoing` and `Peer::receive` carry commands in numbered datagrams, each resent
until a cumulative acknowledgement, applied in order (the role of the original's acks
and resend requests, not their format). `Peer::exchange_udp` sends and drains one UDP
socket; packets go directly to each peer rather than through the packet router.

## Evidence

- Synthetic, source-derived unit tests in `network::tests`: execution frames, waiting
  for lost commands and slot order, CRC mismatch, run-ahead change, leaving, chat,
  a file sent to the one guest without it,
  votes, and a silent slot's frame relayed to the peer behind before the router drops
  it and destroys its player on one frame everywhere.
- `network::two_peers_in_one_process_keep_identical_checksums`: two human players'
  orders, each given on one peer, reach both worlds 30 frames later; 3,000 frames with
  equal checksums, exchanged and compared every frame.
- `network::a_forced_divergence_is_reported_as_a_desync`: an order queued in one world
  alone is reported by both peers with the first differing frame.
- `network::two_processes_over_udp_loopback_keep_identical_checksums`: the same match
  as two processes of the same build over UDP loopback.
- Synthetic, source-derived unit tests in `lan::tests`: the options string round
  trip, announce/join/preferences/accept/countdown/start, duplicate names, taken
  colors and kicks.
- `network::a_lan_lobby_starts_identical_worlds`: two LAN clients set up an El
  Scorcho game with a Hard AI, then start it; each loads its own world from the agreed
  options, controls its own player, and the logic CRCs agree for 600 frames.
- `network::a_silent_peer_times_out_and_self_destructs`: a chat crosses between two
  peers; then one goes silent, and the other shows the disconnect screen after 5 s,
  drops the slot after the 60 s timeout and destroys its player, who is defeated.

## Boundaries

- The disconnect screen has no ping servers or packet-router wait (commented out in
  the original).
- Several game clients on one machine each need their own `ip` in
  `artifacts/lan-options.json` (127.0.0.1 to 127.0.0.8, which the loopback lobby
  reaches in place of a broadcast) and their own working directory.
- The LAN lobby ports no serial or login checks, machine names, MOTD or the host's
  `m_lastHeard`-driven ping display.
- No packet-router relaying of ordinary traffic, frame resend requests, Targa
  compression in file transfers (COMPRESS_TARGAS) or NAT traversal; the run-ahead metrics come from the host.
- The two-process check runs one build; different build profiles rely on D37.
