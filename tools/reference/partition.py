#!/usr/bin/env python3
"""Original partition fill/capacity/transform arithmetic; synthetic harness, no retail oracle."""
import argparse
import hashlib
import json
import subprocess
from pathlib import Path
from geometry import function
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
import basetype  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
BASE = ROOT/'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code/GameEngine'
OUT = ROOT/'tools/reference/partition_vectors.json'


def generate():
    paths = [BASE/'Source/GameLogic/Object/PartitionManager.cpp',
             BASE/'Include/GameLogic/PartitionManager.h',
             BASE/'Source/GameLogic/Object/Object.cpp',
             BASE/'Source/Common/System/Trig.cpp', basetype.PATH]
    partition, header, obj, trig = [p.read_text() for p in paths[:4]]
    code = r'''
#include <algorithm>
#include <cmath>
#include <cstdlib>
#include <iostream>
#include <vector>
using Real=float; using Int=int; using Bool=bool;
BASETYPE
#define DEBUG_ASSERTCRASH(a,b) ((void)0)
#define DEBUG_CRASH(a) ((void)0)
#define __min std::min
#define DEFAULT_TRIG
int absInt(int x) { return abs(x); }
struct Coord3D { Real x,y,z; };
struct ICoord2D { Int x,y; };
struct Region3D { Coord3D lo,hi; };
enum GeometryType { GEOMETRY_SPHERE,GEOMETRY_CYLINDER,GEOMETRY_BOX };
struct PartitionCell { int x,y; };
struct CellAndObjectIntersection {
 PartitionCell* cell=nullptr;
 PartitionCell* getCell() const { return cell; }
 void addCoverage(PartitionCell* c, void*) { cell=c; }
};
struct PartitionManager {
 Real m_cellSize,m_cellSizeInv; Region3D m_worldExtents;
 int m_cellCountX,m_cellCountY; std::vector<PartitionCell> m_cells;
 PartitionManager(float x,float y,float hiX,float hiY,float size) {
  m_cellSize=std::max(size,1.0f); m_cellSizeInv=(Real)(1.0/m_cellSize);
  m_worldExtents={{x,y,0},{hiX,hiY,0}};
  if (hiX-x<1.0f) m_worldExtents.hi.x=x+1.0f;
  if (hiY-y<1.0f) m_worldExtents.hi.y=y+1.0f;
  m_cellCountX=REAL_TO_INT_CEIL((m_worldExtents.hi.x-x)*m_cellSizeInv);
  m_cellCountY=REAL_TO_INT_CEIL((m_worldExtents.hi.y-y)*m_cellSizeInv);
  m_cells.resize(m_cellCountX*m_cellCountY);
  for(int y=0;y<m_cellCountY;y++) for(int x=0;x<m_cellCountX;x++) m_cells[y*m_cellCountX+x]={x,y};
 }
 float getCellSize() {return m_cellSize;}
 int getCellCountX() {return m_cellCountX;} int getCellCountY() {return m_cellCountY;}
 typedef std::vector<ICoord2D> OffsetVec; std::vector<OffsetVec> m_radiusVec; Int m_maxGcoRadius=0;
 Int calcMinRadius(const ICoord2D&); void calcRadiusVec();
 void worldToCell(Real,Real,Int*,Int*);
 Int worldToCellDist(Real);
 PartitionCell* getCellAt(Int,Int);
};
PartitionManager* ThePartitionManager;
struct PartitionData {
 int m_coiInUseCount=0,m_coiArrayCount;
 std::vector<CellAndObjectIntersection> storage; CellAndObjectIntersection* m_coiArray;
 PartitionData(int n):m_coiArrayCount(n),storage(n),m_coiArray(storage.data()) {}
 void addSubPixToCoverage(PartitionCell*);
 void doRectFill(Real,Real,Real,Real,Real);
 void hLineCircle(Int,Int,Int);
 void doCircleFill(Real,Real,Real);
 void doSmallFill(Real,Real,Real);
 static int calcMaxCoiForShape(GeometryType,Real,Real,Bool);
};
'''
    code = code.replace('BASETYPE\n', basetype.code())
    for signature in ['Real Sin(Real x)', 'Real Cos(Real x)']:
        code += function(trig, signature)
    for signature in ['inline void PartitionManager::worldToCell(',
                      'inline Int PartitionManager::worldToCellDist(',
                      'inline PartitionCell *PartitionManager::getCellAt(']:
        # The original owns a raw array; the harness owns contiguous vector storage.
        code += function(header, signature)
    for signature in ['void PartitionData::addSubPixToCoverage(',
                      'void PartitionData::doRectFill(',
                      'void PartitionData::hLineCircle(',
                      'void PartitionData::doCircleFill(',
                      'void PartitionData::doSmallFill(',
                      'Int PartitionData::calcMaxCoiForShape(']:
        code += function(partition, signature)
    for signature in ['Int PartitionManager::calcMinRadius(', 'void PartitionManager::calcRadiusVec(']:
        code += function(partition, signature)
    code += function(obj, 'inline Bool isPosDifferent(')
    code += function(obj, 'inline Bool isAngleDifferent(')
    code += r'''
int main(int argc, char**) {
 unsigned short control; asm volatile("fnstcw %0":"=m"(control));
 control &= ~(0x300|0xc00); asm volatile("fldcw %0"::"m"(control));
 if(argc>1) {
  // FASTER_GCO radius tables: per configuration, every radius bucket in order.
  float lx,ly,hx,hy,size; bool firstConfig=true; std::cout<<"[";
  while(std::cin>>lx>>ly>>hx>>hy>>size) {
   PartitionManager mgr(lx,ly,hx,hy,size); ThePartitionManager=&mgr; mgr.calcRadiusVec();
   if(!firstConfig)std::cout<<",";firstConfig=false;
   std::cout<<"{\"counts\":["<<mgr.m_cellCountX<<","<<mgr.m_cellCountY<<"],\"max_radius\":"<<mgr.m_maxGcoRadius<<",\"buckets\":[";
   for(size_t r=0;r<mgr.m_radiusVec.size();r++) {
    if(r)std::cout<<",";std::cout<<"[";
    for(size_t i=0;i<mgr.m_radiusVec[r].size();i++){if(i)std::cout<<",";std::cout<<mgr.m_radiusVec[r][i].x<<","<<mgr.m_radiusVec[r][i].y;}
    std::cout<<"]";
   }
   std::cout<<"],\"cell_dist\":[";
   const float dists[]={0.0f,1.0f,size,size*2.0f,size*2.5f,100.0f,150.0f,200.0f,320.0f,1000000.0f};
   for(int i=0;i<10;i++){if(i)std::cout<<",";std::cout<<mgr.worldToCellDist(dists[i]);}
   std::cout<<"]}";
  }
  std::cout<<"]\n"; return 0;
 }
 float lx,ly,hx,hy,size,x,y,z,angle,major,minor; int shape,small; bool first=true;
 std::cout << "[";
 while(std::cin>>lx>>ly>>hx>>hy>>size>>x>>y>>z>>angle>>shape>>small>>major>>minor) {
  PartitionManager mgr(lx,ly,hx,hy,size); ThePartitionManager=&mgr;
  int capacity=PartitionData::calcMaxCoiForShape((GeometryType)shape,major,minor,small);
  PartitionData pd(capacity);
  if(small) pd.doSmallFill(x,y,major);
  else if(shape==GEOMETRY_BOX) pd.doRectFill(x,y,major,minor,angle);
  else pd.doCircleFill(x,y,major);
  int cx,cy;mgr.worldToCell(x,y,&cx,&cy);
  Coord3D old={0,0,0},p={x,y,z};
  if(!first)std::cout<<",";first=false;
  std::cout<<"{\"capacity\":"<<capacity<<",\"center\":["<<cx<<","<<cy<<"],\"changed\":"
    <<((isPosDifferent(&old,&p)||isAngleDifferent(0,angle))?"true":"false")<<",\"cells\":[";
  for(int i=0;i<pd.m_coiInUseCount;i++) {
   if(i)std::cout<<",";auto cell=pd.m_coiArray[i].cell;
   std::cout<<"["<<cell->x<<","<<cell->y<<"]";
  }
  std::cout<<"]}";
 }
 std::cout<<"]\n";
}
'''
    build = ROOT/'target/reference/partition'
    build.mkdir(parents=True, exist_ok=True)
    (build/'oracle.cpp').write_text(code)
    flags = ['-std=c++20', '-O0', '-fwrapv', '-mfpmath=387', '-frounding-math', '-ffp-contract=off']
    subprocess.run(['c++', *flags, str(build/'oracle.cpp'), '-o', str(build/'oracle')], check=True)
    cases = []
    for lo, hi, size in [([0,0],[320,240],10), ([-50.25,12.5],[320,240],37),
                          ([0,0],[32,24],0), ([10,10],[10,9],10)]:
        for shape in range(3):
            for small in [False,True]:
                for major,minor in [(0,0),(1,1),(7,1),(5,8),(25,15),(80,45)]:
                    for x,y,angle in [(0,0,0),(-0.000001,10,0.25),(9.999999,10.000001,-0.75),
                                      (65.25,90.5,1.5707963705062866),(319.99997,239.99998,3.1415927410125732)]:
                        cases.append(dict(lo=lo,hi=hi,cell_size=size,position=[x,y,0],angle=angle,
                                          geometry=dict(shape=['Sphere','Cylinder','Box'][shape],small=small,major=major*(0.1 if size==0 else 1),minor=minor*(0.1 if size==0 else 1))))
    for axis in range(4):
        for value in [0,0.009999999776482582,0.010000000707805157,-0.010000000707805157,0.009,-0.011]:
            p=[0,0,0,0];p[axis]=value
            cases.append(dict(lo=[0,0],hi=[32,24],cell_size=10,position=p[:3],angle=p[3],
                              geometry=dict(shape='Cylinder',small=True,major=7,minor=1)))
    rows = []
    for c in cases:
        g=c['geometry']
        rows.append([*c['lo'],*c['hi'],c['cell_size'],*c['position'],c['angle'],
                     ['Sphere','Cylinder','Box'].index(g['shape']),int(g['small']),g['major'],g['minor']])
    values = json.loads(subprocess.check_output([str(build/'oracle')],
        input='\n'.join(' '.join(map(str,row)) for row in rows),text=True))
    configs = [[0,0,320,240,10], [-50.25,12.5,320,240,37], [0,0,32,24,0], [10,10,10,9,10], [0,0,2040,2700,40]]
    radius = json.loads(subprocess.check_output([str(build/'oracle'), 'radius'],
        input='\n'.join(' '.join(map(str,c)) for c in configs),text=True))
    return dict(evidence='source-derived whole original cell fills, COI allocation, coordinate and transform predicates and FASTER_GCO radius tables; synthetic initialization harness; not stock executable',
                flags=flags,source_sha256={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in paths},
                cases=[dict(**c,**v) for c,v in zip(cases,values,strict=True)],
                radius=[dict(lo=c[:2],hi=c[2:4],cell_size=c[4],**r) for c,r in zip(configs,radius,strict=True)])


if __name__ == '__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--check',action='store_true');args=parser.parse_args()
    result=generate()
    if args.check:
        if result != json.loads(OUT.read_text()): raise SystemExit('Partition source vectors differ')
        print(f"Partition source vectors match ({len(result['cases'])} cases).")
    else:
        OUT.write_text(json.dumps(result,indent=2)+'\n')
        print(f'Wrote {OUT.relative_to(ROOT)} ({len(result["cases"])} cases).')
