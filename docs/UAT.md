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

Chinook transport: in `scenarios/skirmish-play-usa.json`, order Rangers into a
Chinook and check that it lands for boarding. Fly it elsewhere and evacuate; it
should land, let the passengers out and take off again. Replace move orders while
it lands and takes off, and check that the latest order wins. With Rangers aboard,
use Combat Drop onto terrain and an enemy-held civilian building: Rangers descend,
clear defenders (one Ranger sacrifices himself for two defenders), and survivors
enter. Missile Defenders stay aboard. Replace move orders during the drop and check
that the latest runs afterward. Rope graphics and rappel animation are pending;
review the command and gameplay outcomes. Review pending.

Selling: in `scenarios/skirmish-play-usa.json`, train two Raptors, send one into the
air, queue a third and sell the Airfield with Delete. The queue is refunded and
the parked Raptor dies immediately; the airborne one survives the start of selling.
The building refund arrives after the scaffold sinks. Review pending.

## Play USA, China or GLA

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-usa.json
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-china.json
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-gla.json
```

USA AI: the units of a hunting attack wave focus their fire on one target together
(the next target once it dies) instead of each shooting its own closest enemy. Around
12 minutes its Strategy Center switches to Hold the Line. Hunting Missile Defenders fire laser-guided
missiles at your vehicles and a hunting Colonel Burton plants timed charges on your
buildings.


Movement: park several of your vehicles in a tight row across a dozer's way and order
the dozer through them. The vehicle in its path drives a few cells aside (pushing a
neighbour along if needed) and the dozer passes.

USA AI Rangers keep firing rifles after the AI buys flash-bang grenades; they never
throw a grenade on their own.

Upgrades: let enemy Missile Defenders shoot down a Humvee's drone. The Humvee's drone
button becomes available again and buys a new drone.

Point defense: park a Paladin beside one of your buildings and let an enemy Tomahawk fire
at the building. The Paladin's laser shoots the missiles down before they land.

Damage states: drive a vehicle until its health bar is red (below about a third). It
moves at its damaged speed (a Humvee at half speed) until repaired.

Poison: let an enemy Toxin Tractor spray your Rangers, then pull them out. They keep
losing health for a few seconds and usually die; a hit Ranger healed by an
ambulance is cured.

Pilots: get a vehicle to veteran (two or three kills) and let it be destroyed on the
ground. A veteran pilot jumps out and nearby enemies ignore him for about two seconds.

AI pilots: destroy a veteran vehicle of a computer opponent on the ground near its other
vehicles. Its pilot walks to the closest healthy vehicle and climbs in, and that vehicle
shows the veteran chevron.

Elite repair: get a Crusader to elite (three kills of equal units) while damaged. Once
it shows the elite chevron, its health bar refills slowly without a repair unit.

Parachute pilot: get a Comanche to veteran and let a Patriot battery shoot it down. When
its blades fly off, a pilot drops out under a parachute and lands near the crash.

Toppling: drive a tank through a palm tree. The tree falls over away from the tank (the
viewer shows only its turn, not its tilt), a stump appears, and the fallen tree sinks away
after about 20 seconds.

Avenger target painting: order an Avenger and a Crusader to attack the same enemy building.
The Crusader fires about one and a half times as often as a Crusader shelling another
building alone (the designator laser itself is not drawn).

Fling deaths: kill infantry with rockets or an explosion (a Rocket Buggy against a
Ranger). The body is thrown through the air in a random direction (no flailing animation),
lands and lies there about 8 seconds before it is removed.

Jet crash: fly a Raptor over an enemy Patriot battery until it is shot down. It falls
straight ahead along its heading without turning, hits the ground, slides a little and
explodes into debris a moment later.

Collisions: order a column of tanks along one road, or two tanks head-on. Tanks behind
slow down instead of driving through the leader; a tank meeting your Rangers makes them
step aside. Destroy a tank: its debris pieces bounce apart instead of overlapping.

Fire spread: fire the Particle Cannon or a Daisy Cutter into a grove of palms. The trees it
hits burn, and a few seconds later the unhit trees beside them catch fire too.

Superweapon view: fire the Particle Cannon or a Daisy Cutter into the shroud. The area around
the target stays revealed for about 30 seconds, then fogs over again a few seconds later.

Search and Destroy: switch the Strategy Center to Search and Destroy. After the transition
the revealed area around the center doubles and your infantry and vehicles see a little
farther; switching to another plan shrinks it back.

Ghost buildings: scout an enemy base, then pull back so it fogs. Its buildings stay drawn,
dimmed, as you last saw them: damage done after you left does not show, a building destroyed
in the fog stays until you look again, and buildings raised in the fog never appear. Enemy
units in the fog are hidden; a unit at the edge of your sight shows as soon as part of it
is in the clear.

Drones (USA skirmish above): buy each Humvee drone. Scout Drones scout ahead and
reveal a wider area; Hellfire Drones circle and fire their own missiles. A Battle
Drone repairs an idle damaged vehicle even above 60% health, pausing to move between
repair spots (sparks and arm animation are absent). Kill the master: its drone falls
and dies. Shoot down a drone: its upgrade can be bought again.

Turrets (USA skirmish above): drive a Humvee past enemy infantry. Its turret fires
while the vehicle keeps its move order, then stops tracking a victim that dies or
leaves range. The Hellfire Drone uses the same independent turret acquisition.

Stock interface (`scenarios/skirmish-play-usa.json`, also China/GLA): the screen shows only
the original control bar, laid out as Zero Hour at 800x600 (stretched to the window) in each faction's
frame: radar at the left, money and power bar at the top, command buttons in the middle,
the logo/portrait/production queue at the right, the general button and rank bar at the
far right. No debug text or playback buttons remain. Select a dozer, a producer (queue an
item: its icon darkens clockwise until built), a structure under construction (cancel and
"Building: N%") and a fighting unit (portrait, upgrade icons); hover buttons for the stock
description popup above the bar's left corner; open the promotions window from the general
button. Unavailable buttons are grayscale. Fonts are the viewer's, there are no cursor
shapes, and options/beacon/chat/minimize only draw.

Radar (`scenarios/skirmish-play-usa.json`): once the Command Center gives radar, the left
panel shows the map's terrain in its tile colors, darker in low ground and blue-gray in
water, with black bars keeping the map's shape. Your units and buildings are blue 2x2
dots, seen enemies red, map objects gray (player colors are not ported); fogged ground is
half dark, unexplored ground black. A yellow outline (brighter top edge) shows the camera's
view and follows panning and zoom; clicking the radar looks there. The game starts
looking north from your base toward the enemy, and the 3D view matches the radar: at the
start angle, panning right moves the view box right and panning up moves it up.

Construction (`scenarios/skirmish-play-usa.json`): place a Power Plant, Barracks and
Supply Center. Stock scaffolding appears around the site while the building rises
inside it; stop/resume construction and let it finish. The scaffold disappears at
completion. Erection/teardown transitions and construction particles are not ported.

Remaining supplies (`scenarios/skirmish-play-usa.json`): hover a visible supply pile or
dock while Chinooks collect from it. The mouse-over tooltip shows its name and "$N remain",
decreasing as boxes are taken; a delivery center shows only its name. Fogged
warehouses show no tooltip.

## Raptor countermeasures

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-usa.json
```

Research Countermeasures at an Airfield, build a Raptor and fly it over enemy Patriots or
other anti-air missiles. About a third of the missiles fired at it veer off after a moment
and burst behind or beside the jet, harmlessly; the rest still hit. After the jet lands and
parks, the next sortie diverts missiles again. The flares themselves are particle-only
(not drawn), and missile pitch is not drawn.

## Jets losing their airfield

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-usa.json
```

Build two Airfields with Raptors, send a Raptor on an attack and let the enemy destroy
its Airfield meanwhile. Raptors parked there are destroyed with it. The
empty Raptor lands at the other Airfield and reloads there; with no Airfield left it
circles over the ruins and is destroyed after about ten seconds.

## Aurora and Stealth Fighter sorties

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-usa.json
```

Build an Aurora and order it to attack a building guarded by enemy Patriots. It dives in
much faster than a Raptor, drops its bomb and the Patriot missiles fired during the run
fall behind it; it flies home noticeably slower and reloads. Buy the Stealth Fighter
promotion, build one and attack: it drops two bombs per sortie and returns to reload.

## Leaflet Drop

```bash
cargo run --release -p rsage-viewer -- scenarios/skirmish-play-usa.json
```

Reach rank 8 (or 5), buy Leaflet Drop and drop it on enemy infantry and vehicles. A B-52
crosses, a canister falls and, where it lands, the enemy units stop moving and firing
for about 20 seconds, then carry on. Your own units nearby are unaffected. No leaflet
particles are drawn.

## Technical wreck impulse

`scenarios/skirmish-play-gla.json`: let enemy USA tanks destroy one of your Technicals.
Its dying body now receives the stock random impulse before wreck cleanup. Check its
motion against stock; pitch/roll remain simulated but drawn yaw-only.

## Force fire on ground

`scenarios/skirmish-play-usa.json`: select a Crusader or Tomahawk and Ctrl+left click
empty ground. Check approach/retreat into range, repeated explosions at the point,
and Stop or a replacement order. Try a garrisoned bunker and a parked Raptor too.
Rifle shots at ground have no direct victim; forced object tracking is not ported.

## Spectre Gunship

`scenarios/skirmish-play-usa.json`: reach rank 5, buy Spectre and call it onto a base.
Check entry, orbit and repeated cannon fire; the ship selects itself, and right click
redirects fire within the original area. Check departure and losing it to anti-air.
Targeting circles, banking, the separate gun model and weapon effects remain absent.

## Patriot assistance

`scenarios/skirmish-play-usa.json`: build two powered Patriots about 180 apart and let
enemy vehicles approach the front one. The rear battery should fire extra clips at
targets beyond its own range. The feedback data-stream lasers are not drawn.

## Basic audio

`scenarios/skirmish-play-usa.json`: select and order units, build a Crusader and fight.
Check the select/move/attack voices, the new-unit voice, gunfire near the camera (fading
with distance, silent under fog) and death explosions. Sounds are not panned and there
is no music or EVA speech.

## War Factory repair

`scenarios/skirmish-play-usa.json`: damage a Crusader, select it and right click your War
Factory. It should drive onto the pad, refill over about five seconds and then head to
the factory's rally point if one is set. Several vehicles queue at the waiting spots. The
repair cursor and voice are absent.

## Barracks healing

`scenarios/skirmish-play-usa.json`: hurt a Ranger, select it and right click your Barracks.
It should walk in, vanish, and walk back out at full health about two seconds later. A
healthy Ranger is not let in. Hurt AI infantry standing idle near their Barracks should
walk in by themselves. The heal cursor and door animation are absent.

## CIA Intelligence

`scenarios/skirmish-play-usa.json`: five minutes after a Strategy Center is built, press
CIA Intelligence. For 30 seconds every enemy unit and building should clear the fog
around itself for you, then the view fogs again. Units the enemy builds during the
effect stay hidden. The activation sound is absent.

## Weapon buttons

`scenarios/skirmish-play-usa.json`: research Flash-Bang Grenades, select Rangers and press
the grenade button, then the machine gun button; the active one shows checked and the
Rangers fire what is chosen. Research Rocket Pods, select a Comanche, press Fire Rocket
Pods and click the ground near enemies: it should fire a rocket volley there, then return
to its gun. Colonel Burton's knife button attacks the clicked unit. Mode voices are absent.

## Rider exit buttons

`scenarios/skirmish-play-usa.json`: load two Rangers into a Humvee and select it. The
first exit buttons should name the riders (the rest stay disabled); pressing one lets just
that Ranger out. Rider portraits are not drawn on the buttons.

## Bombardment gun

`scenarios/skirmish-play-usa.json`: build a Strategy Center and leave it without a plan;
enemies in range are not shelled. Choose Bombardment: after the unpacking animation the
roof gun turns toward enemies within 400 and shells them every 7 seconds. Choose another
plan while enemies stay in range: the gun keeps firing; once they leave it turns back to
face the rear and the center packs. Announcements are absent.

## Toxin cleanup

`scenarios/skirmish-play-usa.json`: build an Ambulance, select Cleanup Area and click
terrain; it should drive there. Interrupt it with a move order, then use the ability
again. In `scenarios/skirmish-play-gla.json`, spray toxin near an enemy Ambulance:
fields within its weapon range should disappear. Cleanup spray and ability audio
are absent; visual review is pending.
