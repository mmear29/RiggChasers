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
    (mut planets, mut images): (ResMut<Assets<crate::sphere::ground::SphereMaterial>>, ResMut<Assets<Image>>),
) {
    // Le monde n'existe que pendant une partie : construit au lancement
    // (partie, essai depuis l'éditeur), retiré en revenant aux menus
    // Le bac à sable, lui, reste en place le temps du Garage
    if crate::sandbox::sandbox_kept(screen.get()) {
        return;
    }
    if !in_match(screen.get(), &ret) {
        if *applied != 0 {
            *applied = 0;
            for e in &old {
                commands.entity(e).despawn_recursive();
            }
            crate::sphere::set_frame(None);
            info!("Circuit retiré (retour aux menus)");
        }
        return;
    }
    // (départ d'une course demandé dans le menu : son circuit attend l'écran
    // de chargement)
    if *applied == active.version || !racing(screen.get(), &ret) && !active.data.sandbox {
        return;
    }
    *applied = active.version;
    // (planète : le repère du jeu est posé au pôle nord)
    crate::sphere::set_frame(active.data.planet.then(|| crate::sphere::start_frame(SPHERE_RADIUS.get())));
    let lay = Arc::new(TrackLayout::build(&active.data));
    set_layout(lay.clone());
    // (le décor donne la couleur du sol)
    refresh_theme();
    // (les PNJ s'en serviront : mieux vaut maintenant qu'en pleine course)
    lay.net();
    for e in &old {
        commands.entity(e).despawn_recursive();
    }
    ground.terrain = Terrain::new(lay.clone());
    if let Some(obs) = ground.obstacles.get_mut(0) {
        *obs = build_truck_obstacle(lay.truck_u, lay.truck_height(lay.truck_u), 0.0, [RAMP_REST_ANGLE.get(); 2]);
    }
    if active.data.sandbox {
        park_truck_away(&mut ground);
    }
    // le camion reste le premier obstacle ; les stations, les tremplins et
    // les objets importés viennent après
    ground.obstacles.truncate(1);
    ground.obstacles.extend(all_station_obstacles(&lay));
    ground.obstacles.extend(all_tremplin_obstacles(&lay));
    ground.obstacles.extend(all_solid_obstacles(&lay));
    if lay.open {
        ground.terrain.ruts.clear();
        crate::sphere::ground::spawn(&mut commands, &mut meshes, &mut planets, &mut images, &graphics);
        return;
    }
    spawn_circuit_world(&mut commands, &ground.terrain, &mut meshes, &mut materials, &asset_server, &graphics, &surface.material);
    // Boosters (collés au sol : après tout ce sur quoi on roule)
    spawn_boost_pads(&mut commands, &ground, &mut meshes, &mut pad_materials, &graphics);
    info!("Circuit « {} » : {:.0} m, {:.0} m de large", active.data.name, lay.length, lay.half_w * 2.0);
}

/// Bac à sable : le camion garde sa place dans la liste, mais loin de tout
pub(crate) fn park_truck_away(ground: &mut Ground) {
    if let Some(obs) = ground.obstacles.get_mut(0) {
        let away = Vec2::splat(9000.0);
        obs.anchor += away;
        obs.pivot += away;
        obs.base_y = -400.0;
        obs.lin_vel = Vec2::ZERO;
        obs.angular_velocity = 0.0;
        obs.segments.clear();
    }
}

/// Hauteur de l'herbe autour de la piste : au pied des murs elle suit le
/// bord de la piste (bosses, creux), puis rejoint le niveau général. Sur la
/// piste (où elle n'est pas dessinée), c'est bien en dessous.
pub(crate) fn outside_height(lay: &TrackLayout, p: Vec2) -> f32 {
    const LEVEL: f32 = -0.1;
    // retouché au pinceau : même idée, avec le bord de la piste peinte
    if let Some(mask) = lay.mask.as_ref().filter(|m| m.touched(p)) {
        let sd = mask.sd(p);
        let (u, r) = lay.uv(p);
        let h = lay.base_height(u, r);
        if sd < 0.25 {
            return h - 1.5;
        }
        let edge_h = h - 0.05;
        let t = ((sd - 0.6).max(0.0) / 10.0).clamp(0.0, 1.0);
        let s = t * t * (3.0 - 2.0 * t);
        return edge_h + (LEVEL - edge_h) * s;
    }
    let (u, r) = lay.uv(p);
    let (inner, outer) = (lay.inner_r(), lay.outer_r());
    if r > inner - 0.25 && r < outer + 0.25 {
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
    // Piste : un vrai maillage continu, construit depuis la grille de hauteurs
    // du terrain (bosses, creux, irrégularités), coloré par zone via la
    // couleur de chaque sommet (la ligne de départ y est peinte aussi).
    for c in 0..terrain.chunks {
        commands.spawn((
            Mesh3d(meshes.add(build_chunk_mesh(terrain, c))),
            MeshMaterial3d(ground_material.clone()),
            Transform::default(),
            TerrainChunk(c),
            CircuitEntity,
        ));
    }

    // (l'herbe, ou le sol du décor : voir `scenery`)

    // Murets rouge et blanc, sur tous les bords
    spawn_walls(commands, &lay, meshes, materials, g);

    // Piste retouchée au pinceau : le sol de la piste ajoutée
    if let Some(mask) = lay.mask.clone() {
        if terrain.side.on {
            crate::world::side_ruts::spawn_side_ground(commands, terrain, &mask, meshes, ground_material);
        } else if let Some(m) = added_track_mesh(terrain, &mask) {
            commands.spawn((Mesh3d(meshes.add(g.static_mesh(m))), MeshMaterial3d(ground_material.clone()), Transform::default(), CircuitEntity));
        }
    }

    // Parois de terre entre la piste, qui se creuse, et la piste ajoutée
    crate::world::seam::spawn_seams(commands, terrain, meshes, materials);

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
        // un arbre ne pousse jamais sur la piste (après un changement de
        // forme...), ni sur la lune
        if o.model == PROP_TREE && (tree_on_track(lay, p) || !trees_grow(lay, p)) {
            continue;
        }
        let y = prop_height(lay, p) + o.pos[1];
        let rot = Quat::from_euler(EulerRot::YXZ, o.rot[1].to_radians(), o.rot[0].to_radians(), o.rot[2].to_radians());
        spawn_prop(commands, asset_server, &trees, &o.model, Vec3::new(p.x, y, p.y), rot, o.scale);
        if !o.solids.is_empty() && o.model != PROP_TREE {
            commands.spawn((Awaited { scene: asset_server.load(prop_scene(&o.model)), object: o.clone() }, PropEntity, CircuitEntity));
        }
    }
    for (k, stroke) in data.props.painted.iter().enumerate() {
        for (p, yaw, scale) in scatter_points(lay, stroke, k as u32) {
            if stroke.prop == PROP_TREE && !trees_grow(lay, p) {
                continue;
            }
            let y = prop_height(lay, p);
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

/// Un arbre à cet endroit serait sur la piste (ou collé à un mur)
pub(crate) fn tree_on_track(lay: &TrackLayout, p: Vec2) -> bool {
    if lay.mask.as_ref().is_some_and(|m| m.touched(p)) {
        return lay.edge_distance(p) < 2.5;
    }
    let r = lay.uv(p).1;
    r > lay.inner_r() - 2.5 && r < lay.outer_r() + 2.5
}

/// Le décor laisse-t-il pousser un arbre ici ? (jamais sans herbe, ni sur le
/// boulevard et les immeubles de la ville, ni sur les rails et le village de
/// la vallée)
fn trees_grow(lay: &TrackLayout, p: Vec2) -> bool {
    let within = |m: f32| p.cmpgt(lay.bounds.0 - m).all() && p.cmplt(lay.bounds.1 + m).all();
    match theme() {
        Theme::City => within(21.0),
        Theme::Meadow => within(crate::world::scenery::meadow::TREES_REACH),
        t => !t.no_green(),
    }
}

/// Tous les arbres que l'auteur du circuit a posés ou peints
pub(crate) fn planted_trees(lay: &TrackLayout) -> Vec<Vec2> {
    let props = &lay.data.props;
    let alone = props.objects.iter().filter(|o| o.model == PROP_TREE).map(|o| Vec2::new(o.pos[0], o.pos[2]));
    let painted = props.painted.iter().enumerate().filter(|(_, s)| s.prop == PROP_TREE).flat_map(|(k, s)| scatter_points(lay, s, k as u32)).map(|t| t.0);
    alone.chain(painted).collect()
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

/// Hauteur du pied d'un objet posé en `p`
pub(crate) fn prop_height(lay: &TrackLayout, p: Vec2) -> f32 {
    ground_height(theme(), lay, p).max(prop_floor(lay, p))
}

/// Le chemin de la scène d'un modèle importé
fn prop_scene(model: &str) -> bevy::asset::AssetPath<'static> {
    if model.to_lowercase().ends_with(".obj") {
        model.to_string().into()
    } else {
        GltfAssetLabel::Scene(0).from_asset(model.to_string())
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
    commands.spawn((SceneRoot(asset_server.load(prop_scene(model))), tf, PropEntity, CircuitEntity));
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
    // (asphalte, terre ; boue, usure : la matière du sol)
    let mut soils: Vec<[f32; 2]> = Vec::new();
    let mut wears: Vec<[f32; 2]> = Vec::new();
    let mut index: std::collections::HashMap<(usize, usize), u32> = std::collections::HashMap::new();
    let mut vertex = |i: usize, j: usize, positions: &mut Vec<[f32; 3]>, colors: &mut Vec<[f32; 4]>| -> u32 {
        *index.entry((i, j)).or_insert_with(|| {
            let p = lo + Vec2::new(i as f32, j as f32) * STEP;
            // (le bord suit celui de la piste, là où descend la paroi)
            let p = if SEAM_WALL.get() { crate::world::seam::snap_to_edge(&terrain.layout, p) } else { p };
            let below = if mask.added(p) { 0.0 } else { 0.02 };
            positions.push([p.x, terrain.height(p.x, p.y) - below, p.y]);
            let n = (p.x * 3.1).sin() * (p.y * 2.3).cos() * 0.03;
            // (juste au bord, la case voisine est vide : elle prend le sol de la piste)
            let (u, r) = terrain.layout.uv(p);
            let w = terrain.layout.soil_mix_xy(p, u, r);
            let w = if mask.added(p) || mask.colored() { w } else { [0.0, 1.0, 0.0] };
            // (le chemin de terre du camion, s'il passe par ici)
            let trail = if w[0] > 0.0 && terrain.layout.truck_path.is_some() { dirt_trail(terrain.layout.truck_off(p), u) } else { 0.0 };
            let c = (pal[0].lerp(pal[1], trail) * w[0] + pal[2] * w[1] + pal[3] * w[2]) * (0.96 + n);
            soils.push([w[1], w[0] * trail]);
            wears.push([w[2], 0.0]);
            colors.push([c.x, c.y, c.z, 1.0]);
            (positions.len() - 1) as u32
        })
    };
    for j in 0..nz {
        for i in 0..nx {
            let corners = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let any = corners.iter().any(|(a, b)| crate::world::seam::on_added(&terrain.layout, mask, lo + Vec2::new(*a as f32, *b as f32) * STEP));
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
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, soils)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, wears)
        .with_inserted_indices(Indices::U32(indices));
    mesh.compute_smooth_normals();
    Some(mesh)
}
