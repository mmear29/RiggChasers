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
                    .run_if(match_running),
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
                crate::player::PlayerPlugin,
                crate::camera::CameraPlugin,
                crate::fx::FxPlugin,
                crate::audio::SoundPlugin,
                crate::ai::AiPlugin,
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
}

/// Enchaînement des écrans déclenché par la partie elle-même, selon la règle
/// du mode en cours :
/// - dernier debout : perdu quand on n'a plus de vies, gagné quand on est le
///   dernier joueur en vie (PNJ et joueurs en réseau comptent)
/// - tours : le premier à boucler le nombre de tours gagne (PNJ et joueurs
///   en réseau comptent)
#[allow(clippy::too_many_arguments)]
fn game_flow(
    mut out_of_lives: EventReader<OutOfLives>,
    mut next_screen: ResMut<NextState<AppState>>,
    screen: Res<State<AppState>>,
    setup: Res<MatchSetup>,
    net: Res<Net>,
    mut outcome: ResMut<MatchOutcome>,
    local: Query<(&DrivenCar, &RaceProgress), With<LocalCar>>,
    bots: Query<(&DrivenCar, &RaceProgress), With<crate::ai::Bot>>,
) {
    if outcome.epoch != Some(setup.epoch) {
        *outcome = MatchOutcome { won: false, peak: 0, epoch: Some(setup.epoch) };
    }
    if out_of_lives.read().count() > 0 {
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
    let mode = active_mode();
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
        color_for(0),
        Transform::from_translation(start_slot(0).0),
        true,
    );
    commands.entity(entity).insert((
        LocalCar,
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

    // HUD
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: 22.0,
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(10.0),
            left: Val::Px(14.0),
            ..default()
        },
        Hud,
    ));

    // Compteurs d'inventaire, en bas à gauche (en bas à droite : la mini-carte)
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(14.0),
            left: Val::Px(16.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Start,
            row_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|p| {
            p.spawn((
                Text::new("Booster x0"),
                TextFont { font: fonts.regular.clone(), font_size: 20.0, ..default() },
                TextColor(Color::srgb(0.25, 0.45, 0.95)), // bleu
                InvCounter(ItemKind::Booster),
            ));
            p.spawn((
                Text::new("Huile x0"),
                TextFont { font: fonts.regular.clone(), font_size: 20.0, ..default() },
                TextColor(Color::srgb(0.65, 0.25, 0.85)), // violet
                InvCounter(ItemKind::Oil),
            ));
            p.spawn((
                Text::new("Roquette x0"),
                TextFont { font: fonts.regular.clone(), font_size: 20.0, ..default() },
                TextColor(Color::srgb(0.85, 0.15, 0.15)), // rouge
                InvCounter(ItemKind::Rocket),
            ));
            p.spawn((
                Text::new("Mine x0"),
                TextFont { font: fonts.regular.clone(), font_size: 20.0, ..default() },
                TextColor(Color::srgb(0.95, 0.55, 0.1)), // orange
                InvCounter(ItemKind::Mine),
            ));
            p.spawn((
                Text::new("Bouclier x0"),
                TextFont { font: fonts.regular.clone(), font_size: 20.0, ..default() },
                TextColor(Color::srgb(0.35, 0.75, 1.0)), // bleu clair
                InvCounter(ItemKind::Shield),
            ));
            p.spawn((
                Text::new("Fumée x0"),
                TextFont { font: fonts.regular.clone(), font_size: 20.0, ..default() },
                TextColor(Color::srgb(0.8, 0.82, 0.86)), // gris clair
                InvCounter(ItemKind::Smoke),
            ));
        });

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
        smoke_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(0.22, 0.22, 0.22, 0.55),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 1.0,
            ..default()
        }),
        tire_smoke_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(0.92, 0.92, 0.9, 0.25),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 1.0,
            ..default()
        }),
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
        chip_mats: car_chip_mats(&mut materials),
        spark_mesh: meshes.add(Cuboid::new(0.06, 0.06, 0.22)),
        spark_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.8, 0.3),
            emissive: LinearRgba::rgb(12.0, 6.0, 1.0),
            unlit: true,
            ..default()
        }),
    });

    // Barre de vie : 100 petits carrés en haut au centre de l'écran
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            top: Val::Px(8.0),
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|p| {
            p.spawn((
                Node {
                    column_gap: Val::Px(1.0),
                    padding: UiRect::all(Val::Px(3.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
            ))
            .with_children(|row| {
                for i in 0..MAX_HP.get() {
                    row.spawn((
                        Node {
                            width: Val::Px(5.0),
                            height: Val::Px(14.0),
                            ..default()
                        },
                        BackgroundColor(HP_GREEN),
                        HpPip(i),
                    ));
                }
            });
            // Vies restantes, sous la barre de vie
            p.spawn((
                Text::new(""),
                TextFont { font: fonts.bold.clone(), font_size: 20.0, ..default() },
                TextColor(Color::srgb(0.95, 0.2, 0.25)),
                LivesText,
            ));
            // Événement camion en cours
            p.spawn((
                Text::new(""),
                TextFont { font: fonts.bold.clone(), font_size: 22.0, ..default() },
                TextColor(Color::srgb(1.0, 0.8, 0.15)),
                TruckEventText,
            ));
        });
    commands.insert_resource(fonts);

    // Camion-PNJ avec rampe, posé dans la zone neutre
    spawn_truck(&mut commands, &asset_server);
    let start_u = layout().truck_u;
    commands.insert_resource(Ground {
        obstacles: vec![build_truck_obstacle(start_u, track_height(start_u), 0.0, [RAMP_REST_ANGLE.get(); 2])],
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

/// Matériau des éclats de peinture de chaque voiture
fn car_chip_mats(materials: &mut Assets<StandardMaterial>) -> Vec<Handle<StandardMaterial>> {
    cars()
        .iter()
        .map(|c| Color::from(LinearRgba::rgb(c.paint[0], c.paint[1], c.paint[2])))
        .map(|c| materials.add(StandardMaterial { base_color: c, perceptual_roughness: 0.5, ..default() }))
        .collect()
}

/// La liste des voitures a changé (partie en réseau, retour aux menus) :
/// modèles 3D et éclats de peinture rechargés
pub(crate) fn reload_car_assets(
    version: Res<CarsVersion>,
    asset_server: Res<AssetServer>,
    mut models: ResMut<CarModels>,
    mut fx: ResMut<FxAssets>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if !version.is_changed() || version.is_added() {
        return;
    }
    *models = load_car_models(&asset_server);
    fx.chip_mats = car_chip_mats(&mut materials);
}
