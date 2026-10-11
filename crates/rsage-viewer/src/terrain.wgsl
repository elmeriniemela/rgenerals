struct Camera {
    eye: vec4<f32>, right: vec4<f32>, up: vec4<f32>, forward: vec4<f32>, projection: vec4<f32>,
};
@group(0) @binding(0) var<uniform> camera: Camera;
struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) height: f32,
    @location(2) color: vec3<f32>,
};
fn project(position: vec3<f32>, normal: vec3<f32>) -> Out {
    let delta = position - camera.eye.xyz;
    let z = dot(delta, camera.forward.xyz);
    let near = camera.projection.z;
    let far = camera.projection.w;
    var out: Out;
    out.position = vec4<f32>(dot(delta, camera.right.xyz)*camera.projection.x,
        dot(delta, camera.up.xyz)*camera.projection.y,
        far/(far-near)*z - near*far/(far-near), z);
    out.normal = normal;
    out.height = position.y;
    out.color = vec3<f32>(0.50,0.66,0.85);
    return out;
}
@vertex fn vs_main(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>) -> Out {
    return project(position, normal);
}
@fragment fn fs_main(in: Out) -> @location(0) vec4<f32> {
    let light = 0.3 + 0.7 * max(0.0, dot(normalize(in.normal), normalize(vec3<f32>(-0.4, 0.9, -0.5))));
    // Diagnostic height tint, not original textures or water classification.
    let tint = mix(vec3<f32>(0.18,0.24,0.14), vec3<f32>(0.64,0.52,0.30), clamp(in.height/160.0,0.0,1.0));
    return vec4<f32>(tint*light,1.0);
}

@vertex fn vs_model(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>,
    @location(2) offset: vec3<f32>, @location(3) yaw: f32,
    @location(4) color: vec3<f32>, @location(5) padding: f32) -> Out {
    let rot = mat3x3<f32>(vec3<f32>(cos(yaw),0,-sin(yaw)), vec3<f32>(0,1,0), vec3<f32>(sin(yaw),0,cos(yaw)));
    var out = project(rot*p+offset, rot*n);
    out.color = color;
    return out;
}
@fragment fn fs_model(in: Out) -> @location(0) vec4<f32> {
    let light = 0.35 + 0.65 * max(0.0, dot(normalize(in.normal), normalize(vec3<f32>(0.4, 0.9, 0.5))));
    return vec4<f32>(in.color*light,1.0);
}
