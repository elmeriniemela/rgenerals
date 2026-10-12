#!/usr/bin/env python3
"""Logical terrain query oracle: extracted original methods, synthetic map inputs."""
import argparse
import hashlib
import json
from pathlib import Path
import random
import re
import subprocess
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
import basetype  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
CODE = ROOT / 'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code'
CLIENT = CODE / 'GameEngineDevice/Source/W3DDevice/GameClient'
OUT = ROOT / 'tools/reference/gameplay_terrain_vectors.json'


def extract(text, signature):
    start = text.index(signature)
    brace = text.index('{', start)
    depth = 1
    end = brace + 1
    while depth:
        depth += (text[end] == '{') - (text[end] == '}')
        end += 1
    return text[start:end]


def harness():
    paths = [CLIENT/'BaseHeightMap.cpp', CLIENT/'WorldHeightMap.cpp',
             CODE/'GameEngineDevice/Include/W3DDevice/GameClient/BaseHeightMap.h',
             CODE/'GameEngineDevice/Source/W3DDevice/GameLogic/W3DTerrainLogic.cpp',
             CODE/'Libraries/Source/WWVegas/WWMath/vector3.h',
             CODE/'Libraries/Source/WWVegas/WWMath/wwmath.h', basetype.PATH]
    base, world, header, logic, vector, math = [p.read_text() for p in paths[:6]]
    # Assemble the original Win32/x86 Inv_Sqrt x87 instruction body with GNU syntax.
    # Seed/stack slots are supplied as locals; the floating instruction order is unchanged.
    inv = extract(math, 'WWINLINE __declspec(naked) float __fastcall WWMath::Inv_Sqrt(float a)')
    ops = inv[inv.index('fld\t'):inv.index('ret 4')]
    ops = '\n'.join(line.split(';')[0].strip() for line in ops.splitlines())
    ops = ops.replace('DWORD PTR [esp-8]', 'DWORD PTR [%[rp]]')
    ops = ops.replace('DWORD PTR [esp+4]', 'DWORD PTR [%[hp]]')
    ops = ops.replace('DWORD PTR [esp-12]', 'DWORD PTR [%[cp]]')
    ops = re.sub(r'\bst\b(?!\()', 'st(0)', ops)
    asm = '.intel_syntax noprefix\n' + ops + '\nfstp DWORD PTR [%[op]]\n.att_syntax prefix'
    code = r'''
#include <algorithm>
#include <cassert>
#include <bit>
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <iostream>
#include <vector>
using Real=float; using Bool=bool; using Int=int; using UnsignedByte=unsigned char;
#define WWINLINE
#define MAP_XY_FACTOR 10.0f
#define MAP_HEIGHT_SCALE (MAP_XY_FACTOR/16.0f)
BASETYPE
#define __max(a,b) std::max<float>(a,b)
struct Coord3D {float x,y,z;}; struct Region3D {Coord3D lo,hi;};
struct WWMath {static float Inv_Sqrt(float a);};
float WWMath::Inv_Sqrt(float a) {
 unsigned bits=std::bit_cast<unsigned>(a);
 float r=std::bit_cast<float>((0xbe6eb508u-bits)>>1);
 float half=std::bit_cast<float>(bits-0x800000u), c=1.5f, out;
'''
    code = code.replace('BASETYPE\n', basetype.code())
    code += 'asm volatile (' + json.dumps(asm) + ' : : [rp] "r" (&r), [hp] "r" (&half), [cp] "r" (&c), [op] "r" (&out) : "memory", "st", "st(1)", "st(2)", "st(3)", "st(4)");\nreturn out; }\n'
    code += r'''
struct Vector3 {float X,Y,Z; void Set(float x,float y,float z){X=x;Y=y;Z=z;}
 float Length2() const; void Normalize();
 static void Normalized_Cross_Product(const Vector3&,const Vector3&,Vector3*);};
'''
    for sig in ['WWINLINE float Vector3::Length2()', 'WWINLINE void Vector3::Normalize()',
                'WWINLINE void Vector3::Normalized_Cross_Product(']:
        code += extract(vector, sig) + '\n'
    code += r'''
struct WorldHeightMap {int width,height,border,m_width,m_height,m_flipStateWidth;
 std::vector<UnsignedByte> samples,cliff; UnsignedByte* m_cellCliffState;
 int getXExtent() const{return width;} int getYExtent() const{return height;}
 int getBorderSizeInline() const{return border;}
 UnsignedByte* getDataPtr(){return samples.data();}
 Bool getCliffState(Int,Int) const;
};
struct TerrainVisual {WorldHeightMap* getLogicHeightMap(){std::abort();}};
TerrainVisual* TheTerrainVisual=nullptr;
struct BaseHeightMapRenderObjClass {WorldHeightMap* m_map; float maximum;
 float getHeightMapHeight(float,float,Coord3D*) const;
 float getMaxCellHeight(float,float) const;
 Bool isClearLineOfSight(const Coord3D&,const Coord3D&) const;
 Bool isCliffCell(float,float);
 float getMaxHeight() const{return maximum;} WorldHeightMap* getMap() const{return m_map;}
 UnsignedByte getClipHeight(Int,Int) const;
};
'''
    code += extract(header, 'inline UnsignedByte getClipHeight(').replace('inline UnsignedByte getClipHeight', 'UnsignedByte BaseHeightMapRenderObjClass::getClipHeight') + '\n'
    for sig in ['Real BaseHeightMapRenderObjClass::getHeightMapHeight(',
                'Bool BaseHeightMapRenderObjClass::isClearLineOfSight(',
                'Real BaseHeightMapRenderObjClass::getMaxCellHeight(',
                'Bool BaseHeightMapRenderObjClass::isCliffCell(']:
        code += extract(base, sig) + '\n'
    code += extract(world, 'Bool WorldHeightMap::getCliffState(') + '\n'
    code += r'''
BaseHeightMapRenderObjClass* TheTerrainRenderObject;
struct Boundary {int x,y;};
struct W3DTerrainLogic {std::vector<Boundary> m_boundaries; int m_activeBoundary,m_mapDX,m_mapDY;
 float m_mapMinZ,m_mapMaxZ;
 void getExtent(Region3D*) const; void getMaximumPathfindExtent(Region3D*) const;
 void getExtentIncludingBorder(Region3D*) const;};
'''
    for sig in ['void W3DTerrainLogic::getExtent(', 'void W3DTerrainLogic::getMaximumPathfindExtent(',
                'void W3DTerrainLogic::getExtentIncludingBorder(']:
        code += extract(logic, sig) + '\n'
    return code, paths


def build():
    code, paths = harness()
    code += r'''
unsigned bits(float x){return std::bit_cast<unsigned>(x);}
void extent(Region3D e){std::cout<<"["<<bits(e.lo.x)<<","<<bits(e.lo.y)<<","<<bits(e.lo.z)<<","<<bits(e.hi.x)<<","<<bits(e.hi.y)<<","<<bits(e.hi.z)<<"]";}
int main(){
 unsigned short cw; asm volatile("fnstcw %0":"=m"(cw)); cw &= ~(0x300|0xc00); asm volatile("fldcw %0"::"m"(cw));
 int count;std::cin>>count;std::cout<<"[";
 for(int c=0;c<count;c++){
  WorldHeightMap m; W3DTerrainLogic t; int nb,active;std::cin>>m.width>>m.height>>m.border>>nb>>active;
  m.m_width=m.width;m.m_height=m.height;m.m_flipStateWidth=(m.width+7)/8;
  for(int i=0;i<nb;i++){Boundary b;std::cin>>b.x>>b.y;t.m_boundaries.push_back(b);}
  m.samples.resize(m.width*m.height);m.cliff.resize(m.m_flipStateWidth*m.height);
  for(auto& v:m.samples){int b;std::cin>>b;v=b;}for(auto& v:m.cliff){int b;std::cin>>b;v=b;}
  m.m_cellCliffState=m.cliff.data();
  BaseHeightMapRenderObjClass obj{&m,*std::max_element(m.samples.begin(),m.samples.end())*MAP_HEIGHT_SCALE};TheTerrainRenderObject=&obj;
  t.m_activeBoundary=active;t.m_mapDX=m.width;t.m_mapDY=m.height;
  t.m_mapMinZ=*std::min_element(m.samples.begin(),m.samples.end())*MAP_HEIGHT_SCALE;t.m_mapMaxZ=obj.maximum;
  if(c)std::cout<<",";std::cout<<"{\"extent\":";Region3D e{};t.getExtent(&e);extent(e);
  std::cout<<",\"maximum\":";t.getMaximumPathfindExtent(&e);extent(e);
  std::cout<<",\"border\":";t.getExtentIncludingBorder(&e);std::cout<<"["<<bits(e.lo.x)<<","<<bits(e.lo.y)<<","<<bits(e.hi.x)<<","<<bits(e.hi.y)<<"]";
  int n;std::cin>>n;std::cout<<",\"samples\":[";
  for(int i=0;i<n;i++){float x,y;std::cin>>x>>y;Coord3D norm;float h=obj.getHeightMapHeight(x,y,&norm);
   if(i)std::cout<<",";std::cout<<"["<<bits(h)<<","<<bits(norm.x)<<","<<bits(norm.y)<<","<<bits(norm.z)<<","<<bits(obj.getMaxCellHeight(x,y))<<","<<(obj.isCliffCell(x,y)?1:0)<<"]";}
  std::cin>>n;std::cout<<"],\"los\":[";for(int i=0;i<n;i++){Coord3D a,b;std::cin>>a.x>>a.y>>a.z>>b.x>>b.y>>b.z;
   if(i)std::cout<<",";std::cout<<(obj.isClearLineOfSight(a,b)?1:0);}
  std::cout<<"]}";
 }std::cout<<"]";
}
'''
    directory = ROOT / 'target/reference/gameplay_terrain'
    directory.mkdir(parents=True, exist_ok=True)
    (directory/'oracle.cpp').write_text(code)
    flags = ['-std=c++20', '-O0', '-mfpmath=387', '-frounding-math', '-ffp-contract=off']
    subprocess.run(['c++', *flags, str(directory/'oracle.cpp'), '-o', str(directory/'oracle')], check=True)
    return paths, flags


def request(cases):
    lines = [str(len(cases))]
    for c in cases:
        lines.append(f"{c['width']} {c['height']} {c['border']} {len(c['boundaries'])} {c['active_boundary']}")
        lines.extend(' '.join(map(str,b)) for b in c['boundaries'])
        lines += [' '.join(map(str,c['heights'])), ' '.join(map(str,c['cliff']))]
        lines += [str(len(c['points']))] + [' '.join(map(str,p)) for p in c['points']]
        lines += [str(len(c['rays']))] + [' '.join(map(str,p)) for p in c['rays']]
    return '\n'.join(lines)+'\n'


def generate():
    paths, flags = build()
    rng = random.Random(712)
    cases = []
    for w,h,b in [(2,2,0),(7,6,1),(9,8,2),(15,12,3)]:
        for terrain in ('flat','ramp','ridge','irregular'):
            heights = [40 if terrain=='flat' else (x*13+y*7)%256 if terrain=='ramp' else (w-x)*13 if terrain=='ridge' else rng.randrange(256)
                       for y in range(h) for x in range(w)]
            points = [[-100,-100],[0,0],[2.5,7.5],[7.5,2.5],[5,5],[-0.001,4],[-9.9,-10.1],
                      [(w-b-3)*10+9.999,(h-b-3)*10+0.001],[1000,1000]]
            points += [[rng.uniform(-20,(w-b)*10),rng.uniform(-20,(h-b)*10)] for _ in range(30)]
            rays = [[0,0,25,0,0,-100],[0,0,24.5,20,0,24.5],[0,0,24.499,20,0,24.499],
                    [-1000,0,0,1000,0,0],[0,0,0,1000,0,200],[0,0,200,1000,0,0],
                    [0,0,160,100,100,170],[40,10,160,0,40,160],[0,0,0,9.99,9.99,-100]]
            rays += [[rng.uniform(-20,(w-b)*10),rng.uniform(-20,(h-b)*10),rng.uniform(0,160),
                      rng.uniform(-20,(w-b)*10),rng.uniform(-20,(h-b)*10),rng.uniform(0,160)] for _ in range(30)]
            cases.append(dict(width=w,height=h,border=b,heights=heights,
                cliff=[rng.randrange(256) for _ in range(((w+7)//8)*h)],
                boundaries=[[w-2*b,h-2*b],[w-b,h-b]],active_boundary=1,points=points,rays=rays))
    values=json.loads(subprocess.check_output([str(ROOT/'target/reference/gameplay_terrain/oracle')],input=request(cases),text=True))
    return dict(evidence='source-derived whole logical terrain queries and original x86 Inv_Sqrt instruction body; synthetic heightmaps; no stock executable',
        source_sha256={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in paths},flags=flags,
        cases=[dict(inputs=c,expected=v) for c,v in zip(cases,values,strict=True)])


if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--check',action='store_true');args=parser.parse_args()
    result=generate()
    if args.check:
        if result!=json.loads(OUT.read_text()):raise SystemExit('Gameplay terrain source vectors differ')
        print(f"Gameplay terrain vectors match ({len(result['cases'])} maps).")
    else:
        OUT.write_text(json.dumps(result,indent=2)+'\n');print(f'Wrote {OUT.relative_to(ROOT)}')
