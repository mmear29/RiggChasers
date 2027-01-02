//! Les PNJ choisis pour la partie attendent dans le bac à sable, garés. Ce
//! sont déjà ceux de la course : mêmes voitures, mêmes noms (`recruits`). Un
//! PNJ ajouté ou retiré dans le menu arrive ou s'en va aussitôt.

use super::*;
use crate::ai::{recruits, spawn_racer, Bot};

/// Un PNJ garé dans le bac (la partie qui commence le retire, comme tout PNJ)
#[derive(Component)]
pub(crate) struct Parked(u8);

/// Ce qu'on a choisi : première place de grille, et nombre de PNJ
fn chosen(setup: &MatchSetup, lobby: &Lobby) -> (u8, u8) {
    match lobby.role {
        LobbyRole::Host => (MAX_PLAYERS as u8, if lobby.host_npc { lobby.host_bot_count.clamp(1, MAX_NET_BOTS) } else { 0 }),
        // (chez un joueur, ceux de l'hôte arrivent par le réseau)
        LobbyRole::Joining | LobbyRole::Client => (MAX_PLAYERS as u8, 0),
        LobbyRole::None => (1, if setup.npc { setup.bots } else { 0 }),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn park_bots(
    mut commands: Commands,
    (screen, ret): (Res<State<AppState>>, Res<SettingsReturn>),
    (mut setup, mut lobby, mut net): (ResMut<MatchSetup>, ResMut<Lobby>, ResMut<Net>),
    (models, sounds, ground): (Res<CarModels>, Res<CarSounds>, Res<Ground>),
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut parked: Query<(Entity, &Parked, &DrivenCar, &CarModel, &Bot, &mut CarVoice)>,
    cars: Query<&Transform, Or<(With<DrivenCar>, With<RemoteCar>)>>,
) {
    if !sandbox_shown(screen.get(), &ret) || !in_sandbox() {
        return;
    }
    let (first, count) = chosen(&setup, &lobby);
    FIRST_BOT.store(first, Ordering::Relaxed);
    let wanted = if count > 0 { recruits(setup.bypass_change_detection().next_seed(), count) } else { Vec::new() };
    if lobby.role == LobbyRole::Host && !lobby.info.bot_names.iter().eq(wanted.iter().map(|w| &w.name)) {
        lobby.info.bot_names = wanted.iter().map(|w| w.name.clone()).collect();
    }
    let mut there = vec![false; wanted.len()];
    for (e, p, car, model, bot, mut voice) in &mut parked {
        let n = p.0 as usize;
        if car.slot == first + p.0 && wanted.get(n).is_some_and(|w| w.model == model.0 && w.name == bot.name) {
            there[n] = true;
            continue;
        }
        voice.despawn(&mut commands);
        commands.entity(e).despawn_recursive();
        net.bot_states.remove(&car.slot);
    }
    let mut taken: Vec<Vec2> = cars.iter().map(|t| t.translation.xz()).collect();
    let lay = layout();
    for (n, w) in wanted.into_iter().enumerate().filter(|(n, _)| !there[*n]) {
        let slot = first + n as u8;
        let (p, yaw) = free_place(&lay, slot, &taken);
        taken.push(p);
        let at = Vec3::new(p.x, ground_height_at(&ground, p.x, p.y), p.y);
        let e = spawn_racer(&mut commands, &mut meshes, &mut materials, &models, &sounds, (w.model, CarLook::default()), slot, (at, yaw));
        commands.entity(e).insert((Parked(n as u8), Bot { profile: BotProfile::new(setup.difficulty), brain: BotBrain::new(w.seed), name: w.name }));
    }
}
