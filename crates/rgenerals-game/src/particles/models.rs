//! Bone-only sampling of the visible draw state. No skinned vertex work is needed.
use super::*;
use crate::draw_state::Binding;
use rgenerals_assets::w3d::{self, animation};

pub struct Model {
    pub model: w3d::LoadedModel,
    bind: animation::Clip,
    clips: HashMap<String, animation::LoadedClip>,
    /// Lowercase pivot names to pivot indices (a repeated name keeps its last pivot).
    names: Names,
}
/// An object's effect bones this frame: each draw module's model in module order.
/// Drawable searches its draw modules in order, so the first with a bone owns it.
#[derive(Default)]
pub struct Pose(Vec<(Names, Arc<Vec<Matrix>>)>);
/// Lowercase pivot names to pivot indices.
type Names = Arc<HashMap<String, usize>>;
/// A draw module's last sampled bones and what they were sampled from.
pub(super) struct Sampled {
    state: usize,
    clip: Option<String>,
    frame: u32,
    controls: Vec<(usize, w3d::Matrix)>,
    bones: Arc<Vec<Matrix>>,
}
impl Pose {
    pub fn get(&self, name: &str) -> Option<&Matrix> {
        (self.0.iter()).find_map(|(names, bones)| bones.get(*names.get(name)?))
    }
    /// Each draw module's bone matrices, in module order.
    #[cfg(test)]
    pub fn matrices(&self) -> Vec<Vec<[[f32; 4]; 3]>> {
        (self.0.iter())
            .map(|(_, b)| b.iter().map(|m| m.0).collect())
            .collect()
    }
    /// Each bone name once.
    #[cfg(test)]
    pub fn names(&self) -> impl Iterator<Item = &str> {
        let mut names: Vec<&str> = (self.0.iter())
            .flat_map(|(n, _)| n.keys().map(String::as_str))
            .collect();
        names.sort_unstable();
        names.dedup();
        names.into_iter()
    }
}
impl Models {
    /// `name` on the object's latest sampled draw module, else identity.
    fn own_bone(&self, id: u32, name: &str) -> Matrix {
        (self.poses.get(&id).and_then(|p| p.0.last()))
            .and_then(|(names, bones)| bones.get(*names.get(name)?))
            .copied()
            .unwrap_or(IDENTITY)
    }
}
#[derive(Default)]
pub struct Models {
    assets: HashMap<String, Model>,
    pub poses: HashMap<u32, Pose>,
    pub previous: HashMap<u32, Pose>,
    pub fire: HashMap<(u32, usize, u32), Matrix>,
    pub active: bool,
    /// Each (object, draw module)'s last sample, reused while its inputs repeat.
    pub(super) sampled: HashMap<(u32, usize), Sampled>,
    /// Models whose render object is a W3D particle emitter (`Create_Render_Obj` of
    /// a W3D_CHUNK_EMITTER prototype).
    pub emitters: HashMap<String, Arc<w3d::emitter::EmitterDef>>,
}
impl Models {
    /// How many models are prepared.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.assets.len()
    }
    pub fn prepare(
        &mut self,
        vfs: &rgenerals_assets::vfs::VirtualFileSystem,
        bindings: &[(String, Binding)],
    ) {
        // The models first, then their clips, each loaded on every core.
        let mut keys: Vec<String> = vec![];
        for state in bindings.iter().flat_map(|(_, b)| &b.states) {
            let key = state.model.to_ascii_lowercase();
            if !key.is_empty()
                && !self.assets.contains_key(&key)
                && !self.emitters.contains_key(&key)
                && !keys.contains(&key)
            {
                keys.push(key);
            }
        }
        let loaded = crate::par_map(&keys, |key| {
            let path = format!("art/w3d/{key}.w3d");
            let model = match w3d::load(vfs, &path) {
                Ok(model) => model,
                Err(_) => return w3d::emitter::load(vfs, &path).ok().map(Err),
            };
            let bind = animation::bind_clip(&model).ok()?;
            let names = animation::hierarchy(&model).map_or_else(
                |_| HashMap::new(),
                |tree| {
                    (tree.pivots.iter().enumerate())
                        .map(|(i, p)| (p.name.to_ascii_lowercase(), i))
                        .collect()
                },
            );
            Some(Ok(Model {
                model,
                bind,
                clips: HashMap::new(),
                names: Arc::new(names),
            }))
        });
        for (key, model) in keys.into_iter().zip(loaded) {
            match model {
                Some(Ok(model)) => {
                    self.assets.insert(key, model);
                }
                Some(Err(emitter)) => {
                    self.emitters.insert(key, Arc::new(emitter));
                }
                None => {}
            }
        }
        let mut clips: Vec<(String, String)> = vec![];
        for state in bindings.iter().flat_map(|(_, b)| &b.states) {
            let key = state.model.to_ascii_lowercase();
            let Some(m) = self.assets.get(&key) else {
                continue;
            };
            for a in &state.animations {
                let wanted = (key.clone(), a.name.clone());
                if !m.clips.contains_key(&a.name) && !clips.contains(&wanted) {
                    clips.push(wanted);
                }
            }
        }
        let assets = &self.assets;
        let loaded = crate::par_map(&clips, |(key, name)| {
            crate::rifle::clip_path(name)
                .and_then(|p| animation::load(vfs, &p, &assets[key].model))
                .ok()
        });
        for ((key, name), clip) in clips.into_iter().zip(loaded) {
            if let (Some(clip), Some(m)) = (clip, self.assets.get_mut(&key)) {
                m.clips.insert(name, clip);
            }
        }
    }
}
impl Particles {
    /// `clientOnly_getRenderObjBoneTransform` on the object's first draw module with
    /// sampled bones: the bone's world transform this frame.
    pub fn bone_world(
        &self,
        core: &rgenerals_sim::objects::World,
        id: u32,
        bone: &str,
    ) -> Option<[[f32; 4]; 3]> {
        let (names, bones) = self.models.poses.get(&id)?.0.first()?;
        let local = bones.get(*names.get(&bone.to_ascii_lowercase())?)?;
        let o = core.object(id)?;
        let mut m = core.object_transform(id).unwrap_or(IDENTITY);
        set_translation(&mut m, o.position);
        Some(Matrix::mul(&m, local).0)
    }
    /// Drops the reused bone samples, so the next frame samples every bone afresh.
    #[cfg(test)]
    pub fn forget_samples(&mut self) {
        self.models.sampled.clear();
    }
    pub fn prepare_models(
        &mut self,
        vfs: &rgenerals_assets::vfs::VirtualFileSystem,
        bindings: &[(String, Binding)],
    ) {
        self.models.prepare(vfs, bindings);
    }
    /// The W3D emitter models' textures.
    pub fn emitter_textures(&self) -> Vec<String> {
        let mut names: Vec<String> = (self.models.emitters.values())
            .map(|d| d.texture.to_ascii_lowercase())
            .filter(|t| !t.is_empty())
            .collect();
        names.sort();
        names.dedup();
        names
    }
    /// Called after the draw bindings advance, before particle emission. State
    /// changes destroy old emitters; animated attachments move existing emitters.
    pub fn model_frame(
        &mut self,
        bindings: &[(String, Binding)],
        core: &rgenerals_sim::objects::World,
    ) {
        self.w3d.wanted.clear();
        for (d, (_, binding)) in bindings.iter().enumerate() {
            for track in &binding.tracks {
                let Some(def) = binding
                    .state(track)
                    .and_then(|s| self.models.emitters.get(&s.model.to_ascii_lowercase()))
                else {
                    continue;
                };
                let Some(o) = core.object(track.id) else {
                    continue;
                };
                let mut m = core.object_transform(track.id).unwrap_or(IDENTITY);
                set_translation(&mut m, o.position);
                let shown = !(core.missile(track.id).is_some_and(|m| m.hidden)
                    || (core.enclosed(track.id) && !core.parachuting(track.id)));
                self.w3d.wanted.push(((track.id, d), def.clone(), m, shown));
            }
        }
        self.models.active = !self.models.assets.is_empty();
        if !self.models.active {
            return;
        }
        self.models.previous = std::mem::take(&mut self.models.poses);
        self.models.fire.clear();
        let mut alive = std::collections::HashSet::new();
        let mut sampled = std::collections::HashSet::new();
        let mut workspace = animation::Workspace::default();
        for (d, (_, binding)) in bindings.iter().enumerate() {
            for track in &binding.tracks {
                let Some(state) = binding.state(track) else {
                    continue;
                };
                let Some(asset) = self.models.assets.get(&state.model.to_ascii_lowercase()) else {
                    continue;
                };
                let Some(o) = core.object(track.id) else {
                    continue;
                };
                let mut controls = vec![];
                if let Some(t) = crate::terrain::TurretPose::new(state, &asset.model) {
                    controls
                        .extend(t.controls(o.ai().map_or([(0.0, 0.0); 2], |a| a.turret_aims())));
                }
                let barrels = binding.barrels(track, &asset.model);
                if let Some(barrels) = &barrels {
                    controls.extend(track.recoil_controls(barrels));
                }
                let clip = binding
                    .clip(track)
                    .and_then(|n| asset.clips.get(n))
                    .map_or(&asset.bind, |c| &c.clip);
                let key = (track.id, d);
                let current = track.current.unwrap_or(usize::MAX);
                let repeated = self.models.sampled.get(&key).filter(|s| {
                    s.state == current
                        && s.clip.as_deref() == binding.clip(track)
                        && s.frame == track.frame.to_bits()
                        && s.controls == controls
                });
                let matrices = match repeated {
                    Some(s) => s.bones.clone(),
                    None => {
                        let Ok(tree) = animation::hierarchy(&asset.model) else {
                            continue;
                        };
                        if animation::transforms_into(
                            clip,
                            tree,
                            track.frame,
                            &controls,
                            &mut workspace,
                        )
                        .is_err()
                        {
                            continue;
                        }
                        // A bone-attached module's bones sit at its attach offset.
                        let offset = binding.attach_offset.unwrap_or_default();
                        let bones = Arc::new(
                            (workspace.transforms.iter())
                                .take(tree.pivots.len())
                                .map(|m| {
                                    let mut m = Matrix(*m);
                                    for (row, d) in m.0.iter_mut().zip(offset) {
                                        row[3] += d;
                                    }
                                    m
                                })
                                .collect::<Vec<_>>(),
                        );
                        self.models.sampled.insert(
                            key,
                            Sampled {
                                state: current,
                                clip: binding.clip(track).map(Into::into),
                                frame: track.frame.to_bits(),
                                controls,
                                bones: bones.clone(),
                            },
                        );
                        bones
                    }
                };
                sampled.insert(key);
                for (slot, barrels) in barrels.iter().flat_map(|b| b.iter()).enumerate() {
                    for (index, barrel) in barrels.iter().enumerate().filter(|(_, b)| b.fx != 0) {
                        if let Some(&m) = matrices.get(barrel.fx) {
                            self.models
                                .fire
                                .entry((track.id, slot, index as u32))
                                .or_insert(m);
                        }
                    }
                }
                // Auxiliary models (including the Particle Cannon dish) also own
                // effect bones.
                let pose = self.models.poses.entry(track.id).or_default();
                pose.0.push((asset.names.clone(), matrices));
                if core.missile(track.id).is_some_and(|m| m.hidden)
                    || (core.enclosed(track.id) && !core.parachuting(track.id))
                {
                    continue;
                }
                alive.insert(key);
                let state_key = track.current.unwrap_or(usize::MAX);
                if self
                    .bone_systems
                    .get(&key)
                    .is_none_or(|(s, _)| *s != state_key)
                {
                    if let Some((_, systems)) = self.bone_systems.remove(&key) {
                        for id in systems {
                            self.destroy(id);
                        }
                    }
                    let mut systems = vec![];
                    for (bone, name) in &state.particles {
                        if let Some(id) = self.attach(name, track.id) {
                            let i = self.index(id).unwrap();
                            let m = self.models.own_bone(track.id, bone);
                            self.systems[i].set_position(m.translation());
                            self.systems[i].local.rotate_z(m.0[1][0].atan2(m.0[0][0]));
                            systems.push(id);
                        } else {
                            systems.push(0);
                        }
                    }
                    self.bone_systems.insert(key, (state_key, systems));
                } else if binding.draw.animated_particles {
                    let systems = &self.bone_systems[&key].1;
                    for ((bone, _), id) in state.particles.iter().zip(systems) {
                        if let Some(i) = self.index(*id) {
                            let m = self.models.own_bone(track.id, bone);
                            self.systems[i].local = IDENTITY;
                            self.systems[i].set_position(m.translation());
                            self.systems[i].local.rotate_z(m.0[1][0].atan2(m.0[0][0]));
                        }
                    }
                }
            }
        }
        self.models.sampled.retain(|k, _| sampled.contains(k));
        let gone: Vec<_> = self
            .bone_systems
            .keys()
            .filter(|k| !alive.contains(k))
            .copied()
            .collect();
        for key in gone {
            if let Some((_, systems)) = self.bone_systems.remove(&key) {
                for id in systems {
                    self.destroy(id);
                }
            }
        }
    }
}
