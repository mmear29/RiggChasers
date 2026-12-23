//! Banc d'essai du jeu, pour vérifier un changement sans jouer à la main.
//! Compilé seulement avec `cargo run --features banc` ; il a ses propres
//! sauvegardes (`target/banc/saves`).
//!
//! - par défaut : simulation accélérée sans fenêtre (simulation.rs) ;
//! - avec `BANC_FENETRE=1` : le vrai jeu dans une fenêtre, qui lance une
//!   partie, prend des captures, mesure les images par seconde et se ferme.

mod simulation;

use crate::ai::{Bot, MatchSetup};
use crate::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use simulation::env_or;

/// Dossier des captures
const SHOTS_DIR: &str = "target/banc/captures";

pub(crate) fn run() {
    let _ = std::fs::create_dir_all(saves!(""));
    if env_or("BANC_FENETRE", 0u8) == 1 {
        windowed();
    } else {
        simulation::run();
    }
}

/// Le banc est muet, sauf avec `BANC_SON=1` (pour vérifier un son)
fn sound(app: &mut App) {
    if env_or("BANC_SON", 0u8) != 1 {
        app.insert_resource(Settings { muted: true, ..default() });
        // (et pour un son qui oublierait ce réglage)
        app.insert_resource(bevy::audio::GlobalVolume::new(0.0));
    }
}

fn windowed() {
    let _ = std::fs::create_dir_all(SHOTS_DIR);
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "Ring Racers (banc d'essai)".into(),
            present_mode: bevy::window::PresentMode::AutoNoVsync,
            resolution: (env_or("BANC_LARGEUR", 1280.0_f32), env_or("BANC_HAUTEUR", 720.0_f32)).into(),
            ..default()
        }),
        ..default()
    }))
    .add_plugins(GamePlugin)
    .add_plugins((bevy_egui::EguiPlugin, bevy_obj::ObjPlugin, editor::EditorPlugin))
    // (sans quoi le jeu ralentit quand sa fenêtre n'est pas devant)
    .insert_resource(bevy::winit::WinitSettings {
        focused_mode: bevy::winit::UpdateMode::Continuous,
        unfocused_mode: bevy::winit::UpdateMode::Continuous,
    })
    .add_systems(Startup, simulation::sim_circuit)
    .add_systems(Update, bench)
    .add_systems(PostUpdate, fixed_camera.before(bevy::transform::TransformSystem::TransformPropagate).before(crate::world::station_lights::update_mirror));
    sound(&mut app);
    // BANC_MANETTE=1 : manette PlayStation lue directement, et ce qu'elle envoie
    if env_or("BANC_MANETTE", 0u8) == 1 {
        app.add_plugins(crate::config::playstation::PlayStationPlugin).add_systems(Update, show_pad);
    }
    // BANC_BOOSTER=1 : passe sur le premier booster du circuit
    if env_or("BANC_BOOSTER", 0u8) == 1 {
        app.add_systems(Update, over_booster.before(GameSet::Physics));
    }
    // BANC_EXPLOSIONS="devant,droite[,s]" : une explosion là toutes les s secondes (3)
    if std::env::var("BANC_EXPLOSIONS").is_ok() {
        app.add_systems(Update, explosions.before(GameSet::Items));
    }
    // BANC_FUMEE=1 : objet fumée, puis une voiture, une roquette et une explosion dedans
    if env_or("BANC_FUMEE", 0u8) == 1 {
        app.add_systems(Update, simulation::smoke_script.after(GameSet::NetReceive).before(GameSet::Items));
    }
    // SIM_PLAYER=drive : la voiture du joueur roule toute seule
    if std::env::var("SIM_PLAYER").is_ok() {
        app.add_systems(Update, simulation::sim_player.in_set(GameSet::Input).after(keyboard_controls));
    }
    app.run();
}

/// Lance la partie, mesure et capture, puis quitte
#[allow(clippy::too_many_arguments)]
fn bench(
    mut commands: Commands,
    mut frame: Local<u32>,
    mut playing: Local<Option<Instant>>,
    mut times: Local<Vec<f32>>,
    mut shots: Local<Option<Vec<f32>>>,
    time: Res<Time<Real>>,
    mut graphics: ResMut<Graphics>,
    mut choice: ResMut<CarChoice>,
    mut net: ResMut<Net>,
    mut setup: ResMut<MatchSetup>,
    mut next: ResMut<NextState<AppState>>,
    mut local: Query<(&mut DrivenCar, &mut CarModel), With<LocalCar>>,
    mut exit: EventWriter<AppExit>,
) {
    *frame += 1;
    if *frame == 3 {
        let quality = match env_or("BANC_QUALITE", "haute".to_string()).as_str() {
            "basse" => Quality::Basse,
            "moyenne" => Quality::Moyenne,
            _ => Quality::Haute,
        };
        let mut g = quality.preset();
        g.vsync = false;
        g.parallax = env_or("BANC_PARALLAX", g.parallax as u8) == 1;
        *graphics = g;
    }
    if *frame == 5 {
        let model = env_or("BANC_VOITURE", 1u8).min(car_count().saturating_sub(1));
        choice.0 = Some(model);
        net.enabled = false;
        net.role = Role::Host;
        net.my_index = Some(0);
        setup.bots = env_or("BANC_PNJ", 1u8).min(5);
        setup.npc = setup.bots > 0;
        setup.start_match();
        if let Ok((mut car, mut m)) = local.get_single_mut() {
            car.placed_as = None;
            car.out = false;
            m.0 = model;
        }
        next.set(AppState::Playing);
        *playing = Some(Instant::now());
    }
    // (redonné à chaque image : lancer une partie recharge la config)
    if let Some(sky) = std::env::var("BANC_CIEL").ok().and_then(|v| v.parse::<f64>().ok()) {
        if SKY_CHOICE.get() as f64 != sky {
            if let Some(e) = crate::config::knobs::find_knob("SKY_CHOICE") {
                e.knob.set_value(&crate::config::knobs::KnobVal::Num(sky), e.min, e.max);
            }
        }
    }
    // BANC_REGLAGES="NOM=valeur,NOM=valeur" : réglages du menu F1 forcés
    for pair in env_or("BANC_REGLAGES", String::new()).split(',').filter_map(|p| p.split_once('=')) {
        if let (Some(e), Ok(v)) = (crate::config::knobs::find_knob(pair.0.trim()), pair.1.trim().parse::<f64>()) {
            e.knob.set_value(&crate::config::knobs::KnobVal::Num(v), e.min, e.max);
        }
    }
    // BANC_VOLUTES : style des fumées (0 boules, 1 réaliste, 2 voxel)
    if let Some(style) = std::env::var("BANC_VOLUTES").ok().and_then(|v| v.parse::<i32>().ok()) {
        if VOLUTE_STYLE.get() != style {
            VOLUTE_STYLE.set(style);
        }
    }
    let Some(start) = *playing else { return };
    let t = start.elapsed().as_secs_f32();
    let duration = env_or("BANC_DUREE", 12.0_f32);
    // instants des captures (s)
    let shots = shots.get_or_insert_with(|| env_or("BANC_CAPTURES", "4,8".to_string()).split(',').filter_map(|s| s.trim().parse().ok()).collect());
    if let Some(i) = shots.iter().position(|s| t >= *s) {
        let at = shots.remove(i);
        let file = format!("{SHOTS_DIR}/{}_{at}s.png", env_or("BANC_NOM", "capture".to_string()));
        println!("CAPTURE {file}");
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(file));
        return;
    }
    // (les premières secondes, le jeu charge et compile ses shaders)
    if t > 3.0 {
        times.push(time.delta_secs());
    }
    if t < duration || !shots.is_empty() {
        return;
    }
    if !times.is_empty() {
        times.sort_by(f32::total_cmp);
        let mean = times.iter().sum::<f32>() / times.len() as f32;
        let slow = times[(times.len() * 99 / 100).min(times.len() - 1)];
        println!("IMAGES/S moyenne={:.0} pires_1%={:.0} (image moyenne {:.2} ms, {} images)", 1.0 / mean, 1.0 / slow, mean * 1000.0, times.len());
        times.clear();
        exit.send(AppExit::Success);
    }
}

/// BANC_CAMERA="x,y,z,x,y,z" : caméra fixe (position, puis point visé)
fn fixed_camera(mut cameras: Query<&mut Transform, (With<Camera3d>, Without<crate::world::station_lights::MirrorCamera>)>) {
    let Ok(s) = std::env::var("BANC_CAMERA") else { return };
    let v: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    if v.len() != 6 {
        return;
    }
    for mut tf in &mut cameras {
        *tf = Transform::from_xyz(v[0], v[1], v[2]).looking_at(Vec3::new(v[3], v[4], v[5]), Vec3::Y);
    }
}

/// BANC_EXPLOSIONS="devant,droite[,s]" : une explosion à cette distance (m) de
/// notre voiture dès 2 s, puis toutes les `s` secondes ; notre voiture fume, et le premier PNJ est hors service
fn explosions(
    mut playing: Local<f32>,
    time: Res<Time>,
    state: Res<State<AppState>>,
    mut net: ResMut<Net>,
    mut me: Query<(&mut Health, &Transform), (With<LocalCar>, Without<Bot>)>,
    mut bots: Query<&mut Health, With<Bot>>,
) {
    if *state.get() != AppState::Playing {
        return;
    }
    let before = *playing;
    *playing += time.delta_secs();
    let v: Vec<f32> = env_or("BANC_EXPLOSIONS", String::new()).split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let every = v.get(2).copied().unwrap_or(3.0);
    if *playing >= 2.0 && ((before - 2.0) / every).floor() != ((*playing - 2.0) / every).floor() && v.len() >= 2 {
        let Ok((_, tf)) = me.get_single() else { return };
        let pos = tf.translation.xz() + tf.forward().xz().normalize_or_zero() * v[0] + tf.right().xz().normalize_or_zero() * v[1];
        net.booms.push(Boom { pos, owner: KILLER_NONE, mine: None });
    }
    if before < 0.5 && *playing >= 0.5 {
        for (mut h, _) in &mut me {
            h.hp = 8;
        }
        if let Some(mut h) = bots.iter_mut().next() {
            h.hp = 0;
            h.dead = true;
        }
    }
}

/// BANC_BOOSTER=1 : lance la voiture sur le premier booster du circuit, dans
/// le bon sens (à 2 s), à l'envers (à 5 s), puis en travers (à 8 s)
fn over_booster(
    mut playing: Local<f32>,
    time: Res<Time>,
    state: Res<State<AppState>>,
    active: Res<ActiveCircuit>,
    ground: Res<Ground>,
    mut me: Query<(&mut Transform, &mut VehicleBody), With<LocalCar>>,
) {
    if *state.get() != AppState::Playing {
        return;
    }
    let before = *playing;
    *playing += time.delta_secs();
    let (Some(b), Ok((mut tf, mut body))) = (active.data.boosters.first(), me.get_single_mut()) else { return };
    let (l, w) = b.size();
    for (at, turn, u, v) in [(2.0, 0.0f32, -l * 0.5 - 3.0, 0.0), (5.0, 180.0, l * 0.5 + 3.0, 0.0), (8.0, 90.0, 0.0, w * 0.5 + 3.0)] {
        if before < at && *playing >= at {
            let yaw = b.yaw.to_radians() + turn.to_radians();
            let p = b.world(u, v);
            body.place(&mut tf, Vec3::new(p.x, ground_height_at(&ground, p.x, p.y) + 0.05, p.y), yaw);
            body.vel = Vec3::new(-yaw.sin(), 0.0, -yaw.cos()) * 15.0;
        }
    }
}

/// BANC_MANETTE=1 : écrit ce que le jeu reçoit de la manette, 4 fois par
/// seconde, et abîme la voiture à 4 s et 6 s pour la faire vibrer
fn show_pad(
    time: Res<Time<Real>>,
    windows: Query<&Window>,
    active: Res<ActivePad>,
    pads: Query<&Gamepad>,
    actions: Res<Actions>,
    mut cars: Query<&mut Health, With<LocalCar>>,
    mut next: Local<f32>,
    mut seen: Local<Vec<GamepadButton>>,
) {
    let (now, before) = (time.elapsed_secs(), time.elapsed_secs() - time.delta_secs());
    for (at, lost) in [(4.0, 5), (6.0, 20)] {
        if before < at && now >= at {
            if let Ok(mut h) = cars.get_single_mut() {
                h.hp -= lost;
                println!("MANETTE choc de {lost} PV");
            }
        }
    }
    let pad = active.entity.and_then(|e| pads.get(e).ok());
    if let Some(p) = pad {
        for b in p.digital().get_just_pressed() {
            println!("MANETTE appui {b:?}");
            seen.push(*b);
        }
    }
    if time.elapsed_secs() < *next {
        return;
    }
    *next = time.elapsed_secs() + 0.25;
    let sticks = pad.map(|p| (p.left_stick(), p.right_stick()));
    println!(
        "MANETTE {:?} ({} branchée(s)), fenêtre active {}, sticks {sticks:?}, direction {:.2}, boutons vus {}",
        active.name,
        active.count,
        windows.iter().any(|w| w.focused),
        actions.steer,
        seen.len()
    );
}
