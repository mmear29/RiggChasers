//! Ring Racers : ébauche de jeu de course multijoueur en 3D (Bevy 0.15 + UDP).
//!
//! Héberger une partie :  cargo run --release
//! Rejoindre une partie : cargo run --release -- join 192.168.1.20
//!
//! Architecture réseau (volontairement minimale) :
//! - l'hôte est aussi un joueur, il écoute sur le port UDP 34254 ;
//! - chaque client simule SA voiture et envoie sa position à l'hôte (30 Hz) ;
//! - l'hôte renvoie à tout le monde la position de tous les joueurs (30 Hz) ;
//! - les voitures distantes sont lissées (interpolation) côté affichage.
//!
//! Note : le texte du HUD est en ASCII car la police par défaut de Bevy
//! ne contient pas tous les caractères accentués.

/// Fichier du dossier de sauvegarde. Le banc d'essai a le sien : il ne touche
/// jamais aux vrais réglages du joueur.
#[cfg(not(feature = "banc"))]
macro_rules! saves {
    ($file:literal) => {
        concat!("saves/", $file)
    };
}
#[cfg(feature = "banc")]
macro_rules! saves {
    ($file:literal) => {
        concat!("target/banc/saves/", $file)
    };
}

mod ai;
mod audio;
mod camera;
mod config;
mod events;
mod fx;
mod game;
mod items;
mod net;
mod physics;
mod player;
mod states;
mod truck;
mod ui;
mod vehicle;
mod world;
mod editor;
mod content;
mod social;
mod teams;
/// Survie 2 : or, paliers, modificateurs et boutique de la station
mod shop;
/// Le petit terrain vivant derrière le menu
mod sandbox;
/// La danse du vainqueur, à la fin de la partie
mod victory;
/// Rapports écrits quand le jeu plante
mod crash;
/// Ébauche du circuit en forme de sphère, à part du reste du jeu
#[allow(dead_code)] // (code produit par les dérivations de Bevy)
mod sphere;
/// Banc d'essai (`cargo run --features banc`), absent du jeu normal
#[cfg(feature = "banc")]
mod banc;

// Tout le code du jeu voit tous les types et fonctions des modules.
pub(crate) use shop::{can_sell, parked, perk, shop_on, Perks, Stat};
pub(crate) use sandbox::{at_wheel, cars_live, in_sandbox, LobbyChoice, WORLD_SANDBOX};
pub(crate) use content::car::*;
pub(crate) use content::mode::*;
pub(crate) use content::identity::*;
pub(crate) use content::garage::*;
pub(crate) use content::levels::*;
pub(crate) use content::pictures::*;
pub(crate) use content::profile::*;
pub(crate) use world::track::*;
pub(crate) use world::terrain::*;
pub(crate) use world::decor::*;
pub(crate) use world::ground::*;
pub(crate) use world::layout::*;
pub(crate) use world::border::*;
pub(crate) use world::build::*;
pub(crate) use world::paint::*;
pub(crate) use world::roads::*;
pub(crate) use world::sky::*;
pub(crate) use world::scenery::{ground_height, refresh_theme, theme, theme_palette, theme_wall, Theme};
pub(crate) use world::solids::*;
pub(crate) use world::station::*;
pub(crate) use world::tremplin::*;
pub(crate) use world::boost_pad::*;
pub(crate) use world::surface::*;
pub(crate) use player::couch::*;
pub(crate) use world::booth::{self, *};
pub(crate) use world::rooms::{room_index, room_photo, ROOMS};
pub(crate) use vehicle::lights::*;
pub(crate) use physics::body::*;
pub(crate) use physics::colliders::*;
pub(crate) use physics::contacts::*;
pub(crate) use physics::vehicle::*;
pub(crate) use truck::truck::*;
pub(crate) use truck::ramps::*;
pub(crate) use truck::events::*;
pub(crate) use truck::plough::*;
pub(crate) use truck::pump::*;
pub(crate) use teams::*;
pub(crate) use net::lobby::*;
pub(crate) use social::chat::*;
pub(crate) use social::scores::*;
pub(crate) use net::protocol::*;
pub(crate) use net::session::*;
pub(crate) use net::sync::*;
pub(crate) use fx::mud_lab::MudStyle;
pub(crate) use items::flail::Tow;
pub(crate) use items::tiers::*;
pub(crate) use items::items::*;
pub(crate) use items::visuals::*;
pub(crate) use items::tar::{OilVisual, Tar};
pub(crate) use items::rocket_models::*;
pub(crate) use fx::debris::*;
pub(crate) use fx::effects::*;
pub(crate) use fx::skids::*;
pub(crate) use fx::mud::*;
pub(crate) use fx::shield::*;
pub(crate) use fx::smoke::*;
pub(crate) use fx::volutes::{self, *};
pub(crate) use player::drive::*;
pub(crate) use player::health::*;
pub(crate) use player::input::*;
pub(crate) use player::inventory::*;
pub(crate) use player::local::*;
pub(crate) use player::race::*;
pub(crate) use player::touch::*;
pub(crate) use vehicle::visuals::*;
pub(crate) use vehicle::controls::*;
pub(crate) use vehicle::damage::*;
pub(crate) use vehicle::repair::*;
pub(crate) use vehicle::scavenge::*;
pub(crate) use vehicle::models::*;
pub(crate) use vehicle::look::*;
pub(crate) use vehicle::hats::*;
pub(crate) use vehicle::emotes::*;
pub(crate) use vehicle::rims::*;
pub(crate) use vehicle::ladder::*;
pub(crate) use vehicle::spawn::*;
pub(crate) use vehicle::panels::*;
pub(crate) use ai::brain::*;
pub(crate) use ai::perception::*;
pub(crate) use ai::profile::*;
pub(crate) use ai::steering::*;
pub(crate) use ai::MatchSetup;
pub(crate) use audio::car::*;
pub(crate) use audio::sfx::*;
pub(crate) use audio::ambience::*;
pub(crate) use states::*;
pub(crate) use victory::Victory;
pub(crate) use config::graphics::*;
pub(crate) use config::settings::*;
pub(crate) use ui::widgets::*;
pub(crate) use ui::menus::*;
pub(crate) use ui::backdrop::*;
pub(crate) use ui::car_select::*;
pub(crate) use ui::hud::*;
pub(crate) use game::*;
pub(crate) use events::*;
pub(crate) use config::tuning::*;
pub(crate) use config::knobs::knobs_generation;
pub(crate) use config::configs::*;
pub(crate) use config::controls::*;

pub(crate) use bevy::audio::Volume;
pub(crate) use bevy::prelude::*;
pub(crate) use bevy::render::mesh::{Indices, PrimitiveTopology};
pub(crate) use bevy::render::render_asset::RenderAssetUsages;
pub(crate) use std::collections::{HashMap, HashSet};
pub(crate) use std::f32::consts::{FRAC_PI_2, PI, TAU};
pub(crate) use std::io::ErrorKind;
pub(crate) use std::net::{SocketAddr, UdpSocket};
pub(crate) use std::time::{Duration, Instant};

// ───────────────────────────── Réseau ─────────────────────────────

/// État d'une voiture : [x, z, angle de lacet]
/// Position (x, y, z), rotation (quaternion x, y, z, w), état
/// (STATUS_OK / STATUS_IMMUNE / STATUS_DEAD), modèle de voiture
pub(crate) type CarState = [f32; 10];

/// Version du jeu et date de compilation (heure de Paris approchée : UTC+1),
/// par ex. « 0.1.0 du 18/12/2026 à 01:20 »
pub(crate) fn build_stamp() -> String {
    let secs: i64 = env!("RR_BUILD_TIME").parse().unwrap_or(0) + 3600;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, m, d) = civil_date(days);
    format!("{} du {d:02}/{m:02}/{y} à {:02}:{:02}", env!("CARGO_PKG_VERSION"), rem / 3600, rem % 3600 / 60)
}

/// (année, mois, jour) à partir du nombre de jours depuis 1970 (algorithme de
/// H. Hinnant)
pub(crate) fn civil_date(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}

/// Dossier du jeu : celui qui contient `assets/` (fichiers de contenu) et où
/// vont `saves/`. On le cherche à partir du dossier courant, puis du projet,
/// puis de l'exécutable, pour que le jeu trouve toujours son contenu, d'où
/// qu'on le lance (`cargo run` dans un sous-dossier, double-clic sur le .exe...)
#[cfg(not(target_os = "android"))]
fn use_game_folder() {
    let mut candidates: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        candidates.extend(cwd.ancestors().take(4).map(|p| p.to_path_buf()));
    }
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        candidates.push(dir.into());
    }
    if let Ok(exe) = std::env::current_exe() {
        candidates.extend(exe.ancestors().skip(1).take(4).map(|p| p.to_path_buf()));
    }
    if let Some(root) = candidates.into_iter().find(|d| d.join("assets").join("cars").is_dir()) {
        if std::env::current_dir().ok().as_deref() != Some(root.as_path()) {
            println!("Dossier du jeu : {}", root.display());
        }
        let _ = std::env::set_current_dir(&root);
        // (les modèles, sons et images sont lus depuis le même dossier)
        std::env::set_var("BEVY_ASSET_ROOT", &root);
    }
}

#[cfg_attr(target_os = "android", bevy_main)]
fn main() {
    println!("Ring Racers {}", build_stamp());
    #[cfg(target_os = "android")]
    config::mobile::prepare();
    #[cfg(not(target_os = "android"))]
    use_game_folder();
    #[cfg(feature = "banc")]
    banc::run();
    #[cfg(not(feature = "banc"))]
    {
        crash::watch();
        run_game();
        crash::closed();
    }
}

#[cfg(not(feature = "banc"))]
fn run_game() {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Ring Racers".into(),
                // (dès l'ouverture : pas de petite fenêtre qui grandit)
                mode: Graphics::load().window_mode(),
                // pas de synchro verticale : les images ne sont pas plafonnées
                // à la fréquence de l'écran
                present_mode: bevy::window::PresentMode::AutoNoVsync,
                ..default()
            }),
            ..default()
        }).set(crash::log_plugin()))
        .add_plugins((GamePlugin, crash::CrashPlugin))
        .add_plugins(crate::config::playstation::PlayStationPlugin)
        // éditeur de circuit (interface egui) et objets .obj importés
        .add_plugins((bevy_egui::EguiPlugin, bevy_obj::ObjPlugin, editor::EditorPlugin));
    #[cfg(target_os = "android")]
    app.add_plugins(config::mobile::MobilePlugin);
    #[cfg(not(target_os = "android"))]
    config::small_3d::plug(&mut app);
    app.run();
}
