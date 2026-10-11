#!/usr/bin/env python3
"""Whole original RefPack decode and heightmap parse on synthetic byte streams."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess

ROOT=Path(__file__).resolve().parents[2]
BASE=ROOT/'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code'
SOURCES={
    'refpack':BASE/'Libraries/Source/Compression/EAC/refdecode.cpp',
    'heightmap':BASE/'GameEngineDevice/Source/W3DDevice/GameClient/WorldHeightMap.cpp',
    'chunk':BASE/'GameEngine/Source/Common/System/DataChunk.cpp',
    'scale':BASE/'GameEngine/Include/Common/MapObject.h',
}
OUT=ROOT/'tools/reference/terrain_vectors.json'
def function(text,signature):
    start=text.index(signature)
    return text[start:text.index('\n}',start)+2]
def generate():
    ref=function(SOURCES['refpack'].read_text(),'int GCALL REF_decode(')
    height=function(SOURCES['heightmap'].read_text(),'Bool WorldHeightMap::ParseHeightMapData(')
    code=r'''
#include <cstdint>
#include <cstring>
#include <vector>
#include <iostream>
#include <algorithm>
#define GCALL
#define MSGNEW(x) new
#define DEBUG_ASSERTCRASH(x,y) ((void)0)
using Int=int32_t;using UnsignedByte=uint8_t;using Real=float;using Bool=bool;
const int K_HEIGHT_MAP_VERSION_1=1,K_HEIGHT_MAP_VERSION_3=3,K_HEIGHT_MAP_VERSION_4=4,ERROR_CORRUPT_FILE_FORMAT=1;
struct DataChunkInfo {int version;};
struct DataChunkInput {
 std::vector<uint8_t> bytes;size_t pos=0;
 Int readInt(){Int value;memcpy(&value,bytes.data()+pos,4);pos+=4;return value;}
 void readArrayOfBytes(char *ptr,Int len){memcpy(ptr,bytes.data()+pos,len);pos+=len;}
 bool atEndOfChunk(){return pos==bytes.size();}
};
struct Boundary {Int x=0,y=0;};
struct WorldHeightMap {
 Int m_width=0,m_height=0,m_borderSize=0,m_dataSize=0,m_seismicUpdateWidth=0;
 UnsignedByte *m_data=nullptr,*m_seismicUpdateFlag=nullptr;
 Real *m_seismicZVelocities=nullptr;
 std::vector<Boundary> m_boundaries;
 void clearSeismicUpdateFlags(){}
 void fillSeismicZVelocities(Real){}
 Bool ParseHeightMapData(DataChunkInput&,DataChunkInfo*,void*);
 ~WorldHeightMap(){delete[] m_data;delete[] m_seismicUpdateFlag;delete[] m_seismicZVelocities;}
};
'''+ref+'\n'+height+r'''
int main(){
 int cases;std::cin>>cases;std::cout<<"[";
 for(int c=0;c<cases;++c){
  if(c)std::cout<<",";
  int kind,size,version;std::cin>>kind>>size>>version;
  std::vector<uint8_t> bytes(size);
  for(auto &b:bytes){int value;std::cin>>value;b=value;}
  if(kind==0){
   std::vector<uint8_t> out(version);int consumed=size;
   int length=REF_decode(out.data(),bytes.data(),&consumed);
   std::cout<<"{\"length\":"<<length<<",\"consumed\":"<<consumed<<",\"bytes\":[";
   for(size_t i=0;i<out.size();++i){if(i)std::cout<<",";std::cout<<(int)out[i];}
   std::cout<<"]}";
  }else{
   WorldHeightMap m;DataChunkInput input{bytes};DataChunkInfo info{version};
   m.ParseHeightMapData(input,&info,nullptr);
   std::cout<<"{\"width\":"<<m.m_width<<",\"height\":"<<m.m_height<<",\"border\":"<<m.m_borderSize<<",\"boundaries\":[";
   for(size_t i=0;i<m.m_boundaries.size();++i){if(i)std::cout<<",";std::cout<<"["<<m.m_boundaries[i].x<<","<<m.m_boundaries[i].y<<"]";}
   std::cout<<"],\"bytes\":[";
   for(int i=0;i<m.m_dataSize;++i){if(i)std::cout<<",";std::cout<<(int)m.m_data[i];}
   std::cout<<"]}";
  }
 }
 std::cout<<"]";
}
'''
    cases=[]
    scripts=[('short',bytes([0xe0])+b'abcd'+bytes([4,3,0xfc]),8),
             ('intermediate',bytes([0xe0])+b'abcd'+bytes([0x80,0,3,0xfc]),8),
             ('long_overlap',bytes([0xe0])+b'abcd'+bytes([0xc0,0,0,0,0xfc]),9),
             ('inline_literals_overlap',bytes([0x1f,0])+b'xyz'+bytes([0xfc]),13),
             ('long_length_high_bits',bytes([0xe0])+b'abcd'+bytes([0xcc,0,0,255,0xfc]),1032),
             ('literal_max',bytes([0xfb])+bytes(range(112))+bytes([0xfc]),112)]
    scripts += [(f'end_tail_{n}',bytes([0xe0])+b'abcd'+bytes([0xfc+n])+b'xyz'[:n],4+n) for n in range(4)]
    for kind in [0x10fb,0x11fb,0x90fb,0x91fb]:
        for name,body,length in scripts:
            size_bytes=4 if kind&0x8000 else 3
            header=kind.to_bytes(2,'big')+(bytes(size_bytes) if kind&0x100 else b'')+length.to_bytes(size_bytes,'big')
            cases.append({'name':f'{kind:04x}_{name}','kind':'refpack','input':list(header+body),'size':length})
    for version in [2,3,4]:
        words=[3,2]+([0] if version>=3 else [])+([2,3,2,2,2] if version>=4 else [])+[6]
        data=b''.join(struct.pack('<i',v) for v in words)+bytes([0,16,32,64,128,255])
        cases.append({'name':f'height_v{version}','kind':'height','input':list(data),'version':version})
    raw=[str(len(cases))]
    for case in cases:
        raw.append(f"{0 if case['kind']=='refpack' else 1} {len(case['input'])} {case.get('size',case.get('version'))}")
        raw.append(' '.join(map(str,case['input'])))
    build=ROOT/'target/reference/terrain';build.mkdir(parents=True,exist_ok=True)
    (build/'oracle.cpp').write_text(code)
    flags=['-std=c++20','-O0','-fwrapv','-fno-strict-aliasing']
    subprocess.run(['c++',*flags,str(build/'oracle.cpp'),'-o',str(build/'oracle')],check=True)
    values=json.loads(subprocess.check_output([str(build/'oracle')],input='\n'.join(raw),text=True))
    for c,v in zip(cases,values):c['expected']=v
    return {'evidence':'source-derived whole original REF_decode and ParseHeightMapData methods; synthetic streams, seismic services stubbed; not stock executable',
            'source_sha256':{key:hashlib.sha256(path.read_bytes()).hexdigest() for key,path in SOURCES.items()},'flags':flags,'cases':cases}
if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--check',action='store_true');args=parser.parse_args();data=generate()
    if args.check:
        if data!=json.loads(OUT.read_text()):raise SystemExit('terrain vectors differ')
        print(f"Terrain source vectors match ({len(data['cases'])} cases).")
    else:
        OUT.write_text(json.dumps(data,indent=2)+'\n');print(f'Wrote {OUT.relative_to(ROOT)}')
