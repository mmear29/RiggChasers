// L'eau du décor « lagon » : claire au bord du sable, turquoise plus loin,
// bleu profond derrière la barrière de corail. Gros pixels, comme la lave.
//
// Sommet : uv = (profondeur en m, part de la houle).

#import bevy_pbr::{
    forward_io::{Vertex, VertexOutput},
    mesh_functions,
    mesh_view_bindings::{globals, view},
    view_transformations::position_world_to_clip,
}

struct Sea {
    // vitesse, écume, reflets du soleil, distance de la barrière (m)
    params: vec4<f32>,
    // milieu du circuit, demi-taille
    place: vec4<f32>,
    // direction du soleil
    sun: vec4<f32>,
    // couleur du lagon, couleur du large
    lagoon: vec4<f32>,
    ocean: vec4<f32>,
    // îlots : x, z, rayon (0 : aucun)
    islets: array<vec4<f32>, 24>,
}
@group(2) @binding(0) var<uniform> sea: Sea;

// (la même que sous l'horizon dans outils/ciels_simples.rs)
const HAZE: vec3<f32> = vec3(0.347, 0.716, 0.838);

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
    var p = mesh_functions::mesh_position_local_to_world(world, vec4(v.position, 1.0)).xyz;
    let t = globals.time * sea.params.x;
    // l'eau monte et descend sur le sable ; petite houle là où la grille est fine
    p.y += 0.07 * sin(t * 0.8) + v.uv.y * (0.07 * sin(p.x * 0.31 + t * 1.3) + 0.06 * sin(p.z * 0.37 - t * 1.1));
    out.world_position = vec4(p, 1.0);
    out.position = position_world_to_clip(p);
    out.world_normal = vec3(0.0, 1.0, 0.0);
    out.uv = v.uv;
#ifdef VERTEX_COLORS
    out.color = v.color;
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = v.instance_index;
#endif
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time * sea.params.x;
    let at = in.world_position.xz;
    let eye = view.world_position - in.world_position.xyz;
    let away = length(eye);
    // pixels de 25 cm (plus gros au loin, sinon ça scintille)
    let wide = max(fwidth(at.x), fwidth(at.y));
    let pixel = 0.25 * exp2(clamp(ceil(log2(max(wide * 1.2, 0.001) / 0.25)), 0.0, 8.0));
    let p = (floor(at / pixel) + 0.5) * pixel;
    // les détails fins s'effacent avec la distance
    let near = 1.0 - smoothstep(60.0, 260.0, away);

    // profondeur : la plage du circuit, les îlots, puis la barrière
    var depth = in.uv.x;
    let fall = 0.13 + 0.05 * noise(p * 0.15);
    for (var k = 0; k < 24; k++) {
        let i = sea.islets[k];
        if (i.z <= 0.0) {
            break;
        }
        depth = min(depth, max(distance(p, i.xy) - i.z, 0.0) * fall);
    }
    let out_of = length(max(abs(p - sea.place.xy) - sea.place.zw, vec2(0.0))) + 46.0 * (noise(p * 0.011) - 0.5) + 9.0 * (noise(p * 0.07) - 0.5);
    let reef = out_of - sea.params.w;
    let shoal = depth + 1.3 * (noise(p * 0.028 + 4.0) - 0.5) * smoothstep(1.0, 2.6, depth);

    // du sable vu à travers l'eau jusqu'au turquoise, par paliers
    let k = 1.0 - exp(-max(shoal, 0.0) * 0.62);
    let tone = floor(k * 10.0 + 0.35 * hash(p * 3.1) + 0.3) / 10.0;
    var c = mix(vec3(0.60, 0.90, 0.76), sea.lagoon.rgb * 1.35 + vec3(0.02, 0.05, 0.04), smoothstep(0.05, 0.62, tone));
    c = mix(c, sea.lagoon.rgb, smoothstep(0.55, 0.95, tone));
    // pâtés de corail
    let coral = noise(p * 0.055 + 20.0) * 0.7 + noise(p * 0.21) * 0.3;
    c = mix(c, vec3(0.020, 0.215, 0.235), smoothstep(0.62, 0.68, coral) * smoothstep(1.3, 2.4, depth) * 0.62);
    // le large
    c = mix(c, sea.ocean.rgb, smoothstep(0.0, 34.0, reef) * 0.94);

    // filets de lumière qui ondulent sur le fond
    // (les bords de bulles qui bougent, comme au fond d'une piscine)
    if (near > 0.0) {
        let q = p * 0.42 + vec2(noise(p * 0.21 + t * 0.12), noise(p * 0.21 - t * 0.10 + 7.0)) * 0.9;
        let base = floor(q);
        var first = 9.0;
        var second = 9.0;
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                let id = base + vec2(f32(x), f32(y));
                let o = vec2(hash(id + 13.0), hash(id + 57.0)) * 6.2832;
                let d = distance(q, id + 0.5 + 0.38 * sin(vec2(t * 0.7) + o));
                second = min(second, max(first, d));
                first = min(first, d);
            }
        }
        let web = 1.0 - (second - first) * 7.0;
        c += vec3(0.20, 0.27, 0.20) * clamp(web, 0.0, 1.0) * near * mix(0.95, 0.30, smoothstep(0.4, 3.0, depth));
    }

    // risées : rides plus claires et plus sombres
    let ripple = noise(vec2(p.x * 0.55 + p.y * 0.25 + t * 0.55, p.y * 1.15 - p.x * 0.35 + t * 0.35));
    c *= 1.0 + (floor(ripple * 4.0) / 4.0 - 0.38) * 0.16;

    // le ciel se reflète aux angles rasants
    let v = eye / max(away, 0.001);
    let glance = pow(1.0 - clamp(v.y, 0.0, 1.0), 5.0);
    c = mix(c, HAZE * 0.92, glance * 0.50);

    // paillettes de soleil
    let cell = max(pixel * 0.5, 0.12);
    let id = floor(at / cell);
    let n = normalize(vec3(hash(id + 3.0) - 0.5, 2.6, hash(id + 71.0) - 0.5));
    let mirror = max(dot(reflect(-v, n), sea.sun.xyz), 0.0);
    let blink = sin(t * (2.0 + 4.0 * hash(id + 11.0)) + hash(id) * 40.0);
    let glint = step_up(0.90 - 0.10 * pow(mirror, 6.0), hash(id + floor(t * 0.7 + hash(id + 5.0)))) * step_up(0.35, blink) * pow(mirror, 14.0);
    c += vec3(1.0, 0.96, 0.82) * glint * sea.params.z * 1.6;

    // écume : la vague qui lèche le sable, et des lignes qui viennent vers lui
    let ragged = noise(p * 0.9 + vec2(t * 0.25, -t * 0.2)) * 0.6 + noise(p * 2.6) * 0.4;
    let wash = 0.10 + 0.10 * sin(t * 0.8 + 0.9) + 0.22 * ragged;
    var foam = 1.0 - smoothstep(wash * 0.8, wash, depth);
    let stripe = fract(depth * 0.75 + t * 0.13 + 0.25 * noise(p * 0.12));
    foam = max(foam, step_up(0.90, stripe) * step_up(0.42, ragged) * (1.0 - smoothstep(0.7, 1.5, depth)) * 0.75);
    // les rouleaux qui se brisent sur la barrière
    let roll = fract(reef * 0.055 + t * 0.10 + 0.6 * noise(p * 0.03));
    let breaker = step_up(0.72, roll) * step_up(0.36, noise(p * 0.10 + vec2(0.0, t * 0.05)) * 0.6 + ragged * 0.4);
    foam = max(foam, breaker * smoothstep(-16.0, 0.0, reef) * (1.0 - smoothstep(10.0, 30.0, reef)) * 0.95);
    foam = clamp(foam * sea.params.y, 0.0, 1.0);
    c = mix(c, vec3(0.93, 0.98, 0.97), foam);

    // l'air du large
    c = mix(c, HAZE, 1.0 - exp(-max(away - 80.0, 0.0) / 1500.0));
    let clear = clamp(0.30 + in.uv.x * 0.62, 0.0, 1.0);
    return vec4(c, max(clear, foam));
}

fn step_up(edge: f32, x: f32) -> f32 {
    return select(0.0, 1.0, x >= edge);
}
