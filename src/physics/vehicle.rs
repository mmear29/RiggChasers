//! Physique des voitures : corps rigide, roues, pneus, caisse, sauts, tonneaux.

use crate::*;

/// Remet la voiture à plat sur ses roues, à une position et un cap donnés,
/// sans vitesse.
pub(crate) fn place_car(tf: &mut Transform, car: &mut LocalCar, pos: Vec3, yaw: f32) {
    car.yaw = yaw;
    car.rot = Quat::from_rotation_y(yaw);
    car.vel = Vec3::ZERO;
    car.ang_vel = Vec3::ZERO;
    car.speed = 0.0;
    car.no_wheel_time = 0.0;
    car.flipped = false;
    car.skid_prev = None;
    car.contact_modes = [CONTACT_NONE; BODY_POINT_COUNT + 4];
    car.last_angle = pos.z.atan2(pos.x);
    tf.translation = pos;
    tf.rotation = car.rot;
}

pub(crate) fn drive(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut net: ResMut<Net>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
    skid: Res<SkidAssets>,
    ground: Res<Ground>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel_events: EventReader<MouseWheel>,
    choice: Res<CarChoice>,
    screen: Res<State<AppState>>,
    mut out_of_lives: EventWriter<OutOfLives>,
    mut q: Query<(&mut Transform, &mut LocalCar, &mut CarSteer, &mut CarStatus, &mut SpinSpeed)>,
    others: Query<(&Transform, &CarStatus, &RemoteMotion), (With<RemoteCar>, Without<LocalCar>)>,
) {
    // Molette : on lit TOUS les évènements de la frame (même si on sort plus
    // tôt), et on ne garde que le sens global du défilement.
    let scroll: f32 = wheel_events.read().map(|e| e.y).sum();
    let Ok((mut tf, mut car, mut car_steer, mut car_status, mut spin_speed)) = q.get_single_mut() else { return };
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
        place_car(&mut tf, &mut car, Vec3::new(pos.x, h, pos.z), yaw);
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
        if car.vel.length() < 0.5 {
            car.dead_wait += dt;
        }
        // Espace : on passe la "cinématique" de la voiture qui fume
        if (car.dead_wait >= RESPAWN_DELAY || keys.just_pressed(KeyCode::Space)) && car.lives == 0 {
            // Plus aucune vie : fin de partie (voir `game_flow`)
            out_of_lives.send(OutOfLives);
            return;
        }
        if car.dead_wait >= RESPAWN_DELAY || keys.just_pressed(KeyCode::Space) {
            // Réapparition au milieu de la ligne d'arrivée, dans le sens de la course
            let (x, z) = ((INNER_R + OUTER_R) / 2.0, 0.0);
            let h = ground_height_at(&ground, x, z);
            place_car(&mut tf, &mut car, Vec3::new(x, h, z), PI);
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
    if car.flipped && keys.just_pressed(KeyCode::Space) {
        let a = tf.translation.z.atan2(tf.translation.x);
        let r = (INNER_R + OUTER_R) / 2.0;
        let (x, z) = (r * a.cos(), r * a.sin());
        let h = ground_height_at(&ground, x, z);
        place_car(&mut tf, &mut car, Vec3::new(x, h + 0.3, z), PI - a);
        car.immune = car.immune.max(FLIP_IMMUNITY);
        car_status.0 = car.status();
        net.my_state = make_state(&tf, car_status.0, model);
        return;
    }

    let forward = Vec3::new(-car.yaw.sin(), 0.0, -car.yaw.cos());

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
            if scroll < 0.0 {
                car.selected = ORDER[(cur + 1) % 3];
            } else if scroll > 0.0 {
                car.selected = ORDER[(cur + 2) % 3];
            }
            if keys.just_pressed(KeyCode::Digit1) {
                car.selected = ItemKind::Booster;
            }
            if keys.just_pressed(KeyCode::Digit2) {
                car.selected = ItemKind::Oil;
            }
            if keys.just_pressed(KeyCode::Digit3) {
                car.selected = ItemKind::Rocket;
            }

            // Utilisation : clic gauche sur l'objet sélectionné
            if car.use_armed && !car.dead && mouse.just_pressed(MouseButton::Left) {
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

    // Commandes (KeyCode = position physique : WASD sur QWERTY = ZQSD sur AZERTY)
    // Hors service : plus d'accélérateur ni de marche arrière, la voiture
    // roule sur son élan puis s'immobilise.
    let dead = car.dead;
    let throttle = !dead && !stunned && (keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp));
    let brake = !dead && !stunned && (keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown));
    let left = keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft);
    let right_key = keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight);
    let handbrake = keys.pressed(KeyCode::Space) && !car.flipped;

    let boosting = !dead
        && car
            .boost_timer
            .as_mut()
            .map(|t| !t.tick(Duration::from_secs_f32(dt)).finished())
            .unwrap_or(false);
    if car.boost_timer.as_ref().is_some_and(Timer::finished) {
        car.boost_timer = None;
    }

    // Braquage des roues avant : moins fort à haute vitesse (comme un vrai
    // volant qu'on tourne moins vite), lissé dans le temps.
    let steer = if stunned { 0.0 } else { (left as i32 - right_key as i32) as f32 };
    let max_steer = STEER_VIS_MAX / (1.0 + car.speed.abs() / 18.0);
    car_steer.angle += (steer * max_steer - car_steer.angle) * (1.0 - (-10.0 * dt).exp());
    let steer_a = car_steer.angle;

    // ───────────── Physique 3D : corps rigide ─────────────
    // dimensions physiques du modèle choisi (voir `car_dims`)
    let dims = car_dims(model);
    let com_y = dims.com_y;
    let wheel_r = dims.wheel_r;
    let body_points = dims.body_points();
    let mut modes = car.contact_modes;
    let com_local = Vec3::new(0.0, com_y, 0.0);
    let mut rot = car.rot;
    let mut com = tf.translation + rot * com_local;
    let mut v = car.vel;
    let mut w = car.ang_vel;
    let x_rest = GRAVITY / (4.0 * WHEEL_K); // compression au repos de chaque ressort
    let h = dt / PHYS_SUBSTEPS as f32;
    let mut wheel_contact = [false; 4];
    let mut wheel_on_platform = [false; 4];
    let mut wheel_x = [0.0_f32; 4];
    let mut body_contact = false;
    let mut body_impact = 0.0_f32;
    let mut was_grounded = car.no_wheel_time == 0.0;
    let vy_before = car.vel.y; // pour le son d'atterrissage

    for _ in 0..PHYS_SUBSTEPS {
        let mut force = Vec3::new(0.0, -GRAVITY, 0.0);
        let mut torque = Vec3::ZERO;
        let up = rot * Vec3::Y;
        let car_fwd = rot * Vec3::NEG_Z;
        let flat_fwd = Vec3::new(car_fwd.x, 0.0, car_fwd.z).normalize_or_zero();
        // Si la voiture est sur le camion, tout se mesure par rapport à lui :
        // sa vitesse, et sa rotation (il tourne en rond, son cap change sans cesse)
        let (_, pv2, pw) = ground_support_at(&ground, com.x, com.z);
        let platform_v = Vec3::new(pv2.x, 0.0, pv2.y);
        let platform_yaw_rate = -pw; // cap du camion = PI - angle : il diminue
        let speed_now = (v - platform_v).dot(flat_fwd);
        wheel_contact = [false; 4];
        wheel_on_platform = [false; 4];

        // ── Roues : ressort de suspension + adhérence des pneus ──
        for (k, (wx, wz)) in dims.wheels.into_iter().enumerate() {
            let r = rot * Vec3::new(wx, wheel_r - com_y, wz);
            let center = com + r;
            let (mut gh, mut gvel2, _) = ground_support_at_y(&ground, center.x, center.z, center.y - wheel_r);
            let mut x = wheel_r + x_rest - (center.y - gh);
            wheel_x[k] = x;
            // Pas de contact : roue en l'air, voiture couchée/retournée, ou
            // sol beaucoup trop haut d'un coup (c'est un mur, pas une pente)
            // Sur un obstacle (camion) : si la roue est entrée dans sa paroi plus
            // qu'elle n'est posée dessus, on l'en ressort par le côté au lieu de
            // la porter. (Sur la piste, jamais : le relief n'a pas de paroi, la
            // roue est toujours portée, même très enfoncée à haute vitesse.)
            let mi = BODY_POINT_COUNT + k;
            match obstacle_box_contact(&ground, center - Vec3::Y * wheel_r) {
                None => modes[mi] = CONTACT_NONE,
                Some((depth, push, below)) => {
                    if modes[mi] == CONTACT_NONE {
                        // elle vient d'y entrer : par le dessus ou par une paroi ?
                        // (jamais "par-dessous" pour une roue : au bout d'une
                        // rampe, elle doit monter dessus, pas passer sous)
                        let _ = below;
                        modes[mi] = if push.length() * 2.0 < depth {
                            CONTACT_SIDE
                        } else {
                            CONTACT_TOP
                        };
                    }
                    if modes[mi] == CONTACT_BELOW {
                        // sous une planche : seule la piste porte la roue
                        gh = ground.terrain.height(center.x, center.z);
                        gvel2 = Vec2::ZERO;
                        x = wheel_r + x_rest - (center.y - gh);
                        wheel_x[k] = x;
                    }
                    if modes[mi] == CONTACT_SIDE {
                        let pv = v + w.cross(r);
                        let n = Vec3::new(push.x, 0.0, push.y).normalize_or_zero();
                        let f = n * (BODY_K * push.length() - BODY_C * pv.dot(n)).max(0.0);
                        force += f;
                        torque += r.cross(f);
                        continue;
                    }
                }
            }
            if up.y < 0.3 || x <= 0.0 {
                continue;
            }
            wheel_contact[k] = true;
            // (le sol bouge sous cette roue : elle est sur le camion)
            wheel_on_platform[k] = gvel2 != Vec2::ZERO;
            let contact = Vec3::new(center.x, gh, center.z);
            let rc = contact - com;
            // Vitesse du point de contact par rapport au sol (qui peut bouger : le camion)
            let gvy = if gvel2 != Vec2::ZERO { ground_vertical_velocity(&ground, center.x, center.z) } else { 0.0 };
            let vp = v + w.cross(rc) - Vec3::new(gvel2.x, gvy, gvel2.y);

            let mut n_force = WHEEL_K * x - WHEEL_C * vp.y;
            if x > WHEEL_BUMP_STOP {
                n_force += WHEEL_K * 12.0 * (x - WHEEL_BUMP_STOP);
            }
            let n_force = n_force.max(0.0);

            // Directions du pneu (à plat) : avant de la roue, et sa droite
            let is_front = wz < 0.0;
            let wheel_dir = if is_front { rot * (Quat::from_rotation_y(steer_a) * Vec3::NEG_Z) } else { car_fwd };
            let f = Vec3::new(wheel_dir.x, 0.0, wheel_dir.z).normalize_or_zero();
            let side = f.cross(Vec3::Y);
            let v_long = vp.dot(f);
            let v_lat = vp.dot(side);

            // Adhérence
            let mut mu_lat = MU_LAT_BASE + MU_LAT_PER_SPEED * speed_now.abs();
            let mut mu_long = MU_LONG;
            if in_oil {
                mu_lat *= 0.3;
                mu_long *= 0.3;
            }
            if handbrake && !is_front {
                mu_lat *= HANDBRAKE_REAR_GRIP;
            }
            if stunned {
                mu_lat *= 0.4;
            }
            let f_lat = (-v_lat * TIRE_LAT_STIFF).clamp(-mu_lat * n_force, mu_lat * n_force);

            // Moteur / freins (4 roues motrices)
            let f_long = if boosting {
                BOOST_ACCEL / 4.0 * ((BOOST_SPEED - v_long) / 3.0).clamp(0.0, 1.0)
            } else if handbrake && !is_front {
                -v_long * 30.0 // roues arrière bloquées
            } else if throttle {
                ACCEL / 4.0 * ((MAX_SPEED - v_long) / 3.0).clamp(0.0, 1.0)
            } else if brake && speed_now > 1.0 {
                -(BRAKE / 4.0).min(v_long.abs() * 20.0) * v_long.signum()
            } else if brake {
                // marche arrière, limitée à 30 % de la vitesse max
                -ACCEL / 4.0 * 0.6 * ((MAX_SPEED * 0.3 + v_long) / 2.0).clamp(0.0, 1.0)
            } else {
                // roue libre (moteur mort : ça freine nettement plus)
                let drag = (if dead { DRAG * 2.5 } else { DRAG }) / 4.0;
                -drag.min(v_long.abs() * 10.0) * v_long.signum()
            };
            let f_long = f_long.clamp(-mu_long * n_force, mu_long * n_force);

            let fw = Vec3::Y * n_force + f * f_long;
            force += fw;
            torque += rc.cross(fw);
            // force latérale appliquée plus haut (voir LAT_FORCE_RAISE)
            let fl = side * f_lat;
            force += fl;
            torque += (rc + up * (com_y * LAT_FORCE_RAISE)).cross(fl);
        }

        let grounded = wheel_contact.iter().filter(|c| **c).count();
        if grounded >= 2 {
            force -= up * (DOWNFORCE * speed_now * speed_now);
        }
        if grounded == 0 {
            force.y -= AIR_EXTRA_GRAVITY;
            let pitch_axis = rot * Vec3::X;
            // Décollage : on bride la vitesse verticale vers le haut, et la
            // vitesse de bascule avant/arrière
            if was_grounded {
                if v.y > MAX_TAKEOFF_VY {
                    v.y = MAX_TAKEOFF_VY;
                }
                let wp = w.dot(pitch_axis);
                let clamped = wp.clamp(-MAX_TAKEOFF_PITCH_RATE, MAX_TAKEOFF_PITCH_RATE);
                w += pitch_axis * (clamped - wp);
            }
            // En vol : le tangage revient doucement à plat (seulement le tangage)
            let level = up.cross(Vec3::Y).dot(pitch_axis);
            torque += pitch_axis * (level * AIR_PITCH_LEVEL - w.dot(pitch_axis) * AIR_PITCH_DAMP);
        }
        was_grounded = grounded > 0;
        if grounded >= 2 && !stunned {
            // Aide au braquage : on amène la vitesse de rotation autour de
            // l'axe vertical de la voiture vers celle demandée par le volant
            let dir = if speed_now >= 0.0 { 1.0 } else { -1.0 };
            let ramp = (speed_now.abs() / 8.0).min(1.0);
            let boost = if handbrake { 1.6 } else { 1.0 };
            // (sur le camion, "ne pas tourner" veut dire tourner avec lui)
            let target = steer * STEER_RATE * ramp * dir * boost + platform_yaw_rate;
            torque += up * ((target - w.dot(up)) * YAW_ASSIST * INERTIA.y);
        }
        if grounded >= 3 {
            // Rappel vers l'horizontale + amortissement du roulis/tangage
            torque += up.cross(Vec3::Y) * UPRIGHT_K;
            let w_tilt = w - up * w.dot(up);
            torque -= w_tilt * UPRIGHT_DAMP;
        }

        // ── Caisse au contact du sol (toit, flancs, pare-chocs...) ──
        for (pk, pl) in body_points.into_iter().enumerate() {
            let r = rot * (pl - com_local);
            let pt = com + r;
            let (gh, mut gvel2, _) = ground_support_at_y(&ground, pt.x, pt.z, pt.y);
            let mut depth = gh - pt.y;
            // Point de la caisse dans un obstacle (camion) : on regarde PAR OÙ il
            // y est entré, au moment où il y entre (enfoncement encore minime) :
            // par le dessus, il est porté comme sur le sol ; par une paroi, il est
            // repoussé à plat vers l'extérieur. Ce choix est gardé tant que le
            // point reste dedans : une voiture qui retombe à cheval sur le bord
            // du plateau reste portée par la partie posée dessus, au lieu d'être
            // poussée de côté et de traverser le plateau.
            match obstacle_box_contact(&ground, pt) {
                None => modes[pk] = CONTACT_NONE,
                Some((odepth, push, below)) => {
                    if modes[pk] == CONTACT_NONE {
                        modes[pk] = if below < odepth && below < push.length() {
                            CONTACT_BELOW
                        } else if push.length() * 2.0 < odepth {
                            CONTACT_SIDE
                        } else {
                            CONTACT_TOP
                        };
                    }
                    if modes[pk] == CONTACT_BELOW {
                        // entré par-dessous (planche posée sur la voiture) : la
                        // planche se soulève (`update_truck_ramps`), seule la
                        // piste porte ce point
                        depth = ground.terrain.height(pt.x, pt.z) - pt.y;
                        gvel2 = Vec2::ZERO;
                    }
                    if modes[pk] == CONTACT_SIDE {
                        let pv = v + w.cross(r) - Vec3::new(gvel2.x, 0.0, gvel2.y);
                        let n = Vec3::new(push.x, 0.0, push.y).normalize_or_zero();
                        let f = n * (BODY_K * push.length() - BODY_C * pv.dot(n)).max(0.0);
                        force += f;
                        torque += r.cross(f);
                        continue;
                    }
                }
            }
            if depth <= 0.0 {
                continue;
            }
            body_contact = true;
            let gvy = if gvel2 != Vec2::ZERO { ground_vertical_velocity(&ground, pt.x, pt.z) } else { 0.0 };
            let vp = v + w.cross(r) - Vec3::new(gvel2.x, gvy, gvel2.y);
            body_impact = body_impact.max(-vp.y);
            let n = (BODY_K * depth - BODY_C * vp.y).max(0.0);
            let vt = Vec3::new(vp.x, 0.0, vp.z);
            let vt_len = vt.length();
            let ft = if vt_len > 1e-4 { -vt / vt_len * (BODY_MU * n).min(vt_len * 20.0) } else { Vec3::ZERO };
            let fb = Vec3::Y * n + ft;
            force += fb;
            torque += r.cross(fb);
        }

        // Flaque d'huile : on perd de la vitesse au-delà d'un seuil
        if in_oil && speed_now > OIL_MAX_SPEED {
            force -= flat_fwd * (speed_now - OIL_MAX_SPEED) * 3.0;
        }
        // Roquette : la voiture part en toupie
        if stunned {
            torque += up * 3.0;
        }

        // Intégration (vitesse puis position) ; l'inertie est donnée dans le
        // repère de la voiture, on y ramène donc le couple
        v += force * h;
        let tl = rot.inverse() * torque;
        let al = Vec3::new(tl.x / INERTIA.x, tl.y / INERTIA.y, tl.z / INERTIA.z);
        w += (rot * al) * h;
        // léger frein sur les rotations, mesurées par rapport au camion si on est dessus
        let w_base = Vec3::Y * platform_yaw_rate;
        w = w_base + (w - w_base) * (-ANG_DAMP * h).exp();
        com += v * h;
        rot = (Quat::from_scaled_axis(w * h) * rot).normalize();
    }

    car.contact_modes = modes;

    // ── Murs : on repousse la voiture dans la piste ──
    let r = Vec2::new(com.x, com.z).length();
    let (r_min, r_max) = (INNER_R + CAR_MARGIN, OUTER_R - CAR_MARGIN);
    if r < r_min || r > r_max {
        let radial = Vec2::new(com.x, com.z) / r.max(0.001);
        let vr = v.x * radial.x + v.z * radial.y;
        let into = if r > r_max { vr } else { -vr };
        car.impact(into);
        let toward_wall = if r > r_max { radial } else { -radial };
        trip(&mut w, rot, Vec3::new(toward_wall.x, 0.0, toward_wall.y), into);
        let k = r.clamp(r_min, r_max) / r;
        com.x *= k;
        com.z *= k;
        if into > 0.0 {
            // on annule la vitesse vers le mur (petit rebond), et frottement
            v.x -= radial.x * vr * 1.2;
            v.z -= radial.y * vr * 1.2;
        }
        let damp = (-2.0 * dt).exp();
        v.x *= damp;
        v.z *= damp;
    }

    // Vitesse du camion à un endroit donné (pour mesurer un choc avec lui)
    let truck_vel_at = |p: Vec2| -> Vec2 {
        ground.obstacles.first().map_or(Vec2::ZERO, |o| Vec2::new(-p.y, p.x) * o.angular_velocity)
    };

    // ── Parties solides des obstacles (cabine du camion) ──
    let mut pos_xz = Vec2::new(com.x, com.z);
    let before_xz = pos_xz;
    if resolve_obstacle_collisions(&ground, &mut pos_xz) {
        let n = (pos_xz - before_xz).normalize_or_zero(); // vers l'extérieur
        let rel = Vec2::new(v.x, v.z) - truck_vel_at(pos_xz);
        let vn = rel.dot(n);
        car.impact(-vn);
        trip(&mut w, rot, Vec3::new(-n.x, 0.0, -n.y), -vn);
        if vn < 0.0 {
            v.x -= n.x * vn;
            v.z -= n.y * vn;
        }
        com.x = pos_xz.x;
        com.z = pos_xz.y;
    }

    // ── Flancs du camion : on ne monte que par les rampes (on peut redescendre
    // par le côté). La voiture glisse le long du flanc comme le long d'un mur.
    let old_com = tf.translation + car.rot * com_local;
    let old_xz = Vec2::new(old_com.x, old_com.z);
    let mut pos_xz = Vec2::new(com.x, com.z);
    let bottom_y = com.y - com_y;
    if let Some(n) = block_side_entry(&ground, old_xz, &mut pos_xz, bottom_y) {
        com.x = pos_xz.x;
        com.z = pos_xz.y;
        let rel = Vec2::new(v.x, v.z) - truck_vel_at(pos_xz);
        car.impact(-rel.dot(n));
        let vn = v.x * n.x + v.z * n.y;
        if vn < 0.0 {
            v.x -= n.x * vn;
            v.z -= n.y * vn;
        }
    }

    // ── Collisions entre voitures ──
    // Chaque joueur gère SA voiture : il se fait repousser par les autres et
    // encaisse les dégâts du choc ; l'autre joueur fait de même de son côté.
    // Une voiture invulnérable traverse les autres (et inversement).
    if car.immune <= 0.0 {
        for (otf, ostatus, omotion) in &others {
            if ostatus.0 == STATUS_IMMUNE {
                continue;
            }
            let d = Vec2::new(com.x - otf.translation.x, com.z - otf.translation.z);
            let dist = d.length();
            if dist >= CAR_COLLIDE_DIST || dist < 1e-3 {
                continue;
            }
            let n = d / dist; // de l'autre voiture vers la nôtre
            com.x += n.x * (CAR_COLLIDE_DIST - dist);
            com.z += n.y * (CAR_COLLIDE_DIST - dist);
            let rel = Vec2::new(v.x, v.z) - omotion.vel;
            let vn = rel.dot(n);
            if vn < 0.0 {
                car.impact(-vn);
                trip(&mut w, rot, Vec3::new(-n.x, 0.0, -n.y), -vn);
                v.x -= n.x * vn;
                v.z -= n.y * vn;
                // un choc latéral fait aussi un peu tourner la voiture
                w.y += (n.x * vn) * 0.05;
            }
        }
    }

    // Retombée brutale sur la caisse (toit, flanc) : ça abîme aussi
    if body_impact > 0.0 {
        car.impact(body_impact);
    }

    // ── Résultats de la physique ──
    car.rot = rot;
    car.vel = v;
    car.ang_vel = w;
    let pos = com - rot * com_local;
    let car_fwd = rot * Vec3::NEG_Z;
    if car_fwd.x.abs() + car_fwd.z.abs() > 0.05 {
        car.yaw = (-car_fwd.x).atan2(-car_fwd.z);
    }
    let forward = Vec3::new(-car.yaw.sin(), 0.0, -car.yaw.cos());
    car.speed = v.dot(forward);
    // Les roues tournent selon la vitesse PAR RAPPORT AU SOL sous elles : sur
    // le camion qui roule, une voiture garée a la vitesse du camion mais ses
    // roues, elles, ne doivent pas tourner.
    let (_, ground_vel, _) = ground_support_at(&ground, pos.x, pos.z);
    spin_speed.0 = (v - Vec3::new(ground_vel.x, 0.0, ground_vel.y)).dot(forward);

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

    // Débattement de chaque roue, pour l'affichage (roue pendante en l'air)
    for k in 0..4 {
        car.wheel_offset[k] = if wheel_contact[k] {
            (wheel_x[k] - x_rest).clamp(WHEEL_TRAVEL_MIN, WHEEL_TRAVEL_MAX)
        } else {
            WHEEL_TRAVEL_MIN
        };
    }

    // En l'air / atterrissage / retourné
    let airborne = !wheel_contact.iter().any(|c| *c);
    let just_landed = !airborne && car.no_wheel_time > 0.25;
    if just_landed {
        car.snd_land = (-vy_before).max(car.snd_land);
    }
    if airborne {
        car.no_wheel_time += dt;
    } else {
        car.no_wheel_time = 0.0;
    }
    car.flipped = airborne && body_contact && car.no_wheel_time > FLIP_DELAY;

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
    let mark_rot = Quat::from_rotation_y(car.yaw);
    if just_landed && !rear_on_platform {
        spawn_skid_pair(&mut commands, &skid, &ground, pos, right, mark_rot);
        car.skid_timer = SKID_INTERVAL;
    }
    // Frein à main, ou frein normal appuyé alors qu'on roule encore vite en
    // avant ; ou pneus qui glissent franchement de côté (dérapage)
    let lateral_slip = (v.dot(right)).abs();
    let braking_hard = !airborne
        && !rear_on_platform
        && ((handbrake && car.speed.abs() > SKID_HANDBRAKE_SPEED)
            || (brake && car.speed > SKID_BRAKE_SPEED)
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

    tf.translation = pos;
    tf.rotation = rot;
    car_status.0 = car.status();
    net.my_state = make_state(&tf, car_status.0, model);
}

/// Choc violent (vitesse d'impact `speed` dans la direction `toward`, à plat) :
/// le bas de la voiture est arrêté net mais le haut continue sur sa lancée,
/// ce qui la fait basculer — d'où les tonneaux dans les gros accidents.
pub(crate) fn trip(w: &mut Vec3, rot: Quat, toward: Vec3, speed: f32) {
    if speed <= TRIP_SPEED {
        return;
    }
    let up = rot * Vec3::Y;
    let axis = up.cross(toward).normalize_or_zero();
    *w += axis * (speed - TRIP_SPEED) * 0.35;
}
