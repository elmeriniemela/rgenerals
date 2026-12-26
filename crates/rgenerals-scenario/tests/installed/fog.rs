//! Fog lifecycle: sight gained and lost through movement, death, transports and
//! capture (`Object::look`/`unlook`, `handlePartitionCellMaintenance`), with the
//! GlobalData UnlookPersistDuration (150 frames) before the fog grows back.
use crate::common::play;
use serde_json::json;

/// A Humvee (ShroudClearingRange 320) sees an enemy plant 250 away, then drives off;
/// the plant fogs again once the Humvee's old look expires.
#[test]
fn sight_follows_movement() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaVehicleHumvee", [500.0, 500.0, 40.0]],
            [2, 2, "AmericaPowerPlant", [750.0, 500.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [10, 1, {"type": "do_move_to", "position": [100.0, 500.0, 0.0]}],
        ],
        "expect": [
            {"tick": 5, "object": 2, "see": "The Humvee sees the enemy plant", "clear_to": 1},
            {"tick": 900, "object": 2, "see": "The Humvee drove away; the fog grew back", "unseen_by": 1},
        ],
    }));
}

/// An unarmed Dozer (sight 200) alone near an enemy plant is killed by a Crusader. The
/// dead Dozer stops looking (Object::onDie), but its last look persists for
/// UnlookPersistDuration.
#[test]
fn dead_unit_sight_persists_then_fogs() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaVehicleDozer", [500.0, 500.0, 40.0]],
            [2, 2, "AmericaPowerPlant", [640.0, 500.0, 40.0]],
            [3, 2, "AmericaTankCrusader", [600.0, 560.0, 40.0]],
        ],
        "messages": [
            [0, 2, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [1, 2, {"type": "do_attack_object", "target": 1}],
        ],
        "expect": [
            {"tick": 5, "object": 2, "see": "The Dozer sees the plant", "clear_to": 1},
            {"tick": 5, "object": 3, "see": "and the Crusader", "clear_to": 1},
            {"tick": 600, "object": 1, "see": "The Crusader destroyed the Dozer", "removed": true},
            {"tick": 900, "object": 2, "see": "The dead Dozer's sight faded", "unseen_by": 1},
            {"tick": 900, "object": 3, "see": "The Crusader is fogged too", "unseen_by": 1},
        ],
    }));
}

/// A Ranger (sight 400) boards a Humvee (sight 320): a transport's riders do not look,
/// so a plant only the Ranger saw fogs; brought closer, the Ranger looks again on leaving.
#[test]
fn transport_riders_do_not_look() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaVehicleHumvee", [400.0, 500.0, 40.0]],
            [2, 1, "AmericaInfantryRanger", [500.0, 500.0, 40.0]],
            [3, 2, "AmericaPowerPlant", [860.0, 500.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [1, 1, {"type": "enter", "target": 1}],
            [600, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [601, 1, {"type": "do_move_to", "position": [500.0, 500.0, 0.0]}],
            [900, 1, {"type": "evacuate"}],
        ],
        "expect": [
            {"tick": 5, "object": 3, "see": "The Ranger sees the plant", "clear_to": 1},
            {"tick": 550, "object": 2, "see": "The Ranger rides in the Humvee", "inside": 1},
            {"tick": 550, "object": 3, "see": "The Humvee alone cannot see the whole plant", "unseen_by": 1},
            {"tick": 1000, "object": 2, "see": "The Ranger got out", "inside": 0},
            {"tick": 1000, "object": 3, "see": "Outside again, the Ranger sees the plant", "clear_to": 1},
        ],
    }));
}

/// A captured plant looks for its new owner (Object::onCapture), and the former owner
/// loses its sight once the old look expires.
#[test]
fn captured_structure_changes_whose_sight_it_gives() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "objects": [
            [1, 1, "AmericaBarracks", [1000.0, 1000.0, 40.0]],
            [3, 1, "AmericaInfantryRanger", [1150.0, 1000.0, 40.0]],
            [4, 2, "AmericaPowerPlant", [1300.0, 1000.0, 40.0]],
            [5, 1, "AmericaPowerPlant", [1300.0, 1150.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_InfantryCaptureBuilding"}],
            [1700, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [1701, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityRangerCaptureBuilding", "target": 4, "source": null}],
        ],
        "expect": [
            {"tick": 1650, "object": 4, "see": "The enemy owns the plant", "player": 2},
            {"tick": 1650, "object": 5, "see": "Its plant sees player 1's plant beside it", "clear_to": 2},
            {"tick": 2900, "object": 4, "see": "The Ranger captured the plant", "player": 1},
            {"tick": 3200, "object": 5, "see": "The former owner lost the captured plant's sight", "unseen_by": 2},
            {"tick": 3200, "object": 4, "see": "The new owner sees its captured plant", "clear_to": 1},
        ],
    }));
}

/// ActionManager's isObjectShroudedForAction: a human player's own enter order fails
/// against a building none of whose cells the player sees now (canEnterObject in
/// AIEnterState::onEnter). Rangers sent into a bunker in sight garrison it; one sent
/// into a bunker across the map in the shroud stays idle.
#[test]
fn infantry_cannot_enter_a_building_in_the_shroud() {
    play(json!({
        "construction": {"players": [{"player": 1, "money": 0}], "shroud_disabled": false},
        "objects": [
            [1, 1, "AmericaInfantryRanger", [600.0, 500.0, 40.0]],
            [2, 1, "AmericaInfantryRanger", [620.0, 500.0, 40.0]],
            [3, 1000, "CivilianBunker01", [700.0, 560.0, 40.0]],
            [4, 1000, "CivilianBunker01", [700.0, 1800.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "enter", "target": 3}],
            [3, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [4, 1, {"type": "enter", "target": 4}],
        ],
        "expect": [
            {"tick": 300, "object": 1, "see": "The Ranger garrisoned the bunker in sight", "inside": 3},
            {"tick": 300, "object": 2, "see": "The shrouded bunker refused the other", "state": "AI_IDLE", "near": [620, 500], "within": 5},
        ],
    }));
}

/// isLocationLegalToBuild's SHROUD_REVEALED: a player's dozer cannot build where the
/// player does not see right now. A plant ordered 500 away, in the fog, is refused
/// unpaid; one beside the dozer is paid for and started.
#[test]
fn structures_cannot_be_placed_in_fog() {
    play(json!({
        "money": [[1, 10000]],
        "objects": [
            [1, 1, "AmericaVehicleDozer", [500.0, 500.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [10, 1, {"type": "dozer_construct", "unit": "AmericaPowerPlant", "position": [1000, 500, 0], "angle": 0}],
            [20, 1, {"type": "dozer_construct", "unit": "AmericaPowerPlant", "position": [620, 500, 0], "angle": 0}],
        ],
        "expect": [
            {"tick": 15, "object": 1, "see": "The fogged site is refused", "state": "AI_IDLE", "money": 10000},
            {"tick": 25, "object": 2, "see": "The site in sight is paid for", "unit": "AmericaPowerPlant", "near": [620, 500], "within": 1, "money": 9200},
        ],
    }));
}

/// A superweapon's ShroudRevealToAllRange shows it to every player, but not while it
/// is stealthed and undetected: the Stealth General's Scud Storm, netted, relooks as
/// it hides (Object::setStatus on the STEALTHED edge), and the enemy's view of it
/// fades after UnlookPersistDuration.
#[test]
fn stealthed_superweapon_stops_revealing_itself() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "objects": [
            [1, 1, "Slth_GLAScudStorm", [1000, 1000, 40.0]],
            [2, 2, "AmericaPowerPlant", [2000, 2000, 40.0]],
        ],
        "messages": [
            [40, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [41, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_GLACamoNetting"}],
        ],
        "expect": [
            {"tick": 40, "object": 1, "see": "Unnetted, it is not stealthed", "stealthed": false},
            {"tick": 1500, "object": 1, "see": "Netted, it hides", "stealthed": true},
            {"tick": 1500, "object": 1, "see": "and the enemy's earlier view of it faded to fog", "fogged_to": 2},
        ],
        "allowed_boundaries": [],
    }));
}
