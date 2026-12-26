//! W3DModelDraw::validateWeaponBarrelInfo and handleClientRecoil.
use super::Track;
use rgenerals_assets::w3d::{LoadedModel, animation};
use rgenerals_sim::{
    matrix::IDENTITY,
    objects::{ConditionModel, DrawRecoil},
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Recoil {
    shift: f32,
    rate: f32,
    phase: u8,
    fired: Option<u32>,
    flash: bool,
}
impl Recoil {
    fn advance(&mut self, data: DrawRecoil) {
        match self.phase {
            1 => {
                self.shift += self.rate;
                self.rate *= data.damping;
                if self.shift >= data.maximum {
                    self.shift = data.maximum;
                    self.phase = 2;
                } else if self.rate.abs() < 0.01 {
                    self.phase = 2;
                }
            }
            2 => {
                self.shift -= data.settle;
                if self.shift <= 0.0 {
                    self.shift = 0.0;
                    self.phase = 0;
                }
            }
            _ => {}
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Barrel {
    pub fx: usize,
    pub recoil: usize,
    pub muzzle: usize,
}
/// Numbered barrels are the union of all four fields. Missing FX bones retain the
/// preceding FX bone when that barrel has a muzzle flash; bare names are fallback.
pub fn barrels(model: &LoadedModel, state: &ConditionModel, slot: usize) -> Vec<Barrel> {
    let names = [
        &state.fire_fx[slot],
        &state.recoil[slot],
        &state.muzzle[slot],
        &state.projectile_launch[slot],
    ];
    let find = |suffix: &str| {
        names.map(|name| {
            if name.is_empty() {
                0
            } else {
                animation::bone_index(model, &format!("{name}{suffix}"))
            }
        })
    };
    let mut out = vec![];
    let mut previous = 0;
    for n in 1..=99 {
        let [mut fx, recoil, muzzle, launch] = find(&format!("{n:02}"));
        if fx == 0 && muzzle != 0 {
            fx = previous;
        }
        if fx == 0 && recoil == 0 && muzzle == 0 && launch == 0 {
            break;
        }
        out.push(Barrel { fx, recoil, muzzle });
        previous = fx;
    }
    if out.is_empty() {
        let [fx, recoil, muzzle, launch] = find("");
        if fx != 0 || recoil != 0 || muzzle != 0 || launch != 0 {
            out.push(Barrel { fx, recoil, muzzle });
        }
    }
    out
}
impl Track {
    pub(super) fn step_recoil(
        &mut self,
        shots: &[rgenerals_sim::objects::Shot],
        tick: u32,
        data: DrawRecoil,
    ) {
        let previous = self.recoils.clone();
        for shot in shots.iter().filter(|s| s.source == self.id) {
            let list = &mut self.recoils[shot.slot];
            list.resize(list.len().max(shot.barrel as usize + 1), Recoil::default());
            let r = &mut list[shot.barrel as usize];
            r.phase = 1;
            r.rate = data.initial;
            r.fired = Some(tick);
        }
        for r in self.recoils.iter_mut().flatten() {
            r.flash = r.phase == 1;
            r.advance(data);
        }
        if self.recoils != previous
            || self.fx_frame != tick
                && self
                    .recoils
                    .iter()
                    .flatten()
                    .any(|r| r.fired == Some(self.fx_frame))
        {
            self.revision = self.revision.wrapping_add(1);
        }
        self.fx_frame = tick;
    }
    /// Bone controls and visibility use the same barrel projection as FireFX.
    pub fn recoil_controls(
        &self,
        barrels: &[Vec<Barrel>; 3],
    ) -> Vec<(usize, rgenerals_assets::w3d::Matrix)> {
        let mut controls = vec![];
        for (slot, barrels) in barrels.iter().enumerate() {
            for (index, barrel) in barrels.iter().enumerate() {
                if barrel.recoil == 0 {
                    continue;
                }
                let shift = self.recoils[slot].get(index).map_or(0.0, |r| r.shift);
                let mut m = IDENTITY.0;
                m[0][3] = -shift;
                controls.push((barrel.recoil, m));
            }
        }
        controls
    }
    pub fn muzzle_visibility(
        &self,
        model: &LoadedModel,
        barrels: &[Vec<Barrel>; 3],
        mask: &mut [bool],
    ) {
        for (slot, barrels) in barrels.iter().enumerate() {
            for (index, barrel) in barrels.iter().enumerate() {
                if barrel.muzzle == 0 {
                    continue;
                }
                let visible = self.recoils[slot].get(index).is_some_and(|r| {
                    if barrel.recoil == 0 {
                        r.fired == Some(self.fx_frame)
                    } else {
                        r.flash
                    }
                });
                for (mesh, hidden) in model.meshes.iter().zip(mask.iter_mut()) {
                    if mesh.bone == barrel.muzzle {
                        *hidden = !visible;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Source-derived: a firing frame flashes, recoil reaches its limit, then
    /// settles independently; a second shot restarts the impulse at that offset.
    #[test]
    fn recoil_impulse_flash_and_settle() {
        let data = DrawRecoil::default();
        let mut track = Track::new(7);
        let shot = rgenerals_sim::objects::Shot {
            source: 7,
            slot: 1,
            barrel: 2,
            target: [0.0; 3],
            victim: None,
        };
        track.step_recoil(&[shot], 1, data);
        let r = track.recoils[1][2];
        assert_eq!(r.shift, data.initial);
        assert!(r.flash);
        track.step_recoil(&[], 2, data);
        assert!(track.recoils[1][2].shift > r.shift);
        track.step_recoil(&[shot], 3, data);
        assert_eq!(track.recoils[1][2].shift, data.maximum);
        assert!(track.recoils[1][2].flash);
        track.step_recoil(&[], 4, data);
        assert!(!track.recoils[1][2].flash);
        assert!(track.recoils[1][2].shift < data.maximum);
        for tick in 5..100 {
            track.step_recoil(&[], tick, data);
        }
        assert_eq!(track.recoils[1][2].shift, 0.0);
        assert_eq!(track.recoils[1][2].phase, 0);
        assert!(track.recoils[0].is_empty());
    }
}
