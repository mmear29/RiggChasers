// Lave du décor « volcan » : gros pixels, croûte sombre qui dérive, veines
// brillantes. Le lac bouge lentement dans tous les sens ; les rivières
// descendent (uv.y = distance le long du courant, en mètres).
//
// Sommet : couleur.r = 1 pour le lac, 0 pour une rivière.

#import bevy_pbr::{
    forward_io::VertexOutput,
    mesh_view_bindings::globals,
}

#import ring_racers::halo::shine

// vitesse du lac, vitesse des rivières, éclat, part de croûte
@group(2) @binding(0) var<uniform> lava: vec4<f32>;

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x * 7.31);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    var f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let river = in.color.r < 0.5;
    let t = globals.time;
    // pixels de 50 cm (plus gros au loin, sinon ça scintille)
    let wide = max(fwidth(in.uv.x), fwidth(in.uv.y));
    let pixel = 0.5 * exp2(clamp(ceil(log2(max(wide * 1.5, 0.001) / 0.5)), 0.0, 5.0));
    var heat: f32;
    if (river) {
        var p = in.uv - vec2(0.0, t * lava.y);
        p = (floor(p / pixel) + 0.5) * pixel;
        heat = 0.62 + 0.55 * (noise(p * vec2(0.55, 0.14)) - 0.5) + 0.35 * (noise(p * vec2(1.3, 0.35)) - 0.5);
    } else {
        let p = (floor(in.uv / pixel) + 0.5) * pixel;
        let s = t * lava.x;
        // plaques de croûte : leurs bords sont brûlants
        let warp = vec2(noise(p * 0.06 + s * 0.05), noise(p * 0.06 - s * 0.04 + 9.0)) * 9.0;
        let a = noise((p + warp) * 0.16 + vec2(s * 0.10, 0.0));
        let b = noise((p + warp) * 0.42 - vec2(0.0, s * 0.13));
        let vein = 1.0 - abs(a * 0.7 + b * 0.3 - 0.5) * 5.0;
        heat = 0.30 + 0.62 * clamp(vein, 0.0, 1.0) + 0.35 * (noise(p * 0.035 + s * 0.03) - 0.5) - (lava.w - 0.5) * 0.6;
        heat += 0.05 * sin(t * 1.3 + a * 20.0);
    }
    // teintes par paliers, comme peintes
    let k = floor(clamp(heat, 0.0, 1.0) * 9.0 + 0.5) / 9.0;
    var c = mix(vec3(0.055, 0.012, 0.010), vec3(0.42, 0.030, 0.006), smoothstep(0.10, 0.36, k));
    c = mix(c, vec3(1.0, 0.150, 0.008), smoothstep(0.34, 0.58, k));
    c = mix(c, vec3(1.0, 0.420, 0.040), smoothstep(0.56, 0.78, k));
    c = mix(c, vec3(1.0, 0.800, 0.280), smoothstep(0.78, 1.0, k));
    return vec4(shine(c * lava.z), 1.0);
}
