// Particle quads and streaks (W3DParticleSystemManager): the texture modulated by the
// particle color, blended by the system's sprite shader.
struct Lights { ambient: vec4<f32>, diffuse: array<vec4<f32>, 3>, ray: array<vec4<f32>, 3>, };
struct Camera {
    eye: vec4<f32>, right: vec4<f32>, up: vec4<f32>, forward: vec4<f32>, projection: vec4<f32>,
    terrain: Lights, objects: Lights,
};
@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var sprite: texture_2d<f32>;
@group(1) @binding(1) var sprite_sampler: sampler;
struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};
@vertex fn vs_main(@location(0) position: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) color: vec4<f32>) -> Out {
    let delta = position - camera.eye.xyz;
    let z = dot(delta, camera.forward.xyz);
    let near = camera.projection.z;
    let far = camera.projection.w;
    var out: Out;
    out.position = vec4<f32>(dot(delta, camera.right.xyz)*camera.projection.x,
        dot(delta, camera.up.xyz)*camera.projection.y,
        far/(far-near)*z - near*far/(far-near), z);
    out.uv = uv;
    out.color = color;
    return out;
}
// _PresetAdditiveSpriteShader / _PresetAlphaSpriteShader / _PresetMultiplicativeSpriteShader.
@fragment fn fs_main(in: Out) -> @location(0) vec4<f32> {
    return textureSample(sprite, sprite_sampler, in.uv) * in.color;
}
// _PresetATestSpriteShader: the alpha test reference 0x60.
@fragment fn fs_test(in: Out) -> @location(0) vec4<f32> {
    let c = textureSample(sprite, sprite_sampler, in.uv) * in.color;
    if c.a < 0.376 {
        discard;
    }
    return c;
}
// W3DSmudgeManager::render: the copied scene modulated by the vertex color, alpha
// from the vertex (D3DTSS_ALPHAOP SELECTARG2).
@fragment fn fs_smudge(in: Out) -> @location(0) vec4<f32> {
    let texel = textureSample(sprite, sprite_sampler, in.uv);
    return vec4<f32>(texel.rgb * in.color.rgb, in.color.a);
}
