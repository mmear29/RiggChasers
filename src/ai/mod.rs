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
    /// « Bot » + un prénom de la liste `BOT_NAMES`
    pub(crate) name: String,
}

/// Prénoms des PNJ (« Bot Maëlo », « Bot Rozenn »...)
pub(crate) const BOT_NAMES: [&str; 14] = [
    "Maëlo", "Malo", "Erwan", "Gwendal", "Morvan", "Eliaz", "Nolwenn", "Rozenn", "Bleuenn", "Izold", "Sterenn", "Azenor", "Gwenn", "Aelig",
];

/// Le plus de PNJ qu'un essai de circuit accepte (une place tient dans un octet,
/// dont les dernières valeurs sont prises : voir `KILLER_TRUCK`)
pub(crate) const MAX_TEST_BOTS: u8 = 200;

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
    /// Change à chaque partie, pas à chaque manche ; et manche en cours (1, 2...)
    pub(crate) series: u32,
    pub(crate) round: u8,
    /// Graine tirée au début de la partie : mêmes PNJ à toutes les manches
    bot_seed: u32,
    /// Celle de la prochaine partie, tirée d'avance : le bac à sable du menu
    /// montre déjà ces PNJ (0 : pas encore tirée)
    planned: u32,
    /// PNJ éliminés pendant cette partie (plus aucune vie)
    pub(crate) eliminated: u8,
}

impl Default for MatchSetup {
    fn default() -> Self {
        MatchSetup { npc: false, bots: 1, difficulty: Difficulty::Average, in_match: false, epoch: 0, seed: None, series: 0, round: 1, bot_seed: 1, planned: 0, eliminated: 0 }
    }
}

impl MatchSetup {
    /// Une nouvelle partie commence (ou recommence)
    pub(crate) fn start_match(&mut self) {
        // les lois de la partie : config choisie, de l'hôte, ou brouillon d'essai
        on_match_start();
        self.in_match = true;
        self.eliminated = 0;
        self.epoch = self.epoch.wrapping_add(1);
        self.series = self.series.wrapping_add(1);
        self.round = 1;
        self.bot_seed = self.next_seed();
        self.planned = 0;
    }

    /// Graine de la prochaine partie
    pub(crate) fn next_seed(&mut self) -> u32 {
        if self.planned == 0 {
            self.planned = seed_from_clock();
        }
        self.seed.unwrap_or(self.planned)
    }

    /// Le bac à sable du menu s'ouvre : tout est remis à neuf, comme pour une
    /// partie, mais il n'y a pas de partie
    pub(crate) fn open_sandbox(&mut self) {
        on_match_start();
        self.end_match();
    }

    /// Manche suivante de la même partie : tout le monde repart de la grille
    pub(crate) fn next_round(&mut self) {
        self.in_match = true;
        self.eliminated = 0;
        self.epoch = self.epoch.wrapping_add(1);
        self.round += 1;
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
            .add_systems(Update, manage_bots.before(GameSet::Input).run_if(crate::ui::loading::not_held))
            .add_systems(Update, bot_think.in_set(GameSet::Input).after(keyboard_controls).run_if(crate::ui::loading::started));
    }
}

pub(crate) fn seed_from_clock() -> u32 {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() ^ (d.as_secs() as u32).wrapping_mul(2_654_435_761))
        .unwrap_or(12345);
    n | 1
}

/// Une voiture simulée ici (PNJ, joueur local 2 à 4), à cette place
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_racer(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    models: &CarModels,
    sounds: &CarSounds,
    (model, look): (u8, CarLook),
    slot: u8,
    (pos, yaw): (Vec3, f32),
) -> Entity {
    let at = Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(yaw));
    let (entity, body) = spawn_car(commands, meshes, materials, models, model, (look, slot), at);
    let voice = CarVoice::spawn(commands, sounds);
    commands.entity(entity).insert((
        DrivenCar::new(slot, body),
        VehicleBody::new(yaw),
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
        voice,
    ));
    entity
}

/// Crée et retire les PNJ : à chaque nouvelle partie (et quand un PNJ n'a
/// plus de vies, il quitte la piste)
#[allow(clippy::too_many_arguments)]
pub(crate) fn manage_bots(
    mut commands: Commands,
    mut setup: ResMut<MatchSetup>,
    (mut net, play): (ResMut<Net>, Res<LocalPlay>),
    models: Res<CarModels>,
    sounds: Res<CarSounds>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut bots: Query<(Entity, &DrivenCar, &mut CarVoice, Has<Guest>), Or<(With<Bot>, With<Guest>)>>,
    leftovers: Query<(Entity, Option<&DebrisOwner>, Option<&LooseVoxel>)>,
    mut last_epoch: Local<u32>,
) {
    let new_match = setup.epoch != *last_epoch;
    for (e, driven, mut voice, guest) in &mut bots {
        // (un joueur local éliminé garde sa voiture, cachée : il a encore sa place)
        if new_match || (driven.out && !guest) {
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
            net.bot_states.remove(&driven.slot);
        }
    }
    if !new_match {
        return;
    }
    *last_epoch = setup.epoch;
    // les invités du multijoueur local, à côté du joueur 1
    if setup.in_match {
        for (k, seat) in play.seats.iter().enumerate().skip(1) {
            let e = spawn_racer(&mut commands, &mut meshes, &mut materials, &models, &sounds, (seat.model, seat.look), k as u8, start_slot(k as u8));
            commands.entity(e).insert((Guest, Seat(k as u8)));
        }
    }
    // PNJ en solo, ou chez l'hôte d'une partie en réseau (il les simule et
    // envoie leurs positions à tous, comme pour un joueur)
    if !(setup.in_match && setup.npc) || (net.enabled && !matches!(net.role, Role::Host)) {
        return;
    }
    // (en réseau, après les places des joueurs)
    let first_slot = if net.enabled { MAX_PLAYERS as u8 } else if play.on() { play.seats.len() as u8 } else { net.my_index.unwrap_or(0) + 1 };
    for (k, r) in recruits(setup.bot_seed, setup.bots).into_iter().enumerate() {
        let slot = first_slot + k as u8;
        let entity = spawn_racer(&mut commands, &mut meshes, &mut materials, &models, &sounds, (r.model, CarLook::default()), slot, start_slot(slot));
        commands.entity(entity).insert(Bot {
            profile: BotProfile::new(setup.difficulty),
            brain: BotBrain::new(r.seed.wrapping_add(k as u32 * 7919 + setup.round as u32 * 104_729)),
            name: r.name,
        });
    }
}

/// Un PNJ tiré au sort : sa voiture, son nom, la graine de son cerveau
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Recruit {
    pub(crate) model: u8,
    pub(crate) name: String,
    pub(crate) seed: u32,
}

/// Les PNJ d'une partie : toujours les mêmes pour une même graine, et un de
/// plus n'en change aucun autre
pub(crate) fn recruits(seed: u32, count: u8) -> Vec<Recruit> {
    // (graine brassée : de petites graines donneraient toujours la même voiture)
    let mut seed = (seed | 1).wrapping_mul(2_654_435_761) | 1;
    bot_rand(&mut seed);
    // prénoms tous différents
    let mut names: Vec<&str> = BOT_NAMES.to_vec();
    (0..count)
        .map(|k| {
            // (plus de PNJ que de prénoms : on recommence la liste, numérotée)
            if names.is_empty() {
                names = BOT_NAMES.to_vec();
            }
            let again = k as usize / BOT_NAMES.len();
            let model = (bot_rand(&mut seed) * car_count() as f32) as u8 % car_count().max(1);
            let brain = seed;
            let mut name = format!("Bot {}", names.swap_remove((bot_rand(&mut seed) * names.len() as f32) as usize % names.len().max(1)));
            if again > 0 {
                name += &format!(" {}", again + 1);
            }
            Recruit { model, name, seed: brain }
        })
        .collect()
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
    cars: Query<(Entity, &Transform, &VehicleBody, &Health, &DrivenCar, Option<&ActiveEffects>, &Perks)>,
    remote: Query<(Entity, &Transform, &RemoteMotion, &CarStatus, &RemoteCar)>,
    (loose, copies): (Query<(&Transform, &LooseVoxel), Without<Trailing>>, Query<&Transform, With<crate::shop::loot::LootCopy>>),
    trailing: Query<&LooseVoxel, With<Trailing>>,
    mut bots: Query<(Entity, &mut Bot, &mut VehicleControls, &Inventory, &RaceProgress, &ActiveEffects)>,
    settings: Res<Settings>,
    (smoke, game, active): (Res<crate::fx::smoke_field::SmokeField>, Res<TeamGame>, Res<ActiveCircuit>),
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
    // (planète : chaque voiture se compare au camion vu de chez elle)
    let truck_from = |view: &crate::sphere::View| if view.same() { truck } else { ground.obstacles.first().map(|o| TruckView::from_obstacle(&view.obstacle(o))) };
    let on_board = |p: Vec3| truck_contact(truck_from(&crate::sphere::around(p.xz())).as_ref(), &ground, p);
    let win = active_mode().rules.win;
    let ball = (matches!(win, WinRule::Goals | WinRule::Barrel) && game.ball.phase == crate::teams::ball::BallPhase::Free).then(|| game.ball.pos.xz());
    let mut world = Perception { truck, win: Some(win), ball, ..default() };
    for (entity, tf, body, health, driven, effects, perks) in &cars {
        if driven.out || driven.placed_as.is_none() {
            continue;
        }
        let (on_truck, on_bed) = on_board(tf.translation);
        world.cars.push(CarView {
            entity,
            team: game.team(driven.slot),
            has_ball: game.carrier() == Some(driven.slot),
            pos2: tf.translation.xz(),
            vel2: body.vel.xz(),
            fwd: body.forward().xz().normalize_or_zero(),
            hp: health.hp,
            dead: health.dead,
            // (garée à la station : rien ne la touche)
            immune: health.immune > 0.0 || perks.ghost,
            shielded: health.shield > 0.0,
            boosting: effects.is_some_and(|e| e.boost.is_some()),
            flipped: body.flipped,
            on_truck,
            on_bed,
        });
    }
    for (entity, tf, motion, status, car) in &remote {
        let (on_truck, on_bed) = on_board(tf.translation);
        let fwd = (tf.rotation * Vec3::NEG_Z).xz().normalize_or_zero();
        world.cars.push(CarView {
            entity,
            team: game.team(car.index),
            has_ball: game.carrier() == Some(car.index),
            pos2: tf.translation.xz(),
            vel2: motion.vel,
            fwd,
            hp: MAX_HP.get(),
            dead: status.0 == STATUS_DEAD || status.0 == STATUS_OUT,
            immune: status.0 == STATUS_IMMUNE || motion.parked,
            shielded: motion.shielded,
            boosting: motion.boosting,
            flipped: false,
            on_truck,
            on_bed,
        });
    }
    if win == WinRule::Barrel {
        for s in usable_stations(&active.data.stations) {
            let free = (0..STATION_BAYS.len()).map(|b| s.bay_middle(b));
            world.bays.extend(free.filter(|b| !world.cars.iter().any(|c| !c.has_ball && c.pos2.distance(b.0) < 3.5)));
        }
    }
    if shop_on() {
        world.bays = usable_stations(&active.data.stations).iter().flat_map(|s| (0..STATION_BAYS.len()).map(|b| s.bay_middle(b))).collect();
    }
    world.rockets = net.rockets.iter().filter(|r| r.dir != Vec2::ZERO).map(|r| (r.id, r.pos, r.dir)).collect();
    // (le ruban multicolore : trois points sur sa longueur)
    world.oil = net.oil.iter().flat_map(|o| o.spots((o.pos, o.dir)).into_iter().step_by(4).map(|s| s.0)).collect();
    world.mines = net.mines.iter().map(|m| m.pos).collect();
    // (la borne d'essence du camion s'évite de la même façon)
    world.mines.extend(ground.obstacles.iter().filter(|o| o.passing).map(|o| o.pivot));
    world.smoke = smoke.columns();

    // (les voxels perdus, rangés une fois pour toutes par voiture)
    let mut lost: HashMap<Entity, Vec<Vec2>> = HashMap::default();
    // (Survie 2 : ils sont à qui les ramasse, ceux des autres PC compris)
    let loot = shop_on() && SHOP_LOOT.get();
    let mut everyone: Vec<Vec2> = loose.iter().filter(|(_, lv)| loot && lv.pickable_in <= 0.3).map(|(t, _)| t.translation.xz()).collect();
    everyone.extend(copies.iter().map(|t| t.translation.xz()));
    for (t, lv) in loose.iter().filter(|(_, lv)| !loot && lv.pickable_in <= 0.3) {
        lost.entry(lv.owner).or_default().push(t.translation.xz());
    }
    let mut dragged: HashMap<Entity, usize> = HashMap::default();
    for lv in &trailing {
        *dragged.entry(lv.owner).or_default() += 1;
    }

    // ── Chaque PNJ décide ──
    // (chacun ne lit que la photo et n'écrit que chez lui : ils sont répartis
    // sur les cœurs du processeur)
    let frozen = settings.freeze_npcs && testing() || layout().data.lab;
    let mut heads: Vec<_> = bots
        .iter_mut()
        .map(|b| {
            let mine = (lost.remove(&b.0).unwrap_or_default(), dragged.get(&b.0).copied().unwrap_or(0));
            (b, mine)
        })
        .collect();
    crate::fx::smoke_field::share_out(&mut heads, 4, |_, ((entity, bot, controls, inv, race, effects), (my_loose, carried))| {
        let (entity, carried) = (*entity, *carried);
        let my_loose = if loot { everyone.clone() } else { std::mem::take(my_loose) };
        // Option de test « figer les PNJ », ou essai de boue : il ne fait plus rien
        if frozen {
            **controls = VehicleControls { handbrake: true, ..default() };
            return;
        }
        let Some(mut me_view) = world.car(entity).copied() else {
            **controls = VehicleControls::default();
            return;
        };
        let Ok((_, _, body, health, driven, _, perks)) = cars.get(entity) else { return };
        let view = crate::sphere::around(me_view.pos2);
        let (seen, my_loose) = if view.same() {
            (None, my_loose)
        } else {
            (Some(world.seen_from(&view, truck_from(&view))), my_loose.iter().map(|p| view.see(*p)).collect())
        };
        let world = seen.as_ref().unwrap_or(&world);
        if let Some(c) = world.car(entity) {
            me_view = *c;
        }
        let me = SelfView {
            car: &me_view,
            speed: body.speed,
            health,
            inv,
            race,
            boosting: effects.boost.is_some(),
            fuel: cars.get(entity).ok().and_then(|c| game.gauge.get(&c.4.slot).copied()).unwrap_or(1.0),
            shop: shop_on().then(|| Errand {
                worth: perks.pending() > 0 || perks.gold >= SHOP_PRICE_3.get() && perks.wants_shop(),
                more: perks.wants_shop(),
                market: can_sell(driven.slot, race.zone),
                parked: perks.parked,
                bag: bag_size(driven.slot),
            }),
            towing: effects.flail == Tow::On,
            airborne: body.no_wheel_time > 0.05,
            carried,
            loose: &my_loose,
        };
        let bot = &mut **bot;
        // (profil réglé dans le menu de debug : pris en compte tout de suite)
        let fresh = BotProfile::new(bot.profile.difficulty);
        if fresh != bot.profile {
            bot.profile = fresh;
        }
        bot.brain.carry(|p| view.see(p));
        **controls = view.within(|| bot.brain.update(&bot.profile, &me, world, dt));
        bot.brain.carry(|p| view.back(p).0);
        // Huile multicolore : pas d'écran à brouiller, il zigzague et n'ose
        // plus se servir de ses objets
        if effects.dazzled > 0.0 {
            let fade = (effects.dazzled / (RAINBOW_BLUR_TIME.get() * 0.4).max(0.01)).min(1.0);
            let sway = (effects.dazzled * 5.3 + entity.index() as f32).sin();
            controls.steer = (controls.steer + sway * RAINBOW_BOT_SWAY.get() * fade).clamp(-1.0, 1.0);
            controls.use_item = false;
        }
    });
}
