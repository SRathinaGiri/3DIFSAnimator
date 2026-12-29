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
}
struct Instance { r0: vec4f, r1: vec4f, r2: vec4f, color: vec4f, accent: vec4f }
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

fn solid(i: Instance, v: Vertex) -> SolidOut {
    var out: SolidOut;
    out.world = place(i, v.pos.xyz);
    out.clip = scene.view_proj * vec4f(out.world, 1.0);
    // Cofactor matrix: correct for non-uniform scale and mirrored copies alike.
    let c0 = cross(i.r1.xyz, i.r2.xyz);
    let c1 = cross(i.r2.xyz, i.r0.xyz);
    let c2 = cross(i.r0.xyz, i.r1.xyz);
    let n = vec3f(dot(c0, v.normal.xyz), dot(c1, v.normal.xyz), dot(c2, v.normal.xyz));
    // Normalising by the largest part first keeps tiny copies from underflowing.
    let m = max(max(abs(n.x), abs(n.y)), max(abs(n.z), 1e-37));
    out.normal = normalize(n / m);
    out.color = vec4f(mix(i.color.rgb, i.accent.rgb, v.normal.w), i.color.a);
    return out;
}

@vertex fn vs_solid(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> SolidOut {
    return solid(instances[i], vertices[v]);
}

@vertex fn vs_sorted(@builtin(vertex_index) v: u32) -> SolidOut {
    let o = order[v / 3u];
    return solid(instances[o.x], vertices[o.y * 3u + v % 3u]);
}

fn fogged(color: vec3f, alpha: f32, world: vec3f) -> vec4f {
    let depth = dot(world - scene.eye.xyz, scene.forward.xyz);
    let keep = exp(-scene.extra.y * max(depth / scene.extra.z - 0.55, 0.0) * 3.0);
    let a = alpha * keep;
    return vec4f(clamp(color, vec3f(0.0), vec3f(1.0)) * a, a);
}

@fragment fn fs_solid(in: SolidOut) -> @location(0) vec4f {
    let view = normalize(scene.eye.xyz - in.world);
    var n = normalize(in.normal);
    if dot(n, view) < 0.0 { n = -n; }
    var color = in.color.rgb * scene.surface.x;
    for (var i = 0; i < 4; i++) {
        let l = scene.lights[i];
        let to = l.pos.xyz - in.world;
        let d2 = dot(to, to);
        let dir = to / max(sqrt(d2), 1e-6);
        let falloff = l.pos.w / (1.0 + 0.03 * d2);
        color += in.color.rgb * l.color.rgb * scene.surface.y * max(dot(n, dir), 0.0) * falloff;
        let h = normalize(dir + view);
        color += l.color.rgb * scene.surface.z * pow(max(dot(n, h), 0.0), scene.surface.w) * falloff * 4.0;
    }
    let edge = pow(1.0 - max(dot(n, view), 0.0), 3.0);
    color += (in.color.rgb * 0.6 + 0.4) * edge * scene.extra.x;
    return fogged(color, in.color.a, in.world);
}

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
    let e = edges[v / 6u];
    let inst = instances[i];
    let size = sqrt((dot(inst.r0.xyz, inst.r0.xyz) + dot(inst.r1.xyz, inst.r1.xyz) + dot(inst.r2.xyz, inst.r2.xyz)) / 3.0);
    let radius = scene.wire.x * size * scene.raster.w;
    var out = segment(place(inst, e.a.xyz), place(inst, e.b.xyz), v % 6u, scene.raster.z, radius);
    out.color = inst.color;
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
