//! `GenerateMinefieldBehavior` (laying mines around an object) and
//! `MinefieldBehavior` (one mine with virtual mines, regeneration, scooting and
//! detonation on contact). See docs/ATTACK.md#minefields.
use super::*;
use crate::partition::{Geometry, Shape};
use std::f32::consts::PI;

/// `MAX_IMMUNITY`.
const MAX_IMMUNITY: usize = 3;
/// Detonation never leaves a mine below this health.
const MIN_HEALTH: f32 = 0.1;
/// `TheRelationshipNames` bits of DetonatedBy.
pub const DETONATED_BY_ENEMIES: u32 = 1;
pub const DETONATED_BY_NEUTRAL: u32 = 2;
pub const DETONATED_BY_ALLIES: u32 = 4;

/// `MinefieldBehaviorModuleData`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MineData {
    pub weapon: Option<String>,
    pub detonated_by: u32,
    pub stops_regen_after_creator_dies: bool,
    pub regenerates: bool,
    pub workers_detonate: bool,
    /// CreatorDeathCheckRate and ScootFromStartingPointTime in frames.
    pub creator_death_check_rate: u32,
    pub scoot_time: u32,
    pub virtual_mines: u32,
    pub repeat_detonate_move_thresh: f32,
    /// DegenPercentPerSecondAfterCreatorDies as a fraction.
    pub drain_per_second: f32,
    pub ocl: Option<String>,
    /// GameData Gravity (per frame squared) for the scoot fall.
    pub gravity: f32,
}

/// `GenerateMinefieldBehaviorModuleData`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GeneratorData {
    pub mine: String,
    pub upgraded_mine: String,
    pub distance: f32,
    pub density: f32,
    pub on_death: bool,
    pub border_only: bool,
    pub always_circular: bool,
    pub upgradable: bool,
    pub smart_border: bool,
    pub smart_border_skip_interior: bool,
    /// RandomJitter and SkipIfThisMuchUnderStructure as fractions.
    pub jitter: f32,
    pub skip_under_structure: f32,
    pub trigger: crate::upgrade::Trigger,
    /// GenerationFX, played on the generator once its mines are placed.
    #[serde(default)]
    pub fx: Option<String>,
}

/// MinefieldBehavior's state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mine {
    next_death_check: u32,
    scoot_left: u32,
    scoot_velocity: [f32; 3],
    scoot_acceleration: [f32; 3],
    /// `m_detonators`: who set it off and where.
    detonators: Vec<(u32, [f32; 3])>,
    /// `m_immunes`: (object, last collide frame).
    immunes: [(u32, u32); MAX_IMMUNITY],
    ignore_damage: bool,
    regenerates: bool,
    draining: bool,
    pub remaining: u32,
    /// MODELCONDITION_RUBBLE with OBJECT_STATUS_MASKED: no mine left to go off.
    pub masked: bool,
}
impl Mine {
    fn new(data: &MineData) -> Self {
        Self {
            next_death_check: 0,
            scoot_left: 0,
            scoot_velocity: [0.0; 3],
            scoot_acceleration: [0.0; 3],
            detonators: vec![],
            immunes: [(0, 0); MAX_IMMUNITY],
            ignore_damage: false,
            regenerates: data.regenerates,
            draining: false,
            remaining: data.virtual_mines,
            masked: false,
        }
    }
}

/// GenerateMinefieldBehavior's `m_generated`, `m_upgraded`, `m_target` and
/// `m_mineList`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Generator {
    generated: bool,
    upgraded: bool,
    pub target: Option<[f32; 3]>,
    mines: Vec<u32>,
}

/// `GeometryInfo::expandFootprint`.
fn expand(g: &mut Geometry, by: f32) {
    g.major += by;
    g.minor += by;
}

/// The borders `placeMines` lays around an object of geometry `g`: SmartBorder rings
/// a mine diameter apart until one reaches DistanceAroundObject, or BorderOnly's one
/// border at that distance.
fn borders(mut g: Geometry, mine: Geometry, data: &GeneratorData) -> Vec<Geometry> {
    let mine_radius = ability::bounding_circle(mine);
    if !data.smart_border {
        expand(&mut g, data.distance);
        return vec![g];
    }
    if !data.smart_border_skip_interior {
        g = mine;
    }
    if data.always_circular {
        let r = ability::bounding_circle(g);
        g = Geometry {
            shape: Shape::Cylinder,
            small: false,
            major: r,
            minor: r,
        };
    }
    expand(&mut g, mine_radius);
    let mut out = vec![];
    loop {
        out.push(g);
        expand(&mut g, mine_radius * 2.0);
        if ability::bounding_circle(g) >= data.distance {
            return out;
        }
    }
}

/// `placeMinesAroundCircle`'s points, a mine diameter apart from angle zero.
fn circle_points(center: [f32; 3], radius: f32, mine_radius: f32) -> Vec<[f32; 2]> {
    let count =
        rgenerals_compat::numeric::real_to_int_ceil(2.0 * PI * radius / (mine_radius * 2.0)).max(1);
    let step = 2.0 * PI / count as f32;
    let limit = 2.0 * PI - step * 0.5;
    let mut out = vec![];
    let mut angle = 0.0f32;
    while angle < limit {
        out.push([
            center[0] + radius * rgenerals_compat::numeric::cos(angle),
            center[1] + radius * rgenerals_compat::numeric::sin(angle),
        ]);
        angle += step;
    }
    out
}

/// `placeMinesAlongLine`'s points with the first one skipped.
fn line_points(start: [f32; 3], end: [f32; 3], mine_radius: f32) -> Vec<[f32; 2]> {
    let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
    let length = (dx * dx + dy * dy).sqrt();
    let count = rgenerals_compat::numeric::real_to_int_ceil(length / (mine_radius * 2.0)).max(1);
    let step = length / count as f32;
    let mut out = vec![];
    let mut place = step;
    while place <= length {
        out.push([
            start[0] + place * dx / length,
            start[1] + place * dy / length,
        ]);
        place += step;
    }
    out
}

impl World {
    /// The object's MinefieldBehavior (a LandMineInterface).
    pub(super) fn mine_data_of<'a>(&self, o: &'a Object) -> Option<&'a MineData> {
        o.modules.iter().find_map(|m| match m {
            ModuleData::Minefield { data, .. } => Some(data),
            _ => None,
        })
    }
    fn mine_data(&self, index: usize) -> Option<(usize, MineData)> {
        let o = self.objects[index].as_ref()?;
        o.modules.iter().enumerate().find_map(|(slot, m)| match m {
            ModuleData::Minefield { data, .. } => Some((slot, data.clone())),
            _ => None,
        })
    }
    fn mine_mut(&mut self, index: usize, data: &MineData) -> &mut Mine {
        self.objects[index]
            .as_mut()
            .unwrap()
            .mine
            .get_or_insert_with(|| Mine::new(data))
    }
    /// The mine's state, created as its constructor would.
    /// MinefieldBehavior's MODELCONDITION_RUBBLE: no virtual mines left.
    pub fn mine_masked(&self, id: u32) -> bool {
        self.object(id)
            .and_then(|o| o.mine.as_ref())
            .is_some_and(|m| m.masked)
    }
    pub fn mine_state(&self, id: u32) -> Option<Mine> {
        let index = self.index(id)?;
        let (_, data) = self.mine_data(index)?;
        Some(
            self.objects[index]
                .as_ref()?
                .mine
                .clone()
                .unwrap_or_else(|| Mine::new(&data)),
        )
    }
    /// `MinefieldBehavior::calcSleepTime`.
    fn mine_sleep(&self, mine: &Mine, data: &MineData) -> u32 {
        if mine.draining || mine.scoot_left > 0 || mine.immunes.iter().any(|i| i.0 != 0) {
            return SLEEP_NONE;
        }
        let mut sleep = SLEEP_FOREVER;
        if mine.regenerates && data.stops_regen_after_creator_dies {
            sleep = sleep.min(mine.next_death_check.wrapping_sub(self.tick));
        }
        sleep.max(1)
    }
    /// `MinefieldBehavior::update`: scoot, expire immunities, check the creator and
    /// drain once it is gone.
    pub(super) fn update_mine(&mut self, index: usize, data: &MineData) -> u32 {
        let now = self.tick;
        let id = self.objects[index].as_ref().unwrap().actor.id;
        let mut mine = self.mine_mut(index, data).clone();
        if mine.scoot_left > 0 {
            let mut p = self.objects[index].as_ref().unwrap().position;
            for (axis, value) in p.iter_mut().enumerate() {
                mine.scoot_velocity[axis] += mine.scoot_acceleration[axis];
                *value += mine.scoot_velocity[axis];
            }
            // Scooting mines always go on the highest layer, slightly above a deck.
            let layer = self
                .terrain
                .as_ref()
                .map_or(crate::route::LAYER_GROUND, |t| {
                    t.highest_layer_for_destination([p[0], p[1], 99999.0])
                });
            self.set_object_layer(index, layer);
            let mut ground = self
                .terrain
                .as_ref()
                .map_or(0.0, |t| t.layer_height(p[0], p[1], layer));
            if layer != crate::route::LAYER_GROUND {
                ground += 1.0;
            }
            if p[2] < ground || mine.scoot_left <= 1 {
                p[2] = ground;
            }
            let _ = self.set_position(id, p);
            mine.scoot_left -= 1;
        }
        for immune in &mut mine.immunes {
            if immune.0 != 0 && (self.object(immune.0).is_none() || now > immune.1 + 2) {
                *immune = (0, 0);
            }
        }
        if now >= mine.next_death_check && mine.regenerates && data.stops_regen_after_creator_dies {
            mine.next_death_check = now + data.creator_death_check_rate;
            let producer = self.objects[index].as_ref().unwrap().producer;
            if producer != 0 && self.object(producer).is_none_or(Self::effectively_dead) {
                mine.regenerates = false;
                mine.draining = true;
                // AutoHealBehavior::stopHealing.
                self.objects[index].as_mut().unwrap().heal_stopped = true;
            }
        }
        let draining = mine.draining;
        *self.mine_mut(index, data) = mine;
        if draining {
            let o = self.objects[index].as_ref().unwrap();
            let amount = o.max_health * data.drain_per_second / 30.0;
            self.damage_from(
                id,
                id,
                amount,
                crate::damage_types::DamageType::Unresistable,
                "NORMAL",
            );
        }
        let Some(index) = self.index(id) else {
            return SLEEP_FOREVER;
        };
        let mine = self.mine_mut(index, data).clone();
        self.mine_sleep(&mine, data)
    }
    /// `MinefieldBehavior::detonateOnce`.
    fn detonate_once(&mut self, index: usize, data: &MineData, position: [f32; 3]) {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        if let Some(weapon) = &data.weapon {
            self.fire_temp_weapon(weapon, id, position);
        }
        let Some(index) = self.index(id) else { return };
        let mine = self.mine_mut(index, data);
        mine.remaining = mine.remaining.saturating_sub(1);
        let (remaining, regenerates) = (mine.remaining, mine.regenerates);
        if !regenerates && remaining == 0 {
            self.queue_destroy(id);
        } else {
            let o = self.objects[index].as_ref().unwrap();
            let percent = remaining as f32 / data.virtual_mines as f32;
            let desired = (percent * o.max_health).max(MIN_HEALTH);
            let amount = o.actor.health - desired;
            if amount > 0.0 {
                self.mine_mut(index, data).ignore_damage = true;
                self.damage_from(
                    id,
                    id,
                    amount,
                    crate::damage_types::DamageType::Unresistable,
                    "NONE",
                );
                if let Some(index) = self.index(id) {
                    self.mine_mut(index, data).ignore_damage = false;
                }
            }
        }
        if let Some(index) = self.index(id) {
            let mine = self.mine_mut(index, data);
            mine.masked = mine.remaining == 0;
        }
        if let Some(ocl) = &data.ocl {
            self.create_ocl(ocl, id);
        }
    }
    /// `AIUpdateInterface::isClearingMines` with a goal object.
    fn clearing_mines(&self, o: &Object) -> bool {
        o.conditions.attacking
            && o.ai.as_ref().and_then(Ai::current_victim).is_some()
            && o.weapons(&self.templates)
                .and_then(|d| d.weapon(o.current_slot.get()))
                .is_some_and(|w| w.anti & crate::weapon_set::ANTI_MINE != 0)
    }
    /// `MinefieldBehavior::disarm`: a mine that does not regenerate is destroyed; one
    /// that does drops to MIN_HEALTH without detonating, with no virtual mines left
    /// (MODELCONDITION_RUBBLE, OBJECT_STATUS_MASKED) until it heals.
    pub(super) fn disarm_mine(&mut self, index: usize) {
        let Some((_, data)) = self.mine_data(index) else {
            return;
        };
        let id = self.objects[index].as_ref().unwrap().actor.id;
        if !self.mine_mut(index, &data).regenerates {
            self.queue_destroy(id);
            return;
        }
        let amount = self.objects[index].as_ref().unwrap().actor.health - MIN_HEALTH;
        self.mine_mut(index, &data).ignore_damage = true;
        self.damage_from(
            id,
            id,
            amount,
            crate::damage_types::DamageType::Unresistable,
            "NONE",
        );
        let Some(index) = self.index(id) else { return };
        let mine = self.mine_mut(index, &data);
        mine.ignore_damage = false;
        mine.remaining = 0;
        mine.masked = true;
    }
    /// `MinefieldBehavior::onCollide`.
    pub(super) fn mine_collide(&mut self, id: u32, other: u32) {
        let (Some(index), Some(o)) = (self.index(id), self.object(other)) else {
            return;
        };
        if Self::effectively_dead(o) {
            return;
        }
        let Some((slot, data)) = self.mine_data(index) else {
            return;
        };
        let now = self.tick;
        let other_position = o.position;
        let t = &self.templates[o.template];
        let worker = t.is_kind_of("INFANTRY") && t.is_kind_of("DOZER");
        let me = self.objects[index].as_ref().unwrap();
        let relationship = if self.allied(me, o) {
            DETONATED_BY_ALLIES
        } else if self.hostile(me, o) {
            DETONATED_BY_ENEMIES
        } else {
            DETONATED_BY_NEUTRAL
        };
        let clearing = self.clearing_mines(o);
        let mut mine = self.mine_mut(index, &data).clone();
        if mine.remaining == 0 {
            return;
        }
        // The immunity check comes first so the collide time stays fresh.
        if let Some(immune) = mine.immunes.iter_mut().find(|i| i.0 == other) {
            immune.1 = now;
            *self.mine_mut(index, &data) = mine;
            return;
        }
        if (!data.workers_detonate && worker)
            || data.detonated_by & relationship == 0
            || mine.scoot_left > 0
        {
            return;
        }
        // Mine clearers stay immune while they keep touching.
        if clearing {
            if let Some(immune) = mine.immunes.iter_mut().find(|i| i.0 == 0 || i.0 == other) {
                *immune = (other, now);
                let sleep = self.mine_sleep(&mine, &data);
                *self.mine_mut(index, &data) = mine;
                if let Some(h) = self.module_handle(index, slot) {
                    self.scheduler.set_wake_delay(h, now, sleep);
                }
            }
            return;
        }
        // A repeat detonator must move RepeatDetonateMoveThresh first.
        match mine.detonators.iter_mut().find(|d| d.0 == other) {
            Some(d) => {
                let delta: f32 = (0..3).map(|i| (other_position[i] - d.1[i]).powi(2)).sum();
                if delta <= data.repeat_detonate_move_thresh.powi(2) {
                    return;
                }
                d.1 = other_position;
            }
            None => mine.detonators.push((other, other_position)),
        }
        *self.mine_mut(index, &data) = mine;
        let position = self.clip_to_footprint(index, other_position);
        self.detonate_once(index, &data, position);
    }
    /// `GeometryInfo::clipPointToFootprint` around the mine's position.
    fn clip_to_footprint(&self, index: usize, mut p: [f32; 3]) -> [f32; 3] {
        let o = self.objects[index].as_ref().unwrap();
        let g = self.retained.geometries[o.template];
        let (dx, dy) = (p[0] - o.position[0], p[1] - o.position[1]);
        match g.shape {
            Shape::Box => {
                let (c, s) = (
                    rgenerals_compat::numeric::cos(o.angle),
                    rgenerals_compat::numeric::sin(o.angle),
                );
                let x = (dx * c + dy * s).clamp(-g.major, g.major);
                let y = (-dx * s + dy * c).clamp(-g.minor, g.minor);
                p[0] = o.position[0] + x * c - y * s;
                p[1] = o.position[1] + x * s + y * c;
            }
            _ => {
                let distance = (dx * dx + dy * dy).sqrt();
                if distance > g.major {
                    p[0] = o.position[0] + dx * g.major / distance;
                    p[1] = o.position[1] + dy * g.major / distance;
                }
            }
        }
        p
    }
    /// `MinefieldBehavior::onDamage` / `onHealing`, before the death check: detonate
    /// until the virtual mines match the health. A regenerating mine emptied by
    /// weapon damage keeps MIN_HEALTH and does not die.
    pub(super) fn mine_on_damage(
        &mut self,
        index: usize,
        damage_type: crate::damage_types::DamageType,
        source: u32,
    ) {
        let Some((_, data)) = self.mine_data(index) else {
            return;
        };
        let id = self.objects[index].as_ref().unwrap().actor.id;
        if self.mine_mut(index, &data).ignore_damage {
            return;
        }
        loop {
            let Some(index) = self.index(id) else { return };
            let o = self.objects[index].as_ref().unwrap();
            let expected = data.virtual_mines as f32 * o.actor.health / o.max_health;
            let expected = if damage_type == crate::damage_types::DamageType::Healing {
                rgenerals_compat::numeric::real_to_int_floor(expected)
            } else {
                rgenerals_compat::numeric::real_to_int_ceil(expected)
            }
            .min(data.virtual_mines as i32)
            .max(0) as u32;
            let mine = self.mine_mut(index, &data);
            if mine.remaining < expected {
                mine.remaining = expected;
            } else if mine.remaining > expected {
                if mine.draining
                    && source == id
                    && damage_type == crate::damage_types::DamageType::Unresistable
                {
                    // Draining ditches a mine without detonating.
                    mine.remaining -= 1;
                } else {
                    let position = self.objects[index].as_ref().unwrap().position;
                    self.detonate_once(index, &data, position);
                    // A destroyed mine stops here.
                    if self.pending_destroy.contains(&id) {
                        return;
                    }
                }
            } else {
                break;
            }
        }
        let Some(index) = self.index(id) else { return };
        let mine = self.mine_mut(index, &data);
        mine.masked = mine.remaining == 0;
        let (empty, regenerates) = (mine.remaining == 0, mine.regenerates);
        let o = self.objects[index].as_mut().unwrap();
        if empty && regenerates && o.actor.health < MIN_HEALTH {
            o.actor.health = MIN_HEALTH;
        }
    }
    /// `MinefieldBehavior::setScootParms`: from the producer's position to `end`, at
    /// least as long as the fall takes.
    fn set_scoot(&mut self, index: usize, data: &MineData, start: [f32; 3], end: [f32; 3]) {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        let mut scoot = data.scoot_time;
        let end = [end[0], end[1], self.ground_height(end[0], end[1])];
        if start[2] > end[2] {
            let fall = rgenerals_compat::numeric::real_to_int_ceil(
                (2.0 * (start[2] - end[2]) / data.gravity.abs()).sqrt(),
            )
            .max(0) as u32;
            scoot = scoot.max(fall);
        }
        let (dx, dy, dz) = (end[0] - start[0], end[1] - start[1], end[2] - start[2]);
        let distance = (dx * dx + dy * dy).sqrt();
        if scoot == 0 || (distance <= 0.1 && dz.abs() <= 0.1) {
            let _ = self.set_position(id, end);
            self.mine_mut(index, data).scoot_left = 0;
            return;
        }
        let t = scoot as f32;
        let speed = distance / t;
        let acceleration = (2.0 * (distance - speed * t) / (t * t)).abs();
        let (nx, ny) = if distance <= 0.1 {
            (0.0, 0.0)
        } else {
            (dx / distance, dy / distance)
        };
        let _ = self.set_position(id, start);
        let mine = self.mine_mut(index, data);
        mine.scoot_velocity = [nx * speed, ny * speed, 0.0];
        mine.scoot_acceleration = [-nx * acceleration, -ny * acceleration, data.gravity];
        mine.scoot_left = scoot;
        let mine = mine.clone();
        let sleep = self.mine_sleep(&mine, data);
        if let Some(slot) = self.mine_data(index).map(|(slot, _)| slot)
            && let Some(h) = self.module_handle(index, slot)
        {
            self.scheduler.set_wake_delay(h, self.tick, sleep);
        }
    }
    fn generator(&self, index: usize) -> Option<(usize, GeneratorData)> {
        let o = self.objects[index].as_ref()?;
        o.modules.iter().enumerate().find_map(|(slot, m)| match m {
            ModuleData::GenerateMinefield { data, .. } => Some((slot, data.clone())),
            _ => None,
        })
    }
    /// `GenerateMinefieldBehavior::update`: once laid, an upgradable field swaps its
    /// mines for the upgraded ones when the object has Upgrade_ChinaEMPMines (the
    /// name is hard-coded; UpgradedTriggeredBy is not read).
    pub(super) fn update_minefield_generator(&mut self, index: usize, data: &GeneratorData) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        if o.minefield.upgraded || !data.upgradable {
            return SLEEP_FOREVER;
        }
        if o.minefield.generated && o.object_upgrades.contains("Upgrade_ChinaEMPMines") {
            let o = self.objects[index].as_mut().unwrap();
            o.minefield.upgraded = true;
            for mine in std::mem::take(&mut o.minefield.mines) {
                if self.object(mine).is_some() {
                    self.queue_destroy(mine);
                }
            }
            self.objects[index].as_mut().unwrap().minefield.generated = false;
            self.place_mines(index, data);
        }
        SLEEP_NONE
    }
    /// `GenerateMinefieldBehavior::upgradeImplementation`.
    pub(super) fn minefield_upgraded(&mut self, index: usize) {
        if let Some((_, data)) = self.generator(index) {
            self.place_mines(index, &data);
        }
    }
    /// `GenerateMinefieldBehavior::onDie`.
    pub(super) fn minefield_on_die(&mut self, index: usize, data: &GeneratorData) {
        if data.on_death {
            self.place_mines(index, data);
        }
    }
    /// `GenerateMinefieldBehavior::placeMines`; the GenerationFX is presentation.
    fn place_mines(&mut self, index: usize, data: &GeneratorData) {
        // A world without movement (the factory census) creates nothing.
        if !self.movement_enabled {
            return;
        }
        let o = self.objects[index].as_mut().unwrap();
        if o.minefield.generated {
            return;
        }
        o.minefield.generated = true;
        let (id, position, template, angle) = (o.actor.id, o.position, o.template, o.angle);
        let name = if o.minefield.upgraded {
            &data.upgraded_mine
        } else {
            &data.mine
        };
        let Some(mine) = self.templates.iter().position(|t| t.name == *name) else {
            self.boundary(id, "minefield: mine template unavailable");
            return;
        };
        if !data.smart_border && !data.border_only {
            self.boundary(id, "minefield: footprint-filling minefields not ported");
            return;
        }
        let target = o.minefield.target.unwrap_or(position);
        let mine_geometry = self.retained.geometries[mine];
        let mine_radius = ability::bounding_circle(mine_geometry);
        if data.smart_border && !data.smart_border_skip_interior {
            self.place_mine_at(index, target, mine, data);
        }
        for g in borders(self.retained.geometries[template], mine_geometry, data) {
            if g.shape == Shape::Box && !data.always_circular {
                // placeMinesAroundRect: the corners come from the object's own
                // transform, not the target, as in the original.
                let (c, s) = (
                    rgenerals_compat::numeric::cos(angle),
                    rgenerals_compat::numeric::sin(angle),
                );
                let p = position;
                let corner = |x: f32, y: f32| [p[0] + x * c - y * s, p[1] + x * s + y * c, p[2]];
                let corners = [
                    corner(g.major, g.minor),
                    corner(-g.major, g.minor),
                    corner(-g.major, -g.minor),
                    corner(g.major, -g.minor),
                ];
                for k in 0..4 {
                    for at in line_points(corners[k], corners[(k + 1) % 4], mine_radius) {
                        self.place_jittered(index, at, mine, data, mine_radius);
                    }
                }
            } else {
                for at in circle_points(target, g.major, mine_radius) {
                    self.place_jittered(index, at, mine, data, mine_radius);
                }
            }
        }
        // FXList::doFXObj(m_genFX, obj).
        if let Some(fx) = &data.fx {
            self.death_fx(id, fx, true);
        }
    }
    fn place_jittered(
        &mut self,
        index: usize,
        at: [f32; 2],
        mine: usize,
        data: &GeneratorData,
        mine_radius: f32,
    ) {
        let at = self.jittered(
            [at[0], at[1], self.ground_height(at[0], at[1])],
            mine_radius * data.jitter,
        );
        self.place_mine_at(index, at, mine, data);
    }
    /// `offsetBySmallRandomAmount`: two draws even without jitter.
    fn jittered(&mut self, mut p: [f32; 3], amount: f32) -> [f32; 3] {
        p[0] += self.random.logic.real(-amount, amount);
        p[1] += self.random.logic.real(-amount, amount);
        p
    }
    /// `placeMineAt`: no mine in water, on a cliff, or mostly under a structure. The
    /// mine belongs to the owner and is produced by the generator.
    /// `TerrainLogic::isUnderwater`: the pathfind cell's WATER kind stands in for the
    /// water test.
    pub(super) fn underwater(&self, at: [f32; 3]) -> bool {
        let cell = |v: f32| {
            rgenerals_compat::numeric::real_to_int_floor(v / crate::pathfinding::CELL_SIZE)
        };
        self.pathfinder
            .as_ref()
            .and_then(|p| p.cell_kind(cell(at[0]), cell(at[1])))
            .is_some_and(|(kind, _)| kind & 0xf == crate::pathfinding::CELL_WATER)
    }
    fn place_mine_at(&mut self, index: usize, at: [f32; 3], mine: usize, data: &GeneratorData) {
        let o = self.objects[index].as_ref().unwrap();
        let (id, player, origin) = (o.actor.id, o.actor.player, o.position);
        // Water and cliffs only refuse a mine on the ground layer: a deck takes it.
        let ground = self.terrain.as_ref().is_none_or(|t| {
            t.highest_layer_for_destination([at[0], at[1], 99999.0]) == crate::route::LAYER_GROUND
        });
        let underwater = ground && self.underwater(at);
        let cliff = ground
            && self
                .terrain
                .as_ref()
                .and_then(|t| t.sample(at[0], at[1]).ok())
                .is_some_and(|s| s.cliff);
        if underwater || cliff {
            return;
        }
        let angle = self.random.logic.real(-PI, PI);
        let mut g = self.retained.geometries[mine];
        let radius = ability::bounding_circle(g);
        expand(&mut g, radius * -(1.0 - data.skip_under_structure));
        if self.structure_overlaps(at, g, angle, mine) {
            return;
        }
        let name = self.templates[mine].name.clone();
        let Some(created) = self.new_payload_object(&name, player, at, angle) else {
            return;
        };
        let Some(c) = self.index(created) else { return };
        self.objects[c].as_mut().unwrap().producer = id;
        if let Some((_, mine_data)) = self.mine_data(c) {
            self.set_scoot(c, &mine_data, origin, at);
        }
        if data.upgradable {
            self.objects[index]
                .as_mut()
                .unwrap()
                .minefield
                .mines
                .push(created);
        }
    }
    /// `iteratePotentialCollisions` finds a STRUCTURE overlapping the geometry.
    fn structure_overlaps(&self, at: [f32; 3], g: Geometry, angle: f32, template: usize) -> bool {
        let (Some(partition), Some(system)) = (self.partition.as_ref(), self.projectiles.as_ref())
        else {
            return false;
        };
        let this = proj::Collider {
            position: at,
            shape: g.shape,
            major: g.major,
            minor: g.minor,
            bounds: system.bounds[template],
            angle,
        };
        let range = ability::bounding_circle(g).max(0.0);
        partition
            .in_range(at, range, |other| {
                let o = self.object(other)?;
                if !self.templates[o.template].is_kind_of("STRUCTURE") {
                    return None;
                }
                let that = self.collider(other)?;
                (proj::collides(&this, &that) == Some(true)).then_some(0.0)
            })
            .into_iter()
            .next()
            .is_some()
    }
}
use crate::projectile as proj;

#[cfg(test)]
mod tests {
    use super::*;

    fn cylinder(major: f32) -> Geometry {
        Geometry {
            shape: Shape::Cylinder,
            small: false,
            major,
            minor: major,
        }
    }

    /// placeMines with SmartBorder and AlwaysCircular: rings start at the object's
    /// bounding radius plus a mine radius and step a mine diameter until one reaches
    /// DistanceAroundObject; each ring's mines touch, starting at angle zero.
    #[test]
    fn smart_circular_border_lays_rings_of_touching_mines() {
        let mut data = GeneratorData {
            mine: "mine".into(),
            upgraded_mine: String::new(),
            distance: 40.0,
            density: 0.01,
            on_death: false,
            border_only: true,
            always_circular: true,
            upgradable: false,
            smart_border: true,
            smart_border_skip_interior: true,
            jitter: 0.0,
            skip_under_structure: 0.33,
            trigger: Default::default(),
            fx: None,
        };
        // A 20 x 15 box is circled at its bounding radius 25: one ring at 35.
        let building = Geometry {
            shape: Shape::Box,
            small: false,
            major: 20.0,
            minor: 15.0,
        };
        let rings: Vec<f32> = borders(building, cylinder(10.0), &data)
            .iter()
            .map(|g| g.major)
            .collect();
        assert_eq!(rings, [35.0]);
        // The cluster mine starts inside: rings at 20, 40 and 60 for 80 feet.
        data.distance = 80.0;
        data.smart_border_skip_interior = false;
        let rings: Vec<f32> = borders(building, cylinder(10.0), &data)
            .iter()
            .map(|g| g.major)
            .collect();
        assert_eq!(rings, [20.0, 40.0, 60.0]);
        // ceil(2 pi 30 / 20) = 10 mines on a 30-foot ring.
        let points = circle_points([80.0, 80.0, 0.0], 30.0, 10.0);
        assert_eq!(points.len(), 10);
        for (k, p) in points.iter().enumerate() {
            let angle = k as f32 * 2.0 * PI / 10.0;
            assert!((p[0] - (80.0 + 30.0 * rgenerals_compat::numeric::cos(angle))).abs() < 1e-3);
            assert!((p[1] - (80.0 + 30.0 * rgenerals_compat::numeric::sin(angle))).abs() < 1e-3);
        }
        // A 50-foot side holds three mines after the skipped start.
        let line = line_points([0.0, 0.0, 0.0], [50.0, 0.0, 0.0], 10.0);
        assert_eq!(line, [[16.666666, 0.0], [33.333332, 0.0], [50.0, 0.0]]);
    }
}
