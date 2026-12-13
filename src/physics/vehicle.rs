//! Physique des voitures : corps rigide, roues, pneus, caisse, sauts, tonneaux.

use crate::*;

/// Ce que le conducteur (joueur, PNJ...) et l'état de jeu demandent à la
/// physique pour cette image
pub(crate) struct DriveInput {
    pub(crate) throttle: bool,
    pub(crate) brake: bool,
    pub(crate) handbrake: bool,
    /// -1 (droite) .. 1 (gauche)
    pub(crate) steer: f32,
    pub(crate) boosting: bool,
    /// Touché par une roquette : la voiture part en toupie
    pub(crate) stunned: bool,
    /// Hors service : moteur mort, la voiture roule sur son élan
    pub(crate) dead: bool,
    pub(crate) in_oil: bool,
    /// Faux pendant l'invulnérabilité : on traverse les autres voitures
    pub(crate) collide_with_cars: bool,
    /// Donut : frein à main + accélérateur + direction à basse vitesse. La
    /// voiture pivote autour de ses roues avant, l'arrière chasse.
    pub(crate) donut: bool,
}

/// Contre quoi a eu lieu un choc
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ImpactKind {
    /// Mur de la piste
    Wall,
    /// Camion (cabine, flanc)
    Truck,
    /// Autre voiture
    Car,
    /// Caisse qui retombe sur le sol (toit, flanc)
    Ground,
}

/// Flanc qui frotte contre un autre véhicule (camion ou voiture)
#[derive(Clone, Copy, Debug)]
pub(crate) struct Scrape {
    pub(crate) point: Vec3,
    /// Vitesse de glissement le long du flanc (m/s)
    pub(crate) speed: f32,
    /// Sens du glissement de NOTRE voiture par rapport à l'autre véhicule
    pub(crate) dir: Vec3,
    /// Vers l'extérieur de l'autre véhicule (vers nous)
    pub(crate) normal: Vec3,
}

/// Un choc subi pendant le pas de physique
#[derive(Clone, Copy, Debug)]
pub(crate) struct Impact {
    /// Vitesse d'impact (m/s)
    pub(crate) speed: f32,
    /// Point de contact approximatif
    pub(crate) point: Vec3,
    pub(crate) kind: ImpactKind,
}

/// Une autre voiture contre laquelle on peut se cogner
pub(crate) struct OtherCar {
    /// Origine de la voiture (au sol, sous son centre)
    pub(crate) pos: Vec3,
    pub(crate) rot: Quat,
    pub(crate) vel: Vec2,
    pub(crate) model: u8,
}

/// Plus fort contact de chaque sorte pendant l'image (pour les dégâts, les
/// sons, les étincelles)
#[derive(Default)]
struct HitLog {
    /// [mur, camion, voiture] : (vitesse d'approche, point, normale)
    best: [(f32, Vec3, Vec3); 3],
    scrape: Option<(f32, Vec3, Vec3, Vec3)>,
}

impl HitLog {
    fn note(&mut self, kind: ImpactKind, speed: f32, p: Vec3, n: Vec3, slide: Vec3, our_fwd: Vec3) {
        let i = match kind {
            ImpactKind::Wall => 0,
            ImpactKind::Truck => 1,
            ImpactKind::Car => 2,
            ImpactKind::Ground => return,
        };
        if speed > self.best[i].0 {
            self.best[i] = (speed, p, n);
        }
        // Frottement flanc contre flanc (camion ou voiture) : contact à peu
        // près horizontal, par le côté de notre voiture, en glissant assez vite
        if kind != ImpactKind::Wall && n.y.abs() < 0.5 && n.dot(our_fwd).abs() < 0.6 {
            let flat = Vec3::new(slide.x, 0.0, slide.z);
            let speed = flat.length();
            if speed >= SCRAPE_SPARK_SPEED && self.scrape.map_or(true, |s| speed > s.0) {
                self.scrape = Some((speed, p, flat / speed, Vec3::new(n.x, 0.0, n.z).normalize_or_zero()));
            }
        }
    }
}

/// Ce qui s'est passé pendant le pas de physique (pour les dégâts, les sons,
/// les traces de pneus...)
pub(crate) struct StepReport {
    /// Chocs subis, dans l'ordre où ils sont arrivés
    pub(crate) impacts: Vec<Impact>,
    /// Frottements flanc contre flanc en cours
    pub(crate) scrapes: Vec<Scrape>,
    pub(crate) wheel_contact: [bool; 4],
    /// Roues posées sur un sol qui bouge (le camion)
    pub(crate) wheel_on_platform: [bool; 4],
    pub(crate) body_contact: bool,
    pub(crate) airborne: bool,
    pub(crate) just_landed: bool,
    /// Vitesse de chute au moment de l'atterrissage
    pub(crate) landing_speed: f32,
    /// Vitesse du sol sous la voiture (le camion, ou zéro sur la piste)
    pub(crate) ground_vel: Vec2,
    /// Vitesse d'avancement par rapport au sol (pour faire tourner les roues)
    pub(crate) spin_speed: f32,
}

/// Fait avancer UN véhicule d'une image : roues, pneus, caisse, sauts,
/// tonneaux, murs, camion, autres voitures. Ne connaît ni le clavier, ni les
/// règles du jeu : n'importe quel véhicule (joueur, PNJ...) passe par ici.
pub(crate) fn step_vehicle(
    tf: &mut Transform,
    body: &mut VehicleBody,
    steer_angle: &mut f32,
    dims: &CarDims,
    input: &DriveInput,
    ground: &Ground,
    others: &[OtherCar],
    dt: f32,
) -> StepReport {
    let DriveInput { throttle, brake, handbrake, boosting, stunned, dead, in_oil, donut, .. } = *input;
    let mut impacts = Vec::new();
    let mut scrapes = Vec::new();

    // Braquage des roues avant : moins fort à haute vitesse (comme un vrai
    // volant qu'on tourne moins vite), lissé dans le temps.
    let steer = if stunned { 0.0 } else { input.steer };
    let max_steer = STEER_VIS_MAX / (1.0 + body.speed.abs() / 18.0);
    *steer_angle += (steer * max_steer - *steer_angle) * (1.0 - (-10.0 * dt).exp());
    let steer_a = *steer_angle;

    // ───────────── Physique 3D : corps rigide ─────────────
    let com_y = dims.com_y;
    let wheel_r = dims.wheel_r;
    let body_points = dims.body_points();
    let mut modes = body.contact_modes;
    let com_local = Vec3::new(0.0, com_y, 0.0);
    let mut rot = body.rot;
    let mut com = tf.translation + rot * com_local;
    let mut v = body.vel;
    let mut w = body.ang_vel;
    let x_rest = GRAVITY / (4.0 * WHEEL_K); // compression au repos de chaque ressort
    let h = dt / PHYS_SUBSTEPS as f32;
    let mut wheel_contact = [false; 4];
    let mut wheel_on_platform = [false; 4];
    let mut wheel_x = [0.0_f32; 4];
    let mut body_contact = false;
    let mut body_impact = 0.0_f32;
    let mut was_grounded = body.no_wheel_time == 0.0;
    let vy_before = body.vel.y; // pour le son d'atterrissage

    // Boîtes de collision : les nôtres (dans le repère de la voiture), celles
    // du camion et celles des autres voitures (dans le monde, pour l'image)
    let car_boxes = dims.collision_boxes();
    let truck_boxes: Vec<(Obb, usize)> = ground
        .obstacles
        .iter()
        .enumerate()
        .flat_map(|(i, obs)| obs.segments.iter().map(move |seg| (segment_box(obs, seg), i)))
        .collect();
    let other_boxes: Vec<(Obb, Vec3)> = if input.collide_with_cars {
        others
            .iter()
            .flat_map(|o| {
                let vel = Vec3::new(o.vel.x, 0.0, o.vel.y);
                car_dims(o.model).collision_boxes().map(move |(c, half, _)| (Obb::from_local(o.pos, o.rot, c, half), vel))
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut hits = HitLog::default();

    for _ in 0..PHYS_SUBSTEPS {
        let mut force = Vec3::new(0.0, -GRAVITY, 0.0);
        let mut torque = Vec3::ZERO;
        let up = rot * Vec3::Y;
        let car_fwd = rot * Vec3::NEG_Z;
        let flat_fwd = Vec3::new(car_fwd.x, 0.0, car_fwd.z).normalize_or_zero();
        // Si la voiture est sur le camion, tout se mesure par rapport à lui :
        // sa vitesse, et sa rotation (il tourne en rond, son cap change sans cesse)
        let (_, pv2, pw) = ground_support_at(ground, com.x, com.z);
        let platform_v = Vec3::new(pv2.x, 0.0, pv2.y);
        let platform_yaw_rate = -pw; // cap du camion = PI - angle : il diminue
        let speed_now = (v - platform_v).dot(flat_fwd);
        wheel_contact = [false; 4];
        wheel_on_platform = [false; 4];

        // ── Roues : ressort de suspension + adhérence des pneus ──
        for (k, (wx, wz)) in dims.wheels.into_iter().enumerate() {
            let r = rot * Vec3::new(wx, wheel_r - com_y, wz);
            let center = com + r;
            // La roue est un cercle, pas un point : on regarde le sol un peu
            // devant et derrière elle, et on garde la hauteur où le cercle
            // touche en premier. Elle monte ainsi en douceur sur une marche
            // (bout de rampe, bord du plateau) au lieu de la heurter.
            let (mut gh, mut gvel2) = {
                let mut best = (f32::MIN, Vec2::ZERO);
                for f in [-0.7_f32, -0.35, 0.0, 0.35, 0.7] {
                    let d = f * wheel_r;
                    let q = center + flat_fwd * d;
                    let (h, vel, _) = ground_support_at_y(ground, q.x, q.z, center.y - wheel_r);
                    let lift = wheel_r - (wheel_r * wheel_r - d * d).sqrt();
                    if h - lift > best.0 {
                        best = (h - lift, vel);
                    }
                }
                best
            };
            let mut x = wheel_r + x_rest - (center.y - gh);
            wheel_x[k] = x;
            // Pas de contact : roue en l'air, voiture couchée/retournée, ou
            // sol beaucoup trop haut d'un coup (c'est un mur, pas une pente)
            // Sur un obstacle (camion) : si la roue est entrée dans sa paroi plus
            // qu'elle n'est posée dessus, on l'en ressort par le côté au lieu de
            // la porter. (Sur la piste, jamais : le relief n'a pas de paroi, la
            // roue est toujours portée, même très enfoncée à haute vitesse.)
            let mi = BODY_POINT_COUNT + k;
            match obstacle_box_contact(ground, center - Vec3::Y * wheel_r) {
                None => modes[mi] = CONTACT_NONE,
                Some((depth, push, below)) => {
                    if modes[mi] == CONTACT_NONE {
                        // elle vient d'y entrer : par le dessus ou par une paroi ?
                        // (jamais "par-dessous" pour une roue : au bout d'une
                        // rampe, elle doit monter dessus, pas passer sous)
                        let _ = below;
                        // une petite marche se franchit, une haute est un mur
                        modes[mi] = if depth > WHEEL_STEP * wheel_r && push.length() * 2.0 < depth {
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
            let gvy = if gvel2 != Vec2::ZERO { ground_vertical_velocity(ground, center.x, center.z) } else { 0.0 };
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
            if donut && !is_front {
                mu_lat *= DONUT_REAR_GRIP; // l'arrière chasse
            } else if handbrake && !is_front {
                mu_lat *= HANDBRAKE_REAR_GRIP;
            }
            if stunned {
                mu_lat *= 0.4;
            }
            let f_lat = (-v_lat * TIRE_LAT_STIFF).clamp(-mu_lat * n_force, mu_lat * n_force);

            // Moteur / freins (4 roues motrices)
            let f_long = if donut {
                // roues avant libres (elles roulent autour du pivot, leur
                // adhérence latérale tient l'avant en place), roues arrière
                // qui patinent sur place
                if is_front {
                    -(DRAG / 4.0).min(v_long.abs() * 10.0) * v_long.signum()
                } else {
                    0.0
                }
            } else if boosting {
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
            let target = if donut {
                steer * DONUT_YAW_RATE + platform_yaw_rate
            } else {
                steer * STEER_RATE * ramp * dir * boost + platform_yaw_rate
            };
            let gain = if donut { YAW_ASSIST * DONUT_YAW_GAIN } else { YAW_ASSIST };
            torque += up * ((target - w.dot(up)) * gain * INERTIA.y);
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
            // (le sol seulement : le camion est géré en boîtes, plus bas)
            let _ = pk;
            let gh = ground.terrain.height(pt.x, pt.z);
            let gvel2 = Vec2::ZERO;
            let depth = gh - pt.y;
            if depth <= 0.0 {
                continue;
            }
            body_contact = true;
            let vp = v + w.cross(r) - Vec3::new(gvel2.x, 0.0, gvel2.y);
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

        // ── Collisions en boîtes : rien ne passe à travers le camion (plateau,
        // cabine, planches), les autres voitures ni les murs ──
        {
            let our_fwd = flat_fwd;
            let mut cb = ContactBody { com: &mut com, v: &mut v, w: &mut w, rot };
            for &(c, half, is_wheel) in &car_boxes {
                // Camion
                for (other, oi) in &truck_boxes {
                    let mine = Obb::from_local(*cb.com, rot, c - com_local, half);
                    let Some((n, depth)) = obb_overlap(&mine, other) else { continue };
                    let p = contact_point(&mine, other, n);
                    if is_wheel {
                        // une roue posée dessus, ou contre une marche assez
                        // basse pour la franchir : c'est la suspension qui la porte
                        let wheel_bottom = mine.center.y - half.y;
                        if n.y > 0.6 || p.y < wheel_bottom + WHEEL_STEP * wheel_r {
                            continue;
                        }
                    } else {
                        body_contact = true;
                    }
                    let obs = &ground.obstacles[*oi];
                    // bas de caisse qui frôle le dessus d'une rampe ou du plateau
                    let glide = n.y > 0.8;
                    let (hit, slide) = cb.resolve(p, n, depth, obstacle_velocity_at(obs, p), 1.0, glide);
                    hits.note(ImpactKind::Truck, hit, p, n, slide, our_fwd);
                }
                // Autres voitures (chacune résout sa moitié du contact)
                for (other, ovel) in &other_boxes {
                    let mine = Obb::from_local(*cb.com, rot, c - com_local, half);
                    let Some((n, depth)) = obb_overlap(&mine, other) else { continue };
                    let p = contact_point(&mine, other, n);
                    let (hit, slide) = cb.resolve(p, n, depth, *ovel, 0.5, false);
                    hits.note(ImpactKind::Car, hit, p, n, slide, our_fwd);
                }
                // Murs de bordure : aucun coin ne passe au-delà
                let mine = Obb::from_local(*cb.com, rot, c - com_local, half);
                let mut outer: Option<(f32, Vec3)> = None;
                let mut inner: Option<(f32, Vec3)> = None;
                for vtx in mine.vertices() {
                    let rr = Vec2::new(vtx.x, vtx.z).length();
                    if rr > WALL_OUTER && outer.map_or(true, |o| rr - WALL_OUTER > o.0) {
                        outer = Some((rr - WALL_OUTER, vtx));
                    }
                    if rr < WALL_INNER && inner.map_or(true, |o| WALL_INNER - rr > o.0) {
                        inner = Some((WALL_INNER - rr, vtx));
                    }
                }
                for (side, found) in [(-1.0_f32, outer), (1.0, inner)] {
                    let Some((depth, vtx)) = found else { continue };
                    let radial = Vec3::new(vtx.x, 0.0, vtx.z).normalize_or_zero();
                    let n = radial * side; // vers l'intérieur de la piste
                    let (hit, slide) = cb.resolve(vtx, n, depth, Vec3::ZERO, 1.0, false);
                    hits.note(ImpactKind::Wall, hit, vtx, n, slide, our_fwd);
                }
            }
        }

        com += v * h;
        rot = (Quat::from_scaled_axis(w * h) * rot).normalize();
    }


    body.contact_modes = modes;

    // ── Filet de sécurité : le centre de la voiture reste dans la piste ──
    let r = Vec2::new(com.x, com.z).length();
    let (r_min, r_max) = (INNER_R + 0.3, OUTER_R - 0.3);
    if r < r_min || r > r_max {
        let k = r.clamp(r_min, r_max) / r.max(0.001);
        com.x *= k;
        com.z *= k;
    }

    // ── Chocs de l'image (le plus fort de chaque sorte) : dégâts, sons,
    // étincelles ; et les gros chocs font basculer la voiture (tonneaux) ──
    for (kind, (speed, point, n)) in [ImpactKind::Wall, ImpactKind::Truck, ImpactKind::Car].into_iter().zip(hits.best) {
        if speed <= 0.0 {
            continue;
        }
        impacts.push(Impact { speed, point, kind });
        let toward = Vec3::new(-n.x, 0.0, -n.z).normalize_or_zero();
        trip(&mut w, rot, toward, speed);
    }
    if let Some((speed, point, dir, normal)) = hits.scrape {
        scrapes.push(Scrape { point, speed, dir, normal });
    }

    // Retombée brutale sur la caisse (toit, flanc) : ça abîme aussi
    if body_impact > 0.0 {
        impacts.push(Impact { speed: body_impact, point: com, kind: ImpactKind::Ground });
    }

    // ── Résultats de la physique ──
    body.rot = rot;
    body.vel = v;
    body.ang_vel = w;
    let pos = com - rot * com_local;
    let car_fwd = rot * Vec3::NEG_Z;
    if car_fwd.x.abs() + car_fwd.z.abs() > 0.05 {
        body.yaw = (-car_fwd.x).atan2(-car_fwd.z);
    }
    let forward = body.forward();
    body.speed = v.dot(forward);
    // Les roues tournent selon la vitesse PAR RAPPORT AU SOL sous elles : sur
    // le camion qui roule, une voiture garée a la vitesse du camion mais ses
    // roues, elles, ne doivent pas tourner.
    let (_, ground_vel, _) = ground_support_at(ground, pos.x, pos.z);
    let spin_speed = (v - Vec3::new(ground_vel.x, 0.0, ground_vel.y)).dot(forward);

    // Débattement de chaque roue, pour l'affichage (roue pendante en l'air)
    for k in 0..4 {
        body.wheel_offset[k] = if wheel_contact[k] {
            (wheel_x[k] - x_rest).clamp(WHEEL_TRAVEL_MIN, WHEEL_TRAVEL_MAX)
        } else {
            WHEEL_TRAVEL_MIN
        };
    }

    // En l'air / atterrissage / retourné
    let airborne = !wheel_contact.iter().any(|c| *c);
    let just_landed = !airborne && body.no_wheel_time > 0.25;
    if airborne {
        body.no_wheel_time += dt;
    } else {
        body.no_wheel_time = 0.0;
    }
    body.flipped = airborne && body_contact && body.no_wheel_time > FLIP_DELAY;

    tf.translation = pos;
    tf.rotation = rot;
    StepReport {
        impacts,
        scrapes,
        wheel_contact,
        wheel_on_platform,
        body_contact,
        airborne,
        just_landed,
        landing_speed: -vy_before,
        ground_vel,
        spin_speed,
    }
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
