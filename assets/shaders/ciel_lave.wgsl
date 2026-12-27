// La lave peinte dans le ciel « volcan » se met à couler. Un grand cube autour
// de la caméra, dessiné tout au fond, par-dessus le panorama seulement ; la
// carte skies/volcan_lave.png (outils/ciels3d.c, « volcan lave ») dit où est
// la lave : rouge = matière, vert = hauteur, bleu = lueur autour.

#import ring_racers::halo::shine
#import bevy_pbr::{
    forward_io::{Vertex, VertexOutput},
    mesh_view_bindings::{globals, view},
}

struct SkyLava {
    // vitesse (cases par seconde), éclat, force de la lueur, luminosité du ciel
    params: vec4<f32>,
    // rotation du ciel (cosinus, sinus), force des étincelles
    turn: vec4<f32>,
}
@group(2) @binding(0) var<uniform> lava: SkyLava;
@group(2) @binding(1) var chart: texture_cube<f32>;
@group(2) @binding(2) var chart_sampler: sampler;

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
    out.position = view.clip_from_world * vec4(view.world_position + v.position * 50.0, 1.0);
    // (à l'infini : derrière tout le décor, comme le ciel)
    out.position.z = 0.0;
    out.world_position = vec4(v.position, 1.0);
    out.world_normal = vec3(0.0, 1.0, 0.0);
#ifdef VERTEX_UVS_A
    out.uv = v.uv;
#endif
#ifdef VERTEX_COLORS
    out.color = v.color;
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = v.instance_index;
#endif
    return out;
}

fn paint(heat: f32) -> vec3<f32> {
    // teintes par paliers, comme peintes (les mêmes que shaders/lave.wgsl)
    let k = floor(clamp(heat, 0.0, 1.0) * 9.0 + 0.5) / 9.0;
    var c = mix(vec3(0.10, 0.016, 0.010), vec3(0.55, 0.045, 0.008), smoothstep(0.10, 0.36, k));
    c = mix(c, vec3(1.0, 0.150, 0.008), smoothstep(0.34, 0.58, k));
    c = mix(c, vec3(1.0, 0.420, 0.040), smoothstep(0.56, 0.78, k));
    return mix(c, vec3(1.0, 0.800, 0.280), smoothstep(0.78, 1.0, k));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let w = normalize(in.world_position.xyz);
    let d = vec3(lava.turn.x * w.x - lava.turn.y * w.z, w.y, lava.turn.y * w.x + lava.turn.x * w.z);
    let map = textureSampleLevel(chart, chart_sampler, d * vec3(1.0, 1.0, -1.0), 0.0);
    let kind = map.r * 255.0;
    let t = globals.time;
    let high = floor(map.g * 255.0 / 1.6 + 0.5);
    let round = atan2(d.x, d.z);
    let side = floor(round * 115.0);

    // la lueur respire : grandes bouffées lentes, petits à-coups
    let beat = noise(vec2(round * 3.0 + 40.0, t * 0.55)) * 0.7 + noise(vec2(round * 7.0, t * 2.3 + 9.0)) * 0.3;
    // des paquets de lave vive descendent : la paroi s'éclaire à leur passage
    let up = asin(clamp(d.y, -1.0, 1.0)) * 115.0;
    let wave = noise(vec2(round * 9.0, (up + t * lava.params.x) * 0.09));
    let halo = map.b * map.b * (0.35 + 0.75 * beat + 0.65 * wave) * lava.params.z;
    var add = vec3(1.0, 0.23, 0.035) * halo * 0.62;

    if (kind < 60.0) {
        return vec4(add * lava.params.w, 0.0);
    }
    var heat: f32;
    if (kind > 170.0) {
        // coulée : le motif descend, plus vite au milieu que sur les bords
        let core = kind > 230.0;
        let v = lava.params.x * select(0.62, 1.0, core);
        let y = floor(high + t * v);
        let p = vec2(side + floor(2.0 * noise(vec2(high * 0.10, 3.0))), y);
        heat = select(0.46, 0.70, core) + 0.75 * (noise(p * vec2(0.42, 0.10)) - 0.5) + 0.42 * (noise(p * vec2(0.9, 0.27) + 31.0) - 0.5);
        // plaques de croûte emportées par le courant
        heat -= 0.42 * smoothstep(0.70, 0.80, noise(p * vec2(0.30, 0.17) + 77.0));
    } else if (kind > 115.0) {
        // veine dans la roche : elle palpite
        let p = vec2(side * 0.16, high * 0.16);
        heat = 0.42 + 0.50 * noise(p + vec2(t * 0.35, t * 0.5)) + 0.10 * sin(t * 1.7 + side * 0.09);
    } else {
        // le lac, au loin
        heat = 0.35 + 0.65 * noise(vec2(side * 0.10 + t * 0.4, t * 0.25));
    }
    return vec4(shine((paint(heat) * lava.params.y + add * 0.35) * lava.params.w), 1.0);
}
