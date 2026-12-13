//! Sons des voitures : moteur, crissements, chocs.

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
}

// ───────────────────────── Sons de la voiture ─────────────────────────
// Sons générés par programme (assets/sounds) : moteur, crissement et
// frottement en boucle (volume et hauteur réglés en continu), chocs et
// atterrissage joués une fois.

#[derive(Resource)]
pub(crate) struct CarSounds {
    pub(crate) impact_small: Handle<AudioSource>,
    pub(crate) impact_big: Handle<AudioSource>,
    pub(crate) landing: Handle<AudioSource>,
    /// Petit choc sourd sur le plateau du camion
    pub(crate) deck_hit: Handle<AudioSource>,
    /// Petit choc mouillé dans la boue
    pub(crate) mud_hit: Handle<AudioSource>,
}

/// Boucle : roulement des pneus sur la tôle du plateau
#[derive(Component)]
pub(crate) struct DeckSound;

#[derive(Component)]
pub(crate) struct EngineSound;
#[derive(Component)]
pub(crate) struct SkidSound;
#[derive(Component)]
pub(crate) struct ScrapeSound;

pub(crate) fn setup_car_sounds(commands: &mut Commands, asset_server: &AssetServer) {
    // Les boucles démarrent muettes ; `car_audio` règle leur volume
    let looped = |path: &'static str| {
        (
            AudioPlayer::new(asset_server.load(path)),
            PlaybackSettings::LOOP.with_volume(Volume::new(0.0)),
        )
    };
    commands.spawn((looped("sounds/moteur.ogg"), EngineSound));
    commands.spawn((looped("sounds/crissement.ogg"), SkidSound));
    commands.spawn((looped("sounds/frottement.ogg"), ScrapeSound));
    commands.spawn((looped("sounds/plateau.ogg"), DeckSound));
    commands.insert_resource(CarSounds {
        impact_small: asset_server.load("sounds/choc_petit.ogg"),
        impact_big: asset_server.load("sounds/choc_gros.ogg"),
        landing: asset_server.load("sounds/atterrissage.ogg"),
        deck_hit: asset_server.load("sounds/plateau_choc.ogg"),
        mud_hit: asset_server.load("sounds/boue_choc.ogg"),
    });
}

pub(crate) fn car_audio(
    mut commands: Commands,
    // temps réel : les sons s'éteignent en douceur même quand la partie est en pause
    time: Res<Time<Real>>,
    sounds: Res<CarSounds>,
    settings: Res<Settings>,
    screen: Res<State<AppState>>,
    mut car_q: Query<(&mut CarAudioState, &Health, &SpinSpeed), With<LocalCar>>,
    engine: Query<&AudioSink, With<EngineSound>>,
    skid: Query<&AudioSink, With<SkidSound>>,
    scrape: Query<&AudioSink, With<ScrapeSound>>,
    deck: Query<&AudioSink, With<DeckSound>>,
    // volumes et hauteurs lissés : [moteur vol, moteur hauteur, crissement, frottement, plateau]
    mut smooth: Local<[f32; 5]>,
    mut cooldown: Local<f32>,
) {
    let Ok((mut snd, health, spin)) = car_q.get_single_mut() else { return };
    let dt = time.delta_secs().min(0.05);
    let playing = *screen.get() == AppState::Playing;
    *cooldown -= dt;

    // Moteur : sa hauteur suit la vitesse (par rapport au sol), plus haute
    // quand on accélère ; coupé hors partie et quand la voiture est hors service
    let ratio = (spin.0.abs() / MAX_SPEED).clamp(0.0, 1.5);
    let throttle = if snd.throttle { 1.0 } else { 0.0 };
    let engine_on = playing && !health.dead;
    let target_vol = if engine_on { 0.25 + 0.15 * throttle + 0.15 * ratio.min(1.0) } else { 0.0 };
    let target_pitch = 0.65 + 1.25 * ratio + 0.08 * throttle;
    let k_vol = 1.0 - (-6.0 * dt).exp();
    let k_pitch = 1.0 - (-4.0 * dt).exp();
    if smooth[1] == 0.0 {
        smooth[1] = 0.65;
    }
    smooth[0] += (target_vol - smooth[0]) * k_vol;
    smooth[1] += (target_pitch - smooth[1]) * k_pitch;
    // crissement et frottement réagissent vite
    let k_fast = 1.0 - (-14.0 * dt).exp();
    let skid_target = if playing { snd.skid * 0.45 } else { 0.0 };
    let scrape_target = if playing { snd.scrape * 0.5 } else { 0.0 };
    smooth[2] += (skid_target - smooth[2]) * k_fast;
    smooth[3] += (scrape_target - smooth[3]) * k_fast;

    let sfx = settings.sfx_gain();
    if let Ok(sink) = engine.get_single() {
        sink.set_volume(smooth[0] * sfx);
        sink.set_speed(smooth[1].max(0.3));
    }
    if let Ok(sink) = skid.get_single() {
        sink.set_volume(smooth[2] * sfx);
        sink.set_speed(0.9 + 0.25 * snd.skid);
    }
    // roulement sur le plateau : discret, fondu un peu plus lent
    let deck_target = if playing { snd.deck * 0.35 } else { 0.0 };
    smooth[4] += (deck_target - smooth[4]) * (1.0 - (-8.0 * dt).exp());
    if let Ok(sink) = deck.get_single() {
        sink.set_volume(smooth[4] * sfx);
        sink.set_speed(0.8 + 0.4 * snd.deck);
    }
    if let Ok(sink) = scrape.get_single() {
        sink.set_volume(smooth[3] * sfx);
        sink.set_speed(0.75 + 0.5 * snd.scrape);
    }

    // Sons joués une fois : chocs (petit / gros, comme les dégâts) et atterrissage
    if playing && *cooldown <= 0.0 {
        let hit = snd.impact;
        if hit >= SMALL_IMPACT_SPEED * 0.8 {
            let (handle, vol) = if hit >= BIG_IMPACT_SPEED {
                (sounds.impact_big.clone(), 0.9)
            } else {
                (sounds.impact_small.clone(), 0.35 + 0.4 * (hit / BIG_IMPACT_SPEED))
            };
            commands.spawn((
                AudioPlayer::new(handle),
                PlaybackSettings::DESPAWN
                    .with_volume(Volume::new(vol * sfx))
                    .with_speed(0.9 + 0.2 * (time.elapsed_secs() * 7.3).sin().abs()),
            ));
            *cooldown = 0.15;
        } else if snd.deck_hit >= SMALL_IMPACT_SPEED * 0.8 {
            let vol = (0.2 + 0.35 * (snd.deck_hit / BIG_IMPACT_SPEED)).min(0.55);
            commands.spawn((
                AudioPlayer::new(sounds.deck_hit.clone()),
                PlaybackSettings::DESPAWN
                    .with_volume(Volume::new(vol * sfx))
                    .with_speed(0.9 + 0.2 * (time.elapsed_secs() * 5.1).sin().abs()),
            ));
            *cooldown = 0.2;
        } else if snd.mud_hit >= SMALL_IMPACT_SPEED * 0.8 {
            let vol = (0.25 + 0.4 * (snd.mud_hit / BIG_IMPACT_SPEED)).min(0.6);
            commands.spawn((
                AudioPlayer::new(sounds.mud_hit.clone()),
                PlaybackSettings::DESPAWN
                    .with_volume(Volume::new(vol * sfx))
                    .with_speed(0.85 + 0.25 * (time.elapsed_secs() * 6.7).sin().abs()),
            ));
            *cooldown = 0.2;
        } else if snd.land > 3.0 {
            commands.spawn((
                AudioPlayer::new(sounds.landing.clone()),
                PlaybackSettings::DESPAWN.with_volume(Volume::new((snd.land / 14.0).clamp(0.25, 1.0) * sfx)),
            ));
            *cooldown = 0.15;
        }
    }
    snd.impact = 0.0;
    snd.deck_hit = 0.0;
    snd.mud_hit = 0.0;
    snd.land = 0.0;
}
