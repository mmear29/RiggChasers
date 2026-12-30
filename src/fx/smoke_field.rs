//! Fumée volumétrique : le calcul, sans rien dessiner. Toutes les fumées du
//! jeu y vivent ensemble ; chaque source y pose des [`Puff`] (voir smoke.rs),
//! avec leur couleur, leur chaleur et leur durée.
//!
//! L'espace est découpé en cases (`FUMI_CELL`), rangées par paquets de
//! 8 x 8 x 8 : seuls les paquets où il y a de la fumée existent et coûtent
//! quelque chose. Chaque case a une densité (1 = pleine) et une vitesse :
//! - la fumée lâchée en trop grande quantité dans une case déborde dans les
//!   voisines : le nuage gonfle jusqu'à occuper son volume, et s'arrête au
//!   sol et contre les blocs (station, tremplins, camion) ;
//! - voitures, roquettes et explosions la poussent ;
//! - chaque case se souvient d'avoir été remplie (`home`) : un trou se
//!   rebouche tout seul, comme dans Counter-Strike 2 (objet « fumée » seulement).
//!
//! Rien ne passe par le réseau, sauf « cette voiture lâche de la fumée »
//! (`STATE_SMOKE_FLAG`) : chacun calcule la fumée chez lui. Elle ne change
//! jamais la conduite. L'affichage est dans smoke_render.rs.

use crate::*;
use bevy::tasks::ComputeTaskPool;
use bevy::utils::HashMap;

/// Cases par côté d'un paquet
pub(crate) const B: usize = 8;
const N: usize = B * B * B;
/// Jamais plus de paquets que ça (environ une dizaine de nuages entiers)
pub(crate) const MAX_BRICKS: usize = 1024;
/// Pas de calcul (s)
const STEP: f32 = 1.0 / 60.0;
const NONE: u32 = u32::MAX;
/// Un paquet vide reste encore un peu (s) : il ressert souvent aussitôt
const LINGER: f32 = 0.7;

const DIRS: [IVec3; 6] = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z];

fn idx(x: usize, y: usize, z: usize) -> usize {
    x + B * (y + B * z)
}
fn xyz(c: usize) -> (usize, usize, usize) {
    (c % B, c / B % B, c / (B * B))
}

/// Case voisine de chacune, dans les six directions (`DIRS`) : numéro de la
/// case, et vrai si elle est dans le même paquet
const LINKS: [[(u16, bool); 6]; N] = {
    let mut t = [[(0, false); 6]; N];
    let stride = [1, B, B * B];
    let mut c = 0;
    while c < N {
        let mut k = 0;
        while k < 6 {
            let s = stride[k / 2];
            let at = c / s % B;
            t[c][k] = match (k % 2 == 0, at) {
                (true, a) if a == B - 1 => ((c - s * (B - 1)) as u16, false),
                (true, _) => ((c + s) as u16, true),
                (false, 0) => ((c + s * (B - 1)) as u16, false),
                (false, _) => ((c - s) as u16, true),
            };
            k += 1;
        }
        c += 1;
    }
    t
};

/// Une case remplie de fumée
#[derive(Clone, Copy, Default)]
struct Gas {
    /// Couleur (sRGB) et chaleur (elle monte ; au-delà de 0,35 elle rougeoie)
    look: Vec4,
    v: Vec3,
    d: f32,
    /// Temps qu'il lui reste (s), dont celui qu'elle met à se disperser
    life: f32,
    fade: f32,
    /// Voir [`Puff::veil`]
    veil: f32,
}

/// Une bouffée à ajouter
#[derive(Clone, Copy)]
pub(crate) struct Puff {
    pub(crate) pos: Vec3,
    pub(crate) vel: Vec3,
    /// Rayon de la sortie (m)
    pub(crate) radius: f32,
    /// Fumée lâchée (m³)
    pub(crate) volume: f32,
    /// Vitesse à laquelle elle s'écarte (m/s)
    pub(crate) spread: f32,
    /// Couleur (sRGB) et chaleur
    pub(crate) look: Vec4,
    pub(crate) life: f32,
    pub(crate) fade: f32,
    /// 0 : fumée légère ; 1 : nuage épais, dégagé entre la caméra et sa
    /// voiture ; 2 : objet « fumée », qui garde sa forme et cache des PNJ
    pub(crate) veil: f32,
}

pub(crate) fn srgb_of(c: Color) -> Vec3 {
    let c = c.to_srgba();
    Vec3::new(c.red, c.green, c.blue)
}

/// L'objet « fumée »
fn item_puff(pos: Vec3, vel: Vec3) -> Puff {
    Puff {
        pos,
        vel,
        radius: FUMI_NOZZLE.get(),
        volume: FUMI_RATE.get() * STEP,
        spread: FUMI_SPREAD.get(),
        look: srgb_of(FUMI_COLOR.col()).extend(0.0),
        life: FUMI_LIFE.get(),
        fade: FUMI_FADE.get().max(0.05),
        veil: 2.0,
    }
}

struct Brick {
    key: IVec3,
    /// Cases dans le sol ou dans un bloc fixe
    fixed: [bool; N],
    /// Les mêmes, plus le camion s'il est là
    solid: [bool; N],
    /// Le camion est passé par là : à remettre comme avant
    truck: bool,
    /// Densité à laquelle la case revient, et pour combien de temps
    home: [f32; N],
    home_life: [f32; N],
    /// Paquets voisins (`DIRS`)
    near: [u32; 6],
    empty_for: f32,
    /// Il y a de la fumée dedans (sinon, presque rien à calculer)
    busy: bool,
    /// Faces par où la fumée va sortir (un bit par direction)
    leaks: u8,
}

/// Une voiture, vue par la fumée
struct Body {
    inv: Quat,
    pos: Vec3,
    /// Boîte dans le repère de la voiture
    mid: Vec3,
    half: Vec3,
    vel: Vec3,
}

#[derive(Resource, Default)]
pub(crate) struct SmokeField {
    pub(crate) cell: f32,
    map: HashMap<IVec3, u32>,
    bricks: Vec<Brick>,
    gas: Vec<[Gas; N]>,
    next: Vec<[Gas; N]>,
    out: Vec<[[f32; 6]; N]>,
    /// Temps à rattraper, et horloge des remous
    late: f32,
    clock: f32,
    /// Change à chaque pas (l'affichage sait qu'il doit suivre)
    pub(crate) version: u32,
    /// Explosions à appliquer : (place, puissance)
    booms: Vec<(Vec3, f32)>,
    /// Bouffées à ajouter au prochain pas
    puffs: Vec<Puff>,
    /// Durée moyenne d'un pas (ms), pour le banc
    pub(crate) cost_ms: f32,
    /// Fumées en images ou en boules : la trace au sol de chaque nuage (voir
    /// `trace`), à la place de tout le reste
    marks: Vec<Mark>,
    holes: Vec<Hole>,
}

/// Un bout de traînée de l'objet « fumée », vu de dessus
struct Mark {
    at: Vec2,
    age: f32,
}

/// Trou soufflé par une explosion, qui se referme
struct Hole {
    at: Vec2,
    r: f32,
    age: f32,
}

/// Temps (s) entre deux bouts de traînée
const MARK_EVERY: f32 = 0.1;

impl SmokeField {
    pub(crate) fn clear(&mut self) {
        let (cell, version) = (self.cell, self.version.wrapping_add(1));
        *self = SmokeField { cell, version, ..default() };
    }
    pub(crate) fn is_empty(&self) -> bool {
        self.bricks.is_empty()
    }
    /// Ajoute une bouffée (les légères s'effacent quand l'écran est déjà plein)
    pub(crate) fn add(&mut self, p: Puff) {
        if p.volume > 0.0 && (p.veil > 0.0 || self.bricks.len() < MAX_BRICKS * 3 / 4) {
            self.puffs.push(p);
        }
    }
    #[cfg(feature = "banc")]
    pub(crate) fn brick_count(&self) -> usize {
        self.bricks.len()
    }
    pub(crate) fn keys(&self) -> impl Iterator<Item = IVec3> + '_ {
        self.bricks.iter().map(|b| b.key)
    }
    fn cell_of(&self, p: Vec3) -> IVec3 {
        (p / self.cell).floor().as_ivec3()
    }
    #[cfg(feature = "banc")]
    fn find(&self, c: IVec3) -> Option<(usize, usize)> {
        let k = c.div_euclid(IVec3::splat(B as i32));
        let l = c.rem_euclid(IVec3::splat(B as i32)).as_uvec3();
        self.map.get(&k).map(|b| (*b as usize, idx(l.x as usize, l.y as usize, l.z as usize)))
    }
    #[cfg(feature = "banc")]
    /// Densité à cet endroit (0 : rien)
    pub(crate) fn density(&self, p: Vec3) -> f32 {
        self.find(self.cell_of(p)).map_or(0.0, |(b, c)| self.gas[b][c].d)
    }
    #[cfg(feature = "banc")]
    /// Volume enfumé (m³)
    pub(crate) fn volume(&self) -> f32 {
        self.gas.iter().flatten().map(|g| g.d.min(1.0)).sum::<f32>() * self.cell.powi(3)
    }
    #[cfg(feature = "banc")]
    /// Densités plus grandes que la normale ou pas de nombre : ne doit jamais arriver
    pub(crate) fn worst(&self) -> f32 {
        self.gas.iter().flatten().map(|g| if g.d.is_finite() && g.v.is_finite() { g.d } else { f32::INFINITY }).fold(0.0, f32::max)
    }
    /// Cases de 1 m (vues de dessus) où l'on ne voit pas à travers, à hauteur de voiture
    pub(crate) fn columns(&self) -> HashSet<IVec2> {
        let mut set = HashSet::new();
        self.trace(&mut set);
        for (b, gas) in self.bricks.iter().zip(&self.gas) {
            for (c, g) in gas.iter().enumerate() {
                let (x, y, z) = xyz(c);
                // (la deuxième case au-dessus du sol)
                if g.d > 0.4 && g.veil > 1.2 && (y == 0 || !b.solid[c - B]) && (y < 2 || b.solid[c - 2 * B]) {
                    let p = (b.key * B as i32 + IVec3::new(x as i32, y as i32, z as i32)).as_vec3() * self.cell;
                    set.insert(IVec2::new(p.x.floor() as i32, p.z.floor() as i32));
                }
            }
        }
        set
    }

    /// La même chose sans calcul de fumée : un rond autour de chaque bout de
    /// traînée. Taille et durée réglées sur le vrai nuage (scénario `fumee`).
    fn trace(&self, set: &mut HashSet<IVec2>) {
        let end = FUMI_LIFE.get() - FUMI_FADE.get() * 1.15;
        let wide = 3.7 * (FUMI_RATE.get() / 190.0).cbrt();
        let refill = FUMI_REFILL.get().max(0.02);
        for m in self.marks.iter().filter(|m| m.age < end) {
            // (lâchée sur place, la fumée s'entasse : le nuage est plus large)
            let near = self.marks.iter().filter(|o| o.at.distance_squared(m.at) < 4.0).count() as f32;
            let r = wide * near.powf(0.11) * (1.0 - (-6.0 * m.age).exp());
            let (lo, hi) = ((m.at - r).floor().as_ivec2(), (m.at + r).floor().as_ivec2());
            for x in lo.x..=hi.x {
                for y in lo.y..=hi.y {
                    let p = IVec2::new(x, y);
                    let c = p.as_vec2() + 0.5;
                    let blown = || self.holes.iter().any(|h| c.distance(h.at) < h.r * (1.0 - h.age / refill));
                    if c.distance_squared(m.at) < r * r && !blown() {
                        set.insert(p);
                    }
                }
            }
        }
    }

    /// Crée le paquet s'il manque
    fn ensure(&mut self, key: IVec3, ground: &Ground) -> Option<usize> {
        if let Some(b) = self.map.get(&key) {
            return Some(*b as usize);
        }
        if self.bricks.len() >= MAX_BRICKS {
            return None;
        }
        let i = self.bricks.len() as u32;
        let mut fixed = [false; N];
        let blocks: Vec<&Obstacle> = ground.obstacles.iter().filter(|o| !o.carrier).collect();
        for z in 0..B {
            for x in 0..B {
                let p = (key * B as i32).as_vec3() * self.cell + (Vec3::new(x as f32, 0.0, z as f32) + 0.5) * self.cell;
                let floor = smoke_floor(ground, p.xz(), self.cell);
                for y in 0..B {
                    let h = p.y + y as f32 * self.cell;
                    fixed[idx(x, y, z)] = h < floor || blocks.iter().any(|o| o.solid_at(p.x, p.z, h));
                }
            }
        }
        let mut near = [NONE; 6];
        for (k, d) in DIRS.iter().enumerate() {
            if let Some(n) = self.map.get(&(key + *d)) {
                near[k] = *n;
                self.bricks[*n as usize].near[k ^ 1] = i;
            }
        }
        self.bricks.push(Brick { key, fixed, solid: fixed, truck: false, home: [0.0; N], home_life: [0.0; N], near, empty_for: 0.0, busy: false, leaks: 0 });
        self.gas.push([Gas::default(); N]);
        self.next.push([Gas::default(); N]);
        self.out.push([[0.0; 6]; N]);
        self.map.insert(key, i);
        Some(i as usize)
    }

    fn remove(&mut self, i: usize) {
        let gone = self.bricks.swap_remove(i);
        self.gas.swap_remove(i);
        self.next.swap_remove(i);
        self.out.swap_remove(i);
        self.map.remove(&gone.key);
        for (k, n) in gone.near.iter().enumerate() {
            if *n != NONE {
                // (le dernier paquet vient de prendre la place `i`)
                let n = if *n as usize == self.bricks.len() { i } else { *n as usize };
                self.bricks[n].near[k ^ 1] = NONE;
            }
        }
        if i < self.bricks.len() {
            self.map.insert(self.bricks[i].key, i as u32);
            for (k, n) in self.bricks[i].near.into_iter().enumerate() {
                if n != NONE {
                    self.bricks[n as usize].near[k ^ 1] = i as u32;
                }
            }
        }
    }

    /// Cases qui touchent la boîte [lo, hi] : (paquet, case, centre)
    fn cells_in(&self, lo: Vec3, hi: Vec3) -> Vec<(usize, usize, Vec3)> {
        let (a, b) = (self.cell_of(lo), self.cell_of(hi));
        let size = IVec3::splat(B as i32);
        let (ka, kb) = (a.div_euclid(size), b.div_euclid(size));
        let mut list = Vec::new();
        for kz in ka.z..=kb.z {
            for ky in ka.y..=kb.y {
                for kx in ka.x..=kb.x {
                    let key = IVec3::new(kx, ky, kz);
                    let Some(&i) = self.map.get(&key) else { continue };
                    let base = key * size;
                    let l0 = (a - base).max(IVec3::ZERO);
                    let l1 = (b - base).min(size - 1);
                    for z in l0.z..=l1.z {
                        for y in l0.y..=l1.y {
                            for x in l0.x..=l1.x {
                                let c = (base + IVec3::new(x, y, z)).as_vec3() * self.cell + 0.5 * self.cell;
                                list.push((i as usize, idx(x as usize, y as usize, z as usize), c));
                            }
                        }
                    }
                }
            }
        }
        list
    }

    fn emit(&mut self, jet: &Puff, ground: &Ground) {
        // (jamais plus petit que deux cases, sinon rien ne sortirait)
        let r = jet.radius.max(self.cell * 1.5);
        let size = self.cell * B as f32;
        let (a, b) = (((jet.pos - r) / size).floor().as_ivec3(), ((jet.pos + r) / size).floor().as_ivec3());
        for z in a.z..=b.z {
            for y in a.y..=b.y {
                for x in a.x..=b.x {
                    self.ensure(IVec3::new(x, y, z), ground);
                }
            }
        }
        let cells: Vec<(usize, usize, Vec3, f32)> = self
            .cells_in(jet.pos - r, jet.pos + r)
            .into_iter()
            .filter(|(b, c, _)| !self.bricks[*b].solid[*c])
            .map(|(b, c, p)| (b, c, p, (1.0 - (p - jet.pos).length_squared() / (r * r)).max(0.0)))
            .collect();
        let total: f32 = cells.iter().map(|c| c.3).sum();
        if total <= 0.0 {
            return;
        }
        let amount = jet.volume / self.cell.powi(3) / total;
        for (b, c, p, w) in cells {
            let add = amount * w;
            let v = (p - jet.pos).normalize_or_zero() * jet.spread + jet.vel;
            let g = &mut self.gas[b][c];
            let k = add / (g.d + add).max(1e-6);
            g.v = g.v.lerp(v, k);
            g.life += (jet.life - g.life) * k;
            g.fade += (jet.fade - g.fade) * k;
            g.veil += (jet.veil - g.veil) * k;
            g.look = g.look.lerp(jet.look, k);
            g.d += add;
        }
    }

    /// Une voiture chasse la fumée de sa place et entraîne celle qui la frôle
    fn part(&mut self, car: &Body) {
        let margin = FUMI_CAR_MARGIN.get();
        let reach = car.half + margin;
        let r = Vec3::splat(reach.length());
        let mid = car.pos + car.inv.inverse() * car.mid;
        let push = FUMI_CAR_PUSH.get();
        let drag = FUMI_CAR_DRAG.get();
        let speed = car.vel.length();
        for (b, c, p) in self.cells_in(mid - r, mid + r) {
            let g = &mut self.gas[b][c];
            let l = car.inv * (p - car.pos) - car.mid;
            let q = l.abs() - reach;
            if q.max_element() > 0.0 {
                continue;
            }
            // vers le côté (ou le toit) le plus proche
            let side = if q.x > q.y || l.y < 0.0 { Vec3::X * l.x.signum() } else { Vec3::Y };
            let inside = (l.abs() - car.half).max_element() <= 0.0;
            let out = car.inv.inverse() * side * push * (0.3 + 0.7 * (speed / 10.0).min(1.0));
            g.v = out + car.vel * drag;
            if inside {
                // (dans l'habitacle, rien ne reste)
                g.d *= (-20.0 * STEP).exp();
            }
        }
    }

    /// Une roquette perce un tunnel de `a` à `z`
    fn pierce(&mut self, a: Vec3, z: Vec3) {
        let r = FUMI_ROCKET_RADIUS.get();
        if r <= 0.0 {
            return;
        }
        let along = z - a;
        let len2 = along.length_squared().max(1e-6);
        for (b, c, p) in self.cells_in(a.min(z) - r, a.max(z) + r) {
            let on = a + along * ((p - a).dot(along) / len2).clamp(0.0, 1.0);
            let off = p - on;
            let k = 1.0 - off.length() / r;
            if k > 0.0 {
                let g = &mut self.gas[b][c];
                // (la fumée légère toute fraîche est son propre sillage)
                if g.veil < 0.5 && g.life > g.fade * 1.2 {
                    continue;
                }
                g.v = off.normalize_or_zero() * FUMI_ROCKET_PUSH.get() + along.normalize_or_zero() * 3.0;
                g.d *= 1.0 - (k * 2.0).min(0.9);
            }
        }
    }

    /// Une explosion souffle tout autour d'elle
    fn blast(&mut self, at: Vec3, power: f32) {
        let r = FUMI_BLAST_RADIUS.get() * power;
        if r <= 0.0 {
            return;
        }
        for (b, c, p) in self.cells_in(at - r, at + r) {
            let off = p - at;
            let k = 1.0 - off.length() / r;
            if k > 0.0 {
                let g = &mut self.gas[b][c];
                g.v += off.normalize_or_zero() * FUMI_BLAST_PUSH.get() * k.sqrt();
                g.d *= 1.0 - (k * 2.5).min(1.0);
            }
        }
    }

    /// Le camion bouge : ses cases sont refaites à chaque pas là où il est
    fn truck_cells(&mut self, ground: &Ground) {
        let size = self.cell * B as f32;
        for o in ground.obstacles.iter().filter(|o| o.carrier) {
            let reach = o.segments.iter().map(|s| s.u_start.abs().max(s.u_end.abs())).fold(0.0, f32::max) + o.half_width + size;
            let cell = self.cell;
            in_parallel(&mut pairs(&mut self.bricks, &mut self.gas), |_, (brick, gas)| {
                let base = brick.key.as_vec3() * size;
                let close = (base + size * 0.5).xz().distance(o.anchor) < reach;
                if !close && !brick.truck {
                    return;
                }
                brick.truck = close;
                for c in 0..N {
                    let (x, y, z) = xyz(c);
                    let p = base + (Vec3::new(x as f32, y as f32, z as f32) + 0.5) * cell;
                    brick.solid[c] = brick.fixed[c] || close && o.solid_at(p.x, p.z, p.y);
                    if brick.solid[c] {
                        gas[c] = Gas::default();
                    }
                }
            });
        }
    }

    fn step(&mut self, ground: &Ground, jets: &[Puff], cars: &[Body], rockets: &[(Vec3, Vec3)]) {
        self.clock += STEP;
        self.truck_cells(ground);
        for j in jets {
            self.emit(j, ground);
        }
        for car in cars {
            self.part(car);
        }
        for (a, z) in rockets {
            self.pierce(*a, *z);
        }
        for (at, power) in std::mem::take(&mut self.booms) {
            self.blast(at, power);
        }
        if self.bricks.is_empty() {
            return;
        }

        // ── Ce qui sort de chaque case vers ses 6 voisines ──
        let h = self.cell;
        let slow = (-FUMI_DRAG.get() * STEP).exp();
        let (swirl, rise) = (FUMI_SWIRL.get() * STEP, FUMI_RISE.get() * STEP);
        let (hot, cool) = (FUMI_HEAT_RISE.get() * STEP, (-FUMI_HEAT_COOL.get() * STEP).exp());
        let fade = FUMI_FADE.get().max(0.05);
        let t = self.clock;
        {
            // vitesse : freinée, remuée
            in_parallel(&mut pairs(&mut self.bricks, &mut self.gas), |_, (brick, gas)| {
                brick.busy = gas.iter().any(|g| g.d > 0.0);
                if !brick.busy {
                    return;
                }
                // (les remous ne dépendent que d'un axe à la fois : calculés
                // une fois par rangée, pas dans chaque case)
                let waves = |from: i32, f: &dyn Fn(f32) -> [f32; 2]| -> [[f32; 2]; B] { std::array::from_fn(|n| f((from * B as i32 + n as i32) as f32 * h)) };
                let wx = waves(brick.key.x, &|p| [(p * 1.2 + t * 0.6).cos(), (p * 1.0 - t * 0.9).sin()]);
                let wy = waves(brick.key.y, &|p| [(p * 1.3 + t * 0.9).sin(), (p * 1.4 + t * 0.5).cos()]);
                let wz = waves(brick.key.z, &|p| [(p * 0.9 - t * 0.7).cos(), (p * 1.1 + t * 0.8).sin()]);
                for (c, g) in gas.iter_mut().enumerate() {
                    if g.d <= 0.0 {
                        continue;
                    }
                    let (x, y, z) = xyz(c);
                    // (en se dispersant, la fumée remue et monte davantage)
                    let end = 1.0 + 3.0 * (1.0 - g.life / g.fade).clamp(0.0, 1.0);
                    let curl = Vec3::new(wy[y][0] + wz[z][0], wz[z][1] + wx[x][0], wx[x][1] + wy[y][1]);
                    g.v = (g.v + curl * swirl * end + Vec3::Y * (rise * end + hot * g.look.w)) * slow;
                    g.look.w *= cool;
                }
            });
            let (bricks, gas) = (&self.bricks, &self.gas);
            in_parallel(&mut self.out, |i, out| {
                let brick = &bricks[i];
                if !brick.busy {
                    return; // (rien n'en sort : ses voisins ne le lisent pas)
                }
                for c in 0..N {
                    let g = &gas[i][c];
                    if g.d <= 0.0 {
                        out[c] = [0.0; 6];
                        continue;
                    }
                    let over = (g.d - 1.0).max(0.0);
                    let mut sum = 0.0;
                    for k in 0..6 {
                        out[c][k] = 0.0;
                        let Some((nb, nc)) = beside(brick, i, c, k) else { continue };
                        if bricks[nb].solid[nc] {
                            continue;
                        }
                        let v = g.v[k / 2] * if k % 2 == 0 { 1.0 } else { -1.0 };
                        // (ce qui dépasse 1 déborde ; plus il y en a, plus vite)
                        let n_over = (gas[nb][nc].d - 1.0).max(0.0);
                        let f = v.max(0.0) * STEP / h * g.d + (over - n_over).max(0.0) * 0.16;
                        out[c][k] = f;
                        sum += f;
                    }
                    if sum > g.d * 0.95 {
                        out[c].iter_mut().for_each(|f| *f *= g.d * 0.95 / sum);
                    }
                }
            });
            // ── Ce qui reste, plus ce qui arrive ──
            let out = &self.out;
            in_parallel(&mut self.next, |i, next| {
                let brick = &bricks[i];
                let fed = brick.near.iter().any(|n| *n != NONE && bricks[*n as usize].busy);
                if !brick.busy && !fed {
                    next.fill(Gas::default());
                    return;
                }
                for c in 0..N {
                    if brick.solid[c] {
                        next[c] = Gas::default();
                        continue;
                    }
                    let g = &gas[i][c];
                    let keep = if brick.busy { g.d - out[i][c].iter().sum::<f32>() } else { 0.0 };
                    let mut d = keep;
                    let mut sum = Gas { look: g.look * keep, v: g.v * keep, d, life: g.life * keep, fade: g.fade * keep, veil: g.veil * keep };
                    for k in 0..6 {
                        let Some((nb, nc)) = beside(brick, i, c, k) else { continue };
                        if !bricks[nb].busy {
                            continue;
                        }
                        let f = out[nb][nc][k ^ 1];
                        if f > 0.0 {
                            let n = &gas[nb][nc];
                            d += f;
                            sum.look += n.look * f;
                            sum.v += n.v * f;
                            sum.life += n.life * f;
                            sum.fade += n.fade * f;
                            sum.veil += n.veil * f;
                        }
                    }
                    next[c] = if d > 0.004 {
                        let k = 1.0 / d;
                        Gas { look: sum.look * k, v: sum.v * k, d, life: sum.life * k, fade: sum.fade * k, veil: sum.veil * k }
                    } else {
                        Gas::default()
                    };
                }
            });
        }
        std::mem::swap(&mut self.gas, &mut self.next);

        // ── Vieillir, reboucher les trous, retrouver sa forme ──
        let refill = 1.0 - (-STEP / FUMI_REFILL.get().max(0.02)).exp();
        let settle = 1.0 - (-STEP * 0.5_f32).exp();
        let full = FUMI_LIFE.get();
        let item = item_puff(Vec3::ZERO, Vec3::ZERO);
        let cell = self.cell;
        let boxes: Vec<(Vec3, &Body)> = cars.iter().map(|b| (b.pos + b.inv.inverse() * b.mid, b)).collect();
        in_parallel(&mut pairs(&mut self.bricks, &mut self.gas), |_, (brick, gas)| {
            let mut any = false;
            let base = brick.key.as_vec3() * cell * B as f32;
            let size = cell * B as f32;
            let here: Vec<&Body> = boxes.iter().filter(|(m, b)| m.distance(base + size * 0.5) < size + b.half.length()).map(|(_, b)| *b).collect();
            for c in 0..N {
                let g = &mut gas[c];
                let (home, left) = (&mut brick.home[c], &mut brick.home_life[c]);
                if g.d <= 0.0 && *left <= 0.0 {
                    continue;
                }
                if brick.solid[c] {
                    *left = (*left - STEP).max(0.0);
                    continue;
                }
                g.life -= STEP;
                *left = (*left - STEP).max(0.0);
                // la forme du nuage se fixe pendant qu'il gonfle
                if g.d > 0.0 && g.veil > 1.5 && g.life > full - FUMI_SHAPE_TIME.get() && g.d.min(1.0) >= *home {
                    *home = g.d.min(1.0);
                    *left = g.life;
                }
                if *left > fade {
                    if g.d < *home {
                        let blocked = !here.is_empty() && {
                            let (x, y, z) = xyz(c);
                            let p = base + (Vec3::new(x as f32, y as f32, z as f32) + 0.5) * cell;
                            here.iter().any(|b| ((b.inv * (p - b.pos) - b.mid).abs() - b.half).max_element() < 0.0)
                        };
                        if !blocked {
                            let add = (*home - g.d) * refill;
                            g.life = (g.life.max(0.0) * g.d + *left * add) / (g.d + add).max(1e-6);
                            let k = add / (g.d + add).max(1e-6);
                            g.v *= 1.0 - k;
                            g.look = g.look.lerp(item.look, k);
                            g.fade += (item.fade - g.fade) * k;
                            g.veil += (item.veil - g.veil) * k;
                            g.d += add;
                        }
                    } else if g.life < full - FUMI_SHAPE_TIME.get() {
                        // (poussée hors du nuage : elle se dilue)
                        g.d += (*home - g.d) * settle;
                    }
                } else if g.life > g.fade {
                    g.d -= g.d * settle;
                }
                if g.life < g.fade {
                    g.d *= 1.0 - (STEP * 4.0 / g.fade).min(1.0);
                }
                if g.d < 0.01 && *left <= fade {
                    *g = Gas::default();
                }
                any |= g.d > 0.0 || *left > fade;
            }
            brick.empty_for = if any { 0.0 } else { brick.empty_for + STEP };
            brick.leaks = if any { leaks(brick, gas) } else { 0 };
        });

        // ── Paquets voisins à ouvrir, paquets vides à rendre ──
        let mut wanted: Vec<IVec3> = Vec::new();
        for brick in self.bricks.iter().filter(|b| b.leaks != 0) {
            wanted.extend((0..6).filter(|k| brick.leaks >> k & 1 == 1).map(|k| brick.key + DIRS[k]));
        }
        for key in wanted {
            self.ensure(key, ground);
        }
        for i in (0..self.bricks.len()).rev() {
            if self.bricks[i].empty_for > LINGER {
                self.remove(i);
            }
        }
    }

    /// Un paquet et ses bords (10 x 10 x 10 cases, x d'abord) pour la carte
    /// graphique : densité et voile, puis couleur et chaleur. Sous le sol, on
    /// recopie la case du dessus : la fumée touche bien par terre.
    pub(crate) fn padded(&self, i: usize, thin: &mut Vec<[u8; 2]>, tint: &mut Vec<[u8; 4]>) {
        const P: usize = B + 2;
        thin.clear();
        thin.resize(P * P * P, [0; 2]);
        tint.clear();
        tint.resize(P * P * P, [0; 4]);
        let brick = &self.bricks[i];
        let size = B as i32;
        let mut around = [NONE; 27];
        for (k, a) in around.iter_mut().enumerate() {
            let d = IVec3::new(k as i32 % 3, k as i32 / 3 % 3, k as i32 / 9) - 1;
            *a = if d == IVec3::ZERO { i as u32 } else { self.map.get(&(brick.key + d)).copied().unwrap_or(NONE) };
        }
        // (-1..=8 -> quel paquet, quelle case)
        let split = |v: i32| if v < 0 { (0, B - 1) } else if v >= size { (2, 0) } else { (1, v as usize) };
        for z in -1..=size {
            let (bz, cz) = split(z);
            for x in -1..=size {
                let (bx, cx) = split(x);
                // (une seule case : plus bas, elle ressortirait sous les murets)
                let mut above = Gas::default();
                for y in (-1..=size).rev() {
                    let (by, cy) = split(y);
                    let b = around[bx + 3 * by + 9 * bz];
                    let c = idx(cx, cy, cz);
                    let mut g = Gas::default();
                    if b != NONE && self.bricks[b as usize].solid[c] {
                        g = std::mem::take(&mut above);
                    } else if b != NONE {
                        g = self.gas[b as usize][c];
                        above = g;
                    }
                    if g.d <= 0.0 {
                        continue;
                    }
                    // (tout est multiplié par la densité : les cases voisines
                    // se mélangent alors correctement)
                    let d = g.d.min(1.0) * 255.0;
                    let at = (x + 1) as usize + P * ((y + 1) as usize + P * (z + 1) as usize);
                    thin[at] = [d as u8, (d * g.veil.min(1.0)) as u8];
                    let l = (g.look.clamp(Vec4::ZERO, Vec4::ONE) * d + 0.5).to_array();
                    tint[at] = [l[0] as u8, l[1] as u8, l[2] as u8, l[3] as u8];
                }
            }
        }
    }
}

/// Sol vu par la fumée : la piste et les décors fixes, le dessus des murets,
/// et l'herbe derrière eux (le camion, qui bouge, est à part : `truck_cells`)
fn smoke_floor(ground: &Ground, p: Vec2, cell: f32) -> f32 {
    let lay = &ground.terrain.layout;
    let Some((edge, _)) = lay.wall_clamp(p, 0.0) else { return ground.fixed_height(p.x, p.y) };
    // (murets : 0,6 m d'épaisseur et 0,8 m de haut ; au moins une case, sinon
    // la fumée passerait entre deux)
    if p.distance(edge) < 0.6_f32.max(cell * 1.5) {
        let (u, r) = lay.uv(edge);
        return lay.base_height(u, r) + 0.8;
    }
    crate::world::build::outside_height(lay, p)
}

/// Chaque paquet avec ses cases, pour les confier ensemble à un cœur
fn pairs<'a>(bricks: &'a mut [Brick], gas: &'a mut [[Gas; N]]) -> Vec<(&'a mut Brick, &'a mut [Gas; N])> {
    bricks.iter_mut().zip(gas).collect()
}

/// Faces sans paquet voisin où la fumée arrive (un bit par direction)
fn leaks(brick: &Brick, gas: &[Gas; N]) -> u8 {
    let mut bits = 0;
    for k in 0..6 {
        if brick.near[k] != NONE {
            continue;
        }
        let edge = if k % 2 == 0 { B - 1 } else { 0 };
        let full = (0..B * B).any(|m| {
            let (a, b) = (m % B, m / B);
            let c = match k / 2 {
                0 => idx(edge, a, b),
                1 => idx(a, edge, b),
                _ => idx(a, b, edge),
            };
            gas[c].d > 0.02
        });
        bits |= (full as u8) << k;
    }
    bits
}

/// Case voisine dans la direction `k`
fn beside(brick: &Brick, i: usize, c: usize, k: usize) -> Option<(usize, usize)> {
    let (cell, inside) = LINKS[c][k];
    if inside {
        return Some((i, cell as usize));
    }
    let n = brick.near[k];
    (n != NONE).then_some((n as usize, cell as usize))
}

/// Le même travail sur chaque paquet, réparti sur les cœurs du processeur
pub(crate) fn in_parallel<T: Send>(list: &mut [T], f: impl Fn(usize, &mut T) + Sync) {
    share_out(list, 24, f);
}

/// Pareil, par lots de `share`. Le résultat ne doit pas dépendre de l'ordre :
/// chaque élément ne lit que ce qui ne change pas, et n'écrit que chez lui
pub(crate) fn share_out<T: Send>(list: &mut [T], share: usize, f: impl Fn(usize, &mut T) + Sync) {
    if list.len() <= share {
        list.iter_mut().enumerate().for_each(|(i, x)| f(i, x));
        return;
    }
    let f = &f;
    ComputeTaskPool::get_or_init(Default::default).scope(|s| {
        for (n, part) in list.chunks_mut(share).enumerate() {
            s.spawn(async move {
                for (i, x) in part.iter_mut().enumerate() {
                    f(n * share + i, x);
                }
            });
        }
    });
}

/// Fait vivre la fumée : ce qui en sort, ce qui la traverse
#[allow(clippy::type_complexity)]
pub(crate) fn update_smoke_field(
    time: Res<Time>,
    ground: Res<Ground>,
    net: Res<Net>,
    mut field: ResMut<SmokeField>,
    mut booms: EventReader<BoomSound>,
    cars: Query<(Entity, &Transform, &CarModel, &DrivenCar, &VehicleBody, &ActiveEffects), Without<RemoteCar>>,
    remotes: Query<(Entity, &Transform, &RemoteCar, &RemoteMotion), Without<DrivenCar>>,
    mut last: Local<HashMap<Entity, Vec3>>,
    (graphics, screen): (Res<Graphics>, Res<State<AppState>>),
) {
    // Fumées en images ou en boules (téléphone, qualité basse) : le nuage en
    // volume ne serait jamais affiché, il ne sert qu'aux PNJ, pour savoir s'ils
    // voient à travers. Sa trace au sol leur suffit et ne coûte presque rien.
    if graphics.smoke != SmokeSystem::Volumes {
        if !field.is_empty() || !field.puffs.is_empty() {
            field.clear();
        }
        let dt = time.delta_secs();
        field.late += dt;
        let drop = field.late >= MARK_EVERY;
        if drop {
            field.late = (field.late - MARK_EVERY).min(MARK_EVERY);
        }
        let own = cars.iter().filter(|c| c.5.smoke_time > 0.0 && !c.3.out && c.3.placed_as.is_some()).map(|c| (c.1, c.2.0));
        let far = remotes.iter().filter(|r| r.3.smoking).map(|r| (r.1, r.2.model));
        if drop {
            let new = own.chain(far).map(|(tf, model)| Mark { at: tf.transform_point(Vec3::Z * (car_dims(model).body.4 + 0.5)).xz(), age: 0.0 });
            field.marks.extend(new);
        }
        field.marks.iter_mut().for_each(|m| m.age += dt);
        field.marks.retain(|m| m.age < FUMI_LIFE.get());
        let clouds = !field.marks.is_empty();
        let blown = booms.read().filter(|_| clouds).map(|b| Hole { at: b.0.xz(), r: FUMI_BLAST_RADIUS.get() * b.1 * 0.9, age: 0.0 });
        field.holes.extend(blown);
        field.holes.iter_mut().for_each(|h| h.age += dt);
        field.holes.retain(|h| h.age < FUMI_REFILL.get());
        return;
    }
    if !field.marks.is_empty() {
        field.clear();
    }
    // (Garage : la voiture est tout près, et le nuage tout petit)
    let size = if *screen.get() == AppState::Garage { 0.2 } else { FUMI_CELL.get().max(FUMI_CELL_MIN.get()).max(0.2) };
    if field.cell != size {
        field.clear();
        field.cell = size;
    }
    // (place et vitesse de chaque voiture, et si elle lâche de la fumée)
    let mut all: Vec<(Entity, Body, bool, f32)> = Vec::new();
    let body = |tf: &Transform, model: u8, vel: Vec3| {
        let dims = car_dims(model);
        let (hw, bot, top, front, rear) = dims.body;
        let roof = dims.roof.1.max(top);
        let mid = Vec3::new(0.0, (bot + roof) / 2.0, (front + rear) / 2.0);
        let half = Vec3::new(hw, (roof - bot).abs() / 2.0, (rear - front).abs() / 2.0);
        (Body { inv: tf.rotation.inverse(), pos: tf.translation, mid, half, vel }, rear)
    };
    for (e, tf, model, car, b, effects) in &cars {
        if !car.out && car.placed_as.is_some() {
            let (b, rear) = body(tf, model.0, b.vel);
            all.push((e, b, effects.smoke_time > 0.0, rear));
        }
    }
    for (e, tf, car, motion) in &remotes {
        let (b, rear) = body(tf, car.model, Vec3::new(motion.vel.x, 0.0, motion.vel.y));
        all.push((e, b, motion.smoking, rear));
    }
    let smoking = all.iter().any(|a| a.2);
    let blasts: Vec<(Vec3, f32)> = booms.read().map(|BoomSound(p, k)| (*p, *k)).collect();
    if field.is_empty() && !smoking && field.puffs.is_empty() {
        last.clear();
        field.late = 0.0;
        return;
    }
    field.booms.extend(blasts);
    field.late += time.delta_secs();
    let steps = ((field.late / STEP) as u32).min(3);
    if steps == 0 {
        return;
    }
    // (image trop longue : on ne cherche pas à tout rattraper)
    field.late = if steps == 3 { 0.0 } else { field.late - steps as f32 * STEP };
    let started = Instant::now();
    let tail = |b: &Body, rear: f32| b.pos + b.inv.inverse() * Vec3::new(0.0, 0.55, rear + 0.5);
    let bodies: Vec<Body> = all.iter().map(|(_, b, ..)| Body { ..*b }).collect();
    for n in 1..=steps {
        let mut jets = std::mem::take(&mut field.puffs);
        for (e, b, on, rear) in &all {
            if *on {
                // (tout le long du chemin parcouru depuis la dernière fois)
                let now = tail(b, *rear);
                let from = last.get(e).copied().filter(|p| p.distance(now) < 8.0).unwrap_or(now);
                jets.push(item_puff(from.lerp(now, n as f32 / steps as f32), b.vel * 0.12));
            }
        }
        // (`net.rockets` : position actuelle ; elles avancent d'un trait)
        let rockets: Vec<(Vec3, Vec3)> = net
            .rockets
            .iter()
            .map(|r| {
                let at = Vec3::new(r.pos.x, ground.terrain.height(r.pos.x, r.pos.y) + ROCKET_HOVER.get(), r.pos.y);
                let back = r.dir * ROCKET_SPEED.get() * STEP * steps as f32;
                (at - Vec3::new(back.x, 0.0, back.y), at)
            })
            .collect();
        field.step(&ground, &jets, &bodies, &rockets);
    }
    last.clear();
    last.extend(all.iter().filter(|a| a.2).map(|(e, b, _, rear)| (*e, tail(b, *rear))));
    let ms = started.elapsed().as_secs_f32() * 1000.0 / steps as f32;
    field.cost_ms += (ms - field.cost_ms) * 0.1;
    field.version = field.version.wrapping_add(1);
}
