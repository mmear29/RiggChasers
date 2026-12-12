//! Multijoueur en réseau (UDP).

pub(crate) mod protocol;
pub(crate) mod sync;

use crate::*;

pub(crate) struct NetPlugin;

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Net::new())
            .add_systems(Update, net_receive.in_set(GameSet::NetReceive))
            .add_systems(Update, (net_send, sync_remote_cars).chain().in_set(GameSet::NetSend));
    }
}
