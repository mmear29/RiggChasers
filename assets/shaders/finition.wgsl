// Dernière retouche de l'image 3D (src/fx/finish.rs) : couleurs propres à
// chaque ciel, et flou de vitesse sur les bords. Le HUD est dessiné après.

#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
#import bevy_render::view::View

struct Finish {
    // teinte des ombres ; w : contraste
    low: vec4<f32>,
    // teinte des lumières ; w : couleurs plus vives (0 : pareilles)
    high: vec4<f32>,
    // flou : point vers lequel on roule (x, y), force, rayon net
    blur: vec4<f32>,
    // la voiture suivie, qui reste nette : place (x, y), demi-taille (z, w)
    car: vec4<f32>,
}

@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var smooth_image: sampler;
@group(0) @binding(2) var<uniform> view: View;
@group(0) @binding(3) var<uniform> finish: Finish;

const TAPS: i32 = 9;

// 0 sur la voiture, 1 loin d'elle
fn away(uv: vec2<f32>) -> f32 {
    return smoothstep(0.8, 1.5, length((uv - finish.car.xy) / finish.car.zw));
}

fn blurred(at: vec2<f32>, uv: vec2<f32>, sharp: vec3<f32>) -> vec3<f32> {
    let wide = vec2<f32>(view.viewport.z / view.viewport.w, 1.0);
    let way = uv - finish.blur.xy;
    let force = finish.blur.z * smoothstep(finish.blur.w, 1.0, length(way * wide)) * away(uv);
    if (force < 0.0008) {
        return sharp;
    }
    // (chaque pixel part d'un peu ailleurs : pas de copies visibles)
    let noise = fract(52.9829189 * fract(dot(at, vec2<f32>(0.06711056, 0.00583715))));
    let all = vec2<f32>(textureDimensions(image));
    let edge = 0.5 / view.viewport.zw;
    var sum = sharp;
    var weight = 1.0;
    for (var i = 0; i < TAPS; i++) {
        let q = uv - way * force * ((f32(i) + noise) / f32(TAPS) - 0.5);
        let p = clamp(q, edge, 1.0 - edge);
        // (la voiture ne bave pas sur la route)
        let w = away(p);
        sum += w * textureSampleLevel(image, smooth_image, (view.viewport.xy + p * view.viewport.zw) / all, 0.0).rgb;
        weight += w;
    }
    return sum / weight;
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let texel = textureLoad(image, vec2<i32>(in.position.xy), 0);
    let at = in.position.xy - view.viewport.xy;
    // (écran partagé : la part des autres joueurs ne change pas)
    if (any(at < vec2<f32>(0.0)) || any(at >= view.viewport.zw)) {
        return texel;
    }
    var c = max(texel.rgb, vec3<f32>(0.0));
    if (finish.blur.z > 0.0) {
        c = blurred(at, at / view.viewport.zw, c);
    }
    let grey = vec3<f32>(0.2126, 0.7152, 0.0722);
    // (racine : à peu près la clarté que voit l'œil)
    c *= mix(finish.low.rgb, finish.high.rgb, sqrt(clamp(dot(c, grey), 0.0, 1.0)));
    let eye = sqrt(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)));
    let steep = mix(eye, eye * eye * (3.0 - 2.0 * eye), finish.low.w);
    c = steep * steep;
    c = max(mix(vec3<f32>(dot(c, grey)), c, 1.0 + finish.high.w), vec3<f32>(0.0));
    return vec4<f32>(c, texel.a);
}
