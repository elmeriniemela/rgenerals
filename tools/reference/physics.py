#!/usr/bin/env python3
"""Whole original translation update with nonrotating/nonbouncing synthetic objects."""
import argparse
import hashlib
import json
import subprocess
from pathlib import Path
from geometry import function
ROOT=Path(__file__).resolve().parents[2]
SRC=ROOT/'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code/GameEngine/Source/GameLogic/Object/Update/PhysicsUpdate.cpp'
OUT=ROOT/'tools/reference/physics_vectors.json'


def harness():
    source=SRC.read_text()
    code=r'''
#include <cmath>
#include <cstdlib>
#include <cstdint>
#include <bit>
#include <iostream>
using Real=float;using Bool=bool;using Int=int;using UpdateSleepTime=unsigned;
#define USE_PERF_TIMER(a)
#define DEBUG_ASSERTCRASH(a,b) ((void)0)
#define DEBUG_CRASH(a) std::abort()
#define SLEEPY_PHYSICS
#define FALSE false
#define _isnan std::isnan
const unsigned UPDATE_SLEEP_NONE=1,UPDATE_SLEEP_FOREVER=0x3fffffff;
const int INVALID_ID=-1;
const int LOGICFRAMES_PER_SECOND=30;
const float PI=3.14159265359f;
template<class T> T sqr(T v) {return v*v;}
struct Coord3D {float x=0,y=0,z=0; void zero(){x=y=z=0;} };
struct Vector3 {float X,Y,Z;};
struct Matrix3D {
 Coord3D p;float angle=0;
 float Get_X_Translation()const{return p.x;}float Get_Y_Translation()const{return p.y;}float Get_Z_Translation()const{return p.z;}
 void Adjust_X_Translation(float v){p.x+=v;}void Adjust_Y_Translation(float v){p.y+=v;}void Adjust_Z_Translation(float v){p.z+=v;}
 void Set_Z_Translation(float v){p.z=v;}
 const Coord3D& Get_Translation()const{return p;}
 void Set_Translation(Coord3D v){p=v;}
 Vector3 Get_X_Vector()const{std::abort();}Vector3 Get_Z_Vector()const{std::abort();}
 float Get_Z_Rotation()const{return angle;}
 void Rotate_X(float){std::abort();}void Rotate_Y(float){std::abort();}void Rotate_Z(float){std::abort();}
};
enum {IS_IN_UPDATE,UPDATE_EVER_RUN,WAS_AIRBORNE_LAST_FRAME,HAS_PITCHROLLYAW,ALLOW_TO_FALL,IS_STUNNED,IS_IN_FREEFALL,STICK_TO_GROUND,ALLOW_BOUNCE,IMMUNE_TO_FALLING_DAMAGE,APPLY_FRICTION2D_WHEN_AIRBORNE};
enum {DISABLED_HELD,OBJECT_STATUS_BRAKING,KINDOF_PROJECTILE,OBJECT_STATUS_DECK_HEIGHT_OFFSET,DISABLED_FREEFALL,MODELCONDITION_FREEFALL,MODELCONDITION_STUNNED,MODELCONDITION_STUNNED_FLAILING,MODELCONDITION_SPLATTED,KINDOF_DRONE,DISABLED_UNMANNED,DAMAGE_FALLING,DEATH_SPLATTED,LOCOMOTORSET_TAXIING,LAYER_GROUND};
struct Globals {float m_gravity;} globals;auto TheGlobalData=&globals;
struct GameLogic {unsigned frame=0;unsigned getFrame(){return frame;}void destroyObject(void*){std::abort();}} logic;auto TheGameLogic=&logic;
struct Terrain {float base=0,sx=0,sy=0;float getLayerHeight(float x,float y,int){return base+x*sx+y*sy;}} terrain;auto TheTerrainLogic=&terrain;
struct Status {bool test(int)const{return false;}};
struct AI {int getCurLocomotorSetType(){return -1;}};
struct DamageInfo {struct {int m_damageType,m_deathType,m_sourceID;float m_amount,m_shockWaveAmount;} in;};
struct Object {
 Matrix3D matrix;Coord3D direction;bool held=false,braking=false;float falling=0;unsigned contacts=0;
 const Coord3D* getPosition()const{return &matrix.p;}
 const Matrix3D* getTransformMatrix()const{return &matrix;}
 void setTransformMatrix(Matrix3D* m){matrix=*m;}
 const Coord3D* getUnitDirectionVector2D()const{return &direction;}
 bool isAboveTerrain()const{return matrix.p.z-terrain.getLayerHeight(matrix.p.x,matrix.p.y,0)>0.0f;}
 bool isSignificantlyAboveTerrain()const{return matrix.p.z-terrain.getLayerHeight(matrix.p.x,matrix.p.y,0)>-(3*3)*globals.m_gravity;}
 bool isDisabledByType(int t)const{return t==DISABLED_HELD && held;}
 bool testStatus(int t)const{return t==OBJECT_STATUS_BRAKING && braking;}
 bool isKindOf(int)const{return false;}
 int getLayer()const{return LAYER_GROUND;}
 const Status& getStatusBits()const{static Status s;return s;}
 AI* getAI(){return nullptr;}
 float getCarrierDeckHeight()const{std::abort();}
 void clearModelConditionState(int){}void setModelConditionState(int){}
 void setDisabled(int){std::abort();}void clearDisabled(int){}
 void onCollide(void*,const Coord3D*,const Coord3D*){contacts++;}
 int getID()const{return 1;}
 void attemptDamage(DamageInfo* d){falling=d->in.m_amount;}
 bool isEffectivelyDead()const{return false;}void kill(){std::abort();}
};
struct PhysicsBehaviorModuleData {float m_forwardFriction,m_lateralFriction,m_aerodynamicFriction,m_ZFriction=0.8f,m_minFallSpeedForDamage,m_fallHeightDamageFactor,m_pitchRollYawFactor=2;bool m_killWhenRestingOnGround=false;};
struct PhysicsBehavior {
 Object* obj;PhysicsBehaviorModuleData data;Coord3D m_vel,m_accel,m_prevAccel;
 float m_mass=1,m_extraFriction=0,m_velMag=0,m_yawRate=0,m_pitchRate=0,m_rollRate=0;
 unsigned m_motiveForceExpires=0;uint32_t flags=0;void* m_pui=nullptr;
 int m_currentOverlap=INVALID_ID,m_previousOverlap=INVALID_ID;
 Object* getObject()const{return obj;}const PhysicsBehaviorModuleData* getPhysicsBehaviorModuleData()const{return &data;}
 bool getFlag(int n)const{return flags&(1u<<n);}void setFlag(int n,bool v){if(v)flags|=1u<<n;else flags&=~(1u<<n);}
 float getMass()const{return m_mass;}
 void setWakeFrame(Object*,unsigned){}
 void applyYPRDamping(float){}
 bool getIsStunned()const{return false;}void setStunned(bool){std::abort();}
 float getCenterOfMassOffset()const{return 0;}void setAngles(float,float,float){std::abort();}
 bool handleBounce(float,float,float,Coord3D* f){f->zero();return false;}
 void doBounceSound(Coord3D){}
 int getCurrentOverlap()const{return m_currentOverlap;}int getPreviousOverlap()const{return m_previousOverlap;}
 bool isMotive()const;void applyForce(const Coord3D*);void applyMotiveForce(const Coord3D*);
 void applyGravitationalForces();void applyFrictionalForces();
 float getForwardFriction()const;float getLateralFriction()const;float getAerodynamicFriction()const;
 UpdateSleepTime update();UpdateSleepTime calcSleepTime()const;
};
float Sin(float v){return sinf(v);}
'''
    # Constants are mechanically extracted, with their original expressions.
    for line in source.splitlines():
        if line.startswith(('const Real DEFAULT_', 'const Real MIN_', 'const Real MAX_', 'const Real STUN_', 'const Real INVALID_VEL_', 'const Int MOTIVE_')):
            code+=line+'\n'
    for sig in ['inline Bool isVerySmall3D(', 'inline Bool isZero3D(',
                'Real PhysicsBehavior::getAerodynamicFriction() const', 'Real PhysicsBehavior::getForwardFriction() const',
                'Real PhysicsBehavior::getLateralFriction() const', 'Bool PhysicsBehavior::isMotive() const',
                'void PhysicsBehavior::applyForce(', 'void PhysicsBehavior::applyMotiveForce(',
                'void PhysicsBehavior::applyGravitationalForces()', 'void PhysicsBehavior::applyFrictionalForces()',
                'UpdateSleepTime PhysicsBehavior::update()', 'UpdateSleepTime PhysicsBehavior::calcSleepTime() const']:
        code+=function(source,sig)
    return code


def generate():
    source=SRC.read_text()
    code=harness()
    code+=r'''
void bits(float v){std::cout<<std::bit_cast<uint32_t>(v);}
int main(){
 unsigned short c;asm volatile("fnstcw %0":"=m"(c));c&=~(0x300|0xc00);asm volatile("fldcw %0"::"m"(c));
 float x,y,z,angle,mass,gravity,ff,lf,af,minFall,factor,base,sx,sy,fx,fy,fz;int steps,held,braking,stick,fall,air,motive;
 bool first=true;std::cout<<"[";
 while(std::cin>>x>>y>>z>>angle>>mass>>gravity>>ff>>lf>>af>>minFall>>factor>>base>>sx>>sy>>steps>>held>>braking>>stick>>fall>>air>>fx>>fy>>fz>>motive){
  globals.m_gravity=gravity;terrain={base,sx,sy};Object obj;obj.matrix.p={x,y,z};obj.direction={cosf(angle),sinf(angle),0};obj.held=held;obj.braking=braking;
  PhysicsBehavior p;p.obj=&obj;p.m_mass=mass;p.data={ff,lf,af,0.8f,minFall,factor};
  p.setFlag(STICK_TO_GROUND,stick);p.setFlag(ALLOW_TO_FALL,fall);p.setFlag(APPLY_FRICTION2D_WHEN_AIRBORNE,air);
  if(!first)std::cout<<",";first=false;std::cout<<"[";
  for(int tick=0;tick<steps;tick++){
   logic.frame=tick;obj.falling=0;obj.contacts=0;
   if(tick==0||tick==30||tick==75){Coord3D f={fx,fy,fz};if(motive)p.applyMotiveForce(&f);else p.applyForce(&f);}
   unsigned sleep=p.update();if(tick)std::cout<<",";std::cout<<"{\"bits\":[";
   float values[]={obj.matrix.p.x,obj.matrix.p.y,obj.matrix.p.z,p.m_vel.x,p.m_vel.y,p.m_vel.z,p.m_accel.x,p.m_accel.y,p.m_accel.z,p.m_prevAccel.x,p.m_prevAccel.y,p.m_prevAccel.z,obj.falling};
   for(int i=0;i<13;i++){if(i)std::cout<<",";bits(values[i]);}
   std::cout<<"],\"sleep\":"<<sleep<<",\"landed\":"<<(obj.contacts?"true":"false")<<",\"motive_expires\":"<<p.m_motiveForceExpires<<",\"airborne\":"<<(p.getFlag(WAS_AIRBORNE_LAST_FRAME)?"true":"false")<<"}";
  }
  std::cout<<"]";
 }
 std::cout<<"]\n";
}
'''
    build=ROOT/'target/reference/physics';build.mkdir(parents=True,exist_ok=True)
    (build/'oracle.cpp').write_text(code)
    flags=['-std=c++20','-O0','-mfpmath=387','-frounding-math','-ffp-contract=off']
    subprocess.run(['c++',*flags,str(build/'oracle.cpp'),'-o',str(build/'oracle')],check=True)
    cases=[]
    for angle in [0,0.7853981852531433,-1.5707963705062866]:
        for variant in range(8):
            d=dict(mass=5,gravity=-0.1,forward_friction=0.15,lateral_friction=0.25,aerodynamic_friction=0.03,min_fall_speed=2.0,fall_damage_factor=1.0)
            inputs=dict(held=False,braking=False,stick_to_ground=False,allow_to_fall=False,friction_when_airborne=False)
            position=[50,70,10];plane=[10,0,0];force=[15,4,0];motive=False
            if variant==1:position[2]=80;force=[5,-2,0]
            if variant==2:plane=[0,0.05,0.08];position[2]=8.1
            if variant==3:inputs['held']=True
            if variant==4:inputs['braking']=True;force=[15,0,3]
            if variant==5:inputs['stick_to_ground']=True;position[2]=20
            if variant==6:motive=True
            if variant==7:d.update(forward_friction=2,lateral_friction=0,aerodynamic_friction=2);force=[0.001,0.002,0]
            cases.append(dict(position=position,angle=angle,definition=d,inputs=inputs,plane=plane,force=force,motive=motive,steps=120))
    rows=[]
    for c in cases:
        rows.append([*c['position'],c['angle'],*c['definition'].values(),*c['plane'],c['steps'],*map(int,c['inputs'].values()),*c['force'],int(c['motive'])])
    expected=json.loads(subprocess.check_output([str(build/'oracle')],input='\n'.join(' '.join(map(str,r)) for r in rows),text=True))
    return dict(evidence='whole original PhysicsBehavior force/friction/update/sleep routines; synthetic nonrotating/nonbouncing ground-layer objects; callbacks recorded; not stock executable',flags=flags,
                source_sha256={str(SRC.relative_to(ROOT)):hashlib.sha256(SRC.read_bytes()).hexdigest()},cases=[dict(**c,expected=e) for c,e in zip(cases,expected,strict=True)])


if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--check',action='store_true');args=p.parse_args();result=generate()
    if args.check:
        if result!=json.loads(OUT.read_text()):raise SystemExit('Physics vectors differ')
        print(f"Physics source vectors match ({len(result['cases'])} cases).")
    else:
        OUT.write_text(json.dumps(result,indent=2)+'\n');print(f'Wrote {OUT.relative_to(ROOT)}')
