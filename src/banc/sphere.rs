//! Banc de l'ébauche de sphère (`src/sphere`).
//!
//! - `SIM_SCENARIO=sphere` : sans fenêtre. `SIM_SPHERE` choisit l'essai, un par
//!   lancement (à lancer ensemble) : `route` (conduite en chiffres, un tour
//!   complet de la planète gaz à fond, manœuvres au hasard), `camion` (un tour
//!   sur son plateau, montée par les planches, chocs), `evenements` (soins, puis
//!   chaque événement, et les planches soulevées), `degats` (traces, chocs,
//!   explosion, mise hors service et réapparition) ;
//! - `BANC_ECRAN=sphere` avec `BANC_PHOTOS` : dans la fenêtre, avec
//!   `BANC_SPHERE_PLACE` (1 à 5 : pôle nord, pôle sud, route rouge, route
//!   verte, derrière le camion ; 6 : sur son plateau ; 7 : à côté, 8 m à sa
//!   droite ; 8 et 9 : tenue derrière lui (`BANC_SPHERE_COTE` m à droite) ou devant, pour le
//!   regarder), `BANC_SPHERE_BOUM=s` (une explosion à côté de la voiture à s
//!   secondes), `BANC_SPHERE="1-4:gaz+gauche 5-6:frein"` (secondes sur la
//!   sphère), `BANC_EVENEMENT` (0 caisse, 1 fumée, 2 huile, 3 invisible, 4
//!   spécial ×2, 5 essence), `BANC_PV` comme en course.
//!   `BANC_SPHERE_SORTIE=s` : quitte la sphère puis lance une course.

use super::simulation::env_or;
use crate::ai::MatchSetup;
use crate::sphere::*;
use crate::*;

/// Milieu du plateau du camion : à droite, hauteur, le long
const BED: Vec3 = Vec3::new(0.0, TRUCK_BED_HEIGHT + 0.05, TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.5);

type Car<'a> = (&'a mut Transform, &'a mut VehicleBody, &'a mut SkidTrail);

/// Pose la voiture à cet endroit du camion, tournée comme lui et à sa vitesse
fn put_on_truck(at: Vec3, o: &Obstacle, (tf, body, trail): Car) {
    let p = o.anchor + o.forward() * at.z + o.right() * at.x;
    body.place(tf, Vec3::new(p.x, o.base_y + at.y, p.y), o.yaw);
    let v = o.velocity_at(p.x, p.y);
    body.vel = Vec3::new(v.x, 0.0, v.y);
    trail.prev = None;
}

/// Place d'un point dans le repère du camion : à droite, hauteur, le long
fn on_truck(p: Vec3, o: &Obstacle) -> Vec3 {
    let (u, v) = o.local(p.x, p.z);
    Vec3::new(v, p.y - o.base_y, u)
}

/// Conduite par horaire, dans la fenêtre
#[allow(clippy::type_complexity)]
fn script(
    mut t: Local<f32>,
    time: Res<Time>,
    ground: Res<Ground>,
    (mut event, mut net): (ResMut<TruckEvent>, ResMut<Net>),
    mut me: Query<(&mut VehicleControls, &DrivenCar, &mut Transform, &mut VehicleBody, &mut SkidTrail, &mut Health), With<LocalCar>>,
) {
    let Ok((mut c, car, mut tf, mut body, mut trail, mut health)) = me.get_single_mut() else { return };
    let Some(truck) = ground.obstacles.first() else { return };
    if car.placed_as.is_none() {
        return;
    }
    if *t == 0.0 {
        match env_or("BANC_SPHERE_PLACE", 1) {
            6 => put_on_truck(BED, truck, (&mut tf, &mut body, &mut trail)),
            7 => put_on_truck(Vec3::new(8.0, 0.0, 6.0), truck, (&mut tf, &mut body, &mut trail)),
            n => go_to(n, &ground, &mut tf, &mut body, &mut trail),
        }
        event.forced = std::env::var("BANC_EVENEMENT").ok().and_then(|v| TruckEventKind::ALL.get(v.parse::<usize>().ok()?).copied());
    }
    if let Some(hp) = std::env::var("BANC_PV").ok().and_then(|v| v.parse().ok()) {
        health.hp = hp;
    }
    let before = *t;
    *t += time.delta_secs().clamp(1e-4, 0.05);
    let boom = env_or("BANC_SPHERE_BOUM", 0.0);
    if before < boom && *t >= boom {
        net.booms.push(Boom { pos: tf.transform_point(Vec3::new(1.5, 0.0, -2.5)).xz(), owner: KILLER_NONE, mine: None, id: 0 });
    }
    match env_or("BANC_SPHERE_PLACE", 1) {
        8 => put_on_truck(Vec3::new(env_or("BANC_SPHERE_COTE", 6.0), 0.0, -9.0), truck, (&mut tf, &mut body, &mut trail)),
        9 => {
            put_on_truck(Vec3::new(6.0, 0.0, 24.0), truck, (&mut tf, &mut body, &mut trail));
            (body.yaw, body.rot) = (truck.yaw + PI, Quat::from_rotation_y(truck.yaw + PI));
            tf.rotation = body.rot;
        }
        _ => {}
    }
    for part in env_or("BANC_SPHERE", String::new()).split_whitespace() {
        let Some((when, what)) = part.split_once(':') else { continue };
        let Some((a, b)) = when.split_once('-').and_then(|(a, b)| Some((a.parse::<f32>().ok()?, b.parse::<f32>().ok()?))) else { continue };
        if (a..b).contains(&*t) {
            c.throttle |= what.contains("gaz");
            c.brake |= what.contains("arriere");
            c.handbrake |= what.contains("frein");
            c.steer += what.contains("gauche") as i32 as f32 - what.contains("droite") as i32 as f32;
        }
    }
}

/// BANC_JOUEUR=1 : toutes les 3 s, les volumes des sons en cours, du plus fort
/// au plus faible (en millièmes : le son est presque coupé)
fn volumes(mut t: Local<f32>, time: Res<Time<Real>>, sinks: Query<&AudioSink>, ground: Res<Ground>) {
    *t += time.delta_secs();
    if *t < 3.0 || env_or("BANC_JOUEUR", 0u8) == 0 {
        return;
    }
    *t = 0.0;
    let mut all: Vec<f32> = sinks.iter().filter(|s| !s.is_paused()).map(|s| s.volume() * 1000.0).filter(|v| *v > 0.001).collect();
    all.sort_by(|a, b| b.total_cmp(a));
    let far = ground.obstacles.first().map_or(0.0, |o| frame().distance(frame().at, o.anchor));
    println!("SON camion à {far:.0} m, volumes {all:.2?}");
}

pub(super) fn plug(app: &mut App) {
    if ["sphere", "boue"].contains(&env_or("BANC_ECRAN", String::new()).as_str()) {
        app.add_systems(Update, open);
        // BANC_BOUE=0 à 3 : la boue de l'essai (9 : appuie sur 1, 2, 3, 4, 0 tour à tour) ; écrit son temps de calcul
        app.add_systems(Update, mud.before(GameSet::Input).run_if(crate::fx::mud_lab::in_lab));
    }
    app.add_systems(Update, volumes.after(GameSet::Hud).run_if(on_planet));
    app.add_systems(Update, way_out.before(controls));
    app.add_systems(Update, script.in_set(GameSet::Input).after(controls).run_if(on_planet));
}

pub(super) fn simulate() {
    let mut app = super::simulation::headless();
    let on = on_planet;
    let what: String = env_or("SIM_SPHERE", "route".into());
    app.add_systems(Update, open);
    match what.as_str() {
        "evenements" => app.add_systems(Update, events.in_set(GameSet::Input).after(controls).run_if(on)),
        "objets" => app.add_systems(Update, items.in_set(GameSet::Input).after(controls).run_if(on)),
        "degats" => app.add_systems(Update, damage.in_set(GameSet::Input).after(controls).run_if(on)),
        _ => app
            .insert_resource(Trial { step: if what == "camion" { 3 } else { 0 }, ..default() })
            .add_systems(Update, steps.in_set(GameSet::Input).after(controls).run_if(on))
            .add_systems(Update, watch.after(GameSet::Hud).run_if(on)),
    };
    super::sound(&mut app);
    app.run();
}

fn mud(mut frame: Local<u32>, mut keys: ResMut<ButtonInput<KeyCode>>, time: Res<Time>, mut last: Local<u32>, mut lab: ResMut<crate::fx::mud_lab::MudLab>, cars: Query<(&crate::fx::mud_lab::Muddy, &VehicleBody)>) {
    if *frame == 0 {
        lab.style = crate::fx::mud_lab::MudStyle::ALL[env_or("BANC_BOUE", 1usize).min(3)];
    }
    *frame += 1;
    if env_or("BANC_BOUE", 1usize) == 9 && (time.elapsed_secs() / 1.5) as u32 != *last {
        *last = (time.elapsed_secs() / 1.5) as u32;
        let key = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit0][*last as usize % 5];
        println!("TOUCHE {key:?}");
        keys.press(key);
    } else {
        keys.release_all();
    }
    if *frame % 120 == 0 {
        println!("SALIS {:?} relevé {:.1} ms", lab.dirt(), lab.cost.2);
        println!("BOUE {:?} : mouvement {:.2} ms, dessin {:.2} ms, voiture {:.2?}", lab.style, lab.cost.0, lab.cost.1, cars.iter().map(|c| (c.0.amount, c.1.vel.length())).collect::<Vec<_>>());
    }
}

fn open(mut frame: Local<u32>, mut trial: EventWriter<TryPlanet>) {
    *frame += 1;
    super::forced_knobs();
    if *frame == 15 {
        trial.send(TryPlanet { bots: env_or("BANC_PNJ", (env_or("BANC_ECRAN", String::new()) == "boue") as u8), mud: env_or("BANC_ECRAN", String::new()) == "boue" });
    }
}

// ───────────────────────────── Conduite et camion ─────────────────────────────

#[derive(Resource, Default)]
struct Trial {
    /// 0 : départ arrêté et tour complet, 1 : freinage, 2 : manœuvres ; avec le
    /// camion, 3 : un tour sur le plateau, 4 : montée, 5 : chocs de côté
    step: u8,
    frame: u32,
    marks: [f32; 4],
    /// Plus grand écart au grand cercle, hauteurs extrêmes
    off: f32,
    height: (f32, f32),
    places: Vec<Place>,
}

fn steps(mut t: Local<Option<(u32, u32)>>, mut me: Query<(&mut VehicleControls, &VehicleBody), With<LocalCar>>, trial: Res<Trial>) {
    let Ok((mut c, body)) = me.get_single_mut() else { return };
    match trial.step {
        0 => c.throttle = true,
        1 => c.brake = true,
        3 => c.handbrake = true,
        // montée : un peu plus vite que le camion, puis frein une fois dessus
        4 => {
            c.throttle = trial.marks[2] == 0.0 && body.vel.length() < 21.0;
            c.handbrake = trial.marks[2] > 0.0;
        }
        5 => {
            c.throttle = true;
            c.steer = if trial.frame % 240 < 40 { 1.0 } else { -0.3 };
        }
        _ => {
            // (toujours le même hasard ; une commande change tous les quarts de seconde)
            let (seed, held) = t.get_or_insert((env_or("SIM_SEED", 7u32), 0));
            if trial.frame % 15 == 0 {
                *held = (rand01(seed) * 64.0) as u32;
            }
            c.throttle = *held % 4 != 0;
            c.brake = *held % 8 == 4;
            c.steer = [0.0, 1.0, -1.0, 0.0][(*held / 4 % 4) as usize];
            c.handbrake = *held / 16 == 1;
        }
    }
}

#[allow(clippy::type_complexity)]
fn watch(
    mut t: ResMut<Trial>,
    ground: Res<Ground>,
    (mut truck, mut event): (Query<&mut Truck>, ResMut<TruckEvent>),
    mut me: Query<(&mut Transform, &mut VehicleBody, &mut SkidTrail, &CarModel, &DrivenCar, &mut Health), With<LocalCar>>,
    mut exit: EventWriter<AppExit>,
) {
    let Ok((mut tf, mut body, mut trail, model, car, mut health)) = me.get_single_mut() else { return };
    let (Ok(mut truck), Some(o)) = (truck.get_single_mut(), ground.obstacles.first()) else { return };
    if car.placed_as.is_none() {
        return;
    }
    // (ni événement ni panne : seulement la conduite)
    event.next_in = 100.0;
    health.immune = 1.0;
    let f = frame();
    let radius = f.radius;
    if t.step < 3 {
        // (la route libre : le camion reste de l'autre côté de la planète)
        truck.angle = normalize_angle(f.truck_uv(f.at).0 + PI);
    }
    t.frame += 1;
    let s = t.frame as f32 / 60.0;
    let d = f.perch.up();
    let kmh = body.vel.length() * 3.6;
    let place = f.place(f.at);
    if t.step < 2 && t.places.last() != Some(&place) {
        println!("[{s:6.2}s] {place:?}, à {:.0} m du pôle nord, {kmh:.0} km/h", from_north(d, radius));
        t.places.push(place);
    }
    let h = tf.translation.y;
    t.height = (t.height.0.min(h), t.height.1.max(h));
    match t.step {
        0 => {
            for (k, v) in [(0, 50.0), (1, 100.0)] {
                if t.marks[k] == 0.0 && kmh >= v {
                    t.marks[k] = s;
                }
            }
            t.marks[2] = t.marks[2].max(kmh);
            t.off = t.off.max((d.z.asin() * radius).abs());
            // (de retour au pôle nord, après être passé par le pôle sud)
            if t.places.contains(&Place::GreenRoad) && d.x >= 0.0 {
                println!("SPHERE 0-50 km/h {:.1} s | 0-100 km/h {:.1} s | vitesse max {:.0} km/h", t.marks[0], t.marks[1], t.marks[2]);
                println!("SPHERE tour complet en {s:.1} s | écart au plus loin de la route {:.2} m | retour à {:.2} m du pôle nord", t.off, from_north(d, radius));
                (t.step, t.frame) = (1, 0);
                t.marks[3] = 0.0;
            }
        }
        1 => {
            t.marks[3] += body.vel.length() / 60.0;
            if kmh <= 5.0 {
                println!("SPHERE freinage en {s:.1} s et {:.0} m", t.marks[3]);
                println!("SPHERE hauteur au sol en ligne droite : de {:.3} à {:.3} m", t.height.0, t.height.1);
                (t.step, t.frame, t.height) = (2, 0, (0.0, 0.0));
            }
        }
        2 => {
            let lean = (tf.rotation * Vec3::Y).angle_between(Vec3::Y).to_degrees();
            t.marks[0] = if t.frame == 1 { lean } else { t.marks[0].max(lean) };
            if s >= 60.0 {
                println!("SPHERE 1 min de manœuvres au hasard : hauteur de {:.3} à {:.3} m, penchée de {:.0}° au plus", t.height.0, t.height.1, t.marks[0]);
                exit.send(AppExit::Success);
            }
        }
        3 => {
            if t.frame == 1 {
                put_on_truck(BED, o, (&mut tf, &mut body, &mut trail));
                return;
            }
            let at = on_truck(tf.translation, o);
            let zone = f.place(o.anchor + o.forward() * display::MIDDLE);
            if t.places.last() != Some(&zone) {
                t.places.push(zone);
            }
            if t.frame == 60 {
                (t.marks[0], t.marks[1]) = (at.x, at.z);
            }
            if t.frame > 60 {
                t.marks[2] = t.marks[2].max(Vec2::new(at.x - t.marks[0], at.z - t.marks[1]).length());
            }
            // (le camion part un peu après le pôle nord : un tour entier)
            if s >= TAU * radius / TRUCK_SPEED.get() {
                println!("SPHERE camion : un tour en {s:.0} s par {:?}", t.places);
                println!("SPHERE voiture sur le plateau pendant ce tour : a glissé de {:.2} m au plus, posée à {:.2} m (plateau à {TRUCK_BED_HEIGHT:.2} m)", t.marks[2], at.y);
                go_to(5, &ground, &mut tf, &mut body, &mut trail);
                (t.step, t.frame, t.marks) = (4, 0, [0.0; 4]);
            }
        }
        4 => {
            let at = on_truck(tf.translation, o);
            if t.marks[2] == 0.0 && at.z > TRUCK_RAMP_LEN + 1.5 && at.y > TRUCK_BED_HEIGHT - 0.3 {
                t.marks[2] = s;
            }
            if s >= 30.0 {
                println!("SPHERE montée sur le camion en roulant : sur le plateau à {:.1} s ; à la fin, à {:.1} m le long du camion, {:.2} m de côté, {:.2} m de haut", t.marks[2], at.z, at.x, at.y);
                go_to(5, &ground, &mut tf, &mut body, &mut trail);
                (t.step, t.frame, t.marks) = (5, 0, [0.0; 4]);
            }
        }
        _ => {
            // les quatre coins de la caisse, à mi-hauteur : dans un bloc du camion ?
            let (hw, bot, top, zf, zr) = car_dims(model.0).body;
            let y = (bot + top) * 0.5;
            let mut deep = 0.0_f32;
            for (x, z) in [(-hw, zf), (hw, zf), (-hw, zr), (hw, zr)] {
                let p = on_truck(tf.transform_point(Vec3::new(x, y, z)), o);
                let along = p.z > TRUCK_RAMP_LEN && p.z < TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN;
                let high = if p.z < TRUCK_RAMP_LEN + TRUCK_BED_LEN { TRUCK_BED_HEIGHT } else { TRUCK_CAB_HEIGHT };
                if along && p.y < high {
                    deep = deep.max((TRUCK_HALF_WIDTH - p.x.abs()).min(high - p.y));
                }
            }
            t.marks[0] = t.marks[0].max(deep);
            if f.distance(f.at, o.anchor + o.forward() * display::MIDDLE) < 6.0 {
                t.marks[1] += 1.0 / 60.0;
            }
            // (toutes les 4 s, de nouveau à côté du camion, puis dedans de côté)
            if t.frame % 240 == 0 {
                put_on_truck(Vec3::new(8.0, 0.0, 9.0), o, (&mut tf, &mut body, &mut trail));
            }
            if s >= 40.0 {
                println!("SPHERE chocs contre le camion : {:.0} s contre lui, coin de la caisse enfoncé de {:.2} m au plus", t.marks[1], t.marks[0]);
                exit.send(AppExit::Success);
            }
        }
    }
}

// ───────────────────────────── Événements, soins, planches ─────────────────────────────

#[derive(Default)]
struct Seen {
    step: usize,
    frame: u32,
    /// Plus grandes valeurs vues pendant l'étape en cours
    top: [f32; 4],
    first: f32,
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn events(
    mut s: Local<Seen>,
    ground: Res<Ground>,
    mut event: ResMut<TruckEvent>,
    trucks: Query<(&Truck, &Visibility)>,
    crates: Query<&Transform, (With<TowCrate>, Without<LocalCar>)>,
    pumps: Query<&Transform, (With<crate::truck::pump::Pump>, Without<LocalCar>)>,
    (net, smoke): (Res<Net>, Res<crate::fx::smoke_field::SmokeField>),
    mut me: Query<(&mut Transform, &mut VehicleBody, &mut SkidTrail, &mut Health, &mut VehicleControls, &DrivenCar), With<LocalCar>>,
    mut exit: EventWriter<AppExit>,
) {
    let Ok((mut tf, mut body, mut trail, mut health, mut c, car)) = me.get_single_mut() else { return };
    let (Ok((truck, seen)), Some(o)) = (trucks.get_single(), ground.obstacles.first()) else { return };
    if car.placed_as.is_none() {
        return;
    }
    c.handbrake = true;
    event.next_in = event.next_in.max(50.0);
    s.frame += 1;
    let t = s.frame as f32 / 60.0;
    let mut done = false;
    match s.step {
        // réparation : 60 PV, garé sur le plateau
        0 => {
            if s.frame == 1 {
                put_on_truck(BED, o, (&mut tf, &mut body, &mut trail));
                health.hp = 60;
            }
            if s.top[0] == 0.0 && health.hp >= MAX_HP.get() {
                s.top[0] = t;
            }
            if t >= 25.0 {
                println!("SPHERE réparation sur le plateau : de 60 à {} PV{}", health.hp, if s.top[0] > 0.0 { format!(", complète en {:.1} s", s.top[0]) } else { String::new() });
                done = true;
            }
        }
        // les événements, dans l'ordre de `ALL`, garé sur le plateau
        n @ 1..=6 => {
            let kind = TruckEventKind::ALL[n - 1];
            if s.frame == 1 {
                put_on_truck(BED, o, (&mut tf, &mut body, &mut trail));
                event.forced = Some(kind);
                s.first = truck.angle;
            }
            if event.active != Some(kind) && t < 2.0 {
                return;
            }
            s.top[0] = s.top[0].max(truck.speed);
            match kind {
                TruckEventKind::Caisse => {
                    let hitch = o.anchor + o.forward() * TRUCK_RAMP_LEN;
                    for p in &crates {
                        s.top[1] = s.top[1].max(p.translation.xz().distance(hitch));
                        s.top[2] = s.top[2].max(p.translation.y);
                    }
                }
                TruckEventKind::Fumee => s.top[1] = s.top[1].max(smoke.brick_count() as f32),
                TruckEventKind::Huile => {
                    s.top[1] = s.top[1].max(net.oil.len() as f32);
                    // (écart des flaques à la route du camion)
                    for p in &net.oil {
                        s.top[2] = s.top[2].max(frame().truck_uv(p.pos).1.abs());
                    }
                }
                TruckEventKind::Invisible => s.top[1] = s.top[1].max((*seen == Visibility::Hidden) as u8 as f32),
                TruckEventKind::Double => s.top[1] = s.top[1].max(truck.plough.is_some() as u8 as f32),
                TruckEventKind::Essence => {
                    if event.parked && s.top[1] == 0.0 {
                        s.top[1] = t;
                        if let Ok(p) = pumps.get_single() {
                            let at = on_truck(p.translation, o);
                            println!("  borne à {:.2} m du milieu du camion, {:.1} m le long", at.x, at.z);
                        }
                    }
                }
            }
            if event.active.is_none() || t > 90.0 {
                let at = on_truck(tf.translation, o);
                let more = match kind {
                    TruckEventKind::Caisse => format!("caisse au bout de son câble, à {:.1} m au plus, hauteur {:.1} m au plus", s.top[1], s.top[2]),
                    TruckEventKind::Fumee => format!("jusqu'à {:.0} paquets de fumée", s.top[1]),
                    TruckEventKind::Huile => format!("jusqu'à {:.0} flaques, à {:.2} m de la route du camion au plus", s.top[1], s.top[2]),
                    TruckEventKind::Invisible => format!("camion caché : {}", s.top[1] > 0.0),
                    TruckEventKind::Double => format!("lame sortie : {}", s.top[1] > 0.0),
                    TruckEventKind::Essence => format!("arrêté à la borne à {:.1} s", s.top[1]),
                };
                println!("SPHERE événement {} : {t:.0} s, {:.0} km/h au plus ; {more} ; voiture encore à {:.1} m le long du plateau, {:.2} m de haut", kind.label(), s.top[0] * 3.6, at.z, at.y);
                done = true;
            }
        }
        // une voiture sous les planches : elles se soulèvent
        _ => {
            // (sous la planche de droite, et avec le camion)
            put_on_truck(Vec3::new(RAMP_STRIP_X, 0.0, 2.6), o, (&mut tf, &mut body, &mut trail));
            if s.frame == 1 {
                s.first = truck.ramp_angles[1];
                s.top = [9.0; 4];
            }
            s.top[0] = s.top[0].min(truck.ramp_angles[1]);
            s.top[1] = s.top[1].min(truck.ramp_angles[0]);
            if t >= 2.0 {
                println!("SPHERE planche au-dessus d'une voiture : de {:.0}° à {:.0}° (l'autre : {:.0}°)", s.first.to_degrees(), s.top[0].to_degrees(), s.top[1].to_degrees());
                exit.send(AppExit::Success);
            }
        }
    }
    if done {
        *s = Seen { step: s.step + 1, ..default() };
    }
}

// ───────────────────────────── Traces et dégâts ─────────────────────────────

#[derive(Default)]
struct Marks {
    frame: u32,
    /// Une trace suivie, et sa place sur la planète
    held: Option<(Entity, Vec3)>,
    drift: f32,
    most: usize,
    hp: i32,
    lost: u32,
    from: Vec2,
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn damage(
    mut m: Local<Marks>,
    ground: Res<Ground>,
    mut net: ResMut<Net>,
    mut event: ResMut<TruckEvent>,
    skids: Query<(Entity, &Transform), (With<SkidMark>, Without<LocalCar>)>,
    loose: Query<&Transform, (With<LooseVoxel>, Without<LocalCar>)>,
    smoke: Res<crate::fx::smoke_field::SmokeField>,
    mut me: Query<(&mut Transform, &mut VehicleBody, &mut SkidTrail, &mut Health, &mut VehicleControls, &DrivenCar, &CarDamage), With<LocalCar>>,
    mut exit: EventWriter<AppExit>,
) {
    let Ok((mut tf, mut body, mut trail, mut health, mut c, car, dmg)) = me.get_single_mut() else { return };
    let Some(o) = ground.obstacles.first() else { return };
    if car.placed_as.is_none() {
        return;
    }
    event.next_in = 100.0;
    m.frame += 1;
    let f = frame();
    let s = m.frame as f32 / 60.0;
    let now = m.frame;
    let at = |a: f32| now == (a * 60.0) as u32;
    m.most = m.most.max(skids.iter().count());
    match m.held {
        Some((e, first)) => {
            if let Ok((_, p)) = skids.get(e) {
                m.drift = m.drift.max(f.perch_at(p.translation.xz()).up().distance(first) * f.radius);
            }
        }
        None => m.held = skids.iter().next().map(|(e, p)| (e, f.perch_at(p.translation.xz()).up())),
    }
    // 0 à 12 s : dérapages en cercle au milieu de la route rouge, loin du camion
    if at(0.1) {
        go_to(3, &ground, &mut tf, &mut body, &mut trail);
    }
    if s < 12.0 {
        c.throttle = true;
        c.steer = if (s as u32 / 3) % 2 == 0 { 1.0 } else { -1.0 };
        c.handbrake = s % 2.0 > 1.0;
    }
    if at(12.0) {
        println!("SPHERE traces de pneus : {} au plus ; l'une d'elles a bougé de {:.3} m sur la planète pendant {:.0} m de route", m.most, m.drift, f.at.distance(m.from));
        println!("SPHERE dérapages : {} PV", health.hp);
        // à contresens, de face dans la cabine
        put_on_truck(Vec3::new(0.0, 0.0, 45.0), o, (&mut tf, &mut body, &mut trail));
        let yaw = o.yaw + PI;
        let p = tf.translation;
        body.place(&mut tf, p, yaw);
        (m.hp, m.lost) = (health.hp, 0);
    }
    if s > 12.0 && s < 16.0 {
        c.throttle = true;
    }
    if at(17.0) {
        println!("SPHERE choc de face contre le camion : de {} à {} PV, {} voxels par terre, pièces touchées {:b}", m.hp, health.hp, loose.iter().count(), dmg.mask);
        go_to(3, &ground, &mut tf, &mut body, &mut trail);
        (health.hp, health.immune) = (60, 0.0);
    }
    if at(19.0) {
        m.hp = health.hp;
        net.booms.push(Boom { pos: tf.translation.xz() + Vec2::X * 2.5, owner: KILLER_NONE, mine: None, id: 0 });
    }
    if at(21.0) {
        println!("SPHERE explosion à 2,5 m : de {} à {} PV, {} voxels par terre", m.hp, health.hp, loose.iter().count());
        let low = loose.iter().map(|t| t.translation.y).fold(f32::MAX, f32::min);
        println!("SPHERE voxel le plus bas à {low:.2} m du sol");
        (health.hp, health.immune) = (20, 0.0);
    }
    if at(23.0) {
        println!("SPHERE à 20 PV, le moteur fume : {} paquets de fumée", smoke.brick_count());
        health.damage(30);
        println!("SPHERE hors service : {}", health.dead);
    }
    if s > 23.0 && !health.dead && m.lost == 0 {
        m.lost = m.frame;
        println!("SPHERE réapparue {:.1} s après, {} PV, à {:.0} m du pôle nord ({}), pièces touchées {:b}", s - 23.0, health.hp, from_north(f.perch.up(), f.radius), f.place(f.at).zone() == ZoneKind::Pickup, dmg.mask);
    }
    if s >= 40.0 {
        println!("SPHERE fin : {} voxels par terre, écran toujours en route", loose.iter().count());
        exit.send(AppExit::Success);
    }
}

/// SIM_SPHERE=objets (avec BANC_PNJ=1) : nous au pôle nord, un PNJ immobile de
/// l'autre côté de la planète ; roquettes, mine et fléau y marchent-ils comme ici ?
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn items(
    mut n: Local<u32>,
    (mut fired, mut from, mut longest): (Local<Option<u32>>, Local<Vec2>, Local<[f32; 2]>),
    ground: Res<Ground>,
    (mut net, mut settings, mut event): (ResMut<Net>, ResMut<Settings>, ResMut<TruckEvent>),
    flails: Res<crate::items::flail::Flails>,
    mut bot: Query<(&mut Transform, &mut VehicleBody, &mut SkidTrail, &mut Health, &mut ActiveEffects, &DrivenCar, &CarModel), Without<LocalCar>>,
    mut exit: EventWriter<AppExit>,
) {
    let Ok((mut tf, mut body, mut trail, mut health, mut effects, car, model)) = bot.get_single_mut() else { return };
    if car.placed_as.is_none() {
        return;
    }
    settings.freeze_npcs = true;
    event.next_in = 100.0;
    *n += 1;
    let f = frame();
    let place = 2 + (*n / 720) as usize;
    let k = *n % 720;
    if place > 4 {
        exit.send(AppExit::Success);
        return;
    }
    let me = tf.translation.xz();
    let far = f.distance(f.at, me);
    // un tir de 40 m, en travers et en long
    let side = if k < 200 { Vec2::X } else { Vec2::Y };
    let shot = |net: &mut Net, target: Vec2| {
        let view = around(target);
        let (at, yaw) = view.back(target + side * 40.0);
        spawn_item(net, 2, at, turned(-side, yaw), 0, 0);
    };
    if k == 0 {
        go_to(place, &ground, &mut tf, &mut body, &mut trail);
    }
    if k == 30 || k == 200 {
        (health.hp, health.immune) = (100, 0.0);
        body.vel = Vec3::ZERO;
        shot(&mut net, me);
        (*fired, *from) = (Some(*n), me);
    }
    if let (Some(at), Some(b)) = (*fired, net.rockets.is_empty().then_some(())) {
        if *n > at + 1 {
            let () = b;
            println!("SPHERE roquette à {far:.0} m de nous : touche en {:.2} s (40 m à {:.0} m/s), {} PV", (*n - at) as f32 / 60.0, ROCKET_SPEED.get(), health.hp);
            *fired = None;
        }
    }
    if k == 340 {
        go_to(place, &ground, &mut tf, &mut body, &mut trail);
        (health.hp, health.immune) = (100, 0.0);
    }
    if k == 360 {
        let (x, z) = car_dims(model.0).wheels[0];
        let p = around(me).back(tf.transform_point(Vec3::new(x, 0.0, z)).xz()).0;
        spawn_item(&mut net, 3, p, Vec2::ZERO, 0, 0);
    }
    if k == 380 {
        println!("SPHERE mine sous une roue, à {far:.0} m : {} mine(s) restante(s), {} PV", net.mines.len(), health.hp);
    }
    if k == 500 {
        go_to(place, &ground, &mut tf, &mut body, &mut trail);
        (health.hp, health.immune) = (100, 0.0);
        effects.stun = None;
        effects.flail = crate::items::flail::Tow::Launch;
        *longest = [0.0; 2];
    }
    if k > 500 && k < 700 {
        // (il tire la boule à 15 m/s)
        let ahead = body.forward() * 15.0;
        (body.vel.x, body.vel.z) = (ahead.x, ahead.z);
        if let Some(p) = flails.list.first().map(|b| b.place()) {
            *longest = [longest[0].max(gap(me, p.xz())), longest[1].max(p.y)];
        }
    }
    if k == 700 {
        println!("SPHERE fléau à {far:.0} m : {} boule(s), chaîne de {:.1} m, au plus loin à {:.1} m, à {:.1} m de haut, {} PV", flails.list.len(), FLAIL_CHAIN.get(), longest[0], longest[1], health.hp);
        // une roquette dans le camion, où qu'il soit
        if let Some(o) = ground.obstacles.first() {
            let v = around(o.anchor);
            let o = v.obstacle(o);
            let side = o.right();
            let (at, yaw) = v.back(o.anchor + side * 30.0 + o.forward() * 8.0);
            spawn_item(&mut net, 2, at, turned(-side, yaw), 0, 0);
            *fired = None;
        }
    }
    if k == 29 && place > 2 {
        println!("SPHERE roquette dans le camion : {} encore en vol", net.rockets.len());
        net.rockets.clear();
    }
}

/// BANC_SPHERE_SORTIE=s : retour au menu après s secondes sur la sphère, puis une course
/// avec 2 PNJ six secondes plus tard ; écrit si tout est rendu comme avant
#[allow(clippy::too_many_arguments)]
fn way_out(
    mut t: Local<f32>,
    time: Res<Time<Real>>,
    screen: Res<State<AppState>>,
    ours: Query<(), With<crate::sphere::ground::SphereGround>>,
    (skids, things): (Query<(), With<SkidMark>>, Query<(), With<TruckEventThing>>),
    (mut setup, mut active): (ResMut<MatchSetup>, ResMut<ActiveCircuit>),
    mut next: ResMut<NextState<AppState>>,
    me: Query<&Transform, With<LocalCar>>,
    truck: Query<&Transform, (With<Truck>, Without<LocalCar>)>,
) {
    let Some(out) = std::env::var("BANC_SPHERE_SORTIE").ok().and_then(|s| s.parse::<f32>().ok()) else { return };
    if *t == 0.0 && !on() {
        return;
    }
    let before = *t;
    *t += time.delta_secs().clamp(1e-4, 0.05);
    let passes = |at: f32| before < at && *t >= at;
    if passes(out) {
        set_testing(false);
        setup.end_match();
        next.set(AppState::EditorMenu);
    }
    if passes(out + 5.0) {
        println!("SORTIE écran {:?}, circuit « {} », essai {}, restes {} (traces {}, événement {}), sphère {}", screen.get(), layout().data.name, testing(), ours.iter().count(), skids.iter().count(), things.iter().count(), on());
        println!("SORTIE mode {}, événements {}, vies {}", active_mode().id, active_mode().rules.truck_events, active_mode().rules.lives);
        (setup.npc, setup.bots) = (true, 2);
        active.set(BASE_CIRCUIT_ID, CircuitData::base());
        setup.start_match();
        next.set(AppState::Playing);
    }
    if passes(out + 14.0) {
        let p = me.get_single().map(|t| t.translation).unwrap_or_default();
        let truck = truck.get_single().map_or(f32::NAN, |t| layout().truck_off(t.translation.xz()));
        println!("SORTIE écran {:?}, voiture en {p:.1}, départ en {:.2}, camion à {truck:.1} m de son trajet", screen.get(), layout().point(0.0, layout().mid_r));
    }
}
