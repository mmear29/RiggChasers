// La foule du Colisée et les tissus (tentures, fanions, velarium). Tout le
// mouvement est ici : les maillages, eux, ne changent jamais.
//
// Sommet : couleur.a = 1 pour un spectateur, 0 pour un tissu.
//   spectateur : uv = (tirage au sort 0..1, 1 au bout des bras)
//   tissu      : uv = (décalage de l'onde, amplitude en mètres)
//   pierre     : un tissu sans amplitude (décor allégé)

#import bevy_pbr::{
    forward_io::{Vertex, VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::pbr_input_new,
    pbr_bindings::material,
    mesh_view_bindings::{view, lights},
    mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    shadows::fetch_directional_shadow,
    ambient::ambient_light,
    mesh_functions,
    view_transformations::position_world_to_clip,
}

struct Crowd {
    // temps (s), ambiance générale (0..1), milieu de l'arène
    main: vec4<f32>,
    // ola : place du front (tours), largeur (tours), force ; vent
    wave: vec4<f32>,
    // ce qui excite les spectateurs autour : x, z, force, rayon
    hot: array<vec4<f32>, 12>,
    // x = 1 : éclairage simplifié (décor allégé)
    light: vec4<f32>,
}
@group(2) @binding(100) var<uniform> crowd: Crowd;

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let world = mesh_functions::get_world_from_local(v.instance_index);
    var p = mesh_functions::mesh_position_local_to_world(world, vec4(v.position, 1.0)).xyz;
    let normal = mesh_functions::mesh_normal_local_to_world(v.normal, v.instance_index);
    var color = v.color.rgb;
    let t = crowd.main.x;
    if (v.color.a > 0.5) {
        let seed = v.uv.x;
        // autour d'une voiture ou d'une explosion, tout le monde se lève
        var mood = crowd.main.y;
        for (var k = 0; k < 12; k++) {
            let h = crowd.hot[k];
            if (h.z > 0.0) {
                mood += h.z * (1.0 - smoothstep(0.35, 1.0, distance(p.xz, h.xy) / h.w));
            }
        }
        let away = p.xz - crowd.main.zw;
        let turn = atan2(away.x, away.y) / 6.2831853;
        let front = abs(fract(turn - crowd.wave.x + 0.5) - 0.5);
        let ola = (1.0 - smoothstep(0.0, crowd.wave.y, front)) * crowd.wave.z;
        let up = max(smoothstep(seed * 0.8, seed * 0.8 + 0.22, mood), ola);
        let beat = abs(sin(t * (5.5 + 3.0 * seed) + seed * 40.0));
        p.y += up * (0.18 + 0.30 * beat * (1.0 - 0.6 * ola)) + 0.45 * ola - 0.12;
        // les bras : le long du corps, ou levés et agités
        let hand = v.uv.y;
        p.y -= hand * (1.0 - up) * 1.0;
        let sway = sin(t * (1.1 + seed) + seed * 60.0);
        let side = vec2(normal.z, -normal.x) * (0.035 * sway + hand * up * 0.22 * sin(t * (7.0 + 4.0 * seed) + seed * 90.0));
        p.x += side.x;
        p.z += side.y;
    } else {
        let a = t * 2.1 * crowd.wave.w + v.uv.x;
        let push = sin(a) + 0.35 * sin(a * 1.9 + 1.3);
        p += normal * push * v.uv.y;
        // (l'onde se voit surtout à son ombre)
        color *= 1.0 + 0.16 * cos(a) * min(v.uv.y * 5.0, 1.0);
    }
    out.world_position = vec4(p, 1.0);
    out.position = position_world_to_clip(p);
    out.world_normal = normal;
    out.uv = v.uv;
    out.color = vec4(color, 1.0);
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = v.instance_index;
#endif
    return out;
}

// Décor allégé (téléphone) : le soleil et la lumière ambiante, sans reflets
// ni recherche des lampes (il n'y en a pas dans les gradins)
fn simple(in: VertexOutput) -> vec4<f32> {
    let n = normalize(in.world_normal);
    let p = in.world_position;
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
    let ambient = ambient_light(p, n, v, max(dot(n, v), 0.0001), in.color.rgb, vec3(0.0), 1.0, vec3(1.0));
    return vec4((in.color.rgb * light / 3.14159265 + ambient) * view.exposure, 1.0);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var o: FragmentOutput;
    if (crowd.light.x > 0.5) {
        var quick = pbr_input_new();
        quick.material.flags = material.flags;
        quick.world_position = in.world_position;
        quick.frag_coord = in.position;
        o.color = main_pass_post_lighting_processing(quick, simple(in));
        return o;
    }
    var pbr = pbr_input_from_standard_material(in, is_front);
    pbr.material.base_color = alpha_discard(pbr.material, pbr.material.base_color);
    o.color = main_pass_post_lighting_processing(pbr, apply_pbr_lighting(pbr));
    return o;
}
