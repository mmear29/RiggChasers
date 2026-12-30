// Fumées et flammes en volutes (src/fx/volutes.rs) : images d'une simulation,
// rejouées face à la caméra.
//
// Planche (8 x 8 images) : R = écart de lumière droite - gauche, V = lumière
// reçue d'en haut, B = chaleur, A = opacité. Une couche par effet :
// 0 à 3 explosions, 4 bouffée, 5 à 7 flammes d'échappement (en boucle), 8 les
// quatre explosions vues d'en haut (un quart chacune), numérotées ici 8 à 11.

#import ring_racers::halo::shine
#import bevy_pbr::mesh_view_bindings::view

struct VoluteParams {
    // direction du soleil, style (1 réaliste, 2 voxel)
    sun_dir: vec4<f32>,
    sun: vec4<f32>,
    ambient: vec4<f32>,
};

const PUFF = 4;
const ABOVE = 8;

@group(2) @binding(0) var<uniform> p: VoluteParams;
@group(2) @binding(1) var sheets: texture_2d_array<f32>;
@group(2) @binding(2) var sheets_sampler: sampler;

struct Vertex {
    // centre de la volute (monde)
    @location(0) center: vec3<f32>,
    @location(1) corner: vec2<f32>,
    // image (à virgule), couche
    @location(2) frame: vec2<f32>,
    // côté (négatif : retournée), rotation, nombre de gros carrés, feu seulement
    // (pour une flamme : largeur pour une longueur de 1)
    @location(3) shape: vec4<f32>,
    @location(4) tint: vec4<f32>,
    // flamme : sa direction
    @location(5) axis: vec3<f32>,
};

struct Inter {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) frame: vec2<f32>,
    @location(2) @interpolate(flat) tint: vec4<f32>,
    // soleil vu dans l'image : droite, haut, vers la caméra ; gros carrés
    @location(3) @interpolate(flat) sun: vec4<f32>,
    @location(4) @interpolate(flat) fire_only: f32,
};

@vertex
fn vertex(v: Vertex) -> Inter {
    let size = abs(v.shape.x);
    let to_cam = normalize(view.world_position - v.center);
    var right = view.world_from_view[0].xyz;
    var up = view.world_from_view[1].xyz;
    var corner = v.corner;
    let layer = i32(v.frame.y + 0.5);
    // caméra qui regarde vers le bas : l'explosion a ses images vues d'en haut
    let above = layer < PUFF && view.world_from_view[2].y > 0.8;
    if (above) {
        // (face à la caméra, comme une bouffée)
    } else if (layer > PUFF) {
        // la flamme suit son pot, tournée le plus possible vers la caméra ;
        // vue dans l'axe, on lui garde quand même un peu de longueur
        let flat = v.axis - to_cam * dot(v.axis, to_cam);
        let long = length(flat);
        up = flat / max(long, 0.001) * max(long, 0.72);
        right = normalize(cross(up, to_cam) + vec3(1e-5, 0.0, 0.0));
        corner = vec2(corner.x * v.shape.w, corner.y + 0.43);
    } else if (layer < PUFF) {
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
    var ahead = min(size * 0.22, 1.6);
    if (layer < PUFF && v.shape.w > 0.5) {
        // (le feu perce à travers sa fumée)
        ahead = size * 0.42;
    }
    if (above) {
        // (elle monte bien plus haut que les voitures : elle les couvre)
        ahead = size * 0.45;
    }
    if (layer > PUFF) {
        // (une flamme qui vient vers la caméra est vraiment devant le sol)
        ahead = 0.25 + max(dot(v.axis, to_cam), 0.0) * max(corner.y, 0.0) * size;
    }
    let near = view.clip_from_world * vec4(world + to_cam * ahead, 1.0);
    if (near.w > 0.1) {
        out.position.z = near.z / near.w * out.position.w;
    }
    let side = sign(v.shape.x);
    out.uv = vec2(v.corner.x * side + 0.5, 0.5 - v.corner.y);
    out.frame = v.frame + vec2(0.0, select(0.0, f32(ABOVE), above));
    out.tint = v.tint;
    out.fire_only = v.shape.w;
    out.sun = vec4(dot(p.sun_dir.xyz, right) * side, dot(p.sun_dir.xyz, up), dot(p.sun_dir.xyz, to_cam), v.shape.z);
    return out;
}

fn image(uv: vec2<f32>, n: f32, layer: i32, lod: f32) -> vec4<f32> {
    let i = clamp(n, 0.0, 63.0);
    let above = layer >= ABOVE;
    let quarter = select(1.0, 0.5, above);
    // (à un demi-pixel des bords : pas de débordement sur l'image voisine)
    // (`lod` compte en images de 256 pixels ; elles peuvent être plus petites)
    let px = f32(textureDimensions(sheets).x) / 8.0 * quarter;
    let l = max(lod - log2(256.0 / px), 0.0);
    let e = 0.5 * exp2(l) / px;
    let q = (vec2(i % 8.0, floor(i / 8.0)) + clamp(uv, vec2(e), vec2(1.0 - e))) / 8.0;
    if (above) {
        let k = layer - ABOVE;
        return textureSampleLevel(sheets, sheets_sampler, (q + vec2(f32(k % 2), f32(k / 2))) * 0.5, ABOVE, l);
    }
    return textureSampleLevel(sheets, sheets_sampler, q, layer, l);
}

fn linear(c: vec3<f32>) -> vec3<f32> {
    return pow(c, vec3(2.2));
}

// Une flamme a un cœur clair et des bords orangés, parcourus de langues qui
// filent vers la pointe ; la droite a des anneaux de tuyère de fusée
fn jet_heat(uv: vec2<f32>, cells: vec2<f32>, n: f32, layer: i32, g: f32) -> f32 {
    // flou autour du carré : faible près des bords
    let i = floor(n);
    let around = image(uv, i, layer, 4.0).b * 0.5 + image(uv, i, layer, 5.0).b * 0.5;
    let core = smoothstep(0.10, 0.62, around);
    // (des tours entiers en 64 images : la boucle ne se voit pas)
    let turn = n / 64.0 * 6.2832;
    let x = (uv.x - 0.5) * 34.0;
    let y = uv.y * 26.0;
    let tongues = sin(y + turn * 7.0 + 2.2 * sin(x * 0.9 + turn * 2.0)) * sin(x * 1.3 + 1.6 * sin(y * 0.55 + turn * 4.0));
    var k = g * (0.42 + 0.58 * core) + 0.20 * tongues * (1.0 - 0.55 * core);
    if (layer == PUFF + 1) {
        k += 0.16 * sin(uv.y * 44.0) * core;
    }
    return clamp(round(k * 10.0) / 10.0, 0.12, 1.0);
}

@fragment
fn fragment(in: Inter) -> @location(0) vec4<f32> {
    let voxel = p.sun_dir.w > 1.5;
    let layer = i32(in.frame.y + 0.5);
    let jet = layer > PUFF && layer < ABOVE;
    // (gros carrés en largeur et en hauteur : une flamme est étroite)
    let cells = vec2(select(in.sun.w, max(round(in.sun.w * in.fire_only), 4.0), jet), in.sun.w);
    let texel = max(length(dpdx(in.uv)), length(dpdy(in.uv))) * 256.0;
    var lod = clamp(log2(max(texel, 1e-3)), 0.0, 4.0);
    var uv = in.uv;
    var bevel = 1.0;
    if (voxel) {
        let q = in.uv * cells;
        uv = (floor(q) + 0.5) / cells;
        lod = clamp(log2(256.0 / in.sun.w), 0.0, 4.0);
        // arête de chaque bloc : claire en haut, sombre en bas (de près)
        let f = fract(q);
        let near = 1.0 - smoothstep(0.10, 0.35, texel / 256.0 * in.sun.w);
        bevel = 1.0 + near * (0.16 * step(f.y, 0.14) - 0.16 * step(0.86, f.y) - 0.08 * step(0.88, f.x));
    }
    let n = floor(in.frame.x);
    let a = image(uv, n, layer, lod);
    let b = image(uv, select(n + 1.0, (n + 1.0) % 64.0, jet), layer, lod);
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
        let bite = fract(sin(dot(floor(uv * cells), vec2(12.99, 78.23))) * 43758.5);
        if (alpha * in.tint.a < 0.18 + 0.30 * bite) {
            discard;
        }
        alpha = select(0.96, 0.80, layer == PUFF);
        // (vue d'en haut : plus de nuances, c'est tout ce qui lui donne du relief)
        let steps = select(vec2(6.0, 5.0), vec2(14.0, 10.0), layer >= ABOVE);
        side = round(side * steps.x) / steps.x;
        top = round(top * steps.y) / steps.y;
        heat = round(heat * 9.0) / 9.0;
        // (pas de grands aplats rouge sombre : c'est déjà de la fumée)
        heat = select(0.0, heat, heat > 0.28);
        // feu seulement : les blocs froids s'en vont (la fumée est ailleurs)
        if (heat == 0.0 && (jet || in.fire_only > 0.5)) {
            discard;
        }
    } else {
        // les parties fines s'en vont les premières : elle s'effiloche
        let gone = 1.0 - in.tint.a;
        alpha = smoothstep(gone * 0.55, 1.0, alpha + gone * 0.05) * in.tint.a;
        if (alpha < 0.004) {
            discard;
        }
        if (jet || in.fire_only > 0.5) {
            alpha *= smoothstep(0.12, 0.35, heat);
        }
    }
    // soleil : de côté, d'en haut ou d'en bas, de face, à contre-jour
    let s = in.sun;
    var lit = max(s.x, 0.0) * clamp(0.45 + side * 1.3, 0.0, 1.0)
        + max(-s.x, 0.0) * clamp(0.45 - side * 1.3, 0.0, 1.0)
        + max(s.y, 0.0) * top + max(-s.y, 0.0) * 0.25
        + max(s.z, 0.0) * 0.55 + max(-s.z, 0.0) * (1.0 - alpha) * 0.9;
    if (layer >= ABOVE) {
        // le soleil est presque derrière la caméra : tout serait du même gris ;
        // on éclaire les bosses d'un côté, comme sur une carte en relief
        lit = clamp(0.05 + 0.85 * top * top + 1.5 * side, 0.0, 1.5);
        top = top * top;
    }
    var col = in.tint.rgb * bevel * (p.ambient.rgb * (0.35 + 0.65 * top) + p.sun.rgb * lit * 1.5);
    if (layer != PUFF) {
        // feu : rouge sombre, orange, jaune, blanc
        var g = clamp((heat - 0.10) * 2.1, 0.0, 1.0);
        if (jet) {
            g = jet_heat(uv, cells, in.frame.x, layer, g);
        }
        var fire = linear(clamp(vec3(g * 2.6, g * 1.6 - 0.12, g * 1.9 - 0.85), vec3(0.0), vec3(1.0)));
        if (jet) {
            // dard bleuté à la sortie du pot, plus long sur la flamme droite
            let base = select(0.80, 0.66, layer == PUFF + 1);
            fire = mix(fire, vec3(0.16, 0.42, 1.0) * (0.35 + 0.65 * g), smoothstep(base, 0.93, uv.y) * 0.8);
        }
        col = max(col * (1.0 - g), shine(fire) * mix(bevel, 1.0, 0.5));
        alpha = max(alpha, min(alpha * (1.0 + g), 1.0));
    }
    return vec4(col, alpha);
}
