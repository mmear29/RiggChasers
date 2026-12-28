// Gomme des pneus (src/vehicle/tyres.rs) : nuances de la gomme, liseré de
// couleur, et terre qui la recouvre peu à peu.
//
// Sommet : couleur = nuance (1 : la gomme telle quelle), uv = (1 : liseré,
// quantité de saleté à partir de laquelle cette face se salit).

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
}

struct Tyre {
    rubber: vec4<f32>,
    // w : 1 si le liseré est peint
    stripe: vec4<f32>,
    // w : quantité, de 0 (propre) à 1
    dirt: vec4<f32>,
    // goudron ; w : quantité, de 0 à 1
    tar: vec4<f32>,
}

@group(2) @binding(100) var<uniform> tyre: Tyre;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);
    let shade = pbr.material.base_color.rgb;
    let painted = tyre.stripe.w * step(0.5, in.uv.x);
    let clean = shade * mix(tyre.rubber.rgb, tyre.stripe.rgb, painted);
    let dirty = smoothstep(in.uv.y, in.uv.y + 0.1, tyre.dirt.w * 1.1);
    let soiled = mix(clean, tyre.dirt.rgb * (0.6 + 0.4 * shade), dirty);
    // (le goudron couvre tout, liseré compris, sans refléter le ciel)
    let tarred = step(in.uv.y * 0.7 + 0.02, tyre.tar.w);
    pbr.material.base_color = vec4<f32>(mix(soiled, tyre.tar.rgb * shade, tarred), 1.0);
    pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, 0.55, tarred);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
