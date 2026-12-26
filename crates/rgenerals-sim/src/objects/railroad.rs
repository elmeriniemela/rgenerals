//! `RailroadBehavior` (RailroadGuideAIUpdate.cpp): a PhysicsBehavior whose update
//! drives a locomotive along the waypoint track nearest it and pulls its hitched
//! carriages behind, stopping at stations and reversing at ping-pong points, and whose
//! collisions shove, crush and kill what stands on the rails.
use super::*;
use std::sync::Arc;

/// FRAMES_UNPULLED_LONG_ENOUGH_TO_UNHITCH.
const FRAMES_UNPULLED_TO_UNHITCH: i32 = 2;
const M: &str = "RailroadBehavior";

/// RailroadBehaviorModuleData.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Data {
    pub locomotive: bool,
    /// CarriageTemplateName, in order.
    pub carriages: Vec<String>,
    pub running_garrison_speed_max: f32,
    pub kill_speed_min: f32,
    pub speed_max: f32,
    pub acceleration: f32,
    pub braking: f32,
    pub friction: f32,
    pub wait_at_station: u32,
}
impl Default for Data {
    fn default() -> Self {
        Self {
            locomotive: false,
            carriages: vec![],
            running_garrison_speed_max: 1.0,
            kill_speed_min: 1.0,
            speed_max: 4.0,
            acceleration: 1.01,
            braking: 0.99,
            friction: 0.97,
            wait_at_station: 150,
        }
    }
}
/// `TrackPoint`: the handle is the waypoint the segment starting here leaves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Point {
    position: [f32; 3],
    from_first: f32,
    handle: usize,
    tunnel: bool,
    station: bool,
    disembark: bool,
    ping_pong: bool,
}
/// `TrainTrack`, shared by the whole train.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    points: Vec<Point>,
    looping: bool,
    length: f32,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Conductor {
    ApplyBrakes,
    WaitAtStation,
    Accelerate,
    Coast,
}
/// `PullInfo`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct Pull {
    direction: f32,
    speed: f32,
    distance: f32,
    hitch: [f32; 3],
    special: Option<usize>,
}
impl Default for Pull {
    fn default() -> Self {
        Self {
            direction: 1.0,
            speed: 0.0,
            distance: 0.0,
            hitch: [0.0; 3],
            special: None,
        }
    }
}
/// RailroadBehavior's per-object state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct State {
    track: Option<Arc<Track>>,
    track_loaded: bool,
    trailer: Option<u32>,
    current_point: Option<usize>,
    wait_timer: i32,
    ever_hitched: bool,
    waiting_in_wings: bool,
    end_of_line: bool,
    locomotive: bool,
    lead: bool,
    wants_lead: i32,
    disembark: bool,
    in_tunnel: bool,
    /// `m_held` (SET_TRAIN_HELD): the train does not leave its station.
    held: bool,
    conductor_state: Conductor,
    anchor: Option<usize>,
    pull: Pull,
    conductor: Pull,
    /// Whether the RunningSound loop should play, and whether it does.
    running: bool,
    sounding: bool,
    /// `m_clicketyClackSound`'s volume, set after each clack (so for the next).
    #[serde(default)]
    clack_volume: Option<f32>,
}
impl State {
    pub fn new(data: &Data) -> Self {
        Self {
            track: None,
            track_loaded: false,
            trailer: None,
            current_point: None,
            wait_timer: 0,
            ever_hitched: false,
            waiting_in_wings: true,
            end_of_line: false,
            locomotive: data.locomotive,
            lead: data.locomotive,
            wants_lead: 0,
            disembark: false,
            in_tunnel: false,
            held: false,
            conductor_state: if data.locomotive {
                Conductor::Accelerate
            } else {
                Conductor::Coast
            },
            anchor: None,
            pull: Pull::default(),
            conductor: Pull::default(),
            running: false,
            sounding: false,
            clack_volume: None,
        }
    }
    /// `RailroadBehavior::isRailroad`: a train on the track with nothing hitched
    /// behind or at its head.
    fn is_railroad(&self) -> bool {
        self.track.is_some()
            && !self.waiting_in_wings
            && !self.end_of_line
            && (self.lead || self.trailer.is_none())
    }
    /// `FindPosByPathDistance`; with `set_state` it also takes the segment's tunnel
    /// flag and, for a locomotive entering a segment, the station, disembark and
    /// ping-pong orders. Returns the position and whether a rail joint was crossed.
    fn find_pos(&mut self, dist: f32, set_state: bool) -> ([f32; 3], bool) {
        let Some(track) = self.track.clone() else {
            return ([0.0; 3], false);
        };
        self.waiting_in_wings = false;
        let length = track.length;
        let mut actual = dist;
        if track.looping {
            while actual < 0.0 {
                actual += length;
            }
            while actual > length {
                actual -= length;
            }
        } else {
            if dist < 0.0 {
                self.waiting_in_wings = true;
            } else if dist >= length {
                self.end_of_line = true;
            }
            actual = dist.min(length).max(0.0);
        }
        let mut pos = [0.0; 3];
        let mut clack = false;
        for (i, this) in track.points.iter().enumerate() {
            if this.from_first >= actual {
                continue;
            }
            let Some(next) = track.points.get(i + 1).filter(|n| n.from_first > actual) else {
                pos = this.position;
                continue;
            };
            let edge = self.current_point != Some(this.handle);
            if set_state {
                self.in_tunnel = this.tunnel;
                if self.locomotive && edge {
                    self.current_point = Some(this.handle);
                    if this.station {
                        self.conductor_state = Conductor::ApplyBrakes;
                        self.disembark = false;
                        self.running = false;
                    } else if this.disembark {
                        self.conductor_state = Conductor::ApplyBrakes;
                        self.disembark = true;
                        self.running = false;
                    } else if this.ping_pong && self.conductor.special != Some(this.handle) {
                        self.conductor.special = Some(this.handle);
                        self.conductor_state = Conductor::ApplyBrakes;
                        self.disembark = false;
                        self.running = false;
                        self.conductor.direction = -self.conductor.direction;
                    }
                }
                clack = edge && !self.in_tunnel;
            }
            let difference = actual - this.from_first;
            let mut delta =
                std::array::from_fn::<f32, 3, _>(|k| next.position[k] - this.position[k]);
            let len = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
            if len > 0.0 {
                delta = delta.map(|v| v / len);
            }
            pos = std::array::from_fn(|k| this.position[k] + delta[k] * difference);
            return (pos, clack);
        }
        (pos, clack)
    }
}
impl World {
    fn rail(&self, id: u32) -> Option<&State> {
        self.object(id)?.rail.as_deref()
    }
    fn rail_mut(&mut self, id: u32) -> Option<&mut State> {
        let index = self.index(id)?;
        self.objects[index].as_mut()?.rail.as_deref_mut()
    }
    fn rail_data(&self, id: u32) -> Option<Data> {
        self.object(id)?.modules.iter().find_map(|m| match m {
            ModuleData::Railroad { data, .. } => Some(data.clone()),
            _ => None,
        })
    }
    /// The object's RailroadBehavior reports `isRailroad`.
    /// `RailroadBehavior::setHeld`.
    pub(super) fn set_train_held(&mut self, id: u32, held: bool) {
        if let Some(s) = self.rail_mut(id) {
            s.held = held;
        }
    }
    pub(super) fn is_railroad(&self, id: u32) -> bool {
        self.rail(id).is_some_and(State::is_railroad)
    }
    fn rail_sound(&mut self, id: u32, field: &'static str) {
        self.sound(id, SoundSource::module(M, field), None, None);
    }
    fn rail_sound_at_volume(&mut self, id: u32, field: &'static str, volume: Option<f32>) {
        self.sound(id, SoundSource::module(M, field), None, None);
        if let Some(Notice::Sound { volume: v, .. }) = self.notices.last_mut() {
            *v = volume;
        }
    }
    /// The RunningSound loop follows `running`: one add when it starts, one remove.
    fn sync_running(&mut self, id: u32) {
        let Some(s) = self.rail_mut(id) else { return };
        if s.running != s.sounding {
            s.sounding = s.running;
            let on = s.running;
            self.sound_loop(id, SoundSource::module(M, "RunningSound"), on);
        }
    }
    /// `loadTrackData`: the waypoint nearest the locomotive anchors the track, which
    /// follows each waypoint's first link until it ends or returns to the anchor.
    fn load_track(&mut self, id: u32) {
        let Some(p) = self.object(id).map(|o| o.position) else {
            return;
        };
        let ground = |w: &crate::triggers::Waypoint| {
            [
                w.position[0],
                w.position[1],
                self.ground_height(w.position[0], w.position[1]),
            ]
        };
        let anchor = match self.rail(id).and_then(|s| s.anchor) {
            Some(a) => Some(a),
            None => {
                let mut closest = 99_999.9_f32;
                let mut anchor = None;
                for (i, w) in self.waypoints.iter().enumerate() {
                    let q = ground(w);
                    let d = ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2))
                        .sqrt();
                    if closest > d {
                        closest = d;
                        anchor = Some(i);
                    }
                }
                anchor
            }
        };
        let Some(anchor) = anchor else { return };
        let ends = |i: usize, suffix: &str| self.waypoints[i].name.ends_with(suffix);
        let mut points = vec![Point {
            position: ground(&self.waypoints[anchor]),
            from_first: 0.0,
            handle: anchor,
            tunnel: ends(anchor, "Tunnel"),
            station: ends(anchor, "Station"),
            disembark: ends(anchor, "Disembark"),
            ping_pong: false,
        }];
        let (mut length, mut looping) = (0.0, false);
        let mut scanner = anchor;
        while let Some(&next) = self.waypoints[scanner].links.first() {
            let (from, to) = (
                ground(&self.waypoints[scanner]),
                ground(&self.waypoints[next]),
            );
            length +=
                ((from[0] - to[0]).powi(2) + (from[1] - to[1]).powi(2) + (from[2] - to[2]).powi(2))
                    .sqrt();
            points.push(Point {
                position: to,
                from_first: length,
                handle: scanner,
                tunnel: ends(next, "Tunnel"),
                station: ends(next, "Station"),
                disembark: ends(scanner, "Disembark"),
                ping_pong: ends(scanner, "PingPong"),
            });
            scanner = next;
            if scanner == anchor {
                looping = true;
                break;
            }
            // Bound malformed links that cycle without returning to the anchor.
            if points.len() > self.waypoints.len() + 1 {
                break;
            }
        }
        let track = Arc::new(Track {
            points,
            looping,
            length,
        });
        let s = self.rail_mut(id).unwrap();
        s.anchor = Some(anchor);
        s.track = Some(track);
    }
    /// PartitionFilterIsValidCarriage via getClosestObject(FROM_CENTER_2D) within two
    /// major radii of the hitch behind the object.
    fn closest_carriage(&self, id: u32) -> Option<u32> {
        let o = self.object(id)?;
        let radius = self.retained.geometries[o.template].major * 2.0;
        let dir = self.heading(id);
        let hitch = [
            o.position[0] - dir[0] * radius,
            o.position[1] - dir[1] * radius,
            o.position[2],
        ];
        let partition = self.partition.as_ref()?;
        partition.closest(
            id,
            hitch,
            radius,
            |other| {
                let t = self.object(other)?;
                Some((t.position[0] - hitch[0]).powi(2) + (t.position[1] - hitch[1]).powi(2))
            },
            |other| {
                let t = self.object(other).unwrap();
                t.rail.as_ref().is_some_and(|r| !r.ever_hitched) && self.allied(o, t)
            },
        )
    }
    /// ThingFactory::newObject of a carriage on the locomotive's team.
    fn new_carriage(&mut self, name: &str, locomotive: u32) -> Option<u32> {
        let (player, team, instance) = {
            let o = self.object(locomotive)?;
            (o.actor.player, o.team, o.team_instance)
        };
        let id = self.new_payload_object(name, player, [0.0; 3], 0.0)?;
        let index = self.index(id).unwrap();
        let o = self.objects[index].as_mut().unwrap();
        o.producer = locomotive;
        o.team = team;
        o.set_team_instance(instance, &mut self.team_joins);
        Some(id)
    }
    /// `hitchNewCarriagebyTemplate` / `hitchNewCarriagebyProximity`'s shared start:
    /// the carriage inherits the track and can no longer be hitched by another train.
    fn hitch(&mut self, id: u32, track: &Arc<Track>) -> bool {
        match self.rail_mut(id) {
            Some(s) if !s.locomotive => {
                s.track = Some(track.clone());
                s.ever_hitched = true;
                true
            }
            _ => false,
        }
    }
    /// `createCarriages`: a carriage already behind the locomotive starts a chain
    /// hitched by proximity; otherwise the CarriageTemplateName list is built.
    fn create_carriages(&mut self, id: u32, data: &Data) {
        let Some(track) = self.rail(id).and_then(|s| s.track.clone()) else {
            return;
        };
        let close = self
            .rail(id)
            .and_then(|s| s.trailer)
            .filter(|&t| self.object(t).is_some())
            .or_else(|| self.closest_carriage(id));
        let Some(first) = data.carriages.first() else {
            return;
        };
        let first = match close {
            Some(c) => Some(c),
            None => self.new_carriage(first, id),
        };
        let Some(first) = first else { return };
        if let Some(i) = self.index(first) {
            self.objects[i].as_mut().unwrap().producer = id;
        }
        self.rail_mut(id).unwrap().trailer = Some(first);
        if close.is_some() {
            // hitchNewCarriagebyProximity down the chain.
            let mut car = first;
            while self.hitch(car, &track) {
                let next = self
                    .rail(car)
                    .and_then(|s| s.trailer)
                    .filter(|&t| self.object(t).is_some())
                    .or_else(|| self.closest_carriage(car));
                let Some(next) = next else { break };
                if let Some(i) = self.index(next) {
                    self.objects[i].as_mut().unwrap().producer = car;
                }
                self.rail_mut(car).unwrap().trailer = Some(next);
                car = next;
            }
        } else {
            // hitchNewCarriagebyTemplate down the list.
            let mut car = first;
            for name in &data.carriages[1..] {
                if !self.hitch(car, &track) {
                    return;
                }
                let Some(next) = self.new_carriage(name, id) else {
                    return;
                };
                self.rail_mut(car).unwrap().trailer = Some(next);
                car = next;
            }
            self.hitch(car, &track);
        }
    }
    /// `makeAWallOutOfThisTrain`: the whole train's footprints become (or stop
    /// being) pathfinding obstacles.
    fn train_wall(&mut self, id: u32, on: bool) {
        let mut car = Some(id);
        let mut seen = std::collections::BTreeSet::new();
        while let Some(c) = car.filter(|c| seen.insert(*c)) {
            let Some(index) = self.index(c) else { break };
            if let Some(fp) = self.footprint(index)
                && let Some(finder) = self.pathfinder.as_mut()
            {
                finder.wall_from_footprint(&fp, on, self.tick);
            }
            car = self.rail(c).and_then(|s| s.trailer);
        }
    }
    /// `disembark`: every carriage orders its passengers out.
    fn train_disembark(&mut self, id: u32) {
        let mut car = Some(id);
        let mut seen = std::collections::BTreeSet::new();
        while let Some(c) = car.filter(|c| seen.insert(*c)) {
            if self.object(c).is_none() {
                break;
            }
            self.order_passengers_out(c, CommandSource::Ai);
            car = self.rail(c).and_then(|s| s.trailer);
        }
    }
    /// `updatePositionTrackDistance`: the carriage's rear sits two major radii behind
    /// its puller's hitch, turned toward the hitch about its rear, on the ground
    /// unless the segment is a tunnel or bridge.
    fn update_track_position(&mut self, id: u32, puller: Pull) -> Pull {
        let Some(o) = self.object(id) else {
            return puller;
        };
        let radius = self.retained.geometries[o.template].major;
        let s = self.rail_mut(id).unwrap();
        let mut mine = s.pull;
        mine.distance = puller.distance - radius * 2.0;
        mine.speed = puller.speed;
        mine.direction = puller.direction;
        mine.hitch = s.find_pos(mine.distance, false).0;
        let (car, clack) = s.find_pos(mine.distance, true);
        let in_tunnel = s.in_tunnel;
        s.pull = mine;
        if clack {
            // FindPosByPathDistance plays the clack, then sets its volume to the
            // conductor's speed / 10 (an assumed top speed): the next clack uses it.
            let s = self.rail_mut(id).unwrap();
            let volume = s.clack_volume.replace(s.conductor.speed / 10.0);
            self.rail_sound_at_volume(id, "ClicketyClackSound", volume);
        }
        let position = self.object(id).unwrap().position;
        let dir = self.heading(id);
        let turn = [position[0] - dir[0] * radius, position[1] - dir[1] * radius];
        let desired =
            rgenerals_compat::numeric::atan2(puller.hitch[1] - turn[1], puller.hitch[0] - turn[0]);
        let rel = super::topple::angle_diff(desired, self.heading_of(id));
        let angle = super::topple::normalize_angle(self.heading_of(id) + rel);
        let (c, s) = (
            rgenerals_compat::numeric::cos(rel),
            rgenerals_compat::numeric::sin(rel),
        );
        let (dx, dy) = (position[0] - turn[0], position[1] - turn[1]);
        let mut p = [
            car[0] + c * dx - s * dy,
            car[1] + s * dx + c * dy,
            position[2],
        ];
        if !in_tunnel {
            p[2] = self.ground_height(turn[0], turn[1]);
        }
        if let Some(part) = self.partition.as_mut() {
            part.set_transform(id, position, angle)
                .expect("bounded train angle");
        }
        self.set_position(id, p).expect("bounded train position");
        mine
    }
    fn heading_of(&self, id: u32) -> f32 {
        self.partition
            .as_ref()
            .and_then(|p| p.entry(id))
            .map_or(0.0, |e| e.angle)
    }
    /// `getPulled` down the chain behind `id`, which has just placed itself.
    fn pull_trailers(&mut self, id: u32) {
        let mut car = id;
        let mut seen = std::collections::BTreeSet::from([id]);
        loop {
            let Some(s) = self.rail(car) else { return };
            let trailer = s.trailer.filter(|t| self.object(*t).is_some());
            let Some(trailer) = trailer else {
                let end = s.end_of_line;
                self.rail_mut(car).unwrap().trailer = None;
                if end {
                    self.queue_destroy(car);
                }
                return;
            };
            if !seen.insert(trailer) {
                return;
            }
            let info = self.rail(car).unwrap().pull;
            let Some(t) = self.rail_mut(trailer) else {
                return;
            };
            t.wants_lead = 0;
            if t.track.is_none() {
                return;
            }
            t.conductor = info;
            self.update_track_position(trailer, info);
            car = trailer;
        }
    }
    /// `RailroadBehavior::update`.
    pub(super) fn update_railroad(&mut self, index: usize) -> u32 {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        let Some(data) = self.rail_data(id) else {
            return SLEEP_FOREVER;
        };
        let s = self.rail(id).unwrap();
        if !s.track_loaded && s.locomotive {
            self.load_track(id);
            if self.rail(id).unwrap().track.is_some() {
                self.create_carriages(id, &data);
            }
            self.rail_mut(id).unwrap().track_loaded = true;
        }
        if self.rail(id).unwrap().track.is_none() {
            return SLEEP_NONE;
        }
        let s = self.rail_mut(id).unwrap();
        let (mut wall, mut disembark, mut whistle) = (None, false, false);
        if s.locomotive {
            match s.conductor_state {
                Conductor::ApplyBrakes => {
                    s.conductor.speed *= data.braking;
                    if s.conductor.speed.abs() < 0.1 {
                        s.conductor.speed = 0.0;
                        s.wait_timer = data.wait_at_station as i32;
                        s.conductor_state = Conductor::WaitAtStation;
                        wall = Some(true);
                        disembark = std::mem::take(&mut s.disembark);
                    }
                }
                Conductor::WaitAtStation => {
                    s.wait_timer -= 1;
                    if s.wait_timer <= 0 && !s.held {
                        s.conductor_state = Conductor::Accelerate;
                        s.conductor.speed = 0.05 * s.conductor.direction;
                        s.running = true;
                        wall = Some(false);
                    } else if s.wait_timer == (data.wait_at_station / 4) as i32 {
                        whistle = true;
                    }
                }
                Conductor::Accelerate => {
                    s.conductor.speed += 0.02 * s.conductor.direction;
                    s.conductor.speed *= data.acceleration;
                    s.conductor.speed = s.conductor.speed.clamp(-data.speed_max, data.speed_max);
                    s.running = true;
                }
                Conductor::Coast => {}
            }
        }
        if let Some(on) = wall {
            self.train_wall(id, on);
        }
        if disembark {
            self.train_disembark(id);
        }
        if whistle {
            self.rail_sound(id, "WhistleSound");
        }
        let s = self.rail_mut(id).unwrap();
        // Still unpulled after this many frames: the puller is gone.
        if s.wants_lead > FRAMES_UNPULLED_TO_UNHITCH {
            s.lead = true;
        }
        if s.lead {
            if s.conductor_state == Conductor::Coast {
                s.conductor.speed *= data.friction;
                s.running = false;
            }
            let track = s.track.clone().unwrap();
            s.conductor.distance += s.conductor.speed;
            if track.looping {
                while s.conductor.distance > track.length {
                    s.conductor.distance -= track.length;
                }
                while s.conductor.distance < 0.0 {
                    s.conductor.distance += track.length;
                }
            }
            let distance = s.conductor.distance;
            s.conductor.hitch = s.find_pos(distance, false).0;
            let conductor = s.conductor;
            self.update_track_position(id, conductor);
            self.pull_trailers(id);
        } else if s.wants_lead <= FRAMES_UNPULLED_TO_UNHITCH {
            s.wants_lead += 1;
        }
        self.sync_running(id);
        // The drawable: hidden off a non-looping track's ends, OVER_WATER when sunk.
        let Some(index) = self.index(id) else {
            return SLEEP_NONE;
        };
        let o = self.objects[index].as_ref().unwrap();
        let s = o.rail.as_deref().unwrap();
        let hidden = !s.track.as_ref().unwrap().looping && (s.waiting_in_wings || s.end_of_line);
        let p = o.position;
        let over_water = p[2] < self.ground_height(p[0], p[1]) - 3.0;
        let o = self.objects[index].as_mut().unwrap();
        o.conditions.hidden = hidden;
        o.conditions.over_water = over_water;
        SLEEP_NONE
    }
    /// `RailroadBehavior::onCollide`.
    pub(super) fn railroad_on_collide(&mut self, id: u32, other: u32) {
        let (Some(s), Some(data)) = (self.rail(id).cloned(), self.rail_data(id)) else {
            return;
        };
        if s.waiting_in_wings || s.end_of_line || self.object(other).is_none() {
            return;
        }
        if self.is_railroad(other) {
            if s.locomotive {
                // Rear-ended a stranded train.
                self.kill_object(other);
            } else if s.lead {
                // A coasting carriage ran into another.
                self.kill_object(other);
                self.kill_object(id);
            }
            return;
        }
        let t = self.object(other).unwrap();
        let template = &self.templates[t.template];
        let structure = template.is_kind_of("STRUCTURE");
        let nasty = [
            "FS_POWER",
            "FS_FACTORY",
            "FS_BASE_DEFENSE",
            "FS_TECHNOLOGY",
            "REBUILD_HOLE",
        ]
        .iter()
        .any(|k| template.is_kind_of(k));
        let trap = t
            .modules
            .iter()
            .any(|m| matches!(m, ModuleData::DemoTrap { .. }));
        if structure {
            if nasty {
                self.train_impact_sound(id, other);
                self.kill_object(other);
                return;
            }
            if trap {
                // A demo trap only detonates on the train once it is built.
                if !self.under_construction_site(other) {
                    self.kill_object(id);
                }
                self.train_impact_sound(id, other);
                self.kill_object(other);
                return;
            }
        }
        if !self.physics.contains_key(&other) {
            return;
        }
        let t = self.object(other).unwrap();
        if s.conductor_state == Conductor::WaitAtStation
            && s.pull.speed < data.running_garrison_speed_max
            && t.ai.as_ref().and_then(|a| a.enter_target()) == Some(id)
        {
            return;
        }
        if t.contained_by == Some(id) {
            return;
        }
        let infantry = self.templates[t.template].is_kind_of("INFANTRY");
        let o = self.object(id).unwrap();
        let (us, them) = (o.position, t.position);
        let us_radius = self.retained.geometries[o.template].major;
        let them_radius = self.retained.geometries[t.template].major;
        let dir = self.heading(id);
        let mut dlt = [them[0] - us[0], them[1] - us[1], them[2] - us[2]];
        self.rail_sound(id, "WhistleSound");
        let dist = (dlt[0] * dlt[0] + dlt[1] * dlt[1] + dlt[2] * dlt[2]).sqrt();
        let mut overlap = us_radius + them_radius - dist + 1.0;
        if dist > 0.0 {
            dlt = dlt.map(|v| v / dist);
        }
        let mut them = them;
        if !infantry {
            overlap /= 4.0;
            them = std::array::from_fn(|k| them[k] + dlt[k] * overlap);
            self.set_position(other, them).expect("bounded shove");
        }
        let speed = s.pull.speed;
        if s.conductor_state == Conductor::WaitAtStation
            || (s.conductor_state == Conductor::Coast && speed < data.running_garrison_speed_max)
            || !s.locomotive
        {
            // Let boarders pass through.
            return;
        }
        let mut delta = dlt;
        let dot = delta[0] * dir[0] + delta[1] * dir[1];
        if Self::effectively_dead(self.object(other).unwrap()) {
            // Debris is run over, not shoved.
            delta = delta.map(|v| v * 0.3_f32.min(speed * 0.66));
        } else {
            delta = delta.map(|v| v * 1.4_f32.min(speed * 0.66));
            if speed >= data.kill_speed_min {
                self.kill_object(other);
                let pitch = self.random.logic.real(-0.03, 0.03);
                let roll = self.random.logic.real(-0.03, 0.03);
                if let Some((_, p)) = self.physics.get_mut(&other) {
                    p.set_pitch_rate(pitch);
                    p.set_roll_rate(roll);
                }
            } else {
                self.train_impact_sound(id, other);
                self.damage_from(
                    other,
                    id,
                    speed * 10.0,
                    crate::damage_types::DamageType::Crush,
                    "CRUSHED",
                );
            }
        }
        let Some(t) = self.object(other) else { return };
        let mut heft = t.position;
        heft[2] = heft[2].max(self.ground_height(heft[0], heft[1]) + 2.0);
        self.set_position(other, heft).expect("bounded heft");
        delta[2] = self.random.logic.real(0.05, speed / 10.0);
        delta = delta.map(|v| v * dot);
        let Some((_, p)) = self.physics.get_mut(&other) else {
            return;
        };
        if !(infantry && p.velocity_magnitude() > 5.0) {
            p.add_velocity(delta);
        }
        p.set_allow_to_fall(true);
        p.set_allow_bounce(true);
        p.set_airborne_friction(true);
        // The deviation from the train's centerline spins what it hits ahead.
        let cross = [dir[1], -dir[0]];
        let len = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
        let n = if len > 0.0 {
            delta.map(|v| v / len)
        } else {
            delta
        };
        let deviation = cross[0] * n[0] + cross[1] * n[1];
        if dot > 0.0 {
            p.set_yaw_rate(deviation * -0.06 * speed);
        }
    }
    /// `playImpactSound`: the victim's PhysicsBehavior BounceSound, or the train's
    /// default by the victim's kind, its volume scaled down for slow and light
    /// victims (MuLaw of the averaged speed and mass against 0.25 and 50).
    fn train_impact_sound(&mut self, id: u32, victim: u32) {
        let Some(t) = self.object(victim) else { return };
        let bounce = t
            .modules
            .iter()
            .any(|m| matches!(m, ModuleData::Physics { bounce: true, .. }));
        let player = Some(t.actor.player);
        let kind = |k| self.templates[t.template].is_kind_of(k);
        let field = if bounce {
            None
        } else if kind("INFANTRY") {
            Some("MeatyBounceSound")
        } else if kind("HUGE_VEHICLE") || kind("STRUCTURE") {
            Some("BigMetalBounceSound")
        } else if kind("VEHICLE") {
            Some("SmallMetalBounceSound")
        } else {
            return;
        };
        let physics = self
            .physics
            .get(&victim)
            .map(|(_, p)| (p.velocity_magnitude(), p.mass()));
        let volume = impact_volume(physics);
        match field {
            None => {
                let source = SoundSource::module("PhysicsBehavior", "BounceSound");
                self.sound(victim, source, None, player);
            }
            Some(field) => {
                self.sound_of(victim, id, SoundSource::module(M, field), None, player);
            }
        }
        // The notice just pushed (both objects exist).
        if let Some(Notice::Sound { volume: v, .. }) = self.notices.last_mut() {
            *v = Some(volume);
        }
    }
}

/// `playImpactSound`'s volume: the victim's speed and mass averaged with the normals
/// (0.25 and 50, which also cap them), each through Statistics.cpp's MuLaw (mu 500)
/// and NormalizeToRange(-1, 1, 0.25, 1), multiplied.
fn impact_volume(physics: Option<(f32, f32)>) -> f32 {
    const NORMAL_VEL_Z: f32 = 0.25;
    const NORMAL_MASS: f32 = 50.0;
    let (mut vel, mut mass) = (NORMAL_VEL_Z, NORMAL_MASS);
    if let Some((speed, m)) = physics {
        vel = (vel + speed.abs()) / 2.0;
        mass = (mass + m.abs()) / 2.0;
    }
    let mu_law = |value: f32, max: f32| {
        let test = (value.clamp(0.0, max) - max / 2.0) / (max / 2.0);
        let sign = if test > 0.0 {
            1.0
        } else if test < 0.0 {
            -1.0
        } else {
            0.0
        };
        sign * rgenerals_compat::numeric::ln(1.0 + 500.0 * test.abs())
            / rgenerals_compat::numeric::ln(501.0)
    };
    let normalize = |v: f32| (v + 1.0) / 2.0 * 0.75 + 0.25;
    normalize(mu_law(vel, NORMAL_VEL_Z)) * normalize(mu_law(mass, NORMAL_MASS))
}

#[cfg(test)]
mod impact_tests {
    use super::impact_volume;
    /// Source-derived playImpactSound: a victim without physics plays at full volume;
    /// a standing light one averages down to half speed (MuLaw 0, so 0.625) and
    /// quarter-ish mass, which MuLaw's steep curve keeps well above the 0.25 floor.
    #[test]
    fn train_impact_volume_follows_victim_speed_and_mass() {
        assert!((impact_volume(None) - 1.0).abs() < 1e-6);
        let standing_heavy = impact_volume(Some((0.0, 50.0)));
        assert!((standing_heavy - 0.625).abs() < 1e-6, "{standing_heavy}");
        let light = impact_volume(Some((0.0, 10.0)));
        assert!(light < standing_heavy && light > 0.25, "{light}");
        assert!((impact_volume(Some((9.0, 900.0))) - 1.0).abs() < 1e-6);
    }
}
