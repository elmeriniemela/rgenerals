//! `WaveGuideUpdate` and `DamDie`: the dam-break flood. A WAVEGUIDE object disables
//! itself (DISABLED_DEFAULT) on its first update; a dying dam's DamDie clears that on
//! every waveguide. After WaveDelay the wave orients along the "WaveGuide1" waypoint
//! path, jumps to its start and follows it (`aiFollowWaypointPath` with a path extra
//! distance of ten cells). Each frame its parabolic front of shape points, put
//! through the object's transform onto the ground, floods everything behind them
//! within DamageRadius below PreferredHeight (bridges at any height, bridge towers
//! and waveguides never): the first time, the victim becomes WET (FLOODED), topples
//! without bounce or FX and takes DamageAmount of WATER damage with DEATH_FLOODED.
//! Near its path's end it is destroyed. The water grid push, wave spray, shore and
//! splash particles, the looping sound and the bridge art swap are client side.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use super::*;
use crate::scheduler::SLEEP_NONE;

/// `MAX_WAVEGUIDE_SHAPE_POINTS`.
const MAX_SHAPE_POINTS: usize = 64;
/// `PATH_EXTRA_DISTANCE`: ten pathfind cells.
const PATH_EXTRA_DISTANCE: f32 = 10.0 * crate::pathfinding::CELL_SIZE;
const LOGICFRAMES_PER_SECOND: f32 = 30.0;

/// WaveGuideUpdateModuleData's logic fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Data {
    /// WaveDelay in frames.
    pub delay: f32,
    pub y_size: f32,
    pub spacing: f32,
    pub bend: f32,
    pub preferred_height: f32,
    pub damage_radius: f32,
    pub damage_amount: f32,
    pub topple_force: f32,
    pub splash_frequency: i32,
    pub splash_sound: String,
}

/// WaveGuideUpdate's state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct State {
    need_disable: bool,
    active_frame: u32,
    initialized: bool,
    splash_frame: u32,
    final_destination: [f32; 3],
    /// `m_shapePoints` in object space.
    shape: Vec<[f32; 3]>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            need_disable: true,
            active_frame: 0,
            initialized: false,
            splash_frame: 0,
            final_destination: [0.0; 3],
            shape: vec![],
        }
    }
}

/// `computeWaveShapePoints`: a parabola (x = -y² / bend) or a line across YSize,
/// stepping whole units of LinearWaveSpacing from -YSize/2 (integers, as the original).
pub fn shape_points(data: &Data) -> Vec<[f32; 3]> {
    let half = (data.y_size / 2.0) as i32;
    let mut points = vec![];
    let mut y = -half;
    while y < half && points.len() < MAX_SHAPE_POINTS {
        let x = if data.bend != 0.0 {
            -((y * y) as f32) / data.bend
        } else {
            0.0
        };
        points.push([x, y as f32, 0.0]);
        // `y += m_linearWaveSpacing` converts the sum back to an Int.
        y = (y as f32 + data.spacing) as i32;
        if data.spacing <= 0.0 {
            break;
        }
    }
    points
}

impl World {
    /// `DamDie::onDie`: clears DISABLED_DEFAULT on every waveguide.
    pub(super) fn dam_die(&mut self) {
        for o in self.objects.iter_mut().flatten() {
            if self.templates[o.template].is_kind_of("WAVEGUIDE") {
                o.default_disabled = false;
            }
        }
    }
    /// `WaveGuideUpdate::update`.
    pub(super) fn update_wave_guide(&mut self, index: usize, data: &Data) -> u32 {
        let now = self.tick;
        let o = self.objects[index].as_mut().unwrap();
        let id = o.actor.id;
        let state = o.wave_guide.get_or_insert_with(Default::default);
        if state.need_disable {
            state.need_disable = false;
            o.default_disabled = true;
            return SLEEP_NONE;
        }
        if o.disabled(now) {
            return SLEEP_NONE;
        }
        let state = o.wave_guide.as_mut().unwrap();
        if state.active_frame == 0 {
            state.active_frame = now;
        }
        if ((now - state.active_frame) as f32) < data.delay {
            return SLEEP_NONE;
        }
        if !state.initialized {
            if !self.start_wave_guide(id) {
                self.queue_destroy(id);
                return SLEEP_NONE;
            }
            let o = self.objects[index].as_mut().unwrap();
            let state = o.wave_guide.as_mut().unwrap();
            state.shape = shape_points(data);
            state.initialized = true;
        }
        // Every half second a chance of the random splash sound.
        let o = self.objects[index].as_mut().unwrap();
        let state = o.wave_guide.as_mut().unwrap();
        if (now - state.splash_frame) as f32 > LOGICFRAMES_PER_SECOND / 2.0 {
            state.splash_frame = now;
            if self.random.logic.int(1, 100) > data.splash_frequency {
                self.sound(
                    id,
                    SoundSource::Named(data.splash_sound.clone()),
                    None,
                    None,
                );
            }
        }
        let points = self.wave_shape(index);
        let o = self.objects[index].as_ref().unwrap();
        let state = o.wave_guide.as_ref().unwrap();
        let (dx, dy) = (
            state.final_destination[0] - o.position[0],
            state.final_destination[1] - o.position[1],
        );
        if dx * dx + dy * dy <= PATH_EXTRA_DISTANCE * PATH_EXTRA_DISTANCE {
            self.queue_destroy(id);
            return SLEEP_NONE;
        }
        self.wave_damage(&points, data);
        SLEEP_NONE
    }
    /// `startMoving`: a "WaveGuide1" path of single links (its last point the final
    /// destination) orients the wave, puts it on the ground at the start and follows
    /// the path. No such waypoint starts nothing; a branch or a lone point fails.
    fn start_wave_guide(&mut self, id: u32) -> bool {
        let Some(first) = self.waypoint_named("WaveGuide1") else {
            return true;
        };
        let mut seen = BTreeSet::new();
        let mut verify = Some(first);
        let mut last = [0.0; 3];
        while let Some(w) = verify.filter(|w| seen.insert(*w)) {
            let waypoint = &self.waypoints[w];
            if waypoint.links.len() > 1 {
                return false;
            }
            let [x, y] = waypoint.position;
            last = [x, y, 0.0];
            verify = waypoint.links.first().copied();
        }
        if let Some(index) = self.index(id) {
            self.objects[index]
                .as_mut()
                .unwrap()
                .wave_guide
                .as_mut()
                .unwrap()
                .final_destination = last;
        }
        let Some(&next) = self.waypoints[first].links.first() else {
            return false;
        };
        let (from, to) = (
            self.waypoints[first].position,
            self.waypoints[next].position,
        );
        let angle = rgenerals_compat::numeric::atan2(to[1] - from[1], to[0] - from[0]);
        let _ = self.set_orientation(id, angle);
        if self.object(id).is_some_and(|o| o.ai.is_some()) {
            let [x, y] = from;
            let _ = self.set_position(id, [x, y, self.ground_height(x, y)]);
            let index = self.index(id).unwrap();
            let mobile = self.is_mobile(self.objects[index].as_ref().unwrap());
            self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
                ai.follow_waypoint_path(
                    view,
                    id,
                    rng,
                    effects,
                    ctx,
                    first,
                    false,
                    false,
                    false,
                    mobile,
                    CommandSource::Ai,
                )
            });
            let o = self.objects[index].as_mut().unwrap();
            if let Some(m) = o.ai.as_mut().and_then(|ai| ai.motion_mut()) {
                m.set_path_extra_distance(PATH_EXTRA_DISTANCE);
            }
        }
        true
    }
    /// `transformWaveShape`: the shape points through the object's transform, each
    /// on the ground.
    fn wave_shape(&self, index: usize) -> Vec<[f32; 3]> {
        let o = self.objects[index].as_ref().unwrap();
        let mut m = self
            .object_transform(o.actor.id)
            .unwrap_or(crate::matrix::IDENTITY);
        for (row, v) in m.0.iter_mut().zip(o.position) {
            row[3] = v;
        }
        let shape = &o.wave_guide.as_ref().unwrap().shape;
        shape
            .iter()
            .map(|&p| {
                let r = m.rotate_vector(p);
                let t = m.translation();
                let (x, y) = (r[0] + t[0], r[1] + t[1]);
                [x, y, self.ground_height(x, y)]
            })
            .collect()
    }
    /// `doDamage`. Its "behind the wave" test dots the direction to the victim with
    /// the shape point's world position (not the wave's heading), as the original.
    fn wave_damage(&mut self, points: &[[f32; 3]], data: &Data) {
        for point in points {
            let Some(partition) = self.partition.as_ref() else {
                return;
            };
            let found = partition.in_range(*point, data.damage_radius, |other| {
                let o = self.object(other)?;
                let (dx, dy) = (o.position[0] - point[0], o.position[1] - point[1]);
                Some(dx * dx + dy * dy)
            });
            // The original iterator lists the last encountered first.
            for (other, _) in found.into_iter().rev() {
                let Some(o) = self.object(other) else {
                    continue;
                };
                let t = &self.templates[o.template];
                if t.is_kind_of("WAVEGUIDE") || t.is_kind_of("BRIDGE_TOWER") {
                    continue;
                }
                if o.position[2] > data.preferred_height && !t.is_kind_of("BRIDGE") {
                    continue;
                }
                let (dx, dy) = (o.position[0] - point[0], o.position[1] - point[1]);
                let length = (dx * dx + dy * dy).sqrt();
                let v = if length > 0.0 {
                    [dx / length, dy / length]
                } else {
                    [0.0; 2]
                };
                if v[0] * point[0] + v[1] * point[1] >= 0.0 || o.wet {
                    continue;
                }
                let index = self.index(other).unwrap();
                self.objects[index].as_mut().unwrap().wet = true;
                self.topple(
                    index,
                    [dx, dy],
                    data.topple_force,
                    super::topple::NO_BOUNCE | super::topple::NO_FX,
                );
                // Sourced by the wave, which no score or retaliation sees.
                self.attempt_damage(
                    other,
                    data.damage_amount,
                    crate::damage_types::DamageType::Water,
                    "FLOODED",
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived computeWaveShapePoints for the stock WaveGuide: a parabola
    /// across YSize 650 in steps of 15 from -325, capped at 64 points.
    #[test]
    fn stock_wave_shape_is_a_parabola_across_the_valley() {
        let data = Data {
            delay: 22.5,
            y_size: 650.0,
            spacing: 15.0,
            bend: 500.0,
            preferred_height: 37.3,
            damage_radius: 25.0,
            damage_amount: 99999.0,
            topple_force: 0.25,
            splash_frequency: 50,
            splash_sound: "WaveRandomSplash".into(),
        };
        let points = shape_points(&data);
        assert_eq!(points.len(), 44);
        assert_eq!(points[0], [-(325.0 * 325.0) / 500.0, -325.0, 0.0]);
        assert_eq!(points[1][1], -310.0);
        assert_eq!(points[43], [-(320.0f32 * 320.0) / 500.0, 320.0, 0.0]);
        let flat = shape_points(&Data { bend: 0.0, ..data });
        assert!(flat.iter().all(|p| p[0] == 0.0));
    }

    /// Synthetic DamDie and doDamage: the dam's death enables the disabled waveguide;
    /// a shape point floods (WET, toppled, killed by WATER) the low unit on its far
    /// side once, spares the one on its near side and anything above PreferredHeight.
    #[test]
    fn dam_death_enables_the_wave_and_the_wave_floods_low_units_once() {
        use crate::objects::bonus::tests::{spec, world};
        let body = || ModuleSpec {
            interfaces: MODULEINTERFACE_BODY,
            ..spec(
                ModuleData::ActiveBody {
                    tag: "body".into(),
                    max_health: 100.0,
                    initial_health: 100.0,
                    hive: vec![],
                    swallow: vec![],
                    subdual: None,
                    life: Default::default(),
                },
                vec![],
            )
        };
        let templates = vec![
            ThingTemplate {
                name: "wave".into(),
                kind_of: vec!["WAVEGUIDE".into()],
                ..Default::default()
            },
            ThingTemplate {
                name: "tank".into(),
                kind_of: vec!["VEHICLE".into()],
                modules: vec![body()],
                ..Default::default()
            },
        ];
        let sphere = crate::partition::Geometry {
            shape: crate::partition::Shape::Sphere,
            small: true,
            major: 1.0,
            minor: 1.0,
        };
        let mut w = world(
            templates,
            &[sphere, sphere],
            &[
                ("wave", [10.0, 10.0, 0.0]),
                ("tank", [95.0, 95.0, 0.0]),
                ("tank", [105.0, 105.0, 0.0]),
                ("tank", [95.0, 100.0, 50.0]),
            ],
        );
        let i = w.index(1).unwrap();
        w.objects[i].as_mut().unwrap().default_disabled = true;
        w.dam_die();
        assert!(!w.object(1).unwrap().default_disabled);
        let data = Data {
            delay: 0.0,
            y_size: 0.0,
            spacing: 15.0,
            bend: 0.0,
            preferred_height: 37.3,
            damage_radius: 25.0,
            damage_amount: 99999.0,
            topple_force: 0.25,
            splash_frequency: 50,
            splash_sound: String::new(),
        };
        w.wave_damage(&[[100.0, 100.0, 0.0]], &data);
        assert!(w.object(2).unwrap().wet);
        assert!(w.object(2).unwrap().actor.health <= 0.0);
        assert!(
            !w.object(3).unwrap().wet,
            "the near side is spared (the dot quirk)"
        );
        assert!(!w.object(4).unwrap().wet, "above PreferredHeight");
        assert_eq!(w.object(3).unwrap().actor.health, 100.0);
    }
}
