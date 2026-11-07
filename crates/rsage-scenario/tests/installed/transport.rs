//! Stock transports, garrisons, tunnels and rider changes.
//! Skips without RSAGE_PROFILE.
use crate::common::play;
use serde_json::json;

/// Two Missile Defenders, one wounded, enter an Ambulance that heals them inside and
/// leave it on evacuation.
#[test]
fn ambulance_transport() {
    play(json!({
        "money": [[1, 0]],
        "objects": [
            [1, "AmericaVehicleMedic", [520.0, 560.0, 40.0]],
            [1, "AmericaInfantryMissileDefender", [640.0, 560.0, 40.0]],
            [1, "AmericaInfantryMissileDefender", [650.0, 580.0, 40.0]],
            [1, "AmericaInfantryMissileDefender", [630.0, 540.0, 40.0]],
            [2, "AmericaVehicleHumvee", [780.0, 560.0, 40.0]],
        ],
        "messages": [
            [250, 1, {"type": "create_selected_group", "new_group": true, "objects": [2, 3, 4]}],
            [251, 1, {"type": "enter", "target": 1}],
            [450, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [451, 1, {"type": "evacuate"}],
        ],
        "expect": [
            {"tick": 200, "object": 2, "see": "The survivor is badly wounded", "health": 10, "state": "AI_IDLE"},
            {"tick": 300, "object": 2, "see": "Ordered into the Ambulance, it walks over", "state": "AI_ENTER"},
            {"tick": 390, "object": 4, "see": "The unhurt Missile Defender is inside", "inside": 1},
            {"tick": 410, "object": 2, "see": "The wounded one is inside too and regenerating", "inside": 1, "health": 30.16667},
            {"tick": 440, "object": 2, "see": "25% per second inside", "health": 55.166637},
            {"tick": 452, "object": 2, "see": "Evacuated riders wait for the exit", "state": "AI_EXIT", "inside": 1},
            {"tick": 460, "object": 4, "see": "The first rider (the unhurt one) leaves along an exit path", "state": "AI_FOLLOW_PATH", "inside": 0},
            {"tick": 470, "object": 2, "see": "The wounded rider leaves 8 frames later", "state": "AI_FOLLOW_PATH", "inside": 0},
            {"tick": 600, "object": 2, "see": "Outside, the aura keeps healing", "health": 91.83331, "state": "AI_IDLE"},
        ],
    }));
}

/// Three Rangers garrison a neutral bunker, which turns to their player, kill three enemy
/// Rangers from inside and leave on evacuation, returning it to neutral.
#[test]
fn garrison_bunker() {
    play(json!({
        "money": [[1, 0]],
        "objects": [
            [1000, "CivilianBunker01", [700.0, 560.0, 40.0]],
            [1, "AmericaInfantryRanger", [560.0, 540.0, 40.0]],
            [1, "AmericaInfantryRanger", [565.0, 580.0, 40.0]],
            [1, "AmericaInfantryRanger", [550.0, 560.0, 40.0]],
            [2, "AmericaInfantryRanger", [1000.0, 540.0, 40.0]],
            [2, "AmericaInfantryRanger", [1010.0, 580.0, 40.0]],
            [2, "AmericaInfantryRanger", [1020.0, 560.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2, 3, 4]}],
            [2, 1, {"type": "enter", "target": 1}],
            [300, 2, {"type": "create_selected_group", "new_group": true, "objects": [5, 6, 7]}],
            [301, 2, {"type": "do_attack_move_to", "position": [500.0, 560.0, 0.0]}],
            [1050, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1051, 1, {"type": "evacuate"}],
        ],
        "expect": [
            {"tick": 170, "object": 1, "see": "The first Ranger is inside and the bunker changes owner", "player": 1},
            {"tick": 170, "object": 3, "see": "The first Ranger is inside the bunker", "inside": 1},
            {"tick": 200, "object": 4, "see": "All three Rangers are inside", "inside": 1},
            {"tick": 600, "object": 2, "see": "A rider fires from a garrison point", "inside": 1, "state": "AI_ATTACK_OBJECT", "altitude": 5.2, "min_shots": 1},
            {"tick": 700, "object": 1, "see": "The enemy Rangers shoot at the garrisoned bunker", "health": 1932.5},
            {"tick": 850, "object": 7, "see": "All the enemy Rangers are dead", "dead": true},
            {"tick": 1050, "object": 1, "see": "The bunker is still held by the Rangers", "player": 1},
            {"tick": 1120, "object": 2, "see": "The riders have left the bunker", "inside": 0, "near": [711, 590]},
            {"tick": 1120, "object": 1, "see": "The empty bunker reverts to the neutral player", "player": 1000},
        ],
    }));
}

/// Two Rangers ride a Humvee and kill two enemy Rangers from its fire points; when an
/// enemy Crusader kills the Humvee its riders die with it.
#[test]
fn humvee_passengers() {
    play(json!({
        "money": [[1, 0]],
        "objects": [
            [1, "AmericaVehicleHumvee", [520.0, 560.0, 40.0]],
            [1, "AmericaInfantryRanger", [560.0, 540.0, 40.0]],
            [1, "AmericaInfantryRanger", [565.0, 580.0, 40.0]],
            [2, "AmericaInfantryRanger", [800.0, 560.0, 40.0]],
            [2, "AmericaInfantryRanger", [810.0, 580.0, 40.0]],
            [2, "AmericaTankCrusader", [1100.0, 560.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2, 3]}],
            [2, 1, {"type": "enter", "target": 1}],
            [150, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [151, 1, {"type": "do_move_to", "position": [700.0, 560.0, 0.0]}],
            [500, 2, {"type": "create_selected_group", "new_group": true, "objects": [6]}],
            [501, 2, {"type": "do_attack_object", "target": 1}],
        ],
        "expect": [
            {"tick": 100, "object": 2, "see": "A Ranger rides in the Humvee at a fire point", "inside": 1, "altitude": 9.1},
            {"tick": 300, "object": 2, "see": "The riders shoot enemy Rangers from inside", "inside": 1, "state": "AI_ATTACK_OBJECT", "shots": 3},
            {"tick": 300, "object": 3, "see": "The second rider shoots too", "inside": 1, "shots": 6},
            {"tick": 400, "object": 5, "see": "Both enemy Rangers are dead", "dead": true},
            {"tick": 936, "object": 1, "see": "The Crusader has nearly destroyed the Humvee", "health": 15},
            {"tick": 938, "object": 2, "see": "The Humvee's death kills its riders", "dead": true, "inside": 0},
            {"tick": 1000, "object": 3, "see": "Riders and Humvee are gone", "removed": true},
        ],
    }));
}

/// A Troop Crawler ordered to attack an enemy Ranger drives into range; its Red Guards
/// jump out and fight while wounded ones climb back in.
#[test]
fn troop_crawler_assault() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "ChinaVehicleTroopCrawler", [1150, 800, 40.0]],
            [2, 2, "AmericaInfantryRanger", [1100, 1200, 40.0]],
            [3, 2, "AmericaInfantryRanger", [1180, 1220, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_attack_object", "target": 2}],
        ],
        "expect": [
            {"tick": 100, "object": 4, "see": "The crawler comes loaded with eight Red Guards", "inside": 1},
            {"tick": 300, "object": 4, "see": "In range, the Red Guards jumped out and attack the Ranger", "state": "AI_ATTACK_OBJECT", "inside": 0},
            {"tick": 800, "object": 2, "see": "The Ranger is dead", "removed": true},
            {"tick": 800, "object": 4, "see": "Its target dead, the squad climbed back into the crawler", "inside": 1},
        ],
    }));
}

/// A Rebel walks into one Tunnel Network and comes out of the other.
#[test]
fn tunnel_network() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "GLATunnelNetwork", [800.0, 1000.0, 40.0]],
            [2, 1, "GLATunnelNetwork", [1500.0, 1000.0, 40.0]],
            [3, 1, "GLAInfantryRebel", [800.0, 900.0, 40.0]],
        ],
        "messages": [
            [5, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [6, 1, {"type": "enter", "target": 1}],
            [300, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [301, 1, {"type": "evacuate"}],
        ],
        "expect": [
            {"tick": 250, "object": 3, "see": "The Rebel is inside the tunnel system", "inside": 1},
            {"tick": 450, "object": 3, "see": "It came out of the far tunnel", "near": [1500, 1000], "within": 150, "inside": 0},
        ],
    }));
}

/// A GLA Combat Bike, ridden by its Rebel, drives up to an enemy Ranger and shoots him
/// with the rider's machine gun.
#[test]
fn combat_bike_rider() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "GLAVehicleCombatBike", [1150, 1000, 40.0]],
            [2, 2, "AmericaInfantryRanger", [1150, 1250, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_attack_object", "target": 2}],
            [600, 1, {"type": "evacuate"}],
        ],
        "expect": [
            {"tick": 100, "object": 3, "see": "The bike's Rebel rides inside it", "inside": 1},
            {"tick": 400, "object": 2, "see": "The rider's machine gun killed the Ranger", "dead": true},
            {"tick": 620, "object": 3, "see": "The Rebel got off the bike", "inside": 0},
            {"tick": 700, "object": 1, "see": "The riderless bike toppled", "removed": true},
        ],
    }));
}
