#!/usr/bin/env python3
"""Local W3D format/static-pose comparison; headless only."""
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
assert actual==[{k:m[k] for k in ('name','vertex_count','triangle_count')} for m in report['meshes']]
assert omitted==report['omitted_subobjects']
assert hashlib.sha256(geometry).hexdigest()==report['posed_geometry_sha256'], 'original posed geometry differs'
# Material data is decoded independently from the wire, not copied from Rust.
material_oracle=ROOT/'target/reference/materials/oracle'
assert material_oracle.exists(), 'Run python3 tools/reference/materials.py --check first'
for posed in report['meshes']:
    nested,nv,nt,_=meshes[posed['name']]
    mat=posed['material']
    assert mat is not None
    assert struct.unpack('<4I',nested[0x28])==(1,1,1,len(mat['texture_names']))
    assert list(nested[0x29])==mat['shader']
    vertex_material=dict(children(next(data for kind,data in children(nested[0x2a]) if kind==0x2b)))
    assert fixed(vertex_material[0x2c])==mat['name']
    raw=vertex_material[0x2d]
    assert struct.unpack_from('<I',raw)[0]==0
    for key,offset in [('ambient',4),('diffuse',8),('specular',12),('emissive',16)]:
        assert list(raw[offset:offset+3])==mat[key]
    assert list(struct.unpack_from('<3f',raw,20))==[mat[k] for k in ('shininess','opacity','translucency')]
    names=[fixed(dict(children(data))[0x32]) for kind,data in children(nested[0x30]) if kind==0x31]
    assert names==mat['texture_names']
    passage=dict(children(nested[0x38]));stage=dict(children(passage[0x48]))
    ids=list(struct.unpack('<'+'I'*(len(stage[0x49])//4),stage[0x49]))
    if len(ids)==1:ids*=nt
    assert ids==mat['triangle_texture_ids']
    uvbits=struct.unpack('<'+'I'*(nv*2),stage[0x4a])
    original=json.loads(subprocess.check_output([str(material_oracle)],input='U '+str(nv)+' '+' '.join(map(str,uvbits)),text=True,timeout=60))
    assert hashlib.sha256(struct.pack('<'+'I'*len(original),*original)).hexdigest()==mat['uv_sha256']
    assert hashlib.sha256(b''.join(nested[k] for k in [0x28,0x29,0x2a,0x30,0x38])).hexdigest()==mat['wire_sha256']
    for name,index in zip(names,posed['texture_indices']):
        assert report['textures'][index]['requested_name'].lower()==name.lower()
for texture in report['textures']:
    data=subprocess.check_output([cli,'assets','read','--profile',args.profile,texture['path']],cwd=ROOT,timeout=60)
    assert len(data)==texture['bytes'] and hashlib.sha256(data).hexdigest()==texture['sha256']
    image=texture['image'];w=image['width'];h=image['height']
    if texture['path'].endswith('.dds'):
        assert data[:4]==b'DDS ' and data[84:88]==b'DXT1'
        assert struct.unpack_from('<II',data,12)==(h,w)
        assert struct.unpack_from('<I',data,28)[0]==image['stored_mip_count']
        pixels=json.loads(subprocess.check_output([str(material_oracle)],input=f'D {w} {h} '+' '.join(map(str,data[128:128+w*h//2])),text=True,timeout=60))
        rgba=bytes(v for pixel in pixels for v in [(pixel>>16)&255,(pixel>>8)&255,pixel&255,pixel>>24])
    else:
        assert data[1:3]==bytes([0,2]) and data[16]==32
        assert struct.unpack_from('<HH',data,12)==(w,h)
        # Independent TGA row/column traversal with loader's XOR then Load_Image
        # origin normalization. No stock pixel bytes are persisted.
        rows=[data[18+data[0]+y*w*4:18+data[0]+(y+1)*w*4] for y in range(h)]
        if (data[17]^0x20)&0x20:rows.reverse()
        rgba=bytearray()
        for row in rows:
            pixels=list(struct.iter_unpack('<4B',row))
            if data[17]&0x10:pixels.reverse()
            for b,g,r,a in pixels:rgba.extend([r,g,b,a])
    assert image['decoded_mip_count']==1
    assert hashlib.sha256(rgba).hexdigest()==image['rgba_sha256'], 'decoded original texture differs'
result={'evidence':'local installed W3D/material/TGA wire records and source-derived original static-pose/UV/DXT1 CPU routines; not stock executable or retail visual parity',
        'original_pose_matches':True,'original_uv_and_texture_cpu_matches':True,'model':report}
print(json.dumps(result,indent=2))
