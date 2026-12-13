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

// Tout le code du jeu voit tous les types et fonctions des modules.
pub(crate) use content::car::*;
pub(crate) use content::mode::*;
pub(crate) use content::profile::*;
pub(crate) use world::track::*;
pub(crate) use world::terrain::*;
pub(crate) use world::decor::*;
pub(crate) use world::ground::*;
pub(crate) use world::layout::*;
pub(crate) use world::build::*;
pub(crate) use physics::body::*;
pub(crate) use physics::colliders::*;
pub(crate) use physics::contacts::*;
pub(crate) use physics::vehicle::*;
pub(crate) use truck::truck::*;
pub(crate) use truck::ramps::*;
pub(crate) use truck::events::*;
pub(crate) use net::protocol::*;
pub(crate) use net::sync::*;
pub(crate) use items::items::*;
pub(crate) use items::visuals::*;
pub(crate) use items::rocket_models::*;
pub(crate) use fx::debris::*;
pub(crate) use fx::effects::*;
pub(crate) use fx::skids::*;
pub(crate) use fx::mud::*;
pub(crate) use player::drive::*;
pub(crate) use player::health::*;
pub(crate) use player::input::*;
pub(crate) use player::inventory::*;
pub(crate) use player::local::*;
pub(crate) use player::race::*;
pub(crate) use vehicle::visuals::*;
pub(crate) use vehicle::controls::*;
pub(crate) use vehicle::damage::*;
pub(crate) use vehicle::repair::*;
pub(crate) use vehicle::scavenge::*;
pub(crate) use vehicle::models::*;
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
pub(crate) use config::settings::*;
pub(crate) use ui::widgets::*;
pub(crate) use ui::menus::*;
pub(crate) use ui::car_select::*;
pub(crate) use ui::hud::*;
pub(crate) use game::*;
pub(crate) use events::*;
pub(crate) use config::tuning::*;

pub(crate) use bevy::audio::Volume;
pub(crate) use bevy::input::mouse::MouseWheel;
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
pub(crate) type CarState = [f32; 9];

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Ring Racers".into(),
                // pas de synchro verticale : les images ne sont pas plafonnées
                // à la fréquence de l'écran
                present_mode: bevy::window::PresentMode::AutoNoVsync,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(GamePlugin)
        // éditeur de circuit (interface egui) et objets .obj importés
        .add_plugins((bevy_egui::EguiPlugin, bevy_obj::ObjPlugin, editor::EditorPlugin))
        .run();
}
