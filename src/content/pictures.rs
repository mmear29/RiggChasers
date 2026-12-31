//! Petites images d'objets (jantes, chapeaux, emotes) calculées par le code d'après
//! leur maillage, sans la carte graphique.

use crate::*;
use bevy::render::mesh::VertexAttributeValues;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// Côté d'une image (pixels)
const PICTURE: usize = 128;

/// Un maillage, et la couleur d'une de ses faces d'après celle de ses sommets
/// et sa pente
pub(crate) type Subject<'a> = (Mesh, &'a dyn Fn([f32; 4], Vec3) -> [f32; 3]);

/// Vu depuis +x (à l'écran : -z à droite, +y en haut), après la rotation
/// `turn` ; cadré tout seul
pub(crate) fn photo(subjects: &[Subject], turn: Quat) -> Vec<u8> {
    const FINE: usize = 3;
    let size = PICTURE * FINE;
    let mut seen = vec![([0.0_f32; 4], f32::MIN); size * size];
    let points = |mesh: &Mesh| -> Vec<Vec3> {
        match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(VertexAttributeValues::Float32x3(p)) => p.iter().map(|p| turn * Vec3::from(*p)).collect(),
            _ => Vec::new(),
        }
    };
    let all: Vec<Vec<Vec3>> = subjects.iter().map(|s| points(&s.0)).collect();
    let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
    for p in all.iter().flatten() {
        let p = Vec2::new(-p.z, -p.y);
        (lo, hi) = (lo.min(p), hi.max(p));
    }
    let (middle, reach) = ((lo + hi) * 0.5, ((hi - lo) * 0.5).max_element().max(1e-3));
    let scale = size as f32 * 0.49 / reach;
    for ((mesh, paint), pos) in subjects.iter().zip(&all) {
        let (Some(VertexAttributeValues::Float32x3(nrm)), Some(VertexAttributeValues::Float32x4(col)), Some(idx)) =
            (mesh.attribute(Mesh::ATTRIBUTE_NORMAL), mesh.attribute(Mesh::ATTRIBUTE_COLOR), mesh.indices())
        else {
            continue;
        };
        let idx: Vec<usize> = idx.iter().collect();
        for t in idx.chunks_exact(3) {
            let normal = turn * Vec3::from(nrm[t[0]]);
            if normal.x < 0.05 {
                continue;
            }
            let p = [0, 1, 2].map(|k| (Vec2::new(-pos[t[k]].z, -pos[t[k]].y) - middle) * scale + size as f32 * 0.5);
            let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
            if area.abs() < 1e-6 {
                continue;
            }
            let c = paint(col[t[0]], normal);
            let (lo, hi) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
            for y in lo.y.max(0.0) as usize..=(hi.y.max(0.0) as usize).min(size - 1) {
                for x in lo.x.max(0.0) as usize..=(hi.x.max(0.0) as usize).min(size - 1) {
                    let at = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let w = [(p[2] - p[1]).perp_dot(at - p[1]) / area, (p[0] - p[2]).perp_dot(at - p[2]) / area, (p[1] - p[0]).perp_dot(at - p[0]) / area];
                    if w.iter().any(|v| *v < -1e-4) {
                        continue;
                    }
                    let high = (0..3).map(|k| w[k] * pos[t[k]].x).sum::<f32>();
                    let cell = &mut seen[y * size + x];
                    if high > cell.1 {
                        *cell = ([c[0], c[1], c[2], 1.0], high);
                    }
                }
            }
        }
    }
    let mut out = Vec::with_capacity(PICTURE * PICTURE * 4);
    for y in 0..PICTURE {
        for x in 0..PICTURE {
            let mut sum = [0.0; 4];
            for k in 0..FINE * FINE {
                let c = seen[(y * FINE + k / FINE) * size + x * FINE + k % FINE].0;
                (0..4).for_each(|i| sum[i] += c[i]);
            }
            let a = sum[3].max(1e-6);
            let c = Color::linear_rgb(sum[0] / a, sum[1] / a, sum[2] / a).to_srgba().to_u8_array_no_alpha();
            out.extend([c[0], c[1], c[2], (sum[3] / (FINE * FINE) as f32 * 255.0) as u8]);
        }
    }
    out
}

/// L'image prête à afficher (gardée aussi en mémoire : sinon egui l'oublie)
fn add(images: &mut Assets<Image>, data: &[u8]) -> Handle<Image> {
    let size = Extent3d { width: PICTURE as u32, height: PICTURE as u32, depth_or_array_layers: 1 };
    images.add(Image::new(size, TextureDimension::D2, data.to_vec(), TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default()))
}

/// Image d'une jante (place dans `RIMS`), calculée une seule fois
pub(crate) fn rim_picture(images: &mut Assets<Image>, n: usize) -> Handle<Image> {
    static MADE: [std::sync::OnceLock<Vec<u8>>; RIMS.len()] = [const { std::sync::OnceLock::new() }; RIMS.len()];
    add(images, MADE[n].get_or_init(|| rim_photo(n as u8)))
}

/// Image d'un chapeau (place dans `HATS`)
pub(crate) fn hat_picture(images: &mut Assets<Image>, n: usize) -> Handle<Image> {
    static MADE: [std::sync::OnceLock<Vec<u8>>; HATS.len()] = [const { std::sync::OnceLock::new() }; HATS.len()];
    add(images, MADE[n].get_or_init(|| hat_photo(n as u8 + 1)))
}

/// Image d'une emote (place dans `EMOTES`)
pub(crate) fn emote_picture(images: &mut Assets<Image>, n: usize) -> Handle<Image> {
    static MADE: [std::sync::OnceLock<Vec<u8>>; EMOTES.len()] = [const { std::sync::OnceLock::new() }; EMOTES.len()];
    add(images, MADE[n].get_or_init(|| emote_photo(n)))
}

/// Image d'un fond de garage (place dans `ROOMS`)
pub(crate) fn room_picture(images: &mut Assets<Image>, n: usize) -> Handle<Image> {
    static MADE: [std::sync::OnceLock<Vec<u8>>; ROOMS.len()] = [const { std::sync::OnceLock::new() }; ROOMS.len()];
    add(images, MADE[n].get_or_init(|| room_photo(n)))
}

pub(crate) fn gift_picture(images: &mut Assets<Image>, gift: Gift) -> Handle<Image> {
    match gift {
        Gift::Rim(id) => rim_picture(images, rim_index(id).unwrap_or(0) as usize),
        Gift::Hat(name) => hat_picture(images, HATS.iter().position(|h| *h == name).unwrap_or(0)),
        Gift::Emote(id) => emote_picture(images, emote_index(id).unwrap_or(1) as usize - 1),
        Gift::Room(id) => room_picture(images, room_index(id).unwrap_or(0) as usize),
    }
}
