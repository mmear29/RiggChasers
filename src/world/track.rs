//! Forme de la piste en anneau : relief, bosses, zones.

use crate::*;

/// Ramène un angle quelconque dans [0, TAU).
pub(crate) fn normalize_angle(a: f32) -> f32 {
    let a = a % TAU;
    if a < 0.0 {
        a + TAU
    } else {
        a
    }
}

/// Bosse lisse (profil en cosinus) centrée sur `center`, de largeur angulaire
/// `width` et de hauteur `height` (négative pour un creux).
pub(crate) fn smooth_bump(angle: f32, center: f32, width: f32, height: f32) -> f32 {
    let mut d = angle - center;
    d = (d + PI).rem_euclid(TAU) - PI; // ramène d dans [-PI, PI]
    if d.abs() >= width / 2.0 {
        return 0.0;
    }
    let t = d / (width / 2.0);
    height * 0.5 * (1.0 + (t * PI).cos())
}

/// Hauteur du sol de la piste à un angle donné.
pub(crate) fn track_height(angle: f32) -> f32 {
    let a = normalize_angle(angle);
    smooth_bump(a, BUMP_CENTER, BUMP_WIDTH, BUMP_HEIGHT)
        - smooth_bump(a, DIP_CENTER, DIP_WIDTH, DIP_DEPTH)
}

pub(crate) fn terrain_radius(ir: usize) -> f32 {
    INNER_R + (OUTER_R - INNER_R) * ir as f32 / (TERRAIN_NR - 1) as f32
}

/// Petites irrégularités de la piste : quelques ondulations douces et des
/// bosses/creux isolés "par ci par là". Elles s'annulent près des bords
/// pour rester raccord avec les murs.
pub(crate) fn irregularity(a: f32, r: f32) -> f32 {
    let e = ((r - INNER_R).min(OUTER_R - r) / 1.5).clamp(0.0, 1.0);
    let edge = e * e * (3.0 - 2.0 * e);
    let mut h = 0.06 * (7.0 * a + 1.3).sin() * (0.9 * r).sin()
        + 0.045 * (23.0 * a + 0.4 * r).sin()
        + 0.025 * (41.0 * a - 1.7 * r + 2.0).sin();
    // (angle, rayon, hauteur, taille) : bosses (+) et nids-de-poule (-)
    const LUMPS: [(f32, f32, f32, f32); 7] = [
        (0.35, 36.0, 0.22, 1.8),
        (1.15, 44.0, -0.18, 2.2),
        (2.30, 41.0, 0.25, 1.6),
        (2.95, 34.5, 0.18, 2.0),
        (3.70, 46.0, 0.20, 1.7),
        (5.20, 38.0, -0.20, 2.4),
        (5.90, 43.0, 0.20, 1.8),
    ];
    let p = Vec2::new(r * a.cos(), r * a.sin());
    for (la, lr, lh, ls) in LUMPS {
        let q = Vec2::new(lr * la.cos(), lr * la.sin());
        h += lh * (-p.distance_squared(q) / (ls * ls)).exp();
    }
    h * edge
}

/// Dans quel quart de la piste se trouve la voiture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Zone {
    /// Zone verte : on y reçoit automatiquement les trois objets
    Pickup,
    /// Pas de peinture au sol : rien à y faire
    Neutral,
    /// Zone rouge : seul endroit où l'on peut utiliser ses objets (touches 1/2/3)
    Use,
}

pub(crate) fn zone_at(angle: f32) -> Zone {
    if angle < ZONE_PICKUP_END {
        Zone::Pickup
    } else if angle < ZONE_USE_START {
        Zone::Neutral
    } else {
        Zone::Use
    }
}

/// Part de chaque zone (verte, grise, rouge) en un point de la piste : 1 au
/// cœur d'une zone, et un fondu sur `ZONE_BLEND` mètres à chaque frontière
/// (les trois parts font toujours 1)
pub(crate) fn zone_mix(angle: f32, r: f32) -> [f32; 3] {
    let a = normalize_angle(angle);
    let zones = [
        (ZONE_PICKUP_START, ZONE_PICKUP_END),
        (ZONE_PICKUP_END, ZONE_USE_START),
        (ZONE_USE_START, ZONE_USE_END),
    ];
    let mut w = [0.0_f32; 3];
    for (k, (s, e)) in zones.into_iter().enumerate() {
        let len = e - s;
        let x = normalize_angle(a - s);
        // distance (angle) au bord le plus proche : positive dedans, négative dehors
        let d = if x <= len { x.min(len - x) } else { -(x - len).min(TAU - x) };
        let t = (0.5 + d * r.max(1.0) / ZONE_BLEND).clamp(0.0, 1.0);
        w[k] = t * t * (3.0 - 2.0 * t);
    }
    let sum = w[0] + w[1] + w[2];
    if sum > 1e-6 {
        for v in &mut w {
            *v /= sum;
        }
    }
    w
}

/// Mollesse du sol en un point (0 = béton, 1 = terre, plus = boue)
pub(crate) fn soil_softness(angle: f32, r: f32) -> f32 {
    let w = zone_mix(angle, r);
    w[0] * SOIL_GREEN + w[1] * SOIL_GREY + w[2] * SOIL_RED
}
