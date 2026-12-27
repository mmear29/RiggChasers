// Booster posable : flèches et cases du bord qui s'allument l'une après
// l'autre dans le sens de la poussée, et halo sur les côtés.
//
// Sommet : couleur = teinte peinte ; uv = (phase dans la vague, sorte :
// 0 plaque, 1 flèche, 2 case jaune du bord, 3 halo) ; uv_b = (hauteur dans le
// halo, place le long de la plaque), en mètres.
//
// Au passage d'une voiture, le halo grandit à sa hauteur : son éclat (0 à 1)
// est donné en 32 points le long de la plaque.

#import ring_racers::halo::shine
#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
}

struct BoosterParams {
    // couleur des flèches, vagues par seconde
    arrow: vec4<f32>,
    // couleur des cases du bord, force de la lumière
    edge: vec4<f32>,
    // couleur du halo, sa force
    halo: vec4<f32>,
    // au passage : taille et force (multiplicateurs) ; hauteur au repos et
    // demi-longueur (m)
    flare: vec4<f32>,
    heat: array<vec4<f32>, 8>,
};

@group(2) @binding(100) var<uniform> pad: BoosterParams;

fn heat_at(u: f32) -> f32 {
    let x = clamp(u / pad.flare.w * 0.5 + 0.5, 0.0, 1.0) * 31.0;
    let i = min(u32(x), 30u);
    return mix(pad.heat[i / 4u][i % 4u], pad.heat[(i + 1u) / 4u][(i + 1u) % 4u], x - f32(i));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // 0 au moment où la vague arrive, puis monte jusqu'à 1
    let f = fract(globals.time * pad.arrow.w - in.uv.x);
    let kind = i32(round(in.uv.y));
    var out: FragmentOutput;
    if (kind == 3) {
        let pulse = pow(1.0 - f, 2.0) * min(f * 6.0, 1.0);
        let heat = heat_at(in.uv_b.y);
        let tall = pad.flare.z * mix(1.0, pad.flare.x, heat);
        // s'estompe vers le haut et aux deux bouts (75 cm)
        let ends = clamp((pad.flare.w - abs(in.uv_b.y)) / 0.75, 0.0, 1.0);
        let shape = pow(ends * clamp(1.0 - in.uv_b.x / tall, 0.0, 1.0), 1.8);
        let a = shape * (pulse * 0.85 + 0.10) * pad.halo.w * mix(1.0, pad.flare.y, heat);
        // (lumière ajoutée à l'image, telle quelle)
        out.color = vec4(pad.halo.rgb * a, 0.0);
    } else {
        // (seulement ici : le halo n'a pas besoin de l'éclairage)
        let pbr = pbr_input_from_standard_material(in, is_front);
        out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
        if (kind > 0) {
            // après la correction des couleurs de l'image, qui la délaverait
            let c = select(pad.arrow.rgb, pad.edge.rgb, kind == 2);
            let p = pow(1.0 - f, 2.5);
            let glow = clamp(c * (0.10 + 2.6 * p) * pad.edge.w, vec3(0.0), vec3(1.0));
            out.color = vec4(max(out.color.rgb * (1.0 - p), shine(glow)), out.color.a);
        }
    }
    return out;
}
