# Next task: Object factory over the stock catalog

## Why this task

Stock definitions now load completely ([DEFINITIONS](DEFINITIONS.md)). The
simulation still builds hand-picked Ranger objects: one body, one attack update,
JSON checksums and linear ID scans (see the review in
[ADVERSARIAL_REVIEW](ADVERSARIAL_REVIEW.md)). This is PLAN "Gameplay-first
sequence" step 2 (D22). It must create any stock object the way the original
factory does, so later steps can add movement and commands to real objects.

## Outcome

`ThingFactory::newObject` creates objects from the catalog's `ThingTemplate`s.
The `Object` constructor instantiates every module in the original order and
registers update modules with the existing sleepy-update heap. Ported modules
(the ActiveBody/attack subset) run. Every other module type becomes an explicit
inert stub that keeps its name, tag, interface mask and parsed fields, and is
reported. Stubs are never silently skipped, and none of them is an error.

## Required behavior

1. Port the module creation order from `Object::Object` and the Drawable split.
   Behaviors are created in template order, the body is chosen as the original
   does, and draw/client modules stay host-side. Register update modules through
   `GameLogic::registerObject` order and interface masks.
2. Object IDs follow `GameLogic::allocateObjectID`, and lookup is O(1).
   Scenario-assigned IDs stay possible only through explicit setup.
3. Replace the object-world JSON checksum with word/bit CRC hashing of the same
   state. This is an explicit schema migration (`rsage-object-world-state-v2`):
   record the old and new values. The frozen schema-1 probes keep their CRCs.
4. Remove the one-body/one-update/range gate from `World::new`. Objects without
   weapons or ranges are valid. Attacks still require the ported subset.
5. Module data defaults for the ported modules come from their original
   constructors plus parsed fields, not from the probe projection.

## Exclusions

No movement, pathfinding, AI commands, death/OCL callbacks, upgrades,
production, rendering changes or `map.ini` overrides. Stubs do nothing at runtime.

## First reads

- `GameEngine/Source/GameLogic/Object/Object.cpp` `Object::Object`;
  `GameEngine/Source/Common/Thing/ThingFactory.cpp` `newObject`;
  `GameEngine/Source/GameLogic/System/GameLogic.cpp` `registerObject`,
  `allocateObjectID`, `friend_createObject`.
- `GameEngine/Include/Common/Module.h`, `GameLogic/Module/BehaviorModule.h`,
  `UpdateModule.h`; `ModuleFactory::newModule`.
- `crates/rsage-sim/src/objects.rs`, `crates/rsage-scenario/src/templates.rs`,
  `crates/rsage-assets/src/data/objects.rs`; [OBJECTS](OBJECTS.md).

## Acceptance

- Headless: the factory creates every one of the 2,115 stock thing templates.
  Report per module type whether it is ported or a stub, with counts.
- A schema-2 scenario with three factions (for example a Ranger, a Crusader and
  a Rebel) runs with full stock module lists. CLI and viewer checksums agree at
  every tick.
- The seven legacy probe checksums are unchanged. Object-world checksum
  migration is documented in OBJECTS.
- `python3 tools/verify.py --full --profile artifacts/stock.json` passes.
- Update NEXT and PARITY; OBJECTS only for the new boundary.

## Visual review

This task changes no visuals. Primary blend overlays still await user review.
Agents must not launch demos:

```bash
python3 tools/demo.py terrain
python3 tools/demo.py combat --scenario scenarios/ranger-object-world.json --paused
```

Unflipped terrain cells still use the earlier diagonal, so some blend edges are
knowingly off. That work is parked under D22.

## Follow-up

Next comes the `GameLogic::update` loop and the command path, then movement and
pathfinding. PLAN "Gameplay-first sequence" owns the order.
