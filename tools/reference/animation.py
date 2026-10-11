#!/usr/bin/env python3
"""Original raw channel reader/sampling/HTree/deformation oracle; synthetic cases."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import w3d

ROOT=w3d.ROOT
BASE=w3d.BASE
SOURCES={**w3d.SOURCES,'channels':BASE/'WW3D2/motchan.cpp','channel_header':BASE/'WW3D2/motchan.h',
         'animation_tree':BASE/'WW3D2/htree.cpp','playback':BASE/'WW3D2/animobj.cpp',
         'dispatch':BASE/'WW3D2/animobj.h','raw':BASE/'WW3D2/hrawanim.cpp'}
OUT=ROOT/'tools/reference/animation_vectors.json'


def request(cases):
    raw=[str(len(cases))]
    for c in cases:
        raw += [str(len(c['pivots'])//60),' '.join(map(str,c['pivots'])),str(c['frame_count']),str(len(c['channels']))]
        for channel in c['channels']:raw += [str(len(channel)),' '.join(map(str,channel))]
        raw += [str(c['frame_bits']),str(c['delta_bits']),str(int(c['advance'])),str(len(c['vertices']))]
        raw += [' '.join(map(str,v)) for v in c['vertices']]
    return '\n'.join(raw)+'\n'


def generate():
    # Reuse the existing extracted pivot/matrix/deformation harness, not a second
    # implementation. Its ordinary base-pose suite remains independently checked.
    w3d.generate()
    code=(ROOT/'target/reference/w3d/oracle.cpp').read_text().split('int main(){')[0]
    texts={k:p.read_text() for k,p in SOURCES.items()}
    code='#include <cmath>\n#include <memory>\n#define MSGW3DNEWARRAY(label) new\n'+code
    code=code.replace('float operator[](int i)const{return i==0?X:i==1?Y:Z;}',
        'float& operator[](int i){return i==0?X:i==1?Y:Z;}float operator[](int i)const{return i==0?X:i==1?Y:Z;}void Set(float x,float y,float z){X=x;Y=y;Z=z;}')
    code=code.replace('struct Quaternion {float q[4];', 'struct Quaternion {float q[4];Quaternion(){}void Set(float x,float y,float z,float w){q[0]=x;q[1]=y;q[2]=z;q[3]=w;}')
    code=code.replace('size_t Read(void*out,size_t n){', 'unsigned Cur_Chunk_Length(){return bytes.size();}void Seek(unsigned n){pos+=n;}size_t Read(void*out,size_t n){')
    channel=w3d.structure(texts['format'],'W3dAnimChannelStruct')
    extra=channel+r'''
const int ANIM_CHANNEL_Q=6;
struct MotionChannelClass {
 int FirstFrame,LastFrame,VectorLen,Type,PivotIdx;float32*Data=nullptr;
 ~MotionChannelClass(){delete[] Data;}void Free(){}void Do_Data_Compression(int){} // original body returns immediately
 bool Load_W3D(ChunkLoadClass&);
 void set_identity(float*)const;void Get_Vector(int,float*)const;void Get_Vector_As_Quat(int,Quaternion&)const;
};
struct BitChannelClass {int Get_Bit(int)const{return 1;}}; // absent in the supported stream
struct NodeMotionStruct {MotionChannelClass *X=nullptr,*Y=nullptr,*Z=nullptr,*Q=nullptr;BitChannelClass*Vis=nullptr;};
struct HRawAnimClass {std::vector<NodeMotionStruct> nodes;int frames;int Get_Num_Pivots(){return nodes.size();}int Get_Num_Frames(){return frames;}NodeMotionStruct*Get_Node_Motion_Array(){return nodes.data();}};
namespace WWMath {int Float_To_Long(float f){return static_cast<int>(std::nearbyint(f));}} // nearest-even service; foundation vectors cover original x87
Vector3 operator*(Vector3 v,float s){return Vector3(v.X*s,v.Y*s,v.Z*s);}
'''
    code=code.replace('struct HTreeClass {',extra+'\nstruct HTreeClass {')
    code=code.replace('std::vector<PivotClass> Pivot;', 'PivotClass* Pivot=nullptr;~HTreeClass(){delete[] Pivot;}')
    code=code.replace('int NumPivots;', 'int NumPivots;float ScaleFactor=1.0f;void Anim_Update(const Matrix3D&,HRawAnimClass*,float);')
    for key,signature in [('channels','bool MotionChannelClass::Load_W3D('),
                          ('channel_header','WWINLINE void MotionChannelClass::set_identity('),
                          ('channel_header','WWINLINE void\tMotionChannelClass::Get_Vector('),
                          ('channel_header','WWINLINE void MotionChannelClass::Get_Vector_As_Quat('),
                          ('animation_tree','void HTreeClass::Anim_Update(const Matrix3D & root,HRawAnimClass * motion,float frame)')]:
        code+='\n'+w3d.function(texts[key],signature)
    progress=texts['playback'];a=progress.index('case ANIM_MODE_LOOP:');b=progress.index('case ANIM_MODE_ONCE_BACKWARDS:',a)
    branch=progress[a:b].replace('case ANIM_MODE_LOOP:','case 0:').replace('ModeAnim.Motion->Get_Num_Frames()','frames')
    code+='\nfloat advance_loop(float frame,float delta,int frames){frame+=delta;switch(0){'+branch+'}return frame;}\n'
    code+=r'''
int main(){int count;std::cin>>count;std::cout<<"[";
 for(int c=0;c<count;c++){
  int np;std::cin>>np;HTreeClass tree;tree.NumPivots=np;tree.Pivot=new PivotClass[np];
  ChunkLoadClass pivots;pivots.bytes.resize(np*60);for(auto&b:pivots.bytes){unsigned v;std::cin>>v;b=v;}
  tree.read_pivots(pivots,false);HRawAnimClass motion;motion.nodes.resize(np);
  int nch;std::cin>>motion.frames>>nch;std::vector<std::unique_ptr<MotionChannelClass>> channels;
  for(int i=0;i<nch;i++){
   int n;std::cin>>n;ChunkLoadClass data;data.bytes.resize(n);for(auto&b:data.bytes){unsigned v;std::cin>>v;b=v;}
   auto chan=std::make_unique<MotionChannelClass>();assert(chan->Load_W3D(data));
   assert(chan->PivotIdx<np);auto&node=motion.nodes[chan->PivotIdx];
   switch(chan->Type){case 0:node.X=chan.get();break;case 1:node.Y=chan.get();break;case 2:node.Z=chan.get();break;case 6:node.Q=chan.get();break;default:assert(false);}
   channels.push_back(std::move(chan));
  }
  uint32_t fb,db;bool advance;std::cin>>fb>>db>>advance;float frame=number(fb);
  if(advance)frame=advance_loop(frame,number(db),motion.frames);
  Matrix3D root;root.Make_Identity();tree.Anim_Update(root,&motion,frame);
  int nv;std::cin>>nv;Buffer<Vector3> source,normals;Buffer<uint16> links;
  for(int i=0;i<nv;i++){uint16 bone;std::cin>>bone;links.data.push_back(bone);float f[6];for(auto&v:f){uint32 b;std::cin>>b;v=number(b);}source.data.emplace_back(f[0],f[1],f[2]);normals.data.emplace_back(f[3],f[4],f[5]);}
  std::vector<Vector3> dest(nv);MeshGeometryClass mesh{&source,&links};mesh.get_deformed_vertices(dest.data(),&tree);
  if(c)std::cout<<",";int sample=WWMath::Float_To_Long(frame);if(sample>=motion.frames)sample=0;
  std::cout<<"{\"frame_bits\":"<<bits(frame)<<",\"sampled_frame\":"<<sample<<",\"transforms\":[";
  for(int i=0;i<np;i++){if(i)std::cout<<",";std::cout<<"[";for(int j=0;j<12;j++){if(j)std::cout<<",";std::cout<<bits(tree.Pivot[i].Transform[j/4][j%4]);}std::cout<<"]";}
  std::cout<<"],\"vertices\":[";
  for(int i=0;i<nv;i++){if(i)std::cout<<",";auto tm=tree.Pivot[links.data[i]].Transform;tm[0][3]=tm[1][3]=tm[2][3]=0;Vector3 n;Matrix3D::Transform_Vector(tm,normals.data[i],&n);float v[]={dest[i].X,dest[i].Y,dest[i].Z,n.X,n.Y,n.Z};std::cout<<"[";for(int j=0;j<6;j++){if(j)std::cout<<",";std::cout<<bits(v[j]);}std::cout<<"]";}
  std::cout<<"]}";
 }std::cout<<"]";
}
'''
    build=ROOT/'target/reference/animation';build.mkdir(parents=True,exist_ok=True)
    (build/'oracle.cpp').write_text(code)
    flags=['-std=c++20','-O0','-ffp-contract=off','-fno-strict-aliasing']
    subprocess.run(['c++',*flags,str(build/'oracle.cpp'),'-o',str(build/'oracle')],check=True)
    def pivot(name,parent,t,q):return list(struct.pack('<16sI10f',name.encode(),parent,*t,0,0,0,*q))
    def channel(first,last,kind,pivot,values,extra=b''):
        return list(struct.pack('<6H',first,last,4 if kind==6 else 1,kind,pivot,0x4e41)+struct.pack('<'+'f'*len(values),*values)+extra)
    pivots=pivot('root',0xffffffff,[99,88,77],[1,0,0,0])+pivot('parent',0,[1,2,-3],[0.12,-0.31,0.25,0.88])+pivot('child',1,[-4,3,2],[0.3,0.2,0.1,0.92736185])
    channels=[channel(0,3,0,0,[99]*4), # root ignored
              channel(1,2,0,1,[4,-2],b'exporter excess'),channel(0,3,1,1,[-0.0,1,2,3]),
              channel(0,3,6,1,[0,0,0,1,0.1,-0.2,0.3,0.9,0,0,0.70710677,0.70710677,0.2,0.3,0.4,0.5]),
              channel(0,3,2,2,[0,-1,-2,-3])]
    vertices=[[bone,*map(w3d.bits,p),*map(w3d.bits,n)] for bone,p,n in [(0,[1,2,3],[0,0,1]),(1,[-4,2,1],[0,1,0]),(2,[2,-3,5],[1,0,0])]]
    cases=[]
    for frame in [-1.0,-0.5,0,0.499999,0.5,0.500001,1,1.5,2.5,3,3.5,4,100]:
        cases.append({'name':f'sample_{frame}','pivots':pivots,'channels':channels,'vertices':vertices,'frame_count':4,'frame_bits':w3d.bits(frame),'delta_bits':0,'advance':False})
    for frame,delta in [(0,1),(2,1),(2.5,0.5),(0,100),(0,3),(0,6)]:
        cases.append({'name':f'loop_{frame}_{delta}','pivots':pivots,'channels':channels,'vertices':vertices,'frame_count':4,'frame_bits':w3d.bits(frame),'delta_bits':w3d.bits(delta),'advance':True})
    duplicate=channels+[channel(0,3,0,1,[7]*4)]
    cases.append({**cases[6],'name':'duplicate_last_wins','channels':duplicate})
    expected=json.loads(subprocess.check_output([str(build/'oracle')],input=request(cases),text=True))
    for case,value in zip(cases,expected):case['expected']=value
    common={'pivots':pivots,'channels':channels,'vertices':vertices,'frame_count':4}
    for case in cases:
        for key in common:
            if case[key]==common[key]:del case[key]
    return {'evidence':'source-derived whole original MotionChannel Load_W3D/Get_Vector/Get_Vector_As_Quat, raw HTree Anim_Update, pivot/matrix/deformation and LOOP branch; nearest-even service and absent visibility/capture stubs; synthetic streams; not stock executable',
            'source_sha256':{k:hashlib.sha256(p.read_bytes()).hexdigest() for k,p in SOURCES.items()},'flags':flags,'inputs':common,'cases':cases}


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--check',action='store_true');args=parser.parse_args()
    data=generate()
    if args.check:
        if not OUT.exists() or data!=json.loads(OUT.read_text()):raise SystemExit('animation vectors differ')
        print(f"Original raw animation vectors match ({len(data['cases'])} cases)")
    else:OUT.write_text(json.dumps(data,indent=2)+'\n');print(f'Wrote {OUT.relative_to(ROOT)}')
