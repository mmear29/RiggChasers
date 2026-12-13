//! Modèles des roquettes, en voxels : les trois modèles dessinés dans Blender
//! (collection « Roquettes_propositions »), reconstruits ici voxel par voxel.
//! Chaque voiture tire la roquette de sa couleur : le bolide rouge la
//! classique rouge et blanche, le 4x4 vert le missile kaki, le taxi jaune la
//! roquette jaune et noire (la voiture d'origine tire la classique).
//!
//! Repère d'une roquette : nez vers -Z (l'avant dans Bevy), dessus vers +Y,
//! origine au milieu du corps. Le corps et la flamme sont deux maillages :
//! la flamme brille (sans ombrage) et vacille.

use crate::*;

/// Nombre de modèles de roquettes
pub(crate) const ROCKET_STYLES: usize = 3;

/// Roquette tirée par une voiture d'après son modèle (0 = origine, 1 =
/// bolide, 2 = 4x4, 3 = taxi)
pub(crate) fn rocket_style_for_model(model: u8) -> u8 {
    match model {
        2 => 1,
        3 => 2,
        _ => 0,
    }
}

// Couleurs (linéaires, comme dans Blender)
const BLANC: [f32; 3] = [0.92, 0.92, 0.9];
const ROUGE: [f32; 3] = [0.8, 0.06, 0.05];
const GRIS: [f32; 3] = [0.35, 0.36, 0.38];
const NOIR: [f32; 3] = [0.06, 0.06, 0.07];
const OLIVE: [f32; 3] = [0.24, 0.29, 0.13];
const OLIVE_F: [f32; 3] = [0.17, 0.21, 0.09];
const JAUNE: [f32; 3] = [0.95, 0.75, 0.08];
const JAUNE_C: [f32; 3] = [0.98, 0.78, 0.06];
const ACIER: [f32; 3] = [0.55, 0.57, 0.6];
const FEU_J: [f32; 3] = [1.0, 0.85, 0.2];
const FEU_O: [f32; 3] = [1.0, 0.4, 0.05];
const FEU_R: [f32; 3] = [0.9, 0.12, 0.02];
const FEU_BLEU: [f32; 3] = [0.3, 0.6, 1.0];

/// Un voxel de roquette : (le long de l'axe, de côté, vers le haut) dans la
/// grille du modèle Blender, sa couleur, et s'il fait partie de la flamme
type Cells = HashMap<(i32, i32, i32), ([f32; 3], bool)>;

/// Disque de voxels de rayon `r` autour de l'axe (comme dans Blender)
fn disc(r: f32) -> Vec<(i32, i32)> {
    let n = r as i32 + 1;
    let mut out = Vec::new();
    for j in -n..=n {
        for k in -n..=n {
            if (j * j + k * k) as f32 <= r * r + 0.3 {
                out.push((j, k));
            }
        }
    }
    out
}

fn flame(c: &mut Cells, rings: &[(i32, f32, [f32; 3])]) {
    for &(i, r, col) in rings {
        for (j, k) in disc(r) {
            c.insert((i, j, k), (col, true));
        }
    }
}

const CROSS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const DIAG: [(i32, i32); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];

/// A : la classique rouge et blanche (bolide rouge)
fn classic() -> (Cells, i32) {
    let mut c = Cells::new();
    let len = 18;
    for i in 0..len {
        let r = if i < 12 { 3.0 } else { (3.0 - (i - 11) as f32 * 0.55).max(0.4) };
        for (j, k) in disc(r) {
            let col = if i == 0 {
                GRIS
            } else if i >= 12 || i == 9 || i == 10 {
                ROUGE
            } else {
                BLANC
            };
            c.insert((i, j, k), (col, false));
        }
    }
    // hublot sur le dessus
    for (di, dj) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        c.insert((7 + di, dj, 3), (NOIR, false));
    }
    // 4 ailerons en croix
    for i in 0..5 {
        for t in 4..4 + (4 - i / 2) {
            for (dj, dk) in CROSS {
                c.insert((i, dj * t, dk * t), (ROUGE, false));
            }
        }
    }
    // tuyère
    for (j, k) in disc(2.0) {
        c.insert((-1, j, k), (NOIR, false));
    }
    flame(&mut c, &[(-2, 1.8, FEU_J), (-3, 1.6, FEU_J), (-4, 1.4, FEU_O), (-5, 1.2, FEU_O), (-6, 1.0, FEU_O), (-7, 0.8, FEU_R), (-8, 0.5, FEU_R)]);
    (c, len)
}

/// B : le missile militaire kaki (4x4 vert)
fn missile() -> (Cells, i32) {
    let mut c = Cells::new();
    let len = 24;
    for i in 0..len {
        let r = if i < 19 { 2.0 } else { (2.0 - (i - 18) as f32 * 0.4).max(0.4) };
        for (j, k) in disc(r) {
            let mut col = OLIVE;
            if i >= 19 {
                col = ACIER;
            }
            if i == 15 || i == 16 || i == 3 {
                col = JAUNE;
            }
            if k <= -2 && col == OLIVE {
                col = OLIVE_F;
            }
            if i == 0 {
                col = NOIR;
            }
            c.insert((i, j, k), (col, false));
        }
    }
    // grands ailerons de queue en X
    for i in 0..6 {
        let span = 3 + (6 - i) / 2;
        for t in 1..=span {
            for (sj, sk) in DIAG {
                c.entry((i, sj * t, sk * t)).or_insert((OLIVE_F, false));
            }
        }
    }
    // petits ailerons à l'avant
    for i in 12..=14 {
        let ts: &[i32] = if i == 13 { &[1, 2, 3] } else { &[1, 2] };
        for &t in ts {
            for (sj, sk) in DIAG {
                c.entry((i, sj * t, sk * t)).or_insert((ACIER, false));
            }
        }
    }
    // inscription : tirets noirs sur le dessus
    for i in 6..11 {
        c.insert((i, 0, 2), (if i % 2 == 0 { NOIR } else { OLIVE }, false));
    }
    flame(&mut c, &[(-1, 1.4, FEU_BLEU), (-2, 1.2, FEU_BLEU), (-3, 1.0, FEU_J), (-4, 0.6, FEU_O)]);
    (c, len)
}

/// C : la roquette jaune et noire (taxi jaune)
fn yellow() -> (Cells, i32) {
    let mut c = Cells::new();
    let len = 20;
    for i in 0..len {
        let r = if i < 14 { 2.5 } else { (2.5 - (i - 13) as f32 * 0.45).max(0.4) };
        for (j, k) in disc(r) {
            let col = if i == 0 {
                GRIS
            } else if i >= 18 || i == 13 || i == 5 || i == 7 {
                NOIR
            } else {
                JAUNE_C
            };
            c.insert((i, j, k), (col, false));
        }
    }
    // 4 ailerons noirs en flèche, en croix
    for i in -1..6 {
        let reach = if i >= 0 { 3 + (5 - i).max(0) } else { 7 };
        for t in 2..=reach {
            if i == -1 && t < 5 {
                continue;
            }
            for (dj, dk) in CROSS {
                c.entry((i, dj * t, dk * t)).or_insert((NOIR, false));
            }
        }
    }
    // petits ailerons avant en X
    for i in [10, 11] {
        for (sj, sk) in DIAG {
            for t in [1, 2] {
                c.entry((i, sj * t, sk * t)).or_insert((ACIER, false));
            }
        }
    }
    // tuyère
    for (j, k) in disc(1.8) {
        c.insert((-1, j, k), (GRIS, false));
    }
    for (j, k) in disc(1.0) {
        c.insert((-1, j, k), (NOIR, false));
    }
    flame(&mut c, &[(-2, 1.6, FEU_J), (-3, 1.5, FEU_J), (-4, 1.3, FEU_O), (-5, 1.1, FEU_O), (-6, 0.9, FEU_R), (-7, 0.5, FEU_R)]);
    (c, len)
}

/// Un modèle de roquette prêt à afficher
pub(crate) struct RocketModel {
    pub(crate) body: Handle<Mesh>,
    /// Flamme, dans le repère de la tuyère (posée en `nozzle`)
    pub(crate) flame: Handle<Mesh>,
    /// Sortie de la tuyère (repère de la roquette) : la fumée part de là
    pub(crate) nozzle: Vec3,
    /// Voxels du corps (centre dans le repère de la roquette, couleur) : ils
    /// volent en éclats à l'explosion
    pub(crate) cells: Vec<(Vec3, [f32; 3])>,
}

#[derive(Resource)]
pub(crate) struct RocketModels {
    pub(crate) models: Vec<RocketModel>,
    pub(crate) body_mat: Handle<StandardMaterial>,
    pub(crate) flame_mat: Handle<StandardMaterial>,
    /// Fine fumée blanche du propulseur
    pub(crate) smoke_mat: Handle<StandardMaterial>,
}

/// Case de la grille Blender (i le long de l'axe, j de côté, k vers le haut)
/// -> repère de la roquette (nez vers -Z, dessus vers +Y)
fn to_local(i: f32, j: f32, k: f32, mid: f32) -> Vec3 {
    Vec3::new(-j, k, -(i - mid)) * ROCKET_VOXEL
}

/// Maillage des faces visibles d'un groupe de voxels (corps ou flamme)
fn voxel_mesh(cells: &Cells, flame: bool, mid: f32, offset: Vec3) -> Mesh {
    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut nrm: Vec<[f32; 3]> = Vec::new();
    let mut col: Vec<[f32; 4]> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let h = ROCKET_VOXEL * 0.5;
    // voisin dans la grille -> normale dans le repère de la roquette
    let dirs: [((i32, i32, i32), Vec3); 6] = [
        ((1, 0, 0), Vec3::NEG_Z),
        ((-1, 0, 0), Vec3::Z),
        ((0, 1, 0), Vec3::NEG_X),
        ((0, -1, 0), Vec3::X),
        ((0, 0, 1), Vec3::Y),
        ((0, 0, -1), Vec3::NEG_Y),
    ];
    for (&(i, j, k), &(c, is_flame)) in cells {
        if is_flame != flame {
            continue;
        }
        let center = to_local(i as f32, j as f32, k as f32, mid) - offset;
        for ((di, dj, dk), n) in dirs {
            if cells.get(&(i + di, j + dj, k + dk)).is_some_and(|o| o.1 == flame) {
                continue;
            }
            // deux axes de la face, tels que u × v = n (face vue de dehors)
            let u = if n.x.abs() > 0.5 { Vec3::Y } else if n.y.abs() > 0.5 { Vec3::Z } else { Vec3::X };
            let v = n.cross(u);
            let base = pos.len() as u32;
            for (su, sv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                pos.push((center + n * h + (u * su + v * sv) * h).to_array());
                nrm.push(n.to_array());
                col.push([c[0], c[1], c[2], 1.0]);
            }
            idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

pub(crate) fn setup_rocket_models(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut models = Vec::new();
    for (cells, len) in [classic(), missile(), yellow()] {
        let mid = (len - 1) as f32 * 0.5;
        // sortie de la tuyère : derrière la dernière rangée du corps (i = -1)
        let nozzle = to_local(-1.5, 0.0, 0.0, mid);
        let body_cells = cells
            .iter()
            .filter(|(_, v)| !v.1)
            .map(|(&(i, j, k), v)| (to_local(i as f32, j as f32, k as f32, mid), v.0))
            .collect();
        models.push(RocketModel {
            body: meshes.add(voxel_mesh(&cells, false, mid, Vec3::ZERO)),
            flame: meshes.add(voxel_mesh(&cells, true, mid, nozzle)),
            nozzle,
            cells: body_cells,
        });
    }
    commands.insert_resource(RocketModels {
        models,
        body_mat: materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.55, ..default() }),
        flame_mat: materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, ..default() }),
        smoke_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(0.95, 0.95, 0.95, 0.5),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 1.0,
            ..default()
        }),
    });
}
