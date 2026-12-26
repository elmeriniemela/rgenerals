//! Stock units moving on Tournament Desert: routing, locomotors and crushing.
//! Skips without the local game data.
use crate::common::play;
use serde_json::json;

/// Ranger 143 walks east to its goal, routing north around two map buildings and a parked
/// taxi.
#[test]
fn ranger_move_map() {
    play(json!({
        "map_objects": true,
        "objects": [
            [1, "AmericaInfantryRanger", [1220.0, 1215.0, 12.1875]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [143]}],
            [30, 1, {"type": "do_move_to", "position": [1500.0, 1250.0, 0.0]}],
        ],
        "expect": [
            {"tick": 32, "object": 143, "see": "Ranger 143 starts walking", "state": "AI_MOVE_TO"},
            {"tick": 700, "object": 143, "see": "It routed around the buildings and stands at its goal", "state": "AI_IDLE", "near": [1480.5, 1280.5], "within": 2},
        ],
    }));
}

/// Source-derived `INFANTRY_MOVES_THROUGH_INFANTRY` (AIPathfind.h): `blockedBy` never
/// lets infantry impede infantry, so a Ranger walks straight through an idle Ranger
/// facing the same way instead of stopping behind it.
#[test]
fn ranger_walks_through_an_idle_ranger() {
    play(json!({
        "objects": [
            [1, 1, "AmericaInfantryRanger", [1000.0, 505.0, 40.0]],
            [2, 1, "AmericaInfantryRanger", [1030.0, 505.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_move_to", "position": [1080.0, 505.0, 0.0]}],
        ],
        "expect": [
            {"tick": 60, "object": 1, "see": "The Ranger is past the idle one", "state": "AI_MOVE_TO", "near": [1037.0, 503.0], "within": 3.0},
            {"tick": 150, "object": 1, "see": "and stands at its goal", "state": "AI_IDLE", "near": [1080.0, 505.0], "within": 6.0},
            {"tick": 150, "object": 2, "see": "The idle Ranger stays idle", "state": "AI_IDLE", "near": [1030.0, 510.0], "within": 3.0},
        ],
    }));
}

/// Source-derived AIGroup::add / groupMoveToPosition: a selected structure without an
/// AI stays in the group but is never told to move, so a Humvee selected with a power
/// plant still drives to the clicked spot (getMinMaxAndCenter counts only members with
/// an AI).
#[test]
fn a_selected_structure_does_not_stop_a_group_move() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaPowerPlant", [1000.0, 1300.0, 40.0]],
            [2, 1, "AmericaVehicleHumvee", [1000.0, 1000.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1, 2]}],
            [1, 1, {"type": "do_move_to", "position": [1300.0, 1000.0, 0.0]}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 300, "object": 2, "see": "The Humvee reached the spot", "state": "AI_IDLE", "near": [1304.0, 1015.0], "within": 3.0},
            {"tick": 300, "object": 1, "see": "The plant stays", "near": [1000.0, 1300.0], "within": 1.0},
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
            {"tick": 2300, "object": 1, "see": "Ranger 1 stopped near the goal", "state": "AI_IDLE", "near": [1899, 1597], "within": 40},
            {"tick": 2300, "object": 2, "see": "Ranger 2 stopped near the goal", "state": "AI_IDLE", "near": [1899, 1597], "within": 40},
            {"tick": 2300, "object": 3, "see": "Ranger 3 stopped near the goal", "state": "AI_IDLE", "near": [1899, 1597], "within": 40},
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
            {"tick": 900, "object": 143, "see": "dozer arrives at its eastern goal", "state": "AI_IDLE", "near": [1544.3, 1224.5], "within": 5},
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
            {"tick": 300, "object": 1, "see": "It stops at the ordered point", "state": "AI_IDLE", "near": [1400.0, 1010.0], "within": 5.0},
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
            {"tick": 300, "object": 1, "see": "It turned north and stops at the ordered point", "state": "AI_IDLE", "near": [1150.0, 1260.0], "within": 5.0},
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
            {"tick": 200, "object": 2, "see": "The Ranger was crushed under the tracks", "dead": true},
        ],
    }));
}

/// A Crusader drives over a parked civilian Camaro. Its CrushDie crushes the end nearest
/// the tank and rolls for the car alarm; the car dies under the tracks.
#[test]
fn crusader_crushes_a_car() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "AmericaTankCrusader", [1000.0, 1000.0, 40.0]],
            [2, 1000, "CarCamaro", [1120.0, 1000.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_move_to", "position": [1300.0, 1000.0, 40.0]}],
        ],
        "expect": [
            {"tick": 200, "object": 2, "see": "The car was crushed under the tracks", "dead": true},
        ],
    }));
}

/// Pathfinder::classifyFence: five chain-link fence pieces block a 137-unit strip from
/// their positions eastward, so a Ranger ordered straight across walks around the west
/// end, and the fence cells' obstacle flags stand.
#[test]
fn ranger_walks_around_a_fence() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "AmericaInfantryRanger", [1010.0, 980.0, 40.0]],
            [2, 1000, "ChainLinkFence01", [950.0, 1050.0, 40.0]],
            [3, 1000, "ChainLinkFence01", [977.35, 1050.0, 40.0]],
            [4, 1000, "ChainLinkFence01", [1004.7, 1050.0, 40.0]],
            [5, 1000, "ChainLinkFence01", [1032.05, 1050.0, 40.0]],
            [6, 1000, "ChainLinkFence01", [1059.4, 1050.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_move_to", "position": [1010.0, 1120.0, 40.0]}],
        ],
        "expect": [
            {"tick": 600, "object": 1, "see": "The Ranger arrived beyond the fence", "state": "AI_IDLE", "near": [1010.0, 1120.0], "within": 12},
        ],
    }));
}

/// crusherGround: a Crusader (CrusherLevel 2) boxed in by chain-link fences is in the
/// same crusher zone as the ground outside, so its path runs through the fence
/// (isObstacleFence cells are valid movement for crushers) and it drives out.
#[test]
fn crusader_drives_out_through_a_fenced_box() {
    play(json!({
        "objects": [
            [1, 1, "AmericaTankCrusader", [1010.0, 980.0, 40.0]],
            [2, 1000, "ChainLinkFence01", [950.00, 1050.0, 40.0]],
            [3, 1000, "ChainLinkFence01", [950.00, 910.0, 40.0]],
            [4, 1000, "ChainLinkFence01", [977.35, 1050.0, 40.0]],
            [5, 1000, "ChainLinkFence01", [977.35, 910.0, 40.0]],
            [6, 1000, "ChainLinkFence01", [1004.70, 1050.0, 40.0]],
            [7, 1000, "ChainLinkFence01", [1004.70, 910.0, 40.0]],
            [8, 1000, "ChainLinkFence01", [1032.05, 1050.0, 40.0]],
            [9, 1000, "ChainLinkFence01", [1032.05, 910.0, 40.0]],
            [10, 1000, "ChainLinkFence01", [1059.40, 1050.0, 40.0]],
            [11, 1000, "ChainLinkFence01", [1059.40, 910.0, 40.0]],
            {"id": 12, "player": 1000, "unit": "ChainLinkFence01", "position": [935.0, 925.00, 40.0], "angle": std::f32::consts::FRAC_PI_2},
            {"id": 13, "player": 1000, "unit": "ChainLinkFence01", "position": [1075.0, 925.00, 40.0], "angle": std::f32::consts::FRAC_PI_2},
            {"id": 14, "player": 1000, "unit": "ChainLinkFence01", "position": [935.0, 952.35, 40.0], "angle": std::f32::consts::FRAC_PI_2},
            {"id": 15, "player": 1000, "unit": "ChainLinkFence01", "position": [1075.0, 952.35, 40.0], "angle": std::f32::consts::FRAC_PI_2},
            {"id": 16, "player": 1000, "unit": "ChainLinkFence01", "position": [935.0, 979.70, 40.0], "angle": std::f32::consts::FRAC_PI_2},
            {"id": 17, "player": 1000, "unit": "ChainLinkFence01", "position": [1075.0, 979.70, 40.0], "angle": std::f32::consts::FRAC_PI_2},
            {"id": 18, "player": 1000, "unit": "ChainLinkFence01", "position": [935.0, 1007.05, 40.0], "angle": std::f32::consts::FRAC_PI_2},
            {"id": 19, "player": 1000, "unit": "ChainLinkFence01", "position": [1075.0, 1007.05, 40.0], "angle": std::f32::consts::FRAC_PI_2},
            {"id": 20, "player": 1000, "unit": "ChainLinkFence01", "position": [935.0, 1034.40, 40.0], "angle": std::f32::consts::FRAC_PI_2},
            {"id": 21, "player": 1000, "unit": "ChainLinkFence01", "position": [1075.0, 1034.40, 40.0], "angle": std::f32::consts::FRAC_PI_2},
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_move_to", "position": [1010.0, 1150.0, 40.0]}],
        ],
        "expect": [
            {"tick": 600, "object": 1, "see": "The Crusader drove out through the fence", "state": "AI_IDLE", "near": [1015.0, 1164.0], "within": 2},
        ],
    }));
}

/// moveAllies: a wall of idle Humvees is cheaper to cross than to drive around, so the
/// dozer's path runs through the one at (1150, 700), which moves out of the way
/// (aiMoveAwayFromUnit's temporary AI_MOVE_OUT_OF_THE_WAY; its machine stays idle) and in
/// turn moves its neighbour off its own path; the dozer drives through.
#[test]
fn dozer_moves_allies_off_its_path() {
    play(json!({
        "objects": [
            [1, "AmericaVehicleDozer", [1000.0, 700.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1150.0, 500.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1150.0, 525.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1150.0, 550.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1150.0, 575.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1150.0, 600.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1150.0, 625.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1150.0, 650.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1150.0, 675.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1150.0, 700.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1150.0, 725.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1150.0, 750.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1150.0, 775.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1150.0, 800.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1150.0, 825.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1150.0, 850.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1150.0, 875.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1150.0, 900.0, 40.0]],
        ],
        "messages": [
            [30, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [31, 1, {"type": "do_move_to", "position": [1400.0, 700.0, 0.0]}],
        ],
        "expect": [
            {"tick": 100, "object": 10, "see": "The Humvee on the dozer's path stepped aside", "state": "AI_IDLE", "near": [1185.0, 734.0]},
            {"tick": 100, "object": 11, "see": "Its neighbour made way for it", "near": [1124.0, 735.0]},
            {"tick": 100, "object": 9, "see": "The rest of the wall stays", "near": [1155.0, 675.0], "within": 1},
            {"tick": 600, "object": 1, "see": "The dozer drove through to its goal", "state": "AI_IDLE", "near": [1404.0, 715.0], "within": 2},
        ],
    }));
}

/// processCollision's idle branch: two Rangers and two Humvees placed on top of each
/// other touch on the first frame; each idle unit is ordered to the closest free spot
/// (adjustToPossibleDestination), so one of each pair stays and the other steps clear.
#[test]
fn stacked_units_spread_out() {
    play(json!({
        "objects": [
            [1, "AmericaInfantryRanger", [1000.0, 700.0, 40.0]],
            [1, "AmericaInfantryRanger", [1001.0, 700.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1100.0, 700.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1102.0, 702.0, 40.0]],
        ],
        "expect": [
            {"tick": 2, "object": 1, "see": "The touching Rangers are both ordered to a free spot", "state": "AI_MOVE_TO"},
            {"tick": 2, "object": 2, "see": "(the second one)", "state": "AI_MOVE_TO"},
            {"tick": 2, "object": 4, "see": "So are the Humvees", "state": "AI_MOVE_TO"},
            {"tick": 60, "object": 1, "see": "One Ranger walked clear", "state": "AI_IDLE", "near": [1020.0, 691.0]},
            {"tick": 60, "object": 2, "see": "The other kept its cell", "state": "AI_IDLE", "near": [1000.0, 700.0], "within": 1},
            {"tick": 60, "object": 3, "see": "One Humvee stays", "state": "AI_IDLE", "near": [1105.0, 705.0], "within": 1},
            {"tick": 60, "object": 4, "see": "The other drove clear", "state": "AI_IDLE", "near": [1134.0, 685.0]},
        ],
    }));
}

/// WanderAIUpdate: a burning soldier never stands still. Each time it is idle it walks
/// 5 to 50 units further along both axes, so it staggers north-east until it dies about
/// four seconds later.
#[test]
fn flaming_infantry_wanders() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, "FlamingInfantry", [600.0, 500.0, 0.0]],
        ],
        "expect": [
            {"tick": 2, "object": 1, "see": "It sets off at once", "state": "AI_MOVE_TO"},
            {"tick": 60, "object": 1, "see": "After its first leg it picked a second one", "state": "AI_MOVE_TO"},
            {"tick": 90, "object": 1, "see": "Still wandering", "state": "AI_MOVE_TO"},
            {"tick": 120, "object": 1, "see": "It has burned to death", "dead": true},
        ],
    }));
}

/// TerrainLogic bridges and PathfindLayer: on Winding River a Humvee ordered across
/// the river drives up onto the KandaharBridge deck, rides its layer about 48 above
/// the riverbed and comes down on the far bank.
#[test]
fn humvee_crosses_a_road_bridge() {
    play(json!({
        "terrain": {"map": "maps/winding river/winding river.map", "active_boundary": 0},
        "objects": [
            [1, "AmericaVehicleHumvee", [2320.0, 482.0, 0.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_move_to", "position": [1740.0, 478.0, 0.0]}],
        ],
        "expect": [
            {"tick": 2, "object": 1, "see": "The Humvee sets off west toward the river", "state": "AI_MOVE_TO"},
            {"tick": 150, "object": 1, "see": "Mid-river it rides the bridge deck, not the riverbed", "near": [2060.0, 485.0], "min_altitude": 30},
            {"tick": 200, "object": 1, "see": "It follows the deck's slope down toward the west end", "near": [1960.0, 485.0], "min_altitude": 20},
            {"tick": 600, "object": 1, "see": "It came down on the far bank at its goal", "state": "AI_IDLE", "near": [1746.0, 485.0], "within": 5},
        ],
    }));
}

/// Pathfinder::findGroundPath changes layers at bridge entry cells: three Rangers
/// ordered across Winding River march in columns over the KandaharBridge deck and
/// stop together on the far bank.
#[test]
fn rangers_march_in_columns_over_a_road_bridge() {
    play(json!({
        "terrain": {"map": "maps/winding river/winding river.map", "active_boundary": 0},
        "objects": [
            [1, "AmericaInfantryRanger", [2320.0, 470.0, 0.0]],
            [1, "AmericaInfantryRanger", [2330.0, 485.0, 0.0]],
            [1, "AmericaInfantryRanger", [2320.0, 500.0, 0.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1, 2, 3]}],
            [1, 1, {"type": "do_move_to", "position": [1740.0, 478.0, 0.0]}],
        ],
        "expect": [
            {"tick": 3, "object": 1, "see": "the group marches in columns", "state": "AI_FOLLOW_PATH"},
            {"tick": 3, "object": 2, "see": "the group marches in columns", "state": "AI_FOLLOW_PATH"},
            {"tick": 3, "object": 3, "see": "the group marches in columns", "state": "AI_FOLLOW_PATH"},
            {"tick": 400, "object": 2, "see": "Mid-river it walks on the bridge deck", "near": [2072.0, 487.0], "within": 10, "min_altitude": 30},
            {"tick": 900, "object": 1, "see": "Ranger 1 stopped on the far bank", "state": "AI_IDLE", "near": [1740.0, 478.0], "within": 40},
            {"tick": 900, "object": 2, "see": "Ranger 2 stopped on the far bank", "state": "AI_IDLE", "near": [1740.0, 478.0], "within": 40},
            {"tick": 900, "object": 3, "see": "Ranger 3 stopped on the far bank", "state": "AI_IDLE", "near": [1740.0, 478.0], "within": 40},
        ],
    }));
}

/// GameLogic::startNewGame sets each map object's layer from
/// getLayerForDestination: a Humvee placed on Winding River's KandaharBridge deck
/// starts on the deck instead of dropping to the riverbed, and drives off its end.
#[test]
fn humvee_placed_on_a_bridge_starts_on_its_deck() {
    play(json!({
        "terrain": {"map": "maps/winding river/winding river.map", "active_boundary": 0},
        "objects": [
            [1, "AmericaVehicleHumvee", [2060.0, 485.0, 60.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [100, 1, {"type": "do_move_to", "position": [1740.0, 478.0, 0.0]}],
        ],
        "expect": [
            {"tick": 60, "object": 1, "see": "It settles on the deck", "near": [2065.0, 485.0], "min_altitude": 30},
            {"tick": 400, "object": 1, "see": "It drove off the bridge's west end", "state": "AI_IDLE", "near": [1746.0, 485.0], "within": 5},
        ],
    }));
}

/// Pathfinder::findAttackPath starts on the attacker's layer: a Humvee parked on the
/// KandaharBridge deck, ordered to attack a power plant out of range on the west
/// bank, searches from the deck and drives down off the bridge to shoot it.
#[test]
fn humvee_on_a_bridge_paths_to_its_attack_target() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "terrain": {"map": "maps/winding river/winding river.map", "active_boundary": 0},
        "objects": [
            [1, 1, "AmericaVehicleHumvee", [2320.0, 482.0, 0.0]],
            [2, 2, "AmericaPowerPlant", [1650.0, 485.0, 0.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_move_to", "position": [2060.0, 485.0, 60.0]}],
            [300, 1, {"type": "do_attack_object", "target": 2}],
        ],
        "expect": [
            {"tick": 299, "object": 1, "see": "Parked on the bridge deck", "state": "AI_IDLE", "near": [2066.0, 495.0], "within": 2, "min_altitude": 30},
            {"tick": 900, "object": 1, "see": "It drove off the bridge and is shooting the plant", "min_shots": 1},
        ],
    }));
}

/// GameLogic creates Killing Fields' landmark bridges first, on the neutral team, and
/// TerrainLogic::addLandmarkBridgeToLogic turns each object's box into a bridge
/// layer: a Humvee crosses the river on the deck 70 above the water.
#[test]
fn humvee_crosses_a_landmark_bridge() {
    play(json!({
        "map_objects": true,
        "terrain": {"map": "maps/killing fields/killing fields.map", "active_boundary": 0},
        "objects": [
            [5000, 1, "AmericaVehicleHumvee", [209.0, 1890.0, 0.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [5000]}],
            [1, 1, {"type": "do_move_to", "position": [206.0, 2400.0, 0.0]}],
        ],
        "expect": [
            {"tick": 150, "object": 5000, "see": "Over the river it drives on the bridge deck", "near": [205.0, 2162.0], "min_altitude": 40},
            {"tick": 300, "object": 5000, "see": "It reached the far bank", "state": "AI_IDLE", "near": [205.0, 2414.0], "within": 5},
        ],
    }));
}

/// Bridge::Bridge(Object*) and BridgeBehavior: Killing Fields' train bridge gets its
/// four Roads.ini towers at the deck corners. A Crusader's shell splashes the
/// unattackable span to rubble: it dies and stays, while its ImmortalBody towers
/// survive the kill it passes on.
#[test]
fn landmark_bridge_towers_outlast_the_destroyed_span() {
    play(json!({
        "map_objects": true,
        "terrain": {"map": "maps/killing fields/killing fields.map", "active_boundary": 0},
        "objects": [
            [5000, 1, "AmericaTankCrusader", [470.0, 1560.0, 0.0]],
        ],
        "initial_health": [[1, 1]],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [5000]}],
            [1, 1, {"type": "do_force_attack_ground", "position": [600.0, 1775.0, 82.0]}],
        ],
        "expect": [
            {"tick": 1, "object": 5001, "see": "A tower stands outside the from-left corner", "unit": "BridgeTowerConcreteLeft01", "near": [512.7, 1669.2], "within": 1},
            {"tick": 1, "object": 5004, "see": "and one outside the to-right corner", "unit": "BridgeTowerConcreteRight02", "near": [752.5, 1992.6], "within": 1},
            {"tick": 1, "object": 1, "see": "The bridge stands", "dead": false},
            {"tick": 400, "object": 1, "see": "The shell's splash destroyed the span", "dead": true, "removed": false},
            {"tick": 400, "object": 5001, "see": "Its towers are immortal", "dead": false, "health": 1},
        ],
    }));
}

/// Waypoint mode (MSG_ADD_WAYPOINT, privateFollowPathAppend): the idle Ranger follows a
/// one-point path to the first click, the later clicks join the path it is walking, and
/// it visits each corner in turn.
#[test]
fn ranger_follows_queued_waypoints() {
    play(json!({
        "objects": [
            [1, "AmericaInfantryRanger", [1010.0, 649.0, 40.0]],
        ],
        "messages": [
            [30, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [30, 1, {"type": "add_waypoint", "position": [1150.0, 650.0, 0.0]}],
            [40, 1, {"type": "add_waypoint", "position": [1150.0, 800.0, 0.0]}],
            [50, 1, {"type": "add_waypoint", "position": [1010.0, 800.0, 0.0]}],
        ],
        "expect": [
            {"tick": 32, "object": 1, "see": "Ranger 1 follows its waypoint path", "state": "AI_FOLLOW_PATH"},
            {"tick": 250, "object": 1, "see": "It turns north at the first corner", "state": "AI_FOLLOW_PATH", "near": [1150.0, 662.0]},
            {"tick": 450, "object": 1, "see": "then west at the second", "state": "AI_FOLLOW_PATH", "near": [1150.0, 795.0]},
            {"tick": 700, "object": 1, "see": "and stops at the last waypoint", "state": "AI_IDLE", "near": [1011.0, 811.0], "within": 2},
        ],
    }));
}

/// getTreatAsAircraftForLocoDistToGoal: a Humvee following its War Factory's exit path
/// keeps the extra path distance of its first leg (AIFollowPathState::update never
/// clears it), so it judges the rally point behind the factory by its direct distance
/// and stops as it arrives instead of circling to hit the point exactly.
#[test]
fn humvee_turns_at_the_war_factory_exit_point() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, "AmericaWarFactory", [450.0, 500.0, 43.75]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "set_rally_point", "object": 1, "position": [450.0, 380.0, 0.0]}],
            [2, 1, {"type": "queue_unit_create", "unit": "AmericaVehicleHumvee", "production_id": 1}],
        ],
        "expect": [
            {"tick": 790, "object": 2, "see": "The Humvee swings round the factory to its rally point", "state": "AI_FOLLOW_EXITPRODUCTION_PATH", "near": [471.0, 398.0]},
            {"tick": 800, "object": 2, "see": "and stops on arrival", "state": "AI_IDLE", "near": [454.0, 384.0], "within": 2},
        ],
    }));
}

/// MSG_DO_GUARD_OBJECT (privateGuardObject): a Ranger guarding a Humvee returns to it
/// each time the Humvee moves more than two cells away.
#[test]
fn ranger_guards_a_moving_humvee() {
    play(json!({
        "objects": [
            [1, "AmericaInfantryRanger", [1010.0, 649.0, 40.0]],
            [1, "AmericaVehicleHumvee", [1050.0, 649.0, 40.0]],
        ],
        "messages": [
            [30, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [30, 1, {"type": "do_guard_object", "target": 2, "mode": 0}],
            [60, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [60, 1, {"type": "do_move_to", "position": [1050.0, 850.0, 0.0]}],
        ],
        "expect": [
            {"tick": 32, "object": 1, "see": "Ranger 1 guards the Humvee", "state": "AI_GUARD"},
            {"tick": 1200, "object": 2, "see": "The Humvee parked to the north", "state": "AI_IDLE", "near": [1050.0, 850.0], "within": 20},
            {"tick": 1200, "object": 1, "see": "The Ranger followed and still guards it", "state": "AI_GUARD", "near": [1050.0, 850.0], "within": 40},
        ],
    }));
}

/// MSG_DO_SCATTER (AIGroup::groupScatter, X): each Ranger walks four bounding radii
/// straight away from the group's center, the farthest first, and stops there.
#[test]
fn rangers_scatter_from_their_center() {
    play(json!({
        "objects": [
            [1, "AmericaInfantryRanger", [1000.0, 700.0, 40.0]],
            [1, "AmericaInfantryRanger", [1030.0, 700.0, 40.0]],
            [1, "AmericaInfantryRanger", [1015.0, 730.0, 40.0]],
        ],
        "messages": [
            [30, 1, {"type": "create_selected_group", "new_group": true, "objects": [1, 2, 3]}],
            [30, 1, {"type": "do_scatter"}],
        ],
        "expect": [
            {"tick": 32, "object": 1, "see": "Every Ranger moves off", "state": "AI_MOVE_TO"},
            {"tick": 32, "object": 2, "see": "(the second)", "state": "AI_MOVE_TO"},
            {"tick": 32, "object": 3, "see": "(the third)", "state": "AI_MOVE_TO"},
            {"tick": 200, "object": 1, "see": "Ranger 1 stopped to the south-west", "state": "AI_IDLE", "near": [980.0, 690.0], "within": 3},
            {"tick": 200, "object": 2, "see": "Ranger 2 to the south-east", "state": "AI_IDLE", "near": [1050.0, 681.0], "within": 3},
            {"tick": 200, "object": 3, "see": "Ranger 3 north, on the free spot its destination adjusted to", "state": "AI_IDLE", "near": [1030.0, 760.0], "within": 3},
        ],
    }));
}

/// MSG_CREATE_FORMATION (Ctrl+F) and friend_moveFormationToPos: the formation keeps
/// each member's offset from its center. On open ground the group's path has no
/// node six cells clear of both ends, so each Ranger walks straight to the path's
/// end plus its offset instead of marching in columns. A second Ctrl+F breaks the
/// formation up, so the move back marches in columns again.
#[test]
fn rangers_move_in_formation() {
    play(json!({
        "objects": [
            [1, "AmericaInfantryRanger", [1010.0, 649.0, 40.0]],
            [1, "AmericaInfantryRanger", [1060.0, 649.0, 40.0]],
            [1, "AmericaInfantryRanger", [1035.0, 690.0, 40.0]],
        ],
        "messages": [
            [30, 1, {"type": "create_selected_group", "new_group": true, "objects": [1, 2, 3]}],
            [30, 1, {"type": "create_formation"}],
            [31, 1, {"type": "do_move_to", "position": [1400.0, 700.0, 0.0]}],
            [900, 1, {"type": "create_formation"}],
            [901, 1, {"type": "do_move_to", "position": [1035.0, 662.0, 0.0]}],
        ],
        "expect": [
            {"tick": 33, "object": 1, "see": "Ranger 1 walks straight to its spot", "state": "AI_MOVE_TO"},
            {"tick": 33, "object": 3, "see": "and so does the front Ranger", "state": "AI_MOVE_TO"},
            {"tick": 880, "object": 1, "see": "Ranger 1 keeps its place at the back left", "state": "AI_IDLE", "near": [1370.0, 690.0], "within": 3},
            {"tick": 880, "object": 2, "see": "Ranger 2 at the back right", "state": "AI_IDLE", "near": [1420.0, 690.0], "within": 3},
            {"tick": 880, "object": 3, "see": "Ranger 3 in front", "state": "AI_IDLE", "near": [1400.0, 730.0], "within": 3},
            {"tick": 903, "object": 1, "see": "Out of formation the group marches in columns", "state": "AI_FOLLOW_PATH"},
        ],
    }));
}

/// RailroadBehavior: Alpine Assault's locomotive takes the waypoint loop nearest it,
/// builds its CarriageTemplateName train behind it and accelerates to SpeedMax. Each
/// carriage keeps two major radii behind its puller's hitch, and the engine kills a
/// Ranger standing on the rails.
#[test]
fn alpine_train_runs_its_loop_and_kills_on_the_rails() {
    play(json!({
        "map_objects": true,
        "terrain": {"map": "maps/alpine assault/alpine assault.map", "active_boundary": 0},
        "objects": [
            [9000, 1, "AmericaInfantryRanger", [2210.0, 1097.0, 0.0]],
        ],
        "expect": [
            {"tick": 2, "object": 9005, "see": "The engine built its first coal car", "unit": "TrainCoal"},
            {"tick": 2, "object": 9016, "see": "and the last of its twelve carriages", "unit": "TrainCabUngarrisonable"},
            {"tick": 150, "object": 9, "see": "The engine runs the loop west of the start", "near": [-459.0, 1574.0], "within": 10},
            {"tick": 450, "object": 9005, "see": "Its coal car follows a car length behind", "near": [298.0, 2328.0], "within": 10},
            {"tick": 1510, "object": 9000, "see": "The Ranger on the rails was run over", "dead": true},
            {"tick": 1200, "object": 9, "see": "The engine reached the east side", "near": [2648.0, 1937.0], "within": 10},
            {"tick": 1200, "object": 9016, "see": "with its cab trailing behind", "near": [2406.0, 2562.0], "within": 10},
        ],
    }));
}

/// AIData.ini's EnableRepulsors on El Scorcho's civilians: ObjectRepulsorHelper,
/// AI::findClosestRepulsor and AIMoveAwayFromRepulsorsState. An idle civilian runs
/// from an enemy Ranger in its vision range on Pathfinder::findSafePath's path, then
/// AIWanderInPlaceState keeps it milling about. A neutral civilian runs once its
/// neighbour is shot (the damaged one turns REPULSOR); the victim itself stays.
#[test]
fn civilians_run_from_repulsors() {
    play(json!({
        "map_objects": true,
        "terrain": {"map": "maps/el scorcho/el scorcho.map", "active_boundary": 0},
        "objects": [
            [5000, 2, "GenericMale01", [1600.0, 1850.0, 0.0]],
            [5001, 1, "AmericaInfantryRanger", [1480.0, 1850.0, 0.0]],
            [5002, 1000, "GenericMale01", [1600.0, 2150.0, 0.0]],
            [5003, 1000, "GenericFemale01", [1640.0, 2150.0, 0.0]],
            [5004, 1, "AmericaInfantryRanger", [1600.0, 2240.0, 0.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [5004]}],
            [1, 1, {"type": "do_force_attack_object", "target": 5002}],
        ],
        "expect": [
            {"tick": 30, "object": 5000, "see": "The civilian runs from the enemy Ranger", "state": "AI_MOVE_AWAY_FROM_REPULSORS", "near": [1626.0, 1847.0]},
            {"tick": 300, "object": 5000, "see": "Out of range it wanders in place", "state": "AI_WANDER_IN_PLACE", "near": [1777.0, 1875.0]},
            {"tick": 60, "object": 5003, "see": "Its neutral neighbour is not scared yet", "state": "AI_IDLE", "near": [1645.0, 2155.0], "within": 1},
            {"tick": 60, "object": 5002, "see": "The shot civilian stays", "state": "AI_IDLE", "health": 20.0},
            {"tick": 120, "object": 5003, "see": "The wounded civilian scares its neighbour away", "state": "AI_MOVE_AWAY_FROM_REPULSORS", "near": [1656.0, 2180.0]},
        ],
    }));
}

/// TEAM_WANDER (doTeamWander, AIWanderState), as Golden Oasis's CivieWander script
/// uses it on MarketPath: a civilian on player 1's team takes SET_WANDER, joins the
/// path at its closest waypoint and strolls along it, its random offset redrawn at
/// each waypoint.
#[test]
fn team_wanders_along_a_waypoint_path() {
    let script = json!({
        "name": "Wander", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "team_wander", "team": "teamplayer0", "path": "MarketPath"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "terrain": {"map": "maps/golden oasis/golden oasis.map", "active_boundary": 0},
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [5000, 1, "GenericMale01", [1600.0, 1700.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "expect": [
            {"tick": 30, "object": 5000, "see": "The civilian sets off along the path", "state": "AI_WANDER", "near": [1601.0, 1708.0]},
            {"tick": 900, "object": 5000, "see": "It is still strolling the market path", "state": "AI_WANDER", "near": [1681.0, 1942.0]},
        ],
    }));
}

/// GarrisonContain's MobileGarrison (moveObjectsWithMe): Alpine Assault's slow
/// garrisonable engine keeps the Ranger inside at its own position as it runs along
/// the rails (on the map: off it no partition cell is clear, so a human player's order
/// to enter fails, `isObjectShroudedForAction`).
#[test]
fn mobile_garrison_carries_its_riders_along_the_rails() {
    play(json!({
        "map_objects": true,
        "terrain": {"map": "maps/alpine assault/alpine assault.map", "active_boundary": 0},
        "objects": [
            [9000, 1, "TrainEngineVerySlow", [2210.0, 1097.0, 0.0]],
            [9001, 1, "AmericaInfantryRanger", [2210.0, 1180.0, 0.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [9001]}],
            [2, 1, {"type": "enter", "target": 9000}],
        ],
        "expect": [
            {"tick": 300, "object": 9001, "see": "The Ranger caught the slow engine and garrisoned it", "inside": 9000, "near": [2211.0, 1086.0]},
            {"tick": 1000, "object": 9000, "see": "The engine rolls on up the rails onto the bridge", "near": [2227.0, 911.0]},
            {"tick": 1000, "object": 9001, "see": "and carries the Ranger with it", "inside": 9000, "near": [2227.0, 911.0]},
        ],
    }));
}

/// CommandXlat's move hint (`isQuickPathAvailable`, clientSafeQuickDoesPathExistForUI):
/// on Tournament Desert a Crusader can reach open ground but not a cliff cell, where
/// the game client shows the invalid cursor; Colonel Burton, with his cliff locomotor, can
/// climb there.
#[test]
fn move_hint_refuses_cliffs_to_ground_units() {
    let Some(vfs) = crate::common::vfs() else {
        return;
    };
    let object = |id: u32, unit: &str, at: [f32; 3]| {
        json!({"id": id, "player": 1, "unit": unit, "position": at,
            "module_tags": null,
            "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
    };
    let load = |objects: Vec<serde_json::Value>| {
        let scenario = json!({
            "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
            "seed": 1, "tick_limit": 1,
            "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
            "objects": objects, "messages": [],
        });
        let mut world = rgenerals_scenario::load_value(vfs, scenario)
            .unwrap()
            .initial;
        world.step(|_| {});
        world
    };
    // A cliff cell deep inside a cliff, with open ground 60 to its west.
    let world = load(vec![object(
        1,
        "AmericaTankCrusader",
        [1300.0, 760.0, 40.0],
    )]);
    let finder = world.core().pathfinder().unwrap();
    let cliff_at = |x: f32, y: f32| finder.terrain().sample(x, y).is_ok_and(|s| s.cliff);
    let cliff = (30..200)
        .flat_map(|i| (30..260).map(move |j| [i as f32 * 10.0 + 5.0, j as f32 * 10.0 + 5.0, 0.0]))
        .find(|p| {
            [
                [0.0, 0.0],
                [10.0, 0.0],
                [-10.0, 0.0],
                [0.0, 10.0],
                [0.0, -10.0],
            ]
            .iter()
            .all(|d| cliff_at(p[0] + d[0], p[1] + d[1]))
                && (40..=80)
                    .step_by(10)
                    .all(|d| !cliff_at(p[0] - d as f32, p[1]))
        })
        .expect("Tournament Desert has cliffs");
    let ground = [cliff[0] - 60.0, cliff[1], 40.0];
    let world = load(vec![
        object(1, "AmericaTankCrusader", ground),
        object(
            2,
            "AmericaInfantryColonelBurton",
            [ground[0], ground[1] + 10.0, 40.0],
        ),
    ]);
    let core = world.core();
    assert_eq!(
        core.shroud_status(1, [cliff[0], cliff[1]]),
        Some(rgenerals_sim::shroud::Status::Clear)
    );
    assert!(core.move_hint_reachable(1, &[1], [ground[0] - 20.0, ground[1], 0.0]));
    assert!(!core.move_hint_reachable(1, &[1], cliff), "{cliff:?}");
    assert!(core.move_hint_reachable(1, &[2], cliff), "{cliff:?}");
    assert!(core.move_hint_reachable(1, &[1, 2], cliff), "{cliff:?}");
}

/// GameData's GroupMoveClickToGatherAreaFactor (0.5): a player's group move tightens
/// the group only when the click lands in the middle half of the box around its
/// members (AIGroup::groupMoveToPosition's ScaleRect2D). A click inside the box but
/// near its edge moves the Rangers normally.
#[test]
fn group_gathers_only_on_a_click_near_its_middle() {
    play(json!({
        "objects": [
            [1, "AmericaInfantryRanger", [1000.0, 650.0, 40.0]],
            [1, "AmericaInfantryRanger", [1100.0, 650.0, 40.0]],
            [1, "AmericaInfantryRanger", [1000.0, 750.0, 40.0]],
            [1, "AmericaInfantryRanger", [1100.0, 750.0, 40.0]],
        ],
        "messages": [
            [30, 1, {"type": "create_selected_group", "new_group": true, "objects": [1, 2, 3, 4]}],
            [30, 1, {"type": "do_move_to", "position": [1090.0, 700.0, 0.0]}],
        ],
        "expect": [
            {"tick": 32, "object": 1, "see": "Ranger 1 moves without tightening", "state": "AI_MOVE_TO"},
            {"tick": 32, "object": 2, "see": "Ranger 2 moves without tightening", "state": "AI_MOVE_TO"},
            {"tick": 32, "object": 3, "see": "Ranger 3 moves without tightening", "state": "AI_MOVE_TO"},
            {"tick": 32, "object": 4, "see": "Ranger 4 moves without tightening", "state": "AI_MOVE_TO"},
        ],
    }));
}

/// Locomotor::moveTowardsPositionHover: a HOVER locomotor flags OVER_WATER while it
/// moves where TerrainLogic::isUnderwater, here a Chinook crossing Winding River's
/// river beside the KandaharBridge, and clears it over the far bank.
#[test]
fn chinook_flags_over_water_across_a_river() {
    let Some(vfs) = crate::common::vfs() else {
        return;
    };
    let scenario = json!({
        "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "seed": 1, "tick_limit": 900,
        "terrain": {"map": "maps/winding river/winding river.map", "active_boundary": 0},
        "objects": [{"id": 1, "player": 1, "unit": "AmericaVehicleChinook",
            "position": [2320.0, 482.0, 0.0], "module_tags": null,
            "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}}],
        "messages": [
            {"tick": 0, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
            {"tick": 1, "player": 1, "message": {"type": "do_move_to", "position": [1740.0, 478.0, 0.0]}},
        ],
    });
    let mut world = rgenerals_scenario::load_value(vfs, scenario)
        .unwrap()
        .initial;
    let mut crossed = false;
    while world.tick() < 900 {
        world.step(|_| {});
        crossed |= world.core().object(1).unwrap().conditions.over_water;
    }
    let o = world.core().object(1).unwrap();
    assert!(crossed, "OVER_WATER over the river");
    assert!(!o.conditions.over_water, "cleared over the far bank");
    assert!((o.position[0] - 1740.0).abs() < 30.0, "{:?}", o.position);
}

/// AnimationSteeringUpdate: a Combat Cycle turning left leans in (CENTER_TO_LEFT),
/// holds the lean through its MinTransitionTime, rights itself through
/// LEFT_TO_CENTER after the turn and clears the condition riding straight.
#[test]
fn combat_cycle_leans_into_a_turn() {
    play(json!({
        "objects": [[1, 1, "GLAVehicleCombatBike", [400.0, 500.0, 40.0]]],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_move_to", "position": [400.0, 900.0, 40.0]}],
        ],
        "expect": [
            {"tick": 20, "object": 1, "see": "The cycle leans into its left turn", "flags": ["CENTER_TO_LEFT"]},
            {"tick": 40, "object": 1, "see": "Out of the turn it rights itself", "flags": ["LEFT_TO_CENTER"]},
            {"tick": 60, "object": 1, "see": "Riding straight it is upright", "flags": []},
        ],
    }));
}

/// Player 2's dozer leaves its Command Center's UnitCreatePoint, inside the building's
/// footprint, for a goal behind it. moveTowardsPositionWheels' turn projection only
/// checks validMovementTerrain, which accepts structure cells, so the dozer backs out in a
/// three-point turn instead of pivoting on the spot (where it could lock up facing away).
#[test]
fn dozer_backs_out_of_its_command_center() {
    let scripts = [json!({
        "name": "Place", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]], "false_actions": [], "actions": [
            {"type": "create_object", "unit": "U1", "template": "AmericaParticleCannonUplink",
                "team": "teamplayer1", "position": [1147.0, 2124.0, 0.0], "angle": 5.497787},
            {"type": "create_object", "unit": "P1", "template": "AmericaPatriotBattery",
                "team": "teamplayer1", "position": [1099.0, 2203.0, 0.0], "angle": 0.79},
            {"type": "create_object", "unit": "Dozer", "template": "AmericaVehicleDozer",
                "team": "teamplayer1", "position": [1048.283, 2090.6682, 0.0], "angle": 3.926991},
        ],
    })];
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [[900, 1, "AmericaPowerPlant", [1250.0, 900.0, 0.0]]],
        "scripts": [{"player": 2, "difficulty": "normal", "scripts": scripts, "groups": []}],
        "messages": [
            [1, 2, {"type": "create_selected_group", "new_group": true, "objects": [907]}],
            [1, 2, {"type": "do_move_to", "position": [1349.75, 2511.87, 0.0]}],
        ],
        "expect": [
            {"tick": 1, "object": 903, "see": "Player 2's Command Center faces 225", "unit": "AmericaCommandCenter", "near": [1011, 2103], "facing": 225},
            {"tick": 30, "object": 907, "see": "The dozer backs out through the footprint", "state": "AI_MOVE_TO", "near": [1053, 2099], "within": 1, "facing": 201},
            {"tick": 100, "object": 907, "see": "then drives forward north past the building", "near": [1038, 2137], "within": 1, "facing": 61},
            {"tick": 600, "object": 907, "see": "and reaches its goal", "state": "AI_IDLE", "near": [1334, 2514], "within": 2},
        ],
    }));
}

/// Source-derived `chooseGoodLocomotorFromCurrentSet` and `moveTowardsPositionClimb`:
/// Colonel Burton's locomotor set holds a ground and a cliff locomotor, and each frame
/// he takes the one legal on his cell. Crossing Tournament Desert's southern cliff band
/// he climbs down it at the cliff locomotor's slower speed, backing down the steep
/// face (CLIMBING turns him away from a goal below him) and slowing by four times the
/// slope, then walks on at his ground speed.
#[test]
fn colonel_burton_backs_down_a_cliff() {
    play(json!({
        "objects": [
            [1, 1, "AmericaInfantryColonelBurton", [500.0, 1060.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_move_to", "position": [500.0, 1180.0, 0.0]}],
        ],
        "expect": [
            {"tick": 46, "object": 1, "see": "Burton backs down the cliff face, facing up it", "state": "AI_MOVE_TO", "near": [495.3, 1085.2], "within": 1.0, "facing": 247, "flags": ["RAPPELLING"]},
            {"tick": 101, "object": 1, "see": "Lower down he climbs forward again", "state": "AI_MOVE_TO", "near": [512.9, 1116.6], "within": 1.0, "facing": 54, "flags": ["CLIMBING"]},
            {"tick": 186, "object": 1, "see": "He arrives later than walking at ground speed would", "state": "AI_MOVE_TO"},
            {"tick": 191, "object": 1, "see": "and stands at the goal", "state": "AI_IDLE", "near": [500.7, 1190.6], "within": 1.0},
        ],
    }));
}

/// A computer player's aggressive guarding Ranger on its own new building site is moved
/// off it by the AI (moveObjectsForConstruction, CMD_FROM_AI). As it is busy, the move is a temporary
/// AI_MOVE_TO (privateMoveToPosition, setTemporaryState for 20 seconds). Its
/// AIMoveToState::update turns the move into an attack move (MAA_Action_To_AttackMove)
/// and then keeps moving, so the Ranger leaves the site at once and the temporary
/// state ends on arrival instead of reissuing the move every frame.
#[test]
fn busy_aggressive_ranger_clears_a_building_site() {
    let script = json!({
        "name": "Aggressive", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "team_set_attitude", "team": "teamSkirmishAmerica1", "attitude": 2}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}]},
        "objects": [[900, 2, "AmericaInfantryRanger", [1150.0, 2250.0, 0.0]], [899, 2, "AmericaVehicleDozer", [1100.0, 2200.0, 0.0]]],
        "scripts": [{"player": 2, "difficulty": "normal", "scripts": [script], "groups": []}],
        "messages": [
            [5, 2, {"type": "create_selected_group", "new_group": true, "objects": [900]}],
            [6, 2, {"type": "do_guard_position", "position": [1150.0, 2250.0, 0.0], "mode": 0}],
            [30, 2, {"type": "create_selected_group", "new_group": true, "objects": [899]}],
            [31, 2, {"type": "dozer_construct", "unit": "AmericaPowerPlant", "position": [1150, 2250, 0], "angle": 0}],
        ],
        "expect": [
            {"tick": 40, "object": 900, "see": "The site clearing turned the guard into a temporary attack move", "state": "AI_ATTACK_MOVE_TO", "attitude": 2},
            {"tick": 120, "object": 900, "see": "The Ranger is already walking off the site", "state": "AI_ATTACK_MOVE_TO", "near": [1175, 2289], "within": 5},
            {"tick": 300, "object": 900, "see": "It arrived and idles beside the site", "state": "AI_IDLE", "near": [1131, 2320], "within": 3, "move_sounds": 157},
            {"tick": 700, "object": 900, "see": "No move is reissued after the temporary state ends", "state": "AI_IDLE", "move_sounds": 157},
        ],
    }));
}
