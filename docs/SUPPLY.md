# USA supply gathering

A selected Chinook ordered onto a supply dock (`MSG_DOCK`) gathers eight boxes,
carries them to a supply center and repeats on its own, depositing money into the
shared player economy. Piles with `DeleteWhenEmpty` disappear after their last box
and the truck then regroups at the center. CLI and viewer share the authoritative
world. This is the bounded milestone 5 economy increment; flight is in
[LOCOMOTOR](LOCOMOTOR.md#airborne-hover-chinook).

## What runs

`SupplyCenterDockUpdate`/`SupplyWarehouseDockUpdate` (original `DockUpdate`) keep
approach slots, the active docker and arrival flags; `update` grants entry to the
first arrival. The host extracts module data and the drawable's pristine bones
(`DockStart`, `DockAction`, `DockEnd`, `DockWaiting01..`) from the W3D hierarchy;
the center has nine waiting spots, piles and docks are boneless and dynamic (a flyer
is recentered on the dock, the approach spot is biased toward the caller). Approach
spots use `findPositionAround` (one start-angle draw per call, ignoring the dock for
flyers, requiring a path from the docker).

`AI_DOCK` runs the original `AIDockMachine`: approach, wait for clearance (30 s
limit), advance in the queue, move to entry/dock, process (a 36-frame warehouse or
87-frame center action, from the Chinook's delays), exit. Dock cancellation on
halt, `AllowsPassthrough` obstacle handling and the open-dock checks are literal.
`SupplyTruckStateMachine` (busy/idle/wanting/regrouping/docking) chooses the next
dock through `ResourceGatheringManager`: a player-chosen dock wins, warehouses
must be within `SupplyWarehouseScanDistance` and have boxes, centers must belong to
the same player and the truck must carry boxes. A player's stop turns autopilot off.
Each center action pays `ValuePerSupplyBox` ($75 in stock GameData) per box.

Docks and trucks run in every terrain scenario ([OBJECTS](OBJECTS.md#one-world)); the
construction player table holds the money. Expectations `boxes` (carried) and `stored`
(warehouse) join the existing fields. Run
`cargo run --release -p rsage-viewer -- scenarios/base-expansion.json --paused`: the
Chinook is drawn as a static model; the supply center's untextured W3D materials are
unsupported, so it is simulated and noted but not drawn. The HUD shows money and
the carried boxes.

## Evidence and boundaries

Synthetic unit tests cover slot queues, advancing, release, dynamic growth and bone
transforms. Stock-data tests check the dock bones and boneless piles, that every
deposit equals $75 per carried box, that 50 boxes pay $3750 exactly, two Chinooks
sharing a pile, and a stop freeing the dock; fresh worlds run in lockstep and the
headless viewer matches the CLI every tick. No stock executable was run.

Producing Chinooks, including the center's free one-shot spawn, is in
[PRODUCTION](PRODUCTION.md); AI gatherer assignment and replacements are in
[SCRIPTS](SCRIPTS.md#economy-production-lifecycle). Not ported: takeoff/landing, the
supply-lines upgrade boost, stealth grants, the depleted-supplies voice, drawable
stock displays, dock crippling and sabotage, captured or destroyed centers (their
manager cleanup in the original is undefined), `findClosestByKindOf` order ties and temporary move states. Aircraft
goal cells do not exist, so several flyers can share a spot. `ImmortalBody` loads
as the ported body; its damage floor is unported. Sources: [SOURCE_INDEX](SOURCE_INDEX.md).
