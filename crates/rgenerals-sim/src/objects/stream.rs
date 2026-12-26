//! `ProjectileStreamUpdate`: the drawing helper a ProjectileStreamName weapon creates.
//! It tracks the weapon's projectiles in the air (W3DProjectileStreamDraw draws
//! between them) and deletes itself once they and its owner are gone. See
//! docs/PROJECTILE.md#projectile-streams.
use super::*;

/// MAX_PROJECTILE_STREAM.
const MAX: usize = 20;

/// `ProjectileStreamUpdate` state: a ring of projectile ids; a gap (None) separates
/// shots at different targets.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Stream {
    ids: Vec<Option<u32>>,
    owner: Option<u32>,
    next: usize,
    first: usize,
    target: Option<u32>,
    target_position: [f32; 3],
}

impl Stream {
    /// `addProjectile`.
    fn add(&mut self, source: u32, projectile: u32, victim: Option<u32>, at: [f32; 3]) {
        if self.ids.len() != MAX {
            self.ids = vec![None; MAX];
        }
        self.owner.get_or_insert(source);
        let gap = |s: &mut Self| {
            s.ids[s.next] = None;
            s.next = (s.next + 1) % MAX;
        };
        match victim {
            Some(v) => {
                if Some(v) != self.target {
                    gap(self);
                    self.target = Some(v);
                }
                self.target_position = [0.0; 3];
            }
            None => {
                if self.target_position != at {
                    gap(self);
                    self.target_position = at;
                }
                self.target = None;
            }
        }
        self.ids[self.next] = Some(projectile);
        self.next = (self.next + 1) % MAX;
    }
    /// The projectiles in the air, oldest first (`getAllPoints`' order).
    pub fn projectiles(&self) -> impl Iterator<Item = Option<u32>> + '_ {
        let n = (self.next + MAX - self.first) % MAX;
        (0..n).map(move |k| self.ids[(self.first + k) % MAX])
    }
}

impl World {
    /// `Weapon::newProjectileFired`: the weapon's stream object (made on first use or
    /// after it went away) moves to the shooter and records the projectile.
    pub(super) fn new_projectile_fired(
        &mut self,
        index: usize,
        slot: usize,
        stream: &str,
        projectile: u32,
        victim: Option<u32>,
        at: [f32; 3],
    ) {
        let o = self.objects[index].as_ref().unwrap();
        let (source, player, position) = (o.actor.id, o.actor.player, o.position);
        let existing = o.streams[slot].filter(|&s| self.object(s).is_some());
        let id = match existing {
            Some(id) => id,
            None => {
                let setup = Setup {
                    id: None,
                    player,
                    unit: stream.to_owned(),
                    position,
                    angle: 0.0,
                    aim_inputs: AimInputs {
                        relative_angle: 0.0,
                        aim_delta: 0.0,
                        preventing_aim: false,
                    },
                    module_tags: None,
                    team: None,
                };
                let Ok(id) = self.new_object(&setup) else {
                    self.objects[index].as_mut().unwrap().streams[slot] = None;
                    return;
                };
                if self.register_spawned(id).is_err() {
                    return;
                }
                self.objects[index].as_mut().unwrap().streams[slot] = Some(id);
                id
            }
        };
        let Some(j) = self.index(id) else { return };
        if !self.objects[j]
            .as_ref()
            .unwrap()
            .modules
            .iter()
            .any(|m| matches!(m, ModuleData::ProjectileStream { .. }))
        {
            return;
        }
        let _ = self.set_position(id, position);
        let s = &mut self.objects[j].as_mut().unwrap().stream;
        s.get_or_insert_with(Default::default)
            .add(source, projectile, victim, at);
    }
    /// `ProjectileStreamUpdate::update`: drop dead projectiles from the front; with
    /// none left and the owner gone, the stream goes too.
    pub(super) fn update_projectile_stream(&mut self, index: usize) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        let Some(mut s) = o.stream.clone() else {
            return SLEEP_NONE;
        };
        while s.first != s.next && s.ids[s.first].is_none_or(|p| self.object(p).is_none()) {
            s.first = (s.first + 1) % MAX;
        }
        let dying = s.first == s.next && s.owner.is_some_and(|o| self.object(o).is_none());
        self.objects[index].as_mut().unwrap().stream = Some(s);
        if dying {
            self.queue_destroy(id);
        }
        SLEEP_NONE
    }
    /// The stream's projectiles in the air, oldest first, for its drawing.
    /// `ProjectileStreamUpdate::getAllPoints`: each projectile's position, zero for a
    /// gap or a projectile that is gone. Within 1.5 major radii of a vehicle owner
    /// a point rises to its roof (max height above position plus 0.5) to skim along it.
    pub fn stream_points(&self, id: u32) -> Vec<[f32; 3]> {
        let Some(s) = self.object(id).and_then(|o| o.stream.as_ref()) else {
            return vec![];
        };
        let owner = s
            .owner
            .and_then(|o| self.object(o))
            .filter(|o| self.templates[o.template].is_kind_of("VEHICLE"));
        s.projectiles()
            .map(|p| {
                let Some(mut at) = p.and_then(|p| self.object(p)).map(|p| p.position) else {
                    return [0.0; 3];
                };
                if let Some(o) = owner {
                    let top = self.attack_geometry.get(o.template).map_or(0.0, |g| g.0)
                        + o.position[2]
                        + 0.5;
                    let major = self.geometry_radii(o.template).map_or(0.0, |g| g.0);
                    let (dx, dy) = (o.position[0] - at[0], o.position[1] - at[1]);
                    if (dx * dx + dy * dy).sqrt() <= major * 1.5 {
                        at[2] = at[2].max(top);
                    }
                }
                at
            })
            .collect()
    }
    pub fn stream_projectiles(&self, id: u32) -> Vec<Option<u32>> {
        self.object(id)
            .and_then(|o| o.stream.as_ref())
            .map_or(vec![], |s| s.projectiles().collect())
    }
}
