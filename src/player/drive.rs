//! Conduite de la voiture du joueur local : règles de jeu autour de la
//! physique (réapparition, objets, PV, traces, tours, réseau).

use crate::*;

/// Remet la voiture à plat sur ses roues, à une position et un cap donnés,
/// sans vitesse.
pub(crate) fn place_car(tf: &mut Transform, body: &mut VehicleBody, car: &mut LocalCar, pos: Vec3, yaw: f32) {
    body.place(tf, pos, yaw);
    car.skid_prev = None;
    car.last_angle = pos.z.atan2(pos.x);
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
    mut q: Query<(&mut Transform, &mut LocalCar, &mut VehicleBody, &VehicleControls, &mut CarSteer, &mut CarStatus, &mut SpinSpeed)>,
    others: Query<(&Transform, &CarStatus, &RemoteMotion), (With<RemoteCar>, Without<LocalCar>)>,
) {
    let Ok((mut tf, mut car, mut body, controls, mut car_steer, mut car_status, mut spin_speed)) = q.get_single_mut() else { return };
    let Some(index) = net.my_index else { return };
    // Rien ne bouge en dehors d'une partie (menus, écran de fin)
    if *screen.get() != AppState::Playing {
        return;
    }
    let Some(model) = choice.0 else { return };
    let dt = time.delta_secs().min(0.05);

    // (Re)placement sur la grille quand on connait notre numéro de joueur
    if car.placed_as != Some(index) {
        let (pos, yaw) = start_slot(index);
        let h = ground_height_at(&ground, pos.x, pos.z);
        place_car(&mut tf, &mut body, &mut car, Vec3::new(pos.x, h, pos.z), yaw);
        car.progress = 0.0;
        car.laps = 0;
        car.lap_time = 0.0;
        car.last = None;
        car.best = None;
        car.placed_as = Some(index);
        car.inv_booster = 0;
        car.inv_oil = 0;
        car.inv_rocket = 0;
        car.selected = ItemKind::Booster;
        car.boost_timer = None;
        car.stun_timer = None;
        car.zone = Zone::Pickup;
        car.use_armed = false;
        car.skid_timer = 0.0;
        car.hp = MAX_HP;
        car.immune = 0.0;
        car.dead = false;
        car.dead_wait = 0.0;
        car.hit_cooldown = 0.0;
        car.lives = START_LIVES;
        if let Some(m) = materials.get_mut(&car.body) {
            m.base_color = color_for(index);
        }
        return;
    }

    // ── Points de vie : minuteries, et réapparition après une mise hors service ──
    car.immune = (car.immune - dt).max(0.0);
    car.hit_cooldown = (car.hit_cooldown - dt).max(0.0);
    if car.dead {
        if body.vel.length() < 0.5 {
            car.dead_wait += dt;
        }
        // Espace : on passe la "cinématique" de la voiture qui fume
        if (car.dead_wait >= RESPAWN_DELAY || controls.action) && car.lives == 0 {
            // Plus aucune vie : fin de partie (voir `game_flow`)
            out_of_lives.send(OutOfLives);
            return;
        }
        if car.dead_wait >= RESPAWN_DELAY || controls.action {
            // Réapparition au milieu de la ligne d'arrivée, dans le sens de la course
            let (x, z) = ((INNER_R + OUTER_R) / 2.0, 0.0);
            let h = ground_height_at(&ground, x, z);
            place_car(&mut tf, &mut body, &mut car, Vec3::new(x, h, z), PI);
            car.progress = 0.0; // le tour en cours repart de la ligne
            car.stun_timer = None;
            car.boost_timer = None;
            car.hp = MAX_HP;
            car.dead = false;
            car.dead_wait = 0.0;
            car.immune = IMMUNITY_DURATION;
            car_status.0 = car.status();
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
        place_car(&mut tf, &mut body, &mut car, Vec3::new(x, h + 0.3, z), PI - a);
        car.immune = car.immune.max(FLIP_IMMUNITY);
        car_status.0 = car.status();
        net.my_state = make_state(&tf, car_status.0, model);
        return;
    }

    let forward = body.forward();

    // ── Zone de la piste : vert = ramassage, neutre = rien, rouge = utilisation ──
    let pos2 = Vec2::new(tf.translation.x, tf.translation.z);
    let zone_angle = normalize_angle(pos2.y.atan2(pos2.x));
    let prev_zone = car.zone;
    car.zone = zone_at(zone_angle);
    // Les objets ne s'activent que si l'on entre dans la zone rouge par la
    // fin de la zone grise. Y entrer à reculons depuis la zone verte (l'autre
    // bord de la zone rouge) ne compte pas ; ressortir de la zone rouge
    // désarme, il faudra y rentrer de nouveau par la zone grise.
    if car.zone == Zone::Use && prev_zone == Zone::Neutral {
        car.use_armed = true;
    } else if car.zone != Zone::Use {
        car.use_armed = false;
    }

    match car.zone {
        Zone::Pickup => {
            // Dans la zone verte, on reçoit automatiquement un exemplaire de
            // chacun des trois objets (au plus un de chaque type).
            car.inv_booster = 1;
            car.inv_oil = 1;
            car.inv_rocket = 1;
        }
        Zone::Use => {
            // Sélection : molette (haut = précédent, bas = suivant) ou 1/2/3.
            const ORDER: [ItemKind; 3] = [ItemKind::Booster, ItemKind::Oil, ItemKind::Rocket];
            let cur = ORDER.iter().position(|k| *k == car.selected).unwrap_or(0);
            if controls.select_step > 0 {
                car.selected = ORDER[(cur + 1) % 3];
            } else if controls.select_step < 0 {
                car.selected = ORDER[(cur + 2) % 3];
            }
            if let Some(kind) = controls.select {
                car.selected = kind;
            }

            // Utilisation : clic gauche sur l'objet sélectionné
            if car.use_armed && !car.dead && controls.use_item {
                match car.selected {
                    ItemKind::Booster if car.inv_booster > 0 => {
                        car.inv_booster -= 1;
                        car.boost_timer = Some(Timer::from_seconds(BOOST_DURATION, TimerMode::Once));
                    }
                    ItemKind::Oil if car.inv_oil > 0 => {
                        car.inv_oil -= 1;
                        let drop_pos = pos2 - Vec2::new(forward.x, forward.z) * ITEM_DROP_BEHIND;
                        request_item_use(&mut net, 1, drop_pos, Vec2::ZERO);
                    }
                    ItemKind::Rocket if car.inv_rocket > 0 => {
                        car.inv_rocket -= 1;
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
    let stunned = car
        .stun_timer
        .as_mut()
        .map(|t| !t.tick(Duration::from_secs_f32(dt)).finished())
        .unwrap_or(false);
    if car.stun_timer.as_ref().is_some_and(Timer::finished) {
        car.stun_timer = None;
    }


    // Hors service : plus d'accélérateur ni de marche arrière, la voiture
    // roule sur son élan puis s'immobilise.
    let dead = car.dead;
    let throttle = !dead && !stunned && controls.throttle;
    let brake = !dead && !stunned && controls.brake;
    let handbrake = controls.handbrake && !body.flipped;

    let boosting = !dead
        && car
            .boost_timer
            .as_mut()
            .map(|t| !t.tick(Duration::from_secs_f32(dt)).finished())
            .unwrap_or(false);
    if car.boost_timer.as_ref().is_some_and(Timer::finished) {
        car.boost_timer = None;
    }

    // ───────────── Physique ─────────────
    let others: Vec<OtherCar> = others
        .iter()
        .filter(|(_, status, _)| status.0 != STATUS_IMMUNE)
        .map(|(otf, _, motion)| OtherCar { pos: otf.translation, vel: motion.vel })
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
        collide_with_cars: car.immune <= 0.0,
    };
    let report = step_vehicle(&mut tf, &mut body, &mut car_steer.angle, &car_dims(model), &input, &ground, &others, dt);
    // Dégâts des chocs, dans l'ordre où ils sont arrivés
    for speed in &report.impacts {
        car.impact(*speed);
    }
    spin_speed.0 = report.spin_speed;
    let StepReport { wheel_contact, wheel_on_platform, body_contact, airborne, just_landed, ground_vel, .. } = report;
    let pos = tf.translation;
    let v = body.vel;
    let forward = body.forward();
    if just_landed {
        car.snd_land = report.landing_speed.max(car.snd_land);
    }

    // ── Pour les sons : glissade des pneus, frottement de la caisse, accélérateur ──
    {
        let rel = v - Vec3::new(ground_vel.x, 0.0, ground_vel.y);
        let side = Vec3::new(-forward.z, 0.0, forward.x);
        let on_wheels = wheel_contact.iter().any(|c| *c);
        let slide = ((rel.dot(side).abs() - 2.5) / 8.0).clamp(0.0, 1.0);
        let fwd_speed = rel.dot(forward);
        let braking = if handbrake && fwd_speed.abs() > 4.0 {
            (fwd_speed.abs() / 20.0).clamp(0.4, 1.0)
        } else if brake && fwd_speed > 10.0 {
            ((fwd_speed - 10.0) / 20.0).clamp(0.2, 0.8)
        } else {
            0.0
        };
        car.snd_skid = if on_wheels { slide.max(braking) } else { 0.0 };
        car.snd_scrape = if body_contact { (rel.length() / 15.0).clamp(0.0, 1.0) } else { 0.0 };
        car.snd_throttle = throttle || boosting;
        // Boue : les roues roulent sur la piste (pas sur le camion), plus fort
        // avec la vitesse et sur un sol déjà labouré
        let on_ground = wheel_contact.iter().zip(wheel_on_platform.iter()).any(|(c, p)| *c && !*p);
        car.snd_mud = if on_ground {
            let wear = ground.terrain.wear_at(pos.x, pos.z);
            (rel.length() / MAX_SPEED).clamp(0.0, 1.0) * (0.35 + 0.65 * wear)
        } else {
            0.0
        };
    }

    // Les 4 roues sur le camion : on récupère 1 point de vie par seconde
    let on_platform = wheel_on_platform.iter().all(|p| *p);
    if on_platform && !car.dead && car.hp < MAX_HP {
        car.heal_acc += dt;
        while car.heal_acc >= 1.0 {
            car.heal_acc -= 1.0;
            car.hp = (car.hp + 1).min(MAX_HP);
        }
    } else {
        car.heal_acc = 0.0;
    }
    // Pas de traces de pneus sur le camion (une roue arrière dessus suffit)
    let rear_on_platform = wheel_on_platform[2] || wheel_on_platform[3];

    // ── Traces de pneus : à l'atterrissage d'un saut, et en continu pendant un dérapage ──
    let right = Vec3::new(-forward.z, 0.0, forward.x);
    let mark_rot = Quat::from_rotation_y(body.yaw);
    if just_landed && !rear_on_platform {
        spawn_skid_pair(&mut commands, &skid, &ground, pos, right, mark_rot);
        car.skid_timer = SKID_INTERVAL;
    }
    // Frein à main, ou frein normal appuyé alors qu'on roule encore vite en
    // avant ; ou pneus qui glissent franchement de côté (dérapage)
    let lateral_slip = (v.dot(right)).abs();
    let braking_hard = !airborne
        && !rear_on_platform
        && ((handbrake && body.speed.abs() > SKID_HANDBRAKE_SPEED)
            || (brake && body.speed > SKID_BRAKE_SPEED)
            || lateral_slip > SKID_SLIP_SPEED);
    car.skid_timer -= dt;
    if braking_hard {
        // Traînée continue derrière les deux roues arrière : on relie le point
        // précédent au point actuel par une bande, dès qu'on a avancé d'au
        // moins 25 cm (inutile de poser une bande par frame à basse vitesse).
        let rear = pos - forward * 1.2; // essieu arrière (z local +1.2 = derrière)
        let cur = [rear - right * 0.95, rear + right * 0.95];
        let prev_opt = car.skid_prev;
        match prev_opt {
            Some(prev) => {
                let moved = Vec2::new(cur[0].x - prev[0].x, cur[0].z - prev[0].z).length();
                if moved > 0.25 {
                    for k in 0..2 {
                        spawn_skid_strip(&mut commands, &skid, &ground, prev[k], cur[k]);
                    }
                    car.skid_prev = Some(cur);
                }
            }
            None => car.skid_prev = Some(cur),
        }
    } else {
        car.skid_prev = None;
    }

    // Comptage des tours : on cumule l'angle parcouru autour du centre
    let angle = pos.z.atan2(pos.x);
    let mut delta = angle - car.last_angle;
    if delta > PI {
        delta -= TAU;
    } else if delta < -PI {
        delta += TAU;
    }
    car.last_angle = angle;
    car.progress = (car.progress + delta).max(0.0);
    car.lap_time += dt;
    if car.progress >= TAU {
        car.progress -= TAU;
        car.laps += 1;
        let lap = car.lap_time;
        car.last = Some(lap);
        car.best = Some(car.best.map_or(lap, |b| b.min(lap)));
        car.lap_time = 0.0;
    }


    car_status.0 = car.status();
    net.my_state = make_state(&tf, car_status.0, model);
}
