//! Les bords de la piste : le muret rouge et blanc, continu, qui suit le
//! relief et descend sous le sol ; et l'herbe autour, qui s'arrête pile sous
//! lui. Les deux partagent la même ligne : aucun jour entre la piste, le
//! muret et l'extérieur, même après une explosion au bord.

use crate::*;

/// Longueur visée d'une brique (m)
const BRICK: f32 = 3.3;
/// Une brique est faite de petits morceaux, pour épouser bosses et virages
const PARTS: usize = 8;
/// Briques par maillage (ceux qu'on ne voit pas ne sont pas dessinés)
const BRICKS_PER_MESH: usize = 16;
/// Hauteur du muret au-dessus du sol (m), et demi-épaisseur
const HEIGHT: f32 = 0.8;
const HALF: f32 = 0.3;
/// Milieu du muret, en mètres au-delà du bord de la piste
const LINE: f32 = 0.3;
/// Hauteur d'un rang de pierres des fondations
const COURSE: f32 = 0.42;

/// Profondeur des fondations : toujours plus bas que le plus profond cratère
pub(crate) fn wall_depth() -> f32 {
    let soft = SOIL_GREEN.get().max(SOIL_GREY.get()).max(SOIL_RED.get());
    WALL_DEPTH.get().max((CRATER_MAX_DEPTH.get() * soft).max(RUT_MAX_DEPTH.get() * soft) + 0.3)
}

/// Un point du muret : sa place au niveau du sol, et la direction (à plat)
/// qui le traverse
#[derive(Clone, Copy)]
struct Post {
    at: Vec3,
    across: Vec3,
    /// Faux : pas de muret ici (la partie retouchée au pinceau a le sien)
    kept: bool,
}

#[derive(Default)]
struct WallMesh {
    pos: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    color: Vec<[f32; 4]>,
    index: Vec<u32>,
}

impl WallMesh {
    /// Une face, vue du côté `out` (coins dans l'ordre du tour)
    fn face(&mut self, q: [Vec3; 4], color: Vec3, out: Vec3) {
        let mut n = (q[2] - q[0]).cross(q[3] - q[1]).normalize_or_zero();
        let flip = n.dot(out) < 0.0;
        if flip {
            n = -n;
        }
        let b = self.pos.len() as u32;
        for p in q {
            self.pos.push(p.to_array());
            self.normal.push(n.to_array());
            self.color.push([color.x, color.y, color.z, 1.0]);
        }
        self.index.extend(if flip { [b, b + 2, b + 1, b, b + 3, b + 2] } else { [b, b + 1, b + 2, b, b + 2, b + 3] });
    }

    /// La dernière face est plus sombre à ses coins `low`, au pied du muret
    /// (ombres des creux : content/hollows.rs)
    fn foot(&mut self, low: [usize; 2], open: f32) {
        let k = self.color.len() - 4;
        low.iter().for_each(|i| self.color[k + i][3] = open);
    }

    /// Pareil, avec une lumière qui tourne en douceur de `n0` (coins 0 et 3) à
    /// `n1` (coins 1 et 2) : pas de facettes dans les virages
    fn round_face(&mut self, q: [Vec3; 4], color: Vec3, n0: Vec3, n1: Vec3) {
        self.face(q, color, n0);
        let k = self.normal.len() - 4;
        for (i, n) in [n0, n1, n1, n0].into_iter().enumerate() {
            self.normal[k + i] = n.to_array();
        }
    }

    fn build(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.color)
            .with_inserted_indices(Indices::U32(self.index))
    }
}

/// Points réguliers le long d'une ligne (`PARTS` par brique) : (u, place).
/// Le dernier est le bout de la ligne.
fn even_points(run: &[(f32, Vec2)]) -> Vec<(f32, Vec2)> {
    let total: f32 = run.windows(2).map(|w| w[0].1.distance(w[1].1)).sum();
    if total < 0.05 {
        return Vec::new();
    }
    let mut bricks = ((total / BRICK).round() as usize).max(1);
    // tour complet : un nombre pair, pour que rouge et blanc alternent partout
    if bricks % 2 == 1 && closed(run) {
        bricks += 1;
    }
    let count = bricks * PARTS;
    let step = total / count as f32;
    let mut out = Vec::with_capacity(count + 1);
    let (mut k, mut done) = (0, 0.0);
    for i in 0..=count {
        let d = i as f32 * step;
        while k + 2 < run.len() && done + run[k].1.distance(run[k + 1].1) < d {
            done += run[k].1.distance(run[k + 1].1);
            k += 1;
        }
        let (a, b) = (run[k], run[k + 1]);
        let t = ((d - done) / a.1.distance(b.1).max(1e-6)).clamp(0.0, 1.0);
        // (une ligne peut passer par la fin du tour : u repart de zéro)
        out.push((a.0 + wrap_pi_f(b.0 - a.0) * t, a.1.lerp(b.1, t)));
    }
    out
}

fn closed(run: &[(f32, Vec2)]) -> bool {
    run[0].1.distance(run[run.len() - 1].1) < 0.02
}

/// Ligne sans les petites dents de la grille du pinceau : chaque point est la
/// moyenne de ses voisins, à un mètre environ de chaque côté
fn smoothed(line: &[Vec2]) -> Vec<Vec2> {
    const REACH: usize = 6;
    let n = line.len();
    let ring = n > 2 * REACH + 2 && line[0].distance(line[n - 1]) < 0.02;
    (0..n)
        .map(|i| {
            // (les bouts d'une ligne ouverte ne bougent pas)
            let reach = if ring { REACH } else { REACH.min(i).min(n - 1 - i) };
            // (un tour complet : le dernier point est aussi le premier)
            let at = |k: usize| if ring { line[(i + n - 1 + k - reach) % (n - 1)] } else { line[i + k - reach] };
            let sum: Vec2 = (0..=2 * reach).map(at).sum();
            sum / (2 * reach + 1) as f32
        })
        .collect()
}

/// Les points du muret le long d'une ligne ; `ground` donne la hauteur du sol
/// et s'il y a un muret à cet endroit
fn posts(run: &[(f32, Vec2)], ground: impl Fn(f32, Vec2) -> (f32, bool)) -> Vec<Post> {
    let points = even_points(run);
    let n = points.len();
    if n < 2 {
        return Vec::new();
    }
    let ring = closed(run);
    let near = |i: usize, back: bool| match (i, back) {
        (0, true) => points[if ring { n - 2 } else { 0 }].1,
        (i, true) => points[i - 1].1,
        (i, false) if i == n - 1 => points[if ring { 1 } else { n - 1 }].1,
        (i, false) => points[i + 1].1,
    };
    (0..n)
        .map(|i| {
            let (u, p) = points[i];
            let dir = (near(i, false) - near(i, true)).normalize_or_zero();
            let (h, kept) = ground(u, p);
            Post { at: Vec3::new(p.x, h, p.y), across: Vec3::new(-dir.y, 0.0, dir.x), kept }
        })
        .collect()
}

/// Nuance d'une pierre des fondations (toujours la même au même endroit)
fn shade(i: usize, row: usize) -> f32 {
    let h = (i as u32).wrapping_mul(374_761_393) ^ (row as u32).wrapping_mul(668_265_263);
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    0.86 + 0.28 * ((h >> 16) as f32 / 65_535.0)
}

/// Construit le muret d'une ligne, en plusieurs maillages
fn wall_meshes(posts: &[Post], colors: [Vec3; 2], base: Vec3) -> Vec<Mesh> {
    let depth = wall_depth();
    let rows = (depth / COURSE).ceil() as usize;
    let course = depth / rows as f32;
    let exists = |i: usize| i + 1 < posts.len() && posts[i].kept && posts[i + 1].kept;
    let ring = posts.len() > 2 && posts[0].at.xz().distance(posts[posts.len() - 1].at.xz()) < 0.02;
    let mut out = Vec::new();
    let mut m = WallMesh::default();
    for i in 0..posts.len().saturating_sub(1) {
        if i % (PARTS * BRICKS_PER_MESH) == 0 && !m.pos.is_empty() {
            out.push(std::mem::take(&mut m).build());
        }
        if !exists(i) {
            continue;
        }
        let (a, b) = (posts[i], posts[i + 1]);
        let color = colors[i / PARTS % 2];
        let side = |p: Post, s: f32, y: f32| p.at + p.across * (HALF * s) + Vec3::Y * y;
        m.face([side(a, -1.0, HEIGHT), side(b, -1.0, HEIGHT), side(b, 1.0, HEIGHT), side(a, 1.0, HEIGHT)], color, Vec3::Y);
        for s in [-1.0, 1.0] {
            let (n0, n1) = (a.across * s, b.across * s);
            m.round_face([side(a, s, HEIGHT), side(b, s, HEIGHT), side(b, s, 0.0), side(a, s, 0.0)], color, n0, n1);
            m.foot([2, 3], 0.55);
            // fondations : des pierres de deux morceaux, décalées d'un rang à l'autre
            for row in 0..rows {
                let (top, bottom) = (-(row as f32) * course, -(row as f32 + 1.0) * course);
                m.round_face([side(a, s, top), side(b, s, top), side(b, s, bottom), side(a, s, bottom)], base * shade((i + row) / 2, row), n0, n1);
            }
        }
        // bouts (là où le muret commence et s'arrête)
        let last = posts.len() - 2;
        let before = if i == 0 { ring && exists(last) } else { exists(i - 1) };
        let after = if i == last { ring && exists(0) } else { exists(i + 1) };
        let along = (b.at - a.at).normalize_or_zero();
        for (p, open, out) in [(a, !before, -along), (b, !after, along)] {
            if open {
                m.face([side(p, -1.0, HEIGHT), side(p, 1.0, HEIGHT), side(p, 1.0, 0.0), side(p, -1.0, 0.0)], color, out);
                m.face([side(p, -1.0, 0.0), side(p, 1.0, 0.0), side(p, 1.0, -depth), side(p, -1.0, -depth)], base, out);
            }
        }
    }
    if !m.pos.is_empty() {
        out.push(m.build());
    }
    out
}

/// Murets des deux côtés de la piste, et ceux de la piste retouchée au pinceau.
/// Là où la piste se chevauche (virage plus serré que la demi-largeur), le
/// muret intérieur passerait en travers de l'autre partie de la piste : ces
/// morceaux sont retirés (`edge_runs`).
pub(crate) fn spawn_walls(commands: &mut Commands, lay: &TrackLayout, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, g: &Graphics) {
    let linear = |c: Color| {
        let l = c.to_linear();
        Vec3::new(l.red, l.green, l.blue)
    };
    let colors = [linear(WALL_RED_COLOR.col()), linear(WALL_WHITE_COLOR.col())];
    let base = linear(WALL_BASE_COLOR.col());
    let (colors, base) = theme_wall((colors, base));
    let material = materials.add(Color::WHITE);
    let mut all: Vec<Mesh> = Vec::new();
    for side in [-1.0_f32, 1.0] {
        let edge = lay.mid_r + side * lay.half_w;
        let steps = ((lay.length / 0.5) as usize).clamp(400, 20_000);
        for run in lay.edge_runs(0.0, TAU, edge + side * LINE, steps) {
            let line = posts(&run, |u, p| (lay.base_height(u, edge), !lay.mask.as_ref().is_some_and(|m| m.touched(p))));
            all.extend(wall_meshes(&line, colors, base));
        }
    }
    if let Some(mask) = &lay.mask {
        for line in mask.wall_lines(LINE) {
            let run: Vec<(f32, Vec2)> = smoothed(&line).into_iter().map(|p| (0.0, p)).collect();
            let line = posts(&run, |_, p| {
                let (u, r) = lay.uv(p);
                (lay.base_height(u, r), mask.wall_zone(p))
            });
            all.extend(wall_meshes(&line, colors, base));
        }
    }
    for mesh in all {
        commands.spawn((Mesh3d(meshes.add(g.static_mesh(mesh))), MeshMaterial3d(material.clone()), Transform::default(), CircuitEntity));
    }
}

/// L'herbe autour de la piste : une grille (2 m, et 50 cm le long des
/// murets), découpée sous le milieu du muret. Il n'y en a pas sous la piste.
/// `ground` : hauteur du sol hors de la piste ; `rim` : au bord de la grille ;
/// `tile` : taille d'un carreau de texture (m)
pub(crate) fn grass_mesh(lay: &TrackLayout, lo: Vec2, hi: Vec2, tile: f32, ground: &dyn Fn(Vec2) -> f32, rim: &dyn Fn(Vec2) -> f32) -> Mesh {
    /// Côté d'une grande case (m), et son découpage près des murets
    const CELL: f32 = 2.0;
    const FINE: usize = 4;
    /// Distance au muret en dessous de laquelle les cases sont fines (m)
    const NEAR_WALL: f32 = 5.0;
    let nx = ((hi.x - lo.x) / CELL).round() as usize;
    let nz = ((hi.y - lo.y) / CELL).round() as usize;
    // sommets repérés par leur place sur la grille fine
    let place = |i: usize, j: usize| lo + Vec2::new(i as f32, j as f32) * (CELL / FINE as f32);
    let border = |i: usize, j: usize| i == 0 || j == 0 || i == nx * FINE || j == nz * FINE;
    // (le bord de la grille est au niveau général : raccord avec le cadre)
    let height = |i: usize, j: usize| if border(i, j) { rim(place(i, j)) } else { ground(place(i, j)) };
    let corners: Vec<f32> = (0..=nz).flat_map(|j| (0..=nx).map(move |i| (i, j))).map(|(i, j)| lay.edge_distance(place(i * FINE, j * FINE)) - LINE).collect();
    let fine = |i: usize, j: usize| [(0, 0), (1, 0), (0, 1), (1, 1)].iter().any(|(a, b)| corners[(j + b) * (nx + 1) + i + a].abs() < NEAR_WALL);

    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut index: Vec<u32> = Vec::new();
    // (numéro du sommet, distance au milieu du muret : positive dehors)
    let mut known: std::collections::HashMap<(usize, usize), (u32, f32)> = std::collections::HashMap::new();
    // points de découpe, partagés par les triangles voisins
    let mut cuts: std::collections::HashMap<(u32, u32), u32> = std::collections::HashMap::new();
    for j in 0..nz {
        for i in 0..nx {
            let near = fine(i, j);
            // grande case entièrement sur la piste : rien
            if !near && corners[j * (nx + 1) + i] < 0.0 {
                continue;
            }
            let (parts, step) = if near { (FINE, 1) } else { (1, FINE) };
            for b in 0..parts {
                for a in 0..parts {
                    let (fi, fj) = (i * FINE + a, j * FINE + b);
                    let quad = [(fi, fj), (fi, fj + step), (fi + step, fj), (fi + step, fj + step)].map(|(x, z)| {
                        *known.entry((x, z)).or_insert_with(|| {
                            let p = place(x, z);
                            // sur l'arête d'une grande case non découpée, on
                            // reste sur cette arête (sinon une fente s'ouvre)
                            let (ox, oz) = (x % FINE, z % FINE);
                            let (cx, cz) = (x / FINE, z / FINE);
                            let coarse = |i: usize, j: usize| i < nx && j < nz && !fine(i, j);
                            let h = if ox != 0 && oz == 0 && (coarse(cx, cz) || (cz > 0 && coarse(cx, cz - 1))) {
                                height(cx * FINE, z).lerp(height((cx + 1) * FINE, z), ox as f32 / FINE as f32)
                            } else if oz != 0 && ox == 0 && (coarse(cx, cz) || (cx > 0 && coarse(cx - 1, cz))) {
                                height(x, cz * FINE).lerp(height(x, (cz + 1) * FINE), oz as f32 / FINE as f32)
                            } else {
                                height(x, z)
                            };
                            pos.push([p.x, h, p.y]);
                            (pos.len() as u32 - 1, lay.edge_distance(p) - LINE)
                        })
                    });
                    for tri in [[quad[0], quad[1], quad[2]], [quad[2], quad[1], quad[3]]] {
                        // on garde ce qui est au-delà du milieu du muret
                        let mut kept: Vec<u32> = Vec::with_capacity(4);
                        for k in 0..3 {
                            let (va, vb) = (tri[k], tri[(k + 1) % 3]);
                            if va.1 >= 0.0 {
                                kept.push(va.0);
                            }
                            if (va.1 >= 0.0) != (vb.1 >= 0.0) {
                                let key = (va.0.min(vb.0), va.0.max(vb.0));
                                kept.push(*cuts.entry(key).or_insert_with(|| {
                                    let (pa, pb) = (Vec3::from(pos[va.0 as usize]), Vec3::from(pos[vb.0 as usize]));
                                    let p = pa.lerp(pb, va.1 / (va.1 - vb.1)).xz();
                                    pos.push([p.x, ground(p), p.y]);
                                    pos.len() as u32 - 1
                                }));
                            }
                        }
                        for k in 2..kept.len() {
                            index.extend([kept[0], kept[k - 1], kept[k]]);
                        }
                    }
                }
            }
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, pos.iter().map(|p| [p[0] / tile, p[2] / tile]).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_indices(Indices::U32(index));
    mesh.compute_smooth_normals();
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_lissage_ne_replie_pas_les_bouts() {
        // une ligne ouverte bien droite reste droite, jusqu'à ses deux bouts
        let line: Vec<Vec2> = (0..60).map(|k| Vec2::new(k as f32 * 0.2, 3.0)).collect();
        for (a, b) in line.iter().zip(smoothed(&line)) {
            assert!(a.distance(b) < 1e-3, "{a} {b}");
        }
    }
}
