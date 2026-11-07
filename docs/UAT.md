# User acceptance review

This is the shared queue for manual visual review. Agents append new scenario
entries to the bottom after headless checks; users review from the top and remove
entries after reviewing them. Agents update existing entries in place.
Removal means reviewed within the stated scope, not complete original-game parity.
Keep known implementation limitations in feature docs.

Agents: include the scenario path, what changed and what to inspect, plus relevant
known limits. Use the scenario's `review`/`expect` contract; avoid duplicate entries.
Preserve user edits and keep entries pending until the user reports review or
removes them. Read this file when adding or handling reviews, not in every task's
initial reads. Controls and review procedure: [VIEWER](VIEWER.md),
[WORKFLOW](WORKFLOW.md#visual-checkpoints-user-only).

User launch command (agents must never run it):

```bash
cargo run --release -p rsage-viewer -- scenarios/<name>.json --paused
```

## Pending reviews

### Humvee turret gun

Scenario `scenarios/humvee-turret-attack.json`. New: a produced Humvee attacks an enemy
Ranger and then a power plant with the stock `HumveeGun` through literal turret
idle/aim/fire/hold/recenter states. Inspect the HUD health, shots and state
expectations (stop at tick 850, attack again at tick 1050). Known limits: the static
model does not animate the turret, and passenger fire, missile upgrades and
projectile effects are not ported. Headless checks cover the scenario and replay;
visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/humvee-turret-attack.json --paused
```

### Crusader tank production and tread movement

Scenario `scenarios/crusader-duel.json` (until tick 451). New: a war factory builds a Crusader ($900,
300 frames); it appears at tick 404, drives the exit path with the original tread
controller (turns toward each goal, slows in sharp turns, brakes into the stop) and
waits near the north-east rally point. Inspect that the tank body and turret are drawn
at the unit position and follow the path. Known limits: static bind pose (treads do not
scroll, the turret does not aim), no weapon yet. Headless checks cover the controller
(oracle), the scenario and CLI/viewer agreement; visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/crusader-duel.json --paused
```

### Crusader duel

Scenario `scenarios/crusader-duel.json`. New: our produced Crusader and an enemy
Crusader (ordered to fight back by the enemy player at tick 452) trade shells aimed at
each other: both drive to range 150, stop and fire every 60 frames; after eight 60-damage
hits each, ours dies at tick 929 and the enemy at tick 930. Inspect the HUD health, shots
and AI-state expectations. Known limits: shells are drawn as a static yaw-only model, turrets are not animated,
and death effects (wrecks, ejected pilots, crates) are not ported
([PROJECTILE](PROJECTILE.md)). Headless checks cover the scenario and replay; visual review
is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/crusader-duel.json --paused
```

### Veterancy

Scenario `scenarios/crusader-veterancy.json`. New: a Crusader kills five Humvees and
is promoted at 200 experience (tick 1176): 576 health, 66-damage shells every 50 frames
instead of 60-damage every 60. Inspect the HUD experience, level, health and shot
expectations. Known limits: no promotion icon or sound; other bonus conditions are not
ported ([VETERANCY](UPGRADES.md#veterancy)). Earlier scenarios changed because their kills now
promote units (`ranger-sandbox.json`: last Ranger 36 health, the scripted sandbox click session: survivor 24 health);
headless checks cover all of it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/crusader-veterancy.json --paused
```

Scenario `scenarios/crusader-veterancy.json`. Changed: idle enemy Humvees now acquire the Crusader (any attackable unit, not only infantry) and shoot back, so the tank takes damage (37.5 of 576 at the end of the veterancy fight). Kill ticks and veterancy are unchanged. Inspect the HUD health expectations. Known limits: no stealth, fog or attack priorities ([TARGETING](ATTACK.md#targeting)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/crusader-veterancy.json --paused
```

Scenario `scenarios/crusader-duel.json`. New: destroyed Crusaders (ticks 929/930) now run their slow death: about 60 frames later each wreck is removed and a hulk plus debris pieces (turret, panels) appear, sink and vanish by tick ~1250. Inspect that the wrecks disappear and pieces appear around where the tanks stood. Known limits: pieces are drawn yaw-only (no tumble), no FX, sound or pilots ([OCL](OBJECTS.md#death-effects-and-objectcreationlists)) and the other Crusader scenarios behave the same. Headless checks cover it; visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/crusader-duel.json --paused
```

Scenarios `ranger-sandbox.json`, `crusader-veterancy.json`. Changed: every AI object's state-machine construction now draws the three nested attack-move machines' idle offsets (`AIAttackMoveToState` and the two `AIAttackFollowWaypointPathState` constructors, then the main machine), which shifts the logic random stream. Outcomes that depended on it changed: the sandbox's last Ranger ends with 42 health. Headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/ranger-sandbox.json --paused
```

Scenario `scenarios/crusader-attack-move.json`. New: a Crusader ordered to attack-move to (900, 700) stops to kill two enemy Humvees on the way (it stays in AI ATTACK MOVE TO on the HUD), keeps marching, idles at the destination and does not shoot the power plant it passes. In the sandbox, Ctrl plus right click attack-moves the selection. Known limits: no crates, formations or waypoint paths ([ATTACK_MOVE](ATTACK.md#attack-move)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/crusader-attack-move.json --paused
```

Scenario `scenarios/crusader-guard.json`. New: a Crusader ordered to guard (600, 520) drives to the point, leaves it to kill an enemy Humvee 215 units away (inside the guard circle), drives back and ignores a second Humvee 445 units away. In the sandbox, Alt plus right click guards a point. Known limits: no object/area guards, crates or follow attacks ([GUARD](ATTACK.md#guard)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/crusader-guard.json --paused
```

Scenario `scenarios/crusader-victory.json`. New: when the Crusader destroys the enemy's last building (tick 1370) player 2 is defeated at the end of that frame, its Humvee is killed and the HUD line `PLAYER 2 DEFEATED T1370 / WINNER 1` appears. Known limits: observers, alliances and tech buildings are not ported ([VICTORY](SCRIPTS.md#victory-conditions)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/crusader-victory.json --paused
```

Scenarios `scenarios/crusader-victory.json`, `scenarios/dozer-structures.json`. New: a destroyed or cancelled power plant now spreads debris pieces (39 for a cancelled site; about 40 plus two Ranger survivors for a destroyed one, which the victory check kills when the owner is defeated); dead debris in a footprint is cleared when a building is placed, so the cancel-and-replace replacement plant is object 45. Known limits: debris drawn yaw-only, no FX or sounds ([OCL](OBJECTS.md#death-effects-and-objectcreationlists)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/crusader-victory.json --paused
```

Scenario `scenarios/dozer-structures.json`. Changed: the dozer build lifecycle, sell and
repair scenarios are merged into one run. After the cancel-and-replace lifecycle, the first
plant is sold at tick 2601 (percent 99.9 after a 1.5 s pause, removed at tick 2781 with
$400 refunded and its five power gone); then an enemy Ranger attacks the replacement and
the idle dozer repairs it on its own, even under fire, back to 800 by tick 3330. In the
sandbox, Delete sells the selected structure and right click with a dozer repairs a
damaged friendly one. Known limits: no construction meshes or scaffold model, contain,
parking, mines, bridges or repair-while-building ([SELL](CONSTRUCTION.md#selling-structures), [REPAIR](CONSTRUCTION.md#dozer-repair));
headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/dozer-structures.json --paused
```

Scenario `scenarios/upgrade-composite-armor.json`. New: the Strategy Center researches Composite Armor ($2000, 1800 frames; the queue entry shows in the HUD); at tick 1812 the existing Crusader's health goes 480 to 680 and a Crusader built later has 680. Known limits: only MaxHealth and ExperienceScalar upgrade modules; no object upgrades ([UPGRADES](UPGRADES.md)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/upgrade-composite-armor.json --paused
```

Scenario `scenarios/overlord-scorpion-battle.json`. New: a Chinese Overlord and a GLA Scorpion (left) fight two Crusaders (right); the Overlord outranges them and survives with 920 of 1100 health, the Scorpion falls first. Known limits: no Overlord portable structure, Scorpion rocket or upgraded weapon sets; shells drawn as the static shell model ([PROJECTILE](PROJECTILE.md)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/overlord-scorpion-battle.json --paused
```

Scenario `scenarios/tomahawk-structure-attack.json`. New: a produced Tomahawk launcher, ordered at tick 801 to attack an enemy power plant ~400 units east, pitches its turret up and launches a missile every ~7.2 s; each missile climbs steeply from the rear rack to ~120 above the desert, cruises, dives within 100 of the plant and vanishes in the hit (150 damage); the sixth destroys the plant. Known limits: missiles and launcher are static models (yaw only, no turret/missile pitch, no exhaust or explosion effects) ([MISSILE](PROJECTILE.md#guided-missiles-tomahawk)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/tomahawk-structure-attack.json --paused
```

Scenario `scenarios/patriot-base-defense.json`. New: a powered Patriot battery acquires an attack-moving enemy Crusader, turns and pitches toward it and fires clips of four missiles (sixteen hits kill it at tick 444); after its power plant is sold (removed ~tick 785) the Patriot stops responding and the second Crusader destroys it near tick 1950. Known limits: static missile/turret models, no effects, no assist volleys ([BASE_DEFENSE](PROJECTILE.md#base-defenses-patriot-battery)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/patriot-base-defense.json --paused
```

Scenario `scenarios/missile-defender-squad.json`. New: three barracks-trained Missile Defenders walk into range of an enemy Humvee and kill it with tracking missiles (tick 711), then engage two Rangers whose missiles scatter around them (deaths at ticks 1070 and 1555). Known limits: no laser-guided ability, static missile models, no effects ([MISSILE](PROJECTILE.md#guided-missiles-tomahawk)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/missile-defender-squad.json --paused
```

Scenario `scenarios/ambulance-transport.json`. New: after three Missile Defenders kill an enemy Humvee (one dies, one is left at 10 health), the Ambulance beside them heals the wounded one 4 health per second while it is outside. Known limits: no heal icons/particles ([HEALING](TRANSPORT.md#healing-ambulance-and-autohealbehavior)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/ambulance-transport.json --paused
```

Scenario `scenarios/ranger-sandbox.json`. Changed: `AutoFindHealingUpdate` now stays awake every frame for human players as in the original, which changes the sleepy-update order; it leaves the sandbox session's last Ranger at 42. Headless checks cover it.

Scenario `scenarios/ambulance-transport.json`. New: after a fight, two Missile Defenders (one at 10 health) are ordered into an Ambulance; they walk to it and vanish inside on contact (~ticks 386 and 405), the wounded one regenerates 25 health per second, and on evacuation (tick 451) they reappear at the Ambulance's rear and side exit bones 8 frames apart and walk clear. Known limits: static models, no door animation, riders cannot fire ([TRANSPORT](TRANSPORT.md)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/ambulance-transport.json --paused
```

Scenario `scenarios/humvee-passengers.json`. New: two Rangers board a Humvee (hidden inside), which drives east; the riders shoot the enemy Rangers from its fire points along with its gun (both die by tick ~387); when an enemy Crusader destroys the Humvee (tick 937) the riders die with it. Known limits: static models, no burn effects ([TRANSPORT](TRANSPORT.md)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/humvee-passengers.json --paused
```

Scenario `scenarios/garrison-bunker.json`. New: three Rangers walk into a neutral civilian bunker and vanish inside (~ticks 165-195); the bunker becomes theirs. Three enemy Rangers attack-move past, shoot at the bunker and are killed from inside (by tick ~842). At tick 1051 the bunker is evacuated: the Rangers burst out from its center and walk clear, and the bunker reverts to neutral. Known limits: static models, no garrison flags or indicator colors ([GARRISON](TRANSPORT.md#garrisons-occupying-civilian-buildings)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/garrison-bunker.json --paused
```

Scenario `scenarios/comanche-attack.json`. New: a Comanche hovers 100 units up and attacks an enemy Crusader with four anti-tank missiles, reloads for 15 s and fires four more; ordered onto a Ranger it uses its cannon, then on its own finishes the Crusader (~tick 1224) and the last Ranger (~1284). Known limits: static models, the Comanche does not turn to aim, no exhaust or death effects ([AIRCRAFT](AIRCRAFT.md#air-attacks)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/comanche-attack.json --paused
```

Scenario `scenarios/patriot-comanche.json`. New: an enemy Comanche attacking a power plant is shot down by a Patriot battery (tick 327); instead of dropping it spins and spirals down for about five seconds (drawn gray), throws blade debris, crashes (~tick 476), blows into debris 1.5 s later and leaves a rubble hull for 3 s. Known limits: static models, no smoke trail, explosions or sounds ([AIRCRAFT](AIRCRAFT.md#shot-down)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/patriot-comanche.json --paused
```

Scenario `scenarios/ranger-move-attack.json`. Changed by turning to aim (re-baselined, headless checks cover them): `ranger-move-attack` (first shots ~tick 552, Ranger 1 ends at 30 health), `missile-defender-squad` (Rangers die at ~1100 and ~1710) and `ranger-sandbox` (survivor at 48). Visual review is pending: units should visibly turn toward their targets.

```bash
cargo run --release -p rsage-viewer -- scenarios/ranger-move-attack.json --paused
cargo run --release -p rsage-viewer -- scenarios/comanche-attack.json --paused
```

Scenario `scenarios/raptor-takeoff.json`. New: an Airfield builds two Raptors; each appears in its hangar after its space's door opens and taxis forward to its parking space, turning to the space's heading (~tick 665 and ~1330). Known limits: static models, the airfield and its doors are not drawn ([AIRCRAFT](AIRCRAFT.md#runway-jets-parking)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/raptor-takeoff.json --paused
```

Scenario `scenarios/raptor-takeoff.json`. New: a parked Raptor ordered east taxis to the runway start (via a turn point), pauses facing down the runway, rolls and lifts off (~tick 930), climbs past the runway end and flies to its destination, where it circles at hover height 100. Known limits: static model, no afterburner effects, the airfield is not drawn, no return to base ([AIRCRAFT](AIRCRAFT.md#runway-jets-takeoff-and-flight)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/raptor-takeoff.json --paused
```

Scenarios `scenarios/ranger-move-map.json`, `scenarios/ambulance-transport.json`. Changed: every terrain scenario now runs every ported system ([OBJECTS](OBJECTS.md#one-world)). Map units occupy the pathfinder, so Ranger 143 detours around a parked taxi and reaches its goal at ~tick 580; Ranger 144 turns on it as it passes but loses it before firing. The Ambulance's riders leave in the other order (the unhurt one first). Known limits: as before; headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/ranger-move-map.json --paused
```

Scenario `scenarios/skirmish-start.json`. Changed: a ten-minute two-player skirmish from the PlayerTemplate starts. Each USA player's Command Center stands on its start waypoint (player 1 north, player 2 south) with its dozer beside it and the lobby's $10000. Player 1 (recorded commands) builds a power plant and, with a second dozer, a barracks that trains one Ranger. Player 2 now runs the stock USA skirmish scripts and build list instead of the scripted opponent: its Command Center is rebuilt in place at tick 0, and its one dozer builds, in order, a power plant west of the Command Center (started at once, done ~1100), a supply center by the south-east warehouse (~2000), a barracks toward the map centre (~2900), an airfield (~4400), a war factory (~5200), a strategy center (~10800) and a second power plant (~11500). It trains no units (no Chinook, no attacks), so player 1's base stands to the end. Player 1's Ranger (~2110) now animates (run clip out of the barracks, then idle) although no Ranger exists at load. The airfield and supply center models now load and draw (untextured faces and texture-info chunks are accepted). Inspect that each building appears where the dozer drives, nothing overlaps, and the Ranger plays its clips. Known limits: map objects are not drawn, no construction meshes or door animations, the Command Center's other modules and AI team building are not ported ([OBJECTS](OBJECTS.md#skirmish-start), [SCRIPTS](SCRIPTS.md#skirmish-ai-base-building)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-start.json --paused
```

Scenario `scenarios/base-expansion.json`. Changed:
SupplyPileSmall now draws its static
W3DSupplyDraw full pile instead of being skipped. Check that piles appear at their
scenario positions while Chinooks gather; individual boxes do not hide as supplies
deplete. Viewer preparation now stops with a named error for unsupported presented
draws or failed model loads. Installed model checks and headless scenario expectations
pass; visual review is pending ([VIEWER](VIEWER.md)).

```bash
cargo run --release -p rsage-viewer -- scenarios/base-expansion.json --paused
```

Scenario `scenarios/skirmish-start.json`. Changed: the completed AI supply center now
spawns a free Chinook and trains three paid gatherers through original economy work
orders. Watch their deposits fund further base expansion (including a supply drop
zone and another plant). Player 1's produced Ranger now has ID 155 and still animates.
Combat-team production/attacks and the drop zone's own income behavior remain
unported ([SCRIPTS](SCRIPTS.md#economy-production-lifecycle)). Headless expectations
pass; visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-start.json --paused
```

Scenario `scenarios/skirmish-ai-recovery.json`. New: three Crusaders kill the AI's
starting dozer, then withdraw north on individual move orders. Once the build site
is safe, its Command Center buys exactly one replacement dozer; it leaves the
building, constructs power and a supply center, then Chinooks gather without any
recorded production orders for the AI. Inspect the replacement and resumed base
building. Static tank/Chinook models and missing construction/effects remain as
before. Headless expectations pass; visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-ai-recovery.json --paused
```

Scenario `scenarios/base-expansion.json`. Changed: each supply center now spawns its free
one-shot Chinook through its normal exit; paid production still charges normally.
The base expansion demo has an extra gatherer, shifted
runtime IDs and updated money/queue expectations; inspect the free exit, paid exit
and deposits. Headless
expectations pass; visual review is pending ([PRODUCTION](PRODUCTION.md)).

```bash
cargo run --release -p rsage-viewer -- scenarios/base-expansion.json --paused
```

Scenario `scenarios/skirmish-start.json`. Changed: the stock BUILD_TEAM script now
trains a reserve dozer early, and automatic production conditions build the first
three-Ranger and three-Humvee teams, followed by later infantry and Comanche teams.
Units exit on inactive instances and activate once the composition is ready; the
expectations show that transition. Both AI dozers build the base. The free Chinook
now waits for actual center completion, and the total gatherer count follows the
stock Normal side setting. Inspect the team compositions, Ranger animations,
factory exits and base expansion. Activated Ranger and Humvee teams now drive from
their exits to the AI's inner and outer perimeter polygon centers, beside the Command
Center, and guard them. At tick 5403 the first attack wave launches: the Humvees
drive north in two columns and the Rangers in infantry columns to the Center1
approach-path waypoint (about 990, 1511). Newly, each team then follows the Center1
path north as a team (ATTACKFOLLOW WAYPOINT PATH AS TEAM on the HUD; the Rangers start
once all three reach the waypoint). Newly, the stock scripts fortify the base: at tick
2869 a Fire Base (built from ~2906) and a Patriot (~3267) go on the north side of the
base circle toward the Center2 path, near (929, 1546) and (1076, 1546), and at ~5744 a
Patriot on the west toward Backdoor2 (448, 2096); at ~5439 the war factory starts TOW
Missile research. The Humvees (IDs 165, 167, 168) stop to attack player 1's base.
Newly, the stock 'USA Tank Priority' set orders their targets: the barracks falls by
~7000, the second dozer and Ranger by ~8000, the power plant by ~9000 and then, with
the Rangers and the second Fast Attack wave, the Command Center (~11000) and last
dozer (~11500). One first-wave Ranger survives near (954, 664); the Humvees go idle
near (976, 795) at the closest reachable cell to their hunt goal. Newly, at ~7399
SUPPLY_SOURCE_SAFE starts the base expansion: an airfield (done by ~10000), more
power plants and a strategy center (by 18000). From ~10000 three two-infantry
garrison teams walk to and occupy the neutral bunker on the plateau north-east of the
base (1567, 1583), the industrial building (1319, 1229) and the hangar (595, 1458),
which turn player 2's. By tick 18000 a later Fast Attack wave is following the Flank
path. Check that the defenses stand on the base circle, the garrison teams vanish into
their buildings and the bunker team climbs the plateau. Known limits: transport
partitioning, the Fire Base's sniper-damage pass-through
to its riders and the TOW weapon swap are not ported. Headless expectations
and CPU-only preparation pass; visual review is pending
([SCRIPTS](SCRIPTS.md#team-hooks-and-sequential-scripts), [GUARD](ATTACK.md#trigger-area-guards)).

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-start.json --paused
```

Scenario `scenarios/skirmish-ai-recovery.json`. Changed: the stock script pays for
its reserve before the starting dozer dies; it leaves the Command Center on an
inactive authored team, activates and resumes building once the Crusaders withdraw.
Newly, findPath fails toward its exit point, so the closest-path fallback ends its
exit path beside the Command Center by ~350; it takes Crusader fire (health 70) on
the way out.
Inspect that recovery and the completed center's free/paid Chinooks. The expectations
and runtime presentation IDs now follow that source behavior. Headless checks pass;
visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-ai-recovery.json --paused
```

Scenario `scenarios/base-expansion.json`. Changed: the free Chinook waits until its
supply center finishes construction. The Ranger therefore exits first; delivery
and account timings have changed. Inspect the completed center's free exit and both
Chinooks gathering. Headless expectations pass; visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/base-expansion.json --paused
```

Scenario `scenarios/skirmish-guard-area.json`. New: the stock skirmish with one
player-1 Ranger walking into the AI's outer perimeter polygon, now sent at tick 2600
so the fight ends before the 5403 attack launch (the run stops at 5400). Changed: the
lobby now starts with $20000, so the AI can pay for its new Fire Base and Patriot and
still field the Humvee team (IDs 166–168) in time; the intruder dies by ~5100. Inspect
that the Humvees stay posted until the Ranger enters `OuterPerimeter2` (around tick
4600). Then they chase it, kill it with their turret guns and drive back to the area
center (newly the two trailing Humvees fire the kill shots by ~5100 while the lead
Humvee turns back). The inner-perimeter Rangers never fire. Known limit: team target sharing is
not ported. Headless expectations
pass; visual review is pending ([GUARD](ATTACK.md#trigger-area-guards)).

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-guard-area.json --paused
```

Scenario `scenarios/skirmish-start.json`. Changed: at tick 1023 the AI's power plant
researches Control Rods ($500, done at 1923, AI power 5 to 10), so its Fire Base (~4100),
front Patriot (~4900), TOW research (~5800) and later IDs shift. Inspect the plant's
queue in the HUD. Known limits: no rod animation; special-power buttons are boundaries
([SCRIPTS](SCRIPTS.md#command-buttons)); headless checks cover it, visual review is pending.

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-start.json --paused
```

Scenario `scenarios/skirmish-start.json`. Changed: the AI detects an oil derrick near its
base and trains a two-Ranger capture team (~2300-2450) that waits by the barracks; the
spending delays TOW research to ~12300 and shifts later IDs. Inspect the two idle Rangers.
Known limit: capture orders are not ported ([SCRIPTS](SCRIPTS.md#attack-priorities-and-reached-conditions)).

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-start.json --paused
```

Scenarios `scenarios/skirmish-start.json`, `scenarios/skirmish-guard-area.json`,
`scenarios/skirmish-ai-recovery.json`. Changed: per-player shroud runs in the logic
(the viewer does not draw it yet); a human player's idle units only auto-target clear
objects. Guard-area and recovery IDs/money follow the AI's Control Rods and capture
team. Inspect that fights look unchanged ([PARTITION](PARTITION.md#shroud-and-fog)).

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-guard-area.json --paused
```

## Playable skirmish

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play.json
```

Change: command bar, build placement, minimap, control groups, fog drawing and map objects.
Look at: a whole match. Build with the Dozer, gather supplies, train, attack; button labels,
hotkeys and gray states; the ghost's green/red; fog edges; map objects' models and picking.

## Raptor sortie

```bash
cargo run --release -p rsage-viewer -- scenarios/raptor-sortie.json
```

Change: runway jets fly the whole sortie. Look at: takeoff, the attack run, the flight home,
landing along the runway, the taxi to the space and the reload wait.

## Supply Drop Zone

```bash
cargo run --release -p rsage-viewer -- scenarios/supply-drop-zone.json
```

Change: OCLUpdate and crates. Look at: the cargo plane's pass, parachuting crates landing on
the zone, the money rising.

## Drones

```bash
cargo run --release -p rsage-viewer -- scenarios/humvee-drone.json
```

Change: object creation upgrades and SlavedUpdate. Look at: the drone hovering, following.

## Battle plans

```bash
cargo run --release -p rsage-viewer -- scenarios/strategy-center-plan.json
```

Change: BattlePlanUpdate. Look at: the plan buttons showing checked, the health doubling.

## Building capture

```bash
cargo run --release -p rsage-viewer -- scenarios/ranger-capture.json
```

Change: the Ranger's capture ability. Look at: its button after the upgrade, the walk and wait,
the building changing tint. In `skirmish-play.json`, also try the AI using powers against you.

## All infantry animate

```bash
cargo run --release -p rsage-viewer -- scenarios/missile-defender-squad.json
```

Change: every template with clips poses per actor, not only Rangers. Look at: Missile Defenders
idling, running and firing with their own clips; other models unchanged.

## Particle Cannon

```bash
cargo run --release -p rsage-viewer -- scenarios/particle-cannon.json
```

Change: the Particle Cannon fires. Look at: a column walking across the War Factory from tick 7300,
the factory dying, the burning trail. The viewer draws the beam as a plain column.

## Radar and upgrade modules

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play.json
```

Change: the minimap needs a radar (the Command Center grants it) and goes dark if yours dies.
Upgrades now swap command sets and locomotors and apply weapon bonuses. Look at: the minimap
at the start, and after losing the Command Center.

## China and GLA

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-china.json
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-gla.json
```

Change: China and GLA can be played, and their gatherers work. Look at: Supply Trucks and Workers
gathering, Workers building, models that fail to draw. Faction powers are still partial.

## Faction weapons

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-china.json
```

Change: Gattling and Dragon tanks, Gattling Cannons, Technicals, Combat Bikes, Terrorists, MiG napalm and
Scorpion shells work; the Strategy Center's gun waits for Bombardment. Look at: these units fighting.

## Stinger Sites and tunnels

```bash
cargo run --release -p rsage-viewer -- scenarios/tunnel-network.json
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-gla.json
```

Change: Stinger Sites keep three soldiers (ring placement, no spawn point bones); Tunnel Networks share
one set of riders. Look at: a Rebel leaving the far tunnel, a Stinger Site's soldiers firing.

## GLA rebuild holes

```bash
cargo run --release -p rsage-viewer -- scenarios/rebuild-hole.json
```

Change: a destroyed GLA structure leaves a hole, and a Worker rebuilds it 20 seconds later. Bomb Trucks
detonate. Look at: the hole, the Worker you cannot select, the Barracks rising again.

## Hackers and the Black Lotus

```bash
cargo run --release -p rsage-viewer -- scenarios/china-hackers.json --paused
```

Change: a Hacker walks up to an enemy power plant, unpacks and keeps it disabled (its owner loses the
power); one Black Lotus steals $1000 from a supply center, another freezes a Humvee for 15 seconds.
Look at: the units stopping at range for a few seconds before the effect, the HUD money change.

## Internet hacking

```bash
cargo run --release -p rsage-viewer -- scenarios/china-internet-hack.json --paused
```

Change: the Hacker's Internet Hack button unpacks him and pays $5 every two seconds; a Hacker
entering an Internet Center hacks there. Look at: the money counter, the Hacker packing up for a few
seconds before walking when ordered to move.

## Charges and booby traps

```bash
cargo run --release -p rsage-viewer -- scenarios/charges.json --paused
```

Change: a Tank Hunter's TNT, Burton's remote charge (detonated at tick 600) and timed charge, and a
Rebel's booby trap that goes off when an enemy Ranger tries to capture the stash. Slow-death weapon
phases now fire. Look at: the units planting and running off, the buildings blowing up.

## Laser-guided missiles

```bash
cargo run --release -p rsage-viewer -- scenarios/laser-guided-missiles.json --paused
```

Change: the Missile Defender's laser button walks him into range of an enemy vehicle, paints it for a
second and fires laser-guided missiles until it dies. Look at: the pause before the first missile.

## Nuke Cannon deploying

```bash
cargo run --release -p rsage-viewer -- scenarios/nuke-cannon-deploy.json --paused
```

Change: Nuke Cannons move (they had no AI before) and unpack for about three seconds before
firing, then pack up before moving. Look at: the stop before the first shell, the pause
after the move order.

## Troop Crawler assault

```bash
cargo run --release -p rsage-viewer -- scenarios/troop-crawler-assault.json --paused
```

Change: Troop Crawlers come loaded with eight Red Guards and move (they had no AI before); ordered to
attack, the squad jumps out in range, fights, and climbs back in when the target is dead or they are
wounded. Look at: the riders list in the HUD emptying and refilling.

## Helix napalm bomb

```bash
cargo run --release -p rsage-viewer -- scenarios/helix-napalm-bomb.json --paused
```

Change: an upgraded Helix's Drop Napalm Bomb button flies it over the spot and drops a bomb every ten
seconds while it hovers there. Look at: the bomb falling and the plant's health dropping twice.

## Bomb Truck disguise

```bash
cargo run --release -p rsage-viewer -- scenarios/bomb-truck-disguise.json --paused
```

Change: the Bomb Truck's disguise button turns it into a copy of the clicked vehicle for other
players; enemies do not shoot it until it is within 100 of its target. Look at: the truck drawn as a
Humvee for player 2, the enemy Humvee holding fire, the plant blowing up.

## Toxin Tractor

```bash
cargo run --release -p rsage-viewer -- scenarios/toxin-tractor.json --paused
```

Change: the GLA Toxin Tractor is built and fights (its sprayer slot no longer rejects the template).
Look at: the tractor killing the Ranger; the toxin field and stream drawing are not presented.

## Combat Bike movement

```bash
cargo run --release -p rsage-viewer -- scenarios/combat-bike.json --paused
```

Change: GLA Combat Bikes move (their MOTORCYCLE locomotor was rejected). Look at: the bike driving
east and stopping.

## Combat Bike riders

```bash
cargo run --release -p rsage-viewer -- scenarios/combat-bike-rider.json --paused
```

Change: a Combat Bike comes with its Rebel and fires the rider's machine gun; when the rider gets off,
the bike topples. Look at: the Ranger dying, the bike vanishing after the evacuate at tick 600.

## Sentry Drone movement

```bash
cargo run --release -p rsage-viewer -- scenarios/sentry-drone-move.json --paused
```

Change: the Sentry Drone moves (its treads' rear turn pivot was rejected), so the USA AI's teams that
include it are built again. Look at: the drone swinging north around its rear and stopping.
