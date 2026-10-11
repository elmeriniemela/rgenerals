#!/usr/bin/env python3
"""Whole original ground TWO_LEGS controller plus original force physics oracle."""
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
    code=code.replace('using Real=float;', 'using UnsignedInt=uint32_t;using Real=float;')
    code=code.replace('struct Globals {float m_gravity;}', 'struct Globals {float m_gravity;int m_movementPenaltyDamageState=1;}')
    code=code.replace('struct Object {', 'struct PhysicsBehavior;struct Body {int damage=0;int getDamageState(){return damage;}};struct GeometryInfo {float getBoundingCircleRadius(){std::abort();}};struct Object {\nPhysicsBehavior* physics;Body body;')
    code=code.replace(' bool isAboveTerrain()', '''
 PhysicsBehavior* getPhysics(){return physics;}
 Body* getBodyModule(){return &body;}
 float getOrientation(){return matrix.angle;}
 void setOrientation(float v){matrix.angle=v;direction={cosf(v),sinf(v),0};}
 void setPosition(const Coord3D* p){matrix.p=*p;}
 void setStatus(int t,bool v=true){if(t==OBJECT_STATUS_BRAKING)braking=v;}
 GeometryInfo getGeometryInfo(){return {};}
 bool isAboveTerrain()''')
    code=code.replace(' Coord3D p;float angle=0;', '''
 void Translate(float,float,float){std::abort();}void In_Place_Pre_Rotate_Z(float){std::abort();}
 void mul(Matrix3D,Matrix3D){std::abort();}Matrix3D(int=0){}
 Coord3D p;float angle=0;''')
    code=code.replace('bool getIsStunned()const{return false;}', 'bool stunned=false;bool getIsStunned()const{return stunned;}')
    code=code.replace(' Object* obj;PhysicsBehaviorModuleData', '''
 void setTurning(int v){turning=v;}int turning=0;
 float getForwardSpeed2D()const;void scrubVelocity2D(float);
 float getVelocityMagnitude(){return sqrtf(m_vel.x*m_vel.x+m_vel.y*m_vel.y+m_vel.z*m_vel.z);}
 Object* obj;PhysicsBehaviorModuleData''')
    code=code.replace('struct Status {bool test(int)const{return false;}};', 'struct Status {bool braking=false;bool test(int t)const{return t==OBJECT_STATUS_BRAKING && braking;}};')
    code=code.replace('static Status s;return s;', 'static Status s;s.braking=braking;return s;')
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
const float BIGNUM=99999.0f,PATHFIND_CELL_SIZE_F=10;
const int TURN_NONE=0,TURN_POSITIVE=1,TURN_NEGATIVE=-1,LOCOMOTORSURFACE_AIR=1,DONUT_TIME_DELAY_SECONDS=3;
enum {MAINTAIN_POS_IS_VALID,ULTRA_ACCURATE,IS_BRAKING,NO_SLOW_DOWN_AS_APPROACHING_DEST,OFFSET_INCREASING,ALLOW_INVALID_POSITION,IS_CLOSE_ENOUGH_DIST_3D};
enum {LOCO_LEGS_TWO,LOCO_CLIMBER,LOCO_WHEELS_FOUR,LOCO_MOTORCYCLE,LOCO_TREADS,LOCO_HOVER,LOCO_WINGS,LOCO_THRUST,LOCO_OTHER};
struct Pathfind {bool validMovementTerrain(int,void*,const Coord3D*){return true;}} pathfind;
struct AIManager {Pathfind* pathfinder(){return &pathfind;}} ai;auto TheAI=&ai;
struct LocomotorTemplate {
 float m_maxSpeed,m_maxSpeedDamaged,m_maxTurnRate,m_maxTurnRateDamaged,m_acceleration,m_accelerationDamaged,m_braking;
 float m_wanderWidthFactor,m_wanderLengthFactor;
 bool downhill=false,airborne=false,stick=false,friction=false;
 float m_minSpeed=0,m_closeEnoughDist=1,m_preferredHeight=0,m_preferredHeightDamping=1;
 bool m_isCloseEnoughDist3D=false;int m_appearance=LOCO_LEGS_TWO,m_surfaces=0;
};
struct Locomotor {
 const LocomotorTemplate* m_template;float m_brakingFactor,m_maxLift,m_maxSpeed,m_maxAccel,m_maxBraking,m_maxTurnRate,m_closeEnoughDist,m_preferredHeight,m_preferredHeightDamping,m_angleOffset,m_offsetIncrement;
 unsigned m_flags,m_donutTimer;
 Locomotor(const LocomotorTemplate*);
 void setFlag(int f,bool v){if(v)m_flags|=1u<<f;else m_flags&=~(1u<<f);}bool getFlag(int f)const{return m_flags&(1u<<f);}
 float getMinSpeed(){return m_template->m_minSpeed;}float getTurnPivotOffset(){return 0;}
 bool getIsDownhillOnly(){return m_template->downhill;}bool getAllowMotiveForceWhileAirborne(){return m_template->airborne;}
 float getMaxSpeedForCondition(int)const;float getMaxTurnRate(int)const;float getMaxAcceleration(int)const;float getBraking()const;
 void locoUpdate_moveTowardsAngle(Object*,float);int rotateTowardsPosition(Object*,const Coord3D&,float* = nullptr);
 int rotateObjAroundLocoPivot(Object*,const Coord3D&,float,float* = nullptr);
 void locoUpdate_moveTowardsPosition(Object*,const Coord3D&,float,float,bool*);
 void moveTowardsPositionLegs(Object*,PhysicsBehavior*,const Coord3D&,float,float);
 void maintainCurrentPositionOther(Object*,PhysicsBehavior*);
 bool handleBehaviorZ(Object*,PhysicsBehavior*,const Coord3D&){return false;}
 bool fixInvalidPosition(Object*,PhysicsBehavior*){std::abort();}
#define STUB(name) void name(Object*,PhysicsBehavior*,const Coord3D&,float,float){std::abort();}
 STUB(moveTowardsPositionClimb) STUB(moveTowardsPositionWheels) STUB(moveTowardsPositionTreads) STUB(moveTowardsPositionHover) STUB(moveTowardsPositionWings) STUB(moveTowardsPositionThrust) STUB(moveTowardsPositionOther)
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
                'void Locomotor::maintainCurrentPositionOther(']:code+=function(source,sig)+'\n'
    code+=r'''
void bits(float v){std::cout<<std::bit_cast<uint32_t>(v);}
int main(){
 unsigned short cw;asm volatile("fnstcw %0":"=m"(cw));cw&=~(0x300|0xc00);asm volatile("fldcw %0"::"m"(cw));
 float x,y,z,angle,goalx,goaly,goalz,pathdist,desired,width;int seed,variant,steps;bool first=true;
 std::cout<<"[";
 while(std::cin>>seed>>variant>>x>>y>>z>>angle>>goalx>>goaly>>goalz>>pathdist>>desired>>width>>steps){
  seedRandom(seed,theGameLogicSeed);logic.frame=0;globals.m_gravity=-0.1f;terrain={0,0,0};
  Object obj;obj.matrix.p={x,y,z};obj.setOrientation(angle);obj.body.damage=variant==1;
  PhysicsBehavior p;p.obj=&obj;p.m_mass=5;p.data={0.15f,0.15f,0.0f,0.8f,2.0f,1.0f};obj.physics=&p;
  LocomotorTemplate t{2,1,0.2f,0.1f,0.1f,0.05f,0.1f,width,1};t.downhill=variant==4;t.airborne=variant==5;
  Locomotor loco(&t);loco.setFlag(NO_SLOW_DOWN_AS_APPROACHING_DEST,variant==7);Coord3D goal{goalx,goaly,goalz};
  if(!first)std::cout<<",";first=false;std::cout<<"{\"rng\":[";
  for(int j=0;j<6;j++){if(j)std::cout<<",";std::cout<<theGameLogicSeed[j];}
  std::cout<<"],\"frames\":[";
  for(int tick=0;tick<steps;tick++){
   logic.frame=tick;p.stunned=variant==8 && tick<20;bool blocked=variant==2 && tick>20 && tick<40;
   if(variant==2&&tick==20){Coord3D f{40,-80,0};p.applyForce(&f);}
   Coord3D activeGoal=goal;if(variant==2&&tick>20&&tick<40)activeGoal={-20,140,0};
   if(variant==3&&tick>60){loco.setFlag(IS_BRAKING,false);loco.maintainCurrentPositionOther(&obj,&p);}
   else loco.locoUpdate_moveTowardsPosition(&obj,activeGoal,pathdist,desired,&blocked);
   p.stunned=false;p.update();if(tick)std::cout<<",";
   std::cout<<"{\"bits\":[";
   float values[]={obj.matrix.p.x,obj.matrix.p.y,obj.matrix.p.z,obj.matrix.angle,p.m_vel.x,p.m_vel.y,p.m_vel.z,p.m_prevAccel.x,p.m_prevAccel.y,p.m_prevAccel.z,loco.m_angleOffset,loco.m_offsetIncrement};
   for(int j=0;j<12;j++){if(j)std::cout<<",";bits(values[j]);}
   std::cout<<"],\"braking\":"<<(loco.getFlag(IS_BRAKING)?"true":"false")<<",\"object_braking\":"<<(obj.braking?"true":"false")<<",\"increasing\":"<<(loco.getFlag(OFFSET_INCREASING)?"true":"false")<<",\"turning\":"<<p.turning<<",\"blocked\":"<<(blocked?"true":"false")<<",\"motive_expires\":"<<p.m_motiveForceExpires<<"}";
  }
  std::cout<<"]}";
 }
 std::cout<<"]\n";
}
'''
    build=ROOT/'target/reference/locomotor';build.mkdir(parents=True,exist_ok=True)
    (build/'oracle.cpp').write_text(code)
    flags=['-std=c++20','-O0','-mfpmath=387','-frounding-math','-ffp-contract=off','-fwrapv']
    subprocess.run(['c++',*flags,str(build/'oracle.cpp'),'-o',str(build/'oracle')],check=True)
    cases=[]
    for angle in [0,0.7853981852531433,3.1415927410125732,-2.4]:
        for variant in range(9):
            cases.append(dict(seed=17,variant=variant,position=[50,70,20 if variant==5 else 0],angle=angle,
                              goal=[80,95,10 if variant==4 else 0],path_distance=999 if variant==6 else 0,
                              desired_speed=2,width=0.7 if variant==6 else 0,steps=120))
    rows=[[c['seed'],c['variant'],*c['position'],c['angle'],*c['goal'],c['path_distance'],c['desired_speed'],c['width'],c['steps']] for c in cases]
    expected=json.loads(subprocess.check_output([str(build/'oracle')],input='\n'.join(' '.join(map(str,r)) for r in rows),text=True))
    paths=[SRC,PHYSICS,RANDOM,COMMON,BASE/'Include/Common/GameCommon.h']
    return dict(evidence='whole original TWO_LEGS ground controller, zero pivot/minimum speed, NO_Z_MOTIVE_FORCE and valid ground position; original force physics; synthetic, not stock executable',
                flags=flags,source_sha256={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in paths},
                cases=[dict(**c,expected=e) for c,e in zip(cases,expected,strict=True)])

if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--check',action='store_true');args=p.parse_args();result=generate()
    if args.check:
        if result!=json.loads(OUT.read_text()):raise SystemExit('Locomotor vectors differ')
        print(f"Locomotor source vectors match ({len(result['cases'])} cases).")
    else:
        OUT.write_text(json.dumps(result,indent=2)+'\n');print(f'Wrote {OUT.relative_to(ROOT)}')
