//! Banc d'essai du jeu, pour vérifier un changement sans jouer à la main.
//! Compilé seulement avec `cargo run --features banc` ; il a ses propres
//! sauvegardes (`target/banc/saves`).
//!
//! - par défaut : simulation accélérée sans fenêtre (simulation.rs) ;
//! - avec `BANC_FENETRE=1` : le vrai jeu dans une fenêtre, qui lance une
//!   partie, prend des captures, mesure les images par seconde et se ferme.

mod fuites;
mod conduite;
pub(crate) mod equilibre;
mod local;
mod icones;
mod photo;
mod reseau;
mod simulation;
mod sphere;
#[cfg(feature = "mesure")]
mod systemes;
mod telephone;

use crate::ai::{Bot, MatchSetup};
use crate::*;
pub(crate) use simulation::env_or;

/// Dossier des captures
const SHOTS_DIR: &str = "target/banc/captures";

pub(crate) fn run() {
    let _ = std::fs::create_dir_all(saves!(""));
    #[cfg(feature = "mesure")]
    systemes::listen();
    // BANC_CONFIG=identifiant : config de réglages des parties (sinon celle par défaut)
    select_config(&env_or("BANC_CONFIG", String::new()));
    if env_or("BANC_FENETRE", 0u8) == 1 {
        windowed();
    } else if env_or("SIM_SCENARIO", String::new()) == "sphere" {
        sphere::simulate();
    } else {
        simulation::run();
    }
}

/// Le banc est muet, sauf avec `BANC_SON=1` (pour vérifier un son)
fn sound(app: &mut App) {
    // BANC_JOUEUR=1 : comme chez un joueur (tout le chemin du son, mais presque
    // inaudible ; texte d'infos ; manette ; réglages graphiques enregistrés)
    if env_or("BANC_JOUEUR", 0u8) == 1 {
        app.insert_resource(Settings { sfx_volume: 0.02, music_volume: 0.02, hide_hud: false, ..default() });
        return;
    }
    if env_or("BANC_SON", 0u8) != 1 {
        app.insert_resource(Settings { muted: true, ..default() });
        // (et pour un son qui oublierait ce réglage)
        app.insert_resource(bevy::audio::GlobalVolume::new(0.0));
    }
}

fn windowed() {
    let _ = std::fs::create_dir_all(SHOTS_DIR);
    let mut app = App::new();
    // BANC_PLANTE="sorte,s" : plante exprès (panique, memoire, pile, abandon,
    // tache, fige ; rien : seulement le témoin), pour vérifier les rapports de
    // `target/banc/saves/plantages` ; BANC_RAPPORT=1 : l'accueil les montre
    let fail = std::env::var("BANC_PLANTE").ok();
    let log = if fail.is_some() {
        crate::crash::watch();
        app.add_plugins(crate::crash::CrashPlugin);
        crate::crash::log_plugin()
    } else {
        default()
    };
    if let Some((how, at)) = fail.as_deref().and_then(|f| f.split_once(',')) {
        let (how, at) = (how.to_string(), at.parse::<f32>().unwrap_or(8.0));
        app.add_systems(Update, move |time: Res<Time<Real>>, mut done: Local<bool>| {
            if time.elapsed_secs() > at && !std::mem::replace(&mut *done, true) {
                crate::crash::fail(&how);
            }
        });
    }
    app.add_plugins(DefaultPlugins.set(log).set(WindowPlugin {
        primary_window: Some(Window {
            title: "Ring Racers (banc d'essai)".into(),
            present_mode: bevy::window::PresentMode::AutoNoVsync,
            resolution: (env_or("BANC_LARGEUR", 1280.0_f32), env_or("BANC_HAUTEUR", 720.0_f32)).into(),
            // BANC_POSITION="x,y" : deux fenêtres côte à côte (cachée derrière
            // une autre, écran éteint, une fenêtre tombe à une image par seconde)
            position: std::env::var("BANC_POSITION")
                .ok()
                .and_then(|p| p.split_once(',').and_then(|(x, y)| Some(IVec2::new(x.trim().parse().ok()?, y.trim().parse().ok()?))))
                .map_or(WindowPosition::Automatic, WindowPosition::At),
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
    // (aussi avant ce qui se dessine par-dessus la 3D, comme les chiffres des voitures)
    .add_systems(Update, (fixed_camera, attached_camera).chain().after(GameSet::Hud).before(crate::ui::numbers::car_numbers))
    .add_systems(PostUpdate, (fixed_camera, attached_camera).chain().before(bevy::transform::TransformSystem::TransformPropagate).before(crate::world::station_lights::update_mirror));
    #[cfg(target_os = "android")]
    // (les commandes tactiles viennent déjà avec PlayerPlugin)
    app.add_plugins(crate::config::mobile::MobilePlugin);
    // BANC_TEMPS=1 : temps de chaque étape d'une image
    if env_or("BANC_TEMPS", 0u8) == 1 {
        telephone::plug_times(&mut app);
    }
    // BANC_ESSAIS="6,tout,ciel,..." : ce qui coûte cher à dessiner
    if std::env::var("BANC_ESSAIS").is_ok() {
        app.add_systems(PostUpdate, telephone::trials.before(bevy::render::view::VisibilitySystems::VisibilityPropagate));
    }
    sound(&mut app);
    photo::plug(&mut app);
    // BANC_UN_PASSAGE=1 : l'image arrive finie à l'écran, comme sur le téléphone
    #[cfg(not(target_os = "android"))]
    if env_or("BANC_UN_PASSAGE", 0u8) == 1 {
        crate::config::last_pass::plug(&mut app);
    }
    #[cfg(not(target_os = "android"))]
    crate::config::small_3d::plug(&mut app);
    // BANC_ECRAN=modes : ouvre cet écran au lieu de lancer une partie
    if std::env::var("BANC_ECRAN").is_ok() && std::env::var("BANC_GARAGE").is_err() {
        app.add_systems(Update, open_screen);
        sphere::plug(&mut app);
    }
    if std::env::var("BANC_APPUIS").is_ok() {
        app.add_systems(PreUpdate, press_keys.after(bevy::input::InputSystem));
    }
    if std::env::var("BANC_DECORS").is_ok() {
        app.add_systems(Update, pick_skies);
    }
    // BANC_DEBUG="4:ouvre 6:detache 12:rattache 14:ferme" : menu de debug (F1)
    if std::env::var("BANC_DEBUG").is_ok() {
        app.add_systems(Update, debug_steps.before(crate::ui::debug_menu::debug_menu_key));
    }
    // BANC_RESEAU=hote ou joueur : partie en réseau entre deux jeux de ce PC
    if std::env::var("BANC_RESEAU").is_ok() {
        app.add_systems(Update, reseau::network_match);
        app.add_systems(Last, reseau::ground_items);
    }
    if std::env::var("BANC_PHOTOS").is_ok() {
        app.add_systems(Update, photo::timed);
    }
    // BANC_SANS_HUD=1 : images sans aucune information à l'écran
    if env_or("BANC_SANS_HUD", 0u8) == 1 {
        app.add_systems(PostUpdate, no_hud.before(bevy::render::view::VisibilitySystems::VisibilityPropagate));
    }
    // BANC_MANETTE=1 : manette PlayStation lue directement, et ce qu'elle envoie
    if env_or("BANC_JOUEUR", 0u8) == 1 {
        app.add_systems(Last, voices.run_if(bevy::time::common_conditions::on_timer(std::time::Duration::from_secs(1))));
    }
    if env_or("BANC_MANETTE", 0u8) == 1 || env_or("BANC_JOUEUR", 0u8) == 1 {
        app.add_plugins(crate::config::playstation::PlayStationPlugin).add_systems(Update, show_pad);
    }
    // BANC_TOURNE=s : toutes les s secondes, la fenêtre passe de couchée à debout (ou l'inverse), comme un téléphone
    if std::env::var("BANC_TOURNE").is_ok() {
        app.add_systems(Update, turn_window);
    }
    // BANC_BOOSTER=1 : passe sur le premier booster du circuit
    if env_or("BANC_BOOSTER", 0u8) == 1 {
        app.add_systems(Update, over_booster.before(GameSet::Physics));
    }
    if std::env::var("BANC_SAUT").is_ok() {
        app.add_systems(Update, jump_shots.after(GameSet::Truck));
    }
    app.add_systems(Update, lap_shots.after(GameSet::Truck));
    if std::env::var("BANC_NEON_PHOTOS").is_ok() {
        app.add_systems(Update, neon_shots);
    }
    if std::env::var("BANC_ECRIT").is_ok() {
        app.add_systems(First, writes);
    }
    if std::env::var("BANC_CLICS").is_ok() || std::env::var("BANC_EDITEUR").is_ok() {
        app.add_systems(First, clicks.after(bevy::time::TimeSystem));
    }
    // BANC_TOUCHES="1-4:gaz+frein+droite" : conduite par horaire
    if ["BANC_TOUCHES", "BANC_PLACE", "BANC_EVENEMENT"].iter().any(|v| std::env::var(v).is_ok()) {
        app.add_systems(Update, keys.in_set(GameSet::Input).after(keyboard_controls).after(simulation::sim_player));
    }
    // BANC_EXPLOSIONS="devant,droite[,s]" : une explosion là toutes les s secondes (3)
    if std::env::var("BANC_EXPLOSIONS").is_ok() {
        app.add_systems(Update, explosions.before(GameSet::Items));
    }
    // BANC_ICONES=dossier : miniatures des voitures (icones.rs)
    if std::env::var("BANC_ICONES").is_ok() {
        app.add_systems(Update, (icones::icons, icones::leave).chain());
    }
    // BANC_ABIME=n : pièces perdues par notre voiture dès 1 s (somme de `DMG_...` ; 512 : le coffre)
    if std::env::var("BANC_ABIME").is_ok() {
        app.add_systems(Update, |mut playing: Local<f32>, time: Res<Time>, state: Res<State<AppState>>, mut me: Query<&mut CarDamage, With<LocalCar>>| {
            *playing += if *state.get() == AppState::Playing { time.delta_secs() } else { 0.0 };
            if let (true, Ok(mut dmg)) = (*playing > 1.0 && *playing < 1.5, me.get_single_mut()) {
                dmg.mask |= env_or("BANC_ABIME", 0u16) & DMG_ALL;
            }
        });
    }
    // BANC_CRATERES="x,z;x,z" : quatre explosions à chacun de ces endroits du circuit
    if std::env::var("BANC_CRATERES").is_ok() {
        app.add_systems(Update, craters.before(GameSet::Items));
    }
    // BANC_LABOURE : une voiture imaginaire laboure le sol sans arrêt
    if std::env::var("BANC_LABOURE").is_ok() {
        app.add_systems(Update, plough_ground.before(update_terrain_meshes));
    }
    // BANC_MINE="devant,droite[,s]" : une mine posée là, à s secondes (1)
    // BANC_HUILE : pareil, une flaque (4e nombre : 0 goudron, 1 multicolore, 2 collante)
    if std::env::var("BANC_MINE").is_ok() || std::env::var("BANC_HUILE").is_ok() {
        app.add_systems(Update, lay_mine);
    }
    // BANC_PRIMES=s (avec BANC_RESEAU=hote, Survie 2) : les primes entre deux jeux
    if std::env::var("BANC_PRIMES").is_ok() {
        app.add_systems(Update, prize_test);
    }
    // BANC_NIVEAU="niveau,points[,gain]"
    if std::env::var("BANC_NIVEAU").is_ok() {
        app.add_systems(PostStartup, force_level);
    }
    // BANC_EMOTE="course,victoire" : nos emotes, gagnées (place dans EMOTES + 1)
    if std::env::var("BANC_EMOTE").is_ok() {
        app.add_systems(Update, |mut garage: ResMut<Garage>| {
            let wanted: Vec<usize> = env_or("BANC_EMOTE", String::new()).split(',').filter_map(|x| x.trim().parse().ok()).collect();
            let id = |k: usize| wanted.get(k).or(wanted.first()).and_then(|n| EMOTES.get(n.max(&1) - 1)).map_or("", |e| e.id);
            if garage.emote != id(0) || garage.cheer != id(1) {
                garage.emotes = EMOTES.iter().map(|e| e.id.to_string()).collect();
                (garage.emote, garage.cheer) = (id(0).into(), id(1).into());
            }
        });
    }
    // BANC_VICTOIRE="place,s" : cette voiture gagne, s secondes après le départ
    if std::env::var("BANC_VICTOIRE").is_ok() {
        app.add_systems(Update, force_winner);
    }
    // BANC_ELIMINE=s : notre voiture perd sa dernière vie, s secondes après le départ
    if std::env::var("BANC_ELIMINE").is_ok() {
        app.add_systems(Update, |mut playing: Local<f32>, time: Res<Time<Real>>, state: Res<State<AppState>>, mut me: Query<(&mut Health, &mut Lives), With<LocalCar>>| {
            let (before, at) = (*playing, env_or("BANC_ELIMINE", 5.0_f32));
            *playing += if *state.get() == AppState::Playing { time.delta_secs() } else { 0.0 };
            if let (true, Ok((mut h, mut l))) = (before < at && *playing >= at, me.get_single_mut()) {
                (h.dead, h.dead_wait, l.0) = (true, 99.0, 0);
                println!("ELIMINE à {:.2} s", time.elapsed_secs());
            }
        });
    }
    // BANC_MATIERES=s : les matières présentes (place comptée en DirectX 12)
    if std::env::var("BANC_MATIERES").is_ok() {
        app.add_systems(Last, fuites::count_materials);
    }
    // BANC_PARTIES="nombre,secondes" : parties à la suite, pour trouver les fuites
    if std::env::var("BANC_PARTIES").is_ok() {
        app.add_systems(Last, fuites::chain_matches);
    }
    // BANC_FOULE=1 : force des cris du Colisée et volumes joués, deux fois par seconde
    if env_or("BANC_FOULE", 0u8) == 1 {
        app.add_systems(Update, crowd_log);
    }
    // BANC_HUD=1 : roquette choisie, messages dans le chat, éliminations
    app.add_systems(Update, simulation::shop_log);
    if env_or("BANC_HUD", 0u8) == 1 {
        app.add_systems(Update, fill_hud);
    }
    // BANC_FUMEE=1 : objet fumée, puis une voiture, une roquette et une explosion dedans
    if env_or("BANC_FUMEE", 0u8) == 1 {
        app.add_systems(Update, simulation::smoke_script.after(GameSet::NetReceive).before(GameSet::Items));
    }
    // BANC_LOCAL="joueurs[,PNJ]" : multijoueur local avec de fausses manettes
    if std::env::var("BANC_LOCAL").is_ok() {
        app.add_systems(Update, local::local_match);
    }
    // BANC_GARAGE="modèle,couleurs(9),vitres,chapeau" : écran Garage avec cette voiture
    if std::env::var("BANC_GARAGE").is_ok() {
        app.add_systems(Update, garage_screen);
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
    field: Res<crate::fx::smoke_field::SmokeField>,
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
    mut editor: ResMut<crate::editor::EditorState>,
    mut local: Query<(&mut DrivenCar, &mut CarModel), With<LocalCar>>,
    mut exit: EventWriter<AppExit>,
) {
    *frame += 1;
    if *frame == 3 && env_or("BANC_JOUEUR", 0u8) == 0 {
        let quality = match env_or("BANC_QUALITE", "haute".to_string()).as_str() {
            "basse" => Quality::Basse,
            "moyenne" => Quality::Moyenne,
            _ => Quality::Haute,
        };
        let mut g = quality.preset();
        g.vsync = false;
        g.parallax = env_or("BANC_PARALLAX", g.parallax as u8) == 1;
        // BANC_LISSAGE=0 ou 1 : anticrénelage
        g.antialiasing = env_or("BANC_LISSAGE", g.antialiasing as u8) == 1;
        // BANC_HALO=0 ou 1 : image HDR et halo lumineux
        g.halo = env_or("BANC_HALO", g.halo as u8) == 1;
        // BANC_CREUX, BANC_REFLETS, BANC_OMBRES (0 ou 1) : ombres des creux, reflets du ciel, ombres du soleil
        g.hollows = env_or("BANC_CREUX", g.hollows as u8) == 1;
        g.reflections = env_or("BANC_REFLETS", g.reflections as u8) == 1;
        g.shadows = env_or("BANC_OMBRES", g.shadows as u8) == 1;
        // BANC_COULEURS, BANC_FLOU, BANC_RESOLUTION (0 ou 1) : couleurs du ciel,
        // flou de vitesse, résolution automatique (0 d'office : mesures fidèles)
        g.grading = env_or("BANC_COULEURS", g.grading as u8) == 1;
        g.speed_blur = env_or("BANC_FLOU", g.speed_blur as u8) == 1;
        // BANC_NEON=1 : style néon
        g.neon = env_or("BANC_NEON", 0u8) == 1;
        g.auto_res = env_or("BANC_RESOLUTION", 0u8) == 1;
        // BANC_DECOR=0 : sans le décor 3D autour du circuit
        g.scenery = env_or("BANC_DECOR", g.scenery as u8) == 1;
        // BANC_FUMEES : volumes, images ou boules
        g.smoke = match env_or("BANC_FUMEES", String::new()).as_str() {
            "volumes" => SmokeSystem::Volumes,
            "images" => SmokeSystem::Images,
            "boules" => SmokeSystem::Boules,
            _ => g.smoke,
        };
        // BANC_STYLE_BOUE=0 à 3 : option « Boue » (simple, voxels, lisse, nappes)
        g.mud = MudStyle::ALL[env_or("BANC_STYLE_BOUE", g.mud as usize).min(3)];
        *graphics = g;
    }
    if *frame == 5 && std::env::var("BANC_EDITEUR").is_ok() {
        next.set(AppState::Editor);
        // (BANC_EDITEUR=bac : le bac à sable du menu)
        editor.wants_sandbox = env_or("BANC_EDITEUR", String::new()) == "bac";
        // (SIM_CIRCUIT : ce circuit, ouvert dans l'éditeur)
        let file = std::env::var("SIM_CIRCUIT").ok().and_then(|f| std::fs::read_to_string(f).ok());
        if let Some(data) = file.and_then(|t| serde_json::from_str::<CircuitData>(&t).ok()) {
            editor.load("", data);
        }
    }
    if *frame == 5 && ["BANC_EDITEUR", "BANC_GARAGE", "BANC_LOCAL", "BANC_RESEAU", "BANC_ECRAN"].iter().all(|v| std::env::var(v).is_err()) {
        let model = env_or("BANC_VOITURE", 1u8).min(car_count().saturating_sub(1));
        choice.0 = Some(model);
        net.enabled = false;
        net.role = Role::Host;
        net.my_index = Some(0);
        setup.bots = env_or("BANC_PNJ", 1u8).min(crate::ai::MAX_TEST_BOTS);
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
    forced_knobs();
    // BANC_VOLUTES : style des fumées (1 réaliste, 2 voxel)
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
        photo::take(file);
        return;
    }
    // (les premières secondes, le jeu charge et compile ses shaders)
    if t > 3.0 {
        times.push(time.delta_secs());
    }
    if t < duration || !shots.is_empty() {
        return;
    }
    println!("FUMEE {} paquets, {:.2} ms par pas (60 par seconde)", field.brick_count(), field.cost_ms);
    if !times.is_empty() {
        times.sort_by(f32::total_cmp);
        let mean = times.iter().sum::<f32>() / times.len() as f32;
        let slow = times[(times.len() * 99 / 100).min(times.len() - 1)];
        println!("IMAGES/S moyenne={:.0} pires_1%={:.0} (image moyenne {:.2} ms, {} images)", 1.0 / mean, 1.0 / slow, mean * 1000.0, times.len());
        times.clear();
        exit.send(AppExit::Success);
    }
}

/// BANC_GARAGE="modèle,caisse,capot,porte g,porte d,pare-chocs av,ar,pare-brise,vitres,pot,vitres pleines,chapeau[,pneus]"
/// (0 pour ce qui ne change pas ; plusieurs voitures séparées par « ; » :
/// toutes enregistrées dans le garage du banc, la première affichée)
/// BANC_GARAGE_TOUR=s : passe à la voiture suivante toutes les s secondes
fn garage_screen(
    mut frame: Local<u32>,
    mut garage: ResMut<Garage>,
    mut next: ResMut<NextState<AppState>>,
    (time, mut edit, mut choice): (Res<Time<Real>>, ResMut<crate::ui::garage::GarageEdit>, ResMut<LobbyChoice>),
    mut buttons: Query<(&crate::ui::garage::GarageAction, &mut Interaction)>,
    (mut keys, mut typed): (ResMut<ButtonInput<KeyCode>>, EventWriter<bevy::input::keyboard::KeyboardInput>),
) {
    *frame += 1;
    // BANC_GARAGE_CLIC=1 : peint en turquoise, met un chapeau, enregistre, puis relit le fichier
    if env_or("BANC_GARAGE_CLIC", 0u8) == 1 {
        use crate::ui::garage::GarageAction as A;
        let (was, now) = (time.elapsed_secs() - time.delta_secs(), time.elapsed_secs());
        let past = |t: f32| was < t && now >= t;
        let wanted = [(5.0, A::Color(5)), (5.2, A::Target(0)), (5.4, A::Hat(2))].into_iter().find(|w| past(w.0)).map(|w| w.1);
        for (action, mut state) in &mut buttons {
            if wanted == Some(*action) {
                *state = Interaction::Pressed;
            }
        }
        if past(5.8) {
            println!("GARAGE enregistré : {:?}", Garage::load().cars[0]);
        }
    }
    // BANC_CTRL="6:z 7:Z" : Ctrl+Z (ou Ctrl+Maj+Z) à ces instants
    let past = time.elapsed_secs() - time.delta_secs();
    for (at, key) in env_or("BANC_CTRL", String::new()).split([' ', '_']).filter_map(|s| s.split_once(':')) {
        let at: f32 = at.parse().unwrap_or(0.0);
        let held = [(KeyCode::ControlLeft, true), (KeyCode::ShiftLeft, key.chars().all(char::is_uppercase))];
        if past < at - 0.2 && time.elapsed_secs() >= at - 0.2 {
            held.iter().filter(|h| h.1).for_each(|h| keys.press(h.0));
        }
        if past < at && time.elapsed_secs() >= at {
            use bevy::input::{keyboard::{Key, KeyboardInput}, ButtonState};
            typed.send(KeyboardInput { key_code: KeyCode::KeyW, logical_key: Key::Character(key.into()), state: ButtonState::Pressed, repeat: false, window: Entity::PLACEHOLDER });
        }
        if past < at + 0.2 && time.elapsed_secs() >= at + 0.2 {
            held.iter().for_each(|h| keys.release(h.0));
        }
    }
    // BANC_ECHELLE="s,s" : à ces instants, clique sur « Sortir l'échelle »
    let before = time.elapsed_secs() - time.delta_secs();
    if env_or("BANC_ECHELLE", String::new()).split(',').filter_map(|s| s.trim().parse::<f32>().ok()).any(|s| before < s && time.elapsed_secs() >= s) {
        for (action, mut state) in &mut buttons {
            if *action == crate::ui::garage::GarageAction::Ladder {
                *state = Interaction::Pressed;
            }
        }
    }
    let tour: f32 = env_or("BANC_GARAGE_TOUR", 0.0);
    if *frame > 20 && tour > 0.0 {
        let slot = ((time.elapsed_secs() - 5.0).max(0.0) / tour) as usize % GARAGE_SLOTS;
        if slot != edit.slot {
            edit.open(&garage, slot);
        }
    }
    if *frame != 8 {
        return;
    }
    *garage = Garage::load();
    // BANC_FOND=miteux : ce fond de garage (`ROOMS`), et tous gagnés
    if let Ok(room) = std::env::var("BANC_FOND") {
        garage.rooms = ROOMS.iter().map(|r| r.id.to_string()).collect();
        garage.room = room;
    }
    // (cadeaux de BANC_NIVEAU)
    give_gifts(env_or("BANC_NIVEAU", String::new()).split(',').next().and_then(|l| l.parse().ok()).unwrap_or(0), &mut garage);
    for (slot, text) in env_or("BANC_GARAGE", String::new()).split(';').enumerate().take(GARAGE_SLOTS) {
        let Some((model, look)) = text.split_once(',').and_then(|(m, rest)| Some((m.trim().parse().ok()?, look_from(rest)?))) else { continue };
        garage.cars[slot] = Some(SavedCar::new(model, look));
    }
    choice.borrow(Some(0), "");
    next.set(AppState::Garage);
}

/// Une allure écrite en nombres : caisse, 8 pièces, vitres pleines, chapeau
/// (puis, si on veut, liseré des pneus, carrosserie seule et jante) ; « #ff8800 » :
/// couleur libre
pub(super) fn look_from(text: &str) -> Option<CarLook> {
    let tint = |x: &str| x.strip_prefix('#').map_or_else(|| x.parse().ok(), |h| Tint::from_str_radix(h, 16).ok().map(|h| h | 1 << 24));
    let given: Vec<Tint> = text.split(',').filter_map(|x| tint(x.trim())).collect();
    let mut look = PackedLook::default();
    if !(11..=look.len()).contains(&given.len()) {
        return None;
    }
    look[..given.len()].copy_from_slice(&given);
    Some(CarLook::unpack(look))
}

/// BANC_DECORS="5:3 7:9" : coche ces décors du bac à sable (place dans `SKIES`,
/// dès 0) à ces instants ; écrit quand chacun se voit, et la plus longue image
fn pick_skies(time: Res<Time<Real>>, mut choice: ResMut<LobbyChoice>, mut run: Local<Option<(usize, f32, Option<f32>, f32)>>) {
    let (was, now) = (time.elapsed_secs() - time.delta_secs(), time.elapsed_secs());
    if let Some((n, start, seen, worst)) = run.as_mut() {
        *worst = worst.max(time.delta_secs() * 1000.0);
        if seen.is_none() && current_sky().is_some_and(|s| s.id == SKIES[*n].id) {
            *seen = Some(now - *start);
        }
        if now - *start > 1.8 {
            println!("DECOR {} vu après {:.2} s, plus longue image {:.0} ms", SKIES[*n].id, seen.unwrap_or(-1.0), worst);
            *run = None;
        }
    }
    for (at, n) in env_or("BANC_DECORS", String::new()).split([' ', '_']).filter_map(|s| s.split_once(':')) {
        let (at, n): (f32, usize) = (at.parse().unwrap_or(0.0), n.parse().unwrap_or(0));
        if was < at && now >= at && n < SKIES.len() {
            choice.sky = SKIES[n].id.into();
            *run = Some((n, now, None, 0.0));
        }
    }
}

/// BANC_APPUIS="5:g 9:echap 10:entree 11:e 12:v" : touches frappées à ces instants
fn press_keys(time: Res<Time<Real>>, mut keys: ResMut<ButtonInput<KeyCode>>) {
    let (was, now) = (time.elapsed_secs() - time.delta_secs(), time.elapsed_secs());
    for (at, key) in env_or("BANC_APPUIS", String::new()).split([' ', '_']).filter_map(|s| s.split_once(':')) {
        let at: f32 = at.parse().unwrap_or(0.0);
        let code = match key {
            "g" => KeyCode::KeyG,
            "e" => KeyCode::KeyE,
            "v" => KeyCode::KeyV,
            "entree" => KeyCode::Enter,
            "tab" => KeyCode::Tab,
            "haut" => KeyCode::ArrowUp,
            "bas" => KeyCode::ArrowDown,
            "gauche" => KeyCode::ArrowLeft,
            "droite" => KeyCode::ArrowRight,
            _ => KeyCode::Escape,
        };
        // (Tab reste enfoncée : le tableau des scores ne se voit que pendant ce temps)
        let hold = if code == KeyCode::Tab { 2.0 } else { 0.1 };
        if was < at && now >= at {
            keys.press(code);
        } else if was < at + hold && now >= at + hold {
            keys.release(code);
        }
    }
}

/// BANC_JOUEUR=1 : boucles de son qui existent, et celles de notre voiture
fn voices(cars: Query<(&crate::audio::car::CarVoice, Has<LocalCar>)>, sinks: Query<&AudioSink>) {
    if let Some((mine, _)) = cars.iter().find(|c| c.1) {
        println!("BOUCLES {} en marche sur {} ; la nôtre : {}", sinks.iter().filter(|s| !s.is_paused()).count(), sinks.iter().count(), mine.real.report());
    }
}

/// BANC_ECRIT="6:45 7:entree 8:efface" : à ces instants, écrit ces lettres dans la case choisie
fn writes(real: Res<Time<Real>>, windows: Query<Entity, With<bevy::window::PrimaryWindow>>, mut keys: EventWriter<bevy::input::keyboard::KeyboardInput>, mut done: Local<usize>) {
    use bevy::input::{keyboard::{Key, KeyboardInput}, ButtonState};
    let (all, Ok(window)) = (env_or("BANC_ECRIT", String::new()), windows.get_single()) else { return };
    let Some((at, text)) = all.split_whitespace().nth(*done).and_then(|w| w.split_once(':')) else { return };
    if real.elapsed_secs() < at.parse().unwrap_or(0.0) {
        return;
    }
    *done += 1;
    let mut hit = |key_code: KeyCode, logical_key: Key| {
        for state in [ButtonState::Pressed, ButtonState::Released] {
            keys.send(KeyboardInput { key_code, logical_key: logical_key.clone(), state, repeat: false, window });
        }
    };
    match text {
        "entree" => hit(KeyCode::Enter, Key::Enter),
        "efface" => hit(KeyCode::Backspace, Key::Backspace),
        _ => text.chars().for_each(|c| hit(KeyCode::F24, Key::Character(c.to_string().into()))),
    }
}

/// BANC_ECRAN=menu, decors, progression, garage, rejoindre, salon, inviter, fin,
/// editeur, ou un onglet des paramètres (general, graphismes, audio, controles,
/// manette, test) ; puis, après « + », une page de choix : « menu+Mode ».
/// BANC_PNJ : PNJ choisis à l'accueil
fn open_screen(
    mut frame: Local<u32>,
    mut next: ResMut<NextState<AppState>>,
    (mut tab, mut pads): (ResMut<SettingsTab>, ResMut<ControlsTab>),
    mut picker: ResMut<crate::ui::picker::Picker>,
    (mut net, mut lobby, sel, me): (ResMut<Net>, ResMut<Lobby>, Res<crate::editor::SelectedCircuit>, Res<PlayerIdentity>),
    (mut home, mut setup): (ResMut<crate::ui::home::Home>, ResMut<MatchSetup>),
) {
    use crate::ui::picker::{open, Pick};
    *frame += 1;
    let name = env_or("BANC_ECRAN", String::new());
    let (screen, page) = name.split_once('+').unwrap_or((&name, ""));
    if *frame == 40 {
        let all = [Pick::Circuit, Pick::Mode, Pick::Rounds, Pick::Bots, Pick::Config, Pick::Car, Pick::Team, Pick::Name];
        if let Some(p) = all.into_iter().find(|p| format!("{p:?}") == page) {
            open(&mut picker, p, &me);
        }
    }
    if *frame == 5 {
        setup.bots = env_or("BANC_PNJ", 0u8).min(crate::ui::menus::MAX_SOLO_BOTS);
        setup.npc = setup.bots > 0;
    }
    if *frame == 30 {
        use crate::ui::home::Page;
        home.page = match screen {
            "decors" => Page::Skies,
            "progression" => Page::Progress,
            "inviter" => Page::Invite,
            _ => home.page,
        };
    }
    if *frame != 12 {
        return;
    }
    pads.0 = screen == "manette";
    *tab = match screen {
        "graphismes" => SettingsTab::Graphics,
        "audio" => SettingsTab::Audio,
        "controles" | "manette" => SettingsTab::Controls,
        "test" => SettingsTab::Test,
        _ => SettingsTab::General,
    };
    next.set(match screen {
        "menu" | "decors" | "progression" => return,
        "garage" => AppState::Garage,
        // (l'essai du menu Éditeur : voir `sphere::plug`)
        "sphere" | "boue" => return,
        "rejoindre" => AppState::Join,
        "editeur" => AppState::EditorMenu,
        "fin" => AppState::GameOver,
        "salon" | "inviter" => {
            if let Err(e) = host_create(&mut net, &mut lobby, &sel.id, &sel.mode) {
                println!("salon : {e}");
            }
            AppState::Lobby
        }
        _ => AppState::Settings,
    });
}

/// BANC_CAMERA="x,y,z,x,y,z" : caméra fixe (position, puis point visé)
fn fixed_camera(mut cameras: Query<&mut Transform, (With<Camera3d>, With<PlayerView>)>) {
    let Ok(s) = std::env::var("BANC_CAMERA") else { return };
    let v: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    if v.len() != 6 {
        return;
    }
    for mut tf in &mut cameras {
        *tf = Transform::from_xyz(v[0], v[1], v[2]).looking_at(Vec3::new(v[3], v[4], v[5]), Vec3::Y);
    }
}

/// BANC_SUIT="x,y,z[,x,y,z][,camion]" : caméra accrochée à notre voiture (ou au
/// camion), avec le point visé, dans son repère (avant = -z). BANC_PV=n : PV
/// de notre voiture, tenus pendant tout l'essai.
fn attached_camera(
    mut cameras: Query<&mut Transform, (With<Camera3d>, With<PlayerView>)>,
    mut me: Query<(&Transform, &mut Health), (With<LocalCar>, Without<Camera3d>)>,
    truck: Query<&Transform, (With<Truck>, Without<Camera3d>)>,
    time: Res<Time<Real>>,
    state: Res<State<AppState>>,
    mut next: ResMut<NextState<AppState>>,
    mut tab: ResMut<SettingsTab>,
) {
    let hp = env_or("BANC_PV", 0i32);
    for (_, mut h) in &mut me {
        if hp > 0 && !h.dead {
            h.hp = hp;
        }
    }
    // BANC_MENU=1 : page Paramètres > Graphismes à 3 s
    if env_or("BANC_MENU", 0u8) == 1 && time.elapsed_secs() > 3.0 && *state.get() == AppState::Playing {
        *tab = SettingsTab::Graphics;
        next.set(AppState::Settings);
    }
    let Ok(s) = std::env::var("BANC_SUIT") else { return };
    let v: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let on = if s.ends_with("camion") { truck.get_single().ok() } else { me.get_single().ok().map(|m| m.0) };
    let (Some(on), true) = (on, v.len() >= 3) else { return };
    let flat = Transform::from_translation(on.translation).with_rotation(Quat::from_rotation_y(on.rotation.to_euler(EulerRot::YXZ).0));
    let aim = if v.len() >= 6 { Vec3::new(v[3], v[4], v[5]) } else { Vec3::Y * 0.6 };
    for mut tf in &mut cameras {
        *tf = Transform::from_translation(flat.transform_point(Vec3::new(v[0], v[1], v[2]))).looking_at(flat.transform_point(aim), Vec3::Y);
    }
}

/// BANC_NEON_PHOTOS="6,9" : à chacun de ces instants de la partie, tout s'arrête et
/// la même image est prise sans puis avec le style néon (<BANC_NOM>_6s_neon0 et 1)
fn neon_shots(mut clock: ResMut<Time<Virtual>>, screen: Res<State<AppState>>, mut graphics: ResMut<Graphics>, (mut played, mut turn): (Local<f32>, Local<(usize, u32)>)) {
    if *screen.get() != AppState::Playing {
        return;
    }
    *played += clock.delta_secs();
    let Some(at) = env_or("BANC_NEON_PHOTOS", String::new()).split(',').filter_map(|s| s.trim().parse::<f32>().ok()).nth(turn.0) else { return };
    if *played < at {
        return;
    }
    clock.pause();
    // (90 images chacun : le programme de la carte graphique a le temps de se préparer)
    let (neon, wait) = (turn.1 / 90, turn.1 % 90);
    if wait == 0 {
        graphics.neon = neon == 1;
    }
    if neon > 1 {
        clock.unpause();
        *turn = (turn.0 + 1, 0);
        return;
    }
    if wait == 88 {
        photo::take(format!("{SHOTS_DIR}/{}_{at}s_neon{neon}.png", env_or("BANC_NOM", "capture".to_string())));
    }
    turn.1 += 1;
}

/// BANC_SAUT=n : n captures, tous les dixièmes de seconde, dès que le camion
/// attaque une montée ou le tremplin ajouté (noms : <BANC_NOM>_saut0, 1, 2...)
fn jump_shots(time: Res<Time>, trucks: Query<&Truck>, mut state: Local<Option<(f32, u32)>>) {
    let Ok(truck) = trucks.get_single() else { return };
    // (avec SIM_TREMPLIN : quand il prend ce tremplin)
    let up = if std::env::var("SIM_TREMPLIN").is_ok() { truck.jump.is_some() } else { truck.slope > TRUCK_SOOT_SLOPE.get() };
    if state.is_none() && up {
        println!("SAUT à {:.1} s", time.elapsed_secs());
        *state = Some((time.elapsed_secs(), 0));
    }
    let Some((start, n)) = state.as_mut() else { return };
    if *n < env_or("BANC_SAUT", 0u32) && time.elapsed_secs() >= *start + *n as f32 * 0.1 {
        let file = format!("{SHOTS_DIR}/{}_saut{n}.png", env_or("BANC_NOM", "capture".to_string()));
        photo::take(file);
        *n += 1;
    }
}

fn turn_window(real: Res<Time<Real>>, windows: Query<Entity, With<bevy::window::PrimaryWindow>>, winit: NonSend<bevy::winit::WinitWindows>, mut turns: Local<u32>) {
    if real.elapsed_secs() > env_or("BANC_TOURNE", 5.0) * (*turns + 1) as f32 {
        *turns += 1;
        // (la vraie fenêtre, pas celle de Bevy : il l'apprend ensuite, comme sur un téléphone)
        for w in windows.iter().filter_map(|e| winit.get_window(e)) {
            let mut size = w.inner_size();
            std::mem::swap(&mut size.width, &mut size.height);
            let _ = w.request_inner_size(size);
        }
    }
}

/// BANC_DEBUG : le menu de debug, à des instants donnés (aussi `croix` : celle
/// de sa fenêtre, `quitte` : celle du jeu). Dans un essai (BANC_ECRAN=sphere).
fn debug_steps(
    real: Res<Time<Real>>,
    mut menu: ResMut<crate::ui::debug_menu::DebugMenu>,
    windows: Query<(Entity, &Window, Has<bevy::window::PrimaryWindow>)>,
    monitors: Query<&bevy::window::Monitor>,
    mut closes: EventWriter<bevy::window::WindowCloseRequested>,
    mut done: Local<usize>,
    mut seen: Local<String>,
) {
    let line = windows.iter().map(|(_, w, game)| format!("[jeu={game} {:?} {}x{} devant={}]", w.position, w.width(), w.height(), w.focused)).collect::<Vec<_>>().join(" ");
    if *seen != line {
        println!("FENETRES {:.1} s ouvert={} {line}", real.elapsed_secs(), menu.open);
        *seen = line;
    }
    let steps = env_or("BANC_DEBUG", String::new());
    let Some((at, what)) = steps.split_whitespace().nth(*done).and_then(|s| s.split_once(':')) else { return };
    if real.elapsed_secs() < at.parse().unwrap_or(0.0) {
        return;
    }
    if *done == 0 {
        println!("ECRANS {:?}", monitors.iter().map(|m| (m.physical_position, m.physical_size())).collect::<Vec<_>>());
    }
    *done += 1;
    println!("DEBUG {what}");
    match what {
        "ouvre" => menu.open = true,
        "ferme" => menu.open = false,
        "detache" => menu.place.detached = true,
        "rattache" => menu.place.detached = false,
        _ => {
            for (window, _, game) in &windows {
                if game == (what == "quitte") {
                    closes.send(bevy::window::WindowCloseRequested { window });
                }
            }
        }
    }
}

/// BANC_CLICS="4:900,20 5:910,60" : clics de souris (instant depuis le
/// lancement, place dans la fenêtre) pour les écrans faits avec egui (éditeur,
/// salon...) ; la vraie souris ne bouge pas. Écrit l'écran et le nombre de PNJ.
/// « 4:900,20>950,60 » : glisse de l'un à l'autre.
/// BANC_EDITEUR=1 : ouvre l'éditeur au lieu de lancer une partie.
fn clicks(
    real: Res<Time<Real>>,
    // (BANC_CLICS_MENU=1 : dans la fenêtre du menu de debug)
    windows: Query<(Entity, Has<bevy::window::PrimaryWindow>), With<Window>>,
    state: Res<State<AppState>>,
    bots: Query<(), With<crate::ai::Bot>>,
    mut moves: EventWriter<CursorMoved>,
    mut buttons: EventWriter<bevy::input::mouse::MouseButtonInput>,
    mut fingers: EventWriter<bevy::input::touch::TouchInput>,
    // (clics faits, étape du clic en cours, dernière ligne écrite)
    mut local: Local<(usize, u8, String)>,
) {
    let line = format!("ECRAN {:?} pnj={}", state.get(), bots.iter().count());
    if line != local.2 {
        println!("{line}");
        local.2 = line;
    }
    let all = env_or("BANC_CLICS", String::new());
    let Some((at, place)) = all.split_whitespace().nth(local.0).and_then(|c| c.split_once(':')) else { return };
    let (place, hold) = place.split_once('!').map_or((place, 0.0), |(a, h)| (a, h.parse::<f32>().unwrap_or(0.0)));
    let (place, to) = place.split_once('>').map_or((place, None), |(a, b)| (a, Some(b)));
    let (Ok(at), Some((x, y)), Some((window, _))) =
        (at.parse::<f32>(), place.split_once(','), windows.iter().find(|(_, game)| *game != (env_or("BANC_CLICS_MENU", 0u8) == 1))) else { return };
    if real.elapsed_secs() < at {
        return;
    }
    // une étape par image : la souris arrive, appuie, relâche
    use bevy::input::ButtonState::{Pressed, Released};
    let position = Vec2::new(x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0));
    let to = to.and_then(|t| t.split_once(',')).map(|(x, y)| Vec2::new(x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0)));
    // (glissé : douze étapes en plus, bouton tenu)
    const PULL: u8 = 12;
    let last = if to.is_some() { 2 + PULL } else { 2 };
    // (« !2 » à la fin d'un glissé : le bouton n'est lâché que 2 s après)
    if local.1 == last && real.elapsed_secs() < at + hold {
        return;
    }
    if env_or("BANC_TACTILE", 0u8) == 1 || env_or("BANC_DOIGT", 0u8) == 1 {
        use bevy::input::touch::{TouchInput, TouchPhase};
        let phase = match local.1 {
            0 => TouchPhase::Started,
            n if n == last => TouchPhase::Ended,
            _ => TouchPhase::Moved,
        };
        let position = position.lerp(to.unwrap_or(position), (local.1 as f32 / PULL as f32).min(1.0));
        fingers.send(TouchInput { phase, position, window, force: None, id: local.0 as u64 });
        local.1 += 1;
        if local.1 > last {
            (local.0, local.1) = (local.0 + 1, 0);
        }
        return;
    }
    match local.1 {
        0 => {
            moves.send(CursorMoved { window, position, delta: None });
        }
        n if n == 1 || n == last => {
            buttons.send(bevy::input::mouse::MouseButtonInput { button: MouseButton::Left, state: if n == 1 { Pressed } else { Released }, window });
        }
        n => {
            let position = position.lerp(to.unwrap_or(position), (n - 1) as f32 / PULL as f32);
            moves.send(CursorMoved { window, position, delta: None });
        }
    }
    local.1 += 1;
    if local.1 > last {
        (local.0, local.1) = (local.0 + 1, 0);
    }
}

/// BANC_TOUR="2:0.6 3:0.75" : une capture quand le camion passe à cet endroit
/// (0 à 1) de son n-ième tour (noms : <BANC_NOM>_tour2_60). BANC_VITE=5 : le
/// temps va 5 fois plus vite entre-temps, mais normalement 2 s avant chaque photo.
fn lap_shots(
    trucks: Query<&Truck>,
    real: Res<Time<Real>>,
    mut clock: ResMut<Time<Virtual>>,
    // (tours et fraction de tour faits, photos prises, instant de la dernière)
    mut state: Local<Option<(f32, f32, usize, f32)>>,
    mut exit: EventWriter<AppExit>,
) {
    let Ok(wanted) = std::env::var("BANC_TOUR") else { return };
    let Ok(truck) = trucks.get_single() else { return };
    let at = truck.angle.rem_euclid(TAU) / TAU;
    let (done, last, taken, when) = state.get_or_insert((1.0 + at, at, 0, 0.0));
    *done += (at - *last + 0.5).rem_euclid(1.0) - 0.5;
    *last = at;
    let next = wanted.split_whitespace().nth(*taken).and_then(|w| w.split_once(':')).and_then(|(n, u)| Some((n.parse::<u32>().ok()?, u.parse::<f32>().ok()?)));
    let Some((lap, place)) = next else {
        // (le temps d'écrire la dernière image)
        if *taken > 0 && real.elapsed_secs() > *when + 1.5 {
            exit.send(AppExit::Success);
        }
        return;
    };
    let left = (lap as f32 + place - *done) * TAU * layout().truck_r;
    let speed = if left > truck.speed.max(1.0) * 2.0 { env_or("BANC_VITE", 1.0_f32).max(0.1) } else { 1.0 };
    if clock.relative_speed() != speed {
        clock.set_relative_speed(speed);
    }
    if left <= 0.0 {
        photo::take(format!("{SHOTS_DIR}/{}_tour{lap}_{:.0}.png", env_or("BANC_NOM", "capture".to_string()), place * 100.0));
        *taken += 1;
        *when = real.elapsed_secs();
    }
}

/// BANC_TOUCHES="1-4:gaz+frein+droite 5-6:gaz+boost" : touches tenues entre ces
/// instants (s) : gaz, arriere, frein (à main), gauche, droite, boost, roquette,
/// huile. BANC_PLACE=0.45 : posée au départ à cet endroit du circuit (0 à 1).
/// BANC_EVENEMENT=1 : événement « fumée » du camion à 1 s ; 2 : « invisible »
fn keys(
    mut playing: Local<f32>,
    time: Res<Time>,
    state: Res<State<AppState>>,
    mut me: Query<(&mut VehicleControls, &mut Inventory, &ActiveEffects, &mut Transform, &mut VehicleBody), With<LocalCar>>,
    mut event: ResMut<TruckEvent>,
    mut rockets: Local<f32>,
    mut game: ResMut<TeamGame>,
    mut touch: ResMut<TouchState>,
) {
    if !at_wheel(state.get()) {
        return;
    }
    let before = *playing;
    *playing += time.delta_secs();
    if before < 1.0 && *playing >= 1.0 && env_or("BANC_EVENEMENT", 0u8) > 0 {
        event.forced = Some(match env_or("BANC_EVENEMENT", 0u8) {
            2 => TruckEventKind::Invisible,
            3 => TruckEventKind::Double,
            4 => TruckEventKind::Essence,
            5 => TruckEventKind::Caisse,
            6 => TruckEventKind::Huile,
            _ => TruckEventKind::Fumee,
        });
    }
    if let Some(at) = std::env::var("BANC_PLACE").ok().and_then(|v| v.parse::<f32>().ok()).filter(|_| before < 0.3) {
        let lay = layout();
        let p = lay.point(at * TAU, lay.mid_r);
        for (.., mut tf, mut body) in &mut me {
            tf.translation = Vec3::new(p.x, tf.translation.y, p.y);
            body.yaw = TremplinData::yaw_along(&lay, p).to_radians();
            tf.rotation = Quat::from_rotation_y(body.yaw);
        }
    }
    for part in env_or("BANC_TOUCHES", String::new()).split_whitespace() {
        let Some((when, what)) = part.split_once(':') else { continue };
        let Some((a, b)) = when.split_once('-').and_then(|(a, b)| Some((a.parse::<f32>().ok()?, b.parse::<f32>().ok()?))) else { continue };
        if !(a..b).contains(&*playing) {
            continue;
        }
        for (mut c, mut inv, fx, mut tf, _) in &mut me {
            for k in what.split('+') {
                match k {
                    // garé sur la première place de la station
                    "station" => {
                        if let Some(st) = layout().data.stations.first() {
                            let (p, dir) = st.bay_middle(0);
                            tf.translation = Vec3::new(p.x, tf.translation.y, p.y);
                            tf.rotation = Quat::from_rotation_y((-dir.x).atan2(-dir.y));
                        }
                    }
                    // pareil, mais de travers et à cheval sur deux places
                    "travers" => {
                        if let Some(st) = layout().data.stations.first() {
                            let (p, dir) = (st.world(0.0, -3.8), st.axes().0);
                            tf.translation = Vec3::new(p.x, tf.translation.y, p.y);
                            tf.rotation = Quat::from_rotation_y((-dir.x).atan2(-dir.y) + 0.5);
                        }
                    }
                    "gaz" => c.throttle = true,
                    "arriere" => c.brake = true,
                    "frein" => c.handbrake = true,
                    "gauche" => c.steer = 1.0,
                    "droite" => c.steer = -1.0,
                    // (une toutes les 0,7 s)
                    "roquette" | "huile" if *playing - *rockets > 0.7 => {
                        *rockets = *playing;
                        (inv.rocket, inv.oil) = (1, 1);
                        force_tier(&mut inv);
                        c.select = Some(if k == "huile" { ItemKind::Oil } else { ItemKind::Rocket });
                        c.use_item = true;
                    }
                    // foot : la balle arrive dans notre sac ; puis on la choisit ; puis on tire
                    "balle" => {
                        game.ball.phase = crate::teams::ball::BallPhase::Carried;
                        game.ball.holder = 0;
                    }
                    // le fléau : la boule sort ; puis on la lâche
                    "fleau" if fx.flail == Tow::None => {
                        inv.flail = 1;
                        c.select = Some(ItemKind::Flail);
                        c.use_item = true;
                    }
                    "lache" => c.detach = true,
                    // (le bouton du téléphone : une fois au début du créneau)
                    "emote" if before < a => touch.emote = true,
                    "choisirballe" => c.select = Some(ItemKind::Ball),
                    "tirballe" => c.use_item = true,
                    "boost" if fx.boost.is_none() => {
                        if inv.booster == 0 {
                            inv.booster = 1;
                            force_tier(&mut inv);
                        }
                        c.select = Some(ItemKind::Booster);
                        c.use_item = true;
                    }
                    _ => {}
                }
            }
        }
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
        net.booms.push(Boom { pos, owner: KILLER_NONE, mine: None, id: 0 });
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

/// BANC_CRATERES="x,z;x,z" : quatre explosions (de 1 s à 2 s) à chacun de ces
/// endroits, en mètres sur le circuit : jusqu'au plus profond des cratères
fn craters(mut playing: Local<f32>, mut done: Local<u32>, time: Res<Time>, state: Res<State<AppState>>, mut net: ResMut<Net>) {
    if *state.get() != AppState::Playing {
        return;
    }
    *playing += time.delta_secs();
    if *done >= 4 || *playing < 1.0 + *done as f32 * 0.25 {
        return;
    }
    *done += 1;
    for p in env_or("BANC_CRATERES", String::new()).split(';') {
        let v: Vec<f32> = p.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if let [x, z] = v[..] {
            net.booms.push(Boom { pos: Vec2::new(x, z), owner: KILLER_NONE, mine: None, id: 0 });
        }
    }
}

/// BANC_LABOURE="x,z,x,z" : quatre roues vont et viennent entre ces deux endroits
/// du circuit, à 20 m/s, un peu à côté à chaque passage : le pire cas pour le
/// sol, à comparer avec `SIDE_DIG=0` puis `1`
fn plough_ground(mut run: Local<f32>, time: Res<Time>, state: Res<State<AppState>>, mut ground: ResMut<Ground>) {
    let v: Vec<f32> = env_or("BANC_LABOURE", String::new()).split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let (&[a, b, c, d], AppState::Playing) = (v.as_slice(), state.get()) else { return };
    let (from, to) = (Vec2::new(a, b), Vec2::new(c, d));
    let step = 20.0 * time.delta_secs().min(0.1);
    *run += step;
    let trip = *run / from.distance(to).max(1.0);
    let k = if trip as u32 % 2 == 0 { trip.fract() } else { 1.0 - trip.fract() };
    let across = (to - from).normalize_or(Vec2::X).perp();
    let shift = (trip.floor() * 1.7) % 6.0 - 3.0;
    for wheel in [-0.8, 0.8] {
        let p = from.lerp(to, k) + across * (shift + wheel);
        // (deux essieux : deux fois le même sillon)
        for _ in 0..2 {
            ground.terrain.carve(p.x, p.y, step * RUT_PER_METER.get());
        }
    }
}

/// BANC_MINE="devant,droite[,s]" : une mine à cette distance (m) de notre voiture,
/// posée après `s` secondes de jeu (1). BANC_HUILE : pareil, une flaque de goudron
fn lay_mine(mut playing: Local<f32>, time: Res<Time>, state: Res<State<AppState>>, mut net: ResMut<Net>, me: Query<&Transform, (With<LocalCar>, Without<Bot>)>) {
    if *state.get() != AppState::Playing {
        return;
    }
    let before = *playing;
    *playing += time.delta_secs();
    let v: Vec<f32> = env_or("BANC_MINE", env_or("BANC_HUILE", String::new())).split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let at = v.get(2).copied().unwrap_or(1.0);
    let (true, [ahead, side, ..], Ok(tf)) = (before < at && *playing >= at, v.as_slice(), me.get_single()) else { return };
    let pos = tf.translation.xz() + tf.forward().xz().normalize_or_zero() * *ahead + tf.right().xz().normalize_or_zero() * *side;
    if std::env::var("BANC_MINE").is_ok() {
        net.mines.push(MineObj { id: 900_000, pos, owner: 0 });
    } else {
        spawn_item(&mut net, 1, pos, tf.forward().xz(), v.get(3).map_or(0, |k| *k as u8), KILLER_NONE);
    }
}

/// BANC_PRIMES=s : sous notre voiture, une mine de l'autre joueur ; sous la
/// sienne, une flaque à nous. Écrit le nombre de flaques à chaque changement
fn prize_test(mut playing: Local<f32>, time: Res<Time>, state: Res<State<AppState>>, mut net: ResMut<Net>, me: Query<(&Transform, &DrivenCar, &CarModel), With<LocalCar>>, other: Query<(&Transform, &RemoteCar)>, mut puddles: Local<usize>) {
    if *state.get() != AppState::Playing {
        return;
    }
    let (before, at) = (*playing, env_or("BANC_PRIMES", 3.0));
    *playing += time.delta_secs();
    if let (true, Ok((tf, car, model)), Some((there, his))) = (before < at && *playing >= at, me.get_single(), other.iter().next()) {
        let (x, z) = car_dims(model.0).wheels[0];
        net.mines.push(MineObj { id: 900_001, pos: tf.transform_point(Vec3::new(x, 0.0, z)).xz(), owner: his.index });
        spawn_item(&mut net, 1, there.translation.xz(), Vec2::X, 0, car.slot);
    }
    if *puddles != net.oil.len() {
        *puddles = net.oil.len();
        println!("FLAQUES {} à {:.2} s", *puddles, *playing);
    }
}

/// BANC_FOULE=1 : ce que la foule du Colisée (ou la mer du lagon, ou la guerre) fait entendre
fn crowd_log(
    real: Res<Time<Real>>,
    roar: Res<crate::world::scenery::colosseum::Roar>,
    music: Query<&AudioSink, With<RaceMusic>>,
    crowd: Query<(&crate::world::scenery::colosseum::CrowdNoise, &AudioSink)>,
    sea: Query<&AudioSink, With<crate::world::scenery::lagoon::SeaNoise>>,
    war: Query<(&crate::world::scenery::war::WarNoise, &AudioSink)>,
    (tanks, choppers): (Query<&crate::world::scenery::war::Tank>, Query<&crate::world::scenery::war::Chopper>),
    mut next: Local<f32>,
) {
    if real.elapsed_secs() < *next {
        return;
    }
    *next = real.elapsed_secs() + 0.5;
    let sea: f32 = sea.iter().map(|s| s.volume()).sum();
    let of = |ola: bool| crowd.iter().filter(|c| c.0.0 == ola).map(|c| c.1.volume()).sum::<f32>();
    let music: f32 = music.iter().map(|s| s.volume()).sum();
    println!("FOULE t={:.1} cris={:.2} musique={music:.4} grondement={:.4} ola={:.4} mer={sea:.4}", real.elapsed_secs(), roar.0, of(false), of(true));
    if !war.is_empty() {
        let of = |n: usize| war.iter().filter(|w| w.0.0 == n).map(|w| w.1.volume()).sum::<f32>();
        println!("GUERRE front={:.4} helico={:.4} chars={} sur {}, helicopteres={} sur {}", of(0), of(1), tanks.iter().filter(|t| t.alive()).count(), tanks.iter().len(), choppers.iter().filter(|c| c.alive()).count(), choppers.iter().len());
    }
}

/// BANC_TIER=1 à 3 : tier de nos objets (touches `roquette`, `huile`, `boost`,
/// et BANC_HUD)
fn force_tier(inv: &mut Inventory) {
    let tier = env_or("BANC_TIER", 0u8);
    if tier > 0 {
        (inv.rocket_tier, inv.booster_tier, inv.oil_kind) = (tier, tier, OilKind::from_number(tier - 1));
        inv.booster = if tier == 2 { BOOST_CHARGES.get() as u8 } else { 1 };
    }
}

/// BANC_NIVEAU="niveau,points[,gain]" : niveau solo du joueur pour cet essai (avec
/// ses cadeaux) ; avec un gain, l'écran de fin (BANC_ECRAN=fin) montre la barre
fn force_level(mut levels: ResMut<Levels>, mut garage: ResMut<Garage>, mut points: ResMut<MatchPoints>) {
    let v: Vec<u32> = env_or("BANC_NIVEAU", String::new()).split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let [level, now, ..] = v[..] else { return };
    levels.solo = Track { level, points: now, ..default() };
    (garage.rims.clear(), garage.hats.clear(), garage.rooms.clear());
    give_gifts(level, &mut garage);
    if let Some(gain) = v.get(2) {
        points.show(levels.solo, *gain, "Victoire contre 3 PNJ".into());
    }
}

/// BANC_VICTOIRE="place,s" : fin de partie, cette voiture (ou équipe) a gagné (en
/// réseau : chez l'hôte seulement, les autres l'apprennent de lui)
fn force_winner(mut playing: Local<f32>, time: Res<Time<Real>>, state: Res<State<AppState>>, mut next: ResMut<NextState<AppState>>, setup: Res<MatchSetup>, (board, mut game): (Res<Scoreboard>, ResMut<TeamGame>), mut victory: ResMut<Victory>, mut was: Local<bool>, mut outcome: ResMut<crate::game::MatchOutcome>) {
    if victory.running() != *was {
        *was = !*was;
        println!("VICTOIRE {} {:?} à {:.2} s", if *was { "commence" } else { "finie" }, victory.winner, time.elapsed_secs());
    }
    if *state.get() != AppState::Playing {
        return;
    }
    let v: Vec<f32> = env_or("BANC_VICTOIRE", String::new()).split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let before = *playing;
    *playing += time.delta_secs();
    if let [slot, at, ..] = v[..] {
        if before < at && *playing >= at {
            // (l'arbitre fait le reste, comme en vrai : aussi chez les autres joueurs)
            if active_mode().rules.refereed() && v.len() < 3 {
                game.winner = Some(slot as u8);
                game.series.champion = game.winner;
                game.series.pause = 0.0;
                return;
            }
            if active_mode().rules.teams() {
                victory.celebrate_team(setup.epoch, slot as u8, &game, &board);
                // (un 3e nombre : toutes les voitures défilent, comme une grande équipe)
                if let (Some(_), Some(crew)) = (v.get(2), victory.crew.as_mut()) {
                    crew.0 = game.teams.keys().copied().collect();
                }
            } else {
                victory.celebrate(setup.epoch, slot as u8, board.name(slot as u8));
            }
            outcome.won = slot as u8 == 0;
            outcome.text = Some(format!("{} a gagné !", board.name(slot as u8)));
            next.set(AppState::GameOver);
        }
    }
}

/// BANC_HUD=1 : de quoi voir tout le HUD (roquette choisie, chat, éliminations)
fn fill_hud(mut playing: Local<f32>, time: Res<Time>, state: Res<State<AppState>>, mut chat: ResMut<Chat>, mut board: ResMut<Scoreboard>, mut me: Query<(&mut Inventory, &mut Lives), With<LocalCar>>) {
    if *state.get() != AppState::Playing {
        return;
    }
    let before = *playing;
    *playing += time.delta_secs();
    // (à 7 s : un message en cours d'écriture)
    if before < 7.0 && *playing >= 7.0 {
        chat.typing = true;
        chat.draft = "j'arrive".into();
    }
    if before < 4.0 && *playing >= 4.0 {
        chat.add("Aelig", "le camion fume !");
        chat.add("Eliaz", "qui a ma portière ? Je la cherche depuis le début du tour");
        for (killer, victim, kind) in [("Bot Morvan", "Bot Gwenn", DeathKind::Car), ("Bot Izold", "Bot Izold", DeathKind::Truck), ("Bot Malo", "Bot Malo", DeathKind::Alone)] {
            board.show(FeedEvent { seq: 0, killer: killer.into(), victim: victim.into(), kind });
        }
        if let Ok((mut inv, mut lives)) = me.get_single_mut() {
            inv.selected = if env_or("BANC_BOOST", 0u8) == 1 { ItemKind::Booster } else { ItemKind::Rocket };
            (inv.rocket, inv.oil) = (1, 1);
            force_tier(&mut inv);
            inv.shield = 0;
            lives.0 = lives.0.min(2);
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

/// BANC_SANS_HUD=1 : cache tous les textes, la mini-carte et le chat
fn no_hud(mut roots: Query<&mut Visibility, (With<Node>, Without<Parent>)>, mut settings: ResMut<Settings>) {
    settings.show_minimap = false;
    settings.show_chat = false;
    if HUD_ON.get() {
        HUD_ON.set(false);
    }
    for mut v in &mut roots {
        v.set_if_neq(Visibility::Hidden);
    }
}

/// BANC_REGLAGES="NOM=valeur,NOM=valeur" : réglages du menu F1 forcés (fenêtre
/// et simulation)
pub(crate) fn forced_knobs() {
    for pair in env_or("BANC_REGLAGES", String::new()).split(',').filter_map(|p| p.split_once('=')) {
        // (couleurs : rouge/vert/bleu, de 0 à 1)
        let parts: Vec<f32> = pair.1.split('/').filter_map(|v| v.trim().parse().ok()).collect();
        if let (Some(e), 3) = (crate::config::knobs::find_knob(pair.0.trim()), parts.len()) {
            e.knob.set_value(&crate::config::knobs::KnobVal::List(parts), e.min, e.max);
            continue;
        }
        if let (Some(e), Ok(v)) = (crate::config::knobs::find_knob(pair.0.trim()), pair.1.trim().parse::<f64>()) {
            // (cases à cocher : 0 ou 1)
            e.knob.set_value(&crate::config::knobs::KnobVal::Num(v), e.min, e.max);
            e.knob.set_value(&crate::config::knobs::KnobVal::Bool(v != 0.0), e.min, e.max);
        }
    }
}
