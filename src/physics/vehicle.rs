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
    /// Petit boost de sortie de donut : les roues arrière patinent
    pub(crate) kick: bool,
    /// Touché par une roquette : la voiture part en toupie
    pub(crate) stunned: bool,
    /// Hors service : moteur mort, la voiture roule sur son élan
    pub(crate) dead: bool,
    pub(crate) in_oil: bool,
    /// Effet de l'huile après être passé dessus (1 en sortant de la flaque,
    /// puis il s'estompe) : moins d'adhérence, vitesse bridée...
    /// (l'arrière qui chasse de gauche à droite : voir `drive_one`)
    pub(crate) oil: f32,
    /// Huile collante : 1 dedans, puis moins à mesure qu'elle se décolle.
    /// Freine sans faire glisser
    pub(crate) glue: f32,
    /// Faux pendant l'invulnérabilité : on traverse les autres voitures
    pub(crate) collide_with_cars: bool,
    /// Donut : frein à main + accélérateur + direction à basse vitesse. La
    /// voiture pivote autour de ses roues avant, l'arrière chasse.
    pub(crate) donut: bool,
    /// Usure (0 = neuve, 1 = à bout) : moins de puissance, de vitesse et
    /// d'adhérence
    pub(crate) wear: f32,
    /// Direction faussée par les chocs : la voiture tire d'un côté
    pub(crate) pull: f32,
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
    /// Caisse qui retombe sur le sol (toit, flanc) : tonneau, retournement
    Ground,
    /// Atterrissage brutal à l'endroit (fin de saut) : pas de dégâts, la
    /// voiture ralentit un peu
    Landing,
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
    /// Direction du choc, vers la voiture (de l'obstacle vers elle)
    pub(crate) normal: Vec3,
    pub(crate) kind: ImpactKind,
}

/// Une autre voiture contre laquelle on peut se cogner
#[derive(Clone, Copy)]
pub(crate) struct OtherCar {
    /// Origine de la voiture (au sol, sous son centre)
    pub(crate) pos: Vec3,
    pub(crate) rot: Quat,
    pub(crate) vel: Vec2,
    pub(crate) model: u8,
    /// Sous booster : un choc avec elle projette (voir `drive_one`)
    pub(crate) boosting: bool,
    /// Voiture simulée ici (joueur ou PNJ) ; aucune pour un joueur distant
    pub(crate) entity: Option<Entity>,
    /// Numéro de la voiture (joueur, PNJ) : qui a touché qui
    pub(crate) key: u8,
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
            ImpactKind::Ground | ImpactKind::Landing => return,
        };
        if speed > self.best[i].0 {
            self.best[i] = (speed, p, n);
        }
        // Frottement flanc contre flanc (camion ou voiture) : contact à peu
        // près horizontal, par le côté de notre voiture, en glissant assez vite
        if kind != ImpactKind::Wall && n.y.abs() < 0.5 && n.dot(our_fwd).abs() < 0.6 {
            let flat = Vec3::new(slide.x, 0.0, slide.z);
            let speed = flat.length();
            if speed >= SCRAPE_SPARK_SPEED.get() && self.scrape.map_or(true, |s| speed > s.0) {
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
    let lay = layout();
    let DriveInput { throttle, brake, handbrake, boosting, stunned, dead, in_oil, donut, .. } = *input;
    let mut impacts = Vec::new();
    let mut scrapes = Vec::new();

    // Braquage des roues avant : moins fort à haute vitesse (comme un vrai
    // volant qu'on tourne moins vite), lissé dans le temps.
    let steer = if stunned { 0.0 } else { (input.steer + input.pull).clamp(-1.0, 1.0) };
    let wear = input.wear.clamp(0.0, 1.0);
    let accel = ACCEL.get() * (1.0 - WEAR_ACCEL_LOSS.get() * wear);
    let max_speed = MAX_SPEED.get() * (1.0 - WEAR_SPEED_LOSS.get() * wear);
    // un vrai moteur pousse moins fort à mesure qu'on va vite
    let accel = accel * (1.0 - ENGINE_FADE.get() * (body.speed.abs() / max_speed.max(1.0)).min(1.0));
    let max_steer = STEER_VIS_MAX.get() / (1.0 + body.speed.abs() / 18.0);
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
    let x_rest = GRAVITY.get() / (4.0 * WHEEL_K.get()); // compression au repos de chaque ressort
    let h = dt / PHYS_SUBSTEPS.get() as f32;
    let mut wheel_contact = [false; 4];
    let mut wheel_on_platform = [false; 4];
    let mut wheel_x = [0.0_f32; 4];
    let mut body_contact = false;
    let mut body_impact = 0.0_f32;
    let mut body_impact_point = Vec3::ZERO;
    let mut was_grounded = body.no_wheel_time == 0.0;
    let vy_before = body.vel.y; // pour le son d'atterrissage

    // Boîtes de collision : les nôtres (dans le repère de la voiture), celles
    // du camion et celles des autres voitures (dans le monde, pour l'image)
    let car_boxes = dims.collision_boxes();
    // (ce qui est trop loin pour être touché pendant cette image est écarté
    // tout de suite : avec des dizaines de voitures, presque tout)
    let span = |boxes: &[(Vec3, Vec3, bool)]| boxes.iter().map(|(c, half, _)| c.length() + half.length()).fold(0.0_f32, f32::max);
    let here = tf.translation;
    let reach = span(&car_boxes) + (body.vel.length() + 40.0) * dt + 1.0;
    let truck_boxes: Vec<(Obb, usize, bool)> = ground
        .obstacles
        .iter()
        .enumerate()
        .flat_map(|(i, obs)| obs.segments.iter().filter(|s| s.solid).map(move |seg| (segment_box(obs, seg), i, seg.inside)))
        .filter(|(b, ..)| b.center.distance(here) < b.half.length() + reach)
        .collect();
    let other_boxes: Vec<(Obb, Vec3)> = if input.collide_with_cars {
        others
            .iter()
            .filter(|o| o.pos.distance(here) < reach + 12.0)
            .map(|o| (o, car_dims(o.model).collision_boxes()))
            .filter(|(o, boxes)| o.pos.distance(here) < reach + span(boxes))
            .flat_map(|(o, boxes)| {
                let vel = Vec3::new(o.vel.x, 0.0, o.vel.y);
                boxes.map(move |(c, half, _)| (Obb::from_local(o.pos, o.rot, c, half), vel))
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut hits = HitLog::default();
    // La voiture était portée par le camion (une roue sur le plateau ou une
    // rampe) : elle le reste tant qu'elle est au-dessus de son emprise
    let mut carried = body.on_truck;

    // Ressorts qui s'écrasent à l'accélération et au freinage : leur longueur
    // au repos change, pas la force qu'ils portent (adhérence inchangée, et
    // aucune roue ne décolle de ce fait)
    let lean = body.lean.0;
    let rest = dims.wheels.map(|(_, wz)| if wz < 0.0 { x_rest + lean } else { x_rest - lean });
    let nose_up = 2.0 * lean / (dims.wheels[2].1 - dims.wheels[0].1).max(0.5);
    // (à plat près du camion : le nez levé ferait rater ses rampes)
    let near_truck = carried || ground.obstacles.iter().any(|o| o.carrier && near_footprint(o, com, SUSP_TRUCK.get()));
    let mut pushed = 0.0_f32; // ce que les pneus poussent vers l'avant (m/s²)
    // (compression de chaque ressort, telle que l'image d'avant l'a laissée)
    for k in 0..4 {
        wheel_x[k] = body.wheel_offset[k] + rest[k];
    }

    for _ in 0..PHYS_SUBSTEPS.get() {
        let mut force = Vec3::new(0.0, -GRAVITY.get(), 0.0);
        let mut torque = Vec3::ZERO;
        let up = rot * Vec3::Y;
        let car_fwd = rot * Vec3::NEG_Z;
        let flat_fwd = Vec3::new(car_fwd.x, 0.0, car_fwd.z).normalize_or_zero();
        // Si la voiture est sur le camion, tout se mesure par rapport à lui :
        // sa vitesse, et sa rotation (il tourne en rond, son cap change sans cesse)
        // Même quand son centre passe au-dessus du vide (entre les deux
        // rampes, en descendant à reculons), une voiture encore portée par le
        // camion se mesure par rapport à lui : sinon, le camion roulant plus
        // vite qu'elle ne recule, « marche arrière » devenait « freiner » et
        // elle restait coincée au bord du plateau.
        let (_, mut pv2, mut pw) = ground_support_at(ground, com.x, com.z);
        if carried && pv2 == Vec2::ZERO {
            if let Some(obs) = ground.obstacles.iter().find(|o| o.carrier && over_footprint(o, com)) {
                pv2 = obs.velocity_at(com.x, com.z);
                pw = obs.angular_velocity;
            }
        }
        let platform_v = Vec3::new(pv2.x, 0.0, pv2.y);
        let platform_yaw_rate = -pw; // cap du camion = PI - angle : il diminue
        let speed_now = (v - platform_v).dot(flat_fwd);
        // Roues au sol : quand l'essieu qui s'allège (l'avant à l'accélération,
        // l'arrière au freinage) ne porte presque plus rien, la poussée des
        // pneus cesse peu à peu de faire basculer la voiture
        let hold = |a: usize, b: usize| {
            let kept = SUSP_HOLD.get();
            if kept <= 0.0 || donut || handbrake || near_truck { return 0.0 }
            (1.0 - (wheel_x[a] + wheel_x[b]) / (2.0 * x_rest) / kept).clamp(0.0, 1.0)
        };
        let (hold_front, hold_rear) = (hold(0, 1), hold(2, 3));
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
            let (mut gh, mut gvel2, mut on_obstacle) = {
                let mut best = (f32::MIN, Vec2::ZERO, false);
                for f in [-0.7_f32, -0.35, 0.0, 0.35, 0.7] {
                    let d = f * wheel_r;
                    let q = center + flat_fwd * d;
                    let (h, vel, obs) = ground_support_at_y(ground, q.x, q.z, center.y - wheel_r);
                    let lift = wheel_r - (wheel_r * wheel_r - d * d).sqrt();
                    if h - lift > best.0 {
                        best = (h - lift, vel, obs);
                    }
                }
                best
            };
            let mut x = wheel_r + rest[k] - (center.y - gh);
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
                        modes[mi] = if depth > WHEEL_STEP.get() * wheel_r && push.length() * 2.0 < depth {
                            CONTACT_SIDE
                        } else {
                            CONTACT_TOP
                        };
                    }
                    if modes[mi] == CONTACT_BELOW {
                        // sous une planche : seule la piste porte la roue
                        gh = ground.terrain.height(center.x, center.z);
                        gvel2 = Vec2::ZERO;
                        on_obstacle = false;
                        x = wheel_r + rest[k] - (center.y - gh);
                        wheel_x[k] = x;
                    }
                    if modes[mi] == CONTACT_SIDE {
                        let pv = v + w.cross(r);
                        let n = Vec3::new(push.x, 0.0, push.y).normalize_or_zero();
                        let f = n * (BODY_K.get() * push.length() - BODY_C.get() * pv.dot(n)).max(0.0);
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
            // (le sol sous cette roue est le camion, qu'il roule ou soit figé)
            wheel_on_platform[k] = on_obstacle;
            let contact = Vec3::new(center.x, gh, center.z);
            let rc = contact - com;
            // Vitesse du point de contact par rapport au sol (qui peut bouger : le camion)
            // Sur la pente d'un décor fixe, le sol « monte » sous la roue à mesure
            // qu'on avance : sans en tenir compte, l'amortisseur prend la montée
            // pour un rebond et la voiture s'enfonce dans la planche.
            let gvy = if on_obstacle {
                ground_vertical_velocity(ground, center.x, center.z)
            } else {
                fixed_slope_at(ground, center).dot(v.xz())
            };
            let vp = v + w.cross(rc) - Vec3::new(gvel2.x, gvy, gvel2.y);

            let mut n_force = WHEEL_K.get() * x - WHEEL_C.get() * vp.y;
            if x > WHEEL_BUMP_STOP.get() {
                n_force += WHEEL_K.get() * 12.0 * (x - WHEEL_BUMP_STOP.get());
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
            // (jamais négative : avec « adhérence selon la vitesse » négative,
            // à haute vitesse le calcul passerait sous zéro)
            let mut mu_lat = ((MU_LAT_BASE.get() + MU_LAT_PER_SPEED.get() * speed_now.abs()) * (1.0 - WEAR_GRIP_LOSS.get() * wear)).max(0.0);
            let mut mu_long = MU_LONG.get();
            let oily = input.oil.max(if in_oil { 1.0 } else { 0.0 });
            if oily > 0.0 {
                mu_lat *= 1.0 - 0.7 * oily;
                mu_long *= 1.0 - 0.7 * oily;
            }
            if donut && !is_front {
                mu_lat *= DONUT_REAR_GRIP.get(); // l'arrière chasse
            } else if handbrake && !is_front {
                mu_lat *= HANDBRAKE_REAR_GRIP.get();
            }
            if stunned {
                mu_lat *= 0.4;
            }
            // Moteur / freins (4 roues motrices)
            let f_long = if donut {
                // roues avant libres (elles roulent autour du pivot, leur
                // adhérence latérale tient l'avant en place), roues arrière
                // qui patinent sur place
                if is_front {
                    -(DRAG.get() / 4.0).min(v_long.abs() * 10.0) * v_long.signum()
                } else {
                    0.0
                }
            } else if boosting {
                BOOST_ACCEL.get() / 4.0 * ((BOOST_SPEED.get() - v_long) / 3.0).clamp(0.0, 1.0)
            } else if input.kick && throttle {
                let a = accel + (BOOST_ACCEL.get() - accel) * DONUT_EXIT_POWER.get();
                let top = max_speed + (BOOST_SPEED.get() - max_speed) * DONUT_EXIT_POWER.get();
                a / 4.0 * ((top - v_long) / 3.0).clamp(0.0, 1.0)
            } else if handbrake && !is_front && throttle && DRIFT_PUSH.get() > 0.0 {
                // dérapage à la puissance : les roues arrière patinent et poussent
                accel / 2.0 * DRIFT_PUSH.get() * ((max_speed - v_long) / 3.0).clamp(0.0, 1.0)
            } else if handbrake && !is_front {
                -v_long * 30.0 // roues arrière bloquées
            } else if throttle {
                accel / 4.0 * ((max_speed - v_long) / 3.0).clamp(0.0, 1.0)
            } else if brake && speed_now > 1.0 {
                -(BRAKE.get() / 4.0).min(v_long.abs() * 20.0) * v_long.signum()
            } else if brake {
                // marche arrière, limitée à 30 % de la vitesse max
                -ACCEL.get() / 4.0 * 0.6 * ((MAX_SPEED.get() * 0.3 + v_long) / 2.0).clamp(0.0, 1.0)
            } else {
                // roue libre (moteur mort : ça freine nettement plus)
                let drag = (if dead { DRAG.get() * 2.5 } else { DRAG.get() }) / 4.0;
                -drag.min(v_long.abs() * 10.0) * v_long.signum()
            };
            // sortie de donut : les roues arrière patinent sur place
            let mu_long = if input.kick && !is_front { mu_long * DONUT_EXIT_GRIP.get() } else { mu_long };
            let f_long = f_long.clamp(-(mu_long * n_force).max(0.0), (mu_long * n_force).max(0.0));
            pushed += f_long * f.dot(flat_fwd);
            // Un pneu n'a qu'une réserve d'adhérence : ce qui sert à freiner ou
            // à accélérer manque pour tourner
            let used = f_long.abs() / (mu_long * n_force).max(1e-4);
            let lat_max = (mu_lat * n_force).max(0.0) * (1.0 - TIRE_SHARE.get() * used * used).max(0.0).sqrt();
            let f_lat = (-v_lat * TIRE_LAT_STIFF.get()).clamp(-lat_max, lat_max);

            let fw = Vec3::Y * n_force + f * f_long;
            force += fw;
            torque += rc.cross(fw);
            // (poussée appliquée plus haut, jusqu'au centre de gravité)
            let held = if f_long > 0.0 { hold_front } else { hold_rear };
            torque += (up * (com_y * held)).cross(f * f_long);
            // force latérale appliquée plus haut (voir LAT_FORCE_RAISE)
            let fl = side * f_lat;
            force += fl;
            torque += (rc + up * (com_y * LAT_FORCE_RAISE.get())).cross(fl);
        }

        let grounded = wheel_contact.iter().filter(|c| **c).count();
        if grounded >= 2 {
            force -= up * (DOWNFORCE.get() * speed_now * speed_now);
        }
        if grounded == 0 {
            force.y -= AIR_EXTRA_GRAVITY.get();
            let pitch_axis = rot * Vec3::X;
            // Décollage : on bride la vitesse verticale vers le haut, et la
            // vitesse de bascule avant/arrière
            if was_grounded {
                // (sauf une voiture projetée par un choc au boost)
                if v.y > MAX_TAKEOFF_VY.get() && body.launched <= 0.0 {
                    v.y = MAX_TAKEOFF_VY.get();
                }
                let wp = w.dot(pitch_axis);
                let clamped = wp.clamp(-MAX_TAKEOFF_PITCH_RATE.get(), MAX_TAKEOFF_PITCH_RATE.get());
                w += pitch_axis * (clamped - wp);
            }
            // En vol : le tangage revient doucement à plat (seulement le tangage)
            let level = up.cross(Vec3::Y).dot(pitch_axis);
            torque += pitch_axis * (level * AIR_PITCH_LEVEL.get() - w.dot(pitch_axis) * AIR_PITCH_DAMP.get());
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
                steer * DONUT_YAW_RATE.get() + platform_yaw_rate
            } else {
                steer * STEER_RATE.get() * ramp * dir * boost + platform_yaw_rate
            };
            let gain = YAW_ASSIST.get() * if donut { DONUT_YAW_GAIN.get() } else if handbrake { DRIFT_CONTROL.get() } else { 1.0 };
            torque += up * ((target - w.dot(up)) * gain * INERTIA.v3().y);
        }
        if grounded >= 3 {
            // Rappel vers l'horizontale + amortissement du roulis/tangage
            // (à plat, au basculement de l'accélération ou du freinage près)
            let level = Quat::from_axis_angle(rot * Vec3::X, nose_up) * Vec3::Y;
            torque += up.cross(level) * UPRIGHT_K.get();
            let w_tilt = w - up * w.dot(up);
            torque -= w_tilt * UPRIGHT_DAMP.get();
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
            if -vp.y > body_impact {
                body_impact = -vp.y;
                body_impact_point = pt;
            }
            let n = (BODY_K.get() * depth - BODY_C.get() * vp.y).max(0.0);
            let vt = Vec3::new(vp.x, 0.0, vp.z);
            let vt_len = vt.length();
            let ft = if vt_len > 1e-4 { -vt / vt_len * (BODY_MU.get() * n).min(vt_len * 20.0) } else { Vec3::ZERO };
            let fb = Vec3::Y * n + ft;
            force += fb;
            torque += r.cross(fb);
        }

        // Flaque d'huile : on perd de la vitesse au-delà d'un seuil
        // (après être passé dessus, la vitesse permise remonte peu à peu)
        let oily = input.oil.max(if in_oil { 1.0 } else { 0.0 });
        let oil_cap = OIL_MAX_SPEED.get() + (max_speed - OIL_MAX_SPEED.get()).max(0.0) * (1.0 - oily);
        if oily > 0.0 && speed_now > oil_cap {
            force -= flat_fwd * (speed_now - oil_cap) * 3.0;
        }
        // Huile collante : pareil, mais elle retient fort
        if input.glue > 0.0 {
            let glue_cap = GLUE_MAX_SPEED.get() + (max_speed - GLUE_MAX_SPEED.get()).max(0.0) * (1.0 - input.glue);
            if speed_now > glue_cap {
                force -= flat_fwd * (speed_now - glue_cap) * GLUE_PULL.get();
            }
        }
        // Roquette : la voiture part en toupie
        if stunned {
            torque += up * 3.0;
        }

        // Intégration (vitesse puis position) ; l'inertie est donnée dans le
        // repère de la voiture, on y ramène donc le couple
        v += force * h;
        let tl = rot.inverse() * torque;
        let al = Vec3::new(tl.x / INERTIA.v3().x, tl.y / INERTIA.v3().y, tl.z / INERTIA.v3().z);
        w += (rot * al) * h;
        // léger frein sur les rotations, mesurées par rapport au camion si on est dessus
        let w_base = Vec3::Y * platform_yaw_rate;
        w = w_base + (w - w_base) * (-ANG_DAMP.get() * h).exp();

        // ── Collisions en boîtes : rien ne passe à travers le camion (plateau,
        // cabine, planches), les autres voitures ni les murs ──
        {
            let our_fwd = flat_fwd;
            let mut cb = ContactBody { com: &mut com, v: &mut v, w: &mut w, rot };
            for &(c, half, is_wheel) in &car_boxes {
                // Camion
                for (other, oi, inside) in &truck_boxes {
                    let mine = Obb::from_local(*cb.com, rot, c - com_local, half);
                    let Some((n, depth)) = obb_overlap(&mine, other) else { continue };
                    // (bloc caché sous un tremplin : ni son dessus ni son avant)
                    if *inside && (n.y > 0.5 || n.dot(other.axes[0]) < -0.3) {
                        continue;
                    }
                    let p = contact_point(&mine, other, n);
                    if is_wheel {
                        // une roue posée dessus, ou contre une marche assez
                        // basse pour la franchir : c'est la suspension qui la porte
                        let wheel_bottom = mine.center.y - half.y;
                        if n.y > 0.6 || p.y < wheel_bottom + WHEEL_STEP.get() * wheel_r {
                            continue;
                        }
                    } else {
                        body_contact = true;
                    }
                    let obs = &ground.obstacles[*oi];
                    // bas de caisse qui frôle le dessus d'une rampe ou du plateau
                    let glide = n.y > 0.8;
                    let (hit, slide) = cb.resolve(p, n, depth, obstacle_velocity_at(obs, p), 1.0, glide);
                    // Une voiture à l'endroit qui attaque une pente fixe ou retombe
                    // dessus ne s'abîme pas (comme sur la piste)
                    if !(glide && !obs.carrier && (rot * Vec3::Y).y > LANDING_UPRIGHT.get()) {
                        hits.note(ImpactKind::Truck, hit, p, n, slide, our_fwd);
                    }
                }
                // Autres voitures (chacune résout sa moitié du contact)
                for (other, ovel) in &other_boxes {
                    let mine = Obb::from_local(*cb.com, rot, c - com_local, half);
                    let Some((n, depth)) = obb_overlap(&mine, other) else { continue };
                    let p = contact_point(&mine, other, n);
                    let (hit, slide) = cb.resolve(p, n, depth, *ovel, 0.5, false);
                    hits.note(ImpactKind::Car, hit, p, n, slide, our_fwd);
                }
                if lay.open {
                    continue; // (sphère : pas de murs)
                }
                // Murs de bordure : aucun coin ne passe au-delà
                let mine = Obb::from_local(*cb.com, rot, c - com_local, half);
                if lay.mask.is_some() {
                    // piste retouchée au pinceau : le mur le plus enfoncé, puis
                    // le plus enfoncé de l'autre côté (s'il y en a un)
                    let mut first: Option<(f32, Vec3, Vec2)> = None;
                    let mut contacts: Vec<(f32, Vec3, Vec2)> = Vec::new();
                    for vtx in mine.vertices() {
                        if let Some((depth, n_in)) = lay.wall_contact(Vec2::new(vtx.x, vtx.z), WALL_MARGIN.get()) {
                            contacts.push((depth, vtx, n_in));
                            if first.map_or(true, |f| depth > f.0) {
                                first = Some((depth, vtx, n_in));
                            }
                        }
                    }
                    let second = first.and_then(|f| contacts.iter().filter(|c| c.2.dot(f.2) < 0.0).max_by(|a, b| a.0.total_cmp(&b.0)).copied());
                    for (depth, vtx, n_in) in [first, second].into_iter().flatten() {
                        let n = Vec3::new(n_in.x, 0.0, n_in.y);
                        let (hit, slide) = cb.resolve(vtx, n, depth, Vec3::ZERO, 1.0, false);
                        hits.note(ImpactKind::Wall, hit, vtx, n, slide, our_fwd);
                    }
                    continue;
                }
                let mut outer: Option<(f32, Vec3, f32)> = None;
                let mut inner: Option<(f32, Vec3, f32)> = None;
                let (wall_in, wall_out) = (lay.inner_r() + WALL_MARGIN.get(), lay.outer_r() - WALL_MARGIN.get());
                for vtx in mine.vertices() {
                    let (vu, rr) = lay.uv(Vec2::new(vtx.x, vtx.z));
                    if rr > wall_out && outer.map_or(true, |o| rr - wall_out > o.0) {
                        outer = Some((rr - wall_out, vtx, vu));
                    }
                    if rr < wall_in && inner.map_or(true, |o| wall_in - rr > o.0) {
                        inner = Some((wall_in - rr, vtx, vu));
                    }
                }
                for (side, found) in [(-1.0_f32, outer), (1.0, inner)] {
                    let Some((depth, vtx, vu)) = found else { continue };
                    let across = lay.frame(vu).2;
                    let n = Vec3::new(across.x, 0.0, across.y) * side; // vers l'intérieur de la piste
                    let (hit, slide) = cb.resolve(vtx, n, depth, Vec3::ZERO, 1.0, false);
                    hits.note(ImpactKind::Wall, hit, vtx, n, slide, our_fwd);
                }
            }
        }

        com += v * h;
        rot = (Quat::from_scaled_axis(w * h) * rot).normalize();
        carried = wheel_on_platform.iter().any(|p| *p)
            || (carried && ground.obstacles.iter().any(|o| o.carrier && over_footprint(o, com)));
    }


    body.contact_modes = modes;
    body.on_truck = carried;

    // ── Filet de sécurité : le centre de la voiture reste dans la piste ──
    if let Some((at, _)) = lay.wall_clamp(Vec2::new(com.x, com.z), 0.3) {
        com.x = at.x;
        com.z = at.y;
    }

    // ── Chocs de l'image (le plus fort de chaque sorte) : dégâts, sons,
    // étincelles ; et les gros chocs font basculer la voiture (tonneaux) ──
    for (kind, (speed, point, n)) in [ImpactKind::Wall, ImpactKind::Truck, ImpactKind::Car].into_iter().zip(hits.best) {
        if speed <= 0.0 {
            continue;
        }
        impacts.push(Impact { speed, point, normal: n, kind });
        let toward = Vec3::new(-n.x, 0.0, -n.z).normalize_or_zero();
        trip(&mut w, rot, toward, speed);
    }
    if let Some((speed, point, dir, normal)) = hits.scrape {
        scrapes.push(Scrape { point, speed, dir, normal });
    }

    // Retombée brutale sur la caisse (toit, flanc) : ça abîme aussi
    // Mais une voiture à peu près à l'endroit qui retombe d'un saut (le
    // ventre qui tape) ne s'abîme pas : elle ralentit juste un peu. Seuls les
    // tonneaux et les retournements font des dégâts.
    if body_impact > 0.0 {
        // (on juge l'attitude d'AVANT le choc : le choc lui-même fait
        // rebondir et tanguer la voiture)
        let up = body.rot * Vec3::Y;
        let kind = if up.y > LANDING_UPRIGHT.get() {
            let k = 1.0 - LANDING_SLOWDOWN.get() * ((body_impact - SMALL_IMPACT_SPEED.get() * 0.5) / BIG_IMPACT_SPEED.get()).clamp(0.0, 1.0);
            v.x *= k;
            v.z *= k;
            ImpactKind::Landing
        } else {
            ImpactKind::Ground
        };
        impacts.push(Impact { speed: body_impact, point: body_impact_point, normal: Vec3::Y, kind });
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
            (wheel_x[k] - rest[k]).clamp(WHEEL_TRAVEL_MIN.get(), WHEEL_TRAVEL_MAX.get())
        } else {
            WHEEL_TRAVEL_MIN.get()
        };
    }

    // Plus elle accélère, plus l'arrière s'écrase ; plus elle freine, plus
    // l'avant plonge
    let pushed = pushed / PHYS_SUBSTEPS.get() as f32;
    let (most, full) = if pushed > 0.0 { (SUSP_SQUAT.get(), ACCEL.get()) } else { (SUSP_DIVE.get(), BRAKE.get()) };
    let limit = SUSP_LIMIT.get();
    let wish = if near_truck { 0.0 } else { (pushed / full.max(1.0) * most).clamp(-limit, limit) };
    let (pace, (at, rate)) = (SUSP_SPEED.get(), &mut body.lean);
    // (par petits pas : reste stable même à 20 images par seconde)
    for _ in 0..4 {
        let h = dt / 4.0;
        *rate += (pace * pace * (wish - *at) - 2.0 * SUSP_DAMP.get() * pace * *rate) * h;
        *at = (*at + *rate * h).clamp(-limit, limit);
    }

    // En l'air / atterrissage / retourné
    let airborne = !wheel_contact.iter().any(|c| *c);
    let just_landed = !airborne && body.no_wheel_time > 0.25;
    if airborne {
        body.no_wheel_time += dt;
    } else {
        body.no_wheel_time = 0.0;
    }
    body.flipped = airborne && body_contact && body.no_wheel_time > FLIP_DELAY.get();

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

/// Pente du décor fixe (tremplin, rampe de station) sur lequel roule une roue
/// de centre `center` ; zéro sur la piste et sur le camion
fn fixed_slope_at(ground: &Ground, center: Vec3) -> Vec2 {
    let terrain = ground.terrain.height(center.x, center.z);
    ground
        .obstacles
        .iter()
        .filter(|o| !o.carrier && o.top_at(center.x, center.z).is_some_and(|top| top > terrain && top < center.y + 0.1))
        .map(|o| o.gradient_at(center.x, center.z))
        .next()
        .unwrap_or(Vec2::ZERO)
}

/// Choc violent (vitesse d'impact `speed` dans la direction `toward`, à plat) :
/// le bas de la voiture est arrêté net mais le haut continue sur sa lancée,
/// ce qui la fait basculer — d'où les tonneaux dans les gros accidents.
pub(crate) fn trip(w: &mut Vec3, rot: Quat, toward: Vec3, speed: f32) {
    if speed <= TRIP_SPEED.get() {
        return;
    }
    let up = rot * Vec3::Y;
    let axis = up.cross(toward).normalize_or_zero();
    *w += axis * (speed - TRIP_SPEED.get()) * 0.35;
}

/// Le point est au-dessus de l'emprise de l'obstacle (rampes comprises, à
/// une petite marge près)
fn over_footprint(obs: &Obstacle, p: Vec3) -> bool {
    near_footprint(obs, p, 0.5)
}

/// Pareil, à `margin` mètres près
fn near_footprint(obs: &Obstacle, p: Vec3, margin: f32) -> bool {
    let (u, v) = obs.local(p.x, p.z);
    let (u0, u1) = obs.segments.iter().fold((f32::MAX, f32::MIN), |(a, b), s| (a.min(s.u_start), b.max(s.u_end)));
    u >= u0 - margin && u <= u1 + margin && v.abs() <= obs.half_width + margin
}
