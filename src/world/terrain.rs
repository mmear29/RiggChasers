//! Relief déformable (boue) : hauteurs, chunks de maillage, ornières, usure.

use crate::*;

pub(crate) struct Terrain {
    pub(crate) heights: Vec<f32>,
    pub(crate) original: Vec<f32>,
    /// Usure du sol, 0..1 : sert à le teinter couleur boue là où on a roulé
    pub(crate) wear: Vec<f32>,
    /// Morceaux de maillage à reconstruire
    pub(crate) dirty: Vec<bool>,
}

impl Terrain {
    pub(crate) fn new() -> Self {
        let mut heights = Vec::with_capacity(TERRAIN_NA * TERRAIN_NR);
        for ia in 0..TERRAIN_NA {
            let a = ia as f32 * TAU / TERRAIN_NA as f32;
            for ir in 0..TERRAIN_NR {
                // (la zone grise, en béton, est lisse : pas d'irrégularités)
                let r = terrain_radius(ir);
                let flat = zone_mix(a, r)[1];
                heights.push(track_height(a) + irregularity(a, r) * (1.0 - flat));
            }
        }
        Terrain {
            original: heights.clone(),
            wear: vec![0.0; heights.len()],
            heights,
            dirty: vec![false; TERRAIN_CHUNKS],
        }
    }

    pub(crate) fn idx(ia: usize, ir: usize) -> usize {
        (ia % TERRAIN_NA) * TERRAIN_NR + ir
    }

    /// Hauteur du sol en (x, z), interpolée entre les 4 points voisins.
    /// Hors de la piste, on prolonge la valeur du bord.
    /// Usure du sol (0..1) au point de la grille le plus proche de (x, z)
    pub(crate) fn wear_at(&self, x: f32, z: f32) -> f32 {
        let r = (x * x + z * z).sqrt();
        let a = normalize_angle(z.atan2(x));
        let ia = ((a / TAU * TERRAIN_NA as f32).round() as usize) % TERRAIN_NA;
        let fr = ((r - INNER_R) / (OUTER_R - INNER_R) * (TERRAIN_NR - 1) as f32)
            .round()
            .clamp(0.0, (TERRAIN_NR - 1) as f32);
        self.wear[Self::idx(ia, fr as usize)]
    }

    pub(crate) fn height(&self, x: f32, z: f32) -> f32 {
        let r = (x * x + z * z).sqrt();
        let a = normalize_angle(z.atan2(x));
        let fa = a / TAU * TERRAIN_NA as f32;
        let ia0 = (fa.floor() as usize) % TERRAIN_NA;
        let ia1 = (ia0 + 1) % TERRAIN_NA;
        let ta = (fa - fa.floor()).clamp(0.0, 1.0);
        let fr = ((r - INNER_R) / (OUTER_R - INNER_R) * (TERRAIN_NR - 1) as f32)
            .clamp(0.0, (TERRAIN_NR - 1) as f32);
        let ir0 = (fr.floor() as usize).min(TERRAIN_NR - 2);
        let tr = (fr - ir0 as f32).clamp(0.0, 1.0);
        let h = |ia: usize, ir: usize| self.heights[Self::idx(ia, ir)];
        let h0 = h(ia0, ir0) * (1.0 - ta) + h(ia1, ir0) * ta;
        let h1 = h(ia0, ir0 + 1) * (1.0 - ta) + h(ia1, ir0 + 1) * ta;
        h0 * (1.0 - tr) + h1 * tr
    }

    /// Position monde d'un point de la grille. `ia` peut dépasser NA (on
    /// garde alors l'angle "déroulé", utile pour fermer l'anneau proprement).
    pub(crate) fn point(&self, ia: usize, ir: usize) -> Vec3 {
        let a = ia as f32 * TAU / TERRAIN_NA as f32;
        let r = terrain_radius(ir);
        Vec3::new(r * a.cos(), self.heights[Self::idx(ia, ir)], r * a.sin())
    }

    /// Normale calculée sur la grille entière (et pas par morceau) : pas de
    /// cassure d'éclairage à la jonction entre deux morceaux.
    pub(crate) fn normal(&self, ia: usize, ir: usize) -> Vec3 {
        let t_a = self.point(ia + 1, ir) - self.point(ia + TERRAIN_NA - 1, ir);
        let t_r = self.point(ia, (ir + 1).min(TERRAIN_NR - 1)) - self.point(ia, ir.saturating_sub(1));
        // (sens de l'angle) × (sens du rayon) pointe vers le haut
        t_a.cross(t_r).try_normalize().unwrap_or(Vec3::Y)
    }

    /// Couleur d'un point : herbe (zone verte, avec le chemin de terre du
    /// camion), béton (zone grise), terre rouge boueuse (zone rouge), fondues
    /// les unes dans les autres ; ligne de départ blanche ; et teinte boue là
    /// où le sol a été labouré.
    pub(crate) fn color(&self, ia: usize, ir: usize) -> [f32; 4] {
        let a = (ia % TERRAIN_NA) as f32 * TAU / TERRAIN_NA as f32;
        let r = terrain_radius(ir);
        let signed_a = (a + PI).rem_euclid(TAU) - PI;
        let lin = |c: Color| {
            let l = c.to_linear();
            Vec3::new(l.red, l.green, l.blue)
        };
        let w = zone_mix(a, r);
        // petites variations naturelles
        let n1 = (31.0 * a).sin() * (1.3 * r).cos();
        let n2 = (97.0 * a + 2.1 * r).sin() * (5.3 * r - 3.0 * a).cos();
        // Herbe, et chemin de terre là où passe le camion (bords irréguliers)
        let grass = lin(Color::srgb(0.17, 0.62, 0.22)) * (0.9 + 0.08 * n1 + 0.05 * n2);
        let edge = DIRT_PATH_HALF + 0.35 * (13.0 * a).sin() + 0.2 * (41.0 * a + 1.0).sin();
        let path = (((edge - (r - TRUCK_RADIUS).abs()) / 0.6) + 0.5).clamp(0.0, 1.0);
        let dirt = lin(Color::srgb(0.42, 0.29, 0.16)) * (0.92 + 0.08 * n2);
        let green = grass.lerp(dirt, path);
        // Béton : gris clair, avec des joints de dalle tous les 4 m
        let arc = a * r;
        let joint = ((arc.rem_euclid(4.0)) < 0.2 || ((r - INNER_R).rem_euclid(5.0)) < 0.2) as i32 as f32;
        let grey = lin(Color::srgb(0.6, 0.6, 0.58)) * (0.97 + 0.03 * n2) * (1.0 - 0.22 * joint);
        // Terre rouge, plus boueuse
        let red = lin(Color::srgb(0.5, 0.15, 0.11)) * (0.9 + 0.07 * n1 + 0.06 * n2);
        let mut c = green * w[0] + grey * w[1] + red * w[2];
        if (signed_a * r).abs() < 0.5 {
            c = lin(Color::srgb(0.92, 0.92, 0.92));
        }
        // labouré : couleur boue (plus sombre et plus mouillée dans la zone rouge)
        let mud = lin(Color::srgb(0.20, 0.13, 0.07)).lerp(lin(Color::srgb(0.13, 0.07, 0.04)), w[2]);
        let wear = (self.wear[Self::idx(ia, ir)] * 0.85).min(0.85);
        let c = c.lerp(mud, wear);
        [c.x, c.y, c.z, 1.0]
    }

    /// Creuse le sol autour de (x, z) : profondeur max `amount` au centre,
    /// décroissant jusqu'à RUT_RADIUS, sans jamais descendre plus de
    /// RUT_MAX_DEPTH sous le sol d'origine.
    pub(crate) fn carve(&mut self, x: f32, z: f32, amount: f32) {
        if amount > 0.0 {
            self.dig(x, z, RUT_RADIUS, amount, RUT_MAX_DEPTH, amount * RUT_WEAR, 0.0);
        }
    }

    /// Cratère d'explosion : une cuvette profonde, un petit bourrelet de
    /// terre tout autour, et un sol noirci/boueux.
    pub(crate) fn crater(&mut self, x: f32, z: f32) {
        self.dig(x, z, CRATER_RADIUS, CRATER_DEPTH, CRATER_MAX_DEPTH, 1.0, 0.12);
    }

    /// Creuse une cuvette de rayon `radius` et de profondeur `depth` au
    /// centre (sans descendre à plus de `max_depth` sous le sol d'origine),
    /// salit le sol de `wear`, et remonte un bourrelet de hauteur `rim`
    /// juste autour (0 = pas de bourrelet).
    pub(crate) fn dig(&mut self, x: f32, z: f32, radius: f32, depth: f32, max_depth: f32, wear: f32, rim: f32) {
        let r = (x * x + z * z).sqrt();
        if r < INNER_R - radius || r > OUTER_R + radius {
            return;
        }
        let outer = if rim > 0.0 { radius * 1.4 } else { radius };
        let a = normalize_angle(z.atan2(x));
        let step_a = TAU / TERRAIN_NA as f32;
        let dr = (OUTER_R - INNER_R) / (TERRAIN_NR - 1) as f32;
        let ca = (a / step_a).round() as i64;
        let cr = ((r - INNER_R) / dr).round() as i64;
        let na = (outer / (r.max(INNER_R) * step_a)).ceil() as i64 + 1;
        let nr = (outer / dr).ceil() as i64 + 1;
        for da in -na..=na {
            for di in -nr..=nr {
                let ir = cr + di;
                if ir < 0 || ir >= TERRAIN_NR as i64 {
                    continue;
                }
                let ir = ir as usize;
                let ia = (ca + da).rem_euclid(TERRAIN_NA as i64) as usize;
                let va = ia as f32 * step_a;
                let vr = terrain_radius(ir);
                let d = Vec2::new(vr * va.cos() - x, vr * va.sin() - z).length();
                if d >= outer {
                    continue;
                }
                let k = Self::idx(ia, ir);
                // béton : rien ne bouge ; boue : ça marque davantage. Le
                // facteur varie en douceur d'une zone à l'autre : le creux
                // reste continu à cheval sur deux zones
                let soft = soil_softness(va, vr);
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
                self.dirty[c] = true;
                self.dirty[(c + 1) % TERRAIN_CHUNKS] = true;
                self.dirty[(c + TERRAIN_CHUNKS - 1) % TERRAIN_CHUNKS] = true;
            }
        }
    }
}

/// Construit le maillage d'un morceau de piste à partir de la grille.
pub(crate) fn build_chunk_mesh(t: &Terrain, chunk: usize) -> Mesh {
    let i0 = chunk * TERRAIN_CHUNK;
    let cols = TERRAIN_CHUNK + 1; // +1 : la dernière colonne rejoint le morceau suivant
    let n = cols * TERRAIN_NR;
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(n);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(n);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(n);
    for ci in 0..cols {
        let ia = i0 + ci;
        for ir in 0..TERRAIN_NR {
            positions.push(t.point(ia, ir).to_array());
            normals.push(t.normal(ia, ir).to_array());
            colors.push(t.color(ia, ir));
        }
    }
    let mut indices: Vec<u32> = Vec::with_capacity(TERRAIN_CHUNK * (TERRAIN_NR - 1) * 6);
    for ci in 0..TERRAIN_CHUNK {
        for ir in 0..TERRAIN_NR - 1 {
            let v00 = (ci * TERRAIN_NR + ir) as u32;
            let v01 = v00 + 1; // rayon + 1
            let v10 = v00 + TERRAIN_NR as u32; // angle + 1
            let v11 = v10 + 1;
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
        if ground.terrain.dirty[chunk.0] {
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
            let rate = DONUT_DIG_PER_SEC * (spin.0.abs() / DONUT_WHEEL_SPIN).min(1.2);
            for p in &now[2..] {
                if ground_height_at(&ground, p.x, p.y) <= ground.terrain.height(p.x, p.y) + 0.05 {
                    ground.terrain.dig(p.x, p.y, RUT_RADIUS, rate * dt, DONUT_DIG_MAX, rate * dt * RUT_WEAR, 0.0);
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
            let amount = dist * (RUT_PER_METER + RUT_SLIP_BONUS * slip);
            ground.terrain.carve(p.x, p.y, amount);
        }
    }
}
