#!/usr/bin/env python3
"""Source-derived 2D boundary/range oracle, isolated Ranger-like objects; no executable oracle."""
import argparse
import hashlib
import json
import re
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT/'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code/GameEngine/Source/GameLogic/Object'
OUT = ROOT/'tools/reference/geometry_vectors.json'


def function(text, signature):
    start = text.index(signature)
    # Skip earlier forward declarations, if present.
    brace = text.index('{', start)
    if ';' in text[start:brace]:
        return function(text[start + len(signature):], signature)
    return text[start:text.index('\n}', brace) + 2]


def generate():
    partition = (SOURCE/'PartitionManager.cpp').read_text()
    weapon = (SOURCE/'Weapon.cpp').read_text()
    pathfind = ROOT/'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code/GameEngine/Include/GameLogic/AIPathfind.h'
    cell_size = re.search(r'#define PATHFIND_CELL_SIZE_F\s+(\S+)', pathfind.read_text()).group(1)
    code = r'''
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <bit>
#include <iostream>
using Real=float; using Bool=bool; using DistanceCalculationType=int;
template<class T> T sqr(T a) { return a*a; }
#define DEBUG_ASSERTCRASH(a,b) do { if (!(a)) std::abort(); } while(0)
#define RATIONALIZE_ATTACK_RANGE
struct Coord3D { Real x,y,z; };
struct GeometryInfo { Real radius; Real getBoundingCircleRadius() const { return radius; } };
enum { KINDOF_BRIDGE, KINDOF_STRUCTURE, ATTACK_RANGE_CALC_TYPE };
struct Object { Coord3D pos; GeometryInfo geom;
    const Coord3D* getPosition() const { return &pos; }
    const GeometryInfo& getGeometryInfo() const { return geom; }
    bool isKindOf(int) const { return false; }
};
const Real HUGE_DIST_SQR=1e20f;
'''
    code += function(partition, 'static Bool distCalcProc_BoundaryAndBoundary_2D(')
    code += r'''
using DistCalcProc = Bool (*)(const Coord3D*,const Object*,const Coord3D*,const Object*,Real&,Coord3D&,Real);
DistCalcProc theDistCalcProcs[] = { nullptr, nullptr, distCalcProc_BoundaryAndBoundary_2D };
struct ObjectIterator { Object* first() { std::abort(); } Object* next() { std::abort(); } };
struct MemoryPoolObjectHolder { MemoryPoolObjectHolder(ObjectIterator*) { std::abort(); } };
struct PartitionManager {
 Real getDistanceSquared(const Object*, const Object*, int, Coord3D* = nullptr);
 Real getDistanceSquared(const Object*, const Coord3D*, int) { std::abort(); }
 ObjectIterator* iteratePotentialCollisions(const Coord3D*, const GeometryInfo&, Real) { std::abort(); }
} partitionValue;
PartitionManager* ThePartitionManager=&partitionValue;
struct TBridgeAttackInfo { Coord3D attackPoint1,attackPoint2; };
struct Terrain { void getBridgeAttackPoints(const Object*,TBridgeAttackInfo*) { std::abort(); } };
Terrain* TheTerrainLogic=nullptr;
const Real PATHFIND_CELL_SIZE_F=10.0f;
struct WeaponBonus { enum { RANGE }; Real getField(int) const { return 1.0f; } } neutral;
struct WeaponTemplate { Real m_minimumAttackRange, m_attackRange;
 Real getMinimumAttackRange() const; Real getAttackRange(const WeaponBonus&) const; };
struct Weapon {
 WeaponTemplate* m_template; Real maximum;
 Real getAttackRange(const Object*) const { return m_template->getAttackRange(neutral); }
 bool isContactWeapon() const { return false; }
 Bool isWithinAttackRange(const Object*,const Object*) const;
};
'''
    method = function(partition, 'Real PartitionManager::getDistanceSquared(const Object *obj, const Object *otherObj,')
    # DistanceCalculationType is the original enum; harness uses the same selected index.
    code += method
    code += function(weapon, 'Real WeaponTemplate::getAttackRange(const WeaponBonus& bonus) const')
    code += function(weapon, 'Real WeaponTemplate::getMinimumAttackRange() const')
    code += function(weapon, 'Bool Weapon::isWithinAttackRange(const Object *source, const Object *target) const')
    code += r'''
int main() {
 unsigned short c; asm volatile("fnstcw %0" : "=m"(c));
 c &= ~(0x300|0xc00); asm volatile("fldcw %0" : : "m"(c));
 float ax,ay,az,bx,by,bz,ra,rb,mx,mn; bool first=true;
 std::cout << "[";
 while (std::cin >> ax >> ay >> az >> bx >> by >> bz >> ra >> rb >> mx >> mn) {
  Object a{{ax,ay,az},{ra}}, b{{bx,by,bz},{rb}};
  WeaponTemplate t{mn,mx}; Weapon w{&t,mx}; Coord3D v;
  float d=partitionValue.getDistanceSquared(&a,&b,ATTACK_RANGE_CALC_TYPE,&v);
  if (!first) std::cout << ","; first=false;
  std::cout << "{\"bits\":[" << std::bit_cast<uint32_t>(d) << "," << std::bit_cast<uint32_t>(v.x)
    << "," << std::bit_cast<uint32_t>(v.y) << "," << std::bit_cast<uint32_t>(v.z)
    << "],\"within\":" << (w.isWithinAttackRange(&a,&b)?"true":"false") << "}";
 }
 std::cout << "]\n";
}
'''
    code = code.replace('const Real PATHFIND_CELL_SIZE_F=10.0f;', f'const Real PATHFIND_CELL_SIZE_F={cell_size};')
    build = ROOT/'target/reference/geometry'
    build.mkdir(parents=True, exist_ok=True)
    (build/'oracle.cpp').write_text(code)
    flags = ['-std=c++20', '-O0', '-mfpmath=387', '-frounding-math', '-ffp-contract=off']
    subprocess.run(['c++', *flags, str(build/'oracle.cpp'), '-o', str(build/'oracle')], check=True)
    cases = []
    # Exact and adjacent f32 maximum/minimum boundaries, overlap, 2D height ignore,
    # diagonal vector shrink and zero-radius points, translation and signed zero.
    for distance in [0, 3, 6, 103.49999, 103.5, 103.50001, 13.499999, 13.5, 13.500001]:
        for minimum in [0, 10]:
            cases.append([0,0,700,distance,0,-900,3,3,100,minimum])
    cases += [[0,0,0,3,4,99,1,2,2,0], [10,-20,0,-8,4,0,3,7,20,0],
              [0,0,0,0,0,0,0,0,0,0], [-0.0,0,0,0,-0.0,0,0,0,100,0],
              [0,0,0,60,80,0,0,0,100,0], [10000,-10000,0,10002,-9997,100,3,3,100,0],
              [950,1350,0,1061.4998779296875,1350,0,7,7,100,0],
              [950,1350,0,1061.5,1350,0,7,7,100,0],
              [950,1350,0,1061.5001220703125,1350,0,7,7,100,0],
              [0,0,0,1,0,0,0,0,1.0,0], [0,0,0,0,0,0,0,0,2.5,1.0]]
    values = json.loads(subprocess.check_output([str(build/'oracle')],
        input='\n'.join(' '.join(map(str,c)) for c in cases), text=True))
    return {'evidence':'source-derived whole 2D distance and Weapon non-bridge/non-contact range routines; harness geometry and neutral range; not stock executable',
        'flags':flags, 'source_sha256':{str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest()
            for p in [SOURCE/'PartitionManager.cpp', SOURCE/'Weapon.cpp', pathfind]},
        'cases':[dict(inputs=c, **v) for c,v in zip(cases, values, strict=True)]}


if __name__ == '__main__':
    p=argparse.ArgumentParser();p.add_argument('--check',action='store_true');args=p.parse_args()
    result=generate()
    if args.check:
        if result != json.loads(OUT.read_text()): raise SystemExit('geometry source vectors differ')
        print(f"Geometry source vectors match ({len(result['cases'])} cases).")
    else:
        OUT.write_text(json.dumps(result,indent=2)+'\n')
        print(f'Wrote {OUT.relative_to(ROOT)}')
