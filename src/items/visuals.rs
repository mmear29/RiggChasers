//! Affichage des objets posés ou en vol.

use crate::*;

#[derive(Component)]
pub(crate) struct OilVisual {
    pub(crate) id: u32,
}

#[derive(Component)]
pub(crate) struct RocketVisual {
    pub(crate) id: u32,
}

/// Affiche/retire les flaques d'huile et les roquettes selon la liste
/// synchronisée dans `Net` (simulée par l'hôte, répliquée aux clients).
/// Maillage d'une flaque d'huile qui épouse le sol : un disque découpé en
/// anneaux, chaque sommet posé à la hauteur du terrain sous lui (juste
/// au-dessus, pour ne pas clignoter avec la piste). Coordonnées relatives au
/// centre de la flaque, hauteurs absolues.
pub(crate) fn oil_mesh(terrain: &Terrain, center: Vec2) -> Mesh {
    const RINGS: usize = 6;
    const SEGS: usize = 28;
    let radius = 1.6;
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let height = |dx: f32, dz: f32| terrain.height(center.x + dx, center.y + dz) + 0.035;
    let normal = |dx: f32, dz: f32| {
        let e = 0.2;
        let hx = height(dx + e, dz) - height(dx - e, dz);
        let hz = height(dx, dz + e) - height(dx, dz - e);
        Vec3::new(-hx, 2.0 * e, -hz).normalize()
    };
    positions.push([0.0, height(0.0, 0.0), 0.0]);
    normals.push(normal(0.0, 0.0).to_array());
    for ring in 1..=RINGS {
        let rr = radius * ring as f32 / RINGS as f32;
        for seg in 0..SEGS {
            let a = seg as f32 * TAU / SEGS as f32;
            let (dx, dz) = (rr * a.cos(), rr * a.sin());
            positions.push([dx, height(dx, dz), dz]);
            normals.push(normal(dx, dz).to_array());
        }
    }
    // index d'un sommet : 0 = centre, puis anneau par anneau
    let vid = |ring: usize, seg: usize| (1 + (ring - 1) * SEGS + seg % SEGS) as u32;
    let mut indices: Vec<u32> = Vec::new();
    for seg in 0..SEGS {
        // (a croissant = de +x vers +z : ordre choisi pour une face vers le haut)
        indices.extend_from_slice(&[0, vid(1, seg + 1), vid(1, seg)]);
    }
    for ring in 1..RINGS {
        for seg in 0..SEGS {
            let (a, b) = (vid(ring, seg), vid(ring, seg + 1));
            let (c, d) = (vid(ring + 1, seg), vid(ring + 1, seg + 1));
            indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_indices(Indices::U32(indices))
}

pub(crate) fn sync_item_visuals(
    mut commands: Commands,
    net: Res<Net>,
    ground: Res<Ground>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut oil_q: Query<(Entity, &OilVisual, &mut Transform), Without<RocketVisual>>,
    mut rocket_q: Query<(Entity, &RocketVisual, &mut Transform), Without<OilVisual>>,
) {
    let mut seen_oil: HashSet<u32> = HashSet::new();
    for (entity, ov, mut tf) in &mut oil_q {
        match net.oil.iter().find(|o| o.id == ov.id) {
            Some(o) => {
                seen_oil.insert(ov.id);
                tf.translation = Vec3::new(o.pos.x, 0.0, o.pos.y);
            }
            None => commands.entity(entity).despawn_recursive(),
        }
    }
    for o in net.oil.iter().filter(|o| !seen_oil.contains(&o.id)) {
        commands.spawn((
            Mesh3d(meshes.add(oil_mesh(&ground.terrain, o.pos))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.04, 0.04, 0.05),
                perceptual_roughness: 0.15, // brillant, comme de l'huile
                ..default()
            })),
            Transform::from_xyz(o.pos.x, 0.0, o.pos.y),
            OilVisual { id: o.id },
        ));
    }

    let mut seen_rocket: HashSet<u32> = HashSet::new();
    for (entity, rv, mut tf) in &mut rocket_q {
        match net.rockets.iter().find(|r| r.id == rv.id) {
            Some(r) => {
                seen_rocket.insert(rv.id);
                tf.translation = Vec3::new(r.pos.x, 0.6, r.pos.y);
            }
            None => commands.entity(entity).despawn_recursive(),
        }
    }
    for r in net.rockets.iter().filter(|r| !seen_rocket.contains(&r.id)) {
        commands.spawn((
            Mesh3d(meshes.add(Sphere::new(0.35))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.9, 0.2, 0.1),
                emissive: LinearRgba::rgb(1.6, 0.35, 0.1),
                ..default()
            })),
            Transform::from_xyz(r.pos.x, 0.6, r.pos.y),
            RocketVisual { id: r.id },
        ));
    }
}
