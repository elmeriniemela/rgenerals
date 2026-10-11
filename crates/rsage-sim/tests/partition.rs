use rsage_compat::checksum::Crc;
use rsage_sim::partition::{Geometry, Partition, Shape, transform_changed};
use serde::Deserialize;

#[derive(Deserialize)]
struct Case {
    lo: [f32; 2],
    hi: [f32; 2],
    cell_size: f32,
    position: [f32; 3],
    angle: f32,
    geometry: Geometry,
    capacity: i32,
    center: [i32; 2],
    changed: bool,
    cells: Vec<[i32; 2]>,
}
#[derive(Deserialize)]
struct Vectors {
    cases: Vec<Case>,
}
#[test]
fn original_fills_capacity_coordinates_and_transform_thresholds_match() {
    let vectors: Vectors = serde_json::from_str(include_str!(
        "../../../tools/reference/partition_vectors.json"
    ))
    .unwrap();
    for (i, c) in vectors.cases.into_iter().enumerate() {
        let p = Partition::new(c.lo, c.hi, c.cell_size).unwrap();
        assert_eq!(
            p.world_to_cell([c.position[0], c.position[1]]),
            c.center,
            "case {i} coordinates"
        );
        assert_eq!(p.capacity(c.geometry), c.capacity, "case {i} capacity");
        assert_eq!(
            p.coverage(c.position, c.angle, c.geometry),
            c.cells,
            "case {i} coverage"
        );
        assert_eq!(
            transform_changed([0.0; 3], 0.0, c.position, c.angle),
            c.changed,
            "case {i} transform"
        );
    }
}
fn geometry() -> Geometry {
    Geometry {
        shape: Shape::Cylinder,
        small: true,
        major: 0.0,
        minor: 0.0,
    }
}
fn hash(p: &Partition) -> u32 {
    let mut c = Crc::default();
    p.hash_state(&mut c);
    c.value()
}
#[test]
fn lifecycle_preserves_dirty_cell_and_contact_order_without_false_collision_claims() {
    let mut p = Partition::new([0.0; 2], [100.0; 2], 10.0).unwrap();
    for id in [1, 2, 3] {
        p.register(id, [5.0, 5.0, 0.0], 0.0, geometry(), false)
            .unwrap();
    }
    // Duplicate registration is a no-op, including a different transform.
    p.register(2, [80.0; 3], 1.0, geometry(), false).unwrap();
    assert_eq!(p.report().dirty_order, [3, 2, 1]);
    assert!(p.cell_objects([0, 0]).is_empty());
    let update = p.update().clone();
    assert_eq!(update.processed, [3, 2, 1]);
    assert_eq!(update.possible_contacts, [[1, 3], [1, 2], [2, 3]]);
    assert_eq!(p.cell_objects([0, 0]), [1, 2, 3]);
    assert_eq!(
        update.cell_changes.iter().map(|c| c.id).collect::<Vec<_>>(),
        [3, 2, 1]
    );
    let before = hash(&p);
    p.make_dirty(2, false).unwrap();
    assert_ne!(before, hash(&p));
    p.make_dirty(3, false).unwrap();
    p.set_transform(2, [15.0, 5.0, 0.0], 0.0).unwrap();
    assert_eq!(p.report().dirty_order, [3, 2]); // Upgrading does not re-prepend.
    assert_eq!(p.entry(2).unwrap().dirty, 2);
    assert_eq!(p.cell_objects([0, 0]), [1, 2, 3]); // Deferred removal.
    let mut clone = p.clone();
    assert_eq!(p.update(), clone.update());
    assert_eq!(hash(&p), hash(&clone));
    // Collision-only 3 saw old coverage of 2 before 2's deferred update.
    assert_eq!(p.report().last_update.possible_contacts, [[3, 2], [3, 1]]);
    assert_eq!(p.cell_objects([0, 0]), [1, 3]);
    assert_eq!(p.cell_objects([1, 0]), [2]);
    p.make_dirty(2, true).unwrap();
    p.unregister(2);
    p.unregister(2);
    assert!(p.entry(2).is_none());
    assert!(p.cell_objects([1, 0]).is_empty());
    assert!(p.update().processed.is_empty());
    p.set_transform(1, [-50.0; 3], 0.0).unwrap();
    assert_eq!(p.update().cell_changes[0].to, None);
    assert!(p.entry(1).unwrap().cells.is_empty());
    p.set_transform(1, [5.0; 3], 0.0).unwrap();
    assert_eq!(p.update().cell_changes[0].from, None);
}
#[test]
fn tiny_changes_do_not_accumulate_and_immobile_entries_do_not_scan_contacts() {
    let mut p = Partition::new([0.0; 2], [100.0; 2], 10.0).unwrap();
    for id in [1, 2] {
        p.register(id, [9.999, 5.0, 0.0], 0.0, geometry(), true)
            .unwrap();
    }
    assert!(p.update().possible_contacts.is_empty());
    for x in [10.004, 10.009, 10.014] {
        p.set_transform(1, [x, 5.0, 0.0], 0.0).unwrap();
    }
    assert!(p.report().dirty_order.is_empty());
    p.update();
    assert_eq!(p.entry(1).unwrap().center_cell, Some([0, 0]));
    p.set_transform(1, [10.03, 5.0, 0.0], 0.0).unwrap();
    p.update();
    assert_eq!(p.entry(1).unwrap().center_cell, Some([1, 0]));
    // Z alone invalidates coverage, even with unchanged XY cell.
    p.set_transform(1, [10.03, 5.0, 0.1], 0.0).unwrap();
    assert_eq!(p.update().processed, [1]);
    assert!(p.report().last_update.cell_changes.is_empty());
    p.set_transform(1, [10.03, 5.0, 0.1], 0.02).unwrap();
    assert_eq!(p.update().processed, [1]);
}
#[test]
fn host_limits_reject_invalid_data_before_mutating_lifecycle_state() {
    assert!(Partition::new([f32::NAN, 0.0], [1.0; 2], 10.0).is_err());
    assert!(Partition::new([0.0; 2], [100_000.0; 2], 0.0).is_err());
    let mut p = Partition::new([0.0; 2], [100.0; 2], -1.0).unwrap();
    assert_eq!(p.report().config.cell_size, 1.0);
    let mut g = geometry();
    g.major = f32::INFINITY;
    assert!(p.register(1, [0.0; 3], 0.0, g, false).is_err());
    p.register(1, [0.0; 3], 0.0, geometry(), false).unwrap();
    let before = p.report();
    assert!(p.set_transform(1, [f32::NAN; 3], 0.0).is_err());
    assert!(p.make_dirty(2, true).is_err());
    assert_eq!(p.report(), before);
}
