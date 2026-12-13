//! Musiques, ambiance et sons d'interface.

use crate::*;

// ───────────────────────── Sons d'ambiance et des menus ─────────────────────────

#[derive(Resource)]
pub(crate) struct UiSounds {
    pub(crate) hover: Handle<AudioSource>,
    pub(crate) click: Handle<AudioSource>,
    pub(crate) toggle: Handle<AudioSource>,
}

#[derive(Component)]
pub(crate) struct MenuMusic;
#[derive(Component)]
pub(crate) struct RaceMusic;
#[derive(Component)]
pub(crate) struct AmbientSound;
#[derive(Component)]
pub(crate) struct MudSound;

pub(crate) fn setup_ambience_sounds(commands: &mut Commands, asset_server: &AssetServer) {
    let looped = |path: &'static str| {
        (
            AudioPlayer::new(asset_server.load(path)),
            PlaybackSettings::LOOP.with_volume(Volume::new(0.0)),
        )
    };
    commands.spawn((looped("sounds/musique_menu.ogg"), MenuMusic));
    commands.spawn((looped("sounds/musique_course.ogg"), RaceMusic));
    commands.spawn((looped("sounds/ambiance.ogg"), AmbientSound));
    commands.spawn((looped("sounds/boue.ogg"), MudSound));
    commands.insert_resource(UiSounds {
        hover: asset_server.load("sounds/ui_survol.ogg"),
        click: asset_server.load("sounds/ui_clic.ogg"),
        toggle: asset_server.load("sounds/ui_case.ogg"),
    });
}

pub(crate) fn play_ui(commands: &mut Commands, settings: &Settings, sound: &Handle<AudioSource>, volume: f32) {
    let volume = volume * settings.sfx_gain();
    if volume <= 0.0 {
        return;
    }
    commands.spawn((AudioPlayer::new(sound.clone()), PlaybackSettings::DESPAWN.with_volume(Volume::new(volume))));
}

/// Musique (menu ou course, en fondu enchaîné), ambiance extérieure et boue
pub(crate) fn ambience_audio(
    // temps réel : les fondus continuent même quand la partie est en pause
    time: Res<Time<Real>>,
    screen: Res<State<AppState>>,
    settings: Res<Settings>,
    car_q: Query<&CarAudioState, With<LocalCar>>,
    menu_music: Query<&AudioSink, With<MenuMusic>>,
    race_music: Query<&AudioSink, With<RaceMusic>>,
    ambient: Query<&AudioSink, With<AmbientSound>>,
    mud: Query<&AudioSink, With<MudSound>>,
    // volumes lissés : [musique menu, musique course, ambiance, boue]
    mut smooth: Local<[f32; 4]>,
) {
    let dt = time.delta_secs().min(0.05);
    let playing = *screen.get() == AppState::Playing;
    let mud_amount = car_q.get_single().map_or(0.0, |c| c.mud);
    let targets = [
        if playing { 0.0 } else { 0.4 },
        if playing { 0.18 } else { 0.0 },
        if playing { 0.3 } else { 0.15 },
        if playing { mud_amount * 0.5 } else { 0.0 },
    ];
    let slow = 1.0 - (-1.5 * dt).exp(); // fondu de musique d'environ une seconde
    let fast = 1.0 - (-10.0 * dt).exp();
    for i in 0..4 {
        let k = if i == 3 { fast } else { slow };
        smooth[i] += (targets[i] - smooth[i]) * k;
    }
    let (music, sfx) = (settings.music_gain(), settings.sfx_gain());
    if let Ok(s) = menu_music.get_single() {
        s.set_volume(smooth[0] * music);
    }
    if let Ok(s) = race_music.get_single() {
        s.set_volume(smooth[1] * music);
    }
    if let Ok(s) = ambient.get_single() {
        s.set_volume(smooth[2] * sfx);
    }
    if let Ok(s) = mud.get_single() {
        s.set_volume(smooth[3] * sfx);
        s.set_speed(0.8 + 0.5 * mud_amount);
    }
}
