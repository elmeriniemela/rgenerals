//! The stock skirmish AI on Tournament Desert.
//! Skips without the local game data.
use crate::common::{play, vfs};
use serde_json::json;

/// Source-derived lobby relationships: allies share sight and victory, do not
/// auto-attack each other, and the Ambulance's radius heal includes allied infantry.
#[test]
fn lobby_allies_share_vision_healing_and_victory() {
    play(json!({
        "map_objects": true,
        "allowed_boundaries": [],
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1, "team": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2, "team": 1, "ai": true}
        ]},
        "objects": [
            [900, 1, "AmericaTankCrusader", [500.0, 500.0, 40.0]],
            [901, 2, "AmericaInfantryRanger", [550.0, 500.0, 40.0]],
            [902, 1, "AmericaVehicleMedic", [600.0, 500.0, 40.0]],
            [903, 2, "AmericaInfantryRanger", [610.0, 500.0, 40.0]],
            [904, 1, "AmericaPowerPlant", [1400.0, 500.0, 40.0]],
            [905, 2, "AmericaPowerPlant", [500.0, 1500.0, 40.0]]
        ],
        "initial_health": [[903, 50]],
        "expect": [
            {"tick": 1, "object": 904, "see": "Player 2 sees its ally's distant power plant and shares the win", "clear_to": 2, "winner": 2},
            {"tick": 1, "object": 905, "see": "Player 1 sees its ally's distant power plant and shares the win", "clear_to": 1, "winner": 1},
            {"tick": 600, "object": 900, "see": "The nearby allied Rangers do not fire at the Crusader", "health": 480.0, "shots": 0},
            {"tick": 600, "object": 901, "see": "The Crusader does not fire at the allied Ranger", "health": 180.0, "shots": 0},
            {"tick": 600, "object": 903, "see": "The allied Ambulance's healing pulses restore 80 health", "health": 170.0},
            {"tick": 900, "object": 903, "see": "The allied Ranger is fully healed", "health": 180.0}
        ]
    }));
}

/// Source-derived GameLogicDispatch MSG_SELF_DESTRUCT, as a quitting LAN player sends
/// it: the living mutual ally takes the player's units and money
/// (transferAssetsFromThat); without a transfer the player's objects die (killPlayer).
#[test]
fn a_quitting_player_hands_its_army_to_an_ally() {
    play(json!({
        "map_objects": true,
        "allowed_boundaries": [],
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1, "team": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2, "team": 1}
        ]},
        "objects": [
            [900, 1, "AmericaTankCrusader", [1000.0, 1000.0, 40.0]],
            [901, 2, "AmericaTankCrusader", [1100.0, 1000.0, 40.0]]
        ],
        "messages": [
            [10, 1, {"type": "self_destruct", "transfer": true}],
            [20, 2, {"type": "self_destruct", "transfer": false}]
        ],
        "expect": [
            {"tick": 9, "object": 900, "see": "player 1's Crusader before the quit", "player": 1, "money": 10000},
            {"tick": 12, "object": 900, "see": "the ally now commands it and holds both players' money", "player": 2, "dead": false, "money": 20000},
            {"tick": 25, "object": 901, "see": "a player quitting without an ally loses its army", "dead": true}
        ]
    }));
}

/// Source-derived SquishCollide::onCollide: a crusher does not crush what it considers
/// an ally, even another player's infantry, as `crusader_crush` does an enemy's.
#[test]
fn a_crusader_does_not_crush_an_allied_ranger() {
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 0, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1, "team": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2, "team": 1}
        ]},
        "objects": [
            [900, 1, "AmericaTankCrusader", [1000.0, 1000.0, 40.0]],
            [901, 2, "AmericaInfantryRanger", [1120.0, 932.0, 40.0]]
        ],
        "messages": [
            [0, 1, {"type": "create_selected_group", "new_group": true, "objects": [900]}],
            [0, 2, {"type": "create_selected_group", "new_group": true, "objects": [901]}],
            [1, 1, {"type": "do_move_to", "position": [1300.0, 1000.0, 40.0]}],
            [1, 2, {"type": "do_move_to", "position": [1120.0, 1200.0, 40.0]}]
        ],
        "expect": [
            {"tick": 200, "object": 901, "see": "The allied Ranger walks on past the tracks", "dead": false, "health": 180.0}
        ]
    }));
}

/// Easy, Medium and Hard Army map to the original Easy/Normal/Hard script branches:
/// Hard opens with a barracks, while Easy and Medium open with power.
#[test]
fn lobby_difficulty_selects_the_stock_usa_opening() {
    for (difficulty, id, first) in [
        ("easy", 148, "AmericaPowerPlant"),
        ("medium", 149, "AmericaPowerPlant"),
        ("hard", 149, "AmericaBarracks"),
    ] {
        play(json!({
            "map_objects": true,
            "allowed_boundaries": [],
            "skirmish": {"money": 10000, "players": [
                {"player": 1, "template": "FactionAmerica", "start": 1},
                {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true, "difficulty": difficulty}
            ]},
            "expect": [
                {"tick": 2000, "object": id, "see": "The AI completes its difficulty's first building", "unit": first, "player": 2, "construction": -1.0}
            ]
        }));
    }
}

/// A Tournament Desert skirmish places each slot's start objects; player 1's Command
/// Center trains a dozer while its dozer pays for a power plant.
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
            {"tick": 1, "object": 146, "see": "UseShroud = No: the map starts revealed (fogged, not black) for player 1", "fogged_to": 1, "unseen_by": 1},
            {"tick": 1, "object": 117, "see": "The map's civilian forklift sleeps (objectAggressiveness)", "unit": "ForkliftSmall", "attitude": -2},
            {"tick": 100, "object": 143, "see": "Player 1's Command Center trains a dozer ($1000) while the first plant is paid for ($800)", "queued": 1, "money": 8200},
        ],
    }));
}

/// The stock USA AI against an idle player 1: by 5 minutes it has built its base (the
/// barracks and war factory finished) and its first Ranger wave fights in player 1's
/// base; by 10.6 minutes it has destroyed player 1's Command Center and dozer, and its
/// own Command Center stands undamaged. The score keepers count what each side built,
/// earned and destroyed.
#[test]
fn usa_ai_destroys_an_idle_player() {
    play(json!({
        "map_objects": true,
        "allowed_boundaries": [],
        "skirmish": {"money": 10000, "players": [{"player": 1, "template": "FactionAmerica", "start": 1}, {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}]},
        "expect": [
            {"tick": 9000, "object": 152, "see": "The AI's barracks is finished", "unit": "AmericaBarracks", "player": 2, "construction": -1.0},
            {"tick": 9000, "object": 154, "see": "Its war factory is finished", "unit": "AmericaWarFactory", "player": 2, "construction": -1.0},
            {"tick": 9000, "object": 155, "see": "The first wave's Rangers fight in player 1's base", "team": "USA N 1ST Wave Rangers1", "min_shots": 50, "near": [971, 771], "within": 150},
            {"tick": 19100, "object": 143, "see": "Player 1's Command Center is destroyed", "removed": true},
            {"tick": 19100, "object": 144, "see": "Player 1's dozer is destroyed", "removed": true},
            {"tick": 19100, "object": 147, "see": "The AI's Command Center stands undamaged", "health": 5000.0, "defeated": false, "winner": 2},
            {"tick": 1, "object": 143, "see": "Score: player 1 starts with its Command Center and dozer built", "score": 200},
            {"tick": 1, "object": 147, "see": "The AI's rebuilt start Command Center replaces its undone one", "score": 200},
            // The live Spectre deployment updates participate in the source's tied scheduler;
            // hurt idle AI infantry leave to heal at its Barracks (AutoFindHealingUpdate);
            // its Strategy Center shells under Bombardment (BattlePlanUpdate::enableTurret).
            {"tick": 19100, "object": 147, "see": "The AI's score: what it built, earned and destroyed", "score": 62100},
            {"tick": 54000, "object": 147, "see": "The USA AI completes the long run with no unsupported path and remains the winner", "winner": 2},
        ],
    }));
}

/// Player 1 against the active USA AI: a Crusader company outside the AI's base destroys
/// its Command Center and first Power Plant while its Rangers fight back, then the next
/// plant site and the dozer. With nothing to rebuild with, the AI's script sells what is
/// left (SELL_EVERYTHING); once its last structure goes it is defeated and player 1 wins.
#[test]
fn player_defeats_the_usa_ai() {
    play(json!({
        "map_objects": true,
        // Defeat also kills the AI's Chinooks; their smoke and sound are deferred.
        "allowed_boundaries": [],
        "skirmish": {"money": 10000, "players": [{"player": 1, "template": "FactionAmerica", "start": 1}, {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}]},
        "objects": [
            [900, 1, "AmericaTankCrusader", [900.0, 1800.0, 0.0]],
            [901, 1, "AmericaTankCrusader", [940.0, 1800.0, 0.0]],
            [902, 1, "AmericaTankCrusader", [980.0, 1800.0, 0.0]],
            [903, 1, "AmericaTankCrusader", [1020.0, 1800.0, 0.0]],
            [904, 1, "AmericaTankCrusader", [1060.0, 1800.0, 0.0]],
            [905, 1, "AmericaTankCrusader", [900.0, 1840.0, 0.0]],
            [906, 1, "AmericaTankCrusader", [940.0, 1840.0, 0.0]],
            [907, 1, "AmericaTankCrusader", [980.0, 1840.0, 0.0]],
            [908, 1, "AmericaTankCrusader", [1020.0, 1840.0, 0.0]],
            [909, 1, "AmericaTankCrusader", [1060.0, 1840.0, 0.0]]
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [900, 901, 902, 903, 904, 905, 906, 907, 908, 909]}],
            [2, 1, {"type": "do_attack_object", "target": 914}],
            [1500, 1, {"type": "do_attack_object", "target": 916}],
            [2400, 1, {"type": "do_attack_object", "target": 1164}],
            [3000, 1, {"type": "do_attack_object", "target": 913}],
        ],
        "expect": [
            {"tick": 1, "object": 914, "see": "The AI's Command Center", "unit": "AmericaCommandCenter", "player": 2},
            {"tick": 1500, "object": 914, "see": "is destroyed", "removed": true},
            {"tick": 1500, "object": 916, "see": "Its first Power Plant is finished", "unit": "AmericaPowerPlant", "construction": -1.0},
            {"tick": 2400, "object": 916, "see": "and destroyed", "removed": true},
            {"tick": 2400, "object": 902, "see": "The AI's Rangers destroyed a Crusader", "removed": true},
            {"tick": 2400, "object": 1071, "see": "It built a Supply Center", "unit": "AmericaSupplyCenter", "player": 2},
            {"tick": 3000, "object": 1164, "see": "Its next plant site is destroyed", "removed": true},
            {"tick": 3600, "object": 913, "see": "and the Crusaders destroyed its dozer", "removed": true},
            {"tick": 4800, "object": 1071, "see": "The AI sold its last structure", "removed": true},
            {"tick": 4800, "object": 910, "see": "Player 1 wins", "winner": 1, "defeated": false},
            {"tick": 4800, "object": 910, "see": "MultiplayerScripts showed Victorious.wnd for its 120 frames and ended the game", "ending": "over"},
        ],
    }));
}

/// TEAM_ATTACK_AREA: AIAttackAreaState hunts only enemies inside the trigger area (the
/// enemy's base); a closer enemy outside it is ignored.
#[test]
fn script_team_attacks_an_area() {
    let script = json!({
        "name": "Attack Base", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "team_attack_area", "team": "teamplayer0", "area": "InnerPerimeter2"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "allowed_boundaries": [],
        "skirmish": {"money": 0, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "AmericaTankCrusader", [1000.0, 1700.0, 0.0]],
            [901, 2, "AmericaInfantryRanger", [1010.0, 2050.0, 0.0]],
            [902, 2, "AmericaInfantryRanger", [1500.0, 1700.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "expect": [
            {"tick": 900, "object": 900, "see": "The Crusader attacks inside the enemy's inner perimeter", "state": "AI_ATTACK_AREA", "min_shots": 5},
            {"tick": 900, "object": 902, "see": "The Ranger outside the area was left alone", "health": 180.0},
        ],
    }));
}

/// TEAM_MOVE_TOWARDS_NEAREST_OBJECT_TYPE (doMoveTeamTowardsNearest): each member in
/// turn gets aiMoveToObject on the enemy dozer inside the enemy's inner perimeter, so
/// the Rangers follow it as it drives off rather than stopping where it stood.
#[test]
fn script_team_moves_towards_the_nearest_object_type() {
    let script = json!({
        "name": "Chase", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [
            {"type": "create_object", "unit": "R1", "template": "AmericaInfantryRanger",
                "team": "teamplayer0", "position": [1000.0, 1500.0, 0.0], "angle": 0.0},
            {"type": "create_object", "unit": "R2", "template": "AmericaInfantryRanger",
                "team": "teamplayer0", "position": [1030.0, 1500.0, 0.0], "angle": 0.0},
            {"type": "team_move_towards_nearest", "team": "teamplayer0",
                "types": "AmericaVehicleDozer", "area": "InnerPerimeter2"},
        ],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 0, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [[900, 1, "AmericaPowerPlant", [1250.0, 900.0, 0.0]]],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "messages": [
            [1, 2, {"type": "create_selected_group", "new_group": true, "objects": [904]}],
            [1, 2, {"type": "do_move_to", "position": [1500.0, 2400.0, 0.0]}],
        ],
        "expect": [
            {"tick": 900, "object": 904, "see": "The dozer drove off", "unit": "AmericaVehicleDozer", "near": [1500, 2400], "within": 20},
            {"tick": 1500, "object": 905, "see": "The Rangers followed it", "unit": "AmericaInfantryRanger", "near": [1500, 2400], "within": 60},
            {"tick": 1500, "object": 906, "see": "both of them", "unit": "AmericaInfantryRanger", "near": [1500, 2400], "within": 60},
        ],
    }));
}

/// TEAM_SET_OVERRIDE_RELATION_TO_PLAYER: a Hijacker whose team now counts the USA
/// player as neutral (Object::getRelationship, Team's override) no longer takes
/// that player's Humvee (ConvertToHijackedVehicleCrateCollide wants an enemy).
#[test]
fn a_team_override_spares_a_vehicle_from_hijacking() {
    let script = json!({
        "name": "Truce", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [{"type": "team_player_relation", "team": "teamplayer0",
            "player": "player1", "relation": "neutral"}],
        "false_actions": [],
    });
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 0, "players": [
            {"player": 1, "template": "FactionGLA", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2}]},
        "objects": [
            [900, 1, "GLAInfantryHijacker", [1250.0, 700.0, 0.0]],
            [901, 2, "AmericaVehicleHumvee", [1250.0, 800.0, 0.0]],
        ],
        "scripts": [{"player": 1, "difficulty": "normal", "scripts": [script], "groups": []}],
        "messages": [
            [5, 1, {"type": "create_selected_group", "new_group": true, "objects": [900]}],
            [6, 1, {"type": "enter", "target": 901}],
        ],
        "expect": [
            {"tick": 600, "object": 901, "see": "The Humvee stays the USA's", "player": 2},
            {"tick": 600, "object": 900, "see": "and the Hijacker stays out of it", "unit": "GLAInfantryHijacker"},
        ],
    }));
}

/// canCaptureBuilding: a capturable building is fair game unless its owner is an ally
/// (Object::getRelationship), so a Ranger refuses its lobby ally's power plant.
#[test]
fn rangers_do_not_capture_an_allys_building() {
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 5000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1, "team": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2, "team": 1}]},
        "objects": [
            [900, 1, "AmericaBarracks", [1250.0, 700.0, 0.0]],
            [901, 1, "AmericaInfantryRanger", [1400.0, 700.0, 0.0]],
            [902, 2, "AmericaPowerPlant", [1550.0, 700.0, 0.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [900]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_InfantryCaptureBuilding"}],
            [1700, 1, {"type": "create_selected_group", "new_group": true, "objects": [901]}],
            [1701, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityRangerCaptureBuilding", "target": 902, "source": null}],
        ],
        "expect": [
            {"tick": 2900, "object": 902, "see": "The ally keeps its power plant", "player": 2},
        ],
    }));
}

/// Source-derived Object::checkAndDetonateBoobyTrap: "friends don't touch friends
/// boobies". An allied Ranger garrisons the neutral bunker a Rebel booby-trapped and stays
/// unhurt: the trap's owner counts the Ranger's team as allies, so it does not go off.
#[test]
fn an_allys_booby_trap_spares_a_garrisoning_ranger() {
    play(json!({
        "map_objects": true,
        "skirmish": {"money": 5000, "players": [
            {"player": 1, "template": "FactionGLA", "start": 1, "team": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2, "team": 1}]},
        "objects": [
            [900, 1, "GLABarracks", [1250.0, 500.0, 0.0]],
            [901, 1, "GLAInfantryRebel", [1400.0, 700.0, 0.0]],
            [902, 1000, "CivilianBunker01", [1550.0, 700.0, 0.0]],
            [903, 2, "AmericaInfantryRanger", [1550.0, 900.0, 0.0]],
        ],
        "messages": [
            [1, 1, {"type": "create_selected_group", "new_group": true, "objects": [900]}],
            [2, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_GLAInfantryRebelBoobyTrapAttack"}],
            [1500, 1, {"type": "create_selected_group", "new_group": true, "objects": [901]}],
            [1501, 1, {"type": "do_special_power_at_object", "power": "SpecialAbilityBoobyTrap", "target": 902, "source": null}],
            [2000, 2, {"type": "create_selected_group", "new_group": true, "objects": [903]}],
            [2001, 2, {"type": "enter", "target": 902}],
        ],
        "expect": [
            {"tick": 2600, "object": 903, "see": "The allied Ranger sits unhurt in the trapped bunker", "inside": 902, "health": 180.0},
        ],
    }));
}

/// Two Hard stock AIs on Tournament Desert play 48,000 frames (the Hard scripts add,
/// for example, the GLA's GPS Scrambler and Sneak Attack) without
/// reaching an unported boundary, and both build up and fight: each side's
/// ScoreKeeper passes 10,000, even a side overrun early (an idle player keeps 200).
/// Who wins, and by how much, moves with any change to combat, so it is not pinned.
fn hard_ai_match(players: [&str; 2]) {
    let Some(vfs) = vfs() else { return };
    let ai = |player: u32, template: &str| json!({"player": player, "template": template, "start": player, "ai": true, "difficulty": "hard"});
    let scenario = json!({
        "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "seed": 1, "tick_limit": 48000,
        "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [ai(1, players[0]), ai(2, players[1])]},
        "objects": [], "messages": [],
    });
    let mut world = rgenerals_scenario::load_value(vfs, scenario)
        .unwrap()
        .initial;
    while world.tick() < 48000 {
        world.step(|_| {});
    }
    let core = world.core();
    assert!(core.boundaries().is_empty(), "{:?}", core.boundaries());
    for player in [1, 2] {
        let score = core.calculate_score(player);
        assert!(
            score > 10_000,
            "player {player} ({}) scored only {score}",
            players[player as usize - 1]
        );
    }
}

#[test]
#[ignore = "48,000-frame AI match; run with --ignored when AI or script code changes"]
fn hard_gla_plays_the_hard_usa_ai() {
    hard_ai_match(["FactionGLA", "FactionAmerica"]);
}

#[test]
#[ignore = "48,000-frame AI match; run with --ignored when AI or script code changes"]
fn hard_china_tank_general_plays_the_hard_usa_ai() {
    hard_ai_match(["FactionChinaTankGeneral", "FactionAmerica"]);
}

#[test]
#[ignore = "48,000-frame AI match; run with --ignored when AI or script code changes"]
fn hard_gla_stealth_general_plays_the_hard_usa_ai() {
    hard_ai_match(["FactionGLAStealthGeneral", "FactionAmerica"]);
}

/// Loss of the stock build-list's supply and production buildings triggers rebuilds:
/// the AI sells its finished supply center, barracks and war factory at 5 minutes,
/// and by 10 minutes it has built each again (as new objects, whose IDs move with
/// whatever else it produced meanwhile).
#[test]
fn usa_ai_replaces_supply_and_production() {
    let Some(vfs) = vfs() else { return };
    let sell = |tick: u32, object: u32| {
        [
            json!({"tick": tick, "player": 2, "message": {"type": "create_selected_group", "new_group": true, "objects": [object]}}),
            json!({"tick": tick + 1, "player": 2, "message": {"type": "sell"}}),
        ]
    };
    let messages: Vec<_> = [(9000, 151), (9002, 152), (9004, 154)]
        .into_iter()
        .flat_map(|(tick, object)| sell(tick, object))
        .collect();
    let scenario = json!({
        "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "seed": 1, "tick_limit": 18000,
        "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [{"player": 1, "template": "FactionAmerica", "start": 1}, {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}]},
        "objects": [], "messages": messages,
    });
    let mut world = rgenerals_scenario::load_value(vfs, scenario)
        .unwrap()
        .initial;
    let sold = [
        (151, "AmericaSupplyCenter"),
        (152, "AmericaBarracks"),
        (154, "AmericaWarFactory"),
    ];
    // Finished structures of `unit` that player 2 owns.
    let built = |world: &rgenerals_scenario::World, unit: &str| -> Vec<u32> {
        let core = world.core();
        let sites = &core.construction_report().unwrap().sites;
        core.objects()
            .filter(|o| o.actor.player == 2 && core.templates()[o.template].name == unit)
            .filter(|o| sites.get(&o.actor.id).is_some_and(|s| s.percent == -1.0))
            .map(|o| o.actor.id)
            .collect()
    };
    while world.tick() < 9000 {
        world.step(|_| {});
    }
    for (id, unit) in sold {
        assert!(
            built(&world, unit).contains(&id),
            "{unit} {id} is not finished"
        );
    }
    while world.tick() < 10000 {
        world.step(|_| {});
    }
    for (id, unit) in sold {
        assert!(
            world.core().object(id).is_none(),
            "{unit} {id} was not sold"
        );
    }
    while world.tick() < 18000 {
        world.step(|_| {});
    }
    for (id, unit) in sold {
        let rebuilt = built(&world, unit);
        assert!(
            rebuilt.iter().any(|&o| o > id),
            "the AI did not rebuild its {unit}"
        );
    }
}

/// Source-derived: AIPlayer::isLocationSafe ignores stealthed, undetected enemies, and
/// the AI's dozers detect only mines (StealthDetectorUpdate ExtraRequiredKindOf), so
/// player 1's Spy Drone parked over the AI's base does not stop it building its
/// barracks and war factory.
#[test]
fn usa_ai_builds_under_a_parked_spy_drone() {
    play(json!({
        "map_objects": true,
        "allowed_boundaries": [],
        "skirmish": {"money": 10000, "players": [{"player": 1, "template": "FactionAmerica", "start": 1}, {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}]},
        "objects": [[1, "AmericaVehicleSpyDrone", [1000.0, 2160.0, 0.0]]],
        "expect": [
            {"tick": 9000, "object": 153, "see": "The AI's barracks is finished", "unit": "AmericaBarracks", "player": 2, "construction": -1.0},
            {"tick": 9000, "object": 154, "see": "Its war factory is finished", "unit": "AmericaWarFactory", "player": 2, "construction": -1.0},
            {"tick": 9000, "object": 143, "see": "The undetected drone still hovers over the base", "unit": "AmericaVehicleSpyDrone", "near": [1000, 2160], "within": 20, "dead": false},
        ],
    }));
}

/// Each playable faction's skirmish backlog (`rgenerals_scenario::tech_tree_gaps`): the
/// unported modules, upgrade effects, powers, weapon/armor sets and movement its
/// buildings, units, AI build list and scripts reach on Tournament Desert, most-reached
/// gap first, with the number of templates reaching it. A faction's gameplay is
/// complete when its list is empty and its source-derived AI landmarks pass. Porting a
/// gap shrinks the lists, and this table is updated with them.
#[test]
fn faction_tech_tree_backlogs() {
    let Some(vfs) = vfs() else { return };
    let store = rgenerals_scenario::templates::Store::new(vfs).unwrap();
    let mut actual = String::new();
    for faction in store.factions().iter().filter(|f| f.playable()) {
        let gaps = rgenerals_scenario::tech_tree_gaps(vfs, &faction.name).unwrap();
        let mut ranked: Vec<(&String, usize)> = gaps.iter().map(|(g, t)| (g, t.len())).collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        actual += &format!("{}\n", faction.name);
        for (gap, count) in ranked {
            actual += &format!("    {count:>3} {gap}\n");
        }
    }
    assert_eq!(actual, &BACKLOGS[1..], "\n{actual}");
}

const BACKLOGS: &str = r"
FactionAmerica
FactionChina
FactionGLA
FactionAmericaSuperWeaponGeneral
FactionAmericaLaserGeneral
FactionAmericaAirForceGeneral
FactionChinaTankGeneral
FactionChinaInfantryGeneral
FactionChinaNukeGeneral
FactionGLAToxinGeneral
FactionGLADemolitionGeneral
FactionGLAStealthGeneral
";

/// Determinism and saves: two AIs on Tournament Desert reach the same checksum every
/// 500 frames whether the match runs fresh, again, or continues from a mid-match save
/// loaded into a freshly built world, and the continued match ends in the same saved
/// state. Simulation trig is portable (`rgenerals_compat::numeric`), so the same holds on
/// every host; the checksum values themselves are not pinned, since gameplay changes
/// move them. Returns the scenario and the mid-match save.
fn deterministic_across_runs_and_saves(
    players: [&str; 2],
    until: u32,
) -> Option<(serde_json::Value, String)> {
    let vfs = vfs()?;
    let scenario = json!({
        "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "seed": 7, "tick_limit": until,
        "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [{"player": 1, "template": players[0], "start": 1, "ai": true}, {"player": 2, "template": players[1], "start": 2, "ai": true}]},
        "objects": [], "messages": [],
    });
    let run = |world: &mut rgenerals_scenario::World, until: u32| {
        let mut sums = vec![];
        while world.tick() < until {
            world.step(|_| {});
            if world.tick().is_multiple_of(500) {
                sums.push(world.checksum());
            }
        }
        sums
    };
    let fresh = |scenario: &serde_json::Value| {
        rgenerals_scenario::load_value(vfs, scenario.clone())
            .unwrap()
            .initial
    };
    let half = until / 2;
    let mut first = fresh(&scenario);
    let mut early = run(&mut first, half);
    let saved = first.core().save();
    early.extend(run(&mut first, until));
    let mut again = fresh(&scenario);
    assert_eq!(run(&mut again, until), early);
    let mut loaded = fresh(&scenario).restore(&saved).unwrap();
    assert_eq!(loaded.tick(), half);
    assert_eq!(run(&mut loaded, until), early[(half / 500) as usize..]);
    assert!(loaded.core().save() == first.core().save());
    assert_eq!(early.len(), (until / 500) as usize);
    // The match moves: no two samples agree.
    assert!(early.windows(2).all(|w| w[0] != w[1]));
    Some((scenario, saved))
}

/// Two USA AIs for 6,000 frames, saved at 3,000.
#[test]
fn skirmish_is_deterministic_across_runs_and_saves() {
    let Some((scenario, saved)) =
        deterministic_across_runs_and_saves(["FactionAmerica", "FactionAmerica"], 6000)
    else {
        return;
    };
    // A save only loads into the setup it was made with.
    let mut other = scenario;
    other["skirmish"]["money"] = 5000.into();
    let vfs = vfs().unwrap();
    let world = rgenerals_scenario::load_value(vfs, other).unwrap().initial;
    assert!(world.restore(&saved).is_err());
}

/// China against the GLA for 18,000 frames, saved at 9,000: by then both sides' own
/// modules (minefields, Horde and bonus timers, Angry Mob nexus links, Battle Bus
/// second lives, demo traps, Overlord riders, salvage crates) hold state.
#[test]
fn china_against_gla_is_deterministic_across_runs_and_saves() {
    deterministic_across_runs_and_saves(["FactionChina", "FactionGLA"], 18000);
}

/// Source-derived: the human takes PlyrCivilian's music scripts. Ten seconds in, the
/// USA playlist starts Game_USA_01; when its 197.7 s file has played once,
/// MUSIC_TRACK_HAS_COMPLETED switches to Game_Silent until the 210 s timer starts
/// Game_USA_02.
#[test]
fn skirmish_music_scripts_follow_the_usa_playlist() {
    play(json!({
        "map_objects": true,
        "allowed_boundaries": [],
        "tick_limit": 6700,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1}
        ]},
        "objects": [[900, 1, "AmericaPowerPlant", [600.0, 500.0, 40.0]]],
        "expect": [
            {"tick": 320, "object": 900, "see": "The first USA track plays", "music": "Game_USA_01"},
            {"tick": 6200, "object": 900, "see": "The first track is still in its first play", "music": "Game_USA_01"},
            {"tick": 6260, "object": 900, "see": "The finished track gives way to silence", "music": "Game_Silent"},
            {"tick": 6650, "object": 900, "see": "The 210 s timer starts the second track", "music": "Game_USA_02"}
        ]
    }));
}

/// The GLA Stealth general's skirmish starts (its supply stash's GrantTemporaryStealth
/// loads). Camo Netting (5 s) on the Command Center's StealthUpgrade stealths it the
/// next frame: nothing it did reset StealthDelay.
#[test]
fn gla_stealth_general_starts_and_camo_nets_its_command_center() {
    play(json!({
        "map_objects": true,
        "allowed_boundaries": [],
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionGLAStealthGeneral", "start": 1},
            {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}]},
        "messages": [
            [10, 1, {"type": "create_selected_group", "new_group": true, "objects": [143]}],
            [11, 1, {"type": "queue_upgrade", "upgrade": "Upgrade_GLACamoNetting"}],
        ],
        "expect": [
            {"tick": 5, "object": 143, "see": "the Stealth Command Center stands", "unit": "Slth_GLACommandCenter", "stealthed": false},
            {"tick": 161, "object": 143, "see": "netting finished", "queued": 0, "stealthed": false},
            {"tick": 162, "object": 143, "see": "StealthUpgrade gives CAN_STEALTH; nothing delays it", "stealthed": true},
        ],
    }));
}

/// The 7a replay criterion: a human player's orders are queued live into a stock
/// skirmish against the USA AI (selection, attack move, construction, production, a
/// rally point, a move and a stop), as the game client's input does. The command list the
/// world recorded is written into the scenario as JSON text, read back and executed in
/// a fresh world, which reaches the same checksum every 500 frames. Without the orders
/// the match differs.
#[test]
fn recorded_skirmish_orders_replay_in_a_fresh_world() {
    let Some(vfs) = vfs() else {
        return;
    };
    let until = 6000;
    let aim = json!({"relative_angle": 0.0, "aim_delta": 0.0, "preventing_aim": false});
    let scenario = json!({
        "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "seed": 7, "tick_limit": until,
        "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
        "map_objects": true,
        "skirmish": {"money": 10000, "players": [{"player": 1, "template": "FactionAmerica", "start": 1}, {"player": 2, "template": "FactionAmerica", "start": 2, "ai": true}]},
        "objects": [
            {"id": 900, "player": 1, "unit": "AmericaTankCrusader", "position": [1100.0, 800.0, 0.0], "aim_inputs": aim, "module_tags": null},
            {"id": 901, "player": 1, "unit": "AmericaTankCrusader", "position": [1140.0, 800.0, 0.0], "aim_inputs": aim, "module_tags": null},
            {"id": 902, "player": 1, "unit": "AmericaTankCrusader", "position": [1180.0, 800.0, 0.0], "aim_inputs": aim, "module_tags": null},
            {"id": 903, "player": 1, "unit": "AmericaVehicleDozer", "position": [1100.0, 700.0, 0.0], "aim_inputs": aim, "module_tags": null},
            {"id": 904, "player": 1, "unit": "AmericaWarFactory", "position": [1350.0, 600.0, 0.0], "aim_inputs": aim, "module_tags": null},
            {"id": 905, "player": 1, "unit": "AmericaVehicleHumvee", "position": [1200.0, 750.0, 0.0], "aim_inputs": aim, "module_tags": null},
        ],
        "messages": [],
    });
    let orders = [
        (
            1,
            json!({"type": "create_selected_group", "new_group": true, "objects": [900, 901, 902]}),
        ),
        (
            2,
            json!({"type": "do_attack_move_to", "position": [1011.0, 2103.0, 0.0]}),
        ),
        (
            5,
            json!({"type": "create_selected_group", "new_group": true, "objects": [903]}),
        ),
        (
            6,
            json!({"type": "dozer_construct", "unit": "AmericaPowerPlant", "position": [1200.0, 450.0, 0.0], "angle": 0.0}),
        ),
        (
            10,
            json!({"type": "create_selected_group", "new_group": true, "objects": [904]}),
        ),
        (
            11,
            json!({"type": "queue_unit_create", "unit": "AmericaTankCrusader", "production_id": 1}),
        ),
        (
            12,
            json!({"type": "set_rally_point", "object": 904, "position": [1300.0, 900.0, 0.0]}),
        ),
        (
            700,
            json!({"type": "create_selected_group", "new_group": true, "objects": [905]}),
        ),
        (
            701,
            json!({"type": "do_move_to", "position": [1500.0, 1300.0, 0.0]}),
        ),
        (1200, json!({"type": "do_stop"})),
        (
            2500,
            json!({"type": "queue_unit_create", "unit": "AmericaVehicleHumvee", "production_id": 2}),
        ),
    ];
    let fresh = |scenario: &serde_json::Value| {
        rgenerals_scenario::load_value(vfs, scenario.clone())
            .unwrap()
            .initial
    };
    let run = |world: &mut rgenerals_scenario::World, live: bool| {
        let mut sums = vec![];
        while world.tick() < until {
            for (tick, message) in &orders {
                if live && *tick == world.tick() {
                    let record = json!({"tick": tick, "player": 1, "message": message});
                    let record = serde_json::from_value(record).unwrap();
                    world.core_mut().queue_message(record).unwrap();
                }
            }
            world.step(|_| {});
            if world.tick().is_multiple_of(500) {
                sums.push(world.checksum());
            }
        }
        sums
    };
    let mut live = fresh(&scenario);
    let played = run(&mut live, true);
    assert_eq!(live.core().messages().len(), orders.len());
    let mut recorded = scenario.clone();
    recorded["messages"] = serde_json::to_value(live.core().messages()).unwrap();
    let text = serde_json::to_string(&recorded).unwrap();
    let mut replay = fresh(&serde_json::from_str(&text).unwrap());
    assert_eq!(run(&mut replay, false), played);
    assert_eq!(replay.core().messages(), live.core().messages());
    assert!(
        replay.core().boundaries().is_empty(),
        "{:?}",
        replay.core().boundaries()
    );
    let mut idle = fresh(&scenario);
    assert_ne!(run(&mut idle, false).last(), played.last());
}

/// The official multiplayer maps of maps/MapCache.ini (`isMultiplayer` and
/// `isOfficial`), by installed path.
fn stock_skirmish_maps(vfs: &rgenerals_assets::vfs::VirtualFileSystem) -> Vec<String> {
    let text = String::from_utf8_lossy(&vfs.read("maps/mapcache.ini").unwrap()).into_owned();
    let mut maps = vec![];
    let (mut name, mut multiplayer, mut official) = (String::new(), false, false);
    for line in text.lines().map(str::trim) {
        if let Some(n) = line.strip_prefix("MapCache ") {
            (name, multiplayer, official) = (n.trim().to_ascii_lowercase(), false, false);
        } else if let Some((key, value)) = line.split_once('=') {
            let yes = value.trim().eq_ignore_ascii_case("yes");
            match key.trim() {
                "isMultiplayer" => multiplayer = yes,
                "isOfficial" => official = yes,
                _ => {}
            }
        } else if line.eq_ignore_ascii_case("END") && multiplayer && official {
            // MapCache keys escape bytes as `_XX` hex.
            let mut path = String::new();
            let mut rest = name.as_str();
            while let Some(at) = rest.find('_') {
                path += &rest[..at];
                let hex = rest
                    .get(at + 1..at + 3)
                    .and_then(|h| u8::from_str_radix(h, 16).ok());
                match hex {
                    Some(b) => {
                        path.push(b as char);
                        rest = &rest[at + 3..];
                    }
                    None => {
                        path.push('_');
                        rest = &rest[at + 1..];
                    }
                }
            }
            path += rest;
            maps.push(path.replace('\\', "/"));
        }
    }
    maps.sort();
    maps.dedup();
    maps
}

/// Each stock skirmish map's backlog (`rgenerals_scenario::map_gaps`): what loading it
/// with two USA AI players reaches that is not ported, its map objects' modules, the
/// objects they create, its scripts' conditions and actions, or the reason it does not
/// start, most-reached first with the number of templates or scripts reaching it. A
/// map's gameplay is complete when its list is empty; porting a gap shrinks the lists,
/// and this table is updated with them.
#[test]
fn map_backlogs() {
    let Some(vfs) = vfs() else { return };
    let mut actual = String::new();
    for map in stock_skirmish_maps(vfs) {
        let gaps = rgenerals_scenario::map_gaps(vfs, &map).unwrap();
        let mut ranked: Vec<(&String, usize)> = gaps.iter().map(|(g, t)| (g, t.len())).collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        actual += &format!("{map}\n");
        for (gap, count) in ranked {
            actual += &format!("    {count:>3} {gap}\n");
        }
    }
    assert_eq!(actual, &MAP_BACKLOGS[1..], "\n{actual}");
}

const MAP_BACKLOGS: &str = r"
maps/alpine assault/alpine assault.map
maps/armored fury/armored fury.map
maps/barrenbadlands/barrenbadlands.map
maps/bear town beatdown/bear town beatdown.map
maps/bitter winter/bitter winter.map
maps/bombardment beach/bombardment beach.map
maps/cairo commandos/cairo commandos.map
maps/dark mountain/dark mountain.map
maps/dark night/dark night.map
maps/death valley/death valley.map
maps/defcon6/defcon6.map
maps/desert fury/desert fury.map
maps/destruction station/destruction station.map
maps/dogsofwar/dogsofwar.map
maps/dust devil/dust devil.map
maps/eastern everglades/eastern everglades.map
maps/el scorcho/el scorcho.map
maps/fallen empire/fallen empire.map
maps/final crusade/final crusade.map
maps/flash effect/flash effect.map
maps/flash fire/flash fire.map
maps/floodedplains/floodedplains.map
maps/forgottenforestzh/forgottenforestzh.map
maps/fortress avalanche/fortress avalanche.map
maps/free fire zone/free fire zone.map
maps/golden oasis/golden oasis.map
maps/green pastures/green pastures.map
maps/heartland shield/heartland shield.map
maps/homeland alliance/homeland alliance.map
maps/hostile dawn/hostile dawn.map
maps/iron dragon/iron dragon.map
maps/killing fields/killing fields.map
maps/leipzig lowlands/leipzig lowlands.map
maps/lights out/lights out.map
maps/lone eagle/lone eagle.map
maps/manic aggression/manic aggression.map
maps/mountain guns/mountain guns.map
maps/mountainfox/mountainfox.map
maps/northamerica/northamerica.map
maps/overland/overland.map
maps/red rock/red rock.map
maps/rocky rampage/rocky rampage.map
maps/rogue agent/rogue agent.map
maps/sand serpent/sand serpent.map
maps/scorched earth/scorched earth.map
maps/seaside mutiny/seaside mutiny.map
maps/silent river/silent river.map
maps/thefrontline/thefrontline.map
maps/tournament city/tournament city.map
maps/tournament continent/tournament continent.map
maps/tournament desert/tournament desert.map
maps/tournament island/tournament island.map
maps/tournament lake/tournament lake.map
maps/tournament plains/tournament plains.map
maps/tournament tundra/tournament tundra.map
maps/tournament urban/tournament urban.map
maps/tournamenta/tournamenta.map
maps/tournamentb/tournamentb.map
maps/twilight flame/twilight flame.map
maps/victory valley/victory valley.map
maps/wasteland warlords/wasteland warlords.map
maps/whiteout/whiteout.map
maps/winding river/winding river.map
maps/winter wolf/winter wolf.map
";

/// Each Campaign.ini mission's backlog (`rgenerals_scenario::mission_gaps`): what loading
/// the map with its own sides, as the shell starts the mission, reaches that is not
/// ported, in the `map_backlogs` format. A mission's gameplay is complete when its
/// list is empty.
#[test]
fn mission_backlogs() {
    let Some(vfs) = vfs() else { return };
    let text = String::from_utf8_lossy(&vfs.read("data/ini/campaign.ini").unwrap()).into_owned();
    let mut maps: Vec<String> = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("Map "))
        .map(|m| {
            m.trim_start_matches([' ', '='])
                .trim()
                .replace('\\', "/")
                .to_ascii_lowercase()
        })
        .collect();
    maps.sort();
    maps.dedup();
    let mut actual = String::new();
    for map in maps {
        let gaps = rgenerals_scenario::mission_gaps(vfs, &map).unwrap();
        let mut ranked: Vec<(&String, usize)> = gaps.iter().map(|(g, t)| (g, t.len())).collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        actual += &format!("{map}\n");
        for (gap, count) in ranked {
            actual += &format!("    {count:>3} {gap}\n");
        }
    }
    assert_eq!(actual, &MISSION_BACKLOGS[1..], "\n{actual}");
}

const MISSION_BACKLOGS: &str = r"
maps/campeademo/campeademo.map
      1 start: virtual file not found: maps/campeademo/campeademo.map
maps/gc_airgeneral/gc_airgeneral.map
maps/gc_chemgeneral/gc_chemgeneral.map
maps/gc_chinaboss/gc_chinaboss.map
maps/gc_lasergeneral/gc_lasergeneral.map
maps/gc_nukegeneral/gc_nukegeneral.map
maps/gc_stealth/gc_stealth.map
maps/gc_superweaponsgeneral/gc_superweaponsgeneral.map
maps/gc_tankgeneral/gc_tankgeneral.map
maps/md_chi01/md_chi01.map
maps/md_chi02/md_chi02.map
maps/md_chi03/md_chi03.map
maps/md_chi04/md_chi04.map
maps/md_chi05/md_chi05.map
maps/md_gla01/md_gla01.map
maps/md_gla02/md_gla02.map
maps/md_gla03/md_gla03.map
maps/md_gla04/md_gla04.map
maps/md_gla05/md_gla05.map
maps/md_usa01/md_usa01.map
maps/md_usa02/md_usa02.map
maps/md_usa03/md_usa03.map
maps/md_usa04/md_usa04.map
maps/md_usa05/md_usa05.map
maps/training01/training01.map
";

/// Source-derived SpawnBehavior::shouldTryToSpawn: only the neutral player's spawners
/// wait. The Toxin General's challenge places its Stinger Sites for the AIOpponent
/// map side, and each fills with its three soldiers.
#[test]
fn a_challenge_opponents_stinger_sites_fill_with_soldiers() {
    let Some(vfs) = vfs() else { return };
    let scenario = json!({
        "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "seed": 1, "tick_limit": 120,
        "terrain": {"map": "maps/gc_chemgeneral/gc_chemgeneral.map", "active_boundary": 0},
        "challenge": {"template": "FactionAmericaAirForceGeneral"},
        "map_objects": true, "map_sides": true, "objects": [], "messages": [],
    });
    let mut world = rgenerals_scenario::load_value(vfs, scenario)
        .unwrap()
        .initial;
    for _ in 0..120 {
        world.step(|_| {});
    }
    let core = world.core();
    let count = |name: &str| {
        core.objects()
            .filter(|o| core.templates()[o.template].name == name)
            .count()
    };
    let sites = count("Chem_GLAStingerSite");
    assert!(sites > 0);
    assert_eq!(count("Chem_GLAInfantryStingerSoldier"), 3 * sites);
}

/// Source-derived Player::friend_applyDifficultyBonusesForObject in a single-player
/// game: on Easy the human's objects gain HumanSoloPlayerHealthBonus_Easy (150%,
/// ratio kept) and SOLO_HUMAN_EASY, the computer's SOLO_AI_EASY (80% rate of fire).
/// The mission's scripts are replaced, since its intro cinematic turns the bonuses
/// off (OBJECT_ALLOW_BONUSES) until it ends.
#[test]
fn campaign_easy_difficulty_bonuses() {
    play(json!({
        "terrain": {"map": "maps/md_usa01/md_usa01.map", "active_boundary": 0},
        "map_objects": true,
        "map_sides": true,
        "difficulty": "easy",
        "scripts": [],
        "expect": [
            {"tick": 2, "object": 803, "see": "A Humvee has half again its health", "player": 1002, "health": 360.0, "bonuses": ["SOLO_HUMAN_EASY"]},
            {"tick": 2, "object": 35, "see": "and the computer's objects fire slower", "player": 1003, "bonuses": ["SOLO_AI_EASY"]},
        ],
    }));
}

/// Source-derived GameLogic::startNewGame outside a skirmish (the shell map): no
/// prepareForMP_or_Skirmish, so the map's sides keep their own teams and script lists,
/// and each player starts with DefaultStartingCash for lack of a StartMoney. Its
/// scripts set GLA infantry and USA aircraft along waypoint paths as individuals
/// (NAMED_FOLLOW_WAYPOINTS, TEAM_FOLLOW_WAYPOINTS) and Tomahawks guarding (TEAM_GUARD);
/// CREATE_REINFORCEMENT_TEAM lines up a new GLA infantry team, and
/// CREATE_NAMED_ON_TEAM_AT_WAYPOINT a Chinook its Rangers board.
#[test]
fn shell_map_keeps_its_sides_teams_and_scripts() {
    play(json!({
        "terrain": {"map": "maps/shellmapmd/shellmapmd.map", "active_boundary": 0},
        "map_objects": true,
        "map_sides": true,
        "expect": [
            {"tick": 1, "object": 1, "see": "A China tank stays on PlyrChina's team", "player": 1004, "team": "teamPlyrChina", "money": 10000},
            {"tick": 1, "object": 60, "see": "A GLA rebel keeps its map team", "player": 1003, "team": "GLA_Infantry_Four", "money": 10000},
            {"tick": 1, "object": 30, "see": "Scenery belongs to the civilian side", "player": 1001, "team": "teamPlyrCivilian"},
            {"tick": 30, "object": 50, "see": "A terrorist sets off along its path", "state": "AI_FOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS", "near": [1114, 621]},
            {"tick": 300, "object": 50, "see": "and is further along it", "state": "AI_FOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS", "near": [1242, 585]},
            {"tick": 300, "object": 91, "see": "A Chinook flies its path", "state": "AI_FOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS", "near": [1460, 226]},
            {"tick": 300, "object": 210, "see": "A Tomahawk guards where it stands", "state": "AI_GUARD", "near": [1385, 1259], "within": 5},
            {"tick": 300, "object": 287, "see": "A reinforcement rebel follows the GLA path", "team": "GLA_Infantry_One", "unit": "GLAInfantryRebel", "state": "AI_FOLLOW_WAYPOINT_PATH_AS_INDIVIDUALS"},
            {"tick": 300, "object": 307, "see": "A Ranger rides the created Chinook", "team": "CopterDrops", "inside": 306},
            {"tick": 30, "object": 299, "see": "A Combat Cycle panics along its jump path", "team": "Combat_Cycles", "state": "AI_PANIC"},
            {"tick": 30, "object": 283, "see": "A raider van panics along its path", "team": "SouthWest Attacks", "state": "AI_PANIC"},
        ],
    }));
}

/// The shell map's battleship bombardment (`Fire Spot One`..`Six`): each script
/// creates an AmericaBattleshipBogusTarget at the next `Target_N` waypoint for
/// Battleship_One to shell, and NAMED_KILLs the previous one. Its InvulnerableArmor
/// shrugs off the shells, but Object::kill's unresistable damage reaches
/// FireWeaponWhenDamagedBehavior::onDamage, so BattleshipTargetDamagedWeapon (100
/// within 30) blasts the beach while the ImmortalBody target stays.
#[test]
fn shell_map_battleship_targets_blast_the_beach() {
    play(json!({
        "terrain": {"map": "maps/shellmapmd/shellmapmd.map", "active_boundary": 0},
        "map_objects": true,
        "map_sides": true,
        "objects": [{"id": 900, "player": 1003, "unit": "GLAInfantryRebel",
            "position": [1318.2, 500.0, 0.0], "team": "teamPlyrGLA"}],
        "expect": [
            {"tick": 100, "object": 900, "see": "A rebel stands on Target_2", "health": 120},
            {"tick": 300, "object": 900, "see": "The blast at Target_2 hits it", "max_health": 20, "near": [1318, 500]},
        ],
    }));
}

/// Source-derived GameLogic::startNewGame on an obsolete map (Generals' GLA08): an
/// object without `originalOwner` reads the empty name (Dict::getAsciiString) and joins
/// the neutral default team (PlayerList::validateTeam); a team asking for more
/// Battlemasters than its maximum still loads, as AIPlayer only skips its negative
/// optional count.
#[test]
fn obsolete_mission_objects_without_owner_are_neutral() {
    play(json!({
        "terrain": {"map": "maps/gla08/gla08.map", "active_boundary": 0},
        "map_objects": true,
        "map_sides": true,
        "difficulty": "hard",
        "scripts": [],
        "expect": [
            {"tick": 1, "object": 121, "see": "An ownerless civilian is neutral", "unit": "GenericMale01", "player": 1000, "team": "team"},
        ],
    }));
}

/// doTransferTeamToPlayer hands over PlyrGLA's default team: a GLA Technical on
/// another team still answers to PlyrGLA, but the debris its death creates on
/// PlyrGLA's default team (ObjectCreationList's getDefaultTeam) is now China's, the
/// team's controlling player (Object::getControllingPlayer).
#[test]
fn debris_follows_a_transferred_default_team() {
    let script = json!({
        "name": "Hand over", "active": true, "one_shot": true, "easy": true,
        "normal": true, "hard": true, "subroutine": false, "delay_seconds": 0,
        "conditions": [[{"type": "true"}]],
        "actions": [
            {"type": "transfer_team", "team": "teamPlyrGLA", "player": "PlyrChina"},
            {"type": "team_kill", "team": "GLA_Infantry_Four"},
        ],
        "false_actions": [],
    });
    play(json!({
        "terrain": {"map": "maps/shellmapmd/shellmapmd.map", "active_boundary": 0},
        "map_objects": true,
        "map_sides": true,
        "objects": [{"id": 900, "player": 1003, "unit": "GLAVehicleTechnicalChassisOne",
            "position": [1114.0, 621.0, 0.0], "team": "GLA_Infantry_Four"}],
        "scripts": [{"player": 1003, "difficulty": "normal", "scripts": [script], "groups": []}],
        "allowed_boundaries": [],
        "expect": [
            {"tick": 3, "object": 900, "see": "The Technical dies", "player": 1003, "health": 0},
            {"tick": 3, "object": 901, "see": "Its debris is China's, on GLA's old team", "unit": "GenericDebris", "player": 1004, "team": "teamPlyrGLA"},
        ],
    }));
}

/// A stock skirmish AI's Normal landmarks on Tournament Desert (faction mirror, $10000).
struct Landmarks {
    /// The `1st Power Plant` / `Supply Center` script (CONDITION_TRUE, no delay).
    first: String,
    /// BUILT_BY_PLAYER scripts: once a structure stands, these are queued.
    after: Vec<(String, Vec<String>)>,
    /// How long a queued structure may wait: one 2-second `m_buildDelay`, plus,
    /// against a USA mirror, the 390-frame life of the enemy's `USA Sat Scan`
    /// SpySatellitePing (isLocationSafe does not skip INERT objects).
    slack: u32,
    /// GLA's frame-1 `Barracks - N`, which waits for a second worker.
    second_worker: Option<String>,
    /// Buildings the Normal scripts never queue (stock data).
    never: Vec<String>,
    /// Prerequisite structures the first wave's units wait for.
    wave_gate: Vec<String>,
}

/// The base faction's landmarks with a general's template prefix.
fn landmarks(side: &str, prefix: &str) -> Landmarks {
    let n = |s: &str| format!("{prefix}{side}{s}");
    let slack = if side == "America" { 60 + 390 } else { 60 };
    let (first, after, second_worker) = match side {
        "GLA" => (
            n("SupplyStash"),
            vec![(n("SupplyStash"), vec![n("ArmsDealer")])],
            Some(n("Barracks")),
        ),
        _ => (
            n("PowerPlant"),
            vec![
                (n("PowerPlant"), vec![n("SupplyCenter"), n("Barracks")]),
                (n("SupplyCenter"), vec![n("WarFactory")]),
            ],
            None,
        ),
    };
    Landmarks {
        first,
        after,
        slack,
        second_worker,
        never: vec![],
        wave_gate: vec![],
    }
}

/// Plays the faction's stock AI against itself (Normal) and checks, for both
/// players, landmark windows derived from the skirmish scripts and the original
/// AI source rather than from rgenerals's runs:
/// - First structures: the first-building script fires on frame 1 and
///   AIPlayer's `m_structureTimer(2)` lets it start on frame 2. A
///   BUILT_BY_PLAYER follow-up starts within the slack after its trigger
///   finishes. GLA's frame-1 barracks waits for a second worker (a produced
///   dozer resets the delay).
/// - First team: `_*_1ST_WAVE_N` teams need `_ESCALATION` >= 5. The 10-second
///   escalation script first runs within 0-2 s, so no member (built or
///   recruited) joins before frame 1200. The team forms before the first
///   attack, unless its units need a gate structure (the Stealth General's
///   Palace); a newly selected team recruits idle units at once. The condition
///   also wants `_ATTACK_WAVE` <= 1, so a gated wave never forms when the
///   counter passes 1 before the gate is done.
/// - First attack: `_ESCALATION` reaches 15 within [4200, 4260]. The 5-second
///   `Attack Wave 1 Set` then sets `_ATTACK_WAVE` 1. The 90-second
///   `Attack Wave 1 Execute` first ran within 0-2 s, so `_LAUNCH_ATTACK` rises
///   within [5400, 5460]. A one-frame SET_TIMER and `Reset Attack Flag` clear it
///   on the next frame, and it rises again 2700 frames later.
fn stock_ai_landmarks(l: Landmarks, faction: &str) {
    let Some(vfs) = vfs() else { return };
    let horizon = if l.wave_gate.is_empty() { 5500 } else { 15000 };
    let scenario = json!({
        "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "seed": 1, "tick_limit": horizon + 1,
        "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
        "objects": [], "messages": [], "map_objects": true,
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": faction, "start": 1, "ai": true, "difficulty": "medium"},
            {"player": 2, "template": faction, "start": 2, "ai": true, "difficulty": "medium"}]},
    });
    let mut w = rgenerals_scenario::load_value(vfs, scenario)
        .unwrap()
        .initial;
    let wave: std::collections::BTreeSet<usize> = w
        .core()
        .team_system()
        .unwrap()
        .specs
        .iter()
        .filter(|s| s.condition.contains("_1ST_WAVE_N"))
        .map(|s| s.prototype)
        .collect();
    type Frames = std::collections::BTreeMap<String, u32>;
    let mut started: [Frames; 2] = Default::default();
    let mut done: [Frames; 2] = Default::default();
    let mut first_wave: [Option<(u32, usize)>; 2] = [None; 2];
    let mut second_worker = [None; 2];
    let mut launches: [Vec<u32>; 2] = Default::default();
    // The first frame `_ATTACK_WAVE` passes 1, closing the first-wave condition.
    let mut later_wave: [Option<u32>; 2] = [None; 2];
    while w.tick() < horizon {
        w.step(|_| {});
        let core = w.core();
        let tick = w.tick();
        let flags = &core.script_engine().unwrap().flags;
        for p in 0..2 {
            let name = format!("_LAUNCH_ATTACK{p}");
            if flags.iter().any(|f| f.0 == name && f.1) {
                launches[p].push(tick);
            }
            let wave_counter = format!("_ATTACK_WAVE{p}");
            if later_wave[p].is_none()
                && core
                    .script_engine()
                    .unwrap()
                    .counters
                    .iter()
                    .any(|c| c.name == wave_counter && c.value > 1)
            {
                later_wave[p] = Some(tick);
            }
            let mut dozers = 0;
            for o in core
                .objects()
                .filter(|o| o.actor.player == p as u32 + 1 && o.actor.health > 0.0)
            {
                let t = &core.templates()[o.template];
                if t.is_kind_of("STRUCTURE") {
                    started[p].entry(t.name.clone()).or_insert(tick);
                    if core.construction_percent(o.actor.id) < 0.0 {
                        done[p].entry(t.name.clone()).or_insert(tick);
                    }
                } else if t.is_kind_of("DOZER") {
                    dozers += 1;
                } else if first_wave[p].is_none() && o.team.is_some_and(|team| wave.contains(&team))
                {
                    first_wave[p] = Some((tick, o.template));
                }
            }
            if dozers >= 2 && second_worker[p].is_none() {
                second_worker[p] = Some(tick);
            }
        }
    }
    let core = w.core();
    for p in 0..2 {
        let at = |m: &Frames, n: &String| {
            *m.get(n)
                .unwrap_or_else(|| panic!("{faction} p{p}: no {n} in {m:?}"))
        };
        let first = at(&started[p], &l.first);
        assert!(first <= 2, "{faction} p{p}: {} started at {first}", l.first);
        for (trigger, follow) in &l.after {
            let ready = at(&done[p], trigger);
            for n in follow {
                let s = at(&started[p], n);
                assert!(
                    (ready..=ready + l.slack).contains(&s),
                    "{faction} p{p}: {n} started at {s}, {trigger} done at {ready}"
                );
            }
        }
        if let Some(n) = &l.second_worker {
            let worker = second_worker[p].unwrap();
            let s = at(&started[p], n);
            assert!(
                (worker..=worker + l.slack).contains(&s),
                "{faction} p{p}: {n} started at {s}, second worker at {worker}"
            );
        }
        for n in &l.never {
            assert!(
                !started[p].contains_key(n),
                "{faction} p{p}: the Normal scripts never queue {n}"
            );
        }
        let launch = launches[p][0];
        assert!(
            (5400..=5460).contains(&launch),
            "{faction} p{p}: first attack launched at {launch}"
        );
        assert!(
            launches[p].get(1).is_none_or(|&next| next == launch + 2700),
            "{faction} p{p}: launches {:?}",
            launches[p]
        );
        // A gated first wave whose gate finishes after `_ATTACK_WAVE` passes 1 never
        // forms: its condition wants `_ATTACK_WAVE` <= 1.
        let gate_ready = l.wave_gate.iter().map(|g| at(&done[p], g)).max();
        if first_wave[p].is_none()
            && let (Some(ready), Some(closed)) = (gate_ready, later_wave[p])
        {
            assert!(
                closed <= ready,
                "{faction} p{p}: wave condition closed at {closed}, gate done at {ready}"
            );
            continue;
        }
        let (team_at, unit) = first_wave[p]
            .unwrap_or_else(|| panic!("{faction} p{p}: no first-wave team by {horizon}"));
        let unit = &core.templates()[unit].name;
        assert!(
            team_at >= 1200,
            "{faction} p{p}: first wave {unit} at {team_at}"
        );
        if l.wave_gate.is_empty() {
            assert!(
                team_at < launch,
                "{faction} p{p}: first wave unit at {team_at}, launch {launch}"
            );
        }
        for g in &l.wave_gate {
            let ready = at(&done[p], g);
            assert!(
                team_at >= ready,
                "{faction} p{p}: first wave unit at {team_at}, {g} done at {ready}"
            );
        }
    }
}

#[test]
fn usa_ai_landmarks() {
    stock_ai_landmarks(landmarks("America", ""), "FactionAmerica");
}

#[test]
fn air_force_ai_landmarks() {
    stock_ai_landmarks(
        landmarks("America", "AirF_"),
        "FactionAmericaAirForceGeneral",
    );
}

#[test]
fn laser_ai_landmarks() {
    stock_ai_landmarks(landmarks("America", "Lazr_"), "FactionAmericaLaserGeneral");
}

/// `USA Barracks - N` waits for SupW_AmericaBarracks itself, so the SuperWeapon
/// General's Normal AI never queues a barracks; only the Supply Center follows the plant.
#[test]
fn superweapon_ai_landmarks() {
    let mut l = landmarks("America", "SupW_");
    l.after[0].1.pop();
    l.never.push("SupW_AmericaBarracks".into());
    stock_ai_landmarks(l, "FactionAmericaSuperWeaponGeneral");
}

#[test]
fn china_ai_landmarks() {
    stock_ai_landmarks(landmarks("China", ""), "FactionChina");
}

#[test]
fn tank_ai_landmarks() {
    stock_ai_landmarks(landmarks("China", "Tank_"), "FactionChinaTankGeneral");
}

#[test]
fn nuke_ai_landmarks() {
    stock_ai_landmarks(landmarks("China", "Nuke_"), "FactionChinaNukeGeneral");
}

#[test]
fn infantry_ai_landmarks() {
    stock_ai_landmarks(landmarks("China", "Infa_"), "FactionChinaInfantryGeneral");
}

#[test]
fn gla_ai_landmarks() {
    stock_ai_landmarks(landmarks("GLA", ""), "FactionGLA");
}

#[test]
fn demolition_ai_landmarks() {
    stock_ai_landmarks(landmarks("GLA", "Demo_"), "FactionGLADemolitionGeneral");
}

#[test]
fn toxin_ai_landmarks() {
    stock_ai_landmarks(landmarks("GLA", "Chem_"), "FactionGLAToxinGeneral");
}

/// The Stealth General's `GLA N 1ST Wave Attack` needs Slth_GLAVehicleBombTruck,
/// which needs a Palace, so its first wave forms after the first attack launches.
#[test]
fn stealth_ai_landmarks() {
    let mut l = landmarks("GLA", "Slth_");
    l.wave_gate.push("Slth_GLAPalace".into());
    stock_ai_landmarks(l, "FactionGLAStealthGeneral");
}

/// Batch AI suites: Hard USA against Hard China on Tournament Desert, two seeds in
/// both seat orders to frame 3,000, played twice, give the same report; each game
/// differs from the others, and no game is decided that early.
#[test]
fn an_ai_suite_repeats_over_seeds_and_seat_swaps() {
    use rgenerals_scenario::suite::{Suite, SuiteSeat};
    let Some(vfs) = vfs() else {
        return;
    };
    let seat = |template: &str| SuiteSeat {
        template: template.into(),
        difficulty: rgenerals_scenario::SkirmishDifficulty::Hard,
        team: None,
    };
    let suite = Suite {
        map: "maps/tournament desert/tournament desert.map".into(),
        money: 10000,
        seats: vec![seat("FactionAmerica"), seat("FactionChina")],
        seeds: vec![1, 2],
        rotate_starts: true,
        frame_limit: 3000,
    };
    let report = suite.play(vfs).unwrap();
    assert_eq!(report, suite.play(vfs).unwrap(), "the suite repeats");
    let starts: Vec<_> = report
        .games
        .iter()
        .map(|g| (g.seed, g.starts.clone()))
        .collect();
    assert_eq!(
        starts,
        [
            (1, vec![1, 2]),
            (1, vec![2, 1]),
            (2, vec![1, 2]),
            (2, vec![2, 1])
        ]
    );
    let mut crcs: Vec<u32> = report.games.iter().map(|g| g.crc).collect();
    crcs.sort_unstable();
    crcs.dedup();
    assert_eq!(crcs.len(), 4, "every seed and seat order plays differently");
    assert_eq!((report.undecided, report.wins.clone()), (4, vec![0, 0]));
    for game in &report.games {
        assert_eq!(game.frames, 3000);
        assert!(game.scores.iter().all(|&s| s > 0), "{game:?}");
    }
}

/// Local integration step cost: two hard stock AIs (America and China) build up and
/// fight for ten minutes. The host times each `World::step` (outside the world) and
/// prints, every game minute, the objects, the average and slowest step and the most
/// pathfind cells one frame searched (`m_cumulativeCellsAllocated`). Timing varies by
/// machine and is printed, not asserted; sample this test to find where the
/// simulation spends its time (docs/GAME.md#frame-cost).
#[test]
fn hard_ais_step_cost() {
    let Some(vfs) = vfs() else { return };
    const TICKS: u32 = 18000;
    let scenario = json!({
        "schema_version": 2, "rules": rgenerals_sim::RULES, "seed": 1, "tick_limit": TICKS,
        "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
        "map_objects": true, "objects": [], "messages": [],
        "skirmish": {"money": 10000, "players": [
            {"player": 1, "template": "FactionAmerica", "start": 1, "ai": true, "difficulty": "hard"},
            {"player": 2, "template": "FactionChina", "start": 2, "ai": true, "difficulty": "hard"}]},
    });
    let mut world = rgenerals_scenario::load_value(vfs, scenario)
        .unwrap()
        .initial;
    let (mut total, mut worst, mut cells) = (std::time::Duration::ZERO, (0.0, 0), 0);
    let all = std::time::Instant::now();
    for tick in 1..=TICKS {
        let start = std::time::Instant::now();
        world.step(|_| {});
        let spent = start.elapsed();
        total += spent;
        let ms = spent.as_secs_f64() * 1e3;
        if ms > worst.0 {
            worst = (ms, tick);
        }
        let core = world.core();
        cells = cells.max(core.pathfinder().map_or(0, |p| p.cumulative_cells()));
        if tick % 1800 == 0 {
            eprintln!(
                "T{tick} objects {} | avg step {:.2} ms, worst T{} {:.1} ms, most pathfind cells {cells}",
                core.objects().count(),
                total.as_secs_f64() * 1e3 / 1800.0,
                worst.1,
                worst.0,
            );
            (total, worst, cells) = (std::time::Duration::ZERO, (0.0, 0), 0);
        }
    }
    eprintln!("{TICKS} ticks in {:.1} s", all.elapsed().as_secs_f64());
    assert_eq!(world.tick(), TICKS);
}

/// Each official map played: two stock AIs (a faction pair rotated over the maps, at
/// starts 1 and 2, Medium) play it with its map objects for 48,000 frames. Lists per
/// map the unported boundaries the match reaches (`World::boundaries`, by note with
/// the frames reaching it), a skirmish AI that never builds up (ScoreKeeper at most
/// 2,000; an idle player keeps 200) or why it fails, most reached first. A general
/// on a map whose embedded skirmish sides lack its Side is no skirmish AI: as in
/// `Player::initFromDict`, it quietly becomes a human-type player and stays idle (GLA
/// Toxin on Armored Fury, GLA Demolition on Scorched Earth). A map plays through when it
/// is not listed; porting a gap shrinks the lists, and this table is updated with them.
#[test]
#[ignore = "48,000-frame AI match; run with --ignored when AI or script code changes"]
fn map_match_backlogs() {
    let Some(vfs) = vfs() else { return };
    const FACTIONS: [&str; 12] = [
        "FactionAmerica",
        "FactionChina",
        "FactionGLA",
        "FactionAmericaSuperWeaponGeneral",
        "FactionChinaTankGeneral",
        "FactionGLAToxinGeneral",
        "FactionAmericaLaserGeneral",
        "FactionChinaInfantryGeneral",
        "FactionGLADemolitionGeneral",
        "FactionAmericaAirForceGeneral",
        "FactionChinaNukeGeneral",
        "FactionGLAStealthGeneral",
    ];
    let maps = stock_skirmish_maps(vfs);
    let play = |i: usize, map: &str| -> String {
        let players = [FACTIONS[i % 12], FACTIONS[(i + 4) % 12]];
        let ai = |player: u32, template: &str| json!({"player": player, "template": template, "start": player, "ai": true, "difficulty": "medium"});
        let scenario = json!({
            "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
            "seed": 1, "tick_limit": 48000,
            "terrain": {"map": map, "active_boundary": 0},
            "map_objects": true,
            "skirmish": {"money": 10000, "players": [ai(1, players[0]), ai(2, players[1])]},
            "objects": [], "messages": [],
        });
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut world = match rgenerals_scenario::load_value(vfs, scenario) {
                Ok(p) => p.initial,
                Err(e) => return vec![format!("start: {e}")],
            };
            while world.tick() < 48000 {
                world.step(|_| {});
            }
            let mut notes: std::collections::BTreeMap<String, usize> = Default::default();
            for b in world.core().boundaries() {
                *notes.entry(b.note.to_string()).or_default() += 1;
            }
            let mut ranked: Vec<_> = notes.into_iter().collect();
            ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            let mut lines: Vec<String> = ranked
                .into_iter()
                .map(|(n, c)| format!("{c:>3} {n}"))
                .collect();
            for player in [1, 2] {
                let registry = world.core().players().unwrap();
                if !registry.player(player).unwrap().skirmish {
                    continue;
                }
                let score = world.core().calculate_score(player);
                if score <= 2_000 {
                    lines.push(format!("player {player} scored only {score}"));
                }
            }
            lines
        }));
        let lines = run.unwrap_or_else(|e| {
            let msg = (e.downcast_ref::<String>().cloned())
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            vec![format!("panic: {}", msg.lines().next().unwrap_or(""))]
        });
        if lines.is_empty() {
            return String::new();
        }
        let mut out = format!("{map} ({} vs {})\n", players[0], players[1]);
        for l in lines {
            out += &format!("    {l}\n");
        }
        out
    };
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::sync::Mutex::new(vec![String::new(); maps.len()]);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(map) = maps.get(i) else { break };
                    let text = play(i, map);
                    results.lock().unwrap()[i] = text;
                }
            });
        }
    });
    let actual: String = results.into_inner().unwrap().concat();
    assert_eq!(actual, "", "\n{actual}");
}

/// ShockWave (local integration; skips without `assets/Mods/ShockWave`): each of the
/// mod's fifteen playable factions plays a Hard AI (paired with the fifth faction after
/// it) for 48,000 frames on Tournament Desert, Tournament Lake or Barren Badlands, and
/// reaches no unported boundary, does not panic and builds up (ScoreKeeper above
/// 2,000). Each Campaign.ini mission loads with only the missing campeademo map
/// unported, as in `mission_backlogs`.
#[test]
#[ignore = "48,000-frame AI matches; run with --ignored when AI, script or mod code changes"]
fn shockwave_match_backlogs() {
    let Some(vfs) = crate::common::shockwave_vfs() else {
        return;
    };
    let text = String::from_utf8_lossy(&vfs.read("data/ini/campaign.ini").unwrap()).into_owned();
    let mut missions: Vec<String> = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("Map "))
        .map(|m| {
            m.trim_start_matches([' ', '='])
                .trim()
                .replace('\\', "/")
                .to_ascii_lowercase()
        })
        .collect();
    missions.sort();
    missions.dedup();
    let mut actual = String::new();
    for map in missions {
        for gap in rgenerals_scenario::mission_gaps(vfs, &map).unwrap().keys() {
            if !gap.contains("campeademo") {
                actual += &format!("{map}: {gap}\n");
            }
        }
    }
    let store = rgenerals_scenario::templates::Store::new(vfs).unwrap();
    let factions: Vec<String> = store
        .factions()
        .iter()
        .filter(|f| f.playable())
        .map(|f| f.name.clone())
        .collect();
    assert_eq!(factions.len(), 15, "{factions:?}");
    const MAPS: [&str; 3] = [
        "maps/tournament desert/tournament desert.map",
        "maps/tournament lake/tournament lake.map",
        "maps/barrenbadlands/barrenbadlands.map",
    ];
    let play = |i: usize| -> String {
        let players = [&factions[i], &factions[(i + 5) % factions.len()]];
        let ai = |player: u32, template: &str| json!({"player": player, "template": template, "start": player, "ai": true, "difficulty": "hard"});
        let scenario = json!({
            "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
            "seed": 1, "tick_limit": 48000,
            "terrain": {"map": MAPS[i % 3], "active_boundary": 0},
            "map_objects": true,
            "skirmish": {"money": 10000, "players": [ai(1, players[0]), ai(2, players[1])]},
            "objects": [], "messages": [],
        });
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut world = match rgenerals_scenario::load_value(vfs, scenario) {
                Ok(p) => p.initial,
                Err(e) => return vec![format!("start: {e}")],
            };
            while world.tick() < 48000 {
                world.step(|_| {});
            }
            let mut lines: Vec<String> = world
                .core()
                .boundaries()
                .iter()
                .map(|b| b.note.to_string())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect();
            for player in [1, 2] {
                let score = world.core().calculate_score(player);
                if score <= 2_000 {
                    lines.push(format!("player {player} scored only {score}"));
                }
            }
            lines
        }));
        let lines = run.unwrap_or_else(|e| {
            let msg = (e.downcast_ref::<String>().cloned())
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            vec![format!("panic: {}", msg.lines().next().unwrap_or(""))]
        });
        lines
            .iter()
            .map(|l| format!("{} vs {}: {l}\n", players[0], players[1]))
            .collect()
    };
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let results = std::sync::Mutex::new(vec![String::new(); factions.len()]);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if i >= factions.len() {
                        break;
                    }
                    let text = play(i);
                    results.lock().unwrap()[i] = text;
                }
            });
        }
    });
    actual += &results.into_inner().unwrap().concat();
    assert_eq!(actual, "", "\n{actual}");
}
