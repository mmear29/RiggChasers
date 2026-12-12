//! Caméra à la troisième personne.

use crate::*;

pub(crate) fn camera_follow(
    time: Res<Time>,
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
    let target = car.translation + Quat::from_rotation_y(yaw) * Vec3::new(0.0, 4.5, 10.0);
    let k = 1.0 - (-10.0 * time.delta_secs()).exp();
    cam.translation = cam.translation.lerp(target, k);
    cam.look_at(car.translation + Vec3::Y * 1.2, Vec3::Y);
}

pub(crate) struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, camera_follow.in_set(GameSet::Camera));
    }
}
