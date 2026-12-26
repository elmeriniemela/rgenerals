use rgenerals_sim::{pathfinding::*, route::*, terrain::Terrain};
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
        wings: false,
        not_path_around: 0,
        layer: rgenerals_sim::route::LAYER_GROUND,
        minor_radius: 7.0,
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

/// Source-derived PathfindLayer: a cliff trench splits a plateau, so ground movers
/// cannot cross until a bridge spans it. The bridge's entry cells link its layer to
/// the ground, the path climbs onto the layer at one end and leaves at the other,
/// and the nodes over the trench sit on the deck.
#[test]
fn bridge_layer_carries_a_path_over_a_trench() {
    use rgenerals_sim::bridge::{Bridge, Info};
    // 40 high everywhere but a trench at x 120..200, flagged as cliff.
    let mut heights = vec![64u8; 1024];
    let mut cliff = vec![0u8; 128];
    for y in 0..32 {
        for x in 12..20 {
            heights[y * 32 + x] = 0;
            cliff[y * 4 + (x >> 3)] |= 1 << (x & 7);
        }
    }
    let terrain = Terrain::new(32, 32, 0, heights, cliff, vec![[31, 31]], 0).unwrap();
    let mover = Mover {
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
        wings: false,
        not_path_around: 0,
        layer: LAYER_GROUND,
        minor_radius: 7.0,
    };
    let units = Registry(vec![(1, 1, 1)]);
    let (from, to) = ([50.0, 150.0, 40.0], [260.0, 150.0, 40.0]);
    let finder = |terrain: Terrain| {
        let grid = GroundGrid::new(Arc::new(terrain), Water::new(vec![]).unwrap()).unwrap();
        Pathfinder::new(&grid).unwrap()
    };
    let route = |terrain: Terrain| finder(terrain).find_path(&mover, &units, from, to);
    assert!(
        route(terrain.clone()).is_none(),
        "the trench blocks the ground"
    );
    let mut bridged = terrain;
    bridged.set_bridges(vec![Bridge::new(Info {
        from: [100.0, 150.0, 40.25],
        to: [210.0, 150.0, 40.25],
        width: 40.0,
        from_left: [100.0, 170.0, 40.25],
        from_right: [100.0, 130.0, 40.25],
        to_left: [210.0, 170.0, 40.25],
        to_right: [210.0, 130.0, 40.25],
    })]);
    assert_eq!(bridged.bridges()[0].layer, 2);
    assert_eq!(bridged.layer_height(150.0, 150.0, 2), 40.25);
    assert_eq!(bridged.layer_height(150.0, 150.0, LAYER_GROUND), 0.0);
    let path = route(bridged.clone()).expect("the bridge connects the plateaus");
    let over: Vec<_> = path
        .nodes
        .iter()
        .filter(|n| (120.0..200.0).contains(&n.pos[0]))
        .collect();
    assert!(!over.is_empty());
    assert!(
        over.iter().all(|n| n.layer == 2 && n.pos[2] == 40.25),
        "{over:?}"
    );
    assert_eq!(path.last().layer, LAYER_GROUND);
    // Pathfinder::changeBridgeState: a rubble bridge's layer is BRIDGE_IMPASSABLE and
    // its entry cells no longer lead onto it, once the zones are recalculated.
    let mut finder = finder(bridged);
    finder.change_bridge_state(2, false, 10);
    assert_eq!(finder.next_zone_calculation(), 310);
    assert!(finder.recalculate_zones_if_needed(310).unwrap());
    assert!(
        finder.find_path(&mover, &units, from, to).is_none(),
        "the destroyed bridge carries no path"
    );
    // findBrokenBridge: repairing layer 2 would join the plateaus; a point on the same
    // plateau needs no bridge.
    assert_eq!(finder.find_broken_bridge(mover.surfaces, from, to), Some(2));
    assert!(!finder.quick_does_path_exist(mover.surfaces, from, to));
    assert_eq!(
        finder.find_broken_bridge(mover.surfaces, from, [50.0, 250.0, 40.0]),
        None
    );
    finder.change_bridge_state(2, true, 400);
    assert!(finder.recalculate_zones_if_needed(700).unwrap());
    assert!(
        finder.find_path(&mover, &units, from, to).is_some(),
        "the repaired bridge carries the path again"
    );
    assert_eq!(finder.find_broken_bridge(mover.surfaces, from, to), None);
}

/// Source-derived Pathfinder::patchPath: a vehicle stuck behind an ally that parked on
/// its route searches back to the first free node past the ally and keeps the rest of
/// its old path; with the old goal itself occupied there is nothing to patch to.
#[test]
fn stuck_mover_patches_around_a_parked_ally_onto_its_old_path() {
    let terrain =
        Arc::new(Terrain::new(32, 32, 0, vec![0; 1024], vec![0; 128], vec![[31, 31]], 0).unwrap());
    let grid = GroundGrid::new(terrain, Water::new(vec![]).unwrap()).unwrap();
    let mut finder = Pathfinder::new(&grid).unwrap();
    let mover = Mover {
        id: 1,
        bounding_radius: 7.0,
        crusher: false,
        human: true,
        infantry: false,
        vehicle: true,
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
        wings: false,
        not_path_around: 0,
        layer: LAYER_GROUND,
        minor_radius: 7.0,
    };
    let ally = Mover { id: 2, ..mover };
    let units = Registry(vec![(1, 1, 0), (2, 1, 0)]);
    let path = finder
        .find_path(&mover, &units, [50.0, 150.0, 0.0], [260.0, 150.0, 0.0])
        .unwrap();
    let park = |finder: &mut Pathfinder, at: [f32; 3]| {
        finder.update_goal(&ally, at, LAYER_GROUND);
        finder.update_pos(&ally, at);
    };
    park(&mut finder, [150.0, 150.0, 0.0]);
    let at = [125.0, 150.0, 0.0];
    let patched = finder
        .patch_path(&mover, &units, at, &path, true)
        .expect("a detour back onto the old path");
    assert_eq!(patched.nodes[0].pos, at);
    assert_eq!(patched.last().pos, path.last().pos);
    let clear = |p: [f32; 3]| (p[0] - 150.0).abs() > 10.0 || (p[1] - 150.0).abs() > 10.0;
    assert!(patched.nodes.iter().all(|n| clear(n.pos)), "{patched:?}");
    // Past the ally, the detour rejoins the old nodes and keeps them to the goal.
    let tail: Vec<_> = path.nodes.iter().filter(|n| n.pos[0] > 200.0).collect();
    assert!(!tail.is_empty());
    assert!(
        tail.iter()
            .all(|t| patched.nodes.iter().any(|n| n.pos == t.pos))
    );
    // The search leaves no pathfinder state behind.
    let free = finder.free_cell_infos();
    let again = finder.patch_path(&mover, &units, at, &path, true);
    assert_eq!(again.map(|p| p.nodes), Some(patched.nodes));
    assert_eq!(finder.free_cell_infos(), free);
    park(&mut finder, path.last().pos);
    assert!(finder.patch_path(&mover, &units, at, &path, true).is_none());
}
