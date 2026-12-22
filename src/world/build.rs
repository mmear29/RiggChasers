//! Construction du monde d'un circuit : piste (terrain déformable), murs,
//! herbe autour, décor, arbres et objets. Tout est reconstruit quand on
//! change de circuit (rien de la scène n'est sauvegardé : seulement les
//! données du circuit, voir `layout.rs`).

use crate::*;
use std::sync::Arc;

/// Tout ce qui appartient au circuit en cours (retiré quand on en change)
#[derive(Component)]
pub(crate) struct CircuitEntity;

/// Le circuit sur lequel on joue
#[derive(Resource)]
pub(crate) struct ActiveCircuit {
    /// Identifiant (nom du fichier sans .json, ou "base")
    pub(crate) id: String,
    pub(crate) data: CircuitData,
    /// Change à chaque nouveau circuit chargé : le monde est alors reconstruit
    pub(crate) version: u64,
}

impl Default for ActiveCircuit {
    fn default() -> Self {
        ActiveCircuit { id: BASE_CIRCUIT_ID.into(), data: CircuitData::base(), version: 1 }
    }
}

impl ActiveCircuit {
    /// Joue sur ce circuit (le monde sera reconstruit si besoin)
    pub(crate) fn set(&mut self, id: &str, data: CircuitData) {
        if self.id != id || self.data != data {
            self.id = id.to_string();
            self.data = data;
            self.version += 1;
        }
    }
}

/// Matériaux et maillages partagés du décor
struct WorldMats {
    grass: Handle<StandardMaterial>,
    terrain: Handle<GroundMaterial>,
    red: Handle<StandardMaterial>,
    white: Handle<StandardMaterial>,
}

/// Change de circuit : nouveau tracé, nouveau terrain, et toute la scène du
/// circuit reconstruite. Tourne avant tout le reste de l'image (et avant que
/// les PNJ prennent place sur la grille).
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_circuit(
    mut commands: Commands,
    active: Res<ActiveCircuit>,
    mut applied: Local<u64>,
    mut ground: ResMut<Ground>,
    old: Query<Entity, With<CircuitEntity>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
    (screen, ret, graphics, surface): (Res<State<AppState>>, Res<SettingsReturn>, Res<Graphics>, Res<GroundSurface>),
    mut pad_materials: ResMut<Assets<BoostPadMaterial>>,
) {
    // Le monde n'existe que pendant une partie : construit au lancement
    // (partie, essai depuis l'éditeur), retiré en revenant aux menus
    if !in_match(screen.get(), &ret) {
        if *applied != 0 {
            *applied = 0;
            for e in &old {
                commands.entity(e).despawn_recursive();
            }
            info!("Circuit retiré (retour aux menus)");
        }
        return;
    }
    if *applied == active.version {
        return;
    }
    *applied = active.version;
    let lay = Arc::new(TrackLayout::build(&active.data));
    set_layout(lay.clone());
    for e in &old {
        commands.entity(e).despawn_recursive();
    }
    ground.terrain = Terrain::new(lay.clone());
    if let Some(obs) = ground.obstacles.get_mut(0) {
        *obs = build_truck_obstacle(lay.truck_u, track_height(lay.truck_u), 0.0, [RAMP_REST_ANGLE.get(); 2]);
    }
    // le camion reste le premier obstacle ; les stations et les
    // tremplins viennent après
    ground.obstacles.truncate(1);
    ground.obstacles.extend(all_station_obstacles(&lay));
    ground.obstacles.extend(all_tremplin_obstacles(&lay));
    spawn_circuit_world(&mut commands, &ground.terrain, &mut meshes, &mut materials, &asset_server, &graphics, &surface.material);
    // Boosters (collés au sol : après tout ce sur quoi on roule)
    spawn_boost_pads(&mut commands, &ground, &mut meshes, &mut pad_materials, &graphics);
    info!("Circuit « {} » : {:.0} m, {:.0} m de large", active.data.name, lay.length, lay.half_w * 2.0);
}

/// Hauteur de l'herbe autour de la piste : au pied des murs elle suit le
/// bord de la piste (bosses, creux), puis rejoint le niveau général. Sous la
/// piste, elle passe bien en dessous (elle ne doit jamais la traverser).
pub(crate) fn outside_height(lay: &TrackLayout, p: Vec2) -> f32 {
    const LEVEL: f32 = -0.1;
    // retouché au pinceau : même idée, avec le bord de la piste peinte
    if let Some(mask) = lay.mask.as_ref().filter(|m| m.touched(p)) {
        let sd = mask.sd(p);
        let (u, r) = lay.uv(p);
        let h = lay.base_height(u, r);
        if sd < 0.55 {
            return h - 1.5;
        }
        let edge_h = h - 0.05;
        let t = ((sd - 0.6).max(0.0) / 10.0).clamp(0.0, 1.0);
        let s = t * t * (3.0 - 2.0 * t);
        return edge_h + (LEVEL - edge_h) * s;
    }
    let (u, r) = lay.uv(p);
    let (inner, outer) = (lay.inner_r(), lay.outer_r());
    if r > inner - 0.55 && r < outer + 0.55 {
        return lay.base_height(u, r.clamp(inner, outer)) - 1.5;
    }
    let edge_r = r.clamp(inner, outer);
    let edge_h = lay.base_height(u, edge_r) - 0.05;
    let d = ((r - edge_r).abs() - 0.6).max(0.0);
    let t = (d / 10.0).clamp(0.0, 1.0);
    let s = t * t * (3.0 - 2.0 * t);
    edge_h + (LEVEL - edge_h) * s
}

pub(crate) fn spawn_circuit_world(
    commands: &mut Commands,
    terrain: &Terrain,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    asset_server: &AssetServer,
    g: &Graphics,
    ground_material: &Handle<GroundMaterial>,
) {
    let lay = terrain.layout.clone();
    let mats = WorldMats {
        // (mate : sous un soleil rasant, elle brillait comme de l'eau)
        grass: materials.add(StandardMaterial { base_color: OUTER_GRASS_COLOR.col(), perceptual_roughness: 0.95, reflectance: 0.1, ..default() }),
        terrain: ground_material.clone(),
        red: materials.add(WALL_RED_COLOR.col()),
        white: materials.add(WALL_WHITE_COLOR.col()),
    };

    // Piste : un vrai maillage continu, construit depuis la grille de hauteurs
    // du terrain (bosses, creux, irrégularités), coloré par zone via la
    // couleur de chaque sommet (la ligne de départ y est peinte aussi).
    for c in 0..terrain.chunks {
        commands.spawn((
            Mesh3d(meshes.add(build_chunk_mesh(terrain, c))),
            MeshMaterial3d(mats.terrain.clone()),
            Transform::default(),
            TerrainChunk(c),
            CircuitEntity,
        ));
    }

    // Herbe autour de la piste (jamais par-dessus)
    spawn_grass_around(commands, &lay, meshes, &mats, g);

    // Murs/vibreurs rouge et blanc des deux côtés, suivant eux aussi le relief.
    // Là où la piste se chevauche (virage plus serré que la demi-largeur), le
    // mur intérieur passerait en travers de l'autre partie de la piste : ces
    // morceaux sont retirés (`edge_runs`).
    let mesh = meshes.add(g.static_mesh(Cuboid::new(0.6, 0.8, 1.0).into()));
    for (side, offset) in [(-1.0_f32, -0.3_f32), (1.0, 0.3)] {
        let r = lay.mid_r + side * lay.half_w + offset;
        let steps = ((lay.length / 0.5) as usize).clamp(400, 20000);
        let mut colour = 0usize;
        for run in lay.edge_runs(0.0, TAU, r, steps) {
            for (a, p0, p1) in split_run(&run, 3.3) {
                let mid = (p0 + p1) * 0.5;
                // retouché au pinceau : ce sont les murs de la piste peinte
                if lay.mask.as_ref().is_some_and(|m| m.touched(mid)) {
                    colour += 1;
                    continue;
                }
                let dir = p1 - p0;
                let len = dir.length() * 1.02 + 0.05;
                let h = lay.base_height(a, lay.mid_r + side * lay.half_w);
                let yaw = (-dir.x).atan2(-dir.y);
                commands.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(if colour % 2 == 0 { mats.red.clone() } else { mats.white.clone() }),
                    Transform::from_xyz(mid.x, 0.4 + h, mid.y)
                        .with_rotation(Quat::from_rotation_y(yaw))
                        .with_scale(Vec3::new(1.0, 1.0, len)),
                    CircuitEntity,
                ));
                colour += 1;
            }
        }
    }

    // Piste retouchée au pinceau : ses murs, et le sol de la piste ajoutée
    if let Some(mask) = lay.mask.clone() {
        for line in mask.wall_lines(0.3) {
            let run: Vec<(f32, Vec2)> = line.iter().map(|p| (0.0, *p)).collect();
            let mut colour = 0usize;
            for (_, p0, p1) in split_run(&run, 3.3) {
                let mid = (p0 + p1) * 0.5;
                if !mask.wall_zone(mid) {
                    colour += 1;
                    continue;
                }
                let dir = p1 - p0;
                let len = dir.length() * 1.02 + 0.05;
                let (u, r) = lay.uv(mid);
                let h = lay.base_height(u, r);
                let yaw = (-dir.x).atan2(-dir.y);
                commands.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(if colour % 2 == 0 { mats.red.clone() } else { mats.white.clone() }),
                    Transform::from_xyz(mid.x, 0.4 + h, mid.y).with_rotation(Quat::from_rotation_y(yaw)).with_scale(Vec3::new(1.0, 1.0, len)),
                    CircuitEntity,
                ));
                colour += 1;
            }
        }
        if let Some(m) = added_track_mesh(terrain, &mask) {
            commands.spawn((Mesh3d(meshes.add(g.static_mesh(m))), MeshMaterial3d(mats.terrain.clone()), Transform::default(), CircuitEntity));
        }
    }

    // Stations essence
    spawn_stations(commands, &lay, asset_server);

    // Tremplins
    spawn_tremplins(commands, &lay, meshes, materials, g);

    // Décor posé sur la piste
    spawn_decor(commands, terrain, meshes, materials, g);

    // Arbres et objets
    spawn_props(commands, &lay, meshes, materials, asset_server, g);
}

/// Arbres et objets posés ou peints du circuit (reconstruits seuls quand
/// l'option « arbres simplifiés » change en pleine partie)
#[derive(Component)]
pub(crate) struct PropEntity;

/// Modèles d'arbre partagés par tous les arbres du circuit
enum TreeAssets {
    /// Arbre détaillé : tronc et feuillage séparés (2 objets, ~850 triangles)
    Detailed { trunk: Handle<Mesh>, leaves: Handle<Mesh>, trunk_mat: Handle<StandardMaterial>, leaves_mat: Handle<StandardMaterial> },
    /// Arbre simplifié : un seul objet d'environ 100 triangles
    Simple { mesh: Handle<Mesh>, mat: Handle<StandardMaterial> },
}


/// Arbre simplifié : tronc (6 pans) et boule de feuillage à facettes, en un
/// seul maillage, couleurs portées par les sommets
fn simple_tree_mesh() -> Mesh {
    let part = |mesh: Mesh, at: Vec3, color: Color| -> Mesh {
        let mut m = mesh.with_duplicated_vertices();
        m.compute_flat_normals();
        let n = m.count_vertices();
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![color.to_linear().to_f32_array(); n]);
        m.translated_by(at)
    };
    let mut tree = part(Cylinder::new(0.4, 3.0).mesh().resolution(6).build(), Vec3::new(0.0, 1.5, 0.0), TREE_TRUNK_COLOR.col());
    let leaves = part(Sphere::new(2.0).mesh().ico(1).unwrap_or_else(|_| Sphere::new(2.0).mesh().build()), Vec3::new(0.0, 4.0, 0.0), TREE_LEAVES_COLOR.col());
    tree.merge(&leaves);
    // (pas de coordonnées de texture utiles ni de tangentes)
    tree.remove_attribute(Mesh::ATTRIBUTE_UV_0);
    tree
}

pub(crate) fn spawn_props(
    commands: &mut Commands,
    lay: &TrackLayout,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    asset_server: &AssetServer,
    g: &Graphics,
) {
    let trees = if g.simple_trees {
        TreeAssets::Simple {
            mesh: meshes.add(g.static_mesh(simple_tree_mesh())),
            mat: materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.9, ..default() }),
        }
    } else {
        TreeAssets::Detailed {
            trunk: meshes.add(g.static_mesh(Cylinder::new(0.4, 3.0).into())),
            leaves: meshes.add(g.static_mesh(Sphere::new(2.0).into())),
            trunk_mat: materials.add(TREE_TRUNK_COLOR.col()),
            leaves_mat: materials.add(TREE_LEAVES_COLOR.col()),
        }
    };
    let data = &lay.data;
    for o in &data.props.objects {
        let p = Vec2::new(o.pos[0], o.pos[2]);
        // un arbre ne pousse jamais sur la piste (après un changement de forme...)
        if o.model == PROP_TREE && tree_on_track(lay, p) {
            continue;
        }
        let y = outside_height(lay, p).max(prop_floor(lay, p)) + o.pos[1];
        let rot = Quat::from_euler(EulerRot::YXZ, o.rot[1].to_radians(), o.rot[0].to_radians(), o.rot[2].to_radians());
        spawn_prop(commands, asset_server, &trees, &o.model, Vec3::new(p.x, y, p.y), rot, o.scale);
    }
    for (k, stroke) in data.props.painted.iter().enumerate() {
        for (p, yaw, scale) in scatter_points(lay, stroke, k as u32) {
            let y = outside_height(lay, p).max(prop_floor(lay, p));
            spawn_prop(commands, asset_server, &trees, &stroke.prop, Vec3::new(p.x, y, p.y), Quat::from_rotation_y(yaw), scale);
        }
    }
}

/// Option « arbres simplifiés » changée en pleine partie : seuls les arbres
/// et objets sont reconstruits (la piste, ses ornières et le reste restent)
pub(crate) fn rebuild_props(
    mut commands: Commands,
    g: Res<Graphics>,
    mut last: Local<Option<bool>>,
    props: Query<Entity, With<PropEntity>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
) {
    let was = last.replace(g.simple_trees);
    if was.is_none() || was == Some(g.simple_trees) || props.is_empty() {
        return;
    }
    for e in &props {
        commands.entity(e).despawn_recursive();
    }
    spawn_props(&mut commands, &layout(), &mut meshes, &mut materials, &asset_server, &g);
}

/// Coupe un morceau de bord (u, point) en segments d'environ `seg` mètres,
/// de même longueur : (u du milieu, début, fin)
fn split_run(run: &[(f32, Vec2)], seg: f32) -> Vec<(f32, Vec2, Vec2)> {
    let total: f32 = run.windows(2).map(|w| w[0].1.distance(w[1].1)).sum();
    if total < 0.05 {
        return Vec::new();
    }
    let mut count = ((total / seg).round() as usize).max(1);
    // tour complet : un nombre pair de segments pour que rouge et blanc alternent partout
    if count % 2 == 1 && run[0].1.distance(run[run.len() - 1].1) < 0.01 {
        count += 1;
    }
    let step = total / count as f32;
    // point (et u) à la distance `d` le long du morceau
    let at = |d: f32| -> (f32, Vec2) {
        let mut acc = 0.0;
        for w in run.windows(2) {
            let l = w[0].1.distance(w[1].1);
            if acc + l >= d && l > 0.0 {
                let t = (d - acc) / l;
                return (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1.lerp(w[1].1, t));
            }
            acc += l;
        }
        let last = run[run.len() - 1];
        (last.0, last.1)
    };
    (0..count)
        .map(|i| {
            let (_, p0) = at(i as f32 * step);
            let (_, p1) = at((i + 1) as f32 * step);
            let (um, _) = at((i as f32 + 0.5) * step);
            (um, p0, p1)
        })
        .collect()
}

/// Un arbre à cet endroit serait sur la piste (ou collé à un mur)
pub(crate) fn tree_on_track(lay: &TrackLayout, p: Vec2) -> bool {
    if lay.mask.as_ref().is_some_and(|m| m.touched(p)) {
        return lay.edge_distance(p) < 2.5;
    }
    let r = lay.uv(p).1;
    r > lay.inner_r() - 2.5 && r < lay.outer_r() + 2.5
}

/// Sur la piste elle-même, un objet se pose sur le sol de la piste
pub(crate) fn prop_floor(lay: &TrackLayout, p: Vec2) -> f32 {
    let (u, r) = lay.uv(p);
    if r > lay.inner_r() - 0.6 && r < lay.outer_r() + 0.6 {
        lay.base_height(u, r.clamp(lay.inner_r(), lay.outer_r()))
    } else {
        f32::MIN
    }
}

/// Points où poser les props d'une zone peinte (toujours les mêmes pour un
/// même circuit), hors de la piste : (position, rotation, échelle)
pub(crate) fn scatter_points(lay: &TrackLayout, stroke: &PaintStroke, salt: u32) -> Vec<(Vec2, f32, f32)> {
    let area = PI * stroke.radius * stroke.radius;
    let count = ((stroke.density.max(0.0) * area / 100.0).round() as usize).min(400);
    let mut seed = (stroke.x.to_bits() ^ stroke.z.to_bits().rotate_left(11) ^ salt.wrapping_mul(0x9E37_79B9)) | 1;
    let mut rnd = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed >> 8) as f32 / (1u32 << 24) as f32
    };
    let center = Vec2::new(stroke.x, stroke.z);
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let a = rnd() * TAU;
        let d = rnd().sqrt() * stroke.radius;
        let p = center + Vec2::new(a.cos(), a.sin()) * d;
        let yaw = rnd() * TAU;
        let scale = 0.8 + rnd() * 0.45;
        // jamais sur la piste ni collé aux murs
        if tree_on_track(lay, p) {
            continue;
        }
        out.push((p, yaw, scale));
    }
    out
}

fn spawn_prop(commands: &mut Commands, asset_server: &AssetServer, trees: &TreeAssets, model: &str, at: Vec3, rot: Quat, scale: f32) {
    let tf = Transform::from_translation(at).with_rotation(rot).with_scale(Vec3::splat(scale));
    if model == PROP_TREE {
        match trees {
            TreeAssets::Simple { mesh, mat } => {
                commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), tf, FarCull(&VIEW_DIST_TREE), PropEntity, CircuitEntity));
            }
            TreeAssets::Detailed { trunk, leaves, trunk_mat, leaves_mat } => {
                commands.spawn((tf, Visibility::default(), PropEntity, CircuitEntity)).with_children(|p| {
                    p.spawn((Mesh3d(trunk.clone()), MeshMaterial3d(trunk_mat.clone()), Transform::from_xyz(0.0, 1.5, 0.0), FarCull(&VIEW_DIST_TREE)));
                    p.spawn((Mesh3d(leaves.clone()), MeshMaterial3d(leaves_mat.clone()), Transform::from_xyz(0.0, 4.0, 0.0), FarCull(&VIEW_DIST_TREE)));
                });
            }
        }
        return;
    }
    let scene: Handle<Scene> = if model.to_lowercase().ends_with(".obj") {
        asset_server.load(model.to_string())
    } else {
        asset_server.load(GltfAssetLabel::Scene(0).from_asset(model.to_string()))
    };
    commands.spawn((SceneRoot(scene), tf, PropEntity, CircuitEntity));
}

/// Le sol de la piste ajoutée au pinceau (asphalte), une case tous les 50 cm.
/// Il déborde un peu sur le ruban (juste en dessous) pour ne laisser aucun jour.
fn added_track_mesh(terrain: &Terrain, mask: &PaintMask) -> Option<Mesh> {
    const STEP: f32 = 0.5;
    let (lo, hi) = mask.bounds();
    let nx = ((hi.x - lo.x) / STEP) as usize;
    let nz = ((hi.y - lo.y) / STEP) as usize;
    let pal = ground_palette();
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut index: std::collections::HashMap<(usize, usize), u32> = std::collections::HashMap::new();
    let mut vertex = |i: usize, j: usize, positions: &mut Vec<[f32; 3]>, colors: &mut Vec<[f32; 4]>| -> u32 {
        *index.entry((i, j)).or_insert_with(|| {
            let p = lo + Vec2::new(i as f32, j as f32) * STEP;
            let below = if mask.added(p) { 0.0 } else { 0.02 };
            positions.push([p.x, terrain.height(p.x, p.y) - below, p.y]);
            let n = (p.x * 3.1).sin() * (p.y * 2.3).cos() * 0.03;
            let c = pal[2] * (0.96 + n);
            colors.push([c.x, c.y, c.z, 1.0]);
            (positions.len() - 1) as u32
        })
    };
    for j in 0..nz {
        for i in 0..nx {
            let corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let any = corners.iter().any(|(a, b)| mask.added(lo + Vec2::new(*a as f32, *b as f32) * STEP));
            if !any {
                continue;
            }
            let v = corners.map(|(a, b)| vertex(a, b, &mut positions, &mut colors));
            indices.extend_from_slice(&[v[0], v[3], v[1], v[1], v[3], v[2]]);
        }
    }
    if indices.is_empty() {
        return None;
    }
    let n = positions.len();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        // (tout en asphalte, sans usure)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[1.0_f32, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0.0_f32, 0.0]; n])
        .with_inserted_indices(Indices::U32(indices));
    mesh.compute_smooth_normals();
    Some(mesh)
}

/// L'herbe autour de la piste : une grille fine autour du circuit (qui épouse
/// le pied des murs et passe sous la piste), et un grand cadre plat au-delà
fn spawn_grass_around(commands: &mut Commands, lay: &TrackLayout, meshes: &mut Assets<Mesh>, mats: &WorldMats, g: &Graphics) {
    const CELL: f32 = 2.0;
    const NEAR: f32 = 24.0;
    const FAR: f32 = 260.0;
    let lo = lay.bounds.0 - Vec2::splat(NEAR);
    let hi = lay.bounds.1 + Vec2::splat(NEAR);
    let nx = ((hi.x - lo.x) / CELL).ceil() as usize + 1;
    let nz = ((hi.y - lo.y) / CELL).ceil() as usize + 1;
    let mut pos = Vec::with_capacity(nx * nz);
    for j in 0..nz {
        for i in 0..nx {
            let p = lo + Vec2::new(i as f32, j as f32) * CELL;
            // (le bord de la grille est au niveau général : raccord avec le cadre)
            let border = i == 0 || j == 0 || i == nx - 1 || j == nz - 1;
            let h = if border { -0.1 } else { outside_height(lay, p) };
            pos.push([p.x, h, p.y]);
        }
    }
    let mut idx = Vec::with_capacity((nx - 1) * (nz - 1) * 6);
    for j in 0..nz - 1 {
        for i in 0..nx - 1 {
            let a = (j * nx + i) as u32;
            let b = a + 1;
            let c = a + nx as u32;
            let d = c + 1;
            idx.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_indices(Indices::U32(idx));
    mesh.compute_smooth_normals();
    commands.spawn((Mesh3d(meshes.add(g.static_mesh(mesh))), MeshMaterial3d(mats.grass.clone()), Transform::default(), CircuitEntity));
    // grand cadre plat tout autour (4 bandes)
    let y = -0.1;
    let quads = [
        (Vec2::new(lo.x - FAR, lo.y - FAR), Vec2::new(hi.x + FAR, lo.y)),
        (Vec2::new(lo.x - FAR, hi.y), Vec2::new(hi.x + FAR, hi.y + FAR)),
        (Vec2::new(lo.x - FAR, lo.y), Vec2::new(lo.x, hi.y)),
        (Vec2::new(hi.x, lo.y), Vec2::new(hi.x + FAR, hi.y)),
    ];
    for (a, b) in quads {
        let size = b - a;
        let c = (a + b) * 0.5;
        commands.spawn((
            Mesh3d(meshes.add(g.static_mesh(Plane3d::default().mesh().size(size.x, size.y).build()))),
            MeshMaterial3d(mats.grass.clone()),
            Transform::from_xyz(c.x, y, c.y),
            CircuitEntity,
        ));
    }
}
