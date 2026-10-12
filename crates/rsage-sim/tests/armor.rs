//! Synthetic checks of the literal Armor.cpp rules; not stock-runtime evidence.
use rsage_sim::{armor::ArmorTable, damage_types::DamageType as D};

#[test]
fn defaults_overwrite_prior_entries_and_overrides_only_change_one_type() {
    let mut a = ArmorTable::default();
    assert!(D::ALL.iter().all(|&d| a.adjust_damage(d, 8.0) == 8.0));
    a.set("SMALL_ARMS", 0.25).unwrap();
    a.set("default", 0.5).unwrap();
    a.set("ARMOR_PIERCING", 2.0).unwrap();
    a.set("COMANCHE_VULCAN", -1.0).unwrap();
    assert_eq!(a.adjust_damage(D::SmallArms, 8.0), 4.0);
    assert_eq!(a.adjust_damage(D::ArmorPiercing, 8.0), 16.0);
    assert_eq!(a.adjust_damage(D::ComancheVulcan, 8.0), 0.0);
    for d in [D::Unresistable, D::SubdualUnresistable] {
        assert_eq!(a.adjust_damage(d, 8.0), 8.0);
        assert_eq!(a.adjust_damage(d, -8.0), -8.0, "bypass precedes clamp");
    }
    assert!(a.set("LASERS", 1.0).is_err());
    assert!(a.set("LASER", f32::NAN).is_err());
    assert!(!ArmorTable(vec![1.0]).validate());
}

#[test]
fn generated_types_roundtrip_and_non_health_body_paths_are_explicit() {
    for (i, d) in D::ALL.into_iter().enumerate() {
        assert_eq!(d as usize, i);
        assert_eq!(D::from_name(D::NAMES[i]), Some(d));
        assert_eq!(
            serde_json::from_str::<D>(&serde_json::to_string(&d).unwrap()).unwrap(),
            d
        );
    }
    for d in [
        D::Healing,
        D::KillPilot,
        D::KillGarrisoned,
        D::Status,
        D::SubdualMissile,
        D::SubdualVehicle,
        D::SubdualBuilding,
        D::SubdualUnresistable,
    ] {
        assert!(!d.supported_health_damage());
    }
}
