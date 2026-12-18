struct Out {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
}

@group(0) @binding(0) var atlas: texture_2d<f32>;

@vertex
fn vs(@location(0) pos: vec2<f32>, @location(1) color: vec4<f32>, @location(2) uv: vec2<f32>) -> Out {
    return Out(vec4<f32>(pos, 0.0, 1.0), color, uv);
}

@fragment
fn fs(i: Out) -> @location(0) vec4<f32> {
    // textureLoad dispensa sampler: a fonte é pixelada de propósito.
    let a = textureLoad(atlas, vec2<i32>(i.uv), 0).r;
    return vec4<f32>(i.color.rgb, i.color.a * a);
}
