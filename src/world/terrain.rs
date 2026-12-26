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
    /// Morceaux de maillage à reconstruire
    pub(crate) dirty: Vec<bool>,
    /// Points de la grille qui appartiennent à leur partie de piste (faux là
    /// où la piste se chevauche : virage plus serré que la demi-largeur...).
    /// Vide si la piste ne se chevauche nulle part.
    pub(crate) owned: Vec<bool>,
    /// Écart de chaque point au trajet du camion, pour son chemin de terre.
    /// Vide s'il suit la ligne centrale.
    trail: Vec<f32>,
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
            owned,
            trail,
            na,
            nr,
            chunks: layout.chunks,
            layout,
            original: heights.clone(),
            wear: vec![0.0; heights.len()],
            dirty: vec![false; na / TERRAIN_CHUNK],
            heights,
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
        let (fa, fr) = self.grid_pos(x, z);
        let ia = (fa.round() as usize) % self.na;
        self.wear[self.idx(ia, fr.round() as usize)]
    }

    /// Hauteur du sol en (x, z), interpolée entre les 4 points voisins.
    /// Hors de la piste, on prolonge la valeur du bord.
    pub(crate) fn height(&self, x: f32, z: f32) -> f32 {
        // piste ajoutée au pinceau, hors du ruban : sol fixe (bosses et creux
        // compris), qui rejoint en douceur le bord du ruban
        if let Some(mask) = &self.layout.mask {
            let p = Vec2::new(x, z);
            if mask.added(p) {
                let (u, r) = self.layout.uv(p);
                let edge = r.clamp(self.layout.inner_r(), self.layout.outer_r());
                let beyond = (r - edge).abs();
                if beyond > 0.0 {
                    let ribbon = self.ribbon_height(x, z);
                    let t = (beyond / 1.5).clamp(0.0, 1.0);
                    let s = t * t * (3.0 - 2.0 * t);
                    return ribbon + (self.layout.base_height(u, r) - ribbon) * s;
                }
            }
        }
        self.ribbon_height(x, z)
    }

    /// Hauteur du ruban (la grille déformable) en (x, z) ; hors du ruban, la
    /// valeur du bord
    fn ribbon_height(&self, x: f32, z: f32) -> f32 {
        let (fa, fr) = self.grid_pos(x, z);
        let ia0 = (fa.floor() as usize) % self.na;
        let ia1 = (ia0 + 1) % self.na;
        let ta = (fa - fa.floor()).clamp(0.0, 1.0);
        let ir0 = (fr.floor() as usize).min(self.nr - 2);
        let tr = (fr - ir0 as f32).clamp(0.0, 1.0);
        let h = |ia: usize, ir: usize| self.heights[self.idx(ia, ir)];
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
        if (signed_a * lay.mid_r).abs() < 0.5 {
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
                let d = lay.point(va, vr).distance(Vec2::new(x, z));
                if d >= outer {
                    continue;
                }
                // (un booster protège le sol, un peu au-delà de ses bords :
                // la grille interpole entre ses points)
                if on_boost_pad(&lay, lay.point(va, vr), 1.0) {
                    continue;
                }
                let k = self.idx(ia, ir);
                // béton : rien ne bouge ; boue : ça marque davantage. Le
                // facteur varie en douceur d'une zone à l'autre : le creux
                // reste continu à cheval sur deux zones
                let w = lay.soil_mix_xy(lay.point(va, vr), va, vr);
                let soft = w[0] * SOIL_GREEN.get() + w[1] * SOIL_GREY.get() + w[2] * SOIL_RED.get();
                if soft <= 0.001 {
                    continue;
                }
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
                // Ce point appartient à son morceau, et influe sur les normales
                // des voisins : on marque aussi les morceaux adjacents.
                let c = ia / TERRAIN_CHUNK;
                let nc = self.chunks;
                self.dirty[c] = true;
                self.dirty[(c + 1) % nc] = true;
                self.dirty[(c + nc - 1) % nc] = true;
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
        static CACHE: std::cell::Cell<((u64, Theme), [Vec3; 7])> = const { std::cell::Cell::new(((u64::MAX, Theme::None), [Vec3::ZERO; 7])) };
    }
    // (les réglages, et le décor : pas de sol vert sur la lune)
    let generation = (knobs_generation(), theme());
    CACHE.with(|c| {
        let (g, pal) = c.get();
        if g == generation {
            return pal;
        }
        let pal = [&GROUND_GRASS, &GROUND_DIRT, &GROUND_CONCRETE, &GROUND_RED, &GROUND_START, &GROUND_PLOWED, &GROUND_PLOWED_WET].map(|k| {
            let l = k.col().to_linear();
            Vec3::new(l.red, l.green, l.blue)
        });
        let pal = theme_palette(pal);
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
        ground.terrain.dirty.iter_mut().for_each(|d| *d = true);
    }
    *last = Some(pal);
}

/// Construit le maillage d'un morceau de piste à partir de la grille.
pub(crate) fn build_chunk_mesh(t: &Terrain, chunk: usize) -> Mesh {
    let i0 = chunk * TERRAIN_CHUNK;
    let cols = TERRAIN_CHUNK + 1; // +1 : la dernière colonne rejoint le morceau suivant
    let n = cols * t.nr;
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(n);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(n);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(n);
    let mut soils: Vec<[f32; 2]> = Vec::with_capacity(n);
    let mut wears: Vec<[f32; 2]> = Vec::with_capacity(n);
    // positions de toutes les colonnes utiles (une de plus de chaque côté
    // pour les normales), calculées une seule fois
    let nr = t.nr;
    let colored = t.layout.mask.as_ref().is_some_and(|m| m.colored());
    let base = i0 + t.na - 1; // (colonne i0 - 1, sans passer sous zéro)
    let grid: Vec<Vec3> = (0..cols + 2).flat_map(|c| (0..nr).map(move |ir| (c, ir))).map(|(c, ir)| t.point(base + c, ir)).collect();
    let at = |c: usize, ir: usize| grid[c * nr + ir];
    for ci in 0..cols {
        let ia = i0 + ci;
        let c = ci + 1;
        let a = (ia % t.na) as f32 * TAU / t.na as f32;
        let column = t.layout.soil_mix(a, t.layout.mid_r);
        for ir in 0..nr {
            positions.push(at(c, ir).to_array());
            let w = if colored { t.layout.soil_mix_xy(at(c, ir).xz(), a, t.layout.terrain_r(ir)) } else { column };
            // même calcul que `Terrain::normal`
            let t_a = at(c + 1, ir) - at(c - 1, ir);
            let t_r = at(c, (ir + 1).min(nr - 1)) - at(c, ir.saturating_sub(1));
            normals.push(t_a.cross(t_r).try_normalize().unwrap_or(Vec3::Y).to_array());
            colors.push(t.color_mix(ia, ir, w));
            let (s, v) = t.soil_uv(ia, ir, w);
            soils.push(s);
            wears.push(v);
        }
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
pub(crate) fn update_terrain_meshes(
    time: Res<Time>,
    mut since_last: Local<f32>,
    mut ground: ResMut<Ground>,
    mut meshes: ResMut<Assets<Mesh>>,
    q: Query<(&TerrainChunk, &Mesh3d)>,
) {
    *since_last += time.delta_secs();
    if *since_last < 0.08 || !ground.terrain.dirty.iter().any(|d| *d) {
        return;
    }
    *since_last = 0.0;
    for (chunk, mesh3d) in &q {
        if ground.terrain.dirty.get(chunk.0).copied().unwrap_or(false) {
            if let Some(mesh) = meshes.get_mut(&mesh3d.0) {
                *mesh = build_chunk_mesh(&ground.terrain, chunk.0);
            }
        }
    }
    for d in ground.terrain.dirty.iter_mut() {
        *d = false;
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
