//! Stock special abilities: charges, hacks, disguise and capture.
//! Skips without the local game data.
use crate::common::{play, play_fx};
use serde_json::json;

/// A Tank Hunter sticks TNT on a power plant, Colonel Burton plants a remote charge and
/// sets it off, a second Burton's timed charge blows a barracks, and a Rebel's booby trap
/// kills the Ranger trying to capture the stash. The booby trap plays its
/// GeometryBasedDamageFX once, with the stash's bounding circle added to the
/// BoobyTrapDetonationWeapon's secondary radius as the particles' callers radius.
#[test]
fn charges() {
    if crate::common::vfs().is_none() {
        return;
    }
    let fx = play_fx(json!({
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
    let booby: Vec<f32> = fx
        .iter()
        .filter(|f| f.2 == "FX_BoobyTrapExplosion")
        .map(|f| f.3)
        .collect();
    assert!(booby.len() == 1 && booby[0] > 30.0, "{booby:?}");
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
            {"tick": 250, "object": 3, "see": "The charge is planted; he flees and may detonate it", "state": "AI_MOVE_TO", "near": [1398.0, 1001.0], "button": [detonate, "Ready"]},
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
            [2, 2, "AmericaPowerPlant", [1000, 1300, 18.125]],
            [3, 1, "GLAInfantrySaboteur", [1600, 1000, 40.0]],
            [4, 2, "AmericaSupplyCenter", [1600, 1350, 40.0]],
            [5, 1, "GLAInfantrySaboteur", [1800, 1000, 63.0]],
            [6, 2, "AmericaBarracks", [1800, 1300, 60.0]],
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
            {"tick": 900, "object": 6, "see": "at the barracks", "damaged": true},
            {"tick": 900, "object": 4, "see": "The Crusader destroyed the stolen Humvee", "removed": true},
            {"tick": 900, "object": 3, "see": "The Hijacker stepped out", "inside": 0},
        ],
        "allowed_boundaries": [],
    }));
}

/// TransportContain::onCapture: when Jarmen Kell snipes the driver of a Humvee carrying
/// two Rangers, the now unmanned and neutral Humvee puts its Rangers out at once (so
/// the last one out cannot recapture it); they stay American.
#[test]
fn sniped_transport_puts_its_riders_out() {
    play(json!({
        "objects": [
            [1, 1, "GLAInfantryJarmenKell", [200, 700, 40.0]],
            [2, 2, "AmericaVehicleHumvee", [770, 700, 40.0]],
            [3, 2, "AmericaInfantryRanger", [810, 740, 40.0]],
            [4, 2, "AmericaInfantryRanger", [810, 660, 40.0]],
        ],
        "messages": [
            [1, 2, {"type": "create_selected_group", "new_group": true, "objects": [3, 4]}],
            [2, 2, {"type": "enter", "target": 2}],
            [120, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [121, 1, {"type": "do_weapon_at_object", "slot": 1, "target": 2, "max_shots": 1}],
        ],
        "expect": [
            {"tick": 110, "object": 3, "see": "The Rangers boarded the Humvee", "inside": 2},
            {"tick": 600, "object": 2, "see": "Kell sniped its driver", "player": 1000},
            {"tick": 600, "object": 3, "see": "and its Rangers were put out", "inside": 0},
            {"tick": 600, "object": 4, "see": "both of them", "inside": 0},
            {"tick": 600, "object": 4, "see": "still American", "player": 2},
        ],
        "allowed_boundaries": [],
    }));
}

/// An Angry Mob's nexus spawns its ten members; they follow it (MobMemberSlavedUpdate
/// catches up to the nexus) and, told to attack, take the order on and kill an enemy
/// Ranger. The nexus's health is the members' share of ten whole members.
#[test]
fn gla_angry_mob_follows_and_attacks() {
    play(json!({
        "objects": [
            [1, 1, "GLAInfantryAngryMobNexus", [1000, 1000, 40.0]],
            [2, 2, "AmericaInfantryRanger", [1450, 1100, 40.0]],
        ],
        "messages": [
            [100, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [101, 1, {"type": "do_move_to", "position": [1250, 1000, 40.0]}],
            [700, 1, {"type": "do_attack_object", "target": 2}],
        ],
        "expect": [
            {"tick": 99, "object": 3, "see": "A member stands by the nexus", "unit": "GLAInfantryAngryMobPistol01", "near": [1000, 1000], "within": 40},
            {"tick": 650, "object": 3, "see": "It followed the nexus", "near": [1250, 1000], "within": 60},
            {"tick": 1000, "object": 1, "see": "The nexus's health fell with two lost members", "health": 90999.09},
            {"tick": 1600, "object": 2, "see": "The mob killed the Ranger", "removed": true},
        ],
        "allowed_boundaries": [],
    }));
}

/// With Cash Bounty 1 bought, each Ranger the GLA Rebels kill pays 5% of its $225 cost,
/// rounded up (`Player::doBountyForKill`), and the player keeps the highest bounty of
/// its Command Center's CashBountyPower modules whose sciences it has.
#[test]
fn gla_cash_bounty() {
    play(json!({
        "skirmish": {"money": 0, "players": [
            {"player": 1, "template": "FactionGLA", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "GLACommandCenter", [700, 700, 40.0]],
            [901, 1, "GLAInfantryRebel", [1000, 1000, 40.0]],
            [902, 1, "GLAInfantryRebel", [1010, 1000, 40.0]],
            [903, 1, "GLAInfantryRebel", [1020, 1000, 40.0]],
            [904, 2, "AmericaInfantryRanger", [1010, 1100, 40.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [{
            "name": "Promote", "active": true, "one_shot": true, "easy": true,
            "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
            "conditions": [[{"type": "true"}]],
            "actions": [{"type": "set_rank_level", "player": "<This Player>", "level": 3}],
            "false_actions": [],
        }], "groups": []}],
        "messages": [
            [5, 1, {"type": "purchase_science", "science": "SCIENCE_CashBounty1"}],
        ],
        "expect": [
            {"tick": 600, "object": 904, "see": "The Ranger is dead", "removed": true},
            {"tick": 600, "object": 901, "see": "The kill paid 5% of $225, rounded up", "money": 12},
        ],
        "allowed_boundaries": [],
    }));
}

/// A proximity-fused demo trap blows up under a Ranger walking past it. One switched to
/// its manual slot lets another Ranger pass, then goes off when ordered to detonate
/// (DemoTrapUpdate's weapon slots are its modes).
#[test]
fn gla_demo_traps() {
    play(json!({
        "objects": [
            [1, 1, "Demo_GLADemoTrap", [1200, 1000, 40.0]],
            [2, 2, "AmericaInfantryRanger", [1200, 800, 40.0]],
            [3, 1, "Demo_GLADemoTrap", [1600, 1000, 40.0]],
            [4, 2, "AmericaInfantryRanger", [1600, 800, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [2, 1, {"type": "switch_weapons", "slot": 2}],
            [3, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [4, 2, {"type": "do_move_to", "position": [1200, 1200, 40.0]}],
            [5, 2, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [6, 2, {"type": "do_move_to", "position": [1600, 1200, 40.0]}],
            [400, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [401, 1, {"type": "switch_weapons", "slot": 0}],
        ],
        "expect": [
            {"tick": 399, "object": 1, "see": "The proximity trap went off", "removed": true},
            {"tick": 399, "object": 2, "see": "under the first Ranger", "dead": true},
            {"tick": 399, "object": 3, "see": "The manual trap waits", "dead": false},
            {"tick": 399, "object": 4, "see": "and the second Ranger walks past it", "dead": false, "health": 180},
            {"tick": 410, "object": 3, "see": "Ordered to detonate, it went off", "dead": true},
        ],
        "allowed_boundaries": [],
    }));
}

/// A demo trap's blast carries a shockwave (ShockWaveAmount, ShockWaveRadius,
/// ShockWaveTaperOff): an Overlord that survives it is lifted, shoved away from the
/// trap and spun before it settles (Object::attemptDamage, PhysicsBehavior::applyShock
/// and applyRandomRotation).
#[test]
fn gla_demo_trap_shockwave_throws_a_tank() {
    play(json!({
        "objects": [
            [1, 1, "Demo_GLADemoTrap", [1000, 1000, 40.0]],
            [2, 2, "ChinaTankOverlord", [1040, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "switch_weapons", "slot": 2}],
            [5, 1, {"type": "switch_weapons", "slot": 0}],
        ],
        "expect": [
            {"tick": 35, "object": 2, "see": "The Overlord waits by the trap", "near": [1045, 1005], "within": 0.5, "facing": 0, "health": 1100},
            {"tick": 41, "object": 2, "see": "The blast lifts it", "min_altitude": 0.5, "health": 400},
            {"tick": 77, "object": 2, "see": "and it lands shoved away and turned", "near": [1051, 1006], "altitude": 0, "facing": 306},
        ],
        "allowed_boundaries": [],
    }));
}

/// The Toxin Tractor contaminates the ground: once its spray stops, a poison field
/// stays for ten seconds per second of spraying (FireOCLAfterWeaponCooldownUpdate).
#[test]
fn gla_toxin_tractor_leaves_a_poison_field() {
    play(json!({
        "objects": [
            [1, 1, "GLAVehicleToxinTruck", [1000, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_weapon_at_location", "slot": 1, "position": [1010.0, 1000.0, 40.0], "max_shots": 2147483647}],
            [90, 1, {"type": "do_stop"}],
        ],
        "expect": [
            {"tick": 89, "object": 1, "see": "The tractor sprays the ground", "slot": 1, "shots": 15},
            {"tick": 94, "object": 17, "see": "Until its spray lapses there is no field", "removed": true},
            {"tick": 96, "object": 17, "see": "then one forms under the tractor", "unit": "PoisonFieldMedium", "near": [1005, 1005], "within": 2},
            {"tick": 990, "object": 17, "see": "Three seconds of spraying leave it for thirty", "unit": "PoisonFieldMedium"},
            {"tick": 1000, "object": 17, "see": "and then it is gone", "removed": true},
        ],
        "allowed_boundaries": [],
    }));
}

/// The Stinger Site's soldiers stand on its SpawnPoint bones and stay there
/// (SpawnPointProductionExitUpdate) instead of walking out of it.
#[test]
fn gla_stinger_site_soldiers_stand_on_their_spawn_points() {
    play(json!({
        "objects": [
            [1, 1, "GLAStingerSite", [1000, 1000, 40.0]],
        ],
        "expect": [
            {"tick": 30, "object": 2, "see": "One soldier stands on SpawnPoint01", "unit": "GLAInfantryStingerSoldier", "near": [1014, 1007], "within": 1},
            {"tick": 30, "object": 3, "see": "one on SpawnPoint02", "unit": "GLAInfantryStingerSoldier", "near": [985, 1000], "within": 1},
            {"tick": 30, "object": 4, "see": "and one on SpawnPoint03", "unit": "GLAInfantryStingerSoldier", "near": [1007, 985], "within": 1},
            {"tick": 300, "object": 2, "see": "and they stay put", "state": "AI_IDLE", "near": [1014, 1007], "within": 1},
        ],
        "allowed_boundaries": [],
    }));
}

/// The Toxin General's Stinger Site has no ProductionUpdate, yet SpawnBehavior still
/// exits its soldiers by getObjectExitInterface: its SpawnPointProductionExitUpdate holds
/// them on the bones like the ordinary site's.
#[test]
fn toxin_stinger_site_soldiers_stand_on_their_spawn_points() {
    play(json!({
        "objects": [
            [1, 1, "Chem_GLAStingerSite", [1000, 1000, 40.0]],
        ],
        "expect": [
            {"tick": 30, "object": 2, "see": "One soldier stands on SpawnPoint01", "unit": "Chem_GLAInfantryStingerSoldier", "near": [1014, 1007], "within": 1},
            {"tick": 300, "object": 2, "see": "and stays put", "state": "AI_IDLE", "near": [1014, 1007], "within": 1},
        ],
        "allowed_boundaries": [],
    }));
}

/// Camo Netting on a Stinger Site gives its current soldiers CAN_STEALTH too
/// (StealthUpgrade's giveSlavesStealthUpgrade), and the site hides only while every
/// soldier may (SpawnBehavior::areAllSlavesStealthed).
#[test]
fn gla_camo_netting_stealths_the_stinger_site_soldiers() {
    play(json!({
        "money": [[1, 5000]],
        "objects": [
            [1, 1, "GLAStingerSite", [1000, 1000, 40.0]],
        ],
        "messages": [
            [40, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [41, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_GLACamoNetting"}],
        ],
        "expect": [
            {"tick": 40, "object": 2, "see": "Without netting the soldiers stand in the open", "unit": "GLAInfantryStingerSoldier", "stealthed": false},
            {"tick": 40, "object": 1, "see": "and so does the site", "stealthed": false},
            {"tick": 600, "object": 1, "see": "Netted, the site hides", "stealthed": true},
            {"tick": 600, "object": 2, "see": "and each soldier hides with it", "stealthed": true},
            {"tick": 600, "object": 4, "see": "all three of them", "stealthed": true},
        ],
        "allowed_boundaries": [],
    }));
}

/// A Battle Bus "killed" the first time is thrown into the air with its passengers
/// hurt, lands as a held hulk with its second life's health, and dies once it has
/// been empty for a second (BattleBusSlowDeathBehavior through UndeadBody). Its riders
/// move to the hulk model's fire points (OpenContain::monitorConditionChanges).
#[test]
fn gla_battle_bus_second_life() {
    play(json!({
        "objects": [
            [1, 1, "GLAVehicleBattleBus", [1000, 1000, 40.0]],
            [2, 1, "GLAInfantryRebel", [1000, 960, 40.0]],
            [3, 1, "GLAInfantryRebel", [1010, 960, 40.0]],
            [4, 2, "AmericaTankCrusader", [1300, 1000, 40.0]],
            [5, 2, "AmericaTankCrusader", [1300, 1040, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2, 3]}],
            [2, 1, {"type": "enter", "target": 1}],
            [60, 2, {"type": "create_selected_group", "new_group": true, "objects": [4, 5]}],
            [61, 2, {"type": "do_attack_object", "target": 1}],
            [410, 2, {"type": "do_move_to", "position": [2200, 1000, 40.0]}],
            [520, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [521, 1, {"type": "do_move_to", "position": [800, 1000, 40.0]}],
            [600, 1, {"type": "evacuate"}],
        ],
        "expect": [
            {"tick": 300, "object": 3, "see": "A rider sits at the bus's roof fire point", "altitude": 12.2},
            {"tick": 405, "object": 1, "see": "The bus is down to its last hit points", "max_health": 50, "near": [1000, 1000], "within": 1},
            {"tick": 420, "object": 1, "see": "then flies up on its second life", "health": 650, "min_altitude": 5},
            {"tick": 420, "object": 2, "see": "and its passengers lost half their health", "health": 60, "inside": 1},
            {"tick": 480, "object": 1, "see": "It lands, taking a little fall damage", "min_health": 600, "max_health": 649, "altitude": 0},
            {"tick": 590, "object": 1, "see": "The hulk is held where it landed", "near": [1000, 1000], "within": 1, "dead": false},
            {"tick": 590, "object": 2, "see": "Its riders sit lower, at the SECOND_LIFE bunker model's fire points", "max_altitude": 10},
            {"tick": 590, "object": 3, "see": "both of them", "max_altitude": 10},
            {"tick": 654, "object": 1, "see": "Empty, it holds out briefly", "dead": false},
            {"tick": 660, "object": 1, "see": "then dies", "dead": true},
        ],
        "allowed_boundaries": [],
    }));
}

/// Technicals kill a Humvee; its CreateCrateDie leaves a salvage crate for the GLA
/// salvagers, and the Technical that drives over it gets the first weapon upgrade
/// (SalvageCrateCollide's WeaponChance 100%).
#[test]
fn gla_salvage_crates() {
    play(json!({
        "skirmish": {"money": 0, "players": [
            {"player": 1, "template": "FactionGLA", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [901, 1, "GLAVehicleTechnical", [1000, 1000, 40.0]],
            [902, 1, "GLAVehicleTechnical", [1030, 1000, 40.0]],
            [903, 1, "GLAVehicleTechnical", [970, 1000, 40.0]],
            [904, 2, "AmericaVehicleHumvee", [1000, 1080, 40.0]],
        ],
        "messages": [
            [210, 1, {"type": "create_selected_group", "new_group": true, "objects": [903]}],
            [211, 1, {"type": "do_move_to", "position": [1001, 1071, 40.0]}],
        ],
        "expect": [
            {"tick": 200, "object": 909, "see": "The Humvee is a dead hull", "unit": "AmericaVehicleHumveeDeadHull", "dead": true},
            {"tick": 200, "object": 910, "see": "and a salvage crate lies beside it", "unit": "SalvageCrate", "near": [1001, 1071]},
            {"tick": 200, "object": 903, "see": "The third Technical is not upgraded yet", "weapon_sets": []},
            {"tick": 400, "object": 910, "see": "It drove over the crate", "removed": true},
            {"tick": 400, "object": 903, "see": "and took the first weapon upgrade", "weapon_sets": ["WEAPONSET_CRATEUPGRADE_ONE"]},
        ],
        "allowed_boundaries": [],
    }));
}

/// A Humvee drives over a 2FreeCrusadersCrate: UnitCrateCollide gives its player two
/// Crusaders within 20 of it, facing as it does, and the crate is spent.
#[test]
fn unit_crate_gives_free_crusaders() {
    play(json!({
        "skirmish": {"money": 0, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [901, 1, "AmericaVehicleHumvee", [1000, 1000, 40.0]],
            [902, 1, "2FreeCrusadersCrate", [1060, 1000, 40.0]],
        ],
        "messages": [
            [5, 1, {"type": "create_selected_group", "new_group": true, "objects": [901]}],
            [6, 1, {"type": "do_move_to", "position": [1100, 1000, 40.0]}],
        ],
        "expect": [
            {"tick": 150, "object": 902, "see": "The Humvee picked up the crate", "removed": true},
            {"tick": 150, "object": 907, "see": "A free Crusader stands near it", "unit": "AmericaTankCrusader", "player": 1, "near": [1060, 1000], "within": 40},
            {"tick": 150, "object": 908, "see": "and another", "unit": "AmericaTankCrusader", "player": 1, "near": [1060, 1000], "within": 40},
        ],
        "allowed_boundaries": [],
    }));
}

/// The battleship's bombardment (FireWeaponPower), ready after its 25 s ReloadTime,
/// reloads its guns and shells the spot, at most MaxShotsToFire (3) volleys, then
/// stops. Its turrets are linked (TurretsLinked), so each volley fires both the
/// PRIMARY and SECONDARY guns.
#[test]
fn battleship_bombardment_fires_three_shots() {
    play(json!({
        "skirmish": {"money": 0, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [901, 1, "AmericaVehicleBattleShip", [1000, 1000, 40.0]],
        ],
        "messages": [
            [760, 1, {"type": "do_special_power_at_location", "power": "SpecialPowerBattleshipBombardment", "position": [1300.0, 1000.0, 40.0], "angle": 0.0, "source": 901}],
        ],
        "expect": [
            {"tick": 759, "object": 901, "see": "The battleship waits out its 25 s reload", "shots": 0},
            {"tick": 1100, "object": 901, "see": "It fired three volleys of two shells at the spot", "shots": 6, "state": "AI_IDLE"},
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
            [5, 1, "ChinaInfantryBlackLotus", [1850, 1000, 60.0]],
            [6, 2, "AmericaVehicleHumvee", [1850, 1250, 60.0]],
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

/// A Black Lotus walks up unseen (InnateStealth) but shows herself while she hacks the
/// supply center (StealthForbiddenConditions USING_ABILITY: OBJECT_STATUS_IS_USING_ABILITY
/// from the SpecialAbilityUpdate's preparation on), then hides again StealthDelay later.
#[test]
fn black_lotus_shows_herself_while_hacking() {
    play(json!({
        "money": [[1, 0], [2, 3000]],
        "objects": [
            [1, 1, "ChinaInfantryBlackLotus", [1600, 1000, 40.0]],
            [2, 2, "AmericaSupplyCenter", [1600, 1350, 40.0]],
        ],
        "messages": [
            [100, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [101, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityBlackLotusStealCashHack", "target": 2, "source": null}],
        ],
        "expect": [
            {"tick": 250, "object": 1, "see": "She walks up to the supply center unseen", "state": "AI_MOVE_TO", "stealthed": true},
            {"tick": 400, "object": 1, "see": "Unpacking, she is still hidden", "state": "AI_BUSY", "stealthed": true},
            {"tick": 550, "object": 1, "see": "Hacking the supply center shows her", "stealthed": false},
            {"tick": 700, "object": 1, "see": "She stole $1000 and packs up, still visible", "money": 1000, "stealthed": false},
            {"tick": 880, "object": 1, "see": "Done, she stays visible for the StealthDelay", "state": "AI_IDLE", "stealthed": false},
            {"tick": 920, "object": 1, "see": "and then hides again", "stealthed": true},
        ],
    }));
}

/// A friendly tank driving through a hacking Hacker asks him to step aside: he packs up
/// first (HackInternetAIUpdate::aiDoCommand holds AICMD_MOVE_AWAY_FROM_UNIT), then
/// walks off the tank's path, and the tank gets through.
#[test]
fn hacking_hacker_packs_up_to_let_a_tank_pass() {
    play(json!({
        "objects": [
            [1, 1, "ChinaInfantryHacker", [1250, 1080, 40.0]],
            [2, 1, "ChinaTankBattleMaster", [800, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [2, 1, {"type": "do_move_to", "position": [1450.0, 1000.0, 40.0]}],
            [40, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [41, 1, {"type": "do_move_to", "position": [1250.0, 1000.0, 40.0]}],
            [170, 1, {"type": "internet_hack"}],
        ],
        "expect": [
            {"tick": 500, "object": 2, "see": "The tank is held up by the hacking Hacker", "near": [1219.0, 1011.0], "within": 10.0},
            {"tick": 600, "object": 1, "see": "Asked to step aside, the Hacker is still packing his laptop", "near": [1251.0, 1011.0], "within": 1.0},
            {"tick": 800, "object": 1, "see": "Packed up, he stepped off the tank's path", "near": [1250.0, 1040.0], "within": 10.0},
            {"tick": 1200, "object": 2, "see": "The tank got through", "near": [1450.0, 1000.0], "within": 20.0},
        ],
    }));
}

/// A Hacker unpacks his laptop in the field and earns $5 every two seconds; told to move,
/// he packs up first.
#[test]
fn china_internet_hack() {
    let mut heard = std::collections::BTreeMap::<&str, usize>::new();
    crate::common::play_observing(
        json!({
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
        }),
        |_, notices, _| {
            for n in notices {
                if let rgenerals_sim::objects::Notice::Sound {
                    source:
                        rgenerals_sim::objects::SoundSource::PerUnit(name @ ("UnitUnpack" | "UnitPack")),
                    ..
                } = n
                {
                    *heard.entry(name).or_default() += 1;
                }
            }
        },
    );
    if crate::common::vfs().is_some() {
        assert_eq!(
            heard,
            std::collections::BTreeMap::from([("UnitPack", 1), ("UnitUnpack", 2)])
        );
    }
}

/// A GLA Bomb Truck disguises itself as an enemy Humvee, drives past another Humvee that
/// does not shoot it, and is revealed only when it reaches the power plant it blows up.
#[test]
fn bomb_truck_disguise() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "GLAVehicleBombTruck", [1150, 800, 40.0]],
            [2, 2, "AmericaVehicleHumvee", [1330, 800, 40.0]],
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

/// WeaponSet::getAbleToAttackSpecificObject: stealth never shields a disguised
/// (OBJECT_STATUS_DISGUISED) disguiser from a force attack, so a player who suspects the
/// Humvee look-alike force-fires on it with a Crusader and destroys the Bomb Truck,
/// which AIAttackApproachTargetState keeps approaching though it is undetected.
#[test]
fn force_attack_destroys_a_disguised_bomb_truck() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "GLAVehicleBombTruck", [1150, 800, 40.0]],
            [2, 2, "AmericaVehicleHumvee", [1330, 800, 40.0]],
            [5, 2, "AmericaTankCrusader", [1150, 1100, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [100, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityDisguiseAsVehicle", "target": 2, "source": null}],
            [200, 2, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [201, 2, {"type": "do_force_attack_object", "target": 1}],
        ],
        "expect": [
            {"tick": 199, "object": 1, "see": "The truck passes for a Humvee", "disguised_as": "AmericaVehicleHumvee", "health": 220.0},
            {"tick": 600, "object": 5, "see": "The Crusader fires on it", "min_shots": 1},
            {"tick": 600, "object": 1, "see": "and destroys the truck", "removed": true},
        ],
    }));
}

/// An undetected Bomb Truck's disguise shields it only from players that are not the
/// disguise owner's enemies (getAbleToAttackSpecificObject's disguiser exception): a
/// China Battlemaster, enemy of the USA, opens fire on a truck passing for a USA
/// Humvee while the USA Humvee beside it holds fire.
#[test]
fn a_disguise_does_not_fool_the_disguise_owners_enemies() {
    play(json!({
        "money": [[1, 0], [2, 0], [3, 0]],
        "objects": [
            [1, 1, "GLAVehicleBombTruck", [1150, 800, 40.0]],
            [2, 2, "AmericaVehicleHumvee", [1330, 800, 40.0]],
            [4, 2, "AmericaVehicleHumvee", [1150, 1000, 40.0]],
            [5, 3, "ChinaTankBattleMaster", [1150, 1600, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [100, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityDisguiseAsVehicle", "target": 2, "source": null}],
            [200, 1, {"type": "do_move_to", "position": [1150.0, 1480.0, 0.0]}],
        ],
        "expect": [
            {"tick": 199, "object": 1, "see": "The truck passes for a Humvee", "disguised_as": "AmericaVehicleHumvee", "health": 220.0},
            {"tick": 700, "object": 5, "see": "The Battlemaster fires on it", "min_shots": 1},
            {"tick": 700, "object": 4, "see": "while the USA Humvee it passed holds fire", "shots": 0},
        ],
    }));
}

/// StealthUpdate's disguise transition: the truck swaps to the Humvee model (with
/// FX_BombTruckDisguise) halfway through its 2-second DisguiseTransitionTime. Within
/// RevealDistanceFromTarget of the plant it attacks, markAsDetected restarts the
/// reveal transition every frame, so it keeps the Humvee look until it blows up and
/// FX_BombTruckDisguiseReveal never plays.
#[test]
fn bomb_truck_keeps_its_disguise_look_while_closing_in() {
    if crate::common::vfs().is_none() {
        return;
    }
    let fx = play_fx(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "GLAVehicleBombTruck", [1150, 800, 40.0]],
            [2, 2, "AmericaVehicleHumvee", [1330, 800, 40.0]],
            [3, 2, "AmericaPowerPlant", [1000, 1300, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [100, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityDisguiseAsVehicle", "target": 2, "source": null}],
            [200, 1, {"type": "do_attack_object", "target": 3}],
        ],
        "expect": [
            {"tick": 125, "object": 1, "see": "Still the truck's own model", "disguised_as": ""},
            {"tick": 135, "object": 1, "see": "Swapped to the Humvee", "disguised_as": "AmericaVehicleHumvee"},
            {"tick": 600, "object": 3, "see": "The truck blew the plant up", "removed": true},
        ],
    }));
    let named =
        |name: &str| -> Vec<u32> { fx.iter().filter(|f| f.2 == name).map(|f| f.0).collect() };
    // Observed frames are the step's completed frame + 1.
    assert_eq!(named("FX_BombTruckDisguise"), [132]);
    assert_eq!(named("FX_BombTruckDisguiseReveal"), Vec::<u32>::new());
}

/// The Bomb Truck's Detonate Now button (a target-less FIRE_WEAPON, MSG_DO_WEAPON)
/// attacks the truck's own location: it blows itself up and the Ranger beside it.
#[test]
fn bomb_truck_detonates_now() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "GLAVehicleBombTruck", [1150, 800, 40.0]],
            [2, 2, "AmericaInfantryRanger", [1185, 800, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [10, 1, {"type": "do_weapon", "slot": 0, "max_shots": 2147483647}],
        ],
        "expect": [
            {"tick": 9, "object": 1, "see": "The truck waits for the button", "health": 220.0},
            {"tick": 120, "object": 1, "see": "Detonated, the truck is gone", "removed": true},
            {"tick": 120, "object": 2, "see": "The blast killed and flung the Ranger beside it", "state": "AI_DEAD", "health": 0.0},
        ],
    }));
}

/// A contact weapon's ground attack (`privateAttackPosition`, `computeAttackPath`): a
/// Bomb Truck ordered onto the ground behind a power plant drives around it and blows
/// itself up at the spot, killing the Ranger standing there.
#[test]
fn bomb_truck_force_attacks_the_ground_past_a_building() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "GLAVehicleBombTruck", [1000, 800, 40.0]],
            [2, 2, "AmericaPowerPlant", [1200, 800, 40.0]],
            [3, 2, "AmericaInfantryRanger", [1400, 800, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [10, 1, {"type": "do_force_attack_ground", "position": [1400.0, 800.0, 40.0]}],
        ],
        "expect": [
            {"tick": 200, "object": 1, "see": "Past the plant, still driving to the spot", "state": "AI_ATTACK_POSITION", "near": [1313.0, 821.0], "within": 10.0},
            {"tick": 400, "object": 1, "see": "Detonated at the spot", "removed": true},
            {"tick": 400, "object": 3, "see": "The Ranger at the spot died", "state": "AI_DEAD"},
        ],
    }));
}

/// TEAM_ALL_USE_COMMANDBUTTON_ON_NEAREST_OBJECTTYPE with an object list, as the GLA
/// "Bomb Truck Attack" subroutines use it on their "Tanks": the truck disguises as
/// the list's nearest enemy vehicle (each type's closest, the nearer kept).
#[test]
fn script_disguises_a_bomb_truck_as_the_nearest_listed_vehicle() {
    let script = json!({
        "name": "GLA Bomb Truck Attack", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [
            {"type": "add_object_type", "list": "Tanks", "object": "AmericaVehicleHumvee"},
            {"type": "add_object_type", "list": "Tanks", "object": "AmericaTankCrusader"},
            {"type": "team_use_command_button_on_nearest_type", "team": "teamplayer0",
                "ability": "Command_DisguiseAsVehicle", "object_type": "Tanks"},
        ],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionGLA", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "GLAVehicleBombTruck", [1150.0, 800.0, 0.0]],
            [901, 2, "AmericaVehicleHumvee", [1900.0, 700.0, 0.0]],
            [902, 2, "AmericaTankCrusader", [1600.0, 800.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "expect": [
            {"tick": 300, "object": 900, "see": "The truck looks like the nearer Crusader", "disguised_as": "AmericaTankCrusader"},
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

/// A Ranger captures an enemy power plant with Advanced Control Rods: the rods' power
/// bonus moves with the plant (PowerPlantUpgrade::onCapture), so the captor gains the
/// plant's 5 and its bonus 5, and the old owner keeps none.
#[test]
fn captured_control_rods_power_the_captor() {
    play(json!({
        "money": [[1, 5000], [2, 5000]],
        "objects": [
            [1, 1, "AmericaBarracks", [1000.0, 1000.0, 40.0]],
            [2, 1, "AmericaPowerPlant", [1000.0, 1300.0, 40.0]],
            [3, 1, "AmericaInfantryRanger", [1150.0, 1000.0, 40.0]],
            [4, 2, "AmericaPowerPlant", [1300.0, 1000.0, 40.0]],
            [5, 2, "AmericaInfantryRanger", [1800.0, 1800.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [0, 2, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [1, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_InfantryCaptureBuilding"}],
            [1, 2, {"type": "queue_upgrade", "upgrade": "Upgrade_AmericaAdvancedControlRods"}],
            [1700, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [1701, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityRangerCaptureBuilding", "target": 4, "source": null}],
        ],
        "expect": [
            {"tick": 1650, "object": 5, "see": "The enemy's rods double its plant", "power": 10},
            {"tick": 1650, "object": 2, "see": "The Ranger's side has one plant", "power": 5},
            {"tick": 2900, "object": 4, "see": "The captor gains the plant and its rods", "player": 1, "power": 15},
            {"tick": 2900, "object": 5, "see": "The old owner keeps no power", "power": 0},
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
            {"tick": 2555, "object": 4, "see": "and shows no CAPTURED state", "flags": []},
            {"tick": 2560, "object": 4, "see": "Its new owner shows the CAPTURED state", "flags": ["CAPTURED"]},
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

/// TEAM_HUNT_WITH_COMMAND_BUTTON with an enter button, as the Stealth general's
/// "Hijacker Hunt": the idle Hijacker enters the nearest enemy vehicle
/// canHijackVehicle accepts (huntEnter) and steals it; the farther one is left.
#[test]
fn script_hijacker_hunts_the_nearest_enemy_vehicle() {
    let script = json!({
        "name": "GLA Behavior: Hijacker Hunt", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "team_hunt_with_button", "team": "teamplayer0",
            "ability": "Command_GLAInfantryHijack"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "allowed_boundaries": [],
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionGLAStealthGeneral", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "Slth_GLAInfantryHijacker", [1250.0, 700.0, 0.0]],
            [901, 2, "AmericaVehicleHumvee", [1450.0, 700.0, 0.0]],
            [902, 2, "AmericaVehicleHumvee", [1250.0, 1000.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "expect": [
            {"tick": 300, "object": 901, "see": "The nearer Humvee was stolen", "player": 1},
            {"tick": 300, "object": 900, "see": "The Hijacker rides inside it", "inside": 901},
            {"tick": 300, "object": 902, "see": "The farther one is still the USA's", "player": 2},
        ],
    }));
}

/// TEAM_HUNT_WITH_COMMAND_BUTTON with a weapon button, as the GLA's "Jarmen Kell
/// Hunt": Kell hunts (huntWeapon's aiHunt while idle) with his SECONDARY slot, the
/// vehicle snipe, locked; the Humvee he finds loses its driver, undamaged. A Rebel
/// sent into it (canEnterObject's unmanned special case) becomes its new driver on
/// touching it (PhysicsBehavior::onCollide): the Humvee is the GLA's and the Rebel
/// is gone.
#[test]
fn script_jarmen_kell_hunts_with_his_vehicle_snipe() {
    let script = json!({
        "name": "GLA Behavior: Jarmen Kell Hunt", "active": true, "one_shot": true,
        "easy": true, "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "team_hunt_with_button", "team": "teamplayer0",
            "ability": "Command_GLAInfantryJarmenKellSnipeVehicleAttack"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "allowed_boundaries": [],
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionGLA", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "GLAInfantryJarmenKell", [1250.0, 700.0, 0.0]],
            [901, 2, "AmericaVehicleHumvee", [1450.0, 700.0, 0.0]],
            [902, 1, "GLAInfantryRebel", [1300.0, 760.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "messages": [
            [301, 1, {"type": "create_selected_group", "new_group": true, "objects": [902]}],
            [302, 1, {"type": "enter", "target": 901}],
        ],
        "expect": [
            {"tick": 30, "object": 900, "see": "Kell hunts with the snipe slot locked", "slot": 1},
            {"tick": 300, "object": 900, "see": "One shot", "shots": 1},
            {"tick": 300, "object": 901, "see": "The Humvee lost its pilot (DAMAGE_KILLPILOT) and went neutral", "player": 1000, "health": 240.0},
            {"tick": 600, "object": 902, "see": "The Rebel climbed in", "removed": true},
            {"tick": 600, "object": 901, "see": "The Humvee is the GLA's now", "player": 1, "health": 240.0},
        ],
    }));
}

/// Stop and guard orders keep a weapon button's temporary lock (GameLogicDispatch
/// releases locks only for move, attack, enter, evacuate and hack orders): Jarmen
/// Kell, sent to snipe a far Humvee, stopped and set to guard, still holds his vehicle
/// snipe, so the guard takes the driver of a Humvee that drives up to him.
#[test]
fn guarding_jarmen_kell_keeps_his_vehicle_snipe() {
    play(json!({
        "objects": [
            [1, 1, "GLAInfantryJarmenKell", [1000.0, 1000.0, 0.0]],
            [2, 2, "AmericaVehicleHumvee", [1800.0, 1000.0, 0.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_weapon_at_object", "slot": 1, "target": 2, "max_shots": 2147483647}],
            [10, 1, {"type": "do_stop"}],
            [12, 1, {"type": "do_guard_position", "position": [1000.0, 1000.0, 0.0], "mode": 0}],
            [20, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [21, 2, {"type": "do_move_to", "position": [1150.0, 1000.0, 0.0]}],
        ],
        "expect": [
            {"tick": 5, "object": 1, "see": "Kell heads for the Humvee with the snipe slot", "state": "AI_ATTACK_OBJECT", "slot": 1},
            {"tick": 400, "object": 2, "see": "The Humvee that drove up lost its driver", "player": 1000, "health": 240.0},
        ],
    }));
}

/// `Object::setDisabledUntil(DISABLED_UNMANNED)` after Jarmen Kell's vehicle snipe: the
/// veteran Crusader, whose pilot made it a veteran, goes neutral back at REGULAR
/// (`setExperienceAndLevel(0)`). The civilian sedan has a CARBOMB weapon set, so its
/// driver's dead-man's trigger blows it up instead.
#[test]
fn sniped_vehicles_lose_their_veterancy_or_blow_up() {
    play(json!({
        "objects": [
            [1, 1, "AmericaInfantryPilot", [1000.0, 1000.0, 0.0]],
            [3, 1, "AmericaTankCrusader", [1100.0, 1000.0, 0.0]],
            [4, 2, "GLAInfantryJarmenKell", [1600.0, 1000.0, 0.0]],
            [5, 1, "CarSedan01", [1600.0, 1250.0, 0.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "enter", "target": 3}],
            [3, 2, {"type": "create_selected_group", "new_group": true, "objects": [4]}],
            [450, 2, {"type": "do_weapon_at_object", "slot": 1, "target": 3, "max_shots": 1}],
            [1000, 2, {"type": "do_weapon_at_object", "slot": 1, "target": 5, "max_shots": 1}],
        ],
        "expect": [
            {"tick": 440, "object": 3, "see": "The pilot made the Crusader a veteran", "level": 1, "player": 1},
            {"tick": 990, "object": 3, "see": "Sniped: neutral and a recruit again", "level": 0, "player": 1000},
            {"tick": 2000, "object": 5, "see": "Sniped after the 30 s reload, the sedan blew up", "removed": true},
        ],
        "allowed_boundaries": [],
    }));
}

/// The Scud Storm's SUPERWEAPON_ScudStorm Attack nugget locks its PRIMARY weapon and
/// orders an attack on the target with NumberOfShots 9. Each missile rises from its
/// own raised WeaponA0x bone (the ATTACKING state's model at its first frame, the
/// bones ProjectileBoneFeedbackEnabledSlots hides as they fire) and they level the
/// War Factory; the structure is idle again once the clip is spent.
#[test]
fn gla_scud_storm() {
    play(json!({
        "money": [[1, 0], [2, 0]],
        "objects": [
            [1, 1, "GLAScudStorm", [800, 1000, 40.0]],
            [2, 2, "AmericaWarFactory", [1400, 1000, 40.0]],
        ],
        "messages": [
            [9001, 1, {"type": "do_special_power_at_location", "power": "SuperweaponScudStorm", "position": [1400.0, 1000.0, 40.0], "angle": 0.0, "source": 1}],
        ],
        "expect": [
            {"tick": 9002, "object": 1, "see": "The Scud Storm attacks the target position", "state": "AI_ATTACK_POSITION"},
            {"tick": 9200, "object": 11, "see": "A missile climbs straight up from the launcher", "unit": "ScudStormMissile", "near": [782, 1026], "within": 1, "altitude": 63.5},
            {"tick": 9260, "object": 2, "see": "The War Factory is untouched while the missiles fly", "health": 2000.0},
            {"tick": 9300, "object": 2, "see": "The missiles have destroyed it", "removed": true},
            {"tick": 9300, "object": 1, "see": "All nine shots are spent and the Scud Storm idles", "state": "AI_IDLE"},
        ],
        "allowed_boundaries": [],
    }));
}

/// The Rebel Ambush's SUPERWEAPON_RebelAmbush1 CreateObject nugget places its four
/// Rebels in a SpreadFormation: findPositionAround the target from a random minimum
/// radius between MinDistanceAFormation 20 and MinDistanceBFormation 30, after the
/// power's OCLAdjustPositionToPassable search keeps the clear target (drawing its start
/// angle). They land on good ground, so DiesOnBadLand spares them.
#[test]
fn gla_rebel_ambush() {
    let promote = json!({
        "name": "Promote", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "set_rank_level", "player": "<This Player>", "level": 8}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 0, "players": [
            {"player": 1, "template": "FactionGLA", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "GLACommandCenter", [1250, 700, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [promote], "groups": []}],
        "messages": [
            [5, 1, {"type": "purchase_science", "science": "SCIENCE_RebelAmbush1"}],
            [11, 1, {"type": "do_special_power_at_location", "power": "SuperweaponRebelAmbush", "position": [1600.0, 1000.0, 0.0], "angle": 0.0, "source": 900}],
        ],
        "expect": [
            {"tick": 20, "object": 905, "see": "The first Rebel appears around the target", "unit": "GLAInfantryRebel", "near": [1600, 1000], "within": 40},
            {"tick": 20, "object": 906, "see": "the second", "unit": "GLAInfantryRebel", "near": [1600, 1000], "within": 40},
            {"tick": 20, "object": 907, "see": "the third", "unit": "GLAInfantryRebel", "near": [1600, 1000], "within": 40},
            {"tick": 20, "object": 908, "see": "and the fourth", "unit": "GLAInfantryRebel", "near": [1600, 1000], "within": 40},
            {"tick": 20, "object": 909, "see": "There are only four", "removed": true},
            {"tick": 200, "object": 905, "see": "The Rebels live on good ground", "dead": false, "state": "AI_IDLE"},
        ],
        "allowed_boundaries": [],
    }));
}

/// TEAM_GUARD_IN_TUNNEL_NETWORK, as the Hard GLA AI's tunnel defenders: the Rebel
/// walks to the closest tunnel of its TunnelTracker and goes in (AITNGuardReturnState
/// is an AIEnterState). An approaching Crusader draws it out in a hurry by the tunnel
/// (exitObjectInAHurry: doQuickExit's temporary exit path keeps the guard state); it
/// fights the tank with the tunnel's defenders and goes back in.
#[test]
fn script_rebels_guard_in_the_tunnel_network() {
    let script = json!({
        "name": "GLA Behavior: Tunnel Guard", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "team_guard_in_tunnel_network", "team": "teamplayer0"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "allowed_boundaries": [],
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionGLA", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [899, 1, "GLATunnelNetwork", [1250.0, 1000.0, 0.0]],
            [900, 1, "GLAInfantryRebel", [1250.0, 900.0, 0.0]],
            [901, 2, "AmericaTankCrusader", [1250.0, 1300.0, 0.0]],
        ],
        "messages": [
            [400, 2, {"type": "create_selected_group", "new_group": true, "objects": [901]}],
            [401, 2, {"type": "do_attack_object", "target": 899}],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "expect": [
            {"tick": 300, "object": 900, "see": "The Rebel waits inside the tunnel", "inside": 899},
            {"tick": 560, "object": 900, "see": "The Crusader drew it out at the tunnel", "inside": 0, "near": [1276, 1011], "within": 10},
            {"tick": 700, "object": 900, "see": "The Rebel fights the Crusader from outside the tunnel", "min_shots": 1},
            {"tick": 800, "object": 901, "see": "The defenders destroyed the Crusader", "removed": true},
            {"tick": 900, "object": 900, "see": "The Rebel went back into the tunnel", "inside": 899},
        ],
    }));
}

/// The GLA Sneak Attack: SuperweaponSneakAttack's OCL makes the start structure, which
/// its LifetimeUpdate kills after 5 seconds. Its CreateObjectDie (TransferPreviousHealth)
/// makes the tunnel, flattened into the pathfind map (the OCL's LIKE_EXISTING
/// structure stamp), with the damage the start structure took, and the Humvee that was
/// shooting it attacks the tunnel instead (transferAttack).
#[test]
fn sneak_attack_tunnel_keeps_its_damage_and_attackers() {
    let promote = json!({
        "name": "Promote", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "set_rank_level", "player": "<This Player>", "level": 8}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "allowed_boundaries": [],
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionGLA", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "GLACommandCenter", [1250.0, 700.0, 40.0]],
            [901, 2, "AmericaVehicleHumvee", [1600.0, 1250.0, 40.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [promote], "groups": []}],
        "messages": [
            [3, 1, {"type": "purchase_science", "science": "SCIENCE_SneakAttack"}],
            [5, 1, {"type": "do_special_power_at_location", "power": "SuperweaponSneakAttack", "position": [1600.0, 1000.0, 40.0], "angle": 0.0, "source": 900}],
            [6, 2, {"type": "create_selected_group", "new_group": true, "objects": [901]}],
            [7, 2, {"type": "do_attack_object", "target": 906}],
        ],
        "expect": [
            {"tick": 140, "object": 906, "see": "The Humvee damages the start structure", "damaged": true},
            {"tick": 160, "object": 906, "see": "Its lifetime ended", "removed": true},
            {"tick": 160, "object": 907, "see": "The tunnel kept the missing health (and was shot again)", "unit": "GLASneakAttackTunnelNetwork", "damaged": true},
            {"tick": 160, "object": 901, "see": "The attack moved over to the tunnel", "state": "AI_ATTACK_OBJECT"},
            {"tick": 300, "object": 901, "see": "It keeps shooting the tunnel", "shots": 41},
            {"tick": 300, "object": 907, "see": "The tunnel fights back and takes the fire", "damaged": true},
        ],
    }));
}

/// SpawnBehavior's ExitByBudding: a map-placed Angry Mob nexus has no barracks to
/// send its first members out of, so its QueueProductionExitUpdate buds its
/// InitialBurst of five at once on the nexus, then one more every 5 s ExitDelay on the
/// member nearest the nexus, each walking off the spot it budded on.
#[test]
fn gla_angry_mob_buds_members_after_its_burst() {
    play(json!({
        "objects": [
            [1, 1, "GLAInfantryAngryMobNexus", [1000, 1000, 40.0]],
        ],
        "expect": [
            {"tick": 20, "object": 6, "see": "The nexus's InitialBurst of five buds at once", "near": [1000, 1000], "within": 30},
            {"tick": 150, "object": 7, "see": "The sixth waits out the 5 s ExitDelay", "removed": true},
            {"tick": 165, "object": 7, "see": "It buds on the member nearest the nexus", "near": [1000, 1000], "within": 40},
            {"tick": 290, "object": 8, "see": "The seventh waits another ExitDelay", "removed": true},
            {"tick": 330, "object": 8, "see": "Then it buds too", "near": [1000, 1000], "within": 40},
        ],
        "allowed_boundaries": [],
    }));
}

/// SpecialAbilityUpdate::finishAbility's mine check: Burton flees FleeRangeAfterCompletion
/// back from the plant he charged, but not toward one of his own charges (KINDOF_MINE)
/// near that spot: he runs to the flee range straight out from that charge instead
/// (without the check he stops some 45 from it).
#[test]
fn burton_flees_away_from_his_own_charge() {
    play(json!({
        "money": [[1, 3000], [2, 3000]],
        "objects": [
            [3, 1, "AmericaInfantryColonelBurton", [1450.0, 1000.0, 40.0]],
            [4, 2, "ChinaPowerPlant", [1600.0, 1300.0, 40.0]],
            [5, 1, "RemoteC4Charge", [1510.0, 1130.0, 40.0]],
        ],
        "messages": [
            [72, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [73, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityColonelBurtonRemoteCharges", "target": 4, "source": null}],
        ],
        "expect": [
            {"tick": 340, "object": 3, "see": "Burton plants his charge on the plant", "state": "AI_MOVE_TO", "near": [1569.0, 1237.0]},
            {"tick": 1000, "object": 3, "see": "He fled away from his older charge, not back toward it", "state": "AI_IDLE", "near": [1561.0, 1211.0]},
            {"tick": 1000, "object": 5, "see": "That charge still waits for him", "unit": "RemoteC4Charge"},
        ],
    }));
}

/// StickyBombUpdate's sounds: a planted charge plays StickyBombCreated, then
/// UnitBombPing. A timed charge pings on each whole second left before it blows (its
/// first ping lands on the die frame's second grid); a remote charge pings every
/// second from a second after planting.
#[test]
fn planted_charges_ping_their_countdown() {
    if crate::common::vfs().is_none() {
        return;
    }
    let sounds = crate::common::play_sounds(json!({
        "money": [[1, 3000], [2, 3000]],
        "objects": [
            [3, 1, "AmericaInfantryColonelBurton", [1450.0, 1000.0, 40.0]],
            [4, 2, "ChinaPowerPlant", [1600.0, 1300.0, 40.0]],
        ],
        "messages": [
            [72, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [73, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityColonelBurtonTimedCharges", "target": 4, "source": null}],
        ],
        "expect": [
            {"tick": 2000, "object": 4, "see": "The timed charge destroyed the plant", "removed": true},
        ],
    }));
    let of = |name: &str| -> Vec<(u32, u32)> {
        sounds
            .iter()
            .filter(|s| s.2 == name)
            .map(|s| (s.0, s.1))
            .collect()
    };
    let created = of("StickyBombCreated");
    let pings = of("UnitBombPing");
    assert_eq!(created.len(), 1, "{sounds:?}");
    // Twenty seconds on the timer: a ping as it is planted, one per second after.
    assert_eq!(pings.len(), 21, "{pings:?}");
    assert_eq!(pings[0], created[0]);
    assert!(
        pings
            .windows(2)
            .all(|w| w[1].0 - w[0].0 == 30 && w[1].1 == w[0].1),
        "{pings:?}"
    );
}

/// SKIRMISH_FIRE_SPECIAL_POWER_AT_MOST_COST with the Sneak Attack, as the Hard GLA AI's
/// "GLA Sneak Attack Fire" script: the most valuable spot is the enemy Command Center,
/// where the tunnel cannot stand, so Player::calcClosestConstructionZoneLocation walks
/// rings around it for a legal site for the power's ReferenceObject
/// (GLASneakAttackTunnelNetwork) and the start structure appears there.
#[test]
fn script_sneak_attack_finds_room_beside_the_enemy_base() {
    let script = json!({
        "name": "Sneak", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 2,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "fire_special_power_at_most_cost", "player": "<This Player>", "power": "SuperweaponSneakAttack"}],
        "false_actions": [],
    });
    let promote = json!({
        "name": "Promote", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "set_rank_level", "player": "<This Player>", "level": 8}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionGLA", "start": 1, "ai": true},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [promote, script], "groups": []}],
        "messages": [
            [40, 1, {"type": "purchase_science", "science": "SCIENCE_SneakAttack"}],
        ],
        "expect": [
            {"tick": 200, "object": 145, "see": "The enemy Command Center is the most valuable spot", "unit": "AmericaCommandCenter", "near": [1011, 2103], "within": 1},
            {"tick": 200, "object": 148, "see": "so the tunnel starts at the nearest legal site beside it", "unit": "GLASneakAttackTunnelNetworkStart", "near": [1091, 2183], "within": 1},
        ],
    }));
}

/// A China AI script firing `power` at the most cost (SKIRMISH_FIRE_SPECIAL_POWER_AT_MOST_COST)
/// once the AI owns `science`, against a human USA base with `objects` added.
fn fire_at_most_cost(
    power: &str,
    science: &str,
    objects: serde_json::Value,
    expect: serde_json::Value,
) {
    let script = json!({
        "name": "Fire", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 2,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "fire_special_power_at_most_cost", "player": "<This Player>", "power": power}],
        "false_actions": [],
    });
    let promote = json!({
        "name": "Promote", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "set_rank_level", "player": "<This Player>", "level": 8}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionChina", "start": 1, "ai": true},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": objects,
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [promote, script], "groups": []}],
        "messages": [[40, 1, {"type": "purchase_science", "science": science}]],
        "expect": expect,
    }));
}

/// AIPlayer::computeSuperweaponTarget scans the enemy's structure bounds (here only
/// its Command Center), then fine-tunes along the diagonal its `(x-5)` offsets trace.
/// getPlayerSuperweaponValue counts a Command Center at a tenth of its cost, so the
/// Artillery Barrage lands at the diagonal's end beside three Crusaders rather than on
/// the Command Center.
#[test]
fn script_artillery_barrage_prefers_tanks_beside_the_command_center() {
    fire_at_most_cost(
        "SuperweaponArtilleryBarrage",
        "SCIENCE_ArtilleryBarrage1",
        json!([
            [2, "AmericaTankCrusader", [1080, 2172, 0]],
            [2, "AmericaTankCrusader", [1095, 2160, 0]],
            [2, "AmericaTankCrusader", [1070, 2190, 0]],
        ]),
        json!([
            {"tick": 200, "object": 148, "see": "The enemy Command Center bounds the search", "unit": "AmericaCommandCenter", "near": [1011, 2103], "within": 1},
            {"tick": 200, "object": 151, "see": "but the barrage aims at the tanks beside it", "unit": "SuperweaponPing", "player": 1, "near": [1073, 2165], "within": 1},
        ]),
    );
}

/// AISkirmishPlayer::computeSuperweaponTarget ("hackus brutus - mine the entrances to
/// our base"): Cluster Mines fall on the AI's own base circle toward one of its Center,
/// Flank or Backdoor paths, not on the enemy base.
#[test]
fn script_cluster_mines_guard_the_ai_base_entrance() {
    fire_at_most_cost(
        "SuperweaponClusterMines",
        "SCIENCE_ClusterMines",
        json!([]),
        json!([
            {"tick": 900, "object": 147, "see": "The China AI's Command Center", "unit": "ChinaCommandCenter", "near": [1005, 584], "within": 1},
            {"tick": 900, "object": 148, "see": "The mines are aimed at the edge of its own base", "unit": "SuperweaponPing", "player": 1, "near": [1441, 656], "within": 1},
            {"tick": 900, "object": 155, "see": "and land there", "unit": "ChinaClusterMine", "player": 1, "near": [1441, 656], "within": 100},
        ]),
    );
}

/// The Nuke General's Helix with Nuke_Upgrade_HelixNukeBomb: the
/// UnpauseSpecialPowerUpgrade wakes the StartsPaused Nuke_SpecialAbilityHelixNukeBomb,
/// whose full 10 s reload then runs, and the Drop Nuke Bomb button (NEED_TARGET_POS)
/// sends the Helix over the spot. SpecialAbilityUpdate drops the NukeBomb, whose blast
/// leaves a RadiationFieldMedium, and as a persistent special (PersistentPrepTime with
/// PersistenceRequiresRecharge) drops another once the power recharges.
#[test]
fn helix_drops_nuke_bombs_on_the_spot() {
    helix_nuke_bomb(
        json!({"type": "do_special_power_at_location", "power": "Nuke_SpecialAbilityHelixNukeBomb", "position": [905.0, 505.0, 40.0], "angle": 0.0, "source": null}),
        json!([
            {"tick": 1125, "object": 1, "see": "The Helix flies over the spot and unpacks", "state": "AI_BUSY", "near": [882, 505], "within": 5},
            {"tick": 1150, "object": 4, "see": "The bomb falls", "unit": "NukeBomb"},
            {"tick": 1200, "object": 5, "see": "and leaves radiation", "unit": "RadiationFieldMedium"},
            {"tick": 1200, "object": 2, "see": "The blast and radiation hurt the Crusader", "health": 172.5},
            {"tick": 1450, "object": 6, "see": "Recharged, the Helix drops another", "unit": "NukeBomb"},
            {"tick": 1500, "object": 2, "see": "which finishes the Crusader", "dead": true},
        ]),
    );
}

/// ChinookAIUpdate (the Helix's AI) holds a command's goals while it decides how to
/// carry it out, and the replayed command keeps privateMoveToObject's goal object: the
/// Helix ordered to bomb a unit flies to that unit, not to the map origin.
#[test]
fn helix_flies_to_an_object_target() {
    helix_nuke_bomb(
        json!({"type": "do_special_power_at_object", "power": "Nuke_SpecialAbilityHelixNukeBomb", "target": 2, "source": null}),
        json!([
            {"tick": 1050, "object": 1, "see": "The Helix heads for the Crusader", "state": "AI_MOVE_TO", "near": [699, 502], "within": 10},
            {"tick": 1150, "object": 4, "see": "and drops its bomb there", "unit": "NukeBomb", "near": [879, 505], "within": 5},
        ]),
    );
}

fn helix_nuke_bomb(order: serde_json::Value, expect: serde_json::Value) {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "Nuke_ChinaVehicleHelix", [500.0, 500.0, 40.0]],
            [2, 2, "AmericaTankCrusader", [900.0, 500.0, 40.0]],
            [3, 2, "AmericaInfantryRanger", [930.0, 520.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Nuke_Upgrade_HelixNukeBomb"}],
            [950, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [951, 1, order],
        ],
        "construction": {"players": [{"player": 1, "money": 5000}, {"player": 2, "money": 0}], "shroud_disabled": true},
        "expect": expect,
    }));
}

/// The Demo General's Suicide Bomb upgrade (Demo_Upgrade_SuicideBomb, researched at the
/// Palace) gives the Rebel its Suicide Attack button: a target-less FIRE_WEAPON with
/// the TERTIARY TerroristSuicideNotARealWeapon. That weapon deals no damage itself, but
/// its SUICIDE affects (WEAPON_KILLS_SELF) kill the Rebel with DeathType SUICIDED,
/// which fires the upgrade-enabled FireWeaponWhenDead Demo_SuicideDynamitePackPlusFire:
/// the Dozer beside him dies and one 70 away, outside the 50 blast radius, is untouched.
#[test]
fn demo_rebel_suicide_attack_after_the_upgrade() {
    play(json!({
        "allowed_boundaries": [],
        "objects": [
            [1, 1, "Demo_GLAPalace", [400.0, 400.0, 40.0]],
            [2, 1, "Demo_GLAInfantryRebel", [800.0, 500.0, 40.0]],
            [3, 2, "AmericaVehicleDozer", [825.0, 500.0, 40.0]],
            [4, 2, "AmericaVehicleDozer", [860.0, 530.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Demo_Upgrade_SuicideBomb"}],
            [950, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [951, 1, {"type": "do_weapon", "slot": 2, "max_shots": 1}],
        ],
        "construction": {"players": [{"player": 1, "money": 5000}, {"player": 2, "money": 0}], "shroud_disabled": true},
        "expect": [
            {"tick": 950, "object": 2, "see": "The Rebel has been shooting the Dozer", "state": "AI_ATTACK_OBJECT", "health": 120},
            {"tick": 960, "object": 2, "see": "The Suicide Attack blows him up", "dead": true},
            {"tick": 960, "object": 3, "see": "and the Dozer beside him", "dead": true},
            {"tick": 960, "object": 4, "see": "The farther Dozer is outside the blast", "health": 250},
        ],
    }));
}

/// Source-derived (Object::isAbleToAttack's EnterGuard case, AIGuardMachine's
/// HijackGuard scan and AIGuardInnerState's AIEnterState): a guarding Hijacker walks
/// to an enemy vehicle that comes within his guard range and steals it; he is spent
/// on a vehicle without a HijackerUpdate.
#[test]
fn guarding_hijacker_steals_a_nearby_enemy_vehicle() {
    play(json!({
        "objects": [
            [1, 1, "GLAInfantryHijacker", [1000.0, 1000.0, 40.0]],
            [2, 2, "AmericaVehicleDozer", [1600.0, 1000.0, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "do_guard_position", "position": [1000.0, 1000.0, 40.0], "mode": 0}],
            [200, 2, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [201, 2, {"type": "do_move_to", "position": [1100.0, 1000.0, 40.0]}],
        ],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 199, "object": 2, "see": "Far off, the dozer is left alone", "player": 2},
            {"tick": 199, "object": 1, "see": "The Hijacker guards", "state": "AI_GUARD"},
            {"tick": 1300, "object": 2, "see": "The Hijacker stole the dozer", "player": 1},
            {"tick": 1300, "object": 1, "see": "The Hijacker is spent", "removed": true},
        ],
    }));
}

/// A GLA Radar Van grants its player a radar (GrantUpgradeCreate Upgrade_GLARadar). Once
/// the Black Market researches Radar Scan (UnpauseSpecialPowerUpgrade), its
/// SpecialPowerRadarVanScan button, ready a full ReloadTime after the unpause, drops a
/// RadarVanPing (OCLSpecialPower) on a far spot. Its 150 vision reveals an enemy Ranger
/// there; the vision shrinks away (DynamicShroudClearingRangeUpdate) and the ping goes
/// after 10 seconds (DeletionUpdate).
#[test]
fn radar_van_scan_reveals_a_distant_enemy() {
    play(json!({
        "money": [[1, 1000], [2, 0]],
        "objects": [
            [1, 1, "GLABlackMarket", [600, 1000, 40.0]],
            [2, 1, "GLAVehicleRadarVan", [800, 1000, 40.0]],
            [3, 2, "AmericaInfantryRanger", [1700, 1000, 40.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_GLARadarVanScan"}],
            [1600, 1, {"type": "create_selected_group", "new_group": true, "objects": [2]}],
            [1601, 1, {"type": "do_special_power_at_location", "power": "SpecialPowerRadarVanScan", "position": [1700.0, 1000.0, 40.0], "angle": 0.0, "source": 2}],
        ],
        "expect": [
            {"tick": 5, "object": 2, "see": "The van gives player 1 a radar", "radar": true},
            {"tick": 1590, "object": 3, "see": "The distant Ranger is out of sight", "unseen_by": 1},
            {"tick": 1610, "object": 4, "see": "The scan drops its ping on the spot", "unit": "RadarVanPing", "near": [1700, 1000], "within": 5},
            {"tick": 1610, "object": 3, "see": "and the ping reveals the Ranger", "clear_to": 1},
            {"tick": 1950, "object": 4, "see": "The ping is gone after 10 seconds", "removed": true},
            {"tick": 1950, "object": 3, "see": "The Ranger stays in view while the fog takes UnlookPersistDuration to regrow", "clear_to": 1},
            {"tick": 2100, "object": 3, "see": "and then it fades into the fog again", "fogged_to": 1},
        ],
    }));
}

/// A Ranger captures an enemy oil refinery: its vehicle discount moves with it
/// (CostModifierUpgrade::onCapture), so the captor's Crusader costs 810 and the old
/// owner's 900.
#[test]
fn captured_oil_refinery_discounts_the_captor() {
    play(json!({
        "money": [[1, 5000], [2, 5000]],
        "objects": [
            [1, 1, "AmericaBarracks", [1000.0, 1000.0, 40.0]],
            [2, 1, "AmericaPowerPlant", [1000.0, 1300.0, 40.0]],
            [3, 1, "AmericaInfantryRanger", [1150.0, 1000.0, 40.0]],
            [4, 2, "TechOilRefinery", [1300.0, 1000.0, 40.0]],
            [5, 1, "AmericaWarFactory", [700.0, 700.0, 40.0]],
            [6, 2, "AmericaWarFactory", [1800.0, 1600.0, 40.0]],
            [7, 2, "AmericaPowerPlant", [1800.0, 1900.0, 40.0]],
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [1]}],
            [1, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_InfantryCaptureBuilding"}],
            [1700, 1, {"type": "create_selected_group", "new_group": true, "objects": [3]}],
            [1701, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityRangerCaptureBuilding", "target": 4, "source": null}],
            [2900, 1, {"type": "create_selected_group", "new_group": true, "objects": [5]}],
            [2900, 2, {"type": "create_selected_group", "new_group": true, "objects": [6]}],
            [2901, 1, {"type": "queue_unit_create", "unit": "AmericaTankCrusader", "production_id": 1}],
            [2901, 2, {"type": "queue_unit_create", "unit": "AmericaTankCrusader", "production_id": 1}],
        ],
        "expect": [
            {"tick": 2900, "object": 4, "see": "The Ranger captured the refinery", "player": 1},
            {"tick": 2905, "object": 5, "see": "The captor's Crusader is discounted", "queued": 1, "money": 3190},
            {"tick": 2905, "object": 6, "see": "the old owner's is not", "queued": 1, "money": 4100},
        ],
    }));
}
