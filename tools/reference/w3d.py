#!/usr/bin/env python3
"""Extract original hierarchy/base-pose and matrix routines; synthetic vectors only."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess

ROOT=Path(__file__).resolve().parents[2]
BASE=ROOT/'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code/Libraries/Source/WWVegas'
SOURCES={k:BASE/p for k,p in {
    'format':'WW3D2/w3d_file.h','io':'WWLib/iostruct.h','tree':'WW3D2/htree.cpp',
    'geometry':'WW3D2/meshgeometry.cpp','quaternion':'WWMath/quat.h',
    'matrix':'WWMath/matrix3d.cpp','matrix_header':'WWMath/matrix3d.h'}.items()}
OUT=ROOT/'tools/reference/w3d_vectors.json'
def function(text,signature):
    start=text.index(signature)
    return text[start:text.index('\n}',start)+2]
def structure(text,name):
    start=text.index('struct '+name+'\n')
    return text[start:text.index('\n};',start)+3]
def bits(v):return struct.unpack('<I',struct.pack('<f',v))[0]
def request(cases):
    raw=[str(len(cases))]
    for c in cases:
        raw += [str(len(c['pivots'])//60), ' '.join(map(str,c['pivots'])),str(len(c['vertices']))]
        raw += [' '.join(map(str,v)) for v in c['vertices']]
    return '\n'.join(raw)+'\n'
def generate():
    texts={k:p.read_text() for k,p in SOURCES.items()}
    structs='\n'.join(structure(texts['format'],n) for n in ['W3dMeshHeader3Struct','W3dVertInfStruct','W3dHierarchyStruct','W3dPivotStruct','W3dHLodHeaderStruct','W3dHLodArrayHeaderStruct','W3dHLodSubObjectStruct','W3dTriStruct'])
    code=r'''
#include <cstdint>
#include <cstring>
#include <cassert>
#include <vector>
#include <iostream>
#define WWINLINE
#define ALLOW_TEMPORARIES
using uint32=uint32_t;using sint32=int32_t;using uint16=uint16_t;using uint8=uint8_t;using float32=float;
const int W3D_NAME_LEN=16;
struct W3dVectorStruct {float X,Y,Z;};struct W3dQuaternionStruct {float Q[4];};
'''+structs+r'''
struct Vector3 {float X=0,Y=0,Z=0;Vector3(){}Vector3(float x,float y,float z):X(x),Y(y),Z(z){}float operator[](int i)const{return i==0?X:i==1?Y:Z;}};
struct Matrix3D {
 float Row[3][4]{};float *operator[](int i){return Row[i];}const float *operator[](int i)const{return Row[i];}
 static void Multiply(const Matrix3D&,const Matrix3D&,Matrix3D*);
 static void Transform_Vector(const Matrix3D&,const Vector3&,Vector3*);
 void Make_Identity(){memset(Row,0,sizeof(Row));for(int i=0;i<3;i++)Row[i][i]=1;}
 void Translate(const Vector3 &);
};
struct Quaternion {float q[4];Quaternion(float x,float y,float z,float w):q{x,y,z,w}{}float operator[](int i)const{return q[i];}};
'''+function(texts['quaternion'],'WWINLINE Matrix3D &Build_Matrix3D(')+'\n'+function(texts['matrix'],'void Matrix3D::Multiply(')+'\n'+function(texts['matrix_header'],'WWINLINE void Matrix3D::Transform_Vector(')+'\n'+function(texts['matrix_header'],'WWINLINE void Matrix3D::Translate(const Vector3 &t)')+r'''
Matrix3D operator*(const Matrix3D&a,const Matrix3D&b){Matrix3D c;Matrix3D::Multiply(a,b,&c);return c;}
struct ChunkLoadClass {std::vector<uint8_t> bytes;size_t pos=0;size_t Read(void*out,size_t n){memcpy(out,bytes.data()+pos,n);pos+=n;return n;}};
struct PivotClass {
 int Index;char Name[16];PivotClass*Parent=nullptr;Matrix3D BaseTransform,Transform;bool IsVisible;
 bool Is_Captured(){return false;}void Capture_Update(){}
};
struct HTreeClass {
 std::vector<PivotClass> Pivot;int NumPivots;
 bool read_pivots(ChunkLoadClass&,bool);void Base_Update(const Matrix3D&);
 const Matrix3D&Get_Transform(int i)const{return Pivot[i].Transform;}
};
'''+function(texts['tree'],'bool HTreeClass::read_pivots(')+'\n'+function(texts['tree'],'void HTreeClass::Base_Update(')+r'''
template<typename T>struct Buffer {std::vector<T> data;T*Get_Array(){return data.data();}};
struct MeshGeometryClass {
 Buffer<Vector3>*Vertex;Buffer<uint16>*VertexBoneLink;
 int Get_Vertex_Count(){return Vertex->data.size();}
 void get_deformed_vertices(Vector3*,const HTreeClass*);
};
'''+function(texts['geometry'],'void MeshGeometryClass::get_deformed_vertices(Vector3 *dst_vert,const HTreeClass * htree)')+r'''
float number(uint32_t b){float f;memcpy(&f,&b,4);return f;}
uint32_t bits(float f){uint32_t b;memcpy(&b,&f,4);return b;}
int main(){
 static_assert(sizeof(W3dMeshHeader3Struct)==116 && sizeof(W3dPivotStruct)==60 && sizeof(W3dHLodSubObjectStruct)==36);
 static_assert(sizeof(W3dTriStruct)==32 && sizeof(W3dHierarchyStruct)==36 && sizeof(W3dVertInfStruct)==8);
 static_assert(sizeof(W3dHLodHeaderStruct)==40 && sizeof(W3dHLodArrayHeaderStruct)==8);
 int count;std::cin>>count;std::cout<<"[";
 for(int c=0;c<count;c++){
  int n;std::cin>>n;HTreeClass tree;tree.NumPivots=n;tree.Pivot.resize(n);
  ChunkLoadClass input;input.bytes.resize(n*60);for(auto&b:input.bytes){int v;std::cin>>v;b=v;}
  tree.read_pivots(input,false);Matrix3D root;root.Make_Identity();tree.Base_Update(root);
  int nv;std::cin>>nv;Buffer<Vector3> source,normals;Buffer<uint16> links;
  for(int i=0;i<nv;i++){uint16 bone;std::cin>>bone;links.data.push_back(bone);float f[6];for(auto &v:f){uint32 b;std::cin>>b;v=number(b);}source.data.emplace_back(f[0],f[1],f[2]);normals.data.emplace_back(f[3],f[4],f[5]);}
  std::vector<Vector3> dest(nv);MeshGeometryClass mesh{&source,&links};mesh.get_deformed_vertices(dest.data(),&tree);
  if(c)std::cout<<",";std::cout<<"{\"transforms\":[";
  for(int i=0;i<n;i++){if(i)std::cout<<",";std::cout<<"[";for(int j=0;j<12;j++){if(j)std::cout<<",";std::cout<<bits(tree.Pivot[i].Transform[j/4][j%4]);}std::cout<<"]";}
  std::cout<<"],\"vertices\":[";
  for(int i=0;i<nv;i++){if(i)std::cout<<",";auto tm=tree.Pivot[links.data[i]].Transform;tm[0][3]=tm[1][3]=tm[2][3]=0;Vector3 normal;Matrix3D::Transform_Vector(tm,normals.data[i],&normal);
   std::cout<<"[";float out[]={dest[i].X,dest[i].Y,dest[i].Z,normal.X,normal.Y,normal.Z};for(int j=0;j<6;j++){if(j)std::cout<<",";std::cout<<bits(out[j]);}std::cout<<"]";}
  std::cout<<"]}";
 }std::cout<<"]";
}
'''
    def pivot(name,parent,t,q):
        return list(struct.pack('<16sI10f',name.encode(),parent,*t,0,0,0,*q))
    cases=[]
    for name,q in [('identity',[0,0,0,1]),('quarter_turn',[0,0,0.70710677,0.70710677]),('mixed',[0.12,-0.31,0.25,0.88]),('signed_zero',[-0.0,0.0,-0.0,1.0])]:
        pivots=pivot('root',0xffffffff,[99,88,77],[1,0,0,0])+pivot('parent',0,[-0.0,0.0,-0.0] if name=='signed_zero' else [1,2,-3],q)+pivot('child',1,[-4,3,2],[0.3,0.2,0.1,0.92736185])
        vertices=[[bone,*map(bits,p),*map(bits,n)] for bone,p,n in [(0,[1,2,3],[0,0,1]),(1,[-4,2,1],[0,1,0]),(2,[2,-3,5],[1,0,0])]]
        cases.append({'name':name,'pivots':pivots,'vertices':vertices})
    build=ROOT/'target/reference/w3d';build.mkdir(parents=True,exist_ok=True)
    (build/'oracle.cpp').write_text(code)
    flags=['-std=c++20','-O0','-ffp-contract=off','-fno-strict-aliasing']
    subprocess.run(['c++',*flags,str(build/'oracle.cpp'),'-o',str(build/'oracle')],check=True)
    values=json.loads(subprocess.check_output([str(build/'oracle')],input=request(cases),text=True))
    for c,v in zip(cases,values):c['expected']=v
    return {'evidence':'source-derived whole original pivot reader, base update, quaternion/matrix and vertex deformation methods; synthetic streams; services stubbed; not stock executable',
            'source_sha256':{k:hashlib.sha256(p.read_bytes()).hexdigest() for k,p in SOURCES.items()},'flags':flags,'cases':cases}
if __name__=='__main__':
    p=argparse.ArgumentParser();p.add_argument('--check',action='store_true');args=p.parse_args();data=generate()
    if args.check:
        if data!=json.loads(OUT.read_text()):raise SystemExit('W3D vectors differ')
        print(f"W3D source vectors match ({len(data['cases'])} cases).")
    else:OUT.write_text(json.dumps(data,indent=2)+'\n');print(f'Wrote {OUT.relative_to(ROOT)}')
