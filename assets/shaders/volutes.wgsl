// Fumées et flammes en volutes (src/fx/volutes.rs) : images d'une simulation,
// rejouées face à la caméra.
//
// Planche (8 x 8 images) : R = écart de lumière droite - gauche, V = lumière
// reçue d'en haut, B = chaleur, A = opacité. Une couche par effet :
// 0 explosion, 1 bouffée.

#import bevy_pbr::mesh_view_bindings::view

struct VoluteParams {
    // direction du soleil, style (1 réaliste, 2 voxel)
    sun_dir: vec4<f32>,
    sun: vec4<f32>,
    ambient: vec4<f32>,
};

@group(2) @binding(0) var<uniform> p: VoluteParams;
@group(2) @binding(1) var sheets: texture_2d_array<f32>;
@group(2) @binding(2) var sheets_sampler: sampler;

struct Vertex {
    // centre de la volute (monde)
    @location(0) center: vec3<f32>,
    @location(1) corner: vec2<f32>,
    // image (à virgule), couche
    @location(2) frame: vec2<f32>,
    // côté (négatif : retournée), rotation, nombre de gros carrés
    @location(3) shape: vec4<f32>,
    @location(4) tint: vec4<f32>,
};

struct Inter {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) frame: vec2<f32>,
    @location(2) @interpolate(flat) tint: vec4<f32>,
    // soleil vu dans l'image : droite, haut, vers la caméra ; gros carrés
    @location(3) @interpolate(flat) sun: vec4<f32>,
};

@vertex
fn vertex(v: Vertex) -> Inter {
    let size = abs(v.shape.x);
    let to_cam = normalize(view.world_position - v.center);
    var right = view.world_from_view[0].xyz;
    var up = view.world_from_view[1].xyz;
    var corner = v.corner;
    if (v.frame.y < 0.5) {
        // l'explosion reste debout, posée au sol
        up = vec3(0.0, 1.0, 0.0);
        right = normalize(cross(up, to_cam) + vec3(1e-5, 0.0, 0.0));
        corner.y += 0.5;
    } else if (p.sun_dir.w < 1.5) {
        // (style voxel : les carrés restent droits)
        let c = cos(v.shape.y);
        let s = sin(v.shape.y);
        let r = right * c + up * s;
        up = up * c - right * s;
        right = r;
    }
    let world = v.center + (right * corner.x + up * corner.y) * size;
    var out: Inter;
    out.position = view.clip_from_world * vec4(world, 1.0);
    // un peu en avant dans la profondeur : le volume enveloppe la voiture et
    // n'est pas coupé net par le sol
    let near = view.clip_from_world * vec4(world + to_cam * min(size * 0.22, 1.6), 1.0);
    if (near.w > 0.1) {
        out.position.z = near.z / near.w * out.position.w;
    }
    let side = sign(v.shape.x);
    out.uv = vec2(v.corner.x * side + 0.5, 0.5 - v.corner.y);
    out.frame = v.frame;
    out.tint = v.tint;
    out.sun = vec4(dot(p.sun_dir.xyz, right) * side, dot(p.sun_dir.xyz, up), dot(p.sun_dir.xyz, to_cam), v.shape.z);
    return out;
}

fn image(uv: vec2<f32>, n: f32, layer: i32, lod: f32) -> vec4<f32> {
    let i = clamp(n, 0.0, 63.0);
    // (à un demi-pixel des bords : pas de débordement sur l'image voisine)
    let e = 0.5 * exp2(lod) / 256.0;
    let q = (vec2(i % 8.0, floor(i / 8.0)) + clamp(uv, vec2(e), vec2(1.0 - e))) / 8.0;
    return textureSampleLevel(sheets, sheets_sampler, q, layer, lod);
}

fn linear(c: vec3<f32>) -> vec3<f32> {
    return pow(c, vec3(2.2));
}

@fragment
fn fragment(in: Inter) -> @location(0) vec4<f32> {
    let voxel = p.sun_dir.w > 1.5;
    let layer = i32(in.frame.y + 0.5);
    let texel = max(length(dpdx(in.uv)), length(dpdy(in.uv))) * 256.0;
    var lod = clamp(log2(max(texel, 1e-3)), 0.0, 4.0);
    var uv = in.uv;
    var bevel = 1.0;
    if (voxel) {
        let q = in.uv * in.sun.w;
        uv = (floor(q) + 0.5) / in.sun.w;
        lod = clamp(log2(256.0 / in.sun.w), 0.0, 4.0);
        // arête de chaque bloc : claire en haut, sombre en bas (de près)
        let f = fract(q);
        let near = 1.0 - smoothstep(0.10, 0.35, texel / 256.0 * in.sun.w);
        bevel = 1.0 + near * (0.16 * step(f.y, 0.14) - 0.16 * step(0.86, f.y) - 0.08 * step(0.88, f.x));
    }
    let n = floor(in.frame.x);
    let a = image(uv, n, layer, lod);
    let b = image(uv, n + 1.0, layer, lod);
    // mélange des deux images voisines, pesé par leur opacité
    let t = in.frame.x - n;
    let w = vec2(a.a * (1.0 - t), b.a * t) + 1e-5;
    var alpha = w.x + w.y;
    let c = (a.rgb * w.x + b.rgb * w.y) / (w.x + w.y);
    var side = c.r - 0.5;
    var top = c.g;
    var heat = c.b;
    if (voxel) {
        // peu de teintes, bords francs ; elle s'efface bloc par bloc
        let bite = fract(sin(dot(floor(uv * in.sun.w), vec2(12.99, 78.23))) * 43758.5);
        if (alpha * in.tint.a < 0.18 + 0.30 * bite) {
            discard;
        }
        alpha = select(0.80, 0.96, layer == 0);
        side = round(side * 6.0) / 6.0;
        top = round(top * 5.0) / 5.0;
        heat = round(heat * 9.0) / 9.0;
        // (pas de grands aplats rouge sombre : c'est déjà de la fumée)
        heat = select(0.0, heat, heat > 0.28);
    } else {
        // les parties fines s'en vont les premières : elle s'effiloche
        let gone = 1.0 - in.tint.a;
        alpha = smoothstep(gone * 0.55, 1.0, alpha + gone * 0.05) * in.tint.a;
        if (alpha < 0.004) {
            discard;
        }
    }
    // soleil : de côté, d'en haut ou d'en bas, de face, à contre-jour
    let s = in.sun;
    let lit = max(s.x, 0.0) * clamp(0.45 + side * 1.3, 0.0, 1.0)
        + max(-s.x, 0.0) * clamp(0.45 - side * 1.3, 0.0, 1.0)
        + max(s.y, 0.0) * top + max(-s.y, 0.0) * 0.25
        + max(s.z, 0.0) * 0.55 + max(-s.z, 0.0) * (1.0 - alpha) * 0.9;
    var col = in.tint.rgb * bevel * (p.ambient.rgb * (0.35 + 0.65 * top) + p.sun.rgb * lit * 1.5);
    if (layer == 0) {
        // feu : rouge sombre, orange, jaune, blanc
        let g = clamp((heat - 0.10) * 2.1, 0.0, 1.0);
        let fire = linear(clamp(vec3(g * 2.6, g * 1.6 - 0.12, g * 1.9 - 0.85), vec3(0.0), vec3(1.0)));
        col = max(col * (1.0 - g), fire * mix(bevel, 1.0, 0.5));
        alpha = max(alpha, min(alpha * (1.0 + g), 1.0));
    }
    return vec4(col, alpha);
}
