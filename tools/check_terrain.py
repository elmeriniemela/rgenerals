#!/usr/bin/env python3
"""Compare installed map bytes to extracted original routines; optionally render."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess

ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument('--profile', required=True)
parser.add_argument('--map', default='maps/tournament desert/tournament desert.map')
parser.add_argument('--viewer', action='store_true', help='Also verify a real GPU/window preview')
args = parser.parse_args()
cli = str(ROOT / 'target/release/rsage')
base = [cli, '--json', 'assets']
report = json.loads(subprocess.check_output(
    base + ['map', '--profile', args.profile, args.map], cwd=ROOT, timeout=60))
stored = subprocess.check_output([cli, 'assets', 'read', '--profile', args.profile, args.map],
                                 cwd=ROOT, timeout=60)
oracle = ROOT / 'target/reference/terrain/oracle'
if not oracle.exists():
    raise SystemExit('Run python3 tools/reference/terrain.py --check first')

def original(kind, data, version):
    request = f'1\n{kind} {len(data)} {version}\n' + ' '.join(map(str, data)) + '\n'
    return json.loads(subprocess.check_output([str(oracle)], input=request, text=True,
                                              cwd=ROOT, timeout=60))[0]

def sha(data):
    return hashlib.sha256(data).hexdigest()

# Actual installed compressed bytes are passed through the whole original decoder.
# Keep proprietary bytes in memory, never in reference fixtures/release archives.
if stored[:4] != b'EAR\0':
    raise SystemExit('This original-routine integration currently requires an EAR/RefPack map')
expected_size = struct.unpack_from('<I', stored, 4)[0]
decoded = original(0, stored[8:], expected_size)
assert decoded['length'] == expected_size
assert decoded['consumed'] == len(stored) - 8
data = bytes(decoded['bytes'])
summary = report['summary']
assert sha(stored) == summary['stored_sha256']
assert sha(data) == summary['decoded_sha256']
assert data[:4] == b'CkMp'
count = struct.unpack_from('<i', data, 4)[0]
position = 8
symbols = {}
for _ in range(count):
    length = data[position]
    position += 1
    name = data[position:position+length].decode('latin1')
    position += length
    symbol = struct.unpack_from('<I', data, position)[0]
    position += 4
    symbols[symbol] = name
chunks = []
heights = None
while position < len(data):
    symbol, version, length = struct.unpack_from('<IHi', data, position)
    position += 10
    payload = data[position:position+length]
    position += length
    name = symbols[symbol]
    chunks.append({'name': name, 'version': version, 'bytes': length})
    if name == 'HeightMapData':
        heights = original(1, payload, version)
assert position == len(data)
assert chunks == summary['chunks']
assert heights is not None
for field in ['width', 'height', 'border', 'boundaries']:
    assert heights[field] == summary[field], field
assert sha(bytes(heights['bytes'])) == summary['heights_sha256']
assert min(heights['bytes']) == summary['min_height_sample']
assert max(heights['bytes']) == summary['max_height_sample']
result = {'evidence': 'source-derived whole original routines on local installed data; not stock executable',
          'map': report, 'original_routines_match': True}
if args.viewer:
    viewed = json.loads(subprocess.check_output([str(ROOT/'target/release/rsage-viewer'),
        '--profile', args.profile, '--map', args.map, '--smoke-test'], cwd=ROOT, timeout=60))
    assert viewed['passed'] and viewed['rendered_frames'] >= 30
    assert viewed['map'] == report, 'viewer and CLI loaded different map data'
    result['viewer'] = {key: viewed[key] for key in ['passed', 'rendered_frames', 'adapter']}
print(json.dumps(result, indent=2))
