//! `BridgeBehavior` and `BridgeTowerBehavior`: a landmark bridge's four towers, the
//! damage and healing they share, TerrainLogic's bridge damage states, and what a
//! span reduced to rubble does to the objects on its deck and to pathfinding.
//! See docs/TERRAIN.md#bridges.
use super::*;

/// BridgeBehaviorModuleData plus the bridge's Roads.ini `Bridge` entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Data {
    /// The template has a Roads.ini `Bridge` entry (`resolveFX` succeeds); without
    /// one its damage states never reach TerrainLogic.
    #[serde(default)]
    pub roads: bool,
    /// TowerObjectNameFromLeft, FromRight, ToLeft and ToRight (BridgeTowerType
    /// order); empty without a Roads.ini entry, "" for an unnamed tower.
    #[serde(default)]
    pub towers: Vec<String>,
    /// BridgeDieFX and BridgeDieOCL in INI order.
    #[serde(default)]
    pub die_fx: Vec<Timed>,
    #[serde(default)]
    pub die_ocl: Vec<Timed>,
    /// TransitionEffectsHeight (random surface positions rise up to it).
    #[serde(default)]
    pub effects_height: f32,
}
/// TimeAndLocationInfo: `Delay` (frames) and the optional `Bone`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timed {
    pub name: String,
    pub delay: u32,
    #[serde(default)]
    pub bone: String,
    /// The bone's pristine position in the RUBBLE state's model (the bridge is
    /// rubble when it dies), when the model has it.
    #[serde(default)]
    pub offset: Option<[f32; 3]>,
}

/// BridgeBehavior's `m_towerID` and `m_deathFrame`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub towers: [u32; 4],
    pub death_frame: u32,
}

/// TerrainLogic's BridgeInfo damage bookkeeping for one bridge of the terrain list:
/// `bridgeObjectID`, `curDamageState == BODY_RUBBLE` and `damageStateChanged`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Info {
    pub object: u32,
    pub rubble: bool,
    pub changed: bool,
}

/// BridgeTowerType: the "from" towers face back along the bridge.
const FROM_LEFT: usize = 0;
const FROM_RIGHT: usize = 1;
const TO_LEFT: usize = 2;

impl World {
    fn bridge_data(&self, index: usize) -> Option<&Data> {
        self.objects[index]
            .as_ref()?
            .modules
            .iter()
            .find_map(|m| match m {
                ModuleData::Bridge { data, .. } => Some(&**data),
                _ => None,
            })
    }
    /// The terrain bridge under a position (TerrainLogic::findBridgeAt walks the
    /// list from its head, the last added).
    fn bridge_at(&self, p: [f32; 3]) -> Option<usize> {
        let bridges = self.terrain.as_ref()?.bridges();
        (0..bridges.len())
            .rev()
            .find(|&k| bridges[k].contains([p[0], p[1]]))
    }
    /// `TerrainLogic::getBridgeAttackPoints` of a BRIDGE object: a point half the
    /// deck's width in from each end, or the object's own position twice when no
    /// terrain bridge is its.
    pub fn bridge_attack_points(&self, id: u32) -> Option<[[f32; 3]; 2]> {
        let o = self.object(id)?;
        if !self.templates[o.template].is_kind_of("BRIDGE") {
            return None;
        }
        let bridges = self.terrain.as_ref().map(|t| t.bridges());
        let found = (0..self.bridge_infos.len())
            .rev()
            .find(|&k| self.bridge_infos[k].object == id)
            .and_then(|k| bridges.and_then(|b| b.get(k)));
        let Some(bridge) = found else {
            return Some([o.position; 2]);
        };
        let i = bridge.info;
        let mut delta: [f32; 3] = std::array::from_fn(|k| i.to[k] - i.from[k]);
        let length = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
        if length > 0.0 {
            delta = delta.map(|v| v / length);
        }
        let width: [f32; 3] = std::array::from_fn(|k| i.from_right[k] - i.from_left[k]);
        let half = (width[0] * width[0] + width[1] * width[1] + width[2] * width[2]).sqrt() / 2.0;
        Some([
            std::array::from_fn(|k| i.from[k] + delta[k] * half),
            std::array::from_fn(|k| i.to[k] - delta[k] * half),
        ])
    }
    /// The bridge attack point nearer `from` (attackPoint1 on a tie), by 2D or 3D
    /// center distance (the sources compare bounding-sphere distances of one shooter).
    pub(super) fn nearer_bridge_point(
        &self,
        from: [f32; 3],
        bridge: u32,
        three_d: bool,
    ) -> Option<[f32; 3]> {
        let [a, b] = self.bridge_attack_points(bridge)?;
        let d = |p: [f32; 3]| {
            let z = if three_d { p[2] - from[2] } else { 0.0 };
            (p[0] - from[0]).powi(2) + (p[1] - from[1]).powi(2) + z * z
        };
        Some(if d(b) < d(a) { b } else { a })
    }
    /// For each terrain bridge, whether its bridge object lives and is not rubble
    /// (W3DRadar::buildTerrainTexture's `workingBridge`).
    pub fn working_bridges(&self) -> Vec<bool> {
        let count = self.terrain.as_ref().map_or(0, |t| t.bridges().len());
        (0..count)
            .map(|k| {
                self.bridge_infos
                    .get(k)
                    .and_then(|i| self.object(i.object))
                    .is_some_and(|o| self.damage_state(o) != body::BodyDamage::Rubble)
            })
            .collect()
    }
    /// `Bridge::Bridge(Object*)` for every landmark bridge object: TerrainLogic
    /// records the object, and `createTower` builds the Roads.ini towers on the
    /// bridge's team at the deck corners, pushed out across the bridge by each
    /// tower's major radius, the "from" pair turned around. A tower of an
    /// indestructible bridge is indestructible too.
    pub fn create_bridge_towers(&mut self) -> Result<(), String> {
        let Some(terrain) = self.terrain.clone() else {
            return Ok(());
        };
        if self.tick != 0 {
            return Err("bridge towers are created with the map".into());
        }
        self.bridge_infos = vec![Info::default(); terrain.bridges().len()];
        for index in 0..self.objects.len() {
            let Some(towers) = self.bridge_data(index).map(|d| d.towers.clone()) else {
                continue;
            };
            let o = self.objects[index].as_ref().unwrap();
            let (id, player, position, angle, indestructible) = (
                o.actor.id,
                o.actor.player,
                o.position,
                o.angle,
                o.indestructible,
            );
            let Some(k) = self.bridge_at(position) else {
                continue;
            };
            self.bridge_infos[k].object = id;
            if towers.is_empty() {
                continue;
            }
            let info = terrain.bridges()[k].info;
            let (dx, dy) = (
                info.to_left[0] - info.to_right[0],
                info.to_left[1] - info.to_right[1],
            );
            let len = (dx * dx + dy * dy).sqrt();
            let v = if len > 0.0 {
                [dx / len, dy / len]
            } else {
                [dx, dy]
            };
            let corners = [info.from_left, info.from_right, info.to_left, info.to_right];
            for (i, name) in towers.iter().enumerate().take(4) {
                let Some(t) = self.template_index(name) else {
                    continue;
                };
                let offset = self.retained.geometries[t].major;
                let sign = if i == FROM_LEFT || i == TO_LEFT {
                    1.0
                } else {
                    -1.0
                };
                let c = corners[i];
                let at = [
                    c[0] + v[0] * offset * sign,
                    c[1] + v[1] * offset * sign,
                    c[2],
                ];
                let facing = if i == FROM_LEFT || i == FROM_RIGHT {
                    topple::normalize_angle(angle + std::f32::consts::PI)
                } else {
                    angle
                };
                let Some(tower) = self.new_payload_object(name, player, at, facing) else {
                    continue;
                };
                let ti = self.index(tower).unwrap();
                let t = self.objects[ti].as_mut().unwrap();
                t.tower_of = id;
                if indestructible {
                    t.indestructible = true;
                }
                let b = self.objects[index].as_mut().unwrap();
                b.bridge.get_or_insert_default().towers[i] = tower;
            }
        }
        Ok(())
    }
    /// `ActiveBody::setIndestructible` mirrors a bridge's flag on its towers.
    pub(super) fn mirror_indestructible(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let flag = o.indestructible;
        let towers = o.bridge.as_ref().map(|b| b.towers).unwrap_or_default();
        for t in towers.into_iter().filter(|&t| t != 0) {
            if let Some(ti) = self.index(t) {
                let tower = self.objects[ti].as_mut().unwrap();
                tower.indestructible = flag
                    && tower
                        .modules
                        .iter()
                        .any(|m| matches!(m, ModuleData::ActiveBody { .. }));
            }
        }
    }
    fn towers_of(&self, bridge: u32) -> [u32; 4] {
        self.object(bridge)
            .and_then(|o| o.bridge.as_ref())
            .map(|b| b.towers)
            .unwrap_or_default()
    }
    fn is_kind(&self, id: u32, kind: &str) -> bool {
        self.object(id)
            .is_some_and(|o| self.templates[o.template].is_kind_of(kind))
    }
    /// `BridgeBehavior::onDamage` and `BridgeTowerBehavior::onDamage`: the same share
    /// of each other part's maximum health, with this part as the source. A bridge
    /// ignores damage its towers passed on; a tower ignores both.
    pub(super) fn landmark_on_damage(
        &mut self,
        j: usize,
        source: u32,
        requested: f32,
        damage_type: crate::damage_types::DamageType,
        death: &str,
    ) {
        let o = self.objects[j].as_ref().unwrap();
        let (id, maximum, tower_of) = (o.actor.id, o.max_health, o.tower_of);
        let share = requested / maximum;
        let parts: Vec<u32> = if o.bridge.is_some() {
            if self.is_kind(source, "BRIDGE_TOWER") {
                return;
            }
            self.towers_of(id).to_vec()
        } else if tower_of != 0 && self.object(tower_of).is_some() {
            if self.is_kind(source, "BRIDGE") || self.is_kind(source, "BRIDGE_TOWER") {
                return;
            }
            let mut parts: Vec<u32> = self.towers_of(tower_of).to_vec();
            parts.push(tower_of);
            parts
        } else {
            return;
        };
        for part in parts.into_iter().filter(|&p| p != 0 && p != id) {
            let Some(max) = self.object(part).map(|o| o.max_health) else {
                continue;
            };
            self.damage_from(part, id, share * max, damage_type, death);
        }
    }
    /// `BridgeBehavior::onHealing` and `BridgeTowerBehavior::onHealing`.
    pub(super) fn landmark_on_healing(&mut self, j: usize, source: u32, amount: f32) {
        let o = self.objects[j].as_ref().unwrap();
        let (id, maximum, tower_of) = (o.actor.id, o.max_health, o.tower_of);
        let share = amount / maximum;
        let parts: Vec<u32> = if o.bridge.is_some() {
            if self.is_kind(source, "BRIDGE_TOWER") {
                return;
            }
            self.towers_of(id).to_vec()
        } else if tower_of != 0 && self.object(tower_of).is_some() {
            if self.is_kind(source, "BRIDGE") || self.is_kind(source, "BRIDGE_TOWER") {
                return;
            }
            let mut parts: Vec<u32> = self.towers_of(tower_of).to_vec();
            parts.push(tower_of);
            parts
        } else {
            return;
        };
        for part in parts.into_iter().filter(|&p| p != 0 && p != id) {
            if let Some(k) = self.index(part) {
                let max = self.objects[k].as_ref().unwrap().max_health;
                self.heal(k, share * max, id);
            }
        }
    }
    /// `BridgeBehavior::onBodyDamageStateChange`: a state other than rubble stops
    /// the timed death effects, then TerrainLogic updates every bridge's state. The
    /// Roads.ini transition sounds, FX and OCLs are not read (no stock landmark
    /// bridge entry has any).
    pub(super) fn landmark_state_changed(&mut self, index: usize, new: body::BodyDamage) {
        let o = self.objects[index].as_mut().unwrap();
        let Some(state) = o.bridge.as_mut() else {
            return;
        };
        if new != body::BodyDamage::Rubble {
            state.death_frame = 0;
        }
        let position = o.position;
        if !self.bridge_data(index).is_some_and(|d| d.roads) || self.bridge_at(position).is_none() {
            return;
        }
        self.update_bridge_damage_states();
    }
    /// `TerrainLogic::updateBridgeDamageStates` -> `Bridge::updateDamageState`: a
    /// bridge turning to rubble destroys its pathfind layer and every object on the
    /// layer that still touches the deck takes HUGE_DAMAGE_AMOUNT of falling damage
    /// (DEATH_SPLATTED) from itself; a bridge leaving rubble restores the layer.
    fn update_bridge_damage_states(&mut self) {
        let Some(terrain) = self.terrain.clone() else {
            return;
        };
        let bridges = terrain.bridges();
        for k in (0..self.bridge_infos.len().min(bridges.len())).rev() {
            self.bridge_infos[k].changed = false;
            let id = self.bridge_infos[k].object;
            if id == 0 {
                continue;
            }
            let Some(o) = self.object(id) else {
                self.bridge_infos[k].object = 0;
                continue;
            };
            let rubble = self.damage_state(o) == body::BodyDamage::Rubble;
            if rubble == self.bridge_infos[k].rubble {
                continue;
            }
            self.bridge_infos[k].rubble = rubble;
            self.bridge_infos[k].changed = true;
            let layer = bridges[k].layer;
            let tick = self.tick;
            if let Some(finder) = self.pathfinder.as_mut() {
                finder.change_bridge_state(layer, !rubble, tick);
            }
            if !rubble {
                continue;
            }
            let on_deck: Vec<u32> = self
                .objects()
                .filter(|o| Self::object_layer(o) == layer)
                .filter(|o| {
                    let minor = self.mover_minor(o);
                    terrain.interacts_with_bridge_layer(o.position, minor, layer)
                })
                .map(|o| o.actor.id)
                .collect();
            for victim in on_deck {
                self.damage_from(
                    victim,
                    victim,
                    HUGE_DAMAGE_AMOUNT,
                    crate::damage_types::DamageType::Falling,
                    "SPLATTED",
                );
            }
        }
        self.bridges_changed = true;
    }
    fn mover_minor(&self, o: &Object) -> f32 {
        o.ai.as_ref()
            .and_then(|a| a.motion())
            .map_or(0.0, |m| m.mover.minor_radius)
    }
    /// Object::setLayer: the pathfinder moves the object's cells to the new layer.
    pub(super) fn set_object_layer(&mut self, index: usize, layer: u8) {
        let position = self.objects[index].as_ref().unwrap().position;
        let Some(motion) = self.objects[index]
            .as_mut()
            .unwrap()
            .ai
            .as_mut()
            .and_then(|a| a.motion_mut())
        else {
            self.objects[index].as_mut().unwrap().plain_layer = layer;
            return;
        };
        if motion.mover.layer == layer {
            return;
        }
        if let Some(finder) = self.pathfinder.as_mut() {
            finder.remove_pos(&motion.mover);
            motion.mover.layer = layer;
            finder.update_pos(&motion.mover, position);
        } else {
            motion.mover.layer = layer;
        }
    }
    /// `BridgeBehavior::onDie`: the towers are killed (their ImmortalBody keeps
    /// them), whatever stands on the deck drops to the ground layer and falls (or
    /// is killed without physics), and the timed death effects start.
    pub(super) fn landmark_on_die(&mut self, index: usize) {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        if self.objects[index].as_ref().unwrap().bridge.is_none() {
            // BridgeTowerBehavior::onDie kills the bridge.
            let bridge = self.objects[index].as_ref().unwrap().tower_of;
            if bridge != 0 {
                self.kill_object(bridge);
            }
            return;
        }
        for tower in self.towers_of(id) {
            if tower != 0 {
                self.kill_object(tower);
            }
        }
        self.handle_objects_on_bridge_on_die(index);
        let tick = self.tick;
        if let Some(state) = self.objects[index].as_mut().unwrap().bridge.as_mut() {
            state.death_frame = tick;
        }
    }
    /// `BridgeBehavior::handleObjectsOnBridgeOnDie`: objects within the distance to
    /// the toLeft corner (2D from the center), on the bridge layer, not above it,
    /// no lower than the lowest corner and inside the deck polygon.
    fn handle_objects_on_bridge_on_die(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let center = o.position;
        let Some(k) = self.bridge_at(center) else {
            return;
        };
        let terrain = self.terrain.clone().unwrap();
        let bridge = &terrain.bridges()[k];
        let i = bridge.info;
        let polygon = [i.from_left, i.from_right, i.to_right, i.to_left];
        let low = polygon.iter().map(|c| c[2]).fold(polygon[0][2], f32::min);
        let radius =
            rgenerals_compat::numeric::hypot(i.to_left[0] - center[0], i.to_left[1] - center[1]);
        let Some(partition) = self.partition.as_ref() else {
            return;
        };
        let found = partition.in_range(center, radius, |other| {
            let p = self.object(other)?.position;
            Some(rgenerals_compat::numeric::hypot(
                p[0] - center[0],
                p[1] - center[1],
            ))
        });
        for (other, _) in found {
            let Some(o) = self.object(other) else {
                continue;
            };
            let t = &self.templates[o.template];
            if t.is_kind_of("BRIDGE")
                || t.is_kind_of("BRIDGE_TOWER")
                || self.height_above_terrain(o) > 0.0
                || o.position[2] < low
                || !point_inside_area(o.position, &polygon)
                || Self::object_layer(o) != bridge.layer
            {
                continue;
            }
            let k = self.index(other).unwrap();
            self.set_object_layer(k, crate::route::LAYER_GROUND);
            if let Some((_, physics)) = self.physics.get_mut(&other) {
                physics.set_allow_to_fall(true);
            } else {
                self.kill_object(other);
            }
        }
    }
    /// `BridgeBehavior::update`: after death each BridgeDieFX and BridgeDieOCL fires
    /// once its delay has passed, at its bone (ParentObject: an OCL made by the
    /// bridge itself), else at a random spot on the deck.
    pub(super) fn update_landmark(&mut self, index: usize) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let death_frame = o.bridge.as_ref().map_or(0, |b| b.death_frame);
        if death_frame == 0 {
            return SLEEP_NONE;
        }
        let (id, position) = (o.actor.id, o.position);
        let Some(data) = self.bridge_data(index).cloned() else {
            return SLEEP_NONE;
        };
        let elapsed = self.tick.wrapping_sub(death_frame);
        for fx in data.die_fx.iter().filter(|f| f.delay == elapsed) {
            let at = self.die_effect_position(id, position, fx, data.effects_height);
            self.effects.push(Effect {
                object: None,
                fx: fx.name.clone(),
                position: at,
                angle: None,
                player: None,
                concealed_by: vec![],
                radius: 0.0,
            });
        }
        for ocl in data.die_ocl.iter().filter(|f| f.delay == elapsed) {
            if ocl.bone == "ParentObject" {
                self.create_ocl(&ocl.name, id);
            } else {
                let at = self.die_effect_position(id, position, ocl, data.effects_height);
                self.create_ocl_at(&ocl.name, id, at, at, 0.0);
            }
        }
        SLEEP_NONE
    }
    fn die_effect_position(
        &mut self,
        id: u32,
        position: [f32; 3],
        effect: &Timed,
        height: f32,
    ) -> [f32; 3] {
        // getSingleLogicalBonePosition: the bone in the world, else the object's
        // position.
        if !effect.bone.is_empty() {
            let Some(offset) = effect.offset else {
                return position;
            };
            let transform = self.object_transform(id).unwrap_or_else(|| {
                let angle = self.object(id).map_or(0.0, |o| o.angle);
                crate::matrix::Matrix::from_yaw(position, angle)
            });
            let v = transform.rotate_vector(offset);
            let t = transform.translation();
            return std::array::from_fn(|k| t[k] + v[k]);
        }
        let Some(k) = self.bridge_at(position) else {
            return position;
        };
        let i = self.terrain.as_ref().unwrap().bridges()[k].info;
        // getRandomSurfacePosition.
        let a = self.random.logic.real(0.0, 1.0);
        let v1 = std::array::from_fn::<f32, 3, _>(|c| (i.to_left[c] - i.from_left[c]) * a);
        let b = self.random.logic.real(0.0, 1.0);
        let v2 = std::array::from_fn::<f32, 3, _>(|c| (i.from_right[c] - i.from_left[c]) * b);
        let mut at = std::array::from_fn(|c| v1[c] + v2[c] + i.from_left[c]);
        at[2] += self.random.logic.real(0.0, height);
        at
    }
}

/// Damage.h HUGE_DAMAGE_AMOUNT.
pub(super) const HUGE_DAMAGE_AMOUNT: f32 = 999_999.0;

/// Line2D.cpp `PointInsideArea2D`: even-odd crossings of a ray to a far point.
fn point_inside_area(p: [f32; 3], area: &[[f32; 3]; 4]) -> bool {
    const FAR: [f32; 2] = [1_000_000.0, 1_000_000.0];
    let mut crossings = 0;
    for k in 0..area.len() {
        let (c, d) = (area[k], area[(k + 1) % area.len()]);
        if intersect_line([p[0], p[1]], FAR, [c[0], c[1]], [d[0], d[1]]) {
            crossings += 1;
        }
    }
    crossings % 2 == 1
}
/// Line2D.cpp `IntersectLine2D` (parallel lines never intersect).
fn intersect_line(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> bool {
    let denom = (b[0] - a[0]) * (d[1] - c[1]) - (b[1] - a[1]) * (d[0] - c[0]);
    if denom == 0.0 {
        return false;
    }
    let r = ((a[1] - c[1]) * (d[0] - c[0]) - (a[0] - c[0]) * (d[1] - c[1])) / denom;
    let s = ((a[1] - c[1]) * (b[0] - a[0]) - (a[0] - c[0]) * (b[1] - a[1])) / denom;
    (0.0..=1.0).contains(&r) && (0.0..=1.0).contains(&s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived synthetic: even-odd crossings place points inside and outside
    /// a turned deck rectangle.
    #[test]
    fn point_inside_area_counts_crossings() {
        let deck = [
            [0.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 20.0, 0.0],
            [-10.0, 10.0, 0.0],
        ];
        assert!(point_inside_area([0.0, 10.0, 5.0], &deck));
        assert!(!point_inside_area([9.0, 1.0, 0.0], &deck));
        assert!(!point_inside_area([0.0, 25.0, 0.0], &deck));
    }
}
