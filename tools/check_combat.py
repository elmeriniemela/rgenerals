#!/usr/bin/env python3
"""Optional local-installation probe integration; no game files are modified."""
import argparse
import json
from pathlib import Path
from headless import check_output

ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument('--profile', required=True)
args = parser.parse_args()
exe = ROOT / 'target/release/rsage'
scenario = ROOT / 'scenarios/ranger-weapon-body.json'

def invoke(subcommand, *extra):
    return json.loads(check_output([str(exe), '--json', 'sim', subcommand,
        '--profile', args.profile, str(scenario), *extra], cwd=ROOT))

plain = invoke('run')
traced = invoke('run', '--trace')
timed = invoke('run', '--timings')
assert plain == timed, 'timings changed deterministic report'
assert plain['checksum'] == 0xac82fa96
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
assert attack_plain['checksum'] == 0x3d89568d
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
print('Fixture attack state/weapon trace matches source-derived C++ branches; complete targeting/outer AI/death behavior still unsupported.')

# These are composed source checks: the original registration rule adds the
# initial frame; the fixture binding then always returns a one-frame sleep.
scenario = ROOT / 'scenarios/ranger-scheduled-attack.json'
scheduled = invoke('run', '--trace')
scheduled_plain = invoke('run')
assert scheduled_plain == invoke('run', '--timings')
assert scheduled_plain['checksum'] == 0x0de7d213
for key in ['actors', 'commands', 'random', 'checksum', 'attack_states', 'scheduler']:
    assert scheduled[key] == scheduled_plain[key], f'scheduler tracing changed {key}'
assert scheduled['passed'] and scheduled['actors'][1]['death_tick'] == 340
assert [e['tick'] for e in scheduled['events']] == [t+1 for t in expected_ticks]
assert scheduled['tick_schedulers'][0]['scheduler']['heap'] == [0,1]
assert scheduled['tick_schedulers'][1]['scheduler']['heap'] == [1,0]
assert not scheduled_plain['tick_schedulers']
bench = invoke('bench', '--repeats', '10')
assert bench['checksum'] == scheduled['checksum'] and bench['assertions_passed']
print(f"Local scheduled attack: 36 shots; health zero at tick 340; checksum {scheduled['checksum']:08x}.")
scenario = ROOT / 'scenarios/ranger-scheduled-duel.json'
duel = invoke('run', '--trace')
assert duel['checksum'] == 0x5b3a4104
assert duel['passed'] and duel['actors'][0]['death_tick'] == 340
assert [a['shots'] for a in duel['actors']] == [35,36]
assert duel['actors'][1]['health'] == 5
print(f"Local scheduled duel: actor 2 survives with health 5; checksum {duel['checksum']:08x}.")
print('Original heap/wake methods verified separately; these fixtures omit full AI sleep providers and death callbacks.')

for name, expected_shots in [('inside',36),('boundary',36),('outside',0)]:
    scenario = ROOT/f'scenarios/ranger-range-{name}.json'
    result = invoke('run', '--trace')
    assert result['passed'] and result['shots'] == expected_shots
    definition = result['definitions']['range']
    assert definition == {'attack_range':100.0,'minimum_range':0.0,'bounding_circle_radius':7.0}
    assert result['range_queries'][0]['within_range'] == (expected_shots > 0)
    if expected_shots:
        assert [[e[k] for k in ['tick','damage','clipped_damage','health']] for e in result['events']] == actual
    else:
        assert not result['events'] and result['actors'][1]['health'] == 180
    print(f"Local range {name}: {result['shots']} shots; checksum {result['checksum']:08x}; original 2D predicate, no LOS/approach AI.")

# The additive object-world path combines the algorithms; old probes remain oracles.
scenario = ROOT / 'scenarios/ranger-object-world.json'
objects = invoke('run', '--trace')
# Schema v2 (binary word CRC, factory construction); v1 final checksum was b178f814.
assert objects['checksum_schema'] == 'rsage-object-world-state-v2'
assert objects['checksum'] == 0x6f2dd9a7
assert len(objects['actors']) == 3 and len(objects['templates']) == 1
# Object::Object helpers (slots 0-6) precede the selected body (7) and AI update (8).
assert objects['module_refs'] == [{'object': i, 'slot': s} for i in (91, 7, 42) for s in (0, 1, 2, 3, 4, 5, 6, 8)]
assert objects['passed'] and objects['shots'] == 36
assert objects['actors'][2]['shots'] == 0 and objects['actors'][2]['health'] == 180
assert invoke('run') == invoke('run', '--timings')
assert invoke('bench', '--repeats', '3')['checksum'] == objects['checksum']
assert all(not f['objects'][2]['using_primary'] for f in objects['tick_conditions'])
assert any(f['objects'][0]['using_primary'] for f in objects['tick_conditions'])
print(f"Object world: three stable IDs, typed modules, condition inputs; checksum {objects['checksum']:08x}.")

# Full stock module lists across three factions; allocated object IDs.
scenario = ROOT / 'scenarios/three-faction-objects.json'
mixed = invoke('run', '--trace')
assert mixed['passed'] and mixed['shots'] == 24 and len(mixed['module_refs']) == 61
assert [a['id'] for a in mixed['actors']] == [1, 2, 3]
assert invoke('run') == invoke('run', '--timings')
print(f"Three factions: full stock modules, 61 update modules, Rebel dies at tick 220; checksum {mixed['checksum']:08x}.")

# ThingFactory coverage: every stock template constructed in one world.
factory = json.loads(check_output([str(ROOT/'target/release/rsage'), '--json', 'sim', 'factory', '--profile', str(args.profile)], cwd=ROOT))
assert not factory['failures'] and factory['objects'] == factory['templates'] > 2000
assert factory['modules']['ActiveBody'][1] == 0 and factory['modules']['ObjectSMCHelper'] == [0, factory['objects']]
print(f"Factory: {factory['objects']} stock objects, {factory['update_modules']} update modules, "
      f"{sum(1 for c in factory['modules'].values() if c[0])} ported / {len(factory['modules'])} module types.")

