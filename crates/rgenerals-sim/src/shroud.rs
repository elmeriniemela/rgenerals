//! Per-player shroud on the partition cells (`PartitionCell` lookers and shrouders,
//! `PartitionManager::doShroudReveal` and the pending undo queue). Object looking lives
//! in `objects/shroud.rs`. See docs/PARTITION.md#shroud-and-fog.
use rgenerals_compat::numeric::{real_to_int_ceil, real_to_int_floor};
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
    /// `addShrouder`: more active shroud, and an unlooked fogged cell shrouds again.
    fn add_shrouder(&mut self, player: u32, i: usize) {
        let l = &mut self.cells(player)[i];
        l[1] += 1;
        if l[0] == 0 {
            l[0] = 1;
        }
    }
    /// `removeShrouder`: less active shroud, which never changes what shows.
    fn remove_shrouder(&mut self, player: u32, i: usize) {
        self.cells(player)[i][1] -= 1;
    }
    fn draw(&mut self, center: [f32; 2], radius: f32, players: &[u32], add: bool) {
        self.draw_with(center, radius, players, |s, player, i| {
            if add {
                s.add_looker(player, i);
            } else {
                s.remove_looker(player, i);
            }
        });
    }
    /// A DiscreteCircle of cells at least one cell in radius, for each player.
    fn draw_with(
        &mut self,
        center: [f32; 2],
        radius: f32,
        players: &[u32],
        mut each: impl FnMut(&mut Self, u32, usize),
    ) {
        let c = self.to_cell(center);
        let r = self.to_cell_dist(radius).max(1);
        for (x1, x2, y) in circle(c[0], c[1], r) {
            if y < 0 || y >= self.counts[1] || x1 >= self.counts[0] || x2 < 0 {
                continue;
            }
            for &player in players {
                for x in x1.max(0)..=x2.min(self.counts[0] - 1) {
                    each(self, player, (y * self.counts[0] + x) as usize);
                }
            }
        }
    }
    /// `doShroudReveal`.
    pub fn reveal(&mut self, center: [f32; 2], radius: f32, players: &[u32]) {
        self.draw(center, radius, players, true);
    }
    /// `undoShroudReveal`.
    pub fn undo_reveal(&mut self, center: [f32; 2], radius: f32, players: &[u32]) {
        self.draw(center, radius, players, false);
    }
    /// `doShroudCover` then `undoShroudCover` (MAP_SHROUD_AT_WAYPOINT): unlooked cells
    /// return to shroud.
    pub fn cover_pulse(&mut self, center: [f32; 2], radius: f32, players: &[u32]) {
        self.draw_with(center, radius, players, Self::add_shrouder);
        self.draw_with(center, radius, players, Self::remove_shrouder);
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
    /// `processEntirePendingUndoShroudRevealQueue`.
    pub fn process_all(&mut self) {
        self.process(u32::MAX);
    }
    /// `setActiveBoundary`'s shroud carry-over onto a new cell grid with the same
    /// origin: the pending undos first; then, per player, a cell that was clear
    /// keeps a looker forever (`storeFoggedCells`/`restoreFoggedCells` with
    /// STORE_PERMANENTLY_REVEALED: what was in sight stays revealed), and a fogged
    /// one is looked at and released. A grid with fewer rows restores only the first
    /// player slot's rows (restoreFoggedCells returns from all players there).
    pub fn rebuild(&mut self, counts: [i32; 2], lo: [f32; 2], inv: f32, first: Option<u32>) {
        self.process_all();
        let [width, height] = self.counts;
        let old = std::mem::take(&mut self.levels);
        *self = Self::new(counts, lo, inv, self.persist);
        let shorter = height > counts[1];
        for (player, cells) in old {
            if shorter && Some(player) != first {
                continue;
            }
            for fog in [false, true] {
                for j in 0..height.min(counts[1]) {
                    for i in 0..width.min(counts[0]) {
                        let current = cells[(j * width + i) as usize][0];
                        let k = (j * counts[0] + i) as usize;
                        if fog && current == 0 {
                            self.add_looker(player, k);
                            self.remove_looker(player, k);
                        } else if !fog && current < 0 {
                            self.add_looker(player, k);
                        }
                    }
                }
            }
        }
    }
    /// `undoRevealMapForPlayerPermanently`: the pending undos first, then a looker
    /// off every cell (without a prior permanent reveal, owned sight can shroud).
    pub fn undo_reveal_map_permanently(&mut self, player: u32) {
        self.process_all();
        let n = self.cells(player).len();
        for i in 0..n {
            self.remove_looker(player, i);
        }
    }
    /// `shroudMapForPlayer`: the pending undos first, then a pulse of shroud on every
    /// cell, so whatever no one is looking at becomes shrouded again.
    pub fn shroud_map(&mut self, player: u32) {
        self.process_all();
        let n = self.cells(player).len();
        for i in 0..n {
            self.add_shrouder(player, i);
            self.remove_shrouder(player, i);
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

    /// Source-derived PartitionCell: a reveal pulse explores cells as fog, a shroud
    /// pulse returns unlooked cells to shroud but leaves looked ones clear, the
    /// permanent reveal's undo releases its lookers, and shrouding the map first
    /// processes every pending undo.
    #[test]
    fn script_reveal_and_shroud_pulses() {
        let mut s = Shroud::new([8, 8], [0.0, 0.0], 0.1, 30);
        let at = [35.0, 35.0];
        s.reveal(at, 10.0, &[1]);
        s.undo_reveal(at, 10.0, &[1]);
        assert_eq!(s.status(1, [3, 3]), Status::Fogged);
        assert_eq!(s.status(1, [7, 7]), Status::Shrouded);
        s.reveal([75.0, 75.0], 5.0, &[1]);
        s.cover_pulse(at, 50.0, &[1]);
        assert_eq!(s.status(1, [3, 3]), Status::Shrouded);
        assert_eq!(s.status(1, [7, 7]), Status::Clear);
        s.reveal_map_permanently(2);
        assert_eq!(s.status(2, [0, 0]), Status::Clear);
        s.undo_reveal_map_permanently(2);
        assert_eq!(s.status(2, [0, 0]), Status::Fogged);
        // The look at [7, 7] ends through the queue before the shroud pulse.
        s.queue_undo([75.0, 75.0], 5.0, vec![1], 0);
        s.shroud_map(1);
        assert_eq!(s.status(1, [7, 7]), Status::Shrouded);
    }

    /// Source-derived storeFoggedCells/restoreFoggedCells around setActiveBoundary:
    /// sight in progress becomes a permanent reveal, fog stays fog, new cells are
    /// shrouded, and a shorter grid keeps only the first player slot's rows.
    #[test]
    fn border_switch_carries_fog_and_sight_over() {
        let mut s = Shroud::new([4, 4], [0.0, 0.0], 0.1, 30);
        s.reveal([5.0, 5.0], 1.0, &[1, 2]);
        s.reveal([25.0, 5.0], 1.0, &[1]);
        s.undo_reveal([25.0, 5.0], 1.0, &[1]);
        s.queue_undo([5.0, 35.0], 1.0, vec![1], 0);
        s.rebuild([6, 6], [0.0, 0.0], 0.1, Some(0));
        assert_eq!(s.grid().0, [6, 6]);
        assert_eq!(s.status(1, [0, 0]), Status::Clear);
        assert_eq!(s.status(1, [2, 0]), Status::Fogged);
        assert_eq!(s.status(1, [3, 3]), Status::Shrouded);
        assert_eq!(s.status(1, [5, 5]), Status::Shrouded);
        // The carried-over sight is a looker of its own: a later look and its undo
        // leave the cell clear.
        s.reveal([5.0, 5.0], 1.0, &[1]);
        s.undo_reveal([5.0, 5.0], 1.0, &[1]);
        assert_eq!(s.status(1, [0, 0]), Status::Clear);
        s.rebuild([6, 2], [0.0, 0.0], 0.1, Some(2));
        assert_eq!(s.status(2, [0, 0]), Status::Clear);
        assert_eq!(s.status(1, [0, 0]), Status::Shrouded);
    }
}
