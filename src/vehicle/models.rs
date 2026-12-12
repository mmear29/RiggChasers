//! Les modèles de voitures : dimensions physiques et fichiers voxel.

use crate::*;

// ───────────────────────── Modèles de voitures ─────────────────────────
// 0 = voiture d'origine (formes simples), 1..3 = voitures voxel modélisées
// dans Blender et exportées en .glb (caisse + une roue, réutilisée 4 fois).

/// Placement des roues d'un modèle voxel, dans le repère de la voiture
pub(crate) struct VoxelCarDef {
    pub(crate) file: &'static str,
    pub(crate) wheel_x: f32,  // écart latéral des roues (±)
    pub(crate) wheel_y: f32,  // hauteur du centre des roues (= leur rayon)
    pub(crate) front_z: f32,  // position des roues avant (avant = -z)
    pub(crate) rear_z: f32,
}

/// Dimensions PHYSIQUES d'un modèle de voiture : elles doivent coller à son
/// apparence, sinon la caisse affichée peut s'enfoncer dans le sol ou le
/// plateau du camion alors que la physique la croit encore au-dessus.
pub(crate) struct CarDims {
    pub(crate) wheel_r: f32,
    /// (x, z) des roues : avant-gauche, avant-droite, arrière-gauche, arrière-droite
    pub(crate) wheels: [(f32, f32); 4],
    /// Hauteur du centre de gravité
    pub(crate) com_y: f32,
    /// Caisse : demi-largeur, bas, haut, avant (z), arrière (z)
    pub(crate) body: (f32, f32, f32, f32, f32),
    /// Toit : demi-largeur, hauteur, avant (z), arrière (z)
    pub(crate) roof: (f32, f32, f32, f32),
}

impl CarDims {
    /// Les 18 points de la caisse qui peuvent toucher le sol : coins bas et
    /// hauts, milieux des flancs, dessous (pour qu'une voiture à cheval sur un
    /// bord soit bien portée), et coins du toit
    pub(crate) fn body_points(&self) -> [Vec3; BODY_POINT_COUNT] {
        let (hw, bot, top, zf, zr) = self.body;
        let (rw, ry, rf, rr) = self.roof;
        let zm = (zf + zr) / 2.0;
        [
            Vec3::new(-hw, bot, zm),
            Vec3::new(hw, bot, zm),
            Vec3::new(0.0, bot, zf),
            Vec3::new(0.0, bot, zr),
            Vec3::new(-hw, top, zm),
            Vec3::new(hw, top, zm),
            Vec3::new(-hw, bot, zf),
            Vec3::new(hw, bot, zf),
            Vec3::new(-hw, bot, zr),
            Vec3::new(hw, bot, zr),
            Vec3::new(-hw, top, zf),
            Vec3::new(hw, top, zf),
            Vec3::new(-hw, top, zr),
            Vec3::new(hw, top, zr),
            Vec3::new(-rw, ry, rf),
            Vec3::new(rw, ry, rf),
            Vec3::new(-rw, ry, rr),
            Vec3::new(rw, ry, rr),
        ]
    }
}

pub(crate) fn car_dims(model: u8) -> CarDims {
    let wheels = |x: f32, zf: f32, zr: f32| [(-x, zf), (x, zf), (-x, zr), (x, zr)];
    match model {
        // Bolide : bas, roues de 0,45 m
        1 => CarDims {
            wheel_r: 0.45,
            wheels: wheels(0.825, -1.2, 1.35),
            com_y: 0.45,
            body: (0.85, 0.15, 0.75, -2.1, 2.1),
            roof: (0.65, 1.2, -0.6, 0.75),
        },
        // 4x4 : haut, grosses roues de 0,6 m, centre de gravité plus haut
        2 => CarDims {
            wheel_r: 0.6,
            wheels: wheels(0.9, -1.2, 1.35),
            com_y: 0.7,
            body: (0.9, 0.3, 1.2, -2.35, 2.25),
            roof: (0.75, 1.8, -0.9, 0.3),
        },
        // Taxi : court et haut
        3 => CarDims {
            wheel_r: 0.45,
            wheels: wheels(0.75, -0.9, 1.05),
            com_y: 0.6,
            body: (0.75, 0.15, 0.9, -1.65, 1.65),
            roof: (0.6, 1.7, -0.75, 1.05),
        },
        // Voiture d'origine
        _ => CarDims {
            wheel_r: WHEEL_RADIUS,
            wheels: wheels(0.95, -1.2, 1.2),
            com_y: COM_Y,
            body: (0.9, 0.4, 1.0, -1.8, 1.8),
            roof: (0.7, 1.45, -0.6, 1.0),
        },
    }
}

/// Scènes glTF chargées pour les voitures voxel (caisse et roue de chaque modèle)
#[derive(Resource)]
pub(crate) struct CarModels {
    pub(crate) bodies: Vec<Handle<Scene>>,
    pub(crate) wheels: Vec<Handle<Scene>>,
}

/// Modèle choisi au menu de départ (None tant que le joueur n'a pas choisi)
#[derive(Resource, Default)]
pub(crate) struct CarChoice(pub(crate) Option<u8>);

/// Modèle affiché par une voiture (pour la changer si le joueur en choisit un autre)
#[derive(Component)]
pub(crate) struct CarModel(pub(crate) u8);
