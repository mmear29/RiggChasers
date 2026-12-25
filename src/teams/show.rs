//! Ce qu'on entend et voit des modes à jauges : la mèche de la patate, les
//! passes, le plein d'essence. Calculé chez chacun d'après l'état de la
//! partie : rien de plus ne passe par le réseau.

use super::TeamGame;
use crate::*;

#[derive(Resource)]
pub(crate) struct TeamSounds {
    tick: Handle<AudioSource>,
    pass: Handle<AudioSource>,
    fill: Handle<AudioSource>,
    pub(crate) round: Handle<AudioSource>,
}

pub(crate) fn load_team_sounds(mut commands: Commands, assets: Res<AssetServer>) {
    let load = |f: &str| assets.load(asset_path(f));
    commands.insert_resource(TeamSounds {
        tick: load("sounds/patate_tic.ogg"),
        pass: load("sounds/patate_passe.ogg"),
        fill: load("sounds/plein.ogg"),
        round: load("sounds/manche.ogg"),
    });
}

/// Une voiture d'après son numéro, simulée ici ou non
type AnyCar<'w, 's> = Query<'w, 's, (&'static Transform, Option<&'static DrivenCar>, Option<&'static RemoteCar>), Or<(With<DrivenCar>, With<RemoteCar>)>>;

fn place_of(cars: &AnyCar, slot: u8) -> Option<Vec3> {
    cars.iter().find(|c| c.1.map(|d| d.slot).or(c.2.map(|r| r.index)) == Some(slot)).map(|c| c.0.translation)
}

/// À quel point la patate va exploser (0 : elle vient d'arriver, 1 : maintenant)
pub(crate) fn potato_heat(game: &TeamGame) -> f32 {
    1.0 - (game.ball.timer / active_mode().rules.fuse.max(1.0)).clamp(0.0, 1.0)
}

/// Tic-tac de plus en plus rapide, et le « hop » quand elle change de main
pub(crate) fn potato_ticks(
    time: Res<Time>,
    mut commands: Commands,
    (game, sounds, settings, listener): (Res<TeamGame>, Res<TeamSounds>, Res<Settings>, Res<Listener>),
    cars: AnyCar,
    mut wait: Local<f32>,
    mut last: Local<Option<u8>>,
) {
    let carrier = game.carrier().filter(|_| active_mode().rules.win == WinRule::Potato && game.winner.is_none());
    let was = std::mem::replace(&mut *last, carrier);
    let Some(at) = carrier.and_then(|c| place_of(&cars, c)) else { return };
    let gain = POTATO_VOLUME.get() * settings.sfx_gain() * listener.gain_at(at);
    if was != carrier {
        play_at(&mut commands, &sounds.pass, gain, 1.0);
        *wait = 0.35;
    }
    *wait -= time.delta_secs();
    if *wait <= 0.0 {
        let heat = potato_heat(&game);
        *wait = 1.0 - 0.86 * heat.powf(0.8);
        play_at(&mut commands, &sounds.tick, gain, 1.0 + 0.5 * heat * heat);
    }
}

/// Un réservoir qui se remplit d'un coup : le bruit de la pompe et une gerbe
/// de gouttes d'essence dorées autour de la voiture
pub(crate) fn fill_ups(
    mut commands: Commands,
    (game, sounds, settings, listener): (Res<TeamGame>, Res<TeamSounds>, Res<Settings>, Res<Listener>),
    cars: AnyCar,
    fx: Res<FxAssets>,
    mut was: Local<(Option<u32>, HashMap<u8, f32>)>,
    mut seed: Local<u32>,
) {
    if was.0 != game.epoch {
        *was = (game.epoch, HashMap::default());
    }
    if active_mode().rules.win != WinRule::Barrel {
        return;
    }
    for (slot, fuel) in &game.gauge {
        let before = was.1.insert(*slot, *fuel).unwrap_or(1.0);
        if *fuel < before + 0.002 {
            continue;
        }
        let Some(at) = place_of(&cars, *slot) else { continue };
        play_at(&mut commands, &sounds.fill, BARREL_VOLUME.get() * settings.sfx_gain() * listener.gain_at(at), 1.0);
        for k in 0..60 {
            let turn = k as f32 / 60.0 * TAU * 3.0;
            let up = 3.0 + rand01(&mut seed) * 6.0;
            let out = Vec3::new(turn.cos(), 0.0, turn.sin());
            commands.spawn((
                Mesh3d(fx.spark_mesh.clone()),
                MeshMaterial3d(fx.spark_mat.clone()),
                Transform::from_translation(at + out * 1.6 + Vec3::Y * 0.4),
                Spark { age: 0.0, life: 0.5 + rand01(&mut seed) * 0.5, vel: out * 1.2 + Vec3::Y * up },
            ));
        }
    }
}
