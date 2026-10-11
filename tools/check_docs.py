#!/usr/bin/env python3
"""Structural context budgets and documentation ownership; no prose heuristics."""
from workflow import ROOT


def check():
    errors = []
    for path, limit in [('STATUS.md', 65), ('docs/NEXT.md', 100)]:
        lines = (ROOT/path).read_text().splitlines()
        if len(lines) > limit:
            errors.append(f'{path}: {len(lines)} lines exceeds brief budget {limit}')
    status = (ROOT/'STATUS.md').read_text()
    for link in ('docs/NEXT.md', 'docs/PARITY.md', 'docs/WORKFLOW.md'):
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
