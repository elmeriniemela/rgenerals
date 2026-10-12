#!/usr/bin/env python3
"""Extracted AIGroup infantry-column arithmetic; synthetic objects, terrain and no-op occupancy."""
import argparse
import hashlib
import json
import random
import subprocess
from gameplay_terrain import ROOT, CODE, extract
import basetype
OUT=ROOT/'tools/reference/group_vectors.json'
SRC=CODE/'GameEngine/Source/GameLogic/AI/AIGroup.cpp'
ITER=CODE/'GameEngine/Source/GameLogic/Object/SimpleObjectIterator.cpp'
STUB=r'''
#include <algorithm>
#include <bit>
#include <cmath>
#include <cstdint>
#include <iostream>
#include <list>
#include <vector>
using IterOrderType=int;using Real=float;using Bool=bool;using Int=int;using Short=short;using CommandSourceType=int;using PathfindLayerEnum=int;using PlayerType=int;using LocomotorPriority=int;
const int PLAYER_COMPUTER=0,PLAYER_HUMAN=1,DISABLED_HELD=0,KINDOF_INFANTRY=0,KINDOF_MOB_NEXUS=1,LOCO_MOVES_BACK=0,LOCO_MOVES_MIDDLE=1,LOCO_MOVES_FRONT=2,LAYER_GROUND=0,PATH_DIAMETER_IN_CELLS=6;
const float PATHFIND_CELL_SIZE_F=10;
#define newInstance(T) new T
#define FALSE false
#define DEBUG_ASSERTCRASH(c,x)
#define DEBUG_LOG(x)
struct Coord3D {float x,y,z;};
struct Region3D {Coord3D lo{0,0,0},hi{1200,1200,0};bool isInRegionNoZ(const Coord3D*p){return p->x>=lo.x&&p->x<=hi.x&&p->y>=lo.y&&p->y<=hi.y;}};
float sqr(float v){return v*v;}
struct MemoryPoolObjectHolder {template<class T> void hold(T*){}};
struct PathNode {Coord3D p;PathNode* next=nullptr;const Coord3D*getPosition(){return &p;}PathNode*getNextOptimized(){return next;}};
struct Path {std::vector<PathNode> nodes;PathNode*getFirstNode(){return &nodes.front();}PathNode*getLastNode(){return &nodes.back();}void deleteInstance(){}};
struct Locomotor {int priority=1;int getMovePriority(){return priority;}};
struct Player {int getPlayerType(){return PLAYER_HUMAN;}};
struct AIUpdateInterface {Locomotor loco;int tmp=0,id=0;int getLocomotorSet(){return 0;}Locomotor*getCurLocomotor(){return &loco;}int getTmpValue(){return tmp;}void setTmpValue(int v){tmp=v;}void aiFollowPath(std::vector<Coord3D>*,void*,int);};
struct Object {Coord3D p;AIUpdateInterface ai;Player player;bool isDisabledByType(int){return false;}bool isKindOf(int k){return k==KINDOF_INFANTRY;}AIUpdateInterface*getAI(){return &ai;}AIUpdateInterface*getAIUpdateInterface(){return &ai;}const Coord3D*getPosition(){return &p;}Player*getControllingPlayer(){return &player;}};
struct SimpleObjectIterator {
 struct Clump {Clump*m_nextClump;Object*m_obj;float m_numeric;void deleteInstance(){delete this;}};
 using ClumpCompareProc=Real(*)(Clump*,Clump*);
 Clump*m_firstClump=nullptr,*m_curClump=nullptr;int m_clumpCount=0;
 void insert(Object*,Real=0);void sort(int);void makeEmpty();void reset();Object*nextWithNumeric(Real*);Object*next(){return nextWithNumeric(nullptr);}Object*first(){reset();return next();}
 static Real sortNearToFar(Clump*,Clump*);static Real sortFarToNear(Clump*,Clump*);
};
const int ITER_SORTED_NEAR_TO_FAR=0,ITER_SORTED_FAR_TO_NEAR=1;
SimpleObjectIterator::ClumpCompareProc theClumpCompareProcs[]={SimpleObjectIterator::sortNearToFar,SimpleObjectIterator::sortFarToNear};
struct Terrain {void getExtent(Region3D*e){*e=Region3D();}void getMaximumPathfindExtent(Region3D*e){getExtent(e);}int getLayerForDestination(const Coord3D*){return 0;}float getLayerHeight(float,float,int){return 0;}} terrain;
Terrain*TheTerrainLogic=&terrain;
struct Finder {void removeGoal(Object*){}void adjustDestination(Object*,int,Coord3D*,void*){}void updateGoal(Object*,Coord3D*,int){}} finder;
struct AiData {int m_minInfantryForGroup=3;} data;
struct AI {Finder*pathfinder(){return &finder;}AiData*getAiData(){return &data;}} ai;
AI*TheAI=&ai;
struct AIGroup {Path*m_groundPath;std::list<Object*>m_memberList;bool getCenter(Coord3D* p){*p={0,0,0};for(auto o:m_memberList){p->x+=o->p.x;p->y+=o->p.y;p->z+=o->p.z;}p->x/=m_memberList.size();p->y/=m_memberList.size();p->z/=m_memberList.size();return true;}Bool friend_moveInfantryToPos(const Coord3D*,CommandSourceType);};
bool firstOutput;
void AIUpdateInterface::aiFollowPath(std::vector<Coord3D>*p,void*,int){if(!firstOutput)std::cout<<",";firstOutput=false;std::cout<<"{\"id\":"<<id<<",\"tmp\":"<<tmp<<",\"path_bits\":[";bool first=true;for(auto v:*p){if(!first)std::cout<<",";first=false;std::cout<<"["<<std::bit_cast<uint32_t>(v.x)<<","<<std::bit_cast<uint32_t>(v.y)<<","<<std::bit_cast<uint32_t>(v.z)<<"]";}std::cout<<"]}";}
'''
DRIVER=r'''
int main(){unsigned short cw;asm volatile("fnstcw %0":"=m"(cw));cw&=~(0x300|0xc00);asm volatile("fldcw %0"::"m"(cw));
int n,k;bool first=true;std::cout<<"[";while(std::cin>>n>>k){std::vector<Object> objs(n);Path path;path.nodes.resize(k);Coord3D dest;std::cin>>dest.x>>dest.y>>dest.z;
for(int i=0;i<n;i++){auto&o=objs[i];o.ai.id=i+1;std::cin>>o.p.x>>o.p.y>>o.p.z>>o.ai.loco.priority;}
for(int i=0;i<k;i++){std::cin>>path.nodes[i].p.x>>path.nodes[i].p.y>>path.nodes[i].p.z;if(i+1<k)path.nodes[i].next=&path.nodes[i+1];}
AIGroup group;group.m_groundPath=&path;for(auto&o:objs)group.m_memberList.push_back(&o);
if(!first)std::cout<<",";first=false;std::cout<<"{\"orders\":[";firstOutput=true;bool ok=group.friend_moveInfantryToPos(&dest,0);std::cout<<"],\"columns\":"<<(ok?"true":"false")<<"}";
}std::cout<<"]\n";}
'''
def generate():
    source=SRC.read_text();iterator=ITER.read_text();base=basetype.PATH.read_text(encoding='latin1')
    code=STUB.replace('struct Coord3D',extract(base,'struct Coord2D')+';\nstruct Coord3D',1)
    for sig in ['void SimpleObjectIterator::insert(', 'void SimpleObjectIterator::reset(', 'void SimpleObjectIterator::makeEmpty(', 'void SimpleObjectIterator::sort(', 'Object *SimpleObjectIterator::nextWithNumeric(', 'Real SimpleObjectIterator::sortNearToFar(', 'Real SimpleObjectIterator::sortFarToNear(']:
        code+=extract(iterator,sig)+'\n'
    code+=extract(source,'static void clampToMap(')+'\n'+extract(source,'Bool AIGroup::friend_moveInfantryToPos(')+'\n'+DRIVER
    build=ROOT/'target/reference/group';build.mkdir(parents=True,exist_ok=True);(build/'oracle.cpp').write_text(code)
    flags=['-std=c++20','-O0','-mfpmath=387','-frounding-math','-ffp-contract=off','-fwrapv','-w']
    subprocess.run(['c++',*flags,str(build/'oracle.cpp'),'-o',str(build/'oracle')],check=True)
    paths=[[[100,100,0],[800,100,0]],[[100,100,0],[200,100,0],[200,300,0],[600,400,0],[900,900,0]],[[100,100,0],[140,100,0]],[[1150,1100,0],[1100,800,0],[700,600,0],[200,100,0]]]
    rng=random.Random(710);cases=[]
    for path in paths:
        for count in [1,2,3,6,15,16,25]:
            for variant in range(3):
                units=[]
                for i in range(count):
                    base=path[-1] if variant==2 and i==0 else path[0]
                    units.append(dict(position=[base[0]+(0 if variant==0 else rng.randrange(-90,90)),base[1]+(i%5)*20,0],priority=1 if variant==0 else rng.randrange(3)))
                cases.append(dict(units=units,path=path,destination=path[-1]))
    rows=[]
    for c in cases:
        row=[len(c['units']),len(c['path']),*c['destination']]
        for u in c['units']:row += [*u['position'],u['priority']]
        for p in c['path']:row += p
        rows.append(' '.join(map(str,row)))
    results=json.loads(subprocess.check_output([str(build/'oracle')],input='\n'.join(rows),text=True))
    return dict(evidence='source-derived synthetic: whole original friend_moveInfantryToPos and iterator sort; flat terrain, no-op goal adjustment; not stock-executable verified',flags=flags,source_sha256={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in [SRC,ITER,basetype.PATH]},cases=[dict(**c,expected=e) for c,e in zip(cases,results,strict=True)])
if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--check',action='store_true');args=parser.parse_args();result=generate()
    if args.check:
        if result!=json.loads(OUT.read_text()):raise SystemExit('Group vectors differ')
        print(f"Group source vectors match ({len(result['cases'])} cases).")
    else:OUT.write_text(json.dumps(result)+'\n');print(f'Wrote {OUT.relative_to(ROOT)}')
