# Next: the feature docs' remaining boundaries

Milestone 10 is active ([PLAN](PLAN.md#milestones), D22). Both installed depth
inventories, `content::module_field_backlogs` and `content::definition_field_backlogs`,
are empty: every stock field is read, exempt with its source, or a stock constant
(`HARD_CODED`). What remains are the "Not ported" sections of the feature docs.

## Outcome

- Each "Not ported" entry that a human player can notice ported, gameplay first
  (OBJECTS, ATTACK, PROJECTILE, TRANSPORT, AIRCRAFT, then GAME and TERRAIN).
- Each entry the original's stock play never reaches is either removed, with the
  source that shows it in the commit, or kept as a named boundary.

## First reads

- The owning feature doc's "Not ported" section and the original classes it names.

## Acceptance

Exact-name tests for each ported entry; both inventory tests stay empty.
