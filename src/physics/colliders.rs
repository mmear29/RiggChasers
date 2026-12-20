//! Collisions entre boîtes orientées (OBB, « oriented bounding box ») : la
//! caisse, le toit et les roues d'une voiture contre le plateau, la cabine et
//! les planches du camion, contre les autres voitures et contre les murs.
//!
//! Chaque contact est résolu par une impulsion (la vitesse qui rentre dans
//! l'autre objet est annulée net, avec un petit rebond et du frottement) et
//! la voiture est ressortie de l'autre objet. Comme la physique avance par
//! petits pas (1/12 d'image), rien ne peut passer à travers, même à pleine
//! vitesse : à 40 m/s, la voiture avance de 5 cm par pas, bien moins que
//! l'épaisseur d'une planche.

use crate::*;

/// Une boîte orientée : centre, trois axes (unitaires, en monde) et demi-tailles
#[derive(Clone, Copy, Debug)]
pub(crate) struct Obb {
    pub(crate) center: Vec3,
    pub(crate) axes: [Vec3; 3],
    pub(crate) half: Vec3,
}

impl Obb {
    /// Boîte décrite dans le repère d'un objet (centre et demi-tailles locaux),
    /// placée dans le monde par `origin` + `rot`
    pub(crate) fn from_local(origin: Vec3, rot: Quat, center: Vec3, half: Vec3) -> Self {
        Obb { center: origin + rot * center, axes: [rot * Vec3::X, rot * Vec3::Y, rot * Vec3::Z], half }
    }

    pub(crate) fn vertices(&self) -> [Vec3; 8] {
        let [a, b, c] = self.axes;
        let h = self.half;
        let mut out = [Vec3::ZERO; 8];
        for (i, v) in out.iter_mut().enumerate() {
            let sx = if i & 1 == 0 { -1.0 } else { 1.0 };
            let sy = if i & 2 == 0 { -1.0 } else { 1.0 };
            let sz = if i & 4 == 0 { -1.0 } else { 1.0 };
            *v = self.center + a * (h.x * sx) + b * (h.y * sy) + c * (h.z * sz);
        }
        out
    }

    /// Demi-longueur de la boîte projetée sur un axe
    fn radius_on(&self, axis: Vec3) -> f32 {
        self.half.x * self.axes[0].dot(axis).abs()
            + self.half.y * self.axes[1].dot(axis).abs()
            + self.half.z * self.axes[2].dot(axis).abs()
    }

    /// Point de la boîte le plus loin dans une direction
    fn support(&self, dir: Vec3) -> Vec3 {
        let mut p = self.center;
        for i in 0..3 {
            p += self.axes[i] * (self.half[i] * self.axes[i].dot(dir).signum());
        }
        p
    }

    fn contains(&self, p: Vec3, margin: f32) -> bool {
        let d = p - self.center;
        (0..3).all(|i| d.dot(self.axes[i]).abs() <= self.half[i] + margin)
    }

    /// Rayon de la sphère qui englobe la boîte (test rapide)
    fn bound(&self) -> f32 {
        self.half.length()
    }
}

/// Test de séparation (SAT) entre deux boîtes. Si elles se chevauchent :
/// direction dans laquelle sortir A de B (unitaire, de B vers A) et de combien.
pub(crate) fn obb_overlap(a: &Obb, b: &Obb) -> Option<(Vec3, f32)> {
    let d = a.center - b.center;
    if d.length() > a.bound() + b.bound() {
        return None;
    }
    let mut best_n = Vec3::Y;
    let mut best = f32::MAX;
    let mut test = |axis: Vec3, bias: f32| -> bool {
        let len = axis.length();
        if len < 1e-3 {
            return true; // arêtes parallèles : axe sans intérêt
        }
        let n = axis / len;
        let overlap = a.radius_on(n) + b.radius_on(n) - d.dot(n).abs();
        if overlap <= 0.0 {
            return false;
        }
        // (les axes d'arêtes sont légèrement défavorisés : on préfère sortir
        // par une face, plus stable)
        if overlap * bias < best {
            best = overlap * bias;
            best_n = if d.dot(n) >= 0.0 { n } else { -n };
        }
        true
    };
    for i in 0..3 {
        if !test(a.axes[i], 1.0) || !test(b.axes[i], 1.0) {
            return None;
        }
    }
    for i in 0..3 {
        for j in 0..3 {
            if !test(a.axes[i].cross(b.axes[j]), 1.15) {
                return None;
            }
        }
    }
    // profondeur réelle le long de l'axe retenu
    let depth = a.radius_on(best_n) + b.radius_on(best_n) - d.dot(best_n).abs();
    Some((best_n, depth))
}

/// Point de contact approximatif : moyenne des coins de chaque boîte qui
/// sont dans l'autre, ou, à défaut (arête contre arête), entre les deux
/// points les plus avancés.
pub(crate) fn contact_point(a: &Obb, b: &Obb, n: Vec3) -> Vec3 {
    let mut sum = Vec3::ZERO;
    let mut count = 0;
    for v in a.vertices() {
        if b.contains(v, 0.02) {
            sum += v;
            count += 1;
        }
    }
    for v in b.vertices() {
        if a.contains(v, 0.02) {
            sum += v;
            count += 1;
        }
    }
    if count > 0 {
        sum / count as f32
    } else {
        (a.support(-n) + b.support(n)) / 2.0
    }
}

/// Boîte d'un segment d'obstacle (plateau, cabine ou planche du camion) : son
/// dessus suit la ligne du segment (pente comprise), son épaisseur part vers
/// le bas, perpendiculairement.
pub(crate) fn segment_box(obs: &Obstacle, seg: &ObstacleSegment) -> Obb {
    let r3 = Vec3::new(obs.right().x, 0.0, obs.right().y);
    let top = |u: f32, h: f32| {
        let p = obs.anchor + obs.forward() * u;
        Vec3::new(p.x, obs.base_y + obs.slope * u + h, p.y)
    };
    let p0 = top(seg.u_start, seg.h_start);
    let p1 = top(seg.u_end, seg.h_end);
    let along = p1 - p0;
    let len = along.length().max(1e-3);
    let a = along / len;
    let n = r3.cross(a).normalize(); // vers le haut
    let v_mid = (seg.v_min + seg.v_max) / 2.0;
    let center = (p0 + p1) / 2.0 + r3 * v_mid - n * (seg.thickness / 2.0);
    Obb { center, axes: [a, r3, n], half: Vec3::new(len / 2.0, (seg.v_max - seg.v_min) / 2.0, seg.thickness / 2.0) }
}

/// Vitesse d'un point d'obstacle (le camion tourne autour du centre de la
/// piste et sa caisse monte ou descend)
pub(crate) fn obstacle_velocity_at(obs: &Obstacle, p: Vec3) -> Vec3 {
    let h = obs.velocity_at(p.x, p.z);
    Vec3::new(h.x, obs.vertical_velocity_at(p.x, p.z), h.y)
}

/// Le corps qu'on fait réagir à un contact : la voiture simulée sur cette
/// machine (masse 1, inertie `INERTIA` dans son repère)
pub(crate) struct ContactBody<'a> {
    pub(crate) com: &'a mut Vec3,
    pub(crate) v: &'a mut Vec3,
    pub(crate) w: &'a mut Vec3,
    pub(crate) rot: Quat,
}

impl ContactBody<'_> {
    fn inv_inertia(&self, t: Vec3) -> Vec3 {
        let tl = self.rot.inverse() * t;
        self.rot * Vec3::new(tl.x / INERTIA.v3().x, tl.y / INERTIA.v3().y, tl.z / INERTIA.v3().z)
    }

    /// Résout un contact au point `p`, de normale `n` (vers la voiture) et de
    /// profondeur `depth`, contre un objet qui bouge à `other_vel`. `share` :
    /// part du contact prise en charge (1 contre un objet fixe ou le camion,
    /// 1/2 contre une autre voiture qui fait de même de son côté).
    /// `glide` : contact « par en dessous » sur une surface où l'on roule
    /// (bas de caisse qui frôle une rampe) : ni rebond ni frottement, la
    /// voiture glisse dessus au lieu d'être freinée net comme par une marche.
    /// Renvoie la vitesse d'approche et la vitesse de glissement d'avant le choc.
    pub(crate) fn resolve(&mut self, p: Vec3, n: Vec3, depth: f32, other_vel: Vec3, share: f32, glide: bool) -> (f32, Vec3) {
        let r = p - *self.com;
        let vp = *self.v + self.w.cross(r) - other_vel;
        let vn = vp.dot(n);
        let slide = vp - n * vn;
        if vn < 0.0 {
            let k = 1.0 + n.dot(self.inv_inertia(r.cross(n)).cross(r));
            let restitution = if glide { 0.0 } else { CONTACT_RESTITUTION.get() };
            let friction = if glide { CONTACT_GLIDE_FRICTION.get() } else { CONTACT_FRICTION.get() };
            let j = -(1.0 + restitution) * vn / k * share;
            *self.v += n * j;
            *self.w += self.inv_inertia(r.cross(n * j));
            // frottement (au plus `CONTACT_FRICTION` fois la poussée)
            let vp2 = *self.v + self.w.cross(r) - other_vel;
            let vt = vp2 - n * vp2.dot(n);
            let vt_len = vt.length();
            if vt_len > 1e-4 {
                let t = vt / vt_len;
                let kt = 1.0 + t.dot(self.inv_inertia(r.cross(t)).cross(r));
                let jt = (vt_len / kt).min(friction * j);
                *self.v -= t * jt;
                *self.w -= self.inv_inertia(r.cross(t * jt));
            }
        }
        // on ressort la voiture de l'autre objet
        *self.com += n * ((depth - CONTACT_SLOP.get()).max(0.0) * CONTACT_PUSH.get() * share);
        ((-vn).max(0.0), slide)
    }
}
