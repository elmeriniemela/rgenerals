//! GameLogic `placeNetworkBuildingsForPlayer` / `placeObjectAtPosition`: a skirmish
//! player's starting building and units, placed once the movement and construction
//! systems exist and before supply and production start, which treat them like every
//! other initial object.
use super::*;

/// One player's start, resolved by the host from its PlayerTemplate and the map's
/// `Player_N_Start` / `Player_N_Rally` waypoints.
#[derive(Debug, Clone)]
pub struct Start {
    pub player: u32,
    /// StartingBuilding with its PlacementViewAngle.
    pub building: (String, f32),
    /// The StartingUnit0..9 entries that are set, with their PlacementViewAngle.
    pub units: Vec<(String, f32)>,
    pub start: [f32; 2],
    pub rally: Option<[f32; 2]>,
    /// The building's getBoundingSphereRadius.
    pub sphere: f32,
}

impl World {
    /// Places the building at the start waypoint, then each unit through
    /// findPositionAround the rally waypoint (else just south of the building);
    /// a unit without a position is skipped. Returns the created IDs.
    pub fn place_start(&mut self, start: &Start) -> Result<Vec<u32>, String> {
        if self.pathfinder.is_none() || self.construction.is_none() {
            return Err("start placement requires the movement and construction world".into());
        }
        let ground =
            |w: &World, x: f32, y: f32| w.terrain.as_ref().unwrap().sample(x, y).map(|s| s.height);
        let [x, y] = start.start;
        let building = self.place_at(start.player, &start.building, [x, y, ground(self, x, y)?])?;
        let mut ids = vec![building];
        let [x, y] = start.rally.unwrap_or([x, y - start.sphere / 2.0]);
        let center = [x, y, ground(self, x, y)?];
        let options = crate::supply::FindOptions {
            min_radius: start.sphere * 0.7,
            max_radius: start.sphere * 1.3,
            ignore: 0,
            source_to_path: 0,
            max_z_delta: 1e10,
            ally_units_of: 0,
            clear_cells_only: false,
        };
        for unit in &start.units {
            let mut rng = self.random.logic.clone();
            let found = self.find_position_around(
                center,
                &options,
                &mut rng,
                self.pathfinder.as_ref().unwrap(),
            );
            self.random.logic = rng;
            if let Some(at) = found {
                ids.push(self.place_at(start.player, unit, at)?);
            }
        }
        Ok(ids)
    }
    /// placeObjectAtPosition: created facing its PlacementViewAngle, added to the
    /// pathfind map, and a mobile unit moved to its adjusted destination.
    pub(super) fn place_at(
        &mut self,
        player: u32,
        (unit, angle): &(String, f32),
        at: [f32; 3],
    ) -> Result<u32, String> {
        let id = self.new_object(&Setup {
            id: None,
            player,
            unit: unit.clone(),
            position: at,
            angle: *angle,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
            team: None,
        })?;
        self.register_spawned(id)?;
        let index = self.index(id).unwrap();
        if let Some(mover) = self.mover(index).filter(|m| !m.airborne) {
            let mut dest = at;
            let ((), _) = self.with_motion(index, false, |_, ctx| {
                let ctx = ctx.unwrap();
                if ctx
                    .finder
                    .adjust_destination(&mover, ctx.units, ctx.position, &mut dest, None)
                {
                    ctx.finder
                        .update_goal(&mover, dest, crate::route::LAYER_GROUND);
                } else {
                    dest = at;
                }
            });
            self.set_position(id, dest)?;
        }
        // onStructureConstructionComplete: the building's power counts at once.
        let template = self.objects[index].as_ref().unwrap().template;
        if self.templates[template].is_kind_of("STRUCTURE") {
            self.score_structure_complete(id, false);
        } else {
            // onUnitCreated.
            self.score_built(id, true);
        }
        if let Some(c) = self.construction.as_mut()
            && let Some(p) = c.report.players.get_mut(&player)
            && c.specs[template].energy != 0
        {
            let e = c.specs[template].energy;
            if e > 0 {
                p.production += e;
            } else {
                p.consumption -= e;
            }
            let brown_out = p.production < p.consumption;
            self.power_brown_out(player, brown_out);
        }
        // onBuildComplete and team->setActive() run when the special power, supply,
        // upgrade and team systems are enabled (PreorderCreate is presentation only).
        Ok(id)
    }
}
