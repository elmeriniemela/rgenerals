#!/usr/bin/env python3
"""Generate INI FieldParse tables, name lists and the module registry from the
original Zero Hour sources (retail preprocessor view). Output is committed Rust.

  python3 tools/reference/ini_tables.py           # regenerate
  python3 tools/reference/ini_tables.py --check   # fail if stale
"""
import argparse
import hashlib
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CODE = ROOT / 'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code'
TREES = [CODE / 'GameEngine', CODE / 'GameEngineDevice']
OUT = ROOT / 'crates/rsage-assets/src/data/tables.rs'
# Retail build configuration: no _DEBUG/_INTERNAL; Win32 platform.
PLATFORM = {'_WIN32', 'WIN32', '_WINDOWS', '__cplusplus'}
# Block parsers whose sub-table is selected through an object/function pointer.
MANUAL = {
    'AIUpdateModuleData::parseTurret': [('chain', 'TurretAIData')],          # td->buildFieldParse
    'parseSideSoundsList': [('table', 'EvaSideSounds::s_evaSideSounds')],    # EvaSideSounds::getFieldParse
    'ThingTemplate::parseModuleName': [('module', '')],                      # ModuleFactory data proc
    'INI::parseVideoDefinition': [('table', 'VideoPlayer::m_videoFieldParseTable')],  # TheVideoPlayer is a VideoPlayer
}
BUILD_ONLY = re.compile(r'^(_DEBUG|_INTERNAL|_PROFILE|DEBUG\w*|\w*_DEBUG\w*|MEMORYPOOL\w*|ALLOW_SURRENDER|ALLOW_DEMORALIZE|RTS_DEBUG|INTENSE\w*)$')


def sources():
    files = []
    for tree in TREES:
        files += sorted(p for p in tree.rglob('*') if p.suffix.lower() in ('.cpp', '.h'))
    return files


def strip_comments(text):
    out, i, n = [], 0, len(text)
    while i < n:
        c = text[i]
        if c == '"' or c == "'":
            j = i + 1
            while j < n and text[j] != c and text[j] != '\n':
                j += 2 if text[j] == '\\' else 1
            out.append(text[i:j + 1]); i = j + 1
        elif text.startswith('//', i):
            j = text.find('\n', i); i = n if j < 0 else j
        elif text.startswith('/*', i):
            j = text.find('*/', i + 2); j = n if j < 0 else j + 2
            out.append('\n' * text.count('\n', i, j)); i = j
        else:
            out.append(c); i += 1
    return ''.join(out)


def condition(expr, defined):
    expr = re.sub(r'defined\s*\(\s*(\w+)\s*\)', lambda m: '1' if m[1] in defined else '0', expr)
    expr = re.sub(r'defined\s+(\w+)', lambda m: '1' if m[1] in defined else '0', expr)
    expr = re.sub(r'[A-Za-z_]\w*', lambda m: '1' if m[0] in defined else '0', expr)
    expr = expr.replace('||', ' or ').replace('&&', ' and ').replace('!', ' not ').replace(' not =', '!=')
    try:
        return bool(eval(expr, {}))
    except Exception:
        return False


def preprocess(text, defined, collect=None):
    """Keep active lines (inactive lines become blank so line numbers survive)."""
    out, stack = [], []  # stack: (parent_active, this_active, taken)
    active = True
    guards = set(re.findall(r'^\s*#\s*ifndef\s+(\w+)', text, re.M))
    lines = text.split('\n')
    i = 0
    while i < len(lines):
        line = lines[i]
        full = line
        while full.endswith('\\') and i + 1 < len(lines):
            i += 1; full = full[:-1] + lines[i]; out.append('')
        m = re.match(r'\s*#\s*(\w+)\s*(.*)', full)
        if m:
            d, rest = m[1], m[2].strip()
            if d in ('if', 'ifdef', 'ifndef'):
                c = (rest in defined) if d == 'ifdef' else (rest not in defined) if d == 'ifndef' else condition(rest, defined)
                stack.append((active, active and c, c)); active = active and c
            elif d == 'elif':
                parent, _, taken = stack.pop()
                c = not taken and condition(rest, defined)
                stack.append((parent, parent and c, taken or c)); active = parent and c
            elif d == 'else':
                parent, _, taken = stack.pop()
                stack.append((parent, parent and not taken, True)); active = parent and not taken
            elif d == 'endif':
                active = stack.pop()[0] if stack else True
            elif d == 'define' and active and collect is not None:
                name = re.match(r'(\w+)', rest)
                if name and not BUILD_ONLY.match(name[1]) and name[1] not in guards:
                    collect.add(name[1])
            out.append('')
        else:
            out.append(full if active else '')
        i += 1
    return '\n'.join(out)


def matching(text, start, open_c='{', close_c='}'):
    depth, i, n = 0, start, len(text)
    while i < n:
        c = text[i]
        if c == open_c:
            depth += 1
        elif c == close_c:
            depth -= 1
            if depth == 0:
                return i
        elif c in '"\'':
            i += 1
            while i < n and text[i] != c and text[i] != '\n':
                i += 2 if text[i] == '\\' else 1
        i += 1
    return n - 1


def split_top(text, sep=','):
    parts, depth, cur, i = [], 0, [], 0
    while i < len(text):
        c = text[i]
        if c in '"\'':
            j = i + 1
            while j < len(text) and text[j] != c:
                j += 2 if text[j] == '\\' else 1
            cur.append(text[i:j + 1]); i = j + 1; continue
        if c in '([{':
            depth += 1
        elif c in ')]}':
            depth -= 1
        if c == sep and depth == 0:
            parts.append(''.join(cur).strip()); cur = []
        else:
            cur.append(c)
        i += 1
    if ''.join(cur).strip():
        parts.append(''.join(cur).strip())
    return parts


FUNC_HEAD = re.compile(r'([A-Za-z_][\w:<>~]*)\s*\(([^;{}]*)\)\s*(?:const\s*)?(?::[^{;]*)?$', re.S)


def functions(text):
    """Yield (qualified name, body start, body end) for brace blocks that look like functions."""
    i, depth, scopes = 0, 0, []  # scopes: class names for inline member functions
    result = []
    pos = 0
    while True:
        j = text.find('{', pos)
        if j < 0:
            break
        head = text[max(0, j - 400):j]
        head = head[max(head.rfind(';'), head.rfind('}'), head.rfind('{')) + 1:].strip()
        m = FUNC_HEAD.search(head)
        cls = re.search(r'\b(?:class|struct)\s+(\w+)[^;{]*$', head)
        end = matching(text, j)
        if cls and not m:
            # descend into class body; record its inline functions with class prefix
            for name, s, e in functions(text[j + 1:end]):
                result.append((name if '::' in name else f'{cls[1]}::{name}', s + j + 1, e + j + 1))
            pos = end + 1
            continue
        if m and m[1] not in ('if', 'while', 'for', 'switch', 'catch', 'sizeof', 'return'):
            result.append((m[1].split('<')[0], j, end))
            pos = end + 1
        else:
            pos = j + 1 if not cls else end + 1
    return result


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--check', action='store_true')
    args = ap.parse_args()
    files = sources()
    raw = {f: strip_comments(f.read_text(errors='replace')) for f in files}
    digest = hashlib.sha256()
    defined = set(PLATFORM)
    for _ in range(3):
        before = set(defined)
        for f in files:
            preprocess(raw[f], defined, defined)
        if defined == before:
            break
    # Name-list headers are instantiated by TUs that #define DEFINE_*_NAMES first.
    defined |= {m for f in files for m in re.findall(r'\bDEFINE_\w*NAMES\b', raw[f])}
    text = {f: preprocess(raw[f], defined) for f in files}
    libs = sorted((CODE / 'Libraries/Source/WWVegas').rglob('*.h'))
    for f in libs:
        lib = strip_comments(f.read_text(errors='replace'))
        text[f] = preprocess(lib, defined | set(re.findall(r'\bDEFINE_\w*NAMES\b', lib)))
        digest.update(str(f.relative_to(CODE)).encode()); digest.update(lib.encode())
    for f in files:
        digest.update(str(f.relative_to(CODE)).encode()); digest.update(raw[f].encode())

    funcs = {}
    for f in files:
        for name, s, e in functions(text[f]):
            funcs.setdefault(name, []).append((f, s, e))

    def enclosing(f, pos):
        best = None
        for name, entries in funcs.items():
            for ff, s, e in entries:
                if ff == f and s < pos < e and (best is None or s > best[1]):
                    best = (name, s)
        return best[0] if best else None

    # FieldParse tables
    tables = {}
    order = []
    for f in files:
        t = text[f]
        for m in re.finditer(r'FieldParse\s+([\w:]+)\s*\[\s*\w*\s*\]\s*=\s*\{', t):
            start = m.end() - 1
            body = t[start + 1:matching(t, start)]
            scope = enclosing(f, m.start())
            name = m[1] if '::' in m[1] or not scope else f'{scope}::{m[1]}'
            if name in tables:
                name = f'{f.stem}::{name}'
            fields = []
            for entry in split_top(body):
                if not entry.startswith('{'):
                    continue
                parts = split_top(entry.strip()[1:-1])
                if len(parts) < 2:
                    continue
                token = parts[0]
                parser = re.sub(r'\s+', '', parts[1])
                user = re.sub(r'\s+', ' ', parts[2]) if len(parts) > 2 else '0'
                if token in ('0', 'NULL') and parser in ('0', 'NULL'):
                    break
                lit = re.fullmatch(r'"([^"]*)"', token)
                fields.append((lit[1] if lit else None, parser, user))
            tables[name] = (f, scope, fields)
            order.append(name)

    def resolve_table(ident, scope_name):
        for cand in ([f'{scope_name}::{ident}'] if scope_name else []) + [ident] + \
                [k for k in tables if k.endswith('::' + ident) and scope_name and k.startswith(scope_name.split('::')[0] + '::')]:
            if cand in tables:
                return cand
        hits = [k for k in tables if k.split('::')[-1] == ident]
        if len(hits) == 1:
            return hits[0]
        raise SystemExit(f'cannot resolve FieldParse table {ident} in {scope_name}: {hits}')

    def getter_table(ident, scope_name):
        cands = [ident] if '::' in ident else [ident] + ([scope_name.split('::')[0] + '::' + ident] if scope_name else [])
        for c in cands:
            inner = [k for k in tables if k.startswith(c + '::')]
            if len(inner) == 1:
                return inner[0]
        raise SystemExit(f'cannot resolve {ident}() in {scope_name}')

    def adds(body, scope_name):
        ops = []
        for m in re.finditer(r'(\w+)::buildFieldParse\s*\(\s*\w+\s*\)|\b\w+\s*\.\s*add\s*\(\s*([\w:]+)\s*(\(\s*\))?', body):
            if m[1]:
                ops.append(('base', m[1]))
            elif m[3]:
                ops.append(('table', getter_table(m[2], scope_name)))
            else:
                ops.append(('table', resolve_table(m[2], scope_name)))
        return ops

    # buildFieldParse chains per class
    builds = {}
    for name, entries in funcs.items():
        if not name.endswith('::buildFieldParse'):
            continue
        cls = name.rsplit('::', 1)[0]
        f, s, e = entries[0]
        builds[cls] = adds(text[f][s:e], name)

    # class hierarchy and module macros from all text
    bases, data_class, iface, mtype, ai_data, phases = {}, {}, {}, {}, set(), {}
    for f in files:
        t = text[f]
        for m in re.finditer(r'\b(?:class|struct)\s+(\w+)\s*(?:final\s*)?:\s*([^{;]+)\{', t):
            parents = [re.sub(r'\b(public|protected|private|virtual)\b', '', p).strip() for p in m[2].split(',')]
            bases[m[1]] = [p for p in parents if p]
            end = matching(t, m.end() - 1)
            body = t[m.end():end]
            mm = re.search(r'MAKE_STANDARD_MODULE_(?:MACRO_WITH_MODULE_DATA|DATA_MACRO_ABC)\s*\(\s*\w+\s*,\s*(\w+)\s*\)', body)
            if mm:
                data_class[m[1]] = mm[1]
            mi = re.search(r'static\s+Int\s+getInterfaceMask\s*\(\s*(?:void)?\s*\)\s*\{\s*return\s+([^;]+);', body)
            if mi:
                iface[m[1]] = mi[1]
            up = re.search(r'getUpdatePhase\s*\(\s*\)\s*const\s*\{\s*return\s+(PHASE_\w+)\s*;', body)
            if up:
                phases[m[1]] = up[1]
            mt = re.search(r'static\s+ModuleType\s+getModuleType\s*\(\s*(?:void)?\s*\)\s*\{\s*return\s+(\w+)\s*;', body)
            if mt:
                mtype[m[1]] = mt[1]
            if re.search(r'isAiModuleData\s*\(\s*\)\s*const\s*\{\s*return\s+(true|TRUE)\s*;', body):
                ai_data.add(m[1])
    enum = {}
    for f in files:
        for m in re.finditer(r'enum\s+ModuleInterfaceType\s*\{([^}]*)\}', text[f]):
            for part in split_top(m[1]):
                kv = re.match(r'(\w+)\s*=\s*(.+)', part)
                if kv:
                    enum[kv[1]] = int(eval(kv[2].replace('0x', '0x')))

    def chain(cls, table, seen=()):
        while cls:
            if cls in table:
                return cls, table[cls]
            parents = bases.get(cls, [])
            cls = parents[0] if parents else None
        return None, None

    def mask(cls):
        owner, expr = chain(cls, iface)
        if expr is None:
            raise SystemExit(f'no getInterfaceMask for {cls}')
        expr = re.sub(r'(\w+)::getInterfaceMask\s*\(\s*\)', lambda m: str(mask(m[1])), expr)
        expr = re.sub(r'MODULEINTERFACE_\w+', lambda m: str(enum[m[0]]), expr)
        try:
            return int(eval(" ".join(expr.split())))
        except SyntaxError:
            raise SystemExit(f"mask {cls}: {expr!r} from {iface.get(owner)!r}")

    def field_chain(cls, seen=None):
        out = []
        while cls and cls not in builds:
            parents = bases.get(cls, [])
            cls = parents[0] if parents else None
        if not cls:
            return out
        for kind, v in builds[cls]:
            out += field_chain(v) if kind == 'base' else [v]
        return out

    def is_ai(cls):
        while cls:
            if cls in ai_data:
                return True
            parents = bases.get(cls, [])
            cls = parents[0] if parents else None
        return False

    def phase_of(cls):
        # The virtual getUpdatePhase() as resolved while cls's constructor runs.
        while cls:
            if cls in phases:
                return phases[cls][len('PHASE_'):].title()
            parents = bases.get(cls, [])
            cls = parents[0] if parents else None
        return 'Normal'

    effect = re.compile(r'setWakeFrame|GameLogicRandomValue|GameClientRandomValue|calcSleepDelay')

    def ctor_effects(cls):
        chain = []
        while cls:
            chain.append(cls)
            parents = bases.get(cls, [])
            cls = parents[0] if parents else None
        out = []
        for c in reversed(chain):
            for f, s0, e0 in funcs.get(f'{c}::{c}', []):
                if effect.search(text[f][s0:e0]):
                    out.append((c, phase_of(c)))
                    break
        return out

    modules = []
    for init in ('ModuleFactory::init', 'W3DModuleFactory::init'):
        f, s, e = funcs[init][0]
        for m in re.finditer(r'addModule\s*\(\s*(\w+)\s*\)', text[f][s:e]):
            cls = m[1]
            _, dcls = chain(cls, data_class)
            dcls = dcls or 'ModuleData'  # Module::friend_newModuleData: no fields, End required
            _, kind = chain(cls, mtype)
            if not dcls or not kind:
                raise SystemExit(f'module {cls}: data={dcls} type={kind}')
            modules.append((cls, kind, mask(cls), is_ai(dcls), dcls, field_chain(dcls), phase_of(cls), ctor_effects(cls)))

    # string name lists (const char* X[] = { "A", ..., NULL })
    names = {}
    for f in files + libs:
        for m in re.finditer(r'(?:const\s+)?char\s*\*\s*(?:const\s+)?([\w:]+)\s*\[\s*\w*\s*\]\s*=\s*\{', text[f]):
            start = m.end() - 1
            body = text[f][start + 1:matching(text[f], start)]
            items = split_top(body)
            if items and all(re.fullmatch(r'"[^"]*"|NULL|0', i) for i in items):
                vals = [i[1:-1] for i in items if i.startswith('"')]
                key = m[1]
                if key in names and names[key] != vals:
                    key = f'{f.stem}::{key}'
                names[key] = vals
        # BitFlags<...>::s_bitNameList specializations: name by typedef'd mask type
        for m in re.finditer(r'template\s*<\s*>\s*const\s+char\s*\*\s*(\w+)::s_bitNameList\s*\[\s*\]\s*=\s*\{', text[f]):
            start = m.end() - 1
            body = text[f][start + 1:matching(text[f], start)]
            names[f'{m[1]}::s_bitNameList'] = [i[1:-1] for i in split_top(body) if i.startswith('"')]

    # Parsers that read further lines (directly or via callees).
    simple = {}
    for name, entries in funcs.items():
        short = name.split('::')[-1]
        for f, s, e in entries:
            simple.setdefault(short, []).append(text[f][s:e])
    reads = set()
    direct = re.compile(r'initFromINI|readLine\s*\(|isEndOfBlock|newModuleDataFromINI')
    for short, bodies in simple.items():
        if any(direct.search(b) for b in bodies):
            reads.add(short)
    changed = True
    while changed:
        changed = False
        for short, bodies in simple.items():
            if short in reads:
                continue
            for b in bodies:
                if any(c in reads for c in re.findall(r'(\w+)\s*\(\s*ini\s*[,)]', b)):
                    reads.add(short); changed = True; break
    used = sorted({p for _, _, fl in tables.values() for _, p, _ in fl})
    parser_files = {}
    for name, (f, _, fl) in tables.items():
        for _, p, _ in fl:
            parser_files.setdefault(p, set()).add(f)

    def bodies_of(name, files_hint, exclude=None):
        if name in funcs and name != exclude:
            return [(name, text[f][s:e]) for f, s, e in funcs[name]]
        short = name.split('::')[-1]
        return [(n, text[f][s:e]) for n, es in funcs.items() for f, s, e in es
                if n.split('::')[-1] == short and f in files_hint and n != exclude]

    externs = {}
    for f in files:
        for m in re.finditer(r'extern\s+(?:class\s+)?(?:OVERRIDE\s*<\s*)?(\w+)\s*>?\s*\*?\s*(\w+)\s*;', text[f]):
            externs.setdefault(m[2], m[1])

    def method_table(cls, method):
        while cls:
            for f, s0, e0 in funcs.get(f'{cls}::{method}', []):
                inner = [k for k in tables if k.startswith(f'{cls}::{method}::')]
                if len(inner) == 1:
                    return ('table', inner[0])
                r = re.search(r'return\s+([\w:]+)\s*;', text[f][s0:e0])
                if r:
                    return ('table', resolve_table(r[1], f'{cls}::{method}'))
            parents = bases.get(cls, [])
            cls = parents[0] if parents else None
        return None

    def getter(arg, body, fname):
        m = re.match(r'(?:(\w+)(->|\.|::))?(\w+)\(\)$', arg)
        owner, method = m[1], m[3]
        if owner is None or owner == 'this':
            cls = fname.split('::')[0]
        elif m[2] == '::':
            cls = owner
        else:
            decl = re.search(r'(\w+)\s*[*&]?\s*\b' + owner + r'\s*(?:=|;|\()', body)
            cls = decl[1] if decl else externs.get(owner)
        if cls == 'ThingTemplate':
            return ('object', method)
        hit = method_table(cls, method) if cls else None
        return hit or ('manual', arg)

    def sub_tables(name, files_hint, depth=0, exclude=None):
        found = []
        for fname, body in bodies_of(name, files_hint, exclude):
            if name in MANUAL:
                found += MANUAL[name]
                continue
            if re.search(r'initFromINIMulti\s*\(', body):
                found += [('table', v) for k, v in adds(body, fname) if k == 'table']
            for m in re.finditer(r'initFromINI(MultiProc)?\s*\(', body):
                args = split_top(body[m.end():matching(body, m.end() - 1, '(', ')')])
                arg = re.sub(r'\s+', '', args[1]) if len(args) > 1 else ''
                if m[1]:
                    cls = re.match(r'(\w+)::buildFieldParse$', arg)
                    found.append(('chain', cls[1]) if cls else ('manual', arg))
                elif re.search(r'get\w*FieldParse\w*\(\)$', arg):
                    found.append(getter(arg, body, fname))
                elif re.fullmatch(r'[\w:]+', arg) and arg not in ('0', 'NULL'):
                    found.append(('table', resolve_table(arg, fname)))
                else:
                    found.append(('manual', arg))
            if depth < 3:
                for callee in re.findall(r'([\w:]+)\s*\(\s*ini\s*[,)]', body):
                    if callee.split('::')[-1] in reads and callee != fname:
                        hint = {f for n, es in funcs.items() for f, _, _ in es if n.split('::')[-1] == callee.split('::')[-1]}
                        found += sub_tables(callee, hint, depth + 1, exclude=fname)
        return found

    block_parsers = []
    for p in used:
        if p.split('::')[-1] not in reads:
            continue
        subs = sub_tables(p, parser_files[p])
        block_parsers.append((p, subs))
        if 'BLOCKDEBUG' in __import__('os').environ:
            print(p, subs, file=sys.stderr)

    # Top-level block dispatch (INI.cpp theTypeTable).
    ini_cpp = next(f for f in files if f.name == 'INI.cpp' and 'Common/INI' in str(f))
    tt = re.search(r'BlockParse\s+theTypeTable\s*\[\s*\]\s*=\s*\{', text[ini_cpp])
    tt_body = text[ini_cpp][tt.end():matching(text[ini_cpp], tt.end() - 1)]
    blocks = []
    for token, parser in re.findall(r'\{\s*"(\w+)"\s*,\s*([\w:]+)\s*\}', tt_body):
        hint = {f for n, es in funcs.items() for f, _, _ in es if n.split('::')[-1] == parser.split('::')[-1]}
        subs = sub_tables(parser, hint)
        blocks.append((token, parser, subs))
        if 'BLOCKDEBUG' in __import__('os').environ:
            print('BLOCK', token, parser, subs, file=sys.stderr)

    def lit(s):
        return 'None' if s is None else 'Some(' + rust_str(s) + ')'

    out = ['// @generated by tools/reference/ini_tables.py from the original GeneralsMD sources.',
           '// Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.',
           '#![allow(clippy::all)]',
           'use super::table::{Field, Table, ModuleEntry, ModuleKind};',
           f'pub const SOURCE_SHA256: &str = "{digest.hexdigest()}";',
           'pub static TABLES: &[Table] = &[']
    for name in order:
        f, scope, fields = tables[name]
        out.append(f'    Table {{ id: {rust_str(name)}, file: {rust_str(str(f.relative_to(CODE)))}, fields: &[')
        for tok, p, u in fields:
            out.append(f'        Field {{ token: {lit(tok)}, parser: {rust_str(p)}, user: {rust_str(u)} }},')
        out.append('    ] },')
    out.append('];')
    out.append('pub static MODULES: &[ModuleEntry] = &[')
    for cls, kind, m, ai, dcls, ch, phase, ctor in modules:
        k = {'MODULETYPE_BEHAVIOR': 'Behavior', 'MODULETYPE_DRAW': 'Draw', 'MODULETYPE_CLIENT_UPDATE': 'ClientUpdate'}[kind]
        effects = ", ".join(f"({rust_str(c)}, {rust_str(p)})" for c, p in ctor)
        out.append(f'    ModuleEntry {{ name: {rust_str(cls)}, kind: ModuleKind::{k}, interfaces: {m:#x}, ai: {str(ai).lower()}, data: {rust_str(dcls)}, tables: &[{", ".join(rust_str(c) for c in ch)}], phase: {rust_str(phase)}, constructors: &[{effects}] }},')
    out.append('];')
    out.append('pub static NAME_LISTS: &[(&str, &[&str])] = &[')
    for k in sorted(names):
        out.append(f'    ({rust_str(k)}, &[{", ".join(rust_str(v) for v in names[k])}]),')
    out.append('];')
    out.append('/// Parsers whose source (transitively) reads further INI lines.')
    out.append('pub static BLOCK_PARSERS: &[(&str, &[(&str, &str)])] = &[')
    for p, subs in block_parsers:
        out.append(f'    ({rust_str(p)}, &[{", ".join(f"({rust_str(k)}, {rust_str(v)})" for k, v in subs)}]),')
    out.append('];')
    out.append('/// INI.cpp theTypeTable order; sub-tables resolved from the block parser source.')
    out.append('pub static BLOCKS: &[(&str, &str, &[(&str, &str)])] = &[')
    for token, parser, subs in blocks:
        out.append(f'    ({rust_str(token)}, {rust_str(parser)}, &[{", ".join(f"({rust_str(k)}, {rust_str(v)})" for k, v in subs)}]),')
    out.append('];')
    out.append('/// buildFieldParse chains (base tables first), for initFromINIMultiProc users.')
    out.append('pub static CHAINS: &[(&str, &[&str])] = &[')
    for cls in sorted(builds):
        out.append(f'    ({rust_str(cls)}, &[{", ".join(rust_str(c) for c in field_chain(cls))}]),')
    out.append('];')
    out.append('pub static MODULE_INTERFACES: &[(&str, u32)] = &[')
    for k, v in sorted(enum.items(), key=lambda kv: kv[1]):
        out.append(f'    ({rust_str(k)}, {v:#x}),')
    out.append('];')
    result = '\n'.join(out) + '\n'
    if args.check:
        if not OUT.exists() or OUT.read_text() != result:
            raise SystemExit(f'{OUT.relative_to(ROOT)} is stale; rerun tools/reference/ini_tables.py')
        print(f'INI tables current: {len(order)} tables, {len(modules)} modules')
        return
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(result)
    print(f'{len(order)} tables, {len(modules)} modules, {len(names)} name lists, {len(block_parsers)} block parsers', file=sys.stderr)


def rust_str(s):
    return '"' + s.replace('\\', '\\\\').replace('"', '\\"') + '"'


if __name__ == '__main__':
    main()
