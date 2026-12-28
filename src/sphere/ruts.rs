//! Ornières, cratères et sillons de la planète. Sa surface est bien trop grande
//! pour une grille complète (0,5 km²) : elle est découpée en tuiles d'environ
//! 6 m, et seules celles où quelque chose a creusé existent. Une tuile remplace
//! alors deux cases sur deux du sol lisse, qui laisse un trou à cet endroit
//! (carte `mask`, `sphere.wgsl`).
//!
//! Seuls les pôles se creusent : herbe et boue. Les routes sont en asphalte, et
//! la poussière compte comme lui (`Place::soil`).

use super::ground::{faces, SphereGround, SphereMaterial, CELLS};
use super::from_north;
use crate::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// Tuiles par côté de chaque face du cube : deux cases du sol lisse chacune
pub(super) const TILES: usize = CELLS / 2;
/// Cases d'une tuile (25 cm)
const FINE: usize = 24;
/// Points d'un côté : un de plus tout autour, pour la pente des bords
const SIDE: usize = FINE + 3;
/// Une zone durcit sur cette distance (m) jusqu'à son bord
const FIRM: f32 = 0.8;
/// Tuiles redessinées par image, au plus
const PER_FRAME: usize = 12;

/// Face du cube, puis place de la tuile sur elle
type Key = (u8, u8, u8);

struct Tile {
    heights: Vec<f32>,
    wear: Vec<f32>,
}

#[derive(Default)]
pub(crate) struct Ruts {
    tiles: HashMap<Key, Tile>,
    /// Tuiles à redessiner
    changed: HashSet<Key>,
    /// Tout vient d'être effacé
    wiped: bool,
}

/// Direction du point (i, j) de la grille fine d'une face
fn grid_dir(face: usize, i: i32, j: i32) -> Vec3 {
    let [n, a, b] = faces()[face];
    let t = |k: i32| ((k as f64 / (TILES * FINE) as f64 * 2.0 - 1.0) * std::f64::consts::FRAC_PI_4).tan() as f32;
    (n + a * t(i) + b * t(j)).normalize()
}

/// Face et place (en tuiles, 0 à `TILES`) dans la direction `d`
fn locate(d: Vec3) -> (usize, Vec2) {
    let m = d.abs();
    let axis = if m.x >= m.y && m.x >= m.z { 0 } else if m.y >= m.z { 1 } else { 2 };
    let face = if d[axis] >= 0.0 { axis } else { axis + 3 };
    let [n, a, b] = faces()[face];
    let t = |v: Vec3| ((d.dot(v) / d.dot(n)).atan() / FRAC_PI_2 + 0.5) * TILES as f32;
    (face, Vec2::new(t(a), t(b)).clamp(Vec2::ZERO, Vec2::splat(TILES as f32 - 1e-3)))
}

fn key_of(d: Vec3) -> Key {
    let (face, p) = locate(d);
    (face as u8, p.x as u8, p.y as u8)
}

/// Le sol se creuse-t-il là, et combien (1 : normalement) ?
fn softness(d: Vec3, radius: f32) -> f32 {
    let zone = SPHERE_ZONE_RADIUS.get();
    let north = from_north(d, radius);
    let edge = |far: f32| ((zone - far) / FIRM).clamp(0.0, 1.0);
    edge(north) * SOIL_GREEN.get() + edge(PI * radius - north) * SOIL_RED.get()
}

impl Ruts {
    fn sample(&self, d: Vec3) -> Option<(f32, f32)> {
        let (face, p) = locate(d);
        let tile = self.tiles.get(&(face as u8, p.x as u8, p.y as u8))?;
        // (le premier point est hors de la tuile)
        let q = p.fract() * FINE as f32 + 1.0;
        let (i, j) = (q.x as usize, q.y as usize);
        let (s, t) = (q.x.fract(), q.y.fract());
        let mix = |v: &[f32]| {
            let at = |i: usize, j: usize| v[j * SIDE + i];
            (at(i, j) * (1.0 - s) + at(i + 1, j) * s) * (1.0 - t) + (at(i, j + 1) * (1.0 - s) + at(i + 1, j + 1) * s) * t
        };
        Some((mix(&tile.heights), mix(&tile.wear)))
    }

    fn at(&self, p: Vec2) -> Option<(f32, f32)> {
        if self.tiles.is_empty() {
            return None;
        }
        self.sample(super::frame().perch_at(p).up())
    }
    pub(crate) fn height(&self, p: Vec2) -> f32 {
        self.at(p).map_or(0.0, |v| v.0)
    }
    pub(crate) fn wear(&self, p: Vec2) -> f32 {
        self.at(p).map_or(0.0, |v| v.1)
    }

    pub(crate) fn clear(&mut self) {
        self.tiles.clear();
        self.changed.clear();
        self.wiped = true;
    }

    /// Terre enlevée (m³), et le creux le plus profond (m)
    #[cfg(feature = "banc")]
    pub(crate) fn dug(&self) -> (usize, f32, f32) {
        let own = |t: &Tile| (1..=FINE).flat_map(|j| (1..=FINE).map(move |i| j * SIDE + i)).map(|k| t.heights[k]).fold((0.0, 0.0f32), |(sum, low), h| (sum - h.min(0.0), low.min(h)));
        let all = self.tiles.values().map(own).fold((0.0, 0.0f32), |a, b| (a.0 + b.0, a.1.min(b.1)));
        (self.tiles.len(), all.0 * 0.0625, all.1)
    }

    /// Comme `Terrain::dig`, dont c'est la version pour la planète
    pub(crate) fn dig(&mut self, p: Vec2, radius: f32, depth: f32, max_depth: f32, wear: f32, rim: f32) {
        let f = super::frame();
        let outer = if rim > 0.0 { radius * 1.4 } else { radius };
        let middle = f.perch_at(p);
        let center = middle.up();
        // (loin de toute zone molle : rien à faire)
        let reach = SPHERE_ZONE_RADIUS.get() + outer;
        let north = from_north(center, f.radius);
        if north > reach && PI * f.radius - north > reach {
            return;
        }
        // les tuiles touchées, avec le point de plus qu'elles ont autour
        let wide = outer + 0.6;
        let n = (wide / 2.0).ceil() as i32;
        let mut keys: HashSet<Key> = HashSet::new();
        for i in -n..=n {
            for j in -n..=n {
                let mut q = middle;
                q.slide(Vec2::new(i as f32, j as f32) * (wide / n as f32), f.radius);
                keys.insert(key_of(q.up()));
            }
        }
        for key in keys {
            let mut fresh = None;
            let tile = match self.tiles.get_mut(&key) {
                Some(t) => t,
                None => fresh.insert(Tile { heights: vec![0.0; SIDE * SIDE], wear: vec![0.0; SIDE * SIDE] }),
            };
            let mut touched = false;
            for k in 0..SIDE * SIDE {
                let (i, j) = ((k % SIDE) as i32 - 1, (k / SIDE) as i32 - 1);
                let dir = grid_dir(key.0 as usize, key.1 as i32 * FINE as i32 + i, key.2 as i32 * FINE as i32 + j);
                let d = dir.distance(center) * f.radius;
                if d >= outer {
                    continue;
                }
                let soft = softness(dir, f.radius);
                if soft <= 0.001 {
                    continue;
                }
                let (h, w) = (&mut tile.heights[k], &mut tile.wear[k]);
                let before = (*h, *w);
                let (depth, max_depth, wear, rim) = (depth * soft, max_depth * soft, wear * soft.min(1.4), rim * soft);
                if d < radius {
                    let t = d / radius;
                    let bowl = 1.0 - t * t;
                    *h = (*h - depth * bowl).max(-max_depth);
                    *w = (*w + wear * bowl).min(1.0);
                } else {
                    let t = (d - radius) / (outer - radius);
                    let cap = rim.max(max_depth * 0.5);
                    if *h < cap {
                        *h = (*h + rim * (t * PI).sin()).min(cap);
                    }
                    *w = (*w + wear * 0.4 * (1.0 - t)).min(1.0);
                }
                touched |= (*h, *w) != before;
            }
            if touched {
                self.changed.insert(key);
                if let Some(t) = fresh {
                    self.tiles.insert(key, t);
                }
            }
        }
    }
}

/// Carte des tuiles qui existent : un point par tuile, les six faces à la file
pub(super) fn mask() -> Image {
    Image::new(
        Extent3d { width: TILES as u32, height: TILES as u32 * 6, depth_or_array_layers: 1 },
        TextureDimension::D2,
        vec![0; TILES * TILES * 6],
        TextureFormat::R8Unorm,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
}

/// Le dessus d'une tuile, sur la sphère de rayon 1 (`radius` : le vrai ;
/// `lift` : de combien le sol lisse est agrandi en plus). UV : usure, 1.
fn tile_mesh(key: Key, tile: &Tile, radius: f32, lift: f32) -> Mesh {
    let at = |i: usize, j: usize| {
        let dir = grid_dir(key.0 as usize, (key.1 as usize * FINE + i) as i32 - 1, (key.2 as usize * FINE + j) as i32 - 1);
        dir * (1.0 + tile.heights[j * SIDE + i] / radius) / lift
    };
    let all: Vec<Vec3> = (0..SIDE * SIDE).map(|k| at(k % SIDE, k / SIDE)).collect();
    let side = FINE + 1;
    let (mut points, mut normals, mut wear) = (Vec::with_capacity(side * side), Vec::with_capacity(side * side), Vec::with_capacity(side * side));
    for j in 1..=side {
        for i in 1..=side {
            let p = |i: usize, j: usize| all[j * SIDE + i];
            points.push(p(i, j).to_array());
            normals.push((p(i + 1, j) - p(i - 1, j)).cross(p(i, j + 1) - p(i, j - 1)).normalize_or(p(i, j)).to_array());
            wear.push([tile.wear[j * SIDE + i], 1.0]);
        }
    }
    let mut index = Vec::with_capacity(FINE * FINE * 6);
    for j in 0..FINE {
        for i in 0..FINE {
            let v = |x: usize, y: usize| ((j + y) * side + i + x) as u32;
            index.extend([v(0, 0), v(1, 0), v(1, 1), v(0, 0), v(1, 1), v(0, 1)]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, wear)
        .with_inserted_indices(Indices::U32(index))
}

/// Redessine les tuiles creusées ; une nouvelle prend la place du sol lisse
pub(super) fn show(
    mut commands: Commands,
    mut ground: ResMut<Ground>,
    planet: Query<(Entity, &SphereGround)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SphereMaterial>>,
    mut images: ResMut<Assets<Image>>,
    (mut shown, mut on): (Local<HashMap<Key, (Entity, Handle<Mesh>)>>, Local<Option<Entity>>),
) {
    let Ok((planet, sphere)) = planet.get_single() else { return };
    let ruts = &mut ground.bypass_change_detection().terrain.ruts;
    let other = on.replace(planet) != Some(planet);
    let mut masked: Vec<(Key, u8)> = Vec::new();
    if other {
        // (autre planète : les tuiles sont parties avec l'ancienne)
        shown.clear();
        ruts.changed = ruts.tiles.keys().copied().collect();
    }
    if std::mem::take(&mut ruts.wiped) {
        for (key, (e, _)) in shown.drain() {
            commands.entity(e).despawn_recursive();
            masked.push((key, 0));
        }
    }
    let todo: Vec<Key> = ruts.changed.iter().copied().take(PER_FRAME).collect();
    for key in todo {
        ruts.changed.remove(&key);
        let Some(tile) = ruts.tiles.get(&key) else { continue };
        let mesh = tile_mesh(key, tile, SPHERE_RADIUS.get(), super::ground::lift());
        match shown.get(&key) {
            Some((_, h)) => {
                meshes.insert(h, mesh);
            }
            None => {
                let h = meshes.add(mesh);
                let e = commands.spawn((Mesh3d(h.clone()), MeshMaterial3d(sphere.0.clone()), Transform::default())).set_parent(planet).id();
                shown.insert(key, (e, h));
                masked.push((key, 255));
            }
        }
    }
    if masked.is_empty() {
        return;
    }
    // (toucher aussi la matière : elle garderait l'ancienne carte)
    let Some(map) = materials.get_mut(&sphere.0).map(|m| m.extension.mask.clone()) else { return };
    let Some(image) = images.get_mut(&map) else { return };
    for ((face, i, j), v) in masked {
        image.data[(face as usize * TILES + j as usize) * TILES + i as usize] = v;
    }
}

#[cfg(test)]
mod tests {
    use super::super::{start_frame, with_frame, Frame, Perch};
    use super::*;

    /// Chaque tuile contient bien les points de sa grille
    #[test]
    fn une_tuile_retrouve_ses_points() {
        for face in 0..6 {
            for (i, j) in [(0, 0), (31, 40), (63, 63)] {
                let d = grid_dir(face, i * FINE as i32 + 6, j * FINE as i32 + 18);
                let (f, p) = locate(d);
                assert_eq!(f, face);
                assert!(p.distance(Vec2::new(i as f32 + 0.25, j as f32 + 0.75)) < 2e-3, "{p}");
            }
        }
    }

    /// Un trou garde sa forme à cheval sur des tuiles et sur deux faces du cube
    #[test]
    fn un_trou_est_rond_partout() {
        // au milieu d'une face (coin de quatre tuiles), et au bord de deux faces
        for center in [Vec3::NEG_Y, Vec3::new(0.02, -1.0, 0.03).normalize(), Vec3::new(1.0, -1.0, 0.0).normalize()] {
            let f = Frame { perch: Perch::new(center, Vec3::Z), ..start_frame(SPHERE_RADIUS.get()) };
            let mut ruts = Ruts::default();
            with_frame(f, || ruts.dig(Vec2::ZERO, 2.0, 0.2, 0.3, 1.0, 0.0));
            for turn in 0..16 {
                for far in [0.0, 0.7, 1.5, 2.5] {
                    let mut q = f.perch;
                    q.slide(Vec2::from_angle(turn as f32 * TAU / 16.0) * far, f.radius);
                    let h = ruts.sample(q.up()).map_or(0.0, |v| v.0);
                    let t: f32 = far / 2.0;
                    let want = -(0.2 * SOIL_RED.get()) * (1.0 - t * t).max(0.0);
                    assert!((h - want).abs() < 0.012, "{center} à {far} m : {h} au lieu de {want}");
                }
            }
        }
    }

    /// Les routes et la poussière sont dures
    #[test]
    fn la_route_ne_se_creuse_pas() {
        let f = start_frame(SPHERE_RADIUS.get());
        let mut ruts = Ruts::default();
        with_frame(f, || {
            let far = f.road_point(FRAC_PI_2, 0.0);
            ruts.dig(far, 3.0, 0.2, 0.3, 1.0, 0.1);
        });
        assert!(ruts.tiles.is_empty());
    }
}
