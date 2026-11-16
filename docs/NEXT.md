# Next: USA skirmish parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Finish terrain parity and all USA functionality before expanding the scope.
The target is a USA skirmish indistinguishable from the original to a human
player, including AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

Weapon and armor sets now follow the original set flags (the 7a entry criterion's
weapon-set and body parts); linked two-turret and AltTurret AI stay reported
boundaries for 7a. The immediate task is UpgradeSubObject visibility overrides on USA models:
port the original upgrade-driven sub-object show/hide lists so purchased upgrades
appear on the drawn model, layered over condition-state visibility in the original
order. Afterwards, port skirmish difficulty (Easy/Hard/Brutal script branches and
AIData values) and lobby alliances before further draw-state work. The rest of the
milestone 6 checklist ([PLAN](PLAN.md#milestones)) follows: animation
power/disabled pauses, frozen fog poses, shadows that follow animated poses, drawable
clip status and transport/parachute/freefall draw conditions, plus differences the
user reports from play-testing.

## First reads

- [STATUS](STATUS.md), [TERRAIN](TERRAIN.md#remaining-scope) and
  [WORKFLOW](WORKFLOW.md#verification).
- [MODELS](MODELS.md#condition-models) and [UPGRADES](UPGRADES.md),
  then original SubObjectsUpgrade/UpgradeMux and Drawable sub-object visibility via
  [SOURCE_INDEX](SOURCE_INDEX.md). Keep source content read-only.

## Acceptance

- Publish upgrade-driven sub-object visibility from authoritative upgrade state
  with original timing; keep model visibility in the client and preserve
  condition-state hide/show precedence.
- Verify source-derived cases and Tournament Desert integration headlessly with
  focused tests, formatting and Clippy; document remaining terrain boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
