//! Tread and tire marks: `TerrainTracksRenderObjClass` and its system, fed by
//! `W3DModelDraw::reactToTransformChange` for drawables with TrackMarks.
use rgenerals_assets::data::{Catalog, Value};
use std::collections::HashMap;

/// GameData MaxTerrainTracks and the most MaxTankTrackEdges any StaticGameLOD sets (the
/// draw buffers' size); the High level's MaxTankTrackOpaqueEdges and
/// MaxTankTrackFadeDelay (ms) until the detail options set them.
pub const MAX_TRACKS: usize = 100;
pub const MAX_EDGES: usize = 100;
const OPAQUE_EDGES: usize = 25;
const FADE_DELAY: f32 = 60000.0;
/// `DEFAULT_TRACK_SPACING` (the width without TREADFX bones) and `DEFAULT_TRACK_WIDTH`.
const DEFAULT_SPACING: f32 = 10.0 * 1.4;
const DEFAULT_WIDTH: f32 = 4.0;
/// bindTrack's edge spacing, 1.0 * MAP_XY_FACTOR.
const LENGTH: f32 = 10.0;
/// `BRIDGE_OFFSET_FACTOR`: how far tracks on a bridge deck sit above it.
const BRIDGE_OFFSET_FACTOR: f32 = 0.25;

/// A model's pristine bone translations by lowercase name.
pub type Bones = Vec<(String, [f32; 3])>;
/// A track or wave vertex: game position, uv and alpha.
pub type MeshVertex = ([f32; 3], [f32; 2], f32);
/// Track vertices, indices, and per-track texture and range.
pub type Mesh = (
    Vec<MeshVertex>,
    Vec<u32>,
    Vec<(String, std::ops::Range<u32>)>,
);

/// One `edgeInfo`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Edge {
    ends: [[f32; 3]; 2],
    uvs: [[f32; 2]; 2],
    time: f32,
    alpha: f32,
}

/// One `TerrainTracksRenderObjClass`.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub texture: String,
    owner: Option<u32>,
    width: f32,
    edges: Vec<Edge>,
    bottom: usize,
    top: usize,
    active: usize,
    total: u32,
    anchor: [f32; 3],
    have_anchor: bool,
    have_cap: bool,
    airborne: bool,
    /// The system's m_maxTankTrackEdges when it was bound (the edge ring's size).
    max: usize,
}
impl Track {
    fn new(texture: &str, width: f32, owner: u32, max: usize) -> Self {
        Track {
            texture: texture.to_owned(),
            owner: Some(owner),
            width,
            edges: vec![
                Edge {
                    ends: [[0.0; 3]; 2],
                    uvs: [[0.0; 2]; 2],
                    time: 0.0,
                    alpha: 0.0,
                };
                max
            ],
            bottom: 0,
            top: 0,
            active: 0,
            total: 0,
            anchor: [0.0, 1.0, 2.25],
            have_anchor: false,
            have_cap: true,
            airborne: false,
            max,
        }
    }
    /// The shared tail of addEdgeToTrack and addCapEdgeToTrack: a new edge across
    /// the direction from the last anchor, at the terrain's normal, raised 2 units,
    /// with alternating V.
    fn push(&mut self, at: [f32; 3], normal: [f32; 3], time: f32, alpha: f32) {
        if self.active >= self.max {
            self.bottom = (self.bottom + 1) % self.max;
            self.active -= 1;
        }
        if self.top >= self.max {
            self.top = 0;
        }
        let mut dir = [at[0] - self.anchor[0], at[1] - self.anchor[1], 0.0];
        let len = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt();
        if len > 0.0 {
            dir = [dir[0] / len, dir[1] / len, 0.0];
        }
        // vX = vDir x vZ.
        let x = [
            dir[1] * normal[2] - dir[2] * normal[1],
            dir[2] * normal[0] - dir[0] * normal[2],
            dir[0] * normal[1] - dir[1] * normal[0],
        ];
        let half = self.width * 0.5;
        let v = if self.total & 1 != 0 { 0.0 } else { 1.0 };
        let mut ends = [[0.0; 3]; 2];
        for (k, s) in [(0, -1.0), (1, 1.0)] {
            ends[k] = [
                at[0] + s * half * x[0],
                at[1] + s * half * x[1],
                at[2] + s * half * x[2] + 2.0,
            ];
        }
        self.edges[self.top] = Edge {
            ends,
            uvs: [[0.0, v], [1.0, v]],
            time,
            alpha,
        };
        self.anchor = at;
        self.active += 1;
        self.total += 1;
        self.top += 1;
    }
    /// `addEdgeToTrack`: the first point only anchors; later points at least LENGTH
    /// from the anchor add an edge, transparent after a restart or while short.
    fn add_edge(&mut self, at: [f32; 3], normal: [f32; 3], time: f32) {
        if !self.have_anchor {
            self.anchor = at;
            self.have_anchor = true;
            self.airborne = true;
            self.have_cap = true;
            return;
        }
        self.have_cap = false;
        let d = [0, 1, 2].map(|k| at[k] - self.anchor[k]);
        if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < LENGTH * LENGTH {
            return;
        }
        let alpha = if self.airborne || self.active <= 1 {
            0.0
        } else {
            1.0
        };
        self.airborne = false;
        self.push(at, normal, time, alpha);
    }
    /// `addCapEdgeToTrack`: end the track with a transparent edge (or make the last
    /// one transparent when too close), so it can resume elsewhere.
    fn add_cap(&mut self, at: [f32; 3], normal: [f32; 3], time: f32) {
        if self.have_cap {
            return;
        }
        if self.active == 1 {
            self.have_cap = true;
            self.have_anchor = false;
            return;
        }
        let d = [0, 1, 2].map(|k| at[k] - self.anchor[k]);
        if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < LENGTH * LENGTH {
            let last = if self.top == 0 {
                self.max - 1
            } else {
                self.top - 1
            };
            self.edges[last].alpha = 0.0;
        } else {
            self.push(at, normal, time, 0.0);
        }
        self.have_cap = true;
        self.have_anchor = false;
    }
}

/// `TerrainTracksRenderObjClassSystem`: bound tracks, newest first.
#[derive(Debug, Clone, Default)]
pub struct Tracks {
    /// Per ThingTemplate index: its W3DModelDraw TrackMarks texture and track width.
    pub kinds: Vec<Option<(String, f32)>>,
    pub tracks: Vec<Track>,
    /// Each tracked object's last position and angle (reactToTransformChange).
    seen: HashMap<u32, ([f32; 3], f32)>,
    /// Each unbound tracked object's model state at its last bind attempt.
    unbound: HashMap<u32, Option<usize>>,
    pub revision: u32,
    /// `setDetail`'s MaxTankTrackEdges, MaxTankTrackOpaqueEdges and
    /// MaxTankTrackFadeDelay (ms); None is the High level's.
    detail: Option<(usize, usize, f32)>,
}
impl Tracks {
    /// TrackMarks per template, with `computeTrackSpacing`'s width: the distance
    /// between the TREADFX01 and TREADFX02 bones plus DEFAULT_TRACK_WIDTH.
    pub fn load(
        catalog: &Catalog,
        templates: &[rgenerals_sim::objects::ThingTemplate],
        bones: &mut dyn FnMut(&str) -> Bones,
    ) -> Self {
        let things = rgenerals_assets::data::Things::build(catalog).ok();
        let kinds = templates
            .iter()
            .map(|t| {
                let thing = things.as_ref()?.get(&t.name)?;
                let texture = thing.draws.iter().find_map(|d| {
                    d.module
                        .fields
                        .iter()
                        .rev()
                        .find(|e| e.token == "TrackMarks")
                        .map(|e| match &e.value {
                            Value::Str(s) => s.clone(),
                            v => crate::particles::tokens(v)
                                .first()
                                .cloned()
                                .unwrap_or_default(),
                        })
                })?;
                if texture.is_empty() {
                    return None;
                }
                let model = t.draw.as_ref().map(|d| d.model.clone()).unwrap_or_default();
                let b = bones(&model);
                let find = |n: &str| b.iter().find(|(k, _)| k == n).map(|(_, p)| *p);
                let width = match (find("treadfx01"), find("treadfx02")) {
                    (Some(l), Some(r)) => {
                        let d = [r[0] - l[0], r[1] - l[1], r[2] - l[2]];
                        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() + DEFAULT_WIDTH
                    }
                    _ => DEFAULT_SPACING,
                };
                Some((texture.to_ascii_lowercase(), width))
            })
            .collect();
        Tracks {
            kinds,
            ..Default::default()
        }
    }
    pub fn reset(&mut self) {
        self.tracks.clear();
        self.seen.clear();
        self.unbound.clear();
        self.revision = self.revision.wrapping_add(1);
    }
    fn detail(&self) -> (usize, usize, f32) {
        self.detail.unwrap_or((MAX_EDGES, OPAQUE_EDGES, FADE_DELAY))
    }
    /// `TerrainTracksRenderObjClassSystem::setDetail`: a changed detail clears every
    /// track (`clearTracks`) before the new lengths apply. The edges stay within the
    /// draw buffers and above the opaque edges.
    pub fn set_detail(&mut self, edges: i32, opaque: i32, fade_ms: i32) {
        let edges = (edges.max(2) as usize).min(MAX_EDGES);
        let detail = (
            edges,
            (opaque.max(0) as usize).min(edges - 1),
            fade_ms.max(1) as f32,
        );
        if self.detail() != detail {
            self.reset();
            self.detail = Some(detail);
        }
    }
    /// One frame (logic frames stand in for render frames; sync time is 1000/30 ms per
    /// frame): bind tracked drawables (`bindTrack` from `setModelState`: on creation
    /// and, while unbound, on each change of `state`, the drawable's model condition
    /// state, if a module is free), unbind destroyed ones, feed each moved one (`reactToTransformChange`: a cap
    /// while fogged or stealthed, else an edge, restarting when airborne), then the
    /// system's `update` fade.
    pub fn step(
        &mut self,
        core: &rgenerals_sim::objects::World,
        local: Option<u32>,
        state: impl Fn(u32) -> Option<usize>,
    ) {
        let before = (self.tracks.clone(), self.revision);
        let time = core.tick() as f32 * 1000.0 / 30.0;
        let live: Vec<u32> = core.objects().map(|o| o.actor.id).collect();
        for t in &mut self.tracks {
            if t.owner.is_some_and(|id| !live.contains(&id)) {
                t.owner = None; // unbindTrack
            }
        }
        self.seen.retain(|id, _| live.contains(id));
        self.unbound.retain(|id, _| live.contains(id));
        for o in core.objects() {
            let Some((texture, width)) = self.kinds.get(o.template).cloned().flatten() else {
                continue;
            };
            let id = o.actor.id;
            let angle = core
                .partition()
                .and_then(|p| p.entry(id))
                .map_or(0.0, |e| e.angle);
            let current = state(id);
            let index = match self.tracks.iter().position(|t| t.owner == Some(id)) {
                Some(i) => i,
                None if self.unbound.get(&id).is_none_or(|s| *s != current) => {
                    if self.tracks.len() < MAX_TRACKS {
                        self.unbound.remove(&id);
                        let max = self.detail().0;
                        self.tracks.insert(0, Track::new(&texture, width, id, max));
                        0
                    } else {
                        self.unbound.insert(id, current);
                        self.seen.insert(id, (o.position, angle));
                        continue;
                    }
                }
                None => {
                    self.seen.insert(id, (o.position, angle));
                    continue;
                }
            };
            let moved = self.seen.insert(id, (o.position, angle)) != Some((o.position, angle));
            if !moved {
                continue;
            }
            let (x, y) = (o.position[0], o.position[1]);
            // A bridge layer raises the edge BRIDGE_OFFSET_FACTOR above the deck.
            let layer = core.layer(id);
            let (ground, normal) = core.terrain().map_or((0.0, [0.0, 0.0, 1.0]), |t| {
                t.layer_height_normal(x, y, layer)
            });
            let offset = if layer == rgenerals_sim::route::LAYER_GROUND {
                0.0
            } else {
                BRIDGE_OFFSET_FACTOR
            };
            let at = [x, y, ground + offset];
            let obscured = local.is_some_and(|p| {
                crate::ghost::mobile_status(core, p, id) > crate::ghost::Status::Partial
            }) || core.stealthed(id);
            let track = &mut self.tracks[index];
            if obscured {
                track.add_cap(at, normal, time);
            } else {
                if o.position[2] - ground > 9.0 {
                    track.airborne = true; // setAirborne
                }
                track.add_edge(at, normal, time);
            }
        }
        self.update(time);
        if (self.tracks.clone(), before.1) != before {
            self.revision = self.revision.wrapping_add(1);
        }
    }
    /// `TerrainTracksRenderObjClassSystem::update`, with its in-loop removal quirk:
    /// a fully faded edge drops the oldest edge while the walk continues.
    fn update(&mut self, time: f32) {
        let fade_delay = self.detail().2;
        let mut i = 0;
        while i < self.tracks.len() {
            let t = &mut self.tracks[i];
            let (mut k, mut index) = (0, t.bottom);
            let mut released = false;
            while k < t.active {
                if index >= t.max {
                    index = 0;
                }
                let e = &mut t.edges[index];
                let fade = (1.0 - (time - e.time) / fade_delay).max(0.0);
                if e.alpha > 0.0 {
                    e.alpha = fade;
                }
                if fade == 0.0 {
                    t.bottom = (t.bottom + 1) % t.max;
                    t.active -= 1;
                }
                if t.active == 0 && t.owner.is_none() {
                    released = true;
                    break;
                }
                k += 1;
                index += 1;
            }
            if released {
                self.tracks.remove(i); // releaseTrack
            } else {
                i += 1;
            }
        }
    }
    /// `flush`: each track of two or more edges as a strip, oldest edge first, faded
    /// over the edges past MaxTankTrackOpaqueEdges and by each edge's alpha. Returns
    /// (vertices: game position, uv, alpha) and per-track (texture, index range).
    pub fn mesh(&self) -> Mesh {
        let (mut v, mut idx, mut draws) = (vec![], vec![], vec![]);
        let (edges, opaque, _) = self.detail();
        let faded = (edges - opaque) as f32;
        for t in self.tracks.iter().filter(|t| t.active >= 2) {
            let base = v.len() as u32;
            let start = idx.len() as u32;
            for k in 0..t.active {
                let e = &t.edges[(t.bottom + k) % t.max];
                let mut fade = 1.0;
                if t.active - 1 - k >= opaque {
                    fade = 1.0 - ((t.active - k) - opaque) as f32 / faded;
                }
                fade *= e.alpha;
                let a = ((fade * 255.0) as i32) as f32 / 255.0;
                v.push((e.ends[0], e.uvs[0], a));
                v.push((e.ends[1], e.uvs[1], a));
            }
            for k in 0..t.active as u32 - 1 {
                let i = base + k * 2;
                idx.extend([i, i + 1, i + 3, i, i + 3, i + 2]);
            }
            draws.push((t.texture.clone(), start..idx.len() as u32));
        }
        (v, idx, draws)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UP: [f32; 3] = [0.0, 0.0, 1.0];

    /// Source-derived addEdgeToTrack: the first point anchors; edges follow every
    /// MAP_XY_FACTOR, across the travel direction at the track width, 2 units up,
    /// with alternating V; the first two are transparent restarts.
    #[test]
    fn track_edges_follow_the_path_every_cell_across_its_width() {
        let mut t = Track::new("extnktrack.tga", 20.0, 1, MAX_EDGES);
        t.add_edge([0.0, 0.0, 5.0], UP, 0.0);
        assert_eq!(t.active, 0);
        t.add_edge([5.0, 0.0, 5.0], UP, 0.0);
        assert_eq!(t.active, 0, "closer than one cell");
        for x in [10.0, 20.0, 30.0] {
            t.add_edge([x, 0.0, 5.0], UP, 0.0);
        }
        assert_eq!(t.active, 3);
        let e = &t.edges[0];
        // Travelling +x: vX = (1,0,0) x (0,0,1) = (0,-1,0).
        assert_eq!(e.ends[0], [10.0, 10.0, 7.0]);
        assert_eq!(e.ends[1], [10.0, -10.0, 7.0]);
        assert_eq!((e.uvs[0][1], t.edges[1].uvs[0][1]), (1.0, 0.0));
        assert_eq!(
            [t.edges[0].alpha, t.edges[1].alpha, t.edges[2].alpha],
            [0.0, 0.0, 1.0]
        );
    }

    /// Source-derived addCapEdgeToTrack, update and flush: a cap ends with a
    /// transparent edge; edges fade over MaxTankTrackFadeDelay and are dropped, and an
    /// unbound empty track is released; the oldest edges past the opaque count fade.
    #[test]
    fn tracks_cap_fade_drop_and_release() {
        let mut tracks = Tracks::default();
        let mut t = Track::new("extnktrack.tga", 20.0, 1, MAX_EDGES);
        for x in 0..=40 {
            t.add_edge([x as f32 * 10.0, 0.0, 0.0], UP, 0.0);
        }
        assert_eq!(t.active, 40);
        t.add_cap([415.0, 0.0, 0.0], UP, 0.0);
        assert_eq!(t.active, 41);
        assert_eq!(t.edges[40].alpha, 0.0);
        tracks.tracks.push(t);
        let (v, i, draws) = tracks.mesh();
        assert_eq!((v.len(), i.len(), draws.len()), (82, 40 * 6, 1));
        // 41 edges: the oldest 16 lie past the 25 opaque ones.
        assert!(
            (v[4].2 - ((1.0f32 - (41.0 - 2.0 - 25.0) / 75.0) * 255.0).floor() / 255.0).abs() < 1e-6
        );
        assert_eq!(v[2 * 30].2, 1.0);
        tracks.update(30000.0);
        assert!((tracks.tracks[0].edges[2].alpha - 0.5).abs() < 1e-6);
        tracks.tracks[0].owner = None;
        tracks.update(60000.0);
        tracks.update(60000.0);
        tracks.update(60000.0);
        assert!(tracks.tracks.len() <= 1);
        for _ in 0..50 {
            tracks.update(60000.0);
        }
        assert!(tracks.tracks.is_empty(), "released once faded and unbound");
    }

    /// Source-derived setDetail: a new detail clears the tracks; the Low level's 30
    /// edges (15 opaque) keep a track to 30 edges, fading the oldest 15, and its
    /// 5000 ms delay fades an edge in five seconds.
    #[test]
    fn detail_sets_track_lengths_and_fade() {
        let mut tracks = Tracks::default();
        tracks
            .tracks
            .push(Track::new("extnktrack.tga", 20.0, 1, MAX_EDGES));
        tracks.set_detail(30, 15, 5000);
        assert!(tracks.tracks.is_empty(), "clearTracks");
        let revision = tracks.revision;
        tracks.set_detail(30, 15, 5000);
        assert_eq!(tracks.revision, revision, "an unchanged detail keeps them");
        let max = tracks.detail().0;
        let mut t = Track::new("extnktrack.tga", 20.0, 1, max);
        for x in 0..=40 {
            t.add_edge([x as f32 * 10.0, 0.0, 0.0], UP, 0.0);
        }
        assert_eq!(t.active, 30);
        tracks.tracks.push(t);
        let (v, ..) = tracks.mesh();
        // The oldest edge lies 30 - 15 past the opaque ones: 1 - 15 / 15.
        assert_eq!(v[0].2, 0.0);
        assert_eq!(v[2 * 29].2, 1.0);
        tracks.update(2500.0);
        assert!((tracks.tracks[0].edges[5].alpha - 0.5).abs() < 1e-6);
    }

    /// Local integration on Tournament Desert: a Crusader driving east lays EXTnkTrack
    /// edges behind it, its width from the TREADFX bones, once a module is free and
    /// its model state changes.
    #[test]
    fn stock_crusader_lays_tread_marks() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 300,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [{"id": 1, "player": 1, "unit": "AmericaTankCrusader",
                "position": [600.0, 600.0, 40.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [
                {"tick": 0, "player": 1, "message": {"type": "create_selected_group",
                    "new_group": true, "objects": [1]}},
                {"tick": 1, "player": 1, "message": {"type": "do_move_to",
                    "position": [900.0, 600.0, 0.0]}}],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true},
        });
        let prepared = rgenerals_scenario::load_value(vfs, scenario).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let mut tracks = Tracks::load(&catalog, &prepared.templates, &mut |model| {
            rgenerals_assets::w3d::pristine_bones(
                vfs,
                &format!("art/w3d/{}.w3d", model.to_ascii_lowercase()),
            )
            .unwrap_or_default()
        });
        let crusader = prepared
            .templates
            .iter()
            .position(|t| t.name == "AmericaTankCrusader")
            .unwrap();
        let (texture, width) = tracks.kinds[crusader].clone().unwrap();
        assert_eq!(texture, "extnktrack.tga");
        assert!(width > DEFAULT_WIDTH && width != DEFAULT_SPACING, "{width}");
        let mut player = crate::playback::Playback::new(prepared, false);
        // A full pool binds nothing; a freed module binds the Crusader only when its
        // model state next changes (bindTrack in setModelState).
        let others = Track::new("extnktrack.tga", 20.0, 0, MAX_EDGES);
        tracks.tracks = vec![others; MAX_TRACKS];
        player.single_step();
        tracks.step(player.world.core(), player.local, |_| Some(0));
        tracks.tracks.clear();
        for _ in 0..5 {
            player.single_step();
            tracks.step(player.world.core(), player.local, |_| Some(0));
        }
        assert!(tracks.tracks.is_empty(), "unbound until its state changes");
        for _ in 0..200 {
            player.single_step();
            tracks.step(player.world.core(), player.local, |_| Some(1));
        }
        let t = &tracks.tracks[0];
        assert!(t.active > 10, "{}", t.active);
        let (v, _, draws) = tracks.mesh();
        assert_eq!(draws[0].0, "extnktrack.tga");
        assert!(v.iter().any(|p| p.2 > 0.9));
        assert!(v.iter().all(|p| p.0[0] >= 590.0 && p.0[0] <= 910.0));
        assert!(rgenerals_assets::texture::load(vfs, &texture).is_ok());
    }

    /// Local integration on Winding River: a Humvee crossing the KandaharBridge lays
    /// its tire marks on the deck, BRIDGE_OFFSET_FACTOR above it (getLayerHeight on
    /// the object's layer), not on the riverbed below.
    #[test]
    fn stock_humvee_lays_tire_marks_on_a_bridge_deck() {
        let Some(install) = rgenerals_assets::install::local() else {
            return;
        };
        let mut session = rgenerals_scenario::Session::default();
        let vfs = session.mount(&install).unwrap();
        let scenario = serde_json::json!({
            "schema_version": 2, "rules": rgenerals_sim::RULES,
            "seed": 1, "tick_limit": 300,
            "terrain": {"map": "maps/winding river/winding river.map", "active_boundary": 0},
            "objects": [{"id": 1, "player": 1, "unit": "AmericaVehicleHumvee",
                "position": [2320.0, 482.0, 0.0], "module_tags": null,
                "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
            "messages": [
                {"tick": 0, "player": 1, "message": {"type": "create_selected_group",
                    "new_group": true, "objects": [1]}},
                {"tick": 1, "player": 1, "message": {"type": "do_move_to",
                    "position": [1740.0, 478.0, 0.0]}}],
            "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": true},
        });
        let prepared = rgenerals_scenario::load_value(vfs, scenario).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let mut tracks = Tracks::load(&catalog, &prepared.templates, &mut |model| {
            rgenerals_assets::w3d::pristine_bones(
                vfs,
                &format!("art/w3d/{}.w3d", model.to_ascii_lowercase()),
            )
            .unwrap_or_default()
        });
        let mut player = crate::playback::Playback::new(prepared, false);
        for _ in 0..170 {
            player.single_step();
            tracks.step(player.world.core(), player.local, |_| None);
        }
        let core = player.world.core();
        let riverbed = core
            .terrain()
            .unwrap()
            .sample(2060.0, 485.0)
            .unwrap()
            .height;
        let (v, ..) = tracks.mesh();
        // The edges laid mid-river, around x 2060.
        let mid: Vec<_> = v
            .iter()
            .filter(|p| (p.0[0] - 2060.0).abs() < 15.0)
            .collect();
        assert!(!mid.is_empty());
        for p in mid {
            assert!(p.0[2] > riverbed + 40.0, "{p:?} over {riverbed}");
        }
    }
}
