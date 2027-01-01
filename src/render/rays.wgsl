// Mirrors, glass and shadows. Follows light through the scene, one straight line
// after another. Comes after scene.wgsl.

struct Node { low: vec3f, a: u32, high: vec3f, b: u32 }
// A copy as rays see it. i0 to i2 lead from the scene into the space of its
// mesh. info: its boxes, its number, the way to the boxes of the shape it melts
// into, if any.
struct Traced { i0: vec4f, i1: vec4f, i2: vec4f, info: vec4u }

@group(0) @binding(5) var<storage, read> copies: array<Node>;
@group(0) @binding(6) var<storage, read> meshes: array<Node>;
@group(0) @binding(7) var<storage, read> traced: array<Traced>;
@group(0) @binding(8) var<storage, read> triangles: array<u32>;
// Lamps of glowing trails. See glow.rs.
struct Glow { middle: vec3f, wide: f32, light: vec3f, soft: f32, next: vec4u }
@group(0) @binding(9) var<storage, read> glows: array<Glow>;

const FAR: f32 = 1e30;

struct Hit { t: f32, copy: u32, triangle: u32, u: f32, v: f32 }

fn inverse_of(d: vec3f) -> vec3f {
    let tiny = 1e-20;
    return 1.0 / select(d, vec3f(tiny), abs(d) < vec3f(tiny));
}

fn into_box(low: vec3f, high: vec3f, o: vec3f, inv: vec3f, most: f32) -> f32 {
    let a = (low - o) * inv;
    let b = (high - o) * inv;
    let n = min(a, b);
    let f = max(a, b);
    let near = max(max(n.x, n.y), max(n.z, 0.0));
    let far = min(min(f.x, f.y), min(f.z, most));
    return select(FAR, near, near <= far * 1.000001);
}

fn corner(index: u32, melted: f32) -> vec3f {
    let v = vertices[index].pos;
    if melted > 0.0 { return mix(v.xyz, vertices[index + u32(v.w)].pos.xyz, melted); }
    return v.xyz;
}

fn mesh_box(at: u32, shift: u32, melted: f32, o: vec3f, inv: vec3f, most: f32) -> f32 {
    let n = meshes[at];
    if shift > 0u {
        let m = meshes[at + shift];
        return into_box(mix(n.low, m.low, melted), mix(n.high, m.high, melted), o, inv, most);
    }
    return into_box(n.low, n.high, o, inv, most);
}

// While counting, every way into and out of glass matters, not just the first.
var<private> counting: bool = false;
var<private> count: i32 = 0;
// For a shadow anything in the way will do, not just the first.
var<private> anything: bool = false;
// And trails that give light are in nobody's way.
var<private> shading: bool = false;

fn box_at(inside: bool, at: u32, shift: u32, melted: f32, o: vec3f, inv: vec3f, most: f32) -> f32 {
    if inside { return mesh_box(at, shift, melted, o, inv, most); }
    return into_box(copies[at].low, copies[at].high, o, inv, most);
}

// The first thing a line meets. One loop goes through the boxes of all copies
// and, on reaching one, through those of its mesh. That it is a single loop
// matters: DirectX takes minutes to prepare the same in nested ones.
fn nearest(o: vec3f, d: vec3f, most: f32) -> Hit {
    var hit = Hit(most, 0u, 0u, 0.0, 0.0);
    // The line, and later what it is in the space of a mesh.
    let straight = inverse_of(d);
    var p = o;
    var q = d;
    var inv = straight;
    var melted = 0.0;
    var shift = 0u;
    var number = 0u;
    var inside = false;
    // The part of the stack below this belongs to the copies.
    var floor = 0;
    var stack: array<u32, 96>;
    var size = 0;
    var at = 0u;
    var tri = 0u;
    var end = 0u;
    // Skip what lies behind the best so far.
    var check = true;
    loop {
        if tri < end {
            let triangle = triangles[tri];
            tri++;
            let a = corner(triangle * 3u, melted);
            let e = corner(triangle * 3u + 1u, melted) - a;
            let f = corner(triangle * 3u + 2u, melted) - a;
            let s = cross(q, f);
            let det = dot(e, s);
            let w = p - a;
            let u = dot(w, s) / det;
            let r = cross(w, e);
            let v = dot(q, r) / det;
            let t = dot(f, r) / det;
            if det != 0.0 && u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0 && t < hit.t {
                if counting {
                    let g = cross(e, f);
                    count -= i32(sign(dot(g, q)) * sign(dot(g, vertices[triangle * 3u].normal.xyz)));
                } else {
                    hit = Hit(t, number, triangle, u, v);
                    if anything { break; }
                }
            }
            if tri < end { continue; }
        } else if !check || box_at(inside, at, shift, melted, p, inv, hit.t) < FAR {
            check = false;
            var n: Node;
            if inside { n = meshes[at]; } else { n = copies[at]; }
            if n.b == 0u {
                var near = at + 1u;
                var far = n.a;
                var a = box_at(inside, near, shift, melted, p, inv, hit.t);
                var b = box_at(inside, far, shift, melted, p, inv, hit.t);
                if b < a {
                    let s = near; near = far; far = s;
                    let r = a; a = b; b = r;
                }
                if a < FAR {
                    if b < FAR && size < floor + 48 { stack[size] = far; size++; }
                    at = near;
                    continue;
                }
            } else if inside {
                tri = n.a;
                end = n.a + n.b;
                continue;
            } else {
                let c = traced[n.a];
                if !(shading && c.info.w == 1u) && !(counting && instances[c.info.y].surface.x < 4.0) {
                    number = n.a;
                    let h = vec4f(o, 1.0);
                    p = vec3f(dot(c.i0, h), dot(c.i1, h), dot(c.i2, h));
                    q = vec3f(dot(c.i0.xyz, d), dot(c.i1.xyz, d), dot(c.i2.xyz, d));
                    inv = inverse_of(q);
                    melted = instances[c.info.y].accent.w;
                    shift = select(0u, c.info.z, melted > 0.0);
                    inside = true;
                    floor = size;
                    at = c.info.x;
                    check = true;
                    continue;
                }
            }
        }
        if inside && size == floor {
            inside = false;
            floor = 0;
            p = o;
            inv = straight;
        }
        if size == 0 { break; }
        size--;
        at = stack[size];
        check = !inside;
    }
    return hit;
}

// How many more glass bodies a line is in after a place than before. Faces of
// neighbours may lie in one and the same place, so they are taken together.
fn entered(at: vec3f, d: vec3f, gap: f32) -> i32 {
    counting = true;
    count = 0;
    let none = nearest(at - d * gap, d, 2.0 * gap);
    counting = false;
    return count;
}

// What there is where nothing is: the background, the lights, and a studio
// around it that only mirrors and glass can see.
fn surroundings(o: vec3f, d: vec3f) -> vec3f {
    var c = vec3f(0.0);
    for (var i = 0; i < 4; i++) {
        let l = scene.lights[i];
        let near = dot(d, normalize(l.pos.xyz - o + 1e-6));
        c += l.color.rgb * l.pos.w * (smoothstep(0.975, 0.99, near) * 1.2 + 0.25 * pow(max(near, 0.0), 24.0)) * scene.surface.y * 0.7;
    }
    let turn = atan2(d.y, d.x);
    let upright = smoothstep(-0.35, -0.2, d.z) * (1.0 - smoothstep(0.6, 0.75, d.z));
    let strip = smoothstep(0.955, 0.975, cos(turn - 0.9)) + 0.6 * smoothstep(0.93, 0.95, cos(turn - 3.6));
    let above = smoothstep(0.72, 0.86, d.z);
    let studio = vec3f(0.95, 0.98, 1.0) * strip * upright + vec3f(1.0, 0.97, 0.92) * above * 0.9 + vec3f(0.30, 0.32, 0.37) * (0.6 + 0.4 * d.z);
    c += studio * scene.below.w;
    // Straight ahead the picture has its background, so there is none here.
    let ahead = dot(d, scene.forward.xyz);
    return c * (1.0 - smoothstep(0.55, 0.9, ahead));
}

fn background(d: vec3f) -> vec3f {
    let y = dot(d, scene.up.xyz) / max(dot(d, scene.forward.xyz), 0.05) / scene.up.w;
    return mix(scene.above.rgb, scene.below.rgb, clamp(0.5 - 0.5 * y, 0.0, 1.0));
}

// What clear glass gives back when looked at straight.
fn least(bend: f32) -> f32 {
    let r = (bend - 1.0) / (bend + 1.0);
    return r * r;
}

fn schlick(cosine: f32, low: f32) -> f32 {
    return low + (1.0 - low) * min(low * 1000.0, 1.0) * pow(clamp(1.0 - cosine, 0.0, 1.0), 5.0);
}

// The colour a surface gives to light that touches it.
fn dye(color: vec3f, much: f32) -> vec3f {
    let c = min(color, vec3f(1.0));
    return mix(vec3f(1.0), c / max(max(c.r, max(c.g, c.b)), 0.05), much);
}

fn away_from(world: vec3f) -> f32 {
    return 2e-5 * (length(world - scene.eye.xyz) + length(world) + 0.05 * scene.extra.z);
}

// How much light of each colour comes through along a line. `struck` is how far
// away the last thing in its way was.
var<private> struck: f32 = 0.0;

fn let_through(from_o: vec3f, d: vec3f, most: f32) -> vec3f {
    var o = from_o;
    var gone = 0.0;
    var left = vec3f(1.0);
    struck = most;
    anything = scene.grain.w > 0.5;
    shading = true;
    for (var i = 0; i < 10; i++) {
        let hit = nearest(o, d, most - gone);
        if hit.t >= most - gone { break; }
        struck = gone + hit.t;
        if anything { left = vec3f(0.0); break; }
        let c = traced[hit.copy];
        let it = instances[c.info.y];
        let kind = floor(it.surface.x * 0.5);
        if kind < 0.5 {
            let a = min(it.color.a, 1.0);
            left *= (1.0 - a) * mix(vec3f(1.0), min(it.color.rgb, vec3f(1.0)), a);
        } else if kind < 1.5 {
            left *= 1.0 - it.left.x;
        } else {
            // Glass gathers light in its middle and leaves its rim dark.
            let a = corner(hit.triangle * 3u, it.accent.w);
            let g = cross(corner(hit.triangle * 3u + 1u, it.accent.w) - a, corner(hit.triangle * 3u + 2u, it.accent.w) - a);
            let n = normalize(c.i0.xyz * g.x + c.i1.xyz * g.y + c.i2.xyz * g.z);
            let much = it.surface.x - 2.0 * kind;
            left *= mix(vec3f(1.0), mix(vec3f(1.0), dye(it.color.rgb, it.surface.y), 0.6) * (0.2 + 0.8 * abs(dot(n, d))) * (0.4 + 0.6 * much), it.left.x);
        }
        if max(left.r, max(left.g, left.b)) < 0.02 { left = vec3f(0.0); break; }
        let on = hit.t + away_from(o + d * hit.t);
        o += d * on;
        gone += on;
    }
    anything = false;
    shading = false;
    return left;
}

// What a trail that gives light looks like itself, however dark it is around it.
fn shining(color: vec3f, by_lamps: vec3f, surface: f32) -> vec3f {
    if surface >= 0.0 { return by_lamps; }
    return max(by_lamps, color / max(max(color.r, max(color.g, color.b)), 1.0) * -surface);
}

// Some of the lamps in trails, picked by how much they give, to see what is in
// their way.
var<private> picked: array<vec3f, 3>;

fn glow_on(world: vec3f, n: vec3f, at: vec2f) {
    trailed = vec3f(0.0);
    let most = u32(scene.trails.x);
    var i = 0u;
    var sum = 0.0;
    let seed = vec3u(vec2u(abs(at) * 4.0), u32(scene.grain.z) + 7u);
    while i < most {
        let g = glows[i];
        let to = g.middle - world;
        let d2 = dot(to, to);
        if g.wide * g.wide >= 0.1 * d2 && g.wide > 0.0 {
            i++;
            continue;
        }
        let far = d2 + g.soft;
        let got = g.light * max(dot(n, to), 0.0) / (sqrt(far) * far);
        trailed += got;
        if scene.casts.x > 0.0 {
            let w = got.r + got.g + got.b;
            sum += w;
            let luck = chance(seed + vec3u(0u, 0u, i * 64u)) * sum;
            for (var k = 0; k < 3; k++) {
                if luck[k] < w { picked[k] = g.middle; }
            }
        }
        i = g.next.x;
    }
}

// Find out which lights reach a place, for `lit`. `lift` clears the bulge that a
// smoothed surface has over its flat faces.
fn shade(world: vec3f, n: vec3f, flat_n: vec3f, lift: f32, rays: i32, corners: i32, at: vec2f) {
    if scene.trails.x > 0.0 { glow_on(world, n, at); }
    if scene.casts.x <= 0.0 { return; }
    all_shades(world, n, flat_n, lift, rays, corners, at);
}

fn all_shades(world: vec3f, n: vec3f, flat_n: vec3f, lift: f32, rays: i32, corners: i32, at: vec2f) {
    let o = world + flat_n * away_from(world) + n * lift;
    // Every pixel looks at other parts of a lamp, in a pattern without clumps.
    let p = at + 5.588238 * (scene.grain.z % 64.0);
    let luck = fract(52.9829189 * fract(dot(p, vec2f(0.06711056, 0.00583715))));
    let side = normalize(select(cross(n, vec3f(0.0, 0.0, 1.0)), vec3f(1.0, 0.0, 0.0), abs(n.z) > 0.99));
    let up = cross(side, n);
    var i = 0;
    var k = 0;
    var sum = vec3f(0.0);
    let sure = max(rays / 3, 2);
    loop {
        if i > 5 || (i == 5 && trailed.r + trailed.g + trailed.b < 0.003) { break; }
        var dir: vec3f;
        var most: f32;
        let turn = (luck + f32(i) * 0.37) * 6.2831853 + f32(k) * 2.3999632;
        if i < 4 {
            let l = scene.lights[i];
            let to = l.pos.xyz - o;
            if l.pos.w < 0.5 || dot(to, n) <= 0.0 {
                reached[i] = vec3f(0.0);
                i++;
                continue;
            }
            most = length(to);
            let a = normalize(cross(to, select(vec3f(0.0, 0.0, 1.0), vec3f(1.0, 0.0, 0.0), abs(to.z) > 0.9 * most)));
            let b = cross(to / most, a);
            let r = sqrt(fract((f32(k) + 0.5) * 0.618034)) * scene.casts.y * most;
            dir = normalize(to + (a * cos(turn) + b * sin(turn)) * r);
        } else if i == 5 {
            dir = picked[k] - o;
            most = length(dir);
            dir /= most;
        } else {
            if corners == 0 || scene.casts.z <= 0.0 {
                i++;
                continue;
            }
            most = scene.casts.w;
            let u = (f32(k) + fract(luck * 7.0)) / f32(corners);
            dir = (side * cos(turn) + up * sin(turn)) * sqrt(u) + n * sqrt(1.0 - u);
            let into = dot(dir, flat_n);
            if into < 0.02 { dir = normalize(dir + flat_n * (0.02 - into)); }
        }
        var got = let_through(o, dir, most);
        if i == 4 { got = mix(got, vec3f(1.0), smoothstep(0.0, 1.0, struck / most)); }
        sum += got;
        k++;
        let all = select(select(rays, corners, i == 4), min(rays, 3), i == 5);
        // Where the first rays agree the place is most likely all lit or all dark.
        let agree = i < 4 && k == sure && (max(sum.r, max(sum.g, sum.b)) < 0.001 || min(sum.r, min(sum.g, sum.b)) > f32(k) - 0.001);
        if k < all && !agree && !(scene.casts.y <= 0.0 && i < 4) { continue; }
        let mean = sum / f32(k);
        if i < 4 {
            reached[i] = mix(vec3f(1.0), mean, scene.casts.x);
        } else if i == 5 {
            trailed *= mix(vec3f(1.0), mean, scene.casts.x);
        } else {
            open = mix(1.0, (mean.r + mean.g + mean.b) / 3.0, scene.casts.z);
        }
        sum = vec3f(0.0);
        k = 0;
        i++;
    }
}

fn unshaded() {
    for (var i = 0; i < 4; i++) { reached[i] = vec3f(1.0); }
    open = 1.0;
    trailed = vec3f(0.0);
}

// How much of the ground is there.
fn ground_edge(world: vec3f) -> f32 {
    return 1.0 - smoothstep(0.3, 1.0, length(world.xy) / scene.ground.y);
}

// The ground seen from above, and how much it covers. After `shade`.
fn ground(world: vec3f) -> vec4f {
    var part = vec3f(scene.surface.x * open) + trailed;
    var full = vec3f(scene.surface.x);
    for (var i = 0; i < 4; i++) {
        let l = scene.lights[i];
        let to = l.pos.xyz - world;
        let d2 = dot(to, to);
        let light = l.color.rgb * scene.surface.y * max(to.z, 0.0) / max(sqrt(d2), 1e-6) * l.pos.w / (1.0 + 0.03 * d2);
        full += light;
        part += light * reached[i];
    }
    let grey = vec3f(0.3, 0.6, 0.1);
    let bright = dot(full, grey);
    let edge = ground_edge(world);
    // Never brighter than its colour, or finishes with much light would bleach it.
    if scene.ground.z > 1.5 { return vec4f(min(scene.ground_color.rgb * part / max(bright, 1.0), vec3f(1.0)), edge); }
    return vec4f(0.0, 0.0, 0.0, edge * clamp(1.0 - dot(part, grey) / max(bright, 1e-4), 0.0, 1.0));
}

// Bounced off, but never into the surface where its normals are smoothed.
fn bounced(d: vec3f, n: vec3f, flat_n: vec3f) -> vec3f {
    var r = reflect(d, n);
    let into = dot(r, flat_n);
    if into < 0.0 { r = normalize(r - flat_n * into * 1.05); }
    return r;
}

// Light coming along a line. `inside` counts the glass around its start, bend
// is what the first glass had. Alpha is 0 where only the background was seen.
fn follow(from_o: vec3f, from_d: vec3f, around: i32, bend0: f32, colour_shift: f32, at: vec2f) -> vec4f {
    var o = from_o;
    var d = from_d;
    var inside = around;
    var bend = bend0;
    var left = vec3f(1.0);
    var sum = vec3f(0.0);
    var alpha = 0.0;
    var gone = 0.0;
    // Fewer rays than for what is seen directly.
    let rays = max(i32(scene.grain.x) / 4, 1);
    let corners = i32(scene.grain.y) / 2;
    for (var i = 0; i < i32(scene.eye.w); i++) {
        let hit = nearest(o, d, FAR);
        // Or the ground, seen from above.
        let down = select(FAR, (scene.ground.x - o.z) / min(d.z, -1e-6), scene.ground.z > 0.5 && d.z < 0.0 && o.z > scene.ground.x);
        let on_ground = down < hit.t && length((o + d * down).xy) < scene.ground.y;
        if hit.t == FAR && !on_ground { break; }
        let c = traced[hit.copy];
        let it = instances[c.info.y];
        let first = hit.triangle * 3u;
        let k = vec3f(1.0 - hit.u - hit.v, hit.u, hit.v);
        var normal = vertices[first].normal * k.x + vertices[first + 1u].normal * k.y + vertices[first + 2u].normal * k.z;
        if it.accent.w > 0.0 {
            let to = u32(vertices[first].pos.w);
            let m = vertices[first + to].normal * k.x + vertices[first + to + 1u].normal * k.y + vertices[first + to + 2u].normal * k.z;
            normal = mix(normal, m, it.accent.w);
        }
        let a = corner(first, it.accent.w);
        let g = cross(corner(first + 1u, it.accent.w) - a, corner(first + 2u, it.accent.w) - a);
        let far = select(hit.t, down, on_ground);
        let world = o + d * far;
        gone += far;
        var n = normalize(c.i0.xyz * normal.x + c.i1.xyz * normal.y + c.i2.xyz * normal.z);
        var flat_n = normalize(c.i0.xyz * g.x + c.i1.xyz * g.y + c.i2.xyz * g.z);
        if dot(flat_n, n) < 0.0 { flat_n = -flat_n; }
        let entering = dot(flat_n, d) < 0.0;
        if !entering { flat_n = -flat_n; n = -n; }
        if dot(n, d) > -0.02 { n = normalize(n - d * (dot(n, d) + 0.02)); }
        if on_ground {
            n = vec3f(0.0, 0.0, 1.0);
            flat_n = n;
        }
        let gap = away_from(world);
        // Mirrors and glass that fade are there for some rays and not for others,
        // in and out alike.
        if !on_ground && it.surface.x >= 2.0 && chance(vec3u(vec2u(abs(at)), c.info.y)).x > it.left.x {
            o = world + d * gap;
            continue;
        }
        let color = mix(it.color.rgb, it.accent.rgb, normal.w);
        let kind = floor(it.surface.x * 0.5);
        let much = it.surface.x - 2.0 * kind;
        let seen = exp(-scene.extra.y * max(gone / scene.extra.z, 0.0) * 3.0);
        var own = vec3f(0.0);
        if on_ground || kind < 1.5 || (entering && much < 1.0) {
            let e = place(it, corner(first, it.accent.w)) - place(it, corner(first + 1u, it.accent.w));
            unshaded();
            if it.surface.x >= 0.0 || on_ground {
                shade(world, n, flat_n, select(length(e) * 0.5 * (1.0 - dot(n, flat_n)), 0.0, on_ground), rays, corners, at + f32(i) * 7.0);
            }
        }
        if on_ground {
            let g = ground(world);
            let a = g.a * seen;
            sum += left * g.rgb * a;
            alpha += (1.0 - alpha) * a;
            left *= 1.0 - a;
            o = world + d * gap;
            continue;
        }
        if kind < 1.5 || (entering && much < 1.0) {
            own = clamp(shining(color, lit(color, n, -d, world), it.surface.x), vec3f(0.0), vec3f(1.0)) * seen;
        }
        if kind < 0.5 {
            let c = own;
            let a = min(it.color.a, 1.0);
            sum += left * c * a;
            if scene.wire.w < 0.5 {
                alpha += (1.0 - alpha) * a;
                left *= 1.0 - a;
            }
            o = world + d * gap;
        } else if kind < 1.5 {
            let f = schlick(-dot(d, n), much);
            sum += left * (1.0 - f) * own;
            alpha += (1.0 - alpha) * (1.0 - f);
            left *= f * mix(dye(color, it.surface.y), vec3f(1.0), f * f * (1.0 - much));
            d = bounced(d, n, flat_n);
            o = world + flat_n * gap;
        } else {
            // Never less than what was just seen, unless several faces meet.
            let more = entered(world, d, gap);
            let next = max(inside + more, 0);
            if inside > 0 && next > 0 {
                // From glass into glass there is nothing to see.
                inside = next;
                o = world + d * gap;
                continue;
            }
            if entering {
                if inside == 0 {
                    bend = it.surface.w + colour_shift * it.surface.z;
                    let f = schlick(-dot(d, n), least(bend));
                    sum += left * f * surroundings(world, reflect(d, n));
                    left *= 1.0 - f;
                    d = refract(d, n, 1.0 / bend);
                }
                if much < 1.0 {
                    sum += left * (1.0 - much) * own;
                    alpha += (1.0 - alpha) * (1.0 - much);
                    left *= much;
                }
                left *= dye(color, it.surface.y);
                inside = max(next, 1);
                o = world - flat_n * gap;
            } else {
                let out = refract(d, n, bend);
                if dot(out, out) < 0.5 {
                    d = bounced(d, n, flat_n);
                    o = world + flat_n * gap;
                } else {
                    d = out;
                    inside = 0;
                    o = world - flat_n * gap;
                }
            }
        }
        if max(left.r, max(left.g, left.b)) < 0.01 { return vec4f(sum, 1.0); }
        d = normalize(d);
    }
    let light = surroundings(o, d);
    sum += left * light;
    if scene.above.w > 0.5 { return vec4f(sum, max(alpha, clamp(max(light.r, max(light.g, light.b)), 0.0, 1.0))); }
    return vec4f(sum + left * background(d), 1.0);
}

struct ShinyOut {
    @builtin(position) @invariant clip: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec4f,
    @location(3) @interpolate(flat) surface: vec4f,
    @location(4) @interpolate(flat) left: f32,
}

@vertex fn vs_shiny(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> ShinyOut {
    let s = solid(instances[i], v);
    return ShinyOut(s.clip, s.world, s.normal, s.color, instances[i].surface, instances[i].left.x);
}

// How far a smoothed surface would stand out from its flat faces.
fn bulge(world: vec3f, normal: vec3f, n: vec3f, flat_n: vec3f) -> f32 {
    let along = max(length(dpdx(world)), length(dpdy(world)));
    let turns = max(length(dpdx(normal)), length(dpdy(normal)));
    if turns < 1e-6 { return 0.0; }
    return min(along / turns * 2.0 * (1.0 - dot(n, flat_n)), 0.02 * scene.extra.z);
}

// Ordinary surfaces, with the shadows that fall on them.
@fragment fn fs_shaded(in: ShinyOut) -> @location(0) vec4f {
    let view = normalize(scene.eye.xyz - in.world);
    var flat_n = normalize(cross(dpdx(in.world), dpdy(in.world)));
    if dot(flat_n, view) < 0.0 { flat_n = -flat_n; }
    var n = normalize(in.normal);
    if dot(n, view) < 0.0 { n = -n; }
    if dot(flat_n, n) < 0.2 { flat_n = n; }
    let lift = bulge(in.world, in.normal, n, flat_n);
    // Trails that give light need none.
    if in.surface.x >= 0.0 { shade(in.world, n, flat_n, lift, i32(scene.grain.x), i32(scene.grain.y), in.clip.xy); }
    return fogged(shining(in.color.rgb, lit(in.color.rgb, n, view, in.world), in.surface.x), in.color.a, in.world);
}

struct GroundOut {
    @builtin(position) clip: vec4f,
    @location(0) world: vec3f,
}

@vertex fn vs_ground(@builtin(vertex_index) v: u32) -> GroundOut {
    let x = select(-1.0, 1.0, v == 1u || v == 2u || v == 4u);
    let y = select(-1.0, 1.0, v == 2u || v == 4u || v == 5u);
    let world = vec3f(x * scene.ground.y, y * scene.ground.y, scene.ground.x);
    return GroundOut(scene.view_proj * vec4f(world, 1.0), world);
}

@fragment fn fs_ground(in: GroundOut) -> @location(0) vec4f {
    if scene.eye.z < scene.ground.x { discard; }
    if ground_edge(in.world) < 0.004 { discard; }
    let up = vec3f(0.0, 0.0, 1.0);
    shade(in.world, up, up, 0.0, i32(scene.grain.x), i32(scene.grain.y), in.clip.xy);
    let g = ground(in.world);
    if g.a < 0.004 { discard; }
    return fogged(g.rgb, g.a, in.world);
}

@fragment fn fs_shiny(in: ShinyOut) -> @location(0) vec4f {
    let d = normalize(in.world - scene.eye.xyz);
    var flat_n = normalize(cross(dpdx(in.world), dpdy(in.world)));
    if dot(flat_n, d) > 0.0 { flat_n = -flat_n; }
    var n = normalize(in.normal);
    if dot(n, d) > 0.0 { n = -n; }
    if dot(flat_n, n) < 0.2 { flat_n = n; }
    if dot(n, d) > -0.02 { n = normalize(n - d * (dot(n, d) + 0.02)); }
    let kind = floor(in.surface.x * 0.5);
    let much = in.surface.x - 2.0 * kind;
    let gap = away_from(in.world);
    let at = in.clip.xy;
    shade(in.world, n, flat_n, bulge(in.world, in.normal, n, flat_n), i32(scene.grain.x), i32(scene.grain.y), at);
    let own = clamp(lit(in.color.rgb, n, -d, in.world), vec3f(0.0), vec3f(1.0));
    let shine = lit(vec3f(0.0), n, -d, in.world);
    let off = bounced(d, n, flat_n);
    let glass = kind > 1.5;
    // First what it reflects, then what is seen through it, where every colour
    // may bend a little differently.
    let split = in.surface.z > 0.001 && scene.eye.w > 10.0;
    var ways = 1;
    var around = 0;
    if glass {
        ways = select(2, 4, split);
        around = max(entered(in.world, d, gap), 1);
    }
    var back = vec3f(0.0);
    var seen = vec4f(0.0);
    for (var i = 0; i < ways; i++) {
        let shift = select(0.0, f32(i) - 2.0, split);
        let bend = in.surface.w + shift * in.surface.z;
        var o = in.world + flat_n * gap;
        var way = off;
        if i > 0 {
            o = in.world - flat_n * gap;
            way = refract(d, n, 1.0 / bend);
        }
        let one = follow(o, way, select(around, 0, i == 0), select(bend, 1.0, i == 0), select(shift, 0.0, i == 0), at);
        if i == 0 {
            back = one.rgb;
        } else if split {
            // Written this way as DirectX would otherwise prepare everything for
            // each colour anew.
            seen = vec4f(select(seen.rgb, one.rgb, vec3i(i) == vec3i(1, 2, 3)), max(seen.a, one.a));
        } else {
            seen = one;
        }
    }
    var c: vec3f;
    var alpha = 1.0;
    if glass {
        let f = schlick(-dot(d, n), least(in.surface.w));
        let inner = mix(vec4f(own, 1.0), vec4f(seen.rgb * dye(in.color.rgb, in.surface.y), seen.a), much);
        // Glass that is hardly any shines like all other forms.
        c = inner.rgb * (1.0 - f) + f * back + shine * min(much * 20.0, 1.0);
        alpha = clamp(inner.a * (1.0 - f) + f + max(shine.r, max(shine.g, shine.b)), 0.0, 1.0);
    } else {
        let f = schlick(-dot(d, n), much);
        let tint = mix(dye(in.color.rgb, in.surface.y), vec3f(1.0), f * f * (1.0 - much));
        c = own * (1.0 - f) + f * tint * back;
    }
    let depth = dot(in.world - scene.eye.xyz, scene.forward.xyz);
    let keep = exp(-scene.extra.y * max(depth / scene.extra.z - 0.55, 0.0) * 3.0);
    return vec4f(clamp(c, vec3f(0.0), vec3f(1.0)), alpha) * keep * in.left;
}
