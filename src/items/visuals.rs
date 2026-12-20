//! Affichage des objets posés ou en vol.

use crate::*;

#[derive(Component)]
pub(crate) struct OilVisual {
    pub(crate) id: u32,
}

/// Une roquette en vol (affichage) : son modèle, la distance parcourue (elle
/// tourne sur elle-même en avançant), sa dernière position et celle de sa
/// tuyère (pour semer la fumée tout le long du trajet)
#[derive(Component)]
pub(crate) struct RocketVisual {
    pub(crate) id: u32,
    pub(crate) style: u8,
    dist: f32,
    last: Vec3,
    last_nozzle: Option<Vec3>,
    smoke_left: f32,
}

/// La flamme d'une roquette : elle vacille
#[derive(Component)]
pub(crate) struct RocketFlame;

/// Fine fumée blanche laissée par le propulseur
#[derive(Component)]
pub(crate) struct RocketTrail {
    age: f32,
    drift: Vec3,
}

/// Explosions récentes (position, âge en s), pour faire voler en éclats la
/// roquette qui a explosé là
#[derive(Resource, Default)]
pub(crate) struct RecentBooms(pub(crate) Vec<(Vec2, f32)>);

/// Roquettes qui viennent de disparaître (place, modèle, âge en s) : chez un
/// client, la roquette peut disparaître juste avant ou juste après l'annonce
/// de l'explosion
#[derive(Resource, Default)]
pub(crate) struct VanishedRockets(pub(crate) Vec<(Transform, u8, f32)>);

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
    mut oil_q: Query<(Entity, &OilVisual, &mut Transform), (Without<RocketVisual>, Without<RocketFlame>)>,
    mut rocket_q: Query<(Entity, &mut RocketVisual, &mut Transform), (Without<OilVisual>, Without<RocketFlame>)>,
    mut flames: Query<(&mut Transform, &Parent), (With<RocketFlame>, Without<OilVisual>, Without<RocketVisual>)>,
    time: Res<Time>,
    fx: Res<FxAssets>,
    rocket_models: Res<RocketModels>,
    mut vanished: ResMut<VanishedRockets>,
    mut puff_seed: Local<u32>,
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
    for (entity, mut rv, mut tf) in &mut rocket_q {
        match net.rockets.iter().find(|r| r.id == rv.id) {
            Some(r) => {
                seen_rocket.insert(rv.id);
                let p = Vec3::new(r.pos.x, ground.terrain.height(r.pos.x, r.pos.y) + ROCKET_HOVER.get(), r.pos.y);
                let step = p - rv.last;
                rv.dist += step.length();
                rv.last = p;
                // nez dans le sens du vol (et de la pente), et un tour sur
                // elle-même tous les `ROCKET_ROLL_DISTANCE` mètres
                let dir = if step.length_squared() > 1e-4 {
                    step.normalize()
                } else {
                    Vec3::new(r.dir.x, 0.0, r.dir.y).normalize_or(tf.forward().as_vec3())
                };
                let roll = rv.dist / ROCKET_ROLL_DISTANCE.get() * TAU;
                tf.translation = p;
                tf.rotation = Transform::IDENTITY.looking_to(dir, Vec3::Y).rotation * Quat::from_rotation_z(roll);
                // Fumée : des bouffées régulières tout le long du chemin
                // parcouru par la tuyère depuis l'image précédente
                let Some(model) = rocket_models.models.get(rv.style as usize) else { continue };
                let nozzle = tf.transform_point(model.nozzle);
                if let Some(prev) = rv.last_nozzle {
                    let seg = nozzle - prev;
                    let len = seg.length();
                    let mut at = rv.smoke_left;
                    let mut puffs = 0;
                    while at <= len && puffs < 40 {
                        let t = puff_seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        *puff_seed = t;
                        let wob = Vec3::new(((t >> 8) & 255) as f32 / 255.0 - 0.5, 0.0, ((t >> 16) & 255) as f32 / 255.0 - 0.5) * 0.3;
                        commands.spawn((
                            Mesh3d(fx.smoke_mesh.clone()),
                            MeshMaterial3d(rocket_models.smoke_mat.clone()),
                            Transform::from_translation(prev + seg * (at / len.max(1e-4))).with_scale(Vec3::splat(0.15)),
                            RocketTrail { age: 0.0, drift: Vec3::Y * 0.35 + wob },
                            bevy::pbr::NotShadowCaster,
                        ));
                        at += ROCKET_SMOKE_SPACING.get();
                        puffs += 1;
                    }
                    rv.smoke_left = (at - len).max(0.0);
                }
                rv.last_nozzle = Some(nozzle);
            }
            None => {
                // envolée ou explosée : on retient où elle était, pour ses éclats
                vanished.0.push((*tf, rv.style, 0.0));
                commands.entity(entity).despawn_recursive();
            }
        }
    }
    // la flamme vacille
    let t = time.elapsed_secs();
    for (mut ftf, parent) in &mut flames {
        let k = (parent.index() as f32) * 1.7;
        ftf.scale = Vec3::new(1.0, 1.0, 0.85 + 0.3 * ((t * 41.0 + k).sin() * 0.5 + 0.5) + 0.1 * (t * 67.0 + k).sin());
    }
    for r in net.rockets.iter().filter(|r| !seen_rocket.contains(&r.id)) {
        let style = (r.style as usize).min(rocket_models.models.len().saturating_sub(1));
        let Some(model) = rocket_models.models.get(style) else { continue };
        let p = Vec3::new(r.pos.x, ground.terrain.height(r.pos.x, r.pos.y) + ROCKET_HOVER.get(), r.pos.y);
        let dir = Vec3::new(r.dir.x, 0.0, r.dir.y).normalize_or(Vec3::NEG_Z);
        commands
            .spawn((
                Transform::from_translation(p).looking_to(dir, Vec3::Y),
                Visibility::default(),
                RocketVisual { id: r.id, style: style as u8, dist: 0.0, last: p, last_nozzle: None, smoke_left: 0.0 },
            ))
            .with_children(|c| {
                c.spawn((Mesh3d(model.body.clone()), MeshMaterial3d(rocket_models.body_mat.clone()), Transform::default()));
                c.spawn((
                    Mesh3d(model.flame.clone()),
                    MeshMaterial3d(rocket_models.flame_mat.clone()),
                    Transform::from_translation(model.nozzle),
                    RocketFlame,
                    bevy::pbr::NotShadowCaster,
                ));
            });
    }
}

/// À l'explosion, la roquette vole en éclats : ses voxels sont projetés dans
/// le souffle, retombent sur la piste et disparaissent au bout de
/// `ROCKET_CHIP_LIFETIME` secondes
pub(crate) fn rocket_bursts(
    time: Res<Time>,
    mut commands: Commands,
    mut booms: ResMut<RecentBooms>,
    mut vanished: ResMut<VanishedRockets>,
    rocket_models: Res<RocketModels>,
    fx: Res<FxAssets>,
    mut chip_mats: ResMut<VoxelChipMaterials>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut seed: Local<u32>,
) {
    let dt = time.delta_secs();
    let mut bi = 0;
    while bi < booms.0.len() {
        let b = booms.0[bi].0;
        // la roquette disparue la plus proche de l'explosion
        let near = vanished
            .0
            .iter()
            .enumerate()
            .map(|(k, v)| (k, v.0.translation.xz().distance(b)))
            .filter(|(_, d)| *d < 8.0)
            .min_by(|a, c| a.1.partial_cmp(&c.1).unwrap_or(std::cmp::Ordering::Equal));
        let Some((k, _)) = near else {
            bi += 1;
            continue;
        };
        let (tf, style, _) = vanished.0.swap_remove(k);
        booms.0.swap_remove(bi);
        let Some(model) = rocket_models.models.get(style as usize) else { continue };
        let center = tf.translation;
        let heading = tf.forward().as_vec3();
        // un voxel sur n, pour ne pas dépasser `ROCKET_BURST_CHIPS`
        let n = model.cells.len().div_ceil(ROCKET_BURST_CHIPS.get()).max(1);
        let start = (rand01(&mut seed) * n as f32) as usize;
        // éclats un peu plus gros que les voxels de la roquette
        let scale = ROCKET_VOXEL.get() * ROCKET_CHIP_SIZE.get() / VOXEL_SIZE;
        for &(local, color) in model.cells.iter().skip(start).step_by(n) {
            let p = tf.transform_point(local);
            let out = (p - center).normalize_or(Vec3::Y);
            let vel = (out * (4.0 + rand01(&mut seed) * 7.0)
                + Vec3::Y * (3.0 + rand01(&mut seed) * 5.0)
                + heading * (rand01(&mut seed) * 4.0)
                + Vec3::new(rand01(&mut seed) - 0.5, 0.0, rand01(&mut seed) - 0.5) * 4.0)
                * ROCKET_CHIP_POWER.get();
            commands.spawn((
                Mesh3d(fx.voxel_mesh.clone()),
                MeshMaterial3d(chip_material(&mut chip_mats, &mut materials, color)),
                Transform::from_translation(p).with_rotation(tf.rotation).with_scale(Vec3::splat(scale)),
                Debris {
                    vel,
                    ang_vel: Vec3::new(rand01(&mut seed) - 0.5, rand01(&mut seed) - 0.5, rand01(&mut seed) - 0.5) * 18.0,
                    age: 0.0,
                    half_h: ROCKET_VOXEL.get() * ROCKET_CHIP_SIZE.get() * 0.5,
                    resting: false,
                },
                ShortLived { life: ROCKET_CHIP_LIFETIME.get(), scale },
            ));
        }
    }
    // ce qui n'a pas trouvé sa paire à temps est oublié (roquette envolée au
    // bout de sa durée de vie, explosion de test sans roquette...)
    for b in booms.0.iter_mut() {
        b.1 += dt;
    }
    for v in vanished.0.iter_mut() {
        v.2 += dt;
    }
    booms.0.retain(|b| b.1 < 0.5);
    vanished.0.retain(|v| v.2 < 0.5);
}

/// La fumée du propulseur s'élargit, monte un peu et se dissipe
pub(crate) fn animate_rocket_trails(time: Res<Time>, mut commands: Commands, mut q: Query<(Entity, &mut RocketTrail, &mut Transform)>) {
    let dt = time.delta_secs();
    for (e, mut tr, mut tf) in &mut q {
        tr.age += dt;
        let k = tr.age / ROCKET_SMOKE_LIFE.get();
        if k >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        tf.translation += tr.drift * dt;
        // fine au départ, elle gonfle puis s'amincit en s'effaçant
        let size = 0.15 + 0.5 * k.sqrt();
        tf.scale = Vec3::splat(size * (1.0 - k * k).max(0.05));
    }
}

/// Une mine posée (affichage) : cylindre noir et petit bouton rouge dessus
#[derive(Component)]
pub(crate) struct MineVisual {
    pub(crate) id: u32,
    /// Temps depuis la pose (le bouton clignote et bipe chaque seconde)
    pub(crate) age: f32,
    /// Allumé ce cycle-ci (passage éteint -> allumé : un bip)
    pub(crate) lit: bool,
}

/// Le bouton rouge d'une mine (il clignote)
#[derive(Component)]
pub(crate) struct MineButton;

/// Affiche / retire les mines selon la liste synchronisée dans `Net`, posées
/// sur le sol (qui peut se creuser sous elles)
pub(crate) fn sync_mine_visuals(
    mut commands: Commands,
    net: Res<Net>,
    ground: Res<Ground>,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shown: Query<(Entity, &mut MineVisual, &mut Transform, &Children)>,
    mut buttons: Query<&mut MeshMaterial3d<StandardMaterial>, With<MineButton>>,
    mut mats: Local<Option<(Handle<StandardMaterial>, Handle<StandardMaterial>, Handle<StandardMaterial>)>>,
    mut beeps: EventWriter<MineBeep>,
) {
    let dt = time.delta_secs();
    let (black, red, red_off) = mats
        .get_or_insert_with(|| {
            (
                materials.add(StandardMaterial { base_color: Color::srgb(0.05, 0.05, 0.06), metallic: 0.4, perceptual_roughness: 0.45, ..default() }),
                materials.add(StandardMaterial {
                    base_color: Color::srgb(1.0, 0.08, 0.05),
                    emissive: LinearRgba::rgb(2.5, 0.04, 0.02),
                    perceptual_roughness: 0.3,
                    ..default()
                }),
                materials.add(StandardMaterial { base_color: Color::srgb(0.35, 0.02, 0.02), perceptual_roughness: 0.3, ..default() }),
            )
        })
        .clone();
    let mut seen: HashSet<u32> = HashSet::new();
    let period = MINE_BLINK_PERIOD.get().max(0.1);
    for (entity, mut mv, mut tf, children) in &mut shown {
        match net.mines.iter().find(|m| m.id == mv.id) {
            Some(m) => {
                seen.insert(mv.id);
                // posée sur la piste : le camion qui passe dessus ne l'emporte pas
                let y = ground.terrain.height(m.pos.x, m.pos.y);
                if (tf.translation.y - y).abs() > 0.001 {
                    tf.translation.y = y;
                }
                // clignote : allumé un court instant à chaque période
                mv.age += dt;
                let lit = (mv.age / period).fract() < 0.3;
                if lit != mv.lit {
                    mv.lit = lit;
                    if lit {
                        beeps.send(MineBeep(tf.translation));
                    }
                    for c in children.iter() {
                        if let Ok(mut mat) = buttons.get_mut(*c) {
                            mat.0 = if lit { red.clone() } else { red_off.clone() };
                        }
                    }
                }
            }
            None => commands.entity(entity).despawn_recursive(),
        }
    }
    if net.mines.iter().all(|m| seen.contains(&m.id)) {
        return;
    }
    let (body_r, button_r) = (MINE_BODY_RADIUS.get(), MINE_BUTTON_RADIUS.get());
    let (body_h, button_h) = (0.12, 0.06);
    for m in net.mines.iter().filter(|m| !seen.contains(&m.id)) {
        let y = ground.terrain.height(m.pos.x, m.pos.y);
        commands
            .spawn((Transform::from_xyz(m.pos.x, y, m.pos.y), Visibility::default(), MineVisual { id: m.id, age: 0.0, lit: false }))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(meshes.add(Cylinder::new(body_r, body_h))),
                    MeshMaterial3d(black.clone()),
                    Transform::from_xyz(0.0, body_h / 2.0, 0.0),
                ));
                p.spawn((
                    Mesh3d(meshes.add(Cylinder::new(button_r, button_h))),
                    MeshMaterial3d(red_off.clone()),
                    Transform::from_xyz(0.0, body_h + button_h / 2.0, 0.0),
                    MineButton,
                ));
            });
    }
}
