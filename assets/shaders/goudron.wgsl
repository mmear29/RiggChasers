// Goudron (src/items/tar.rs) : flaque, traces au sol, et ce qui colle aux
// voitures.
//
// Sommet : couleur = teinte peinte ; uv = (1 : bord irisé, un peu lumineux ;
// quantité à partir de laquelle ce morceau se voit).

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
}

struct Tar {
    // x : quantité, de 0 (rien) à 1 ; y : éclat du bord
    amount: vec4<f32>,
}

@group(2) @binding(100) var<uniform> tar: Tar;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    if (in.uv.y >= tar.amount.x) {
        discard;
    }
    let pbr = pbr_input_from_standard_material(in, is_front);
    var color = apply_pbr_lighting(pbr);
    // (le bord reste visible à l'ombre et la nuit)
    let least = pbr.material.base_color.rgb * tar.amount.y * step(0.5, in.uv.x);
    color = vec4<f32>(max(color.rgb, least), 1.0);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, color);
    return out;
}
