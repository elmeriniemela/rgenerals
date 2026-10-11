# Source index

All original paths below are relative to `assets/CnC_Generals_Zero_Hour/GeneralsMD/Code`.
Read the listed symbols first rather than scanning entire source trees.

| Rust capability | Original file / symbols | Verification |
|---|---|---|
| BIGF | `GameEngineDevice/Source/Win32Device/Common/Win32BIGFileSystem.cpp`: `openArchiveFile`, `loadBigFilesFromDirectory` | Synthetic mixed-endian/bounds tests; clean installation indexing |
| VFS | `GameEngine/Source/Common/System/{FileSystem,ArchiveFileSystem,ArchiveFile}.cpp`: `openFile`, `loadIntoDirectoryTree`, `addFile`; `GameEngine/Include/Common/FileSystem.h`: `FilenameList` | Synthetic precedence, duplicates, fallback, case, and allowlist tests |
| INI | `GameEngine/Source/Common/INI/INI.cpp`: `readLine`, `getNextToken`, `loadDirectory`, `scanInt`, `scanUnsignedInt`, `scanReal`, `scanPercentToReal`, `scanBool`, `parseDurationUnsignedInt` | Extracted C++ line/token/scalar vectors; lexical error tests |
| RNG | `GameEngine/Source/Common/RandomValue.cpp`: `ADC`, `seedRandom`, `randomValue`, `GetGameLogicRandomValue`, `GetGameLogicRandomValueReal` | Extracted C++ sequences, range/state/CRC vectors, stream isolation |
| Checksums | `GameEngine/Include/Common/CRC.h`; `GameEngine/Source/Common/{crc.cpp,System/XferCRC.cpp}`: `computeCRC`, `xferImplementation`, `getCRC` | Extracted C++ vectors for 0–256 bytes and different call boundaries |
| Numbers | `GameEngine/Source/GameLogic/System/GameLogic.cpp`: `setFPMode`; `Libraries/Source/WWVegas/WWMath/wwmath.h`: `Float_To_Long`, `Float_To_Int_Chop`, `Float_To_Int_Floor` | x87 24-bit, nearest-even and bit-conversion vectors |
| Attack-state core | `GameEngine/Source/Common/StateMachine.cpp`: `initDefaultState`, `updateStateMachine`, `internalSetState`, `friend_checkForTransitions`, `friend_checkForSleepTransitions`; `GameEngine/Source/GameLogic/AI/AIStates.cpp`: `AIAttackAimAtTargetState`, `AIAttackFireWeaponState`, `AttackStateMachine`; `GameEngine/Include/GameLogic/AIStateMachine.h` | Seven entire-method state cases and five selected-branch AI cases; non-reentrant fixture bindings only |
| Sleepy-update scheduler | `GameEngine/Source/GameLogic/System/GameLogic.cpp`: `isLowerPriority`, `rebalanceParentSleepyUpdate`, `rebalanceChildSleepyUpdate`, `rebalanceSleepyUpdate`, `remakeSleepyUpdate`, `pushSleepyUpdate`, `peekSleepyUpdate`, `popSleepyUpdate`, `eraseSleepyUpdate`, `friend_awakenUpdateModule`, `registerObject`, `UPDATE`; `GameEngine/Include/GameLogic/Module/UpdateModule.h`; `GameEngine/Source/GameLogic/Object/Update/{UpdateModule,AIUpdate}.cpp`: `getWakeFrame`, `setWakeFrame`, `wakeUpNow` | Six original-method/fragment cases; index-based original child branch, synthetic modules and dispatch. Scheduled attack fixture returns one-frame sleeps; full AI sleep provider excluded |
| Object/template foundation | `GameEngine/Source/Common/Thing/ThingTemplate.cpp`: `ThingTemplate::copyFrom`, `ModuleInfo::addModuleInfo`, `ThingTemplate::removeModuleInfo`; `GameEngine/Source/GameLogic/Object/Object.cpp`: `adjustModelConditionForWeaponStatus`; `GameEngine/Source/GameLogic/Object/WeaponSet.cpp`: `getModelConditionForWeaponSlot` | `sim/src/objects.rs`, `scenario/src/templates.rs`; [OBJECTS](OBJECTS.md). Factory/inheritance and full condition providers remain open |
| Weapon/body probe | `GameEngine/Source/GameLogic/Object/{Weapon,Armor}.cpp`; `GameEngine/Include/GameLogic/Weapon.h`; `GameEngine/Source/Common/Thing/ThingTemplate.cpp`; `GameEngine/Source/GameLogic/Object/Body/ActiveBody.cpp` | Weapon cadence/reload/status and Armor/ActiveBody arithmetic fragments verified; full fire path, update modules, callbacks and death behavior remain |

Implemented fixed-position range subset: `GameEngine/Source/GameLogic/Object/PartitionManager.cpp`:
`distCalcProc_BoundaryAndBoundary_2D`, object/object `getDistanceSquared`;
`Weapon.cpp`: `WeaponTemplate::getAttackRange`, `getMinimumAttackRange`, object/object
`Weapon::isWithinAttackRange`; both range preprocessor defines are active.
`GameEngine/Include/GameLogic/AIPathfind.h`: `PATHFIND_CELL_SIZE_F = 10.0f`;
`GameEngine/Source/Common/System/Geometry.cpp`: `GeometryInfo::calcBoundingStuff`
cylinder circle-radius assignment. Five extracted methods/functions, 29 synthetic
cases and three installed-data position scenarios; [GEOMETRY](GEOMETRY.md).
Bridge/contact paths, bonuses, LOS and approach/normal attack integration remain open.

The reference generator records exact SHA-256 hashes of files it extracts.
The original-source tree is a pinned Git submodule; initialize it using the
command in [README.md](README.md#development-and-profiling) before regeneration.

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
local installed-data original-routine checks (earlier GPU evidence is historical); see [TERRAIN.md](TERRAIN.md).
Other map chunks are inventory only; original diagonal/blend/cliff rules remain.

Implemented W3D subset: `Libraries/Source/WWVegas/WW3D2/w3d_file.h`:
`W3dMeshHeader3Struct`, `W3dTriStruct`, `W3dVertInfStruct`, `W3dPivotStruct`,
`W3dHierarchyStruct`, HLOD records; `htree.cpp`: whole `read_pivots`, `Base_Update`;
`meshgeometry.cpp`: `read_vertex_influences`, `get_deformed_vertices`;
`hlod.cpp`: `HLodDefClass::Load_W3D`, LOD/subobject records;
`Libraries/Source/WWVegas/WWMath/quat.h`: `Build_Matrix3D`;
`matrix3d.{h,cpp}`: `Translate`, `Multiply`, `Transform_Vector`;
`Libraries/Source/WWVegas/WWLib/{chunkio.cpp,iostruct.h}`: chunk lengths and wire
records. Four original-method synthetic cases plus installed Ranger full posed
vertex/normal hash agreement (earlier GPU inspection is historical); see [MODELS.md](MODELS.md).
Stock `data/ini/object/americainfantry.ini`, `AmericaInfantryRanger` default
W3DModelDraw selects AIRngr_SKN; HLOD names AIRngr_SKL. Draw-state selection is
traced only, not ported.

Implemented host-only combat model instances: `rsage-viewer/src/{presentation,terrain,scene}.rs`.
Presentation scope/evidence: [VIEWER](VIEWER.md); active task/review state: [NEXT](NEXT.md).

Implemented Ranger material/texture subset: `WW3D2/w3d_file.h`: material/pass,
shader, vertex-material, texture-name and UV wire records; `meshmdlio.cpp`:
`read_vertex_material_ids`, `read_shader_ids`, `read_texture_ids`, whole
`read_stage_texcoords`; `ddsfile.cpp`: DDS filename replacement, whole
`RGB565_To_ARGB8888`, `Combine_Colors` and selected DXT1 `Get_Pixel` branch;
`textureloader.cpp`: `TextureLoadTaskClass::Load`, `Load_Uncompressed_Mipmap`;
`WWLib/TARGA.CPP`: `Open` already-open return, `Load`, `Load_Image` origin flags;
`WW3D2/texturefilter.cpp`: repeat U/V defaults. `W3DModelDraw.cpp`:
`hideAllMuzzleFlashes`, `setMuzzleFlashHidden` and recoil visibility are traced
only; the host uses diagnostic shot-event gating pending draw-module integration.
Source-derived UV/DXT1 CPU vectors, synthetic TGA/bounds/binding tests and
independent installed record/pixel checks; [MODELS](MODELS.md).

Implemented raw idle animation: `WW3D2/w3d_file.h`: `W3dAnimHeaderStruct`,
`W3dAnimChannelStruct`; `hrawanim.cpp`: `Load`, `read_channel`, `add_channel`;
`motchan.cpp`: whole `MotionChannelClass::Load_W3D`, inactive `Do_Data_Compression`;
`motchan.h`: whole `set_identity`, `Get_Vector`, `Get_Vector_As_Quat`;
`animobj.h`: `Animatable3DObjClass::Anim_Update` raw/non-raw dispatch;
`htree.cpp`: whole specialized `Anim_Update(HRawAnimClass*)`;
`animobj.cpp`: `Compute_Current_Frame` selected `ANIM_MODE_LOOP` branch.
Twenty synthetic source-derived cases and 175 installed Ranger pose samples;
[MODELS](MODELS.md#original-raw-idle-animation-subset). Generic interpolated,
compressed, bit/visibility, capture, scale and blended animation paths are excluded.

Rifle preview source boundary: installed `AmericaInfantryRanger` first draw,
plain `USING_WEAPON_A`: `AIRngr_SKL.AIRngr_ATA`, LOOP. `Object.cpp`:
`Object::adjustModelConditionForWeaponStatus`; `WeaponSet.cpp`:
`WeaponSet::getModelConditionForWeaponSlot`; `W3DModelDraw.cpp`:
`W3DModelDraw::adjustAnimation`. These providers/transitions are traced, not ported.
Host adapter: `rsage-viewer/src/rifle.rs`: `resolve`, `Binding::step`;
`playback.rs`: `tick`; `terrain.rs`: `update_actor_poses`; `model.rs`: `pose_draws`.
Sampling uses the existing raw HTree path above. Scope/evidence: [MODELS](MODELS.md).

Terrain texture entry points: `WorldHeightMap.cpp`: `ParseBlendTileData`,
`readTexClass`, `updateTileTexturePositions`; renderer mapping consumers must be
traced before implementing UVs. Active task: [NEXT](NEXT.md).

Remaining integration dependency: target legality/LOS and original approach AI.
The bounded fixed-position distance/range query probe above is implemented.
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

Host batching: `rsage-scenario/src/lib.rs`: `Session::mount`, `load_with_vfs`;
`rsage-cli/src/main.rs`: `Command::HeadlessBatch`; `rsage-viewer/src/main.rs`:
`execute`, `Args::headless_batch`. Host-only reuse, no additional original behavior.

Implemented terrain base atlas: `map/tiles.rs`: `decode`, `pack`, `uv`, `read_tga`,
`load`; `viewer/terrain.rs`: `prepare`, `Gpu::new`; `terrain.wgsl`: `fs_terrain`.
Original `WorldHeightMap.cpp`: `ParseBlendTileData`, `readTexClass`, `countTiles`,
`readTiles`, `updateTileTexturePositions`, `getUVForNdx`, `getUVForTileIndex`,
`getTerrainTexture`; `TerrainTex.cpp`: `TerrainTextureClass::update`;
`TileData.h`/`TerrainTex.h`: tile/atlas constants;
`GameEngine/Source/Common/INI/INITerrain.cpp`: `parseTerrainDefinition`.
`tools/reference/terrain_tiles.py` builds headless original-method oracles;
`tools/check_terrain.py` compares installed class/UV/atlas identities;
`tools/check_viewer.py` checks actual upload UVs. [TERRAIN](TERRAIN.md) owns limits.

Primary blend overlays: `map/tiles.rs`: `primary_blend`, `upload_order`;
`viewer/terrain.rs`: `prepare`; `terrain.wgsl`: `fs_terrain`.
`WorldHeightMap.cpp`: `getAlphaUVData` on the base `getUVForTileIndex` branch
(`getAlphaUVData` at 2066–2158). `HeightMap.cpp` / `HeightMap.h`:
`FLIP_TRIANGLES` vertex rotation at `HeightMap.cpp` 494–502.
`TileData.h`: `INVERTED_MASK` `0x1`, `FLIPPED_MASK` `0x2`.
`W3DShaderManager.cpp`: `TerrainShader2Stage::set` passes 0 and 1 at 1672–1707.
Custom edges, extra blends, cliff stretch and the original index fill at
`HeightMap.cpp` 1339–1352 stay open.
