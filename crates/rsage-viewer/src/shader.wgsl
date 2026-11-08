@group(0) @binding(0) var hud_texture: texture_2d<f32>;
@group(0) @binding(1) var hud_sampler: sampler;
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) gray: f32,
};
@vertex fn vs_main(@location(0) position: vec2<f32>, @location(1) color: vec4<f32>, @location(2) uv: vec2<f32>, @location(3) gray: f32) -> VertexOutput {
    var out: VertexOutput;
    out.position = vec4<f32>(position, 0.0, 1.0);
    out.color = color;
    out.uv = uv;
    out.gray = gray;
    return out;
}
@fragment fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    var texel = textureSample(hud_texture, hud_sampler, in.uv);
    if in.gray > 0.5 {
        let l = dot(texel.rgb, vec3<f32>(0.299, 0.587, 0.114));
        texel = vec4<f32>(l, l, l, texel.a);
    }
    return texel * in.color;
}
