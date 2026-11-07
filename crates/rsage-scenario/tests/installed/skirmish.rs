//! The stock skirmish AI on Tournament Desert.
//! Skips without RSAGE_PROFILE.
use crate::common::play;
use serde_json::json;
use std::f32::consts::FRAC_PI_2;

/// Ten-minute Tournament Desert skirmish: the stock Normal USA AI builds and defends its
/// base, garrisons neutral buildings and destroys player 1's base.
#[test]
fn skirmish_start() {
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [{"player": 1, "template": "FactionAmerica", "start": 1}, {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}]},
        "messages": [
            [30, 1, {"type": "create_selected_group", "new_group": true, "objects": [144]}],
            [31, 1, {"type": "dozer_construct", "unit": "AmericaPowerPlant", "position": [1120, 520, 0], "angle": 0}],
            [40, 1, {"type": "create_selected_group", "new_group": true, "objects": [143]}],
            [41, 1, {"type": "queue_unit_create", "unit": "AmericaVehicleDozer", "production_id": 1}],
            [920, 1, {"type": "create_selected_group", "new_group": true, "objects": [152]}],
            [921, 1, {"type": "dozer_construct", "unit": "AmericaBarracks", "position": [1120, 660, 0], "angle": 0}],
            [1801, 1, {"type": "create_selected_group", "new_group": true, "objects": [153]}],
            [1802, 1, {"type": "queue_unit_create", "unit": "AmericaInfantryRanger", "production_id": 2}],
        ],
        "expect": [
            {"tick": 1, "object": 143, "see": "Player 1's Command Center stands on its start waypoint", "player": 1, "near": [1005, 584], "within": 1, "money": 10000, "team": "teamplayer0"},
            {"tick": 1, "object": 144, "see": "Its dozer waits beside it", "player": 1, "state": "AI_IDLE", "near": [925, 545], "within": 2},
            {"tick": 1, "object": 147, "see": "The AI rebuilt its Command Center, received the script grant and queued a second dozer through BUILD_TEAM ($1000)", "player": 2, "unit": "AmericaCommandCenter", "near": [1011, 2103], "within": 1, "money": 11200, "team": "teamSkirmishAmerica1", "queued": 1},
            {"tick": 1, "object": 146, "see": "Its dozer waits beside it", "player": 2, "state": "AI_IDLE", "near": [1095, 2055], "within": 2},
            {"tick": 1, "object": 143, "see": "Shroud: player 1's Command Center clears the cells around it for player 1", "clear_to": 1},
            {"tick": 1, "object": 147, "see": "The AI's base in the south stays under shroud for player 1", "unseen_by": 1},
            {"tick": 100, "object": 143, "see": "Player 1's Command Center trains a dozer ($1000) while the first plant is paid for ($800)", "queued": 1, "money": 8200},
            {"tick": 1200, "object": 154, "see": "The supply center is placed near the south-east warehouse; the AI second dozer is also building a barracks", "player": 2, "unit": "AmericaSupplyCenter", "near": [1318, 2455], "within": 1},
            {"tick": 2750, "object": 158, "see": "Then its war factory", "player": 2, "unit": "AmericaWarFactory", "near": [695, 1998], "within": 1, "construction": -1},
            {"tick": 3000, "object": 159, "see": "The second required Ranger is on that same active team", "unit": "AmericaInfantryRanger", "team": "USA N 1ST Wave Rangers1", "team_active": true},
            {"tick": 4100, "object": 164, "see": "SKIRMISH_TECH_BUILDING_WITHIN_DISTANCE finds an oil derrick near the AI's inner perimeter, so the 'USA Tech Buildings' scripts train a two-Ranger capture team; it waits at the barracks because its orders (TEAM_MOVE_TOWARDS_NEAREST_OBJECT_TYPE, TEAM_HUNT_WITH_COMMAND_BUTTON) are not ported", "player": 2, "unit": "AmericaInfantryRanger", "team": "USA Tech Capture Team1"},
            {"tick": 5000, "object": 170, "see": "The first-wave Humvee team waits for its second Humvee: the Sentry Drone teams took the money", "unit": "AmericaVehicleHumvee", "team": "USA N 1ST Wave Humvees1", "team_active": false},
            {"tick": 6000, "object": 174, "see": "The front Patriot followed once money allowed", "player": 2, "unit": "AmericaPatriotBattery", "near": [1076, 1546], "within": 1},
            {"tick": 14000, "object": 152, "see": "They destroy player 1's barracks first", "removed": true},
            {"tick": 14000, "object": 143, "see": "Then, with the Rangers' and the second wave's help, player 1's Command Center", "removed": true},
            {"tick": 14250, "object": 144, "see": "And its last dozer", "removed": true},
            {"tick": 18000, "object": 142, "see": "The 'USA Garrison Buildings' script trains two-infantry garrison teams; 'Garrison Orders P2 B3' (TEAM_ENTER_NAMED 'Player2 Garrison3') sends one into the neutral bunker on the plateau north-east of the base, which becomes player 2's", "player": 2, "unit": "CivilianBunker01"},
            {"tick": 18000, "object": 137, "see": "The B1 team garrisons the industrial building 'Player2 Garrison1' further north", "player": 2, "unit": "IndustrialBuilding01"},
            {"tick": 18000, "object": 133, "see": "The B2 team garrisons the hangar 'Player2 Garrison2' to the north-west", "player": 2, "unit": "StanHanger01"},
        ],
    }));
}

/// Three USA Crusaders kill the southern skirmish AI starting dozer, then withdraw north
/// on individual orders at tick 450.
#[test]
fn skirmish_ai_recovery() {
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [{"player": 1, "template": "FactionAmerica", "start": 1}, {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}]},
        "objects": [
            {"id": 143, "player": 1, "unit": "AmericaTankCrusader", "position": [790, 2150, 40], "angle": FRAC_PI_2},
            {"id": 144, "player": 1, "unit": "AmericaTankCrusader", "position": [850, 2170, 40], "angle": FRAC_PI_2},
            {"id": 145, "player": 1, "unit": "AmericaTankCrusader", "position": [910, 2160, 40], "angle": FRAC_PI_2},
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [143, 144, 145]}],
            [0, 1, {"type": "do_attack_object", "target": 149}],
            [450, 1, {"type": "create_selected_group", "new_group": true, "objects": [143]}],
            [450, 1, {"type": "do_move_to", "position": [500, 1650, 40]}],
            [450, 1, {"type": "create_selected_group", "new_group": true, "objects": [144]}],
            [450, 1, {"type": "do_move_to", "position": [600, 1650, 40]}],
            [450, 1, {"type": "create_selected_group", "new_group": true, "objects": [145]}],
            [450, 1, {"type": "do_move_to", "position": [700, 1650, 40]}],
        ],
        "expect": [
            {"tick": 450, "object": 149, "see": "The Crusaders have killed the starting dozer; they withdraw on individual move orders", "removed": true},
            {"tick": 600, "object": 150, "see": "The stock BUILD_TEAM script has already paid for and trained the reserve dozer", "unit": "AmericaCommandCenter", "queued": 0, "money": 11200},
            {"tick": 600, "object": 175, "see": "The reserve dozer has finished its production exit path: findPath fails toward the exit point, so findClosestPath ends the path beside the Command Center and its team activates", "unit": "AmericaVehicleDozer", "team": "USA Replace Dozer1", "team_active": true},
            {"tick": 900, "object": 150, "see": "The reserve dozer has started base building after the attackers withdraw", "queued": 0, "money": 10400},
            {"tick": 1200, "object": 175, "see": "The trained reserve dozer resumes base building on its authored team", "unit": "AmericaVehicleDozer", "player": 2, "team": "USA Replace Dozer1", "team_active": true},
            {"tick": 3000, "object": 180, "see": "The replacement has completed the power plant and begun the supply center", "unit": "AmericaPowerPlant", "construction": -1},
            {"tick": 6000, "object": 181, "see": "The supply center is complete and supply deposits have started funding expansion", "unit": "AmericaSupplyCenter", "construction": -1},
            {"tick": 6000, "object": 183, "see": "The center free Chinook is gathering on its own", "unit": "AmericaVehicleChinook", "state": "AI_DOCK", "player": 2},
            {"tick": 6000, "object": 183, "see": "The center has trained both paid gatherers in addition to its free Chinook", "unit": "AmericaVehicleChinook", "state": "AI_DOCK", "player": 2},
        ],
    }));
}

/// Player 1 sends one Ranger into the southern USA AI base while its first Normal wave
/// trains.
#[test]
fn skirmish_guard_area() {
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 20000, "players": [{"player": 1, "template": "FactionAmerica", "start": 1}, {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}]},
        "messages": [
            [30, 1, {"type": "create_selected_group", "new_group": true, "objects": [144]}],
            [31, 1, {"type": "dozer_construct", "unit": "AmericaPowerPlant", "position": [1120, 520, 0], "angle": 0}],
            [40, 1, {"type": "create_selected_group", "new_group": true, "objects": [143]}],
            [41, 1, {"type": "queue_unit_create", "unit": "AmericaVehicleDozer", "production_id": 1}],
            [920, 1, {"type": "create_selected_group", "new_group": true, "objects": [152]}],
            [921, 1, {"type": "dozer_construct", "unit": "AmericaBarracks", "position": [1120, 660, 0], "angle": 0}],
            [1801, 1, {"type": "create_selected_group", "new_group": true, "objects": [153]}],
            [1802, 1, {"type": "queue_unit_create", "unit": "AmericaInfantryRanger", "production_id": 2}],
            [2600, 1, {"type": "create_selected_group", "new_group": true, "objects": [160]}],
            [2601, 1, {"type": "do_move_to", "position": [300.0, 1900.0, 0.0]}],
        ],
        "expect": [
            {"tick": 4200, "object": 159, "see": "The Ranger team's OnCreate script guards [Skirmish]MyInnerPerimeter, qualified to InnerPerimeter2: it waits at the polygon's bounding-box center", "state": "AI_GUARD", "team": "USA N 1ST Wave Rangers1", "team_active": true, "near": [1024, 2180], "within": 40},
            {"tick": 4200, "object": 170, "see": "The Humvee team guards OuterPerimeter2 at that polygon's center", "state": "AI_GUARD", "team": "USA N 1ST Wave Humvees1", "team_active": true, "near": [1009, 2181], "within": 60},
            {"tick": 4400, "object": 170, "see": "The intruder still walks through the combat zone, outside the outer polygon: the Humvees stay", "state": "AI_GUARD", "near": [1009, 2181], "within": 60, "shots": 0},
            {"tick": 4800, "object": 170, "see": "It crossed into OuterPerimeter2; the next guard scan finds it inside the polygon and the Humvees chase", "state": "AI_GUARD", "near": [418, 2009], "within": 80},
            {"tick": 5000, "object": 159, "see": "The inner-perimeter Rangers never fire: the intruder never entered InnerPerimeter2", "state": "AI_GUARD", "near": [1031, 2190], "within": 5, "shots": 0},
            {"tick": 5100, "object": 178, "see": "The Humvees fire their turret guns at it", "min_shots": 1},
            {"tick": 5100, "object": 160, "see": "The Humvees kill the intruding Ranger", "dead": true},
            {"tick": 5400, "object": 170, "see": "With no enemy left the Humvee returns to the area center and guards again", "state": "AI_GUARD", "near": [1009, 2181], "within": 60},
        ],
    }));
}

/// The stock AI plays China against GLA: China Supply Trucks and GLA Workers gather, and
/// Workers also build.
#[test]
fn skirmish_ai_factions() {
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [{"player": 1, "template": "FactionChina", "start": 1, "ai": true}, {"player": 2, "template": "FactionGLA", "start": 2, "ai": true}]},
        "expect": [
            {"tick": 1500, "object": 161, "see": "A GLA Worker docks at a supply pile or stash", "state": "AI_DOCK"},
            {"tick": 3000, "object": 152, "see": "A Worker built the GLA Barracks", "unit": "GLABarracks"},
            {"tick": 3000, "object": 166, "see": "A China Supply Truck docks", "state": "AI_DOCK"},
        ],
    }));
}
