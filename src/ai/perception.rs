//! Ce que voit un PNJ : une photo du monde prise une fois par image et
//! partagée par tous les PNJ (voitures, camion, roquettes, huile).

use crate::*;

/// Une voiture telle qu'un PNJ la voit
#[derive(Clone, Copy, Debug)]
pub(crate) struct CarView {
    pub(crate) entity: Entity,
    /// Modes en équipe : son équipe, et si elle porte la balle
    pub(crate) team: Option<u8>,
    pub(crate) has_ball: bool,
    pub(crate) pos2: Vec2,
    pub(crate) vel2: Vec2,
    /// Avant de la voiture (vu de dessus)
    pub(crate) fwd: Vec2,
    pub(crate) hp: i32,
    pub(crate) dead: bool,
    /// Invulnérable : les roquettes la traversent, pas de collision
    pub(crate) immune: bool,
    /// Sous bouclier : inutile de l'attaquer
    pub(crate) shielded: bool,
    /// Sous booster (une charge dangereuse si elle nous vise)
    pub(crate) boosting: bool,
    pub(crate) flipped: bool,
    /// Sur le camion (rampes ou plateau)
    pub(crate) on_truck: bool,
    /// Garée sur le plateau (en train de se soigner)
    pub(crate) on_bed: bool,
}

impl CarView {
    /// Un adversaire : une autre voiture, sauf celles de son équipe
    pub(crate) fn foe_of(&self, me: &CarView) -> bool {
        self.entity != me.entity && !(me.team.is_some() && self.team == me.team)
    }
}

/// Le camion, dans son propre repère : u le long de son avant (0 = arrière
/// des rampes), v vers sa droite
#[derive(Clone, Copy, Debug)]
pub(crate) struct TruckView {
    pub(crate) anchor: Vec2,
    pub(crate) fwd: Vec2,
    pub(crate) right: Vec2,
    pub(crate) angular_velocity: f32,
    pub(crate) lin_vel: Vec2,
    pub(crate) pivot: Vec2,
    /// Bout des rampes (u le plus en arrière)
    pub(crate) u_tip: f32,
    pub(crate) bed_start: f32,
    pub(crate) bed_end: f32,
    /// Avant de la cabine
    pub(crate) u_end: f32,
    pub(crate) half_width: f32,
}

impl TruckView {
    pub(crate) fn from_obstacle(obs: &Obstacle) -> Self {
        let u_tip = obs.segments.iter().map(|s| s.u_start).fold(0.0_f32, f32::min);
        let u_end = obs.segments.iter().map(|s| s.u_end).fold(0.0_f32, f32::max);
        TruckView {
            anchor: obs.anchor,
            fwd: obs.forward(),
            right: obs.right(),
            angular_velocity: obs.angular_velocity,
            lin_vel: obs.lin_vel,
            pivot: obs.pivot,
            u_tip,
            bed_start: TRUCK_RAMP_LEN,
            bed_end: TRUCK_RAMP_LEN + TRUCK_BED_LEN,
            u_end,
            half_width: obs.half_width,
        }
    }

    pub(crate) fn local(&self, p: Vec2) -> (f32, f32) {
        let d = p - self.anchor;
        (d.dot(self.fwd), d.dot(self.right))
    }

    pub(crate) fn world(&self, u: f32, v: f32) -> Vec2 {
        self.anchor + self.fwd * u + self.right * v
    }

    /// Vitesse du camion à un point (il avance en tournant)
    pub(crate) fn vel_at(&self, p: Vec2) -> Vec2 {
        let d = p - self.pivot;
        self.lin_vel + Vec2::new(-d.y, d.x) * self.angular_velocity
    }

    /// Vitesse d'avancement du camion
    pub(crate) fn speed(&self) -> f32 {
        self.vel_at(self.world((self.u_tip + self.u_end) * 0.5, 0.0)).length()
    }

    /// Centre de la voiture où elle tient entière sur le plateau
    pub(crate) fn park_u(&self) -> f32 {
        (self.bed_start + self.bed_end) * 0.5
    }
}

/// Photo du monde pour les PNJ
#[derive(Default)]
pub(crate) struct Perception {
    pub(crate) cars: Vec<CarView>,
    pub(crate) truck: Option<TruckView>,
    /// Roquettes en vol : (identifiant, position, direction)
    pub(crate) rockets: Vec<(u32, Vec2, Vec2)>,
    pub(crate) oil: Vec<Vec2>,
    /// Mines posées sur la piste
    pub(crate) mines: Vec<Vec2>,
    /// Règle de victoire du mode
    pub(crate) win: Option<WinRule>,
    /// Places de station libres : milieu, sens de la voiture garée
    pub(crate) bays: Vec<(Vec2, Vec2)>,
    /// La balle ou le baril, quand il est libre
    pub(crate) ball: Option<Vec2>,
    /// Cases de 1 m bouchées par la fumée (objet)
    pub(crate) smoke: HashSet<IVec2>,
}

impl Perception {
    /// Le même monde, vu d'un PNJ (planète : dans un repère centré sur lui).
    /// `truck` : le camion, vu de là
    pub(crate) fn seen_from(&self, view: &crate::sphere::View, truck: Option<TruckView>) -> Perception {
        let see = |v: &[Vec2]| v.iter().map(|p| view.see(*p)).collect();
        Perception {
            cars: self
                .cars
                .iter()
                .map(|c| {
                    let (pos2, vel2) = view.see_dir(c.pos2, c.vel2);
                    CarView { pos2, vel2, fwd: view.see_dir(c.pos2, c.fwd).1, ..*c }
                })
                .collect(),
            truck,
            rockets: self
                .rockets
                .iter()
                .map(|(id, p, d)| {
                    let (p, d) = view.see_dir(*p, *d);
                    (*id, p, d)
                })
                .collect(),
            oil: see(&self.oil),
            mines: see(&self.mines),
            win: self.win,
            bays: self.bays.iter().map(|(p, d)| view.see_dir(*p, *d)).collect(),
            ball: self.ball.map(|p| view.see(p)),
            smoke: self.smoke.clone(),
        }
    }

    /// Trop de fumée entre ces deux points pour se voir ?
    pub(crate) fn hidden(&self, a: Vec2, b: Vec2) -> bool {
        if self.smoke.is_empty() {
            return false;
        }
        // (planète : les cases de fumée sont dans le repère du jeu)
        let (a, b) = (crate::sphere::settle(a).0, crate::sphere::settle(b).0);
        let n = (a.distance(b) * 2.0).ceil().max(1.0) as i32;
        let thick = (0..=n).filter(|k| self.smoke.contains(&a.lerp(b, *k as f32 / n as f32).floor().as_ivec2())).count();
        thick >= 3 // 1,5 m de fumée
    }
    pub(crate) fn car(&self, e: Entity) -> Option<&CarView> {
        self.cars.iter().find(|c| c.entity == e)
    }
}

/// La voiture est-elle sur le camion (et garée sur le plateau) ?
pub(crate) fn truck_contact(truck: Option<&TruckView>, ground: &Ground, pos: Vec3) -> (bool, bool) {
    let Some(t) = truck else { return (false, false) };
    let p = pos.xz();
    let (u, v) = t.local(p);
    let above = pos.y > ground.terrain.height(p.x, p.y) + 0.45;
    let on = above && u > t.u_tip - 0.5 && u < t.u_end && v.abs() < t.half_width + 0.3;
    let bed = on && u > t.bed_start + 0.6 && u < t.bed_end - 0.6;
    (on, bed)
}
