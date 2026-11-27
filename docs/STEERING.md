# Project steering

## Position

Milestone 6 is closed and milestone 7a (full roster gameplay) is active. Its NEXT
task is the 7a entry criterion: combat definitions from the original modules.
There are **34 commits since the previous review's head `3cc14ca`**. They delivered
all three tasks that review recommended: order recovery (`2dc8885`), the firing
lifecycle (`1512aed`) and the special-ability lifecycle (`2950c96`). They also
delivered whole-world save and restore (`c3943dd`) and the milestone-6 sign-off
(`1a237ce`). A fresh `rsage sim factory` on a clean export of HEAD gives:

- All **2,115 templates** construct, and **37** have definition failures.
- Of **169 module types**, 107 are ported, 59 are stubs and 3 are mixed.
- Module instances: **22,692 ported and 2,980 stub (88.4%)**.

These numbers are **identical to the previous review**. Stub-only module source is
still **19,798 lines**. Ported or mixed module source is about 39,187 lines (66.4%).
This is an optimistic breadth proxy, not a completion ratio. STATUS has 48
capabilities: two done, most subsets, one partial (other factions) and one not
started (campaign). Evidence is source-derived or local integration. No other
faction is play-tested. The installed gameplay tests grew from 175 to 194.

## Measurement notes

- **Factory inventory.** Built with `--profile checked` from `git archive HEAD`
  under `target/steering-head`, so the concurrent agent's uncommitted changes are
  excluded. This is local integration inventory, not gameplay evidence.
- **Line changes since `3cc14ca`.** `rsage-viewer` +13,818, `rsage-sim` +4,188 and
  `rsage-scenario` +2,199. That is about 68% presentation, as milestone-6 closure
  required.
- **Faction backlogs.** `skirmish::faction_tech_tree_backlogs` pins 13 China gaps
  and 24 GLA gaps. Each USA faction lists only `TempWeaponBonusHelper`. The
  original source behind China's and GLA's stub modules is about **9,200 lines**
  (estimate from `.cpp` sizes, including the Sabotage crate family's 1,636).
- **AI scripts.** The scripts of all 12 skirmish AI players use 33 condition kinds
  and 56 action kinds. Only **7 conditions and 11 actions** are not also used by
  SkirmishAmerica, measured from `artifacts/skirmish-scripts.json`. The original
  catalog has **109 conditions and 344 actions** (`Scripts.h`).
- **Determinism.** `rsage-sim` uses no `HashMap`, `HashSet` or `RandomState`.

## Risks and blockers

| Impact | Kind | Area | Evidence | Consequence if ignored | Mitigation |
|---|---|---|---|---|---|
| High | Plan | The 7a "done" measure undercounts | `tech_tree_gaps` (`crates/rsage-scenario/src/lib.rs`) scans command-set build trees and the templates loaded at start. Weapon projectiles are scanned: `NeutronCannonShell` brings in `NeutronBlastBehavior`. OCL objects from special powers are not scanned. China's list has no `NeutronMissileUpdate` (3 stub instances) or `NeutronMissileSlowDeathBehavior` (4), although the Nuke Silo fires `NeutronMissile`. The mines that `GenerateMinefield` places (`MinefieldBehavior`, 3) are missing too. The scan also ignores script and team boundaries, and partial behavior inside modules counted as ported. | A faction's list reaches zero while its superweapon, mines and AI paths still hit boundaries. Sign-off then turns into rediscovery during play-testing. | Follow OCL, special-power and weapon object references when collecting templates. Add a per-faction AI-against-AI run that rejects unlisted boundaries, like `usa_ai_fights_the_usa_ai`, as each faction's exit evidence. |
| High | Blocker | Shared weapon-bonus layer | `TempWeaponBonusHelper` tops every faction's list: 532 instances, 18 to 43 templates per faction, 151 source lines. `WeaponBonusUpdate` (206), `PropagandaTowerBehavior` (649) and `HordeUpdate` (441) are China bonus sources. | Each faction would wire bonus conditions separately (Frenzy, Horde, Propaganda, Nationalism), and they would need rework later. | Port temporary and conditional weapon bonuses as one shared layer together with the NEXT combat-definition task. |
| High | Plan | Module coverage stalled | Factory counts unchanged since `3cc14ca`. Of the 34 commits, 21 touched little or no simulation code. | 7a can drift into presentation the same way milestone 6 did. That presentation belongs to 7c. | Under D22, a 7a commit may add presentation only when a faction's play-test needs it. Report the factory stub count in each faction commit message. |
| Medium | Rework | Combat definition failures | 37 templates: 8 with no PRIMARY, 11 with an unsupported numeric domain, 6 missing `AttackRange`, 8 with unsupported turret aiming or weapon selection, plus 4 unsupported locomotors. Reached in skirmish: Scud Storm, Battle Bus, Demo Trap and the Demolition general's no-primary units. | Template special cases would grow one faction at a time. | NEXT already targets this. Keep campaign-only templates (Battleship, `CINE_*`) out of scope as reported boundaries. |
| Medium | Scope | ScriptEngine breadth for milestone 8 | ScriptEngine is 24,001 lines. Skirmish scripts reach 56 of 344 actions and 33 of 109 conditions. Campaign maps need most of the rest, plus cinematics, briefings and defection (`ObjectDefectionHelper`, 1,979 instances). | 7a will not grow script coverage. Milestone 8 will hit a large, unstarted subsystem. | Do not start it now. Before milestone 8, measure the action and condition kinds one chosen mission uses, as done here for skirmish. |
| Medium | Determinism | Fresh-process replay (7a criterion) | Save and restore into a newly built world is checked in-process (`skirmish_is_deterministic_across_runs_and_saves`). The viewer records a replay, but no test replays a recorded command stream in a fresh world. | 7a's serialization criterion stays half-met. Command-path state that saves miss would surface only in multiplayer. | Add one installed test that replays a recorded command stream, read from its JSON, and compares checksums. The absence of hash-ordered containers makes a separate process unnecessary. |
| Low | Fidelity | Untested faction mechanics | Tunnels, disguise and the Overlord's contain are already ported (TRANSPORT, ATTACK) but only exercised through USA content. GLA Stealth stops at start (`GrantStealthBehavior`). | Small. Partial semantics may show up during play-testing. | Cover them in each faction's gameplay tests. |

## Recommended direction

New user play-test reports still come first.

1. **Combat definitions and the weapon-bonus layer.** This is the current NEXT,
   extended. Port `WeaponSet` slot-only sets, default ranges and numeric domains,
   and `TurretAIData` defaults with `AltTurret`. Add `TempWeaponBonusHelper` and
   `WeaponBonusUpdate`, which apply and expire weapon bonus conditions.
   - Outcome: no reached `weapon set:` row, and no bonus helper on any faction's
     list.
   - Exit advanced: 7a entry criterion. Every faction list shrinks.
   - Risk retired: per-faction combat special cases.
2. **Measurement and replay foundation.** Extend `tech_tree_gaps` to OCL, special
   power and weapon children. Add per-faction AI-against-AI boundary runs and the
   recorded-command replay test.
   - Outcome: an honest, complete backlog per faction, and 7a's replay criterion
     met.
   - Exit advanced: the 7a done definition and its serialization criterion.
   - Risk retired: an undercounted backlog.
   - This is small and could fold into task 1 or 3.
3. **China faction batch.** Port `GenerateMinefield` with `MinefieldBehavior`,
   `Horde`, `PropagandaTower`, `HelixContain`, `Overcharge`, `EMPUpdate`,
   `CashHackSpecialPower`, `SpyVisionUpdate`, `MissileLauncherBuildingUpdate`,
   `NeutronMissileUpdate` and the neutron blast and death modules. Also port the
   China AI's script deltas.
   - Outcome: China's three generals reach an empty list, ready for the user's
     play-test.
   - Exit advanced: the first 7a faction.
   - Risk retired: other-faction AI and powers left unproven.
   - China goes before GLA because its list is shorter (13 kinds against 24) and
     reuses the shared bonus layer. GLA follows with its crate-collide family and
     the Stealth general's start blocker.

## Plan changes (not applied)

- **PLAN 7a:** define "a faction is done" as an empty backlog that includes OCL and
  special-power children, plus an AI-against-AI run with no unlisted boundary,
  plus the user's sign-off.
- **PLAN 7a:** change the replay criterion from "a fresh process" to "a recorded
  command stream, reloaded from its serialized form into a fresh world", because
  the simulation has no process-global state.
- **NEXT:** add `TempWeaponBonusHelper` and `WeaponBonusUpdate` to the
  weapon-set task, so the entry criterion lands as one combat-definition batch.
- **D22:** state that during 7a, presentation work for a faction is limited to
  what its play-test needs. Other visuals wait for 7c.

## Biggest strategic risk

The roster gap is now small and well bounded: about 9,200 source lines of stubs and
18 script kinds. The larger risk lies past 7a. ScriptEngine coverage for campaigns
is roughly 16% of actions, and GameNetwork (36,614 lines) is unstarted. Neither
grows while the work stays on skirmish. In the last span, presentation took about
two thirds of the added code while module coverage did not move. If 7a follows the
same pattern, the shared simulation systems that milestones 8 and 9 depend on will
start late. Keep 7a to gameplay, close it by faction quickly, and measure
milestone 8's script needs before that milestone starts.
