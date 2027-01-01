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
    (mut garage, mut choice): (ResMut<Garage>, ResMut<LobbyChoice>),
    (game, ev, flails): (Res<TeamGame>, Res<TruckEvent>, Res<crate::items::flail::Flails>),
    mut news: Local<String>,
    (trucks, remotes): (Query<(&Truck, &Transform)>, Query<(&Transform, &RemoteCar)>),
    mine: Query<(&Transform, &DrivenCar)>,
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
        // BANC_ALLURE="#ff8800,0,..." : couleurs de notre voiture (voir `look_from`)
        let model = env_or("BANC_VOITURE", 0u8);
        let mut look = std::env::var("BANC_ALLURE").ok().and_then(|t| super::look_from(&t)).unwrap_or_default();
        // BANC_REPEINT=s : à cet instant, notre voiture change de couleur
        if time.elapsed_secs() > env_or("BANC_REPEINT", f32::MAX) {
            look.paint_target(0, 8);
        }
        let car = SavedCar::new(model.min(car_count() - 1), look);
        if garage.cars.last() != Some(&Some(car.clone())) {
            let slot = garage.cars.len() - 1;
            choice.borrow(Some(slot), &car.car);
            garage.cars[slot] = Some(car);
        }
        if !host && lobby.content_ready() {
            lobby.my_ready = true;
        }
        if host && lobby.info.players.len() > 1 && all_ready(&lobby) && !lobby.info.playing && time.elapsed_secs() > env_or("BANC_ATTENTE", 9.0) {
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
    // (planète : dans le repère commun aux deux jeux)
    let common = |p: Vec3| crate::sphere::to_wire(p.xz()).0;
    let (p, b) = (common(tf.translation), common(game.ball.pos));
    println!(
        "POINT {now:.3} {:.3} {:.3} {:.2} {:.2} {:.2} {} {} {} {:.3} {:.3} {} {} {}",
        p.x, p.y, truck.speed, b.x, b.y, game.ball.phase as u8, game.goals[0], game.goals[1], game.laps[0], game.laps[1],
        game.carrier().map_or(-1, |c| c as i32), ev.count, remotes.iter().count()
    );
    // chaque voiture, à nous (1) ou vue par le réseau (0)
    let cars = mine.iter().map(|(tf, c)| (tf, c.slot, 1)).chain(remotes.iter().map(|(tf, c)| (tf, c.index, 0)));
    for (tf, slot, ours) in cars {
        let (p, y) = (common(tf.translation), crate::sphere::wired_place(crate::sphere::to_wire, tf).rotation.to_euler(EulerRot::YXZ).0);
        println!("VOITURE {now:.3} {slot} {ours} {:.3} {:.3} {:.3} {y:.3}", p.x, tf.translation.y, p.y);
    }
}

/// Une ligne `TERRE` toutes les demi-secondes : mines et voxels perdus, à nous
/// et venus des autres PC. Les deux jeux doivent en voir autant.
pub(super) fn ground_items(net: Res<Net>, screen: Res<State<AppState>>, loose: Query<&LooseVoxel, Without<Trailing>>, copies: Query<&crate::shop::loot::LootCopy>, mut last: Local<f64>) {
    let now = clock();
    if *screen.get() != AppState::Playing || now - *last < 0.5 {
        return;
    }
    *last = now;
    let mut mines: Vec<u32> = net.mines.iter().map(|m| m.id).collect();
    mines.sort();
    println!("TERRE {now:.1} mines {mines:?} voxels d'ici {} d'ailleurs {}", loose.iter().count(), copies.iter().count());
}
