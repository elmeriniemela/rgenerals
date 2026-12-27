# Transports, garrisons and containers

Units enter a container through MSG_ENTER and `AIEnterState`, board on a real contact
(`OpenContain::onCollide`), ride out of the world (TransportContain regenerates them,
fire points of the current condition state's model carry riders who may fire out,
the Battle Bus hulk's SECOND_LIFE bunker included) and leave through the exit paths on
evacuation. On capture a TransportContain orders its riders out; on death riders not
free to exit die. Evidence: source-derived ports with stock-data `transport::`,
`combat::` and `aircraft::` tests (local).

## Lifecycle

Capacity counts TransportSlotCount against Slots; a full transport idles later
arrivals. Riders skip physics and locomotors while out of the world.

## Portable turrets

`OverlordContain` and `HelixContain` create their portable structures (the Avenger
laser, Gattling Cannon, Propaganda Tower, Battle Bunker); they follow the carrier,
fight by themselves, change owner and die with it, and gain the carrier's stealth.

## Chinook transport flight

`ChinookAIUpdate` lands for loading and unloading and takes off again. A combat drop
(COMBATDROP) rappels CAN_RAPPEL passengers onto terrain or into a container, permitting
enemy occupants; its ropes hang from the pristine RopeStart and RopeEnd bones, as
`getPristineBonePositions` gives them.

## Assault transports

InitialPayload riders load on the first update (`TransportContain::update`); Overlord,
Helix and Avenger payloads and garrison InitialRosters are created with their carrier
(`onObjectCreated`), taking the next object IDs. `AssaultTransportAIUpdate` (Troop
Crawler) sends healthy riders out to attack its target and calls the wounded back;
GoAggressiveOnExit riders turn aggressive.

## Railed transports

The GLA ferry shuttles between the map's Start/End waypoint pairs, pulling dockers in
and pushing riders out over the dock durations.

## Rider change

`RiderChangeContain` (Combat Bike) takes only its listed riders, switching weapon set,
command set, locomotor set and veterancy with the rider; a riderless bike scuttles.
Its `AnimationSteeringUpdate` leans into turns.

## Garrisons: occupying civilian buildings

`GarrisonContain` takes over a neutral building, fires from garrison points with the
GARRISONED bonus and reverts to neutral when emptied. An enclosing garrison shows a
GarrisonGun barrel at each occupied point, facing its rider's target, with a muzzle
flash for four frames after each non-poison shot. `MobileGarrison` carries its
riders along; `InitialRoster` fills a garrison on creation.

## Healing: Ambulance, AutoHealBehavior and heal pads

`AutoHealBehavior` heals the owner or nearby friends in pulses (the Ambulance, barracks
heal pads, Emergency Repair).

## Hazard cleanup

`CleanupHazardUpdate` (Ambulance, Biohazard Tech) removes poison fields by attacking
them with its cleanup weapon.

## Tunnel networks

`TunnelContain` shares one `TunnelTracker` per player up to MaxTunnelCapacity; riders
leave by any tunnel, heal over TimeForFullHeal, move on when a tunnel dies and die with
the last one.

## Not ported

- A heal pad's rally point is unreachable in stock data (the production exit wins).
