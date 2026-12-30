//! Projections de boue : quand les roues patinent (donut, sortie
//! de donut, huile), quand une voiture dérape ou retombe lourdement, de
//! petites mottes de boue partent des roues. Celles qui touchent une autre
//! voiture s'y collent quelques secondes, coulent le long de la carrosserie,
//! puis tombent au sol où elles s'aplatissent et disparaissent.
//! Rien sur le béton de la zone grise ; beaucoup dans la boue de la zone rouge.
//! Option graphique « Boue : simple » (qualité basse, téléphone) ; les autres
//! boues sont dans `mud_lab.rs`.

use crate::*;

#[derive(Clone, Copy, PartialEq)]
enum MudState {
    /// En vol
    Flying,
    /// Collée sur une voiture (position locale), depuis `t` secondes
    Stuck { car: Entity, local: Vec3, t: f32 },
    /// Retombée au sol : aplatie, elle s'efface
    Splat { t: f32 },
}

#[derive(Component)]
pub(crate) struct MudBlob {
    state: MudState,
    vel: Vec3,
    size: f32,
    /// La voiture qui l'a projetée (elle ne s'y colle pas tout de suite)
    from: Entity,
    age: f32,
}

#[derive(Resource)]
pub(crate) struct MudAssets {
    mesh: Handle<Mesh>,
    mats: [Handle<StandardMaterial>; 3],
}

pub(crate) fn setup_mud(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mat = |c: Color, materials: &mut Assets<StandardMaterial>| {
        // boue mate : pas de reflet brillant
        materials.add(StandardMaterial { base_color: c, perceptual_roughness: 1.0, reflectance: 0.05, ..default() })
    };
    commands.insert_resource(MudAssets {
        mesh: meshes.add(Sphere::new(1.0).mesh().ico(1).unwrap()),
        mats: [
            mat(Color::srgb(0.17, 0.1, 0.05), &mut materials),
            mat(Color::srgb(0.12, 0.07, 0.035), &mut materials),
            mat(Color::srgb(0.23, 0.1, 0.06), &mut materials), // terre rouge
        ],
    });
}

fn spawn_blob(commands: &mut Commands, mud: &MudAssets, at: Vec3, vel: Vec3, from: Entity, seed: &mut u32) {
    let size = MUD_SIZE.get() * (0.6 + rand01(seed) * 0.8);
    let k = (rand01(seed) * 3.0) as usize % 3;
    commands.spawn((
        Mesh3d(mud.mesh.clone()),
        MeshMaterial3d(mud.mats[k].clone()),
        Transform::from_translation(at).with_scale(Vec3::splat(size)),
        MudBlob { state: MudState::Flying, vel, size, from, age: 0.0 },
        bevy::pbr::NotShadowCaster,
    ));
}

/// Les roues projettent la boue : patinage (donut, sortie de donut,
/// huile), dérapage, grosse retombée au sol, camion qui accélère, explosions
#[allow(clippy::too_many_arguments)]
pub(crate) fn spray_mud(
    time: Res<Time>,
    mut commands: Commands,
    mud: Res<MudAssets>,
    (ground, lab): (Res<Ground>, Res<super::mud_lab::MudLab>),
    (mut impacts, mut booms): (EventReader<VehicleImpact>, EventReader<BoomSound>),
    mut rollers: super::mud_lab::Rollers,
    blobs: Query<(), With<MudBlob>>,
    mut acc: Local<HashMap<Entity, f32>>,
    mut seed: Local<u32>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    // (option « Boue » : une autre est choisie)
    if lab.style != MudStyle::Old {
        impacts.clear();
        booms.clear();
        return;
    }
    let mut budget = MUD_MAX.get().saturating_sub(blobs.iter().count());
    // mollesse du sol × quantité propre à la zone (quelques gouttes dans l'herbe)
    let soft_at = |p: Vec3| {
        let w = soil_mix_at(p.xz());
        let zone = w[0] * MUD_ZONE_AMOUNT.get_arr()[0] + w[1] * MUD_ZONE_AMOUNT.get_arr()[1] + w[2] * MUD_ZONE_AMOUNT.get_arr()[2];
        (w[0] * SOIL_GREEN.get() + w[1] * SOIL_GREY.get() + w[2] * SOIL_RED.get()) * zone
    };
    let (rolling, mut falls) = rollers.list(&ground, dt);
    for r in rolling.iter().filter(|r| r.far.is_finite()) {
        // (sur le camion ou en l'air : pas de boue)
        let on: Vec<Vec3> = r.wheels.iter().filter(|w| w.1).map(|w| w.0).collect();
        let Some(first) = on.first() else { continue };
        let soft = soft_at(*first);
        // patinage (roues arrière qui tournent dans le vide) + glissade de côté
        let lateral = r.vel.dot(r.right()).abs();
        let truck = r.wide > 0.2;
        let intensity = if truck { r.power } else { r.spin.abs().min(1.0) + ((lateral - 4.0) / 8.0).clamp(0.0, 1.0) };
        if soft < 0.005 || intensity <= 0.0 {
            continue;
        }
        let a = acc.entry(r.car).or_insert(0.0);
        *a += dt * MUD_PER_SEC.get() * intensity * soft.min(1.6);
        while *a >= 1.0 && budget > 0 {
            *a -= 1.0;
            budget -= 1;
            // une des deux roues arrière, au ras du sol
            let k = (rand01(&mut seed) * on.len() as f32) as usize % on.len();
            let at = on[k] + Vec3::Y * r.wheel_r * 0.4;
            // projetée vers l'arrière de la roue, un peu vers le haut : jet serré
            let back = -r.fwd * (5.0 + rand01(&mut seed) * 4.0) * if r.spin < 0.0 { -1.0 } else { 1.0 };
            let (up0, up1) = MUD_SPREAD_UP.get();
            let out = if k == 0 { -1.0 } else { 1.0 };
            let vel = r.vel * 0.3
                + back
                + Vec3::Y * (up0 + rand01(&mut seed) * (up1 - up0))
                + r.right() * ((rand01(&mut seed) - 0.5) * 2.0 * MUD_SPREAD_SIDE.get() + out * lateral * 0.15);
            spawn_blob(&mut commands, &mud, at, vel, r.car, &mut seed);
        }
        if *a > 1.0 {
            *a = 1.0;
        }
    }
    // grosse retombée ou tonneau dans la boue : gerbe tout autour
    for hit in impacts.read() {
        if matches!(hit.kind, ImpactKind::Ground | ImpactKind::Landing) && hit.speed >= MUD_SLAM_SPEED.get() {
            falls.push(super::mud_lab::Fall { who: hit.entity, at: hit.position, speed: hit.speed });
        }
    }
    let bursts = falls.iter().map(|f| (f.who, f.at, ((f.speed - MUD_SLAM_SPEED.get()).max(0.0) + 3.0) * 2.5, 1.0));
    // explosion : une grosse gerbe
    let blasts: Vec<_> = booms.read().map(|BoomSound(p, k)| (Entity::PLACEHOLDER, *p, 85.0 * k * MUD_BOOM.get(), 1.2 + 0.9 * k)).collect();
    for (who, at, count, k) in bursts.chain(blasts) {
        let floor = ground.terrain.height(at.x, at.z);
        if at.y > floor + 1.5 {
            continue;
        }
        let n = (count * soft_at(at)) as usize;
        for _ in 0..n.min(budget) {
            budget -= 1;
            let a = rand01(&mut seed) * TAU;
            let vel = (Vec3::new(a.cos(), 0.0, a.sin()) * (2.0 + rand01(&mut seed) * 4.0) + Vec3::Y * (2.0 + rand01(&mut seed) * 3.5)) * k;
            // (explosion : elle part de sous le feu, tout autour)
            let from = if who == Entity::PLACEHOLDER { Vec3::new(a.cos(), 0.0, a.sin()) * 1.5 } else { Vec3::ZERO };
            spawn_blob(&mut commands, &mud, at + from + Vec3::Y * 0.2, vel, who, &mut seed);
        }
    }
}

/// Vol, collage sur les voitures, coulure et chute des mottes de boue
pub(crate) fn update_mud(
    time: Res<Time>,
    mut commands: Commands,
    ground: Res<Ground>,
    cars: Query<(Entity, &Transform, Option<&CarModel>), (Or<(With<DrivenCar>, With<RemoteCar>)>, Without<MudBlob>)>,
    mut blobs: Query<(Entity, &mut MudBlob, &mut Transform)>,
    mut seed: Local<u32>,
) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    let car_list: Vec<(Entity, Transform, CarDims)> =
        cars.iter().map(|(e, t, m)| (e, *t, car_dims(m.map_or(0, |m| m.0)))).collect();
    for (e, mut b, mut tf) in &mut blobs {
        b.age += dt;
        match b.state {
            MudState::Flying => {
                b.vel.y -= 9.8 * dt;
                b.vel *= (-0.4 * dt).exp(); // freinée par l'air
                tf.translation += b.vel * dt;
                let p = tf.translation;
                // touche une voiture (pas celle qui l'a projetée, au début) : collée
                let mut stuck = None;
                for (ce, ctf, dims) in &car_list {
                    if *ce == b.from && b.age < 0.4 {
                        continue;
                    }
                    let local = ctf.compute_affine().inverse().transform_point3(p);
                    let (hw, bottom, top, front, rear) = dims.body;
                    let top = top.max(dims.roof.1);
                    if local.x.abs() < hw + 0.05 && local.y > bottom && local.y < top + 0.05 && local.z > front - 0.05 && local.z < rear + 0.05 {
                        // posée sur la face la plus proche de la caisse
                        let d = [hw - local.x.abs(), top - local.y, local.z - front, rear - local.z];
                        let mut snapped = local;
                        let k = (0..4).min_by(|a, c| d[*a].total_cmp(&d[*c])).unwrap_or(0);
                        match k {
                            0 => snapped.x = local.x.signum() * (hw + 0.02),
                            1 => snapped.y = top + 0.02,
                            2 => snapped.z = front - 0.02,
                            _ => snapped.z = rear + 0.02,
                        }
                        stuck = Some((*ce, snapped));
                        break;
                    }
                }
                if let Some((car, local)) = stuck {
                    b.state = MudState::Stuck { car, local, t: 0.0 };
                    // écrasée contre la tôle
                    tf.scale = Vec3::new(b.size * 1.5, b.size * 0.6, b.size * 1.5);
                    continue;
                }
                let floor = ground_height_at(&ground, p.x, p.z);
                if p.y < floor + 0.02 {
                    tf.translation.y = floor + 0.02;
                    b.state = MudState::Splat { t: 0.0 };
                    tf.scale = Vec3::new(b.size * 1.8, b.size * 0.25, b.size * 1.8);
                }
                if b.age > 6.0 {
                    commands.entity(e).despawn();
                }
            }
            MudState::Stuck { car, mut local, t } => {
                let Some((_, ctf, dims)) = car_list.iter().find(|(c, _, _)| *c == car) else {
                    // voiture disparue : la boue tombe
                    b.state = MudState::Flying;
                    b.vel = Vec3::ZERO;
                    continue;
                };
                let t = t + dt;
                // collée un moment, puis elle coule le long de la carrosserie...
                if t > MUD_STICK_TIME.get() {
                    local.y -= MUD_DRIP_SPEED.get() * dt;
                    tf.scale.y = b.size * (0.6 + 0.6 * ((t - MUD_STICK_TIME.get()) / 1.0).min(1.0));
                }
                tf.translation = ctf.transform_point(local);
                tf.rotation = ctf.rotation;
                // ... et tombe quand elle arrive en bas de la caisse
                if local.y < dims.body.1 || t > MUD_STICK_TIME.get() + 3.0 {
                    b.state = MudState::Flying;
                    b.vel = Vec3::new(rand01(&mut seed) - 0.5, -0.5, rand01(&mut seed) - 0.5);
                    tf.scale = Vec3::splat(b.size);
                    b.age = 1.0; // (peut se recoller ailleurs)
                } else {
                    b.state = MudState::Stuck { car, local, t };
                }
            }
            MudState::Splat { t } => {
                let t = t + dt;
                if t > MUD_SPLAT_TIME.get() {
                    commands.entity(e).despawn();
                    continue;
                }
                // elle s'enfonce dans la boue en s'effaçant
                let k = 1.0 - t / MUD_SPLAT_TIME.get();
                tf.scale = Vec3::new(b.size * 1.8 * (0.5 + 0.5 * k), b.size * 0.25 * k, b.size * 1.8 * (0.5 + 0.5 * k));
                // (tombée sur la piste, elle y reste même si le camion passe)
                let p = tf.translation;
                let terrain = ground.terrain.height(p.x, p.z);
                if p.y < terrain + 0.1 {
                    tf.translation.y = terrain + 0.02 * k;
                }
                b.state = MudState::Splat { t };
            }
        }
    }
}
