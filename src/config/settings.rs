//! Paramètres du joueur.

use crate::*;

#[derive(Resource)]
pub(crate) struct Settings {
    pub(crate) hide_hud: bool,
    /// Volume de la musique (0..1)
    pub(crate) music_volume: f32,
    /// Volume des bruitages : voitures, ambiance, interface (0..1)
    pub(crate) sfx_volume: f32,
    /// Tout le son coupé
    pub(crate) muted: bool,
    /// Test : les PNJ (le camion et les voitures des PNJ) restent immobiles
    pub(crate) freeze_npcs: bool,
    /// Test : une roquette traverse le haut de la bosse toutes les
    /// `TEST_ROCKET_INTERVAL` secondes, de gauche à droite
    pub(crate) test_rockets: bool,
    /// Test : un événement camion toutes les `TRUCK_EVENT_TEST_INTERVAL` s
    pub(crate) fast_truck_events: bool,
    /// Mini-carte en bas à droite pendant les parties
    pub(crate) show_minimap: bool,
    /// Chat (salle d'attente et partie)
    pub(crate) show_chat: bool,
}

impl Default for Settings {
    fn default() -> Self {
        // Le HUD blanc est masqué par défaut à chaque lancement
        Settings { hide_hud: true, music_volume: 0.8, sfx_volume: 0.8, muted: false, freeze_npcs: false, test_rockets: false, fast_truck_events: false, show_minimap: true, show_chat: true }
    }
}

impl Settings {
    /// Gain à appliquer à la musique (courbe au carré : plus naturel à l'oreille)
    pub(crate) fn music_gain(&self) -> f32 {
        if self.muted {
            0.0
        } else {
            self.music_volume * self.music_volume
        }
    }

    /// Gain à appliquer aux bruitages
    pub(crate) fn sfx_gain(&self) -> f32 {
        if self.muted {
            0.0
        } else {
            self.sfx_volume * self.sfx_volume
        }
    }
}

/// Écran vers lequel revenir en fermant les paramètres (ouverts depuis le
/// menu principal, ou par Échap depuis n'importe quel écran, partie comprise)
#[derive(Resource)]
pub(crate) struct SettingsReturn(pub(crate) AppState);

impl Default for SettingsReturn {
    fn default() -> Self {
        SettingsReturn(AppState::MainMenu)
    }
}

impl SettingsReturn {
    /// Paramètres ouverts pendant une partie (la partie continue derrière, ou
    /// est en pause en solo)
    pub(crate) fn in_game(&self, screen: &State<AppState>) -> bool {
        *screen.get() == AppState::Settings && self.0 == AppState::Playing
    }
}
