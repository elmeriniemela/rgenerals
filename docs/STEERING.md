# Project steering

## Position

Milestone 6 remains the nearest exit: USA versus stock USA AI on Tournament Desert,
closed by the user's play-test signoff. At `3cc14ca`, the fresh factory inventory
constructs all **2,115 templates without construction failures**, but reports
**37 templates with unsupported definitions**. Its 170 module types comprise
108 ported-only, three mixed and 59 stub-only; instance counts are 22,692 ported
and 2,980 stub (**88.4% classified ported**). An estimated source-breadth proxy is
**67.1% of lines in matched module implementation files**, not behavioral completion
or a full-port percentage. [STATUS](STATUS.md) has 48 capabilities: two done,
40 subsets, one reader, two previews, one partial and two not started; evidence
overlaps across 13 synthetic, 35 source-derived and 27 local-integration rows.
There are **72 commits since the previous review's measured head `d8428e3`**
(71 since its report commit `0266ffb`), without another milestone closing.

## Measurement and interpretation

- The fresh [factory report](../artifacts/steering-current-factory.json) comes from
  `cargo run --profile checked --locked -p rsage-cli -- --json sim factory`.
  It constructs templates and advances 30 frames; this is **local integration
  inventory**, not stock-executable or full gameplay evidence. The remaining
  2,054 objects reflect the later world state, not failed construction.
- Counts include delegated and client-only modules as ported
  ([factory classification](../crates/rsage-scenario/src/lib.rs)). A ported type
  may still have partial semantics. `ObjectDefectionHelper` (1,979 instances) and
  `TempWeaponBonusHelper` (532) account for **84.3% of stub instances**.
  These are template-use weights, not measured match frequency. The USA inventory
  test explicitly exempts these two for campaign defection and other-faction
  weapon bonuses; their weight does not make them the next USA task.
- The [source inventory](../artifacts/steering-current-inventory.json) matches
  module names to original `.cpp` filenames: 106 ported-or-mixed files contain
  40,433 lines; 55 stub-only files contain 19,798. Nine names do not match.
  Counting every line of a partly ported file as touched makes 67.1% an optimistic
  breadth estimate. It excludes shared nonmodule systems, headers and presentation.
  The original AI, Object, ScriptEngine, Map and System directories together contain
  **186,557 C++/header lines**; GameNetwork adds **36,614**. Those sizes identify
  substantial remaining scope, not a Rust/C++ completion ratio.
- The 72 commits remain in the active milestone-6 period: 39 touch simulation
  source and 55 viewer source, overlapping. Net additions are 5,687 simulation
  source lines and 15,431 viewer source lines. Retaliation (`664e954`), payload
  lifecycle (`78ed2e8`) and formations (`f2fde80`) are gameplay progress;
  bridges and additional maps (`1f087b2`) also overlap milestone 7b. This is not
  evidence of a stalled implementation, but it is evidence that milestone closure
  needs firmer scope than accumulated feature volume.
- Existing frame-cost reports show one benchmark completing in 826.03 seconds
  ([baseline](../target/perf/baseline.txt)) versus 513.92 seconds
  ([after](../target/perf/after3.txt)); at tick 27,000 both have 235 objects and
  reported frame work falls from 4.17 to 2.19 ms. These are historical local
  reports, not fresh validation of this head or a general verification-time trend.
  Scope selection is the clearest demonstrated throughput risk; these two samples
  do not establish recurring build/test failures or justify a process redesign.

The user's reported result is “close to the original” in [NEXT](NEXT.md), rather
than final signoff. Existing source-derived ports and local gameplay assertions
support individual behaviors; they do not prove full runtime compatibility.
The earlier review's difficulty, alliances and explicit definition-error concerns
have received implementations (`0453678`, `034c1c1`, `017a2a7`); do not keep
recommending those solved changes. State serialization and fresh-process replay
are already brought forward into 7a in [PLAN](PLAN.md).

## Risks and blockers

| Impact | Kind | Area | Evidence | Consequence if ignored | Mitigation |
|---|---|---|---|---|---|
| High | Plan | Milestone-6 closure scope | NEXT requires every PARITY row; its 46 rows include saves/replays (9), bridge destruction (7b), other-map presentation (7c) and the full shell. PLAN instead gates 7a on USA Tournament Desert signoff. | Milestone 6 can absorb later milestones indefinitely, delaying the full roster despite a playable USA game. | Give each gap a milestone; make NEXT require only the agreed milestone-6 subset. Keep essential presentation and new user reports in scope under D22. |
| High | Fidelity | Ground orders and recovery | [Movement](MOVEMENT.md#collisions) and [PARITY](PARITY.md) retain blocked `patchPath`/`findClosestPath`, AI_PANIC/AI_BUSY, guard locking, command refusal and map-edge goals. | Shared movement errors affect ordinary orders, dozers and stock AI, then multiply across all factions. | Port complete order/recovery transitions from AIUpdate, AIStates and AIGuard, with blocked-route, guard and interruption gameplay assertions. |
| High | Rework | General combat definitions | Fresh factory: 37 affected templates in six error categories, including eight turret/selection failures and eight no-primary-weapon cases. [Definitions](../crates/rsage-scenario/src/definitions.rs) still accepts one Turret and no AltTurret. Battle Bus and Scud Storm variants are among affected templates. | Adding factions through unit-specific exceptions would rebuild the same combat abstraction repeatedly. | At the existing 7a entry gate, expand module-derived weapon/turret/body semantics for roster-reachable failures. Keep cinematic-only cases explicit rather than making all 37 a new USA gate. |
| High | Blocker | Other-faction shared combat mechanics | Factory stubs include `TempWeaponBonusHelper` 532, `GenerateMinefieldBehavior` 63, `MobMemberSlavedUpdate` 27, `PropagandaTowerBehavior` 14 and `HordeUpdate` 13 instances. USA's inventory deliberately exempts the temporary-bonus helper. | A constructible roster would still lack faction-defining damage, grouping and support behavior. | After USA signoff, implement shared bonus/status lifetime and faction mechanic families before calling their units complete. The general combat/bonus layer is the highest-leverage missing subsystem for 7a. |
| High | Fidelity | Human-command combat lifecycle | PARITY lists `Weapon` preattack delay, sweeps/scatter, `DeployStyleAIUpdate` transitions and `SpecialAbilityUpdate` approach, disable and concurrency behavior, despite these families being classified ported. | Inventory success conceals timing and command differences a human repeatedly encounters. | Finish bounded source state machines with tick-anchored lifecycle checks; prioritize these over isolated visual details absent a new user report. |
| Medium | Determinism | Durable authoritative state | [Current determinism test](../crates/rsage-scenario/tests/installed/skirmish.rs) compares 6,000-frame runs and a clone, sampling every 500 frames; World is cloneable but has no complete serialized-state round trip. | Missing scheduler, AI, script or RNG state could surface only after roster expansion, making save/replay retrofit expensive. | Enforce PLAN's existing 7a serialization/fresh-process replay requirement early in 7a, including pending updates and commands. Compare rsage with itself; original Xfer formats and exact draw counts remain non-goals. |
| Medium | Blocker | Script and AI breadth beyond USA | [Scripts](SCRIPTS.md) maps the stock USA script set but retains Squad `chooseVictim` decisions, tunnel sequencing and other-faction power targets as boundaries; the original template catalog has 109 condition and 344 action types. | USA AI success cannot establish other-faction or campaign execution, and host approximations would create later rework. | Retain the current stock AIPlayer/ScriptEngine path. Port reached semantic families with the next faction, then one complete campaign mission at milestone 8; do not port the whole catalog speculatively. |
| Medium | Scope | Evidence overclaims | PARITY infers “the AI's own game is covered” from an earlier boundary-free 108,000-frame run. The current `usa_ai_fights_the_usa_ai` test reaches 38,000 and asserts losses/capture, not a winner; SCRIPTS still describes the old match. Forty STATUS rows remain subsets. | An absence of boundary notes can be mistaken for behavioral or complete-match parity, hiding uninstrumented limits. | Keep inventory, source-derived behavior, current local assertions and user play-testing distinct. Correct the owning evidence statements when those docs next change; preserve the user's signoff gate. |

## Recommended direction

New user play-test reports still take priority. Otherwise, these are the next three
bounded implementation tasks, all on the live USA skirmish path and all advancing
milestone 6 rather than starting 7a:

1. **Finish ground order recovery and guard transitions.** Port AIUpdate's blocked
   path recovery plus the related AIStates/AIGuard command, locking, sleeping and
   map-edge transitions. Outcome: blocked units and interrupted guards recover or
   refuse orders by the original rules, including AI_BUSY/AI_PANIC entry and exit
   where reached. Use exact stock-data gameplay checks for obstruction, resumed
   movement and guard interruption. This retires the broadest shared movement
   fidelity risk before weapon/ability approach behavior depends on it.
2. **Finish the Weapon/TurretAI firing lifecycle.** Port the remaining unturreted
   `PreAttackDelay`, fire-angle sweeps, scatter patterns and attack-move shot-limit
   handling as one firing-cycle batch. Outcome: ordinary USA orders preserve
   source aim, timing and shot decisions, with assertions through interruption and
   reacquisition. This retires combat timing risk and gives later abilities and
   faction weapons a reliable shared cycle; it does not require new roster units.
3. **Finish SpecialAbilityUpdate's command lifecycle.** Use Burton's timed and
   remote charges to exercise facing, LOS/contact approach, disabled pauses,
   detonation with no charges and concurrent abilities, including their existing
   icon/countdown feedback path. Outcome: these USA buttons work through their
   complete lifecycle rather than merely starting successfully. This retires a
   documented human-command gap and provides reusable ability semantics for 7a.

These three batches are not a promise that all USA gaps then disappear. The shortest
remaining path is to close the finite milestone-6 gameplay and essential-interface
list, including remaining deployment, aircraft, construction, radar and victory
limits, then obtain user play-test signoff. Keep default mouse controls and tactical
information ahead of cosmetic polish when selecting the following batch. There is
no measured basis for a calendar estimate or for starting all factions before that
signoff.

## Proposed plan changes — not applied

- **NEXT:** replace “every remaining row of PARITY” with the agreed milestone-6
  Tournament Desert subset, retaining new user reports as the first priority and
  listing the first bounded subsystem batch above as the immediate task.
- **PLAN, milestone 6:** explicitly separate required USA gameplay and essential
  controls/feedback from the PARITY entries assigned to 7b, 7c and 9, keeping user
  play-test signoff as the exit.
- **D22:** clarify that PARITY is a cross-milestone inventory and that recording a
  later-milestone gap does not itself promote it into the active task.
- **PLAN, 7a:** split the work into an initial general combat-definition/bonus and
  serialized-state foundation, followed by faction/general gameplay and AI batches,
  retaining the existing fresh-process replay requirement.

## Biggest strategic risk

The largest risk is treating the increasingly convincing USA slice as the progress
measure while leaving both its exit and the next shared-system gate open-ended.
The 72-commit span delivered real gameplay and presentation, but 59 module types
remain entirely stubbed, faction combat definitions still reject stock templates,
and durable world state is absent. A finite USA signoff scope followed by the
already-planned 7a foundations shortens the route to the complete game more than
either indefinite USA polish or premature unit-by-unit roster expansion.
