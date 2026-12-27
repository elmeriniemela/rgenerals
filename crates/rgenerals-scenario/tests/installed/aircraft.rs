//! Stock aircraft, anti-air and airborne special powers.
//! Skips without the local game data.
use crate::common::{play, play_fx};
use serde_json::json;

fn spectre_promotion() -> serde_json::Value {
    json!({
        "name": "Promote", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "set_rank_level", "player": "<This Player>", "level": 8}],
        "false_actions": [],
    })
}

#[test]
fn spectre_gunship_deploy_retarget_and_depart() {
    let promote = spectre_promotion();
    let expect = vec![
        json!({"tick": 13, "object": 908, "see": "The power creates its gunship", "unit": "AmericaJetSpectreGunship"}),
        json!({"tick": 13, "object": 910, "see": "A separate cannon is attached to the ship", "unit": "SpectreGunshipGattlingCannon", "inside": 908}),
        json!({"tick": 1800, "object": 908, "see": "The gunship left the map after its orbit expired", "removed": true}),
        json!({"tick": 1800, "object": 910, "see": "Departure cleaned up the cannon", "removed": true}),
        json!({"tick": 350, "object": 910, "see": "The attached cannon fired through the shared attack path", "min_shots": 1}),
        json!({"tick": 13, "object": 913, "see": "A second deployment during recharge was rejected", "removed": true}),
        json!({"tick": 350, "object": 902, "see": "The gunship destroyed the first power plant", "removed": true}),
        json!({"tick": 350, "object": 903, "see": "A human gunship does not acquire across the whole attack area", "health": 800}),
        json!({"tick": 800, "object": 903, "see": "Retargeting directs the cannons onto the second power plant", "removed": true}),
    ];
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaCommandCenter", [1250.0, 700.0, 40.0]],
            [902, 2, "AmericaPowerPlant", [1600.0, 1000.0, 40.0]],
            [903, 2, "AmericaPowerPlant", [1740.0, 1000.0, 40.0]],
        ],
        "initial_health": [[902, 50]],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [promote], "groups": []}],
        "messages": [
            [1, 1, {"type": "do_special_power_at_location", "power": "SuperweaponSpectreGunship", "position": [1600.0, 1000.0, 40.0], "angle": 0.0, "source": 900}],
            [5, 1, {"type": "purchase_science", "science": "SCIENCE_SpectreGunshipSolo"}],
            [11, 1, {"type": "do_special_power_at_location", "power": "SuperweaponSpectreGunship", "position": [1600.0, 1000.0, 40.0], "angle": 0.0, "source": 900}],
            [12, 1, {"type": "do_special_power_at_location", "power": "SuperweaponSpectreGunship", "position": [1740.0, 1000.0, 40.0], "angle": 0.0, "source": 900}],
            [360, 1, {"type": "do_special_power_override_destination", "power": "SuperweaponSpectreGunship", "position": [2100.0, 1000.0, 40.0], "source": null}],
        ],
        "allowed_boundaries": [],
        "expect": expect,
    }));
}

/// Gattling tanks intercept the incoming ship; HelixContain kills its separate cannon
/// before the aircraft's existing JetSlowDeathBehavior completes the crash.
#[test]
fn spectre_gunship_shot_down_cleans_up_its_cannon() {
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [881, 2, "ChinaTankGattling", [1500.0, 1150.0, 40.0]],
            [882, 2, "ChinaTankGattling", [1700.0, 1150.0, 40.0]],
            [883, 2, "ChinaTankGattling", [1600.0, 1150.0, 40.0]],
            [884, 2, "ChinaTankGattling", [1550.0, 1000.0, 40.0]],
            [885, 2, "ChinaTankGattling", [1650.0, 1000.0, 40.0]],
            [886, 2, "ChinaTankGattling", [1600.0, 900.0, 40.0]],
            [900, 1, "AmericaCommandCenter", [1250.0, 700.0, 40.0]],
            [901, 2, "ChinaTankGattling", [1520.0, 1100.0, 40.0]],
            [902, 2, "AmericaPowerPlant", [1700.0, 1600.0, 40.0]],
            [903, 2, "ChinaTankGattling", [1680.0, 1100.0, 40.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [spectre_promotion()], "groups": []}],
        "messages": [
            [5, 1, {"type": "purchase_science", "science": "SCIENCE_SpectreGunshipSolo"}],
            [11, 1, {"type": "do_special_power_at_location", "power": "SuperweaponSpectreGunship", "position": [1600.0, 1000.0, 40.0], "angle": 0.0, "source": 900}],
            [200, 2, {"type": "create_selected_group", "new_group": true, "objects": [881, 882, 883, 884, 885, 886, 901, 903]}],
            [201, 2, {"type": "do_attack_object", "target": 908}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 13, "object": 908, "see": "The ship is alive before reaching the defenses", "unit": "AmericaJetSpectreGunship", "health": 600},
            {"tick": 13, "object": 910, "see": "Its cannon was created", "unit": "SpectreGunshipGattlingCannon", "inside": 908},
            {"tick": 900, "object": 901, "see": "The first Gattling tank fired at the aircraft", "min_shots": 1},
            {"tick": 900, "object": 903, "see": "The second Gattling tank fired too", "min_shots": 1},
            {"tick": 900, "object": 908, "see": "The intercepted aircraft finished its crash", "removed": true},
            {"tick": 600, "object": 910, "see": "Its attached cannon was destroyed with it", "removed": true},
        ],
    }));
}

/// The AI's gunship can search the whole attack area when its small reticle is
/// empty. The human case above leaves this same off-center target alone.
#[test]
fn spectre_gunship_ai_acquires_across_the_attack_area() {
    let mut promote = spectre_promotion();
    promote["actions"].as_array_mut().unwrap().extend([
        json!({"type": "base_construction", "player": "<This Player>", "enabled": false}),
        json!({"type": "unit_construction", "player": "<This Player>", "enabled": false}),
    ]);
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1, "ai": true},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaCommandCenter", [1250.0, 700.0, 40.0]],
            [902, 1, "AmericaPowerPlant", [1250.0, 850.0, 40.0]],
            [903, 2, "AmericaPowerPlant", [1740.0, 1000.0, 40.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [promote], "groups": []}],
        "messages": [
            [1, 1, {"type": "purchase_science", "science": "SCIENCE_SpectreGunshipSolo"}],
            [11, 1, {"type": "do_special_power_at_location", "power": "SuperweaponSpectreGunship", "position": [1600.0, 1000.0, 40.0], "angle": 0.0, "source": 908}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 13, "object": 903, "see": "The off-center enemy is intact when the power is called", "health": 800},
            {"tick": 800, "object": 903, "see": "The AI found and destroyed the off-center enemy without a retarget order", "removed": true},
        ],
    }));
}

/// A USA Comanche lifts off and at tick 120 is ordered to attack an enemy Crusader.
#[test]
fn comanche_attack() {
    play(json!({
        "objects": [
            [1, "AmericaVehicleComanche", [350.0, 500.0, 40.0]],
            [2, "AmericaTankCrusader", [750.0, 500.0, 40.0]],
            [2, "AmericaInfantryRanger", [760.0, 650.0, 40.0]],
            [2, "AmericaInfantryRanger", [770.0, 660.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "do_move_to", "position": [400.0, 500.0, 0.0]}],
            [120, 1, {"type": "do_attack_object", "target": 2}],
            [800, 1, {"type": "do_attack_object", "target": 3}],
        ],
        "expect": [
            {"tick": 150, "object": 1, "see": "The Comanche attacks the Crusader", "state": "AI_ATTACK_OBJECT"},
            {"tick": 600, "object": 1, "see": "While its missiles reload (15 s) the cannon keeps firing at the tank", "slot": 0, "min_shots": 50},
            {"tick": 650, "object": 2, "see": "Missiles and cannon fire wore the Crusader down", "damaged": true},
            {"tick": 1600, "object": 2, "see": "The Comanche went back to the Crusader by itself and destroyed it", "removed": true},
            {"tick": 1600, "object": 3, "see": "The cannon killed the ordered Ranger", "removed": true},
            {"tick": 1600, "object": 4, "see": "The last Ranger is dead", "removed": true},
            {"tick": 1600, "object": 1, "see": "The Comanche hovers idle as a veteran", "state": "AI_IDLE", "level": 1, "altitude": 100},
        ],
    }));
}

/// Local integration: player attack orders may interrupt a burst or a move without
/// stranding the Comanche's preferred infantry cannon in its FIRE state.
#[test]
fn comanche_repeated_attack_and_move() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, "AmericaVehicleComanche", [600.0, 1000.0, 40.0]],
            [2, "AmericaInfantryRanger", [850.0, 1000.0, 40.0]],
            [2, "AmericaInfantryRanger", [650.0, 800.0, 40.0]],
            [2, "AmericaTankCrusader", [450.0, 650.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [90, 1, {"type": "do_attack_object", "target": 2}],
            [100, 1, {"type": "do_attack_object", "target": 2}],
            [110, 1, {"type": "do_attack_object", "target": 2}],
            [120, 1, {"type": "do_attack_object", "target": 2}],
            [130, 1, {"type": "do_attack_object", "target": 2}],
            [300, 1, {"type": "do_move_to", "position": [650.0, 1100.0, 0.0]}],
            [400, 1, {"type": "do_attack_object", "target": 3}],
            [410, 1, {"type": "do_attack_object", "target": 3}],
            [420, 1, {"type": "do_attack_object", "target": 3}],
            [700, 1, {"type": "do_attack_object", "target": 4}],
            [720, 1, {"type": "do_move_to", "position": [650.0, 1000.0, 0.0]}],
            [740, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 300, "object": 2, "see": "Repeated attack orders still let the cannon kill infantry", "health": 0},
            {"tick": 700, "object": 3, "see": "The cannon fires again after a move and another attack", "removed": true},
            {"tick": 2000, "object": 4, "see": "Missiles resume after an interrupted attack and reload", "removed": true},
        ],
    }));
}

/// An enemy Comanche lifts off and at tick 120 attacks a power plant guarded by a powered
/// Patriot battery.
#[test]
fn patriot_comanche() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [1, "AmericaPatriotBattery", [650.0, 450.0, 40.0]],
            [2, "AmericaVehicleComanche", [1000.0, 450.0, 40.0]],
        ],
        "messages": [
            [0, 2, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [5, 2, {"type": "do_move_to", "position": [1000.0, 460.0, 0.0]}],
            [120, 2, {"type": "do_attack_object", "target": 1}],
        ],
        "expect": [
            {"tick": 300, "object": 3, "see": "The Comanche attacks the power plant from the air", "state": "AI_ATTACK_OBJECT", "altitude": 100},
            {"tick": 600, "object": 3, "see": "Shot down, it spiralled down, crashed and is gone", "removed": true},
            {"tick": 600, "object": 41, "see": "A rubble hull lies at the crash site", "near": [607, 700]},
        ],
    }));
}

/// An Airfield queues two Raptors at ticks 5 and 6; each queue entry reserves a parking
/// space (and its door) at queue time.
#[test]
fn raptor_takeoff() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
            [6, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 2}],
            [780, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [781, 1, {"type": "do_move_to", "position": [1100.0, 600.0, 0.0]}],
        ],
        "expect": [
            {"tick": 10, "object": 1, "see": "Two Raptors are queued ($1400 each)", "money": 2200, "queued": 2},
            {"tick": 700, "object": 3, "see": "The first Raptor rests in parking space 1, drawn on the tarmac 5 above the ground", "state": "AI_IDLE", "near": [429, 524], "within": 2, "altitude": 0, "drawn_altitude": 5},
            {"tick": 1050, "object": 3, "see": "Airborne, it circles its destination", "state": "AI_IDLE", "near": [1100, 600], "within": 40},
            {"tick": 1120, "object": 3, "see": "It keeps flying its 100-unit circle instead of hanging in the air", "state": "AI_IDLE", "near": [1138, 512], "within": 10},
            {"tick": 1195, "object": 3, "see": "Half a lap later it is on the far side", "state": "AI_IDLE", "near": [1008, 600], "within": 10},

            {"tick": 1400, "object": 4, "see": "The second Raptor rests in parking space 2", "state": "AI_IDLE", "near": [460, 524], "within": 2},
        ],
    }));
}

/// Selling an Airfield refunds its queue and immediately kills parked aircraft,
/// while a Raptor already circling in the air survives the start of the sale.
#[test]
fn selling_airfield_clears_parking_and_refunds_queue() {
    play(json!({
        "money": [[1, 6400]],
        "allowed_boundaries": [],
        "objects": [
            [1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
            [6, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 2}],
            [1400, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [1401, 1, {"type": "do_move_to", "position": [1100.0, 600.0, 0.0]}],
            [1599, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1600, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 3}],
            [1601, 1, {"type": "sell"}],
            [1602, 1, {"type": "sell"}],
        ],
        "expect": [
            {"tick": 1400, "object": 4, "see": "The second Raptor is parked", "state": "AI_IDLE"},
            {"tick": 1601, "object": 1, "see": "Another Raptor is paid for and queued", "queued": 1, "money": 2200},
            {"tick": 1603, "object": 1, "see": "Selling refunds the queue once", "queued": 0, "money": 3600},
            {"tick": 1603, "object": 4, "see": "The parked Raptor dies at the start of selling", "removed": true},
            {"tick": 1603, "object": 3, "see": "The airborne Raptor survives", "dead": false, "health": 160},
            {"tick": 1800, "object": 1, "see": "The sold Airfield is removed", "removed": true},
            {"tick": 1800, "object": 2, "see": "Half the Airfield cost is refunded", "money": 4100},
        ],
    }));
}

/// A Raptor sortie: it takes off, fires its missiles at the enemy power plant, flies back
/// when empty, lands, taxis to its space and reloads. Its four ammo pips empty and refill.
#[test]
fn raptor_sortie() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [2, "AmericaPowerPlant", [1100.0, 600.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
            [6, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 2}],
            [780, 1, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [781, 1, {"type": "do_attack_object", "target": 3}],
        ],
        "expect": [
            {"tick": 780, "object": 4, "see": "Parked with four full missile pips", "ammo_pips": [4, 4]},
            {"tick": 1100, "object": 3, "see": "The missiles hit the power plant", "health": 400},
            {"tick": 1100, "object": 4, "see": "Every pip is empty after the attack", "ammo_pips": [4, 0]},
            {"tick": 1900, "object": 4, "see": "Rearmed and parked in its space, ready for another order", "state": "AI_IDLE", "near": [429, 523], "within": 10, "ammo_pips": [4, 4]},
        ],
    }));
}

/// A Raptor that kills its victim with missiles to spare heads home at once instead of
/// circling for its ReturnToBaseIdleTime (JetAIUpdate::notifyVictimIsDead).
#[test]
fn raptor_heads_home_once_its_victim_dies() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [2, "GLAInfantryRebel", [1100.0, 600.0, 10.0]],
            [1, "AmericaVehicleHumvee", [1000.0, 900.0, 10.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
            [780, 1, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [781, 1, {"type": "do_attack_object", "target": 3}],
            [782, 1, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [783, 1, {"type": "do_move_to", "position": [1050.0, 680.0, 10.0]}],
        ],
        "expect": [
            {"tick": 1000, "object": 3, "see": "The Humvee kills the rebel first", "health": 0},
            {"tick": 1000, "object": 5, "see": "Its missiles unfired, the Raptor heads home at once", "state": "RETURNING_FOR_LANDING", "shots": 0},
        ],
    }));
}

/// A Raptor ordered to guard takes off, fires its four missiles at the tanks near the
/// guard point, flies home to reload when its clip is empty and then takes off again
/// to resume the guard.
#[test]
fn raptor_guard_reloads_and_returns() {
    play(json!({
        "money": [[1, 3000]],
        "objects": [
            [1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [2, "AmericaTankCrusader", [1100.0, 600.0, 40.0]],
            [2, "AmericaTankCrusader", [1140.0, 640.0, 40.0]],
            [2, "AmericaTankCrusader", [1140.0, 560.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
            [780, 1, {"type": "create_selected_group", "new_group": true, "objects": [6]}],
            [781, 1, {"type": "do_guard_position", "position": [1100.0, 600.0, 40.0], "mode": 0}],
        ],
        "expect": [
            {"tick": 780, "object": 6, "see": "Parked with four full missile pips", "ammo_pips": [4, 4]},
            {"tick": 1300, "object": 6, "see": "Every pip is empty after the attack", "ammo_pips": [4, 0]},
            {"tick": 1740, "object": 6, "see": "It flew home and reloaded", "ammo_pips": [4, 4]},
            {"tick": 1920, "object": 6, "see": "It took off again to resume the guard", "state": "AI_GUARD"},
            {"tick": 2000, "object": 6, "see": "The rearmed jet fired a second volley", "shots": 8},
        ],
    }));
}

/// TEAM_HUNT on a built Raptor: it takes off, hunts the enemy tanks, flies home to reload
/// when its clip is empty and then takes off again to keep hunting.
#[test]
fn script_raptor_hunt_reloads_and_returns() {
    let script = json!({
        "name": "Raptor Hunt", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "built_by_player", "types": "AmericaJetRaptor",
            "player": "<This Player>"}]],
        "actions": [{"type": "team_hunt", "team": "teamplayer0"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [901, 1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [902, 2, "AmericaTankCrusader", [1000.0, 1300.0, 0.0]],
            [903, 2, "AmericaTankCrusader", [1040.0, 1340.0, 0.0]],
            [904, 2, "AmericaTankCrusader", [1040.0, 1260.0, 0.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [900]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "expect": [
            {"tick": 1300, "object": 909, "see": "Every pip is empty after the attack", "ammo_pips": [4, 0]},
            {"tick": 1600, "object": 909, "see": "It flew home and is reloading", "state": "RELOAD_AMMO", "near": [429, 523], "within": 10},
            {"tick": 1900, "object": 909, "see": "It took off again to keep hunting", "state": "AI_HUNT"},
            {"tick": 2080, "object": 909, "see": "The rearmed jet fired a second volley", "shots": 8},
        ],
    }));
}

/// TEAM_GUARD_AREA on a built Raptor: it guards the enemy's inner perimeter, empties its
/// clip into the tanks there, reloads at home and returns to guard the area again.
#[test]
fn script_raptor_area_guard_reloads_and_returns() {
    let script = json!({
        "name": "Raptor Guard", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "built_by_player", "types": "AmericaJetRaptor",
            "player": "<This Player>"}]],
        "actions": [{"type": "team_guard_area", "team": "teamplayer0", "area": "InnerPerimeter2"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [901, 1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [902, 2, "AmericaTankCrusader", [960.0, 1950.0, 0.0]],
            [903, 2, "AmericaTankCrusader", [1060.0, 1950.0, 0.0]],
            [904, 2, "AmericaTankCrusader", [1010.0, 1900.0, 0.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [900]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "expect": [
            {"tick": 1300, "object": 909, "see": "Every pip is empty after the attack", "ammo_pips": [4, 0]},
            {"tick": 1900, "object": 909, "see": "It flew home and is reloading", "state": "RELOAD_AMMO", "near": [429, 523], "within": 10},
            {"tick": 2300, "object": 909, "see": "It took off again to guard the area", "state": "AI_GUARD"},
            {"tick": 2800, "object": 909, "see": "The rearmed jet fired a second volley", "shots": 8},
        ],
    }));
}

/// TEAM_ATTACK_AREA on a parked Raptor goes through JetAIUpdate::aiDoCommand: the jet
/// stores the order, takes off and attacks the enemy's inner perimeter from the air
/// rather than taxiing there on its taxi locomotor.
#[test]
fn script_area_attack_launches_a_parked_raptor() {
    let script = json!({
        "name": "Raptor Attack Area", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "built_by_player", "types": "AmericaJetRaptor",
            "player": "<This Player>"}]],
        "actions": [{"type": "team_attack_area", "team": "teamplayer0", "area": "InnerPerimeter2"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [901, 1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [902, 2, "AmericaTankCrusader", [960.0, 1950.0, 0.0]],
            [903, 2, "AmericaTankCrusader", [1060.0, 1950.0, 0.0]],
            [904, 2, "AmericaTankCrusader", [1010.0, 1900.0, 0.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [900]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "expect": [
            {"tick": 700, "object": 909, "see": "The parked Raptor taxis to the runway", "state": "TAXI_TO_TAKEOFF"},
            {"tick": 805, "object": 909, "see": "and takes off", "state": "TAKING_OFF"},
            {"tick": 1000, "object": 909, "see": "then attacks the area from the air", "state": "AI_ATTACK_AREA", "min_altitude": 50.0},
            {"tick": 1176, "object": 909, "see": "emptying its clip", "shots": 4},
            {"tick": 1177, "object": 909, "see": "before flying home", "state": "RETURNING_FOR_LANDING"},
        ],
    }));
}

/// A ground attack queued while parked survives takeoff; the Raptor empties its
/// clip into the location, then returns and reloads as after an object attack.
#[test]
fn raptor_force_fire_sortie() {
    play(json!({
        "money": [[1, 3000]],
        "objects": [
            [1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
            [780, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [781, 1, {"type": "do_force_attack_ground", "position": [1100.0, 600.0, 40.0]}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 1200, "object": 3, "see": "The jet fired all four missiles at the ground location", "shots": 4},
            {"tick": 2000, "object": 3, "see": "It returned and reloaded after the ground attack", "state": "AI_IDLE", "near": [429, 523], "within": 10},
        ],
    }));
}

/// The Supply Drop Zone calls a cargo plane every two minutes; six crates parachute toward
/// it (ParachuteDirectly, ultra-accurate) from the plane's bomb bay bone and pay out on
/// landing.
#[test]
fn supply_drop_zone() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, "AmericaSupplyDropZone", [1000.0, 1000.0, 40.0]],
            [1, "AmericaPowerPlant", [1000.0, 1200.0, 40.0]],
        ],
        "expect": [
            {"tick": 3599, "object": 1, "see": "The first timer has not run out yet", "money": 5000},
            {"tick": 4600, "object": 1, "see": "Six crates landed on the zone and paid $250 each", "money": 6500},
        ],
    }));
}

/// An underpowered Particle Cannon's countdown waits: Object::setDisabled pauses every
/// special power (pauseAllSpecialPowers) until the plant's control rods power it at frame
/// 902, so the cannon is ready 900 frames after a powered one would be.
#[test]
fn particle_cannon_countdown_waits_while_underpowered() {
    let fire = "Command_FireParticleUplinkCannon";
    play(json!({
        "money": [[1, 500], [2, 0]],
        "objects": [
            [1, 1, "AmericaParticleCannonUplink", [800.0, 1000.0, 40.0]],
            [2, 1, "AmericaPowerPlant", [800.0, 1300.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaAdvancedControlRods"}],
        ],
        "expect": [
            {"tick": 901, "object": 1, "see": "One plant cannot power the cannon", "button": [fire, "Restricted"]},
            {"tick": 902, "object": 1, "see": "The control rods power it; its countdown resumes", "button": [fire, "NotReady"]},
            {"tick": 7300, "object": 1, "see": "A cannon powered from the start would be ready by now", "button": [fire, "NotReady"]},
            {"tick": 8100, "object": 1, "see": "The paused frames are added to the countdown", "button": [fire, "NotReady"]},
            {"tick": 8101, "object": 1, "see": "The cannon is ready", "button": [fire, "Ready"]},
        ],
    }));
}

/// The Particle Cannon fires across an enemy War Factory: a slow beam burns through it.
#[test]
fn particle_cannon() {
    if crate::common::vfs().is_none() {
        return;
    }
    let sounds = crate::common::play_sounds(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaParticleCannonUplink", [800.0, 1000.0, 40.0]],
            [2, 1, "AmericaPowerPlant", [800.0, 1300.0, 40.0]],
            [3, 1, "AmericaPowerPlant", [800.0, 700.0, 40.0]],
            [4, 2, "AmericaWarFactory", [1400.0, 1000.0, 40.0]],
        ],
        "messages": [
            [7300, 1, {"type": "do_special_power_at_location", "power": "SuperweaponParticleUplinkCannon", "position": [1400.0, 1000.0, 40.0], "angle": 0.0, "source": 1}],
        ],
        "expect": [
            {"tick": 7300, "object": 4, "see": "The War Factory stands untouched as the cannon is ordered to fire", "health": 2000.0},
            {"tick": 7500, "object": 4, "see": "The beam has burned through the War Factory", "removed": true},
            {"tick": 7900, "object": 4, "see": "The factory stays destroyed after the beam and firing loops finish", "removed": true},
        ],
    }));
    assert_eq!(
        sounds
            .into_iter()
            .filter(|(_, object, _, _)| *object == 1)
            .collect::<Vec<_>>(),
        vec![
            (6850, 1, "PoweringUpSoundLoop".into(), Some(true)),
            (7000, 1, "UnpackToIdleSoundLoop".into(), Some(true)),
            (7201, 1, "PoweringUpSoundLoop".into(), Some(false)),
            (7301, 1, "UnpackToIdleSoundLoop".into(), Some(false)),
            (7301, 1, "FiringToPackSoundLoop".into(), Some(true)),
            (7376, 1, "GroundAnnihilationSoundLoop".into(), Some(true)),
            (7677, 1, "GroundAnnihilationSoundLoop".into(), Some(false)),
            (7736, 1, "FiringToPackSoundLoop".into(), Some(false)),
        ]
    );
}

/// Source-derived: the uplink's StructureArmorTough takes 25% of PARTICLE_BEAM, and the
/// beam's trail remnants fire every DelayBetweenShots (250 ms), so one complete strike
/// burns an enemy uplink down to under a fifth of its health without destroying it.
#[test]
fn particle_cannon_burns_down_an_enemy_uplink_over_time() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, "AmericaParticleCannonUplink", [800.0, 1000.0, 40.0]],
            [1, "AmericaPowerPlant", [800.0, 1300.0, 40.0]],
            [1, "AmericaPowerPlant", [800.0, 700.0, 40.0]],
            [2, "AmericaParticleCannonUplink", [1400.0, 1000.0, 40.0]],
        ],
        "messages": [
            [7300, 1, {"type": "do_special_power_at_location", "power": "SuperweaponParticleUplinkCannon", "position": [1400.0, 1000.0, 40.0], "angle": 0.0, "source": 1}],
            [7301, 1, {"type": "do_special_power_override_destination", "power": "SuperweaponParticleUplinkCannon", "position": [1400.0, 1000.0, 40.0], "source": 1}],
        ],
        "expect": [
            {"tick": 7300, "object": 4, "see": "The enemy uplink starts at full health", "health": 4000},
            {"tick": 7400, "object": 4, "see": "The beam burns the uplink over multiple pulses", "dead": false},
            {"tick": 7800, "object": 4, "see": "One full stock strike leaves it badly damaged but standing", "dead": false, "max_health": 800},
        ],
    }));
}

/// A player fires the Particle Cannon at empty ground and drives the beam
/// (setSpecialPowerOverridableDestination): a double click drives it at
/// ManualFastDrivingSpeed onto an enemy War Factory, which it burns down.
#[test]
fn particle_cannon_beam_is_driven_onto_a_factory() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaParticleCannonUplink", [800.0, 1000.0, 40.0]],
            [2, 1, "AmericaPowerPlant", [800.0, 1300.0, 40.0]],
            [3, 1, "AmericaPowerPlant", [800.0, 700.0, 40.0]],
            [4, 2, "AmericaWarFactory", [1400.0, 1000.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [7300, 1, {"type": "do_special_power_at_location", "power": "SuperweaponParticleUplinkCannon", "position": [1150.0, 1000.0, 40.0], "angle": 0.0, "source": 1}],
            [7310, 1, {"type": "do_special_power_override_destination", "power": "SuperweaponParticleUplinkCannon", "position": [1400.0, 1000.0, 40.0], "source": null}],
            [7320, 1, {"type": "do_special_power_override_destination", "power": "SuperweaponParticleUplinkCannon", "position": [1400.0, 1000.0, 40.0], "source": null}],
        ],
        "expect": [
            {"tick": 7420, "object": 4, "see": "The beam is still driving toward the War Factory", "health": 2000.0},
            {"tick": 7700, "object": 4, "see": "Driven onto it, the beam burned the War Factory down", "removed": true},
        ],
    }));
}

/// A Helix researches its napalm bomb, flies over an enemy power plant and drops a bomb
/// every ten seconds while it hovers there.
#[test]
fn helix_napalm_bomb() {
    play(json!({
        "money": [[1, 2000], [2, 0]],
        "objects": [
            [1, 1, "ChinaVehicleHelix", [1150, 900, 40.0]],
            [2, 2, "AmericaPowerPlant", [1000, 1300, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_HelixNapalmBomb"}],
            [1200, 1, {"type": "do_special_power_at_location", "power": "SpecialAbilityHelixNapalmBomb", "position": [1000.0, 1300.0, 40.0], "angle": 0.0, "source": null}],
        ],
        "expect": [
            {"tick": 1300, "object": 1, "see": "Upgraded, the Helix flies toward the plant", "state": "AI_MOVE_TO"},
            {"tick": 1500, "object": 2, "see": "The first napalm bomb hit the plant", "health": 725.0},
            {"tick": 1500, "object": 1, "see": "The Helix hovers over the plant", "near": [1000.0, 1317.0]},
            {"tick": 1745, "object": 2, "see": "Ten seconds later a second bomb hit", "max_health": 724},
        ],
    }));
}

/// The veteran Comanche of `comanche_attack` flies over an enemy Patriot battery and is
/// shot down: when its blades fly off, its veteran pilot parachutes down and lands.
/// OCL setInitialHealth uses the pilot's base InitialHealth after its create modules.
#[test]
fn veteran_comanche_pilot_parachutes_down() {
    if crate::common::vfs().is_none() {
        return;
    }
    let sounds = crate::common::play_sounds(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, "AmericaVehicleComanche", [350.0, 500.0, 40.0]],
            [2, "AmericaTankCrusader", [750.0, 500.0, 40.0]],
            [2, "AmericaInfantryRanger", [760.0, 650.0, 40.0]],
            [2, "AmericaInfantryRanger", [770.0, 660.0, 40.0]],
            [2, "AmericaPowerPlant", [1150.0, 750.0, 41.25]],
            [2, "AmericaPatriotBattery", [1250.0, 450.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "do_move_to", "position": [400.0, 500.0, 0.0]}],
            [120, 1, {"type": "do_attack_object", "target": 2}],
            [800, 1, {"type": "do_attack_object", "target": 3}],
            [1600, 1, {"type": "do_move_to", "position": [1150.0, 450.0, 0.0]}],
        ],
        "expect": [
            {"tick": 1600, "object": 1, "see": "The Comanche is a veteran", "level": 1},
            {"tick": 2000, "object": 49, "see": "Its veteran pilot is thrown up under a parachute", "unit": "AmericaInfantryPilot", "level": 1, "inside": 48, "min_altitude": 50, "near": [1185, 498]},
            {"tick": 2060, "object": 48, "see": "The open parachute steers to a clear spot", "unit": "AmericaParachute", "state": "AI_MOVE_TO", "min_altitude": 20},
            {"tick": 2220, "object": 48, "see": "and sinks at its SpeedLimitZ", "state": "AI_IDLE", "max_altitude": 20},
            {"tick": 2229, "object": 48, "see": "On landing the parachute dies", "health": 0},
            {"tick": 2229, "object": 49, "see": "The pilot stands on the ground", "state": "AI_IDLE", "near": [1175, 495], "health": 100},
        ],
    }));
    assert_eq!(
        sounds,
        vec![
            (1924, 1, "SoundDeathLoop".into(), Some(true)),
            (1992, 49, "ParachuteOpenSound".into(), None),
            (2076, 1, "SoundDeathLoop".into(), Some(false)),
        ]
    );
}

/// A Raptor (id 5) flies over an enemy Patriot battery and is shot down: it falls on
/// its heading without turning (lift below gravity), slides on after hitting the ground
/// and blows up 6 frames (DelayFinalBlowUpFromHitGround) later.
#[test]
fn raptor_shot_down() {
    if crate::common::vfs().is_none() {
        return;
    }
    let sounds = crate::common::play_sounds(json!({
        "money": [[1, 5000], [2, 0]],
        "objects": [
            [1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [2, "AmericaPowerPlant", [1150.0, 750.0, 41.25]],
            [2, "AmericaPatriotBattery", [1250.0, 450.0, 40.0]],
        ],
        "initial_health": [[1, 2]],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
            [780, 1, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [781, 1, {"type": "do_move_to", "position": [1200.0, 450.0, 0.0]}],
        ],
        "expect": [
            {"tick": 1186, "object": 5, "see": "The Raptor circles over the battery", "dead": false, "altitude": 100.0},
            {"tick": 1187, "object": 5, "see": "The Patriot shoots it down", "dead": true, "near": [1115, 413]},
            {"tick": 1210, "object": 5, "see": "It falls along its heading", "near": [1097, 464], "state": "AI_DEAD"},
            {"tick": 1210, "object": 5, "see": "losing height fast", "min_altitude": 10, "max_altitude": 99},
            {"tick": 1238, "object": 5, "see": "It hits the ground", "near": [1078, 523], "altitude": 0.0},
            {"tick": 1243, "object": 5, "see": "It slides on", "near": [1075, 533]},
            {"tick": 1244, "object": 5, "see": "and blows up", "removed": true},
        ],
    }));
    assert_eq!(
        sounds,
        vec![
            (878, 5, "Afterburner".into(), Some(true)),
            (947, 5, "Afterburner".into(), Some(false)),
            (1187, 5, "DeathLoopSound".into(), Some(true)),
            (1238, 5, "DeathLoopSound".into(), Some(false)),
        ]
    );
}

/// The player drives the Particle Cannon beam across palms and it ignites them; FireSpreadUpdate
/// then lights the undamaged palm past the beam's end while its neighbour burns. That palm
/// burns out before its own first spread try, so the far palm stays untouched. The shot's
/// SuperweaponPing reveals an enemy plant 170 away for ViewObjectDuration.
#[test]
fn particle_beam_lights_trees() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaParticleCannonUplink", [800.0, 1000.0, 40.0]],
            [2, 1, "AmericaPowerPlant", [800.0, 1300.0, 40.0]],
            [3, 1, "AmericaPowerPlant", [800.0, 700.0, 40.0]],
            [4, 2, "TreePalm1", [1400.0, 1000.0, 40.0]],
            [5, 2, "TreePalm1", [1440.0, 1000.0, 40.0]],
            [6, 2, "TreePalm1", [1480.0, 1000.0, 40.0]],
            [7, 2, "TreePalm1", [1530.0, 1000.0, 40.0]],
            [8, 2, "AmericaPowerPlant", [1400.0, 1170.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [7300, 1, {"type": "do_special_power_at_location", "power": "SuperweaponParticleUplinkCannon", "position": [1300.0, 1000.0, 40.0], "angle": 0.0, "source": 1}],
            [7301, 1, {"type": "do_special_power_override_destination", "power": "SuperweaponParticleUplinkCannon", "position": [1450.0, 1000.0, 40.0], "source": null}],
        ],
        "expect": [
            {"tick": 7500, "object": 4, "see": "the driven beam set the palm alight", "aflame": true},
            {"tick": 7550, "object": 5, "see": "and the next one", "aflame": true},
            {"tick": 7540, "object": 6, "see": "the palm past the beam's end is undamaged", "aflame": false, "health": 50},
            {"tick": 7570, "object": 6, "see": "fire spread to it", "aflame": true, "health": 50},
            {"tick": 7700, "object": 7, "see": "the far palm is untouched", "aflame": false, "health": 50},
            {"tick": 7299, "object": 8, "see": "the enemy plant is under the shroud", "unseen_by": 1},
            {"tick": 7301, "object": 8, "see": "the shot's view object reveals it", "clear_to": 1},
            {"tick": 8351, "object": 8, "see": "for 900 frames and UnlookPersistDuration", "clear_to": 1},
            {"tick": 8352, "object": 8, "see": "then the fog grows back", "unseen_by": 1},
        ],
    }));
}

/// A Raptor with Countermeasures (researched before it was built) flies past a Patriot.
/// The second missile is diverted: with no reaction latency the first volley of three
/// flares leaves at once, at the jet with its velocity, and two more follow 30 frames
/// apart until the nine flares are spent. 200 ms after launch the diverted missile turns
/// to the newest flare and bursts on it harmlessly; a flare lives 3 seconds. Landing at
/// the airfield reloads the flares for the next sortie and heals the parked jet.
#[test]
fn raptor_countermeasures() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "objects": [
            [1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [2, "AmericaPowerPlant", [1150.0, 750.0, 41.25]],
            [2, "AmericaPatriotBattery", [1250.0, 450.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaCountermeasures"}],
            [6, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
            [1985, 1, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [1990, 1, {"type": "do_move_to", "position": [1900.0, 150.0, 0.0]}],
            [2320, 1, {"type": "do_move_to", "position": [1700.0, 1500.0, 0.0]}],
            [4000, 1, {"type": "do_move_to", "position": [1900.0, 150.0, 0.0]}],
        ],
        "expect": [
            {"tick": 2243, "object": 8, "see": "No flares before the diverted missile", "removed": true},
            {"tick": 2244, "object": 8, "see": "The first volley leaves the jet", "unit": "CountermeasureFlare", "near": [1121, 369], "altitude": 100.0},
            {"tick": 2244, "object": 10, "see": "three flares", "unit": "CountermeasureFlare", "near": [1121, 369]},
            {"tick": 2273, "object": 13, "see": "The second volley waits", "removed": true},
            {"tick": 2274, "object": 13, "see": "for DelayBetweenVolleys", "unit": "CountermeasureFlare", "near": [1295, 338]},
            {"tick": 2304, "object": 18, "see": "The third volley is the last", "unit": "CountermeasureFlare", "near": [1459, 309]},
            {"tick": 2320, "object": 19, "see": "The next object is a missile: the flares are spent", "unit": "PatriotMissile"},
            {"tick": 2264, "object": 5, "see": "An undiverted missile hits", "health": 137.5},
            {"tick": 2274, "object": 7, "see": "The diverted missile reaches the newest flare", "near": [1199, 356]},
            {"tick": 2275, "object": 7, "see": "and bursts", "removed": true},
            {"tick": 2280, "object": 5, "see": "without damaging the jet", "health": 137.5},
            {"tick": 2333, "object": 8, "see": "A flare burns", "unit": "CountermeasureFlare"},
            {"tick": 2334, "object": 8, "see": "for 3 seconds", "removed": true},
            {"tick": 3620, "object": 5, "see": "The damaged Raptor parks", "state": "AI_IDLE", "damaged": true},
            {"tick": 3900, "object": 5, "see": "to full health", "health": 160},
            {"tick": 3990, "object": 5, "see": "The Raptor landed", "state": "AI_IDLE", "near": [429, 523], "within": 1},

            {"tick": 4270, "object": 23, "see": "The airfield reloaded its flares", "unit": "CountermeasureFlare", "near": [1096, 373]},
        ],
    }));
}

/// A Crusader destroys a Raptor's airfield while the Raptor is attacking a distant
/// target. Out of missiles, it finds the other allied airfield (findSuitableAirfield),
/// lands there, parks and reloads.
#[test]
fn raptor_rehomes_after_losing_its_airfield() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "objects": [
            [1, 1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [2, 1, "AmericaAirfield", [450.0, 1000.0, 43.75]],
            [3, 1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [4, 2, "AmericaPowerPlant", [1900.0, 600.0, 40.0]],
            [5, 2, "AmericaTankCrusader", [700.0, 200.0, 40.0]],
        ],
        "initial_health": [[1, 2]],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
            [780, 1, {"type": "create_selected_group", "new_group": true, "objects": [6]}],
            [781, 1, {"type": "do_attack_object", "target": 4}],
            [900, 2, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [901, 2, {"type": "do_attack_object", "target": 1}],
        ],
        "expect": [
            {"tick": 1118, "object": 1, "see": "The first airfield is destroyed", "removed": true},
            {"tick": 1150, "object": 6, "see": "while the Raptor attacks", "state": "AI_ATTACK_OBJECT"},
            {"tick": 1350, "object": 6, "see": "Empty, it heads for the other airfield", "state": "RETURNING_FOR_LANDING"},
            {"tick": 1780, "object": 6, "see": "and reloads in a space there", "state": "RELOAD_AMMO", "near": [429, 1023], "within": 1},
            {"tick": 2030, "object": 6, "see": "ready again", "state": "AI_IDLE", "near": [429, 1023], "within": 1},
        ],
    }));
}

/// The same sortie with no other airfield: the empty Raptor flies back to where its
/// airfield stood, circles there and loses 10% of its health a second
/// (OutOfAmmoDamagePerSecond) until it is destroyed.
#[test]
fn raptor_without_an_airfield_circles_until_destroyed() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "objects": [
            [1, 1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [3, 1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [4, 2, "AmericaPowerPlant", [1900.0, 600.0, 40.0]],
            [5, 2, "AmericaTankCrusader", [700.0, 200.0, 40.0]],
        ],
        "initial_health": [[1, 2]],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
            [780, 1, {"type": "create_selected_group", "new_group": true, "objects": [6]}],
            [781, 1, {"type": "do_attack_object", "target": 4}],
            [900, 2, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [901, 2, {"type": "do_attack_object", "target": 1}],
        ],
        "expect": [
            {"tick": 1118, "object": 1, "see": "The only airfield is destroyed", "removed": true},
            {"tick": 1438, "object": 6, "see": "The Raptor is back over the airfield's site", "near": [454, 505], "health": 160.0},
            {"tick": 1440, "object": 6, "see": "circling, it starts losing health", "damaged": true},
            {"tick": 1600, "object": 6, "see": "still circling there", "near": [454, 505], "within": 150, "altitude": 100.0},
            {"tick": 1738, "object": 6, "see": "nearly gone", "dead": false},
            {"tick": 1740, "object": 6, "see": "destroyed after ten seconds", "dead": true},
        ],
    }));
}

/// A Raptor parked in its space dies with its airfield (killAllParkedUnits).
#[test]
fn parked_raptor_dies_with_its_airfield() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "objects": [
            [1, 1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [3, 1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [5, 2, "AmericaTankCrusader", [700.0, 200.0, 40.0]],
        ],
        "initial_health": [[1, 2]],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
            [900, 2, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [901, 2, {"type": "do_attack_object", "target": 1}],
        ],
        "expect": [
            {"tick": 1100, "object": 6, "see": "The Raptor is parked", "state": "AI_IDLE", "near": [429, 523], "within": 1},
            {"tick": 1117, "object": 1, "see": "The airfield stands", "dead": false},
            {"tick": 1118, "object": 1, "see": "The airfield is destroyed", "removed": true},
            {"tick": 1118, "object": 6, "see": "and the parked Raptor with it", "removed": true},
        ],
    }));
}

/// An Aurora bombs a power plant beside a Patriot. Attacking, it switches to its
/// SUPERSONIC locomotor set; the Patriot's missiles, fired while the attackers' miss
/// window lasts, aim behind it at a position and miss. Empty, it flies home on the
/// SLUGGISH set and reloads.
#[test]
fn aurora_sortie_outruns_patriot() {
    play(json!({
        "money": [[1, 9000], [2, 0]],
        "objects": [
            [1, 1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [2, 1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [3, 2, "AmericaPowerPlant", [1300.0, 600.0, 40.0]],
            [4, 1, "AmericaStrategyCenter", [700.0, 900.0, 40.0]],
            [5, 2, "AmericaPowerPlant", [1450.0, 750.0, 41.25]],
            [6, 2, "AmericaPatriotBattery", [1250.0, 450.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaJetAurora", "production_id": 1}],
            [1200, 1, {"type": "create_selected_group", "new_group": true, "objects": [7]}],
            [1201, 1, {"type": "do_attack_object", "target": 3}],
        ],
        "expect": [
            {"tick": 1400, "object": 7, "see": "The Aurora closes supersonic", "state": "AI_ATTACK_OBJECT", "near": [812, 491]},
            {"tick": 1470, "object": 7, "see": "and drops its bomb", "shots": 1},
            {"tick": 1520, "object": 6, "see": "The Patriot fires at it", "shots": 4},
            {"tick": 1520, "object": 7, "see": "and misses", "health": 80.0},
            {"tick": 1550, "object": 7, "see": "Home on the sluggish set", "state": "RETURNING_FOR_LANDING"},
            {"tick": 1600, "object": 7, "see": "unhurt", "health": 80.0},
            {"tick": 1640, "object": 7, "see": "Patriot missiles caught it slowing to land", "state": "LANDING", "damaged": true},
            {"tick": 1920, "object": 7, "see": "It reloads in its space", "state": "RELOAD_AMMO", "near": [429, 523], "within": 1},
            {"tick": 2000, "object": 3, "see": "The bomb destroyed the plant", "removed": true},
        ],
    }));
}

/// A Stealth Fighter placed without an airfield attacks a plant: it drops its two
/// bombs on one pass and, empty, takes a space at the only airfield to reload. (Built
/// jets need SCIENCE_StealthFighter, which a skirmish player buys.)
#[test]
fn stealth_fighter_sortie() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [2, 1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [3, 2, "AmericaPowerPlant", [1300.0, 600.0, 40.0]],
            [4, 1, "AmericaJetStealthFighter", [600.0, 500.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [2, 1, {"type": "do_attack_object", "target": 3}],
        ],
        "expect": [
            {"tick": 100, "object": 4, "see": "It climbs toward the plant", "state": "AI_ATTACK_OBJECT", "near": [999, 555], "altitude": 100.0},
            {"tick": 150, "object": 4, "see": "Both bombs are away", "shots": 2},
            {"tick": 250, "object": 4, "see": "It heads for the airfield", "state": "RETURNING_FOR_LANDING"},
            {"tick": 600, "object": 4, "see": "and reloads in its space", "state": "RELOAD_AMMO", "near": [429, 523], "within": 1},
            {"tick": 2100, "object": 3, "see": "The plant is damaged", "damaged": true},
            {"tick": 2100, "object": 4, "see": "Reloaded, the jet idles", "state": "AI_IDLE", "health": 120.0},
        ],
    }));
}

/// A rank 8 player buys the Fuel Air Bomb and drops it on an enemy Ranger and Crusader.
/// The bomb leaves the B-52 with its velocity (KeepContainerVelocityOnExit) and glides
/// on to the target; HeightDieUpdate kills it 50 above the ground and its gas, 40
/// above the ground, dies right after; the gas's SlowDeathBehavior detonates about a
/// second later and kills both (after its MIDPOINT flame weapon).
#[test]
fn fuel_air_bomb_detonates_over_its_target() {
    let script = json!({
        "name": "Promote", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "set_rank_level", "player": "<This Player>", "level": 8}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaCommandCenter", [1250.0, 700.0, 0.0]],
            [902, 2, "AmericaInfantryRanger", [1600.0, 1000.0, 0.0]],
            [903, 2, "AmericaTankCrusader", [1650.0, 1000.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "messages": [
            [5, 1, {"type": "purchase_science", "science": "SCIENCE_DaisyCutter"}],
            [11, 1, {"type": "do_special_power_at_location", "power": "SuperweaponDaisyCutter", "position": [1620.0, 1000.0, 0.0], "angle": 0.0, "source": 900}],
        ],
        "expect": [
            {"tick": 270, "object": 910, "see": "The bomb is still aboard, short of the target", "unit": "DaisyCutterBomb", "inside": 909, "near": [1600, 937]},
            {"tick": 300, "object": 910, "see": "Dropped, it carries the B-52's speed over the target", "near": [1623, 999]},
            {"tick": 352, "object": 911, "see": "Its gas replaces it", "unit": "DaisyCutterGas", "near": [1633, 1024], "health": 1},
            {"tick": 356, "object": 911, "see": "and dies at its own target height", "health": 0},
            {"tick": 380, "object": 902, "see": "Only its midpoint flame has singed the Ranger", "health": 172.5},
            {"tick": 400, "object": 902, "see": "which kills it", "dead": true},
            {"tick": 400, "object": 903, "see": "and the Crusader", "dead": true},
        ],
    }));
}

/// A rank 8 player (PLAYER_SET_RANKLEVEL) buys Leaflet Drop and drops it on an enemy
/// Ranger and Crusader. The canister keeps the B-52's velocity
/// (KeepContainerVelocityOnExit) and falls near the target until HeightDieUpdate kills
/// it 5 above the ground; its
/// LeafletDropBehavior then disables both (DISABLED_EMP) for 20 seconds, so an order to
/// move is ignored until the disable ends. The canister's death also completes the power for
/// PLAYER_COMPLETED_SPECIAL_POWER, whose script pays one credit.
#[test]
fn leaflet_drop_disables_enemies() {
    let script = json!({
        "name": "Promote", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "set_rank_level", "player": "<This Player>", "level": 8}],
        "false_actions": [],
    });
    let completed = json!({
        "name": "Completed", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "special_power_used", "player": "<This Player>", "power": "SuperweaponLeafletDrop", "completed": true}]],
        "actions": [{"type": "give_money", "player": "<This Player>", "amount": 1}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaCommandCenter", [1250.0, 700.0, 0.0]],
            [902, 2, "AmericaInfantryRanger", [1600.0, 1000.0, 0.0]],
            [903, 2, "AmericaTankCrusader", [1650.0, 1000.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script, completed], "groups": []}],
        "messages": [
            [5, 1, {"type": "purchase_science", "science": "SCIENCE_LeafletDrop"}],
            [11, 1, {"type": "do_special_power_at_location", "power": "SuperweaponLeafletDrop", "position": [1620.0, 1000.0, 0.0], "angle": 0.0, "source": 900}],
            [700, 2, {"type": "create_selected_group", "new_group": true, "objects": [902, 903]}],
            [701, 2, {"type": "do_move_to", "position": [1650.0, 1400.0, 0.0]}],
            [1301, 2, {"type": "do_move_to", "position": [1650.0, 1400.0, 0.0]}],
        ],
        "expect": [
            {"tick": 345, "object": 900, "see": "Triggering the power did not complete it", "money": 10000},
            {"tick": 345, "object": 910, "see": "The canister falls past the target", "unit": "LeafletContainer", "near": [1631, 1019]},
            {"tick": 349, "object": 900, "see": "The canister's SpecialPowerCompletionDie did", "money": 10001},
            {"tick": 800, "object": 903, "see": "Disabled, the Crusader ignores the move order", "state": "AI_IDLE", "near": [1655, 1005], "within": 1},
            {"tick": 800, "object": 902, "see": "and so does the Ranger", "near": [1600, 1000], "within": 1},
            {"tick": 1300, "object": 903, "see": "Ending the disable does not replay the rejected order", "state": "AI_IDLE"},
            {"tick": 2200, "object": 903, "see": "A new order moves the Crusader after recovery", "near": [1650, 1400], "within": 30},
            {"tick": 2200, "object": 902, "see": "and the Ranger", "near": [1650, 1400], "within": 30},
        ],
    }));
}

/// China's EMP Pulse (OCLSpecialPower SUPERWEAPON_EMPPulse): a cargo plane drops the
/// EMPPulseBomb, whose EMPPulseEffectSpheroid (EMPUpdate) disables the Crusader under
/// it for DisabledDuration 30 s and kills the Comanche hovering over the spot; the
/// Ranger, as infantry, is not affected. The disabled Crusader's buttons gray out
/// (getCommandAvailability's isDisabled test), all but the exempt Stop.
#[test]
fn emp_pulse_disables_vehicles_and_downs_aircraft() {
    general_power_strike(
        (
            "FactionChina",
            "ChinaCommandCenter",
            "SCIENCE_EMPPulse",
            "SuperweaponEMPPulse",
        ),
        json!([
            {"tick": 350, "object": 903, "see": "The Crusader runs until the pulse", "emp": false, "button": ["Command_AttackMove", "Ready"]},
            {"tick": 355, "object": 903, "see": "The pulse disables it, graying its buttons", "emp": true, "health": 480, "button": ["Command_AttackMove", "Restricted"]},
            {"tick": 355, "object": 903, "see": "except Stop", "button": ["Command_Stop", "Ready"]},
            {"tick": 355, "object": 904, "see": "and kills the Comanche in the air", "dead": true},
            {"tick": 1250, "object": 903, "see": "The disable holds for 30 seconds", "emp": true},
            {"tick": 1260, "object": 903, "see": "and then ends", "emp": false, "button": ["Command_AttackMove", "Ready"]},
            {"tick": 1300, "object": 902, "see": "The Ranger was never touched", "emp": false, "health": 180},
        ]),
    );
}

/// Object::setDisabledUntil on a SPAWNS_ARE_THE_WEAPONS object (patch 1.01's
/// orderSlavesDisabledUntil): the EMP Pulse that disables a Stinger Site idles its
/// soldiers and disables them for the same 30 s, so they stop shooting. The site
/// plays BuildingDisabled, then BuildingReenabled when the disable ends.
#[test]
fn emp_pulse_disables_a_stinger_sites_soldiers() {
    let promote = json!({
        "name": "Promote", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "set_rank_level", "player": "<This Player>", "level": 8}],
        "false_actions": [],
    });
    let mut heard = vec![];
    crate::common::play_observing(
        json!({
        "map_objects": true,
        "allowed_boundaries": [],
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionChina", "start": 1},
            {"player": 2, "template": "FactionGLA", "start": 2}]},
        "objects": [
            [900, 1, "ChinaCommandCenter", [1250.0, 700.0, 0.0]],
            [902, 2, "GLAStingerSite", [1620.0, 1000.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [promote], "groups": []}],
        "messages": [
            [5, 1, {"type": "purchase_science", "science": "SCIENCE_EMPPulse"}],
            [11, 1, {"type": "do_special_power_at_location", "power": "SuperweaponEMPPulse", "position": [1620.0, 1000.0, 0.0], "angle": 0.0, "source": 900}],
        ],
        "expect": [
            {"tick": 340, "object": 907, "see": "The soldier stands ready", "unit": "GLAInfantryStingerSoldier", "emp": false},
            {"tick": 360, "object": 902, "see": "The pulse disables the site", "emp": true},
            {"tick": 360, "object": 907, "see": "and its soldiers", "emp": true, "state": "AI_IDLE"},
            {"tick": 1300, "object": 907, "see": "until the disable ends", "emp": false},
        ],
        }),
        |_, notices, _| {
            for n in notices {
                if let rgenerals_sim::objects::Notice::Sound {
                    source: rgenerals_sim::objects::SoundSource::Misc(name),
                    ..
                } = n
                    && name.starts_with("Building")
                {
                    heard.push(*name);
                }
            }
        },
    );
    // setDisabledUntil and clearDisabled's MiscAudio on the site, once each.
    if crate::common::vfs().is_some() {
        assert_eq!(heard, ["BuildingDisabled", "BuildingReenabled"]);
    }
}

/// The GLA Anthrax Bomb (OCLSpecialPower SUPERWEAPON_AnthraxBomb): its blast kills
/// the Ranger and the Comanche above the target at once, and the poison field it
/// leaves keeps eating the Crusader until it dies.
#[test]
fn anthrax_bomb_poisons_the_target_area() {
    general_power_strike(
        (
            "FactionGLA",
            "GLACommandCenter",
            "SCIENCE_AnthraxBomb",
            "SuperweaponAnthraxBomb",
        ),
        json!([
            {"tick": 325, "object": 902, "see": "Before the bomb lands the Ranger is whole", "health": 180},
            {"tick": 330, "object": 902, "see": "The blast kills it", "dead": true},
            {"tick": 330, "object": 904, "see": "and the Comanche above", "dead": true},
            {"tick": 330, "object": 903, "see": "and hurts the Crusader", "health": 270},
            {"tick": 700, "object": 903, "see": "The poison keeps eating it", "health": 30},
            {"tick": 750, "object": 903, "see": "until it dies", "dead": true},
        ]),
    );
}

/// The Air Force General's Spectre Gunship (SpectreGunshipUpdate): the gunship flies
/// in, orbits the target and its howitzer and gattling riders kill the Ranger and the
/// Crusader below. The hovering Comanche cannot fight back: its 20mm cannon is
/// AntiAirborneInfantry only and its missiles are ground-only, so WeaponSet's anti mask
/// rejects the airborne gunship, and the gattling rider's InvulnerableAllArmor makes it
/// no target either.
#[test]
fn spectre_gunship_orbits_and_kills_the_target() {
    general_power_strike(
        (
            "FactionAmericaAirForceGeneral",
            "AirF_AmericaCommandCenter",
            "SCIENCE_SpectreGunship1",
            "AirF_SuperweaponSpectreGunship",
        ),
        json!([
            {"tick": 200, "object": 909, "see": "The gunship flies in", "unit": "AirF_AmericaJetSpectreGunship1", "min_altitude": 100},
            {"tick": 240, "object": 902, "see": "Before it opens fire the Ranger is whole", "health": 180},
            {"tick": 300, "object": 902, "see": "Its guns kill the Ranger", "dead": true},
            {"tick": 400, "object": 903, "see": "and the Crusader", "dead": true},
            {"tick": 500, "object": 904, "see": "The Comanche never engages", "health": 220, "state": "AI_IDLE"},
            {"tick": 500, "object": 909, "see": "and the gunship is untouched", "health": 600},
        ]),
    );
}

/// The Air Force General's Carpet Bomb from the Strategy Center (OCLSpecialPower
/// AirF_SuperweaponCarpetBomb): the bomber's string of bombs kills the Ranger and the
/// Crusader on the target; the Comanche in the air is left alone.
#[test]
fn air_force_carpet_bomb_from_the_strategy_center() {
    general_power_strike(
        (
            "FactionAmericaAirForceGeneral",
            "AirF_AmericaStrategyCenter",
            "SCIENCE_AirF_CarpetBomb",
            "AirF_SuperweaponCarpetBomb",
        ),
        json!([
            {"tick": 280, "object": 902, "see": "Before the bombs land the Ranger is whole", "health": 180},
            {"tick": 300, "object": 902, "see": "The bombs kill it", "dead": true},
            {"tick": 320, "object": 903, "see": "and the Crusader", "dead": true},
            {"tick": 400, "object": 904, "see": "The Comanche above is left alone", "health": 220},
        ]),
    );
}

/// A Command Center's general power fired at a Ranger, a Crusader and a Comanche by a
/// player promoted to rank 8 who bought the power's science.
fn general_power_strike(power: (&str, &str, &str, &str), expect: serde_json::Value) {
    let (faction, center, science, name) = power;
    let promote = json!({
        "name": "Promote", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "set_rank_level", "player": "<This Player>", "level": 8}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "allowed_boundaries": [],
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": faction, "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, center, [1250.0, 700.0, 0.0]],
            [902, 2, "AmericaInfantryRanger", [1600.0, 1000.0, 0.0]],
            [903, 2, "AmericaTankCrusader", [1650.0, 1000.0, 0.0]],
            [904, 2, "AmericaVehicleComanche", [1620.0, 1050.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [promote], "groups": []}],
        "messages": [
            [5, 1, {"type": "purchase_science", "science": science}],
            [11, 1, {"type": "do_special_power_at_location", "power": name, "position": [1620.0, 1000.0, 0.0], "angle": 0.0, "source": 900}],
        ],
        "expect": expect,
    }));
}

/// The Command Center's General's strike powers through their buttons: one A-10
/// strafes toward the target and its missiles kill an enemy Ranger and Crusader there, a
/// Paradrop lands five Rangers by parachute and a Daisy Cutter kills a Crusader. Each
/// plane flies its DeliverPayloadAIUpdate approach on its own locomotor and physics.
#[test]
fn command_center_strike_powers() {
    let promote = json!({
        "name": "Promote", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "set_rank_level", "player": "<This Player>", "level": 8}],
        "false_actions": [],
    });
    let mut heard = std::collections::BTreeMap::<&str, usize>::new();
    crate::common::play_observing(
        json!({
            "map_objects": true,
            "allowed_boundaries": [],
            "skirmish": {"money": 10000, "players": [
                {"player": 1, "template": "FactionAmerica", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2}]},
            "objects": [
                [900, 1, "AmericaCommandCenter", [1250.0, 700.0, 0.0]],
                [902, 2, "AmericaInfantryRanger", [1600.0, 1000.0, 0.0]],
                [903, 2, "AmericaTankCrusader", [1650.0, 1000.0, 0.0]],
                [904, 2, "AmericaTankCrusader", [1600.0, 500.0, 0.0]],
            ],
            "scripts": [{"player": 1, "difficulty": "normal", "scripts": [promote], "groups": []}],
            "messages": [
                [5, 1, {"type": "purchase_science", "science": "SCIENCE_A10ThunderboltMissileStrike1"}],
                [6, 1, {"type": "purchase_science", "science": "SCIENCE_Paradrop1"}],
                [7, 1, {"type": "purchase_science", "science": "SCIENCE_DaisyCutter"}],
                [11, 1, {"type": "do_special_power_at_location", "power": "SuperweaponA10ThunderboltMissileStrike", "position": [1620.0, 1000.0, 69.375], "angle": 0.0, "source": 900}],
                [12, 1, {"type": "do_special_power_at_location", "power": "SuperweaponParadropAmerica", "position": [1300.0, 900.0, 0.0], "angle": 0.0, "source": 900}],
                [13, 1, {"type": "do_special_power_at_location", "power": "SuperweaponDaisyCutter", "position": [1600.0, 500.0, 0.0], "angle": 0.0, "source": 900}],
            ],
            "expect": [
                {"tick": 200, "object": 910, "see": "The A-10 flies in", "unit": "AmericaJetA10Thunderbolt"},
                {"tick": 200, "object": 912, "see": "Paradropped Rangers descend", "unit": "AmericaInfantryRanger", "inside": 913},
                {"tick": 200, "object": 925, "see": "The B-52's bomb has already become its gas", "unit": "DaisyCutterGas"},
                {"tick": 288, "object": 910, "see": "Outside DiveStartDistance the A-10 holds fire", "shots": 0},
                {"tick": 352, "object": 910, "see": "then strafes toward the target until DiveEndDistance", "shots": 23},
                {"tick": 430, "object": 910, "see": "and stops", "shots": 23},
                {"tick": 340, "object": 902, "see": "The Ranger waits for the missiles", "health": 180},
                {"tick": 360, "object": 902, "see": "They kill it", "dead": true},
                {"tick": 380, "object": 903, "see": "and the Crusader", "dead": true},
                {"tick": 330, "object": 904, "see": "The bomb destroyed the other Crusader", "removed": true},
                {"tick": 600, "object": 920, "see": "The last Ranger landed", "inside": 0},
            ],
        }),
        |_, notices, effects| {
            // DeliverPayloadAIUpdate plays StrafeWeaponFX at each strafe point.
            for e in effects {
                if e.fx == "FX_DamageTankStruckSmallArms" && e.object.is_none() {
                    *heard.entry("StrafeWeaponFX").or_default() += 1;
                }
            }
            for n in notices {
                if let rgenerals_sim::objects::Notice::Sound {
                    source: rgenerals_sim::objects::SoundSource::PerUnit(name @ "StartDive"),
                    ..
                } = n
                {
                    *heard.entry(name).or_default() += 1;
                }
            }
        },
    );
    if crate::common::vfs().is_some() {
        assert_eq!(
            heard,
            std::collections::BTreeMap::from([("StartDive", 1), ("StrafeWeaponFX", 46)])
        );
    }
}

/// ParachuteContain lets the canopy and its rider take the highest layer under them
/// and judges the landing cell on that layer. A Paradrop aimed at the middle of
/// Winding River's KandaharBridge first moves to the nearest clear ground cell
/// (OCLAdjustPositionToPassable searches the ground layer, where the river is), at the
/// bridge's east end; the Rangers dropped over the deck's ramp land on it and live.
#[test]
fn paradropped_rangers_land_on_a_bridge_deck() {
    let promote = json!({
        "name": "Promote", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "set_rank_level", "player": "<This Player>", "level": 8}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "terrain": {"map": "maps/winding river/winding river.map", "active_boundary": 0},
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaCommandCenter", [2500.0, 800.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [promote], "groups": []}],
        "messages": [
            [6, 1, {"type": "purchase_science", "science": "SCIENCE_Paradrop1"}],
            [12, 1, {"type": "do_special_power_at_location", "power": "SuperweaponParadropAmerica", "position": [2060.0, 485.0, 60.0], "angle": 0.0, "source": 900}],
        ],
        "expect": [
            {"tick": 700, "object": 912, "see": "A Ranger landed on the deck's ramp alive", "state": "AI_IDLE", "near": [2142.0, 427.0], "min_altitude": 30, "health": 180},
            {"tick": 700, "object": 914, "see": "and the next higher up, rather than drowning below", "state": "AI_IDLE", "near": [2117.0, 416.0], "min_altitude": 30, "health": 180},
        ],
    }));
}

/// A Paradrop beside Silent River's water: a canopy steering over the river comes
/// within KillWhenLandingInWaterSlop (10) of the water surface and dies there
/// (ParachuteContain::update, since the collide system may never meet the ground under
/// water), and its Ranger, released onto the water, drowns (onRemoving's DEATH_FLOODED).
#[test]
fn paradropped_ranger_over_water_drowns() {
    let promote = json!({
        "name": "Promote", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "set_rank_level", "player": "<This Player>", "level": 8}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "terrain": {"map": "maps/silent river/silent river.map", "active_boundary": 0},
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaCommandCenter", [2500.0, 800.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [promote], "groups": []}],
        "messages": [
            [6, 1, {"type": "purchase_science", "science": "SCIENCE_Paradrop1"}],
            [12, 1, {"type": "do_special_power_at_location", "power": "SuperweaponParadropAmerica", "position": [1688.0, 1509.0, 0.0], "angle": 0.0, "source": 900}],
        ],
        "expect": [
            {"tick": 430, "object": 912, "see": "A Ranger's canopy steers over the river", "inside": 913, "health": 180},
            {"tick": 440, "object": 913, "see": "and dies above the water", "dead": true, "near": [1660, 1486], "min_altitude": 5},
            {"tick": 440, "object": 912, "see": "The Ranger drowns", "dead": true, "near": [1658, 1487]},
        ],
    }));
}

/// The Command Center's support powers through their buttons: Emergency Repair's
/// single burst heals a damaged Crusader by 100, the Spy Drone hovers where it was
/// sent and the Spy Satellite reveals an enemy Ranger for a while. Both sights come
/// from DynamicShroudClearingRangeUpdate: the ping's grows from zero to 300 over a
/// second; the drone's stays zero for two seconds, then widens to 250.
#[test]
fn command_center_support_powers() {
    let promote = json!({
        "name": "Promote", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "set_rank_level", "player": "<This Player>", "level": 8}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "allowed_boundaries": [],
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaCommandCenter", [1250.0, 700.0, 0.0]],
            [901, 1, "AmericaTankCrusader", [1300.0, 900.0, 0.0]],
            [902, 2, "AmericaInfantryRanger", [1600.0, 1600.0, 0.0]],
            [903, 2, "AmericaInfantryRanger", [700.0, 1700.0, 0.0]],
        ],
        "initial_health": [[901, 20]],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [promote], "groups": []}],
        "messages": [
            [5, 1, {"type": "purchase_science", "science": "SCIENCE_EmergencyRepair1"}],
            [6, 1, {"type": "purchase_science", "science": "SCIENCE_SpyDrone"}],
            [11, 1, {"type": "do_special_power_at_location", "power": "SuperweaponEmergencyRepair", "position": [1300.0, 900.0, 69.0], "angle": 0.0, "source": 900}],
            [12, 1, {"type": "do_special_power_at_location", "power": "SpecialPowerSpyDrone", "position": [700.0, 1500.0, 69.0], "angle": 0.0, "source": 900}],
            [13, 1, {"type": "do_special_power_at_location", "power": "SpecialPowerSpySatellite", "position": [1600.0, 1600.0, 69.0], "angle": 0.0, "source": 900}],
        ],
        "expect": [
            {"tick": 11, "object": 901, "see": "The Crusader starts damaged", "health": 96},
            {"tick": 13, "object": 901, "see": "One repair burst", "health": 196},
            {"tick": 300, "object": 901, "see": "and no more", "health": 196},
            {"tick": 300, "object": 909, "see": "The Spy Drone hovers at its spot", "unit": "AmericaVehicleSpyDrone", "near": [700, 1500], "within": 1},
            {"tick": 13, "object": 902, "see": "The Ranger is hidden", "unseen_by": 1},
            {"tick": 17, "object": 902, "see": "The satellite ping's sight grows from nothing", "unseen_by": 1},
            {"tick": 18, "object": 902, "see": "until it reaches the Ranger's cell", "clear_to": 1},
            {"tick": 410, "object": 902, "see": "and holds for the ping's 13 s", "clear_to": 1},
            {"tick": 600, "object": 902, "see": "which ends", "unseen_by": 1},
            {"tick": 93, "object": 903, "see": "The drone sees nothing at first (ShroudClearingRange 0)", "unseen_by": 1},
            {"tick": 94, "object": 903, "see": "then its sight grows toward FinalVision 250", "clear_to": 1},
            {"tick": 300, "object": 903, "see": "and stays", "clear_to": 1},
        ],
    }));
}

/// The Strategy Center's MOAB upgrade turns the Command Center's Daisy Cutter into a
/// B-3 that drops a MOAB. The bomb leaves with the B-3's speed (KeepContainerVelocityOnExit),
/// SmartBombTargetHomingUpdate slides it 1% of the way to the drop point each frame
/// (CourseCorrectionScalar 0.99), and its blast destroys the Crusader there.
#[test]
fn moab_homes_onto_its_target() {
    let promote = json!({
        "name": "Promote", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "set_rank_level", "player": "<This Player>", "level": 8}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "allowed_boundaries": [],
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaCommandCenter", [1250.0, 700.0, 0.0]],
            [901, 1, "AmericaStrategyCenter", [1250.0, 1000.0, 0.0]],
            [904, 2, "AmericaTankCrusader", [1600.0, 500.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [promote], "groups": []}],
        "messages": [
            [5, 1, {"type": "purchase_science", "science": "SCIENCE_DaisyCutter"}],
            [6, 1, {"type": "create_selected_group", "new_group": true, "objects": [901]}],
            [7, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaMOAB"}],
            [1900, 1, {"type": "do_special_power_at_location", "power": "SuperweaponDaisyCutter", "position": [1600.0, 500.0, 0.0], "angle": 0.0, "source": 900}],
        ],
        "expect": [
            {"tick": 100, "object": 901, "see": "The Strategy Center researches the MOAB ($4000)", "queued": 1, "money": 6000},
            {"tick": 2050, "object": 910, "see": "A B-3 flies the Daisy Cutter run", "unit": "AmericaJetB3"},
            {"tick": 1980, "object": 911, "see": "The MOAB is still aboard", "unit": "MOAB", "inside": 910},
            {"tick": 2000, "object": 911, "see": "It has been let go", "near": [1552.0, 429.0]},
            {"tick": 2030, "object": 911, "see": "and homes onto the drop point as it falls", "near": [1605.0, 506.0]},
            {"tick": 2100, "object": 904, "see": "The blast destroys the Crusader", "removed": true},
        ],
    }));
}

/// The Stealth Fighter's StealthJetMissile carries BunkerBusterBehavior: once the
/// Airfield's Upgrade_AmericaBunkerBusters is done, the missile that dies in a
/// garrisoned bunker throws its Rangers out hurt by 100 (harmAndForceExitAllContained),
/// and BunkerBusterShockwaveWeaponSmall goes off from the bunker. Without the upgrade
/// the same sortie leaves them inside.
#[test]
fn stealth_fighter_busts_a_bunker() {
    for upgraded in [true, false] {
        let mut messages = vec![
            json!([3, 2, {"type": "create_selected_group", "new_group": true, "objects": [5, 6]}]),
            json!([4, 2, {"type": "enter", "target": 3}]),
            json!([1300, 1, {"type": "create_selected_group", "new_group": true, "objects": [4]}]),
            json!([1301, 1, {"type": "do_attack_object", "target": 3}]),
        ];
        let mut expect = vec![
            json!({"tick": 300, "object": 5, "see": "Two enemy Rangers garrison the bunker", "inside": 3}),
            json!({"tick": 1580, "object": 4, "see": "The jet fires both missiles", "shots": 2}),
            json!({"tick": 1650, "object": 5, "see": "The Rangers are still inside while the missiles crash through", "inside": 3}),
        ];
        if upgraded {
            messages.insert(
                0,
                json!([1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}]),
            );
            messages.insert(
                1,
                json!([2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaBunkerBusters"}]),
            );
            expect.extend([
                json!({"tick": 1250, "object": 1, "see": "The upgrade is bought", "money": 3500, "queued": 0}),
                json!({"tick": 1660, "object": 5, "see": "The bust throws one Ranger out hurt", "inside": 0, "health": 10}),
                json!({"tick": 1660, "object": 6, "see": "and the other", "inside": 0, "health": 10}),
                json!({"tick": 1700, "object": 3, "see": "The empty bunker is neutral again, hit by both missiles", "player": 1000, "health": 1800}),
            ]);
        } else {
            expect.extend([
                json!({"tick": 1700, "object": 5, "see": "Without the upgrade the Rangers stay", "inside": 3, "health": 180}),
                json!({"tick": 1700, "object": 3, "see": "in their bunker", "player": 2}),
            ]);
        }
        play(json!({
            "money": [[1, 5000], [2, 0]],
            "allowed_boundaries": [],
            "objects": [
                [1, 1, "AmericaAirfield", [450.0, 500.0, 43.75]],
                [2, 1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
                [3, 1000, "CivilianBunker01", [1300.0, 600.0, 40.0]],
                [4, 1, "AmericaJetStealthFighter", [600.0, 500.0, 40.0]],
                [5, 2, "AmericaInfantryRanger", [1200.0, 580.0, 40.0]],
                [6, 2, "AmericaInfantryRanger", [1200.0, 620.0, 40.0]],
            ],
            "messages": messages,
            "expect": expect,
        }));
    }
}

/// BunkerBusterBehavior's FX: the upgraded StealthJetMissile plays
/// WeaponFX_BunkerBusterIntialImpact every CrashThroughBunkerFXFrequency (571 msec)
/// while it kills itself crashing through the bunker, then FX_BunkerBusterExplosion on
/// the bunker when it busts it. (Observed frames are the step's completed frame + 1.)
#[test]
fn bunker_buster_plays_its_crash_and_detonation_fx() {
    if crate::common::vfs().is_none() {
        return;
    }
    let fx = play_fx(json!({
        "money": [[1, 5000], [2, 0]],
        "objects": [
            [1, 1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [2, 1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [3, 1000, "CivilianBunker01", [1300.0, 600.0, 40.0]],
            [4, 1, "AmericaJetStealthFighter", [600.0, 500.0, 40.0]],
            [5, 2, "AmericaInfantryRanger", [1200.0, 580.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaBunkerBusters"}],
            [3, 2, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [4, 2, {"type": "enter", "target": 3}],
            [1300, 1, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [1301, 1, {"type": "do_attack_object", "target": 3}],
        ],
        "expect": [{"tick": 1700, "object": 3, "see": "The bunker is emptied", "player": 1000}],
    }));
    let crash: Vec<u32> = fx
        .iter()
        .filter(|f| f.2 == "WeaponFX_BunkerBusterIntialImpact")
        .map(|f| f.0)
        .collect();
    let detonations: Vec<_> = fx
        .iter()
        .filter(|f| f.2 == "FX_BunkerBusterExplosion")
        .collect();
    assert!(
        !crash.is_empty() && crash.iter().all(|t| (t - 1) % 18 == 1),
        "{crash:?}"
    );
    assert!(
        !detonations.is_empty() && detonations.iter().all(|f| f.1 == Some(3)),
        "{detonations:?}"
    );
}

/// Stop follows JetAIUpdate::aiDoCommand: given during takeoff it waits for the climb,
/// then sends the airborne Raptor home without attacking; given while the landed
/// Raptor turns into its space, it waits until the Raptor faces its space.
#[test]
fn stopping_a_raptor_sends_it_home_and_lets_it_park() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [2, "AmericaPowerPlant", [1100.0, 600.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
            [780, 1, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [781, 1, {"type": "do_attack_object", "target": 3}],
            [900, 1, {"type": "do_stop"}],
            [1205, 1, {"type": "do_stop"}],
        ],
        "expect": [
            {"tick": 900, "object": 4, "see": "Stopped while taking off", "state": "TAKING_OFF"},
            {"tick": 940, "object": 4, "see": "It still climbs away", "state": "TAKING_OFF", "min_altitude": 1},
            {"tick": 1090, "object": 4, "see": "It lands without attacking", "near": [481, 451], "shots": 0},
            {"tick": 1200, "object": 4, "see": "It turns into its space", "state": "ORIENT_FOR_PARKING_PLACE", "near": [429, 523], "within": 2},
            {"tick": 1270, "object": 4, "see": "Stopped mid-turn, it still faces out of its hangar", "state": "AI_IDLE", "near": [429, 523], "within": 2, "facing": 270},
        ],
    }));
}

/// A Raptor ordered to a point inside its turning circle passes it to one side. WINGS
/// never brake (Locomotor::locoUpdate_moveTowardsPosition), so it keeps flying and circles
/// the point instead of hanging in the air and spinning on the spot.
#[test]
fn raptor_ordered_inside_its_turn_keeps_flying() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
            [780, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [781, 1, {"type": "do_move_to", "position": [1100.0, 600.0, 0.0]}],
            [1120, 1, {"type": "do_move_to", "position": [1110.0, 560.0, 0.0]}],
        ],
        "expect": [
            {"tick": 1120, "object": 3, "see": "Circling east of the first destination", "near": [1138, 512], "within": 10},
            {"tick": 1150, "object": 3, "see": "Too close to reach in its turn, it passes the new point", "state": "AI_IDLE", "near": [1066, 562], "within": 10},
            {"tick": 1222, "object": 3, "see": "Still flying, it swings around the point", "state": "AI_IDLE", "near": [1166, 555], "within": 10, "altitude": 100},
            {"tick": 1294, "object": 3, "see": "And keeps circling", "state": "AI_IDLE", "near": [1048, 460], "within": 10},
        ],
    }));
}

/// Source-derived: a damaged Comanche right-clicked onto its Airfield
/// (MSG_GET_REPAIRED, JetAIUpdate::doLandingCommand) flies to a free spot beside it,
/// descends (HeliTakeoffOrLandingState), is healed by the ParkingPlaceBehavior and,
/// fully healed, lifts off again by itself.
#[test]
fn damaged_comanche_lands_at_the_airfield_for_repair() {
    play(json!({
        "objects": [
            [1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [1, "AmericaVehicleComanche", [900.0, 500.0, 40.0]],
        ],
        "initial_health": [[2, 50]],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [5, 1, {"type": "do_move_to", "position": [850.0, 500.0, 0.0]}],
            [200, 1, {"type": "get_repaired", "target": 1}],
        ],
        "expect": [
            {"tick": 210, "object": 2, "see": "It returns for landing", "state": "RETURNING_FOR_LANDING"},
            {"tick": 380, "object": 2, "see": "It descends onto a free spot beside the Airfield", "state": "LANDING", "near": [457, 420], "within": 10},
            {"tick": 500, "object": 2, "see": "Parked on the ground, it is healed", "altitude": 0, "near": [457, 420], "within": 10},
            {"tick": 900, "object": 2, "see": "Fully healed, it lifted off again by itself", "state": "AI_IDLE", "altitude": 100, "health": 220},
        ],
    }));
}

/// Source-derived: an airborne Raptor right-clicked onto its own Airfield (MSG_ENTER,
/// canEnterObject's aircraft case, JetAIUpdate::privateEnter) lands and parks.
#[test]
fn raptor_ordered_onto_its_airfield_lands() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
            [780, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [781, 1, {"type": "do_move_to", "position": [1200.0, 500.0, 0.0]}],
            [1100, 1, {"type": "enter", "target": 1}],
        ],
        "expect": [
            {"tick": 1110, "object": 3, "see": "It returns for landing", "state": "RETURNING_FOR_LANDING"},
            {"tick": 2000, "object": 3, "see": "It parked in its space", "state": "AI_IDLE", "altitude": 0},
        ],
    }));
}

/// Source-derived (AIAttackAimAtTargetState, m_canTurnInPlace): a Raptor cannot turn in
/// place, so between shots it steers at its victim, a Crusader off its takeoff line. The
/// first missile, launched before the jet lines up, lands short; the other three hit.
#[test]
fn raptor_steers_at_its_victim_between_missiles() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [2, "AmericaTankCrusader", [600.0, 900.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
            [6, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 2}],
            [780, 1, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [781, 1, {"type": "do_attack_object", "target": 3}],
        ],
        "expect": [
            {"tick": 1150, "object": 4, "see": "The Raptor fired its whole clip", "ammo_pips": [4, 0]},
            {"tick": 1150, "object": 3, "see": "Three missiles hit the Crusader (100 each)", "health": 180},
        ],
    }));
}

/// Source-derived (Weapon::computeApproachTarget): an airborne Raptor ordered onto a
/// Crusader inside its missiles' MinimumAttackRange (100) does not turn back at once; it
/// heads for the far side, halfway between the minimum and maximum ranges, then turns
/// and fires from there.
#[test]
fn raptor_too_close_to_its_target_flies_past_before_firing() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [2, "AmericaTankCrusader", [980.0, 470.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
            [780, 1, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [781, 1, {"type": "do_move_to", "position": [1600.0, 470.0, 0.0]}],
            [1000, 1, {"type": "do_attack_object", "target": 3}],
        ],
        "expect": [
            {"tick": 1040, "object": 4, "see": "It flies on past the Crusader without firing", "state": "AI_ATTACK_OBJECT", "shots": 0, "near": [1127, 505]},
            {"tick": 1080, "object": 4, "see": "and turns back on the far side", "shots": 0, "near": [1161, 642]},
            {"tick": 1110, "object": 4, "see": "then fires its clip and heads home", "state": "RETURNING_FOR_LANDING", "shots": 4},
        ],
    }));
}

/// Source-derived (HelicopterSlowDeathUpdate's hitATree): a Comanche shot down over a palm
/// grove spirals down until it clips a tree (PhysicsBehavior's last collidee is
/// SHRUBBERY); it crashes there and stays caught in the trees above the ground.
#[test]
fn comanche_shot_down_over_palms_crashes_into_them() {
    let mut objects = vec![json!([1, "AmericaVehicleComanche", [1300.0, 1000.0, 40.0]])];
    for i in -3..=3 {
        for j in -3..=3 {
            let (x, y) = (1445.0 + 12.0 * i as f32, 1000.0 + 12.0 * j as f32);
            objects.push(json!([2, "TreePalm1", [x, y, 40.0]]));
        }
    }
    objects.push(json!([2, "AmericaPatriotBattery", [1650.0, 1000.0, 40.0]]));
    objects.push(json!([2, "AmericaPowerPlant", [1800.0, 1200.0, 41.25]]));
    play(json!({
        "money": [[1, 0], [2, 0]],
        "allowed_boundaries": [],
        "objects": objects,
        "initial_health": [[1, 10]],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "do_move_to", "position": [1445.0, 1000.0, 0.0]}],
        ],
        "expect": [
            {"tick": 130, "object": 1, "see": "The Patriot shoots the Comanche down over the grove", "state": "AI_DEAD", "altitude": 99.9},
            {"tick": 270, "object": 1, "see": "It spirals down toward the palms", "min_altitude": 14, "max_altitude": 99},
            {"tick": 300, "object": 1, "see": "It crashed into the treetops and hangs there", "near": [1448, 974], "min_altitude": 5},
        ],
    }));
}

/// HelicopterSlowDeathUpdate takes the highest layer over the falling copter: a
/// Comanche shot down above Winding River's KandaharBridge crashes on the deck.
#[test]
fn comanche_shot_down_over_a_bridge_crashes_on_the_deck() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "terrain": {"map": "maps/winding river/winding river.map", "active_boundary": 0},
        "objects": [
            [1, 1, "AmericaVehicleComanche", [2320.0, 485.0, 0.0]],
            [2, 2, "AmericaPatriotBattery", [1760.0, 560.0, 0.0]],
            [3, 2, "AmericaPowerPlant", [1650.0, 600.0, 0.0]],
        ],
        "initial_health": [[1, 10]],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "do_move_to", "position": [1920.0, 485.0, 0.0]}],
        ],
        "expect": [
            {"tick": 200, "object": 1, "see": "The Patriot shoots the Comanche down over the bridge", "state": "AI_DEAD"},
            {"tick": 340, "object": 1, "see": "It crashed on the deck rather than the riverbed below", "near": [1912.0, 480.0], "min_altitude": 15},
        ],
    }));
}

/// A damaged Chinook ordered to an Airfield (ChinookAIUpdate::privateGetRepaired) moves
/// to a free spot beside it, lands, is healed (ParkingPlaceBehavior::setHealee) and
/// takes off again once fully healed.
#[test]
fn chinook_repairs_at_an_airfield() {
    play(json!({
        "money": [[1, 0]],
        "allowed_boundaries": [],
        "initial_health": [[2, 50]],
        "objects": [
            [1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [1, "AmericaVehicleChinook", [1000.0, 560.0, 260.0]],
        ],
        "messages": [
            [2, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [3, 1, {"type": "get_repaired", "target": 1}],
        ],
        "expect": [
            {"tick": 10, "object": 2, "see": "The Chinook flies to the Airfield", "state": "MOVE_TO_AND_LAND", "health": 150},
            {"tick": 300, "object": 2, "see": "It landed beside the Airfield and is healing", "state": "AI_IDLE", "near": [461.0, 601.0], "min_health": 151},
            {"tick": 900, "object": 2, "see": "The Airfield keeps healing it while landed", "state": "AI_IDLE", "damaged": true, "min_health": 200},
            {"tick": 1500, "object": 2, "see": "Fully healed, it takes off again", "health": 300, "altitude": 100.0},
        ],
    }));
}

/// A Comanche attacking a building fires its four missiles, then its 20mm cannon while
/// they reload: the missiles' `PreferredAgainst VEHICLE STRUCTURE` needs both kinds
/// (`isKindOfMulti`), so they are not preferred and the ready gun wins.
#[test]
fn comanche_uses_its_cannon_on_buildings_while_missiles_reload() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "allowed_boundaries": [],
        "objects": [
            [1, "AmericaVehicleComanche", [700.0, 1000.0, 40.0]],
            [2, "AmericaPowerPlant", [1000.0, 1000.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_attack_object", "target": 2}],
        ],
        "expect": [
            {"tick": 40, "object": 1, "see": "The Comanche picks its missiles first", "slot": 1, "shots": 0},
            {"tick": 300, "object": 1, "see": "While they reload, the cannon keeps firing", "slot": 0, "shots": 68},
        ],
    }));
}

/// HelixContain: the Gattling Cannon upgrade's OCL (ContainInsideSourceObject) puts a
/// ChinaHelixGattlingCannon on the Helix as its portable structure. It rides outside,
/// follows the Helix and acquires and shoots an enemy Ranger by itself.
#[test]
fn helix_gattling_cannon_rides_and_fires() {
    play(json!({
        "money": [[1, 2000], [2, 0]],
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "ChinaVehicleHelix", [1150, 900, 40.0]],
            [2, 2, "AmericaInfantryRanger", [1150, 1050, 40.0]],
            [4, 2, "AmericaInfantryRanger", [1500, 1100, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_ChinaHelixGattlingCannon"}],
            [1600, 1, {"type": "do_move_to", "position": [1500.0, 900.0, 40.0]}],
        ],
        "expect": [
            {"tick": 602, "object": 5, "see": "The upgrade put the cannon on the Helix", "unit": "ChinaHelixGattlingCannon", "player": 1, "near": [1150.0, 900.0], "within": 1.0},
            {"tick": 2200, "object": 1, "see": "The Helix flew east", "near": [1500.0, 900.0], "within": 20.0},
            {"tick": 2200, "object": 5, "see": "carrying the cannon with it", "near": [1500.0, 900.0], "within": 20.0},
            {"tick": 2600, "object": 5, "see": "The cannon fires on its own at the Ranger there", "min_shots": 1},
        ],
    }));
}

/// FactionTriggered OCLUpdate: the Reinforcement Pad's timer starts once a playable
/// side controls it, and when it runs out its controller's FactionOCL sends that
/// side's cargo plane in from the nearest map edge to drop a tank on the pad. The
/// pad's DefaultProductionExitUpdate has UseSpawnRallyPoint, so the landed tank of a
/// human player (ParachuteContain::onRemoving) leaves by the pad's door to its
/// natural rally point and on to the rally point the player set on the pad.
#[test]
fn reinforcement_pad_delivers_its_controllers_faction_tank() {
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionChina", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "TechReinforcementPad", [1000.0, 1000.0, 40.0]],
        ],
        "messages": [
            [10, 1, {"type": "set_rally_point", "object": 900, "position": [1300.0, 900.0, 0.0]}],
        ],
        "expect": [
            {"tick": 3599, "object": 905, "see": "Two minutes after China took the pad nothing came yet", "removed": true},
            {"tick": 3610, "object": 905, "see": "China's cargo plane comes in from the nearest edge", "unit": "ChinaJetCargoPlane", "near": [1000.0, -342.0], "within": 20},
            {"tick": 3610, "object": 906, "see": "carrying China's reinforcement tank", "unit": "ChinaTankBattleMaster", "inside": 907},
            {"tick": 4500, "object": 906, "see": "The landed Battlemaster drove out to the pad's rally point", "near": [1300.0, 900.0], "within": 10, "inside": 0},
        ],
    }));
}

/// ParticleUplinkCannonUpdate's RevealRange: each scorch mark gives the owner a look at
/// the beam (doShroudReveal, then undoShroudReveal). Fired at open ground and driven onto
/// an enemy Command Center far beyond the power's view object, the beam leaves the
/// never-seen Command Center fogged rather than shrouded.
#[test]
fn particle_cannon_beam_reveals_what_it_burns() {
    play(json!({
        "objects": [
            [1, 1, "AmericaParticleCannonUplink", [800.0, 1000.0, 40.0]],
            [2, 1, "AmericaPowerPlant", [800.0, 1300.0, 40.0]],
            [3, 1, "AmericaPowerPlant", [800.0, 700.0, 40.0]],
            [4, 2, "AmericaCommandCenter", [1500.0, 1000.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [7300, 1, {"type": "do_special_power_at_location", "power": "SuperweaponParticleUplinkCannon", "position": [1150.0, 1000.0, 40.0], "angle": 0.0, "source": 1}],
            [7310, 1, {"type": "do_special_power_override_destination", "power": "SuperweaponParticleUplinkCannon", "position": [1500.0, 1000.0, 40.0], "source": null}],
            [7320, 1, {"type": "do_special_power_override_destination", "power": "SuperweaponParticleUplinkCannon", "position": [1500.0, 1000.0, 40.0], "source": null}],
        ],
        "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 0}], "shroud_disabled": false},
        "expect": [
            {"tick": 7290, "object": 4, "see": "The Command Center is far out of sight", "unseen_by": 1},
            {"tick": 7600, "object": 4, "see": "The driven beam's looks left it fogged", "fogged_to": 1},
        ],
    }));
}

/// Source-derived (Pathfinder::getAircraftPath): aircraft path around buildings marked
/// KINDOF_AIRCRAFT_PATH_AROUND. A Comanche crossing a Euro highrise jogs to the side at
/// its bounding radius plus two cells (`segmentIntersectsTallBuilding`), and a Raptor
/// sent onto the building flies to a spot 100 plus that radius off it
/// (`circleClipsTallBuilding`, WINGS only).
#[test]
fn aircraft_path_around_a_tall_building() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [2, 1000, "EuroHighrise", [600.0, 500.0, 40.0]],
            [3, 1, "AmericaVehicleComanche", [300.0, 500.0, 40.0]],
            [4, 1, "AmericaJetRaptor", [300.0, 540.0, 140.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [2, 1, {"type": "do_move_to", "position": [900.0, 500.0, 0.0]}],
            [3, 1, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [4, 1, {"type": "do_move_to", "position": [600.0, 500.0, 0.0]}],
        ],
        "expect": [
            {"tick": 100, "object": 3, "see": "The Comanche swings wide of the highrise", "near": [574, 572]},
            {"tick": 190, "object": 3, "see": "and reaches its destination", "state": "AI_IDLE", "near": [902, 510]},
            {"tick": 100, "object": 4, "see": "The Raptor stops off the building", "state": "AI_IDLE", "near": [648, 688]},
        ],
    }));
}

/// A SURFACE_RELATIVE_HEIGHT helicopter keeps its preferred height over the water,
/// not over the riverbed beneath it (`Locomotor::getSurfaceHtAtPt`): a Comanche
/// crossing Winding River beside the bridge climbs about 50 above the bed mid-river.
#[test]
fn comanche_flies_over_the_water_surface() {
    play(json!({
        "terrain": {"map": "maps/winding river/winding river.map", "active_boundary": 0},
        "objects": [
            [1, "AmericaVehicleComanche", [2420.0, 650.0, 0.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_move_to", "position": [1640.0, 650.0, 0.0]}],
        ],
        "expect": [
            {"tick": 150, "object": 1, "see": "Mid-river it flies over the water, high above the bed", "near": [2012, 665], "min_altitude": 110},
            {"tick": 250, "object": 1, "see": "and holds 100 over the far bank", "state": "AI_IDLE", "altitude": 100.0},
        ],
    }));
}

/// NAMED_FIRE_WEAPON_FOLLOWING_WAYPOINT_PATH (doNamedFireWeaponFollowingWaypointPath):
/// a Tomahawk launcher force-fires its CapableOfFollowingWaypoints missile at its own
/// position, and the missile's AI follows Golden Oasis's MarketPath from the waypoint
/// closest to the launcher (AIFollowWaypointPathState) until it strikes the town.
#[test]
fn scripted_tomahawk_follows_a_waypoint_path() {
    let script = json!({
        "name": "Fire", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [
            {"type": "create_object", "unit": "Launcher", "template": "AmericaVehicleTomahawk", "team": "teamplayer0", "position": [1250.0, 1400.0, 0.0], "angle": 0.0},
            {"type": "named_fire_weapon_following_path", "unit": "Launcher", "path": "MarketPath"},
        ],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "terrain": {"map": "maps/golden oasis/golden oasis.map", "active_boundary": 0},
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "expect": [
            {"tick": 60, "object": 503, "see": "The missile heads for the path's closest waypoint, not its launch spot", "near": [1483, 1581]},
            {"tick": 96, "object": 503, "see": "and nears it over the market", "near": [1597, 1774]},
            {"tick": 120, "object": 502, "see": "The launcher is unharmed", "health": 180.0},
        ],
    }));
}

/// Artillery Barrage 1's SUPERWEAPON_ArtilleryBarrage1 delivers its whole FormationSize of
/// 12 invisible cannons (DeliverPayloadAIUpdate), each dropping its shell on the target
/// circle. DelayDeliveryMax holds each cannon DISABLED_DEFAULT for up to 3 seconds
/// ("his delayed reaction to Fire!"), so the shells land one after another.
#[test]
fn artillery_barrage_shells_the_target() {
    let promote = json!({
        "name": "Promote", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "set_rank_level", "player": "<This Player>", "level": 8}],
        "false_actions": [],
    });
    crate::common::play(json!({
        "map_objects": true,
        "allowed_boundaries": [],
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionChina", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "ChinaCommandCenter", [1250.0, 700.0, 0.0]],
            [902, 2, "AmericaTankCrusader", [1600.0, 1000.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [promote], "groups": []}],
        "messages": [
            [5, 1, {"type": "purchase_science", "science": "SCIENCE_ArtilleryBarrage1"}],
            [11, 1, {"type": "do_special_power_at_location", "power": "SuperweaponArtilleryBarrage", "position": [1600.0, 1000.0, 67.8125], "angle": 0.0, "source": 900}],
        ],
        "expect": [
            {"tick": 450, "object": 902, "see": "The Crusader waits for the cannons", "health": 480},
            {"tick": 455, "object": 902, "see": "The first shell strikes it", "health": 375},
            {"tick": 485, "object": 902, "see": "the late cannons keep firing", "health": 165},
            {"tick": 505, "object": 902, "see": "and they kill it", "dead": true},
        ],
    }));
}

/// GUARDMODE_GUARD_FLYING_UNITS_ONLY scans with PartitionFilterIsFlying
/// (`isUsingAirborneLocomotor`): a MiG parked on its Airfield rolls on its ground
/// taxi locomotor, so a Missile Defender guarding against flyers leaves it alone; once
/// the jet takes off on its flight locomotor he opens fire. (A turreted guard would
/// still shoot it: TurretAI's idle scan uses the ordinary mood target.)
#[test]
fn flying_only_guard_ignores_parked_jets() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "allowed_boundaries": [],
        "objects": [
            [1, "ChinaAirfield", [450.0, 500.0, 43.75]],
            [1, "ChinaPowerPlant", [450.0, 750.0, 41.25]],
            [2, "AmericaInfantryMissileDefender", [560.0, 600.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "ChinaJetMIG", "production_id": 1}],
            [10, 2, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [11, 2, {"type": "do_guard_position", "position": [560.0, 600.0, 40.0], "mode": 2}],
            [900, 1, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [901, 1, {"type": "do_move_to", "position": [700.0, 600.0, 0.0]}],
        ],
        "expect": [
            {"tick": 700, "object": 4, "see": "The MiG rests on its parking space", "unit": "ChinaJetMIG", "near": [395, 480], "within": 2},
            {"tick": 890, "object": 3, "see": "The guarding Missile Defender leaves the parked jet alone", "shots": 0},
            {"tick": 1150, "object": 3, "see": "Taking off, the MiG draws his fire", "min_shots": 1},
        ],
    }));
}

/// SuperweaponNapalmStrike, which only a script grants (SCIENCE_NapalmStrike is not
/// purchasable), from a China Command Center: DeliverPayload sends five MiG Napalm
/// Strikers from the map edge, each firing its NapalmMissileWeapon (FireWeapon) at the
/// spot. The missiles burn the Crusader there and leave fire fields; a Ranger 40 away is
/// spared. The target position carries the terrain height there, as the GUI gives it.
#[test]
fn script_granted_napalm_strike_burns_the_target() {
    let grant = json!({
        "name": "Grant", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "grant_science", "player": "<This Player>", "science": "SCIENCE_NapalmStrike"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 0, "players": [
            {"player": 1, "template": "FactionChina", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "ChinaCommandCenter", [1250, 700, 0.0]],
            [901, 2, "AmericaTankCrusader", [1600, 1000, 0.0]],
            [902, 2, "AmericaInfantryRanger", [1640, 1000, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [grant], "groups": []}],
        "messages": [
            [11, 1, {"type": "do_special_power_at_location", "power": "SuperweaponNapalmStrike", "position": [1600.0, 1000.0, 69.0], "angle": 0.0, "source": 900}],
        ],
        "expect": [
            {"tick": 100, "object": 908, "see": "A MiG flies in from the map edge", "unit": "ChinaJetMIGNapalmStriker", "min_altitude": 90},
            {"tick": 250, "object": 923, "see": "The first missile left a fire field at the spot", "unit": "FireFieldSmall", "near": [1594, 982], "within": 2},
            {"tick": 300, "object": 901, "see": "The missiles burned the Crusader", "health": 175},
            {"tick": 300, "object": 902, "see": "The Ranger 40 away is unhurt", "health": 180},
        ],
        "allowed_boundaries": [],
    }));
}

/// Source-derived (StealthUpgrade, StealthUpdate::allowedToStealth): the Air Force
/// General's Comanche stealth upgrade hides an idle Comanche once its StealthDelay
/// passes. It stays hidden while it flies to attack, as only OBJECT_STATUS_IS_FIRING_WEAPON
/// forbids stealth, and is revealed once its missiles fly.
#[test]
fn stealth_comanche_hides_until_it_fires() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, 1, "AirF_AmericaAirfield", [300, 1000, 40.0]],
            [2, 1, "AirF_AmericaVehicleComanche", [500, 1000, 40.0]],
            [3, 2, "AmericaTankCrusader", [1500, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "AirF_Upgrade_StealthComanche"}],
            [1000, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [1001, 1, {"type": "do_attack_object", "target": 3}],
        ],
        "expect": [
            {"tick": 900, "object": 2, "see": "Before the upgrade the Comanche is in plain sight", "stealthed": false},
            {"tick": 940, "object": 2, "see": "Upgraded, the idle Comanche hides", "stealthed": true},
            {"tick": 1210, "object": 2, "see": "It stays hidden flying in to attack", "state": "AI_ATTACK_OBJECT", "shots": 0, "stealthed": true},
            {"tick": 1250, "object": 2, "see": "Firing reveals it", "shots": 8, "stealthed": false},
            {"tick": 1500, "object": 3, "see": "Its missiles and cannon wear the Crusader down", "health": 176.5},
        ],
    }));
}

/// Source-derived (OCLSpecialPower UpgradeOCL, DeliverPayloadAIUpdate,
/// ParachuteContain): with SCIENCE_TankParadrop2 the Tank General's paradrop uses
/// Tank_SUPERWEAPON_TankParadrop2. A cargo plane from the map edge drops two
/// Battlemasters on large parachutes once it is within PreOpenDistance of the target.
/// They come down short of it, veteran from their VeterancyGainCreate.
#[test]
fn script_granted_tank_paradrop_drops_two_battlemasters() {
    let grant = json!({
        "name": "Grant", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [
            {"type": "grant_science", "player": "<This Player>", "science": "SCIENCE_TankParadrop1"},
            {"type": "grant_science", "player": "<This Player>", "science": "SCIENCE_TankParadrop2"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 0, "players": [
            {"player": 1, "template": "FactionChinaTankGeneral", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "Tank_ChinaCommandCenter", [1250, 700, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [grant], "groups": []}],
        "messages": [
            [11, 1, {"type": "do_special_power_at_location", "power": "Tank_SuperweaponTankParadrop", "position": [1000.0, 1300.0, 0.0], "angle": 0.0, "source": 900}],
        ],
        "expect": [
            {"tick": 150, "object": 905, "see": "A cargo plane carries the two parachuted tanks", "unit": "ChinaJetCargoPlane", "min_altitude": 90},
            {"tick": 150, "object": 907, "see": "one in each large parachute", "unit": "LargeParachute", "inside": 905},
            {"tick": 400, "object": 906, "see": "The first Battlemaster landed short of the target", "unit": "Tank_ChinaTankBattleMaster", "near": [1025, 1175], "within": 3, "level": 1},
            {"tick": 400, "object": 908, "see": "and so did the second", "unit": "Tank_ChinaTankBattleMaster", "near": [1061, 1194], "within": 3},
            {"tick": 400, "object": 907, "see": "Its spent parachute lies dead on the ground", "health": 0},
        ],
        "allowed_boundaries": [],
    }));
}

/// Source-derived (OCLSpecialPower Infa_SuperweaponInfantryParadrop,
/// Infa_SUPERWEAPON_Paradrop1): the Infantry General's command center sends a cargo
/// plane that parachutes five Mini Gunners onto the target as a horde.
#[test]
fn infantry_general_paradrops_five_mini_gunners() {
    let grant = json!({
        "name": "Grant", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [
            {"type": "grant_science", "player": "<This Player>", "science": "Infa_SCIENCE_InfantryParadrop1"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 0, "players": [
            {"player": 1, "template": "FactionChinaInfantryGeneral", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "Infa_ChinaCommandCenter", [1250, 700, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [grant], "groups": []}],
        "messages": [
            [11, 1, {"type": "do_special_power_at_location", "power": "Infa_SuperweaponInfantryParadrop", "position": [1000.0, 1300.0, 0.0], "angle": 0.0, "source": 900}],
        ],
        "expect": [
            {"tick": 150, "object": 905, "see": "A cargo plane carries the paratroopers", "unit": "ChinaJetCargoPlane", "min_altitude": 90},
            {"tick": 150, "object": 907, "see": "each in his own parachute", "unit": "AmericaParachute", "inside": 905},
            {"tick": 500, "object": 906, "see": "The first Mini Gunner landed on the target", "unit": "Infa_ChinaInfantryMiniGunner", "near": [1020, 1310], "within": 3, "bonuses": ["HORDE", "NATIONALISM", "VETERAN"]},
            {"tick": 500, "object": 914, "see": "and so did the fifth", "unit": "Infa_ChinaInfantryMiniGunner", "near": [990, 1333], "within": 3},
            {"tick": 500, "object": 915, "see": "Its spent parachute lies dead on the ground", "health": 0},
        ],
        "allowed_boundaries": [],
    }));
}

/// Source-derived (WeaponBonusUpgrade on RaptorJetMissile, Weapon::computeBonus):
/// Laser Missiles upgrade the Raptor's missiles, whose detonations add their own
/// PLAYER_UPGRADE bonus. The four missiles do 500 to the power plant where the plain
/// sortie (`raptor_sortie`) does 400.
#[test]
fn laser_missiles_strengthen_raptor_missiles() {
    play(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, "AmericaAirfield", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [2, "AmericaPowerPlant", [1100.0, 600.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaLaserMissiles"}],
            [6, 1, {"type": "queue_unit_create", "unit": "AmericaJetRaptor", "production_id": 1}],
            [2200, 1, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [2201, 1, {"type": "do_attack_object", "target": 3}],
        ],
        "expect": [
            {"tick": 2520, "object": 4, "see": "The Raptor spent its four missiles", "shots": 4, "money": 6100},
            {"tick": 2520, "object": 3, "see": "and its laser-guided missiles did 500", "health": 300},
        ],
    }));
}

/// Source-derived (WeaponSetUpgrade on Nuke_ChinaJetMIG): the Nuclear Missile's
/// Tactical Nuke MiG research arms the Nuke General's MiGs with
/// Nuke_NukeMissileWeapon. Their two missiles do 297 to a war factory where the
/// plain Nuke_MiGMissileWeapon does 197.
#[test]
fn tactical_nuke_mig_fires_nuclear_missiles() {
    play(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, 1, "Nuke_ChinaNuclearMissileLauncher", [500.0, 1100.0, 40.0]],
            [2, 1, "Nuke_ChinaAirfield", [450.0, 500.0, 43.75]],
            [3, 1, "ChinaPowerPlant", [800.0, 800.0, 41.25]],
            [4, 1, "ChinaPowerPlant", [800.0, 1100.0, 41.25]],
            [5, 2, "AmericaWarFactory", [1300.0, 600.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_ChinaTacticalNukeMig"}],
            [3, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [5, 1, {"type": "queue_unit_create", "unit": "Nuke_ChinaJetMIG", "production_id": 1}],
            [1400, 1, {"type": "create_selected_group", "new_group": true, "objects": [6]}],
            [1401, 1, {"type": "do_attack_object", "target": 5}],
        ],
        "expect": [
            {"tick": 1800, "object": 6, "see": "The MiG fired both missiles and heads home", "shots": 2, "money": 5600},
            {"tick": 1800, "object": 5, "see": "its tactical nukes did 297", "min_health": 1702.0, "max_health": 1704.0},
        ],
    }));
}

/// Source-derived (SharedSyncedTimer, Player::addNewSharedSpecialPowerTimer): a second
/// Command Center shares the first one's Tank Paradrop countdown, so firing it right
/// after the first drop is refused and only one cargo plane flies.
#[test]
fn command_centers_share_the_paradrop_timer() {
    let grant = json!({
        "name": "Grant", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [
            {"type": "grant_science", "player": "<This Player>", "science": "SCIENCE_TankParadrop1"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 0, "players": [
            {"player": 1, "template": "FactionChinaTankGeneral", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "Tank_ChinaCommandCenter", [1250, 700, 0.0]],
            [901, 1, "Tank_ChinaCommandCenter", [1600, 1100, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [grant], "groups": []}],
        "messages": [
            [11, 1, {"type": "do_special_power_at_location", "power": "Tank_SuperweaponTankParadrop", "position": [1000.0, 1300.0, 0.0], "angle": 0.0, "source": 900}],
            [20, 1, {"type": "do_special_power_at_location", "power": "Tank_SuperweaponTankParadrop", "position": [1100.0, 1300.0, 0.0], "angle": 0.0, "source": 901}],
        ],
        "expect": [
            {"tick": 150, "object": 906, "see": "The first Command Center's cargo plane flies", "unit": "ChinaJetCargoPlane"},
            {"tick": 150, "object": 909, "see": "but the second shares its countdown and sends none", "removed": true},
        ],
        "allowed_boundaries": [],
    }));
}
