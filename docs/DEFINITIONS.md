# Stock game definitions

`rgenerals_assets::data` loads every stock Zero Hour INI file through a port of the
original INI machinery, driven by tables generated from the original source.

## Implemented boundary

- **Generated tables.** `crates/rgenerals-assets/src/data/tables.rs` was generated from
  the pinned original source's retail preprocessor view of
  `GameEngine` and `GameEngineDevice`. It contains 280 `FieldParse` tables, the
  `theTypeTable` block dispatch, 218 `ModuleFactory`/`W3DModuleFactory` modules
  (type, interface mask, AI-data flag and `buildFieldParse` chain), 111 name lists,
  and the 40 field parsers that read further lines, with their sub-tables. The
  generator is not kept (D23): the source is pinned, so the table only changes by a
  hand edit that follows the source.
- **Reader and fields.** `INI::readLine`, `strtok` cursors and
  `initFromINIMulti` are ported literally: case-sensitive block and field names,
  a case-insensitive `END`, catch-all entries, table order, and errors for unknown
  blocks or fields and a missing `END`. The scalar, duration, velocity, angle,
  percent, coordinate, color, index-list and bit-flag parsers are typed and
  validated against the original name lists. Other line parsers keep their
  tokens (`Value::Tokens`). The audit counts them per parser.
- **Load order.** `catalog::LOAD_ORDER` follows `GameEngine::init` for logic
  stores and each subsystem's `init()` for client stores, with English
  localized files. Debug-only files are excluded. Loads use `INI_LOAD_OVERWRITE`
  semantics.
- **Thing templates.** `objects::Things` applies `ThingFactory`/`ThingTemplate`
  rules:
  - `DefaultThingTemplate` copies and copied-from-default flags;
  - `clearCopiedFromDefaultEntries`, including the inheritable and
    overrideable-by-like-kind rules;
  - AI-module replacement and the Body/non-Body checks;
  - Add/Remove/ReplaceModule and `ObjectReskin` with its reduced table;
  - armor and weapon set replacement, `KindOf` +/- masks;
  - `Locomotor` requires an AI module.
  Zero Hour has no `ChildObject` block, so it is an unknown block.
- **Retail quirks kept.** `MapData`, `ControlBarResizer`, `LODPreset` and
  similar parsers consume only their own line. `AliasConditionState` is
  line-local. Duplicate module tags and duplicate object names are accepted,
  because their checks are debug-only.

The Ranger probe projection (`rgenerals-scenario` `definitions.rs`/`templates.rs`)
reads this catalog. All eight stock scenario reports, checksums included, are
byte-identical to those from the previous hand-written reader.

## Not yet covered

- Typed values for module-specific line parsers. Their tokens are kept.
- Module data defaults and constructor values.
- Name resolution between stores, such as weapon, armor and FX references. These
  stay as strings, and the original sometimes stores NULL silently.
- `INI_LOAD_CREATE_OVERRIDES` as such: a map's `map.ini` loads after the retail
  files like a redefinition (`Catalog::load_map_overrides`), which an Object block
  extends just as an override would. A redefined Weapon is the stock weapon with the
  map's fields parsed over it (`weapon_fields`, as `WeaponStore::newOverride`); other
  blocks' override copies are not separate. `INI_LOAD_MULTIFILE`, string tables (`.csf`) and the INI data CRC.
- The `FilenameList` sort uses lowercase VFS paths rather than the original
  case-sensitive ones. The Locomotor quirk of writing into shared default AI
  module data is not reproduced.

## Evidence

- **Source-derived local integration.** All 132 stock INI files load: 12,342
  blocks, 375,510 fields and 2,115 thing templates. Spot values for five units
  across USA, China and GLA (body health, primary weapon, damage, range, frame
  delay, armor and locomotor speed) match the original conversions of the
  installed text.
- **Synthetic tests.** `crates/rgenerals-assets/tests/assets/definitions.rs` covers the
  parse errors, default copies, module override and replace rules, reskins and
  nested blocks.
- **No stock-executable comparison.**

```bash
target/release/rgenerals-cli assets definitions
target/release/rgenerals-cli --json assets definitions --object AmericaTankCrusader
```

## Compatibility foundation evidence

Canonical details for the implemented read-only asset/primitive toolkit. Current
capability coverage is in [STATUS](STATUS.md); original entry points are in
[SOURCE_INDEX](SOURCE_INDEX.md), and settled numeric constraints in decisions D3/D4.

- BIG/VFS tests cover endian/layout bounds, source precedence/overrides, case/slash
  lookup, new files mounting without recapture, skipped symlinks and truncation. INI
  support covers
  lexical lines/tokens and selected scalars, not engine-wide definition schemas.
- `rgenerals-compat`'s reference test pins selected RNG, seed, checksum, scalar/line and
  float/integer values (`tests/primitives.json`, first recorded from the original
  routines) and the portable trig bits (D37), including BaseType's
  `fast_float_trunc`/`REAL_TO_INT_CEIL`/`REAL_TO_INT_FLOOR` (D27). CRC is rotating-add with
  per-call XferCRC padding; it is not CRC32 or a complete original world snapshot.
- The pinned values were recorded under Linux x86_64 GCC/x87 24-bit settings; full
  x87 exponent/Windows CRT behavior and stock-executable agreement are not goals (D32).
- CI needs no original source, proprietary content, Wine or a display.

The game data is read from the nearest `assets/ZeroHour` and `assets/Generals`
(`install::local`); mounting walks them each time. Every file under the Zero Hour folder (except an embedded
`ZH_Generals` copy) mounts: loose files first, then its BIGs, then the Generals
folder's BIGs. The supplied installations hold 38 archives, 26,268 archive entries
and 353 loose files; the effective inventory contains 25,484 files.

The `installation` test in `rgenerals-assets` checks installed content (with the
local game data), including base fallback and case/slash equivalence. Keep installations/reference sources
read-only and generated reports under `artifacts/`. See [WORKFLOW](WORKFLOW.md) for
commands; no stock-executable oracle has yet been run.
