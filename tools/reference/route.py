#!/usr/bin/env python3
"""Source-derived ground route search: original zones, hierarchical pass, A*, path build/optimize."""
import argparse
import hashlib
import json
import random
import subprocess
import gameplay_terrain as terrain
import pathfinding

ROOT = terrain.ROOT
CODE = terrain.CODE
OUT = ROOT / 'tools/reference/route_vectors.json'
INCLUDE = ROOT / 'target/reference/route/include'

# Engine types the extracted functions touch. Objects are synthetic query inputs;
# no other units, obstacles, bridges or walls exist in these maps.
STUBS = r'''
#define private public
#define protected public
#define __fastcall
#define MSGNEW(x) new
#define newInstance(T) new T
#define MEMORY_POOL_GLUE_WITH_USERLOOKUP_CREATE(a,b) public: virtual ~a();
#define DEBUG_LOG(x)
#define DEBUG_CRASH(x)
#define DEBUG_ASSERTCRASH(c,x)
#define REAL_TO_INT(x) ((int)truncf(x))
#define IABS(x) std::abs(x)
using UnsignedInt=unsigned; using UnsignedShort=unsigned short; using Short=short;
typedef int ObjectID; const ObjectID INVALID_ID=0;
struct Coord2D {float x,y; float length() const {return (float)sqrt(x*x+y*y);}};
inline float sqr(float x){return x*x;}
const float HUGE_DIST=1000000.0f;
class Xfer; class Bridge; class Weapon; class Locomotor; class PathfindCell; class Object;
class Snapshot {public: virtual ~Snapshot(){} protected: virtual void crc(Xfer*)=0; virtual void xfer(Xfer*)=0; virtual void loadPostProcess()=0;};
class MemoryPoolObject {public: virtual ~MemoryPoolObject(){} void deleteInstance(){delete this;}};
struct GameLogic {Object* findObjectByID(ObjectID){return nullptr;} unsigned getFrame(){return 0;} Object* getFirstObject(){return nullptr;}};
GameLogic gameLogic; GameLogic* TheGameLogic=&gameLogic;
struct LocomotorSet {int surfaces; bool downhill;
 LocomotorSurfaceTypeMask getValidSurfaces() const {return surfaces;} Bool isDownhillOnly() const {return downhill;}};
'''

OBJECTS = r'''
enum KindOfType {KINDOF_INFANTRY,KINDOF_DOZER,KINDOF_VEHICLE};
enum Relationship {ENEMIES,NEUTRAL,ALLIES};
enum PlayerType {PLAYER_HUMAN,PLAYER_COMPUTER};
enum {TEST_CRUSH_OR_SQUISH=0};
enum {AI_DEBUG_PATHS=1};
struct GlobalData {int m_debugAI=0;}; GlobalData globalData; GlobalData* TheGlobalData=&globalData;
struct Player {PlayerType type; PlayerType getPlayerType() const {return type;}};
struct GeometryInfo {float radius; float getBoundingCircleRadius() const {return radius;}};
struct AIUpdateInterface {ObjectID ignored=INVALID_ID; bool pathThrough=false;
 ObjectID getIgnoredObstacleID() const {return ignored;} bool canPathThroughUnits() const {return pathThrough;}
 bool isAircraftThatAdjustsDestination() const {return false;}};
struct Object {ObjectID id; mutable Player player; GeometryInfo geometry; int crusher; unsigned kinds; mutable AIUpdateInterface ai;
 Player* getControllingPlayer() const {return &player;} int getCrusherLevel() const {return crusher;}
 PathfindLayerEnum getLayer() const {return LAYER_GROUND;}
 AIUpdateInterface* getAIUpdateInterface() const {return &ai;} AIUpdateInterface* getAI() const {return &ai;}
 ObjectID getID() const {return id;} bool isKindOf(KindOfType k) const {return kinds>>k&1;}
 const GeometryInfo& getGeometryInfo() const {return geometry;}
 Relationship getRelationship(const Object*) const {std::abort();}
 bool canCrushOrSquish(Object*,int) const {std::abort();} Object* getNextObject(){return nullptr;}};
struct AIData {float m_wallHeight=0;};
struct AI {AIData data; Pathfinder* finder; AIData* getAiData(){return &data;} Pathfinder* pathfinder(){return finder;}};
AI ai; AI* TheAI=&ai;
static int frameToShowObstacles;
'''

PATH_SIGS = [
    'void PathNode::setNextOptimized(', 'PathNode *PathNode::prependToList(',
    'Path::Path(', 'Path::~Path(', 'void Path::prependNode(', 'void Path::optimize(',
]
CELL_SIGS = [
    'void PathfindCellInfo::allocateCellInfos(', 'void PathfindCellInfo::releaseCellInfos(',
    'PathfindCellInfo *PathfindCellInfo::getACellInfo(', 'void PathfindCellInfo::releaseACellInfo(',
    'PathfindCell::PathfindCell(', 'PathfindCell::~PathfindCell(', 'void PathfindCell::reset(',
    'Bool PathfindCell::startPathfind(', 'void PathfindCell::setParentCell(',
    'void PathfindCell::setParentCellHierarchical(', 'void PathfindCell::clearParentCell(',
    'Bool PathfindCell::allocateInfo(', 'void PathfindCell::releaseInfo(', 'void PathfindCell::setType(',
    'PathfindCell *PathfindCell::putOnSortedOpenList(', 'PathfindCell *PathfindCell::removeFromOpenList(',
    'Int PathfindCell::releaseOpenList(', 'Int PathfindCell::releaseClosedList(',
    'PathfindCell *PathfindCell::putOnClosedList(', 'PathfindCell *PathfindCell::removeFromClosedList(',
    'UnsignedInt PathfindCell::costToGoal(', 'UnsignedInt PathfindCell::costToHierGoal(',
    'UnsignedInt PathfindCell::costSoFar(',
]
ZONE_SIGS = [
    'inline Bool waterGround(', 'inline Bool groundRubble(', 'inline Bool terrain(',
    'inline Bool crusherGround(', 'inline Bool groundCliff(', 'static void __fastcall resolveBlockZones(',
    'static void __fastcall resolveZones(', 'static void flattenZones(', 'inline void applyZone(',
    'inline void applyBlockZone(', 'ZoneBlock::ZoneBlock(', 'ZoneBlock::~ZoneBlock(',
    'void ZoneBlock::freeZones(', 'void ZoneBlock::blockCalculateZones(',
    'zoneStorageType ZoneBlock::getEffectiveZone(', 'void ZoneBlock::allocateZones(',
    'PathfindZoneManager::PathfindZoneManager(', 'PathfindZoneManager::~PathfindZoneManager(',
    'void PathfindZoneManager::freeZones(', 'void PathfindZoneManager::freeBlocks(',
    'void PathfindZoneManager::allocateZones(', 'void PathfindZoneManager::allocateBlocks(',
    'void PathfindZoneManager::reset(', 'void PathfindZoneManager::calculateZones(',
    'void PathfindZoneManager::clearPassableFlags(', 'void PathfindZoneManager::setAllPassable(',
    'void PathfindZoneManager::setPassable(', 'Bool PathfindZoneManager::isPassable(',
    'void PathfindZoneManager::setBridge(', 'Bool PathfindZoneManager::interactsWithBridge(',
    'zoneStorageType PathfindZoneManager::getBlockZone(',
    'zoneStorageType PathfindZoneManager::getEffectiveTerrainZone(',
    'zoneStorageType PathfindZoneManager::getEffectiveZone(',
    'PathfindLayer::PathfindLayer(', 'PathfindLayer::~PathfindLayer(', 'void PathfindLayer::reset(',
    'Bool PathfindLayer::isUnused(', 'void PathfindLayer::applyZone(', 'PathfindCell *PathfindLayer::getCell(',
]
FINDER_SIGS = [
    'Pathfinder::Pathfinder(', 'Pathfinder::~Pathfinder(', 'void Pathfinder::reset(',
    'void Pathfinder::classifyMapCell(', 'void Pathfinder::newMap(', 'void Pathfinder::classifyMap(',
    '/*static*/ LocomotorSurfaceTypeMask Pathfinder::validLocomotorSurfacesForCellType(',
    'void Pathfinder::cleanOpenAndClosedLists(', 'Bool Pathfinder::validMovementPosition( Bool isCrusher, LocomotorSurfaceTypeMask',
    'Bool Pathfinder::checkDestination(', 'Bool Pathfinder::checkForMovement(',
    'void Pathfinder::checkChangeLayers(', '/*static*/ Int Pathfinder::examineCellsCallback(',
    'Int Pathfinder::examineNeighboringCells(', 'Path *Pathfinder::findPath(', 'Path *Pathfinder::internalFindPath(',
    'Path *Pathfinder::buildHierachicalPath(', 'void Pathfinder::processHierarchicalCell(',
    'Path *Pathfinder::findHierarchicalPath(', 'Path *Pathfinder::internal_findHierarchicalPath(',
    'Bool Pathfinder::clientSafeQuickDoesPathExist(', 'void Pathfinder::clip(',
    'void Pathfinder::adjustCoordToCell(', 'Path *Pathfinder::buildActualPath(', 'void Pathfinder::prependCells(',
    'Int Pathfinder::iterateCellsAlongLine( const Coord3D&', 'Int Pathfinder::iterateCellsAlongLine( const ICoord2D',
    '/*static*/ Int Pathfinder::linePassableCallback(', 'Bool Pathfinder::isLinePassable(',
    'void Pathfinder::getRadiusAndCenter(',
]

DRIVER = r'''
Path* Pathfinder::findClosestPath(Object*,const LocomotorSet&,const Coord3D*,Coord3D*,Bool,Real,Bool){std::abort();}
Path* Pathfinder::findAttackPath(const Object*,const LocomotorSet&,const Coord3D*,const Object*,const Coord3D*,const Weapon*){std::abort();}
Path* Pathfinder::findSafePath(const Object*,const LocomotorSet&,const Coord3D*,const Coord3D*,const Coord3D*,Real){std::abort();}
Path* Pathfinder::patchPath(const Object*,const LocomotorSet&,Path*,Bool){std::abort();}
void Pathfinder::crc(Xfer*){std::abort();} void Pathfinder::xfer(Xfer*){std::abort();} void Pathfinder::loadPostProcess(){std::abort();}
void Path::crc(Xfer*){std::abort();} void Path::xfer(Xfer*){std::abort();} void Path::loadPostProcess(){std::abort();}
void Pathfinder::classifyObjectFootprint(Object*,Bool){std::abort();}
void Pathfinder::debugShowSearch(Bool){}
void PathfindLayer::classifyCells(){std::abort();} void PathfindLayer::classifyWallCells(ObjectID*,Int){std::abort();}
Bool PathfindLayer::init(Bridge*,PathfindLayerEnum){std::abort();}
void PathfindLayer::allocateCells(const IRegion2D*){std::abort();}
void PathfindLayer::allocateCellsForWallLayer(const IRegion2D*,ObjectID*,Int){std::abort();}
PathNode::PathNode():m_nextOpti(0),m_next(0),m_prev(0),m_nextOptiDist2D(0),m_canOptimize(false),m_id(-1)
 {m_nextOptiDirNorm2D.x=0;m_nextOptiDirNorm2D.y=0;m_pos={0,0,0};m_layer=LAYER_INVALID;}
PathNode::~PathNode(){}
unsigned bits(float x){return std::bit_cast<unsigned>(x);}
int freeInfos(){int n=0;for(PathfindCellInfo* i=PathfindCellInfo::s_firstFree;i;i=i->m_pathParent)n++;return n;}
int main(){
 unsigned short cw;asm volatile("fnstcw %0":"=m"(cw));cw &= ~(0x300|0xc00);asm volatile("fldcw %0"::"m"(cw));
 TerrainVisual visual;TheTerrainVisual=&visual;
 int count;std::cin>>count;std::cout<<"[";
 for(int c=0;c<count;c++){
  WorldHeightMap m;visual.map=&m;TerrainLogic t;int nb,active;std::cin>>m.width>>m.height>>m.border>>nb>>active;
  m.m_width=m.width;m.m_height=m.height;m.m_flipStateWidth=(m.width+7)/8;
  for(int i=0;i<nb;i++){Boundary b;std::cin>>b.x>>b.y;t.m_boundaries.push_back(b);}
  m.samples.resize(m.width*m.height);m.cliff.resize(m.m_flipStateWidth*m.height);
  for(auto& v:m.samples){int b;std::cin>>b;v=b;}for(auto& v:m.cliff){int b;std::cin>>b;v=b;}
  m.m_cellCliffState=m.cliff.data();
  BaseHeightMapRenderObjClass obj{&m,*std::max_element(m.samples.begin(),m.samples.end())*MAP_HEIGHT_SCALE};TheTerrainRenderObject=&obj;
  t.m_activeBoundary=active;t.m_mapDX=m.width;t.m_mapDY=m.height;
  t.m_mapMinZ=*std::min_element(m.samples.begin(),m.samples.end())*MAP_HEIGHT_SCALE;t.m_mapMaxZ=obj.maximum;
  TheTerrainLogic=&t;
  int np;std::cin>>np;std::vector<PolygonTrigger> polygons(np);
  for(int i=0;i<np;i++){auto& p=polygons[i];std::cin>>p.id>>p.m_numPoints;p.m_points.resize(p.m_numPoints);
   for(auto& q:p.m_points)std::cin>>q.x>>q.y>>q.z;p.next=i+1<np?&polygons[i+1]:nullptr;}
  PolygonTrigger::first=np?&polygons[0]:nullptr;
  // The engine's pool allocator hands out zeroed memory; the ctor leaves m_blockOfMapCells unset.
  Pathfinder* finder=new(calloc(1,sizeof(Pathfinder))) Pathfinder;TheAI->finder=finder;finder->newMap();
  // processPathfindQueue's per-frame logical extent, without queued requests.
  Region3D terrainExtent;TheTerrainLogic->getExtent(&terrainExtent);IRegion2D bounds;
  bounds.lo.x=REAL_TO_INT_FLOOR(terrainExtent.lo.x/PATHFIND_CELL_SIZE_F);bounds.hi.x=REAL_TO_INT_FLOOR(terrainExtent.hi.x/PATHFIND_CELL_SIZE_F);
  bounds.lo.y=REAL_TO_INT_FLOOR(terrainExtent.lo.y/PATHFIND_CELL_SIZE_F);bounds.hi.y=REAL_TO_INT_FLOOR(terrainExtent.hi.y/PATHFIND_CELL_SIZE_F);
  bounds.hi.x--;bounds.hi.y--;finder->m_logicalExtent=bounds;
  auto& zm=finder->m_zoneManager;
  if(c)std::cout<<",";std::cout<<"{\"max_zone\":"<<zm.m_maxZone<<",\"cells\":[";
  for(int x=0;x<=finder->m_extent.hi.x;x++)for(int y=0;y<=finder->m_extent.hi.y;y++){
   PathfindCell& cell=finder->m_map[x][y];if(x||y)std::cout<<",";
   std::cout<<"["<<int(cell.getType())+(cell.getPinched()?16:0)<<","<<cell.getZone()<<"]";}
  std::cout<<"],\"zones\":[";
  for(int i=0;i<zm.m_maxZone;i++){if(i)std::cout<<",";std::cout<<"["<<zm.m_groundCliffZones[i]<<","<<zm.m_groundWaterZones[i]<<","
   <<zm.m_groundRubbleZones[i]<<","<<zm.m_terrainZones[i]<<","<<zm.m_crusherZones[i]<<","<<zm.m_hierarchicalZones[i]<<"]";}
  std::cout<<"],\"blocks\":[";
  for(int x=0;x<zm.m_zoneBlockExtent.x;x++)for(int y=0;y<zm.m_zoneBlockExtent.y;y++){
   ZoneBlock& b=zm.m_zoneBlocks[x][y];if(x||y)std::cout<<",";std::cout<<"["<<b.m_firstZone<<","<<b.m_numZones;
   for(int i=0;i<(b.m_numZones>1?b.m_numZones:0);i++)std::cout<<",["<<b.m_groundCliffZones[i]<<","<<b.m_groundWaterZones[i]<<","<<b.m_groundRubbleZones[i]<<","<<b.m_crusherZones[i]<<"]";
   std::cout<<"]";}
  int nq;std::cin>>nq;std::cout<<"],\"queries\":[";
  for(int q=0;q<nq;q++){
   int hasObj,surfaces,downhill,crusher,human,kinds,id;float radius;Coord3D from,to;
   std::cin>>hasObj>>id>>radius>>crusher>>human>>kinds>>surfaces>>downhill>>from.x>>from.y>>from.z>>to.x>>to.y>>to.z;
   Object o{id,{human?PLAYER_HUMAN:PLAYER_COMPUTER},{radius},crusher,(unsigned)kinds,{}};LocomotorSet loco{surfaces,downhill!=0};
   Bool exists=finder->clientSafeQuickDoesPathExist(loco,&from,&to);
   Path* path=finder->findPath(hasObj?&o:nullptr,loco,&from,&to);
   if(q)std::cout<<",";std::cout<<"{\"exists\":"<<exists<<",\"passable\":[";
   for(int x=0;x<zm.m_zoneBlockExtent.x;x++)for(int y=0;y<zm.m_zoneBlockExtent.y;y++){if(x||y)std::cout<<",";std::cout<<zm.m_zoneBlocks[x][y].isPassable();}
   std::cout<<"],\"free\":"<<freeInfos()<<",\"cumulative\":"<<finder->m_cumulativeCellsAllocated<<",\"path\":";
   if(!path){std::cout<<"null}";continue;}
   std::vector<PathNode*> nodes;for(PathNode* n=path->getFirstNode();n;n=n->getNext())nodes.push_back(n);
   std::cout<<"{\"optimized\":"<<path->m_isOptimized<<",\"blocked\":"<<path->m_blockedByAlly<<",\"tail\":"<<(path->getLastNode()==nodes.back())<<",\"nodes\":[";
   for(size_t i=0;i<nodes.size();i++){PathNode* n=nodes[i];if(i)std::cout<<",";
    int next=-1;for(size_t j=0;j<nodes.size();j++)if(nodes[j]==n->m_nextOpti)next=j;
    std::cout<<"["<<bits(n->m_pos.x)<<","<<bits(n->m_pos.y)<<","<<bits(n->m_pos.z)<<","<<n->m_layer<<","<<n->m_canOptimize<<","<<next
     <<","<<bits(n->m_nextOptiDist2D)<<","<<bits(n->m_nextOptiDirNorm2D.x)<<","<<bits(n->m_nextOptiDirNorm2D.y)<<"]";}
   std::cout<<"]}}";path->deleteInstance();
  }
  std::cout<<"]}";finder->~Pathfinder();free(finder);
 }std::cout<<"]";
}
'''


def build():
    code, paths, ai, cell_enum, surface_enum, _ = pathfinding.harness()
    header_path = CODE/'GameEngine/Include/GameLogic/AIPathfind.h'
    game_type_path = CODE/'GameEngine/Include/Common/GameType.h'
    clip_path = CODE/'GameEngine/Source/GameClient/Line2D.cpp'
    paths += [header_path, game_type_path, clip_path]
    game_type, clip = game_type_path.read_text(), clip_path.read_text()
    early = terrain.extract(game_type, 'enum PathfindLayerEnum') + ';\n'
    code = code.replace('struct TerrainLogic:W3DTerrainLogic {', early + '''struct TerrainLogic:W3DTerrainLogic {
 PathfindLayerEnum getLayerForDestination(const Coord3D*){return LAYER_GROUND;} // no bridges/walls
 float getLayerHeight(float x,float y,PathfindLayerEnum){return getGroundHeight(x,y);}''')
    code = code.replace('struct Coord3D {float x,y,z;};', 'struct Coord3D {float x,y,z; void zero(){x=y=z=0;}};')
    code = code.replace('#include <vector>', '#include <vector>\n#include <cstring>')
    code += surface_enum + ';\nusing LocomotorSurfaceTypeMask=int; const int NO_SURFACES=0;\n'
    code += 'using UnsignedByte=unsigned char;\n' + STUBS
    for name in ['Common/GameType.h', 'Common/GameMemory.h', 'Common/Snapshot.h',
                 'GameLogic/LocomotorSet.h', 'GameLogic/GameLogic.h']:
        (INCLUDE/name).parent.mkdir(parents=True, exist_ok=True)
        (INCLUDE/name).write_text('')
    code += '#include "GameLogic/AIPathfind.h"\n'
    code += r'''
#define CLIP_LEFT 0x01
#define CLIP_RIGHT 0x02
#define CLIP_BOTTOM 0x04
#define CLIP_TOP 0x08
'''
    code += terrain.extract(clip, 'Bool ClipLine2D(') + '\n' + OBJECTS
    ai = ai.replace('register ', '').replace('static warn = true;', 'static int warn = true;')
    code += terrain.extract(ai, 'static inline Bool IS_IMPASSABLE(') + '\n'
    code += terrain.extract(ai, 'struct TCheckMovementInfo') + ';\n'
    for line in ['enum { PATHFIND_CELLS_PER_FRAME=5000};', 'enum {CELL_INFOS_TO_ALLOCATE = 30000};',
                 'PathfindCellInfo *PathfindCellInfo::s_infoArray = NULL;',
                 'PathfindCellInfo *PathfindCellInfo::s_firstFree = NULL;',
                 'const Int COST_ORTHOGONAL = 10;', 'const Int COST_DIAGONAL = 14;']:
        assert line in ai, line
        code += line + '\n'
    code += terrain.extract(ai, 'struct ExamineCellsStruct') + ';\n'
    code += terrain.extract(ai, 'struct LinePassableStruct') + ';\n'
    for sig in PATH_SIGS + CELL_SIGS + ZONE_SIGS + FINDER_SIGS:
        body = terrain.extract(ai, sig)
        if sig == 'Path *Pathfinder::internalFindPath(':
            body = body.replace('return false;', 'return NULL; // MSVC accepted false as a null Path*')
        code += body + '\n'
    code += DRIVER
    directory = ROOT/'target/reference/route'
    (directory/'oracle.cpp').write_text(code)
    flags = ['-std=c++20', '-O0', '-mfpmath=387', '-frounding-math', '-ffp-contract=off', '-fwrapv',
             '-fpermissive', '-w']
    subprocess.run(['c++', *flags, '-I', str(INCLUDE), '-I', str(CODE/'GameEngine/Include'), str(directory/'oracle.cpp'), '-o', str(directory/'oracle')], check=True)
    return paths, flags


def request(cases):
    # Reuse the map encoding; drop its case count and empty water-sample list.
    lines = [pathfinding.request([c['map']]).split('\n', 1)[1].rstrip('\n').rsplit('\n', 1)[0] for c in cases]
    out = [str(len(cases))]
    for c, head in zip(cases, lines):
        out.append(head)
        out.append(str(len(c['queries'])))
        for q in c['queries']:
            o = q['object']
            out.append(' '.join(map(str, [int(o is not None), *(o and [o['id'], o['radius'], o['crusher'], int(o['human']), o['kinds']] or [0, 0, 0, 1, 0]),
                                          q['surfaces'], int(q['downhill']), *q['from'], *q['to']])))
    return '\n'.join(out) + '\n'


def evaluate(cases):
    return json.loads(subprocess.check_output([str(ROOT/'target/reference/route/oracle')], input=request(cases), text=True))


def maze(rng, w, h, b, mode):
    """Synthetic heightmaps: walls of cliff bits, ridges and water basins."""
    heights = [40] * (w * h)
    cliffs = [0] * (((w + 7) // 8) * h)
    def cliff(x, y):
        cliffs[y * ((w + 7) // 8) + x // 8] |= 1 << (x % 8)
    if mode == 'walls':
        for x in range(8, w - 8, 12):
            gap = rng.randrange(4, h - 6)
            for y in range(h):
                if not gap <= y < gap + 3:
                    cliff(x, y)
    elif mode == 'islands':
        heights = [10 + (abs(x - w // 2) + abs(y - h // 2) < w // 4) * 60 + rng.randrange(3) for y in range(h) for x in range(w)]
    elif mode == 'noise':
        for y in range(h):
            for x in range(w):
                if rng.random() < 0.04:
                    cliff(x, y)
        heights = [rng.randrange(30, 50) for _ in range(w * h)]
    return heights, cliffs


def generate():
    paths, flags = build()
    rng = random.Random(9021)
    cases = []
    water = [dict(id=11, points=[[0, 0, 30], [900, 0, 30], [900, 900, 30], [0, 900, 30]]),
             dict(id=12, points=[[200, 150, 45], [330, 160, 45], [300, 330, 45], [180, 290, 45]])]
    infantry = dict(id=7, radius=3.0, crusher=0, human=True, kinds=1)
    vehicle = dict(id=8, radius=9.0, crusher=1, human=True, kinds=4)
    big = dict(id=9, radius=25.0, crusher=2, human=False, kinds=4)
    for w, h, b, mode in [(36, 30, 2, 'flat'), (52, 44, 3, 'walls'), (60, 60, 4, 'islands'), (48, 40, 2, 'noise'), (70, 66, 3, 'walls')]:
        heights, cliffs = maze(rng, w, h, b, mode)
        polygons = water if mode == 'islands' else water[1:] if mode == 'noise' else []
        m = dict(width=w, height=h, border=b, boundaries=[[w - 2 * b - 4, h - 2 * b - 4], [w - 2 * b, h - 2 * b]],
                 active_boundary=0, heights=heights, cliff=cliffs, polygons=polygons, points=[])
        span = [(w - 2 * b) * 10, (h - 2 * b) * 10]
        queries = []
        fixed = [[15, 15, 0], [span[0] - 15, span[1] - 15, 0], [0, 0, 0], [5, 5, 0], [span[0] / 2, span[1] / 2, 0],
                 [-30, 40, 0], [span[0] + 40, 20, 0], [span[0] - 1, span[1] - 1, 0], [25.0, 125.0, 0]]
        for i in range(len(fixed)):
            for j in range(len(fixed)):
                if i != j:
                    queries.append(dict(object=infantry, surfaces=1 | 16, downhill=False, **{'from': fixed[i]}, to=fixed[j]))
        for _ in range(160):
            o = rng.choice([infantry, vehicle, big])  # findPath dereferences obj on blocked neighbors
            surfaces = rng.choice([1, 1 | 16, 1 | 4, 1 | 2, 2, 4, 8, 1 | 2 | 4])
            p = [[round(rng.uniform(-20, span[k] + 20), rng.choice([0, 1, 3])) for k in range(2)] + [0] for _ in range(2)]
            queries.append(dict(object=o, surfaces=surfaces, downhill=rng.random() < 0.1, **{'from': p[0]}, to=p[1]))
        cases.append(dict(map=m, queries=queries))
    values = evaluate(cases)
    return dict(evidence='source-derived original zones, hierarchical pass, A* findPath, buildActualPath and Path::optimize; '
                'synthetic maps; single moving object with no occupancy, obstacles, bridges or walls; no stock executable',
                source_sha256={str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}, flags=flags,
                cases=[dict(inputs=c, expected=v) for c, v in zip(cases, values, strict=True)])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(); parser.add_argument('--check', action='store_true'); args = parser.parse_args()
    result = generate()
    if args.check:
        if result != json.loads(OUT.read_text()): raise SystemExit('Route source vectors differ')
        print(f"Route vectors match ({len(result['cases'])} maps, {sum(len(c['inputs']['queries']) for c in result['cases'])} queries).")
    else:
        OUT.write_text(json.dumps(result) + '\n'); print(f'Wrote {OUT.relative_to(ROOT)}')
