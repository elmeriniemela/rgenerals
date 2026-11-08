# Project steering review (2026-11-08)

Measured at `2345afd`. Replaces the outdated review at `5753958`.
This review changes no implementation or roadmap. Evidence is source-derived or
local integration; no graphical checks or gameplay suite were run for the review.

## Position

Milestone 6 is the closest exit: the stock USA AI now has a whole-skirmish
regression, damage/collision work has landed, and implemented fog changes await
user review. The remaining USA tech tree and active-opponent acceptance need
closure. Since the previous review, 36 commits changed 84 files in `crates`
(+6,421/−658 lines), mostly completing shared AI, damage, collision and visibility
paths. Every stock template constructs, but construction is not a complete
playable tech tree. STATUS still labels every capability with synthetic (S),
source-derived (D) or local integration (L) evidence.

| Measure | Current evidence |
|---|---|
| Factory construction | 2,115 templates, 2,115 objects at frame 0, no construction failures. At frame 30, 2,068 objects remain; expiry means this is not a construction success count. |
| Module coverage | 173 reported names: 73 have ported instances, 101 have stub instances (SpawnBehavior occurs in both). 17,428 ported and 8,244 stub instances; 2,030 stub updates over 30 frames. Classification counts are not gameplay coverage percentages. |
| Weighted stubs | ObjectSMCHelper 2,115; ObjectDefectionHelper 1,979; SubdualDamageHelper 1,668; ObjectWeaponStatusHelper and TempWeaponBonusHelper 532 each: together 6,826 of 8,244 stub instances. Smaller entries include OCLSpecialPower 196, SquishCollide 170, SpecialAbility 115, GenerateMinefieldBehavior 63 and CountermeasuresBehavior 40. Some already drive behavior outside stub dispatch. |
| Original source | GameLogic Object: 233 `.cpp` files / 116,615 lines; AI: 12 / 33,262; ScriptEngine: 5 / 24,001; Map: 3 / 4,761; System: 6 / 7,918. Total 186,557 lines. SOURCE_INDEX maps subsystems, not completed functions: ported source share cannot be measured from it. Withdraw the previous unsupported 40–50% estimate. |
| Rust source | `src/**/*.rs`: sim 48,941 lines, scenario 8,644, assets 11,361, viewer 6,069. Includes in-source tests and generated code; not a ported C++ percentage. |
| Installed evidence | 76 `#[test]` functions across installed modules, including content checks. `skirmish::usa_ai_destroys_an_idle_player` checks construction, a first wave and destruction by tick 19,100. Inspected, not rerun this review. |
| User acceptance | UAT retains the playable skirmishes and pending AI, damage, movement and fog observations. Pending entries do not establish comparison with stock. |

Fresh measurements used `cargo run --profile checked -p rsage-cli -- --json sim
factory --profile artifacts/stock.json`, repeated with `--frames 0`. Reports remain
local at `artifacts/steering-factory.json` and
`artifacts/steering-factory-initial.json`. History is `5753958..2345afd`; source
counts are read-only inventories of the [SOURCE_INDEX](SOURCE_INDEX.md) directories.
No comparable verification timings were gathered, so no verification-cost trend is
claimed. Commit count demonstrates activity, not an estimated release date.

## Previous recommendations reassessed

- **Reached USA AI paths: followed.** `9d7ec77` through `6f0a482` added common
  targets, command-button hunts/abilities, hooks, transport loading, displacement
  and the whole-skirmish test. [SCRIPTS](SCRIPTS.md#reached-boundaries-of-the-stock-usa-ai)
  owns the residual list. Its documented 54,000-frame idle-opponent run is existing
  evidence, not a run repeated here. Deferring waits was correct for this slice:
  SkirmishAmerica uses none of the unported wait actions.
- **Damage/collision: substantially followed.** `814d646`, `7743e99`, `20021c2`,
  `ae44df3`, `37139ee` and `ffdf99c` added damage states, poison, pilots, toppling,
  collisions and fire spread. The old review wrongly treated FXListDie and
  TransitionDamageFX as missing gameplay death logic; `3b16719` identifies them as
  client-only. Do not reopen step 5 to implement FX as simulation behavior.
- **Fog and milestone scope: followed in part.** PLAN now has an explicit exit,
  separates completed commands from remaining USA roster, and places other factions
  in milestone 7. `5b7b90b`, `f5e808d` and `a47463e` delivered view objects, sight
  bonuses and ghosts. Deferring GLA shrouders and China spying fits milestone 7.
- **Coverage classification: partial.** More typed modules and client-only
  classifications landed; name-dispatched behavior remains. Converting every stub
  mechanically is not itself the next gameplay outcome.
- **“47 failed templates”: reject the premise.** Frame-0 construction has no
  failures; frame-30 survivors were misread. `factory_report` separately records
  frozen probe projection errors and movement errors. The 1,248 “probe needs a
  primary weapon” and 453 “probe requires one ActiveBody” entries are not failed
  construction. Movement errors matter where the active loader consumes them.

## Risks and blockers

| Impact | Kind | Area | Evidence | Consequence if ignored | Mitigation |
|---|---|---|---|---|---|
| High | Blocker | Complete USA tree versus constructible templates | Fresh factory: unsupported HellfireDroneLocomotor for four variants, including base USA, and CountermeasureFlareLocomotor for two; CountermeasuresBehavior has 40 stub instances. `scenario/src/lib.rs` filters tech-tree products through `move_spec(...).is_ok()`. | A skirmish starts while a purchasable product remains unavailable; milestone 6's complete-tree exit is unmet. | Close USA production, upgrade and spawned-product lifecycles through active commands. Trace errors to consumers before claiming a power is blocked: payload bombs use a separate delivery path. |
| High | Fidelity | Passive-opponent evidence is narrower than a playable AI | `installed/skirmish.rs` has start and idle-player tests. SCRIPTS retains unreached USA actions/conditions, recruitment/capture and teamAutoReinforce; difficulty is unported. | Player counterplay can reach an unported branch despite a boundary-free idle run. | Exercise defended bases, losses/rebuilding and neutral capture; port reached original team/AI paths. State the supported map/difficulty rather than inferring all difficulties from Normal evidence. |
| High | Plan | Milestone exit needs human evidence | NEXT says fog changes are implemented; its remaining gate is UAT. UAT retains recent fog, collision and combat observations; PLAN step 7 is open. | Headless ports accumulate without identifying the differences D32 ultimately judges. | Keep UAT pending, give the existing viewer command, and finish USA work while the user reviews; close milestone 6 after the supported game is compared with stock. |
| Medium | Rework | Module ownership and coverage disagree | `objects/payload.rs` recognizes SquishCollide and ParachuteContain through `ModuleData::Stub`; `objects/special_power.rs` executes SpecialAbility through `Kind::Unported`. OBJECTS claims ported behavior never dispatches by name. | Counts misdirect priorities; implementing a nominally missing module can duplicate existing behavior. | Consolidate ownership when extending its lifecycle and make report/document boundaries truthful; do not substitute detached registry cleanup for gameplay completion. |
| Medium | Blocker | Shared faction and mission systems | PARTITION leaves shrouders/spying open; SCRIPTS names other generals' command-button waits and map-script/reinforcement gaps; GenerateMinefieldBehavior has 63 stub instances. | Unit slices cannot finish whole factions; campaigns cannot rely on the skirmish script subset. | After USA exit, port connected faction systems including script waits and command paths; defer general mission scripting to milestone 8 unless a roster needs it. |
| Medium | Fidelity | Presentation cannot express much simulated behavior | VIEWER animates only Ranger-derived draw data; AIRCRAFT draws crash roll/pitch yaw-only; MODELS leaves original draw-condition selection open. | Human tests can mistake absent animation/FX for broken logic, and complete release remains beyond simulation breadth. | Record limits during USA review; implement shared draw-condition/turret/animation selection for milestone 7 instead of hand-authored unit visuals. |

## Recommended direction

1. **Complete the USA production and upgrade product lifecycle (step 7).**
   Outcome: base USA command sets can build, upgrade, spawn, lose and replace their
   products in the shared world, including Hellfire drones and countermeasures.
   Audit active consumers, not the legacy probe failure list. Stock-data acceptance
   covers producer loss, interruption and upgrade cleanup. This retires the clearest
   concrete complete-tech-tree blocker. Keep completed fog changes pending in UAT
   during this work; do not invent more fog work to avoid waiting for the user.
2. **Complete USA AI responses to an active opponent and the skirmish exit (step 8).**
   Outcome: connected original team, recruitment/capture and rebuilding paths work
   when the player contests the map or destroys the economy. Add focused installed
   tests and a whole-skirmish defeat/victory result; the current long test checks
   destruction and that the AI is not defeated, not the losing player's defeat.
   Retain the idle-player regression and finish the user's USA comparison with stock.
   This retires the assumption that one passive run defines the whole opponent.
3. **Port connected faction concealment and area-denial systems (milestone 7).**
   After milestone 6 exit, begin GLA mine creation/collision, shrouding and their
   stock command/script availability waits. Outcome: complete creation-to-removal
   and visibility behavior in active orders, not an isolated registry or diagnostic.
   This is a bounded faction-wide subsystem with gaps visible in factory and feature
   docs; follow with China's vision consumers. Keep broader campaign waits scoped
   to their eventual missions unless this task reaches them.

The first two tasks close milestone 6; the third starts milestone 7. Fog review can
proceed now with the user-only command:

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-usa.json
```

## Plan changes proposed

- NEXT: after pending fog acceptance, make the complete USA product lifecycle the next implementation task with connected command/upgrade acceptance.
- PLAN step 8: qualify reached-boundary coverage by supported map, difficulty and opponent interactions, and assert defeat/victory alongside the idle-player regression.
- PLAN milestone 7: identify concealment/area-denial, required script waits and draw-condition selection as connected roster prerequisites, without moving full presentation ahead of milestone 6.
- D22 and D32: retain both; observed progress supports whole-subsystem gameplay work and user comparison, not executable exactness.

These are proposals only; no roadmap, decision or task brief was edited.

## Biggest strategic risk

The risk has shifted from unchecked roster breadth to mistaking construction and a
boundary-free passive match for complete gameplay. Recent commits reduced shared
system gaps, but products can still be excluded by movement support, counterplay
branches remain unexercised, and presentation limits complicate human comparison.
Finish connected USA paths, obtain pending user evidence, then expand factions.
Module percentages and an invented ported-source estimate cannot replace that exit.
