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

/// Le repère en cours (hors de la sphère : posé au pôle nord, sans usage)
pub(crate) fn frame() -> Frame {
    current().unwrap_or(Frame { perch: Perch::new(Vec3::Y, Vec3::X), at: Vec2::ZERO, radius: 250.0 })
}

fn current() -> Option<Frame> {
    NOW.read().map(|f| *f).unwrap_or_else(|e| *e.into_inner())
}

pub(super) fn set_frame(f: Option<Frame>) {
    match NOW.write() {
        Ok(mut now) => *now = f,
        Err(e) => *e.into_inner() = f,
    }
}

/// Courbure du sol pour l'affichage : (la voiture, le rayon) ; rien ailleurs
/// que sur la sphère
pub(crate) fn curve() -> Option<(Vec2, f32)> {
    current().map(|f| (f.at, f.radius))
}

/// De combien (m) le sol s'enfonce en ce point, vu de la voiture (0 ailleurs
/// que sur la sphère)
pub(crate) fn drop_at(p: Vec2) -> f32 {
    curve().map_or(0.0, |(at, radius)| p.distance_squared(at) / (2.0 * radius))
}

impl Frame {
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
        self.perch_at(a).up().angle_between(self.perch_at(b).up()) * self.radius
    }

    pub(crate) fn place(&self, p: Vec2) -> Place {
        super::here(self.perch_at(p).up())
    }

    /// Là où est la voiture, sans la tourner
    pub(crate) fn here(&self) -> (Vec3, f32) {
        (Vec3::new(self.at.x, 0.0, self.at.y), 0.0)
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
