# Next: the 7c presentation-gap inventory

Milestone 9 is done, so 7c's ranked presentation gaps come next in the D22 order
([DECISIONS](DECISIONS.md), [PLAN](PLAN.md#milestones)). 7c is done when its installed
inventory is empty, and that inventory does not exist yet.

## Outcome

- An installed viewer test lists what stock content reaches without a port: Draw and
  ClientUpdate modules, FXList nuggets, particle system features, W3D chunk kinds and
  WND gadget types. Each entry is ranked by how many templates, FX lists and maps
  reach it, most reached first, as `skirmish::faction_tech_tree_backlogs` does for
  7a.
- The ported sets the inventory checks against are the viewer's own dispatch tables,
  not a separate list kept by hand.
- [VIEWER](VIEWER.md) and [MODELS](MODELS.md) name the inventory, and STATUS points
  7c at its first entries.

## First reads

- [VIEWER](VIEWER.md#particles), [MODELS](MODELS.md) and
  [WORKFLOW](WORKFLOW.md#verification).
- `skirmish::faction_tech_tree_backlogs` and `map_backlogs` for the backlog test shape.
- In the original source: the module factory's client module registrations
  (`ModuleFactory::init`), FXList's nugget parsers and the WND gadget types.

## Acceptance

The inventory test runs headlessly over the local installation and prints the ranked
list; its exact name, formatting and Clippy pass.
