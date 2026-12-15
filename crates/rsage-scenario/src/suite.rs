//! Batch AI suites: stock skirmish AIs played headlessly over seeds and seat orders,
//! each game to its end (VictoryConditions' single remaining alliance) or a frame
//! limit, with aggregate results. A suite is a library call for tests and tools, not
//! a host batch mode (D30); it shares `load_value` and `World::step` with every
//! other client, so a game repeats exactly for the same suite.
use crate::{SkirmishDifficulty, World, load_value};
use rsage_assets::{Result, vfs::VirtualFileSystem};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// One AI seat: its PlayerTemplate, lobby difficulty and team (absent is solo).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SuiteSeat {
    pub template: String,
    #[serde(default)]
    pub difficulty: SkirmishDifficulty,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<i32>,
}

/// The games to play: every seed with every seat order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Suite {
    /// A skirmish map's path (`maps/<name>/<name>.map`).
    pub map: String,
    /// The lobby's starting cash.
    pub money: u32,
    pub seats: Vec<SuiteSeat>,
    pub seeds: Vec<u32>,
    /// Rotate the start positions: with it each seed plays once per rotation, seat
    /// *i* at start ((*i* + *r*) mod seats) + 1; without it seat *i* takes start
    /// *i* + 1.
    pub rotate_starts: bool,
    /// The frame a game still undecided stops at.
    pub frame_limit: u32,
}

/// One game's outcome.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameResult {
    pub seed: u32,
    /// Each seat's start position (1-based).
    pub starts: Vec<u32>,
    /// The seats still standing once one alliance remained; empty when the frame
    /// limit came first.
    pub winners: Vec<usize>,
    /// The frame the game was decided on, else the frame limit.
    pub frames: u32,
    /// The logic CRC at the end (`GameLogic::getCRC`).
    pub crc: u32,
    /// Each seat's ScoreKeeper score at the end.
    pub scores: Vec<i32>,
}

/// A suite's games in order and each seat's tally.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub games: Vec<GameResult>,
    /// Games each seat was among the winners of.
    pub wins: Vec<u32>,
    /// Games the frame limit stopped.
    pub undecided: u32,
}

impl Suite {
    /// The (seed, seat starts) of every game, in play order.
    pub fn games(&self) -> Vec<(u32, Vec<u32>)> {
        let n = self.seats.len() as u32;
        let rotations = if self.rotate_starts { n.max(1) } else { 1 };
        self.seeds
            .iter()
            .flat_map(|&seed| {
                (0..rotations).map(move |r| (seed, (0..n).map(|i| (i + r) % n + 1).collect()))
            })
            .collect()
    }
    /// The scenario of one game: seat *i* is AI player *i* + 1.
    pub fn scenario(&self, fingerprint: &str, seed: u32, starts: &[u32]) -> Value {
        let players: Vec<Value> = self
            .seats
            .iter()
            .zip(starts)
            .enumerate()
            .map(|(i, (seat, start))| {
                let mut slot = json!({
                    "player": i + 1,
                    "template": seat.template,
                    "start": start,
                    "ai": true,
                    "difficulty": seat.difficulty,
                });
                if let Some(team) = seat.team {
                    slot["team"] = team.into();
                }
                slot
            })
            .collect();
        json!({
            "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
            "content_fingerprint": fingerprint, "seed": seed, "tick_limit": self.frame_limit,
            "terrain": {"map": self.map, "active_boundary": 0},
            "map_objects": true,
            "skirmish": {"money": self.money, "players": players},
            "objects": [], "messages": [],
        })
    }
    /// Plays one game to its end or the frame limit.
    pub fn play_game(
        &self,
        vfs: &VirtualFileSystem,
        seed: u32,
        starts: &[u32],
    ) -> Result<GameResult> {
        let scenario = self.scenario(&vfs.fingerprint, seed, starts);
        let mut world: World = load_value(vfs, scenario)?.initial;
        let decided = |world: &World| {
            world
                .core()
                .victory_report()
                .and_then(|v| v.end_frame.map(|f| (f, v.winners)))
        };
        while world.tick() < self.frame_limit && decided(&world).is_none() {
            world.step(|_| {});
        }
        let core = world.core();
        let (frames, winners) = match decided(&world) {
            Some((frame, winners)) => (frame, winners.iter().map(|&p| p as usize - 1).collect()),
            None => (world.tick(), vec![]),
        };
        Ok(GameResult {
            seed,
            starts: starts.to_vec(),
            winners,
            frames,
            crc: world.logic_crc(),
            scores: (1..=self.seats.len() as u32)
                .map(|p| core.calculate_score(p))
                .collect(),
        })
    }
    /// Plays every game in order.
    pub fn play(&self, vfs: &VirtualFileSystem) -> Result<Report> {
        let mut report = Report {
            games: vec![],
            wins: vec![0; self.seats.len()],
            undecided: 0,
        };
        for (seed, starts) in self.games() {
            let game = self.play_game(vfs, seed, &starts)?;
            if game.winners.is_empty() {
                report.undecided += 1;
            }
            for &seat in &game.winners {
                report.wins[seat] += 1;
            }
            report.games.push(game);
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic: rotations give each seat every start once per seed.
    #[test]
    fn rotations_give_every_seat_every_start() {
        let seat = |t: &str| SuiteSeat {
            template: t.into(),
            difficulty: SkirmishDifficulty::Hard,
            team: None,
        };
        let suite = Suite {
            map: "maps/tournament desert/tournament desert.map".into(),
            money: 10000,
            seats: vec![
                seat("FactionAmerica"),
                seat("FactionChina"),
                seat("FactionGLA"),
            ],
            seeds: vec![5, 6],
            rotate_starts: true,
            frame_limit: 100,
        };
        let games = suite.games();
        assert_eq!(games.len(), 6);
        assert_eq!(games[0], (5, vec![1, 2, 3]));
        assert_eq!(games[1], (5, vec![2, 3, 1]));
        assert_eq!(games[2], (5, vec![3, 1, 2]));
        assert_eq!(games[3].0, 6);
        let scenario = suite.scenario("x", 6, &games[5].1);
        assert_eq!(scenario["seed"], 6);
        assert_eq!(scenario["skirmish"]["players"][2]["template"], "FactionGLA");
        assert_eq!(scenario["skirmish"]["players"][2]["start"], 2);
        assert_eq!(scenario["skirmish"]["players"][0]["difficulty"], "hard");
        let fixed = Suite {
            rotate_starts: false,
            ..suite
        };
        assert_eq!(fixed.games(), [(5, vec![1, 2, 3]), (6, vec![1, 2, 3])]);
    }
}
