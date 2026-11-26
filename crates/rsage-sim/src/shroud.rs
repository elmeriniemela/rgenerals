//! Per-player shroud on the partition cells (`PartitionCell` lookers and shrouders,
//! `PartitionManager::doShroudReveal` and the pending undo queue). Object looking lives
//! in `objects/shroud.rs`. See docs/PARTITION.md#shroud-and-fog.
use rsage_compat::numeric::{real_to_int_ceil, real_to_int_floor};
use std::collections::{BTreeMap, VecDeque};

/// `CellShroudStatus`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Clear,
    Fogged,
    Shrouded,
}

/// One `SightingInfo`: a reveal to undo (`m_data` is the frame it expires).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Sighting {
    pub center: [f32; 2],
    pub radius: f32,
    pub players: Vec<u32>,
    pub expires: u32,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Shroud {
    counts: [i32; 2],
    /// The partition's 1 / cell size and low corner (`worldToCell`, `worldToCellDist`).
    inv: f32,
    lo: [f32; 2],
    /// `m_shroudLevel[player]` per cell: (m_currentShroud, m_activeShroudLevel).
    levels: BTreeMap<u32, Vec<[i16; 2]>>,
    pending: VecDeque<Sighting>,
    /// GlobalData `UnlookPersistDuration` in frames.
    persist: u32,
}

/// `DiscreteCircle`: the (xStart, xEnd, y) scanlines of a cell circle, mirrored rows
/// included, in drawing order.
pub fn circle(cx: i32, cy: i32, radius: i32) -> Vec<(i32, i32, i32)> {
    let mut edges: Vec<(i32, i32, i32)> = vec![];
    let (mut x, mut y, mut d) = (0, radius, (1 - radius) << 1);
    while y >= 0 {
        edges.push((cx - x, cx + x, cy + y));
        if d + y > 0 {
            y -= 1;
            d -= (y << 1) - 1;
        }
        if x > d {
            x += 1;
            d += (x << 1) + 1;
        }
    }
    // removeDuplicates: keep the last line of each row.
    let mut i = 0;
    while i + 1 < edges.len() {
        if edges[i].2 == edges[i + 1].2 {
            edges.remove(i);
        } else {
            i += 1;
        }
    }
    let mut lines = vec![];
    for &(a, b, row) in &edges {
        lines.push((a, b, row));
        if row != cy {
            lines.push((a, b, 2 * cy - row));
        }
    }
    lines
}

impl Shroud {
    pub fn new(counts: [i32; 2], lo: [f32; 2], inv: f32, persist: u32) -> Self {
        Self {
            counts,
            inv,
            lo,
            levels: BTreeMap::new(),
            pending: VecDeque::new(),
            persist,
        }
    }
    /// The cell grid: counts, low corner and 1 / cell size.
    pub fn grid(&self) -> ([i32; 2], [f32; 2], f32) {
        (self.counts, self.lo, self.inv)
    }
    fn cells(&mut self, player: u32) -> &mut Vec<[i16; 2]> {
        let n = (self.counts[0] * self.counts[1]) as usize;
        self.levels.entry(player).or_insert_with(|| vec![[1, 0]; n])
    }
    /// worldToCell and worldToCellDist, as the partition computes them.
    fn to_cell(&self, p: [f32; 2]) -> [i32; 2] {
        std::array::from_fn(|i| real_to_int_floor((p[i] - self.lo[i]) * self.inv))
    }
    fn to_cell_dist(&self, d: f32) -> i32 {
        real_to_int_ceil(d * self.inv)
    }
    fn index(&self, c: [i32; 2]) -> Option<usize> {
        ((0..self.counts[0]).contains(&c[0]) && (0..self.counts[1]).contains(&c[1]))
            .then(|| (c[1] * self.counts[0] + c[0]) as usize)
    }
    /// `PartitionCell::getShroudStatusForPlayer`.
    pub fn status(&self, player: u32, c: [i32; 2]) -> Status {
        let Some(i) = self.index(c) else {
            return Status::Shrouded;
        };
        match self.levels.get(&player).map_or(1, |l| l[i][0]) {
            1 => Status::Shrouded,
            0 => Status::Fogged,
            _ => Status::Clear,
        }
    }
    /// `addLooker`: a 1 goes straight to -1, otherwise decrement.
    fn add_looker(&mut self, player: u32, i: usize) {
        let l = &mut self.cells(player)[i];
        l[0] = (l[0] - 1).min(-1);
    }
    /// `removeLooker`: a -1 goes up to min(1, active), otherwise increment.
    fn remove_looker(&mut self, player: u32, i: usize) {
        let l = &mut self.cells(player)[i];
        if l[0] == -1 {
            l[0] = l[1].min(1);
        } else {
            l[0] += 1;
        }
    }
    fn draw(&mut self, center: [f32; 2], radius: f32, players: &[u32], add: bool) {
        let c = self.to_cell(center);
        let r = self.to_cell_dist(radius).max(1);
        for (x1, x2, y) in circle(c[0], c[1], r) {
            if y < 0 || y >= self.counts[1] || x1 >= self.counts[0] || x2 < 0 {
                continue;
            }
            for &player in players {
                for x in x1.max(0)..=x2.min(self.counts[0] - 1) {
                    let i = (y * self.counts[0] + x) as usize;
                    if add {
                        self.add_looker(player, i);
                    } else {
                        self.remove_looker(player, i);
                    }
                }
            }
        }
    }
    /// `doShroudReveal`.
    pub fn reveal(&mut self, center: [f32; 2], radius: f32, players: &[u32]) {
        self.draw(center, radius, players, true);
    }
    /// `queueUndoShroudReveal`: undone UnlookPersistDuration frames later.
    pub fn queue_undo(&mut self, center: [f32; 2], radius: f32, players: Vec<u32>, now: u32) {
        self.pending.push_back(Sighting {
            center,
            radius,
            players,
            expires: now + self.persist,
        });
    }
    /// `processPendingUndoShroudRevealQueue` at the end of `PartitionManager::update`.
    pub fn process(&mut self, now: u32) {
        while self.pending.front().is_some_and(|s| s.expires < now) {
            let s = self.pending.pop_front().unwrap();
            self.draw(s.center, s.radius, &s.players, false);
        }
    }
    /// `revealMapForPlayer`: every cell looked at and released (passive shroud to fog).
    pub fn reveal_map(&mut self, player: u32) {
        let n = self.cells(player).len();
        for i in 0..n {
            self.add_looker(player, i);
            self.remove_looker(player, i);
        }
    }
    /// `revealMapForPlayerPermanently`: a looker on every cell that is never removed.
    pub fn reveal_map_permanently(&mut self, player: u32) {
        let n = self.cells(player).len();
        for i in 0..n {
            self.add_looker(player, i);
        }
    }
    pub fn hash_state(&self, words: &mut Vec<u32>) {
        for (&player, cells) in &self.levels {
            words.push(player);
            words.extend(
                cells
                    .iter()
                    .map(|l| (l[0] as u16 as u32) | ((l[1] as u16 as u32) << 16)),
            );
        }
        words.push(self.pending.len() as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looker_lifecycle_follows_partition_cell() {
        let mut s = Shroud::new([4, 4], [0.0, 0.0], 0.1, 30);
        assert_eq!(s.status(1, [1, 1]), Status::Shrouded);
        s.reveal([15.0, 15.0], 5.0, &[1]);
        s.reveal([15.0, 15.0], 5.0, &[1]);
        assert_eq!(s.status(1, [1, 1]), Status::Clear);
        assert_eq!(s.status(2, [1, 1]), Status::Shrouded);
        s.queue_undo([15.0, 15.0], 5.0, vec![1], 0);
        s.process(30);
        assert_eq!(s.status(1, [1, 1]), Status::Clear);
        s.process(31);
        assert_eq!(s.status(1, [1, 1]), Status::Clear);
        s.queue_undo([15.0, 15.0], 5.0, vec![1], 0);
        s.process(31);
        // The last looker leaves fog, since no shrouder is active.
        assert_eq!(s.status(1, [1, 1]), Status::Fogged);
        s.reveal_map(2);
        assert_eq!(s.status(2, [3, 3]), Status::Fogged);
    }

    #[test]
    fn discrete_circle_radius_one() {
        let rows: Vec<i32> = circle(5, 5, 1).iter().map(|l| l.2).collect();
        assert_eq!(rows, vec![6, 4, 5]);
    }
}
