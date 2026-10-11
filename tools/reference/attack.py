#!/usr/bin/env python3
"""Selected non-turret/aligned attack branches with ORIGINAL state/weapon methods."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
sys.dont_write_bytecode = True
import combat
import state_machine

ROOT=Path(__file__).resolve().parents[2]
SOURCE=ROOT/'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code/GameEngine/Source/GameLogic/AI/AIStates.cpp'
OUT=ROOT/'tools/reference/attack_vectors.json'

def generate():
    combat_metadata=combat.generate();state_metadata=state_machine.generate()
    # Reuse generated isolated methods, not duplicated/retyped implementations.
    weapon=(ROOT/'target/reference/combat/oracle.cpp').read_text().split('int main()')[0]
    weapon=weapon.replace('struct Object { bool isReloadTimeShared() const { return false; } } sourceObject;',r'''
struct Weapon; struct AI;
struct Info { bool m_attackCommonTarget=false; } info;
struct Prototype { Info *getTemplateInfo(){return &info;} } prototype;
struct Team {
  Prototype *getPrototype(){return &prototype;}
  void *getTeamTargetObject(){return nullptr;}
  void setTeamTargetObject(void*){}
} team;
struct Object {
  bool dead=false; unsigned flags=0;
  bool isReloadTimeShared() const {return false;}
  bool isEffectivelyDead() const {return dead;}
  bool hasAnyWeapon() const {return true;}
  Real getOrientation() const{return 0;}
  unsigned getID() const {return 1;}
  AI *getAI();
  Weapon *getCurrentWeapon(int *slot=nullptr);
  void setStatus(unsigned mask){flags|=mask;}
  void clearStatus(unsigned mask){flags&=~mask;}
  void setFiringConditionForCurrentWeapon(){}
  void fireCurrentWeapon(Object*);
  void preFireCurrentWeapon(Object*){}
  Team *getTeam(){return &team;}
} sourceObject,victimObject;
float fixtureAngle=0,fixtureAimDelta=0;
bool fixturePreventing=false,fixtureShot=false;
''')
    weapon=weapon.replace('WeaponTemplate *m_template;', 'Real getAimDelta() const {return fixtureAimDelta;}\n  void setPreAttackFinishedFrame(unsigned v){m_whenPreAttackFinished=v;}\n  WeaponTemplate *m_template;')
    sm=(ROOT/'target/reference/state_machine/oracle.cpp').read_text().split('void record(')[0]
    start=sm.index('struct Clock ');end=sm.index('struct StIncrementer',start)
    sm=sm[:start]+sm[end:]
    sm=sm.replace('Int onEnter()', 'virtual Int onEnter()').replace('Int update()', 'virtual Int update()').replace('void onExit(Int)', 'virtual void onExit(Int)')
    text=SOURCE.read_text()
    aim_enter=combat.function(text,'StateReturnType AIAttackAimAtTargetState::onEnter()')
    aim_enter=aim_enter[:aim_enter.index('//\tif (!victim)')] + aim_enter[aim_enter.index('m_setLocomotor = false;'):]
    aim_update=combat.function(text,'StateReturnType AIAttackAimAtTargetState::update()')
    prefix=aim_update[:aim_update.index('WhichTurretType tur')]
    branch=aim_update[aim_update.index('// no else here!'):aim_update.index('if (source->isDisabledByType')]
    aim_update=prefix+branch+'\nreturn STATE_CONTINUE;\n}'
    fire_update=combat.function(text,'StateReturnType AIAttackFireWeaponState::update()')
    fire_update=fire_update[:fire_update.index('\n\t/**')]+'\nobj->setFiringConditionForCurrentWeapon();\nobj->fireCurrentWeapon(victim);\nm_att->notifyFired();\nreturn STATE_SUCCESS;\n}'
    code=weapon+sm+r'''
#define MAKE_OBJECT_STATUS_MASK(x) (x)
#define MAKE_OBJECT_STATUS_MASK2(x,y) ((x)|(y))
const unsigned OBJECT_STATUS_IS_AIMING_WEAPON=1,OBJECT_STATUS_IS_FIRING_WEAPON=2,OBJECT_STATUS_IGNORING_STEALTH=4;
const unsigned MM_Action_Attack=0,MAA_Action_Ok=1;
using WeaponSlotType=int;using StateExitType=int;
using AIUpdateInterface=AI;
struct Coord3D{} coord;
struct Locomotor{Real getMinSpeed(){return 0;}} loco;
struct AI {
  Locomotor *getCurLocomotor(){return &loco;}
  void setLocomotorGoalOrientation(Real){}
  void setLocomotorGoalPositionExplicit(Coord3D){}
  void setLocomotorGoalNone(){}
  void addTargeter(unsigned,bool){}
  bool isTemporarilyPreventingAimSuccess(){return fixturePreventing;}
  unsigned getMoodMatrixActionAdjustment(unsigned){return MAA_Action_Ok;}
} ai;
struct Partition {
  Real getRelativeAngle2D(Object*,Object*){return fixtureAngle;}
  Real getRelativeAngle2D(Object*,const Coord3D*){return fixtureAngle;}
} partition;
Partition *ThePartitionManager=&partition;
Weapon *fixtureWeapon;
AI *Object::getAI(){return &ai;}
Weapon *Object::getCurrentWeapon(int *slot){if(slot)*slot=0;return fixtureWeapon;}
void Object::fireCurrentWeapon(Object*){fixtureWeapon->fired();fixtureShot=true;}
const Coord3D *position(Object*){return &coord;}
struct AttackInfo { bool isAttackingObject(){return true;} void notifyFired(){} } attackInfo;
struct AIAttackAimAtTargetState:State {
  bool m_canTurnInPlace=false,m_setLocomotor=false,m_isAttackingObject=true;
  Object *getMachineOwner(){return &sourceObject;}
  Object *getMachineGoalObject(){return &victimObject;}
  const Coord3D *getMachineGoalPosition(){return &coord;}
  Int onEnter() override;Int update() override;void onExit(Int) override;
};
struct AIAttackFireWeaponState:State {
  AttackInfo *m_att=&attackInfo;
  Object *getMachineOwner(){return &sourceObject;}
  Object *getMachineGoalObject(){return &victimObject;}
  Int onEnter() override;Int update() override;void onExit(Int) override;
};
'''
    # This fallback branch compiles but is excluded by turn-in-place fixture.
    code=code.replace('unsigned getID() const {return 1;}', 'unsigned getID() const {return 1;}\n  const struct Coord3D *getPosition();')
    code+='\nconst Coord3D *Object::getPosition(){return &coord;}\n'
    code+='\n'+aim_enter+'\n'+aim_update+'\n'+combat.function(text,'void AIAttackAimAtTargetState::onExit(')
    code+='\n'+combat.function(text,'StateReturnType AIAttackFireWeaponState::onEnter()')+'\n'+fire_update+'\n'+combat.function(text,'void AIAttackFireWeaponState::onExit(')
    code+=r'''
int main(){
  unsigned count;std::cin>>count;std::cout<<"[";
  for(unsigned c=0;c<count;++c){
    if(c)std::cout<<",";
    unsigned ticks,delay,reload;float angle,delta;bool preventing;
    std::cin>>ticks>>delay>>reload>>angle>>delta>>preventing;
    fixtureAngle=angle;fixtureAimDelta=delta;fixturePreventing=preventing;
    sourceObject.flags=0;victimObject.dead=false;
    WeaponTemplate t{(Int)delay,(Int)delay,reload,3};Weapon w;w.m_template=&t;
    fixtureWeapon=&w;clockValue.frame=0;w.reloadWithBonus(&sourceObject,bonus,true);
    StateMachine m;AIAttackAimAtTargetState aim;AIAttackFireWeaponState fire;
    aim.id=2;aim.machine=&m;aim.m_successStateID=3;aim.m_failureStateID=EXIT_MACHINE_WITH_FAILURE;
    fire.id=3;fire.machine=&m;fire.m_successStateID=fire.m_failureStateID=2;
    m.states[2]=&aim;m.states[3]=&fire;m.m_defaultStateID=2;m.initDefaultState();
    std::cout<<"[";
    for(unsigned frame=0;frame<ticks;++frame){
      clockValue.frame=frame;fixtureShot=false;m.updateStateMachine();
      if(frame)std::cout<<",";
      std::cout<<"["<<frame<<","<<m.m_currentState->id<<","<<sourceObject.flags<<","<<fixtureShot<<","<<w.m_ammoInClip<<","<<w.m_whenWeCanFireAgain<<"]";
    }
    std::cout<<"]";
  }
  std::cout<<"]";
}
'''
    cases=[{'ticks':400,'delay':3,'reload':21,'angle':0,'aim_delta':0,'preventing':False},
           {'ticks':12,'delay':0,'reload':0,'angle':0,'aim_delta':0,'preventing':False},
           {'ticks':5,'delay':3,'reload':21,'angle':0.035,'aim_delta':0,'preventing':False},
           {'ticks':5,'delay':3,'reload':21,'angle':0,'aim_delta':0,'preventing':True},
           {'ticks':8,'delay':3,'reload':21,'angle':-0.04,'aim_delta':0.05,'preventing':False}]
    raw=[str(len(cases))]+[' '.join(map(str,[c[k] if k!='preventing' else int(c[k]) for k in ['ticks','delay','reload','angle','aim_delta','preventing']])) for c in cases]
    build=ROOT/'target/reference/attack';build.mkdir(parents=True,exist_ok=True)
    (build/'oracle.cpp').write_text(code)
    flags=['-std=c++20','-O0','-fwrapv','-fno-strict-aliasing','-mfpmath=387','-frounding-math','-ffp-contract=off']
    subprocess.run(['c++',*flags,str(build/'oracle.cpp'),'-o',str(build/'oracle')],check=True)
    values=json.loads(subprocess.check_output([str(build/'oracle')],input='\n'.join(raw),text=True))
    for c,v in zip(cases,values):c['expected']=v
    return {'evidence':'source-derived selected non-turret AI branches with fixture predicates, original state/weapon methods; not stock executable',
        'source_sha256':{**combat_metadata['source_sha256'], str(state_machine.SOURCE.relative_to(ROOT)):state_metadata['source_sha256'], str(SOURCE.relative_to(ROOT)):hashlib.sha256(SOURCE.read_bytes()).hexdigest(), str((SOURCE.parents[3]/'Include/GameLogic/AIStateMachine.h').relative_to(ROOT)):hashlib.sha256((SOURCE.parents[3]/'Include/GameLogic/AIStateMachine.h').read_bytes()).hexdigest()},'flags':flags,'cases':cases}

if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--check',action='store_true');args=parser.parse_args()
    data=generate()
    if args.check:
        if data!=json.loads(OUT.read_text()):raise SystemExit('attack vectors differ')
        print('Attack source vectors match (5 cases).')
    else:
        OUT.write_text(json.dumps(data,indent=2)+'\n');print(f'Wrote {OUT.relative_to(ROOT)}')
