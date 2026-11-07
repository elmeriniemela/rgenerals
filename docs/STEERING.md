# Project steering review (2026-11-07)

A fresh review measured at `5753958`, the first since the 2026-11-05 review was retired.
Estimates are labelled.

## Position

The port is in milestone 6 (first complete skirmish), at step 6 of its PLAN sequence:
NEXT is filling in the player's USA roster through the shared command set. The last two
days covered 49 commits since `95ee8f0` (+13.5k/−0.7k lines in `crates`). They delivered
fog part 1, the playable command bar, special powers with payload delivery, runway jet
sorties, stealth and detection, crushing, burning, subdual and status damage, and most of
the USA roster's abilities. They also started on China and GLA (gatherers, hacks,
tunnels, Combat Bikes). Step 5 (damage lifecycle) is only partly done and fog part 2 is
still open. A human can launch all three skirmishes. Nothing has been play-tested
against the stock game yet: every STATUS row is S, D or L.

| Measure | Value |
|---|---|
| Factory world (`rsage --json sim factory`, 2.4 s) | 2,068 of 2,115 templates built. 172 module types: 55 report as ported, 117 as stubs. Instances: 13,259 ported, 12,413 stubs. 2,058 stub updates are due in the first 30 frames |
| Metric reliability | Understated. At least 20 stub names drive real behavior through `ModuleData::Stub { name }` / `Kind::Unported { name }` matches. Examples: `SquishCollide` (`objects/payload.rs:320`), `OCLSpecialPower` (`scenario/templates.rs:481`), `SpecialAbility`, `DeliverPayloadAIUpdate`, `DeployStyleAIUpdate`, `TunnelContain` |
| Real stub weight (estimate) | The top instance counts are tiny per-object helpers (`ObjectSMCHelper` 2115, `ObjectDefectionHelper` 1979, `Status`/`SubdualDamageHelper` 1668 each; 104–137 original lines each). Subdual and status damage already run inline (`armor.rs`, `damage_types.rs`). The player-visible stubs are `FXListDie` 1152, `TransitionDamageFX` 716, `TempWeaponBonusHelper`/`ObjectWeaponStatusHelper` 532, `PoisonedBehavior` 168, `CommandButtonHuntUpdate` 85, `ToppleUpdate` 76, `GenerateMinefieldBehavior` 63, `EjectPilotDie` 48, `CountermeasuresBehavior` 40 |
| Templates that fail to build | 47. Unsupported locomotors: `None` 16 (bombs, Battleship), Hellfire Drone 4, flares, fire wall, wave. Turret weapon selection 8, `PreAttackType` 3, numeric domain 11, Demo Trap `AttackRange` 6 |
| Original GameLogic | 186.6k `.cpp` lines (Object 116.6k, AI 33.3k, ScriptEngine 24.0k). Share ported, estimated: 40–50%, up from 25–35% on the module count and the new subsystems |
| Rust | `rsage-sim` 49.1k lines (37.0k two days ago), scenario 10.9k, assets 13.3k, viewer 5.7k |
| Gameplay tests (D35) | 56 installed tests. The one skirmish test, `skirmish::skirmish_start`, now pins only ticks 1–100. Nothing pins the stock AI's build, attack or victory any more |
| Scripts | Sequential-script wait/timer actions are not ported (SCRIPTS "Team hooks"). China and GLA AI script calls landed in `5061a4c` but no test covers them |
| UAT | One pending entry (the three playable skirmishes), down from 34 |

## Risks and blockers

| Impact | Kind | Area | Evidence | Consequence if ignored | Mitigation |
|---|---|---|---|---|---|
| High | Plan | The stock AI has no definition of done | The AI's gaps are spread across docs: SCRIPTS ("Wait/timer actions are not ported", other boundary notes), STATUS ("full targeting/outer AI", collision). There is no single list. `skirmish::skirmish_start` stops at tick 100 because later moves are still changing, which is correct for unfinished behavior | Nobody can say when the AI is complete enough to test as a whole or to play-test against stock. The open pieces (waits, collision, fog part 2 inputs) keep getting deferred behind roster work | List the script actions, conditions and AI paths the stock USA AI reaches that are still unported, in SCRIPTS. Finish them as one task. Each piece gets focused tests as it is ported (as `team_scripts` already does). A whole-skirmish outcome test belongs at the end, once the list is empty |
| High | Plan | Milestone 6 has no closing gate | NEXT is step 6 of milestone 6, but its work now includes China/GLA hacks, tunnels and bikes (milestone 7 content). Step 5 and fog part 2 are "still open". STATUS line 4 still says "step 3" | Milestone 6 stays open while work drifts into milestone 7 breadth. The USA-vs-USA game never gets declared complete and play-tested against stock, which is the only evidence D32 accepts | Write a milestone 6 exit list (USA buttons, fog part 2, the AI's reached-but-unported list empty, one user play-test session against stock) and close it before more non-USA rosters |
| High | Fidelity | Damage-state and death presentation stubs | `TransitionDamageFX` 716 and `FXListDie` 1152 stubs. `ToppleUpdate` 76, `EjectPilotDie` 48, `PoisonedBehavior` 168 and `TempWeaponBonusHelper` 532 also stubs | Poison (Toxin Tractor, Anthrax) does no damage over time, pilots don't eject, so veterancy doesn't carry over, trees don't topple and temporary weapon bonuses never expire. The player sees these differences in every fight | Finish PLAN step 5 as one task covering these modules, before the remaining roster parts |
| Medium | Plan | The coverage metric is misleading | At least 20 stub names are matched by name to drive ported behavior. The factory still counts them as stubs | Steering and agents misjudge what is missing. It also breaks the "explicit inert stub" rule, because a stub that does something is neither a port nor inert | Give each name-matched module a `ModuleData` kind of its own, so the factory report is honest again. This is mechanical, from the generated tables |
| Medium | Blocker | Fog part 2 and shroud | PARTITION "Not ported: shrouders (GPS scrambler, `doShroudCover`) … ghost objects". Its stealth note is stale, since `e11fa21` ported stealth | Enemy buildings disappear when they leave sight instead of staying as last-seen ghosts. The GPS Scrambler and the Spy Satellite's reveal don't work, so scouting and base memory differ from stock | Make fog part 2 (shrouders, ghost objects, `setShroudClearingRange`) the next task after step 5. Fix the PARTITION note |
| Medium | Fidelity | Collision response and sequential script waits | STATUS "Remaining gameplay dependencies: collision response". SCRIPTS: "Wait/timer actions are not ported" | Units still overlap. AI sequential scripts skip their timing, so attack waves and garrison moves go out early | Port collision response as part of step 5. Port the wait/timer script actions in the AI-completion task |
| Medium | Scope | 47 templates refuse to build | Factory definition failures: `None` locomotor for bombs (Carpet Bomb, MOAB, Daisy Cutter, Anthrax), the Hellfire Drone and turret weapon selection | Some general powers and upgrades (the MOAB, Carpet Bomb and Anthrax bomb powers, Hellfire Drone) fail when used, and milestone 7 powers depend on the same templates | Fix the remaining template failures in the roster task: falling bombs (`None` locomotor), then the turret selection kinds |
| Low | Plan | Stale docs | STATUS headline "step 3" against NEXT "step 6". PARTITION lists stealth as not ported | New agents start from the wrong milestone state | Update both when the next task ends |

## Recommended direction

1. **Finish the stock USA AI's reached paths.** Outcome: a list in SCRIPTS of every
   script action, condition and AI path the stock USA AI reaches on Tournament Desert that
   is still a boundary (starting with the sequential-script wait/timer actions). Then port
   each one, with focused tests as it lands. When the list is empty, add one installed
   skirmish test pinning the AI's stable outcomes (base built, first attack reaching the
   enemy, a result on a long run). That test then guards finished behavior.
   Advances milestone 6's "against the stock USA AI" exit. Retires the open-ended AI
   risk.
2. **Damage lifecycle (finish PLAN step 5).** Outcome: `TransitionDamageFX` damage states,
   `PoisonedBehavior`, `ToppleUpdate`, `EjectPilotDie`, `TempWeaponBonusHelper`/weapon
   status and collision response on every object that has them. Give every name-matched
   stub its own module kind, so the factory report counts ports honestly. Advances
   milestone 6's "plays the same" tech-tree exit. Retires the damage-state fidelity risk
   and the misleading metric.
3. **Fog part 2 and the USA roster close.** Outcome: shrouders, ghost objects and the
   shroud-clearing range changes, the bomb templates that still fail, and the remaining
   NEXT step 6 parts (vehicle turrets, model condition states). Then a milestone 6 exit
   checklist and one user play-test against stock. Advances and closes milestone 6.
   Retires the risk that the milestone never closes.

China and GLA roster work should wait until milestone 6 closes. It is milestone 7, and
its shared systems (fog, damage lifecycle, command set) will be tested by then.

## Plan changes

- `docs/PLAN.md` milestone 6 sequence: add a final step "Exit: no reached stock-AI
  boundaries on Tournament Desert, then a whole-skirmish outcome test, fog part 2 and a
  user play-test of USA vs. the USA AI against the stock game".
- `docs/PLAN.md` milestone 6 sequence: split step 6 into "command set and special powers
  (done)" and "remaining USA roster". Move non-USA roster parts to milestone 7.
- `docs/NEXT.md`: make finishing the AI's reached paths (sequential-script waits first) the active task
  ahead of vehicle turrets. Put step 5's remaining modules next.
- `docs/STATUS.md`: change the headline from "step 3" to milestone 6 step 6 with step 5
  and fog part 2 open. Add "collision response" and "sequential script waits" to the
  remaining dependencies.

## Biggest strategic risk

Throughput is high (49 commits in two days), but the work is spreading wider before
milestone 6 is finished. The stock AI, the milestone's opponent, has open gaps that
nobody tracks in one place. The coverage metric counts working modules as stubs, and
nothing has been play-tested against the stock game. Roster breadth is easy to add, so
it keeps beating the AI's remaining pieces and the damage lifecycle to the front of the
queue. The fix is to give the AI a finite done list and finish it. Only then pin the
skirmish as a whole, close milestone 6 with a user play-test, and after that widen to
other factions.
