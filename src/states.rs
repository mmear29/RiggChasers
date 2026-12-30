//! Écrans du jeu (menus, course, game over), gérés par les états de Bevy.
//!
//! Pour changer d'écran : `ResMut<NextState<AppState>>` puis `.set(...)`.
//! Pour savoir où on en est : `Res<State<AppState>>` puis `.get()`, ou
//! `.run_if(in_state(AppState::Playing))` sur un système.

use crate::*;

// Accueil (`ui/home` ; en ligne : Lobby, le même écran) -> Partie -> (Fin de
// partie : rejouer ou revenir à l'accueil).
#[derive(States, Default, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum AppState {
    #[default]
    MainMenu,
    Settings,
    Playing,
    GameOver,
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
}
