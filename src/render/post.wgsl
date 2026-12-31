@group(0) @binding(0) var tex_a: texture_2d<f32>;
@group(0) @binding(1) var tex_b: texture_2d<f32>;
@group(0) @binding(2) var linear: sampler;
struct Params { v: array<vec4f, 8> }
@group(0) @binding(3) var<uniform> params: Params;

struct Out { @builtin(position) clip: vec4f, @location(0) uv: vec2f }

@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Out(vec4f(uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0), uv);
}

fn a(uv: vec2f) -> vec4f { return textureSampleLevel(tex_a, linear, uv, 0.0); }

@fragment fn fs_down(in: Out) -> @location(0) vec4f {
    let px = 1.0 / vec2f(textureDimensions(tex_a));
    var c = a(in.uv) * 4.0;
    c += a(in.uv + px * vec2f(-1.0, -1.0)) + a(in.uv + px * vec2f(1.0, -1.0));
    c += a(in.uv + px * vec2f(-1.0, 1.0)) + a(in.uv + px * vec2f(1.0, 1.0));
    return c / 8.0;
}

@fragment fn fs_up(in: Out) -> @location(0) vec4f {
    let px = 1.0 / vec2f(textureDimensions(tex_a));
    var c = a(in.uv) * 4.0;
    c += (a(in.uv + px * vec2f(-1.0, 0.0)) + a(in.uv + px * vec2f(1.0, 0.0))) * 2.0;
    c += (a(in.uv + px * vec2f(0.0, -1.0)) + a(in.uv + px * vec2f(0.0, 1.0))) * 2.0;
    c += a(in.uv + px * vec2f(-1.0, -1.0)) + a(in.uv + px * vec2f(1.0, -1.0));
    c += a(in.uv + px * vec2f(-1.0, 1.0)) + a(in.uv + px * vec2f(1.0, 1.0));
    return c / 16.0;
}

// v0: share of this picture in the sum
@fragment fn fs_sum(in: Out) -> @location(0) vec4f {
    return textureLoad(tex_a, vec2i(in.clip.xy), 0) * params.v[0].x;
}

// v0: background bottom rgb, glow. v1: background top rgb, dither. v2: transparent
@fragment fn fs_finish(in: Out) -> @location(0) vec4f {
    let s = a(in.uv);
    var glow = vec3f(0.0);
    if params.v[0].w > 0.0 {
        glow = textureSampleLevel(tex_b, linear, in.uv, 0.0).rgb * params.v[0].w;
    }
    let color = min(s.rgb, vec3f(1.0));
    if params.v[2].x > 0.5 {
        let rgb = color + glow * (1.0 - color);
        let alpha = max(min(s.a, 1.0), max(glow.r, max(glow.g, glow.b)));
        return vec4f(min(rgb, vec3f(alpha)), alpha);
    }
    var rgb = color + mix(params.v[1].rgb, params.v[0].rgb, in.uv.y) * (1.0 - min(s.a, 1.0));
    rgb += glow * (1.0 - min(rgb, vec3f(1.0)));
    let noise = fract(52.9829189 * fract(dot(in.clip.xy, vec2f(0.06711056, 0.00583715)))) - 0.5;
    return vec4f(rgb + noise * params.v[1].w / 255.0, 1.0);
}

// v0: output size, eye size
// v1: visible size, source offset left, source offset right
// v2: frame left x0, x1, frame right x0, x1 (in visible coordinates)
// v3: layout, anaglyph kind, border px, outline px
// v4: transparent
fn eye(right: bool, p: vec2f) -> vec4f {
    let size = params.v[0].zw;
    let x = p.x + select(params.v[1].z, params.v[1].w, right);
    if x < 0.0 || x > size.x { return vec4f(0.0, 0.0, 0.0, 1.0 - params.v[4].x); }
    let uv = vec2f(x, p.y) / size;
    if right { return textureSampleLevel(tex_b, linear, uv, 0.0); }
    return a(uv);
}

fn framed(c: vec4f, p: vec2f, x0: f32, x1: f32) -> vec4f {
    let d = min(min(p.x - x0, x1 - p.x), min(p.y, params.v[1].y - p.y));
    if d < 0.0 { return c; }
    let border = params.v[3].z;
    if d < border {
        let band = max(1.0, round(border / 3.0));
        if d >= band && d < band * 2.0 { return vec4f(0.0, 0.0, 0.0, 1.0); }
        return vec4f(1.0);
    }
    if d < params.v[3].w { return vec4f(0.0, 0.0, 0.0, 1.0); }
    return c;
}

fn one(right: bool, p: vec2f) -> vec4f {
    let f = select(params.v[2].xy, params.v[2].zw, right);
    return framed(eye(right, p), p, f.x, f.y);
}

fn anaglyph(kind: i32, l: vec3f, r: vec3f) -> vec3f {
    let grey = vec3f(0.299, 0.587, 0.114);
    switch kind {
        case 1: { return vec3f(dot(l, grey), r.gb); }
        case 2: { let g = dot(r, grey); return vec3f(dot(l, grey), g, g); }
        case 3: {
            return vec3f(
                dot(l, vec3f(0.4561, 0.500484, 0.176381)) + dot(r, vec3f(-0.0434706, -0.0879388, -0.00155529)),
                dot(l, vec3f(-0.0400822, -0.0378246, -0.0157589)) + dot(r, vec3f(0.378476, 0.73364, -0.0184503)),
                dot(l, vec3f(-0.0152161, -0.0205971, -0.00546856)) + dot(r, vec3f(-0.0721527, -0.112961, 1.2264)));
        }
        case 4: { return vec3f(l.rg, dot(r, grey)); }
        case 5: { return vec3f(r.r, l.g, r.b); }
        default: { return vec3f(l.r, r.gb); }
    }
}

@fragment fn fs_stereo(in: Out) -> @location(0) vec4f {
    let p = in.clip.xy;
    let out = params.v[0].xy;
    let seen = params.v[1].xy;
    switch i32(params.v[3].x) {
        case 0, 1: { // side by side; 1 swaps the eyes
            let half = out.x * 0.5;
            let second = p.x >= half;
            let q = vec2f((p.x - select(0.0, half, second)) * seen.x / half, p.y);
            return one(second != (params.v[3].x > 0.5), q);
        }
        case 2: { // left above right
            let second = p.y >= seen.y;
            return one(second, vec2f(p.x, p.y - select(0.0, seen.y, second)));
        }
        case 3: { // interlaced rows
            return one((u32(p.y) & 1u) == 1u, p);
        }
        default: {
            let l = eye(false, p);
            let r = eye(true, p);
            let c = clamp(anaglyph(i32(params.v[3].y), l.rgb, r.rgb), vec3f(0.0), vec3f(1.0));
            return framed(vec4f(c, max(l.a, r.a)), p, params.v[2].x, params.v[2].y);
        }
    }
}
