#!/usr/bin/env python3
"""Independent installed raw-animation/pose agreement, CPU/headless only."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess
from headless import check_output
import sys

from workflow import ROOT, DEFAULT_MODEL
sys.path.insert(0,str(ROOT/'tools/reference'))
from animation import request

DEFAULT_CLIP='art/w3d/airngr_sta.w3d'


def children(data):
    p=0
    while p<len(data):
        kind,n=struct.unpack_from('<II',data,p);p+=8;n&=0x7fffffff
        yield kind,data[p:p+n];p+=n
    assert p==len(data)


def verify(profile, clip_path=DEFAULT_CLIP):
    cli=str(ROOT/'target/release/rsage')
    def read(path):return check_output([cli,'assets','read','--profile',str(profile),path],cwd=ROOT,timeout=60)
    def report(arguments):return json.loads(check_output([cli,'--json','assets',*arguments,'--profile',str(profile)],cwd=ROOT,timeout=60))
    model=report(['model',DEFAULT_MODEL]);files=[list(children(read(info['path']))) for info in model['files']]
    raw=read(clip_path);root=dict(children(raw));nested=list(children(root[0x200]));header=next(v for k,v in nested if k==0x201)
    version=struct.unpack_from('<I',header)[0];name=header[4:20].split(b'\0')[0].decode();tree_name=header[20:36].split(b'\0')[0].decode()
    count,fps=struct.unpack_from('<II',header,36)
    channels=[list(v) for k,v in nested if k==0x202]
    # All original integer frames plus fractional rounding/reset boundaries.
    frames=[*range(count),0.499999,0.5,0.500001,1.5,count/2-0.5,count-0.5,count]
    animation=report(['animation',clip_path,*[str(v) for f in frames for v in ('--frame',f)]])
    loaded=animation['animation'];clip=loaded['clip']
    assert (clip['version'],clip['name'],clip['hierarchy'],clip['frame_count'],clip['frame_rate'])==(version,tree_name+'.'+name,tree_name,count,fps)
    assert loaded['sha256']==hashlib.sha256(raw).hexdigest() and loaded['bytes']==len(raw)
    for raw_channel,metadata in zip(channels,clip['channels'],strict=True):
        first,last,n,kind,pivot,_=struct.unpack_from('<6H',bytes(raw_channel))
        assert (metadata['first'],metadata['last'],metadata['vector_len'],metadata['kind'],metadata['pivot'])==(first,last,n,kind,pivot)
        assert metadata['ignored_trailing_bytes']==len(raw_channel)-12-(last-first+1)*n*4
    pivots=next(dict(children(v))[0x102] for file in files for k,v in file if k==0x100)
    meshes={}
    for kind,value in files[0]:
        if kind==0:
            wire=dict(children(value));h=wire[0x1f]
            n=h[24:40].split(b'\0')[0].decode()+'.'+h[8:24].split(b'\0')[0].decode()
            meshes[n]=wire
    hlod=next(v for k,v in files[0] if k==0x700)
    lod=[v for k,v in children(hlod) if k==0x702][model['lod_index']]
    attachment={v[4:36].split(b'\0')[0].decode():struct.unpack_from('<I',v)[0] for k,v in children(lod) if k==0x704}
    vertices=[];sizes=[]
    for mesh in model['meshes']:
        wire=meshes[mesh['name']];sizes.append(mesh['vertex_count'])
        for i in range(mesh['vertex_count']):
            bone=struct.unpack_from('<H',wire[0xe],i*8)[0] if 0xe in wire else attachment[mesh['name']]
            vertices.append([bone,*struct.unpack_from('<3I',wire[2],i*12),*struct.unpack_from('<3I',wire[3],i*12)])
    cases=[{'pivots':list(pivots),'channels':channels,'vertices':vertices,'frame_count':count,
        'frame_bits':struct.unpack('<I',struct.pack('<f',f))[0],'delta_bits':0,'advance':False} for f in frames]
    oracle=ROOT/'target/reference/animation/oracle'
    assert oracle.exists(),'Run python3 tools/reference/animation.py --check first'
    expected=json.loads(check_output([str(oracle)],input=request(cases),text=True,timeout=60))
    for pose,value in zip(animation['poses'],expected,strict=True):
        assert pose['sampled_frame']==value['sampled_frame']
        assert pose['transforms_sha256']==hashlib.sha256(b''.join(struct.pack('<12I',*m) for m in value['transforms'])).hexdigest()
        geometry=bytearray();offset=0
        for mesh,n in zip(model['meshes'],sizes,strict=True):
            for vertex in value['vertices'][offset:offset+n]:geometry.extend(struct.pack('<6I',*vertex))
            wire=meshes[mesh['name']]
            for i in range(mesh['triangle_count']):geometry.extend(wire[0x20][i*32:i*32+12])
            offset+=n
        assert pose['geometry_sha256']==hashlib.sha256(geometry).hexdigest(),f'original animated pose differs at {pose["requested_frame"]}'
        positions=[struct.unpack('<3f',struct.pack('<3I',*v[:3])) for v in value['vertices']]
        assert pose['bounds_min']==[min(v[i] for v in positions) for i in range(3)] or all(abs(a-b)<1e-5 for a,b in zip(pose['bounds_min'],[min(v[i] for v in positions) for i in range(3)]))
        assert all(abs(a-b)<1e-5 for a,b in zip(pose['bounds_max'],[max(v[i] for v in positions) for i in range(3)]))
    return {'evidence':'source-derived original raw channel/HTree/deformation agreement for installed clip; no GPU/stock executable',
        'sample_count':len(frames),'all_integer_frames_match':True,'animation':loaded,'poses':animation['poses']}


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--profile',required=True);args=parser.parse_args()
    print(json.dumps({'clips':[verify(args.profile),verify(args.profile,'art/w3d/airngr_ata.w3d')]},indent=2))
