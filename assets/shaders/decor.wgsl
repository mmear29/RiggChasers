// Décor fixe allégé (téléphone, réglage « Décors allégés ») : le soleil, la
// lumière ambiante, les creux et la brume. Ni reflets, ni recherche des lampes.
// À garder ressemblant à l'éclairage normal.

#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::main_pass_post_lighting_processing,
    pbr_types::pbr_input_new,
    pbr_bindings::{material, base_color_texture, base_color_sampler},
    pbr_types::STANDARD_MATERIAL_FLAGS_BASE_COLOR_TEXTURE_BIT,
    mesh_view_bindings::{view, lights},
    mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    shadows::fetch_directional_shadow,
    ambient::ambient_light,
}

@group(2) @binding(100) var<uniform> spare: vec4<f32>;

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let n = normalize(in.world_normal);
    let p = in.world_position;
#ifdef VERTEX_COLORS
    // (la transparence garde les creux : content/hollows.rs)
    let hollow = max(view.color_grading.midtone_range.y - 2.0, 0.0);
    var color = in.color.rgb * pow(clamp(in.color.a, 0.2, 1.0), hollow);
#else
    var color = vec3(1.0);
#endif
    color *= material.base_color.rgb * (1.0 - spare.x);
#ifdef VERTEX_UVS_A
    // (le terrain autour de la piste)
    if ((material.flags & STANDARD_MATERIAL_FLAGS_BASE_COLOR_TEXTURE_BIT) != 0u) {
        color *= textureSampleGrad(base_color_texture, base_color_sampler, in.uv, dpdx(in.uv), dpdy(in.uv)).rgb;
    }
#endif
    let view_z = dot(vec4(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), p);
    var light = vec3(0.0);
    for (var i = 0u; i < lights.n_directional_lights; i++) {
        let facing = max(dot(n, lights.directional_lights[i].direction_to_light), 0.0);
        if (facing > 0.0) {
            var shadow = 1.0;
            if ((lights.directional_lights[i].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u) {
                shadow = fetch_directional_shadow(i, p, n, view_z);
            }
            light += lights.directional_lights[i].color.rgb * facing * shadow;
        }
    }
    let v = normalize(view.world_position.xyz - p.xyz);
    let ambient = ambient_light(p, n, v, max(dot(n, v), 0.0001), color, vec3(0.0), 1.0, vec3(1.0));
    var quick = pbr_input_new();
    quick.material.flags = material.flags;
    quick.world_position = p;
    quick.frag_coord = in.position;
    var o: FragmentOutput;
    o.color = main_pass_post_lighting_processing(quick, vec4((color * light / 3.14159265 + ambient) * view.exposure, 1.0));
    return o;
}
