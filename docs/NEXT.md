# Next task: Load all stock game definitions

## Why this task

The last six slices polished terrain and the Ranger's appearance. The gameplay
core is still a Ranger-shaped shell: about 13k lines of Rust against roughly
160k lines of original `GameLogic`. Every later milestone needs the stock
definitions loaded the way the original engine loads them. The current
`templates.rs`/`definitions.rs` projection reads a few Ranger fields by hand,
so each new unit, weapon or module costs a new task. D22 records this change of
priority. Terrain index order and other presentation work are parked.

## Outcome

One shared `rsage-assets` (or new `rsage-data`) catalog that loads every stock
Zero Hour INI file in the original `GameEngine::init` order through a literal
port of the INI block dispatch and `FieldParse` tables. CLI, scenarios and
viewer read units, weapons, armor and locomotors from this catalog. The current
Ranger projection becomes a view of it.

## Required behavior

1. Block dispatch follows `theTypeTable` in `INI.cpp`. Gameplay blocks get typed
   stores: `GameData`, `Weapon`, `Armor`, `Locomotor`, `Object`,
   `ObjectReskin`, `Upgrade`, `Science`, `SpecialPower`, `ObjectCreationList`,
   `CommandButton`, `CommandSet`, `PlayerTemplate`, `AIData`, `Rank`,
   `CrateData`, `DamageFX`, `FXList`, `Terrain`, `Bridge`, `Road`,
   `MultiplayerSettings`. The remaining
   client blocks (audio, UI, video, images, particles, LOD, water, weather,
   scripts) are tokenized and counted as skipped, never silently dropped.
2. Port `INI::initFromINI`/`initFromINIMulti` and the shared field parsers
   (int, real, bool, ascii string, percent, duration ms->frames, velocity,
   angle, bit-string/enum name lists, index lists, `KindOf`, colors, coords).
   Keep original conversions: reuse `numeric::milliseconds_to_frames` and the
   x87 rules from D4.
3. Generate the per-block field tables mechanically from the original sources
   (`tools/` script plus a committed generated Rust table). Check the generated
   file against the source with a hash, the same way the existing vectors are checked.
4. `Object` grammar: `Draw`/`Body`/`Behavior`/`ClientUpdate` module blocks,
   `ChildObject` inheritance, `ObjectReskin`, `AddModule`/`RemoveModule`/
   `ReplaceModule`, `InheritableModule`, `OverrideableByLikeKind`, and the
   `INI_LOAD_CREATE_OVERRIDES`/`OVERWRITE` semantics. Each module type must
   resolve against the `ModuleFactory::init` registry (generate this list too).
   Keep module bodies as tagged, typed-where-ported field maps for now; full
   per-module field tables come in the next task.
5. Unknown block names and unknown fields in typed blocks are errors that give
   the file, line and token.
6. `rsage data audit --profile <p> [--json]` reports counts per block, skipped
   client blocks, module-type histogram and the first error.
7. Switch `templates::Store` to the catalog. Ranger body/weapon/armor/range/draw
   values must stay bit-identical, so all scenario checksums stay unchanged.

## Exclusions

No new simulation behavior, module logic, rendering or object factory. Map
object lists, string tables (`.csf`) and the INI data CRC can come later.

## First reads

- `GeneralsMD/Code/GameEngine/Source/Common/INI/INI.cpp` (`theTypeTable`,
  `load`, `loadDirectory`, `initFromINI*`, `parse*` field helpers).
- `Source/Common/GameEngine.cpp` `init` for load order and Default/override pairs.
- `Source/Common/Thing/ThingTemplate.cpp` field tables and `ThingFactory`
  `newOverride`/reskin paths; `ModuleFactory.cpp` registration list.
- `crates/rsage-assets/src/ini.rs`, `crates/rsage-scenario/src/templates.rs`,
  `definitions.rs`; [OBJECTS](OBJECTS.md); [SOURCE_INDEX](SOURCE_INDEX.md).

## Acceptance

- Installed profile: every stock INI file loads with zero errors. The audit
  report gives nonzero typed counts for each gameplay block and lists the
  skipped client blocks.
- Synthetic tests cover inheritance, reskin, Add/Remove/ReplaceModule, override
  semantics, an unknown field and an unknown module type.
- Spot values for at least five stock units across three factions (body max
  health, weapon damage/range/delay, armor coefficients, locomotor speed) match
  the source parse rules. Label this evidence as source-derived local integration.
- The generated field and module tables come with a reproducible script and a
  source hash check.
- All seven legacy scenario checksums and the object scenario stay unchanged.
- `python3 tools/verify.py --full --profile artifacts/stock.json` passes.
- Update OBJECTS, PARITY, SOURCE_INDEX and this brief.

## Visual review

This task adds nothing visual. The previous checkpoint, primary blend overlays,
is still waiting for user review. Agents must not launch demos:

```bash
python3 tools/demo.py terrain
python3 tools/demo.py combat --scenario scenarios/ranger-object-world.json --paused
```

Unflipped cells still use the earlier diagonal, so some blend edges are
knowingly off. That fix is parked under D22.

## Follow-up

Next comes the object factory and module data, then the frame loop and command
path, then movement and pathfinding. PLAN "Gameplay-first sequence" owns the order.
