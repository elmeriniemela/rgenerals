#!/usr/bin/env python3
"""Projectile oracle: BezierSegment/BezFwdIterator, Weapon::calcProjectileLaunchPosition's
matrix arithmetic and DumbProjectileBehavior::{calcFlightPath,update}, extracted from the
original source. D3DX8's Vec4 Transform/Dot are bound with their documented expressions
(the DLL is unavailable); terrain, victims and objects are synthetic. No stock executable."""
import argparse
import hashlib
import json
import random
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CODE = ROOT / 'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code'
ENGINE = CODE / 'GameEngine'
MATH = CODE / 'Libraries/Source/WWVegas/WWMath'
OUT = ROOT / 'tools/reference/projectile_vectors.json'
FLAGS = ['-std=c++20', '-O0', '-mfpmath=387', '-frounding-math', '-ffp-contract=off', '-fwrapv',
         '-fexcess-precision=fast']


def extract(text, signature):
    start = text.index(signature)
    brace = text.index('{', start)
    if ';' in text[start:brace]:
        # A forward declaration: take the later definition.
        return extract(text[start + len(signature):], signature)
    depth = 1
    end = brace + 1
    while depth:
        depth += (text[end] == '{') - (text[end] == '}')
        end += 1
    return text[start:end]


sys.path.insert(0, str(Path(__file__).resolve().parent))
import basetype  # noqa: E402


def basetype_code():
    return basetype.code()


def strip_includes(text):
    return '\n'.join(line for line in text.splitlines()
                     if not line.lstrip().startswith(('#include', '#pragma', '#ifndef __', '#define __', '#endif')))


def inv_sqrt_source(math):
    inv = extract(math, 'WWINLINE __declspec(naked) float __fastcall WWMath::Inv_Sqrt(float a)')
    ops = inv[inv.index('fld\t'):inv.index('ret 4')]
    ops = '\n'.join(line.split(';')[0].strip() for line in ops.splitlines())
    ops = ops.replace('DWORD PTR [esp-8]', 'DWORD PTR [%[rp]]')
    ops = ops.replace('DWORD PTR [esp+4]', 'DWORD PTR [%[hp]]')
    ops = ops.replace('DWORD PTR [esp-12]', 'DWORD PTR [%[cp]]')
    ops = re.sub(r'\bst\b(?!\()', 'st(0)', ops)
    return '.intel_syntax noprefix\n' + ops + '\nfstp DWORD PTR [%[op]]\n.att_syntax prefix'


def build():
    wwmath = (MATH / 'wwmath.h').read_text()
    vector3 = (MATH / 'vector3.h').read_text()
    matrix_h = (MATH / 'matrix3d.h').read_text()
    matrix_cpp = (MATH / 'matrix3d.cpp').read_text()
    bez = (ENGINE / 'Source/Common/Bezier/BezierSegment.cpp').read_text()
    fwd = (ENGINE / 'Source/Common/Bezier/BezFwdIterator.cpp').read_text()
    bez_h = (ENGINE / 'Include/Common/BezierSegment.h').read_text()
    fwd_h = (ENGINE / 'Include/Common/BezFwdIterator.h').read_text()
    dumb = (ENGINE / 'Source/GameLogic/Object/Behavior/DumbProjectileBehavior.cpp').read_text()
    partition = (ENGINE / 'Source/GameLogic/Object/PartitionManager.cpp').read_text()
    geometry = (ENGINE / 'Source/Common/System/Geometry.cpp').read_text()
    weapon = (ENGINE / 'Source/GameLogic/Object/Weapon.cpp').read_text()
    asm = inv_sqrt_source(wwmath)
    code = r'''
#include <algorithm>
#include <bit>
#include <cassert>
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <iostream>
#include <string>
#include <vector>
using Real=float; using Bool=bool; using Int=int; using UnsignedInt=unsigned; using UpdateSleepTime=unsigned;
using ObjectID=unsigned;
struct ICoord2D { int x, y; };
#define WWINLINE
#define TRUE true
#define FALSE false
#define INVALID_ID 0u
#define max(a,b) (((a)>(b))?(a):(b))
#define DEBUG_ASSERTCRASH(a,b) ((void)0)
#define DEBUG_CRASH(a) std::abort()
#define INT_TO_REAL(x) ((Real)(x))
#define MAKE_OBJECT_STATUS_MASK(a) (a)
#define OBJECT_STATUS_NO_COLLISIONS 0
#define USE_PERF_TIMER(a)
const unsigned UPDATE_SLEEP_NONE=1;
template<class T> T sqr(T a){return a*a;}
struct Coord3D {
	Real x, y, z;
	Real length( void ) const { return (Real)sqrt( x*x + y*y + z*z ); }
	void normalize( void ) { Real len = length(); if( len != 0 ) { x /= len; y /= len; z /= len; } }
	void zero( void ) { x = 0.0f; y = 0.0f; z = 0.0f; }
	void add( const Coord3D *a ) { x += a->x; y += a->y; z += a->z; }
	void scale( Real scale ) { x *= scale; y *= scale; z *= scale; }
};
using VecCoord3D = std::vector<Coord3D>;
struct D3DXMATRIX { float m[4][4]; D3DXMATRIX(float a,float b,float c,float d,float e,float f,float g,float h,float i,float j,float k,float l,float n,float o,float p,float q)
  : m{{a,b,c,d},{e,f,g,h},{i,j,k,l},{n,o,p,q}} {} };
struct D3DXVECTOR4 { float x=0,y=0,z=0,w=0; D3DXVECTOR4(){} D3DXVECTOR4(float a,float b,float c,float d):x(a),y(b),z(c),w(d){} };
D3DXVECTOR4* D3DXVec4Transform(D3DXVECTOR4* out, const D3DXVECTOR4* v, const D3DXMATRIX* m) {
  D3DXVECTOR4 r;
  r.x = v->x * m->m[0][0] + v->y * m->m[1][0] + v->z * m->m[2][0] + v->w * m->m[3][0];
  r.y = v->x * m->m[0][1] + v->y * m->m[1][1] + v->z * m->m[2][1] + v->w * m->m[3][1];
  r.z = v->x * m->m[0][2] + v->y * m->m[1][2] + v->z * m->m[2][2] + v->w * m->m[3][2];
  r.w = v->x * m->m[0][3] + v->y * m->m[1][3] + v->z * m->m[2][3] + v->w * m->m[3][3];
  *out = r; return out; }
float D3DXVec4Dot(const D3DXVECTOR4* a, const D3DXVECTOR4* b) { return a->x*b->x + a->y*b->y + a->z*b->z + a->w*b->w; }
#define USUAL_TOLERANCE 1.0f
struct WWMath {
 static float Inv_Sqrt(float a);
 static float Sqrt(float a){return sqrtf(a);}
 static float Atan2(float y,float x){return (float)atan2((double)y,(double)x);}
};
float WWMath::Inv_Sqrt(float a) {
 unsigned bits=std::bit_cast<unsigned>(a);
 float r=std::bit_cast<float>((0xbe6eb508u-bits)>>1);
 float half=std::bit_cast<float>(bits-0x800000u), c=1.5f, out;
'''
    code += 'asm volatile (' + json.dumps(asm) + ' : : [rp] "r" (&r), [hp] "r" (&half), [cp] "r" (&c), [op] "r" (&out) : "memory", "st", "st(1)", "st(2)", "st(3)", "st(4)");\nreturn out; }\n'
    code += r'''
struct Vector3 { float X,Y,Z; Vector3(){} Vector3(float x,float y,float z):X(x),Y(y),Z(z){}
 float operator[](int i) const {return (&X)[i];}
 void Normalize(); float Length() const; float Length2() const; };
Vector3 operator * (const Vector3 &a,float k);
'''
    for signature in ['WWINLINE void Vector3::Normalize()', 'WWINLINE float Vector3::Length() const',
                      'WWINLINE float Vector3::Length2() const', 'WWINLINE Vector3 operator * (const Vector3 &a,float k)']:
        code += extract(vector3, signature) + '\n'
    code += r'''
struct Vector4 { float X,Y,Z,W; float& operator[](int i){return (&X)[i];} const float& operator[](int i) const {return (&X)[i];}
 void Set(float x,float y,float z,float w){X=x;Y=y;Z=z;W=w;} };
float submul(const Vector4& row, float tmp1, float tmp2, float tmp3);
struct Matrix3D {
 Vector4 Row[3];
 Matrix3D(){ Make_Identity(); } Matrix3D(int){ Make_Identity(); }
 void Make_Identity(); void Translate(float x,float y,float z); void Translate(const Vector3 &t);
 void Rotate_Y(float s,float c); void Rotate_Z(float s,float c);
 void Pre_Rotate_Y(float theta); void Pre_Rotate_Z(float theta);
 void In_Place_Pre_Rotate_Y(float theta); void In_Place_Pre_Rotate_Z(float theta);
 void mul(const Matrix3D& A, const Matrix3D& B); void postMul(const Matrix3D& that);
 float Get_Z_Rotation() const; void buildTransformMatrix( const Vector3 &pos, const Vector3 &dir );
 Vector3 Get_Translation() const { return Vector3(Row[0][3],Row[1][3],Row[2][3]); }
};
'''
    code += extract(matrix_h, 'WWINLINE float submul(const Vector4& row, float tmp1, float tmp2, float tmp3)') + '\n'
    for signature in ['WWINLINE void Matrix3D::Make_Identity(void)', 'WWINLINE void Matrix3D::Translate(float x,float y,float z)',
                      'WWINLINE void Matrix3D::Translate(const Vector3 &t)', 'WWINLINE void Matrix3D::Rotate_Y(float s,float c)',
                      'WWINLINE void Matrix3D::Rotate_Z(float s,float c)', 'WWINLINE void Matrix3D::Pre_Rotate_Y(float theta)',
                      'WWINLINE void Matrix3D::Pre_Rotate_Z(float theta)', 'WWINLINE void Matrix3D::In_Place_Pre_Rotate_Y(float theta)',
                      'WWINLINE void Matrix3D::In_Place_Pre_Rotate_Z(float theta)', 'WWINLINE void Matrix3D::postMul(const Matrix3D& that)',
                      'WWINLINE void Matrix3D::mul(const Matrix3D& A, const Matrix3D& B)']:
        code += extract(matrix_h, signature) + '\n'
    code += extract(matrix_cpp, 'float Matrix3D::Get_Z_Rotation(void) const').replace('WWMath::Atan2', 'WWMath::Atan2') + '\n'
    code += extract(matrix_cpp, 'void Matrix3D::buildTransformMatrix( const Vector3 &pos, const Vector3 &dir )') + '\n'
    code += strip_includes(bez_h.replace('Coord3D m_controlPoints[4];', 'Coord3D m_controlPoints[4];')) + '\n'
    code += strip_includes(fwd_h) + '\n'
    for source_text in (bez, fwd):
        body = strip_includes(source_text)
        body = body[body.index('BezierSegment::BezierSegment()') if source_text is bez else body.index('BezFwdIterator::BezFwdIterator()'):]
        code += body + '\n'
    code += r'''
enum GeometryType { GEOMETRY_SPHERE = 0, GEOMETRY_CYLINDER, GEOMETRY_BOX, GEOMETRY_NUM_TYPES, GEOMETRY_FIRST = GEOMETRY_SPHERE };
class GeometryInfo {
 GeometryType m_type; Bool m_isSmall; Real m_height, m_majorRadius, m_minorRadius, m_boundingCircleRadius, m_boundingSphereRadius;
 void calcBoundingStuff();
public:
 GeometryInfo() : m_type(GEOMETRY_SPHERE), m_isSmall(false), m_height(0), m_majorRadius(0), m_minorRadius(0), m_boundingCircleRadius(0), m_boundingSphereRadius(0) {}
 void set(GeometryType type, Bool isSmall, Real height, Real majorRadius, Real minorRadius);
 inline Real getBoundingSphereRadius() const { return m_boundingSphereRadius; }
 Real getMaxHeightAbovePosition() const; Real getMaxHeightBelowPosition() const; Real getZDeltaToCenterPosition() const;
 GeometryType getGeomType() const { return m_type; } Real getMajorRadius() const { return m_majorRadius; } Real getMinorRadius() const { return m_minorRadius; }
 void setMajorRadius(Real r){ m_majorRadius = r; calcBoundingStuff(); } void setMinorRadius(Real r){ m_minorRadius = r; calcBoundingStuff(); }
 void getCenterPosition(const Coord3D& pos, Coord3D& center) const;
 void calcPitches(const Coord3D& thisPos, const GeometryInfo& that, const Coord3D& thatPos, Real& minPitch, Real& maxPitch) const;
};
'''
    for signature in ['void GeometryInfo::set(GeometryType type, Bool isSmall, Real height, Real majorRadius, Real minorRadius)',
                      'void GeometryInfo::calcBoundingStuff()', 'Real GeometryInfo::getMaxHeightAbovePosition() const',
                      'Real GeometryInfo::getMaxHeightBelowPosition() const', 'Real GeometryInfo::getZDeltaToCenterPosition() const',
                      'void GeometryInfo::getCenterPosition(const Coord3D& pos, Coord3D& center) const',
                      'void GeometryInfo::calcPitches(const Coord3D& thisPos, const GeometryInfo& that, const Coord3D& thatPos,']:
        code += extract(geometry, signature) + '\n'
    code += r'''
enum PathfindLayerEnum { LAYER_GROUND = 0 };
struct Object {
 Matrix3D transform; Coord3D position{0,0,0}; GeometryInfo geometry; ObjectID id=0; PathfindLayerEnum layer=LAYER_GROUND;
 const Coord3D* getPosition() const { return &position; }
 const GeometryInfo& getGeometryInfo() const { return geometry; }
 void setTransformMatrix(const Matrix3D* m){ transform=*m; position={m->Row[0][3],m->Row[1][3],m->Row[2][3]}; }
 void setPosition(const Coord3D* p){ position=*p; transform.Row[0][3]=p->x; transform.Row[1][3]=p->y; transform.Row[2][3]=p->z; }
 PathfindLayerEnum getLayer() const { return layer; }
 void setLayer(PathfindLayerEnum l){ layer=l; }
 Real angle=0; Real getOrientation() const { return angle; } bool isKindOf(int) const { return false; }
};
struct GameLogic { unsigned frame=0; Object* victim=nullptr; unsigned getFrame(){return frame;} Object* findObjectByID(ObjectID id){return victim&&victim->id==id?victim:nullptr;} } logic;
GameLogic* TheGameLogic=&logic;
float groundHeight(float x,float y){ return 40.0f + 0.03f*x + 0.05f*y + 12.0f*(float)(((int)(x/60.0f)+(int)(y/45.0f))%3); }
struct TerrainLogic { PathfindLayerEnum getHighestLayerForDestination(const Coord3D*){return LAYER_GROUND;} float getLayerHeight(float,float,PathfindLayerEnum){return 0;}
 float getGroundHeight(float x,float y){ return groundHeight(x,y); } } terrainLogic;
TerrainLogic* TheTerrainLogic=&terrainLogic;
#define MAP_XY_FACTOR 10.0f
const Real HUGE_DIST = 1000000.0f;
#define PM_CACHE_TERRAIN_HEIGHT
struct Region3D { Coord3D lo, hi; };
struct Coord2D { Real x, y; };
struct PartitionCell { Real lo=0, hi=0; Real getLoTerrain() const { return lo; } Real getHiTerrain() const { return hi; }
 void getCellCenterPos(Real&, Real&) {} };
typedef Int (*CellAlongLineProc)(PartitionCell* cell, void* userData);
'''
    code += extract(partition, 'static void calcHeights(const Region3D& world, Real cellSize, Int x, Int y, Real& loZ, Real& hiZ)') + '\n'
    code += basetype_code() + '\n'
    code += r'''
class PartitionManager {
public:
 Region3D m_worldExtents; Real m_cellSize, m_cellSizeInv; Int m_cellCountX, m_cellCountY; std::vector<PartitionCell> cells;
 PartitionCell* getCellAt(Int x, Int y) { return (x < 0 || y < 0 || x >= m_cellCountX || y >= m_cellCountY) ? NULL : &cells[y * m_cellCountX + x]; }
 void worldToCell(Real wx, Real wy, Int *cx, Int *cy) { *cx = REAL_TO_INT_FLOOR((wx - m_worldExtents.lo.x) * m_cellSizeInv); *cy = REAL_TO_INT_FLOOR((wy - m_worldExtents.lo.y) * m_cellSizeInv); }
 Bool estimateTerrainExtremesAlongLine(const Coord3D& pos, const Coord3D& posOther, Real* minZ, Real* maxZ, Coord2D* minZPos, Coord2D* maxZPos);
 Int iterateCellsAlongLine(const Coord3D& pos, const Coord3D& posOther, CellAlongLineProc proc, void* userData);
 void init(Real size, Region3D extents) {
  m_cellSize = size < 1.0 ? 1.0 : size; m_cellSizeInv = (Real)(1.0 / m_cellSize); m_worldExtents = extents;
  m_cellCountX = REAL_TO_INT_CEIL((extents.hi.x - extents.lo.x) * m_cellSizeInv); m_cellCountY = REAL_TO_INT_CEIL((extents.hi.y - extents.lo.y) * m_cellSizeInv);
  cells.assign(m_cellCountX * m_cellCountY, PartitionCell());
  for (Int x = 0; x < m_cellCountX; x++) for (Int y = 0; y < m_cellCountY; y++) { Real loZ, hiZ; calcHeights(m_worldExtents, m_cellSize, x, y, loZ, hiZ); getCellAt(x, y)->lo = loZ; getCellAt(x, y)->hi = hiZ; }
 }
} partitionManager;
PartitionManager* ThePartitionManager=&partitionManager;
'''
    code += extract(partition, 'struct TerrainExtremeData') + ';\n'
    code += extract(partition, 'static Int checkTerrainExtreme(PartitionCell* cell, void* userData)') + '\n'
    code += extract(partition, 'Bool PartitionManager::estimateTerrainExtremesAlongLine(') + '\n'
    code += extract(partition, 'Int PartitionManager::iterateCellsAlongLine(') + '\n'
    code += extract(partition, 'static Bool distCalcProc_BoundaryAndBoundary_3D(') + '\n'
    code += r'''
struct WeaponTemplateStub { Real minPitch, maxPitch; Real getMinTargetPitch() const {return minPitch;} Real getMaxTargetPitch() const {return maxPitch;} };
struct Weapon { WeaponTemplateStub* m_template; Bool contact=false, limited=true; Bool isContactWeapon() const {return contact;} Bool isPitchLimited() const {return limited;}
 Bool isWithinTargetPitch(const Object *source, const Object *victim) const; };
'''
    code += extract(weapon, 'Bool Weapon::isWithinTargetPitch(const Object *source, const Object *victim) const') + '\n'
    code += r'''
inline float Cos(float x){ return cosf(x); } inline float Sin(float x){ return sinf(x); }
struct CollideLocAndNormal { Coord3D loc, normal; };
struct CollideInfo {
	Coord3D position; GeometryInfo geom; Real angle;
	CollideInfo(const Coord3D* p, const GeometryInfo& g, Real a) : position(*p), geom(g), angle(a) { }
};
typedef Bool (*CollideTestProc)(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo);
static void projectCoord3D(Coord3D *coord, const Coord3D *unitDir, Real dist);
static void flipCoord3D(Coord3D *coord);
static Bool xy_collideTest_Rect_Rect(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo);
static Bool xy_collideTest_Rect_Circle(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo);
static Bool xy_collideTest_Circle_Rect(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo);
static Bool xy_collideTest_Circle_Circle(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo);
static Bool collideTest_Sphere_Sphere(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo);
static Bool collideTest_Sphere_Cylinder(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo);
static Bool collideTest_Sphere_Box(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo);
static Bool collideTest_Cylinder_Sphere(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo);
static Bool collideTest_Cylinder_Cylinder(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo);
static Bool collideTest_Cylinder_Box(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo);
static Bool collideTest_Box_Sphere(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo);
static Bool collideTest_Box_Cylinder(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo);
static Bool collideTest_Box_Box(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo);
'''
    for signature in ['inline void vecDiff_2D(', 'inline void vecDiff_3D(', 'inline Real calcSqrDist_2D(', 'inline Real calcSqrDist_3D(',
                      'inline void projectCoord3D(', 'inline void flipCoord3D(', 'static void testRotatedPointsAgainstRect(',
                      'static void rectToFourPoints(', 'static Bool xy_collideTest_Circle_Rect(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo)\n{',
                      'static Bool xy_collideTest_Rect_Circle(', 'static Bool xy_collideTest_Circle_Circle(', 'static Bool xy_collideTest_Rect_Rect(',
                      'inline Bool z_collideTest_Sphere_Nonsphere(', 'inline Bool z_collideTest_Nonsphere_Nonsphere(',
                      'static Bool collideTest_Sphere_Sphere(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo)\n{',
                      'static Bool collideTest_Sphere_Cylinder(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo)\n{',
                      'static Bool collideTest_Sphere_Box(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo)\n{',
                      'static Bool collideTest_Cylinder_Sphere(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo)\n{',
                      'static Bool collideTest_Cylinder_Cylinder(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo)\n{',
                      'static Bool collideTest_Cylinder_Box(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo)\n{',
                      'static Bool collideTest_Box_Sphere(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo)\n{',
                      'static Bool collideTest_Box_Cylinder(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo)\n{',
                      'static Bool collideTest_Box_Box(const CollideInfo *a, const CollideInfo *b, CollideLocAndNormal *cinfo)\n{']:
        code += extract(partition, signature) + '\n'
    table = partition[partition.index('static CollideTestProc theCollideTestProcs[] ='):]
    code += table[:table.index('};') + 2] + '\n'
    code += r'''
enum { KINDOF_NO_COLLIDE = 1 };
struct PartitionDataStub { const Object* object; const Object* getObject() const { return object; }
 Bool collidesWith(const PartitionDataStub *that, CollideLocAndNormal *cinfo) const; };
'''
    code += extract(partition, 'Bool PartitionData::collidesWith(const PartitionData *that, CollideLocAndNormal *cinfo) const').replace('PartitionData', 'PartitionDataStub') + '\n'
    code += r'''
struct DumbProjectileBehaviorModuleData {
 Int m_maxLifespan=300; Bool m_detonateCallsKill=false, m_orientToFlightPath=true, m_tumbleRandomly=false;
 Real m_firstHeight=0,m_secondHeight=0,m_firstPercentIndent=0,m_secondPercentIndent=0,m_flightPathAdjustDistPerFrame=0; Int m_garrisonHitKillCount=0; };
class DumbProjectileBehavior {
public:
 DumbProjectileBehaviorModuleData data; Object object;
 ObjectID m_launcherID=0, m_victimID=0; UnsignedInt m_lifespanFrame=0;
 VecCoord3D m_flightPath; Int m_flightPathSegments=0; Real m_flightPathSpeed=0;
 Coord3D m_flightPathStart{0,0,0}, m_flightPathEnd{0,0,0}; Int m_currentFlightPathStep=0; Bool m_hasDetonated=false;
 const DumbProjectileBehaviorModuleData* getDumbProjectileBehaviorModuleData() const { return &data; }
 Object* getObject() { return &object; }
 void detonate() { m_hasDetonated = true; }
 Bool calcFlightPath(Bool recalcNumSegments);
 UpdateSleepTime update();
};
'''
    code += extract(dumb, 'Bool DumbProjectileBehavior::calcFlightPath(Bool recalcNumSegments)') + '\n'
    code += extract(dumb, 'UpdateSleepTime DumbProjectileBehavior::update()') + '\n'
    code += r'''
unsigned bits(float v){ return std::bit_cast<unsigned>(v); }
void point(const Coord3D& p){ std::cout<<"["<<bits(p.x)<<","<<bits(p.y)<<","<<bits(p.z)<<"]"; }
void matrix(const Matrix3D& m){ std::cout<<"["; for(int r=0;r<3;r++) for(int c=0;c<4;c++){ if(r||c) std::cout<<","; std::cout<<bits(m.Row[r][c]); } std::cout<<"]"; }
Matrix3D read_matrix(){ Matrix3D m; for(int r=0;r<3;r++) for(int c=0;c<4;c++) std::cin>>m.Row[r][c]; return m; }
void initPartition(float size,float x0,float y0,float x1,float y1){ Region3D e; e.lo={x0,y0,0}; e.hi={x1,y1,0}; partitionManager.init(size,e); }
void readGeometry(GeometryInfo& g){ int type,small; float h,major,minor; std::cin>>type>>small>>h>>major>>minor; g.set((GeometryType)type,small,h,major,minor); }
static Int collect(PartitionCell*, void*){ return 0; }
int main(){
 unsigned short cw; asm volatile("fnstcw %0":"=m"(cw)); cw &= ~(0x300|0xc00); asm volatile("fldcw %0"::"m"(cw));
 int count; std::cin>>count; std::cout<<"[";
 for(int n=0;n<count;n++){
  std::string kind; std::cin>>kind; if(n) std::cout<<",";
  if(kind=="bezier"){
   Coord3D cp[4]; for(auto& p: cp) std::cin>>p.x>>p.y>>p.z; int steps; float t, tol; std::cin>>steps>>t>>tol;
   BezierSegment seg(cp); VecCoord3D out; seg.getSegmentPoints(steps,&out);
   Coord3D at; seg.evaluateBezSegmentAtT(t,&at); BezierSegment a,b; seg.splitSegmentAtT(t,a,b);
   std::cout<<"{\"points\":["; for(size_t i=0;i<out.size();i++){ if(i) std::cout<<","; point(out[i]); }
   std::cout<<"],\"length\":"<<bits(seg.getApproximateLength(tol))<<",\"at\":"; point(at); std::cout<<"}";
  } else if(kind=="launch"){
   Matrix3D object=read_matrix(), bone=read_matrix(); Coord3D rot, pitchPos; float turretAngle, turretPitch, artAngle, artPitch;
   std::cin>>rot.x>>rot.y>>rot.z>>pitchPos.x>>pitchPos.y>>pitchPos.z>>turretAngle>>turretPitch>>artAngle>>artPitch;
   // W3DModelDraw::getProjectileLaunchOffset + Weapon::calcProjectileLaunchPosition (turret present).
   Matrix3D attach = bone; attach.Pre_Rotate_Z(artAngle); attach.Pre_Rotate_Y(-artPitch);
   Matrix3D turnAdjustment(1), pitchAdjustment(1);
   pitchAdjustment.Translate( pitchPos.x, pitchPos.y, pitchPos.z ); pitchAdjustment.In_Place_Pre_Rotate_Y(-turretPitch); pitchAdjustment.Translate( -pitchPos.x, -pitchPos.y, -pitchPos.z );
   turnAdjustment.Translate( rot.x, rot.y, rot.z ); turnAdjustment.In_Place_Pre_Rotate_Z(turretAngle); turnAdjustment.Translate( -rot.x, -rot.y, -rot.z );
   Matrix3D tmp = attach; attach.mul(turnAdjustment, pitchAdjustment); attach.postMul(tmp);
   Matrix3D world; world.mul(object, attach);
   std::cout<<"{\"world\":"; matrix(world); std::cout<<"}";
  } else if(kind=="geometry"){
   GeometryInfo g; readGeometry(g);
   std::cout<<"{\"sphere\":"<<bits(g.getBoundingSphereRadius())<<",\"center\":"<<bits(g.getZDeltaToCenterPosition())<<",\"above\":"<<bits(g.getMaxHeightAbovePosition())<<",\"below\":"<<bits(g.getMaxHeightBelowPosition())<<"}";
  } else if(kind=="distance"){
   Object o; readGeometry(o.geometry); Coord3D at; std::cin>>at.x>>at.y>>at.z>>o.position.x>>o.position.y>>o.position.z; float range; std::cin>>range;
   Real d=0; Coord3D vec; Bool in=distCalcProc_BoundaryAndBoundary_3D(&at,nullptr,o.getPosition(),&o,d,vec,range*range);
   std::cout<<"{\"inside\":"<<in<<",\"distance\":"<<bits(d)<<"}";
  } else if(kind=="pitch"){
   Object a,b; readGeometry(a.geometry); readGeometry(b.geometry); std::cin>>a.position.x>>a.position.y>>a.position.z>>b.position.x>>b.position.y>>b.position.z;
   WeaponTemplateStub t; std::cin>>t.minPitch>>t.maxPitch; Weapon w; w.m_template=&t; Real lo,hi; a.getGeometryInfo().calcPitches(a.position,b.getGeometryInfo(),b.position,lo,hi);
   std::cout<<"{\"min\":"<<bits(lo)<<",\"max\":"<<bits(hi)<<",\"within\":"<<w.isWithinTargetPitch(&a,&b)<<"}";
  } else if(kind=="collide"){
   Object a,b; readGeometry(a.geometry); readGeometry(b.geometry);
   std::cin>>a.position.x>>a.position.y>>a.position.z>>a.angle>>b.position.x>>b.position.y>>b.position.z>>b.angle;
   PartitionDataStub da{&a}, db{&b};
   std::cout<<"{\"hit\":"<<da.collidesWith(&db,nullptr)<<"}";
  } else if(kind=="terrain"){
   float size,x0,y0,x1,y1; std::cin>>size>>x0>>y0>>x1>>y1; initPartition(size,x0,y0,x1,y1);
   Coord3D a{0,0,0}, b{0,0,0}; std::cin>>a.x>>a.y>>b.x>>b.y; Real lo=0,hi=0; Bool ok=partitionManager.estimateTerrainExtremesAlongLine(a,b,&lo,&hi,nullptr,nullptr);
   std::cout<<"{\"cells\":"<<partitionManager.m_cellCountX*partitionManager.m_cellCountY<<",\"valid\":"<<ok<<",\"lo\":"<<bits(lo)<<",\"hi\":"<<bits(hi)<<",\"sampled\":[";
   int i=0; for(int cy=0;cy<partitionManager.m_cellCountY;cy+=7) for(int cx=0;cx<partitionManager.m_cellCountX;cx+=5){ PartitionCell* c=partitionManager.getCellAt(cx,cy); if(i++) std::cout<<","; std::cout<<"["<<bits(c->lo)<<","<<bits(c->hi)<<"]"; }
   std::cout<<"]}";
  } else if(kind=="flight"){
   DumbProjectileBehavior b; auto& d=b.data;
   float speed; int victim; float zDelta; int frame0, updates;
   std::cin>>d.m_maxLifespan>>d.m_orientToFlightPath>>d.m_firstHeight>>d.m_secondHeight>>d.m_firstPercentIndent>>d.m_secondPercentIndent>>d.m_flightPathAdjustDistPerFrame;
   std::cin>>b.m_flightPathStart.x>>b.m_flightPathStart.y>>b.m_flightPathStart.z>>b.m_flightPathEnd.x>>b.m_flightPathEnd.y>>b.m_flightPathEnd.z;
   std::cin>>speed>>frame0>>updates>>victim>>zDelta;
   initPartition(40.0f,0,0,1000,1000);
   Object v; v.id=7; v.geometry.set(GEOMETRY_CYLINDER,false,2.0f*zDelta,1.0f,1.0f); b.m_victimID=victim?7:0; logic.victim=victim?&v:nullptr;
   logic.frame=frame0; b.m_lifespanFrame=frame0+d.m_maxLifespan; b.m_flightPathSpeed=speed;
   bool ok=b.calcFlightPath(true); b.m_currentFlightPathStep=0;
   std::cout<<"{\"ok\":"<<ok<<",\"segments\":"<<b.m_flightPathSegments<<",\"path\":[";
   for(size_t i=0;i<b.m_flightPath.size();i++){ if(i) std::cout<<","; point(b.m_flightPath[i]); }
   std::cout<<"],\"updates\":[";
   for(int u=0;u<updates;u++){
    float vx,vy,vz; std::cin>>vx>>vy>>vz; v.position={vx,vy,vz-zDelta};
    logic.frame=frame0+u+1; bool before=b.m_hasDetonated;
    b.update();
    if(u) std::cout<<",";
    std::cout<<"{\"detonated\":"<<(b.m_hasDetonated&&!before?1:0)<<",\"step\":"<<b.m_currentFlightPathStep<<",\"position\":"; point(b.object.position);
    std::cout<<",\"yaw\":"<<bits(b.object.transform.Get_Z_Rotation())<<",\"end\":"; point(b.m_flightPathEnd); std::cout<<"}";
   }
   std::cout<<"]}";
  }
 }
 std::cout<<"]\n";
}
'''
    directory = ROOT / 'target/reference/projectile'
    directory.mkdir(parents=True, exist_ok=True)
    (directory / 'oracle.cpp').write_text(code)
    subprocess.run(['c++', *FLAGS, str(directory / 'oracle.cpp'), '-o', str(directory / 'oracle')], check=True)
    paths = [MATH / 'wwmath.h', MATH / 'vector3.h', MATH / 'matrix3d.h', MATH / 'matrix3d.cpp',
             ENGINE / 'Source/Common/Bezier/BezierSegment.cpp', ENGINE / 'Source/Common/Bezier/BezFwdIterator.cpp',
             ENGINE / 'Include/Common/BezierSegment.h', ENGINE / 'Include/Common/BezFwdIterator.h',
             ENGINE / 'Source/GameLogic/Object/Behavior/DumbProjectileBehavior.cpp']
    return paths


def number(v):
    return repr(float(v)) if not isinstance(v, bool) else str(int(v))


def matrix_text(m):
    return ' '.join(repr(float(x)) for row in m for x in row)


def rotation_matrix(rng, translate=True):
    a, b, c = (rng.uniform(-3.1, 3.1) for _ in range(3))
    import math
    ca, sa, cb, sb, cc, sc = math.cos(a), math.sin(a), math.cos(b), math.sin(b), math.cos(c), math.sin(c)
    rz = [[ca, -sa, 0], [sa, ca, 0], [0, 0, 1]]
    ry = [[cb, 0, sb], [0, 1, 0], [-sb, 0, cb]]
    rx = [[1, 0, 0], [0, cc, -sc], [0, sc, cc]]
    def mul(p, q):
        return [[sum(p[i][k] * q[k][j] for k in range(3)) for j in range(3)] for i in range(3)]
    r = mul(rz, mul(ry, rx))
    t = [rng.uniform(-30, 30) for _ in range(3)] if translate else [0, 0, 0]
    return [[*r[i], t[i]] for i in range(3)]


def generate():
    paths = build()
    rng = random.Random(2026)
    rows, cases = [], []
    # Bezier curves.
    for i in range(24):
        points = [[rng.uniform(-300, 300), rng.uniform(-300, 300), rng.uniform(0, 80)] for _ in range(4)]
        steps = [0, 1, 2, 5, 17, 40][i % 6]
        case = dict(kind='bezier', points=points, steps=steps, t=rng.choice([0.25, 0.5, 0.75]), tolerance=1.0)
        cases.append(case)
        rows.append('bezier\n' + '\n'.join(' '.join(repr(float(v)) for v in p) for p in points)
                    + f"\n{steps} {case['t']!r} {case['tolerance']!r}")
    # Launch transforms.
    for i in range(24):
        yaw = rng.uniform(-3.14, 3.14)
        import math
        obj = [[math.cos(yaw), -math.sin(yaw), 0.0, rng.uniform(0, 900)], [math.sin(yaw), math.cos(yaw), 0.0, rng.uniform(0, 900)],
               [0.0, 0.0, 1.0, rng.uniform(0, 100)]]
        bone = rotation_matrix(rng)
        case = dict(kind='launch', object=obj, bone=bone, turret=[rng.uniform(-20, 20) for _ in range(3)],
                    pitch_bone=[rng.uniform(-20, 20) for _ in range(3)] if i % 3 == 0 else [0.0, 0.0, 0.0],
                    turret_angle=rng.uniform(-3, 3) if i % 4 else 0.0, turret_pitch=rng.uniform(-0.3, 0.3) if i % 5 == 0 else 0.0,
                    art_angle=rng.uniform(-1, 1) if i % 6 == 0 else 0.0, art_pitch=0.0)
        cases.append(case)
        rows.append('launch\n' + matrix_text(case['object']) + '\n' + matrix_text(case['bone']) + '\n'
                    + ' '.join(repr(float(v)) for v in case['turret'] + case['pitch_bone'])
                    + f" {case['turret_angle']!r} {case['turret_pitch']!r} {case['art_angle']!r} {case['art_pitch']!r}")
    # Geometry bounds, point distances and pitch limits.
    shapes = [(0, 1, 7.0, 7.0, 7.0), (1, 0, 12.0, 6.5, 6.5), (2, 1, 10.0, 15.0, 10.0), (2, 0, 33.0, 40.0, 22.0), (1, 0, 3.0, 9.0, 9.0), (0, 1, 1.0, 1.0, 1.0)]
    for shape in shapes:
        cases.append(dict(kind='geometry', shape=list(shape)))
        rows.append('geometry\n' + ' '.join(repr(float(v)) if i > 1 else str(int(v)) for i, v in enumerate(shape)))
    for i in range(48):
        shape = list(shapes[i % len(shapes)])
        at = [rng.uniform(0, 100), rng.uniform(0, 100), rng.uniform(20, 60)]
        obj = [at[0] + rng.uniform(-30, 30), at[1] + rng.uniform(-30, 30), rng.uniform(20, 60)]
        if i % 9 == 0:
            obj = list(at)
        case = dict(kind='distance', shape=shape, at=at, object=obj, range=rng.choice([5.0, 12.0, 30.0]))
        cases.append(case)
        rows.append('distance\n' + ' '.join(repr(float(v)) if k > 1 else str(int(v)) for k, v in enumerate(shape))
                    + '\n' + ' '.join(repr(float(v)) for v in at + obj) + f" {case['range']!r}")
    for i in range(48):
        a_shape, b_shape = list(shapes[i % len(shapes)]), list(shapes[(i + 2) % len(shapes)])
        a_pos = [rng.uniform(0, 500), rng.uniform(0, 500), rng.uniform(20, 60)]
        b_pos = [a_pos[0] + rng.uniform(-150, 150), a_pos[1] + rng.uniform(-150, 150), a_pos[2] + rng.choice([0.0, 4.0, -12.0, 25.0, -30.0, 60.0])]
        case = dict(kind='pitch', a_shape=a_shape, b_shape=b_shape, a=a_pos, b=b_pos, limits=[-0.2617994, 0.2617994])
        cases.append(case)
        fmt = lambda sh: ' '.join(repr(float(v)) if k > 1 else str(int(v)) for k, v in enumerate(sh))
        rows.append('pitch\n' + fmt(a_shape) + '\n' + fmt(b_shape) + '\n' + ' '.join(repr(float(v)) for v in a_pos + b_pos)
                    + f" {case['limits'][0]!r} {case['limits'][1]!r}")
    # Narrow-phase collisions of a sphere shell with boxes, cylinders and spheres.
    sphere = [0, 1, 1.0, 1.0, 1.0]
    others = [[2, 0, 10.0, 15.0, 10.0], [2, 0, 20.0, 27.0, 18.0], [1, 0, 12.0, 6.0, 6.0], [1, 0, 3.0, 9.0, 9.0], [0, 1, 1.0, 4.0, 4.0], [2, 1, 6.0, 5.0, 40.0]]
    fmt_shape = lambda sh: ' '.join(repr(float(v)) if k > 1 else str(int(v)) for k, v in enumerate(sh))
    for i in range(360):
        other = others[i % len(others)]
        flip = i % 2 == 1
        o_pos = [rng.uniform(100, 140), rng.uniform(100, 140), rng.uniform(30, 70)]
        reach = max(other[3], other[4]) + 4.0
        s_pos = [o_pos[0] + rng.uniform(-reach, reach), o_pos[1] + rng.uniform(-reach, reach),
                 o_pos[2] + rng.uniform(-3.0, (other[2] if other[0] else other[3]) + 3.0)]
        angles = [rng.uniform(-3.14, 3.14), rng.uniform(-3.14, 3.14)]
        first, second = (other, sphere) if flip else (sphere, other)
        positions = (o_pos, s_pos) if flip else (s_pos, o_pos)
        case = dict(kind='collide', a_shape=first, b_shape=second, a=positions[0], b=positions[1], angles=angles)
        cases.append(case)
        rows.append('collide\n' + fmt_shape(first) + '\n' + fmt_shape(second) + '\n'
                    + ' '.join(repr(float(v)) for v in positions[0] + [angles[0]] + positions[1] + [angles[1]]))
    # Cached terrain heights and the cells a line crosses.
    for i in range(24):
        size = rng.choice([40.0, 40.0, 25.0, 10.0, 33.0])
        extent = [0.0, 0.0, rng.choice([1000.0, 500.0, 1234.0]), rng.choice([1000.0, 640.0])]
        line = [rng.uniform(-100, extent[2] + 100), rng.uniform(-100, extent[3] + 100),
                rng.uniform(-100, extent[2] + 100), rng.uniform(-100, extent[3] + 100)]
        if i % 6 == 0:
            line = [-300.0, -300.0, -200.0, -250.0]
        case = dict(kind='terrain', size=size, extent=extent, line=line)
        cases.append(case)
        rows.append('terrain\n' + f"{size!r} " + ' '.join(repr(float(v)) for v in extent) + '\n' + ' '.join(repr(float(v)) for v in line))
    # Flights over the cached synthetic terrain.
    for i in range(48):
        start = [rng.uniform(100, 800), rng.uniform(100, 800), rng.uniform(40, 60)]
        end = [start[0] + rng.uniform(-150, 150), start[1] + rng.uniform(-150, 150), rng.uniform(35, 70)]
        if i % 11 == 10:
            start, end = [-400.0, -400.0, 50.0], [-300.0, -380.0, 40.0]
        victim = i % 3 == 0
        updates = 45
        case = dict(kind='flight', data=dict(max_lifespan=300 if i % 7 else 6, orient=i % 5 != 4,
                                             first_height=10.0, second_height=10.0, first_indent=0.5, second_indent=0.9,
                                             adjust=3.3333335 if victim else 0.0),
                    start=start, end=end, speed=13.333334 if i % 4 else 40.0,
                    frame0=rng.randrange(0, 500), updates=updates, victim=victim,
                    z_delta=rng.choice([0.0, 5.0, 10.0]),
                    victim_positions=[[end[0] + (0.0 if i % 6 else rng.uniform(-4, 4)) * min(u, 15),
                                       end[1] + (0.0 if i % 6 else rng.uniform(-4, 4)) * min(u, 15), end[2]]
                                      for u in range(updates)])
        cases.append(case)
        d = case['data']
        rows.append('flight\n' + f"{d['max_lifespan']} {int(d['orient'])} {d['first_height']!r} {d['second_height']!r} {d['first_indent']!r} {d['second_indent']!r} {d['adjust']!r}\n"
                    + ' '.join(repr(float(v)) for v in start + end)
                    + f"\n{case['speed']!r} {case['frame0']} {updates} {int(victim)} {case['z_delta']!r}\n"
                    + '\n'.join(' '.join(repr(float(v)) for v in p) for p in case['victim_positions']))
    # Narrow-phase collisions of non-sphere pairs (a cylinder missile, boxes).
    missile = [1, 1, 4.0, 8.0, 8.0]
    bodies = [[2, 0, 10.0, 15.0, 10.0], [2, 0, 20.0, 27.0, 18.0], [1, 0, 12.0, 6.0, 6.0], [2, 1, 6.0, 5.0, 40.0]]
    for i in range(120):
        first = missile if i % 3 else bodies[(i + 1) % len(bodies)]
        second = bodies[i % len(bodies)]
        flip = i % 2 == 1
        o_pos = [rng.uniform(100, 140), rng.uniform(100, 140), rng.uniform(30, 70)]
        reach = max(second[3], second[4]) + first[3] + 4.0
        m_pos = [o_pos[0] + rng.uniform(-reach, reach), o_pos[1] + rng.uniform(-reach, reach),
                 o_pos[2] + rng.uniform(-first[2] - 2.0, second[2] + 2.0)]
        angles = [rng.uniform(-3.14, 3.14), rng.uniform(-3.14, 3.14)]
        a, b = (second, first) if flip else (first, second)
        positions = (o_pos, m_pos) if flip else (m_pos, o_pos)
        case = dict(kind='collide', a_shape=a, b_shape=b, a=positions[0], b=positions[1], angles=angles)
        cases.append(case)
        rows.append('collide\n' + fmt_shape(a) + '\n' + fmt_shape(b) + '\n'
                    + ' '.join(repr(float(v)) for v in positions[0] + [angles[0]] + positions[1] + [angles[1]]))
    request = f"{len(rows)}\n" + '\n'.join(rows) + '\n'
    out = subprocess.check_output([str(ROOT / 'target/reference/projectile/oracle')], input=request, text=True)
    expected = json.loads(out)
    return dict(evidence='source-derived BezierSegment/BezFwdIterator, Matrix3D launch arithmetic and whole DumbProjectileBehavior calcFlightPath/update; D3DX Vec4 bound by documented expressions; synthetic terrain/victims; not stock executable',
                flags=FLAGS, source_sha256={str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest() for p in paths},
                cases=[dict(inputs=c, expected=e) for c, e in zip(cases, expected, strict=True)])


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    result = generate()
    if args.check:
        if result != json.loads(OUT.read_text()):
            raise SystemExit('Projectile source vectors differ')
        print(f"Projectile source vectors match ({len(result['cases'])} cases).")
    else:
        OUT.write_text(json.dumps(result, indent=1) + '\n')
        print(f'Wrote {OUT.relative_to(ROOT)}')
