// Vision brouillée par l'huile multicolore (src/fx/glitch.rs) : un vieil écran
// mal réglé. Le HUD est dessiné après. La clarté moyenne ne saute jamais d'une
// image à l'autre : pas d'éclairs, qui font mal aux yeux.

#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
#import bevy_render::view::View

struct Glitch {
    // force, temps (s), tirage de la vue
    main: vec4<f32>,
}

@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var<uniform> view: View;
@group(0) @binding(2) var<uniform> glitch: Glitch;

fn dice(p: vec2<f32>) -> f32 {
    var q = fract(vec3<f32>(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

// (place dans la vue, en points ; hors de la vue : son bord)
fn look(at: vec2<f32>) -> vec3<f32> {
    let p = clamp(at, vec2<f32>(0.5), view.viewport.zw - 0.5) + view.viewport.xy;
    return textureLoad(image, vec2<i32>(p), 0).rgb;
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let texel = textureLoad(image, vec2<i32>(in.position.xy), 0);
    let at = in.position.xy - view.viewport.xy;
    let size = view.viewport.zw;
    // (écran partagé : la part des autres joueurs ne change pas)
    if (any(at < vec2<f32>(0.0)) || any(at >= size)) {
        return texel;
    }
    let force = min(glitch.main.x, 2.0);
    let k = min(force, 1.0);
    let time = glitch.main.y + glitch.main.z;
    let unit = size.y / 1080.0;

    // verre bombé
    var c = at / size * 2.0 - 1.0;
    c *= 1.0 + 0.045 * k * (c.yx * c.yx);
    var p = (c * 0.5 + 0.5) * size;
    let out = max(abs(c.x), abs(c.y));

    // l'image ondule, et des bandes sautent de côté
    let row = p.y / size.y;
    p.x += sin(row * 9.0 + time * 3.1) * 7.0 * unit * force;
    let beat = floor(time * 9.0);
    let band = floor(row * 26.0 + dice(vec2<f32>(beat, 3.0)) * 7.0);
    let jump = dice(vec2<f32>(band, beat));
    p.x += step(1.0 - 0.17 * k, jump) * (dice(vec2<f32>(beat, band)) - 0.5) * 190.0 * unit * force;
    // une grosse bande de neige descend lentement
    let roll = 1.0 - smoothstep(0.0, 0.10, abs(fract(row - time * 0.23) - 0.5));
    p.x += roll * (dice(vec2<f32>(floor(p.y / (3.0 * unit)), beat)) - 0.5) * 70.0 * unit * force;

    // flou, une couleur décalée d'un côté, une de l'autre
    let shift = vec2<f32>((5.0 + 4.0 * sin(time * 2.3)) * unit * force, 0.0);
    let wide = 5.5 * unit * force;
    var color = vec3<f32>(0.0);
    for (var n = 0; n < 8; n++) {
        let turn = f32(n) * 2.399963;
        let d = vec2<f32>(cos(turn), sin(turn)) * wide * sqrt((f32(n) + 0.5) / 8.0);
        color += vec3<f32>(look(p + d + shift).r, look(p + d).g, look(p + d - shift).b);
    }
    color = pow(max(color / 8.0, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));

    // neige (bruit blanc), lignes du tube, bords sombres
    let grain = floor(at / max(2.0 * unit, 1.0));
    let snow = dice(grain + floor(time * 24.0) * vec2<f32>(17.3, 9.1));
    color = mix(color, vec3<f32>(snow), k * (0.17 + 0.38 * roll));
    color *= 1.0 - 0.17 * k * (0.5 + 0.5 * cos(at.y / max(4.0 * unit, 2.0) * 6.2832));
    let tint = 0.10 * k * vec3<f32>(sin(at.x * 2.094 / max(unit, 1.0)), sin(at.x * 2.094 / max(unit, 1.0) + 2.094), sin(at.x * 2.094 / max(unit, 1.0) + 4.189));
    color *= 1.0 + tint;
    color *= 1.0 - k * 0.45 * dot(c * 0.5, c * 0.5);
    color *= 1.0 - k * smoothstep(1.0, 1.012, out);
    return vec4<f32>(pow(max(color, vec3<f32>(0.0)), vec3<f32>(2.2)), texel.a);
}
