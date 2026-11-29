# Project steering

## Position

Milestone 7a (full roster gameplay) is close to its exit. There are **16 commits
since the previous review's head `397de2f`**. They delivered all three tasks that
review recommended. Combat definitions now load from the original modules
(`b8abd8e`). The shared weapon-bonus, minefield and stealth-grant layer is ported
(`e4fa4f6`). The backlog now follows created objects (`44cd0f4`). Both the China and
GLA batches are done (`26b58c5` to `37fbb38`). A fresh `rsage --json sim factory` on
a clean export of HEAD gives:

- All **2,115 templates** construct. Definition failures fell from **37 to 4**:
  `FireWallSegment*` (InchForwardLocomotor) and `WaveGuide*` (WaterWaveLocomotor).
- Of 158 module types, 134 are ported, 23 are stubs and 1 is mixed (`OCLUpdate`).
  The last review counted 169 types. The instance total is the same (25,672), so
  the instance counts compare directly.
- Module instances: **23,564 ported and 2,108 stub (91.8%)**, up from 88.4%.
  `ObjectDefectionHelper` accounts for 1,979 of the stub instances.
- Original source behind the stub modules: **about 11,200 lines**, down from about
  19,800.

Every faction's list in `skirmish::faction_tech_tree_backlogs` is empty. All 12
factions and generals play the USA AI for 18,000 frames with no allowed boundary.
The USA and GLA mirror matches run 48,000 frames with no boundary. Installed gameplay
tests grew from 194 to 234. STATUS still lists other factions as `Partial` with
evidence `L`. No China or GLA play-test sign-off is recorded.

## Measurement notes

- **Factory inventory.** Built with `--profile checked` from `git archive HEAD`
  under `target/steering-head`. This is local integration inventory, not gameplay
  evidence.
- **Line changes since `397de2f`.** `rsage-sim` +5,811, `rsage-scenario` +2,121,
  `rsage-viewer` +82. That is about 72% simulation. The presentation drift that the
  last review warned about did not happen.
- **Remaining stubs by milestone (estimate, from module names and sizes).**
  - 7b maps, about 6,600 lines: `BridgeBehavior` (1,483), `BridgeTowerBehavior`
    (335), `BridgeScaffoldBehavior` (362), `RailroadGuideAIUpdate` (1,649),
    `RailedTransport*` (1,142), `WaveGuideUpdate` (936), `DamDie` (149) and
    `FloatUpdate` (185).
  - Campaign: `FlightDeckBehavior` (1,727), `BaikonurLaunchPower` (162) and
    `ObjectDefectionHelper` (185 lines, but on 1,979 templates).
  - The rest, about 2,700 lines, includes structure collapse and topple,
    `FireWeaponWhenDamagedBehavior`, `TensileFormationUpdate` and
    `CheckpointUpdate`.
  - The empty backlogs show that Tournament Desert skirmish reaches none of them.
- **AI scripts.** The 12 skirmish AI players use 56 action kinds and 33 condition
  kinds, the same as last time. `crates/rsage-scenario/src/scripts.rs` maps about
  75 action and 32 condition names (rough count of string literals). The catalog has
  343 actions and 103 conditions (`tables.rs`). The rest fall through to `Unported`.
- **Original subsystem sizes.** ScriptEngine 24,001 lines, GameNetwork 36,610 lines
  (neither started), AI 33,262 lines, Object 116,614 lines.
- **Not measured.** Verification time trend. No timing report covers this span.

## Risks and blockers

| Impact | Kind | Area | Evidence | Consequence if ignored | Mitigation |
|---|---|---|---|---|---|
| High | Determinism | Saves cover only USA state | `skirmish_is_deterministic_across_runs_and_saves` (`tests/installed/skirmish.rs`) runs only a FactionAmerica mirror for 6,000 frames. This span added a lot of new per-object state: minefields, Horde and bonus timers, Angry Mob nexus links, Battle Bus second life, demo-trap modes, HelixContain, neutron missile timers and salvage crates. No test saves and restores a China or GLA match. | A field missing from the save shows up only as a desync in replays or multiplayer, long after it was ported. Retrofitting gets harder as more state is added. | Run the same run, rerun and save-restore check on a China mirror and a GLA mirror, past the point where those modules are active (about 18,000 frames). |
| High | Fidelity | 7a exit evidence is short and only against the USA | Each general plays only the USA AI, and only for 18,000 frames (10 game minutes). China and GLA never play each other. Late-game script paths (superweapon timers, general powers) may not fire within 10 minutes. The tests pin outcomes but do not check that powers were used. | The backlog says "done" while some AI paths and cross-faction interactions (ECM against GLA, toxins against China infantry) have never run. These gaps then come up in play-testing, one report at a time. | Run every general for 48,000 frames. Add China against GLA. Check in each run that the faction's superweapon and at least one general power fired. |
| High | Fidelity | Pinned outcomes are rsage's own, not the stock game's | D28/D37: the tests pin rsage's current outcome. The Tank and Infantry generals destroy the USA AI's Command Center within 18,000 frames. In the GLA mirror both Command Centers still stand at 48,000 frames. Nobody has compared either result with the stock game. | Balance or AI drift that a player would notice passes every check. The 37 gap kinds were ported in 16 commits, so small rule errors are likely. | Ask the user to watch the same stock AI matchups in the original game and note coarse facts (first attack time, which side wins by 10 and 26 minutes). Compare them with the pins before sign-off. |
| Medium | Determinism | The replay criterion is still half met | `saves_and_replays_continue_the_same_game` (`crates/rsage-viewer/src/playback.rs:552`) reads the recorded replay but takes only `tick_limit` from it. It then reruns the in-memory fixture, so the deserialized command stream is never executed. The world is synthetic and has no player commands after tick 0. | The 7a serialization criterion is not proven. A message field that the replay format drops would show up only in multiplayer. | Add one installed test: a stock skirmish with player orders over time, recorded to JSON, read back, run in a fresh world, with the checksums compared every 500 frames. |
| Medium | Scope | 7b is now the largest gameplay gap left before milestone 8 | About 6,600 stub lines are map systems. Only Tournament Desert is play-tested (`docs/TERRAIN.md:575`). No per-map backlog exists like the per-faction one. | 7b has no measurable "done", the same problem 7a had before `faction_tech_tree_backlogs`. | Add `map_backlogs`: for each stock skirmish map, list the unported modules, locomotors and script kinds its map objects and scripts reach. |
| Medium | Scope | ScriptEngine for milestone 8 | About 75 of 343 actions are mapped (estimate). Campaign stubs: `ObjectDefectionHelper` (1,979 templates), `FlightDeckBehavior`, `BaikonurLaunchPower`, `WaveGuideUpdate`. | Milestone 8 starts with a large unstarted subsystem and no size estimate. | Before milestone 8, measure the action and condition kinds one chosen mission uses. Measure the same thing for 7b's map scripts. |
| Medium | Plan | 7c has no bounded exit | PLAN 7c is "the original visuals, effects, UI, audio and animation selection". It has no list and no backlog test. D22 parks a long list of rendering work until 7c. | 7c can grow without limit and delay milestones 8 and 9. Those carry the remaining large gameplay and determinism risk. | Give 7c a written exit list taken from the parked D22 items and the user's play-test reports. Allow milestone 8 measurement work to start before 7c ends. |
| Low | Plan | Feature-doc drift | `docs/SCRIPTS.md` says the USA mirror "runs past 108,000 frames without a winner". `usa_ai_fights_the_usa_ai` now pins player 1 losing its Command Center by 48,000 frames. SCRIPTS also says the targets of TEAM_ALL_USE_COMMANDBUTTON_ON_NEAREST_OBJECTTYPE (Disguise, GPS Scrambler, Frenzy) are unported. Frenzy and disguise now exist (`objects/bonus.rs`, `objects/stealth.rs`). | Future agents plan from stale boundaries. | Correct the owning SCRIPTS sections in the next commit that touches scripts. |

## Recommended direction

New user play-test reports still come first.

1. **Close 7a's gameplay evidence.** Extend the current NEXT (China mirror):
   - Add China against China and China against GLA, each for 48,000 frames with no
     allowed boundary.
   - Lengthen the per-general runs to 48,000 frames.
   - Check that each faction's superweapon and a general power fire.
   - Port whatever these runs reach.
   - Then give the user the viewer commands for China and GLA play-tests, together
     with the stock matchup facts to compare.
   - Outcome: a backlog that the AI actually exercised, ready for sign-off.
   - Exit advanced: 7a "a faction is done".
   - Risk retired: short, USA-only exit evidence.
2. **Serialization across the roster.** Run the run, rerun and save-restore
   determinism check on China and GLA mirrors. Add the stock-skirmish replay test
   that executes a deserialized recorded command stream. Fix every save field and
   message field that these tests find missing.
   - Outcome: the 7a replay criterion is met for all factions.
   - Exit advanced: 7a serialization, and milestone 9's foundation.
   - Risk retired: hidden desyncs in new faction state.
   - This could run before task 1's play-tests, while the user tests.
3. **7b measurement, then bridges.** Add `map_backlogs` over the stock skirmish map
   list. Then port the bridge family as one subsystem: `BridgeBehavior`, tower,
   scaffold, destruction and repair, and the pathfinding layer change. Bridges come
   first because more stock maps have them than railroads or wave guides (estimate;
   `map_backlogs` will confirm).
   - Outcome: a measurable 7b, and the most common map gameplay gap closed.
   - Exit advanced: 7b.
   - Risk retired: 7b having no measurable "done".

## Plan changes (not applied)

- **PLAN 7a:** a faction is done when its backlog is empty, its general runs last
  48,000 frames against the USA AI and in a mirror, its powers fire, its mirror passes
  save-restore determinism, and the user signs off.
- **PLAN 7a:** change "replays to the same state in a fresh process" to "a recorded
  command stream, deserialized and run in a fresh world, reaches the same state".
  This repeats an unapplied proposal from the last review.
- **PLAN 7b:** add a `skirmish::map_backlogs` measure; a map is done when its list is
  empty.
- **PLAN 7c:** replace the open-ended scope with an explicit exit list taken from
  D22's parked items and play-test reports.
- **D22:** allow milestone 8 measurement (mission script inventory) before 7c
  closes, without porting.
- **NEXT:** add China against GLA, the 48,000-frame per-general runs and the non-USA
  save-restore check to the China mirror task.

## Biggest strategic risk

The roster is now ported fast, and the tests pin rsage's own outcomes. Nothing
compares the results with the stock game except user play-testing, and none is
recorded yet for China or GLA. Thirty-seven gap kinds were closed in 16 commits.
Each was checked against the source by reading it, but cross-faction balance and AI
behavior were never checked as a whole. If 7a closes on backlog counts alone, the
balance and AI differences will surface later, mixed with 7b and 7c work, and they
will cost more to trace. Getting coarse stock reference facts for the AI matchups,
and a deliberate play-test sign-off per faction, is the cheapest way to keep "plays
the same" (D32) measurable. Behind that, ScriptEngine for campaigns and rsage's own
network lockstep are still unstarted. They need a size estimate before 7c can absorb
the schedule.
