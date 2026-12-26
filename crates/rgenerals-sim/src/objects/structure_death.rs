//! Source-derived StructureCollapseUpdate and StructureToppleUpdate. The logical
//! position stays fixed; sinking and falling are drawable transforms.
use super::*;
use crate::matrix::Matrix;
use rgenerals_compat::numeric::{atan2, cos, sin};
use std::f32::consts::{FRAC_PI_2, FRAC_PI_6, FRAC_PI_8, PI};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollapseData {
    pub mux: death::DieMux,
    pub delay: [u32; 2],
    pub burst_delay: [u32; 2],
    pub damping: f32,
    pub shudder: f32,
    pub big_burst_frequency: i32,
    pub height: f32,
    pub gravity: f32,
    /// INITIAL, DELAY, BURST, FINAL.
    pub fx: [Vec<String>; 4],
    pub ocl: [Vec<String>; 4],
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToppleData {
    pub mux: death::DieMux,
    pub delay: [u32; 2],
    pub burst_delay: [u32; 2],
    pub integrity: f32,
    pub decay: f32,
    pub height: f32,
    pub damage_fx_types: Vec<String>,
    pub start_fx: Option<String>,
    pub delay_fx: Option<String>,
    pub done_fx: Option<String>,
    pub crushing_fx: Option<String>,
    pub crushing_weapon: String,
    pub angle_fx: Vec<(f32, String)>,
    /// INITIAL, DELAY, FINAL.
    pub ocl: [Vec<String>; 3],
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct State {
    start: u32,
    burst: u32,
    falling: bool,
    pub(super) done: bool,
    velocity: f32,
    height: f32,
    angle: f32,
    integrity: f32,
    direction: [f32; 2],
    delay_position: [f32; 3],
    crushed: f32,
    transform: Matrix,
    offset: [f32; 3],
}
fn interval(random: &mut rgenerals_compat::random::Random, range: [u32; 2]) -> u32 {
    random.int(range[0] as i32, range[1] as i32) as u32
}
impl State {
    pub(super) fn hash_state(&self, word: &mut impl FnMut(u32)) {
        for v in [
            self.start,
            self.burst,
            u32::from(self.falling),
            u32::from(self.done),
        ] {
            word(v);
        }
        for v in [
            self.velocity,
            self.height,
            self.angle,
            self.integrity,
            self.crushed,
        ]
        .into_iter()
        .chain(self.direction)
        .chain(self.delay_position)
        .chain(self.offset)
        .chain(self.transform.0.into_iter().flatten())
        {
            word(v.to_bits());
        }
    }
}
impl World {
    pub fn post_collapse(&self, id: u32) -> bool {
        self.object(id)
            .is_some_and(|o| o.structure_death.values().any(|s| s.done))
    }
    /// Drawable instance translation and falling orientation, without moving the
    /// simulation's footprint, weapon origin or partition cells.
    pub fn structure_death_transform(&self, id: u32) -> Option<Matrix> {
        let s = self.object(id)?.structure_death.values().next()?;
        let mut m = s.transform;
        m.translate(s.offset[0], s.offset[1], s.offset[2]);
        Some(m)
    }
    fn structure_fx(&mut self, _id: u32, fx: Option<&str>, position: [f32; 3]) {
        if let Some(fx) = fx.filter(|s| !s.eq_ignore_ascii_case("NONE") && !s.is_empty()) {
            self.effects.push(Effect {
                object: None,
                fx: fx.to_owned(),
                position,
                angle: None,
                player: None,
                concealed_by: vec![],
                radius: 0.0,
            });
        }
    }
    fn structure_phase(&mut self, id: u32, fx: &[String], ocl: &[String], position: [f32; 3]) {
        if !fx.is_empty() {
            let pick = self.random.logic.int(0, fx.len() as i32 - 1) as usize;
            self.structure_fx(id, Some(&fx[pick]), position);
        }
        if !ocl.is_empty() {
            let pick = self.random.logic.int(0, ocl.len() as i32 - 1) as usize;
            if !ocl[pick].eq_ignore_ascii_case("NONE") {
                let angle = self.partition_angle(id);
                self.create_ocl_at(&ocl[pick], id, position, position, angle);
            }
        }
    }
    fn structure_damage_fx(&self, index: usize, data: &ToppleData) -> bool {
        self.objects[index]
            .as_ref()
            .unwrap()
            .last_damage_type
            .is_none_or(|t| {
                data.damage_fx_types
                    .iter()
                    .any(|n| n == crate::damage_types::DamageType::NAMES[t as usize])
            })
    }
    pub(super) fn begin_structure_death(&mut self, index: usize, slot: usize, killer: Option<u32>) {
        let o = self.objects[index].as_ref().unwrap();
        let (id, position) = (o.actor.id, o.position);
        let yaw = self.partition_angle(id);
        let mut state = State {
            start: 0,
            burst: 0,
            falling: false,
            done: false,
            velocity: 0.0,
            height: 0.0,
            angle: 0.001,
            integrity: 0.0,
            direction: [0.0; 2],
            delay_position: position,
            crushed: 0.0,
            transform: Matrix::from_yaw(position, yaw),
            offset: [0.0; 3],
        };
        match o.modules[slot].clone() {
            ModuleData::StructureCollapse { data, .. } => {
                state.start = self.tick + interval(&mut self.random.logic, data.delay);
                self.structure_phase(id, &data.fx[0], &data.ocl[0], position);
            }
            ModuleData::StructureTopple { data, .. } => {
                state.start = self.tick + interval(&mut self.random.logic, data.delay);
                let angle = if let Some(attacker) = killer.and_then(|id| self.object(id)) {
                    atan2(
                        position[1] - attacker.position[1],
                        position[0] - attacker.position[0],
                    ) + self.random.logic.real(-FRAC_PI_8, FRAC_PI_8)
                } else {
                    self.random.logic.real(0.0, 2.0 * PI)
                };
                state.direction = self.adjust_topple_direction(id, [cos(angle), sin(angle)]);
                let geometry = self
                    .partition
                    .as_ref()
                    .and_then(|p| p.entry(id))
                    .map(|e| e.geometry);
                let radius = geometry.map_or(0.0, |g| (g.major + g.minor) * 0.5 * 0.9);
                state.delay_position = [
                    position[0] + radius * cos(angle),
                    position[1] + radius * sin(angle),
                    0.0,
                ];
                state.delay_position[2] =
                    self.ground_height(state.delay_position[0], state.delay_position[1]);
                if self.structure_damage_fx(index, &data) {
                    self.structure_fx(id, data.start_fx.as_deref(), position);
                }
                self.structure_phase(id, &[], &data.ocl[0], position);
                state.burst = self.tick + interval(&mut self.random.client, data.burst_delay);
            }
            _ => return,
        }
        let o = self.objects[index].as_mut().unwrap();
        if let Some(ai) = &mut o.ai {
            ai.mark_as_dead();
        }
        o.structure_death.insert(slot, state);
        if let Some(handle) = self.ai_handle(index) {
            self.scheduler.wake_ai(handle, self.tick);
        }
        for selection in self.selections.values_mut() {
            selection.retain(|&o| o != id);
        }
        if let Some(handle) = self.module_handle(index, slot) {
            self.scheduler.set_wake_delay(handle, self.tick, SLEEP_NONE);
        }
    }
    pub(super) fn update_structure_death(&mut self, index: usize, slot: usize) -> u32 {
        let o = self.objects[index].as_mut().unwrap();
        let (id, position) = (o.actor.id, o.position);
        let Some(mut s) = o.structure_death.remove(&slot) else {
            return SLEEP_FOREVER;
        };
        if s.done {
            o.structure_death.insert(slot, s);
            return SLEEP_FOREVER;
        }
        match o.modules[slot].clone() {
            ModuleData::StructureCollapse { data, .. } => {
                if !s.falling && self.tick >= s.start {
                    s.falling = true;
                    self.structure_phase(id, &data.fx[2], &data.ocl[2], position);
                    s.burst = self.tick + interval(&mut self.random.logic, data.burst_delay);
                }
                if s.falling {
                    s.height -= s.velocity;
                    s.velocity -= data.gravity * (1.0 - data.damping);
                    if self.tick >= s.burst {
                        let phase = if self.random.logic.int(1, data.big_burst_frequency) == 1 {
                            2
                        } else {
                            1
                        };
                        self.structure_phase(id, &data.fx[phase], &data.ocl[phase], position);
                        s.burst += interval(&mut self.random.logic, data.burst_delay);
                    }
                    if s.height + data.height <= 0.0 {
                        s.done = true;
                        self.structure_phase(id, &data.fx[3], &data.ocl[3], position);
                    }
                }
                if !s.done {
                    s.offset = [
                        self.random.client.real(-data.shudder, data.shudder),
                        self.random.client.real(-data.shudder, data.shudder),
                        s.height,
                    ];
                } else {
                    s.offset = [0.0; 3];
                }
            }
            ModuleData::StructureTopple { data, .. } => {
                let show_fx = self.structure_damage_fx(index, &data);
                if !s.falling {
                    if self.tick >= s.burst {
                        self.structure_delay(id, &data, &mut s, show_fx);
                    }
                    if self.tick >= s.start {
                        s.falling = true;
                        s.integrity = data.integrity;
                    }
                }
                if s.falling {
                    s.velocity += 0.02 * sin(s.angle) * (1.0 - s.integrity);
                    if s.integrity > 0.0 {
                        s.integrity = (s.integrity * data.decay).max(0.0);
                    }
                    if show_fx {
                        for (angle, fx) in &data.angle_fx {
                            if *angle > s.angle && *angle <= s.angle + s.velocity {
                                self.death_fx(id, fx, true);
                            }
                        }
                    }
                    s.angle += s.velocity;
                    self.structure_crush(index, &data, &mut s, FRAC_PI_2, show_fx);
                    if s.angle >= FRAC_PI_2 {
                        s.velocity -= s.angle - FRAC_PI_2;
                        s.angle = FRAC_PI_2;
                        self.structure_crush(index, &data, &mut s, 0.0, show_fx);
                        self.structure_phase(id, &[], &data.ocl[2], position);
                        if show_fx && let Some(fx) = &data.done_fx {
                            self.death_fx(id, fx, true);
                        }
                        s.done = true;
                    }
                    if self.tick >= s.burst {
                        self.structure_delay(id, &data, &mut s, show_fx);
                    }
                    s.transform
                        .in_place_pre_rotate_x(-s.velocity * s.direction[1]);
                    s.transform
                        .in_place_pre_rotate_y(s.velocity * s.direction[0]);
                    if s.done {
                        s.transform =
                            Matrix::from_yaw(position, atan2(s.direction[1], s.direction[0]));
                    }
                }
            }
            _ => unreachable!(),
        }
        let sleep = if s.done { SLEEP_FOREVER } else { SLEEP_NONE };
        self.objects[index]
            .as_mut()
            .unwrap()
            .structure_death
            .insert(slot, s);
        sleep
    }
    fn structure_delay(&mut self, id: u32, data: &ToppleData, s: &mut State, show_fx: bool) {
        if show_fx {
            self.structure_fx(id, data.delay_fx.as_deref(), s.delay_position);
        }
        self.structure_phase(id, &[], &data.ocl[1], s.delay_position);
        s.burst = self.tick + interval(&mut self.random.client, data.burst_delay);
    }
    fn structure_crush(
        &mut self,
        index: usize,
        data: &ToppleData,
        s: &mut State,
        remaining: f32,
        show_fx: bool,
    ) {
        let theta = if remaining == 0.0 {
            0.0
        } else {
            remaining - s.angle
        };
        if theta > FRAC_PI_6
            || !self
                .retained
                .temp_weapons
                .contains_key(&data.crushing_weapon)
        {
            return;
        }
        let o = self.objects[index].as_ref().unwrap();
        let (id, position) = (o.actor.id, o.position);
        let angle = atan2(s.direction[1], s.direction[0]);
        let relative = atan2(s.transform.0[1][0], s.transform.0[0][0]) - angle;
        let width = self
            .partition
            .as_ref()
            .and_then(|p| p.entry(id))
            .map_or(0.0, |e| {
                let major = e.geometry.major * sin(relative);
                let minor = e.geometry.minor * cos(relative);
                (major * major + minor * minor).sqrt() * 0.5
            });
        let distance = data.height * (1.0 - sin(theta));
        let mut j = s.crushed;
        while j < distance {
            self.structure_damage_line(id, data, s.direction, position, j, width, show_fx);
            j += 25.0;
        }
        self.structure_damage_line(id, data, s.direction, position, distance, width, show_fx);
        s.crushed = j;
    }
    #[allow(clippy::too_many_arguments)]
    fn structure_damage_line(
        &mut self,
        id: u32,
        data: &ToppleData,
        direction: [f32; 2],
        position: [f32; 3],
        distance: f32,
        width: f32,
        show_fx: bool,
    ) {
        let mut lateral = -width;
        loop {
            let mut at = [
                position[0] + distance * direction[0] + lateral * direction[1],
                position[1] + distance * direction[1] + lateral * direction[0],
                0.0,
            ];
            at[2] = self.ground_height(at[0], at[1]);
            self.fire_temp_weapon(&data.crushing_weapon, id, at);
            if show_fx {
                self.structure_fx(id, data.crushing_fx.as_deref(), at);
            }
            if lateral == width {
                break;
            }
            lateral = (lateral + 25.0).min(width);
        }
        let mut middle = [
            position[0] + distance * direction[0],
            position[1] + distance * direction[1],
            0.0,
        ];
        middle[2] = self.ground_height(middle[0], middle[1]);
        self.structure_phase(id, &[], &data.ocl[2], middle);
    }
}
