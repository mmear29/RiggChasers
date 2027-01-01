//! Ornières et cratères des routes ajoutées au pinceau. La grille de la piste
//! d'origine ne les couvre pas : leur sol est un maillage simple (une case
//! tous les 50 cm), en grands carrés. Là où quelque chose creuse, une tuile
//! plus fine (25 cm) prend la place de quelques cases.
//!
//! Mêmes règles que `Terrain::dig` : l'asphalte ne se creuse pas. Au bord de la
//! piste, une tuile suit exactement son sol : pas de marche entre les deux.

use super::seam::on_added;
use super::surface::GroundSurface;
use crate::*;

/// Case du sol lisse, et d'une tuile (m)
const COARSE: f32 = 0.5;
const FINE: f32 = 0.25;
/// Côté d'une tuile (m), et tuiles par côté de carré de sol lisse
const TILE: f32 = 6.0;
const TILES_PER_BLOCK: i32 = 4;
/// Cases d'une tuile, et points d'un côté (un de plus tout autour, pour la pente)
const CELLS: usize = (TILE / FINE) as usize;
const SIDE: usize = CELLS + 3;
/// Au-delà du bord de la piste, distance (m) où l'on passe de son creux à celui de la tuile
const JOIN: f32 = 0.25;
/// Le sol ajouté passe de ça (m) sous le bord de la piste
const UNDER: f32 = 0.04;
/// Tuiles redessinées par image, au plus (une seule sur téléphone)
const PER_FRAME: usize = if cfg!(target_os = "android") { 1 } else { 12 };

type Key = (i32, i32);

/// Ce qui ne change jamais en un point du sol
struct Spot {
    grid: Vec2,
    /// Distance (m) à la ligne où s'arrête le sol ajouté, le long de la piste
    /// (négative : sur la piste, pas dessiné)
    cut: f32,
    /// Sur une route ajoutée ; sinon sur la piste, ou dehors
    added: bool,
    /// Au bord de la piste : la hauteur se demande à `Terrain::height`
    near: bool,
    /// Hauteur d'origine
    base: f32,
    /// Part de chaque sol (herbe, asphalte, boue), et chemin de terre du camion
    soil: [f32; 3],
    trail: f32,
    /// Le sol s'y creuse-t-il, et combien (0 : dur)
    soft: f32,
}

fn spot(t: &Terrain, mask: &PaintMask, grid: Vec2) -> Spot {
    let lay = &t.layout;
    let (u, r) = lay.uv(grid);
    let beyond = (r - lay.mid_r).abs() - lay.half_w;
    // (entre deux parties de la piste qui se frôlent, la grille répond « piste »)
    let added = on_added(lay, mask, grid) || (beyond > 0.0 && mask.state(grid) == Some(CELL_TRACK));
    let soil = lay.soil_mix_xy(grid, u, r);
    // (juste au bord, la case voisine est vide : elle prend le sol de la piste)
    let soil = if added || mask.colored() { soil } else { [0.0, 1.0, 0.0] };
    // (calcul long, donc seulement là où ce sol peut se voir)
    let seen = added || beyond > -2.0 * COARSE && mask.touched(grid);
    let trail = if seen && soil[0] > 0.0 && lay.truck_path.is_some() { dirt_trail(lay.truck_off(grid), u) } else { 0.0 };
    let soft = if on_boost_pad(lay, grid, 1.0) { 0.0 } else { soil[0] * SOIL_GREEN.get() + soil[1] * SOIL_GREY.get() + soil[2] * SOIL_RED.get() };
    Spot { grid, cut: beyond + UNDER, added, near: beyond < JOIN + 0.01, base: t.origin_height(grid), soil, trail, soft: if soft > 0.001 { soft } else { 0.0 } }
}

struct Tile {
    spots: Vec<Spot>,
    /// Creux (négatif) ou bosse, en mètres ; et usure
    delta: Vec<f32>,
    wear: Vec<f32>,
    /// Quelque chose a creusé ici : elle remplace le sol lisse
    dug: bool,
}

#[derive(Default)]
pub(crate) struct SideRuts {
    /// Les routes ajoutées de ce circuit se creusent
    pub(crate) on: bool,
    lo: Vec2,
    /// (None : ni route ajoutée ni sol mou ici)
    tiles: HashMap<Key, Option<Tile>>,
    changed: HashSet<Key>,
    /// Tout vient d'être effacé
    wiped: bool,
}

impl SideRuts {
    pub(crate) fn new(lay: &TrackLayout) -> Self {
        match &lay.mask {
            Some(mask) if SIDE_DIG.get() && !lay.open => SideRuts { on: true, lo: mask.bounds().0, ..default() },
            _ => default(),
        }
    }

    pub(crate) fn clear(&mut self) {
        // (les tuiles gardent ce qui ne change pas : elles resserviront)
        for t in self.tiles.values_mut().flatten() {
            t.delta.fill(0.0);
            t.wear.fill(0.0);
            t.dug = false;
        }
        self.changed.clear();
        self.wiped = true;
    }

    fn dug(&self, key: Key) -> bool {
        self.tiles.get(&key).is_some_and(|t| t.as_ref().is_some_and(|t| t.dug))
    }

    /// Creux et usure en un point
    pub(crate) fn sample(&self, p: Vec2) -> (f32, f32) {
        if self.tiles.is_empty() {
            return (0.0, 0.0);
        }
        let q = (p - self.lo) / TILE;
        let cell = q.floor();
        let Some(Some(tile)) = self.tiles.get(&(cell.x as i32, cell.y as i32)) else { return (0.0, 0.0) };
        if !tile.dug {
            return (0.0, 0.0);
        }
        // (le premier point est hors de la tuile)
        let q = (q - cell) * CELLS as f32 + 1.0;
        let (i, j) = ((q.x as usize).min(SIDE - 2), (q.y as usize).min(SIDE - 2));
        let (s, r) = (q.x - i as f32, q.y - j as f32);
        let mix = |v: &[f32]| {
            let at = |i: usize, j: usize| v[j * SIDE + i];
            (at(i, j) * (1.0 - s) + at(i + 1, j) * s) * (1.0 - r) + (at(i, j + 1) * (1.0 - s) + at(i + 1, j + 1) * s) * r
        };
        (mix(&tile.delta), mix(&tile.wear))
    }

    /// Creux au-delà du bord de la piste (`beyond` m) : celui du bord d'abord,
    /// puis celui de la tuile
    pub(crate) fn joined(&self, p: Vec2, beyond: f32, edge: f32) -> f32 {
        let here = self.sample(p).0;
        edge + (here - edge) * (beyond / JOIN).clamp(0.0, 1.0)
    }
}

/// Points d'un carré de `n` cases, avec un de plus tout autour
fn spots(t: &Terrain, mask: &PaintMask, corner: Vec2, step: f32, n: usize) -> Vec<Spot> {
    let side = n + 3;
    (0..side * side).map(|k| spot(t, mask, corner + (Vec2::new((k % side) as f32, (k / side) as f32) - 1.0) * step)).collect()
}

impl Terrain {
    /// Comme `dig`, pour les routes ajoutées
    pub(super) fn dig_side(&mut self, p: Vec2, radius: f32, depth: f32, max_depth: f32, wear: f32, rim: f32) {
        let Some(mask) = self.layout.mask.clone() else { return };
        let outer = if rim > 0.0 { radius * 1.4 } else { radius };
        let mut side = std::mem::take(&mut self.side);
        // (chaque tuile a un point de plus autour : ses voisines aussi changent)
        let key = |p: Vec2| ((p - side.lo) / TILE).floor().as_ivec2();
        let (a, b) = (key(p - outer - FINE), key(p + outer + FINE));
        for i in a.x..=b.x {
            for j in a.y..=b.y {
                let corner = side.lo + Vec2::new(i as f32, j as f32) * TILE;
                let tile = side.tiles.entry((i, j)).or_insert_with(|| {
                    // (d'abord un coup d'œil rapide : y a-t-il une route ici ?)
                    let any = (0..=12).any(|x| (0..=12).any(|y| mask.added(corner + Vec2::new(x as f32, y as f32) * (TILE / 12.0))));
                    if !any {
                        return None;
                    }
                    let spots = spots(self, &mask, corner, FINE, CELLS);
                    let soft = spots.iter().any(|s| s.added && s.soft > 0.0);
                    soft.then(|| Tile { delta: vec![0.0; spots.len()], wear: vec![0.0; spots.len()], spots, dug: false })
                });
                let Some(tile) = tile else { continue };
                let mut touched = false;
                for (k, s) in tile.spots.iter().enumerate() {
                    let d = s.grid.distance(p);
                    if d >= outer || s.soft <= 0.0 {
                        continue;
                    }
                    let (h, w) = (&mut tile.delta[k], &mut tile.wear[k]);
                    let before = (*h, *w);
                    let (depth, max_depth, wear, rim) = (depth * s.soft, max_depth * s.soft, wear * s.soft.min(1.4), rim * s.soft);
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
                    // (la piste elle-même est creusée par `dig`)
                    touched |= (*h, *w) != before && (s.added || s.near);
                }
                if touched {
                    tile.dug = true;
                    side.changed.insert((i, j));
                }
            }
        }
        self.side = side;
    }
}

/// Cette case (son coin, son côté) laisse-t-elle voir un interstice de la piste ?
/// (`cuts` : `cut` de ses coins, dans l'ordre de `patch_mesh` ; on ne compte
/// alors que ce que la découpe ordinaire laisserait vide)
fn slit(t: &Terrain, corner: Vec2, step: f32, cuts: Option<[f32; 4]>) -> bool {
    let lay = &t.layout;
    let Some(mask) = &lay.mask else { return false };
    (0..=8).any(|i| {
        (0..=8).any(|j| {
            let (x, y) = (i as f32 / 8.0, j as f32 / 8.0);
            if cuts.is_some_and(|c| (c[0] * (1.0 - x) + c[3] * x) * (1.0 - y) + (c[1] * (1.0 - x) + c[2] * x) * y > UNDER * 0.9) {
                return false;
            }
            let p = corner + Vec2::new(x, y) * step;
            (lay.uv(p).1 - lay.mid_r).abs() > lay.half_w && mask.touched(p) && mask.state(p).is_some_and(|s| s != CELL_EMPTY)
        })
    })
}

/// Le sol d'un carré ; `cut` : cases à laisser vides (une tuile les dessine)
fn patch_mesh(t: &Terrain, spots: &[Spot], step: f32, n: usize, dug: Option<(&[f32], &[f32])>, cut: impl Fn(usize, usize) -> bool) -> Option<Mesh> {
    let side = n + 3;
    let pal = ground_palette();
    // hauteur de chaque point de la grille, pour la pente
    let flat: Vec<f32> = spots
        .iter()
        .enumerate()
        .map(|(k, s)| match dug {
            Some((delta, _)) if !s.near => s.base + delta[k],
            Some(_) => t.height(s.grid.x, s.grid.y),
            None => s.base,
        })
        .collect();
    // (sommets déjà faits : coins de la grille, et points de découpe entre deux coins)
    let mut known: HashMap<(usize, usize), u32> = HashMap::new();
    let (mut points, mut normals, mut colors, mut soils, mut wears) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut index: Vec<u32> = Vec::new();
    // pente, couleur, sols, usure
    let look = |k: usize| {
        let s = &spots[k];
        let slope = Vec3::new(flat[k - 1] - flat[k + 1], 2.0 * step, flat[k - side] - flat[k + side]).normalize_or(Vec3::Y);
        let worn = dug.map_or(0.0, |d| d.1[k]);
        let (p, w) = (s.grid, s.soil);
        let shade = 0.96 + (p.x * 3.1).sin() * (p.y * 2.3).cos() * 0.03;
        let c = (pal[0].lerp(pal[1], s.trail) * w[0] + pal[2] * w[1] + pal[3] * w[2]) * shade;
        // (labouré : comme `Terrain::color_mix`)
        let c = c.lerp(pal[5].lerp(pal[6], w[2]), worn * 0.85);
        (slope, c, Vec4::new(w[1], w[0] * s.trail.max(worn * 0.9), w[2], worn))
    };
    for j in 1..=n {
        for i in 1..=n {
            let corners = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)].map(|(i, j)| j * side + i);
            // un interstice plus fin que la case, entre deux parties de la piste
            // qui se frôlent : toute la case, juste sous le sol
            let slit = corners.iter().all(|k| !spots[*k].added && spots[*k].cut > -step) && slit(t, spots[corners[0]].grid, step, None);
            // (pareil dans un coin serré, où une partie de la case est sur la route ajoutée)
            let mixed = !slit && corners.iter().any(|k| spots[*k].added) && corners.iter().any(|k| spots[*k].cut <= 0.0) && self::slit(t, spots[corners[0]].grid, step, Some(corners.map(|k| spots[k].cut)));
            if !(slit || corners.iter().any(|k| spots[*k].added)) || cut(i - 1, j - 1) {
                continue;
            }
            // la case, sans ce qui est sur la piste. La découpe se fait sur
            // les lignes de la grille : la même pour une tuile et le sol lisse
            let mut shape: Vec<u32> = Vec::with_capacity(6);
            for c in 0..4 {
                let (a, b) = (corners[c], corners[(c + 1) % 4]);
                let (da, db) = match (slit, mixed) {
                    (true, _) => (UNDER * 0.5, UNDER * 0.5),
                    (_, true) => (spots[a].cut.max(UNDER * 0.5), spots[b].cut.max(UNDER * 0.5)),
                    _ => (spots[a].cut, spots[b].cut),
                };
                if da > 0.0 {
                    shape.push(*known.entry((a, a)).or_insert_with(|| {
                        let s = &spots[a];
                        let (slope, c, soil) = look(a);
                        let y = if s.near { t.height(s.grid.x, s.grid.y) - if da < UNDER { 0.02 } else { 0.0 } } else { flat[a] };
                        points.push([s.grid.x, y, s.grid.y]);
                        normals.push(slope.to_array());
                        colors.push([c.x, c.y, c.z, 1.0]);
                        soils.push([soil.x, soil.y]);
                        wears.push([soil.z, soil.w]);
                        points.len() as u32 - 1
                    }));
                }
                if (da > 0.0) != (db > 0.0) {
                    let (a, b) = (a.min(b), a.max(b));
                    shape.push(*known.entry((a, b)).or_insert_with(|| {
                        let k = spots[a].cut / (spots[a].cut - spots[b].cut);
                        let p = spots[a].grid.lerp(spots[b].grid, k);
                        let ((sa, ca, wa), (sb, cb, wb)) = (look(a), look(b));
                        let (c, soil) = (ca.lerp(cb, k), wa.lerp(wb, k));
                        points.push([p.x, t.height(p.x, p.y) - 0.02, p.y]);
                        normals.push(sa.lerp(sb, k).normalize_or(Vec3::Y).to_array());
                        colors.push([c.x, c.y, c.z, 1.0]);
                        soils.push([soil.x, soil.y]);
                        wears.push([soil.z, soil.w]);
                        points.len() as u32 - 1
                    }));
                }
            }
            for k in 2..shape.len() {
                index.extend([shape[0], shape[k - 1], shape[k]]);
            }
        }
    }
    (!index.is_empty()).then(|| {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, soils)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, wears)
            .with_inserted_indices(Indices::U32(index))
    })
}

/// Un carré de sol lisse, sans les cases reprises par des tuiles
fn block_mesh(t: &Terrain, mask: &PaintMask, block: Key) -> Option<Mesh> {
    let size = TILE * TILES_PER_BLOCK as f32;
    let n = (size / COARSE) as usize;
    let corner = t.side.lo + Vec2::new(block.0 as f32, block.1 as f32) * size;
    let per_tile = (TILE / COARSE) as i32;
    let cut = |i: usize, j: usize| t.side.dug((block.0 * TILES_PER_BLOCK + i as i32 / per_tile, block.1 * TILES_PER_BLOCK + j as i32 / per_tile));
    patch_mesh(t, &spots(t, mask, corner, COARSE, n), COARSE, n, None, cut)
}

fn tile_mesh(t: &Terrain, key: Key) -> Option<Mesh> {
    let tile = t.side.tiles.get(&key)?.as_ref()?;
    patch_mesh(t, &tile.spots, FINE, CELLS, Some((&tile.delta, &tile.wear)), |_, _| false)
}

/// Un carré de sol lisse des routes ajoutées
#[derive(Component)]
pub(crate) struct SideBlock(Key);

/// Place d'un maillage à l'écran, creux et bosses compris
fn room(corner: Vec2, size: f32, mesh: &Mesh) -> bevy::render::primitives::Aabb {
    let ys = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()).unwrap_or_default().iter().map(|p| p[1]);
    let (low, high) = ys.fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)));
    bevy::render::primitives::Aabb::from_min_max(Vec3::new(corner.x - 1.0, low - 3.0, corner.y - 1.0), Vec3::new(corner.x + size + 1.0, high + 2.0, corner.y + size + 1.0))
}

pub(crate) fn spawn_side_ground(commands: &mut Commands, t: &Terrain, mask: &PaintMask, meshes: &mut Assets<Mesh>, material: &Handle<GroundMaterial>) {
    let size = TILE * TILES_PER_BLOCK as f32;
    let (lo, hi) = mask.bounds();
    let count = ((hi - lo) / size).ceil().as_ivec2();
    // (sur tous les cœurs : un grand circuit prenait plus de dix secondes)
    let mut blocks: Vec<(Key, Option<Mesh>)> = (0..count.x).flat_map(|i| (0..count.y).map(move |j| ((i, j), None))).collect();
    crate::fx::smoke_field::share_out(&mut blocks, 2, |_, (block, mesh)| *mesh = block_mesh(t, mask, *block));
    for (block, mesh) in blocks {
        let Some(mesh) = mesh else { continue };
        let corner = lo + Vec2::new(block.0 as f32, block.1 as f32) * size;
        commands.spawn((room(corner, size, &mesh), Mesh3d(meshes.add(mesh)), MeshMaterial3d(material.clone()), Transform::default(), SideBlock(block), CircuitEntity));
    }
}

/// Redessine les tuiles creusées depuis la dernière fois, les plus proches
/// d'une caméra d'abord ; une nouvelle tuile prend la place du sol lisse
#[allow(clippy::too_many_arguments)]
pub(crate) fn show_side_ruts(
    mut commands: Commands,
    time: Res<Time>,
    mut ground: ResMut<Ground>,
    surface: Res<GroundSurface>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut blocks: Query<(&SideBlock, &Mesh3d, &mut Visibility)>,
    alive: Query<(), With<CircuitEntity>>,
    cameras: Query<&GlobalTransform, With<PlayerView>>,
    (mut shown, mut since): (Local<HashMap<Key, (Entity, Handle<Mesh>)>>, Local<f32>),
) {
    let t = &mut ground.bypass_change_detection().terrain;
    // (les tuiles d'un autre circuit sont parties avec lui)
    shown.retain(|_, (e, _)| alive.contains(*e));
    if !t.side.on {
        return;
    }
    let mut redo: HashSet<Key> = HashSet::new();
    let block_of = |k: Key| (k.0.div_euclid(TILES_PER_BLOCK), k.1.div_euclid(TILES_PER_BLOCK));
    if std::mem::take(&mut t.side.wiped) {
        for (key, (e, _)) in shown.drain() {
            commands.entity(e).despawn_recursive();
            redo.insert(block_of(key));
        }
    }
    *since += time.delta_secs();
    if !t.side.changed.is_empty() && (PER_FRAME == 1 || *since >= 0.08) {
        *since = 0.0;
        let far = |k: &Key| {
            let p = t.side.lo + (Vec2::new(k.0 as f32, k.1 as f32) + 0.5) * TILE;
            cameras.iter().map(|g| g.translation().xz().distance(p)).fold(1000.0, f32::min)
        };
        let mut todo: Vec<(f32, Key)> = t.side.changed.iter().map(|k| (far(k), *k)).collect();
        todo.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, key) in todo.into_iter().take(PER_FRAME) {
            t.side.changed.remove(&key);
            let Some(mesh) = tile_mesh(t, key) else { continue };
            if let Some((_, h)) = shown.get(&key) {
                meshes.insert(h, mesh);
                continue;
            }
            let corner = t.side.lo + Vec2::new(key.0 as f32, key.1 as f32) * TILE;
            let place = room(corner, TILE, &mesh);
            let h = meshes.add(mesh);
            let e = commands.spawn((place, Mesh3d(h.clone()), MeshMaterial3d(surface.material.clone()), Transform::default(), CircuitEntity)).id();
            shown.insert(key, (e, h));
            redo.insert(block_of(key));
        }
    }
    if redo.is_empty() {
        return;
    }
    let Some(mask) = t.layout.mask.clone() else { return };
    for (block, mesh, mut see) in &mut blocks {
        if redo.contains(&block.0) {
            // (tout le carré est en tuiles : plus rien à dessiner)
            let new = block_mesh(t, &mask, block.0);
            *see = if new.is_some() { Visibility::Inherited } else { Visibility::Hidden };
            if let Some(new) = new {
                meshes.insert(&mesh.0, new);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn terrain() -> Terrain {
        let mut c = CircuitData::from_preset(ShapePreset::Ring, 1.0, 1.0);
        c.zones.iter_mut().for_each(|z| z.soil = Soil::Mud);
        c.paint = vec![TrackBrush { to: Some([45.0, 0.0]), zone: Some(ZoneKind::Use), ..TrackBrush::dab(Vec2::new(-45.0, 0.0), 4.0) }];
        let mut t = Terrain::new(Arc::new(TrackLayout::build(&c)));
        t.side = SideRuts { on: true, lo: t.layout.mask.as_ref().unwrap().bounds().0, ..default() };
        t
    }

    /// Un cratère à cheval sur la piste et une route ajoutée : ni marche, ni
    /// changement de forme d'un côté à l'autre
    #[test]
    fn pas_de_marche_a_la_jonction() {
        let mut t = terrain();
        let edge = t.layout.inner_r();
        let at = t.layout.point(0.0, edge);
        let old = t.height(at.x, at.y);
        t.crater(at.x, at.y);
        assert!(t.height(at.x, at.y) < old - 0.2);
        let (mut last, mut worst) = (None, 0.0f32);
        for k in -300..=300 {
            let p = t.layout.point(0.0, edge + k as f32 * 0.01);
            let h = t.height(p.x, p.y);
            if let Some(l) = last.replace(h) {
                worst = worst.max((h - l as f32).abs());
            }
        }
        // (le bord du cratère lui-même est raide)
        assert!(worst < 0.05, "marche de {worst} m");
    }

    /// Le sol dessiné est celui où roulent les roues
    #[test]
    fn la_tuile_montre_le_vrai_sol() {
        let mut t = terrain();
        t.crater(0.0, 0.0);
        assert!(t.height(0.0, 0.0) < -0.2);
        assert!(t.side.changed.len() >= 1);
        for key in t.side.changed.clone() {
            let mesh = tile_mesh(&t, key).unwrap();
            for p in mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap() {
                assert!((t.height(p[0], p[2]) - p[1]).abs() < 0.03, "{p:?}");
            }
        }
        t.side.clear();
        assert_eq!(t.side.sample(Vec2::ZERO), (0.0, 0.0));
    }
}

#[cfg(test)]
mod cover {
    use super::*;
    use std::sync::Arc;

    /// Aucun jour entre la piste et les routes ajoutées, creusées ou non, sur
    /// tous les circuits du jeu
    #[test]
    fn aucun_jour_a_la_jonction() {
        for file in std::fs::read_dir("assets/circuits").unwrap().flatten() {
            let data = CircuitData::from_json(&std::fs::read_to_string(file.path()).unwrap()).unwrap();
            if !data.paint.is_empty() {
                check(&file.file_name().to_string_lossy(), data);
            }
        }
    }

    fn check(name: &str, data: CircuitData) {
        let mut t = Terrain::new(Arc::new(TrackLayout::build(&data)));
        let lay = t.layout.clone();
        let mask = lay.mask.clone().unwrap();
        t.side = SideRuts { on: true, lo: mask.bounds().0, ..default() };
        // (partout le long du bord, pour croiser toutes les limites de tuiles)
        for k in (0..120).step_by(2) {
            for side in [-1.0, 1.0] {
                let p = lay.point(k as f32 * TAU / 120.0, lay.mid_r + side * lay.half_w);
                t.crater(p.x, p.y);
            }
        }
        let mut tris: HashMap<Key, Vec<[Vec2; 3]>> = HashMap::new();
        let mut add = |m: Mesh| {
            let p: Vec<Vec2> = m.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().iter().map(|p| Vec2::new(p[0], p[2])).collect();
            let Some(Indices::U32(ix)) = m.indices() else { panic!() };
            for k in ix.chunks_exact(3) {
                let tri = [p[k[0] as usize], p[k[1] as usize], p[k[2] as usize]];
                let (a, b) = (tri[0].min(tri[1]).min(tri[2]).floor().as_ivec2(), tri[0].max(tri[1]).max(tri[2]).floor().as_ivec2());
                for i in a.x..=b.x { for j in a.y..=b.y { tris.entry((i, j)).or_default().push(tri); } }
            }
        };
        let (lo, hi) = mask.bounds();
        let count = ((hi - lo) / 24.0).ceil().as_ivec2();
        for i in 0..count.x { for j in 0..count.y { if let Some(m) = block_mesh(&t, &mask, (i, j)) { add(m) } } }
        // (une tuile sans rien à dessiner : le jeu la laisse au sol lisse)
        for key in t.side.changed.clone() { if let Some(m) = tile_mesh(&t, key) { add(m) } }
        let (mut holes, mut total) = (Vec::new(), 0);
        for k in 0..40_000 {
            for side in [-1.0, 1.0] {
                let u = k as f32 * TAU / 40_000.0;
                for far in [0.003, 0.03, 0.1, 0.2, 0.3, 0.45] {
                    let p = lay.point(u, lay.mid_r + side * (lay.half_w + far));
                    if !mask.touched(p) || mask.sd(p) > -0.3 { continue; }
                    // (piste repliée sur elle-même, comme au bac à sable : ce
                    // point est déjà sur son autre bout)
                    if (lay.uv(p).1 - lay.mid_r).abs() < lay.half_w - 0.02 { continue; }
                    total += 1;
                    let inside = |t: &[Vec2; 3]| {
                        let c = [0, 1, 2].map(|i| (t[(i + 1) % 3] - t[i]).perp_dot(p - t[i]));
                        c.iter().all(|v| *v >= -1e-5) || c.iter().all(|v| *v <= 1e-5)
                    };
                    if !tris.get(&(p.x.floor() as i32, p.y.floor() as i32)).is_some_and(|v| v.iter().any(inside)) {
                        holes.push((p, far, mask.state(p), lay.uv(p).1 - lay.mid_r - side * lay.half_w));
                    }
                }
            }
        }
        for h in holes.iter().step_by(holes.len() / 16 + 1) { println!("{h:?}"); }
        let dug = t.side.tiles.values().flatten().filter(|t| t.dug).count();
        println!("{name} : {} trous sur {total}, {dug} tuiles creusées", holes.len());
        assert!(holes.is_empty(), "{name} : {} trous sur {total}", holes.len());
    }
}
