//! Relief déformable (boue) : hauteurs, chunks de maillage, ornières, usure.

use crate::*;
use std::sync::Arc;

pub(crate) struct Terrain {
    /// Le tracé sur lequel cette grille est posée
    pub(crate) layout: Arc<TrackLayout>,
    /// Points le long de la piste (na) et en travers (nr)
    pub(crate) na: usize,
    pub(crate) nr: usize,
    pub(crate) chunks: usize,
    pub(crate) heights: Vec<f32>,
    pub(crate) original: Vec<f32>,
    /// Usure du sol, 0..1 : sert à le teinter couleur boue là où on a roulé
    pub(crate) wear: Vec<f32>,
    /// Colonnes de maillage à recalculer : un nombre par morceau, un bit par
    /// colonne (0 : rien à faire ; `u64::MAX` : tout le morceau)
    pub(crate) dirty: Vec<u64>,
    /// Points de la grille qui appartiennent à leur partie de piste (faux là
    /// où la piste se chevauche : virage plus serré que la demi-largeur...).
    /// Vide si la piste ne se chevauche nulle part.
    pub(crate) owned: Vec<bool>,
    /// Écart de chaque point au trajet du camion, pour son chemin de terre.
    /// Vide s'il suit la ligne centrale.
    trail: Vec<f32>,
    /// Planète : ses ornières, à la place de la grille
    pub(crate) ruts: crate::sphere::ruts::Ruts,
    /// Ornières des routes ajoutées au pinceau
    pub(crate) side: crate::world::side_ruts::SideRuts,
}

/// Points de la grille qui appartiennent à leur partie de piste (voir
/// `Terrain::owned`). Un point ne peut appartenir à une autre partie de la
/// piste que si le bord de piste de sa colonne, du même côté, est lui aussi
/// dans ce cas : on ne vérifie en détail que ces colonnes-là.
fn owned_grid(lay: &TrackLayout) -> Vec<bool> {
    let (na, nr) = (lay.na, lay.nr);
    let mut owned = vec![true; na * nr];
    let mut any = false;
    for ia in 0..na {
        let a = ia as f32 * TAU / na as f32;
        let mid = nr / 2;
        for (end, range) in [(0, (0..mid).collect::<Vec<_>>()), (nr - 1, (mid..nr).collect())] {
            if lay.owns(a, lay.terrain_r(end)) {
                continue;
            }
            for ir in range {
                if !lay.owns(a, lay.terrain_r(ir)) {
                    owned[ia * nr + ir] = false;
                    any = true;
                }
            }
        }
    }
    if any {
        owned
    } else {
        Vec::new()
    }
}

impl Terrain {
    pub(crate) fn new(layout: Arc<TrackLayout>) -> Self {
        let (na, nr) = (layout.na, layout.nr);
        let mut heights = Vec::with_capacity(na * nr);
        // (zones coloriées au pinceau : le sol change aussi en travers)
        let colored = layout.mask.as_ref().is_some_and(|m| m.colored());
        for ia in 0..na {
            let a = ia as f32 * TAU / na as f32;
            let flat = layout.soil_mix(a, layout.mid_r)[1];
            for ir in 0..nr {
                // (le béton est lisse : pas d'irrégularités)
                let r = layout.terrain_r(ir);
                let flat = if colored { layout.soil_mix_xy(layout.point(a, r), a, r)[1] } else { flat };
                heights.push(layout.base_height(a, r) + irregularity(&layout, a, r) * (1.0 - flat));
            }
        }
        let owned = owned_grid(&layout);
        let trail = match &layout.truck_path {
            Some(_) => (0..na * nr).map(|k| layout.truck_off(layout.point((k / nr) as f32 * TAU / na as f32, layout.terrain_r(k % nr)))).collect(),
            None => Vec::new(),
        };
        Terrain {
            side: crate::world::side_ruts::SideRuts::new(&layout),
            owned,
            trail,
            na,
            nr,
            chunks: layout.chunks,
            layout,
            original: heights.clone(),
            wear: vec![0.0; heights.len()],
            dirty: vec![0; na / TERRAIN_CHUNK],
            heights,
            ruts: default(),
        }
    }

    /// Écart (m) d'un point de la grille au trajet du camion
    fn truck_off(&self, ia: usize, ir: usize) -> f32 {
        self.trail.get(self.idx(ia, ir)).copied().unwrap_or_else(|| (self.layout.terrain_r(ir) - self.layout.mid_r).abs())
    }

    /// Ce point de la grille est-il bien sur sa partie de piste ?
    pub(crate) fn owns(&self, ia: usize, ir: usize) -> bool {
        self.owned.is_empty() || self.owned[self.idx(ia, ir)]
    }

    pub(crate) fn idx(&self, ia: usize, ir: usize) -> usize {
        (ia % self.na) * self.nr + ir
    }

    /// Position (fa, fr) dans la grille d'un point du monde (bornée en travers)
    fn grid_pos(&self, x: f32, z: f32) -> (f32, f32) {
        let (u, r) = self.layout.uv(Vec2::new(x, z));
        let fa = u / TAU * self.na as f32;
        let fr = ((r - self.layout.inner_r()) / (2.0 * self.layout.half_w) * (self.nr - 1) as f32).clamp(0.0, (self.nr - 1) as f32);
        (fa, fr)
    }

    /// Usure du sol (0..1) au point de la grille le plus proche de (x, z)
    pub(crate) fn wear_at(&self, x: f32, z: f32) -> f32 {
        if self.layout.open {
            return self.ruts.wear(Vec2::new(x, z));
        }
        let (fa, fr) = self.grid_pos(x, z);
        let ia = (fa.round() as usize) % self.na;
        if self.side.on && self.layout.mask.as_ref().is_some_and(|m| m.added(Vec2::new(x, z))) {
            return self.side.sample(Vec2::new(x, z)).1;
        }
        self.wear[self.idx(ia, fr.round() as usize)]
    }

    /// Hauteur du sol en (x, z), interpolée entre les 4 points voisins.
    /// Hors de la piste, on prolonge la valeur du bord.
    pub(crate) fn height(&self, x: f32, z: f32) -> f32 {
        if self.layout.open {
            return self.ruts.height(Vec2::new(x, z));
        }
        // piste ajoutée au pinceau, hors du ruban : sol fixe (bosses et creux
        // compris), qui rejoint en douceur le bord du ruban
        if let Some(mask) = &self.layout.mask {
            let p = Vec2::new(x, z);
            if mask.added(p) {
                let (u, r) = self.layout.uv(p);
                let edge = r.clamp(self.layout.inner_r(), self.layout.outer_r());
                let beyond = (r - edge).abs();
                if beyond > 0.0 {
                    let ribbon = self.ribbon_height(&self.heights, x, z);
                    let t = (beyond / 1.5).clamp(0.0, 1.0);
                    let s = t * t * (3.0 - 2.0 * t);
                    if self.side.on {
                        // (elle se creuse aussi : sol d'origine, plus son creux)
                        let origin = self.ribbon_height(&self.original, x, z);
                        return origin + (self.layout.base_height(u, r) - origin) * s + self.side.joined(p, beyond, ribbon - origin);
                    }
                    return ribbon + (self.layout.base_height(u, r) - ribbon) * s;
                }
            }
        }
        self.ribbon_height(&self.heights, x, z)
    }

    /// Hauteur du sol neuf en un point, routes ajoutées comprises
    pub(super) fn origin_height(&self, p: Vec2) -> f32 {
        let ribbon = self.ribbon_height(&self.original, p.x, p.y);
        if !self.layout.mask.as_ref().is_some_and(|m| m.added(p)) {
            return ribbon;
        }
        let (u, r) = self.layout.uv(p);
        let t = (((r - self.layout.mid_r).abs() - self.layout.half_w) / 1.5).clamp(0.0, 1.0);
        ribbon + (self.layout.base_height(u, r) - ribbon) * t * t * (3.0 - 2.0 * t)
    }

    /// Hauteur du ruban (la grille déformable) en (x, z) ; hors du ruban, la
    /// valeur du bord
    pub(crate) fn ribbon_height(&self, heights: &[f32], x: f32, z: f32) -> f32 {
        let (fa, fr) = self.grid_pos(x, z);
        let ia0 = (fa.floor() as usize) % self.na;
        let ia1 = (ia0 + 1) % self.na;
        let ta = (fa - fa.floor()).clamp(0.0, 1.0);
        let ir0 = (fr.floor() as usize).min(self.nr - 2);
        let tr = (fr - ir0 as f32).clamp(0.0, 1.0);
        let h = |ia: usize, ir: usize| heights[self.idx(ia, ir)];
        let h0 = h(ia0, ir0) * (1.0 - ta) + h(ia1, ir0) * ta;
        let h1 = h(ia0, ir0 + 1) * (1.0 - ta) + h(ia1, ir0 + 1) * ta;
        h0 * (1.0 - tr) + h1 * tr
    }

    /// Position monde d'un point de la grille. `ia` peut dépasser na (on
    /// garde alors la position "déroulée", utile pour fermer la boucle proprement).
    pub(crate) fn point(&self, ia: usize, ir: usize) -> Vec3 {
        let a = ia as f32 * TAU / self.na as f32;
        let p = self.layout.point(a, self.layout.terrain_r(ir));
        Vec3::new(p.x, self.heights[self.idx(ia, ir)], p.y)
    }

    /// Couleur d'un point : herbe (zone verte, avec le chemin de terre du
    /// camion), béton (zone grise), terre rouge boueuse (zone rouge), fondues
    /// les unes dans les autres ; ligne de départ blanche ; et teinte boue là
    /// où le sol a été labouré.
    /// (`w` : part de chaque sol à cet endroit ; elle ne dépend que de la
    /// position le long de la piste)
    pub(crate) fn color_mix(&self, ia: usize, ir: usize, w: [f32; 3]) -> [f32; 4] {
        let lay = &self.layout;
        let a = (ia % self.na) as f32 * TAU / self.na as f32;
        let r = lay.terrain_r(ir);
        let signed_a = wrap_pi_f(a - lay.start_u);
        let pal = &ground_palette();
        // petites variations naturelles
        let n1 = (31.0 * a).sin() * (1.3 * r).cos();
        let n2 = (97.0 * a + 2.1 * r).sin() * (5.3 * r - 3.0 * a).cos();
        // Herbe, et chemin de terre là où passe le camion (bords irréguliers)
        let grass = pal[0] * (0.9 + 0.08 * n1 + 0.05 * n2);
        let path = dirt_trail(self.truck_off(ia, ir), a);
        let dirt = pal[1] * (0.92 + 0.08 * n2);
        let green = grass.lerp(dirt, path);
        // Asphalte, avec les bandes blanches d'une autoroute : une continue
        // de chaque côté, des tirets au milieu
        let arc = a * lay.mid_r;
        let grey = pal[2] * (0.95 + 0.04 * n2 + 0.03 * n1) * road_line_mix(r - lay.mid_r, arc, lay.half_w, pal[2], ground_line_color());
        // Terre rouge, plus boueuse
        let red = pal[3] * (0.9 + 0.07 * n1 + 0.06 * n2);
        let mut c = green * w[0] + grey * w[1] + red * w[2];
        if (signed_a * lay.mid_r).abs() < 0.5 && !lay.data.sandbox {
            c = pal[4];
        }
        // labouré : couleur boue (plus sombre et plus mouillée dans la zone rouge)
        let mud = pal[5].lerp(pal[6], w[2]);
        let wear = (self.wear[self.idx(ia, ir)] * 0.85).min(0.85);
        let c = c.lerp(mud, wear);
        [c.x, c.y, c.z, 1.0]
    }

    /// Part de chaque sol en un point (asphalte, terre, boue ; le reste est de
    /// l'herbe) et son usure : ce que lit la matière du sol (surface.rs)
    pub(crate) fn soil_uv(&self, ia: usize, ir: usize, w: [f32; 3]) -> ([f32; 2], [f32; 2]) {
        let a = (ia % self.na) as f32 * TAU / self.na as f32;
        let path = dirt_trail(self.truck_off(ia, ir), a);
        let wear = self.wear[self.idx(ia, ir)].clamp(0.0, 1.0);
        // l'herbe labourée laisse voir la terre
        let dirt = w[0] * path.max(wear * 0.9);
        ([w[1], dirt], [w[2], wear])
    }

    /// Creuse le sol autour de (x, z) : profondeur max `amount` au centre,
    /// décroissant jusqu'à RUT_RADIUS, sans jamais descendre plus de
    /// RUT_MAX_DEPTH sous le sol d'origine.
    pub(crate) fn carve(&mut self, x: f32, z: f32, amount: f32) {
        if amount > 0.0 {
            self.dig(x, z, RUT_RADIUS.get(), amount, RUT_MAX_DEPTH.get(), amount * RUT_WEAR.get(), 0.0);
        }
    }

    /// Cratère d'explosion : une cuvette profonde, un petit bourrelet de
    /// terre tout autour, et un sol noirci/boueux.
    pub(crate) fn crater(&mut self, x: f32, z: f32) {
        self.dig(x, z, CRATER_RADIUS.get(), CRATER_DEPTH.get(), CRATER_MAX_DEPTH.get(), 1.0, 0.12);
    }

    /// Creuse une cuvette de rayon `radius` et de profondeur `depth` au
    /// centre (sans descendre à plus de `max_depth` sous le sol d'origine),
    /// salit le sol de `wear`, et remonte un bourrelet de hauteur `rim`
    /// juste autour (0 = pas de bourrelet).
    pub(crate) fn dig(&mut self, x: f32, z: f32, radius: f32, depth: f32, max_depth: f32, wear: f32, rim: f32) {
        let lay = self.layout.clone();
        if lay.open {
            self.ruts.dig(Vec2::new(x, z), radius, depth, max_depth, wear, rim);
            return;
        }
        if self.side.on {
            self.dig_side(Vec2::new(x, z), radius, depth, max_depth, wear, rim);
        }
        let (a, r) = lay.uv(Vec2::new(x, z));
        if r < lay.inner_r() - radius || r > lay.outer_r() + radius {
            return;
        }
        let outer = if rim > 0.0 { radius * 1.4 } else { radius };
        let step_a = TAU / self.na as f32;
        let dr = 2.0 * lay.half_w / (self.nr - 1) as f32;
        let ca = (a / step_a).round() as i64;
        let cr = ((r - lay.inner_r()) / dr).round() as i64;
        // (pas le long de la piste, en mètres, au plus serré)
        let along = step_a * lay.mid_r * 0.6;
        let na = (outer / along).ceil() as i64 + 1;
        let nr = (outer / dr).ceil() as i64 + 1;
        for da in -na..=na {
            for di in -nr..=nr {
                let ir = cr + di;
                if ir < 0 || ir >= self.nr as i64 {
                    continue;
                }
                let ir = ir as usize;
                let ia = (ca + da).rem_euclid(self.na as i64) as usize;
                let va = ia as f32 * step_a;
                let vr = lay.terrain_r(ir);
                let at = lay.point(va, vr);
                let d = at.distance(Vec2::new(x, z));
                if d >= outer {
                    continue;
                }
                // (un booster protège le sol, un peu au-delà de ses bords :
                // la grille interpole entre ses points)
                if on_boost_pad(&lay, at, 1.0) {
                    continue;
                }
                let k = self.idx(ia, ir);
                // béton : rien ne bouge ; boue : ça marque davantage. Le
                // facteur varie en douceur d'une zone à l'autre : le creux
                // reste continu à cheval sur deux zones
                let w = lay.soil_mix_xy(at, va, vr);
                let soft = w[0] * SOIL_GREEN.get() + w[1] * SOIL_GREY.get() + w[2] * SOIL_RED.get();
                if soft <= 0.001 {
                    continue;
                }
                let before = (self.heights[k], self.wear[k]);
                let (depth, max_depth, wear, rim) = (depth * soft, max_depth * soft, wear * soft.min(1.4), rim * soft);
                if d < radius {
                    // cuvette arrondie : profonde au centre, nulle au bord
                    let t = d / radius;
                    let w = 1.0 - t * t;
                    let floor = self.original[k] - max_depth;
                    self.heights[k] = (self.heights[k] - depth * w).max(floor);
                    self.wear[k] = (self.wear[k] + wear * w).min(1.0);
                } else {
                    // bourrelet : bosse en cloche entre radius et outer
                    let t = (d - radius) / (outer - radius);
                    // (plafonné : creuser plusieurs fois au même endroit ne
                    // doit pas faire pousser des pics de terre)
                    let cap = self.original[k] + rim.max(max_depth * 0.5);
                    if self.heights[k] < cap {
                        self.heights[k] = (self.heights[k] + rim * (t * PI).sin()).min(cap);
                    }
                    self.wear[k] = (self.wear[k] + wear * 0.4 * (1.0 - t)).min(1.0);
                }
                if (self.heights[k], self.wear[k]) == before {
                    continue; // déjà creusé et sali au maximum
                }
                self.mark(ia);
            }
        }
    }

    /// Un point de cette colonne a bougé : elle est à recalculer, avec ses
    /// deux voisines (leurs normales en dépendent)
    fn mark(&mut self, ia: usize) {
        for ia in [ia + self.na - 1, ia, ia + 1] {
            let (c, col) = ((ia % self.na) / TERRAIN_CHUNK, ia % TERRAIN_CHUNK);
            self.dirty[c] |= 1 << col;
            if col == 0 {
                // (la première colonne est aussi la dernière du morceau d'avant)
                self.dirty[(c + self.chunks - 1) % self.chunks] |= 1 << TERRAIN_CHUNK;
            }
        }
    }
}

/// Part du chemin de terre du camion dans l'herbe (0 à 1), à `off` mètres de
/// son trajet ; bords irréguliers le long de la piste (`a`)
pub(crate) fn dirt_trail(off: f32, a: f32) -> f32 {
    let edge = DIRT_PATH_HALF.get() + 0.35 * (13.0 * a).sin() + 0.2 * (41.0 * a + 1.0).sin();
    (((edge - off) / 0.6) + 0.5).clamp(0.0, 1.0)
}

/// Couleur des bandes de la route (linéaire)
fn ground_line_color() -> Vec3 {
    let l = GROUND_ROAD_LINE.col().to_linear();
    Vec3::new(l.red, l.green, l.blue)
}

/// Facteur (par composante) qui transforme l'asphalte en bande blanche là où
/// une bande est peinte : `off` = écart au milieu de la piste, `arc` =
/// distance le long de la piste
fn road_line_mix(off: f32, arc: f32, half_w: f32, asphalt: Vec3, line: Vec3) -> Vec3 {
    let w = ROAD_LINE_WIDTH.get() * 0.5;
    let side = (off.abs() - (half_w - ROAD_SIDE_INSET.get())).abs() < w;
    let (dash, gap) = (ROAD_DASH_LEN.get(), ROAD_DASH_GAP.get());
    let middle = off.abs() < w && (gap <= 0.0 || arc.rem_euclid(dash + gap) < dash);
    if side || middle {
        line / asphalt.max(Vec3::splat(1e-4))
    } else {
        Vec3::ONE
    }
}

/// Couleurs du sol (en linéaire) : herbe, terre du chemin, béton, terre
/// rouge, ligne de départ, boue labourée (claire, sombre). Réglages GROUND_*
/// (menu de debug) ; recalculées seulement quand un réglage change.
pub(crate) fn ground_palette() -> [Vec3; 7] {
    thread_local! {
        static CACHE: std::cell::Cell<((u64, Theme, bool), [Vec3; 7])> = const { std::cell::Cell::new(((u64::MAX, Theme::None, false), [Vec3::ZERO; 7])) };
    }
    // (les réglages, et le décor : pas de sol vert sur la lune)
    let generation = (knobs_generation(), theme(), in_sandbox());
    CACHE.with(|c| {
        let (g, pal) = c.get();
        if g == generation {
            return pal;
        }
        let pal = [&GROUND_GRASS, &GROUND_DIRT, &GROUND_CONCRETE, &GROUND_RED, &GROUND_START, &GROUND_PLOWED, &GROUND_PLOWED_WET].map(|k| {
            let l = k.col().to_linear();
            Vec3::new(l.red, l.green, l.blue)
        });
        let mut pal = if generation.2 { pal } else { theme_palette(pal) };
        if generation.2 {
            // (bac à sable : la même terre dans tous les décors, donc rien à
            // refaire quand on en change ; ni zone rouge ni ligne de départ)
            let l = SANDBOX_MUD.col().to_linear();
            (pal[3], pal[4]) = (Vec3::new(l.red, l.green, l.blue), Vec3::new(l.red, l.green, l.blue));
        }
        c.set((generation, pal));
        pal
    })
}

/// Couleurs du sol changées (menu de debug) : toute la piste est redessinée
pub(crate) fn refresh_ground_colors(mut ground: ResMut<Ground>, mut last: Local<Option<([Vec3; 7], [f32; 7])>>) {
    let line = ground_line_color();
    let sig = (ground_palette(), [line.x, line.y, line.z, ROAD_LINE_WIDTH.get(), ROAD_SIDE_INSET.get(), ROAD_DASH_LEN.get(), ROAD_DASH_GAP.get()]);
    let pal = sig;
    if last.is_some_and(|l| l != pal) {
        ground.terrain.dirty.iter_mut().for_each(|d| *d = u64::MAX);
    }
    *last = Some(pal);
}

/// Une colonne de sommets du maillage, avec les mêmes points que `points`
struct Column<'a> {
    normals: &'a mut [[f32; 3]],
    colors: &'a mut [[f32; 4]],
    soils: &'a mut [[f32; 2]],
    wears: &'a mut [[f32; 2]],
}

/// Calcule la colonne `ia` ; `rows` : les points de la colonne d'avant, de
/// celle-ci et de celle d'après
fn fill_column(t: &Terrain, ia: usize, colored: bool, rows: [&[Vec3]; 3], out: Column) {
    let [before, here, after] = rows;
    let nr = t.nr;
    let a = (ia % t.na) as f32 * TAU / t.na as f32;
    let column = t.layout.soil_mix(a, t.layout.mid_r);
    for ir in 0..nr {
        let w = if colored { t.layout.soil_mix_xy(here[ir].xz(), a, t.layout.terrain_r(ir)) } else { column };
        // même calcul que `Terrain::normal`
        let t_a = after[ir] - before[ir];
        let t_r = here[(ir + 1).min(nr - 1)] - here[ir.saturating_sub(1)];
        out.normals[ir] = t_a.cross(t_r).try_normalize().unwrap_or(Vec3::Y).to_array();
        out.colors[ir] = t.color_mix(ia, ir, w);
        (out.soils[ir], out.wears[ir]) = t.soil_uv(ia, ir, w);
    }
}

/// Recalcule, dans un maillage déjà construit, les seules colonnes marquées
/// dans `Terrain::dirty` : une roue n'en touche que quelques-unes sur 41
fn refresh_chunk_mesh(t: &Terrain, chunk: usize, mesh: &mut Mesh) {
    use bevy::render::mesh::VertexAttributeValues::{Float32x2, Float32x3, Float32x4};
    let (nr, bits) = (t.nr, t.dirty[chunk]);
    let base = chunk * TERRAIN_CHUNK + t.na;
    let row = |ia: usize| (0..nr).map(|ir| t.point(ia, ir)).collect::<Vec<Vec3>>();
    let colored = t.layout.mask.as_ref().is_some_and(|m| m.colored());
    // (les points d'une colonne servent aussi à ses voisines : gardés)
    let mut rows: Vec<Option<Vec<Vec3>>> = vec![None; TERRAIN_CHUNK + 3];
    let (mut points, mut normals, mut colors, mut soils, mut wears) = (None, None, None, None, None);
    for (id, values) in mesh.attributes_mut() {
        let i = id.id;
        match values {
            Float32x3(v) => {
                if i == Mesh::ATTRIBUTE_POSITION.id { points = Some(v) } else if i == Mesh::ATTRIBUTE_NORMAL.id { normals = Some(v) }
            }
            Float32x4(v) => {
                if i == Mesh::ATTRIBUTE_COLOR.id { colors = Some(v) }
            }
            Float32x2(v) => {
                if i == Mesh::ATTRIBUTE_UV_0.id { soils = Some(v) } else if i == Mesh::ATTRIBUTE_UV_1.id { wears = Some(v) }
            }
            _ => {}
        }
    }
    let (Some(points), Some(normals), Some(colors), Some(soils), Some(wears)) = (points, normals, colors, soils, wears) else { return };
    for ci in (0..=TERRAIN_CHUNK).filter(|c| bits >> c & 1 == 1) {
        for k in ci..ci + 3 {
            rows[k].get_or_insert_with(|| row(base + k - 1));
        }
        let [Some(before), Some(here), Some(after)] = &rows[ci..ci + 3] else { continue };
        let span = ci * nr..(ci + 1) * nr;
        for (p, v) in points[span.clone()].iter_mut().zip(here) {
            *p = v.to_array();
        }
        fill_column(t, base + ci, colored, [before, here, after], Column {
            normals: &mut normals[span.clone()],
            colors: &mut colors[span.clone()],
            soils: &mut soils[span.clone()],
            wears: &mut wears[span],
        });
    }
}

/// Construit le maillage d'un morceau de piste à partir de la grille.
pub(crate) fn build_chunk_mesh(t: &Terrain, chunk: usize) -> Mesh {
    let i0 = chunk * TERRAIN_CHUNK;
    let cols = TERRAIN_CHUNK + 1; // +1 : la dernière colonne rejoint le morceau suivant
    let n = cols * t.nr;
    // positions de toutes les colonnes utiles (une de plus de chaque côté
    // pour les normales), calculées une seule fois
    let nr = t.nr;
    let colored = t.layout.mask.as_ref().is_some_and(|m| m.colored());
    let base = i0 + t.na - 1; // (colonne i0 - 1, sans passer sous zéro)
    let grid: Vec<Vec3> = (0..cols + 2).flat_map(|c| (0..nr).map(move |ir| (c, ir))).map(|(c, ir)| t.point(base + c, ir)).collect();
    let at = |c: usize, ir: usize| grid[c * nr + ir];
    let positions: Vec<[f32; 3]> = grid[nr..nr + n].iter().map(|p| p.to_array()).collect();
    let (mut normals, mut colors) = (vec![[0.0; 3]; n], vec![[0.0; 4]; n]);
    let (mut soils, mut wears) = (vec![[0.0; 2]; n], vec![[0.0; 2]; n]);
    for ci in 0..cols {
        let span = ci * nr..(ci + 1) * nr;
        fill_column(t, i0 + ci, colored, [0, 1, 2].map(|k| &grid[(ci + k) * nr..(ci + k + 1) * nr]), Column {
            normals: &mut normals[span.clone()],
            colors: &mut colors[span.clone()],
            soils: &mut soils[span.clone()],
            wears: &mut wears[span],
        });
    }
    let mut indices: Vec<u32> = Vec::with_capacity(TERRAIN_CHUNK * (t.nr - 1) * 6);
    for ci in 0..TERRAIN_CHUNK {
        for ir in 0..t.nr - 1 {
            let v00 = (ci * t.nr + ir) as u32;
            let v01 = v00 + 1; // en travers + 1
            let v10 = v00 + t.nr as u32; // le long + 1
            let v11 = v10 + 1;
            // piste qui se chevauche : ce carreau appartient à l'autre partie
            // de la piste (qui le dessine déjà), on ne le dessine pas deux fois
            let ia = i0 + ci;
            if !(t.owns(ia, ir) || t.owns(ia, ir + 1) || t.owns(ia + 1, ir) || t.owns(ia + 1, ir + 1)) {
                continue;
            }
            // gommé au pinceau : pas de piste ici
            if let Some(mask) = &t.layout.mask {
                let c = (at(ci + 1, ir) + at(ci + 2, ir + 1)) * 0.5;
                let c = Vec2::new(c.x, c.z);
                // (jusque sous le muret : aucun jour entre les deux)
                if mask.touched(c) && mask.state(c) == Some(CELL_EMPTY) && mask.sd(c) > 0.35 {
                    continue;
                }
            }
            // Ordre choisi pour que la face visible regarde vers le haut
            indices.extend_from_slice(&[v00, v10, v01, v10, v11, v01]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, soils)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, wears)
    .with_inserted_indices(Indices::U32(indices))
}

/// Un morceau de maillage de la piste (son numéro).
#[derive(Component)]
pub(crate) struct TerrainChunk(pub(crate) usize);

/// Reconstruit les morceaux de piste modifiés depuis la dernière frame.
/// (Au plus ~12 fois par seconde : largement assez pour voir les ornières
/// se former, et ça évite de tout reconstruire à chaque image.)
/// Avec `TERRAIN_PER_FRAME`, quelques morceaux seulement par image : d'abord
/// ceux près d'une caméra, ou qui attendent depuis longtemps.
pub(crate) fn update_terrain_meshes(
    time: Res<Time>,
    mut since_last: Local<f32>,
    mut ground: ResMut<Ground>,
    mut meshes: ResMut<Assets<Mesh>>,
    q: Query<(&TerrainChunk, &Mesh3d)>,
    seams: Query<(&crate::world::seam::SeamWall, &Mesh3d)>,
    cameras: Query<&GlobalTransform, With<PlayerView>>,
    mut waiting: Local<Vec<f32>>,
) {
    // (la paroi des jonctions suit le sol du même morceau, à la même image)
    let close_seam = |t: &Terrain, chunk: usize, meshes: &mut Assets<Mesh>| {
        if let Some((_, mesh)) = seams.iter().find(|(s, _)| s.0 == chunk) {
            meshes.insert(&mesh.0, crate::world::seam::seam_mesh(t, chunk));
        }
    };
    let limit = TERRAIN_PER_FRAME.get();
    if limit > 0 {
        let ground = &mut *ground;
        let t = &ground.terrain;
        waiting.resize(t.dirty.len(), 0.0);
        for (w, d) in waiting.iter_mut().zip(&t.dirty) {
            *w = if *d != 0 { *w + time.delta_secs() } else { 0.0 };
        }
        let mut todo: Vec<(f32, usize, &Mesh3d)> = q
            .iter()
            .filter(|(c, _)| t.dirty.get(c.0).is_some_and(|d| *d != 0))
            .map(|(c, mesh)| {
                let middle = t.point(c.0 * TERRAIN_CHUNK + TERRAIN_CHUNK / 2, t.nr / 2);
                let far = cameras.iter().map(|g| g.translation().distance(middle)).fold(1000.0, f32::min);
                (waiting[c.0] / (10.0 + far), c.0, mesh)
            })
            .collect();
        todo.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, chunk, mesh3d) in todo.into_iter().take(limit as usize) {
            if let Some(mesh) = meshes.get_mut(&mesh3d.0) {
                refresh_chunk_mesh(&ground.terrain, chunk, mesh);
            }
            close_seam(&ground.terrain, chunk, &mut meshes);
            ground.terrain.dirty[chunk] = 0;
        }
        return;
    }
    *since_last += time.delta_secs();
    if *since_last < 0.08 || ground.terrain.dirty.iter().all(|d| *d == 0) {
        return;
    }
    *since_last = 0.0;
    // (beaucoup de voitures creusent partout à la fois : les morceaux sont
    // refaits ensemble, un par cœur du processeur)
    let mut todo: Vec<(usize, &Handle<Mesh>, Mesh)> = Vec::new();
    for (chunk, mesh3d) in &q {
        if ground.terrain.dirty.get(chunk.0).is_some_and(|d| *d != 0) {
            if let Some(mesh) = meshes.get_mut(&mesh3d.0) {
                let empty = Mesh::new(mesh.primitive_topology(), mesh.asset_usage);
                todo.push((chunk.0, &mesh3d.0, std::mem::replace(mesh, empty)));
            }
        }
    }
    let terrain = &ground.terrain;
    crate::fx::smoke_field::share_out(&mut todo, 1, |_, (chunk, _, mesh)| refresh_chunk_mesh(terrain, *chunk, mesh));
    for (chunk, place, done) in todo {
        if let Some(mesh) = meshes.get_mut(place) {
            *mesh = done;
        }
        close_seam(terrain, chunk, &mut meshes);
    }
    for d in ground.terrain.dirty.iter_mut() {
        *d = 0;
    }
}

/// Mémorise la position précédente de chaque roue d'un véhicule, pour
/// creuser des ornières le long de son trajet (voitures locale ET distantes :
/// chaque client creuse sous toutes les voitures qu'il voit, sans rien
/// envoyer au réseau)
#[derive(Component)]
pub(crate) struct RutTracker {
    pub(crate) last: Vec3,
    pub(crate) wheels: Option<[Vec2; 4]>,
}

impl RutTracker {
    pub(crate) fn new(at: Vec3) -> Self {
        RutTracker { last: at, wheels: None }
    }
}

/// Creuse des ornières sous les 4 roues de chaque voiture posée au sol,
/// chacune selon le chemin qu'ELLE a parcouru : une roue qui glisse de côté
/// (dérapage, donut : l'arrière tourne autour de l'avant) creuse et salit
/// bien plus qu'une roue qui roule droit. La boue de la zone rouge garde
/// tout, le béton de la zone grise rien (voir `Terrain::dig`).
pub(crate) fn carve_ruts(
    time: Res<Time>,
    mut ground: ResMut<Ground>,
    mut cars: Query<(&Transform, &mut RutTracker, Option<&RearWheelSpin>)>,
) {
    let dt = time.delta_secs().min(0.05);
    for (tf, mut tracker, rear_spin) in &mut cars {
        let pos = tf.translation;
        let jump = Vec2::new(pos.x - tracker.last.x, pos.z - tracker.last.z).length();
        tracker.last = pos;
        let fwd3 = tf.rotation * Vec3::NEG_Z;
        let fwd = Vec2::new(fwd3.x, fwd3.z).normalize_or_zero();
        let right = Vec2::new(-fwd.y, fwd.x);
        let now: [Vec2; 4] = CAR_WHEELS.map(|(wx, wz)| Vec2::new(pos.x, pos.z) + right * wx - fwd * wz);
        let before = tracker.wheels.replace(now);
        if jump > 3.0 {
            continue; // téléportée (replacement sur la grille)
        }
        let Some(before) = before else { continue };
        let terrain_h = ground.terrain.height(pos.x, pos.z);
        if pos.y - terrain_h > 0.3 {
            continue; // en l'air
        }
        // donut : les roues arrière qui patinent creusent sur place
        if let Some(spin) = rear_spin.filter(|r| r.1 && r.0 != 0.0) {
            let rate = DONUT_DIG_PER_SEC.get() * (spin.0.abs() / DONUT_WHEEL_SPIN.get()).min(1.2);
            for p in &now[2..] {
                if ground_height_at(&ground, p.x, p.y) <= ground.terrain.height(p.x, p.y) + 0.05 {
                    ground.terrain.dig(p.x, p.y, RUT_RADIUS.get(), rate * dt, DONUT_DIG_MAX.get(), rate * dt * RUT_WEAR.get(), 0.0);
                }
            }
        }
        for k in 0..4 {
            let (p, q) = (now[k], before[k]);
            let step = p - q;
            let dist = step.length();
            if dist < 1e-4 {
                continue;
            }
            // Roue posée sur le camion (plateau, rampe) : on ne creuse pas dessous
            if ground_height_at(&ground, p.x, p.y) > ground.terrain.height(p.x, p.y) + 0.05 {
                continue;
            }
            let slip = 1.0 - (step / dist).dot(fwd).abs();
            let amount = dist * (RUT_PER_METER.get() + RUT_SLIP_BONUS.get() * slip);
            ground.terrain.carve(p.x, p.y, amount);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Recalculer les colonnes marquées donne le même maillage que tout refaire
    #[test]
    fn les_ornieres_ne_changent_pas_le_maillage() {
        for painted in [false, true] {
            let mut c = CircuitData::from_preset(ShapePreset::Ring, 1.0, 1.0);
            if painted {
                // (un trait colorié en travers de l'anneau)
                c.paint = vec![TrackBrush { to: Some([45.0, 0.0]), zone: Some(ZoneKind::Use), ..TrackBrush::dab(Vec2::new(-45.0, 0.0), 4.0) }];
            }
            let mut t = Terrain::new(Arc::new(TrackLayout::build(&c)));
            let mut kept: Vec<Mesh> = (0..t.chunks).map(|c| build_chunk_mesh(&t, c)).collect();
            for k in 0..240 {
                let u = k as f32 * 0.0263;
                let p = t.layout.point(u, t.layout.mid_r + (k % 9) as f32 - 4.0);
                if k % 7 == 0 { t.crater(p.x, p.y) } else { t.carve(p.x, p.y, 0.05) }
                if k % 5 == 0 {
                    for (c, mesh) in kept.iter_mut().enumerate() {
                        if t.dirty[c] != 0 {
                            refresh_chunk_mesh(&t, c, mesh);
                            t.dirty[c] = 0;
                        }
                    }
                }
            }
            for (c, mesh) in kept.iter_mut().enumerate() {
                refresh_chunk_mesh(&t, c, mesh);
                let whole = build_chunk_mesh(&t, c);
                for id in [Mesh::ATTRIBUTE_POSITION, Mesh::ATTRIBUTE_NORMAL, Mesh::ATTRIBUTE_COLOR, Mesh::ATTRIBUTE_UV_0, Mesh::ATTRIBUTE_UV_1] {
                    assert!(mesh.attribute(id).unwrap().get_bytes() == whole.attribute(id).unwrap().get_bytes(), "morceau {c}, {}", id.name);
                }
            }
        }
    }
}
