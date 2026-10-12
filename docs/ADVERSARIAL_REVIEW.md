# Token and process review: milestone 5 session (2026-10-12)

Written at the end of a long agent session so the next agent can continue without
re-deriving context. Findings are about **agent cost per shipped feature**, not
simulation correctness. Estimates are from memory of the session, not measured.

## Where the session stood

Work was done in `/home/elmeri/Projects/rsage` (not this directory). Four commits, each
with a UAT entry and demo command:

| Commit | Outcome | Demo scenario |
|---|---|---|
| `7676096` | `ProductionUpdate` queue/cost/refund/exit; supply center builds Chinooks that gather on their own; `AI_FOLLOW_EXITPRODUCTION_PATH`; `Scheduler::register` allowed inside an update | `scenarios/supply-production.json` |
| `b1be177` | Barracks and war factory via `DefaultProductionExitUpdate`, door timing, `MSG_SET_RALLY_POINT`, `TransportAIUpdate` (Humvee) loaded as base AI | `barracks-production.json`, `war-factory-production.json` |
| `32a143d` | Dozer builds any box structure; supply-center `SupplyBuildBorder` rule; dock/queue attached to built producers | `base-expansion.json` |
| `68d1789` | Host-level scripted opponent (`controllers`, `docs/CONTROLLER.md`); Rangers fight structures (geometry radius, `SMALL_ARMS` armor) | `scripted-rush.json` |

Full `RSAGE_PROFILE=artifacts/stock.json bash tools/check.sh` and the viewer sweep
(`cargo test --profile checked -p rsage-viewer -- --include-ignored`) passed on the last
commit. Working tree was clean. `docs/NEXT.md` currently names **vehicle combat**
(Humvee gun, damage types, armor tables).

**Read this before starting vehicle combat.** It is much larger than NEXT implies:
the Humvee has a `Turret` block (`TurretAI.cpp`, 1466 lines: idle/scan/aim/fire/
recenter state machine, turn rate 180 deg/s), three weapon slots with `WeaponSet`
conditions (`PLAYER_UPGRADE` swaps sets), `DamageType = COMANCHE_VULCAN` needing a
per-damage-type armor table, and `Weapon.cpp` is 3531 lines. Today combat is a frozen
Ranger-only projection (`Definitions`, `small_arms_coefficient`; see
`crates/rsage-scenario/src/definitions.rs`, `World::fire` in `crates/rsage-sim/src/objects.rs`).
Split it before starting, for example: (1) per-damage-type armor tables and weapon
`DamageType`, with Ranger vectors unchanged; (2) turret state machine; (3) Humvee gun
scenario. Smaller, more visible alternatives: victory/defeat conditions; sell command.
Crusader cannot load at all (`unsupported ground locomotor CrusaderLocomotor`, no
tread locomotor).

## What cost the most tokens (ranked)

1. **Probe runs that printed every expectation.** `rsage sim run` prints one `PASS`/`FAIL`
   line (~150 chars) per expectation. I generated 50-100 expectation probes about ten times
   (build timelines, rally positions, door timing, siege). Most lines were unchanged state
   or `object missing`.
2. **Reading original C++ in 150-400 line chunks** when 20-40 lines mattered
   (`ProductionUpdate.cpp`, `SpawnBehavior.cpp` outline, `AIFollowPathState`,
   `getClosestObject`, `TurretAI.cpp`).
3. **Re-reading Rust I had just written** (`new_object`, `step`, `checksum`,
   `enable_*`, the scenario `lib.rs` loader).
4. **Debugging by `eprintln!` plus rebuild.** The "Rangers never shoot a barracks" bug took
   ~6 cycles. Root cause was not code: placed buildings were at `z = 0` but the plateau is
   at `z = 40`, so the terrain line-of-sight check blocked the shot.
5. **Whole-pipeline reruns.** `check.sh` + viewer sweep ran 4-5 times; two reruns were
   caused by a missed struct literal or a clippy lint found late.
6. **Compile-error ping-pong** when adding a field: `Scenario`, `Rules`, `ThingTemplate`
   literals in `tests/` and `playback.rs` are initialized without `..Default`.
7. **Rebuilding the same Python scenario generator** (~4 times) to make scenario JSON.

## Recommended changes

### Tooling (small, high payoff)

| # | Change | Why / how |
|---|---|---|
| T1 | `rsage sim run --observe 1,3,5@100,200,400` (objects @ ticks) printing one compact row per object per tick (state, pos, health, money, queue/progress) and no PASS boilerplate; plus `--only-fail` | Replaces hand-written probe JSON. Reuse the `Observed` strings built in `crates/rsage-scenario/src/expect.rs::Checker::observe`. |
| T2 | `rsage sim run --notes` printing boundary notes with tick and object | Refusal reasons (e.g. `construction: too close to supplies`, `objects in the way`, `prerequisite missing`) are only visible through `--json` or a Rust test today. `World::boundaries()` already has them. |
| T3 | `python3 tools/context.py --symbol PATH TEXT --lines N` printing a function body, and `--range PATH A B` | `docs/SOURCE_INDEX.md` already lists symbols with line ranges; this stops whole-file reads. |
| T4 | `rsage terrain height --profile P MAP X Y [--grid]` | I wrote and deleted a throwaway test only to learn heights. Tournament Desert is 40 for x >= 500, 53-60 for x <= 400. |
| T5 | `rsage scenario new --from scenarios/base-expansion.json --out ...` or a documented minimal template | Avoids rebuilding generators; keep it a Rust subcommand (repo rule: no new scripts). |
| T6 | Quiet `check.sh` default: print only failing test names and the first 20 error lines; keep full log in `target/` | Cuts accidental large outputs. |

### Code structure that removes repeated edits

| # | Change | Where |
|---|---|---|
| C1 | Derive `Default` (or add builders) for `Scenario`, `construction::Rules`, `ThingTemplate`; use `..Default::default()` in tests and `factory_report` | `crates/rsage-sim/src/objects.rs`, `crates/rsage-sim/src/construction.rs`, tests `crates/rsage-sim/tests/{objects,construction}.rs`, `crates/rsage-viewer/src/playback.rs` |
| C2 | Move `load_variant`, `run`, `money`, `queue` helpers into `crates/rsage-scenario/tests/common/mod.rs` | currently copied in `installed_supply.rs`, `installed_production.rs`, `installed_base.rs`, `installed_skirmish.rs` |
| C3 | Let a scenario declare which produced templates/ids the viewer sweep should check (for example a `presented` list in the scenario header) so `crates/rsage-viewer/src/installed.rs` needs no per-scenario name table | the `produced` match inside `present` and `present_production` |
| C4 | Single place for "spec retained for objects created during play" (geometries, physics defs, move specs, truck specs, dock specs) | now spread over `enable_partition/physics/movement/supply` plus `register_spawned`, `attach_dock`, `attach_truck`, `attach_mover` |

### Docs and workflow to add (put in `AGENTS.md` or `docs/WORKFLOW.md`)

- **Pitfalls list:**
  - Placed objects are not snapped to ground; give buildings `z` = terrain height (40 on the plateau). A building below terrain breaks LOS and attack.
  - Adding a field to `Scenario`/`Rules`/`ThingTemplate` breaks test literals: grep `Name {` across `crates/` first.
  - `Scenario` uses `deny_unknown_fields`; host-only keys (`review`, `expect`, `controllers`) are stripped in `crates/rsage-scenario/src/lib.rs` before parsing.
  - Expectation ids for objects created during play are valid only with construction enabled (see `expect::validate`).
  - Do not step a probe world past `tick_limit`; clone lockstep tests must step both worlds the same count.
  - Boundary notes are `&'static str`.
- **Cadence rule:** iterate with `-p <crate>` or a single test binary; run full `check.sh` plus the viewer sweep once per task, immediately before the commit. Fix `cargo fmt` and clippy (`is_multiple_of`) with `cargo clippy --profile checked -p <crate>` early.
- **Task scoping rule:** before choosing a NEXT task, `wc -l` the original files and grep module dependencies; list sub-steps in NEXT with a rough size. Reject tasks whose first read already shows a 1000+ line dependency unless split.
- **Reading rule:** use `rg -n` plus `sed -n A,Bp` on the exact lines from SOURCE_INDEX; never print an original `.cpp` whole.
- **UAT hygiene:** each task adds one UAT entry with the demo command; remove nothing the user has not reviewed.

## Architecture facts the next agent would otherwise rediscover

- **Controllers** live in the host: `crates/rsage-scenario/src/controller.rs`, run from
  `scenario::World::step` before `core.step`, and queue messages with `queue_message`
  (tick must equal the current tick). `core.messages()` is the full recording, so a
  scenario replays without the controller.
- **Production** state is in `crates/rsage-sim/src/production.rs` and
  `crates/rsage-sim/src/objects/production.rs`. Queue creation: at `enable_production` for
  placed producers and in `new_object` for producers built later. A stub `ProductionUpdate`
  module is dispatched to `update_production` only when a queue exists.
- **Scheduler:** `Scheduler::register` now works inside an update (matches
  `GameLogic::registerObject`); `finish_update` still rebalances index 0, as the original.
- **Spawned objects** use `register_spawned` (partition, physics, mover, truck) with specs
  retained on `World` after `enable_*`.
- **Viewer:** produced or created templates draw as static models via the generic template
  loop in `crates/rsage-viewer/src/main.rs` (models that fail to load are noted as boundary
  object 0 and skipped). Ranger animation tracks are created on demand
  (`crates/rsage-viewer/src/rifle.rs`).
- **Combat** is still Ranger-only apart from: structure victims use geometry radius
  (`World::bounding_circle_radius`) and `ThingTemplate.small_arms_armor`.
- **Not ported (explicit):** `SpawnBehavior` (the free Chinook), tread locomotors,
  `Queue`/`SpawnPoint` exits, parking places, upgrades, rally path rules beyond
  `BasicHumanLocomotor` surfaces, fog of war, victory conditions, stock AI. See
  `docs/PRODUCTION.md`, `docs/CONTROLLER.md`, `docs/CONSTRUCTION.md`.

## Suggested order for the next agent

1. T1 + T2 (about one task; cuts later cost the most), with a test and a short WORKFLOW note.
2. C1 + C2 (mechanical refactor, no behavior change; run `check.sh` once).
3. Add the pitfalls and scoping rules above to `AGENTS.md`/`WORKFLOW.md`.
4. Re-scope vehicle combat into the three steps above, update `docs/NEXT.md`, then start with
   per-damage-type armor tables. Keep all Ranger vectors bit-identical.

## Implementation disposition (2026-10-12)

T1/T2: compact observations, failure filtering and boundary notes are CLI options.
T3: context ranges and configurable symbol length retain hashes and budgets.
T4: existing `assets terrain --point` already provides height and cell maximum;
its command is documented instead of adding a duplicate interface.
T5: a minimal template and stock-scenario copy procedure are documented.
T6: quiet stage summaries retain full logs and passing-run timings; package
selection narrows lint as well as tests. Synthetic Rust tests cover these contracts.
C1/C2: scaffold defaults and shared installed-test helpers remove repeated setup.
C3: host-only scenario `presented` contracts replace the produced-unit name table,
and the sweep now requires every declared ID to appear with the correct template.
C4: retained spawn catalogs are grouped on World without changing enable/callback order.
Pitfalls, early lint, source-size scoping and bounded reading are in WORKFLOW;
NEXT splits vehicle combat into three dependent subsystem outcomes. No gameplay
or visual behavior was intentionally changed by this process work.
