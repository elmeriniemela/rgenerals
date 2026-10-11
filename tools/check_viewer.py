#!/usr/bin/env python3
"""Local display integration: render scenarios and compare every CLI/viewer tick."""
import argparse
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument('--profile', required=True)
parser.add_argument('--scenario', action='append', help='Defaults to all four shipped probes')
args = parser.parse_args()
scenarios = args.scenario or [f'scenarios/{name}.json' for name in [
    'ranger-weapon-body', 'ranger-attack-states', 'ranger-scheduled-attack', 'ranger-scheduled-duel']]
results = []
for scenario in scenarios:
    headless = json.loads(subprocess.check_output([
        str(ROOT/'target/release/rsage'), '--json', 'sim', 'run',
        '--profile', args.profile, scenario, '--trace'], cwd=ROOT, timeout=60))
    viewed = json.loads(subprocess.check_output([
        str(ROOT/'target/release/rsage-viewer'), '--profile', args.profile,
        scenario, '--smoke-test'], cwd=ROOT, timeout=60))
    assert headless['passed'] and viewed['passed'], scenario
    assert viewed['rendered_frames'] > 0, scenario
    for key in ['ticks', 'checksum', 'tick_checksums']:
        assert viewed[key] == headless[key], f'{scenario}: viewer changed {key}'
    results.append({'scenario': scenario, 'ticks': viewed['ticks'],
        'checksum': f"{viewed['checksum']:08x}", 'rendered_frames': viewed['rendered_frames'],
        'adapter': viewed['adapter'], 'passed': True})
print(json.dumps({'evidence': 'local GPU/window integration and shared-core tick agreement; not stock executable',
    'results': results}, indent=2))
