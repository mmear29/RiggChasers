//! Les emotes : de petites scènes que joue une voiture (la danse de la
//! victoire, dodo, bagarre, donut). Le Garage en choisit deux : celle de la
//! touche « Emote », et celle que joue la voiture quand elle gagne.
//!
//! - au Garage et à la victoire, la voiture est une copie d'exposition, posée
//!   par `emote_pose` (aucune partie ne passe sous le sol : `place`) ;
//! - en course, `run_emotes` tient le volant à la place du joueur : la vraie
//!   conduite, avec ses chocs (règles 1 et 4). Toucher une commande l'arrête.
//!
//! Tout le monde les voit : la conduite voyage déjà dans l'état de la voiture,
//! l'emote en cours y prend trois bits (`STATE_EMOTE_STEP`), et celle de la
//! victoire passe par le salon. Bulle, fumée et boue sont calculées chez chacun.
//!
//! Nouvelle emote : une ligne à la FIN de `EMOTES`, son mouvement dans
//! `emote_pose`, sa conduite dans `drive_emote`, son image dans `emote_photo`,
//! et une ligne dans `GIFTS` (content/levels.rs) si elle se gagne.

use crate::content::voxels::{voxels_mesh, VoxelShape};
use crate::*;
use bevy::pbr::NotShadowCaster;

pub(crate) struct EmoteDef {
    /// Nom dans les fichiers
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) about: &'static str,
}

/// Numérotées à partir de 1 (0 : aucune). Au plus sept, pour le réseau
pub(crate) const EMOTES: [EmoteDef; 4] = [
    EmoteDef { id: "danse", name: "Danse", about: "La danse de la victoire. En course : elle se dandine sur place." },
    EmoteDef { id: "dodo", name: "Dodo", about: "Elle dort, phares éteints, tant qu'on ne touche à rien." },
    EmoteDef { id: "bagarre", name: "Bagarre", about: "Elle fait rugir son moteur, bondit et pile, encore et encore." },
    EmoteDef { id: "donut", name: "Donut", about: "Elle tourne sur place dans la fumée et la boue." },
];
pub(crate) const DANCE: u8 = 1;
pub(crate) const SLEEP: u8 = 2;
pub(crate) const FIGHT: u8 = 3;
pub(crate) const DONUT: u8 = 4;

/// Place dans `EMOTES`, + 1
pub(crate) fn emote_index(id: &str) -> Option<u8> {
    EMOTES.iter().position(|e| e.id == id).map(|n| n as u8 + 1)
}

/// Une emote compte huit temps, comme la musique de la victoire
pub(crate) const BEATS: f32 = 8.0;

// ───────────────────────── Les mouvements ─────────────────────────

/// Une position de la danse. Les roues restent posées dans le repère du
/// véhicule (`turn`, `hop`, `rear`) ; la caisse, elle, bouge sur ses ressorts.
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Pose {
    /// Tour sur place (rad), et cabrage sur les roues arrière
    pub(crate) turn: f32,
    pub(crate) rear: f32,
    /// Tour autour du milieu de la caisse (rad) : le moins de place possible
    pub(crate) whirl: f32,
    /// Bond en avant (m)
    pub(crate) push: f32,
    /// Hauteur du saut (m), et vrille pendant le saut
    pub(crate) hop: f32,
    pub(crate) roll: f32,
    /// Caisse sur ses ressorts : montée (m), roulis, tangage
    pub(crate) lift: f32,
    pub(crate) lean: f32,
    pub(crate) dive: f32,
    /// Braquage (rad), vitesse des roues arrière et avant (rad/s)
    pub(crate) steer: f32,
    pub(crate) spin: [f32; 2],
    /// Échelle des pompiers
    pub(crate) ladder: f32,
}

pub(crate) fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 0 hors de [a, b], 1 au milieu, fondu de `f` temps aux deux bouts
pub(crate) fn window(t: f32, a: f32, b: f32, f: f32) -> f32 {
    smooth((t - a) / f) * smooth((b - t) / f)
}

/// Où en est l'emote `kind` au temps `t` (0 à `BEATS`, puis au repos).
/// `tight` : des voitures tout près, à côté (elle ne tourne pas sur elle-même)
pub(crate) fn emote_pose(kind: u8, t: f32, def: &CarDef, tight: bool) -> Pose {
    if t <= 0.0 {
        return Pose::default();
    }
    match kind {
        SLEEP => doze(t, def),
        FIGHT => fight(t, def),
        DONUT => donut(t, tight),
        _ => dance(t, def.ladder.is_some()),
    }
}

/// Ses phares sont-ils allumés à ce moment-là ?
pub(crate) fn emote_lights(kind: u8, t: f32) -> bool {
    if t <= 0.0 {
        return true;
    }
    match kind {
        SLEEP => t < 0.5,
        FIGHT => t > BEATS || (t * 2.6).fract() < 0.55,
        DONUT => true,
        _ => t > BEATS || (t * 2.0).fract() < 0.6,
    }
}

/// Ce qu'on voit autour d'elle : (elle dort, force de la fumée et de la boue)
pub(crate) fn emote_effects(kind: u8, t: f32) -> EmoteFx {
    EmoteFx { asleep: kind == SLEEP && t > 1.0, burn: if kind == DONUT { window(t, 0.1, BEATS - 0.3, 0.4) } else { 0.0 } }
}

/// La danse de la victoire (la fin passée, elle se balance doucement)
fn dance(t: f32, ladder: bool) -> Pose {
    let mut p = Pose::default();
    // elle rebondit sur chaque temps
    let bounce = (t * PI).sin().abs();
    let still = window(t, -0.2, 7.8, 0.4);
    p.lift = 0.05 * (bounce - 0.4) * still;
    // temps 1 et 2 : elle se dandine, roues de gauche à droite
    let wiggle = window(t, 0.0, 2.1, 0.25);
    p.lean = 0.085 * (t * PI).sin() * wiggle;
    p.steer = 0.5 * (t * PI).sin() * wiggle;
    // temps 3 et 4 : un tour et demi sur place, roues arrière en feu
    let round = window(t, 2.0, 4.2, 0.35);
    p.turn = smooth((t - 2.0) / 2.1) * TAU * 1.5;
    p.lean += 0.07 * round;
    p.steer -= 0.55 * round;
    p.spin = [34.0 * round, 0.0];
    // temps 5 : elle s'accroupit, puis saute avec un tonneau ; échelle
    // sortie, une toupie à la place : elle toucherait le podium
    p.lift -= 0.09 * window(t, 4.05, 4.65, 0.22);
    let air = ((t - 4.6) / 1.25).clamp(0.0, 1.0);
    p.hop = VICTORY_JUMP.get() * 4.0 * air * (1.0 - air);
    let flip = smooth(air) * TAU * (VICTORY_JUMP.get() > 1.2) as u8 as f32;
    if ladder {
        p.turn += flip;
    } else {
        p.roll = flip;
    }
    // (réception : les ressorts s'écrasent)
    let land = t - 5.85;
    if land > 0.0 {
        p.lift -= 0.11 * (-land * 5.0).exp() * (land * 9.0).cos();
    }
    // temps 7 et 8 : elle se cabre et salue
    let up = window(t, 6.15, 7.75, 0.45);
    p.rear = up * (0.42 + 0.09 * ((t - 6.2) * TAU).sin());
    p.spin = [p.spin[0] + 20.0 * up, p.spin[1] + 26.0 * up];
    // elle termine de trois quarts, face à la caméra, et respire
    p.turn += smooth((t - 6.0) / 1.5) * PI;
    let after = smooth((t - BEATS) / 1.5);
    p.lift += 0.025 * (t * PI * 0.5).sin() * after;
    p.lean += 0.02 * (t * PI * 0.25).sin() * after;
    p.dive = -0.03 * (t * PI).sin() * wiggle + 0.06 * window(t, 7.6, 8.4, 0.3);
    p.ladder = smooth(t / 2.6);
    p
}

/// Dodo : elle s'affaisse, le nez bas, et respire. Elle ne se réveille pas.
fn doze(t: f32, def: &CarDef) -> Pose {
    // (le ventre et le nez ne touchent jamais le sol)
    let room = (def.body.bottom - 0.07).max(0.0);
    let (down, breath) = (smooth(t / 1.4), (t * PI * 0.5).sin());
    let nose = (room * 0.45 / -def.body.front).min(0.05);
    Pose {
        lift: (-(room * 0.3).min(0.06) + 0.028 * breath) * down,
        dive: -nose * down + 0.008 * breath * down,
        lean: 0.022 * down + 0.008 * (t * PI * 0.25).sin() * down,
        steer: 0.4 * down,
        ..default()
    }
}

/// Bagarre : le moteur rugit, puis elle bondit et pile, encore et encore
fn fight(t: f32, def: &CarDef) -> Pose {
    const FIRST: f32 = 1.3;
    const EACH: f32 = 0.95;
    const COUNT: f32 = 6.0;
    let mut p = Pose::default();
    // elle gronde sur place, l'arrière écrasé, les roues arrière qui patinent
    let roar = window(t, 0.0, FIRST + 0.2, 0.3);
    p.lift = 0.012 * (t * 41.0).sin() * roar;
    p.lean = 0.014 * (t * 33.0).sin() * roar;
    p.dive = 0.045 * roar;
    p.spin[0] = 30.0 * roar;
    // un bond : elle accélère, pile (le nez plonge), et recule d'un cran
    let push = |t: f32| {
        let x = (t - FIRST) / EACH;
        if !(0.0..COUNT).contains(&x) {
            return 0.0;
        }
        let x = x.fract();
        0.42 * if x < 0.36 { (x / 0.36).powf(1.6) } else { 1.0 - smooth((x - 0.5) / 0.5) }
    };
    let x = (t - FIRST) / EACH;
    if (0.0..COUNT).contains(&x) {
        let (n, x) = (x as u32, x.fract());
        p.push = push(t);
        p.dive += 0.05 * window(x, 0.0, 0.4, 0.12) - 0.075 * window(x, 0.33, 0.95, 0.12) * (1.0 - 0.5 * x);
        // (un coup d'œil d'un côté, puis de l'autre)
        let side = if n % 2 == 0 { 1.0 } else { -1.0 };
        p.steer = 0.35 * side * window(x, 0.0, 1.0, 0.25);
        p.lean += 0.04 * side * window(x, 0.3, 0.9, 0.15);
        // (m par temps, deux temps par seconde, tour de roue)
        let roll = (push(t + 0.01) - push(t - 0.01)) / 0.02 * 2.0 / 0.33;
        let braked = window(x, 0.36, 0.5, 0.03);
        p.spin = [roll * (1.0 - braked) + 24.0 * window(x, 0.0, 0.36, 0.08), roll * (1.0 - braked)];
    }
    let after = smooth((t - BEATS) / 1.5);
    p.lift += 0.02 * (t * PI).sin() * after;
    p.dive += 0.015 * (t * PI).cos() * after;
    // (les voitures basses plongent moins : le nez et l'arrière ne touchent
    // jamais le sol)
    let room = (def.body.bottom - 0.05).max(0.0) + p.lift.min(0.0);
    p.dive = p.dive.clamp(-(room / (-def.body.front + 0.1)).min(0.1), (room / (def.body.rear + 0.1)).min(0.1));
    p
}

/// Donut : deux tours, l'arrière qui chasse, roues braquées à l'envers
fn donut(t: f32, tight: bool) -> Pose {
    let mut p = Pose::default();
    let round = window(t, 0.0, BEATS - 0.2, 0.7);
    p.whirl = if tight {
        // (elle remue seulement l'arrière)
        0.13 * (t * PI * 0.5).sin() * round
    } else {
        smooth(t / (BEATS - 0.2)) * TAU * 2.0
    };
    p.lean = 0.075 * round + 0.012 * (t * 17.0).sin() * round;
    p.dive = 0.02 * round;
    p.lift = 0.012 * (t * 13.0).sin() * round;
    p.steer = -0.5 * round;
    p.spin = [34.0 * round, 0.0];
    let after = smooth((t - BEATS) / 1.5);
    p.lift += 0.025 * (t * PI * 0.5).sin() * after;
    p.lean += 0.02 * (t * PI * 0.25).sin() * after;
    p
}

/// Place du véhicule (roues comprises), puis de la caisse dans son repère :
/// aucun coin ne descend sous le sol
pub(crate) fn place(def: &CarDef, pose: &Pose, yaw: f32) -> (Transform, Transform) {
    let axle = Vec3::new(0.0, def.wheels.radius, def.wheels.rear_z);
    let middle = Vec3::Y * (def.body.bottom + def.roof.top) * 0.5;
    // cabrée autour de l'essieu arrière, puis vrille autour de son milieu
    let rear = Quat::from_rotation_x(pose.rear);
    let about = |c: Vec3, q: Quat| Transform::from_translation(c - q * c).with_rotation(q);
    let mut car = about(middle, Quat::from_rotation_z(pose.roll)) * about(axle, rear);
    let (b, r) = (&def.body, &def.roof);
    let mut low = f32::MAX;
    for x in [-1.0, 1.0] {
        for c in [
            Vec3::new(x * b.half_width, b.bottom, b.front),
            Vec3::new(x * b.half_width, b.bottom, b.rear),
            Vec3::new(x * b.half_width, b.top, b.front),
            Vec3::new(x * b.half_width, b.top, b.rear),
            Vec3::new(x * r.half_width, r.top, r.front),
            Vec3::new(x * r.half_width, r.top, r.rear),
        ] {
            low = low.min(car.transform_point(c).y - 0.02);
        }
        for z in [def.wheels.front_z, def.wheels.rear_z] {
            // (bas de la roue, quelle que soit la pente)
            let c = car.transform_point(Vec3::new(x * def.wheels.x, def.wheels.radius, z));
            low = low.min(c.y - def.wheels.radius);
        }
    }
    car.translation.y += pose.hop + (-low - pose.hop).max(0.0);
    let turn = Transform::from_rotation(Quat::from_rotation_y(yaw + pose.turn));
    let whirl = about(Vec3::Z * (b.front + b.rear) * 0.5, Quat::from_rotation_y(pose.whirl));
    let sprung = Quat::from_rotation_z(pose.lean) * Quat::from_rotation_x(pose.dive);
    let hip = Vec3::Y * def.wheels.radius;
    let body = Transform::from_translation(Vec3::Y * pose.lift + hip - sprung * hip).with_rotation(sprung);
    (turn * Transform::from_xyz(0.0, 0.0, -pose.push) * whirl * car, body)
}

/// Pose une voiture d'exposition et ses roues, `at` étant sa place au sol
pub(crate) fn pose_show_car<F: bevy::ecs::query::QueryFilter>(
    (def, pose, at, yaw): (&CarDef, &Pose, Transform, f32),
    dt: f32,
    tf: &mut Transform,
    children: &Children,
    wheels: &mut Query<(&Wheel, &mut WheelRot, &mut Transform), F>,
) {
    let (car, body) = place(def, pose, yaw);
    *tf = at * car * body;
    let back = Transform::from_matrix(body.compute_matrix().inverse());
    for c in children {
        let Ok((wheel, mut rot, mut tf)) = wheels.get_mut(*c) else { continue };
        let front = wheel.local_xz.y < 0.0;
        rot.spin = (rot.spin - pose.spin[front as usize] * dt).rem_euclid(TAU);
        let steer = if front { pose.steer } else { 0.0 };
        let planted = Transform::from_xyz(wheel.local_xz.x, wheel.base_y, wheel.local_xz.y).with_rotation(Quat::from_rotation_y(steer) * Quat::from_rotation_x(rot.spin) * rot.lying);
        *tf = back * planted;
    }
}

// ───────────────────────── En course ─────────────────────────

/// L'emote que joue la voiture d'un joueur d'ici
#[derive(Component)]
pub(crate) struct Emoting {
    pub(crate) kind: u8,
    /// Temps depuis qu'elle est arrêtée (s), et temps passé à freiner
    t: f32,
    slowing: f32,
    /// Elle a fini de freiner
    pub(crate) set: bool,
    /// Chemin fait depuis (m), et sens du bond (bagarre)
    along: f32,
    forth: bool,
    /// Commandes tenues à l'image précédente : seule une nouvelle l'arrête
    held: [bool; 4],
    hp: i32,
    lights: Option<bool>,
}

/// Commandes de l'emote à cette image (`speed` : m/s par rapport au sol)
fn drive_emote(me: &mut Emoting, speed: f32) -> VehicleControls {
    let mut c = VehicleControls::default();
    let t = me.t;
    match me.kind {
        DANCE => {
            // elle se dandine, roues à gauche puis à droite, en hochant du nez
            rock(me, &mut c, speed, 0.2);
            c.handbrake = c.throttle && t < 2.5;
            c.steer = if ((t + 0.16) / 0.32) as u32 % 2 == 0 { 1.0 } else { -1.0 };
        }
        FIGHT if t < 0.7 => (c.throttle, c.handbrake) = (true, true),
        FIGHT => rock(me, &mut c, speed, 0.45),
        DONUT => (c.throttle, c.handbrake, c.steer) = (true, true, 1.0),
        _ => c.handbrake = true,
    }
    c
}

/// Un bond de `reach` mètres, puis elle pile et revient
fn rock(me: &mut Emoting, c: &mut VehicleControls, speed: f32, reach: f32) {
    // (on prévoit le freinage : elle ne dépasse presque pas)
    let ahead = me.along + speed * speed.abs() / 40.0;
    if me.forth && ahead > reach {
        me.forth = false;
    } else if !me.forth && ahead < 0.0 {
        me.forth = true;
    }
    (c.throttle, c.brake) = (me.forth, !me.forth);
}

/// Touche « Emote » : la voiture freine, puis joue la sienne. Une nouvelle
/// commande du joueur, un choc ou un saut l'arrêtent.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn run_emotes(
    mut commands: Commands,
    time: Res<Time>,
    (usual, play, garage): (Res<Actions>, Res<LocalPlay>, Res<Garage>),
    (screen, chat, loading): (Res<State<AppState>>, Res<Chat>, Res<crate::ui::loading::Loading>),
    mut touch: ResMut<TouchState>,
    mut cars: Query<(Entity, &Seat, &mut VehicleControls, &VehicleBody, &SpinSpeed, &Health, &DrivenCar, &mut CarLights, &mut EmoteFx, Option<&mut Emoting>)>,
    // (essai de circuit : on les essaie toutes, l'une après l'autre)
    mut tried: Local<u8>,
) {
    let dt = time.delta_secs();
    let playing = *screen.get() == AppState::Playing && !chat.typing && !loading.on();
    let tapped = std::mem::take(&mut touch.emote);
    for (e, seat, mut c, body, rolling, health, car, mut lights, mut fx, emoting) in &mut cars {
        let actions = play.actions(&usual, seat.0);
        let speed = rolling.0;
        let held = [c.throttle, c.brake, c.handbrake, c.steer.abs() > 0.4];
        // (appui long sur une touche qui sert aussi à tourner : seulement à
        // l'arrêt, sinon on lancerait une emote en plein virage)
        let calm = speed.abs() < 3.0 && !held[..3].contains(&true);
        let asked = playing && (actions.just(Action::Emote) && (calm || !actions.emote_shared) || tapped && seat.0 == 0);
        let able = playing && !health.dead && !car.out && car.placed_as.is_some() && !body.flipped && body.no_wheel_time < 0.3;
        let Some(mut me) = emoting else {
            fx.set_if_neq(EmoteFx::default());
            if asked && able {
                let kind = if testing() {
                    *tried = *tried % EMOTES.len() as u8 + 1;
                    *tried
                } else {
                    garage.race_emote()
                };
                commands.entity(e).insert(Emoting { kind, t: 0.0, slowing: 0.0, set: false, along: 0.0, forth: true, held, hp: health.hp, lights: lights.wanted });
            }
            continue;
        };
        let new = (0..4).any(|k| held[k] && !me.held[k]) || c.use_item || c.detach || c.action;
        let late = me.slowing > 5.0 || me.kind != SLEEP && me.t > EMOTE_TIME.get();
        if asked || new || late || !able || health.hp < me.hp {
            #[cfg(feature = "banc")]
            println!("EMOTE {} finie : jouée {:.2} s, freinée {:.2} s, à {:.2} m (touche {asked}, commande {new}, durée {late}, empêchée {}, choc {})", me.kind, me.t, me.slowing, me.along, !able, health.hp < me.hp);
            lights.wanted = me.lights;
            fx.set_if_neq(EmoteFx::default());
            commands.entity(e).remove::<Emoting>();
            continue;
        }
        (me.held, me.hp) = (held, health.hp);
        if !me.set {
            me.slowing += dt;
            *c = VehicleControls { brake: speed > 1.0, throttle: speed < -1.0, handbrake: speed.abs() < 4.0, ..default() };
            me.set = speed.abs() < 0.6;
            continue;
        }
        me.t += dt;
        me.along += speed * dt;
        *c = drive_emote(&mut me, speed);
        let beat = me.t * 2.0;
        lights.set_if_neq(CarLights { wanted: Some(match me.kind {
            SLEEP => false,
            DONUT => me.lights.unwrap_or(true),
            _ => emote_lights(me.kind, beat.min(BEATS)),
        }) });
        fx.set_if_neq(EmoteFx { asleep: me.kind == SLEEP && me.t > 0.5, burn: (me.kind == DONUT) as u8 as f32 });
    }
}

/// L'emote de la voiture d'un autre joueur, d'après ce qu'il en dit
pub(crate) fn show_remote_emotes(screen: Res<State<AppState>>, mut cars: Query<(&RemoteMotion, &mut EmoteFx)>) {
    for (m, mut fx) in &mut cars {
        let on = *screen.get() != AppState::GameOver;
        fx.set_if_neq(EmoteFx { asleep: on && m.emote == SLEEP, burn: (on && m.emote == DONUT) as u8 as f32 });
    }
}

// ───────────────────────── Ce qu'on voit autour ─────────────────────────

/// Bulle, fumée et boue de l'emote en cours, pour toute voiture montrée
#[derive(Component, Default, Clone, Copy, PartialEq, Debug)]
pub(crate) struct EmoteFx {
    pub(crate) asleep: bool,
    /// Fumée des pneus et mottes de boue (0 à 1)
    pub(crate) burn: f32,
}

impl EmoteFx {
    /// Pour l'état réseau (0 : rien à montrer)
    pub(crate) fn wire(&self) -> u8 {
        if self.asleep { SLEEP } else if self.burn > 0.0 { DONUT } else { 0 }
    }
}

/// Bulle d'une voiture qui dort
#[derive(Component)]
pub(crate) struct Bubble;
/// Un des trois « Z »
#[derive(Component)]
pub(crate) struct Snore(u8);
/// Une motte lancée par un donut
#[derive(Component)]
pub(crate) struct Clod {
    vel: Vec3,
    floor: f32,
    age: f32,
    size: f32,
    /// Posée depuis (s)
    down: f32,
}

/// Maillages et matières des emotes
#[derive(Resource)]
pub(crate) struct EmoteKit {
    bubble: Handle<Mesh>,
    snore: Handle<Mesh>,
    ink: Handle<StandardMaterial>,
    clod: Handle<Mesh>,
    muds: [Handle<StandardMaterial>; 3],
}

const BUBBLE_VOXEL: f32 = 0.055;
/// Où arrive la queue de la bulle, dans sa grille
const TAIL: Vec2 = Vec2::new(-12.0, -16.0);

fn ink_of(r: u8, g: u8, b: u8) -> [f32; 3] {
    Color::srgb_u8(r, g, b).to_linear().to_f32_array_no_alpha()
}

/// La bulle de BD, face à +z : un nuage blanc cerné de noir, et deux ronds qui
/// descendent vers la voiture
fn bubble_cells() -> VoxelShape {
    const CLOUD: [(f32, f32, f32); 6] = [(-8.0, 0.0, 6.0), (-3.0, 3.0, 6.5), (4.0, 3.2, 6.6), (9.5, 0.3, 5.6), (4.5, -3.0, 5.4), (-3.0, -3.0, 5.6)];
    const DOTS: [(f32, f32, f32); 2] = [(-8.0, -10.5, 2.5), (-11.0, -14.5, 1.6)];
    let inside = |list: &[(f32, f32, f32)], x: i32, y: i32| list.iter().any(|(cx, cy, r)| Vec2::new(x as f32 - cx, y as f32 - cy).length() <= *r);
    let mut cells = VoxelShape::new();
    for x in -17..=17 {
        for y in -18..=12 {
            for list in [&CLOUD[..], &DOTS[..1], &DOTS[1..]] {
                if inside(list, x, y) {
                    let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| !inside(list, x + a, y + b));
                    cells.insert(IVec3::new(x, y, 0), if edge { ink_of(20, 22, 30) } else { ink_of(250, 250, 252) });
                }
            }
        }
    }
    cells
}

/// Un « Z » de cinq cases, assez épais pour dépasser des deux faces de la bulle
fn snore_cells() -> VoxelShape {
    drawing(&["#####", "   ##", "  ## ", " ##  ", "#####"], &[('#', ink_of(38, 62, 160))], 1)
}

/// Un dessin en lettres (une couleur par lettre), centré, face à +z
fn drawing(rows: &[&str], inks: &[(char, [f32; 3])], deep: i32) -> VoxelShape {
    let mut cells = VoxelShape::new();
    let high = rows.len() as i32;
    for (r, line) in rows.iter().enumerate() {
        let wide = line.chars().count() as i32;
        for (c, dot) in line.chars().enumerate() {
            if let Some((_, ink)) = inks.iter().find(|i| i.0 == dot) {
                for z in -deep..=deep {
                    cells.insert(IVec3::new(c as i32 - wide / 2, high / 2 - r as i32, z), *ink);
                }
            }
        }
    }
    cells
}

impl EmoteKit {
    fn new(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> Self {
        let mut mud = |r, g, b| materials.add(StandardMaterial { base_color: Color::srgb_u8(r, g, b), perceptual_roughness: 0.75, ..default() });
        let muds = [mud(74, 46, 26), mud(92, 60, 36), mud(54, 34, 20)];
        EmoteKit {
            bubble: meshes.add(voxels_mesh(&bubble_cells(), BUBBLE_VOXEL)),
            snore: meshes.add(voxels_mesh(&snore_cells(), BUBBLE_VOXEL)),
            ink: materials.add(StandardMaterial { unlit: true, ..default() }),
            clod: meshes.add(Cuboid::from_length(1.0)),
            muds,
        }
    }
}

/// La bulle des voitures qui dorment : au-dessus du toit, face à la caméra
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn sleep_bubbles(
    mut commands: Commands,
    time: Res<Time<Real>>,
    kit: Option<Res<EmoteKit>>,
    cars: Query<(Entity, &Transform, &CarModel, &CarLook, &EmoteFx), (Without<Bubble>, Without<Snore>, Without<PlayerView>)>,
    eyes: Query<&Transform, (With<PlayerView>, With<Camera3d>)>,
    mut bubbles: Query<(Entity, &Parent, &mut Transform), (With<Bubble>, Without<PlayerView>, Without<Snore>)>,
    mut snores: Query<(&Snore, &mut Transform), (Without<Bubble>, Without<PlayerView>)>,
) {
    let Some(kit) = kit else { return };
    let now = time.elapsed_secs();
    let mut shown: Vec<Entity> = Vec::new();
    for (e, parent, mut tf) in &mut bubbles {
        let Some((car, at, model, look, _)) = cars.get(parent.get()).ok().filter(|c| c.4.asleep) else {
            commands.entity(e).despawn_recursive();
            continue;
        };
        shown.push(car);
        let def = car_def(model.0);
        let root = Vec3::new(0.0, def.roof.top + if look.hat > 0 { 0.5 } else { 0.12 }, def.hat_place().z);
        // (écran partagé : vers le joueur le plus proche)
        let here = at.transform_point(root);
        let eye = eyes.iter().map(|t| t.translation).min_by(|a, b| a.distance(here).total_cmp(&b.distance(here))).unwrap_or(here + Vec3::Z);
        let flat = (eye - here).with_y((eye.y - here.y) * 0.4);
        let facing = Transform::default().looking_to(-flat.normalize_or(Vec3::Z), Vec3::Y).rotation;
        // elle grandit d'un coup, puis respire
        let grow = (tf.scale.x + time.delta_secs().min(0.05) * 5.0).min(1.0);
        let scale = grow * (1.0 + 0.025 * (now * PI).sin() * (grow >= 1.0) as u8 as f32);
        let local = at.rotation.inverse() * facing;
        *tf = Transform::from_translation(root - local * (TAIL.extend(0.0) * BUBBLE_VOXEL * scale)).with_rotation(local).with_scale(Vec3::splat(scale.max(0.01)));
    }
    for (e, _, _, _, _) in cars.iter().filter(|c| c.4.asleep && !shown.contains(&c.0)) {
        let skin = || (MeshMaterial3d(kit.ink.clone()), NotShadowCaster);
        let bubble = commands
            .spawn((Mesh3d(kit.bubble.clone()), skin(), Transform::from_scale(Vec3::splat(0.01)), Bubble))
            .with_children(|b| {
                for n in 0..3 {
                    b.spawn((Mesh3d(kit.snore.clone()), skin(), Transform::from_scale(Vec3::ZERO), Snore(n)));
                }
            })
            .id();
        commands.entity(e).add_child(bubble);
    }
    // les « Z » arrivent l'un après l'autre, de plus en plus grands, puis s'envolent
    for (n, mut tf) in &mut snores {
        let k = n.0 as f32;
        let x = (now / 2.4).fract() * 4.0 - k * 0.8;
        let pop = if x < 0.0 { 0.0 } else { smooth(x / 0.25) * (1.0 + 0.3 * window(x, 0.05, 0.4, 0.15)) } * smooth((3.9 - k * 0.8 - x) / 0.3);
        let at = [Vec2::new(-8.5, -2.2), Vec2::new(-1.8, 0.0), Vec2::new(6.8, 1.6)][n.0 as usize % 3];
        let float = Vec2::new(0.0, 0.35 * (now * 2.6 + k).sin());
        tf.translation = ((at + float) * BUBBLE_VOXEL).extend(0.0);
        tf.rotation = Quat::from_rotation_z(0.10 * (now * 2.0 + k * 1.3).sin() - 0.06);
        tf.scale = Vec3::ONE * [0.75, 1.0, 1.35][n.0 as usize % 3] * pop;
    }
}

/// Fumée des pneus et mottes de boue d'un donut d'emote. En course, la vraie
/// conduite fume déjà sur le dur, et lance sa boue sur la terre : on ajoute ce
/// qui manque, pour qu'il y ait toujours des deux
#[allow(clippy::type_complexity)]
pub(crate) fn donut_mess(
    time: Res<Time<Real>>,
    kit: Option<Res<EmoteKit>>,
    mut smoke: SmokeMaker,
    cars: Query<(Entity, &Transform, &CarModel, &EmoteFx, Has<DrivenCar>), Without<Clod>>,
    mut clods: Query<(Entity, &mut Clod, &mut Transform)>,
    (mut clocks, mut seed): (Local<HashMap<Entity, [f32; 2]>>, Local<u32>),
) {
    let Some(kit) = kit else { return };
    let dt = time.delta_secs().min(0.05);
    clocks.retain(|e, _| cars.get(*e).is_ok_and(|c| c.3.burn > 0.0));
    for (e, tf, model, fx, driven) in cars.iter().filter(|c| c.3.burn > 0.0) {
        let def = car_def(model.0);
        let clock = clocks.entry(e).or_default();
        let smoky = if driven { 0.9 * crate::fx::mud_lab::soils(tf.translation.xz()).1 } else { 1.0 };
        clock[0] += dt;
        clock[1] += dt * EMOTE_CLODS.get() * fx.burn;
        let wheel = |side: f32| tf.transform_point(Vec3::new(side * def.wheels.x, 0.2, def.wheels.rear_z + 0.3));
        let every = TIRE_SMOKE_INTERVAL.get().max(0.02);
        if clock[0] >= every {
            clock[0] = (clock[0] - every).min(every);
            for side in [-1.0_f32, 1.0] {
                let out = tf.rotation * Vec3::new(side * 1.2, 0.5, 1.2);
                smoke.puff(SmokeKind::Tire, wheel(side), out, EMOTE_SMOKE.get() * smoky * fx.burn);
            }
        }
        while clock[1] >= 1.0 {
            clock[1] -= 1.0;
            let mut r = || rand01(&mut seed);
            let side = if r() < 0.5 { -1.0 } else { 1.0 };
            let vel = tf.rotation * Vec3::new(side * (0.3 + 1.6 * r()), 1.8 + 2.4 * r(), 1.5 + 2.5 * r());
            let size = 0.05 + 0.09 * r();
            smoke.commands.spawn((
                Mesh3d(kit.clod.clone()),
                MeshMaterial3d(kit.muds[(r() * 2.99) as usize].clone()),
                Transform::from_translation(wheel(side)).with_scale(Vec3::splat(size)),
                Clod { vel, floor: tf.translation.y + size * 0.3, age: 0.0, size, down: 0.0 },
            ));
        }
    }
    for (e, mut c, mut tf) in &mut clods {
        c.age += dt;
        if c.down > 0.0 || (tf.translation.y <= c.floor && c.vel.y < 0.0) {
            // posée : elle s'étale, puis disparaît
            c.down += dt;
            tf.translation.y = c.floor;
            let k = (1.0 - (c.down - 1.2) / 0.6).clamp(0.0, 1.0);
            tf.scale = Vec3::new(1.3, 0.55, 1.3) * c.size * k;
            if k <= 0.0 || c.age > 8.0 {
                smoke.commands.entity(e).despawn();
            }
        } else {
            c.vel.y -= 9.81 * dt;
            tf.translation += c.vel * dt;
            tf.rotate_x(dt * 7.0);
        }
    }
}

// ───────────────────────── Images du Garage ─────────────────────────

/// L'image d'une emote (sa place dans `EMOTES`), dessinée case par case
pub(crate) fn emote_photo(n: usize) -> Vec<u8> {
    let (gold, cream, dark) = (ink_of(255, 196, 40), ink_of(255, 240, 190), ink_of(28, 32, 48));
    let (red, orange, white) = (ink_of(230, 44, 40), ink_of(255, 140, 30), ink_of(244, 246, 250));
    let cells = match n as u8 + 1 {
        SLEEP => {
            let mut cells = bubble_cells();
            for (at, k) in [(IVec2::new(-9, -2), 1), (IVec2::new(-2, 0), 1), (IVec2::new(7, 1), 2)] {
                for (c, ink) in snore_cells() {
                    for a in 0..k {
                        for b in 0..k {
                            cells.insert(IVec3::new(at.x + c.x * k + a, at.y + c.y * k + b, c.z), ink);
                        }
                    }
                }
            }
            cells
        }
        // un choc de BD : une étoile rouge, un éclair au milieu
        FIGHT => {
            let mut cells = VoxelShape::new();
            for x in -15..=15 {
                for y in -15..=15 {
                    let p = Vec2::new(x as f32, y as f32);
                    let a = p.y.atan2(p.x) / TAU * 10.0;
                    let tooth = 1.0 - 2.0 * (a - a.round()).abs();
                    let r = p.length();
                    if let Some(ink) = [(3.6, 3.0, gold), (8.5, 4.0, orange), (10.5, 5.0, red)].iter().find(|l| r < l.0 + l.1 * tooth).map(|l| l.2) {
                        cells.insert(IVec3::new(x, y, 0), ink);
                    }
                }
            }
            let bolt = ["     ##", "    ## ", "   ##  ", "  ###  ", " ##### ", "   ##  ", "  ##   ", " ##    ", " #     "];
            cells.extend(drawing(&bolt, &[('#', white)], 1));
            cells
        }
        // la trace ronde des pneus, et la fumée autour
        DONUT => {
            let mut cells = VoxelShape::new();
            for x in -15..=15 {
                for y in -15..=15 {
                    let p = Vec2::new(x as f32, y as f32);
                    let (r, a) = (p.length(), p.y.atan2(p.x));
                    let puff = 13.0 + 1.8 * (a * 7.0).sin();
                    if (6.2..8.6).contains(&r) || (9.8..11.4).contains(&r) {
                        cells.insert(IVec3::new(x, y, 1), if (a / TAU * 28.0).rem_euclid(1.0) < 0.62 { dark } else { ink_of(120, 84, 52) });
                    } else if r < puff && r > 4.0 {
                        cells.insert(IVec3::new(x, y, 0), if r > puff - 2.2 { ink_of(196, 202, 214) } else { white });
                    }
                }
            }
            cells
        }
        // deux croches dorées
        _ => {
            let note = [
                "      ########", "      ########", "      ##    ##", "      ##    ##", "      ##    ##", "      ##    ##", "   #####  ####", "  ###### #####", "  ###### #####", "   ####   ### ",
            ];
            let mut cells = drawing(&note, &[('#', gold)], 1);
            cells.extend(drawing(&["o  ", "ooo", "o  "], &[('o', cream)], 0).into_iter().map(|(c, ink)| (c + IVec3::new(-6, 5, 0), ink)));
            cells
        }
    };
    let paint = |c: [f32; 4], n: Vec3| [c[0], c[1], c[2]].map(|v| v * (0.5 + 0.5 * n.x.max(0.0)));
    photo(&[(voxels_mesh(&cells, 1.0), &paint)], Quat::from_rotation_y(FRAC_PI_2 - 0.22))
}

pub(crate) struct EmotePlugin;

impl Plugin for EmotePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, |mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>| {
            commands.insert_resource(EmoteKit::new(&mut meshes, &mut materials));
        })
        .add_systems(Update, run_emotes.after(GameSet::Input).before(GameSet::Physics))
        .add_systems(Update, show_remote_emotes.after(GameSet::NetReceive))
        .add_systems(Update, share_cheer.before(GameSet::NetReceive))
        .add_systems(Update, (sleep_bubbles, donut_mess).after(GameSet::Camera).after(booth::update_booths).before(volutes::update_volutes));
    }
}

/// Le salon annonce aux autres notre emote de victoire
fn share_cheer(garage: Res<Garage>, mut lobby: ResMut<Lobby>) {
    let mine = garage.cheer();
    if lobby.my_cheer != mine {
        lobby.my_cheer = mine;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Toutes les emotes, avec toutes les voitures : rien ne passe sous le
    /// sol, rien ne saute d'un coup, et elles finissent sur leurs roues
    #[test]
    fn every_car_plays_every_emote_above_the_ground() {
        for def in load_cars().0 {
            for (kind, tight) in (1..=EMOTES.len() as u8).flat_map(|k| [(k, false), (k, true)]) {
                let mut last: Option<Transform> = None;
                for k in 0..=1200 {
                    let t = k as f32 * 0.01;
                    let who = format!("{} joue {} à {t}", def.id, EMOTES[kind as usize - 1].id);
                    let pose = emote_pose(kind, t, &def, tight);
                    let (car, body) = place(&def, &pose, 0.3);
                    let all = car * body;
                    for x in [-1.0, 1.0] {
                        for z in [def.body.front, def.body.rear] {
                            for y in [def.body.bottom, def.body.top] {
                                let p = all.transform_point(Vec3::new(x * def.body.half_width, y, z));
                                assert!(p.y > -0.01, "{who} : {p}");
                                // (le podium et le plateau du Garage)
                                assert!(p.y > 0.3 || p.xz().length() < 3.15, "{who} : {p}");
                            }
                        }
                        for z in [def.wheels.front_z, def.wheels.rear_z] {
                            let p = car.transform_point(Vec3::new(x * def.wheels.x, def.wheels.radius, z));
                            assert!(p.y > def.wheels.radius - 0.01, "{who} : roue {p}");
                        }
                        // (la couronne : le tonneau passe la tête en bas)
                        let hat = def.hat_place();
                        let p = all.transform_point(hat + Vec3::new(x * 0.3, 0.45, 0.0));
                        assert!(p.y > 0.0, "{who} : couronne {p}");
                    }
                    if let Some(l) = last {
                        assert!(l.translation.distance(all.translation) < 0.2 && l.rotation.angle_between(all.rotation) < 0.2, "{who} : saut");
                    }
                    last = Some(all);
                }
                let end = place(&def, &emote_pose(kind, BEATS + 0.6, &def, tight), 0.0).0;
                assert!((end.rotation * Vec3::Y).y > 0.99 && end.translation.y.abs() < 0.03, "{} {kind}", def.id);
            }
        }
    }

    /// Serrée entre deux voisines (défilé sur deux colonnes), elle ne sort
    /// presque pas de sa place
    #[test]
    fn a_tight_donut_stays_in_its_lane() {
        for def in load_cars().0 {
            for k in 0..=900 {
                let (car, _) = place(&def, &emote_pose(DONUT, k as f32 * 0.01, &def, true), 0.0);
                for z in [def.body.front, def.body.rear] {
                    let p = car.transform_point(Vec3::new(def.body.half_width, 0.0, z));
                    assert!(p.x < 1.3, "{} : {p}", def.id);
                }
            }
        }
    }

    #[test]
    fn emotes_fit_in_the_network_state() {
        assert!(EMOTES.len() <= 7);
        for n in 1..=7u8 {
            // (tous les autres drapeaux allumés, modèle 3)
            let s: CarState = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1023.0 - 12.0 + STATE_EMOTE_STEP * n as f32, 0.0];
            assert_eq!(state_emote(&s), n);
            assert!(state_spinning(&s) && model_and_boost(&s).0 == 3, "{:?}", model_and_boost(&s));
        }
    }
}
