struct Lights { ambient: vec4<f32>, diffuse: array<vec4<f32>, 3>, ray: array<vec4<f32>, 3>, };
struct Camera { eye: vec4<f32>, right: vec4<f32>, up: vec4<f32>, forward: vec4<f32>, projection: vec4<f32>, terrain: Lights, objects: Lights, };
@group(0) @binding(0) var<uniform> camera: Camera;
struct Water { color: vec4<f32>, settings: vec4<f32>, river: vec4<f32>, };
@group(1) @binding(0) var<uniform> water: Water;
@group(1) @binding(1) var surface: texture_2d<f32>;
@group(1) @binding(2) var sparkles: texture_2d<f32>;
@group(1) @binding(3) var noise: texture_2d<f32>;
@group(1) @binding(4) var repeat: sampler;
@group(1) @binding(5) var alpha_edge: texture_2d<f32>;
@group(2) @binding(2) var fog: texture_2d<f32>;
@group(2) @binding(3) var<uniform> fog_transform: vec4<f32>;
@group(2) @binding(11) var fog_sampler: sampler;
fn project(p: vec3<f32>) -> vec4<f32> {
    let d=p-camera.eye.xyz; let z=dot(d,camera.forward.xyz);
    let near=camera.projection.z; let far=camera.projection.w;
    return vec4<f32>(dot(d,camera.right.xyz)*camera.projection.x,dot(d,camera.up.xyz)*camera.projection.y,far/(far-near)*z-near*far/(far-near),z);
}
struct Out { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) noise_uv: vec2<f32>, @location(2) fog_uv: vec2<f32>, };
@vertex fn vs_water(@location(0) p:vec3<f32>)->Out {
    let phase=water.settings.x;
    let wave=(sin(25.0*phase+p.x*3.141592654/40.0)-1.0)*0.5;
    var pos=vec3<f32>(p.x,p.z,p.y);
    var wobble=vec2<f32>(sin(25.0*phase+p.x*3.141592654/40.0),sin(25.0*phase+p.y*3.141592654/40.0));
    if water.settings.y>0.0 { pos.y+=wave; wobble=vec2<f32>(wave); }
    var out:Out; out.position=project(pos);
    out.uv=p.xy/150.0+0.02*vec2<f32>(cos(11.0*phase),cos(5.0*phase))*wobble;
    out.noise_uv=p.xy/16.0+vec2<f32>(phase);
    out.fog_uv=(p.xy-fog_transform.xy)*fog_transform.zw;
    return out;
}
@fragment fn fs_water(in:Out)->@location(0) vec4<f32> {
    let a=textureSample(surface,repeat,in.uv)*water.color;
    let b=textureSample(sparkles,repeat,in.uv).rgb*textureSample(noise,repeat,in.noise_uv).rgb;
    // The shroud texture is single-channel (R8): multiply by its red channel only.
    return vec4<f32>((a.rgb+b)*textureSample(fog,fog_sampler,in.fog_uv).r,a.a);
}
struct River { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) edge_uv: vec2<f32>, @location(2) noise_uv: vec2<f32>, @location(3) fog_uv: vec2<f32>, };
// drawRiverWater: V scrolls with m_riverVOrigin and wobbles by sin(2*PI*v - 3*origin)/22.
@vertex fn vs_river(@location(0) p:vec3<f32>,@location(1) uv:vec3<f32>)->River {
    let origin=water.settings.x;
    let v=-origin+uv.z+sin(2.0*3.141592654*uv.z-3.0*origin)/22.0;
    var out:River; out.position=project(vec3<f32>(p.x,p.z,p.y));
    out.uv=vec2<f32>(uv.x,v); out.edge_uv=vec2<f32>(uv.y,v);
    out.noise_uv=p.xy/16.0+vec2<f32>(origin);
    out.fog_uv=(p.xy-fog_transform.xy)*fog_transform.zw;
    return out;
}
// m_riverWaterPixelShader: diffuse*river, plus the alpha edge's color, times its alpha, plus sparkles*noise.
@fragment fn fs_river(in:River)->@location(0) vec4<f32> {
    let a=textureSample(surface,repeat,in.uv)*water.river;
    let edge=textureSample(alpha_edge,repeat,in.edge_uv);
    let b=textureSample(sparkles,repeat,in.uv).rgb*textureSample(noise,repeat,in.noise_uv).rgb;
    return vec4<f32>((a.rgb+edge.rgb+b)*textureSample(fog,fog_sampler,in.fog_uv).r,a.a*edge.a);
}
@vertex fn vs_reset(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32> {
    return vec4<f32>(vec2<f32>(f32((i<<1u)&2u),f32(i&2u))*2.0-1.0,0.0,1.0);
}
@fragment fn fs_reset()->@location(0) vec4<f32> { return vec4<f32>(0.0,0.0,0.0,water.settings.z); }
struct Shore { @builtin(position) position:vec4<f32>, @location(0) depth:f32, };
@vertex fn vs_shore(@location(0) p:vec3<f32>,@location(1) depth:f32)->Shore { var out:Shore; out.position=project(p); out.depth=depth; return out; }
@fragment fn fs_shore(in:Shore)->@location(0) vec4<f32> {
    // initDestAlphaLUT: the original 256 alpha entries saturate at min opacity.
    let alpha=min(clamp(in.depth*256.0-0.5,0.0,255.0),floor(water.settings.z*255.0))/255.0;
    return vec4<f32>(0.0,0.0,0.0,alpha);
}
