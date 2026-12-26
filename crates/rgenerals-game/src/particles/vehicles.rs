//! W3DTruckDraw's Dust, DirtSpray and PowerslideSpray and W3DTankDraw's
//! TreadDebrisLeft/Right: systems attached to the object, created, started, stopped,
//! scaled and triggered as each track's draw module left them this frame.
use super::Particles;
use crate::draw_state::Binding;
use rgenerals_sim::objects::DrawVehicle;

impl Particles {
    pub fn vehicle_frame(&mut self, bindings: &[(String, Binding)]) {
        let mut alive = std::collections::HashSet::new();
        for (_, binding) in bindings {
            let names = match &binding.draw.vehicle {
                Some(DrawVehicle::Truck(t) | DrawVehicle::TankTruck(t, _)) => {
                    [&t.dust, &t.dirt, &t.powerslide]
                }
                Some(DrawVehicle::Tank(t)) => [&t.debris[0], &t.debris[1], &t.debris[1]],
                None => continue,
            };
            for track in &binding.tracks {
                for (slot, wanted) in track.vehicle.emitters.iter().enumerate() {
                    let Some(wanted) = wanted else { continue };
                    let key = (track.id, slot);
                    let existing = self.vehicles.get(&key).and_then(|&id| self.index(id));
                    let i = match existing {
                        Some(i) => i,
                        None => {
                            let Some(id) = self.attach(names[slot], track.id) else {
                                continue;
                            };
                            self.vehicles.insert(key, id);
                            self.index(id).unwrap()
                        }
                    };
                    alive.insert(key);
                    let s = &mut self.systems[i];
                    s.stopped = wanted.stopped;
                    s.size_coeff = wanted.size;
                    s.vel_coeff = wanted.velocity;
                    s.count_coeff = wanted.count;
                    if wanted.trigger {
                        s.burst_delay_left = 0;
                        s.delay_left = 0;
                    }
                }
            }
        }
        // tossEmitters with the draw module.
        let gone: Vec<_> = self
            .vehicles
            .keys()
            .filter(|k| !alive.contains(k))
            .copied()
            .collect();
        for key in gone {
            if let Some(id) = self.vehicles.remove(&key) {
                self.destroy(id);
            }
        }
    }
}
