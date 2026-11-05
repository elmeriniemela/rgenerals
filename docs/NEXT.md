# Next task: stock AI base defenses and upgrades

Milestone 6 step 2's stock-AI chain now builds the USA base, runs its economy, trains
authored teams, guards their perimeters and sends attack waves along the approach
paths as teams that destroy player 1's base and hunt
([SCRIPTS](SCRIPTS.md#team-hooks-and-sequential-scripts)). [STATUS](STATUS.md) indexes
capabilities, [PARITY](PARITY.md) owns coverage and [UAT](UAT.md) owns visual review.

## Outcome

The AI also fortifies and upgrades its base: the stock scripts' front/flank base
defenses, front structures and upgrade purchases happen at their scripted times.
Show it in `scenarios/skirmish-start.json`; preserve the opening's production,
economy, guards, attack waves and recorded human commands.

## Active contract

- Parts 1–6 are done: qualified scripts/players/prototypes, base/economy production,
  BUILD_TEAM, team production and activation, TEAM_GUARD_AREA, generic hooks, the
  sequential queue, approach-path moves with infantry and vehicle columns, team
  waypoint follow/attack-follow, TEAM_HUNT and computer building acquisition.
- Part 7 (next): SKIRMISH_BUILD_BASE_DEFENSE_FRONT/FLANK and
  SKIRMISH_BUILD_STRUCTURE_FRONT through `AISkirmishPlayer::buildAIBaseDefense` and
  `buildAIBaseDefenseStructure` (placement around the base toward the enemy);
  AI_PLAYER_BUILD_UPGRADE through `AIPlayer::buildUpgrade`.
- Source sizing: AISkirmishPlayer.cpp 566–720; AIPlayer.cpp 1752 (upgrades), 2258;
  ScriptActions.cpp `doBuildBaseDefense`/`doBuildBaseStructure` (1142–1170). Split if
  a 1000+ line dependency appears.
- First unresolved question: which side setting supplies the defense templates and
  how the front/flank angle is derived from the enemy start.
- Keep boundaries explicit: attack priority sets (SET_ATTACK_PRIORITY_THING,
  TEAM_APPLY_ATTACK_PRIORITY_SET), transport partitioning, team target sharing,
  bridges and other factions.
- Evidence: source-derived tests and stock-data expectations via `rsage sim run`,
  outside the test suite (D34). No viewer mode or launch flag is needed.

## First reads

- AISkirmishPlayer.cpp `buildAIBaseDefense*`; AIPlayer.cpp `buildUpgrade`.
- Rust: `objects/skirmish_ai.rs`, `objects/scripts.rs`, `objects/production.rs`.

## Acceptance

- Defenses and front structures appear at source placements and times; upgrades are
  bought through the original production path.
- Headless stock expectations and affected crate checks pass; add changed visual
  outcomes and user commands to UAT.

## Parked

- Runway jet sorties: [AIRCRAFT](AIRCRAFT.md#runway-jets-takeoff-and-flight).
