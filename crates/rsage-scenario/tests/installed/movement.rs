//! Stock units moving on Tournament Desert: routing, locomotors and crushing.
//! Skips without RSAGE_PROFILE.
use crate::common::play;
use serde_json::json;

/// Ranger 143 walks east to its goal, routing north around two map buildings and a parked
/// taxi; the enemy Ranger 144 turns on it as it passes.
#[test]
fn ranger_move_map() {
    play(json!({
        "map_objects": true,
        "objects": [
            [1, "AmericaInfantryRanger", [1220.0, 1215.0, 12.1875]],
            [2, "AmericaInfantryRanger", [1540.0, 1300.0, 28.75]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [143]}],
            [30, 1, {"type": "do_move_to", "position": [1500.0, 1250.0, 0.0]}],
        ],
        "expect": [
            {"tick": 32, "object": 143, "see": "Ranger 143 starts walking", "state": "AI_MOVE_TO"},
            {"tick": 400, "object": 143, "see": "the route passes north of the buildings", "state": "AI_MOVE_TO", "near": [1379.0, 1305.0], "within": 20},
            {"tick": 580, "object": 143, "see": "Ranger 143 stops at its goal", "state": "AI_IDLE", "near": [1480.5, 1280.5], "within": 2},
            {"tick": 540, "object": 144, "see": "enemy Ranger 144 turns on Ranger 143 as it passes", "state": "AI_ATTACK_OBJECT"},
        ],
    }));
}

/// Three Rangers gather at 1 s, march in columns from 10 s around the cliff band and stop
/// together near (1900, 1600) at about 68 s.
#[test]
fn ranger_group_move() {
    play(json!({
        "objects": [
            [1, "AmericaInfantryRanger", [1010.0, 649.0, 40.0]],
            [1, "AmericaInfantryRanger", [1040.0, 662.0, 40.0]],
            [1, "AmericaInfantryRanger", [1025.0, 690.0, 40.0]],
        ],
        "messages": [
            [30, 1, {"type": "create_selected_group", "new_group": true, "objects": [1, 2, 3]}],
            [30, 1, {"type": "do_move_to", "position": [1025.0, 670.0, 0.0]}],
            [300, 1, {"type": "do_move_to", "position": [1899.0, 1597.0, 0.0]}],
        ],
        "expect": [
            {"tick": 32, "object": 1, "see": "Ranger 1 tightens toward the group", "state": "AI_MOVE_AND_TIGHTEN"},
            {"tick": 32, "object": 2, "see": "Ranger 2 tightens toward the group", "state": "AI_MOVE_AND_TIGHTEN"},
            {"tick": 32, "object": 3, "see": "Ranger 3 holds as the gathering point", "state": "AI_IDLE"},
            {"tick": 302, "object": 1, "see": "the group marches in columns", "state": "AI_FOLLOW_PATH"},
            {"tick": 302, "object": 2, "see": "the group marches in columns", "state": "AI_FOLLOW_PATH"},
            {"tick": 302, "object": 3, "see": "the group marches in columns", "state": "AI_FOLLOW_PATH"},
            {"tick": 1000, "object": 2, "see": "the columns pass the cliff band", "near": [1229.3, 1157.9], "within": 30},
            {"tick": 2043, "object": 1, "see": "Ranger 1 stopped near the goal", "state": "AI_IDLE", "near": [1899, 1597], "within": 40},
            {"tick": 2043, "object": 2, "see": "Ranger 2 stopped near the goal", "state": "AI_IDLE", "near": [1899, 1597], "within": 40},
            {"tick": 2043, "object": 3, "see": "Ranger 3 stopped near the goal", "state": "AI_IDLE", "near": [1899, 1597], "within": 40},
        ],
    }));
}

/// USA dozer 143 backs west from 1 s, then drives east around two map buildings at 5 s.
#[test]
fn dozer_move_map() {
    play(json!({
        "map_objects": true,
        "objects": [
            [1, "AmericaVehicleDozer", [1200.0, 1215.0, 13.4375]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [143]}],
            [30, 1, {"type": "do_move_to", "position": [1150.0, 1215.0, 0.0]}],
            [150, 1, {"type": "do_move_to", "position": [1500.0, 1250.0, 0.0]}],
            [360, 1, {"type": "do_stop"}],
            [450, 1, {"type": "do_move_to", "position": [1500.0, 1250.0, 0.0]}],
        ],
        "expect": [
            {"tick": 32, "object": 143, "see": "dozer backs toward the western goal", "state": "AI_MOVE_TO"},
            {"tick": 361, "object": 143, "see": "dozer obeys stop", "state": "AI_IDLE"},
            {"tick": 452, "object": 143, "see": "dozer resumes toward the eastern goal", "state": "AI_MOVE_TO"},
            {"tick": 1200, "object": 143, "see": "dozer arrives at its eastern goal", "state": "AI_IDLE", "near": [1544.3, 1224.5], "within": 5},
        ],
    }));
}

/// A GLA Combat Bike drives 250 units east.
#[test]
fn combat_bike() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "GLAVehicleCombatBike", [1150, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_move_to", "position": [1400.0, 1000.0, 40.0]}],
        ],
        "expect": [
            {"tick": 60, "object": 1, "see": "The bike accelerates east", "state": "AI_MOVE_TO", "near": [1292.0, 1006.0], "within": 5.0},
            {"tick": 200, "object": 1, "see": "It stops at the ordered point", "state": "AI_IDLE", "near": [1400.0, 1010.0], "within": 5.0},
        ],
    }));
}

/// A USA Sentry Drone (treads with a rear turn pivot) turns left and drives 250 units
/// north.
#[test]
fn sentry_drone_move() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaVehicleSentryDrone", [1150.0, 1000.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_move_to", "position": [1150.0, 1250.0, 40.0]}],
        ],
        "expect": [
            {"tick": 100, "object": 1, "see": "The drone turned north and drives", "state": "AI_MOVE_TO", "near": [1149.0, 1153.0], "within": 5.0},
            {"tick": 200, "object": 1, "see": "It stops at the ordered point", "state": "AI_IDLE", "near": [1150.0, 1260.0], "within": 5.0},
        ],
    }));
}

/// A Crusader drives through a Ranger and crushes it.
#[test]
fn crusader_crush() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaTankCrusader", [1000.0, 1000.0, 40.0]],
            [2, 2, "AmericaInfantryRanger", [1120.0, 932.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [0, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [1, 1, {"type": "do_move_to", "position": [1300.0, 1000.0, 40.0]}],
            [1, 2, {"type": "do_move_to", "position": [1120.0, 1200.0, 40.0]}],
        ],
        "expect": [
            {"tick": 100, "object": 2, "see": "The Ranger walks into the Crusader's path", "health": 180},
            {"tick": 115, "object": 2, "see": "Crushed under the tracks", "dead": true},
        ],
    }));
}
