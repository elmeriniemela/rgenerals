# Next: USA skirmish parity

Stay on USA versus the stock USA AI on Tournament Desert in milestone 6
([PLAN](PLAN.md#milestones)); milestone 7 remains deferred. Every commit rewrites
this file for the following task.

## Outcome

Finish terrain parity and all USA functionality before expanding the scope.
The target is a USA skirmish indistinguishable from the original to a human
player, including AI, controls, visuals, effects, animation and audio
(D32 in [DECISIONS](DECISIONS.md)).

Next continue the audio port ([VIEWER](VIEWER.md#audio) not-ported list): EVA
speech (`Eva` checks from Eva.ini, played as the local player's side sounds) and the
MiscAudio/UI sounds (GUI clicks, NoCanDo, radar under attack, money, building
placement, rally point, unit promoted). Then drawable ambient, locomotor move,
damage/fear, turret, dozer, jet, contain and upgrade research sounds. Play-test reports
within the [milestone 6 checklist](PLAN.md#milestones) take precedence. Linked
two-turret and AltTurret AI stay reported boundaries for 7a.

## First reads

- [STATUS](STATUS.md), [VIEWER](VIEWER.md#audio) and
  [WORKFLOW](WORKFLOW.md#verification).
- The user's latest play-test notes and `artifacts/sessions/perf.log`, then the
  original source for the reported behavior via [SOURCE_INDEX](SOURCE_INDEX.md).
  Keep source content read-only.

## Acceptance

- Each reported difference matches the original source, with a focused unit or
  stock-data gameplay test; the logical ground provider stays independent.
- Verify headlessly with focused tests, formatting and Clippy; update the owning
  feature docs and their remaining boundaries.
- Keep subsequent tasks within USA skirmish parity, including remaining terrain
  and USA functionality. Defer other factions, additional map coverage and milestone
  7 until the user redirects the work. Never launch a graphical viewer as an agent.
