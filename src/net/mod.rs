//! Multijoueur en réseau (UDP) : salle d'attente, puis partie.

pub(crate) mod lobby;
pub(crate) mod protocol;
pub(crate) mod session;
pub(crate) mod sync;

use crate::*;

pub(crate) struct NetPlugin;

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Net::new())
            .init_resource::<Lobby>()
            .init_resource::<SessionContent>()
            .init_resource::<CarsVersion>()
            // (la réception tourne dès que le port est ouvert, menus compris)
            .add_systems(
                Update,
                (net_receive, lobby_tick, apply_session_content, crate::game::reload_car_assets, lobby_transitions)
                    .chain()
                    .after(GameSet::Input)
                    .before(GameSet::Truck),
            )
            .add_systems(Update, (track_my_laps, net_send, sync_remote_cars).chain().in_set(GameSet::NetSend));
    }
}
