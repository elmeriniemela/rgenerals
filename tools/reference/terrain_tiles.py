#!/usr/bin/env python3
"""Original BlendTileData, atlas packing, UVs and terrain TGA routines; no GPU."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess

ROOT=Path(__file__).resolve().parents[2]
BASE=ROOT/'assets/CnC_Generals_Zero_Hour/GeneralsMD/Code'
SOURCE=BASE/'GameEngineDevice/Source/W3DDevice/GameClient/WorldHeightMap.cpp'
ATLAS=BASE/'GameEngineDevice/Source/W3DDevice/GameClient/TerrainTex.cpp'
OUT=ROOT/'tools/reference/terrain_tiles_vectors.json'
def function(text,signature):
    start=text.index(signature)
    return text[start:text.index('\n}',start)+2]
def build():
    source=SOURCE.read_text();atlas=ATLAS.read_text()
    methods=[function(source,s) for s in ('Bool WorldHeightMap::ParseBlendTileData(', 'Int WorldHeightMap::updateTileTexturePositions(', 'void WorldHeightMap::getUVForNdx(', 'Int WorldHeightMap::countTiles(', 'Bool WorldHeightMap::readTiles(', 'void WorldHeightMap::getAlphaUVData(')]
    update=function(atlas,'int TerrainTextureClass::update(')
    code=r'''
#include <cstdint>
#include <cstring>
#include <vector>
#include <string>
#include <iostream>
#include <bit>
#include <algorithm>
#include <stdexcept>
#define MSGNEW(x) new
#define DEBUG_ASSERTCRASH(x,y) ((void)0)
#define TILE_PIXEL_EXTENT 64
#define TILE_BYTES_PER_PIXEL 4
#define TILE_OFFSET 8
#define TEXTURE_WIDTH 2048
#define FLAG_VAL 0x7ADA0000
#define FLIPPED_MASK 0x2
#define INVERTED_MASK 0x1
#define FLIP_TRIANGLES 1
#define D3DFMT_A1R5G5B5 1
#define DX8_ErrorCode(x) x
#define D3DX_FILTER_BOX 0
using Int=int32_t;using Short=int16_t;using UnsignedByte=uint8_t;using UnsignedInt=uint32_t;using Bool=bool;using Real=float;
const int ERROR_CORRUPT_FILE_FORMAT=1,K_BLEND_TILE_VERSION_1=1,K_BLEND_TILE_VERSION_3=3,K_BLEND_TILE_VERSION_4=4,K_BLEND_TILE_VERSION_5=5,K_BLEND_TILE_VERSION_6=6,K_BLEND_TILE_VERSION_7=7;
struct Global {bool m_use3WayTerrainBlends=true;int m_textureReductionFactor=0;} global;
Global *TheGlobalData=&global,*TheWritableGlobalData=&global;
struct ICoord2D{int x=0,y=0;};
struct TXTextureClass{int globalTextureClass=0,firstTile=0,numTiles=0,width=0;std::string name;ICoord2D positionInTexture;};
struct TBlend{int blendNdx=0;uint8_t horiz=0,vert=0,rightDiagonal=0,leftDiagonal=0,inverted=0,longDiagonal=0;int customBlendEdgeClass=0;};
struct TCliffInfo{int tileIndex=0;float u0,v0,u1,v1,u2,v2,u3,v3;uint8_t flip=0,mutant=0;};
struct TileData{ICoord2D m_tileLocationInTexture;std::vector<uint8_t> data=std::vector<uint8_t>(64*64*4);uint8_t *getDataPtr(){return data.data();}uint8_t *getRGBDataForWidth(int){return data.data();}void updateMips(){}};
struct DataChunkInfo{int version;};
struct DataChunkInput{std::vector<uint8_t> bytes;size_t pos=0;
 int32_t readInt(){int32_t n;memcpy(&n,bytes.data()+pos,4);pos+=4;return n;}
 uint8_t readByte(){return bytes.at(pos++);}
 float readReal(){return std::bit_cast<float>(readInt());}
 void readArrayOfBytes(char *p,int n){if(pos+n>bytes.size())throw std::runtime_error("short");memcpy(p,bytes.data()+pos,n);pos+=n;}
 std::string readAsciiString(){uint16_t n;memcpy(&n,bytes.data()+pos,2);pos+=2;std::string s((char*)bytes.data()+pos,n);pos+=n;return s;}
 bool atEndOfChunk(){return pos==bytes.size();}};
struct InputStream{std::vector<uint8_t> bytes;size_t pos=0;int read(void *p,int n){if(pos+n>bytes.size())throw std::runtime_error("short TGA");memcpy(p,bytes.data()+pos,n);pos+=n;return n;}};
#pragma pack(push,1)
struct TTargaHeader{uint8_t id,colorMapType,imageType;uint16_t cmStart,cmLen;uint8_t cmBits;uint16_t x,y,imageWidth,imageHeight;uint8_t pixelDepth,desc;};
#pragma pack(pop)
struct WorldHeightMap{
 int m_width,m_height,m_dataSize,m_flipStateWidth=0,m_drawOriginX=0,m_drawOriginY=0,m_numBitmapTiles=0,m_numBlendedTiles=0,m_numCliffInfo=0,m_numTextureClasses=0,m_numEdgeTextureClasses=0,m_numEdgeTiles=0,m_terrainTexHeight=1;
 Short *m_tileNdxes=nullptr,*m_cliffInfoNdxes=nullptr,*m_blendTileNdxes=nullptr,*m_extraBlendTileNdxes=nullptr;
 uint8_t *m_cellFlipState=nullptr,*m_cellCliffState=nullptr;
 std::vector<TXTextureClass> m_textureClasses=std::vector<TXTextureClass>(200),m_edgeTextureClasses=std::vector<TXTextureClass>(200);
 std::vector<TBlend> m_blendedTiles=std::vector<TBlend>(65536);
 std::vector<TCliffInfo> m_cliffInfo=std::vector<TCliffInfo>(65536);
 TileData *m_sourceTiles[2048]={},*m_edgeTiles[2048]={};
 WorldHeightMap(int w,int h):m_width(w),m_height(h),m_dataSize(w*h){}
 ~WorldHeightMap(){delete[] m_tileNdxes;delete[] m_cliffInfoNdxes;delete[] m_blendTileNdxes;delete[] m_extraBlendTileNdxes;delete[] m_cellFlipState;delete[] m_cellCliffState;for(auto p:m_sourceTiles)delete p;for(auto p:m_edgeTiles)delete p;}
 void initCliffFlagsFromHeights(){}
 void readTexClass(TXTextureClass *c,TileData **tiles){for(int i=0;i<c->numTiles;i++)tiles[c->firstTile+i]=new TileData;}
 TileData *getSourceTile(int i){return m_sourceTiles[i];}
 Bool ParseBlendTileData(DataChunkInput&,DataChunkInfo*,void*);
 Int updateTileTexturePositions(Int*);
 void getUVForNdx(Int,float*,float*,float*,float*,Bool);
 // Stock AdjustCliffTextures is false, so this stops after the base corner write.
 Bool getUVForTileIndex(Int ndx,Short tileNdx,float U[4],float V[4],Bool fullTile){float nU=0,nV=0,xU=0,xV=0;if((ndx<m_dataSize)&&m_tileNdxes){getUVForNdx(tileNdx,&nU,&nV,&xU,&xV,fullTile);U[0]=nU;U[1]=xU;U[2]=xU;U[3]=nU;V[0]=xV;V[1]=xV;V[2]=nV;V[3]=nV;}return false;}
 Int getHeight(Int,Int){throw std::runtime_error("cliff height stretch excluded");}
 void getAlphaUVData(Int,Int,float[4],float[4],UnsignedByte[4],Bool*,Bool);
 static Int countTiles(InputStream*,Bool *halfTile=nullptr);
 static Bool readTiles(InputStream*,TileData**,Int);
};
struct D3DSURFACE_DESC{int Width,Height,Format=1;};
struct D3DLOCKED_RECT{void *pBits;};
struct FakeSurface{int height;std::vector<uint16_t> pixels;FakeSurface(int h):height(h),pixels(2048*h){}
 int GetDesc(D3DSURFACE_DESC *d){*d={2048,height,1};return 0;}
 int LockRect(D3DLOCKED_RECT *r,void*,int){r->pBits=pixels.data();return 0;}
 int UnlockRect(){return 0;}void Release(){}};
using IDirect3DSurface8=FakeSurface;
struct FakeTexture{FakeSurface surface;FakeTexture(int h):surface(h){}int GetSurfaceLevel(int,FakeSurface **p){*p=&surface;return 0;}void SetLOD(int){}};
int D3DXFilterTexture(FakeTexture*,void*,int,int){return 0;}
struct TerrainTextureClass{FakeTexture texture;TerrainTextureClass(int h):texture(h){}FakeTexture *Peek_D3D_Texture(){return &texture;}int update(WorldHeightMap*);};
'''+ '\n'.join(methods)+'\n'+update+r'''
std::vector<uint8_t> bytes(){int n;std::cin>>n;std::vector<uint8_t> out(n);for(auto &b:out){int v;std::cin>>v;b=v;}return out;}
int main(){int kind;std::cin>>kind;
 if(kind==1){int width;std::cin>>width;InputStream input{bytes()};std::vector<TileData*> tiles(width*width);WorldHeightMap::readTiles(&input,tiles.data(),width);
 for(auto p:tiles){std::cout.write((char*)p->data.data(),p->data.size());delete p;}return 0;}
 int w,h,version;std::cin>>w>>h>>version;DataChunkInput input{bytes()};WorldHeightMap m(w,h);DataChunkInfo info{version};m.ParseBlendTileData(input,&info,nullptr);
 int edge;int height=m.updateTileTexturePositions(&edge);m.m_terrainTexHeight=1;while(m.m_terrainTexHeight<height)m.m_terrainTexHeight*=2;
 if(kind==2){for(int i=0;i<m.m_numTextureClasses;i++){InputStream tga{bytes()};auto &c=m.m_textureClasses[i];WorldHeightMap::readTiles(&tga,m.m_sourceTiles+c.firstTile,c.width);}
 TerrainTextureClass atlas(m.m_terrainTexHeight);atlas.update(&m);auto &p=atlas.texture.surface.pixels;std::cout.write((char*)p.data(),p.size()*2);return 0;}
 std::cout<<"{\"height\":"<<m.m_terrainTexHeight<<",\"classes\":[";
 for(int i=0;i<m.m_numTextureClasses;i++){if(i)std::cout<<",";auto &c=m.m_textureClasses[i];std::cout<<"["<<c.firstTile<<","<<c.numTiles<<","<<c.width<<",\""<<c.name<<"\","<<c.positionInTexture.x<<","<<c.positionInTexture.y<<"]";}
 std::cout<<"],\"indices\":[";for(int i=0;i<m.m_dataSize;i++){if(i)std::cout<<",";std::cout<<m.m_tileNdxes[i];}
 std::cout<<"],\"cliff_state\":[";for(int i=0;i<m.m_flipStateWidth*m.m_height;i++){if(i)std::cout<<",";std::cout<<(int)m.m_cellCliffState[i];}
 std::cout<<"],\"uv_bits\":[";
 for(int i=0;i<m.m_dataSize;i++){if(i)std::cout<<",";float a,b,c,d;m.getUVForNdx(m.m_tileNdxes[i],&a,&b,&c,&d,false);std::cout<<"["<<std::bit_cast<uint32_t>(a)<<","<<std::bit_cast<uint32_t>(d)<<","<<std::bit_cast<uint32_t>(c)<<","<<std::bit_cast<uint32_t>(d)<<","<<std::bit_cast<uint32_t>(c)<<","<<std::bit_cast<uint32_t>(b)<<","<<std::bit_cast<uint32_t>(a)<<","<<std::bit_cast<uint32_t>(b)<<"]";}
 std::cout<<"],\"blend_indices\":[";for(int i=0;i<m.m_dataSize;i++){if(i)std::cout<<",";std::cout<<m.m_blendTileNdxes[i];}
 std::vector<uint32_t> bits;std::vector<int> alpha,flip,custom;
 for(int i=0;i<m.m_dataSize;i++){float U[4],V[4];UnsignedByte a[4]{};Bool need=false;m.getAlphaUVData(i%m.m_width,i/m.m_width,U,V,a,&need,false);
  for(int k=0;k<4;k++){bits.push_back(std::bit_cast<uint32_t>(U[k]));bits.push_back(std::bit_cast<uint32_t>(V[k]));alpha.push_back(a[k]);}
  flip.push_back(need?1:0);int blend=m.m_blendTileNdxes[i];custom.push_back(blend&&m.m_blendedTiles[blend].customBlendEdgeClass>=0?1:0);}
 auto list=[&](auto &v,bool last){std::cout<<"[";for(size_t i=0;i<v.size();i++){if(i)std::cout<<",";std::cout<<v[i];}std::cout<<(last?"]":"],");};
 std::cout<<"],\"blend_uv_bits\":[";
 for(int i=0;i<m.m_dataSize;i++){if(i)std::cout<<",";std::cout<<"[";for(int k=0;k<8;k++){if(k)std::cout<<",";std::cout<<bits[i*8+k];}std::cout<<"]";}
 std::cout<<"],\"blend_alpha\":[";for(int i=0;i<m.m_dataSize;i++){if(i)std::cout<<",";std::cout<<"[";for(int k=0;k<4;k++){if(k)std::cout<<",";std::cout<<alpha[i*4+k];}std::cout<<"]";}
 std::cout<<"],\"blend_flip\":";list(flip,false);std::cout<<"\"blend_custom\":";list(custom,true);std::cout<<"}";
}
'''
    directory=ROOT/'target/reference/terrain_tiles';directory.mkdir(parents=True,exist_ok=True)
    (directory/'oracle.cpp').write_text(code)
    flags=['-std=c++20','-O0','-fwrapv','-fno-strict-aliasing']
    subprocess.run(['c++',*flags,str(directory/'oracle.cpp'),'-o',str(directory/'oracle')],check=True)
    return directory/'oracle',flags

def blend_payload(width,height,version,classes=None,indices=None,blends=None,records=None):
    classes=classes or [(0,4,2,'Test')]
    total=max(c[0]+c[1] for c in classes);n=width*height
    indices=indices or [i%(total*4) for i in range(n)]
    blends=blends or [0]*n
    stride=((width+1)//8 if version==7 else (width+7)//8)*height
    out=struct.pack('<i',n)+struct.pack(f'<{n}h',*indices)+struct.pack(f'<{n}h',*blends)+bytes(n*4)+bytes(stride)
    out+=struct.pack('<4i',total,1+len(records or []),1,len(classes))
    for first,num,side,name in classes:out+=struct.pack('<4iH',first,num,side,0,len(name))+name.encode()
    out+=struct.pack('<2i',0,0)
    for tile,horiz,vert,right,left,inverted,long,custom in records or []:
        out+=struct.pack('<i6BiI',tile,horiz,vert,right,left,inverted,long,custom,0x7ADA0000)
    return out

def tga(side):
    header=bytearray(18);header[2]=10;header[12:16]=struct.pack('<HH',side,side);header[16]=24;header[17]=32
    return bytes(header)+b''.join(bytes([191,(y*3+x)%256,(y*5+x)%256,(y*7+x)%256]) for y in range(side) for x in range(side//64))

def generate():
    oracle,flags=build();cases=[]
    for w,h,v in [(5,4,8),(10,2,7),(4,2,8)]:
        payload=blend_payload(w,h,v)
        request=f'0 {w} {h} {v}\n{len(payload)}\n'+' '.join(map(str,payload))
        expected=json.loads(subprocess.check_output([str(oracle)],input=request.encode()))
        cases.append(dict(width=w,height=h,version=v,input=list(payload),expected=expected))
    classes=[(0,100,10,'Large'),(100,64,8,'Eight'),(164,36,6,'Six'),(200,49,7,'Seven'),(249,4,2,'Pair'),(253,1,1,'Single')]
    samples=[0,99,100,163,164,199,200,248,249,252,253]
    payload=blend_payload(8,6,8,classes,[samples[i%len(samples)]*4+i%4 for i in range(48)])
    request='0 8 6 8\n'+str(len(payload))+'\n'+' '.join(map(str,payload))
    cases.append(dict(width=8,height=6,version=8,input=list(payload),expected=json.loads(subprocess.check_output([str(oracle)],input=request.encode()))))
    image=tga(128);payload=blend_payload(5,4,8)
    request='2 5 4 8\n'+str(len(payload))+'\n'+' '.join(map(str,payload))+'\n'+str(len(image))+'\n'+' '.join(map(str,image))
    packed=subprocess.check_output([str(oracle)],input=request.encode())
    records=[(4,1,0,0,0,1,0,-1),(5,0,1,0,0,0,0,-1),(6,0,0,1,0,0,0,-1),(7,0,0,0,1,1,0,-1),(8,0,0,1,0,0,1,-1),(9,1,0,0,0,2,0,-1),(10,1,0,0,0,1,0,0),(11,1,1,0,0,3,0,-1)]
    blends=[0]*(5*4)
    for index,sample in enumerate((0,1,2,3,5,6,7,8)):blends[sample]=index+1
    payload=blend_payload(5,4,8,blends=blends,records=records)
    request='0 5 4 8\n'+str(len(payload))+'\n'+' '.join(map(str,payload))
    cases.append(dict(name='primary-blends',width=5,height=4,version=8,input=list(payload),expected=json.loads(subprocess.check_output([str(oracle)],input=request.encode()))))
    image64=tga(64)
    raw=subprocess.check_output([str(oracle)],input=('1 1\n'+str(len(image64))+'\n'+' '.join(map(str,image64))).encode())
    return dict(atlas_test=dict(image_recipe='row RLE64, two packets/row, descriptor top-origin ignored',packed_sha256=hashlib.sha256(packed).hexdigest()),tga_test=dict(bgra_sha256=hashlib.sha256(raw).hexdigest()),evidence='source-derived original parser, atlas packing, UV and TGA routines; images/services supplied by harness; no GPU or stock executable',
        sources={str(p.relative_to(BASE)):hashlib.sha256(p.read_bytes()).hexdigest() for p in (SOURCE,ATLAS,BASE/'GameEngineDevice/Include/W3DDevice/GameClient/TileData.h',BASE/'GameEngineDevice/Include/W3DDevice/GameClient/TerrainTex.h',BASE/'GameEngine/Source/Common/INI/INITerrain.cpp')},flags=flags,cases=cases)
if __name__=='__main__':
    parser=argparse.ArgumentParser();parser.add_argument('--check',action='store_true');args=parser.parse_args()
    data=generate()
    if args.check:
        if data!=json.loads(OUT.read_text()):raise SystemExit('terrain tile vectors differ')
        print('Terrain tile vectors match.')
    else:OUT.write_text(json.dumps(data,indent=2)+'\n')
