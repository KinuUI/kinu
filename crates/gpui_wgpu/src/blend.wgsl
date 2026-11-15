@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var backdrop: texture_2d<f32>;

@vertex
fn vertex_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let positions = array(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    return vec4(positions[index], 0.0, 1.0);
}

fn straight(color: vec4<f32>) -> vec3<f32> {
    if color.a == 0.0 {
        return vec3(0.0);
    }
    return color.rgb / color.a;
}

fn composite(src: vec4<f32>, dst: vec4<f32>, blended: vec3<f32>) -> vec4<f32> {
    let rgb = src.rgb * (1.0 - dst.a) + dst.rgb * (1.0 - src.a) + src.a * dst.a * blended;
    return vec4(rgb, src.a + dst.a * (1.0 - src.a));
}

@fragment
fn darken(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let src = textureLoad(source, pixel, 0);
    let dst = textureLoad(backdrop, pixel, 0);
    return composite(src, dst, min(straight(src), straight(dst)));
}

@fragment
fn lighten(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(position.xy);
    let src = textureLoad(source, pixel, 0);
    let dst = textureLoad(backdrop, pixel, 0);
    return composite(src, dst, max(straight(src), straight(dst)));
}
