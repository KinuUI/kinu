struct BlurParameters {
    bounds: vec4<f32>,
    clip: vec4<f32>,
    radii: vec4<f32>,
    radius: vec4<f32>,
};

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var<uniform> parameters: BlurParameters;

@vertex
fn vertex_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let positions = array(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    return vec4(positions[index], 0.0, 1.0);
}

fn gaussian(pixel: vec2<i32>, direction: vec2<i32>) -> vec4<f32> {
    let sigma = max(parameters.radius.x, 1.0);
    let stride = max(1.0, ceil(sigma * 3.0 / 24.0));
    let limit = i32(ceil(sigma * 3.0 / stride));
    let upper = vec2<i32>(textureDimensions(source)) - vec2(1);
    var color = vec4<f32>(0.0);
    var sum = 0.0;
    for (var i = -limit; i <= limit; i += 1) {
        let offset = f32(i) * stride;
        let weight = exp(-0.5 * (offset / sigma) * (offset / sigma));
        color += textureLoad(source, clamp(pixel + direction * i32(offset), vec2(0), upper), 0) * weight;
        sum += weight;
    }
    return color / sum;
}

@fragment
fn blur_horizontal(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    return gaussian(vec2<i32>(position.xy), vec2(1, 0));
}

@fragment
fn blur_vertical(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    return gaussian(vec2<i32>(position.xy), vec2(0, 1));
}

@fragment
fn apply_blur(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = position.xy;
    let center = (parameters.bounds.xy + parameters.bounds.zw) * 0.5;
    let half_size = (parameters.bounds.zw - parameters.bounds.xy) * 0.5;
    let right = pixel.x > center.x;
    let bottom = pixel.y > center.y;
    let radius = min(select(select(parameters.radii.x, parameters.radii.y, right),
                            select(parameters.radii.z, parameters.radii.w, right), bottom),
                     min(half_size.x, half_size.y));
    let offset = abs(pixel - center) - half_size + vec2(radius);
    let distance = length(max(offset, vec2(0.0))) + min(max(offset.x, offset.y), 0.0) - radius;
    if distance > 0.0 || any(pixel < parameters.clip.xy) || any(pixel >= parameters.clip.zw) {
        discard;
    }
    return textureLoad(source, vec2<i32>(pixel), 0);
}

@fragment
fn copy_texture(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    return textureLoad(source, vec2<i32>(position.xy), 0);
}
