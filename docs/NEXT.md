# Next: the reachable presentation boundaries

Milestone 10 is active ([PLAN](PLAN.md#milestones), D22). Both installed depth
inventories, `content::module_field_backlogs` and `content::definition_field_backlogs`,
are empty. Hard-AI matches of every general and every campaign and Challenge mission
reach no unported boundary in headless runs. The feature docs' remaining "Not
ported" entries are named boundaries that stock play never reaches, or presentation
detail.

## Outcome

- The presentation entries a player can see, ported in this order: PROJECTILE's
  launch pose from the drawable's current state (MOVING, FIRING_*), TRANSPORT's
  model-condition fire points, GAME's radius cursor over the radar window and the
  options menu's LAN IP choice, then TERRAIN and MODELS drawing details.
- Each entry left unported keeps the stock reason it changes nothing for the player.

## First reads

- The owning feature doc's "Not ported" section and the original classes it names
  (`W3DModelDraw::getProjectileLaunchOffset`, `TransportContain`'s fire points,
  `InGameUI::handleRadiusCursor`, `OptionsMenuInit`).

## Acceptance

Exact-name tests for each ported entry; both inventory tests stay empty.
