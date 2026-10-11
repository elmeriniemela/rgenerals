# Compatibility checklist

Evidence labels: **synthetic** = constructed fixtures; **source-derived** = isolated
published routines; **local integration** = supplied game data; **stock-executable**
= comparison against the original game runtime. These labels are not interchangeable.

| Capability | Status | Evidence / limitation |
|---|---|---|
| Linux CLI and JSON reports | Implemented | CLI regression tests and local runs |
| BIGF indexing and streaming | Implemented | Synthetic bounds/endian tests; clean archive inventory |
| VFS precedence and provenance | Implemented | Synthetic source-order tests; local GameData lookup |
| Explicit profiles and change detection | Implemented | SHA-256 tests; supplied installation capture |
| INI line/token/scalar layer | Implemented subset | Source-derived normal decimal/line vectors; exotic CRT numeric forms rejected |
| RNG, seed states, independent streams | Implemented | Source-derived integer/finite-real vectors and stream isolation |
| Rotating-add CRC and XferCRC | Implemented primitives | Source-derived byte/call-boundary vectors; world serialization absent |
| Selected float/integer conversions | Implemented subset | Source-derived x87/x86 vectors; full math and Windows CRT remain open |
| Profiling build and optional timings | Implemented | Optimized build; CLI output invariant tests |
| Original executable version/runtime oracle | Unverified | Clean files supplied; no stock-executable comparison yet |
| Typed game definitions, simulation, scenario runner | Unavailable | Milestone 2 |
| Map explorer and rendering | Unavailable | Milestone 3 onward |
| Movement, economy, construction, stock AI | Unavailable | Later gameplay milestones |
| Campaigns and Generals Challenge | Unavailable | Later content milestones |
| Original saves/replays and LAN/direct IP | Unavailable | Later interoperability milestone |

No complete-game parity or playability is claimed by milestone 1.
