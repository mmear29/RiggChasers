//! Ramassage des voxels perdus : en roulant près des voxels arrachés à sa
//! carrosserie, la voiture les aspire. Ils s'agglutinent en grappe derrière
//! elle et la suivent ; sur le plateau du camion, elle les consomme un par un
//! pour se réparer et se soigner. Chaque voxel rapporté vaut sa part de la vie
//! totale : ramasser la moitié de la masse perdue rend la moitié des PV.

use crate::*;

/// Voxel arraché à une voiture, qu'elle peut venir ramasser
#[derive(Component)]
pub(crate) struct LooseVoxel {
    pub(crate) owner: Entity,
    /// Délai avant de pouvoir le ramasser (sinon il serait aspiré aussitôt arraché)
    pub(crate) pickable_in: f32,
}

/// Voxel ramassé, traîné derrière sa voiture
#[derive(Component)]
pub(crate) struct Trailing {
    /// Place dans la grappe (repère de la voiture)
    pub(crate) offset: Vec3,
    pub(crate) vel: Vec3,
}

/// Le plus de voxels qu'une voiture peut traîner (les modificateurs de sac
/// de Survie 2 sont les seuls à dépasser `VOXEL_BAG_MAX`)
pub(crate) fn bag_size(slot: u8) -> usize {
    VOXEL_BAG_MAX.get() + perk(slot, Stat::BagSize) as usize
}

/// Chaque voiture simulée ici aspire SES voxels qui traînent à portée
pub(crate) fn collect_voxels(
    time: Res<Time>,
    mut commands: Commands,
    sounds: Res<CarSounds>,
    settings: Res<Settings>,
    listener: Res<Listener>,
    cars: Query<(Entity, &Transform, &Health, &DrivenCar)>,
    mut loose: Query<(Entity, &mut LooseVoxel, &Transform, &Debris, Option<&mut DebrisOwner>), (Without<DrivenCar>, Without<Trailing>)>,
    bags: Query<&LooseVoxel, With<Trailing>>,
    mut sound_cd: Local<f32>,
) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    *sound_cd -= dt;
    // voxels déjà dans le sac de chaque voiture (au plus `VOXEL_BAG_MAX` :
    // au-delà, elle serait à 0 PV)
    let mut in_bag: HashMap<Entity, usize> = HashMap::new();
    for lv in &bags {
        *in_bag.entry(lv.owner).or_insert(0) += 1;
    }
    // Survie 2 : ils se vendent, donc chacun ramasse aussi ceux des autres
    let loot = shop_on() && SHOP_LOOT.get();
    for (e, mut lv, tf, debris, mark) in &mut loose {
        lv.pickable_in -= dt;
        if lv.pickable_in > 0.0 {
            continue;
        }
        let bag = |car: Entity| in_bag.get(&car).copied().unwrap_or(0);
        let takes = |(car, car_tf, health, driven): &(Entity, &Transform, &Health, &DrivenCar)| {
            let reach = VOXEL_PICKUP_RADIUS.get() * (1.0 + perk(driven.slot, Stat::PickupRadius));
            !health.dead && !driven.out && bag(*car) < bag_size(driven.slot) && tf.translation.distance(car_tf.translation + Vec3::Y * 0.6) <= reach
        };
        // (sa voiture d'abord, puis la plus proche)
        let mine = cars.get(lv.owner).ok().filter(takes);
        let far = |c: &(Entity, &Transform, &Health, &DrivenCar)| c.1.translation.distance_squared(tf.translation);
        let taker = mine.or_else(|| cars.iter().filter(|c| loot && takes(c)).min_by(|a, b| far(a).total_cmp(&far(b))));
        let Some((car, car_tf, ..)) = taker else { continue };
        let center = car_tf.translation + Vec3::Y * 0.6;
        lv.owner = car;
        if let Some(mut mark) = mark {
            mark.0 = car;
        }
        let count = in_bag.entry(car).or_insert(0);
        // (sa place dans la grappe est calculée par `trail_voxels`)
        commands.entity(e).remove::<Debris>().insert(Trailing { offset: Vec3::ZERO, vel: debris.vel });
        *count += 1;
        let gain = settings.sfx_gain() * listener.gain_at(center) * listener.heal_gain(lv.owner);
        if *sound_cd <= 0.0 && gain > 0.01 {
            *sound_cd = 0.05;
            commands.spawn((
                AudioPlayer::new(sounds.repair.clone()),
                PlaybackSettings::DESPAWN.with_volume(Volume::new(0.18 * gain)).with_speed(1.7),
            ));
        }
    }
}

/// La grappe de voxels suit la voiture, accrochée derrière elle par un ressort
/// (elle ballotte dans les virages et les sauts)
pub(crate) fn trail_voxels(
    time: Res<Time>,
    ground: Res<Ground>,
    cars: Query<(Entity, &Transform, &VehicleBody, &CarModel), With<DrivenCar>>,
    mut q: Query<(&mut Trailing, &mut Transform, &LooseVoxel), Without<DrivenCar>>,
) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    for (car, car_tf, body, model) in &cars {
    let dims = car_dims(model.0);
    let rear = dims.body.4.max(1.0);
    let yaw_rot = Quat::from_rotation_y(body.yaw);
    // le tas suit juste derrière le pare-chocs, au ras du sol
    let anchor = car_tf.translation + yaw_rot * Vec3::new(0.0, VOXEL_SIZE * 0.6, rear + VOXEL_BAG_GAP.get());
    let t = time.elapsed_secs();
    // Grappe serrée : les voxels se rangent en petit tas arrondi (points
    // répartis sur une demi-boule), d'autant plus gros qu'ils sont nombreux
    let n = q.iter().filter(|(_, _, lv)| lv.owner == car).count().max(1);
    let radius = VOXEL_SIZE * VOXEL_BAG_SPACING.get() * 0.62 * (n as f32).cbrt();
    for (i, (mut tr, mut tf, _)) in q.iter_mut().filter(|(_, _, lv)| lv.owner == car).enumerate() {
        let k = (i as f32 + 0.5) / n as f32;
        let y = 1.0 - k; // du haut vers le bas de la demi-boule
        let ring = (1.0 - y * y).max(0.0).sqrt();
        let ang = i as f32 * 2.399_963; // angle d'or : répartition régulière
        let depth = (i as f32 / n as f32).cbrt(); // les premiers au cœur
        let pile = Vec3::new(ang.cos() * ring, y * 0.8, ang.sin() * ring) * radius * depth;
        tr.offset = pile;
        let target = anchor + yaw_rot * tr.offset + Vec3::Y * (0.03 * (t * 6.0 + i as f32).sin());
        let acc = (target - tf.translation) * VOXEL_TRAIL_STIFFNESS.get() - (tr.vel - body.vel) * VOXEL_TRAIL_DAMPING.get();
        tr.vel += acc * dt;
        tf.translation += tr.vel * dt;
        let floor = ground_height_at(&ground, tf.translation.x, tf.translation.z) + VOXEL_SIZE * 0.5;
        if tf.translation.y < floor {
            tf.translation.y = floor;
            tr.vel.y = tr.vel.y.max(0.0);
        }
        // les voxels de la grappe roulent un peu sur eux-mêmes
        let spin = Vec3::new(tr.vel.z, 0.0, -tr.vel.x) * 0.5 * dt;
        if spin.length_squared() > 0.0 {
            tf.rotation = (Quat::from_scaled_axis(spin) * tf.rotation).normalize();
        }
    }
    }
}

/// Vente d'un coup : temps que met tout le sac à s'envoler (s)
const BAG_FLIGHT: f32 = 0.5;

/// Sur le plateau du camion, la voiture consomme sa grappe : chaque voxel
/// file reprendre sa place dans la carrosserie (ou s'y fond s'il n'y a plus
/// de trou) et rapporte sa part de PV
pub(crate) fn consume_carried_voxels(
    time: Res<Time>,
    mut commands: Commands,
    fx: Res<FxAssets>,
    sounds: Res<CarSounds>,
    settings: Res<Settings>,
    listener: Res<Listener>,
    (mut cars, event): (Query<(Entity, &Transform, &mut Health, &DrivenCar, &RaceProgress, &mut Perks, &mut Inventory)>, Res<TruckEvent>),
    parts: Query<(Entity, &CarPart, &Parent)>,
    children: Query<&Children>,
    mut torn_q: Query<&mut TornVoxels>,
    mesh_q: Query<&GlobalTransform, With<Mesh3d>>,
    trailing: Query<(Entity, &Transform, &MeshMaterial3d<StandardMaterial>, &LooseVoxel), With<Trailing>>,
    // par voiture : (décompte, voxels enchaînés, temps sans soins)
    mut state: Local<HashMap<Entity, (f32, u32, f32)>>,
) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    for (car, car_tf, mut health, driven, race, mut perks, mut inv) in &mut cars {
    let slot = driven.slot;
    // (Survie 2 : ils se vendent, en zone rouge seulement)
    let sells = shop_on();
    let open = !sells || can_sell(slot, race.zone);
    // (vente d'un coup : tenir assez longtemps, puis tout le sac part ensemble)
    let hold = if sells { SHOP_SELL_HOLD.get() } else { 0.0 };
    let (timer, streak, idle) = state.entry(car).or_insert((hold, 0, 0.0));
    if !health.healing || !open {
        if hold > 0.0 {
            *timer = hold;
        }
        *idle += dt;
        if *idle > 1.0 {
            *streak = 0;
        }
        continue;
    }
    *idle = 0.0;
    if sells && !trailing.iter().any(|(_, _, _, lv)| lv.owner == car) {
        *timer = hold;
        continue;
    }
    if sells {
        perks.selling();
    }
    *timer -= dt;
    if *timer > 0.0 {
        continue;
    }
    let bag: Vec<_> = trailing.iter().filter(|(_, _, _, lv)| lv.owner == car).take(if hold > 0.0 { usize::MAX } else { 1 }).collect();
    if bag.is_empty() {
        continue;
    }
    let meshes: Vec<Entity> = parts
        .iter()
        .filter(|(_, part, parent)| parent.get() == car && part.kind.is_sheet_metal())
        .flat_map(|(e, _, _)| children.iter_descendants(e).collect::<Vec<_>>())
        .filter(|e| mesh_q.get(*e).is_ok())
        .collect();
    let Some(&first) = meshes.first() else { continue };
    let count = bag.len();
    let mut sold = 0;
    for (i, (voxel, voxel_tf, mat, _)) in bag.into_iter().enumerate() {
        // (tout un sac : ils s'envolent l'un après l'autre, pour l'œil seulement)
        let wait = -(i as f32 / count as f32) * BAG_FLIGHT / REPAIR_FLIGHT.get();
        // un trou à reboucher (le plus haut d'abord), sinon le voxel se fond dans la caisse
        let mut target: Option<(Entity, TornCell)> = None;
        for &m in &meshes {
            let Ok(mut torn) = torn_q.get_mut(m) else { continue };
            if let Some(best) = torn
                .0
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.center.y.partial_cmp(&b.1.center.y).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(i, _)| i)
            {
                target = Some((m, torn.0.swap_remove(best)));
                break;
            }
        }
        let (mesh_e, to, tris) = match target {
            Some((m, cell)) => (m, cell.center, cell.tris),
            None => (first, Vec3::new(0.0, 0.9, 0.0), Vec::new()),
        };
        let Ok(mesh_gt) = mesh_q.get(mesh_e) else { continue };
        let from = mesh_gt.affine().inverse().transform_point3(voxel_tf.translation);
        let mat = mat.0.clone();
        commands.entity(voxel).despawn_recursive();
        commands.entity(mesh_e).with_children(|p| {
            p.spawn((
                Mesh3d(fx.voxel_mesh.clone()),
                MeshMaterial3d(mat),
                Transform::from_translation(from),
                RegenVoxel { tris, from, to, t: wait },
            ));
        });
        // chaque voxel rapporté vaut un PV
        // (Survie 2, voiture intacte : seulement de l'or)
        if !sells || health.hp < MAX_HP.get() {
            health.heal_credit += HP_PER_VOXEL.get() * (1.0 + perk(slot, Stat::HealGain));
        }
        if sells {
            perks.earn(SHOP_GOLD.get() * (1.0 + perk(slot, Stat::SellGold)) * event.reward());
        }
        sold += 1;
    }
    if sold == 0 {
        continue;
    }
    if sells && (hold > 0.0 || *streak == 0) {
        perks.sold();
    }
    if hold > 0.0 {
        // les soins arrivent avec l'or, sans attendre sur le plateau
        let hp = (health.heal_credit + 1e-3).floor();
        health.heal_credit = (health.heal_credit - hp).max(0.0);
        health.mend(hp as i32);
    }
    // grosse vente : pourboire et booster offert (voxel par voxel : au n-ième d'affilée)
    let big = SHOP_BIG_SALE.get().max(1) as u32;
    if sells && if hold > 0.0 { sold >= big } else { *streak + 1 == big } {
        let tip = perk(slot, Stat::Tip) * event.reward();
        if tip > 0.0 {
            perks.earn(tip);
        }
        if active_mode().rules.items.allows(ItemKind::Booster) {
            inv.gift_booster((perk(slot, Stat::SaleBoost) * event.reward()).round() as u8);
        }
    }
    let gain = settings.sfx_gain() * listener.gain_at(car_tf.translation) * listener.heal_gain(car);
    if gain > 0.01 {
        commands.spawn((
            AudioPlayer::new(sounds.repair.clone()),
            PlaybackSettings::DESPAWN
                .with_volume(Volume::new(0.45 * gain))
                .with_speed(1.0 + (*streak as f32 * 0.04).min(0.9)),
        ));
    }
    *streak += 1;
    *timer = if hold > 0.0 { hold } else if sells { SHOP_SELL_TIME.get() } else { VOXEL_CONSUME_INTERVAL.get() };
    }
}

/// Voiture remise à neuf : soins jusqu'à 100 PV, ou réapparition après une
/// vie perdue. Elle redevient complètement neuve (pièces, voxels, bosses),
/// son sac de voxels est vidé, tous ses résidus disparaissent de la piste, et
/// elle brille une seconde d'un éclat vert.
pub(crate) fn full_restore(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    fx: Res<FxAssets>,
    mut respawned: EventReader<VehicleRespawned>,
    mut cars: Query<(Entity, &Transform, &CarModel, &mut Health, &mut CarDamage), With<DrivenCar>>,
    mut seed: Local<u32>,
) {
    let respawned: Vec<Entity> = respawned.read().map(|r| r.entity).collect();
    for (car, tf, model, mut health, mut dmg) in &mut cars {
    let respawn = respawned.contains(&car);
    if !respawn && !health.just_restored {
        continue;
    }
    health.just_restored = false;
    health.voxels_lost = 0;
    health.heal_credit = 0.0;
    // comme neuve : apparence reconstruite (voir `apply_damage_mask`)
    dmg.mask = 0;
    dmg.reset = true;
    dmg.wrecked |= respawn;
    // (le sac et tous les débris de la voiture sont retirés de la piste par
    // `apply_damage_mask`, au moment où elle est reconstruite à neuf)
    // Éclat vert : une enveloppe lumineuse qui épouse la voiture, gonfle et
    // s'éteint, et une gerbe d'étincelles vertes
    let glow = materials.add(StandardMaterial {
        base_color: Color::srgba(0.3, 1.0, 0.4, 0.5),
        emissive: LinearRgba::rgb(2.0, 14.0, 4.0),
        alpha_mode: AlphaMode::Add,
        unlit: true,
        ..default()
    });
    let dims = car_dims(model.0);
    commands
        .spawn((
            *tf,
            Visibility::default(),
            RestoreGlow { car, age: 0.0, material: glow.clone() },
        ))
        .with_children(|p| {
            for (c, half, is_wheel) in dims.collision_boxes() {
                if is_wheel {
                    continue;
                }
                p.spawn((Mesh3d(meshes.add(Cuboid::from_size(half * 2.0))), MeshMaterial3d(glow.clone()), Transform::from_translation(c)));
            }
        });
    let spark = materials.add(StandardMaterial {
        base_color: Color::srgb(0.4, 1.0, 0.5),
        emissive: LinearRgba::rgb(3.0, 12.0, 4.0),
        unlit: true,
        ..default()
    });
    for k in 0..28 {
        let a = k as f32 / 28.0 * TAU + rand01(&mut seed) * 0.3;
        let dir = Vec3::new(a.cos(), 0.4 + rand01(&mut seed) * 1.2, a.sin()).normalize();
        commands.spawn((
            Mesh3d(fx.spark_mesh.clone()),
            MeshMaterial3d(spark.clone()),
            Transform::from_translation(tf.translation + Vec3::Y * 0.8),
            Spark { age: 0.0, life: 0.4 + rand01(&mut seed) * 0.4, vel: dir * (5.0 + rand01(&mut seed) * 4.0) },
        ));
    }
    }
}

/// Éclat vert d'une voiture remise à neuf
#[derive(Component)]
pub(crate) struct RestoreGlow {
    pub(crate) car: Entity,
    pub(crate) age: f32,
    pub(crate) material: Handle<StandardMaterial>,
}

/// L'éclat suit la voiture, gonfle doucement et s'éteint en une seconde
pub(crate) fn animate_restore_glow(
    time: Res<Time<Real>>,
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    cars: Query<&Transform, Without<RestoreGlow>>,
    mut q: Query<(Entity, &mut RestoreGlow, &mut Transform)>,
) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut g, mut tf) in &mut q {
        g.age += dt;
        let t = g.age / RESTORE_GLOW_TIME.get();
        if t >= 1.0 {
            materials.remove(&g.material);
            commands.entity(e).despawn_recursive();
            continue;
        }
        if let Ok(car_tf) = cars.get(g.car) {
            *tf = *car_tf;
        }
        // deux battements, de plus en plus faibles
        let pulse = 1.0 + 0.5 * (t * TAU * 2.0).sin().max(0.0);
        let fade = (1.0 - t).powf(1.5);
        tf.scale = Vec3::splat(1.04 + 0.12 * t);
        if let Some(m) = materials.get_mut(&g.material) {
            m.base_color = Color::srgba(0.3, 1.0, 0.4, 0.5 * fade);
            m.emissive = LinearRgba::rgb(2.0, 14.0, 4.0) * (fade * pulse);
        }
    }
}
