//! Jonctions entre la piste d'origine, qui se creuse, et les routes ajoutées
//! au pinceau, qui ne bougent pas : une paroi de terre ferme le trou (ou la
//! bosse) qui s'ouvre entre les deux. Purement visuel : la hauteur du sol sous
//! les roues ne change pas.

use crate::*;

/// Hauteur d'une couche de terre (m) : celle d'un voxel
const LAYER: f32 = 0.15;
/// En dessous (m), rien ne s'est ouvert : pas de paroi
const LEAST: f32 = 0.004;

/// La paroi d'un morceau de piste (son numéro), des deux côtés
#[derive(Component)]
pub(crate) struct SeamWall(pub(crate) usize);

/// Une route ajoutée touche-t-elle le bord de la piste (`side` : -1 dedans,
/// 1 dehors) à cette colonne ?
fn joined(t: &Terrain, mask: &PaintMask, ia: usize, side: f32) -> bool {
    let lay = &t.layout;
    let a = (ia % t.na) as f32 * TAU / t.na as f32;
    mask.added(lay.point(a, lay.mid_r + side * (lay.half_w + 0.3)))
}

/// Ce point est-il sur une route ajoutée ? Juste contre la piste, la grille
/// du pinceau peut encore répondre « piste » : on regarde alors un peu plus loin
/// (sinon un éclat du décor reste visible à la jonction)
pub(crate) fn on_added(lay: &TrackLayout, mask: &PaintMask, p: Vec2) -> bool {
    if mask.added(p) {
        return true;
    }
    let (u, r) = lay.uv(p);
    let off = r - lay.mid_r;
    off.abs() > lay.half_w && off.abs() < lay.half_w + 0.3 && mask.added(lay.point(u, r + off.signum() * 0.25))
}

/// Un point du bord des routes ajoutées qui déborde sur la piste : ramené
/// juste à l'intérieur du bord de la piste, là où descend la paroi
pub(crate) fn snap_to_edge(lay: &TrackLayout, p: Vec2) -> Vec2 {
    let (u, r) = lay.uv(p);
    let off = r - lay.mid_r;
    let past = lay.half_w - off.abs();
    if past <= 0.0 || past > 0.8 {
        return p;
    }
    lay.point(u, lay.mid_r + off.signum() * (lay.half_w - 0.04))
}

/// Ce morceau de piste touche-t-il une route ajoutée ?
pub(crate) fn has_seam(t: &Terrain, chunk: usize) -> bool {
    let Some(mask) = &t.layout.mask else { return false };
    let i0 = chunk * TERRAIN_CHUNK;
    (i0..=i0 + TERRAIN_CHUNK).any(|ia| joined(t, mask, ia, -1.0) || joined(t, mask, ia, 1.0))
}

/// Nuance d'une motte (toujours la même au même endroit)
fn shade(i: usize, layer: i32) -> f32 {
    let h = (i as u32).wrapping_mul(374_761_393) ^ (layer as u32).wrapping_mul(668_265_263);
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    0.65 + 0.7 * ((h >> 16) as f32 / 65_535.0)
}

/// La paroi d'un morceau : du sol d'origine (celui de la route ajoutée) au sol
/// tel qu'il est maintenant, en couches de terre
pub(crate) fn seam_mesh(t: &Terrain, chunk: usize) -> Mesh {
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut index: Vec<u32> = Vec::new();
    let lay = &t.layout;
    let pal = ground_palette();
    if let Some(mask) = &lay.mask {
        for (side, ir) in [(-1.0, 0), (1.0, t.nr - 1)] {
            for ia in chunk * TERRAIN_CHUNK..(chunk + 1) * TERRAIN_CHUNK {
                let (ka, kb) = (t.idx(ia, ir), t.idx(ia + 1, ir));
                let open = |k: usize| (t.heights[k] - t.original[k]).abs() > LEAST;
                if !(open(ka) || open(kb)) || !t.owns(ia, ir) || !(joined(t, mask, ia, side) || joined(t, mask, ia + 1, side)) {
                    continue;
                }
                let (a, b) = (t.point(ia, ir), t.point(ia + 1, ir));
                // (bas et haut de la paroi à chaque bout ; si la route ajoutée
                // se creuse aussi, juste de quoi cacher les fentes)
                let span = |p: Vec3, k: usize| if t.side.on { (p.y - 0.2, p.y - 0.005) } else { (p.y.min(t.original[k]), p.y.max(t.original[k])) };
                let (sa, sb) = (span(a, ka), span(b, kb));
                let u = (ia % t.na) as f32 * TAU / t.na as f32;
                let w = lay.soil_mix_xy(a.xz(), u, lay.terrain_r(ir));
                // terre sous l'herbe, béton sous l'asphalte, boue sous la boue
                let base = |deep: f32| pal[1] * w[0] + pal[2] * 0.7 * w[1] + pal[3].lerp(pal[6], 0.55 + 0.4 * deep) * w[2];
                // la paroi fait face à la piste creusée ; une bosse, à la route
                let out = (b - a).with_y(0.0).cross(Vec3::Y).normalize_or_zero();
                let across = (a.xz() - lay.point(u, lay.mid_r)) * if t.heights[ka] + t.heights[kb] < t.original[ka] + t.original[kb] { -1.0 } else { 1.0 };
                let out = if out.xz().dot(across) < 0.0 { -out } else { out };
                let (low, high) = (sa.0.min(sb.0), sa.1.max(sb.1));
                for layer in (low / LAYER).floor() as i32..(high / LAYER).ceil() as i32 {
                    let (y0, y1) = (layer as f32 * LAYER, (layer + 1) as f32 * LAYER);
                    let cut = |s: (f32, f32)| (y0.clamp(s.0, s.1), y1.clamp(s.0, s.1));
                    let (ca, cb) = (cut(sa), cut(sb));
                    // (plus sombre en profondeur)
                    let deep = ((high - (y0 + y1) * 0.5) / 0.6).clamp(0.0, 1.0);
                    let c = base(deep) * shade(ia / 2 + (layer & 1) as usize, layer) * (1.0 - 0.35 * deep);
                    let n = pos.len() as u32;
                    for (p, y) in [(a, ca.0), (b, cb.0), (b, cb.1), (a, ca.1)] {
                        pos.push([p.x, y, p.z]);
                        normals.push(out.to_array());
                        colors.push([c.x, c.y, c.z, 1.0]);
                    }
                    // (visible de son seul côté ; l'ordre suit la normale)
                    let up = (b - a).with_y(0.0).cross(Vec3::Y).dot(out) > 0.0;
                    index.extend(if up { [n, n + 1, n + 2, n, n + 2, n + 3] } else { [n, n + 2, n + 1, n, n + 3, n + 2] });
                }
            }
        }
    }
    if pos.is_empty() {
        // (Bevy n'aime pas un maillage vide : un triangle sans surface)
        pos = vec![[0.0, -50.0, 0.0]; 3];
        normals = vec![[0.0, 1.0, 0.0]; 3];
        colors = vec![[1.0; 4]; 3];
        index = vec![0, 1, 2];
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(index))
}

/// Pose les parois (vides au départ), une par morceau de piste qui touche une
/// route ajoutée
pub(crate) fn spawn_seams(commands: &mut Commands, t: &Terrain, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) {
    if !SEAM_WALL.get() {
        return;
    }
    let mat = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, reflectance: 0.1, double_sided: true, cull_mode: None, ..default() });
    for chunk in (0..t.chunks).filter(|c| has_seam(t, *c)) {
        // (place à l'écran donnée d'office : la paroi change de forme en jeu)
        let i0 = chunk * TERRAIN_CHUNK;
        let ends = (i0..=i0 + TERRAIN_CHUNK).flat_map(|ia| [t.point(ia, 0), t.point(ia, t.nr - 1)]);
        let (lo, hi) = ends.fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
        commands.spawn((
            Mesh3d(meshes.add(seam_mesh(t, chunk))),
            MeshMaterial3d(mat.clone()),
            Transform::default(),
            bevy::render::primitives::Aabb::from_min_max(lo - Vec3::Y * 4.0, hi + Vec3::Y * 2.0),
            SeamWall(chunk),
            CircuitEntity,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// Creuser à la jonction ouvre une paroi, qui va exactement du sol creusé
    /// au sol de la route ajoutée ; ailleurs, rien
    #[test]
    fn la_paroi_ferme_le_trou() {
        let mut c = CircuitData::from_preset(ShapePreset::Ring, 1.0, 1.0);
        c.paint = vec![TrackBrush { to: Some([45.0, 0.0]), ..TrackBrush::dab(Vec2::new(-45.0, 0.0), 4.0) }];
        c.zones.iter_mut().for_each(|z| z.soil = Soil::Mud);
        let mut t = Terrain::new(Arc::new(TrackLayout::build(&c)));
        let size = |t: &Terrain| (0..t.chunks).map(|k| seam_mesh(t, k).count_vertices()).sum::<usize>();
        let empty = 3 * t.chunks;
        assert_eq!(size(&t), empty);
        // loin de la route ajoutée
        let far = t.layout.point(PI / 2.0, t.layout.inner_r());
        t.side = default();
        t.crater(far.x, far.y);
        assert_eq!(size(&t), empty);
        let at = t.layout.point(0.0, t.layout.inner_r());
        assert!(has_seam(&t, 0));
        t.crater(at.x, at.y);
        assert!(size(&t) > empty);
        let mesh = seam_mesh(&t, 0);
        let ys: Vec<f32> = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().iter().map(|p| p[1]).collect();
        let low = ys.iter().copied().fold(f32::MAX, f32::min);
        assert!((low - t.heights[t.idx(0, 0)]).abs() < 0.05, "{low}");
    }
}
