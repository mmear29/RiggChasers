//! Affichage des objets posés ou en vol.

use crate::fx::volutes::{Volute, JETS};
use crate::items::mine_model::MineModel;
use crate::vehicle::exhaust::flicker;
use crate::*;

/// Une roquette en vol (affichage) : son modèle, la distance parcourue (elle
/// tourne sur elle-même en avançant), sa dernière position et celle de sa
/// tuyère (pour semer la fumée tout le long du trajet)
#[derive(Component)]
pub(crate) struct RocketVisual {
    pub(crate) id: u32,
    pub(crate) style: u8,
    dist: f32,
    last: Vec3,
    pub(crate) last_nozzle: Option<Vec3>,
    pub(crate) smoke_left: f32,
}

impl RocketVisual {
    /// Planète : ses places gardées, reportées dans un autre repère
    pub(crate) fn carry(&mut self, to: impl Fn(Vec3) -> Vec3) {
        self.last = to(self.last);
        self.last_nozzle = self.last_nozzle.map(to);
    }
}

/// La flamme d'une roquette en vol : celle du booster (`vehicle/exhaust.rs`)
#[derive(Component)]
pub(crate) struct RocketFlame {
    rocket: Entity,
    /// 0 : éteinte, 1 : à fond
    heat: f32,
    phase: f32,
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

/// Affiche/retire les roquettes selon la liste
/// synchronisée dans `Net` (simulée par l'hôte, répliquée aux clients).
pub(crate) fn sync_item_visuals(
    mut commands: Commands,
    net: Res<Net>,
    ground: Res<Ground>,
    mut rocket_q: Query<(Entity, &mut RocketVisual, &mut Transform)>,
    mut seed: Local<u32>,
    time: Res<Time>,
    rocket_models: Res<RocketModels>,
    mut vanished: ResMut<VanishedRockets>,
) {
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
            }
            None => {
                // envolée ou explosée : on retient où elle était, pour ses éclats
                vanished.0.push((*tf, rv.style, 0.0));
                commands.entity(entity).despawn_recursive();
            }
        }
    }
    for r in net.rockets.iter().filter(|r| !seen_rocket.contains(&r.id)) {
        let style = (r.style as usize).min(rocket_models.models.len().saturating_sub(1));
        let Some(model) = rocket_models.models.get(style) else { continue };
        let p = Vec3::new(r.pos.x, ground.terrain.height(r.pos.x, r.pos.y) + ROCKET_HOVER.get(), r.pos.y);
        let dir = Vec3::new(r.dir.x, 0.0, r.dir.y).normalize_or(Vec3::NEG_Z);
        let rocket = commands
            .spawn((
                // (la chercheuse, plus grosse, se reconnaît de loin)
                Transform::from_translation(p).looking_to(dir, Vec3::Y).with_scale(Vec3::splat(if r.tier == 3 { HOMING_SIZE.get() } else { 1.0 })),
                Visibility::default(),
                RocketVisual { id: r.id, style: style as u8, dist: 0.0, last: p, last_nozzle: None, smoke_left: 0.0 },
            ))
            .with_children(|c| {
                c.spawn((Mesh3d(model.body.clone()), MeshMaterial3d(rocket_models.body_mat.clone()), Transform::default()));
            })
            .id();
        *seed ^= time.elapsed().subsec_micros();
        let phase = rand01(&mut seed);
        commands.spawn((
            RocketFlame { rocket, heat: 0.0, phase },
            Volute::jet((rand01(&mut seed) * JETS as f32) as u8 % JETS, phase),
            Transform::default(),
            PointLight { color: Color::srgb(1.0, 0.55, 0.2), intensity: 0.0, range: 9.0, shadows_enabled: false, ..default() },
        ));
    }
}

/// Direction de la flamme : vers l'arrière, un peu relevée (la roquette vrille,
/// pas sa flamme)
fn flame_axis(rocket: &Transform) -> Vec3 {
    let (up, back) = ROCKET_FLAME_TILT.get().to_radians().sin_cos();
    (rocket.back() * back + Vec3::Y * up).normalize_or(Vec3::Y)
}

/// Là où la flamme finit et où la fumée commence : elle ne la cache pas
pub(crate) fn flame_end(rocket: &Transform, nozzle: Vec3) -> Vec3 {
    rocket.transform_point(nozzle) + rocket.back() * ROCKET_FLAME_SIZE.get() * rocket.scale.x * 0.6
}

/// La flamme suit la tuyère de sa roquette, et disparaît avec elle
pub(crate) fn rocket_flames(
    time: Res<Time>,
    mut commands: Commands,
    models: Res<RocketModels>,
    rockets: Query<(&RocketVisual, &Transform, &Visibility), Without<RocketFlame>>,
    mut flames: Query<(Entity, &mut RocketFlame, &mut Volute, &mut Transform, &mut PointLight)>,
) {
    for (e, mut f, mut v, mut tf, mut light) in &mut flames {
        let Some((model, rocket)) = rockets.get(f.rocket).ok().filter(|r| *r.2 != Visibility::Hidden).and_then(|(r, tf, _)| Some((models.models.get(r.style as usize)?, tf))) else {
            commands.entity(e).despawn();
            continue;
        };
        f.heat = (f.heat + time.delta_secs() / 0.07).min(1.0);
        let k = f.heat * flicker(time.elapsed_secs() + f.phase);
        // (la chercheuse est plus grosse : sa flamme aussi)
        let size = ROCKET_FLAME_SIZE.get() * rocket.scale.x * (0.35 + 0.65 * k);
        v.pos = rocket.transform_point(model.nozzle);
        v.axis = flame_axis(rocket);
        v.size = (size, size);
        v.opacity = (f.heat * 2.0).min(1.0);
        tf.translation = v.pos + v.axis * size * 0.3;
        light.intensity = ROCKET_FLAME_LIGHT.get() * 1.0e6 * k * k;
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

/// Une mine posée (affichage) : voir `mine_model.rs`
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
    mut model: Local<Option<MineModel>>,
    mut beeps: EventWriter<MineBeep>,
) {
    let dt = time.delta_secs();
    // (les couleurs sont dans les maillages)
    let (body_mat, red, red_off) = mats
        .get_or_insert_with(|| {
            (
                materials.add(StandardMaterial { reflectance: 0.15, perceptual_roughness: 0.8, ..default() }),
                materials.add(StandardMaterial { emissive: LinearRgba::rgb(2.5, 0.05, 0.05), reflectance: 0.2, perceptual_roughness: 0.6, ..default() }),
                materials.add(StandardMaterial { reflectance: 0.2, perceptual_roughness: 0.6, ..default() }),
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
                let y = ground.fixed_height(m.pos.x, m.pos.y);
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
    let look = (MINE_BODY_RADIUS.get(), MINE_BUTTON_SHARE.get());
    if model.as_ref().is_none_or(|m| m.look != look) {
        *model = Some(MineModel::new(look, &mut meshes));
    }
    let Some(model) = model.as_ref() else { return };
    for m in net.mines.iter().filter(|m| !seen.contains(&m.id)) {
        let y = ground.fixed_height(m.pos.x, m.pos.y);
        commands
            .spawn((Transform::from_xyz(m.pos.x, y, m.pos.y), Visibility::default(), MineVisual { id: m.id, age: 0.0, lit: false }))
            .with_children(|p| {
                p.spawn((Mesh3d(model.body.clone()), MeshMaterial3d(body_mat.clone()), Transform::default()));
                p.spawn((Mesh3d(model.button.clone()), MeshMaterial3d(red_off.clone()), Transform::default(), MineButton));
            });
    }
}
