# Next: damage transition FX in the USA skirmish

Milestone 7a ([STATUS](STATUS.md)): all factions with their stock AI on Tournament
Desert. Before the China work, the USA skirmish should show damage the way the
original does. Every commit rewrites this file for the following task.

## Outcome

Units and buildings that cross into DAMAGED, REALLY_DAMAGED or RUBBLE play their
`TransitionDamageFX` lists and start its particle systems (smoke and fire that stay
attached to the object while it remains damaged), using the per-step `effects` path
the death modules already use, and the viewer draws them.

## First reads

- [VIEWER](VIEWER.md#particles) for the particle hooks and the World's `effects`.
- Original `TransitionDamageFX::onBodyDamageStateChange`, `parseFXLocInfo`,
  `parseParticleSystemLocInfo` and `BodyModule::setCorrectDamageState`.

## Then

China horde bonuses (`HordeUpdate`, `AIUpdateInterface::evaluateMoraleBonus`),
with a stock-data `play` test of a Red Guard horde gaining and losing its bonus.

## Acceptance

- A stock-data test in which a damaged USA structure plays its transition FX and
  keeps its damage particles.
- Verify headlessly with [WORKFLOW](WORKFLOW.md). Give the user the viewer command
  for play-testing; agents never launch it.
