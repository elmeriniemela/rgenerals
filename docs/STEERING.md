# Project steering review (2026-11-05)

Second review, measured at `95ee8f0`; it re-checks the 2026-11-02 review (`e87fe83`).
Estimates are labelled.

## Position

The port is in milestone 6, step 2 of its PLAN sequence (Player/Team and ScriptEngine
for the stock skirmish scripts). Step 1 (unified skirmish world) is done.
`scenarios/skirmish-start.json` runs 18,000 ticks (10 minutes) in about 3.7 s: the stock
USA Normal AI builds, expands, researches, trains teams, garrisons buildings and sends
attack waves that destroy player 1's base. Of the 34 commits since the last review,
about 17 are stock AI and scripts work. The other half is cleanup: docs went from 51 to
29, scenarios from 39 to 27, and about 6,800 lines were deleted.

Steps 3–5 have not started. Those are fog of war and shroud, `AISkirmishPlayer` build
lists, and the rest of the USA tech tree with the command set. STATUS has no row for fog
or for the command bar.

| Measure | Value |
|---|---|
| Factory world (`rsage --json sim factory`) | 183 module types: 25 ported, 160 stubs. Instances: 9,677 ported, 15,995 stubs. 2,598 stub updates are due in the first 30 frames |
| Change since the last review | Ported types 5 → 25; ported instances 5,145 → 9,677. Part of this is honest counting now that the unified world exists, not only new ports |
| Most-used stubs (instances) | `ObjectSMCHelper` 2115, `ObjectDefectionHelper` 1979, `StatusDamageHelper`/`SubdualDamageHelper` 1668, `FXListDie` 1152, `StealthUpdate` 1132, `FlammableUpdate` 851, `TransitionDamageFX` 716, `OCLSpecialPower` 196, `SquishCollide` 170, `SpecialAbility` 115, `StealthDetectorUpdate` 103 |
| Original source touched (SOURCE_INDEX) | 89 files, 164.6k lines (56 GameLogic files, 117.9k lines). Upper bound, since whole files are counted; the share actually ported is estimated at 25–35% of GameLogic's 186.6k lines |
| Rust | `rsage-sim` 37.0k lines (30.3k at the last review), scenario 6.6k, assets 11.3k, viewer 3.8k |
| Evidence | Every STATUS row is S, D or L. Nothing has been play-tested against the stock game |
| Scripts | All players together use 33 condition types and 56 action types (SCRIPTS). Five are still boundaries in the USA opening (NEXT part 9) |
| UAT | 34 pending reviews (31 at the last review), the oldest from 2026-10-12. None have been removed since the last review |
| Verification | About 30 s for the pre-commit crate checks, 3.7 s for the skirmish scenario |

### Previous recommendations

| Recommendation (2026-11-02) | Outcome |
|---|---|
| Stock oracle and original CRC spike | Dropped by D32 (same game to a player, not bit-for-bit). Right call: no work went into it, and the time went to the AI instead |
| One unconditional world, no scenario flags | Done. The factory counts are now an honest metric |
| Player/Team/ScriptEngine core ahead of unit depth | Followed. About 17 commits, and the opening now plays a full attack |
| Milestone 6 sequence in PLAN | Added and followed |
| Park runway jets | Followed (NEXT "Parked") |
| User batch review of UAT | Not done. The backlog grew 31 → 34 |

## Risks and blockers

| Impact | Kind | Area | Evidence | Consequence if ignored | Mitigation |
|---|---|---|---|---|---|
| High | Blocker | Fog of war and shroud not started | Milestone 6 exit names fog; no STATUS row; `StealthUpdate` 1132 and `StealthDetectorUpdate` 103 are stubs; targeting (`findClosestEnemy`) and the AI's `SKIRMISH_*` queries consult visibility in the original | The AI and targeting are being tuned in a world where everything is visible. When fog lands, acquisition, attack waves and the `skirmish-start` expectations all shift, so the tuning gets done twice | Do fog/shroud (PLAN step 3) right after part 9, before more AI condition work |
| High | Blocker | Special powers and command buttons | NEXT part 9 asks whether `TEAM_USE_COMMANDBUTTON_ABILITY` needs special powers; `OCLSpecialPower` 196 and `SpecialAbility` 115 are stubs; `SKIRMISH_SPECIAL_POWER_READY` is in part 9 | Part 9 either stalls on a 1000+ line dependency or ports command buttons only for upgrades. The second option is a special case that the command set (step 5) and the player's command bar will have to replace | Build one `CommandButton`/`CommandSet` dispatch shared by the AI and the player. Give special powers their own task |
| High | Fidelity | Widespread helper and damage stubs | `StatusDamageHelper`/`SubdualDamageHelper` 1668, `ObjectDefectionHelper` 1979, `ObjectSMCHelper` 2115, `FlammableUpdate` 851, `TransitionDamageFX` 716 | Damage, status and weapon effects a player sees (burning, subdual, disabled states) are missing from every fight. Each later port changes combat outcomes across many scenarios | Port the object helper set and status/subdual damage as one damage-lifecycle task in step 5 |
| Medium | Fidelity | Collision response | STATUS "Remaining gameplay dependencies: collision response"; `SquishCollide` 170 stub | Infantry are not crushed and units overlap. AI attack waves and the player's units clump in ways the original prevents | Fold collision into the damage-lifecycle task, or into fog's partition work |
| Medium | Plan | The ScriptEngine tail can grow without end | Part 9 is the ninth AI part; 89 condition/action types are in use; each part adds a few | Step 2 never closes, and steps 3–5 keep slipping while the long tail of script types gets polished | Close step 2 once part 9 ends; reached boundaries after that go to the step that owns their system |
| Medium | Scope | USA-only roster | STATUS "Other factions … Not started"; China/GLA limited to two units | Milestone 7 depends on faction-specific modules (GLA tunnels, China hacker/propaganda) that the shared systems were never tested against | Keep, but test the shared systems (fog, damage lifecycle, command set) on one non-USA template each |
| Low | Plan | UAT backlog | 34 pending, unchanged for three weeks | Visual regressions in older scenarios go unseen; entries describe behavior that has since changed | User batch review of the 34 entries; agents update entries in place |
| Low | Plan | Stale STATUS headline | STATUS line 4: "full two-unit gameplay is still incomplete" | New agents misjudge which milestone is active | Replace it with "milestone 6 step 2" |

## Recommended direction

1. **Command set and the remaining reached scripts (current NEXT part 9, widened).**
   Outcome: one `CommandButton`/`CommandSet` dispatch that `doTeamUseCommandButtonAbility`
   uses for the upgrade, production and object-upgrade kinds the stock scripts reach.
   Includes `doWarehouseSetValue` and the three conditions. Special powers stay an
   explicit boundary. Advances step 2's close and starts step 5's command set. Retires
   the special-case command-button risk.
2. **Fog of war and shroud.** Outcome: per-player shroud and fog cells from
   `PartitionManager` looker/shrouder data, `StealthUpdate`/`StealthDetectorUpdate`, and
   visibility in targeting and in the AI queries that check it. `skirmish-start` and the
   combat scenarios are re-baselined once. Advances the milestone 6 exit (fog). Retires
   the "tuned without fog" rework risk.
3. **Damage lifecycle and collision.** Outcome: status/subdual damage helpers, the
   object helper set, `FlammableUpdate`, `TransitionDamageFX` state and `SquishCollide`,
   each running on every object that has them. Advances the milestone 6 exit (USA tech
   tree that plays the same). Retires the helper-stub fidelity risk and the most-used
   stubs (about 9,000 instances, estimated from the table above).

Special powers (`OCLSpecialPower`, `SpecialAbility`, the general power timer) come after
these three as their own subsystem task. The player's command bar follows on the same
command-set dispatch.

## Plan changes

- `docs/PLAN.md` milestone 6 sequence: change step 5 to "Command set shared by the AI
  and the player, then special powers, then the remaining USA tech tree (runway jets)".
  Add an explicit damage-lifecycle and collision step between fog and step 5.
- `docs/PLAN.md` milestone 6 sequence: state that step 2 closes when the scripts reached
  by the stock USA opening run. Later script types go to the step that owns their
  system.
- `docs/NEXT.md` part 9: build command buttons through a general `CommandSet` dispatch
  rather than only the upgrade kind, and record special powers as the split point.
- `docs/STATUS.md`: add a "Fog of war and shroud — Not started" row and a "Command bar
  and special powers — Not started" row, and update the headline to milestone 6.

## Biggest strategic risk

The stock AI is being built on a world without fog, stealth, status damage or
collision. Each of those systems changes what the AI sees and how its fights end. The
longer AI work continues before they land, the more AI behavior has to be re-tuned and
re-baselined against `skirmish-start` afterwards. The script-type tail is open-ended
(89 types in use), so it can absorb every week of work while the shared systems that
milestone 6's exit needs stay unstarted. The fix is to close step 2 after part 9 and
move straight to fog. The AI is then completed against a world that sees and fights
like the original.
