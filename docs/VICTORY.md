# Victory conditions

In a multiplayer (skirmish) game, `GameLogic::update` ends each frame with
`VictoryConditions::update`. With the rule `VICTORY_NOBUILDINGS` (set at game start) a
player is defeated once it has no live structure that counts for victory
(`STRUCTURE` + `MP_COUNT_FOR_VICTORY`, not effectively dead, not pending destruction);
the frame it happens `Player::killPlayer` kills every remaining object, empties the
player's money and stops its object-creation lists from spawning useful objects
(`RequiresLivePlayer`). When at most one side is left the game is effectively over.
Evidence is source-derived logic plus a stock-data scenario with replay; no stock
executable was used.

## Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/crusader-victory.json --paused
```

A Crusader destroys the enemy's only power plant (tick 1370); at the end of that frame
the enemy is defeated, its Humvee is killed, and the HUD shows `PLAYER 2 DEFEATED T1370 /
WINNER 1`.

## Original path and implemented subset

| Step | Source | Rust |
|---|---|---|
| Cadence | `GameLogic::update` (after `processDestroyList`), `VictoryConditions::update` | `World::update_victory` |
| Rule | `hasSinglePlayerBeenDefeated`, `Player::hasAnyBuildings(KindOfMaskType)`, `Team::hasAnyBuildings` | `single_player_defeated` |
| Defeat | `Player::killPlayer`, `Team::killTeam` (`Object::kill`), money withdrawal | `kill_player` |
| Winner | `m_singleAllianceRemaining`, `m_endFrame` | `VictoryReport` |

A scenario enables the rules with `"victory": true`; its players are the owners of the
scenario's objects (and of its construction setup). Distinct players are never allied.

Not ported: observers, the local-player defeat UI and radar, allied victory,
`hasAnyUnits`/`NOUNITS` rules, script victory/defeat, tech buildings changing sides
(recorded as a boundary), and object kill order within a defeated team (object ID order is
used; the original walks the team member list).
