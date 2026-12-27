//! `EMPUpdate`: the EMP pulse object disables vehicles and faction structures around
//! it once its fade starts, and downs aircraft in the air. See
//! docs/AIRCRAFT.md#emp.
use super::*;

/// `EMPUpdateModuleData`'s simulation fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmpData {
    /// Lifetime, StartFadeTime and DisabledDuration in frames.
    pub life: u32,
    pub fade: u32,
    pub disabled: u32,
    pub radius: f32,
    /// DoesNotAffect holds ALLIES.
    pub spare_allies: bool,
    pub spare_own_buildings: bool,
    /// StartScale, StartColor and EndColor (presentation: the drawable's instance
    /// scale and tint).
    #[serde(default)]
    pub start_scale: f32,
    #[serde(default)]
    pub start_color: [f32; 3],
    #[serde(default)]
    pub end_color: [f32; 3],
    /// DisableFXParticleSystem and SparksPerCubicFoot: the sparks on each victim.
    #[serde(default)]
    pub sparks: Option<String>,
    #[serde(default)]
    pub sparks_per_cubic_foot: f32,
}

/// What the client draws of a pulse: `EMPUpdate`'s scale and tint state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pulse<'a> {
    /// The frame of the first update.
    pub start: u32,
    /// `m_targetScale`, drawn by the constructor.
    pub target_scale: f32,
    pub data: &'a EmpData,
}

impl World {
    /// A pulse object's draw state, once it has updated.
    pub fn emp_pulse(&self, id: u32) -> Option<Pulse<'_>> {
        let o = self.object(id)?;
        let start = o.emp_start?;
        let data = o.modules.iter().find_map(|m| match m {
            ModuleData::Emp { data, .. } => Some(data),
            _ => None,
        })?;
        Some(Pulse {
            start,
            target_scale: o.emp_target_scale,
            data,
        })
    }
    /// An aircraft the pulse downed: `setTintStatus(TINT_STATUS_DISABLED)` on a dead
    /// object, which nothing clears.
    pub fn emp_downed(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| o.emp_downed)
    }
    /// DISABLED_EMP now.
    pub fn emp_disabled(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| o.emp_until > self.tick)
    }
    /// `Object::setDisabledUntil(DISABLED_EMP)`: the first disabling edge takes a
    /// power plant's production away and ends spy vision (`onDisabledEdge`).
    pub(super) fn set_emp_until(&mut self, index: usize, frame: u32) {
        if frame > self.tick {
            self.power_disable_sound(index, PowerDisable::Emp, true);
        }
        let o = self.objects[index].as_mut().unwrap();
        let changed = o.emp_until != frame;
        o.emp_until = frame;
        self.sync_disabled_edge(index);
        if changed {
            self.disable_dependents(index, true, |w, i| w.set_emp_until(i, frame));
        }
    }
    /// `setDisabledUntil` and `clearDisabled` for UNDERPOWERED, EMP, SUBDUED and
    /// HACKED: MiscAudio's BuildingDisabled or VehicleDisabled when none of those four
    /// held yet, and BuildingReenabled or VehicleReenabled when the last one clears.
    /// Call before the change.
    pub(super) fn power_disable_sound(
        &mut self,
        index: usize,
        kind: PowerDisable,
        disabling: bool,
    ) {
        let o = self.objects[index].as_ref().unwrap();
        let active = [o.underpowered, o.emp_until != 0, o.subdued, o.hacked];
        let k = kind as usize;
        let play = if disabling {
            !active.contains(&true)
        } else {
            active[k] && (0..4).all(|j| j == k || !active[j])
        };
        let t = &self.templates[o.template];
        let field = match (
            t.is_kind_of("STRUCTURE"),
            t.is_kind_of("VEHICLE"),
            disabling,
        ) {
            (true, _, true) => "BuildingDisabled",
            (true, _, false) => "BuildingReenabled",
            (false, true, true) => "VehicleDisabled",
            (false, true, false) => "VehicleReenabled",
            _ => return,
        };
        if play {
            let (id, position) = (o.actor.id, o.position);
            self.sound(id, SoundSource::Misc(field), Some(position), None);
        }
    }
    /// `Object::setDisabledUntil`'s new-frame edge: the contain's rider
    /// (`friend_getRider`) takes the same disabledness, and a SPAWNS_ARE_THE_WEAPONS
    /// object's slaves go idle and take it too (patch 1.01's `orderSlavesDisabledUntil`).
    /// `clearDisabled` passes a FOREVER type's clearing on the same way, without the
    /// idle (`orderSlavesToClearDisabled`).
    pub(super) fn disable_dependents(
        &mut self,
        index: usize,
        idle: bool,
        set: impl Fn(&mut Self, usize),
    ) {
        let o = self.objects[index].as_ref().unwrap();
        let rider = Self::transport_data_of(o).and_then(|d| {
            if d.helix {
                o.portable_rider
            } else if d.overlord.is_some() || !d.rider_change.is_empty() {
                o.contain.as_ref().and_then(|c| c.riders.first().copied())
            } else {
                None
            }
        });
        let slaves = if self.templates[o.template].is_kind_of("SPAWNS_ARE_THE_WEAPONS") {
            (o.modules.iter())
                .position(|m| matches!(m, ModuleData::Spawner { .. }))
                .and_then(|slot| o.spawn_states.get(&slot))
                .map_or(vec![], |s| s.members().to_vec())
        } else {
            vec![]
        };
        if let Some(r) = rider.and_then(|r| self.index(r)) {
            set(self, r);
        }
        for slave in slaves {
            if let Some(i) = self.index(slave) {
                if idle {
                    self.idle_object(slave);
                }
                set(self, i);
            }
        }
    }
    /// `EMPUpdate::update`: at StartFadeTime the pulse disables; at Lifetime it dies.
    /// The scale, tint and flash are presentation.
    pub(super) fn update_emp(&mut self, index: usize, data: &EmpData) -> u32 {
        let now = self.tick;
        let o = self.objects[index].as_mut().unwrap();
        // The constructor's frame, taken on the first update.
        let start = *o.emp_start.get_or_insert(now);
        let id = o.actor.id;
        if now == start + data.fade {
            self.emp_disable_attack(index, data);
        }
        if now >= start + data.life {
            self.kill_object(id);
        }
        SLEEP_NONE
    }
    /// `EMPUpdate::doDisableAttack`.
    fn emp_disable_attack(&mut self, index: usize, data: &EmpData) {
        let o = self.objects[index].as_ref().unwrap();
        let (id, player, position, producer) = (o.actor.id, o.actor.player, o.position, o.producer);
        // A pulse aimed at an airborne victim affects only airborne targets.
        let intended = self
            .object(producer)
            .and_then(|p| p.ai.as_ref())
            .and_then(Ai::current_victim);
        let only_airborne = intended
            .and_then(|v| self.object(v))
            .is_some_and(|v| v.airborne_target);
        let (Some(system), Some(partition)) = (self.projectiles.as_ref(), self.partition.as_ref())
        else {
            return;
        };
        if data.radius <= 0.0 {
            return;
        }
        let bounds = &system.bounds;
        let distance = |other: u32| {
            let o = self.object(other)?;
            Some(crate::projectile::point_distance_squared(
                position,
                o.position,
                &bounds[o.template],
            ))
        };
        let victims = partition.in_range(position, data.radius, distance);
        let until = self.tick + data.disabled;
        let mut processed = false;
        for (victim, _) in victims {
            let Some(v) = self.index(victim) else {
                continue;
            };
            let o = self.objects[v].as_ref().unwrap();
            let t = &self.templates[o.template];
            if victim == id || (only_airborne && !o.airborne_target) {
                continue;
            }
            let structure = t.is_kind_of("STRUCTURE");
            if data.spare_own_buildings && structure && o.actor.player == player {
                continue;
            }
            if !t.is_kind_of("VEHICLE") && !structure && !t.is_kind_of("SPAWNS_ARE_THE_WEAPONS") {
                continue;
            }
            if t.is_kind_of("AIRCRAFT") && o.airborne_target {
                // Downed outright (the original's @todo DEADSTICK), painted black.
                if !t.is_kind_of("EMP_HARDENED") {
                    self.kill_object(victim);
                    if let Some(o) = self.objects[v].as_mut() {
                        o.emp_downed = true;
                    }
                }
                continue;
            }
            if structure {
                if !t.kind_of.iter().any(|k| k.starts_with("FS_")) {
                    continue;
                }
            } else if data.spare_allies
                && self.object(id).is_some_and(|emp| {
                    self.object_relationship(o, emp) == crate::players::Relationship::Allies
                })
            {
                continue;
            }
            self.set_emp_until(v, until);
            processed |= intended == Some(victim);
            if let Some(system) = &data.sparks {
                self.emp_sparks(v, system, data);
            }
        }
        // A missed aircraft victim close enough is disabled anyway (lengthSqr against
        // radius * 2, as the original compares).
        if let Some(victim) = intended.filter(|_| !processed)
            && let Some(v) = self.index(victim)
        {
            let o = self.objects[v].as_ref().unwrap();
            let t = &self.templates[o.template];
            let d = [
                o.position[0] - position[0],
                o.position[1] - position[1],
                o.position[2] - position[2],
            ];
            let length_sqr = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            if t.is_kind_of("AIRCRAFT")
                && !t.is_kind_of("EMP_HARDENED")
                && (length_sqr <= data.radius * 2.0 || length_sqr <= 40.0 * 40.0)
            {
                self.set_emp_until(v, until);
            }
        }
    }
    /// `doDisableAttack`'s sparks: at least 15 emitters, SparksPerCubicFoot of the
    /// victim's footprint times its height (at most 10), each attached at a random
    /// point within the footprint and a dome as tall as the victim, living
    /// DisabledDuration - 30 frames after a 1..=100 frame delay.
    fn emp_sparks(&mut self, index: usize, system: &str, data: &EmpData) {
        let o = self.objects[index].as_ref().unwrap();
        let (object, template) = (o.actor.id, o.template);
        let Some(&g) = self.retained.geometries.get(template) else {
            return;
        };
        let height = self
            .projectiles
            .as_ref()
            .map_or(0.0, |p| p.bounds[template].above);
        let area = match g.shape {
            crate::partition::Shape::Box => 4.0 * g.major * g.minor,
            _ => std::f32::consts::PI * g.major * g.major,
        };
        let volume = area * height.min(10.0);
        let count = 15.max((data.sparks_per_cubic_foot * volume).ceil() as i32);
        let mut emitters = Vec::with_capacity(count as usize);
        for _ in 0..count {
            // GeometryInfo::makeRandomOffsetWithinFootprint.
            let mut offset = match g.shape {
                crate::partition::Shape::Box => [
                    self.random.logic.real(-g.major, g.major),
                    self.random.logic.real(-g.minor, g.minor),
                    0.0,
                ],
                _ => loop {
                    let x = self.random.logic.real(-g.major, g.major);
                    let y = self.random.logic.real(-g.major, g.major);
                    if x * x + y * y <= g.major * g.major {
                        break [x, y, 0.0];
                    }
                },
            };
            offset[2] = self.random.logic.int(3, height as i32) as f32;
            let length =
                (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2]).sqrt();
            if length > height {
                offset[2] = offset[2] / length * height;
            }
            let delay = self.random.logic.int(1, 100) as u32;
            emitters.push((offset, delay));
        }
        self.notices.push(Notice::EmpSparks {
            object,
            system: system.to_owned(),
            lifetime: data.disabled.saturating_sub(30),
            emitters,
        });
    }
}

/// The disabled types with MiscAudio's disabled and re-enabled sounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PowerDisable {
    Underpowered,
    Emp,
    Subdued,
    Hacked,
}
