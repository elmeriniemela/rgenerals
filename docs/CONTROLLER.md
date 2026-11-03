# Scripted opponent controller

A controller is a deterministic function of the authoritative world that queues ordinary
`GameMessage`s for one player each frame. It is **not** the stock skirmish AI and its runs are
never stock-compatibility evidence. The simulation core does not know controllers exist: the host
(`rsage-scenario`, `World::step`) calls them before the frame, and every decision enters through
`queue_message` like interactive input, so `World::messages()` is a complete recording and the same
scenario replays without the controller.

## Scenario syntax

A schema-2 scenario may carry `controllers` (stripped by the loader like `review`/`expect`):

```json
"controllers": [{"kind": "rush", "player": 2, "producer": 3, "unit": "AmericaInfantryRanger",
                 "rally": [980, 500, 40], "group_size": 5, "period": 60, "queue_target": 3}]
```

`rush`: at tick 0 set the producer's rally point; every `period` frames top the producer's queue up
to `queue_target` (the command refuses what the player cannot afford); once `group_size` own units
stand idle (`AI_IDLE`), select exactly them and attack the closest living enemy structure (tie: lower
ID; map players are neutral and never targeted). Loading rejects a producer that does not exist or
is not the controller's player's. Controller unit templates are loaded like queued ones. There is no
fog of war, so the policy sees every structure; it is a scripted benchmark opponent, nothing more.

From a skirmish start the producer is a template, and the controller builds its own base:

```json
"producer": "AmericaBarracks",
"build": [{"unit": "AmericaPowerPlant", "position": [1120, 2160, 0]},
          {"unit": "AmericaBarracks", "position": [1120, 2027, 0]},
          {"unit": "AmericaSupplyCenter", "position": [1290, 2420, 0],
           "queue": "AmericaVehicleChinook"}]
```

Every `period` frames, while nothing of the player is under construction and its lowest-ID dozer is
idle, the dozer is ordered to build the first missing entry. Each finished structure of an entry with
`queue` gets that unit queued once. The producer is the player's lowest-ID finished structure of the
template; its rally point is set when it appears. Loading rejects a producer template outside the
build list and a build list without a dozer. `scenarios/skirmish-start.json` plays ten minutes this
way: the opponent builds a plant, a barracks and a supply center whose Chinook gathers income, and its
waves destroy player 1's barracks and Command Center; the stock death OCLs' survivor Rangers then hold
the power plant.

## Evidence

Stock-data tests (`installed` test, `skirmish` module): the skirmish opponent builds its three structures, queues
its Chinook and replays without the controller for 6000 ticks; two fresh worlds stay in lockstep for 3600 ticks; the
controller's messages are ordinary player-2 messages including a wave attack; replaying the recorded
messages without the controller reproduces every checksum; a controller bound to the wrong player is
refused. The headless viewer agrees with the CLI every tick. Demo:

```bash
cargo run --release -p rsage-viewer -- scenarios/scripted-rush.json --paused
```

## Structure targets

Rangers can now fight structures: the victim's bounding-circle radius comes from its partition
geometry and the damage coefficient from its default `ArmorSet` (`SMALL_ARMS`/`Default` entry of the
armor block; other damage types are unported). A destroyed structure runs its `DestroyDie` and
leaves the pathfinder. Scenario-placed buildings must be given the terrain height as `z` (the
Tournament Desert plateau is 40): placed objects are not snapped to the ground, and a building below
the terrain is behind it for line of sight. Not ported: stock AI, victory conditions, fog of war,
rubble and death effects.
