# Next: finish the first USA skirmish through gameplay priorities

Finish USA versus the stock USA AI on Tournament Desert, following milestone 6 in
[PLAN](PLAN.md#milestone-6-sequence-d32). Prioritize changes that affect what the
player can do, how combat works and whether the opponent sustains a match.
Drone lifecycles are implemented ([UPGRADES](UPGRADES.md#drones)); their user review
and the fog review remain pending in [UAT](UAT.md).
The viewer shows only the stock control bar layout ([VIEWER](VIEWER.md#stock-interface));
its visual review, with the radar, construction scaffolds and supply tooltips, is pending in [UAT](UAT.md).

## Outcome

Work through these four gameplay gates in order, as connected subsystem tasks:

1. **Usable USA roster.** Build, upgrade, command, fight with and replace every
   base-USA unit. Fix unavailable buttons, ineffective abilities and broken
   production paths. Include required buildings, research and special powers;
   template construction alone does not prove usability.
2. **Working aircraft combat.** Done for the base-USA jets: countermeasures, airfield
   loss and the Aurora/Stealth Fighter sorties ([AIRCRAFT](AIRCRAFT.md)).
3. **AI that handles resistance.** Keep the stock AI fighting after wave losses,
   rebuilding production and economy, capturing resources and reinforcing teams.
   Port script and team behavior needed by these interactions
   ([SCRIPTS](SCRIPTS.md#reached-boundaries-of-the-stock-usa-ai)).
4. **A complete contested match.** Verify player victory and defeat with working
   economy, fog, combat and end-of-match cleanup on the supported setup.

User play-testing and comparison with stock are deferred follow-up work, outside
this pass's completion gates. Continue implementation and headless acceptance
without waiting for review; keep pending observations in [UAT](UAT.md).

Defer cosmetic FX, sounds, animation polish, internal cleanup, exhaustive edge
cases and broader difficulty coverage unless they block these gates. Preserve
original rules, timings and player-visible quirks; prioritization does not permit
replacing original behavior with approximations. Keep unsupported scope explicit
in its owning feature doc.

## First reads

- For the immediate gate 1 task, an audit of the USA roster's command paths: the
  `play` tests under `crates/rsage-scenario/tests/installed/`, the USA command sets in
  the stock `CommandSet.ini` and the boundaries listed in each feature doc's "Not
  ported" section.
- Audit so far: every USA promotion's Command Center power fires; Leaflet Drop is done
  ([AIRCRAFT](AIRCRAFT.md#leaflet-drop)). The Spectre Gunship reaches "special power:
  ability kind not ported" (`SpectreGunshipDeploymentUpdate`, `SpectreGunshipUpdate`): port
  it next. A rank 8 test player comes from PLAYER_SET_RANKLEVEL in `scripts`.
- Technical wreck impulses now run through `ApplyRandomForce`, with a Crusader attack
  regression ([OBJECTS](OBJECTS.md#death-effects-and-objectcreationlists)).
- Spectre's positional-attack prerequisite is connected to player force fire
  ([ATTACK](ATTACK.md#ground-position-attacks)). Next trace the weaponless ship's
  target-eligibility checks through its contained gunner, then port deployment,
  orbit, retargeting, firing and departure together.
- Then: which other base-USA button (unit, upgrade or ability) is unavailable,
  ineffective or reaches a boundary in the skirmish.

## Acceptance

- Immediate task: each base-USA button found unusable gets a fix and a stock-data
  `play` test through its command path.
- Each gameplay gate gets focused stock-data command-path tests, covering relevant
  interruption, loss/replacement and accounting without exhaustive permutations.
- Retain the whole-skirmish AI-victory regression; expectation changes require a
  source-backed reason. Add active-opponent coverage and a player-victory outcome;
  an idle-opponent run alone cannot close the match gate.
- Run the required headless checks in [WORKFLOW](WORKFLOW.md). Add changed visible
  behavior to [UAT](UAT.md) and preserve pending reviews. Agents never launch
  graphical checks; pending user review does not block this pass.
- Close the milestone 6 implementation pass when all four gates have headless
  evidence; required gameplay boundaries must be resolved rather than hidden by
  disabled buttons or tests. Record deferred user comparison explicitly and make
  no claim of user-verified parity.
