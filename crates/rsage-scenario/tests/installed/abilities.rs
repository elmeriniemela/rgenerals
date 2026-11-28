//! Stock special abilities: charges, hacks, disguise and capture.
//! Skips without the local content profile.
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
            {"tick": 650, "object": 4, "see": "Detonated by Burton, the remote charge destroyed the plant", "removed": true},
            {"tick": 1300, "object": 6, "see": "The timed charge destroyed the second plant", "removed": true},
            {"tick": 3000, "object": 9, "see": "The Rebel's booby trap killed the Ranger trying to capture the stash", "health": 1800.0, "player": 1},
        ],
    }));
}

/// Colonel Burton, touching an enemy plant behind him, is ordered to plant a remote charge:
/// he faces it (AIFaceState) for a frame before unpacking (aiBusy) cuts the face state
/// short, and the locomotor keeps turning him during the unpack. The detonate button is
/// grayed until a charge exists, the remote charge button while he is at his target
/// (isPowerCurrentlyInUse); the timed charge button stays usable.
#[test]
fn burton_faces_his_target_and_grays_his_buttons() {
    let (detonate, remote, timed) = (
        "Command_ColonelBurtonDetonateCharges",
        "Command_ColonelBurtonRemoteDemoCharge",
        "Command_ColonelBurtonTimedDemoCharge",
    );
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [3, 1, "AmericaInfantryColonelBurton", [1333.0, 1000.0, 40.0]],
            [4, 2, "ChinaPowerPlant", [1300.0, 1000.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [10, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityColonelBurtonRemoteCharges", "target": 4, "source": null}],
        ],
        "expect": [
            {"tick": 5, "object": 3, "see": "No charge to detonate yet", "button": [detonate, "Restricted"]},
            {"tick": 5, "object": 3, "see": "The remote charge button is ready", "button": [remote, "Ready"]},
            {"tick": 11, "object": 3, "see": "Touching the plant, he turns to face it", "state": "AI_FACE_OBJECT", "facing": 0.0},
            {"tick": 12, "object": 3, "see": "Unpacking replaces the face state", "state": "AI_BUSY"},
            {"tick": 22, "object": 3, "see": "He keeps turning while he unpacks", "state": "AI_BUSY", "facing": 181.0},
            {"tick": 30, "object": 3, "see": "The remote charge button is in use", "button": [remote, "Restricted"]},
            {"tick": 30, "object": 3, "see": "The timed charge button is not", "button": [timed, "Ready"]},
            {"tick": 30, "object": 3, "see": "Still nothing to detonate", "button": [detonate, "Restricted"]},
            {"tick": 250, "object": 3, "see": "The charge is planted; he flees and may detonate it", "state": "AI_MOVE_TO", "near": [1398.0, 1001.0], "within": 3.0, "button": [detonate, "Ready"]},
            {"tick": 250, "object": 5, "see": "The plant carries the remote charge icon", "unit": "RemoteC4Charge", "charge": [4, 0]},
        ],
    }));
}

/// Colonel Burton plants a timed charge (LifetimeUpdate 20 seconds) on an enemy plant:
/// Drawable::drawBombed counts its clock icon down over the plant, one frame per whole
/// second left.
#[test]
fn burton_timed_charge_counts_down_over_its_target() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [3, 1, "AmericaInfantryColonelBurton", [1333.0, 1000.0, 40.0]],
            [4, 2, "ChinaPowerPlant", [1300.0, 1000.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [10, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityColonelBurtonTimedCharges", "target": 4, "source": null}],
        ],
        "expect": [
            {"tick": 300, "object": 5, "see": "Sixteen seconds are left on the plant's charge", "unit": "TimedC4Charge", "charge": [4, 16]},
            {"tick": 600, "object": 5, "see": "then six", "charge": [4, 6]},
        ],
    }));
}

/// Saboteurs slip into enemy buildings and are spent: the power plant leaves its owner
/// without power for 30 seconds, the supply center loses $1000 to the GLA, the barracks
/// is hacked for 30 seconds and the Internet Center for 15, and a fake barracks is
/// destroyed (the `Sabotage*CrateCollide` modules).
#[test]
fn gla_saboteurs() {
    play(json!({
        "money": [[1, 0], [2, 3000]],
        "objects": [
            [1, 1, "GLAInfantrySaboteur", [1000, 1000, 40.0]],
            [2, 2, "AmericaPowerPlant", [1000, 1300, 40.0]],
            [3, 1, "GLAInfantrySaboteur", [1600, 1000, 40.0]],
            [4, 2, "AmericaSupplyCenter", [1600, 1350, 40.0]],
            [5, 1, "GLAInfantrySaboteur", [2200, 1000, 40.0]],
            [6, 2, "AmericaBarracks", [2200, 1300, 40.0]],
            [7, 1, "GLAInfantrySaboteur", [1000, 2000, 40.0]],
            [8, 2, "ChinaInternetCenter", [1000, 2350, 40.0]],
            [9, 1, "GLAInfantrySaboteur", [1600, 2000, 40.0]],
            [10, 2, "FakeGLABarracks", [1600, 2300, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "enter", "target": 2}],
            [3, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [4, 1, {"type": "enter", "target": 4}],
            [5, 1, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [6, 1, {"type": "enter", "target": 6}],
            [7, 1, {"type": "create_selected_group", "new_group": true, "objects": [7]}],
            [8, 1, {"type": "enter", "target": 8}],
            [9, 1, {"type": "create_selected_group", "new_group": true, "objects": [9]}],
            [10, 1, {"type": "enter", "target": 10}],
        ],
        "expect": [
            {"tick": 10, "object": 2, "see": "The power plant runs", "power": 5},
            {"tick": 300, "object": 1, "see": "The power plant's Saboteur is spent", "removed": true},
            {"tick": 300, "object": 2, "see": "Its owner has no power", "power": 0},
            {"tick": 500, "object": 3, "see": "So is the supply center's", "removed": true},
            {"tick": 500, "object": 4, "see": "The supply center's owner lost $1000", "money": 2000},
            {"tick": 300, "object": 6, "see": "The barracks is hacked", "hacked": true},
            {"tick": 1300, "object": 2, "see": "The power is back after 30 seconds", "power": 5},
            {"tick": 500, "object": 8, "see": "The Internet Center is hacked", "hacked": true},
            {"tick": 500, "object": 10, "see": "The fake barracks is destroyed", "removed": true},
            {"tick": 1000, "object": 8, "see": "The Internet Center recovered", "hacked": false},
            {"tick": 1300, "object": 6, "see": "The barracks recovered", "hacked": false},
        ],
        "allowed_boundaries": [],
    }));
}

/// A Terrorist climbs into a civilian sedan and makes it a car bomb of his own player;
/// ordered at an enemy barracks it blows up against it. A Hijacker steals an enemy Humvee
/// and rides hidden inside it; when the Crusader that now sees it as an enemy destroys
/// it, he steps out where it was.
#[test]
fn gla_car_bomb_and_hijacker() {
    play(json!({
        "objects": [
            [1, 1, "GLAInfantryTerrorist", [1000, 1000, 40.0]],
            [2, 3, "CarSedan01", [1000, 1150, 40.0]],
            [3, 1, "GLAInfantryHijacker", [1600, 1115, 40.0]],
            [4, 2, "AmericaVehicleHumvee", [1600, 1150, 40.0]],
            [5, 2, "AmericaTankCrusader", [1600, 1330, 40.0]],
            [6, 2, "AmericaBarracks", [1000, 1700, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "enter", "target": 2}],
            [3, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [4, 1, {"type": "enter", "target": 4}],
            [300, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [301, 1, {"type": "do_attack_object", "target": 6}],
        ],
        "expect": [
            {"tick": 299, "object": 1, "see": "The Terrorist is spent", "removed": true},
            {"tick": 299, "object": 2, "see": "The sedan is his car bomb", "player": 1},
            {"tick": 60, "object": 4, "see": "The Humvee is the GLA's", "player": 1},
            {"tick": 60, "object": 3, "see": "The Hijacker rides inside it", "inside": 4},
            {"tick": 900, "object": 2, "see": "The car bomb blew up", "removed": true},
            {"tick": 900, "object": 6, "see": "at the barracks", "health": 329.6988},
            {"tick": 900, "object": 4, "see": "The Crusader destroyed the stolen Humvee", "removed": true},
            {"tick": 900, "object": 3, "see": "The Hijacker stepped out", "inside": 0},
        ],
        "allowed_boundaries": [],
    }));
}

/// A Hacker walks up to an enemy power plant, unpacks his laptop (busy: SpecialAbilityUpdate's
/// aiBusy) and keeps it disabled;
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
            {"tick": 300, "object": 1, "see": "Unpacking his laptop, the Hacker is busy and acquires nothing", "state": "AI_BUSY"},
            {"tick": 300, "object": 6, "see": "The Humvee is frozen by the Black Lotus's hack", "hacked": true},
            {"tick": 700, "object": 2, "see": "The Hacker keeps the power plant disabled; its owner has no power", "hacked": true, "power": 0},
            {"tick": 700, "object": 3, "see": "The Black Lotus stole $1000 and gained experience", "money": 1000, "experience": 20},
            {"tick": 700, "object": 4, "see": "The supply center's owner lost $1000", "money": 2000},
            {"tick": 1000, "object": 6, "see": "The Humvee recovered after 15 seconds", "hacked": false},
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
            {"tick": 1200, "object": 1, "see": "The field Hacker has been hacking", "experience": 15},
            {"tick": 1200, "object": 3, "see": "The second Hacker sits in the Internet Center", "inside": 2},
            {"tick": 1350, "object": 1, "see": "Told to move, the Hacker is still packing his laptop", "near": [1000.0, 1000.0], "within": 1.0},
            {"tick": 1500, "object": 1, "see": "Packed up, the Hacker walks to the ordered point", "state": "AI_MOVE_TO"},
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

/// A Ranger captures a neutral oil derrick (AutoDepositUpdate): its first deposit period
/// has passed, so the capture pays the $1000 InitialCaptureBonus at once and restarts
/// the timer; then the derrick pays $200 every 12 seconds.
#[test]
fn ranger_captures_an_oil_derrick() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "objects": [
            [1, 1, "AmericaBarracks", [1000.0, 1000.0, 40.0]],
            [2, 1, "AmericaPowerPlant", [1000.0, 1300.0, 40.0]],
            [3, 1, "AmericaInfantryRanger", [1150.0, 1000.0, 40.0]],
            [4, 1000, "TechOilDerrick", [1300.0, 1000.0, 40.0]],
            [5, 2, "ChinaInfantryBlackLotus", [1600.0, 1000.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_InfantryCaptureBuilding"}],
            [1700, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [1701, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityRangerCaptureBuilding", "target": 4, "source": null}],
            [3300, 1, {"type": "do_move_to", "position": [800.0, 800.0, 40.0]}],
            [3400, 2, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [4000, 2, {"type": "do_special_power_at_object", "power": "SpecialAbilityBlackLotusCaptureBuilding", "target": 4, "source": null}],
        ],
        "expect": [
            {"tick": 2555, "object": 4, "see": "The neutral derrick pays nobody", "player": 1000},
            {"tick": 2555, "object": 1, "see": "Player 1 paid for the capture upgrade", "money": 4000},
            {"tick": 2556, "object": 4, "see": "The Ranger captured the derrick", "player": 1},
            {"tick": 2556, "object": 1, "see": "The capture bonus is paid at once", "money": 5000},
            {"tick": 2915, "object": 1, "see": "The capture restarted the deposit timer", "money": 5000},
            {"tick": 2916, "object": 1, "see": "Twelve seconds later the derrick pays $200", "money": 5200},
            {"tick": 3276, "object": 1, "see": "And again", "money": 5400},
            {"tick": 3999, "object": 4, "see": "The derrick belongs to its first captor", "player": 1},
            {"tick": 5500, "object": 4, "see": "Lotus recaptures the derrick without another initial bonus", "player": 2, "money": 200, "score": 200},
            {"tick": 5500, "object": 1, "see": "The old owner stops receiving deposits", "money": 6200},
        ],
    }));
}

/// Stopping a Ranger cancels capture without transferring ownership or paying a bonus.
#[test]
fn oil_capture_can_be_interrupted_and_retried() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, 1, "AmericaBarracks", [1000, 1000, 40]],
            [2, 1, "AmericaPowerPlant", [1000, 1300, 40]],
            [3, 1, "AmericaInfantryRanger", [1150, 1000, 40]],
            [4, 1000, "TechOilDerrick", [1300, 1000, 40]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_InfantryCaptureBuilding"}],
            [1700, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [1701, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityRangerCaptureBuilding", "target": 4, "source": null}],
            [1800, 1, {"type": "do_stop"}],
            [3100, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityRangerCaptureBuilding", "target": 4, "source": null}],
        ],
        "expect": [
            {"tick": 3000, "object": 4, "see": "The interrupted capture leaves the derrick neutral", "player": 1000},
            {"tick": 3000, "object": 1, "see": "No capture bonus was paid", "money": 4000},
            {"tick": 4300, "object": 4, "see": "Retrying completes capture", "player": 1},
        ],
    }));
}

/// TEAM_HUNT_WITH_COMMAND_BUTTON: a scripted Colonel Burton scans for the closest enemy
/// his timed charge can take, walks over and blows it up, then rescans and charges the
/// farther one once the charge is ready again.
#[test]
fn script_hunts_with_a_command_button() {
    let script = json!({
        "name": "Burton Hunt", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "team_hunt_with_button", "team": "teamplayer0",
            "ability": "Command_ColonelBurtonTimedDemoCharge"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaInfantryColonelBurton", [1250.0, 700.0, 0.0]],
            [901, 2, "ChinaPowerPlant", [1450.0, 700.0, 0.0]],
            [902, 2, "ChinaPowerPlant", [1250.0, 1000.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "expect": [
            {"tick": 1100, "object": 901, "see": "Burton's first charge destroyed the nearer plant", "removed": true},
            {"tick": 1100, "object": 902, "see": "The farther plant still stands", "health": 1500},
            {"tick": 2500, "object": 902, "see": "His rescan charged and destroyed it too", "removed": true},
        ],
    }));
}
