#!/usr/bin/env python3
"""Structural context budgets and documentation ownership; no prose heuristics."""
from workflow import ROOT
import re
from urllib.parse import unquote


def check():
    errors = []
    unexpected = [p.name for p in ROOT.iterdir() if p.is_file() and
                  (p.suffix.lower() == '.md' or p.name.upper() in ('LICENSE','LICENCE')) and p.name != 'AGENTS.md']
    if unexpected:
        errors.append(f'Root documents belong in docs/: {unexpected}')
    for path in [ROOT/'AGENTS.md', *(ROOT/'docs').glob('*.md')]:
        for link in re.findall(r'(?<!!)\[[^\]]+\]\(([^)]+)\)', path.read_text()):
            target = unquote(link.split('#')[0])
            if target and '://' not in target and not (path.parent/target).exists():
                errors.append(f'{path.relative_to(ROOT)}: missing link target {target}')

    for path, limit in [('docs/STATUS.md', 65), ('docs/NEXT.md', 100)]:
        lines = (ROOT/path).read_text().splitlines()
        if len(lines) > limit:
            errors.append(f'{path}: {len(lines)} lines exceeds brief budget {limit}')
    status = (ROOT/'docs/STATUS.md').read_text()
    for link in ('NEXT.md', 'PARITY.md', 'WORKFLOW.md'):
        if link not in status:
            errors.append(f'STATUS.md must link to {link}')
    brief = (ROOT/'docs/NEXT.md').read_text()
    for heading in ('## Outcome', '## First reads', '## Acceptance', '## Visual review'):
        if heading not in brief:
            errors.append(f'NEXT.md needs {heading}')
    return errors


if __name__ == '__main__':
    errors = check()
    if errors:
        raise SystemExit('\n'.join(errors))
    print('Documentation ownership/brief budgets pass.')
