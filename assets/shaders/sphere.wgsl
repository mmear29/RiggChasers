// Sol du circuit en sphère (ébauche) : zone verte au pôle nord, zone rouge au
// pôle sud, une route rouge et une route verte qui les relient, et la
// poussière de la lune partout ailleurs. Tout se déduit de la direction du
// point depuis le centre : mêmes règles que `place_at` (src/sphere/mod.rs).
// Les textures sont posées selon les trois axes puis mélangées : ni couture,
// ni étirement.

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions::get_world_from_local,
}

struct SphereParams {
    // rayon, rayon des zones, demi-largeur des routes, carreau du sol (m)
    size: vec4<f32>,
    // lignes : largeur, retrait des côtés, tiret, espace (m)
    lines: vec4<f32>,
    // relief dessiné, contraste, carreau de la poussière (m)
    look: vec4<f32>,
    green: vec4<f32>,
    red: vec4<f32>,
    paint: vec4<f32>,
    // terre labourée, au nord et au sud
    plowed: vec4<f32>,
    plowed_wet: vec4<f32>,
};

@group(2) @binding(100) var sol_tex: texture_2d_array<f32>;
@group(2) @binding(101) var sol_samp: sampler;
@group(2) @binding(102) var dust_tex: texture_2d<f32>;
@group(2) @binding(103) var dust_samp: sampler;
@group(2) @binding(104) var<uniform> s: SphereParams;
@group(2) @binding(105) var dug_tex: texture_2d<f32>;

// Le sol lisse est-il remplacé là par une tuile creusée ? Mêmes faces et même
// découpage que `locate` (src/sphere/ruts.rs). (Un rien plus petit que la
// tuile : pas de jour entre les deux.)
fn dug(d: vec3<f32>) -> bool {
    let m = abs(d);
    // (pas de `n[axis] = ...` : DirectX 12 le refuse)
    var face = 2;
    var n = vec3(0.0, 0.0, 1.0);
    if (m.x >= m.y && m.x >= m.z) {
        face = 0;
        n = vec3(1.0, 0.0, 0.0);
    } else if (m.y >= m.z) {
        face = 1;
        n = vec3(0.0, 1.0, 0.0);
    }
    if (dot(d, n) < 0.0) {
        face += 3;
        n = -n;
    }
    let a = n.yzx;
    let b = cross(n, a);
    let side = f32(textureDimensions(dug_tex).x);
    let t = clamp((atan(vec2(dot(d, a), dot(d, b)) / dot(d, n)) / 0.78539816 * 0.5 + 0.5) * side, vec2(0.0), vec2(side - 0.001));
    let k = vec2<i32>(t);
    let edge = min(fract(t), 1.0 - fract(t));
    return textureLoad(dug_tex, vec2(k.x, k.y + face * i32(side)), 0).r > 0.5 && min(edge.x, edge.y) > 0.004;
}

// 1 à l'intérieur (d < 0), 0 dehors, bord net mais sans escalier
fn inside(d: f32, soft: f32) -> f32 {
    return 1.0 - smoothstep(-soft, soft, d);
}

fn dust(p: vec3<f32>, w: vec3<f32>, tile: f32) -> vec3<f32> {
    let q = p / tile;
    return textureSample(dust_tex, dust_samp, q.zy).rgb * w.x
        + textureSample(dust_tex, dust_samp, q.xz).rgb * w.y
        + textureSample(dust_tex, dust_samp, q.xy).rgb * w.z;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    // (la planète roule sous la voiture : place du point sur elle, en mètres)
    let planet = get_world_from_local(in.instance_index);
    let turn = mat3x3<f32>(normalize(planet[0].xyz), normalize(planet[1].xyz), normalize(planet[2].xyz));
    let p = transpose(turn) * (in.world_position.xyz - planet[3].xyz);
    let d = normalize(p);
    let radius = s.size.x;
    var wear = 0.0;
#ifdef VERTEX_UVS_A
    wear = clamp(in.uv.x, 0.0, 1.0);
#endif

    // place sur la sphère, en mètres au sol
    let flat_d = length(d.xz);
    let north = atan2(flat_d, d.y) * radius;
    let pole = atan2(flat_d, abs(d.y)) * radius;
    let off = asin(clamp(d.z, -1.0, 1.0)) * radius;
    // (un point de l'écran, en mètres : bords lissés au loin)
    let px = max(length(fwidth(p)) * 0.5, 0.03);

    var w = pow(abs(d), vec3(6.0));
    w /= w.x + w.y + w.z;

    // poussière : petits cratères, et les mêmes en très grand
    let fine = dust(p, w, s.look.z);
    let large = dust(p + 71.0, w, s.look.z * 6.3).g / 0.45;
    var color = fine * mix(1.0, large, 0.55);

    // zones aux pôles, routes entre les deux
    let zone = inside(pole - s.size.y, px);
    let road = inside(abs(off) - s.size.z, px) * (1.0 - zone);
    let tint_zone = select(s.red.rgb, s.green.rgb, d.y > 0.0);
    let tint_road = select(s.green.rgb, s.red.rgb, d.x > 0.0);
    let on = max(zone, road);

    // matière : herbe au nord, boue au sud, asphalte teinté sur les routes
    var layer = 0;
    if (pole < s.size.y) { layer = select(2, 3, d.y > 0.0); }
    let q = p / s.size.w;
    let mx = textureSample(sol_tex, sol_samp, q.zy, layer);
    let my = textureSample(sol_tex, sol_samp, q.xz, layer);
    let mz = textureSample(sol_tex, sol_samp, q.xy, layer);
    let m = mx * w.x + my * w.y + mz * w.z;
    var soil = mix(tint_road * 0.8, tint_zone, step(0.5, zone));
    soil *= max(1.0 + (m.a * 2.0 - 1.0) * s.look.y, 0.05) * mix(1.0, large, 0.3);

    // labouré : la terre à nu
    let bare = select(s.plowed_wet.rgb, s.plowed.rgb, d.y > 0.0) * max(1.0 + (m.a * 2.0 - 1.0) * s.look.y, 0.05);
    soil = mix(soil, bare, min(wear * 0.85, 0.85));

    // lignes : deux continues, des tirets au milieu, et un cercle au bord des zones
    let half_line = s.lines.x * 0.5;
    let sides = inside(abs(abs(off) - (s.size.z - s.lines.y)) - half_line, px);
    let dash = step(fract(north / (s.lines.z + s.lines.w)) * (s.lines.z + s.lines.w), s.lines.z);
    let middle = inside(abs(off) - half_line, px) * dash;
    let ring = inside(abs(pole - s.size.y) - half_line * 1.5, px);
    // (plus fines qu'un point de l'écran, elles pâlissent)
    let thin = clamp(s.lines.x / px, 0.0, 1.0);
    let painted = max(max(sides, middle) * road, ring) * thin * (1.0 - wear);
    color = mix(color, soil, on);
    color = mix(color, s.paint.rgb, painted * 0.9);

    // petit relief dessiné, ramené à plat sur le sol
    let a = (mx.rg * 2.0 - 1.0) * w.x;
    let b = (my.rg * 2.0 - 1.0) * w.y;
    let c = (mz.rg * 2.0 - 1.0) * w.z;
    var bump = vec3(b.x + c.x, a.y + c.y, a.x + b.y) * s.look.x * on * (1.0 - painted);
    bump -= d * dot(bump, d);
    pbr.N = normalize(pbr.world_normal + turn * bump);

#ifndef VERTEX_UVS_A
    if (dug(d)) { discard; }
#endif
    pbr.material.base_color = vec4(max(color, vec3(0.01)), 1.0);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
