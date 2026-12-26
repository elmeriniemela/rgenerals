//! Object looking: `Object::handleShroud` (`unlook` then `look`), its call sites
//! (partition cell change, death, destruction, containment) and
//! `Object::getShroudedStatus` for the logic filters. See docs/PARTITION.md#shroud-and-fog.
use super::*;
use crate::shroud::Status;

/// One `m_partitionLastLook` / `m_partitionRevealAllLastLook`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct Look {
    center: [f32; 2],
    radius: f32,
    players: Vec<u32>,
}

impl World {
    /// Start per-player shroud over the partition cells. `ranges` holds each template's
    /// (ShroudClearingRange, falling back to VisionRange; ShroudRevealToAllRange);
    /// `revealed` players get `revealMapForPlayer` (shroud off in the lobby).
    pub fn enable_shroud(
        &mut self,
        ranges: Vec<(f32, f32)>,
        persist: u32,
        revealed: &[u32],
    ) -> Result<(), String> {
        let Some(p) = &self.partition else {
            return Err("shroud requires the partition".into());
        };
        if self.tick != 0 || self.shroud.is_some() || ranges.len() != self.templates.len() {
            return Err("shroud must be prepared once before simulation".into());
        }
        let mut identity = Crc::default();
        identity.update(&self.config_crc.to_le_bytes());
        identity.update(b"shroud-v1");
        identity
            .update(&serde_json::to_vec(&(&ranges, persist, revealed)).map_err(|e| e.to_string())?);
        self.config_crc = identity.value();
        let mut shroud = p.shroud(persist);
        for &player in revealed {
            shroud.reveal_map(player);
        }
        // startNewGame: revealMapForPlayerPermanently for the replay observer and
        // every observer slot.
        for p in self.players.iter().flat_map(|r| &r.players) {
            if p.is_observer() {
                shroud.reveal_map_permanently(p.id);
            }
        }
        self.shroud = Some(shroud);
        self.retained.shroud_ranges = ranges.into();
        // The objects registered before the first frame look from their cells.
        let ids: Vec<u32> = self.objects().map(|o| o.actor.id).collect();
        for id in ids {
            self.handle_shroud(id);
        }
        Ok(())
    }
    /// `TerrainLogic::setActiveBoundary` (MAP_SWITCH_BORDER): the partition is
    /// rebuilt over the new extent with every object registered again; the shroud
    /// carries its fog and what was in sight over (`Shroud::rebuild`), and every
    /// object looks again from scratch. Objects outside the new extent count as off
    /// the map through `off_map`. The pathfinder keeps the largest boundary.
    pub(super) fn set_active_boundary(&mut self, index: usize) {
        let Some(terrain) = self
            .terrain
            .as_ref()
            .and_then(|t| t.with_active_boundary(index))
        else {
            return;
        };
        self.terrain = Some(Arc::new(terrain));
        // The pathfinder keeps its cells; TerrainLogic::getExtent answers with the
        // new boundary (the logical extent of the next pathfind frame).
        if let Some(finder) = self.pathfinder.as_mut() {
            finder.set_terrain(self.terrain.clone().unwrap());
        }
        let Some(old) = self.partition.take() else {
            return;
        };
        let extent = self.terrain.as_ref().unwrap().info().extent;
        let partition = crate::partition::Partition::new(
            [extent.lo[0], extent.lo[1]],
            [extent.hi[0], extent.hi[1]],
            self.partition_cell_size,
        );
        let mut partition = match partition {
            Ok(p) => p,
            Err(note) => {
                self.partition = Some(old);
                self.boundary(0, format!("map border switch: {note}"));
                return;
            }
        };
        let terrain = self.terrain.clone().unwrap();
        partition.cache_terrain(|x, y| terrain.sample(x, y).map_or(0.0, |s| s.height));
        for o in self.objects() {
            let geometry = self.retained.geometries[o.template];
            let immobile = self.templates[o.template].is_kind_of("IMMOBILE");
            // A position the old partition took stays valid on the new one.
            let _ = partition.register(o.actor.id, o.position, o.angle, geometry, immobile);
        }
        partition.update();
        let (counts, lo, inv) = partition.grid();
        self.partition = Some(partition);
        let first = self
            .players
            .as_ref()
            .and_then(|r| r.players.first())
            .map(|p| p.id);
        let Some(shroud) = &mut self.shroud else {
            return;
        };
        shroud.rebuild(counts, lo, inv, first);
        for o in self.objects.iter_mut().flatten() {
            (o.last_look, o.last_reveal_all) = (None, None);
        }
        let ids: Vec<u32> = self.objects().map(|o| o.actor.id).collect();
        for id in ids {
            self.handle_shroud(id);
        }
    }
    /// Every player that can be in a look mask: the registry's and the objects' owners.
    fn shroud_players(&self) -> Vec<u32> {
        let mut players: Vec<u32> = self
            .players
            .as_ref()
            .map_or(vec![], |r| r.players.iter().map(|p| p.id).collect());
        players.extend(self.objects().map(|o| o.actor.player));
        players.sort_unstable();
        players.dedup();
        players
    }
    /// `Object::handleShroud`: unlook, then look (shrouders are not ported).
    pub(super) fn handle_shroud(&mut self, id: u32) {
        // handlePartitionCellMaintenance also refreshes the cash value map.
        self.handle_value_map(id);
        if self.shroud.is_none() {
            return;
        }
        self.unlook(id);
        self.look(id);
    }
    /// `Object::setShroudClearingRange`: a changed range relooks unless the object is
    /// still at the origin.
    pub(super) fn set_shroud_clearing_range(&mut self, id: u32, range: f32) {
        let Some(index) = self.index(id) else { return };
        let o = self.objects[index].as_mut().unwrap();
        let current = o.shroud_clearing_range.unwrap_or(
            self.retained
                .shroud_ranges
                .get(o.template)
                .map_or(0.0, |r| r.0),
        );
        if range == current {
            return;
        }
        o.shroud_clearing_range = Some(range);
        if o.position != [0.0; 3] {
            self.handle_shroud(id);
        }
    }
    /// A battle plan's `setVisionRange`/`setShroudClearingRange` by `scalar`.
    pub(super) fn scale_sight(&mut self, id: u32, scalar: f32) {
        let Some(index) = self.index(id) else { return };
        let o = self.objects[index].as_mut().unwrap();
        o.sight_scalar *= scalar;
        if scalar != 1.0 && o.position != [0.0; 3] {
            self.handle_shroud(id);
        }
    }
    /// `Object::unlook`: queue undoing the last look (and the reveal-to-all look).
    pub(super) fn unlook(&mut self, id: u32) {
        let Some(index) = self.index(id) else { return };
        let now = self.tick;
        let o = self.objects[index].as_mut().unwrap();
        let looks = [o.last_look.take(), o.last_reveal_all.take()];
        let Some(shroud) = &mut self.shroud else {
            return;
        };
        for l in looks.into_iter().flatten() {
            shroud.queue_undo(l.center, l.radius, l.players, now);
        }
    }
    /// `Object::look`.
    fn look(&mut self, id: u32) {
        let Some(index) = self.index(id) else { return };
        let o = self.objects[index].as_ref().unwrap();
        if o.actor.health <= 0.0 || self.pending_destroy.contains(&id) {
            return;
        }
        // Inside a non-garrison container (a transport) nothing is seen; an
        // Overlord's portable rider is outside it.
        if let Some(c) = o.contained_by
            && !self.garrisonable(c)
            && self.enclosing_container_for(c, id)
        {
            return;
        }
        let (template, player, center) =
            (o.template, o.actor.player, [o.position[0], o.position[1]]);
        let constructing = self
            .construction
            .as_ref()
            .and_then(|c| c.report.sites.get(&id))
            .is_some_and(|s| s.under_construction);
        let (mut range, reveal_all) = self.retained.shroud_ranges[template];
        range = o.shroud_clearing_range.unwrap_or(range) * o.sight_scalar;
        // getShroudClearingRange: a structure under construction sees only itself.
        if constructing {
            range = self.bounding_circle_radius(template).unwrap_or(0.0);
        }
        let all = self.shroud_players();
        let mut looks = (None, None);
        if range > 0.0 {
            // ALLIES of the controller, or everyone for REVEAL_TO_ALL.
            // Spying players look through our eyes too (m_visionSpiedMask).
            let players = if self.templates[template].is_kind_of("REVEAL_TO_ALL") {
                all.clone()
            } else {
                let mut players: Vec<u32> = all
                    .iter()
                    .copied()
                    .filter(|&p| self.player_allies(player, p))
                    .chain(
                        o.vision_spied
                            .iter()
                            .filter(|(_, n)| **n > 0)
                            .map(|(p, _)| *p),
                    )
                    .collect();
                players.sort_unstable();
                players.dedup();
                players
            };
            self.shroud
                .as_mut()
                .unwrap()
                .reveal(center, range, &players);
            looks.0 = Some(Look {
                center,
                radius: range,
                players,
            });
        }
        // Not while stealthed and undetected (a disguise still reveals).
        let hidden = self.reveal_hidden(id);
        if reveal_all > 0.0 && !constructing && !hidden {
            let players: Vec<u32> = all
                .into_iter()
                .filter(|&p| !self.player_allies(player, p))
                .collect();
            self.shroud
                .as_mut()
                .unwrap()
                .reveal(center, reveal_all, &players);
            looks.1 = Some(Look {
                center,
                radius: reveal_all,
                players,
            });
        }
        let o = self.objects[index].as_mut().unwrap();
        (o.last_look, o.last_reveal_all) = looks;
        o.reveal_hidden = hidden;
    }
    fn reveal_hidden(&self, id: u32) -> bool {
        self.stealthed_undetected(id) && self.disguised_as(id).is_none()
    }
    /// Object::setStatus: a STEALTHED, DETECTED or DISGUISED edge relooks an object
    /// with a ShroudRevealToAllRange, so its reveal to every player follows whether
    /// it is hidden. Checked once a frame, before the cell-change relooks.
    fn stealth_edge_relooks(&self) -> Vec<u32> {
        self.objects()
            .filter(|o| self.retained.shroud_ranges[o.template].1 > 0.0)
            .filter(|o| o.actor.health > 0.0 && o.reveal_hidden != self.reveal_hidden(o.actor.id))
            .map(|o| o.actor.id)
            .collect()
    }
    /// The end of `PartitionManager::update`: cell changes relook, then the pending
    /// undo queue runs.
    pub(super) fn update_shroud(&mut self, changed: &[u32]) {
        if self.shroud.is_none() {
            return;
        }
        for id in self.stealth_edge_relooks() {
            if !changed.contains(&id) {
                self.handle_shroud(id);
            }
        }
        for &id in changed {
            self.handle_shroud(id);
        }
        let now = self.tick;
        self.shroud.as_mut().unwrap().process(now);
    }
    /// `Object::getShroudedStatus(player) == OBJECTSHROUD_CLEAR`: ALWAYS_VISIBLE, outside
    /// the partition (contained), or every cell it touches is clear. Without shroud
    /// everything is clear.
    pub(super) fn clear_to(&self, id: u32, player: u32) -> bool {
        let (Some(shroud), Some(p)) = (&self.shroud, &self.partition) else {
            return true;
        };
        let Some(o) = self.object(id) else {
            return false;
        };
        if self.templates[o.template].is_kind_of("ALWAYS_VISIBLE") {
            return true;
        }
        let Some(entry) = p.entry(id) else {
            return true;
        };
        !entry.cells.is_empty()
            && entry
                .cells
                .iter()
                .all(|&c| shroud.status(player, c) == Status::Clear)
    }
    /// `getShroudedStatus(player) == OBJECTSHROUD_SHROUDED` for an object without fog
    /// ghost rules (a neutral immobile dock): in the partition with no cell, or every
    /// cell it touches still shrouded. Without shroud nothing is shrouded.
    pub(super) fn fully_shrouded_to(&self, id: u32, player: u32) -> bool {
        let (Some(shroud), Some(p)) = (&self.shroud, &self.partition) else {
            return false;
        };
        let Some(o) = self.object(id) else {
            return false;
        };
        if self.templates[o.template].is_kind_of("ALWAYS_VISIBLE") {
            return false;
        }
        let Some(entry) = p.entry(id) else {
            return false;
        };
        entry
            .cells
            .iter()
            .all(|&c| shroud.status(player, c) == Status::Shrouded)
    }
    /// `getShroudedStatus(player) <= OBJECTSHROUD_PARTIAL_CLEAR`: ALWAYS_VISIBLE,
    /// outside the partition, or any cell it touches clear. Without shroud, true.
    pub fn partly_clear_to(&self, id: u32, player: u32) -> bool {
        let (Some(shroud), Some(p)) = (&self.shroud, &self.partition) else {
            return true;
        };
        let Some(o) = self.object(id) else {
            return false;
        };
        if self.templates[o.template].is_kind_of("ALWAYS_VISIBLE") {
            return true;
        }
        p.entry(id).is_none_or(|entry| {
            entry
                .cells
                .iter()
                .any(|&c| shroud.status(player, c) == crate::shroud::Status::Clear)
        })
    }
    /// `ActionManager`'s `isObjectShroudedForAction`: a human player's command not from
    /// a script, against a target that is OBJECTSHROUD_FOGGED or worse to that player
    /// (no cell it touches is clear).
    pub(super) fn shrouded_for_action(&self, id: u32, target: u32, source: CommandSource) -> bool {
        let Some(o) = self.object(id) else {
            return false;
        };
        source != CommandSource::Script
            && !self.ai_controlled(id)
            && !self.partly_clear_to(target, o.actor.player)
    }
    /// Whether the object is clear to the player (scenario expectations).
    pub fn object_clear_to(&self, id: u32, player: u32) -> bool {
        self.clear_to(id, player)
    }
    /// The shroud cells, for presentation.
    pub fn shroud(&self) -> Option<&crate::shroud::Shroud> {
        self.shroud.as_ref()
    }
    /// The cell shroud at a world position, for reports.
    pub fn shroud_status(&self, player: u32, position: [f32; 2]) -> Option<Status> {
        let (shroud, p) = (self.shroud.as_ref()?, self.partition.as_ref()?);
        Some(shroud.status(player, p.world_to_cell(position)))
    }
    /// CommandXlat's move-hint test: a ground point the local player sees clear is
    /// reachable when any selected unit passes `isQuickPathAvailable`
    /// (`clientSafeQuickDoesPathExistForUI`), or has a cliff locomotor and the point
    /// is a cliff cell. Fogged or shrouded points always pass.
    pub fn move_hint_reachable(&self, player: u32, selection: &[u32], to: [f32; 3]) -> bool {
        if self
            .shroud_status(player, [to[0], to[1]])
            .is_some_and(|s| s != Status::Clear)
        {
            return true;
        }
        let Some(finder) = &self.pathfinder else {
            return true;
        };
        selection.iter().any(|&id| {
            let Some(index) = self.index(id) else {
                return false;
            };
            let Some(mover) = self.mover(index) else {
                return false;
            };
            let from = self.objects[index].as_ref().unwrap().position;
            finder.quick_does_path_exist_for_ui(mover.surfaces, from, to)
                || (mover.surfaces & crate::pathfinding::LOCOMOTORSURFACE_CLIFF != 0
                    && finder.terrain().sample(to[0], to[1]).is_ok_and(|s| s.cliff))
        })
    }
    pub(super) fn hash_shroud(&self, words: &mut Vec<u32>) {
        if let Some(s) = &self.shroud {
            s.hash_state(words);
        }
    }
}

/// DynamicShroudClearingRangeUpdateModuleData (durations in frames).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DynamicShroudData {
    pub shrink_delay: u32,
    pub shrink_time: u32,
    pub grow_delay: u32,
    pub grow_time: u32,
    pub final_vision: f32,
    pub change_interval: u32,
    pub grow_interval: u32,
}

/// `DSCRU_STATE`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
enum State {
    NotStartedYet,
    Growing,
    Sustaining,
    Shrinking,
    DoneForever,
    Sleeping,
}

/// DynamicShroudClearingRangeUpdate's members.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(super) struct DynamicShroud {
    state: State,
    count_down: i32,
    grow_start: u32,
    sustain: u32,
    shrink_start: u32,
    done_forever: u32,
    change_countdown: u32,
    /// `m_nativeClearingRange`, captured before the first change.
    native: Option<f32>,
    current: f32,
    /// `m_decalsCreated`.
    #[serde(default)]
    decals_created: bool,
    /// The live `m_gridDecal` ring: each decal's position and the clearing range its
    /// opacity was last set from (`None`: Shadow's initial full opacity).
    #[serde(default)]
    grid: Option<(Vec<[f32; 3]>, Option<f32>)>,
}
/// `GRID_FX_DECAL_COUNT`.
const GRID_DECALS: usize = 30;
/// `createGridDecals`' radius.
const GRID_DECAL_RADIUS: f32 = 100.0;

impl DynamicShroud {
    /// The constructor's deadlines, counted down from ShrinkDelay + ShrinkTime.
    pub(super) fn new(d: &DynamicShroudData, now: u32) -> Self {
        let total = d.shrink_delay.wrapping_add(d.shrink_time);
        let grow_start = total.wrapping_sub(d.grow_delay);
        Self {
            state: State::NotStartedYet,
            count_down: total as i32,
            grow_start,
            sustain: grow_start.wrapping_sub(d.grow_time),
            shrink_start: total.wrapping_sub(d.shrink_delay),
            done_forever: now.wrapping_add(total),
            change_countdown: 0,
            native: None,
            current: 0.0,
            decals_created: false,
            grid: None,
        }
    }
}

impl World {
    /// The object's live grid decals (GridDecalTemplate at 100 units each).
    pub(super) fn grid_decals<'a>(&'a self, o: &'a Object, out: &mut Vec<RadiusDecal<'a>>) {
        let Some(s) = &o.dynamic_shroud else {
            return;
        };
        let Some((ring, range)) = &s.grid else {
            return;
        };
        // animateGridDecals' opacity, 0/0 for a ShroudClearingRange of 0.
        let opacity = range.map_or(1.0, |r| 1.0 - r / s.native.unwrap_or(200.0));
        let Some(ModuleData::DynamicShroud { grid, .. }) = o
            .modules
            .iter()
            .find(|m| matches!(m, ModuleData::DynamicShroud { .. }))
        else {
            return;
        };
        out.extend(ring.iter().map(|&position| RadiusDecal {
            template: grid,
            owner: o.actor.player,
            position,
            radius: GRID_DECAL_RADIUS,
            opacity: Some(opacity),
            frame: None,
        }));
    }
    /// `DynamicShroudClearingRangeUpdate::update`: every frame pick the phase from the
    /// countdown, step the range, and every ChangeInterval (GrowInterval while
    /// growing) set it as the object's shroud clearing range.
    pub(super) fn update_dynamic_shroud(&mut self, index: usize, d: DynamicShroudData) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        let native = o.shroud_clearing_range.unwrap_or(
            self.retained
                .shroud_ranges
                .get(o.template)
                .map_or(200.0, |r| r.0),
        );
        let now = self.tick;
        let o = self.objects[index].as_mut().unwrap();
        let position = o.position;
        let Some(s) = &mut o.dynamic_shroud else {
            return SLEEP_NONE;
        };
        if s.state == State::Sleeping {
            return SLEEP_NONE;
        }
        let native = *s.native.get_or_insert(native);
        // createGridDecals at the object.
        if !s.decals_created {
            s.grid = Some((vec![position; GRID_DECALS], None));
            s.decals_created = true;
        }
        // Signed/unsigned comparisons as in the original (the countdown is never < 0).
        let count = s.count_down as u32;
        if s.count_down <= 0 || now > s.done_forever {
            s.state = State::DoneForever;
        } else if count <= s.shrink_start {
            s.state = State::Shrinking;
        } else if count <= s.sustain {
            s.state = State::Sustaining;
        } else if count <= s.grow_start {
            s.state = State::Growing;
        }
        // animateGridDecals: a ring widening with the range and the frames passed,
        // snapped to 23-unit cells and fading as the range nears the native one.
        // Sustaining and the end kill the ring; shrinking leaves it as it was.
        match s.state {
            State::NotStartedYet | State::Growing => {
                let total = d.shrink_delay.wrapping_add(d.shrink_time) as i32;
                let radius = s.current + (total - s.count_down) as f32 * 2.0;
                let step = std::f32::consts::TAU / GRID_DECALS as f32;
                let mut angle = 0.0f32;
                let mut ring = Vec::with_capacity(GRID_DECALS);
                for _ in 0..GRID_DECALS {
                    let x = position[0] + rgenerals_compat::numeric::sin(angle) * radius;
                    let y = position[1] + rgenerals_compat::numeric::cos(angle) * radius;
                    ring.push([
                        x - ((x as i32) % 23) as f32,
                        y - ((y as i32) % 23) as f32,
                        0.0,
                    ]);
                    angle += step;
                }
                s.grid = Some((ring, Some(s.current)));
            }
            State::Sustaining | State::DoneForever => s.grid = None,
            State::Shrinking | State::Sleeping => {}
        }
        match s.state {
            State::Growing => {
                s.current += native / (d.grow_time as f32).max(1.0);
                if s.current >= native {
                    s.state = State::Sustaining;
                }
            }
            State::Sustaining => s.current = native,
            State::Shrinking => {
                s.current -= (native - d.final_vision) / (d.shrink_time as f32).max(1.0);
            }
            State::DoneForever => s.current = d.final_vision,
            State::NotStartedYet | State::Sleeping => {}
        }
        if s.count_down > 0 {
            s.count_down -= 1;
        }
        if s.change_countdown > 0 {
            s.change_countdown -= 1;
            return SLEEP_NONE;
        }
        s.change_countdown = if s.state == State::Growing {
            d.grow_interval
        } else {
            d.change_interval
        };
        let range = s.current;
        if s.state == State::DoneForever {
            s.state = State::Sleeping;
        }
        self.set_shroud_clearing_range(id, range);
        SLEEP_NONE
    }
}
