// La foule du Colisée et les tissus (tentures, fanions, velarium). Tout le
// mouvement est ici : les maillages, eux, ne changent jamais.
//
// Sommet : couleur.a = 1 pour un spectateur, 0 pour un tissu.
//   spectateur : uv = (tirage au sort 0..1, 1 au bout des bras)
//   tissu      : uv = (décalage de l'onde, amplitude en mètres)

#import bevy_pbr::{
    forward_io::{Vertex, VertexOutput},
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
