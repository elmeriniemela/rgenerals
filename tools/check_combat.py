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
print('Fixture attack state/weapon trace matches source-derived C++ branches; complete targeting/outer AI/death behavior still unsupported.')

# These are composed source checks: the original registration rule adds the
# initial frame; the fixture binding then always returns a one-frame sleep.
scenario = ROOT / 'scenarios/ranger-scheduled-attack.json'
scheduled = invoke('run', '--trace')
scheduled_plain = invoke('run')
assert scheduled_plain == invoke('run', '--timings')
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
assert objects['checksum_schema'] == 'rsage-object-world-state-v3'
assert len(objects['actors']) == 3 and len(objects['templates']) == 1
# Object::Object helpers (slots 0-6) precede the selected body (7) and AI update (8).
assert objects['module_refs'] == [{'object': i, 'slot': s} for i in (91, 7, 42) for s in (0, 1, 2, 3, 4, 5, 6, 8)]
assert objects['passed'] and objects['shots'] == 36
assert objects['actors'][2]['shots'] == 0 and objects['actors'][2]['health'] == 180
assert invoke('run') == invoke('run', '--timings')
assert invoke('bench', '--repeats', '3')['checksum'] == objects['checksum']
assert all(not f['objects'][2]['using_primary'] for f in objects['tick_conditions'])
assert any(f['objects'][0]['using_primary'] for f in objects['tick_conditions'])
assert objects['tick_ai'][340]['objects'][0]['state'] == 'AI_ATTACK_OBJECT'
assert objects['tick_ai'][341]['objects'][0]['state'] == 'AI_IDLE'
assert not objects['tick_conditions'][341]['objects'][0]['using_primary']
print(f"Object world: three stable IDs, typed modules, condition inputs; checksum {objects['checksum']:08x}.")

# Full stock module lists across three factions; allocated object IDs.
scenario = ROOT / 'scenarios/three-faction-objects.json'
mixed = invoke('run', '--trace')
assert mixed['passed'] and mixed['shots'] == 24 and len(mixed['module_refs']) == 61
assert mixed['checksum_schema'] == 'rsage-object-world-state-v3'
assert [a['id'] for a in mixed['actors']] == [1, 2, 3]
assert [a['state'] for a in mixed['ai']] == ['AI_IDLE', 'AI_DEAD', 'AI_IDLE']
assert invoke('run') == invoke('run', '--timings')
print(f"Three factions: full stock modules, 61 update modules, Rebel dies at tick 220; checksum {mixed['checksum']:08x}.")

# Source-derived command path; movement and full death behavior remain boundaries.
scenario = ROOT / 'scenarios/ranger-command-path.json'
command = invoke('run', '--trace')
assert command['passed']
assert command['checksum_schema'] == 'rsage-object-world-state-v3'
assert command['shots'] == 63 and len(command['module_refs']) == 72
assert [a['shots'] for a in command['actors']] == [27, 36, 0]
assert [a['health'] for a in command['actors']] == [0, 45, 180]
assert command['actors'][0]['death_tick'] == 400
assert command['messages'] == json.loads(scenario.read_text())['messages']
transitions = []
previous = None
for frame in command['tick_ai']:
    states = [o['state'] for o in frame['objects']]
    if states != previous:
        transitions.append((frame['tick'], states[:2]))
        previous = states
    assert states[2] == 'AI_IDLE'
assert transitions == [
    (1, ['AI_ATTACK_OBJECT', 'AI_IDLE']),
    (61, ['AI_ATTACK_OBJECT', 'AI_ATTACK_OBJECT']),
    (151, ['AI_MOVE_TO', 'AI_ATTACK_OBJECT']),
    (241, ['AI_IDLE', 'AI_ATTACK_OBJECT']),
    (271, ['AI_ATTACK_OBJECT', 'AI_ATTACK_OBJECT']),
    (272, ['AI_IDLE', 'AI_ATTACK_OBJECT']),
    (301, ['AI_ATTACK_OBJECT', 'AI_ATTACK_OBJECT']),
    (402, ['AI_DEAD', 'AI_IDLE']),
]
assert command['tick_ai'][150]['objects'][0]['goal_position'] == [900, 1300, 0]
assert command['positions'] == [o['position'] for o in json.loads(scenario.read_text())['objects']]
assert [o['selected'] for o in command['tick_ai'][399]['objects']] == [True, True, False]
assert [o['selected'] for o in command['tick_ai'][400]['objects']] == [False, True, False]
assert [(b['tick'], b['object'], b['note']) for b in command['boundaries']] == [
    (150, 1, 'move: locomotor/pathfinder not ported'),
    (150, 1, 'move: group formation/pathfinding not ported'),
    (271, 1, 'attack: approach/chase not ported'),
    (400, 1, 'death: die modules not ported'),
]
command_plain = invoke('run')
assert command_plain == invoke('run', '--timings')
for key in ['actors', 'messages', 'random', 'checksum', 'ai', 'boundaries']:
    assert command_plain[key] == command[key], f'command tracing changed {key}'
assert invoke('bench', '--repeats', '3')['checksum'] == command['checksum']
print(f"Command path: attack/move/stop/re-attack/dead states; checksum {command['checksum']:08x}.")

# Terrain-backed worlds own position/partition state; commands still hold.
scenario = ROOT / 'scenarios/ranger-gameplay-terrain.json'
terrain_world = invoke('run', '--trace')
assert terrain_world['passed'] and terrain_world['checksum'] != command['checksum']
assert terrain_world['messages'] == command['messages']
# A partition enables idle return fire before the explicit tick-60 order.
assert terrain_world['events'][1]['source'] == 2 and terrain_world['events'][1]['tick'] == 5
assert [(a['health'], a['shots']) for a in terrain_world['actors']] == [(0.0, 27), (45.0, 36), (180.0, 0)]
assert len(terrain_world['tick_terrain']) == terrain_world['ticks']
assert terrain_world['terrain'] == terrain_world['tick_terrain'][-1]['report']
assert terrain_world['terrain']['terrain']['active_boundary'] == 0
assert len(terrain_world['terrain']['points']) == 3
assert terrain_world['tick_terrain'][0]['report']['rays']
assert terrain_world['checksum_schema'] == 'rsage-object-world-physics-v1'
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
assert len(terrain_world['tick_physics']) == terrain_world['ticks']
assert terrain_world['physics'] == terrain_world['tick_physics'][-1]['report']
assert invoke('run') == invoke('run', '--timings')
assert invoke('bench', '--repeats', '3')['checksum'] == terrain_world['checksum']
print(f"Terrain/partition attachment: stock geometry/cells, idle return fire; checksum {terrain_world['checksum']:08x}.")

# External-force diagnostic: real displacement/friction/terrain contact and re-attack.
scenario = ROOT / 'scenarios/ranger-physics-forces.json'
physics = invoke('run', '--trace')
assert physics['passed'] and physics['checksum_schema'] == 'rsage-object-world-physics-v1'
assert len(physics['tick_physics']) == physics['ticks'] == 720
by_tick = [{e['id']: e['position'] for e in f['report']['objects']} for f in physics['tick_partition']]
assert by_tick[59][2][0] == by_tick[60][2][0] == 1040.0
assert by_tick[61][2][0] > 1040.0  # Sleeping force recipient wakes on the next frame.
assert by_tick[119][2][0] > 1130.0 and by_tick[239][2][0] < 1050.0
assert by_tick[359][1][0] < 850.0 and by_tick[359][1][1] > 1400.0
assert by_tick[479][1][0] > 950.0 and by_tick[479][1][1] < 1350.0
for lo,hi in [(80,240),(340,480)]:
    assert not any(lo <= e['tick'] < hi and e['source'] == 1 for e in physics['events'])
assert any(240 <= e['tick'] < 300 for e in physics['events'])
assert any(e['tick'] >= 480 for e in physics['events'])
assert [(a['health'], a['shots']) for a in physics['actors']] == [(0.0, 30), (30.0, 36)]
assert invoke('run') == invoke('run', '--timings')
assert invoke('bench', '--repeats', '3')['checksum'] == physics['checksum']
print(f"Physics force demo: displaced/returned, idle return fire; checksum {physics['checksum']:08x}.")

# Source LEGS controller provider: explicit diagnostic goals, no pathfinder bypass.
scenario = ROOT / 'scenarios/ranger-locomotor-goals.json'
loco = invoke('run', '--trace')
assert loco['passed'] and loco['checksum_schema'] == 'rsage-object-world-locomotor-v1'
assert len(loco['tick_physics']) == loco['ticks'] == 780
positions = [{e['id']: e['position'] for e in f['report']['objects']} for f in loco['tick_partition']]
assert positions[30][1] == [950.0, 1350.0, 11.25]
assert positions[32][1][0] > 950.0 and positions[32][1][1] > 1350.0
assert positions[179][1][:2] == positions[239][1][:2] == [1010.0, 1400.0]
assert positions[419][1][:2] == [920.0, 1420.0]
assert positions[599][1] == positions[-1][1] == [950.0, 1350.0, 11.25]
assert all(p[2] == [1040.0, 1350.0, 13.75] for p in positions)
controller = loco['physics']['locomotors']['objects'][0]
d = controller['definition']
assert abs(d['speed'] - 20.0/30.0) < 0.000001
assert abs(d['acceleration'] - 100.0/900.0) < 0.000001
assert abs(d['turn_rate'] - 500.0*3.141592653589793/180.0/30.0) < 0.000001
assert d['stick_to_ground'] and controller['goal'] is None
assert loco['physics']['objects'][0]['state']['velocity'] == [0.0, 0.0, 0.0]
assert any(f['report']['locomotors']['objects'][0]['state']['turning'] != 0 for f in loco['tick_physics'])
assert loco['shots'] == 71 and loco['events'][0]['tick'] == 5
assert [(a['health'], a['shots']) for a in loco['actors']] == [(5.0, 36), (0.0, 35)]
assert invoke('run') == invoke('run', '--timings')
assert invoke('bench', '--repeats', '3')['checksum'] == loco['checksum']
print(f"Locomotor demo: turn/hold/return with autonomous duel; checksum {loco['checksum']:08x}.")

# Ordinary move order: original group dispatch, pathfind queue, A* route and path following.
scenario = ROOT / 'scenarios/ranger-move-route.json'
move = invoke('run', '--trace')
assert move['passed'] and move['checksum_schema'] == 'rsage-object-world-movement-v1'
assert [b['note'] for b in move['boundaries']] == ['death: die modules not ported']
positions = [next(e['position'] for e in f['report']['objects'] if e['id'] == 1) for f in move['tick_partition']]
states = [next(e['state'] for e in f['objects'] if e['id'] == 1) for f in move['tick_ai']]
bystander = [next(e['position'] for e in f['report']['objects'] if e['id'] == 2) for f in move['tick_partition']]
assert positions[0][:2] == [1010.0, 649.0]
# AIIdleState::doInitIdleState settles ground units onto their goal cell on frames 0-1.
assert positions[29][:2] == [1010.5, 650.5] and states[29] == 'AI_IDLE'
assert states[30] == 'AI_MOVE_TO' and positions[40][:2] != [1010.5, 650.5]
arrived = states.index('AI_IDLE', 30)
goal = next(e['goal_position'] for e in move['tick_ai'][arrived - 1]['objects'] if e['id'] == 1)
assert bystander[29][:2] == bystander[-1][:2] == [1960.5, 1640.5]
assert goal[:2] == [1890.5, 1580.5]
assert all(abs(a - b) < 1.0 for a, b in zip(positions[arrived][:2], goal[:2]))
# The route turns at the cliff band instead of heading straight for the goal.
turn = positions[(30 + arrived) // 2]
assert turn[0] > 1200.0 and turn[1] < 1300.0
assert positions[-1] == positions[arrived]
assert all(o['state']['velocity'] == [0.0, 0.0, 0.0] for o in move['physics']['objects'])
assert invoke('run') == invoke('run', '--timings')
assert invoke('bench', '--repeats', '3')['checksum'] == move['checksum']
print(f"Move order: original route followed, idle at tick {arrived + 1}; checksum {move['checksum']:08x}.")

# Two-unit move, stop and attack: original findAttackPath approach, then a duel.
scenario = ROOT / 'scenarios/ranger-move-attack.json'
duel = invoke('run', '--trace')
assert duel['passed'] and duel['checksum_schema'] == 'rsage-object-world-movement-v1'
pos = lambda i, id: next(e['position'] for e in duel['tick_partition'][i]['report']['objects'] if e['id'] == id)
state = lambda i, id: next(e['state'] for e in duel['tick_ai'][i]['objects'] if e['id'] == id)
assert state(100, 1) == 'AI_MOVE_TO' and state(299, 1) == 'AI_IDLE'  # moved, then stopped at 300
stopped = pos(299, 1)
assert stopped[:2] != [1010.5, 650.5] and pos(329, 1) == stopped
first = duel['events'][0]
assert state(331, 1) == 'AI_ATTACK_OBJECT' and pos(400, 1) != stopped  # approach out of range
assert first['source'] == 1 and first['tick'] > 400
assert pos(first['tick'] - 1, 2)[:2] == [1250.5, 1050.5]  # the victim never moves
assert any(e['source'] == 2 and e['tick'] >= 600 for e in duel['events'])  # in range: no approach
assert [(a['id'], a['health'], a['shots']) for a in duel['actors']] == [(1, 25.0, 36), (2, 0.0, 31)]
assert [b['note'] for b in duel['boundaries']] == ['death: die modules not ported']
assert invoke('run') == invoke('run', '--timings')
assert invoke('bench', '--repeats', '3')['checksum'] == duel['checksum']
print(f"Move/stop/attack: approach fires at tick {first['tick']}, Ranger 2 dies; checksum {duel['checksum']:08x}.")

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
assert spawned == invoke('run', '--timings')
assert invoke('bench', '--repeats', '3')['checksum'] == spawned['checksum']
print(f"Map objects: 142 of 784 Tournament Desert entries spawned; checksum {spawned['checksum']:08x}.")

# Map structures are Pathfinder obstacles: a move order routes around two buildings.
scenario = ROOT / 'scenarios/ranger-move-map.json'
routed = invoke('run', '--trace')
assert routed['passed'] and routed['checksum_schema'] == 'rsage-object-world-movement-v1'
footprints = {tuple(c): o for c, o, _ in routed['obstacles'] if o}
assert len(set(footprints.values())) == 32 and len(footprints) == 1329
assert not [b for b in routed['boundaries'] if b['object'] >= 143]
pos = [next(e['position'] for e in f['report']['objects'] if e['id'] == 143) for f in routed['tick_partition']]
states = [next(e['state'] for e in f['objects'] if e['id'] == 143) for f in routed['tick_ai']]
cell = lambda p: (int(p[0] // 10), int(p[1] // 10))
# The straight line crosses buildings 137 and 134; the route passes north of 137 and
# only grazes one corner cell of 134 while the locomotor cuts between path nodes.
assert all(footprints.get(cell(p)) != 137 for p in pos)
assert [i for i, p in enumerate(pos) if cell(p) in footprints] == [451, 452, 453]
assert max(p[1] for p in pos[:400]) > 1300.0
arrived = states.index('AI_IDLE', 31)
assert arrived == 501 and pos[arrived][:2] == pos[-1][:2]
assert next(e['goal_position'] for e in routed['tick_ai'][arrived - 1]['objects'] if e['id'] == 143)[:2] == [1480.5, 1280.5]
assert invoke('run') == invoke('run', '--timings')
assert invoke('bench', '--repeats', '3')['checksum'] == routed['checksum']
print(f"Map obstacles: {len(footprints)} footprint cells from 32 structures; route idle at tick {arrived + 1}; "
      f"checksum {routed['checksum']:08x}.")

# Infantry group orders: gather, then a column march around the cliff band.
scenario = ROOT / 'scenarios/ranger-group-move.json'
group = invoke('run', '--trace')
assert group['passed'] and group['checksum_schema'] == 'rsage-object-world-movement-v1'
assert group['boundaries'] == []
state = lambda t, i: next(e['state'] for e in group['tick_ai'][t]['objects'] if e['id'] == i)
where = lambda t, i: next(e['position'] for e in group['tick_partition'][t]['report']['objects'] if e['id'] == i)
assert [state(31, i) for i in (1, 2, 3)] == ['AI_MOVE_AND_TIGHTEN', 'AI_MOVE_AND_TIGHTEN', 'AI_IDLE']
assert all(state(301, i) == 'AI_FOLLOW_PATH' for i in (1, 2, 3))
arrived = [next(t for t in range(301, group['ticks']) if all(state(u, i) == 'AI_IDLE' for u in range(t, t + 5))) + 1
           for i in (1, 2, 3)]
assert arrived == [2043, 1995, 2000], arrived
ends = [where(group['ticks'] - 1, i)[:2] for i in (1, 2, 3)]
assert len({tuple(e) for e in ends}) == 3 and all(abs(e[0] - 1899) < 40 and abs(e[1] - 1597) < 40 for e in ends), ends
assert invoke('run') == invoke('run', '--timings')
assert invoke('bench', '--repeats', '3')['checksum'] == group['checksum']
print(f"Group move: three Rangers gather, march in columns, idle by tick {max(arrived)}; checksum {group['checksum']:08x}.")

# ThingFactory coverage: every stock template constructed in one world.
factory = json.loads(check_output([str(ROOT/'target/release/rsage'), '--json', 'sim', 'factory', '--profile', str(args.profile)], cwd=ROOT))
assert not factory['failures'] and factory['objects'] == factory['templates'] > 2000
assert factory['modules']['ActiveBody'][1] == 0 and factory['modules']['ObjectSMCHelper'] == [0, factory['objects']]
print(f"Factory: {factory['objects']} stock objects, {factory['update_modules']} update modules, "
      f"{sum(1 for c in factory['modules'].values() if c[0])} ported / {len(factory['modules'])} module types.")


# No user input: the scripted attack brings enemies into idle auto-acquire range.
scenario = ROOT / 'scenarios/ranger-sandbox.json'
sandbox = invoke('run', '--trace')
assert sandbox['passed']
assert [(a['health'], a['shots']) for a in sandbox['actors']] == [(0.0, 15), (0.0, 51), (30.0, 51), (0.0, 21)]
assert {e['source'] for e in sandbox['events']} == {1, 2, 3, 4}
assert all(m['player'] == 2 for m in sandbox['messages'])
assert invoke('run') == invoke('run', '--timings')
print('Sandbox: all four Rangers fight without user orders; Ranger 3 survives with 30 health.')
