use rsage_sim::{pathfinding::*, route::*, terrain::Terrain};
use std::sync::Arc;

struct Registry(Vec<(u32, i64, u64)>); // id, team, kinds
impl Units for Registry {
    fn exists(&self, id: u32) -> bool {
        self.0.iter().any(|o| o.0 == id)
    }
    fn allies(&self, a: u32, b: u32) -> bool {
        let team = |id| self.0.iter().find(|o| o.0 == id).map(|o| o.1);
        team(a) == team(b)
    }
    fn infantry(&self, id: u32) -> bool {
        self.0.iter().any(|o| o.0 == id && o.2 & 1 != 0)
    }
    fn has_ai(&self, id: u32) -> bool {
        self.exists(id)
    }
    fn can_crush_or_squish(&self, a: u32, b: u32) -> bool {
        // Every scripted object has crusher level 0.
        let _ = (a, b);
        false
    }
    fn idle(&self, id: u32) -> bool {
        self.exists(id)
    }
}

/// Source-derived aircraft goal ownership: a flying drone may hover over a ground
/// unit, but two flying units reserve different destinations. Moving/removal frees
/// the previous aircraft cells without touching the ground unit's goal.
#[test]
fn aircraft_destinations_reserve_separately_from_ground_units() {
    let terrain =
        Arc::new(Terrain::new(32, 32, 0, vec![0; 1024], vec![0; 128], vec![[31, 31]], 0).unwrap());
    let grid = GroundGrid::new(terrain, Water::new(vec![]).unwrap()).unwrap();
    let mut finder = Pathfinder::new(&grid).unwrap();
    let ground = Mover {
        id: 1,
        bounding_radius: 7.0,
        crusher: false,
        human: true,
        infantry: true,
        vehicle: false,
        dozer: false,
        harvester: false,
        no_collide: false,
        surfaces: LOCOMOTORSURFACE_GROUND | LOCOMOTORSURFACE_RUBBLE,
        downhill_only: false,
        ignored_obstacle: 0,
        can_path_through_units: false,
        airborne: false,
        aircraft: false,
        adjusts_aircraft_destination: false,
    };
    let air = Mover {
        id: 2,
        bounding_radius: 5.0,
        infantry: false,
        surfaces: LOCOMOTORSURFACE_AIR,
        airborne: true,
        adjusts_aircraft_destination: true,
        ..ground
    };
    let other = Mover { id: 3, ..air };
    let units = Registry(vec![(1, 1, 1), (2, 1, 0), (3, 1, 0)]);
    let start = [40.0, 40.0, 50.0];
    let mut goal = [80.0, 80.0, 50.0];
    finder.update_goal(&ground, goal, 0);
    let ground_before = finder.goal_position(&ground);
    assert!(finder.adjust_destination(&air, &units, start, &mut goal, None));
    assert_eq!(goal[..2], [85.0, 85.0]);
    finder.update_goal(&air, goal, 0);
    let mut blocked = goal;
    assert!(finder.adjust_destination(&other, &units, start, &mut blocked, None));
    assert_ne!(blocked[..2], goal[..2]);
    finder.update_goal(&air, [125.0, 125.0, 50.0], 0);
    let mut freed = goal;
    assert!(finder.adjust_destination(&other, &units, start, &mut freed, None));
    assert_eq!(freed[..2], goal[..2]);
    finder.remove_goal(&air);
    assert_eq!(finder.goal_position(&ground), ground_before);
}
