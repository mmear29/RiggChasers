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
    race.last_angle = pos.z.atan2(pos.x);
}

pub(crate) fn drive(
    time: Res<Time>,
    mut net: ResMut<Net>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
    skid: Res<SkidAssets>,
    ground: Res<Ground>,
    choice: Res<CarChoice>,
    screen: Res<State<AppState>>,
    mut out_of_lives: EventWriter<OutOfLives>,
    mut q: Query<(
        &mut Transform,
        &mut LocalCar,
        &mut VehicleBody,
        &VehicleControls,
        &mut CarSteer,
        &mut CarStatus,
        &mut SpinSpeed,
        &mut Health,
        &mut Lives,
        &mut Inventory,
        &mut ActiveEffects,
        &mut RaceProgress,
        &mut SkidTrail,
        &mut CarAudioState,
        &mut RearWheelSpin,
    )>,
    others: Query<(&Transform, &CarStatus, &RemoteMotion, &RemoteCar), Without<LocalCar>>,
    settings_return: Res<SettingsReturn>,
    fx: Res<FxAssets>,
    mut impact_events: EventWriter<VehicleImpact>,
    mut scrape_events: EventWriter<VehicleScrape>,
    mut tire_smoke_timer: Local<f32>,
) {
    let Ok((
        mut tf,
        mut car,
        mut body,
        controls,
        mut car_steer,
        mut car_status,
        mut spin_speed,
        mut health,
        mut lives,
        mut inv,
        mut effects,
        mut race,
        mut trail,
        mut snd,
        mut rear_spin,
    )) = q.get_single_mut()
    else {
        return;
    };
    let Some(index) = net.my_index else { return };
    // Rien ne bouge en dehors d'une partie (menus, écran de fin) ; avec les
    // paramètres ouverts en pleine partie, la voiture continue (en
    // multijoueur) ou tout est en pause (en solo : le temps ne s'écoule plus)
    if *screen.get() != AppState::Playing && !settings_return.in_game(&screen) {
        return;
    }
    let Some(model) = choice.0 else { return };
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return; // partie en pause
    }

    // (Re)placement sur la grille quand on connait notre numéro de joueur
    if car.placed_as != Some(index) {
        let (pos, yaw) = start_slot(index);
        let h = ground_height_at(&ground, pos.x, pos.z);
        place_car(&mut tf, &mut body, &mut trail, &mut race, Vec3::new(pos.x, h, pos.z), yaw);
        race.progress = 0.0;
        race.laps = 0;
        race.lap_time = 0.0;
        race.last = None;
        race.best = None;
        car.placed_as = Some(index);
        inv.booster = 0;
        inv.oil = 0;
        inv.rocket = 0;
        inv.selected = ItemKind::Booster;
        effects.boost = None;
        effects.stun = None;
        race.zone = Zone::Pickup;
        race.use_armed = false;
        trail.timer = 0.0;
        health.hp = MAX_HP;
        health.immune = 0.0;
        health.dead = false;
        health.dead_wait = 0.0;
        health.hit_cooldown = 0.0;
        lives.0 = START_LIVES;
        if let Some(m) = materials.get_mut(&car.body) {
            m.base_color = color_for(index);
        }
        return;
    }

    // ── Points de vie : minuteries, et réapparition après une mise hors service ──
    health.immune = (health.immune - dt).max(0.0);
    health.hit_cooldown = (health.hit_cooldown - dt).max(0.0);
    if health.dead {
        if body.vel.length() < 0.5 {
            health.dead_wait += dt;
        }
        // Espace : on passe la "cinématique" de la voiture qui fume
        if (health.dead_wait >= RESPAWN_DELAY || controls.action) && lives.0 == 0 {
            // Plus aucune vie : fin de partie (voir `game_flow`)
            out_of_lives.send(OutOfLives);
            return;
        }
        if health.dead_wait >= RESPAWN_DELAY || controls.action {
            // Réapparition au milieu de la ligne d'arrivée, dans le sens de la course
            let (x, z) = ((INNER_R + OUTER_R) / 2.0, 0.0);
            let h = ground_height_at(&ground, x, z);
            place_car(&mut tf, &mut body, &mut trail, &mut race, Vec3::new(x, h, z), PI);
            race.progress = 0.0; // le tour en cours repart de la ligne
            effects.stun = None;
            effects.boost = None;
            health.hp = MAX_HP;
            health.dead = false;
            health.dead_wait = 0.0;
            health.immune = IMMUNITY_DURATION;
            car_status.0 = health.status();
            net.my_state = make_state(&tf, car_status.0, model);
            return;
        }
    }

    // ── Voiture retournée : Espace la remet sur ses roues au centre de la piste ──
    if body.flipped && controls.action {
        let a = tf.translation.z.atan2(tf.translation.x);
        let r = (INNER_R + OUTER_R) / 2.0;
        let (x, z) = (r * a.cos(), r * a.sin());
        let h = ground_height_at(&ground, x, z);
        place_car(&mut tf, &mut body, &mut trail, &mut race, Vec3::new(x, h + 0.3, z), PI - a);
        health.immune = health.immune.max(FLIP_IMMUNITY);
        car_status.0 = health.status();
        net.my_state = make_state(&tf, car_status.0, model);
        return;
    }

    let forward = body.forward();

    // ── Zone de la piste : vert = ramassage, neutre = rien, rouge = utilisation ──
    let pos2 = Vec2::new(tf.translation.x, tf.translation.z);
    let zone_angle = normalize_angle(pos2.y.atan2(pos2.x));
    let prev_zone = race.zone;
    race.zone = zone_at(zone_angle);
    // Les objets ne s'activent que si l'on entre dans la zone rouge par la
    // fin de la zone grise. Y entrer à reculons depuis la zone verte (l'autre
    // bord de la zone rouge) ne compte pas ; ressortir de la zone rouge
    // désarme, il faudra y rentrer de nouveau par la zone grise.
    if race.zone == Zone::Use && prev_zone == Zone::Neutral {
        race.use_armed = true;
    } else if race.zone != Zone::Use {
        race.use_armed = false;
    }

    match race.zone {
        Zone::Pickup => {
            // Dans la zone verte, on reçoit automatiquement un exemplaire de
            // chacun des trois objets (au plus un de chaque type).
            inv.booster = 1;
            inv.oil = 1;
            inv.rocket = 1;
        }
        Zone::Use => {
            // Sélection : molette (haut = précédent, bas = suivant) ou 1/2/3.
            const ORDER: [ItemKind; 3] = [ItemKind::Booster, ItemKind::Oil, ItemKind::Rocket];
            let cur = ORDER.iter().position(|k| *k == inv.selected).unwrap_or(0);
            if controls.select_step > 0 {
                inv.selected = ORDER[(cur + 1) % 3];
            } else if controls.select_step < 0 {
                inv.selected = ORDER[(cur + 2) % 3];
            }
            if let Some(kind) = controls.select {
                inv.selected = kind;
            }

            // Utilisation : clic gauche sur l'objet sélectionné
            if race.use_armed && !health.dead && controls.use_item {
                match inv.selected {
                    ItemKind::Booster if inv.booster > 0 => {
                        inv.booster -= 1;
                        effects.boost = Some(Timer::from_seconds(BOOST_DURATION, TimerMode::Once));
                    }
                    ItemKind::Oil if inv.oil > 0 => {
                        inv.oil -= 1;
                        let drop_pos = pos2 - Vec2::new(forward.x, forward.z) * ITEM_DROP_BEHIND;
                        request_item_use(&mut net, 1, drop_pos, Vec2::ZERO);
                    }
                    ItemKind::Rocket if inv.rocket > 0 => {
                        inv.rocket -= 1;
                        let fire_pos = pos2 + Vec2::new(forward.x, forward.z) * ITEM_FIRE_AHEAD;
                        request_item_use(&mut net, 2, fire_pos, Vec2::new(forward.x, forward.z));
                    }
                    _ => {} // rien en stock pour cet objet
                }
            }
        }
        Zone::Neutral => {}
    }

    // ── Effet "flaque d'huile" : on glisse et on ralentit tant qu'on est dedans ──
    let in_oil = net.oil.iter().any(|o| o.pos.distance(pos2) < OIL_RADIUS);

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
    let throttle = !dead && !stunned && controls.throttle;
    let brake = !dead && !stunned && controls.brake;
    let handbrake = controls.handbrake && !body.flipped;
    // Donut : frein à main + accélérateur + direction, presque à l'arrêt
    let donut = handbrake && throttle && controls.steer != 0.0 && body.speed.abs() < DONUT_MAX_SPEED;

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
    let others: Vec<OtherCar> = others
        .iter()
        .filter(|(_, status, _, _)| status.0 != STATUS_IMMUNE)
        .map(|(otf, _, motion, remote)| OtherCar { pos: otf.translation, rot: otf.rotation, vel: motion.vel, model: remote.model })
        .collect();
    let input = DriveInput {
        throttle,
        brake,
        handbrake,
        steer: controls.steer,
        boosting,
        stunned,
        dead,
        in_oil,
        collide_with_cars: health.immune <= 0.0,
        donut,
    };
    let report = step_vehicle(&mut tf, &mut body, &mut car_steer.angle, &car_dims(model), &input, &ground, &others, dt);
    // Dégâts des chocs, dans l'ordre où ils sont arrivés
    // Sur le plateau du camion, les petits chocs (roues sur les jointures,
    // bas de caisse qui touche) font un "bonk" sourd au lieu d'un bruit de tôle
    let on_truck = report.wheel_on_platform.iter().any(|p| *p);
    for hit in &report.impacts {
        // le son du choc, lui, se joue même sans dégâts (invulnérable, délai)
        if on_truck && hit.speed < BIG_IMPACT_SPEED {
            snd.deck_hit = snd.deck_hit.max(hit.speed);
        } else if hit.kind == ImpactKind::Ground && hit.speed < BIG_IMPACT_SPEED {
            // la caisse qui tape dans la boue : un "floc" sourd, pas de la tôle
            snd.mud_hit = snd.mud_hit.max(hit.speed);
        } else {
            snd.impact = snd.impact.max(hit.speed);
        }
        if health.impact(hit.speed) {
            knock_out(&mut lives, &mut effects);
        }
        if hit.speed > 0.0 {
            impact_events.send(VehicleImpact { position: hit.point, speed: hit.speed, kind: hit.kind });
        }
    }
    for s in &report.scrapes {
        scrape_events.send(VehicleScrape { position: s.point, speed: s.speed, dir: s.dir, normal: s.normal });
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
        let braking = if donut {
            0.9
        } else if handbrake && fwd_speed.abs() > 4.0 {
            (fwd_speed.abs() / 20.0).clamp(0.4, 1.0)
        } else if brake && fwd_speed > 10.0 {
            ((fwd_speed - 10.0) / 20.0).clamp(0.2, 0.8)
        } else {
            0.0
        };
        snd.skid = if on_wheels { slide.max(braking) } else { 0.0 };
        let rubbing = if body_contact { (rel.length() / 15.0).clamp(0.0, 1.0) } else { 0.0 };
        // Sur le camion : roulement sourd sur la tôle du plateau (selon la
        // vitesse par rapport au camion), et pas de raclement métallique
        let on_deck = wheel_contact.iter().zip(wheel_on_platform.iter()).any(|(c, p)| *c && *p);
        if on_deck {
            snd.deck = (rel.length() / 12.0).clamp(0.0, 1.0).max(rubbing * 0.5);
            snd.scrape = 0.0;
        } else {
            snd.deck = 0.0;
            snd.scrape = rubbing;
        }
        snd.throttle = throttle || boosting;
        // Boue : les roues roulent sur la piste (pas sur le camion), plus fort
        // avec la vitesse et sur un sol déjà labouré
        let on_ground = wheel_contact.iter().zip(wheel_on_platform.iter()).any(|(c, p)| *c && !*p);
        snd.mud = if on_ground {
            let wear = ground.terrain.wear_at(pos.x, pos.z);
            (rel.length() / MAX_SPEED).clamp(0.0, 1.0) * (0.35 + 0.65 * wear)
        } else {
            0.0
        };
    }

    // Les 4 roues sur le camion : on récupère 1 point de vie par seconde
    let on_platform = wheel_on_platform.iter().all(|p| *p);
    if on_platform && !health.dead && health.hp < MAX_HP {
        health.heal_acc += dt;
        while health.heal_acc >= 1.0 {
            health.heal_acc -= 1.0;
            health.hp = (health.hp + 1).min(MAX_HP);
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
        spawn_skid_pair(&mut commands, &skid, &ground, pos, right, mark_rot);
        trail.timer = SKID_INTERVAL;
    }
    // Frein à main, ou frein normal appuyé alors qu'on roule encore vite en
    // avant ; ou pneus qui glissent franchement de côté (dérapage)
    let lateral_slip = (v.dot(right)).abs();
    let braking_hard = !airborne
        && !rear_on_platform
        && ((handbrake && body.speed.abs() > SKID_HANDBRAKE_SPEED)
            || (brake && body.speed > SKID_BRAKE_SPEED)
            || lateral_slip > SKID_SLIP_SPEED
            || donut);

    // Donut : les roues arrière patinent (affichage) et fument
    let spinning = donut && !airborne;
    rear_spin.0 = if spinning { DONUT_WHEEL_SPIN } else { 0.0 };
    *tire_smoke_timer -= dt;
    if spinning && *tire_smoke_timer <= 0.0 {
        *tire_smoke_timer = TIRE_SMOKE_INTERVAL;
        let rear = pos - forward * 1.2;
        for side in [-1.0_f32, 1.0] {
            let wheel = rear + right * (0.95 * side) + Vec3::Y * 0.3;
            let drift = right * (side * 0.6) - forward * 0.8 + Vec3::Y * 0.4;
            spawn_tire_smoke(&mut commands, &fx, wheel, drift);
        }
    }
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
                        spawn_skid_strip(&mut commands, &skid, &ground, prev[k], cur[k]);
                    }
                    trail.prev = Some(cur);
                }
            }
            None => trail.prev = Some(cur),
        }
    } else {
        trail.prev = None;
    }

    // Comptage des tours : on cumule l'angle parcouru autour du centre
    let angle = pos.z.atan2(pos.x);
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
    net.my_state = make_state(&tf, car_status.0, model);
}
