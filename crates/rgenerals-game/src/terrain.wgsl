// The map's GlobalLighting at its time of day: ambient, diffuse and ray per light.
struct Lights { ambient: vec4<f32>, diffuse: array<vec4<f32>, 3>, ray: array<vec4<f32>, 3>, };
struct Camera {
    eye: vec4<f32>, right: vec4<f32>, up: vec4<f32>, forward: vec4<f32>, projection: vec4<f32>,
    terrain: Lights, objects: Lights,
};
@group(0) @binding(0) var<uniform> camera: Camera;
// BaseHeightMapRenderObjClass::doTheLight: the first light's ambient plus each light's
// diffuse by the clamped N.L, clamped per channel.
fn shade(n: vec3<f32>, l: Lights, local: vec3<f32>) -> vec3<f32> {
    var s = l.ambient.rgb + local;
    for (var i = 0; i < 3; i++) {
        s += clamp(dot(l.ray[i].xyz, n), 0.0, 1.0) * l.diffuse[i].rgb;
    }
    return clamp(s, vec3<f32>(0.0), vec3<f32>(1.0));
}
struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) height: f32,
    @location(2) color: vec3<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) effect_visible: f32,
    @location(5) blend_uv: vec2<f32>,
    @location(6) blend_alpha: f32,
    @location(7) @interpolate(flat) classification: f32,
    @location(8) fog_uv: vec2<f32>,
    @location(9) house: vec3<f32>,
    @location(10) macro_uv: vec2<f32>,
    /// 1 - the translucent copy's alpha override (0 draws as authored).
    @location(11) @interpolate(flat) clear: f32,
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
    out.uv = vec2<f32>(0.0);
    out.effect_visible = 0.0;
    out.blend_uv = vec2<f32>(0.0);
    out.blend_alpha = 0.0;
    out.classification = -1.0;
    out.fog_uv = vec2<f32>(0.0);
    // TerrainShader2Stage::updateNoise2: world XY / (63 * MAP_XY_FACTOR / 2).
    // The game client uses XZ for the original ground plane.
    out.macro_uv = position.xz / 315.0;
    return out;
}
// Low world corner (xy) and world-to-UV scale (zw) of the shroud texture.
@group(2) @binding(3) var<uniform> fog_transform: vec4<f32>;
// W3DDynamicLights: position and far end, color and far start; count in `count.x`.
struct Pulses { lights: array<vec4<f32>, 40>, count: vec4<f32>, };
@group(2) @binding(12) var<uniform> pulses: Pulses;
// HeightMapRenderObjClass::doTheDynamicLight: each light's ambient plus clamped N.L
// diffuse (both its color) by the linear far attenuation, over the static light.
fn dynamic_light(p: vec3<f32>, n: vec3<f32>, base: vec3<f32>) -> vec3<f32> {
    var s = base;
    for (var i = 0; i < i32(pulses.count.x); i++) {
        let at = pulses.lights[i * 2];
        let color = pulses.lights[i * 2 + 1];
        let d = p - at.xyz;
        let dist = length(d);
        if dist >= at.w || color.w < 0.1 { continue; }
        let factor = clamp(1.0 - (dist - color.w) / (at.w - color.w), 0.0, 1.0);
        var lit = 0.0;
        if dist > 0.0 { lit = clamp(dot(-d / dist, n) * factor, 0.0, 1.0); }
        s += lit * color.rgb + factor * color.rgb;
    }
    return clamp(s, vec3<f32>(0.0), vec3<f32>(1.0));
}
fn terrain_vertex(position: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>, blend_uv: vec2<f32>, blend_alpha: f32, classification: f32, local_light: vec3<f32>) -> Out {
    var out=project(position, normal);
    out.uv=uv;
    out.blend_uv=blend_uv;
    out.blend_alpha=blend_alpha;
    out.classification=classification;
    out.fog_uv=(position.xz-fog_transform.xy)*fog_transform.zw;
    // Per-vertex lighting, modulated with the texture (TerrainShader2Stage stage 0),
    // truncated to the vertex buffer's 8-bit diffuse (REAL_TO_INT of shade * 255).
    out.color=floor(shade(normalize(normal), camera.terrain, local_light) * 255.0) / 255.0;
    return out;
}
@vertex fn vs_main(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) blend_uv: vec2<f32>, @location(4) blend_alpha: f32, @location(5) classification: f32, @location(6) local_light: vec3<f32>) -> Out {
    var out=terrain_vertex(position, normal, uv, blend_uv, blend_alpha, classification, local_light);
    out.color=dynamic_light(position, normalize(normal), out.color);
    return out;
}
// updateScorches: one diffuse for every mark, the first terrain light's ambient plus
// half its diffuse (clamped here; the original packs it unclamped).
@vertex fn vs_scorch(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) blend_uv: vec2<f32>, @location(4) blend_alpha: f32, @location(5) classification: f32, @location(6) local_light: vec3<f32>) -> Out {
    var out=terrain_vertex(position, normal, uv, blend_uv, blend_alpha, classification, local_light);
    out.color=clamp(camera.terrain.ambient.rgb+camera.terrain.diffuse[0].rgb*0.5, vec3<f32>(0.0), vec3<f32>(1.0));
    return out;
}
// W3DTreeBuffer's sway per type (0 is c8's no sway), in game axes.
struct Sway { waves: array<vec4<f32>, 11>, };
@group(2) @binding(13) var<uniform> sway: Sway;
// Trees.nvv: skew each vertex by its height above the tree base times its type's wave,
// scale the lit color by the darkening factor; the shroud maps the unswayed position.
@vertex fn vs_tree(@location(0) position: vec3<f32>, @location(1) color: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) tree: vec3<f32>) -> Out {
    let wave = sway.waves[u32(tree.x)].xyz;
    let moved = position + (position.y - tree.z) * vec3<f32>(wave.x, wave.z, wave.y);
    var out = project(moved, vec3<f32>(0.0, 1.0, 0.0));
    out.color = color * tree.y;
    out.uv = uv;
    out.fog_uv = (position.xz - fog_transform.xy) * fog_transform.zw;
    return out;
}
// detailAlphaShader: texture times diffuse, alpha tested at 0x60, times the shroud.
@fragment fn fs_tree(in: Out) -> @location(0) vec4<f32> {
    let texel = textureSample(terrain_texture, terrain_sampler, in.uv);
    if texel.a < 96.0 / 255.0 { discard; }
    let fog = textureSample(fog_texture, fog_sampler, in.fog_uv).r;
    return vec4<f32>(texel.rgb * in.color * fog, texel.a);
}
// TerrainTracksRenderObjClassSystem::flush: the scorch light with each edge's fade
// in the vertex alpha.
@vertex fn vs_track(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) blend_uv: vec2<f32>, @location(4) blend_alpha: f32, @location(5) classification: f32, @location(6) local_light: vec3<f32>) -> Out {
    var out=terrain_vertex(position, normal, uv, blend_uv, blend_alpha, classification, local_light);
    out.color=clamp(camera.terrain.ambient.rgb+camera.terrain.diffuse[0].rgb*0.5, vec3<f32>(0.0), vec3<f32>(1.0));
    return out;
}
// WaterTracksObj: white PRELIT_DIFFUSE vertices with the wave's alpha.
@vertex fn vs_wave(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) blend_uv: vec2<f32>, @location(4) blend_alpha: f32, @location(5) classification: f32, @location(6) local_light: vec3<f32>) -> Out {
    var out=terrain_vertex(position, normal, uv, blend_uv, blend_alpha, classification, local_light);
    out.color=vec3<f32>(1.0);
    // WaterTracksRenderSystem::flush's D3DRS_ZBIAS 8, taken as eight 16-bit depth
    // units toward the eye (D3D8 leaves the scale to the driver), so the waves win
    // over the water plane they lie on.
    out.position.z -= 8.0 / 65535.0 * out.position.w;
    return out;
}
// W3DBibBuffer: diffuse clamp(ambient + diffuse) with full alpha, the texture's
// own alpha, no shroud.
@vertex fn vs_bib(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) blend_uv: vec2<f32>, @location(4) blend_alpha: f32, @location(5) classification: f32, @location(6) local_light: vec3<f32>) -> Out {
    var out=terrain_vertex(position, normal, uv, blend_uv, blend_alpha, classification, local_light);
    out.color=clamp(camera.terrain.ambient.rgb+camera.terrain.diffuse[0].rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    return out;
}
@fragment fn fs_bib(in: Out) -> @location(0) vec4<f32> {
    let texel = textureSample(terrain_texture, terrain_sampler, in.uv);
    return vec4<f32>(texel.rgb * in.color, texel.a);
}
// Track texture times diffuse, its alpha times the edge fade; the shroud pass follows.
@fragment fn fs_track(in: Out) -> @location(0) vec4<f32> {
    let texel = textureSample(terrain_texture, terrain_sampler, in.uv);
    let fog = textureSample(fog_texture, fog_sampler, in.fog_uv).r;
    return vec4<f32>(texel.rgb * in.color * fog, texel.a * in.blend_alpha);
}
// flushDecals: the decal texture (times its white diffuse) multiplies the frame.
@fragment fn fs_decal(in: Out) -> @location(0) vec4<f32> {
    return textureSample(terrain_texture, terrain_sampler, in.uv);
}
// SHADOW_ALPHA_DECAL: _PresetAlphaShader with the decal's opacity in the diffuse alpha.
@fragment fn fs_alpha_decal(in: Out) -> @location(0) vec4<f32> {
    let t = textureSample(terrain_texture, terrain_sampler, in.uv);
    return vec4<f32>(t.rgb, t.a * in.blend_alpha);
}
// W3DShadowManager::getShadowColor.
@group(2) @binding(14) var<uniform> shadow_color: vec4<f32>;
// Shadow volume sides: position only, no color.
@vertex fn vs_volume(@location(0) position: vec3<f32>) -> Out {
    return project(position, vec3<f32>(0.0, 1.0, 0.0));
}
@fragment fn fs_volume(in: Out) -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}
// renderStencilShadows' full-screen quad (one covering triangle).
@vertex fn vs_shadow(@builtin(vertex_index) i: u32) -> Out {
    var out: Out;
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    out.position = vec4<f32>(p, 0.0, 1.0);
    return out;
}
@fragment fn fs_shadow(in: Out) -> @location(0) vec4<f32> {
    return vec4<f32>(shadow_color.rgb, 1.0);
}
// Extra blend tiles take getStaticDiffuse: dynamic lights do not reach them.
@vertex fn vs_static(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) uv: vec2<f32>, @location(3) blend_uv: vec2<f32>, @location(4) blend_alpha: f32, @location(5) classification: f32, @location(6) local_light: vec3<f32>) -> Out {
    return terrain_vertex(position, normal, uv, blend_uv, blend_alpha, classification, local_light);
}
fn classification_color(code: f32) -> vec3<f32> {
    if code == 1.0 { return vec3<f32>(0.12, 0.38, 0.95); }
    if code == 2.0 || code == 18.0 { return vec3<f32>(0.9, 0.16, 0.12); }
    if code == 16.0 { return vec3<f32>(1.0, 0.65, 0.12); }
    if code == 4.0 || code == 6.0 || code == 20.0 || code == 22.0 { return vec3<f32>(0.85, 0.2, 0.85); }
    return vec3<f32>(0.18, 0.72, 0.28);
}
@fragment fn fs_main(in: Out) -> @location(0) vec4<f32> {
    let light = 0.3 + 0.7 * max(0.0, dot(normalize(in.normal), normalize(vec3<f32>(-0.4, 0.9, -0.5))));
    if in.classification >= 0.0 { return vec4<f32>(classification_color(in.classification)*light,1.0); }
    // Diagnostic height tint, not original textures or water classification.
    let tint = mix(vec3<f32>(0.18,0.24,0.14), vec3<f32>(0.64,0.52,0.30), clamp(in.height/160.0,0.0,1.0));
    return vec4<f32>(tint*light,1.0);
}

struct Material {
    diffuse: vec4<f32>, emissive: vec4<f32>, effect: vec4<f32>,
    ambient: vec4<f32>, specular: vec4<f32>, mapping: vec4<f32>,
    motion: vec4<f32>, flags: vec4<f32>, detail_mapping: vec4<f32>,
    detail_motion: vec4<f32>, detail: vec4<f32>, grid: vec4<f32>, detail_grid: vec4<f32>,
};
struct ModelInstance {
    header: array<vec4<f32>, 5>, params: vec4<f32>, ambient: vec4<f32>,
    diffuse: array<vec4<f32>, 4>, ray: array<vec4<f32>, 4>, point: array<vec4<f32>, 4>,
    look: vec4<f32>, occlusion: vec4<u32>,
};
@group(1) @binding(0) var diffuse_texture: texture_2d_array<f32>;
@group(1) @binding(1) var diffuse_sampler: sampler;
@group(1) @binding(2) var<uniform> material: Material;
@group(1) @binding(3) var<storage, read> model_instances: array<ModelInstance>;
@group(1) @binding(4) var detail_texture: texture_2d_array<f32>;
@group(1) @binding(5) var detail_sampler: sampler;
fn model_uv(uv: vec2<f32>, normal: vec3<f32>, world: vec3<f32>, time: f32, mapping: vec4<f32>, motion: vec4<f32>, grid: vec4<f32>) -> vec2<f32> {
    let mapper = u32(motion.z);
    if mapper == 7u {
        var frame = grid.z;
        if grid.w != 0.0 && time >= 0.0 {
            frame += floor(time*1000.0/abs(grid.w))*sign(grid.w);
        }
        frame = frame-floor(frame/grid.y)*grid.y;
        let width = u32(grid.x);
        let cell = u32(frame);
        // GridTextureMapperClass translates only: the mesh already has cell-sized UVs.
        return uv+vec2<f32>(f32(cell & (width-1u)), f32((cell/width) & (width-1u)))/grid.x;
    }
    if mapper == 6u { return uv*mapping.xy; }
    if mapper == 4u {
        var scroll = mapping.zw;
        if time >= 0.0 { scroll -= motion.xy*time; }
        if motion.w > 0.5 { scroll = clamp(scroll, -mapping.xy, mapping.xy); }
        else { scroll = fract(scroll); }
        return uv*mapping.xy+scroll;
    }
    // EdgeMapperClass: U from the camera-space normal's (or, with UseReflect, the
    // reflection vector's) depth component, V scrolling from VStart at VPerSec.
    if mapper == 17u {
        var vector = normal;
        if motion.w > 0.5 { vector = reflect(normalize(world-camera.eye.xyz), normal); }
        var v = mapping.w;
        if time >= 0.0 { v += motion.y*time; }
        return vec2<f32>(dot(vector,camera.forward.xyz)*0.5+0.5, fract(v));
    }
    if mapper == 1u || mapper == 2u {
        var vector = normal;
        if mapper == 1u { vector = reflect(normalize(world-camera.eye.xyz), normal); }
        return vec2<f32>(dot(vector,camera.right.xyz), dot(vector,camera.up.xyz))*0.5+vec2<f32>(0.5);
    }
    return uv;
}
@vertex fn vs_model(@location(0) p: vec3<f32>, @location(1) n: vec3<f32>,
    @location(2) offset: vec3<f32>, @location(3) axis_x: vec3<f32>,
    @location(8) axis_y: vec3<f32>, @location(9) axis_z: vec3<f32>,
    @location(4) color: vec3<f32>, @location(5) effect_visible: f32,
    @location(6) uv: vec2<f32>, @location(7) house: vec3<f32>,
    @location(10) mesh: u32, @location(11) hidden: u32, @location(12) vertex_color: vec4<f32>, @location(13) detail_uv: vec2<f32>,
    @builtin(instance_index) instance_index: u32) -> Out {
    let rot = mat3x3<f32>(axis_x, axis_y, axis_z);
    let world = rot*p+offset;
    let normal = normalize(rot*n);
    var out = project(world, normal);
    if mesh < 32u && ((hidden >> mesh) & 1u) == 1u { out.position = vec4<f32>(0.0); }
    let instance = model_instances[instance_index];
    // The object's own draw is skipped while a translucent or heat-only copy stands in.
    let copy = instance.look.w;
    if copy > 0.5 && copy < 1.5 { out.position = vec4<f32>(0.0); }
    var diffuse = material.diffuse;
    var ambient = material.ambient.rgb;
    if material.effect.z > 0.5 && house.x >= 0.0 { diffuse = vec4<f32>(house, diffuse.a); ambient = house; }
    if material.flags.x > 0.5 { diffuse = vertex_color; }
    var illumination = vec3<f32>(0.0);
    var point_ambient = vec3<f32>(0.0);
    var specular = vec3<f32>(0.0);
    for (var i = 0u; i < 4u; i++) {
        var ray = instance.ray[i].xyz;
        var attenuation = 1.0;
        if instance.ray[i].w > 0.0 {
            let delta = ray-world;
            let distance = length(delta);
            ray = delta / max(distance, 0.00001);
            let outer = instance.ray[i].w;
            let inner = instance.point[i].w;
            var linear = 0.0;
            if abs(inner-outer) >= 0.00001 { linear = 0.1 / max(inner, 0.00001); }
            attenuation = select(0.0, 1.0 / (1.0 + linear*distance + 8.0*distance*distance/(outer*outer)), distance <= outer);
            point_ambient += instance.point[i].rgb*attenuation;
        }
        illumination += max(dot(normal, ray), 0.0)*instance.diffuse[i].rgb*attenuation;
        // DX8Wrapper gives only the strongest light white specular. The fixed
        // function default uses an infinite game client along the camera's -Z axis.
        if i == 0u && material.flags.y > 0.5 && dot(ray,ray) > 0.0 {
            let halfway = normalize(ray)-camera.forward.xyz;
            let half_vector = halfway / max(length(halfway), 0.00001);
            specular = material.specular.rgb * pow(max(dot(normal, half_vector), 0.0), material.specular.w) * attenuation;
        }
    }
    out.color = clamp(ambient*(instance.ambient.rgb+point_ambient) + diffuse.rgb*illumination + material.emissive.rgb,
        vec3<f32>(0.0), vec3<f32>(1.0)) * color;
    out.house = clamp(specular, vec3<f32>(0.0), vec3<f32>(1.0)) * color;
    out.blend_alpha = diffuse.a;
    // PRIMARY_GRADIENT_DISABLE selects the texture's RGB and alpha directly.
    if material.flags.w > 0.5 && material.flags.w < 1.5 { out.color = color; out.blend_alpha = 1.0; }
    if copy > 2.5 {
        // W3DScene's heat vision MaterialPassClass: lit with no ambient, diffuse
        // (0.02, 0.01, 0) and emissive (0.5, 0.2, 0) times the pass opacity, untextured
        // and additive.
        out.color = vec3<f32>(0.0);
        out.house = clamp(vec3<f32>(0.5, 0.2, 0.0)*instance.look.y + vec3<f32>(0.02, 0.01, 0.0)*illumination,
            vec3<f32>(0.0), vec3<f32>(1.0));
        out.blend_alpha = 1.0e6;
    } else if copy > 1.5 {
        // Apply opacity after the texture cascade, including additive detail color.
        out.clear = instance.look.x;
    }
    out.classification = instance.params.z * material.effect.w;
    out.height = instance.params.z * material.detail.w;
    out.uv = model_uv(uv, normal, world, instance.params.w, material.mapping, material.motion, material.grid);
    out.blend_uv = model_uv(detail_uv, normal, world, instance.params.w, material.detail_mapping, material.detail_motion, material.detail_grid);
    out.fog_uv=(world.xz-fog_transform.xy)*fog_transform.zw;
    out.effect_visible = effect_visible;
    return out;
}
// ShaderClass::Apply's stage-one D3DTOPs, using TEXTURE as arg1 and CURRENT
// as arg2 except MODULATEALPHA_ADDCOLOR. Saturate after each fixed-function stage.
fn detail_blend(current: vec4<f32>, texel: vec4<f32>, color_op: u32, alpha_op: u32) -> vec4<f32> {
    var rgb = current.rgb;
    switch color_op {
        case 1u: { rgb = texel.rgb; }
        case 2u: { rgb = texel.rgb*current.rgb; }
        case 3u: { rgb = texel.rgb+current.rgb*(vec3<f32>(1.0)-texel.rgb); }
        case 4u: { rgb = texel.rgb+current.rgb; }
        case 5u: { rgb = texel.rgb-current.rgb; }
        case 6u: { rgb = current.rgb-texel.rgb; }
        case 7u: { rgb = mix(current.rgb, texel.rgb, texel.a); }
        case 8u: { rgb = mix(current.rgb, texel.rgb, current.a); }
        case 9u: { rgb = texel.rgb+current.rgb-vec3<f32>(0.5); }
        case 10u: { rgb = (texel.rgb+current.rgb-vec3<f32>(0.5))*2.0; }
        case 11u: { rgb = texel.rgb*current.rgb*2.0; }
        case 12u: { rgb = current.rgb+current.a*texel.rgb; }
        default: {}
    }
    var alpha = current.a;
    switch alpha_op {
        case 1u: { alpha = texel.a; }
        case 2u: { alpha = texel.a*current.a; }
        case 3u: { alpha = texel.a+current.a*(1.0-texel.a); }
        default: {}
    }
    return clamp(vec4<f32>(rgb, alpha), vec4<f32>(0.0), vec4<f32>(1.0));
}
@fragment fn fs_model(in: Out) -> @location(0) vec4<f32> {
    if material.effect.x > 0.5 && in.effect_visible < 0.5 { discard; }
    let texel = textureSample(diffuse_texture, diffuse_sampler, in.uv, i32(in.classification));
    let detail_texel = textureSample(detail_texture, detail_sampler, in.blend_uv, i32(in.height));
    let fog=textureSample(fog_texture,fog_sampler,in.fog_uv).r;
    let shroud=select(1.0, fog, in.effect_visible > 1.5);
    // The heat vision override is untextured, independent of both stored stages.
    if in.blend_alpha > 1.0e5 { return vec4<f32>(in.house*shroud, 1.0); }
    var current = clamp(vec4<f32>(texel.rgb*in.color, texel.a*in.blend_alpha), vec4<f32>(0.0), vec4<f32>(1.0));
    // PRIMARY_GRADIENT_ADD: D3DTOP_ADD of the texture and the lit color.
    if material.flags.w > 1.5 {
        current = clamp(vec4<f32>(texel.rgb+in.color, texel.a*in.blend_alpha), vec4<f32>(0.0), vec4<f32>(1.0));
    }
    if material.detail.z > 0.5 {
        current = detail_blend(current, detail_texel, u32(material.detail.x), u32(material.detail.y));
    }
    if current.a < material.effect.y { discard; }
    var rgb = current.rgb+in.house;
    var alpha = current.a;
    // Set_Opacity(alphaOverride) scales the alpha reference alike. ONE/ONE scales RGB.
    if material.flags.z > 0.5 { rgb *= 1.0-in.clear; }
    else { alpha *= 1.0-in.clear; }
    return vec4<f32>(rgb*shroud, alpha);
}

@group(2) @binding(0) var terrain_texture: texture_2d<f32>;
@group(2) @binding(1) var terrain_sampler: sampler;
@group(2) @binding(2) var fog_texture: texture_2d<f32>;
@group(2) @binding(4) var macro_texture: texture_2d<f32>;
@group(2) @binding(5) var macro_sampler: sampler;
@group(2) @binding(6) var cloud_texture: texture_2d<f32>;
@group(2) @binding(7) var cloud_sampler: sampler;
@group(2) @binding(8) var<uniform> cloud_offset: vec4<f32>;
@group(2) @binding(9) var primary_sampler: sampler;
@group(2) @binding(10) var extra_sampler: sampler;
@group(2) @binding(11) var fog_sampler: sampler;
// The scrolling cloud stage (m_useCloudMap, cloud_offset.z) and the light map's noise
// stage (m_useLightMap, cloud_offset.w); white when off.
fn clouds(uv: vec2<f32>) -> vec3<f32> {
    let cloud = textureSample(cloud_texture, cloud_sampler, uv + cloud_offset.xy).rgb;
    return mix(vec3<f32>(1.0), cloud, cloud_offset.z);
}
fn light_map(uv: vec2<f32>) -> vec3<f32> {
    return mix(vec3<f32>(1.0), textureSample(macro_texture, macro_sampler, uv).rgb, cloud_offset.w);
}
@fragment fn fs_terrain(in:Out)->@location(0) vec4<f32>{
    let light=0.3+0.7*max(0.0,dot(normalize(in.normal),normalize(vec3<f32>(-0.4,0.9,-0.5))));
    if in.classification >= 0.0 { return vec4<f32>(classification_color(in.classification)*light,1.0); }
    let base=textureSample(terrain_texture,terrain_sampler,in.uv);
    let blend=textureSample(terrain_texture,primary_sampler,in.blend_uv);
    // One draw of the original two-pass SRCALPHA/INVSRCALPHA mix. Alpha 0 is base only.
    let fog=textureSample(fog_texture,fog_sampler,in.fog_uv).r;
    let noise=light_map(in.macro_uv);
    // updateNoise1 shares the world / 315 mapping and adds the scrolling offset.
    let cloud=clouds(in.macro_uv);
    return vec4<f32>(mix(base.rgb,blend.rgb,in.blend_alpha)*in.color*cloud*noise*fog,1.0);
}
// ScorchTextureClass::Apply: texture times diffuse, texture alpha, no cloud or macro
// noise stage; the later shroud pass darkens it with the terrain.
@fragment fn fs_scorch(in: Out) -> @location(0) vec4<f32> {
    let texel = textureSample(terrain_texture, terrain_sampler, in.uv);
    let fog = textureSample(fog_texture, fog_sampler, in.fog_uv).r;
    return vec4<f32>(texel.rgb * in.color * fog, texel.a);
}
// drawBridges: the bridge texture times the static terrain light (alpha tested at
// 0x60), the cloud texture in stage 1, then the shroud pass.
@fragment fn fs_bridge(in: Out) -> @location(0) vec4<f32> {
    let texel = textureSample(terrain_texture, terrain_sampler, in.uv);
    if texel.a < 96.0 / 255.0 { discard; }
    let fog = textureSample(fog_texture, fog_sampler, in.fog_uv).r;
    let cloud = clouds(in.macro_uv);
    return vec4<f32>(texel.rgb * in.color * cloud * fog, texel.a);
}
@fragment fn fs_extra_blend(in: Out) -> @location(0) vec4<f32> {
    // renderExtraBlendTiles/RoadShader2Stage: third texture times static vertex
    // light, with its own alpha and triangulation over the primary terrain.
    let texel = textureSample(terrain_texture, extra_sampler, in.uv);
    let fog = textureSample(fog_texture, fog_sampler, in.fog_uv).r;
    let noise = light_map(in.macro_uv);
    let cloud = clouds(in.macro_uv);
    return vec4<f32>(texel.rgb * in.color * cloud * noise * fog, texel.a * in.blend_alpha);
}
// renderStenciledPlayerColor: a screen triangle in the occluded player's color.
struct OccludedOut { @builtin(position) position: vec4<f32>, @location(0) color: vec4<f32> };
@vertex fn vs_occluded(@builtin(vertex_index) i: u32, @location(0) color: vec4<f32>) -> OccludedOut {
    var out: OccludedOut;
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    out.position = vec4<f32>(p, 0.0, 1.0);
    out.color = color;
    return out;
}
@fragment fn fs_occluded(in: OccludedOut) -> @location(0) vec4<f32> {
    return in.color;
}
