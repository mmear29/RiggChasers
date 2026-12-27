//! Écrans du jeu (menus, course, game over), gérés par les états de Bevy.
//!
//! Pour changer d'écran : `ResMut<NextState<AppState>>` puis `.set(...)`.
//! Pour savoir où on en est : `Res<State<AppState>>` puis `.get()`, ou
//! `.run_if(in_state(AppState::Playing))` sur un système.

use crate::*;

// Menu principal -> (Paramètres) -> Mode de jeu -> Choix de la voiture ->
// Partie -> (Fin de partie : rejouer ou revenir au menu principal).
#[derive(States, Default, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum AppState {
    #[default]
    MainMenu,
    Settings,
    ModeSelect,
    CarSelect,
    Playing,
    GameOver,
    /// Classement (vide pour l'instant)
    Leaderboard,
    /// Menu de l'éditeur (Circuit / Retour)
    EditorMenu,
    /// Éditeur de circuit
    Editor,
    /// Rejoindre une partie en réseau (adresse de l'hôte)
    Join,
    /// Salle d'attente d'une partie en réseau
    Lobby,
    /// Garage : personnaliser ses voitures
    Garage,
    /// Multijoueur local : nombre de joueurs, manettes, voitures, réglages
    LocalLobby,
    /// Ébauche : rouler sur une sphère (src/sphere)
    Sphere,
}
