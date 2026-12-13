//! Caméra à la troisième personne. Clic droit maintenu + souris : on tourne
//! autour de la voiture (comme dans Blender) ; l'angle choisi est gardé,
//! la touche C (ou le clic molette) remet la caméra derrière la voiture.

use crate::*;
use bevy::input::mouse::MouseMotion;
use bevy::window::{CursorGrabMode, PrimaryWindow};

/// Orientation choisie autour de la voiture, par rapport à « derrière elle »
#[derive(Resource)]
pub(crate) struct CameraOrbit {
    /// Rotation autour de la voiture (rad, 0 = derrière)
    pub(crate) yaw: f32,
    /// Hauteur de vue (rad au-dessus de l'horizon)
    pub(crate) pitch: f32,
    /// Distance à la voiture
    pub(crate) distance: f32,
}

impl Default for CameraOrbit {
    fn default() -> Self {
        // même vue qu'avant : 4,5 m au-dessus, 10 m derrière
        CameraOrbit { yaw: 0.0, pitch: (4.5_f32).atan2(10.0), distance: (4.5_f32 * 4.5 + 10.0 * 10.0).sqrt() }
    }
}

/// Clic droit maintenu : la souris fait tourner la caméra (curseur caché et
/// bloqué pendant ce temps, pour tourner sans fin)
pub(crate) fn camera_orbit_input(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<State<AppState>>,
    mut motion: EventReader<MouseMotion>,
    mut orbit: ResMut<CameraOrbit>,
    mut window: Query<&mut Window, With<PrimaryWindow>>,
) {
    let delta: Vec2 = motion.read().map(|m| m.delta).sum();
    let playing = *screen.get() == AppState::Playing;
    let dragging = playing && mouse.pressed(MouseButton::Right);
    if let Ok(mut w) = window.get_single_mut() {
        let grab = if dragging { CursorGrabMode::Locked } else { CursorGrabMode::None };
        if w.cursor_options.grab_mode != grab {
            w.cursor_options.grab_mode = grab;
            w.cursor_options.visible = !dragging;
        }
    }
    if !playing {
        return;
    }
    if keys.just_pressed(KeyCode::KeyC) || mouse.just_pressed(MouseButton::Middle) {
        *orbit = CameraOrbit::default();
    }
    if dragging {
        orbit.yaw -= delta.x * CAMERA_ORBIT_SENSITIVITY;
        orbit.pitch = (orbit.pitch + delta.y * CAMERA_ORBIT_SENSITIVITY).clamp(-0.15, 1.45);
    }
}

pub(crate) fn camera_follow(
    time: Res<Time<Real>>,
    orbit: Res<CameraOrbit>,
    ground: Res<Ground>,
    car: Query<&Transform, (With<LocalCar>, Without<Camera3d>)>,
    mut cam: Query<&mut Transform, With<Camera3d>>,
) {
    let (Ok(car), Ok(mut cam)) = (car.get_single(), cam.get_single_mut()) else {
        return;
    };
    // La caméra ne suit que le cap de la voiture (pas son tangage ni son
    // roulis) : elle reste droite même quand la voiture fait des tonneaux.
    let f = car.rotation * Vec3::NEG_Z;
    let yaw = if f.x.abs() + f.z.abs() > 0.05 { (-f.x).atan2(-f.z) } else { 0.0 };
    let (sp, cp) = orbit.pitch.sin_cos();
    let offset = Quat::from_rotation_y(yaw + orbit.yaw) * Vec3::new(0.0, sp, cp) * orbit.distance;
    // Les murs de bordure ne doivent pas cacher la voiture : si la caméra
    // passerait derrière un mur, on la rapproche de la voiture
    let inside = |p: Vec3| {
        let r = Vec2::new(p.x, p.z).length();
        r > INNER_R + 0.6 && r < OUTER_R - 0.6
    };
    let mut scale = 1.0_f32;
    while scale > 0.25 && !inside(car.translation + offset * scale) {
        scale -= 0.05;
    }
    let mut target = car.translation + offset * scale;
    // jamais sous le sol
    let floor = ground_height_at(&ground, target.x, target.z) + 0.5;
    target.y = target.y.max(floor);
    let k = 1.0 - (-10.0 * time.delta_secs()).exp();
    cam.translation = cam.translation.lerp(target, k);
    cam.look_at(car.translation + Vec3::Y * 1.2, Vec3::Y);
}

/// Un trait de vitesse (effet du booster) : file vers l'arrière et s'efface
#[derive(Component)]
pub(crate) struct SpeedStreak {
    age: f32,
    life: f32,
    vel: Vec3,
    len: f32,
}

/// Effet de vitesse pendant le boost : le champ de vision s'élargit et des
/// traits blancs filent autour de la voiture
pub(crate) fn boost_fx(
    time: Res<Time>,
    real: Res<Time<Real>>,
    mut commands: Commands,
    car: Query<(&Transform, &VehicleBody, &ActiveEffects), (With<LocalCar>, Without<Camera3d>, Without<SpeedStreak>)>,
    mut cam: Query<&mut Projection, (With<Camera3d>, Without<SpeedStreak>)>,
    mut streaks: Query<(Entity, &mut SpeedStreak, &mut Transform), Without<Camera3d>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut assets: Local<Option<(Handle<Mesh>, Handle<StandardMaterial>)>>,
    mut spawn_acc: Local<f32>,
    mut seed: Local<u32>,
) {
    let (mesh, mat) = assets
        .get_or_insert_with(|| {
            (
                meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
                materials.add(StandardMaterial {
                    base_color: Color::srgba(1.0, 1.0, 1.0, 0.45),
                    alpha_mode: AlphaMode::Add,
                    unlit: true,
                    ..default()
                }),
            )
        })
        .clone();
    let dt = time.delta_secs();
    let boosting = car.get_single().is_ok_and(|(_, _, e)| e.boost.is_some() || e.donut_kick > 0.0);
    // champ de vision : un peu plus large sous boost (en douceur, temps réel)
    if let Ok(mut proj) = cam.get_single_mut() {
        if let Projection::Perspective(p) = proj.as_mut() {
            let full = car.get_single().is_ok_and(|(_, _, e)| e.boost.is_some());
            let target = BOOST_FOV_BASE + if full { BOOST_FOV_EXTRA } else if boosting { BOOST_FOV_EXTRA * 0.4 } else { 0.0 };
            let k = 1.0 - (-6.0 * real.delta_secs()).exp();
            p.fov += (target - p.fov) * k;
        }
    }
    // traits de vitesse
    if dt > 0.0 && boosting {
        if let Ok((car_tf, body, _)) = car.get_single() {
            *spawn_acc += dt * BOOST_STREAKS_PER_SEC;
            let fwd = body.forward();
            let right = Vec3::new(-fwd.z, 0.0, fwd.x).normalize_or_zero();
            while *spawn_acc >= 1.0 {
                *spawn_acc -= 1.0;
                let side = rand01(&mut seed) * 2.0 - 1.0;
                let up = rand01(&mut seed);
                // autour de la voiture, plutôt devant, jamais en plein milieu de l'écran
                let lateral = side.signum() * (1.8 + side.abs() * 3.5);
                let p = car_tf.translation + fwd * (4.0 + rand01(&mut seed) * 10.0) + right * lateral + Vec3::Y * (0.2 + up * 3.0);
                let len = 1.5 + rand01(&mut seed) * 2.5;
                commands.spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_translation(p).looking_to(fwd, Vec3::Y).with_scale(Vec3::new(0.035, 0.035, len)),
                    SpeedStreak { age: 0.0, life: 0.28, vel: body.vel - fwd * 35.0, len },
                    bevy::pbr::NotShadowCaster,
                ));
            }
        }
    }
    for (e, mut s, mut tf) in &mut streaks {
        s.age += dt;
        if s.age >= s.life {
            commands.entity(e).despawn();
            continue;
        }
        tf.translation += s.vel * dt;
        let k = 1.0 - s.age / s.life;
        tf.scale = Vec3::new(0.035 * k, 0.035 * k, s.len * (0.6 + 0.4 * k));
    }
}

pub(crate) struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraOrbit>()
            .add_systems(Update, (camera_orbit_input, camera_follow, boost_fx).chain().in_set(GameSet::Camera));
    }
}
