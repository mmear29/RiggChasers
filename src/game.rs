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
                (crate::player::PlayerPlugin, crate::player::couch::CouchPlugin, crate::victory::VictoryPlugin),
                crate::camera::CameraPlugin,
                crate::fx::FxPlugin,
                crate::audio::SoundPlugin,
                crate::ai::AiPlugin,
                crate::teams::TeamPlugin,
                (crate::sphere::SpherePlugin, crate::sandbox::SandboxPlugin, crate::shop::ShopPlugin),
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
///
/// Le vainqueur est ensuite fêté devant tout le monde (victory.rs). En réseau,
/// c'est l'hôte qui le désigne : les autres attendent son annonce.
#[allow(clippy::too_many_arguments)]
pub(crate) fn game_flow(
    mut out_of_lives: EventReader<OutOfLives>,
    mut next_screen: ResMut<NextState<AppState>>,
    (screen, ret): (Res<State<AppState>>, Res<SettingsReturn>),
    setup: Res<MatchSetup>,
    net: Res<Net>,
    mut outcome: ResMut<MatchOutcome>,
    (play, seats): (Res<LocalPlay>, Query<(&Seat, &DrivenCar, &RaceProgress)>),
    bots: Query<(&DrivenCar, &RaceProgress), With<crate::ai::Bot>>,
    (game, board, news): (Res<TeamGame>, Res<Scoreboard>, Res<crate::teams::sync::HostNews>),
    (mut victory, lobby): (ResMut<Victory>, Res<Lobby>),
) {
    if outcome.epoch != Some(setup.epoch) {
        *outcome = MatchOutcome { epoch: Some(setup.epoch), ..default() };
    }
    let eliminated = out_of_lives.read().count() > 0;
    // (essai de boue : on y roule autant qu'on veut)
    if layout().data.lab || !racing(screen.get(), &ret) {
        return;
    }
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
            if teams {
                victory.celebrate_team(setup.epoch, w, &game, &board);
            } else {
                victory.celebrate(setup.epoch, w, board.name(w));
            }
        }
        return;
    }
    let over = *screen.get() == AppState::GameOver;
    if eliminated && !play.on() && !over {
        outcome.won = false;
        next_screen.set(AppState::GameOver);
    }
    // (seul ou sur cet écran, la partie s'arrête avec ses joueurs ; en réseau,
    // un éliminé attend de voir qui gagne)
    if victory.winner.is_some() || !(*screen.get() == AppState::Playing || over && net.enabled) {
        return;
    }
    let mine: Vec<Racer> = seats.iter().filter(|(_, c, _)| c.placed_as.is_some()).map(|(_, c, r)| Racer { slot: c.slot, racing: !c.out, laps: r.laps }).collect();
    if mine.is_empty() || mine.len() < play.seats.len() {
        return;
    }
    let winner = if net.enabled && matches!(net.role, Role::Client(_)) {
        news.winner.filter(|w| lobby.started_epoch == Some(w.0)).map(|w| w.1)
    } else {
        // (à égalité de tours, les joueurs d'ici d'abord)
        let mut field = mine.clone();
        field.extend(bots.iter().map(|(c, r)| Racer { slot: c.slot, racing: !c.out, laps: r.laps }));
        if net.enabled {
            field.extend(net.remote.iter().map(|(slot, (s, _))| Racer { slot: *slot, racing: status_base(s[7]) != STATUS_OUT, laps: s[9].max(0.0) as u32 }));
        }
        find_winner(&field, rules, &mut outcome.peak)
    };
    if let Some(w) = winner {
        outcome.won = mine.iter().any(|r| r.slot == w);
        outcome.text = (play.on() || !outcome.won).then(|| format!("{} a gagné !", board.name(w)));
        victory.celebrate(setup.epoch, w, board.name(w));
        next_screen.set(AppState::GameOver);
    } else if play.on() && mine.iter().all(|r| !r.racing) {
        // (plus un seul joueur : la partie s'arrête sans attendre les PNJ)
        let left = bots.iter().any(|(c, _)| !c.out);
        outcome.text = Some(if left { "Les PNJ ont gagné !" } else { "Égalité !" }.into());
        next_screen.set(AppState::GameOver);
    }
}

/// Une voiture, vue par la règle de fin de partie
#[derive(Clone, Copy)]
struct Racer {
    slot: u8,
    racing: bool,
    laps: u32,
}

/// Le vainqueur, s'il y en a déjà un : le premier au bout de ses tours, ou le
/// dernier en vie. `peak` : voir `MatchOutcome`.
fn find_winner(field: &[Racer], rules: &ModeRules, peak: &mut usize) -> Option<u8> {
    if rules.win == WinRule::Laps {
        let goal = rules.laps.max(1);
        let best = field.iter().filter(|r| r.racing).map(|r| r.laps).max().filter(|l| *l >= goal)?;
        return field.iter().find(|r| r.racing && r.laps == best).map(|r| r.slot);
    }
    let alive: Vec<u8> = field.iter().filter(|r| r.racing).map(|r| r.slot).collect();
    *peak = (*peak).max(alive.len());
    (*peak >= 2 && alive.len() == 1).then(|| alive[0])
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
    let terrain = Terrain::new((*layout()).clone());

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
    );
    commands.entity(entity).insert((
        (LocalCar, Seat(0)),
        DrivenCar::new(0, body),
        VehicleBody::new(PI),
        VehicleControls::default(),
        Health::default(),
        Lives::default(),
        Inventory::default(),
        Perks::default(),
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
                let load = |p: &str, k: PartKind| c.has_part(k).then(|| asset_server.load(GltfAssetLabel::Scene(0).from_asset(format!("{p}_{}.glb", k.file_suffix()))));
                c.prefix().map(|p| PartKind::ALL.map(|k| load(p, k)))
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
    fn the_right_car_wins() {
        let base = active_mode().rules.clone();
        let mut rules = ModeRules { win: WinRule::LastStanding, ..base.clone() };
        let mut peak = 0;
        let mut end = |field: &[(u8, bool, u32)], rules: &ModeRules| {
            let field: Vec<Racer> = field.iter().map(|r| Racer { slot: r.0, racing: r.1, laps: r.2 }).collect();
            find_winner(&field, rules, &mut peak)
        };
        // (seul sur la piste depuis le début : personne ne gagne)
        assert_eq!(end(&[(0, true, 0)], &rules), None);
        assert_eq!(end(&[(0, true, 0), (1, true, 0)], &rules), None);
        assert_eq!(end(&[(0, false, 0), (1, true, 0), (5, true, 0)], &rules), None);
        assert_eq!(end(&[(0, false, 0), (1, true, 0)], &rules), Some(1));
        assert_eq!(end(&[(0, false, 0), (1, false, 0)], &rules), None);
        // course aux tours : le dernier en vie doit quand même finir
        rules = ModeRules { win: WinRule::Laps, laps: 3, ..base };
        assert_eq!(end(&[(0, false, 1), (1, true, 2)], &rules), None);
        assert_eq!(end(&[(0, true, 3), (1, true, 2), (4, true, 3)], &rules), Some(0));
        assert_eq!(end(&[(0, false, 3), (1, true, 2)], &rules), None);
    }
}
