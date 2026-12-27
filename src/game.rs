//! Le jeu complet : branche tous les plugins, fixe l'ordre des grandes étapes
//! de chaque image, gère l'enchaînement des écrans, et met la scène en place.

use crate::*;

/// Grandes étapes d'une image, dans cet ordre. Chaque plugin range ses
/// systèmes dans l'une d'elles : l'ordre reste lisible ici, en un seul endroit.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum GameSet {
    /// Commandes des véhicules : clavier du joueur, cerveau des PNJ
    Input,
    /// Lire les messages réseau reçus
    NetReceive,
    /// Faire avancer le camion et ses rampes
    Truck,
    /// Objets (chez l'hôte) et explosions
    Items,
    /// Conduite et physique des voitures
    Physics,
    /// Roues : suspension, rotation
    VehicleVisuals,
    Camera,
    /// Envoyer notre état, placer les voitures distantes
    NetSend,
    /// Afficher les objets posés ou en vol
    ItemVisuals,
    /// Ornières et maillage du relief
    Terrain,
    Hud,
}

pub(crate) struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        // réglages de la config choisie pour les parties (avant tout le reste)
        init_configs();
        app.add_plugins(crate::config::controls::ControlsPlugin);
        app.init_state::<AppState>()
            .init_resource::<MatchOutcome>()
            .insert_resource(ClearColor(SKY_COLOR.col()))
            .configure_sets(
                Update,
                (
                    GameSet::Input,
                    GameSet::NetReceive,
                    GameSet::Truck,
                    GameSet::Items,
                    GameSet::Physics,
                    GameSet::VehicleVisuals,
                    GameSet::Camera,
                    GameSet::NetSend,
                    GameSet::ItemVisuals,
                    GameSet::Terrain,
                    GameSet::Hud,
                )
                    .chain(),
            )
            // hors partie (menus, éditeur), aucune étape du jeu ne tourne
            .configure_sets(
                Update,
                (
                    GameSet::Input,
                    GameSet::NetReceive,
                    GameSet::Truck,
                    GameSet::Items,
                    GameSet::Physics,
                    GameSet::VehicleVisuals,
                    GameSet::Camera,
                    GameSet::NetSend,
                    GameSet::ItemVisuals,
                    GameSet::Terrain,
                    GameSet::Hud,
                )
                    .run_if(world_running),
            )
            .add_plugins((
                EventsPlugin,
                crate::net::NetPlugin,
                crate::vehicle::VehiclePlugin,
                crate::ui::UiPlugin,
                crate::world::WorldPlugin,
                crate::truck::TruckPlugin,
                crate::items::ItemsPlugin,
                crate::physics::PhysicsPlugin,
                (crate::player::PlayerPlugin, crate::player::couch::CouchPlugin),
                crate::camera::CameraPlugin,
                crate::fx::FxPlugin,
                crate::audio::SoundPlugin,
                crate::ai::AiPlugin,
                crate::teams::TeamPlugin,
                crate::sphere::SpherePlugin,
            ))
            .add_plugins(crate::content::ContentPlugin)
            .add_plugins(crate::social::SocialPlugin)
            .add_systems(Startup, setup)
            .add_systems(Update, (game_flow, log_vehicle_events).after(GameSet::Physics));
    }
}

/// Enchaînement des écrans déclenché par la partie elle-même
/// Issue de la partie, pour l'écran de fin
#[derive(Resource, Default)]
pub(crate) struct MatchOutcome {
    /// Dernier en vie : gagné ; plus de vies : perdu
    pub(crate) won: bool,
    /// Le plus grand nombre de joueurs en vie vus ensemble dans la partie
    /// (seul sur la piste, on ne gagne pas d'office)
    peak: usize,
    epoch: Option<u32>,
    /// Multijoueur local : la phrase de l'écran de fin
    pub(crate) text: Option<String>,
    /// Mode en équipes : l'équipe qui gagne
    pub(crate) team: Option<u8>,
}

/// Enchaînement des écrans déclenché par la partie elle-même, selon la règle
/// du mode en cours :
/// - dernier debout : perdu quand on n'a plus de vies, gagné quand on est le
///   dernier joueur en vie (PNJ et joueurs en réseau comptent)
/// - tours : le premier à boucler le nombre de tours gagne (PNJ et joueurs
///   en réseau comptent)
/// - en équipes, à jauges ou en plusieurs manches : quand l'arbitre (chez
///   l'hôte) annonce le vainqueur (teams/mod.rs)
#[allow(clippy::too_many_arguments)]
fn game_flow(
    mut out_of_lives: EventReader<OutOfLives>,
    mut next_screen: ResMut<NextState<AppState>>,
    screen: Res<State<AppState>>,
    setup: Res<MatchSetup>,
    net: Res<Net>,
    mut outcome: ResMut<MatchOutcome>,
    local: Query<(&DrivenCar, &RaceProgress), With<LocalCar>>,
    (play, seats): (Res<LocalPlay>, Query<(&Seat, &DrivenCar, &RaceProgress)>),
    bots: Query<(&DrivenCar, &RaceProgress), With<crate::ai::Bot>>,
    (game, board): (Res<TeamGame>, Res<Scoreboard>),
) {
    if outcome.epoch != Some(setup.epoch) {
        *outcome = MatchOutcome { epoch: Some(setup.epoch), ..default() };
    }
    let eliminated = out_of_lives.read().count() > 0;
    let mode = active_mode();
    let rules = &mode.rules;
    if rules.refereed() {
        // (l'arbitre a désigné le vainqueur ; on laisse voir la fin un instant)
        let done = game.epoch == Some(setup.epoch) && game.series.pause >= ROUND_END.get();
        if let Some(w) = game.series.champion.filter(|_| done && *screen.get() == AppState::Playing) {
            let teams = rules.teams();
            outcome.won = w != DRAW && game.side(net.my_index.unwrap_or(0)) == w;
            outcome.team = Some(w).filter(|_| teams && w != DRAW);
            let score = if rules.rounds > 1 { format!(" ({})", game.series.score_line(w)) } else { String::new() };
            outcome.text = match w {
                DRAW => Some("Personne n'a gagné !".into()),
                _ if teams => Some(format!("{} a gagné !{score}", board.side_name(w, true).replacen('l', "L", 1))),
                _ if play.on() || !outcome.won => Some(format!("{} a gagné !{score}", board.name(w))),
                _ => Some(format!("Vous avez gagné !{score}")),
            };
            next_screen.set(AppState::GameOver);
        }
        return;
    }
    if play.on() {
        if *screen.get() == AppState::Playing && seats.iter().count() == play.seats.len() && seats.iter().all(|(_, c, _)| c.placed_as.is_some()) {
            let humans: Vec<_> = seats.iter().map(|(s, c, r)| (s.0, !c.out, r.laps)).collect();
            let bots: Vec<_> = bots.iter().map(|(c, r)| (!c.out, r.laps)).collect();
            if let Some(text) = local_result(&humans, &bots, &active_mode().rules, &mut outcome.peak) {
                outcome.text = Some(text);
                next_screen.set(AppState::GameOver);
            }
        }
        return;
    }
    if eliminated {
        outcome.won = false;
        next_screen.set(AppState::GameOver);
        return;
    }
    if *screen.get() != AppState::Playing {
        return;
    }
    let Ok((me, my_race)) = local.get_single() else { return };
    if me.out || me.placed_as.is_none() {
        return;
    }
    if mode.rules.win == WinRule::Laps {
        let goal = mode.rules.laps.max(1);
        if my_race.laps >= goal {
            outcome.won = true;
            next_screen.set(AppState::GameOver);
        } else if bots.iter().any(|(_, r)| r.laps >= goal) || (net.enabled && net.remote.values().any(|(s, _)| s[9] >= goal as f32)) {
            outcome.won = false;
            next_screen.set(AppState::GameOver);
        }
        return;
    }
    let bots_alive = bots.iter().filter(|(d, _)| !d.out).count();
    let remote_alive = if net.enabled {
        net.remote.values().filter(|(s, _)| status_base(s[7]) != STATUS_OUT).count()
    } else {
        0
    };
    let alive = 1 + bots_alive + remote_alive;
    outcome.peak = outcome.peak.max(alive);
    if outcome.peak >= 2 && alive == 1 {
        outcome.won = true;
        next_screen.set(AppState::GameOver);
    }
}

/// Multijoueur local : la partie est finie quand quelqu'un gagne selon le
/// mode, ou quand plus aucun joueur n'est en course. Joueurs : (place, en
/// course, tours) ; PNJ : (en course, tours). `peak` : voir `MatchOutcome`.
fn local_result(humans: &[(u8, bool, u32)], bots: &[(bool, u32)], rules: &ModeRules, peak: &mut usize) -> Option<String> {
    let won = |s: u8| Some(format!("{} a gagné !", seat_name(s)));
    if rules.win == WinRule::Laps {
        let goal = rules.laps.max(1);
        if let Some(h) = humans.iter().filter(|h| h.1 && h.2 >= goal).max_by_key(|h| h.2) {
            return won(h.0);
        }
        if bots.iter().any(|b| b.1 >= goal) {
            return Some("Un PNJ a gagné !".into());
        }
    }
    let racing: Vec<u8> = humans.iter().filter(|h| h.1).map(|h| h.0).collect();
    let alive = racing.len() + bots.iter().filter(|b| b.0).count();
    *peak = (*peak).max(alive);
    match racing[..] {
        [] if alive > 0 => Some("Les PNJ ont gagné !".into()),
        [] => Some("Égalité !".into()),
        [last] if alive == 1 && *peak >= 2 && rules.win != WinRule::Laps => won(last),
        _ => None,
    }
}

/// Journal de la partie dans la console (utile pour déboguer)
fn log_vehicle_events(
    mut damaged: EventReader<VehicleDamaged>,
    mut destroyed: EventReader<VehicleDestroyed>,
    mut respawned: EventReader<VehicleRespawned>,
) {
    for e in damaged.read() {
        info!("{:?} : -{} PV (reste {})", e.entity, e.amount, e.hp_left);
    }
    for e in destroyed.read() {
        info!("{:?} hors service en {:.1?} (vies restantes : {})", e.entity, e.position, e.lives_left);
    }
    for e in respawned.read() {
        info!("{:?} de retour en jeu", e.entity);
    }
}

pub(crate) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
) {
    let fonts = HudFonts {
        regular: asset_server.load("fonts/DejaVuSans.ttf"),
        bold: asset_server.load("fonts/DejaVuSans-Bold.ttf"),
    };
    // Caméra, lumière
    commands.spawn((
        Camera3d::default(),
        PlayerView(0),
        Transform::from_xyz(40.0, 6.0, -12.0).looking_at(Vec3::new(40.0, 1.0, 0.0), Vec3::Y),
    ));
    // (couleur, force et direction : réglages SUN_*, AMBIENT_*, appliqués
    // par `apply_lighting`, y compris en direct depuis le menu de debug)
    commands.spawn((
        DirectionalLight {
            illuminance: SUN_ILLUMINANCE.get(),
            color: SUN_COLOR.col(),
            shadows_enabled: true,
            ..default()
        },
        sun_transform(),
    ));
    commands.insert_resource(AmbientLight {
        color: AMBIENT_COLOR.col(),
        brightness: AMBIENT_BRIGHTNESS.get(),
    });

    // La piste, les murs, l'herbe, le décor et les arbres dépendent du
    // circuit : ils sont construits par `apply_circuit` (world/build.rs)
    let terrain = Terrain::new(layout());

    // Voiture locale (placée sur la grille dès que son numéro est connu)
    // Voitures voxel exportées depuis Blender (caisse + roue pour chaque modèle)
    // (une entrée par voiture du registre de contenu ; rien pour les voitures simples)
    let models = load_car_models(&asset_server);
    // En attendant le choix au menu, notre voiture a l'apparence d'origine
    let (entity, body) = spawn_car(
        &mut commands,
        &mut meshes,
        &mut materials,
        &models,
        0,
        (CarLook::default(), 0),
        Transform::from_translation(start_slot(0).0),
        true,
    );
    commands.entity(entity).insert((
        (LocalCar, Seat(0)),
        DrivenCar::new(0, body),
        VehicleBody::new(PI),
        VehicleControls::default(),
        Health::default(),
        Lives::default(),
        Inventory::default(),
        ActiveEffects::default(),
        RaceProgress::default(),
        SkidTrail::default(),
        CarAudioState::default(),
        RearWheelSpin::default(),
    ));

    // Texte d'informations (le HUD de course : ui/race_hud.rs)
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: 22.0,
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            // (sous les cercles des rivaux)
            top: Val::Vh(13.0),
            left: Val::Px(14.0),
            ..default()
        },
        Hud,
    ));

    commands.insert_resource(models);
    // sons : chaque voiture simulée ici a ses propres boucles (moteur...)
    let car_sounds = load_car_sounds(&asset_server);
    let voice = CarVoice::spawn(&mut commands, &car_sounds);
    commands.entity(entity).insert(voice);
    commands.insert_resource(car_sounds);
    setup_ambience_sounds(&mut commands, &asset_server);

    // Traces de pneus : un seul maillage/matériau réutilisé pour chaque trace posée
    // Cube unité aplati : on l'étire à la bonne taille via `scale` à chaque trace.
    let skid_mesh = meshes.add(Cuboid::new(1.0, 0.02, 1.0));
    let skid_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.04, 0.04, 0.04),
        perceptual_roughness: 1.0,
        ..default()
    });
    let mud_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.07, 0.04, 0.025),
        perceptual_roughness: 0.35, // boue mouillée, un peu brillante
        ..default()
    });
    commands.insert_resource(SkidAssets { mesh: skid_mesh, mat: skid_mat, mud_mat });

    // Effets : boule de feu (lumineuse) et fumée (grise, semi-transparente)
    commands.insert_resource(FxAssets {
        boom_mesh: meshes.add(Sphere::new(0.6)),
        boom_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.55, 0.1),
            emissive: LinearRgba::rgb(8.0, 3.0, 0.4),
            unlit: true,
            ..default()
        }),
        smoke_mesh: meshes.add(Sphere::new(0.35)),
        cracked_glass_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(0.86, 0.9, 0.95, 0.85),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.95,
            ..default()
        }),
        glass_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(0.7, 0.85, 0.95, 0.7),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.1,
            reflectance: 0.8,
            ..default()
        }),
        shard_mesh: meshes.add(Cuboid::new(0.09, 0.03, 0.07)),
        chip_mesh: meshes.add(Cuboid::new(0.08, 0.08, 0.08)),
        voxel_mesh: meshes.add(Cuboid::from_length(VOXEL_SIZE * 0.95)),
        regen_flash_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(0.7, 1.0, 1.0, 0.45),
            emissive: LinearRgba::rgb(4.0, 9.0, 10.0),
            alpha_mode: AlphaMode::Add,
            unlit: true,
            ..default()
        }),
        regen_spark_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.6, 1.0, 1.0),
            emissive: LinearRgba::rgb(3.0, 9.0, 10.0),
            unlit: true,
            ..default()
        }),
        spark_mesh: meshes.add(Cuboid::new(0.05, 0.05, 0.22)),
        spark_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.93, 0.62),
            emissive: LinearRgba::rgb(12.0, 6.0, 1.0),
            unlit: true,
            ..default()
        }),
    });

    commands.insert_resource(fonts);

    // Camion-PNJ avec rampe, posé dans la zone neutre
    spawn_truck(&mut commands, &asset_server, &mut meshes, &mut materials);
    let start_u = layout().truck_u;
    commands.insert_resource(Ground {
        obstacles: vec![build_truck_obstacle(start_u, layout().truck_height(start_u), 0.0, [RAMP_REST_ANGLE.get(); 2])],
        terrain,
    });
}

/// Modèles 3D des voitures voxel de la liste des voitures actuelle (caisse et
/// roue de chaque modèle ; rien pour les voitures simples)
pub(crate) fn load_car_models(asset_server: &AssetServer) -> CarModels {
    CarModels {
        wheels: cars()
            .iter()
            .map(|c| c.prefix().map(|p| asset_server.load(GltfAssetLabel::Scene(0).from_asset(format!("{p}_roue.glb")))))
            .collect(),
        parts: cars()
            .iter()
            .map(|c| {
                c.prefix().map(|p| PartKind::ALL.map(|k| asset_server.load(GltfAssetLabel::Scene(0).from_asset(format!("{p}_{}.glb", k.file_suffix())))))
            })
            .collect(),
    }
}

/// La liste des voitures a changé (partie en réseau, retour aux menus) :
/// modèles 3D rechargés
pub(crate) fn reload_car_assets(
    version: Res<CarsVersion>,
    asset_server: Res<AssetServer>,
    mut models: ResMut<CarModels>,
) {
    if !version.is_changed() || version.is_added() {
        return;
    }
    *models = load_car_models(&asset_server);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_match_ends() {
        let base = active_mode().rules.clone();
        let mut rules = ModeRules { win: WinRule::LastStanding, ..base.clone() };
        let mut peak = 0;
        let end = |h: &[(u8, bool, u32)], b: &[(bool, u32)], r: &ModeRules, p: &mut usize| local_result(h, b, r, p);
        assert_eq!(end(&[(0, true, 0), (1, true, 0)], &[], &rules, &mut peak), None);
        assert_eq!(end(&[(0, false, 0), (1, true, 0)], &[(true, 0)], &rules, &mut peak), None);
        assert_eq!(end(&[(0, false, 0), (1, true, 0)], &[], &rules, &mut peak).as_deref(), Some("Joueur 2 a gagné !"));
        assert_eq!(end(&[(0, false, 0), (1, false, 0)], &[(true, 0)], &rules, &mut peak).as_deref(), Some("Les PNJ ont gagné !"));
        // course aux tours : le dernier en vie doit quand même finir
        rules = ModeRules { win: WinRule::Laps, laps: 3, ..base };
        assert_eq!(end(&[(0, false, 1), (1, true, 2)], &[], &rules, &mut peak), None);
        assert_eq!(end(&[(0, true, 3), (1, true, 2)], &[(true, 2)], &rules, &mut peak).as_deref(), Some("Joueur 1 a gagné !"));
    }
}
