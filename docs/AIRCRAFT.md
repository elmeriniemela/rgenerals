# Aircraft and special powers

Helicopters (HOVER) and runway jets (`JetAIUpdate`, WINGS) are produced, take off,
fly, attack with per-slot weapons, land, reload and die; OCL special powers deliver
payloads. Evidence: source-derived ports with stock-data `aircraft::`, `abilities::` and
`base::` tests (local).

## Lifecycle

A helicopter lifts off its helipad, flies where ordered and lands only when sent to
an airfield.

## Air attacks

Missiles launch through the launcher's whole transform; an aircraft inside minimum
range retreats to the far side of its victim (`computeApproachTarget`).

## Runway jets: parking

`ParkingPlaceBehavior` assigns spaces, runways and the healing list; jets queue for
their runway.

## Runway jets: takeoff and flight

Taxi, pause, takeoff on the runway and climb to cruise height.

## Runway jets: sortie and return

Attack sorties return to base when every RETURN_TO_BASE weapon is empty, land, reload
on the parking space and rehome as needed.

## Landing at an airfield

MSG_GET_REPAIRED (or a plain right click) sends airborne aircraft to land at an
airfield and heal or reload there.

## Losing the airfield

Parked jets die with their airfield; airborne ones rehome or circle until destroyed.

## Aircraft carriers

`FlightDeckBehavior` replaces the carrier's AI and parking: deck spaces, payload,
catapult launches, landings, and carrier commands that send its aircraft.

## Shot down

`HelicopterSlowDeathBehavior` spirals, ejects a pilot when the blades fly off and
crashes; jets fall with their death weapons.

## Countermeasures

`CountermeasuresBehavior` launches flares that divert incoming missiles.

## Attack and return locomotor sets

`JetAIUpdate::chooseLocomotorSet` picks taxiing, attack and return sets.

## Bunker Buster missiles

`BunkerBusterBehavior` kills a bunker's occupants on missile death once its upgrade
is owned.

## Payload delivery

`DeliverPayloadAIUpdate`, the DeliverPayload nugget, `ParachuteContain`,
`HeightDieUpdate` and weapons fired by name carry paradrops, bombs and cargo planes;
FireWeaponWhenDamagedBehavior and similar continuous weapons fire from their
modules. Each delivery transport is script-targetable, and DelayDeliveryMax holds it
disabled for a random time first (Artillery Barrage cannons fire one after another). Visible payloads
(VisibleSubObjectBaseName) show on the transport and hide as each drops from its
VisibleDropBoneBaseName bone.

## Spectre Gunship

The Spectre power deploys its gunship into an orbit around the target, fires its
cannons and departs after OrbitTime.

## Leaflet Drop

The B-52's `LeafletContainer` disables enemy infantry and vehicles in range for its
duration.

## EMP

`EMPUpdate` pulses give vehicles, faction structures and spawners in range
DISABLED_EMP for DisabledDuration and kill non-hardened airborne aircraft.

## Cash Hack

`CashHackSpecialPower` moves up to MoneyAmount from the victim's owner.

## Battleship bombardment

`FireWeaponPower` fires every weapon at once after its ReloadTime.

## Missile launcher doors

`MissileLauncherBuildingUpdate` opens the Nuke Silo's door DoorOpenTime before its
power is ready. The missile launches from the launch bone of the door state's model
pose, so it rises from the opened silo.

## Neutron missile

The Nuke Silo's OCLSpecialPower fires NeutronMissileWeapon from the silo; the missile
never collides in flight.

## Supply Drop Zone and crates

`OCLUpdate` runs its cargo plane on a timer; crates parachute onto the zone and
`CrateCollide` modules (money, veterancy, salvage) act on contact; a mod crate's
HumanOnly refuses computer pickers and its ExecuteFX plays at the picker.

## Particle Cannon

`ParticleUplinkCannonUpdate` charges, then burns its beam for TotalFiringTime in
damage pulses, leaving burning remnants; a player-fired beam can be steered.

## Aircraft draw conditions

JetAIUpdate publishes JETEXHAUST, JETAFTERBURNER and takeoff conditions for the game
client.

## Not ported

- JetAIUpdate's lock-on (LockonTime; no stock jet sets it) and contact weapons on
  aircraft.
- `CaveContain` occupants (no stock template has one).
- An upgrade activating a continuous-weapon behavior after creation does not wake its
  weapons (every stock user StartsActive).
- ShroudCrateCollide (no stock crate uses it).
- Countermeasures' out-of-range iterator with an empty flare list.
