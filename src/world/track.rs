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

/// Hauteur de base du sol au milieu de la piste, en `u` (bosses et creux)
pub(crate) fn track_height(angle: f32) -> f32 {
    let l = layout();
    l.base_height(angle, l.mid_r)
}

/// Petites irrégularités de la piste : quelques ondulations douces et des
/// bosses/creux isolés "par ci par là". Elles s'annulent près des bords
/// pour rester raccord avec les murs. (Mêmes pour tous les circuits.)
pub(crate) fn irregularity(lay: &TrackLayout, a: f32, r: f32) -> f32 {
    let (inner, outer) = (lay.inner_r(), lay.outer_r());
    let e = ((r - inner).min(outer - r) / 1.5).clamp(0.0, 1.0);
    let edge = e * e * (3.0 - 2.0 * e);
    // (ondulations calculées comme sur l'anneau d'origine : distance le long
    // de la piste, et position en travers ramenée à l'anneau de 30 à 50 m)
    let ring_r = 40.0 + (r - lay.mid_r) * (10.0 / lay.half_w);
    let s = a * lay.mid_r / 40.0;
    let mut h = 0.06 * (7.0 * s + 1.3).sin() * (0.9 * ring_r).sin()
        + 0.045 * (23.0 * s + 0.4 * ring_r).sin()
        + 0.025 * (41.0 * s - 1.7 * ring_r + 2.0).sin();
    // (angle, rayon, hauteur, taille) : bosses (+) et nids-de-poule (-),
    // posés sur le circuit à la même place relative
    const LUMPS: [(f32, f32, f32, f32); 7] = [
        (0.35, 36.0, 0.22, 1.8),
        (1.15, 44.0, -0.18, 2.2),
        (2.30, 41.0, 0.25, 1.6),
        (2.95, 34.5, 0.18, 2.0),
        (3.70, 46.0, 0.20, 1.7),
        (5.20, 38.0, -0.20, 2.4),
        (5.90, 43.0, 0.20, 1.8),
    ];
    for (la, lr, lh, ls) in LUMPS {
        let d_along = wrap_pi_f(a - la) * lay.mid_r;
        if d_along.abs() > ls * 4.0 {
            continue;
        }
        let d_across = (r - lay.mid_r) - (lr - 40.0) * (lay.half_w / 10.0);
        h += lh * (-(d_along * d_along + d_across * d_across) / (ls * ls)).exp();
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

/// Zone de jeu en un point de la piste (`u`)
pub(crate) fn zone_at(angle: f32) -> Zone {
    layout().zone_kind(angle)
}

/// Part de chaque revêtement (herbe, béton, boue) en un point de la piste :
/// 1 au cœur d'une zone, et un fondu sur `ZONE_BLEND` mètres à chaque
/// frontière (les trois parts font toujours 1)
pub(crate) fn zone_mix(angle: f32, r: f32) -> [f32; 3] {
    layout().soil_mix(angle, r)
}

/// Mollesse du sol en un point (0 = béton, 1 = terre, plus = boue)
pub(crate) fn soil_softness(angle: f32, r: f32) -> f32 {
    let w = zone_mix(angle, r);
    w[0] * SOIL_GREEN.get() + w[1] * SOIL_GREY.get() + w[2] * SOIL_RED.get()
}

/// Mollesse du sol en un point du monde
pub(crate) fn soil_softness_at(p: Vec2) -> f32 {
    let (u, r) = track_uv(p);
    soil_softness(u, r)
}
