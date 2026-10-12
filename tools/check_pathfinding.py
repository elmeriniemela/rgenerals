#!/usr/bin/env python3
"""Headless original static-grid/water comparison on installed maps, kept in memory."""
import argparse
import hashlib
import json
import struct
import sys

from headless import check_output
from workflow import ROOT, DEFAULT_MAP

# Reference scripts also run standalone; bind their sibling terrain helper here.
sys.path.insert(0, str(ROOT/'tools/reference'))
from reference.pathfinding import request


def main():
    parser=argparse.ArgumentParser();parser.add_argument('--profile',required=True)
    parser.add_argument('--map',action='append');args=parser.parse_args()
    cli=str(ROOT/'target/release/rsage')
    def run(command,**kw):
        return json.loads(check_output(command,cwd=ROOT,timeout=60,**kw))
    def original(kind,data,version):
        return run([str(ROOT/'target/reference/terrain/oracle')],input=f'1\n{kind} {len(data)} {version}\n'+' '.join(map(str,data))+'\n',text=True)[0]
    results=[]
    for path in args.map or [DEFAULT_MAP,'maps/tournament island/tournament island.map']:
        stored=check_output([cli,'assets','read','--profile',args.profile,path],cwd=ROOT,timeout=60)
        assert stored[:4]==b'EAR\0'
        size=struct.unpack_from('<I',stored,4)[0]
        decoded=original(0,stored[8:],size)
        assert decoded['length']==size and decoded['consumed']==len(stored)-8
        data=bytes(decoded['bytes']);assert data[:4]==b'CkMp'
        count=struct.unpack_from('<i',data,4)[0];pos=8;symbols={}
        for _ in range(count):
            n=data[pos];pos+=1;name=data[pos:pos+n].decode('latin1');pos+=n
            symbol=struct.unpack_from('<I',data,pos)[0];pos+=4;symbols[symbol]=name
        chunks={}
        while pos<len(data):
            symbol,version,n=struct.unpack_from('<IHi',data,pos);pos+=10
            chunks[symbols[symbol]]=(version,data[pos:pos+n]);pos+=n
        assert pos==len(data)
        version,payload=chunks['HeightMapData'];height=original(1,payload,version)
        version,payload=chunks['BlendTileData']
        prefix=f"0 {height['width']} {height['height']} {version}\n{len(payload)}\n"+' '.join(map(str,payload))+'\n'
        tiles=run([str(ROOT/'target/reference/terrain_tiles/oracle')],input=prefix,text=True)
        polygons=[]
        if 'PolygonTriggers' in chunks:
            version,payload=chunks['PolygonTriggers'];assert 2<=version<=4
            p=0
            def integer():
                nonlocal p
                v=struct.unpack_from('<i',payload,p)[0];p+=4;return v
            def string():
                nonlocal p
                n=struct.unpack_from('<H',payload,p)[0];p+=2+n
            for _ in range(integer()):
                string()
                if version>=4:string()
                ident=integer();water=payload[p]!=0;p+=1
                if version>=3:p+=1;integer()
                points=[[integer(),integer(),integer()] for _ in range(integer())]
                if water and len(points)>=2:polygons.append(dict(id=ident,points=points))
            assert p==len(payload)
        points=[[0,0],[-.5,-.5],[950,1350],[1061.5,1350]]
        points += [[x-.5,y+.5] for polygon in polygons for x,y,_ in polygon['points']]
        points += [[x*10+2.5,y*10+7.5] for y in range(0,height['height'],max(1,height['height']//12))
                   for x in range(0,height['width'],max(1,height['width']//12))]
        case=dict(width=height['width'],height=height['height'],border=height['border'],
            boundaries=height['boundaries'],active_boundary=0,heights=height['bytes'],
            cliff=tiles['cliff_state'],polygons=polygons,points=points)
        expected=run([str(ROOT/'target/reference/pathfinding/oracle')],input=request([case]),text=True)[0]
        command=[cli,'--json','assets','pathfinding','--profile',args.profile,path,'--cells']
        for point in points:command+=['--point',*map(str,point)]
        actual=run(command)
        assert actual['cells_x_major']==expected['cells'],path
        def bits(x):return struct.unpack('<I',struct.pack('<f',x))[0]
        for a,e in zip(actual['points'],expected['points'],strict=True):
            w=a['water'];value=[w['polygon'] if w['polygon'] is not None else -2147483647,
                bits(w['water_height'] if w['water_height'] is not None else -1234),bits(w['terrain_height']),int(w['underwater'])]
            assert value==e,(path,a['position'],value,e)
        results.append(dict(map=path,grid=actual['grid'],water_queries=len(points)))
        if path!=DEFAULT_MAP:continue
        # Compare the viewer's prepared vertex classifications, including border/outside
        # cells, on a scenario of this map without structures (one map suffices: same code).
        viewer=run([str(ROOT/'target/release/rsage-viewer'),'--profile',args.profile,
            'scenarios/ranger-locomotor-goals.json','--headless-run'])
        assert viewer['passed'] and viewer['rendered_frames']==0 and viewer['adapter'] is None
        plan=viewer['terrain_draw_plan'];grid=actual['grid'];assert plan['pathfind_grid']==grid
        vertex_codes=bytearray();border=height['border']
        for y in range(height['height']-1):
            for x in range(height['width']-1):
                gx,gy=x-border,y-border
                code=expected['cells'][gx*grid['height']+gy] if 0<=gx<grid['width'] and 0<=gy<grid['height'] else -1
                vertex_codes.extend(struct.pack('<f',code)*4)
        assert hashlib.sha256(vertex_codes).hexdigest()==plan['classification_sha256'],path
        results[-1]['vertex_classification_match']=True
    print(json.dumps(dict(evidence='source-derived original routines on installed data; polygon water/grid disabled; no stock executable',maps=results),indent=2))


if __name__=='__main__':main()
