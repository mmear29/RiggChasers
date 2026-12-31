//! BANC_LOCAL="joueurs[,PNJ]" : multijoueur local, avec de fausses manettes
//! branchées par le vrai chemin (événements de manette) : elles passent par
//! le menu, prennent chacune une place, choisissent leur voiture, lancent la
//! partie et conduisent.
//! - BANC_LOCAL_SALON=1 : reste au salon (le dernier joueur sans manette) ; 2 : au choix
//!   du nombre de joueurs
//! - BANC_LOCAL_MORTS="place:seconde,..." : élimine ces joueurs
//! - BANC_LOCAL_STATION="s" : tous garés à la station jusqu'à s secondes de jeu (et
//!   12 s de plus sans accélérer) ;
//!   BANC_MODE et BANC_CIRCUIT : le mode et le circuit
//! - BANC_LOCAL_DEBRANCHE="place:seconde" : débranche cette manette
//! - BANC_LOCAL_SUITE=1 : après une partie, rejoue, met en pause, reprend,
//!   puis retourne au salon et au menu
//! - BANC_LOCAL_TOUCHES=1 : le joueur 2 puis le joueur 1 mettent en pause et
//!   changent chacun leur bouton « Utiliser » ; puis on quitte la partie. Écrit
//!   les boutons de chacun et ceux du jeu, qui ne doivent pas bouger
//!
//! Écrit les images par seconde toutes les 5 s.

use super::env_or;
use crate::*;
use bevy::input::gamepad::*;

#[derive(Default)]
pub(super) struct Script {
    pads: Vec<Entity>,
    /// Temps passé en partie (s)
    playing: f32,
    /// Appuis à relâcher à l'image suivante
    down: Vec<(Entity, GamepadButton)>,
    todo: std::collections::VecDeque<(usize, GamepadButton)>,
    frames: (u32, f32),
    /// BANC_LOCAL_TOUCHES : temps passé depuis le début de la première partie
    keys: f32,
    done: Vec<String>,
    /// Dernier écran vu, et depuis combien de temps (s)
    seen: Option<(AppState, f32)>,
    visits: HashMap<&'static str, u32>,
}

fn pairs(name: &str) -> Vec<(usize, f32)> {
    env_or(name, String::new()).split(',').filter_map(|p| p.split_once(':')).filter_map(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).collect()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn local_match(
    mut commands: Commands,
    mut s: Local<Script>,
    mut frame: Local<u32>,
    time: Res<Time<Real>>,
    screen: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
    (mut raw, mut connections): (EventWriter<RawGamepadEvent>, EventWriter<GamepadConnectionEvent>),
    mut setup: ResMut<MatchSetup>,
    (outcome, views, play, usual, mut tab): (Res<MatchOutcome>, Query<(), With<PlayerView>>, Res<LocalPlay>, Res<crate::config::controls::Controls>, ResMut<SettingsTab>),
    mut buttons: Query<(&MenuAction, &mut Interaction)>,
    mut cars: Query<(&Seat, &mut Transform, &VehicleBody, &mut Health, &mut Lives, &DrivenCar)>,
    mut chosen: ResMut<crate::editor::SelectedCircuit>,
) {
    let s = &mut *s;
    *frame += 1;
    let spec: Vec<usize> = env_or("BANC_LOCAL", String::new()).split(',').filter_map(|v| v.parse().ok()).collect();
    let players = spec.first().copied().unwrap_or(2).clamp(2, MAX_SEATS);
    let mut connect = |e: Entity, c: GamepadConnection| {
        let ev = GamepadConnectionEvent::new(e, c);
        connections.send(ev.clone());
        RawGamepadEvent::Connection(ev)
    };
    // (BANC_MODE : le mode ; BANC_CIRCUIT : le circuit, son identifiant)
    if *screen.get() == AppState::LocalLobby {
        chosen.mode = env_or("BANC_MODE", chosen.mode.clone());
        chosen.id = env_or("BANC_CIRCUIT", chosen.id.clone());
    }
    match *frame {
        10 => {
            for n in 0..players {
                let e = commands.spawn_empty().id();
                raw.send(connect(e, GamepadConnection::Connected { name: format!("Fausse manette {}", n + 1), vendor_id: None, product_id: None }));
                s.pads.push(e);
            }
        }
        14 => {
            let bots = spec.get(1).copied().unwrap_or(0) as u8;
            (setup.npc, setup.bots) = (bots > 0, bots.max(1));
            next.set(AppState::LocalLobby);
        }
        // (2 : reste au choix du nombre de joueurs)
        20 if env_or("BANC_LOCAL_SALON", 0u8) != 2 => {
            use GamepadButton::*;
            // le nombre de joueurs ; puis chacun prend une place et change de voiture
            for _ in 2..players {
                s.todo.push_back((0, DPadRight));
            }
            s.todo.push_back((0, South));
            let lobby = env_or("BANC_LOCAL_SALON", 0u8) == 1;
            for n in 0..players {
                if n > 0 && !(lobby && n == players - 1) {
                    s.todo.push_back((n, South));
                }
                if lobby && n == players - 1 {
                    continue;
                }
                s.todo.extend(std::iter::repeat_n((n, DPadRight), n + 1));
                s.todo.push_back((n, DPadDown));
                s.todo.extend(std::iter::repeat_n((n, DPadRight), n * 2 + 1));
                s.todo.push_back((n, DPadDown));
                s.todo.extend(std::iter::repeat_n((n, DPadRight), n * 2 + 2));
                if !lobby || n > 0 {
                    s.todo.push_back((n, South));
                }
            }
            if !lobby {
                s.todo.push_back((0, South));
            }
        }
        _ => {}
    }
    for (pad, b) in s.down.drain(..) {
        raw.send(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(pad, b, 0.0)));
    }
    if *frame > 24 && *frame % 3 == 0 {
        if let Some((n, b)) = s.todo.pop_front() {
            raw.send(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(s.pads[n], b, 1.0)));
            s.down.push((s.pads[n], b));
        }
    }
    s.frames.0 += 1;
    s.frames.1 += time.delta_secs();
    if s.frames.1 >= 5.0 {
        println!("IMAGES/S {:.1} ({:?}, {} joueurs)", s.frames.0 as f32 / s.frames.1, screen.get(), players);
        s.frames = (0, 0.0);
    }
    let now = *screen.get();
    if s.seen.map(|x| x.0) != Some(now) {
        s.seen = Some((now, 0.0));
        let name = match now {
            AppState::GameOver => "fin",
            AppState::Playing => "partie",
            AppState::Settings => "pause",
            AppState::LocalLobby => "salon",
            _ => "menu",
        };
        *s.visits.entry(name).or_default() += 1;
        println!("ECRAN {now:?} : {} voitures de joueurs, {} vues, joueurs éliminés {}", cars.iter().count(), views.iter().count(), cars.iter().filter(|c| c.5.out).count());
    }
    if let (Some((_, age)), 1) = (s.seen.as_mut(), env_or("BANC_LOCAL_SUITE", 0u8)) {
        use GamepadButton::*;
        let before = *age;
        *age += time.delta_secs();
        let at = |t: f32| before < t && *age >= t;
        let n = |k: &str| s.visits.get(k).copied().unwrap_or(0);
        match now {
            // 1re fin : rejouer ; 2e : retour au salon (après la danse)
            AppState::GameOver if at(10.0) && n("fin") == 1 => s.todo.push_back((1, South)),
            AppState::GameOver if at(10.0) => s.todo.extend([(1, DPadDown), (1, South)]),
            AppState::Playing if at(3.0) && n("partie") == 2 => s.todo.push_back((1, Start)),
            AppState::Settings if at(2.0) => s.todo.push_back((1, East)),
            AppState::Playing if at(3.0) && n("partie") == 3 => {
                s.done.retain(|d| !d.starts_with("mort"));
            }
            // salon, 2e fois : tout le monde rend sa place, puis on sort
            AppState::LocalLobby if at(1.5) && n("salon") == 2 => s.todo.extend((0..players).map(|k| (k, East)).chain([(0, East), (0, East)])),
            _ => {}
        }
    }
    if env_or("BANC_LOCAL_TOUCHES", 0u8) == 1 && (s.keys > 0.0 || now == AppState::Playing) {
        use crate::config::controls::{Action, Controls};
        use GamepadButton::*;
        let before = s.keys;
        s.keys += time.delta_secs();
        let after = s.keys;
        let at = |t: f32| before < t && after >= t;
        let button = |c: &Controls| c.pad[Action::UseItem.index()];
        for (t, n, b) in [(2.0, 1, North), (6.0, 0, LeftThumb)] {
            if at(t) {
                s.todo.push_back((n, Start));
            }
            if at(t + 0.7) {
                *tab = SettingsTab::Controls;
            }
            if at(t + 1.4) {
                for (action, mut state) in &mut buttons {
                    if matches!(action, MenuAction::Rebind(true, i, 0) if *i as usize == Action::UseItem.index()) {
                        *state = Interaction::Pressed;
                    }
                }
            }
            if at(t + 2.2) {
                s.todo.push_back((n, b));
            }
            if at(t + 3.0) {
                println!("TOUCHES menu ouvert par le joueur {} ; chacun : {:?} ; le jeu : {:?}", play.menu + 1, play.seats.iter().map(|s| button(&s.controls)).collect::<Vec<_>>(), button(&usual));
                s.todo.push_back((n, East));
            }
        }
        // en course : le bouton du joueur 2 ne sert qu'à lui
        for (t, n, b) in [(10.5, 1, North), (11.5, 0, LeftThumb), (12.5, 0, North)] {
            if at(t) {
                s.todo.push_back((n, b));
            }
        }
        if now == AppState::Playing && after > 10.0 {
            for (n, seat) in play.seats.iter().enumerate().filter(|(_, s)| s.actions.just(Action::UseItem)) {
                println!("TOUCHES {after:.1} s : le joueur {} utilise un objet ({:?})", n + 1, seat.device);
            }
        }
        if at(14.0) {
            next.set(AppState::MainMenu);
        }
        if at(15.0) {
            println!("TOUCHES au menu : {} places ; le jeu : {:?} ; fichier : {:?}", play.seats.len(), button(&usual), button(&Controls::load()));
        }
    }
    if *screen.get() == AppState::GameOver && s.done.last().map(|d| d.as_str()) != Some("fin") {
        println!("FIN {:?} après {:.0} s", outcome.text, s.playing);
        s.done.push("fin".into());
    }
    if *screen.get() != AppState::Playing {
        // (en pause, chacun lâche l'accélérateur)
        for pad in &s.pads {
            raw.send(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(*pad, GamepadButton::RightTrigger2, 0.0)));
        }
        return;
    }
    s.playing += time.delta_secs();
    let mut once = |key: String| {
        let new = !s.done.contains(&key);
        if new {
            s.done.push(key);
        }
        new
    };
    for (n, at) in pairs("BANC_LOCAL_DEBRANCHE") {
        if s.playing > at && n < s.pads.len() && once(format!("pad{n}")) {
            raw.send(connect(s.pads[n], GamepadConnection::Disconnected));
        }
    }
    // BANC_LOCAL_STATION="s" : tous garés à la station, de 1 s à s secondes de jeu
    if s.playing > 1.0 && s.playing < env_or("BANC_LOCAL_STATION", 0.0_f32) {
        if let Some(st) = layout().data.stations.first() {
            for (seat, mut tf, ..) in &mut cars {
                let (p, dir) = st.bay_middle(seat.0 as usize);
                tf.translation = Vec3::new(p.x, tf.translation.y, p.y);
                tf.rotation = Quat::from_rotation_y((-dir.x).atan2(-dir.y));
            }
        }
    }
    for (seat, tf, body, mut health, mut lives, car) in &mut cars {
        let n = seat.0 as usize;
        if pairs("BANC_LOCAL_MORTS").iter().any(|(k, at)| *k == n && s.playing > *at) && once(format!("mort{n}")) {
            (health.dead, health.dead_wait, lives.0) = (true, 99.0, 0);
        }
        let Some(pad) = s.pads.get(n).filter(|_| !car.out) else { continue };
        // la conduite passe par la manette : gâchette et stick
        let pos = tf.translation.xz();
        let lane = mid_r() + [3.0, -3.0, 1.0, -1.0][n];
        let target = track_point(track_angle(pos) + 12.0 / lane, lane);
        let steer = steer_towards(pos, body.forward().xz().normalize_or_zero(), target, 2.2, false);
        let (gas, _) = speed_control(body.speed, 20.0 - n as f32 * 2.0, 0.5);
        let gas = gas && !(s.playing < env_or("BANC_LOCAL_STATION", 0.0_f32) + 12.0 && env_or("BANC_LOCAL_STATION", 0.0_f32) > 0.0);
        raw.send(RawGamepadEvent::Axis(RawGamepadAxisChangedEvent::new(*pad, GamepadAxis::LeftStickX, -steer.clamp(-1.0, 1.0))));
        raw.send(RawGamepadEvent::Button(RawGamepadButtonChangedEvent::new(*pad, GamepadButton::RightTrigger2, if gas { 1.0 } else { 0.0 })));
    }
}
