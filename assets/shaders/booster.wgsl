// Booster posable : flèches et cases du bord qui s'allument l'une après
// l'autre dans le sens de la poussée, et halo sur les côtés.
//
// Sommet : couleur = teinte peinte ; uv = (phase dans la vague, sorte :
// 0 plaque, 1 flèche, 2 case jaune du bord, 3 halo) ; uv_b.x = force du halo.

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
};

@group(2) @binding(100) var<uniform> pad: BoosterParams;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    // 0 au moment où la vague arrive, puis monte jusqu'à 1
    let f = fract(globals.time * pad.arrow.w - in.uv.x);
    let kind = i32(round(in.uv.y));
    var out: FragmentOutput;
    if (kind == 3) {
        let pulse = pow(1.0 - f, 2.0) * min(f * 6.0, 1.0);
        let a = pow(clamp(in.uv_b.x, 0.0, 1.0), 1.8) * (pulse * 0.85 + 0.10) * pad.halo.w;
        // (lumière ajoutée à l'image, telle quelle)
        out.color = vec4(pad.halo.rgb * a, 0.0);
    } else {
        out.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
        if (kind > 0) {
            // après la correction des couleurs de l'image, qui la délaverait
            let c = select(pad.arrow.rgb, pad.edge.rgb, kind == 2);
            let p = pow(1.0 - f, 2.5);
            let glow = clamp(c * (0.10 + 2.6 * p) * pad.edge.w, vec3(0.0), vec3(1.0));
            out.color = vec4(max(out.color.rgb * (1.0 - p), glow), out.color.a);
        }
    }
    return out;
}
