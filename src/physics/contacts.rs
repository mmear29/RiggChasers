//! Contacts avec les obstacles vus comme de vrais blocs (flancs, dessus, dessous).

use crate::*;

/// Flancs des obstacles : une voiture qui n'est PAS déjà dessus ne peut pas
/// y monter par le côté si le bord est plus haut qu'une petite marche
/// (MAX_STEP) au-dessus d'elle. Elle doit passer par la rampe, à l'arrière.
/// Une voiture déjà dessus peut en revanche redescendre par le côté.
/// Renvoie la normale (vers l'extérieur) du flanc touché, s'il y en a un.
pub(crate) fn block_side_entry(ground: &Ground, old: Vec2, new: &mut Vec2, ref_y: f32) -> Option<Vec2> {
    let mut normal = None;
    for obs in &ground.obstacles {
        let len = obs.length();
        let (u0, v0) = obs.local(old.x, old.y);
        // Déjà sur l'obstacle (son centre est dans l'emprise) : libre de bouger
        if v0.abs() <= obs.half_width && (0.0..=len).contains(&u0) {
            continue;
        }
        let (u1, v1) = obs.local(new.x, new.y);
        let reach = obs.half_width + CAR_HALF_WIDTH;
        if v1.abs() >= reach || !(0.0..=len).contains(&u1) {
            continue; // pas contre le flanc
        }
        let side = if v0.abs() > 1e-4 { v0.signum() } else { v1.signum() };
        // Hauteur du bord du flanc à cet endroit (bas de la rampe = faible :
        // on peut y grimper de biais ; plateau = trop haut)
        // (on sonde un peu vers l'intérieur : les segments étroits, comme les
        // rampes du camion, ne touchent pas forcément le bord extérieur)
        let mut edge_top: Option<f32> = None;
        for frac in [0.99_f32, 0.9, 0.8, 0.7] {
            let edge = obs.anchor + obs.forward() * u1 + obs.right() * (side * obs.half_width * frac);
            if let Some(t) = obs.top_at(edge.x, edge.y) {
                edge_top = Some(edge_top.map_or(t, |b: f32| b.max(t)));
            }
        }
        let Some(top) = edge_top else { continue };
        if top <= ref_y + MAX_STEP {
            continue;
        }
        *new = obs.anchor + obs.forward() * u1 + obs.right() * (side * reach);
        normal = Some(obs.right() * side);
    }
    normal
}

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
        for seg in &obs.segments {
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
                (u - seg.u_start, -obs.forward()),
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

/// Repousse `pos` hors de toute portion "solide" d'un obstacle (comme la
/// cabine du camion), avec une petite marge, et renvoie si ça a eu lieu.
pub(crate) fn resolve_obstacle_collisions(ground: &Ground, pos: &mut Vec2) -> bool {
    let mut hit = false;
    for obs in &ground.obstacles {
        for seg in &obs.segments {
            if !seg.solid {
                continue;
            }
            let (u, v) = obs.local(pos.x, pos.y);
            let u_lo = seg.u_start - CAR_MARGIN;
            let u_hi = seg.u_end + CAR_MARGIN;
            let v_lim = obs.half_width + CAR_MARGIN;
            if u >= u_lo && u <= u_hi && v.abs() <= v_lim {
                hit = true;
                let du_in = u - u_lo;
                let du_out = u_hi - u;
                let dv = v_lim - v.abs();
                let (new_u, new_v) = if du_in.min(du_out) < dv {
                    (if du_in < du_out { u_lo } else { u_hi }, v)
                } else {
                    (u, if v >= 0.0 { v_lim } else { -v_lim })
                };
                *pos = obs.anchor + obs.forward() * new_u + obs.right() * new_v;
            }
        }
    }
    hit
}
