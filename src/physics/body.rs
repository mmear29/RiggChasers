//! État physique d'un véhicule : tout ce que la physique fait évoluer.
//! Porté par toute voiture simulée sur cette machine (joueur, futurs PNJ).

use crate::*;

#[derive(Component)]
pub(crate) struct VehicleBody {
    /// Vitesse du centre de gravité dans le monde
    pub(crate) vel: Vec3,
    /// Rotation complète de la voiture (tangage, roulis, lacet)
    pub(crate) rot: Quat,
    /// Vitesse de rotation (monde, rad/s)
    pub(crate) ang_vel: Vec3,
    /// Cap (lacet seul) et vitesse d'avancement le long de ce cap
    pub(crate) yaw: f32,
    pub(crate) speed: f32,
    /// Débattement de chaque roue calculé par la physique (pour l'affichage)
    pub(crate) wheel_offset: [f32; 4],
    /// Temps passé sans aucune roue au sol
    pub(crate) no_wheel_time: f32,
    /// Retournée (sur le toit ou le flanc, immobilisée)
    pub(crate) flipped: bool,
    /// Mode de contact de chaque point (caisse puis 4 roues) avec les obstacles
    pub(crate) contact_modes: [u8; BODY_POINT_COUNT + 4],
    /// Portée par le camion (vitesses mesurées par rapport à lui)
    pub(crate) on_truck: bool,
    /// Projetée par un choc au boost : son envol n'est pas bridé (s restantes)
    pub(crate) launched: f32,
    /// Ressorts à l'accélération (> 0 : l'arrière écrasé) et au freinage
    /// (< 0 : l'avant) : de combien (m), et vitesse
    pub(crate) lean: (f32, f32),
}

impl VehicleBody {
    pub(crate) fn new(yaw: f32) -> Self {
        VehicleBody {
            vel: Vec3::ZERO,
            rot: Quat::from_rotation_y(yaw),
            ang_vel: Vec3::ZERO,
            yaw,
            speed: 0.0,
            wheel_offset: [0.0; 4],
            no_wheel_time: 0.0,
            flipped: false,
            contact_modes: [CONTACT_NONE; BODY_POINT_COUNT + 4],
            on_truck: false,
            launched: 0.0,
            lean: (0.0, 0.0),
        }
    }

    /// Direction d'avancement à plat
    pub(crate) fn forward(&self) -> Vec3 {
        Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos())
    }

    /// Remet le véhicule à plat sur ses roues, à une position et un cap
    /// donnés, sans vitesse.
    pub(crate) fn place(&mut self, tf: &mut Transform, pos: Vec3, yaw: f32) {
        *self = VehicleBody { wheel_offset: self.wheel_offset, ..VehicleBody::new(yaw) };
        tf.translation = pos;
        tf.rotation = self.rot;
    }
}
