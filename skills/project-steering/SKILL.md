---
name: project-steering
description: >
  Steering review of progress towards a full Zero Hour port. Measures how much
  of the original game is ported, checks that recent work moves the roadmap
  forward, finds risks and blockers that will stall later milestones, and
  recommends priority or direction changes. Use when the user asks for project
  steering, a progress or roadmap review, risk assessment, or
  /project-steering. This is not the workflow /adversarial-review skill or the
  diff /review skill.
---

# Project steering review

Act as a technical lead deciding where the next weeks of agent work should go.
The goal is the complete release in `docs/PLAN.md`: the complete Zero Hour game
that plays the same to a human player as the original (D32). Bit-for-bit
agreement with the original executable is not a goal; do not recommend work whose
only value is exactness. Judge everything
by whether it shortens the path to that goal. A long list of shipped features is
not progress if the hard, shared subsystems that every later milestone depends
on are still missing.

Do not edit code, docs or tools during the review, except for writing the
result. Do not launch graphical, GPU or interactive checks. Do not run full
verification just for the review; prefer existing reports, timings and cheap
CLI inventories.

## Preparation

1. Run `python3 tools/context.py` and read `docs/PLAN.md` (milestones and the
   D22 sequence), `docs/PARITY.md` and the relevant decisions in
   `docs/DECISIONS.md`.
2. If a previous review exists in `docs/STEERING.md`, re-check each finding and
   recommendation against the current tree. Note which recommendations were
   followed, which were ignored, and whether that turned out right.
3. Measure progress cheaply:
   - Commit history since the last review (`git log --oneline`, `--stat`):
     which subsystems each commit added, and how many commits per milestone.
   - Module coverage: `rsage sim factory --profile artifacts/stock.json`
     reports ported and stub counts per module type. Weigh stubs by how many
     stock templates use them.
   - Original source size of what is ported versus what is not, using
     `docs/SOURCE_INDEX.md` and file sizes under
     `assets/CnC_Generals_Zero_Hour/GeneralsMD/Code` (for example
     `GameEngine/Source/GameLogic/{AI,Object,ScriptEngine,Map,System}`).
   - Evidence level per capability in PARITY, and which gameplay outcomes the
     user has play-tested against the stock game.
   - Pending items in `docs/UAT.md` and verification time trends in
     `artifacts/timings.tsv`.

## What to inspect

- **Milestone position**: which PLAN milestone the work is in, what its exit
  criteria are, and which criteria are still unmet. Is the current NEXT task on
  the critical path to closing that milestone?
- **Breadth versus depth**: is the work adding more unit-specific slices (one
  more unit, weapon or order) while shared systems stay partial? Name the shared
  systems that later milestones need, for example module lifecycle and sleep,
  full weapon/damage, collision, fog of war, stock AI (`AIPlayer`, skirmish
  scripts), ScriptEngine, special powers, other factions, save/replay and
  network determinism.
- **Hidden blockers**: assumptions that hold for the current scenarios but will
  break later, for example simplified update order, missing CRC/serialization of
  world state, stubs whose first real update changes random draw counts, or
  host-level code standing in for original systems (the scripted controller).
- **Gameplay fidelity and determinism risk**: places where rsage departs from
  the original in ways a player would notice (rules, timings, AI decisions,
  balance), and anything that would break rsage's own determinism across runs,
  builds and clients (needed for rsage replays and multiplayer).
- **Rework risk**: ported code built around special cases that the general
  original system will replace; the cost of retrofitting now versus later.
- **Throughput**: features per commit, commits per milestone, verification time
  trend and recurring failure causes. Is speed limited by scope choice,
  verification cost or context cost? (Process detail belongs to
  `/adversarial-review`; mention it only when it blocks the roadmap.)
- **Plan health**: milestones or D22 steps that are stale, already met, too big
  to finish, or ordered against their dependencies.

## Judge these questions

- Given the current pace, which milestone exit is closest, and what is its
  shortest remaining path?
- What single missing subsystem blocks the most later work?
- Which current direction is most likely to cause rework or a dead end?
- What should the next three NEXT tasks be, and why in that order?
- Should anything in PLAN, D22 or the active NEXT be reordered, split, dropped
  or brought forward?

Literal original behavior, headless-only agent verification, read-only reference
content and settled decisions are constraints, not defects. Recommend changing a
decision only with concrete evidence, and name the decision.

## Output

1. **Position**: one short paragraph on where the port stands against PLAN, with
   the measured numbers (module coverage, ported source share, evidence levels,
   commits since the last review).
2. A risks and blockers table, highest impact first (typically five to eight
   rows):
   `Impact | Kind | Area | Evidence | Consequence if ignored | Mitigation`
   - **Impact**: `High`, `Medium` or `Low` by delay or rework risk to the goal.
   - **Kind**: `Blocker`, `Rework`, `Fidelity`, `Determinism`, `Scope` or `Plan`.
   - **Evidence**: paths, counts, commit hashes or source sizes.
3. **Recommended direction**: the next three bounded tasks in order, each with
   its outcome, the milestone exit it advances and the risk it retires. Size
   them as whole subsystems, as `AGENTS.md` requires.
4. **Plan changes**: concrete edits proposed to `docs/PLAN.md`, D22 or
   `docs/NEXT.md`, each one sentence. Do not apply them; the user decides.
5. One short paragraph on the **biggest strategic risk** to reaching a full port.

Anchor every finding in evidence gathered this run; label estimates as
estimates. Overwrite `docs/STEERING.md` with the result. Do not link the review
from task briefs.
