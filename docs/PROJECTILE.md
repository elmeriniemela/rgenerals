# Projectile weapons: Crusader gun

The stock USA Crusader's `CrusaderTankGun` fires a `GenericTankShell` through the
ported turret, attack and production paths. Evidence is source-derived (extracted C++
routines) plus stock-data scenarios; no stock executable has been used as an oracle.

## Demo

```bash
cargo run --release -p rsage-viewer -- scenarios/crusader-shell-attack.json --paused
```

A produced Crusader attacks a group of four Rangers. Shells are simulated but not
drawn; read the HUD expectations (health, shots, shell altitude/removal).

## Original path and implemented subset

| Step | Source | Rust |
|---|---|---|
| Fire | `Weapon::privateFireWeapon`, `WeaponTemplate::fireWeaponTemplate` (projectile branch) | `objects/projectile.rs::launch_projectile`, shared shot bookkeeping in `World::fire` |
| Scatter | `m_scatterRadius`, `ScatterRadiusVsInfantry` (two logic draws: radius, angle) | same order; structure victims aim at their center |
| Create | `ThingFactory::newObject`, `setProducer`, partition registration at the origin | `new_object` + `register_spawned`, then moved to the launch bone |
| Launch position | `Weapon::calcProjectileLaunchPosition`, `W3DModelDraw::getProjectileLaunchOffset`, `validateWeaponBarrelInfo` | `projectile::launch_transform`, pristine `TurretMS01` bone and turret position from the W3D hierarchy |
| Flight | `DumbProjectileBehavior::{projectileFireAtObjectOrPosition,calcFlightPath,update}`, `BezierSegment`, `BezFwdIterator` | `projectile::Flight`, `bezier::Segment` |
| Terrain clearance | `PartitionManager::estimateTerrainExtremesAlongLine`, `calcHeights` | `Partition::cache_terrain`, `terrain_extremes_along_line` |
| Ground contact | `PhysicsBehavior::update` → `onCollide(NULL)` → `projectileHandleCollision` → `detonate` | `World::update_physics` landing → `detonate_projectile` |
| Damage | `WeaponStore::handleProjectileDetonation`, `dealDamageInternal` radius loop, `distCalcProc_BoundaryAndBoundary_3D`, `getClosestObjects` iterator order | `radius_damage`, `Partition::in_range` (last encountered first) |
| Pitch limit | `Weapon::isWithinTargetPitch`, `GeometryInfo::calcPitches` | `projectile::within_target_pitch`, used by weapon choice |
| Turret/gun | one-gun `Turret` block, `AIUpdateInterface` turret loop | the Humvee turret AI, reused for any `single_gun_turret` template |

The shell is a real object: it takes the next object ID, its `DumbProjectileBehavior`
and `PhysicsBehavior` run in the sleepy-update heap, gravity acts on it each frame and
the launcher's velocity is added at launch. A shell without a flight path (never
launched) kills itself on its first update like the original `detonate()` without a
weapon. Radius damage skips the shell and its launcher, applies `RadiusDamageAffects`
by player relationship and damages only living objects with a body.

## Evidence

`tools/reference/projectile.py` extracts `BezierSegment`/`BezFwdIterator`, the
`Matrix3D` launch arithmetic, `GeometryInfo` bounds and pitches, the 3D distance
callback, the terrain-extreme cell walk and the whole `DumbProjectileBehavior`
`calcFlightPath`/`update` methods; `crates/rsage-sim/tests/projectile.rs` compares 24
curves, 24 launch transforms, 48 flights over cached synthetic terrain, 6 bounds,
48 distances, 48 pitch cases and 24 terrain walks bit for bit. D3DX8 `Vec4Transform`
and `Vec4Dot` are bound by their documented expressions because the DLL is not
available. Stock-data tests run `scenarios/crusader-shell-attack.json`
(expectations, hit counts, shell lifecycle, replay determinism).

## Not ported

Object collisions (a shell striking its intended victim, structures or walls on its
path) need the partition contact list and narrow-phase `collidesWith`: such flights
record a boundary note and detonate at ground contact or the end of the path. Also
open: veterancy, weapon bonuses, `Locomotor` pitch/roll, tumbling and garrison-kill
shells, `DetonateCallsKill`, countermeasures, projectile streams, lasers, the damaged
`AVLeopard_D` model's bones, Humvee/other tanks' conditional weapon sets, draw-side
recoil and the turret pitch bone. Shell and turret presentation is not drawn.
