// 只讀取幾何附件。Color 由 Load 保留，不在同一 pass 取樣它。
struct Ink {
    color_width: vec4<f32>,
    planes: vec4<f32>, // near, far, perspective, depth threshold
    normal_cosine: vec4<f32>,
}
@group(0) @binding(0) var<uniform> ink: Ink;
@group(0) @binding(1) var depths: texture_depth_2d;
@group(0) @binding(2) var normals: texture_2d<f32>;
@group(0) @binding(3) var ids: texture_2d<u32>;

// 以單一三角形覆蓋內部解析度。
@vertex fn outline_vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let corners = array<vec2<f32>,3>(vec2(-1.,1.),vec2(3.,1.),vec2(-1.,-3.));
    return vec4(corners[i], 0., 1.);
}

// 將 0..1 深度還原為視線前向距離。透視使用倒數插值，正交使用線性插值。
fn distance_at(p: vec2<i32>) -> f32 {
    let z = textureLoad(depths, p, 0);
    let n = ink.planes.x;
    let f = ink.planes.y;
    if ink.planes.z > 0.5 { return 1. / ((1. - z) / n + z / f); }
    return mix(n, f, z);
}

// 輪廓向物件內側生長，近表面優先。共面物件依 ID 決定單側，同物件折線以方向打破平手。
fn boundary(p: vec2<i32>, offset: vec2<i32>, id: u32, d: f32, normal: vec3<f32>) -> bool {
    let q = p + offset;
    let size = vec2<i32>(textureDimensions(ids));
    if any(q < vec2(0)) || any(q >= size) { return false; }
    let other = textureLoad(ids, q, 0).x;
    if other == 0u { return true; }
    let gap = distance_at(q) - d;
    if other != id {
        return gap > 0. || (gap == 0. && id < other);
    }
    if gap > ink.planes.w {
        // 以反方向的距離變化排除連續斜面。
        let prev = p - offset;
        if any(prev < vec2(0)) || any(prev >= size) || textureLoad(ids, prev, 0).x != id {
            return true;
        }
        if gap - (d - distance_at(prev)) > ink.planes.w { return true; }
    }
    if gap < 0. || (gap == 0. && offset.x + offset.y < 0) { return false; }
    let neighbor = normalize(textureLoad(normals, q, 0).xyz * 2. - vec3(1.));
    return dot(normal, neighbor) < ink.normal_cosine.x;
}

// 檢查四軸鄰點，略過背景、停用材質及非邊界片元。
@fragment fn outline_fragment(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(position.xy);
    let center = textureLoad(normals, p, 0);
    if center.a < 0.75 { discard; }
    let id = textureLoad(ids, p, 0).x;
    let d = distance_at(p);
    let normal = normalize(center.xyz * 2. - vec3(1.));
    var edge = false;
    for (var i = 1; i <= i32(ink.color_width.w); i++) {
        if boundary(p, vec2(i,0), id, d, normal) || boundary(p, vec2(-i,0), id, d, normal)
            || boundary(p, vec2(0,i), id, d, normal) || boundary(p, vec2(0,-i), id, d, normal) {
            edge = true;
            break;
        }
    }
    if !edge { discard; }
    return vec4(ink.color_width.xyz, 1.);
}
