//! Le « sol » au sens large : la piste et les obstacles posés dessus (le camion).

use crate::*;

// ───────────────────────── Obstacles (système générique) ─────────────────────────
//
// Un `Obstacle` est une plateforme orientée, posée quelque part sur la piste :
// une bande de largeur `half_width*2`, le long d'un axe `forward` partant
// d'un point `anchor`. Le long de cet axe (coordonnée `u`), une suite de
// `segments` décrit le profil de hauteur (sol -> rampe -> plateau...) ; chaque
// segment est aussi une vraie boîte pour les collisions (voir
// `physics/colliders.rs`). C'est volontairement générique
// pour accueillir d'autres obstacles plus tard sans retoucher cette logique.

#[derive(Clone)]
pub(crate) struct ObstacleSegment {
    pub(crate) u_start: f32,
    pub(crate) u_end: f32,
    /// Étendue latérale du segment (v), dans [-half_width, half_width] :
    /// permet des segments étroits, comme les deux rampes du camion.
    pub(crate) v_min: f32,
    pub(crate) v_max: f32,
    pub(crate) h_start: f32,
    pub(crate) h_end: f32, // hauteur interpolée linéairement entre les deux bouts
    /// Épaisseur du bloc sous son dessus : un point plus bas que ça passe
    /// dessous (sous une planche soulevée, par exemple)
    pub(crate) thickness: f32,
    /// Vrai bloc qui arrête les voitures (boîte de collision) ; faux pour un
    /// simple sol surélevé, comme la plateforme et les rampes de la station,
    /// sur lequel on monte sans à-coup
    pub(crate) solid: bool,
    /// Bloc caché sous une planche (tremplin) : il n'arrête une voiture que
    /// par les côtés et par l'arrière. Son dessus et son avant, sous la
    /// surface où l'on roule, ne comptent pas : ils feraient des marches.
    pub(crate) inside: bool,
}

#[derive(Clone)]
pub(crate) struct Obstacle {
    pub(crate) anchor: Vec2,
    pub(crate) yaw: f32,
    pub(crate) half_width: f32,
    pub(crate) segments: Vec<ObstacleSegment>,
    /// Vitesse angulaire de l'obstacle, s'il tourne en continu autour du
    /// centre de la piste (0 s'il est immobile). On en déduit la vitesse
    /// EXACTE en tout point de l'obstacle (pas seulement à son pivot) via
    /// v(x,z) = angular_velocity * (-z, x) : un point éloigné du pivot (par
    /// exemple l'avant du plateau) ne va pas tout à fait dans la même
    /// direction que le pivot lui-même, et utiliser une seule vitesse pour
    /// tout l'obstacle provoquait une lente glissade lors de nos premiers
    /// essais.
    pub(crate) angular_velocity: f32,
    /// Vitesse (m/s) du point `pivot` : avec `angular_velocity`, elle donne
    /// la vitesse de n'importe quel point de l'obstacle (voir `velocity_at`)
    pub(crate) lin_vel: Vec2,
    pub(crate) pivot: Vec2,
    /// Hauteur absolue (monde) de l'obstacle à u = 0, et sa pente le long de
    /// u : un obstacle peut ainsi être incliné (le camion qui chevauche une
    /// bosse). La hauteur de chaque segment s'ajoute à cette ligne de base.
    pub(crate) base_y: f32,
    pub(crate) slope: f32,
    /// Vitesse verticale de la ligne de base (m/s) et vitesse de variation de
    /// la pente : le plateau du camion monte et descend sur les bosses, et ce
    /// mouvement doit compter dans les contacts (sinon il "lance" la voiture)
    pub(crate) base_vy: f32,
    pub(crate) slope_rate: f32,
    /// Il emporte ce qui est posé dessus (le camion) ; faux pour un décor
    /// fixe comme la station essence
    pub(crate) carrier: bool,
    /// Posé là le temps d'un événement (la borne d'essence)
    pub(crate) passing: bool,
}

impl Obstacle {
    /// Vitesse horizontale exacte d'un point de l'obstacle (translation du
    /// pivot + rotation autour de lui ; même sens de rotation que l'anneau)
    pub(crate) fn velocity_at(&self, x: f32, z: f32) -> Vec2 {
        let d = Vec2::new(x, z) - self.pivot;
        self.lin_vel + Vec2::new(-d.y, d.x) * self.angular_velocity
    }
    /// Vitesse verticale du dessus de l'obstacle en (x, z)
    pub(crate) fn vertical_velocity_at(&self, x: f32, z: f32) -> f32 {
        let (u, _) = self.local(x, z);
        self.base_vy + self.slope_rate * u
    }
    pub(crate) fn forward(&self) -> Vec2 {
        Vec2::new(-self.yaw.sin(), -self.yaw.cos())
    }
    pub(crate) fn right(&self) -> Vec2 {
        let f = self.forward();
        Vec2::new(-f.y, f.x)
    }
    /// Convertit une position monde (x, z) en coordonnées locales (u, v) de l'obstacle.
    pub(crate) fn local(&self, x: f32, z: f32) -> (f32, f32) {
        // (planète, loin de la voiture suivie : vu de ce point ; bien plus loin
        // que le camion n'est long, inutile)
        let p = Vec2::new(x, z);
        if crate::sphere::on() && self.anchor.distance_squared(p) < 80.0 * 80.0 {
            let (anchor, yaw) = crate::sphere::around_far(p).turn(self.anchor);
            let (s, c) = (self.yaw + yaw).sin_cos();
            let d = p - anchor;
            return (d.dot(Vec2::new(-s, -c)), d.dot(Vec2::new(c, -s)));
        }
        let d = p - self.anchor;
        (d.dot(self.forward()), d.dot(self.right()))
    }
    /// Le point (x, z) est-il sous l'emprise de l'obstacle, vu de dessus ?
    /// (entre les rampes et sous le plateau compris)
    pub(crate) fn covers(&self, x: f32, z: f32) -> bool {
        let (u, v) = self.local(x, z);
        let u0 = self.segments.iter().map(|s| s.u_start).fold(f32::INFINITY, f32::min);
        let u1 = self.segments.iter().map(|s| s.u_end).fold(f32::NEG_INFINITY, f32::max);
        v.abs() <= self.half_width && u >= u0 && u <= u1
    }
    /// Le point (x, y, z) est-il dans l'un des blocs de l'obstacle ?
    pub(crate) fn solid_at(&self, x: f32, z: f32, y: f32) -> bool {
        let (u, v) = self.local(x, z);
        self.segments.iter().any(|seg| {
            if u < seg.u_start || u > seg.u_end || v < seg.v_min || v > seg.v_max {
                return false;
            }
            let span = (seg.u_end - seg.u_start).max(0.001);
            let t = ((u - seg.u_start) / span).clamp(0.0, 1.0);
            let top = self.base_y + self.slope * u + seg.h_start + (seg.h_end - seg.h_start) * t;
            y <= top && y >= top - seg.thickness
        })
    }
    /// Pente (montée par mètre, dans les directions x et z du monde) du dessus
    /// d'un décor fixe en (x, z) ; zéro à plat ou hors de l'emprise
    pub(crate) fn gradient_at(&self, x: f32, z: f32) -> Vec2 {
        let (u, v) = self.local(x, z);
        self.segments
            .iter()
            .find(|s| !s.inside && s.h_start != s.h_end && u >= s.u_start && u <= s.u_end && v >= s.v_min && v <= s.v_max)
            .map_or(Vec2::ZERO, |s| self.forward() * ((s.h_end - s.h_start) / (s.u_end - s.u_start).max(0.001)))
    }
    /// Hauteur ABSOLUE du dessus de l'obstacle en (x, z), ou None si ce point
    /// est hors de son emprise.
    pub(crate) fn top_at(&self, x: f32, z: f32) -> Option<f32> {
        let (u, v) = self.local(x, z);
        if v.abs() > self.half_width {
            return None;
        }
        // Plusieurs segments peuvent se chevaucher (deux rampes côte à côte) :
        // on garde le plus haut à cet endroit.
        let mut best: Option<f32> = None;
        for seg in &self.segments {
            // (décor fixe : un bloc en hauteur, comme l'auvent de la station,
            // n'est pas un sol : on passe dessous)
            if !self.carrier && seg.h_start.min(seg.h_end) - seg.thickness > 0.5 {
                continue;
            }
            if u >= seg.u_start && u <= seg.u_end && v >= seg.v_min && v <= seg.v_max {
                let span = (seg.u_end - seg.u_start).max(0.001);
                let t = ((u - seg.u_start) / span).clamp(0.0, 1.0);
                let h = seg.h_start + (seg.h_end - seg.h_start) * t;
                let top = self.base_y + self.slope * u + h;
                best = Some(best.map_or(top, |b: f32| b.max(top)));
            }
        }
        best
    }
}

/// Tout ce qui fait le sol : le terrain déformable de la piste + les
/// obstacles posés dessus (le camion...).
#[derive(Resource)]
pub(crate) struct Ground {
    pub(crate) obstacles: Vec<Obstacle>,
    pub(crate) terrain: Terrain,
}

impl Ground {
    /// Hauteur du sol qui ne bouge pas : la piste, ou le dessus d'un décor
    /// fixe (station, tremplin), mais jamais le camion. Pour ce qui reste
    /// posé là : traces de pneus, mines, flaques d'huile.
    /// (par-dessus les boosters, qui sont collés au sol)
    pub(crate) fn fixed_height(&self, x: f32, z: f32) -> f32 {
        self.bare_height(x, z) + boost_pad_lift(&self.terrain.layout, Vec2::new(x, z))
    }
    /// Pareil, sous les boosters
    pub(crate) fn bare_height(&self, x: f32, z: f32) -> f32 {
        self.obstacles.iter().filter(|o| !o.carrier).filter_map(|o| o.top_at(x, z)).fold(self.terrain.height(x, z), f32::max)
    }
}

/// Hauteur du sol à une position donnée, piste ET obstacles compris. C'est la
/// fonction à utiliser partout à la place de `track_height` seule, pour que
/// la suspension des voitures réagisse aussi à ce qui est posé sur la piste.
pub(crate) fn ground_height_at(ground: &Ground, x: f32, z: f32) -> f32 {
    ground_support_at(ground, x, z).0
}

/// Comme `ground_height_at`, mais renvoie en plus la vitesse de l'obstacle
/// qui porte le sol à cet endroit (ZERO si c'est juste la piste, immobile).
/// Sert à faire avancer avec lui tout ce qui est posé dessus (ex. une
/// voiture arrêtée sur le plateau d'un camion en mouvement).
/// Le 3e élément est la vitesse de rotation (rad/s) de cet obstacle autour
/// du centre de la piste : un objet posé dessus doit aussi tourner avec lui.
pub(crate) fn ground_support_at(ground: &Ground, x: f32, z: f32) -> (f32, Vec2, f32) {
    let mut best_h = ground.terrain.height(x, z);
    let mut best_vel = Vec2::ZERO;
    let mut best_ang = 0.0_f32;
    for obs in &ground.obstacles {
        if let Some(top) = obs.top_at(x, z) {
            if top > best_h {
                best_h = top;
                // Vitesse réelle au point (x, z) précis, pas seulement au pivot.
                best_vel = obs.velocity_at(x, z);
                best_ang = obs.angular_velocity;
            }
        }
    }
    (best_h, best_vel, best_ang)
}

/// Comme `ground_support_at`, pour un point à la hauteur `y` : un obstacle
/// ne compte que si le point n'est pas passé SOUS lui (sous une planche
/// soulevée, le sol est la piste, pas le dessus de la planche).
/// Le 3e élément dit si ce sol est un obstacle (le camion), même immobile.
pub(crate) fn ground_support_at_y(ground: &Ground, x: f32, z: f32, y: f32) -> (f32, Vec2, bool) {
    let mut best_h = ground.terrain.height(x, z);
    let mut best_vel = Vec2::ZERO;
    let mut on_obstacle = false;
    for obs in &ground.obstacles {
        let (u, v) = obs.local(x, z);
        if v.abs() > obs.half_width {
            continue;
        }
        for seg in &obs.segments {
            if u < seg.u_start || u > seg.u_end || v < seg.v_min || v > seg.v_max {
                continue;
            }
            let span = (seg.u_end - seg.u_start).max(0.001);
            let t = ((u - seg.u_start) / span).clamp(0.0, 1.0);
            let top = obs.base_y + obs.slope * u + seg.h_start + (seg.h_end - seg.h_start) * t;
            if y < top - seg.thickness {
                continue; // le point est dessous
            }
            if top > best_h {
                best_h = top;
                best_vel = obs.velocity_at(x, z);
                // (seul ce qui emporte les voitures compte : le camion)
                on_obstacle = obs.carrier;
            }
        }
    }
    (best_h, best_vel, on_obstacle)
}

/// Vitesse verticale du sol en (x, z) : celle du dessus de l'obstacle qui
/// porte ce point (plateau du camion qui monte ou descend), 0 sur la piste
pub(crate) fn ground_vertical_velocity(ground: &Ground, x: f32, z: f32) -> f32 {
    let terrain = ground.terrain.height(x, z);
    let mut best = (terrain, 0.0);
    for obs in &ground.obstacles {
        if let Some(top) = obs.top_at(x, z) {
            if top > best.0 {
                best = (top, obs.vertical_velocity_at(x, z));
            }
        }
    }
    best.1
}
