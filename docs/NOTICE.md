# Origin and notices

rgenerals is a modified Rust reimplementation, not the original Electronic Arts program.
Its compatibility routines are translated from the published source in
`assets/CnC_Generals_Zero_Hour/GeneralsMD/Code`:

- `GameEngine/Source/Common/RandomValue.cpp`
- `GameEngine/Include/Common/CRC.h` and `GameEngine/Source/Common/crc.cpp`
- `GameEngine/Source/Common/System/XferCRC.cpp`
- `GameEngine/Source/Common/INI/INI.cpp`
- `GameEngine/Source/Common/StateMachine.cpp`
- `GameEngine/Source/GameLogic/AI/AIStates.cpp` and `GameEngine/Include/GameLogic/AIStateMachine.h`
- `GameEngine/Source/GameLogic/System/GameLogic.cpp`, `GameEngine/Include/GameLogic/Module/UpdateModule.h`, and `GameEngine/Source/GameLogic/Object/Update/{UpdateModule,AIUpdate}.cpp`
- `GameEngine/Source/GameLogic/Object/{Object,WeaponSet}.cpp` (condition projection)
- `GameEngine/Source/Common/Thing/ThingTemplate.cpp` (template/module structure)
- `GameEngine/Source/GameLogic/Object/Weapon.cpp`, `Armor.cpp`, and `Body/ActiveBody.cpp`
- `GameEngineDevice/Source/Win32Device/Common/Win32BIGFileSystem.cpp`
- `Libraries/Source/WWVegas/WWMath/{wwmath.h,quat.h,matrix3d.h,matrix3d.cpp}`
- `Libraries/Source/WWVegas/WW3D2/{w3d_file.h,htree.cpp,meshgeometry.cpp,hlod.cpp}`
- `Libraries/Source/WWVegas/WWLib/{chunkio.cpp,iostruct.h}`
- `Libraries/Source/Compression/EAC/refdecode.cpp` and `Libraries/Source/Compression/CompressionManager.cpp`
- `GameEngine/Source/Common/System/{DataChunk,Compression}.cpp`
- `GameEngine/Include/Common/MapObject.h`
- `GameEngineDevice/Source/W3DDevice/GameClient/{WorldHeightMap,TerrainTex,HeightMap,W3DShaderManager}.cpp`
- `GameEngineDevice/Include/W3DDevice/GameClient/{TileData,TerrainTex,HeightMap}.h`
- `GameEngine/Source/Common/INI/INITerrain.cpp`

Original source copyright 2025 Electronic Arts Inc.; original engine notices also
credit Electronic Arts for 2001–2003. The GPL v3 license and additional Section 7
terms are reproduced unchanged in `LICENSE.md`. Generated reference programs
extract original routines and retain the same origin and licensing.

`crates/rgenerals-assets/src/bink.rs` and its generated `bink/tables.rs` are ported from
FFmpeg's Bink support (`libavformat/bink.c`, `libavcodec/{bink.c,binkdata.h,binkdsp.c,
binkaudio.c,wma_freqs.c}`, FFmpeg 6.1), copyright the FFmpeg developers (Kostya
Shishkov, Peter Ross, Daniel Verkamp and others) under the GNU Lesser General Public
License 2.1 or later, which permits their use in this GPL v3 work.

The project claims no affiliation with Electronic Arts. Proprietary game content
is supplied separately by the user and is not included in rgenerals release packages.

