//! Le défilé d'une équipe gagnante : ses voitures roulent en file sur un
//! tapis à sa couleur, posé le long de la piste à l'endroit le plus dégagé
//! (planète : tout droit, près de la voiture suivie). Le tapis passe toujours
//! au-dessus des bosses et des ornières, et les voitures ne quittent pas le
//! tapis : rien n'est traversé. À plus de quatre, elles roulent par deux.
//!
//! Les perdants font une haie d'honneur : rangés des deux côtés, le nez vers
//! le tapis, ils saluent et font des appels de phares au passage de la file.

use super::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

/// Un point du tapis tous les tant de mètres
const STEP: f32 = 0.5;
/// Hauteur du tapis au-dessus du sol le plus haut dessous (l'herbe reste
/// cachée)
const CLOTH_STEP: f32 = 0.45;
/// Espace entre deux voitures de la file (m)
const GAP: f32 = 1.3;
/// Le tapis continue devant la file arrêtée, et derrière elle au départ (m)
const MARGIN: f32 = 1.6;
/// Points en plus devant le tapis, pour la caméra
const AHEAD: usize = 18;
/// Le défilé compte douze temps, comme sa musique (`defile.ogg`, 6 s)
pub(super) const PARADE_BEATS: f32 = 12.0;

#[derive(Clone, Debug)]
pub(super) struct Route {
    /// Milieu du dessus du tapis, tous les `STEP` mètres (puis `AHEAD` points
    /// sans tapis)
    pts: Vec<Vec3>,
    /// Longueur du tapis, demi-largeur, longueur de la file et du trajet (m)
    long: f32,
    half: f32,
    file: f32,
    roll: f32,
    /// De quel côté se tient la caméra (1 : à droite)
    side: f32,
}

/// Place d'une voiture dans la file : de combien elle suit la tête, et son
/// écart au milieu du tapis (m)
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Rank {
    pub(super) back: f32,
    pub(super) across: f32,
}

/// Range la file ; donne aussi sa longueur et la demi-largeur du tapis.
/// `round` : une voiture y fera un donut, il faut un tapis large (à deux
/// colonnes, il l'est déjà, et elle remue seulement l'arrière)
pub(super) fn line_up(cars: &[CarDef], round: bool) -> (Vec<Rank>, f32, f32) {
    let columns = if cars.len() > 4 { 2 } else { 1 };
    let mut ranks = Vec::new();
    let mut at = 0.0;
    for row in cars.chunks(columns) {
        let nose = row.iter().map(|c| -c.body.front.min(c.roof.front)).fold(0.0, f32::max);
        let tail = row.iter().map(|c| c.body.rear.max(c.roof.rear)).fold(0.0, f32::max);
        for k in 0..row.len() {
            let across = if columns == 1 || row.len() == 1 { 0.0 } else { 2.6 * (k as f32 - 0.5) };
            ranks.push(Rank { back: at + nose, across });
        }
        at += nose + tail + GAP;
    }
    (ranks, (at - GAP).max(0.0), if columns == 1 && !round { 1.5 } else { 2.75 })
}

/// Une voiture de la haie d'honneur : sa place, et où elle est le long du tapis
#[derive(Clone, Copy, Debug)]
pub(super) struct Guard {
    pub(super) at: Transform,
    pub(super) s: f32,
}

impl Guard {
    fn point(&self, x: f32, z: f32) -> Vec2 {
        self.at.transform_point(Vec3::new(x, 0.0, z)).xz()
    }

    /// Le tour de la voiture, vue de dessus, plus `m` mètres
    fn rim(&self, def: &CarDef, m: f32) -> Vec<Vec2> {
        let (w, a, b) = bounds(def);
        (0..=6)
            .flat_map(|k| {
                let t = k as f32 / 6.0;
                let (x, z) = ((w + m) * (2.0 * t - 1.0), a - m + (b - a + 2.0 * m) * t);
                [(x, a - m), (x, b + m), (-w - m, z), (w + m, z)]
            })
            .map(|(x, z)| self.point(x, z))
            .collect()
    }

    fn covers(&self, def: &CarDef, p: Vec2) -> bool {
        let (w, a, b) = bounds(def);
        let q = self.at.compute_affine().inverse().transform_point3(Vec3::new(p.x, self.at.translation.y, p.y));
        q.x.abs() < w && q.z > a && q.z < b
    }

    /// Pose la voiture sur le sol tel qu'il est : ses roues suivent la pente,
    /// et ni elles ni son ventre ne s'y enfoncent
    fn settle(&mut self, def: &CarDef, height: &impl Fn(Vec2) -> f32) {
        let w = &def.wheels;
        let h = |x: f32, z: f32| height(self.point(x, z));
        let (fl, fr, rl, rr) = (h(-w.x, w.front_z), h(w.x, w.front_z), h(-w.x, w.rear_z), h(w.x, w.rear_z));
        let pitch = ((fl + fr - rl - rr) * 0.5 / (w.rear_z - w.front_z)).atan();
        let roll = ((fr + rr - fl - rl) * 0.5 / (2.0 * w.x)).atan();
        let tilt = Quat::from_rotation_x(pitch) * Quat::from_rotation_z(roll);
        let (half, a, b) = bounds(def);
        let mut up = f32::MIN;
        for i in 0..=8 {
            for j in 0..=16 {
                let (x, z) = (half * (i as f32 / 4.0 - 1.0), a + (b - a) * j as f32 / 16.0);
                let rolls = [w.front_z, w.rear_z].iter().any(|r| (z - r).abs() < 0.3) && x.abs() > w.x - 0.3;
                let low = tilt * Vec3::new(x, if rolls { 0.0 } else { def.body.bottom - 0.03 }, z);
                up = up.max(h(x, z) - low.y);
            }
        }
        self.at.translation.y = up;
        self.at.rotation *= tilt;
    }
}

/// Demi-largeur, avant et arrière d'une voiture vue de dessus
fn bounds(def: &CarDef) -> (f32, f32, f32) {
    let wide = def.body.half_width.max(def.roof.half_width).max(def.wheels.x + 0.2);
    (wide, def.body.front.min(def.roof.front), def.body.rear.max(def.roof.rear))
}

/// Emprise de chaque obstacle, le long de son axe
fn footprints(obstacles: &[Obstacle]) -> Vec<(&Obstacle, f32, f32)> {
    obstacles.iter().map(|o| o.segments.iter().fold((o, f32::MAX, f32::MIN), |(o, a, b), s| (o, a.min(s.u_start), b.max(s.u_end)))).collect()
}

/// Dans la piste, à plus de `m` mètres de ses murs et de tout obstacle
fn clear(lay: &TrackLayout, boxes: &[(&Obstacle, f32, f32)], p: Vec2, m: f32) -> bool {
    lay.wall_clamp(p, m).is_none()
        && boxes.iter().all(|(o, lo, hi)| {
            let (u, v) = o.local(p.x, p.y);
            Vec2::new((lo - u).max(u - hi).max(0.0), (v.abs() - o.half_width).max(0.0)).length() > m
        })
}

impl Route {
    /// Point du dessus du tapis à `s` mètres de son début, `across` mètres à
    /// droite du milieu, et le sens de la marche
    fn at(&self, s: f32, across: f32) -> (Vec3, Vec2) {
        let last = self.pts.len() - 2;
        let i = ((s / STEP).floor().max(0.0) as usize).min(last);
        let (a, b) = (self.pts[i], self.pts[i + 1]);
        let t = s / STEP - i as f32;
        // (avant et après le tapis : tout droit, à la même hauteur)
        let mut p = a + (b - a) * t;
        p.y = a.y + (b.y - a.y) * t.clamp(0.0, 1.0);
        let dir = |k: usize| (self.pts[(k + 1).min(last + 1)] - self.pts[k.saturating_sub(1)]).xz().normalize_or(Vec2::NEG_Y);
        let fwd = dir(i).lerp(dir(i + 1), t.clamp(0.0, 1.0)).normalize_or(Vec2::NEG_Y);
        let right = Vec2::new(-fwd.y, fwd.x) * across;
        (p + Vec3::new(right.x, 0.0, right.y), fwd)
    }

    /// Où est la tête de la file, et sa vitesse, à la part `x` du défilé
    fn head(&self, x: f32) -> (f32, f32) {
        let (go, stop) = (0.12, 0.16);
        let whole = 1.0 - (go + stop) * 0.5;
        let x = x.clamp(0.0, 1.0);
        let (d, v) = if x < go {
            (x * x / (2.0 * go), x / go)
        } else if x < 1.0 - stop {
            (x - go * 0.5, 1.0)
        } else {
            let y = x - (1.0 - stop);
            (1.0 - stop - go * 0.5 + y - y * y / (2.0 * stop), 1.0 - y / stop)
        };
        (MARGIN + self.file + self.roll * d / whole, self.roll * v / whole)
    }

    /// Place d'une voiture sur le tapis (roues posées), à la part `x` ; donne
    /// aussi la vitesse (en trajets par défilé) et le virage (1/m)
    pub(super) fn car(&self, def: &CarDef, rank: Rank, x: f32) -> (Transform, f32, f32) {
        let (head, speed) = self.head(x);
        let s = head - rank.back;
        let (fz, rz) = (def.wheels.front_z, def.wheels.rear_z);
        let (front, _) = self.at(s - fz, rank.across);
        let (rear, _) = self.at(s - rz, rank.across);
        let d = front - rear;
        let slope = d.y / d.xz().length().max(0.01);
        let mut at = rear + d * (rz / (rz - fz));
        // (sur une crête, le ventre ne touche pas le tapis)
        let pitch = slope.atan();
        let line = |z: f32| at.y - z * pitch.sin() + def.body.bottom * pitch.cos();
        let lift = (0..=8).map(|k| def.body.front + (def.body.rear - def.body.front) * k as f32 / 8.0).map(|z| self.at(s - z * pitch.cos(), 0.0).0.y - line(z) + 0.02).fold(0.0, f32::max);
        at.y += lift;
        let yaw = (-d.x).atan2(-d.z);
        let (a, b) = (self.at(s - 1.0, 0.0).1, self.at(s + 1.0, 0.0).1);
        let bend = a.perp_dot(b).asin() * 0.5;
        (Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch)), speed, bend)
    }

    /// La caméra : devant la file pendant l'annonce (`x` sous 0), puis elle la
    /// remonte de la dernière voiture à la première, et finit devant elle
    pub(super) fn shot(&self, x: f32) -> (Vec3, Vec3) {
        let head = self.head(x).0;
        let q = if x < 0.0 { 1.0 } else { smooth(x / 0.72) };
        let mix = |a: f32, b: f32| a + (b - a) * q;
        let drift = ((x - 0.72).max(0.0) * 1.2).min(6.0);
        // (elle passe par-dessus la haie d'honneur, puis finit entre ses rangs)
        let out = (self.half + 3.2) * (1.0 - q * q * q) + 1.1 * q * q * q + drift.sin() * 0.8;
        let eye = self.at(mix(head - self.file - 3.0, head + 7.5), self.side * out).0 + Vec3::Y * mix(3.5, 3.1);
        let seen = self.at(mix(head - self.file + 3.0, head - (self.file * 0.3).min(5.0)), 0.0).0 + Vec3::Y * mix(0.8, 0.7);
        (eye, seen)
    }

    /// Distance d'un point au milieu du tapis
    fn off(&self, p: Vec2) -> f32 {
        self.pts[..=self.last()].windows(2).map(|w| {
            let (a, d) = (w[0].xz(), (w[1] - w[0]).xz());
            p.distance(a + d * ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0))
        }).fold(f32::MAX, f32::min)
    }

    /// Range la haie d'honneur : un rang de chaque côté, là où toute la file
    /// passe, face au tapis (de biais si la piste est étroite). Une voiture
    /// qui n'a vraiment pas la place reste sans endroit.
    pub(super) fn guards(&self, lay: &TrackLayout, obstacles: &[Obstacle], height: impl Fn(Vec2) -> f32, cars: &[CarDef]) -> Vec<Option<Guard>> {
        let boxes = footprints(obstacles);
        let mut out: Vec<Option<Guard>> = Vec::new();
        let rows = cars.len().div_ceil(2).max(1) as f32;
        let (from, to) = (MARGIN + self.file + 1.5, self.long - 2.5);
        let gap = ((to - from) / rows).clamp(3.1, 5.5);
        for (n, def) in cars.iter().enumerate() {
            let side = if n % 2 == 0 { 1.0 } else { -1.0 };
            // (centrés sur la partie où la file roule)
            let wish = (from + to) * 0.5 + gap * ((n / 2) as f32 - (rows - 1.0) * 0.5);
            let mut found = None;
            // la place voulue, sinon la plus proche ; de moins en moins de face,
            // et en dernier de l'autre côté
            'search: for side in [side, -side] {
                for lean in [0.0, 0.5, 0.9, 1.25] {
                    for k in 0..=((self.long / 0.5) as i32 * 2) {
                        let s = wish + 0.5 * ((k + 1) / 2) as f32 * if k % 2 == 0 { 1.0 } else { -1.0 };
                        if !(1.0..=self.long - 1.0).contains(&s) {
                            continue;
                        }
                        let g = self.guard(def, s, side, lean);
                        let rim = g.rim(def, 0.0);
                        let free = rim.iter().all(|p| clear(lay, &boxes, *p, 0.35) && self.off(*p) > self.half + 0.4)
                            && out.iter().zip(cars).filter_map(|(o, d)| Some((o.as_ref()?, d))).all(|(o, d)| {
                                !g.rim(def, 0.35).iter().any(|p| o.covers(d, *p)) && !o.rim(d, 0.35).iter().any(|p| g.covers(def, *p))
                            });
                        if free {
                            found = Some(g);
                            break 'search;
                        }
                    }
                }
            }
            out.push(found.map(|mut g| {
                g.settle(def, &height);
                g
            }));
        }
        out
    }

    fn guard(&self, def: &CarDef, s: f32, side: f32, lean: f32) -> Guard {
        let reach = -def.body.front.min(def.roof.front) * lean.cos() + def.body.half_width * lean.sin();
        let (p, fwd) = self.at(s, side * (self.half + 0.6 + reach));
        let inward = Vec2::new(fwd.y, -fwd.x) * side;
        // (de biais : tournée vers la file qui arrive)
        let look = inward * lean.cos() - fwd * lean.sin();
        Guard { at: Transform::from_translation(p).with_rotation(Quat::from_rotation_y((-look.x).atan2(-look.y))), s }
    }

    /// Le salut de la haie : de 0 à 1 pendant que la file passe devant `s`
    pub(super) fn passing(&self, s: f32, x: f32) -> f32 {
        let head = self.head(x).0;
        smooth((head + 3.0 - s) / 3.0) * smooth((s - (head - self.file) + 3.0) / 3.0) * (x > 0.0) as u8 as f32
    }

    fn last(&self) -> usize {
        self.pts.len() - 1 - AHEAD
    }

    /// Le tapis, en morceaux de 3 m (sur la planète, chacun suit la courbure) :
    /// place et maillage
    pub(super) fn cloth(&self, color: Color) -> Vec<(Vec3, Mesh)> {
        const PIECE: usize = 6;
        let c = color.to_linear();
        let last = self.last();
        let cloth = [c.red * 0.62, c.green * 0.62, c.blue * 0.62];
        let dark = cloth.map(|v| v * 0.72);
        let (gold, white, black, side) = ([0.85, 0.50, 0.04], [0.75, 0.76, 0.78], [0.012, 0.013, 0.016], [0.03, 0.035, 0.05]);
        let mut out = Vec::new();
        for from in (0..last).step_by(PIECE) {
            let to = (from + PIECE).min(last);
            let at = self.pts[(from + to) / 2];
            let mut m = Sheet::default();
            for i in from..to {
                let p = |k: usize, x: f32, down: f32| self.at(k as f32 * STEP, x).0 - at - Vec3::Y * down;
                let mut strip = |a: f32, b: f32, color: [f32; 3]| m.quad([p(i, a, 0.0), p(i, b, 0.0), p(i + 1, b, 0.0), p(i + 1, a, 0.0)], Vec3::Y, color);
                let (h, rim) = (self.half, self.half - 0.22);
                strip(-h, -rim, gold);
                strip(rim, h, gold);
                if i + 3 >= last || i < 3 {
                    // une ligne à damier à chaque bout
                    for k in 0..10 {
                        let x = |k: usize| -rim + 2.0 * rim * k as f32 / 10.0;
                        strip(x(k), x(k + 1), if (k + i) % 2 == 0 { white } else { black });
                    }
                } else {
                    strip(-rim, rim, if (i / 2) % 2 == 0 { cloth } else { dark });
                }
                let (_, fwd) = self.at((i as f32 + 0.5) * STEP, 0.0);
                let right = Vec3::new(-fwd.y, 0.0, fwd.x);
                for w in [-1.0, 1.0] {
                    let x = h * w;
                    m.quad([p(i, x, 0.0), p(i + 1, x, 0.0), p(i + 1, x, 0.15), p(i, x, 0.15)], right * w, gold);
                    m.quad([p(i, x, 0.15), p(i + 1, x, 0.15), p(i + 1, x, 3.0), p(i, x, 3.0)], right * w, side);
                }
                for (k, end, w) in [(i, i == 0, -1.0), (i + 1, i + 1 == last, 1.0)] {
                    if end {
                        m.quad([p(k, -h, 0.0), p(k, h, 0.0), p(k, h, 3.0), p(k, -h, 3.0)], Vec3::new(fwd.x, 0.0, fwd.y) * w, side);
                    }
                }
            }
            out.push((at, m.mesh()));
        }
        out
    }

    /// Un canon à confettis au bord du tapis, `s` mètres après son début :
    /// place, et direction vers l'autre bord
    pub(super) fn cannon(&self, share: f32, side: f32) -> (Vec3, Vec3) {
        let (p, fwd) = self.at(share * self.long, side * (self.half + 0.4));
        (p, Vec3::new(fwd.y, 0.0, -fwd.x) * side)
    }
}

#[derive(Default)]
struct Sheet {
    pos: Vec<Vec3>,
    normals: Vec<Vec3>,
    colors: Vec<[f32; 4]>,
    index: Vec<u32>,
}

impl Sheet {
    /// Un carré vu du côté de `n`, quel que soit l'ordre de ses coins
    fn quad(&mut self, p: [Vec3; 4], n: Vec3, c: [f32; 3]) {
        let k = self.pos.len() as u32;
        self.pos.extend(p);
        self.normals.extend([n; 4]);
        self.colors.extend([[c[0], c[1], c[2], 1.0]; 4]);
        let front = (p[1] - p[0]).cross(p[2] - p[0]).dot(n) > 0.0;
        self.index.extend(if front { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] }.map(|i| i + k));
    }

    fn mesh(self) -> Mesh {
        let uv = vec![[0.0f32, 0.0]; self.pos.len()];
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.index))
    }
}

/// Hauteurs du tapis : jamais sous le sol, sans marche ni pli. On prend le
/// plus haut dans les 2 m autour, puis on adoucit sur ces mêmes 2 m.
fn drape(raw: &[f32]) -> Vec<f32> {
    let around = |v: &[f32], i: usize, r: usize| v[i.saturating_sub(r)..(i + r + 1).min(v.len())].to_vec();
    let mut h: Vec<f32> = (0..raw.len()).map(|i| around(raw, i, 4).into_iter().fold(f32::MIN, f32::max)).collect();
    for _ in 0..2 {
        h = (0..h.len()).map(|i| around(&h, i, 2)).map(|v| v.iter().sum::<f32>() / v.len() as f32).collect();
    }
    h
}

/// Le meilleur trajet : dans la piste, loin du camion et des décors, le plus
/// plat et le plus droit, et plutôt près de `center`. `height` : le sol
pub(super) fn pick_route(lay: &TrackLayout, obstacles: &[Obstacle], height: impl Fn(Vec2) -> f32, center: Vec2, (file, half): (f32, f32)) -> Route {
    let boxes = footprints(obstacles);
    let clear = |p: Vec2, m: f32| clear(lay, &boxes, p, m);
    let mut best: Option<(f32, Vec<Vec2>, f32, f32)> = None;
    // (pas la place : un trajet plus court)
    for roll in [1.0, 0.6, 0.25].map(|k| PARADE_ROLL.get() * k) {
        let long = file + roll + MARGIN * 2.0;
        let count = (long / STEP).ceil() as usize + 1;
        let whole = count + AHEAD;
        for path in paths(lay, center, half, whole) {
            let mut cost = 0.0;
            for i in (0..count).step_by(2).chain([count - 1]) {
                cost += 1000.0 * !clear(path[i], half + 0.4) as u8 as f32;
                if cost > 0.0 && best.as_ref().is_some_and(|b| b.0 < cost) {
                    break;
                }
            }
            if best.as_ref().is_some_and(|b| b.0 <= cost) {
                continue;
            }
            // (un virage trop serré pour la largeur du tapis, ou une boucle)
            for w in path[..count].windows(3) {
                let turn = (w[1] - w[0]).angle_to(w[2] - w[1]).abs();
                cost += turn * 4.0 + if turn * half > STEP * 0.6 { 1000.0 } else { 0.0 };
            }
            if path[0].distance(path[count - 1]) < half * 2.0 + 1.0 {
                cost += 1000.0;
            }
            let ground: Vec<f32> = (0..count).step_by(2).map(|i| height(path[i])).collect();
            cost += ground.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f32>() * 4.0;
            // (la place de la haie d'honneur, des deux côtés de la file qui roule)
            for i in ((file / STEP) as usize..count - 1).step_by(4) {
                let right = (path[i + 1] - path[i]).normalize_or_zero().perp();
                cost += [-1.0, 1.0].iter().filter(|w| !clear(path[i] + right * **w * (half + 5.2), 0.4)).count() as f32 * 2.0;
            }
            cost += path[count / 2].distance(center) * 0.06;
            cost += path[count..].iter().step_by(4).filter(|p| !clear(**p, 0.5)).count() as f32;
            if best.as_ref().is_none_or(|b| cost < b.0) {
                best = Some((cost, path, long, roll));
            }
        }
        if best.as_ref().is_some_and(|b| b.0 < 1000.0) {
            break;
        }
    }
    let (_, path, _, roll) = best.expect("au moins un trajet");
    let count = path.len() - AHEAD;
    let raw: Vec<f32> = (0..path.len())
        .map(|i| {
            let fwd = (path[(i + 1).min(path.len() - 1)] - path[i.saturating_sub(1)]).normalize_or(Vec2::NEG_Y);
            let right = Vec2::new(-fwd.y, fwd.x);
            (-4..=4).map(|k| height(path[i] + right * half * k as f32 / 4.0)).fold(f32::MIN, f32::max)
        })
        .collect();
    // (la caméra, devant, ne suit pas ce qu'il y a au-delà du tapis)
    let mut top = drape(&raw[..count]);
    top.resize(path.len(), top[count - 1]);
    let pts = path.iter().zip(top).map(|(p, h)| Vec3::new(p.x, h + CLOTH_STEP, p.y)).collect();
    let mut route = Route { pts, long: (count - 1) as f32 * STEP, half, file, roll, side: 1.0 };
    let view = |route: &Route| {
        (-1..=10).map(|k| route.shot(k as f32 / 10.0).0).map(|e| (!clear(e.xz(), 0.6)) as u8 as f32).sum::<f32>()
    };
    let right = view(&route);
    route.side = -1.0;
    if right <= view(&route) {
        route.side = 1.0;
    }
    route
}

/// Tous les trajets à essayer, de `count` points espacés de `STEP`
fn paths(lay: &TrackLayout, center: Vec2, half: f32, count: usize) -> Vec<Vec<Vec2>> {
    if lay.open {
        // planète : des lignes droites autour de la voiture suivie
        let offs = [0.0, 6.0, -6.0, 13.0, -13.0, 20.0, -20.0];
        return (0..24)
            .flat_map(|k| offs.map(|off| (Vec2::from_angle(k as f32 * TAU / 24.0), off)))
            .map(|(dir, off)| (0..count).map(|i| center + dir.perp() * off + dir * (i as f32 - count as f32 * 0.5) * STEP).collect())
            .collect();
    }
    let mid = lay.mid_r;
    let room = ((lay.outer_r() - lay.inner_r()) * 0.5 - half - 0.5).max(0.0);
    (0..60)
        .flat_map(|k| [0.0, 0.5, -0.5, 1.0, -1.0].map(|side| (k as f32 * TAU / 60.0, side * room)))
        .map(|(start, off)| {
            let mut u = start;
            (0..count)
                .map(|_| {
                    let p = lay.point(u, mid + off);
                    u += STEP / (mid * (1.0 + lay.frame(u).3 * off).max(0.2));
                    p
                })
                .collect()
        })
        .collect()
}

/// Ce que fait la voiture `n` de la file au temps `t` (0 à `PARADE_BEATS`,
/// puis au repos) : elle se dandine, une vague de petits sauts remonte la
/// file, et toutes sautent ensemble à l'arrivée
pub(super) fn march(t: f32, n: usize) -> Pose {
    let mut p = Pose::default();
    let on = window(t, 0.0, PARADE_BEATS - 1.0, 0.8);
    let way = if n % 2 == 0 { 1.0 } else { -1.0 };
    p.lean = 0.075 * (t * PI).sin() * way * on;
    p.lift = 0.045 * ((t * PI).sin().abs() - 0.4) * on;
    let mut jump = |start: f32, long: f32, high: f32| {
        let x = (t - start) / long;
        p.lift -= 0.07 * window(t, start - 0.45, start + 0.1, 0.2);
        if (0.0..1.0).contains(&x) {
            p.hop = high * 4.0 * x * (1.0 - x);
        }
        let land = t - start - long;
        if (0.0..2.0).contains(&land) {
            p.lift -= 0.08 * (-land * 5.0).exp() * (land * 9.0).cos();
        }
    };
    for wave in [2.0, 6.0] {
        jump(wave + 0.35 * n as f32, 0.8, 0.5);
    }
    jump(PARADE_BEATS - 1.0, 0.95, 0.9);
    let after = smooth((t - PARADE_BEATS) / 1.5);
    p.lift += 0.03 * ((t * PI * 0.5).sin() * way) * after;
    p.lean += 0.02 * (t * PI * 0.25).sin() * after;
    p.ladder = smooth(t / 3.0);
    p
}

/// Le salut d'une voiture de la haie : le nez s'incline, `bow` de 0 à 1
/// (jamais jusqu'au sol)
pub(super) fn salute(def: &CarDef, bow: f32) -> Pose {
    let deep = ((def.body.bottom - 0.06) / -def.body.front).clamp(0.0, 0.1);
    Pose { dive: -deep * bow, ..default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rebonds, sauts et salut : la caisse ne passe jamais sous le sol
    #[test]
    fn no_car_digs_while_marching() {
        for def in load_cars().0 {
            let poses = (0..=700).map(|k| march(k as f32 * 0.02, k % 4)).chain((0..=10).map(|k| salute(&def, k as f32 / 10.0)));
            for pose in poses {
                let (car, body) = place(&def, &pose, 0.0);
                for x in [-1.0, 1.0] {
                    for z in [def.body.front, def.body.rear] {
                        let p = (car * body).transform_point(Vec3::new(x * def.body.half_width, def.body.bottom, z));
                        assert!(p.y > 0.0, "{} : {p}", def.id);
                    }
                }
            }
        }
    }

    /// Sur tous les circuits, d'une à dix voitures : le tapis tient dans la
    /// piste, au-dessus du sol, et aucune voiture ne touche la suivante ni ne
    /// passe à travers le tapis
    #[test]
    fn every_team_parades_on_every_track() {
        let cars = load_cars().0;
        let mut circuits: Vec<_> = list_circuits().into_iter().filter_map(|c| load_circuit(&c.0).ok()).collect();
        circuits.push(CircuitData::base());
        circuits.push(CircuitData::planet());
        for data in circuits {
            let lay = TrackLayout::build(&data);
            let bumps = |p: Vec2| if lay.open { 0.0 } else { let (u, r) = lay.uv(p); lay.base_height(u, r) };
            for (count, round) in [(1, false), (4, false), (10, false), (1, true), (4, true), (10, true)] {
                let file: Vec<CarDef> = (0..count).map(|k| cars[(k * 5 + 4) % cars.len()].clone()).collect();
                let (ranks, long, half) = line_up(&file, round);
                let route = pick_route(&lay, &[], bumps, lay.point(1.0, lay.mid_r), (long, half));
                let last = route.last();
                for i in 0..=last {
                    let p = route.pts[i];
                    assert!(lay.wall_clamp(p.xz(), half).is_none(), "{} à {count} : {p} hors de la piste", data.name);
                    for x in [-half, 0.0, half] {
                        let q = route.at(i as f32 * STEP, x).0;
                        assert!(q.y > bumps(q.xz()) + 0.05, "{} à {count} : sol au-dessus du tapis en {q}", data.name);
                    }
                }
                // la haie d'honneur : dans la piste, hors du tapis, posée au sol
                let losers: Vec<CarDef> = (0..count.min(7)).map(|k| cars[(k * 2 + 1) % cars.len()].clone()).collect();
                let guards = route.guards(&lay, &[], bumps, &losers);
                assert!(guards.iter().all(|g| g.is_some()), "{} à {count} : {} sans place", data.name, guards.iter().filter(|g| g.is_none()).count());
                for (k, (g, d)) in guards.iter().flatten().zip(&losers).enumerate() {
                    for p in g.rim(d, 0.0) {
                        assert!(lay.wall_clamp(p, 0.0).is_none() && route.off(p) > half + 0.2, "{} à {count} : haie {k} en {p}", data.name);
                        assert!(guards.iter().flatten().zip(&losers).enumerate().all(|(j, (o, e))| j == k || !o.covers(e, p)), "{} : haie {k} touchée", data.name);
                    }
                    for z in [d.wheels.front_z, d.wheels.rear_z] {
                        for x in [-d.wheels.x, d.wheels.x] {
                            let p = g.at.transform_point(Vec3::new(x, 0.0, z));
                            assert!(p.y > bumps(p.xz()) - 0.05, "{} : roue de la haie sous terre", data.name);
                        }
                    }
                }
                // au bout du tapis, toutes les emotes ensemble : personne ne
                // touche ni sa voisine ni la haie
                if round {
                    let parked: Vec<Transform> = file.iter().zip(&ranks).map(|(c, r)| route.car(c, *r, 1.0).0).collect();
                    for t in 0..=80 {
                        let at: Vec<Transform> = file.iter().zip(&parked).enumerate().map(|(k, (c, p))| {
                            let kind = if t % 2 == 0 { DONUT } else { [DONUT, FIGHT][k % 2] };
                            *p * place(c, &emote_pose(kind, t as f32 * 0.1, c, count > 4), 0.0).0
                        }).collect();
                        for (k, (c, tf)) in file.iter().zip(&at).enumerate() {
                            let (w, a, b) = bounds(c);
                            for i in 0..=8 {
                                let (x, z) = (w * (i as f32 / 4.0 - 1.0), a + (b - a) * i as f32 / 8.0);
                                for p in [(x, a), (x, b), (-w, z), (w, z)].map(|(x, z)| tf.transform_point(Vec3::new(x, 0.0, z))) {
                                    assert!(file.iter().zip(&at).enumerate().all(|(j, (d, o))| j == k || {
                                        let q = o.compute_affine().inverse().transform_point3(p);
                                        let (w, a, b) = bounds(d);
                                        q.x.abs() > w || q.z < a || q.z > b
                                    }), "{} à {count} : emote de {k} touche une voisine à {t}", data.name);
                                    assert!(guards.iter().flatten().zip(&losers).all(|(g, d)| !g.covers(d, p.xz())), "{} à {count} : emote de {k} touche la haie à {t}", data.name);
                                }
                            }
                        }
                    }
                }
                for x in 0..=20 {
                    let x = x as f32 / 20.0;
                    let at: Vec<Transform> = file.iter().zip(&ranks).map(|(c, r)| route.car(c, *r, x).0).collect();
                    for (k, (c, tf)) in file.iter().zip(&at).enumerate() {
                        for z in [c.body.front, 0.0, c.body.rear] {
                            for w in [-1.0, 1.0] {
                                let p = tf.transform_point(Vec3::new(w * c.body.half_width, c.body.bottom, z));
                                let i = (0..=last).min_by(|a, b| route.pts[*a].xz().distance(p.xz()).total_cmp(&route.pts[*b].xz().distance(p.xz()))).unwrap();
                                assert!(route.pts[i].xz().distance(p.xz()) < half + 0.35, "{} à {count} : voiture {k} hors du tapis", data.name);
                                assert!(p.y > route.pts[i].y - 0.12, "{} à {count} : voiture {k} dans le tapis ({p}, {})", data.name, route.pts[i]);
                                for (j, (d, other)) in file.iter().zip(&at).enumerate() {
                                    let q = other.compute_affine().inverse().transform_point3(p);
                                    let inside = q.x.abs() < d.body.half_width && q.z > d.body.front && q.z < d.body.rear && q.y.abs() < 2.0;
                                    assert!(j == k || !inside, "{} à {count} : {k} touche {j}", data.name);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
