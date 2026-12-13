//! Outils de conduite des PNJ : repérage sur l'anneau, viser un point,
//! tenir une vitesse. Purement géométrique, sans état.

use crate::*;

/// Angle d'un point autour du centre de la piste (sens de la course : croissant)
pub(crate) fn track_angle(p: Vec2) -> f32 {
    p.y.atan2(p.x)
}

/// Point de la piste à un angle et un rayon donnés
pub(crate) fn track_point(angle: f32, radius: f32) -> Vec2 {
    Vec2::new(angle.cos(), angle.sin()) * radius
}

/// Angle ramené dans (-PI, PI]
pub(crate) fn wrap_pi(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// Distance le long de la piste (au rayon moyen) de `from` à `to`, positive
/// si `to` est devant dans le sens de la course, dans [0, tour complet)
pub(crate) fn arc_ahead(from: Vec2, to: Vec2) -> f32 {
    let d = (track_angle(to) - track_angle(from)).rem_euclid(TAU);
    d * TRUCK_RADIUS
}

/// Comme `arc_ahead`, mais signée : dans (-demi-tour, demi-tour]
pub(crate) fn arc_signed(from: Vec2, to: Vec2) -> f32 {
    wrap_pi(track_angle(to) - track_angle(from)) * TRUCK_RADIUS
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
    let hit = |r: f32| -> Option<f32> {
        // |from + dir t| = r
        let b = from.dot(dir);
        let c = from.length_squared() - r * r;
        let disc = b * b - c;
        if disc < 0.0 {
            return None;
        }
        let s = disc.sqrt();
        [-b - s, -b + s].into_iter().filter(|t| *t > 0.01).fold(None, |acc: Option<f32>, t| Some(acc.map_or(t, |a| a.min(t))))
    };
    let inner = hit(INNER_R + 0.2).unwrap_or(f32::MAX);
    let outer = hit(OUTER_R - 0.2).unwrap_or(f32::MAX);
    inner.min(outer)
}

/// Petit générateur pseudo-aléatoire (0..1), propre à chaque PNJ
pub(crate) fn bot_rand(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed >> 8) as f32 / (1u32 << 24) as f32
}
