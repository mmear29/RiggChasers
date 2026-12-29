//! Le repère du jeu sur la sphère.
//!
//! Le jeu tourne **à plat** : le bas est toujours -Y, le sol est à la hauteur 0,
//! et la planète roule dessous. `Frame` dit quel endroit de la sphère est sous
//! la voiture, et traduit dans les deux sens : un point à plat est « tant de
//! mètres dans cette direction, tout droit sur le sol, depuis la voiture ».
//! C'est exact pour elle, et presque pour ce qui l'entoure.

use super::{Perch, Place};
use crate::*;
use bevy::math::DVec3;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, RwLock};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Frame {
    /// Le repère de la sphère sous la voiture
    pub(crate) perch: Perch,
    /// La voiture, à plat
    pub(crate) at: Vec2,
    pub(crate) radius: f32,
}

static NOW: LazyLock<RwLock<Option<Frame>>> = LazyLock::new(|| RwLock::new(None));
/// On est sur la sphère (se lit sans attendre : demandé des milliers de fois)
static ON: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// Le repère d'une autre voiture, le temps de son calcul (voir `View`)
    static SEAT: Cell<Option<Frame>> = const { Cell::new(None) };
}

/// Pour les essais : calcule dans ce repère, sans toucher à celui du jeu
#[cfg(test)]
pub(super) fn with_frame<T>(f: Frame, work: impl FnOnce() -> T) -> T {
    TEST.set(Some(f));
    let out = work();
    TEST.set(None);
    out
}
#[cfg(test)]
thread_local! {
    static TEST: Cell<Option<Frame>> = const { Cell::new(None) };
}

/// Le repère en cours : celui de la voiture suivie, ou d'une autre le temps de
/// son calcul (hors de la sphère : posé au pôle nord, sans usage)
pub(crate) fn frame() -> Frame {
    current().unwrap_or(start_frame(250.0))
}

/// Au pôle nord, tourné vers la route rouge
pub(crate) fn start_frame(radius: f32) -> Frame {
    Frame { perch: Perch::new(Vec3::Y, Vec3::X), at: Vec2::ZERO, radius }
}

fn current() -> Option<Frame> {
    #[cfg(test)]
    if let Some(f) = TEST.get() {
        return Some(f);
    }
    if !on() {
        return None;
    }
    SEAT.get().or_else(shared)
}

/// Le repère de tout le jeu : celui de la voiture suivie
fn shared() -> Option<Frame> {
    NOW.read().map(|f| *f).unwrap_or_else(|e| *e.into_inner())
}

/// Joue-t-on sur la sphère ?
pub(crate) fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

pub(crate) fn set_frame(f: Option<Frame>) {
    ON.store(f.is_some(), Ordering::Relaxed);
    match NOW.write() {
        Ok(mut now) => *now = f,
        Err(e) => *e.into_inner() = f,
    }
}

/// Courbure du sol pour l'affichage : (la voiture, le rayon) ; rien ailleurs
/// que sur la sphère
pub(crate) fn curve() -> Option<(Vec2, f32)> {
    shared().filter(|_| on()).map(|f| (f.at, f.radius))
}

/// De combien (m) le sol s'enfonce en ce point, vu de la voiture (0 ailleurs
/// que sur la sphère)
pub(crate) fn drop_at(p: Vec2) -> f32 {
    curve().map_or(0.0, |(at, radius)| p.distance_squared(at) / (2.0 * radius))
}

// ───────────────────────────── Loin de la voiture suivie ─────────────────────────────
//
// À plat, tout est exact là où est la voiture suivie, et de plus en plus étiré
// loin d'elle (une carte de la planète, centrée sur elle). Ce qui se passe
// ailleurs (un PNJ, une roquette, le camion) se calcule donc dans un repère à
// lui, centré sur lui, puis se reporte dans celui du jeu.

/// Plus près que ça (m), l'étirement ne se voit pas (4 mm par mètre)
const NEAR: f32 = 40.0;

/// Tourne une direction (x, z) comme `Quat::from_rotation_y`
pub(crate) fn turned(v: Vec2, yaw: f32) -> Vec2 {
    let (s, c) = yaw.sin_cos();
    Vec2::new(v.x * c + v.y * s, v.y * c - v.x * s)
}

/// Le monde vu d'un endroit : le repère du jeu et celui de cet endroit (rien :
/// ce sont les mêmes)
#[derive(Clone, Copy)]
pub(crate) struct View(Option<(Frame, Frame)>);

/// Vu de `center` : lui-même ne bouge pas, ni ne tourne, en passant de l'un à
/// l'autre
pub(crate) fn around(center: Vec2) -> View {
    View(current().filter(|f| f.at.distance_squared(center) > 1e-6).map(|f| (f, Frame { perch: f.perch_at(center), at: center, radius: f.radius })))
}

/// Pareil, mais seulement si l'étirement compte
pub(crate) fn around_far(center: Vec2) -> View {
    match current() {
        Some(f) if f.at.distance_squared(center) > NEAR * NEAR => around(center),
        _ => View(None),
    }
}

/// Distance au sol entre deux points
pub(crate) fn gap(a: Vec2, b: Vec2) -> f32 {
    around_far(a).see(b).distance(a)
}

/// Avance d'un pas, tout droit sur le sol (la direction suit)
pub(crate) fn walk(p: &mut Vec2, step: Vec2) -> f32 {
    match around_far(*p).0 {
        None => {
            *p += step;
            0.0
        }
        Some((f, l)) => {
            let yaw;
            (*p, yaw) = l.carry(*p + step, &f);
            yaw
        }
    }
}

impl View {
    pub(crate) fn same(&self) -> bool {
        self.0.is_none()
    }
    /// Un point du jeu, vu de là
    pub(crate) fn see(&self, p: Vec2) -> Vec2 {
        self.0.map_or(p, |(f, l)| f.carry(p, &l).0)
    }
    /// Un point et la rotation à ajouter à ce qui s'y trouve
    pub(crate) fn turn(&self, p: Vec2) -> (Vec2, f32) {
        self.0.map_or((p, 0.0), |(f, l)| f.carry(p, &l))
    }
    /// Un point et une direction (ou une vitesse) à cet endroit
    pub(crate) fn see_dir(&self, p: Vec2, dir: Vec2) -> (Vec2, Vec2) {
        let (q, yaw) = self.turn(p);
        (q, turned(dir, yaw))
    }
    pub(crate) fn obstacle(&self, o: &Obstacle) -> Obstacle {
        let mut o = o.clone();
        if let Some((f, l)) = &self.0 {
            f.carry_obstacle(&mut o, l);
        }
        o
    }
    /// Une chose qui a une place et une vitesse
    pub(crate) fn see_all(&self, p: &mut Vec3, vel: &mut Vec3) -> f32 {
        let (q, yaw) = self.turn(p.xz());
        moved(p, vel, q, yaw)
    }
    /// L'inverse
    pub(crate) fn back_all(&self, p: &mut Vec3, vel: &mut Vec3) -> f32 {
        let (q, yaw) = self.back(p.xz());
        moved(p, vel, q, yaw)
    }
    /// Comme `within`, le camion et le décor vus de là aussi
    pub(crate) fn over<T>(&self, ground: &mut Ground, work: impl FnOnce(&mut Ground) -> T) -> T {
        if self.same() {
            return work(ground);
        }
        let there = ground.obstacles.iter().map(|o| self.obstacle(o)).collect();
        let here = std::mem::replace(&mut ground.obstacles, there);
        let out = self.within(|| work(ground));
        ground.obstacles = here;
        out
    }
    /// Calcule quelque chose comme si l'on était là
    pub(crate) fn within<T>(&self, work: impl FnOnce() -> T) -> T {
        let Some((_, l)) = self.0 else { return work() };
        let before = SEAT.replace(Some(l));
        let out = work();
        SEAT.set(before);
        out
    }
    /// De là vers le repère du jeu
    pub(crate) fn back(&self, p: Vec2) -> (Vec2, f32) {
        self.0.map_or((p, 0.0), |(f, l)| l.carry(p, &f))
    }
}

fn moved(p: &mut Vec3, vel: &mut Vec3, to: Vec2, yaw: f32) -> f32 {
    (p.x, p.z) = (to.x, to.y);
    *vel = Quat::from_rotation_y(yaw) * *vel;
    yaw
}

/// Un point calculé dans `View::within`, reporté dans le repère du jeu, et la
/// rotation à lui ajouter (ailleurs : inchangé)
pub(crate) fn settle(p: Vec2) -> (Vec2, f32) {
    match (SEAT.get(), shared()) {
        (Some(l), Some(f)) => l.carry(p, &f),
        _ => (p, 0.0),
    }
}

/// Pareil, pour une place entière
pub(crate) fn settled(mut tf: Transform) -> Transform {
    if SEAT.get().is_some() {
        let (p, yaw) = settle(tf.translation.xz());
        (tf.translation.x, tf.translation.z) = (p.x, p.y);
        tf.rotation = Quat::from_rotation_y(yaw) * tf.rotation;
    }
    tf
}

/// Pareil, pour un point et une direction qui y a cours
pub(crate) fn settled_dir(p: Vec3, dir: Vec3) -> (Vec3, Vec3) {
    if SEAT.get().is_none() {
        return (p, dir);
    }
    let (q, yaw) = settle(p.xz());
    (Vec3::new(q.x, p.y, q.y), Quat::from_rotation_y(yaw) * dir)
}

/// L'inverse : un point du jeu, vu de la voiture en cours de calcul
pub(crate) fn seen(p: Vec2) -> Vec2 {
    match (SEAT.get(), shared()) {
        (Some(l), Some(f)) => f.carry(p, &l).0,
        _ => p,
    }
}

/// Pareil, avec une direction
pub(crate) fn seen_dir(p: Vec2, dir: Vec2) -> (Vec2, Vec2) {
    match (SEAT.get(), shared()) {
        (Some(l), Some(f)) => {
            let (q, yaw) = f.carry(p, &l);
            (q, turned(dir, yaw))
        }
        _ => (p, dir),
    }
}

// ───────────────────────────── En réseau ─────────────────────────────
//
// Chaque PC a son repère, centré sur la voiture qu'il suit. Tout ce qui voyage
// passe donc par un repère fixe, le même chez tous. (`Net::my_state`, `remote`
// et `bot_states` restent dans celui-là.)

/// Le repère des messages : ses deux points extrêmes sont dans la poussière,
/// loin des routes et des pôles
fn shared_by_all(radius: f32) -> Frame {
    Frame { perch: Perch::new(Vec3::Z, Vec3::Y), at: Vec2::ZERO, radius }
}

/// Du repère en cours à celui des messages, avec la rotation à ajouter (hors de
/// la planète : inchangé)
pub(crate) fn to_wire(p: Vec2) -> (Vec2, f32) {
    current().map_or((p, 0.0), |f| f.carry(p, &shared_by_all(f.radius)))
}
/// L'inverse
pub(crate) fn from_wire(p: Vec2) -> (Vec2, f32) {
    current().map_or((p, 0.0), |f| shared_by_all(f.radius).carry(p, &f))
}

/// Un point et une direction (ou une vitesse)
pub(crate) fn to_wire_dir(p: Vec2, dir: Vec2) -> (Vec2, Vec2) {
    let (q, yaw) = to_wire(p);
    (q, turned(dir, yaw))
}
pub(crate) fn from_wire_dir(p: Vec2, dir: Vec2) -> (Vec2, Vec2) {
    let (q, yaw) = from_wire(p);
    (q, turned(dir, yaw))
}

/// Une place et une vitesse dans l'espace, selon l'une des deux règles
pub(crate) fn wired(way: fn(Vec2) -> (Vec2, f32), p: Vec3, vel: Vec3) -> (Vec3, Vec3) {
    let (q, yaw) = way(p.xz());
    (Vec3::new(q.x, p.y, q.y), Quat::from_rotation_y(yaw) * vel)
}

/// Une place entière, selon l'une des deux règles
pub(crate) fn wired_place(way: fn(Vec2) -> (Vec2, f32), tf: &Transform) -> Transform {
    if !on() {
        return *tf;
    }
    let (q, yaw) = way(tf.translation.xz());
    Transform { translation: Vec3::new(q.x, tf.translation.y, q.y), rotation: (Quat::from_rotation_y(yaw) * tf.rotation).normalize(), ..*tf }
}

impl Frame {
    /// Un obstacle reporté d'un repère à l'autre, avec son mouvement : il
    /// tourne autour du centre de la planète, d'un axe qui se retrouve d'après
    /// sa vitesse là où est la voiture
    pub(crate) fn carry_obstacle(&self, o: &mut Obstacle, to: &Frame) {
        let moves = o.lin_vel != Vec2::ZERO || o.angular_velocity != 0.0;
        let r = self.radius as f64;
        let spin = moves.then(|| {
            let v = o.velocity_at(self.at.x, self.at.y);
            to.perch.0.inverse() * (self.perch.0 * DVec3::new(v.y as f64 / r, -o.angular_velocity as f64, -v.x as f64 / r))
        });
        let yaw;
        (o.anchor, yaw) = self.carry(o.anchor, to);
        o.yaw += yaw;
        o.pivot = self.carry(o.pivot, to).0;
        if let Some(s) = spin {
            o.angular_velocity = -s.y as f32;
            let d = o.pivot - to.at;
            o.lin_vel = Vec2::new((-s.z * r) as f32, (s.x * r) as f32) + Vec2::new(-d.y, d.x) * o.angular_velocity;
        }
    }

    /// Point de la route (la même que `truck_frame`) à `off` mètres du milieu
    pub(crate) fn road_point(&self, u: f32, off: f32) -> Vec2 {
        let mut perch = road(u);
        perch.slide(Vec2::NEG_X * off, self.radius);
        self.flat(&perch).0
    }

    /// Le camion, le milieu de ses essieux arrière en `u`, `behind` mètres
    /// devant son bout arrière : ce bout, son cap, et ce milieu
    pub(crate) fn truck_pose(&self, u: f32, behind: f32) -> (Vec2, f32, Vec2) {
        let mut tail = road(u);
        tail.slide(Vec2::Y * behind, self.radius);
        let (anchor, yaw) = self.flat(&tail);
        (anchor, yaw, self.flat(&road(u)).0)
    }

    /// Le repère de la sphère sous un point à plat
    pub(crate) fn perch_at(&self, p: Vec2) -> Perch {
        let mut perch = self.perch;
        perch.slide(p - self.at, self.radius);
        perch
    }

    /// L'inverse : place à plat, et cap, d'un repère posé sur la sphère
    pub(crate) fn flat(&self, to: &Perch) -> (Vec2, f32) {
        let rel = self.perch.0.inverse() * to.0;
        let up = rel * DVec3::Y;
        let side = up.x.hypot(up.z);
        let far = side.atan2(up.y) * self.radius as f64;
        let step = if side > 1e-12 { Vec2::new((up.x / side * far) as f32, (up.z / side * far) as f32) } else { Vec2::ZERO };
        // (cap : ce qu'il reste à tourner une fois arrivé là-bas tout droit)
        let mut there = self.perch;
        there.slide(step, self.radius);
        let left = there.0.inverse() * to.0;
        (self.at + step, wrap_pi_f((2.0 * left.y.atan2(left.w)) as f32))
    }

    /// Un point à plat dans un repère, reporté à plat dans un autre : (place,
    /// rotation à ajouter)
    pub(crate) fn carry(&self, p: Vec2, to: &Frame) -> (Vec2, f32) {
        to.flat(&self.perch_at(p))
    }

    /// Distance (m, au sol) entre deux points à plat
    pub(crate) fn distance(&self, a: Vec2, b: Vec2) -> f32 {
        let (a, b) = (self.perch_at(a).0 * DVec3::Y, self.perch_at(b).0 * DVec3::Y);
        ((a.distance(b) * 0.5).min(1.0).asin() * 2.0 * self.radius as f64) as f32
    }

    pub(crate) fn place(&self, p: Vec2) -> Place {
        super::here(self.perch_at(p).up())
    }

    /// Un des cinq endroits de l'essai (voir `spot`) : 1 pôle nord, 2 pôle sud,
    /// 3 et 4 milieux des routes rouge et verte, 5 derrière le camion ; jamais
    /// dans le camion
    pub(crate) fn spot(&self, n: usize, ground: &Ground) -> (Vec2, f32) {
        let (up, ahead) = match n {
            2 => (Vec3::NEG_Y, Vec3::NEG_X),
            3 => (Vec3::X, Vec3::NEG_Y),
            4 => (Vec3::NEG_X, Vec3::Y),
            _ => (Vec3::Y, Vec3::X),
        };
        let mut perch = Perch::new(up, ahead);
        if let Some(truck) = ground.obstacles.first() {
            let middle = self.perch_at(truck.anchor + truck.forward() * super::display::MIDDLE);
            if n == 5 {
                perch = road(self.truck_uv(truck.anchor).0);
            }
            while perch.up().angle_between(middle.up()) * self.radius < 25.0 {
                perch.slide(Vec2::Y, self.radius);
            }
        }
        self.flat(&perch)
    }

    /// Réapparition : au pôle nord, tourné vers la route rouge
    pub(crate) fn respawn(&self, ground: &Ground) -> (Vec2, f32) {
        self.spot(1, ground)
    }

    /// Voiture remise sur ses roues : sur place, sauf dans le camion ou une
    /// borne (derrière le camion)
    pub(crate) fn upright(&self, ground: &Ground, p: Vec2, yaw: f32) -> (Vec2, f32) {
        if ground.obstacles.iter().any(|o| {
            let (u, v) = o.local(p.x, p.y);
            v.abs() < o.half_width + 2.0 && o.segments.iter().any(|s| u > s.u_start - 2.0 && u < s.u_end + 2.0)
        }) {
            return self.spot(5, ground);
        }
        (p, yaw)
    }

    /// Trajet du camion en `u` (radians depuis le pôle nord, par la route
    /// rouge) : comme `TrackLayout::frame`
    pub(crate) fn truck_frame(&self, u: f32) -> (Vec2, Vec2, Vec2, f32) {
        let (p, yaw) = self.flat(&road(u));
        let along = Vec2::new(-yaw.sin(), -yaw.cos());
        (p, along, Vec2::new(along.y, -along.x), 0.0)
    }

    /// Place d'un point le long de ce trajet, et écart (m)
    pub(crate) fn truck_uv(&self, p: Vec2) -> (f32, f32) {
        let up = self.perch_at(p).up();
        (up.x.atan2(up.y).rem_euclid(TAU), -up.z.clamp(-1.0, 1.0).asin() * self.radius)
    }

    /// Mouvement du camion en `u` : vitesse de son bout arrière `anchor`, et de
    /// rotation, telles que la vitesse soit exacte là où est la voiture (sinon
    /// elle glisserait peu à peu sur le plateau)
    pub(crate) fn truck_motion(&self, anchor: Vec2, speed: f32) -> (Vec2, f32) {
        // il tourne autour du centre de la planète, d'un axe fixe : -Z
        let spin = (self.perch.0.inverse() * DVec3::NEG_Z * (speed / self.radius) as f64).as_vec3();
        let here = spin.cross(Vec3::Y * self.radius).xz();
        let turn = -spin.y;
        let d = anchor - self.at;
        (here + Vec2::new(-d.y, d.x) * turn, turn)
    }
}

/// Repère posé sur le trajet du camion, tourné dans son sens
fn road(u: f32) -> Perch {
    let (s, c) = u.sin_cos();
    Perch::new(Vec3::new(s, c, 0.0), Vec3::new(c, -s, 0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(up: Vec3, ahead: Vec3) -> Frame {
        Frame { perch: Perch::new(up, ahead), at: Vec2::new(120.0, -45.0), radius: 250.0 }
    }

    /// À plat puis sur la sphère, et retour : même place, même cap
    #[test]
    fn aller_retour_entre_plat_et_sphere() {
        let f = at(Vec3::new(0.3, 0.7, -0.5), Vec3::X);
        for (x, z, yaw) in [(0.0, 0.0, 0.4), (3.0, -2.0, -1.0), (90.0, 40.0, 2.0), (-300.0, 200.0, 3.0), (0.0, 700.0, -2.5)] {
            let p = f.at + Vec2::new(x, z);
            let perch = f.perch_at(p);
            let turned = Perch(perch.0 * bevy::math::DQuat::from_rotation_y(yaw));
            let (q, y) = f.flat(&turned);
            assert!(q.distance(p) < 0.01 && wrap_pi_f(y - yaw as f32).abs() < 1e-3, "{p} {q} {yaw} {y}");
        }
    }

    /// Ce qui est posé par terre reste au même endroit de la planète pendant que
    /// la voiture fait un grand tour, image après image
    #[test]
    fn une_chose_posee_ne_bouge_pas() {
        let mut f = at(Vec3::X, Vec3::Y);
        let mut p = f.at + Vec2::new(14.0, -9.0);
        let start = f.perch_at(p).up();
        for k in 0..3600 {
            let a = k as f32 / 3600.0 * TAU;
            let step = Vec2::new(a.cos(), a.sin()) * 0.5;
            let mut next = f;
            next.perch.slide(step, f.radius);
            next.at += step;
            p = f.carry(p, &next).0;
            f = next;
        }
        let gap = f.perch_at(p).up().distance(start) * f.radius;
        assert!(gap < 0.05, "{gap} m");
    }

    /// Une voiture posée sur le plateau garde sa place pendant un tour complet
    #[test]
    fn le_plateau_emporte_la_voiture_sans_glisser() {
        let mut f = Frame { perch: road(0.0), at: Vec2::ZERO, radius: 250.0 };
        f.perch.slide(Vec2::new(1.0, 2.0), f.radius);
        let (speed, dt) = (15.0, 1.0 / 60.0);
        // (angle en double précision : ici, on ne mesure que la vitesse)
        let mut exact = 0.0_f64;
        let seen = |f: &Frame, u: f32| {
            let (s, off) = f.truck_uv(f.at);
            Vec2::new(wrap_pi_f(s - u) * f.radius, off)
        };
        let before = seen(&f, 0.0);
        for _ in 0..(TAU * f.radius / speed / dt) as usize {
            let u = exact as f32;
            let (v, w) = f.truck_motion(f.truck_frame(u).0, speed);
            let d = f.at - f.truck_frame(u).0;
            let step = (v + Vec2::new(-d.y, d.x) * w) * dt;
            f.perch.slide(step, f.radius);
            f.at += step;
            exact += (speed / f.radius * dt) as f64;
        }
        let u = exact as f32;
        assert!(before.distance(seen(&f, u)) < 0.05, "{before} {}", seen(&f, u));
    }

    /// Vu d'ailleurs : l'endroit d'où l'on regarde ne bouge pas, les distances
    /// y sont les vraies, et ce qu'on y fait revient au bon endroit
    #[test]
    fn vu_d_ailleurs_puis_reporte() {
        let f = at(Vec3::new(0.3, 0.7, -0.5), Vec3::X);
        for center in [Vec2::new(30.0, 8.0), Vec2::new(-200.0, 310.0), Vec2::new(500.0, 400.0)] {
            let l = Frame { perch: f.perch_at(center), at: center, radius: f.radius };
            let view = View(Some((f, l)));
            assert!(view.see(center).distance(center) < 1e-3 && view.turn(center).1.abs() < 1e-4);
            let near = center + Vec2::new(3.0, -4.0);
            let there = view.back(near).0;
            assert!((f.distance(center, there) - 5.0).abs() < 0.01, "{center} : {}", f.distance(center, there));
            assert!(view.see(there).distance(near) < 0.01);
        }
    }

    /// Le camion vu d'un autre endroit : même allure, là comme ici
    #[test]
    fn le_camion_vu_d_ailleurs_roule_a_la_meme_allure() {
        let f = at(Vec3::new(0.3, 0.7, -0.5), Vec3::X);
        for u in [0.5, 2.0, 4.0] {
            let (anchor, yaw, _) = f.truck_pose(u, 5.0);
            let (lin_vel, w) = f.truck_motion(anchor, 12.0);
            let o = Obstacle { anchor, yaw, pivot: anchor, lin_vel, angular_velocity: w, half_width: 1.0, segments: Vec::new(), base_y: 0.0, slope: 0.0, base_vy: 0.0, slope_rate: 0.0, carrier: true, passing: false };
            // (la voiture qui regarde est 6 m à côté du camion)
            let place = f.perch_at(anchor + Vec2::new(6.0, 0.0));
            let l = Frame { perch: place, at: Vec2::new(10.0, 20.0), radius: f.radius };
            let mut seen = o.clone();
            f.carry_obstacle(&mut seen, &l);
            let v = seen.velocity_at(seen.anchor.x, seen.anchor.y);
            assert!((v.length() - 12.0).abs() < 0.05 && v.normalize().dot(seen.forward()) > 0.999, "{u} : {v} {}", seen.forward());
        }
    }

    /// Le trajet du camion passe par les deux pôles, et se retrouve
    #[test]
    fn le_trajet_du_camion_se_retrouve() {
        let f = at(Vec3::new(0.5, 0.8, 0.1), Vec3::X);
        for k in 0..12 {
            let u = k as f32 * 0.5;
            let (p, along, side, _) = f.truck_frame(u);
            let (v, off) = f.truck_uv(p);
            assert!(wrap_pi_f(v - u).abs() < 1e-3 && off.abs() < 0.05, "{u} {v} {off}");
            assert!(wrap_pi_f(f.truck_uv(p + along).0 - u) > 0.0 && f.truck_uv(p + side).1 > 0.0);
        }
    }
}
