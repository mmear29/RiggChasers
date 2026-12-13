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
    terrain: Handle<StandardMaterial>,
    red: Handle<StandardMaterial>,
    white: Handle<StandardMaterial>,
    trunk: Handle<StandardMaterial>,
    leaves: Handle<StandardMaterial>,
    trunk_mesh: Handle<Mesh>,
    leaves_mesh: Handle<Mesh>,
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
) {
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
        *obs = build_truck_obstacle(lay.truck_u, track_height(lay.truck_u), 0.0, [RAMP_REST_ANGLE; 2]);
    }
    spawn_circuit_world(&mut commands, &ground.terrain, &mut meshes, &mut materials, &asset_server);
    info!("Circuit « {} » : {:.0} m, {:.0} m de large", active.data.name, lay.length, lay.half_w * 2.0);
}

/// Hauteur de l'herbe autour de la piste : au pied des murs elle suit le
/// bord de la piste (bosses, creux), puis rejoint le niveau général. Sous la
/// piste, elle passe bien en dessous (elle ne doit jamais la traverser).
pub(crate) fn outside_height(lay: &TrackLayout, p: Vec2) -> f32 {
    const LEVEL: f32 = -0.1;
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
) {
    let lay = terrain.layout.clone();
    let mats = WorldMats {
        grass: materials.add(Color::srgb(0.25, 0.55, 0.25)),
        terrain: materials.add(StandardMaterial {
            base_color: Color::WHITE, // la couleur vient des sommets
            perceptual_roughness: 0.95,
            ..default()
        }),
        red: materials.add(Color::srgb(0.85, 0.1, 0.1)),
        white: materials.add(Color::srgb(0.9, 0.9, 0.9)),
        trunk: materials.add(Color::srgb(0.4, 0.25, 0.1)),
        leaves: materials.add(Color::srgb(0.1, 0.4, 0.15)),
        trunk_mesh: meshes.add(Cylinder::new(0.4, 3.0)),
        leaves_mesh: meshes.add(Sphere::new(2.0)),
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
    spawn_grass_around(commands, &lay, meshes, &mats);

    // Murs/vibreurs rouge et blanc des deux côtés, suivant eux aussi le relief
    for (side, offset) in [(-1.0_f32, -0.3_f32), (1.0, 0.3)] {
        let r = lay.mid_r + side * lay.half_w + offset;
        // longueur de ce bord (plus court à l'intérieur des virages)
        let probe = 400;
        let mut edge_len = 0.0;
        for k in 0..probe {
            let a = k as f32 / probe as f32 * TAU;
            let b = (k + 1) as f32 / probe as f32 * TAU;
            edge_len += lay.point(a, r).distance(lay.point(b, r));
        }
        let segments = (((edge_len / 3.3) / 2.0).round() as usize * 2).max(16);
        let mesh = meshes.add(Cuboid::new(0.6, 0.8, 1.0));
        for i in 0..segments {
            let a0 = TAU * i as f32 / segments as f32;
            let a1 = TAU * (i + 1) as f32 / segments as f32;
            let p0 = lay.point(a0, r);
            let p1 = lay.point(a1, r);
            let mid = (p0 + p1) * 0.5;
            let dir = p1 - p0;
            let len = dir.length() * 1.02 + 0.05;
            let am = (a0 + a1) * 0.5;
            let h = lay.base_height(am, lay.mid_r + side * lay.half_w);
            let yaw = (-dir.x).atan2(-dir.y);
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(if i % 2 == 0 { mats.red.clone() } else { mats.white.clone() }),
                Transform::from_xyz(mid.x, 0.4 + h, mid.y)
                    .with_rotation(Quat::from_rotation_y(yaw))
                    .with_scale(Vec3::new(1.0, 1.0, len)),
                CircuitEntity,
            ));
        }
    }

    // Décor posé sur la piste
    spawn_decor(commands, terrain, meshes, materials);

    // Arbres et objets
    let data = &lay.data;
    for o in &data.props.objects {
        let p = Vec2::new(o.pos[0], o.pos[2]);
        // un arbre ne pousse jamais sur la piste (après un changement de forme...)
        if o.model == PROP_TREE && tree_on_track(&lay, p) {
            continue;
        }
        let y = outside_height(&lay, p).max(prop_floor(&lay, p)) + o.pos[1];
        let rot = Quat::from_euler(EulerRot::YXZ, o.rot[1].to_radians(), o.rot[0].to_radians(), o.rot[2].to_radians());
        spawn_prop(commands, asset_server, &mats, &o.model, Vec3::new(p.x, y, p.y), rot, o.scale);
    }
    for (k, stroke) in data.props.painted.iter().enumerate() {
        for (p, yaw, scale) in scatter_points(&lay, stroke, k as u32) {
            let y = outside_height(&lay, p).max(prop_floor(&lay, p));
            spawn_prop(commands, asset_server, &mats, &stroke.prop, Vec3::new(p.x, y, p.y), Quat::from_rotation_y(yaw), scale);
        }
    }
}

/// Un arbre à cet endroit serait sur la piste (ou collé à un mur)
pub(crate) fn tree_on_track(lay: &TrackLayout, p: Vec2) -> bool {
    let r = lay.uv(p).1;
    r > lay.inner_r() - 2.5 && r < lay.outer_r() + 2.5
}

/// Sur la piste elle-même, un objet se pose sur le sol de la piste
fn prop_floor(lay: &TrackLayout, p: Vec2) -> f32 {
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
        let r = lay.uv(p).1;
        if r > lay.inner_r() - 2.5 && r < lay.outer_r() + 2.5 {
            continue;
        }
        out.push((p, yaw, scale));
    }
    out
}

fn spawn_prop(commands: &mut Commands, asset_server: &AssetServer, mats: &WorldMats, model: &str, at: Vec3, rot: Quat, scale: f32) {
    if model == PROP_TREE {
        commands
            .spawn((Transform::from_translation(at).with_rotation(rot).with_scale(Vec3::splat(scale)), Visibility::default(), CircuitEntity))
            .with_children(|p| {
                p.spawn((Mesh3d(mats.trunk_mesh.clone()), MeshMaterial3d(mats.trunk.clone()), Transform::from_xyz(0.0, 1.5, 0.0)));
                p.spawn((Mesh3d(mats.leaves_mesh.clone()), MeshMaterial3d(mats.leaves.clone()), Transform::from_xyz(0.0, 4.0, 0.0)));
            });
        return;
    }
    let scene: Handle<Scene> = if model.to_lowercase().ends_with(".obj") {
        asset_server.load(model.to_string())
    } else {
        asset_server.load(GltfAssetLabel::Scene(0).from_asset(model.to_string()))
    };
    commands.spawn((
        SceneRoot(scene),
        Transform::from_translation(at).with_rotation(rot).with_scale(Vec3::splat(scale)),
        CircuitEntity,
    ));
}

/// L'herbe autour de la piste : une grille fine autour du circuit (qui épouse
/// le pied des murs et passe sous la piste), et un grand cadre plat au-delà
fn spawn_grass_around(commands: &mut Commands, lay: &TrackLayout, meshes: &mut Assets<Mesh>, mats: &WorldMats) {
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
    commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(mats.grass.clone()), Transform::default(), CircuitEntity));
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
            Mesh3d(meshes.add(Plane3d::default().mesh().size(size.x, size.y))),
            MeshMaterial3d(mats.grass.clone()),
            Transform::from_xyz(c.x, y, c.y),
            CircuitEntity,
        ));
    }
}
