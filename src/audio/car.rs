//! Sons des voitures : moteur, crissements, chocs.

use crate::*;

// ───────────────────────── Sons de la voiture ─────────────────────────
// Sons générés par programme (assets/sounds) : moteur, crissement et
// frottement en boucle (volume et hauteur réglés en continu), chocs et
// atterrissage joués une fois.

#[derive(Resource)]
pub(crate) struct CarSounds {
    pub(crate) impact_small: Handle<AudioSource>,
    pub(crate) impact_big: Handle<AudioSource>,
    pub(crate) landing: Handle<AudioSource>,
}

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
    commands.insert_resource(CarSounds {
        impact_small: asset_server.load("sounds/choc_petit.ogg"),
        impact_big: asset_server.load("sounds/choc_gros.ogg"),
        landing: asset_server.load("sounds/atterrissage.ogg"),
    });
}

pub(crate) fn car_audio(
    mut commands: Commands,
    time: Res<Time>,
    sounds: Res<CarSounds>,
    screen: Res<State<AppState>>,
    mut car_q: Query<(&mut LocalCar, &SpinSpeed)>,
    engine: Query<&AudioSink, With<EngineSound>>,
    skid: Query<&AudioSink, With<SkidSound>>,
    scrape: Query<&AudioSink, With<ScrapeSound>>,
    // volumes et hauteurs lissés : [moteur vol, moteur hauteur, crissement, frottement]
    mut smooth: Local<[f32; 4]>,
    mut cooldown: Local<f32>,
) {
    let Ok((mut car, spin)) = car_q.get_single_mut() else { return };
    let dt = time.delta_secs().min(0.05);
    let playing = *screen.get() == AppState::Playing;
    *cooldown -= dt;

    // Moteur : sa hauteur suit la vitesse (par rapport au sol), plus haute
    // quand on accélère ; coupé hors partie et quand la voiture est hors service
    let ratio = (spin.0.abs() / MAX_SPEED).clamp(0.0, 1.5);
    let throttle = if car.snd_throttle { 1.0 } else { 0.0 };
    let engine_on = playing && !car.dead;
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
    let skid_target = if playing { car.snd_skid * 0.45 } else { 0.0 };
    let scrape_target = if playing { car.snd_scrape * 0.5 } else { 0.0 };
    smooth[2] += (skid_target - smooth[2]) * k_fast;
    smooth[3] += (scrape_target - smooth[3]) * k_fast;

    if let Ok(sink) = engine.get_single() {
        sink.set_volume(smooth[0]);
        sink.set_speed(smooth[1].max(0.3));
    }
    if let Ok(sink) = skid.get_single() {
        sink.set_volume(smooth[2]);
        sink.set_speed(0.9 + 0.25 * car.snd_skid);
    }
    if let Ok(sink) = scrape.get_single() {
        sink.set_volume(smooth[3]);
        sink.set_speed(0.75 + 0.5 * car.snd_scrape);
    }

    // Sons joués une fois : chocs (petit / gros, comme les dégâts) et atterrissage
    if playing && *cooldown <= 0.0 {
        let hit = car.snd_impact;
        if hit >= SMALL_IMPACT_SPEED * 0.8 {
            let (handle, vol) = if hit >= BIG_IMPACT_SPEED {
                (sounds.impact_big.clone(), 0.9)
            } else {
                (sounds.impact_small.clone(), 0.35 + 0.4 * (hit / BIG_IMPACT_SPEED))
            };
            commands.spawn((
                AudioPlayer::new(handle),
                PlaybackSettings::DESPAWN
                    .with_volume(Volume::new(vol))
                    .with_speed(0.9 + 0.2 * (time.elapsed_secs() * 7.3).sin().abs()),
            ));
            *cooldown = 0.15;
        } else if car.snd_land > 3.0 {
            commands.spawn((
                AudioPlayer::new(sounds.landing.clone()),
                PlaybackSettings::DESPAWN.with_volume(Volume::new((car.snd_land / 14.0).clamp(0.25, 1.0))),
            ));
            *cooldown = 0.15;
        }
    }
    car.snd_impact = 0.0;
    car.snd_land = 0.0;
}
