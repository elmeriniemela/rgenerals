# Steering review

No previous review existed, so there are no earlier recommendations to re-check.
Measured at `d8428e3`.

## Position

The port is in milestone 6. Its measurable exit (the FactionAmerica tech tree with no
stub-backed path, fog, victory, command bar) was met at `06efc6c`.
`skirmish::usa_tech_tree_unported_modules` allows only the two campaign/other-faction
helpers, and the stock USA AI plays whole Tournament Desert games with
`allowed_boundaries: []`. After that, `ba7a4d8` reopened the milestone as open-ended
"indistinguishable to a human player" presentation parity. The 35 commits since then
are all presentation work: shadows, tracks, trees, roads, scorch marks, light pulses,
model condition states, animation and draw flags. In the 47 commits since `f213461`,
`rsage-viewer` gained about 13.7k lines and `rsage-sim` about 2.3k. In total there are
344 commits over about 14 active days.

`rsage sim factory` builds 2,067 of 2,115 templates. That is 22,675 ported module
instances against 2,997 stubs, and 107 fully ported module types, 3 partial and 60
stub-only. Weighted by original source, module `.cpp` files with a ported
implementation total about 40.3k lines and stub-only ones about 20.0k (an estimate:
"ported" means at least one ported entry, not full depth). Across the whole original
codebase, rsage-sim's 60k Rust lines stand against about 187k lines in GameLogic
(AI 33k, Object 117k, ScriptEngine 24k, Map/System 13k). GameNetwork (37k) and
save/Xfer are not started. The ScriptEngine handles about 40 of 107 condition types and
about 55 of 344 action types (a crude count of match arms). All STATUS evidence is S/D/L.
No doc records any gameplay outcome the user has play-tested against the stock game.

## Risks and blockers

| Impact | Kind | Area | Evidence | Consequence if ignored | Mitigation |
|---|---|---|---|---|---|
| High | Plan | Milestone 6 exit | `06efc6c` closed M6 by its PLAN criterion. `ba7a4d8` then made "indistinguishable" presentation the exit. 35 commits since are presentation only, and NEXT (SubObjectsUpgrade visibility) is presentation too | M6 has no finite exit, and USA-only presentation (milestone 7c work) can absorb unbounded effort before any of 7a starts | Give the presentation part a closed checklist judged by user play-test, or move it to 7c |
| High | Blocker | Other factions' modules (7a) | 60 stub-only module types, about 20k original lines: GenerateMinefield 63 templates, MobMemberSlaved 27, Horde 13, PropagandaTower 14, StructureTopple/Collapse, EMP, NeutronMissile, Overcharge, BattleBus, DemoTrap, hijack/sabotage crates | China and GLA are unplayable. Each one is a multi-week block that is not being started | Start 7a with the cross-faction shared systems first (horde/propaganda weapon bonuses, `TempWeaponBonusHelper`, minefields, structure collapse) |
| High | Rework | Combat definition layer | `definitions::load_named` (`crates/rsage-scenario/src/definitions.rs:114`) special-cases `"AmericaVehicleHumvee"`, rejects multi-turret and `AltTurret` units and expects exactly one ActiveBody. The factory takes `.ok()` (`factory.rs:1111`). Failing templates include GLAVehicleTechnical, GLALightTank, ChinaVehicleTroopCrawler and GLAScudStorm. `turret.rs` lists linked turrets, sweep fire and AltTurret as boundaries | Non-USA units load without combat definitions and fail silently, not as reported boundaries. Each faction then needs another ad-hoc widening | Replace the spec with the original WeaponSet/TurretAI/Body data per module. Make a failed load a reported boundary, not `None` |
| Medium | Blocker | Script engine breadth | About 40/107 conditions and about 55/344 actions, chosen by what SkirmishAmerica reaches ([SCRIPTS](SCRIPTS.md#engine)). Difficulty is fixed at Normal, and lobby alliances are unported | Other factions' AI scripts and every campaign mission (M8) hit skipped scripts. Easy/Hard/Brutal AI is missing even for USA, and a player would notice | Port script actions and conditions per family in bulk. Port skirmish difficulty within USA scope |
| Medium | Determinism | Save and network readiness | `World` is `Clone` but not serializable (`objects.rs:1525`). Determinism is checked only by in-process clone (`skirmish_is_deterministic_across_runs_and_clones`), on one host | M9 save/replay/LAN needs a full state serialization retrofit across about 60k lines. Cross-host divergence goes undetected until then | Before 7a adds more state, record a command stream and replay it from a fresh process. Plan an Xfer-style serialization pass |
| Medium | Fidelity | Evidence of feel | No play-test record exists. Presentation work (about 14k viewer lines) can only be checked by the user (agents never launch the viewer) | Visual parity claims rest on source reading alone, and regressions are found late | Have the user play-test after each presentation batch and turn reported differences into NEXT tasks (D36 already routes reports this way) |
| Low | Plan | Stale docs and D22 | D22 parks props, further animation and shadows until 7c, yet `c8cc3aa`, `a1b5740` and `4bdbd67` ported them under M6. TERRAIN "Remaining scope" still lists shadows and props. SCRIPTS mentions "two USA modules the match reaches unported" while the test allows none | Agents get conflicting scope guidance | Reword D22 to match the M6 priority and refresh those lines |
| Low | Scope | Factory report noise | `rsage sim factory` reports 1,248 "no primary weapon" and 453 "not one ActiveBody" definition failures, mostly for hulks, ambient sounds and unarmed units | The coverage metric is misleading for steering | Report only failures for templates that carry weapons or turrets, or drop the legacy check along with the layer above |

## Recommended direction

1. **Close milestone 6 presentation with a bounded list.** Outcome: one PLAN/NEXT
   checklist of the remaining USA presentation gaps (SubObjectsUpgrade, animation
   pauses, fog-frozen poses, transport/parachute draw conditions, plus the user's
   play-test findings), finished in one or two subsystem-sized commits. Advances: the
   M6 exit. Retires: the open-ended M6 scope.
2. **Port skirmish difficulty and lobby alliances for the USA AI.** Outcome: the
   Easy/Hard/Brutal script branches, AIData per-difficulty values and allied/team
   slots. Advances: a complete USA skirmish a player would recognize. Retires part of
   the script-breadth risk while staying in the user's USA scope.
3. **Replace the combat definition layer with the original WeaponSet, TurretAI and
   body modules.** Outcome: no template-name special cases, dual/Alt turrets and
   multiple bodies come from module data, and load failures become reported
   boundaries. Advances: the 7a entry condition. Retires: the main rework risk before
   China and GLA multiply it.

## Plan changes (proposed, not applied)

- `docs/PLAN.md` M6: replace "until … match the original to a human player" with an
  enumerated presentation checklist plus a user play-test sign-off, after which 7a
  starts.
- D22: drop the parking list for props, shadows and animation, which M6 now covers, or
  state that M6's USA priority overrides it.
- `docs/PLAN.md` M7a: add "combat definitions come from original modules with no
  template special cases" as an entry criterion, ahead of China.
- `docs/PLAN.md` M9: bring "world state serialization and cross-process replay check"
  forward as a standing requirement once 7a begins.
- `docs/NEXT.md`: after SubObjectsUpgrade, schedule skirmish difficulty before further
  draw-state work.

## Biggest strategic risk

USA-only presentation polish has no measurable end, and it is now taking all of the
throughput. Meanwhile the large shared gameplay gaps grow in relative cost: other
factions' modules (about 20k original lines stubbed), the script engine (about 80% of
actions missing) and state serialization. The hand-shaped combat definition layer
means 7a will start with a rework. A bounded M6 close, then a deliberate 7a start
through the shared systems, is the shortest path to a complete port.
