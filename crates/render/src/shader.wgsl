// Draws boxes, shadows and glyphs as instanced rectangles. Boxes and shadows are signed
// distance fields, so corners and edges are smooth at any size. Output is premultiplied.

struct Globals {
    viewport: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var mask_atlas: texture_2d<f32>;
@group(0) @binding(2) var color_atlas: texture_2d<f32>;
@group(0) @binding(3) var atlas_sampler: sampler;
@group(1) @binding(0) var image_texture: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;

struct InstanceIn {
    @builtin(vertex_index) corner: u32,
    @location(0) area: vec4<f32>,
    @location(1) shape: vec4<f32>,
    @location(2) radii: vec4<f32>,
    @location(3) color: vec4<f32>,
    @location(4) border_color: vec4<f32>,
    @location(5) uv: vec4<f32>,
    @location(6) clip: vec4<f32>,
    @location(7) params: vec4<f32>,
};

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) pixel: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) shape: vec4<f32>,
    @location(3) @interpolate(flat) radii: vec4<f32>,
    @location(4) @interpolate(flat) color: vec4<f32>,
    @location(5) @interpolate(flat) border_color: vec4<f32>,
    @location(6) @interpolate(flat) clip: vec4<f32>,
    @location(7) @interpolate(flat) params: vec4<f32>,
};

@vertex
fn vs_main(in: InstanceIn) -> VsOut {
    // Two triangles: top-left, top-right, bottom-left, then top-right, bottom-right, bottom-left.
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 1.0),
    );
    let corner = corners[in.corner];
    let pixel = in.area.xy + corner * in.area.zw;
    var out: VsOut;
    out.position = vec4<f32>(
        pixel.x / globals.viewport.x * 2.0 - 1.0,
        1.0 - pixel.y / globals.viewport.y * 2.0,
        0.0,
        1.0,
    );
    out.pixel = pixel;
    out.uv = mix(in.uv.xy, in.uv.zw, corner);
    out.shape = in.shape;
    out.radii = in.radii;
    out.color = in.color;
    out.border_color = in.border_color;
    out.clip = in.clip;
    out.params = in.params;
    return out;
}

// Signed distance from `p` (relative to the box center, y down) to a box with half size
// `half` and corner radii (top left, top right, bottom right, bottom left).
fn rounded_box_distance(p: vec2<f32>, half: vec2<f32>, radii: vec4<f32>) -> f32 {
    let top = select(radii.x, radii.y, p.x > 0.0);
    let bottom = select(radii.w, radii.z, p.x > 0.0);
    let radius = select(top, bottom, p.y > 0.0);
    let q = abs(p) - half + vec2<f32>(radius);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - radius;
}

// Abramowitz and Stegun approximation, accurate to about 1e-7.
fn erf(x: f32) -> f32 {
    let a = abs(x);
    let t = 1.0 / (1.0 + 0.3275911 * a);
    let poly = ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496736) * t
        + 0.254829592) * t;
    return sign(x) * (1.0 - poly * exp(-a * a));
}

fn segment_distance(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let along = b - a;
    let t = clamp(dot(p - a, along) / max(dot(along, along), 0.0001), 0.0, 1.0);
    return length(p - a - along * t);
}

fn premultiply(color: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(color.rgb * color.a, color.a);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    // Premultiplied, so the opacity scales every channel.
    return shade(in) * in.params.w;
}

fn shade(in: VsOut) -> vec4<f32> {
    let p = in.pixel;
    if (p.x < in.clip.x || p.y < in.clip.y || p.x >= in.clip.z || p.y >= in.clip.w) {
        discard;
    }
    // Explicit level sampling has no uniform control flow requirement.
    let coverage = textureSampleLevel(mask_atlas, atlas_sampler, in.uv, 0.0).r;
    let texel = textureSampleLevel(color_atlas, atlas_sampler, in.uv, 0.0);
    // Premultiplied, and sampled at the level the instance picked.
    let image = textureSampleLevel(image_texture, image_sampler, in.uv, in.params.z);
    let kind = in.params.x;

    if (kind > 5.5) {
        // A translucent surface: the blurred copy of what is behind, with the tint over
        // it, in the box's shape.
        let half_size = in.shape.zw * 0.5;
        let edge = rounded_box_distance(p - (in.shape.xy + half_size), half_size, in.radii);
        let behind = textureSampleLevel(image_texture, image_sampler, in.uv, 0.0);
        let surface = premultiply(in.color) + behind * (1.0 - in.color.a);
        return surface * clamp(0.5 - edge, 0.0, 1.0);
    }

    if (kind > 4.5) {
        // An image, with the box's rounded corners and tint. Past its edges, nothing.
        let half_size = in.shape.zw * 0.5;
        let edge = rounded_box_distance(p - (in.shape.xy + half_size), half_size, in.radii);
        return image * premultiply(in.color) * clamp(0.5 - edge, 0.0, 1.0);
    }

    if (kind > 3.5) {
        // Stroke: the nearer of two capsules, so the joint is not blended twice.
        let first = segment_distance(p, in.shape.xy, in.shape.zw);
        let second = segment_distance(p, in.shape.zw, in.radii.xy);
        let alpha = clamp(0.5 - (min(first, second) - in.params.y * 0.5), 0.0, 1.0);
        return premultiply(in.color) * alpha;
    }
    if (kind > 2.5) {
        // Color glyph: drawn as is.
        return premultiply(texel);
    }
    if (kind > 1.5) {
        // Mask glyph: the atlas gives coverage, the instance gives the color.
        return premultiply(vec4<f32>(in.color.rgb, in.color.a * coverage));
    }

    let half = in.shape.zw * 0.5;
    let distance = rounded_box_distance(p - (in.shape.xy + half), half, in.radii);

    if (kind > 0.5) {
        // Shadow: a Gaussian-blurred box, exact along straight edges.
        let sigma = max(in.params.z, 0.0001);
        var alpha = 0.5 * (1.0 - erf(distance / (sigma * 1.41421356)));
        if (in.params.y > 0.5) {
            // Hollow: nothing under the box casting it.
            let own_half = in.border_color.zw * 0.5;
            let own = rounded_box_distance(
                p - (in.border_color.xy + own_half), own_half, in.radii);
            alpha *= clamp(0.5 + own, 0.0, 1.0);
        }
        return premultiply(in.color) * alpha;
    }

    // Box: the outer edge is antialiased over one pixel; the border fills the band between
    // the outer edge and the edge moved inward by the border width.
    let outer = clamp(0.5 - distance, 0.0, 1.0);
    let inner = clamp(0.5 - (distance + in.params.y), 0.0, 1.0);
    return premultiply(in.color) * inner + premultiply(in.border_color) * (outer - inner);
}
