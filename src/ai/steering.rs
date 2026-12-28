//! Outils de conduite des PNJ : repérage sur la piste, viser un point,
//! tenir une vitesse. Purement géométrique, sans état.

use crate::*;

/// Position `u` d'un point le long de la piste (sens de la course : croissant ;
/// sur l'anneau de base, c'est l'angle autour du centre)
pub(crate) fn track_angle(p: Vec2) -> f32 {
    track_uv(p).0
}

/// Point de la piste en `u` (le long) et `r` (en travers)
pub(crate) fn track_point(angle: f32, radius: f32) -> Vec2 {
    layout().point(angle, radius)
}

/// Angle ramené dans (-PI, PI]
pub(crate) fn wrap_pi(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// Distance le long de la piste (au rayon moyen) de `from` à `to`, positive
/// si `to` est devant dans le sens de la course, dans [0, tour complet)
pub(crate) fn arc_ahead(from: Vec2, to: Vec2) -> f32 {
    let d = (track_angle(to) - track_angle(from)).rem_euclid(TAU);
    d * mid_r()
}

/// Comme `arc_ahead`, mais signée : dans (-demi-tour, demi-tour]
pub(crate) fn arc_signed(from: Vec2, to: Vec2) -> f32 {
    wrap_pi(track_angle(to) - track_angle(from)) * mid_r()
}

/// Angle signé (radians) entre la direction `fwd` et la direction `dir`
/// (vues de dessus) : positif si `dir` est à gauche
pub(crate) fn signed_angle(fwd: Vec2, dir: Vec2) -> f32 {
    // gauche de l'avant (x, z) = (z, -x) (repère main droite, Y en haut)
    let left = Vec2::new(fwd.y, -fwd.x);
    dir.dot(left).atan2(dir.dot(fwd))
}

/// Coup de volant pour aller vers `target` (-1..1, positif = gauche).
/// En marche arrière, le volant s'inverse.
pub(crate) fn steer_towards(pos: Vec2, fwd: Vec2, target: Vec2, gain: f32, reversing: bool) -> f32 {
    let dir = (target - pos).normalize_or_zero();
    if dir == Vec2::ZERO {
        return 0.0;
    }
    let a = if reversing { signed_angle(-fwd, dir) } else { signed_angle(fwd, dir) };
    let s = (a * gain).clamp(-1.0, 1.0);
    if reversing {
        -s
    } else {
        s
    }
}

/// Accélérateur / frein pour tenir une vitesse (m/s, le long de l'avant ;
/// négative = marche arrière), avec une petite zone morte
pub(crate) fn speed_control(current: f32, target: f32, deadband: f32) -> (bool, bool) {
    if target >= 0.0 {
        if current < target - deadband {
            (true, false)
        } else if current > target + deadband * 3.0 + 2.0 {
            (false, true)
        } else {
            (false, false)
        }
    } else if current > target + deadband {
        (false, true) // frein puis marche arrière
    } else if current < target - deadband * 3.0 {
        (true, false)
    } else {
        (false, false)
    }
}

/// Le segment `from` → `from + dir * len` sort-il de la piste (murs) ?
/// Renvoie la distance parcourue avant le premier mur.
pub(crate) fn ray_to_wall(from: Vec2, dir: Vec2) -> f32 {
    // on avance le long du rayon jusqu'à sortir de la piste
    let lay = layout();
    if lay.open {
        return f32::MAX;
    }
    let (lo, hi) = (lay.inner_r() + 0.2, lay.outer_r() - 0.2);
    // (piste retouchée au pinceau : le bord vient de la grille de peinture)
    let outside = |p: Vec2| {
        if lay.mask.as_ref().is_some_and(|m| m.touched(p)) {
            return lay.edge_distance(p) > -0.2;
        }
        let r = lay.uv(p).1;
        r < lo || r > hi
    };
    let mut t = 0.0;
    while t < 80.0 {
        t += 1.0;
        if outside(from + dir * t) {
            // (affinage au demi-mètre)
            return if outside(from + dir * (t - 0.5)) { t - 0.5 } else { t };
        }
    }
    f32::MAX
}

/// Petit générateur pseudo-aléatoire (0..1), propre à chaque PNJ
pub(crate) fn bot_rand(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed >> 8) as f32 / (1u32 << 24) as f32
}
