# Objects and modules

`rgenerals_sim::objects::World` runs schema-2 object worlds. Evidence: synthetic sim
tests, source-derived ports and stock-data gameplay tests (local).

## Object factory

`factory.rs` builds every stock template's full behavior array in `Object::Object`
order: helpers first (SMC, status, repulsor, defection, weapon status), then every
template module (D24). A stub records `module: <Name> is not ported` once per world
when the original module would first act.

## One world

Every terrain scenario runs partition, physics, movement, construction, supply,
veterancy, upgrades, production and collisions; scenarios carry no system switches.

## Skirmish start

A scenario's `skirmish` table is the lobby: cash, superweapon limit and per-slot
player, PlayerTemplate, start, color and team, with Random resolved as
`populateRandomSideAndColor`/`populateRandomStartPosition` do. The StartingBuilding and
StartingUnits are placed as `placeNetworkBuildingsForPlayer` does; equal teams are
allies; the superweapon limit applies `MaxSimultaneousLinkKey`.

## Message and frame loop

Recorded GameMessages dispatch before the update heap through player selections and
temporary AIGroups into private AI commands (D25); dead, locked and
ForbidPlayerCommands AIs refuse orders.

## Map objects

`"map_objects": true` spawns the map's ObjectsList as `startNewGame` does: bridges and
walls first, trees and props client-side, other entries on `validateTeam` of their
owner, with the object property subset (initial and max health, veterancy,
indestructible, enabled, powered, sellable, targetable, selectable, aggressiveness,
recruitable, stopping distance, visual and shroud ranges, granted upgrades). Every
object enters the pathfind map; map sides become players 1000+.

## Infantry death lifecycle

ActiveBody's transition to zero runs the applicable SlowDeath modules (DieMux filters,
weighted choice, sink, midpoint and fling for EXPLODED deaths); chosen FX lists go to
the World's per-step effects. AI death deselects and scrubs the unit; destruction
unregisters it everywhere.

## Sleepy-update scheduler

`scheduler` ports the resident update heap: packed `(frame << 2) | phase`
priorities, no insertion-order tie breaker, the original sift rules (D8).

## Death effects and ObjectCreationLists

SlowDeathBehavior's INITIAL, MIDPOINT and FINAL phases pick FX, OCLs and weapons with
the original draws; CreateObject/CreateDebris nuggets make real hulks and debris that
tumble, rest and sink. An IgnorePrimaryObstacle creation (drones, bailing Rangers)
never collides with its source, and FadeIn/FadeOut creations (Rebel Ambush, Terror
Cell) fade their drawable over FadeTime. Kept quirks: `parseDebrisObjectNames` keeps every
other name; `Object::kill` takes all health whatever the armor and reaches the damage
modules' `onDamage` (an immortal FireWeaponWhenDamaged target still fires).

### Pilots

`EjectPilotDie` creates veteran pilots (air or ground list) that inherit veterancy and
stay invulnerable defectors for InvulnerableTime; `VeterancyGainCreate` sets a
starting level; OCL `PutInContainer` parachutes them down.

## Score

`ScoreKeeper` counts units and structures built and destroyed and money earned and
spent; `calculateScore` is 100 per unit or building plus money earned.

## War School advice

`AcademyStats` record production, upgrades, powers, income, captures, garrisons,
tunnels, disguises and snipes for the score screen's advice, with the original's
reversed next-update test and income-gap wrap.

## Toppling

`ToppleUpdate` topples trees for crushers above level 1 (stump, bounce, TOPPLED
death, FX). The dam flood (`DamDie`, `WaveGuideUpdate`) floods and topples along its
waypoint path; no stock Zero Hour map places the dam.

## Avalanches

`TensileFormationUpdate` chunks hold as walls, then slide when damaged, pulling their
linked chunks and toppling shrubs, and settle as rubble.

## Collapsing and toppling structures

`StructureCollapseUpdate` waits, bursts, shudders and sinks the structure to
POST_COLLAPSE rubble.

## Damage states

`calcDamageState` thresholds drive damaged models and, from
MovementPenaltyDamageState, damaged locomotor speeds. Dead structures become rubble
cells without collisions. TechBuildingBehavior hands the wreck to the neutral player; while a playable side
owns one, a mod's PulseFX plays every PulseFXRate.

## Poison

PoisonedBehavior repeats the dose every PoisonDamageInterval as sourceless damage until
PoisonDuration after the last dose; healing cures it.

## Subdual and status damage

Subdual damage to SubdualDamageCap disables (DISABLED_SUBDUED) and heals at its rate.

## Crushing

`SquishCollide` kills a non-allied victim a crusher drives over, by CrushableLevel.

## Burning

`FlammableUpdate` sets objects aflame past FlameDamageLimit (AFLAME, then SMOLDERING);
`FireSpreadUpdate` spreads fire; `FireWeaponCollide` fires at whatever touches.

## Checkpoints

`CheckpointUpdate` opens its gate for allies with no enemies near by shrinking its
minor radius.

## Not ported

- `PutInContainer` with a container other than a parachute and OCL `EffectRange`
  above 0 (no stock OCL sets either).
- Status damage other than FAERIE_FIRE (no stock weapon sets another).
- FireWeaponCollide status filters other than aflame, and FireOnce.
- Rubble geometry height (no stock reader); TransitionDamageFX that creates an OCL (no
  stock object sets one).
- The dam flood's water grid push, spray and shore splashes (client side; only the
  Generals chi03 map has a waveguide).
