//! Dégâts visibles des voitures : la carrosserie se cabosse à chaque choc,
//! le pare-brise se fêle puis éclate, les vitres volent en morceaux, les
//! pare-chocs se détachent. Plus la voiture a perdu de points de vie, plus
//! elle est abîmée (et moins elle roule bien : voir `DriveInput::wear`).
//!
//! Chaque modèle de voiture est découpé en pièces (`PartKind`) : pour les
//! voitures voxel, ce sont des fichiers séparés (`<modèle>_<pièce>.glb`),
//! découpés depuis la caisse d'origine selon leur matière et leur position.

use crate::*;

/// Les pièces d'une voiture
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PartKind {
    Carrosserie,
    PareBrise,
    Vitres,
    PareChocAvant,
    PareChocArriere,
    Capot,
    PorteGauche,
    PorteDroite,
}

impl PartKind {
    pub(crate) const ALL: [PartKind; 8] = [
        PartKind::Carrosserie,
        PartKind::PareBrise,
        PartKind::Vitres,
        PartKind::PareChocAvant,
        PartKind::PareChocArriere,
        PartKind::Capot,
        PartKind::PorteGauche,
        PartKind::PorteDroite,
    ];

    /// Pièces de tôle : elles se cabossent et perdent des voxels aux chocs
    pub(crate) fn is_sheet_metal(self) -> bool {
        matches!(self, PartKind::Carrosserie | PartKind::Capot | PartKind::PorteGauche | PartKind::PorteDroite)
    }

    /// Nom du fichier de la pièce : `models/<modèle>_<suffixe>.glb`
    pub(crate) fn file_suffix(self) -> &'static str {
        match self {
            PartKind::Carrosserie => "carrosserie",
            PartKind::PareBrise => "parebrise",
            PartKind::Vitres => "vitres",
            PartKind::PareChocAvant => "parechoc_av",
            PartKind::PareChocArriere => "parechoc_ar",
            PartKind::Capot => "capot",
            PartKind::PorteGauche => "porte_g",
            PartKind::PorteDroite => "porte_d",
        }
    }
}

/// Une pièce de voiture : entité placée au centre de la pièce (pour qu'une
/// fois détachée elle tourne sur elle-même), enfant de la voiture
#[derive(Component)]
pub(crate) struct CarPart {
    pub(crate) kind: PartKind,
    /// Demi-tailles de la pièce (pour répartir les éclats de verre)
    pub(crate) half: Vec3,
}

/// Géométrie des pièces des voitures voxel (centre, demi-tailles), dans le
/// repère de la voiture, mesurée sur les fichiers découpés, et couleur de
/// la peinture (pour les éclats de carrosserie)
pub(crate) struct VoxelParts {
    pub(crate) parts: [(Vec3, Vec3); 8],
    pub(crate) paint: LinearRgba,
}

pub(crate) const VOXEL_PARTS: [VoxelParts; 3] = [
    // bolide (dans l'ordre de `PartKind::ALL`)
    VoxelParts {
        parts: [
            (Vec3::new(0.0, 0.675, 0.0), Vec3::new(0.9, 0.525, 2.1)),
            (Vec3::new(0.0, 0.975, -0.525), Vec3::new(0.6, 0.075, 0.075)),
            (Vec3::new(0.075, 0.975, 0.15), Vec3::new(0.675, 0.075, 0.6)),
            (Vec3::new(0.0, 0.225, -2.025), Vec3::new(0.9, 0.075, 0.075)),
            (Vec3::new(0.0, 0.525, 1.95), Vec3::new(0.9, 0.375, 0.15)),
            (Vec3::new(0.0, 0.525, -1.275), Vec3::new(0.75, 0.075, 0.675)),
            (Vec3::new(-0.75, 0.45, 0.075), Vec3::new(0.15, 0.3, 0.675)),
            (Vec3::new(0.825, 0.45, 0.075), Vec3::new(0.075, 0.3, 0.675)),
        ],
        paint: LinearRgba::rgb(0.462, 0.004, 0.003),
    },
    // 4x4
    VoxelParts {
        parts: [
            (Vec3::new(0.0, 1.125, 0.0), Vec3::new(0.9, 0.825, 2.25)),
            (Vec3::new(0.0, 1.5, -0.825), Vec3::new(0.6, 0.15, 0.075)),
            (Vec3::new(0.0, 1.5, -0.225), Vec3::new(0.75, 0.15, 0.525)),
            (Vec3::new(0.0, 0.525, -2.25), Vec3::new(0.9, 0.225, 0.15)),
            (Vec3::new(0.0, 0.375, 2.175), Vec3::new(0.9, 0.075, 0.075)),
            (Vec3::new(0.0, 0.975, -1.575), Vec3::new(0.75, 0.075, 0.675)),
            (Vec3::new(-0.75, 0.9, -0.15), Vec3::new(0.15, 0.45, 0.45)),
            (Vec3::new(0.75, 0.9, -0.15), Vec3::new(0.15, 0.45, 0.45)),
        ],
        paint: LinearRgba::rgb(0.025, 0.133, 0.02),
    },
    // taxi
    VoxelParts {
        parts: [
            (Vec3::new(0.0, 0.975, 0.0), Vec3::new(0.75, 0.825, 1.65)),
            (Vec3::new(0.0, 1.275, -0.675), Vec3::new(0.45, 0.225, 0.075)),
            (Vec3::new(0.0, 1.275, 0.225), Vec3::new(0.6, 0.225, 0.825)),
            (Vec3::new(0.0, 0.45, -1.5), Vec3::new(0.75, 0.3, 0.15)),
            (Vec3::new(0.0, 0.45, 1.575), Vec3::new(0.75, 0.3, 0.075)),
            (Vec3::new(0.0, 0.675, -1.125), Vec3::new(0.6, 0.075, 0.375)),
            (Vec3::new(-0.6, 0.6, 0.075), Vec3::new(0.15, 0.45, 0.525)),
            (Vec3::new(0.6, 0.6, 0.075), Vec3::new(0.15, 0.45, 0.525)),
        ],
        paint: LinearRgba::rgb(0.73, 0.392, 0.004),
    },
];

/// Bits de l'état des pièces (transmis aux autres joueurs avec l'état de la voiture)
pub(crate) const DMG_GLASS_CRACKED: u8 = 1;
pub(crate) const DMG_GLASS_GONE: u8 = 2;
pub(crate) const DMG_WINDOWS_GONE: u8 = 4;
pub(crate) const DMG_FRONT_GONE: u8 = 8;
pub(crate) const DMG_REAR_GONE: u8 = 16;
pub(crate) const DMG_HOOD_GONE: u8 = 32;
pub(crate) const DMG_DOOR_L_GONE: u8 = 64;
pub(crate) const DMG_DOOR_R_GONE: u8 = 128;
/// Capot et portes (voitures voxel seulement)
pub(crate) const DMG_PANELS: u8 = DMG_HOOD_GONE | DMG_DOOR_L_GONE | DMG_DOOR_R_GONE;
pub(crate) const DMG_ALL: u8 = 255;

/// État des pièces d'une voiture : `mask` est ce qui doit être (décidé par
/// les dégâts pour notre voiture, reçu du réseau pour les autres), `applied`
/// ce qui est déjà fait à l'écran
#[derive(Component, Default)]
pub(crate) struct CarDamage {
    pub(crate) mask: u8,
    pub(crate) applied: u8,
    /// Voiture réparée (réapparition) : on reconstruit son apparence à neuf
    pub(crate) reset: bool,
}

/// Maillage propre à une voiture (copié du modèle partagé), qu'on peut
/// cabosser, avec la position d'origine de chaque sommet
#[derive(Component)]
pub(crate) struct DentOriginal(pub(crate) Vec<[f32; 3]>);

/// Pavé découpé en petits carreaux (n × n par face) : il peut se cabosser
/// joliment, contrairement à un pavé simple qui n'a que ses 8 coins
pub(crate) fn subdivided_box(size: Vec3, n: u32) -> Mesh {
    let h = size / 2.0;
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();
    // (normale, axe u, axe v) de chaque face
    let faces = [
        (Vec3::X, Vec3::NEG_Z, Vec3::Y),
        (Vec3::NEG_X, Vec3::Z, Vec3::Y),
        (Vec3::Y, Vec3::X, Vec3::NEG_Z),
        (Vec3::NEG_Y, Vec3::X, Vec3::Z),
        (Vec3::Z, Vec3::X, Vec3::Y),
        (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
    ];
    for (nrm, u, v) in faces {
        let base = positions.len() as u32;
        for j in 0..=n {
            for i in 0..=n {
                let fu = i as f32 / n as f32 * 2.0 - 1.0;
                let fv = j as f32 / n as f32 * 2.0 - 1.0;
                let p = nrm * h + u * h * fu + v * h * fv;
                positions.push([p.x, p.y, p.z]);
                normals.push([nrm.x, nrm.y, nrm.z]);
                uvs.push([i as f32 / n as f32, j as f32 / n as f32]);
            }
        }
        for j in 0..n {
            for i in 0..n {
                let a = base + j * (n + 1) + i;
                let b = a + 1;
                let c = a + n + 1;
                let d = c + 1;
                indices.extend_from_slice(&[a, b, d, a, d, c]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}

/// Cabosse un maillage autour du point `p` (repère du maillage), en poussant
/// les sommets proches dans la direction `dir`, et noircit un peu la peinture
/// autour (rayures)
fn dent_mesh(mesh: &mut Mesh, original: &[[f32; 3]], p: Vec3, dir: Vec3, depth: f32, radius: f32) {
    crease_mesh(mesh, original, p, p, dir, depth, radius, 0.3, false);
}

/// Pli dans la tôle : les sommets proches du segment `a`→`b` (repère du
/// maillage) sont poussés selon `dir` ; un segment réduit à un point fait une
/// bosse ronde. La peinture fonce dans le creux (`darken` au centre).
/// `through` : la distance ne compte pas dans l'épaisseur (selon `dir`), pour
/// que les deux faces d'une tôle fine se plient ensemble.
pub(crate) fn crease_mesh(mesh: &mut Mesh, original: &[[f32; 3]], a: Vec3, b: Vec3, dir: Vec3, depth: f32, radius: f32, darken: f32, through: bool) {
    let mut moved: Vec<f32> = Vec::new();
    let n = dir.normalize_or_zero();
    let flat = |v: Vec3| if through { v - n * v.dot(n) } else { v };
    let (a, b) = (flat(a), flat(b));
    let ab = b - a;
    let len2 = ab.length_squared();
    if let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(pos)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
        moved = vec![0.0; pos.len()];
        for (k, v) in pos.iter_mut().enumerate() {
            let cur = Vec3::from(*v);
            let q = flat(cur);
            // point du segment le plus proche
            let t = if len2 > 1e-8 { ((q - a).dot(ab) / len2).clamp(0.0, 1.0) } else { 0.0 };
            let d = q.distance(a + ab * t);
            if d >= radius {
                continue;
            }
            let f = (1.0 - d / radius).powi(2);
            let mut next = cur + dir * (depth * f);
            // pas plus de DENT_MAX par rapport à la forme d'origine
            let orig = Vec3::from(original[k]);
            let off = next - orig;
            if off.length() > DENT_MAX {
                next = orig + off.normalize() * DENT_MAX;
            }
            *v = next.to_array();
            moved[k] = f;
        }
    }
    if let Some(bevy::render::mesh::VertexAttributeValues::Float32x4(cols)) = mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR) {
        for (k, c) in cols.iter_mut().enumerate() {
            let f = moved.get(k).copied().unwrap_or(0.0);
            if f > 0.0 {
                let dark = 1.0 - darken * f;
                c[0] *= dark;
                c[1] *= dark;
                c[2] *= dark;
            }
        }
    }
    refresh_normals(mesh);
}

/// Recalcule l'éclairage (normales) d'un maillage déformé : chaque face
/// pliée prend la lumière selon sa nouvelle orientation, ce qui fait
/// ressortir les bosses et les plis. Les faces absentes du maillage (voxels
/// arrachés) gardent leur normale, pour le jour où elles reviennent.
pub(crate) fn refresh_normals(mesh: &mut Mesh) {
    let Some(idx) = mesh.indices().map(|i| i.iter().collect::<Vec<usize>>()) else { return };
    let pos: Vec<Vec3> = match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(bevy::render::mesh::VertexAttributeValues::Float32x3(p)) => p.iter().map(|v| Vec3::from(*v)).collect(),
        _ => return,
    };
    let mut acc = vec![Vec3::ZERO; pos.len()];
    for t in idx.chunks_exact(3) {
        let (a, b, c) = (t[0], t[1], t[2]);
        if a >= pos.len() || b >= pos.len() || c >= pos.len() {
            continue;
        }
        let n = (pos[b] - pos[a]).cross(pos[c] - pos[a]).normalize_or_zero();
        acc[a] += n;
        acc[b] += n;
        acc[c] += n;
    }
    if let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(nrm)) = mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL) {
        for (o, a) in nrm.iter_mut().zip(&acc) {
            if let Some(n) = a.try_normalize() {
                *o = n.to_array();
            }
        }
    }
}

/// Arrache les voxels touchés par un choc : leurs faces disparaissent du
/// maillage (repère du maillage) et on renvoie, pour chaque voxel, son
/// centre et sa couleur, pour en faire des débris
fn tear_voxels(mesh: &mut Mesh, original: &[[f32; 3]], p: Vec3, radius: f32, max: usize) -> Vec<TornCell> {
    let Some(indices) = mesh.indices() else { return Vec::new() };
    let idx: Vec<u32> = indices.iter().map(|i| i as u32).collect();
    let pos: Vec<[f32; 3]> = match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(bevy::render::mesh::VertexAttributeValues::Float32x3(v)) => v.clone(),
        _ => return Vec::new(),
    };
    let nrm: Vec<[f32; 3]> = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL) {
        Some(bevy::render::mesh::VertexAttributeValues::Float32x3(v)) => v.clone(),
        _ => return Vec::new(),
    };
    let col: Option<Vec<[f32; 4]>> = match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
        Some(bevy::render::mesh::VertexAttributeValues::Float32x4(v)) => Some(v.clone()),
        _ => None,
    };
    // Chaque triangle appartient à un voxel : on le retrouve d'après la forme
    // d'origine (avant les bosses), en rentrant d'un demi-voxel sous la face
    let cell_of = |t: usize| -> IVec3 {
        let (a, b, c) = (idx[t * 3] as usize, idx[t * 3 + 1] as usize, idx[t * 3 + 2] as usize);
        let centroid = (Vec3::from(original[a]) + Vec3::from(original[b]) + Vec3::from(original[c])) / 3.0;
        let inside = centroid - Vec3::from(nrm[a]) * (VOXEL_SIZE * 0.5);
        (inside / VOXEL_SIZE).floor().as_ivec3()
    };
    let tri_count = idx.len() / 3;
    // Les voxels sont pleins (6 faces chacun, intérieur compris) : on
    // n'arrache que ceux qui sont à découvert (un voisin manquant), pour ne
    // pas creuser sous une tôle encore en place
    let present: HashSet<IVec3> = (0..tri_count).map(cell_of).collect();
    let exposed = |c: IVec3| {
        [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z].iter().any(|d| !present.contains(&(c + *d)))
    };
    // voxels dont une face est dans le rayon du choc, du plus proche au plus loin
    let mut hit: Vec<(f32, IVec3)> = Vec::new();
    for t in 0..tri_count {
        let (a, b, c) = (idx[t * 3] as usize, idx[t * 3 + 1] as usize, idx[t * 3 + 2] as usize);
        let centroid = (Vec3::from(pos[a]) + Vec3::from(pos[b]) + Vec3::from(pos[c])) / 3.0;
        let d = centroid.distance(p);
        if d < radius {
            let cell = cell_of(t);
            if !exposed(cell) {
                continue;
            }
            if !hit.iter().any(|(_, c)| *c == cell) {
                hit.push((d, cell));
            }
        }
    }
    if hit.is_empty() {
        return Vec::new();
    }
    hit.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    hit.truncate(max);
    let removed: HashSet<IVec3> = hit.iter().map(|(_, c)| *c).collect();
    // on retire toutes les faces de ces voxels, en notant leur couleur
    let mut kept: Vec<u32> = Vec::with_capacity(idx.len());
    let mut colors: HashMap<IVec3, ([f32; 3], f32)> = HashMap::new();
    let mut tris: HashMap<IVec3, Vec<u32>> = HashMap::new();
    for t in 0..tri_count {
        let cell = cell_of(t);
        if removed.contains(&cell) {
            tris.entry(cell).or_default().extend_from_slice(&idx[t * 3..t * 3 + 3]);
            if let Some(cols) = &col {
                let c = cols[idx[t * 3] as usize];
                let e = colors.entry(cell).or_insert(([0.0; 3], 0.0));
                e.0[0] += c[0];
                e.0[1] += c[1];
                e.0[2] += c[2];
                e.1 += 1.0;
            }
        } else {
            kept.extend_from_slice(&idx[t * 3..t * 3 + 3]);
        }
    }
    mesh.insert_indices(Indices::U32(kept));
    removed
        .into_iter()
        .map(|cell| {
            let center = (cell.as_vec3() + Vec3::splat(0.5)) * VOXEL_SIZE;
            let color = colors.get(&cell).map_or([0.3, 0.3, 0.3], |(c, n)| [c[0] / n, c[1] / n, c[2] / n]);
            let tris = tris.remove(&cell).unwrap_or_default();
            TornCell { center, color, tris }
        })
        .collect()
}

/// Un voxel arraché : où il était (repère du maillage), sa couleur et ses
/// triangles (pour le remettre en place)
pub(crate) struct TornCell {
    pub(crate) center: Vec3,
    pub(crate) color: [f32; 3],
    pub(crate) tris: Vec<u32>,
}

/// Voxels arrachés à ce maillage de carrosserie, en attente de réparation
#[derive(Component, Default)]
pub(crate) struct TornVoxels(pub(crate) Vec<TornCell>);

/// Couleurs d'origine des sommets (les bosses noircissent la peinture)
#[derive(Component)]
pub(crate) struct OriginalColors(pub(crate) Vec<[f32; 4]>);

/// Matériau d'un voxel arraché d'une couleur donnée (mis en cache)
pub(crate) fn chip_material(
    cache: &mut VoxelChipMaterials,
    materials: &mut Assets<StandardMaterial>,
    color: [f32; 3],
) -> Handle<StandardMaterial> {
    let key = [(color[0] * 31.0) as u8, (color[1] * 31.0) as u8, (color[2] * 31.0) as u8];
    cache
        .0
        .entry(key)
        .or_insert_with(|| {
            materials.add(StandardMaterial {
                base_color: Color::LinearRgba(LinearRgba::rgb(color[0], color[1], color[2])),
                perceptual_roughness: 0.6,
                ..default()
            })
        })
        .clone()
}

/// Matériaux des voxels arrachés, un par couleur (mis en cache)
#[derive(Resource, Default)]
pub(crate) struct VoxelChipMaterials(pub(crate) HashMap<[u8; 3], Handle<StandardMaterial>>);

/// Chaque choc subi par NOTRE voiture la déforme là où il a eu lieu : la
/// carrosserie se cabosse, et aux chocs violents (accident, saut qui finit
/// sur la caisse) des voxels s'arrachent et tombent sur la route
/// Le maillage d'une pièce est partagé par toutes les voitures du même
/// modèle : avant de le déformer, on en fait une copie propre à cette voiture
/// (et on garde sa forme et ses couleurs d'origine pour la réparation).
/// Renvoie le maillage à modifier et sa forme d'origine.
pub(crate) fn own_mesh_copy(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    e: Entity,
    mesh3d: &mut Mesh3d,
    original: Option<&DentOriginal>,
    mat: Option<&MeshMaterial3d<StandardMaterial>>,
) -> Option<(Handle<Mesh>, Vec<[f32; 3]>)> {
    if let Some(o) = original {
        return Some((mesh3d.0.clone(), o.0.clone()));
    }
    let copy = meshes.get(&mesh3d.0).cloned()?;
    let orig: Vec<[f32; 3]> = match copy.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(bevy::render::mesh::VertexAttributeValues::Float32x3(p)) => p.clone(),
        _ => return None,
    };
    let colors: Option<Vec<[f32; 4]>> = match copy.attribute(Mesh::ATTRIBUTE_COLOR) {
        Some(bevy::render::mesh::VertexAttributeValues::Float32x4(c)) => Some(c.clone()),
        _ => None,
    };
    let h = meshes.add(copy);
    mesh3d.0 = h.clone();
    commands.entity(e).insert(DentOriginal(orig.clone()));
    if let Some(c) = colors {
        commands.entity(e).insert(OriginalColors(c));
    }
    // une fois des voxels arrachés ou la tôle pliée, on voit l'intérieur :
    // les faces doivent être visibles des deux côtés
    if let Some(m) = mat.and_then(|m| materials.get_mut(&m.0)) {
        m.double_sided = true;
        m.cull_mode = None;
    }
    Some((h, orig))
}

pub(crate) fn apply_dents(
    mut commands: Commands,
    mut impacts: EventReader<VehicleImpact>,
    mut rockets: EventReader<RocketHit>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut chip_mats: ResMut<VoxelChipMaterials>,
    fx: Res<FxAssets>,
    mut cars: Query<(Entity, &Transform, &VehicleBody, &CarModel, &mut Health), With<DrivenCar>>,
    parts: Query<(Entity, &CarPart, &Parent)>,
    children: Query<&Children>,
    mut mesh_q: Query<(
        &mut Mesh3d,
        &GlobalTransform,
        Option<&DentOriginal>,
        Option<&MeshMaterial3d<StandardMaterial>>,
        Option<&mut TornVoxels>,
    )>,
    mut seed: Local<u32>,
) {
    // (point du choc, direction vers la voiture, vitesse, centre de
    // l'explosion pour une roquette)
    let all_hits: Vec<(Entity, (Vec3, Vec3, f32, Option<Vec3>))> = impacts
        .read()
        .filter(|h| {
            // la caisse qui tape le sol (tonneau, retournement) compte aussi,
            // mais seulement quand c'est violent
            let min = if h.kind == ImpactKind::Ground { SMALL_IMPACT_SPEED * 1.5 } else { SMALL_IMPACT_SPEED * 0.8 };
            h.speed >= min
        })
        .map(|h| (h.entity, (h.position, h.normal, h.speed, None)))
        .collect();
    let rocket_hits: Vec<(Entity, Vec3)> = rockets.read().map(|r| (r.entity, r.blast)).collect();
    for (car, car_tf, body, model, mut health) in &mut cars {
    // Règle : chaque PV perdu fait tomber un voxel au sol (voir `Health::damage`)
    let to_drop = std::mem::take(&mut health.drop_pending) as usize;
    let mut hits: Vec<(Vec3, Vec3, f32, Option<Vec3>)> =
        all_hits.iter().filter(|(e, _)| *e == car).map(|(_, h)| *h).collect();
    // Roquette : une bosse du côté de l'explosion
    for &(target, blast) in &rocket_hits {
        if target != car {
            continue;
        }
        let c = car_tf.translation + car_tf.rotation * Vec3::Y * 0.6;
        let toward = (blast - c).normalize_or_zero();
        hits.push((c + toward * 1.0, -toward, BIG_IMPACT_SPEED, Some(blast)));
    }
    if hits.is_empty() && to_drop == 0 {
        continue;
    }
    // Les voxels tombent du côté du coup qui a fait le plus mal : la
    // roquette s'il y en a une, sinon le choc le plus violent
    let drop_at: Option<(Vec3, Vec3, f32)> = hits
        .iter()
        .find(|h| h.3.is_some())
        .map(|h| (h.3.unwrap_or(h.0), h.1, h.2))
        .or_else(|| {
            hits.iter()
                .max_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal))
                .map(|h| (h.0, h.1, h.2))
        });
    let mut left = to_drop;
    // juste après une réapparition (invulnérable), la voiture neuve ne se
    // cabosse pas (et ne perd rien : elle n'a pas perdu de PV)
    if health.immune <= 0.0 && !hits.is_empty() {
    // la tôle encore en place : carrosserie, capot et portes
    let sheet: Vec<Entity> = parts
        .iter()
        .filter(|(_, part, parent)| parent.get() == car && part.kind.is_sheet_metal())
        .flat_map(|(e, _, _)| children.iter_descendants(e).collect::<Vec<_>>())
        .collect();
    let panel_meshes: Vec<Entity> = parts
        .iter()
        .filter(|(_, part, parent)| parent.get() == car && matches!(part.kind, PartKind::Capot | PartKind::PorteGauche | PartKind::PorteDroite))
        .flat_map(|(e, _, _)| children.iter_descendants(e).collect::<Vec<_>>())
        .collect();
    for e in sheet {
        let Ok((mut mesh3d, gt, original, mat, mut torn)) = mesh_q.get_mut(e) else { continue };
        let mut newly_torn: Vec<TornCell> = Vec::new();
        let inv = gt.affine().inverse();
        let rot_inv = gt.compute_transform().rotation.inverse();
        let Some((handle, orig)) = own_mesh_copy(&mut commands, &mut meshes, &mut materials, e, &mut mesh3d, original, mat) else {
            continue;
        };
        // le capot et les portes, en tôle fine, se cabossent davantage
        let depth_gain = if panel_meshes.contains(&e) { PANEL_DENT_GAIN } else { 1.0 };
        let Some(mesh) = meshes.get_mut(&handle) else { continue };
        let has_colors = mesh.attribute(Mesh::ATTRIBUTE_COLOR).is_some();
        // Voxels arrachés (modèles voxel : ils ont des couleurs par sommet),
        // les plus proches du coup d'abord, en cherchant de plus en plus loin
        // tant qu'il en manque
        if let (true, Some((at, n, speed))) = (has_colors && left > 0, drop_at) {
            let violence = ((speed - VOXEL_LOSS_SPEED) / BIG_IMPACT_SPEED).clamp(0.0, 1.5);
            let local_at = inv.transform_point3(at);
            let mut radius = VOXEL_LOSS_RADIUS * (1.0 + violence);
            while left > 0 && radius < 6.0 {
                for cell in tear_voxels(mesh, &orig, local_at, radius, left) {
                    left -= 1;
                    let world = gt.transform_point(cell.center);
                    let chip = chip_material(&mut chip_mats, &mut materials, cell.color);
                    newly_torn.push(cell);
                    spawn_loose_voxel(&mut commands, &fx, chip, world, gt.compute_transform().rotation, body.vel, -n, violence, car, &mut seed);
                    health.voxels_lost += 1;
                }
                radius *= 1.6;
            }
        }
        for &(p, n, speed, _) in &hits {
            let strength = ((speed - SMALL_IMPACT_SPEED * 0.8) / BIG_IMPACT_SPEED).clamp(0.0, 1.5);
            let local_p = inv.transform_point3(p);
            // la normale du choc pointe vers la voiture : on enfonce dans ce sens
            let local_dir = (rot_inv * n).normalize_or_zero();
            dent_mesh(mesh, &orig, local_p, local_dir, DENT_DEPTH * strength * depth_gain, DENT_RADIUS * (0.7 + 0.5 * strength));
        }
        // on garde les voxels arrachés en mémoire : le camion pourra les remettre
        if !newly_torn.is_empty() {
            match torn.as_deref_mut() {
                Some(t) => t.0.extend(newly_torn),
                None => {
                    commands.entity(e).insert(TornVoxels(newly_torn));
                }
            }
        }
    }
    }
    // Il en manque encore (plus de voxels à découvert, ou voiture d'origine
    // sans voxels) : des voxels de la couleur de la voiture tombent quand même
    if left > 0 {
        let (at, n, speed) = drop_at.unwrap_or((car_tf.translation + Vec3::Y * 0.8, Vec3::NEG_Y, SMALL_IMPACT_SPEED));
        let violence = ((speed - VOXEL_LOSS_SPEED) / BIG_IMPACT_SPEED).clamp(0.0, 1.5);
        let chip = fx.chip_mats.get(model.0 as usize).cloned().unwrap_or_else(|| fx.chip_mats[0].clone());
        let from = car_tf.translation + Vec3::Y * 0.7 + (at - car_tf.translation).normalize_or_zero() * 0.8;
        for _ in 0..left {
            let jitter = Vec3::new(rand01(&mut seed) - 0.5, rand01(&mut seed) - 0.5, rand01(&mut seed) - 0.5) * 0.8;
            spawn_loose_voxel(&mut commands, &fx, chip.clone(), from + jitter, car_tf.rotation, body.vel, -n, violence, car, &mut seed);
            health.voxels_lost += 1;
        }
    }
    }
}

/// Un voxel tombé d'une voiture : il vole, retombe sur la piste, et sa voiture
/// peut le ramasser (1 voxel rapporté au camion = 1 PV)
#[allow(clippy::too_many_arguments)]
fn spawn_loose_voxel(
    commands: &mut Commands,
    fx: &FxAssets,
    mat: Handle<StandardMaterial>,
    at: Vec3,
    rot: Quat,
    car_vel: Vec3,
    away: Vec3,
    violence: f32,
    owner: Entity,
    seed: &mut u32,
) {
    let vel = car_vel * 0.6
        + away * (2.0 + rand01(seed) * 3.0) * (0.6 + violence)
        + Vec3::Y * (2.0 + rand01(seed) * 3.0)
        + Vec3::new(rand01(seed) - 0.5, 0.0, rand01(seed) - 0.5) * 3.0;
    commands.spawn((
        Mesh3d(fx.voxel_mesh.clone()),
        MeshMaterial3d(mat),
        Transform::from_translation(at).with_rotation(rot),
        Debris {
            vel,
            ang_vel: Vec3::new(rand01(seed) - 0.5, rand01(seed) - 0.5, rand01(seed) - 0.5) * 10.0,
            age: 0.0,
            half_h: VOXEL_SIZE * 0.5,
            resting: false,
        },
        // un morceau de SA voiture : elle pourra le ramasser
        LooseVoxel { owner, pickable_in: 0.6 },
        DebrisOwner(owner),
    ));
}

/// Règles de dégâts de NOTRE voiture : selon ses points de vie, et les gros
/// chocs à l'avant ou à l'arrière qui arrachent un pare-chocs
pub(crate) fn local_damage_rules(
    mut impacts: EventReader<VehicleImpact>,
    mut rockets: EventReader<RocketHit>,
    mut respawned: EventReader<VehicleRespawned>,
    mut q: Query<(Entity, &Transform, &CarModel, &mut Health, &mut CarDamage), With<DrivenCar>>,
) {
    let respawned: Vec<Entity> = respawned.read().map(|r| r.entity).collect();
    let impacts: Vec<&VehicleImpact> = impacts.read().collect();
    let rockets: Vec<(Entity, Vec3)> = rockets.read().map(|r| (r.entity, r.blast)).collect();
    for (entity, tf, model, mut health, mut dmg) in &mut q {
    if respawned.contains(&entity) {
        health.voxels_lost = 0;
        health.heal_credit = 0.0;
        dmg.mask = 0;
        dmg.reset = true;
        continue;
    }
    let mut mask = dmg.mask;
    let hp = health.hp;
    if health.dead {
        mask |= DMG_ALL;
    }
    if hp <= MAX_HP * 70 / 100 {
        mask |= DMG_GLASS_CRACKED;
    }
    if hp <= MAX_HP * 45 / 100 {
        mask |= DMG_GLASS_GONE;
    }
    if hp <= MAX_HP * 40 / 100 {
        mask |= DMG_FRONT_GONE;
    }
    if hp <= MAX_HP * 30 / 100 {
        mask |= DMG_WINDOWS_GONE;
    }
    if hp <= MAX_HP * 20 / 100 {
        mask |= DMG_REAR_GONE;
    }
    // Capot et portes : sous `CAR_PANELS_HP`, un choc frontal arrache le
    // capot, un choc sur un flanc la porte de ce côté (au-dessus, ils se
    // cabossent et battent sur leurs charnières : voir `panels.rs`)
    if hp < CAR_PANELS_HP && !health.dead {
        let inv_rot = tf.rotation.inverse();
        let side_hit = |dir: Vec3, mask: &mut u8| {
            // `dir` : d'où vient le coup, dans le repère de la voiture
            let flat = Vec3::new(dir.x, 0.0, dir.z).normalize_or_zero();
            if flat.z < -0.55 {
                *mask |= DMG_HOOD_GONE;
            } else if flat.x < -0.5 {
                *mask |= DMG_DOOR_L_GONE;
            } else if flat.x > 0.5 {
                *mask |= DMG_DOOR_R_GONE;
            }
        };
        for hit in impacts.iter().filter(|h| h.entity == entity) {
            if hit.kind == ImpactKind::Ground || hit.speed < PANEL_DETACH_SPEED {
                continue;
            }
            // la normale du choc pointe vers la voiture : le coup vient de l'opposé
            side_hit(inv_rot * -hit.normal, &mut mask);
        }
        for (e, blast) in &rockets {
            if *e == entity {
                side_hit(inv_rot * (*blast - tf.translation), &mut mask);
            }
        }
    }
    // (la voiture d'origine n'a ni capot ni portes à part)
    if model.0 == 0 || model.0 >= CAR_MODEL_COUNT {
        mask &= !DMG_PANELS;
    }
    let inv = tf.compute_affine().inverse();
    for hit in impacts.iter().filter(|h| h.entity == entity) {
        if hit.kind == ImpactKind::Ground || hp >= MAX_HP * 85 / 100 {
            continue;
        }
        let local = inv.transform_point3(hit.position);
        if hit.speed >= BIG_IMPACT_SPEED * 0.7 {
            if local.z < -1.0 {
                mask |= DMG_FRONT_GONE;
            } else if local.z > 1.0 {
                mask |= DMG_REAR_GONE;
            }
        }
        if hit.speed >= BIG_IMPACT_SPEED && local.z < 0.0 {
            mask |= DMG_GLASS_CRACKED;
        }
    }
    if mask != dmg.mask {
        dmg.mask = mask;
    }
}
}

/// Recopie l'état des pièces dans l'état réseau de notre voiture (codé avec
/// son statut : statut + 10 × pièces), pour que les autres le voient
pub(crate) fn encode_damage_status(mut net: ResMut<Net>, q: Query<&CarDamage, With<LocalCar>>) {
    let Ok(dmg) = q.get_single() else { return };
    let base = status_base(net.my_state[7]);
    net.my_state[7] = base + 10.0 * dmg.mask as f32;
}

/// Voitures des autres joueurs : leur état de pièces arrive par le réseau
pub(crate) fn sync_remote_damage(net: Res<Net>, mut q: Query<(&RemoteCar, &mut CarDamage)>) {
    for (car, mut dmg) in &mut q {
        let Some((s, _)) = net.remote.get(&car.index) else { continue };
        let mask = damage_mask_of(s[7]);
        if mask < dmg.applied && (dmg.applied & !mask) != 0 {
            dmg.reset = true; // réparée (réapparition)
        }
        if dmg.mask != mask {
            dmg.mask = mask;
        }
    }
}

/// Fait arriver à l'écran ce que dit l'état des pièces : fêlures, éclats de
/// verre, pare-chocs qui tombent (en débris qui restent sur la route), ou
/// voiture remise à neuf
pub(crate) fn apply_damage_mask(
    mut commands: Commands,
    fx: Res<FxAssets>,
    models: Res<CarModels>,
    net: Res<Net>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cars: Query<(
        Entity,
        &mut CarDamage,
        &CarModel,
        Option<&mut DrivenCar>,
        Option<&RemoteCar>,
        Option<&VehicleBody>,
        Option<&RemoteMotion>,
    )>,
    parts: Query<(Entity, &CarPart, &Parent, &GlobalTransform)>,
    children: Query<&Children>,
    mut mats: Query<&mut MeshMaterial3d<StandardMaterial>>,
    leftovers: Query<(Entity, Option<&DebrisOwner>, Option<&LooseVoxel>)>,
    mut seed: Local<u32>,
) {
    for (car, mut dmg, model, local, remote, body, motion) in &mut cars {
        // Voiture éliminée (plus aucune vie) : tout ce qu'elle avait semé
        // disparaît aussi
        if local.as_ref().is_some_and(|d| d.out) {
            for (e, owner, loose) in &leftovers {
                if owner.is_some_and(|o| o.0 == car) || loose.is_some_and(|l| l.owner == car) {
                    commands.entity(e).despawn_recursive();
                }
            }
            continue;
        }
        if dmg.reset {
            // Voiture remise à neuf (100 PV ou réapparition) : tout ce qu'elle
            // avait semé sur la piste disparaît (éclats de vitre et de
            // peinture, voxels, pare-chocs arrachés), pour tous les joueurs
            for (e, owner, loose) in &leftovers {
                if owner.is_some_and(|o| o.0 == car) || loose.is_some_and(|l| l.owner == car) {
                    commands.entity(e).despawn_recursive();
                }
            }
            // à neuf : on reconstruit toute l'apparence (pièces et bosses)
            let index = remote.map(|r| r.index).or(local.as_ref().map(|d| d.slot)).unwrap_or(net.my_index.unwrap_or(0));
            let simulated = local.is_some();
            let mut new_body = Handle::default();
            commands.entity(car).despawn_descendants().with_children(|p| {
                new_body = car_visuals(p, &mut meshes, &mut materials, &models, model.0, color_for(index), simulated);
            });
            if let Some(mut l) = local {
                l.body = new_body;
            }
            dmg.reset = false;
            dmg.applied = 0;
            continue;
        }
        let new = dmg.mask & !dmg.applied;
        if new == 0 {
            continue;
        }
        let car_vel = body.map(|b| b.vel).or(motion.map(|m| Vec3::new(m.vel.x, 0.0, m.vel.y))).unwrap_or(Vec3::ZERO);
        // (le modèle d'un pare-brise tout neuf peut ne pas être encore chargé :
        // dans ce cas, on retentera la fêlure à l'image suivante)
        let mut cracked_any = false;
        for (part_e, part, parent, gt) in &parts {
            if parent.get() != car {
                continue;
            }
            let tr = gt.compute_transform();
            match part.kind {
                PartKind::PareBrise if new & DMG_GLASS_CRACKED != 0 && new & DMG_GLASS_GONE == 0 => {
                    for e in children.iter_descendants(part_e) {
                        if let Ok(mut m) = mats.get_mut(e) {
                            m.0 = fx.cracked_glass_mat.clone();
                            cracked_any = true;
                        }
                    }
                }
                PartKind::PareBrise if new & DMG_GLASS_GONE != 0 => {
                    spawn_glass_shards(&mut commands, &fx, tr, part.half, car_vel, 26, car, &mut seed);
                    commands.entity(part_e).despawn_recursive();
                }
                PartKind::Vitres if new & DMG_WINDOWS_GONE != 0 => {
                    spawn_glass_shards(&mut commands, &fx, tr, part.half, car_vel, 30, car, &mut seed);
                    commands.entity(part_e).despawn_recursive();
                }
                PartKind::PareChocAvant
                | PartKind::PareChocArriere
                | PartKind::Capot
                | PartKind::PorteGauche
                | PartKind::PorteDroite => {
                    let (bit, dir) = match part.kind {
                        PartKind::PareChocAvant => (DMG_FRONT_GONE, Vec3::NEG_Z),
                        PartKind::PareChocArriere => (DMG_REAR_GONE, Vec3::Z),
                        // le capot s'envole vers le haut et l'avant
                        PartKind::Capot => (DMG_HOOD_GONE, Vec3::new(0.0, 1.2, -0.6)),
                        PartKind::PorteGauche => (DMG_DOOR_L_GONE, Vec3::NEG_X),
                        _ => (DMG_DOOR_R_GONE, Vec3::X),
                    };
                    if new & bit == 0 {
                        continue;
                    }
                    // la pièce quitte la voiture et devient un débris (cabossée
                    // comme elle l'était)
                    let away = tr.rotation * dir;
                    let r = rand01(&mut seed) - 0.5;
                    commands.entity(part_e).remove_parent_in_place().insert(Debris {
                        vel: car_vel * 0.8 + away * 3.0 + Vec3::Y * (2.5 + rand01(&mut seed) * 2.0),
                        ang_vel: Vec3::new(r * 6.0, rand01(&mut seed) * 4.0 - 2.0, -r * 5.0),
                        age: 0.0,
                        half_h: part.half.y.max(0.05),
                        resting: false,
                    }).insert(DebrisOwner(car));
                    let chip = model_chip_material(&fx, model.0);
                    spawn_chips(&mut commands, &fx, chip, tr.translation, car_vel, 6, car, &mut seed);
                }
                _ => {}
            }
        }
        let mut done = new;
        if new & DMG_GLASS_CRACKED != 0 && new & DMG_GLASS_GONE == 0 && !cracked_any {
            done &= !DMG_GLASS_CRACKED;
        }
        dmg.applied |= done;
    }
}

/// Éclats de carrosserie aux gros chocs des voitures simulées ici
pub(crate) fn impact_chips(
    mut commands: Commands,
    fx: Res<FxAssets>,
    mut impacts: EventReader<VehicleImpact>,
    cars: Query<(&CarModel, &VehicleBody, &Health), With<DrivenCar>>,
    mut seed: Local<u32>,
) {
    for hit in impacts.read() {
        let Ok((model, body, health)) = cars.get(hit.entity) else { continue };
        if health.immune > 0.0 || hit.kind == ImpactKind::Ground || hit.speed < SMALL_IMPACT_SPEED * 1.5 {
            continue;
        }
        let count = ((hit.speed / BIG_IMPACT_SPEED) * 6.0).clamp(2.0, 12.0) as u32;
        let chip = model_chip_material(&fx, model.0);
        spawn_chips(&mut commands, &fx, chip, hit.position, body.vel * 0.5, count, hit.entity, &mut seed);
    }
}

fn model_chip_material(fx: &FxAssets, model: u8) -> Handle<StandardMaterial> {
    fx.chip_mats.get(model as usize).cloned().unwrap_or_else(|| fx.chip_mats[0].clone())
}
