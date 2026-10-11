#!/usr/bin/env python3
"""Compare installed map bytes to extracted original routines; headless only."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess
from headless import check_output

ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument('--profile', required=True)
parser.add_argument('--map', default='maps/tournament desert/tournament desert.map')
args = parser.parse_args()
cli = str(ROOT / 'target/release/rsage')
base = [cli, '--json', 'assets']
report = json.loads(check_output(
    base + ['map', '--profile', args.profile, args.map], cwd=ROOT, timeout=60))
stored = check_output([cli, 'assets', 'read', '--profile', args.profile, args.map],
                                 cwd=ROOT, timeout=60)
oracle = ROOT / 'target/reference/terrain/oracle'
if not oracle.exists():
    raise SystemExit('Run python3 tools/reference/terrain.py --check first')

def original(kind, data, version):
    request = f'1\n{kind} {len(data)} {version}\n' + ' '.join(map(str, data)) + '\n'
    return json.loads(check_output([str(oracle)], input=request, text=True,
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
blend_payload = None
while position < len(data):
    symbol, version, length = struct.unpack_from('<IHi', data, position)
    position += 10
    payload = data[position:position+length]
    position += length
    name = symbols[symbol]
    chunks.append({'name': name, 'version': version, 'bytes': length})
    if name == 'BlendTileData':
        blend_payload = (payload, version)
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
# Independent original base-atlas packing/UV/TGA paths on the installed data.
assert blend_payload is not None
payload,version=blend_payload
prefix=f"{summary['width']} {summary['height']} {version}\n{len(payload)}\n"+' '.join(map(str,payload))+'\n'
tile_oracle=ROOT/'target/reference/terrain_tiles/oracle'
original_tiles=json.loads(check_output([str(tile_oracle)],input='0 '+prefix,text=True,cwd=ROOT,timeout=60))
blend=summary['blend'];atlas=report['terrain_texture']
assert original_tiles['height']==atlas['height']==blend['atlas_height']
assert original_tiles['classes']==[[c[k] for k in ('first_tile','num_tiles','width','name')]+c['origin'] for c in blend['classes']]
assert sha(struct.pack(f"<{len(original_tiles['indices'])}h",*original_tiles['indices']))==blend['tile_indices_sha256']
def rotate_bits(values, flip):
    return values[2:]+values[:2] if flip else values
def rotate_alpha(values, flip):
    return values[1:]+values[:1] if flip else values
cell_uv=b'';blend_uv=b'';blend_alpha=b'';flipped=custom=0
for y in range(summary['height']-1):
    for x in range(summary['width']-1):
        sample=y*summary['width']+x
        flip=original_tiles['blend_flip'][sample]
        uv=rotate_bits(original_tiles['uv_bits'][sample], flip)
        second=rotate_bits(original_tiles['blend_uv_bits'][sample], flip)
        alpha=rotate_alpha(original_tiles['blend_alpha'][sample], flip)
        cell_uv+=struct.pack('<8I',*uv)
        blend_uv+=struct.pack('<8I',*second)
        blend_alpha+=b''.join(struct.pack('<f', v/255) for v in alpha)
        flipped+=flip;custom+=original_tiles['blend_custom'][sample]
assert sha(cell_uv)==atlas['cell_uv_sha256']
assert sha(blend_uv)==atlas['blend_uv_sha256']
assert sha(blend_alpha)==atlas['blend_alpha_sha256']
assert flipped==atlas['flipped_cells'] and custom==atlas['custom_edge_cells']
assert sha(struct.pack(f"<{len(original_tiles['blend_indices'])}h",*original_tiles['blend_indices']))==blend['blend_indices_sha256']
request='2 '+prefix
for texture in atlas['textures']:
    image=check_output([cli,'assets','read','--profile',args.profile,texture['path']],cwd=ROOT,timeout=60)
    assert sha(image)==texture['sha256']
    request+=str(len(image))+'\n'+' '.join(map(str,image))+'\n'
packed=check_output([str(tile_oracle)],input=request.encode(),cwd=ROOT,timeout=60)
assert sha(packed)==atlas['packed_a1r5g5b5_sha256']
rgba=bytearray()
for (pixel,) in struct.iter_unpack('<H',packed):
    for shift in (10,5,0):
        v=(pixel>>shift)&31;rgba.append((v<<3)|(v>>2))
    rgba.append(255 if pixel&0x8000 else 0)
assert sha(rgba)==atlas['rgba_sha256']
result = {'base_atlas_original_routines_match':True,'primary_blends_original_routines_match':True,'flipped_cells':flipped,'custom_edge_cells':custom,'evidence': 'source-derived whole original routines on local installed data; not stock executable',
          'map': report, 'original_routines_match': True}
print(json.dumps(result, indent=2))
