# Project steering review (2026-11-02)

First review; no previous findings to re-check. Measured at `e87fe83`. Estimates
are labelled.

## Position

Milestone 1 is closed. Milestones 4 (sandbox) and 5 (base building against a
scripted opponent) are largely delivered for a USA subset. Milestone 2 has never
formally closed: its exit asks for "reference expectations" that need a
stock-executable oracle, and none has been run. Milestone 6 (stock USA AI, fog of
war, complete USA tech tree, command bar) has not started on any of its
distinguishing items. All five D22 steps are done, so the plan has no ordered
sequence beyond them, and recent NEXT tasks were chosen one unit at a time.

| Measure | Value |
|---|---|
| Commits | 116 total, about 45 feature ports; work on 2026-10-11/12/13/19 only, none since 10-19 |
| Last 8 feature commits | 5 aircraft (Comanche ×3, Raptor ×2), locomotor sets, turn-to-aim, garrison |
| Factory world (`rsage sim factory`) | 2,115 templates, 187 module types; 5 types run real code in that world (5,145 instances), 182 types are stubs (20,527 instances); 3,086 stub updates are due in the first 30 frames |
| Rust simulation size | `rsage-sim` 30.3k lines + `rsage-scenario` 5.4k |
| Original GameLogic size | 186k lines: Object 116.6k (Update 52.7k), AI 33.3k, ScriptEngine 24.0k, System 7.9k, Map 4.8k. The share already ported is estimated at well under a quarter |
| Evidence | Source-derived C++ fragment oracles plus local stock-data scenarios; zero stock-executable comparisons, although `/usr/bin/wine` is installed |
| Factions | USA subset; China/GLA limited to the Overlord and Scorpion guns |
| UAT backlog | 31 pending viewer reviews, the oldest from 2026-10-12 |
| `cargo test` step | average 89 s on 10-12 → 196 s on 10-19 (`artifacts/timings.tsv`) |

## Risks and blockers

| Impact | Kind | Area | Evidence | Consequence if ignored | Mitigation |
|---|---|---|---|---|---|
| High | Evidence | No whole-game oracle | PARITY "Original executable … Unverified"; UAT records outcomes flipping when one draw is added (`ranger-locomotor-goals`: Ranger 1 now dies, Ranger 2 survives) | Every added system can shift the RNG and update order with no way to tell right from wrong; divergences pile up across 186k lines and only show up at milestone 9/10, when replay and multiplayer interop fail | Establish an end-to-end oracle now: per-frame logic CRC from the original logic on stock data (stock game under Wine, or the original source built headless), compared on the simplest skirmish |
| High | Rework | Ported modules only run when a scenario enables them | `World::enable_{physics,movement,construction,supply,production,projectiles,upgrades,…}` driven by scenario flags (`rsage-scenario/src/lib.rs:225-375`); production, dock, physics, lifetime and FiringTracker are dispatched by matching stub names (`objects.rs:3316-3349`); the factory world reports `PhysicsBehavior` 745, `ProductionUpdate` 245 and `AutoHealBehavior` 854 as stubs | A real skirmish needs every ported module running for every object at once. Combinations are never tested, the checksum schema changes with each flag (`checksum_schema`), and the coverage numbers understate what is ported | One unconditional world: every ported module is a `ModuleData` variant built by the factory, with no scenario feature flags. Factory counts then become the progress metric |
| High | Blocker | Stock AI path not started | PARITY "Stock AI: Unavailable"; ScriptEngine 24k + AIPlayer/AISkirmishPlayer 5.1k lines with nothing ported; the scripted controller is host-level by design (CONTROLLER) | Milestone 6 cannot close; it is the longest unstarted dependency chain (Player/Team, ScriptEngine, build lists, skirmish scripts) | Bring forward the Player/Team/ScriptEngine core in the milestone 6 sequence, ahead of further unit depth |
| High | Determinism | Checksum is not the original CRC | PARITY "world serialization absent"; custom `rsage-object-world-*` schemas | The original's replay and network CRC checks cannot be reproduced, which blocks oracle comparison, stock replays and mixed multiplayer | Port the `xfer` CRC (`GameLogic::getCRC`/`Object` xfer) for state that is already ported, as part of the oracle task |
| Medium | Scope | Unit-by-unit depth over shared systems | 5 of the last 8 feature commits are aircraft; NEXT is Raptor attack/landing (`JetAIUpdate.cpp` 2,629 lines). Fog/shroud, collision response, special powers and the command set are untouched | Breadth looks good, but each later shared system (fog, collision) forces re-baselining every scenario | Finish or park runway jets, then build shared systems first: fog/shroud, collision/`SquishCollide`, module lifecycle |
| Medium | Plan | Plan has no current sequence | PLAN's D22 list ends at "milestone 4's sandbox"; STATUS still says milestone 2 is incomplete | Agents keep picking the nearest visible unit feature | Add a milestone 6 critical-path sequence to PLAN (see Plan changes) |
| Medium | Evidence | Visual review backlog | 31 pending UAT commands since 10-12 | Presentation regressions go unnoticed; the queue no longer reflects current behavior | User batch review; agents merge entries per scenario instead of appending |
| Low | Throughput | Verification time doubled | 89 s → 196 s per `cargo test` | Slower iteration as scenarios grow | Leave to `/adversarial-review` |

## Recommended direction

1. **Stock oracle spike, time-boxed.** Outcome: one stock-data scenario (two
   Rangers on a stock map, or an empty skirmish start) with per-frame logic CRCs
   from the original logic, plus an rsage `xfer` CRC for the same state, and a
   Rust test that reports the first frame where they differ. Decide the path
   first: the stock game under Wine (replay playback with CRC checks, still to be
   confirmed) or a headless build of the original source in `target/`. Advances
   the milestone 2 exit and prerequisites for milestones 9/10; retires the
   evidence and checksum risks. Needs a user decision because it extends
   AGENTS.md's "C++ oracles only for arithmetic" rule.
2. **Unified skirmish world.** Outcome: a Tournament Desert skirmish start with
   `PlayerTemplate` starting buildings/units and money, where every ported module
   runs unconditionally and the scripted opponent plays for 10 minutes; scenario
   feature flags are removed and factory counts reflect ported modules. Advances
   milestone 5's exit toward 6; retires the scenario-gating rework risk and turns
   factory counts into an honest progress metric.
3. **Player/Team and ScriptEngine core for the skirmish AI.** Outcome: load the
   stock skirmish scripts and run the condition/action subset the USA
   `AISkirmishPlayer` start uses (build list, first structures), with explicit
   boundaries for everything else. Starts milestone 6's longest chain; retires
   the stock-AI blocker.

Runway jet attack and landing (the current NEXT) is a self-contained leaf with no
other work waiting on it. After two weeks idle, its context is cold anyway.

## Plan changes

- `docs/PLAN.md`: add a "Milestone 6 sequence" after the D22 section: oracle and
  CRC → unified skirmish world → Player/Team/ScriptEngine → fog/shroud →
  AISkirmishPlayer → remaining USA tech tree and command set.
- `docs/PLAN.md`: state that milestone 2's "reference expectations" need the
  stock oracle, and mark milestones 4/5 delivered for the documented USA subset.
- `docs/NEXT.md`: replace runway jet sorties with recommendation 1 (or 2 if the
  oracle path is declined); keep the jet contract as a parked follow-up.
- `docs/DECISIONS.md`: record the oracle path choice as a new decision, refining
  D28 (checks assert behavior until an oracle exists).

## Biggest strategic risk

The port is literal piece by piece, but nothing has ever compared it with the
running original. Random draw counts and update order are global: one missing
draw in any of the 182 stubbed module types shifts every later outcome, and the
UAT history already shows outcomes flipping for exactly this reason. Without an
end-to-end CRC oracle, the effort grows faster than the confidence, and the
compatibility release (replays, mixed multiplayer) will fail at the end with no
way to locate the cause. Getting a frame-level oracle early, while the world is
still small, is the cheapest point to make the rest of the port verifiable.
