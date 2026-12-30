// 繪製區以實體像素表示，清除色保留在矩形外。
@group(0) @binding(0) var source: texture_2d<f32>;
struct Crop {
    rect: vec4<u32>,
    sampling: vec4<u32>,
}
@group(0) @binding(1) var<uniform> crop: Crop;

// 單個三角形覆蓋 viewport，無需內插 UV。
@vertex fn blit_vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let corners = array<vec2<f32>,3>(vec2(-1.,1.),vec2(3.,1.),vec2(-1.,-3.));
    return vec4(corners[i], 0., 1.);
}

// 用整數計算輸出像素中心，縮小時與 CPU bridge 的邊界選擇一致。
@fragment fn blit_fragment(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let local = vec2<u32>(position.xy) - crop.rect.xy;
    let texel = (local * crop.sampling.xy + crop.sampling.zw) / crop.rect.zw;
    return textureLoad(source, vec2<i32>(texel), 0);
}
