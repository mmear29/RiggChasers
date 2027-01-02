//! Toutes les fumées du jeu (sauf l'objet « fumée ») passent par ici : une
//! source demande une bouffée d'une certaine sorte ([`SmokeKind`]) avec
//! [`SmokeMaker::puff`], et l'option graphique `Graphics::smoke` décide
//! comment elle est faite :
//! - volumes : vraie fumée en voxels (smoke_field.rs) ;
//! - images : animations calculées d'avance (volutes.rs) ;
//! - boules : les toutes premières fumées, pour les petites configurations.
//!
//! Nouvelle fumée : une ligne dans `SmokeKind`, une dans `look`, et ses
//! réglages dans config/tuning.rs. Rien ne passe par le réseau : chacun les
//! calcule d'après ce qu'il voit des voitures et du camion.

use crate::fx::smoke_field::{srgb_of, Puff, SmokeField};
use crate::*;
use bevy::ecs::system::SystemParam;
use serde::{Deserialize, Serialize};

/// Comment les fumées sont faites (option graphique)
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum SmokeSystem {
    #[default]
    Volumes,
    Images,
    Boules,
}

impl SmokeSystem {
    pub(crate) fn label(self) -> &'static str {
        match self {
            SmokeSystem::Volumes => "volumes",
            SmokeSystem::Images => "images",
            SmokeSystem::Boules => "boules",
        }
    }
    pub(crate) fn next(self) -> Self {
        match self {
            SmokeSystem::Volumes => SmokeSystem::Images,
            SmokeSystem::Images => SmokeSystem::Boules,
            SmokeSystem::Boules if cfg!(target_os = "android") => SmokeSystem::Images,
            SmokeSystem::Boules => SmokeSystem::Volumes,
        }
    }
    /// Pas de volumes sur un téléphone : 12 images/s au lieu de 55 (mesuré)
    pub(crate) fn fits(self) -> bool {
        self != SmokeSystem::Volumes || !cfg!(target_os = "android")
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum SmokeKind {
    /// Moteur abîmé : 0 clair, 1 foncé, 2 très foncé
    Engine(u8),
    /// Voiture hors service
    Wreck,
    /// Pneus qui patinent ou qui glissent
    Tire,
    Exhaust,
    Rocket,
    Boom,
    /// Choc au booster
    Ram,
    /// Événement « fumée » du camion
    TruckCloud,
    TruckExhaust,
    /// Objet « fumée » dans les modes « images » et « boules » (en volumes, il
    /// est fait directement par smoke_field.rs)
    Item,
    /// Le camion force dans une montée
    TruckSoot,
    /// Le camion klaxonne : jets en rythme
    TruckHorn,
    /// Poussière brune soulevée par les roues en zone verte
    Dust,
}

struct Look {
    color: Color,
    /// Fumée d'une bouffée (m³) et rayon de départ (m)
    volume: f32,
    radius: f32,
    life: f32,
    /// Elle s'écarte à cette vitesse (m/s)
    spread: f32,
    heat: f32,
    veil: f32,
    /// Images et boules : taille (m) à la fin, et opacité
    size: f32,
    alpha: f32,
}

fn look(kind: SmokeKind) -> Look {
    let base = Look { color: Color::WHITE, volume: 0.0, radius: 0.5, life: 1.0, spread: 0.6, heat: 0.0, veil: 0.0, size: 1.0, alpha: 0.6 };
    match kind {
        SmokeKind::Engine(n) => Look {
            color: [ENGINE_SMOKE_COLOR_1.col(), ENGINE_SMOKE_COLOR_2.col(), ENGINE_SMOKE_COLOR_3.col()][n.min(2) as usize],
            volume: ENGINE_SMOKE_VOLUME.get() * ENGINE_SMOKE_EVERY.get() * (0.7 + 0.3 * n as f32),
            radius: 0.45,
            life: ENGINE_SMOKE_LIFE.get(),
            heat: 0.34,
            size: VOLUTE_SMOKE_SIZE.get() * 0.75,
            ..base
        },
        SmokeKind::Wreck => Look {
            color: ENGINE_SMOKE_COLOR_3.col(),
            volume: ENGINE_SMOKE_VOLUME.get() * ENGINE_SMOKE_EVERY.get() * 2.5,
            life: ENGINE_SMOKE_LIFE.get() * 1.4,
            heat: 0.34,
            size: VOLUTE_SMOKE_SIZE.get(),
            alpha: 0.85,
            ..base
        },
        SmokeKind::Tire => Look {
            color: TIRE_SMOKE_COLOR.col(),
            volume: TIRE_SMOKE_VOLUME.get() * TIRE_SMOKE_INTERVAL.get(),
            life: TIRE_SMOKE_LIFE.get(),
            spread: 1.5,
            size: 1.6,
            alpha: 0.35,
            ..base
        },
        SmokeKind::Exhaust => {
            Look { color: ECHAP_COLOR.col(), volume: ECHAP_VOLUME.get(), radius: 0.3, life: ECHAP_LIFE.get(), heat: 0.15, size: 0.9, alpha: 0.35, ..base }
        }
        SmokeKind::Rocket => Look {
            color: ROCKET_SMOKE_COLOR.col(),
            volume: ROCKET_SMOKE_VOLUME.get() * ROCKET_SMOKE_SPACING.get(),
            radius: 0.4,
            life: ROCKET_SMOKE_LIFE.get(),
            spread: 1.0,
            size: 0.9,
            alpha: 0.5,
            ..base
        },
        SmokeKind::Boom => Look {
            color: BOOM_SMOKE_COLOR.col(),
            volume: BOOM_SMOKE_VOLUME.get() / BOOM_PUFFS as f32,
            radius: 0.9,
            life: BOOM_SMOKE_LIFE.get(),
            spread: 3.0,
            heat: BOOM_SMOKE_HEAT.get(),
            size: 2.2,
            ..base
        },
        SmokeKind::Ram => Look {
            color: RAM_SMOKE_COLOR.col(),
            volume: RAM_SMOKE_VOLUME.get() / RAM_PUFFS as f32,
            life: SHOCKWAVE_DURATION.get(),
            ..base
        },
        SmokeKind::TruckCloud => Look {
            color: TRUCK_SMOKE_COLOR.col(),
            volume: TRUCK_SMOKE_VOLUME.get() * TRUCK_SMOKE_EVERY.get(),
            radius: TRUCK_SMOKE_SIZE.get() * 0.3,
            life: TRUCK_SMOKE_LIFE.get(),
            spread: 2.5,
            veil: 1.0,
            size: TRUCK_SMOKE_SIZE.get(),
            alpha: 0.88,
            ..base
        },
        SmokeKind::Item => Look {
            color: FUMI_COLOR.col(),
            // (elle tient jusqu'au bout, puis se disperse)
            life: FUMI_LIFE.get(),
            size: 5.5,
            alpha: 0.97,
            ..base
        },
        SmokeKind::TruckExhaust => Look {
            color: TRUCK_ECHAP_COLOR.col(),
            volume: TRUCK_ECHAP_VOLUME.get(),
            radius: 0.35,
            life: ECHAP_LIFE.get() * 1.6,
            heat: 0.3,
            size: 1.4,
            ..base
        },
        SmokeKind::TruckSoot => Look {
            color: TRUCK_SOOT_COLOR.col(),
            volume: TRUCK_SOOT_VOLUME.get() * TRUCK_SOOT_EVERY,
            radius: 0.45,
            life: TRUCK_SOOT_LIFE.get(),
            spread: 1.4,
            heat: 0.34,
            size: 3.0,
            alpha: 0.9,
            ..base
        },
        SmokeKind::Dust => Look {
            color: MUD_DUST_COLOR.col(),
            volume: MUD_DUST_VOLUME.get() * DUST_EVERY,
            radius: 0.45,
            life: MUD_DUST_LIFE.get(),
            spread: 1.3,
            size: 1.3,
            alpha: 0.35,
            ..base
        },
        SmokeKind::TruckHorn => Look {
            color: TRUCK_HORN_COLOR.col(),
            volume: TRUCK_HORN_SMOKE.get() * TRUCK_SOOT_EVERY,
            radius: 0.45,
            life: TRUCK_HORN_LIFE.get(),
            spread: 1.2,
            heat: 0.34,
            size: 2.6,
            alpha: 0.85,
            ..base
        },
    }
}

/// Ce qu'il faut pour faire de la fumée, dans n'importe quel système
#[derive(SystemParam)]
pub(crate) struct SmokeMaker<'w, 's> {
    pub(crate) commands: Commands<'w, 's>,
    pub(crate) graphics: Res<'w, Graphics>,
    field: ResMut<'w, SmokeField>,
    fx: Res<'w, FxAssets>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    balls: Local<'s, HashMap<[u8; 4], Handle<StandardMaterial>>>,
    eyes: Query<'w, 's, &'static GlobalTransform, (With<Camera3d>, With<PlayerView>)>,
    pub(crate) seed: Local<'s, u32>,
}

impl SmokeMaker<'_, '_> {
    /// Une bouffée ; `power` : 1 = la quantité réglée pour cette sorte
    pub(crate) fn puff(&mut self, kind: SmokeKind, pos: Vec3, vel: Vec3, power: f32) {
        let l = look(kind);
        // (trop loin pour qu'on la voie : on s'épargne le calcul)
        if power <= 0.0 || (!self.eyes.is_empty() && self.eyes.iter().all(|e| e.translation().distance(pos) > FUMI_RANGE.get())) {
            return;
        }
        match self.graphics.smoke {
            SmokeSystem::Volumes => self.field.add(Puff {
                pos,
                vel,
                radius: l.radius,
                volume: l.volume * power,
                spread: l.spread,
                look: srgb_of(l.color).extend(l.heat),
                life: l.life,
                fade: (l.life * 0.7).max(0.05),
                veil: l.veil,
            }),
            SmokeSystem::Images => {
                *self.seed = self.seed.wrapping_add(1);
                let mut v = Volute::puff(pos, vel, *self.seed ^ (pos.x * 97.0) as i32 as u32);
                // (plus grandes et plus franches : une image pour toute une bouffée)
                let k = l.size * 1.4 * power.clamp(0.7, 1.5);
                let c = l.color.to_linear();
                (v.life, v.size, v.tint, v.opacity) = (l.life, (k * 0.45, k), Vec3::new(c.red, c.green, c.blue) * 0.6, l.alpha.max(0.75));
                self.commands.spawn(v);
            }
            SmokeSystem::Boules => self.ball(l.color.with_alpha(l.alpha), pos, vel, l.size * power.clamp(0.5, 1.5), l.life),
        }
    }

    /// Une bouffée de peinture au Garage : la même fumée que dans le jeu, à la
    /// couleur `tint`, large de `size` m et assez épaisse pour cacher la voiture
    pub(crate) fn paint(&mut self, pos: Vec3, vel: Vec3, size: f32, life: f32, tint: Color) {
        match self.graphics.smoke {
            SmokeSystem::Volumes => self.field.add(Puff {
                pos,
                vel,
                radius: size * 0.55,
                volume: size.powi(3) * 0.9,
                spread: 0.5,
                look: srgb_of(tint).extend(0.0),
                life: life * 1.1,
                fade: (life * 0.4).max(0.05),
                veil: 1.0,
            }),
            SmokeSystem::Images => {
                *self.seed = self.seed.wrapping_add(1);
                let v = Volute::puff(pos, vel, *self.seed ^ (pos.x * 977.0) as i32 as u32);
                // (sous les lampes du studio, une volute est deux fois plus claire que sa teinte)
                self.commands.spawn(Volute { life, size: (size * 0.5, size * 1.3), tint: tint.to_linear().to_vec3() * 0.5, opacity: 0.95, ..v });
            }
            SmokeSystem::Boules => self.ball(tint.with_alpha(0.92), pos, vel, size * 1.15, life),
        }
    }

    fn ball(&mut self, color: Color, pos: Vec3, drift: Vec3, size: f32, life: f32) {
        let materials = &mut self.materials;
        let mat = self
            .balls
            .entry(color.to_srgba().to_u8_array())
            .or_insert_with(|| materials.add(StandardMaterial { base_color: color, alpha_mode: AlphaMode::Blend, perceptual_roughness: 1.0, ..default() }))
            .clone();
        self.commands.spawn((
            Mesh3d(self.fx.smoke_mesh.clone()),
            MeshMaterial3d(mat),
            Transform::from_translation(pos).with_scale(Vec3::splat(size * 0.3)),
            Smoke { age: 0.0, life, drift, size },
            bevy::pbr::NotShadowCaster,
        ));
    }

    pub(crate) fn rnd(&mut self) -> f32 {
        rand01(&mut self.seed)
    }
}

/// Les boules montent, gonflent, puis s'amincissent
pub(crate) fn animate_balls(time: Res<Time>, mut commands: Commands, mut q: Query<(Entity, &mut Smoke, &mut Transform)>) {
    let dt = time.delta_secs();
    for (e, mut s, mut tf) in &mut q {
        s.age += dt;
        let k = s.age / s.life.max(0.05);
        if k >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        tf.translation += (s.drift + Vec3::Y * 0.8 * (-s.age * 0.6).exp()) * dt;
        s.drift *= (-1.5 * dt).exp();
        tf.scale = Vec3::splat((s.size * (0.3 + 0.7 * k.sqrt()) * (1.0 - k * k * k)).max(0.02));
    }
}

/// Teinte de la fumée du moteur d'après ses PV : ce qui reste sous
/// `SMOKE_HP` est coupé en trois tiers, de clair à très foncé
pub(crate) fn engine_tier(hp: i32) -> Option<u8> {
    let start = SMOKE_HP.get();
    (hp <= start && start > 0).then(|| ((start - hp.max(0)) * 3 / start).min(2) as u8)
}

/// Fumées de chaque voiture (joueur, PNJ, joueurs distants) : moteur, pneus,
/// pot d'échappement
#[allow(clippy::type_complexity)]
pub(crate) fn car_smokes(
    time: Res<Time>,
    mut smoke: SmokeMaker,
    cars: Query<(
        Entity,
        &Transform,
        &CarModel,
        &CarStatus,
        Option<(&VehicleBody, &ActiveEffects, &DrivenCar)>,
        Option<&RemoteMotion>,
    )>,
    eyes: Query<&GlobalTransform, (With<Camera3d>, With<PlayerView>)>,
    // (temps depuis la dernière bouffée : moteur, pneus, échappement, objet)
    mut clocks: Local<HashMap<Entity, [f32; 4]>>,
) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    clocks.retain(|e, _| cars.contains(*e));
    // Une foule : seules les voitures les plus proches fument
    let far = |p: Vec3| eyes.iter().map(|e| e.translation().distance(p)).reduce(f32::min).unwrap_or(0.0);
    let all: Vec<f32> = cars.iter().map(|c| far(c.1.translation)).collect();
    let [near, around] = [1, 2].map(|k| crate::fx::mud_lab::crowd_reach(all.clone(), CROWD_FX.get() as usize * k));
    for (e, tf, model, status, own, remote) in &cars {
        let (vel, tires) = match (own, remote) {
            (Some((_, _, car)), _) if car.out || car.placed_as.is_none() => continue,
            (Some((body, fx, _)), _) => (body.vel, fx.tire_smoke),
            (_, Some(m)) => {
                // (vu de loin : seule sa glissade de côté se devine)
                let vel = Vec3::new(m.vel.x, 0.0, m.vel.y);
                let slip = vel.dot(tf.right().as_vec3()).abs();
                (vel, if slip > SKID_SLIP_SPEED.get() { SKID_SMOKE_AMOUNT.get() * soil_mix_at(tf.translation.xz())[1] } else { 0.0 })
            }
            _ => continue,
        };
        let def = car_def(model.0);
        let clock = clocks.entry(e).or_insert([0.0; 4]);
        let dead = status.0 == STATUS_DEAD || status.0 == STATUS_OUT;
        let far = far(tf.translation);

        // ── Moteur, à l'avant sous le capot ──
        let engine = if dead { Some(SmokeKind::Wreck) } else { smoking_tier(status.0).map(SmokeKind::Engine) };
        clock[0] += dt;
        if let Some(kind) = engine.filter(|_| far <= around && clock[0] >= ENGINE_SMOKE_EVERY.get()) {
            clock[0] = 0.0;
            let w = Vec3::new(smoke.rnd() - 0.5, 0.0, smoke.rnd() - 0.5);
            let pos = tf.transform_point(Vec3::new(w.x * 0.8, def.body.top + 0.25, def.body.front * 0.68));
            smoke.puff(kind, pos, vel * 0.25 + w + Vec3::Y * 1.8, 1.0);
        }

        // ── Objet « fumée » sans les volumes : de grosses bouffées ──
        let item = own.map_or(remote.is_some_and(|m| m.smoking), |(_, fx, _)| fx.smoke_time > 0.0);
        clock[3] += dt;
        if item && clock[3] >= 0.1 && smoke.graphics.smoke != SmokeSystem::Volumes {
            clock[3] = 0.0;
            let w = Vec3::new(smoke.rnd() - 0.5, smoke.rnd() * 0.4, smoke.rnd() - 0.5) * 2.5;
            smoke.puff(SmokeKind::Item, tf.transform_point(Vec3::new(0.0, 1.4, def.body.rear + 1.5)) + w, w, 1.0);
        }

        // ── Pneus arrière ──
        clock[1] += dt;
        if tires > 0.0 && far <= near && clock[1] >= TIRE_SMOKE_INTERVAL.get() {
            clock[1] = 0.0;
            // (zone verte : c'est de la terre qui vole, voir `dust`)
            let tires = tires * (1.0 - 0.9 * crate::fx::mud_lab::soils(tf.translation.xz()).1);
            for side in [-1.0_f32, 1.0] {
                let pos = tf.transform_point(Vec3::new(side * (def.wheels.x + 0.1), 0.3, def.wheels.rear_z + 0.3));
                let out = tf.rotation * Vec3::new(side * 1.2, 0.5, 1.2);
                smoke.puff(SmokeKind::Tire, pos, vel * 0.12 + out, tires * 0.5);
            }
        }

        // ── Échappement : d'autant plus de nuages qu'elle roule vite ──
        clock[2] += dt * (ECHAP_IDLE.get() + ECHAP_RATE.get() * vel.length() / 20.0);
        if clock[2] >= 1.0 {
            clock[2] = (clock[2] - 1.0).min(1.0);
            if !dead && far <= near {
                let back = tf.rotation * Vec3::new(0.0, 0.3, 1.6);
                for tip in def.exhaust().tips() {
                    smoke.puff(SmokeKind::Exhaust, tf.transform_point(tip + Vec3::Z * 0.15), vel * 0.15 + back, 0.5);
                }
            }
        }
    }
}

/// Une bouffée de poussière par roue toutes les tant de secondes
const DUST_EVERY: f32 = 0.05;

/// Zone verte : la terre sèche s'envole derrière les roues (voitures de tout
/// le monde, et camion quand il accélère)
pub(crate) fn dust(time: Res<Time>, ground: Res<Ground>, mut rollers: crate::fx::mud_lab::Rollers, mut smoke: SmokeMaker, mut clock: Local<f32>, mut owed: Local<f32>) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    *owed += dt;
    let (rolling, _) = rollers.list(&ground, dt);
    *clock += dt;
    if *clock < DUST_EVERY {
        return;
    }
    let share = (*owed / DUST_EVERY).min(2.0);
    (*clock, *owed) = (0.0, 0.0);
    for r in rolling.iter().filter(|r| r.power > 0.1 && r.far.is_finite()) {
        for (at, low) in r.wheels {
            let (_, green, _) = crate::fx::mud_lab::soils(at.xz());
            if !low || green < 0.05 {
                continue;
            }
            let w = Vec3::new(smoke.rnd() - 0.5, smoke.rnd() * 0.6, smoke.rnd() - 0.5);
            smoke.puff(SmokeKind::Dust, at - r.fwd * 0.3 + Vec3::Y * 0.25, r.vel * 0.15 - r.fwd * 1.5 * r.power + w, green * r.power.min(1.0) * share);
        }
    }
}

/// Bouffées qui composent le nuage d'une explosion, et sa durée d'émission
const BOOM_PUFFS: usize = 26;
const BOOM_BURST: f32 = 0.45;

/// Le nuage d'une explosion, en train de sortir
#[derive(Component)]
pub(crate) struct BoomCloud {
    pub(crate) ground: Vec3,
    pub(crate) power: f32,
    pub(crate) age: f32,
    pub(crate) done: usize,
}

pub(crate) fn boom_clouds(time: Res<Time>, mut smoke: SmokeMaker, mut q: Query<(Entity, &mut BoomCloud)>) {
    for (e, mut b) in &mut q {
        b.age += time.delta_secs();
        // (un instant après le souffle, qui balaie toute fumée autour)
        let k = ((b.age - 0.05) / BOOM_BURST).clamp(0.0, 1.0);
        while (b.done as f32) < k * BOOM_PUFFS as f32 {
            let t = b.done as f32 / BOOM_PUFFS as f32;
            b.done += 1;
            let a = smoke.rnd() * TAU;
            let (r, out) = (smoke.rnd().sqrt() * (1.6 - 0.7 * t), Vec3::new(a.cos(), 0.0, a.sin()));
            // une couronne au sol d'abord, puis la colonne
            let pos = b.ground + (out * r + Vec3::Y * (0.6 + 3.2 * t)) * b.power;
            let vel = (out * (7.0 - 5.0 * t) + Vec3::Y * (1.5 + 5.0 * t)) * b.power;
            // (une mine, plus petite, en lâche moins)
            smoke.puff(SmokeKind::Boom, pos, vel, b.power.powi(3).min(3.0));
        }
        if k >= 1.0 {
            smoke.commands.entity(e).despawn();
        }
    }
}

/// Bouffées d'un choc au booster
const RAM_PUFFS: usize = 28;

/// Un choc au booster fait jaillir un anneau de fumée face au coup
pub(crate) fn ram_clouds(mut smoke: SmokeMaker, requests: Query<(Entity, &ShockwaveRequest)>) {
    if smoke.graphics.smoke != SmokeSystem::Volumes {
        return; // (l'anneau de shield.rs)
    }
    for (e, r) in &requests {
        smoke.commands.entity(e).despawn();
        let (u, v) = r.axis.normalize_or(Vec3::X).any_orthonormal_pair();
        for k in 0..RAM_PUFFS {
            let a = k as f32 / RAM_PUFFS as f32 * TAU;
            let out = u * a.cos() + v * a.sin();
            // (freinée par l'air, elle s'arrête au rayon réglé)
            smoke.puff(SmokeKind::Ram, r.pos + out * 0.5, out * SHOCKWAVE_RADIUS.get() * FUMI_DRAG.get(), 1.0);
        }
    }
}

/// Pas entre deux bouffées noires du camion (s)
const TRUCK_SOOT_EVERY: f32 = 0.04;

/// Volume d'un son au fil du temps, de 0 à 1, par pas de `HORN_STEP` s : lu
/// dans le fichier lui-même, donc juste aussi pour le klaxon d'un mode
fn loudness(sound: &AudioSource) -> Vec<f32> {
    use bevy::audio::{Decodable, Source};
    let decoder = sound.decoder();
    let step = ((decoder.sample_rate() as f32 * HORN_STEP) as usize * decoder.channels() as usize).max(1);
    let samples: Vec<f32> = decoder.map(|s| (s as f32 / i16::MAX as f32).powi(2)).collect();
    let steps: Vec<f32> = samples.chunks(step).map(|c| (c.iter().sum::<f32>() / c.len() as f32).sqrt()).collect();
    let top = steps.iter().copied().fold(0.001, f32::max);
    steps.iter().map(|v| v / top).collect()
}

const HORN_STEP: f32 = 0.04;

/// Le camion klaxonne pour annoncer un événement : ses deux cheminées
/// crachent un jet à chaque coup, au rythme du son
pub(crate) fn horn_smokes(
    time: Res<Time>,
    mut smoke: SmokeMaker,
    mut ev: ResMut<TruckEvent>,
    sounds: Res<TruckSounds>,
    audio: Res<Assets<AudioSource>>,
    trucks: Query<(&Transform, &Truck)>,
    mut rhythm: Local<Option<(Handle<AudioSource>, Vec<f32>)>>,
    mut wait: Local<f32>,
) {
    let Some(at) = ev.horn else { return };
    if rhythm.as_ref().is_none_or(|(h, _)| *h != sounds.horn) {
        *rhythm = audio.get(&sounds.horn).map(|s| (sounds.horn.clone(), loudness(s)));
    }
    let level = rhythm.as_ref().and_then(|(_, steps)| steps.get((at / HORN_STEP) as usize)).copied();
    let (Some(level), Ok((tf, truck))) = (level, trucks.get_single()) else {
        ev.horn = None;
        return;
    };
    *wait += time.delta_secs().min(0.05);
    let vel = (tf.rotation * Vec3::NEG_Z) * truck.speed;
    // presque droit vers le haut, comme un sifflet de locomotive
    let out = tf.rotation * Vec3::new(0.0, 1.0, 0.35);
    while *wait >= TRUCK_SOOT_EVERY {
        *wait -= TRUCK_SOOT_EVERY;
        if level < 0.3 {
            continue;
        }
        for tip in crate::truck::stacks::stack_tips().map(|p| tf.transform_point(p)) {
            let w = Vec3::new(smoke.rnd() - 0.5, smoke.rnd() - 0.5, smoke.rnd() - 0.5);
            smoke.puff(SmokeKind::TruckHorn, tip, vel * 0.35 + out * TRUCK_HORN_PUSH.get() * level + w * 1.5, 0.5 * level);
        }
    }
}

/// Cheminées du camion : petits nuages réguliers en roulant, et un gros nuage
/// noir quand il attaque une bosse ou un tremplin
pub(crate) fn truck_smokes(
    time: Res<Time>,
    mut smoke: SmokeMaker,
    trucks: Query<(&Transform, &Truck)>,
    // (bouffée suivante, suie : prochaine bouffée et temps restant, montait déjà)
    mut state: Local<(f32, f32, f32, bool)>,
    mut side: Local<usize>,
) {
    let dt = time.delta_secs().min(0.05);
    let Ok((tf, truck)) = trucks.get_single() else { return };
    if dt <= 0.0 {
        return;
    }
    let (next, soot, left, was) = &mut *state;
    let climbing = truck.slope > TRUCK_SOOT_SLOPE.get() && truck.speed > 1.0;
    if climbing && !*was {
        *left = TRUCK_SOOT_TIME.get();
    }
    // (il faut être redescendu nettement pour recommencer)
    *was = climbing || *was && truck.slope > TRUCK_SOOT_SLOPE.get() * 0.5;
    let vel = (tf.rotation * Vec3::NEG_Z) * truck.speed;
    let tips = crate::truck::stacks::stack_tips().map(|p| tf.transform_point(p));
    // la bouche des cheminées regarde vers l'arrière
    let out = tf.rotation * Vec3::new(0.0, 0.8, 1.0);
    if *left > 0.0 {
        *left -= dt;
        *soot += dt;
        while *soot >= TRUCK_SOOT_EVERY {
            *soot -= TRUCK_SOOT_EVERY;
            for tip in tips {
                let w = Vec3::new(smoke.rnd() - 0.5, smoke.rnd() - 0.5, smoke.rnd() - 0.5);
                smoke.puff(SmokeKind::TruckSoot, tip, vel * 0.35 + out * 4.0 + w * 2.0, 0.5);
            }
        }
        return;
    }
    *next += dt * (ECHAP_IDLE.get() + ECHAP_RATE.get() * truck.speed.abs() / 20.0);
    if *next >= 1.0 {
        *next = (*next - 1.0).min(1.0);
        // une cheminée, puis l'autre
        *side ^= 1;
        smoke.puff(SmokeKind::TruckExhaust, tips[*side], vel * 0.2 + out * 1.5, 1.0);
    }
}

/// Sillage des roquettes : des bouffées tous les `ROCKET_SMOKE_SPACING`
/// mètres, le long du chemin du bout de la flamme depuis l'image précédente
pub(crate) fn rocket_smokes(mut smoke: SmokeMaker, models: Res<RocketModels>, mut q: Query<(&mut RocketVisual, &Transform)>) {
    for (mut rv, tf) in &mut q {
        let Some(model) = models.models.get(rv.style as usize) else { continue };
        let nozzle = crate::items::visuals::flame_end(tf, model.nozzle);
        if let Some(prev) = rv.last_nozzle {
            let seg = nozzle - prev;
            let len = seg.length();
            let mut at = rv.smoke_left;
            for _ in 0..40 {
                if at > len {
                    break;
                }
                let w = Vec3::new(smoke.rnd() - 0.5, smoke.rnd() - 0.2, smoke.rnd() - 0.5);
                smoke.puff(SmokeKind::Rocket, prev + seg * (at / len.max(1e-4)), w, 1.0);
                at += ROCKET_SMOKE_SPACING.get().max(0.05);
            }
            rv.smoke_left = (at - len).max(0.0);
        }
        rv.last_nozzle = Some(nozzle);
    }
}
