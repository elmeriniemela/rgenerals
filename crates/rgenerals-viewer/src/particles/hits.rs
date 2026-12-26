//! ActiveBody::doDamageFX and logic-started aircraft particle systems.
use super::*;
use rgenerals_sim::{damage_types::DamageType, objects::Notice};
#[derive(Clone, Debug, Default)]
struct Hit {
    amount: f32,
    major: String,
    minor: String,
    throttle: u32,
}
#[derive(Debug, Default)]
pub struct Library {
    damage: HashMap<String, Vec<[Hit; 4]>>,
    armor: Vec<Vec<String>>,
    aircraft: Vec<(String, String, [f32; 3], String)>,
    /// LeafletDropBehavior `LeafletFXParticleSystem` per template.
    leaflets: Vec<String>,
    /// FlightDeckBehavior `Runway1CatapultSystem` and `Runway2CatapultSystem`.
    catapults: Vec<[String; 2]>,
}
impl Library {
    pub fn load(catalog: &Catalog, templates: &[rgenerals_sim::objects::ThingTemplate]) -> Self {
        let mut out = Self::default();
        for block in catalog.of_kind("DamageFX") {
            let mut table = vec![std::array::from_fn(|_| Hit::default()); DamageType::ALL.len()];
            for e in &block.fields {
                let values = tokens(&e.value);
                let mut i = 0;
                let levels: Vec<usize> = if e.token.starts_with("Veterancy") {
                    i += 1;
                    ["REGULAR", "VETERAN", "ELITE", "HEROIC"]
                        .iter()
                        .position(|n| values.first().is_some_and(|v| v.eq_ignore_ascii_case(n)))
                        .into_iter()
                        .collect()
                } else {
                    (0..4).collect()
                };
                let Some(kind) = values.get(i) else {
                    continue;
                };
                let kinds: Vec<usize> = if kind.eq_ignore_ascii_case("DEFAULT") {
                    (0..table.len()).collect()
                } else {
                    DamageType::from_name(kind)
                        .map(|t| t as usize)
                        .into_iter()
                        .collect()
                };
                let Some(value) = values.get(i + 1) else {
                    continue;
                };
                for k in kinds {
                    for &l in &levels {
                        let hit = &mut table[k][l];
                        match e.token.trim_start_matches("Veterancy") {
                            "AmountForMajorFX" => hit.amount = value.parse().unwrap_or(0.0),
                            "MajorFX" => hit.major = value.clone(),
                            "MinorFX" => hit.minor = value.clone(),
                            // parseTime uses duration in milliseconds, rounded upward to frames.
                            "ThrottleTime" => {
                                hit.throttle =
                                    (value.parse::<f32>().unwrap_or(0.0) * 0.03).ceil() as u32
                            }
                            _ => {}
                        }
                    }
                }
            }
            out.damage.insert(block.name().to_owned(), table);
        }
        let Ok(things) = rgenerals_assets::data::Things::build(catalog) else {
            return out;
        };
        for t in templates {
            let thing = things.get(&t.name);
            out.armor.push(
                thing
                    .map(|t| {
                        t.armor_sets
                            .iter()
                            .map(|f| {
                                last(f, "DamageFX")
                                    .and_then(text)
                                    .unwrap_or_default()
                                    .to_owned()
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            );
            let fields = |module| {
                thing
                    .and_then(|t| t.behaviors.iter().find(|m| m.module.name == module))
                    .map(|m| m.module.fields.as_slice())
                    .unwrap_or_default()
            };
            out.leaflets.push(
                last(fields("LeafletDropBehavior"), "LeafletFXParticleSystem")
                    .and_then(text)
                    .unwrap_or_default()
                    .to_owned(),
            );
            let deck = fields("FlightDeckBehavior");
            out.catapults.push(std::array::from_fn(|i| {
                last(deck, &format!("Runway{}CatapultSystem", i + 1))
                    .and_then(text)
                    .unwrap_or_default()
                    .to_owned()
            }));
            let heli = fields("HelicopterSlowDeathBehavior");
            let coord = last(heli, "AttachParticleLoc")
                .map(reals)
                .unwrap_or_default();
            out.aircraft.push((
                last(heli, "AttachParticle")
                    .and_then(text)
                    .unwrap_or_default()
                    .to_owned(),
                last(heli, "AttachParticleBone")
                    .and_then(text)
                    .unwrap_or_default()
                    .to_ascii_lowercase(),
                std::array::from_fn(|i| coord.get(i).copied().unwrap_or(0.0)),
                last(
                    fields("SpectreGunshipUpdate"),
                    "GattlingStrafeFXParticleSystem",
                )
                .and_then(text)
                .unwrap_or_default()
                .to_owned(),
            ));
        }
        out
    }
}
impl Particles {
    pub(super) fn hit_effects(&mut self, scene: &Scene) {
        let lib = self.lib.clone();
        let now = scene.core.tick();
        for notice in scene.core.notices() {
            match notice {
                Notice::Damaged {
                    object,
                    template,
                    position,
                    player,
                    amount,
                    armor_set,
                    source_level,
                    source_position,
                    transform,
                    damage_type,
                    ..
                } => {
                    let Some(name) = lib
                        .hits
                        .armor
                        .get(*template)
                        .and_then(|a| armor_set.and_then(|i| a.get(i)))
                    else {
                        continue;
                    };
                    let Some(hit) = lib
                        .hits
                        .damage
                        .get(name)
                        .map(|t| &t[*damage_type as usize][usize::from(*source_level).min(3)])
                    else {
                        continue;
                    };
                    if self
                        .hit_times
                        .get(object)
                        .is_some_and(|(kind, next)| kind == damage_type && now < *next)
                    {
                        continue;
                    }
                    self.hit_times
                        .insert(*object, (*damage_type, now + hit.throttle));
                    if *amount == 0.0 {
                        continue;
                    }
                    let fx = if *amount >= hit.amount {
                        &hit.major
                    } else {
                        &hit.minor
                    };
                    let mut m = *transform;
                    set_translation(&mut m, *position);
                    self.fx_context(
                        fx,
                        *position,
                        &m,
                        scene,
                        Some(*player),
                        FxContext {
                            object: Some(*object),
                            secondary: *source_position,
                            ..Default::default()
                        },
                    );
                }
                // TheGameClient->addScorch.
                Notice::Scorch {
                    position,
                    radius,
                    kind,
                } => self.scorches.add(*position, *radius, *kind),
                Notice::HelicopterCrash { object } => {
                    let Some(o) = scene.core.object(*object) else {
                        continue;
                    };
                    let Some((system, bone, fallback, _)) = lib.hits.aircraft.get(o.template)
                    else {
                        continue;
                    };
                    let local = self
                        .models
                        .poses
                        .get(object)
                        .and_then(|b| b.get(bone))
                        .map_or(*fallback, |m| m.translation());
                    if let Some(id) = self.attach(system, *object) {
                        let i = self.index(id).unwrap();
                        self.systems[i].set_position(local);
                    }
                }
                // EMPUpdate::doDisableAttack: attachToObject, setPosition,
                // setSystemLifetime and setInitialDelay per emitter.
                Notice::EmpSparks {
                    object,
                    system,
                    lifetime,
                    emitters,
                } => {
                    for &(offset, delay) in emitters {
                        if let Some(id) = self.create(system, true) {
                            let i = self.index(id).unwrap();
                            let s = &mut self.systems[i];
                            s.attached = Some(*object);
                            s.set_position(offset);
                            s.lifetime_left = *lifetime;
                            s.delay_left = delay;
                        }
                    }
                }
                // SlavedUpdate's sparks: the pristine bone offset added unrotated to
                // the drone's position; each particle lives the weld's frames times
                // LOGICFRAMES_PER_SECOND (setLifetimeRange).
                Notice::RepairWelding { object, frames } => {
                    let Some(o) = scene.core.object(*object) else {
                        continue;
                    };
                    let Some((name, offset)) =
                        lib.weldings.get(o.template).and_then(Option::as_ref)
                    else {
                        continue;
                    };
                    if let Some(id) = self.create(name, true) {
                        let i = self.index(id).unwrap();
                        let s = &mut self.systems[i];
                        let time = (*frames * 30) as f32;
                        let mut t = (*s.template).clone();
                        t.lifetime = super::Range(time, time);
                        s.template = std::sync::Arc::new(t);
                        s.set_position(std::array::from_fn(|k| o.position[k] + offset[k]));
                    }
                }
                // StealthDetectorUpdate::update: a grid system above each stealthed
                // find, then for a shown detector the bright (found) or plain ping and
                // the beacon, attached at the IR bone.
                Notice::DetectorPing {
                    detector,
                    found,
                    grid,
                } => {
                    let Some(o) = scene.core.object(*detector) else {
                        continue;
                    };
                    let Some((names, offset)) =
                        lib.detectors.get(o.template).and_then(Option::as_ref)
                    else {
                        continue;
                    };
                    for at in grid {
                        if let Some(id) = self.create(&names[3], true) {
                            let i = self.index(id).unwrap();
                            self.systems[i].set_position(*at);
                        }
                    }
                    if !super::detector_shown(scene.core, *detector, scene.local) {
                        continue;
                    }
                    let ping = if *found { &names[1] } else { &names[0] };
                    for name in [ping, &names[2]] {
                        if let Some(id) = self.attach(name, *detector) {
                            let i = self.index(id).unwrap();
                            self.systems[i].set_position(*offset);
                        }
                    }
                }
                Notice::SpectreStrafe { object, position } => {
                    let Some(o) = scene.core.object(*object) else {
                        continue;
                    };
                    if scene.object_fogged(o.position) {
                        continue;
                    }
                    let Some((_, _, _, name)) = lib.hits.aircraft.get(o.template) else {
                        continue;
                    };
                    if let Some(id) = self.create(name, true) {
                        let i = self.index(id).unwrap();
                        self.systems[i].set_position(*position);
                    }
                }
                // FlightDeckBehavior's catapult steam: setLocalTransform(startTransform)
                // and setPosition(start).
                Notice::DeckCatapult {
                    object,
                    runway,
                    position,
                    angle,
                } => {
                    let Some(o) = scene.core.object(*object) else {
                        continue;
                    };
                    let Some(name) = lib
                        .hits
                        .catapults
                        .get(o.template)
                        .and_then(|c| c.get(*runway))
                        .filter(|n| !n.is_empty())
                    else {
                        continue;
                    };
                    if let Some(id) = self.create(name, true) {
                        let i = self.index(id).unwrap();
                        self.systems[i].local =
                            rgenerals_sim::matrix::Matrix::from_yaw(*position, *angle);
                        self.systems[i].local_identity = false;
                    }
                }
                _ => {}
            }
        }
        self.hit_times
            .retain(|id, _| scene.core.object(*id).is_some());
        // LeafletDropBehavior::update: the first update attaches the leaflets once.
        self.leaflets.retain(|id| scene.core.object(*id).is_some());
        for o in scene.core.objects() {
            let Some(name) = lib.hits.leaflets.get(o.template).filter(|n| !n.is_empty()) else {
                continue;
            };
            if self.leaflets.insert(o.actor.id) {
                self.attach(name, o.actor.id);
            }
        }
    }
}
