//! Le jeu complet : branche tous les plugins, fixe l'ordre des grandes étapes
//! de chaque image, gère l'enchaînement des écrans, et met la scène en place.

use crate::*;

/// Grandes étapes d'une image, dans cet ordre. Chaque plugin range ses
/// systèmes dans l'une d'elles : l'ordre reste lisible ici, en un seul endroit.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum GameSet {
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
        app.init_state::<AppState>()
            .insert_resource(ClearColor(Color::srgb(0.53, 0.75, 0.95)))
            .configure_sets(
                Update,
                (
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
            ))
            .add_systems(Startup, setup)
            .add_systems(Update, (game_flow, log_vehicle_events).after(GameSet::Physics));
    }
}

/// Enchaînement des écrans déclenché par la partie elle-même
fn game_flow(mut out_of_lives: EventReader<OutOfLives>, mut next_screen: ResMut<NextState<AppState>>) {
    if out_of_lives.read().count() > 0 {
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
    commands.spawn((
        DirectionalLight {
            illuminance: 12_000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(60.0, 120.0, 40.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(AmbientLight {
        color: Color::WHITE,
        brightness: 400.0,
    });

    // Herbe : un disque au centre + une couronne à l'extérieur, mais RIEN sous
    // l'anneau de la piste. Un grand plan d'herbe unique recouvrait le creux
    // (plus bas que l'herbe) et le masquait vu de loin : voitures et camion
    // semblaient alors traverser le sol.
    let grass_mat = materials.add(Color::srgb(0.25, 0.55, 0.25));
    // Les formes 2D sont dans le plan XY, face vers +Z : on les couche à plat.
    let lay_flat = Quat::from_rotation_x(-FRAC_PI_2);
    commands.spawn((
        Mesh3d(meshes.add(Circle::new(INNER_R - 0.6).mesh().resolution(96))),
        MeshMaterial3d(grass_mat.clone()),
        Transform::from_xyz(0.0, -0.1, 0.0).with_rotation(lay_flat),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Annulus::new(OUTER_R + 0.6, 250.0).mesh().resolution(96))),
        MeshMaterial3d(grass_mat),
        Transform::from_xyz(0.0, -0.1, 0.0).with_rotation(lay_flat),
    ));

    // Piste : un vrai maillage continu, construit depuis la grille de hauteurs
    // du terrain (bosse, creux, irrégularités), coloré par zone via la
    // couleur de chaque sommet (la ligne de départ y est peinte aussi).
    let terrain = Terrain::new();
    let terrain_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE, // la couleur vient des sommets
        perceptual_roughness: 0.95,
        ..default()
    });
    for c in 0..TERRAIN_CHUNKS {
        commands.spawn((
            Mesh3d(meshes.add(build_chunk_mesh(&terrain, c))),
            MeshMaterial3d(terrain_mat.clone()),
            Transform::default(),
            TerrainChunk(c),
        ));
    }

    // Murs/vibreurs rouge et blanc, intérieur et extérieur, suivant eux aussi le relief
    const SEGMENTS: usize = 96;
    let red = materials.add(Color::srgb(0.85, 0.1, 0.1));
    let white = materials.add(Color::srgb(0.9, 0.9, 0.9));
    for (radius, offset) in [(INNER_R, -0.3), (OUTER_R, 0.3)] {
        let wall_r = radius + offset;
        let chord = 2.0 * wall_r * (PI / SEGMENTS as f32).sin() * 1.02;
        let mesh = meshes.add(Cuboid::new(0.6, 0.8, chord));
        for i in 0..SEGMENTS {
            let a = TAU * i as f32 / SEGMENTS as f32;
            let h = track_height(a);
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(if i % 2 == 0 { red.clone() } else { white.clone() }),
                Transform::from_xyz(wall_r * a.cos(), 0.4 + h, wall_r * a.sin())
                    .with_rotation(Quat::from_rotation_y(-a)),
            ));
        }
    }

    // Quelques arbres pour donner une impression de vitesse
    let trunk = meshes.add(Cylinder::new(0.4, 3.0));
    let leaves = meshes.add(Sphere::new(2.0));
    let trunk_mat = materials.add(Color::srgb(0.4, 0.25, 0.1));
    let leaves_mat = materials.add(Color::srgb(0.1, 0.4, 0.15));
    for i in 0..40 {
        let t = i as f32;
        let angle = t * 2.399_963; // angle d'or : répartition régulière
        let radius = if i % 2 == 0 {
            OUTER_R + 8.0 + (t * 7.13).sin().abs() * 30.0
        } else {
            (INNER_R - 8.0) - (t * 3.7).cos().abs() * 16.0
        };
        let pos = Vec3::new(radius * angle.cos(), 0.0, radius * angle.sin());
        commands.spawn((
            Mesh3d(trunk.clone()),
            MeshMaterial3d(trunk_mat.clone()),
            Transform::from_translation(pos + Vec3::Y * 1.5),
        ));
        commands.spawn((
            Mesh3d(leaves.clone()),
            MeshMaterial3d(leaves_mat.clone()),
            Transform::from_translation(pos + Vec3::Y * 4.0),
        ));
    }

    // Voiture locale (placée sur la grille dès que son numéro est connu)
    // Voitures voxel exportées depuis Blender (caisse + roue pour chaque modèle)
    let models = CarModels {
        bodies: VOXEL_CARS
            .iter()
            .map(|d| asset_server.load(GltfAssetLabel::Scene(0).from_asset(format!("models/{}_caisse.glb", d.file))))
            .collect(),
        wheels: VOXEL_CARS
            .iter()
            .map(|d| asset_server.load(GltfAssetLabel::Scene(0).from_asset(format!("models/{}_roue.glb", d.file))))
            .collect(),
    };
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
    commands.entity(entity).insert(LocalCar {
        speed: 0.0,
        yaw: PI,
        vel: Vec3::ZERO,
        rot: Quat::from_rotation_y(PI),
        ang_vel: Vec3::ZERO,
        wheel_offset: [0.0; 4],
        no_wheel_time: 0.0,
        flipped: false,
        last_angle: 0.0,
        progress: 0.0,
        laps: 0,
        lap_time: 0.0,
        last: None,
        best: None,
        placed_as: None,
        body,
        inv_booster: 0,
        inv_oil: 0,
        inv_rocket: 0,
        selected: ItemKind::Booster,
        boost_timer: None,
        stun_timer: None,
        zone: Zone::Pickup,
        use_armed: false,
        skid_timer: 0.0,
        skid_prev: None,
        hp: MAX_HP,
        immune: 0.0,
        dead: false,
        dead_wait: 0.0,
        hit_cooldown: 0.0,
        heal_acc: 0.0,
        lives: START_LIVES,
        snd_skid: 0.0,
        snd_scrape: 0.0,
        snd_impact: 0.0,
        snd_land: 0.0,
        snd_throttle: false,
        snd_mud: 0.0,
        contact_modes: [CONTACT_NONE; BODY_POINT_COUNT + 4],
    });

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

    // Compteurs d'inventaire, en bas à droite
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(14.0),
            right: Val::Px(16.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::End,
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
        });

    commands.insert_resource(models);
    setup_car_sounds(&mut commands, &asset_server);
    setup_ambience_sounds(&mut commands, &asset_server);

    // Traces de pneus : un seul maillage/matériau réutilisé pour chaque trace posée
    // Cube unité aplati : on l'étire à la bonne taille via `scale` à chaque trace.
    let skid_mesh = meshes.add(Cuboid::new(1.0, 0.02, 1.0));
    let skid_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.04, 0.04, 0.04),
        perceptual_roughness: 1.0,
        ..default()
    });
    commands.insert_resource(SkidAssets { mesh: skid_mesh, mat: skid_mat });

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
                for i in 0..MAX_HP {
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
        });
    commands.insert_resource(fonts);

    // Camion-PNJ avec rampe, posé dans la zone neutre
    spawn_truck(&mut commands, &asset_server);
    commands.insert_resource(Ground {
        obstacles: vec![build_truck_obstacle(
            TRUCK_START_ANGLE,
            track_height(TRUCK_START_ANGLE),
            0.0,
            [RAMP_REST_ANGLE; 2],
        )],
        terrain,
    });
}
