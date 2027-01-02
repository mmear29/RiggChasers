//! Sons des objets (roquette, huile, booster), du camion, et des voitures
//! des autres joueurs (qui font les mêmes bruits que la nôtre).

use crate::*;

/// Sons des objets
#[derive(Resource)]
pub(crate) struct ItemSounds {
    pub(crate) rocket_launch: Handle<AudioSource>,
    /// Sifflement/grondement de la roquette en vol (boucle)
    pub(crate) rocket_loop: Handle<AudioSource>,
    pub(crate) rocket_bang: Handle<AudioSource>,
    pub(crate) oil: Handle<AudioSource>,
    /// Rouler dedans : goudron et multicolore, puis collante (boucles)
    pub(crate) oil_roll: Handle<AudioSource>,
    pub(crate) glue_roll: Handle<AudioSource>,
    pub(crate) booster: Handle<AudioSource>,
    /// Bouclier : activation et fin (même son), et bourdonnement pendant
    pub(crate) shield: Handle<AudioSource>,
    pub(crate) shield_loop: Handle<AudioSource>,
    /// Mine : posée (choc métallique), bip du bouton
    pub(crate) mine_drop: Handle<AudioSource>,
    pub(crate) mine_beep: Handle<AudioSource>,
}

/// Sons du camion et de ses événements
#[derive(Resource)]
pub(crate) struct TruckSounds {
    pub(crate) engine: Handle<AudioSource>,
    pub(crate) ramps: Handle<AudioSource>,
    pub(crate) horn: Handle<AudioSource>,
    pub(crate) smoke: Handle<AudioSource>,
    pub(crate) crate_drag: Handle<AudioSource>,
    pub(crate) crate_hit: Handle<AudioSource>,
    pub(crate) special: Handle<AudioSource>,
    /// Danse du vainqueur
    pub(crate) victory: Handle<AudioSource>,
    /// Défilé de l'équipe gagnante, et klaxon de ses voitures
    pub(crate) parade: Handle<AudioSource>,
    pub(crate) beep: Handle<AudioSource>,
    pub(crate) pump_rise: Handle<AudioSource>,
    pub(crate) pump_fill: Handle<AudioSource>,
}

pub(crate) fn load_sfx(mut commands: Commands, asset_server: Res<AssetServer>) {
    insert_sfx(&mut commands, &asset_server);
}

/// Sons des objets et du camion (chemins remplacés par le mode en cours)
pub(crate) fn insert_sfx(commands: &mut Commands, asset_server: &AssetServer) {
    commands.insert_resource(ItemSounds {
        rocket_launch: asset_server.load(asset_path("sounds/roquette_tir.ogg")),
        rocket_loop: asset_server.load(asset_path("sounds/roquette_vol.ogg")),
        rocket_bang: asset_server.load(asset_path("sounds/roquette_bang.ogg")),
        oil: asset_server.load(asset_path("sounds/huile.ogg")),
        oil_roll: asset_server.load(asset_path("sounds/huile_roule.ogg")),
        glue_roll: asset_server.load(asset_path("sounds/huile_colle.ogg")),
        booster: asset_server.load(asset_path("sounds/booster.ogg")),
        shield: asset_server.load(asset_path("sounds/bouclier.ogg")),
        shield_loop: asset_server.load(asset_path("sounds/bouclier_boucle.ogg")),
        mine_drop: asset_server.load(asset_path("sounds/mine_pose.ogg")),
        mine_beep: asset_server.load(asset_path("sounds/mine_bip.ogg")),
    });
    commands.insert_resource(TruckSounds {
        engine: asset_server.load(asset_path("sounds/camion_moteur.ogg")),
        ramps: asset_server.load(asset_path("sounds/camion_rampes.ogg")),
        horn: asset_server.load(asset_path("sounds/camion_klaxon.ogg")),
        smoke: asset_server.load(asset_path("sounds/fumee.ogg")),
        crate_drag: asset_server.load(asset_path("sounds/caisse_trainee.ogg")),
        crate_hit: asset_server.load(asset_path("sounds/caisse_choc.ogg")),
        special: asset_server.load(asset_path("sounds/special.ogg")),
        victory: asset_server.load(asset_path("sounds/victoire.ogg")),
        parade: asset_server.load(asset_path("sounds/defile.ogg")),
        beep: asset_server.load(asset_path("sounds/pouet.ogg")),
        pump_rise: asset_server.load(asset_path("sounds/borne.ogg")),
        pump_fill: asset_server.load(asset_path("sounds/pompe.ogg")),
    });
}

/// Joue un son une fois, à un endroit (moins fort de loin)
pub(crate) fn play_at(commands: &mut Commands, handle: &Handle<AudioSource>, volume: f32, speed: f32) {
    if volume > 0.002 {
        commands.spawn((
            AudioPlayer::new(handle.clone()),
            PlaybackSettings::DESPAWN.with_volume(Volume::new(volume)).with_speed(speed),
        ));
    }
}

/// Boucle sonore rangée sous une entité (roquette, caisse...) : son volume
/// suit la distance au joueur
#[derive(Component)]
pub(crate) struct LoopVoice {
    pub(crate) base: f32,
}

/// Roquettes : départ, sifflement en vol, et « bang » à l'explosion ;
/// flaques d'huile : « bloup » quand elles sont lâchées
#[allow(clippy::too_many_arguments)]
pub(crate) fn item_audio(
    mut commands: Commands,
    sounds: Res<ItemSounds>,
    settings: Res<Settings>,
    listener: Res<Listener>,
    screen: Res<State<AppState>>,
    new_rockets: Query<(Entity, &Transform), Added<RocketVisual>>,
    new_oil: Query<&Transform, Added<OilVisual>>,
    mut explosions: EventReader<BoomSound>,
    loops: Query<(&LoopVoice, &AudioSink, &Parent)>,
    owners: Query<&GlobalTransform>,
    (new_bubbles, new_pops, new_mines, mut beeps): (
        Query<(Entity, &Transform), Added<ShieldBubble>>,
        Query<&Transform, Added<ShieldPop>>,
        Query<&Transform, Added<MineVisual>>,
        EventReader<MineBeep>,
    ),
) {
    let sfx = settings.sfx_gain();
    let playing = *screen.get() == AppState::Playing;
    for (e, tf) in &new_rockets {
        let g = sfx * listener.gain_at(tf.translation);
        play_at(&mut commands, &sounds.rocket_launch, 0.9 * g, 1.0);
        let voice = commands
            .spawn((
                AudioPlayer::new(sounds.rocket_loop.clone()),
                PlaybackSettings::LOOP.with_volume(Volume::new(0.0)),
                LoopVoice { base: 0.55 },
            ))
            .id();
        commands.entity(e).add_child(voice);
    }
    // bouclier : « vouiiip » électronique à l'activation, bourdonnement
    // pendant (rangé sous la bulle : il s'arrête avec elle), même son à la fin
    for (e, tf) in &new_bubbles {
        play_at(&mut commands, &sounds.shield, SHIELD_SOUND_VOLUME.get() * sfx * listener.gain_at(tf.translation), 1.0);
        let voice = commands
            .spawn((
                AudioPlayer::new(sounds.shield_loop.clone()),
                PlaybackSettings::LOOP.with_volume(Volume::new(0.0)),
                LoopVoice { base: SHIELD_HUM_VOLUME.get() },
            ))
            .id();
        commands.entity(e).add_child(voice);
    }
    for tf in &new_pops {
        play_at(&mut commands, &sounds.shield, SHIELD_SOUND_VOLUME.get() * sfx * listener.gain_at(tf.translation), 1.0);
    }
    // mine : choc métallique quand on la pose, bip qu'on n'entend que tout près
    if playing {
        for tf in &new_mines {
            play_at(&mut commands, &sounds.mine_drop, 0.8 * sfx * listener.gain_at(tf.translation), 1.0);
        }
    }
    for MineBeep(p) in beeps.read() {
        let d = listener.distance(*p).unwrap_or(f32::INFINITY);
        let k = (1.0 - d / MINE_BEEP_RANGE.get().max(0.1)).max(0.0);
        play_at(&mut commands, &sounds.mine_beep, MINE_BEEP_VOLUME.get() * sfx * k * k, 1.0);
    }
    for tf in &new_oil {
        play_at(&mut commands, &sounds.oil, 0.8 * sfx * listener.gain_at(tf.translation), 1.0);
    }
    for BoomSound(p, power) in explosions.read() {
        // une explosion s'entend de plus loin (une mine, un peu moins fort
        // et un peu plus aigu)
        let g = sfx * listener.gain_at(*p).sqrt() * power.clamp(0.3, 1.5);
        play_at(&mut commands, &sounds.rocket_bang, g, 0.95 / power.clamp(0.5, 1.5).sqrt());
    }
    // les boucles (roquettes, caisse...) : moins fort de loin, muettes hors partie
    for (lv, sink, parent) in &loops {
        let pos = owners.get(parent.get()).map(|g| g.translation()).unwrap_or(Vec3::ZERO);
        let v = if playing { lv.base * sfx * listener.gain_at(pos) } else { 0.0 };
        sink.set_volume(v);
    }
}

/// Le camion : gros diesel grave (plus aigu quand il accélère) et rampes qui
/// raclent le sol
#[derive(Default)]
pub(crate) struct TruckVoice {
    engine: Option<Entity>,
    ramps: Option<Entity>,
    smooth: [f32; 2],
    /// Moteur des nouveaux sons (`CAR_SOUNDS`)
    real: bool,
}

pub(crate) fn truck_audio(
    mut commands: Commands,
    time: Res<Time<Real>>,
    (sounds, cars): (Res<TruckSounds>, Res<CarSounds>),
    settings: Res<Settings>,
    listener: Res<Listener>,
    screen: Res<State<AppState>>,
    ground: Res<Ground>,
    truck: Query<(&Transform, &Truck)>,
    sinks: Query<&AudioSink>,
    mut voice: Local<TruckVoice>,
) {
    let Ok((tf, truck)) = truck.get_single() else { return };
    let real = crate::audio::engine::real_sounds();
    if voice.real != real {
        // (on vient de changer de sons dans F1)
        for e in [voice.engine.take(), voice.ramps.take()].into_iter().flatten() {
            commands.entity(e).despawn_recursive();
        }
        voice.real = real;
    }
    if voice.engine.is_none() {
        let mut looped = |h: &Handle<AudioSource>| {
            commands.spawn((AudioPlayer::new(h.clone()), PlaybackSettings::LOOP.with_volume(Volume::new(0.0)))).id()
        };
        voice.engine = Some(looped(if real { &cars.real.truck } else { &sounds.engine }));
        voice.ramps = Some(looped(&sounds.ramps));
    }
    let dt = time.delta_secs().min(0.05);
    let playing = *screen.get() == AppState::Playing;
    let g = if playing { settings.sfx_gain() * listener.gain_at(tf.translation) } else { 0.0 };
    let ratio = (truck.speed / TRUCK_SPEED.get()).clamp(0.0, 1.6);
    // rampes : seulement quand leur bout traîne par terre
    let dragging = ground.obstacles.first().is_some_and(|obs| {
        obs.segments.iter().take(2).any(|s| {
            let p = obs.anchor + obs.forward() * s.u_start + obs.right() * ((s.v_min + s.v_max) * 0.5);
            obs.base_y + obs.slope * s.u_start + s.h_start - ground.terrain.height(p.x, p.y) < 0.2
        })
    });
    let k = 1.0 - (-5.0 * dt).exp();
    let eng = 0.45 * (0.6 + 0.4 * ratio.min(1.0));
    let ramp = if dragging { 0.22 * ratio.min(1.0) } else { 0.0 };
    voice.smooth[0] += (eng - voice.smooth[0]) * k;
    voice.smooth[1] += (ramp - voice.smooth[1]) * k;
    if let Some(s) = voice.engine.and_then(|e| sinks.get(e).ok()) {
        s.set_volume(voice.smooth[0] * g);
        s.set_speed(0.8 + 0.35 * ratio);
    }
    if let Some(s) = voice.ramps.and_then(|e| sinks.get(e).ok()) {
        s.set_volume(voice.smooth[1] * g);
        s.set_speed(0.85 + 0.3 * ratio);
    }
}

/// Ce qu'on devine du mouvement d'une voiture d'un autre joueur, pour ses sons
#[derive(Component, Default)]
pub(crate) struct RemoteSoundTrack {
    last_pos: Option<Vec3>,
    vel: Vec3,
    was_boosting: bool,
}

/// Les voitures des autres joueurs font les mêmes sons que la nôtre (moteur,
/// crissements, chocs, atterrissages, boue, plateau, booster), devinés à
/// partir de leurs mouvements — sauf les sons des soins
pub(crate) fn remote_car_audio(
    mut commands: Commands,
    time: Res<Time>,
    sounds: Res<CarSounds>,
    ground: Res<Ground>,
    mut cars: Query<
        (Entity, &Transform, &RemoteMotion, Option<&mut CarAudioState>, Option<&mut RemoteSoundTrack>),
        With<RemoteCar>,
    >,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (e, tf, motion, snd, track) in &mut cars {
        let (Some(mut snd), Some(mut track)) = (snd, track) else {
            // nouvelle voiture : ses boucles (rangées sous elle : elles
            // disparaissent avec elle)
            let voice = CarVoice::spawn_under(&mut commands, &sounds, Some(e));
            commands.entity(e).insert((voice, CarAudioState::default(), RemoteSoundTrack::default()));
            continue;
        };
        let p = tf.translation;
        let Some(last) = track.last_pos.replace(p) else { continue };
        if p.distance(last) > 6.0 {
            track.vel = Vec3::ZERO; // réapparition : pas un choc
            continue;
        }
        let v = (p - last) / dt;
        let before = track.vel;
        track.vel = track.vel.lerp(v, 0.35);
        let fwd = (tf.rotation * Vec3::NEG_Z).xz().normalize_or_zero();
        let flat = track.vel.xz();
        let lat = flat.dot(Vec2::new(-fwd.y, fwd.x)).abs();
        let speed = flat.length();
        let terrain = ground.terrain.height(p.x, p.z);
        let support = ground_height_at(&ground, p.x, p.z);
        let on_ground = p.y - support < 0.6;
        // (sur le camion : bruit de plateau ; sur la station, non : pas de boue)
        let raised = support > terrain + 0.05 && on_ground;
        let on_truck = raised && ground.obstacles.iter().any(|o| o.carrier && o.top_at(p.x, p.z).is_some());
        let on_station = raised && !on_truck;
        snd.throttle = flat.dot(fwd) > 2.0 && (flat - before.xz()).dot(fwd) >= 0.0;
        snd.skid = if on_ground { ((lat - 2.5) / 8.0).clamp(0.0, 1.0) } else { 0.0 };
        (snd.slide, snd.brake) = (snd.skid, 0.0);
        snd.roll = if on_ground { (speed / MAX_SPEED.get()).min(1.2) } else { 0.0 };
        snd.soft = if raised { 0.0 } else { soil_softness_at(p.xz()).clamp(0.0, 1.0) };
        snd.mud = if on_ground && !on_truck && !on_station { (speed / 25.0).clamp(0.0, 1.0) * soil_softness_at(p.xz()).min(1.0) } else { 0.0 };
        snd.deck = if on_truck { (speed / 12.0).clamp(0.0, 1.0) } else { 0.0 };
        // brusque changement de vitesse à l'horizontale : un choc
        let jolt = (track.vel.xz() - before.xz()).length();
        if jolt > SMALL_IMPACT_SPEED.get() * 0.8 {
            snd.impact = snd.impact.max(jolt);
        }
        // fin d'une chute rapide : atterrissage
        if before.y < -4.0 && track.vel.y > -1.0 && on_ground {
            snd.land = snd.land.max(-before.y);
        }
        if motion.boosting && !track.was_boosting {
            snd.boost_start = true;
        }
        track.was_boosting = motion.boosting;
    }
}

/// Le bruit d'une voiture dans l'huile, et ce qu'il en reste (1 dedans)
#[derive(Component)]
pub(crate) struct OilVoice {
    kind: OilKind,
    level: f32,
    shown: f32,
}

/// Rouler dans une huile s'entend : ça patauge (goudron, multicolore, un peu
/// plus aigu) ou ça se décolle (mauve), plus fort en roulant vite, puis ça
/// s'éteint en une seconde environ après la flaque
pub(crate) fn oil_audio(
    mut commands: Commands,
    time: Res<Time<Real>>,
    sounds: Res<ItemSounds>,
    settings: Res<Settings>,
    listener: Res<Listener>,
    screen: Res<State<AppState>>,
    cars: Query<(Entity, &Transform, &Tar, &SpinSpeed)>,
    mut voices: Query<(Entity, &Parent, &mut OilVoice, Option<&AudioSink>)>,
) {
    let dt = time.delta_secs().min(0.05);
    let playing = *screen.get() == AppState::Playing;
    let mut heard: HashSet<Entity> = HashSet::new();
    for (voice, parent, mut v, sink) in &mut voices {
        let Ok((car, tf, tar, spin)) = cars.get(parent.get()) else { continue };
        let inside = tar.wading();
        if inside.is_some_and(|k| (k == OilKind::Glue) != (v.kind == OilKind::Glue)) {
            commands.entity(voice).despawn_recursive(); // une autre huile
            continue;
        }
        heard.insert(car);
        v.level = if inside.is_some() { 1.0 } else { v.level * (-2.2 * dt).exp() };
        let rolling = (spin.0.abs() / 6.0).min(1.0);
        let wanted = if playing { v.level * rolling } else { 0.0 };
        v.shown += (wanted - v.shown) * (1.0 - (-25.0 * dt).exp());
        if v.level < 0.03 {
            commands.entity(voice).despawn_recursive();
            continue;
        }
        if let Some(sink) = sink {
            sink.set_volume(v.shown * OIL_SOUND_VOLUME.get() * settings.sfx_gain() * listener.gain_at(tf.translation));
            #[cfg(feature = "banc")]
            if crate::banc::env_or("BANC_JOUEUR", 0u8) == 1 {
                println!("SON huile {:?} niveau={:.2} volume={:.4} en_marche={}", v.kind, v.shown, sink.volume(), !sink.is_paused());
            }
            sink.set_speed(0.85 + 0.35 * (spin.0.abs() / 25.0).min(1.0) + if v.kind == OilKind::Rainbow { 0.25 } else { 0.0 });
        }
    }
    for (car, _, tar, _) in &cars {
        let Some(kind) = tar.wading().filter(|_| playing && !heard.contains(&car)) else { continue };
        let sound = if kind == OilKind::Glue { &sounds.glue_roll } else { &sounds.oil_roll };
        let voice = commands
            .spawn((AudioPlayer::new(sound.clone()), PlaybackSettings::LOOP.with_volume(Volume::new(0.0)), OilVoice { kind, level: 1.0, shown: 0.0 }))
            .id();
        commands.entity(car).add_child(voice);
    }
}

/// Le « pschhh » d'une voiture qui lâche de la fumée (objet)
#[derive(Component)]
pub(crate) struct SmokeVoice;

pub(crate) fn smoke_audio(
    mut commands: Commands,
    sounds: Res<TruckSounds>,
    cars: Query<(Entity, Option<&ActiveEffects>, Option<&RemoteMotion>), Or<(With<DrivenCar>, With<RemoteCar>)>>,
    voices: Query<(Entity, &Parent), With<SmokeVoice>>,
) {
    for (e, effects, motion) in &cars {
        let on = effects.is_some_and(|e| e.smoke_time > 0.0) || motion.is_some_and(|m| m.smoking);
        let voice = voices.iter().find(|(_, p)| p.get() == e).map(|(v, _)| v);
        match voice {
            None if on => {
                let v = commands
                    .spawn((
                        AudioPlayer::new(sounds.smoke.clone()),
                        PlaybackSettings::LOOP.with_volume(Volume::new(0.0)),
                        LoopVoice { base: FUMI_SOUND_VOLUME.get() },
                        SmokeVoice,
                    ))
                    .id();
                commands.entity(e).add_child(v);
            }
            Some(v) if !on => commands.entity(v).despawn_recursive(),
            _ => {}
        }
    }
}
