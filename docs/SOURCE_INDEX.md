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
| Attack-state core | `GameEngine/Source/Common/StateMachine.cpp`: `initDefaultState`, `updateStateMachine`, `internalSetState`, `friend_checkForTransitions`, `friend_checkForSleepTransitions`; `GameEngine/Source/GameLogic/AI/AIStates.cpp`: `AIAttackAimAtTargetState`, `AIAttackFireWeaponState`, `AttackStateMachine`; `GameEngine/Include/GameLogic/AIStateMachine.h` | Seven entire-method state cases and five selected-branch AI cases; non-reentrant fixture bindings only |
| Sleepy-update scheduler | `GameEngine/Source/GameLogic/System/GameLogic.cpp`: `isLowerPriority`, `rebalanceParentSleepyUpdate`, `rebalanceChildSleepyUpdate`, `rebalanceSleepyUpdate`, `remakeSleepyUpdate`, `pushSleepyUpdate`, `peekSleepyUpdate`, `popSleepyUpdate`, `eraseSleepyUpdate`, `friend_awakenUpdateModule`, `registerObject`, `UPDATE`; `GameEngine/Include/GameLogic/Module/UpdateModule.h`; `GameEngine/Source/GameLogic/Object/Update/{UpdateModule,AIUpdate}.cpp`: `getWakeFrame`, `setWakeFrame`, `wakeUpNow` | Six original-method/fragment cases; index-based original child branch, synthetic modules and dispatch. Scheduled attack fixture returns one-frame sleeps; full AI sleep provider excluded |
| Weapon/body probe | `GameEngine/Source/GameLogic/Object/{Weapon,Armor}.cpp`; `GameEngine/Include/GameLogic/Weapon.h`; `GameEngine/Source/Common/Thing/ThingTemplate.cpp`; `GameEngine/Source/GameLogic/Object/Body/ActiveBody.cpp` | Weapon cadence/reload/status and Armor/ActiveBody arithmetic fragments verified; full fire path, update modules, callbacks and death behavior remain |

The reference generator records exact SHA-256 hashes of files it extracts.
The original-source tree is a pinned Git submodule; initialize it using the
command in [README.md](../README.md#development-and-profiling) before regeneration.

Early presentation now uses `rsage-viewer` and the same `rsage-scenario` loader as
the CLI; see [VIEWER.md](VIEWER.md). Its diagnostic layout has no original renderer
parity claim. The existing simulation rows above remain its authoritative sources.

Implemented terrain inspection: `GameEngine/Source/Common/System/DataChunk.cpp`:
`DataChunkInput::parse`, `openDataChunk`, `readInt`, `readByte`, `readArrayOfBytes`;
`GameEngine/Source/Common/System/Compression.cpp` and
`Libraries/Source/Compression/CompressionManager.cpp`: wrapper identification;
`Libraries/Source/Compression/EAC/refdecode.cpp`: whole `REF_decode`;
`GameEngineDevice/Source/W3DDevice/GameClient/WorldHeightMap.cpp`:
whole `ParseHeightMapData` for versions 2–4; `GameEngine/Include/Common/MapObject.h`:
`MAP_XY_FACTOR`, `MAP_HEIGHT_SCALE`. Forty-three source-derived synthetic cases and
local installed-data original-routine/GPU checks; see [TERRAIN.md](TERRAIN.md).
Other map chunks are inventory only; original diagonal/blend/cliff rules remain.

Next visible dependency: `Libraries/Source/WWVegas/WW3D2/w3d_file.h`,
`meshmdl.cpp`, `meshgeometry.cpp`, `hlod.cpp`, `htree.cpp`;
`Libraries/Source/WWVegas/WWLib/chunkio.cpp`:
mesh vertex/index chunks, HLOD hierarchy, pivots and chunk loading. Trace one
stock Ranger draw/model definition before implementing a bounded W3D reader.

Next bounded dependency: controlled geometry and target legality/range/LOS.
Read `GameEngine/Source/GameLogic/AI/AIStates.cpp`: attack aim/fire/approach
conditions and `AIAttackState::onEnter/update`; then
`GameEngine/Source/GameLogic/Object/{Weapon,WeaponSet}.cpp` range/target checks and
partition queries used by those branches. Trace only the Ranger/non-turret path
first, recording unsupported branches.

Remaining scheduler integration: `GameEngine/Source/GameLogic/Object/Update/AIUpdate.cpp`:
`friend_notifyStateMachineChanged`, `update`; full sleep calculation and original
object Behavior registration/destruction order. Heap primitives are implemented,
not full object scheduling. See [SCHEDULER.md](SCHEDULER.md).

Command path traced but not ported: `GameLogic/System/GameLogicDispatch.cpp`:
`MSG_DO_ATTACK_OBJECT`; `GameLogic/AI/AIGroup.cpp`: `groupAttackObjectPrivate`;
`GameLogic/Object/Update/AIUpdate.cpp`: `privateAttackObject`; `GameLogic/AI/AIStates.cpp`:
`AIAttackState::onEnter/update`. These paths use the `GameEngine/Source/` prefix.

Later dependencies: `GameLogic/Object/WeaponSet.cpp`, partition/weapon range
predicates, `GameLogic/Object/Body/ActiveBody.cpp` callbacks and
`GameLogic/Object/Behavior/SlowDeathBehavior.cpp`. See [ATTACK.md](ATTACK.md) for the
ordering/RNG findings and the exact fixture boundary. Continue from these symbols
rather than scanning all AI state files.
