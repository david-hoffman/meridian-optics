// Protocol 1. All division and square-root domains are checked here or
// bounded by the host upload envelope documented in README.md.
struct Slot {
    p: vec4<f32>,
    d: vec4<f32>,
    id: vec4<u32>,
    stamp: vec4<u32>,
}
struct Interface {
    shape: vec4<f32>,
    tag: vec4<u32>,
}
@group(0) @binding(0) var<uniform> request: vec4<u32>; // rays, rows, nonce, version
@group(0) @binding(1) var<storage, read> surfaces: array<Interface>;
@group(0) @binding(2) var<storage, read> rays: array<Slot>;
@group(0) @binding(3) var<storage, read_write> exits: array<Slot>;

fn finish(record: Slot, at: u32, status: u32) -> Slot {
    var r = record;
    r.id.z = at;
    r.id.w = status;
    r.stamp.w = 1u;
    return r;
}

fn trace(r: Slot) -> Slot {
    if r.id.w == 10u {
        return finish(r, 0u, 10u);
    }
    var p = r.p.xyz;
    var d = r.d.xyz;
    var origin_h = 0.0;
    for (var i = 0u; i < request.y; i++) {
        let s = surfaces[i];
        let k = s.shape.y;
        let aperture = s.shape.z;
        let eta = s.shape.w;
        p.z -= s.shape.x;
        if d.z < 0.001 || any(abs(p) > vec3<f32>(4.0)) {
            return finish(r, i, 14u);
        }
        // A small final height can be the difference of much larger
        // transverse distances. Defer if their f32 errors could dominate.
        origin_h = max(origin_h, max(abs(p.x), abs(p.y)));
        if origin_h > 32.0 * aperture { return finish(r, i, 12u); }
        var n = vec3<f32>(0.0, 0.0, -1.0);
        if s.tag.x == 1u {
            let t = -p.z / d.z;
            if abs(t) < 2e-7 { return finish(r, i, 11u); }
            if t <= 0.0 { return finish(r, i, 2u); }
            p = vec3<f32>(p.xy + t * d.xy, 0.0);
        } else {
            // Recenter the quadratic at the ray's closest point to this vertex.
            let d2 = dot(d,d);
            if abs(d2 - 1.0) > 0.01 || abs(k) < 5e-10 {
                return finish(r, i, 11u);
            }
            let shift = -dot(p,d) / d2;
            let q = p + shift * d;
            let a = d2 * k;
            let b = dot(q,d) * k - d.z;
            let radial = dot(q,q) * k;
            let c = radial - 2.0*q.z;
            let disc = b*b - a*c;
            let scale = b*b + abs(a) * (abs(radial) + 2.0*(abs(p.z) + abs(shift*d.z)));
            if abs(disc) <= 1e-5 * max(scale, 1e-4) { return finish(r, i, 11u); }
            if disc < 0.0 { return finish(r, i, 2u); }
            let root = sqrt(disc);
            var t = 0.0;
            if b < 0.0 {
                t = c / (root-b);
            } else {
                t = (-b-root) / a;
            }
            let travel = shift + t;
            if abs(t) > 100.0 || abs(travel) < 2e-7 + 1e-5 * (abs(shift) + abs(t)) {
                return finish(r, i, 11u);
            }
            p = q + t*d;
            let branch = p.z * k;
            if abs(branch-1.0) < 1e-5 { return finish(r, i, 11u); }
            if travel <= 0.0 || branch > 1.0 { return finish(r, i, 2u); }
            n = vec3<f32>(p.xy * k, branch - 1.0);
            let n2 = dot(n,n);
            if abs(n2-1.0) > 0.001 { return finish(r, i, 11u); }
            n *= inverseSqrt(n2);
        }
        let h2 = dot(p.xy,p.xy);
        let rim2 = aperture * aperture;
        let cancellation = 4e-6 * origin_h * max(sqrt(h2), aperture);
        if abs(h2-rim2) <= max(2e-5 * max(h2,rim2) + 4e-14, cancellation) {
            return finish(r, i, 12u);
        }
        if h2 > rim2 { return finish(r, i, 3u); }
        if eta != 1.0 {
            let tang = (d - dot(d,n)*n) * eta;
            let cos2 = 1.0 - dot(tang,tang);
            if abs(cos2) <= 1e-3 { return finish(r, i, 13u); }
            if cos2 < 0.0 { return finish(r, i, 4u); }
            let out = tang - sqrt(cos2)*n;
            let len2 = dot(out,out);
            if abs(len2-1.0) > 0.001 { return finish(r, i, 14u); }
            d = out * inverseSqrt(len2);
            if abs(d.z) < 0.001 { return finish(r, i, 14u); }
            if d.z <= 0.0 { return finish(r, i, 5u); }
        }
    }
    var result = finish(r,request.y - 1u,1u);
    result.p = vec4<f32>(p,0.0);
    result.d = vec4<f32>(d,0.0);
    return result;
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if i >= request.x { return; }
    let r = rays[i];
    if request.w != 1u || any(r.stamp.xyz != vec3<u32>(1u, request.z, i)) {
        exits[i] = finish(r,0u,255u);
        return;
    }
    if request.y == 0u {
        // Device layout check only.
        exits[i] = r;
        return;
    }
    exits[i] = trace(r);
}
