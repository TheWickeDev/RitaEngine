// 場景相機、物件與材質各自更新。調色及光照以線性 RGB 計算。
struct Camera {
    view_projection: mat4x4<f32>,
    mode: u32,
    depth_intensity: vec4<f32>,
    light_direction_count: vec4<f32>,
    ambient: vec4<f32>,
    direct: vec4<f32>,
    ramp: array<vec4<f32>, 2>,
    light_matrix: mat4x4<f32>,
    shadow: vec4<f32>,
};
@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var shadow_map: texture_depth_2d;
@group(1) @binding(0) var<uniform> model: mat4x4<f32>;
struct Material {
    base_color: vec4<f32>,
    uv_scale: vec2<f32>,
    unlit: f32,
    no_outline: f32,
    cutoff: f32,
};
@group(2) @binding(0) var<uniform> material: Material;
@group(2) @binding(1) var albedo: texture_2d<f32>;
@group(2) @binding(2) var material_sampler: sampler;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) world_position: vec3<f32>,
    @location(3) @interpolate(flat) object_id: u32,
};

struct RoomOut {
    @location(0) color: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) object_id: u32,
};

// 輸出兩種投影共用的世界位置，以餘因子求正縮放下的法線方向，支援不等比例的場景物件。
@vertex fn room_vertex(
    @builtin(instance_index) object_id: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
) -> VertexOut {
    let x = model[0].xyz;
    let y = model[1].xyz;
    let z = model[2].xyz;
    let normal_matrix = mat3x3<f32>(cross(y, z), cross(z, x), cross(x, y));
    var out: VertexOut;
    let world = model * vec4(position, 1.);
    out.position = camera.view_projection * world;
    out.world_position = world.xyz;
    out.normal = normalize(normal_matrix * normal);
    out.uv = uv;
    out.object_id = object_id;
    return out;
}

// 從同一模型矩陣輸出光源投影深度，與觀看相機無關。
@vertex fn shadow_vertex(@location(0) position: vec3<f32>, @location(2) uv: vec2<f32>) -> ShadowOut {
    return ShadowOut(camera.light_matrix * (model * vec4(position, 1.)), uv);
}

struct ShadowOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

// 共用相機與光源的裁切規則，門檻相等保留。
fn surface_texel(uv: vec2<f32>) -> vec4<f32> {
    let texel = textureSample(albedo, material_sampler, uv * material.uv_scale);
    let alpha = texel.a * material.base_color.a;
    if alpha < material.cutoff { discard; }
    return vec4(texel.rgb, alpha);
}

// 僅讓通過門檻的片段更新光源深度。
@fragment fn shadow_fragment(in: ShadowOut) {
    if material.cutoff > 0. { _ = surface_texel(in.uv); }
}

// 正交光空間的逐點深度比較。將接收平面深度補償到各 texel 中心，避免斜面自遮蔽。
fn visibility(world: vec3<f32>, normal: vec3<f32>, cosine: f32) -> f32 {
    let radius = camera.shadow.x;
    if radius == 0. || cosine <= 0. { return 1.; }
    let p = (camera.light_matrix * vec4(world, 1.)).xyz;
    let uv = p.xy * vec2(0.5, -0.5) + vec2(0.5);
    if any(uv < vec2(0.)) || any(uv >= vec2(1.)) || p.z < 0. || p.z > 1. { return 1.; }
    let dims = vec2<i32>(textureDimensions(shadow_map));
    let pixel = uv * vec2<f32>(dims);
    let n = (camera.light_matrix * vec4(normal, 0.)).xy * radius;
    let gradient = n * vec2(0.5, -0.5) / max(cosine, 0.01);
    let span = i32(camera.shadow.z);
    var visible = 0.;
    var taps = 0.;
    for (var y = -span; y <= span; y++) {
        for (var x = -span; x <= span; x++) {
            let coord = vec2<i32>(pixel) + vec2(x, y);
            if any(coord < vec2(0)) || any(coord >= dims) { continue; }
            let delta = (vec2<f32>(coord) + vec2(0.5) - pixel) / vec2<f32>(dims);
            let reference = p.z + dot(gradient, delta) - camera.shadow.y;
            visible += select(0., 1., reference <= textureLoad(shadow_map, coord, 0));
            taps += 1.;
        }
    }
    return visible / max(taps, 1.);
}

// 入射餘弦小於等於零時只取環境光。正面包含最後一階，連續模式直接使用餘弦。
fn illumination(world: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let light = normalize(camera.light_direction_count.xyz);
    let unit = normalize(normal);
    let cosine = clamp(dot(unit, light), 0., 1.);
    var weight = cosine;
    let count = u32(camera.light_direction_count.w);
    if count > 0u {
        let band = min(u32(weight * f32(count)), count - 1u);
        weight = camera.ramp[band / 4u][band % 4u];
    }
    return camera.ambient.rgb + camera.direct.rgb * weight * visibility(world, unit, cosine);
}

// 依 DebugView 選擇世界座標、法線、正交或透視線性深度或原始材質光照，交給 sRGB 編碼。
fn shade_color(in: VertexOut, texel: vec4<f32>) -> vec4<f32> {
    if camera.mode == 1u {
        return vec4(clamp(in.world_position / 8. + vec3(0.5), vec3(0.), vec3(1.)), 1.);
    }
    if camera.mode == 2u {
        return vec4(normalize(in.normal) * 0.5 + vec3(0.5), 1.);
    }
    if camera.mode == 3u {
        let intensity = clamp(dot(camera.depth_intensity, vec4(in.world_position, 1.)), 0., 1.);
        return vec4(vec3(intensity), 1.);
    }
    let linear_rgb = material.base_color.rgb * texel.rgb;
    if material.unlit > 0.5 {
        return vec4(linear_rgb, 1.);
    }
    return vec4(linear_rgb * illumination(in.world_position, in.normal), 1.);
}

// 同一深度測試下寫入顏色、編碼的世界法線和當幀物件索引。
@fragment fn room_fragment(in: VertexOut) -> RoomOut {
    let mask = select(1., 0.5, material.no_outline > 0.5);
    return RoomOut(shade_color(in, surface_texel(in.uv)), vec4(normalize(in.normal) * 0.5 + vec3(0.5), mask), in.object_id);
}

// 直通 alpha 由固定功能混色器在線性空間合成，不輸出法線與 ID。
@fragment fn blend_fragment(in: VertexOut) -> @location(0) vec4<f32> {
    let texel = surface_texel(in.uv);
    return vec4(shade_color(in, texel).rgb, texel.a);
}
