"""BaseType.h fast float conversions for C++ oracles.

fast_float_ceil/fast_float_floor are extracted verbatim. Their MSVC inline-asm helpers
(fast_float_trunc, fast_float2long_round) are instruction-for-instruction AT&T
translations. Under GameLogic::setFPMode (PC_24, RC_NEAR) the ceil of an exact
integer n >= 1 is n + 1 and the floor of an exact negative integer n is n - 1; the
macros are therefore not ceilf/floorf.
"""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PATH = ROOT / 'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code/Libraries/Include/Lib/BaseType.h'


def _function(text, signature):
    start = text.index(signature)
    return text[start:text.index('\n}', start) + 2]


def code():
    text = PATH.read_text(encoding='latin1')
    return '\n'.join([
        '#define __forceinline inline',
        r'''
// BaseType.h fast_float2long_round: fld [f]; fistp [i].
inline long fast_float2long_round(float f) {
  int i; asm volatile("flds %1\n\tfistpl %0" : "=m"(i) : "m"(f) : "st"); return i;
}
// BaseType.h fast_float_trunc, translated instruction for instruction.
inline float fast_float_trunc(float f) {
  asm volatile("movl %0, %%ecx\n\tshrl $23, %%ecx\n\tmovl $0xff800000, %%eax\n\t"
               "xorl %%ebx, %%ebx\n\tsubb $127, %%cl\n\tcmovc %%ebx, %%eax\n\t"
               "sarl %%cl, %%eax\n\tandl %%eax, %0"
               : "+m"(f) : : "eax", "ebx", "ecx", "cc");
  return f;
}
''',
        _function(text, '__forceinline float fast_float_floor(float f)'),
        _function(text, '__forceinline float fast_float_ceil(float f)'),
        '#define REAL_TO_INT_CEIL(x) (fast_float2long_round(fast_float_ceil(x)))',
        '#define REAL_TO_INT_FLOOR(x) (fast_float2long_round(fast_float_floor(x)))',
        '#define FAST_REAL_TRUNC(x) fast_float_trunc(x)',
        '#define FAST_REAL_CEIL(x) fast_float_ceil(x)',
        '#define FAST_REAL_FLOOR(x) fast_float_floor(x)',
    ]) + '\n'


def source_sha256():
    import hashlib
    return {str(PATH.relative_to(ROOT)): hashlib.sha256(PATH.read_bytes()).hexdigest()}
