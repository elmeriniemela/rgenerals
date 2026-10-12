#!/usr/bin/env python3
"""Generate weapon/body vectors from original C++ fragments, never retail evidence."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
sys.path.insert(0, str(Path(__file__).resolve().parent))
import basetype  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / 'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code/GameEngine/Source/GameLogic/Object'
OUT = ROOT / 'tools/reference/combat_vectors.json'

def function(text, signature):
    start = text.index(signature)
    end = text.index('\n}', start) + 2
    return text[start:end]

def generate():
    weapon = (SOURCE / 'Weapon.cpp').read_text()
    armor = (SOURCE / 'Armor.cpp').read_text()
    body = (SOURCE / 'Body/ActiveBody.cpp').read_text()
    # Exact original fragments, deliberately excluding unimplemented shared-reload
    # and body callbacks. Harness supplies no bonuses, instant fixture loading,
    # frame clock, and explicit repeated fire attempts (not an AI implementation).
    reload = function(weapon, 'void Weapon::reloadWithBonus(')
    reload = reload[:reload.index('// if we are sharing reload times')] + '\n}'
    private = function(weapon, 'Bool Weapon::privateFireWeapon(')
    cadence = private[private.index('if (m_ammoInClip <= 0)', private.index('m_lastFireFrame = now;')):]
    cadence = cadence[:cadence.index('// if we are sharing reload times')] + '\n}'
    health = function(body, 'void ActiveBody::internalChangeHealth(')
    health = health[:health.index('// recalc the damage state')] + '\n}'
    code = r'''
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <iostream>
#include <iomanip>
#include <xmmintrin.h>
using Real=float; using Int=int32_t; using UnsignedInt=uint32_t; using Bool=bool;
BASETYPE
#define DAMAGE_UNRESISTABLE 1
#define DAMAGE_SUBDUAL_UNRESISTABLE 2
using DamageType=int;
struct Clock { UnsignedInt frame; UnsignedInt getFrame() const { return frame; } } clockValue;
Clock *TheGameLogic = &clockValue;
struct Object { bool isReloadTimeShared() const { return false; } } sourceObject;
struct WeaponBonus { enum { RATE_OF_FIRE }; Real getField(int) const { return 1.0f; } } bonus;
Int GameLogicRandomValue(Int,Int) { std::abort(); }
struct WeaponTemplate {
  Int m_minDelayBetweenShots, m_maxDelayBetweenShots; UnsignedInt m_clipReloadTime, clip;
  Int getDelayBetweenShots(const WeaponBonus&) const;
  Int getClipReloadTime(const WeaponBonus&) const;
  Int getClipSize() const { return clip; }
  Bool getAutoReloadsClip() const { return true; }
};
enum WeaponStatus { OUT_OF_AMMO, READY_TO_FIRE, RELOADING_CLIP, BETWEEN_FIRING_SHOTS, PRE_ATTACK };
struct Weapon {
  WeaponTemplate *m_template; UnsignedInt m_ammoInClip=0, m_whenLastReloadStarted=0,
    m_whenWeCanFireAgain=0, m_whenPreAttackFinished=0; mutable WeaponStatus m_status=OUT_OF_AMMO;
  void reloadWithBonus(const Object*, const WeaponBonus&, Bool);
  void reloadAmmo(const Object *sourceObj) { reloadWithBonus(sourceObj, bonus, false); }
  WeaponStatus getStatus() const;
  void fired() { auto sourceObj=&sourceObject; auto now=TheGameLogic->getFrame();
    Bool reloaded=false; --m_ammoInClip;
'''+cadence+r'''
  }
};
struct ArmorTemplate { Real m_damageCoefficient[3]; Real adjustDamage(DamageType,Real) const; };
struct ActiveBody { Real m_prevHealth, m_currentHealth, m_maxHealth; void internalChangeHealth(Real); };
'''
    for part in [reload, function(weapon, 'Int WeaponTemplate::getDelayBetweenShots('),
                 function(weapon, 'Int WeaponTemplate::getClipReloadTime('),
                 function(weapon, 'WeaponStatus Weapon::getStatus() const'),
                 function(armor, 'Real ArmorTemplate::adjustDamage('), health]:
        code += '\n' + part
    code += r'''
int main() {
  // Match game's selected x87 precision/rounding. Native SSE is nearest-even too.
  unsigned short control; asm volatile("fnstcw %0" : "=m"(control));
  control &= ~(0x300 | 0xc00); asm volatile("fldcw %0" : : "m"(control));
  _MM_SET_ROUNDING_MODE(_MM_ROUND_NEAREST);
  float hp, damage, coefficient; unsigned clip, delay, reloadFrames, ticks;
  std::cout << "["; bool firstCase=true;
  while (std::cin >> hp >> damage >> coefficient >> clip >> delay >> reloadFrames >> ticks) {
    WeaponTemplate t{(Int)delay,(Int)delay,reloadFrames,clip}; Weapon w; w.m_template=&t;
    clockValue.frame=0; w.reloadWithBonus(&sourceObject,bonus,true);
    ActiveBody b{hp,hp,hp}; ArmorTemplate a{{coefficient,1,1}};
    if (!firstCase) std::cout << ","; firstCase=false;
    std::cout << "{\"events\":["; bool first=true;
    for (unsigned tick=0;tick<ticks;++tick) {
      clockValue.frame=tick;
      if (b.m_currentHealth <= 0 || w.getStatus()!=READY_TO_FIRE) continue;
      Real amount=a.adjustDamage(0,damage), before=b.m_currentHealth;
      if (amount>0) b.internalChangeHealth(-amount);
      w.fired();
      if (!first) std::cout << ","; first=false;
      std::cout << "[" << tick << "," << std::setprecision(9) << amount << ","
        << before-b.m_currentHealth << "," << b.m_currentHealth << "]";
    }
    std::cout << "],\"ammo\":" << w.m_ammoInClip << ",\"ready_at\":" << w.m_whenWeCanFireAgain << "}";
  }
  std::cout << "]\n";
}
'''
    code = code.replace('BASETYPE\n', basetype.code())
    build = ROOT / 'target/reference/combat'
    build.mkdir(parents=True, exist_ok=True)
    (build / 'oracle.cpp').write_text(code)
    flags = ['-std=c++20', '-O0', '-fwrapv', '-fno-strict-aliasing', '-mfpmath=387', '-frounding-math', '-ffp-contract=off']
    subprocess.run(['c++', *flags, str(build / 'oracle.cpp'), '-o', str(build / 'oracle')], check=True)
    cases = [
        [180, 5, 1, 3, 3, 21, 400],
        [23, 5, 0.5, 2, 1, 7, 100],
        [7, 50, 1.5, 3, 3, 21, 40],
        [30, 5, 0, 3, 3, 21, 35],
        [17, 3, 1, 0, 0, 0, 12],
        [10, 1, 1, 1, 3, 0, 20],
    ]
    raw = '\n'.join(' '.join(map(str, c)) for c in cases)
    values = json.loads(subprocess.check_output([str(build / 'oracle')], input=raw, text=True))
    return {
        'evidence': 'source-derived fragments, isolated harness; not stock-executable verification',
        'source_sha256': {str(p.relative_to(ROOT)): hashlib.sha256(p.read_bytes()).hexdigest()
                          for p in [SOURCE/'Weapon.cpp', SOURCE/'Armor.cpp', SOURCE/'Body/ActiveBody.cpp', basetype.PATH]},
        'flags': flags,
        'cases': [dict(zip(['health','damage','coefficient','clip','delay','reload','ticks'], c), **v)
                  for c,v in zip(cases,values)],
    }

if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    data = generate()
    if args.check:
        if data != json.loads(OUT.read_text()): raise SystemExit('combat source vectors differ')
        print('Combat source vectors match (6 cases).')
    else:
        OUT.write_text(json.dumps(data, indent=2) + '\n')
        print(f'Wrote {OUT.relative_to(ROOT)}')
