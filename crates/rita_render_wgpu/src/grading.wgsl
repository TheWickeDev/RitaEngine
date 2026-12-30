// Tone and quantize the completed low-resolution scene before presentation.
struct Grade {
    gain_saturation: vec4<f32>,
    steps_dither: vec4<f32>,
};
@group(0) @binding(0) var<uniform> grade: Grade;
@group(0) @binding(1) var scene: texture_2d<f32>;

// Cover the complete raster including any orthographic overscan.
@vertex fn grade_vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let corners = array<vec2<f32>,3>(vec2(-1.,1.),vec2(3.,1.),vec2(-1.,-3.));
    return vec4(corners[i], 0., 1.);
}

// Apply linear luma and tint, then quantize in square-root space with a static raster Bayer matrix.
@fragment fn grade_fragment(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<u32>(position.xy);
    let rgb = textureLoad(scene, vec2<i32>(p), 0).rgb;
    let luma = dot(rgb, vec3(0.2126, 0.7152, 0.0722));
    let tinted = mix(vec3(luma), rgb, grade.gain_saturation.w) * grade.gain_saturation.xyz;
    let bayer = array<f32,16>(0.,8.,2.,10.,12.,4.,14.,6.,3.,11.,1.,9.,15.,7.,13.,5.);
    let threshold = (bayer[(p.y % 4u)*4u + p.x % 4u] + 0.5) / 16.;
    let steps = grade.steps_dither.x;
    let q = floor(sqrt(clamp(tinted, vec3(0.), vec3(1.))) * steps
        + mix(0.5, threshold, grade.steps_dither.y)) / steps;
    return vec4(q * q, 1.);
}
