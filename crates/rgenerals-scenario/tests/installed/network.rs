//! The lockstep network core: two rgenerals peers play one Tournament Desert match, each
//! peer's orders reaching both worlds through the frame-delayed command exchange.
//! Skips without the local game data.
use crate::common::vfs;
use rgenerals_scenario::World;
use rgenerals_scenario::network::{DISCONNECT_TIME, Notice, PLAYER_TIMEOUT_TIME, Packet, Peer};
use rgenerals_sim::objects::{Message, MessageRecord};
use serde_json::{Value, json};
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

const UNTIL: u32 = 3000;
const PEER_ENV: &str = "RGENERALS_NETWORK_PEER";

/// Two human USA players, each with a few placed units next to their bases.
fn world() -> Option<World> {
    let vfs = vfs()?;
    let aim = json!({"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false});
    let unit = |id: u32, player: u32, unit: &str, [x, y, z]: [f32; 3]| json!({"id": id, "player": player, "unit": unit, "position": [x, y, z], "aim_inputs": aim, "module_tags": null});
    let scenario = json!({
        "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "seed": 7, "tick_limit": UNTIL,
        "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            unit(900, 1, "AmericaTankCrusader", [1100.0, 800.0, 40.0]),
            unit(901, 1, "AmericaTankCrusader", [1140.0, 800.0, 40.0]),
            unit(902, 1, "AmericaVehicleDozer", [1100.0, 700.0, 40.0]),
            unit(903, 1, "AmericaWarFactory", [1350.0, 600.0, 40.0]),
            unit(950, 2, "AmericaTankCrusader", [1100.0, 1900.0, 40.0]),
            unit(951, 2, "AmericaTankCrusader", [1140.0, 1900.0, 40.0]),
            unit(952, 2, "AmericaVehicleDozer", [1100.0, 2000.0, 40.0]),
            unit(953, 2, "AmericaWarFactory", [1350.0, 2150.0, 40.0]),
        ],
        "messages": [],
    });
    Some(
        rgenerals_scenario::load_value(vfs, scenario)
            .unwrap()
            .initial,
    )
}

/// The orders slot `slot`'s player gives, by the frame it gives them on.
fn orders(slot: usize) -> Vec<(u32, Message)> {
    let (base, target, site) = match slot {
        0 => (900, [1100.0, 1900.0, 40.0], [1200.0, 450.0, 40.0]),
        _ => (950, [1100.0, 800.0, 40.0], [900.0, 2150.0, 40.0]),
    };
    [
        (1, json!({"type": "create_selected_group", "new_group": true, "objects": [base, base + 1]})),
        (2, json!({"type": "do_attack_move_to", "position": target})),
        (5, json!({"type": "create_selected_group", "new_group": true, "objects": [base + 2]})),
        (6, json!({"type": "dozer_construct", "unit": "AmericaPowerPlant", "position": site, "angle": 0.0})),
        (10, json!({"type": "create_selected_group", "new_group": true, "objects": [base + 3]})),
        (11, json!({"type": "queue_unit_create", "unit": "AmericaTankCrusader", "production_id": 1})),
        (900, json!({"type": "queue_unit_create", "unit": "AmericaVehicleHumvee", "production_id": 2})),
    ]
    .into_iter()
    .map(|(tick, message): (u32, Value)| (tick, serde_json::from_value(message).unwrap()))
    .collect()
}

/// One peer's host loop state: its world, the orders not yet given and the
/// checksum after each frame.
struct Host {
    peer: Peer,
    world: World,
    orders: Vec<(u32, Message)>,
    sums: Vec<u32>,
    /// The host clock (ms), a 30 Hz pass per update.
    now: u64,
}
impl Host {
    fn new(slot: usize, world: World) -> Self {
        let mut orders = orders(slot);
        orders.reverse();
        Self {
            peer: Peer::new(slot, vec![Some(1), Some(2)], 1, 30),
            world,
            orders,
            sums: vec![],
            now: 0,
        }
    }
    fn done(&self) -> bool {
        self.world.tick() >= UNTIL
    }
    /// Gives the orders due this frame, then runs the frame once every command is in.
    fn update(&mut self) {
        if self.done() {
            return;
        }
        while self
            .orders
            .last()
            .is_some_and(|(t, _)| *t <= self.world.tick())
        {
            let (_, message) = self.orders.pop().unwrap();
            self.peer.send(self.world.tick(), message);
        }
        self.now += 33;
        if self.peer.update(&mut self.world, self.now, |_| {}) {
            self.sums.push(self.world.logic_crc());
        }
    }
}

/// Plays both peers in one process, delivering every datagram at once, until both
/// reach `until` or `diverge` returns true.
fn play_in_process(hosts: &mut [Host; 2], mut before: impl FnMut(&mut [Host; 2]), until: u32) {
    let mut passes = 0;
    while hosts.iter().any(|h| h.world.tick() < until) {
        before(hosts);
        for host in hosts.iter_mut() {
            if host.world.tick() < until {
                host.update();
            }
        }
        for from in 0..2 {
            for (to, packet) in hosts[from].peer.outgoing() {
                let packet = Packet::decode(&packet.encode()).unwrap();
                hosts[to].peer.receive(packet);
            }
        }
        passes += 1;
        assert!(
            passes < 4 * until,
            "the peers stalled at {}",
            hosts[0].world.tick()
        );
    }
}

/// Source-derived (Network, ConnectionManager, FrameData): each player's orders,
/// given on one peer only, reach both worlds 30 frames (the starting run-ahead)
/// later in the same order, and the worlds agree on every frame's checksum, which
/// each peer also exchanges and compares every frame (MSG_LOGIC_CRC, interval 1).
#[test]
fn two_peers_in_one_process_keep_identical_checksums() {
    let (Some(a), Some(b)) = (world(), world()) else {
        return;
    };
    let mut hosts = [Host::new(0, a), Host::new(1, b)];
    play_in_process(&mut hosts, |_| {}, UNTIL);
    let [a, b] = &hosts;
    assert_eq!(a.sums.len(), UNTIL as usize);
    assert!(a.sums == b.sums, "the peers' checksums differ");
    assert!(a.peer.desync().is_none() && b.peer.desync().is_none());
    let messages = a.world.core().messages();
    assert_eq!(messages, b.world.core().messages());
    let given: Vec<(u32, u32)> = (0..2)
        .flat_map(|slot| {
            orders(slot)
                .into_iter()
                .map(move |(t, _)| (t + 30, slot as u32 + 1))
        })
        .collect();
    let mut played: Vec<(u32, u32)> = messages.iter().map(|m| (m.tick, m.player)).collect();
    let mut given = given;
    given.sort();
    played.sort();
    assert_eq!(played, given);
    // Both players' orders took effect: each dozer built a power plant and each war
    // factory its first Crusader.
    let core = a.world.core();
    for player in [1, 2] {
        let count = |unit: &str| {
            core.objects()
                .filter(|o| o.actor.player == player && core.templates()[o.template].name == unit)
                .count()
        };
        assert_eq!(count("AmericaPowerPlant"), 1, "player {player}");
        assert!(count("AmericaVehicleHumvee") == 1, "player {player}");
    }
}

/// Source-derived (GameLogic::processCommandList, Network::setSawCRCMismatch): an
/// order queued on one peer's world alone makes the worlds diverge; both peers report
/// the desync with the first frame whose checksums differ, when the CRCs taken then
/// execute a run-ahead later.
#[test]
fn a_forced_divergence_is_reported_as_a_desync() {
    let (Some(a), Some(b)) = (world(), world()) else {
        return;
    };
    let mut hosts = [Host::new(0, a), Host::new(1, b)];
    let mut forced = false;
    let force = |hosts: &mut [Host; 2]| {
        if !forced && hosts[1].world.tick() == 200 {
            let message = serde_json::from_value(
                json!({"type": "create_selected_group", "new_group": true, "objects": [952]}),
            )
            .unwrap();
            let record = MessageRecord {
                tick: 200,
                player: 2,
                message,
            };
            hosts[1].world.core_mut().queue_message(record).unwrap();
            forced = true;
        }
    };
    play_in_process(&mut hosts, force, 300);
    let first = (0..300)
        .find(|&i| hosts[0].sums[i] != hosts[1].sums[i])
        .expect("the worlds diverge") as u32
        + 1;
    assert_eq!(first, 201);
    for host in &hosts {
        let desync = host.peer.desync().expect("a desync is reported");
        assert_eq!((desync.crc_frame, desync.frame), (first, first + 30));
        assert_eq!(desync.crcs.len(), 2);
    }
}

/// Plays one peer of the two-process match over UDP loopback, learning the other
/// peer's address from its first datagram when `other` is None.
fn play_over_udp(slot: usize, socket: &UdpSocket, other: Option<SocketAddr>) -> Vec<u32> {
    let mut host = Host::new(slot, world().unwrap());
    let mut addresses = [None, None];
    addresses[1 - slot] = other;
    socket
        .set_read_timeout(Some(Duration::from_millis(1)))
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(600);
    while !host.done() {
        host.update();
        host.peer.exchange_udp(socket, &mut addresses).unwrap();
        assert!(
            Instant::now() < deadline,
            "slot {slot} stalled at {}",
            host.world.tick()
        );
    }
    // Stay until the other peer has every command it needs.
    let linger = Instant::now() + Duration::from_secs(5);
    while !host.peer.settled() && Instant::now() < linger {
        host.peer.exchange_udp(socket, &mut addresses).unwrap();
    }
    assert!(host.peer.desync().is_none(), "{:?}", host.peer.desync());
    host.sums
}

/// Source-derived, local integration: the same match as two processes over UDP
/// loopback (this test binary runs itself again as the second peer). Each peer
/// checks the other's CRC every frame, and the per-frame checksum lists agree.
#[test]
fn two_processes_over_udp_loopback_keep_identical_checksums() {
    if let Ok(port) = std::env::var(PEER_ENV) {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let other = format!("127.0.0.1:{port}").parse().unwrap();
        let sums = play_over_udp(1, &socket, Some(other));
        println!(
            "rgenerals-network-sums {}",
            serde_json::to_string(&sums).unwrap()
        );
        return;
    }
    if vfs().is_none() {
        return;
    }
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port();
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "network::two_processes_over_udp_loopback_keep_identical_checksums",
            "--exact",
            "--nocapture",
        ])
        .env(PEER_ENV, port.to_string())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let sums = play_over_udp(0, &socket, None);
    let output = child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "the second peer failed:\n{text}");
    let line = text
        .lines()
        .find_map(|l| l.strip_prefix("rgenerals-network-sums "))
        .expect("the second peer reports its checksums");
    let other: Vec<u32> = serde_json::from_str(line).unwrap();
    assert_eq!(sums.len(), UNTIL as usize);
    assert!(sums == other, "the processes' checksums differ");
}

/// Source-derived (LANAPI, LANAPICallbacks, LanGameOptionsMenu's StartPressed,
/// GameInfoToAsciiString): a host creates an El Scorcho game, adds a Hard AI
/// and picks China; a second client sees it announced, joins with its preferred
/// faction and color and accepts; the host's countdown starts both. The agreed
/// options start identical worlds, each controlling its own player, which keep
/// identical logic CRCs under the lockstep core (GameLogic::getCRC leaves out the
/// ScriptEngine, whose `<Local Player>` scripts differ per client).
#[test]
fn a_lan_lobby_starts_identical_worlds() {
    use rgenerals_scenario::lan::{Choice, Event, Lan, Limits, SlotState};
    let Some(vfs) = vfs() else {
        return;
    };
    let store = rgenerals_scenario::templates::Store::new(vfs).unwrap();
    let factions: Vec<String> = store.factions().into_iter().map(|f| f.name).collect();
    let limits = Limits {
        colors: store.multiplayer_colors().len() as i32,
        templates: factions.len() as i32,
    };
    let map = "maps/el scorcho/el scorcho.map";
    // The map cache's player count: its `Player_N_Start` waypoints.
    let waypoints = rgenerals_scenario::map_objects::waypoints(vfs, map).unwrap();
    let starts = (1..=8)
        .take_while(|i| waypoints.contains_key(&format!("Player_{i}_Start")))
        .count();
    assert!(starts >= 3, "{starts} starts");
    let faction = |name: &str| factions.iter().position(|f| f == name).unwrap() as i32;
    let mut lans = [Lan::new("Alice", 1, limits), Lan::new("Bob", 2, limits)];
    for lan in &mut lans {
        lan.maps.insert(map.into(), starts);
        lan.prefs.map = map.into();
    }
    lans[1].prefs.template = faction("FactionGLA");
    lans[1].prefs.color = 2;
    let deliver = |lans: &mut [Lan; 2]| {
        for _ in 0..20 {
            for from in 0..2 {
                for (to, message) in std::mem::take(&mut lans[from].outbox) {
                    let message =
                        rgenerals_scenario::lan::Message::decode(&message.encode()).unwrap();
                    if to.is_none_or(|ip| ip == 2 - from as u32) {
                        lans[1 - from].receive(from as u32 + 1, message);
                    }
                }
            }
        }
    };
    lans[0].update(20_000);
    lans[0].request_game_create("", false);
    lans[0].set_slot_state(2, SlotState::HardAi);
    lans[0].select(0, Choice::PlayerTemplate, faction("FactionChina"));
    lans[0].select(2, Choice::StartPos, 2);
    lans[1].request_locations();
    deliver(&mut lans);
    lans[1].request_game_join(Some(0), 0);
    deliver(&mut lans);
    lans[1].start_pressed();
    deliver(&mut lans);
    lans[0].start_pressed();
    for t in 1..=6 {
        for lan in &mut lans {
            lan.update(20_000 + t * 1001);
        }
        deliver(&mut lans);
    }
    let games: Vec<_> = lans.iter().map(|l| l.game().unwrap().clone()).collect();
    for (lan, game) in lans.iter().zip(&games) {
        assert!(
            lan.events.contains(&Event::GameStart),
            "{} started",
            lan.name
        );
        assert!(game.in_progress);
    }
    assert_eq!(games[0].to_options(), games[1].to_options());
    let slots = &games[0].slots;
    assert_eq!(
        (slots[1].name.as_str(), slots[1].template, slots[1].color),
        ("Bob", faction("FactionGLA"), 2)
    );
    assert_eq!((slots[2].state, slots[2].start), (SlotState::HardAi, 2));
    assert_eq!(
        slots[3].state,
        SlotState::Closed,
        "open slots close at the start"
    );
    let worlds: Vec<World> = games
        .iter()
        .map(|g| {
            let scenario = g.scenario(&factions);
            rgenerals_scenario::load_value(vfs, scenario)
                .unwrap()
                .initial
        })
        .collect();
    let locals: Vec<_> = worlds
        .iter()
        .map(|w| w.core().players().unwrap().local)
        .collect();
    assert_eq!(locals, [Some(1), Some(2)]);
    let mut worlds = worlds.into_iter();
    let mut hosts = [0, 1].map(|slot| Host {
        peer: Peer::new(slot, games[slot].network_players(), 1, 30),
        world: worlds.next().unwrap(),
        orders: vec![],
        sums: vec![],
        now: 0,
    });
    play_in_process(&mut hosts, |_| {}, 600);
    let [a, b] = &hosts;
    assert_eq!(a.sums.len(), 600);
    assert!(a.sums == b.sums, "the peers' logic CRCs differ");
    assert!(a.peer.desync().is_none() && b.peer.desync().is_none());
    // The map's `<Local Player>` scripts (its faction music) ran for each client's
    // own player, outside the logic CRC.
    assert_ne!(a.world.checksum(), b.world.checksum());
    let core = a.world.core();
    let side = |player: u32| core.players().unwrap().player(player).unwrap().side.clone();
    assert_eq!((side(1).as_str(), side(2).as_str()), ("China", "GLA"));
}

/// Source-derived (ConnectionManager::sendChat/processChat, DisconnectManager,
/// processDestroyPlayerCommand): a chat from slot 1 reaches slot 0 with its mask;
/// then slot 1 goes silent. Slot 0 stalls, shows the disconnect screen after
/// NetworkDisconnectTime, drops slot 1 once its NetworkPlayerTimeoutTime runs out
/// and, as the packet router, self-destructs its player, who is defeated.
#[test]
fn a_silent_peer_times_out_and_self_destructs() {
    let (Some(a), Some(b)) = (world(), world()) else {
        return;
    };
    let mut hosts = [Host::new(0, a), Host::new(1, b)];
    play_in_process(&mut hosts, |_| {}, 120);
    hosts[1].peer.send_chat("gl hf".into(), 0b11);
    let packets = hosts[1].peer.outgoing();
    for (_, packet) in packets {
        hosts[0]
            .peer
            .receive(Packet::decode(&packet.encode()).unwrap());
    }
    let chat = Notice::Chat {
        from: 1,
        text: "gl hf".into(),
        mask: 0b11,
    };
    assert_eq!(hosts[0].peer.take_notices(), [chat]);
    // Slot 1 stops; slot 0 runs on to the frames its commands already announced.
    let [host, _] = &mut hosts;
    let stalled = loop {
        let tick = host.world.tick();
        host.update();
        if host.world.tick() == tick {
            break tick;
        }
    };
    let start = host.now;
    while host.now < start + DISCONNECT_TIME {
        host.update();
    }
    assert!(host.peer.disconnect_screen() && host.peer.connected(1));
    assert_eq!(host.world.tick(), stalled);
    let left = host.peer.timeout_left(1);
    assert!(left > PLAYER_TIMEOUT_TIME - 200 && left <= PLAYER_TIMEOUT_TIME);
    while host.peer.connected(1) {
        host.update();
        assert!(host.now < start + DISCONNECT_TIME + PLAYER_TIMEOUT_TIME + 1000);
    }
    assert_eq!(host.peer.take_notices(), [Notice::Left { slot: 1 }]);
    // The destroy command executes a run-ahead later; the player then falls.
    while host.world.tick() < stalled + 100 {
        host.update();
    }
    assert!(!host.peer.disconnect_screen());
    let core = host.world.core();
    let destroyed = core
        .messages()
        .iter()
        .filter(|m| m.player == 2 && m.message == Message::SelfDestruct { transfer: false })
        .count();
    assert_eq!(destroyed, 1);
    assert!(core.player_defeated(2) && !core.player_defeated(1));
}

/// Source-derived MSG_PLACE_BEACON in a LAN game: each player places its
/// PlayerTemplate's beacon until MultiplayerSettings' MaxBeaconsPerPlayer, the next
/// is refused as too many; the other player may still place its own.
#[test]
fn lan_beacons_stop_at_the_limit() {
    let Some(vfs) = crate::common::vfs() else {
        return;
    };
    let mut messages = vec![];
    for i in 0..4 {
        messages.push(serde_json::json!([
            5 + i,
            1,
            {"type": "place_beacon", "position": [400.0 + 50.0 * i as f32, 400.0, 0.0]}
        ]));
    }
    let scenario = serde_json::json!({
        "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "seed": 1, "tick_limit": 100,
        "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
        "map_objects": true,
        "skirmish": {"money": 10000, "network": true, "local": 1, "players": [
            {"player": 1, "name": "A", "template": "FactionAmerica", "start": 1},
            {"player": 2, "name": "B", "template": "FactionChina", "start": 2}]},
        "objects": [], "messages": messages,
    });
    let mut world = rgenerals_scenario::load_value(vfs, scenario)
        .unwrap()
        .initial;
    let mut refused = 0;
    while world.tick() < 12 {
        world.step(|_| {});
        refused += (world.core().notices().iter())
            .filter(|n| {
                matches!(
                    n,
                    rgenerals_sim::objects::Notice::BeaconRefused { too_many: true, .. }
                )
            })
            .count();
    }
    let core = world.core();
    let max = core.players().unwrap().max_beacons;
    assert!(max > 0 && max < 4, "{max}");
    assert_eq!(core.beacon_count(1), max);
    assert_eq!(refused, 4 - max as usize);
    assert!(!core.beacon_allowed(1));
    assert!(core.beacon_allowed(2));
}
