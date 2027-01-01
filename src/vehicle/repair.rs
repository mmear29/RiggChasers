//! Réparation sur le plateau du camion : pendant les soins, les voxels
//! arrachés reviennent un par un, en volant jusqu'à leur place avec un petit
//! rebond, un éclair et un « pop » (de plus en plus aigu quand ils
//! s'enchaînent), et les bosses de la carrosserie se résorbent peu à peu.

use crate::*;

/// Voxel en route vers sa place (enfant du maillage de carrosserie)
#[derive(Component)]
pub(crate) struct RegenVoxel {
    /// Triangles à remettre dans le maillage à l'arrivée
    pub(crate) tris: Vec<u32>,
    pub(crate) from: Vec3,
    pub(crate) to: Vec3,
    /// Avancement (0..1 ; négatif : il n'est pas encore parti)
    pub(crate) t: f32,
}

/// Éclair bref à l'endroit où un voxel vient de se remettre
#[derive(Component)]
pub(crate) struct RegenFlash {
    pub(crate) age: f32,
    /// Taille de départ, et vitesse à laquelle il gonfle
    pub(crate) base: Vec3,
    pub(crate) grow: f32,
}

/// Pièce (pare-brise, vitres, pare-chocs) qui revient se fixer sur la voiture
#[derive(Component)]
pub(crate) struct RegenPart {
    pub(crate) from: Vec3,
    pub(crate) to: Vec3,
    pub(crate) half: Vec3,
    pub(crate) t: f32,
}

/// Maillages de la carrosserie de notre voiture
fn body_meshes(
    car: Entity,
    parts: &Query<(Entity, &CarPart, &Parent)>,
    children: &Query<&Children>,
) -> Vec<Entity> {
    parts
        .iter()
        .filter(|(_, part, parent)| parent.get() == car && part.kind.is_sheet_metal())
        .flat_map(|(e, _, _)| children.iter_descendants(e).collect::<Vec<_>>())
        .collect()
}

/// Vol des voxels jusqu'à leur place (avec dépassement et rebond), puis
/// remise en place dans le maillage, éclair et étincelles
pub(crate) fn animate_voxel_repairs(
    time: Res<Time>,
    mut commands: Commands,
    fx: Res<FxAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut voxels: Query<(Entity, &mut RegenVoxel, &mut Transform, &Parent)>,
    mut flashes: Query<(Entity, &mut RegenFlash, &mut Transform), Without<RegenVoxel>>,
    mesh_q: Query<(&Mesh3d, &GlobalTransform)>,
    mut seed: Local<u32>,
) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut v, mut tf, parent) in &mut voxels {
        v.t += dt / REPAIR_FLIGHT.get();
        // (pas encore parti : il attend son tour dans le sac)
        if v.t < 0.0 {
            continue;
        }
        let t = v.t.min(1.0);
        // trajectoire « ease-out-back » : il file vers sa place, la dépasse
        // un peu et revient s'y clipser
        let c1 = 1.70158;
        let c3 = c1 + 1.0;
        let e_t = 1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2);
        tf.translation = v.from.lerp(v.to, e_t);
        let scale = if t < 0.6 { 1.35 * (t / 0.6).powf(0.6) } else { 1.35 - 0.35 * ((t - 0.6) / 0.4) };
        tf.scale = Vec3::splat(scale);
        tf.rotation = Quat::from_rotation_y((1.0 - t) * 7.0) * Quat::from_rotation_x((1.0 - t) * 5.0);
        if v.t < 1.0 {
            continue;
        }
        // arrivé : il redevient une partie de la carrosserie
        if let Ok((mesh3d, gt)) = mesh_q.get(parent.get()) {
            // (aucun trou à reboucher : le maillage ne change pas)
            if let Some(mesh) = meshes.get_mut(&mesh3d.0).filter(|_| !v.tris.is_empty()) {
                let mut idx: Vec<u32> = mesh.indices().map(|i| i.iter().map(|k| k as u32).collect()).unwrap_or_default();
                idx.extend_from_slice(&v.tris);
                mesh.insert_indices(Indices::U32(idx));
                refresh_normals(mesh);
            }
            let world = gt.transform_point(v.to);
            for k in 0..7 {
                let a = k as f32 / 7.0 * TAU + rand01(&mut seed);
                let dir = Vec3::new(a.cos(), 0.6 + rand01(&mut seed), a.sin()).normalize();
                commands.spawn((
                    Mesh3d(fx.spark_mesh.clone()),
                    MeshMaterial3d(fx.regen_spark_mat.clone()),
                    Transform::from_translation(world).with_scale(Vec3::splat(0.7)),
                    Spark { age: 0.0, life: 0.2 + rand01(&mut seed) * 0.15, vel: dir * (2.5 + rand01(&mut seed) * 2.0) },
                ));
            }
        }
        let to = v.to;
        commands.entity(parent.get()).with_children(|p| {
            p.spawn((
                Mesh3d(fx.voxel_mesh.clone()),
                MeshMaterial3d(fx.regen_flash_mat.clone()),
                Transform::from_translation(to),
                RegenFlash { age: 0.0, base: Vec3::ONE, grow: 9.0 },
            ));
        });
        commands.entity(e).despawn_recursive();
    }
    for (e, mut f, mut tf) in &mut flashes {
        f.age += dt;
        if f.age > 0.16 {
            commands.entity(e).despawn_recursive();
        } else {
            tf.scale = f.base * (1.0 + f.age * f.grow);
        }
    }
}

/// Pendant les soins, les bosses se résorbent et la peinture retrouve sa couleur
pub(crate) fn relax_dents_while_healing(
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    cars: Query<(Entity, &Health), With<DrivenCar>>,
    parts: Query<(Entity, &CarPart, &Parent)>,
    children: Query<&Children>,
    mesh_q: Query<(&Mesh3d, &DentOriginal, Option<&OriginalColors>)>,
) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    let k = 1.0 - (-REPAIR_DENT_RATE.get() * dt).exp();
    for (car, health) in &cars {
    if !health.healing {
        continue;
    }
    for e in body_meshes(car, &parts, &children) {
        let Ok((mesh3d, original, colors)) = mesh_q.get(e) else { continue };
        let Some(mesh) = meshes.get(&mesh3d.0) else { continue };
        // déjà comme neuf : on ne touche pas au maillage
        let dented = match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(bevy::render::mesh::VertexAttributeValues::Float32x3(p)) => {
                p.iter().zip(&original.0).any(|(a, b)| Vec3::from(*a).distance_squared(Vec3::from(*b)) > 1e-6)
            }
            _ => false,
        };
        let stained = match (mesh.attribute(Mesh::ATTRIBUTE_COLOR), colors) {
            (Some(bevy::render::mesh::VertexAttributeValues::Float32x4(c)), Some(o)) => {
                c.iter().zip(&o.0).any(|(a, b)| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs() > 1e-3)
            }
            _ => false,
        };
        if !dented && !stained {
            continue;
        }
        let Some(mesh) = meshes.get_mut(&mesh3d.0) else { continue };
        if let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(p)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
            for (v, o) in p.iter_mut().zip(&original.0) {
                let cur = Vec3::from(*v);
                *v = cur.lerp(Vec3::from(*o), k).to_array();
            }
        }
        if dented {
            refresh_normals(mesh);
        }
        if let (Some(bevy::render::mesh::VertexAttributeValues::Float32x4(c)), Some(o)) =
            (mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR), colors)
        {
            for (v, oc) in c.iter_mut().zip(&o.0) {
                for i in 0..3 {
                    v[i] += (oc[i] - v[i]) * k;
                }
            }
        }
    }
    }
}

/// Une fois tous les voxels remis, les pièces perdues reviennent une par une
/// pendant les soins (pare-brise, pare-chocs avant, vitres, pare-chocs
/// arrière), dès que les points de vie sont assez hauts pour qu'elles tiennent
pub(crate) fn repair_parts(
    time: Res<Time>,
    mut commands: Commands,
    sounds: Res<CarSounds>,
    settings: Res<Settings>,
    listener: Res<Listener>,
    models: Res<CarModels>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cars: Query<(Entity, &Transform, &Health, (&CarModel, &CarLook), &mut CarDamage), With<DrivenCar>>,
    parts: Query<(Entity, &CarPart, &Parent)>,
    children: Query<&Children>,
    trailing: Query<&LooseVoxel, With<Trailing>>,
    regen_voxels: Query<&Parent, With<RegenVoxel>>,
    regen_parts: Query<&Parent, With<RegenPart>>,
    mut timers: Local<HashMap<Entity, f32>>,
) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    for (car, car_tf, health, (model, look), mut dmg) in &mut cars {
    if !health.healing {
        continue;
    }
    let timer = timers.entry(car).or_insert(0.0);
    *timer -= dt;
    if *timer > 0.0 {
        continue;
    }
    // une réparation de cette voiture est déjà en vol
    let meshes_of_car = body_meshes(car, &parts, &children);
    if regen_parts.iter().any(|p| p.get() == car) || regen_voxels.iter().any(|p| meshes_of_car.contains(&p.get())) {
        continue;
    }
    // d'abord les voxels rapportés
    if trailing.iter().any(|lv| lv.owner == car) {
        continue;
    }
    let hp = health.hp;
    let above = |pct: i32| hp > MAX_HP.get() * pct / 100;
    let mut todo: Option<PartKind> = None;
    for (kind, bit, pct) in [
        (PartKind::PareBrise, DMG_GLASS_GONE, 45),
        (PartKind::PareChocAvant, DMG_FRONT_GONE, 40),
        (PartKind::Vitres, DMG_WINDOWS_GONE, 30),
        (PartKind::PareChocArriere, DMG_REAR_GONE, 20),
        (PartKind::Capot, DMG_HOOD_GONE, CAR_PANELS_HP.get() - 1),
        (PartKind::PorteGauche, DMG_DOOR_L_GONE, CAR_PANELS_HP.get() - 1),
        (PartKind::PorteDroite, DMG_DOOR_R_GONE, CAR_PANELS_HP.get() - 1),
        (PartKind::Coffre, DMG_TRUNK_GONE, CAR_PANELS_HP.get() - 1),
        (PartKind::Echappement, DMG_EXHAUST_GONE, CAR_PANELS_HP.get() - 1),
    ] {
        if dmg.applied & bit != 0 && above(pct) {
            dmg.mask &= !bit;
            dmg.applied &= !bit;
            if kind == PartKind::PareBrise {
                // pare-brise neuf ; encore fêlé si la voiture est encore bien abîmée
                if above(70) {
                    dmg.mask &= !DMG_GLASS_CRACKED;
                }
                dmg.applied &= !DMG_GLASS_CRACKED;
            }
            todo = Some(kind);
            break;
        }
    }
    // pare-brise seulement fêlé : on le remplace par un neuf
    if todo.is_none() && dmg.applied & DMG_GLASS_CRACKED != 0 && dmg.applied & DMG_GLASS_GONE == 0 && above(70) {
        for (e, part, parent) in &parts {
            if parent.get() == car && part.kind == PartKind::PareBrise {
                commands.entity(e).despawn_recursive();
            }
        }
        dmg.mask &= !DMG_GLASS_CRACKED;
        dmg.applied &= !DMG_GLASS_CRACKED;
        todo = Some(PartKind::PareBrise);
    }
    let Some(kind) = todo else { continue };
    // La pièce arrive de l'extérieur de la voiture et vient se fixer
    let to = part_center(model.0, kind);
    let out = match kind {
        PartKind::PareChocAvant => Vec3::new(0.0, 0.6, -1.6),
        PartKind::PareChocArriere | PartKind::Echappement => Vec3::new(0.0, 0.6, 1.6),
        PartKind::Coffre => Vec3::new(0.0, 1.4, 0.8),
        PartKind::PorteGauche => Vec3::new(-1.6, 0.3, 0.0),
        PartKind::PorteDroite => Vec3::new(1.6, 0.3, 0.0),
        _ => Vec3::new(0.0, 1.6, 0.0),
    };
    let from = to + out;
    let mut part_e = Entity::PLACEHOLDER;
    commands.entity(car).with_children(|p| {
        part_e = spawn_car_part(p, &mut meshes, &mut materials, &models, model.0, look, kind);
    });
    let half = match kind {
        PartKind::PareChocAvant | PartKind::PareChocArriere | PartKind::Echappement => Vec3::new(0.85, 0.2, 0.15),
        PartKind::Vitres => Vec3::new(0.75, 0.2, 0.6),
        PartKind::Capot | PartKind::Coffre => Vec3::new(0.75, 0.1, 0.6),
        PartKind::PorteGauche | PartKind::PorteDroite => Vec3::new(0.12, 0.4, 0.55),
        _ => Vec3::new(0.7, 0.2, 0.1),
    };
    commands
        .entity(part_e)
        .insert((Transform::from_translation(from).with_scale(Vec3::ZERO), RegenPart { from, to, half, t: 0.0 }));
    let gain = settings.sfx_gain() * listener.gain_at(car_tf.translation) * listener.heal_gain(car);
    if gain > 0.01 {
        commands.spawn((
            AudioPlayer::new(sounds.repair.clone()),
            PlaybackSettings::DESPAWN.with_volume(Volume::new(0.55 * gain)).with_speed(0.8),
        ));
    }
    *timer = 0.45;
    }
}

/// Vol des pièces jusqu'à leur place (même rebond que les voxels), puis
/// éclair, étincelles et « clac » grave
pub(crate) fn animate_part_repairs(
    time: Res<Time>,
    mut commands: Commands,
    fx: Res<FxAssets>,
    sounds: Res<CarSounds>,
    settings: Res<Settings>,
    listener: Res<Listener>,
    mut q: Query<(Entity, &mut RegenPart, &mut Transform, &Parent, &GlobalTransform)>,
    mut seed: Local<u32>,
) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut r, mut tf, parent, gt) in &mut q {
        r.t += dt / REPAIR_PART_FLIGHT.get();
        let t = r.t.min(1.0);
        let c1 = 1.70158;
        let c3 = c1 + 1.0;
        let e_t = 1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2);
        tf.translation = r.from.lerp(r.to, e_t);
        let scale = if t < 0.6 { 1.25 * (t / 0.6).powf(0.6) } else { 1.25 - 0.25 * ((t - 0.6) / 0.4) };
        tf.scale = Vec3::splat(scale);
        tf.rotation = Quat::from_rotation_z((1.0 - t) * 3.0) * Quat::from_rotation_x((1.0 - t) * 2.0);
        if r.t < 1.0 {
            continue;
        }
        *tf = Transform::from_translation(r.to);
        let world = gt.translation();
        for k in 0..14 {
            let a = k as f32 / 14.0 * TAU + rand01(&mut seed);
            let dir = Vec3::new(a.cos(), 0.5 + rand01(&mut seed), a.sin()).normalize();
            commands.spawn((
                Mesh3d(fx.spark_mesh.clone()),
                MeshMaterial3d(fx.regen_spark_mat.clone()),
                Transform::from_translation(world).with_scale(Vec3::splat(0.9)),
                Spark { age: 0.0, life: 0.25 + rand01(&mut seed) * 0.2, vel: dir * (3.0 + rand01(&mut seed) * 3.0) },
            ));
        }
        let (to, half) = (r.to, r.half);
        commands.entity(parent.get()).with_children(|p| {
            p.spawn((
                Mesh3d(fx.voxel_mesh.clone()),
                MeshMaterial3d(fx.regen_flash_mat.clone()),
                Transform::from_translation(to).with_scale(half * 2.0 / VOXEL_SIZE),
                RegenFlash { age: 0.0, base: half * 2.0 / VOXEL_SIZE, grow: 3.0 },
            ));
        });
        let gain = settings.sfx_gain() * listener.gain_at(world) * listener.heal_gain(parent.get());
        if gain > 0.01 {
            commands.spawn((
                AudioPlayer::new(sounds.repair.clone()),
                PlaybackSettings::DESPAWN.with_volume(Volume::new(0.7 * gain)).with_speed(0.6),
            ));
        }
        commands.entity(e).remove::<RegenPart>();
    }
}
