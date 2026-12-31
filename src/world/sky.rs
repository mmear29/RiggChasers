//! Le ciel : un panorama à 360° en voxels (assets/skies/*.png, un cube dont
//! les 6 faces sont empilées), ou l'ancienne couleur unie. Chaque circuit a
//! le sien (onglet « Ciel » de l'éditeur) ; le menu de debug peut en imposer
//! un autre (réglage SKY_CHOICE).
//!
//! Les images sont dessinées par `outils/ciels.c` et `outils/ciels3d.c`. L'astre y est peint à
//! l'azimut 0 : on tourne le ciel pour qu'il soit du côté d'où vient vraiment
//! la lumière (`SUN_AZIMUTH`).

use crate::*;
use crate::fx::finish::Grade;
use bevy::core_pipeline::Skybox;
use bevy::render::render_resource::{TextureViewDescriptor, TextureViewDimension};

/// Un ciel, et la lumière qui va avec (multipliée aux réglages du soleil)
pub(crate) struct SkyDef {
    /// Nom dans le fichier du circuit (`sky`)
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    pub(crate) file: &'static str,
    /// Hauteur de l'astre (degrés) ; None : celle du réglage du soleil
    pub(crate) elevation: Option<f32>,
    pub(crate) sun: f32,
    pub(crate) sun_color: [f32; 3],
    pub(crate) ambient: f32,
    pub(crate) ambient_color: [f32; 3],
    /// Couleur du ciel vue dans les reflets du sol mouillé
    pub(crate) horizon: [f32; 3],
    /// Il fait sombre : phares allumés d'office
    pub(crate) lights: bool,
    /// Retouche des couleurs de toute l'image (fx/finish.rs)
    pub(crate) grade: Grade,
    /// Vignette et description, dans l'éditeur
    pub(crate) preview: &'static str,
    pub(crate) about: &'static str,
}

/// Les ciels ; le premier est celui des circuits qui n'en ont pas choisi
pub(crate) const SKIES: [SkyDef; 10] = [
    SkyDef { id: "jour", label: "Grand jour", file: "skies/jour.png", elevation: None, sun: 1.05, sun_color: [1.0, 0.98, 0.92], ambient: 1.0, ambient_color: [1.0, 1.0, 1.0], horizon: [0.72, 0.85, 0.95], lights: false, grade: Grade { low: [0.96, 1.0, 1.06], high: [1.03, 1.01, 0.96], contrast: 0.22, vivid: 0.08 }, preview: "skies/apercu_jour.png", about: "Vallée en fête sous un grand soleil : village, moulins, train à vapeur, montgolfières et musique de bal" },
    SkyDef { id: "couchant", label: "Coucher de soleil", file: "skies/couchant.png", elevation: Some(16.0), sun: 1.35, sun_color: [1.0, 0.70, 0.42], ambient: 1.2, ambient_color: [0.96, 0.76, 0.88], horizon: [0.95, 0.62, 0.46], lights: true, grade: Grade { low: [0.95, 0.95, 1.16], high: [1.08, 0.99, 0.9], contrast: 0.28, vivid: 0.1 }, preview: "skies/apercu_couchant.png", about: "Far West au couchant : canyon, train sur un pont en bois, ville de cow-boys, herbes qui roulent, phares allumés" },
    SkyDef { id: "nuit", label: "Ville la nuit", file: "skies/nuit.png", elevation: Some(38.0), sun: 0.28, sun_color: [0.66, 0.76, 1.0], ambient: 0.75, ambient_color: [0.6, 0.66, 1.0], horizon: [0.16, 0.19, 0.36], lights: true, grade: Grade { low: [0.86, 0.97, 1.22], high: [0.99, 1.0, 1.04], contrast: 0.28, vivid: 0.1 }, preview: "skies/apercu_nuit.png", about: "Clair de lune bleu et faible, phares allumés" },
    SkyDef { id: "apocalypse", label: "Post-apocalyptique", file: "skies/apocalypse.png", elevation: Some(17.0), sun: 1.5, sun_color: [1.0, 0.75, 0.47], ambient: 1.05, ambient_color: [0.95, 0.87, 0.80], horizon: [0.88, 0.70, 0.46], lights: true, grade: Grade { low: [0.93, 1.01, 1.06], high: [1.07, 1.0, 0.88], contrast: 0.32, vivid: 0.05 }, preview: "skies/apercu_apocalypse.png", about: "Champ de bataille : ruines en feu, hélicoptères contre chars, soleil rasant dans la poussière, marche de guerre" },
    SkyDef { id: "volcan", label: "Dans un volcan", file: "skies/volcan.png", elevation: Some(44.0), sun: 0.5, sun_color: [1.0, 0.60, 0.36], ambient: 1.05, ambient_color: [1.0, 0.62, 0.52], horizon: [0.85, 0.36, 0.16], lights: true, grade: Grade { low: [1.04, 0.94, 1.06], high: [1.07, 0.99, 0.90], contrast: 0.26, vivid: 0.03 }, preview: "skies/apercu_volcan.png", about: "Au fond du cratère : lueur rouge de la lave, phares allumés" },
    SkyDef { id: "alien", label: "Cité alien volante", file: "skies/alien.png", elevation: Some(31.0), sun: 0.75, sun_color: [1.0, 0.84, 0.92], ambient: 1.15, ambient_color: [0.78, 0.68, 1.0], horizon: [0.80, 0.50, 0.75], lights: true, grade: Grade { low: [0.96, 0.95, 1.2], high: [1.04, 0.98, 1.07], contrast: 0.22, vivid: 0.14 }, preview: "skies/apercu_alien.png", about: "Plateforme volante au-dessus des nuages : îles, soucoupes, baleines du ciel, néons, phares allumés" },
    SkyDef { id: "lune", label: "Sur la lune", file: "skies/lune.png", elevation: Some(27.0), sun: 1.05, sun_color: [1.0, 0.98, 0.94], ambient: 0.55, ambient_color: [0.66, 0.76, 1.0], horizon: [0.05, 0.06, 0.10], lights: true, grade: Grade { low: [0.92, 0.99, 1.13], high: [1.0, 1.0, 1.02], contrast: 0.36, vivid: 0.05 }, preview: "skies/apercu_lune.png", about: "Ciel noir étoilé, lever de Terre, base lunaire, phares allumés" },
    SkyDef { id: "grenier", label: "Dans le grenier", file: "skies/grenier.png", elevation: Some(48.0), sun: 0.62, sun_color: [1.0, 0.82, 0.55], ambient: 0.85, ambient_color: [1.0, 0.80, 0.60], horizon: [0.42, 0.28, 0.17], lights: false, grade: Grade { low: [1.02, 0.98, 0.94], high: [1.06, 1.0, 0.9], contrast: 0.18, vivid: 0.08 }, preview: "skies/apercu_grenier.png", about: "Petites voitures sur le plancher, jouets et cartons géants, rayon de soleil" },
    SkyDef { id: "colisee", label: "Colisée", file: "skies/colisee.png", elevation: Some(44.0), sun: 1.0, sun_color: [1.0, 0.88, 0.68], ambient: 1.25, ambient_color: [1.0, 0.90, 0.82], horizon: [0.93, 0.78, 0.55], lights: false, grade: Grade { low: [0.98, 0.98, 1.06], high: [1.06, 1.01, 0.92], contrast: 0.20, vivid: 0.03 }, preview: "skies/apercu_colisee.png", about: "Arène romaine autour du circuit : gradins, foule qui réagit à la course, soleil doré" },
    SkyDef { id: "lagon", label: "Lagon paradisiaque", file: "skies/lagon.png", elevation: Some(50.0), sun: 1.1, sun_color: [1.0, 0.96, 0.86], ambient: 1.3, ambient_color: [0.88, 0.98, 1.0], horizon: [0.62, 0.86, 0.93], lights: false, grade: Grade { low: [0.92, 1.03, 1.08], high: [1.03, 1.01, 0.97], contrast: 0.18, vivid: 0.14 }, preview: "skies/apercu_lagon.png", about: "Banc de sable au milieu d'une eau turquoise : cocotiers, îles, bungalows, dauphins et musique de voyage" },
];

/// Le ciel de la planète : celui de la lune sans son sol peint, car on voit
/// sous l'horizon (dessiné par `outils/ciels_simples.rs`, « lune_espace »)
const PLANET_SKY: SkyDef = SkyDef { file: "skies/lune_espace.png", ..SKIES[6] };

/// `sky` d'un circuit : pas de panorama, la couleur unie
pub(crate) const SKY_PLAIN: &str = "uni";
/// Réglage `SKY_CHOICE` : 0 = couleur unie, 1.. = un de ces ciels, imposé
/// partout, et cette valeur (par défaut) = celui du circuit
pub(crate) const SKY_FROM_CIRCUIT: usize = SKIES.len() + 1;

/// Le ciel d'un circuit (None : couleur unie)
pub(crate) fn circuit_sky(data: &CircuitData) -> Option<&'static SkyDef> {
    if data.planet {
        return Some(&PLANET_SKY);
    }
    match data.sky.as_deref() {
        Some(SKY_PLAIN) => None,
        // (nom inconnu : circuit fait avec une version plus récente)
        Some(id) => SKIES.iter().find(|s| s.id == id).or(SKIES.first()),
        None => SKIES.first(),
    }
}

/// Le ciel affiché (None : couleur unie)
pub(crate) fn current_sky() -> Option<&'static SkyDef> {
    match SKY_CHOICE.get() as usize {
        0 => None,
        i if i <= SKIES.len() => SKIES.get(i - 1),
        // (bac à sable : celui que le joueur a coché)
        _ => crate::sandbox::choice::picked_sky().or_else(|| circuit_sky(&layout().data)),
    }
}

/// Le ciel dont la lumière doit être assortie
pub(crate) fn sky_light() -> Option<&'static SkyDef> {
    current_sky().filter(|_| SKY_MATCH_LIGHT.get())
}

/// Les 6 faces empilées d'une image de ciel deviennent un cube (une seule
/// fois) ; vrai quand il est prêt à être affiché
pub(crate) fn sky_cube(images: &mut Assets<Image>, handle: &Handle<Image>) -> bool {
    let Some(img) = images.get(handle) else { return false };
    if img.texture_descriptor.array_layer_count() != 1 {
        return true;
    }
    if let Some(img) = images.get_mut(handle).filter(|i| i.height() == i.width() * 6) {
        img.reinterpret_stacked_2d_as_array(6);
        img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    }
    // (la carte graphique reçoit le cube avant qu'on l'affiche)
    false
}

/// Met le ciel choisi derrière la scène. Un seul est gardé en mémoire ; tant
/// qu'il charge, on voit la couleur unie.
pub(crate) fn apply_sky(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    images: Option<ResMut<Assets<Image>>>,
    cams: Query<(Entity, Option<&Skybox>), (With<Camera3d>, Without<booth::ThumbCamera>)>,
    mut shown: Local<Option<(&'static str, Handle<Image>)>>,
) {
    let Some(mut images) = images else { return };
    let Some(sky) = current_sky() else {
        if shown.take().is_some() {
            for (e, _) in &cams {
                commands.entity(e).remove::<Skybox>();
            }
        }
        return;
    };
    if shown.as_ref().map(|s| s.0) != Some(sky.file) {
        for (e, _) in &cams {
            commands.entity(e).remove::<Skybox>();
        }
        *shown = Some((sky.file, asset_server.load(sky.file)));
    }
    let Some((_, handle)) = shown.as_ref() else { return };
    if !sky_cube(&mut images, handle) {
        return;
    }
    let brightness = SKY_BRIGHTNESS.get() * 1000.0;
    let rotation = crate::sphere::sky_turn() * Quat::from_rotation_y(SUN_AZIMUTH.get().to_radians());
    for (e, current) in &cams {
        if current.is_none_or(|s| s.image != *handle || s.brightness != brightness || s.rotation != rotation) {
            commands.entity(e).insert(Skybox { image: handle.clone(), brightness, rotation });
        }
    }
}
