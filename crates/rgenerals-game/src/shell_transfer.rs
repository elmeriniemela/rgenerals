//! DoAnyMapTransfers on MapTransferLoadScreen (FileTransfer.cpp, LoadScreen.cpp): before
//! a LAN game loads, the host sends a user map's files to the human players without
//! it over the game's own network peer, which the game then keeps.
use super::*;
use rgenerals_scenario::network::Notice;
use std::collections::VecDeque;

pub(super) const MAP_TRANSFER: &str = "MapTransferScreen.wnd:";
/// doFileTransfer's `timeoutPeriod` (ms), per file.
const TIMEOUT_MS: u64 = 2 * 60 * 1000;
/// doFileTransfer's `Sleep(500)` before the host announces a file.
const ANNOUNCE_DELAY_MS: u64 = 500;

/// One doFileTransfer.
struct Current {
    file: String,
    id: u16,
    announced: bool,
    sent: bool,
    started: u64,
}

/// DoAnyMapTransfers in progress.
pub(super) struct Transfer {
    pub network: crate::playback::Network,
    host: bool,
    /// The human slots without the map.
    mask: u32,
    /// The files still to go (FileTransfer's `Get*FromMap` paths), the map last.
    files: VecDeque<String>,
    current: Option<Current>,
    /// The user map folder received files are written to.
    user_dir: Option<PathBuf>,
    /// MapTransferLoadScreen's `m_playerLookup`: each slot's row.
    lookup: [Option<usize>; MAX_SLOTS],
    /// Each row's `processProgress` (percent, MapTransfer state label).
    pub progress: [(i32, &'static str); MAX_SLOTS],
    /// `setCurrentFilename`'s file and `processTimeout`'s seconds.
    pub file: String,
    pub seconds_left: u64,
}

impl Transfer {
    /// DoAnyMapTransfers' setup for `game`'s human slots in `mask`, the files its
    /// contents mask names.
    pub(super) fn new(
        network: crate::playback::Network,
        game: &rgenerals_scenario::lan::GameInfo,
        mask: u32,
        user_dir: Option<PathBuf>,
    ) -> Self {
        let map = MapInfo {
            key: game.map.replace('/', "\\"),
            display: String::new(),
            players: 0,
            multiplayer: true,
            official: false,
            extent: [0.0; 4],
            starts: vec![],
            techs: vec![],
            supplies: vec![],
            contents: game.map_mask,
        };
        let files = (map.files().into_iter())
            .filter(|&(bit, _)| bit == 1 || game.map_mask & bit != 0)
            .map(|(_, f)| f.to_lowercase())
            .collect();
        let mut lookup = [None; MAX_SLOTS];
        let humans = (0..MAX_SLOTS).filter(|&i| game.slots[i].human());
        for (row, i) in humans.enumerate() {
            lookup[i] = Some(row);
        }
        Self {
            network,
            host: game.am_i_host(),
            mask,
            files,
            current: None,
            user_dir,
            lookup,
            progress: [(0, ""); MAX_SLOTS],
            file: String::new(),
            seconds_left: TIMEOUT_MS / 1000,
        }
    }
    /// The user map folder as a file system (the files to send, the paths received).
    fn user_vfs(&self) -> VirtualFileSystem {
        let mut vfs = VirtualFileSystem::empty();
        if let Some(dir) = &self.user_dir {
            vfs.set_user_maps(dir.clone());
        }
        vfs
    }
    /// `processProgress`: a slot's row shows the percent and state.
    fn show(&mut self, slot: usize, percent: i32, state: &'static str) {
        if let Some(row) = self.lookup[slot] {
            self.progress[row] = (percent, state);
        }
    }
    /// `processFile`'s write: a received map file into the user map folder, under
    /// `user/maps/<folder>/<file>` only.
    fn write(&self, file: &str, data: &[u8]) {
        let Ok(path) = rgenerals_assets::normalize_path(file) else {
            return;
        };
        let parts: Vec<&str> = path.split('/').collect();
        let (Some(dir), ["user", "maps", folder, name]) = (&self.user_dir, &parts[..]) else {
            return;
        };
        let folder = dir.join(folder);
        let written =
            std::fs::create_dir_all(&folder).and_then(|_| std::fs::write(folder.join(name), data));
        if let Err(error) = written {
            crate::report!("Map transfer: {file}: {error}");
        }
    }
    /// One pass of doFileTransfer's loop at host time `now` (ms): the network
    /// exchanged, a received file written, the host's announce and send, then every
    /// slot's progress. `Some(true)` once every file is done, `Some(false)` when one
    /// times out.
    pub(super) fn step(&mut self, now: u64) -> Option<bool> {
        self.network.exchange();
        for notice in self.network.peer.take_notices() {
            if let Notice::File { file, data } = notice {
                self.write(&file, &data);
            }
        }
        loop {
            let Some(current) = &mut self.current else {
                let Some(file) = self.files.pop_front() else {
                    // The last progress goes out now; the game's network resends it.
                    self.network.exchange();
                    return Some(true);
                };
                self.file = file.clone();
                self.seconds_left = TIMEOUT_MS / 1000;
                self.current = Some(Current {
                    file,
                    id: 0,
                    announced: !self.host,
                    sent: !self.host,
                    started: now,
                });
                continue;
            };
            if !current.announced {
                if now < current.started + ANNOUNCE_DELAY_MS {
                    return None;
                }
                // sendFileAnnounce: nothing goes for a file the host cannot open.
                current.announced = true;
                let file = current.file.clone();
                if self.user_vfs().source(&file).is_ok_and(|s| s.size > 0) {
                    let id = self.network.peer.send_file_announce(&file, self.mask);
                    if let Some(c) = &mut self.current {
                        c.id = id;
                    }
                } else {
                    crate::report!("Not sending file '{file}' to {:X}", self.mask);
                }
            }
            let current = self.current.as_ref()?;
            let (file, id, started) = (current.file.clone(), current.id, current.started);
            if !current.sent && self.network.peer.settled() {
                if let Some(data) = self.user_vfs().read(&file).ok().filter(|d| !d.is_empty()) {
                    self.network.peer.send_file(&data, self.mask, id);
                }
                if let Some(c) = &mut self.current {
                    c.sent = true;
                }
            }
            let mut percent = 100;
            let mask = self.mask;
            for slot in (1..MAX_SLOTS).filter(|s| mask & (1 << s) != 0) {
                let p = self.network.peer.file_transfer_progress(slot, &file);
                percent = percent.min(p);
                let state = match p {
                    0 => "MapTransfer:Preparing",
                    100 => "MapTransfer:Done",
                    _ => "MapTransfer:Recieving",
                };
                self.show(slot, p, state);
            }
            if percent == 100 {
                self.show(0, percent, "MapTransfer:Done");
                self.current = None;
                continue;
            }
            let state = if percent == 0 {
                "MapTransfer:Preparing"
            } else {
                "MapTransfer:Sending"
            };
            self.show(0, percent, state);
            if now > started + TIMEOUT_MS {
                return Some(false);
            }
            self.seconds_left = (started + TIMEOUT_MS - now) / 1000;
            return None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rgenerals_scenario::lan::{GameInfo, SlotState};

    /// Source-derived (DoAnyMapTransfers, doFileTransfer, sendFileAnnounce,
    /// processFile) over UDP loopback: the host sends the guest the files its
    /// contents mask names, preview and map.str before the map, and both finish with
    /// the guest's copies equal to the host's.
    #[test]
    fn host_sends_a_user_map_to_the_guest() {
        let root = PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../target/map-transfer-test"
        ));
        let _ = std::fs::remove_dir_all(&root);
        let (host_dir, guest_dir) = (root.join("host"), root.join("guest"));
        std::fs::create_dir_all(host_dir.join("Mine")).unwrap();
        std::fs::create_dir_all(&guest_dir).unwrap();
        let map: Vec<u8> = (0..50_000u32).map(|i| (i * 13 % 253) as u8).collect();
        let files = [
            ("Mine.map", map),
            ("Mine.tga", vec![7; 3000]),
            ("map.str", b"MAP:Mine\n\"Mine\"\nEND\n".to_vec()),
        ];
        for (name, data) in &files {
            std::fs::write(host_dir.join("Mine").join(name), data).unwrap();
        }
        let (host_ip, guest_ip) = (0x7f00_0001, 0x7f00_0002);
        let game = |local| {
            let mut g = GameInfo::new(local, 10_000);
            g.enter_game(1);
            g.slots[0].set_state(SlotState::Player, "Host", host_ip);
            g.slots[1].set_state(SlotState::Player, "Guest", guest_ip);
            g.slots[1].has_map = false;
            g.map = "user/maps/mine/mine.map".into();
            g.map_mask = 1 | 2 | 8;
            g
        };
        let (host_game, guest_game) = (game(host_ip), game(guest_ip));
        let start = |game: &GameInfo, addresses| NetworkStart {
            local: game.local_slot().unwrap(),
            players: game.network_players(),
            addresses,
            bind: "127.0.0.1:0".parse().unwrap(),
            crc_interval: 100,
        };
        let host_net =
            crate::playback::Network::new(&start(&host_game, vec![None; MAX_SLOTS])).unwrap();
        let mut to_host = vec![None; MAX_SLOTS];
        to_host[0] = Some(host_net.local_addr());
        let guest_net = crate::playback::Network::new(&start(&guest_game, to_host)).unwrap();
        let mut host = Transfer::new(host_net, &host_game, 0b10, Some(host_dir.clone()));
        let mut guest = Transfer::new(guest_net, &guest_game, 0b10, Some(guest_dir.clone()));
        let (mut host_done, mut guest_done) = (None, None);
        for frame in 0..3000u64 {
            let now = frame * 33;
            // A finished peer's network carries on (the load, then the game).
            for (done, t) in [(&mut host_done, &mut host), (&mut guest_done, &mut guest)] {
                match done {
                    Some(_) => t.network.exchange(),
                    None => *done = t.step(now),
                }
            }
            if host_done.is_some() && guest_done.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!((host_done, guest_done), (Some(true), Some(true)));
        for (name, data) in &files {
            let got = std::fs::read(guest_dir.join("mine").join(name.to_lowercase())).unwrap();
            assert!(&got == data, "{name}");
        }
        assert_eq!(host.progress[0], (100, "MapTransfer:Done"));
        assert_eq!(guest.progress[1], (100, "MapTransfer:Done"));
    }
}
