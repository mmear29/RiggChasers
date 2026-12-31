// La mer de nuages sous la cité volante : de grosses bosses qui roulent,
// éclairées par le soleil bas, en gros pixels. Des éclairs roses au fond.
//
// Sommet : uv = (hauteur au-dessus de ce qui est dessous en m, part des bosses).

#import bevy_pbr::{
    forward_io::{Vertex, VertexOutput},
    mesh_functions,
    mesh_view_bindings::{globals, view},
    view_transformations::position_world_to_clip,
}

struct Clouds {
    // vitesse, éclairs
    params: vec4<f32>,
    // direction du soleil
    sun: vec4<f32>,
    // dessus et creux des nuages
    light: vec4<f32>,
    dark: vec4<f32>,
}
@group(2) @binding(0) var<uniform> clouds: Clouds;

// (la couleur de l'horizon peint)
const FAR: vec3<f32> = vec3(0.130, 0.105, 0.345);

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x * 7.31);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    var f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}

// bourrelets : 0 dans les creux, 1 au sommet
fn swell(p: vec2<f32>, t: f32) -> f32 {
    let q = p + vec2(t * 1.1, t * 0.55);
    let big = noise(q * 0.045);
    let mid = 1.0 - abs(noise(q * 0.115 + vec2(t * 0.03, 9.0)) * 2.0 - 1.0);
    return big * 0.62 + mid * 0.38;
}

@vertex
fn vertex(v: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let world = mesh_functions::get_world_from_local(v.instance_index);
    var p = mesh_functions::mesh_position_local_to_world(world, vec4(v.position, 1.0)).xyz;
    p.y += v.uv.y * (swell(p.xz, globals.time * clouds.params.x) - 0.45) * 3.4;
    out.world_position = vec4(p, 1.0);
    out.position = position_world_to_clip(p);
    out.world_normal = vec3(0.0, 1.0, 0.0);
    out.uv = v.uv;
#ifdef VERTEX_COLORS
    out.color = v.color;
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = v.instance_index;
#endif
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let t = globals.time * clouds.params.x;
    let at = in.world_position.xz;
    let eye = view.world_position - in.world_position.xyz;
    let away = length(eye);
    // gros cubes de 80 cm (plus gros au loin, sinon ça scintille)
    let wide = max(fwidth(at.x), fwidth(at.y));
    let pixel = 0.8 * exp2(clamp(ceil(log2(max(wide * 1.2, 0.001) / 0.8)), 0.0, 6.0));
    let p = (floor(at / pixel) + 0.5) * pixel;
    let near = 1.0 - smoothstep(70.0, 320.0, away);

    let h = swell(p, t);
    // face au soleil ou à l'ombre : la bosse monte-t-elle vers lui ?
    let sun = normalize(clouds.sun.xz + vec2(0.0001, 0.0));
    let slope = h - swell(p + sun * 3.2, t);
    let fluff = noise(p * 0.42 + vec2(t * 0.35, 0.0)) - 0.5;
    var k = 0.16 + h * 0.95 + slope * 2.1 + fluff * 0.24 * near;
    // par paliers, comme des couches de cubes
    let steps = 7.0;
    k = clamp((floor(k * steps + 0.25 * hash(p)) + 0.5) / steps, 0.0, 1.0);
    var c = mix(clouds.dark.rgb * 0.62, clouds.light.rgb, k);
    // creux profonds : on devine le vide violet
    c = mix(FAR * 0.8, c, smoothstep(0.12, 0.30, h));
    // liseré doré du côté du soleil
    c += vec3(0.34, 0.17, 0.04) * smoothstep(0.05, 0.16, slope) * near;

    // ombre de la plateforme et des bords
    c *= mix(0.50, 1.0, smoothstep(-0.8, 5.5, in.uv.x));

    // de loin en loin, un éclair rose au fond d'un nuage
    let cell = floor(p / 46.0);
    let beat = floor(globals.time * 0.9 + hash(cell) * 30.0);
    let lit = step(0.955, hash(cell + beat * 7.0));
    let flash = lit * (0.55 + 0.45 * sin(globals.time * 34.0)) * (1.0 - fract(globals.time * 0.9 + hash(cell) * 30.0));
    let core = 1.0 - smoothstep(6.0, 22.0, distance(p, (cell + 0.5) * 46.0));
    c += vec3(0.75, 0.32, 0.85) * flash * core * (1.15 - h) * clouds.params.y;

    // l'air du large
    c = mix(c, FAR, 1.0 - exp(-max(away - 60.0, 0.0) / 620.0));
    return vec4(c, 1.0);
}
