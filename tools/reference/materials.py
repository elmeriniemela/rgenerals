#!/usr/bin/env python3
"""Extract original UV reader and DXT1/DXT5 CPU fallback; synthetic pixel/UV vectors."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess

ROOT = Path(__file__).resolve().parents[2]
BASE = ROOT/'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code/Libraries/Source/WWVegas'
SOURCES = {'mesh': BASE/'WW3D2/meshmdlio.cpp', 'dds': BASE/'WW3D2/ddsfile.cpp',
           'tga': BASE/'WWLib/TARGA.CPP', 'loader': BASE/'WW3D2/textureloader.cpp'}
OUT = ROOT/'tools/reference/material_vectors.json'


def function(text, signature):
    start = text.index(signature)
    return text[start:text.index('\n}', start)+2]


def generate():
    texts = {k: p.read_text() for k, p in SOURCES.items()}
    uv = function(texts['mesh'], 'WW3DErrorType MeshModelClass::read_stage_texcoords(')
    pixel = function(texts['dds'], 'unsigned DDSFileClass::Get_Pixel(')

    code = r'''
#include <cstdint>
#include <cstring>
#include <iostream>
#include <vector>
#define WWINLINE
struct Vector2 {float X,Y;};struct W3dTexCoordStruct {float U,V;};
struct MeshMatDescClass {bool Has_UV(int,int){return false;}void Install_UV_Array(int,int,Vector2*,unsigned){}};
struct MeshLoadContextClass {MeshMatDescClass AlternateMatDesc;int CurPass=0,CurTexStage=0;std::vector<Vector2> uvs;Vector2* Get_Temporary_UV_Array(unsigned n){uvs.resize(n);return uvs.data();}};
struct ChunkLoadClass {std::vector<uint32_t> bytes;unsigned pos=0;unsigned Cur_Chunk_Length(){return bytes.size()*4;}void Read(void*out,unsigned n){memcpy(out,bytes.data()+pos,n);pos+=n/4;}};
using WW3DErrorType=int;const int WW3D_ERROR_OK=0;
struct MeshModelClass {MeshMatDescClass desc;MeshMatDescClass*DefMatDesc=&desc;WW3DErrorType read_stage_texcoords(ChunkLoadClass&,MeshLoadContextClass*);};
''' + uv + '\n' + function(texts['dds'], 'WWINLINE static unsigned RGB565_To_ARGB8888(') + '\n' + function(texts['dds'], 'WWINLINE static unsigned Combine_Colors(') + r'''
#include <cassert>
#define WWASSERT assert
const int WW3D_FORMAT_DXT1=1,WW3D_FORMAT_DXT2=2,WW3D_FORMAT_DXT3=3,WW3D_FORMAT_DXT4=4,WW3D_FORMAT_DXT5=5;
struct DDSFileClass {const unsigned char*memory;unsigned width,height,Format,MipLevels=1;const unsigned char*Get_Memory_Pointer(unsigned)const{return memory;}unsigned Get_Width(unsigned)const{return width;}unsigned Get_Height(unsigned)const{return height;}unsigned Get_Pixel(unsigned,unsigned,unsigned)const;};
''' + pixel + r'''
int main(){char mode;std::cin>>mode;
 if(mode=='U'){unsigned n;std::cin>>n;ChunkLoadClass input;input.bytes.resize(n*2);for(auto&b:input.bytes)std::cin>>b;MeshModelClass m;MeshLoadContextClass c;m.read_stage_texcoords(input,&c);std::cout<<"[";bool first=true;for(auto uv:c.uvs){for(float v:{uv.X,uv.Y}){uint32_t b;memcpy(&b,&v,4);if(!first)std::cout<<",";first=false;std::cout<<b;}}std::cout<<"]";}
 else {unsigned w,h;std::cin>>w>>h;std::vector<unsigned char> data(w*h/(mode=='5'?1:2));for(auto&b:data){unsigned v;std::cin>>v;b=v;}std::cout<<"[";bool first=true;for(unsigned y=0;y<h;y++)for(unsigned x=0;x<w;x++){if(!first)std::cout<<",";first=false;std::cout<<DDSFileClass{data.data(),w,h,mode=='5'?5u:1u}.Get_Pixel(0,x,y);}std::cout<<"]";}
}
'''
    build = ROOT/'target/reference/materials'
    build.mkdir(parents=True, exist_ok=True)
    (build/'oracle.cpp').write_text(code)
    flags = ['-std=c++20', '-O0', '-ffp-contract=off', '-fno-strict-aliasing']
    subprocess.run(['c++', *flags, str(build/'oracle.cpp'), '-o', str(build/'oracle')], check=True)
    def run(raw):
        return json.loads(subprocess.check_output([str(build/'oracle')], input=raw, text=True))
    bits = lambda v: struct.unpack('<I', struct.pack('<f', v))[0]
    uvs = [bits(v) for v in [-0.0, 0.0, 1.0, 1.0, 0.5, -0.25, -2.0, 3.75, 1.00001, 0.99999994]]
    cases = []
    for name,a,b in [('four_colors',0xffff,0x0861), ('transparent',0x0861,0xffff), ('equal',0x7bef,0x7bef)]:
        block = list(struct.pack('<HH4B',a,b,0xe4,0x1b,0xff,0x00))
        argb = run('D 4 4 '+' '.join(map(str,block)))
        rgba = [v for pixel in argb for v in [(pixel>>16)&255,(pixel>>8)&255,pixel&255,pixel>>24]]
        cases.append({'name': name, 'block': block, 'rgba': rgba})
    for name,a,b in [('eight_alpha',240,10),('six_alpha',10,240),('equal_alpha',128,128)]:
        indices = sum((i % 8) << (3*i) for i in range(16))
        block = [a,b,*indices.to_bytes(6,'little'),*struct.pack('<HH4B',0x0861,0xffff,0xe4,0x1b,0xff,0x00)]
        argb = run('5 4 4 '+' '.join(map(str,block)))
        rgba = [v for pixel in argb for v in [(pixel>>16)&255,(pixel>>8)&255,pixel&255,pixel>>24]]
        cases.append({'name': name, 'format':'DXT5', 'block': block, 'rgba':rgba})
    return {'evidence': 'source-derived whole original UV reader, RGB565/Combine_Colors helpers and whole Get_Pixel (DXT1/DXT5 exercised); synthetic streams; CPU fallback, not GPU/stock executable',
            'compiler_flags': flags, 'source_sha256': {k: hashlib.sha256(p.read_bytes()).hexdigest() for k,p in SOURCES.items()},
            'uv_bits': uvs, 'expected_uv_bits': run('U 5 '+' '.join(map(str,uvs))), 'dds_cases': cases}


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    encoded = json.dumps(generate(), indent=2)+'\n'
    if args.check:
        if not OUT.exists() or OUT.read_text() != encoded:
            raise SystemExit('material vectors differ; regenerate and review')
        print('Original UV/DXT1/DXT5 CPU material vectors match')
    else:
        OUT.write_text(encoded)
        print(f'Wrote {OUT.relative_to(ROOT)}')
