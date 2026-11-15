# Steering review

Review of the tree at `f213461` against [PLAN](PLAN.md). This review was written from
the current state only; it does not re-check the previous review.

## Position

The port is in milestone 6, the first complete skirmish. Milestones 1, 2, 4 and 5 are
done for USA and 3 is a preview. Measured this run:

- **Commits.** There are 297 commits in total. 48 have landed since the previous
  review commit (`6873c1d`), all on 2026-11-08 and 2026-11-09, and none since then.
  By subject, about 26 are USA unit, power or order slices, 6 are stock AI or script
  work, 3 are fog, 1 is victory, 5 are viewer or presentation, and 8 are docs, process
  or CI.
- **Module coverage** (`rsage sim factory`): all 2,115 templates construct, giving
  2,068 objects and 0 factory failures. There are 172 module types: 82 fully ported,
  87 fully stubbed and 3 mixed. Counted by instance, 17,615 are ported and 8,057 are
  stubs. 6,826 of the stub instances are five per-object helpers (`ObjectSMCHelper`,
  `ObjectDefectionHelper`, `SubdualDamageHelper`, `TempWeaponBonusHelper`,
  `ObjectWeaponStatusHelper`), leaving 1,231 stubs on template modules.
- **Source share** (an estimate that counts a file as ported when its class name
  appears in the Rust code): 178 of the 259 `GameLogic` `.cpp` files, or 158k of 186k
  lines, are named in `rsage-sim` and `rsage-scenario`. Those two crates have 74.5k
  lines of Rust. `ScriptEngine` and `Map` are fully named, `AI` is 95% and `Object` is
  78%. A name match is an upper bound, not proof of a complete port. `GameClient`
  (117k lines) is mostly unported; the viewer has 9.3k lines.
- **Evidence.** Every capability row in STATUS rests on synthetic (S), source-derived
  (D) or local-data (L) evidence. No outcome is recorded as play-tested against the
  stock game, and STATUS says milestone 6 is still waiting for user play-testing.

The stock USA AI is local-integration tested beating an idle player, losing to a
scripted player, and beating another USA AI (`skirmish::usa_ai_defeats_the_usa_ai`).
A 54,000-frame probe run this review put the China and GLA AIs against an idle USA
player. Both ended with no live player-1 objects. China reported no boundary at all.
GLA reported these boundaries:

- 225 × `temp weapon definition unsupported`
- 145 × `unsupported product movement`
- 8 × `upgrade module type not ported`
- 1 × unported script call
- 1 × crate creation

## Risks and blockers

| Impact | Kind | Area | Evidence | Consequence if ignored | Mitigation |
|---|---|---|---|---|---|
| High | Plan | Milestone 6 exit | PLAN asks for USA's "complete stock tech tree", but no test lists the USA command tree. About 26 of the last 48 commits are single USA slices (Burton's knife `e809534`, A-10 strafe `221fb8e`, Ctrl+click force-attack `e2074dc`, CrushDie `00e0cb8`). Known gaps are listed only as prose, for example FireWeapon payloads in `AIRCRAFT.md`. | The milestone never visibly closes, and slice work continues with no stopping rule. | Add one installed test that lists every FactionAmerica command-set button (build, train, upgrade, science, power) and fails on any stub-backed or boundary path. Close milestone 6 on that test plus a user play-test. |
| High | Fidelity | Stub visibility | The China AI probe ran 54,000 frames with no boundary, yet `HordeUpdate` (13 stubs), `PropagandaTowerBehavior` (14) and `OverlordContain` (10) are stubs. A stub sleeps forever and records nothing (D24). | "No boundary reached" overstates completeness for milestone 7. Players will meet missing horde bonuses, propaganda healing and Overlord add-ons that no test reports. | Make each stub record a boundary when its object is created in a running game, or when the module would first act. Have `--notes` and `play` report those boundaries. |
| Medium | Rework | Module lifecycle | Several modules are ported through side channels while their module stays a `Stub`: `SquishCollide` is matched by name in `objects/collide.rs:149` and `objects/payload.rs:283`, `OCLSpecialPower` in `scenario/templates.rs:584`, and `DefaultProductionExitUpdate` is forced to `SLEEP_FOREVER` in `scenario/factory.rs:636`. As a result the factory report shows `OCLSpecialPower` as 196/196 stubbed and `CleanupAreaPower` as 6/6 stubbed, although both powers are documented as ported. STATUS still lists "module lifecycle/sleep calculation" as open. | Every later faction adds more name-matched special cases. The coverage tool, the main progress measure, stays wrong. Once real module update order and sleep are ported, these paths have to be rewritten. | Give side-channel ports real module identities in `ModuleData`, so the report and the update heap agree. Do this before the China and GLA modules multiply the pattern. |
| Medium | Blocker | Stock AI for other generals | `SCRIPTS.md:230`: wait and timer actions are not ported, and the other generals use `SKIRMISH_WAIT_FOR_COMMANDBUTTON_AVAILABLE_ALL`. All AI players together use 33 condition and 56 action types; SkirmishAmerica uses 26 and 45. The GLA probe boundaries are listed under Position. | 9 of the 12 stock AI players cannot run their real sequences, which blocks the stock AI part of milestone 7. | Port the sequential-script wait and timer actions, then fix the GLA product-movement and temp-weapon paths, as one ScriptEngine/team task. |
| Medium | Determinism | Transcendental math | `rsage-sim` makes 194 direct `f32::sin`/`cos` calls (`construction.rs`, `thrust.rs`, `physics.rs`, `locomotor.rs` and others) and 6 direct `atan2` calls. `compat::numeric` already routes `atan2`, `acos` and `asin` through the `libm` crate because host results differ by an ULP. | rsage clients on different libc or OS versions can desync in replays and multiplayer (milestone 9). The later fix touches every motion formula. | Add `sin`/`cos` to `compat::numeric` and forbid the std methods in `rsage-sim` with clippy `disallowed-methods`. This is a mechanical change today. |
| Medium | Plan | Maps for milestone 7 | D22 still begins "Until milestone 2's two-unit move-and-attack scenario passes" and parks water work. `BridgeBehavior` (1,483 lines), `BridgeTowerBehavior`, `BridgeScaffoldBehavior` and `RailroadGuideAIUpdate` (1,649 lines) have no Rust counterpart. STATUS lists grid water and bridge layers as open. | "Stock skirmish maps" in milestone 7 is blocked by gameplay terrain that the plan files under presentation, so it gets scheduled too late. | Rewrite D22. Move bridges, grid water and railroads into a milestone 7 gameplay prerequisite. |
| Low | Fidelity | Play-test evidence | STATUS: milestone 6 "awaits … user play-testing". D36 removed review tracking, and no outcome is recorded as compared with the stock game. | Divergences that tests cannot catch (pacing, AI aggression, balance) build up across 48 more commits of slices. | After the fog task, ask the user for a focused play-test of `scenarios/skirmish-play-usa.json` and turn the reports into NEXT tasks. |
| Low | Plan | STATUS accuracy | STATUS rates runway jets "Partial", but `AIRCRAFT.md` documents sortie, return, landing, reload, rehoming and dead-airfield circling. The factory report undercounts ported modules (see the lifecycle row). | Steering numbers and priorities rest on misread coverage. | Correct the STATUS row and the report classification while doing the lifecycle mitigation. |

## Recommended direction

1. **Fog of war closure (the current NEXT, unchanged).**
   - Outcome: sight follows construction, combat, containment and capture, and visibility
     governs auto-acquisition. Most of the look/unlook path is already ported
     (`PARTITION.md#shroud-and-fog`), so this should be short.
   - Advances: milestone 6 fog acceptance.
   - Retires: the last listed gameplay criterion of milestone 6.
2. **Milestone 6 exit audit: USA tech-tree inventory and visible stubs.**
   - Outcome: one installed test lists the whole FactionAmerica command tree and fails
     on any stub-backed path. Stubs on live objects report boundaries. Side-channel
     ports get real `ModuleData` identities, so the factory report is correct.
   - Then fix the USA gaps the test finds, following the source, and give the user the
     play-test command.
   - Advances: the "complete stock tech tree" criterion and the milestone 6 exit.
   - Retires: the milestone 6 exit, stub visibility and module lifecycle risks.
3. **Stock AI sequencing for every general.**
   - Outcome: the sequential-script wait and timer actions, plus the 7 extra condition
     and 11 extra action types that the non-USA AIs use. Also fix the GLA
     product-movement and temp-weapon boundaries, so that China, GLA and each general's
     AI run Tournament Desert without reaching any boundary (including stub boundaries
     from task 2).
   - Advances: milestone 7's stock AI and first non-USA rosters.
   - Retires: the AI blocker for other generals. It also shows which faction modules to
     port next, ranked by what the AI actually builds.

Route `sin`/`cos` through `compat::numeric` and add the clippy ban inside task 2 or
task 3. It is mechanical and should not be a task of its own.

## Plan changes

- PLAN milestone 6: define "complete stock tech tree" as the FactionAmerica
  command-tree inventory test passing with no stub-backed path, plus one user play-test.
- D22: drop the stale milestone-2 clause, and move bridges, grid water and railroads
  out of the parked presentation list into milestone 7 gameplay.
- PLAN milestone 7: split it into a gameplay part (all factions, generals, AI and
  powers on Tournament Desert), a maps part (bridges, water, railroads, the stock
  skirmish map list) and a presentation part. As written, it bundles most of
  `GameClient` (117k lines) with every faction.
- PLAN architecture: add "no std transcendental functions in `rsage-sim`; use
  `compat::numeric`" next to the existing libm rule.
- NEXT, at the next rewrite: make task 2 above the following task, and require that
  stubbed modules on live objects report boundaries.
- STATUS: change the runway-jets row to match `AIRCRAFT.md`, and add a caveat to the
  factory coverage reading until side-channel ports have real module identities.

## Biggest strategic risk

The project measures progress by tick-anchored tests passing and by "no boundary
reached". Stubbed modules are silent, the coverage report misclassifies side-channel
ports, and no gameplay has been play-tested against the stock game. The China AI's
clean 54,000-frame run shows how this misleads: the measures can report a finished
faction while players would immediately notice missing faction mechanics. The D32 goal
(a player cannot tell rsage from the original) is judged by play-testing, yet every
current check compares rsage with itself. Milestone 7 multiplies the content by roughly
six (two more factions and nine generals) and adds most of `GameClient`. Unless stubs
become visible and play-tests become a regular exit gate, the work may look complete
while still playing visibly differently from the original.
