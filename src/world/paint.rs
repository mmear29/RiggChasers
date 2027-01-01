//! Piste retouchée au pinceau (éditeur, onglet « Pinceau ») : on ajoute de la
//! piste (routes secondaires, élargissements) ou on en retire (rétrécir le
//! tracé par endroits).
//!
//! Le tracé reste un ruban (u, r) le long de la ligne centrale ; la peinture
//! est une grille fine (25 cm) posée par-dessus, seulement autour des coups
//! de pinceau. Pour chaque case : vide, piste d'origine, ou piste ajoutée ; et
//! la distance (signée) au bord de la piste, qui sert aux murs et aux
//! collisions. Hors de la zone touchée par le pinceau, rien ne change : le
//! jeu y fait exactement les mêmes calculs qu'avant (murs du ruban).
//!
//! Un coup de pinceau est un rond, un trait droit (`to`) ou un cercle
//! (`ring`). Sans couleur, la piste ajoutée est une zone neutre, en asphalte ;
//! avec (`zone`), tout ce qui est dessous prend la règle et le sol de la zone.
//! Les nouveaux coups (`smooth`) se raccordent en arrondi à ce qu'ils touchent.

use crate::*;
use serde::{Deserialize, Serialize};

/// Un coup de pinceau (ajout ou gomme), dans l'ordre où ils ont été donnés
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct TrackBrush {
    pub(crate) x: f32,
    pub(crate) z: f32,
    pub(crate) radius: f32,
    /// vrai : ajoute de la piste ; faux : en retire (gomme)
    pub(crate) add: bool,
    /// Trait droit : son autre bout, et son rayon là-bas s'il est différent
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) to: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) radius_to: Option<f32>,
    /// Cercle : son rayon (`radius` est alors la demi-largeur de la bande)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) ring: Option<f32>,
    /// Couleur de zone donnée à tout ce qui est dessous (absente : la piste
    /// garde sa zone, la piste ajoutée est neutre)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) zone: Option<ZoneKind>,
    /// Ne change que la couleur de zone, pas la forme de la piste
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) tint: bool,
    /// Raccords arrondis (absent des circuits d'avant : rien n'y change)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) smooth: bool,
}

impl TrackBrush {
    pub(crate) fn dab(at: Vec2, radius: f32) -> Self {
        TrackBrush { x: at.x, z: at.y, radius, add: true, to: None, radius_to: None, ring: None, zone: None, tint: false, smooth: true }
    }

    pub(crate) fn start(&self) -> Vec2 {
        Vec2::new(self.x, self.z)
    }

    pub(crate) fn end(&self) -> Vec2 {
        self.to.map_or(self.start(), Vec2::from)
    }

    pub(crate) fn end_radius(&self) -> f32 {
        self.radius_to.unwrap_or(self.radius)
    }

    /// Point du trait (de son axe) le plus proche de `p`, et demi-largeur là
    pub(crate) fn axis(&self, p: Vec2) -> (Vec2, f32) {
        let a = self.start();
        if let Some(r) = self.ring {
            return (a + (p - a).normalize_or(Vec2::X) * r, self.radius);
        }
        let ab = self.end() - a;
        let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
        (a + ab * t, self.radius + (self.end_radius() - self.radius) * t)
    }

    /// Distance (m) de `p` au bord de ce coup de pinceau (négative dedans)
    pub(crate) fn beyond(&self, p: Vec2) -> f32 {
        let (q, r) = self.axis(p);
        p.distance(q) - r
    }

    /// Rectangle qui le contient
    pub(crate) fn bounds(&self) -> (Vec2, Vec2) {
        let (a, b) = (self.start(), self.end());
        let r = Vec2::splat(self.radius.max(self.end_radius()) + self.ring.unwrap_or(0.0));
        (a.min(b) - r, a.max(b) + r)
    }
}

/// Rayon des raccords arrondis d'un circuit neuf (m), et le plus grand permis
pub(crate) const PAINT_ROUND: f32 = 3.0;
pub(crate) const PAINT_ROUND_MAX: f32 = 12.0;

pub(crate) fn default_round() -> f32 {
    PAINT_ROUND
}

/// Taille d'une case de la grille de peinture (m)
pub(crate) const PAINT_CELL: f32 = 0.25;
/// Au-delà, la peinture serait trop lourde à calculer : elle est ignorée
pub(crate) const PAINT_CELLS_MAX: usize = 6_000_000;
/// Autour des coups de pinceau, la grille va jusqu'à cette marge (m)
const GRID_MARGIN: f32 = 7.0;
/// Zone « touchée » : à moins de cette marge (m) d'un coup de pinceau, c'est
/// la grille qui décide (bords, murs) ; plus loin, le ruban d'origine
const TOUCH_MARGIN: f32 = 3.0;
/// Murs dessinés un peu au-delà de la zone touchée (raccord avec ceux du ruban)
const WALL_MARGIN_EXTRA: f32 = 2.0;

/// État d'une case
pub(crate) const CELL_EMPTY: u8 = 0;
pub(crate) const CELL_TRACK: u8 = 1;
pub(crate) const CELL_ADDED: u8 = 2;

pub(crate) struct PaintMask {
    origin: Vec2,
    w: usize,
    h: usize,
    state: Vec<u8>,
    /// Distance signée (m) au bord de la piste : négative sur la piste
    sdf: Vec<f32>,
    /// La grille décide ici (près d'un coup de pinceau)
    touched: Vec<bool>,
    /// Murs dessinés ici (zone touchée un peu élargie)
    walls: Vec<bool>,
    /// Couleur de zone de chaque case (0 : pas peinte ; 1 verte, 2 neutre,
    /// 3 rouge). Vide si rien n'est colorié.
    zones: Vec<u8>,
    /// Sols fondus autour des couleurs : herbe, asphalte, boue, et « le sol
    /// de la piste d'origine ». Vide si rien n'est colorié.
    mix: Vec<[u8; 4]>,
}

fn zone_code(z: ZoneKind) -> u8 {
    match z {
        ZoneKind::Pickup => 1,
        ZoneKind::Neutral => 2,
        ZoneKind::Use => 3,
    }
}

impl PaintMask {
    /// La grille de peinture d'un tracé (None : pas de pinceau)
    pub(crate) fn build(lay: &TrackLayout, strokes: &[TrackBrush]) -> Option<Self> {
        if strokes.is_empty() {
            return None;
        }
        let mut lo = Vec2::splat(f32::MAX);
        let mut hi = Vec2::splat(f32::MIN);
        let round = if strokes.iter().any(|s| s.smooth && !s.tint) { lay.data.paint_round.clamp(0.0, PAINT_ROUND_MAX) } else { 0.0 };
        for s in strokes {
            let (a, b) = s.bounds();
            lo = lo.min(a - Vec2::splat(GRID_MARGIN + round));
            hi = hi.max(b + Vec2::splat(GRID_MARGIN + round));
        }
        let w = ((hi.x - lo.x) / PAINT_CELL).ceil() as usize + 1;
        let h = ((hi.y - lo.y) / PAINT_CELL).ceil() as usize + 1;
        // (garde-fou : une grille démesurée resterait utilisable mais lente)
        if w * h > PAINT_CELLS_MAX {
            warn!("Pinceau : zone peinte trop grande ({w} x {h} cases), ignorée");
            return None;
        }
        let center = |i: usize, j: usize| lo + Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * PAINT_CELL;
        let (inner, outer) = (lay.inner_r(), lay.outer_r());
        let mut state = vec![CELL_EMPTY; w * h];
        let mut ribbon = vec![false; w * h];
        for j in 0..h {
            for i in 0..w {
                let r = lay.uv(center(i, j)).1;
                if r >= inner && r <= outer {
                    ribbon[j * w + i] = true;
                    state[j * w + i] = CELL_TRACK;
                }
            }
        }
        let mut touched = vec![false; w * h];
        let mut walls = vec![false; w * h];
        let colored = strokes.iter().any(|s| s.zone.is_some() && s.add);
        let mut zones = if colored { vec![0u8; w * h] } else { Vec::new() };
        // (là où les raccords arrondis ont le droit d'ajouter de la piste)
        let mut may_fill = if round > 0.0 { vec![false; w * h] } else { Vec::new() };
        for s in strokes {
            let extra = if s.smooth { round } else { 0.0 };
            let reach = if s.tint { 0.0 } else { TOUCH_MARGIN + WALL_MARGIN_EXTRA + extra };
            let (a, b) = s.bounds();
            let (i0, j0) = (((a.x - reach - lo.x) / PAINT_CELL).floor().max(0.0) as usize, ((a.y - reach - lo.y) / PAINT_CELL).floor().max(0.0) as usize);
            let (i1, j1) = ((((b.x + reach - lo.x) / PAINT_CELL).ceil() as usize).min(w - 1), (((b.y + reach - lo.y) / PAINT_CELL).ceil() as usize).min(h - 1));
            for j in j0..=j1 {
                for i in i0..=i1 {
                    let d = s.beyond(center(i, j));
                    let k = j * w + i;
                    if d <= 0.0 {
                        if s.tint {
                            if state[k] == CELL_EMPTY {
                                continue;
                            }
                        } else if !s.add {
                            state[k] = CELL_EMPTY;
                        } else {
                            state[k] = if ribbon[k] { CELL_TRACK } else { CELL_ADDED };
                        }
                        if colored {
                            match s.zone.filter(|_| s.add) {
                                Some(z) => zones[k] = zone_code(z),
                                None if !s.add => zones[k] = 0,
                                None => {}
                            }
                        }
                    }
                    if s.tint {
                        continue;
                    }
                    if d <= TOUCH_MARGIN + extra {
                        touched[k] = true;
                    }
                    if d <= reach {
                        walls[k] = true;
                    }
                    if round > 0.0 {
                        // (la gomme garde ses bords nets : on ne rebouche
                        // pas ce qu'elle vient d'enlever)
                        if !s.add && d <= 0.0 {
                            may_fill[k] = false;
                        } else if s.add && s.smooth && d <= round {
                            may_fill[k] = true;
                        }
                    }
                }
            }
        }
        if round > 0.0 {
            round_corners(&mut state, &mut zones, &may_fill, w, h, round);
        }
        let mix = if colored { soften(&state, &zones, w, h) } else { Vec::new() };
        // distances au bord : depuis chaque case de piste jusqu'à la case
        // vide la plus proche, et inversement
        let on: Vec<bool> = state.iter().map(|s| *s != CELL_EMPTY).collect();
        let off: Vec<bool> = on.iter().map(|b| !b).collect();
        let d_to_off = edt(&off, w, h);
        let d_to_on = edt(&on, w, h);
        let sdf = (0..w * h)
            .map(|k| {
                if on[k] {
                    -((d_to_off[k].sqrt() - 0.5) * PAINT_CELL).min(100.0)
                } else {
                    ((d_to_on[k].sqrt() - 0.5) * PAINT_CELL).min(100.0)
                }
            })
            .collect();
        Some(PaintMask { origin: lo, w, h, state, sdf, touched, walls, zones, mix })
    }

    fn cell(&self, p: Vec2) -> Option<usize> {
        let f = (p - self.origin) / PAINT_CELL;
        if f.x < 0.0 || f.y < 0.0 {
            return None;
        }
        let (i, j) = (f.x as usize, f.y as usize);
        (i < self.w && j < self.h).then_some(j * self.w + i)
    }

    /// C'est la grille qui décide en ce point (près d'un coup de pinceau)
    pub(crate) fn touched(&self, p: Vec2) -> bool {
        self.cell(p).is_some_and(|k| self.touched[k])
    }

    /// Les murs de ce point viennent de la grille
    pub(crate) fn wall_zone(&self, p: Vec2) -> bool {
        self.cell(p).is_some_and(|k| self.walls[k])
    }

    /// État de la case (None : hors de la grille)
    pub(crate) fn state(&self, p: Vec2) -> Option<u8> {
        self.cell(p).map(|k| self.state[k])
    }

    /// Piste ajoutée au pinceau en ce point ?
    pub(crate) fn added(&self, p: Vec2) -> bool {
        self.state(p) == Some(CELL_ADDED)
    }

    /// Zone de jeu décidée par le pinceau en ce point (None : celle de la
    /// piste d'origine)
    pub(crate) fn zone(&self, p: Vec2) -> Option<Zone> {
        let k = self.cell(p)?;
        match self.zones.get(k).copied().unwrap_or(0) {
            1 => Some(Zone::Pickup),
            2 => Some(Zone::Neutral),
            3 => Some(Zone::Use),
            _ => (self.state[k] == CELL_ADDED).then_some(Zone::Neutral),
        }
    }

    /// Des couleurs de zone sont-elles peintes ?
    pub(crate) fn colored(&self) -> bool {
        !self.zones.is_empty()
    }

    /// Part de chaque sol près d'une couleur peinte (herbe, asphalte, boue,
    /// sol d'origine ; somme = 1). None : rien de peint ici.
    fn soils(&self, p: Vec2) -> Option<[f32; 4]> {
        if self.mix.is_empty() {
            return None;
        }
        self.cell(p)?;
        let f = (p - self.origin) / PAINT_CELL - Vec2::splat(0.5);
        let (i0, j0) = ((f.x.floor().max(0.0) as usize).min(self.w - 2), (f.y.floor().max(0.0) as usize).min(self.h - 2));
        let (tx, ty) = ((f.x - i0 as f32).clamp(0.0, 1.0), (f.y - j0 as f32).clamp(0.0, 1.0));
        let mut out = [0.0_f32; 4];
        for (di, dj, share) in [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)] {
            for (o, v) in out.iter_mut().zip(self.mix[(j0 + dj) * self.w + i0 + di]) {
                *o += v as f32 * share;
            }
        }
        let sum: f32 = out.iter().sum();
        if sum < 1.0 || out[3] >= sum - 0.5 {
            return None;
        }
        Some(out.map(|v| v / sum))
    }

    /// Distance signée (m) au bord de la piste, interpolée (négative dessus)
    pub(crate) fn sd(&self, p: Vec2) -> f32 {
        let f = (p - self.origin) / PAINT_CELL - Vec2::splat(0.5);
        let i0 = (f.x.floor() as i64).clamp(0, self.w as i64 - 2) as usize;
        let j0 = (f.y.floor() as i64).clamp(0, self.h as i64 - 2) as usize;
        let tx = (f.x - i0 as f32).clamp(0.0, 1.0);
        let ty = (f.y - j0 as f32).clamp(0.0, 1.0);
        let v = |i: usize, j: usize| self.sdf[j * self.w + i];
        let a = v(i0, j0) * (1.0 - tx) + v(i0 + 1, j0) * tx;
        let b = v(i0, j0 + 1) * (1.0 - tx) + v(i0 + 1, j0 + 1) * tx;
        a * (1.0 - ty) + b * ty
    }

    /// Pareil, mais juste aussi loin de la grille
    pub(crate) fn far_sd(&self, p: Vec2) -> f32 {
        let end = self.origin + Vec2::new(self.w as f32, self.h as f32) * PAINT_CELL;
        let gap = (self.origin - p).max(p - end).max(Vec2::ZERO).length();
        // (grille posée tout entière sur la piste : elle n'en voit pas le bord,
        // mais ce qu'elle contient est au moins aussi loin qu'elle)
        if gap > 0.0 { (self.sd(p) + gap).max(gap) } else { self.sd(p) }
    }

    /// Direction (à plat) dans laquelle on sort de la piste
    pub(crate) fn outward(&self, p: Vec2) -> Vec2 {
        let e = PAINT_CELL;
        let g = Vec2::new(self.sd(p + Vec2::X * e) - self.sd(p - Vec2::X * e), self.sd(p + Vec2::Y * e) - self.sd(p - Vec2::Y * e));
        g.try_normalize().unwrap_or(Vec2::X)
    }

    /// Murs de la piste peinte : lignes à `iso` mètres au-delà du bord, là
    /// où la grille décide (marching squares), en morceaux continus
    pub(crate) fn wall_lines(&self, iso: f32) -> Vec<Vec<Vec2>> {
        let mut segs: Vec<(Vec2, Vec2)> = Vec::new();
        let c = |i: usize, j: usize| self.origin + Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * PAINT_CELL;
        for j in 0..self.h.saturating_sub(1) {
            for i in 0..self.w.saturating_sub(1) {
                let ks = [j * self.w + i, j * self.w + i + 1, (j + 1) * self.w + i + 1, (j + 1) * self.w + i];
                if !ks.iter().any(|k| self.walls[*k]) {
                    continue;
                }
                let ps = [c(i, j), c(i + 1, j), c(i + 1, j + 1), c(i, j + 1)];
                let vs = ks.map(|k| self.sdf[k] - iso);
                let mut cross: Vec<Vec2> = Vec::new();
                for e in 0..4 {
                    let (a, b) = (e, (e + 1) % 4);
                    if (vs[a] > 0.0) != (vs[b] > 0.0) {
                        let t = vs[a] / (vs[a] - vs[b]);
                        cross.push(ps[a].lerp(ps[b], t));
                    }
                }
                match cross.len() {
                    2 => segs.push((cross[0], cross[1])),
                    4 => {
                        segs.push((cross[0], cross[1]));
                        segs.push((cross[2], cross[3]));
                    }
                    _ => {}
                }
            }
        }
        chain_segments(segs)
    }

    /// Image de la grille, une case sur `step` : largeur, hauteur, et pour
    /// chaque case son état, sa couleur de zone (0 à 3) et si la grille y décide
    pub(crate) fn picture(&self, step: usize) -> (usize, usize, Vec<(u8, u8, bool)>) {
        let step = step.max(1);
        let cells = (0..self.h)
            .step_by(step)
            .flat_map(|j| (0..self.w).step_by(step).map(move |i| j * self.w + i))
            .map(|k| (self.state[k], self.zones.get(k).copied().unwrap_or(0), self.touched[k]))
            .collect();
        (self.w.div_ceil(step), self.h.div_ceil(step), cells)
    }

    pub(crate) fn bounds(&self) -> (Vec2, Vec2) {
        (self.origin, self.origin + Vec2::new(self.w as f32, self.h as f32) * PAINT_CELL)
    }
}

/// Raccords arrondis : remplit les coins rentrants entre deux morceaux de
/// piste, comme si un disque de rayon `round` (m) roulait le long du bord. Un
/// long espace entre deux routes parallèles n'est pas un coin : il reste.
fn round_corners(state: &mut [u8], zones: &mut [u8], may_fill: &[bool], w: usize, h: usize, round: f32) {
    let r2 = (round / PAINT_CELL).powi(2);
    let on: Vec<bool> = state.iter().map(|s| *s != CELL_EMPTY).collect();
    let to_track = edt(&on, w, h);
    let far: Vec<bool> = to_track.iter().map(|d| *d > r2).collect();
    let to_far = edt(&far, w, h);
    let mut fill: Vec<bool> = (0..w * h).map(|k| may_fill[k] && !on[k] && to_far[k] >= r2).collect();
    // d'un seul tenant et trop grand : ce n'est pas un coin
    let limit = (8.0 * r2) as usize;
    let mut seen = vec![false; w * h];
    let around = |k: usize| {
        let (i, j) = (k % w, k / w);
        [(i > 0).then(|| k - 1), (i + 1 < w).then(|| k + 1), (j > 0).then(|| k - w), (j + 1 < h).then(|| k + w)].into_iter().flatten()
    };
    for start in 0..w * h {
        if !fill[start] || seen[start] {
            continue;
        }
        let mut patch = vec![start];
        seen[start] = true;
        let mut next = 0;
        while next < patch.len() {
            let k = patch[next];
            next += 1;
            for n in around(k) {
                if fill[n] && !seen[n] {
                    seen[n] = true;
                    patch.push(n);
                }
            }
        }
        // (une simple fente, elle, est toujours rebouchée)
        let deep = patch.iter().map(|k| to_track[*k]).fold(0.0, f32::max).sqrt() * PAINT_CELL;
        if patch.len() > limit && deep > 0.6 {
            patch.iter().for_each(|k| fill[*k] = false);
        }
    }
    // chaque case prend la couleur de la piste voisine (peinte de préférence)
    let mut queue: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
    for painted in [true, false] {
        queue.extend((0..w * h).filter(|k| on[*k] && zones.get(*k).is_some_and(|z| *z > 0) == painted && around(*k).any(|n| fill[n])));
    }
    while let Some(k) = queue.pop_front() {
        for n in around(k) {
            if fill[n] {
                fill[n] = false;
                state[n] = CELL_ADDED;
                if !zones.is_empty() {
                    zones[n] = zones[k];
                }
                queue.push_back(n);
            }
        }
    }
}

/// Sols fondus sur environ deux mètres de chaque côté d'une couleur peinte
fn soften(state: &[u8], zones: &[u8], w: usize, h: usize) -> Vec<[u8; 4]> {
    const REACH: usize = 4;
    let mut v: Vec<[f32; 4]> = state
        .iter()
        .zip(zones)
        .map(|(s, z)| {
            let mut c = [0.0; 4];
            match (*s, *z) {
                (CELL_EMPTY, _) => {}
                (_, z) if z > 0 => c[z as usize - 1] = 255.0,
                (CELL_ADDED, _) => c[1] = 255.0,
                _ => c[3] = 255.0,
            }
            c
        })
        .collect();
    let mut line: Vec<[f32; 4]> = Vec::new();
    let mut blur = |v: &mut [[f32; 4]], first: usize, step: usize, n: usize| {
        line.clear();
        line.extend((0..n).map(|k| v[first + k * step]));
        let mut sum = [0.0_f32; 4];
        for c in line.iter().take(REACH.min(n)) {
            (0..4).for_each(|m| sum[m] += c[m]);
        }
        for k in 0..n {
            if k + REACH < n {
                (0..4).for_each(|m| sum[m] += line[k + REACH][m]);
            }
            if k > REACH {
                (0..4).for_each(|m| sum[m] -= line[k - REACH - 1][m]);
            }
            v[first + k * step] = sum.map(|s| s / (2 * REACH + 1) as f32);
        }
    };
    for _ in 0..2 {
        for j in 0..h {
            blur(&mut v, j * w, 1, w);
        }
        for i in 0..w {
            blur(&mut v, i, w, h);
        }
    }
    v.into_iter().map(|c| c.map(|x| x.clamp(0.0, 255.0).round() as u8)).collect()
}

/// Distance euclidienne au carré (en cases) de chaque case à la case
/// « cible » la plus proche (Felzenszwalb & Huttenlocher, en deux passes)
fn edt(target: &[bool], w: usize, h: usize) -> Vec<f32> {
    const INF: f32 = 1e12;
    let mut d: Vec<f32> = target.iter().map(|t| if *t { 0.0 } else { INF }).collect();
    let n = w.max(h);
    let mut f = vec![0.0_f32; n];
    let mut out = vec![0.0_f32; n];
    let mut v = vec![0usize; n];
    let mut z = vec![0.0_f32; n + 1];
    // colonnes puis lignes
    for i in 0..w {
        for j in 0..h {
            f[j] = d[j * w + i];
        }
        edt_1d(&f[..h], &mut out[..h], &mut v, &mut z);
        for j in 0..h {
            d[j * w + i] = out[j];
        }
    }
    for j in 0..h {
        f[..w].copy_from_slice(&d[j * w..j * w + w]);
        edt_1d(&f[..w], &mut out[..w], &mut v, &mut z);
        d[j * w..j * w + w].copy_from_slice(&out[..w]);
    }
    d
}

fn edt_1d(f: &[f32], d: &mut [f32], v: &mut [usize], z: &mut [f32]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f32::NEG_INFINITY;
    z[1] = f32::INFINITY;
    for q in 1..n {
        loop {
            let p = v[k];
            let s = ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2.0 * q as f32 - 2.0 * p as f32);
            if s <= z[k] && k > 0 {
                k -= 1;
                continue;
            }
            if s <= z[k] {
                // (k == 0 : on remplace la première parabole)
                v[0] = q;
                z[0] = f32::NEG_INFINITY;
                z[1] = f32::INFINITY;
                break;
            }
            k += 1;
            v[k] = q;
            z[k] = s;
            z[k + 1] = f32::INFINITY;
            break;
        }
    }
    k = 0;
    for q in 0..n {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        let p = v[k];
        let dq = q as f32 - p as f32;
        d[q] = dq * dq + f[p];
    }
}

/// Relie des petits segments bout à bout en lignes continues
fn chain_segments(segs: Vec<(Vec2, Vec2)>) -> Vec<Vec<Vec2>> {
    use std::collections::HashMap;
    let key = |p: Vec2| ((p.x * 200.0).round() as i64, (p.y * 200.0).round() as i64);
    let mut ends: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (k, (a, b)) in segs.iter().enumerate() {
        ends.entry(key(*a)).or_default().push(k);
        ends.entry(key(*b)).or_default().push(k);
    }
    let mut used = vec![false; segs.len()];
    let mut lines = Vec::new();
    for start in 0..segs.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let mut line = vec![segs[start].0, segs[start].1];
        // on prolonge des deux côtés
        for forward in [true, false] {
            loop {
                let tip = if forward { *line.last().unwrap() } else { line[0] };
                let next = ends.get(&key(tip)).and_then(|ks| ks.iter().find(|k| !used[**k]).copied());
                let Some(k) = next else { break };
                used[k] = true;
                let (a, b) = segs[k];
                let other = if key(a) == key(tip) { b } else { a };
                if forward {
                    line.push(other);
                } else {
                    line.insert(0, other);
                }
            }
        }
        if line.len() >= 2 {
            lines.push(line);
        }
    }
    lines
}

// ───────────────────────────── Avec le tracé ─────────────────────────────

impl TrackLayout {
    /// Distance signée (m) au bord de la piste en `p` (négative sur la piste),
    /// pinceau compris
    pub(crate) fn edge_distance(&self, p: Vec2) -> f32 {
        if self.open {
            return -100.0;
        }
        if let Some(m) = self.mask.as_ref().filter(|m| m.touched(p)) {
            return m.sd(p);
        }
        let r = self.uv(p).1;
        (self.inner_r() - r).max(r - self.outer_r())
    }

    /// On peut rouler en `p` (piste d'origine non gommée, ou piste ajoutée)
    pub(crate) fn drivable(&self, p: Vec2) -> bool {
        self.edge_distance(p) <= 0.0
    }

    /// Zone de jeu en `p` (`u` : sa place le long de la piste), couleurs
    /// peintes comprises ; la piste ajoutée sans couleur est neutre
    pub(crate) fn zone_xy(&self, p: Vec2, u: f32) -> Zone {
        if self.open {
            return crate::sphere::frame().place(p).zone().zone();
        }
        self.mask.as_ref().and_then(|m| m.zone(p)).unwrap_or_else(|| self.zone_kind(u))
    }

    /// Part de chaque sol (herbe, asphalte, boue) en `p`, couleurs peintes
    /// comprises ; asphalte sur la piste ajoutée sans couleur
    pub(crate) fn soil_mix_xy(&self, p: Vec2, u: f32, r: f32) -> [f32; 3] {
        if self.open {
            return crate::sphere::frame().place(p).soil();
        }
        let Some(mask) = &self.mask else { return self.soil_mix(u, r) };
        match mask.soils(p) {
            Some(s) => {
                let own = if s[3] > 0.0 { self.soil_mix(u, r) } else { [0.0; 3] };
                [0, 1, 2].map(|k| s[k] + own[k] * s[3])
            }
            None if mask.added(p) => [0.0, 1.0, 0.0],
            None => self.soil_mix(u, r),
        }
    }

    /// Contact avec un mur : si `p` est à moins de `m` du bord (ou au-delà),
    /// de combien il dépasse et la normale du mur vers la piste
    pub(crate) fn wall_contact(&self, p: Vec2, m: f32) -> Option<(f32, Vec2)> {
        if let Some(mask) = self.mask.as_ref().filter(|k| k.touched(p)) {
            let sd = mask.sd(p);
            if sd <= -m {
                return None;
            }
            return Some((sd + m, -mask.outward(p)));
        }
        let (u, r) = self.uv(p);
        let across = self.frame(u).2;
        if r > self.outer_r() - m {
            Some((r - (self.outer_r() - m), -across))
        } else if r < self.inner_r() + m {
            Some(((self.inner_r() + m) - r, across))
        } else {
            None
        }
    }

    /// Plage de `r` où l'on peut rouler en `u`, autour de `r_now` (le ruban,
    /// réduit là où la gomme est passée)
    pub(crate) fn drivable_span(&self, u: f32, r_now: f32) -> (f32, f32) {
        let (inner, outer) = (self.inner_r(), self.outer_r());
        let Some(mask) = &self.mask else { return (inner, outer) };
        let probe = |r: f32| {
            let p = self.point(u, r);
            !mask.touched(p) || mask.sd(p) < -0.3
        };
        // (point de départ : là où l'on est, sinon le plus proche qui roule)
        let mut start = r_now.clamp(inner, outer);
        if !probe(start) {
            let mut found = None;
            for k in 1..=((outer - inner) / 0.5) as i32 {
                for s in [1.0, -1.0] {
                    let r = start + s * k as f32 * 0.5;
                    if r >= inner && r <= outer && probe(r) {
                        found = Some(r);
                        break;
                    }
                }
                if found.is_some() {
                    break;
                }
            }
            match found {
                Some(r) => start = r,
                None => return (inner, outer),
            }
        }
        let mut lo = start;
        while lo - 0.5 >= inner && probe(lo - 0.5) {
            lo -= 0.5;
        }
        let mut hi = start;
        while hi + 0.5 <= outer && probe(hi + 0.5) {
            hi += 0.5;
        }
        (lo, hi)
    }
}

/// Zone de jeu en un point du monde
pub(crate) fn zone_at_point(p: Vec2) -> Zone {
    let lay = layout();
    lay.zone_xy(p, lay.uv(p).0)
}

/// Part de chaque sol (herbe, béton/asphalte, boue) en un point du monde
pub(crate) fn soil_mix_at(p: Vec2) -> [f32; 3] {
    let lay = layout();
    let (u, r) = lay.uv(p);
    lay.soil_mix_xy(p, u, r)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paint(strokes: Vec<TrackBrush>) -> TrackLayout {
        let mut c = CircuitData::from_preset(ShapePreset::Ring, 1.0, 1.0);
        c.paint = strokes;
        TrackLayout::build(&c)
    }

    fn line(a: [f32; 2], b: [f32; 2], radius: f32) -> TrackBrush {
        TrackBrush { to: Some(b), ..TrackBrush::dab(a.into(), radius) }
    }

    #[test]
    fn traits_et_cercles_font_de_la_piste() {
        // (anneau de 40 m de rayon, 16 m de large : l'intérieur est vide)
        let l = paint(vec![line([-20.0, 0.0], [20.0, 0.0], 3.0), TrackBrush { ring: Some(12.0), ..TrackBrush::dab(Vec2::ZERO, 2.0) }]);
        assert!(l.drivable(Vec2::new(5.0, 2.0)) && l.drivable(Vec2::new(0.0, 12.0)));
        assert!(!l.drivable(Vec2::new(0.0, 7.0)) && !l.drivable(Vec2::new(0.0, 20.0)));
        // un trait de gomme
        let l = paint(vec![line([-20.0, 0.0], [20.0, 0.0], 3.0), TrackBrush { add: false, ..line([0.0, -9.0], [0.0, 9.0], 1.5) }]);
        assert!(!l.drivable(Vec2::ZERO) && l.drivable(Vec2::new(6.0, 0.0)));
    }

    #[test]
    fn les_couleurs_changent_la_zone_et_le_sol() {
        let red = TrackBrush { zone: Some(ZoneKind::Use), ..line([-20.0, 0.0], [20.0, 0.0], 4.0) };
        // (u = 0.1 du tour : zone verte ; on la colorie en neutre)
        let spot = paint(vec![]).point(0.1 * TAU, paint(vec![]).mid_r);
        let grey = TrackBrush { zone: Some(ZoneKind::Neutral), tint: true, ..TrackBrush::dab(spot, 5.0) };
        let l = paint(vec![red, grey]);
        let at = |p: Vec2| (l.zone_xy(p, l.uv(p).0), l.soil_mix_xy(p, l.uv(p).0, l.uv(p).1));
        assert!(matches!(at(Vec2::ZERO).0, Zone::Use) && at(Vec2::ZERO).1[2] > 0.99);
        assert!(matches!(at(spot).0, Zone::Neutral) && at(spot).1[1] > 0.99);
        // (colorier n'ajoute pas de piste et ne touche pas aux murs)
        assert!(!l.mask.as_ref().unwrap().touched(spot));
    }

    #[test]
    fn les_coins_s_arrondissent_mais_pas_les_vieux_circuits() {
        let cross = |smooth: bool| {
            let s = |a, b| TrackBrush { smooth, ..line(a, b, 3.0) };
            paint(vec![s([-15.0, 0.0], [15.0, 0.0]), s([0.0, -15.0], [0.0, 15.0])])
        };
        let corner = Vec2::splat(3.4);
        assert!(cross(true).drivable(corner) && !cross(false).drivable(corner));
        // deux routes parallèles à 4 m l'une de l'autre restent séparées
        let l = paint(vec![line([-18.0, -4.0], [18.0, -4.0], 2.0), line([-18.0, 4.0], [18.0, 4.0], 2.0)]);
        assert!(!l.drivable(Vec2::ZERO));
    }

    #[test]
    fn un_vieux_coup_de_pinceau_se_relit() {
        let old: TrackBrush = serde_json::from_str(r#"{"x":1.0,"z":2.0,"radius":3.0,"add":true}"#).unwrap();
        assert!(!old.smooth && old.zone.is_none() && old.beyond(Vec2::new(1.0, 6.0)) == 1.0);
        assert_eq!(serde_json::to_string(&old).unwrap(), r#"{"x":1.0,"z":2.0,"radius":3.0,"add":true}"#);
    }
}
