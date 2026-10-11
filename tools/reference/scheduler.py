#!/usr/bin/env python3
"""Original resident heap/wake methods with synthetic module lifetimes/dispatch."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
BASE = ROOT/'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code/GameEngine'
SOURCES = {
    'logic': BASE/'Source/GameLogic/System/GameLogic.cpp',
    'header': BASE/'Include/GameLogic/Module/UpdateModule.h',
    'update': BASE/'Source/GameLogic/Object/Update/UpdateModule.cpp',
    'ai': BASE/'Source/GameLogic/Object/Update/AIUpdate.cpp',
}
OUT = ROOT/'tools/reference/scheduler_vectors.json'

def function(text, signature, end='\n}'):
    start = text.index(signature)
    return text[start:text.index(end, start)+len(end)]

def generate():
    src = {key:path.read_text() for key,path in SOURCES.items()}
    src['header'] = src['header'][src['header'].index('class UpdateModule :'):]
    code = r'''
#include <cstdint>
#include <vector>
#include <iostream>
#include <algorithm>
using Int=int32_t;using UnsignedInt=uint32_t;using Bool=bool;
using UpdateSleepTime=int32_t; using SleepyUpdatePhase=uint32_t;
const Int UPDATE_SLEEP_NONE=1,UPDATE_SLEEP_FOREVER=0x3fffffff;
#define UPDATE_SLEEP(x) ((UpdateSleepTime)(x))
#define DEBUG_ASSERTCRASH(x,y) ((void)0)
#define DEBUG_CRASH(x) ((void)0)
#define RELEASE_CRASH(x) ((void)0)
#define USE_PERF_TIMER(x) ((void)0);
#define UPDATEMODULE_FRIEND_DECLARATOR
#define SLEEPY_AI
struct GameLogic; GameLogic *TheGameLogic;
struct Object { bool registered=false; bool isInList(void*){return registered;} };
struct UpdateModule {
  UnsignedInt m_nextCallFrameAndPhase=0;
  Int m_indexInLogic=-1;
  SleepyUpdatePhase phase;
  Int id;
  Object obj;
  Object *getObject(){return &obj;}
  SleepyUpdatePhase getUpdatePhase()const{return phase;}
  UpdateSleepTime getWakeFrame()const;
  void setWakeFrame(Object*,UpdateSleepTime);
'''
    for name in ['friend_getPriority()', 'friend_getNextCallFrame()',
                 'friend_getNextCallPhase()', 'friend_setNextCallFrame(',
                 'friend_getIndexInLogic()', 'friend_setIndexInLogic(']:
        # Include the complete original inline definition and its return type.
        offset=src['header'].index(name)
        start=src['header'].rfind('UPDATEMODULE_FRIEND_DECLARATOR',0,offset)
        code += function(src['header'][start:], 'UPDATEMODULE_FRIEND_DECLARATOR', '\n\t}')+'\n'
    code += r'''
};
using UpdateModulePtr=UpdateModule*;
struct GameLogic {
  UnsignedInt now=0; Int m_objList=0;
  std::vector<UpdateModulePtr> m_sleepyUpdates;
  UpdateModulePtr m_curUpdateModule=nullptr;
  UnsignedInt getFrame()const{return now;}
  void validateSleepyUpdate()const{}
  Int rebalanceParentSleepyUpdate(Int);
  Int rebalanceChildSleepyUpdate(Int);
  void rebalanceSleepyUpdate(Int);
  void remakeSleepyUpdate();
  void pushSleepyUpdate(UpdateModulePtr);
  UpdateModulePtr peekSleepyUpdate()const;
  void popSleepyUpdate();
  void eraseSleepyUpdate(Int);
  void friend_awakenUpdateModule(Object*,UpdateModulePtr,UnsignedInt);
};
struct AIUpdateInterface:UpdateModule {
  bool m_isInUpdate=false;
  void wakeUpNow();
};
'''
    for signature in ['inline Bool isLowerPriority(',
                      'Int GameLogic::rebalanceParentSleepyUpdate(',
                      'Int GameLogic::rebalanceChildSleepyUpdate(',
                      'void GameLogic::rebalanceSleepyUpdate(',
                      'void GameLogic::remakeSleepyUpdate()',
                      'void GameLogic::pushSleepyUpdate(',
                      'UpdateModulePtr GameLogic::peekSleepyUpdate()',
                      'void GameLogic::popSleepyUpdate()',
                      'void GameLogic::eraseSleepyUpdate(',
                      'void GameLogic::friend_awakenUpdateModule(']:
        body = function(src['logic'],signature)
        if signature == 'Int GameLogic::rebalanceChildSleepyUpdate(':
            # Original author preserved this index-based alternative. The active
            # pointer branch forms out-of-bounds pointers rejected by modern STL.
            body = body.replace('#if 1', '#if 0')
        code += body+'\n'
    for signature in ['UpdateSleepTime UpdateModule::getWakeFrame()',
                      'void UpdateModule::setWakeFrame(']:
        code += function(src['update'],signature)+'\n'
    code += function(src['ai'],'void AIUpdateInterface::wakeUpNow()')+'\n'
    # Registration and dispatch are selected fragments of much larger routines;
    # construction/list membership, disabled flags and update return values are
    # synthetic. Heap mutation/wake methods above are complete original bodies.
    registration=src['logic'].split('// that didn\'t bother to call setWakeFrame() in its ctor.')[1]
    registration=registration[:registration.index('pushSleepyUpdate(u);')+len('pushSleepyUpdate(u);')]
    # Use the actual following statements, excluding the preceding comment tail.
    registration=registration[registration.index('if (when == 0)'):]
    registration=registration.replace('#endif','').replace('pushSleepyUpdate(u);','g.pushSleepyUpdate(u);')+'\n}'
    dispatch=src['logic'].split('sleepLen = u->update();')[1]
    dispatch=dispatch[:dispatch.index('rebalanceSleepyUpdate(0);')+len('rebalanceSleepyUpdate(0);')]
    # The enabled path clears current; skip the outer disabled-flag block brace.
    # Extract the exact independent rescheduling fragment instead of unrelated
    # GameLogic::UPDATE braces/timers. Release sleep fallback is also extracted.
    fallback=dispatch[:dispatch.index('m_curUpdateModule = NULL;')]
    reschedule=dispatch[dispatch.index('u->friend_setNextCallFrame(now + sleepLen);'):]
    code += r'''
void record(GameLogic &g,std::vector<AIUpdateInterface> &modules, Int result) {
  std::cout<<"{\"result\":"<<result<<",\"heap\":[";
  for(size_t i=0;i<g.m_sleepyUpdates.size();++i){if(i)std::cout<<",";std::cout<<g.m_sleepyUpdates[i]->id;}
  std::cout<<"],\"current\":";
  if(g.m_curUpdateModule)std::cout<<g.m_curUpdateModule->id;else std::cout<<"null";
  std::cout<<",\"modules\":[";
  for(size_t i=0;i<modules.size();++i) {
    if(i)std::cout<<",";auto &u=modules[i];
    std::cout<<"["<<u.friend_getPriority()<<","<<u.friend_getIndexInLogic()<<","<<u.getWakeFrame()<<"]";
  }
  std::cout<<"]}";
}
int main(){
  Int cases;std::cin>>cases;std::cout<<"[";
  for(Int c=0;c<cases;++c){
    if(c)std::cout<<",";
    GameLogic g;TheGameLogic=&g;
    Int count,steps;std::cin>>count>>steps;
    std::vector<AIUpdateInterface> modules(count);
    for(Int i=0;i<count;++i){std::cin>>modules[i].phase;modules[i].id=i;}
    std::cout<<"[";
    for(Int step=0;step<steps;++step){
      if(step)std::cout<<",";
      Int op,id;UnsignedInt value;std::cin>>op>>g.now>>id>>value;
      Int result=-1;
      UpdateModulePtr u=&modules[id]; UnsignedInt now=g.now;
      if(op==0){
        u->obj.registered=true;
        if(now==0)now=1;
        UnsignedInt when=u->friend_getNextCallFrame();
'''+registration+r'''
      }else if(op==1)g.friend_awakenUpdateModule(u->getObject(),u,value);
      else if(op==2){g.eraseSleepyUpdate(u->friend_getIndexInLogic());u->obj.registered=false;}
      else if(op==3){
        if(!g.m_sleepyUpdates.empty()){result=g.peekSleepyUpdate()->id;g.peekSleepyUpdate()->getObject()->registered=false;g.popSleepyUpdate();}
      }else if(op==4){
        if(!g.m_sleepyUpdates.empty() && g.peekSleepyUpdate()->friend_getNextCallFrame()<=now){
          g.m_curUpdateModule=g.peekSleepyUpdate();result=g.m_curUpdateModule->id;
          modules[result].m_isInUpdate=true;
        }
      }else if(op==5){
        u=g.m_curUpdateModule;
        UpdateSleepTime sleepLen=value;
'''+fallback+r'''
        modules[u->id].m_isInUpdate=false;
        g.m_curUpdateModule=nullptr;
'''+reschedule.replace('rebalanceSleepyUpdate(0);','g.rebalanceSleepyUpdate(0);')+r'''
      }else if(op==6){if(!g.m_sleepyUpdates.empty())g.remakeSleepyUpdate();}
      else if(op==7)u->setWakeFrame(u->getObject(),value);
      else if(op==8)modules[id].wakeUpNow();
      record(g,modules,result);
    }
    std::cout<<"]";
  }
  std::cout<<"]";
}
'''
    cases = [
        {'name':'equal_priority_resident_heap', 'phases':[2]*5,
         'steps':[[0,0,i,0] for i in range(5)]+sum(([[4,1,0,0],[5,1,0,1]] for _ in range(5)),[])+[[6,1,0,0]]+[[3,1,0,0]]*6},
        {'name':'phase_order_registration', 'phases':[3,2,1,0],
         'steps':[[0,0,i,0] for i in range(4)]+[[4,0,0,0]]+sum(([[4,1,0,0],[5,1,0,5]] for _ in range(4)),[])},
        {'name':'wake_before_registration_and_due_now_guard', 'phases':[2,2,2],
         'steps':[[7,0,0,20],[0,0,0,0],[0,0,1,0],[0,0,2,0],[1,1,1,2],[8,1,0,0],[4,1,0,0],[7,1,1,50],[5,1,0,0],[4,2,0,0],[5,2,0,20],[8,2,1,0],[6,2,0,0]]},
        {'name':'arbitrary_erase_rebalance_and_reregister', 'phases':[2]*7,
         'steps':sum(([[1,0,i,t],[0,0,i,0]] for i,t in enumerate([7,2,5,4,9,3,6])),[])+[[2,1,1,0],[2,1,4,0],[1,1,4,1],[0,1,4,0],[1,1,0,1],[1,1,5,20],[6,1,0,0]]+[[3,1,0,0]]*6},
        {'name':'packed_saturation_unsigned_wake_and_negative_sleep', 'phases':[0,1,2,3],
         'steps':sum(([[1,0,i,0xffffffff],[0,0,i,0]] for i in range(4)),[])+[[1,1,2,1],[4,1,0,0],[7,1,2,100],[5,1,0,0xffffffff],[4,2,0,0],[5,2,0,1],[8,1,0,0]]},
        {'name':'late_registration_and_sleeping_ai_wake', 'phases':[2,2],
         'steps':[[0,30,0,0],[1,30,1,100],[0,30,1,0],[8,30,1,0],[4,30,0,0],[8,30,0,0],[5,30,0,10],[4,31,0,0],[5,31,0,3],[8,31,0,0],[4,32,0,0],[5,32,0,1]]},
    ]
    raw=[str(len(cases))]
    for c in cases:
        raw.append(f"{len(c['phases'])} {len(c['steps'])}")
        raw.append(' '.join(map(str,c['phases'])))
        raw.extend(' '.join(map(str,step)) for step in c['steps'])
    build=ROOT/'target/reference/scheduler';build.mkdir(parents=True,exist_ok=True)
    (build/'oracle.cpp').write_text(code)
    flags=['-std=c++20','-O0','-fwrapv','-fno-strict-aliasing']
    subprocess.run(['c++',*flags,str(build/'oracle.cpp'),'-o',str(build/'oracle')],check=True)
    values=json.loads(subprocess.check_output([str(build/'oracle')],input='\n'.join(raw),text=True))
    for c,v in zip(cases,values):c['expected']=v
    return {'evidence':'source-derived original heap/wake methods (preserved index child branch) and registration/reschedule fragments; synthetic modules/dispatch; not stock executable',
            'source_sha256':{key:hashlib.sha256(path.read_bytes()).hexdigest() for key,path in SOURCES.items()},
            'flags':flags,'operations':['register','awaken','erase','pop','begin_due','finish_update','remake','set_wake_delay','wake_ai'],'cases':cases}

if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--check',action='store_true');args=parser.parse_args()
    data=generate()
    if args.check:
        if data!=json.loads(OUT.read_text()):raise SystemExit('scheduler vectors differ')
        print(f"Scheduler source vectors match ({len(data['cases'])} cases).")
    else:
        OUT.write_text(json.dumps(data,indent=2)+'\n');print(f'Wrote {OUT.relative_to(ROOT)}')
