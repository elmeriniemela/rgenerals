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
#define CRCDEBUG_LOG(x)
#define DUMPCOORD3D(x)
#define DEBUG_CRASH(x)
#define DEBUG_ASSERTCRASH(c,x)
#define REAL_TO_INT(x) ((int)truncf(x))
// Trig.cpp defines DEFAULT_TRIG: the CRT single-precision functions.
inline float Cos(float x){return cosf(x);} inline float Sin(float x){return sinf(x);}
using UnsignedInt=unsigned; using UnsignedShort=unsigned short; using Short=short;
typedef int ObjectID; const ObjectID INVALID_ID=0;
struct Coord2D {float x,y; float length() const {return (float)sqrt(x*x+y*y);}};
inline float sqr(float x){return x*x;}
const float HUGE_DIST=1000000.0f;
class Xfer; class Bridge; class Weapon; class Locomotor; class PathfindCell; class Object;
class Snapshot {public: virtual ~Snapshot(){} protected: virtual void crc(Xfer*)=0; virtual void xfer(Xfer*)=0; virtual void loadPostProcess()=0;};
class MemoryPoolObject {public: virtual ~MemoryPoolObject(){} void deleteInstance(){delete this;}};
unsigned frameNow=0;
struct GameLogic {Object* findObjectByID(ObjectID); unsigned getFrame(){return frameNow;} Object* getFirstObject(){return nullptr;}};
extern GameLogic* TheGameLogic;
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
enum GeometryType {GEOMETRY_SPHERE,GEOMETRY_CYLINDER,GEOMETRY_BOX};
struct GeometryInfo {float radius; float height=12.0f; int type=GEOMETRY_CYLINDER; float minor=0; bool small=false;
 float getBoundingCircleRadius() const {return radius;}
 GeometryType getGeomType() const {return GeometryType(type);} float getMajorRadius() const {return radius;}
 float getMinorRadius() const {return minor;} bool getIsSmall() const {return small;}
 // Cylinder subset of GeometryInfo (Geometry.cpp getMaxHeightAbovePosition/getZDeltaToCenterPosition).
 float getMaxHeightAbovePosition() const {return height;}
 void getCenterPosition(const Coord3D& pos, Coord3D& center) const {center=pos; center.z+=height*0.5f;}};
struct AIUpdateInterface {ObjectID ignored=INVALID_ID; bool pathThrough=false;
 ICoord2D m_pathfindGoalCell{-1,-1},m_pathfindCurCell{-1,-1};
 ObjectID getIgnoredObstacleID() const {return ignored;} bool canPathThroughUnits() const {return pathThrough;}
 bool isAircraftThatAdjustsDestination() const {return false;} bool isDoingGroundMovement() const {return true;} bool isIdle() const {return true;}
 void setCurPathfindCell(const ICoord2D &cell) {m_pathfindCurCell = cell;}
 void setPathfindGoalCell(const ICoord2D &cell) {m_pathfindGoalCell = cell;}
 const ICoord2D *getCurPathfindCell(void) const {return &m_pathfindCurCell;}
 const ICoord2D *getPathfindGoalCell(void) const {return &m_pathfindGoalCell;}};
enum {KINDOF_IMMOBILE_=30,KINDOF_PROJECTILE=31,KINDOF_AIRCRAFT=29,KINDOF_PRODUCED_AT_HELIPAD=28,KINDOF_BRIDGE=27,KINDOF_ATTACK_NEEDS_LINE_OF_SIGHT=3,
 KINDOF_STRUCTURE=4,KINDOF_CAN_SEE_THROUGH_STRUCTURE=5,KINDOF_MINE=20,KINDOF_BRIDGE_TOWER=21,KINDOF_BLAST_CRATER=22,KINDOF_WALK_ON_TOP_OF_WALL=23,KINDOF_DEFENSIVE_WALL=24,KINDOF_FS_AIRFIELD=26,KINDOF_HARVESTER=25};
enum BodyDamageType {BODY_PRISTINE,BODY_RUBBLE=3};
// Wall-layer branch of classifyObjectFootprint (never reached: no wall layer).
struct DamageInfo {struct {int m_damageType,m_deathType,m_sourceID;float m_amount;} in;};
enum {DAMAGE_FALLING,DEATH_SPLATTED}; const float HUGE_DAMAGE_AMOUNT=1e9f;
#define MIN(a,b) ((a)<(b)?(a):(b))
struct BodyModuleInterface {BodyDamageType getDamageState() const {return BODY_PRISTINE;}} pristineBody;
struct ThingTemplateStub {float getFenceWidth() const {return 0.0f;}} plainTemplate;
#define KINDOF_IMMOBILE KindOfType(KINDOF_IMMOBILE_)
enum {DISABLED_UNMANNED};
struct Object {ObjectID id; mutable Player player; GeometryInfo geometry; int crusher; unsigned kinds; mutable AIUpdateInterface ai;
 int team=0; Coord3D pos{0,0,0}; PathfindLayerEnum destLayer=LAYER_GROUND; float angle=0;
 float getOrientation() const {return angle;} bool isMobile() const {return !isKindOf(KINDOF_STRUCTURE);}
 float getHeightAboveTerrain() const {return 0.0f;} BodyModuleInterface* getBodyModule() const {return &pristineBody;}
 const ThingTemplateStub* getTemplate() const {return &plainTemplate;}
 void attemptDamage(DamageInfo*){std::abort();}
 Player* getControllingPlayer() const {return &player;} int getCrusherLevel() const {return crusher;}
 PathfindLayerEnum getLayer() const {return LAYER_GROUND;}
 PathfindLayerEnum getDestinationLayer() const {return destLayer;} void setDestinationLayer(PathfindLayerEnum l){destLayer=l;}
 const Coord3D* getPosition() const {return &pos;}
 AIUpdateInterface* getAIUpdateInterface() const {return &ai;} AIUpdateInterface* getAI() const {return &ai;}
 ObjectID getID() const {return id;} bool isKindOf(int k) const {return kinds>>k&1;}
 bool isDisabledByType(int) const {return false;} bool isSignificantlyAboveTerrain() const {return false;}
 Object* getContainedBy() const {return nullptr;} const struct Weapon* getCurrentWeapon() const;
 const GeometryInfo& getGeometryInfo() const {return geometry;}
 Relationship getRelationship(const Object* o) const {return team==o->team?ALLIES:ENEMIES;}
 int getCrushableLevel() const {return 0;} bool canCrushOrSquish(Object* o,int) const {if(!o)return false;if(getRelationship(o)==ALLIES)return false;if(!crusher)return false;std::abort();}
 Object* getNextObject(){return nullptr;}};
std::vector<Object*> registry;
Object* GameLogic::findObjectByID(ObjectID id){for(Object* o:registry)if(o->id==id)return o;return nullptr;}
// Scripted objects are neither slaved nor contained.
static ObjectID getSlaverID(const Object*){return INVALID_ID;}
static ObjectID getContainerID(const Object*){return INVALID_ID;}
#define RATIONALIZE_ATTACK_RANGE
#define ATTACK_RANGE_IS_2D
typedef int DistanceCalculationType; enum {FROM_BOUNDINGSPHERE_2D=2};
const DistanceCalculationType ATTACK_RANGE_CALC_TYPE = FROM_BOUNDINGSPHERE_2D;
const float HUGE_DIST_SQR=HUGE_DIST*HUGE_DIST;
WEAPON_CODE

GameLogic gameLogic; GameLogic* TheGameLogic=&gameLogic;
struct AIData {float m_wallHeight=0; bool m_attackUsesLineOfSight=true;};
struct AI {AIData data; Pathfinder* finder; AIData* getAiData(){return &data;} Pathfinder* pathfinder(){return finder;}};
AI ai; AI* TheAI=&ai;
static int frameToShowObstacles;
'''

PATH_SIGS = [
    'void PathNode::setNextOptimized(', 'PathNode *PathNode::prependToList(',
    'Path::Path(', 'Path::~Path(', 'void Path::prependNode(', 'void Path::optimize(', 'void Path::optimizeGroundPath(',
    'inline Bool isReallyClose(', 'void Path::computePointOnPath(',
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
    'UnsignedInt PathfindCell::costSoFar(', 'void PathfindCell::setGoalUnit(', 'void PathfindCell::setGoalAircraft(',
    'void PathfindCell::setPosUnit(', 'Bool PathfindCell::setTypeAsObstacle(', 'Bool PathfindCell::removeObstacle(',
]
ZONE_SIGS = [
    'inline Bool typesMatch(', 'inline Bool waterGround(', 'inline Bool groundRubble(', 'inline Bool terrain(',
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
    'void PathfindZoneManager::setPassable(', 'Bool PathfindZoneManager::isPassable(', 'Bool PathfindZoneManager::clipIsPassable(',
    'void PathfindZoneManager::setBridge(', 'Bool PathfindZoneManager::interactsWithBridge(',
    'zoneStorageType PathfindZoneManager::getBlockZone(',
    'zoneStorageType PathfindZoneManager::getEffectiveTerrainZone(',
    'zoneStorageType PathfindZoneManager::getEffectiveZone(',
    'PathfindLayer::PathfindLayer(', 'PathfindLayer::~PathfindLayer(', 'void PathfindLayer::reset(',
    'Bool PathfindLayer::isUnused(', 'void PathfindLayer::applyZone(', 'PathfindCell *PathfindLayer::getCell(',
]
FINDER_SIGS = [
    'Int Pathfinder::clearCellForDiameter(', 'Path *Pathfinder::findGroundPath(',
    'Path *Pathfinder::buildGroundPath(', '/*static*/ Int Pathfinder::groundCellsCallback(',
    '/*static*/ Int Pathfinder::groundPathPassableCallback(', 'Bool Pathfinder::isGroundPathPassable(',
    'Path *Pathfinder::findClosestPath(', 'Pathfinder::Pathfinder(', 'Pathfinder::~Pathfinder(', 'void Pathfinder::reset(',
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
    'void Pathfinder::getRadiusAndCenter(', 'void Pathfinder::updateGoal(', 'void Pathfinder::removeGoal(',
    'void Pathfinder::updatePos(', 'void Pathfinder::removePos(', 'void Pathfinder::removeUnitFromPathfindMap(', 'void Pathfinder::snapPosition(',
    'void Pathfinder::snapClosestGoalPosition(', 'Bool Pathfinder::goalPosition(', 'Bool Pathfinder::checkForAdjust(',
    'Bool Pathfinder::adjustDestination(', '/*static*/ Int Pathfinder::tightenPathCallback(',
    'Bool Pathfinder::checkForPossible(', 'Bool Pathfinder::adjustToPossibleDestination(',
    'void Pathfinder::tightenPath(', 'Int Pathfinder::checkPathCost(',
    '/*static*/ Int Pathfinder::attackBlockedByObstacleCallback(', 'void Pathfinder::classifyObjectFootprint(',
    'void Pathfinder::internal_classifyObjectFootprint(', 'void PathfindZoneManager::markZonesDirty(',
    'void PathfindZoneManager::updateZonesForModify(', 'Bool Pathfinder::isAttackViewBlockedByObstacle(',
    'Path *Pathfinder::findClosestHierarchicalPath(', 'Path *Pathfinder::findAttackPath(',
]

DRIVER = r'''
Path* Pathfinder::findSafePath(const Object*,const LocomotorSet&,const Coord3D*,const Coord3D*,const Coord3D*,Real){std::abort();}
Path* Pathfinder::patchPath(const Object*,const LocomotorSet&,Path*,Bool){std::abort();}
void Pathfinder::crc(Xfer*){std::abort();} void Pathfinder::xfer(Xfer*){std::abort();} void Pathfinder::loadPostProcess(){std::abort();}
void Path::crc(Xfer*){std::abort();} void Path::xfer(Xfer*){std::abort();} void Path::loadPostProcess(){std::abort();}
void Pathfinder::classifyFence(Object*,Bool){std::abort();}
Bool PathfindLayer::isPointOnWall(ObjectID*,Int,const Coord3D*){std::abort();}
void Pathfinder::debugShowSearch(Bool){}
void Pathfinder::setDebugPath(Path*){}
void Pathfinder::updateAircraftGoal(Object*,const Coord3D*){std::abort();}
Bool TerrainLogic::objectInteractsWithBridgeEnd(Object*,PathfindLayerEnum){std::abort();}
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
   int search,hasObj,surfaces,downhill,crusher,human,kinds,id;float radius;Coord3D from,to;
   std::cin>>search>>hasObj>>id>>radius>>crusher>>human>>kinds>>surfaces>>downhill>>from.x>>from.y>>from.z>>to.x>>to.y>>to.z;
   Object o{id,{human?PLAYER_HUMAN:PLAYER_COMPUTER},{radius},crusher,(unsigned)kinds,{}};LocomotorSet loco{surfaces,downhill!=0};
   Bool exists=finder->clientSafeQuickDoesPathExist(loco,&from,&to);
   Path* path=search==1 ? finder->findGroundPath(&from,&to,6,false) : search==2 ? finder->findClosestPath(&o,loco,&from,&to,false,0.2f,false) : finder->findPath(hasObj?&o:nullptr,loco,&from,&to);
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
  std::cout<<"]";
  // Scripted multi-object occupancy/adjustment/cost/point-on-path operations.
  uninitializedReads=0;int no;std::cin>>no;std::vector<Object> objs(no);std::vector<LocomotorSet> locos(no);registry.clear();
  for(int i=0;i<no;i++){int human,surfaces,small;Object& o=objs[i];std::cin>>o.id>>o.team>>o.geometry.radius>>o.geometry.height>>o.crusher>>o.kinds>>human>>surfaces>>o.geometry.type>>o.geometry.minor>>small;o.geometry.small=small;
   o.player.type=human?PLAYER_HUMAN:PLAYER_COMPUTER;locos[i]={surfaces,false};registry.push_back(&o);}
  std::vector<int> staticCells;for(int x=0;x<=finder->m_extent.hi.x;x++)for(int y=0;y<=finder->m_extent.hi.y;y++)
   staticCells.push_back(int(finder->m_map[x][y].getType())+(finder->m_map[x][y].getPinched()?16:0));
  auto obstacles=[&](){
   // FNV-1a over every cell zone, x-major.
   unsigned h=2166136261u;for(int x=0;x<=finder->m_extent.hi.x;x++)for(int y=0;y<=finder->m_extent.hi.y;y++){h^=finder->m_map[x][y].getZone();h*=16777619u;}
   std::cout<<",\"zone_hash\":"<<h<<",\"obstacles\":[";bool first=true;int n=0;
   for(int x=0;x<=finder->m_extent.hi.x;x++)for(int y=0;y<=finder->m_extent.hi.y;y++,n++){PathfindCell& c=finder->m_map[x][y];
    int state=int(c.getType())+(c.getPinched()?16:0);int id=c.getObstacleID();if(state==staticCells[n]&&!id)continue;
    if(!first)std::cout<<",";first=false;std::cout<<"["<<x<<","<<y<<","<<id<<","<<state<<"]";}
   std::cout<<"],\"next_zones\":"<<zm.m_nextFrameToCalculateZones;};
  std::string lastOp;
  auto occupancy=[&](){if(lastOp=="struct"||lastOp=="zones")obstacles();std::cout<<",\"occupancy\":[";bool first=true;
   for(int x=0;x<=finder->m_extent.hi.x;x++)for(int y=0;y<=finder->m_extent.hi.y;y++){PathfindCell& c=finder->m_map[x][y];
    if(c.getFlags()==PathfindCell::NO_UNITS)continue;if(!first)std::cout<<",";first=false;
    std::cout<<"["<<x<<","<<y<<","<<int(c.getFlags())<<","<<c.getGoalUnit()<<","<<c.getPosUnit()<<"]";}
   std::cout<<"],\"free\":"<<freeInfos()<<",\"uninit\":"<<uninitializedReads<<",\"dangling\":"<<(finder->m_openList||finder->m_closedList)<<"}";};
  auto coord=[&](const Coord3D& c){std::cout<<"["<<bits(c.x)<<","<<bits(c.y)<<","<<bits(c.z)<<"]";};
  int nops;std::cin>>nops;std::cout<<",\"ops\":[";
  for(int q=0;q<nops;q++){std::string op;int k;std::cin>>op>>k;lastOp=op;Object& o=objs[k];const LocomotorSet& loco=locos[k];
   if(q)std::cout<<",";std::cout<<"{\"result\":";
   if(op=="pos"){std::cin>>o.pos.x>>o.pos.y;o.pos.z=0;finder->updatePos(&o,&o.pos);std::cout<<"null";}
   else if(op=="goal"){Coord3D g;std::cin>>g.x>>g.y;g.z=0;finder->updateGoal(&o,&g,LAYER_GROUND);std::cout<<"null";}
   else if(op=="rmgoal"){finder->removeGoal(&o);std::cout<<"null";}
   else if(op=="rmpos"){finder->removePos(&o);std::cout<<"null";}
   else if(op=="adjust"){Coord3D d,g;int group;std::cin>>d.x>>d.y>>group>>g.x>>g.y;d.z=g.z=0;
    Bool ok=finder->adjustDestination(&o,loco,&d,group?&g:NULL);std::cout<<"["<<ok<<",";coord(d);std::cout<<"]";}
   else if(op=="possible"){Coord3D d;std::cin>>d.x>>d.y;d.z=0;
    Bool ok=finder->adjustToPossibleDestination(&o,loco,&d);std::cout<<"["<<ok<<",";coord(d);std::cout<<"]";}
   else if(op=="snap"){Coord3D d;std::cin>>d.x>>d.y;d.z=0;finder->snapClosestGoalPosition(&o,&d);coord(d);}
   else if(op=="snappos"){Coord3D d;std::cin>>d.x>>d.y;d.z=0;finder->snapPosition(&o,&d);coord(d);}
   else if(op=="goalpos"){Coord3D d;Bool ok=finder->goalPosition(&o,&d);std::cout<<"["<<ok<<",";coord(d);std::cout<<"]";}
   else if(op=="cost"){Coord3D a,b;std::cin>>a.x>>a.y>>b.x>>b.y;a.z=b.z=0;std::cout<<finder->checkPathCost(&o,loco,&a,&b);}
   else if(op=="line"){Coord3D a,b;int blocked,pinched;std::cin>>a.x>>a.y>>b.x>>b.y>>blocked>>pinched;a.z=b.z=0;
    std::cout<<finder->isLinePassable(&o,loco.getValidSurfaces(),LAYER_GROUND,a,b,blocked,pinched);}
   else if(op=="find"||op=="closest"){Coord3D to;int nprobe;std::cin>>to.x>>to.y>>nprobe;to.z=0;Path* path=op=="closest"?finder->findClosestPath(&o,loco,&o.pos,&to,false,0.2f,false):finder->findPath(&o,loco,&o.pos,&to);
    std::vector<Coord3D> probes(nprobe);for(auto& c:probes){std::cin>>c.x>>c.y;c.z=0;}
    if(!path){std::cout<<"null";}else{std::cout<<"{\"nodes\":[";int n=0;
     for(PathNode* node=path->getFirstNode();node;node=node->getNext()){if(n++)std::cout<<",";coord(*node->getPosition());}
     std::cout<<"],\"blocked\":"<<path->m_blockedByAlly<<",\"points\":[";
     for(int i=0;i<nprobe;i++){ClosestPointOnPathInfo info;path->computePointOnPath(&o,loco,probes[i],info);
      if(i)std::cout<<",";std::cout<<"["<<bits(info.distAlongPath)<<",";coord(info.posOnPath);std::cout<<","<<info.layer<<"]";}
     std::cout<<"]}";path->deleteInstance();}}
   else if(op=="struct"){int insert;std::cin>>insert>>o.pos.x>>o.pos.y>>o.angle>>frameNow;o.pos.z=0;
    finder->classifyObjectFootprint(&o,insert);std::cout<<"null";}
   else if(op=="zones"){std::cin>>frameNow;bool need=zm.needToCalculateZones();
    if(need)zm.calculateZones(finder->m_map,finder->m_layers,finder->m_extent);std::cout<<need;}
   else if(op=="attack"){int v;float range,minimum;Coord3D vp;std::cin>>v>>vp.x>>vp.y>>range>>minimum;
    WeaponTemplate t{minimum,range};Weapon w{&t};currentWeapon=&w;Object* victim=v>=0?&objs[v]:nullptr;
    if(victim)vp=victim->pos;vp.z=TheTerrainLogic->getLayerHeight(vp.x,vp.y,LAYER_GROUND);
    Bool blocked=finder->isAttackViewBlockedByObstacle(&o,o.pos,victim,vp);
    Path* path=finder->findAttackPath(&o,loco,&o.pos,victim,&vp,&w);
    std::cout<<"{\"blocked\":"<<blocked<<",\"within\":"<<w.isGoalPosWithinAttackRange(&o,&o.pos,victim,&vp)<<",\"distance\":"<<bits(w.getAttackDistance(&o,victim,&vp))<<",\"path\":";
    if(!path){std::cout<<"null}";}else{std::cout<<"[";int n=0;
     for(PathNode* node=path->getFirstNode();node;node=node->getNext()){if(n++)std::cout<<",";coord(*node->getPosition());}
     std::cout<<"]}";path->deleteInstance();}}
   else std::abort();
   occupancy();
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
 Bool objectInteractsWithBridgeEnd(class Object*,PathfindLayerEnum);
 float getLayerHeight(float x,float y,PathfindLayerEnum){return getGroundHeight(x,y);}
 Bool isClearLineOfSight(const Coord3D& a,const Coord3D& b) const {return TheTerrainRenderObject->isClearLineOfSight(a,b);}
 void getBridgeAttackPoints(const class Object*,struct TBridgeAttackInfo*){std::abort();}''')
    code = code.replace('struct Coord3D {float x,y,z;};', 'struct Coord3D {float x,y,z; void zero(){x=y=z=0;} void set(float a,float b,float c){x=a;y=b;z=c;} float length() const {return (float)sqrt(x*x+y*y+z*z);} void normalize(){float len=length(); if(len!=0){x/=len;y/=len;z/=len;}}};')
    code = code.replace('#include <vector>', '#include <vector>\n#include <cstring>\n#include <string>\n#include <cfloat>')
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
    weapon_path = CODE/'GameEngine/Source/GameLogic/Object/Weapon.cpp'
    partition_path = CODE/'GameEngine/Source/GameLogic/Object/PartitionManager.cpp'
    paths += [weapon_path, partition_path]
    weapon, partition = weapon_path.read_text(), partition_path.read_text()
    import geometry  # skips forward declarations
    wcode = geometry.function(partition, 'static Bool distCalcProc_BoundaryAndBoundary_2D(') + '\n'
    wcode += r'''
using DistCalcProc = Bool (*)(const Coord3D*,const Object*,const Coord3D*,const Object*,Real&,Coord3D&,Real);
DistCalcProc theDistCalcProcs[] = { nullptr, nullptr, distCalcProc_BoundaryAndBoundary_2D };
struct PartitionManager {
 Real getGoalDistanceSquared(const Object *obj, const Coord3D *goalPos, const Object *otherObj, DistanceCalculationType dc, Coord3D *vec=NULL);
 Real getGoalDistanceSquared(const Object *obj, const Coord3D *goalPos, const Coord3D *otherPos, DistanceCalculationType dc, Coord3D *vec=NULL);
 Bool isClearLineOfSightTerrain(const Object* obj, const Coord3D& objPos, const Object* other, const Coord3D& otherPos);
} partitionValue; PartitionManager* ThePartitionManager=&partitionValue;
struct TBridgeAttackInfo {Coord3D attackPoint1,attackPoint2;};
struct WeaponBonus {enum {RANGE}; Real getField(int) const {return 1.0f;}} neutralBonus;
struct WeaponTemplate {Real m_minimumAttackRange,m_attackRange;
 Real getMinimumAttackRange() const; Real getAttackRange(const WeaponBonus&) const;};
struct Weapon {WeaponTemplate* m_template;
 Real getAttackRange(const Object*) const {return m_template->getAttackRange(neutralBonus);}
 bool isContactWeapon() const {return false;}
 Bool isGoalPosWithinAttackRange(const Object *source, const Coord3D* goalPos, const Object *target, const Coord3D* targetPos) const;
 Real getAttackDistance(const Object *source, const Object *victimObj, const Coord3D* victimPos) const;
 void getFiringLineOfSightOrigin(const Object* source, Coord3D& origin) const;
 Bool isClearGoalFiringLineOfSightTerrain(const Object* source, const Coord3D& goalPos, const Object* victim) const;
 Bool isClearGoalFiringLineOfSightTerrain(const Object* source, const Coord3D& goalPos, const Coord3D& victimPos) const;};
Weapon* currentWeapon=nullptr;
const Weapon* Object::getCurrentWeapon() const {return currentWeapon;}
'''
    for sig in ['Real PartitionManager::getGoalDistanceSquared(const Object *obj, const Coord3D *goalPos, const Object *otherObj',
                'Real PartitionManager::getGoalDistanceSquared(const Object *obj, const Coord3D *goalPos, const Coord3D *otherPos',
                'Bool PartitionManager::isClearLineOfSightTerrain(']:
        wcode += terrain.extract(partition, sig) + '\n'
    for sig in ['Real WeaponTemplate::getAttackRange(const WeaponBonus& bonus) const', 'Real WeaponTemplate::getMinimumAttackRange() const',
                'Bool Weapon::isGoalPosWithinAttackRange(', 'Real Weapon::getAttackDistance(', 'void Weapon::getFiringLineOfSightOrigin(',
                'Bool Weapon::isClearGoalFiringLineOfSightTerrain(const Object* source, const Coord3D& goalPos, const Object* victim)',
                'Bool Weapon::isClearGoalFiringLineOfSightTerrain(const Object* source, const Coord3D& goalPos, const Coord3D& victimPos)']:
        wcode += terrain.extract(weapon, sig) + '\n'
    code += terrain.extract(clip, 'Bool ClipLine2D(') + '\n' + OBJECTS.replace('WEAPON_CODE', wcode)
    ai = ai.replace('register ', '').replace('static warn = true;', 'static int warn = true;')
    code += terrain.extract(ai, 'static inline Bool IS_IMPASSABLE(') + '\n'
    code += 'static UnsignedInt ZONE_UPDATE_FREQUENCY = 300;\n'
    code += terrain.extract(ai, 'struct TCheckMovementInfo') + ';\n'
    for line in ['enum { PATHFIND_CELLS_PER_FRAME=5000};', 'enum {CELL_INFOS_TO_ALLOCATE = 30000};',
                 'PathfindCellInfo *PathfindCellInfo::s_infoArray = NULL;',
                 'PathfindCellInfo *PathfindCellInfo::s_firstFree = NULL;',
                 'const Int COST_ORTHOGONAL = 10;', 'const Int COST_DIAGONAL = 14;']:
        assert line in ai, line
        code += line + '\n'
    code += terrain.extract(ai, 'struct GroundCellsStruct') + ';\n'
    code += terrain.extract(ai, 'struct GroundPathPassableStruct') + ';\n'
    code += terrain.extract(ai, 'struct ExamineCellsStruct') + ';\n'
    code += terrain.extract(ai, 'struct LinePassableStruct') + ';\n'
    code += terrain.extract(ai, 'struct TightenPathStruct') + ';\n'
    code += terrain.extract(ai, 'struct ViewAttackBlockedStruct') + ';\n'
    code += 'const Real COST_TO_DISTANCE_FACTOR_SQR = (1.0f/10.0f)*(1.0f/10.0f);\n'
    code += 'inline Int IABS(Int x) {\tif (x>=0) return x; return -x;};\nint uninitializedReads=0;\n'
    for sig in PATH_SIGS + CELL_SIGS + ZONE_SIGS + FINDER_SIGS:
        body = terrain.extract(ai, sig)
        if sig == 'Path *Pathfinder::findGroundPath(':
            body = body.replace('UnsignedInt newCostSoFar;', 'UnsignedInt newCostSoFar = 0; bool costKnown = false;')
            body = body.replace('newCostSoFar = newCell->costSoFar( parentCell );', 'newCostSoFar = newCell->costSoFar( parentCell ); costKnown = true;')
            body = body.replace('Int costRemaining = 0;', 'if (!costKnown) {uninitializedReads++; continue;} Int costRemaining = 0;')
        if sig == 'Path *Pathfinder::findAttackPath(':
            body = body.replace('return false;', 'return NULL; // MSVC accepted false as a null Path*')
        if sig == 'Path *Pathfinder::internalFindPath(':
            body = body.replace('return false;', 'return NULL; // MSVC accepted false as a null Path*')
        if sig == '/*static*/ Int Pathfinder::tightenPathCallback(':
            # The original passes an uninitialized Coord3D; mark it so the read is detectable.
            body = body.replace('Coord3D pos;', 'Coord3D pos; pos.x = pos.y = pos.z = NAN;')
        if sig == 'Bool Pathfinder::checkForAdjust(':
            # Reject (and count) where the original would read that uninitialized position.
            marker = 'pathExists = clientSafeQuickDoesPathExist( locomotorSet, obj->getPosition(), dest);'
            assert marker in body
            body = body.replace(marker, 'if (std::isnan(dest->x) && !clientSafeQuickDoesPathExist( locomotorSet, obj->getPosition(), &adjustDest)) {uninitializedReads++; return false;}\n' + marker)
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
            out.append(' '.join(map(str, [q.get("search", 0), int(o is not None), *(o and [o['id'], o['radius'], o['crusher'], int(o['human']), o['kinds']] or [0, 0, 0, 1, 0]),
                                          q['surfaces'], int(q['downhill']), *q['from'], *q['to']])))
        objects = c.get('objects', [])
        out.append(str(len(objects)))
        out += [' '.join(map(str, [o['id'], o['team'], o['radius'], o.get('height', 12.0), o['crusher'], o['kinds'], int(o['human']), o['surfaces'],
                                     o.get('geom', 1), o.get('minor', 0.0), int(o.get('small', False))])) for o in objects]
        out.append(str(len(c.get('ops', []))))
        out += [' '.join(map(str, op)) for op in c.get('ops', [])]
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


def script(rng, span):
    """Several units on two teams: occupancy, adjustment, cost, line and point-on-path ops."""
    # kinds: 1 infantry, 4 vehicle, 8 ATTACK_NEEDS_LINE_OF_SIGHT.
    objects = [dict(id=21, team=0, radius=7.0, crusher=0, kinds=1 | 8, human=True, surfaces=17),
               dict(id=22, team=0, radius=7.0, crusher=0, kinds=1, human=True, surfaces=17),
               dict(id=23, team=1, radius=7.0, crusher=0, kinds=1, human=False, surfaces=17),
               dict(id=24, team=0, radius=9.0, height=20.0, crusher=0, kinds=4 | 8, human=True, surfaces=1),
               dict(id=25, team=1, radius=3.0, crusher=0, kinds=1, human=True, surfaces=1 | 4),
               dict(id=26, team=1, radius=25.0, crusher=0, kinds=4, human=False, surfaces=17),
               # Structures (kinds 16 STRUCTURE, 32 CAN_SEE_THROUGH): cylinder, rotated box, small.
               dict(id=27, team=1, radius=18.0, crusher=0, kinds=16, human=True, surfaces=1, geom=1),
               dict(id=28, team=0, radius=25.0, minor=12.0, crusher=0, kinds=16 | 32, human=True, surfaces=1, geom=2),
               dict(id=29, team=1, radius=9.0, crusher=0, kinds=16, human=True, surfaces=1, geom=0, small=True),
               dict(id=30, team=0, radius=14.0, crusher=0, kinds=16, human=True, surfaces=1, geom=0)]
    structures = range(6, 10)
    movers = range(6)
    point = lambda margin=20: [round(rng.uniform(-margin, span[k] + margin), rng.choice([0, 1, 2])) for k in range(2)]
    near = lambda p, r=40: [round(p[k] + rng.uniform(-r, r), 1) for k in range(2)]
    where = {}
    ops = []
    frame = 0
    placed = {}
    for k in movers:
        where[k] = point(-30)
        ops.append(['pos', k, *where[k]])
    for k in structures:
        where[k] = point(-30)
        placed[k] = [*where[k], round(rng.uniform(-4, 4), 3)]
        ops.append(['struct', k, 1, *placed[k], frame])
    for _ in range(260):
        frame += rng.randrange(0, 40)
        if rng.random() < 0.08:
            k = rng.choice(list(structures))
            if k in placed:
                ops.append(['struct', k, 0, *placed.pop(k), frame])
            else:
                where[k] = point(-30)
                placed[k] = [*where[k], round(rng.uniform(-4, 4), 3)]
                ops.append(['struct', k, 1, *placed[k], frame])
            continue
        if rng.random() < 0.06:
            ops.append(['zones', 0, frame])
            continue
        k = rng.choice(list(movers))
        kind = rng.choice(['attack', 'attack', 'pos', 'pos', 'goal', 'goal', 'rmgoal', 'rmpos', 'adjust', 'adjust', 'snap', 'snappos',
                           'goalpos', 'cost', 'line', 'find', 'find', 'find'])
        if kind == 'pos':
            where[k] = near(where[k], 25)
            ops.append(['pos', k, *where[k]])
        elif kind == 'goal':
            # Half the goals sit on the unit itself: UNIT_PRESENT_FIXED cells.
            ops.append(['goal', k, *(where[k] if rng.random() < 0.5 else near(where[rng.randrange(len(objects))], 30))])
        elif kind in ('rmgoal', 'rmpos', 'goalpos'):
            ops.append([kind, k])
        elif kind == 'adjust':
            target = rng.choice([point(), near(where[rng.randrange(len(objects))], 15)])
            group = rng.random() < 0.6
            ops.append(['adjust', k, *target, int(group), *(near(target, 25) if group else [0, 0])])
            ops.append(['possible', k, *target])  # attack fallback toward a victim position
        elif kind in ('snap', 'snappos'):
            ops.append([kind, k, *near(where[rng.randrange(len(objects))], 20)])
        elif kind == 'attack':
            v = rng.choice([-1, rng.randrange(len(objects))])
            if v == k:
                v = -1
            spot = near(where[rng.randrange(len(objects))], 200) if v < 0 else [0, 0]
            ops.append(['attack', k, v, *spot, rng.choice([100.0, 150.0, 40.0, 220.0]), rng.choice([0.0, 0.0, 30.0])])
        elif kind == 'cost':
            a = near(where[k], 30)
            ops.append(['cost', k, *a, *rng.choice([near(a, 60), point()])])
        elif kind == 'line':
            ops.append(['line', k, *where[k], *near(where[k], 120), rng.randrange(2), rng.randrange(2)])
        else:
            to = rng.choice([point(), near(where[rng.randrange(len(objects))], 50)])
            probes = [where[k], where[k], near(where[k], 3), near(to, 30)]
            probes += [[round(where[k][i] + (to[i] - where[k][i]) * f + rng.uniform(-12, 12), 1) for i in range(2)]
                       for f in (0.25, 0.5, 0.75, 0.97)]
            ops.append(['find', k, *to, len(probes), *[v for p in probes for v in p]])
    return dict(objects=objects, ops=ops)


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
        cases.append(dict(map=m, queries=queries, **script(rng, span)))
    for c in cases:
        initial = list(c['queries'])
        c['queries'] += [dict(q, search=mode) for mode in (1,2) for q in [q for q in initial if q['object']['kinds'] == 1][:3]]
        c['ops'] += [['closest', *op[1:]] for op in list(c['ops']) if op[0] == 'find' and c['objects'][op[1]]['kinds'] == 1]
    values = evaluate(cases)
    return dict(evidence='source-derived original zones, hierarchical pass, findPath/findGroundPath/findClosestPath, path build/optimization; '
                'synthetic maps and multi-object occupancy/structure operations; bridges, fences and crushable fixed units excluded; undefined reads rejected and counted; no stock executable',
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
