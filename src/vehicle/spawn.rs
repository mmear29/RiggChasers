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

/// Position de départ sur la grille (4 couloirs, plusieurs rangées), juste
/// avant la ligne de départ, voiture tournée dans le sens de la course
pub(crate) fn start_slot(index: u8) -> (Vec3, f32) {
    let lay = layout();
    let lane = (index % 4) as f32;
    let row = (index / 4) as f32;
    let spacing = (4.5_f32).min((lay.half_w * 2.0 - 3.0) / 4.0);
    let r = lay.mid_r + (lane - 1.5) * spacing + 0.75 * spacing / 4.5;
    let a = lay.start_u - (1.2 + 1.8 * (row + (lane % 2.0) * 0.5)) / lay.mid_r;
    // (essai de boue : le PNJ de l'autre côté du joueur que le camion)
    let r = if lay.data.lab && index > 0 { lay.mid_r - 14.0 } else { r };
    let p = lay.point(a, r);
    (Vec3::new(p.x, 0.0, p.y), track_yaw(a))
}

/// Construit les parties visibles d'une voiture (enfants de son entité).
/// `look` : son allure (Garage) ; `slot` : sa place, qui colore la voiture
/// d'origine non peinte. Renvoie le matériau de la caisse.
pub(crate) fn car_visuals(
    p: &mut ChildBuilder,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    models: &CarModels,
    model: u8,
    (look, slot): (CarLook, u8),
) -> Handle<StandardMaterial> {
    let body_mat = materials.add(StandardMaterial {
        base_color: look.paint(model, slot),
        perceptual_roughness: 0.4,
        ..default()
    });
    let def = car_def(model);
    if !def.is_voxel() {
        let dark = materials.add(Color::srgb(0.08, 0.08, 0.10));
        // La caisse (0.6 de haut) est posée à CAR_CLEARANCE au-dessus de la route ;
        // la cabine est placée par rapport à elle.
        let body_y = CAR_CLEARANCE.get() + 0.3;
        // Carrosserie découpée en petits carreaux : elle peut se cabosser
        let body_mesh = subdivided_box(PLAIN_BODY, 8);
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
            // (ils se cabossent avec elle)
            b.spawn((Mesh3d(meshes.add(plain_lines())), MeshMaterial3d(dark.clone()), Transform::default()));
        });
        // Pare-brise, vitres latérales et pare-chocs : pièces qui peuvent casser ou tomber
        for kind in [PartKind::PareBrise, PartKind::Vitres, PartKind::PareChocAvant, PartKind::PareChocArriere] {
            spawn_car_part(p, meshes, materials, models, model, &look, kind);
        }
        p.spawn((
            Mesh3d(meshes.add(Cuboid::new(1.4, 0.5, 1.6))),
            MeshMaterial3d(dark.clone()),
            Transform::from_xyz(0.0, body_y + 0.5, 0.2),
        ));
        for (sx, sz) in [(-1.0, -1.2), (1.0, -1.2), (-1.0, 1.2), (1.0, 1.2)] {
            // (pneu et jante : `fit_plain_wheels`)
            let mut w = p.spawn((super::tyres::PlainTyre, Visibility::default(), Transform::from_xyz(sx * 0.95, WHEEL_RADIUS, sz)));
            w.insert(WheelRot::new(Quat::IDENTITY, sz < 0.0, WHEEL_RADIUS));
            w.insert(Wheel { local_xz: Vec2::new(sx * 0.95, sz), offset: 0.0, vel: 0.0, base_y: WHEEL_RADIUS });
        }
    } else {
        let k = model as usize;
        let w = def.wheels;
        // La caisse en pièces détachables : chaque pièce est posée à son
        // centre (son modèle décalé d'autant), pour pouvoir tomber et tourner
        // sur elle-même une fois arrachée
        for kind in PartKind::ALL.into_iter().filter(|k| def.has_part(*k)) {
            spawn_car_part(p, meshes, materials, models, model, &look, kind);
        }
        let wheel_scene = models.wheels.get(k).cloned().flatten().unwrap_or_default();
        for (sx, z) in [(-1.0, w.front_z), (1.0, w.front_z), (-1.0, w.rear_z), (1.0, w.rear_z)] {
            let x = sx * w.x;
            let front = z < 0.0;
            let mut e = p.spawn((SceneRoot(wheel_scene.clone()), Transform::from_xyz(x, w.radius, z)));
            e.insert(WheelRot::new(Quat::IDENTITY, front, w.radius));
            e.insert(Wheel { local_xz: Vec2::new(x, z), offset: 0.0, vel: 0.0, base_y: w.radius });
        }
    }
    spawn_car_part(p, meshes, materials, models, model, &look, PartKind::Echappement);
    spawn_car_lights(p, meshes, materials, &def);
    spawn_hat(p, meshes, materials, &def, look.hat);
    spawn_ladder(p, meshes, materials, &def);
    body_mat
}

pub(crate) fn spawn_car(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    models: &CarModels,
    model: u8,
    (look, slot): (CarLook, u8),
    transform: Transform,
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
            PlayerProfile::default(),
            CarLights::default(),
            HeadlightColors::default(),
            look,
            Tar::default(),
        ))
        .with_children(|p| {
            body_mat = car_visuals(p, meshes, materials, models, model, (look, slot));
        })
        .id();
    (entity, body_mat)
}

/// Caisse de la voiture d'origine
const PLAIN_BODY: Vec3 = Vec3::new(1.8, 0.6, 3.6);

/// Voiture d'origine : tracés des portes, du capot et du coffre, sur la caisse
/// (repère de la carrosserie). Coupés en petits bouts : ils suivent ses bosses.
fn plain_lines() -> Mesh {
    // un trait : d'un point à l'autre, large de `w`, face à `n`
    let mut lines: Vec<(Vec3, Vec3, Vec3)> = Vec::new();
    let mut frame = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, n: Vec3| lines.extend([(a, b, n), (b, c, n), (c, d, n), (d, a, n)]);
    let (x, y, z) = (PLAIN_BODY.x / 2.0 + 0.004, PLAIN_BODY.y / 2.0 + 0.004, PLAIN_BODY.z / 2.0);
    for s in [-1.0_f32, 1.0] {
        let p = |h: f32, l: f32| Vec3::new(s * x, h, l);
        frame(p(-0.2, -0.55), p(0.27, -0.55), p(0.27, 0.65), p(-0.2, 0.65), Vec3::X * s);
        // poignée
        frame(p(0.17, 0.38), p(0.2, 0.38), p(0.2, 0.56), p(0.17, 0.56), Vec3::X * s);
    }
    // capot devant, coffre derrière
    for (from, to) in [(-z + 0.06, -0.72), (1.12, z - 0.06)] {
        let p = |a: f32, l: f32| Vec3::new(a, y, l);
        frame(p(-0.72, from), p(0.72, from), p(0.72, to), p(-0.72, to), Vec3::Y);
    }
    let (mut positions, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for (a, b, n) in lines {
        let along = (b - a).normalize_or_zero();
        let side = n.cross(along) * 0.011;
        let count = ((b - a).length() / 0.12).ceil().max(1.0) as u32;
        for k in 0..count {
            let (from, to) = (a.lerp(b, k as f32 / count as f32) - along * 0.011, a.lerp(b, (k + 1) as f32 / count as f32) + along * 0.011);
            let base = positions.len() as u32;
            for q in [from - side, to - side, to + side, from + side] {
                positions.push(q.to_array());
                normals.push(n.to_array());
            }
            indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
        }
    }
    let uvs = vec![[0.0_f32, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(bevy::render::mesh::Indices::U32(indices))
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
    look: &CarLook,
    kind: PartKind,
) -> Entity {
    let def = car_def(model);
    if kind == PartKind::Echappement {
        return super::exhaust::spawn_exhaust_part(p, meshes, materials, &def, garage_color(look.part(kind)).map(|c| c.1));
    }
    if !def.is_voxel() {
        let body_y = CAR_CLEARANCE.get() + 0.3;
        let own = garage_color(look.part(kind)).map(|c| c.1);
        let glass = || match own {
            Some(c) if look.solid_glass => StandardMaterial { base_color: c, perceptual_roughness: 0.4, ..default() },
            _ => StandardMaterial {
                base_color: own.map_or(Color::srgba(0.55, 0.75, 0.9, 0.55), |c| c.with_alpha(0.6)),
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 0.1,
                ..default()
            },
        };
        let bumper = || StandardMaterial::from(own.unwrap_or(Color::srgb(0.15, 0.15, 0.17)));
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
            // (pas de capot, de portes ni de coffre à part sur la voiture d'origine)
            _ => {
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
    let i = PartKind::ALL.iter().position(|x| *x == kind).unwrap_or(0);
    let (center, half) = def.part(kind);
    let scene = models.parts.get(model as usize).and_then(|p| p.as_ref()).and_then(|p| p[i].clone()).unwrap_or_default();
    let mut e = p.spawn((CarPart { kind, half }, Transform::from_translation(center), Visibility::default()));
    e.with_children(|b| {
        b.spawn((SceneRoot(scene), Transform::from_translation(-center)));
    });
    if let Some(paint) = PartPaint::new(model, kind, look) {
        e.insert(paint);
    }
    // capot, portes et coffre : montés sur charnières
    if let Some(hinge) = PanelHinge::for_part(kind, center, half) {
        e.insert(hinge);
    }
    e.id()
}

/// Centre d'une pièce dans le repère de la voiture (là où `spawn_car_part` la pose)
pub(crate) fn part_center(model: u8, kind: PartKind) -> Vec3 {
    let def = car_def(model);
    if kind == PartKind::Echappement {
        return super::exhaust::exhaust_box(&def.exhaust()).0;
    }
    if !def.is_voxel() {
        let body_y = CAR_CLEARANCE.get() + 0.3;
        return match kind {
            PartKind::PareBrise => Vec3::new(0.0, body_y + 0.5, -0.62),
            PartKind::Vitres => Vec3::new(0.0, body_y + 0.5, 0.2),
            PartKind::PareChocAvant => Vec3::new(0.0, body_y - 0.15, -1.88),
            PartKind::PareChocArriere => Vec3::new(0.0, body_y - 0.15, 1.88),
            _ => Vec3::new(0.0, body_y, 0.0),
        };
    }
    def.part(kind).0
}
