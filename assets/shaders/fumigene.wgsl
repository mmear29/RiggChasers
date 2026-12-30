// Fumée volumétrique en blocs (src/fx/smoke_render.rs) : chaque pixel avance
// de bloc en bloc le long de son rayon, saute les zones vides, et empile les
// blocs de fumée jusqu'à ne plus voir au travers (ou toucher le décor).

#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput
#import bevy_render::view::View

struct Params {
    sun_dir: vec4<f32>,  // w : côté d'une case
    sun: vec4<f32>,      // w : opacité par mètre
    ambient: vec4<f32>,  // w : blocs affichés par case
    more: vec4<f32>,     // irrégularité des bords, opacité des fumées légères devant sa voiture, trou en vue de haut
    lo: vec4<f32>,       // w : distance dégagée devant la caméra
    hi: vec4<f32>,       // w : relief des blocs
    bend: vec4<f32>,     // sphère : la voiture (x, z), courbure du sol (0 : plat)
}

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> p: Params;
@group(0) @binding(2) var table: texture_3d<u32>;
@group(0) @binding(3) var atlas: texture_3d<f32>;
@group(0) @binding(4) var smooth_sampler: sampler;
#ifdef MULTISAMPLED
@group(0) @binding(5) var depth: texture_depth_multisampled_2d;
#else
@group(0) @binding(5) var depth: texture_depth_2d;
#endif

// couleur et chaleur, multipliées par la densité
@group(0) @binding(6) var tint: texture_3d<f32>;

const TABLE = vec3<i32>(128, 16, 128);

fn hash(v: vec3<i32>) -> f32 {
    var h = u32(v.x) * 374761393u + u32(v.y) * 668265263u + u32(v.z) * 2147483647u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    h = (h ^ (h >> 16u)) * 2246822519u;
    return f32((h >> 8u) & 0xffffu) / 65535.0;
}

// Où est rangé le paquet (-1 : pas de fumée là ; -2 : ni dans tout le bloc de
// 4 x 4 x 4 paquets autour)
fn slot_of(brick: vec3<i32>) -> i32 {
    let n = i32(textureLoad(table, ((brick % TABLE) + TABLE) % TABLE, 0).r);
    return select(n - 1, -2, n == 65535);
}

fn place(slot: i32, local: vec3<f32>) -> vec3<f32> {
    let shelf = vec3<f32>(vec3<i32>(slot % 16, (slot / 16) % 16, slot / 256) * 10);
    return (shelf + 1.0 + local) / vec3<f32>(textureDimensions(atlas));
}

// Densité, et la part qui est un nuage épais
fn density_in(slot: i32, local: vec3<f32>) -> vec2<f32> {
    return textureSampleLevel(atlas, smooth_sampler, place(slot, local), 0.0).rg;
}

fn density(pos: vec3<f32>) -> f32 {
    let c = pos / p.sun_dir.w;
    let brick = floor(c / 8.0);
    let slot = slot_of(vec3<i32>(brick));
    if slot < 0 {
        return 0.0;
    }
    return density_in(slot, c - brick * 8.0).r;
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(in.position.xy);
    let uv = (in.position.xy - view.viewport.xy) / view.viewport.zw;
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let eye = view.world_position;
    let far = view.world_from_clip * vec4<f32>(ndc, 0.01, 1.0);
    let dir = normalize(far.xyz / far.w - eye);
    // (jamais tout à fait parallèle à une face)
    let ray = select(dir, vec3<f32>(1e-5), abs(dir) < vec3<f32>(1e-5));
    let inv = 1.0 / ray;

    // Le rayon ne sert que dans la boîte qui contient la fumée...
    let a = (p.lo.xyz - eye) * inv;
    let b = (p.hi.xyz - eye) * inv;
    let enter = min(a, b);
    let leave = max(a, b);
    var t = max(max(enter.x, max(enter.y, enter.z)), 0.0);
    var end = min(leave.x, min(leave.y, leave.z));
    if t >= end {
        discard;
    }
    // ... et devant le décor
    let z = textureLoad(depth, pixel, 0);
    if z > 0.0 {
        let hit = view.world_from_clip * vec4<f32>(ndc, z, 1.0);
        end = min(end, distance(hit.xyz / hit.w, eye));
    }
    if t >= end {
        discard;
    }

    let cell = p.sun_dir.w;
    let block = cell / max(p.ambient.w, 1.0);
    let brick_size = cell * 8.0;
    let clear = p.lo.w;
    // vue de haut : la voiture est au milieu de l'image, la fumée s'éclaircit
    // seulement au-dessus d'elle
    let ahead = -view.world_from_view[2].xyz;
    let from_top = smoothstep(0.75, 0.92, -ahead.y);
    let off_axis = length(cross(dir, ahead));
    var color = vec3<f32>(0.0);
    var seen = 1.0; // ce qui passe encore à travers
    var normal = -sign(ray) * vec3<f32>(vec3<f32>(enter.x, enter.y, enter.z) == vec3<f32>(t));
    t += 1e-3;

    for (var i = 0; i < 260 && t < end && seen > 0.02; i++) {
        // (sphère : la fumée est rangée à plat, le rayon s'y courbe donc)
        let along = eye + ray * t;
        let aside = along.xz - p.bend.xy;
        let pos = along + vec3(0.0, dot(aside, aside) * 0.5 * p.bend.z, 0.0);
        let slant = vec3(ray.x, ray.y + dot(aside, ray.xz) * p.bend.z, ray.z);
        let way = select(slant, vec3<f32>(1e-5), abs(slant) < vec3<f32>(1e-5));
        let brick = floor(pos / brick_size);
        let slot = slot_of(vec3<i32>(brick));
        // rien ici : on saute tout le paquet
        let size = select(select(block, brick_size, slot < 0), brick_size * 4.0, slot < -1);
        let id = floor(pos / size);
        let away = t + ((id + step(vec3<f32>(0.0), way)) * size - pos) / way;
        let next = min(away.x, min(away.y, away.z));
        if slot >= 0 {
            let v = vec3<i32>(id);
            let mid = (id + 0.5) * block;
            let r = hash(v);
            let lump = hash(v >> vec3<u32>(1u)) * 0.6 + r * 0.4;
            let local = mid / cell - brick * 8.0;
            let dv = density_in(slot, local);
            let d = dv.x;
            // bords irréguliers : chaque bloc disparaît à sa propre densité
            let limit = 0.12 + p.more.x * lump;
            let solid = smoothstep(limit, limit + 0.18, d);
            if solid > 0.0 {
                let len = min(next, end) - t;
                // (un bloc entamé d'un coin compte presque comme un bloc entier)
                var k = 1.0 - exp(-p.sun.w * solid * (len + block * 0.5));
                // on voit sa voiture dans sa propre fumée
                // (à travers une fumée légère aussi, mais elle reste visible)
                let thick = clamp(dv.y / max(d, 0.001), 0.0, 1.0);
                k *= mix(mix(p.more.y, 0.025, thick), 1.0, smoothstep(clear - 1.0, clear + 0.8, t));
                k *= mix(smoothstep(1.2, 5.0, t), 1.0, thick);
                let hole = from_top * (1.0 - smoothstep(p.more.z * 0.6, p.more.z * 1.5 + 0.01, off_axis * t));
                k *= mix(1.0, mix(p.more.y, 0.05, thick), hole);
                // lumière : face du bloc, et fumée entre lui et le soleil
                let s = p.sun_dir.xyz;
                // (pas la peine de l'affiner pour un bloc qu'on devine à peine)
                var shade = 1.8;
                var above = d;
                if k * seen > 0.04 {
                    shade = density(mid + s * 1.0) * 1.5 + density(mid + s * 2.8) * 2.1;
                    above = density(mid + vec3<f32>(0.0, 1.2, 0.0));
                }
                let sunny = exp(-shade * 0.75) * (0.45 + 0.55 * max(dot(normal, s), 0.0));
                let sky = (0.72 + 0.28 * normal.y) * (1.0 - 0.35 * above);
                // arêtes un peu plus sombres : on lit les blocs
                let on = fract(pos / block + normal * 0.5);
                let edge = min(on, 1.0 - on) + abs(normal);
                let rim = smoothstep(0.0, 0.10, min(edge.x, min(edge.y, edge.z)));
                let ink = 1.0 - p.hi.w * (1.0 - rim) * smoothstep(40.0, 12.0, t);
                let look = textureSampleLevel(tint, smooth_sampler, place(slot, local), 0.0) / max(d, 0.004);
                let own = pow(clamp(look.rgb, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
                var lit = own * (0.94 + 0.12 * r) * ink * (p.ambient.rgb * 0.75 * sky + p.sun.rgb * 0.62 * sunny);
                // braises : la fumée encore brûlante rougeoie
                let glow = clamp((look.a - 0.35 + 0.25 * (r - 0.5)) * 1.6, 0.0, 1.0);
                lit = mix(lit, pow(clamp(vec3<f32>(glow * 2.4, glow * 1.5 - 0.15, glow * 1.6 - 0.9), vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2)), min(glow * 1.5, 1.0));
#ifdef HALO
                // (assez chaude pour éclairer autour d'elle : voir halo.wgsl)
                lit *= 1.0 + view.color_grading.post_saturation * smoothstep(0.55, 0.9, glow);
#endif
                color += lit * k * seen;
                seen *= 1.0 - k;
            }
        }
        normal = -sign(way) * vec3<f32>(away == vec3<f32>(next));
        t = max(next, t) + 1e-3;
    }
    if seen > 0.999 {
        discard;
    }
    return vec4<f32>(color, 1.0 - seen);
}
