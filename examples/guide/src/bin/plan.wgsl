// Garden Planner's plan (chapter 8): each shape is a quad round its
// bounds, coloured by its distance from the shape's edge, so edges are
// smooth at any zoom.

struct View {
    origin: vec2<f32>, // the world point at the canvas's top-left corner
    zoom: f32,         // logical pixels per centimetre
    scale: f32,        // physical pixels per logical pixel
    size: vec2<f32>,   // the canvas, in physical pixels
    unused: vec2<f32>,
};

@group(0) @binding(0) var<uniform> view: View;

struct Shape {
    @location(0) place: vec4<f32>,  // centre x and y; radius, or half width and height
    @location(1) kind: vec4<f32>,   // 0 for a circle, 1 for a box
    @location(2) colour: vec4<f32>, // linear
};

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) place: vec4<f32>,
    @location(2) @interpolate(flat) kind: vec4<f32>,
    @location(3) @interpolate(flat) colour: vec4<f32>,
};

fn corner(i: u32) -> vec2<f32> {
    let c = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(-1.0, 1.0),
        vec2<f32>(-1.0, 1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
    );
    return c[i];
}

/// Half the shape's width and height.
fn half(s: Shape) -> vec2<f32> {
    if (s.kind.x < 0.5) {
        return vec2<f32>(s.place.z);
    }
    return s.place.zw;
}

@vertex
fn vs(@builtin(vertex_index) index: u32, s: Shape) -> Out {
    // Two pixels more each way, for the smooth edge.
    let pixel = 1.0 / (view.zoom * view.scale);
    let local = corner(index) * (half(s) + vec2<f32>(2.0 * pixel));
    let px = (s.place.xy + local - view.origin) * view.zoom * view.scale;
    var out: Out;
    out.position = vec4<f32>(px.x / view.size.x * 2.0 - 1.0, 1.0 - px.y / view.size.y * 2.0, 0.0, 1.0);
    out.local = local;
    out.place = s.place;
    out.kind = s.kind;
    out.colour = s.colour;
    return out;
}

@fragment
fn fs(v: Out) -> @location(0) vec4<f32> {
    var d: f32;
    if (v.kind.x < 0.5) {
        d = length(v.local) - v.place.z;
    } else {
        let q = abs(v.local) - v.place.zw;
        d = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0);
    }
    // How much of this pixel is inside the shape.
    let pixel = 1.0 / (view.zoom * view.scale);
    let inside = clamp(0.5 - d / pixel, 0.0, 1.0);
    return vec4<f32>(v.colour.rgb, v.colour.a * inside);
}
