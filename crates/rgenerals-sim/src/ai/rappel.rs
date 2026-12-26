//! AIRappelState, from AIStates.cpp. Original source copyright Electronic Arts;
//! see docs/LICENSE.md and docs/NOTICE.md.
use super::*;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Rappel {
    building: bool,
    dest_z: f32,
    rate: f32,
}
impl Rappel {
    pub fn hash_state(&self, crc: &mut rgenerals_compat::checksum::Crc) {
        crc.update(&[self.building as u8]);
        for v in [self.dest_z, self.rate] {
            crc.update(&v.to_bits().to_le_bytes());
        }
    }
}
impl Ai {
    #[allow(clippy::too_many_arguments)]
    pub fn rappel<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        target: Option<u32>,
        position: [f32; 3],
        speed: f32,
    ) -> bool {
        if !self.allowed(world, id, false, CommandSource::Ai) {
            return false;
        }
        if let Some(m) = &mut self.motion {
            m.set_desired_speed(speed);
        }
        self.command(
            world,
            id,
            rng,
            effects,
            ctx,
            CommandSource::Ai,
            AI_RAPPEL_INTO,
            |s| {
                s.goal_object = target;
                s.goal_position = position;
            },
        );
        true
    }
}
impl<W: World> Bound<'_, '_, W> {
    pub(super) fn rappel_enter(&mut self) -> i32 {
        if !self.world.can_rappel(self.id) {
            return sm::FAILURE;
        }
        self.effects.rappelling = Some(true);
        let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) else {
            return sm::FAILURE;
        };
        self.effects.reset_physics = true;
        let height = self
            .ai
            .goal_object
            .and_then(|id| self.world.structure_height(id));
        // The highest healthy layer under the rappeller: a bridge deck stops it.
        let layer = c.finder.highest_healthy_layer_for_destination(c.position);
        let floor = c.finder.layer_height(c.position[0], c.position[1], layer);
        if height.is_none() {
            super::chinook::set_layer(m, c, layer);
        }
        self.ai.rappel = Rappel {
            building: height.is_some(),
            dest_z: floor + height.unwrap_or(0.0),
            rate: -m
                .desired_speed()
                .min(self.world.gravity(self.id).abs() * 30.0 * 2.5),
        };
        sm::CONTINUE
    }
    pub(super) fn rappel_update(&mut self) -> i32 {
        let (Some(m), Some(c)) = (self.motion.as_deref(), self.ctx.as_deref_mut()) else {
            return sm::FAILURE;
        };
        let layer = m.mover.layer;
        let st = &mut self.ai.rappel;
        if st.building
            && self
                .ai
                .goal_object
                .is_none_or(|id| self.world.effectively_dead(id))
        {
            st.building = false;
        }
        self.effects.rappel_velocity = Some(st.rate);
        if !st.building {
            st.dest_z = c.finder.layer_height(c.position[0], c.position[1], layer);
        }
        if c.position[2] > st.dest_z {
            return sm::CONTINUE;
        }
        let mut at = c.position;
        at[2] = st.dest_z;
        self.effects.park_at = Some(at);
        if st.building {
            self.effects.finish_rappel = self.ai.goal_object;
        }
        sm::SUCCESS
    }
}
