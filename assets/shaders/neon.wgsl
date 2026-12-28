// Style néon (src/fx/neon.rs) : nuit violette, contours qui brillent, carreaux
// de lumière au sol, de la couleur du sol. Le HUD est dessiné après.

#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
#import bevy_render::view::View

struct Neon {
    // épaisseur des traits (pour 1080 points de haut), carreaux (m), lueur, clarté du sol
    main: vec4<f32>,
    // planète : rotation (quaternion) du monde vers elle ; centre et rayon (0 : plat)
    turn: vec4<f32>,
    planet: vec4<f32>,
    // voitures et camion, gardés clairs : milieu, rayon
    lit: array<vec4<f32>, 16>,
    // leur haut, et la hauteur du bas de leurs roues
    ups: array<vec4<f32>, 16>,
}

@group(0) @binding(0) var image: texture_2d<f32>;
// (sans « sampler » : DirectX 12 n'en a que 2048, presque tous pris par les matières)
@group(0) @binding(1) var<uniform> view: View;
@group(0) @binding(2) var<uniform> neon: Neon;
#ifdef MULTISAMPLED
@group(0) @binding(3) var depth: texture_depth_multisampled_2d;
#else
@group(0) @binding(3) var depth: texture_depth_2d;
#endif

const GREY = vec3<f32>(0.2126, 0.7152, 0.0722);

fn inside(at: vec2<f32>) -> vec2<f32> {
    return clamp(at, vec2<f32>(0.5), view.viewport.zw - 0.5);
}
fn eye(c: vec3<f32>) -> vec3<f32> {
    return pow(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
}
fn light(c: vec3<f32>) -> vec3<f32> {
    return pow(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
}
// Couleur (comme l'œil la voit) ; a : ce que la fumée laisse voir (1 : pas de fumée)
fn color_at(at: vec2<f32>) -> vec4<f32> {
    let c = textureLoad(image, vec2<i32>(view.viewport.xy + inside(at)), 0);
    return vec4(eye(c.rgb), clamp(c.a, 0.0, 1.0));
}
// (1 tout près, 0 au ciel ; droite le long d'une surface plate)
fn depth_at(at: vec2<f32>) -> f32 {
    return textureLoad(depth, vec2<i32>(view.viewport.xy + inside(at)), 0);
}
fn world_at(at: vec2<f32>, z: f32) -> vec3<f32> {
    let ndc = vec2(at.x / view.viewport.z * 2.0 - 1.0, 1.0 - at.y / view.viewport.w * 2.0);
    let h = view.world_from_clip * vec4(ndc, z, 1.0);
    return h.xyz / h.w;
}

// Trait à cet endroit, 0 à 1 : la profondeur casse. Le long d'une surface plate
// elle avance tout droit, même vue de biais : pas de faux traits sur la route
fn line(at: vec2<f32>, w: f32) -> f32 {
    let c = depth_at(at);
    let l = depth_at(at - vec2(w, 0.0));
    let r = depth_at(at + vec2(w, 0.0));
    let u = depth_at(at - vec2(0.0, w));
    let d = depth_at(at + vec2(0.0, w));
    let near = max(c, max(max(l, r), max(u, d)));
    if (near <= 0.0) {
        return 0.0;
    }
    let bend = max(abs(l + r - 2.0 * c), abs(u + d - 2.0 * c)) / near;
    // (au loin, seulement les grandes silhouettes)
    let far = view.clip_from_view[3][2] / near;
    let least = 0.010 + 0.0006 * far;
    // (tracé sur l'objet, jamais sur ce qu'il y a derrière)
    return smoothstep(least, least * 2.2, bend) * (1.0 - smoothstep(120.0, 260.0, far)) * (1.0 - smoothstep(0.02, 0.05, (near - c) / near));
}

// Voit-on vraiment ce trait ? Un feu ou une fumée en images ne comptent pas dans
// la profondeur : derrière, les couleurs ne changent plus d'un côté à l'autre
fn seen(at: vec2<f32>, w: f32) -> f32 {
    let r = w * 1.5 + 0.5;
    let x = abs(color_at(at - vec2(r, 0.0)).rgb - color_at(at + vec2(r, 0.0)).rgb);
    let y = abs(color_at(at - vec2(0.0, r)).rgb - color_at(at + vec2(0.0, r)).rgb);
    let gap = max(x, y);
    return smoothstep(0.05, 0.14, max(gap.r, max(gap.g, gap.b)));
}

// La couleur de l'objet, poussée à fond (gris : bleu électrique)
fn hot(c: vec3<f32>) -> vec3<f32> {
    let top = max(c.r, max(c.g, c.b));
    let low = min(c.r, min(c.g, c.b));
    let pure = (c - low) / max(top - low, 0.001);
    return mix(vec3(0.25, 0.75, 1.0), pure, smoothstep(0.08, 0.3, (top - low) / max(top, 0.02)));
}

// Flammes, phares, néons : déjà lumineux, ils restent tels quels
fn fire(c: vec3<f32>) -> vec3<f32> {
    let top = max(c.r, max(c.g, c.b));
    let low = min(c.r, min(c.g, c.b));
    let flame = smoothstep(0.55, 0.85, c.r) * smoothstep(0.30, 0.55, c.r - c.b) * smoothstep(0.05, 0.2, c.g - c.b);
    let lamp = smoothstep(0.93, 1.0, top) * smoothstep(0.35, 0.6, top - low);
    return c * max(flame * smoothstep(0.85, 0.97, top), lamp);
}

fn glow(at: vec2<f32>, px: f32) -> vec3<f32> {
    var sum = vec3(0.0);
    for (var i = 0; i < 12; i++) {
        let a = f32(i) * 2.39996;
        let q = at + vec2(cos(a), sin(a)) * (2.0 + f32(i) * 1.15) * px;
        let e = line(q, max(1.5 * px, 1.0));
        if (e > 0.0) {
            let c = color_at(q);
            sum += hot(c.rgb) * e * c.a * seen(q, 1.0) * (1.0 - f32(i) / 14.0);
        }
    }
    return sum / 12.0 * neon.main.z;
}

// Le sol sous un point : place sur les carreaux (x, y), hauteur (z), et combien
// les carreaux se resserrent (w : 1 partout, sauf vers deux points de la planète)
fn on_ground(p: vec3<f32>) -> vec4<f32> {
    if (neon.planet.w <= 0.0) {
        return vec4(p.x, p.z, p.y, 1.0);
    }
    let v = p - neon.planet.xyz;
    let far = length(v);
    let q = neon.turn;
    let d = (v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v)) / far;
    // (les lignes suivent les deux routes, d'un pôle à l'autre)
    return vec4(atan2(d.x, d.y) * neon.planet.w, asin(clamp(d.z, -1.0, 1.0)) * neon.planet.w, far - neon.planet.w, sqrt(max(1.0 - d.z * d.z, 0.0)));
}

fn picture(at: vec2<f32>, px: f32, c: vec3<f32>) -> vec3<f32> {
    let z = depth_at(at);
    let l = dot(c, GREY);
    let shine = glow(at, px);
    if (z <= 0.0) {
        // le ciel : ses formes restent, en violet, plus rose vers l'horizon
        let down = at.y / view.viewport.w;
        let night = mix(vec3(0.05, 0.02, 0.16), vec3(0.62, 0.10, 0.48), smoothstep(0.0, 0.42, down));
        return max(night * (0.45 + 0.8 * l) + shine * 0.7, fire(c));
    }
    let p = world_at(at, z);
    let away = length(p - view.world_position);
    // tourné vers le haut et pas trop haut : le sol, bosses comprises
    let g = on_ground(p);
    var up_way = vec3(0.0, 1.0, 0.0);
    if (neon.planet.w > 0.0) {
        up_way = normalize(p - neon.planet.xyz);
    }
    let side = at + vec2(1.0, 0.0);
    let below = at + vec2(0.0, 1.0);
    let n = cross(world_at(side, max(depth_at(side), 1e-6)) - p, world_at(below, max(depth_at(below), 1e-6)) - p);
    let up = smoothstep(0.6, 0.85, abs(dot(n, up_way)) / max(length(n), 1e-9));
    var lit = 0.0;
    for (var i = 0; i < 16; i++) {
        let s = neon.lit[i];
        if (s.w > 0.0) {
            // (jamais le sol autour d'elle, même sur une bosse : tourné vers le haut, et
            // plus bas que le capot)
            let away_from = length(p - s.xyz);
            let over = dot(p, neon.ups[i].xyz) - neon.ups[i].w - 0.08 * away_from;
            lit = max(lit, (1.0 - smoothstep(s.w * 0.9, s.w * 1.1, away_from)) * smoothstep(0.02, 0.10, over) * (1.0 - up * smoothstep(0.65, 0.45, over)));
        }
    }
    let hill = 0.9 + 0.06 * away;
    let ground = max(smoothstep(0.35, 0.15, abs(g.z)), up * smoothstep(hill * 1.3, hill, abs(g.z))) * (1.0 - lit);
    let bright = lit;

    let color = hot(c);
    var out = mix(mix(vec3(l) * vec3(0.42, 0.25, 0.75), c, 0.5) * neon.main.w, c * 1.05, bright);
    if (neon.main.y > 0.0) {
        // (largeur d'un point de l'image, au sol)
        let slant = away / max(abs(dot(view.world_position - p, up_way)), 0.3);
        let point = away * 2.0 / (view.clip_from_view[1][1] * view.viewport.w);
        let q = abs(fract(g.xy / neon.main.y + 0.5) - 0.5) * neon.main.y * vec2(g.w, 1.0);
        let wide = 0.045 + point * sqrt(slant);
        let t = max(1.0 - smoothstep(wide * 0.5, wide * 1.5, q.x), 1.0 - smoothstep(wide * 0.5, wide * 1.5, q.y));
        out += color * t * ground * 0.75 * (1.0 - smoothstep(40.0, 130.0, away)) * smoothstep(0.08, 0.25, l) * smoothstep(0.1, 0.4, g.w);
    }
    // au loin, tout se perd dans le violet (sauf les voitures)
    let far = view.clip_from_view[3][2] / z;
    out = mix(out, vec3(0.30, 0.07, 0.34), 0.75 * smoothstep(60.0, 420.0, far) * (1.0 - 0.7 * bright));
    let w = max(neon.main.x * px, 1.0);
    out = mix(out, mix(color, vec3(1.0), 0.35), line(at, w) * seen(at, w) * 0.95);
    return max(out + shine, fire(c));
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let texel = textureLoad(image, vec2<i32>(in.position.xy), 0);
    let at = in.position.xy - view.viewport.xy;
    // (écran partagé : la part des autres joueurs ne change pas)
    if (any(at < vec2<f32>(0.0)) || any(at >= view.viewport.zw)) {
        return texel;
    }
    let c = eye(texel.rgb);
    let clear = clamp(texel.a, 0.0, 1.0);
    // la fumée cache tout ce qui est derrière elle, contours et carreaux compris
    let smoke = max(c * vec3(0.72, 0.62, 0.95) + vec3(0.05, 0.02, 0.09), fire(c));
    var out = smoke;
    if (clear > 0.01) {
        out = mix(smoke, picture(at, view.viewport.w / 1080.0, c), clear);
    }
    return vec4(light(out), 1.0);
}
