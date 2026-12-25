//! Caméra à la troisième personne. Clic droit maintenu + souris : on tourne
//! autour de la voiture (comme dans Blender) ; l'angle choisi est gardé,
//! la touche C (ou le clic molette) remet la caméra derrière la voiture.

use crate::*;
use bevy::input::mouse::MouseMotion;
use bevy::window::{CursorGrabMode, PrimaryWindow};

/// Orientation choisie autour de la voiture, par rapport à la vue normale
/// (derrière elle, à `CAM_HEIGHT` au-dessus et `CAM_BACK` en arrière)
#[derive(Default, Clone, Copy)]
pub(crate) struct CameraOrbit {
    /// Rotation autour de la voiture (rad, 0 = derrière)
    pub(crate) yaw: f32,
    /// Hauteur de vue ajoutée à la vue normale (rad)
    pub(crate) pitch: f32,
}

/// Une orientation par part d'écran (une seule, sauf en multijoueur local)
#[derive(Resource, Default)]
pub(crate) struct CameraOrbits([CameraOrbit; MAX_SEATS]);

impl CameraOrbit {
    /// Hauteur de vue (rad au-dessus de l'horizon) et distance à la voiture
    fn view(&self) -> (f32, f32) {
        let (h, b) = (CAM_HEIGHT.get(), CAM_BACK.get());
        ((h.atan2(b) + self.pitch).clamp(-0.15, 1.45), (h * h + b * b).sqrt().max(0.5))
    }
}

/// Clic droit maintenu : la souris fait tourner la caméra (curseur caché et
/// bloqué pendant ce temps, pour tourner sans fin)
pub(crate) fn camera_orbit_input(
    mouse: Res<ButtonInput<MouseButton>>,
    (usual, play, controls, time): (Res<Actions>, Res<LocalPlay>, Res<Controls>, Res<Time<Real>>),
    screen: Res<State<AppState>>,
    mut motion: EventReader<MouseMotion>,
    mut orbits: ResMut<CameraOrbits>,
    mut window: Query<&mut Window, With<PrimaryWindow>>,
) {
    let delta: Vec2 = motion.read().map(|m| m.delta).sum();
    let playing = *screen.get() == AppState::Playing;
    // le joueur à la souris (seul, ou parmi les joueurs locaux)
    let mouse_seat = if play.on() {
        play.seats.iter().position(|s| s.device == Some(LocalDevice::Keyboard))
    } else {
        (controls.device == InputDevice::KeyboardMouse).then_some(0)
    };
    let dragging = playing && mouse_seat.is_some() && mouse.pressed(MouseButton::Right);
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
    let base = CAM_HEIGHT.get().atan2(CAM_BACK.get());
    for (n, orbit) in orbits.0.iter_mut().enumerate().take(play.seats.len().max(1)) {
        let actions = play.actions(&usual, n as u8);
        if actions.just(Action::CameraReset) {
            *orbit = CameraOrbit::default();
        }
        // stick droit de la manette : tourne la caméra (≈ 2,5 tours de tête par seconde à fond)
        if actions.camera != Vec2::ZERO {
            let own = play.seats.get(n).map_or(&*controls, |s| &s.controls);
            let k = 2.5 * own.camera_speed * time.delta_secs();
            orbit.yaw -= actions.camera.x * k;
            orbit.pitch = (base + orbit.pitch - actions.camera.y * k * 0.6).clamp(-0.15, 1.45) - base;
        }
        if dragging && mouse_seat == Some(n) {
            orbit.yaw -= delta.x * CAMERA_ORBIT_SENSITIVITY.get();
            orbit.pitch = (base + orbit.pitch + delta.y * CAMERA_ORBIT_SENSITIVITY.get()).clamp(-0.15, 1.45) - base;
        }
    }
}

pub(crate) fn camera_follow(
    time: Res<Time<Real>>,
    (orbits, views): (Res<CameraOrbits>, Res<Views>),
    ground: Res<Ground>,
    cars: Query<&Transform, (Or<(With<DrivenCar>, With<RemoteCar>)>, Without<Camera3d>)>,
    truck: Query<&Transform, (With<Truck>, Without<Camera3d>)>,
    mut cams: Query<(&PlayerView, &mut Transform), With<Camera3d>>,
) {
    for (view, mut cam) in &mut cams {
        let n = view.0 as usize % MAX_SEATS;
        let (target, offset, look, aside) = match views.0[n] {
            Watch::Nothing => continue,
            Watch::Car(e, _) => {
                let Ok(car) = cars.get(e) else { continue };
                // La caméra ne suit que le cap de la voiture (pas son tangage ni son
                // roulis) : elle reste droite même quand la voiture fait des tonneaux.
                let f = car.rotation * Vec3::NEG_Z;
                let yaw = if f.x.abs() + f.z.abs() > 0.05 { (-f.x).atan2(-f.z) } else { 0.0 };
                let (pitch, distance) = orbits.0[n].view();
                let (sp, cp) = pitch.sin_cos();
                (car.translation, Quat::from_rotation_y(yaw + orbits.0[n].yaw) * Vec3::new(0.0, sp, cp) * distance, CAM_LOOK_HEIGHT.get(), 0.0)
            }
            // le camion : on tourne lentement autour
            Watch::Truck => {
                let Ok(truck) = truck.get_single() else { continue };
                // (son milieu : son repère est à l'arrière, au bout des rampes)
                let middle = ground.obstacles.first().map(TruckView::from_obstacle).map_or(truck.translation, |t| {
                    let p = t.world((t.u_tip + t.u_end) * 0.5, 0.0);
                    Vec3::new(p.x, truck.translation.y, p.y)
                });
                let turn = Quat::from_rotation_y(time.elapsed_secs() * LOCAL_TRUCK_TURN.get() + orbits.0[n].yaw);
                (middle, turn * Vec3::new(0.0, 0.6, 0.8) * LOCAL_TRUCK_DISTANCE.get(), 1.0, LOCAL_TRUCK_ASIDE.get())
            }
        };
        // Les murs de bordure ne doivent pas cacher la voiture : si la caméra
        // passerait derrière un mur, on la rapproche de la voiture (le camion,
        // vu de haut, dépasse des murs)
        let lay = layout();
        let inside = |p: Vec3| lay.wall_clamp(Vec2::new(p.x, p.z), 0.6).is_none();
        let mut scale = 1.0_f32;
        while aside == 0.0 && scale > 0.25 && !inside(target + offset * scale) {
            scale -= 0.05;
        }
        let mut eye = target + offset * scale;
        // jamais sous le sol
        let floor = ground_height_at(&ground, eye.x, eye.z) + CAM_FLOOR.get();
        eye.y = eye.y.max(floor);
        let k = 1.0 - (-CAM_FOLLOW.get() * time.delta_secs()).exp();
        cam.translation = cam.translation.lerp(eye, k);
        // (le camion se range à gauche de l'image : la carte est à droite)
        let side = (target - cam.translation).cross(Vec3::Y).normalize_or_zero() * aside;
        cam.look_at(target + Vec3::Y * look + side, Vec3::Y);
    }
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
    views: Res<Views>,
    cars: Query<(&Transform, &VehicleBody, &ActiveEffects), (With<DrivenCar>, Without<Camera3d>, Without<SpeedStreak>)>,
    mut cams: Query<(&PlayerView, &Camera, &mut Projection), (With<Camera3d>, Without<SpeedStreak>)>,
    mut streaks: Query<(Entity, &mut SpeedStreak, &mut Transform), Without<Camera3d>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut assets: Local<Option<(Handle<Mesh>, Handle<StandardMaterial>)>>,
    mut spawn_acc: Local<[f32; MAX_SEATS]>,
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
    // champ de vision : un peu plus large sous boost (en douceur, temps réel)
    for (view, cam, mut proj) in &mut cams {
        let effects = match views.0[view.0 as usize % MAX_SEATS] {
            Watch::Car(e, _) => cars.get(e).ok().map(|c| c.2),
            _ => None,
        };
        if let Projection::Perspective(p) = proj.as_mut() {
            let extra = BOOST_FOV_EXTRA.get().to_radians();
            let extra = match effects {
                Some(e) if e.boost.is_some() => extra,
                Some(e) if e.donut_kick > 0.0 => extra * 0.4,
                _ => 0.0,
            };
            // (moitié d'écran très large : le champ de vision en largeur est limité,
            // sinon tout paraît petit et étiré sur les bords)
            let wide = cam.logical_viewport_size().map_or(1.0, |s| s.x / s.y.max(1.0));
            let limit = 2.0 * ((LOCAL_FOV_MAX.get().to_radians() * 0.5).tan() / wide).atan();
            let target = CAM_FOV.get().to_radians().min(limit) + extra;
            let k = 1.0 - (-CAM_FOV_SMOOTH.get() * real.delta_secs()).exp();
            p.fov += (target - p.fov) * k;
        }
    }
    // traits de vitesse
    for (n, view) in views.0.iter().enumerate() {
        // (ceux qui regardent la voiture d'un autre n'en ajoutent pas)
        let Watch::Car(car, _) = view else { continue };
        if views.0[..n].contains(view) || dt <= 0.0 {
            continue;
        }
        if let Some((car_tf, body, _)) = cars.get(*car).ok().filter(|(_, _, e)| e.boost.is_some() || e.donut_kick > 0.0) {
            let spawn_acc = &mut spawn_acc[n];
            *spawn_acc += dt * BOOST_STREAKS_PER_SEC.get();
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
        app.init_resource::<CameraOrbits>()
            .add_systems(Update, (camera_orbit_input, camera_follow, boost_fx).chain().in_set(GameSet::Camera));
    }
}
