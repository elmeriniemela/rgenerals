//! `FirestormDynamicGeometryInfoUpdate`'s client effects. Once the InitialDelay
//! countdown ends, ParticleSystem1..16 start on the ground under the firestorm,
//! ParticleOffsetZ above it, and its FXList plays on the object (doFXObj). Every
//! update then sets each live system's sphere or cylinder emission radius to the
//! firestorm's current major radius. The systems outlive the firestorm; the logic
//! owns the scorch mark and the damage.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use super::{FxContext, Particles, Scene, last, reals, set_translation, text};
use rgenerals_assets::data::Entry;
use rgenerals_sim::matrix::IDENTITY;

/// FirestormDynamicGeometryInfoUpdateModuleData's client fields.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Spec {
    pub systems: Vec<String>,
    pub fx: Option<String>,
    pub offset_z: f32,
}
impl Spec {
    pub fn parse(fields: &[Entry]) -> Self {
        let name = |token: &str| {
            last(fields, token)
                .and_then(text)
                .filter(|n| !n.eq_ignore_ascii_case("None"))
                .map(str::to_owned)
        };
        Spec {
            systems: (1..=16)
                .filter_map(|i| name(&format!("ParticleSystem{i}")))
                .collect(),
            fx: name("FXList"),
            offset_z: last(fields, "ParticleOffsetZ")
                .and_then(|v| reals(v).first().copied())
                .unwrap_or(0.0),
        }
    }
}

impl Particles {
    /// One logic frame of every firestorm's effects (`update` after the parent).
    pub(super) fn firestorm_frame(&mut self, scene: &Scene) {
        let core = scene.core;
        let lib = self.lib.clone();
        for o in core.objects() {
            let id = o.actor.id;
            let Some(spec) = lib.firestorms.get(o.template).and_then(Option::as_ref) else {
                continue;
            };
            let Some(f) = core.firestorm(id).filter(|f| f.started) else {
                continue;
            };
            if !self.firestorms.contains_key(&id) {
                let [x, y, _] = o.position;
                let ground = core.terrain().map_or(0.0, |t| t.layer_height(x, y, 0));
                let at = [x, y, spec.offset_z + ground];
                let mut systems = vec![];
                for name in &spec.systems {
                    if let Some(system) = self.create(name, true) {
                        let i = self.index(system).unwrap();
                        self.systems[i].set_position(at);
                        systems.push(system);
                    }
                }
                self.firestorms.insert(id, systems);
                if let Some(fx) = &spec.fx {
                    let mut m = core.object_transform(id).unwrap_or(IDENTITY);
                    set_translation(&mut m, o.position);
                    let context = FxContext {
                        object: Some(id),
                        ..Default::default()
                    };
                    self.fx_context(fx, o.position, &m, scene, Some(o.actor.player), context);
                }
            }
            let radius = f.geometry[1];
            let systems = self.firestorms[&id].clone();
            let live: Vec<u32> = systems
                .into_iter()
                .filter(|&system| {
                    let Some(i) = self.index(system) else {
                        return false;
                    };
                    let s = &mut self.systems[i];
                    if matches!(s.template.volume_type, 4 | 5) {
                        s.volume[0] = radius;
                    }
                    true
                })
                .collect();
            self.firestorms.insert(id, live);
        }
        self.firestorms.retain(|id, _| core.object(*id).is_some());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rgenerals_assets::data::Value;

    #[test]
    fn firestorm_spec_reads_systems_fx_and_offset() {
        let entry = |token: &str, value: Value| Entry {
            token: token.into(),
            line: 0,
            value,
        };
        let fields = vec![
            entry("ParticleSystem1", Value::Str("FireStormMain".into())),
            entry("ParticleSystem2", Value::Str("FireStormMainRing".into())),
            entry("FXList", Value::Str("FX_FireStorm".into())),
            entry("ParticleOffsetZ", Value::Real(0.1)),
        ];
        let spec = Spec::parse(&fields);
        assert_eq!(spec.systems, ["FireStormMain", "FireStormMainRing"]);
        assert_eq!(spec.fx.as_deref(), Some("FX_FireStorm"));
        assert!((spec.offset_z - 0.1).abs() < 1e-6);
    }
}
