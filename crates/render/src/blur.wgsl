// Shrinks, blurs and copies parts of the frame, one pass at a time. Colors are
// premultiplied and stay so.

struct Pass {
    source_origin: vec2<f32>,
    step: f32,
    sigma: f32,
    direction: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> pass_values: Pass;
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var source_sampler: sampler;

@vertex
fn vs_main(@builtin(vertex_index) corner: u32) -> @builtin(position) vec4<f32> {
    // One triangle that covers the whole target.
    var corners = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    return vec4<f32>(corners[corner], 0.0, 1.0);
}

// The source at a position in its pixels, repeating its edges past them.
fn read(position: vec2<f32>) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(source));
    return textureSampleLevel(source, source_sampler, position / size, 0.0);
}

@fragment
fn fs_main(@builtin(position) target_position: vec4<f32>) -> @location(0) vec4<f32> {
    let step = pass_values.step;
    let center = pass_values.source_origin + target_position.xy * step;
    if (pass_values.sigma > 0.0) {
        let reach = i32(ceil(pass_values.sigma * 2.5));
        var total = vec4<f32>(0.0);
        var weights = 0.0;
        for (var i = -reach; i <= reach; i++) {
            let x = f32(i) / pass_values.sigma;
            let weight = exp(-0.5 * x * x);
            total += read(center + pass_values.direction * f32(i)) * weight;
            weights += weight;
        }
        return total / weights;
    }
    if (step < 1.5) {
        return read(center);
    }
    // The average of the source pixels this one covers: each sample, between four of
    // them, averages those.
    let taps = i32(step / 2.0);
    var total = vec4<f32>(0.0);
    let corner = center - vec2<f32>(step * 0.5);
    for (var y = 0; y < taps; y++) {
        for (var x = 0; x < taps; x++) {
            total += read(corner + vec2<f32>(f32(x), f32(y)) * 2.0 + vec2<f32>(1.0));
        }
    }
    return total / f32(taps * taps);
}
