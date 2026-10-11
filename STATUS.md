# Implementation status

## Current deliverable

Milestone 1 compatibility toolkit: Rust workspace, BIGF/VFS/profile access, INI
line/token/scalar processing, deterministic RNG/checksum primitives, selected numeric
operations, JSON CLI, profiling build/timings, reference generator, tests, and Linux
CI configuration. Release build: `target/release/rsage`; package command:
`bash tools/package-linux.sh`.

The clean installation has been captured in the ignored local
`artifacts/stock.json`: 38 archives, 26,268 entries, 353 loose files. A fresh audit
finds 959 overridden virtual paths and no structural findings. These counts are
inventory evidence, not retail executable/version verification.

## Checks and evidence

- Source-derived primitive verifier: 1,618 comparisons pass, including RNG custom
  states/ranges, selected real results, CRC/XferCRC call boundaries, and x86 numeric
  conversions. Original INI routines supply additional line/token/scalar tests.
- Synthetic tests cover malformed archives, precedence, duplicate entries, profile
  fingerprints, changed hashes, unlisted files, path traversal, and stream isolation.
- Debug/release tests and Clippy pass; the optimized profiling build succeeds.
- Local integration passes: 25,484 effective files and 136 INIs / 549,544 processed
  lines, plus original case/slash lookup and Generals fallback. Rerun explicitly
  using `tools/check_installation.py` after intentionally recapturing content.
- Rust `stable` reports exactly 1.99.0 in the implementation environment; checks
  can use `RUSTUP_TOOLCHAIN=stable` while the project retains its exact version pin.
- Git metadata became inaccessible inside the tool sandbox during implementation;
  no commits or staging operations have been performed.

## Known limits

No stock executable has been run as an oracle. Linux x87/source-derived results
do not establish Windows CRT, all math, retail replay, or full-game compatibility.
Hex/non-finite INI float forms are explicitly unsupported; full typed INI schemas,
map decompression, simulation, bots, rendering, saves/replays, and networking are
not implemented. Profile mounts assume input files stay unchanged during a session.

## Next bounded task

Milestone 2: inspect original ThingTemplate, Weapon, Armor, ActiveBody, and attack
update modules; select a supported stock direct-fire unit pair and list every
required behavior/module. Add only the typed INI definitions and authoritative
world/command/tick machinery needed for the two-unit headless scenario. Verify
firing cadence, damage/armor, health, and death against source-derived reference
expectations, emit reproducible state/command traces, and establish its benchmark.
Do not silently substitute invented combat or movement rules for missing modules.
