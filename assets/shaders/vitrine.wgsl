// Vitrine de la station : l'intérieur éclairé de la boutique (rayons et
// produits en voxels), le reflet de la course filmé en direct, et le grain du
// verre.

#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
}

struct GlassParams {
    // lumière de la boutique et sa force
    window: vec4<f32>,
    // force du reflet, grain, reflet en marche
    mirror: vec4<f32>,
};

@group(2) @binding(100) var<uniform> glass: GlassParams;
@group(2) @binding(101) var reflection: texture_2d<f32>;
@group(2) @binding(102) var reflection_sampler: sampler;

fn hash(p: vec2<f32>) -> f32 {
    var q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

// L'intérieur : p en mètres depuis le coin en haut à gauche de la vitre
fn shop(p: vec2<f32>) -> vec3<f32> {
    let light = glass.window.rgb * glass.window.w;
    // plus clair près des néons du plafond
    var c = light * mix(1.0, 0.62, clamp(p.y / 2.0, 0.0, 1.0));
    // trois rayons, avec des produits de 12 cm de côté
    let row = floor((p.y - 0.35) / 0.55);
    let y = (p.y - 0.35) - row * 0.55;
    if (row >= 0.0 && row < 3.0) {
        let cell = vec2(floor(p.x / 0.125), row);
        let tall = 0.125 * (1.0 + floor(hash(cell + 3.0) * 3.0));
        if (y > 0.5) {
            c *= 0.75;
        } else if (hash(cell) > 0.3 && y > 0.5 - tall) {
            let h = hash(cell + 17.0);
            let paint = vec3(0.35 + 0.65 * fract(h * 7.0), 0.35 + 0.55 * fract(h * 13.0), 0.25 + 0.5 * fract(h * 29.0));
            c *= mix(vec3(0.75), paint, 0.35);
        }
    }
    return c;
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    let size = vec2(4.0, 2.0);
    let p = in.uv * size;
    // grain du verre : chaque petit point dévie un peu le regard
    let grain = glass.mirror.y;
    let spot = floor(p / 0.006);
    let a = vec2(hash(spot), hash(spot + 71.0)) - 0.5;
    // (de près seulement : de loin, les points sont plus petits qu'un pixel)
    let away = distance(view.world_position, in.world_position.xyz);
    let near = clamp(1.0 - away / 25.0, 0.15, 1.0);
    let wave = vec2(sin(p.y * 9.0 + p.x * 2.0), sin(p.x * 7.0)) * 0.002;
    var bent = in.uv + (a * 0.006 * near + wave) * grain;

    var color = shop((in.uv + a * 0.006 * near * grain) * size);
    if (glass.mirror.z > 0.5) {
        var r = vec3(0.0);
        // quelques regards voisins : un reflet légèrement dépoli
        for (var i = 0; i < 4; i++) {
            let o = vec2(f32(i % 2) - 0.5, f32(i / 2) - 0.5) * 0.004 * grain;
            r += textureSampleLevel(reflection, reflection_sampler, clamp(bent + o, vec2(0.001), vec2(0.999)), 0.0).rgb;
        }
        r *= 0.25;
        // un verre reflète plus quand on le regarde de biais
        let to_eye = normalize(view.world_position - in.world_position.xyz);
        let facing = abs(dot(to_eye, normalize(in.world_normal)));
        let k = clamp(glass.mirror.x + (1.0 - glass.mirror.x) * pow(1.0 - facing, 4.0), 0.0, 1.0);
        color = color * (1.0 - k) + r * k;
    }
    color *= 1.0 + (hash(spot + 9.0) - 0.5) * 0.22 * grain * near;
    var out: FragmentOutput;
    out.color = vec4(clamp(color, vec3(0.0), vec3(1.0)), 1.0);
    return out;
}
