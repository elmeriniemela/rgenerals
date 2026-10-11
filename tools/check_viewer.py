#!/usr/bin/env python3
"""Headless CLI/diagram/model-scene comparison; never creates a window or GPU."""
import argparse
import json
import os
from headless import check_output

from workflow import ROOT, DEFAULT_MAP, DEFAULT_MODEL

parser = argparse.ArgumentParser()
parser.add_argument('--profile', required=True)
parser.add_argument('--scenario', action='append', help='Defaults to all shipped probes')
parser.add_argument('--headless-only', action='store_true', help='Compare scene assets without opening a window')
args = parser.parse_args()
scenarios = args.scenario or [f'scenarios/{name}.json' for name in [
    'ranger-weapon-body', 'ranger-attack-states', 'ranger-scheduled-attack', 'ranger-scheduled-duel',
    'ranger-range-inside', 'ranger-range-boundary', 'ranger-range-outside']]
cli = [str(ROOT/'target/release/rsage'), '--json']
viewer = [str(ROOT/'target/release/rsage-viewer'), '--profile', args.profile]
headless_env = os.environ.copy()
for variable in ('DISPLAY', 'WAYLAND_DISPLAY'):
    headless_env.pop(variable, None)


def run(command):
    return json.loads(check_output(command, cwd=ROOT, timeout=60, env=headless_env))


# Fail serialization/loading mismatches before creating any GPU or window.
assets = {kind: run(cli + ['assets', kind, '--profile', args.profile, path])
          for kind, path in [('map', DEFAULT_MAP), ('model', DEFAULT_MODEL)]}
inspection = run(viewer + [scenarios[0], '--world-view', '--inspect-scene'])
assert inspection['passed'] and inspection['rendered_frames'] == 0 and inspection['adapter'] is None
for kind in assets:
    assert inspection[kind] == assets[kind], f'headless scene {kind} metadata differs from CLI'
# The very same immutable plan feeds GPU buffers/bindings. Check every original
# contiguous texture run and index range without creating a device.
model=assets['model'];plan=inspection['model_draw_plan'];expected=[];offset=0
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
assert plan['batches']==expected, 'headless material draw preparation differs'
# Batch-sample the same explicit idle clip in the CLI once. Compare the viewer's
# pose at every tick, including loop resets, with that headless asset sampler.
clip_path='art/w3d/airngr_sta.w3d'
animated=run(cli+['assets','animation','--profile',args.profile,clip_path]+[str(v) for f in range(168) for v in ('--frame',f)])
pose_by_frame={p['sampled_frame']:p['geometry_sha256'] for p in animated['poses']}
results = []
if not args.headless_only:
    for scenario in scenarios:
        headless = run(cli + ['sim', 'run', '--profile', args.profile, scenario, '--trace'])
        for mode, flags in [('diagram', []), ('combat', ['--world-view','--animation',clip_path])]:
            viewed = run(viewer + [scenario, '--headless-run'] + flags)
            assert headless['passed'] and viewed['passed'], (scenario, mode)
            assert viewed['rendered_frames'] == 0 and viewed['adapter'] is None, (scenario, mode)
            for key in ['ticks', 'checksum', 'tick_checksums']:
                assert viewed[key] == headless[key], f'{scenario}/{mode}: viewer changed {key}'
            if mode == 'combat':
                assert viewed['model_draw_plan']==plan
                assert viewed['animation']==animated['animation']
                assert len(viewed['animation_trace'])==viewed['ticks']
                for tick,pose in enumerate(viewed['animation_trace'],1):
                    assert pose['tick']==tick
                    # Installed clip has 30fps; one frame per 30Hz simulation tick.
                    expected_frame=tick%(animated['animation']['clip']['frame_count']-1)
                    assert pose['requested_frame']==expected_frame and pose['sampled_frame']==expected_frame
                    assert pose['geometry_sha256']==pose_by_frame[expected_frame]
                assert viewed['animation_pose']['geometry_sha256']==viewed['animation_trace'][-1]['geometry_sha256']
            else:
                assert viewed['model_draw_plan'] is None
            if mode == 'combat':
                for kind in assets:
                    assert viewed[kind] == assets[kind], f'headless scene {kind} metadata differs from CLI'
                if headless['positions'] is None:
                    assert 'display-only' in viewed['placement']
                else:
                    assert 'authoritative fixed' in viewed['placement']
                    assert [a['position'] for a in viewed['actors']] == headless['positions']
                    assert viewed['range_queries'] == headless['range_queries']
            # Both presentations must show final authoritative actor counters.
            for shown, actual in zip(viewed['actors'], headless['actors'], strict=True):
                for key in ['id', 'player', 'health', 'shots', 'ammo']:
                    assert shown[key] == actual[key], f'{scenario}/{mode}: actor {key} differs'
            results.append({'scenario': scenario, 'mode': mode, 'ticks': viewed['ticks'],
                'checksum': f"{viewed['checksum']:08x}", 'rendered_frames': viewed['rendered_frames'],
                'adapter': viewed['adapter'], 'passed': True})
print(json.dumps({'evidence': 'headless asset/presentation preparation and shared-core tick agreement; no GPU or stock executable',
    'headless_assets_match': True, 'results': results}, indent=2))
