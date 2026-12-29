//! Les modèles de voitures : dimensions physiques et fichiers voxel.

use crate::*;

// ───────────────────────── Modèles de voitures ─────────────────────────
// Chaque voiture est décrite par un fichier (voir `content/car.rs`) : la
// voiture d'origine (formes simples) ou une voiture voxel modélisée dans
// Blender et exportée en .glb, en pièces (+ une roue, réutilisée 4 fois).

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
    /// Bas des porte-à-faux avant et arrière (devant les roues avant, derrière
    /// les roues arrière) : relevé comme un vrai pare-chocs, pour que la
    /// voiture puisse attaquer une rampe sans que son nez ne tape dedans
    pub(crate) fn overhang_bottom(&self) -> f32 {
        self.body.1.max(self.wheel_r * 0.85)
    }

    /// Boîtes de collision dans le repère de la voiture (origine au sol, sous
    /// le centre) : (centre, demi-tailles, est-ce une roue ?)
    pub(crate) fn collision_boxes(&self) -> [(Vec3, Vec3, bool); 8] {
        let (hw, bot, top, zf, zr) = self.body;
        let (rw, ry, rf, rr) = self.roof;
        let ob = self.overhang_bottom();
        // dessous de caisse entre les essieux : pas plus bas que ça (le bas
        // des modèles voxel, c'est surtout les passages de roues)
        let bot = bot.max(self.wheel_r * 0.55);
        let front_axle = self.wheels[0].1;
        let rear_axle = self.wheels[2].1;
        let boxed = |x: f32, y0: f32, y1: f32, z0: f32, z1: f32| {
            let (z0, z1) = (z0.min(z1), z0.max(z1));
            (Vec3::new(0.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0), Vec3::new(x, (y1 - y0).max(0.05) / 2.0, (z1 - z0).max(0.05) / 2.0), false)
        };
        let wheel = |k: usize| {
            let (x, z) = self.wheels[k];
            let r = self.wheel_r;
            (Vec3::new(x, r, z), Vec3::new(0.14, r * 0.95, r * 0.95), true)
        };
        [
            boxed(hw, bot, top, front_axle, rear_axle), // entre les essieux
            boxed(hw, ob, top, zf, front_axle),         // avant
            boxed(hw, ob, top, rear_axle, zr),          // arrière
            boxed(rw, top, ry, rf, rr),                 // toit
            wheel(0),
            wheel(1),
            wheel(2),
            wheel(3),
        ]
    }

    pub(crate) fn body_points(&self) -> [Vec3; BODY_POINT_COUNT] {
        let (hw, bot, top, zf, zr) = self.body;
        let (rw, ry, rf, rr) = self.roof;
        let zm = (zf + zr) / 2.0;
        // pare-chocs relevés (voir `overhang_bottom`)
        let ob = self.overhang_bottom();
        [
            Vec3::new(-hw, bot, zm),
            Vec3::new(hw, bot, zm),
            Vec3::new(0.0, ob, zf),
            Vec3::new(0.0, ob, zr),
            Vec3::new(-hw, top, zm),
            Vec3::new(hw, top, zm),
            Vec3::new(-hw, ob, zf),
            Vec3::new(hw, ob, zf),
            Vec3::new(-hw, ob, zr),
            Vec3::new(hw, ob, zr),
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

// (le gabarit de chaque voiture vient de son fichier : voir `content/car.rs`)

/// Scènes glTF chargées pour les voitures voxel (caisse et roue de chaque modèle)
#[derive(Resource)]
pub(crate) struct CarModels {
    /// Roue de chaque voiture (index = numéro de modèle ; None : voiture simple)
    pub(crate) wheels: Vec<Option<Handle<Scene>>>,
    /// Pièces détachables de chaque voiture voxel (dans l'ordre de
    /// `PartKind::ALL` ; rien pour celles qu'elle n'a pas)
    pub(crate) parts: Vec<Option<[Option<Handle<Scene>>; 9]>>,
}

/// Modèle choisi au menu de départ (None tant que le joueur n'a pas choisi)
#[derive(Resource, Default)]
pub(crate) struct CarChoice(pub(crate) Option<u8>);

/// Modèle affiché par une voiture (pour la changer si le joueur en choisit un autre)
#[derive(Component)]
#[require(EmoteFx)]
pub(crate) struct CarModel(pub(crate) u8);
