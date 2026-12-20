//! Brique sociale en partie : tableau des scores (Tab), fil des éliminations
//! (en haut à gauche) et chat (salle d'attente et partie).
//!
//! En solo, tout est tenu ici. En réseau, c'est l'hôte qui fait foi : les
//! joueurs lui envoient leurs morts (et qui les a causées) et leurs messages ;
//! il renvoie à tous le tableau, les dernières éliminations et le chat
//! (voir net/lobby.rs).

pub(crate) mod chat;
pub(crate) mod scores;

use crate::*;

pub(crate) struct SocialPlugin;

impl Plugin for SocialPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<scores::Scoreboard>()
            .init_resource::<chat::Chat>()
            .add_event::<scores::DeathRecord>()
            .add_systems(
                Update,
                (scores::detect_deaths, scores::update_scoreboard, chat::age_chat)
                    .chain()
                    .after(GameSet::Physics)
                    .before(GameSet::Hud),
            );
    }
}
