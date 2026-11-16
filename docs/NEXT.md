# Next: USA skirmish parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Finish terrain parity and all USA functionality before expanding the scope.
The target is a USA skirmish indistinguishable from the original to a human
player, including AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

Linked two-turret and AltTurret AI stay reported boundaries for 7a. Next port
skirmish difficulty (Easy/Hard/Brutal branches, AIData) and lobby alliances. The
rest of the milestone 6 checklist ([PLAN](PLAN.md#milestones)) follows: animation
power/disabled pauses, frozen fog poses, clip
status, transport/parachute/freefall draw conditions and play-test reports.

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#remaining-scope) and
  [WORKFLOW](WORKFLOW.md#verification).
- [SCRIPTS](SCRIPTS.md#players-and-teams) and [OBJECTS](OBJECTS.md#skirmish-start),
  then original GameInfo, Player, ScriptEngine and AISkirmishPlayer difficulty and
  relationship initialization via
  [SOURCE_INDEX](SOURCE_INDEX.md). Keep source content read-only.

## Acceptance

- Carry each lobby AI's difficulty into original script branches and AIData
  decisions. Initialize team alliances through the existing relationship rules,
  including targeting, shared victory and AI enemy selection.
- Verify source-derived cases and Tournament Desert integration headlessly with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
