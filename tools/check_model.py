#!/usr/bin/env python3
"""Local W3D format/static-pose comparison; optional real viewer integration."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess

ROOT=Path(__file__).resolve().parents[1]
p=argparse.ArgumentParser()
p.add_argument('--profile',required=True)
p.add_argument('--model',default='art/w3d/airngr_skn.w3d')
p.add_argument('--map',default='maps/tournament desert/tournament desert.map')
p.add_argument('--viewer',action='store_true')
args=p.parse_args()
cli=str(ROOT/'target/release/rsage')
report=json.loads(subprocess.check_output([cli,'--json','assets','model','--profile',args.profile,args.model],cwd=ROOT,timeout=60))
def children(data):
    pos=0
    while pos<len(data):
        kind,length=struct.unpack_from('<II',data,pos);pos+=8;length &= 0x7fffffff
        yield kind,data[pos:pos+length]
        pos+=length
    assert pos==len(data)
def fixed(data):return data.split(b'\0',1)[0].decode('ascii')
def oracle(pivots,vertices):
    executable=ROOT/'target/reference/w3d/oracle'
    if not executable.exists():raise SystemExit('Run python3 tools/reference/w3d.py --check first')
    raw=['1',str(len(pivots)//60),' '.join(map(str,pivots)),str(len(vertices))]
    raw+=[' '.join(map(str,v)) for v in vertices]
    return json.loads(subprocess.check_output([str(executable)],input='\n'.join(raw)+'\n',text=True,cwd=ROOT,timeout=60))[0]
files=[]
for info in report['files']:
    data=subprocess.check_output([cli,'assets','read','--profile',args.profile,info['path']],cwd=ROOT,timeout=60)
    assert len(data)==info['bytes'] and hashlib.sha256(data).hexdigest()==info['sha256']
    files.append(list(children(data)))
pivots=None
for file in files:
    for kind,data in file:
        if kind==0x100:
            nested=dict(children(data))
            if fixed(nested[0x101][4:20])==report['hierarchy']:
                pivots=nested[0x102]
assert pivots is not None, 'integration requires a referenced hierarchy'
# Independently inspect original wire records and feed local bone bytes/vertices
# to whole extracted original pivot/base-update/deformation routines in memory.
meshes={}
boxes=[]
for kind,data in files[0]:
    if kind==0:
        nested=dict(children(data));h=nested[0x1f]
        assert len(h)==116
        version,attributes=struct.unpack_from('<II',h)
        name=f'{fixed(h[24:40])}.{fixed(h[8:24])}'
        nt,nv=struct.unpack_from('<II',h,40)
        assert len(nested[2])==len(nested[3])==nv*12 and len(nested[0x20])==nt*32
        mesh=next(m for m in report['files'][0]['document']['meshes'] if m['name']==name)
        assert (mesh['vertex_count'],mesh['triangle_count'],mesh['attributes'],mesh['version'])==(nv,nt,attributes,version)
        hashed=b''.join(nested[k] for k in [2,3,0x20,0xe] if k in nested)
        assert hashlib.sha256(hashed).hexdigest()==mesh['geometry_sha256']
        meshes[name]=(nested,nv,nt,attributes)
    elif kind==0x740:boxes.append(fixed(data[8:40]))
hlod=next(data for kind,data in files[0] if kind==0x700)
# Do not dict the subobjects: their chunk ID repeats and file order is significant.
array=[data for kind,data in children(hlod) if kind==0x702][report['lod_index']]
geometry=bytearray();actual=[];omitted=[]
for kind,data in children(array):
    if kind!=0x704:continue
    bone=struct.unpack_from('<I',data)[0];name=fixed(data[4:36])
    if name in boxes:omitted.append(name);continue
    nested,nv,nt,attributes=meshes[name]
    if attributes&0x1000:omitted.append(name);continue
    vertices=[]
    for i in range(nv):
        linked=struct.unpack_from('<H',nested[0xe],i*8)[0] if 0xe in nested else bone
        positions=struct.unpack_from('<3I',nested[2],i*12)
        normals=struct.unpack_from('<3I',nested[3],i*12)
        vertices.append([linked,*positions,*normals])
    posed=oracle(pivots,vertices)
    for v in posed['vertices']:geometry.extend(struct.pack('<6I',*v))
    for i in range(nt):geometry.extend(nested[0x20][i*32:i*32+12])
    actual.append({'name':name,'vertex_count':nv,'triangle_count':nt})
assert actual==report['meshes']
assert omitted==report['omitted_subobjects']
assert hashlib.sha256(geometry).hexdigest()==report['posed_geometry_sha256'], 'original posed geometry differs'
result={'evidence':'local installed W3D wire records and source-derived original static-pose routines; not stock executable or retail visual parity',
        'original_pose_matches':True,'model':report}
if args.viewer:
    viewed=json.loads(subprocess.check_output([str(ROOT/'target/release/rsage-viewer'),'--profile',args.profile,
        '--map',args.map,'--model',args.model,'--smoke-test'],cwd=ROOT,timeout=60))
    terrain=json.loads(subprocess.check_output([cli,'--json','assets','map','--profile',args.profile,args.map],cwd=ROOT,timeout=60))
    assert viewed['passed'] and viewed['rendered_frames']>=30
    assert viewed['model']==report and viewed['map']==terrain
    result['viewer']={k:viewed[k] for k in ['passed','rendered_frames','adapter']}
print(json.dumps(result,indent=2))
