//! The local player's ghost objects (`W3DGhostObject` and
//! `PartitionData::getShroudedStatus`): a fogged structure the player has seen keeps
//! drawing as it was when it fogged, even after it is gone. See docs/GAME.md#playing.
use rgenerals_sim::objects::{Object, World};
use rgenerals_sim::shroud::{Shroud, Status as Cell};
use std::collections::BTreeMap;

/// `ObjectShroudStatus` without the invalid states.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Status {
    Clear,
    Partial,
    Fogged,
    Shrouded,
}
/// No house color: HOUSECOLOR meshes keep their material (color 0 in the original).
pub const NO_HOUSE: [f32; 3] = [-1.0; 3];
/// What a ghost draws: the presentation inputs frozen when its object fogged.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Snapshot {
    pub draws: Vec<crate::terrain::FrozenDraw>,
    pub key: String,
    pub position: [f32; 3],
    pub transform: rgenerals_sim::matrix::Matrix,
    pub health: f32,
    pub max_health: f32,
    /// How far a rising construction site is sunk.
    pub sink: f32,
    pub color: [f32; 3],
    /// The owner's house color; negative keeps the material.
    pub house: [f32; 3],
}
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct Entry {
    /// `m_everSeenByPlayer`.
    ever_seen: bool,
    /// `m_shroudednessPrevious`.
    previous: Option<Status>,
    snapshot: Option<Snapshot>,
    /// The partition cells the object last touched, for its orphaned ghost.
    cells: Vec<[i32; 2]>,
}
/// CHUNK_GhostObject: a save keeps every entry, its snapshots without their posed
/// vertices.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Memory {
    local: Option<u32>,
    tick: u32,
    entries: BTreeMap<u32, Entry>,
    /// Counts the changes to the set of snapshots, so drawing can skip comparing them.
    #[serde(skip)]
    revision: u64,
}

/// The cell-count part of `getShroudedStatus`.
fn cell_status(shroud: &Shroud, player: u32, cells: &[[i32; 2]]) -> Status {
    let count = |s: Cell| {
        cells
            .iter()
            .filter(|&&c| shroud.status(player, c) == s)
            .count()
    };
    let (shrouded, fogged) = (count(Cell::Shrouded), count(Cell::Fogged));
    if cells.is_empty() || shrouded == cells.len() {
        Status::Shrouded
    } else if shrouded + fogged == cells.len() {
        Status::Fogged
    } else if shrouded == 0 && fogged == 0 {
        Status::Clear
    } else {
        Status::Partial
    }
}
/// `PartitionData::attachToObject`: only immobile objects with something to draw.
pub fn ghosted(core: &World, o: &Object) -> bool {
    let t = &core.templates()[o.template];
    t.is_kind_of("IMMOBILE") && t.draw.is_some()
}

impl Entry {
    /// `getShroudedStatus` of an object from its cells' status; whether its snapshot
    /// changed.
    fn observe(
        &mut self,
        raw: Status,
        neutral: bool,
        mine: bool,
        take: impl FnOnce() -> Snapshot,
    ) -> bool {
        let mut status = raw;
        let mut changed = false;
        match raw {
            Status::Shrouded => {
                self.ever_seen = false;
                changed = self.snapshot.take().is_some();
            }
            Status::Fogged => {
                // A neutral structure stays fogged; any other only once seen, and a
                // fogged mine is always shrouded.
                if !neutral && (!self.ever_seen || mine) {
                    status = Status::Shrouded;
                }
                if status == Status::Fogged && self.previous.is_none_or(|p| p < Status::Fogged) {
                    self.snapshot = Some(take());
                    changed = true;
                }
            }
            Status::Clear | Status::Partial => {
                self.ever_seen = true;
                changed = self.snapshot.take().is_some();
            }
        }
        self.previous = Some(status);
        changed
    }
}

impl Memory {
    /// Refresh every object's status for the local player, snapshotting the structures
    /// that just fogged; `snapshot` makes an object's presentation inputs.
    pub fn update(
        &mut self,
        core: &World,
        local: Option<u32>,
        snapshot: impl Fn(&Object) -> Snapshot,
    ) {
        let (Some(shroud), Some(partition), Some(local)) = (core.shroud(), core.partition(), local)
        else {
            if self.entries.values().any(|e| e.snapshot.is_some()) {
                self.changed();
            }
            self.entries.clear();
            return;
        };
        let mut changed = false;
        if self.local != Some(local) || core.tick() < self.tick {
            self.entries.clear();
            self.local = Some(local);
            changed = true;
        }
        self.tick = core.tick();
        self.entries.retain(|id, e| {
            let keep = core
                .object(*id)
                .is_none_or(|o| o.actor.player != local && ghosted(core, o));
            changed |= !keep && e.snapshot.is_some();
            keep
        });
        for o in core.objects() {
            let id = o.actor.id;
            if o.actor.player == local || !ghosted(core, o) {
                continue;
            }
            let Some(cells) = partition.entry(id).map(|e| e.cells.clone()) else {
                continue;
            };
            let e = self.entries.entry(id).or_default();
            // The local player's relationship to it: a mission's enemy map side is
            // not neutral, so its unseen base stays hidden under the fog.
            let neutral = core.player_relationship(local, o.actor.player)
                == rgenerals_sim::players::Relationship::Neutral;
            let mine = core.templates()[o.template].is_kind_of("MINE");
            changed |= e.observe(cell_status(shroud, local, &cells), neutral, mine, || {
                snapshot(o)
            });
            e.cells = cells;
        }
        // `updateOrphanedObjects`: a gone object's ghost lasts while its cells stay fogged.
        self.entries.retain(|id, e| {
            if core.object(*id).is_some() && core.partition().unwrap().entry(*id).is_some() {
                return true;
            }
            if cell_status(shroud, local, &e.cells) != Status::Fogged {
                changed |= e.snapshot.take().is_some();
            }
            e.snapshot.is_some()
        });
        if changed {
            self.changed();
        }
    }
    /// `W3DGhostObject::xfer`'s load: each saved draw's vertices from `pose` (its
    /// model's bind pose with the saved meshes hidden); a draw without a model goes.
    pub fn loaded(
        mut self,
        pose: impl Fn(Option<usize>, &[bool]) -> Option<Vec<crate::model::Vertex>>,
    ) -> Self {
        for s in self
            .entries
            .values_mut()
            .filter_map(|e| e.snapshot.as_mut())
        {
            s.draws.retain_mut(|d| {
                d.vertices = pose(d.slot, &d.hidden).unwrap_or_default();
                !d.vertices.is_empty()
            });
        }
        self.changed();
        self
    }
    /// A revision no other memory has had (a fresh one, with no snapshots, has 0).
    fn changed(&mut self) {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        self.revision = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
    /// Changes whenever a snapshot is taken or dropped.
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// The object's `getShroudedStatus` for the local player.
    pub fn status(&self, id: u32) -> Option<Status> {
        self.entries.get(&id).and_then(|e| e.previous)
    }
    /// The snapshot a fogged object draws in place of itself.
    pub fn snapshot(&self, id: u32) -> Option<&Snapshot> {
        let e = self.entries.get(&id)?;
        (e.previous == Some(Status::Fogged)).then_some(e.snapshot.as_ref()?)
    }
    /// All currently frozen render objects, including orphaned structures.
    pub fn snapshots(&self) -> impl Iterator<Item = &Snapshot> {
        self.entries.values().filter_map(|e| e.snapshot.as_ref())
    }
}

/// `getShroudedStatus` of a mobile object: its touched cells.
pub fn mobile_status(core: &World, local: u32, id: u32) -> Status {
    let (Some(shroud), Some(partition)) = (core.shroud(), core.partition()) else {
        return Status::Clear;
    };
    match partition.entry(id) {
        Some(e) => cell_status(shroud, local, &e.cells),
        None => Status::Clear,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(health: f32) -> Snapshot {
        Snapshot {
            draws: vec![],
            key: "AmericaPowerPlant".into(),
            position: [0.0; 3],
            transform: rgenerals_sim::matrix::IDENTITY,
            health,
            max_health: 800.0,
            sink: 0.0,
            color: [1.0; 3],
            house: NO_HOUSE,
        }
    }

    #[test]
    fn a_seen_structure_keeps_its_state_while_fogged_and_an_unseen_one_hides() {
        let mut e = Entry::default();
        e.observe(Status::Fogged, false, false, || snap(800.0));
        assert_eq!(
            (e.previous, e.snapshot.is_none()),
            (Some(Status::Shrouded), true)
        );
        e.observe(Status::Partial, false, false, || snap(800.0));
        e.observe(Status::Fogged, false, false, || snap(700.0));
        e.observe(Status::Fogged, false, false, || snap(100.0));
        assert_eq!(e.previous, Some(Status::Fogged));
        assert_eq!(e.snapshot.as_ref().map(|s| s.health), Some(700.0));
        e.observe(Status::Clear, false, false, || snap(100.0));
        assert!(e.snapshot.is_none());
        // A neutral building shows fogged unseen; a mine never does.
        let mut neutral = Entry::default();
        neutral.observe(Status::Fogged, true, false, || snap(800.0));
        assert_eq!(neutral.previous, Some(Status::Fogged));
        let mut mine = Entry {
            ever_seen: true,
            ..Default::default()
        };
        mine.observe(Status::Fogged, false, true, || snap(800.0));
        assert_eq!(mine.previous, Some(Status::Shrouded));
    }
}
