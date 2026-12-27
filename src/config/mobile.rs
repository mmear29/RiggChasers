//! Le jeu sur un téléphone Android : fichiers, taille d'image, son en veille.
//! Rien ici ne change le jeu lui-même. L'app est dans `android/`, elle lance
//! le même code que sur PC (`outils/exporter_android.py`).

use crate::*;
use bevy::window::{AppLifecycle, PrimaryWindow};
use std::path::Path;

/// Les petits fichiers du jeu (voitures, modes, circuits, configs), en un seul
/// morceau écrit par `outils/exporter_android.py` : chemin -> texte, ou rien
/// pour un modèle ou une image (Bevy les lit directement dans l'app)
const BUNDLE: &std::ffi::CStr = c"contenu.json";

/// Hauteur de l'écran pour les menus et le HUD : ils tiennent en 1280 x 720
const VIEW_HEIGHT: f32 = 720.0;

/// Prépare le dossier du jeu sur le téléphone, avant tout le reste. Une app
/// Android n'a pas de vrai dossier `assets/` : on y recopie les fichiers que
/// le jeu lit et liste lui-même. Les sauvegardes vont à côté, dans `saves/`.
pub(crate) fn prepare() {
    let Some(app) = bevy::window::ANDROID_APP.get() else { return };
    let Some(root) = app.internal_data_path() else {
        println!("Pas de dossier pour les fichiers du jeu");
        return;
    };
    if let Err(e) = std::env::set_current_dir(&root) {
        println!("Dossier du jeu {} : {e}", root.display());
        return;
    }
    // (une fois par version de l'app)
    let mark = "assets/version.txt";
    if std::fs::read_to_string(mark).is_ok_and(|v| v == env!("RR_BUILD_TIME")) {
        return;
    }
    let files = app
        .asset_manager()
        .open(BUNDLE)
        .and_then(|mut f| f.buffer().ok().and_then(|b| serde_json::from_slice::<HashMap<String, Option<String>>>(b).ok()));
    let Some(files) = files else {
        println!("Fichiers du jeu introuvables dans l'app");
        return;
    };
    let mut done = true;
    for (path, text) in &files {
        let path = Path::new(path);
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Err(e) = std::fs::write(path, text.as_deref().unwrap_or("")) {
            println!("{} : {e}", path.display());
            done = false;
        }
    }
    if done {
        let _ = std::fs::write(mark, env!("RR_BUILD_TIME"));
    }
}

pub(crate) struct MobilePlugin;

impl Plugin for MobilePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(First, fit_screen).add_systems(Update, sleep_sounds);
    }
}

/// L'écran d'un téléphone a beaucoup de points, très petits : on compte comme
/// s'il en avait 720 en hauteur, pour que textes et boutons aient la bonne taille
fn fit_screen(mut windows: Query<&mut Window, With<PrimaryWindow>>) {
    for mut w in &mut windows {
        let scale = w.resolution.physical_height() as f32 / VIEW_HEIGHT;
        if scale > 0.1 && w.resolution.scale_factor_override() != Some(scale) {
            w.resolution.set_scale_factor_override(Some(scale));
        }
    }
}

/// App en arrière-plan : le son se tait, et reprend au retour
fn sleep_sounds(mut events: EventReader<AppLifecycle>, sinks: Query<&AudioSink>, spatial: Query<&SpatialAudioSink>) {
    for ev in events.read() {
        match ev {
            AppLifecycle::WillSuspend | AppLifecycle::Suspended => {
                sinks.iter().for_each(|s| s.pause());
                spatial.iter().for_each(|s| s.pause());
            }
            AppLifecycle::WillResume | AppLifecycle::Running => {
                sinks.iter().for_each(|s| s.play());
                spatial.iter().for_each(|s| s.play());
            }
            AppLifecycle::Idle => {}
        }
    }
}
