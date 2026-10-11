#!/usr/bin/env python3
"""Optional local-installation probe integration; no game files are modified."""
import argparse
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument('--profile', required=True)
args = parser.parse_args()
exe = ROOT / 'target/release/rsage'
scenario = ROOT / 'scenarios/ranger-weapon-body.json'

def invoke(subcommand, *extra):
    return json.loads(subprocess.check_output([str(exe), '--json', 'sim', subcommand,
        '--profile', args.profile, str(scenario), *extra], cwd=ROOT))

plain = invoke('run')
traced = invoke('run', '--trace')
timed = invoke('run', '--timings')
assert plain == timed, 'timings changed deterministic report'
for key in ['actors', 'commands', 'random', 'checksum']:
    assert plain[key] == traced[key], f'tracing changed {key}'
bench = invoke('bench', '--repeats', '10')
assert bench['checksum'] == plain['checksum'] and bench['assertions_passed']
reference = json.loads((ROOT/'tools/reference/combat_vectors.json').read_text())['cases'][0]
d = traced['definitions']
assert [d[k] for k in ['initial_health','damage','small_arms_coefficient','clip_size','delay_frames','reload_frames']] == [reference[k] for k in ['health','damage','coefficient','clip','delay','reload']]
actual = [[e[k] for k in ['tick','damage','clipped_damage','health']] for e in traced['events']]
assert actual == reference['events'], 'stock-data projection differs from source-derived trace'
print(f"Local combat integration: {plain['shots']} shots; target health 0 at tick 303; checksum {plain['checksum']:08x}.")
print('Tracing, timings and fresh-world benchmark repeats agree. Source-derived evidence only.')
