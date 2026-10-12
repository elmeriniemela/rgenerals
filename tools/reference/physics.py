#!/usr/bin/env python3
"""Whole original PhysicsBehavior update on synthetic objects: translation, friction, rotation,
bouncing and kill-when-resting. Matrix3D methods are extracted from WWMath."""
import argparse
import hashlib
import json
import subprocess
from pathlib import Path
from geometry import function
ROOT=Path(__file__).resolve().parents[2]
SRC=ROOT/'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code/GameEngine/Source/GameLogic/Object/Update/PhysicsUpdate.cpp'
OUT=ROOT/'tools/reference/physics_vectors.json'
MATRIX=ROOT/'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code/Libraries/Source/WWVegas/WWMath/matrix3d.h'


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
#define WWINLINE inline
namespace WWMath {static float Atan2(float y,float x){return static_cast<float>(atan2(y,x));}}
struct Matrix3D {
 float Row[3][4];
 Matrix3D(){for(int r=0;r<3;r++)for(int c=0;c<4;c++)Row[r][c]=(r==c)?1.0f:0.0f;}
 void Make_Identity(){for(int r=0;r<3;r++)for(int c=0;c<4;c++)Row[r][c]=(r==c)?1.0f:0.0f;}
 float Get_X_Translation()const{return Row[0][3];}float Get_Y_Translation()const{return Row[1][3];}float Get_Z_Translation()const{return Row[2][3];}
 void Adjust_X_Translation(float v){Row[0][3]+=v;}void Adjust_Y_Translation(float v){Row[1][3]+=v;}void Adjust_Z_Translation(float v){Row[2][3]+=v;}
 void Set_Z_Translation(float v){Row[2][3]=v;}
 Vector3 Get_Translation()const{return {Row[0][3],Row[1][3],Row[2][3]};}
 void Set_Translation(const Vector3& v){Row[0][3]=v.X;Row[1][3]=v.Y;Row[2][3]=v.Z;}
 Vector3 Get_X_Vector()const{return {Row[0][0],Row[1][0],Row[2][0]};}
 Vector3 Get_Z_Vector()const{return {Row[0][2],Row[1][2],Row[2][2]};}
 float Get_Z_Rotation()const{return WWMath::Atan2(Row[1][0],Row[0][0]);}
 void Translate(float x,float y,float z);
 void Rotate_X(float);void Rotate_Y(float);void Rotate_Z(float);
 void In_Place_Pre_Rotate_X(float);void In_Place_Pre_Rotate_Y(float);void In_Place_Pre_Rotate_Z(float);
};
enum {IS_IN_UPDATE,UPDATE_EVER_RUN,WAS_AIRBORNE_LAST_FRAME,HAS_PITCHROLLYAW,ALLOW_TO_FALL,IS_STUNNED,IS_IN_FREEFALL,STICK_TO_GROUND,ALLOW_BOUNCE,IMMUNE_TO_FALLING_DAMAGE,APPLY_FRICTION2D_WHEN_AIRBORNE};
enum {DISABLED_HELD,OBJECT_STATUS_BRAKING,KINDOF_PROJECTILE,OBJECT_STATUS_DECK_HEIGHT_OFFSET,DISABLED_FREEFALL,MODELCONDITION_FREEFALL,MODELCONDITION_STUNNED,MODELCONDITION_STUNNED_FLAILING,MODELCONDITION_SPLATTED,KINDOF_DRONE,DISABLED_UNMANNED,DAMAGE_FALLING,DEATH_SPLATTED,LOCOMOTORSET_TAXIING,LAYER_GROUND};
struct Globals {float m_gravity,m_groundStiffness;} globals;auto TheGlobalData=&globals;
struct GameLogic {unsigned frame=0;unsigned getFrame(){return frame;}void destroyObject(void*){std::abort();}} logic;auto TheGameLogic=&logic;
struct Terrain {float base=0,sx=0,sy=0;float getLayerHeight(float x,float y,int){return base+x*sx+y*sy;}} terrain;auto TheTerrainLogic=&terrain;
struct Status {bool test(int)const{return false;}};
struct AI {int getCurLocomotorSetType(){return -1;}};
struct DamageInfo {struct {int m_damageType,m_deathType,m_sourceID;float m_amount,m_shockWaveAmount;} in;};
struct Object {
 Matrix3D matrix;Coord3D direction;mutable Coord3D cache;bool held=false,braking=false,track=false;float falling=0;unsigned contacts=0,kills=0;
 const Coord3D* getPosition()const{cache={matrix.Row[0][3],matrix.Row[1][3],matrix.Row[2][3]};return &cache;}
 const Matrix3D* getTransformMatrix()const{return &matrix;}
 void setTransformMatrix(const Matrix3D* m){matrix=*m;if(track){float a=matrix.Get_Z_Rotation();direction={cosf(a),sinf(a),0};}}
 const Coord3D* getUnitDirectionVector2D()const{return &direction;}
 bool isAboveTerrain()const{return matrix.Row[2][3]-terrain.getLayerHeight(matrix.Row[0][3],matrix.Row[1][3],0)>0.0f;}
 bool isSignificantlyAboveTerrain()const{return matrix.Row[2][3]-terrain.getLayerHeight(matrix.Row[0][3],matrix.Row[1][3],0)>-(3*3)*globals.m_gravity;}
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
 bool isEffectivelyDead()const{return false;}void kill(){kills++;}
};
struct PhysicsBehaviorModuleData {float m_forwardFriction,m_lateralFriction,m_aerodynamicFriction,m_ZFriction=0.8f,m_minFallSpeedForDamage,m_fallHeightDamageFactor,m_pitchRollYawFactor=2,m_centerOfMassOffset=0;bool m_killWhenRestingOnGround=false;};
struct PhysicsBehavior {
 Object* obj;PhysicsBehaviorModuleData data;Coord3D m_vel,m_accel,m_prevAccel;
 bool m_originalAllowBounce=false;float m_mass=1,m_extraFriction=0,m_velMag=0,m_yawRate=0,m_pitchRate=0,m_rollRate=0;
 unsigned m_motiveForceExpires=0;uint32_t flags=0;void* m_pui=nullptr;
 int m_currentOverlap=INVALID_ID,m_previousOverlap=INVALID_ID;
 Object* getObject()const{return obj;}const PhysicsBehaviorModuleData* getPhysicsBehaviorModuleData()const{return &data;}
 bool getFlag(int n)const{return flags&(1u<<n);}void setFlag(int n,bool v){if(v)flags|=1u<<n;else flags&=~(1u<<n);}
 float getMass()const{return m_mass;}
 void setWakeFrame(Object*,unsigned){}
 bool getIsStunned()const{return false;}void setStunned(bool){std::abort();}
 const Coord3D* getVelocity()const{return &m_vel;}void setAllowBouncing(bool b){setFlag(ALLOW_BOUNCE,b);}
 float getCenterOfMassOffset()const{return data.m_centerOfMassOffset;}
 void setAngles(Real,Real,Real);bool handleBounce(Real,Real,Real,Coord3D*);void applyYPRDamping(Real);
 void setPitchRate(Real);void setRollRate(Real);void setYawRate(Real);void testStunnedUnitForDestruction(){}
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
    matrix=MATRIX.read_text()
    for sig in ['WWINLINE void Matrix3D::Translate(float x,float y,float z)',
                'WWINLINE void Matrix3D::Rotate_X(float theta)','WWINLINE void Matrix3D::Rotate_Y(float theta)','WWINLINE void Matrix3D::Rotate_Z(float theta)',
                'WWINLINE void Matrix3D::In_Place_Pre_Rotate_X(float theta)','WWINLINE void Matrix3D::In_Place_Pre_Rotate_Y(float theta)','WWINLINE void Matrix3D::In_Place_Pre_Rotate_Z(float theta)']:
        code+=function(matrix,sig)
    for sig in ['Bool PhysicsBehavior::handleBounce(','void PhysicsBehavior::setPitchRate(','void PhysicsBehavior::setRollRate(','void PhysicsBehavior::setYawRate(',
                'void PhysicsBehavior::applyYPRDamping(','void PhysicsBehavior::setAngles(','inline Bool isVerySmall3D(', 'inline Bool isZero3D(',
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
 float x,y,z,angle,mass,gravity,ff,lf,af,minFall,factor,base,sx,sy,fx,fy,fz,stiff,yr,rr,pr,pry,com,extra;int steps,held,braking,stick,fall,air,motive,track,bounce,kill;
 bool first=true;std::cout<<"[";
 while(std::cin>>x>>y>>z>>angle>>mass>>gravity>>ff>>lf>>af>>minFall>>factor>>base>>sx>>sy>>steps>>held>>braking>>stick>>fall>>air>>fx>>fy>>fz>>motive>>track>>bounce>>kill>>stiff>>yr>>rr>>pr>>pry>>com>>extra){
  globals.m_gravity=gravity;globals.m_groundStiffness=stiff;terrain={base,sx,sy};Object obj;float ca=cosf(angle),sa=sinf(angle);obj.matrix.Row[0][0]=ca;obj.matrix.Row[0][1]=-sa;obj.matrix.Row[1][0]=sa;obj.matrix.Row[1][1]=ca;obj.matrix.Row[0][3]=x;obj.matrix.Row[1][3]=y;obj.matrix.Row[2][3]=z;obj.direction={ca,sa,0};obj.held=held;obj.braking=braking;obj.track=track;
  PhysicsBehavior p;p.obj=&obj;p.m_mass=mass;p.data={ff,lf,af,0.8f,minFall,factor,pry,com,(bool)kill};p.m_extraFriction=extra;p.setFlag(ALLOW_BOUNCE,bounce);if(yr||rr||pr){p.setYawRate(yr);p.setRollRate(rr);p.setPitchRate(pr);}
  p.setFlag(STICK_TO_GROUND,stick);p.setFlag(ALLOW_TO_FALL,fall);p.setFlag(APPLY_FRICTION2D_WHEN_AIRBORNE,air);
  if(!first)std::cout<<",";first=false;std::cout<<"[";
  for(int tick=0;tick<steps;tick++){
   logic.frame=tick;obj.falling=0;obj.contacts=0;
   if(tick==0||tick==30||tick==75){Coord3D f={fx,fy,fz};if(motive)p.applyMotiveForce(&f);else p.applyForce(&f);}
   unsigned sleep=p.update();if(tick)std::cout<<",";std::cout<<"{\"bits\":[";
   float values[]={obj.matrix.Row[0][3],obj.matrix.Row[1][3],obj.matrix.Row[2][3],p.m_vel.x,p.m_vel.y,p.m_vel.z,p.m_accel.x,p.m_accel.y,p.m_accel.z,p.m_prevAccel.x,p.m_prevAccel.y,p.m_prevAccel.z,obj.falling};
   for(int i=0;i<13;i++){if(i)std::cout<<",";bits(values[i]);}
   std::cout<<"],\"sleep\":"<<sleep<<",\"landed\":"<<(obj.contacts?"true":"false")<<",\"motive_expires\":"<<p.m_motiveForceExpires<<",\"airborne\":"<<(p.getFlag(WAS_AIRBORNE_LAST_FRAME)?"true":"false")<<",\"kills\":"<<obj.kills<<",\"bounce\":"<<(p.getFlag(ALLOW_BOUNCE)?"true":"false")<<",\"rotation\":[";
   for(int r=0;r<3;r++)for(int c2=0;c2<3;c2++){if(r||c2)std::cout<<",";bits(obj.matrix.Row[r][c2]);}
   std::cout<<"],\"rates\":[";bits(p.m_yawRate);std::cout<<",";bits(p.m_pitchRate);std::cout<<",";bits(p.m_rollRate);std::cout<<"]}";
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
            cases.append(dict(position=position,angle=angle,definition=d,inputs=inputs,plane=plane,force=force,motive=motive,steps=120,
                              extra=dict(track=0,stiffness=0.5,yaw=0,roll=0,pitch=0,extra_friction=0)))
    # Tumbling debris: bounce, rotation, resting kill, extra friction and damping.
    for angle in [0,0.7853981852531433,2.5]:
        for variant in range(8):
            d=dict(mass=5,gravity=-0.07111111,forward_friction=0.15,lateral_friction=0.15,aerodynamic_friction=0.0,min_fall_speed=2.0,fall_damage_factor=1.0,
                   allow_bounce=True,kill_when_resting=True,pitch_roll_yaw_factor=2.0,center_of_mass_offset=0.0,ground_stiffness=0.8)
            inputs=dict(held=False,braking=False,stick_to_ground=False,allow_to_fall=False,friction_when_airborne=False)
            position=[50,70,12];plane=[10,0,0];force=[2,-1,3]
            extra=dict(track=1,stiffness=0.8,yaw=0.12,roll=-0.2,pitch=0.15,extra_friction=0)
            if variant==1:position[2]=20;force=[-1,2,1]
            if variant==2:plane=[0,0.05,0.08];extra['yaw']=-0.3
            if variant==3:d['pitch_roll_yaw_factor']=1.0;extra['roll']=0.9
            if variant==4:d['center_of_mass_offset']=3.0;extra['pitch']=0.4
            if variant==5:d['center_of_mass_offset']=-2.0;extra['pitch']=-0.4;extra['extra_friction']=-0.002
            if variant==6:d['ground_stiffness']=0.3;extra['stiffness']=0.3;force=[1,1,5]
            if variant==7:d['allow_bounce']=False;extra['yaw']=0.0;extra['roll']=0.0;extra['pitch']=0.0
            cases.append(dict(position=position,angle=angle,definition=d,inputs=inputs,plane=plane,force=force,motive=False,steps=160,extra=extra))
    rows=[]
    for c in cases:
        base=list(c['definition'].values())[:7]
        e=c['extra'];d=c['definition']
        rows.append([*c['position'],c['angle'],*base,*c['plane'],c['steps'],*map(int,c['inputs'].values()),*c['force'],int(c['motive']),
                     e['track'],int(d.get('allow_bounce',False)),int(d.get('kill_when_resting',False)),e['stiffness'],e['yaw'],e['roll'],e['pitch'],
                     d.get('pitch_roll_yaw_factor',2.0),d.get('center_of_mass_offset',0.0),e['extra_friction']])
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
