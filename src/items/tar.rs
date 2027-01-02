//! Les huiles : goudron, multicolore, mauve collante (`OilKind`). Toutes ont la
//! même forme et collent de la même façon ; couleurs, relief et fils changent.
//!
//! Le goudron : la flaque que laisse l'objet « huile » (et le camion), les
//! voitures qu'il noircit et les traces qu'elles sèment ensuite.
//!
//! La glissade commence dès qu'une ROUE touche la flaque (`touches`) ; sa
//! force et sa durée sont dans `player/drive.rs`. Tout le reste est pour
//! l'œil, sans rien en réseau : la forme vient du numéro de la flaque, la même
//! chez tous, et chacun voit lui-même quelles voitures roulent dedans.

use crate::*;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, NotShadowCaster};
use bevy::math::Affine3A;
use bevy::render::mesh::{MeshAabb, VertexAttributeValues};
use bevy::render::render_resource::{AsBindGroup, ShaderRef};

/// Côté d'un morceau de goudron (m)
const CELL: f32 = VOXEL_SIZE;
/// Épaisseur du bord, et du milieu
const THIN: f32 = 0.05;
const THICK: f32 = 0.09;
/// Une trace au sol : sa longueur (m), et combien de dessins de plus en plus
/// troués
const PIECE: f32 = 0.6;
const FADES: usize = 5;
/// ... et de dessins différents à chaque fois, pour ne pas se répéter
const KINDS: usize = 5;
/// Temps que met la flaque à s'étaler, puis à disparaître (s)
const SPREAD: f32 = 0.3;
const DRY: f32 = 0.6;

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct TarExt {
    #[uniform(100)]
    params: Vec4,
}

impl MaterialExtension for TarExt {
    fn fragment_shader() -> ShaderRef {
        "shaders/goudron.wgsl".into()
    }
}

pub(crate) type TarMaterial = ExtendedMaterial<StandardMaterial, TarExt>;

/// La boue collée (`fx/mud_lab.rs`) ; `smooth` : bords arrondis par le shader
pub(crate) fn mud_material(smooth: bool) -> TarMaterial {
    TarMaterial {
        base: StandardMaterial { perceptual_roughness: if smooth { 0.35 } else { 0.8 }, reflectance: if smooth { 0.35 } else { 0.1 }, attenuation_color: crate::fx::mud_lab::sky_tint(), ..default() },
        extension: TarExt { params: Vec4::new(0.0, 0.0, if smooth { 3.0 } else { 0.0 }, 0.0) },
    }
}

fn material(amount: f32, kind: OilKind) -> TarMaterial {
    TarMaterial {
        // (plus lisse, il refléterait le ciel : gris, on ne le verrait plus sur la route)
        base: StandardMaterial {
            perceptual_roughness: if kind == OilKind::Glue { 0.35 } else { 0.7 },
            reflectance: if kind == OilKind::Glue { 0.35 } else { 0.1 },
            ..default()
        },
        // (3e nombre : la sorte, dont le shader tire l'arc-en-ciel)
        extension: TarExt { params: Vec4::new(amount, TAR_EDGE_GLOW.get(), kind as u8 as f32, 0.0) },
    }
}

pub(crate) fn set_amount(materials: &mut Assets<TarMaterial>, handle: &Handle<TarMaterial>, amount: f32) {
    // (renvoyée à la carte graphique seulement si ça se voit)
    let amount = (amount * 40.0).round() / 40.0;
    if materials.get(handle).is_some_and(|m| m.extension.params.x != amount) {
        if let Some(m) = materials.get_mut(handle) {
            m.extension.params.x = amount;
        }
    }
}

// ───────────────────────── Formes ─────────────────────────

/// Un tirage (0 à 1) toujours le même pour les mêmes nombres
fn dice(a: i32, b: i32, seed: u32) -> f32 {
    let n = (a.wrapping_mul(374_761_393)).wrapping_add(b.wrapping_mul(668_265_263)) as u32 ^ seed.wrapping_mul(2_654_435_769);
    let n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    (n ^ (n >> 16)) as f32 / u32::MAX as f32
}

/// Couleurs (linéaires) : l'huile et les deux du bord. La multicolore n'a que
/// des nombres pour le shader : (place dans l'arc-en-ciel, clarté, 0)
struct Colors(OilKind, [Vec3; 3]);

impl Colors {
    fn now(kind: OilKind) -> Self {
        let linear = |k: &crate::config::knobs::KC| k.col().to_linear().to_vec3();
        let main = linear(if kind == OilKind::Glue { &GLUE_COLOR } else { &TAR_COLOR });
        Colors(kind, [main, linear(&TAR_EDGE_A), linear(&TAR_EDGE_B)])
    }

    /// Le milieu ; `at` : la case, `deep` : sa profondeur dans la flaque
    fn fill(&self, dice: f32, at: Vec3, deep: f32) -> Vec3 {
        match self.0 {
            OilKind::Tar => self.1[0] * (0.7 + 0.7 * dice),
            OilKind::Rainbow => {
                // (par couches : bord bleu et rose, puis jaune, cœur vert)
                let waves = 0.10 * (at.x * 0.45 + at.z * 0.2).sin() + 0.10 * (at.z * 0.33).sin();
                Vec3::new((deep * 1.71 + (waves + at.y * 0.11) * 0.9 + 0.55).rem_euclid(1.0), 0.9 + 0.1 * dice, 0.0)
            }
            // (quelques cases claires, comme mouillées)
            OilKind::Glue if dice > 0.94 => self.1[0].lerp(Vec3::ONE, 0.16),
            OilKind::Glue => self.1[0] * (0.75 + 0.45 * dice),
        }
    }

    /// Ce qui colle : la multicolore y est bariolée, une teinte par voxel
    fn stuck(&self, dice: f32, at: Vec3) -> Vec3 {
        let c = self.fill(dice, at, 0.0);
        if self.0 == OilKind::Rainbow { Vec3::new((c.x + dice * 0.85).fract(), c.y, 0.0) } else { c }
    }

    /// Le bord, irisé : violet, bleu clair, ou violet sombre
    fn edge(&self, dice: f32) -> Vec3 {
        match self.0 {
            OilKind::Tar if dice < 0.4 => self.1[1],
            OilKind::Tar if dice < 0.65 => self.1[2],
            OilKind::Tar => self.1[1] * 0.22,
            OilKind::Rainbow => Vec3::new(dice, 0.05, 0.0),
            OilKind::Glue => self.1[0] * 0.3,
        }
    }

    /// Un côté, un peu plus sombre
    fn side(&self, c: Vec3) -> Vec3 {
        if self.0 == OilKind::Rainbow { Vec3::new(c.x, c.y * 0.8, 0.0) } else { c * 0.8 }
    }
}

#[derive(Default)]
pub(crate) struct Shape {
    pub(crate) pos: Vec<[f32; 3]>,
    pub(crate) nrm: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    pub(crate) idx: Vec<u32>,
}

impl Shape {
    pub(crate) fn is_empty(&self) -> bool {
        self.idx.is_empty()
    }

    /// Un sommet seul (surface lisse), à relier ensuite avec `quad`
    pub(crate) fn point(&mut self, p: Vec3, n: Vec3, c: Vec3) -> u32 {
        self.pos.push(p.to_array());
        self.nrm.push(n.to_array());
        self.col.push([c.x, c.y, c.z, 1.0]);
        self.uv.push([0.0, 0.0]);
        self.pos.len() as u32 - 1
    }

    pub(crate) fn quad(&mut self, q: [u32; 4]) {
        self.idx.extend([0, 1, 2, 0, 2, 3].map(|k| q[k]));
    }

    pub(crate) fn triangle(&mut self, q: [Vec3; 3], c: Vec3) {
        self.triangle_from(q, c, 0.0);
    }

    pub(crate) fn triangle_from(&mut self, q: [Vec3; 3], c: Vec3, from: f32) {
        let n = (q[1] - q[0]).cross(q[2] - q[0]).normalize_or(Vec3::Y);
        let k = q.map(|p| self.point(p, n, c));
        k.into_iter().for_each(|i| self.uv[i as usize][1] = from);
        self.idx.extend(k);
    }

    /// Une face dont chaque coin a sa quantité (`face` : la même partout)
    pub(crate) fn face_from(&mut self, q: [Vec3; 4], c: Vec3, from: [f32; 4]) {
        self.face(q, c, false, 0.0);
        let n = self.uv.len() - 4;
        for (k, f) in from.into_iter().enumerate() {
            self.uv[n + k][1] = f;
        }
    }

    /// Une face, ses coins dans le sens où on la voit de dehors ; `from` :
    /// quantité de goudron à partir de laquelle elle se voit
    pub(crate) fn face(&mut self, q: [Vec3; 4], c: Vec3, edge: bool, from: f32) {
        let n = (q[2] - q[0]).cross(q[3] - q[1]).normalize_or(Vec3::Y);
        let base = self.pos.len() as u32;
        for p in q {
            self.pos.push(p.to_array());
            self.nrm.push(n.to_array());
            self.col.push([c.x, c.y, c.z, 1.0]);
            self.uv.push([edge as u8 as f32, from]);
        }
        self.idx.extend([0, 1, 2, 0, 2, 3].map(|k| base + k));
    }

    /// Un pavé, seulement les faces voulues (+x, -x, +y, -y, +z, -z)
    pub(crate) fn block(&mut self, lo: Vec3, hi: Vec3, sides: [bool; 6], c: Vec3, edge: bool, from: f32) {
        let p = |x: u8, y: u8, z: u8| Vec3::new([lo.x, hi.x][x as usize], [lo.y, hi.y][y as usize], [lo.z, hi.z][z as usize]);
        let faces = [
            [p(1, 0, 0), p(1, 1, 0), p(1, 1, 1), p(1, 0, 1)],
            [p(0, 0, 0), p(0, 0, 1), p(0, 1, 1), p(0, 1, 0)],
            [p(0, 1, 0), p(0, 1, 1), p(1, 1, 1), p(1, 1, 0)],
            [p(0, 0, 0), p(1, 0, 0), p(1, 0, 1), p(0, 0, 1)],
            [p(0, 0, 1), p(1, 0, 1), p(1, 1, 1), p(0, 1, 1)],
            [p(0, 0, 0), p(0, 1, 0), p(1, 1, 0), p(1, 0, 0)],
        ];
        for (q, _) in faces.into_iter().zip(sides).filter(|f| f.1) {
            self.face(q, c, edge, from);
        }
    }

    pub(crate) fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// Les cases d'une flaque et leur profondeur (0 au bord) : un milieu cabossé
/// qui couvre toute la zone où l'on glisse (`radius`), des bras éclaboussés
/// tout autour et des gouttes au bout
fn puddle(kind: OilKind, id: u32, radius: f32) -> HashMap<IVec2, f32> {
    let mut n = 0;
    let mut roll = |lo: f32, hi: f32| {
        n += 1;
        lo + (hi - lo) * dice(n, 7, id)
    };
    // (centre, rayon) de ronds qui se fondent les uns dans les autres
    if kind == OilKind::Rainbow {
        // un ruban : chaque rond a quelques petits bras
        let mut rounds = ribbon(id, radius).to_vec();
        for (c, r) in rounds.clone() {
            for k in 0..5 {
                let dir = Vec2::from_angle((k as f32 + roll(-0.4, 0.4)) / 5.0 * TAU);
                rounds.push((c + dir * r * roll(0.9, 1.35), r * roll(0.14, 0.28)));
            }
        }
        return fill_rounds(&rounds, radius * 4.6, id);
    }
    let mut rounds = vec![(Vec2::ZERO, radius)];
    for k in 0..5 {
        let a = (k as f32 + roll(-0.35, 0.35)) / 5.0 * TAU;
        rounds.push((Vec2::from_angle(a) * radius * roll(0.55, 0.85), radius * roll(0.25, 0.45)));
    }
    let arms = 9;
    for k in 0..arms {
        let dir = Vec2::from_angle((k as f32 + roll(-0.3, 0.3)) / arms as f32 * TAU);
        let long = radius * roll(1.15, 1.6);
        for t in [0.6, 0.8, 1.0] {
            rounds.push((dir * long * t, radius * (0.29 - 0.17 * t)));
        }
        if roll(0.0, 1.0) < 0.75 {
            rounds.push((dir * long * roll(1.15, 1.25), radius * roll(0.05, 0.09)));
        }
    }
    fill_rounds(&rounds, radius * 2.2, id)
}

/// Les cases couvertes par des ronds qui se fondent, à moins de `reach` m
fn fill_rounds(rounds: &[(Vec2, f32)], reach: f32, id: u32) -> HashMap<IVec2, f32> {
    let far = (reach / CELL).ceil() as i32;
    let mut cells = HashMap::new();
    for i in -far..far {
        for j in -far..far {
            let p = (Vec2::new(i as f32, j as f32) + 0.5) * CELL;
            let sum: f32 = rounds
                .iter()
                .map(|(c, r)| {
                    let q = r * r / (p.distance_squared(*c) + 0.002);
                    q * q * q.sqrt()
                })
                .sum();
            let sum = sum + 0.35 * (dice(i, j, id) - 0.5);
            if sum > 1.0 {
                cells.insert(IVec2::new(i, j), (sum.ln() / 3.2).min(1.0));
            }
        }
    }
    cells
}

/// Hauteur du sol à chaque coin de case
fn corners(cells: &HashMap<IVec2, f32>, height: impl Fn(Vec2) -> f32) -> HashMap<IVec2, f32> {
    let mut at = HashMap::new();
    for c in cells.keys() {
        for d in [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE] {
            at.entry(*c + d).or_insert_with(|| height((*c + d).as_vec2() * CELL));
        }
    }
    at
}

/// Le maillage d'une flaque, posé sur le relief
fn puddle_mesh(kind: OilKind, id: u32, radius: f32, cells: &HashMap<IVec2, f32>, floor: &HashMap<IVec2, f32>) -> Mesh {
    let colors = Colors::now(kind);
    let mut s = Shape::default();
    let thick = |c: IVec2| {
        cells.get(&c).map(|d| match kind {
            // (la collante fait des bosses, comme du chewing-gum)
            OilKind::Glue if *d > 0.2 => THICK + 0.05 * (dice(c.x.div_euclid(2), c.y.div_euclid(2), id) * 3.0).floor(),
            _ if *d > 0.2 => THICK,
            _ => THIN,
        })
    };
    for (&c, &deep) in cells {
        let top = thick(c).unwrap_or(THIN);
        let border = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y].iter().any(|d| !cells.contains_key(&(c + *d)));
        let roll = dice(c.x, c.y, id ^ 0x55);
        // (la multicolore : seulement quelques cases sombres sur le bord)
        let dark = if kind == OilKind::Rainbow { 0.18 } else { 0.8 };
        let edge = border && roll < dark;
        let color = if edge { colors.edge(roll / dark) } else { colors.fill(roll, Vec3::new(c.x as f32, 0.0, c.y as f32), deep) };
        // (elle s'étale depuis le milieu, et sèche par les bras)
        let far = if kind == OilKind::Rainbow { 4.0 } else { 2.2 };
        let from = ((c.as_vec2() + 0.5).length() * CELL / (radius * far)).min(0.9);
        let at = |d: IVec2, up: f32| {
            let k = c + d;
            Vec3::new(k.x as f32 * CELL, floor.get(&k).copied().unwrap_or(0.0) + up, k.y as f32 * CELL)
        };
        let (a, b, e, f) = (IVec2::ZERO, IVec2::Y, IVec2::ONE, IVec2::X);
        s.face([at(a, top), at(b, top), at(e, top), at(f, top)], color, edge, from);
        for (d, p, q) in [(IVec2::X, e, f), (IVec2::NEG_X, a, b), (IVec2::Y, b, e), (IVec2::NEG_Y, f, a)] {
            let next = thick(c + d);
            if next.is_none_or(|n| n < top) {
                let low = next.unwrap_or(-0.05);
                s.face([at(p, top), at(p, low), at(q, low), at(q, top)], colors.side(color), edge, from);
            }
        }
        // bulles de la collante
        if kind == OilKind::Glue && deep > 0.25 && dice(c.y, c.x, id ^ 0x77) > 0.94 {
            let size = 0.05 + 0.05 * dice(c.y, c.x, id);
            let mid = at(IVec2::ZERO, top) + Vec3::new(CELL * 0.5, 0.0, CELL * 0.5);
            s.block(mid - Vec3::new(size, 0.0, size), mid + Vec3::new(size, size * 1.6, size), [true, true, true, false, true, true], colors.fill(0.97, Vec3::ZERO, deep), false, from);
        }
    }
    s.mesh()
}

/// Un morceau de trace de pneu, de plus en plus troué (`n` : `KINDS` dessins par degré)
fn track_mesh(kind: OilKind, n: usize) -> Mesh {
    let (fade, seed) = (n / KINDS, n as u32 * 3);
    let colors = Colors::now(kind);
    let mut s = Shape::default();
    let (wide, long) = (2, (PIECE / CELL).round() as i32);
    for i in 0..wide {
        for j in 0..long {
            if dice(i, j, seed + 11) < fade as f32 / FADES as f32 * 0.95 {
                continue;
            }
            let roll = dice(i, j, seed + 240);
            let edge = roll < 0.07;
            let c = if edge { colors.edge(roll / 0.07) } else { colors.fill(roll, Vec3::new(i as f32 * 2.0, 0.0, j as f32 * 2.0), seed as f32 * 0.07) };
            let lo = Vec3::new((i - 1) as f32 * CELL, -0.04, j as f32 * CELL - PIECE * 0.5);
            s.block(lo, lo + Vec3::new(CELL, 0.05, CELL), [true, true, true, false, true, true], c, edge, 0.0);
        }
    }
    s.mesh()
}

/// Ce qui colle à une pièce : une croûte sur ses voxels du bas. `at` place la
/// pièce dans le repère de la voiture ; `blocked` dit si une case (centre,
/// repère de la voiture) est occupée.
fn crust(kind: OilKind, mesh: &Mesh, original: Option<&DentOriginal>, at: Affine3A, seed: u32, blocked: &dyn Fn(Vec3) -> bool) -> Shape {
    let colors = Colors::now(kind);
    let mut s = Shape::default();
    let e = if kind == OilKind::Glue { 0.035 } else { 0.02 };
    for (cell, shift) in voxels_of(mesh, original) {
        let lo = cell.as_vec3() * CELL;
        let mid = lo + CELL * 0.5;
        let p = at.transform_point3(mid);
        let sides = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z].map(|d| !blocked(at.transform_point3(mid + d * CELL)));
        if !sides.contains(&true) {
            continue;
        }
        // (par plaques : beaucoup en bas, presque rien à hauteur de capot)
        let q = p / CELL;
        let patch = 0.5 + 0.5 * (q.x * 0.9 + q.z * 0.75 + seed as f32).sin() * (q.z * 0.5 - q.y * 0.8).cos();
        let more = patch * TAR_BODY.get() - (0.12 + 0.13 * q.y.max(0.0));
        if more <= 0.0 {
            continue;
        }
        let roll = dice(cell.x * 31 + cell.y, cell.z * 17 + cell.y * 7, seed);
        // (le plus haut tombe en premier)
        let from = (0.75 - more * 1.1 + 0.25 * roll).clamp(0.02, 0.95);
        let glint = roll < 0.05;
        let c = if glint { colors.edge(roll / 0.05) } else { colors.stuck(roll, q) };
        s.block(lo + shift - e, lo + shift + CELL + e, sides, c, glint, from);
        // coulures
        if sides[3] && roll > 0.7 && p.y > 0.4 {
            let long = 0.1 + 0.6 * (roll - 0.7);
            let top = mid + shift - Vec3::Y * CELL * 0.5;
            let half = Vec3::new(0.04, 0.0, 0.04);
            s.block(top - half - Vec3::Y * long, top + half, [true; 6], colors.stuck(roll, q), false, from + 0.03);
        }
    }
    s
}

/// Les voxels d'un maillage, et de combien les chocs les ont déplacés
pub(crate) fn voxels_of(mesh: &Mesh, original: Option<&DentOriginal>) -> HashMap<IVec3, Vec3> {
    let mut out = HashMap::new();
    let (Some(VertexAttributeValues::Float32x3(pos)), Some(idx)) = (mesh.attribute(Mesh::ATTRIBUTE_POSITION), mesh.indices()) else { return out };
    let first = original.map_or(pos, |o| &o.0);
    let idx: Vec<usize> = idx.iter().collect();
    for t in idx.chunks_exact(3) {
        let [Some(a), Some(b), Some(c)] = [0, 1, 2].map(|k| first.get(t[k]).map(|p| Vec3::from(*p))) else { continue };
        let n = (b - a).cross(c - a).normalize_or_zero();
        let mid = (a + b + c) / 3.0;
        let cell = ((mid - n * CELL * 0.5) / CELL).floor().as_ivec3();
        out.entry(cell).or_insert_with(|| t.iter().map(|k| Vec3::from(pos[*k])).sum::<Vec3>() / 3.0 - mid);
    }
    out
}

/// Ce qui colle à une jante : des plaques sur ses deux côtés
fn hub_mesh(kind: OilKind, radius: f32, half: f32, seed: u32) -> Mesh {
    let colors = Colors::now(kind);
    let mut s = Shape::default();
    let (size, reach) = (CELL * 0.5, radius * 0.72);
    let n = (reach / size).ceil() as i32;
    for y in -n..n {
        for z in -n..n {
            let mid = Vec2::new(y as f32 + 0.5, z as f32 + 0.5) * size;
            let roll = dice(y, z, seed);
            if mid.length() > reach || roll < 0.12 {
                continue;
            }
            let from = (0.15 + 0.8 * dice(z, y, seed + 3)).min(0.95);
            for side in [-1.0_f32, 1.0] {
                let x = side * (half - 0.01);
                let (lo, hi) = (x.min(x + side * 0.025), x.max(x + side * 0.025));
                s.block(
                    Vec3::new(lo, mid.x - size * 0.5, mid.y - size * 0.5),
                    Vec3::new(hi, mid.x + size * 0.5, mid.y + size * 0.5),
                    [side > 0.0, side < 0.0, true, true, true, true],
                    colors.stuck(roll, Vec3::new(0.0, y as f32, z as f32)),
                    false,
                    from,
                );
            }
        }
    }
    s.mesh()
}

// ───────────────────────── La flaque ─────────────────────────

#[derive(Component)]
pub(crate) struct OilVisual {
    pub(crate) id: u32,
    kind: OilKind,
    radius: f32,
    cells: HashMap<IVec2, f32>,
    floor: HashMap<IVec2, f32>,
    material: Handle<TarMaterial>,
    age: f32,
    /// Temps depuis qu'elle n'est plus dans la liste (elle sèche)
    gone: f32,
}

/// Une de ces roues touche-t-elle une huile, et laquelle ? (`see` : la place d'une flaque
/// vue de cette voiture, pour la planète)
fn wheel_in<'a>(slicks: impl Iterator<Item = &'a OilSlick>, ground: &Ground, tf: &Transform, model: u8, see: impl Fn(Vec2, Vec2) -> (Vec2, Vec2)) -> Option<OilKind> {
    let around = |o: &(Vec2, f32, OilKind)| o.0.distance(tf.translation.xz()) < o.1 + 4.0;
    let near: Vec<(Vec2, f32, OilKind)> = slicks.flat_map(|o| o.spots(see(o.pos, o.dir)).into_iter().map(|(p, r)| (p, r, o.kind))).filter(around).collect();
    if near.is_empty() {
        return None;
    }
    car_dims(model).wheels.iter().find_map(|(x, z)| {
        let p = tf.transform_point(Vec3::new(*x, 0.0, *z));
        // (ni en l'air, ni sur le plateau du camion)
        near.iter().find(|o| o.0.distance(p.xz()) < o.1).filter(|_| p.y - ground.fixed_height(p.x, p.z) < 0.35).map(|o| o.2)
    })
}

/// La voiture en cours de calcul (`drive_one`) roule-t-elle dans une huile ?
pub(crate) fn touches(net: &Net, ground: &Ground, tf: &Transform, model: u8) -> Option<OilKind> {
    wheel_in(net.oil.iter(), ground, tf, model, crate::sphere::seen_dir)
}

/// Cette voiture a-t-elle une roue dans cette flaque ?
pub(crate) fn rolls_on(o: &OilSlick, ground: &Ground, tf: &Transform, model: u8, see: impl Fn(Vec2, Vec2) -> (Vec2, Vec2)) -> bool {
    wheel_in(std::iter::once(o), ground, tf, model, see).is_some()
}

/// Affiche les flaques de la liste synchronisée dans `Net`, et fait sécher
/// celles qui n'y sont plus
pub(crate) fn show_tar(
    mut commands: Commands,
    (net, ground, time): (Res<Net>, Res<Ground>, Res<Time>),
    mut meshes: ResMut<Assets<Mesh>>,
    materials: Option<ResMut<Assets<TarMaterial>>>,
    mut shown: Query<(Entity, &mut OilVisual, &mut Transform, &mut Mesh3d)>,
) {
    let Some(mut materials) = materials else { return };
    let dt = time.delta_secs();
    let mut seen: HashSet<u32> = HashSet::new();
    for (entity, mut v, mut tf, mut mesh) in &mut shown {
        let before = v.age;
        v.age += dt;
        let there = net.oil.iter().find(|o| o.id == v.id);
        if let Some(o) = there {
            seen.insert(v.id);
            (tf.translation.x, tf.translation.z) = (o.pos.x, o.pos.y);
            tf.rotation = facing(o);
        } else {
            v.gone += dt;
            if v.gone > DRY {
                commands.entity(entity).despawn_recursive();
                continue;
            }
        }
        set_amount(&mut materials, &v.material, (v.age / SPREAD).min(1.0) * (1.0 - v.gone / DRY));
        // le sol s'est creusé dessous : elle le suit
        if (before / 0.4).floor() != (v.age / 0.4).floor() {
            let at = *tf;
            let floor = corners(&v.cells, |p| height_from(&ground, &at, p));
            if floor.iter().any(|(k, h)| v.floor.get(k).is_none_or(|old| (old - h).abs() > 0.02)) {
                mesh.0 = meshes.add(puddle_mesh(v.kind, v.id, v.radius, &v.cells, &floor));
                v.floor = floor;
            }
        }
    }
    for o in net.oil.iter().filter(|o| !seen.contains(&o.id)) {
        let radius = o.radius();
        let cells = puddle(o.kind, o.id, radius);
        let tf = Transform::from_xyz(o.pos.x, 0.0, o.pos.y).with_rotation(facing(o));
        let floor = corners(&cells, |p| height_from(&ground, &tf, p));
        let material = materials.add(material(0.0, o.kind));
        commands.spawn((
            Mesh3d(meshes.add(puddle_mesh(o.kind, o.id, radius, &cells, &floor))),
            MeshMaterial3d(material.clone()),
            tf,
            NotShadowCaster,
            OilVisual { id: o.id, kind: o.kind, radius, cells, floor, material, age: 0.0, gone: 0.0 },
        ));
    }
}

/// Le ruban multicolore part dans le sens où roulait la voiture
fn facing(o: &OilSlick) -> Quat {
    if o.kind == OilKind::Rainbow { Quat::from_rotation_y((-o.dir.x).atan2(-o.dir.y)) } else { Quat::IDENTITY }
}

fn height_from(ground: &Ground, tf: &Transform, p: Vec2) -> f32 {
    let w = tf.transform_point(Vec3::new(p.x, 0.0, p.y));
    ground.fixed_height(w.x, w.z)
}

// ───────────────────────── Ce qui colle ─────────────────────────

/// Sur chaque voiture, et sur le camion : le goudron ramassé
#[derive(Component, Default)]
pub(crate) struct Tar {
    /// Temps (s) avant d'être propre
    left: f32,
    /// L'huile ramassée, et si une roue est dedans en ce moment
    kind: OilKind,
    inside: bool,
    /// Croûtes : (entité, pièce qu'elle suit, place du maillage sous la pièce)
    coats: Vec<(Entity, Entity, Affine3A)>,
    hubs: Vec<Entity>,
    material: Option<Handle<TarMaterial>>,
    /// Cabossée depuis : la croûte est à refaire
    stale: bool,
    wait: f32,
    /// Chemin (m) depuis la dernière trace posée
    rolled: f32,
    /// Traces déjà posées
    laid: i32,
}

impl Tar {
    /// Ce qui reste collé, de 0 à 1 : tout pendant un moment, puis ça s'en va
    pub(crate) fn amount(&self) -> f32 {
        (self.left / TAR_STICK_TIME.get().max(0.1) / 0.6).clamp(0.0, 1.0)
    }

    /// L'huile dans laquelle elle roule en ce moment
    pub(crate) fn wading(&self) -> Option<OilKind> {
        self.inside.then_some(self.kind)
    }

    /// Couleur (linéaire) sur les pneus ; rouge négatif : arc-en-ciel (`pneu.wgsl`)
    pub(crate) fn paint(&self) -> Vec3 {
        match self.kind {
            OilKind::Tar => TAR_COLOR.col().to_linear().to_vec3(),
            OilKind::Glue => GLUE_COLOR.col().to_linear().to_vec3(),
            OilKind::Rainbow => Vec3::NEG_X,
        }
    }

    /// Une autre huile la couvre : l'ancienne s'en va d'abord
    fn dip(&mut self, commands: &mut Commands, kind: OilKind) {
        if self.kind != kind {
            for e in self.coats.drain(..).map(|c| c.0).chain(self.hubs.drain(..)) {
                if let Some(c) = commands.get_entity(e) {
                    c.despawn_recursive();
                }
            }
            (self.kind, self.material) = (kind, None);
        }
        self.left = TAR_STICK_TIME.get();
    }
}

#[derive(Component)]
pub(crate) struct TarCoat;

/// Traces au sol, de plus en plus trouées
#[derive(Default)]
pub(crate) struct Tracks([Option<(Vec<Handle<Mesh>>, Handle<TarMaterial>)>; 3]);

type TarCar<'a> = (Entity, &'a Transform, &'a CarModel, Option<&'a VehicleBody>, Option<&'a RemoteMotion>, &'a mut Tar);

/// Une voiture passe dans une flaque : elle se couvre de goudron, sème des
/// traces derrière elle, puis redevient propre
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn stick_tar(
    mut commands: Commands,
    (net, ground, time): (Res<Net>, Res<Ground>, Res<Time>),
    mut cars: Query<TarCar, (Without<Truck>, Without<TarCoat>)>,
    mut trucks: Query<(Entity, &Truck, &mut Tar)>,
    parts: Query<(&CarPart, &Parent)>,
    children: Query<&Children>,
    (spots, shapes): (Query<&Transform, Without<TarCoat>>, Shapes),
    mut coats: Query<&mut Transform, With<TarCoat>>,
    wheels: Query<(Entity, &WheelRot, &Parent)>,
    mut meshes: ResMut<Assets<Mesh>>,
    materials: Option<ResMut<Assets<TarMaterial>>>,
    (mut hits, mut blasts): (EventReader<VehicleImpact>, EventReader<RocketHit>),
    mut tracks: Local<Tracks>,
) {
    let Some(mut materials) = materials else { return };
    let dt = time.delta_secs();
    let hurt: HashSet<Entity> = hits.read().map(|h| h.entity).chain(blasts.read().map(|b| b.entity)).collect();
    for (car, tf, model, body, motion, mut tar) in &mut cars {
        let view = crate::sphere::around(tf.translation.xz());
        let puddle = wheel_in(net.oil.iter(), &ground, tf, model.0, |p, dir| view.see_dir(p, dir));
        if tar.inside != puddle.is_some() {
            tar.inside = puddle.is_some();
        }
        if let Some(kind) = puddle {
            tar.dip(&mut commands, kind);
        }
        if tar.left <= 0.0 {
            continue;
        }
        // (voiture remise à neuf : ses pièces ont été refaites, propres)
        if tar.hubs.iter().any(|h| coats.get(*h).is_err()) {
            *tar = Tar { material: tar.material.take(), kind: tar.kind, ..default() };
            continue;
        }
        tar.left -= dt;
        tar.wait -= dt;
        tar.stale |= hurt.contains(&car);
        if tar.left <= 0.0 || (tar.stale && tar.wait <= 0.0) {
            for (e, ..) in std::mem::take(&mut tar.coats) {
                if coats.contains(e) {
                    commands.entity(e).despawn();
                }
            }
        }
        if tar.left <= 0.0 {
            clean_hubs(&mut commands, &mut tar);
            continue;
        }
        let kind = tar.kind;
        let shell = tar.material.get_or_insert_with(|| materials.add(material(1.0, kind))).clone();
        set_amount(&mut materials, &shell, tar.amount());
        if tar.hubs.is_empty() {
            tar.hubs = hubs_of(&mut commands, car, &shell, &wheels, &children, &shapes, &mut meshes, &|radius, half| hub_mesh(kind, radius, half, car.index()));
            tar.stale = true;
            tar.wait = 0.0;
        }
        if tar.stale && tar.wait <= 0.0 {
            (tar.stale, tar.wait) = (false, 0.4);
            tar.coats = coat(&mut commands, car, &shell, &parts, &children, &spots, &shapes, &mut meshes, &|m, original, at, blocked| crust(kind, m, original, at, car.index(), blocked));
        }
        // la croûte suit sa pièce (capot, portes) et part avec elle
        tar.coats.retain(|(e, part, under)| {
            let held = parts.get(*part).is_ok_and(|(_, p)| p.get() == car);
            if !held {
                commands.entity(*e).despawn();
            } else if let (Ok(mut at), Ok(p)) = (coats.get_mut(*e), spots.get(*part)) {
                *at = Transform::from_matrix(Mat4::from(p.compute_affine() * *under));
            }
            held
        });
        // traces au sol
        let vel = body.map(|b| b.vel.xz()).or(motion.map(|m| m.vel)).unwrap_or(Vec2::ZERO);
        tar.rolled = (tar.rolled + vel.length() * dt).min(PIECE * 6.0);
        let way = vel.normalize_or_zero();
        while tar.rolled >= PIECE {
            tar.rolled -= PIECE;
            if way == Vec2::ZERO || TAR_TRACK_TIME.get() <= 0.0 {
                continue;
            }
            let fade = ((1.0 - tar.left / TAR_STICK_TIME.get().max(0.1)) * FADES as f32) as usize;
            let (shapes, mat) = tracks.0[kind as usize].get_or_insert_with(|| ((0..FADES * KINDS).map(|k| meshes.add(track_mesh(kind, k))).collect(), materials.add(material(1.0, kind))));
            for (x, z) in &car_dims(model.0).wheels[2..] {
                let p = tf.transform_point(Vec3::new(*x, 0.0, *z));
                let at = p.xz() - way * tar.rolled;
                if (p.y - ground.fixed_height(p.x, p.z)).abs() > 0.2 {
                    continue; // en l'air, ou sur le camion
                }
                tar.laid = tar.laid.wrapping_add(1);
                let drawing = (dice(tar.laid, 3, car.index()) * KINDS as f32) as usize % KINDS;
                let height = |d: f32| ground.fixed_height(at.x + way.x * d, at.y + way.y * d);
                let (back, front) = (height(-PIECE * 0.5), height(PIECE * 0.5));
                commands.spawn((
                    Mesh3d(shapes[fade.min(FADES - 1) * KINDS + drawing].clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_xyz(at.x, (back + front) * 0.5 + 0.03, at.y)
                        .with_rotation(Quat::from_rotation_y(way.x.atan2(way.y)) * Quat::from_rotation_x(-((front - back) / PIECE).atan())),
                    SkidMark { spawned: Instant::now(), life: Duration::from_secs_f32(TAR_TRACK_TIME.get()) },
                    NotShadowCaster,
                    FarCull(&VIEW_DIST_SMALL),
                ));
            }
        }
    }
    // le camion : seulement ses roues
    for (truck, state, mut tar) in &mut trucks {
        if state.oil_time.max(state.glue_time) > 0.0 {
            tar.dip(&mut commands, state.oil_kind);
        }
        if tar.left <= 0.0 {
            continue;
        }
        tar.left -= dt;
        if tar.left <= 0.0 {
            clean_hubs(&mut commands, &mut tar);
            continue;
        }
        let kind = tar.kind;
        let shell = tar.material.get_or_insert_with(|| materials.add(material(1.0, kind))).clone();
        set_amount(&mut materials, &shell, tar.amount());
        if tar.hubs.is_empty() {
            tar.hubs = hubs_of(&mut commands, truck, &shell, &wheels, &children, &shapes, &mut meshes, &|radius, half| hub_mesh(kind, radius, half, truck.index()));
        }
    }
}

fn clean_hubs(commands: &mut Commands, tar: &mut Tar) {
    for e in tar.hubs.drain(..) {
        if let Some(c) = commands.get_entity(e) {
            c.despawn_recursive();
        }
    }
}

pub(crate) type Shapes<'w, 's> = Query<'w, 's, (&'static Mesh3d, Option<&'static DentOriginal>), Without<TarCoat>>;

/// Colle ces plaques (`make` : rayon, demi-largeur) aux jantes d'un véhicule
#[allow(clippy::too_many_arguments)]
pub(crate) fn hubs_of(
    commands: &mut Commands,
    vehicle: Entity,
    shell: &Handle<TarMaterial>,
    wheels: &Query<(Entity, &WheelRot, &Parent)>,
    children: &Query<&Children>,
    shapes: &Shapes,
    meshes: &mut Assets<Mesh>,
    make: &dyn Fn(f32, f32) -> Mesh,
) -> Vec<Entity> {
    let mut out = Vec::new();
    let mut done: Option<Handle<Mesh>> = None;
    for (wheel, rot, _) in wheels.iter().filter(|w| w.2.get() == vehicle) {
        let shape = done.get_or_insert_with(|| {
            // (demi-largeur : le point le plus à l'extérieur de la roue)
            let half = std::iter::once(wheel)
                .chain(children.iter_descendants(wheel))
                .filter_map(|e| meshes.get(&shapes.get(e).ok()?.0 .0)?.compute_aabb())
                .map(|b| b.center.x.abs() + b.half_extents.x)
                .filter(|x| *x < rot.radius)
                .fold(0.14, f32::max);
            meshes.add(make(rot.radius, half))
        });
        let hub = commands.spawn((Mesh3d(shape.clone()), MeshMaterial3d(shell.clone()), Transform::default(), NotShadowCaster, TarCoat)).id();
        commands.entity(wheel).add_child(hub);
        out.push(hub);
    }
    out
}

/// (maillage, forme d'origine, place dans le repère de la voiture, case occupée ?)
pub(crate) type CrustMaker<'a> = &'a dyn Fn(&Mesh, Option<&DentOriginal>, Affine3A, &dyn Fn(Vec3) -> bool) -> Shape;

/// Fabrique les croûtes des pièces d'une voiture : (entité, pièce, place du
/// maillage sous la pièce). Enfants de la VOITURE, pas des pièces : le code des
/// dégâts, qui cabosse et arrache tout ce qui est sous une pièce, les ignore.
/// `make` : la croûte d'un maillage (voir `crust`)
#[allow(clippy::too_many_arguments)]
pub(crate) fn coat(
    commands: &mut Commands,
    car: Entity,
    shell: &Handle<TarMaterial>,
    parts: &Query<(&CarPart, &Parent)>,
    children: &Query<&Children>,
    spots: &Query<&Transform, Without<TarCoat>>,
    shapes: &Shapes,
    meshes: &mut Assets<Mesh>,
    make: CrustMaker,
) -> Vec<(Entity, Entity, Affine3A)> {
    // (pièce, maillage, place sous la pièce, verre)
    let mut found = Vec::new();
    for part in children.get(car).into_iter().flatten() {
        let Ok((which, _)) = parts.get(*part) else { continue };
        let mut todo = vec![(*part, Affine3A::IDENTITY)];
        while let Some((e, at)) = todo.pop() {
            if let Ok((mesh, original)) = shapes.get(e) {
                found.push((*part, mesh.0.clone(), original, at, is_glass(which.kind)));
            }
            for c in children.get(e).into_iter().flatten() {
                if let Ok(t) = spots.get(*c) {
                    todo.push((*c, at * t.compute_affine()));
                }
            }
        }
    }
    let place = |part: Entity, under: Affine3A| spots.get(part).map_or(under, |t| t.compute_affine() * under);
    let key = |p: Vec3| (p / CELL * 2.0).round().as_ivec3();
    let mut full: HashSet<IVec3> = HashSet::new();
    for (part, mesh, original, under, _) in &found {
        let Some(m) = meshes.get(mesh) else { continue };
        let at = place(*part, *under);
        full.extend(voxels_of(m, *original).keys().map(|c| key(at.transform_point3((c.as_vec3() + 0.5) * CELL))));
    }
    let mut out = Vec::new();
    for (part, mesh, original, under, glass) in found {
        let Some(m) = meshes.get(&mesh).filter(|_| !glass) else { continue };
        let at = place(part, under);
        let s = make(m, original, at, &|p| full.contains(&key(p)));
        if s.idx.is_empty() {
            continue;
        }
        let shape = meshes.add(s.mesh());
        let e = commands.spawn((Mesh3d(shape), MeshMaterial3d(shell.clone()), Transform::from_matrix(Mat4::from(at)), NotShadowCaster, TarCoat)).id();
        commands.entity(car).add_child(e);
        out.push((e, part, under));
    }
    out
}

// ───────────────────────── Fils de la collante ─────────────────────────

/// Les fils d'une voiture (un maillage pour ses quatre roues)
#[derive(Component)]
pub(crate) struct GlueStrands(Entity);

/// Où chaque roue tient encore à une flaque : (numéro, place dans la flaque)
#[derive(Default)]
pub(crate) struct Anchors(HashMap<Entity, [Option<(u32, Vec2)>; 4]>, Option<Handle<TarMaterial>>);

/// Un fil, en petits blocs : épais aux deux bouts, fin au milieu, qui pend et
/// s'amincit en s'étirant (`pulled` : 0 au repos, 1 près de casser)
fn strand(s: &mut Shape, colors: &Colors, (from, to): (Vec3, Vec3), pulled: f32, seed: i32) {
    let n = ((to - from).length() / 0.09).ceil().clamp(2.0, 40.0) as i32;
    for k in 0..=n {
        let u = k as f32 / n as f32;
        let sag = 4.0 * u * (1.0 - u) * 0.12 * (1.0 - pulled);
        let half = (0.025 + 0.065 * (2.0 * u - 1.0).abs().powi(2)) * (1.0 - 0.55 * pulled);
        let mid = from.lerp(to, u) - Vec3::Y * sag;
        s.block(mid - Vec3::new(half, half, 0.05), mid + Vec3::new(half, half, 0.05), [true; 6], colors.fill(dice(k, seed, 9), Vec3::ZERO, 0.0), false, 0.0);
    }
}

/// Entre la flaque mauve et les roues qui en sortent, des fils s'étirent puis
/// cassent. Seulement pour l'œil.
pub(crate) fn stretch_glue(
    mut commands: Commands,
    (net, ground): (Res<Net>, Res<Ground>),
    cars: Query<(Entity, &Transform, &CarModel), Without<GlueStrands>>,
    mut shown: Query<(Entity, &GlueStrands, &mut Transform, &mut Mesh3d)>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<TarMaterial>>>,
    mut held: Local<Anchors>,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else { return };
    let puddles = net.oil.iter().any(|o| o.kind == OilKind::Glue);
    if !puddles && shown.is_empty() {
        return;
    }
    let longest = GLUE_STRETCH.get();
    let mut drawn: HashMap<Entity, (Vec3, Shape)> = HashMap::new();
    let Anchors(anchors, skin) = &mut *held;
    anchors.retain(|e, _| cars.contains(*e));
    if puddles && longest > 0.0 {
        let colors = Colors::now(OilKind::Glue);
        for (car, tf, model) in &cars {
            let view = crate::sphere::around(tf.translation.xz());
            let glue: Vec<(u32, Vec2, f32)> = net.oil.iter().filter(|o| o.kind == OilKind::Glue).map(|o| (o.id, view.see(o.pos), o.radius())).filter(|o| o.1.distance(tf.translation.xz()) < o.2 + longest + 4.0).collect();
            if glue.is_empty() {
                anchors.remove(&car);
                continue;
            }
            let own = anchors.entry(car).or_default();
            let mut shape = Shape::default();
            for (w, (x, z)) in car_dims(model.0).wheels.iter().enumerate().take(4) {
                let p = tf.transform_point(Vec3::new(*x, 0.0, *z));
                let low = p.y - ground.fixed_height(p.x, p.z);
                if let Some((id, at, _)) = glue.iter().find(|o| o.1.distance(p.xz()) < o.2).filter(|_| low < 0.35) {
                    own[w] = Some((*id, p.xz() - *at));
                    continue;
                }
                let Some((id, offset)) = own[w] else { continue };
                let at = glue.iter().find(|o| o.0 == id).map(|o| o.1 + offset);
                let Some(at) = at.filter(|a| a.distance(p.xz()) < longest && low < 1.5) else {
                    own[w] = None; // il casse
                    continue;
                };
                let pulled = at.distance(p.xz()) / longest;
                let foot = Vec3::new(at.x, ground.fixed_height(at.x, at.y) + 0.14, at.y) - tf.translation;
                let side = tf.right().as_vec3() * 0.11;
                for k in [-1.0_f32, 1.0] {
                    // (à mi-hauteur, derrière la roue)
                    let top = p + Vec3::Y * (0.38 + 0.14 * k) + tf.back().as_vec3() * 0.36 + side * k - tf.translation;
                    strand(&mut shape, &colors, (foot + side * k * 1.6, top), pulled, w as i32 * 2 + k as i32);
                }
            }
            if !shape.idx.is_empty() {
                drawn.insert(car, (tf.translation, shape));
            }
        }
    }
    for (e, of, mut tf, mut mesh) in &mut shown {
        match drawn.remove(&of.0) {
            Some((at, shape)) => {
                tf.translation = at;
                mesh.0 = meshes.add(shape.mesh());
            }
            None => commands.entity(e).despawn(),
        }
    }
    for (car, (at, shape)) in drawn {
        let skin = skin.get_or_insert_with(|| materials.add(material(1.0, OilKind::Glue))).clone();
        commands.spawn((Mesh3d(meshes.add(shape.mesh())), MeshMaterial3d(skin), Transform::from_translation(at), NotShadowCaster, GlueStrands(car)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le dessin couvre toute la zone où l'on glisse, et ne va pas trop loin
    #[test]
    fn puddles_cover_the_slippery_part() {
        for radius in [0.8, 1.8, 4.0] {
            for id in 0..12 {
                let cells = puddle(OilKind::Tar, id, radius);
                let far = (radius * 0.93 / CELL) as i32;
                for i in -far..far {
                    for j in -far..far {
                        let p = (Vec2::new(i as f32, j as f32) + 0.5) * CELL;
                        assert!(p.length() > radius * 0.93 || cells.contains_key(&IVec2::new(i, j)), "trou en {p} (flaque {id}, {radius} m)");
                    }
                }
                assert!(cells.keys().all(|c| c.as_vec2().length() * CELL < radius * 2.25 + 0.3));
                // difforme : des bras bien au-delà du milieu
                let splashes = cells.keys().filter(|c| c.as_vec2().length() * CELL > radius * 1.3).count();
                assert!(splashes as f32 > radius * 4.0, "{splashes} cases d'éclaboussures (flaque {id}, {radius} m)");
            }
        }
        assert_ne!(puddle(OilKind::Tar, 1, 1.8).len(), puddle(OilKind::Tar, 2, 1.8).len());
    }

    /// Le ruban aussi : dessiné partout où il fait glisser, et pas plus loin,
    /// dans le même sens que la zone calculée
    #[test]
    fn ribbons_match_the_slippery_part() {
        for id in 0..12 {
            let cells = puddle(OilKind::Rainbow, id, OIL_RADIUS.get());
            let o = OilSlick { id, pos: Vec2::new(5.0, -3.0), dir: Vec2::from_angle(id as f32), kind: OilKind::Rainbow, spawned: Instant::now(), life: Duration::ZERO, size: 1.0, owner: 0, wear: default() };
            let spots = o.spots((o.pos, o.dir));
            for (c, r) in &spots {
                for k in 0..12 {
                    let p = *c + Vec2::from_angle(k as f32) * r * 0.85 * (k % 3) as f32 / 2.0;
                    let local = facing(&o).inverse() * Vec3::new(p.x - o.pos.x, 0.0, p.y - o.pos.y);
                    assert!(cells.contains_key(&(local.xz() / CELL).floor().as_ivec2()), "trou en {local} (ruban {id})");
                }
            }
            for c in cells.keys() {
                let p = facing(&o) * ((c.as_vec2() + 0.5) * CELL).extend(0.0).xzy();
                let far = spots.iter().map(|(s, r)| s.distance(p.xz() + o.pos) - r).fold(f32::MAX, f32::min);
                assert!(far < 0.75, "éclaboussure à {far} m (ruban {id})");
            }
        }
    }

    /// Toutes les faces regardent vers le dehors
    #[test]
    fn blocks_face_outwards() {
        let mut s = Shape::default();
        s.block(Vec3::splat(-1.0), Vec3::ONE, [true; 6], Vec3::ONE, false, 0.0);
        for (p, n) in s.pos.iter().zip(&s.nrm) {
            assert!(Vec3::from(*p).dot(Vec3::from(*n)) > 0.9);
        }
        let cells = puddle(OilKind::Tar, 3, 1.8);
        let m = puddle_mesh(OilKind::Tar, 3, 1.8, &cells, &corners(&cells, |_| 0.0));
        let Some(VertexAttributeValues::Float32x3(n)) = m.attribute(Mesh::ATTRIBUTE_NORMAL) else { panic!() };
        assert!(n.iter().all(|n| n[1] > -0.01) && n.iter().filter(|n| n[1] > 0.9).count() == cells.len() * 4);
    }

    /// La croûte colle au bas de la caisse, sans en faire le tour jusqu'au toit
    #[test]
    fn crust_stays_low() {
        // (une caisse de 1,8 sur 1,8 sur 3,6 m, en voxels)
        let cells = (0..12 * 12 * 24).map(|n| (IVec3::new(n % 12 - 6, n / 12 % 12 - 6, n / 144 - 12), [1.0; 3])).collect();
        let mesh = crate::content::voxels::voxels_mesh(&cells, 0.15).translated_by(Vec3::splat(0.075));
        let at = Affine3A::from_translation(Vec3::Y * 1.2);
        let s = crust(OilKind::Tar, &mesh, None, at, 1, &|_| false);
        assert!(!s.idx.is_empty());
        assert!(s.pos.iter().all(|p| p[1] + 1.2 < 1.2 && p[0].abs() < 0.93));
    }
}
