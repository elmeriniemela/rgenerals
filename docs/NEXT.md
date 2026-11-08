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
- Next connected roster path: Chinook COMBATDROP, from
  `ChinookAIUpdate` through the rappel states. Boarding, flight, evacuation and
  takeoff/landing command deferral are connected ([TRANSPORT](TRANSPORT.md#chinook-transport-flight)).
  Cover drops onto terrain and into
  occupied buildings, competing orders and transport loss through the player command.
- Spectre deployment, orbit, retargeting, fire and cleanup are connected
  ([AIRCRAFT](AIRCRAFT.md#spectre-gunship)); Leaflet Drop is also done.
- Technical wreck impulses now run through `ApplyRandomForce`, with a Crusader attack
  regression ([OBJECTS](OBJECTS.md#death-effects-and-objectcreationlists)).
- Active-opponent player victory and the AI's final sell-off have coverage
  ([SCRIPTS](SCRIPTS.md#reached-boundaries-of-the-stock-usa-ai)); sale callbacks release
  occupants and clear parked aircraft ([CONSTRUCTION](CONSTRUCTION.md#selling-structures)).
- Patriot assistance, finite shot limits and shared reloads are connected
  ([PROJECTILE](PROJECTILE.md#base-defenses-patriot-battery)).
- War Factory repair ([PRODUCTION](PRODUCTION.md#repair-docks)) and Barracks healing,
  with the AI's heal-pad search ([TRANSPORT](TRANSPORT.md#healing-ambulance-autohealbehavior-and-heal-pads)),
  are connected, as are CIA Intelligence ([PARTITION](PARTITION.md#shroud-and-fog)) and the
  Bombardment gun ([UPGRADES](UPGRADES.md#battle-plans)).
  Weapon buttons (Ranger flash-bangs, Comanche rocket pods; Burton's knife untested) work
  ([ATTACK](ATTACK.md#weapon-locks)). Per-rider exit buttons work
  ([TRANSPORT](TRANSPORT.md#lifecycle)). Still unusable: the Chinook's COMBATDROP. Remaining unported base-USA modules: the Ambulance
  and Biohazard Tech cleanup (`CleanupHazardUpdate`/`CleanupAreaPower`) and the
  Avenger/Paladin point-defense parts still listed in their docs.

## Acceptance

- Immediate task: fix each unusable base-USA button found by the audit, with stock-data
  `play` tests through its command path.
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
