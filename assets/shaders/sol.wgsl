// Sol de la piste : textures de détail (asphalte, terre, boue, herbe)
// mélangées selon la zone, boue mouillée, et parallax occlusion mapping en
// option. S'ajoute au matériau standard de Bevy (lumières, ombres).
//
// Couleur du sommet : couleur du sol (réglages GROUND_*). UV du sommet : part
// de chaque sol : uv = (asphalte, terre), uv_b = (boue, usure) ; le reste est
// de l'herbe.

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
}

struct SolParams {
    // taille d'un carreau (m), force du relief, contraste, boue mouillée
    a: vec4<f32>,
    // parallax (0/1), profondeur du parallax, distance max (m), nombre de couches
    b: vec4<f32>,
    // couleur du ciel reflété par la boue, force du reflet
    sky: vec4<f32>,
    // profondeur (m) de chaque sol : asphalte, terre, boue, herbe
    depth: vec4<f32>,
};

@group(2) @binding(100) var sol_tex: texture_2d_array<f32>;
@group(2) @binding(101) var sol_samp: sampler;
@group(2) @binding(102) var<uniform> sol: SolParams;

const EPS: f32 = 0.02;

// profondeur (m) sous la surface en ce point, selon le mélange de sols
fn creux(uv: vec2<f32>, w: vec4<f32>, lod: f32) -> f32 {
    var d = 0.0;
    for (var i = 0; i < 4; i++) {
        if (w[i] > EPS) {
            d += w[i] * sol.depth[i] * (1.0 - textureSampleLevel(sol_tex, sol_samp, uv, i, lod).b);
        }
    }
    return d;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr = pbr_input_from_standard_material(in, is_front);

    var w = vec4(in.uv.x, in.uv.y, in.uv_b.x, 0.0);
    w = clamp(w, vec4(0.0), vec4(1.0));
    w.w = max(0.0, 1.0 - w.x - w.y - w.z);
    w /= max(w.x + w.y + w.z + w.w, 0.001);
    let usure = clamp(in.uv_b.y, 0.0, 1.0);

    let p = in.world_position.xyz;
    var uv = p.xz / sol.a.x;
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    let to_eye = view.world_position.xyz - p;
    let dist = length(to_eye);
    let v = to_eye / max(dist, 0.001);

    // ── parallax : on avance le long du regard jusqu'à toucher le relief ──
    let fade = sol.b.x * (1.0 - smoothstep(sol.b.z * 0.5, sol.b.z, dist));
    if (fade > 0.01) {
        let texels = f32(textureDimensions(sol_tex).x);
        let lod = max(0.0, log2(max(length(dx), length(dy)) * texels) - 1.0);
        let max_d = dot(w, sol.depth) * sol.b.y;
        let n = max(4.0, mix(sol.b.w, sol.b.w * 0.4, clamp(v.y, 0.0, 1.0)));
        // (regard très rasant : on limite le glissement)
        let step_uv = -v.xz / max(v.y, 0.18) * max_d / sol.a.x / n;
        let step_d = max_d / n;
        var ray = 0.0;
        var q = uv;
        var h = creux(q, w, lod) * sol.b.y;
        var prev = h;
        for (var i = 0; i < i32(n); i++) {
            if (ray >= h) { break; }
            q += step_uv;
            ray += step_d;
            prev = h;
            h = creux(q, w, lod) * sol.b.y;
        }
        // point exact entre les deux dernières couches
        let after = h - ray;
        let before = prev - (ray - step_d);
        var t = 0.0;
        if (before - after > 0.00001) { t = clamp(after / (after - before), 0.0, 1.0); }
        uv = mix(uv, q - step_uv * t, fade);
    }

    // ── textures ; le sol le plus haut l'emporte là où deux se mélangent ──
    var s: array<vec4<f32>, 4>;
    var k = vec4(0.0);
    for (var i = 0; i < 4; i++) {
        if (w[i] > EPS) {
            s[i] = textureSampleGrad(sol_tex, sol_samp, uv, i, dx, dy);
            k[i] = w[i] + 0.4 * s[i].b * w[i] * (1.0 - w[i]) * 4.0;
        }
    }
    let top = max(max(k.x, k.y), max(k.z, k.w));
    k = max(k - vec4(top - 0.35), vec4(0.0));
    k /= max(k.x + k.y + k.z + k.w, 0.001);
    let m = s[0] * k.x + s[1] * k.y + s[2] * k.z + s[3] * k.w;

    // grandes variations, pour qu'on ne voie pas la répétition
    let macro_l = textureSampleGrad(sol_tex, sol_samp, uv * 0.137 + 0.31, 1, dx * 0.137, dy * 0.137).a;
    let contrast = sol.a.z;
    let l = 1.0 + (m.a * 2.0 - 1.0) * contrast;
    var tint = l * (1.0 + (macro_l - 0.5) * 0.35 * min(contrast, 1.0));

    // ── boue mouillée : creux pleins d'eau, sol sombre et brillant ──
    let large = textureSampleGrad(sol_tex, sol_samp, uv * 0.21 + 0.57, 2, dx * 0.21, dy * 0.21).b;
    let wet_soil = clamp((k.z * (0.55 + 0.6 * usure) + k.y * usure * 0.25) * sol.a.w, 0.0, 1.0);
    let flaque = wet_soil * smoothstep(0.53, 0.37, m.b * 0.45 + large * 0.55 - usure * 0.10);
    tint *= mix(1.0, 0.42, max(wet_soil * 0.6, flaque));

    var n_t = (m.rg * 2.0 - 1.0) * sol.a.y * (1.0 - flaque * 0.92);
    let n_y = sqrt(max(1.0 - dot(n_t, n_t), 0.15));
    pbr.N = normalize(pbr.world_normal + vec3(n_t.x, 0.0, n_t.y) / n_y);

    pbr.material.base_color = vec4(pbr.material.base_color.rgb * max(tint, 0.03), 1.0);
    let dry = k.x * 0.62 + k.y * 0.95 + k.z * 0.80 + k.w * 0.90;
    pbr.material.perceptual_roughness = clamp(mix(mix(dry, 0.42, wet_soil), 0.12, flaque), 0.08, 1.0);
    pbr.material.reflectance = mix(mix(0.12, 0.35, k.x), 0.38, wet_soil);
    // les creux reçoivent moins de lumière ambiante
    pbr.diffuse_occlusion *= vec3(mix(1.0, 0.35 + 0.65 * smoothstep(0.0, 0.55, m.b), min(sol.a.y, 1.0) * (1.0 - flaque)));

    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr);
    // reflet du ciel sur ce qui est mouillé (plus fort en vue rasante)
    let fresnel = 0.04 + 0.96 * pow(1.0 - clamp(dot(pbr.N, v), 0.0, 1.0), 5.0);
    out.color = vec4(out.color.rgb + sol.sky.rgb * sol.sky.w * fresnel * (flaque + wet_soil * 0.05), out.color.a);
    out.color = main_pass_post_lighting_processing(pbr, out.color);
    return out;
}
