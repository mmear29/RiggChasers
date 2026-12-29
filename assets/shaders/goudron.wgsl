// Huiles (src/items/tar.rs) : flaque, traces au sol, et ce qui colle aux
// voitures.
//
// Sommet : couleur = teinte peinte ; uv = (1 : bord irisé, un peu lumineux ;
// quantité à partir de laquelle ce morceau se voit).

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
}

struct Tar {
    // x : quantité, de 0 (rien) à 1 ; y : éclat du bord ; z : sorte (1 : multicolore, 3 : boue lisse)
    amount: vec4<f32>,
}

@group(2) @binding(100) var<uniform> tar: Tar;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // boue lisse : épaisseur à cet endroit, et sa pente (calculées avant tout « discard »)
    let thick = 0.03 * smoothstep(0.0, 0.10, tar.amount.x - in.uv.y);
    let px = dpdx(in.world_position.xyz);
    let py = dpdy(in.world_position.xyz);
    let slope = vec2<f32>(dpdx(thick), dpdy(thick));
    if (in.uv.y >= tar.amount.x) {
        discard;
    }
    var pbr = pbr_input_from_standard_material(in, is_front);
    if (tar.amount.z == 3.0) {
        // (bord bombé, comme un liquide épais)
        let n = pbr.N;
        let rx = cross(py, n);
        let ry = cross(n, px);
        let det = dot(px, rx);
        pbr.N = normalize(abs(det) * n - sign(det) * (slope.x * rx + slope.y * ry));
    }
    var rainbow = vec3<f32>(0.0);
    if (tar.amount.z == 1.0) {
        // couleur du sommet : place dans l'arc-en-ciel, clarté ; elle ondule
        let c = pbr.material.base_color.rgb;
        // (les couches ondulent un peu, sans changer d'ordre)
        let hue = c.r + 0.05 * sin(globals.time * 1.3 + in.world_position.x * 1.1 + in.world_position.z * 0.8);
        let pure = clamp(abs(fract(hue + vec3<f32>(0.0, 0.667, 0.333)) * 6.0 - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
        rainbow = pow((0.25 + 0.75 * pure) * 0.88, vec3<f32>(2.2)) * c.g;
        pbr.material.base_color = vec4<f32>(rainbow, 1.0);
    }
    var color = apply_pbr_lighting(pbr);
    // (le bord reste visible à l'ombre et la nuit)
    let least = pbr.material.base_color.rgb * tar.amount.y * step(0.5, in.uv.x) + rainbow * 0.3;
    color = vec4<f32>(max(color.rgb, least), 1.0);
    var out: FragmentOutput;
    out.color = main_pass_post_lighting_processing(pbr, color);
    return out;
}
