//! Contacts avec les obstacles vus comme de vrais blocs (flancs, dessus, dessous).

use crate::*;


/// Contact d'un point (de la caisse ou d'une roue) avec les obstacles vus
/// comme de vrais blocs : si le point est DANS un segment (sous son dessus),
/// renvoie de combien il est sous le dessus, et la poussée horizontale (à
/// plat) qui le ferait sortir par le côté le plus proche de ce segment.
/// L'appelant choisit la sortie la plus courte : par le dessus (le point est
/// posé dessus) ou par le côté (il est entré dans la paroi). Sans ça, un
/// obstacle n'était qu'un "sol" vu de dessus, et la caisse pouvait traverser
/// le plateau ou la cabine du camion par le côté.
pub(crate) fn obstacle_box_contact(ground: &Ground, p: Vec3) -> Option<(f32, Vec2, f32)> {
    let mut best: Option<(f32, Vec2, f32)> = None;
    for obs in &ground.obstacles {
        let (u, v) = obs.local(p.x, p.z);
        if v.abs() > obs.half_width {
            continue;
        }
        for seg in obs.segments.iter().filter(|s| s.solid) {
            if u < seg.u_start || u > seg.u_end || v < seg.v_min || v > seg.v_max {
                continue;
            }
            let span = (seg.u_end - seg.u_start).max(0.001);
            let t = ((u - seg.u_start) / span).clamp(0.0, 1.0);
            let top = obs.base_y + obs.slope * u + seg.h_start + (seg.h_end - seg.h_start) * t;
            let depth = top - p.y;
            // distance jusqu'au dessous du bloc (planche : quelques centimètres)
            let below = p.y - (top - seg.thickness);
            if depth <= 0.0 || below < 0.0 {
                continue;
            }
            let candidates = [
                (seg.v_max - v, obs.right()),
                (v - seg.v_min, -obs.right()),
                (if seg.inside { f32::MAX } else { u - seg.u_start }, -obs.forward()),
                (seg.u_end - u, obs.forward()),
            ];
            let (d, dir) = candidates
                .into_iter()
                .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
                .unwrap();
            let push = dir * d.max(0.0);
            // le segment le plus haut à cet endroit l'emporte
            if best.map_or(true, |(bd, _, _)| depth > bd) {
                best = Some((depth, push, below));
            }
        }
    }
    best
}


