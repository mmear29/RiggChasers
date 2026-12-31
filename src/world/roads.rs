//! Le réseau de routes : la piste d'origine et les routes ajoutées au
//! pinceau, réduites à leur ligne du milieu, avec leurs carrefours. Il sert à
//! deux choses : les raccourcis des PNJ (`plan`), et le trajet du camion
//! déplacé à la souris dans l'éditeur (`reroute`), qui passe alors par
//! d'autres routes, toujours au milieu.
//!
//! La piste d'origine garde sa ligne centrale exacte. Pour les routes
//! ajoutées, la grille du pinceau est amincie jusqu'à une ligne d'une case ;
//! les culs-de-sac et les passages trop étroits sont retirés.
//!
//! Tout se déduit du fichier du circuit : rien ne passe par le réseau.

use crate::*;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// Essai de boue : écart (m) du camion à la ligne du milieu, vers l'extérieur
const LAB_TRUCK: f32 = 4.0;

/// Une étape du trajet du camion : l'endroit du tracé que l'auteur a attrapé,
/// et la route où il l'a lâché
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub(crate) struct TruckVia {
    pub(crate) from: [f32; 2],
    pub(crate) to: [f32; 2],
}

/// Espacement des points du réseau (m)
const STEP: f32 = 2.0;
/// Demi-largeur (m) en dessous de laquelle ni le camion ni un PNJ ne passe
const NARROW: f32 = 2.0;
/// On peut lâcher le trajet du camion jusqu'à cette distance (m) du milieu
/// d'une route
const SNAP: f32 = 15.0;
/// Case de la grille amincie (m)
const CELL: f32 = 0.5;

// ───────────────────────────── Une ligne à suivre ─────────────────────────────

/// Une ligne à pas régulier, ouverte ou fermée : le trajet du camion, ou le
/// chemin d'un PNJ. `s` : distance (m) depuis son début ; `off` : écart sur le
/// côté, du même côté que les `r` croissants de la piste.
#[derive(Clone, Debug)]
pub(crate) struct RoadLine {
    pts: Vec<Vec2>,
    tan: Vec<Vec2>,
    curv: Vec<f32>,
    /// Demi-largeur de la route en chaque point
    wide: Vec<f32>,
    ds: f32,
    closed: bool,
    pub(crate) length: f32,
}

impl RoadLine {
    /// Rééchantillonne une ligne (avec ses largeurs) tous les `step` mètres
    fn new(line: &[(Vec2, f32)], step: f32, closed: bool) -> Option<RoadLine> {
        let line = resample(line, step, closed);
        let n = line.len();
        if n < 4 {
            return None;
        }
        let pts: Vec<Vec2> = line.iter().map(|l| l.0).collect();
        let at = |i: i64| if closed { pts[i.rem_euclid(n as i64) as usize] } else { pts[i.clamp(0, n as i64 - 1) as usize] };
        let tan: Vec<Vec2> = (0..n as i64).map(|i| (at(i + 1) - at(i - 1)).normalize_or(Vec2::X)).collect();
        let turn = ((2.0 / step).round() as i64).max(1);
        let dir = |i: i64| if closed { tan[i.rem_euclid(n as i64) as usize] } else { tan[i.clamp(0, n as i64 - 1) as usize] };
        let curv = (0..n as i64).map(|i| dir(i - turn).angle_to(dir(i + turn)) / (2 * turn) as f32 / step).collect();
        let spans = if closed { n } else { n - 1 };
        let length = (0..spans as i64).map(|i| at(i).distance(at(i + 1))).sum::<f32>();
        Some(RoadLine { wide: line.iter().map(|l| l.1).collect(), tan, curv, ds: length / spans as f32, closed, length, pts })
    }

    fn slot(&self, s: f32) -> (usize, usize, f32) {
        let n = self.pts.len();
        let f = if self.closed { s.rem_euclid(self.length) / self.ds } else { (s / self.ds).clamp(0.0, (n - 1) as f32) };
        let i = (f as usize).min(n - 1);
        let j = if self.closed { (i + 1) % n } else { (i + 1).min(n - 1) };
        (i, j, f - i as f32)
    }

    /// (point, direction, côté des écarts positifs, courbure) en `s`
    pub(crate) fn frame(&self, s: f32) -> (Vec2, Vec2, Vec2, f32) {
        let (i, j, t) = self.slot(s);
        let tan = self.tan[i].lerp(self.tan[j], t).normalize_or(self.tan[i]);
        (self.pts[i].lerp(self.pts[j], t), tan, Vec2::new(tan.y, -tan.x), self.curv[i] + (self.curv[j] - self.curv[i]) * t)
    }

    pub(crate) fn point(&self, s: f32, off: f32) -> Vec2 {
        let (p, _, side, _) = self.frame(s);
        p + side * off
    }

    /// Demi-largeur de la route en `s`
    pub(crate) fn half(&self, s: f32) -> f32 {
        let (i, j, _) = self.slot(s);
        self.wide[i].min(self.wide[j])
    }

    /// (s, écart) du point de la ligne le plus proche de `p`
    pub(crate) fn uv(&self, p: Vec2) -> (f32, f32) {
        self.uv_within(p, 0.0, self.length)
    }

    /// Pareil, en ne cherchant qu'entre `from` et `to` mètres
    pub(crate) fn uv_within(&self, p: Vec2, from: f32, to: f32) -> (f32, f32) {
        let n = self.pts.len();
        let last = if self.closed { n } else { n - 1 };
        let lo = ((from / self.ds) as usize).min(last - 1);
        let hi = ((to / self.ds).ceil() as usize).clamp(lo + 1, last);
        // un point tous les deux mètres, puis tous ceux autour du meilleur
        let skip = ((2.0 / self.ds) as usize).max(1);
        let d = |i: usize| self.pts[i % n].distance_squared(p);
        let near = |a: &usize, b: &usize| d(*a).total_cmp(&d(*b));
        let rough = (lo..=hi).step_by(skip).min_by(near).unwrap_or(lo);
        let best = (rough.saturating_sub(skip).max(lo)..=(rough + skip).min(hi)).min_by(near).unwrap_or(rough);
        let mut found = (f32::MAX, 0.0);
        for i in [best.saturating_sub(1).max(lo), best.min(hi - 1)] {
            let (a, b) = (self.pts[i % n], self.pts[(i + 1) % n]);
            let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
            let gap = p.distance(a.lerp(b, t));
            if gap < found.0 {
                found = (gap, (i as f32 + t) * self.ds);
            }
        }
        // (au-delà d'un bout d'une ligne ouverte : la distance, pas seulement
        // l'écart de côté)
        let (at, _, side, _) = self.frame(found.1);
        let across = (p - at).dot(side);
        let beyond = !self.closed && (found.1 <= 0.0 || found.1 >= self.length - 1e-3);
        (found.1, if beyond { found.0.copysign(across) } else { across })
    }

    /// Distance (m) de `a` à `b` le long de la ligne, dans son sens (négative :
    /// `b` est avant)
    pub(crate) fn gap(&self, a: f32, b: f32) -> f32 {
        if self.closed { (b - a + self.length * 0.5).rem_euclid(self.length) - self.length * 0.5 } else { b - a }
    }

    #[cfg(test)]
    pub(crate) fn points(&self) -> &[Vec2] {
        &self.pts
    }
}

fn resample(line: &[(Vec2, f32)], step: f32, closed: bool) -> Vec<(Vec2, f32)> {
    let n = line.len();
    if n < 2 {
        return line.to_vec();
    }
    let spans = if closed { n } else { n - 1 };
    let mut cum = vec![0.0_f32];
    for i in 0..spans {
        cum.push(cum[i] + line[i].0.distance(line[(i + 1) % n].0));
    }
    let count = ((cum[spans] / step).round() as usize).max(1);
    let mut k = 0;
    (0..if closed { count } else { count + 1 })
        .map(|c| {
            let s = cum[spans] * c as f32 / count as f32;
            while k + 1 < spans && cum[k + 1] < s {
                k += 1;
            }
            let t = ((s - cum[k]) / (cum[k + 1] - cum[k]).max(1e-6)).clamp(0.0, 1.0);
            let (a, b) = (line[k], line[(k + 1) % n]);
            (a.0.lerp(b.0, t), a.1 + (b.1 - a.1) * t)
        })
        .collect()
}

/// L'itinéraire d'un PNJ : sa ligne, et les points du réseau par où il passe
#[derive(Clone, Debug)]
pub(crate) struct Route {
    pub(crate) line: std::sync::Arc<RoadLine>,
    pub(crate) nodes: Vec<u32>,
}

// ───────────────────────────── Le réseau ─────────────────────────────

#[derive(Clone, Copy, Debug)]
struct Link {
    from: u32,
    to: u32,
    len: f32,
    dir: Vec2,
    /// Barré dans ce sens, pour une voiture (voir `one_way`)
    shut: bool,
}

#[derive(Clone, Default, Debug)]
pub(crate) struct RoadNet {
    pub(crate) pts: Vec<Vec2>,
    /// Demi-largeur de la route en chaque point
    wide: Vec<f32>,
    /// Les `main` premiers points sont ceux de la piste d'origine, dans le
    /// sens de la course
    pub(crate) main: usize,
    links: Vec<Link>,
    /// Liens qui partent de chaque point : `links[first[k]..first[k + 1]]`
    first: Vec<u32>,
}

/// Ce que coûte (en mètres) de tourner d'une direction à l'autre : rien tout
/// droit, une dizaine de mètres à angle droit, très cher en épingle
fn turn_cost(a: Vec2, b: Vec2) -> f32 {
    let c = a.dot(b);
    if c < -0.4 { 90.0 } else if c < 0.94 { 7.0 * (1.0 - c) } else { 0.0 }
}

/// Place libre (m) autour d'un point : jusqu'au mur, à une station ou à un
/// objet importé qui arrête les voitures
/// (négatif : dehors, ou dedans)
fn room(lay: &TrackLayout, p: Vec2) -> f32 {
    let mut free = -lay.edge_distance(p);
    for s in &lay.data.stations {
        let (a, b) = s.local(p);
        let (x, y) = ((a - (STATION_A.0 + STATION_A.1) * 0.5).abs() - (STATION_A.1 - STATION_A.0) * 0.5, (b - (STATION_B.0 + STATION_B.1) * 0.5).abs() - (STATION_B.1 - STATION_B.0) * 0.5);
        free = free.min(Vec2::new(x.max(0.0), y.max(0.0)).length() + x.max(y).min(0.0));
    }
    lay.solids.iter().filter(|s| s.blocks()).fold(free, |free, s| free.min(s.distance(p)))
}

/// L'arrière d'un tremplin arrête les voitures, et un booster à contresens
/// les repousse : sans la place de passer à côté, la route est à sens unique
fn one_way(lay: &TrackLayout, p: Vec2, dir: Vec2, wide: f32) -> bool {
    let on = |c: Vec2, f: Vec2, side: Vec2, l: f32, w: f32| {
        let d = p - c;
        let half = (f.dot(dir) * w).abs().max((side.dot(dir) * l).abs()) * 0.5;
        d.dot(f).abs() < l * 0.5 + 1.0 && d.dot(side).abs() < w * 0.5 + 1.0 && f.dot(dir) < 0.6 && wide - half < 2.4
    };
    let ramp = lay.data.tremplins.iter().any(|t| on(t.center(), t.axes().0, t.axes().1, t.size().0, t.size().1));
    ramp || lay.data.boosters.iter().any(|b| on(b.center(), b.axes().0, b.axes().1, b.size().0, b.size().1))
}

/// Résultat d'une recherche : coût et provenance de chaque lien parcouru
struct Reach {
    cost: Vec<f32>,
    prev: Vec<u32>,
}

const NONE: u32 = u32::MAX;

#[derive(PartialEq)]
struct Step(f32, u32);
impl Eq for Step {}
impl Ord for Step {
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}
impl PartialOrd for Step {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl RoadNet {
    /// Le réseau d'un circuit (vide s'il n'a aucune route ajoutée)
    pub(crate) fn build(lay: &TrackLayout) -> RoadNet {
        let Some(mask) = &lay.mask else { return RoadNet::default() };
        let sides = side_roads(lay, mask);
        if sides.is_empty() {
            return RoadNet::default();
        }
        let main = ((lay.length / STEP).round() as usize).max(8);
        let u = |k: usize| k as f32 / main as f32 * TAU;
        let mut net = RoadNet { main, ..default() };
        let mut open = Vec::with_capacity(main);
        for k in 0..main {
            let (lo, hi) = lay.drivable_span(u(k), lay.mid_r);
            net.pts.push(lay.point(u(k), lay.mid_r));
            net.wide.push(lay.half_w);
            open.push(hi - lo >= NARROW * 2.0 && lay.drivable(lay.point(u(k), (lo + hi) * 0.5)));
        }
        let mut pairs: Vec<(u32, u32)> = (0..main).filter(|k| open[*k] && open[(k + 1) % main]).map(|k| (k as u32, ((k + 1) % main) as u32)).collect();
        // les bouts des routes ajoutées : la piste d'origine, ou un carrefour
        let mut crossings: std::collections::HashMap<usize, u32> = default();
        for road in sides {
            let mut line = road.line;
            let ends = road.ends.map(|e| match e {
                End::Main(k) => k as u32 % main as u32,
                End::Cross(id, p) => *crossings.entry(id).or_insert_with(|| {
                    net.pts.push(p);
                    net.wide.push(room(lay, p));
                    net.pts.len() as u32 - 1
                }),
            });
            if ends.iter().any(|e| (*e as usize) < main && !open[*e as usize]) {
                continue;
            }
            line[0].0 = net.pts[ends[0] as usize];
            line.last_mut().unwrap().0 = net.pts[ends[1] as usize];
            let line = resample(&line, STEP, false);
            let mut from = ends[0];
            for (p, w) in &line[1..line.len() - 1] {
                net.pts.push(*p);
                net.wide.push(*w);
                pairs.push((from, net.pts.len() as u32 - 1));
                from = net.pts.len() as u32 - 1;
            }
            if from != ends[1] {
                pairs.push((from, ends[1]));
            }
        }
        for (a, b) in pairs {
            for (from, to) in [(a, b), (b, a)] {
                let d = net.pts[to as usize] - net.pts[from as usize];
                let dir = d.normalize_or(Vec2::X);
                let shut = one_way(lay, net.pts[to as usize], dir, net.wide[to as usize]);
                net.links.push(Link { from, to, len: d.length().max(0.01), dir, shut });
            }
        }
        net.links.sort_by_key(|l| (l.from, l.to));
        net.first = (0..=net.pts.len() as u32).map(|k| net.links.partition_point(|l| l.from < k) as u32).collect();
        net
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.pts.is_empty()
    }

    fn out(&self, k: u32) -> std::ops::Range<u32> {
        self.first[k as usize]..self.first[k as usize + 1]
    }

    /// Lien qui roule à contresens sur la piste d'origine
    fn wrong_way(&self, l: &Link) -> bool {
        let m = self.main as u32;
        l.from < m && l.to < m && (l.to + 1) % m == l.from
    }

    /// Plus courts chemins depuis `starts` (liens, avec leur coût d'entrée).
    /// Pas de demi-tour sur place. `enter` : coût en plus d'un lien (None :
    /// interdit) ; `stop` : on ne va pas plus loin que ce point. `skip` : part
    /// du tour (0 à 1) qu'une route ajoutée a le droit de sauter.
    fn explore(&self, starts: &[(u32, f32)], enter: &dyn Fn(&Link) -> Option<f32>, stop: &dyn Fn(u32) -> bool, skip: f32) -> Reach {
        let mut r = Reach { cost: vec![f32::MAX; self.links.len()], prev: vec![NONE; self.links.len()] };
        // (dernier point de la piste d'origine par où l'on est passé)
        let mut gate = vec![NONE; self.links.len()];
        let mut heap = BinaryHeap::new();
        let m = self.main as u32;
        for (e, c) in starts {
            if *c < r.cost[*e as usize] {
                r.cost[*e as usize] = *c;
                let l = &self.links[*e as usize];
                gate[*e as usize] = if l.to < m { l.to } else if l.from < m { l.from } else { NONE };
                heap.push(Step(*c, *e));
            }
        }
        while let Some(Step(c, e)) = heap.pop() {
            let l = self.links[e as usize];
            if c > r.cost[e as usize] || stop(l.to) {
                continue;
            }
            for f in self.out(l.to) {
                let n = &self.links[f as usize];
                if n.to == l.from {
                    continue;
                }
                let Some(more) = enter(n) else { continue };
                let g = gate[e as usize];
                if n.to < m && n.from >= m && g != NONE && ((n.to + m - g) % m) as f32 > skip * m as f32 {
                    continue;
                }
                let cost = c + n.len + more + turn_cost(l.dir, n.dir);
                if cost < r.cost[f as usize] {
                    r.cost[f as usize] = cost;
                    r.prev[f as usize] = e;
                    gate[f as usize] = if n.to < m { n.to } else { g };
                    heap.push(Step(cost, f));
                }
            }
        }
        r
    }

    /// Les points du chemin qui finit par ce lien
    fn walk(&self, r: &Reach, mut e: u32) -> Vec<u32> {
        let mut out = vec![self.links[e as usize].to];
        loop {
            out.push(self.links[e as usize].from);
            e = r.prev[e as usize];
            if e == NONE {
                break;
            }
        }
        out.reverse();
        out
    }

    fn nearest(&self, p: Vec2, ok: impl Fn(u32) -> bool) -> Option<(u32, f32)> {
        (0..self.pts.len() as u32).filter(|k| ok(*k)).map(|k| (k, self.pts[k as usize].distance(p))).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Chemin d'une voiture en `pos` (qui regarde vers `fwd`) jusqu'à `goal`
    /// (None : jusqu'à la piste d'origine, au plus court), à prendre de préférence dans le sens `heading`. Jamais à contresens sur
    /// la piste d'origine. None : rien d'autre à faire que suivre la piste.
    /// `skip` : voir `explore` ; `side` : ce que compte un mètre de route
    /// ajoutée ; `old` : le chemin suivi jusqu'ici, gardé à longueur presque
    /// égale.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn plan(&self, lay: &TrackLayout, pos: Vec2, fwd: Vec2, goal: Option<Vec2>, heading: Option<Vec2>, skip: f32, side: f32, old: Option<&Route>) -> Option<Route> {
        if self.is_empty() {
            return None;
        }
        let m = self.main as u32;
        let forward = |l: &Link| !self.wrong_way(l);
        let near = self.nearest(pos, |_| true)?.1;
        let mut starts = Vec::new();
        for (e, l) in self.links.iter().enumerate() {
            let d = self.pts[l.from as usize].distance(pos);
            if d < near + STEP * 1.5 && forward(l) && !l.shut {
                starts.push((e as u32, d + l.len + 14.0 * (1.0 - fwd.dot(l.dir))));
            }
        }
        let mut kept = vec![false; self.pts.len()];
        for k in old.iter().flat_map(|r| &r.nodes) {
            // (le circuit a pu changer depuis)
            if let Some(k) = kept.get_mut(*k as usize) {
                *k = true;
            }
        }
        let enter = |l: &Link| {
            if !forward(l) || l.shut {
                return None;
            }
            if l.from < m && l.to < m {
                return Some(0.0);
            }
            Some(l.len * (side - 1.0 - if kept[l.to as usize] { 0.15 } else { 0.0 }))
        };
        let r = self.explore(&starts, &enter, &|_| false, skip);
        let reach = goal.map_or(0.0, |g| self.nearest(g, |_| true).map_or(0.0, |n| n.1));
        // (ce qui reste à faire une fois au bout de ce lien ; None : trop loin)
        let left = |l: &Link| {
            let p = self.pts[l.to as usize];
            match goal {
                Some(g) => Some(p.distance(g)).filter(|d| *d < reach + STEP),
                None => (l.to < m).then_some(0.0),
            }
        };
        let (_, last) = self
            .links
            .iter()
            .enumerate()
            .filter(|(e, _)| r.cost[*e] < f32::MAX)
            .filter_map(|(e, l)| Some((r.cost[e] + left(l)? + heading.map_or(0.0, |h| 30.0 * (1.0 - h.dot(l.dir))), e as u32)))
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        let mut nodes = self.walk(&r, last);
        if nodes.iter().all(|k| *k < m) {
            return None;
        }
        // un peu de route avant la voiture et après le but
        nodes.dedup();
        for _ in 0..(40.0 / STEP) as usize {
            let (a, b) = (nodes[nodes.len() - 2], nodes[nodes.len() - 1]);
            let dir = (self.pts[b as usize] - self.pts[a as usize]).normalize_or(Vec2::X);
            let next = self.out(b).map(|f| &self.links[f as usize]).filter(|l| l.to != a && forward(l)).max_by(|x, y| x.dir.dot(dir).total_cmp(&y.dir.dot(dir)));
            let Some(next) = next else { break };
            nodes.push(next.to);
        }
        let mut line: Vec<(Vec2, f32)> = nodes.iter().map(|k| (self.pts[*k as usize], self.wide[*k as usize])).collect();
        let back = (line[0].0 - line[1].0).normalize_or(-fwd);
        line.insert(0, (line[0].0 + back * 8.0, line[0].1));
        let line = self.curve(lay, &line, &self.corners(&nodes, false), 12, 1.0, false)?;
        Some(Route { line: std::sync::Arc::new(line), nodes })
    }

    /// Les carrefours où le chemin change de route (là, on arrondira)
    fn corners(&self, nodes: &[u32], closed: bool) -> Vec<Vec2> {
        let n = nodes.len();
        let at = |i: usize| nodes[i % n];
        (0..n)
            .filter(|i| closed || (*i > 0 && i + 1 < n))
            .filter(|i| {
                let (a, b, c) = (at(i + n - 1), at(*i), at(i + 1));
                let p = |k: u32| self.pts[k as usize];
                let bend = (p(b) - p(a)).angle_to(p(c) - p(b)).abs();
                let main = |k: u32| (k as usize) < self.main;
                self.out(b).len() > 2 && (bend > 0.12 || main(a) != main(c)) || bend > 0.5
            })
            .map(|i| self.pts[at(i) as usize])
            .collect()
    }

    /// La ligne lisse qui passe par ces points, arrondie aux carrefours et
    /// tenue à l'écart des murs. `tight` : passes pour la tendre.
    fn curve(&self, lay: &TrackLayout, line: &[(Vec2, f32)], corners: &[Vec2], tight: usize, step: f32, closed: bool) -> Option<RoadLine> {
        const FINE: f32 = 1.0;
        let base = resample(line, FINE, closed);
        let n = base.len() as i64;
        if n < 6 {
            return None;
        }
        let at = |v: &[(Vec2, f32)], i: i64| if closed { v[i.rem_euclid(n) as usize] } else { v[i.clamp(0, n - 1) as usize] };
        let round = |v: &[(Vec2, f32)], sigma: &dyn Fn(Vec2, f32) -> f32| -> Vec<(Vec2, f32)> {
            (0..n)
                .map(|i| {
                    let (p, w) = v[i as usize];
                    let sg = sigma(p, w);
                    if sg < 0.3 {
                        return (p, w);
                    }
                    // (près du bout d'une ligne ouverte : moins loin, des deux côtés)
                    let room = if closed { n / 3 } else { i.min(n - 1 - i) };
                    let reach = ((sg * 2.5).ceil() as i64).min(room);
                    let (mut sum, mut total) = (Vec2::ZERO, 0.0);
                    for k in -reach..=reach {
                        let g = (-0.5 * (k as f32 / sg).powi(2)).exp();
                        sum += at(v, i + k).0 * g;
                        total += g;
                    }
                    (sum / total, w)
                })
                .collect()
        };
        // là où il change de route : la ligne se tend, sans se rapprocher des
        // murs plus que le milieu des routes d'avant et d'après. Une route
        // garde donc son milieu, une grande place se traverse tout droit et
        // un carrefour se prend en arrondi.
        let near = |p: Vec2| corners.iter().any(|c| c.distance(p) < 24.0);
        let loose: Vec<bool> = base.iter().map(|l| near(l.0) || lay.uv(l.0).1 - lay.mid_r > lay.half_w * 0.5 || lay.uv(l.0).1 - lay.mid_r < -lay.half_w * 0.5).collect();
        let side_room = |i: i64, way: i64| (0..=34).map(|k| at(&base, i + way * k).1).fold(f32::MAX, f32::min);
        let need: Vec<f32> = (0..n).map(|i| side_room(i, 1).min(side_room(i, -1)) - 0.15).collect();
        let mut line = base;
        // (d'abord à grands pas, pour que tout le morceau se tende vite)
        for (reach, times) in [(16_i64, tight), (8, tight), (4, tight), (2, tight)] {
            for _ in 0..times {
                let mut moved = 0.0_f32;
                for i in 0..n {
                    if !loose[i as usize] || !closed && (i < reach || i + reach >= n) {
                        continue;
                    }
                    let p = line[i as usize].0;
                    let aim = (at(&line, i - reach).0 + at(&line, i + reach).0) * 0.5;
                    for part in [1.0, 0.4, 0.1] {
                        let q = p.lerp(aim, part);
                        if room(lay, q) > need[i as usize] {
                            line[i as usize].0 = q;
                            moved = moved.max(p.distance(q));
                            break;
                        }
                    }
                }
                if moved < 0.01 {
                    break;
                }
            }
        }
        let mut line = round(&line, &|p, w| {
            // (l'arrondi s'éteint peu à peu, sinon il ferait un angle)
            let d = corners.iter().map(|c| c.distance(p)).fold(f32::MAX, f32::min);
            let k = ((34.0 - d) / 18.0).clamp(0.0, 1.0);
            let side = 1.5 * (lay.uv(p).1 - lay.mid_r).abs().min(1.0);
            side + ((w * 0.9).clamp(1.5, 6.0) - side).max(0.0) * k * k * (3.0 - 2.0 * k)
        });
        // trop près d'un mur dans un virage : on s'en écarte
        for _ in 0..12 {
            let mut moved = false;
            for ((p, w), loose) in line.iter_mut().zip(&loose) {
                if !loose {
                    continue;
                }
                let need = (TRUCK_HALF_WIDTH + 0.7).min(*w);
                let d = -room(lay, *p);
                if d > -need && d < 6.0 {
                    let e = 0.4;
                    let slope = Vec2::new(room(lay, *p - Vec2::X * e) - room(lay, *p + Vec2::X * e), room(lay, *p - Vec2::Y * e) - room(lay, *p + Vec2::Y * e));
                    *p -= slope.normalize_or_zero() * (d + need).min(0.6);
                    moved = true;
                }
            }
            if !moved {
                break;
            }
            line = round(&line, &|p, _| if corners.iter().any(|c| c.distance(p) < 20.0) { 0.8 } else { 0.0 });
        }
        RoadLine::new(&line, step, closed)
    }

    // ───────────────────────── Trajet du camion ─────────────────────────

    /// Le tour du camion qui passe par toutes ces étapes. Chacune change le
    /// tour laissé par les précédentes. Rend aussi celles qui n'ont pas marché.
    fn tour(&self, vias: &[TruckVia]) -> (Vec<u32>, Vec<usize>) {
        let mut tour: Vec<u32> = (0..self.main as u32).collect();
        let mut failed = Vec::new();
        for (i, v) in vias.iter().enumerate() {
            match self.detour(&tour, v) {
                Some(t) => tour = t,
                None => failed.push(i),
            }
        }
        (tour, failed)
    }

    /// Le tour passe par `via.to` à la place du morceau où est `via.from` : on
    /// le quitte à un carrefour d'avant, on le reprend à un carrefour d'après
    fn detour(&self, tour: &[u32], via: &TruckVia) -> Option<Vec<u32>> {
        let n = tour.len();
        let mut place = vec![usize::MAX; self.pts.len()];
        for (i, k) in tour.iter().enumerate() {
            place[*k as usize] = i;
        }
        let on = |k: u32| place[k as usize] != usize::MAX;
        let (grab, _) = self.nearest(via.from.into(), on)?;
        let (goal, gap) = self.nearest(via.to.into(), |_| true)?;
        if on(goal) || gap > SNAP {
            return None;
        }
        let s0 = place[grab as usize];
        let ahead = |k: u32| (place[k as usize] + n - s0) % n;
        let heading = |i: usize| (self.pts[tour[(i + 1) % n] as usize] - self.pts[tour[i % n] as usize]).normalize_or(Vec2::X);
        // depuis le point voulu, dans chaque direction, jusqu'au tour actuel
        struct Arm {
            first: Vec2,
            cost: f32,
            path: Vec<u32>,
            at: u32,
            last: Vec2,
        }
        let mut arms: Vec<(u32, Vec<Arm>)> = Vec::new();
        for e in self.out(goal) {
            let start = &self.links[e as usize];
            let r = self.explore(&[(e, start.len)], &|l| (l.to != goal).then_some(0.0), &on, 1.0);
            let ends = self.links.iter().enumerate().filter(|(f, l)| on(l.to) && r.cost[*f] < f32::MAX);
            let ends = ends.map(|(f, l)| Arm { first: start.dir, cost: r.cost[f], path: self.walk(&r, f as u32), at: l.to, last: l.dir }).collect();
            arms.push((e, ends));
        }
        let mut best: Option<(f32, &Arm, &Arm)> = None;
        for (e, ins) in &arms {
            for (f, outs) in &arms {
                if e == f {
                    continue;
                }
                for a in ins {
                    for b in outs {
                        let (mut oa, ob) = (ahead(a.at), ahead(b.at));
                        if oa == 0 {
                            oa = n;
                        }
                        // (b, repris après l'endroit attrapé, puis a, quitté avant)
                        if ob >= oa {
                            continue;
                        }
                        let kept = (oa - ob) as f32 * STEP;
                        let cost = a.cost + b.cost + turn_cost(-a.first, b.first) + turn_cost(heading((s0 + oa + n - 1) % n), -a.last) + turn_cost(b.last, heading((s0 + ob) % n));
                        // (le moins de tour perdu possible)
                        let cost = cost + (n - (oa - ob)) as f32 * STEP * 0.5;
                        if kept + a.cost + b.cost < 60.0 || best.as_ref().is_some_and(|x| x.0 <= cost) {
                            continue;
                        }
                        if a.path[1..].iter().any(|k| b.path[1..].contains(k)) {
                            continue;
                        }
                        best = Some((cost, a, b));
                    }
                }
            }
        }
        let (_, a, b) = best?;
        let (mut oa, ob) = (ahead(a.at), ahead(b.at));
        if oa == 0 {
            oa = n;
        }
        let mut new: Vec<u32> = (ob..=oa).map(|o| tour[(s0 + o) % n]).collect();
        new.extend(a.path.iter().rev().skip(1));
        new.extend(b.path.iter().skip(1).take(b.path.len() - 2));
        Some(new)
    }

    /// La ligne que suit le camion avec ces étapes (None : la piste d'origine)
    fn truck_curve(&self, lay: &TrackLayout, vias: &[TruckVia]) -> Option<RoadLine> {
        if self.is_empty() || vias.is_empty() {
            return None;
        }
        let (mut tour, _) = self.tour(vias);
        if tour.iter().all(|k| (*k as usize) < self.main) && tour.len() == self.main {
            return None;
        }
        // (son début : le plus près du début de la piste)
        let zero = (0..tour.len()).min_by(|a, b| self.pts[tour[*a] as usize].distance(self.pts[0]).total_cmp(&self.pts[tour[*b] as usize].distance(self.pts[0])))?;
        tour.rotate_left(zero);
        let line: Vec<(Vec2, f32)> = tour.iter().map(|k| (self.pts[*k as usize], self.wide[*k as usize])).collect();
        self.curve(lay, &line, &self.corners(&tour, true), 200, 0.25, true)
    }

    /// Ajoute une étape. Celles qui ne servent plus à rien sont retirées :
    /// remettre le trajet sur la piste d'origine l'efface vraiment. L'erreur
    /// est une phrase pour l'auteur.
    pub(crate) fn add_via(&self, vias: &[TruckVia], via: TruckVia) -> Result<Vec<TruckVia>, &'static str> {
        if self.is_empty() {
            return Err("Il n'y a pas d'autre route : trace-la d'abord avec le pinceau, reliée à la piste aux deux bouts");
        }
        let (old, _) = self.tour(vias);
        let (goal, gap) = self.nearest(via.to.into(), |_| true).ok_or("Pas de route ici")?;
        if gap > SNAP {
            return Err("Lâche le trajet sur une route");
        }
        if old.contains(&goal) {
            return Err("Le camion passe déjà par ici");
        }
        let mut out = vias.to_vec();
        out.push(via);
        let (tour, failed) = self.tour(&out);
        if failed.contains(&(out.len() - 1)) {
            return Err("Cette route ne permet pas de rejoindre le trajet : il faut qu'elle le touche avant et après l'endroit attrapé");
        }
        let same = |a: &[u32], b: &[u32]| {
            let sorted = |v: &[u32]| {
                let mut v = v.to_vec();
                v.sort_unstable();
                v
            };
            sorted(a) == sorted(b)
        };
        let mut k = 0;
        while k < out.len() {
            let mut fewer = out.clone();
            fewer.remove(k);
            if same(&self.tour(&fewer).0, &tour) {
                out = fewer;
            } else {
                k += 1;
            }
        }
        Ok(out)
    }

    /// Morceaux des routes ajoutées (pour les dessiner)
    pub(crate) fn side_segments(&self) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        let m = self.main as u32;
        self.links.iter().filter(move |l| l.from < l.to && l.to >= m).map(|l| (self.pts[l.from as usize], self.pts[l.to as usize]))
    }

    /// Déplace l'étape `k` ailleurs. La remettre sur le reste du trajet la
    /// retire.
    pub(crate) fn move_via(&self, vias: &[TruckVia], k: usize, to: Vec2) -> Result<Vec<TruckVia>, &'static str> {
        let mut others = vias.to_vec();
        let old = others.remove(k);
        let on_it = self.nearest(to, |_| true).is_some_and(|(n, gap)| gap <= SNAP && self.tour(&others).0.contains(&n));
        if on_it {
            return Ok(others);
        }
        // l'endroit attrapé au tout début ne veut parfois plus rien dire (il
        // laisserait un tour minuscule) : alors, on part du plus proche
        let first = self.add_via(&others, TruckVia { from: old.from, to: to.into() });
        let second = self.add_via(&others, TruckVia { from: to.into(), to: to.into() });
        let size = |r: &Result<Vec<TruckVia>, &'static str>| r.as_ref().map_or(0, |v| self.tour(v).0.len());
        if (size(&first) as f32) < size(&second) as f32 * 0.6 { second } else { first }
    }

    /// Étapes sans effet : leur route a été gommée, ou ne rejoint plus rien
    pub(crate) fn lost_vias(&self, vias: &[TruckVia]) -> usize {
        if self.is_empty() { vias.len() } else { self.tour(vias).1.len() }
    }

    /// Où est chaque étape sur le trajet (None : une étape suivante l'a
    /// remplacée, le camion n'y passe plus)
    pub(crate) fn via_spots(&self, vias: &[TruckVia], path: Option<&RoadLine>) -> Vec<Option<Vec2>> {
        let spot = |v: &TruckVia| {
            let (k, _) = self.nearest(v.to.into(), |_| true)?;
            let (s, off) = path?.uv(self.pts[k as usize]);
            (off.abs() < SNAP).then(|| path.unwrap().frame(s).0)
        };
        vias.iter().map(spot).collect()
    }
}

// ───────────────────────────── Routes ajoutées ─────────────────────────────

/// Bout d'une route ajoutée : un point de la piste d'origine, ou un carrefour
#[derive(Clone, Copy, Debug)]
enum End {
    Main(usize),
    Cross(usize, Vec2),
}

struct SideRoad {
    line: Vec<(Vec2, f32)>,
    ends: [End; 2],
}

/// Les routes ajoutées, réduites à leur ligne du milieu : la grille amincie
/// jusqu'à une case de large, sans ce qui est au cœur de la piste d'origine
fn side_roads(lay: &TrackLayout, mask: &PaintMask) -> Vec<SideRoad> {
    let (lo, hi) = mask.bounds();
    let (w, h) = (((hi.x - lo.x) / CELL) as usize + 2, ((hi.y - lo.y) / CELL) as usize + 2);
    let spot = |k: usize| lo + Vec2::new((k % w) as f32 - 0.5, (k / w) as f32 - 0.5) * CELL;
    // (une case vide tout autour)
    let inner = |k: usize| k % w > 0 && k % w + 1 < w && k / w > 0 && k / w + 1 < h;
    let mut on: Vec<bool> = (0..w * h).map(|k| inner(k) && mask.sd(spot(k)) < 0.0 && room(lay, spot(k)) > 0.0).collect();
    thin(&mut on, w, h);
    // le cœur de la piste d'origine : sa ligne centrale est déjà connue
    let across = |p: Vec2| lay.uv(p).1 - lay.mid_r;
    let mut core = vec![false; w * h];
    for k in 0..w * h {
        if on[k] && across(spot(k)).abs() <= lay.half_w * 0.75 {
            on[k] = false;
            core[k] = true;
        }
    }
    let ring = |k: usize| [k - w, k + 1, k + w, k - 1, k - w + 1, k + w + 1, k + w - 1, k - w - 1];
    // (en diagonale seulement si aucun des deux voisins droits ne relie déjà)
    let around = |on: &[bool], k: usize| -> Vec<usize> {
        let r = ring(k);
        let straight = [(0, 1), (1, 2), (2, 3), (3, 0)];
        let mut out: Vec<usize> = (0..4).map(|i| r[i]).filter(|n| on[*n]).collect();
        for (i, (a, b)) in straight.iter().enumerate() {
            if on[r[4 + i]] && !on[r[*a]] && !on[r[*b]] {
                out.push(r[4 + i]);
            }
        }
        out
    };
    let port: Vec<bool> = (0..w * h).map(|k| on[k] && ring(k).iter().any(|n| core[*n])).collect();
    // culs-de-sac : on les raccourcit jusqu'à ce qu'il n'y en ait plus
    let mut ends: Vec<usize> = (0..w * h).filter(|k| on[*k]).collect();
    while let Some(k) = ends.pop() {
        if !on[k] {
            continue;
        }
        let next = around(&on, k);
        if next.len() + port[k] as usize <= 1 {
            on[k] = false;
            ends.extend(ring(k).into_iter().filter(|n| on[*n]));
        }
    }
    let knot = |k: usize, on: &[bool]| port[k] || around(on, k).len() > 2;
    let mut roads = Vec::new();
    let mut seen: HashSet<(usize, usize)> = default();
    for start in (0..w * h).filter(|k| on[*k] && knot(*k, &on)) {
        let mut heads: Vec<Vec<usize>> = around(&on, start).into_iter().map(|n| vec![start, n]).collect();
        // (un seul point entre deux côtés de la piste)
        if port[start] && heads.is_empty() {
            heads.push(vec![start]);
        }
        for mut path in heads {
            if path.len() > 1 && !seen.insert((path[0], path[1])) {
                continue;
            }
            while path.len() > 1 && !knot(path[path.len() - 1], &on) {
                let (a, b) = (path[path.len() - 2], path[path.len() - 1]);
                let Some(n) = around(&on, b).into_iter().find(|n| *n != a) else { break };
                path.push(n);
            }
            let end = path[path.len() - 1];
            if !knot(end, &on) {
                continue;
            }
            if path.len() > 1 {
                seen.insert((end, path[path.len() - 2]));
            }
            roads.push(path);
        }
    }
    // une route qui touche la piste : ce bout rejoint sa ligne centrale. Un
    // bout de route où passent aussi d'autres routes reste un carrefour, relié
    // à la piste par un petit morceau à part.
    let count = ((lay.length / STEP).round() as usize).max(8);
    let mut out: Vec<SideRoad> = Vec::new();
    let join = |line: &[(Vec2, f32)]| -> End {
        // là où la route, prolongée, coupe la ligne centrale
        let p = line[0].0;
        let far = line.iter().map(|l| l.0).find(|q| q.distance(p) > 5.0).unwrap_or(line[line.len() - 1].0);
        let (u, r) = lay.uv(p);
        let (_, tan, side, _) = lay.frame(u);
        let off = r - lay.mid_r;
        let dir = (p - far).normalize_or_zero();
        let down = -dir.dot(side) * off.signum();
        let along = if down > 0.2 { (dir.dot(tan) / down * off.abs()).clamp(-14.0, 14.0) } else { 0.0 };
        End::Main((((u + along / lay.mid_r).rem_euclid(TAU) / TAU * count as f32).round() as usize) % count)
    };
    let mut stubs: HashSet<usize> = default();
    for path in roads {
        let mut line: Vec<(Vec2, f32)> = path.iter().map(|k| (spot(*k), room(lay, spot(*k)))).collect();
        // l'escalier des cases devient une courbe
        for _ in 0..12 {
            for i in 1..line.len().saturating_sub(1) {
                line[i].0 = line[i].0 * 0.5 + (line[i - 1].0 + line[i + 1].0) * 0.25;
            }
        }
        // (les bouts sont dans un carrefour, donc larges)
        if line.iter().any(|l| l.1 < NARROW) {
            continue;
        }
        let mut ends = [path[0], path[path.len() - 1]].map(|k| End::Cross(k, spot(k)));
        for (side, k) in [(0, path[0]), (1, path[path.len() - 1])] {
            if !port[k] {
                continue;
            }
            let mut from = line.clone();
            if side == 1 {
                from.reverse();
            }
            let e = join(&from);
            if around(&on, k).len() > 1 {
                if stubs.insert(k) {
                    out.push(SideRoad { line: vec![(spot(k), lay.half_w); 2], ends: [End::Cross(k, spot(k)), e] });
                }
            } else {
                ends[side] = e;
                line.insert(if side == 0 { 0 } else { line.len() }, (spot(k), line[if side == 0 { 0 } else { line.len() - 1 }].1));
            }
        }
        // un élargissement de la piste n'est pas une autre route
        let leaves = line.iter().any(|l| across(l.0).abs() > lay.half_w);
        let loops = matches!(ends, [End::Main(a), End::Main(b)] if a.abs_diff(b).min(count - a.abs_diff(b)) < 2);
        if (leaves || matches!(ends, [End::Cross(..), _] | [_, End::Cross(..)])) && !loops && line.len() > 1 {
            out.push(SideRoad { line, ends });
        }
    }
    out
}

/// Amincit une forme jusqu'à sa ligne du milieu, une case de large, sans
/// couper ni boucher (Zhang et Suen)
fn thin(on: &mut [bool], w: usize, h: usize) {
    let mut live: Vec<usize> = (0..w * h).filter(|k| on[*k]).collect();
    loop {
        let before = live.len();
        for pass in 0..2 {
            let gone: Vec<usize> = live
                .iter()
                .copied()
                .filter(|&k| {
                    let n = [k - w, k - w + 1, k + 1, k + w + 1, k + w, k + w - 1, k - 1, k - w - 1].map(|i| on[i]);
                    let count = n.iter().filter(|v| **v).count();
                    if !(2..=6).contains(&count) {
                        return false;
                    }
                    let rises = (0..8).filter(|i| !n[*i] && n[(i + 1) % 8]).count();
                    let (top, right, low, left) = (n[0], n[2], n[4], n[6]);
                    rises == 1 && if pass == 0 { !(top && right && low) && !(right && low && left) } else { !(top && right && left) && !(top && low && left) }
                })
                .collect();
            for k in gone {
                on[k] = false;
            }
            live.retain(|k| on[*k]);
        }
        if live.len() == before {
            return;
        }
    }
}

// ───────────────────────────── Avec le tracé ─────────────────────────────

impl TrackLayout {
    /// Le réseau de routes de ce circuit (calculé une seule fois)
    pub(crate) fn net(&self) -> &RoadNet {
        self.roads.get_or_init(|| RoadNet::build(self))
    }

    /// Recalcule le trajet du camion d'après ses étapes
    pub(crate) fn refresh_truck_path(&mut self) {
        let vias = self.data.truck_via.clone();
        self.truck_path = if vias.is_empty() { None } else { self.net().truck_curve(self, &vias).map(std::sync::Arc::new) };
        self.truck_r = self.truck_path.as_ref().map_or(self.mid_r, |c| c.length / TAU);
    }

    /// Le même circuit avec d'autres étapes ; le camion part du même endroit,
    /// ou du plus proche de son nouveau trajet
    pub(crate) fn rerouted(&self, vias: Vec<TruckVia>) -> TrackLayout {
        let spot = self.truck_frame(self.data.truck_start * TAU).0;
        let mut l = self.clone();
        l.data.truck_via = vias;
        l.refresh_truck_path();
        l.data.truck_start = l.truck_uv(spot).0 / TAU;
        l.truck_u = l.data.truck_start * TAU;
        l
    }

    /// Trajet du camion en `u` (0 à TAU sur SON tour) : comme `frame`
    pub(crate) fn truck_frame(&self, u: f32) -> (Vec2, Vec2, Vec2, f32) {
        if self.open {
            return crate::sphere::frame().truck_frame(u);
        }
        if self.data.lab {
            // (essai de boue : arrêté, à côté du départ)
            let (p, d, n, k) = self.frame(u);
            return (p + p.normalize_or_zero() * LAB_TRUCK, d, n, k);
        }
        match &self.truck_path {
            Some(c) => c.frame(u * self.truck_r),
            None => self.frame(u),
        }
    }

    /// Place d'un point sur le tour du camion, et écart (m) à son trajet
    pub(crate) fn truck_uv(&self, p: Vec2) -> (f32, f32) {
        if self.open {
            return crate::sphere::frame().truck_uv(p);
        }
        match &self.truck_path {
            Some(c) => {
                let (s, off) = c.uv(p);
                ((s / self.truck_r).rem_euclid(TAU), off)
            }
            None => {
                let (u, r) = self.uv(p);
                (u, r - self.mid_r - if self.data.lab { LAB_TRUCK } else { 0.0 })
            }
        }
    }

    /// Écart (m) entre un point et le trajet du camion
    pub(crate) fn truck_off(&self, p: Vec2) -> f32 {
        self.truck_uv(p).1.abs()
    }

    /// Hauteur du sol neuf sous le camion en `u`
    pub(crate) fn truck_height(&self, u: f32) -> f32 {
        let (v, r) = self.uv(self.truck_frame(u).0);
        self.base_height(v, r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(strokes: Vec<TrackBrush>, vias: Vec<TruckVia>) -> TrackLayout {
        let mut c = CircuitData::from_preset(ShapePreset::Ring, 1.0, 1.0);
        c.paint = strokes;
        c.truck_via = vias;
        TrackLayout::build(&c)
    }

    /// Une route droite en travers de l'anneau (rayon 40 m), par le centre
    fn crossing() -> Vec<TrackBrush> {
        vec![TrackBrush { to: Some([38.0, 0.0]), ..TrackBrush::dab(Vec2::new(-38.0, 0.0), 4.0) }]
    }

    #[test]
    fn une_route_ajoutee_se_trouve_une_impasse_non() {
        let l = ring(crossing(), vec![]);
        let net = l.net();
        let side: Vec<Vec2> = net.pts[net.main..].to_vec();
        assert!(side.len() > 20, "{} points", side.len());
        assert!(side.iter().all(|p| p.y.abs() < 0.6), "pas au milieu : {side:?}");
        let dead_end = vec![TrackBrush { to: Some([0.0, 0.0]), ..TrackBrush::dab(Vec2::new(-38.0, 0.0), 4.0) }];
        assert!(ring(dead_end, vec![]).net().is_empty());
        // (un élargissement non plus)
        assert!(ring(vec![TrackBrush::dab(Vec2::new(30.0, 0.0), 6.0)], vec![]).net().is_empty());
    }

    #[test]
    fn le_camion_passe_par_la_route_ou_on_le_lache() {
        let via = TruckVia { from: [0.0, 40.0], to: [3.0, 1.0] };
        let l = ring(crossing(), vec![via]);
        let path = l.truck_path.as_ref().expect("trajet déplacé");
        // la moitié du tour, puis la traversée (carrefours pris en arrondi)
        let full = PI * 40.0 + 80.0;
        assert!((full - 26.0..full + 2.0).contains(&path.length), "{} m", path.length);
        assert!(l.truck_off(Vec2::ZERO) < 0.5 && l.truck_off(Vec2::new(0.0, -40.0)) < 0.5 && l.truck_off(Vec2::new(0.0, 40.0)) > 20.0);
        for p in path.points() {
            assert!(l.edge_distance(*p) < -TRUCK_HALF_WIDTH, "trop près du mur en {p}");
        }
        for w in path.points().windows(2) {
            assert!(w[0].distance(w[1]) < 0.4);
        }
        let tight = (0..400).map(|k| l.truck_frame(k as f32 / 400.0 * TAU).3.abs()).fold(0.0, f32::max);
        assert!(tight < 0.25, "virage de {} m de rayon", 1.0 / tight);
        // il garde le sens de la course sur la piste d'origine
        let u = l.truck_uv(Vec2::new(0.0, -40.0)).0;
        assert!(l.truck_frame(u).1.dot(l.frame(l.uv(Vec2::new(0.0, -40.0)).0).1) > 0.95);
    }

    #[test]
    fn remettre_le_trajet_efface_l_etape() {
        let l = ring(crossing(), vec![]);
        let one = l.net().add_via(&[], TruckVia { from: [0.0, 40.0], to: [3.0, 1.0] }).unwrap();
        assert_eq!(one.len(), 1);
        assert!(l.net().add_via(&one, TruckVia { from: [0.0, 0.0], to: [0.0, 40.0] }).unwrap().is_empty());
        assert!(l.net().add_via(&[], TruckVia { from: [0.0, 40.0], to: [0.0, -40.0] }).is_err());
    }

    #[test]
    fn un_pnj_coupe_par_la_traversee() {
        let l = ring(crossing(), vec![]);
        let net = l.net();
        // juste avant le carrefour, vers le côté opposé
        let u = l.uv(Vec2::new(38.0, -12.0)).0;
        let (pos, fwd, _, _) = l.frame(u);
        let goal = l.frame(l.uv(Vec2::new(-36.0, -17.0)).0);
        let way = net.plan(&l, pos, fwd, Some(goal.0), None, 1.0, 1.0, None).expect("raccourci");
        assert!(way.line.uv(Vec2::ZERO).1.abs() < 1.0);
        // un but juste devant : il reste sur la piste
        assert!(net.plan(&l, pos, fwd, Some(l.frame(u + 0.8).0), None, 1.0, 1.0, None).is_none());
        // une impasse de l'anneau d'origine ne change rien
        assert!(ring(vec![], vec![]).net().plan(&l, pos, fwd, Some(goal.0), None, 1.0, 1.0, None).is_none());
        // un booster à contresens sur toute la largeur : sens unique
        let mut c = l.data.clone();
        c.boosters.push(BoostPadData { x: 0.0, z: 0.0, yaw: TremplinData::yaw_along(&l, Vec2::new(39.0, 0.0)) + 90.0, length: 6.0, width: 8.0 });
        let way = |c: &CircuitData| {
            let l = TrackLayout::build(c);
            l.net().plan(&l, pos, fwd, Some(goal.0), None, 1.0, 1.0, None).is_some()
        };
        let one = way(&c);
        c.boosters[0].yaw += 180.0;
        assert!(one != way(&c), "un seul des deux sens doit passer");
        // (la courbure a le même signe que celle de la piste)
        let moved = ring(crossing(), vec![TruckVia { from: [0.0, 40.0], to: [3.0, 1.0] }]);
        let u = moved.truck_uv(Vec2::new(0.0, -40.0)).0;
        assert!((moved.truck_frame(u).3 - l.frame(0.0).3).abs() < 0.004);
    }
}
