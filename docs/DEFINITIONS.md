# Stock game definitions

`rgenerals_assets::data` loads every stock Zero Hour INI file through a literal port of
`INI::readLine`, `strtok` cursors and `initFromINIMulti`, driven by FieldParse,
block, module-factory and name-list tables generated from the original source
(`data/tables.rs`, D23). `catalog::LOAD_ORDER` follows `GameEngine::init`;
`objects::Things` applies the ThingFactory/ThingTemplate default-copy, module
replace/override, reskin and KindOf rules. A map's `map.ini` loads after the retail
files like a redefinition. Retail quirks are kept: some parsers consume only their own
line, and duplicate module tags and object names are accepted (their checks are
debug-only).

Evidence: all 132 stock INI files load (12,342 blocks, 2,115 thing templates) with
spot values checked (local); parse rules are covered by `tests/assets/definitions.rs`
(synthetic).

## Not ported

- Typed values for module-specific line parsers; their tokens are kept until a
  consumer needs them (D23).
- Name resolution between stores (weapon, armor, FX references stay strings).
- Separate `INI_LOAD_CREATE_OVERRIDES` copies other than Weapon, `INI_LOAD_MULTIFILE`,
  string tables (`.csf`) and the INI data CRC.
- `FilenameList` sorts lowercase VFS paths; the Locomotor quirk of writing into shared
  default AI module data is not reproduced.

## Compatibility foundation evidence

BIG/VFS tests cover layout bounds, source precedence, case/slash lookup and
truncation. The game data is read from the nearest `assets/ZeroHour` and
`assets/Generals` (`install::local`, skipped with `RGENERALS_NO_ASSETS`): loose Zero
Hour files first, then its BIGs, then the Generals BIGs. A `--mod` (CommandLine's
`parseMod`, `ArchiveFileSystem::loadMods`) puts its loose files and then its BIGs
before everything stock, a later mod BIG overriding an earlier one. The original
mounts no loose mod files and lets Zero Hour's loose files beat the mod's BIGs; here a
loose tweak (a GameData.ini with a higher camera) would replace the mod's whole
GameData, shell map included. `Installation::with_overrides` (game client and CLI, not
the tests) mounts `assets/Overrides` as `overrides/`, and `Catalog::load_overrides`
loads its `Data/INI` files after the whole sequence, so each block's fields override
like a map.ini; this has no original counterpart. INI integers wrap as the CRT's `sscanf` does. `rgenerals-compat`'s
reference test pins selected RNG, checksum, scalar and BaseType conversion values
(`tests/primitives.json`, D4, D27) and the portable trig bits (D37). CRC is
rotating-add with per-call XferCRC padding, not CRC32.
