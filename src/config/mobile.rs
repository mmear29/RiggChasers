//! Le jeu sur un téléphone Android : fichiers, son en veille
//! (commandes et taille d'image : player/touch.rs).
//! Rien ici ne change le jeu lui-même. L'app est dans `android/`, elle lance
//! le même code que sur PC (`outils/exporter_android.py`).

use crate::*;
use bevy::audio::{AddAudioSource, Decodable, Source};
use std::sync::{Condvar, Mutex};
use std::path::Path;

/// Les petits fichiers du jeu (voitures, modes, circuits, configs), en un seul
/// morceau écrit par `outils/exporter_android.py` : chemin -> texte, ou rien
/// pour un modèle ou une image (Bevy les lit directement dans l'app)
const BUNDLE: &std::ffi::CStr = c"contenu.json";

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
        app.add_audio_source::<Gate>().add_systems(Startup, add_gate);
        super::last_pass::plug(app);
        super::small_3d::plug(app);
    }
}

/// L'app est en arrière-plan : le son dort. Et de quoi le réveiller.
static ASLEEP: Mutex<bool> = Mutex::new(false);
static WAKE: Condvar = Condvar::new();

/// Un son muet, joué sans arrêt avec les autres, qui fait attendre tout le
/// mélangeur quand l'app est cachée. Sans lui, le jeu fabriquait du silence en
/// permanence : 30 % d'un cœur, et la puce audio du téléphone jamais au repos.
/// (Bevy garde la sortie du son pour lui : impossible de l'arrêter autrement.)
#[derive(Asset, TypePath, Clone)]
struct Gate;

impl Iterator for Gate {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Ok(asleep) = ASLEEP.lock() {
            drop(WAKE.wait_while(asleep, |asleep| *asleep));
        }
        Some(0.0)
    }
}

impl Source for Gate {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        1
    }
    fn sample_rate(&self) -> u32 {
        44100
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

impl Decodable for Gate {
    type DecoderItem = f32;
    type Decoder = Gate;
    fn decoder(&self) -> Gate {
        Gate
    }
}

fn add_gate(mut commands: Commands, mut gates: ResMut<Assets<Gate>>) {
    commands.spawn((AudioPlayer(gates.add(Gate)), PlaybackSettings::ONCE));
}

/// Appelée par Android (`MainActivity.java`) dès que l'app est cachée ou
/// revient : tout le son s'arrête, puis reprend où il en était. (Les signaux de
/// Bevy ne suffisent pas : rien n'arrive si le jeu est lancé écran éteint.)
#[no_mangle]
extern "C" fn Java_fr_ringracers_MainActivity_sommeil(_env: *mut std::ffi::c_void, _class: *mut std::ffi::c_void, asleep: u8) {
    if let Ok(mut now) = ASLEEP.lock() {
        *now = asleep != 0;
    }
    WAKE.notify_all();
    crate::crash::hidden(asleep != 0);
    info!("Son {}", if asleep != 0 { "endormi" } else { "réveillé" });
}
