//! Stock ground combat: attack orders, turrets, projectiles, guard, veterancy and victory.
//! Skips without the local game data.
use crate::common::{play, play_fx};
use serde_json::json;

/// Ground attacks keep firing at a point after the victim is gone; a stopped gun
/// leaves AI_ATTACK_POSITION. A neutral victim does not provoke idle acquisition.
#[test]
fn crusader_force_fires_out_of_range_then_stops() {
    play(json!({
        "objects": [
            [1, 1, "AmericaTankCrusader", [1000.0, 650.0, 40.0]],
            [2, 1000, "AmericaInfantryRanger", [1500.0, 650.0, 40.0]],
        ],
        "initial_health": [[2, 5]],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_move_to", "position": [1000.0, 800.0, 40.0]}],
            [2, 1, {"type": "do_force_attack_ground", "position": [1500.0, 650.0, 40.0]}],
            [800, 1, {"type": "do_stop"}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 700, "object": 1, "see": "The tank approached and keeps shelling the fixed point", "state": "AI_ATTACK_POSITION", "min_shots": 3},
            {"tick": 700, "object": 2, "see": "Ground shell splash killed the neutral Ranger", "removed": true},
            {"tick": 850, "object": 1, "see": "Stop interrupted the ground attack", "state": "AI_IDLE"},
        ],
    }));
}

/// The Crusader's move order starts one move sound and the arrival ends it; an attack
/// on a target behind it keeps the TurretMoveLoop going only while the turret steps
/// toward the target (TurretAI m_playRotSound).
#[test]
fn crusader_move_and_turret_sounds() {
    play(json!({
        "objects": [
            [1, 1, "AmericaTankCrusader", [1000.0, 650.0, 40.0]],
            [2, 1000, "GLAVehicleTechnical", [1000.0, 700.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_move_to", "position": [1000.0, 800.0, 40.0]}],
            [300, 1, {"type": "do_attack_object", "target": 2}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 5, "object": 1, "see": "The move order started one move sound", "move_sounds": 1, "turret_sound": false},
            {"tick": 299, "object": 1, "see": "The Crusader arrived", "state": "AI_IDLE", "move_sounds": 1},
            {"tick": 315, "object": 1, "see": "The turret turns toward the Technical behind", "move_sounds": 1, "turret_sound": true},
            {"tick": 500, "object": 1, "see": "The aimed turret fires without its rotation sound", "min_shots": 1, "turret_sound": false},
        ],
    }));
}

/// An instant rifle with no damage radius shoots the location without assigning
/// its bullet to the object standing there. Stop cancels subsequent shots.
#[test]
fn ranger_force_fire_at_a_point_has_no_direct_victim() {
    play(json!({
        "objects": [
            [1, 1, "AmericaInfantryRanger", [1000.0, 650.0, 40.0]],
            [2, 1000, "AmericaInfantryRanger", [1060.0, 650.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_force_attack_ground", "position": [1060.0, 650.0, 40.0]}],
            [150, 1, {"type": "do_stop"}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 120, "object": 1, "see": "The rifle fires at the selected ground location", "state": "AI_ATTACK_POSITION", "min_shots": 3},
            {"tick": 300, "object": 1, "see": "Stop leaves the Ranger idle", "state": "AI_IDLE"},
            {"tick": 300, "object": 2, "see": "A rifle shot at a position has no direct-hit victim", "health": 180},
        ],
    }));
}

/// A Tomahawk begins inside its minimum range, retreats to a firing spot and
/// launches a missile at a ground position rather than homing on an object.
#[test]
fn tomahawk_force_fire_from_inside_minimum_range() {
    play(json!({
        "objects": [
            [1, 1, "AmericaVehicleTomahawk", [1000.0, 650.0, 40.0]],
            [2, 1000, "AmericaVehicleHumvee", [1020.0, 650.0, 40.0]],
        ],
        "initial_health": [[2, 5]],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_force_attack_ground", "position": [1020.0, 650.0, 40.0]}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 1000, "object": 1, "see": "The Tomahawk found room to fire at the point", "state": "AI_ATTACK_POSITION", "min_shots": 1},
            {"tick": 1000, "object": 2, "see": "The missile's ground explosion destroyed the neutral Humvee", "removed": true},
        ],
    }));
}

/// A Crusader destroys a Technical through an attack order. Its death list kicks
/// the original wreck with ApplyRandomForce before the slow death removes it.
#[test]
fn crusader_destroys_technical() {
    play(json!({
        "objects": [
            [1, "AmericaTankCrusader", [1000.0, 650.0, 40.0]],
            [2, "GLAVehicleTechnical", [1100.0, 650.0, 40.0]],
        ],
        "initial_health": [[2, 5]],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_attack_object", "target": 2}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 120, "object": 1, "see": "The Crusader fired at the Technical", "min_shots": 1},
            {"tick": 600, "object": 2, "see": "The Technical's slow death and wreck cleanup completed", "removed": true},
        ],
    }));
}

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
            {"tick": 300, "object": 1, "see": "Ranger 1 stopped by the stop order", "state": "AI_IDLE", "near": [1100.2, 809.9]},
            {"tick": 332, "object": 1, "see": "attack order received out of range; Ranger 1 starts approaching", "state": "AI_ATTACK_OBJECT"},
            {"tick": 1300, "object": 2, "see": "Ranger 2 died and its corpse has disappeared", "removed": true},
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
            {"tick": 1100, "object": 4, "see": "Our Crusader was destroyed and its wreck is gone", "removed": true},
            {"tick": 1100, "object": 3, "see": "The enemy Crusader was destroyed too", "removed": true},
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
            {"tick": 900, "object": 4, "see": "The first Humvee is dead and gone", "removed": true},
            {"tick": 1200, "object": 5, "see": "The second Humvee is dead too", "removed": true},
            {"tick": 1500, "object": 6, "see": "The Crusader reached the destination with two kills", "state": "AI_IDLE", "near": [905.0, 705.0], "within": 15, "experience": 100, "level": 0},
            {"tick": 1500, "object": 3, "see": "The power plant it passed was never attacked", "health": 800},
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
            {"tick": 1000, "object": 4, "see": "It left the point and killed the intruding Humvee", "removed": true},
            {"tick": 1200, "object": 6, "see": "The Crusader is back at its post with 50 experience", "state": "AI_GUARD", "near": [605.0, 525.0], "within": 15, "experience": 50},
            {"tick": 2399, "object": 6, "see": "It still guards the point", "state": "AI_GUARD", "near": [605.0, 525.0], "within": 15},
            {"tick": 2399, "object": 5, "see": "The far Humvee was never engaged", "health": 240},
        ],
    }));
}

/// A produced Crusader destroys the enemy's only building; the victory rules defeat the
/// enemy and kill its Humvee at once.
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
            {"tick": 1450, "object": 4, "see": "Defeat killed the enemy Humvee at once; the Crusader alone could not have", "removed": true},
            {"tick": 1450, "object": 3, "see": "The last enemy structure is removed", "removed": true},
            {"tick": 1450, "object": 5, "see": "The winner is not defeated", "defeated": false},
        ],
    }));
}

/// Losing the last victory-counting structure returns tech buildings to neutral
/// without killing them, as Team::killTeam does during Player::killPlayer.
#[test]
fn defeated_player_returns_tech_buildings_to_neutral() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "victory": true,
        "objects": [
            [1, 1, "AmericaPowerPlant", [1000, 1000, 40]],
            [2, 2, "AmericaPowerPlant", [1000, 1300, 40]],
            [3, 2, "TechOilDerrick", [1300, 1000, 40]],
        ],
        "messages": [
            [400, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [401, 2, {"type": "sell"}],
        ],
        "expect": [
            {"tick": 399, "object": 3, "see": "The owned derrick pays before defeat", "player": 2, "money": 200},
            {"tick": 600, "object": 2, "see": "The last enemy structure was sold", "removed": true},
            {"tick": 600, "object": 3, "see": "Defeat returns the intact derrick to neutral", "player": 1000, "dead": false},
            {"tick": 600, "object": 1, "see": "Player 1 wins", "winner": 1},
        ],
    }));
}

/// Player::killPlayer marks the player dead before it kills the teams, so the GLA
/// Stinger Site it kills leaves no rebuild hole (RebuildHoleExposeDie requires
/// isPlayerActive). A hole would count for victory and bring the player back.
#[test]
fn defeated_gla_structures_leave_no_rebuild_holes() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "victory": true,
        "objects": [
            [1, 1, "AmericaPowerPlant", [1000, 1000, 40]],
            [2, 2, "AmericaPowerPlant", [1000, 1300, 40]],
            [3, 2, "GLAStingerSite", [1300, 1300, 40]],
        ],
        "messages": [
            [400, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [401, 2, {"type": "sell"}],
        ],
        "expect": [
            {"tick": 399, "object": 3, "see": "The Stinger Site stands", "unit": "GLAStingerSite", "player": 2},
            {"tick": 900, "object": 3, "see": "Defeat killed it", "removed": true},
            {"tick": 900, "object": 7, "see": "It left no hole (the next free ID after its Stinger soldiers)", "removed": true},
            {"tick": 900, "object": 1, "see": "Player 1 wins", "winner": 1},
        ],
    }));
}

/// Player::killPlayer empties the defeated player's containers first
/// (Team::evacuateTeam): the Humvee's rider and the bunker's occupant die outside, and
/// the emptied civilian bunker returns to neutral and survives. The defeated player
/// then sees the whole map (revealMapForPlayerPermanently).
#[test]
fn defeat_empties_containers_and_reveals_the_map() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "victory": true,
        "objects": [
            [1, 1, "AmericaPowerPlant", [400, 400, 40]],
            [2, 2, "AmericaPowerPlant", [1400, 1400, 40]],
            [3, 1000, "CivilianBunker01", [1600, 1400, 40]],
            [4, 2, "AmericaInfantryRanger", [1500, 1450, 40]],
            [5, 2, "AmericaVehicleHumvee", [1350, 1480, 40]],
            [6, 2, "AmericaInfantryRanger", [1420, 1490, 40]],
        ],
        "messages": [
            [1, 2, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [2, 2, {"type": "enter", "target": 3}],
            [3, 2, {"type": "create_selected_group", "new_group": true, "objects": [6]}],
            [4, 2, {"type": "enter", "target": 5}],
            [400, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [401, 2, {"type": "sell"}],
        ],
        "expect": [
            {"tick": 399, "object": 4, "see": "The Ranger garrisons the bunker", "inside": 3},
            {"tick": 399, "object": 3, "see": "The garrisoned bunker is player 2's", "player": 2},
            {"tick": 399, "object": 6, "see": "The other Ranger rides the Humvee", "inside": 5},
            {"tick": 399, "object": 1, "see": "The far enemy plant is unseen", "unseen_by": 2},
            {"tick": 600, "object": 2, "see": "The last structure was sold", "removed": true},
            {"tick": 600, "object": 3, "see": "The emptied bunker survives as neutral", "player": 1000, "dead": false},
            {"tick": 600, "object": 4, "see": "Its occupant left and died", "inside": 0, "dead": true},
            {"tick": 600, "object": 6, "see": "The Humvee's rider left and died", "inside": 0, "dead": true},
            {"tick": 600, "object": 5, "see": "The Humvee died", "removed": true},
            {"tick": 600, "object": 1, "see": "The defeated player sees the whole map", "clear_to": 2},
            {"tick": 600, "object": 1, "see": "Player 1 wins", "winner": 1},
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
            {"tick": 650, "object": 3, "see": "The Ranger is killed by the Humvee gun", "dead": true},
            {"tick": 900, "object": 5, "see": "Stop interrupts fire", "state": "AI_IDLE"},
            {"tick": 2000, "object": 4, "see": "A second order resumes fire and the gun destroys the plant", "removed": true},
            {"tick": 2000, "object": 5, "see": "The Humvee ends idle", "state": "AI_IDLE"},
        ],
    }));
}

/// Source-derived WeaponStore::setDelayedDamage: the Humvee's gun (no projectile,
/// WeaponSpeed 600, 20 a frame) hits the Ranger 140 away eight frames after each shot,
/// counting the ceiling of the fractional delay.
#[test]
fn humvee_bullets_take_time_to_land() {
    play(json!({
        "objects": [
            [1, 1, "AmericaVehicleHumvee", [500.0, 500.0, 0.0]],
            [2, 2, "AmericaInfantryRanger", [640.0, 500.0, 0.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_attack_object", "target": 2}],
        ],
        "expect": [
            {"tick": 10, "object": 1, "see": "The Humvee has fired twice", "shots": 2},
            {"tick": 10, "object": 2, "see": "No bullet has reached the Ranger yet", "health": 180.0},
            {"tick": 11, "object": 2, "see": "The first bullet lands eight frames after the shot", "health": 170.0},
        ],
    }));
}

/// Source-derived MissileAIUpdate::detonate with MissileCallsOnDie: the Superweapon
/// General's EMP Patriot missile dies DETONATED when it detonates, so its
/// InstantDeathBehavior plays WeaponFX_EMPRocketDetonation over each hit. Its
/// FireWeaponWhenDeadBehavior (ScudStormDamageWeapon, no StartsActive, no TriggeredBy)
/// never activates (UpgradeMux::wouldUpgrade needs a trigger), so the Crusader only
/// takes the missiles' own damage.
#[test]
fn emp_patriot_missiles_die_when_they_detonate() {
    if crate::common::vfs().is_none() {
        return;
    }
    let fx = play_fx(json!({
        "objects": [
            [1, 1, "SupW_AmericaPatriotBattery", [500.0, 500.0, 0.0]],
            [2, 1, "AmericaPowerPlant", [300.0, 700.0, 0.0]],
            [3, 2, "AmericaTankCrusader", [700.0, 500.0, 0.0]],
        ],
        "expect": [
            {"tick": 300, "object": 3, "see": "The missiles wore the Crusader down", "max_health": 400.0},
        ],
    }));
    let deaths = fx
        .iter()
        .filter(|f| f.2 == "WeaponFX_EMPRocketDetonation")
        .count();
    assert!(deaths >= 4, "{deaths}");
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
            {"tick": 450, "object": 6, "see": "The first Missile Defender waits at the rally point", "state": "AI_IDLE"},
            {"tick": 800, "object": 3, "see": "The tracking missiles destroyed the Humvee", "removed": true},
            {"tick": 2100, "object": 4, "see": "The first Ranger died under scattered missiles", "removed": true},
            {"tick": 2400, "object": 5, "see": "The second Ranger died too", "removed": true},
            {"tick": 2400, "object": 6, "see": "The squad goes idle", "state": "AI_IDLE"},
        ],
    }));
}

/// Source-derived ActiveBody::onSubdualChange and MissileAIUpdate::projectileNowJammed:
/// the ECM tank's FireWeaponUpdate pulses ECMTankMissileJammer (SUBDUAL_MISSILE, radius
/// 150). Each Missile Defender missile that enters it is subdued at once and jammed: it
/// scatters to a random spot within 75 of its target and stops tracking. Missiles that
/// cross the radius between two pulses still hit. ExclusiveWeaponDelay holds the
/// pulses for the game's first second (getLastShotFiredFrame is 0 before any shot).
#[test]
fn ecm_tank_jams_incoming_missiles() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, "AmericaInfantryMissileDefender", [500.0, 500.0, 40.0]],
            [1, "AmericaInfantryMissileDefender", [500.0, 520.0, 40.0]],
            [2, "ChinaTankECM", [700.0, 510.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1, 2]}],
            [2, 1, {"type": "do_attack_object", "target": 3}],
        ],
        "expect": [
            {"tick": 42, "object": 4, "see": "The first missile is jammed", "unit": "MissileDefenderMissile", "flags": ["JAMMED"]},
            {"tick": 100, "object": 3, "see": "The first volleys all scatter", "health": 300.0},
            {"tick": 400, "object": 3, "see": "Missiles slipping between pulses still hurt it", "damaged": true},
        ],
    }));
}

/// A Patriot cannot acquire or obey attack orders until its paused construction completes.
#[test]
fn patriot_waits_for_construction() {
    play(json!({
        "allowed_boundaries": [],
        "money": [[1, 10000]],
        "objects": [
            [1, "AmericaVehicleDozer", [450, 450, 40]],
            [1, "AmericaPowerPlant", [450, 750, 41.25]],
            [2, "AmericaPowerPlant", [880, 450, 40]],
        ],
        "messages": [
            [0, 1, {"type":"create_selected_group", "new_group":true, "objects":[1]}],
            [1, 1, {"type":"dozer_construct", "unit":"AmericaPatriotBattery", "position":[650,450,0], "angle":0}],
            [200, 1, {"type":"do_stop"}],
            [400, 1, {"type":"create_selected_group", "new_group":true, "objects":[4]}],
            [401, 1, {"type":"do_attack_object", "target":3}],
            [600, 1, {"type":"create_selected_group", "new_group":true, "objects":[1]}],
            [601, 1, {"type":"resume_construction", "target":4}],
            [1700, 1, {"type":"create_selected_group", "new_group":true, "objects":[4]}],
            [1701, 1, {"type":"do_attack_object", "target":3}],
        ],
        "expect": [
            {"tick":199, "object":4, "see":"Building Patriot cannot acquire or fire", "shots":0},
            {"tick":600, "object":4, "see":"Stopped site cannot fire even when ordered", "shots":0},
            {"tick":1600, "object":4, "see":"Dozer finishes the stopped battery", "construction":-1},
            {"tick":1900, "object":4, "see":"Completed Patriot accepts an attack order", "min_shots":1},
            {"tick":2600, "object":3, "see":"Completed battery destroys its target", "removed":true},
        ]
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
            {"tick": 140, "object": 2, "see": "The Patriot has acquired the approaching Crusader", "state": "AI_ATTACK_OBJECT", "see": "x", "shots": 0},
            {"tick": 600, "object": 3, "see": "Sixteen missiles destroyed the Crusader", "removed": true},
            {"tick": 600, "object": 2, "see": "The Patriot goes idle, powered", "state": "AI_IDLE", "shots": 16, "power": 5},
            {"tick": 790, "object": 1, "see": "The sold power plant is gone", "removed": true},
            {"tick": 790, "object": 2, "see": "No power left for the Patriot", "power": 0},
            {"tick": 1300, "object": 2, "see": "The underpowered Patriot does not fire back", "shots": 16},
            {"tick": 2003, "object": 2, "see": "The second Crusader destroyed the dark Patriot", "removed": true},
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
            {"tick": 2200, "object": 4, "see": "Six missiles destroyed the plant", "removed": true},
            {"tick": 2200, "object": 5, "see": "The launcher goes idle after six missiles", "state": "AI_IDLE", "shots": 6},
        ],
    }));
}

/// Source-derived (PointDefenseLaserUpdate::fireWhenReady): a Paladin beside the
/// targeted power plant lasers each passing Tomahawk missile, but only once a second
/// (PaladinPointDefenseLaser's DelayBetweenShots 1000). One hit of 100 LASER does 80 to
/// the missile (BallisticMissileArmor 80%), leaving it 20 of its 100 InitialHealth, and
/// it lands before the next shot: the plant still falls to six missiles, as in
/// `tomahawk_structure_attack`.
#[test]
fn paladin_laser_hits_each_tomahawk_missile_once() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, "AmericaWarFactory", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [1, "AmericaStrategyCenter", [650.0, 220.0, 40.0]],
            [2, "AmericaPowerPlant", [950.0, 450.0, 40.0]],
            [2, "AmericaTankPaladin", [900.0, 450.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaVehicleTomahawk", "production_id": 1}],
            [8, 1, {"type": "set_rally_point", "object": 1, "position": [650.0, 400.0, 0.0]}],
            [800, 1, {"type": "create_selected_group", "new_group": true, "objects": [6]}],
            [801, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 912, "object": 7, "see": "The first missile nears the Paladin unhurt", "unit": "TomahawkMissile", "health": 100},
            {"tick": 914, "object": 7, "see": "One laser shot leaves it 20", "health": 20},
            {"tick": 950, "object": 4, "see": "It still hits the plant", "health": 650},
            {"tick": 2200, "object": 4, "see": "Six missiles destroy the plant", "removed": true},
            {"tick": 2200, "object": 6, "see": "and the launcher stops", "state": "AI_IDLE", "shots": 6},
        ],
    }));
}

/// A Tomahawk launcher made veteran by two power plant kills is destroyed by a Crusader
/// beside it: its pilot ejects as a veteran and, for its InvulnerableTime of two seconds,
/// is an undetected defector the idle Crusader does not acquire.
/// OCL setInitialHealth leaves the veteran pilot at its base 100 health.
#[test]
fn veteran_tomahawk_ejects_a_pilot() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, "AmericaWarFactory", [450.0, 500.0, 43.75]],
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [1, "AmericaStrategyCenter", [650.0, 220.0, 40.0]],
            [2, "AmericaPowerPlant", [950.0, 450.0, 40.0]],
            [2, "AmericaPowerPlant", [950.0, 650.0, 40.0]],
            [2, "AmericaTankCrusader", [1400.0, 900.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [5, 1, {"type": "queue_unit_create", "unit": "AmericaVehicleTomahawk", "production_id": 1}],
            [8, 1, {"type": "set_rally_point", "object": 1, "position": [650.0, 400.0, 0.0]}],
            [800, 1, {"type": "create_selected_group", "new_group": true, "objects": [7]}],
            [801, 1, {"type": "do_attack_object", "target": 4}],
            [2300, 1, {"type": "do_attack_object", "target": 5}],
            [3000, 2, {"type": "create_selected_group", "new_group": true, "objects": [6]}],
            [3001, 2, {"type": "do_move_to", "position": [680.0, 490.0, 0.0]}],
        ],
        "expect": [
            {"tick": 3600, "object": 7, "see": "Two plants made the launcher a veteran", "level": 1},
            {"tick": 3990, "object": 7, "see": "The Crusader destroyed the launcher", "removed": true},
            // A packed DeployStyleAIUpdate turret no longer runs its machine;
            // the launcher now dies early enough to check protection at 3890.
            {"tick": 3890, "object": 106, "see": "A veteran pilot ejected", "unit": "AmericaInfantryPilot", "level": 1, "health": 100},
            {"tick": 3890, "object": 6, "see": "The idle Crusader ignores the invulnerable pilot", "state": "AI_IDLE", "shots": 4},
            {"tick": 3990, "object": 6, "see": "After protection expires it shoots him", "state": "AI_ATTACK_OBJECT", "min_shots": 5},
            {"tick": 3990, "object": 106, "see": "The shells hit the pilot", "damaged": true}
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
            {"tick": 900, "object": 2, "see": "The Scorpion was destroyed", "removed": true},
            {"tick": 900, "object": 3, "see": "The first Crusader was destroyed", "removed": true},
            {"tick": 900, "object": 4, "see": "The second Crusader was destroyed", "removed": true},
            {"tick": 900, "object": 1, "see": "The Overlord survives and idles", "state": "AI_IDLE"},
        ],
    }));
}

/// A GLA Toxin Tractor drives up to an enemy Ranger and poisons him to death: the
/// sourceless poison dose that kills him earns the tractor no experience.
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
            {"tick": 300, "object": 2, "see": "The poison killed the Ranger", "removed": true},
            {"tick": 300, "object": 1, "see": "Poison kills earn no experience", "experience": 0},
        ],
    }));
}

/// A Toxin Tractor drives off after eight shots: the poison keeps taking the last
/// dose (10) from the Ranger every PoisonDamageInterval (3 frames) until he dies.
#[test]
fn poison_keeps_hurting_after_the_attack() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "GLAVehicleToxinTruck", [1150, 1000, 40.0]],
            [2, 2, "AmericaInfantryRanger", [1150, 1250, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_attack_object", "target": 2}],
            [155, 1, {"type": "do_move_to", "position": [1150.0, 700.0, 0.0]}],
        ],
        "expect": [
            {"tick": 157, "object": 1, "see": "The tractor drives off after eight shots", "state": "AI_MOVE_TO", "shots": 8},
            {"tick": 172, "object": 2, "see": "The poison takes 10 every 3 frames", "health": 40},
            {"tick": 175, "object": 2, "see": "The poison takes 10 every 3 frames", "health": 30},
            {"tick": 184, "object": 1, "see": "The tractor fired no more", "shots": 8},
            {"tick": 187, "object": 2, "see": "The poison killed the Ranger", "removed": true},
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
            {"tick": 800, "object": 2, "see": "The laser-guided missiles destroyed the truck", "removed": true},
            {"tick": 800, "object": 1, "see": "The kill's experience is earned", "experience": 50},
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
            {"tick": 500, "object": 2, "see": "Deployed, the cannon's first shell hit the plant", "health": 400.0},
            {"tick": 1200, "object": 1, "see": "Ordered away, it packed up and drives off", "state": "AI_MOVE_TO"},
        ],
    }));
}

/// A Sentry Drone told to guard its spot unpacks there (DeployStyleAIUpdate deploys in
/// guard idle). A second, upgraded drone ordered to fire at the ground unpacks for a second
/// before its turret turns and fires; ordered away, it keeps DEPLOYED while the turret
/// recenters at half its turn rate (ALIGNING_TURRETS, TurretsMustCenterBeforePacking),
/// then packs for a second and drives off.
#[test]
fn sentry_drone_deploys_to_guard_and_fire_at_the_ground() {
    play(json!({
        "money": [[1, 3000], [2, 0]],
        "objects": [
            [1, 1, "AmericaWarFactory", [1000.0, 1000.0, 40.0]],
            [2, 1, "AmericaVehicleSentryDrone", [1300.0, 1000.0, 40.0]],
            [3, 1, "AmericaVehicleSentryDrone", [1300.0, 700.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaSentryDroneGun"}],
            [3, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [4, 1, {"type": "do_guard_position", "position": [1300.0, 700.0, 40.0], "mode": 0}],
            [999, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [1000, 1, {"type": "do_force_attack_ground", "position": [1300.0, 1100.0, 40.0]}],
            [1150, 1, {"type": "do_move_to", "position": [1150.0, 1000.0, 40.0]}],
        ],
        "expect": [
            {"tick": 6, "object": 3, "see": "The guarding drone has not started yet", "state": "AI_GUARD", "flags": []},
            {"tick": 7, "object": 3, "see": "Guarding, it unpacks", "state": "AI_GUARD", "flags": ["UNPACKING"]},
            {"tick": 36, "object": 3, "see": "Unpacking takes a second", "flags": ["UNPACKING"]},
            {"tick": 37, "object": 3, "see": "It is deployed on guard", "state": "AI_GUARD", "flags": ["DEPLOYED"]},
            {"tick": 1001, "object": 2, "see": "The ground attack unpacks the upgraded drone", "state": "AI_ATTACK_POSITION", "flags": ["ATTACKING", "UNPACKING"]},
            {"tick": 1031, "object": 2, "see": "Deployed, its turret turning toward the spot (TURRET_ROTATE)", "flags": ["ATTACKING", "TURRET_ROTATE", "DEPLOYED"], "shots": 0},
            {"tick": 1045, "object": 2, "see": "Its turret still turns toward the spot", "shots": 0},
            {"tick": 1046, "object": 2, "see": "It fires at the ground", "shots": 1},
            {"tick": 1151, "object": 2, "see": "Ordered away, it stays deployed while the turret recenters", "state": "AI_MOVE_TO", "flags": ["TURRET_ROTATE", "DEPLOYED"], "shots": 18},
            {"tick": 1181, "object": 2, "see": "The turret has snapped back (no TURRET_ROTATE) but not yet left its recenter state", "flags": ["DEPLOYED"]},
            {"tick": 1182, "object": 2, "see": "Centered, it packs", "flags": ["PACKING"], "near": [1300.0, 1000.0], "within": 1.0},
            {"tick": 1211, "object": 2, "see": "Packing takes a second", "flags": ["PACKING"], "near": [1300.0, 1000.0], "within": 1.0},
            {"tick": 1212, "object": 2, "see": "Packed", "flags": []},
            {"tick": 1295, "object": 2, "see": "It drives off", "state": "AI_MOVE_TO", "near": [1203.0, 1007.0]},
        ],
    }));
}

/// A Ranger keeps its rifle after the flash-bang upgrade: LockWeaponCreate locked the
/// primary weapon permanently and the upgraded set shares the lock, so it answers the
/// approaching Rebel with rifle bursts only (unlocked, it adds a grenade).
#[test]
fn ranger_flash_bang_stays_locked() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "objects": [
            [1, 1, "AmericaBarracks", [1000.0, 1300.0, 40.0]],
            [2, 1, "AmericaInfantryRanger", [1000.0, 1000.0, 40.0]],
            [3, 2, "GLAInfantryRebel", [1400.0, 1000.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaRangerFlashBangGrenade"}],
            [1000, 2, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [1001, 2, {"type": "do_move_to", "position": [1100.0, 1000.0, 0.0]}],
        ],
        "expect": [
            {"tick": 1500, "object": 2, "see": "The upgraded Ranger fought back with its rifle only", "state": "AI_ATTACK_OBJECT", "shots": 6, "money": 4200},
            {"tick": 1500, "object": 3, "see": "Rifle bursts hurt the Rebel", "damaged": true},
        ],
    }));
}

/// A computer player's idle pilot walks to its nearby Crusader and climbs in: the pilot
/// is gone and the Crusader takes his veteran level. A human player's pilot stays put.
#[test]
fn ai_pilot_enters_a_vehicle() {
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [{"player": 1, "template": "FactionAmerica", "start": 1}, {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}]},
        "objects": [
            [900, 2, "AmericaInfantryPilot", [1300.0, 2000.0, 0.0]],
            [901, 2, "AmericaTankCrusader", [1450.0, 2000.0, 0.0]],
            [902, 1, "AmericaInfantryPilot", [1100.0, 700.0, 0.0]],
            [903, 1, "AmericaTankCrusader", [1200.0, 700.0, 0.0]],
        ],
        "expect": [
            {"tick": 2, "object": 900, "see": "The AI's pilot starts a veteran and heads for the Crusader", "state": "AI_ENTER", "level": 1},
            {"tick": 134, "object": 900, "see": "He is almost there", "state": "AI_ENTER", "near": [1429, 2004]},
            {"tick": 137, "object": 900, "see": "He climbed in", "removed": true},
            {"tick": 137, "object": 901, "see": "The Crusader is a veteran", "level": 1, "experience": 200, "health": 576.0},
            {"tick": 300, "object": 902, "see": "The human player's pilot stays idle", "state": "AI_IDLE", "near": [1100, 700]},
            {"tick": 300, "object": 903, "see": "His Crusader stays a recruit", "level": 0},
        ],
    }));
}

/// A human player's pilot ordered into a parked Comanche stays out, because
/// `VeterancyCrateCollide::isValidToExecute` refuses aircraft (airborne locomotors);
/// ordered into his own Crusader he climbs in and it takes his veteran level.
#[test]
fn ordered_pilot_enters_a_tank_but_not_an_aircraft() {
    play(json!({
        "objects": [
            [1, 1, "AmericaInfantryPilot", [1000.0, 1000.0, 0.0]],
            [2, 1, "AmericaVehicleComanche", [900.0, 1000.0, 0.0]],
            [3, 1, "AmericaTankCrusader", [1100.0, 1000.0, 0.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "enter", "target": 2}],
            [200, 1, {"type": "enter", "target": 3}],
        ],
        "expect": [
            {"tick": 200, "object": 1, "see": "The pilot did not board the Comanche", "unit": "AmericaInfantryPilot"},
            {"tick": 200, "object": 2, "see": "The Comanche stays a recruit", "level": 0},
            {"tick": 400, "object": 1, "see": "He climbed into the Crusader", "removed": true},
            {"tick": 400, "object": 3, "see": "The Crusader is a veteran", "level": 1},
        ],
        "allowed_boundaries": [],
    }));
}

/// A pilot ordered into his own Humvee touches it first, so his `VeterancyCrateCollide`
/// runs before the Humvee's `TransportContain` would take him aboard: the Humvee takes
/// his level and he is gone (`processContactList` skips the second `onCollide` of a
/// destroyed object), not riding in it.
#[test]
fn pilot_promotes_a_humvee_instead_of_riding_it() {
    play(json!({
        "objects": [
            [1, 1, "AmericaInfantryPilot", [1000.0, 1000.0, 0.0]],
            [2, 1, "AmericaVehicleHumvee", [1100.0, 1000.0, 0.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "enter", "target": 2}],
        ],
        "expect": [
            {"tick": 300, "object": 1, "see": "The pilot is gone", "removed": true},
            {"tick": 300, "object": 2, "see": "The Humvee is a veteran", "level": 1},
        ],
    }));
}

/// A Crusader wins a duel with another Crusader and destroys two power plants: the
/// second plant makes it ELITE, whose `Upgrade_Veterancy_ELITE` starts the default
/// self-repair (10 health a second).
#[test]
fn elite_units_repair_themselves() {
    play(json!({
        "objects": [
            [1, 1, "AmericaTankCrusader", [700.0, 550.0, 40.0]],
            [2, 2, "AmericaTankCrusader", [850.0, 550.0, 40.0]],
            [3, 2, "AmericaPowerPlant", [950.0, 450.0, 40.0]],
            [4, 2, "AmericaPowerPlant", [950.0, 650.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_attack_object", "target": 2}],
            [900, 1, {"type": "do_attack_object", "target": 3}],
            [2400, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 900, "object": 1, "see": "The duel left it badly damaged", "level": 0, "experience": 100, "damaged": true},
            {"tick": 2950, "object": 1, "see": "A veteran after the first plant, still damaged", "level": 1, "damaged": true},
            {"tick": 3250, "object": 1, "see": "The second plant made it elite, and it repairs", "level": 2, "experience": 300, "damaged": true},
            {"tick": 3400, "object": 1, "see": "Score: a unit and two buildings destroyed", "score": 300},
        ],
    }));
}

/// A Crusader drives through a palm tree: on contact the tree starts to topple (its stump
/// appears), falls and bounces for a second, dies TOPPLED and sinks away 20 seconds later.
#[test]
fn a_tank_topples_a_tree() {
    play(json!({
        "objects": [[1, 2, "TreePalm1", [700.0, 550.0, 40.0]], [2, 1, "AmericaTankCrusader", [600.0, 550.0, 40.0]]],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 1, {"type": "do_move_to", "position": [800.0, 550.0, 0.0]}],
        ],
        "expect": [
            {"tick": 79, "object": 3, "see": "The tree stands", "removed": true},
            {"tick": 80, "object": 3, "see": "The touching tank topples it, leaving a stump", "unit": "TreeSpruceStump", "near": [700, 550], "within": 1},
            {"tick": 109, "object": 1, "see": "The tree is still falling", "health": 50.0, "dead": false},
            {"tick": 110, "object": 1, "see": "It lies down and dies", "dead": true},
            {"tick": 707, "object": 1, "see": "The fallen tree still lies there", "dead": true},
            {"tick": 717, "object": 1, "see": "It is gone after 20 seconds", "removed": true},
        ],
    }));
}

/// An Avenger (id 2) paints a power plant (id 1) with FAERIE_FIRE while a Crusader (id 3)
/// shells it: the Crusader fires every 40 frames instead of 60 (TARGET_FAERIE_FIRE
/// RATE_OF_FIRE 150%), unlike a Crusader (id 5) shelling an unpainted plant (id 4).
#[test]
fn avenger_paints_a_target() {
    play(json!({
        "objects": [
            [1, 2, "AmericaPowerPlant", [720.0, 550.0, 40.0]],
            [2, 1, "AmericaTankAvenger", [560.0, 550.0, 40.0]],
            [3, 1, "AmericaTankCrusader", [600.0, 520.0, 40.0]],
            [4, 2, "AmericaPowerPlant", [720.0, 850.0, 40.0]],
            [5, 1, "AmericaTankCrusader", [600.0, 820.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2, 3]}],
            [2, 1, {"type": "do_attack_object", "target": 1}],
            [3, 1, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [4, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 100, "object": 2, "see": "The designator laser fires every 6 frames", "shots": 24},
            {"tick": 400, "object": 3, "see": "The Crusader at the painted plant fires faster", "shots": 10},
            {"tick": 400, "object": 5, "see": "The other Crusader keeps its normal rate", "shots": 7},
            {"tick": 400, "object": 1, "see": "The painting itself does no damage", "health": 200.0},
            {"tick": 400, "object": 4, "see": "Each shell does the same damage", "health": 380.0},
        ],
    }));
}

/// A Rocket Buggy (id 2) kills a Ranger (id 1) with EXPLODED rockets, launched from
/// its alternating barrels: the Ranger's fling death lifts it 1 above the ground and
/// throws it, its timers paused until it lands, so it is removed 240 frames after
/// death plus its flight.
#[test]
fn rocket_killed_ranger_is_flung() {
    play(json!({
        "objects": [[1, 1, "AmericaInfantryRanger", [600.0, 550.0, 40.0]], [2, 2, "GLAVehicleRocketBuggy", [760.0, 550.0, 40.0]]],
        "messages": [
            [1, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 2, {"type": "do_attack_object", "target": 1}],
        ],
        "expect": [
            {"tick": 1353, "object": 1, "see": "The Ranger is still alive", "dead": false, "altitude": 0.0},
            {"tick": 1354, "object": 1, "see": "It dies and is lifted off the ground", "dead": true, "min_altitude": 0.5},
            {"tick": 1375, "object": 1, "see": "It flies through the air", "near": [592, 536]},
            {"tick": 1375, "object": 1, "see": "It flails in the air", "flags": ["EXPLODED_FLAILING"]},
            {"tick": 1376, "object": 1, "see": "high in the air", "min_altitude": 5},
            {"tick": 1405, "object": 1, "see": "It is about to land", "max_altitude": 5},
            {"tick": 1406, "object": 1, "see": "It lands", "near": [588, 530], "altitude": 0.0},
            {"tick": 1407, "object": 1, "see": "It bounces", "flags": ["EXPLODED_BOUNCING"]},
            {"tick": 1100, "object": 2, "see": "The buggy is attacking", "flags": ["ATTACKING"]},
            {"tick": 1645, "object": 1, "see": "Its corpse is still there", "dead": true},
            {"tick": 1646, "object": 1, "see": "It is removed after its paused timers run out", "removed": true},
        ],
    }));
}

/// A Patriot firing at a Crusader beyond a second Patriot's own range asks it for
/// help: each time the helper is ready it locks its SECONDARY assist weapon and fires
/// one four-missile clip, then returns to idle.
#[test]
fn patriot_assists_a_neighbor() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [1, "AmericaPowerPlant", [650.0, 750.0, 41.25]],
            [1, "AmericaPatriotBattery", [650.0, 450.0, 40.0]],
            [1, "AmericaPatriotBattery", [470.0, 450.0, 40.0]],
            [2, "AmericaTankCrusader", [1000.0, 450.0, 40.0]],
        ],
        "messages": [
            [0, 2, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [1, 2, {"type": "do_move_to", "position": [800.0, 450.0, 0.0]}],
        ],
        "expect": [
            {"tick": 300, "object": 3, "see": "The front Patriot is still engaging", "state": "AI_ATTACK_OBJECT", "shots": 8},
            {"tick": 300, "object": 4, "see": "The rear Patriot fired two assisting clips and went idle", "state": "AI_IDLE", "shots": 8},
            {"tick": 900, "object": 5, "see": "The assisted battery destroyed the Crusader", "removed": true},
            {"tick": 900, "object": 3, "see": "Twelve own missiles", "state": "AI_IDLE", "shots": 12},
            {"tick": 900, "object": 4, "see": "Three assisting clips", "state": "AI_IDLE", "shots": 12},
        ],
    }));
}

/// Weapon buttons: after Flash-Bang Grenades a selected Ranger switches to its grenades
/// (MSG_SWITCH_WEAPONS) and back; a Comanche with Rocket Pods fires them at a power
/// plant (MSG_DO_WEAPON_AT_LOCATION locks the TERTIARY slot only for that attack).
#[test]
fn weapon_buttons() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "objects": [
            [1, 1, "AmericaBarracks", [400.0, 500.0, 40.0]],
            [2, 1, "AmericaInfantryRanger", [600.0, 500.0, 40.0]],
            [3, 1, "AmericaAirfield", [400.0, 1000.0, 40.0]],
            [4, 1, "AmericaVehicleComanche", [700.0, 1000.0, 40.0]],
            [5, 2, "AmericaPowerPlant", [1300.0, 1000.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaRangerFlashBangGrenade"}],
            [3, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [4, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_ComancheRocketPods"}],
            [1300, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [1301, 1, {"type": "switch_weapons", "slot": 1}],
            [1310, 1, {"type": "switch_weapons", "slot": 0}],
            [1320, 1, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [1321, 1, {"type": "do_weapon_at_location", "slot": 2, "position": [1300.0, 1000.0, 40.0], "max_shots": 2147483647}],
        ],
        "expect": [
            {"tick": 1305, "object": 2, "see": "The Ranger holds his flash-bangs", "slot": 1},
            {"tick": 1315, "object": 2, "see": "Switched back to the machine gun", "slot": 0},
            {"tick": 1319, "object": 4, "see": "The Comanche has not fired", "shots": 0},
            {"tick": 1325, "object": 4, "see": "Its rocket pods are locked for the attack", "slot": 2},
            {"tick": 1700, "object": 4, "see": "The Comanche fired its rocket pods", "min_shots": 1},
        ],
    }));
}

/// ComancheRocketPodWeapon's ScatterTarget table: each rocket of the 20-rocket clip
/// lands on its own table offset (times ScatterTargetScalar 50) from the aim point, picked
/// at random among those not yet used since the last reload (Weapon::privateFireWeapon,
/// rebuildScatterTargets). A Ranger on the (-0.333, -0.8) offset survives the volley
/// hurt, where a volley centred on the aim point kills it; a Ranger 110 away is untouched.
#[test]
fn comanche_rocket_pods_spread_over_their_scatter_pattern() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "allowed_boundaries": [],
        "objects": [
            [3, 1, "AmericaAirfield", [400.0, 1000.0, 40.0]],
            [4, 1, "AmericaVehicleComanche", [700.0, 1000.0, 40.0]],
            [5, 2, "AmericaInfantryRanger", [1283.35, 960.0, 40.0]],
            [6, 2, "AmericaInfantryRanger", [1300.0, 1110.0, 40.0]],
        ],
        "messages": [
            [3, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [4, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_ComancheRocketPods"}],
            [1320, 1, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [1321, 1, {"type": "do_weapon_at_location", "slot": 2, "position": [1300.0, 1000.0, 40.0], "max_shots": 2147483647}],
        ],
        "expect": [
            {"tick": 1580, "object": 4, "see": "The Comanche emptied its 20 rockets at the spot", "shots": 20},
            {"tick": 1580, "object": 5, "see": "The pattern hurt the Ranger on its offset without killing it", "damaged": true, "dead": false},
            {"tick": 1580, "object": 6, "see": "The far Ranger is untouched", "health": 180},
        ],
    }));
}

/// The Microwave Tank's WeaponSet: against an occupied garrison only the
/// KILL_GARRISONED clearer estimates damage (one rider per shot, no structure
/// damage); against a subduable structure the SUBDUAL_BUILDING disabler wins.
#[test]
fn microwave_tank_clears_garrisons_and_subdues_structures() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "allowed_boundaries": [],
        "objects": [
            [1000, "CivilianBunker01", [700.0, 560.0, 40.0]],
            [2, "AmericaInfantryRanger", [690.0, 540.0, 40.0]],
            [2, "AmericaInfantryRanger", [690.0, 580.0, 40.0]],
            [1, "AmericaTankMicrowave", [500.0, 560.0, 40.0]],
            [2, "AmericaBarracks", [500.0, 300.0, 40.0]],
        ],
        "messages": [
            [1, 2, {"type": "create_selected_group", "new_group": true, "objects": [2, 3]}],
            [2, 2, {"type": "enter", "target": 1}],
            [200, 1, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [201, 1, {"type": "do_attack_object", "target": 1}],
            [500, 1, {"type": "do_attack_object", "target": 5}],
            [900, 1, {"type": "do_stop"}],
        ],
        "expect": [
            {"tick": 150, "object": 1, "see": "The Rangers hold the bunker", "player": 2},
            {"tick": 450, "object": 2, "see": "The microwaves killed the first Ranger inside", "dead": true},
            {"tick": 450, "object": 3, "see": "and the second", "dead": true},
            {"tick": 450, "object": 1, "see": "The emptied bunker reverts to neutral, undamaged", "player": 1000, "health": 2000.0},
            {"tick": 880, "object": 5, "see": "The disabler subdued the Barracks", "subdued": true, "health": 1000.0},
            {"tick": 1300, "object": 5, "see": "Without the stream the subdual damage heals away", "subdued": false},
        ],
    }));
}

/// DumbProjectileBehavior's garrison hit kill: a flash-bang that strikes an occupied
/// garrison kills its infantry (GarrisonHitKillCount 10) instead of exploding, and the
/// emptied building reverts to neutral. AllowAttackGarrisonedBldgs lets the grenade
/// target the garrison at all.
#[test]
fn flash_bang_clears_a_garrison() {
    play(json!({
        "money": [[1, 5000], [2, 0]],
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "AmericaBarracks", [400.0, 900.0, 40.0]],
            [2, 1, "AmericaInfantryRanger", [500.0, 560.0, 40.0]],
            [3, 1000, "CivilianBunker01", [700.0, 560.0, 40.0]],
            [4, 2, "AmericaInfantryRanger", [690.0, 540.0, 40.0]],
            [5, 2, "AmericaInfantryRanger", [690.0, 580.0, 40.0]],
            [6, 2, "AmericaInfantryRanger", [710.0, 580.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaRangerFlashBangGrenade"}],
            [3, 2, {"type": "create_selected_group", "new_group": true, "objects": [4, 5, 6]}],
            [4, 2, {"type": "enter", "target": 3}],
            [1100, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [1101, 1, {"type": "switch_weapons", "slot": 1}],
            [1102, 1, {"type": "do_attack_object", "target": 3}],
        ],
        "expect": [
            {"tick": 1100, "object": 3, "see": "Three enemy Rangers hold the bunker", "player": 2},
            {"tick": 1500, "object": 4, "see": "The grenade killed every Ranger inside", "removed": true},
            {"tick": 1500, "object": 5, "see": "the second", "removed": true},
            {"tick": 1500, "object": 6, "see": "and the third", "removed": true},
            {"tick": 1500, "object": 3, "see": "The emptied bunker is neutral and unharmed", "player": 1000, "health": 2000.0},
            {"tick": 1500, "object": 2, "see": "Each kill was scored for the thrower", "experience": 60},
        ],
    }));
}

/// A Patriot battery fires at an enemy Crusader in range. When the tank drives off,
/// the battery's out-of-range check enters the immobile attack machine's failing chase
/// state, and the battery drops the attack instead of tracking the tank.
#[test]
fn patriot_drops_a_tank_that_leaves_range() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaPowerPlant", [450.0, 750.0, 41.25]],
            [2, 1, "AmericaPatriotBattery", [650.0, 450.0, 40.0]],
            [3, 2, "AmericaTankCrusader", [820.0, 450.0, 40.0]],
        ],
        "messages": [
            [0, 2, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [60, 2, {"type": "do_move_to", "position": [1400.0, 450.0, 40.0]}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 55, "object": 2, "see": "The battery engages the tank in range", "state": "AI_ATTACK_OBJECT", "min_shots": 1},
            {"tick": 400, "object": 2, "see": "Out of range, the battery gives up the attack", "state": "AI_IDLE"},
            {"tick": 400, "object": 3, "see": "The tank escaped", "dead": false},
        ],
    }));
}

/// A Crusader destroys an enemy-held oil derrick. KeepObjectDie leaves the wreck in
/// place, and TechBuildingBehavior hands it back to the neutral player.
#[test]
fn destroyed_oil_derrick_reverts_to_neutral() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "AmericaTankCrusader", [500.0, 560.0, 40.0]],
            [2, 2, "TechOilDerrick", [700.0, 560.0, 40.0]],
        ],
        "initial_health": [[2, 10]],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_attack_object", "target": 2}],
        ],
        "expect": [
            {"tick": 1, "object": 2, "see": "The enemy holds the derrick", "player": 2},
            {"tick": 300, "object": 2, "see": "Destroyed, the wreck stays and is neutral again", "dead": true, "player": 1000},
            {"tick": 300, "object": 1, "see": "The tank stood down", "state": "AI_IDLE"},
        ],
    }));
}

/// Colonel Burton's knife button (FIRE_WEAPON, SECONDARY) sends him to stab an enemy
/// Ranger: the locked contact weapon approaches to melee range, and the stab lands
/// after its PreAttackDelay (833 ms, the stabbing animation; AIAttackFireWeaponState
/// calls preFireCurrentWeapon) and kills it.
#[test]
fn burton_knife_attack() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "AmericaInfantryColonelBurton", [1000.0, 1000.0, 40.0]],
            [2, 2, "AmericaInfantryRanger", [1150.0, 1000.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_weapon_at_object", "slot": 1, "target": 2, "max_shots": 2147483647}],
        ],
        "expect": [
            {"tick": 140, "object": 2, "see": "Burton has walked up but not yet stabbed", "health": 180},
            {"tick": 162, "object": 2, "see": "He is still winding up the stab", "health": 180},
            {"tick": 170, "object": 2, "see": "One knife stab kills the Ranger", "dead": true},
            {"tick": 200, "object": 1, "see": "Burton stands at melee range", "state": "AI_IDLE", "near": [1134, 1000]},
        ],
    }));
}

/// The knife is a LeechRangeWeapon: once Burton starts the stab, the attack has
/// unlimited range (Weapon::preFireWeapon's setLeechRangeActive, outOfWeaponRangeObject's
/// hasLeechRange), so a Ranger walking away during the wind-up is still stabbed.
#[test]
fn burton_knife_stab_lands_on_a_ranger_walking_away() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "AmericaInfantryColonelBurton", [1000.0, 1000.0, 40.0]],
            [2, 2, "AmericaInfantryRanger", [1150.0, 1000.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_weapon_at_object", "slot": 1, "target": 2, "max_shots": 2147483647}],
            [143, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [144, 2, {"type": "do_move_to", "position": [1400.0, 1000.0, 0.0]}],
        ],
        "expect": [
            {"tick": 142, "object": 1, "see": "Burton starts the stab at melee range", "state": "AI_ATTACK_OBJECT", "near": [1134, 1000]},
            {"tick": 166, "object": 2, "see": "The Ranger walks away during the wind-up", "state": "AI_MOVE_TO", "near": [1163, 1001], "health": 180},
            {"tick": 166, "object": 1, "see": "Burton does not follow", "near": [1134, 1000]},
            {"tick": 169, "object": 2, "see": "The stab still kills it", "dead": true},
        ],
    }));
}

/// Ctrl+click on a friendly building (MSG_DO_FORCE_ATTACK_OBJECT): the Crusader
/// force-attacks its own player's Power Plant until it is destroyed, then idles.
#[test]
fn crusader_force_attacks_its_own_power_plant() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "AmericaTankCrusader", [500.0, 500.0, 40.0]],
            [2, 1, "AmericaPowerPlant", [750.0, 500.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_force_attack_object", "target": 2}],
        ],
        "expect": [
            {"tick": 30, "object": 1, "see": "The Crusader force-attacks its own plant", "state": "AI_FORCE_ATTACK_OBJECT"},
            {"tick": 840, "object": 2, "see": "Thirteen shells hit it", "damaged": true},
            {"tick": 870, "object": 2, "see": "The fourteenth destroys it", "removed": true},
            {"tick": 870, "object": 1, "see": "and the Crusader idles", "state": "AI_IDLE", "shots": 14},
        ],
    }));
}

/// GarrisonContain with IsEnclosingContainer = No: the Fire Base's Ranger stays in
/// the world at a station point (positionObjectsAtStationGarrisonPoints).
#[test]
fn pathfinder_snipes_and_garrisoned_fire_base_shells_a_tank() {
    play(json!({
        "allowed_boundaries": [],
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaInfantryPathfinder", [500.0, 500.0, 40.0]],
            [2, 2, "AmericaInfantryRanger", [800.0, 500.0, 40.0]],
            [3, 1, "AmericaFireBase", [500.0, 900.0, 40.0]],
            [4, 2, "AmericaTankCrusader", [700.0, 900.0, 40.0]],
            [5, 1, "AmericaInfantryRanger", [540.0, 900.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [1, 1, {"type": "enter", "target": 3}],
        ],
        "expect": [
            {"tick": 30, "object": 2, "see": "One Pathfinder round kills the Ranger", "dead": true},
            {"tick": 30, "object": 1, "see": "The Pathfinder fired once", "shots": 1},
            {"tick": 30, "object": 3, "see": "The Fire Base acquires the Crusader", "state": "AI_ATTACK_OBJECT"},
            {"tick": 60, "object": 4, "see": "Each howitzer shell deals 75", "health": 405.0},
            {"tick": 90, "object": 5, "see": "The Ranger garrisons the Fire Base", "inside": 3},
            {"tick": 90, "object": 5, "see": "and stands at its first STATION bone, not enclosed", "near": [517.2, 916.5], "within": 0.5},
            {"tick": 390, "object": 4, "see": "Six shells have landed", "damaged": true},
            {"tick": 420, "object": 4, "see": "The seventh shell kills the Crusader", "dead": true},
            {"tick": 420, "object": 3, "see": "Seven shells fired", "shots": 7},
            {"tick": 420, "object": 3, "see": "The Fire Base goes idle", "state": "AI_IDLE"},
        ],
    }));
}

/// OverlordContain on the Avenger: on its first update it creates and contains its
/// PayloadTemplateName, AmericaTankAvengerLaserTurret. The turret is the one rider not
/// enclosed: it stays in the world on the tank's fire point, follows it, and fires
/// (portable structures may) at a Comanche the tank itself cannot hit. The turret's
/// kill experience goes to the Avenger (ExperienceSinkForRider), and DamagePercentToUnits
/// 100% kills the turret with its carrier. AIGroup ignores the held turret in a
/// mixed group rather than treating it as a unit without a ground locomotor.
#[test]
fn avenger_turret_shoots_down_aircraft() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "AmericaTankAvenger", [560.0, 550.0, 40.0]],
            [2, 2, "AmericaVehicleComanche", [800.0, 550.0, 40.0]],
            [4, 1, "AmericaTankAvenger", [560.0, 950.0, 40.0]],
            [5, 2, "AmericaTankCrusader", [700.0, 950.0, 40.0]],
        ],
        "initial_health": [[4, 10]],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [6, 1]}],
            [2, 1, {"type": "do_move_to", "position": [700.0, 700.0, 40.0]}],
        ],
        "expect": [
            {"tick": 2, "object": 6, "see": "The Avenger carries its laser turret on its fire point", "unit": "AmericaTankAvengerLaserTurret", "inside": 1, "near": [558, 555], "within": 1},
            {"tick": 60, "object": 2, "see": "The turret's lasers hit the Comanche", "damaged": true},
            {"tick": 110, "object": 2, "see": "beam after beam", "damaged": true},
            {"tick": 120, "object": 2, "see": "and shoot it down", "dead": true},
            {"tick": 200, "object": 6, "see": "The turret moved with the tank", "inside": 1, "near": [700, 709]},
            {"tick": 200, "object": 1, "see": "The tank holds the turret's kill experience", "experience": 50},
            {"tick": 40, "object": 7, "see": "The other Avenger's turret", "inside": 4},
            {"tick": 60, "object": 4, "see": "dies with its tank", "removed": true},
            {"tick": 60, "object": 7, "see": "dies with its tank", "removed": true},
        ],
    }));
}

/// Two Microwave Tanks subdue an enemy Patriot Battery (SUBDUAL_BUILDING): a subdued
/// object is disabled and not able to attack (Object::isAbleToAttack), so the Patriot
/// stops firing at them; once they drive off, the subdual damage heals and it fires again.
#[test]
fn subdued_patriot_stops_firing() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 2, "AmericaPowerPlant", [1000.0, 750.0, 40.0]],
            [2, 2, "AmericaPatriotBattery", [800.0, 450.0, 40.0]],
            [3, 1, "AmericaTankMicrowave", [500.0, 430.0, 40.0]],
            [4, 1, "AmericaTankMicrowave", [500.0, 470.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [3, 4]}],
            [1, 1, {"type": "do_attack_object", "target": 2}],
            [900, 1, {"type": "do_move_to", "position": [150.0, 450.0, 0.0]}],
        ],
        "expect": [
            {"tick": 300, "object": 2, "see": "The Patriot fired four missiles before it was subdued", "subdued": true, "shots": 4},
            {"tick": 890, "object": 2, "see": "Subdued, it has not fired since", "subdued": true, "shots": 4},
            {"tick": 1800, "object": 2, "see": "Recovered, it fires again", "subdued": false, "min_shots": 5},
        ],
    }));
}

/// A subdued Power Plant is disabled, and Object::onDisabledEdge takes its
/// EnergyProduction away until the subdual damage heals and the edge gives it back.
#[test]
fn subdued_power_plant_stops_producing() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 2, "AmericaPowerPlant", [800.0, 450.0, 40.0]],
            [3, 1, "AmericaTankMicrowave", [500.0, 430.0, 40.0]],
            [4, 1, "AmericaTankMicrowave", [500.0, 470.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [3, 4]}],
            [1, 1, {"type": "do_attack_object", "target": 1}],
            [600, 1, {"type": "do_move_to", "position": [150.0, 450.0, 0.0]}],
        ],
        "expect": [
            {"tick": 1, "object": 1, "see": "The plant produces its 5", "power": 5},
            {"tick": 300, "object": 1, "see": "Subdued, it produces nothing", "subdued": true, "power": 0},
            {"tick": 1500, "object": 1, "see": "Recovered, its power is back", "subdued": false, "power": 5},
        ],
    }));
}

/// Colonel Burton's AutoAcquireEnemiesWhenIdle = Yes lacks Stealthed: once his
/// innate stealth is up, getNextMoodTarget keeps him idle beside an enemy Ranger
/// that cannot see him, and a player stop (AIGroup::groupIdle) is accepted.
#[test]
fn stealthed_burton_holds_idle_fire_and_stops() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaInfantryColonelBurton", [500.0, 500.0, 40.0]],
            [2, 2, "AmericaInfantryRanger", [750.0, 500.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [0, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [90, 2, {"type": "do_move_to", "position": [620.0, 500.0, 0.0]}],
            [130, 1, {"type": "do_stop"}],
        ],
        "expect": [
            {"tick": 600, "object": 2, "see": "The Ranger stands within Burton's vision", "near": [620.0, 500.0], "within": 12.0},
            {"tick": 600, "object": 1, "see": "Burton never fired", "shots": 0, "state": "AI_IDLE"},
        ],
    }));
}

/// `canAutoAcquireWhileStealthed` is also true for an object whose StealthUpdate is
/// GrantedBySpecialPower, as DefaultThingTemplate's inherited one is. A Scorpion
/// stealthed by a GPS Scrambler's GrantStealthBehavior therefore keeps acquiring
/// while idle and opens fire on a Ranger that walks up, unlike Burton above.
#[test]
fn gps_scrambled_scorpion_keeps_acquiring_targets() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "GLATankScorpion", [500.0, 500.0, 40.0]],
            [2, 2, "AmericaInfantryRanger", [800.0, 500.0, 40.0]],
            [3, 1, "GPSScrambler_InvisibleMarker", [500.0, 500.0, 40.0]],
        ],
        "messages": [
            [0, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [90, 2, {"type": "do_move_to", "position": [620.0, 500.0, 0.0]}],
        ],
        "expect": [
            {"tick": 60, "object": 1, "see": "The scrambler stealths the Scorpion", "stealthed": true},
            {"tick": 250, "object": 1, "see": "It waits while the Ranger walks up", "state": "AI_IDLE", "shots": 0, "stealthed": true},
            {"tick": 350, "object": 1, "see": "then acquires it on its own while stealthed", "state": "AI_ATTACK_OBJECT", "shots": 2},
            {"tick": 600, "object": 2, "see": "and the revealed tank draws return fire", "state": "AI_ATTACK_OBJECT"},
        ],
    }));
}

/// Burton's StealthForbiddenConditions = FIRING_PRIMARY: walking up to a Ranger and
/// stabbing it with his secondary knife keeps him stealthed (StealthUpdate's
/// ATTACKING and FIRING tests read OBJECT_STATUS_IS_FIRING_WEAPON and the slot's
/// last shot frame), but his primary machine gun reveals him.
#[test]
fn burton_stays_stealthed_while_knifing() {
    play(json!({
        "objects": [
            [1, 1, "AmericaInfantryColonelBurton", [1000.0, 1000.0, 40.0]],
            [2, 2, "AmericaInfantryRanger", [1150.0, 1000.0, 40.0]],
            [3, 2, "AmericaInfantryRanger", [1150.0, 1300.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [90, 1, {"type": "do_weapon_at_object", "slot": 1, "target": 2, "max_shots": 2147483647}],
            [300, 1, {"type": "do_attack_object", "target": 3}],
        ],
        "expect": [
            {"tick": 89, "object": 1, "see": "Burton is stealthed", "stealthed": true},
            {"tick": 255, "object": 1, "see": "He stabs the first Ranger unseen", "shots": 1, "stealthed": true},
            {"tick": 270, "object": 2, "see": "which dies", "dead": true},
            {"tick": 480, "object": 1, "see": "He walks up to the second still unseen", "stealthed": true},
            {"tick": 484, "object": 1, "see": "but his machine gun gives him away", "shots": 2, "stealthed": false},
        ],
    }));
}

/// StealthDetectorUpdate without a DetectionRange scans the detector's VisionRange: an
/// enemy Spy Drone (ShroudClearingRange 0, VisionRange 250) keeps a stealthed Colonel
/// Burton detected, so a Crusader driving up beside it acquires and shells him, while
/// a Crusader without a detector leaves a second Burton alone. The Crusaders arrive
/// after Burton's StealthDelay (60 frames from creation) has stealthed him.
#[test]
fn spy_drone_reveals_burton_to_a_crusader() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaInfantryColonelBurton", [500.0, 500.0, 40.0]],
            [2, 2, "AmericaTankCrusader", [1000.0, 500.0, 40.0]],
            [3, 2, "AmericaVehicleSpyDrone", [560.0, 520.0, 40.0]],
            [4, 1, "AmericaInfantryColonelBurton", [500.0, 1500.0, 40.0]],
            [5, 2, "AmericaTankCrusader", [1000.0, 1500.0, 40.0]],
        ],
        "messages": [
            [90, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [90, 2, {"type": "do_move_to", "position": [640.0, 500.0, 0.0]}],
            [91, 2, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [91, 2, {"type": "do_move_to", "position": [640.0, 1500.0, 0.0]}],
        ],
        "expect": [
            {"tick": 500, "object": 2, "see": "The Crusader shells the detected Burton", "min_shots": 1},
            {"tick": 500, "object": 5, "see": "The undetected one is never fired at", "near": [640.0, 1500.0], "within": 20.0, "shots": 0, "state": "AI_IDLE"},
        ],
    }));
}

/// Retaliation mode: an enemy Crusader shells one of the human player's idle Crusaders
/// from beyond its neighbour's reach. The human's client turns its logical retaliation
/// mode on at the first second (Player::update's MSG_ENABLE_RETALIATION_MODE). The
/// victim already returns fire; its idle neighbour guard-retaliates (ActiveBody's
/// aiGuardRetaliate), helps kill the attacker, returns to its spot and goes idle.
/// Without the message the neighbour stays idle.
#[test]
fn idle_friends_retaliate_against_an_attacker() {
    play(json!({
        "skirmish": {"money": 10000, "players": [{"player": 1, "template": "FactionAmerica", "start": 1}, {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}]},
        "objects": [
            [900, 1, "AmericaTankCrusader", [900.0, 700.0, 40.0]],
            [901, 1, "AmericaTankCrusader", [1000.0, 700.0, 40.0]],
            [902, 2, "AmericaTankCrusader", [1140.0, 700.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "enable_retaliation_mode", "enabled": true}],
            [1, 2, {"type": "create_selected_group", "new_group": true, "objects": [902]}],
            [2, 2, {"type": "do_attack_object", "target": 901}],
        ],
        "expect": [
            {"tick": 120, "object": 900, "see": "The neighbour out of reach joins the fight", "state": "AI_GUARD_RETALIATE"},
            {"tick": 120, "object": 901, "see": "The victim fights back on its own", "state": "AI_ATTACK_OBJECT"},
            {"tick": 900, "object": 902, "see": "Two against one: the attacker is dead", "removed": true},
            {"tick": 1500, "object": 900, "see": "The neighbour went back to its spot and idles", "state": "AI_IDLE", "near": [900.0, 700.0], "within": 20},
        ],
    }));
}

/// The same attack without MSG_ENABLE_RETALIATION_MODE: the player's logical mode starts
/// off (Player's constructor), so only the victim fights back.
#[test]
fn friends_stay_idle_until_retaliation_mode_is_enabled() {
    play(json!({
        "skirmish": {"money": 10000, "players": [{"player": 1, "template": "FactionAmerica", "start": 1}, {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}]},
        "objects": [
            [900, 1, "AmericaTankCrusader", [900.0, 700.0, 40.0]],
            [901, 1, "AmericaTankCrusader", [1000.0, 700.0, 40.0]],
            [902, 2, "AmericaTankCrusader", [1140.0, 700.0, 40.0]],
        ],
        "messages": [
            [1, 2, {"type": "create_selected_group", "new_group": true, "objects": [902]}],
            [2, 2, {"type": "do_attack_object", "target": 901}],
        ],
        "expect": [
            {"tick": 120, "object": 900, "see": "The neighbour out of reach stays put", "state": "AI_IDLE", "near": [900.0, 700.0], "within": 10},
            {"tick": 120, "object": 901, "see": "The victim fights back on its own", "state": "AI_ATTACK_OBJECT"},
        ],
    }));
}

/// A Crusader ordered to attack a distant Humvee drives toward it while its turret
/// shoots another Humvee it passes (AIAttackApproachTargetState's temporary turret
/// target on the initial approach); the ordered Humvee stays its victim.
#[test]
fn crusader_turret_fires_at_passing_enemies_on_its_approach() {
    play(json!({
        "objects": [
            [1, 1, "AmericaTankCrusader", [700.0, 650.0, 40.0]],
            [2, 2, "AmericaVehicleHumvee", [900.0, 730.0, 40.0]],
            [3, 2, "AmericaVehicleHumvee", [1400.0, 650.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_attack_object", "target": 3}],
        ],
        "expect": [
            {"tick": 500, "object": 2, "see": "The turret killed the passing Humvee on the way", "removed": true},
            {"tick": 1200, "object": 3, "see": "Then it killed its ordered target", "removed": true},
        ],
    }));
}

/// Player orders past the west map edge: setGoalPositionClipped keeps the attack-move
/// goal on the map, and privateGuardPosition moves the guard point to the closest edge
/// point, so the guarding Crusader kills the Humvee that would be far outside a guard
/// circle around the off-map point.
#[test]
fn orders_past_the_map_edge_are_clipped() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "AmericaVehicleHumvee", [200.0, 700.0, 40.0]],
            [2, 1, "AmericaTankCrusader", [200.0, 1100.0, 40.0]],
            [3, 2, "AmericaVehicleHumvee", [150.0, 1300.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_attack_move_to", "position": [-300.0, 700.0, 0.0]}],
            [2, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 1, {"type": "do_guard_position", "position": [-300.0, 1300.0, 0.0], "mode": 0}],
        ],
        "expect": [
            {"tick": 90, "object": 1, "see": "The attack move ended at the map edge", "state": "AI_IDLE", "near": [66.0, 745.0]},
            {"tick": 240, "object": 3, "see": "The edge guard point put the shooting Humvee in range", "removed": true},
            {"tick": 400, "object": 2, "see": "The Crusader guards the edge point (adjusted to a free cell)", "state": "AI_GUARD", "near": [85.0, 1235.0]},
        ],
    }));
}

/// Source-derived (TurretAIData): GLALightTank's Turret block has no TurretTurnRate,
/// so it turns at DEFAULT_TURN_RATE; its single PRIMARY gun now loads and fires.
#[test]
fn turret_without_a_turn_rate_aims_at_the_default_rate() {
    play(json!({
        "objects": [
            [1, 1, "GLALightTank", [1000.0, 650.0, 40.0]],
            [2, 2, "AmericaVehicleDozer", [1000.0, 800.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_attack_object", "target": 2}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 400, "object": 1, "see": "The slow turret came round and fired", "min_shots": 1},
        ],
    }));
}

/// Source-derived (HiveStructureBody::attemptDamage): a Stinger Site passes small-arms
/// fire to the Stinger soldier closest to the shooter, so the site itself stays whole.
#[test]
fn stinger_site_passes_rifle_fire_to_its_soldiers() {
    play(json!({
        "objects": [
            [1, 2, "GLAStingerSite", [1000.0, 650.0, 40.0]],
            [2, 1, "AmericaInfantryRanger", [1000.0, 820.0, 40.0]],
            [3, 1, "AmericaInfantryRanger", [1020.0, 820.0, 40.0]],
            [4, 1, "AmericaInfantryRanger", [980.0, 820.0, 40.0]],
        ],
        "messages": [
            [200, 1, {"type": "create_selected_group", "new_group": true, "objects": [2, 3, 4]}],
            [201, 1, {"type": "do_attack_object", "target": 1}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 400, "object": 2, "see": "The Rangers shoot at the site", "min_shots": 3},
            {"tick": 400, "object": 1, "see": "Its soldiers took the rifle fire", "health": 1000.0},
        ],
    }));
}

/// A powered Speaker Tower (PropagandaTowerBehavior) scans every two seconds: armed
/// allies within 150 feet become ENTHUSIASTIC and heal 2% of their health each
/// second; one walking out loses the bonus at the next scan.
#[test]
fn speaker_tower_inspires_and_heals_nearby_allies() {
    play(json!({
        "objects": [
            [1, 1, "ChinaSpeakerTower", [1000.0, 1000.0, 40.0]],
            [2, 1, "ChinaPowerPlant", [1000.0, 700.0, 40.0]],
            [3, 1, "ChinaInfantryRedguard", [1080.0, 1000.0, 40.0]],
            [4, 1, "ChinaInfantryRedguard", [1400.0, 1000.0, 40.0]],
        ],
        "initial_health": [[3, 50]],
        "messages": [
            [200, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [201, 1, {"type": "do_move_to", "position": [1600.0, 1000.0, 40.0]}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 60, "object": 3, "see": "The tower's first scan waits DelayBetweenUpdates", "bonuses": [], "health": 60.0},
            {"tick": 61, "object": 3, "see": "Inside its reach the Red Guard is enthusiastic", "bonuses": ["ENTHUSIASTIC"], "health": 60.08},
            {"tick": 61, "object": 4, "see": "Out of reach, no bonus", "bonuses": []},
            {"tick": 199, "object": 3, "see": "Healed 2% of 120 a second meanwhile", "health": 71.120255},
            {"tick": 400, "object": 3, "see": "Walked out: the next scan takes the bonus away", "bonuses": []},
        ],
    }));
}

/// HordeUpdate: five Red Guards within 30 feet of each other form a horde; a sixth
/// within the 60-foot RubOffRadius of a true member is an honorary one; a lone Red
/// Guard is not.
#[test]
fn red_guards_horde_together() {
    play(json!({
        "objects": [
            [1, 1, "ChinaInfantryRedguard", [1000.0, 1000.0, 40.0]],
            [2, 1, "ChinaInfantryRedguard", [1012.0, 1000.0, 40.0]],
            [3, 1, "ChinaInfantryRedguard", [1000.0, 1012.0, 40.0]],
            [4, 1, "ChinaInfantryRedguard", [1012.0, 1012.0, 40.0]],
            [5, 1, "ChinaInfantryRedguard", [1006.0, 1006.0, 40.0]],
            [6, 1, "ChinaInfantryRedguard", [1060.0, 1006.0, 40.0]],
            [7, 1, "ChinaInfantryRedguard", [1400.0, 1000.0, 40.0]],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 60, "object": 1, "see": "A true horde member", "bonuses": ["HORDE"]},
            {"tick": 60, "object": 5, "see": "The middle one too", "bonuses": ["HORDE"]},
            {"tick": 60, "object": 6, "see": "Close enough to rub off", "bonuses": ["HORDE"]},
            {"tick": 60, "object": 7, "see": "Alone, no horde", "bonuses": []},
        ],
    }));
}

/// Upgrade_ChinaMines on a Bunker (GenerateMinefieldBehavior, SmartBorder, circular)
/// lays a ring of six stealthed ChinaStandardMines; an enemy Ranger walking across
/// sets one off (MinefieldBehavior, StructureMineWeapon), and again once he has moved
/// RepeatDetonateMoveThresh.
#[test]
fn china_bunker_mines_go_off_under_an_enemy_ranger() {
    play(json!({
        "money": [[1, 1000], [2, 0]],
        "objects": [
            [1, 1, "ChinaBunker", [1000.0, 1000.0, 40.0]],
            [2, 2, "AmericaInfantryRanger", [1000.0, 1300.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_ChinaMines"}],
            [700, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [701, 2, {"type": "do_move_to", "position": [1000.0, 700.0, 40.0]}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 650, "object": 1, "see": "The mines are bought", "money": 400, "queued": 0},
            {"tick": 1033, "object": 2, "see": "Walking up to the ring of six mines", "health": 180.0},
            {"tick": 1040, "object": 2, "see": "One mine went off: 100 of his 180", "health": 80.0, "dead": false},
            {"tick": 1060, "object": 2, "see": "Five feet on it goes off again and kills him", "dead": true, "flags": ["EXPLODED_FLAILING"]},
        ],
    }));
}

/// The Nuke General's neutron mine (ChinaEMPMine) detonates NeutronMineWeapon, whose
/// NeutronBlastObject has no projectile update: fireWeaponTemplate puts it on the
/// mine, HeightDieUpdate kills it at once below its TargetHeight, and its
/// NeutronBlastBehavior kills the infantry within 20.
#[test]
fn neutron_mine_kills_a_ranger_walking_over_it() {
    play(json!({
        "objects": [
            [1, 1, "ChinaEMPMine", [1000.0, 1000.0, 40.0]],
            [2, 2, "AmericaInfantryRanger", [1000.0, 1150.0, 40.0]],
        ],
        "messages": [
            [1, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 2, {"type": "do_move_to", "position": [1000.0, 850.0, 40.0]}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 179, "object": 2, "see": "Stepping onto the mine's edge", "dead": false},
            {"tick": 181, "object": 3, "see": "The blast object died on the mine's edge", "unit": "NeutronBlastObject", "dead": true, "near": [1000.6, 1030.0], "within": 1},
            {"tick": 181, "object": 2, "see": "The neutron blast killed him", "dead": true},
        ],
    }));
}

/// Mine clearing: a bored USA Dozer (DozerPrimaryIdleState, findMine) takes up its
/// MINE_CLEARING_DETAIL weapon set and disarms the closest China cluster mine it has
/// detected (DAMAGE_DISARM destroys a mine that does not regenerate); limited to
/// that one shot, it takes the next only once bored again. A second Dozer ordered
/// to clear mines at a spot (MSG_SET_MINE_CLEARING_DETAIL, privateAttackPosition)
/// disarms the mine there and goes straight on to the next within its
/// ContinueAttackRange.
#[test]
fn dozers_disarm_china_cluster_mines() {
    play(json!({
        "objects": [
            [1, 2, "AmericaVehicleDozer", [1000.0, 1130.0, 40.0]],
            [2, 2, "AmericaVehicleDozer", [700.0, 1150.0, 40.0]],
            [3, 1, "ChinaClusterMine", [1000.0, 1000.0, 40.0]],
            [4, 1, "ChinaClusterMine", [1060.0, 1000.0, 40.0]],
            [5, 1, "ChinaClusterMine", [700.0, 1000.0, 40.0]],
            [6, 1, "ChinaClusterMine", [620.0, 1000.0, 40.0]],
        ],
        "messages": [
            [40, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [41, 2, {"type": "set_mine_clearing_detail"}],
            [42, 2, {"type": "do_weapon_at_location", "slot": 0, "position": [720.0, 980.0, 40.0], "max_shots": 2147483647}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 100, "object": 3, "see": "Not bored yet", "removed": false},
            {"tick": 400, "object": 3, "see": "Bored, the first dozer disarms the closest mine", "removed": true},
            {"tick": 400, "object": 4, "see": "but only that one", "removed": false},
            {"tick": 250, "object": 5, "see": "Sent to the spot, the second dozer goes round the hill", "removed": false},
            {"tick": 270, "object": 5, "see": "and disarms the mine there", "removed": true},
            {"tick": 400, "object": 6, "see": "then waits out its clip reload and scoops", "removed": false},
            {"tick": 420, "object": 6, "see": "the next one", "removed": true},
            {"tick": 900, "object": 4, "see": "Bored again, the first dozer disarms the other mine", "removed": true},
        ],
    }));
}

/// Weapon::newProjectileFired: a Dragon Tank's first flame creates its
/// FlamethrowerProjectileStream, which tracks the flames in the air
/// (ProjectileStreamUpdate) and deletes itself once they and the tank are gone.
#[test]
fn dragon_tank_flames_feed_its_projectile_stream() {
    play(json!({
        "objects": [
            [1, 1, "ChinaTankDragon", [1000.0, 1000.0, 40.0]],
            [2, 2, "AmericaInfantryRanger", [1080.0, 1000.0, 40.0]],
            [10, 2, "AmericaTankCrusader", [1000.0, 1200.0, 40.0]],
        ],
        "initial_health": [[1, 1]],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_attack_object", "target": 2}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 10, "object": 11, "see": "The first flame", "unit": "DragonTankFlameProjectile"},
            {"tick": 10, "object": 12, "see": "then its stream, at the tank", "unit": "FlamethrowerProjectileStream", "near": [1005.0, 1005.0], "within": 1.0},
            {"tick": 10, "object": 13, "see": "The next flame joins the same stream", "unit": "DragonTankFlameProjectile"},
            {"tick": 40, "object": 1, "see": "The Crusader kills the tank", "dead": true},
            {"tick": 200, "object": 12, "see": "With the tank and its flames gone the stream deletes itself", "removed": true},
        ],
    }));
}

/// EMPUpdate: the Superweapon general's Patriot fires EMP missiles at a vehicle; each
/// missile's detonation creates an EMPPatriotEffectSpheroid, which at StartFadeTime
/// disables the vehicles within EffectRadius for DisabledDuration (DISABLED_EMP).
#[test]
fn emp_patriot_disables_a_humvee() {
    play(json!({
        "objects": [
            [1, 1, "SupW_AmericaPatriotBattery", [1000.0, 1000.0, 40.0]],
            [2, 1, "AmericaPowerPlant", [1000.0, 800.0, 40.0]],
            [3, 2, "AmericaVehicleHumvee", [1200.0, 1000.0, 40.0]],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 42, "object": 3, "see": "The first EMP missile has hit; its spheroid waits StartFadeTime", "emp": false, "health": 225.0},
            {"tick": 43, "object": 3, "see": "then disables the Humvee (DISABLED_EMP)", "emp": true},
            {"tick": 100, "object": 3, "see": "Each pulse renews it; disabled, it cannot drive away", "emp": true, "near": [1205.0, 1005.0], "within": 1.0},
        ],
    }));
}

/// NeutronBlastBehavior: a Nuke Cannon's neutron shell kills the infantry where it
/// lands, and the tank beside them loses its crew and joins the neutral player
/// (DISABLED_UNMANNED) without being destroyed.
#[test]
fn neutron_shell_kills_crews_and_leaves_tanks_neutral() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "ChinaVehicleNukeLauncher", [400.0, 560.0, 40.0]],
            [2, 2, "AmericaInfantryRanger", [650.0, 560.0, 40.0]],
            [3, 2, "AmericaTankCrusader", [660.0, 575.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "switch_weapons", "slot": 1}],
            [3, 1, {"type": "do_attack_object", "target": 2}],
        ],
        "expect": [
            {"tick": 600, "object": 2, "see": "The blast killed the Ranger", "removed": true},
            {"tick": 600, "object": 3, "see": "The crewless Crusader is neutral", "player": 1000, "dead": false},
        ],
    }));
}

/// WeaponTemplate's historic bonus: three Inferno Cannon shells landing within 20 of
/// each other inside 3 s fire FirestormSmallCreationWeapon, whose FireOCL creates a
/// FirestormSmall there. FirestormDynamicGeometryInfoUpdate grows it to radius 90
/// and back, burning what it covers every half second.
#[test]
fn inferno_cannon_volley_starts_a_firestorm() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "ChinaVehicleInfernoCannon", [400.0, 540.0, 40.0]],
            [2, 1, "ChinaVehicleInfernoCannon", [400.0, 560.0, 40.0]],
            [3, 1, "ChinaVehicleInfernoCannon", [400.0, 580.0, 40.0]],
            [4, 2, "AmericaTankCrusader", [650.0, 560.0, 40.0]],
            [5, 2, "AmericaTankCrusader", [700.0, 600.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1, 2, 3]}],
            [2, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 78, "object": 5, "see": "The shells' own blasts miss the Crusader beside the target", "health": 480.0},
            {"tick": 600, "object": 5, "see": "Two firestorms (one per volley) burned it", "damaged": true},
        ],
    }));
}

/// Stock StructureCollapseUpdate phases leave the post-collapse building in place.
#[test]
fn civilian_tv_station_collapses_to_retained_rubble() {
    play(json!({
        "objects": [
            [1, 1, "AmericaTankCrusader", [1300.0, 650.0, 40.0]],
            [2, 1000, "AsianTVStation", [1500.0, 650.0, 40.0]],
        ],
        "initial_health": [[2, 1]],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_force_attack_object", "target": 2}],
            [150, 1, {"type": "do_stop"}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 600, "object": 2, "see": "The destroyed station finished collapsing and retains its rubble", "dead": true, "post_collapse": true, "near": [1500, 650], "within": 1},
        ],
    }));
}

/// The tower falls away from its killer and its CrushingWeapon sweeps the ground.
#[test]
fn civilian_tower_topples_and_crushes_units_in_its_path() {
    play(json!({
        "objects": [
            [1, 1, "AmericaTankCrusader", [1300.0, 650.0, 40.0]],
            [2, 1000, "StanWatchTowerTall", [1500.0, 650.0, 40.0]],
            [3, 1000, "AmericaInfantryRanger", [1560.0, 650.0, 40.0]],
            [4, 1000, "AmericaInfantryRanger", [1500.0, 900.0, 40.0]],
        ],
        "initial_health": [[2, 1]],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_force_attack_object", "target": 2}],
            [150, 1, {"type": "do_stop"}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 600, "object": 2, "see": "The tower completed its topple and retains its rubble", "dead": true, "post_collapse": true},
            {"tick": 600, "object": 3, "see": "The tower crushed the nearby Ranger as it fell away from the tank", "removed": true},
            {"tick": 600, "object": 4, "see": "The Ranger outside the falling tower's reach survives", "dead": false},
        ],
    }));
}

/// FireWeaponWhenDamagedBehavior: a really damaged Chemical Factory leaks its
/// ContinuousWeaponReallyDamaged poison field at its own position every
/// DelayBetweenShots, poisoning a Ranger standing beside it; a pristine one leaks
/// nothing.
#[test]
fn damaged_chemical_factory_leaks_poison() {
    play(json!({
        "objects": [
            [1, 1000, "ChemicalFactory", [1000.0, 650.0, 40.0]],
            [2, 1, "AmericaInfantryRanger", [1000.0, 725.0, 40.0]],
            [3, 1000, "ChemicalFactory", [1400.0, 650.0, 40.0]],
            [4, 1, "AmericaInfantryRanger", [1400.0, 725.0, 40.0]],
        ],
        "initial_health": [[1, 5]],
        "expect": [
            {"tick": 90, "object": 2, "see": "The leaking poison hurts the Ranger", "damaged": true},
            {"tick": 90, "object": 4, "see": "Beside the pristine factory nothing leaks", "health": 180.0},
        ],
    }));
}

/// The Overlord's twin cannon fires each shell from the next barrel's numbered
/// WeaponLaunchBone (Weapon::m_curBarrel, validateWeaponBarrelInfo), so its shells
/// alternate between the left and right barrels.
#[test]
fn overlord_alternates_its_barrels() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "ChinaTankOverlord", [1000.0, 1000.0, 40.0]],
            [2, 2, "AmericaTankCrusader", [1180.0, 1000.0, 40.0]],
        ],
        "expect": [
            {"tick": 6, "object": 3, "see": "The first shell leaves the right barrel", "unit": "OverlordTankShell", "near": [1037, 998], "within": 1},
            {"tick": 16, "object": 4, "see": "the second the left one", "unit": "OverlordTankShell", "near": [1037, 1012], "within": 1},
            {"tick": 76, "object": 6, "see": "and the next clip starts on the right again", "unit": "OverlordTankShell", "near": [1037, 998], "within": 1},
        ],
        "allowed_boundaries": [],
    }));
}

/// A Marauder twice crate-upgraded fires from its upgraded turret's twin barrels
/// (W3DModelDraw::getProjectileLaunchOffset reads the WEAPONSET_CRATEUPGRADE_TWO
/// condition state's numbered BarrelUp02MS bones), alternating between them.
#[test]
fn upgraded_marauder_fires_from_its_twin_barrels() {
    play(json!({
        "skirmish": {"money": 0, "players": [
            {"player": 1, "template": "FactionGLA", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [1, 1, "GLATankMarauder", [1000.0, 1000.0, 40.0]],
            [2, 2, "SalvageCrate", [1040.0, 1000.0, 40.0]],
            [3, 2, "SalvageCrate", [1080.0, 1000.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_move_to", "position": [1080.0, 1000.0, 40.0]}],
            [200, 1, {"type": "do_weapon_at_location", "slot": 0, "position": [1240.0, 1000.0, 40.0], "max_shots": 2147483647}],
        ],
        "expect": [
            {"tick": 199, "object": 1, "see": "Two salvage crates gave the Marauder its second upgrade", "weapon_sets": ["WEAPONSET_CRATEUPGRADE_TWO"]},
            {"tick": 205, "object": 8, "see": "The first shell leaves one barrel", "unit": "MarauderTankShell", "near": [1117.3, 1004.5], "within": 1},
            {"tick": 229, "object": 9, "see": "the second the other", "unit": "MarauderTankShell", "near": [1117.8, 1011.5], "within": 1},
            {"tick": 233, "object": 10, "see": "and the third the first again", "unit": "MarauderTankShell", "near": [1117.3, 1004.5], "within": 1},
        ],
    }));
}

/// The Dragon Tank's Fire Wall: each DragonTankFireWallWeapon flame detonates
/// OCL_FireWallSegment, a burning segment on the InchForwardLocomotor (HOVER with
/// NO_Z_MOTIVE_FORCE, moveTowardsPositionHover at its MinSpeed) that WanderAIUpdate
/// keeps creeping and DeletionUpdate removes after 4 seconds.
#[test]
fn dragon_tank_lays_a_creeping_fire_wall() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "ChinaTankDragon", [1000.0, 1000.0, 40.0]],
            [2, 2, "AmericaInfantryRanger", [1150.0, 1000.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_weapon_at_location", "slot": 1, "position": [1100.0, 1000.0, 40.0], "max_shots": 2147483647}],
        ],
        "expect": [
            {"tick": 100, "object": 9, "see": "A fire wall segment burns where a flame landed", "unit": "FireWallSegment", "state": "AI_MOVE_TO", "near": [1172, 989]},
            {"tick": 100, "object": 1, "see": "The Dragon keeps spraying the wall", "state": "AI_ATTACK_POSITION", "slot": 1},
            {"tick": 300, "object": 9, "see": "The segment burned out after its lifetime", "removed": true},
        ],
        "allowed_boundaries": [],
    }));
}

/// ObjectCreationList's PreserveLayer gives a created object its source's bridge
/// layer: a Crusader destroyed on Winding River's KandaharBridge leaves its hulk on
/// the deck rather than in the river below.
#[test]
fn crusader_hulk_stays_on_the_bridge_deck() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "terrain": {"map": "maps/winding river/winding river.map", "active_boundary": 0},
        "objects": [
            [1, 1, "AmericaTankCrusader", [2060.0, 485.0, 60.0]],
            [2, 2, "AmericaTankCrusader", [2160.0, 485.0, 60.0]],
        ],
        "initial_health": [[1, 10]],
        "messages": [
            [0, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [1, 2, {"type": "do_attack_object", "target": 1}],
        ],
        "expect": [
            {"tick": 60, "object": 5, "see": "The hulk lies on the deck", "unit": "DeadCrusaderHulk", "near": [2065.0, 485.0], "min_altitude": 30},
        ],
    }));
}

/// GenerateMinefieldBehavior::placeMineAt refuses water and cliffs only on the ground
/// layer, and MinefieldBehavior scoots each mine onto the highest layer: China's
/// Cluster Mines dropped on Winding River's KandaharBridge arm the deck.
#[test]
fn cluster_mines_land_on_a_bridge_deck() {
    let promote = json!({
        "name": "Promote", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "set_rank_level", "player": "<This Player>", "level": 8}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "terrain": {"map": "maps/winding river/winding river.map", "active_boundary": 0},
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionChina", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "ChinaCommandCenter", [2500.0, 800.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [promote], "groups": []}],
        "messages": [
            [6, 1, {"type": "purchase_science", "science": "SCIENCE_ClusterMines"}],
            [12, 1, {"type": "do_special_power_at_location", "power": "SuperweaponClusterMines", "position": [2060.0, 485.0, 60.0], "angle": 0.0, "source": 900}],
        ],
        "expect": [
            {"tick": 900, "object": 908, "see": "A mine armed on the deck over the river", "unit": "ChinaClusterMine", "near": [2050.0, 483.0], "min_altitude": 30},
            {"tick": 900, "object": 912, "see": "and another across it", "unit": "ChinaClusterMine", "near": [1996.0, 509.0], "min_altitude": 30},
        ],
    }));
}

/// AttackStateMachine gives a PORTABLE_STRUCTURE that can attack a ContinueState chase:
/// the Overlord's Gattling Cannon keeps its target while a Crusader drives out of range,
/// and opens fire again as soon as the tank comes back.
#[test]
fn overlord_gattling_cannon_waits_for_a_target_to_return() {
    play(json!({
        "objects": [
            [1, 1, "ChinaTankOverlord", [500.0, 560.0, 40.0]],
            [2, 2, "AmericaTankCrusader", [900.0, 560.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_ChinaOverlordGattlingCannon"}],
            [3, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [610, 2, {"type": "do_move_to", "position": [680.0, 560.0, 40.0]}],
            [880, 2, {"type": "do_move_to", "position": [1000.0, 560.0, 40.0]}],
            [1150, 2, {"type": "do_move_to", "position": [680.0, 560.0, 40.0]}],
        ],
        "construction": {"players": [{"player": 1, "money": 5000}, {"player": 2, "money": 0}], "shroud_disabled": true},
        "expect": [
            {"tick": 1100, "object": 3, "see": "The cannon still holds the departed tank", "unit": "ChinaTankOverlordGattlingCannon", "state": "AI_ATTACK_OBJECT"},
            {"tick": 1100, "object": 2, "see": "out of its range, hurt by the spun-up gun", "damaged": true},
            {"tick": 1490, "object": 2, "see": "and shoots it on its return", "removed": true},
        ],
    }));
}

/// ActiveBody::onSubdualChange's setDisabled(DISABLED_SUBDUED) reaches the contain's
/// friend_getRider: an ECM Tank that subdues an Overlord also disables its Gattling
/// Cannon, and both recover together once the subdual damage heals away.
#[test]
fn a_subdued_overlord_disables_its_gattling_cannon() {
    play(json!({
        "objects": [
            [1, 1, "ChinaTankOverlord", [500.0, 560.0, 40.0]],
            [2, 2, "ChinaTankECM", [800.0, 560.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_ChinaOverlordGattlingCannon"}],
            [3, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [900, 2, {"type": "do_attack_object", "target": 1}],
            [1300, 2, {"type": "do_move_to", "position": [1400.0, 560.0, 40.0]}],
        ],
        "construction": {"players": [{"player": 1, "money": 5000}, {"player": 2, "money": 0}], "shroud_disabled": true},
        "expect": [
            {"tick": 890, "object": 3, "see": "The cannon is up", "unit": "ChinaTankOverlordGattlingCannon", "subdued": false},
            {"tick": 1250, "object": 1, "see": "The ECM Tank subdues the Overlord", "subdued": true},
            {"tick": 1250, "object": 3, "see": "and with it the cannon", "subdued": true},
            {"tick": 2500, "object": 1, "see": "The Overlord recovers", "subdued": false},
            {"tick": 2500, "object": 3, "see": "and so does the cannon", "subdued": false},
        ],
    }));
}

/// AIAttackApproachTargetState::onEnter: a computer player's unit does not chase an
/// airborne aircraft unless it hunts. A computer Missile Defender shoots at a passing
/// Chinook and stays put once the Chinook flies out of range.
#[test]
fn computer_infantry_does_not_chase_aircraft() {
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 0, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}
        ]},
        "objects": [
            [900, 1, "AmericaVehicleChinook", [1000.0, 600.0, 40.0]],
            [901, 2, "AmericaInfantryMissileDefender", [1000.0, 1000.0, 40.0]]
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [900]}],
            [1, 1, {"type": "do_move_to", "position": [1000.0, 900.0, 40.0]}],
            [250, 1, {"type": "do_move_to", "position": [1000.0, 200.0, 40.0]}]
        ],
        "expect": [
            {"tick": 320, "object": 901, "see": "The Missile Defender fires on the Chinook", "state": "AI_ATTACK_OBJECT", "shots": 8},
            {"tick": 440, "object": 901, "see": "and lets it go rather than chase it", "state": "AI_IDLE", "near": [1000.0, 1000.0], "within": 1}
        ]
    }));
}

/// Source-derived FiringTracker continuous fire: a Gattling Tank (DelayBetweenShots
/// 400 ms) firing at one building spins up after ContinuousFireOne (2) shots to
/// CONTINUOUS_FIRE_MEAN (rate of fire 200%) and after ContinuousFireTwo (6) to
/// CONTINUOUS_FIRE_FAST (300%): shots 12, then 6, then 4 frames apart. Once it stops,
/// ContinuousFireCoast (1 s) past its next possible shot it drops to the
/// CONTINUOUS_FIRE_SLOW barrels for a second, then rests.
#[test]
fn gattling_tank_spins_up_and_down() {
    play(json!({
        "objects": [
            [1, "ChinaTankGattling", [450.0, 560.0, 40.0]],
            [2, "AmericaPowerPlant", [560.0, 560.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_attack_object", "target": 2}],
            [100, 1, {"type": "do_stop"}],
        ],
        "expect": [
            {"tick": 10, "object": 1, "see": "The first shot", "shots": 1, "bonuses": []},
            {"tick": 33, "object": 1, "see": "The second came 12 frames later", "shots": 2, "bonuses": []},
            {"tick": 34, "object": 1, "see": "The third spins it up", "shots": 3, "bonuses": ["CONTINUOUS_FIRE_MEAN"], "flags": ["ATTACKING", "CONTINUOUS_FIRE_MEAN"]},
            {"tick": 40, "object": 1, "see": "Now 6 frames apart", "shots": 4},
            {"tick": 57, "object": 1, "see": "Two more at the mean rate", "shots": 6, "bonuses": ["CONTINUOUS_FIRE_MEAN"]},
            {"tick": 58, "object": 1, "see": "The seventh spins it to full speed", "shots": 7, "bonuses": ["CONTINUOUS_FIRE_FAST"]},
            {"tick": 62, "object": 1, "see": "Now 4 frames apart", "shots": 8},
            {"tick": 131, "object": 1, "see": "Stopped, it coasts", "state": "AI_IDLE", "shots": 17, "bonuses": ["CONTINUOUS_FIRE_FAST"]},
            {"tick": 135, "object": 1, "see": "then spins down", "bonuses": [], "flags": ["CONTINUOUS_FIRE_SLOW"]},
            {"tick": 170, "object": 1, "see": "and rests a second later", "flags": []},
        ],
    }));
}

/// Source-derived DumbProjectileBehavior::projectileFireAtObjectOrPosition with
/// ScaleWeaponSpeed: an Inferno Cannon's shell at a Crusader 100 away (a fifth of the
/// way from MinimumAttackRange 50 to AttackRange 300) flies at 110 (MinWeaponSpeed 75
/// plus a fifth of the 175 to WeaponSpeed 250), a slow high lob that lands well after a
/// full-speed shell would.
#[test]
fn inferno_cannon_lobs_a_short_shot_slowly() {
    play(json!({
        "objects": [
            [1, 1, "ChinaVehicleInfernoCannon", [400.0, 560.0, 40.0]],
            [2, 2, "AmericaTankCrusader", [500.0, 560.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_attack_object", "target": 2}],
            [3, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [3, 2, {"type": "do_stop"}],
        ],
        "expect": [
            {"tick": 17, "object": 1, "see": "The cannon is about to fire", "shots": 0},
            {"tick": 18, "object": 1, "see": "It fires", "shots": 1},
            {"tick": 84, "object": 2, "see": "The shell is still in the air 66 frames later", "health": 480.0},
            {"tick": 85, "object": 2, "see": "It lands", "health": 450.0},
        ],
    }));
}

/// A Dragon's flames light a Crusader (FlammableUpdate); once the flames stop, its own
/// AflameDamage lands while it still burns, so it goes out after AflameDuration
/// instead of relighting itself and burning on.
#[test]
fn a_lit_crusader_burns_out() {
    play(json!({
        "objects": [
            [1, 1, "AmericaTankCrusader", [1000.0, 650.0, 40.0]],
            [2, 2, "ChinaTankDragon", [1000.0, 720.0, 40.0]],
        ],
        "messages": [
            [0, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [1, 2, {"type": "do_attack_object", "target": 1}],
            [40, 2, {"type": "do_move_to", "position": [1000.0, 1200.0, 40.0]}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 90, "object": 1, "see": "the flames lit the tank", "aflame": true},
            {"tick": 240, "object": 1, "see": "it burned out after the flames stopped", "aflame": false, "health": 447.5},
            {"tick": 600, "object": 1, "see": "and neither relit nor burned on", "aflame": false, "health": 447.5},
        ],
    }));
}

/// A palm deals TreeFireDealDamageWeapon to what touches it only while it burns
/// (FireWeaponCollide RequiredStatus AFLAME): a Ranger walks through an unlit one
/// unhurt.
#[test]
fn an_unlit_palm_does_not_burn_passers_by() {
    play(json!({
        "objects": [
            [1, 1, "AmericaInfantryRanger", [1000.0, 650.0, 40.0]],
            [2, 1000, "TreePalm1", [1000.0, 725.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_move_to", "position": [1000.0, 800.0, 40.0]}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 300, "object": 1, "see": "the Ranger walked through the palm unhurt", "near": [1000.0, 800.0], "health": 180},
        ],
    }));
}

/// Weapon::calcProjectileLaunchPosition reads the launch bone from the drawable's
/// firing state posed at its first animation's start frame (validateCachedBones):
/// a Chemical rebel holds its sprayer forward in its USING_WEAPON_A pose, so the
/// toxin stream leaves its muzzle toward the Ranger instead
/// of sideways from the skeleton's arms-out base pose.
#[test]
fn chem_rebel_sprays_toxin_at_its_target() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "Chem_GLAInfantryRebel", [1000.0, 1000.0, 40.0]],
            [2, 2, "AmericaInfantryRanger", [1080.0, 1000.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "do_attack_object", "target": 2}],
        ],
        "expect": [
            {"tick": 4, "object": 3, "see": "The stream leaves the rebel's muzzle", "unit": "ToxinTruckStreamProjectileUpgraded", "near": [1015, 1000], "within": 1},
            {"tick": 10, "object": 3, "see": "and flies at the Ranger", "unit": "ToxinTruckStreamProjectileUpgraded", "near": [1064, 1001]},
            {"tick": 42, "object": 2, "see": "The toxin killed the Ranger", "removed": true},
        ],
        "allowed_boundaries": [],
    }));
}

/// DumbProjectileBehavior with OrientToFlightPath: `buildTransformMatrix` along each
/// flight step pitches the Inferno Cannon's lobbed shell nose up on the climb and nose
/// down on the descent.
#[test]
fn inferno_shell_pitches_along_its_arc() {
    let Some(vfs) = crate::common::vfs() else {
        return;
    };
    let setup = |id: u32, unit: &str, at: [f32; 3]| {
        json!({"id": id, "player": 1, "unit": unit, "position": at, "module_tags": null,
            "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
    };
    let scenario = json!({
        "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "seed": 1, "tick_limit": 600,
        "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
        "objects": [setup(1, "ChinaVehicleInfernoCannon", [1000.0, 650.0, 40.0])],
        "messages": [
            {"tick": 0, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
            {"tick": 1, "player": 1, "message": {"type": "do_force_attack_ground", "position": [1250.0, 650.0, 40.0]}},
        ],
    });
    let mut world = rgenerals_scenario::load_value(vfs, scenario)
        .unwrap()
        .initial;
    let mut pitches = vec![];
    while world.tick() < 600 && pitches.len() < 200 {
        world.step(|_| {});
        let core = world.core();
        let shell = core
            .objects()
            .find(|o| core.templates()[o.template].name == "InfernoTankShell");
        if let Some(shell) = shell {
            let m = core.object_transform(shell.actor.id).unwrap();
            pitches.push(m.0[2][0]);
        } else if !pitches.is_empty() {
            break;
        }
    }
    assert!(pitches.len() > 10, "{pitches:?}");
    assert!(pitches[1] > 0.2, "nose up on the climb: {pitches:?}");
    assert!(
        *pitches.last().unwrap() < -0.2,
        "nose down on the descent: {pitches:?}"
    );
}

/// DumbProjectileBehavior's TumbleRandomly: an angry mob's thrown rock takes random
/// pitch, yaw and roll rates at launch and spins in flight instead of following its
/// path.
#[test]
fn angry_mob_rocks_tumble_in_flight() {
    let Some(vfs) = crate::common::vfs() else {
        return;
    };
    let scenario = json!({
        "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "seed": 1, "tick_limit": 900,
        "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
        "objects": [
            {"id": 1, "player": 1, "unit": "GLAInfantryAngryMobNexus", "position": [1000.0, 650.0, 40.0],
             "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}},
            {"id": 2, "player": 2, "unit": "AmericaTankCrusader", "position": [1120.0, 650.0, 40.0],
             "module_tags": null, "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}},
        ],
        "messages": [
            {"tick": 30, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
            {"tick": 31, "player": 1, "message": {"type": "do_attack_object", "target": 2}},
        ],
    });
    let mut world = rgenerals_scenario::load_value(vfs, scenario)
        .unwrap()
        .initial;
    let mut axes: std::collections::BTreeMap<u32, Vec<[f32; 3]>> = Default::default();
    while world.tick() < 900 {
        world.step(|_| {});
        let core = world.core();
        for o in core.objects() {
            if core.templates()[o.template].name == "GLAAngryMobRockProjectileObject" {
                let m = core.object_transform(o.actor.id).unwrap();
                axes.entry(o.actor.id)
                    .or_default()
                    .push([m.0[0][0], m.0[1][0], m.0[2][0]]);
            }
        }
    }
    let spun = axes.values().filter(|a| a.len() > 3).any(|a| {
        let (first, last) = (a[0], a[a.len() - 1]);
        (0..3).any(|i| (first[i] - last[i]).abs() > 0.1)
    });
    assert!(!axes.is_empty(), "no rock thrown");
    assert!(spun, "{axes:?}");
}

/// NeutronBlastBehavior clears the crewless vehicle's terrain decal
/// (`setTerrainDecal(TERRAIN_DECAL_NONE)`) until a crew takes it over.
#[test]
fn neutron_blast_clears_the_crewless_vehicles_decal() {
    let Some(vfs) = crate::common::vfs() else {
        return;
    };
    let setup = |id: u32, player: u32, unit: &str, at: [f32; 3]| {
        json!({"id": id, "player": player, "unit": unit, "position": at, "module_tags": null,
            "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
    };
    let scenario = json!({
        "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "seed": 1, "tick_limit": 600,
        "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
        "objects": [
            setup(1, 1, "ChinaVehicleNukeLauncher", [400.0, 560.0, 40.0]),
            setup(2, 2, "AmericaInfantryRanger", [650.0, 560.0, 40.0]),
            setup(3, 2, "AmericaTankCrusader", [660.0, 575.0, 40.0]),
        ],
        "messages": [
            {"tick": 1, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
            {"tick": 2, "player": 1, "message": {"type": "switch_weapons", "slot": 1}},
            {"tick": 3, "player": 1, "message": {"type": "do_attack_object", "target": 2}},
        ],
    });
    let mut world = rgenerals_scenario::load_value(vfs, scenario)
        .unwrap()
        .initial;
    while world.tick() < 600 {
        world.step(|_| {});
    }
    assert_eq!(
        world.core().decal_mark(3),
        Some(rgenerals_sim::objects::DecalMark::None)
    );
}

#[test]
fn crusader_pursues_a_retreating_battlemaster() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaTankCrusader", [400.0, 500.0, 40.0]],
            [2, 2, "ChinaTankBattleMaster", [600.0, 500.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [0, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [1, 2, {"type": "do_move_to", "position": [1800.0, 500.0, 40.0]}],
            [3, 1, {"type": "do_attack_object", "target": 2}],
        ],
        "expect": [
            {"tick": 300, "object": 1, "see": "The turreted tank pursues the fleeing victim, shelling it on the move", "state": "AI_ATTACK_OBJECT", "min_shots": 4, "near": [667.0, 502.0], "within": 40.0},
            {"tick": 500, "object": 2, "see": "The fleeing tank dies before escaping", "removed": true},
        ],
    }));
}

/// DeployStyleAIUpdate's ManualDeployAnimations: the Nuke Cannon's MANUAL (un)packing
/// clip is posed by progress, getPackTime() minus the frames left while unpacking, the
/// frames left while packing, so an order that reverses it mid-way runs the clip back
/// from the same pose.
#[test]
fn nuke_cannon_poses_its_unpacking_by_progress() {
    let Some(vfs) = crate::common::vfs() else {
        return;
    };
    let setup = |id: u32, player: u32, unit: &str, at: [f32; 3]| {
        json!({"id": id, "player": player, "unit": unit, "position": at, "module_tags": null,
            "aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false}})
    };
    let scenario = json!({
        "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "seed": 1, "tick_limit": 200,
        "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
        "objects": [
            setup(1, 1, "ChinaVehicleNukeLauncher", [400.0, 560.0, 40.0]),
            setup(2, 2, "AmericaPowerPlant", [650.0, 560.0, 40.0]),
        ],
        "messages": [
            {"tick": 1, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
            {"tick": 2, "player": 1, "message": {"type": "do_attack_object", "target": 2}},
            {"tick": 40, "player": 1, "message": {"type": "do_move_to", "position": [300.0, 560.0, 40.0]}},
        ],
    });
    let mut world = rgenerals_scenario::load_value(vfs, scenario)
        .unwrap()
        .initial;
    let mut frames = vec![];
    while world.tick() < 200 {
        world.step(|_| {});
        frames.push((world.tick(), world.core().deploy_animation_frame(1)));
    }
    let posed: Vec<_> = frames
        .iter()
        .filter_map(|(t, f)| Some((*t, (*f)?)))
        .collect();
    let (start, first) = posed[0];
    assert_eq!(first, 0, "{posed:?}");
    let peak = posed.iter().map(|p| p.1).max().unwrap();
    let (turn, _) = *posed.iter().find(|p| p.1 == peak).unwrap();
    // Unpacking advances a frame per frame until the move order, then packing runs
    // the clip back down to frame 0 and the cannon is free to move.
    for pair in posed.windows(2) {
        let [(a, fa), (b, fb)] = [pair[0], pair[1]];
        assert_eq!(b, a + 1, "{posed:?}");
        if b <= turn {
            assert_eq!(fb, fa + 1, "{posed:?}");
        } else {
            assert!(fb + 1 == fa || fb == fa, "{posed:?}");
        }
    }
    assert!(
        turn - start > 20 && peak < 99,
        "reversed mid-way: {posed:?}"
    );
    assert!(posed.last().unwrap().1 <= 1, "{posed:?}");
}

/// PartitionFilterWithinAttackRange accepts a target within range of any weapon slot:
/// an idle Quad Cannon, whose ground gun reaches only 150, acquires a Comanche 200
/// away with its 350-range anti-air gun (SECONDARY) and shoots it down. The Comanche
/// starts on the ground and becomes an AIRBORNE_TARGET only once it climbs past its
/// locomotor's AirborneTargetingHeight, so the air gun opens up as it rises.
#[test]
fn idle_quad_cannon_shoots_down_a_comanche() {
    play(json!({
        "objects": [
            [1, 1, "GLAVehicleQuadCannon", [500.0, 500.0, 40.0]],
            [2, 2, "AmericaVehicleComanche", [700.0, 500.0, 40.0]],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 26, "object": 1, "see": "The grounded Comanche is no air target yet", "state": "AI_IDLE", "shots": 0},
            {"tick": 60, "object": 1, "see": "Airborne, it draws the air gun", "state": "AI_ATTACK_OBJECT", "slot": 1, "min_shots": 5},
            {"tick": 220, "object": 2, "see": "The Comanche is shot down", "dead": true},
        ],
    }));
}

/// A Stinger Site's soldiers stand inside its footprint, yet the site never blocks
/// their view (attackBlockedByObstacleCallback ignores the attacker's slaver): idle,
/// they shoot down a Comanche and kill a Crusader.
#[test]
fn stinger_site_soldiers_shoot_past_their_own_site() {
    play(json!({
        "objects": [
            [1, 1, "GLAStingerSite", [1150.0, 800.0, 0.0]],
            [5, 2, "AmericaTankCrusader", [1300.0, 800.0, 0.0]],
            [6, 2, "AmericaVehicleComanche", [1250.0, 860.0, 0.0]],
        ],
        "expect": [
            {"tick": 50, "object": 6, "see": "Missiles already hit the Comanche", "health": 25},
            {"tick": 110, "object": 6, "see": "and shoot it down", "dead": true},
            {"tick": 300, "object": 5, "see": "Then they turn on the Crusader", "health": 300},
            {"tick": 600, "object": 5, "see": "and destroy it", "dead": true},
        ],
    }));
}

/// The attack states check the view for obstacles only against a victim that is not
/// significantly above the terrain (`outOfWeaponRangeObject`, the approach and
/// pursuit, `isViewBlockedByObstacle`). A Tunnel Defender behind its own barracks
/// shoots straight past it at a Comanche hovering on the far side.
#[test]
fn tunnel_defender_shoots_a_helicopter_over_its_barracks() {
    play(json!({
        "objects": [
            [1, 1, "GLAInfantryTunnelDefender", [1000.0, 985.0, 0.0]],
            [2, 1, "GLAInfantryTunnelDefender", [1000.0, 1015.0, 0.0]],
            [3, 1, "GLABarracks", [1070.0, 1000.0, 0.0]],
            [4, 2, "AmericaVehicleComanche", [1150.0, 1000.0, 0.0]],
        ],
        "expect": [
            {"tick": 120, "object": 4, "see": "Their missiles fly over the barracks", "health": 76},
            {"tick": 200, "object": 4, "see": "and bring the Comanche down", "dead": true},
        ],
    }));
}

/// `ActiveBody::onSubdualChange`: a subdued container orders its passengers idle, and
/// (patch 1.01) an internet center that recovers sends its hackers back to hacking. A
/// Microwave Tank subdues an Internet Center a Hacker works in: the Hacker stops, and
/// once the subdual damage heals away he hacks again.
#[test]
fn subdued_internet_center_idles_its_hacker_until_it_recovers() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "allowed_boundaries": [],
        "objects": [
            [1, 2, "ChinaInternetCenter", [1000.0, 1000.0, 40.0]],
            [2, 2, "ChinaInfantryHacker", [1000.0, 820.0, 40.0]],
            [3, 1, "AmericaTankMicrowave", [700.0, 1000.0, 40.0]],
        ],
        "messages": [
            [1, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 2, {"type": "enter", "target": 1}],
            [400, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [401, 1, {"type": "do_attack_object", "target": 1}],
            [1000, 1, {"type": "do_stop"}],
        ],
        "expect": [
            {"tick": 690, "object": 1, "see": "The tank subdued the center", "subdued": true},
            {"tick": 1000, "object": 2, "see": "Its Hacker packed up and earned nothing since", "state": "AI_IDLE", "inside": 1, "money": 15},
            {"tick": 1100, "object": 1, "see": "Once the tank stopped, the subdual damage healed away", "subdued": false, "money": 15},
            {"tick": 1400, "object": 2, "see": "and the Hacker hacks again", "inside": 1, "money": 25},
        ],
    }));
}

/// W3DModelDraw::getProjectileLaunchOffset reads the state findBestInfo picks for the
/// current model conditions: a really damaged Crusader (REALLYDAMAGED, which copies
/// DefaultConditionState's bones) fires its shells from AVLeopard_D's TurretMS01
/// bone rather than the pristine AVLeopard's.
#[test]
fn really_damaged_crusader_fires_from_its_damaged_model() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "AmericaTankCrusader", [1000.0, 1000.0, 40.0]],
            [2, 1, "AmericaTankCrusader", [1000.0, 1100.0, 40.0]],
        ],
        "initial_health": [[2, 100]],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_weapon_at_location", "slot": 0, "position": [1120.0, 1000.0, 40.0], "max_shots": 1}],
            [3, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [4, 1, {"type": "do_weapon_at_location", "slot": 0, "position": [1120.0, 1100.0, 40.0], "max_shots": 1}],
        ],
        "expect": [
            {"tick": 5, "object": 3, "see": "The pristine Crusader's shell leaves AVLeopard's TurretMS01", "unit": "GenericTankShell", "near": [1033.9, 1003.9], "within": 0.5, "min_altitude": 9.5},
            {"tick": 7, "object": 4, "see": "the really damaged one's leaves AVLeopard_D's, lower", "unit": "GenericTankShell", "near": [1033.9, 1103.9], "within": 0.5, "max_altitude": 9.3},
        ],
    }));
}

/// The Scud Launcher's Anthrax Warhead button (SWITCH_WEAPON, SECONDARY) arms its toxin
/// missile. After the per-shot PreAttackDelay it lobs one missile, which strikes the power
/// plant (ProjectileCollidesWith STRUCTURES): 200 damage, and its ProjectileDetonationOCL
/// leaves a poison field. Detonating sets OBJECT_STATUS_NO_COLLISIONS, so the hidden
/// missile does not explode again when it reaches the ground before its KillSelfDelay
/// ends. A second missile follows the 10 second clip reload.
#[test]
fn scud_launcher_toxin_warhead_poisons_its_target() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "GLAVehicleScudLauncher", [800, 1000, 40.0]],
            [2, 2, "AmericaPowerPlant", [1100, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "switch_weapons", "slot": 1}],
            [3, 1, {"type": "do_attack_object", "target": 2}],
        ],
        "expect": [
            {"tick": 171, "object": 2, "see": "The plant is untouched before the missile lands", "health": 800},
            {"tick": 172, "object": 2, "see": "The missile hit the plant once", "health": 600},
            {"tick": 175, "object": 4, "see": "Its poison field lies by the plant", "unit": "PoisonFieldMedium", "near": [1077, 1000], "within": 2},
            {"tick": 176, "object": 5, "see": "and no second detonation made another", "removed": true},
            {"tick": 500, "object": 1, "see": "The reloaded launcher fired its second missile", "shots": 2, "slot": 1},
        ],
    }));
}

/// Source-derived (RiderChangeContain::onContaining, FireWeaponWhenDeadBehavior): the
/// Combat Bike's InitialPayload Terrorist switches it to its SET_SLUGGISH locomotor (90
/// instead of 120 a second). Riding into the plant it suicides, and since a dead bike
/// keeps its rider's STATUS_RIDER5 its SuicideBikeBomb (700 within 20) goes off, its
/// rider death leaving the full bike debris.
#[test]
fn terrorist_combat_bike_rides_slower_and_blows_up_its_target() {
    play(json!({
        "objects": [
            [1, 1, "GLAVehicleCombatBikeTerrorist", [700, 1000, 40.0]],
            [2, 2, "AmericaPowerPlant", [1100, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [3, 1, {"type": "do_attack_object", "target": 2}],
        ],
        "expect": [
            {"tick": 2, "object": 3, "see": "The bike carries its Terrorist", "unit": "GLAInfantryTerrorist", "inside": 1},
            {"tick": 120, "object": 1, "see": "It rides at the Terrorist's sluggish 90 a second", "near": [990, 1000], "within": 2},
            {"tick": 150, "object": 1, "see": "It blew itself up at the plant", "removed": true},
            {"tick": 150, "object": 3, "see": "with its rider", "removed": true},
            {"tick": 150, "object": 2, "see": "Its bomb took 700 off the plant", "health": 100},
            {"tick": 150, "object": 5, "see": "leaving the ridden bike's debris", "unit": "GLACombatBikeFullDebris"},
        ],
    }));
}

/// Source-derived (PropagandaTowerBehavior): the Overlord's Propaganda Tower upgrade
/// mounts a tower that heals friendly units within 150 by 1% of their maximum health a
/// second, a little every frame (`attemptHealingFromSoleBenefactor`), and makes them
/// ENTHUSIASTIC. A Battlemaster further off gets neither.
#[test]
fn overlord_propaganda_tower_heals_nearby_tanks() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, 1, "ChinaTankOverlord", [1000, 1000, 40.0]],
            [2, 1, "ChinaTankBattleMaster", [1080, 1000, 40.0]],
            [3, 1, "ChinaTankBattleMaster", [1300, 1000, 40.0]],
        ],
        "initial_health": [[2, 50], [3, 50]],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_ChinaOverlordPropagandaTower"}],
        ],
        "expect": [
            {"tick": 100, "object": 2, "see": "The nearby Battlemaster waits at half health", "health": 200},
            {"tick": 1000, "object": 4, "see": "The tower rides the Overlord", "unit": "ChinaTankOverlordPropagandaTower", "inside": 1},
            {"tick": 1000, "object": 2, "see": "The tower healed the nearby tank", "min_health": 293, "max_health": 294, "bonuses": ["ENTHUSIASTIC"]},
            {"tick": 1060, "object": 2, "see": "by 8 (1% of 400) every two seconds", "min_health": 301, "max_health": 302},
            {"tick": 1120, "object": 3, "see": "The far tank is out of its 150 radius", "health": 200, "bonuses": []},
        ],
    }));
}

/// Source-derived (AutoHealBehavior TriggeredBy): Junk Repair from the Black Market
/// makes GLA vehicles such as the Scorpion heal 2 health a second once researched.
#[test]
fn gla_junk_repair_heals_vehicles() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, 1, "GLABlackMarket", [700, 1000, 40.0]],
            [2, 1, "GLATankScorpion", [1100, 1000, 40.0]],
        ],
        "initial_health": [[2, 50]],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_GLAJunkRepair"}],
        ],
        "expect": [
            {"tick": 1700, "object": 2, "see": "Before the research the Scorpion stays at half", "health": 185},
            {"tick": 1830, "object": 2, "see": "Junk Repair heals it", "health": 187},
            {"tick": 1860, "object": 2, "see": "by 2 a second", "health": 189},
        ],
    }));
}

/// Source-derived (GrantUpgradeCreate, evaluateMoraleBonus): the Infantry General's
/// barracks grants Nationalism, and the Fanaticism researched at its Propaganda Center
/// adds FANATICISM to its hordes.
#[test]
fn infantry_general_fanaticism_inflames_hordes() {
    play(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, 1, "Infa_ChinaPropagandaCenter", [700, 700, 40.0]],
            [2, 1, "Infa_ChinaPowerPlant", [700, 1000, 40.0]],
            [3, 1, "Infa_ChinaBarracks", [1000, 700, 40.0]],
            [5, 1, "Infa_ChinaInfantryMiniGunner", [1300, 1300, 40.0]],
            [6, 1, "Infa_ChinaInfantryMiniGunner", [1310, 1300, 40.0]],
            [7, 1, "Infa_ChinaInfantryMiniGunner", [1320, 1300, 40.0]],
            [8, 1, "Infa_ChinaInfantryMiniGunner", [1300, 1310, 40.0]],
            [9, 1, "Infa_ChinaInfantryMiniGunner", [1310, 1310, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_Fanaticism"}],
        ],
        "expect": [
            {"tick": 100, "object": 5, "see": "The barracks' Nationalism already rouses the horde", "bonuses": ["HORDE", "NATIONALISM", "VETERAN"]},
            {"tick": 1900, "object": 5, "see": "Fanaticism adds its own bonus", "bonuses": ["HORDE", "NATIONALISM", "VETERAN", "FANATICISM"], "money": 7000},
        ],
    }));
}

/// Source-derived (StealthUpgrade): the Palace's Camouflage hides idle Rebels; the
/// same Rebel stays in plain sight until the research completes.
#[test]
fn palace_camouflage_hides_rebels() {
    play(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, 1, "GLAPalace", [700, 700, 40.0]],
            [3, 1, "GLAInfantryRebel", [1200, 1200, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_GLACamouflage"}],
        ],
        "expect": [
            {"tick": 1000, "object": 3, "see": "During the research the Rebel is visible", "stealthed": false},
            {"tick": 1900, "object": 3, "see": "Camouflaged, the idle Rebel hides", "stealthed": true, "money": 7000},
        ],
    }));
}

/// Source-derived (WeaponBonusUpgrade, PLAYER_UPGRADE weapon bonus): AP Bullets and
/// Chain Guns add 25% damage. Without them the Rebel does 75 and the Gattling Tank
/// 100.5 to the power plant in the same 300 frames.
#[test]
fn ap_bullets_and_chain_guns_raise_damage_by_a_quarter() {
    for (factory, unit, upgrade, ready, left) in [
        (
            "GLABlackMarket",
            "GLAInfantryRebel",
            "Upgrade_GLAAPBullets",
            1850,
            706.25,
        ),
        (
            "ChinaWarFactory",
            "ChinaTankGattling",
            "Upgrade_ChinaChainGuns",
            1400,
            674.375,
        ),
    ] {
        play(json!({
            "money": [[1, 9000]],
            "objects": [
                [1, 1, factory, [700, 700, 40.0]],
                [2, 1, "ChinaPowerPlant", [700, 1000, 40.0]],
                [3, 1, unit, [1200, 1000, 40.0]],
                [4, 2, "AmericaPowerPlant", [1350, 1000, 40.0]],
            ],
            "messages": [
                [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
                [2, 1, {"type": "queue_upgrade", "upgrade": upgrade}],
                [ready, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
                [ready + 1, 1, {"type": "do_attack_object", "target": 4}],
            ],
            "expect": [
                {"tick": ready + 300, "object": 4, "see": "The upgraded weapon does a quarter more damage", "health": left},
            ],
        }));
    }
}

/// Source-derived (WeaponSetUpgrade, LocomotorSetUpgrade): the Arms Dealer's Scorpion
/// Rocket and the War Factory's TOW Missile add a missile slot, and Nuclear Tanks
/// switch the Battlemaster to its 35-speed locomotor. Without them the Scorpion does
/// 200, the Humvee 240 and the Battlemaster covers 82 units instead of 114.
#[test]
fn weapon_and_locomotor_upgrades_change_vehicles() {
    play(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, 1, "GLAArmsDealer", [700, 700, 40.0]],
            [3, 1, "GLATankScorpion", [1200, 1000, 40.0]],
            [4, 2, "AmericaPowerPlant", [1350, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_GLAScorpionRocket"}],
            [950, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [951, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 1250, "object": 3, "see": "The Scorpion fires its rocket slot", "slot": 1},
            {"tick": 1250, "object": 4, "see": "and its rocket adds 100 damage", "health": 500},
        ],
    }));
    play(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, 1, "AmericaWarFactory", [700, 700, 40.0]],
            [2, 1, "AmericaPowerPlant", [700, 1000, 40.0]],
            [3, 1, "AmericaVehicleHumvee", [1200, 1000, 40.0]],
            [4, 2, "ChinaPowerPlant", [1400, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaTOWMissile"}],
            [950, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [951, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 1250, "object": 4, "see": "TOW missiles join the Humvee's gun", "health": 1110},
        ],
    }));
    play(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, 1, "ChinaNuclearMissileLauncher", [500, 500, 40.0]],
            [2, 1, "ChinaPowerPlant", [700, 1000, 40.0]],
            [5, 1, "ChinaPowerPlant", [500, 1000, 40.0]],
            [3, 1, "ChinaTankBattleMaster", [800, 1300, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_ChinaNuclearTanks"}],
            [1850, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [1851, 1, {"type": "do_move_to", "position": [1800.0, 1300.0, 40.0]}],
        ],
        "expect": [
            {"tick": 1950, "object": 3, "see": "The nuclear Battlemaster is 40% faster", "near": [919.0, 1306.0], "within": 1.0},
        ],
    }));
}

/// Source-derived (KINDOF_POWERED, Player::onPowerBrownOutChange): the Laser General's
/// Crusader draws 1 power and is DISABLED_UNDERPOWERED in a brown-out. It fires only
/// while its player's power suffices; selling the only power plant silences it.
#[test]
fn laser_crusader_stops_firing_without_power() {
    play(json!({
        "objects": [
            [3, 1, "Lazr_AmericaTankCrusader", [1200, 1000, 40.0]],
            [4, 2, "ChinaPowerPlant", [1400, 1000, 40.0]],
            [1, 1, "AmericaPowerPlant", [700, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [2, 1, {"type": "do_attack_object", "target": 4}],
            [300, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [301, 1, {"type": "sell"}],
        ],
        "expect": [
            {"tick": 300, "object": 4, "see": "Powered, the laser Crusader fires", "health": 1100},
            {"tick": 480, "object": 4, "see": "until its sold plant is gone", "health": 860},
            {"tick": 600, "object": 4, "see": "then the browned-out tank stays silent", "health": 860},
            {"tick": 600, "object": 3, "see": "still ordered to attack", "state": "AI_ATTACK_OBJECT", "money": 400},
        ],
    }));
    play(json!({
        "objects": [
            [3, 1, "Lazr_AmericaTankCrusader", [1200, 1000, 40.0]],
            [4, 2, "ChinaPowerPlant", [1400, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [2, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 600, "object": 3, "see": "Without any power plant it never fires", "shots": 0},
            {"tick": 600, "object": 4, "see": "and the target is untouched", "health": 1500},
        ],
    }));
}

/// Source-derived (WeaponBonusUpgrade on TunnelDefenderMissile,
/// Weapon::computeBonus): AP Rockets upgrade the missiles themselves, and a
/// detonation adds the missile's own PLAYER_UPGRADE bonus to its launcher's. The
/// Tunnel Defender does 250 damage instead of 200 in the same 300 frames.
#[test]
fn ap_rockets_strengthen_tunnel_defender_missiles() {
    play(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, 1, "GLABlackMarket", [700, 700, 40.0]],
            [3, 1, "GLAInfantryTunnelDefender", [1200, 1000, 40.0]],
            [4, 2, "AmericaPowerPlant", [1300, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_GLAAPRockets"}],
            [1850, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [1851, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 2150, "object": 4, "see": "AP missiles do a quarter more damage", "health": 550},
        ],
    }));
}

/// Source-derived (MaxHealthUpgrade ADD_CURRENT_HEALTH_TOO, WeaponSetUpgrade,
/// FireWeaponWhenDeadBehavior on ScorpionTankShell): Aircraft Armor adds 40 health to
/// the MiG; Buggy Ammo gives the Rocket Buggy 21 rockets where it fired 12 (567.2
/// left); Toxin Shells poison infantry around the Scorpion's victim. Without them a
/// MiG has 160 and the Rangers keep 112, 174 and 168.
#[test]
fn aircraft_armor_buggy_ammo_and_toxin_shells() {
    play(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, 1, "ChinaAirfield", [700, 700, 40.0]],
            [2, 1, "ChinaPowerPlant", [700, 1100, 40.0]],
            [3, 1, "ChinaJetMIG", [1200, 1300, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_ChinaAircraftArmor"}],
        ],
        "expect": [
            {"tick": 1250, "object": 3, "see": "The armored MiG has 40 more health", "health": 200},
        ],
    }));
    play(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, 1, "GLABlackMarket", [700, 700, 40.0]],
            [3, 1, "GLAVehicleRocketBuggy", [1100, 1000, 40.0]],
            [4, 2, "AmericaPowerPlant", [1350, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_GLABuggyAmmo"}],
            [950, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [951, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 1250, "object": 3, "see": "The Rocket Buggy fires its bigger clip", "shots": 21},
            {"tick": 1250, "object": 4, "see": "and does more damage", "min_health": 507.0, "max_health": 508.0},
        ],
    }));
    play(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, 1, "GLAPalace", [700, 700, 40.0]],
            [3, 1, "GLATankScorpion", [1100, 1000, 40.0]],
            [4, 2, "AmericaInfantryRanger", [1250, 1000, 40.0]],
            [5, 2, "AmericaInfantryRanger", [1262, 1012, 40.0]],
            [6, 2, "AmericaInfantryRanger", [1262, 988, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_GLAToxinShells"}],
            [950, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [951, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 1050, "object": 4, "see": "The poisoned target is dead", "removed": true},
            {"tick": 1050, "object": 5, "see": "and its neighbours are poisoned", "health": 74},
            {"tick": 1050, "object": 6, "see": "on both sides", "health": 72},
        ],
    }));
}

/// Source-derived (FireWeaponWhenDeadBehavior ConflictsWith): the Nuke General's
/// Battlemasters blow up as Nuke_NuclearTankDeathWeapon, hurting their own plant for
/// 110; Isotope Stability from the Propaganda Center removes the blast.
#[test]
fn isotope_stability_defuses_nuclear_battlemasters() {
    for (upgrade, left) in [(false, 1390), (true, 1500)] {
        let mut messages = vec![
            json!([1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}]),
            json!([1850, 1, {"type": "create_selected_group", "new_group": true, "objects": [5]}]),
            json!([1851, 1, {"type": "do_force_attack_object", "target": 3}]),
        ];
        if upgrade {
            messages.insert(1, json!([2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_ChinaIsotopeStability"}]));
        }
        play(json!({
            "money": [[1, 9000]],
            "objects": [
                [1, 1, "Nuke_ChinaPropagandaCenter", [700, 700, 40.0]],
                [2, 1, "ChinaPowerPlant", [700, 1100, 40.0]],
                [3, 1, "Nuke_ChinaTankBattleMaster", [1200, 1000, 40.0]],
                [5, 1, "Nuke_ChinaTankBattleMaster", [1350, 1000, 40.0]],
                [6, 1, "ChinaPowerPlant", [1200, 1090, 40.0]],
            ],
            "initial_health": [[3, 5]],
            "messages": messages,
            "expect": [
                {"tick": 2100, "object": 3, "see": "The damaged Battlemaster is shot dead", "removed": true},
                {"tick": 2100, "object": 6, "see": "its death blast depends on Isotope Stability", "health": left},
            ],
        }));
    }
}

/// Source-derived (ExperienceScalarUpgrade AddXPScalar 1.0,
/// ExperienceTracker::addExperiencePoints): Advanced Training doubles the experience
/// a Crusader gains for a kill, 200 instead of 100, enough to make it a Veteran.
#[test]
fn advanced_training_doubles_kill_experience() {
    play(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, 1, "AmericaStrategyCenter", [700, 700, 40.0]],
            [2, 1, "AmericaPowerPlant", [700, 1100, 40.0]],
            [3, 1, "AmericaTankCrusader", [1200, 1000, 40.0]],
            [4, 2, "ChinaTankBattleMaster", [1650, 1000, 40.0]],
        ],
        "initial_health": [[4, 10]],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaAdvancedTraining"}],
            [2500, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [2501, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 3300, "object": 4, "see": "The Battlemaster is destroyed", "removed": true},
            {"tick": 3300, "object": 3, "see": "and the trained Crusader is a Veteran", "level": 1, "health": 576, "money": 7500},
        ],
    }));
}

/// Source-derived (WeaponSetUpgrade on the Angry Mob members): Arm the Mob from the
/// Palace swaps the pistol and rock throwers to their PLAYER_UPGRADE weapon slot; the
/// Molotov throwers keep theirs. Unarmed, every member fires slot 0.
#[test]
fn arm_the_mob_gives_rioters_their_upgraded_weapons() {
    play(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, 1, "GLAPalace", [700, 700, 40.0]],
            [3, 1, "GLAInfantryAngryMobNexus", [1200, 1000, 40.0]],
            [4, 2, "AmericaPowerPlant", [1400, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_GLAArmTheMob"}],
            [1900, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [1901, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 2200, "object": 4, "see": "The mob burns the plant down", "removed": true},
            {"tick": 2200, "object": 5, "see": "the armed pistol rioter fired his upgraded slot", "unit": "GLAInfantryAngryMobPistol01", "slot": 1},
            {"tick": 2200, "object": 6, "see": "so did the rock thrower", "unit": "GLAInfantryAngryMobRock02", "slot": 1},
            {"tick": 2200, "object": 10, "see": "while the Molotov thrower keeps his bottles", "unit": "GLAInfantryAngryMobMolotov02", "slot": 0, "money": 8000},
        ],
    }));
}

/// Source-derived (WeaponSetUpgrade on Tank_ChinaTankBattleMaster): the Tank General's
/// Autoloader arms the Battlemaster with Tank_BattleMasterTankGun. It fires 13 shells
/// in 300 frames (528 damage) where the plain gun fires 6 (396).
#[test]
fn autoloader_speeds_up_battlemaster_fire() {
    play(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, 1, "Tank_ChinaPropagandaCenter", [700, 700, 40.0]],
            [2, 1, "ChinaPowerPlant", [700, 1100, 40.0]],
            [3, 1, "Tank_ChinaTankBattleMaster", [1200, 1000, 40.0]],
            [4, 2, "AmericaWarFactory", [1400, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Tank_Upgrade_ChinaTankAutoLoader"}],
            [1850, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [1851, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 2150, "object": 3, "see": "The autoloaded Battlemaster fired 13 shells", "shots": 13},
            {"tick": 2150, "object": 4, "see": "doing 528 damage", "health": 1472},
        ],
    }));
}

/// Source-derived (WeaponSetUpgrade on Chem_GLAInfantryTunnelDefender): the Toxin
/// General's Anthrax Gamma swaps the Tunnel Defender to
/// Chem_TunnelDefenderRocketWeaponGamma, 52 a rocket instead of Beta's 40: 260 to a
/// power plant in 300 frames where the Beta rockets do 200.
#[test]
fn anthrax_gamma_upgrades_toxin_tunnel_defenders() {
    play(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, 1, "Chem_GLAPalace", [700, 700, 40.0]],
            [3, 1, "Chem_GLAInfantryTunnelDefender", [1200, 1000, 40.0]],
            [4, 2, "AmericaPowerPlant", [1300, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Chem_Upgrade_GLAAnthraxGamma"}],
            [1850, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [1851, 1, {"type": "do_attack_object", "target": 4}],
        ],
        "expect": [
            {"tick": 2150, "object": 3, "see": "The defender fired ten Gamma rockets", "shots": 10, "money": 7500},
            {"tick": 2150, "object": 4, "see": "five hit for 52 each", "health": 540},
        ],
    }));
}

/// Source-derived (PropagandaTowerBehavior AffectsSelf on Tank_ChinaTankEmperor,
/// attemptHealingFromSoleBenefactor): the Tank General's Emperor carries its own
/// propaganda tower. Every frame it heals itself and allied tanks within 150 by 1% of
/// their maximum health a second and makes them ENTHUSIASTIC; a tank farther away
/// gets nothing.
#[test]
fn emperor_overlord_heals_itself_and_nearby_tanks() {
    play(json!({
        "objects": [
            [1, 1, "Tank_ChinaTankEmperor", [1000, 1000, 40.0]],
            [2, 1, "ChinaTankBattleMaster", [1080, 1000, 40.0]],
            [3, 1, "ChinaTankBattleMaster", [1500, 1000, 40.0]],
        ],
        "initial_health": [[1, 50], [2, 50], [3, 50]],
        "expect": [
            {"tick": 160, "object": 1, "see": "The Emperor heals itself", "min_health": 586.0, "max_health": 587.0, "bonuses": ["ENTHUSIASTIC", "VETERAN"]},
            {"tick": 400, "object": 1, "see": "by 11 a second", "min_health": 674.0, "max_health": 675.0},
            {"tick": 160, "object": 2, "see": "and the Battlemaster beside it", "min_health": 213.0, "max_health": 214.0, "bonuses": ["ENTHUSIASTIC"]},
            {"tick": 400, "object": 2, "see": "by 4 a second", "min_health": 245.0, "max_health": 246.0},
            {"tick": 400, "object": 3, "see": "The far Battlemaster is out of its reach", "health": 200, "bonuses": []},
        ],
    }));
}

/// Source-derived (Lazr_PaladinTankGun, LaserName Lazr_PaladinLaserBeam): the Laser
/// General's Paladin hits at once with a 70-damage beam every second and wins a duel
/// with a Battlemaster, taking two of its shells.
#[test]
fn laser_paladin_beams_a_battlemaster() {
    play(json!({
        "objects": [
            [1, 1, "Lazr_AmericaTankPaladin", [1000, 1000, 40.0]],
            [2, 2, "ChinaTankBattleMaster", [1120, 1000, 40.0]],
            [3, 1, "AmericaPowerPlant", [600, 600, 40.0]],
        ],
        "expect": [
            {"tick": 100, "object": 1, "see": "The Paladin fired four beams", "shots": 4},
            {"tick": 100, "object": 2, "see": "of 70 damage each", "health": 120},
            {"tick": 400, "object": 2, "see": "and destroyed the Battlemaster", "removed": true},
            {"tick": 400, "object": 1, "see": "after two of its shells", "health": 380, "state": "AI_IDLE"},
        ],
    }));
}

/// Source-derived (MaxHealthUpgrade AddMaxHealth 25 ADD_CURRENT_HEALTH_TOO): the
/// Air Force General's Drone Armor gives his Scout Drone 125 health instead of 100.
#[test]
fn drone_armor_toughens_air_force_drones() {
    play(json!({
        "money": [[1, 9000]],
        "objects": [
            [1, 1, "AirF_AmericaStrategyCenter", [700, 700, 40.0]],
            [2, 1, "AmericaPowerPlant", [700, 1100, 40.0]],
            [3, 1, "AirF_AmericaVehicleScoutDrone", [1200, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaDroneArmor"}],
        ],
        "expect": [
            {"tick": 100, "object": 3, "see": "The plain Scout Drone has 100 health", "health": 100},
            {"tick": 1300, "object": 3, "see": "Drone Armor adds 25", "health": 125},
        ],
    }));
}

/// Object::calculateHeightAboveTerrain measures from the object's layer: a Ranger
/// (id 1) killed by Rocket Buggy rockets on Winding River's KandaharBridge deck is
/// flung, lands on the deck rather than waiting for the riverbed below, bounces, and is
/// removed when its timers run out instead of flailing there forever.
#[test]
fn ranger_flung_on_a_bridge_lands_on_its_deck() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "terrain": {"map": "maps/winding river/winding river.map", "active_boundary": 0},
        "objects": [
            [1, 1, "AmericaInfantryRanger", [2060.0, 485.0, 60.0]],
            [2, 2, "GLAVehicleRocketBuggy", [2200.0, 485.0, 60.0]],
        ],
        "messages": [
            [1, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 2, {"type": "do_attack_object", "target": 1}],
        ],
        "expect": [
            {"tick": 1000, "object": 1, "see": "It died, landed on the deck and bounced", "dead": true, "min_altitude": 40, "flags": ["EXPLODED_BOUNCING"]},
            {"tick": 1300, "object": 1, "see": "It is removed after its timers run out", "removed": true},
        ],
    }));
}
