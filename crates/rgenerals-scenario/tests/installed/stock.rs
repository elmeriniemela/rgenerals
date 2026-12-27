//! Stock definitions, models and the skirmish setup loaded without running a scenario.
//! Skips without the local game data.
use crate::common::*;

#[test]
fn stock_default_armor_and_humvee_weapon_slots_project_from_the_catalog() {
    use rgenerals_sim::damage_types::DamageType as D;
    let Some(vfs) = vfs() else { return };
    let mut store = rgenerals_scenario::templates::Store::new(vfs).unwrap();
    let ranger = store.load_unit("AmericaInfantryRanger").unwrap().clone();
    assert_eq!(
        ranger.default_weapons().unwrap().lead().damage_type,
        D::SmallArms
    );
    let ranger_armor = ranger.armor(ranger.armor_set(0)).unwrap();
    assert_eq!(ranger_armor.0.len(), D::ALL.len());
    assert_eq!(ranger_armor.0[D::SmallArms as usize], 1.0);
    for (unit, kind, coefficient) in [
        ("AmericaVehicleDozer", D::SmallArms, 0.25),
        ("AmericaVehicleDozer", D::LandMine, 0.0),
        ("AmericaVehicleDozer", D::ArmorPiercing, 1.0),
        ("AmericaPowerPlant", D::SmallArms, 0.5),
        ("AmericaPowerPlant", D::ParticleBeam, 2.0),
        ("AmericaPowerPlant", D::ComancheVulcan, 0.5),
    ] {
        let t = store.load_unit(unit).unwrap();
        let a = t.armor(t.armor_set(0)).unwrap();
        assert_eq!(a.0.len(), D::ALL.len());
        assert_eq!(a.0[kind as usize], coefficient, "{unit} {kind:?}");
    }
    let humvee = store.load_unit("AmericaVehicleHumvee").unwrap();
    let set = humvee
        .default_weapons()
        .expect("stock Humvee default gun must project");
    let gun = set.lead();
    assert_eq!(gun.weapon, "HumveeGun");
    assert_eq!(gun.damage_type, D::ComancheVulcan);
    assert_eq!(
        (gun.damage, gun.range.as_ref().unwrap().attack_range),
        (10.0, 150.0)
    );
    let slots = set.weapon_slots.as_ref().unwrap();
    assert_eq!(
        rgenerals_sim::weapon_set::choose(
            slots,
            rgenerals_sim::weapon_set::ANTI_GROUND,
            rgenerals_sim::weapon_set::Victim {
                armor: Some(ranger_armor),
                ..Default::default()
            },
            [true, true, true],
            rgenerals_sim::weapon_set::FROM_AI,
            &[],
        ),
        Some(0)
    );
    assert_eq!(
        rgenerals_sim::weapon_set::choose(
            slots,
            rgenerals_sim::weapon_set::ANTI_AIRBORNE_VEHICLE,
            rgenerals_sim::weapon_set::Victim {
                armor: Some(ranger_armor),
                ..Default::default()
            },
            [true, true, true],
            rgenerals_sim::weapon_set::FROM_AI,
            &[],
        ),
        Some(1)
    );
    assert!(humvee.modules.iter().any(|m| matches!(
        &m.data,
        rgenerals_sim::objects::ModuleData::AiUpdate {
            turrets,
            ..
        } if turrets.len() == 1
    )));
    let mut catalog = rgenerals_assets::data::Catalog::load(vfs).unwrap();
    // Synthetic actor wrapper around stock HumveeGun and DozerArmor exercises
    // the independent normal definition projection.
    catalog.load_file(b"Object ArmorTest\nBody = ActiveBody body\nMaxHealth = 250\nInitialHealth = 250\nEnd\nWeaponSet\nConditions = None\nWeapon = PRIMARY HumveeGun\nEnd\nArmorSet\nConditions = None\nArmor = DozerArmor\nEnd\nGeometry = CYLINDER\nGeometryMajorRadius = 7\nEnd\n", "synthetic-armor.ini").unwrap();
    let mut store = rgenerals_scenario::templates::Store::from_catalog(catalog).unwrap();
    let t = store.load_unit("ArmorTest").unwrap();
    let d = t.default_weapons().unwrap().lead();
    assert_eq!(d.damage_type, D::ComancheVulcan);
    let armor = t.armor(t.armor_set(0)).unwrap();
    assert_eq!(armor.adjust_damage(d.damage_type, d.damage), 2.5);
}

#[test]
fn every_stock_template_constructs() {
    let Some(vfs) = vfs() else { return };
    let factory = rgenerals_scenario::factory_report(vfs, 0).unwrap();
    assert!(
        factory.failures.is_empty()
            && factory.objects == factory.templates
            && factory.objects > 2000
    );
    // Short-lived effect objects (LifetimeUpdate) are gone after 30 frames.
    let later = rgenerals_scenario::factory_report(vfs, 30).unwrap();
    assert!(later.failures.is_empty() && later.objects <= later.templates && later.objects > 2000);
    assert_eq!(factory.modules["ActiveBody"][1], 0);
    assert_eq!(factory.modules["ObjectSMCHelper"], [factory.objects, 0]);
    assert_eq!(factory.modules["ObjectDefectionHelper"][1], 0);
}

#[test]
fn stock_dock_models_have_the_bones_the_specs_assume() {
    let Some(vfs) = vfs() else { return };
    let bones = |model: &str| {
        rgenerals_assets::w3d::pristine_bones(vfs, &format!("art/w3d/{model}.w3d")).unwrap()
    };
    // The supply center's nine waiting spots and its enter/dock/exit bones.
    let center = bones("absupplyct");
    for name in ["dockstart", "dockaction", "dockend"] {
        assert!(center.iter().any(|(n, _)| n == name), "{name}");
    }
    assert_eq!(
        (1..=9)
            .filter(|i| center
                .iter()
                .any(|(n, _)| *n == format!("dockwaiting{i:02}")))
            .count(),
        9
    );
    // Boneless piles and docks: the host passes no bones for them.
    for model in ["zbsmalpile", "zbsupplydk", "zbsupplydk_b", "zbsupplywh_b"] {
        assert!(
            bones(model).iter().all(|(n, _)| !n.starts_with("dock")),
            "{model}"
        );
    }
}

/// Local integration: the Sneak Attack tunnels' draw opens with a bare
/// ConditionState (the blank flag set, parseConditionState), so they draw their model.
#[test]
fn sneak_attack_tunnels_draw_their_bare_condition_state_model() {
    let Some(vfs) = vfs() else { return };
    let mut store = rgenerals_scenario::templates::Store::new(vfs).unwrap();
    let template = store.load_unit("GLASneakAttackTunnelNetwork").unwrap();
    let draw = template.draw.as_ref().expect("a draw");
    assert!(
        draw.model.eq_ignore_ascii_case("UBSNATK_1"),
        "{}",
        draw.model
    );
}

/// Supported gameplay models, independent of scenario files (D35). Exercise the
/// complete loader, including materials/textures; bone-only reads miss regressions.
#[test]
fn supported_gameplay_models_load_with_supply_piles() {
    let Some(vfs) = vfs() else { return };
    let mut store = rgenerals_scenario::templates::Store::new(vfs).unwrap();
    for unit in [
        "AmericaInfantryRanger",
        "AmericaInfantryMissileDefender",
        "AmericaVehicleDozer",
        "AmericaVehicleChinook",
        "AmericaVehicleHumvee",
        "AmericaVehicleMedic",
        "AmericaTankCrusader",
        "AmericaVehicleTomahawk",
        "AmericaVehicleComanche",
        "AmericaJetRaptor",
        "AmericaCommandCenter",
        "AmericaPowerPlant",
        "AmericaSupplyCenter",
        "AmericaBarracks",
        "AmericaWarFactory",
        "AmericaAirfield",
        "AmericaStrategyCenter",
        "AmericaPatriotBattery",
        "SupplyPileSmall",
    ] {
        let template = store.load_unit(unit).unwrap();
        if unit == "AmericaSupplyCenter" {
            assert!(template.modules.iter().any(|m| matches!(
                &m.data, rgenerals_sim::objects::ModuleData::OneShotSpawn { unit, .. }
                    if unit == "AmericaVehicleChinook"
            )));
        }
        let draw = template
            .draw
            .as_ref()
            .unwrap_or_else(|| panic!("{unit}: no draw"));
        if unit == "SupplyPileSmall" {
            assert_eq!(draw.model.to_ascii_lowercase(), "zbsmalpile");
        }
        rgenerals_assets::w3d::load(
            vfs,
            &format!("art/w3d/{}.w3d", draw.model.to_ascii_lowercase()),
        )
        .unwrap_or_else(|e| panic!("{unit}: {}: {e}", draw.model));
    }
}

#[test]
fn a_skirmish_builds_players_and_teams_from_the_slots_map_and_skirmish_scripts() {
    let Some(vfs) = vfs() else {
        return;
    };
    let store = rgenerals_scenario::templates::Store::new(vfs).unwrap();
    let slot = |player, start, ai| rgenerals_scenario::Seat {
        player,
        name: None,
        template: "FactionAmerica".into(),
        start,
        color: player as usize,
        ai,
        difficulty: Default::default(),
        team: None,
    };
    let lobby = [slot(1, 1, false), slot(2, 2, true)];
    let map = "maps/tournament desert/tournament desert.map";
    let game = rgenerals_scenario::players::skirmish(vfs, map, &store, &lobby, Default::default())
        .unwrap();
    let r = &game.registry;
    let players: Vec<_> = r
        .players
        .iter()
        .map(|p| (p.id, p.name.as_str(), p.kind, p.skirmish))
        .collect();
    use rgenerals_sim::players::Kind::*;
    // Only the civilian map side survives prepareForMP_or_Skirmish; validateSides
    // re-adds the neutral side; the AI slot takes its skirmish side's qualified name.
    assert_eq!(
        players,
        [
            (1000, "", Computer, false),
            (1001, "PlyrCivilian", Computer, false),
            (1, "player0", Human, false),
            (2, "SkirmishAmerica1", Computer, true),
            (1014, "ReplayObserver", Human, false),
        ]
    );
    use rgenerals_scenario::players::ScriptSource::*;
    // The map's skirmish sides have no scripts, so SkirmishScripts.scb supplies them;
    // the human takes the civilian skirmish side's list.
    assert_eq!(
        game.scripts,
        [
            (1001, Map(1)),
            (1, Skirmish("PlyrCivilian".into())),
            (2, Skirmish("SkirmishAmerica".into())),
        ]
    );
    let names: Vec<&str> = r.teams.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(
        names[..5],
        [
            "teamplayer0",
            "teamReplayObserver",
            "team",
            "teamPlyrCivilian",
            "teamSkirmishAmerica1"
        ]
    );
    // teamplayer1 gives way to the 103 SkirmishAmerica teams, qualified with start 1.
    assert!(!names.contains(&"teamplayer1"));
    assert!(names.contains(&"USA E 1ST Wave1"));
    assert_eq!(r.teams.iter().filter(|t| t.owner == 2).count(), 103);
    let prototype = r.team("USA N 1ST Wave Rangers1").unwrap();
    let spec = &game.production[prototype];
    assert_eq!(
        (spec.priority, spec.max_instances, spec.idle_frames),
        (100, 1, 1000)
    );
    assert_eq!(spec.condition, "_USA_1ST_WAVE_N1");
    assert_eq!(spec.on_create, "USA Guard Base1");
    assert_eq!(
        spec.units,
        [rgenerals_sim::teams::Unit {
            name: "AmericaInfantryRanger".into(),
            min: 3,
            max: 3
        }]
    );
    assert!(
        spec.generic_hooks
            .contains(&"USA Attack Sequence Center1".to_string())
    );
}

/// Source-derived (LocomotorTemplate fields): the Humvee's FOUR_WHEELS locomotor
/// keeps its suspension, wheel turn and extension and chassis springs; the
/// Crusader's TREADS locomotor its acceleration pitch.
#[test]
fn stock_vehicle_locomotors_carry_their_suspension() {
    let Some(vfs) = vfs() else {
        return;
    };
    let store = rgenerals_scenario::templates::Store::new(vfs).unwrap();
    let humvee = store.ground_locomotor("AmericaVehicleHumvee").unwrap();
    let wheels = humvee.wheels.as_ref().unwrap();
    assert!(wheels.suspension);
    assert_eq!([wheels.max_extension, wheels.bounce], [-1.0, 0.0]);
    assert!((wheels.turn_angle - 22f32.to_radians()).abs() < 1e-6);
    let s = &humvee.sway;
    assert_eq!(
        [
            s.pitch_stiffness,
            s.roll_stiffness,
            s.pitch_damping,
            s.lateral_accel
        ],
        [0.35, 0.05, 0.96, 0.1]
    );
    let crusader = store.ground_locomotor("AmericaTankCrusader").unwrap();
    assert!(crusader.treads);
    let s = &crusader.sway;
    assert_eq!([s.forward_accel, s.pitch_damping], [0.3, 0.8]);
    assert!((s.accel_pitch_limit - 5f32.to_radians()).abs() < 1e-6);
}

/// Source-derived (LocomotorTemplate fields): the Raptor's WINGS and the Comanche's
/// HOVER locomotors carry their client body sway; unset fields keep the defaults.
#[test]
fn stock_aircraft_locomotors_carry_their_body_sway() {
    let Some(vfs) = vfs() else {
        return;
    };
    let store = rgenerals_scenario::templates::Store::new(vfs).unwrap();
    let sway = |unit| {
        let l = store.ground_locomotor(unit).unwrap();
        assert!(l.air.is_some());
        l.sway
    };
    let raptor = sway("AmericaJetRaptor");
    assert_eq!(
        [
            raptor.pitch_by_z_vel,
            raptor.pitch_stiffness,
            raptor.roll_stiffness,
            raptor.pitch_damping,
            raptor.roll_damping,
            raptor.lateral_vel,
            raptor.uniform_axial_damping,
        ],
        [1.0, 0.5, 0.4, 0.9, 0.8, 0.2, 1.0]
    );
    let comanche = sway("AmericaVehicleComanche");
    assert_eq!(
        [
            comanche.pitch_stiffness,
            comanche.roll_stiffness,
            comanche.forward_vel,
            comanche.lateral_vel,
        ],
        [0.5, 0.1, -0.05, 0.1]
    );
}

/// Source-derived GameLogic::startNewGame for a Generals' Challenge: the map keeps its
/// sides (no AI slot, no prepareForMP_or_Skirmish), the human lobby slot is the local
/// player and takes the placeholder ThePlayer's enemies; each side records its
/// PlayerTemplate's PlayableSide.
#[test]
fn a_challenge_adds_the_local_slot_to_the_map_sides() {
    let Some(vfs) = vfs() else {
        return;
    };
    let store = rgenerals_scenario::templates::Store::new(vfs).unwrap();
    let seat = rgenerals_scenario::Seat {
        player: 1,
        name: None,
        template: "FactionAmericaAirForceGeneral".into(),
        start: 1,
        color: 0,
        ai: false,
        difficulty: Default::default(),
        team: None,
    };
    let map = "maps/gc_tankgeneral/gc_tankgeneral.map";
    let game =
        rgenerals_scenario::players::challenge(vfs, map, &store, &[seat], Default::default())
            .unwrap();
    let r = &game.registry;
    use rgenerals_sim::players::{Kind::*, Relationship::*};
    let players: Vec<_> = r
        .players
        .iter()
        .map(|p| (p.id, p.name.as_str(), p.kind))
        .collect();
    assert_eq!(
        players,
        [
            (1000, "", Computer),
            (1001, "PlyrCivilian", Computer),
            (1002, "ThePlayer", Human),
            (1003, "AIOpponent", Computer),
            (1, "player0", Human),
            (1004, "ReplayObserver", Human),
        ]
    );
    assert!(r.challenge);
    assert_eq!(r.local, Some(1));
    assert_eq!(r.relationship(1, 1003), Some(Enemies));
    assert_eq!(r.relationship(1003, 1), Some(Enemies));
    assert_eq!(r.relationship(1, 1001), Some(Neutral));
    // PlayerTemplate PlayableSide: civilians and the neutral player are not, so
    // Object::defect raises no infiltration event for them.
    let playable: Vec<_> = r.players.iter().map(|p| (p.id, p.playable)).collect();
    assert_eq!(
        playable,
        [
            (1000, false),
            (1001, false),
            (1002, true),
            (1003, true),
            (1, true),
            (1004, false)
        ]
    );
}

/// Source-derived Player::initFromDict: a mission map's players take their side's
/// playerColor when it has one, else their PlayerTemplate's PreferredColor (USA blue,
/// GLA green, civilians white); the neutral player is white.
#[test]
fn mission_players_take_their_side_or_template_colors() {
    let Some(vfs) = vfs() else {
        return;
    };
    let store = rgenerals_scenario::templates::Store::new(vfs).unwrap();
    let map = "maps/md_usa01/md_usa01.map";
    let game =
        rgenerals_scenario::players::skirmish(vfs, map, &store, &[], Default::default()).unwrap();
    let color = |name: &str| {
        let id = game
            .registry
            .players
            .iter()
            .find(|p| p.name == name)
            .unwrap()
            .id;
        game.colors.iter().find(|c| c.0 == id).unwrap().1
    };
    assert_eq!(color(""), [255, 255, 255]);
    assert_eq!(color("PlyrCivilian"), [255, 255, 255]);
    assert_eq!(color("The_Player"), [0, 0, 255]);
    assert_eq!(color("GLA_Forces"), [0, 255, 0]);
    assert_eq!(color("PlyrChina"), [255, 0, 0]);
    // The side's playerColor 0x008000.
    assert_eq!(color("Shipped"), [0, 128, 0]);
}

/// Source-derived GameLogic::startNewGame: a lobby slot's player takes its
/// MultiplayerColor as playerColor and the color's RGBNightColor as
/// playerNightColor, which models wear on night maps.
#[test]
fn a_lobby_slot_takes_its_colors_night_color() {
    let Some(vfs) = vfs() else {
        return;
    };
    let prepared = rgenerals_scenario::load_value(
        vfs,
        serde_json::json!({
            "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
            "seed": 1, "tick_limit": 1,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "map_objects": true,
            "skirmish": {"money": 10000, "players": [
                {"player": 1, "template": "FactionAmerica", "start": 1, "color": 6},
                {"player": 2, "template": "FactionChina", "start": 2, "color": 1, "ai": true},
            ]},
            "objects": [], "messages": [],
        }),
    )
    .unwrap();
    let bar = &prepared.control_bar;
    assert_eq!(bar.house_colors[&1], [150, 0, 200]);
    assert_eq!(bar.night_house_colors[&1], [223, 0, 156]);
    assert_eq!(bar.night_house_colors[&2], [255, 0, 0]);
}
