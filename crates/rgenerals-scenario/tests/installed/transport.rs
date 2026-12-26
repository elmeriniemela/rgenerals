//! Stock transports, garrisons, tunnels and rider changes.
//! Skips without the local game data.
use crate::common::play;
use serde_json::json;

/// CleanupHazardUpdate acquires hazards of any owner and fires the cleanup weapon.
#[test]
fn cleanup_passive_ambulance_and_biohazard_tech() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "AmericaVehicleMedic", [1000.0, 1000.0, 40.0]],
            [2, 2, "PoisonFieldSmall", [1060.0, 1000.0, 40.0]],
            [3, 1, "AmericaInfantryBiohazardTech", [1000.0, 1400.0, 40.0]],
            [4, 1, "PoisonFieldSmall", [1060.0, 1400.0, 40.0]],
        ],
        "expect": [
            {"tick": 150, "object": 2, "see": "The Ambulance destroys enemy toxin before its lifetime expires", "removed": true},
            {"tick": 150, "object": 1, "see": "The Ambulance used its otherwise unselectable cleanup weapon", "min_shots": 1, "dead": false},
            {"tick": 150, "object": 4, "see": "The Biohazard Tech also cleans friendly toxin", "removed": true},
            {"tick": 150, "object": 3, "see": "The Tech repeatedly fires its weaker cleanup weapon", "min_shots": 25, "dead": false},
        ],
    }));
}

/// Human cleaners reach the clicked area but do not chase AI-acquired distant hazards.
#[test]
fn cleanup_area_human_no_chase() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "AmericaVehicleMedic", [600.0, 1000.0, 40.0]],
            [2, 2, "PoisonFieldMedium", [1000.0, 1000.0, 40.0]],
            [3, 2, "PoisonFieldMedium", [1065.0, 1000.0, 40.0]],
            [5, 2, "PoisonFieldMedium", [1220.0, 1000.0, 40.0]],
            [4, 2, "PoisonFieldMedium", [1450.0, 1000.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_special_power_at_location", "power": "SpecialAbilityAmbulanceCleanupArea", "position": [1000.0, 1000.0, 40.0], "angle": 0.0, "source": null}],
        ],
        "expect": [
            {"tick": 280, "object": 2, "see": "The area command reaches and cleans the first toxin field", "removed": true},
            {"tick": 450, "object": 3, "see": "It cleans another field within weapon range", "removed": true},
            {"tick": 450, "object": 5, "see": "Human units do not chase automatic targets beyond weapon range even in cleanup-area mode", "health": 100.0},
            {"tick": 450, "object": 4, "see": "Distant toxin stays untouched", "health": 100.0},
            {"tick": 450, "object": 1, "see": "The Ambulance stays at the clicked area", "near": [1000.0, 1000.0], "within": 30.0, "min_shots": 2, "dead": false},
        ],
    }));
}

/// A computer player's cleaner can pursue hazards, then returns to the clicked area.
#[test]
fn cleanup_area_ai_and_return() {
    play(json!({
        "allowed_boundaries": [],
        "scripts": [],
        "skirmish": {"money": 10000, "players": [{"player": 1, "template": "FactionAmerica", "start": 1}, {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}]},
        "objects": [
            [900, 2, "AmericaVehicleMedic", [600.0, 1000.0, 40.0]],
            [901, 1, "PoisonFieldMedium", [1000.0, 1000.0, 40.0]],
            [902, 1, "PoisonFieldMedium", [1220.0, 1000.0, 40.0]],
            [903, 1, "PoisonFieldMedium", [1450.0, 1000.0, 40.0]],
        ],
        "messages": [
            [1, 2, {"type": "create_selected_group", "new_group": true, "objects": [900]}],
            [2, 2, {"type": "do_special_power_at_location", "power": "SpecialAbilityAmbulanceCleanupArea", "position": [1000.0, 1000.0, 40.0], "angle": 0.0, "source": null}],
        ],
        "expect": [
            {"tick": 280, "object": 901, "see": "The area command reaches and cleans the first field", "removed": true},
            {"tick": 600, "object": 902, "see": "The computer player's cleaner pursues the second field", "removed": true},
            {"tick": 600, "object": 903, "see": "The search excludes toxin beyond ScanRange plus MaxMoveDistanceFromLocation", "health": 100.0},
            {"tick": 600, "object": 900, "see": "With the area clear the Ambulance returns to the clicked location", "near": [1000.0, 1000.0], "within": 30.0, "min_shots": 2, "dead": false},
        ],
    }));
}

/// A new non-idle player command cancels the cleanup-area search.
#[test]
fn cleanup_area_player_move_cancels() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "AmericaVehicleMedic", [600.0, 1000.0, 40.0]],
            [2, 2, "PoisonFieldMedium", [1150.0, 1000.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_special_power_at_location", "power": "SpecialAbilityAmbulanceCleanupArea", "position": [1150.0, 1000.0, 40.0], "angle": 0.0, "source": null}],
            [30, 1, {"type": "do_move_to", "position": [600.0, 1400.0, 40.0]}],
            [250, 1, {"type": "do_special_power_at_location", "power": "SpecialAbilityAmbulanceCleanupArea", "position": [1150.0, 1000.0, 40.0], "angle": 0.0, "source": null}],
        ],
        "expect": [
            {"tick": 240, "object": 1, "see": "The player move replaces the cleanup order", "near": [600.0, 1400.0], "within": 30.0, "shots": 0},
            {"tick": 240, "object": 2, "see": "The cancelled search leaves distant toxin alone", "dead": false},
            {"tick": 550, "object": 1, "see": "The cleanup button can start another search", "min_shots": 1, "dead": false},
            {"tick": 550, "object": 2, "see": "The renewed command cleans the toxin", "removed": true},
        ],
    }));
}

/// Losing the cleaner abandons its search; another Ambulance can finish it.
#[test]
fn cleanup_area_loss_and_replacement() {
    play(json!({
        "allowed_boundaries": [],
        "initial_health": [[1, 1]],
        "objects": [
            [1, 1, "AmericaVehicleMedic", [600.0, 1000.0, 40.0]],
            [2, 2, "PoisonFieldMedium", [1150.0, 1000.0, 40.0]],
            [3, 2, "AmericaInfantryRanger", [600.0, 930.0, 40.0]],
            [4, 1, "AmericaVehicleMedic", [600.0, 1500.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_special_power_at_location", "power": "SpecialAbilityAmbulanceCleanupArea", "position": [1150.0, 1000.0, 40.0], "angle": 0.0, "source": null}],
            [60, 2, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [61, 2, {"type": "do_move_to", "position": [400.0, 700.0, 40.0]}],
            [150, 1, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [151, 1, {"type": "do_special_power_at_location", "power": "SpecialAbilityAmbulanceCleanupArea", "position": [1150.0, 1000.0, 40.0], "angle": 0.0, "source": null}],
        ],
        "expect": [
            {"tick": 140, "object": 1, "see": "The damaged Ambulance dies during its cleanup approach", "removed": true},
            {"tick": 140, "object": 2, "see": "Losing the cleaner leaves the toxin active", "health": 100.0},
            {"tick": 600, "object": 2, "see": "The replacement clears the abandoned field before natural expiry", "removed": true},
            {"tick": 600, "object": 4, "see": "The replacement survives and uses its own cleanup weapon", "dead": false, "min_shots": 1},
        ],
    }));
}

/// A selected bunker forwards ground attacks and stop to the Rangers inside it; each
/// firing Ranger shows a GarrisonGun barrel at its garrison point.
#[test]
fn garrison_force_fire_and_stop() {
    play(json!({
        "objects": [
            [1, 1000, "CivilianBunker01", [700.0, 560.0, 40.0]],
            [2, 1, "AmericaInfantryRanger", [560.0, 540.0, 40.0]],
            [3, 1, "AmericaInfantryRanger", [565.0, 580.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2, 3]}],
            [2, 1, {"type": "enter", "target": 1}],
            [250, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [251, 1, {"type": "do_force_attack_ground", "position": [780.0, 560.0, 40.0]}],
            [410, 1, {"type": "do_force_attack_ground", "position": [1500.0, 560.0, 40.0]}],
            [450, 1, {"type": "do_stop"}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 400, "object": 2, "see": "The first Ranger shoots the position from the bunker", "inside": 1, "state": "AI_ATTACK_POSITION", "min_shots": 3},
            {"tick": 400, "object": 1, "see": "A gun barrel pokes out at each Ranger's firing point", "garrison_guns": [2, 0]},
            {"tick": 400, "object": 3, "see": "The second Ranger received the bunker order too", "inside": 1, "state": "AI_ATTACK_POSITION", "min_shots": 3},
            {"tick": 440, "object": 2, "see": "An out-of-range bunker order leaves its occupant's existing attack alone", "state": "AI_ATTACK_POSITION", "inside": 1},
            {"tick": 500, "object": 2, "see": "Stopping the bunker stops its first occupant", "state": "AI_IDLE", "inside": 1},
            {"tick": 500, "object": 3, "see": "and its second occupant", "state": "AI_IDLE", "inside": 1},
            {"tick": 500, "object": 1, "see": "Back in the bunker's middle, they show no guns", "garrison_guns": [0, 0]},
        ],
    }));
}

/// getAbleToUseWeaponAgainstTarget: a contained source must already have the victim in
/// range, so a Humvee ordered against a distant Crusader drives off alone while the
/// Missile Defender aboard stays idle (groupAttackObject skips the rider; ordered, a
/// rider that cannot approach would give up at once anyway), and the rider opens fire
/// on its own once the Crusader comes within its range.
#[test]
fn riders_join_an_attack_only_within_range() {
    play(json!({
        "objects": [
            [1, 1, "AmericaVehicleHumvee", [700.0, 560.0, 40.0]],
            [2, 1, "AmericaInfantryMissileDefender", [640.0, 560.0, 40.0]],
            [3, 2, "AmericaTankCrusader", [1500.0, 560.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 1, {"type": "enter", "target": 1}],
            [200, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [201, 1, {"type": "do_attack_object", "target": 3}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 210, "object": 1, "see": "The Humvee sets off to attack", "state": "AI_ATTACK_OBJECT"},
            {"tick": 210, "object": 2, "see": "The rider was not ordered at that range", "inside": 1, "state": "AI_IDLE"},
            {"tick": 600, "object": 2, "see": "In range, the rider fires on its own", "inside": 1, "min_shots": 1},
        ],
    }));
}

/// Three Missile Defenders enter an Ambulance and leave it on evacuation.
#[test]
fn ambulance_transport() {
    play(json!({
        "money": [[1, 0]],
        "objects": [
            [1, "AmericaVehicleMedic", [520.0, 560.0, 40.0]],
            [1, "AmericaInfantryMissileDefender", [640.0, 560.0, 40.0]],
            [1, "AmericaInfantryMissileDefender", [650.0, 580.0, 40.0]],
            [1, "AmericaInfantryMissileDefender", [630.0, 540.0, 40.0]],
        ],
        "messages": [
            [250, 1, {"type": "create_selected_group", "new_group": true, "objects": [2, 3, 4]}],
            [251, 1, {"type": "enter", "target": 1}],
            [450, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [451, 1, {"type": "evacuate"}],
        ],
        "expect": [
            {"tick": 440, "object": 2, "see": "The first Missile Defender is inside", "inside": 1},
            {"tick": 440, "object": 3, "see": "The second is inside", "inside": 1},
            {"tick": 440, "object": 4, "see": "The third is inside", "inside": 1},
            {"tick": 600, "object": 2, "see": "Evacuated, the riders are outside again", "inside": 0, "state": "AI_IDLE"},
            {"tick": 600, "object": 3, "see": "The second left too", "inside": 0},
            {"tick": 600, "object": 4, "see": "The third left too", "inside": 0},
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
            {"tick": 250, "object": 1, "see": "The bunker changed owner when the first Ranger entered", "player": 1},
            {"tick": 250, "object": 2, "see": "A Ranger is inside", "inside": 1},
            {"tick": 250, "object": 3, "see": "A Ranger is inside", "inside": 1},
            {"tick": 250, "object": 4, "see": "All three Rangers are inside", "inside": 1},
            {"tick": 1050, "object": 1, "see": "The bunker is still held by the Rangers", "player": 1},
            {"tick": 1300, "object": 5, "see": "The attacking enemy Rangers died", "removed": true},
            {"tick": 1300, "object": 6, "see": "The attacking enemy Rangers died", "removed": true},
            {"tick": 1300, "object": 7, "see": "The attacking enemy Rangers died", "removed": true},
            {"tick": 1300, "object": 2, "see": "The riders have left the bunker", "inside": 0},
            {"tick": 1300, "object": 1, "see": "The empty bunker reverts to the neutral player", "player": 1000},
        ],
    }));
}

/// Source-derived GarrisonContain::getApparentControllingPlayer and
/// PartitionFilterRejectBuildings: a bunker held only by a STEALTH_GARRISON Pathfinder
/// passes for its neutral owner, so an idle enemy Crusader in range leaves it alone;
/// once a Ranger joins, the garrison shows and is shelled.
#[test]
fn a_stealth_garrison_passes_for_its_neutral_owner() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1000, "CivilianBunker01", [700.0, 600.0, 40.0]],
            [1, "AmericaInfantryPathfinder", [600.0, 600.0, 40.0]],
            [1, "AmericaInfantryRanger", [500.0, 600.0, 40.0]],
            [2, "AmericaTankCrusader", [800.0, 600.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 1, {"type": "enter", "target": 1}],
            [600, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [601, 1, {"type": "enter", "target": 1}],
        ],
        "expect": [
            {"tick": 200, "object": 2, "see": "The Pathfinder is inside", "inside": 1},
            {"tick": 600, "object": 1, "see": "His bunker is untouched", "player": 1, "health": 2000.0},
            {"tick": 1200, "object": 1, "see": "With the Ranger inside it is shelled", "player": 1, "damaged": true},
        ],
    }));
}

/// Source-derived StealthDetectorUpdate garrison scan: an enemy Troop Crawler beside a
/// bunker held only by a STEALTH_GARRISON Pathfinder marks him detected every scan,
/// so the garrison shows its owner and the idle Crusader shells it.
#[test]
fn a_detector_exposes_a_stealth_garrison() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1000, "CivilianBunker01", [700.0, 600.0, 40.0]],
            [1, "AmericaInfantryPathfinder", [600.0, 600.0, 40.0]],
            [2, "AmericaTankCrusader", [800.0, 600.0, 40.0]],
            [2, "ChinaVehicleTroopCrawler", [780.0, 660.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 1, {"type": "enter", "target": 1}],
        ],
        "expect": [
            {"tick": 200, "object": 2, "see": "The Pathfinder is inside", "inside": 1},
            {"tick": 600, "object": 1, "see": "The detected garrison is shelled", "player": 1, "damaged": true},
        ],
    }));
}

/// GarrisonContain::onSelling removes every occupant before the structure sinks.
#[test]
fn selling_garrison_releases_occupants() {
    play(json!({
        "money": [[1, 0]],
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "CivilianBunker01", [700.0, 560.0, 40.0]],
            [2, 1, "AmericaInfantryRanger", [560.0, 540.0, 40.0]],
            [3, 1, "AmericaInfantryRanger", [565.0, 580.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2, 3]}],
            [2, 1, {"type": "enter", "target": 1}],
            [250, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [251, 1, {"type": "sell"}],
        ],
        "expect": [
            {"tick": 250, "object": 2, "see": "The first Ranger is garrisoned", "inside": 1},
            {"tick": 250, "object": 3, "see": "The second Ranger is garrisoned", "inside": 1},
            {"tick": 252, "object": 2, "see": "Selling immediately releases the first occupant", "inside": 0, "dead": false},
            {"tick": 252, "object": 3, "see": "and the second occupant", "inside": 0, "dead": false},
            {"tick": 450, "object": 1, "see": "The structure has been sold", "removed": true},
            {"tick": 450, "object": 2, "see": "Its occupants survive the removal", "inside": 0, "dead": false},
            {"tick": 450, "object": 3, "see": "Both survive", "inside": 0, "dead": false},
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
            {"tick": 100, "object": 2, "see": "A Ranger rides in the Humvee", "inside": 1},
            {"tick": 100, "object": 3, "see": "The second Ranger rides too", "inside": 1},
            {"tick": 800, "object": 4, "see": "The riders killed the first enemy Ranger", "removed": true},
            {"tick": 800, "object": 5, "see": "The riders killed the second enemy Ranger", "removed": true},
            {"tick": 1300, "object": 1, "see": "The Crusader destroyed the Humvee", "removed": true},
            {"tick": 1300, "object": 2, "see": "Its riders died with it", "removed": true},
            {"tick": 1300, "object": 3, "see": "Its riders died with it", "removed": true},
        ],
    }));
}

/// A Missile Defender riding in a Humvee turns its unseen body toward the enemy
/// before it fires, so its missile leaves the Humvee toward the target.
#[test]
fn humvee_rider_turns_to_fire() {
    play(json!({
        "money": [[1, 0]],
        "objects": [
            [1, 1, "AmericaVehicleHumvee", [800.0, 800.0, 40.0]],
            [2, 1, "AmericaInfantryMissileDefender", [760.0, 800.0, 40.0]],
            [3, 2, "AmericaTankCrusader", [800.0, 650.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 1, {"type": "enter", "target": 1}],
        ],
        "expect": [
            {"tick": 150, "object": 2, "see": "The Missile Defender fired from inside the Humvee", "inside": 1, "min_shots": 1},
            {"tick": 150, "object": 2, "see": "It turned to face the Crusader south of the Humvee", "facing": 270.0},
            {"tick": 150, "object": 1, "see": "The Humvee itself kept its heading", "facing": 0.0},
        ],
    }));
}

/// A Humvee ordered to attack an enemy building in its Missile Defender's range passes
/// the order on; the rider never picks a structure by itself, so it fires only then.
#[test]
fn humvee_riders_attack_building() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaVehicleHumvee", [800.0, 800.0, 40.0]],
            [2, 1, "AmericaInfantryMissileDefender", [760.0, 800.0, 40.0]],
            [3, 2, "AmericaPowerPlant", [960.0, 800.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 1, {"type": "enter", "target": 1}],
            [100, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [101, 1, {"type": "do_attack_object", "target": 3}],
        ],
        "expect": [
            {"tick": 100, "object": 2, "see": "The riding Missile Defender ignored the power plant in range", "inside": 1, "shots": 0},
            {"tick": 250, "object": 2, "see": "Ordered via the Humvee, it fired on the power plant from inside", "inside": 1, "min_shots": 2},
            {"tick": 250, "object": 1, "see": "The Humvee attacked the power plant too", "min_shots": 1},
        ],
    }));
}

/// A held rider is not mobile (`Object::isMobile`), so a rider ordered through its
/// Humvee to attack a building out of its range cannot approach: its attack fails at
/// once and, never picking a structure by itself, it holds fire while the Humvee
/// drives up and shoots.
#[test]
fn humvee_rider_drops_an_attack_out_of_range() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaVehicleHumvee", [800.0, 800.0, 40.0]],
            [2, 1, "AmericaInfantryMissileDefender", [760.0, 800.0, 40.0]],
            [3, 2, "AmericaPowerPlant", [1250.0, 800.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 1, {"type": "enter", "target": 1}],
            [100, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [101, 1, {"type": "do_attack_object", "target": 3}],
        ],
        "expect": [
            {"tick": 103, "object": 2, "see": "The rider dropped the order at once", "inside": 1, "state": "AI_IDLE"},
            {"tick": 400, "object": 1, "see": "The Humvee drove up and fired on the power plant", "min_shots": 1},
            {"tick": 400, "object": 2, "see": "while its rider held fire", "inside": 1, "shots": 0},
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
            {"tick": 100, "object": 4, "see": "The crawler comes loaded with Red Guards", "inside": 1},
            {"tick": 800, "object": 2, "see": "The Red Guards jumped out and killed the Ranger", "removed": true},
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

/// PLAYER_KILL on a GLA player with a Rebel in its tunnel network: Team::evacuateTeam
/// empties the shared tunnel list at the first tunnel in the team's member list, the
/// newest (TunnelContain::removeAllContained places each rider at that tunnel,
/// unscattered) before killTeam, so the Rebel dies outside the second-built tunnel.
#[test]
fn defeated_players_tunnel_riders_die_outside() {
    let script = |name, condition, action| {
        json!({
            "name": name, "active": true, "one_shot": true, "easy": true,
            "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
            "conditions": [[condition]], "actions": [action], "false_actions": [],
        })
    };
    let scripts = [
        script(
            "Start",
            json!({"type": "true"}),
            json!({"type": "set_timer", "counter": "kill", "frames": 300}),
        ),
        script(
            "Kill",
            json!({"type": "timer_expired", "counter": "kill"}),
            json!({"type": "player_kill", "player": "<This Player>"}),
        ),
    ];
    play(json!({
        "map_objects": true,
        "allowed_boundaries": [],
        "skirmish": {"money": 0, "players": [
            {"player": 1, "template": "FactionGLA", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "GLATunnelNetwork", [1100.0, 700.0, 0.0]],
            [901, 1, "GLATunnelNetwork", [1500.0, 700.0, 0.0]],
            [902, 1, "GLAInfantryRebel", [1500.0, 600.0, 0.0]],
        ],
        "messages": [
            [5, 1, {"type": "create_selected_group", "new_group": true, "objects": [902]}],
            [6, 1, {"type": "enter", "target": 901}],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": scripts, "groups": []}],
        "expect": [
            {"tick": 250, "object": 902, "see": "The Rebel is inside the tunnel system", "inside": 900},
            {"tick": 320, "object": 902, "see": "Killed outside the newer tunnel", "state": "AI_DEAD", "inside": 0, "near": [1500, 700]},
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

/// A Tunnel Defender ordered onto a Combat Bike its Rebel rides: RiderChangeContain
/// ignores capacity, and `onContaining` evacuates both riders instantly (the newcomer is
/// already listed) without scuttling the bike, then arms it as the Defender's. The
/// Defender stands outside, MASKED and unselectable, still believing the bike holds it;
/// the empty bike keeps going.
#[test]
fn combat_bike_second_rider_empties_the_bike() {
    play(json!({
        "money": [[1, 0]],
        "objects": [
            [1, 1, "GLAVehicleCombatBike", [1150, 1000, 40.0]],
            [2, 1, "GLAInfantryTunnelDefender", [1150, 1060, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 1, {"type": "enter", "target": 1}],
        ],
        "expect": [
            {"tick": 300, "object": 3, "see": "The Rebel was put off the bike", "inside": 0, "state": "AI_IDLE"},
            {"tick": 300, "object": 2, "see": "The Defender thinks it rides the bike", "inside": 1},
            {"tick": 300, "object": 1, "see": "The bike is armed for the Defender", "weapon_sets": ["RIDER3"]},
            {"tick": 2400, "object": 1, "see": "The empty bike never scuttles", "state": "AI_IDLE"},
        ],
    }));
}

/// A rocket Combat Bike becomes a veteran by destroying two power plants; when its Tunnel
/// Defender gets off he takes the bike's veterancy and the bike's resets
/// (`RiderChangeContain::onRemoving`).
#[test]
fn combat_bike_rider_takes_its_veterancy_off() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "GLAVehicleCombatBikeRocket", [700, 550, 40.0]],
            [2, 2, "AmericaPowerPlant", [950.0, 450.0, 40.0]],
            [3, 2, "AmericaPowerPlant", [950.0, 650.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_attack_object", "target": 2}],
            [1400, 1, {"type": "do_attack_object", "target": 3}],
            [2900, 1, {"type": "evacuate"}],
        ],
        "expect": [
            {"tick": 2880, "object": 1, "see": "Two plants made the bike a veteran", "level": 1},
            {"tick": 2880, "object": 4, "see": "Its rider stays regular while riding", "inside": 1, "level": 0},
            {"tick": 2920, "object": 4, "see": "The rider got off with the bike's veterancy", "inside": 0, "level": 1},
            {"tick": 2920, "object": 1, "see": "The scuttling bike's veterancy reset", "level": 0},
        ],
    }));
}

/// TEAM_LOAD_TRANSPORTS partitions every member by transport slots, largest first, into
/// the roomiest transport with room: the default team's start dozer (five slots) claims
/// the Humvee (five) though it cannot enter it, so the three Rangers board the Ambulance.
#[test]
fn script_loads_team_transports() {
    let script = json!({
        "name": "Load", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "team_load_transports", "team": "teamplayer0"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaVehicleMedic", [1250.0, 700.0, 0.0]],
            [901, 1, "AmericaVehicleHumvee", [1250.0, 800.0, 0.0]],
            [902, 1, "AmericaInfantryRanger", [1350.0, 700.0, 0.0]],
            [903, 1, "AmericaInfantryRanger", [1350.0, 720.0, 0.0]],
            [904, 1, "AmericaInfantryRanger", [1350.0, 740.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "expect": [
            {"tick": 300, "object": 902, "see": "The first Ranger rides in the Ambulance", "inside": 900},
            {"tick": 300, "object": 903, "see": "The second too", "inside": 900},
            {"tick": 300, "object": 904, "see": "The third too", "inside": 900},
        ],
    }));
}

/// A rider's exit button (MSG_EXIT with the Humvee selected) lets only that Ranger out.
#[test]
fn exit_one_rider() {
    play(json!({
        "money": [[1, 0]],
        "objects": [
            [1, "AmericaVehicleHumvee", [520.0, 560.0, 40.0]],
            [1, "AmericaInfantryRanger", [560.0, 540.0, 40.0]],
            [1, "AmericaInfantryRanger", [565.0, 580.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2, 3]}],
            [2, 1, {"type": "enter", "target": 1}],
            [150, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [151, 1, {"type": "exit", "object": 3}],
        ],
        "expect": [
            {"tick": 140, "object": 3, "see": "Both Rangers ride", "inside": 1},
            {"tick": 300, "object": 3, "see": "The chosen Ranger got out", "inside": 0},
            {"tick": 300, "object": 2, "see": "The other still rides", "inside": 1},
        ],
    }));
}

/// ChinookAIUpdate lands for wanters, carries them, then lands before evacuation.
#[test]
fn chinook_transport_flight_and_evacuation() {
    play(json!({
        "money": [[1, 0]],
        "allowed_boundaries": [],
        "objects": [
            [1, "AmericaVehicleChinook", [520.0, 560.0, 260.0]],
            [1, "AmericaInfantryRanger", [640.0, 560.0, 40.0]],
            [1, "AmericaInfantryMissileDefender", [650.0, 580.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2, 3]}],
            [2, 1, {"type": "enter", "target": 1}],
            [450, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [451, 1, {"type": "do_move_to", "position": [1050.0, 560.0, 40.0]}],
            [750, 1, {"type": "evacuate"}],
        ],
        "expect": [
            {"tick": 10, "object": 2, "see": "The Ranger waits outside while the Chinook descends", "inside": 0},
            {"tick": 440, "object": 2, "see": "The Ranger boarded after landing", "inside": 1},
            {"tick": 440, "object": 3, "see": "The Missile Defender boarded too", "inside": 1},
            {"tick": 740, "object": 1, "see": "The loaded Chinook reaches the transport destination", "near": [1050.0, 560.0], "within": 30.0},
            {"tick": 751, "object": 2, "see": "Evacuation does not release a rider in flight", "inside": 1},
            {"tick": 1100, "object": 2, "see": "The Ranger leaves alive after landing", "inside": 0, "dead": false},
            {"tick": 1100, "object": 3, "see": "The Missile Defender leaves alive too", "inside": 0, "dead": false},
            {"tick": 1300, "object": 1, "see": "The empty Chinook takes off again", "altitude": 100.0},
        ],
    }));
}

/// TransportContain::isSpecificRiderFreeToExit tests the container's layer and
/// OpenContain gives the rider that layer: a Humvee parked on Winding River's
/// KandaharBridge deck unloads its Ranger onto the deck.
#[test]
fn humvee_unloads_onto_a_bridge_deck() {
    play(json!({
        "terrain": {"map": "maps/winding river/winding river.map", "active_boundary": 0},
        "objects": [
            [1, "AmericaVehicleHumvee", [2320.0, 482.0, 0.0]],
            [1, "AmericaInfantryRanger", [2340.0, 520.0, 0.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 1, {"type": "enter", "target": 1}],
            [100, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [101, 1, {"type": "do_move_to", "position": [2060.0, 485.0, 60.0]}],
            [400, 1, {"type": "evacuate"}],
        ],
        "expect": [
            {"tick": 399, "object": 1, "see": "The loaded Humvee parked on the deck", "state": "AI_IDLE", "near": [2066.0, 485.0], "min_altitude": 30},
            {"tick": 450, "object": 2, "see": "The Ranger got out and stands on the deck", "inside": 0, "near": [2080.0, 480.0], "min_altitude": 30},
        ],
    }));
}

/// aiDoCommand keeps only the latest command while landing or taking off.
#[test]
fn chinook_deferred_orders_and_cancelled_boarding() {
    play(json!({
        "money": [[1, 0]],
        "allowed_boundaries": [],
        "objects": [
            [1, "AmericaVehicleChinook", [520.0, 560.0, 260.0]],
            [1, "AmericaInfantryRanger", [640.0, 560.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 1, {"type": "enter", "target": 1}],
            [10, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [11, 1, {"type": "do_move_to", "position": [900.0, 560.0, 40.0]}],
            [12, 1, {"type": "do_move_to", "position": [1150.0, 560.0, 40.0]}],
            [20, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [21, 1, {"type": "do_stop"}],
            [120, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [121, 1, {"type": "do_move_to", "position": [1250.0, 560.0, 40.0]}],
            [122, 1, {"type": "do_move_to", "position": [1400.0, 560.0, 40.0]}],
        ],
        "expect": [
            {"tick": 50, "object": 1, "see": "Move orders do not interrupt the descent", "state": "CHINOOK_LANDING", "near": [520.0, 560.0], "within": 30.0},
            {"tick": 125, "object": 1, "see": "Replacement orders wait for takeoff", "state": "CHINOOK_TAKING_OFF"},
            {"tick": 600, "object": 1, "see": "The latest queued destination wins", "near": [1400.0, 560.0], "within": 30.0, "altitude": 100.0},
            {"tick": 600, "object": 2, "see": "Cancelling entry leaves the Ranger alive outside", "inside": 0, "dead": false, "state": "AI_IDLE"},
        ],
    }));
}

/// TransportContain kills riders who cannot exit a flying Chinook.
#[test]
fn chinook_shot_down_with_passengers() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "AmericaVehicleChinook", [520.0, 560.0, 260.0]],
            [2, 1, "AmericaInfantryRanger", [640.0, 560.0, 40.0]],
            [10, 2, "ChinaTankGattling", [1250.0, 500.0, 40.0]],
            [11, 2, "ChinaTankGattling", [1250.0, 620.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 1, {"type": "enter", "target": 1}],
            [450, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [451, 1, {"type": "do_move_to", "position": [1050.0, 560.0, 40.0]}],
            [452, 2, {"type": "create_selected_group", "new_group": true, "objects": [10, 11]}],
            [453, 2, {"type": "do_attack_object", "target": 1}],
        ],
        "expect": [
            {"tick": 440, "object": 2, "see": "The Ranger boarded before the flight into enemy fire", "inside": 1},
            {"tick": 1100, "object": 10, "see": "The enemy intercepted the transport", "min_shots": 1},
            {"tick": 1100, "object": 1, "see": "The transport completed its crash", "removed": true},
            {"tick": 1100, "object": 2, "see": "The passenger did not survive a transport loss in flight", "removed": true},
        ],
    }));
}

/// CombatDrop leaves non-rappellers aboard and defers replacement orders until the drop finishes.
#[test]
fn chinook_combat_drop_terrain_and_deferred_orders() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, "AmericaVehicleChinook", [520.0, 560.0, 260.0]],
            [1, "AmericaInfantryRanger", [640.0, 560.0, 40.0]],
            [1, "AmericaInfantryMissileDefender", [650.0, 580.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2, 3]}],
            [2, 1, {"type": "enter", "target": 1}],
            [450, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [451, 1, {"type": "combat_drop", "target": null, "position": [1050.0, 560.0, 40.0]}],
            [650, 1, {"type": "do_move_to", "position": [1250.0, 560.0, 40.0]}],
            [651, 1, {"type": "do_move_to", "position": [1450.0, 560.0, 40.0]}],
        ],
        "expect": [
            {"tick": 440, "object": 2, "see": "The Ranger is aboard before combat drop", "inside": 1},
            {"tick": 640, "object": 1, "see": "The Chinook holds while the Ranger rappels", "state": "CHINOOK_COMBAT_DROP"},
            {"tick": 1000, "object": 2, "see": "The Ranger survives the terrain drop", "inside": 0, "dead": false, "near": [1050.0, 560.0], "within": 60.0},
            {"tick": 1000, "object": 3, "see": "The Missile Defender cannot rappel", "inside": 1, "dead": false},
            {"tick": 1100, "object": 1, "see": "The latest deferred order runs after the drop", "near": [1450.0, 560.0], "within": 30.0},
        ],
    }));
}

/// AIRappelState kills two occupants at the cost of one Ranger, then captures the bunker.
#[test]
fn chinook_combat_drop_occupied_building() {
    let mut kill_fx = 0;
    crate::common::play_observing(
        json!({
            "allowed_boundaries": [],
            "objects": [
                [1, 1, "AmericaVehicleChinook", [520.0, 560.0, 260.0]],
                [2, 1, "AmericaInfantryRanger", [640.0, 540.0, 40.0]],
                [3, 1, "AmericaInfantryRanger", [640.0, 560.0, 40.0]],
                [4, 1, "AmericaInfantryRanger", [640.0, 580.0, 40.0]],
                [9, 1000, "CivilianBunker01", [1050.0, 560.0, 40.0]],
                [10, 2, "AmericaInfantryRanger", [1160.0, 540.0, 40.0]],
                [11, 2, "AmericaInfantryRanger", [1160.0, 560.0, 40.0]],
                [12, 2, "AmericaInfantryRanger", [1160.0, 580.0, 40.0]],
            ],
            "messages": [
                [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2, 3, 4]}],
                [1, 2, {"type": "create_selected_group", "new_group": true, "objects": [10, 11, 12]}],
                [2, 1, {"type": "enter", "target": 1}],
                [2, 2, {"type": "enter", "target": 9}],
                [450, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
                [451, 1, {"type": "combat_drop", "target": 9, "position": [1050.0, 560.0, 40.0]}],
            ],
            "expect": [
                {"tick": 440, "object": 9, "see": "Enemy infantry hold the bunker before the drop", "player": 2},
                {"tick": 440, "object": 4, "see": "All three attackers boarded", "inside": 1},
                {"tick": 1100, "object": 1, "see": "The Chinook finishes the building drop", "state": "AI_IDLE"},
                {"tick": 1100, "object": 9, "see": "The survivors capture the cleared bunker", "player": 1},
                {"tick": 1100, "object": 4, "see": "The Ranger who kills two defenders sacrifices himself", "removed": true},
                {"tick": 1100, "object": 2, "see": "The next Ranger enters alive", "inside": 9, "dead": false},
                {"tick": 1100, "object": 3, "see": "The last Ranger also enters", "inside": 9, "dead": false},
                {"tick": 1100, "object": 10, "see": "The first defender was killed", "removed": true},
                {"tick": 1100, "object": 11, "see": "The second defender was killed", "removed": true},
                {"tick": 1100, "object": 12, "see": "The third defender was killed", "removed": true},
            ],
        }),
        |_, _, effects| {
            kill_fx += effects
                .iter()
                .filter(|e| e.fx == "FX_RangerCombatDropKill")
                .count();
        },
    );
    // CombatDropKillFX plays on the bunker for each Ranger who killed defenders.
    if crate::common::vfs().is_some() {
        assert_eq!(kill_fx, 2);
    }
}

/// Losing the Chinook releases rappellers and kills passengers who cannot rappel.
#[test]
fn chinook_combat_drop_transport_loss() {
    play(json!({
        "initial_health": [[1, 11]],
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "AmericaVehicleChinook", [520.0, 560.0, 260.0]],
            [2, 1, "AmericaInfantryRanger", [640.0, 540.0, 40.0]],
            [3, 1, "AmericaInfantryRanger", [640.0, 560.0, 40.0]],
            [4, 1, "AmericaInfantryRanger", [640.0, 580.0, 40.0]],
            [5, 1, "AmericaInfantryMissileDefender", [650.0, 600.0, 40.0]],
            [10, 2, "ChinaTankGattling", [1250.0, 500.0, 40.0]],
            [11, 2, "ChinaTankGattling", [1250.0, 620.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2, 3, 4, 5]}],
            [2, 1, {"type": "enter", "target": 1}],
            [450, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [451, 1, {"type": "combat_drop", "target": null, "position": [850.0, 560.0, 40.0]}],
            [650, 2, {"type": "create_selected_group", "new_group": true, "objects": [10, 11]}],
            [651, 2, {"type": "do_attack_object", "target": 1}],
        ],
        "expect": [
            {"tick": 440, "object": 5, "see": "The Missile Defender is aboard before combat drop", "inside": 1},
            {"tick": 670, "object": 1, "see": "The Chinook is dropping during interception", "state": "CHINOOK_COMBAT_DROP"},
            {"tick": 720, "object": 3, "see": "A Ranger outside survives the interception", "inside": 0, "dead": false},
            {"tick": 730, "object": 1, "see": "The transport dies over the drop zone", "dead": true},
            {"tick": 1100, "object": 1, "see": "The transport completed its crash", "removed": true},
            {"tick": 1100, "object": 5, "see": "A passenger who cannot rappel dies with the transport", "removed": true},
            {"tick": 1100, "object": 3, "see": "An outside rappeller reaches the ground", "inside": 0, "dead": false, "altitude": 0.0},
        ],
    }));
}

/// OverlordContain's redirection: once the Battle Bunker upgrade puts the bunker on
/// the Overlord, Red Guards ordered into the Overlord ride in the bunker
/// (`getRedirectedContain`), fire out of it at an approaching Ranger through the
/// Overlord's PassengersAllowedToFire, and leave the bunker when the Overlord is
/// evacuated.
#[test]
fn overlord_battle_bunker_takes_the_overlords_riders() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "ChinaTankOverlord", [500.0, 560.0, 40.0]],
            [2, 1, "ChinaInfantryRedguard", [450.0, 620.0, 40.0]],
            [3, 1, "ChinaInfantryRedguard", [460.0, 630.0, 40.0]],
            [4, 2, "AmericaInfantryRanger", [760.0, 560.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_ChinaOverlordBattleBunker"}],
            [470, 1, {"type": "create_selected_group", "new_group": true, "objects": [2, 3]}],
            [471, 1, {"type": "enter", "target": 1}],
            [650, 2, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [651, 2, {"type": "do_move_to", "position": [580.0, 560.0, 40.0]}],
            [1100, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1101, 1, {"type": "evacuate"}],
        ],
        "construction": {"players": [{"player": 1, "money": 5000}, {"player": 2, "money": 0}], "shroud_disabled": true},
        "expect": [
            {"tick": 640, "object": 2, "see": "The Red Guard rides in the bunker, not the Overlord", "inside": 5},
            {"tick": 640, "object": 3, "see": "So does the second", "inside": 5},
            {"tick": 640, "object": 5, "see": "The bunker rides on the Overlord", "inside": 1, "unit": "ChinaTankOverlordBattleBunker"},
            {"tick": 1095, "object": 2, "see": "The bunkered Red Guards fire out at the Ranger", "min_shots": 1},
            {"tick": 1200, "object": 2, "see": "Evacuating the Overlord empties the bunker", "inside": 0},
            {"tick": 1200, "object": 5, "see": "The bunker stays on the Overlord", "inside": 1},
        ],
    }));
}

/// OverlordContain's PassengersInTurret: the Overlord's FIREPOINT01 sits behind its
/// turret, so the Battle Bunker, placed as it arrives
/// (`getSingleLogicalBonePositionOnTurret`), rides where the turret points. With the
/// turret turned north at a ground target the bunker sits south of the turret, not
/// behind the chassis.
#[test]
fn overlord_bunker_rides_behind_its_turned_turret() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "ChinaTankOverlord", [500.0, 560.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_ChinaOverlordBattleBunker"}],
            [3, 1, {"type": "do_force_attack_ground", "position": [500.0, 700.0, 40.0]}],
        ],
        "construction": {"players": [{"player": 1, "money": 5000}], "shroud_disabled": true},
        "expect": [
            {"tick": 520, "object": 14, "see": "The bunker rides behind the turret, which points north", "unit": "ChinaTankOverlordBattleBunker", "inside": 1, "near": [505.5, 550], "within": 1, "facing": 92},
        ],
    }));
}

/// OpenContain::monitorConditionChanges: a standing Overlord does not move, but its
/// firing changes its model conditions, which redeploys the Battle Bunker at the
/// turret's turned fire point.
#[test]
fn standing_overlord_bunker_follows_its_firing_turret() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "ChinaTankOverlord", [500.0, 560.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_ChinaOverlordBattleBunker"}],
            [500, 1, {"type": "do_force_attack_ground", "position": [500.0, 700.0, 40.0]}],
        ],
        "construction": {"players": [{"player": 1, "money": 5000}], "shroud_disabled": true},
        "expect": [
            {"tick": 495, "object": 2, "see": "The bunker rides behind the chassis", "unit": "ChinaTankOverlordBattleBunker", "inside": 1, "near": [490, 565], "within": 1, "facing": 0},
            {"tick": 650, "object": 2, "see": "Firing north, the turret has carried it round", "near": [505.5, 550], "within": 1, "facing": 92},
        ],
    }));
}

/// OverlordContain::onCapture: a stolen Overlord's Battle Bunker, the front of its own
/// contain list, changes sides with it (Object::setTeam). The Overlord is busy shelling
/// the ground while the Hijacker walks up; he starts with the Overlord's edge inside his
/// ShroudClearingRange, since a human player cannot hijack what he does not see.
#[test]
fn hijacked_overlord_takes_its_bunker_along() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, 2, "ChinaTankOverlord", [500.0, 560.0, 40.0]],
            [2, 1, "GLAInfantryHijacker", [720.0, 560.0, 40.0]],
        ],
        "messages": [
            [1, 2, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 2, {"type": "queue_upgrade", "upgrade": "Upgrade_ChinaOverlordBattleBunker"}],
            [490, 2, {"type": "do_force_attack_ground", "position": [500.0, 420.0, 40.0]}],
            [500, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [501, 1, {"type": "enter", "target": 1}],
        ],
        "construction": {"players": [{"player": 1, "money": 0}, {"player": 2, "money": 5000}], "shroud_disabled": true},
        "expect": [
            {"tick": 495, "object": 3, "see": "The bunker rides on China's Overlord", "unit": "ChinaTankOverlordBattleBunker", "inside": 1, "player": 2},
            {"tick": 900, "object": 1, "see": "The Hijacker stole the Overlord", "player": 1},
            {"tick": 900, "object": 3, "see": "and its bunker with it", "inside": 1, "player": 1},
        ],
    }));
}

/// The Battle Bus's WeaponBonusPassedToPassengers: a Rebel firing from a frenzied bus
/// adds the bus's FRENZY_ONE to his own weapon bonus (Weapon::computeBonus), so he hits
/// for 5.5 instead of the 5 a Rebel in an ordinary bus deals.
#[test]
fn battle_bus_passes_its_frenzy_to_its_riders() {
    let script = json!({
        "name": "Frenzy", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "team_use_command_button_on_nearest_type", "team": "teamplayer0",
            "ability": "Command_Frenzy", "object_type": "GLAVehicleBattleBus"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionChinaTankGeneral", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "GLAVehicleBattleBus", [1100.0, 700.0, 0.0]],
            [901, 1, "GLAVehicleBattleBus", [1900.0, 1100.0, 0.0]],
            [902, 1, "GLAInfantryRebel", [1100.0, 670.0, 0.0]],
            [903, 1, "GLAInfantryRebel", [1900.0, 1070.0, 0.0]],
            [904, 2, "AmericaInfantryRanger", [1100.0, 790.0, 0.0]],
            [905, 2, "AmericaInfantryRanger", [1900.0, 1190.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [902]}],
            [2, 1, {"type": "enter", "target": 900}],
            [3, 1, {"type": "create_selected_group", "new_group": true, "objects": [903]}],
            [4, 1, {"type": "enter", "target": 901}],
        ],
        "expect": [
            {"tick": 34, "object": 900, "see": "The near bus is frenzied", "bonuses": ["FRENZY_ONE"]},
            {"tick": 34, "object": 902, "see": "with its Rebel aboard", "inside": 900},
            {"tick": 166, "object": 904, "see": "Its Rebel's hits take 5.5 each", "health": 97.5},
            {"tick": 166, "object": 905, "see": "the other bus's Rebel's take 5", "health": 105},
        ],
    }));
}

/// TransportContain's Patch 1.01 fix (`Weapon::transferNextShotStatsFrom`): Jarmen Kell
/// carries his vehicle snipe's 30 second reload onto a Combat Bike. Having sniped one
/// Humvee on foot, he boards a bike, which takes his weapon set (its Rebel's instant
/// evacuation also puts him out, as in `combat_bike_second_rider_empties_the_bike`),
/// and the bike is ordered to snipe a second: it waits out Kell's reload before the
/// second driver dies.
#[test]
fn jarmen_kell_carries_his_snipe_reload_onto_a_combat_bike() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "GLAInfantryJarmenKell", [1250.0, 700.0, 40.0]],
            [2, 2, "AmericaVehicleHumvee", [1420.0, 700.0, 40.0]],
            [3, 2, "AmericaVehicleHumvee", [1420.0, 900.0, 40.0]],
            [4, 1, "GLAVehicleCombatBike", [1250.0, 780.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_weapon_at_object", "slot": 1, "target": 2, "max_shots": 1}],
            [150, 1, {"type": "enter", "target": 4}],
            [300, 1, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [301, 1, {"type": "do_weapon_at_object", "slot": 1, "target": 3, "max_shots": 1}],
        ],
        "expect": [
            {"tick": 100, "object": 2, "see": "Kell sniped the first Humvee's driver", "player": 1000},
            {"tick": 300, "object": 1, "see": "and boarded the bike", "inside": 4},
            {"tick": 800, "object": 3, "see": "The bike's snipe still reloads", "player": 2},
            {"tick": 1000, "object": 3, "see": "until Kell's 30 seconds are up", "player": 1000},
        ],
    }));
}

/// A Listening Outpost comes with two Tank Hunters aboard and turns stealthy while it
/// stands still (InnateStealth after StealthDelay). An enemy Crusader drives up unaware.
/// Once the riders open fire from inside (PassengersAllowedToFire), RIDERS_ATTACKING
/// reveals the outpost, and the Crusader, now idle, attacks it.
#[test]
fn listening_outpost_riders_give_it_away() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "ChinaVehicleListeningOutpost", [1000, 1000, 40.0]],
            [2, 2, "AmericaTankCrusader", [1400, 1000, 40.0]],
        ],
        "messages": [
            [1, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [100, 2, {"type": "do_move_to", "position": [1150, 1000, 40]}],
        ],
        "expect": [
            {"tick": 5, "object": 3, "see": "A Tank Hunter rides inside", "unit": "ChinaInfantryTankHunter", "inside": 1},
            {"tick": 90, "object": 1, "see": "The parked outpost is stealthed", "stealthed": true},
            {"tick": 368, "object": 1, "see": "and stays hidden while the Crusader drives up", "stealthed": true, "health": 240},
            {"tick": 380, "object": 3, "see": "The riders attack it from inside", "state": "AI_ATTACK_OBJECT", "inside": 1},
            {"tick": 380, "object": 1, "see": "which reveals the outpost", "stealthed": false},
            {"tick": 392, "object": 2, "see": "The Crusader, idle at its destination, attacks it", "state": "AI_ATTACK_OBJECT", "shots": 1},
        ],
    }));
}

/// A Helix carrying a Tank Hunter lifts off and guns at an enemy Crusader below with its
/// minigun, while the rider inside holds fire (HelixContain PassengersAllowedToFire =
/// No). The Helix's own ProductionUpdate builds Upgrade_ChinaHelixBattleBunker
/// (ObjectCreationUpgrade attaches the ChinaHelixBattleBunker), and PassengersFireUpgrade
/// lets the rider fire its missiles from the air.
#[test]
fn helix_battle_bunker_lets_its_rider_fire() {
    play(json!({
        "money": [[1, 1000], [2, 0]],
        "objects": [
            [1, 1, "ChinaVehicleHelix", [1000, 1000, 40.0]],
            [2, 1, "ChinaInfantryTankHunter", [1040, 1000, 40.0]],
            [3, 2, "AmericaTankCrusader", [1080, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 1, {"type": "enter", "target": 1}],
            [3, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [4, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_ChinaHelixBattleBunker"}],
        ],
        "expect": [
            {"tick": 100, "object": 1, "see": "The airborne Helix guns at the Crusader", "state": "AI_ATTACK_OBJECT", "min_altitude": 90, "queued": 1},
            {"tick": 440, "object": 2, "see": "Its rider holds fire inside", "state": "AI_IDLE", "inside": 1, "shots": 0},
            {"tick": 470, "object": 5, "see": "The finished upgrade attached the battle bunker", "unit": "ChinaHelixBattleBunker", "near": [976, 1024], "within": 1},
            {"tick": 510, "object": 2, "see": "Now the rider fires from the Helix", "state": "AI_ATTACK_OBJECT", "inside": 1, "shots": 1},
        ],
    }));
}

/// Stock garrison: two Rebels garrison a GLA Palace (GarrisonContain) and fire from
/// its garrison points at a Ranger that comes within their range.
#[test]
fn rebels_garrisoned_in_a_palace_fire_from_it() {
    play(json!({
        "objects": [
            [1, 1, "GLAPalace", [700, 1000, 40.0]],
            [2, 1, "GLAInfantryRebel", [700, 1150, 40.0]],
            [3, 1, "GLAInfantryRebel", [720, 1150, 40.0]],
            [4, 2, "AmericaInfantryRanger", [1000, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2, 3]}],
            [2, 1, {"type": "enter", "target": 1}],
            [3, 2, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [4, 2, {"type": "do_move_to", "position": [820, 1000, 40.0]}],
        ],
        "expect": [
            {"tick": 300, "object": 2, "see": "The garrisoned Rebel fires from a garrison point", "inside": 1, "state": "AI_ATTACK_OBJECT", "near": [738, 1044], "within": 2},
            {"tick": 300, "object": 4, "see": "The Ranger is hit", "health": 161.25},
        ],
    }));
}
