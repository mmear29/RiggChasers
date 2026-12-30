//! Partie en réseau, côté jeu : le contenu de l'hôte est appliqué chez les
//! joueurs, la partie part en même temps pour tous, on revient au salon après,
//! et on retrouve son propre contenu (voitures, mode) en quittant.

use crate::*;
use std::sync::Arc;

/// Le contenu de l'hôte (voitures, mode) remplace le nôtre en ce moment
#[derive(Resource, Default)]
pub(crate) struct SessionContent {
    pub(crate) active: bool,
    /// Son circuit (posé au départ seulement : d'ici là, on est au bac), et
    /// son bac à sable
    circuit: Option<CircuitData>,
    pub(crate) sandbox: Option<Arc<CircuitData>>,
}

/// Lit et vérifie le contenu reçu de l'hôte, avec les mêmes contrôles que
/// nos propres fichiers
type HostContent = (CircuitData, ModeDef, Vec<CarDef>, ConfigFile, CircuitData);

fn parse_host_content(blobs: &[Arc<Vec<u8>>; BLOB_KINDS]) -> Result<HostContent, String> {
    let text = |k: usize| std::str::from_utf8(&blobs[k]).map_err(|_| format!("{} illisible", BLOB_NAMES[k]));
    let circuit = CircuitData::from_json(text(0)?).map_err(|e| format!("circuit : {e}"))?;
    let mode: ModeDef = serde_json::from_str(text(1)?).map_err(|e| format!("mode : {e}"))?;
    if mode.format != MODE_FORMAT {
        return Err("mode : ce n'est pas un mode".into());
    }
    let list: Vec<CarDef> = serde_json::from_str(text(2)?).map_err(|e| format!("voitures : {e}"))?;
    if list.is_empty() || list.len() > 255 || list.iter().any(|c| c.format != CAR_FORMAT) {
        return Err("voitures : liste invalide".into());
    }
    // (config : chaque valeur est ramenée dans sa plage en l'appliquant)
    let config = ConfigFile::from_json(text(3)?).map_err(|e| format!("config : {e}"))?;
    let sandbox = CircuitData::from_json(text(4)?).map_err(|e| format!("bac à sable : {e}"))?;
    if !sandbox.sandbox {
        return Err("bac à sable : c'est un circuit".into());
    }
    Ok((circuit, mode.sanitized(), list.into_iter().map(|c| c.sanitized().playable_here()).collect(), config, sandbox))
}

/// Joueur : applique le contenu de l'hôte dès qu'il est arrivé (et à chaque
/// changement de circuit ou de mode par l'hôte). En quittant la partie en
/// réseau : retour à nos voitures et à notre mode.
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_session_content(
    mut lobby: ResMut<Lobby>,
    mut net: ResMut<Net>,
    mut session: ResMut<SessionContent>,
    mut mode: ResMut<ActiveModeId>,
    mut cars_version: ResMut<CarsVersion>,
    sel: Res<crate::editor::SelectedCircuit>,
) {
    match lobby.role {
        LobbyRole::Client => {
            let Some(blobs) = received_content(&lobby) else { return };
            if lobby.applied == Some(lobby.info.hashes) {
                return;
            }
            match parse_host_content(&blobs) {
                Ok((circuit, m, list, config, sandbox)) => {
                    info!("Contenu de l'hôte appliqué : circuit {}, mode {}, {} voiture(s), config {}", circuit.name, m.name, list.len(), config.name);
                    set_host_config(Some((config.name, config.values)));
                    set_cars(list);
                    cars_version.0 += 1;
                    mode.apply(m);
                    *session = SessionContent { active: true, circuit: Some(circuit), sandbox: Some(Arc::new(sandbox)) };
                    lobby.applied = Some(lobby.info.hashes);
                    if !cars().iter().any(|c| c.id == lobby.my_car) {
                        lobby.my_car = cars().first().map(|c| c.id.clone()).unwrap_or_default();
                    }
                }
                Err(e) => {
                    warn!("Contenu de l'hôte refusé : {e}");
                    leave(&mut net, &mut lobby, Some(format!("Le contenu de l'hôte est refusé ({e}).")));
                }
            }
        }
        LobbyRole::None if session.active => {
            info!("Retour à nos voitures, à notre mode et à notre config");
            set_host_config(None);
            set_cars(load_cars().0);
            cars_version.0 += 1;
            mode.set(&sel.mode);
            *session = SessionContent::default();
        }
        _ => {}
    }
}

/// Départ commun, retour au salon, et fin de la partie en réseau
#[allow(clippy::too_many_arguments)]
pub(crate) fn lobby_transitions(
    mut commands: Commands,
    mut lobby: ResMut<Lobby>,
    mut net: ResMut<Net>,
    screen: Res<State<AppState>>,
    ret: Res<SettingsReturn>,
    mut next: ResMut<NextState<AppState>>,
    mut was_active: Local<bool>,
    session: Res<SessionContent>,
    (mut choice, mut setup, mut active, mut mode): (ResMut<CarChoice>, ResMut<MatchSetup>, ResMut<ActiveCircuit>, ResMut<ActiveModeId>),
    (models, mut meshes, mut materials): (Res<CarModels>, ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut local: Query<(Entity, &mut DrivenCar, &mut CarModel, &mut CarDamage, &mut PlayerProfile), With<LocalCar>>,
) {
    let state = *screen.get();
    let playing = racing(&state, &ret);
    // Partie en réseau terminée (on est parti, refusé, l'hôte a fermé...) :
    // si un message l'explique, on l'affiche sur l'écran « Rejoindre »
    if !lobby.active() {
        if *was_active {
            *was_active = false;
            if lobby.error.is_some() && (playing || state == AppState::Lobby) {
                next.set(AppState::Join);
            } else if state == AppState::Lobby {
                next.set(AppState::MainMenu);
            }
        }
        return;
    }
    *was_active = true;
    // Écrans d'où l'on peut partir : le salon, et ceux qu'on ouvre depuis lui
    let waiting = matches!(state, AppState::Lobby | AppState::Garage) || state == AppState::Settings && !playing;
    // On vient d'entrer dans le salon d'un hôte
    if lobby.role == LobbyRole::Client && state == AppState::Join {
        next.set(AppState::Lobby);
        return;
    }
    if !matches!(lobby.role, LobbyRole::Host | LobbyRole::Client) {
        return;
    }
    let epoch = lobby.info.epoch;
    // L'hôte lance la partie : tous les joueurs prêts partent ensemble
    // (et, partie déjà en cours, la manche suivante)
    let another_round = playing && state != AppState::GameOver && lobby.started_epoch.is_some();
    if lobby.info.playing && (waiting || another_round) && lobby.started_epoch != Some(epoch) {
        let can = match lobby.role {
            LobbyRole::Host => true,
            _ => lobby.content_ready() && lobby.my_ready && lobby.skip_epoch != Some(epoch),
        };
        if !can {
            return;
        }
        if lobby.role == LobbyRole::Host {
            match load_circuit(&lobby.host_circuit) {
                Ok(data) => active.set(&lobby.host_circuit, data),
                Err(e) => {
                    warn!("Circuit {} : {e} (circuit de base à la place)", lobby.host_circuit);
                    active.set(BASE_CIRCUIT_ID, CircuitData::base());
                }
            }
            mode.set(&lobby.host_mode);
        } else if let Some(circuit) = &session.circuit {
            // (son mode est déjà appliqué)
            active.set("reseau", circuit.clone());
        }
        let model = car_index(&lobby.my_car).unwrap_or(0);
        choice.0 = Some(model);
        // PNJ : simulés chez l'hôte seulement (les autres les voient comme des joueurs)
        setup.npc = lobby.role == LobbyRole::Host && lobby.host_npc;
        setup.bots = lobby.host_bot_count.clamp(1, MAX_NET_BOTS);
        set_testing(false);
        if another_round {
            setup.next_round();
        } else {
            setup.start_match();
        }
        net.enabled = true;
        net.remote.clear();
        net.bot_states.clear();
        net.oil.clear();
        net.rockets.clear();
        lobby.started_epoch = Some(epoch);
        if let Ok((entity, mut car, mut car_model, mut damage, mut profile)) = local.get_single_mut() {
            prepare_local_car(&mut commands, entity, (&mut car, &mut car_model, &mut damage, &mut profile), &models, &mut meshes, &mut materials, model, lobby.my_look, net.my_index.unwrap_or(0));
        }
        info!("Départ de la partie en réseau n°{epoch} (voiture {})", car_def(model).name);
        next.set(AppState::Playing);
        return;
    }
    // L'hôte est revenu au salon : on le suit
    if !lobby.info.playing && playing && lobby.role == LobbyRole::Client && lobby.started_epoch.is_some() {
        net.enabled = false;
        net.remote.clear();
        next.set(AppState::Lobby);
    }
}
