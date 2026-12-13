//! Création des voitures (visuel, couleur, place sur la grille).

use crate::*;

pub(crate) fn color_for(index: u8) -> Color {
    const PALETTE: [(f32, f32, f32); 8] = [
        (0.15, 0.40, 0.95),
        (0.90, 0.15, 0.15),
        (0.95, 0.80, 0.10),
        (0.20, 0.80, 0.30),
        (0.90, 0.40, 0.90),
        (0.10, 0.85, 0.85),
        (1.00, 0.50, 0.10),
        (0.90, 0.90, 0.90),
    ];
    let (r, g, b) = PALETTE[index as usize % PALETTE.len()];
    Color::srgb(r, g, b)
}

/// Position de départ sur la grille (4 couloirs, plusieurs rangées).
/// On roule dans le sens des angles croissants (atan2(z, x)).
pub(crate) fn start_slot(index: u8) -> (Vec3, f32) {
    let lane = (index % 4) as f32;
    let row = (index / 4) as f32;
    let r = INNER_R + 4.0 + lane * 4.5;
    let a = -0.03 - 0.045 * (row + (lane % 2.0) * 0.5);
    let pos = Vec3::new(r * a.cos(), 0.0, r * a.sin());
    (pos, PI - a) // yaw qui oriente la voiture le long de la piste
}

/// Construit les parties visibles d'une voiture (enfants de son entité).
/// Renvoie le matériau de la caisse (utilisé pour la colorer selon le joueur).
pub(crate) fn car_visuals(
    p: &mut ChildBuilder,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    models: &CarModels,
    model: u8,
    color: Color,
    is_local: bool,
) -> Handle<StandardMaterial> {
    let body_mat = materials.add(StandardMaterial {
        base_color: color,
        perceptual_roughness: 0.4,
        ..default()
    });
    if model == 0 || model >= CAR_MODEL_COUNT {
        let dark = materials.add(Color::srgb(0.08, 0.08, 0.10));
        let light = materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.95, 0.6),
            emissive: LinearRgba::rgb(2.0, 1.8, 0.8),
            ..default()
        });
        // La caisse (0.6 de haut) est posée à CAR_CLEARANCE au-dessus de la route ;
        // cabine et phares sont placés par rapport à elle.
        let body_y = CAR_CLEARANCE + 0.3;
        // Carrosserie découpée en petits carreaux : elle peut se cabosser
        let body_mesh = subdivided_box(Vec3::new(1.8, 0.6, 3.6), 8);
        let original = match body_mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(bevy::render::mesh::VertexAttributeValues::Float32x3(p)) => p.clone(),
            _ => Vec::new(),
        };
        p.spawn((
            CarPart { kind: PartKind::Carrosserie, half: Vec3::new(0.9, 0.3, 1.8) },
            Transform::from_xyz(0.0, body_y, 0.0),
            Visibility::default(),
        ))
        .with_children(|b| {
            b.spawn((Mesh3d(meshes.add(body_mesh)), MeshMaterial3d(body_mat.clone()), Transform::default(), DentOriginal(original)));
        });
        // Pare-brise, vitres latérales et pare-chocs : pièces qui peuvent casser ou tomber
        for kind in [PartKind::PareBrise, PartKind::Vitres, PartKind::PareChocAvant, PartKind::PareChocArriere] {
            spawn_car_part(p, meshes, materials, models, model, kind);
        }
        p.spawn((
            Mesh3d(meshes.add(Cuboid::new(1.4, 0.5, 1.6))),
            MeshMaterial3d(dark.clone()),
            Transform::from_xyz(0.0, body_y + 0.5, 0.2),
        ));
        p.spawn((
            Mesh3d(meshes.add(Cuboid::new(1.4, 0.15, 0.1))),
            MeshMaterial3d(light),
            Transform::from_xyz(0.0, body_y + 0.05, -1.8), // l'avant est vers -Z
        ));
        let wheel = meshes.add(Cylinder::new(WHEEL_RADIUS, 0.32));
        let lying = Quat::from_rotation_z(FRAC_PI_2);
        for (sx, sz) in [(-1.0, -1.2), (1.0, -1.2), (-1.0, 1.2), (1.0, 1.2)] {
            let mut w = p.spawn((
                Mesh3d(wheel.clone()),
                MeshMaterial3d(dark.clone()),
                Transform::from_xyz(sx * 0.95, WHEEL_RADIUS, sz).with_rotation(lying),
            ));
            w.insert(WheelRot::new(lying, sz < 0.0, WHEEL_RADIUS));
            // Seule la voiture du joueur local a une suspension animée par roue
            if is_local {
                w.insert(Wheel {
                    local_xz: Vec2::new(sx * 0.95, sz),
                    offset: 0.0,
                    vel: 0.0,
                    base_y: WHEEL_RADIUS,
                });
            }
        }
    } else {
        let k = (model - 1) as usize;
        let def = &VOXEL_CARS[k];
        // La caisse en pièces détachables : chaque pièce est posée à son
        // centre (son modèle décalé d'autant), pour pouvoir tomber et tourner
        // sur elle-même une fois arrachée
        for kind in PartKind::ALL {
            spawn_car_part(p, meshes, materials, models, model, kind);
        }
        for (sx, z) in [(-1.0, def.front_z), (1.0, def.front_z), (-1.0, def.rear_z), (1.0, def.rear_z)] {
            let x = sx * def.wheel_x;
            let front = z < 0.0;
            let mut w = p.spawn((SceneRoot(models.wheels[k].clone()), Transform::from_xyz(x, def.wheel_y, z)));
            w.insert(WheelRot::new(Quat::IDENTITY, front, def.wheel_y));
            if is_local {
                w.insert(Wheel {
                    local_xz: Vec2::new(x, z),
                    offset: 0.0,
                    vel: 0.0,
                    base_y: def.wheel_y,
                });
            }
        }
    }
    body_mat
}

pub(crate) fn spawn_car(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    models: &CarModels,
    model: u8,
    color: Color,
    transform: Transform,
    is_local: bool,
) -> (Entity, Handle<StandardMaterial>) {
    let mut body_mat = Handle::default();
    let entity = commands
        .spawn((
            transform,
            Visibility::default(),
            CarSteer { angle: 0.0, last_yaw: transform.rotation.to_euler(EulerRot::YXZ).0 },
            RutTracker::new(transform.translation),
            CarStatus(STATUS_OK),
            CarModel(model),
            SpinSpeed(0.0),
            CarDamage::default(),
        ))
        .with_children(|p| {
            body_mat = car_visuals(p, meshes, materials, models, model, color, is_local);
        })
        .id();
    (entity, body_mat)
}

/// Crée une pièce détachable de voiture (enfant de la voiture), posée à son
/// centre. Sert à la construction de la voiture et à sa réparation sur le
/// camion. (La carrosserie de la voiture d'origine est faite à part.)
pub(crate) fn spawn_car_part(
    p: &mut ChildBuilder,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    models: &CarModels,
    model: u8,
    kind: PartKind,
) -> Entity {
    if model == 0 || model >= CAR_MODEL_COUNT {
        let body_y = CAR_CLEARANCE + 0.3;
        let glass = || StandardMaterial {
            base_color: Color::srgba(0.55, 0.75, 0.9, 0.55),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.1,
            ..default()
        };
        let bumper = || StandardMaterial::from(Color::srgb(0.15, 0.15, 0.17));
        let (center, size, mat) = match kind {
            PartKind::PareBrise => (Vec3::new(0.0, body_y + 0.5, -0.62), Vec3::new(1.3, 0.42, 0.04), glass()),
            PartKind::PareChocAvant => (Vec3::new(0.0, body_y - 0.15, -1.88), Vec3::new(1.7, 0.22, 0.18), bumper()),
            PartKind::PareChocArriere => (Vec3::new(0.0, body_y - 0.15, 1.88), Vec3::new(1.7, 0.22, 0.18), bumper()),
            PartKind::Vitres => {
                let mat = materials.add(glass());
                return p
                    .spawn((CarPart { kind, half: Vec3::new(0.72, 0.18, 0.65) }, Transform::from_xyz(0.0, body_y + 0.5, 0.2), Visibility::default()))
                    .with_children(|b| {
                        for sx in [-1.0_f32, 1.0] {
                            b.spawn((
                                Mesh3d(meshes.add(Cuboid::new(0.03, 0.34, 1.3))),
                                MeshMaterial3d(mat.clone()),
                                Transform::from_xyz(sx * 0.71, 0.0, 0.0),
                            ));
                        }
                    })
                    .id();
            }
            // (pas de capot ni de portes à part sur la voiture d'origine)
            PartKind::Carrosserie | PartKind::Capot | PartKind::PorteGauche | PartKind::PorteDroite => {
                return p.spawn((Transform::default(), Visibility::default())).id()
            }
        };
        let mat = materials.add(mat);
        return p
            .spawn((CarPart { kind, half: size / 2.0 }, Transform::from_translation(center), Visibility::default()))
            .with_children(|b| {
                b.spawn((Mesh3d(meshes.add(Cuboid::from_size(size))), MeshMaterial3d(mat), Transform::default()));
            })
            .id();
    }
    let k = (model - 1) as usize;
    let i = PartKind::ALL.iter().position(|x| *x == kind).unwrap_or(0);
    let (center, half) = VOXEL_PARTS[k].parts[i];
    let mut e = p.spawn((CarPart { kind, half }, Transform::from_translation(center), Visibility::default()));
    e.with_children(|b| {
        b.spawn((SceneRoot(models.parts[k][i].clone()), Transform::from_translation(-center)));
    });
    // capot et portes : montés sur charnières
    if let Some(hinge) = PanelHinge::for_part(kind, center, half) {
        e.insert(hinge);
    }
    e.id()
}

/// Centre d'une pièce dans le repère de la voiture (là où `spawn_car_part` la pose)
pub(crate) fn part_center(model: u8, kind: PartKind) -> Vec3 {
    if model == 0 || model >= CAR_MODEL_COUNT {
        let body_y = CAR_CLEARANCE + 0.3;
        return match kind {
            PartKind::PareBrise => Vec3::new(0.0, body_y + 0.5, -0.62),
            PartKind::Vitres => Vec3::new(0.0, body_y + 0.5, 0.2),
            PartKind::PareChocAvant => Vec3::new(0.0, body_y - 0.15, -1.88),
            PartKind::PareChocArriere => Vec3::new(0.0, body_y - 0.15, 1.88),
            _ => Vec3::new(0.0, body_y, 0.0),
        };
    }
    let i = PartKind::ALL.iter().position(|x| *x == kind).unwrap_or(0);
    VOXEL_PARTS[(model - 1) as usize].parts[i].0
}
