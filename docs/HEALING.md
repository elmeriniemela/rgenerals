# Healing: Ambulance and AutoHealBehavior

`AutoHealBehavior` modules heal their owner or nearby friends in pulses; the stock USA
Ambulance (`AmericaVehicleMedic`) carries two that start active (infantry, and vehicles
other than aircraft). Evidence is source-derived plus a stock-data scenario; no stock
executable has been used as an oracle.

## Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/ambulance-healing.json --paused
```

A Missile Defender left at 10 health after a fight is healed back to 100 by a produced
Ambulance parked beside it.

## Implemented

| Behavior | Source | Rust |
|---|---|---|
| Activation | UpgradeMux: `StartsActive` (`giveSelfUpgrade`, a random first wake in 1..HealingDelay) or a trigger upgrade (`upgradeImplementation` wakes it) | `heal.rs`, `update_upgrade_modules`, factory constructor draws |
| Radius pulse | `update`: allies (same player), alive, 2D center range, damaged, KindOf any / ForbiddenKindOf none, SkipSelfForHealing; iterator order; `SingleBurst` | `update_auto_heal` |
| Healing | `pulseHealObject`: `attemptHealingFromSoleBenefactor` for radius modules, `attemptHealing` for self-healing | `heal_from_sole_benefactor`, `heal` |
| Self-heal wake | `onDamage`: radius-0 modules wake after StartHealingDelay or at once past the soonest heal frame | `auto_heal_on_damage` |
| Seeking healers | `AutoFindHealingUpdate::update` returns at once for human players and stays awake | stub dispatch |

## Not ported

`AffectsWholePlayer` (noted when reached), computer players' heal-pad search
(`aiGetHealed`), the Ambulance's TransportContain (entering, passenger regeneration),
its toxin-cleaning weapon and CleanupHazardUpdate, heal icons and particle systems,
`stopHealing`/`undoUpgrade` callers and RemovesUpgrades.
