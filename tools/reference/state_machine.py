#!/usr/bin/env python3
"""Extract original state transitions and compile callback/script test vectors."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT/'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code/GameEngine/Source/Common/StateMachine.cpp'
OUT = ROOT/'tools/reference/state_machine_vectors.json'

def function(text, signature):
    start = text.index(signature)
    return text[start:text.index('\n}',start)+2]

def generate():
    source = SOURCE.read_text()
    # Bindings intentionally do not reenter the machine. All transition/update
    # functions below are entire original bodies; debug-only code is disabled.
    code = r'''
#include <cstdint>
#include <vector>
#include <map>
#include <iostream>
using Int=int32_t; using UnsignedInt=uint32_t; using StateID=uint32_t;
using StateReturnType=int32_t;
const Int STATE_CONTINUE=0,STATE_SUCCESS=-1,STATE_FAILURE=-2;
const StateID MACHINE_DONE_STATE_ID=999998,INVALID_STATE_ID=999999;
const StateID EXIT_MACHINE_WITH_SUCCESS=9998,EXIT_MACHINE_WITH_FAILURE=9999;
const Int EXIT_NORMAL=0;
#define IS_STATE_SLEEP(x) ((x)>0)
#define STATE_SLEEP(x) ((Int)(x))
#define GET_STATE_SLEEP_FRAMES(x) ((UnsignedInt)(x))
#define DEBUG_CRASH(x) ((void)0)
#define DEBUG_ASSERTCRASH(x,y) ((void)0)
struct Clock { UnsignedInt frame=0; UnsignedInt getFrame() const { return frame; } } clockValue;
Clock *TheGameLogic=&clockValue;
struct StIncrementer { Int &v; StIncrementer(Int &x):v(x){++v;} ~StIncrementer(){--v;} };
struct StateMachine;
std::vector<std::vector<Int>> calls;
Int conditionBits=0;
struct State {
  struct TransitionInfo { Int (*test)(State*,void*); StateID toStateID; void *userData; };
  StateID id, m_successStateID, m_failureStateID;
  Int enterResult, updateResult;
  StateMachine *machine;
  std::vector<TransitionInfo> m_transitions;
  StateMachine *getMachine() { return machine; }
  Int onEnter() { calls.push_back({1,(Int)id}); return enterResult; }
  Int update() { calls.push_back({2,(Int)id}); return updateResult; }
  void onExit(Int) { calls.push_back({3,(Int)id}); }
  Int friend_checkForTransitions(Int);
  Int friend_checkForSleepTransitions(Int);
};
Int predicate(State *state,void *data) {
  auto bit=(Int)(intptr_t)data;
  calls.push_back({4,(Int)state->id,bit});
  return (conditionBits & (1<<bit)) != 0;
}
struct StateMachine {
  UnsignedInt m_sleepTill=0;
  State *m_currentState=nullptr;
  StateID m_defaultStateID;
  bool m_locked=false,m_defaultStateInited=false;
  std::map<StateID,State*> states;
  State *internalGetState(StateID id) { return states.at(id); }
  Int internalSetState(StateID);
  Int updateStateMachine();
  Int initDefaultState();
};
'''
    for signature in ['StateReturnType State::friend_checkForTransitions(',
                      'StateReturnType State::friend_checkForSleepTransitions(',
                      'StateReturnType StateMachine::internalSetState(',
                      'StateReturnType StateMachine::updateStateMachine()',
                      'StateReturnType StateMachine::initDefaultState()']:
        code += '\n'+function(source,signature)
    code += r'''
void record(Int result, StateMachine &m) {
  std::cout << "{\"result\":" << result << ",\"current\":";
  if (m.m_currentState) std::cout<<m.m_currentState->id; else std::cout<<"null";
  std::cout << ",\"sleep_till\":" << m.m_sleepTill << ",\"calls\":[";
  for (size_t i=0;i<calls.size();++i) {
    if(i)std::cout<<","; std::cout<<"[";
    for(size_t j=0;j<calls[i].size();++j) { if(j)std::cout<<",";std::cout<<calls[i][j]; }
    std::cout<<"]";
  }
  std::cout<<"]}";
  calls.clear();
}
int main() {
  Int caseCount; std::cin>>caseCount; std::cout<<"[";
  for(Int c=0;c<caseCount;++c) {
    if(c)std::cout<<",";
    Int count,steps;std::cin>>count>>steps;
    StateMachine m;std::vector<State> states(count);
    for(Int i=0;i<count;++i) {
      State &s=states[i];s.machine=&m;Int n;
      std::cin>>s.id>>s.m_successStateID>>s.m_failureStateID>>s.enterResult>>n;
      if(i==0)m.m_defaultStateID=s.id;
      for(Int j=0;j<n;++j) { Int bit;StateID to;std::cin>>bit>>to;
        s.m_transitions.push_back({predicate,to,(void*)(intptr_t)bit}); }
      m.states[s.id]=&s;
    }
    clockValue.frame=0;conditionBits=0;calls.clear();
    std::cout<<"[";record(m.initDefaultState(),m);
    for(Int step=0;step<steps;++step) {
      std::cin>>clockValue.frame>>conditionBits;
      for(auto &s:states)std::cin>>s.updateResult;
      std::cout<<",";record(m.updateStateMachine(),m);
    }
    std::cout<<"]";
  }
  std::cout<<"]";
}
'''
    cases = [
        {'name':'success_failure_exit', 'definitions':[[0,1,9999,0,[]],[1,0,9998,0,[]]],
         'steps':[[0,0,[-1,0]],[1,0,[0,-2]],[2,0,[0,0]]]},
        {'name':'immediate_enter_chain', 'definitions':[[0,1,9999,-1,[]],[1,9998,9999,-1,[]]],
         'steps':[[0,0,[0,0]]]},
        {'name':'sleep_wake', 'definitions':[[0,1,9999,0,[]],[1,0,9999,0,[]]],
         'steps':[[0,0,[3,0]],[1,0,[-1,0]],[2,0,[-1,0]],[3,0,[-1,0]]]},
        {'name':'sleep_transition_order', 'definitions':[[0,1,9999,5,[[0,1],[1,9998]]],[1,0,9999,0,[]]],
         'steps':[[1,3,[0,0]],[2,0,[0,-1]]]},
        {'name':'conditional_exit_keeps_state', 'definitions':[[0,9998,9999,0,[[0,9998]]]],
         'steps':[[0,1,[0]],[1,0,[2]],[2,1,[0]],[3,0,[-1]]]},
        {'name':'entry_cycle_guard', 'definitions':[[0,0,9999,-1,[]]],'steps':[]},
        {'name':'invalid_destination_uses_default', 'definitions':[[0,1,9999,0,[]],[1,999999,9999,0,[]]],
         'steps':[[0,0,[-1,0]],[1,0,[0,-1]]]},
    ]
    raw=[str(len(cases))]
    for c in cases:
        raw.append(f"{len(c['definitions'])} {len(c['steps'])}")
        for id,success,failure,enter,transitions in c['definitions']:
            raw.append(' '.join(map(str,[id,success,failure,enter,len(transitions),*[v for pair in transitions for v in pair]])))
        for frame,bits,results in c['steps']:raw.append(' '.join(map(str,[frame,bits,*results])))
    build=ROOT/'target/reference/state_machine';build.mkdir(parents=True,exist_ok=True)
    (build/'oracle.cpp').write_text(code)
    flags=['-std=c++20','-O0','-fwrapv','-fno-strict-aliasing']
    subprocess.run(['c++',*flags,str(build/'oracle.cpp'),'-o',str(build/'oracle')],check=True)
    values=json.loads(subprocess.check_output([str(build/'oracle')],input='\n'.join(raw),text=True))
    for c,v in zip(cases,values):c['expected']=v
    return {'evidence':'source-derived entire StateMachine.cpp methods, non-reentrant synthetic callbacks; not stock executable',
            'source_sha256':hashlib.sha256(SOURCE.read_bytes()).hexdigest(),'flags':flags,'cases':cases}

if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--check',action='store_true');args=parser.parse_args()
    data=generate()
    if args.check:
        if data!=json.loads(OUT.read_text()):raise SystemExit('state-machine vectors differ')
        print('State-machine source vectors match (7 cases).')
    else:
        OUT.write_text(json.dumps(data,indent=2)+'\n');print(f'Wrote {OUT.relative_to(ROOT)}')
