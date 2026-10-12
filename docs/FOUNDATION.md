# Compatibility foundation evidence

Canonical details for the implemented read-only asset/primitive toolkit. Current
capability coverage is in [PARITY](PARITY.md); original entry points are in
[SOURCE_INDEX](SOURCE_INDEX.md), and settled numeric constraints in decisions D3/D4.

- BIG/VFS tests cover endian/layout bounds, source precedence/overrides, case/slash
  lookup, allowlists, truncation and content change detection. INI support covers
  lexical lines/tokens and selected scalars, not engine-wide definition schemas.
- `tools/reference/generate.py --check` reproduces original C++ primitive vectors.
  `rsage compat verify` performs 1,780 comparisons covering selected RNG, seed,
  checksum, scalar/line and float/integer routines, including BaseType's
  `fast_float_trunc`/`REAL_TO_INT_CEIL`/`REAL_TO_INT_FLOOR` (D27). CRC is rotating-add with
  per-call XferCRC padding; it is not CRC32 or a complete original world snapshot.
- Source-derived finite numeric vectors use Linux x86_64 GCC/x87 24-bit settings.
  Full x87 exponent/Windows CRT behavior and stock-executable agreement remain open.
- CI initializes the pinned original-source submodule for regeneration. It does
  not need proprietary content, Wine or a display.

The supplied local profile `artifacts/stock.json` records 38 archives, 26,268 archive
entries and 353 loose files. Its audit reported 959 overridden paths and no
structural findings. The effective inventory contains 25,484 files; lexical
integration processed 136 INIs / 549,544 lines. These numbers describe supplied
content, not original executable/version authentication. The profile fingerprint
is `a9f93d30919a444931309f8ef291c34f80bb04a1403b1156d1e4cd47133ecbd9`.

`tools/check_installation.py` tests the installed content, including base fallback
and CLI case/slash equivalence. The verification runner includes it when a local
profile is selected for full/asset acceptance. Keep installations/reference sources
read-only and generated reports under `artifacts/`. See [WORKFLOW](WORKFLOW.md) for
commands; no stock-executable oracle has yet been run.
