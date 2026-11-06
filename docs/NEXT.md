# Next task: stock AI command-button abilities and remaining reached scripts

Milestone 6 step 2's stock-AI chain now builds, fortifies and expands the USA base,
runs its economy, researches upgrades, trains authored teams, guards their
perimeters, orders targets by attack priority, garrisons named buildings and sends
attack waves along the approach paths that destroy player 1's base
([SCRIPTS](SCRIPTS.md#attack-priorities-and-reached-conditions)). [STATUS](STATUS.md)
owns capabilities and coverage; [UAT](UAT.md) owns visual review.

## Outcome

The scripts the stock USA Normal skirmish still reaches as boundaries run with source
semantics: TEAM_USE_COMMANDBUTTON_ABILITY (the power plant Control Rods upgrade from
~1023), WAREHOUSE_SET_VALUE (the map's supply dock amounts at tick 0) and the
conditions SKIRMISH_UNOWNED_FACTION_UNIT_EXISTS, SKIRMISH_TECH_BUILDING_WITHIN_DISTANCE
and SKIRMISH_SPECIAL_POWER_READY. Show it in `scenarios/skirmish-start.json`; preserve
the opening's production, economy, defenses, guards, garrisons, attack waves and
recorded human commands.

## Active contract

- Parts 1–8 are done: qualified scripts/players/prototypes through attack waves,
  base defenses/upgrades, attack priority sets, map object names, UNIT_HEALTH,
  NAMED_NOT_DESTROYED, PLAYER_LOST_OBJECT_TYPE, SUPPLY_SOURCE_SAFE,
  SKIRMISH_VALUE_IN_AREA, PLAYER_HAS_COMPARISON_UNIT_TYPE_IN_TRIGGER_AREA,
  TEAM_ENTER_NAMED, TEAM_EXIT_ALL and computePath's findClosestPath fallback.
- Part 9a is done: TEAM_USE_COMMANDBUTTON_ABILITY through the general
  `do_command_button` dispatch, object upgrades with PowerPlantUpgrade, and
  WAREHOUSE_SET_VALUE ([SCRIPTS](SCRIPTS.md#command-buttons)).
- Part 9b is done: SKIRMISH_UNOWNED_FACTION_UNIT_EXISTS and
  SKIRMISH_TECH_BUILDING_WITHIN_DISTANCE.
- Part 9c (next): SKIRMISH_SPECIAL_POWER_READY through SpecialPowerModule ready frames
  (module timers, StartsPaused, Player shared timers) and SpecialPowerStore::
  canUseSpecialPower (required sciences; sciences are not ported, so they fail). Firing
  stays a boundary. Milestone 6 step 2 closes with this part.
- Special powers are the split point: if a reached button or
  SKIRMISH_SPECIAL_POWER_READY needs them, record an explicit boundary; they are a
  separate task in step 6.
- Source sizing: ScriptActions.cpp command-button and warehouse cases;
  ScriptConditions.cpp skirmish handlers; AIPlayer/AISkirmishPlayer queries they use.
- First unresolved question: which command-button kinds the stock scripts reach and
  whether any needs the special power system.
- Music actions/conditions are client audio: decide from the source whether
  MUSIC_TRACK_HAS_COMPLETED can be answered without audio before porting it.
- Keep boundaries explicit: transport partitioning, team target sharing, bridges,
  the Fire Base's damage pass-through, the TOW weapon swap, build-list object scripts
  and other factions.
- Evidence: source-derived tests and stock-data expectations via `rsage sim run`,
  outside the test suite (D34). No viewer mode or launch flag is needed.

## First reads

- ScriptActions.cpp `doTeamUseCommandButtonAbility`, `doWarehouseSetValue`.
- Rust: `objects/scripts.rs`, `objects/team_scripts.rs`, `objects/upgrade.rs`.

## Acceptance

- The listed actions and conditions run with source semantics and their scripts'
  effects show in the stock opening.
- Headless stock expectations and affected crate checks pass; add changed visual
  outcomes and user commands to UAT.

## Parked

- Runway jet sorties: [AIRCRAFT](AIRCRAFT.md#runway-jets-takeoff-and-flight).
