//! Animation des roues : suspension, rotation, braquage.

use crate::*;

/// Braquage visuel des roues avant d'une voiture (locale ou distante).
/// `last_yaw` sert aux voitures distantes, dont on déduit le braquage de la
/// vitesse à laquelle leur cap change (l'info n'est pas transmise par le réseau).
#[derive(Component)]
pub(crate) struct CarSteer {
    pub(crate) angle: f32,
    pub(crate) last_yaw: f32,
}

/// Rotation d'une roue (voitures et camion), recalculée chaque image par
/// `update_wheel_rotation` : braquage éventuel autour de l'axe vertical, puis
/// rotation autour de l'essieu selon la vitesse du véhicule.
#[derive(Component)]
pub(crate) struct WheelRot {
    /// Orientation au repos du maillage (cylindre couché pour les roues
    /// simples ; rien pour les roues voxel, déjà dans le bon sens)
    pub(crate) lying: Quat,
    /// Roue avant qui suit le volant (CarSteer du véhicule)
    pub(crate) steers: bool,
    /// Braquage fixe (roues de cabine du camion, qui tourne en rond)
    pub(crate) fixed_steer: f32,
    /// Angle de rotation accumulé autour de l'essieu
    pub(crate) spin: f32,
    pub(crate) radius: f32,
}

impl WheelRot {
    pub(crate) fn new(lying: Quat, steers: bool, radius: f32) -> Self {
        WheelRot { lying, steers, fixed_steer: 0.0, spin: 0.0, radius }
    }
}

/// Vitesse d'avancement d'un véhicule (m/s, négative en marche arrière),
/// lue par ses roues pour tourner sur leur essieu
#[derive(Component, Default)]
pub(crate) struct SpinSpeed(pub(crate) f32);

/// Une roue de voiture, avec son propre petit ressort de
/// suspension visuel (voir `update_wheel_suspension`).
#[derive(Component)]
pub(crate) struct Wheel {
    /// Décalage (x = latéral, z = avant/arrière) par rapport au centre de la voiture
    pub(crate) local_xz: Vec2,
    pub(crate) offset: f32,
    pub(crate) vel: f32,
    /// Hauteur du centre de la roue au repos (dépend du modèle de voiture)
    pub(crate) base_y: f32,
}

/// Suspension visuelle indépendante par roue.
///
/// Chaque roue connaît sa position locale (`local_xz`) sur la caisse ; on en
/// déduit sa position monde via la caisse + l'avant/droite de la voiture,
/// on échantillonne le relief à cet endroit précis (donc chaque roue "voit"
/// la bosse/le creux/la rampe du camion un peu avant ou après les autres
/// selon sa place sur la caisse), puis un ressort amorti indépendant fait
/// suivre la roue à ce relief. Le frein à main ajoute un petit "plongeon"
/// de l'avant, légèrement compensé à l'arrière.
pub(crate) fn update_wheel_suspension(
    time: Res<Time>,
    car_q: Query<&VehicleBody, (With<DrivenCar>, Without<Wheel>)>,
    remote: Query<&Transform, (With<RemoteCar>, Without<Wheel>)>,
    ground: Res<Ground>,
    mut wheel_q: Query<(&Parent, &mut Transform, &mut Wheel)>,
) {
    let dt = time.delta_secs().min(0.05);
    for (parent, mut tf, mut wheel) in &mut wheel_q {
        // Débattement calculé par la physique pour cette roue (ordre de
        // CAR_WHEELS : avant-gauche, avant-droite, arrière-gauche, arrière-droite),
        // suivi par un petit ressort purement visuel pour l'adoucir.
        let k = (if wheel.local_xz.y < 0.0 { 0 } else { 2 }) + (if wheel.local_xz.x < 0.0 { 0 } else { 1 });
        let target = if let Ok(body) = car_q.get(parent.get()) {
            body.wheel_offset[k]
        } else if let Ok(car) = remote.get(parent.get()) {
            // (joueur en réseau : la roue se pose sur le sol qu'on voit)
            let low = car.transform_point(Vec3::new(wheel.local_xz.x, 0.0, wheel.local_xz.y));
            let floor = ground_support_at_y(&ground, low.x, low.z, low.y).0;
            (floor - low.y).clamp(WHEEL_TRAVEL_MIN.get(), WHEEL_TRAVEL_MAX.get())
        } else {
            continue;
        };
        let a = WHEEL_SPRING_K.get() * (target - wheel.offset) - WHEEL_SPRING_DAMP.get() * wheel.vel;
        wheel.vel += a * dt;
        wheel.offset = (wheel.offset + wheel.vel * dt).clamp(WHEEL_TRAVEL_MIN.get(), WHEEL_TRAVEL_MAX.get());
        tf.translation.y = wheel.base_y + wheel.offset;
    }
}

/// Oriente toutes les roues : braquage (roues avant des voitures, roues de
/// cabine du camion) puis rotation autour de l'essieu (x local), d'un angle
/// égal à la distance parcourue divisée par le rayon de la roue. À l'arrêt,
/// la vitesse est nulle : les roues ne tournent pas.
/// Vitesse de rotation imposée aux roues arrière quand elles patinent
/// (donut) ; 0 = elles tournent comme les autres. Le second champ bloque les
/// roues avant (donut : frein à main serré)
#[derive(Component, Default)]
pub(crate) struct RearWheelSpin(pub(crate) f32, pub(crate) bool);

pub(crate) fn update_wheel_rotation(
    time: Res<Time>,
    vehicles: Query<(&SpinSpeed, Option<&CarSteer>, Option<&RearWheelSpin>)>,
    mut wheels: Query<(&Parent, &mut Transform, &mut WheelRot)>,
) {
    let dt = time.delta_secs().min(0.05);
    for (parent, mut tf, mut wheel) in &mut wheels {
        let Ok((speed, steer, rear_spin)) = vehicles.get(parent.get()) else { continue };
        // roues arrière (celles qui ne braquent pas) d'une voiture qui patine
        let rear_override = rear_spin.map_or(0.0, |r| r.0);
        let front_locked = rear_spin.is_some_and(|r| r.1);
        let speed = if !wheel.steers && steer.is_some() && rear_override != 0.0 {
            rear_override
        } else if wheel.steers && front_locked {
            0.0
        } else {
            speed.0
        };
        // En avançant (vers -z), le haut de la roue part vers l'avant :
        // rotation négative autour de +x
        wheel.spin = (wheel.spin - speed / wheel.radius.max(0.05) * dt).rem_euclid(TAU);
        let steer_angle = if wheel.steers { steer.map_or(0.0, |s| s.angle) } else { wheel.fixed_steer };
        tf.rotation = Quat::from_rotation_y(steer_angle) * Quat::from_rotation_x(wheel.spin) * wheel.lying;
    }
}
