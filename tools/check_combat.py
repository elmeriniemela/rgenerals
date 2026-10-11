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

scenario = ROOT / 'scenarios/ranger-attack-states.json'
attack = invoke('run', '--trace')
attack_plain = invoke('run')
attack_timed = invoke('run', '--timings')
assert attack_plain == attack_timed
for key in ['actors', 'commands', 'random', 'checksum', 'attack_states']:
    assert attack[key] == attack_plain[key], f'attack tracing changed {key}'
attack_bench = invoke('bench', '--repeats', '10')
assert attack_bench['checksum'] == attack['checksum'] and attack_bench['assertions_passed']
reference = json.loads((ROOT/'tools/reference/attack_vectors.json').read_text())['cases'][0]['expected']
expected_ticks = [r[0] for r in reference if r[3]][:36]
assert [e['tick'] for e in attack['events']] == expected_ticks
for frame, expected in zip(attack['tick_attack_states'][:340], reference):
    state = frame['states'][0]
    assert [frame['tick'], state['machine']['current'], int(state['aiming']) + 2*int(state['firing'])] == expected[:3]

assert attack['passed'] and attack['shots'] == 36 and attack['actors'][1]['death_tick'] == 339
assert attack['attack_states'][0]['machine']['current'] is None
print(f"Local attack integration: 36 shots; target health 0 at tick 339; checksum {attack['checksum']:08x}.")
print('Fixture attack state/weapon trace matches source-derived C++ branches; complete targeting/scheduling/death behavior still unsupported.')
