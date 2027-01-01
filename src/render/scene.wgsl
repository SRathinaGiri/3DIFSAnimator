struct Light { pos: vec4f, color: vec4f }
struct Scene {
    view_proj: mat4x4f,
    eye: vec4f,
    forward: vec4f,
    // target width, height, line width in pixels, 1 when edges are 3D tubes
    raster: vec4f,
    // ambient, diffuse, specular, shininess
    surface: vec4f,
    // rim, fog density, reference distance, wire gain
    extra: vec4f,
    // tube radius, 1 when edges overlay solid faces, floor height, unused
    wire: vec4f,
    lights: array<Light, 4>,
    // For mirrors and glass: which way is up in the picture and half its height,
    // the background at the bottom and the light around, the background at the
    // top and whether it is see-through.
    up: vec4f,
    below: vec4f,
    above: vec4f,
    // Shadows: how strong, how soft, how dark corners get and how far they reach.
    casts: vec4f,
    // Most rays to each light, rays into corners, which picture of a blurred
    // frame, and 1 when nothing lets light through.
    grain: vec4f,
    // The ground: height, size, 1 when only its shadows are seen or 2 for a stage.
    ground: vec4f,
    ground_color: vec4f,
    // How many lamps and branches of them the trails make.
    trails: vec4f,
}
// accent.w is how far the copy has melted towards the target of its mesh, which
// lies pos.w (or a.w) further on.
// For burst, middle and veer see `Instance` in ifs.rs.
struct Instance { r0: vec4f, r1: vec4f, r2: vec4f, color: vec4f, accent: vec4f, burst: vec4f, middle: vec4f, veer: vec4f, surface: vec4f, left: vec4f }
// normal.w is how much of the accent colour shows here.
struct Vertex { pos: vec4f, normal: vec4f }
struct Edge { a: vec4f, b: vec4f }

@group(0) @binding(0) var<uniform> scene: Scene;
@group(0) @binding(1) var<storage, read> instances: array<Instance>;
@group(0) @binding(2) var<storage, read> vertices: array<Vertex>;
@group(0) @binding(3) var<storage, read> edges: array<Edge>;
@group(0) @binding(4) var<storage, read> order: array<vec2u>;

struct SolidOut {
    @builtin(position) clip: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec4f,
}

fn place(i: Instance, p: vec3f) -> vec3f {
    let h = vec4f(p, 1.0);
    return vec3f(dot(i.r0, h), dot(i.r1, h), dot(i.r2, h));
}

fn mixed3(v: vec3u) -> vec3u {
    let x = v.x + v.y * v.z;
    let y = v.y + v.z * x;
    return vec3u(x, y, v.z + x * y);
}

fn chance(v: vec3u) -> vec3f {
    var w = mixed3(v * 1664525u + 1013904223u);
    w = mixed3(w ^ (w >> vec3u(16u)));
    return vec3f(w >> vec3u(8u)) / 16777216.0;
}

struct Flight { shift: vec3f, scale: f32, axis: vec3f, angle: f32 }

// How a piece of a scattered copy has left its place. Keep like scatter.rs.
fn flight(i: Instance, at: vec3f, piece: u32) -> Flight {
    var f = one_way(i, u32(i.burst.y) & 7u, i.burst.z, i.middle, at, piece);
    if i.veer.x > 0.0 {
        // On its way from one way of flying to another.
        let to = one_way(i, u32(i.veer.x), i.veer.y, vec4f(i.middle.xy, i.veer.zw), at, piece);
        let much = fract(i.veer.x);
        f.shift = mix(f.shift, to.shift, much);
        f.scale = mix(f.scale, to.scale, much);
        f.angle = mix(f.angle, to.angle, much);
    }
    return f;
}

fn one_way(i: Instance, way: u32, wide: f32, middle: vec4f, at: vec3f, piece: u32) -> Flight {
    let code = u32(i.burst.y);
    let h = chance(vec3u(piece, code >> 3u, 1u));
    let g = chance(vec3u(piece, code >> 3u, 2u));
    let u = h * 2.0 - 1.0;
    let origin = at - middle.xyz;
    let wind = vec3f(0.93, 0.28, 0.24);
    var order = h.x;
    if way == 1u { order = 0.5 * h.x + 0.5 * clamp(length(origin) / wide, 0.0, 1.0); }
    if way == 2u { order = 0.3 * h.x + 0.7 * clamp(0.5 - 0.5 * dot(origin, wind) / wide, 0.0, 1.0); }
    if way == 3u { order = 0.3 * h.x + 0.7 * clamp(origin.z / (2.0 * wide), 0.0, 1.0); }
    var t = clamp(i.burst.x * 1.6 - order * 0.6, 0.0, 1.0);
    t = t * t * (3.0 - 2.0 * t);
    let turn = i.burst.w * 6.2831853;
    let often = 1.0 + floor(g.x * 3.0);
    let drift = sin(vec3f(turn * often) + u * 3.0) * wide * 0.05 * t;
    var f: Flight;
    if way == 0u {
        let away = normalize(origin + u * 0.25 * wide + 1e-6);
        f.shift = (away * (0.35 + h.y) + u * 0.3) * wide * t + drift;
    } else if way == 1u {
        let p = origin.xy + u.xy / max(length(u.xy), 1e-3) * wide * 0.4 * t;
        let a = t * (2.5 + 2.5 * h.x) + t * turn * select(1.0, 2.0, g.x > 0.5);
        let q = vec2f(p.x * cos(a) - p.y * sin(a), p.x * sin(a) + p.y * cos(a)) * (1.0 + t * (0.3 + 0.9 * h.y));
        f.shift = vec3f(q - origin.xy, u.z * wide * 0.5 * t) + drift;
    } else if way == 2u {
        let ripple = sin(t * 5.0 + h.z * 6.0) * wide * 0.12 * t;
        f.shift = (wind * (0.5 + 1.6 * h.y) + u * vec3f(0.35, 0.35, 0.45)) * wide * t + vec3f(0.0, ripple, ripple) + drift;
    } else {
        f.shift = vec3f(u.xy * 0.35 * wide * t, h.z * h.z * wide * 0.12 * t - origin.z * t * t);
    }
    f.scale = 1.0 + (middle.w - 1.0) * t;
    f.axis = normalize(g * 2.0 - 1.0 + 1e-4);
    f.angle = t * (2.0 + 6.0 * g.y) + select(t * turn * often, 0.0, way == 3u);
    return f;
}

fn spun(f: Flight, v: vec3f) -> vec3f {
    let c = cos(f.angle);
    return v * c + cross(f.axis, v) * sin(f.angle) + f.axis * dot(f.axis, v) * (1.0 - c);
}

fn solid(i: Instance, index: u32) -> SolidOut {
    var out: SolidOut;
    var v = vertices[index];
    if i.accent.w > 0.0 {
        let to = vertices[index + u32(v.pos.w)];
        v.pos = mix(v.pos, to.pos, i.accent.w);
        v.normal = mix(v.normal, to.normal, i.accent.w);
    }
    out.world = place(i, v.pos.xyz);
    // Cofactor matrix: correct for non-uniform scale and mirrored copies alike.
    let c0 = cross(i.r1.xyz, i.r2.xyz);
    let c1 = cross(i.r2.xyz, i.r0.xyz);
    let c2 = cross(i.r0.xyz, i.r1.xyz);
    let n = vec3f(dot(c0, v.normal.xyz), dot(c1, v.normal.xyz), dot(c2, v.normal.xyz));
    // Normalising by the largest part first keeps tiny copies from underflowing.
    let m = max(max(abs(n.x), abs(n.y)), max(abs(n.z), 1e-37));
    out.normal = normalize(n / m);
    if i.burst.x > 0.0 {
        let first = index - index % 3u;
        var middle = vec3f(0.0);
        for (var k = 0u; k < 3u; k++) {
            let w = vertices[first + k].pos;
            var p = w.xyz;
            if i.accent.w > 0.0 { p = mix(p, vertices[first + k + u32(w.w)].pos.xyz, i.accent.w); }
            middle += place(i, p) / 3.0;
        }
        let f = flight(i, middle, index / 3u);
        out.world = middle + f.shift + spun(f, out.world - middle) * f.scale;
        out.normal = spun(f, out.normal);
    }
    out.clip = scene.view_proj * vec4f(out.world, 1.0);
    out.color = vec4f(mix(i.color.rgb, i.accent.rgb, v.normal.w), i.color.a);
    return out;
}

@vertex fn vs_solid(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> SolidOut {
    return solid(instances[i], v);
}

@vertex fn vs_sorted(@builtin(vertex_index) v: u32) -> SolidOut {
    let o = order[v / 3u];
    return solid(instances[o.x], o.y * 3u + v % 3u);
}

fn fogged(color: vec3f, alpha: f32, world: vec3f) -> vec4f {
    let depth = dot(world - scene.eye.xyz, scene.forward.xyz);
    let keep = exp(-scene.extra.y * max(depth / scene.extra.z - 0.55, 0.0) * 3.0);
    let a = alpha * keep;
    return vec4f(clamp(color, vec3f(0.0), vec3f(1.0)) * a, a);
}

// How much of each light, and of the light from everywhere, gets here. See `shade`.
var<private> reached: array<vec3f, 4> = array<vec3f, 4>(vec3f(1.0), vec3f(1.0), vec3f(1.0), vec3f(1.0));
var<private> open: f32 = 1.0;
// The light of trails.
var<private> trailed: vec3f = vec3f(0.0);

// The light a surface sends towards the viewer.
fn lit(own: vec3f, n: vec3f, view: vec3f, world: vec3f) -> vec3f {
    var color = own * scene.surface.x * open + own * trailed;
    for (var i = 0; i < 4; i++) {
        let l = scene.lights[i];
        let to = l.pos.xyz - world;
        let d2 = dot(to, to);
        let dir = to / max(sqrt(d2), 1e-6);
        let falloff = l.pos.w / (1.0 + 0.03 * d2);
        let light = l.color.rgb * reached[i];
        color += own * light * scene.surface.y * max(dot(n, dir), 0.0) * falloff;
        let h = normalize(dir + view);
        color += light * scene.surface.z * pow(max(dot(n, h), 0.0), scene.surface.w) * falloff * 4.0;
    }
    let edge = pow(1.0 - max(dot(n, view), 0.0), 3.0);
    return color + (own * 0.6 + 0.4) * edge * scene.extra.x;
}

@fragment fn fs_solid(in: SolidOut) -> @location(0) vec4f {
    let view = normalize(scene.eye.xyz - in.world);
    var n = normalize(in.normal);
    if dot(n, view) < 0.0 { n = -n; }
    let color = lit(in.color.rgb, n, view, in.world);
    return fogged(color, in.color.a, in.world);
}

// For finding out what is in front.
@fragment fn fs_nothing() -> @location(0) vec4f { return vec4f(0.0); }

struct EdgeOut {
    @builtin(position) clip: vec4f,
    @location(0) world: vec3f,
    @location(1) @interpolate(flat) color: vec4f,
    @location(2) across: f32,
    @location(3) side: vec3f,
}

const NEAR: f32 = 0.01;

fn segment(p0: vec3f, p1: vec3f, corner: u32, width_px: f32, radius: f32) -> EdgeOut {
    var out: EdgeOut;
    let end = f32(corner == 1u || corner == 2u || corner == 4u);
    let across = select(-1.0, 1.0, corner == 2u || corner == 4u || corner == 5u);
    out.across = across;
    var a = p0;
    var b = p1;
    let da = dot(a - scene.eye.xyz, scene.forward.xyz);
    let db = dot(b - scene.eye.xyz, scene.forward.xyz);
    let near = NEAR * 1.5;
    if da < near && db < near {
        out.clip = vec4f(0.0, 0.0, 0.0, -1.0);
        return out;
    }
    if da < near { a = mix(b, a, (db - near) / (db - da)); }
    if db < near { b = mix(a, b, (da - near) / (da - db)); }

    let length = max(distance(a, b), 1e-12);
    let dir = (b - a) / length;
    var p = mix(a, b, end);
    let side = cross(dir, normalize(p - scene.eye.xyz));
    out.side = side / max(length3(side), 1e-6);
    if radius > 0.0 {
        // Never thinner than about a pixel, or distant tubes would shimmer.
        let depth = max(dot(p - scene.eye.xyz, scene.forward.xyz), near);
        let r = max(radius, depth * scene.forward.w * 0.6);
        p += out.side * across * r + dir * (end * 2.0 - 1.0) * r * 0.6;
        out.clip = scene.view_proj * vec4f(p, 1.0);
    } else {
        let ca = scene.view_proj * vec4f(a, 1.0);
        let cb = scene.view_proj * vec4f(b, 1.0);
        let sa = ca.xy / ca.w * scene.raster.xy;
        let sb = cb.xy / cb.w * scene.raster.xy;
        let d = sb - sa;
        let t = d / max(length2(d), 1e-6);
        out.clip = mix(ca, cb, end);
        let offset = (vec2f(-t.y, t.x) * across + t * (end * 2.0 - 1.0) * 0.5) * width_px;
        out.clip += vec4f(offset / scene.raster.xy * out.clip.w, 0.0, 0.0);
    }
    out.world = p;
    return out;
}

fn length2(v: vec2f) -> f32 { return sqrt(dot(v, v)); }
fn length3(v: vec3f) -> f32 { return sqrt(dot(v, v)); }

@vertex fn vs_edge(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> EdgeOut {
    var e = edges[v / 6u];
    let inst = instances[i];
    let melted = inst.accent.w;
    if melted > 0.0 {
        let to = edges[v / 6u + u32(e.a.w)];
        e.a = mix(e.a, to.a, melted);
        e.b = mix(e.b, to.b, melted);
    }
    let size = sqrt((dot(inst.r0.xyz, inst.r0.xyz) + dot(inst.r1.xyz, inst.r1.xyz) + dot(inst.r2.xyz, inst.r2.xyz)) / 3.0);
    let radius = scene.wire.x * size * scene.raster.w;
    var a = place(inst, e.a.xyz);
    var b = place(inst, e.b.xyz);
    if inst.burst.x > 0.0 {
        let middle = (a + b) * 0.5;
        let f = flight(inst, middle, v / 6u + 5000011u);
        a = middle + f.shift + spun(f, a - middle) * f.scale;
        b = middle + f.shift + spun(f, b - middle) * f.scale;
    }
    var out = segment(a, b, v % 6u, scene.raster.z, radius);
    out.color = inst.color;
    // The lines of the two shapes differ, so they fade into each other.
    out.color.a *= 1.0 - 0.5 * smoothstep(0.6, 1.0, melted);
    // Reverse Z: nearer is larger. Lift overlay edges off their own faces.
    out.clip.z *= 1.0 + 0.004 * scene.wire.y;
    return out;
}

@fragment fn fs_edge(in: EdgeOut) -> @location(0) vec4f {
    if scene.wire.y > 0.5 && scene.raster.w < 0.5 {
        return fogged(in.color.rgb * 0.12, in.color.a, in.world);
    }
    // Brighten as far as the hue allows, so the picked colour is the colour seen.
    let peak = max(max(in.color.r, max(in.color.g, in.color.b)), 0.001);
    var color = in.color.rgb * min(scene.extra.w, 1.0 / peak);
    if scene.raster.w > 0.5 {
        let u = clamp(in.across, -1.0, 1.0);
        let view = normalize(scene.eye.xyz - in.world);
        let n = normalize(in.side * u + view * sqrt(max(1.0 - u * u, 0.0)));
        color *= 0.25 + 0.75 * max(dot(n, view), 0.0);
        for (var i = 0; i < 4; i++) {
            let l = scene.lights[i];
            let to = l.pos.xyz - in.world;
            let h = normalize(normalize(to) + view);
            color += l.color.rgb * scene.surface.z * pow(max(dot(n, h), 0.0), scene.surface.w)
                * l.pos.w * 4.0 / (1.0 + 0.03 * dot(to, to));
        }
    }
    return fogged(color, in.color.a, in.world);
}

@vertex fn vs_floor(@builtin(vertex_index) v: u32) -> EdgeOut {
    let line = v / 6u;
    let o = f32(line / 2u) - 4.0;
    var a = vec3f(-4.0, o, scene.wire.z);
    var b = vec3f(4.0, o, scene.wire.z);
    if line % 2u == 1u { a = a.yxz; b = b.yxz; }
    var out = segment(a, b, v % 6u, max(1.0, scene.raster.y / 900.0), 0.0);
    out.color = vec4f(72.0, 80.0, 92.0, 140.0) / 255.0;
    return out;
}

@fragment fn fs_floor(in: EdgeOut) -> @location(0) vec4f {
    return fogged(in.color.rgb, in.color.a, in.world);
}
