//! PNJ (pilotes gérés par l'ordinateur).
//!
//! Un PNJ est une voiture comme les autres (`DrivenCar`) : mêmes composants,
//! même physique, mêmes règles (PV, vies, objets, soins, voxels, dégâts,
//! sons...). La seule différence est qui tient le volant : à la place du
//! clavier, son cerveau (`BotBrain`) remplit chaque image ses
//! `VehicleControls`, à partir de ce qu'il voit du monde (`Perception`).
//!
//! - `profile.rs` : niveaux de difficulté (réflexes, précision, prudence...)
//! - `perception.rs` : la photo du monde partagée par tous les PNJ
//! - `steering.rs` : outils de conduite (repérage sur l'anneau, viser, vitesse)
//! - `brain.rs` : décisions et conduite
//!
//! Ajouter des PNJ : augmenter `MatchSetup::bots` (une place sur la grille et
//! une couleur chacun), avec le niveau voulu.

pub(crate) mod brain;
pub(crate) mod perception;
pub(crate) mod profile;
pub(crate) mod steering;

use crate::*;

/// Un pilote géré par l'ordinateur
#[derive(Component)]
pub(crate) struct Bot {
    pub(crate) profile: BotProfile,
    pub(crate) brain: BotBrain,
}

/// Réglages de la partie qui concernent les PNJ
#[derive(Resource)]
pub(crate) struct MatchSetup {
    /// Option du menu de choix de voiture : affronter un PNJ en solo
    pub(crate) npc: bool,
    /// Nombre de PNJ quand l'option est cochée
    pub(crate) bots: u8,
    pub(crate) difficulty: Difficulty,
    /// Une partie est en cours (les PNJ ont leur place sur la piste)
    pub(crate) in_match: bool,
    /// Change à chaque nouvelle partie : les PNJ sont alors recréés à neuf
    pub(crate) epoch: u32,
    /// Graine fixe (essais reproductibles) ; sinon tirée de l'horloge
    pub(crate) seed: Option<u32>,
    /// PNJ éliminés pendant cette partie (plus aucune vie)
    pub(crate) eliminated: u8,
}

impl Default for MatchSetup {
    fn default() -> Self {
        MatchSetup { npc: false, bots: 1, difficulty: Difficulty::Average, in_match: false, epoch: 0, seed: None, eliminated: 0 }
    }
}

impl MatchSetup {
    /// Une nouvelle partie commence (ou recommence)
    pub(crate) fn start_match(&mut self) {
        self.in_match = true;
        self.eliminated = 0;
        self.epoch = self.epoch.wrapping_add(1);
    }

    /// Retour aux menus : plus de PNJ sur la piste
    pub(crate) fn end_match(&mut self) {
        self.in_match = false;
        self.epoch = self.epoch.wrapping_add(1);
    }
}

pub(crate) struct AiPlugin;

impl Plugin for AiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<MatchSetup>()
            .add_systems(Update, manage_bots.before(GameSet::Input))
            .add_systems(Update, bot_think.in_set(GameSet::Input).after(keyboard_controls))
            .add_systems(Update, update_bot_hud.in_set(GameSet::Hud));
    }
}

fn seed_from_clock() -> u32 {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() ^ (d.as_secs() as u32).wrapping_mul(2_654_435_761))
        .unwrap_or(12345);
    n | 1
}

/// Crée et retire les PNJ : à chaque nouvelle partie (et quand un PNJ n'a
/// plus de vies, il quitte la piste)
#[allow(clippy::too_many_arguments)]
pub(crate) fn manage_bots(
    mut commands: Commands,
    mut setup: ResMut<MatchSetup>,
    net: Res<Net>,
    models: Res<CarModels>,
    sounds: Res<CarSounds>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    bots: Query<(Entity, &DrivenCar, &CarVoice), With<Bot>>,
    leftovers: Query<(Entity, Option<&DebrisOwner>, Option<&LooseVoxel>)>,
    mut last_epoch: Local<u32>,
) {
    let new_match = setup.epoch != *last_epoch;
    for (e, driven, voice) in &bots {
        if new_match || driven.out {
            if driven.out && !new_match {
                setup.eliminated += 1;
            }
            // le PNJ quitte la piste, avec tout ce qu'il y avait semé
            voice.despawn(&mut commands);
            for (d, owner, loose) in &leftovers {
                if owner.is_some_and(|o| o.0 == e) || loose.is_some_and(|l| l.owner == e) {
                    commands.entity(d).despawn_recursive();
                }
            }
            commands.entity(e).despawn_recursive();
        }
    }
    if !new_match {
        return;
    }
    *last_epoch = setup.epoch;
    // PNJ en solo seulement (en réseau, leur voiture n'est pas partagée)
    if !(setup.in_match && setup.npc) || net.enabled {
        return;
    }
    // (graine brassée : de petites graines donneraient toujours la même voiture)
    let mut seed = (setup.seed.unwrap_or_else(seed_from_clock) | 1).wrapping_mul(2_654_435_761) | 1;
    bot_rand(&mut seed);
    let first_slot = net.my_index.unwrap_or(0) + 1;
    for k in 0..setup.bots {
        let slot = first_slot + k;
        // voiture tirée au sort
        let model = (bot_rand(&mut seed) * CAR_MODEL_COUNT as f32) as u8 % CAR_MODEL_COUNT;
        let (pos, yaw) = start_slot(slot);
        let (entity, body) = spawn_car(
            &mut commands,
            &mut meshes,
            &mut materials,
            &models,
            model,
            color_for(slot),
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw)),
            true,
        );
        let voice = CarVoice::spawn(&mut commands, &sounds);
        commands.entity(entity).insert((
            DrivenCar::new(slot, body),
            VehicleBody::new(yaw),
            VehicleControls::default(),
            Health::default(),
            Lives::default(),
            Inventory::default(),
            ActiveEffects::default(),
            RaceProgress::default(),
            SkidTrail::default(),
            CarAudioState::default(),
            RearWheelSpin::default(),
            voice,
        ));
        commands.entity(entity).insert(Bot {
            profile: BotProfile::new(setup.difficulty),
            brain: BotBrain::new(seed.wrapping_add(k as u32 * 7919)),
        });
    }
}

/// Chaque image : on prend une photo du monde, et chaque PNJ en tire ses
/// commandes (voir `BotBrain::update`)
#[allow(clippy::too_many_arguments)]
pub(crate) fn bot_think(
    time: Res<Time>,
    ground: Res<Ground>,
    net: Res<Net>,
    screen: Res<State<AppState>>,
    settings_return: Res<SettingsReturn>,
    cars: Query<(Entity, &Transform, &VehicleBody, &Health, &DrivenCar)>,
    remote: Query<(Entity, &Transform, &RemoteMotion, &CarStatus), With<RemoteCar>>,
    loose: Query<(&Transform, &LooseVoxel), Without<Trailing>>,
    trailing: Query<&LooseVoxel, With<Trailing>>,
    mut bots: Query<(Entity, &mut Bot, &mut VehicleControls, &Inventory, &RaceProgress, &ActiveEffects)>,
    settings: Res<Settings>,
) {
    if bots.is_empty() {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    let playing = *screen.get() == AppState::Playing || settings_return.in_game(&screen);
    if !playing || dt <= 0.0 {
        return;
    }
    // ── La photo du monde ──
    let truck = ground.obstacles.first().map(TruckView::from_obstacle);
    let mut world = Perception { truck, ..default() };
    for (entity, tf, body, health, driven) in &cars {
        if driven.out || driven.placed_as.is_none() {
            continue;
        }
        let (on_truck, on_bed) = truck_contact(truck.as_ref(), &ground, tf.translation);
        world.cars.push(CarView {
            entity,
            pos2: tf.translation.xz(),
            vel2: body.vel.xz(),
            fwd: body.forward().xz().normalize_or_zero(),
            hp: health.hp,
            dead: health.dead,
            immune: health.immune > 0.0,
            flipped: body.flipped,
            on_truck,
            on_bed,
        });
    }
    for (entity, tf, motion, status) in &remote {
        let (on_truck, on_bed) = truck_contact(truck.as_ref(), &ground, tf.translation);
        let fwd = (tf.rotation * Vec3::NEG_Z).xz().normalize_or_zero();
        world.cars.push(CarView {
            entity,
            pos2: tf.translation.xz(),
            vel2: motion.vel,
            fwd,
            hp: MAX_HP,
            dead: status.0 == STATUS_DEAD || status.0 == STATUS_OUT,
            immune: status.0 == STATUS_IMMUNE,
            flipped: false,
            on_truck,
            on_bed,
        });
    }
    world.rockets = net.rockets.iter().filter(|r| r.dir != Vec2::ZERO).map(|r| (r.id, r.pos, r.dir)).collect();
    world.oil = net.oil.iter().map(|o| o.pos).collect();

    // ── Chaque PNJ décide ──
    for (entity, mut bot, mut controls, inv, race, effects) in &mut bots {
        // Option de test « figer les PNJ » : il ne fait plus rien
        if settings.freeze_npcs {
            *controls = VehicleControls { handbrake: true, ..default() };
            continue;
        }
        let Some(me_view) = world.car(entity).copied() else {
            *controls = VehicleControls::default();
            continue;
        };
        let Ok((_, _, body, health, _)) = cars.get(entity) else { continue };
        let my_loose: Vec<Vec2> = loose
            .iter()
            .filter(|(_, lv)| lv.owner == entity && lv.pickable_in <= 0.3)
            .map(|(t, _)| t.translation.xz())
            .collect();
        let carried = trailing.iter().filter(|lv| lv.owner == entity).count();
        let me = SelfView {
            car: &me_view,
            speed: body.speed,
            health,
            inv,
            race,
            boosting: effects.boost.is_some(),
            airborne: body.no_wheel_time > 0.05,
            carried,
            loose: &my_loose,
        };
        let bot = &mut *bot;
        *controls = bot.brain.update(&bot.profile, &me, &world, dt);
    }
}

/// Texte d'état des PNJ (en haut à droite)
#[derive(Component)]
pub(crate) struct BotHudText;

pub(crate) fn update_bot_hud(
    mut commands: Commands,
    fonts: Option<Res<HudFonts>>,
    screen: Res<State<AppState>>,
    setup: Res<MatchSetup>,
    bots: Query<(&Bot, &Health, &Lives, &CarModel)>,
    mut text: Query<(Entity, &mut Text, &mut Visibility), With<BotHudText>>,
) {
    let Some(fonts) = fonts else { return };
    let Ok((_, mut t, mut vis)) = text.get_single_mut() else {
        commands.spawn((
            Text::new(""),
            TextFont { font: fonts.regular.clone(), font_size: 19.0, ..default() },
            TextColor(Color::srgb(1.0, 0.75, 0.7)),
            Node { position_type: PositionType::Absolute, top: Val::Px(10.0), right: Val::Px(16.0), ..default() },
            BotHudText,
        ));
        return;
    };
    let mut lines: Vec<String> = Vec::new();
    for (bot, health, lives, model) in &bots {
        let hearts: String = (0..START_LIVES).map(|i| if i < lives.0 { "♥" } else { "♡" }).collect();
        let state = if health.dead {
            "hors service".to_string()
        } else if health.healing {
            format!("PV {} (soins)", health.hp)
        } else {
            format!("PV {}", health.hp)
        };
        lines.push(format!("{} · {}   {}   {}", bot.profile.label(), CAR_MODEL_NAMES[model.0 as usize % CAR_MODEL_NAMES.len()], hearts, state));
    }
    for _ in 0..setup.eliminated {
        lines.push("PNJ éliminé !".to_string());
    }
    let want_visible = *screen.get() == AppState::Playing && !lines.is_empty();
    let v = if want_visible { Visibility::Inherited } else { Visibility::Hidden };
    if *vis != v {
        *vis = v;
    }
    let s = lines.join("\n");
    if t.0 != s {
        t.0 = s;
    }
}
