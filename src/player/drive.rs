//! Conduite de la voiture du joueur local : règles de jeu autour de la
//! physique (réapparition, objets, PV, traces, tours, réseau).

use crate::*;

/// Remet la voiture à plat sur ses roues, à une position et un cap donnés,
/// sans vitesse.
pub(crate) fn place_car(
    tf: &mut Transform,
    body: &mut VehicleBody,
    trail: &mut SkidTrail,
    race: &mut RaceProgress,
    pos: Vec3,
    yaw: f32,
) {
    body.place(tf, pos, yaw);
    trail.prev = None;
    race.last_angle = track_angle(Vec2::new(pos.x, pos.z));
}

/// Tout ce qu'il faut pour faire rouler un véhicule simulé sur cette machine
#[derive(bevy::ecs::query::QueryData)]
#[query_data(mutable)]
pub(crate) struct DriveItem {
    pub(crate) entity: Entity,
    pub(crate) tf: &'static mut Transform,
    pub(crate) car: &'static mut DrivenCar,
    pub(crate) local: Option<&'static LocalCar>,
    pub(crate) model: &'static CarModel,
    pub(crate) look: &'static CarLook,
    pub(crate) body: &'static mut VehicleBody,
    pub(crate) controls: &'static VehicleControls,
    pub(crate) car_steer: &'static mut CarSteer,
    pub(crate) car_status: &'static mut CarStatus,
    pub(crate) spin_speed: &'static mut SpinSpeed,
    pub(crate) health: &'static mut Health,
    pub(crate) lives: &'static mut Lives,
    pub(crate) inv: &'static mut Inventory,
    pub(crate) effects: &'static mut ActiveEffects,
    pub(crate) race: &'static mut RaceProgress,
    pub(crate) trail: &'static mut SkidTrail,
    pub(crate) snd: &'static mut CarAudioState,
    pub(crate) rear_spin: &'static mut RearWheelSpin,
    pub(crate) profile: Option<&'static PlayerProfile>,
    pub(crate) lights: &'static CarLights,
    pub(crate) emote: &'static EmoteFx,
    pub(crate) perks: &'static Perks,
}

/// Fait rouler tous les véhicules simulés sur cette machine (le joueur local
/// et les PNJ), avec exactement les mêmes règles pour tous
pub(crate) fn drive(
    time: Res<Time>,
    mut net: ResMut<Net>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
    skid: Res<SkidAssets>,
    mut ground: ResMut<Ground>,
    choice: Res<CarChoice>,
    screen: Res<State<AppState>>,
    mut out_of_lives: EventWriter<OutOfLives>,
    mut heal_slot: ResMut<HealSlot>,
    mut q: Query<DriveItem>,
    remote: Query<(&Transform, &CarStatus, &RemoteMotion, &RemoteCar), Without<DrivenCar>>,
    (settings_return, settings, mut rams): (Res<SettingsReturn>, Res<Settings>, Local<Vec<Ram>>),
    // (bac à sable : depuis quand chaque PNJ garé ne bouge plus)
    mut still: Local<bevy::utils::HashMap<Entity, f32>>,
    mut impact_events: EventWriter<VehicleImpact>,
    mut scrape_events: EventWriter<VehicleScrape>,
) {
    // Rien ne bouge en dehors d'une partie (menus, écran de fin) ; avec les
    // paramètres ouverts en pleine partie, les voitures continuent (en
    // multijoueur) ou tout est en pause (en solo : le temps ne s'écoule plus)
    // (le bac à sable vit derrière tous les menus)
    if !cars_live(screen.get(), &settings_return) && !settings_return.in_game(&screen) {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return; // partie en pause
    }
    // Les autres véhicules pour les collisions : joueurs distants et
    // véhicules simulés ici (chacun voit les autres, pas lui-même)
    let mut all: Vec<(Option<Entity>, OtherCar)> = remote
        .iter()
        // (garée à la boutique : on passe à travers)
        .filter(|(_, status, motion, _)| status.0 != STATUS_IMMUNE && status.0 != STATUS_OUT && !motion.parked)
        .map(|(otf, _, motion, remote)| (None, OtherCar { pos: otf.translation, rot: otf.rotation, vel: motion.vel, model: remote.model, boosting: motion.boosting, entity: None, key: remote.index }))
        .collect();
    for c in q.iter() {
        if c.health.immune <= 0.0 && !c.car.out && c.car.placed_as.is_some() && !c.perks.ghost {
            all.push((Some(c.entity), OtherCar {
                pos: c.tf.translation,
                rot: c.tf.rotation,
                vel: c.body.vel.xz(),
                model: c.model.0,
                boosting: c.effects.boost.is_some() && !c.health.dead,
                entity: Some(c.entity),
                key: c.car.slot,
            }));
        }
    }
    // la voiture prioritaire sur le plateau a disparu (PNJ retiré, éliminé...)
    if let Some(h) = heal_slot.0 {
        if q.get(h).map_or(true, |c| c.car.out || c.health.dead) {
            heal_slot.0 = None;
        }
    }
    // Les voitures passent en trois temps : ce qu'elles veulent faire (`plan`),
    // leur physique, puis ce qui s'ensuit (`settle_step`). La physique ne lit que
    // la photo ci-dessus : elle est répartie sur les cœurs du processeur
    let flat = !crate::sphere::on();
    let mut waiting: Vec<(DriveItemItem, Vec<OtherCar>, Plan, Option<StepReport>)> = Vec::new();
    for mut c in q.iter_mut() {
        // Le joueur local roule une fois sa voiture choisie et son numéro
        // de joueur connu ; un PNJ a sa place dès sa création
        if c.local.is_some() {
            let Some(index) = net.my_index else { continue };
            if choice.0.is_none() {
                continue;
            }
            c.car.slot = index;
        }
        if c.car.out {
            continue;
        }
        let mut others: Vec<OtherCar> = all.iter().filter(|(e, _)| *e != Some(c.entity)).map(|(_, o)| *o).collect();
        // Option de test « figer les PNJ » : les voitures des PNJ restent sur place
        let frozen = c.local.is_none() && (settings.freeze_npcs && testing() || layout().data.lab || in_sandbox());
        if in_sandbox() && frozen {
            // (en ligne, les autres doivent d'abord savoir où il est)
            let known = !net.enabled || net.bot_states.contains_key(&c.car.slot);
            if crate::sandbox::at_rest(&c, still.entry(c.entity).or_default(), dt, &others) && known {
                continue;
            }
        }
        // Planète : chaque voiture roule dans un repère centré sur elle, où tout
        // est exact (celui du jeu l'est pour la voiture suivie)
        let view = crate::sphere::around(c.tf.translation.xz());
        if view.same() {
            match plan(&mut c, dt, &mut net, &mut materials, &ground, &others, &mut out_of_lives, frozen) {
                Some(p) if flat => waiting.push((c, others, p, None)),
                Some(p) => {
                    let report = roll(&mut c, &p, &ground, &others, dt);
                    settle_step(&mut c, p, report, dt, &mut net, &mut commands, &skid, &ground, &others, &mut impact_events, &mut scrape_events, &mut heal_slot, &mut rams);
                }
                None if in_sandbox() => crate::sandbox::look_after(&mut c, dt, &ground, &others),
                None => {}
            }
            continue;
        }
        for o in &mut others {
            let (p, yaw) = view.turn(o.pos.xz());
            o.pos = Vec3::new(p.x, o.pos.y, p.y);
            o.rot = Quat::from_rotation_y(yaw) * o.rot;
            o.vel = crate::sphere::turned(o.vel, yaw);
        }
        let ground = ground.bypass_change_detection();
        view.over(ground, |ground| {
            let Some(p) = plan(&mut c, dt, &mut net, &mut materials, ground, &others, &mut out_of_lives, frozen) else { return };
            let report = roll(&mut c, &p, ground, &others, dt);
            settle_step(&mut c, p, report, dt, &mut net, &mut commands, &skid, ground, &others, &mut impact_events, &mut scrape_events, &mut heal_slot, &mut rams);
        });
        let (p, yaw) = view.back(c.tf.translation.xz());
        crate::sphere::carry_car(&mut c.tf, &mut c.body, p, yaw);
        if let Some(prev) = &mut c.trail.prev {
            *prev = prev.map(|p| {
                let q = view.back(p.xz()).0;
                Vec3::new(q.x, p.y, q.y)
            });
        }
    }
    crate::fx::smoke_field::share_out(&mut waiting, 3, |_, (c, others, p, report)| *report = Some(roll(c, p, &ground, others, dt)));
    for (mut c, others, p, report) in waiting {
        let Some(report) = report else { continue };
        settle_step(&mut c, p, report, dt, &mut net, &mut commands, &skid, &ground, &others, &mut impact_events, &mut scrape_events, &mut heal_slot, &mut rams);
        if in_sandbox() {
            crate::sandbox::look_after(&mut c, dt, &ground, &others);
        }
    }
    if !still.is_empty() {
        still.retain(|e, _| q.contains(*e) && in_sandbox());
    }
    // (chocs au boost visant une voiture qui n'existe plus : oubliés)
    rams.retain(|r| q.get(r.victim).is_ok());
    rams.truncate(256);
}

/// Événements d'une voiture, reportés dans le repère du jeu (voir `drive`)
struct Settled<'a, 'w, E: Event>(&'a mut EventWriter<'w, E>);

impl Settled<'_, '_, VehicleImpact> {
    fn send(&mut self, mut e: VehicleImpact) {
        (e.position, e.normal) = crate::sphere::settled_dir(e.position, e.normal);
        self.0.send(e);
    }
}

impl Settled<'_, '_, VehicleScrape> {
    fn send(&mut self, mut e: VehicleScrape) {
        let at = e.position;
        (e.position, e.dir) = crate::sphere::settled_dir(at, e.dir);
        e.normal = crate::sphere::settled_dir(at, e.normal).1;
        self.0.send(e);
    }
}

/// Ce qu'une voiture va faire pendant cette image
struct Plan {
    input: DriveInput,
    burnout: bool,
    /// Place d'avant la physique
    pos2: Vec2,
    vel_before: Vec2,
}

/// La physique d'une voiture : ne touche à rien d'autre qu'elle
fn roll(c: &mut DriveItemItem, p: &Plan, ground: &Ground, others: &[OtherCar], dt: f32) -> StepReport {
    step_vehicle(&mut c.tf, &mut c.body, &mut c.car_steer.angle, &car_dims(c.model.0), &p.input, ground, others, dt)
}

/// Avant la physique : placement, réapparition, objets, et ce que demandent les
/// commandes (rien : la voiture ne roule pas pendant cette image)
#[allow(clippy::too_many_arguments)]
fn plan(
    c: &mut DriveItemItem,
    dt: f32,
    net: &mut Net,
    materials: &mut Assets<StandardMaterial>,
    ground: &Ground,
    others: &[OtherCar],
    out_of_lives: &mut EventWriter<OutOfLives>,
    frozen: bool,
) -> Option<Plan> {
    let is_local = c.local.is_some();
    let model = c.model.0;
    let index = c.car.slot;
    let lights = c.lights.on();
    // pouvoirs du profil du joueur (jamais sur la conduite : seulement les objets)
    let powers = c.profile.map(|p| p.powers()).unwrap_or_default();
    let tf = &mut *c.tf;
    let car = &mut *c.car;
    let body = &mut *c.body;
    let controls = c.controls;
    let car_status = &mut *c.car_status;
    let health = &mut *c.health;
    let lives = &mut *c.lives;
    let inv = &mut *c.inv;
    let effects = &mut *c.effects;
    let race = &mut *c.race;
    let trail = &mut *c.trail;
    let snd = &mut *c.snd;

    // (Re)placement sur la grille quand on connait notre numéro de joueur
    if car.placed_as != Some(index) {
        let (pos, yaw) = if in_sandbox() {
            let taken: Vec<Vec2> = others.iter().map(|o| o.pos.xz()).collect();
            let (p, yaw) = crate::sandbox::free_place(&layout(), index, &taken);
            (Vec3::new(p.x, 0.0, p.y), yaw)
        } else {
            start_slot(index)
        };
        let h = ground_height_at(ground, pos.x, pos.z);
        place_car(tf, body, trail, race, Vec3::new(pos.x, h, pos.z), yaw);
        race.progress = 0.0;
        race.laps = 0;
        race.lap_time = 0.0;
        race.last = None;
        race.best = None;
        car.placed_as = Some(index);
        inv.booster = 0;
        inv.booster_time = 0.0;
        inv.oil = 0;
        inv.rocket = 0;
        inv.mine = 0;
        inv.shield = 0;
        inv.smoke = 0;
        inv.flail = 0;
        inv.selected = ItemKind::Booster;
        *effects = ActiveEffects::default();
        race.zone = zone_at_point(Vec2::new(pos.x, pos.z));
        trail.timer = 0.0;
        *health = Health::default();
        *lives = Lives::default();
        if let Some(m) = materials.get_mut(&car.body) {
            m.base_color = c.look.paint(model, index);
        }
        return None;
    }

    // ── Points de vie : minuteries, et réapparition après une mise hors service ──
    health.immune = (health.immune - dt).max(0.0);
    health.shield = (health.shield - dt).max(0.0);
    effects.smoke_time = (effects.smoke_time - dt).max(0.0);
    health.hit_cooldown = (health.hit_cooldown - dt).max(0.0);
    if health.dead {
        if body.vel.length() < 0.5 {
            health.dead_wait += dt;
        }
        // Espace : on passe la "cinématique" de la voiture qui fume
        if (health.dead_wait >= RESPAWN_DELAY.get() || controls.action) && lives.0 == 0 {
            // Plus aucune vie : fin de partie pour le joueur (voir
            // `game_flow`), élimination pour un PNJ
            car.out = true;
            if is_local {
                out_of_lives.send(OutOfLives);
                // les autres joueurs savent qu'on est éliminé
                car_status.0 = STATUS_OUT;
                net.my_state = make_state(tf, STATUS_OUT, model, lights);
            }
            return None;
        }
        if health.dead_wait >= RESPAWN_DELAY.get() || controls.action {
            // Réapparition au milieu de la ligne d'arrivée, dans le sens de la
            // course, sauf si le camion y passe : alors juste derrière lui
            // (sphère : au pôle nord, au début de la route rouge)
            let (p, yaw) = if layout().open {
                crate::sphere::frame().respawn(ground)
            } else {
                let a = safe_respawn_angle(ground, layout().start_u);
                (track_point(a, mid_r()), track_yaw(a))
            };
            let (x, z) = (p.x, p.y);
            let h = ground_height_at(ground, x, z);
            place_car(tf, body, trail, race, Vec3::new(x, h, z), yaw);
            race.progress = 0.0; // le tour en cours repart de la ligne
            *effects = ActiveEffects::default();
            health.hp = MAX_HP.get();
            health.dead = false;
            health.dead_wait = 0.0;
            health.immune = IMMUNITY_DURATION.get();
            car_status.0 = health.status();
            publish_state(net, is_local, index, make_state(tf, car_status.0, model, lights), race.laps);
            return None;
        }
    }

    // ── Voiture retournée : Espace la remet sur ses roues au centre de la
    // piste (ou, si le camion est à cet endroit, une dizaine de mètres
    // derrière lui) ──
    if body.flipped && controls.action && !in_sandbox() {
        // (sphère : sur place)
        let (p, yaw) = if layout().open {
            crate::sphere::frame().upright(ground, tf.translation.xz(), body.yaw)
        } else {
            let a = truck_free_angle(ground, track_angle(Vec2::new(tf.translation.x, tf.translation.z)));
            (track_point(a, mid_r()), track_yaw(a))
        };
        let (x, z) = (p.x, p.y);
        let h = ground_height_at(ground, x, z);
        place_car(tf, body, trail, race, Vec3::new(x, h + 0.3, z), yaw);
        health.immune = health.immune.max(FLIP_IMMUNITY.get());
        car_status.0 = health.status();
        publish_state(net, is_local, index, make_state(tf, car_status.0, model, lights), race.laps);
        return None;
    }

    let forward = body.forward();

    // ── Zone de la piste : vert = ramassage, neutre = rien, rouge = utilisation ──
    let pos2 = Vec2::new(tf.translation.x, tf.translation.z);
    // (une route ajoutée au pinceau compte comme zone neutre)
    let zone_before = race.zone;
    race.zone = zone_at_point(pos2);

    // Sélection de l'objet, n'importe où sur la piste : molette (haut =
    // précédent, bas = suivant)
    {
        // (la balle n'est dans la liste que si on la porte)
        let n = ITEM_ORDER.len() - (inv.ball == 0) as usize;
        let cur = ITEM_ORDER.iter().position(|k| *k == inv.selected).unwrap_or(0);
        let before = inv.selected;
        if controls.select_step > 0 {
            inv.selected = ITEM_ORDER[(cur + 1) % n];
        } else if controls.select_step < 0 {
            inv.selected = ITEM_ORDER[(cur + n - 1) % n];
        }
        if let Some(kind) = controls.select {
            inv.selected = kind;
        }
        if inv.selected == ItemKind::Ball && before != ItemKind::Ball {
            inv.before_ball = before;
        }
    }
    if race.zone == Zone::Pickup {
        // Dans la zone verte, on reçoit automatiquement un exemplaire de
        // chacun des objets que le mode permet (au plus un de chaque type).
        let allowed = active_mode().rules.items;
        // (son tier est tiré au sort en entrant)
        let fresh = zone_before != Zone::Pickup;
        let more = Extras::of(index);
        if allowed.booster {
            inv.take_booster(fresh, &more);
        } else {
            inv.booster = 0;
        }
        if allowed.oil {
            inv.take_oil(fresh, &more);
        } else {
            inv.oil = 0;
        }
        if allowed.rocket {
            inv.take_rocket(fresh, &more);
        } else {
            inv.rocket = 0;
        }
        inv.mine = if allowed.mine { 1 + more.mine } else { 0 };
        inv.shield = allowed.shield as u8;
        inv.smoke = if allowed.smoke { 1 + more.smoke } else { 0 };
        inv.flail = if allowed.flail { 1 + more.flail } else { 0 };
    }
    // Profil « objets à volonté » : le stock se remplit aussitôt, avec tous
    // les objets (même ceux que le mode interdit)
    if powers.items_unlimited {
        inv.take_booster(false, &default());
        inv.take_oil(false, &default());
        inv.take_rocket(false, &default());
        inv.mine = 1;
        inv.shield = 1;
        inv.smoke = 1;
        inv.flail = 1;
    }
    // (essai de boue : booster et vies sans fin)
    if layout().data.lab {
        (inv.booster, inv.booster_tier, inv.selected) = (1, 1, ItemKind::Booster);
        *lives = Lives::default();
    }
    // Booster de tier 3 allumé : son temps passe, puis il disparaît
    if inv.booster_time > 0.0 {
        inv.booster_time -= dt;
        if inv.booster_time <= 0.0 {
            (inv.booster, inv.booster_time) = (inv.booster.saturating_sub(1), 0.0);
        }
    }
    // Utilisation : clic gauche sur l'objet sélectionné, dans la zone rouge
    // (armée depuis la zone grise), ou n'importe où avec le profil qui le permet
    // (la balle, elle, se passe n'importe où)
    let can_use = powers.items_anywhere || race.zone == Zone::Use || inv.selected == ItemKind::Ball;
    if can_use && !health.dead && !frozen && controls.use_item {
        match inv.selected {
            ItemKind::Booster if inv.booster > 0 => {
                inv.use_booster();
                effects.boost = Some(Timer::from_seconds(BOOST_DURATION.get(), TimerMode::Once));
                snd.boost_start = true;
            }
            ItemKind::Oil if inv.oil > 0 => {
                inv.oil -= 1;
                let drop_pos = pos2 - Vec2::new(forward.x, forward.z) * ITEM_DROP_BEHIND.get();
                request_item_use(net, 1, drop_pos, Vec2::new(forward.x, forward.z), inv.oil_kind as u8, index);
            }
            ItemKind::Rocket if inv.rocket > 0 => {
                inv.rocket -= 1;
                let fire_pos = pos2 + Vec2::new(forward.x, forward.z) * ITEM_FIRE_AHEAD.get();
                // chaque voiture tire la roquette de sa couleur
                request_item_use(net, 2, fire_pos, Vec2::new(forward.x, forward.z), pack_rocket(rocket_style_for_model(model), inv.rocket_tier), index);
            }
            ItemKind::Mine if inv.mine > 0 => {
                inv.mine -= 1;
                // posée derrière la voiture, comme la flaque d'huile
                let drop_pos = pos2 - Vec2::new(forward.x, forward.z) * ITEM_DROP_BEHIND.get();
                request_item_use(net, 3, drop_pos, Vec2::ZERO, 0, index);
            }
            ItemKind::Shield if inv.shield > 0 => {
                inv.shield -= 1;
                health.shield = SHIELD_DURATION.get() * (1.0 + perk(index, Stat::ShieldTime));
                health.mend(perk(index, Stat::ShieldHeal) as i32);
            }
            // (la fumée elle-même : fx/smoke_field.rs)
            ItemKind::Smoke if inv.smoke > 0 => {
                inv.smoke -= 1;
                effects.smoke_time = FUMI_TIME.get() * (1.0 + perk(index, Stat::SmokeTime));
            }
            // (une seule boule à la fois : `items/flail.rs`)
            ItemKind::Flail if inv.flail > 0 && effects.flail == Tow::None => {
                inv.flail -= 1;
                effects.flail = Tow::Launch;
            }
            ItemKind::Ball if inv.ball > 0 => {
                let ahead = Vec2::new(forward.x, forward.z);
                let push = ahead * BALL_THROW_SPEED.get() + body.vel.xz();
                request_item_use(net, 4, pos2 + ahead * 1.5, push, 0, index);
            }
            _ => {} // rien en stock pour cet objet
        }
    }

    if controls.detach && effects.flail == Tow::On {
        effects.flail = Tow::Release;
    }

    // ── Effet "flaque d'huile" : on glisse et on ralentit tant qu'une roue
    // est dedans, et encore un moment après (comme le camion) : l'arrière chasse
    // de gauche à droite, les roues arrière patinent et fument ──
    // (mauve : elle colle au lieu de faire glisser ; multicolore : la vue se
    // brouille aussi)
    let puddle = crate::items::tar::touches(net, ground, tf, model);
    let in_oil = puddle.is_some_and(OilKind::slides);
    if in_oil {
        effects.oil_time = OIL_EFFECT_TIME.get();
    }
    let in_glue = puddle == Some(OilKind::Glue);
    effects.glue_time = if in_glue { GLUE_TIME.get() } else { (effects.glue_time - dt).max(0.0) };
    let glue = if in_glue { 1.0 } else { (effects.glue_time / GLUE_TIME.get().max(0.01)).min(1.0) };
    effects.dazzled = if puddle == Some(OilKind::Rainbow) { RAINBOW_BLUR_TIME.get() } else { (effects.dazzled - dt).max(0.0) };
    effects.oil_time = (effects.oil_time - dt).max(0.0);
    let oil = effects.oil_time / OIL_EFFECT_TIME.get();
    if oil > 0.0 {
        effects.oil_phase += dt * OIL_WOBBLE_FREQ.get();
    } else {
        effects.oil_phase = 0.0;
    }
    // Chasse : la voiture pivote autour de son essieu avant (c'est l'arrière
    // qui part), sans changer de trajectoire, à plat sur ses roues
    {
        let target = if body.no_wheel_time == 0.0 && !body.flipped {
            OIL_WOBBLE.get() * oil * effects.oil_phase.sin() * (body.speed.abs() / 8.0).min(1.0)
        } else {
            effects.oil_wobble // en l'air : on n'y touche pas
        };
        let d = target - effects.oil_wobble;
        effects.oil_wobble = target;
        if d.abs() > 1e-5 {
            let front_z = car_dims(model).wheels.iter().map(|w| w.1).fold(0.0_f32, f32::min);
            let pivot = tf.transform_point(Vec3::new(0.0, 0.0, front_z));
            let q = Quat::from_rotation_y(d);
            tf.translation = pivot + q * (tf.translation - pivot);
            body.rot = (q * body.rot).normalize();
            tf.rotation = body.rot;
            body.yaw += d;
        }
    }

    // (Roquettes : c'est l'hôte qui décide des explosions, voir
    // `host_simulate_items` ; les dégâts sont appliqués dans `apply_booms`.)
    let stunned = effects
        .stun
        .as_mut()
        .map(|t| !t.tick(Duration::from_secs_f32(dt)).finished())
        .unwrap_or(false);
    if effects.stun.as_ref().is_some_and(Timer::finished) {
        effects.stun = None;
    }


    // Hors service : plus d'accélérateur ni de marche arrière, la voiture
    // roule sur son élan puis s'immobilise.
    let dead = health.dead;
    let throttle = !dead && !stunned && !frozen && controls.throttle;
    let brake = !dead && !stunned && !frozen && controls.brake;
    let handbrake = (controls.handbrake || frozen) && !body.flipped;
    if frozen {
        // figée sur place (elle peut encore tomber, et être poussée)
        body.vel.x *= (-12.0 * dt).exp();
        body.vel.z *= (-12.0 * dt).exp();
        let wy = body.ang_vel.y * (-12.0 * dt).exp();
        body.ang_vel.y = wy;
    }
    // Frein à main + accélérateur, presque à l'arrêt : roues avant bloquées,
    // roues arrière qui patinent sur place (en tournant ou non) ; avec la
    // direction en plus, la voiture pivote : c'est le donut
    let burnout = handbrake && throttle && body.speed.abs() < DONUT_MAX_SPEED.get();
    let donut = burnout && controls.steer != 0.0;
    // Fin de donut en gardant l'accélérateur : petit boost au moment où l'on
    // relâche le frein à main
    if burnout {
        effects.donut_recent = DONUT_EXIT_WINDOW.get();
    } else {
        effects.donut_recent = (effects.donut_recent - dt).max(0.0);
    }
    let released = effects.handbrake_was && !controls.handbrake;
    effects.handbrake_was = controls.handbrake;
    if released && throttle && effects.donut_recent > 0.0 {
        effects.donut_recent = 0.0;
        effects.donut_kick = DONUT_EXIT_BOOST.get();
    }
    // (lâcher l'accélérateur ou freiner y met fin)
    if !throttle || handbrake || brake {
        effects.donut_kick = 0.0;
    }
    effects.donut_kick = (effects.donut_kick - dt).max(0.0);
    let kick = effects.donut_kick > 0.0;

    // ── Booster posé au sol : le même boost que l'objet, sans en consommer ;
    // il repart de zéro tant qu'on est dessus ──
    let pad = boost_pad_under(ground, tf.translation, body.no_wheel_time == 0.0).filter(|_| !dead && !stunned && !frozen);
    if let Some(dir) = pad {
        let aim = body.forward().xz().normalize_or_zero().dot(dir);
        // (de travers ou à l'envers, le boost de la voiture l'emmènerait
        // ailleurs : seule la plaque la pousse, tant qu'elle est dessus)
        if aim > BOOST_PAD_AIM {
            if effects.boost.is_none() || !effects.on_pad {
                snd.boost_start = true;
            }
            effects.boost = Some(Timer::from_seconds(BOOST_DURATION.get(), TimerMode::Once));
        }
        let along = body.vel.xz().dot(dir);
        let push = BOOST_PAD_PUSH.get() * (1.0 - aim.max(0.0)) * dt;
        let push = push.min((BOOST_SPEED.get() - along).max(0.0));
        body.vel.x += dir.x * push;
        body.vel.z += dir.y * push;
    }
    effects.on_pad = pad.is_some();

    let boosting = !dead
        && effects
            .boost
            .as_mut()
            .map(|t| !t.tick(Duration::from_secs_f32(dt)).finished())
            .unwrap_or(false);
    if effects.boost.as_ref().is_some_and(Timer::finished) {
        effects.boost = None;
    }

    // ───────────── Physique ─────────────
    let input = DriveInput {
        throttle,
        brake,
        handbrake,
        steer: controls.steer,
        boosting,
        kick,
        stunned,
        dead,
        in_oil,
        oil,
        glue,
        collide_with_cars: health.immune <= 0.0 && !c.perks.ghost,
        donut,
        // plus elle est abîmée, moins elle roule bien (et elle tire d'un côté)
        wear: if dead { 0.0 } else { 1.0 - health.hp as f32 / MAX_HP.get() as f32 },
        pull: {
            let wear = (1.0 - health.hp as f32 / MAX_HP.get() as f32).max(0.0);
            let side = if index % 2 == 0 { 1.0 } else { -1.0 };
            side * WEAR_PULL.get() * wear.powf(1.5)
        },
    };
    // (vitesse d'avant les chocs de cette image : qui fonçait sur qui)
    Some(Plan { input, burnout, pos2, vel_before: body.vel.xz() })
}

/// Après la physique : dégâts, sons, soins, traces, tours, réseau
#[allow(clippy::too_many_arguments)]
fn settle_step(
    c: &mut DriveItemItem,
    Plan { input, burnout, pos2, vel_before }: Plan,
    report: StepReport,
    dt: f32,
    net: &mut Net,
    commands: &mut Commands,
    skid: &SkidAssets,
    ground: &Ground,
    others: &[OtherCar],
    impacts: &mut EventWriter<VehicleImpact>,
    scrapes: &mut EventWriter<VehicleScrape>,
    heal_slot: &mut HealSlot,
    rams: &mut Vec<Ram>,
) {
    // (planète : ce qui sort de ce calcul est reporté dans le repère du jeu)
    let mut impact_events = Settled(impacts);
    let mut scrape_events = Settled(scrapes);
    let shock = |commands: &mut Commands, pos: Vec3, axis: Vec3| {
        let (pos, axis) = crate::sphere::settled_dir(pos, axis);
        commands.spawn(ShockwaveRequest { pos, axis });
    };
    let DriveInput { throttle, brake, handbrake, boosting, kick, oil, .. } = input;
    let entity = c.entity;
    let is_local = c.local.is_some();
    let model = c.model.0;
    let index = c.car.slot;
    let lights = c.lights.on();
    let tf = &mut *c.tf;
    let body = &mut *c.body;
    let controls = c.controls;
    let car_status = &mut *c.car_status;
    let spin_speed = &mut *c.spin_speed;
    let health = &mut *c.health;
    let lives = &mut *c.lives;
    let inv = &mut *c.inv;
    let effects = &mut *c.effects;
    let race = &mut *c.race;
    let trail = &mut *c.trail;
    let snd = &mut *c.snd;
    let rear_spin = &mut *c.rear_spin;
    // l'auteur du dernier coup reçu ne compte que quelques secondes
    if let Some((_, age)) = &mut health.last_hit {
        *age += dt;
    }
    // Dégâts des chocs, dans l'ordre où ils sont arrivés
    // Sur le plateau du camion, les petits chocs (roues sur les jointures,
    // bas de caisse qui touche) font un "bonk" sourd au lieu d'un bruit de tôle
    let on_truck = report.wheel_on_platform.iter().any(|p| *p);
    // Invulnérable (juste après une réapparition) : la voiture ne prend pas
    // les chocs, et on ne les entend pas non plus (ni chocs, ni frottements)
    let immune = health.immune > 0.0;
    effects.ram_cooldown = (effects.ram_cooldown - dt).max(0.0);
    body.launched = (body.launched - dt).max(0.0);
    // ── Choc au booster entre deux voitures ──
    // Celle qui fonce au boost projette celle qu'elle percute : -30 PV si le
    // coup est franc (droit dessus), -15 sinon ; elle-même ne perd que 5 PV.
    // Les deux en plein boost qui se rentrent franchement dedans : -20 PV
    // chacune (chaque machine compte pour sa voiture).
    // Chaque machine s'occupe de ses propres voitures : la percutée se fait
    // projeter chez elle, celle qui percute encaisse ses 5 PV chez elle.
    let mut rammed = false; // ce choc a déjà été compté (pas de dégâts de choc en plus)
    let mut struck = false; // on vient de subir une attaque au boost
    let launch = |tf: &mut Transform, body: &mut VehicleBody, health: &mut Health, lives: &mut Lives, effects: &mut ActiveEffects, push: Vec2, franc: bool, by: u8| {
        health.hit_with(by, crate::shop::prizes::Blow::Boost, None);
        #[cfg(feature = "banc")]
        crate::banc::equilibre::cause("belier");
        let dmg = if franc { BOOST_RAM_DAMAGE_FRANC.get() } else { BOOST_RAM_DAMAGE.get() };
        let dmg = (dmg as f32 * (1.0 + perk(by, Stat::RamDamage))).round() as i32;
        // projetée dans le sens où fonçait l'autre, en l'air, en vrille
        let k = if franc { 1.0 } else { 0.6 };
        let fwd = body.forward().xz().normalize_or_zero();
        body.vel += Vec3::new(push.x, 0.0, push.y) * BOOST_RAM_PUSH.get() * k + Vec3::Y * BOOST_RAM_LIFT.get() * k;
        // (décollée tout de suite : sinon ses suspensions encore au sol
        // amortissent l'envol)
        tf.translation.y += 0.3 * k;
        body.launched = 0.4;
        let roll = if push.dot(Vec2::new(-fwd.y, fwd.x)) > 0.0 { -1.0 } else { 1.0 };
        body.ang_vel += body.rot * Vec3::NEG_Z * (roll * BOOST_RAM_SPIN.get() * k) + Vec3::Y * (roll * 2.0 * k);
        if health.damage(dmg) {
            knock_out(lives, effects);
        }
        effects.ram_cooldown = BOOST_RAM_COOLDOWN.get();
    };
    // Percutée par une voiture simulée ici (le joueur ou un PNJ, qui a
    // détecté le choc de son côté)
    // (les deux voitures étant simulées ici, celle qui détecte le choc le
    // compte pour les deux : l'autre, déjà repoussée, ne le verrait plus)
    while let Some(k) = rams.iter().position(|r| r.victim == entity) {
        let r = rams.swap_remove(k);
        if immune {
            continue;
        }
        match r.what {
            RamKind::Launch if effects.ram_cooldown <= 0.0 => {
                launch(tf, body, health, lives, effects, r.push, r.franc, r.by);
                struck = true;
                snd.impact = snd.impact.max(BIG_IMPACT_SPEED.get());
                impact_events.send(VehicleImpact { entity, position: tf.translation + Vec3::Y * 0.6, normal: Vec3::new(r.push.x, 0.0, r.push.y), speed: BIG_IMPACT_SPEED.get() * 2.0, kind: ImpactKind::Car });
                rammed = true;
            }
            RamKind::Clash if effects.ram_cooldown <= 0.0 => {
                struck = true;
                health.hit_with(r.by, crate::shop::prizes::Blow::Boost, None);
                if health.damage(BOOST_CLASH_DAMAGE.get()) {
                    knock_out(lives, effects);
                }
                effects.ram_cooldown = BOOST_RAM_COOLDOWN.get();
                snd.impact = snd.impact.max(BIG_IMPACT_SPEED.get());
                rammed = true;
            }
            RamKind::Hit(role) if health.hit_cooldown <= 0.0 => {
                if role != CarHitRole::Attacker {
                    health.hit_by(r.by);
                }
                if health.damage(role.damage()) {
                    knock_out(lives, effects);
                }
                health.hit_cooldown = COLLISION_COOLDOWN.get();
                snd.impact = snd.impact.max(SMALL_IMPACT_SPEED.get() * 2.0);
            }
            _ => {}
        }
    }
    for hit in report.impacts.iter().filter(|h| h.kind == ImpactKind::Car) {
        if immune || effects.ram_cooldown > 0.0 || rammed {
            break;
        }
        let me = tf.translation.xz();
        let Some(other) = others
            .iter()
            .min_by(|a, b| a.pos.xz().distance(hit.point.xz()).total_cmp(&b.pos.xz().distance(hit.point.xz())))
        else {
            break;
        };
        let to_other = (other.pos.xz() - me).normalize_or_zero();
        let my_fwd = body.forward().xz().normalize_or_zero();
        let other_fwd = (other.rot * Vec3::NEG_Z).xz().normalize_or_zero();
        // l'un fonce-t-il sur l'autre ? (cap vers l'autre, 1 = droit dessus)
        let my_aim = my_fwd.dot(to_other);
        let other_aim = other_fwd.dot(-to_other);
        // (vitesses d'avant le choc : celle de l'autre n'a pas encore bougé)
        let closing = (body.vel.xz() - other.vel).dot(to_other).max(hit.speed);
        if closing < BOOST_RAM_MIN_SPEED.get() {
            continue;
        }
        // les deux en plein boost, droit l'un sur l'autre : -20 PV chacune
        if boosting && other.boosting && my_aim >= BOOST_RAM_FRANC_AIM.get() && other_aim >= BOOST_RAM_FRANC_AIM.get() {
            struck = true;
            health.hit_with(other.key, crate::shop::prizes::Blow::Boost, None);
            if health.damage(BOOST_CLASH_DAMAGE.get()) {
                knock_out(lives, effects);
            }
            effects.ram_cooldown = BOOST_RAM_COOLDOWN.get();
            snd.impact = snd.impact.max(BIG_IMPACT_SPEED.get());
            impact_events.send(VehicleImpact { entity, position: hit.point, normal: hit.normal, speed: BIG_IMPACT_SPEED.get() * 2.0, kind: ImpactKind::Car });
            shock(commands, hit.point, Vec3::new(to_other.x, 0.0, to_other.y));
            if let Some(victim) = other.entity {
                rams.push(Ram { victim, push: Vec2::ZERO, franc: true, by: index, what: RamKind::Clash });
            }
            rammed = true;
            break;
        }
        // un joueur distant qui fonce sur nous au boost (chez lui, il ne
        // sait pas qu'il nous projette : c'est à nous de le faire)
        let hit_by_remote = other.entity.is_none() && other.boosting && (!boosting || other_aim > my_aim) && other_aim > 0.3;
        if hit_by_remote {
            let push = if other.vel.length() > 1.0 { other.vel.normalize() } else { other_fwd };
            launch(tf, body, health, lives, effects, push, other_aim >= BOOST_RAM_FRANC_AIM.get(), other.key);
            struck = true;
            shock(commands, hit.point, Vec3::new(to_other.x, 0.0, to_other.y));
            snd.impact = snd.impact.max(BIG_IMPACT_SPEED.get());
            impact_events.send(VehicleImpact { entity, position: hit.point, normal: hit.normal, speed: BIG_IMPACT_SPEED.get() * 2.0, kind: ImpactKind::Car });
            rammed = true;
        } else if boosting && my_aim > 0.3 && (!other.boosting || my_aim >= other_aim) {
            // c'est nous qui fonçons : 5 PV seulement
            shock(commands, hit.point, Vec3::new(to_other.x, 0.0, to_other.y));
            if health.damage(BOOST_RAM_SELF_DAMAGE.get()) {
                knock_out(lives, effects);
            }
            effects.ram_cooldown = BOOST_RAM_COOLDOWN.get();
            snd.impact = snd.impact.max(BIG_IMPACT_SPEED.get());
            impact_events.send(VehicleImpact { entity, position: hit.point, normal: hit.normal, speed: hit.speed, kind: ImpactKind::Car });
            // la voiture percutée, si elle est simulée ici, sera projetée
            if let Some(victim) = other.entity {
                let push = if body.vel.xz().length() > 1.0 { body.vel.xz().normalize() } else { my_fwd };
                rams.push(Ram { victim, push, franc: my_aim >= BOOST_RAM_FRANC_AIM.get(), by: index, what: RamKind::Launch });
            }
            rammed = true;
        }
        break;
    }
    // Foot : une attaque au boost fait perdre la balle, sauf sous bouclier
    if struck && inv.ball > 0 && health.shield <= 0.0 {
        request_item_use(net, 5, pos2, Vec2::ZERO, 0, index);
    }
    if rammed {
        health.hit_cooldown = health.hit_cooldown.max(COLLISION_COOLDOWN.get());
    }
    for hit in &report.impacts {
        if rammed && hit.kind == ImpactKind::Car {
            continue; // déjà compté au titre du choc au boost
        }
        if immune {
            if hit.speed > 0.0 {
                impact_events.send(VehicleImpact { entity, position: hit.point, normal: hit.normal, speed: hit.speed, kind: hit.kind });
            }
            continue;
        }
        // Garée sur le plateau, la voiture qui bute doucement contre la
        // cabine ou les ridelles (le camion tangue sur les bosses) ne
        // s'abîme pas : seul un vrai choc compte
        // Atterrissage à l'endroit : juste un "floc" ou un "bonk", pas de dégâts
        if hit.kind == ImpactKind::Landing {
            if on_truck {
                snd.deck_hit = snd.deck_hit.max(hit.speed.min(BIG_IMPACT_SPEED.get() * 0.9));
            } else {
                snd.mud_hit = snd.mud_hit.max(hit.speed.min(BIG_IMPACT_SPEED.get() * 0.9));
            }
            continue;
        }
        if on_truck && hit.kind == ImpactKind::Truck && hit.speed < BIG_IMPACT_SPEED.get() {
            snd.deck_hit = snd.deck_hit.max(hit.speed);
            continue;
        }
        // le son du choc, lui, se joue même sans dégâts (délai entre deux chocs)
        if on_truck && hit.speed < BIG_IMPACT_SPEED.get() {
            snd.deck_hit = snd.deck_hit.max(hit.speed);
        } else if hit.kind == ImpactKind::Ground && hit.speed < BIG_IMPACT_SPEED.get() {
            // la caisse qui tape dans la boue : un "floc" sourd, pas de la tôle
            snd.mud_hit = snd.mud_hit.max(hit.speed);
        } else {
            snd.impact = snd.impact.max(hit.speed);
        }
        if hit.kind == ImpactKind::Car {
            // Choc entre deux voitures (sans booster) : voir `car_hit_damage`
            if health.hit_cooldown <= 0.0 {
                if let Some((role, other)) = car_hit_role(tf.translation, vel_before, hit, others) {
                    if role != CarHitRole::Attacker {
                        health.hit_by(other.key);
                    }
                    if health.damage(role.damage()) {
                        knock_out(lives, effects);
                    }
                    health.hit_cooldown = COLLISION_COOLDOWN.get();
                    // l'autre voiture, si elle est simulée ici
                    if let Some(victim) = other.entity {
                        rams.push(Ram { victim, push: Vec2::ZERO, franc: false, by: index, what: RamKind::Hit(role.other()) });
                    }
                }
            }
        } else {
            if hit.kind == ImpactKind::Truck && hit.speed >= SMALL_IMPACT_SPEED.get() {
                health.hit_by(KILLER_TRUCK);
            }
            if health.impact(hit.speed) {
                knock_out(lives, effects);
            }
        }
        if hit.speed > 0.0 {
            impact_events.send(VehicleImpact { entity, position: hit.point, normal: hit.normal, speed: hit.speed, kind: hit.kind });
        }
    }
    for s in &report.scrapes {
        scrape_events.send(VehicleScrape { entity, position: s.point, speed: s.speed, dir: s.dir, normal: s.normal });
    }
    spin_speed.0 = report.spin_speed;
    let StepReport { wheel_contact, wheel_on_platform, body_contact, airborne, just_landed, ground_vel, .. } = report;
    let pos = tf.translation;
    let v = body.vel;
    let forward = body.forward();
    if just_landed {
        snd.land = report.landing_speed.max(snd.land);
    }

    // ── Pour les sons : glissade des pneus, frottement de la caisse, accélérateur ──
    {
        let rel = v - Vec3::new(ground_vel.x, 0.0, ground_vel.y);
        let side = Vec3::new(-forward.z, 0.0, forward.x);
        let on_wheels = wheel_contact.iter().any(|c| *c);
        let slide = ((rel.dot(side).abs() - 2.5) / 8.0).clamp(0.0, 1.0);
        let fwd_speed = rel.dot(forward);
        let braking = if burnout {
            0.9
        } else if handbrake && fwd_speed.abs() > 4.0 {
            (fwd_speed.abs() / 20.0).clamp(0.4, 1.0)
        } else if brake && fwd_speed > 10.0 {
            ((fwd_speed - 10.0) / 20.0).clamp(0.2, 0.8)
        } else {
            0.0
        };
        snd.skid = if on_wheels { slide.max(braking) } else { 0.0 };
        // (roues bloquées ou qui patinent : elles glissent)
        let locked = burnout || handbrake;
        snd.slide = if !on_wheels { 0.0 } else if locked { slide.max(braking) } else { slide };
        snd.brake = if on_wheels && !locked { braking } else { 0.0 };
        snd.roll = if on_wheels { (rel.length() / MAX_SPEED.get()).min(1.2) } else { 0.0 };
        let rubbing = if body_contact { (rel.length() / 15.0).clamp(0.0, 1.0) } else { 0.0 };
        // Sur le camion : roulement sourd sur la tôle du plateau (selon la
        // vitesse par rapport au camion), et pas de raclement métallique
        let on_deck = wheel_contact.iter().zip(wheel_on_platform.iter()).any(|(c, p)| *c && *p);
        snd.soft = if on_deck { 0.0 } else { soil_softness_at(pos.xz()).clamp(0.0, 1.0) };
        if on_deck {
            snd.deck = (rel.length() / 12.0).clamp(0.0, 1.0).max(rubbing * 0.5);
            snd.scrape = 0.0;
        } else {
            snd.deck = 0.0;
            snd.scrape = if immune { 0.0 } else { rubbing };
        }
        snd.throttle = throttle || boosting;
        // Boue : les roues roulent sur la piste (pas sur le camion), plus fort
        // avec la vitesse et sur un sol déjà labouré
        let on_ground = wheel_contact.iter().zip(wheel_on_platform.iter()).any(|(c, p)| *c && !*p);
        snd.mud = if on_ground {
            let wear = ground.terrain.wear_at(pos.x, pos.z);
            (rel.length() / MAX_SPEED.get()).clamp(0.0, 1.0) * (0.35 + 0.65 * wear)
        } else {
            0.0
        };
    }

    // Les 4 roues sur le camion : on récupère 1 point de vie par seconde
    let on_platform = wheel_on_platform.iter().all(|p| *p);
    // Sur le camion qui roule, une roue décolle souvent une fraction de
    // seconde : on reste en soins tant que ça ne dure pas
    if on_platform {
        health.platform_off = 0.0;
    } else {
        health.platform_off += dt;
    }
    // ... et les 4 roues au-dessus du plateau lui-même (pas des rampes)
    let bed = ground.obstacles.first().is_some_and(|o| {
        car_dims(model).wheels.iter().all(|&(wx, wz)| {
            let w = tf.transform_point(Vec3::new(wx, 0.0, wz));
            let (u, v) = o.local(w.x, w.z);
            u >= TRUCK_RAMP_LEN && u <= TRUCK_RAMP_LEN + TRUCK_BED_LEN && v.abs() <= o.half_width
        })
    });
    let eligible = !health.dead && bed && health.platform_off < HEAL_GRACE.get();
    // Une seule voiture soignée à la fois : la première arrivée garde la
    // priorité jusqu'à ce qu'une de ses roues sorte du plateau
    if eligible {
        if heal_slot.0.is_none() {
            heal_slot.0 = Some(entity);
        }
    } else if heal_slot.0 == Some(entity) {
        heal_slot.0 = None;
    }
    health.healing = eligible && heal_slot.0 == Some(entity);
    health.heal_blocked = eligible && !health.healing;
    if health.healing {
        if health.hp < MAX_HP.get() {
            // Voxels perdus : on ne se soigne qu'avec ceux qu'on a ramassés
            // et rapportés (chacun vaut sa part de la vie totale)
            // (soins renforcés pendant un événement camion)
            let mut amount = dt * active_mode().tuning.heal_per_sec * heal_slot.1;
            if health.voxels_lost > 0 {
                amount = amount.min(health.heal_credit);
                health.heal_credit -= amount;
            }
            health.heal_acc += amount;
            // (petite marge : la somme des fractions de crédit peut tomber
            // à 0,9999 au lieu de 1, et le dernier PV ne venait jamais)
            while health.heal_acc >= 1.0 - 1e-3 {
                health.heal_acc -= 1.0;
                health.hp = (health.hp + 1).min(MAX_HP.get());
            }
            if health.hp >= MAX_HP.get() {
                health.just_restored = true; // voiture remise à neuf
            }
        }
        if health.hp >= MAX_HP.get() {
            // remise à neuf : on repart de zéro
            health.voxels_lost = 0;
            health.heal_credit = 0.0;
        }
    } else {
        health.heal_acc = 0.0;
    }
    // Pas de traces de pneus sur le camion (une roue arrière dessus suffit)
    let rear_on_platform = wheel_on_platform[2] || wheel_on_platform[3];

    // ── Traces de pneus : à l'atterrissage d'un saut, et en continu pendant un dérapage ──
    let right = Vec3::new(-forward.z, 0.0, forward.x);
    let mark_rot = Quat::from_rotation_y(body.yaw);
    if just_landed && !rear_on_platform {
        spawn_skid_pair(commands, skid, ground, pos, right, mark_rot);
        trail.timer = SKID_INTERVAL.get();
    }
    // Frein à main, ou frein normal appuyé alors qu'on roule encore vite en
    // avant ; ou pneus qui glissent franchement de côté (dérapage)
    let lateral_slip = (v.dot(right)).abs();
    let braking_hard = !airborne
        && !rear_on_platform
        && ((handbrake && body.speed.abs() > SKID_HANDBRAKE_SPEED.get())
            || (brake && body.speed > SKID_BRAKE_SPEED.get())
            || lateral_slip > SKID_SLIP_SPEED.get()
            || burnout
            || kick);

    // Donut, ou huile : les roues arrière patinent (affichage) et fument
    // (sortie de donut : elles patinent sur place, et marquent le sol)
    let spinning = (burnout || kick) && !airborne;
    let oil_slip = oil > 0.0 && !airborne && !rear_on_platform;
    // roues avant bloquées pendant le donut (frein à main serré)
    rear_spin.1 = burnout && !airborne;
    // les roues arrière patinent plus ou moins vite (le moteur « cherche » l'adhérence)
    effects.burn_phase = (effects.burn_phase + dt) % 1000.0;
    let t = effects.burn_phase;
    let surge = 0.72 + 0.2 * (t * 2.3).sin() + 0.08 * (t * 7.7 + 1.3).sin();
    rear_spin.0 = if spinning {
        DONUT_WHEEL_SPIN.get() * if kick { 1.0 } else { surge }
    } else if oil_slip {
        // elles tournent plus vite que la voiture n'avance
        (body.speed.abs() * 1.6).max(8.0) * body.speed.signum()
    } else {
        0.0
    };
    // Fumée des pneus (voir fx/smoke.rs) : à fond en donut, moins sur l'huile ;
    // en dérapage, seulement sur le béton de la zone grise (ailleurs, la
    // terre part en boue)
    effects.tire_smoke = if spinning {
        1.0
    } else if oil_slip {
        0.7
    } else if braking_hard {
        SKID_SMOKE_AMOUNT.get() * soil_mix_at(pos.xz())[1]
    } else {
        0.0
    };
    trail.timer -= dt;
    if braking_hard {
        // Traînée continue derrière les deux roues arrière : on relie le point
        // précédent au point actuel par une bande, dès qu'on a avancé d'au
        // moins 25 cm (inutile de poser une bande par frame à basse vitesse).
        let rear = pos - forward * 1.2; // essieu arrière (z local +1.2 = derrière)
        let cur = [rear - right * 0.95, rear + right * 0.95];
        let prev_opt = trail.prev;
        match prev_opt {
            Some(prev) => {
                let moved = Vec2::new(cur[0].x - prev[0].x, cur[0].z - prev[0].z).length();
                if moved > 0.25 {
                    for k in 0..2 {
                        spawn_skid_strip(commands, skid, ground, prev[k], cur[k]);
                    }
                    trail.prev = Some(cur);
                }
            }
            None => trail.prev = Some(cur),
        }
    } else {
        trail.prev = None;
    }

    // Comptage des tours : on cumule le chemin parcouru le long de la piste
    let angle = track_angle(Vec2::new(pos.x, pos.z));
    let mut delta = angle - race.last_angle;
    if delta > PI {
        delta -= TAU;
    } else if delta < -PI {
        delta += TAU;
    }
    race.last_angle = angle;
    race.progress = (race.progress + delta).max(0.0);
    race.lap_time += dt;
    if race.progress >= TAU {
        race.progress -= TAU;
        race.laps += 1;
        let lap = race.lap_time;
        race.last = Some(lap);
        race.best = Some(race.best.map_or(lap, |b| b.min(lap)));
        race.lap_time = 0.0;
    }


    car_status.0 = health.status();
    let mut state = make_state_boost(tf, car_status.0, model, lights, boosting);
    // (bouclier : les autres joueurs voient la bulle)
    if health.shield > 0.0 {
        state[8] += STATE_SHIELD_FLAG;
    }
    // (fumée : chacun la calcule chez lui)
    if effects.smoke_time > 0.0 {
        state[8] += STATE_SMOKE_FLAG;
    }
    if c.perks.ghost {
        state[8] += STATE_PARKED_FLAG;
    }
    // (accélérateur : l'hôte compte l'essence, mode Baril)
    if crate::teams::uses_gas(&controls, body.speed) {
        state[8] += STATE_GAS_FLAG;
    }
    // (roues qui patinent : chacun calcule la boue chez lui)
    if rear_spin.0 != 0.0 {
        state[8] += STATE_SPIN_FLAG;
    }
    // (emote : bulle, fumée et mottes, calculées chez chacun)
    state[8] += STATE_EMOTE_STEP * c.emote.wire() as f32;
    if !is_local {
        publish_state(net, false, index, state, race.laps);
    }
    if is_local {
        net.my_state = state;
    }
}

/// Angle de réapparition : `wanted`, sauf si le camion est dessus ou y arrive
/// dans les secondes qui suivent. La voiture réapparaît alors juste derrière
/// lui (il s'en éloigne : aucun risque d'être percutée)
/// Angle de remise en piste au centre de la piste : si le camion occupe cet
/// endroit (à une largeur de voiture près), juste derrière lui
pub(crate) fn truck_free_angle(ground: &Ground, wanted: f32) -> f32 {
    let Some(obs) = ground.obstacles.first() else { return wanted };
    let r = mid_r();
    let spot = track_point(wanted, r);
    let (u, v) = obs.local(spot.x, spot.y);
    let u_min = obs.segments.iter().map(|s| s.u_start).fold(0.0_f32, f32::min);
    let u_max = obs.segments.iter().map(|s| s.u_end).fold(0.0_f32, f32::max);
    let margin = 3.0; // une voiture : on ne réapparaît ni dans le camion ni collé à lui
    if u > u_min - margin && u < u_max + margin && v.abs() < obs.half_width + margin {
        let rear = obs.anchor + obs.forward() * u_min;
        track_angle(rear) - RESPAWN_BEHIND_TRUCK.get() / r
    } else {
        wanted
    }
}

pub(crate) fn safe_respawn_angle(ground: &Ground, wanted: f32) -> f32 {
    let Some(obs) = ground.obstacles.first() else { return wanted };
    let wrap = |x: f32| (x + PI).rem_euclid(TAU) - PI;
    let r = mid_r();
    // arrière (bout des rampes) et avant (cabine) du camion
    let u_min = obs.segments.iter().map(|s| s.u_start).fold(0.0_f32, f32::min);
    let u_max = obs.segments.iter().map(|s| s.u_end).fold(0.0_f32, f32::max);
    let rear = obs.anchor + obs.forward() * u_min;
    let front = obs.anchor + obs.forward() * u_max;
    let a_rear = track_angle(rear);
    let length = wrap(track_angle(front) - a_rear).abs();
    // trajet déplacé par d'autres routes : on compte sur SON trajet, et s'il
    // ne passe pas là, aucun risque
    let lay = layout();
    if lay.truck_path.is_some() {
        let (spot, off) = lay.truck_uv(track_point(wanted, r));
        if off.abs() > TRUCK_HALF_WIDTH + 3.0 {
            return wanted;
        }
        let s = wrap(spot - lay.truck_uv(rear).0) * lay.truck_r;
        let close = s > -RESPAWN_BEHIND_TRUCK.get() && s < u_max - u_min + RESPAWN_TRUCK_CLEAR.get();
        // (en reculant sur la piste, pas sur la route d'où il vient)
        return if close { wanted - (RESPAWN_BEHIND_TRUCK.get() + (u_max - u_min - s).max(0.0).min(s.max(0.0) + 1.0)) / r } else { wanted };
    }
    // position de la réapparition par rapport à l'arrière du camion
    // (positive : devant lui, dans le sens de la course)
    let s = wrap(wanted - a_rear);
    let gap = RESPAWN_BEHIND_TRUCK.get() / r;
    if s > -gap && s < length + RESPAWN_TRUCK_CLEAR.get() / r {
        a_rear - gap
    } else {
        wanted
    }
}

/// Un choc au boost entre deux voitures simulées ici : la percutée sera
/// projetée (dès qu'elle passe dans `settle_step`)
pub(crate) struct Ram {
    victim: Entity,
    push: Vec2,
    franc: bool,
    /// Numéro de la voiture qui fonce
    by: u8,
    /// Ce que subit la voiture percutée : projetée par un boost, choc de
    /// deux boosts face à face, ou simple choc (son rôle : attaquée...)
    what: RamKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RamKind {
    Launch,
    Clash,
    Hit(CarHitRole),
}

/// Rôle d'une voiture dans un choc entre deux voitures (sans booster)
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum CarHitRole {
    /// Elle rentre dans l'autre : -5 PV
    Attacker,
    /// L'autre lui rentre dedans : -10 PV
    Victim,
    /// On ne sait pas : -10 PV
    Unclear,
}

impl CarHitRole {
    fn damage(self) -> i32 {
        match self {
            CarHitRole::Attacker => CAR_HIT_ATTACKER_DAMAGE.get(),
            CarHitRole::Victim => CAR_HIT_VICTIM_DAMAGE.get(),
            CarHitRole::Unclear => CAR_HIT_UNCLEAR_DAMAGE.get(),
        }
    }

    /// Le rôle de l'autre voiture
    fn other(self) -> Self {
        match self {
            CarHitRole::Attacker => CarHitRole::Victim,
            CarHitRole::Victim => CarHitRole::Attacker,
            CarHitRole::Unclear => CarHitRole::Unclear,
        }
    }
}

/// Choc entre deux voitures sans booster : notre rôle, et l'autre voiture.
/// Celle qui rentre dans l'autre (l'attaquante) perd 5 PV, l'attaquée 10 PV ;
/// si on ne peut pas dire laquelle fonce sur l'autre, les deux perdent 10 PV.
/// Chaque machine fait le calcul pour sa propre voiture, avec les vitesses
/// d'avant le choc : les deux arrivent au même verdict.
fn car_hit_role(me: Vec3, my_vel: Vec2, hit: &Impact, others: &[OtherCar]) -> Option<(CarHitRole, OtherCar)> {
    let other = others.iter().min_by(|a, b| a.pos.xz().distance(hit.point.xz()).total_cmp(&b.pos.xz().distance(hit.point.xz())))?;
    let to_other = (other.pos.xz() - me.xz()).normalize_or_zero();
    // vitesse de chacune vers l'autre
    let mine = my_vel.dot(to_other);
    let theirs = other.vel.dot(-to_other);
    // (vitesses d'avant le choc seulement : une voiture qui en pousse une
    // autre à l'arrêt ne l'abîme pas)
    if mine + theirs < CAR_HIT_MIN_SPEED.get() {
        return None; // simple frottement
    }
    let role = if mine - theirs > CAR_HIT_CLEAR_MARGIN.get() {
        CarHitRole::Attacker
    } else if theirs - mine > CAR_HIT_CLEAR_MARGIN.get() {
        CarHitRole::Victim
    } else {
        CarHitRole::Unclear
    };
    debug!("Choc entre voitures : moi {mine:.1} m/s vers l'autre, elle {theirs:.1} m/s vers moi : {role:?}");
    Some((role, *other))
}

/// État d'une voiture simulée ici, pour les autres joueurs : le nôtre (envoyé
/// par `net_send`), ou celui d'un PNJ chez l'hôte d'une partie en réseau
/// (ajouté aux positions envoyées à tous)
fn publish_state(net: &mut Net, is_local: bool, index: u8, mut state: CarState, laps: u32) {
    if is_local {
        net.my_state = state;
    } else if net.enabled && matches!(net.role, Role::Host) {
        state[9] = laps.min(255) as f32;
        net.bot_states.insert(index, state);
    }
}
