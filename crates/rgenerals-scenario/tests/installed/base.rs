//! Stock base building, production, upgrades and battle plans.
//! Skips without the local game data.
use crate::common::play;
use serde_json::json;

/// A dozer builds a barracks and a supply center (a spot beside the pile is refused); the
/// barracks trains a Ranger and the supply center's Chinooks gather. A scout Ranger keeps
/// the sites in sight (a structure cannot be placed in the fog).
#[test]
fn base_expansion() {
    play(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, "AmericaVehicleDozer", [350.0, 500.0, 60.0]],
            [1, "AmericaPowerPlant", [350.0, 800.0, 58.125]],
            [1000, "SupplyPileSmall", [900.0, 500.0, 0.0]],
            [50, 1, "AmericaInfantryRanger", [750.0, 650.0, 0.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [30, 1, {"type": "dozer_construct", "unit": "AmericaBarracks", "position": [600, 500, 0.0], "angle": 0}],
            [600, 1, {"type": "dozer_construct", "unit": "AmericaSupplyCenter", "position": [820.0, 500.0, 0.0], "angle": 0}],
            [605, 1, {"type": "dozer_construct", "unit": "AmericaSupplyCenter", "position": [650, 800, 0.0], "angle": 0}],
            [610, 1, {"type": "create_selected_group", "new_group": true, "objects": [51]}],
            [611, 1, {"type": "queue_unit_create", "unit": "AmericaInfantryRanger", "production_id": 1}],
            [1320, 1, {"type": "create_selected_group", "new_group": true, "objects": [52]}],
            [1321, 1, {"type": "queue_unit_create", "unit": "AmericaVehicleChinook", "production_id": 2}],
            [1500, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1501, 1, {"type": "dozer_construct", "unit": "AmericaWarFactory", "position": [900, 800, 0.0], "angle": 0}],
            [2310, 1, {"type": "create_selected_group", "new_group": true, "objects": [55]}],
            [2311, 1, {"type": "queue_unit_create", "unit": "AmericaVehicleHumvee", "production_id": 3}],
        ],
        "expect": [
            {"tick": 601, "object": 1, "see": "A supply center beside the pile is refused and nothing is charged", "money": 8400},
            {"tick": 606, "object": 52, "see": "The legal supply center site is placed and $2000 leaves the account", "construction": 0, "money": 6400},
            {"tick": 1000, "object": 53, "see": "The barracks' Ranger waits at its rally point", "state": "AI_IDLE"},
            {"tick": 1300, "object": 52, "see": "The supply center is complete", "construction": -1},
            {"tick": 1700, "object": 55, "see": "The war factory site exists once the supply center prerequisite is met", "construction": 0},
            {"tick": 2300, "object": 55, "see": "The war factory is complete", "construction": -1},
            {"tick": 2312, "object": 55, "see": "The Humvee is queued", "queued": 1},
            {"tick": 2720, "object": 57, "see": "The Humvee leaves the new factory", "state": "AI_FOLLOW_EXITPRODUCTION_PATH"},
        ],
    }));
}

/// A neutral unit on a new building's footprint moves away
/// (BuildAssistant::moveObjectsForConstruction); an enemy one makes the location
/// illegal (isLocationClearOfObjects), so the second order is refused.
#[test]
fn construction_moves_neutral_units_off_the_footprint() {
    play(json!({
        "allowed_boundaries": [],
        "money": [[1, 10000]],
        "objects": [
            [1, "AmericaVehicleDozer", [450, 500, 60.0]],
            [1000, "AmericaInfantryRanger", [600, 500, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [30, 1, {"type": "dozer_construct", "unit": "AmericaPowerPlant", "position": [600, 500, 0], "angle": 0}],
        ],
        "expect": [
            {"tick": 31, "object": 3, "see": "The plant is placed over the neutral Ranger", "construction": 0, "money": 9200},
            {"tick": 31, "object": 2, "see": "The neutral Ranger walks off the footprint", "state": "AI_MOVE_TO"},
            {"tick": 1200, "object": 3, "see": "The plant completes", "construction": -1},
        ],
    }));
}

/// A dozer builds, stops and resumes a power plant, cancels a second one for a full
/// refund, builds a replacement and sells the first.
#[test]
fn dozer_structures() {
    play(json!({
        "money": [[1, 10000]],
        "objects": [
            [1, "AmericaVehicleDozer", [350, 500, 60.0]],
            [2, "AmericaInfantryRanger", [1050, 500, 40.0]],
            [1, "AmericaInfantryRanger", [860, 580, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [30, 1, {"type": "dozer_construct", "unit": "AmericaPowerPlant", "position": [600, 500, 0], "angle": 0}],
            [400, 1, {"type": "do_stop"}],
            [600, 1, {"type": "resume_construction", "target": 4}],
            [1300, 1, {"type": "dozer_construct", "unit": "AmericaPowerPlant", "position": [800, 500, 0], "angle": 0}],
            [1499, 1, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [1500, 1, {"type": "dozer_cancel_construct"}],
            [1501, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1560, 1, {"type": "dozer_construct", "unit": "AmericaPowerPlant", "position": [800, 500, 0], "angle": 0}],
            [2600, 1, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [2601, 1, {"type": "sell"}],
            [2700, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2701, 2, {"type": "do_attack_object", "target": 45}],
        ],
        "expect": [
            {"tick": 31, "object": 4, "see": "Plant ordered: health 1, $9200, no power yet", "health": 1, "construction": 0, "money": 9200, "power": 0},
            {"tick": 600, "object": 1, "see": "Stopped dozer, unfinished plant retains its progress", "state": "AI_IDLE", "money": 9200, "power": 0},
            {"tick": 1200, "object": 4, "see": "Resumed plant complete", "health": 800, "construction": -1, "money": 9200, "power": 5},
            {"tick": 1301, "object": 5, "see": "Second plant paid for", "health": 1, "construction": 0, "money": 8400, "power": 5},
            {"tick": 1501, "object": 5, "see": "Cancelled plant removed", "removed": true},
            {"tick": 1501, "object": 1, "see": "Full construction refund", "money": 9200, "power": 5},
            {"tick": 1561, "object": 45, "see": "Replacement uses cleared footprint", "health": 1, "construction": 0, "money": 8400, "power": 5},
            {"tick": 2400, "object": 45, "see": "Replacement completed", "health": 800, "construction": -1, "money": 8400, "power": 10},
            {"tick": 2602, "object": 4, "see": "Sold: the countdown starts just below complete", "construction": 99.9, "money": 8400, "power": 10},
            {"tick": 2700, "object": 4, "see": "The sold plant has been sinking for 54 frames", "construction": 39.899902},
            {"tick": 2781, "object": 4, "see": "Sold: removed without debris", "removed": true},
            {"tick": 2781, "object": 1, "see": "Half the cost is refunded and the power is gone", "money": 8800, "power": 5},
            {"tick": 4000, "object": 45, "see": "The bored dozer repaired the damage on its own", "health": 800},
        ],
    }));
}

/// DozerAIUpdate::getBoredRange: a computer player's bored dozer scans BoredRange times
/// AIData AIDozerBoredRadiusModifier (stock 2.0, so 300) for something to repair, a
/// human's only BoredRange (150). Each dozer has its own damaged power plant 260 away.
#[test]
fn computer_dozers_look_twice_as_far_when_bored() {
    let idle = json!({
        "name": "Idle", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [
            {"type": "base_construction", "player": "<This Player>", "enabled": false},
            {"type": "unit_construction", "player": "<This Player>", "enabled": false},
        ],
        "false_actions": [],
    });
    play(json!({
        "skirmish": {"money": 0, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}]},
        "objects": [
            [900, 1, "AmericaVehicleDozer", [1000.0, 1000.0, 40.0]],
            [901, 1, "AmericaPowerPlant", [1260.0, 1000.0, 40.0]],
            [910, 2, "AmericaVehicleDozer", [1600.0, 1600.0, 40.0]],
            [911, 2, "AmericaPowerPlant", [1860.0, 1600.0, 40.0]],
        ],
        "initial_health": [[901, 50], [911, 50]],
        "scripts": [{"player": 2, "difficulty": "normal", "scripts": [idle], "groups": []}],
        "expect": [
            {"tick": 400, "object": 910, "see": "The computer's bored dozer drove 260 to its plant", "near": [1814.0, 1625.0], "within": 10.0},
            {"tick": 400, "object": 911, "see": "and is repairing it", "health": 459.1184},
            {"tick": 400, "object": 900, "see": "The human's never left", "state": "AI_IDLE", "near": [1005.0, 1005.0], "within": 1.0},
            {"tick": 400, "object": 901, "see": "its plant only regenerates", "health": 431.9187},
        ],
    }));
}

/// A dozer repairs a damaged power plant: the structure shows the repair wrench while
/// it gains health, and the icon goes away once the plant is whole again.
#[test]
fn dozer_repair_shows_the_wrench() {
    play(json!({
        "money": [[1, 0]],
        "objects": [
            [1, 1, "AmericaVehicleDozer", [500.0, 400.0, 40.0]],
            [2, 1, "AmericaPowerPlant", [600.0, 500.0, 40.0]],
        ],
        "initial_health": [[2, 50]],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_repair", "target": 2}],
        ],
        "expect": [
            {"tick": 60, "object": 2, "see": "No wrench before any repair", "healing_icon": false},
            {"tick": 150, "object": 2, "see": "The plant shows the wrench while the dozer repairs it", "healing_icon": true},
            {"tick": 1200, "object": 2, "see": "Fully repaired, the wrench is gone", "health": 800, "healing_icon": false},
        ],
    }));
}

/// A dozer ordered to repair while it builds keeps the build as a pending task
/// (DozerAIUpdate::newTask): the site pauses while the damaged plant is repaired, the
/// repair ends once canRepairObject fails at full health, and getMostRecentCommand sends
/// the dozer back to finish the site.
#[test]
fn dozer_repair_interrupts_and_resumes_its_build() {
    play(json!({
        "money": [[1, 10000]],
        "objects": [
            [1, 1, "AmericaVehicleDozer", [500.0, 400.0, 40.0]],
            [2, 1, "AmericaPowerPlant", [600.0, 600.0, 40.0]],
        ],
        "initial_health": [[2, 50]],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "dozer_construct", "unit": "AmericaPowerPlant", "position": [600.0, 300.0, 0.0], "angle": 0.0}],
            [300, 1, {"type": "do_repair", "target": 2}],
        ],
        "expect": [
            {"tick": 300, "object": 3, "see": "The new plant is half built", "unit": "AmericaPowerPlant", "construction": 54.33327},
            {"tick": 700, "object": 2, "see": "The dozer repairs the damaged plant", "damaged": true, "healing_icon": true},
            {"tick": 1000, "object": 3, "see": "while the site waits", "construction": 54.33327},
            {"tick": 1200, "object": 2, "see": "The plant is whole", "health": 800},
            {"tick": 1240, "object": 1, "see": "and the dozer heads back to its site", "state": "AI_MOVE_TO"},
            {"tick": 1550, "object": 3, "see": "It resumes building", "construction": 65.66658},
            {"tick": 1700, "object": 3, "see": "and finishes the plant", "construction": -1.0, "power": 10},
        ],
    }));
}

/// Bomb Trucks blow up a GLA Barracks: a hole remains, and after 20 seconds a Worker
/// rises from it and rebuilds the Barracks.
#[test]
fn rebuild_hole() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "GLAVehicleBombTruck", [1300.0, 900.0, 40.0]],
            [2, 1, "GLAVehicleBombTruck", [1280.0, 940.0, 40.0]],
            [3, 1, "GLAVehicleBombTruck", [1260.0, 980.0, 40.0]],
            [4, 2, "GLABarracks", [1400.0, 1000.0, 40.0]],
        ],
        "messages": [
            [5, 1, {"type": "create_selected_group", "new_group": true, "objects": [1, 2, 3]}],
            [6, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 200, "object": 4, "see": "The Bomb Trucks blew up the Barracks", "removed": true},
            {"tick": 500, "object": 5, "see": "A hole remains", "unit": "GLAHoleBarracks"},
            {"tick": 1500, "object": 67, "see": "The Barracks stands again", "unit": "GLABarracks", "health": 1000.0},
            {"tick": 1500, "object": 5, "see": "The hole is gone", "removed": true},
        ],
    }));
}

/// While its Worker rebuilds, a GLA hole is masked (`maskObject`): a Crusader ordered
/// to attack it cannot, and the hole keeps healing untouched until the Barracks
/// stands again.
#[test]
fn rebuilding_hole_cannot_be_attacked() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "GLAVehicleBombTruck", [1300.0, 900.0, 40.0]],
            [2, 1, "GLAVehicleBombTruck", [1280.0, 940.0, 40.0]],
            [3, 1, "GLAVehicleBombTruck", [1260.0, 980.0, 40.0]],
            [4, 2, "GLABarracks", [1400.0, 1000.0, 40.0]],
            [5, 1, "AmericaTankCrusader", [1150.0, 1000.0, 40.0]],
        ],
        "messages": [
            [5, 1, {"type": "create_selected_group", "new_group": true, "objects": [1, 2, 3]}],
            [6, 1, {"type": "do_attack_object", "target": 4}],
            [1000, 1, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [1001, 1, {"type": "do_attack_object", "target": 6}],
        ],
        "expect": [
            {"tick": 999, "object": 68, "see": "The Worker is rebuilding the Barracks over the hole", "unit": "GLABarracks", "construction": 50.66676},
            {"tick": 1020, "object": 5, "see": "Ordered onto the hole, the Crusader closes in", "state": "AI_ATTACK_OBJECT"},
            {"tick": 1300, "object": 5, "see": "but at range it cannot attack the masked hole", "shots": 0, "state": "AI_IDLE"},
            {"tick": 1600, "object": 68, "see": "The Barracks stands again", "unit": "GLABarracks", "health": 1000.0},
            {"tick": 1600, "object": 6, "see": "and the hole is gone", "removed": true},
        ],
    }));
}

/// A Strategy Center researches Composite Armor: the existing Crusader and one produced
/// later gain 200 maximum health.
#[test]
fn upgrade_composite_armor() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, "AmericaWarFactory", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [1, "AmericaStrategyCenter", [250.0, 500.0, 60.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaTankCrusader", "production_id": 1}],
            [8, 1, {"type": "set_rally_point", "object": 1, "position": [650.0, 400.0, 0.0]}],
            [10, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [12, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaCompositeArmor"}],
            [1900, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1901, 1, {"type": "queue_unit_create", "unit": "AmericaTankCrusader", "production_id": 2}],
        ],
        "expect": [
            {"tick": 14, "object": 3, "see": "Composite Armor is queued for $2000", "money": 2100, "queued": 1, "progress": 0.1},
            {"tick": 700, "object": 4, "see": "The first Crusader has stock health", "health": 480},
            {"tick": 1810, "object": 3, "see": "The research is about to finish", "queued": 1, "progress": 99.9},
            {"tick": 1813, "object": 3, "see": "Research complete: the queue is empty", "queued": 0},
            {"tick": 1813, "object": 4, "see": "The upgrade reached the existing Crusader: +200 maximum and current health", "health": 680},
            {"tick": 2300, "object": 5, "see": "A Crusader built after the research is born upgraded", "health": 680},
        ],
    }));
}

/// A damaged Crusader and a Humvee with its Battle Drone get repaired at their War
/// Factory (RepairDockUpdate): both dock in turn, heal over TimeForFullHeal and leave
/// for the factory's rally point.
#[test]
fn war_factory_repairs_vehicles() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, 1, "AmericaWarFactory", [450.0, 500.0, 43.75]],
            [2, 1, "AmericaTankCrusader", [800.0, 700.0, 43.75]],
            [3, 1, "AmericaVehicleHumvee", [850.0, 750.0, 43.75]],
        ],
        "initial_health": [[2, 50], [3, 25]],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [1, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaBattleDrone"}],
            [200, 1, {"type": "set_rally_point", "object": 1, "position": [650.0, 300.0, 0.0]}],
            [201, 1, {"type": "create_selected_group", "new_group": true, "objects": [2, 3]}],
            [202, 1, {"type": "get_repaired", "target": 1}],
        ],
        "expect": [
            {"tick": 199, "object": 2, "see": "The Crusader starts at half health", "health": 240},
            {"tick": 1500, "object": 2, "see": "The Crusader is fully repaired", "health": 480, "near": [650, 300], "within": 100},
            {"tick": 1500, "object": 3, "see": "The Humvee is fully repaired", "health": 240, "near": [650, 300], "within": 100},
        ],
    }));
}

/// A hurt Ranger right-clicked onto its Barracks (HealContain) enters, heals fully over
/// TimeForFullHeal and walks out; a full-health one may not enter. A computer player's
/// idle hurt Ranger finds its own Barracks (AutoFindHealingUpdate).
#[test]
fn barracks_heals_infantry() {
    play(json!({
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}]},
        "objects": [
            [900, 1, "AmericaBarracks", [1000.0, 1000.0, 40.0]],
            [901, 1, "AmericaInfantryRanger", [1200.0, 1000.0, 40.0]],
            [902, 1, "AmericaInfantryRanger", [1200.0, 1050.0, 40.0]],
            [910, 2, "AmericaBarracks", [1600.0, 1600.0, 40.0]],
            [911, 2, "AmericaInfantryRanger", [1800.0, 1600.0, 40.0]],
        ],
        "initial_health": [[901, 30], [911, 30]],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [901]}],
            [2, 1, {"type": "get_healed", "target": 900}],
            [3, 1, {"type": "create_selected_group", "new_group": true, "objects": [902]}],
            [4, 1, {"type": "enter", "target": 900}],
        ],
        "expect": [
            {"tick": 460, "object": 901, "see": "The Ranger is inside, healing", "inside": 900},
            {"tick": 900, "object": 901, "see": "Healed, he walked out", "health": 180},
            {"tick": 900, "object": 902, "see": "A healthy Ranger stays out", "near": [1200, 1050]},
            {"tick": 1500, "object": 911, "see": "The AI's Ranger healed at its own Barracks", "health": 180},
        ],
    }));
}

/// CIA Intelligence (SpyVisionSpecialPower): the Strategy Center's player sees through
/// every enemy object's eyes for BaseDuration (30 s), then the view fogs again.
#[test]
fn cia_intelligence() {
    play(json!({
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaStrategyCenter", [1000.0, 600.0, 40.0]],
            [901, 2, "AmericaInfantryRanger", [1800.0, 2000.0, 40.0]],
        ],
        "messages": [
            [9001, 1, {"type": "do_special_power", "power": "SuperweaponCIAIntelligence", "source": 900, "option": 0}],
        ],
        "expect": [
            {"tick": 9001, "object": 901, "see": "The enemy Ranger is hidden", "unseen_by": 1},
            {"tick": 9003, "object": 901, "see": "Player 1 sees through the Ranger's eyes", "clear_to": 1},
            {"tick": 9895, "object": 901, "see": "Still spied just before 30 seconds", "clear_to": 1},
            {"tick": 10100, "object": 901, "see": "The vision ended (after the unlook persistence)", "unseen_by": 1},
        ],
    }));
}

/// A Humvee researches a Battle Drone: it spawns on its master, hovers at its height and
/// follows when the Humvee drives east.
#[test]
fn humvee_drone() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "objects": [
            [1, 1, "AmericaVehicleHumvee", [450.0, 500.0, 43.75]],
            [2, 1, "AmericaInfantryRanger", [600.0, 500.0, 43.75]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaBattleDrone"}],
            [400, 1, {"type": "do_move_to", "position": [800.0, 500.0, 0.0]}],
        ],
        "expect": [
            {"tick": 160, "object": 3, "see": "The Battle Drone is created at the Humvee", "unit": "AmericaVehicleBattleDrone"},
            {"tick": 1200, "object": 3, "see": "It followed the Humvee east within its original guard wander", "near": [800, 500], "within": 100, "altitude": 50},
        ],
    }));
}

/// The Battle Drone's RELATIVE_TO_HIGHEST_LAYER locomotor holds its preferred height
/// over the highest layer below it: over a Humvee parked on Winding River's
/// KandaharBridge it hovers 50 above the deck, not above the riverbed.
#[test]
fn humvee_drone_hovers_over_a_bridge_deck() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "terrain": {"map": "maps/winding river/winding river.map", "active_boundary": 0},
        "objects": [
            [1, 1, "AmericaVehicleHumvee", [2060.0, 485.0, 60.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaBattleDrone"}],
        ],
        "expect": [
            {"tick": 400, "object": 2, "see": "The drone hovers 50 over the deck, 98 over the riverbed", "unit": "AmericaVehicleBattleDrone", "near": [2064.0, 453.0], "min_altitude": 90},
        ],
    }));
}

/// A Command Center grants its owner the radar (GrantUpgradeCreate, RadarUpgrade); a
/// player without one has a dark minimap. The dish extends for RadarExtendTime
/// (4 s, RadarUpdate) and then stays up.
#[test]
fn radar() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaCommandCenter", [800.0, 1000.0, 40.0]],
            [2, 2, "AmericaPowerPlant", [1400.0, 1000.0, 40.0]],
        ],
        "expect": [
            {"tick": 5, "object": 1, "see": "The Command Center gives player 1 a radar", "radar": true},
            {"tick": 5, "object": 2, "see": "Player 2 has no radar", "radar": false},
            {"tick": 120, "object": 1, "see": "The dish is still extending", "flags": ["RADAR_EXTENDING"]},
            {"tick": 122, "object": 1, "see": "and is up from the frame after RadarExtendTime", "flags": ["RADAR_UPGRADED"]},
        ],
    }));
}

/// A power brown-out disables the player's radar (Player::onPowerBrownOutChange,
/// disableRadar): selling the only power plant under a Patriot darkens the minimap.
#[test]
fn brown_out_disables_radar() {
    play(json!({
        "money": [[1, 0]],
        "objects": [
            [1, "AmericaCommandCenter", [800.0, 1000.0, 40.0]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [1, "AmericaPatriotBattery", [650.0, 450.0, 40.0]],
        ],
        "messages": [
            [10, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [11, 1, {"type": "sell"}],
        ],
        "expect": [
            {"tick": 5, "object": 1, "see": "The powered base has radar", "radar": true},
            {"tick": 300, "object": 2, "see": "The sold power plant is gone", "removed": true},
            {"tick": 300, "object": 1, "see": "The brown-out took the radar away", "radar": false},
        ],
    }));
}

/// A script's TEAM_USE_COMMANDBUTTON_ABILITY presses Hold the Line for every member of
/// player 1's default team: the Strategy Center adopts it (forced by the script, the
/// readiness check is skipped); members without the power ignore it.
#[test]
fn script_presses_a_battle_plan_button() {
    let script = json!({
        "name": "Use Battle Plans", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "team_use_command_button", "team": "teamplayer0",
            "ability": "Command_InitiateBattlePlanHoldTheLine"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaStrategyCenter", [1250.0, 700.0, 0.0]],
            [901, 1, "AmericaPowerPlant", [1250.0, 900.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "expect": [
            {"tick": 300, "object": 900, "see": "Hold the Line doubled the center's health", "health": 3000},
        ],
    }));
}

/// TEAM_PARTIAL_USE_COMMANDBUTTON with a battle plan button
/// (doTeamPartialUseCommandButton): CommandButton::isValidToUseOn passes the Strategy
/// Center, whose CHANGE_BATTLE_PLANS power needs no target (ActionManager::
/// canDoSpecialPower), and not the power plant; 100% of the one valid member presses it.
#[test]
fn script_partially_presses_a_battle_plan_button() {
    let script = json!({
        "name": "Use Battle Plans", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "team_partial_use_command_button", "percentage": 100.0,
            "team": "teamplayer0", "ability": "Command_InitiateBattlePlanHoldTheLine"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaStrategyCenter", [1250.0, 700.0, 0.0]],
            [901, 1, "AmericaPowerPlant", [1250.0, 900.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 300, "object": 900, "see": "Hold the Line doubled the center's health", "health": 3000},
        ],
    }));
}

/// TEAM_GARRISON_NEAREST_BUILDING (doTeamGarrisonNearestBuilding): a team led by a
/// MONEY_HACKER (its first, newest member: Object::setTeam prepends) looks only for
/// internet centers, so the Hacker walks past the nearer bunker and into the Internet
/// Center.
#[test]
fn script_garrisons_a_hacker_in_the_internet_center() {
    let script = json!({
        "name": "Garrison", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [
            {"type": "create_object", "unit": "Hacker", "template": "ChinaInfantryHacker",
                "team": "teamplayer0", "position": [1250.0, 700.0, 0.0], "angle": 0.0},
            {"type": "team_garrison_nearest", "team": "teamplayer0"},
        ],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionChina", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "CivilianBunker01", [1250.0, 850.0, 0.0]],
            [901, 1, "ChinaInternetCenter", [1250.0, 1150.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "expect": [
            {"tick": 900, "object": 906, "see": "The Hacker, the team's newest member, went into the Internet Center", "unit": "ChinaInfantryHacker", "inside": 901},
        ],
    }));
}

/// Hold the Line's damage scalar never softens unresistable damage, and `Object::kill`
/// (DamageInfo's m_kill) takes all remaining health (ActiveBody::attemptDamage): a
/// burning soldier created under the plan still dies at the end of its
/// LifetimeUpdate rather than running on with a tenth of its health.
#[test]
fn hold_the_line_does_not_save_killed_units() {
    let script = |name, condition, actions| {
        json!({
            "name": name, "active": true, "one_shot": true, "easy": true,
            "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
            "conditions": [[condition]], "actions": actions, "false_actions": [],
        })
    };
    let scripts = [
        script(
            "Plan",
            json!({"type": "true"}),
            json!([
                {"type": "team_use_command_button", "team": "teamplayer0",
                    "ability": "Command_InitiateBattlePlanHoldTheLine"},
                {"type": "set_timer", "counter": "kill", "frames": 600},
            ]),
        ),
        script(
            "Kill",
            json!({"type": "timer_expired", "counter": "kill"}),
            json!([{"type": "create_object", "unit": "Burning", "template": "FlamingInfantry",
                "team": "teamplayer0", "position": [1000.0, 1100.0, 0.0], "angle": 0.0}]),
        ),
    ];
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaStrategyCenter", [1250.0, 700.0, 0.0]],
            [901, 1, "AmericaPowerPlant", [1250.0, 900.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": scripts, "groups": []}],
        "expect": [
            {"tick": 610, "object": 906, "see": "A burning soldier created under Hold the Line", "unit": "FlamingInfantry", "health": 50, "bonuses": ["BATTLEPLAN_HOLDTHELINE"]},
            {"tick": 720, "object": 906, "see": "still dies at the end of its lifetime", "health": 0},
        ],
    }));
}

/// TEAM_ALL_USE_COMMANDBUTTON_ON_NEAREST_OBJECTTYPE, as the Tank general's "China
/// Frenzy Fire" script uses it: the default team's Command Center, the Frenzy's
/// source, fires it at the own Battlemaster nearest the team's center
/// (doTeamUseCommandButtonOnNearestObjectType), forced past its science and
/// readiness. The far Battlemaster is left out.
#[test]
fn script_fires_frenzy_at_the_nearest_battlemaster() {
    let script = json!({
        "name": "China Frenzy Fire", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "team_use_command_button_on_nearest_type", "team": "teamplayer0",
            "ability": "Command_Frenzy", "object_type": "Tank_ChinaTankBattleMaster"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionChinaTankGeneral", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "Tank_ChinaTankBattleMaster", [1100.0, 700.0, 0.0]],
            [901, 1, "Tank_ChinaTankBattleMaster", [1900.0, 1100.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "expect": [
            {"tick": 150, "object": 900, "see": "The near Battlemaster is frenzied", "bonuses": ["VETERAN", "FRENZY_ONE"], "powers_used": 1},
            {"tick": 150, "object": 901, "see": "The far one is not", "bonuses": ["VETERAN"]},
        ],
    }));
}

/// Placing a building plays PlaceBuilding at the dozer, even when the site is refused
/// (GameLogicDispatch's MSG_DOZER_CONSTRUCT).
#[test]
fn placing_a_building_plays_its_sound() {
    if crate::common::vfs().is_none() {
        return;
    }
    let sounds = crate::common::play_sounds(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, "AmericaVehicleDozer", [350.0, 500.0, 60.0]],
            [1000, "SupplyPileSmall", [900.0, 500.0, 0.0]],
            [50, 1, "AmericaInfantryRanger", [750.0, 650.0, 0.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [30, 1, {"type": "dozer_construct", "unit": "AmericaPowerPlant", "position": [600, 500, 0.0], "angle": 0}],
            [600, 1, {"type": "dozer_construct", "unit": "AmericaSupplyCenter", "position": [820.0, 500.0, 0.0], "angle": 0}],
        ],
        "expect": [
            {"tick": 601, "object": 1, "see": "The supply center beside the pile is refused", "money": 8200},
        ],
    }));
    let placed: Vec<_> = sounds.iter().filter(|s| s.2 == "PlaceBuilding").collect();
    assert_eq!(
        placed,
        [
            &(31, 1, "PlaceBuilding".into(), None),
            &(601, 1, "PlaceBuilding".into(), None)
        ]
    );
}

/// A Strategy Center adopts Hold the Line (double health after the 7 s transition), then
/// switches through Bombardment and Search and Destroy before returning to Hold the Line.
#[test]
fn strategy_center_plan() {
    if crate::common::vfs().is_none() {
        return;
    }
    let sounds = crate::common::play_sounds(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, "AmericaStrategyCenter", [1000.0, 1000.0, 40.0]],
            [1, "AmericaPowerPlant", [1000.0, 1200.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [10, 1, {"type": "do_special_power", "power": "SpecialAbilityChangeBattlePlans", "source": null, "option": 2}],
            [400, 1, {"type": "do_special_power", "power": "SpecialAbilityChangeBattlePlans", "source": null, "option": 1}],
            [1100, 1, {"type": "do_special_power", "power": "SpecialAbilityChangeBattlePlans", "source": null, "option": 3}],
            [1800, 1, {"type": "do_special_power", "power": "SpecialAbilityChangeBattlePlans", "source": null, "option": 2}],
        ],
        "expect": [
            {"tick": 300, "object": 1, "see": "Hold the Line doubled the center's health", "health": 3000},
            {"tick": 500, "object": 1, "see": "Leaving it restored the health", "health": 1500},
            {"tick": 2500, "object": 1, "see": "The center returned to Hold the Line after Search and Destroy", "health": 3000},
        ],
    }));
    assert_eq!(
        sounds,
        vec![
            (11, 1, "HoldTheLinePlanUnpackSoundName".into(), Some(true)),
            (11, 1, "HoldTheLineAnnouncementName".into(), None),
            (221, 1, "HoldTheLinePlanUnpackSoundName".into(), Some(false)),
            (401, 1, "HoldTheLinePlanPackSoundName".into(), Some(true)),
            (611, 1, "HoldTheLinePlanPackSoundName".into(), Some(false)),
            (612, 1, "BombardmentPlanUnpackSoundName".into(), Some(true)),
            (612, 1, "BombardmentAnnouncementName".into(), None),
            (822, 1, "BombardmentPlanUnpackSoundName".into(), Some(false)),
            (1110, 1, "BombardmentPlanPackSoundName".into(), Some(true)),
            (1320, 1, "BombardmentPlanPackSoundName".into(), Some(false)),
            (
                1321,
                1,
                "SearchAndDestroyPlanUnpackSoundName".into(),
                Some(true)
            ),
            (1321, 1, "SearchAndDestroyAnnouncementName".into(), None),
            (
                1531,
                1,
                "SearchAndDestroyPlanUnpackSoundName".into(),
                Some(false)
            ),
            (
                1531,
                1,
                "SearchAndDestroyPlanIdleLoopSoundName".into(),
                Some(true)
            ),
            (
                1801,
                1,
                "SearchAndDestroyPlanIdleLoopSoundName".into(),
                Some(false)
            ),
            (
                1801,
                1,
                "SearchAndDestroyPlanPackSoundName".into(),
                Some(true)
            ),
            (
                2011,
                1,
                "SearchAndDestroyPlanPackSoundName".into(),
                Some(false)
            ),
            (2012, 1, "HoldTheLinePlanUnpackSoundName".into(), Some(true)),
            (2012, 1, "HoldTheLineAnnouncementName".into(), None),
            (
                2222,
                1,
                "HoldTheLinePlanUnpackSoundName".into(),
                Some(false)
            ),
        ]
    );
}

/// The Strategy Center's gun mans its turret only under Bombardment: an enemy tank in
/// range is safe until the plan unpacks, then shelled every 7 s. Leaving the plan waits
/// for the turret to recenter, which a target in range keeps interrupting (the idle
/// center reacquires it); once the tank retreats the center packs, and the tank can
/// come back unharmed.
#[test]
fn bombardment_gun() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "objects": [
            [1, 1, "AmericaStrategyCenter", [600.0, 600.0, 40.0]],
            [2, 1, "AmericaPowerPlant", [250.0, 600.0, 40.0]],
            [3, 2, "AmericaTankCrusader", [950.0, 600.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [0, 2, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [300, 1, {"type": "do_special_power", "power": "SpecialAbilityChangeBattlePlans", "source": null, "option": 1}],
            [700, 1, {"type": "do_special_power", "power": "SpecialAbilityChangeBattlePlans", "source": null, "option": 2}],
            [700, 2, {"type": "do_move_to", "position": [1500.0, 600.0, 40.0]}],
            [1300, 2, {"type": "do_move_to", "position": [950.0, 600.0, 40.0]}],
        ],
        "expect": [
            {"tick": 300, "object": 3, "see": "No plan: the gun stays silent", "health": 480},
            {"tick": 700, "object": 3, "see": "Bombardment shelled the tank", "damaged": true},
            {"tick": 1300, "object": 3, "see": "It got away", "damaged": true},
            {"tick": 2000, "object": 3, "see": "Hold the Line: the gun stays silent", "damaged": true},
            {"tick": 2000, "object": 1, "see": "The center packed and adopted Hold the Line", "health": 3000},
        ],
    }));
}

/// Search and Destroy doubles the Strategy Center's sight (400 to 800) and scales its
/// Ranger's by 1.2 (400 to 480) once the 7 s transition ends; switching to Bombardment
/// takes both back, and the fog returns after UnlookPersistDuration.
#[test]
fn search_and_destroy_sight() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "objects": [
            [1, 1, "AmericaStrategyCenter", [600.0, 600.0, 40.0]],
            [2, 1, "AmericaPowerPlant", [250.0, 600.0, 40.0]],
            [3, 1, "AmericaInfantryRanger", [600.0, 1400.0, 40.0]],
            [4, 2, "AmericaPowerPlant", [1150.0, 600.0, 40.0]],
            [5, 2, "AmericaPowerPlant", [1080.0, 1400.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [10, 1, {"type": "do_special_power", "power": "SpecialAbilityChangeBattlePlans", "source": null, "option": 3}],
            [400, 1, {"type": "do_special_power", "power": "SpecialAbilityChangeBattlePlans", "source": null, "option": 1}],
        ],
        "expect": [
            {"tick": 200, "object": 4, "see": "The plant 550 from the center is fogged", "unseen_by": 1},
            {"tick": 200, "object": 5, "see": "The plant 480 from the Ranger is fogged", "unseen_by": 1},
            {"tick": 300, "object": 4, "see": "The center sees it under the plan", "clear_to": 1},
            {"tick": 300, "object": 5, "see": "The Ranger sees it under the plan", "clear_to": 1},
            {"tick": 700, "object": 4, "see": "Bombardment took the center's sight back", "unseen_by": 1},
            {"tick": 700, "object": 5, "see": "and the Ranger's", "unseen_by": 1},
        ],
    }));
}

/// Missile Defenders shoot down a Humvee's Battle Drone: its UpgradeDie takes the drone
/// upgrade off the Humvee, so the Humvee buys a second drone ($300 again).
#[test]
fn lost_drone_can_be_bought_again() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "objects": [
            [1, 1, "AmericaVehicleHumvee", [450.0, 500.0, 43.75]],
            [2, 2, "AmericaInfantryMissileDefender", [1100.0, 480.0, 43.75]],
            [3, 2, "AmericaInfantryMissileDefender", [1100.0, 500.0, 43.75]],
            [4, 2, "AmericaInfantryMissileDefender", [1100.0, 520.0, 43.75]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaBattleDrone"}],
            [200, 2, {"type": "create_selected_group", "new_group": true, "objects": [2, 3, 4]}],
            [201, 2, {"type": "do_attack_object", "target": 5}],
            [1000, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaBattleDrone"}],
            [1000, 2, {"type": "do_move_to", "position": [1500.0, 500.0, 0.0]}],
        ],
        "expect": [
            {"tick": 160, "object": 5, "see": "The first drone was bought for $300", "unit": "AmericaVehicleBattleDrone", "money": 4700},
            {"tick": 1000, "object": 5, "see": "The Missile Defenders shot it down", "removed": true},
            {"tick": 1300, "object": 14, "see": "The second drone bought for $300 hovers there", "unit": "AmericaVehicleBattleDrone", "money": 4400, "altitude": 50},
        ],
    }));
}

/// A stock Hellfire drone upgrade reaches its flying product and the drone fires
/// its own missiles while its Humvee attacks a structure.
#[test]
fn hellfire_drone_attacks_with_its_master() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "objects": [
            [1, 1, "AmericaVehicleHumvee", [450.0, 500.0, 43.75]],
            [2, 2, "AmericaVehicleDozer", [800.0, 500.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaHellfireDrone"}],
            [200, 1, {"type": "do_attack_object", "target": 2}],
        ],
        "expect": [
            {"tick": 160, "object": 3, "see": "The $500 Hellfire upgrade creates its drone", "unit": "AmericaVehicleHellfireDrone", "money": 4500},
            {"tick": 1000, "object": 3, "see": "The flying drone fires its own missiles at the master's enemy", "min_shots": 1},
        ],
    }));
}

/// Synthetic initial damage to a stock Humvee: its Battle Drone must unpack and
/// weld, then repair even when idle above the priority-repair threshold. Each weld
/// start makes its RepairWeldingSys sparks for the weld's frames, and the arm's model
/// conditions follow the repair states (setRepairModelConditionStates).
#[test]
fn battle_drone_repairs_its_master() {
    if crate::common::vfs().is_none() {
        return;
    }
    let mut welds = vec![];
    let observe = |_: u32, notices: &[rgenerals_sim::objects::Notice], _: &[_]| {
        welds.extend(notices.iter().filter_map(|n| match n {
            rgenerals_sim::objects::Notice::RepairWelding { object, frames } => {
                Some((*object, *frames))
            }
            _ => None,
        }));
    };
    crate::common::play_observing(
        json!({
            "money": [[1, 5000]],
            "objects": [[1, 1, "AmericaVehicleHumvee", [450.0, 500.0, 43.75]]],
            "initial_health": [[1, 75]],
            "messages": [
                [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
                [1, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaBattleDrone"}],
            ],
            "expect": [
                {"tick": 160, "object": 1, "see": "The newly bought drone has not welded yet", "health": 180.0, "money": 4700},
                {"tick": 1200, "object": 1, "see": "Idle damage is fully repaired even above the priority threshold", "health": 240.0},
                {"tick": 1200, "object": 2, "see": "The repair drone remains alive after changing repair spots", "unit": "AmericaVehicleBattleDrone", "dead": false},
                {"tick": 160, "object": 2, "see": "The arm unpacks", "flags": ["UNPACKING"]},
                {"tick": 180, "object": 2, "see": "It extends to weld", "flags": ["FIRING_B"]},
                {"tick": 200, "object": 2, "see": "It retracts to change spots", "flags": ["FIRING_C"]},
                {"tick": 1200, "object": 2, "see": "Repaired, the arm packs up", "flags": ["PACKING"]},
            ],
        }),
        observe,
    );
    // RepairMinWeldTime 250 to RepairMaxWeldTime 500 msec.
    assert!(
        !welds.is_empty() && welds.iter().all(|&(o, f)| o == 2 && (8..=15).contains(&f)),
        "{welds:?}"
    );
}

/// Losing the master disables its slave, which falls and dies instead of remaining
/// an independent combat unit. Synthetic initial damage makes the loss quick.
#[test]
fn a_drone_crashes_when_its_master_dies() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "initial_health": [[1, 1]],
        "objects": [
            [1, 1, "AmericaVehicleHumvee", [450.0, 500.0, 43.75]],
            [2, 2, "AmericaInfantryMissileDefender", [1100.0, 480.0, 43.75]],
            [3, 2, "AmericaInfantryMissileDefender", [1100.0, 500.0, 43.75]],
            [4, 2, "AmericaInfantryMissileDefender", [1100.0, 520.0, 43.75]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaHellfireDrone"}],
            [200, 2, {"type": "create_selected_group", "new_group": true, "objects": [2, 3, 4]}],
            [201, 2, {"type": "do_attack_object", "target": 1}],
        ],
        "expect": [
            {"tick": 160, "object": 5, "see": "The Hellfire drone is bought while the damaged master is alive", "unit": "AmericaVehicleHellfireDrone", "money": 4500},
            {"tick": 1500, "object": 1, "see": "The Missile Defenders destroyed its master", "removed": true},
            {"tick": 1500, "object": 5, "see": "The slave fell to the ground and died", "removed": true},
        ],
    }));
}

/// A purchased Scout Drone reveals a much larger area than its Humvee, and carries
/// that sight along when the master moves. No exact mover positions are pinned.
#[test]
fn scout_drone_reveals_and_follows() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "objects": [
            [1, 1, "AmericaVehicleHumvee", [450.0, 500.0, 43.75]],
            [2, 2, "AmericaPowerPlant", [900.0, 500.0, 40.0]],
            [3, 2, "AmericaPowerPlant", [1300.0, 500.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaScoutDrone"}],
            [400, 1, {"type": "do_move_to", "position": [800.0, 500.0, 0.0]}],
        ],
        "expect": [
            {"tick": 1, "object": 2, "see": "The Humvee cannot see the distant structure", "unseen_by": 1},
            {"tick": 160, "object": 4, "see": "The Scout Drone is bought for $100", "unit": "AmericaVehicleScoutDrone", "money": 4900},
            {"tick": 300, "object": 2, "see": "The Scout Drone reveals the distant structure", "clear_to": 1},
            {"tick": 300, "object": 3, "see": "The farther structure is still outside its sight", "unseen_by": 1},
            {"tick": 1500, "object": 3, "see": "The drone scouts ahead of its moving master and reveals the farther structure", "clear_to": 1},
        ],
    }));
}

/// A Patriot sees only itself while under construction; once complete it looks
/// again with its full ShroudClearingRange (DozerAIUpdate's completion calls
/// handlePartitionCellMaintenance), revealing an enemy plant 300 away.
#[test]
fn completed_structure_clears_its_full_vision() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "objects": [
            [1, 1, "AmericaVehicleDozer", [600.0, 400.0, 40.0]],
            [2, 1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [3, 2, "AmericaPowerPlant", [950.0, 500.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "dozer_construct", "unit": "AmericaPatriotBattery", "position": [650.0, 500.0, 0.0], "angle": 0}],
        ],
        "expect": [
            {"tick": 100, "object": 3, "see": "The enemy plant is still fogged", "unseen_by": 1},
            {"tick": 900, "object": 4, "see": "The Patriot is complete", "construction": -1},
            {"tick": 900, "object": 3, "see": "The finished Patriot reveals the plant", "clear_to": 1},
        ],
    }));
}

/// A China Barracks trains Red Guard two at a time (QuantityModifier), but its
/// QueueProductionExitUpdate lets one out per ExitDelay (300 ms, 9 frames): the second
/// soldier follows the first out, and both walk to the rally point.
#[test]
fn china_barracks_releases_red_guard_one_at_a_time() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, 1, "ChinaBarracks", [600.0, 500.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "set_rally_point", "object": 1, "position": [600.0, 750.0, 0.0]}],
            [2, 1, {"type": "queue_unit_create", "unit": "ChinaInfantryRedguard", "production_id": 1}],
        ],
        "expect": [
            {"tick": 602, "object": 2, "see": "The first Red Guard leaves at the create point", "unit": "ChinaInfantryRedguard", "near": [600, 475], "within": 2, "money": 4700},
            {"tick": 610, "object": 3, "see": "The second waits for the exit delay", "removed": true},
            {"tick": 611, "object": 3, "see": "then follows", "unit": "ChinaInfantryRedguard", "near": [600, 475], "within": 2},
            {"tick": 1100, "object": 2, "see": "Both reach the rally point", "state": "AI_IDLE", "near": [600, 750], "within": 30},
            {"tick": 1100, "object": 3, "see": "Both reach the rally point", "state": "AI_IDLE", "near": [600, 750], "within": 30},
        ],
    }));
}

/// Local integration of the shared SubObjectsUpgrade module using the stock load
/// variants (USA templates use condition-state visibility instead).
#[test]
fn bomb_truck_upgrade_loads_follow_research() {
    play(json!({
        "money": [[1, 3000]],
        "objects": [
            [1, "GLAVehicleBombTruck", [600.0, 500.0, 40.0]],
            [1, "GLAVehicleBombTruck", [900.0, 500.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_GLABombTruckBioBomb"}],
            [160, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_GLABombTruckHighExplosiveBomb"}],
        ],
        "expect": [
            {"tick": 150, "object": 1, "see": "The original load stays until research completes", "queued": 1, "subobjects": []},
            {"tick": 152, "object": 1, "see": "Bio research selects load 2 and hides the others", "queued": 0,
                "subobjects": [["bombload02", false], ["bombload01", true], ["bombload03", true], ["bombload04", true]]},
            {"tick": 152, "object": 2, "see": "An object upgrade leaves the other truck alone", "subobjects": []},
            {"tick": 309, "object": 1, "see": "The combined upgrade still waits for its second trigger",
                "subobjects": [["bombload02", false], ["bombload01", true], ["bombload03", true], ["bombload04", true]]},
            {"tick": 312, "object": 1, "see": "Both triggers select load 4 and update names in place", "queued": 0,
                "subobjects": [["bombload02", true], ["bombload01", true], ["bombload03", true], ["bombload04", false]]},
            {"tick": 312, "object": 2, "see": "The other truck still has no load overrides", "subobjects": []},
        ],
    }));
}

/// A gathering Chinook lowers its cargo net at the supply pile (DOCKING) and carries
/// the boxes slung under it (CARRYING) back to the supply center.
#[test]
fn chinook_shows_its_cargo_net() {
    play(json!({
        "money": [[1, 0]],
        "objects": [
            [1, 1, "AmericaSupplyCenter", [600.0, 500.0, 0.0]],
            [2, 1000, "SupplyPileSmall", [900.0, 500.0, 0.0]],
        ],
        "expect": [
            {"tick": 150, "object": 3, "see": "The center's Chinook flies to the pile, net stowed", "flags": []},
            {"tick": 150, "object": 2, "see": "The pile holds boxes", "flags": ["CARRYING"]},
            {"tick": 200, "object": 3, "see": "Over the pile the net is down and boxes hang from it", "flags": ["DOCKING", "DOCKING_ACTIVE", "CARRYING"]},
            {"tick": 200, "object": 2, "see": "The pile is docked too", "flags": ["DOCKING", "DOCKING_ACTIVE", "CARRYING"]},
            {"tick": 550, "object": 3, "see": "Flying home the net is up with the boxes slung below", "flags": ["DOCKING_ENDING", "CARRYING"]},
            {"tick": 650, "object": 3, "see": "Entering the supply center", "flags": ["DOCKING_BEGINNING", "DOCKING", "CARRYING"]},
            {"tick": 700, "object": 1, "see": "The supply center is unloading the Chinook", "flags": ["DOCKING", "DOCKING_ACTIVE"]},
            {"tick": 750, "object": 3, "see": "The boxes are delivered", "flags": ["DOCKING", "DOCKING_ACTIVE"]},
        ],
    }));
}

/// A human player's supply truck ignores a supply pile it has never uncovered
/// (`ActionManager::canTransferSuppliesAt`: SHROUDED refuses, fogged would do): the
/// China supply center's free truck waits beside it instead of driving into the black.
#[test]
fn human_supply_truck_ignores_a_shrouded_supply_pile() {
    play(json!({
        "objects": [
            [1, 1, "ChinaSupplyCenter", [1000.0, 1000.0, 0.0]],
            [2, 1000, "SupplyPileSmall", [1051.0, 1650.0, 0.0]],
        ],
        "expect": [
            {"tick": 900, "object": 2, "see": "The never-seen pile keeps its boxes", "stored": 50},
            {"tick": 900, "object": 3, "see": "The free truck waits beside its center", "state": "AI_IDLE", "near": [1051, 1000], "within": 10},
        ],
    }));
}

/// OverchargeBehavior: the Nuclear Reactor's toggle adds its EnergyBonus (5) and
/// drains 3% of its maximum health a second as PENALTY damage until toggled off.
#[test]
fn china_reactor_overcharge_adds_power_and_drains_health() {
    play(json!({
        "objects": [[1, 1, "ChinaPowerPlant", [1000.0, 1000.0, 40.0]]],
        "messages": [
            [10, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [11, 1, {"type": "toggle_overcharge"}],
            [111, 1, {"type": "toggle_overcharge"}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 10, "object": 1, "see": "Off: EnergyProduction only", "power": 10, "button": ["Command_Overcharge", "Ready"], "health": 1500.0},
            {"tick": 12, "object": 1, "see": "On: +EnergyBonus, checked; the drain starts next frame", "power": 15, "button": ["Command_Overcharge", "Done"], "health": 1500.0},
            {"tick": 41, "object": 1, "see": "1.5 health (3% of 1500 / 30) each frame", "health": 1456.5},
            {"tick": 112, "object": 1, "see": "Off again: the bonus and the drain stop", "power": 10, "health": 1351.5},
            {"tick": 200, "object": 1, "see": "No more drain", "button": ["Command_Overcharge", "Ready"], "health": 1351.5},
        ],
    }));
}

/// SpyVisionUpdate with NeedsUpgrade and SelfPowered: Satellite Hack One shows the
/// Internet Center's owner every enemy command center for good; Satellite Hack Two
/// shows every enemy object for SelfPoweredDuration (20 s) each SelfPoweredInterval.
#[test]
fn china_satellite_hacks_spy_on_enemies() {
    play(json!({
        "money": [[1, 10000], [2, 0]],
        "objects": [
            [1, 1, "ChinaInternetCenter", [500.0, 500.0, 40.0]],
            [2, 2, "AmericaCommandCenter", [1800.0, 2000.0, 40.0]],
            [3, 2, "AmericaInfantryRanger", [1000.0, 2200.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_ChinaSatelliteHackOne"}],
            [700, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_ChinaSatelliteHackTwo"}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 600, "object": 2, "see": "Before Hack One finishes the command center is hidden", "unseen_by": 1},
            {"tick": 602, "object": 2, "see": "Hack One: through the command center's eyes for good", "clear_to": 1},
            {"tick": 602, "object": 3, "see": "Not the Ranger: SpyOnKindof COMMANDCENTER", "unseen_by": 1},
            {"tick": 1298, "object": 3, "see": "Hack Two is still researching", "unseen_by": 1},
            {"tick": 1300, "object": 3, "see": "Hack Two spies on every enemy object", "clear_to": 1},
            {"tick": 1898, "object": 3, "see": "for SelfPoweredDuration", "clear_to": 1},
            {"tick": 2100, "object": 3, "see": "then waits SelfPoweredInterval", "unseen_by": 1},
            {"tick": 2100, "object": 2, "see": "Hack One stays on", "clear_to": 1},
        ],
    }));
}

/// CashHackSpecialPower: China's Command Center steals MoneyAmount (1000) from the
/// targeted building's owner; the power then recharges for ReloadTime.
#[test]
fn china_cash_hack_steals_from_the_enemy() {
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
            {"player": 1, "template": "FactionChina", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "ChinaCommandCenter", [1250.0, 700.0, 0.0]],
            [901, 2, "AmericaPowerPlant", [1450.0, 900.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "messages": [
            [5, 1, {"type": "purchase_science", "science": "SCIENCE_CashHack1"}],
            [11, 1, {"type": "do_special_power_at_object", "power": "SuperweaponCashHack", "target": 901, "source": 900}],
            [12, 1, {"type": "purchase_science", "science": "SCIENCE_CashHack2"}],
            [13, 1, {"type": "do_special_power_at_object", "power": "SuperweaponCashHack", "target": 901, "source": 900}],
        ],
        "expect": [
            {"tick": 10, "object": 900, "see": "Before the hack", "money": 10000},
            {"tick": 10, "object": 901, "see": "the enemy's purse", "money": 10000},
            {"tick": 12, "object": 900, "see": "MoneyAmount stolen", "money": 11000},
            {"tick": 12, "object": 901, "see": "from the enemy", "money": 9000},
            {"tick": 14, "object": 900, "see": "Recharging: a second hack does nothing", "money": 11000},
        ],
    }));
}

/// MissileLauncherBuildingUpdate: the Nuke Silo's door opens DoorOpenTime (8 s) before
/// its 6-minute power is ready and stays open; firing waits DoorWaitOpenTime (2 s),
/// then closes it over DoorCloseTime (8 s).
#[test]
fn nuke_silo_door_opens_before_its_missile_is_ready() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "ChinaNuclearMissileLauncher", [1000.0, 1000.0, 40.0]],
            [2, 2, "AmericaPowerPlant", [1600.0, 1600.0, 40.0]],
            [3, 1, "ChinaPowerPlant", [1000.0, 700.0, 40.0]],
        ],
        "messages": [
            [10850, 1, {"type": "do_special_power_at_location", "power": "SuperweaponNeutronMissile", "position": [1600.0, 1600.0, 40.0], "angle": 0.0, "source": 1}],
        ],
        "expect": [
            {"tick": 10559, "object": 1, "see": "Closed until 8 s before the power is ready", "flags": []},
            {"tick": 10561, "object": 1, "see": "then opening", "flags": ["DOOR_1_OPENING"]},
            {"tick": 10800, "object": 1, "see": "until just before ready", "flags": ["DOOR_1_OPENING"]},
            {"tick": 10801, "object": 1, "see": "open while the missile is ready", "flags": ["DOOR_1_WAITING_OPEN"]},
            {"tick": 10852, "object": 1, "see": "Fired: waiting to close", "flags": ["DOOR_1_WAITING_TO_CLOSE"]},
            {"tick": 10912, "object": 1, "see": "after DoorWaitOpenTime it closes", "flags": ["DOOR_1_CLOSING"]},
            {"tick": 11200, "object": 1, "see": "closed after DoorCloseTime", "flags": []},
        ],
    }));
}

/// The Nuke Silo's neutron missile: NeutronMissileUpdate climbs off the pad, turns
/// for the point 500 above the target and drops straight down; HeightDieUpdate
/// kills it 100 above the ground, and NeutronMissileSlowDeathBehavior's waves
/// flatten the base around the target. Its scorch blasts switch off the shadows of
/// the trees they reach (`doScorchBlast`).
#[test]
fn nuke_silo_missile_destroys_the_target_base() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "ChinaNuclearMissileLauncher", [1000.0, 1000.0, 40.0]],
            [2, 2, "AmericaPowerPlant", [1600.0, 1600.0, 40.0]],
            [3, 1, "ChinaPowerPlant", [1000.0, 700.0, 40.0]],
            [4, 2, "AmericaInfantryRanger", [1650.0, 1600.0, 40.0]],
            [5, 2, "AmericaTankCrusader", [1750.0, 1600.0, 40.0]],
            [6, 2, "AmericaInfantryRanger", [1850.0, 1600.0, 40.0]],
            [7, 1000, "GenericTree", [1600.0, 1700.0, 40.0]],
        ],
        "messages": [
            [10850, 1, {"type": "do_special_power_at_location", "power": "SuperweaponNeutronMissile", "position": [1600.0, 1600.0, 40.0], "angle": 0.0, "source": 1}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 10990, "object": 4, "see": "The missile is still falling", "health": 180.0},
            {"tick": 11030, "object": 4, "see": "The first waves only topple and scorch", "health": 180.0},
            {"tick": 11500, "object": 4, "see": "The sixth wave killed the Ranger", "removed": true},
            {"tick": 11500, "object": 5, "see": "and the Crusader 150 out", "removed": true},
            {"tick": 11500, "object": 2, "see": "and flattened the Power Plant", "removed": true},
            {"tick": 11500, "object": 6, "see": "The Ranger 250 out is past the waves", "dead": false},
            {"tick": 10990, "object": 7, "see": "The tree still casts its shadow", "shadowless": false},
            {"tick": 11500, "object": 7, "see": "The scorch blasts took the tree's shadow", "shadowless": true},
        ],
    }));
}

/// Source-derived SupplyWarehouseCripplingBehavior and SupplyWarehouseDockUpdate: a
/// shot that takes a supply warehouse below UnitReallyDamagedThreshold cripples its
/// dock, killing the ground truck inside. It heals SelfHealAmount every SelfHealDelay
/// once SelfHealSupression has passed since the hit, and above the threshold the dock
/// lets the supply center's replacement truck in again.
#[test]
fn crippled_supply_warehouse_kills_its_docker_and_heals() {
    play(json!({
        "money": [[1, 0]],
        "initial_health": [[2, 40]],
        "objects": [
            [1, 1, "ChinaSupplyCenter", [650.0, 800.0, 0.0]],
            [2, 1000, "SupplyWarehouse", [1000.0, 500.0, 0.0]],
            [3, 1, "ChinaVehicleSupplyTruck", [800.0, 600.0, 0.0]],
            [4, 1, "AmericaTankCrusader", [1000.0, 660.0, 0.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [1, 1, {"type": "dock", "target": 2}],
            [205, 1, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [206, 1, {"type": "do_force_attack_object", "target": 2}],
            [260, 1, {"type": "do_stop"}],
        ],
        "expect": [
            {"tick": 220, "object": 3, "see": "The truck is inside the dock", "flags": ["DOCKING", "DOCKING_ACTIVE"]},
            {"tick": 230, "object": 2, "see": "One shell takes the warehouse to 34%", "health": 340.0},
            {"tick": 230, "object": 3, "see": "Crippling kills the truck inside", "dead": true},
            {"tick": 310, "object": 2, "see": "No self-heal within 3 s of the hit", "health": 340.0},
            {"tick": 400, "object": 2, "see": "Then 5 every half second", "health": 370.0},
            {"tick": 500, "object": 5, "see": "The healed dock admits the replacement truck", "state": "AI_DOCK", "flags": ["DOCKING", "DOCKING_ACTIVE", "CARRYING"]},
            {"tick": 500, "object": 2, "see": "The warehouse keeps healing", "health": 405.0},
        ],
    }));
}

/// SupplyCenterDockUpdate::action pays getObject()->getControllingPlayer(): after
/// PLAYER_TRANSFER_OWNERSHIP_PLAYER hands a supply center and its truck to another
/// player (as md_gla05 hands the captured Chinese base to the GLA player), the boxes the
/// truck brings back pay the new owner, not the one who built the center.
#[test]
fn a_transferred_supply_center_pays_its_new_owner() {
    let script = json!({
        "name": "Hand over", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "player_transfer_ownership", "from": "player1", "to": "player0"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 0, "players": [
            {"player": 1, "template": "FactionChina", "start": 1, "team": 1},
            {"player": 2, "template": "FactionChina", "start": 2, "team": 1}]},
        "objects": [
            [900, 2, "ChinaSupplyCenter", [650.0, 800.0, 0.0]],
            [901, 2, "SupplyWarehouse", [1000.0, 500.0, 0.0]],
            [902, 2, "ChinaVehicleSupplyTruck", [800.0, 600.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "messages": [
            [5, 1, {"type": "create_selected_group", "new_group": true, "objects": [902]}],
            [6, 1, {"type": "dock", "target": 901}],
        ],
        "expect": [
            {"tick": 10, "object": 900, "see": "The center is the new owner's", "player": 1},
            {"tick": 900, "object": 900, "see": "Its deposits pay the new owner", "money": 300},
        ],
    }));
}

/// ActionManager::canResumeConstructionOf lets an allied dozer resume a site, but
/// DozerActionDoActionState fails a build for another player's site: the ally drives to
/// the unfinished plant and only waits there, until its owner's dozer finishes it.
#[test]
fn an_allied_dozer_cannot_build_an_allys_site() {
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1, "team": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2, "team": 1}
        ]},
        "objects": [
            [900, 1, "AmericaVehicleDozer", [1000.0, 850.0, 40.0]],
            [901, 2, "AmericaVehicleDozer", [1000.0, 1100.0, 40.0]]
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [900]}],
            [0, 2, {"type": "create_selected_group", "new_group": true, "objects": [901]}],
            [1, 2, {"type": "dozer_construct", "unit": "AmericaPowerPlant", "position": [1150.0, 1000.0, 0.0], "angle": 0.0}],
            [150, 2, {"type": "do_stop"}],
            [200, 1, {"type": "resume_construction", "target": 906}],
            [400, 2, {"type": "resume_construction", "target": 906}]
        ],
        "expect": [
            {"tick": 390, "object": 900, "see": "The allied dozer reaches the stopped plant", "near": [1105.0, 975.0]},
            {"tick": 390, "object": 906, "see": "but does not build it", "player": 2, "construction": 2.8333335},
            {"tick": 1100, "object": 906, "see": "Its owner's dozer finishes it", "construction": -1.0}
        ]
    }));
}

/// Object::onDisabledEdge cancels a dozer's current task when it becomes disabled: an
/// ECM Tank subdues a dozer building a power plant, and once the dozer recovers the
/// plant stays half built until it is ordered back.
#[test]
fn a_disabled_dozer_abandons_its_construction() {
    play(json!({
        "money": [[1, 10000]],
        "objects": [
            [1, 1, "AmericaVehicleDozer", [350.0, 500.0, 60.0]],
            [2, 2, "ChinaTankECM", [350.0, 800.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [0, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [1, 1, {"type": "dozer_construct", "unit": "AmericaPowerPlant", "position": [500.0, 500.0, 0.0], "angle": 0.0}],
            [300, 2, {"type": "do_attack_object", "target": 1}],
            [500, 2, {"type": "do_move_to", "position": [350.0, 1000.0, 40.0]}],
        ],
        "expect": [
            {"tick": 400, "object": 3, "see": "The dozer builds the plant", "construction": 45.66672},
            {"tick": 1000, "object": 1, "see": "The subdued dozer recovered", "state": "AI_IDLE", "near": [454.0, 495.0], "within": 1},
            {"tick": 1000, "object": 3, "see": "but dropped the plant half built", "construction": 49.83342},
        ],
    }));
}

/// The Nuclear Missile Launcher's ProductionUpdate lists DISABLED_UNDERPOWERED in its
/// DisabledTypesToProcess, so without a power plant it still researches Uranium
/// Shells (an IGNORES_UNDERPOWERED button); GameLogic::update skips other modules of
/// an underpowered object.
#[test]
fn nuclear_missile_launcher_researches_without_power() {
    play(json!({
        "money": [[1, 10000]],
        "objects": [
            [1, "ChinaNuclearMissileLauncher", [500.0, 500.0, 40.0]],
        ],
        "messages": [
            [5, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [6, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_ChinaUraniumShells"}],
        ],
        "expect": [
            {"tick": 100, "object": 1, "see": "The unpowered launcher took the $2500 research", "money": 7500, "queued": 1},
            {"tick": 600, "object": 1, "see": "and a third of it is done", "progress": 33.0},
        ],
    }));
}

/// Source-derived AIUpdateInterface::computePath's exit-factory case: a Crusader leaving
/// its War Factory takes a straight path out (AI_FOLLOW_EXITPRODUCTION_PATH may path
/// through units), and the idle Crusader parked on that line steps aside
/// (Pathfinder::moveAlliesAwayFromDestination) instead of blocking the door.
#[test]
fn a_factory_exit_moves_a_parked_ally_aside() {
    play(json!({
        "money": [[1, 2000]],
        "objects": [
            [1, "AmericaWarFactory", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [1, "AmericaTankCrusader", [500.0, 463.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaTankCrusader", "production_id": 1}],
        ],
        "expect": [
            {"tick": 404, "object": 3, "see": "The parked Crusader waits on the exit line", "state": "AI_IDLE", "near": [505, 465], "within": 1},
            {"tick": 404, "object": 4, "see": "The new Crusader rolls out of the door", "state": "AI_FOLLOW_EXITPRODUCTION_PATH", "near": [440, 470]},
            {"tick": 470, "object": 3, "see": "The parked Crusader has stepped aside", "state": "AI_IDLE", "near": [526, 494]},
            {"tick": 560, "object": 4, "see": "The new Crusader stops where the exit path ends", "state": "AI_IDLE", "near": [520, 460], "within": 2},
        ],
    }));
}

/// PLAYER_DISABLE_UNIT_CONSTRUCTION (Player::setUnitsShouldBuild, allowedToBuild): the
/// barracks' queued Ranger is cancelled and refunded by ProductionUpdate, and a new
/// order is refused. PLAYER_HAS_SCIENCEPURCHASEPOINTS sees the starting point.
#[test]
fn disabling_unit_construction_cancels_the_queue() {
    let disable = json!({
        "name": "Disable", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 2,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "unit_construction", "player": "<This Player>", "enabled": false}],
        "false_actions": [],
    });
    let points = json!({
        "name": "Points", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "science_purchase_points", "player": "<This Player>", "points": 1}]],
        "actions": [{"type": "give_money", "player": "<This Player>", "amount": 1}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaBarracks", [1250.0, 700.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [disable, points], "groups": []}],
        "messages": [
            [5, 1, {"type": "create_selected_group", "new_group": true, "objects": [900]}],
            [6, 1, {"type": "queue_unit_create", "unit": "AmericaInfantryRanger", "production_id": 1}],
            [100, 1, {"type": "queue_unit_create", "unit": "AmericaInfantryRanger", "production_id": 2}],
        ],
        "expect": [
            {"tick": 10, "object": 900, "see": "The point paid $1 and the Ranger is queued", "money": 9776, "queued": 1},
            {"tick": 61, "object": 900, "see": "Disabled units: the Ranger is cancelled and refunded", "money": 10001, "queued": 0},
            {"tick": 110, "object": 900, "see": "and a new order is refused", "money": 10001, "queued": 0},
        ],
    }));
}

/// PLAYER_ADD_SKILLPOINTS promotes the player (Player::addSkillPoints), so
/// PLAYER_HAS_SCIENCEPURCHASEPOINTS sees the new rank's point; PLAYER_DISABLE_FACTORIES
/// script-disables the player's barracks (Player::setObjectsEnabled), which stops its
/// production; QUICKVICTORY ends the game on the next frame without a window.
#[test]
fn script_skill_points_factories_and_quick_victory() {
    let start = json!({
        "name": "Start", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [
            {"type": "add_skill_points", "player": "<This Player>", "points": 1000},
            {"type": "set_timer", "counter": "disable", "frames": 60},
            {"type": "set_timer", "counter": "win", "frames": 150},
        ],
        "false_actions": [],
    });
    let points = json!({
        "name": "Points", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "science_purchase_points", "player": "<This Player>", "points": 2}]],
        "actions": [{"type": "give_money", "player": "<This Player>", "amount": 1}],
        "false_actions": [],
    });
    let disable = json!({
        "name": "Disable", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "timer_expired", "counter": "disable"}]],
        "actions": [{"type": "player_objects_enabled", "player": "<This Player>", "object": "AmericaBarracks", "enabled": false}],
        "false_actions": [],
    });
    let win = json!({
        "name": "Win", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "timer_expired", "counter": "win"}]],
        "actions": [{"type": "quick_victory"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaBarracks", [1250.0, 700.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [start, points, disable, win], "groups": []}],
        "messages": [
            [5, 1, {"type": "create_selected_group", "new_group": true, "objects": [900]}],
            [6, 1, {"type": "queue_unit_create", "unit": "AmericaInfantryRanger", "production_id": 1}],
        ],
        "expect": [
            {"tick": 10, "object": 900, "see": "The rank 2 point paid $1; the Ranger is queued", "money": 9776, "queued": 1, "progress": 1.3, "ending": "none"},
            {"tick": 100, "object": 900, "see": "The script-disabled barracks stopped building", "queued": 1, "progress": 18.0},
            {"tick": 148, "object": 900, "see": "and stays stopped", "progress": 18.0, "ending": "none"},
            {"tick": 152, "object": 900, "see": "QUICKVICTORY ended the game at once", "ending": "over"},
        ],
    }));
}

/// SKIRMISH_ATTACK_NEAREST_GROUP_WITH_VALUE (getNearestGroupWithValue over the
/// partition cells' cash value): the Ranger's team attack-moves toward the nearest cell
/// whose enemy value (the war factory's BuildCost, spread over its vision range) is
/// above the required value.
#[test]
fn team_attack_moves_to_the_nearest_enemy_value() {
    let attack = json!({
        "name": "Attack", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "attack_nearest_value", "team": "teamplayer0", "value": 1000}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaInfantryRanger", [1000.0, 700.0, 0.0]],
            [901, 2, "AmericaWarFactory", [1600.0, 1200.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [attack], "groups": []}],
        "expect": [
            {"tick": 5, "object": 900, "see": "The script attack-moves the Ranger's team", "state": "AI_ATTACK_MOVE_TO"},
            {"tick": 1800, "object": 900, "see": "It stops beside the war factory", "state": "AI_IDLE", "near": [1520, 1141], "within": 10},
        ],
    }));
}

/// DockUpdate::update of a supply source: while a Worker (DOZER and HARVESTER) it
/// lets in is at DOCKING_BEGINNING, walking up to the pile, its drawable's MOVING is
/// cleared, so it plays its docking animation instead of walking.
#[test]
fn worker_entering_a_supply_pile_drops_its_walk() {
    let Some(vfs) = crate::common::vfs() else {
        return;
    };
    let aim = json!({"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false});
    let unit = |id: u32, player: u32, unit: &str, [x, y, z]: [f32; 3]| json!({"id": id, "player": player, "unit": unit, "position": [x, y, z], "aim_inputs": aim, "module_tags": null});
    let scenario = json!({
        "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "seed": 1, "tick_limit": 900,
        "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
        "objects": [
            unit(1, 1, "GLASupplyStash", [1000.0, 1000.0, 0.0]),
            unit(2, 1000, "SupplyPileSmall", [1051.0, 1350.0, 0.0]),
            unit(3, 1, "GLAInfantryWorker", [1051.0, 1200.0, 0.0]),
        ],
        "messages": [
            {"tick": 1, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [3]}},
            {"tick": 2, "player": 1, "message": {"type": "dock", "target": 2}},
        ],
    });
    let mut world = rgenerals_scenario::load_value(vfs, scenario)
        .unwrap()
        .initial;
    let (mut cleared, mut walked) = (0, 0);
    while world.tick() < 900 {
        world.step(|_| {});
        let core = world.core();
        let moving = (core
            .object(3)
            .and_then(|o| o.ai())
            .and_then(|ai| ai.motion()))
        .is_some_and(|m| m.snapshot().model_moving);
        if core.dock_clears_moving(3) {
            assert!(core.model_flags(3).contains(&"DOCKING_BEGINNING"));
            cleared += usize::from(moving);
        } else {
            walked += usize::from(moving);
        }
    }
    assert!(cleared > 0 && walked > 0, "{cleared} {walked}");
}

/// Source-derived (FireWeaponWhenDeadBehavior::onDie): a China Power Plant's death
/// explosion never goes off before it is built, so cancelling the site spares the
/// dozer next to it.
#[test]
fn cancelled_china_power_plant_does_not_explode() {
    play(json!({
        "money": [[1, 10000]],
        "objects": [
            [1, "ChinaVehicleDozer", [450, 500, 0]],
            [1, "ChinaInfantryRedguard", [600, 590, 0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "dozer_construct", "unit": "ChinaPowerPlant", "position": [600, 500, 0], "angle": 0}],
            [149, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [150, 1, {"type": "dozer_cancel_construct"}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 140, "object": 3, "see": "The plant is going up", "unit": "ChinaPowerPlant", "health": 41},
            {"tick": 151, "object": 3, "see": "Cancelled site removed", "removed": true},
            {"tick": 200, "object": 1, "see": "No explosion hurt the dozer", "health": 250},
            {"tick": 200, "object": 2, "see": "Nor the Red Guard beside it", "health": 120},
        ],
    }));
}

/// Source-derived (ActiveBody::estimateDamage): sniper fire estimates nothing against a
/// structure under construction, so a Pathfinder ordered to shoot a Stinger Site still
/// being built has no weapon for it.
#[test]
fn pathfinder_cannot_snipe_a_stinger_site_under_construction() {
    play(json!({
        "money": [[2, 10000]],
        "objects": [
            [2, "GLAInfantryWorker", [450, 500, 0]],
            [2, "GLABarracks", [300, 900, 0]],
            [1, "AmericaInfantryPathfinder", [1300, 500, 0]],
        ],
        "messages": [
            [0, 2, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 2, {"type": "dozer_construct", "unit": "GLAStingerSite", "position": [600, 500, 0], "angle": 0}],
            [150, 2, {"type": "do_move_to", "position": [100, 500, 0]}],
            [300, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [301, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 299, "object": 4, "see": "The abandoned site is still unfinished", "unit": "GLAStingerSite", "health": 39.888878},
            {"tick": 302, "object": 3, "see": "The attack fails at once", "state": "AI_IDLE"},
            {"tick": 700, "object": 3, "see": "The Pathfinder never fires at it", "shots": 0},
        ],
    }));
}

/// GLA fake buildings. Become Real (OBJECT_UPGRADE Upgrade_BecomeRealGLABarracks, 10
/// seconds) swaps a fake barracks for a real GLABarracks at full health in its place
/// (ReplaceObjectUpgrade). Detonate Fake Building fires the fake's SuicideWeapon: it
/// dies, and its FINAL FakeStructureDetonationWeapon hurts a Ranger beside it.
#[test]
fn fake_barracks_becomes_real_or_detonates() {
    play(json!({
        "money": [[1, 1000], [2, 0]],
        "objects": [
            [1, 1, "FakeGLABarracks", [800, 1000, 40.0]],
            [2, 1, "FakeGLABarracks", [1200, 1000, 40.0]],
            [3, 2, "AmericaInfantryRanger", [1200, 1070, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_BecomeRealGLABarracks"}],
            [3, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [4, 1, {"type": "do_weapon", "slot": 0, "max_shots": 1}],
        ],
        "expect": [
            {"tick": 10, "object": 2, "see": "The detonated fake is gone", "removed": true},
            {"tick": 10, "object": 3, "see": "and its blast hurt the Ranger", "health": 130},
            {"tick": 299, "object": 1, "see": "The other fake is still upgrading", "unit": "FakeGLABarracks", "queued": 1},
            {"tick": 302, "object": 1, "see": "It is replaced", "removed": true},
            {"tick": 302, "object": 43, "see": "by a real barracks in its place", "unit": "GLABarracks", "near": [800, 1000], "within": 1, "health": 1000},
        ],
    }));
}

/// Source-derived (ArmorUpgrade, Upgrade_GLAFortifiedStructure): researched at the
/// Palace, Fortified Structure gives GLA buildings GLAUpgradedStructureArmor. A
/// Crusader's 60 ARMOR_PIERCING shell then does 45 (DEFAULT 75%) to a supply stash.
#[test]
fn gla_fortified_structure_hardens_buildings() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, 1, "GLAPalace", [700, 1000, 40.0]],
            [2, 1, "GLASupplyStash", [1100, 1000, 40.0]],
            [3, 2, "AmericaTankCrusader", [1300, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_GLAFortifiedStructure"}],
            [3, 2, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [4, 2, {"type": "do_attack_object", "target": 2}],
        ],
        "expect": [
            {"tick": 100, "object": 2, "see": "Each shell takes 60 off the stash", "health": 1940},
            {"tick": 160, "object": 2, "see": "a second one", "health": 1880},
            {"tick": 940, "object": 2, "see": "Up to the upgrade's completion", "health": 1100},
            {"tick": 1000, "object": 2, "see": "Fortified, a shell takes only 45", "health": 1055},
            {"tick": 1060, "object": 2, "see": "and the next one too", "health": 1010},
        ],
    }));
}

/// Stock production: a GLA Arms Dealer builds a Technical (one of its
/// BuildVariations) and a China War Factory a Battlemaster. Each comes out by its
/// exit path for its price.
#[test]
fn arms_dealer_and_china_war_factory_build_their_units() {
    play(json!({
        "money": [[1, 5000], [2, 5000]],
        "objects": [
            [1, 1, "GLAArmsDealer", [700, 1000, 40.0]],
            [2, 2, "ChinaWarFactory", [1300, 1000, 40.0]],
            [3, 2, "ChinaPowerPlant", [1300, 1300, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_unit_create", "unit": "GLAVehicleTechnical", "production_id": 1}],
            [3, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [4, 2, {"type": "queue_unit_create", "unit": "ChinaTankBattleMaster", "production_id": 1}],
        ],
        "expect": [
            {"tick": 10, "object": 2, "see": "The Battlemaster costs $800", "money": 4200},
            {"tick": 600, "object": 4, "see": "The Arms Dealer built a Technical", "unit": "GLAVehicleTechnicalChassisThree", "state": "AI_IDLE", "money": 4500},
            {"tick": 600, "object": 5, "see": "The War Factory built a Battlemaster", "unit": "ChinaTankBattleMaster", "state": "AI_IDLE", "near": [1375, 965], "within": 2},
        ],
    }));
}

/// Source-derived (PropagandaTowerBehavior UpgradeRequired, evaluateMoraleBonus): a
/// Speaker Tower heals a nearby Overlord by 2% of its 1100 a second (44 every two
/// seconds). Once the Propaganda Center's Subliminal Messaging is researched it heals
/// 4% (88) and adds SUBLIMINAL. Nationalism then gives NATIONALISM to China's units,
/// shown here on a Red Guard horde.
#[test]
fn propaganda_center_upgrades_boost_speaker_tower_and_hordes() {
    play(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, 1, "ChinaPropagandaCenter", [700, 700, 40.0]],
            [2, 1, "ChinaPowerPlant", [700, 1000, 40.0]],
            [3, 1, "ChinaSpeakerTower", [1100, 1000, 40.0]],
            [4, 1, "ChinaTankOverlord", [1150, 1000, 40.0]],
            [5, 1, "ChinaInfantryRedguard", [1300, 1300, 40.0]],
            [6, 1, "ChinaInfantryRedguard", [1310, 1300, 40.0]],
            [7, 1, "ChinaInfantryRedguard", [1320, 1300, 40.0]],
            [8, 1, "ChinaInfantryRedguard", [1300, 1310, 40.0]],
            [9, 1, "ChinaInfantryRedguard", [1310, 1310, 40.0]],
            [10, 1, "ChinaInfantryRedguard", [1320, 1310, 40.0]],
        ],
        "initial_health": [[4, 1]],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_ChinaSubliminalMessaging"}],
            [3, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_Nationalism"}],
        ],
        "expect": [
            {"tick": 1100, "object": 4, "see": "The Speaker Tower heals the Overlord", "min_health": 773, "max_health": 774, "bonuses": ["ENTHUSIASTIC"]},
            {"tick": 1160, "object": 4, "see": "by 44 every two seconds", "min_health": 817, "max_health": 818},
            {"tick": 1300, "object": 4, "see": "Subliminal Messaging is done", "min_health": 992, "max_health": 993, "bonuses": ["ENTHUSIASTIC", "SUBLIMINAL"]},
            {"tick": 1360, "object": 4, "see": "and the tower heals 88 every two seconds", "min_health": 1080, "max_health": 1081},
            {"tick": 2900, "object": 5, "see": "The Red Guards are a horde", "bonuses": ["HORDE"]},
            {"tick": 3100, "object": 5, "see": "and with Nationalism also nationalistic", "bonuses": ["HORDE", "NATIONALISM"]},
        ],
    }));
}

/// Source-derived (PowerPlantUpgrade, EnergyBonus 15): the Superweapon General's
/// Advanced Control Rods raise its power plant from 5 to 20 power.
#[test]
fn advanced_control_rods_boost_power_plant_output() {
    play(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, 1, "SupW_AmericaPowerPlant", [700, 700, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "SupW_Upgrade_AmericaAdvancedControlRods"}],
        ],
        "expect": [
            {"tick": 100, "object": 1, "see": "The plain plant makes 5 power", "power": 5},
            {"tick": 1000, "object": 1, "see": "the upgraded one 20", "power": 20, "money": 8500},
        ],
    }));
}

/// Source-derived (GrantUpgradeCreate Upgrade_CostReduction, CostModifierUpgrade
/// EffectKindOf VEHICLE -10%): owning an oil refinery makes vehicles 10% cheaper, so
/// a Crusader costs 810 instead of 900. Player::addKindOfProductionCostChange
/// reference-counts the equal change, so a second refinery gives no further discount.
#[test]
fn oil_refinery_discounts_vehicles() {
    for (refineries, left) in [(0, 4100), (1, 4190), (2, 4190)] {
        let mut objects = vec![
            json!([1, 1, "AmericaWarFactory", [700, 700, 40.0]]),
            json!([2, 1, "AmericaPowerPlant", [700, 1100, 40.0]]),
        ];
        for n in 0..refineries {
            objects.push(json!([
                3 + n,
                1,
                "TechOilRefinery",
                [1200, 900 + 300 * n, 40.0]
            ]));
        }
        play(json!({
            "money": [[1, 5000]],
            "objects": objects,
            "messages": [
                [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
                [2, 1, {"type": "queue_unit_create", "unit": "AmericaTankCrusader", "production_id": 1}],
            ],
            "expect": [
                {"tick": 10, "object": 1, "see": "The Crusader's price depends on the refinery", "queued": 1, "money": left},
            ],
        }));
    }
}

/// Source-derived (VeterancyGainCreate ScienceRequired): training sciences raise the
/// starting rank of newly built units. With Infa_SCIENCE_RedGuardTraining the
/// Infantry General's Mini Gunners leave the barracks Elite instead of Veteran, and
/// with SCIENCE_BattlemasterTraining China's Battlemasters leave the war factory
/// Elite.
#[test]
fn training_sciences_raise_starting_rank() {
    let grant = |sciences: &[&str]| {
        json!({
            "name": "Grant", "active": true, "one_shot": true, "easy": true,
            "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
            "conditions": [[{"type": "true"}]],
            "actions": sciences.iter().map(|s| json!({"type": "grant_science", "player": "<This Player>", "science": s})).collect::<Vec<_>>(),
            "false_actions": [],
        })
    };
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 5000, "players": [
            {"player": 1, "template": "FactionChinaInfantryGeneral", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "Infa_ChinaBarracks", [1250, 900, 0.0]],
            [901, 1, "ChinaWarFactory", [1250, 1300, 0.0]],
            [902, 1, "ChinaPowerPlant", [1500, 1100, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [grant(&["Infa_SCIENCE_RedGuardTraining", "SCIENCE_BattlemasterTraining"])], "groups": []}],
        "messages": [
            [10, 1, {"type": "create_selected_group", "new_group": true, "objects": [900]}],
            [11, 1, {"type": "queue_unit_create", "unit": "Infa_ChinaInfantryMiniGunner", "production_id": 1}],
            [12, 1, {"type": "create_selected_group", "new_group": true, "objects": [901]}],
            [13, 1, {"type": "queue_unit_create", "unit": "ChinaTankBattleMaster", "production_id": 2}],
        ],
        "expect": [
            {"tick": 600, "object": 907, "see": "The trained Mini Gunner is Elite", "unit": "Infa_ChinaInfantryMiniGunner", "level": 2},
            {"tick": 600, "object": 908, "see": "and so is the trained Battlemaster", "unit": "ChinaTankBattleMaster", "level": 2, "health": 520},
        ],
        "allowed_boundaries": [],
    }));
}

/// Source-derived (AutoHealBehavior AffectsWholePlayer, ArtilleryPlatformGun): a
/// player's Hospital heals all its infantry and its Repair Bay all its non-aircraft
/// vehicles by 2 every second, wherever they are; a Comanche is not healed. The
/// Artillery Platform shells an enemy tank in range, 100 every 7 seconds.
#[test]
fn tech_hospital_repair_bay_and_artillery_platform() {
    play(json!({
        "objects": [
            [1, 1, "TechHospital", [700, 700, 40.0]],
            [2, 1, "TechRepairbay", [700, 1100, 40.0]],
            [3, 1, "AmericaInfantryRanger", [1600, 1600, 40.0]],
            [4, 1, "AmericaTankCrusader", [1600, 1700, 40.0]],
            [5, 1, "AmericaVehicleComanche", [1700, 1600, 40.0]],
            [6, 1, "TechArtilleryPlatform", [1000, 500, 40.0]],
            [7, 2, "ChinaTankBattleMaster", [1300, 500, 40.0]],
        ],
        "initial_health": [[3, 50], [4, 50], [5, 50]],
        "expect": [
            {"tick": 30, "object": 3, "see": "The hospital heals the far Ranger", "health": 92},
            {"tick": 300, "object": 3, "see": "2 every second", "health": 110},
            {"tick": 30, "object": 4, "see": "The repair bay heals the Crusader", "health": 242},
            {"tick": 300, "object": 4, "see": "at the same rate", "health": 260},
            {"tick": 300, "object": 5, "see": "but not the Comanche", "health": 110},
            {"tick": 90, "object": 7, "see": "The artillery platform shells the enemy tank", "health": 300},
            {"tick": 300, "object": 7, "see": "again seven seconds later", "health": 200},
        ],
    }));
}

/// Source-derived (RepairDockUpdate TimeForFullHeal 5 s, MSG_GET_REPAIRED): a damaged
/// Crusader ordered onto a captured repair pad docks and regains its missing 336
/// health over 150 frames, 2.24 a frame, then leaves the dock.
#[test]
fn tech_repair_pad_heals_a_docked_vehicle() {
    play(json!({
        "objects": [
            [1, 1, "TechRepairPad", [1000, 1000, 40.0]],
            [2, 1, "AmericaTankCrusader", [1200, 1000, 40.0]],
        ],
        "initial_health": [[2, 30]],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 1, {"type": "get_repaired", "target": 1}],
        ],
        "expect": [
            {"tick": 200, "object": 2, "see": "The Crusader drives onto the pad", "state": "AI_DOCK", "health": 144},
            {"tick": 400, "object": 2, "see": "and is repaired 2.24 a frame", "min_health": 466.0, "max_health": 467.0},
            {"tick": 500, "object": 2, "see": "then leaves fully repaired", "state": "AI_IDLE", "health": 480},
        ],
    }));
}
