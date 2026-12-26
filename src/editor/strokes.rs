//! Tracés du pinceau de piste (onglet « Pinceau ») : main levée, traits
//! droits et cercles, pour ajouter de la piste, colorier une zone ou gommer.
//!
//! L'aimant accroche un nouveau trait au bout, ou à l'axe, d'un trait déjà
//! là. Accroché à un bout, il part dans sa direction (virage en arc de
//! cercle) et à sa largeur, puis rejoint en douceur les siennes.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum StrokeTool {
    Hand,
    Line,
    Circle,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum StrokeAct {
    Add,
    /// Ne change que la couleur de zone
    Tint,
    Erase,
}

/// Point accroché par l'aimant
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Snap {
    pub(crate) at: Vec2,
    /// Au bout d'un trait : direction dans laquelle on le prolonge, et sa
    /// demi-largeur à cet endroit
    pub(crate) dir: Option<Vec2>,
    pub(crate) radius: Option<f32>,
}

impl Snap {
    pub(crate) fn free(at: Vec2) -> Self {
        Snap { at, dir: None, radius: None }
    }
}

/// Pas entre deux points d'une partie courbe ou qui s'élargit (m)
const STEP: f32 = 0.8;

fn kind(b: &TrackBrush) -> StrokeAct {
    match (b.add, b.tint) {
        (false, _) => StrokeAct::Erase,
        (true, true) => StrokeAct::Tint,
        _ => StrokeAct::Add,
    }
}

/// Les bouts des tracés de cette sorte (des coups de pinceau qui se suivent
/// de près forment un seul tracé)
fn ends(paint: &[TrackBrush], act: StrokeAct) -> Vec<Snap> {
    let mut out = Vec::new();
    let mut path: Vec<(Vec2, f32)> = Vec::new();
    let mut close = |path: &mut Vec<(Vec2, f32)>| {
        // direction : vue sur les deux derniers mètres
        let aim = |tip: Vec2, inner: &mut dyn Iterator<Item = &(Vec2, f32)>| {
            let mut from = tip;
            for (p, _) in inner {
                from = *p;
                if from.distance(tip) > 2.0 {
                    break;
                }
            }
            (tip - from).try_normalize()
        };
        if let (Some(a), Some(b)) = (path.first(), path.last()) {
            out.push(Snap { at: a.0, dir: aim(a.0, &mut path.iter().skip(1)), radius: Some(a.1) });
            if path.len() > 1 {
                out.push(Snap { at: b.0, dir: aim(b.0, &mut path.iter().rev().skip(1)), radius: Some(b.1) });
            }
        }
        path.clear();
    };
    for b in paint {
        if kind(b) != act || b.ring.is_some() {
            close(&mut path);
            continue;
        }
        if path.last().is_some_and(|(p, r)| p.distance(b.start()) > 0.6 * r.min(b.radius) + 0.05) {
            close(&mut path);
        }
        path.push((b.start(), b.radius));
        if b.to.is_some() {
            path.push((b.end(), b.end_radius()));
        }
    }
    close(&mut path);
    out
}

/// Ce que l'aimant accroche près de `p` : le bout d'un trait d'abord, puis
/// l'axe d'un trait ou de la piste. `px` : un pixel, en mètres.
pub(crate) fn find_snap(paint: &[TrackBrush], lay: &TrackLayout, act: StrokeAct, p: Vec2, px: f32) -> Option<Snap> {
    let near = |reach: f32, found: Vec<Snap>| found.into_iter().map(|s| (s.at.distance(p), s)).filter(|(d, _)| *d <= reach).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, s)| s);
    if let Some(s) = near((14.0 * px).max(1.5), ends(paint, act)) {
        return Some(s);
    }
    if act == StrokeAct::Erase {
        return None;
    }
    let mut axes: Vec<Snap> = paint.iter().filter(|b| kind(b) == StrokeAct::Add).map(|b| Snap::free(b.axis(p).0)).collect();
    axes.push(Snap::free(lay.point(lay.uv(p).0, lay.mid_r)));
    near((9.0 * px).max(0.8), axes)
}

/// Arc de cercle qui part de `a` dans la direction `dir`, puis file tout
/// droit vers `b` : le bout de l'arc, et ses points (sans `a`)
fn turn_toward(a: Vec2, dir: Vec2, b: Vec2, wish: f32) -> (Vec2, Vec<Vec2>) {
    let to = b - a;
    let angle = dir.perp_dot(to).atan2(dir.dot(to));
    // (presque droit : rien à arrondir ; demi-tour : un simple angle)
    if angle.abs() < 0.03 || angle.abs() > 2.3 {
        return (a, Vec::new());
    }
    let side = angle.signum();
    let n = dir.perp() * side;
    // le but doit rester hors du cercle : au plus ce rayon, avec de la marge
    let limit = to.length_squared() / (2.0 * to.dot(n)).max(1e-3);
    let r = wish.min(limit * 0.6);
    let c = a + n * r;
    let cb = b - c;
    // tangente au cercle qui passe par `b`
    let spread = (r / cb.length().max(r + 1e-3)).acos();
    let start = -n;
    let end = Vec2::from_angle(-side * spread).rotate(cb.normalize_or(start));
    let turn = (side * start.perp_dot(end)).atan2(start.dot(end)).rem_euclid(TAU);
    let steps = ((turn * r / STEP).ceil() as usize).clamp(3, 60);
    let pts: Vec<Vec2> = (1..=steps).map(|k| c + Vec2::from_angle(side * turn * k as f32 / steps as f32).rotate(start) * r).collect();
    (pts.last().copied().unwrap_or(a), pts)
}

/// Un trait droit de `a` à `b`, raccordé à ce que l'aimant a accroché
pub(crate) fn line(a: Snap, b: Snap, radius: f32) -> Vec<TrackBrush> {
    let len = a.at.distance(b.at);
    // rayon des virages de raccord : large, mais jamais plus que la place
    let wish = (radius * 2.5 + 3.0).min(len * 0.45);
    let (mut ta, mut tb) = ((a.at, Vec::new()), (b.at, Vec::new()));
    for _ in 0..6 {
        if let Some(d) = a.dir {
            ta = turn_toward(a.at, d, tb.0, wish);
        }
        if let Some(d) = b.dir {
            tb = turn_toward(b.at, d, ta.0, wish);
        }
    }
    let mut pts = vec![a.at];
    pts.extend(ta.1);
    pts.extend(tb.1.into_iter().rev());
    pts.push(b.at);
    pts.dedup_by(|p, q| p.distance(*q) < 0.02);
    widths(pts, a.radius, b.radius, radius)
}

/// Met bout à bout les points d'un tracé, en partant de la largeur `from` et
/// en finissant à la largeur `to` quand il prolonge d'autres traits
fn widths(pts: Vec<Vec2>, from: Option<f32>, to: Option<f32>, radius: f32) -> Vec<TrackBrush> {
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    // longueur du passage d'une largeur à l'autre
    let blend = |r: Option<f32>| r.filter(|r| (r - radius).abs() > 0.05).map(|r| (r, (4.0 * (r - radius).abs() + 2.0).min(total * 0.45).max(0.1)));
    let (from, to) = (blend(from), blend(to));
    let at = |s: f32| {
        let ease = |t: f32| t * t * (3.0 - 2.0 * t);
        let mut r = radius;
        if let Some((r0, l)) = from.filter(|f| s < f.1) {
            r = r0 + (radius - r0) * ease(s / l);
        }
        if let Some((r1, l)) = to.filter(|t| total - s < t.1) {
            r = r1 + (radius - r1) * ease((total - s).max(0.0) / l);
        }
        r
    };
    let mut out = Vec::new();
    let mut s = 0.0;
    for w in pts.windows(2) {
        let l = w[0].distance(w[1]);
        // (découpé finement là où la largeur change)
        let varies = from.is_some_and(|f| s < f.1) || to.is_some_and(|t| total - s - l < t.1);
        let n = if varies { ((l / STEP).ceil() as usize).max(1) } else { 1 };
        for k in 0..n {
            let (t0, t1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
            let (r0, r1) = (at(s + l * t0), at(s + l * t1));
            let mut b = TrackBrush::dab(w[0].lerp(w[1], t0), r0);
            b.to = Some(w[0].lerp(w[1], t1).into());
            b.radius_to = ((r1 - r0).abs() > 0.005).then_some(r1);
            // (deux morceaux droits de même largeur n'en font qu'un)
            let same = |p: &TrackBrush| p.radius_to.is_none() && b.radius_to.is_none() && (p.radius - b.radius).abs() < 0.005;
            match out.last_mut() {
                Some(p) if same(p) && n > 1 && k > 0 => p.to = b.to,
                _ => out.push(b),
            }
        }
        s += l;
    }
    out
}

/// Un tracé à main levée terminé : tremblements lissés, bouts raccordés
pub(crate) fn hand(pts: &[Vec2], a: Snap, b: Option<Snap>, radius: f32) -> Vec<TrackBrush> {
    let mut path = pts.to_vec();
    if path.len() < 3 && b.is_none() {
        return path.iter().map(|p| TrackBrush::dab(*p, a.radius.unwrap_or(radius))).collect();
    }
    let ends = (a.radius, b.and_then(|b| b.radius));
    if let Some(b) = b {
        path.push(b.at);
    }
    let passes = 6;
    for _ in 0..passes {
        let old = path.clone();
        for k in 1..path.len() - 1 {
            path[k] = old[k] * 0.5 + (old[k - 1] + old[k + 1]) * 0.25;
        }
    }
    path.dedup_by(|p, q| p.distance(*q) < 0.02);
    if path.len() < 2 {
        return vec![TrackBrush::dab(path[0], radius)];
    }
    widths(simplify(&path, 0.04), ends.0, ends.1, radius)
}

/// Le même chemin avec moins de points, à `gap` m près
fn simplify(path: &[Vec2], gap: f32) -> Vec<Vec2> {
    let (Some(a), Some(b)) = (path.first(), path.last()) else { return Vec::new() };
    let line = TrackBrush { to: Some((*b).into()), ..TrackBrush::dab(*a, 0.0) };
    let far = path.iter().enumerate().map(|(k, p)| (k, line.beyond(*p))).max_by(|x, y| x.1.total_cmp(&y.1));
    match far {
        Some((k, d)) if d > gap && k > 0 && k + 1 < path.len() => {
            let mut out = simplify(&path[..=k], gap);
            out.pop();
            out.extend(simplify(&path[k..], gap));
            out
        }
        _ => vec![*a, *b],
    }
}

/// Un cercle de centre `c` qui passe par `p` : la bande, ou le disque entier
pub(crate) fn circle(c: Vec2, p: Vec2, radius: f32, full: bool) -> Option<TrackBrush> {
    let ring = c.distance(p);
    if ring < 0.5 {
        return None;
    }
    if full {
        return Some(TrackBrush::dab(c, ring));
    }
    // (plus petit que le pinceau : le trou du milieu disparaît)
    Some(if ring <= radius { TrackBrush::dab(c, ring + radius) } else { TrackBrush { ring: Some(ring), ..TrackBrush::dab(c, radius) } })
}

impl EditorState {
    /// Range un tracé avec l'action en cours (ajouter, colorier, gommer)
    pub(crate) fn dress(&self, mut b: TrackBrush) -> TrackBrush {
        b.add = self.stroke_act != StrokeAct::Erase;
        b.tint = self.stroke_act == StrokeAct::Tint;
        b.zone = match self.stroke_act {
            StrokeAct::Add => self.stroke_zone,
            StrokeAct::Tint => Some(self.stroke_zone.unwrap_or(ZoneKind::Neutral)),
            StrokeAct::Erase => None,
        };
        b
    }

    pub(crate) fn snap_at(&self, p: Vec2, px: f32) -> Option<Snap> {
        self.stroke_snap.then(|| find_snap(&self.data.paint, &self.layout, self.stroke_act, p, px)).flatten()
    }

    /// Le trait ou le cercle qu'on est en train de tirer jusqu'à `mouse`
    pub(crate) fn pulled(&self, mouse: Vec2, px: f32, shift: bool) -> Vec<TrackBrush> {
        let r = self.track_brush_radius;
        let end = self.snap_at(mouse, px);
        let made = match self.drag {
            Drag::Line => {
                let Some(from) = self.stroke_from else { return Vec::new() };
                let mut to = end.unwrap_or(Snap::free(mouse));
                if shift && end.is_none() {
                    // Maj : par pas de 15 degrés
                    let d = mouse - from.at;
                    let step = 15f32.to_radians();
                    to.at = from.at + Vec2::from_angle((d.to_angle() / step).round() * step) * d.length();
                }
                if from.at.distance(to.at) < 0.3 {
                    return Vec::new();
                }
                line(from, to, r)
            }
            Drag::Circle(c) => circle(c, end.map_or(mouse, |s| s.at), r, self.circle_full).into_iter().collect(),
            _ => Vec::new(),
        };
        made.into_iter().map(|b| self.dress(b)).collect()
    }

    /// Longueur (m) d'un tracé
    pub(crate) fn stroke_length(made: &[TrackBrush]) -> f32 {
        made.iter().map(|b| b.ring.map_or(b.start().distance(b.end()), |r| r * TAU)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_trait_prolonge_un_autre_en_douceur() {
        // une route de 5 m de demi-largeur vers la droite, un trait de 2 m qui repart à 60 degrés
        let old = line(Snap::free(Vec2::ZERO), Snap::free(Vec2::new(30.0, 0.0)), 5.0);
        assert_eq!(old.len(), 1);
        let lay = TrackLayout::build(&CircuitData::from_preset(ShapePreset::Ring, 3.0, 1.0));
        let tip = find_snap(&old, &lay, StrokeAct::Add, Vec2::new(30.5, 0.4), 0.1).unwrap();
        assert_eq!((tip.at, tip.dir, tip.radius), (Vec2::new(30.0, 0.0), Some(Vec2::X), Some(5.0)));
        let goal = Vec2::new(30.0, 0.0) + Vec2::from_angle(1.05) * 40.0;
        let new = line(tip, Snap::free(goal), 2.0);
        // même largeur et même direction au raccord, la sienne au bout
        assert!((new[0].radius - 5.0).abs() < 0.01 && new.last().unwrap().end_radius() == 2.0);
        assert!((new[0].end() - new[0].start()).normalize().dot(Vec2::X) > 0.98);
        assert!(new.last().unwrap().end().distance(goal) < 0.01);
        // jamais d'angle vif ni de marche de largeur
        for w in new.windows(2) {
            let d = |b: &TrackBrush| (b.end() - b.start()).normalize();
            assert!(w[0].end().distance(w[1].start()) < 0.01, "trou");
            assert!(d(&w[0]).dot(d(&w[1])) > 0.97, "angle {:?}", (d(&w[0]), d(&w[1])));
            assert!((w[0].end_radius() - w[1].radius).abs() < 0.02 && (w[0].radius - w[0].end_radius()).abs() < 0.5);
        }
    }

    #[test]
    fn la_main_levee_garde_ses_bouts() {
        let pts: Vec<Vec2> = (0..40).map(|k| Vec2::new(k as f32, (k % 2) as f32 * 0.6)).collect();
        let end = Snap { at: Vec2::new(41.0, 0.0), dir: None, radius: Some(6.0) };
        let made = hand(&pts, Snap::free(pts[0]), Some(end), 3.0);
        assert!(made[0].start() == pts[0] && made.last().unwrap().end() == end.at);
        assert!((made.last().unwrap().end_radius() - 6.0).abs() < 0.01);
        // une courbe garde sa forme avec bien moins de points
        let arc: Vec<Vec2> = (0..300).map(|k| Vec2::from_angle(k as f32 * 0.01) * 20.0).collect();
        let few = simplify(&arc, 0.04);
        assert!(few.len() < 40, "{}", few.len());
        assert!(arc.iter().all(|p| few.windows(2).any(|w| TrackBrush { to: Some(w[1].into()), ..TrackBrush::dab(w[0], 0.0) }.beyond(*p) < 0.05)));
    }
}
