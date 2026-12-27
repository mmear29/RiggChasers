// Station essence : lettres jaunes qui scintillent, chiffres verts, halos.
//
// Sommet : uv = (tirage 0..1, sorte : 1 lettre, 2 chiffre, 3 à 6 halo jaune,
// vert, néon, vitrine, 7 et 8 lumière au sol) ; uv_b = distance à la source (0 dessus, 1 au bout).

#import ring_racers::halo::shine
#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
}

struct GlowParams {
    sign: vec4<f32>,
    green: vec4<f32>,
    neon: vec4<f32>,
    window: vec4<f32>,
    // vitesse et ampleur du scintillement, force des halos
    twinkle: vec4<f32>,
};

@group(2) @binding(100) var<uniform> glow: GlowParams;

// Une ampoule : elle ondule à son rythme (x), et lance parfois un éclat (y)
fn bulb(dice: f32) -> vec2<f32> {
    let t = globals.time * glow.twinkle.x;
    let wave = 0.5 + 0.5 * sin(t * (2.0 + 5.0 * dice) + dice * 97.0);
    let beat = fract(t * (0.25 + 0.3 * fract(dice * 7.3)) + dice * 13.0);
    let flash = pow(max(1.0 - beat * 5.0, 0.0), 2.0);
    return vec2(wave, flash) * glow.twinkle.y;
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let kind = i32(round(in.uv.y));
    var out: FragmentOutput;
    if (kind == 1) {
        let b = bulb(in.uv.x);
        let c = glow.sign.rgb * (1.0 - 0.45 * glow.twinkle.y + 0.45 * b.x) * glow.sign.w;
        out.color = vec4(shine(mix(c, vec3(1.0, 0.95, 0.7), clamp(b.y * 0.8, 0.0, 1.0))), 1.0);
    } else if (kind == 2) {
        out.color = vec4(shine(mix(glow.green.rgb, vec3(1.0), 0.25)), 1.0);
    } else {
        // (lumière ajoutée à l'image, telle quelle)
        let k = pow(clamp(1.0 - length(in.uv_b), 0.0, 1.0), 2.0) * glow.twinkle.z;
        var c = glow.sign.rgb * 0.10 * glow.sign.w;
        if (kind == 3) {
            let b = bulb(in.uv.x);
            c *= 0.6 + 0.5 * b.x + 1.5 * b.y;
        } else if (kind == 4) {
            c = glow.green.rgb * 0.30;
        } else if (kind == 5) {
            c = glow.neon.rgb * 0.35;
        } else if (kind == 6) {
            c = glow.window.rgb * 0.30;
        } else if (kind == 7) {
            // tache de lumière au sol (qualité basse)
            c = glow.neon.rgb * 0.22;
        } else if (kind == 8) {
            c = glow.window.rgb * 0.20;
        }
        out.color = vec4(c * k, 0.0);
    }
    return out;
}
