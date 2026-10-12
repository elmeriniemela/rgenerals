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
for key in ['actors', 'commands', 'random', 'checksum', 'attack_states']:
    assert attack[key] == attack_plain[key], f'attack tracing changed {key}'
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
for key in ['actors', 'commands', 'random', 'checksum', 'attack_states', 'scheduler']:
    assert scheduled[key] == scheduled_plain[key], f'scheduler tracing changed {key}'
assert scheduled['passed'] and scheduled['actors'][1]['death_tick'] == 340
assert [e['tick'] for e in scheduled['events']] == [t+1 for t in expected_ticks]
assert scheduled['tick_schedulers'][0]['scheduler']['heap'] == [0,1]
assert scheduled['tick_schedulers'][1]['scheduler']['heap'] == [1,0]
assert not scheduled_plain['tick_schedulers']
print(f"Local scheduled attack: 36 shots; health zero at tick 340; checksum {scheduled['checksum']:08x}.")
scenario = ROOT / 'scenarios/ranger-scheduled-duel.json'
duel = invoke('run', '--trace')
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

# Every shipped scenario: its assertions and the tick-anchored expectations the
# viewer shows hold on stock data. The checks below cover what a viewer cannot show.
for scenario in sorted((ROOT/'scenarios').glob('*.json')):
    report = invoke('run')
    failed = [o for o in report['expectations'] if not o['passed']]
    assert report['passed'] and not failed, (scenario.name, failed[:3])
print('Scenarios: every assertion and expectation holds on stock data.')

# Terrain-backed worlds own position/partition state.
scenario = ROOT / 'scenarios/ranger-gameplay-terrain.json'
terrain_world = invoke('run', '--trace')
assert len(terrain_world['tick_terrain']) == terrain_world['ticks']
assert terrain_world['terrain'] == terrain_world['tick_terrain'][-1]['report']
assert terrain_world['terrain']['terrain']['active_boundary'] == 0
assert len(terrain_world['terrain']['points']) == 3
assert terrain_world['tick_terrain'][0]['report']['rays']
partition = terrain_world['partition']
assert partition['config']['cell_size'] == 40.0
assert len(partition['objects']) == 3 and len(terrain_world['tick_partition']) == terrain_world['ticks']
assert partition == terrain_world['tick_partition'][-1]['report']
for entry in partition['objects']:
    assert entry['geometry'] == {'shape': 'Cylinder', 'small': True, 'major': 7.0, 'minor': 7.0}
    assert entry['dirty'] == 0 and entry['cells']
    at = entry['center_cell']
    assert entry['id'] in next(c['objects'] for c in partition['cells'] if c['at'] == at)
assert terrain_world['tick_partition'][1]['report']['last_update']['processed']
assert terrain_world['positions'][0] == [950.0, 1350.0, 11.25]
assert terrain_world['physics'] == terrain_world['tick_physics'][-1]['report']
print('Terrain/partition attachment: stock geometry and cells.')

# Source LEGS controller definition read from stock INI.
scenario = ROOT / 'scenarios/ranger-locomotor-goals.json'
loco = invoke('run', '--trace')
controller = loco['physics']['locomotors']['objects'][0]
d = controller['definition']
assert abs(d['speed'] - 20.0/30.0) < 0.000001
assert abs(d['acceleration'] - 100.0/900.0) < 0.000001
assert abs(d['turn_rate'] - 500.0*3.141592653589793/180.0/30.0) < 0.000001
assert d['stick_to_ground'] and controller['goal'] is None
assert any(f['report']['locomotors']['objects'][0]['state']['turning'] != 0 for f in loco['tick_physics'])
print('Locomotor: stock TWO_LEGS definition and turning.')

# Map objects: startNewGame's ObjectsList pass on Tournament Desert, then a scenario unit.
scenario = ROOT / 'scenarios/tournament-desert-map.json'
spawned = invoke('run')
from collections import Counter
assert len(spawned['actors']) == 143 and spawned['actors'][-1]['id'] == 143
assert spawned['actors'][-1]['player'] == 1  # scenario units follow the map objects
assert Counter(a['player'] for a in spawned['actors'][:-1]) == {1001: 138, 1000: 4}
notes = Counter(b['note'] for b in spawned['boundaries'])
assert notes['map: onBuildComplete and team activation not ported'] == 142
assert notes['map: unit locomotors and pathfinder occupancy not ported'] == 4
print('Map objects: 142 of 784 Tournament Desert entries spawned.')

# Map structures are Pathfinder obstacles; the route never enters building 137.
scenario = ROOT / 'scenarios/ranger-move-map.json'
routed = invoke('run', '--trace')
footprints = {tuple(c): o for c, o, _ in routed['obstacles'] if o}
assert len(set(footprints.values())) == 32 and len(footprints) == 1329
pos = [next(e['position'] for e in f['report']['objects'] if e['id'] == 143) for f in routed['tick_partition']]
cell = lambda p: (int(p[0] // 10), int(p[1] // 10))
assert all(footprints.get(cell(p)) != 137 for p in pos)
assert [i for i, p in enumerate(pos) if cell(p) in footprints] == [451, 452, 453]
print(f'Map obstacles: {len(footprints)} footprint cells from 32 structures.')

# Timings and fresh-world benchmark repeats leave an object world unchanged.
scenario = ROOT / 'scenarios/ranger-group-move.json'
group = invoke('run')
assert group == invoke('run', '--timings')
assert invoke('bench', '--repeats', '3')['checksum'] == group['checksum']
print('Object world: timings and benchmark repeats agree.')

# ThingFactory coverage: every stock template constructed in one world.
factory = json.loads(check_output([str(ROOT/'target/release/rsage'), '--json', 'sim', 'factory', '--profile', str(args.profile)], cwd=ROOT))
assert not factory['failures'] and factory['objects'] == factory['templates'] > 2000
assert factory['modules']['ActiveBody'][1] == 0 and factory['modules']['ObjectSMCHelper'] == [0, factory['objects']]
print(f"Factory: {factory['objects']} stock objects, {factory['update_modules']} update modules, "
      f"{sum(1 for c in factory['modules'].values() if c[0])} ported / {len(factory['modules'])} module types.")
