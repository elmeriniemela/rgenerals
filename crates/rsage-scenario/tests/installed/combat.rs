//! Stock ground combat: attack orders, turrets, projectiles, guard, veterancy and victory.
//! Skips without RSAGE_PROFILE.
use crate::common::play;
use serde_json::json;

/// Ranger 1 walks for 10 s, is stopped, then ordered to attack Ranger 2 out of range: it
/// approaches, turns to face Ranger 2, fires from about 18 s, and Ranger 2 plays its
/// death clip, sinks after 3 s and disappears after 8 s.
#[test]
fn ranger_move_attack() {
    play(json!({
        "objects": [
            [1, "AmericaInfantryRanger", [1010.0, 649.0, 40.0]],
            [2, "AmericaInfantryRanger", [1250.0, 1050.0, 35.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [0, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [30, 1, {"type": "do_move_to", "position": [1100.0, 800.0, 0.0]}],
            [300, 1, {"type": "do_stop"}],
            [330, 1, {"type": "do_attack_object", "target": 2}],
            [600, 2, {"type": "do_attack_object", "target": 1}],
        ],
        "expect": [
            {"tick": 101, "object": 1, "see": "Ranger 1 walks", "state": "AI_MOVE_TO"},
            {"tick": 300, "object": 1, "see": "Ranger 1 stopped by the stop order", "state": "AI_IDLE", "near": [1100.2, 809.9], "within": 2},
            {"tick": 332, "object": 1, "see": "attack order received out of range; Ranger 1 starts approaching", "state": "AI_ATTACK_OBJECT", "near": [1100.2, 809.9], "within": 2},
            {"tick": 555, "object": 1, "see": "Ranger 1 fires its first shots after closing in", "state": "AI_ATTACK_OBJECT", "near": [1240, 950], "within": 2, "min_shots": 1},
            {"tick": 700, "object": 2, "see": "Ranger 2 returns fire without moving", "state": "AI_ATTACK_OBJECT", "near": [1250.5, 1050.5], "within": 1},
            {"tick": 900, "object": 2, "see": "Ranger 2 plays its death clip", "state": "AI_DEAD", "dead": true},
            {"tick": 1200, "object": 2, "see": "Ranger 2 corpse has disappeared", "removed": true},
            {"tick": 1200, "object": 1, "see": "Ranger 1 survives with 25 health", "health": 25.0, "shots": 36},
        ],
    }));
}

/// The enemies are ordered at 15 s to attack and walk over; idle Rangers return fire.
#[test]
fn ranger_sandbox() {
    play(json!({
        "objects": [
            [1, "AmericaInfantryRanger", [1010.0, 649.0, 40.0]],
            [1, "AmericaInfantryRanger", [1040.0, 662.0, 40.0]],
            [2, "AmericaInfantryRanger", [1250.0, 1050.0, 35.0]],
            [2, "AmericaInfantryRanger", [1290.0, 1030.0, 37.5]],
        ],
        "messages": [
            [450, 2, {"type": "create_selected_group", "new_group": true, "objects": [3, 4]}],
            [450, 2, {"type": "do_attack_object", "target": 1}],
        ],
        "expect": [
            {"tick": 900, "object": 3, "see": "enemy Ranger 3 walked over and attacks", "state": "AI_ATTACK_OBJECT", "near": [1081.7, 735.8], "within": 5},
            {"tick": 1000, "object": 2, "see": "Ranger 2 returns fire automatically", "state": "AI_ATTACK_OBJECT"},
            {"tick": 1800, "object": 1, "see": "Ranger 1 corpse has disappeared", "removed": true},
            {"tick": 1800, "object": 2, "see": "Ranger 2 corpse has disappeared", "removed": true},
            {"tick": 1800, "object": 4, "see": "enemy Ranger 4 corpse has disappeared", "removed": true},
            {"tick": 1800, "object": 3, "see": "enemy Ranger 3 is the last one standing; its kills made it a veteran and it ends with 48 health", "health": 48.000004},
        ],
    }));
}

/// A USA war factory produces a Crusader (id 4) that appears at tick 404; at tick 451 it
/// is ordered to attack an enemy Crusader (id 3) 195 units away, and at tick 452 the
/// enemy player orders its tank to attack back.
#[test]
fn crusader_duel() {
    play(json!({
        "money": [[1, 2000]],
        "objects": [
            [1, "AmericaWarFactory", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [2, "AmericaTankCrusader", [720.0, 560.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaTankCrusader", "production_id": 1}],
            [8, 1, {"type": "set_rally_point", "object": 1, "position": [650.0, 400.0, 0.0]}],
            [450, 1, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [450, 2, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [451, 1, {"type": "do_attack_object", "target": 3}],
            [452, 2, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 404, "object": 4, "see": "The factory door releases our Crusader", "state": "AI_FOLLOW_EXITPRODUCTION_PATH", "near": [440.0, 470.0], "within": 15},
            {"tick": 520, "object": 4, "see": "Both tanks have fired once and each took 60", "state": "AI_ATTACK_OBJECT", "health": 420, "shots": 1},
            {"tick": 520, "object": 3, "see": "The enemy tank is hit just as hard", "state": "AI_ATTACK_OBJECT", "health": 420, "shots": 1},
            {"tick": 700, "object": 3, "see": "Four exchanges later the enemy has 240 health", "health": 240},
            {"tick": 900, "object": 4, "see": "Seven exchanges in, our tank has 60 health left", "health": 60},
            {"tick": 940, "object": 4, "see": "Our Crusader is destroyed and burns on as a wreck", "dead": true, "state": "AI_DEAD"},
            {"tick": 940, "object": 3, "see": "The enemy Crusader falls one tick later", "dead": true, "state": "AI_DEAD"},
            {"tick": 1000, "object": 4, "see": "The wreck blew apart into hulk and debris pieces and is gone", "removed": true},
            {"tick": 1000, "object": 3, "see": "The enemy wreck is gone too", "removed": true},
        ],
    }));
}

/// A produced Crusader attack-moves past two enemy Humvees and a power plant: it stops to
/// kill each target in range, keeps AI_ATTACK_MOVE_TO and resumes toward the goal.
#[test]
fn crusader_attack_move() {
    play(json!({
        "money": [[1, 2000]],
        "objects": [
            [1, "AmericaWarFactory", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [2, "AmericaPowerPlant", [820.0, 720.0, 40.0]],
            [2, "AmericaVehicleHumvee", [700, 560, 40.0]],
            [2, "AmericaVehicleHumvee", [780.0, 540.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaTankCrusader", "production_id": 1}],
            [8, 1, {"type": "set_rally_point", "object": 1, "position": [650.0, 400.0, 0.0]}],
            [450, 1, {"type": "create_selected_group", "new_group": true, "objects": [6]}],
            [451, 1, {"type": "do_attack_move_to", "position": [900.0, 700.0, 0.0]}],
        ],
        "expect": [
            {"tick": 404, "object": 6, "see": "The factory door releases the Crusader", "state": "AI_FOLLOW_EXITPRODUCTION_PATH", "near": [440.0, 470.0], "within": 15},
            {"tick": 520, "object": 6, "see": "The Crusader is attack-moving toward the first enemy Humvee", "state": "AI_ATTACK_MOVE_TO", "shots": 0},
            {"tick": 600, "object": 4, "see": "It stopped to engage the Humvee: two shells have hit it", "state": "AI_ATTACK_OBJECT", "health": 120},
            {"tick": 760, "object": 4, "see": "The first Humvee is dead and gone", "removed": true},
            {"tick": 760, "object": 6, "see": "The Crusader is attack-moving again with 50 experience", "state": "AI_ATTACK_MOVE_TO", "experience": 50},
            {"tick": 1100, "object": 5, "see": "The second Humvee is dead too", "removed": true},
            {"tick": 1100, "object": 6, "see": "Two kills: 100 experience", "experience": 100, "level": 0},
            {"tick": 1300, "object": 6, "see": "The Crusader reached the destination and idles", "state": "AI_IDLE", "near": [905.0, 705.0], "within": 15},
            {"tick": 1300, "object": 3, "see": "The power plant it passed was never attacked", "health": 800},
        ],
    }));
}

/// A produced Crusader guards a point, leaves it to kill a Humvee inside the guard circle
/// and returns to the point.
#[test]
fn crusader_guard() {
    play(json!({
        "money": [[1, 2000]],
        "objects": [
            [1, "AmericaWarFactory", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [2, "AmericaPowerPlant", [820.0, 720.0, 40.0]],
            [2, "AmericaVehicleHumvee", [800, 600, 40.0]],
            [2, "AmericaVehicleHumvee", [1000, 700, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaTankCrusader", "production_id": 1}],
            [8, 1, {"type": "set_rally_point", "object": 1, "position": [650.0, 400.0, 0.0]}],
            [450, 1, {"type": "create_selected_group", "new_group": true, "objects": [6]}],
            [451, 1, {"type": "do_guard_position", "position": [600.0, 520.0, 0.0], "mode": 0}],
        ],
        "expect": [
            {"tick": 404, "object": 6, "see": "The factory door releases the Crusader", "state": "AI_FOLLOW_EXITPRODUCTION_PATH", "near": [440.0, 470.0], "within": 15},
            {"tick": 520, "object": 6, "see": "The Crusader drives to its guard point", "state": "AI_GUARD", "near": [546.0, 475.0], "within": 20},
            {"tick": 800, "object": 4, "see": "It left the point to shoot the intruder: three hits left it at 60 health", "state": "AI_ATTACK_OBJECT", "health": 60},
            {"tick": 900, "object": 4, "see": "The Humvee is dead and gone", "removed": true},
            {"tick": 900, "object": 6, "see": "The Crusader is back at its post with 50 experience", "state": "AI_GUARD", "near": [605.0, 525.0], "within": 15, "experience": 50},
            {"tick": 2399, "object": 6, "see": "It still guards the point", "state": "AI_GUARD", "near": [605.0, 525.0], "within": 15},
            {"tick": 2399, "object": 5, "see": "The far Humvee was never engaged", "health": 240},
        ],
    }));
}

/// A produced Crusader kills four of five clustered Humvees; their experience makes it a
/// veteran with more health, harder shells and a faster rate of fire.
#[test]
fn crusader_veterancy() {
    play(json!({
        "money": [[1, 2000]],
        "objects": [
            [1, "AmericaWarFactory", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [2, "AmericaVehicleHumvee", [700, 560, 40.0]],
            [2, "AmericaVehicleHumvee", [720, 600, 40.0]],
            [2, "AmericaVehicleHumvee", [690, 600, 40.0]],
            [2, "AmericaVehicleHumvee", [740, 560, 40.0]],
            [2, "AmericaVehicleHumvee", [730, 620, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaTankCrusader", "production_id": 1}],
            [8, 1, {"type": "set_rally_point", "object": 1, "position": [650.0, 400.0, 0.0]}],
            [450, 1, {"type": "create_selected_group", "new_group": true, "objects": [8]}],
            [451, 1, {"type": "do_attack_object", "target": 3}],
            [698, 1, {"type": "do_attack_object", "target": 4}],
            [940, 1, {"type": "do_attack_object", "target": 6}],
            [1181, 1, {"type": "do_attack_object", "target": 7}],
        ],
        "expect": [
            {"tick": 404, "object": 8, "see": "The factory door releases the Crusader", "state": "AI_FOLLOW_EXITPRODUCTION_PATH", "near": [440.0, 470.0], "within": 15},
            {"tick": 700, "object": 8, "see": "The first Humvee is dead: 50 experience, still a regular tank; the others have shot back (480 health became 345)", "experience": 50, "level": 0, "health": 345.0},
            {"tick": 940, "object": 8, "see": "Two more Humvees died together: 150 experience", "experience": 150, "level": 0},
            {"tick": 1200, "object": 8, "see": "The fourth kill makes the Crusader a veteran: maximum health 576, 99 left after the return fire", "experience": 200, "level": 1, "health": 99.0},
            {"tick": 1240, "object": 7, "see": "A veteran shell hits for 66: 240 became 174", "health": 174.0},
            {"tick": 1290, "object": 7, "see": "Veteran shells follow every 50 frames: 108 left", "health": 108.0},
            {"tick": 1400, "object": 7, "see": "The last Humvee is dead and removed", "removed": true},
            {"tick": 1400, "object": 8, "see": "The veteran Crusader has 250 experience", "experience": 250, "level": 1},
        ],
    }));
}

/// A USA war factory produces a Crusader (id 5) that is ordered at tick 451 to attack the
/// enemy power plant (id 3), the enemy's only building; an enemy Humvee (id 4) idles near
/// it and shoots back.
#[test]
fn crusader_victory() {
    play(json!({
        "money": [[1, 2000]],
        "victory": true,
        "objects": [
            [1, "AmericaWarFactory", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [2, "AmericaPowerPlant", [800, 650, 40.0]],
            [2, "AmericaVehicleHumvee", [700.0, 560.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaTankCrusader", "production_id": 1}],
            [8, 1, {"type": "set_rally_point", "object": 1, "position": [650.0, 400.0, 0.0]}],
            [450, 1, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [451, 1, {"type": "do_attack_object", "target": 3}],
        ],
        "expect": [
            {"tick": 404, "object": 5, "see": "The factory door releases the Crusader", "state": "AI_FOLLOW_EXITPRODUCTION_PATH", "near": [440.0, 470.0], "within": 15},
            {"tick": 1000, "object": 3, "see": "Shells are wearing the enemy plant down", "health": 380},
            {"tick": 1369, "object": 4, "see": "Player 2 is still in the game while its plant stands", "defeated": false},
            {"tick": 1371, "object": 4, "see": "The plant is gone: player 2 is defeated and its Humvee killed", "dead": true, "defeated": true},
            {"tick": 1371, "object": 3, "see": "The last enemy structure is removed", "removed": true},
            {"tick": 1500, "object": 4, "see": "The Humvee's wreck is gone too", "removed": true},
            {"tick": 1500, "object": 5, "see": "The winner's Crusader idles on the field", "state": "AI_IDLE"},
        ],
    }));
}

/// A produced Humvee kills an enemy Ranger and then a power plant with its turret gun,
/// holding and recentering the turret when stopped.
#[test]
fn humvee_turret_attack() {
    play(json!({
        "money": [[1, 2000]],
        "objects": [
            [1, "AmericaWarFactory", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [2, "AmericaInfantryRanger", [650, 650, 40.0]],
            [2, "AmericaPowerPlant", [800, 650, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaVehicleHumvee", "production_id": 1}],
            [8, 1, {"type": "set_rally_point", "object": 1, "position": [650.0, 400.0, 0.0]}],
            [450, 1, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [451, 1, {"type": "do_attack_object", "target": 3}],
            [700, 1, {"type": "do_attack_object", "target": 4}],
            [850, 1, {"type": "do_stop"}],
            [1050, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 404, "object": 5, "see": "The factory door releases the Humvee", "state": "AI_FOLLOW_EXITPRODUCTION_PATH", "near": [440.0, 470.0], "within": 15},
            {"tick": 500, "object": 5, "see": "The produced Humvee pursues the Ranger and fires its turret gun", "state": "AI_ATTACK_OBJECT", "shots": 3},
            {"tick": 600, "object": 3, "see": "The Ranger is killed by the Humvee gun", "dead": true},
            {"tick": 600, "object": 5, "see": "The Humvee completes its first target", "state": "AI_IDLE", "shots": 18},
            {"tick": 800, "object": 4, "see": "COMANCHE_VULCAN damage is reduced by StructureArmor", "health": 735},
            {"tick": 900, "object": 5, "see": "Stop interrupts fire and holds the shot count", "state": "AI_IDLE", "shots": 39},
            {"tick": 1100, "object": 4, "see": "A second order resumes turret fire after recentering", "health": 664.3596},
            {"tick": 1850, "object": 4, "see": "The structure is nearly destroyed", "health": 39.35962},
            {"tick": 1900, "object": 5, "see": "The Humvee ends idle after destroying the structure", "state": "AI_IDLE", "shots": 180},
        ],
    }));
}

/// Three trained Missile Defenders kill an enemy Humvee with tracking missiles, then
/// acquire and kill two enemy Rangers on their own.
#[test]
fn missile_defender_squad() {
    play(json!({
        "money": [[1, 2000]],
        "objects": [
            [1, "AmericaBarracks", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 700.0, 45.0]],
            [2, "AmericaVehicleHumvee", [780.0, 500.0, 40.0]],
            [2, "AmericaInfantryRanger", [720.0, 600.0, 40.0]],
            [2, "AmericaInfantryRanger", [730.0, 615.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaInfantryMissileDefender", "production_id": 1}],
            [6, 1, {"type": "queue_unit_create", "unit": "AmericaInfantryMissileDefender", "production_id": 2}],
            [7, 1, {"type": "queue_unit_create", "unit": "AmericaInfantryMissileDefender", "production_id": 3}],
            [8, 1, {"type": "set_rally_point", "object": 1, "position": [560.0, 500.0, 0.0]}],
            [500, 1, {"type": "create_selected_group", "new_group": true, "objects": [6, 7, 8]}],
            [501, 1, {"type": "do_attack_object", "target": 3}],
            [900, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 450, "object": 6, "see": "The first Missile Defender waits at the rally point", "state": "AI_IDLE", "near": [560.0, 500.0], "within": 5},
            {"tick": 560, "object": 7, "see": "In range, the squad opens fire on the Humvee", "state": "AI_ATTACK_OBJECT", "shots": 2},
            {"tick": 600, "object": 3, "see": "Two 20-damage missile hits on the Humvee", "health": 180},
            {"tick": 720, "object": 3, "see": "The Humvee is destroyed", "removed": true},
            {"tick": 1100, "object": 4, "see": "The first Ranger has died under scattered missiles", "dead": true},
            {"tick": 1720, "object": 5, "see": "The second Ranger is dead too", "dead": true},
            {"tick": 1760, "object": 6, "see": "The squad goes idle", "state": "AI_IDLE", "shots": 38},
        ],
    }));
}

/// A powered Patriot battery acquires an enemy Crusader on its own and kills it with
/// clips of four missiles.
#[test]
fn patriot_base_defense() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [1, "AmericaPatriotBattery", [650.0, 450.0, 40.0]],
            [2, "AmericaTankCrusader", [1000.0, 450.0, 40.0]],
            [2, "AmericaTankCrusader", [1050.0, 520.0, 40.0]],
        ],
        "messages": [
            [0, 2, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [1, 2, {"type": "do_attack_move_to", "position": [500.0, 450.0, 0.0]}],
            [600, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [601, 1, {"type": "sell"}],
            [900, 2, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [901, 2, {"type": "do_attack_move_to", "position": [500.0, 450.0, 0.0]}],
        ],
        "expect": [
            {"tick": 140, "object": 2, "see": "The Patriot has acquired the approaching Crusader", "state": "AI_ATTACK_OBJECT", "shots": 0},
            {"tick": 150, "object": 2, "see": "The first missile is away", "shots": 1},
            {"tick": 170, "object": 2, "see": "A clip of four missiles in quick succession", "shots": 4},
            {"tick": 200, "object": 3, "see": "Four 30-damage hits", "health": 360},
            {"tick": 450, "object": 3, "see": "Sixteen missiles destroyed the Crusader", "dead": true},
            {"tick": 600, "object": 2, "see": "The Patriot goes idle, powered", "state": "AI_IDLE", "shots": 16, "power": 5},
            {"tick": 790, "object": 1, "see": "The sold power plant is gone", "removed": true},
            {"tick": 790, "object": 2, "see": "No power left for the Patriot", "power": 0},
            {"tick": 1300, "object": 4, "see": "The second Crusader shells the dark Patriot", "min_shots": 2},
            {"tick": 1300, "object": 2, "see": "The underpowered Patriot does not fire back", "shots": 16},
            {"tick": 2000, "object": 2, "see": "The Patriot is destroyed", "removed": true},
        ],
    }));
}

/// A produced Tomahawk launcher kills an enemy power plant 400 units away without moving,
/// with steep climbing missiles.
#[test]
fn tomahawk_structure_attack() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, "AmericaWarFactory", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [1, "AmericaStrategyCenter", [650.0, 220.0, 40.0]],
            [2, "AmericaPowerPlant", [950.0, 450.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaVehicleTomahawk", "production_id": 1}],
            [8, 1, {"type": "set_rally_point", "object": 1, "position": [650.0, 400.0, 0.0]}],
            [800, 1, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [801, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 801, "object": 5, "see": "The Tomahawk launcher has left the factory and gets the attack order", "near": [537.0, 455.0], "within": 10},
            {"tick": 844, "object": 5, "see": "After turning, pitching up and the pre-attack delay, the first missile launches", "state": "AI_ATTACK_OBJECT", "shots": 1},
            {"tick": 846, "object": 6, "see": "The missile leaves the launcher's rear rack climbing steeply", "near": [546.0, 449.0], "within": 5, "altitude": 20.7},
            {"tick": 890, "object": 6, "see": "It cruises east at its preferred height", "near": [717.0, 449.0], "within": 5, "altitude": 125.4},
            {"tick": 926, "object": 6, "see": "Within diving distance it drops onto the plant", "near": [923.0, 450.0], "within": 5, "altitude": 67.8},
            {"tick": 933, "object": 6, "see": "The detonated missile is removed", "removed": true},
            {"tick": 1000, "object": 4, "see": "The first missile took 150 off the 800-health plant", "health": 650},
            {"tick": 1145, "object": 5, "see": "The second missile launches after the 7-second clip reload", "shots": 2},
            {"tick": 1400, "object": 4, "see": "Three missiles have hit (it regenerates between them)", "health": 370.15918},
            {"tick": 2008, "object": 4, "see": "Five hits leave the plant damaged", "health": 100.15891},
            {"tick": 2010, "object": 4, "see": "The sixth missile destroys the plant", "removed": true},
            {"tick": 2100, "object": 5, "see": "The launcher goes idle after six missiles", "state": "AI_IDLE", "shots": 6},
        ],
    }));
}

/// A Chinese Overlord and a GLA Scorpion (player 1, to the left) attack-move into two
/// Crusaders (player 2) that attack-move toward them.
#[test]
fn overlord_scorpion_battle() {
    play(json!({
        "objects": [
            [1, "ChinaTankOverlord", [500, 560, 40.0]],
            [1, "GLATankScorpion", [500, 620, 40.625]],
            [2, "AmericaTankCrusader", [720, 560, 40.0]],
            [2, "AmericaTankCrusader", [720, 620, 40.0]],
        ],
        "messages": [
            [10, 1, {"type": "create_selected_group", "new_group": true, "objects": [1, 2]}],
            [10, 2, {"type": "create_selected_group", "new_group": true, "objects": [3, 4]}],
            [11, 1, {"type": "do_attack_move_to", "position": [720.0, 590.0, 0.0]}],
            [11, 2, {"type": "do_attack_move_to", "position": [500.0, 590.0, 0.0]}],
        ],
        "expect": [
            {"tick": 150, "object": 1, "see": "The Overlord is still untouched; the first Crusader is hurt", "health": 1100},
            {"tick": 150, "object": 3, "see": "The first Crusader has taken Overlord shells", "health": 320},
            {"tick": 300, "object": 2, "see": "The Scorpion is destroyed", "dead": true},
            {"tick": 300, "object": 3, "see": "The first Crusader is destroyed", "dead": true},
            {"tick": 500, "object": 4, "see": "The second Crusader is destroyed", "dead": true},
            {"tick": 900, "object": 1, "see": "The Overlord idles with 920 health", "state": "AI_IDLE", "health": 920},
        ],
    }));
}

/// A GLA Toxin Tractor drives up to an enemy Ranger and kills him with its toxin stream.
#[test]
fn toxin_tractor() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "GLAVehicleToxinTruck", [1150, 1000, 40.0]],
            [2, 2, "AmericaInfantryRanger", [1150, 1250, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_attack_object", "target": 2}],
        ],
        "expect": [
            {"tick": 100, "object": 1, "see": "The Toxin Tractor drives toward the Ranger", "state": "AI_ATTACK_OBJECT"},
            {"tick": 200, "object": 2, "see": "The toxin stream killed the Ranger", "removed": true},
            {"tick": 200, "object": 1, "see": "Twenty-four stream shots", "shots": 24, "experience": 20},
        ],
    }));
}

/// A Missile Defender walks into range of an enemy supply truck, paints it with his laser
/// for a second and fires laser-guided missiles until it dies.
#[test]
fn laser_guided_missiles() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaInfantryMissileDefender", [1150, 1000, 40.0]],
            [2, 2, "ChinaVehicleSupplyTruck", [1150, 1350, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [300, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityMissileDefenderLaserGuidedMissiles", "target": 2, "source": null}],
        ],
        "expect": [
            {"tick": 400, "object": 1, "see": "The Missile Defender walks into his 200 range", "state": "AI_MOVE_TO", "shots": 0},
            {"tick": 700, "object": 2, "see": "The laser-guided missiles destroyed the truck", "removed": true},
            {"tick": 700, "object": 1, "see": "Ten missiles fired, the kill's experience earned", "shots": 10, "experience": 50},
        ],
    }));
}

/// A Nuke Cannon drives into range of an enemy power plant, stops and unpacks for about
/// three seconds before it fires; ordered away, it packs up first.
#[test]
fn nuke_cannon_deploy() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "ChinaVehicleNukeLauncher", [1150, 700, 40.0]],
            [2, 2, "AmericaPowerPlant", [1000, 1300, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_attack_object", "target": 2}],
            [900, 1, {"type": "do_move_to", "position": [1300.0, 700.0, 40.0]}],
        ],
        "expect": [
            {"tick": 350, "object": 1, "see": "In range, the Nuke Cannon has stopped and is still unpacking", "near": [1087.0, 891.0], "within": 3.0, "shots": 0},
            {"tick": 500, "object": 2, "see": "Deployed, the cannon's first shell hit the plant", "health": 400.0},
            {"tick": 980, "object": 1, "see": "Ordered to move, it packs up before driving", "near": [1085.0, 894.0], "within": 2.0, "state": "AI_MOVE_TO"},
            {"tick": 1200, "object": 1, "see": "Packed, the cannon drives toward the ordered point", "near": [1194.0, 807.0], "within": 10.0},
        ],
    }));
}
