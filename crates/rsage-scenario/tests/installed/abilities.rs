//! Stock special abilities: charges, hacks, disguise and capture.
//! Skips without RSAGE_PROFILE.
use crate::common::play;
use serde_json::json;

/// A Tank Hunter sticks TNT on a power plant, Colonel Burton plants a remote charge and
/// sets it off, a second Burton's timed charge blows a barracks, and a Rebel's booby trap
/// kills the Ranger trying to capture the stash.
#[test]
fn charges() {
    play(json!({
        "money": [[1, 3000], [2, 5000]],
        "objects": [
            [1, 1, "ChinaInfantryTankHunter", [1150.0, 1000.0, 40.0]],
            [2, 2, "AmericaPowerPlant", [1000.0, 1300.0, 40.0]],
            [3, 1, "AmericaInfantryColonelBurton", [1450.0, 1000.0, 40.0]],
            [4, 2, "ChinaPowerPlant", [1600.0, 1300.0, 40.0]],
            [5, 1, "AmericaInfantryColonelBurton", [1450.0, 600.0, 40.0]],
            [6, 2, "ChinaPowerPlant", [1600.0, 400.0, 40.0]],
            [7, 1, "GLABarracks", [1000.0, 1900.0, 40.0]],
            [8, 1, "GLAInfantryRebel", [1150.0, 1650.0, 40.0]],
            [9, 1, "GLASupplyStash", [1300.0, 1900.0, 40.0]],
            [10, 2, "AmericaBarracks", [1900.0, 2000.0, 40.0]],
            [11, 2, "AmericaInfantryRanger", [1700.0, 1700.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [7]}],
            [1, 2, {"type": "create_selected_group", "new_group": true, "objects": [10]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_GLAInfantryRebelBoobyTrapAttack"}],
            [2, 2, {"type": "queue_upgrade", "upgrade": "Upgrade_InfantryCaptureBuilding"}],
            [72, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [73, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityColonelBurtonRemoteCharges", "target": 4, "source": null}],
            [74, 1, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [75, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityColonelBurtonTimedCharges", "target": 6, "source": null}],
            [300, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [301, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityTankHunterTNTAttack", "target": 2, "source": null}],
            [600, 1, {"type": "do_special_power", "power": "SpecialAbilityColonelBurtonRemoteCharges", "source": 3, "option": 0}],
            [1500, 1, {"type": "create_selected_group", "new_group": true, "objects": [8]}],
            [1501, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityBoobyTrap", "target": 9, "source": null}],
            [2000, 2, {"type": "create_selected_group", "new_group": true, "objects": [11]}],
            [2001, 2, {"type": "do_special_power_at_object", "power": "SpecialAbilityRangerCaptureBuilding", "target": 9, "source": null}],
        ],
        "expect": [
            {"tick": 590, "object": 4, "see": "Burton's remote charge sits on the Chinese power plant", "health": 1500.0},
            {"tick": 650, "object": 4, "see": "Detonated by Burton, the remote charge destroys the plant", "removed": true},
            {"tick": 1000, "object": 2, "see": "The Tank Hunter's TNT went off ten seconds after he planted it", "health": 650.0},
            {"tick": 1200, "object": 6, "see": "The timed charge destroyed the second plant", "removed": true},
            {"tick": 3000, "object": 9, "see": "The Ranger trying to capture the stash set off the Rebel's booby trap", "health": 1800.0, "player": 1},
        ],
    }));
}

/// A Hacker walks up to an enemy power plant, unpacks his laptop and keeps it disabled;
/// one Black Lotus steals $1000 from the supply center, another freezes a Humvee for 15
/// seconds.
#[test]
fn china_hackers() {
    play(json!({
        "money": [[1, 0], [2, 3000]],
        "objects": [
            [1, 1, "ChinaInfantryHacker", [1000, 1000, 40.0]],
            [2, 2, "AmericaPowerPlant", [1000, 1300, 40.0]],
            [3, 1, "ChinaInfantryBlackLotus", [1600, 1000, 40.0]],
            [4, 2, "AmericaSupplyCenter", [1600, 1350, 40.0]],
            [5, 1, "ChinaInfantryBlackLotus", [2200, 1000, 40.0]],
            [6, 2, "AmericaVehicleHumvee", [2200, 1250, 40.0]],
        ],
        "messages": [
            [71, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [72, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityHackerDisableBuilding", "target": 2, "source": null}],
            [73, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [74, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityBlackLotusStealCashHack", "target": 4, "source": null}],
            [75, 1, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [76, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityBlackLotusDisableVehicleHack", "target": 6, "source": null}],
        ],
        "expect": [
            {"tick": 300, "object": 6, "see": "The Humvee is frozen by the Black Lotus's hack", "hacked": true},
            {"tick": 300, "object": 2, "see": "The Hacker is still unpacking; the plant still powers its owner", "hacked": false, "power": 5},
            {"tick": 700, "object": 2, "see": "The Hacker keeps the power plant disabled; its owner has no power", "hacked": true, "power": 0},
            {"tick": 700, "object": 3, "see": "The Black Lotus stole $1000 and gained experience", "money": 1000, "experience": 20},
            {"tick": 700, "object": 4, "see": "The supply center's owner lost $1000", "money": 2000},
            {"tick": 900, "object": 6, "see": "The Humvee recovered after 15 seconds", "hacked": false},
        ],
    }));
}

/// A Hacker unpacks his laptop in the field and earns $5 every two seconds; told to move,
/// he packs up first.
#[test]
fn china_internet_hack() {
    play(json!({
        "money": [[1, 0]],
        "objects": [
            [1, 1, "ChinaInfantryHacker", [1000, 1000, 40.0]],
            [2, 1, "ChinaInternetCenter", [1500, 1000, 40.0]],
            [3, 1, "ChinaInfantryHacker", [1500, 1250, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "internet_hack"}],
            [3, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [4, 1, {"type": "enter", "target": 2}],
            [1200, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1201, 1, {"type": "do_move_to", "position": [1200.0, 1000.0, 40.0]}],
        ],
        "expect": [
            {"tick": 1200, "object": 1, "see": "The field Hacker has hacked $5 every two seconds (with the other Hacker's share)", "experience": 15, "money": 85},
            {"tick": 1200, "object": 3, "see": "The second Hacker sits in the Internet Center", "inside": 2},
            {"tick": 1350, "object": 1, "see": "Told to move, the Hacker is still packing his laptop", "near": [1000.0, 1000.0], "within": 1.0},
            {"tick": 1500, "object": 1, "see": "Packed up, the Hacker walks to the ordered point", "state": "AI_MOVE_TO"},
            {"tick": 1500, "object": 3, "see": "The Internet Center Hacker keeps earning", "experience": 7, "money": 110},
        ],
    }));
}

/// A GLA Bomb Truck disguises itself as an enemy Humvee, drives past another Humvee that
/// does not shoot it, and is revealed only when it reaches the power plant it blows up.
#[test]
fn bomb_truck_disguise() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "GLAVehicleBombTruck", [1150, 800, 40.0]],
            [2, 2, "AmericaVehicleHumvee", [1900, 700, 40.0]],
            [3, 2, "AmericaPowerPlant", [1000, 1300, 40.0]],
            [4, 2, "AmericaVehicleHumvee", [1120, 1080, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [100, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityDisguiseAsVehicle", "target": 2, "source": null}],
            [200, 1, {"type": "do_attack_object", "target": 3}],
        ],
        "expect": [
            {"tick": 450, "object": 4, "see": "Disguised, the truck drove past this Humvee without being shot", "shots": 0},
            {"tick": 450, "object": 1, "see": "The truck is untouched as it reaches the plant", "health": 220.0},
            {"tick": 600, "object": 3, "see": "Revealed at the plant, the truck blew it up", "removed": true},
        ],
    }));
}

/// A Ranger with the capture upgrade walks to an enemy power plant and takes it after
/// about 23 seconds.
#[test]
fn ranger_capture() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "objects": [
            [1, 1, "AmericaBarracks", [1000.0, 1000.0, 40.0]],
            [2, 1, "AmericaPowerPlant", [1000.0, 1300.0, 40.0]],
            [3, 1, "AmericaInfantryRanger", [1150.0, 1000.0, 40.0]],
            [4, 2, "AmericaPowerPlant", [1300.0, 1000.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_InfantryCaptureBuilding"}],
            [1700, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [1701, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityRangerCaptureBuilding", "target": 4, "source": null}],
        ],
        "expect": [
            {"tick": 1650, "object": 4, "see": "The plant still belongs to the enemy", "player": 2},
            {"tick": 2900, "object": 4, "see": "The Ranger captured the power plant", "player": 1, "power": 10},
        ],
    }));
}
