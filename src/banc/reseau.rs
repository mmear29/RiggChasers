//! BANC_RESEAU=hote ou joueur : une partie en réseau entre deux jeux lancés
//! sur ce PC, par le vrai chemin (salon, contenu, prêt, départ).
//! Chacun écrit dix fois par seconde où il voit le camion, la balle et les
//! points, à l'heure du PC : `outils/compare_reseau.py` mesure les écarts.
//! - BANC_MODE : mode de l'hôte ; BANC_PNJ : ses PNJ

use super::env_or;
use crate::*;

fn clock() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn network_match(
    mut frame: Local<u32>,
    mut last: Local<f64>,
    time: Res<Time<Real>>,
    screen: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
    (mut net, mut lobby): (ResMut<Net>, ResMut<Lobby>),
    (game, ev, flails): (Res<TeamGame>, Res<TruckEvent>, Res<crate::items::flail::Flails>),
    mut news: Local<String>,
    (trucks, remotes): (Query<(&Truck, &Transform)>, Query<(), With<RemoteCar>>),
) {
    *frame += 1;
    let host = env_or("BANC_RESEAU", String::new()) == "hote";
    if *frame == 10 && host {
        let r = host_create(&mut net, &mut lobby, &env_or("BANC_CIRCUIT", String::new()), &env_or("BANC_MODE", "foot".to_string()));
        println!("RESEAU hôte : {r:?}");
        lobby.host_npc = env_or("BANC_PNJ", 0u8) > 0;
        lobby.host_bot_count = env_or("BANC_PNJ", 1u8).max(1);
        next.set(AppState::Lobby);
    }
    // (le joueur arrive une seconde après)
    if !host && time.elapsed_secs() > 3.0 && *last == 0.0 {
        *last = 1.0;
        next.set(AppState::Join);
        println!("RESEAU joueur : {:?}", client_join(&mut net, &mut lobby, "127.0.0.1"));
    }
    if let Some(e) = &lobby.error {
        println!("RESEAU erreur : {e}");
        lobby.error = None;
    }
    if *screen.get() == AppState::Lobby {
        if !host && lobby.content_ready() {
            lobby.my_ready = true;
        }
        if host && lobby.info.players.len() > 1 && all_ready(&lobby) && !lobby.info.playing && time.elapsed_secs() > 9.0 {
            println!("RESEAU départ");
            host_start(&mut lobby);
        }
    }
    // les manches et les boules, vues d'ici
    let q = &game.series;
    let seen = format!("manche {} gagnées {:?} sortis {:?} vainqueur {:?} champion {:?} boules {} écran {:?} événement {:?} borne {:?}", q.round, q.wins, game.out, game.winner, q.champion, flails.list.len(), screen.get(), ev.active, ev.pump);
    if *news != seen {
        println!("MANCHE {:.2} {seen}", clock());
        *news = seen;
    }
    let now = clock();
    if *screen.get() != AppState::Playing || now - *last < 0.1 {
        return;
    }
    *last = now;
    let Ok((truck, tf)) = trucks.get_single() else { return };
    let (p, b) = (tf.translation, game.ball.pos);
    println!(
        "POINT {now:.3} {:.3} {:.3} {:.2} {:.2} {:.2} {} {} {} {:.3} {:.3} {} {} {}",
        p.x, p.z, truck.speed, b.x, b.z, game.ball.phase as u8, game.goals[0], game.goals[1], game.laps[0], game.laps[1],
        game.carrier().map_or(-1, |c| c as i32), ev.count, remotes.iter().count()
    );
}
