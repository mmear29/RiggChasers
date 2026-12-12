//! Paramètres du joueur.

use crate::*;

#[derive(Resource)]
pub(crate) struct Settings {
    pub(crate) hide_hud: bool,
}

impl Default for Settings {
    fn default() -> Self {
        // Le HUD blanc est masqué par défaut à chaque lancement
        Settings { hide_hud: true }
    }
}
