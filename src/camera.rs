//! Caméra à la troisième personne. Clic droit maintenu + souris : on tourne
//! autour de la voiture (comme dans Blender) ; l'angle choisi est gardé,
//! la touche C (ou le clic molette) remet la caméra derrière la voiture.
//!
//! Vue de haut (touche V, ou Paramètres > Général) : la voiture au milieu de
//! l'image, le terrain autour ; chaque joueur choisit la sienne.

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
/// (2e valeur : vue de haut ; 3e : elle tourne avec la voiture)
pub(crate) struct CameraOrbits([CameraOrbit; MAX_SEATS], [bool; MAX_SEATS], [bool; MAX_SEATS]);

impl CameraOrbits {
    /// Ce joueur a-t-il choisi la vue de haut ?
    pub(crate) fn top(&self, n: usize) -> bool {
        self.1[n]
    }

    /// Place de la caméra par rapport à une voiture de cap `yaw`, dans le
    /// repère où elle est à plat (vue du joueur `n`)
    pub(crate) fn offset(&self, n: usize, yaw: f32) -> Vec3 {
        let (pitch, distance) = self.0[n].view();
        let (sp, cp) = pitch.sin_cos();
        Quat::from_rotation_y(yaw + self.0[n].yaw) * Vec3::new(0.0, sp, cp) * distance
    }
}

/// Hauteur et recul de la caméra (téléphone couché : les siens, pour que les
/// pouces et les boutons ne cachent pas l'action)
fn seat_back() -> (f32, f32) {
    if touch_landscape() { (TOUCH_CAM_HEIGHT.get(), TOUCH_CAM_BACK.get()) } else { (CAM_HEIGHT.get(), CAM_BACK.get()) }
}

impl CameraOrbit {
    /// Hauteur de vue (rad au-dessus de l'horizon) et distance à la voiture
    fn view(&self) -> (f32, f32) {
        let (h, b) = seat_back();
        ((h.atan2(b) + self.pitch).clamp(-0.15, 1.45), (h * h + b * b).sqrt().max(0.5))
    }
}

/// Champ de vision (rad, en hauteur) d'une image de cette forme
fn lens_fov(aspect: f32) -> f32 {
    // (moitié d'écran très large : le champ de vision en largeur est limité,
    // sinon tout paraît petit et étiré sur les bords)
    let limit = 2.0 * ((LOCAL_FOV_MAX.get().to_radians() * 0.5).tan() / aspect).atan();
    let fov = if touch_landscape() { TOUCH_CAM_FOV.get() } else { CAM_FOV.get() };
    fov.to_radians().min(limit)
}

/// Vue de haut : le point `seen` au milieu, le haut de l'image vers `yaw`
/// (0 : le nord), et `span` m de terrain sur le petit côté de l'image
fn from_the_top(seen: Vec3, yaw: f32, span: f32, aspect: f32) -> Transform {
    let rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-TOP_PITCH.get().clamp(45.0, 90.0).to_radians());
    let distance = span * 0.5 / (lens_fov(aspect) * 0.5).tan() / aspect.min(1.0);
    Transform { translation: seen + rotation * Vec3::Z * distance, rotation, scale: Vec3::ONE }
}

/// Clic droit maintenu : la souris fait tourner la caméra (curseur caché et
/// bloqué pendant ce temps, pour tourner sans fin)
pub(crate) fn camera_orbit_input(
    mouse: Res<ButtonInput<MouseButton>>,
    (usual, mut play, mut controls, time): (Res<Actions>, ResMut<LocalPlay>, ResMut<Controls>, Res<Time<Real>>),
    screen: Res<State<AppState>>,
    mut motion: EventReader<MouseMotion>,
    mut orbits: ResMut<CameraOrbits>,
    mut window: Query<&mut Window, With<PrimaryWindow>>,
    mut touch: ResMut<TouchState>,
) {
    let finger = std::mem::take(&mut touch.orbit);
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
    // changer de vue : le choix est gardé (joueurs locaux : le temps de ces parties)
    for n in 0..play.seats.len().max(1) {
        if playing && play.actions(&usual, n as u8).just(Action::View) {
            if let Some(s) = play.seats.get_mut(n) {
                s.controls.top_view = !s.controls.top_view;
            } else {
                controls.top_view = !controls.top_view;
                controls.save();
            }
        }
        // téléphone, bouton « VUE » : recentre la caméra si on l'a tournée, sinon change de vue
        let turned = orbits.0[n].yaw != 0.0 || orbits.0[n].pitch != 0.0;
        if playing && n == 0 && touch_on() && !turned && usual.just(Action::CameraReset) {
            controls.top_view = !controls.top_view;
            controls.save();
        }
        let own = play.seats.get(n).map_or(&*controls, |s| &s.controls);
        let top = own.top_view;
        if orbits.2[n] != own.top_turns {
            orbits.2[n] = own.top_turns;
        }
        if orbits.1[n] != top {
            (orbits.0[n], orbits.1[n]) = (CameraOrbit::default(), top);
        }
    }
    if !playing {
        return;
    }
    let base = seat_back().0.atan2(seat_back().1);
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
        let delta = if n == 0 && finger != Vec2::ZERO { finger } else { delta };
        if (dragging && mouse_seat == Some(n)) || (n == 0 && finger != Vec2::ZERO) {
            orbit.yaw -= delta.x * CAMERA_ORBIT_SENSITIVITY.get();
            orbit.pitch = (base + orbit.pitch + delta.y * CAMERA_ORBIT_SENSITIVITY.get()).clamp(-0.15, 1.45) - base;
        }
    }
}

/// Départ : la caméra descend du ciel (`t` = 0, tout le circuit vu d'en haut)
/// jusqu'à sa place `end` (`t` = 1), d'où elle regarde le point `seen`
fn from_the_sky(t: f32, end: Transform, seen: Vec3, (lo, hi): (Vec2, Vec2), fov: f32, aspect: f32) -> Transform {
    // départ et arrivée en douceur (vitesse et accélération nulles aux bouts)
    let s = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    // à la verticale, le haut de l'image dans le sens de la voiture : la
    // caméra n'a plus qu'à se redresser, sans tourner
    let ahead = end.rotation * (Vec3::NEG_Z + Vec3::Y);
    let yaw = (-ahead.x).atan2(-ahead.z);
    let above = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-FRAC_PI_2);
    // assez haut pour que tout le circuit tienne dans l'image
    let half = (hi - lo) * 0.5;
    let (sin, cos) = (yaw.sin().abs(), yaw.cos().abs());
    let (wide, high) = (half.x * cos + half.y * sin, half.x * sin + half.y * cos);
    let near = end.translation.distance(seen).max(0.5);
    let far = ((wide / aspect).max(high) / (fov * 0.5).tan() * START_SKY.get()).max(near);
    // la distance baisse d'une même part à chaque instant (vitesse régulière à
    // l'œil), et le point visé glisse d'autant du circuit vers la voiture
    let distance = far * (near / far).powf(s);
    let left = (distance - near) / (far - near).max(0.001);
    let middle = (lo + hi) * 0.5;
    let aim = seen.lerp(Vec3::new(middle.x, seen.y, middle.y), left);
    let rotation = above.slerp(end.rotation, s);
    Transform { translation: aim + rotation * Vec3::Z * distance, rotation, scale: end.scale }
}

/// Où en est une vue : son choix, depuis quand (s), et en vue de haut la
/// hauteur de la voiture, le recul et le sens de l'image, tous adoucis
#[derive(Default, Clone, Copy)]
pub(crate) struct Followed {
    top: Option<bool>,
    since: f32,
    y: f32,
    zoom: f32,
    yaw: f32,
}

#[allow(clippy::type_complexity)]
pub(crate) fn camera_follow(
    time: Res<Time<Real>>,
    (orbits, views): (Res<CameraOrbits>, Res<Views>),
    ground: Res<Ground>,
    cars: Query<(&Transform, Option<&VehicleBody>), (Or<(With<DrivenCar>, With<RemoteCar>)>, Without<Camera3d>)>,
    truck: Query<&Transform, (With<Truck>, Without<Camera3d>)>,
    mut cams: Query<(&PlayerView, &mut Transform, &Camera, &Projection), With<Camera3d>>,
    (loading, victory, sandbox): (Res<crate::ui::loading::Loading>, Res<Victory>, Res<crate::sandbox::Sandbox>),
    mut followed: Local<[Followed; MAX_SEATS]>,
) {
    let descent = loading.descent();
    let whole = in_sandbox();
    for (view, mut cam, lens, projection) in &mut cams {
        // bac à sable : vu du ciel, immobile
        if whole {
            if let (Projection::Perspective(p), Some(s)) = (projection, lens.logical_viewport_size()) {
                *cam = crate::sandbox::from_above(&layout(), sandbox.room, p.fov, s.x / s.y.max(1.0));
            }
            continue;
        }
        // danse du vainqueur : elle passe d'un coup au podium (en glissant, elle
        // traverserait des voitures) et tourne lentement autour
        let aspect = lens.logical_viewport_size().map_or(1.0, |s| s.x / s.y.max(1.0));
        if let Some((eye, seen)) = victory.shot(aspect) {
            let eye = eye.with_y(eye.y.max(ground_height_at(&ground, eye.x, eye.z) + CAM_FLOOR.get()));
            cam.translation = eye;
            cam.look_at(seen, Vec3::Y);
            continue;
        }
        let n = view.0 as usize % MAX_SEATS;
        // (changement de vue : `turn`, part du chemin qui reste à faire cette image)
        let dt = time.delta_secs();
        let top = orbits.top(n) && matches!(views.0[n], Watch::Car(..));
        let state = &mut followed[n];
        let fresh = descent.is_some() || state.top.is_none();
        if state.top.replace(top) != Some(top) {
            state.since = 0.0;
        }
        let ease = |t: f32| {
            let x = (t / TOP_SWITCH.get().max(0.001)).clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let done = ease(state.since);
        state.since = if fresh { f32::MAX } else { (state.since + dt).min(1.0e6) };
        let turn = if done >= 1.0 || fresh { 1.0 } else { (ease(state.since) - done) / (1.0 - done) };
        let before = *cam;
        let (target, offset, look, aside) = match views.0[n] {
            Watch::Nothing => continue,
            Watch::Car(e, _) => {
                let Ok((car, body)) = cars.get(e) else { continue };
                // La caméra ne suit que le cap de la voiture (pas son tangage ni son
                // roulis) : elle reste droite même quand la voiture fait des tonneaux.
                let f = car.rotation * Vec3::NEG_Z;
                let yaw = if f.x.abs() + f.z.abs() > 0.05 { (-f.x).atan2(-f.z) } else { 0.0 };
                if top {
                    let speed = body.map_or(0.0, |b| b.vel.xz().length()) / 30.0;
                    // (sinon l'image garde le même sens ; elle y revient en douceur)
                    let yaw = if orbits.2[n] { yaw } else { 0.0 };
                    if fresh || done == 0.0 {
                        (state.y, state.zoom, state.yaw) = (car.translation.y, speed, yaw);
                    }
                    let near = |k: f32| 1.0 - (-k * dt).exp();
                    // (les bosses et les sauts ne secouent pas l'image)
                    state.y += (car.translation.y - state.y) * near(4.0);
                    state.zoom += (speed.min(2.0) - state.zoom) * near(1.5);
                    state.yaw += wrap_pi(yaw - state.yaw) * near(TOP_TURN_SPEED.get());
                    let span = TOP_SPAN.get() * (1.0 + state.zoom * TOP_SPEED_ZOOM.get());
                    let seen = car.translation.with_y(state.y);
                    let goal = from_the_top(seen, state.yaw + orbits.0[n].yaw, span, aspect);
                    *cam = if turn < 1.0 {
                        Transform { translation: before.translation.lerp(goal.translation, turn), rotation: before.rotation.slerp(goal.rotation, turn), ..goal }
                    } else {
                        goal
                    };
                    if let (Some(t), Projection::Perspective(p)) = (descent.filter(|t| *t < 1.0), projection) {
                        let lay = layout();
                        let bounds = if lay.open { (seen.xz() - lay.mid_r, seen.xz() + lay.mid_r) } else { lay.bounds };
                        *cam = from_the_sky(t, *cam, seen, bounds, p.fov, aspect);
                    }
                    continue;
                }
                (car.translation, orbits.offset(n, yaw), if touch_landscape() { TOUCH_CAM_LOOK.get() } else { CAM_LOOK_HEIGHT.get() }, 0.0)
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
        // (avant le départ, elle est tout de suite à sa place)
        let k = if descent.is_some() || turn < 1.0 { 1.0 } else { 1.0 - (-CAM_FOLLOW.get() * time.delta_secs()).exp() };
        cam.translation = cam.translation.lerp(eye, k);
        // (le camion se range à gauche de l'image : la carte est à droite)
        let side = (target - cam.translation).cross(Vec3::Y).normalize_or_zero() * aside;
        let seen = target + Vec3::Y * look + side;
        cam.look_at(seen, Vec3::Y);
        if turn < 1.0 {
            cam.translation = before.translation.lerp(cam.translation, turn);
            cam.rotation = before.rotation.slerp(cam.rotation, turn);
        }
        if let (Some(t), Projection::Perspective(p)) = (descent.filter(|t| *t < 1.0), projection) {
            // (planète : elle tient tout entière dans l'image)
            let bounds = if lay.open { (target.xz() - lay.mid_r, target.xz() + lay.mid_r) } else { lay.bounds };
            *cam = from_the_sky(t, *cam, seen, bounds, p.fov, aspect);
        }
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
            let target = lens_fov(cam.logical_viewport_size().map_or(1.0, |s| s.x / s.y.max(1.0))) + extra;
            if in_sandbox() {
                p.fov = crate::sandbox::SKY_FOV;
                continue;
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Vue de haut : la voiture est au milieu de l'image, et `span` m de
    /// terrain y tiennent, quels que soient la forme de l'image et son sens
    #[test]
    fn la_vue_de_haut_est_centree() {
        let seen = Vec3::new(12.0, 1.0, -30.0);
        for (yaw, aspect) in [(0.0_f32, 16.0 / 9.0), (2.0, 1.0), (-1.0, 0.6), (3.0, 3.5)] {
            let cam = from_the_top(seen, yaw, 40.0, aspect);
            let eye = cam.compute_matrix().inverse();
            let place = |p: Vec3| {
                let v = eye.transform_point3(p);
                let half = (lens_fov(aspect) * 0.5).tan() * -v.z;
                Vec2::new(v.x / (half * aspect), v.y / half)
            };
            assert!(place(seen).length() < 0.001);
            let right = cam.rotation * Vec3::X * 20.0;
            assert!((place(seen + right).x - 1.0 / aspect.max(1.0)).abs() < 0.01);
            // le haut de l'image est bien du côté de `yaw`
            assert!(place(seen + Quat::from_rotation_y(yaw) * Vec3::NEG_Z * 5.0).y > 0.1);
        }
    }

    /// Du ciel, tout le circuit est dans l'image ; à la fin, la caméra est
    /// exactement à sa place, et le chemin ne fait aucun saut
    #[test]
    fn la_descente_va_du_ciel_a_la_voiture() {
        let bounds = (Vec2::new(-90.0, -40.0), Vec2::new(120.0, 70.0));
        let seen = Vec3::new(100.0, 1.5, 20.0);
        let end = Transform::from_xyz(105.0, 5.0, 28.0).looking_at(seen, Vec3::Y);
        for (fov, aspect) in [(0.9_f32, 16.0 / 9.0), (0.9, 1.0), (0.6, 3.5)] {
            let at = |t: f32| from_the_sky(t, end, seen, bounds, fov, aspect);
            for corner in [Vec2::new(-90.0, -40.0), Vec2::new(120.0, -40.0), Vec2::new(-90.0, 70.0), Vec2::new(120.0, 70.0)] {
                let p = at(0.0).compute_matrix().inverse().transform_point3(Vec3::new(corner.x, 0.0, corner.y));
                let half = (fov * 0.5).tan();
                assert!(p.z < 0.0 && p.y.abs() <= -p.z * half && p.x.abs() <= -p.z * half * aspect);
            }
            assert!(at(1.0).translation.distance(end.translation) < 0.01 && at(1.0).rotation.angle_between(end.rotation) < 0.01);
            let top = at(0.0).translation.y;
            let mut last = at(0.0);
            for k in 1..=180 {
                let now = at(k as f32 / 180.0);
                assert!(now.translation.distance(last.translation) < top * 0.05 && now.translation.y > 0.5);
                last = now;
            }
        }
    }
}
