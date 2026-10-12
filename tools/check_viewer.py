#!/usr/bin/env python3
"""Headless CLI/diagram/model-scene comparison; never creates a window or GPU."""
import argparse
import math
import struct
import json
import os
from headless import check_output

from workflow import ROOT, DEFAULT_MAP, DEFAULT_MODEL

parser = argparse.ArgumentParser()
parser.add_argument('--profile', required=True)
parser.add_argument('--scenario', action='append', help='Defaults to all shipped probes')
args = parser.parse_args()
# Only scenarios with a map are viewable; the rest are headless-only probes.
scenarios = args.scenario or sorted(str(p.relative_to(ROOT)) for p in (ROOT/'scenarios').glob('*.json')
                                    if 'terrain' in json.loads(p.read_text()))
cli = [str(ROOT/'target/release/rsage'), '--json']
viewer = [str(ROOT/'target/release/rsage-viewer'), '--profile', args.profile]
headless_env = os.environ.copy()
for variable in ('DISPLAY', 'WAYLAND_DISPLAY'):
    headless_env.pop(variable, None)


def run(command):
    return json.loads(check_output(command, cwd=ROOT, timeout=60, env=headless_env))


assets = {kind: run(cli + ['assets', kind, '--profile', args.profile, path])
          for kind, path in [('map', DEFAULT_MAP), ('model', DEFAULT_MODEL)]}
# The very same immutable plan feeds GPU buffers/bindings. Check every original
# contiguous texture run and index range without creating a device.
model=assets['model'];expected=[];offset=0
for mesh in model['meshes']:
    mat=mesh['material'];ids=mat['triangle_texture_ids'];first=0
    while first<len(ids):
        end=first+1
        while end<len(ids) and ids[end]==ids[first]:end+=1
        expected.append({'indices':{'start':offset,'end':offset+(end-first)*3},
            'texture':mesh['texture_indices'][ids[first]],
            'diffuse':[v/255 for v in mat['diffuse']]+[mat['opacity']],
            'emissive':[v/255 for v in mat['emissive']]+[0.0],
            'additive':mat['shader'][3]==1,'depth_write':mat['shader'][1]!=0})
        offset+=(end-first)*3;first=end
expected.sort(key=lambda b:b['additive'])
# Batch-sample the same explicit idle clip in the CLI once. Compare the viewer's
# pose at every tick, including loop resets, with that headless asset sampler.
clip_path='art/w3d/airngr_sta.w3d'
animated=run(cli+['assets','animation','--profile',args.profile,clip_path]+[str(v) for f in range(168) for v in ('--frame',f)])
pose_by_frame={p['sampled_frame']:p['geometry_sha256'] for p in animated['poses']}
fire_path='art/w3d/airngr_ata.w3d'
fire=run(cli+['assets','animation','--profile',args.profile,fire_path]+[str(v) for f in range(6) for v in ('--frame',f)])
assert fire['animation']['clip']['frame_count']==6 and fire['animation']['clip']['frame_rate']==30
fire_poses={p['sampled_frame']:p['geometry_sha256'] for p in fire['poses']}
run_path='art/w3d/airngr_rna.w3d'
run_clip=run(cli+['assets','animation','--profile',args.profile,run_path]+[str(v) for f in range(56) for v in ('--frame',f)])
assert run_clip['animation']['clip']['frame_count']==56 and run_clip['animation']['clip']['frame_rate']==30
run_poses={p['sampled_frame']:p['geometry_sha256'] for p in run_clip['poses']}
def F(x):
    '''Round to binary32 (Rust f32 arithmetic is IEEE single, round-to-nearest).'''
    return struct.unpack('f',struct.pack('f',x))[0]


def advance(frame, delta, frames):
    frame=F(frame+delta); end=F(frames-1)
    if frame>=end: frame=F(frame-end)
    if frame>=end: frame=F(0)
    return frame


def verify_rifle(viewed, baseline):
    assert viewed['rifle_clip']==fire['animation']
    production='tick_conditions' in baseline
    assert production, 'viewable scenarios are object worlds'
    if production:
        assert viewed['checksum_schema']==baseline['checksum_schema']
        assert viewed['module_refs']==baseline['module_refs']
        assert viewed['conditions']==baseline['conditions']
        assert viewed['tick_conditions']==baseline['tick_conditions']
    assert len(viewed['actor_animation_trace'])==viewed['ticks']
    assert viewed['actor_poses']==viewed['actor_animation_trace'][-1]['actors']
    tracks={a['id']:{'firing':False,'moving':False,'frame':F(0),'mult':F(1)} for a in baseline['actors']}
    vertices=sum(m['vertex_count'] for m in assets['model']['meshes'])
    for tick,frame in enumerate(viewed['actor_animation_trace'],1):
        assert frame['tick']==tick
        shown=[(i,a) for i,a in enumerate(baseline['actors']) if a['player']<1000]
        for index,((source,actor),pose) in enumerate(zip(shown,frame['actors'],strict=True)):
            state=tracks[actor['id']]
            firing=baseline['tick_conditions'][tick-1]['objects'][source]['using_primary']
            # MOVING (W3DModelDraw::adjustAnimSpeedToMovementSpeed, DistanceCovered 30).
            moving=False; speed=0.0
            if production:
                ai=next(o for o in baseline['tick_ai'][tick-1]['objects'] if o['id']==actor['id'])
                moving=not firing and ai.get('moving',False)
                v=next((o['state']['velocity'] for o in baseline['tick_physics'][tick-1]['report']['objects'] if o['id']==actor['id']),[0,0,0]) if 'tick_physics' in baseline else [0,0,0]
                v=[F(x) for x in v]  # JSON's shortest f32 text is not the exact binary32
                speed=F(math.sqrt(F(F(F(v[0]*v[0])+F(v[1]*v[1]))+F(v[2]*v[2]))))
            if firing != state['firing'] or moving != state['moving']: state['frame']=F(0); state['mult']=F(1)
            elif moving:
                if speed>0:
                    desired=F(F(30/speed)*F(1000/30)); natural=F(F(56*1000)/30)
                    if desired>0: state['mult']=F(natural/desired)
                state['frame']=advance(state['frame'],state['mult'],56)
            else: state['frame']=advance(state['frame'],F(1),6 if firing else 168)
            state['firing']=firing; state['moving']=moving
            sampled=round(state['frame'])  # FISTP nearest-even
            if sampled>=(56 if moving else 6 if firing else 168): sampled=0
            assert pose['id']==actor['id'] and pose['firing']==firing
            assert pose['clip']==(fire_path if firing else run_path if moving else clip_path), (tick, pose['clip'])
            assert F(pose['requested_frame'])==state['frame'] and pose['sampled_frame']==sampled, (tick, pose, state)
            assert pose['vertex_offset']==index*vertices
            assert pose['geometry_sha256']==(fire_poses if firing else run_poses if moving else pose_by_frame)[sampled]
    if production and any(o.get('moving') for f in baseline['tick_ai'] for o in f['objects']):
        assert any(p['clip']==run_path for f in viewed['actor_animation_trace'] for p in f['actors'])
    if baseline['shots']:
        assert any(p['firing'] for f in viewed['actor_animation_trace'] for p in f['actors'])
    else:
        assert not any(p['firing'] for f in viewed['actor_animation_trace'] for p in f['actors'])




def check_terrain_plan(terrain_plan):
    map_asset = assets['map']
    cells = (map_asset['summary']['width']-1)*(map_asset['summary']['height']-1)
    assert terrain_plan['vertex_count'] == cells*4 and terrain_plan['triangle_count'] == cells*2
    texture = map_asset['terrain_texture']
    for key in ['cell_uv_sha256', 'blend_uv_sha256', 'blend_alpha_sha256', 'flipped_cells', 'custom_edge_cells']:
        assert terrain_plan[key] == texture[key], key
    coverage = texture['coverage']
    assert 'primary blend' in coverage and 'custom edges' in coverage and 'extra blends' in coverage and 'cliff' in coverage
    # The classification overlay (G) is prepared at load for every scenario.
    assert terrain_plan['pathfind_grid']['water_polygons'] > 0 and terrain_plan['classification_sha256']


results = []
classification = {}
for scenario in scenarios:
    headless = run(cli + ['sim', 'run', '--profile', args.profile, scenario, '--trace'])
    # Map ObjectsList objects (players 1000+) are simulated but not presented.
    presented = [i for i, a in enumerate(headless['actors']) if a['player'] < 1000]
    shown_actors = [headless['actors'][i] for i in presented]
    source = json.loads((ROOT/scenario).read_text())
    assert source['terrain']['map'] == DEFAULT_MAP, 'asset comparison assumes the default map'
    viewed = run(viewer + [scenario, '--headless-run'])
    assert headless['passed'] and viewed['passed'], scenario
    assert viewed['rendered_frames'] == 0 and viewed['adapter'] is None, scenario
    for key in ['ticks', 'checksum', 'tick_checksums', 'review', 'expectations']:
        assert viewed[key] == headless[key], f'{scenario}: viewer changed {key}'
    for key in ['ai', 'tick_ai', 'messages', 'boundaries', 'terrain', 'tick_terrain',
                'partition', 'tick_partition', 'physics', 'tick_physics']:
        assert viewed[key] == headless[key], f'{scenario}: viewer changed {key}'
    check_terrain_plan(viewed['terrain_draw_plan'])
    classification[scenario] = viewed['terrain_draw_plan']['classification_sha256']
    assert viewed['model_draw_plan']['batches'] == expected, 'headless material draw preparation differs'
    for kind in assets:
        assert viewed[kind] == assets[kind], f'headless scene {kind} metadata differs from CLI'
    assert viewed['animation'] == animated['animation']
    assert len(viewed['animation_trace']) == viewed['ticks']
    for tick, pose in enumerate(viewed['animation_trace'], 1):
        assert pose['tick'] == tick
        # Installed clip has 30fps; one frame per 30Hz simulation tick.
        expected_frame = tick % (animated['animation']['clip']['frame_count']-1)
        assert pose['requested_frame'] == expected_frame and pose['sampled_frame'] == expected_frame
        assert pose['geometry_sha256'] == pose_by_frame[expected_frame]
    assert viewed['animation_pose']['geometry_sha256'] == viewed['animation_trace'][-1]['geometry_sha256']
    foot = -assets['model']['bounds_min'][2] + 0.5
    assert len(viewed['tick_instances']) == headless['ticks']
    for frame, partition in zip(viewed['tick_instances'], headless['tick_partition'], strict=True):
        entries = {e['id']: e for e in partition['report']['objects']}
        for actor, instance in zip(shown_actors, frame['instances'], strict=True):
            entry = entries[actor['id']]
            p = entry['position']
            assert instance['yaw'] == -entry['angle']
            want = [p[0], p[2] + foot, p[1]]
            assert all(abs(a-b) < 0.0001 for a, b in zip(instance['position'], want, strict=True))
    verify_rifle(viewed, headless)
    for shown, actual in zip(viewed['actors'], shown_actors, strict=True):
        for key in ['id', 'player', 'health', 'shots', 'ammo']:
            assert shown[key] == actual[key], f'{scenario}: actor {key} differs'
    results.append({'scenario': scenario, 'mode': 'world', 'ticks': viewed['ticks'],
        'checksum': f"{viewed['checksum']:08x}", 'expectations': len(viewed['expectations']),
        'rendered_frames': viewed['rendered_frames'], 'adapter': viewed['adapter'], 'passed': True})
# Structure footprints repaint the static classification.
if {'scenarios/ranger-move-map.json', 'scenarios/ranger-move-route.json'} <= classification.keys():
    assert classification['scenarios/ranger-move-map.json'] != classification['scenarios/ranger-move-route.json']
# Sandbox input: scripted clicks at game points go through camera projection and
# picking into GameMessages; the exported session replays to the same checksums.
session = ROOT / 'target/viewer/sandbox-session.json'
played = run(viewer + ['scenarios/ranger-sandbox.json', '--headless-run', '--input',
                       'scenarios/inputs/ranger-sandbox.json', '--export', str(session)])
replay = run(cli + ['sim', 'run', '--profile', args.profile, str(session), '--trace'])
assert played['passed'] and replay['passed']
assert replay['tick_checksums'] == played['tick_checksums'] and replay['messages'] == played['messages']
typed = [(m['tick'], m['message']['type']) for m in played['messages'] if m['player'] == 1]
assert typed == [(30, 'create_selected_group'), (31, 'do_move_to'), (60, 'create_selected_group'),
                 (61, 'do_attack_object'), (300, 'create_selected_group'), (320, 'do_stop'),
                 (330, 'do_attack_object')], typed
picked = [m['message'].get('objects', m['message'].get('target')) for m in played['messages'][:7]]
assert picked == [[1], None, [2], 3, [1], None, 4], picked
assert played['messages'][1]['message']['position'][:2] == [1100.0, 760.0]
assert [b['note'] for b in replay['boundaries']] == ['death: die modules not ported'] * 3
assert [(a['health'], a['shots']) for a in replay['actors']] == [(0.0, 19), (0.0, 51), (0.0, 27), (10.0, 45)]
results.append({'scenario': 'scenarios/ranger-sandbox.json', 'mode': 'scripted-input',
                'ticks': played['ticks'], 'checksum': f"{played['checksum']:08x}",
                'rendered_frames': played['rendered_frames'], 'adapter': played['adapter'], 'passed': True})
# Shift-left-click group selection and a two-Ranger group move, replayed in the CLI.
session = ROOT / 'target/viewer/group-session.json'
played = run(viewer + ['scenarios/ranger-sandbox.json', '--headless-run', '--input',
                       'scenarios/inputs/ranger-sandbox-group.json', '--export', str(session)])
replay = run(cli + ['sim', 'run', '--profile', args.profile, str(session), '--trace'])
assert played['passed'] and replay['passed']
assert replay['tick_checksums'] == played['tick_checksums'] and replay['messages'] == played['messages']
own = [m['message'] for m in played['messages'] if m['player'] == 1]
assert own[:2] == [{'type': 'create_selected_group', 'new_group': True, 'objects': [1]},
                   {'type': 'create_selected_group', 'new_group': False, 'objects': [2]}], own
assert own[2]['type'] == 'do_move_to' and own[2]['position'][:2] == [1150.0, 860.0]
state = lambda t, i: next(e['state'] for e in replay['tick_ai'][t]['objects'] if e['id'] == i)
where = lambda t, i: next(e['position'] for e in replay['tick_partition'][t]['report']['objects'] if e['id'] == i)
assert state(33, 1) == state(33, 2) == 'AI_MOVE_TO' and state(440, 1) == state(440, 2) == 'AI_IDLE'
ends = [where(440, i) for i in (1, 2)]
assert ends[0][:2] != ends[1][:2] and all(abs(e[0]-1150) < 40 and abs(e[1]-860) < 40 for e in ends), ends
results.append({'scenario': 'scenarios/ranger-sandbox.json', 'mode': 'scripted-group-input',
                'ticks': played['ticks'], 'checksum': f"{played['checksum']:08x}",
                'rendered_frames': played['rendered_frames'], 'adapter': played['adapter'], 'passed': True})
print(json.dumps({'evidence': 'headless asset/presentation preparation and shared-core tick agreement; no GPU or stock executable',
    'headless_assets_match': True, 'results': results}, indent=2))
