// Feux, colonnes de fumée et drapeaux du décor « post-apocalyptique ». Une
// image par effet, tournée vers la caméra, entièrement calculée ici en gros
// pixels.
//
// Sommet : uv = (-1 à 1 en travers, 0 à 1 en hauteur),
// couleur = (sorte, tirage, largeur en m, hauteur en m).
// Sortes : 0 feu, 1 fumée, 2 drapeau (il ne se tourne pas).

#import ring_racers::halo::shine
#import bevy_pbr::{
    forward_io::{Vertex, VertexOutput},
    mesh_functions,
    mesh_view_bindings::{globals, view},
    view_transformations::position_world_to_clip,
}

struct War {
    // vent (x, z), force des feux, épaisseur des fumées
    params: vec4<f32>,
    // direction du soleil, distance où la brume cache tout (m, 0 : aucune)
    sun: vec4<f32>,
    haze: vec4<f32>,
}
@group(2) @binding(0) var<uniform> war: War;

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

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let world = mesh_functions::get_world_from_local(v.instance_index);
    let base = mesh_functions::mesh_position_local_to_world(world, vec4(0.0, 0.0, 0.0, 1.0)).xyz;
    var p = base;
    let kind = v.color.r;
    let t = globals.time;
    if (kind > 1.5) {
        // l'étoffe ondule, de plus en plus loin de la hampe
        let k = v.uv.x * 0.5 + 0.5;
        p = mesh_functions::mesh_position_local_to_world(world, vec4(v.position, 1.0)).xyz;
        let side = normalize(mesh_functions::mesh_normal_local_to_world(vec3(0.0, 0.0, 1.0), v.instance_index));
        p += side * (sin(k * 7.0 - t * 6.0 + v.color.g * 9.0) * 0.30 + sin(k * 12.0 - t * 9.0) * 0.10) * k * v.color.a * 0.45;
        p.y -= k * k * v.color.a * 0.18 + 0.06 * k * sin(t * 4.0 + k * 5.0) * v.color.a;
    } else {
        let to = view.world_position - base;
        let right = normalize(vec3(to.z, 0.0, -to.x) + vec3(0.0001, 0.0, 0.0));
        let up = v.uv.y;
        p += right * v.uv.x * v.color.b * 0.5 + vec3(0.0, up * v.color.a, 0.0);
        // le vent couche la fumée
        let lean = select(0.10, 0.55, kind > 0.5) * up * up * v.color.a;
        p += vec3(war.params.x, 0.0, war.params.y) * lean;
    }
    out.world_position = vec4(p, 1.0);
    out.position = position_world_to_clip(p);
    out.world_normal = vec3(0.0, 1.0, 0.0);
    out.uv = v.uv;
    out.color = v.color;
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = v.instance_index;
#endif
    return out;
}

fn haze(c: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
    if (war.sun.w <= 0.0) {
        return c;
    }
    let d = distance(p, view.world_position) / war.sun.w;
    return mix(war.haze.rgb, c, exp(-d * d * 3.0));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let kind = in.color.r;
    let seed = in.color.g * 61.0;
    let size = in.color.ba;
    let t = globals.time + seed * 3.0;
    if (kind > 1.5) {
        // vert sapin, bande claire en travers et étoile d'or : le drapeau de personne
        let k = in.uv.x * 0.5 + 0.5;
        let band = k * size.x - in.uv.y * size.y;
        var c = vec3(0.020, 0.105, 0.075);
        if (abs(band - size.y * 0.52) < size.y * 0.20) {
            c = vec3(0.74, 0.66, 0.50);
        }
        let q = (vec2(k * size.x, in.uv.y * size.y) - vec2(size.y * 0.36, size.y * 0.66)) / (size.y * 0.24);
        let a = atan2(q.x, q.y);
        let star = cos(floor(0.5 + a / 1.2566) * 1.2566 - a) * length(q);
        if (star < 0.42 + 0.10 * cos(a * 5.0)) {
            c = vec3(0.95, 0.58, 0.06);
        }
        // bord déchiré, trous
        let edge = floor(vec2(k * size.x, in.uv.y * size.y) / 0.16);
        if (k > 0.90 - 0.16 * hash(vec2(edge.y, seed)) || hash(edge + seed) > 0.985) {
            discard;
        }
        let fold = 0.72 + 0.34 * sin(k * 7.0 - globals.time * 6.0 + in.color.g * 9.0 + 1.2);
        return vec4(haze(c * fold, in.world_position.xyz), 1.0);
    }
    if (kind < 0.5) {
        // feu : des langues qui montent, en gros pixels
        let px = size.y / 26.0;
        let at = (floor(vec2(in.uv.x * size.x * 0.5, in.uv.y * size.y) / px) + 0.5) * px;
        let x = at.x / (size.x * 0.5);
        let y = at.y / size.y;
        let q = vec2(at.x, at.y) / size.x * 5.0;
        let n = noise(vec2(q.x * 1.3 + seed, q.y * 0.9 - t * 3.4)) * 0.6 + noise(vec2(q.x * 2.9 - seed, q.y * 1.7 - t * 5.6)) * 0.4;
        let sway = 0.22 * (noise(vec2(y * 2.0 - t * 1.6, seed)) - 0.5) * y;
        let body = 1.05 - abs(x + sway * 2.0) * (1.05 + 1.1 * y) - y * 1.02;
        let heat = body + (n - 0.5) * (0.75 + 0.9 * y);
        if (heat < 0.13) {
            discard;
        }
        let k = floor(clamp(heat, 0.0, 1.0) * 7.0 + 0.5) / 7.0;
        var c = mix(vec3(0.62, 0.035, 0.004), vec3(1.0, 0.20, 0.010), smoothstep(0.12, 0.35, k));
        c = mix(c, vec3(1.0, 0.52, 0.055), smoothstep(0.32, 0.58, k));
        c = mix(c, vec3(1.0, 0.88, 0.42), smoothstep(0.55, 0.85, k));
        return vec4(shine(c * war.params.z), clamp(0.55 + heat * 2.0, 0.0, 1.0));
    }
    // colonne de fumée : bourgeons qui montent et s'écartent
    let px = size.y / 70.0;
    let at = (floor(vec2(in.uv.x * size.x * 0.5, in.uv.y * size.y) / px) + 0.5) * px;
    let y = at.y / size.y;
    let wide = mix(0.16, 0.92, pow(y, 0.65));
    let x = at.x / (size.x * 0.5);
    let q = at / size.x * vec2(4.6, 3.6);
    let climb = t * 0.42;
    let big = noise(vec2(q.x * 0.9 + seed, q.y * 0.8 - climb));
    let mid = noise(vec2(q.x * 2.1 - seed, q.y * 1.8 - climb * 1.7));
    let small = noise(vec2(q.x * 4.7 + seed * 2.0, q.y * 4.1 - climb * 2.6));
    let puffs = big * 0.52 + mid * 0.32 + small * 0.16;
    let drift = (noise(vec2(y * 3.0 - climb * 0.6, seed + 5.0)) - 0.5) * 0.45 * y;
    let body = 1.0 - abs(x - drift) / wide;
    var dense = clamp((body + (puffs - 0.5) * 1.55) * 2.3, 0.0, 1.0);
    dense *= smoothstep(1.0, 0.45, y) * smoothstep(0.0, 0.03, y) * war.params.w;
    dense = floor(min(dense, 1.0) * 6.0 + 0.5) / 6.0;
    if (dense < 0.08) {
        discard;
    }
    // éclairée d'un côté par le soleil bas, par en dessous par le feu
    let right = normalize(cross(vec3(0.0, 1.0, 0.0), view.world_position - in.world_position.xyz));
    let lit = clamp(0.5 + 0.55 * dot(right, war.sun.xyz) * (x / wide) * 1.3 + (puffs - 0.5) * 1.7, 0.0, 1.0);
    let steps = floor(lit * 5.0 + 0.5) / 5.0;
    var c = mix(vec3(0.014, 0.012, 0.013), vec3(0.155, 0.105, 0.066), steps * (0.45 + 0.55 * y));
    let fire = pow(1.0 - y, 9.0) * (0.65 + 0.35 * noise(vec2(t * 5.0, seed)));
    c += vec3(0.95, 0.23, 0.025) * fire * (0.35 + 0.9 * puffs);
    // (la fumée noire perce la brume mieux que le reste)
    return vec4(mix(c, haze(c, in.world_position.xyz), 0.6), dense * 0.93);
}
