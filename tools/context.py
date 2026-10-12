#!/usr/bin/env python3
"""Build a bounded task packet; original source is included only when requested."""
import argparse
import hashlib
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]


def read(path):
    absolute = (ROOT / path).resolve()
    if not absolute.is_relative_to(ROOT):
        raise ValueError('Context inputs must be inside the repository')
    raw = absolute.read_bytes()
    return raw.decode().splitlines(), hashlib.sha256(raw).hexdigest()


def section(lines, heading):
    start = next((i for i, line in enumerate(lines) if line.lstrip('# ').strip() == heading
                  and line.startswith('#')), None)
    if start is None:
        raise ValueError(f'Missing heading: {heading}')
    level = len(lines[start]) - len(lines[start].lstrip('#'))
    end = next((i for i in range(start+1, len(lines))
                if re.match(r'^#{1,'+str(level)+r'} ', lines[i])), len(lines))
    return range(start, end)


def packet(sections=(), symbols=(), max_lines=260, max_chars=24000, ranges=(), symbol_lines=16):
    chunks = []
    # Targeted follow-ups must not spend their budget repeating the initial brief.
    for path in (() if sections or symbols or ranges else ('docs/STATUS.md', 'docs/NEXT.md')):
        lines, digest = read(path)
        chunks.append((path, digest, lines, range(len(lines))))
    for path, heading in sections:
        lines, digest = read(path)
        chunks.append((path, digest, lines, section(lines, heading)))
    for path, symbol in symbols:
        lines, digest = read(path)
        matches = [i for i, line in enumerate(lines) if symbol in line]
        if not matches:
            raise ValueError(f'Missing symbol: {path}: {symbol}')
        # Show at most three bounded anchors, never an entire large source file.
        selected = sorted({i for match in matches[:3]
                           for i in range(max(0, match-3), min(len(lines), match+symbol_lines))})
        chunks.append((path, digest, lines, selected))
    for path, first, last in ranges:
        lines, digest = read(path)
        first, last = int(first), int(last)
        if not 1 <= first <= last <= len(lines):
            raise ValueError(f'Invalid range: {path}: {first}..{last}')
        chunks.append((path, digest, lines, range(first-1, last)))
    output = ['Task context; hashes identify the exact input bytes. Omitted text is not evidence.']
    for path, digest, lines, selected in chunks:
        header = f'\n{path} SHA256 {digest}'
        if (len('\n'.join(output).splitlines())+3 >= max_lines or
                sum(len(v)+1 for v in output)+len(header) > max_chars-80):
            output.append('[Budget reached; request a narrower section/symbol for remaining context.]')
            break
        output.append(header)
        for i in selected:
            line = f'{i+1}: {lines[i]}'
            if len('\n'.join(output).splitlines()) >= max_lines-1 or sum(len(v)+1 for v in output)+len(line) > max_chars-80:
                output.append('[Budget reached; request a narrower section/symbol for remaining context.]')
                return '\n'.join(output)+'\n'
            output.append(line)
    return '\n'.join(output)+'\n'


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--section', nargs=2, action='append', default=[], metavar=('PATH', 'HEADING'))
    parser.add_argument('--symbol', nargs=2, action='append', default=[], metavar=('PATH', 'TEXT'))
    parser.add_argument('--range', nargs=3, action='append', default=[], metavar=('PATH', 'A', 'B'))
    parser.add_argument('--lines', type=int, default=16, help='Lines from each symbol anchor')
    parser.add_argument('--max-lines', type=int, default=260)
    parser.add_argument('--max-chars', type=int, default=24000)
    parser.add_argument('--output', type=Path, help='Optional generated packet under target/')
    args = parser.parse_args(argv)
    if args.max_lines < 20 or args.max_chars < 1000:
        parser.error('Budget must allow at least 20 lines and 1000 characters')
    if args.lines < 1:
        parser.error('--lines must be positive')
    try:
        result = packet(args.section, args.symbol, args.max_lines, args.max_chars,
                        args.range, args.lines)
    except (ValueError, OSError) as error:
        parser.error(str(error))
    if args.output:
        output = args.output.resolve()
        if not output.is_relative_to((ROOT/'target').resolve()):
            parser.error('--output must be under target/')
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_text(result)
    else:
        print(result, end='')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
