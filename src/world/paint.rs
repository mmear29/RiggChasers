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
//! La piste ajoutée est une zone neutre, en asphalte (comme la zone grise).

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
}

/// Taille d'une case de la grille de peinture (m)
pub(crate) const PAINT_CELL: f32 = 0.25;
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
}

impl PaintMask {
    /// La grille de peinture d'un tracé (None : pas de pinceau)
    pub(crate) fn build(lay: &TrackLayout, strokes: &[TrackBrush]) -> Option<Self> {
        if strokes.is_empty() {
            return None;
        }
        let mut lo = Vec2::splat(f32::MAX);
        let mut hi = Vec2::splat(f32::MIN);
        for s in strokes {
            let c = Vec2::new(s.x, s.z);
            lo = lo.min(c - Vec2::splat(s.radius + GRID_MARGIN));
            hi = hi.max(c + Vec2::splat(s.radius + GRID_MARGIN));
        }
        let w = ((hi.x - lo.x) / PAINT_CELL).ceil() as usize + 1;
        let h = ((hi.y - lo.y) / PAINT_CELL).ceil() as usize + 1;
        // (garde-fou : une grille démesurée resterait utilisable mais lente)
        if w * h > 6_000_000 {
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
        for s in strokes {
            let c = Vec2::new(s.x, s.z);
            let reach = s.radius + TOUCH_MARGIN + WALL_MARGIN_EXTRA;
            let (i0, j0) = (((c.x - reach - lo.x) / PAINT_CELL).floor().max(0.0) as usize, ((c.y - reach - lo.y) / PAINT_CELL).floor().max(0.0) as usize);
            let (i1, j1) = ((((c.x + reach - lo.x) / PAINT_CELL).ceil() as usize).min(w - 1), (((c.y + reach - lo.y) / PAINT_CELL).ceil() as usize).min(h - 1));
            for j in j0..=j1 {
                for i in i0..=i1 {
                    let d = center(i, j).distance(c);
                    let k = j * w + i;
                    if d <= s.radius {
                        state[k] = if !s.add {
                            CELL_EMPTY
                        } else if ribbon[k] {
                            CELL_TRACK
                        } else {
                            CELL_ADDED
                        };
                    }
                    if d <= s.radius + TOUCH_MARGIN {
                        touched[k] = true;
                    }
                    if d <= reach {
                        walls[k] = true;
                    }
                }
            }
        }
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
        Some(PaintMask { origin: lo, w, h, state, sdf, touched, walls })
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
        self.sd(p) + (self.origin - p).max(p - end).max(Vec2::ZERO).length()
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

    /// Cases de la grille (pour dessiner la piste ajoutée) : centre et état,
    /// une case sur `step`
    pub(crate) fn cells(&self, step: usize) -> impl Iterator<Item = (Vec2, u8, bool)> + '_ {
        let step = step.max(1);
        (0..self.h).step_by(step).flat_map(move |j| {
            (0..self.w).step_by(step).map(move |i| {
                let k = j * self.w + i;
                (self.origin + Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * PAINT_CELL, self.state[k], self.touched[k])
            })
        })
    }

    pub(crate) fn bounds(&self) -> (Vec2, Vec2) {
        (self.origin, self.origin + Vec2::new(self.w as f32, self.h as f32) * PAINT_CELL)
    }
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

    /// Piste ajoutée au pinceau en `p` (zone neutre, asphalte)
    pub(crate) fn added_at(&self, p: Vec2) -> bool {
        self.mask.as_ref().is_some_and(|m| m.added(p))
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

/// Zone de jeu en un point du monde : la piste ajoutée au pinceau est neutre
pub(crate) fn zone_at_point(p: Vec2) -> Zone {
    let lay = layout();
    if lay.added_at(p) {
        return Zone::Neutral;
    }
    lay.zone_kind(lay.uv(p).0)
}

/// Part de chaque sol (herbe, béton/asphalte, boue) en un point du monde :
/// asphalte sur la piste ajoutée au pinceau
pub(crate) fn soil_mix_at(p: Vec2) -> [f32; 3] {
    let lay = layout();
    if lay.added_at(p) {
        return [0.0, 1.0, 0.0];
    }
    let (u, r) = lay.uv(p);
    lay.soil_mix(u, r)
}
