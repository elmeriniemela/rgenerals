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
// monochrome.pso (ScreenBWFilter): the luminance (0.3, 0.59, 0.11) times the filter
// color, blended over the drawn view by the fade (lrp).
@fragment fn fs_monochrome(in: VertexOutput) -> @location(0) vec4<f32> {
    let texel = textureSample(hud_texture, hud_sampler, in.uv);
    let filtered = dot(texel.rgb, vec3<f32>(0.3, 0.59, 0.11)) * in.color.rgb;
    return vec4<f32>(mix(texel.rgb, filtered, in.color.a), 1.0);
}
// ScreenMotionBlurFilter's quads: the rendered view times the vertex color, with the
// vertex alpha (D3DTSS_ALPHAOP SELECTARG1 of the diffuse).
@fragment fn fs_blur(in: VertexOutput) -> @location(0) vec4<f32> {
    let texel = textureSample(hud_texture, hud_sampler, in.uv);
    return vec4<f32>(texel.rgb * in.color.rgb, in.color.a);
}
