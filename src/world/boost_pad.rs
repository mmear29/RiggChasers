//! Booster posable : une plaque de voxels lumineuse, dessinée comme un
//! rectangle dans l'éditeur (onglet « Déployables ») et collée au terrain comme un
//! autocollant (bosses, creux, tremplins). Rouler dessus donne le même boost
//! que l'objet, dans le sens des flèches.
//!
//! La plaque n'est pas un obstacle : aucune collision, aucune secousse. Le
//! modèle est fabriqué ici à la taille demandée (les voxels gardent leurs
//! 15 cm) d'après sources_blender/booster_voxels.blend ; les flèches et le
//! halo sont animés par assets/shaders/booster.wgsl.
//!
//! Repère : `u` dans le sens de la poussée (0 au milieu), `v` vers la droite.
//! Lacet 0 = on est poussé vers -Z, comme l'avant d'une voiture.

use crate::*;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, NotShadowCaster};
use bevy::render::render_resource::{AsBindGroup, ShaderRef, ShaderType};
use serde::{Deserialize, Serialize};

/// Tailles permises (m)
pub(crate) const BOOST_PAD_LENGTHS: (f32, f32) = (1.5, 100.0);
pub(crate) const BOOST_PAD_WIDTHS: (f32, f32) = (1.5, 60.0);
/// Une flèche tous les 8 voxels, épaisse de 3
const STEP: i32 = 8;
const THICK: i32 = 3;
/// La vague de lumière revient toutes les 4 flèches
const WAVE: f32 = 4.0;
/// Épaisseurs au-dessus du sol (m) : fond, cases, flèches, bord. Très fin :
/// c'est un autocollant, les roues ne doivent pas s'y enfoncer
const LAYERS: [f32; 4] = [0.012, 0.022, 0.032, 0.045];
/// Au-delà de cette différence de hauteur entre les coins d'une case (bord
/// d'un tremplin...), la plaque est coupée
const CLIFF: f32 = 0.4;
/// Une voiture prend le booster si son avant suit les flèches au moins à ce
/// point (cosinus de l'angle : 60°). En dessous, elle est de travers ou à l'envers
pub(crate) const BOOST_PAD_AIM: f32 = 0.5;
/// Le long du halo, nombre de points dont on retient l'éclat
const HEAT: usize = 32;

/// Un booster posé sur le circuit
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct BoostPadData {
    pub(crate) x: f32,
    pub(crate) z: f32,
    /// Sens de la poussée (degrés) : 0 = vers -Z
    #[serde(default)]
    pub(crate) yaw: f32,
    /// Longueur (dans le sens de la poussée) et largeur (m)
    #[serde(default = "default_length")]
    pub(crate) length: f32,
    #[serde(default = "default_width")]
    pub(crate) width: f32,
}

// (valeurs fixes, pas les réglages F1 : un fichier incomplet doit donner le
// même booster chez tout le monde)
fn default_length() -> f32 {
    6.0
}
fn default_width() -> f32 {
    3.0
}

impl BoostPadData {
    /// Le rectangle tracé de `a` à `b`, ses côtés dans le sens de la course.
    /// Trop petit (simple clic) : un booster à la taille des réglages.
    pub(crate) fn drawn(lay: &TrackLayout, a: Vec2, b: Vec2) -> Self {
        let mut p = BoostPadData { x: a.x, z: a.y, yaw: TremplinData::yaw_along(lay, a), length: 0.0, width: 0.0 };
        let (u, v) = p.local(b);
        if u.abs() < 0.75 && v.abs() < 0.75 {
            p.length = BOOST_PAD_LENGTH.get();
            p.width = BOOST_PAD_WIDTH.get();
        } else {
            let c = (a + b) * 0.5;
            (p.x, p.z) = (c.x, c.y);
            p.length = u.abs();
            p.width = v.abs();
        }
        let (l, w) = p.size();
        let r1 = |v: f32| (v * 10.0).round() / 10.0;
        (p.length, p.width, p.yaw) = (r1(l), r1(w), r1(p.yaw));
        p
    }
    pub(crate) fn center(&self) -> Vec2 {
        Vec2::new(self.x, self.z)
    }
    /// Longueur et largeur ramenées aux tailles permises (un fichier modifié à
    /// la main peut contenir n'importe quoi)
    pub(crate) fn size(&self) -> (f32, f32) {
        let fit = |v: f32, (lo, hi): (f32, f32)| if v.is_finite() { v.clamp(lo, hi) } else { lo };
        (fit(self.length, BOOST_PAD_LENGTHS), fit(self.width, BOOST_PAD_WIDTHS))
    }
    /// Directions monde (à plat) : la poussée, et sa droite
    pub(crate) fn axes(&self) -> (Vec2, Vec2) {
        let (s, c) = self.yaw.to_radians().sin_cos();
        (Vec2::new(-s, -c), Vec2::new(c, -s))
    }
    pub(crate) fn world(&self, u: f32, v: f32) -> Vec2 {
        let (f, r) = self.axes();
        self.center() + f * u + r * v
    }
    pub(crate) fn local(&self, p: Vec2) -> (f32, f32) {
        let (f, r) = self.axes();
        let d = p - self.center();
        (d.dot(f), d.dot(r))
    }
    /// Ce point est-il sur la plaque, à `margin` mètres près ?
    pub(crate) fn contains(&self, p: Vec2, margin: f32) -> bool {
        let (l, w) = self.size();
        let (u, v) = self.local(p);
        u.abs() <= l * 0.5 + margin && v.abs() <= w * 0.5 + margin
    }
    pub(crate) fn footprint(&self) -> [Vec2; 4] {
        let (l, w) = self.size();
        let (l, w) = (l * 0.5, w * 0.5);
        [self.world(-l, -w), self.world(-l, w), self.world(l, w), self.world(l, -w)]
    }
}

/// Ce point est-il sous un booster ? (ni herbe ni poteau n'y poussent, et le
/// sol ne s'y creuse pas : la plaque le protège)
pub(crate) fn on_boost_pad(lay: &TrackLayout, p: Vec2, margin: f32) -> bool {
    lay.data.boosters.iter().any(|b| b.contains(p, margin))
}

/// Épaisseur de la plaque en ce point (0 hors d'un booster)
pub(crate) fn boost_pad_lift(lay: &TrackLayout, p: Vec2) -> f32 {
    if on_boost_pad(lay, p, 0.0) { LAYERS[2] } else { 0.0 }
}

/// Le booster sur lequel roule une voiture posée en `pos` : sens de la
/// poussée. `touching` : ses roues touchent quelque chose. (Sur le plateau du
/// camion qui passe au-dessus, ça ne compte pas.)
pub(crate) fn boost_pad_under(ground: &Ground, pos: Vec3, touching: bool) -> Option<Vec2> {
    if touching { boost_pad_at(ground, pos).map(|b| b.axes().0) } else { None }
}

fn boost_pad_at(ground: &Ground, pos: Vec3) -> Option<&BoostPadData> {
    let p = pos.xz();
    let pad = ground.terrain.layout.data.boosters.iter().rev().find(|b| b.contains(p, 0.4))?;
    ((pos.y - ground.fixed_height(p.x, p.y)).abs() < 0.5).then_some(pad)
}

/// Ce que coûte à un PNJ la voie `lane` : un booster à contresens ou en
/// travers de la course le ferait partir dans le décor
pub(crate) fn boost_pad_lane_cost(pos: Vec2, lane: f32) -> f32 {
    let lay = layout();
    let mut cost = 0.0;
    for b in &lay.data.boosters {
        let (l, w) = b.size();
        let c = b.center();
        let reach = (l + w) * 0.5;
        let a = arc_signed(pos, c);
        if a < -reach || a > 40.0 + reach {
            continue;
        }
        let (u, r) = lay.uv(c);
        let (_, dir, out, _) = lay.frame(u);
        let (f, side) = b.axes();
        let half = (f.dot(out) * l).abs() * 0.5 + (side.dot(out) * w).abs() * 0.5;
        if f.dot(dir) < 0.6 && (r - lane).abs() < half + 1.2 {
            cost += 60.0;
        }
    }
    cost
}

// ───────────────────────────── Matière ─────────────────────────────

#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct BoostPadParams {
    /// Couleur des flèches, et vagues par seconde
    arrow: Vec4,
    /// Couleur des cases jaunes du bord, et force de la lumière
    edge: Vec4,
    /// Couleur du halo, et sa force
    halo: Vec4,
    /// Au passage d'une voiture : taille et force du halo (multiplicateurs) ;
    /// puis sa hauteur au repos et la demi-longueur de la plaque (m)
    flare: Vec4,
    /// Éclat du halo (0 à 1) en `HEAT` points, du début à la fin de la plaque
    heat: [Vec4; HEAT / 4],
}

/// Sommets : couleur = teinte peinte ; UV_0 = (phase dans la vague, sorte :
/// 0 plaque, 1 flèche, 2 case jaune, 3 halo) ; UV_1 = (hauteur dans le halo,
/// place le long de la plaque), en mètres
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct BoostPadExt {
    #[uniform(100)]
    params: BoostPadParams,
}

impl MaterialExtension for BoostPadExt {
    fn fragment_shader() -> ShaderRef {
        "shaders/booster.wgsl".into()
    }
}

pub(crate) type BoostPadMaterial = ExtendedMaterial<StandardMaterial, BoostPadExt>;

fn pad_params() -> BoostPadParams {
    let c = |c: Color, w: f32| {
        let l = c.to_linear();
        Vec4::new(l.red, l.green, l.blue, w)
    };
    BoostPadParams {
        arrow: c(BOOST_PAD_ARROW_COLOR.col(), BOOST_PAD_WAVES.get()),
        edge: c(BOOST_PAD_EDGE_COLOR.col(), BOOST_PAD_LIGHT.get()),
        halo: c(BOOST_PAD_HALO_COLOR.col(), BOOST_PAD_HALO.get()),
        flare: Vec4::new(1.0, BOOST_PAD_FLARE_LIGHT.get(), 1.0, 1.0),
        heat: default(),
    }
}

/// Un réglage a changé : les boosters du circuit suivent
pub(crate) fn update_boost_pads(mut materials: ResMut<Assets<BoostPadMaterial>>, mut last: Local<Option<BoostPadParams>>) {
    let params = pad_params();
    if last.replace(params) == Some(params) {
        return;
    }
    for (_, m) in materials.iter_mut() {
        // (taille, longueur et éclat sont propres à chaque halo)
        let p = &mut m.extension.params;
        (p.arrow, p.edge, p.halo, p.flare.y) = (params.arrow, params.edge, params.halo, params.flare.y);
    }
}

/// Le halo d'un booster : son éclat le long de la plaque, et où étaient les
/// voitures dessus à l'image d'avant
#[derive(Component)]
pub(crate) struct BoostPadHalo {
    pad: BoostPadData,
    pub(crate) heat: [f32; HEAT],
    pub(crate) last: Vec<(Entity, f32)>,
    /// Le voile au repos, et celui qui a la place de grandir : presque
    /// toujours vide, il ne sert qu'au passage d'une voiture
    rest: Handle<Mesh>,
    grown: Handle<Mesh>,
}

/// Le halo grandit à hauteur des voitures qui prennent le booster dans le bon
/// sens, les suit, puis retombe derrière elles. Pareil pour tout le monde :
/// joueur, PNJ, joueurs distants (rien à envoyer, chacun le voit chez soi).
pub(crate) fn flare_boost_pads(
    time: Res<Time>,
    ground: Res<Ground>,
    cars: Query<(Entity, &Transform, Option<&ActiveEffects>, Option<&CarStatus>), Or<(With<DrivenCar>, With<RemoteCar>)>>,
    mut halos: Query<(&mut BoostPadHalo, &MeshMaterial3d<BoostPadMaterial>, &mut Mesh3d)>,
    mut materials: ResMut<Assets<BoostPadMaterial>>,
) {
    if halos.is_empty() {
        return;
    }
    let dt = time.delta_secs();
    let on: Vec<_> = cars
        .iter()
        // (en l'air, détruite, assommée : la plaque ne lui fait rien)
        .filter(|(_, _, fx, hp)| fx.map_or(true, |f| f.on_pad) && hp.map_or(true, |s| s.0 != STATUS_DEAD && s.0 != STATUS_OUT))
        .filter_map(|(e, tf, ..)| Some((e, tf, boost_pad_at(&ground, tf.translation)?)))
        .collect();
    let (reach, decay) = (BOOST_PAD_FLARE_WIDTH.get(), (-dt / BOOST_PAD_FLARE_FADE.get()).exp());
    for (mut halo, material, mut mesh) in &mut halos {
        let mut heat = halo.heat.map(|h| if h * decay > 0.004 { h * decay } else { 0.0 });
        let half = halo.pad.size().0 * 0.5;
        let mut now = Vec::new();
        for (e, tf, _) in on.iter().filter(|c| *c.2 == halo.pad) {
            let u = halo.pad.local(tf.translation.xz()).0;
            now.push((*e, u));
            // il faut l'avoir vue avancer : ni posée là, ni en train d'y
            // reculer à contresens
            let Some(from) = halo.last.iter().find(|l| l.0 == *e).map(|l| l.1) else { continue };
            let moved = u - from;
            let aim = tf.forward().xz().normalize_or_zero().dot(halo.pad.axes().0);
            if aim <= BOOST_PAD_AIM || moved < -0.3 * dt || moved > 6.0 {
                continue;
            }
            // tout le trajet depuis l'image d'avant : pas de trou à grande vitesse
            for (k, h) in heat.iter_mut().enumerate() {
                let x = (k as f32 / (HEAT - 1) as f32 * 2.0 - 1.0) * half;
                let d = (x - x.clamp(from.min(u), u)) / reach;
                *h = h.max((-d * d).exp());
            }
        }
        halo.last = now;
        if heat != halo.heat {
            halo.heat = heat;
            let wanted = if heat.iter().any(|h| *h > 0.0) { &halo.grown } else { &halo.rest };
            if mesh.0 != *wanted {
                mesh.0 = wanted.clone();
            }
            if let Some(m) = materials.get_mut(&material.0) {
                m.extension.params.heat = std::array::from_fn(|i| Vec4::from_slice(&heat[i * 4..]));
            }
        }
    }
}

// ───────────────────────────── Modèle ─────────────────────────────

/// Tirage 0..1 toujours identique pour les mêmes nombres
fn dice(i: i32, j: i32, k: i32) -> f32 {
    let mut h = (i as u32).wrapping_mul(0x9E37_79B1) ^ (j as u32).wrapping_mul(0x85EB_CA77) ^ (k as u32).wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}

/// Une case de la plaque
#[derive(Clone, Copy, PartialEq, Debug)]
enum Cell {
    Plate,
    /// Peinture noire ou jaune, sans lumière
    Black,
    Yellow,
    /// Flèche et case de bord lumineuses, avec leur rang (elles s'allument
    /// ensemble)
    Arrow(i32),
    Edge(i32),
}

impl Cell {
    fn layer(self) -> usize {
        match self {
            Cell::Plate => 1,
            Cell::Arrow(_) => 2,
            _ => 3,
        }
    }
}

/// Le dessin de la plaque, en voxels : `ni` de large, `nj` de long
struct Pattern {
    ni: i32,
    nj: i32,
    /// Colonnes de flèches côte à côte (plaque très large)
    cols: i32,
    /// Écart entre la pointe d'une flèche et le bout de ses branches
    arm: i32,
    /// Rang (case) de la pointe de la première flèche, et nombre de flèches
    first: i32,
    count: i32,
}

impl Pattern {
    fn new(l: f32, w: f32) -> Self {
        let ni = ((w / VOXEL_SIZE).round() as i32).max(8);
        let nj = ((l / VOXEL_SIZE).round() as i32).max(8);
        // une flèche entière doit tenir en longueur, et rester de taille
        // raisonnable : sinon plusieurs colonnes
        let widest = (2 * (nj - 5) + 5).min(28).max(8);
        let cols = (ni + widest - 1) / widest;
        let mut p = Pattern { ni, nj, cols, arm: 0, first: 0, count: 0 };
        p.arm = (0..ni).filter_map(|i| p.across(i)).max().unwrap_or(0);
        let room = (nj - 2 - (p.arm + THICK)).max(0);
        p.count = room / STEP + 1;
        p.first = 1 + p.arm + (room - (p.count - 1) * STEP) / 2;
        p
    }
    /// Distance (cases) à la pointe de la flèche de cette colonne, si une
    /// flèche passe là
    fn across(&self, i: i32) -> Option<i32> {
        let wide = self.ni as f32 / self.cols as f32;
        let x = i as f32 + 0.5;
        let d = (x - ((x / wide).floor() + 0.5) * wide).abs();
        (d < wide * 0.5 - 2.0).then_some(d as i32)
    }
    fn cell(&self, i: i32, j: i32) -> Cell {
        let edge = i == 0 || i == self.ni - 1;
        if j == 0 || j == self.nj - 1 {
            return if (i / 3) % 2 == 0 { Cell::Black } else { Cell::Yellow };
        }
        if edge {
            // un bloc jaune au bout des branches de chaque flèche
            let k = j - self.first + self.arm;
            return if k.rem_euclid(STEP) < 4 { Cell::Edge(k.div_euclid(STEP)) } else { Cell::Black };
        }
        if let Some(d) = self.across(i) {
            let k = j + d - self.first;
            if k >= 0 && k % STEP < THICK && k / STEP < self.count {
                return Cell::Arrow(k / STEP);
            }
        }
        Cell::Plate
    }
}

#[derive(Default)]
struct PadMesh {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    uv1: Vec<[f32; 2]>,
    idx: Vec<u32>,
}

impl PadMesh {
    fn quad(&mut self, p: [Vec3; 4], n: Vec3, c: Vec3, uv: [f32; 2], glow: [f32; 4]) {
        let first = self.pos.len() as u32;
        for (q, g) in p.into_iter().zip(glow) {
            self.pos.push(q.to_array());
            self.nor.push(n.to_array());
            self.col.push([c.x, c.y, c.z, 1.0]);
            self.uv.push(uv);
            self.uv1.push([g, 0.0]);
        }
        self.idx.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }
    fn build(self) -> Mesh {
        use bevy::render::{mesh::Indices, render_asset::RenderAssetUsages, render_resource::PrimitiveTopology};
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.uv1)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// La plaque et son halo, collés au sol `height` (positions relatives au
/// centre de la plaque, hauteurs absolues) ; halo au repos, puis agrandi
fn pad_meshes(b: &BoostPadData, height: &dyn Fn(Vec2) -> f32) -> (Mesh, [Mesh; 2]) {
    let (l, w) = b.size();
    let pat = Pattern::new(l, w);
    let (ni, nj) = (pat.ni, pat.nj);
    let (cw, cl) = (w / ni as f32, l / nj as f32);
    // hauteur du sol à chaque coin de case
    let corners: Vec<f32> = (0..=nj).flat_map(|j| (0..=ni).map(move |i| (i, j))).map(|(i, j)| height(b.world(j as f32 * cl - l * 0.5, i as f32 * cw - w * 0.5))).collect();
    let h = |i: i32, j: i32| corners[(j * (ni + 1) + i) as usize];
    // point (en cases, i et j à virgule) à `up` m au-dessus du sol
    let at = |i: f32, j: f32, up: f32| {
        let (i0, j0) = ((i as i32).clamp(0, ni - 1), (j as i32).clamp(0, nj - 1));
        let (s, t) = (i - i0 as f32, j - j0 as f32);
        let y = (h(i0, j0) * (1.0 - s) + h(i0 + 1, j0) * s) * (1.0 - t) + (h(i0, j0 + 1) * (1.0 - s) + h(i0 + 1, j0 + 1) * s) * t;
        let p = b.world(j * cl - l * 0.5, i * cw - w * 0.5) - b.center();
        Vec3::new(p.x, y + up, p.y)
    };
    let cut = |i: i32, j: i32| {
        let c = [h(i, j), h(i + 1, j), h(i, j + 1), h(i + 1, j + 1)];
        c.iter().copied().fold(f32::MIN, f32::max) - c.iter().copied().fold(f32::MAX, f32::min) > CLIFF
    };
    let (f, r) = b.axes();
    let (fwd, right) = (Vec3::new(f.x, 0.0, f.y), Vec3::new(r.x, 0.0, r.y));
    const GAP: f32 = 0.05; // joint entre deux cases (en cases)
    let mut plate = PadMesh::default();
    // le fond, qu'on ne voit que dans les joints : un seul carreau pour
    // `BLOCK` x `BLOCK` cases là où le sol est plat
    const BLOCK: i32 = 5;
    for bj in (0..nj).step_by(BLOCK as usize) {
        for bi in (0..ni).step_by(BLOCK as usize) {
            let (ei, ej) = ((bi + BLOCK).min(ni), (bj + BLOCK).min(nj));
            let (a, b, c, d) = (h(bi, bj), h(ei, bj), h(bi, ej), h(ei, ej));
            let flat = (bj..=ej).all(|j| {
                (bi..=ei).all(|i| {
                    let (s, t) = ((i - bi) as f32 / (ei - bi) as f32, (j - bj) as f32 / (ej - bj) as f32);
                    (h(i, j) - ((a * (1.0 - s) + b * s) * (1.0 - t) + (c * (1.0 - s) + d * s) * t)).abs() < 0.004
                })
            }) && (bj..ej).all(|j| (bi..ei).all(|i| !cut(i, j)));
            let step = if flat { BLOCK } else { 1 };
            for j in (bj..ej).step_by(step as usize) {
                for i in (bi..ei).step_by(step as usize) {
                    if !flat && cut(i, j) {
                        continue;
                    }
                    let (x0, y0, x1, y1) = (i as f32, j as f32, (i + step).min(ei) as f32, (j + step).min(ej) as f32);
                    plate.quad([at(x0, y0, LAYERS[0]), at(x1, y0, LAYERS[0]), at(x1, y1, LAYERS[0]), at(x0, y1, LAYERS[0])], Vec3::Y, Vec3::splat(0.003), [0.0, 0.0], [0.0; 4]);
                }
            }
        }
    }
    for j in 0..nj {
        for i in 0..ni {
            if cut(i, j) {
                continue;
            }
            let (x, y) = (i as f32, j as f32);
            let ring = |g: f32, up: f32| [at(x + g, y + g, up), at(x + 1.0 - g, y + g, up), at(x + 1.0 - g, y + 1.0 - g, up), at(x + g, y + 1.0 - g, up)];
            let floor = ring(0.0, LAYERS[0]);
            let n = (floor[1] - floor[3]).cross(floor[2] - floor[0]).normalize_or(Vec3::Y);
            let n = if n.y < 0.0 { -n } else { n };
            let cell = pat.cell(i, j);
            let shade = 0.78 + 0.42 * dice(i, j, 1);
            let (c, uv) = match cell {
                // quelques cases rouillées
                Cell::Plate if dice(i, j, 2) < 0.13 => (Vec3::new(0.085, 0.030, 0.012) * shade, [0.0, 0.0]),
                Cell::Plate => (Vec3::new(0.024, 0.026, 0.032) * shade, [0.0, 0.0]),
                Cell::Black => (Vec3::splat(0.010) * shade, [0.0, 0.0]),
                Cell::Yellow => (Vec3::new(0.36, 0.155, 0.006) * shade, [0.0, 0.0]),
                Cell::Arrow(k) => (Vec3::new(0.10, 0.024, 0.002), [k as f32 / WAVE, 1.0]),
                Cell::Edge(k) => (Vec3::new(0.36, 0.155, 0.006), [k as f32 / WAVE, 2.0]),
            };
            let up = LAYERS[cell.layer()];
            let top = ring(GAP, up);
            plate.quad(top, n, c, uv, [0.0; 4]);
            // côtés : seulement vers une case plus basse (ou le bord)
            for (di, dj, a, e, side) in [(0, -1, 0, 1, -fwd), (1, 0, 1, 2, right), (0, 1, 2, 3, fwd), (-1, 0, 3, 0, -right)] {
                let (oi, oj) = (i + di, j + dj);
                let inside = (0..ni).contains(&oi) && (0..nj).contains(&oj) && !cut(oi, oj);
                if inside && pat.cell(oi, oj).layer() >= cell.layer() {
                    continue;
                }
                // (au bord de la plaque, jusque sous le sol)
                let foot = ring(GAP, if inside { LAYERS[0] } else { -0.03 });
                plate.quad([foot[a], foot[e], top[e], top[a]], side, c, uv, [0.0; 4]);
            }
        }
    }
    // halo : un voile de lumière de chaque côté, qui suit la vague et
    // s'estompe vers le haut et aux deux bouts (dans booster.wgsl). Il a la
    // place de grandir au passage d'une voiture
    let halo = |tall: f32| {
        let mut halo = PadMesh::default();
        for (x, out, i) in [(0.15, -right, 0), (ni as f32 - 0.15, right, ni - 1)] {
            for j in 0..nj {
                if cut(i, j) {
                    continue;
                }
                let (a, e) = (at(x, j as f32, LAYERS[3]), at(x, j as f32 + 1.0, LAYERS[3]));
                let lean = Vec3::Y * tall + out * tall * 0.15;
                // (la phase varie sans à-coup : les 4 coins ont la leur)
                let phase = |j: i32| ((j - pat.first + pat.arm) as f32 - 2.0) / STEP as f32 / WAVE;
                let first = halo.uv.len();
                halo.quad([a, e, e + lean, a + lean], out, Vec3::ONE, [0.0, 3.0], [0.0, 0.0, tall, tall]);
                for (k, jj) in [j, j + 1, j + 1, j].into_iter().enumerate() {
                    halo.uv[first + k][0] = phase(jj);
                    halo.uv1[first + k][1] = jj as f32 * cl - l * 0.5;
                }
            }
        }
        halo.build()
    };
    let tall = BOOST_PAD_HALO_HEIGHT.get();
    (plate.build(), [halo(tall), halo(tall * BOOST_PAD_FLARE_SIZE.get().max(1.0))])
}

/// Un booster dans la scène
#[derive(Component)]
pub(crate) struct BoostPadEntity;

/// Pose les boosters du circuit (une fois les stations et les tremplins en
/// place : ils s'y collent aussi)
pub(crate) fn spawn_boost_pads(commands: &mut Commands, ground: &Ground, meshes: &mut Assets<Mesh>, materials: &mut Assets<BoostPadMaterial>, g: &Graphics) {
    let lay = ground.terrain.layout.clone();
    if lay.data.boosters.is_empty() {
        return;
    }
    let extension = BoostPadExt { params: pad_params() };
    let plate = materials.add(ExtendedMaterial { base: StandardMaterial { perceptual_roughness: 0.85, reflectance: 0.2, ..default() }, extension: extension.clone() });
    // le sol sous la plaque : la piste ou ce qui est posé dessus, sinon
    // l'herbe autour du circuit
    let height = |p: Vec2| {
        let bare = ground.bare_height(p.x, p.y);
        if lay.drivable(p) {
            return bare;
        }
        let around = outside_height(&lay, p).max(prop_floor(&lay, p));
        ground.obstacles.iter().filter(|o| !o.carrier).filter_map(|o| o.top_at(p.x, p.y)).fold(around, f32::max)
    };
    for b in &lay.data.boosters {
        let (m, h) = pad_meshes(b, &height);
        let [rest, grown] = h.map(|h| meshes.add(g.static_mesh(h)));
        // (chaque halo a sa matière : il s'éclaire à sa façon)
        let mut extension = extension.clone();
        let f = &mut extension.params.flare;
        (f.x, f.z, f.w) = (BOOST_PAD_FLARE_SIZE.get(), BOOST_PAD_HALO_HEIGHT.get(), b.size().0 * 0.5);
        let halo = materials.add(ExtendedMaterial {
            base: StandardMaterial { alpha_mode: AlphaMode::Add, unlit: true, cull_mode: None, double_sided: true, ..default() },
            extension,
        });
        for (mesh, mat, is_halo) in [(meshes.add(g.static_mesh(m)), &plate, false), (rest.clone(), &halo, true)] {
            let mut part = commands.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(mat.clone()),
                Transform::from_xyz(b.x, 0.0, b.z),
                NotShadowCaster,
                BoostPadEntity,
                CircuitEntity,
            ));
            if is_halo {
                part.insert(BoostPadHalo { pad: b.clone(), heat: [0.0; HEAT], last: Vec::new(), rest: rest.clone(), grown: grown.clone() });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// À toutes les tailles : au moins une flèche, toujours entière, et une
    /// case de bord lumineuse par flèche
    #[test]
    fn arrows_are_whole_at_every_size() {
        for l in (15..=400).step_by(7) {
            for w in (15..=200).step_by(7) {
                let p = Pattern::new(l as f32 / 10.0, w as f32 / 10.0);
                let mut per_arrow = vec![0; p.count as usize];
                for j in 0..p.nj {
                    for i in 0..p.ni {
                        if let Cell::Arrow(k) = p.cell(i, j) {
                            per_arrow[k as usize] += 1;
                        }
                    }
                }
                let wide = (0..p.ni).filter(|i| p.across(*i).is_some()).count() as i32;
                assert!(per_arrow.iter().all(|n| *n == wide * THICK && *n > 0), "{l}x{w} : {per_arrow:?} largeur {wide}");
                for k in 0..p.count {
                    assert!((1..p.nj - 1).any(|j| p.cell(0, j) == Cell::Edge(k)), "{l}x{w} : pas de bord pour la flèche {k}");
                }
            }
        }
    }
}
