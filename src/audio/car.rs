//! Sons des voitures : moteur, crissements, chocs. Les anciens sons sont ici,
//! les nouveaux dans `engine.rs` ; `CAR_SOUNDS` (F1) choisit.

use super::engine::{real_sounds, Heard, RealSounds, RealVoice};
use crate::*;

/// Ce que la conduite laisse aux sons pour cette image (voir `car_audio`) :
/// intensité du crissement et du frottement (0..1), plus forte vitesse de
/// choc, vitesse d'atterrissage, accélérateur enfoncé, roulage dans la boue
#[derive(Component, Default)]
pub(crate) struct CarAudioState {
    pub(crate) skid: f32,
    pub(crate) scrape: f32,
    pub(crate) impact: f32,
    pub(crate) land: f32,
    pub(crate) throttle: bool,
    /// Intensité du bruit de roulage dans la boue (0..1)
    pub(crate) mud: f32,
    /// Roulage sur le plateau du camion (0..1)
    pub(crate) deck: f32,
    /// Plus fort petit choc sur le plateau pendant cette image (m/s)
    pub(crate) deck_hit: f32,
    /// Plus fort petit choc de la caisse dans la boue pendant cette image (m/s)
    pub(crate) mud_hit: f32,
    /// Le booster vient d'être déclenché
    pub(crate) boost_start: bool,
    // (nouveaux sons, `engine.rs`)
    /// Pneus qui glissent, freins, vitesse sur le sol (0..1)
    pub(crate) slide: f32,
    pub(crate) brake: f32,
    pub(crate) roll: f32,
    /// Sol sous les roues : 0 dur, 1 terre ou boue
    pub(crate) soft: f32,
}

// ───────────────────────── Sons des voitures ─────────────────────────
// Sons générés par programme (assets/sounds) : moteur, crissement,
// frottement, roulage sur le plateau et dans la boue en boucle (volume et
// hauteur réglés en continu), chocs et atterrissage joués une fois.
// Chaque voiture simulée ici (joueur ou PNJ) a ses propres boucles
// (`CarVoice`) ; celles des autres voitures s'entendent moins fort avec la
// distance qui les sépare du joueur (`Listener`).

#[derive(Resource)]
pub(crate) struct CarSounds {
    pub(crate) impact_small: Handle<AudioSource>,
    pub(crate) impact_big: Handle<AudioSource>,
    pub(crate) landing: Handle<AudioSource>,
    /// Petit choc sourd sur le plateau du camion
    pub(crate) deck_hit: Handle<AudioSource>,
    /// Petit choc mouillé dans la boue
    pub(crate) mud_hit: Handle<AudioSource>,
    /// Voxel remis en place sur le plateau du camion
    pub(crate) repair: Handle<AudioSource>,
    // boucles
    pub(crate) engine: Handle<AudioSource>,
    pub(crate) skid: Handle<AudioSource>,
    pub(crate) scrape: Handle<AudioSource>,
    pub(crate) deck: Handle<AudioSource>,
    pub(crate) mud: Handle<AudioSource>,
    /// Les nouveaux sons
    pub(crate) real: RealSounds,
}

pub(crate) fn load_car_sounds(asset_server: &AssetServer) -> CarSounds {
    CarSounds {
        impact_small: asset_server.load(asset_path("sounds/choc_petit.ogg")),
        impact_big: asset_server.load(asset_path("sounds/choc_gros.ogg")),
        landing: asset_server.load(asset_path("sounds/atterrissage.ogg")),
        deck_hit: asset_server.load(asset_path("sounds/plateau_choc.ogg")),
        mud_hit: asset_server.load(asset_path("sounds/boue_choc.ogg")),
        repair: asset_server.load(asset_path("sounds/reparation.ogg")),
        engine: asset_server.load(asset_path("sounds/moteur.ogg")),
        skid: asset_server.load(asset_path("sounds/crissement.ogg")),
        scrape: asset_server.load(asset_path("sounds/frottement.ogg")),
        deck: asset_server.load(asset_path("sounds/plateau.ogg")),
        mud: asset_server.load(asset_path("sounds/boue.ogg")),
        real: RealSounds::load(asset_server),
    }
}

/// Les voitures des joueurs assis devant cet écran (une seule, sauf en
/// multijoueur local) : les sons baissent avec la distance à la plus proche
#[derive(Resource, Default)]
pub(crate) struct Listener(Vec<(Entity, Vec3)>, /** bac à sable : tout est plus bas */ Option<f32>);

impl Listener {
    /// Les sons des soins (réparation, voxels ramassés ou rapportés) ne
    /// s'entendent que pour sa propre voiture : gain 0 pour les autres
    pub(crate) fn heal_gain(&self, car: Entity) -> f32 {
        if self.0.iter().any(|(e, _)| *e == car) { 1.0 } else { 0.0 }
    }

    /// Distance au joueur le plus proche (None : aucun)
    pub(crate) fn distance(&self, pos: Vec3) -> Option<f32> {
        self.0.iter().map(|(_, p)| p.distance(pos)).min_by(f32::total_cmp)
    }

    /// Gain d'un son joué en `pos` (1 tout près du joueur, moitié à
    /// `VOICE_HALF_DIST` mètres, de plus en plus faible au-delà)
    pub(crate) fn gain_at(&self, pos: Vec3) -> f32 {
        let near = self.distance(pos).map_or(1.0, |d| {
            let d = (d - 2.0).max(0.0) / VOICE_HALF_DIST;
            1.0 / (1.0 + d * d)
        });
        near * self.1.unwrap_or(1.0)
    }
}

pub(crate) fn update_listener(mut listener: ResMut<Listener>, cars: Query<(Entity, &Transform, &DrivenCar), With<Seat>>) {
    listener.0.clear();
    listener.1 = in_sandbox().then(|| SANDBOX_VOLUME.get());
    listener.0.extend(cars.iter().filter(|(.., c)| !c.out).map(|(e, t, _)| (e, t.translation)));
}

/// Les boucles sonores d'une voiture (entités à part : la voiture peut
/// reconstruire ses pièces à tout moment), et leurs réglages lissés
#[derive(Component)]
pub(crate) struct CarVoice {
    /// Anciens sons : moteur, crissement, frottement, plateau, boue (absents
    /// quand on a choisi les nouveaux)
    old: Option<[Entity; 5]>,
    pub(crate) real: RealVoice,
    parent: Option<Entity>,
    /// [moteur vol, moteur hauteur, crissement, frottement, plateau, boue]
    smooth: [f32; 6],
    cooldown: f32,
}

impl CarVoice {
    /// Crée les boucles (muettes au départ) d'une nouvelle voiture
    pub(crate) fn spawn(commands: &mut Commands, sounds: &CarSounds) -> Self {
        Self::spawn_under(commands, sounds, None)
    }

    /// Même chose, boucles rangées sous `parent` (elles disparaissent avec lui)
    pub(crate) fn spawn_under(commands: &mut Commands, sounds: &CarSounds, parent: Option<Entity>) -> Self {
        let mut voice = CarVoice { old: None, real: default(), parent, smooth: [0.0, 0.65, 0.0, 0.0, 0.0, 0.0], cooldown: 0.0 };
        voice.choose(commands, sounds);
        voice
    }

    /// Les boucles de la sorte choisie dans F1 (les nouvelles naissent quand
    /// on les entend)
    fn choose(&mut self, commands: &mut Commands, sounds: &CarSounds) {
        if real_sounds() != self.old.is_some() {
            return;
        }
        self.despawn(commands);
        if real_sounds() {
            return;
        }
        let parent = self.parent;
        let mut looped = |h: &Handle<AudioSource>| {
            let e = commands.spawn((AudioPlayer::new(h.clone()), PlaybackSettings::LOOP.with_volume(Volume::new(0.0)))).id();
            if let Some(p) = parent {
                commands.entity(p).add_child(e);
            }
            e
        };
        self.old = Some([&sounds.engine, &sounds.skid, &sounds.scrape, &sounds.deck, &sounds.mud].map(&mut looped));
    }

    pub(crate) fn despawn(&mut self, commands: &mut Commands) {
        for e in self.old.take().into_iter().flatten() {
            if let Some(ec) = commands.get_entity(e) {
                ec.despawn_recursive();
            }
        }
        self.real.despawn(commands);
    }
}

pub(crate) fn car_audio(
    mut commands: Commands,
    // temps réel : les sons s'éteignent en douceur même quand la partie est en pause
    time: Res<Time<Real>>,
    sounds: Res<CarSounds>,
    settings: Res<Settings>,
    listener: Res<Listener>,
    (screen, ret): (Res<State<AppState>>, Res<SettingsReturn>),
    items: Res<ItemSounds>,
    mut cars: Query<(&mut CarVoice, &mut CarAudioState, Option<&Health>, &SpinSpeed, &Transform, Option<&DrivenCar>, Option<&CarStatus>, Option<&CarModel>, Option<&RemoteCar>)>,
    sinks: Query<&AudioSink>,
    mut seed: Local<u32>,
) {
    let dt = time.delta_secs().min(0.05);
    let playing = cars_live(screen.get(), &ret);
    // Une boucle qu'on n'entend pas (voiture au loin, pneus qui ne crissent
    // pas...) est mise en pause : sinon elle est décodée pour rien, et avec des
    // dizaines de voitures cela fait des centaines de sons
    let tune = |loop_: Entity, volume: f32, speed: f32| {
        let Ok(sink) = sinks.get(loop_) else { return };
        let heard = volume > 0.004 * settings.sfx_gain();
        if heard != !sink.is_paused() {
            if heard { sink.play() } else { sink.pause() }
        }
        sink.set_volume(if heard { volume } else { 0.0 });
        if heard {
            sink.set_speed(speed);
        }
    };
    for (mut voice, mut snd, health, spin, tf, driven, status, model, remote) in &mut cars {
        // (les autres voitures : moins fort avec la distance)
        let sfx = settings.sfx_gain() * listener.gain_at(tf.translation);
        let voice = &mut *voice;
        voice.choose(&mut commands, &sounds);
        voice.cooldown -= dt;
        let smooth = &mut voice.smooth;
        // (voitures des autres joueurs : on ne connaît que leur statut réseau)
        let out = driven.is_some_and(|d| d.out) || status.is_some_and(|s| s.0 == STATUS_OUT);
        let dead = health.map_or(status.is_some_and(|s| s.0 == STATUS_DEAD), |h| h.dead);
        let alive = playing && !out;

        // Moteur : sa hauteur suit la vitesse (par rapport au sol), plus haute
        // quand on accélère ; coupé hors partie et quand la voiture est hors service
        let ratio = (spin.0.abs() / MAX_SPEED.get()).clamp(0.0, 1.5);
        let throttle = if snd.throttle { 1.0 } else { 0.0 };
        let engine_on = alive && !dead;
        let Some(loops) = voice.old else {
            let model = model.map_or_else(|| remote.map_or(0, |r| r.model), |m| m.0);
            let car = Heard { ratio, gain: sfx, alive, engine: engine_on, tone: 0.93 + 0.035 * (model * 3 % 5) as f32, luck: rand01(&mut seed) };
            voice.real.play(&mut commands, &sounds.real, &sinks, voice.parent, &snd, car, dt);
            (snd.boost_start, snd.impact, snd.deck_hit, snd.mud_hit, snd.land) = (false, 0.0, 0.0, 0.0, 0.0);
            continue;
        };
        let target_vol = if engine_on { 0.25 + 0.15 * throttle + 0.15 * ratio.min(1.0) } else { 0.0 };
        let target_pitch = 0.65 + 1.25 * ratio + 0.08 * throttle;
        let k_vol = 1.0 - (-6.0 * dt).exp();
        let k_pitch = 1.0 - (-4.0 * dt).exp();
        smooth[0] += (target_vol - smooth[0]) * k_vol;
        smooth[1] += (target_pitch - smooth[1]) * k_pitch;
        // crissement et frottement réagissent vite
        let k_fast = 1.0 - (-14.0 * dt).exp();
        let skid_target = if alive { snd.skid * 0.45 } else { 0.0 };
        let scrape_target = if alive { snd.scrape * 0.4 } else { 0.0 };
        smooth[2] += (skid_target - smooth[2]) * k_fast;
        smooth[3] += (scrape_target - smooth[3]) * k_fast;
        // roulement sur le plateau : discret, fondu un peu plus lent
        let deck_target = if alive { snd.deck * 0.35 } else { 0.0 };
        smooth[4] += (deck_target - smooth[4]) * (1.0 - (-8.0 * dt).exp());
        // roulage dans la boue
        let mud_target = if alive { snd.mud * 0.5 } else { 0.0 };
        smooth[5] += (mud_target - smooth[5]) * (1.0 - (-10.0 * dt).exp());

        tune(loops[0], smooth[0] * sfx, smooth[1].max(0.3));
        tune(loops[1], smooth[2] * sfx, 0.9 + 0.25 * snd.skid);
        tune(loops[3], smooth[4] * sfx, 0.8 + 0.4 * snd.deck);
        tune(loops[2], smooth[3] * sfx, 0.75 + 0.5 * snd.scrape);
        tune(loops[4], smooth[5] * sfx, 0.8 + 0.5 * snd.mud);

        // Sons joués une fois : chocs (petit / gros, comme les dégâts) et atterrissage
        if playing && voice.cooldown <= 0.0 && sfx > 0.001 {
            let hit = snd.impact;
            if hit >= SMALL_IMPACT_SPEED.get() * 0.8 {
                let (handle, vol) = if hit >= BIG_IMPACT_SPEED.get() {
                    (sounds.impact_big.clone(), 0.9)
                } else {
                    (sounds.impact_small.clone(), 0.35 + 0.4 * (hit / BIG_IMPACT_SPEED.get()))
                };
                commands.spawn((
                    AudioPlayer::new(handle),
                    PlaybackSettings::DESPAWN
                        .with_volume(Volume::new(vol * sfx))
                        .with_speed(0.9 + 0.2 * (time.elapsed_secs() * 7.3).sin().abs()),
                ));
                voice.cooldown = 0.15;
            } else if snd.deck_hit >= SMALL_IMPACT_SPEED.get() * 0.8 {
                let vol = (0.2 + 0.35 * (snd.deck_hit / BIG_IMPACT_SPEED.get())).min(0.55);
                commands.spawn((
                    AudioPlayer::new(sounds.deck_hit.clone()),
                    PlaybackSettings::DESPAWN
                        .with_volume(Volume::new(vol * sfx))
                        .with_speed(0.9 + 0.2 * (time.elapsed_secs() * 5.1).sin().abs()),
                ));
                voice.cooldown = 0.2;
            } else if snd.mud_hit >= SMALL_IMPACT_SPEED.get() * 0.8 {
                let vol = (0.25 + 0.4 * (snd.mud_hit / BIG_IMPACT_SPEED.get())).min(0.6);
                commands.spawn((
                    AudioPlayer::new(sounds.mud_hit.clone()),
                    PlaybackSettings::DESPAWN
                        .with_volume(Volume::new(vol * sfx))
                        .with_speed(0.85 + 0.25 * (time.elapsed_secs() * 6.7).sin().abs()),
                ));
                voice.cooldown = 0.2;
            } else if snd.land > 3.0 {
                commands.spawn((
                    AudioPlayer::new(sounds.landing.clone()),
                    PlaybackSettings::DESPAWN.with_volume(Volume::new((snd.land / 14.0).clamp(0.25, 1.0) * sfx)),
                ));
                voice.cooldown = 0.15;
            }
        }
        // Booster déclenché : turbo + souffle de flamme
        if playing && snd.boost_start && sfx > 0.001 {
            commands.spawn((AudioPlayer::new(items.booster.clone()), PlaybackSettings::DESPAWN.with_volume(Volume::new(0.8 * sfx))));
        }
        snd.boost_start = false;
        snd.impact = 0.0;
        snd.deck_hit = 0.0;
        snd.mud_hit = 0.0;
        snd.land = 0.0;
    }
}
