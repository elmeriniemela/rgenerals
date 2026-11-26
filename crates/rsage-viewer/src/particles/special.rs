//! ParticleUplinkCannonUpdate client effects and W3DLaserDraw beams.
use super::*;
use rsage_sim::objects::{Notice, payload::CannonStatus};
fn number(f: &[Entry], n: &str, d: f32) -> f32 {
    last(f, n)
        .and_then(|v| reals(v).first().copied())
        .unwrap_or(d)
}
fn name(f: &[Entry], n: &str) -> String {
    last(f, n)
        .and_then(text)
        .filter(|n| !n.eq_ignore_ascii_case("None"))
        .unwrap_or_default()
        .to_owned()
}
#[derive(Debug)]
struct Cannon {
    outer: String,
    count: usize,
    connector: String,
    fire: String,
    flares: [String; 3],
    connectors: [String; 2],
    connector_flares: [String; 2],
    base: [String; 3],
    beam: String,
    launch: String,
    hit: String,
    launch_delay: u32,
    scorches: u32,
    scorch_scale: f32,
    travel: u32,
    grow: u32,
    firing: u32,
}
#[derive(Debug)]
struct Laser {
    texture: String,
    aspect: f32,
    beams: u32,
    width: [f32; 2],
    color: [[f32; 4]; 2],
    tile: bool,
    scroll: f32,
    tiling: f32,
    segments: u32,
    arc: f32,
    overlap: f32,
    /// DeletionUpdate MinLifetime and MaxLifetime in frames.
    lifetime: [u32; 2],
}
#[derive(Default, Debug)]
pub struct Library {
    cannons: Vec<Option<Cannon>>,
    lasers: HashMap<String, Laser>,
    /// AssistedTargetingUpdate LaserToTarget per template.
    assist: Vec<String>,
}
impl Library {
    pub fn load(
        catalog: &Catalog,
        templates: &[rsage_sim::objects::ThingTemplate],
        vfs: &rsage_assets::vfs::VirtualFileSystem,
    ) -> Self {
        let Ok(things) = rsage_assets::data::Things::build(catalog) else {
            return Self::default();
        };
        let cannons = templates
            .iter()
            .map(|t| {
                let thing = things.get(&t.name)?;
                let f = &thing
                    .behaviors
                    .iter()
                    .find(|m| m.module.name == "ParticleUplinkCannonUpdate")?
                    .module
                    .fields;
                Some(Cannon {
                    outer: name(f, "OuterEffectBoneName").to_ascii_lowercase(),
                    count: number(f, "OuterEffectNumBones", 0.0) as usize,
                    connector: name(f, "ConnectorBoneName").to_ascii_lowercase(),
                    fire: name(f, "FireBoneName").to_ascii_lowercase(),
                    flares: [
                        "OuterNodesLightFlareParticleSystem",
                        "OuterNodesMediumFlareParticleSystem",
                        "OuterNodesIntenseFlareParticleSystem",
                    ]
                    .map(|n| name(f, n)),
                    connectors: ["ConnectorMediumLaserName", "ConnectorIntenseLaserName"]
                        .map(|n| name(f, n)),
                    connector_flares: ["ConnectorMediumFlare", "ConnectorIntenseFlare"]
                        .map(|n| name(f, n)),
                    base: [
                        "LaserBaseLightFlareParticleSystemName",
                        "LaserBaseMediumFlareParticleSystemName",
                        "LaserBaseIntenseFlareParticleSystemName",
                    ]
                    .map(|n| name(f, n)),
                    beam: name(f, "ParticleBeamLaserName"),
                    launch: name(f, "BeamLaunchFX"),
                    hit: name(f, "GroundHitFX"),
                    launch_delay: number(f, "DelayBetweenLaunchFX", 0.0) as u32,
                    scorches: number(f, "TotalScorchMarks", 0.0) as u32,
                    scorch_scale: number(f, "ScorchMarkScalar", 1.0),
                    travel: number(f, "BeamTravelTime", 0.0) as u32,
                    grow: number(f, "WidthGrowTime", 0.0) as u32,
                    firing: number(f, "TotalFiringTime", 0.0) as u32,
                })
            })
            .collect();
        // LaserFromAssisted is not kept: initLaser's parent (the helper) moves its start
        // onto its end, so the original draws it with no length.
        let assist = templates
            .iter()
            .map(|t| {
                things
                    .get(&t.name)
                    .and_then(|t| {
                        t.behaviors
                            .iter()
                            .find(|m| m.module.name == "AssistedTargetingUpdate")
                    })
                    .map(|m| name(&m.module.fields, "LaserToTarget"))
                    .unwrap_or_default()
            })
            .collect();
        let mut out = Self {
            cannons,
            assist,
            ..Default::default()
        };
        let names: std::collections::HashSet<_> = out
            .cannons
            .iter()
            .flatten()
            .flat_map(|c| c.connectors.iter().chain(std::iter::once(&c.beam)))
            .chain(out.assist.iter().filter(|n| !n.is_empty()))
            .collect();
        for n in names {
            let Some(t) = things.get(n) else {
                continue;
            };
            let Some(draw) = t.draws.iter().find(|m| m.module.name == "W3DLaserDraw") else {
                continue;
            };
            let f = &draw.module.fields;
            let color = |n| {
                let v = last(f, n).map(reals).unwrap_or_default();
                std::array::from_fn(|i| v.get(i).copied().unwrap_or(255.0) / 255.0)
            };
            let deletion = t
                .behaviors
                .iter()
                .find(|m| m.module.name == "DeletionUpdate")
                .map(|m| m.module.fields.as_slice())
                .unwrap_or_default();
            // The parse table already converts the durations to frames.
            let frames = |n| number(deletion, n, 0.0) as u32;
            let texture = name(f, "Texture").to_ascii_lowercase();
            let aspect = rsage_assets::texture::load(vfs, &texture)
                .map_or(1.0, |t| t.image.width as f32 / t.image.height as f32);
            out.lasers.insert(
                n.clone(),
                Laser {
                    texture,
                    aspect,
                    beams: number(f, "NumBeams", 1.0) as u32,
                    width: [
                        number(f, "InnerBeamWidth", 1.0),
                        number(f, "OuterBeamWidth", 1.0),
                    ],
                    color: [color("InnerColor"), color("OuterColor")],
                    tile: matches!(last(f, "Tile"), Some(Value::Bool(true))),
                    scroll: number(f, "ScrollRate", 0.0),
                    tiling: number(f, "TilingScalar", 1.0),
                    segments: number(f, "Segments", 1.0) as u32,
                    arc: number(f, "ArcHeight", 0.0),
                    overlap: number(f, "SegmentOverlapRatio", 0.0),
                    lifetime: [frames("MinLifetime"), frames("MaxLifetime")],
                },
            );
        }
        out
    }
    pub fn textures(&self) -> Vec<String> {
        self.lasers.values().map(|l| l.texture.clone()).collect()
    }
}
struct CannonState {
    status: CannonStatus,
    systems: Vec<u32>,
    outer: Vec<[f32; 3]>,
    connector: [f32; 3],
    fire: [f32; 3],
    next_launch: u32,
    marks: u32,
    visible: bool,
    beam: Option<rsage_sim::objects::payload::Beam>,
    aborted: Option<u32>,
}
struct Line {
    name: String,
    points: [[f32; 3]; 2],
    fraction: f32,
}
/// A feedback laser drawable: its LaserUpdate parent, fixed end and deletion frame.
struct Assist {
    name: String,
    parent: u32,
    start: [f32; 3],
    end: [f32; 3],
    death: u32,
}
#[derive(Default)]
pub struct State {
    cannons: HashMap<u32, CannonState>,
    lines: Vec<Line>,
    assists: Vec<Assist>,
}
impl Particles {
    pub(super) fn special_frame(&mut self, scene: &Scene) {
        use CannonStatus::*;
        self.special.lines.clear();
        let lib = self.lib.clone();
        let now = scene.core.tick();
        for o in scene.core.objects() {
            let Some(c) = lib.special.cannons.get(o.template).and_then(Option::as_ref) else {
                continue;
            };
            let id = o.actor.id;
            let Some((status, beam)) = scene.core.particle_cannon_state(id) else {
                continue;
            };
            let Some((matrix, at)) = scene.object(id) else {
                continue;
            };
            let visible = !scene.object_fogged(at)
                && !scene
                    .core
                    .construction_report()
                    .and_then(|r| r.sites.get(&id))
                    .is_some_and(|s| s.under_construction);
            let mut state = self.special.cannons.remove(&id).unwrap_or(CannonState {
                status: Idle,
                systems: vec![],
                outer: vec![],
                connector: at,
                fire: at,
                next_launch: 0,
                marks: 0,
                visible: false,
                beam: None,
                aborted: None,
            });
            if let Some(beam) = beam {
                state.beam = Some(beam);
                state.aborted = None;
            } else if state.beam.is_some_and(|b| now < b.death) && state.aborted.is_none() {
                state.aborted = Some(now);
            }
            let poses = &self.models.poses;
            let bone = |name: &str| {
                poses
                    .get(&id)
                    .and_then(|b| b.get(name))
                    .map_or(matrix, |b| Matrix::mul(&matrix, b))
            };
            if state.outer.is_empty() {
                state.outer = (1..=c.count)
                    .map(|i| bone(&format!("{}{:02}", c.outer, i)).translation())
                    .collect();
            }
            let connector = bone(&c.connector).translation();
            let fire = bone(&c.fire).translation();
            if state.status != status || state.visible != visible {
                for s in state.systems.drain(..) {
                    self.destroy(s);
                }
                if visible {
                    let intensity = match status {
                        Charging => Some(0),
                        Preparing | AlmostReady | Ready | Postfire => Some(1),
                        Firing => Some(2),
                        _ => None,
                    };
                    if let Some(level) = intensity {
                        for at in &state.outer {
                            if let Some(s) = self.create(&c.flares[level], true) {
                                let i = self.index(s).unwrap();
                                self.systems[i].set_position(*at);
                                state.systems.push(s);
                            }
                        }
                    }
                    if matches!(status, AlmostReady | Ready | Firing | Postfire) {
                        state.connector = connector;
                        state.fire = fire;
                        let level = usize::from(status == Firing);
                        for (n, p) in [
                            (&c.connector_flares[level], state.connector),
                            (
                                &c.base[match status {
                                    Ready => 0,
                                    Firing => 2,
                                    _ => 1,
                                }],
                                state.fire,
                            ),
                        ] {
                            if let Some(s) = self.create(n, true) {
                                let i = self.index(s).unwrap();
                                self.systems[i].set_position(p);
                                state.systems.push(s);
                            }
                        }
                    }
                }
                if status == Firing && state.status != Firing {
                    state.next_launch = 0;
                    state.marks = 0;
                }
                state.status = status;
                state.visible = visible;
            }
            if visible && matches!(status, AlmostReady | Ready | Firing | Postfire) {
                let n = &c.connectors[usize::from(status == Firing)];
                self.special.lines.extend(state.outer.iter().map(|p| Line {
                    name: n.clone(),
                    points: [*p, state.connector],
                    fraction: 1.0,
                }));
            }
            if let Some(beam) = state.beam {
                let start = beam.birth.saturating_sub(c.travel);
                let source_end = state.aborted.unwrap_or(start + c.firing);
                if visible && now < source_end + c.grow {
                    let fraction = envelope(now, start, source_end, c.grow);
                    self.special.lines.push(Line {
                        name: c.beam.clone(),
                        points: [state.fire, add(state.fire, [0.0, 0.0, 500.0])],
                        fraction,
                    });
                    if now >= state.next_launch && now < source_end {
                        self.fx_at(&c.launch, state.fire, &IDENTITY, scene, None);
                        state.next_launch = now + c.launch_delay.max(1);
                    }
                }
                let decay = state
                    .aborted
                    .map_or(beam.death.saturating_sub(c.grow), |t| t + c.travel);
                if now >= beam.birth && now < decay + c.grow && !scene.object_fogged(beam.current) {
                    let fraction = envelope(now, beam.birth, decay, c.grow);
                    self.special.lines.push(Line {
                        name: c.beam.clone(),
                        points: [add(beam.current, [0.0, 0.0, 500.0]), beam.current],
                        fraction,
                    });
                    if c.scorches > 0
                        && now
                            >= beam.birth
                                + (state.marks as f32 / c.scorches as f32
                                    * (beam.death - beam.birth) as f32)
                                    as u32
                    {
                        state.marks += 1;
                        self.fx_at(&c.hit, beam.current, &IDENTITY, scene, None);
                        let radius = lib
                            .special
                            .lasers
                            .get(&c.beam)
                            .map_or(0.0, |l| l.width[1] * 0.5 * fraction * c.scorch_scale);
                        let kind = self.rng.int(0, 3);
                        self.scorches.add(beam.current, radius, kind);
                    }
                }
            }
            self.special.cannons.insert(id, state);
        }
        self.assist_lasers(scene, &lib);
        let gone: Vec<_> = self
            .special
            .cannons
            .keys()
            .filter(|id| scene.core.object(**id).is_none())
            .copied()
            .collect();
        for id in gone {
            if let Some(s) = self.special.cannons.remove(&id) {
                for id in s.systems {
                    self.destroy(id);
                }
            }
        }
    }
}
impl Particles {
    /// `makeFeedbackLaser` and LaserUpdate::clientUpdate: the stream starts at its
    /// parent (the helper) while it lives, ends where the victim was, and is deleted
    /// by its DeletionUpdate.
    fn assist_lasers(&mut self, scene: &Scene, lib: &super::Library) {
        let now = scene.core.tick();
        for notice in scene.core.notices() {
            let Notice::AssistLaser { helper, target, .. } = notice else {
                continue;
            };
            let Some(o) = scene.core.object(*helper) else {
                continue;
            };
            let name = &lib.special.assist[o.template];
            let Some(l) = lib.special.lasers.get(name) else {
                continue;
            };
            let life = self.rng.int(
                l.lifetime[0] as i32,
                l.lifetime[1].max(l.lifetime[0]) as i32,
            );
            self.special.assists.push(Assist {
                name: name.clone(),
                parent: *helper,
                start: o.position,
                end: *target,
                death: now + life as u32,
            });
        }
        self.special.assists.retain(|a| now < a.death);
        for a in &mut self.special.assists {
            if let Some((_, at)) = scene.object(a.parent) {
                a.start = at;
            }
            if scene.object_fogged(a.start) {
                continue;
            }
            let l = &lib.special.lasers[&a.name];
            for points in arc(l, a.start, a.end, |x, y| scene.ground(x, y)) {
                self.special.lines.push(Line {
                    name: a.name.clone(),
                    points,
                    fraction: 1.0,
                });
            }
        }
    }
}
/// W3DLaserDraw::doDrawModule's segments: a cosine arc ArcHeight above the line that
/// skims 2 above the ground.
fn arc(
    l: &Laser,
    start: [f32; 3],
    end: [f32; 3],
    ground: impl Fn(f32, f32) -> f32,
) -> Vec<[[f32; 3]; 2]> {
    if !(l.arc > 0.0 && l.segments > 1) {
        return vec![[start, end]; l.segments.max(1) as usize];
    }
    let line = add(end, scale(start, -1.0));
    let length = line.iter().map(|v| v * v).sum::<f32>().sqrt();
    let middle = scale(add(start, end), 0.5);
    let half = length * 0.5;
    let n = l.segments;
    let point = |ratio: f32| {
        let mut p = add(start, scale(line, ratio));
        let d = add(middle, scale(p, -1.0));
        let dist = d.iter().map(|v| v * v).sum::<f32>().sqrt();
        p[2] += (dist / half * std::f32::consts::PI * 0.5).cos() * l.arc;
        // MAX: a NaN height (no length) loses to the ground.
        let floor = 2.0 + ground(p[0], p[1]);
        p[2] = if p[2] > floor { p[2] } else { floor };
        p
    };
    (0..n)
        .map(|segment| {
            let mut a = segment as f32 / n as f32;
            let mut b = (segment as f32 + 1.0) / n as f32;
            if segment > 0 {
                a -= l.overlap;
            }
            if segment < n - 1 {
                b += l.overlap;
            }
            [point(a), point(b)]
        })
        .collect()
}
fn envelope(now: u32, birth: u32, decay: u32, grow: u32) -> f32 {
    if grow == 0 {
        return 1.0;
    }
    ((now.saturating_sub(birth) as f32 / grow as f32).min(1.0)
        * (1.0 - now.saturating_sub(decay) as f32 / grow as f32).max(0.0))
    .clamp(0.0, 1.0)
}
pub(super) fn geometry(
    p: &Particles,
    eye: [f32; 3],
    lift: f32,
    v: &mut Vec<Vertex>,
    b: &mut Vec<Batch>,
) {
    for line in &p.special.lines {
        let Some(l) = p.lib.special.lasers.get(&line.name) else {
            continue;
        };
        let n = l.beams.max(1);
        let dist = add(line.points[1], scale(line.points[0], -1.0))
            .iter()
            .map(|v| v * v)
            .sum::<f32>()
            .sqrt();
        let offset = l.scroll * p.frame as f32 / 30.0;
        for i in (0..n).rev() {
            let t = if n == 1 {
                0.0
            } else {
                i as f32 / (n - 1) as f32
            };
            let width = (l.width[0] + t * (l.width[1] - l.width[0])) * line.fraction;
            if width <= 0.0 {
                continue;
            }
            let tiles = if l.tile {
                dist / width * l.aspect * l.tiling
            } else {
                1.0
            };
            // W3DLaserDraw's constructor bakes the inner alpha into RGB;
            // the multi-beam expression applies it only to the color delta.
            let mut color = [1.0; 4];
            for (k, v) in color[..3].iter_mut().enumerate() {
                *v = if n == 1 {
                    l.color[0][k] * l.color[0][3]
                } else {
                    l.color[0][k] + t * (l.color[1][k] - l.color[0][k]) * l.color[0][3]
                };
            }
            super::traces::ribbon(
                line.points,
                width,
                color,
                &l.texture,
                [offset, offset + tiles],
                eye,
                lift,
                v,
                b,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Local integration: a rear Patriot assisting its neighbor draws the
    /// PatriotBinaryDataStream arc from itself to the Crusader for its 18-frame
    /// DeletionUpdate lifetime, 20 segments peaking ArcHeight above the line.
    #[test]
    fn stock_patriot_assistance_draws_the_data_stream() {
        let Some(profile) = rsage_assets::profile::local() else {
            return;
        };
        let mut session = rsage_scenario::Session::default();
        let vfs = session.mount(&profile).unwrap();
        let object = |id, player, unit, x, y| {
            serde_json::json!({
                "id": id, "player": player, "unit": unit, "position": [x, y, 40.0],
                "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rsage_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rsage_sim::RULES,
            "content_fingerprint": vfs.fingerprint, "seed": 1, "tick_limit": 400,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "AmericaPowerPlant", 450.0, 750.0),
                object(2, 1, "AmericaPowerPlant", 650.0, 750.0),
                object(3, 1, "AmericaPatriotBattery", 650.0, 450.0),
                object(4, 1, "AmericaPatriotBattery", 470.0, 450.0),
                object(5, 2, "AmericaTankCrusader", 800.0, 450.0)],
            "messages": [],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Arc::new(super::super::Library::load(
            &catalog,
            &prepared.templates,
            vfs,
        ));
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(Particles::new(lib));
        let mut birth = None;
        for _ in 0..400 {
            player.single_step();
            let core = player.world.core();
            let assisted = core.notices().iter().any(|n| {
                matches!(
                    n,
                    Notice::AssistLaser {
                        helper: 4,
                        requester: 3,
                        ..
                    }
                )
            });
            let p = player.particles.as_ref().unwrap();
            if birth.is_none() && assisted {
                birth = Some(core.tick());
                assert_eq!(p.special.assists.len(), 1);
                assert_eq!(p.special.lines.len(), 20);
                let first = p.special.lines[0].points[0];
                let last = p.special.lines[19].points[1];
                assert!((first[0] - 470.0).abs() < 1.0 && (last[0] - 800.0).abs() < 30.0);
                let mid = p.special.lines[9].points[1];
                // Both ends sit at the placed height 40, below the ground, so they skim
                // 2 above it while the middle peaks ArcHeight above the line.
                assert!((mid[2] - 70.0).abs() < 0.5, "{first:?} {mid:?} {last:?}");
            }
            if let Some(b) = birth {
                let tick = core.tick();
                if tick == b + 17 {
                    assert!(!p.special.assists.is_empty());
                }
                if tick == b + 18 {
                    assert!(p.special.assists.iter().all(|a| a.death > b + 18));
                    return;
                }
            }
        }
        panic!("no assistance");
    }

    /// Local integration of ParticleUplinkCannonUpdate's full stock cycle,
    /// including animated attachment bones and W3DLaserDraw geometry.
    #[test]
    fn stock_cannon_charges_connects_fires_and_decays() {
        let Some(profile) = rsage_assets::profile::local() else {
            return;
        };
        let mut session = rsage_scenario::Session::default();
        let vfs = session.mount(&profile).unwrap();
        let object = |id, player, unit, x, y| {
            serde_json::json!({
                "id": id, "player": player, "unit": unit, "position": [x, y, 40.0],
                "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}
            })
        };
        let prepared = rsage_scenario::load_value(vfs, serde_json::json!({
            "schema_version": 2, "rules": rsage_sim::RULES,
            "content_fingerprint": vfs.fingerprint, "seed": 1, "tick_limit": 7900,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": [object(1, 1, "AmericaParticleCannonUplink", 800.0, 1000.0),
                object(2, 1, "AmericaPowerPlant", 800.0, 1300.0),
                object(3, 1, "AmericaPowerPlant", 800.0, 700.0),
                object(4, 2, "AmericaWarFactory", 1400.0, 1000.0)],
            "messages": [{"tick": 7300, "player": 1, "message": {
                "type": "do_special_power_at_location", "power": "SuperweaponParticleUplinkCannon",
                "position": [1400.0, 1000.0, 40.0], "angle": 0.0, "source": 1}}],
            "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}], "shroud_disabled": true}
        })).unwrap();
        let catalog = Catalog::load(vfs).unwrap();
        let lib = Arc::new(super::super::Library::load(
            &catalog,
            &prepared.templates,
            vfs,
        ));
        let mut player = crate::playback::Playback::new(prepared, false);
        player.particles = Some(Particles::new(lib));
        super::super::tests::bind_models(&mut player, vfs);
        for _ in 0..7900 {
            player.single_step();
            let now = player.world.core().tick();
            let p = player.particles.as_ref().unwrap();
            let state = &p.special.cannons[&1];
            let o = player.world.core().object(1).unwrap();
            let c = p.lib.special.cannons[o.template].as_ref().unwrap();
            match now {
                6850 => {
                    assert_eq!(state.status, CannonStatus::Charging);
                    assert_eq!(state.systems.len(), c.count);
                    assert!(p.special.lines.is_empty());
                }
                7201 => {
                    assert_eq!(state.status, CannonStatus::Ready);
                    assert_eq!(p.special.lines.len(), c.count);
                    assert!(state.fire[2] > o.position[2], "raised dish fire bone");
                    assert!(state.outer.iter().any(|p| p[0] != o.position[0]));
                }
                7302 => {
                    assert_eq!(state.status, CannonStatus::Firing);
                    assert_eq!(p.special.lines.len(), c.count + 1);
                    let line = p.special.lines.last().unwrap();
                    assert!(line.fraction > 0.0 && line.fraction < 1.0);
                }
                7377 => {
                    assert_eq!(p.special.lines.len(), c.count + 2);
                    assert!(state.marks > 0);
                    assert!(!p.scorches.marks.is_empty());
                    let mut vertices = vec![];
                    let mut batches = vec![];
                    geometry(p, [800.0, 500.0, 1600.0], 0.5, &mut vertices, &mut batches);
                    assert!(!vertices.is_empty());
                    assert!(
                        vertices.iter().all(|v| v
                            .position
                            .iter()
                            .chain(&v.uv)
                            .all(|f| f.is_finite()))
                    );
                    assert_eq!(vertices.len(), batches.len() * 6);
                }
                7900 => {
                    assert_eq!(state.status, CannonStatus::Idle);
                    assert!(p.special.lines.is_empty());
                    assert!(state.systems.is_empty());
                    assert!(player.world.core().object(4).is_none());
                }
                _ => {}
            }
        }
    }
}
