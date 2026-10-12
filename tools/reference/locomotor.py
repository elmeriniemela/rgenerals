#!/usr/bin/env python3
"""Whole original ground TWO_LEGS/FOUR_WHEELS controllers plus force physics oracle."""
import argparse
import hashlib
import json
import subprocess
from pathlib import Path
from geometry import function
from physics import harness, SRC as PHYSICS
ROOT=Path(__file__).resolve().parents[2]
BASE=ROOT/'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code/GameEngine'
SRC=BASE/'Source/GameLogic/Object/Locomotor.cpp'
RANDOM=BASE/'Source/Common/RandomValue.cpp'
COMMON=BASE/'Source/Common/System/GameCommon.cpp'
OUT=ROOT/'tools/reference/locomotor_vectors.json'


def generate():
    source=SRC.read_text()
    code=harness()
    # Planar Matrix3D bindings; arithmetic methods below are extracted whole.
    a=code.index('struct Matrix3D {');b=code.index('enum {IS_IN_UPDATE',a)
    code=code[:a]+r'''struct Vector4 {float X=0,Y=0,Z=0,W=0; float& operator[](int i){return (&X)[i];}float operator[](int i)const{return (&X)[i];}};
struct Matrix3D {
 Vector4 Row[3];Coord3D p;float angle=0;
 Matrix3D(int=0){Row[0].X=Row[1].Y=Row[2].Z=1;}
 void sync(){p={Row[0].W,Row[1].W,Row[2].W};angle=Get_Z_Rotation();}
 float Get_X_Translation()const{return p.x;}float Get_Y_Translation()const{return p.y;}float Get_Z_Translation()const{return p.z;}
 void Adjust_X_Translation(float v){p.x+=v;Row[0].W=p.x;}void Adjust_Y_Translation(float v){p.y+=v;Row[1].W=p.y;}void Adjust_Z_Translation(float v){p.z+=v;Row[2].W=p.z;}
 void Set_Z_Translation(float v){p.z=v;Row[2].W=v;}
 const Coord3D& Get_Translation()const{return p;}void Set_Translation(Coord3D v){p=v;Row[0].W=v.x;Row[1].W=v.y;Row[2].W=v.z;}
 Vector3 Get_X_Vector()const{std::abort();}Vector3 Get_Z_Vector()const{std::abort();}
 float Get_Z_Rotation()const;
 void Translate(float,float,float);void In_Place_Pre_Rotate_Z(float);void mul(const Matrix3D&,const Matrix3D&);
 void Rotate_X(float){std::abort();}void Rotate_Y(float){std::abort();}void Rotate_Z(float){std::abort();}
};
'''+code[b:]
    code=code.replace('#include <cmath>', '#include <cmath>\n#include <cassert>\n#define WWINLINE')
    mathbase=ROOT/'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code/Libraries/Source/WWVegas/WWMath'
    matrix=(mathbase/'matrix3d.h').read_text()
    for sig in ['WWINLINE void Matrix3D::Translate(float x', 'WWINLINE void Matrix3D::In_Place_Pre_Rotate_Z(float theta)',
                'WWINLINE float submul(', 'WWINLINE void Matrix3D::mul(']:code+=function(matrix,sig)+'\n'
    code+=function((mathbase/'matrix3d.cpp').read_text(),'float Matrix3D::Get_Z_Rotation(').replace('WWMath::Atan2','atan2f')+'\n'
    code=code.replace('void setTransformMatrix(Matrix3D* m){matrix=*m;}', 'void setTransformMatrix(Matrix3D* m){matrix=*m;matrix.sync();direction={cosf(matrix.angle),sinf(matrix.angle),0};}')
    code=code.replace('using Real=float;', 'using UnsignedInt=uint32_t;using Real=float;')
    code=code.replace('struct Globals {float m_gravity;}', 'struct Globals {float m_gravity;int m_movementPenaltyDamageState=1;}')
    code=code.replace('struct Object {', 'struct PhysicsBehavior;struct Body {int damage=0;int getDamageState(){return damage;}};struct GeometryInfo {float getBoundingCircleRadius(){return sqrtf(15.0f*15.0f+10.0f*10.0f);}float getMajorRadius(){return 15;}};struct Object {\nPhysicsBehavior* physics;Body body;')
    code=code.replace(' bool isAboveTerrain()', '''
 PhysicsBehavior* getPhysics(){return physics;}
 Body* getBodyModule(){return &body;}
 float getOrientation(){return matrix.angle;}
 void setOrientation(float v){matrix.angle=v;direction={cosf(v),sinf(v),0};matrix.Row[0]={cosf(v),-sinf(v),0,matrix.p.x};matrix.Row[1]={sinf(v),cosf(v),0,matrix.p.y};matrix.Row[2]={0,0,1,matrix.p.z};}
 void setPosition(const Coord3D* p){matrix.Set_Translation(*p);}
 void setStatus(int t,bool v=true){if(t==OBJECT_STATUS_BRAKING)braking=v;}
 GeometryInfo getGeometryInfo(){return {};}
 bool isAboveTerrain()''')
    code=code.replace('bool getIsStunned()const{return false;}', 'bool stunned=false;bool getIsStunned()const{return stunned;}')
    code=code.replace(' Object* obj;PhysicsBehaviorModuleData', '''
 void setTurning(int v){turning=v;}int turning=0;
 const Coord3D* getVelocity()const{return &m_vel;}
 float getForwardSpeed2D()const;void scrubVelocity2D(float);
 float getVelocityMagnitude(){return sqrtf(m_vel.x*m_vel.x+m_vel.y*m_vel.y+m_vel.z*m_vel.z);}
 Object* obj;PhysicsBehaviorModuleData''')
    code=code.replace('struct Status {bool test(int)const{return false;}};', 'struct Status {bool braking=false;bool test(int t)const{return t==OBJECT_STATUS_BRAKING && braking;}};')
    code=code.replace('static Status s;return s;', 'static Status s;s.braking=braking;return s;')
    code=code.replace('struct Coord3D {float x=0,y=0,z=0; void zero(){x=y=z=0;} };','struct Coord3D {float x=0,y=0,z=0; void zero(){x=y=z=0;} float length()const{return (float)sqrt(x*x+y*y+z*z);} void normalize(){float len=length();if(len!=0){x/=len;y/=len;z/=len;}} bool operator==(const Coord3D& o)const{return x==o.x&&y==o.y&&z==o.z;}};\ntemplate<class T> T max(T a,T b){return a>b?a:b;}')
    code=code.replace(' bool isNearly',' bool isNearly')
    code=code.replace('struct Terrain {float base=0,sx=0,sy=0;float getLayerHeight(float x,float y,int){return base+x*sx+y*sy;}} terrain;',
        'struct Terrain {float base=0,sx=0,sy=0;float getLayerHeight(float x,float y,int,Coord3D* n=nullptr,bool c=true){return base+x*sx+y*sy;}bool isUnderwater(float x,float y,float* w=nullptr,float* z=nullptr){if(z)*z=getLayerHeight(x,y,0);return false;}int getHighestLayerForDestination(const Coord3D*){return 0;}} terrain;struct Partition {float getGroundOrStructureHeight(float x,float y){return terrain.getLayerHeight(x,y,0);}} partition;auto ThePartitionManager=&partition;')
    code+='\nfloat Cos(float a){return cosf(a);}\n'
    for sig in ['Real PhysicsBehavior::getForwardSpeed2D() const','void PhysicsBehavior::scrubVelocity2D(']:
        code+=function(PHYSICS.read_text(),sig)+'\n'
    random=RANDOM.read_text()
    code+=random[random.index('static const Real theMultFactor'):random.index('UnsignedInt GetGameLogicRandomSeed(')]
    for sig in ['Int GetGameLogicRandomValue( int','Real GetGameLogicRandomValueReal(']:code+=function(random,sig)+'\n'
    code+=r'''
#define GameLogicRandomValueReal(a,b) GetGameLogicRandomValueReal(a,b,nullptr,0)
#define GameLogicRandomValue(a,b) GetGameLogicRandomValue(a,b,nullptr,0)
#define TRUE true
#define MAKE_OBJECT_STATUS_MASK(a) (a)
#define BitTest(a,b) ((a)&(b))
#define IS_CONDITION_BETTER(a,b) ((a)<(b))
using BodyDamageType=int;using PhysicsTurningType=int;
const float BIGNUM=99999.0f,PATHFIND_CELL_SIZE_F=10,PATHFIND_CELL_SIZE=10,DONUT_DISTANCE=40,MAX_BRAKING_FACTOR=5;
const int TURN_NONE=0,TURN_POSITIVE=1,TURN_NEGATIVE=-1,LOCOMOTORSURFACE_AIR=1,DONUT_TIME_DELAY_SECONDS=3;
enum {MAINTAIN_POS_IS_VALID,ULTRA_ACCURATE,IS_BRAKING,NO_SLOW_DOWN_AS_APPROACHING_DEST,OFFSET_INCREASING,MOVING_BACKWARDS,DOING_THREE_POINT_TURN,ALLOW_INVALID_POSITION,IS_CLOSE_ENOUGH_DIST_3D,PRECISE_Z_POS,OVER_WATER};
enum {Z_NO_Z_MOTIVE_FORCE,Z_SEA_LEVEL,Z_SURFACE_RELATIVE_HEIGHT,Z_ABSOLUTE_HEIGHT,Z_FIXED_SURFACE_RELATIVE_HEIGHT,Z_FIXED_ABSOLUTE_HEIGHT,Z_RELATIVE_TO_GROUND_AND_BUILDINGS,Z_SMOOTH_RELATIVE_TO_HIGHEST_LAYER};
enum {MODELCONDITION_OVER_WATER=100};using PathfindLayerEnum=int;
enum {LOCO_LEGS_TWO,LOCO_CLIMBER,LOCO_WHEELS_FOUR,LOCO_MOTORCYCLE,LOCO_TREADS,LOCO_HOVER,LOCO_WINGS,LOCO_THRUST,LOCO_OTHER};
struct Pathfind {bool bad=false;int calls=0;bool validMovementTerrain(int,void*,const Coord3D*){return ++calls==1 || !bad;}} pathfind;
struct AIManager {Pathfind* pathfinder(){return &pathfind;}} ai;auto TheAI=&ai;
struct LocomotorTemplate {
 float m_maxSpeed,m_maxSpeedDamaged,m_maxTurnRate,m_maxTurnRateDamaged,m_acceleration,m_accelerationDamaged,m_braking;
 float m_wanderWidthFactor,m_wanderLengthFactor;
 bool downhill=false,airborne=false,stick=false,friction=false;
 float m_minTurnSpeed=0.833333333f,m_turnPivotOffset=0;bool m_canMoveBackward=true;float m_minSpeed=0,m_closeEnoughDist=1,m_preferredHeight=0,m_preferredHeightDamping=1;
 bool m_isCloseEnoughDist3D=false;int m_appearance=LOCO_LEGS_TWO,m_surfaces=0;
 float m_lift=0,m_liftDamaged=0,m_speedLimitZ=999999.0f,m_ultraAccurateSlideIntoPlaceFactor=0;int m_behaviorZ=Z_NO_Z_MOTIVE_FORCE;
};
struct Locomotor {
 const LocomotorTemplate* m_template;float m_brakingFactor,m_maxLift,m_maxSpeed,m_maxAccel,m_maxBraking,m_maxTurnRate,m_closeEnoughDist,m_preferredHeight,m_preferredHeightDamping,m_angleOffset,m_offsetIncrement;
 unsigned m_flags,m_donutTimer;
 Locomotor(const LocomotorTemplate*);
 void setFlag(int f,bool v){if(v)m_flags|=1u<<f;else m_flags&=~(1u<<f);}bool getFlag(int f)const{return m_flags&(1u<<f);}
 float getMinSpeed(){return m_template->m_minSpeed;}float getTurnPivotOffset(){return m_template->m_turnPivotOffset;}
 bool getIsDownhillOnly(){return m_template->downhill;}bool getAllowMotiveForceWhileAirborne(){return m_template->airborne;}
 float getMaxSpeedForCondition(int)const;float getMaxTurnRate(int)const;float getMaxAcceleration(int)const;float getBraking()const;
 void locoUpdate_moveTowardsAngle(Object*,float);int rotateTowardsPosition(Object*,const Coord3D&,float* = nullptr);
 int rotateObjAroundLocoPivot(Object*,const Coord3D&,float,float* = nullptr);
 void locoUpdate_moveTowardsPosition(Object*,const Coord3D&,float,float,bool*);
 void moveTowardsPositionWheels(Object*,PhysicsBehavior*,const Coord3D&,float,float);
 void moveTowardsPositionLegs(Object*,PhysicsBehavior*,const Coord3D&,float,float);
 void maintainCurrentPositionOther(Object*,PhysicsBehavior*);
 Coord3D m_maintainPos;
 float getPreferredHeightDamping()const{return m_preferredHeightDamping;}
 float getMaxLift(int)const;bool handleBehaviorZ(Object*,PhysicsBehavior*,const Coord3D&);
 float calcLiftToUseAtPt(Object*,PhysicsBehavior*,float,float,float);float getSurfaceHtAtPt(float,float);
 void moveTowardsPositionHover(Object*,PhysicsBehavior*,const Coord3D&,float,float);
 void moveTowardsPositionOther(Object*,PhysicsBehavior*,const Coord3D&,float,float);
 void maintainCurrentPositionHover(Object*,PhysicsBehavior*);bool locoUpdate_maintainCurrentPosition(Object*);
#define MSTUB(name) void name(Object*,PhysicsBehavior*){std::abort();}
 MSTUB(maintainCurrentPositionThrust) MSTUB(maintainCurrentPositionLegs) MSTUB(maintainCurrentPositionWheels) MSTUB(maintainCurrentPositionTreads) MSTUB(maintainCurrentPositionWings)
 bool fixInvalidPosition(Object*,PhysicsBehavior*){std::abort();}
#define STUB(name) void name(Object*,PhysicsBehavior*,const Coord3D&,float,float){std::abort();}
 void moveTowardsPositionTreads(Object*,PhysicsBehavior*,const Coord3D&,float,float);
 STUB(moveTowardsPositionClimb) STUB(moveTowardsPositionWings) STUB(moveTowardsPositionThrust)
};
'''
    code+=function(COMMON.read_text(),'Real normalizeAngle(')+'\n'
    header=(BASE/'Include/Common/GameCommon.h').read_text()
    code+=function(header,'inline Real stdAngleDiff(')+'\n'
    code+=function(source,'static Real calcSlowDownDist(')+'\n'
    for sig in ['Locomotor::Locomotor(const LocomotorTemplate* tmpl)',
                'Real Locomotor::getMaxSpeedForCondition(', 'Real Locomotor::getMaxTurnRate(',
                'Real Locomotor::getMaxAcceleration(', 'Real Locomotor::getBraking()',
                'void Locomotor::locoUpdate_moveTowardsAngle(', 'PhysicsTurningType Locomotor::rotateTowardsPosition(',
                'PhysicsTurningType Locomotor::rotateObjAroundLocoPivot(',
                'void Locomotor::locoUpdate_moveTowardsPosition(', 'void Locomotor::moveTowardsPositionLegs(',
                'void Locomotor::moveTowardsPositionWheels(', 'void Locomotor::moveTowardsPositionTreads(', 'void Locomotor::maintainCurrentPositionOther(',
                'Real Locomotor::getMaxLift(', 'void Locomotor::moveTowardsPositionHover(', 'void Locomotor::moveTowardsPositionOther(',
                'void Locomotor::maintainCurrentPositionHover(', 'Bool Locomotor::locoUpdate_maintainCurrentPosition(', 'Bool Locomotor::handleBehaviorZ(',
                'Real Locomotor::calcLiftToUseAtPt(', 'Real Locomotor::getSurfaceHtAtPt(']:code+=function(source,sig)+'\n'
    code+=r'''
void bits(float v){std::cout<<std::bit_cast<uint32_t>(v);}
int main(){
 unsigned short cw;asm volatile("fnstcw %0":"=m"(cw));cw&=~(0x300|0xc00);asm volatile("fldcw %0"::"m"(cw));
 float x,y,z,angle,goalx,goaly,goalz,pathdist,desired,width;int seed,variant,steps,wheels;float pivot;bool first=true;
 std::cout<<"[";
 while(std::cin>>seed>>variant>>x>>y>>z>>angle>>goalx>>goaly>>goalz>>pathdist>>desired>>width>>wheels>>pivot>>steps){
  seedRandom(seed,theGameLogicSeed);logic.frame=0;globals.m_gravity=-0.1f;terrain={variant>=10?5.0f:0.0f,variant>=10?0.02f:0.0f,variant>=10?-0.01f:0.0f};
  Object obj;obj.matrix.p={x,y,z};obj.setOrientation(angle);obj.body.damage=variant==1||variant==11;
  PhysicsBehavior p;p.obj=&obj;p.m_mass=5;p.data={0.15f,0.15f,0.0f,0.8f,2.0f,1.0f};obj.physics=&p;
  LocomotorTemplate t{2,1,0.2f,0.1f,0.1f,0.05f,0.1f,width,1};t.downhill=variant==4;t.airborne=variant==5;
  t.m_appearance=wheels==2?LOCO_TREADS:wheels?LOCO_WHEELS_FOUR:LOCO_LEGS_TWO;t.m_turnPivotOffset=pivot;
  if(variant>=10){t.m_appearance=LOCO_HOVER;t.m_surfaces=LOCOMOTORSURFACE_AIR;t.m_behaviorZ=Z_SURFACE_RELATIVE_HEIGHT;t.m_lift=0.3f;t.m_liftDamaged=0.2f;t.m_preferredHeight=30;t.airborne=true;if(variant==13){t.m_preferredHeightDamping=0.5f;t.m_speedLimitZ=0.8f;}}
  Locomotor loco(&t);loco.setFlag(NO_SLOW_DOWN_AS_APPROACHING_DEST,variant==7);Coord3D goal{goalx,goaly,goalz};
  if(!first)std::cout<<",";first=false;std::cout<<"{\"rng\":[";
  for(int j=0;j<6;j++){if(j)std::cout<<",";std::cout<<theGameLogicSeed[j];}
  std::cout<<"],\"frames\":[";
  for(int tick=0;tick<steps;tick++){
   logic.frame=tick;pathfind.calls=0;pathfind.bad=variant==9;p.stunned=variant==8 && tick<20;bool blocked=(variant==2||variant==14) && tick>20 && tick<40;
   if((variant==2||variant==14)&&tick==20){Coord3D f{40,-80,0};p.applyForce(&f);}
   Coord3D activeGoal=goal;if((variant==2||variant==14)&&tick>20&&tick<40)activeGoal={-20,140,0};
   if(variant==12&&tick>60){loco.locoUpdate_maintainCurrentPosition(&obj);}
   else if(variant==3&&tick>60){loco.setFlag(IS_BRAKING,false);loco.maintainCurrentPositionOther(&obj,&p);}
   else loco.locoUpdate_moveTowardsPosition(&obj,activeGoal,pathdist,desired,&blocked);
   p.stunned=false;p.update();if(tick)std::cout<<",";
   std::cout<<"{\"bits\":[";
   float values[]={obj.matrix.p.x,obj.matrix.p.y,obj.matrix.p.z,obj.matrix.angle,p.m_vel.x,p.m_vel.y,p.m_vel.z,p.m_prevAccel.x,p.m_prevAccel.y,p.m_prevAccel.z,loco.m_angleOffset,loco.m_offsetIncrement};
   for(int j=0;j<12;j++){if(j)std::cout<<",";bits(values[j]);}
   std::cout<<"],\"braking\":"<<(loco.getFlag(IS_BRAKING)?"true":"false")<<",\"object_braking\":"<<(obj.braking?"true":"false")<<",\"increasing\":"<<(loco.getFlag(OFFSET_INCREASING)?"true":"false")<<",\"turning\":"<<p.turning<<",\"blocked\":"<<(blocked?"true":"false")<<",\"motive_expires\":"<<p.m_motiveForceExpires;
   if(wheels==2){std::cout<<",\"tread_factor\":";bits(loco.m_brakingFactor);}
   if(wheels==1){std::cout<<",\"wheel_bits\":[";bits(loco.m_brakingFactor);std::cout<<",";bits(obj.matrix.Row[0].X);std::cout<<",";bits(obj.matrix.Row[1].X);std::cout<<"],\"backwards\":"<<(loco.getFlag(MOVING_BACKWARDS)?"true":"false")<<",\"three_point\":"<<(loco.getFlag(DOING_THREE_POINT_TURN)?"true":"false")<<",\"donut\":"<<loco.m_donutTimer;}
   std::cout<<"}";
  }
  std::cout<<"]}";
 }
 std::cout<<"]\n";
}
'''
    build=ROOT/'target/reference/locomotor';build.mkdir(parents=True,exist_ok=True)
    (build/'oracle.cpp').write_text(code)
    flags=['-std=c++20','-O0','-mfpmath=387','-frounding-math','-ffp-contract=off','-fwrapv','-fexcess-precision=fast']
    subprocess.run(['c++',*flags,str(build/'oracle.cpp'),'-o',str(build/'oracle')],check=True)
    cases=[]
    for angle in [0,0.7853981852531433,3.1415927410125732,-2.4]:
        for variant in range(9):
            cases.append(dict(seed=17,variant=variant,position=[50,70,20 if variant==5 else 0],angle=angle,
                              goal=[80,95,10 if variant==4 else 0],path_distance=999 if variant==6 else 0,
                              desired_speed=2,width=0.7 if variant==6 else 0,wheels=False,pivot=0,steps=120))
    for angle in [0,0.7853981852531433,3.1415927410125732,-2.4]:
        for pivot in [0,-0.5]:
            for variant in [0,1,2,3,5,7,8,9]:
                cases.append(dict(seed=17,variant=variant,position=[50,70,20 if variant==5 else 0],angle=angle,
                                  goal=[180,95,0],path_distance=999,desired_speed=2,width=0,wheels=True,pivot=pivot,steps=120))
    for angle in [0,0.7853981852531433,3.1415927410125732,-2.4]:
        for variant in range(10,15):
            for distance in [999,60]:
                cases.append(dict(seed=23,variant=variant,position=[50,70,12 if variant==13 else 0],angle=angle,goal=[180,95,0],
                                  path_distance=distance,desired_speed=2,width=0,wheels=False,pivot=0,steps=160))
    for angle in [0,3.1415927410125732]:
        for distance in [0,5,30,80]:
            cases.append(dict(seed=19,variant=0,position=[50,70,0],angle=angle,goal=[30,65,0],path_distance=distance,
                              desired_speed=2,width=0,wheels=True,pivot=-0.5,steps=120))
    for angle in [0,0.7853981852531433,3.1415927410125732,-2.4]:
        for variant in [0,1,2,3,7,8]:
            for distance in [999,60]:
                cases.append(dict(seed=29,variant=variant,position=[50,70,0],angle=angle,goal=[180,95,0],
                                  path_distance=distance,desired_speed=2,width=0,wheels=False,treads=True,pivot=0,steps=140))
    rows=[[c['seed'],c['variant'],*c['position'],c['angle'],*c['goal'],c['path_distance'],c['desired_speed'],c['width'],2 if c.get('treads') else int(c['wheels']),c['pivot'],c['steps']] for c in cases]
    expected=json.loads(subprocess.check_output([str(build/'oracle')],input='\n'.join(' '.join(map(str,r)) for r in rows),text=True))
    paths=[SRC,PHYSICS,RANDOM,COMMON,BASE/'Include/Common/GameCommon.h',mathbase/'matrix3d.h',mathbase/'matrix3d.cpp']
    return dict(evidence='whole original TWO_LEGS/FOUR_WHEELS ground controllers (zero minimum speed, planar Matrix3D pivot, NO_Z_MOTIVE_FORCE) and HOVER/Z_SURFACE_RELATIVE_HEIGHT lift on a sloped synthetic surface; synthetic terrain projection binding and original force physics; not stock executable',
                flags=flags,source_sha256={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in paths},
                cases=[dict(**c,expected=e) for c,e in zip(cases,expected,strict=True)])

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--check',action='store_true');args=p.parse_args();result=generate()
    if args.check:
        if result!=json.loads(OUT.read_text()):raise SystemExit('Locomotor vectors differ')
        print(f"Locomotor source vectors match ({len(result['cases'])} cases).")
    else:
        OUT.write_text(json.dumps(result,indent=2)+'\n');print(f'Wrote {OUT.relative_to(ROOT)}')
