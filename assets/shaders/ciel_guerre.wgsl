// La ville peinte dans le ciel « post-apocalyptique » brûle : flammes et
// fumées au sommet des immeubles, fenêtres en feu, et de temps en temps une
// explosion géante. Un grand cube autour de la caméra, dessiné tout au fond.
// La carte skies/apocalypse_feux.png (outils/ciels3d.c, « apo feux ») donne :
// rouge = distance (cases ; 255 : le ciel), vert = fenêtre en feu, bleu = lueur.

#import ring_racers::halo::shine
#import bevy_pbr::{
    forward_io::{Vertex, VertexOutput},
    mesh_view_bindings::{globals, view},
}

struct SkyWar {
    // luminosité du ciel, éclat des feux, épaisseur des fumées, vent
    params: vec4<f32>,
    // rotation du ciel (cosinus, sinus)
    turn: vec4<f32>,
    // explosion géante : azimut, âge (s, négatif : aucune), taille, tirage
    blast: vec4<f32>,
    // foyers, du plus loin au plus près : azimut, distance, hauteur, tirage
    fires: array<vec4<f32>, 16>,
    // couleur de la brume au sol (celle du décor)
    dust: vec4<f32>,
}
@group(2) @binding(0) var<uniform> war: SkyWar;
@group(2) @binding(1) var chart: texture_cube<f32>;
@group(2) @binding(2) var chart_sampler: sampler;

// Distance de l'explosion géante (cases), et teinte de l'horizon
const FAR: f32 = 172.0;
const DUST: vec3<f32> = vec3(0.47, 0.27, 0.115);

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

// teintes du feu par paliers (les mêmes que shaders/guerre.wgsl)
fn flame(heat: f32) -> vec3<f32> {
    let k = floor(clamp(heat, 0.0, 1.0) * 7.0 + 0.5) / 7.0;
    var c = mix(vec3(0.62, 0.035, 0.004), vec3(1.0, 0.20, 0.010), smoothstep(0.12, 0.35, k));
    c = mix(c, vec3(1.0, 0.52, 0.055), smoothstep(0.32, 0.58, k));
    return mix(c, vec3(1.0, 0.88, 0.42), smoothstep(0.55, 0.85, k));
}

fn wrap(a: f32) -> f32 {
    return a - 6.2831853 * round(a / 6.2831853);
}

fn over(back: vec4<f32>, c: vec3<f32>, a: f32) -> vec4<f32> {
    return vec4(c * a, a) + back * (1.0 - a);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let w = normalize(in.world_position.xyz);
    let d = vec3(war.turn.x * w.x - war.turn.y * w.z, w.y, war.turn.y * w.x + war.turn.x * w.z);
    // la poussière du champ de bataille monte sur l'horizon : le ciel et le
    // sol se fondent l'un dans l'autre
    let sun = pow(clamp(d.z, 0.0, 1.0), 9.0);
    let dust = war.dust.rgb + vec3(1.0, 0.48, 0.12) * 0.30 * sun;
    if (d.y < -0.004) {
        return vec4(dust, 1.0) * war.dust.a;
    }
    if (d.y > 0.95) {
        discard;
    }
    let map = textureSampleLevel(chart, chart_sampler, d * vec3(1.0, 1.0, -1.0), 0.0);
    let dist = select(map.r * 255.0, 9999.0, map.r > 0.99);
    let t = globals.time;
    let round = atan2(-d.x, d.z);
    let slope = d.y / max(length(d.xz), 0.001);

    // les façades près des feux rougeoient, des fenêtres brûlent
    let beat = 0.60 + 0.55 * noise(vec2(round * 14.0, t * 2.4)) + 0.25 * noise(vec2(round * 31.0 + 7.0, t * 6.0));
    var out = vec4(vec3(1.0, 0.27, 0.045) * map.b * map.b * 0.34 * beat * war.params.y, 0.0);
    if (map.g > 0.2) {
        let id = floor(vec2(round * 150.0, slope * 110.0));
        let lick = noise(vec2(id.x * 1.7 + t * 2.6, id.y * 2.3 - t * 3.8));
        let on = 0.30 + 0.80 * lick;
        out = over(out, shine(flame(on * (0.55 + 0.5 * map.g)) * war.params.y), clamp(0.35 + lick, 0.0, 0.95) * min(war.params.y, 1.0));
    }

    // ── l'explosion géante, derrière la ville ──
    let age = war.blast.y;
    if (age >= 0.0) {
        let size = war.blast.z;
        let da = wrap(round - war.blast.x);
        let p = floor(vec2(da * FAR, slope * FAR) / 1.1 + 0.5) * 1.1 / (size * 2.1);
        let end = 1.0 - smoothstep(17.0, 27.0, age);
        // l'éclair, puis la lueur qui retombe
        let near = length(p - vec2(0.0, 11.0));
        let flash = exp(-age * 2.2) * 1.5 + 0.55 * exp(-age * 0.30);
        out += vec4(vec3(1.0, 0.50, 0.17) * flash * exp(-near / 34.0) * end, 0.0);
        if (dist > FAR && abs(da) < 1.5) {
            // l'onde de choc
            let wave = near - 46.0 * age;
            out += vec4(vec3(1.0, 0.82, 0.58) * 0.30 * exp(-wave * wave * 0.12) * exp(-age * 1.1), 0.0);
            // champignon : la tête monte et s'élargit, le pied reste
            let rise = 1.0 - exp(-age * 0.24);
            let mid = 9.0 + 40.0 * rise;
            let wide = (23.0 * (1.0 - exp(-age * 2.2)) + 9.0 * rise);
            let q = p - vec2(0.0, mid);
            let roll = vec2(0.0, age * 1.1);
            let puffs = noise(p * 0.17 - roll * 0.25 + war.blast.w) * 0.50 + noise(p * 0.40 - roll * 0.5 + 40.0) * 0.32 + noise(p * 0.90 - roll + 9.0) * 0.18;
            let head = 1.0 - length(q * vec2(1.0, 1.38)) / wide;
            let stem = select(-1.0, 1.0 - abs(p.x) / (5.5 + 3.5 * rise + 10.0 * exp(-p.y * 0.16)), p.y < mid);
            let foot = 1.0 - length(vec2(p.x / (40.0 * (1.0 - exp(-age * 0.7)) + 1.0), p.y / 9.0));
            let body = max(head, max(stem * 0.9, foot * 0.8)) + (puffs - 0.42) * 0.72;
            let dense = floor(clamp(body * 4.5, 0.0, 1.0) * 6.0 + 0.5) / 6.0;
            if (dense > 0.05) {
                let heat = exp(-age * 0.17) * (0.62 + 1.5 * (puffs - 0.40)) + 0.55 * exp(-age * 1.5) + 0.10 * clamp(head, 0.0, 1.0);
                let lit = clamp(0.45 + q.y / wide * 0.45 + (puffs - 0.5) * 1.5, 0.0, 1.0);
                var c = mix(vec3(0.026, 0.018, 0.015), vec3(0.27, 0.155, 0.085), floor(lit * 5.0 + 0.5) / 5.0);
                c = mix(c, flame(heat) * 1.15 * war.params.y, smoothstep(0.34, 0.52, heat));
                c = mix(c, DUST, 0.08 + 0.30 * smoothstep(10.0, 27.0, age));
                out = over(out, c, dense * end);
            }
        }
    }

    // ── les immeubles en feu ──
    for (var n = 0; n < 16; n++) {
        let f = war.fires[n];
        let da = wrap(round - f.x);
        // (les tours plus proches cachent le feu et sa fumée)
        if (abs(da) > 0.62 || dist < f.y - 2.5) {
            continue;
        }
        // en cases, avec le même grain que les voxels du ciel
        // (grain et taille dans l'image pareils pour les tours proches et loin)
        let scale = f.y / 125.0;
        let p = floor(vec2(da * f.y, slope * f.y - f.z) / (0.8 * scale) + 0.5) * 0.8;
        let high = 42.0 + 26.0 * f.w;
        let y = p.y / high;
        if (y < -0.02 || y > 1.0) {
            continue;
        }
        let seed = f.w * 61.0;
        let blow = (0.94 * cos(f.x) + 0.33 * sin(f.x)) * war.params.w;
        let climb = t * 0.34 + seed;
        let wide = mix(2.2, 13.0, pow(max(y, 0.0), 0.7));
        let bend = blow * 30.0 * y * y + (noise(vec2(y * 3.0 - climb * 0.7, seed)) - 0.5) * 9.0 * y;
        let x = (p.x - bend) / wide;
        if (abs(x) < 1.9) {
            let q = vec2(p.x - bend, p.y);
            let puffs = noise(vec2(q.x * 0.16 + seed, q.y * 0.13 - climb)) * 0.52 + noise(vec2(q.x * 0.37 - seed, q.y * 0.30 - climb * 1.8)) * 0.32 + noise(vec2(q.x * 0.80, q.y * 0.66 - climb * 2.9)) * 0.16;
            var dense = clamp((1.0 - abs(x) + (puffs - 0.5) * 1.5) * 2.3, 0.0, 1.0);
            dense *= smoothstep(1.0, 0.40, y) * war.params.z;
            dense = floor(min(dense, 1.0) * 6.0 + 0.5) / 6.0;
            if (dense > 0.05) {
                // (le soleil est à l'azimut 0)
                let lit = clamp(0.45 - 0.45 * sin(f.x) * x + (puffs - 0.5) * 1.7, 0.0, 1.0);
                var c = mix(vec3(0.030, 0.024, 0.022), vec3(0.20, 0.135, 0.085), floor(lit * 5.0 + 0.5) / 5.0);
                c += vec3(0.95, 0.23, 0.025) * pow(1.0 - max(y, 0.0), 11.0) * (0.35 + 0.9 * puffs) * war.params.y;
                c = mix(c, DUST, clamp(f.y / 520.0 + 0.22 * y, 0.0, 0.6));
                out = over(out, c, dense * 0.9);
            }
        }
        // les flammes, au ras du toit
        let tall = 9.0 + 5.0 * f.w;
        let v = p.y / tall;
        if (v < 1.0) {
            let u = p.x / 4.6;
            let n1 = noise(vec2(p.x * 0.42 + seed, p.y * 0.26 - t * 2.4)) * 0.6 + noise(vec2(p.x * 0.95 - seed, p.y * 0.55 - t * 4.2)) * 0.4;
            let heat = 1.0 - abs(u) * (0.95 + 0.9 * v) - v * 0.95 + (n1 - 0.5) * (0.9 + 0.8 * v);
            if (heat > 0.13) {
                out = over(out, shine(flame(heat) * war.params.y), clamp(0.55 + heat * 2.0, 0.0, 1.0) * min(war.params.y, 1.0));
            }
        }
    }
    let low = exp(-max(d.y, 0.0) * 26.0);
    out = over(out, dust / max(war.params.x, 0.01), low * war.dust.a);
    return vec4(out.rgb * war.params.x, out.a);
}
