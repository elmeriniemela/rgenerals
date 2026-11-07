//! The stock skirmish AI on Tournament Desert.
//! Skips without RSAGE_PROFILE.
use crate::common::play;
use serde_json::json;

/// A Tournament Desert skirmish places each slot's start objects; player 1's Command
/// Center trains a dozer while its dozer pays for a power plant. The stock AI's later
/// moves are not pinned while its scripts are partly ported.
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
        ],
        "expect": [
            {"tick": 1, "object": 143, "see": "Player 1's Command Center stands on its start waypoint", "player": 1, "near": [1005, 584], "within": 1, "money": 10000, "team": "teamplayer0"},
            {"tick": 1, "object": 144, "see": "Its dozer waits beside it", "player": 1, "state": "AI_IDLE", "near": [925, 545], "within": 2},
            {"tick": 1, "object": 146, "see": "Its dozer waits beside it", "player": 2, "state": "AI_IDLE", "near": [1095, 2055], "within": 2},
            {"tick": 1, "object": 143, "see": "Shroud: player 1's Command Center clears the cells around it for player 1", "clear_to": 1},
            {"tick": 1, "object": 117, "see": "The map's civilian forklift sleeps (objectAggressiveness)", "unit": "ForkliftSmall", "attitude": -2},
            {"tick": 100, "object": 143, "see": "Player 1's Command Center trains a dozer ($1000) while the first plant is paid for ($800)", "queued": 1, "money": 8200},
        ],
    }));
}
