//! Musiques, ambiance et sons d'interface.

use crate::*;

// ───────────────────────── Sons d'ambiance et des menus ─────────────────────────

#[derive(Resource)]
pub(crate) struct UiSounds {
    pub(crate) hover: Handle<AudioSource>,
    pub(crate) click: Handle<AudioSource>,
    pub(crate) toggle: Handle<AudioSource>,
    pub(crate) spray: Handle<AudioSource>,
    pub(crate) dropper: Handle<AudioSource>,
    /// Un niveau de plus (écran de fin)
    pub(crate) level: Handle<AudioSource>,
}

#[derive(Component)]
pub(crate) struct MenuMusic;
/// La musique de course : celle du décor du circuit
#[derive(Component)]
pub(crate) struct RaceMusic(&'static str);
#[derive(Component)]
pub(crate) struct AmbientSound;

/// La musique qui va avec le décor (composées par `outils/musiques.py`)
fn race_music_file() -> &'static str {
    match theme() {
        Theme::City => "sounds/musique_nuit.ogg",
        Theme::Lava => "sounds/musique_volcan.ogg",
        Theme::Moon => "sounds/musique_lune.ogg",
        Theme::Attic => "sounds/musique_grenier.ogg",
        Theme::Colosseum => "sounds/musique_colisee.ogg",
        Theme::Lagoon => "sounds/musique_lagon.ogg",
        Theme::War => "sounds/musique_guerre.ogg",
        Theme::Meadow => "sounds/musique_jour.ogg",
        Theme::West => "sounds/musique_couchant.ogg",
        Theme::Skycity => "sounds/musique_alien.ogg",
        Theme::None => "sounds/musique_course.ogg",
    }
}

pub(crate) fn setup_ambience_sounds(commands: &mut Commands, asset_server: &AssetServer) {
    let looped = |path: &'static str| {
        (
            AudioPlayer::new(asset_server.load(path)),
            PlaybackSettings::LOOP.with_volume(Volume::new(0.0)),
        )
    };
    commands.spawn((looped("sounds/musique_menu.ogg"), MenuMusic));
    commands.spawn((looped(race_music_file()), RaceMusic(race_music_file())));
    commands.spawn((looped("sounds/ambiance.ogg"), AmbientSound));
    commands.insert_resource(UiSounds {
        hover: asset_server.load("sounds/ui_survol.ogg"),
        click: asset_server.load("sounds/ui_clic.ogg"),
        toggle: asset_server.load("sounds/ui_case.ogg"),
        spray: asset_server.load("sounds/pistolet.ogg"),
        dropper: asset_server.load("sounds/pipette.ogg"),
        level: asset_server.load("sounds/niveau.ogg"),
    });
}

pub(crate) fn play_ui(commands: &mut Commands, settings: &Settings, sound: &Handle<AudioSource>, volume: f32) {
    let volume = volume * settings.sfx_gain();
    if volume <= 0.0 {
        return;
    }
    commands.spawn((AudioPlayer::new(sound.clone()), PlaybackSettings::DESPAWN.with_volume(Volume::new(volume))));
}

/// Musique (menu ou course, en fondu enchaîné) et ambiance extérieure (la
/// boue sous les roues est jouée par chaque voiture, voir `car_audio`)
#[allow(clippy::too_many_arguments)]
pub(crate) fn ambience_audio(
    (mut commands, asset_server): (Commands, Res<AssetServer>),
    // temps réel : les fondus continuent même quand la partie est en pause
    time: Res<Time<Real>>,
    screen: Res<State<AppState>>,
    (settings, roar): (Res<Settings>, Res<crate::world::scenery::colosseum::Roar>),
    menu_music: Query<&AudioSink, With<MenuMusic>>,
    (race_music, victory): (Query<(Entity, &RaceMusic, Option<&AudioSink>)>, Res<Victory>),
    ambient: Query<&AudioSink, With<AmbientSound>>,
    // volumes lissés : [musique menu, musique course, ambiance]
    mut smooth: Local<[f32; 3]>,
) {
    let dt = time.delta_secs().min(0.05);
    let playing = *screen.get() == AppState::Playing;
    let wanted = race_music_file();
    let changing = race_music.iter().any(|(_, m, _)| m.0 != wanted);
    // (Colisée : plus forte, mais couverte par la foule pendant une ola)
    let music_volume = match theme() {
        Theme::Colosseum => (RACE_MUSIC.get() * COLISEE_MUSIC.get()).min(1.0) * (1.0 - 0.9 * roar.0),
        Theme::Lagoon => (RACE_MUSIC.get() * LAGOON_MUSIC.get()).min(1.0),
        Theme::War => (RACE_MUSIC.get() * WAR_MUSIC.get()).min(1.0),
        Theme::Meadow => (RACE_MUSIC.get() * MEADOW_MUSIC.get()).min(1.0),
        Theme::West => (RACE_MUSIC.get() * WEST_MUSIC.get()).min(1.0),
        Theme::Skycity => (RACE_MUSIC.get() * ALIEN_MUSIC.get()).min(1.0),
        _ => RACE_MUSIC.get(),
    };
    let targets = [
        // (la danse du vainqueur a sa propre musique)
        if playing || victory.running() { 0.0 } else { 0.4 },
        // (changement de décor : l'ancienne musique s'éteint d'abord)
        if playing && !changing { music_volume } else { 0.0 },
        if playing { 0.3 } else { 0.15 },
    ];
    let slow = 1.0 - (-1.5 * dt).exp(); // fondu de musique d'environ une seconde
    for i in 0..3 {
        smooth[i] += (targets[i] - smooth[i]) * slow;
    }
    let (music, sfx) = (settings.music_gain(), settings.sfx_gain());
    if let Ok(s) = menu_music.get_single() {
        s.set_volume(smooth[0] * music);
    }
    for (e, m, sink) in &race_music {
        if m.0 != wanted && smooth[1] < 0.01 {
            commands.entity(e).despawn_recursive();
            commands.spawn((AudioPlayer::new(asset_server.load(wanted)), PlaybackSettings::LOOP.with_volume(Volume::new(0.0)), RaceMusic(wanted)));
        } else if let Some(s) = sink {
            s.set_volume(smooth[1] * music);
        }
    }
    if let Ok(s) = ambient.get_single() {
        s.set_volume(smooth[2] * sfx);
    }
}
