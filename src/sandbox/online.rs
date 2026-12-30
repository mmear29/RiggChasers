//! Le bac à sable en ligne : tout le salon roule dans celui de l'hôte. Les
//! voitures y voyagent comme en course ; chaque envoi dit dans quel « monde »
//! il se passe (`Net::world`), pour que ceux qui attendent au bac ne se
//! mélangent jamais avec ceux qui courent.

use super::*;

/// Monde du bac ; 0 : nulle part ; au-delà, les parties (voir `world_of`)
pub(crate) const WORLD_SANDBOX: u8 = 1;

/// Monde de la partie de ce numéro
fn world_of(epoch: u32) -> u8 {
    2 + (epoch % 250) as u8
}

/// Dit au réseau où l'on est, et l'allume dans le bac
pub(super) fn share_sandbox(mut net: ResMut<Net>, lobby: Res<Lobby>, (screen, ret): (Res<State<AppState>>, Res<SettingsReturn>)) {
    let online = matches!(lobby.role, LobbyRole::Host | LobbyRole::Client);
    let here = online && in_sandbox() && (sandbox_shown(screen.get(), &ret) || sandbox_kept(screen.get()));
    let world = match lobby.started_epoch {
        _ if here => WORLD_SANDBOX,
        Some(e) if online && !in_sandbox() => world_of(e),
        _ => 0,
    };
    if net.world != world {
        net.world = world;
        net.remote.clear();
        net.bot_states.clear();
    }
    if here && !net.enabled {
        net.enabled = true;
    }
}

/// Chez un joueur : le bac est celui de l'hôte, le temps de la partie en ligne
pub(super) fn follow_host(lobby: Res<Lobby>, session: Res<crate::net::session::SessionContent>, active: Res<ActiveCircuit>, mut sandbox: ResMut<Sandbox>) {
    let wanted = if lobby.role == LobbyRole::Client { session.sandbox.clone() } else { None };
    if wanted.is_none() && lobby.role == LobbyRole::Joining || sandbox.hosted == wanted {
        return;
    }
    sandbox.hosted = wanted;
    // (le même que le nôtre : rien à refaire)
    let same = match &sandbox.hosted {
        Some(d) => active.data == **d,
        None => active.id != HOSTED_ID,
    };
    if !same && active.data.sandbox {
        sandbox.reopen();
    }
}
