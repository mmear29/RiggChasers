//! Décors en vraie 3D autour du circuit, selon son ciel : la ville la nuit
//! (`city.rs`), le volcan (`lava.rs`), la lune (`moon.rs`), le grenier
//! (`attic.rs`), le Colisée (`colosseum.rs`), le lagon (`lagoon.rs`), le champ
//! de bataille (`war.rs`), la vallée en plein jour (`meadow.rs`), le Far West au
//! couchant (`western.rs`) et la cité volante (`skycity.rs`). La couleur unie
//! garde l'herbe seule.
//!
//! Rien ici ne touche au jeu : pas de collision, pas de changement de
//! conduite, rien en réseau. L'option graphique « Décor 3D » ne garde que le
//! sol du thème (et le lac de lave, ou l'eau du lagon).
//!
//! Nouveau décor : un `Theme`, son ciel (`SKIES`), son sol (`ground_texture`,
//! `ground_height`, `theme_palette`), et un fichier avec sa fonction `spawn`.

pub(crate) mod kit;
pub(crate) mod city;
#[allow(dead_code)] // (code produit par les dérivations de Bevy)
pub(crate) mod lava;
pub(crate) mod moon;
pub(crate) mod attic;
#[allow(dead_code)] // (code produit par les dérivations de Bevy)
pub(crate) mod colosseum;
#[allow(dead_code)] // (code produit par les dérivations de Bevy)
pub(crate) mod lagoon;
#[allow(dead_code)] // (code produit par les dérivations de Bevy)
pub(crate) mod war;
#[allow(dead_code)] // (code produit par les dérivations de Bevy)
pub(crate) mod war_sky;
pub(crate) mod war_flak;
pub(crate) mod nature;
pub(crate) mod meadow;
pub(crate) mod western;
#[allow(dead_code)] // (code produit par les dérivations de Bevy)
pub(crate) mod skycity;

use crate::*;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use kit::*;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub(crate) enum Theme {
    None,
    City,
    Lava,
    Moon,
    Attic,
    Colosseum,
    Lagoon,
    War,
    Meadow,
    West,
    Skycity,
}

static THEME: AtomicU8 = AtomicU8::new(0);

/// Le décor en cours (mis à jour à chaque image et à chaque circuit)
pub(crate) fn theme() -> Theme {
    match THEME.load(Ordering::Relaxed) {
        1 => Theme::City,
        2 => Theme::Lava,
        3 => Theme::Moon,
        4 => Theme::Attic,
        5 => Theme::Colosseum,
        6 => Theme::Lagoon,
        7 => Theme::War,
        8 => Theme::Meadow,
        9 => Theme::West,
        10 => Theme::Skycity,
        _ => Theme::None,
    }
}

/// Décors moins coûteux : toujours sur téléphone (même avec la config d'un
/// hôte sur PC), ou avec le réglage
pub(crate) fn light_scenery() -> bool {
    cfg!(target_os = "android") || LIGHT_SCENERY.get()
}

/// Images demandées par les décors : l'écran de chargement les attend
static IMAGES: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

/// Charge une image pour un décor. Tout décor passe par ici (un test le
/// vérifie) : l'écran de chargement attend alors l'image sans rien ajouter.
pub(crate) fn load_image(server: &AssetServer, file: &'static str, settings: impl Fn(&mut ImageLoaderSettings) + Send + Sync + 'static) -> Handle<Image> {
    if let Ok(mut list) = IMAGES.lock() {
        if !list.contains(&file) {
            list.push(file);
        }
    }
    server.load_with_settings(file, settings)
}

/// Une image de décor est encore en train d'arriver
pub(crate) fn images_arriving(server: &AssetServer) -> bool {
    let list = IMAGES.lock().map(|l| l.clone()).unwrap_or_default();
    list.iter().flat_map(|f| server.get_path_ids(*f)).any(|id| matches!(server.get_load_state(id), Some(bevy::asset::LoadState::Loading)))
}

pub(crate) fn refresh_theme() -> Theme {
    let t = match current_sky().map(|s| s.id) {
        Some("nuit") => Theme::City,
        Some("volcan") => Theme::Lava,
        Some("lune") => Theme::Moon,
        Some("grenier") => Theme::Attic,
        Some("colisee") => Theme::Colosseum,
        Some("lagon") => Theme::Lagoon,
        Some("apocalypse") => Theme::War,
        Some("jour") => Theme::Meadow,
        Some("couchant") => Theme::West,
        Some("alien") => Theme::Skycity,
        _ => Theme::None,
    };
    THEME.store(t as u8, Ordering::Relaxed);
    t
}

impl Theme {
    /// Terrain et décor fixe à l'éclairage simplifié (assets/shaders/decor.wgsl) ?
    /// (vérifié pour ces trois décors ; les autres comptent sur leurs lampes)
    pub(crate) fn simple(self) -> bool {
        light_scenery() && matches!(self, Theme::Meadow | Theme::West | Theme::Skycity)
    }
    /// Pas d'herbe ni d'arbres dans ce décor
    pub(crate) fn no_green(self) -> bool {
        matches!(self, Theme::Lava | Theme::Moon | Theme::Attic | Theme::Colosseum | Theme::Lagoon | Theme::War | Theme::West | Theme::Skycity)
    }
    /// Son sol a une image dessinée par `ground_texture` (sinon : herbe unie)
    fn drawn_ground(self) -> bool {
        self.no_green() || self == Theme::Meadow
    }
}

/// Couleurs du sol de la piste dans ce décor (zone verte, terre, asphalte,
/// zone rouge, ligne de départ, labouré, labouré mouillé), à la place des
/// réglages habituels
pub(crate) fn theme_palette(usual: [Vec3; 7]) -> [Vec3; 7] {
    let of = |k: &crate::config::knobs::KC| {
        let l = k.col().to_linear();
        Vec3::new(l.red, l.green, l.blue)
    };
    let (green, dirt, red) = match theme() {
        Theme::Lava => (of(&LAVA_SOIL), of(&LAVA_DIRT), of(&LAVA_RED)),
        Theme::Moon => (of(&MOON_SOIL), of(&MOON_DIRT), of(&MOON_RED)),
        Theme::Attic => (of(&ATTIC_SOIL), of(&ATTIC_DIRT), of(&ATTIC_RED)),
        Theme::Colosseum => (of(&COLISEE_SOIL), of(&COLISEE_DIRT), of(&COLISEE_RED)),
        Theme::Lagoon => (of(&LAGOON_SOIL), of(&LAGOON_DIRT), of(&LAGOON_RED)),
        Theme::War => (of(&WAR_SOIL), of(&WAR_DIRT), of(&WAR_RED)),
        Theme::West => (of(&WEST_SOIL), of(&WEST_DIRT), of(&WEST_RED)),
        Theme::Skycity => (of(&ALIEN_SOIL), of(&ALIEN_DIRT), of(&ALIEN_RED)),
        _ => return usual,
    };
    let paved = match theme() {
        Theme::Colosseum => of(&COLISEE_STONE),
        Theme::Lagoon => of(&LAGOON_STONE),
        Theme::War => of(&WAR_STONE),
        Theme::West => of(&WEST_STONE),
        Theme::Skycity => of(&ALIEN_STONE),
        _ => usual[2],
    };
    [green, dirt, paved, red, usual[4], dirt * 0.42, red * 0.35]
}

/// Couleurs du muret de la piste dans ce décor (briques, fondations)
pub(crate) fn theme_wall(usual: ([Vec3; 2], Vec3)) -> ([Vec3; 2], Vec3) {
    match theme() {
        // marbre et rouge antique
        Theme::Colosseum => ([rgb(0.62, 0.13, 0.09), rgb(0.93, 0.86, 0.74)], rgb(0.62, 0.50, 0.36)),
        // corail et blanc, comme les bouées
        Theme::Lagoon => ([rgb(0.98, 0.42, 0.34), rgb(0.99, 0.96, 0.88)], rgb(0.86, 0.76, 0.58)),
        // béton noirci et jaune de chantier usé
        Theme::War => ([rgb(0.74, 0.55, 0.14), rgb(0.27, 0.255, 0.24)], rgb(0.36, 0.33, 0.29)),
        // terre cuite et ivoire
        Theme::West => ([rgb(0.80, 0.34, 0.14), rgb(0.96, 0.86, 0.66)], rgb(0.52, 0.32, 0.20)),
        // métal turquoise et violet
        Theme::Skycity => ([rgb(0.10, 0.80, 0.78), rgb(0.46, 0.24, 0.80)], rgb(0.24, 0.18, 0.42)),
        _ => usual,
    }
}

/// Tout ce qui appartient au décor (refait seul quand il change)
#[derive(Component)]
pub(crate) struct SceneryEntity;

/// Ce qui bouge dans le décor. La place ne dépend que de l'heure du jeu :
/// tout s'arrête en pause, et rien ne dérive.
#[derive(Component, Clone)]
pub(crate) enum Mover {
    /// Voiture sur une rue en ligne droite : départ, sens, longueur, vitesse
    Street { from: Vec3, dir: Vec3, length: f32, start: f32, speed: f32 },
    /// Voiture qui fait le tour d'un rectangle (coins opposés), dans un sens
    /// ou dans l'autre
    Loop { lo: Vec2, hi: Vec2, start: f32, speed: f32 },
    /// Tourne sur place autour d'un axe (tours par seconde)
    Spin { axis: Vec3, base: Quat, speed: f32 },
    /// Nacelle : fait le tour de l'axe sans se pencher
    Cabin { hub: Vec3, side: Vec3, radius: f32, start: f32, speed: f32 },
    /// Étincelle qui monte du lac, ou poussière qui flotte
    Mote { from: Vec3, rise: f32, sway: f32, speed: f32, seed: f32, size: f32 },
    /// Goutte projetée en l'air, qui retombe
    Drop { from: Vec3, vel: Vec3, every: f32, seed: f32, size: f32 },
    /// Se balance au bout d'un fil accroché en `hook`
    Swing { hook: Vec3, long: f32, angle: f32, speed: f32 },
    /// Bonds lents, comme sur la lune
    Hop { from: Vec3, height: f32, every: f32, seed: f32 },
    /// Étoile filante : une fois par période, à un moment et à un endroit du
    /// ciel tirés au sort ; invisible le reste du temps
    Meteor { center: Vec2, every: f32, seed: i32 },
    /// Gladiateur : avance, frappe et recule, tourné vers `face`
    Duel { from: Vec3, face: Vec3, seed: f32 },
    /// Palmes que le vent balance (réglage `LAGOON_WIND`)
    Sway { base: Quat, seed: f32 },
    /// Posé sur l'eau ou suspendu en l'air : se dandine, et tourne lentement
    /// en rond s'il dérive (rayon `drift`)
    Float { from: Vec3, yaw: f32, drift: f32, seed: f32 },
    /// Voilier qui fait le tour d'un rectangle, penché par le vent
    Sail { lo: Vec2, hi: Vec2, y: f32, start: f32, speed: f32 },
    /// Vol en cercle, penché dans le virage ; `flap` : battement d'ailes
    Glide { center: Vec2, radius: f32, y: f32, start: f32, speed: f32, flap: f32 },
    /// Patte ou nageoire : balance d'avant en arrière (pas par seconde)
    Stride { angle: f32, speed: f32, phase: f32 },
    /// Tête qui se baisse puis se relève (radians, négatif : vers le bas)
    Nod { low: f32, high: f32, every: f32, seed: f32 },
    /// Bouffée (fumée, poussière) : s'éloigne en grossissant, puis s'efface
    Puff { from: Vec3, drift: Vec3, speed: f32, seed: f32, size: f32 },
    /// Train d'un tunnel à l'autre : parcourt `length` mètres, disparaît
    /// `gap` mètres (dans la montagne), puis repart du début
    Rail { from: Vec3, dir: Vec3, length: f32, gap: f32, start: f32, speed: f32 },
    /// Papillon, luciole : va et vient au hasard autour d'un point ; `flap` :
    /// ses ailes battent, sinon il s'allume et s'éteint
    Flutter { center: Vec3, radius: f32, speed: f32, seed: f32, size: f32, flap: bool },
    /// Méduse du ciel : se contracte pour monter, puis redescend
    Pulse { from: Vec3, drift: f32, every: f32, seed: f32, size: f32 },
    /// Sort de son trou, regarde, et y retourne
    Peek { from: Vec3, height: f32, every: f32, seed: f32 },
    /// Bond hors de l'eau (dauphin), une fois par période
    Leap { from: Vec3, dir: Vec3, length: f32, height: f32, time: f32, every: f32, seed: f32 },
}

/// Force du vent dans les feuillages de ce décor
fn breeze() -> f32 {
    match theme() {
        Theme::Meadow => MEADOW_WIND.get(),
        Theme::West => WEST_WIND.get(),
        Theme::Skycity => 1.0,
        _ => LAGOON_WIND.get(),
    }
}

pub(crate) fn animate_scenery(time: Res<Time>, mut q: Query<(&Mover, &mut Transform)>) {
    let t = time.elapsed_secs_wrapped();
    let wind = breeze();
    for (m, mut tf) in &mut q {
        match m {
            Mover::Street { from, dir, length, start, speed } => {
                tf.translation = *from + *dir * (start + speed * t).rem_euclid(*length);
            }
            Mover::Loop { lo, hi, start, speed } => {
                let (p, d) = on_loop(*lo, *hi, start + speed * t);
                let d = d * speed.signum();
                tf.translation = Vec3::new(p.x, tf.translation.y, p.y);
                tf.rotation = Quat::from_rotation_y((-d.x).atan2(-d.y));
            }
            Mover::Spin { axis, base, speed } => {
                tf.rotation = Quat::from_axis_angle(*axis, (t * speed).fract() * TAU) * *base;
            }
            Mover::Cabin { hub, side, radius, start, speed } => {
                let a = (start + speed * t).fract() * TAU;
                tf.translation = *hub + (*side * a.sin() + Vec3::Y * a.cos()) * *radius;
            }
            Mover::Mote { from, rise, sway, speed, seed, size } => {
                let k = (t * speed + seed).fract();
                let drift = Vec3::new((k * 9.0 + seed * 40.0).sin(), 0.0, (k * 7.0 + seed * 90.0).cos()) * *sway;
                tf.translation = *from + drift + Vec3::Y * (k * rise);
                tf.scale = Vec3::splat(size * (k * 12.0).min((1.0 - k) * 4.0).clamp(0.0, 1.0));
            }
            Mover::Drop { from, vel, every, seed, size } => {
                let s = (t / every + seed).fract() * every;
                tf.translation = *from + *vel * s - Vec3::Y * (6.0 * s * s);
                // (retombée dans la lave : plus rien jusqu'au jet suivant)
                tf.scale = Vec3::splat(if s * 6.0 < vel.y { size * (1.0 - 0.5 * s * 6.0 / vel.y) } else { 0.0 });
            }
            Mover::Swing { hook, long, angle, speed } => {
                let a = (t * speed).sin() * angle;
                tf.translation = *hook + Vec3::new(a.sin(), -a.cos(), 0.0) * *long;
                tf.rotation = Quat::from_rotation_z(a);
            }
            Mover::Hop { from, height, every, seed } => {
                let k = (t / every + seed).fract();
                tf.translation = *from + Vec3::Y * (4.0 * k * (1.0 - k) * height);
            }
            Mover::Duel { from, face, seed } => {
                let a = t * 2.6 + seed * TAU;
                let lunge = a.sin().max(0.0).powi(3);
                let guard = (t * 0.7 + seed * 9.0).sin();
                tf.translation = *from + *face * (lunge * 0.55) + face.cross(Vec3::Y) * (guard * 0.25) + Vec3::Y * ((a * 2.0).sin().abs() * 0.06);
                tf.rotation = Quat::from_rotation_y(face.x.atan2(face.z) + 0.35 * guard) * Quat::from_rotation_x(0.38 * lunge);
            }
            Mover::Sway { base, seed } => {
                // (les rafales traversent le décor : voisins presque ensemble)
                let a = t * 1.25 - (tf.translation.x + tf.translation.z) * 0.045 + seed * 1.6;
                let push = (0.035 + 0.055 * (0.5 + 0.5 * a.sin()) + 0.018 * (t * 4.1 + seed * TAU).sin()) * wind;
                tf.rotation = Quat::from_axis_angle(Vec3::new(0.7, 0.0, -0.714), push) * *base;
            }
            Mover::Float { from, yaw, drift, seed } => {
                let a = seed * TAU + t * 0.4 / drift.max(1.0);
                let heave = 0.07 * (t * 0.8).sin() + 0.05 * (t * 1.1 + seed * 30.0).sin() + drift * 0.03 * (t * 0.35 + seed * 9.0).sin();
                tf.translation = *from + Vec3::new(a.cos() * drift, heave, a.sin() * drift);
                let turn = if *drift > 0.0 { PI - a } else { yaw + 0.10 * (t * 0.23 + seed * 50.0).sin() };
                tf.rotation = Quat::from_rotation_y(turn) * Quat::from_rotation_z(0.05 * (t * 1.05 + seed * 40.0).sin()) * Quat::from_rotation_x(0.035 * (t * 0.85 + seed * 20.0).sin());
            }
            Mover::Sail { lo, hi, y, start, speed } => {
                let (p, d) = on_loop(*lo, *hi, start + speed * t);
                let d = d * speed.signum();
                tf.translation = Vec3::new(p.x, y + 0.08 * (t * 0.9 + start).sin(), p.y);
                tf.rotation = Quat::from_rotation_y((-d.x).atan2(-d.y)) * Quat::from_rotation_z(0.10 + 0.05 * (t * 0.8 + start).sin()) * Quat::from_rotation_x(0.03 * (t * 1.2 + start).sin());
            }
            Mover::Glide { center, radius, y, start, speed, flap } => {
                let a = (start + speed * t / (TAU * radius)).fract() * TAU;
                let way = speed.signum();
                tf.translation = Vec3::new(center.x + a.cos() * radius, y + 1.6 * (t * 0.31 + start * 20.0).sin(), center.y + a.sin() * radius);
                tf.rotation = Quat::from_rotation_y((a.sin() * way).atan2(-a.cos() * way)) * Quat::from_rotation_z(-0.30 * way);
                if *flap > 0.0 {
                    // quelques battements, puis elle plane
                    let beat = ((t * 0.21 + start * 7.0).sin() * 3.0).clamp(0.0, 1.0);
                    tf.scale.y = tf.scale.x * (0.55 + beat * flap * 0.95 * (t * 9.0 + start * 60.0).sin());
                }
            }
            Mover::Stride { angle, speed, phase } => {
                tf.rotation = Quat::from_rotation_x((t * speed * TAU + phase).sin() * angle);
            }
            Mover::Nod { low, high, every, seed } => {
                // (elle reste un moment en bas, un moment en haut)
                let k = (0.5 + 0.9 * (t / every * TAU + seed * TAU).sin()).clamp(0.0, 1.0);
                tf.rotation = Quat::from_rotation_x(low.lerp(*high, k * k * (3.0 - 2.0 * k)));
            }
            Mover::Puff { from, drift, speed, seed, size } => {
                let k = (t * speed + seed).fract();
                let out = k * (2.0 - k);
                tf.translation = *from + Vec3::new(drift.x * out, drift.y * k, drift.z * out) + Vec3::X * (0.25 * size * (k * 8.0 + seed * 40.0).sin());
                tf.scale = Vec3::splat(size * (0.35 + 0.9 * out) * ((1.0 - k) * 3.0).min(1.0));
            }
            Mover::Rail { from, dir, length, gap, start, speed } => {
                let s = (start + speed * t).rem_euclid(length + gap);
                tf.translation = *from + *dir * s;
                tf.scale = if s < *length { Vec3::ONE } else { Vec3::ZERO };
            }
            Mover::Flutter { center, radius, speed, seed, size, flap } => {
                let (a, s) = (t * speed, seed * 50.0);
                let at = |a: f32| Vec3::new((a * 0.61 + s).sin() + 0.4 * (a * 1.73 + s * 2.0).sin(), 0.30 * (a * 2.3 + s).sin() + 0.16 * (a * 5.1 + s).sin(), (a * 0.47 + s * 3.0).cos() + 0.4 * (a * 1.39 + s).cos()) * *radius;
                tf.translation = *center + at(a);
                if *flap {
                    let d = at(a + 0.05) - at(a);
                    tf.rotation = Quat::from_rotation_y((-d.x).atan2(-d.z));
                    tf.scale = Vec3::new(size * (0.18 + 0.82 * (t * 15.0 + s).sin().abs()), *size, *size);
                } else {
                    tf.scale = Vec3::splat(size * (0.5 + 1.1 * (t * 1.3 + s).sin()).clamp(0.0, 1.0));
                }
            }
            Mover::Pulse { from, drift, every, seed, size } => {
                let k = (t / every + seed).fract();
                // (contraction brève, puis elle s'étale en ralentissant)
                let squeeze = if k < 0.28 { (k / 0.28 * PI).sin() } else { 0.0 };
                let a = seed * TAU + t * 0.05;
                let lift = (t * 0.17 + seed * 30.0).sin() * 3.0 + 0.8 * (k * PI).sin();
                tf.translation = *from + Vec3::new(a.cos() * drift, lift, a.sin() * drift);
                tf.scale = Vec3::new(1.0 - 0.20 * squeeze, 1.0 + 0.24 * squeeze, 1.0 - 0.20 * squeeze) * *size;
                tf.rotation = Quat::from_rotation_y(a) * Quat::from_rotation_x(0.12 * (t * 0.4 + seed * 9.0).sin());
            }
            Mover::Peek { from, height, every, seed } => {
                let k = (t / every + seed).fract();
                let up = ((k * 9.0).min((0.62 - k) * 14.0)).clamp(0.0, 1.0);
                tf.translation = *from + Vec3::Y * (up * height);
                // (il se tourne d'un coup, à droite, à gauche)
                let look = ((k * 6.0).floor() * 2.4 + seed * 40.0).sin();
                tf.rotation = Quat::from_rotation_y(seed * TAU + look * 0.9);
            }
            Mover::Leap { from, dir, length, height, time, every, seed } => {
                let k = (t / every + seed).fract() * every / time;
                if k >= 1.0 {
                    // (sous l'eau, bien au fond)
                    tf.translation = *from - Vec3::Y * 40.0;
                    continue;
                }
                tf.translation = *from + *dir * (k * length) + Vec3::Y * (4.0 * k * (1.0 - k) * (height + 1.0) - 1.0);
                let climb = (4.0 * (height + 1.0) * (1.0 - 2.0 * k)).atan2(*length) * 0.6;
                tf.rotation = Quat::from_rotation_y((-dir.x).atan2(-dir.z)) * Quat::from_rotation_x(climb);
            }
            Mover::Meteor { center, every, seed } => {
                const LAST: f32 = 1.3;
                let turn = (t / every).floor();
                let n = turn as i32;
                let k = (t - turn * every - dice(n, *seed, 1) * (every - LAST).max(0.0)) / LAST;
                if !(0.0..1.0).contains(&k) {
                    tf.scale = Vec3::ZERO;
                    continue;
                }
                let (az, el) = (dice(n, *seed, 2) * TAU, (14.0 + 20.0 * dice(n, *seed, 3)).to_radians());
                let side = if dice(n, *seed, 4) < 0.5 { -1.0 } else { 1.0 };
                let dir = Vec3::new(az.cos() * side, -0.28, -az.sin() * side).normalize();
                let start = Vec3::new(center.x, 0.0, center.y) + Vec3::new(az.sin() * el.cos(), el.sin(), az.cos() * el.cos()) * 420.0;
                *tf = Transform::from_translation(start + dir * ((k - 0.5) * 230.0)).looking_to(dir, Vec3::Y);
                tf.scale = Vec3::splat((k * 6.0).min((1.0 - k) * 3.0).min(1.0));
            }
        }
    }
}

/// Point d'un tour de rectangle aux coins arrondis, à `s` mètres du départ,
/// et sens de la marche
fn on_loop(lo: Vec2, hi: Vec2, s: f32) -> (Vec2, Vec2) {
    let r = 7.0_f32.min((hi - lo).min_element() * 0.4);
    let (w, h) = (hi.x - lo.x - 2.0 * r, hi.y - lo.y - 2.0 * r);
    let arc = r * FRAC_PI_2;
    let mut s = s.rem_euclid(2.0 * (w + h) + 4.0 * arc);
    let sides = [
        (Vec2::new(lo.x + r, lo.y), Vec2::X, w),
        (Vec2::new(hi.x, lo.y + r), Vec2::Y, h),
        (Vec2::new(hi.x - r, hi.y), Vec2::NEG_X, w),
        (Vec2::new(lo.x, hi.y - r), Vec2::NEG_Y, h),
    ];
    for (from, d, len) in sides {
        if s < len {
            return (from + d * s, d);
        }
        s -= len;
        if s < arc {
            let turn = Vec2::new(-d.y, d.x); // vers la droite de la marche, ici vers l'intérieur
            let (sin, cos) = (s / r).sin_cos();
            return (from + d * (len + r * sin) + turn * (r * (1.0 - cos)), d * cos + turn * sin);
        }
        s -= arc;
    }
    (sides[0].0, Vec2::X)
}

/// Éclairage simplifié (assets/shaders/decor.wgsl) : soleil, lumière
/// ambiante, creux et brume
#[derive(Asset, bevy::render::render_resource::AsBindGroup, TypePath, Clone, Debug, Default)]
pub(crate) struct SimpleExt {
    /// (réservé : une matière doit avoir au moins une valeur)
    #[uniform(100)]
    spare: Vec4,
}

impl bevy::pbr::MaterialExtension for SimpleExt {
    fn fragment_shader() -> bevy::render::render_resource::ShaderRef {
        "shaders/decor.wgsl".into()
    }
}

pub(crate) type SimpleMaterial = bevy::pbr::ExtendedMaterial<StandardMaterial, SimpleExt>;

#[derive(Clone)]
pub(crate) struct SceneryMats {
    pub(crate) lit: Handle<StandardMaterial>,
    /// Comme `lit`, mais invisible par l'arrière : un toit ou un mur que la
    /// caméra traverse en descendant du ciel, au départ
    pub(crate) inside: Handle<StandardMaterial>,
    pub(crate) bright: Handle<StandardMaterial>,
    pub(crate) glow: Handle<StandardMaterial>,
    /// Sans éclairage et sans halo : un nuage
    pub(crate) flat: Handle<StandardMaterial>,
    /// Comme `lit`, bien moins cher : le décor fixe allégé
    pub(crate) simple: Handle<SimpleMaterial>,
    /// Eau calme : lisse, elle reflète le ciel
    pub(crate) water: Handle<StandardMaterial>,
}

/// De quoi poser le décor dans la scène
pub(crate) struct Maker<'a, 'w, 's> {
    pub(crate) commands: &'a mut Commands<'w, 's>,
    pub(crate) meshes: &'a mut Assets<Mesh>,
    pub(crate) lavas: &'a mut Assets<lava::LavaMaterial>,
    pub(crate) crowds: &'a mut Assets<colosseum::CrowdMaterial>,
    pub(crate) seas: &'a mut Assets<lagoon::SeaMaterial>,
    pub(crate) clouds: &'a mut Assets<skycity::CloudMaterial>,
    pub(crate) mats: SceneryMats,
    pub(crate) lay: std::sync::Arc<TrackLayout>,
}

impl Maker<'_, '_, '_> {
    pub(crate) fn lamp(&mut self, l: &Lamp) {
        let color = Color::linear_rgb(l.color.x, l.color.y, l.color.z);
        let light = PointLight { color, intensity: l.power * 1000.0 * SCENERY_LIGHT.get(), range: l.range, radius: 0.4, shadows_enabled: false, ..default() };
        self.commands.spawn((light, Transform::from_translation(l.at), SceneryEntity, CircuitEntity));
    }
    /// Un maillage qui bouge (ou non)
    pub(crate) fn part(&mut self, mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, tf: Transform, mover: Option<Mover>) -> Entity {
        let mut e = self.commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), tf, bevy::pbr::NotShadowCaster, SceneryEntity, CircuitEntity));
        if let Some(m) = mover {
            e.insert(m);
        }
        e.id()
    }
    /// Endroits libres autour de la piste, pour des objets de rayon `r` :
    /// `far` mètres au plus des bords du circuit, écartés les uns des autres
    pub(crate) fn free_spots(&self, count: usize, r: f32, far: f32, salt: i32, taken: &mut Vec<(Vec2, f32)>) -> Vec<Vec2> {
        let (lo, hi) = (self.lay.bounds.0 - Vec2::splat(far), self.lay.bounds.1 + Vec2::splat(far));
        let mut out = Vec::new();
        for k in 0..count as i32 * 40 {
            if out.len() >= count {
                break;
            }
            let p = lo + (hi - lo) * Vec2::new(dice(k, 1, salt), dice(k, 2, salt));
            if self.lay.edge_distance(p) < r + 5.0 || taken.iter().any(|(q, s)| q.distance(p) < r + s) {
                continue;
            }
            taken.push((p, r));
            out.push(p);
        }
        out
    }
}

/// Hauteur du sol hors de la piste, dans ce décor
pub(crate) fn ground_height(theme: Theme, lay: &TrackLayout, p: Vec2) -> f32 {
    let usual = outside_height(lay, p);
    if theme == Theme::Lagoon {
        return lagoon::beach(lay, p, usual);
    }
    if theme == Theme::War {
        return war::ground(lay, p, usual);
    }
    if theme == Theme::Skycity {
        return skycity::ground(lay, p, usual);
    }
    if !matches!(theme, Theme::Lava | Theme::Moon) {
        return usual;
    }
    let e = lay.edge_distance(p) - 0.6;
    if e <= 0.0 {
        return usual;
    }
    let smooth = |a: f32, b: f32| {
        let t = ((e - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    match theme {
        Theme::Lava => {
            // une berge de roche, puis la lave
            let bank = -0.45 + 0.7 * noise(p, 3.0, 5);
            let bank = usual.lerp(bank, smooth(0.0, 3.0));
            bank.lerp(LAVA_FLOOR, smooth(LAVA_SHORE.get(), LAVA_SHORE.get() + 5.0))
        }
        _ => usual + (moon::relief(lay, p) - usual) * smooth(0.0, 9.0),
    }
}

pub(crate) const LAVA_FLOOR: f32 = -5.0;

/// Texture du sol autour de la piste, dessinée ici : planches, poussière de
/// lune ou roche, en gros pixels. Renvoie l'image et la taille d'un carreau (m).
pub(crate) fn ground_texture(theme: Theme) -> (Image, f32) {
    const N: u32 = 256;
    let tile = match theme {
        Theme::Attic => 48.0,
        Theme::Moon => 26.0,
        Theme::Colosseum => 22.0,
        Theme::Lagoon => 18.0,
        Theme::War | Theme::Meadow | Theme::West => 24.0,
        Theme::Skycity => skycity::PLATES,
        _ => 20.0,
    };
    let lawn = {
        let l = OUTER_GRASS_COLOR.col().to_srgba();
        Vec3::new(l.red, l.green, l.blue)
    };
    let mut data = Vec::with_capacity((N * N * 4) as usize * 4 / 3 + 16);
    // (le bruit se raccorde d'un carreau à l'autre)
    let ring = |x: i32, y: i32, cells: i32, salt: i32| {
        let step = N as i32 / cells;
        let (i, j) = (x.div_euclid(step), y.div_euclid(step));
        let (fx, fy) = (x.rem_euclid(step) as f32 / step as f32, y.rem_euclid(step) as f32 / step as f32);
        let at = |a: i32, b: i32| dice((i + a).rem_euclid(cells), (j + b).rem_euclid(cells), salt);
        at(0, 0).lerp(at(1, 0), fx).lerp(at(0, 1).lerp(at(1, 1), fx), fy)
    };
    for y in 0..N as i32 {
        for x in 0..N as i32 {
            let grain = dice(x, y, 3);
            let c = match theme {
                Theme::Attic => {
                    // 8 lames de 6 m, coupées en quinconce
                    let row = y / 32;
                    let cut = (dice(row, 0, 8) * 256.0) as i32;
                    let along = (x + cut).rem_euclid(256);
                    let board = along / 128;
                    let tone = 0.80 + 0.32 * dice(row, board, 9);
                    let veins = ring(x, y * 8, 16, 20 + row) * 0.5 + ring(x * 2, y * 16, 32, 40 + row) * 0.5;
                    let edge = y % 32 == 0 || along % 128 == 0;
                    let nail = (along % 128 == 4 || along % 128 == 123) && (y % 32 == 7 || y % 32 == 24);
                    let k = if edge { 0.30 } else if nail { 0.42 } else { tone * (0.80 + 0.28 * veins + 0.05 * grain) };
                    Vec3::new(0.60, 0.40, 0.235) * k
                }
                Theme::Moon => {
                    let k = 0.74 + 0.22 * ring(x, y, 8, 1) + 0.16 * ring(x, y, 32, 2) + 0.07 * grain;
                    // petits cratères
                    let mut k = k;
                    for n in 0..9 {
                        let c = Vec2::new(dice(n, 1, 30), dice(n, 2, 30)) * N as f32;
                        let r = 5.0 + 14.0 * dice(n, 3, 30).powi(2);
                        let d = (Vec2::new(x as f32, y as f32) - c + 384.0).rem_euclid(Vec2::splat(256.0)) - 128.0;
                        let q = d.length() / r;
                        if q < 1.0 {
                            k *= 0.80 + 0.12 * (d.x + d.y) / r;
                        } else if q < 1.35 {
                            k *= 1.12;
                        }
                    }
                    Vec3::new(0.52, 0.52, 0.55) * k
                }
                Theme::Colosseum => {
                    // sable ratissé, cailloux et traces plus sombres
                    let k = 0.80 + 0.20 * ring(x, y, 8, 1) + 0.12 * ring(x, y, 32, 2) + 0.07 * grain;
                    let wave = (y as f32 + 7.0 * ring(x, 0, 8, 5)).rem_euclid(8.0) < 1.6;
                    let pebble = dice(x / 2, y / 2, 6) > 0.985;
                    let k = if pebble { k * 0.72 } else if wave { k * 0.91 } else { k };
                    Vec3::new(0.80, 0.63, 0.41) * k
                }
                Theme::Lagoon => {
                    // sable fin : rides du vent, coquillages, brins d'algue
                    let k = 0.90 + 0.10 * ring(x, y, 8, 1) + 0.07 * ring(x, y, 32, 2) + 0.05 * grain;
                    let wave = (y as f32 + 11.0 * ring(x, y / 4, 8, 5)).rem_euclid(10.0) < 2.0;
                    let bit = dice(x / 2, y / 2, 6);
                    if bit > 0.9965 {
                        Vec3::new(1.0, 0.72, 0.66)
                    } else if bit > 0.993 {
                        Vec3::new(1.0, 0.98, 0.94)
                    } else {
                        Vec3::new(0.95, 0.86, 0.68) * if wave { k * 0.95 } else { k }
                    }
                }
                Theme::War => {
                    // boue séchée, gravats, plaques d'asphalte et ornières
                    let k = 0.62 + 0.34 * ring(x, y, 8, 1) + 0.20 * ring(x, y, 32, 2) + 0.10 * grain;
                    let slab = ring(x, y, 32, 3) > 0.66;
                    let crack = (ring(x, y, 32, 4) - 0.5).abs() < 0.025;
                    let rut = (x as f32 + 9.0 * ring(x / 4, y, 8, 5)).rem_euclid(64.0) < 5.0 && y % 6 < 4;
                    let bit = dice(x / 2, y / 2, 6);
                    let c = if slab { Vec3::new(0.225, 0.215, 0.205) } else { Vec3::new(0.295, 0.255, 0.205) };
                    if bit > 0.985 {
                        Vec3::new(0.52, 0.47, 0.39) * k
                    } else if bit < 0.006 {
                        Vec3::new(0.30, 0.17, 0.11) * k
                    } else {
                        c * if crack || rut { k * 0.62 } else { k }
                    }
                }
                Theme::Meadow => {
                    // pré : touffes plus sombres, trèfle, brins secs
                    let k = 0.86 + 0.22 * ring(x, y, 8, 1) + 0.16 * ring(x, y, 32, 2) + 0.10 * grain;
                    let bit = dice(x / 2, y / 2, 6);
                    let clover = ring(x, y, 16, 4) > 0.70;
                    let c = if clover { lawn * Vec3::new(0.80, 0.92, 0.95) } else { lawn };
                    if bit > 0.990 {
                        c * k + Vec3::new(0.16, 0.12, 0.0)
                    } else if bit < 0.03 {
                        c * k * 0.84
                    } else {
                        c * k
                    }
                }
                Theme::West => {
                    // sable orangé ridé par le vent, terre rouge craquelée, cailloux
                    let k = 0.76 + 0.24 * ring(x, y, 8, 1) + 0.14 * ring(x, y, 32, 2) + 0.08 * grain;
                    let wave = (y as f32 + 10.0 * ring(x, y / 4, 8, 5)).rem_euclid(12.0) < 2.5;
                    let bare = ring(x, y, 16, 3) * 0.7 + ring(x, y, 64, 7) * 0.3;
                    let crack = (ring(x, y, 32, 4) - 0.5).abs() < 0.03;
                    let bit = dice(x / 2, y / 2, 6);
                    if bare > 0.60 {
                        Vec3::new(0.66, 0.31, 0.17) * if crack { k * 0.68 } else { k }
                    } else if bit < 0.012 {
                        Vec3::new(0.52, 0.34, 0.24) * k
                    } else {
                        Vec3::new(0.86, 0.55, 0.30) * if wave { k * 0.92 } else { k }
                    }
                }
                Theme::Skycity => skycity::plate(x, y, &ring),
                _ => {
                    // dalles de basalte, fissures sombres
                    let k = 0.55 + 0.5 * ring(x, y, 16, 1) + 0.25 * ring(x, y, 64, 2) + 0.12 * grain;
                    let crack = (ring(x, y, 16, 4) - 0.5).abs() < 0.035;
                    Vec3::new(0.215, 0.165, 0.160) * if crack { k * 0.45 } else { k }
                }
            };
            data.extend(c.to_array().map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8));
            data.push(255);
        }
    }
    // tailles réduites (sinon le sol scintille au loin)
    let (mut s, mut from) = (N as usize, 0);
    while s > 1 {
        let h = s / 2;
        for y in 0..h {
            for x in 0..h {
                for c in 0..4 {
                    let at = |i: usize, j: usize| data[from + ((y * 2 + j) * s + x * 2 + i) * 4 + c] as u32;
                    let v = (at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4;
                    data.push(v as u8);
                }
            }
        }
        from += s * s * 4;
        s = h;
    }
    let mut img = Image { asset_usage: RenderAssetUsages::RENDER_WORLD, ..default() };
    img.texture_descriptor.size = Extent3d { width: N, height: N, depth_or_array_layers: 1 };
    img.texture_descriptor.dimension = TextureDimension::D2;
    img.texture_descriptor.format = TextureFormat::Rgba8UnormSrgb;
    img.texture_descriptor.mip_level_count = N.ilog2() + 1;
    img.data = data;
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Nearest,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    (img, tile)
}

/// Le sol autour de la piste (jamais dessous) : une grille qui épouse le pied
/// des murets, et le reste jusqu'à l'horizon
fn spawn_ground(w: &mut Maker, theme: Theme, materials: &mut Assets<StandardMaterial>, simples: &mut Assets<SimpleMaterial>, images: &mut Assets<Image>, g: &Graphics) {
    const CELL: f32 = 2.0;
    const NEAR: f32 = 24.0;
    const FAR: f32 = 260.0;
    let lay = w.lay.clone();
    let (mat, tile) = if theme.drawn_ground() {
        let (img, tile) = ground_texture(theme);
        (StandardMaterial { base_color_texture: Some(images.add(img)), perceptual_roughness: 0.95, reflectance: 0.1, ..default() }, tile)
    } else {
        // (mate : sous un soleil rasant, elle brillait comme de l'eau)
        (StandardMaterial { base_color: OUTER_GRASS_COLOR.col(), perceptual_roughness: 0.95, reflectance: 0.1, ..default() }, 10.0)
    };
    let simple = theme.simple().then(|| simples.add(SimpleMaterial { base: mat.clone(), extension: SimpleExt::default() }));
    let mat = materials.add(mat);
    let ground = |mut e: EntityCommands| {
        match &simple {
            Some(m) => e.insert(MeshMaterial3d(m.clone())),
            None => e.insert(MeshMaterial3d(mat.clone())),
        };
    };
    let (lo, top) = if matches!(theme, Theme::Lagoon | Theme::Skycity) { lagoon::widen(&lay, NEAR) } else { (lay.bounds.0 - NEAR, lay.bounds.1 + NEAR) };
    // (nombre entier de cases, et de grandes cases de 8 m)
    let hi = lo + ((top - lo) / (4.0 * CELL)).ceil() * (4.0 * CELL);
    let height = |p: Vec2| ground_height(theme, &lay, p);
    // (le bord de la grille est au niveau général : raccord avec la suite)
    let rim = |p: Vec2| match theme {
        Theme::Lava => LAVA_FLOOR,
        Theme::Lagoon => lagoon::FLOOR,
        Theme::Moon => moon::rim(&lay, lo, p),
        Theme::Skycity => skycity::FLOOR,
        _ => -0.1,
    };
    let near = grass_mesh(&lay, lo, hi, tile, &height, &rim);
    ground(w.commands.spawn((Mesh3d(w.meshes.add(g.static_mesh(near))), Transform::default(), SceneryEntity, CircuitEntity)));
    match theme {
        Theme::Lava => lava::spawn_lake(w, lo, hi),
        Theme::Lagoon => lagoon::spawn_water(w, lo, hi, g.scenery),
        Theme::Moon => moon::spawn_plain(w, lo, hi, tile, &mat, g),
        Theme::Skycity => skycity::spawn_clouds(w, lo, hi),
        // la ville a son propre asphalte ; ailleurs, un grand cadre plat
        _ => {
            let quads = [
                (Vec2::new(lo.x - FAR, lo.y - FAR), Vec2::new(hi.x + FAR, lo.y)),
                (Vec2::new(lo.x - FAR, hi.y), Vec2::new(hi.x + FAR, hi.y + FAR)),
                (Vec2::new(lo.x - FAR, lo.y), Vec2::new(lo.x, hi.y)),
                (Vec2::new(hi.x, lo.y), Vec2::new(hi.x + FAR, hi.y)),
            ];
            let mut shape = Shape::default();
            for (a, b) in quads {
                let q = [Vec2::new(a.x, a.y), Vec2::new(a.x, b.y), Vec2::new(b.x, b.y), Vec2::new(b.x, a.y)];
                shape.face(q.map(|p| Vec3::new(p.x, -0.1, p.y)), Vec3::Y, [Vec4::ONE; 4], q.map(|p| (p / tile).to_array()));
            }
            ground(w.commands.spawn((Mesh3d(w.meshes.add(shape.mesh())), Transform::default(), SceneryEntity, CircuitEntity)));
        }
    }
}

/// Pose le décor d'un circuit qui vient d'être construit, et le refait quand
/// le ciel ou l'option graphique change en pleine partie
#[allow(clippy::too_many_arguments)]
pub(crate) fn update_scenery(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    (mut lavas, mut crowds, mut seas, mut wars, mut clouds, mut simples): (ResMut<Assets<lava::LavaMaterial>>, ResMut<Assets<colosseum::CrowdMaterial>>, ResMut<Assets<lagoon::SeaMaterial>>, ResMut<Assets<war::WarMaterial>>, ResMut<Assets<skycity::CloudMaterial>>, ResMut<Assets<SimpleMaterial>>),
    mut images: ResMut<Assets<Image>>,
    asset_server: Res<AssetServer>,
    g: Res<Graphics>,
    chunks: Query<Ref<TerrainChunk>>,
    // (ce qui est posé sur autre chose part avec lui)
    old: Query<Entity, (With<SceneryEntity>, Without<Parent>)>,
    props: Query<Entity, (With<PropEntity>, Without<SceneryEntity>)>,
    mut shown: Local<Option<(Theme, bool)>>,
    mut mats: Local<Option<SceneryMats>>,
) {
    let theme = refresh_theme();
    if chunks.is_empty() {
        *shown = None;
        return;
    }
    let built = chunks.iter().any(|c| c.is_added());
    if !built && *shown == Some((theme, g.scenery)) {
        return;
    }
    let start = Instant::now();
    if !built {
        // (circuit neuf : l'ancien décor est déjà parti avec l'ancien circuit)
        for e in &old {
            commands.entity(e).despawn_recursive();
        }
        if shown.is_some_and(|s| s.0 != theme) {
            for e in &props {
                commands.entity(e).despawn_recursive();
            }
            spawn_props(&mut commands, &layout(), &mut meshes, &mut materials, &asset_server, &g);
        }
    }
    *shown = Some((theme, g.scenery));
    let mats = mats.get_or_insert_with(|| {
        let flat = |alpha_mode| StandardMaterial { unlit: true, cull_mode: None, alpha_mode, ..default() };
        SceneryMats {
            inside: materials.add(StandardMaterial { perceptual_roughness: 0.9, reflectance: 0.15, ..default() }),
            lit: materials.add(StandardMaterial { perceptual_roughness: 0.9, reflectance: 0.15, cull_mode: None, ..default() }),
            simple: simples.add(SimpleMaterial { base: StandardMaterial { cull_mode: None, ..default() }, extension: SimpleExt::default() }),
            bright: materials.add(crate::fx::halo::luminous(flat(AlphaMode::Opaque))),
            glow: materials.add(flat(AlphaMode::Add)),
            flat: materials.add(flat(AlphaMode::Opaque)),
            water: materials.add(StandardMaterial { perceptual_roughness: 0.12, reflectance: 0.6, ..default() }),
        }
    });
    let mut w = Maker { commands: &mut commands, meshes: &mut meshes, lavas: &mut lavas, crowds: &mut crowds, seas: &mut seas, clouds: &mut clouds, mats: mats.clone(), lay: (*layout()).clone() };
    spawn_ground(&mut w, theme, &mut materials, &mut simples, &mut images, &g);
    if g.scenery {
        match theme {
            Theme::City => city::spawn(&mut w),
            Theme::Lava => lava::spawn(&mut w),
            Theme::Moon => moon::spawn(&mut w),
            Theme::Attic => attic::spawn(&mut w),
            Theme::Colosseum => colosseum::spawn(&mut w),
            Theme::Lagoon => lagoon::spawn(&mut w),
            Theme::War => {
                let mat = wars.add(war::material());
                war::spawn(&mut w, mat, &mut materials, &asset_server);
            }
            Theme::Meadow => meadow::spawn(&mut w),
            Theme::West => western::spawn(&mut w),
            Theme::Skycity => skycity::spawn(&mut w),
            Theme::None => {}
        }
    }
    if theme != Theme::None {
        info!("Décor {theme:?} posé en {:.0} ms (circuit de {} à {})", start.elapsed().as_secs_f32() * 1000.0, w.lay.bounds.0, w.lay.bounds.1);
    }
}

pub(crate) struct SceneryPlugin;

impl Plugin for SceneryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<colosseum::Roar>().init_resource::<war_sky::SkyBlast>().add_plugins((MaterialPlugin::<lava::LavaMaterial>::default(), MaterialPlugin::<lava::SkyLavaMaterial> { prepass_enabled: false, shadows_enabled: false, ..default() }, MaterialPlugin::<colosseum::CrowdMaterial> { prepass_enabled: false, ..default() }, MaterialPlugin::<lagoon::SeaMaterial> { prepass_enabled: false, shadows_enabled: false, ..default() }, MaterialPlugin::<war_sky::SkyWarMaterial> { prepass_enabled: false, shadows_enabled: false, ..default() }, MaterialPlugin::<war::WarMaterial> { prepass_enabled: false, shadows_enabled: false, ..default() }, MaterialPlugin::<skycity::CloudMaterial> { prepass_enabled: false, shadows_enabled: false, ..default() }, MaterialPlugin::<SimpleMaterial> { prepass_enabled: false, ..default() }))
            .add_systems(Update, (update_scenery.after(crate::world::build::apply_circuit), clear_view, animate_scenery, lava::update_lava, lava::update_sky_lava, colosseum::update_crowd, lagoon::update_sea, lagoon::sea_noise, nature::air_noise, skycity::update_clouds))
            .add_systems(Update, western::tumble.after(update_scenery))
            .add_systems(Update, (war::battle, war::flicker, war::update_war_material, war::war_haze, war::war_noise, war_sky::big_blast, war_sky::update_war_sky, war_sky::dogfights, war_flak::flak).after(update_scenery));
    }
}

/// Pend au-dessus de la piste : caché dès qu'un joueur est en vue de haut
#[derive(Component)]
pub(crate) struct OverTrack;

fn clear_view(orbits: Res<crate::camera::CameraOrbits>, mut hanging: Query<&mut Visibility, With<OverTrack>>) {
    let top = (0..MAX_SEATS).any(|n| orbits.top(n));
    for mut v in &mut hanging {
        v.set_if_neq(if top { Visibility::Hidden } else { Visibility::Inherited });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une image chargée autrement que par `load_image` arriverait après la
    /// fin de l'écran de chargement (les sons, eux, peuvent arriver après)
    #[test]
    fn les_images_des_decors_sont_attendues() {
        for file in std::fs::read_dir("src/world/scenery").unwrap() {
            let path = file.unwrap().path();
            let text = std::fs::read_to_string(&path).unwrap();
            for (n, line) in text.lines().enumerate() {
                let direct = line.contains("server.load_with_settings(") && !line.trim_start().starts_with("server.load_with_settings(file, settings)");
                let image = line.contains("server.load(") && [".png\"", ".jpg\"", ".ktx2\""].iter().any(|e| line.contains(e));
                assert!(!(direct || image) || line.contains("line.contains"), "{}:{} : passer par load_image", path.display(), n + 1);
            }
        }
    }

    #[test]
    fn le_tour_du_boulevard_est_continu() {
        let (lo, hi) = (Vec2::new(-40.0, -20.0), Vec2::new(60.0, 30.0));
        let mut last = on_loop(lo, hi, 0.0).0;
        for k in 1..4000 {
            let (p, d) = on_loop(lo, hi, k as f32 * 0.1);
            assert!(p.distance(last) < 0.11, "saut à {k}");
            assert!((d.length() - 1.0).abs() < 1e-3);
            assert!(p.cmpge(lo - 0.01).all() && p.cmple(hi + 0.01).all());
            last = p;
        }
    }
}
