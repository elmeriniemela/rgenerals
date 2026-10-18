# Next task: Missile Defender infantry

Tomahawks and Patriots fire guided missiles ([MISSILE](MISSILE.md),
[BASE_DEFENSE](BASE_DEFENSE.md)), but no USA infantry carries them yet.
[STATUS](STATUS.md) indexes capabilities, [PARITY](PARITY.md) owns coverage and
[UAT](UAT.md) owns pending visual review.

## Outcome

The barracks trains `AmericaInfantryMissileDefender`s that attack enemy vehicles with
their missile weapon (infantry projectile launch bones, scatter vs infantry, the
non-tracking position missile and its temporary AI_MOVE_TO). Deliver a stock-data
scenario where a squad destroys an enemy vehicle, with expectations.

## Active contract

- Port the infantry missile weapon path and whatever infantry modules it needs
  (AutoHeal, StealthUpdate, SpecialAbility laser lock) as literal behaviour or explicit
  boundaries; never silent skips.
- Evidence: stock-data scenario with replay determinism; unchanged earlier scenarios.

## First reads

- Stock `AmericaInfantryMissileDefender`, its weapon and missile objects;
  `AIStateMachine::setTemporaryState`; [MISSILE](MISSILE.md), [ATTACK](ATTACK.md).

## Acceptance

- Replay determinism and a stock-data scenario; CLI/viewer agreement; record the changed
  visual outcome and demo command in UAT and the commit.
