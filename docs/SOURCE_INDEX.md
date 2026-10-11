# Source index

All original paths below are relative to `assets/CnC_Generals_Zero_Hour/GeneralsMD/Code`.
Read the listed symbols first rather than scanning entire source trees.

| Rust capability | Original file / symbols | Verification |
|---|---|---|
| BIGF | `GameEngineDevice/Source/Win32Device/Common/Win32BIGFileSystem.cpp`: `openArchiveFile`, `loadBigFilesFromDirectory` | Synthetic mixed-endian/bounds tests; clean installation indexing |
| VFS | `GameEngine/Source/Common/System/{FileSystem,ArchiveFileSystem,ArchiveFile}.cpp`: `openFile`, `loadIntoDirectoryTree`, `addFile`; `GameEngine/Include/Common/FileSystem.h`: `FilenameList` | Synthetic precedence, duplicates, fallback, case, and allowlist tests |
| INI | `GameEngine/Source/Common/INI/INI.cpp`: `readLine`, `getNextToken`, `loadDirectory`, `scanInt`, `scanUnsignedInt`, `scanReal`, `scanPercentToReal`, `scanBool` | Extracted C++ line/token/scalar vectors; lexical error tests |
| RNG | `GameEngine/Source/Common/RandomValue.cpp`: `ADC`, `seedRandom`, `randomValue`, `GetGameLogicRandomValue`, `GetGameLogicRandomValueReal` | Extracted C++ sequences, range/state/CRC vectors, stream isolation |
| Checksums | `GameEngine/Include/Common/CRC.h`; `GameEngine/Source/Common/{crc.cpp,System/XferCRC.cpp}`: `computeCRC`, `xferImplementation`, `getCRC` | Extracted C++ vectors for 0–256 bytes and different call boundaries |
| Numbers | `GameEngine/Source/GameLogic/System/GameLogic.cpp`: `setFPMode`; `Libraries/Source/WWVegas/WWMath/wwmath.h`: `Float_To_Long`, `Float_To_Int_Chop`, `Float_To_Int_Floor` | x87 24-bit, nearest-even and bit-conversion vectors |
| Weapon/body probe | `GameEngine/Source/GameLogic/Object/{Weapon,Armor}.cpp`; `GameEngine/Include/GameLogic/Weapon.h`; `GameEngine/Source/Common/Thing/ThingTemplate.cpp`; `GameEngine/Source/GameLogic/Object/Body/ActiveBody.cpp` | Weapon cadence/reload/status and Armor/ActiveBody arithmetic fragments verified; full fire path, update modules, callbacks and death behavior remain |

The reference generator records exact SHA-256 hashes of files it extracts.
The original-source tree is a pinned Git submodule; initialize it using the
command in [README.md](../README.md#development-and-profiling) before regeneration.

Next targeted reads for full-unit combat: `GameLogic/Object/Update/AIUpdate.cpp`
and its `AIUpdate/` state files; `GameLogic/Object/WeaponSet.cpp`;
`GameLogic/Object/Behavior/SlowDeathBehavior.cpp`; `GameLogic/System/GameLogic.cpp`.
All paths use the same `GameEngine/Source/` prefix as the table. Start from the
Ranger module/tag inventory emitted by `sim run --json`, not whole-tree scans.
See [COMBAT.md](COMBAT.md) for the current boundary and reference harness exclusions.
