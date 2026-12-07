//! `CheckpointUpdate`: a gate that opens for allies while no enemy is near, by
//! shrinking its minor radius, from CheckpointUpdate.cpp.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use super::*;

/// `m_allyNear`, `m_enemyNear` and the gate's current minor radius (the template's
/// is `m_maxMinorRadius`); `open` is the last DOOR_1 animation it set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Checkpoint {
    ally_near: bool,
    enemy_near: bool,
    minor: Option<f32>,
    open: Option<bool>,
}
impl Checkpoint {
    /// DOOR_1_OPENING or DOOR_1_CLOSING, once the gate has changed.
    pub fn flag(&self) -> Option<&'static str> {
        self.open.map(|open| {
            if open {
                "DOOR_1_OPENING"
            } else {
                "DOOR_1_CLOSING"
            }
        })
    }
}

impl World {
    /// `CheckpointUpdate::update`, every frame: an enemy or ally within the vision
    /// range (`AI::findClosestEnemy`/`findClosestAlly` without qualifiers, at the
    /// full minor radius); a change animates the door, then the minor radius steps
    /// 0.333 toward closed, or toward zero while allies and no enemies are near
    /// (`setGeometryInfo` re-registers the object in the partition).
    pub(super) fn update_checkpoint(&mut self, index: usize) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let (id, template) = (o.actor.id, o.template);
        let Some(max) = self.retained.geometries.get(template).map(|g| g.minor) else {
            return SLEEP_NONE;
        };
        let mut state = o.checkpoint.unwrap_or_default();
        let (was_ally, was_enemy) = (state.ally_near, state.enemy_near);
        let range = o
            .vision_range
            .unwrap_or(self.templates[template].vision_range);
        state.enemy_near = self.closest_by_relationship(id, range, true).is_some();
        state.ally_near = self.closest_by_relationship(id, range, false).is_some();
        let change = was_ally != state.ally_near || was_enemy != state.enemy_near;
        let open = !state.enemy_near && state.ally_near;
        if change {
            state.open = Some(open);
        }
        let mut minor = state.minor.unwrap_or(max);
        if open {
            if minor > 0.0 {
                minor -= 0.333;
            }
        } else if minor < max {
            minor += 0.333;
        }
        state.minor = Some(minor);
        self.objects[index].as_mut().unwrap().checkpoint = Some(state);
        if let Some(p) = self.partition.as_mut() {
            p.set_minor_radius(id, minor.max(0.0));
        }
        SLEEP_NONE
    }
    /// `AI::findClosestEnemy(me, range, 0)` (live on-map enemies, enemy structures
    /// only as PartitionFilterRejectBuildings allows, no stealthed undetected ones) or
    /// `AI::findClosestAlly(me, range, 0)` (living allies on the same side of the
    /// map edge, never structures), FROM_BOUNDINGSPHERE_2D.
    fn closest_by_relationship(&self, id: u32, range: f32, enemies: bool) -> Option<u32> {
        let me = self.object(id)?;
        let computer = self.ai_controlled(id);
        let my_radius = self.bounding_circle_radius(me.template).unwrap_or(0.0);
        let off = self.off_map(me.position);
        self.partition.as_ref()?.closest(
            id,
            me.position,
            range,
            |other| {
                let target = self.object(other)?;
                let radius = self.bounding_circle_radius(target.template).unwrap_or(0.0);
                Some(geometry::boundary_distance(me.position, target.position, my_radius, radius).0)
            },
            |other| {
                let Some(target) = self.object(other) else {
                    return false;
                };
                if Self::effectively_dead(target) || self.off_map(target.position) != off {
                    return false;
                }
                let structure = self.templates[target.template].is_kind_of("STRUCTURE");
                if !enemies {
                    return !structure && self.allied(me, target);
                }
                self.hostile(me, target)
                    && !(structure && self.rejected_building(me, target, computer))
                    && !self.stealthed_undetected(other)
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived CheckpointUpdate: the gate opens (DOOR_1_OPENING) while an ally
    /// and no enemy is within its vision range, shrinking its partition minor radius
    /// 0.333 a frame, and closes again (DOOR_1_CLOSING) when an enemy comes near.
    #[test]
    fn checkpoint_opens_for_allies_and_closes_for_enemies() {
        let module = ModuleSpec {
            data: ModuleData::Checkpoint { tag: "gate".into() },
            interfaces: MODULEINTERFACE_UPDATE,
            phase: Phase::Normal,
            construct: vec![],
            created: vec![],
            helper: false,
        };
        let templates = vec![
            ThingTemplate {
                name: "Gate".into(),
                kind_of: vec!["STRUCTURE".into(), "IMMOBILE".into()],
                vision_range: 100.0,
                modules: vec![module],
                ..Default::default()
            },
            ThingTemplate {
                name: "Tank".into(),
                kind_of: vec!["VEHICLE".into()],
                ..Default::default()
            },
        ];
        let setup = |id, player, unit: &str, at: [f32; 2]| Setup {
            id: Some(id),
            player,
            unit: unit.into(),
            position: [at[0], at[1], 0.0],
            angle: 0.0,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
            team: None,
        };
        let s = Scenario {
            schema_version: 2,
            rules: crate::RULES.into(),
            content_fingerprint: "synthetic".into(),
            seed: 1,
            tick_limit: 10,
            objects: vec![
                setup(1, 2, "Gate", [50.0, 50.0]),
                setup(2, 2, "Tank", [60.0, 50.0]),
                setup(3, 3, "Tank", [140.0, 140.0]),
            ],
            ..Default::default()
        };
        let terrain = Arc::new(
            crate::terrain::Terrain::new(16, 16, 0, vec![0; 256], vec![0; 32], vec![[15, 15]], 0)
                .unwrap(),
        );
        let mut w = World::new(&s, templates.into(), "synthetic").unwrap();
        w.terrain = Some(terrain);
        let geometry = |shape, major, minor| crate::partition::Geometry {
            shape,
            small: true,
            major,
            minor,
        };
        use crate::partition::Shape;
        w.enable_partition(
            40.0,
            &[
                geometry(Shape::Box, 10.0, 5.0),
                geometry(Shape::Sphere, 1.0, 1.0),
            ],
        )
        .unwrap();
        let i = w.index(1).unwrap();
        let minor = |w: &World| {
            w.partition
                .as_ref()
                .unwrap()
                .entry(1)
                .unwrap()
                .geometry
                .minor
        };
        let flag = |w: &World| w.object(1).unwrap().checkpoint.and_then(|c| c.flag());
        for _ in 0..3 {
            assert_eq!(w.update_checkpoint(i), SLEEP_NONE);
        }
        assert_eq!(flag(&w), Some("DOOR_1_OPENING"));
        assert!((minor(&w) - (5.0 - 3.0 * 0.333)).abs() < 1e-4);
        w.set_position(3, [70.0, 50.0, 0.0]).unwrap();
        w.update_checkpoint(i);
        assert_eq!(flag(&w), Some("DOOR_1_CLOSING"));
        assert!((minor(&w) - (5.0 - 2.0 * 0.333)).abs() < 1e-4);
    }
}
