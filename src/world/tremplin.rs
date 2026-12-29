//! Tremplin métallique rouillé en voxels, posé n'importe où depuis l'éditeur
//! (onglet « Déployables »), avec sa longueur, sa largeur, sa hauteur et son
//! orientation.
//!
//! Le modèle est fabriqué ici à la taille demandée (jamais étiré : les voxels
//! gardent leurs 15 cm) d'après sources_blender/tremplins.blend. Le plateau
//! est une planche de voxels INCLINÉE dans le sens de la pente : sa surface
//! est parfaitement plane, aussi bien à l'œil que sous les roues.
//!
//! Repère : `u` dans le sens de la montée (0 au milieu), `v` vers la droite.
//! Lacet 0 = on monte vers -Z, comme l'avant d'une voiture.

use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Tailles permises (m) : longueur au sol, largeur, hauteur
pub(crate) const TREMPLIN_LENGTHS: (f32, f32) = (2.0, 20.0);
pub(crate) const TREMPLIN_WIDTHS: (f32, f32) = (1.5, 20.0);
pub(crate) const TREMPLIN_HEIGHTS: (f32, f32) = (0.3, 8.0);
/// Au-delà de cette pente (degrés), l'éditeur prévient
pub(crate) const TREMPLIN_STEEP: f32 = 30.0;
/// La planche continue un peu sous le sol, à l'entrée : aucun rebord, même
/// si la piste est creusée d'ornières à cet endroit
const BURIED: f32 = 0.45;

/// Un tremplin posé sur le circuit
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct TremplinData {
    pub(crate) x: f32,
    pub(crate) z: f32,
    /// Orientation (degrés) : 0 = on monte vers -Z
    #[serde(default)]
    pub(crate) yaw: f32,
    /// Longueur au sol, largeur et hauteur (m)
    #[serde(default = "default_length")]
    pub(crate) length: f32,
    #[serde(default = "default_width")]
    pub(crate) width: f32,
    #[serde(default = "default_height")]
    pub(crate) height: f32,
}

// (valeurs fixes, pas les réglages F1 : un fichier incomplet doit donner le
// même tremplin chez tout le monde)
fn default_length() -> f32 {
    5.4
}
fn default_width() -> f32 {
    4.5
}
fn default_height() -> f32 {
    1.8
}

impl TremplinData {
    /// Un tremplin neuf, à la taille des réglages, dans le sens de la course
    pub(crate) fn new_at(lay: &TrackLayout, p: Vec2) -> Self {
        TremplinData {
            x: p.x,
            z: p.y,
            yaw: Self::yaw_along(lay, p),
            length: TREMPLIN_LENGTH.get(),
            width: TREMPLIN_WIDTH.get(),
            height: TREMPLIN_HEIGHT.get(),
        }
    }
    /// Orientation qui suit la course en ce point (degrés)
    pub(crate) fn yaw_along(lay: &TrackLayout, p: Vec2) -> f32 {
        let d = lay.frame(lay.uv(p).0).1;
        (-d.x).atan2(-d.y).to_degrees()
    }
    pub(crate) fn center(&self) -> Vec2 {
        Vec2::new(self.x, self.z)
    }
    /// Longueur, largeur, hauteur ramenées aux tailles permises (un fichier
    /// modifié à la main peut contenir n'importe quoi)
    pub(crate) fn size(&self) -> (f32, f32, f32) {
        let fit = |v: f32, (lo, hi): (f32, f32)| if v.is_finite() { v.clamp(lo, hi) } else { lo };
        (fit(self.length, TREMPLIN_LENGTHS), fit(self.width, TREMPLIN_WIDTHS), fit(self.height, TREMPLIN_HEIGHTS))
    }
    /// Pente (degrés)
    pub(crate) fn angle(&self) -> f32 {
        let (l, _, h) = self.size();
        h.atan2(l).to_degrees()
    }
    /// Directions monde (à plat) : la montée, et sa droite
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
    /// Ce point est-il sur l'emprise, à `margin` mètres près ?
    pub(crate) fn contains(&self, p: Vec2, margin: f32) -> bool {
        let (l, w, _) = self.size();
        let (u, v) = self.local(p);
        u.abs() <= l * 0.5 + margin && v.abs() <= w * 0.5 + margin
    }
    /// Les 4 coins de l'emprise : entrée gauche, entrée droite, sommet droit,
    /// sommet gauche
    pub(crate) fn footprint(&self) -> [Vec2; 4] {
        let (l, w, _) = self.size();
        let (l, w) = (l * 0.5, w * 0.5);
        [self.world(-l, -w), self.world(-l, w), self.world(l, w), self.world(l, -w)]
    }
}

/// Hauteur du sol au pied de la montée
fn tremplin_base(lay: &TrackLayout, t: &TremplinData) -> f32 {
    let p = t.world(-t.size().0 * 0.5, 0.0);
    if lay.drivable(p) {
        let (u, r) = lay.uv(p);
        lay.base_height(u, r)
    } else {
        outside_height(lay, p).max(prop_floor(lay, p))
    }
}

/// Ce point est-il sous un tremplin ? (l'herbe n'y pousse pas)
pub(crate) fn on_tremplin(lay: &TrackLayout, p: Vec2) -> bool {
    lay.data.tremplins.iter().any(|t| t.contains(p, 0.3))
}

/// Le tremplin déborde-t-il sur le chemin du camion ?
pub(crate) fn tremplin_on_truck_path(lay: &TrackLayout, t: &TremplinData) -> bool {
    let (l, w, _) = t.size();
    (0..=10).flat_map(|i| (0..=10).map(move |j| (i, j))).any(|(i, j)| {
        let p = t.world(l * (i as f32 / 10.0 - 0.5), w * (j as f32 / 10.0 - 0.5));
        lay.truck_off(p) < TRUCK_HALF_WIDTH + 0.8
    })
}

/// Le camion peut-il prendre ce tremplin ? Il suit toujours son trajet :
/// il faut une montée dans son sens, pas trop raide, et assez de largeur pour
/// ses roues d'un bout à l'autre
pub(crate) fn truck_takes(lay: &TrackLayout, t: &TremplinData) -> bool {
    let (l, w, _) = t.size();
    let along = lay.truck_frame(lay.truck_uv(t.center()).0).1;
    t.angle() <= TREMPLIN_STEEP
        && t.axes().0.dot(along) > 0.94
        && [-0.5, 0.0, 0.5].iter().all(|k| lay.truck_off(t.world(l * k, 0.0)) + TRUCK_HALF_WIDTH <= w * 0.5 + 0.2)
}

/// Les tremplins que le camion peut prendre près de `p`, avec la hauteur de
/// leur pied
pub(crate) fn truck_decks(lay: &TrackLayout, p: Vec2) -> Vec<(TremplinData, f32)> {
    let near = |t: &&TremplinData| t.center().distance(p) < 25.0 + t.size().0;
    lay.data.tremplins.iter().filter(near).filter(|t| truck_takes(lay, t)).map(|t| (t.clone(), tremplin_base(lay, t))).collect()
}

/// Hauteur du dessus de ces tremplins en `p` (None : aucun à cet endroit)
pub(crate) fn deck_height(decks: &[(TremplinData, f32)], p: Vec2) -> Option<f32> {
    decks
        .iter()
        .filter_map(|(t, base)| {
            let (l, w, h) = t.size();
            let (u, v) = t.local(p);
            (u >= -l * 0.5 - BURIED && u <= l * 0.5 && v.abs() <= w * 0.5 + 0.3).then(|| base + (u / l + 0.5) * h)
        })
        .reduce(f32::max)
}

/// Ce que coûte à un PNJ la voie `lane` à cause des tremplins devant lui :
/// rien s'il peut monter dessus bien droit, cher s'il allait en accrocher le
/// bord, le côté ou l'arrière
pub(crate) fn tremplin_lane_cost(pos: Vec2, lane: f32) -> f32 {
    let lay = layout();
    let mut cost = 0.0;
    for t in &lay.data.tremplins {
        let (l, w, _) = t.size();
        let c = t.center();
        let reach = (l + w) * 0.5;
        let a = arc_signed(pos, c);
        if a < -reach || a > 40.0 + reach {
            continue;
        }
        let (u, r) = lay.uv(c);
        let (_, dir, out, _) = lay.frame(u);
        let (f, side) = t.axes();
        // demi-largeur du tremplin vue en travers de la piste
        let half = (f.dot(out) * l).abs() * 0.5 + (side.dot(out) * w).abs() * 0.5;
        let off = (r - lane).abs();
        let straight = f.dot(dir) > 0.95 && t.angle() < TREMPLIN_STEEP;
        if off < half + 1.6 && !(straight && off < half - 1.2) {
            cost += 60.0;
        }
    }
    cost
}

// ───────────────────────────── Collisions ─────────────────────────────

/// Le tremplin vu par la physique. La surface où l'on roule est UNE seule
/// planche inclinée, du sol jusqu'au sommet : aucune marche. Dessous, des
/// blocs pleins, tous cachés sous la planche, ferment les côtés et l'arrière
/// (on ne passe ni à travers ni dessous).
pub(crate) fn tremplin_obstacle(lay: &TrackLayout, t: &TremplinData) -> Obstacle {
    let (l, w, h) = t.size();
    let slope = h / l;
    let thick = TREMPLIN_THICK.get();
    let seg = |u0: f32, u1: f32, h0: f32, h1: f32, thickness: f32| ObstacleSegment {
        u_start: u0,
        u_end: u1,
        v_min: -w * 0.5,
        v_max: w * 0.5,
        h_start: h0,
        h_end: h1,
        thickness,
        solid: true,
        inside: false,
    };
    let mut segments = vec![seg(-l * 0.5 - BURIED, l * 0.5, -BURIED * slope, h, thick)];
    // chaque bloc va jusqu'à l'arrière ; son arête avant reste sous la planche
    let n = ((h / 0.35).ceil() as usize).clamp(1, 14);
    for k in 1..=n {
        let s = k as f32 / (n + 1) as f32;
        let top = h * s - thick * 0.8;
        if top > 0.05 {
            segments.push(ObstacleSegment { inside: true, ..seg(l * (s - 0.5), l * 0.5, top, top, top + 1.0) });
        }
    }
    Obstacle {
        anchor: t.center(),
        yaw: t.yaw.to_radians(),
        half_width: w * 0.5,
        angular_velocity: 0.0,
        lin_vel: Vec2::ZERO,
        pivot: t.center(),
        base_y: tremplin_base(lay, t),
        slope: 0.0,
        base_vy: 0.0,
        slope_rate: 0.0,
        segments,
        carrier: false,
        passing: false,
    }
}

/// Les obstacles de tous les tremplins du circuit
pub(crate) fn all_tremplin_obstacles(lay: &TrackLayout) -> Vec<Obstacle> {
    lay.data.tremplins.iter().map(|t| tremplin_obstacle(lay, t)).collect()
}

// ───────────────────────────── Modèle ─────────────────────────────

type Rgb = Vec3;
type Cells = HashMap<(i32, i32, i32), Rgb>;

fn rgb(c: Color) -> Rgb {
    let l = c.to_linear();
    Vec3::new(l.red, l.green, l.blue)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Tirage 0..1 toujours identique pour les mêmes nombres
fn dice(i: i32, j: i32, k: i32) -> f32 {
    let mut h = (i as u32).wrapping_mul(0x9E37_79B1) ^ (j as u32).wrapping_mul(0x85EB_CA77) ^ (k as u32).wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}

/// Bruit doux 0..1 (trois couches), pour les plaques de rouille
fn patches(p: Vec3, freq: f32, salt: i32) -> f32 {
    let (mut sum, mut amp, mut total) = (0.0, 1.0, 0.0);
    let mut q = p * freq;
    for layer in 0..3 {
        let c = q.floor();
        let f = q - c;
        let f = f * f * (Vec3::splat(3.0) - 2.0 * f);
        let (i, j, k) = (c.x as i32, c.y as i32, c.z as i32);
        let at = |a: i32, b: i32, e: i32| dice(i + a, j + b, (k + e) ^ ((salt + layer) << 12));
        let row = |b: i32, e: i32| at(0, b, e) + (at(1, b, e) - at(0, b, e)) * f.x;
        let sheet = |e: i32| row(0, e) + (row(1, e) - row(0, e)) * f.y;
        sum += amp * (sheet(0) + (sheet(1) - sheet(0)) * f.z);
        total += amp;
        amp *= 0.5;
        q *= 2.1;
    }
    ((sum / total - 0.5) * 1.6 + 0.5).clamp(0.0, 1.0)
}

/// Les teintes du tremplin (réglables en F1)
struct Paint {
    steel: Rgb,
    rust: Rgb,
    stripe: Rgb,
}

impl Paint {
    /// Acier rongé par la rouille : plaques brunes à bords orangés, plus sale
    /// près du sol. `wear` : 0 = presque neuf, 1 = tout rouillé
    fn metal(&self, p: Vec3, cell: (i32, i32, i32), base: f32, wear: f32) -> Rgb {
        let (n, m) = (patches(p, 0.9, 1), patches(p, 3.4, 2));
        let t = smooth(0.62 - wear * 0.5, 0.80 - wear * 0.5, n * 0.7 + m * 0.3);
        let brown = self.rust * Vec3::new(0.49, 0.56, 0.63);
        let orange = self.rust * Vec3::new(1.9, 1.95, 1.2);
        let dark = self.rust * Vec3::new(0.17, 0.29, 0.52);
        let r = brown.lerp(self.rust, smooth(0.35, 0.6, m)).lerp(orange, 0.75 * smooth(0.55, 0.75, patches(p, 2.1, 3)));
        let mut c = (self.steel * base).lerp(r, t).lerp(dark, 0.45 * (1.0 - smooth(0.0, 0.35, p.y)));
        // quelques éclats
        let chip = dice(cell.0, cell.1, cell.2);
        if chip < 0.05 {
            c = c.lerp(orange, 0.6);
        } else if chip > 0.95 {
            c = c.lerp(dark, 0.5);
        }
        c * (0.90 + 0.20 * dice(cell.2, cell.0, cell.1))
    }
}

/// Maillage d'un tas de voxels (seulement les faces visibles). `o` : coin de
/// la case (0, 0, 0) ; `x`, `y`, `z` : les trois côtés d'une case
#[derive(Default)]
struct VoxelMesh {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl VoxelMesh {
    fn add(&mut self, cells: &Cells, o: Vec3, x: Vec3, y: Vec3, z: Vec3) {
        // le dessous, dans l'ombre : un seul carreau, de la couleur moyenne, pour
        // `BLOCK` x `BLOCK` cases
        const BLOCK: i32 = 4;
        let block = |i: i32, j: i32, k: i32| (i.div_euclid(BLOCK) * BLOCK, j, k.div_euclid(BLOCK) * BLOCK);
        let mut below: HashMap<(i32, i32, i32), (i32, Rgb)> = HashMap::new();
        if y.y > 0.0 {
            for (&(i, j, k), c) in cells.iter().filter(|(c, _)| !cells.contains_key(&(c.0, c.1 - 1, c.2))) {
                let b = below.entry(block(i, j, k)).or_insert((0, Vec3::ZERO));
                *b = (b.0 + 1, b.1 + *c);
            }
            below.retain(|_, b| b.0 == BLOCK * BLOCK);
        }
        // (ordre fixe : le même modèle à chaque construction)
        let mut keys: Vec<_> = cells.keys().copied().collect();
        keys.sort_unstable();
        let axes = [x, y, z];
        for (i, j, k) in keys {
            let c = cells[&(i, j, k)];
            let corner = o + x * i as f32 + y * j as f32 + z * k as f32;
            for a in 0..3 {
                for up in [true, false] {
                    let mut n = [i, j, k];
                    n[a] += if up { 1 } else { -1 };
                    if cells.contains_key(&(n[0], n[1], n[2])) {
                        continue;
                    }
                    let grouped = (a == 1 && !up).then(|| below.get(&block(i, j, k))).flatten();
                    if grouped.is_some() && block(i, j, k) != (i, j, k) {
                        continue;
                    }
                    let (c, wide) = grouped.map_or((c, 1.0), |b| (b.1 / b.0 as f32, BLOCK as f32));
                    let (e, f, g) = (axes[a], axes[(a + 1) % 3] * wide, axes[(a + 2) % 3] * wide);
                    let start = if up { corner + e } else { corner };
                    let normal = if up { e } else { -e }.normalize();
                    let quad = if up { [start, start + f, start + f + g, start + g] } else { [start, start + g, start + g + f, start + f] };
                    // le dessous est dans l'ombre
                    let shade = if normal.y < -0.5 { 0.3 } else { 1.0 };
                    let first = self.pos.len() as u32;
                    for q in quad {
                        self.pos.push(q.to_array());
                        self.nor.push(normal.to_array());
                        self.col.push([c.x * shade, c.y * shade, c.z * shade, 1.0]);
                    }
                    self.idx.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
                }
            }
        }
    }

    fn build(self) -> Mesh {
        use bevy::render::{mesh::Indices, render_asset::RenderAssetUsages, render_resource::PrimitiveTopology};
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// Le modèle à la taille demandée : on monte vers -Z, sol à y = 0, origine au
/// milieu de l'emprise
pub(crate) fn tremplin_mesh(l: f32, w: f32, h: f32) -> Mesh {
    const V: f32 = VOXEL_SIZE;
    let paint = Paint { steel: rgb(TREMPLIN_STEEL_COLOR.col()), rust: rgb(TREMPLIN_RUST_COLOR.col()), stripe: rgb(TREMPLIN_STRIPE_COLOR.col()) };
    let black = Vec3::splat(0.017);
    let white = Vec3::new(0.58, 0.52, 0.42);
    let slope = h / l;
    let run = l.hypot(h); // longueur de la planche
    let along = Vec3::new(0.0, h / run, -l / run);
    let up = Vec3::new(0.0, l / run, h / run);
    let entry = Vec3::new(0.0, 0.0, l * 0.5);
    // nombre pair de cases en largeur : les dessins sont centrés
    let ni = ((w / V / 2.0).round() as i32 * 2).max(8);
    let nj = ((run / V).round() as i32).max(8);
    let (cw, cl) = (w / ni as f32, run / nj as f32);
    let sides: Vec<i32> = if ni < 24 { vec![0, ni - 1] } else { vec![0, ni / 2 - 1, ni / 2, ni - 1] };

    // ── plateau et longerons : cases alignées sur la pente (y = 0 : le plateau) ──
    let mut deck = Cells::new();
    let place = |i: i32, j: i32, k: i32| entry + Vec3::X * ((i as f32 + 0.5) * cw - w * 0.5) + along * ((j as f32 + 0.5) * cl) + up * ((k as f32 + 0.5) * V);
    let lip = (nj / 8).clamp(2, 4);
    let half = (ni / 2 - 2).min(8) as f32;
    let buried = (BURIED * run / l / cl).ceil() as i32;
    let joint = paint.rust * Vec3::new(0.17, 0.29, 0.52);
    for j in -buried..nj {
        for i in 0..ni {
            let p = place(i, j, 0);
            let d = (i as f32 + 0.5 - ni as f32 * 0.5).abs() - 0.5; // 0 au milieu
            // tôles de 10 cases, plus ou moins rouillées
            let wear = 0.25 + 0.6 * dice(i.div_euclid(10), j.div_euclid(10), 99);
            let mut c = paint.metal(p, (i, j, 0), 1.0, wear);
            if j >= nj - lip {
                // bandes jaunes et noires écaillées
                if dice(i, j, 5) * 0.2 + 0.8 * patches(p, 1.6, 4) < 0.62 {
                    c = if (i + j).rem_euclid(8) < 4 { paint.stripe } else { black } * (0.88 + 0.2 * dice(j, i, 1));
                }
            } else {
                // deux chevrons blancs à moitié effacés
                let chevron = [0.34, 0.56].iter().any(|s| {
                    let e = j as f32 - ((nj as f32 * s).round() + (half - d) * 0.6);
                    d < half && (0.0..2.0).contains(&e)
                });
                let (pi, pj) = (i % 10, j.rem_euclid(10));
                if chevron && dice(i, j, 3) * 0.2 + 0.8 * patches(p, 1.6, 6) < 0.64 {
                    c = white * (0.85 + 0.2 * dice(j, i, 2));
                } else if pi == 9 && i < ni - 1 || pj == 9 {
                    c = c.lerp(joint, 0.55);
                } else if (pi == 0 || pi == 8) && (pj == 0 || pj == 8) {
                    c = paint.steel * 1.25; // têtes de boulon
                }
            }
            deck.insert((i, 0, -j), c);
        }
        for &i in &sides {
            for k in [-1, -2] {
                deck.insert((i, k, -j), paint.metal(place(i, j, k), (i, j, k), 0.8, 0.08));
            }
        }
    }

    // ── charpente : cases droites, toujours sous la planche ──
    let mut frame = Cells::new();
    let nu = ((l / V).round() as i32).max(8);
    let cu = l / nu as f32;
    // (un cheveu plus étroite : ses flancs ne se confondent pas avec ceux du plateau)
    let (fw, inset) = ((w - 0.03) / ni as f32, 0.015);
    // nombre de cases empilées qui tiennent sous la planche
    let room = |u: i32| ((u as f32 * cu * slope - V * run / l) / V).floor() as i32;
    let mut put = |i: i32, u: i32, k: i32| {
        if (0..ni).contains(&i) && (0..nu).contains(&u) && k >= 0 && k < room(u) {
            let p = Vec3::new((i as f32 + 0.5) * cw - w * 0.5, (k as f32 + 0.5) * V, l * 0.5 - (u as f32 + 0.5) * cu);
            frame.entry((i, k, -u)).or_insert_with(|| paint.metal(p, (i, u, k), 0.8, 0.08));
        }
    };
    const GAP: i32 = 8;
    let posts: Vec<i32> = (0..nu).rev().step_by(GAP as usize).filter(|u| room(*u) >= 2).collect();
    for &i in &sides {
        for u in 0..nu {
            put(i, u, 0);
        }
        for &p in &posts {
            for k in 0..room(p) {
                put(i, p, k);
            }
            // diagonale jusqu'au poteau précédent
            for s in 0..=GAP * 4 {
                let t = s as f32 / (GAP * 4) as f32;
                let (u, k) = (p - GAP + (GAP as f32 * t).round() as i32, ((room(p) - 1) as f32 * t).round() as i32);
                put(i, u, k);
                put(i, u, k + 1);
            }
        }
    }
    // traverses au sol, et poutre sous le sommet
    for u in std::iter::once(nu - 1).chain(posts.iter().skip(1).step_by(2).copied()) {
        for i in 0..ni {
            put(i, u, 0);
        }
    }
    let high = room(nu - 1);
    for i in 0..ni {
        put(i, nu - 1, high - 1);
    }
    // croix à l'arrière
    for pair in sides.chunks(2) {
        let (a, b) = (pair[0], pair[1]);
        for s in 0..=(b - a) * 3 {
            let t = s as f32 / ((b - a) * 3) as f32;
            let i = a + ((b - a) as f32 * t).round() as i32;
            for t in [t, 1.0 - t] {
                let k = ((high - 2).max(0) as f32 * t).round() as i32;
                put(i, nu - 1, k);
                put(i, nu - 1, k + 1);
            }
        }
    }

    // (z des cases = -j : la case j va de j à j+1 le long de la montée)
    let mut mesh = VoxelMesh::default();
    let left = Vec3::X * (-w * 0.5);
    mesh.add(&deck, entry + left + along * cl - up * V, Vec3::X * cw, up * V, -along * cl);
    mesh.add(&frame, entry + left + Vec3::X * inset - Vec3::Z * cu, Vec3::X * fw, Vec3::Y * V, Vec3::Z * cu);
    mesh.build()
}

/// Un tremplin dans la scène
#[derive(Component)]
pub(crate) struct TremplinEntity;

/// Pose les tremplins du circuit
pub(crate) fn spawn_tremplins(commands: &mut Commands, lay: &TrackLayout, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, g: &Graphics) {
    if lay.data.tremplins.is_empty() {
        return;
    }
    let mat = materials.add(StandardMaterial { base_color: Color::WHITE, metallic: 0.12, perceptual_roughness: 0.75, ..default() });
    // (même taille : même maillage)
    let mut made: HashMap<[u32; 3], Handle<Mesh>> = HashMap::new();
    for t in &lay.data.tremplins {
        let (l, w, h) = t.size();
        let mesh = made.entry([l, w, h].map(f32::to_bits)).or_insert_with(|| meshes.add(g.static_mesh(tremplin_mesh(l, w, h)))).clone();
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(t.x, tremplin_base(lay, t), t.z).with_rotation(Quat::from_rotation_y(t.yaw.to_radians())),
            TremplinEntity,
            CircuitEntity,
        ));
    }
}
