//! Effets visuels : explosions, fumée, état des voitures.

use crate::*;

/// Effets visuels : boule de feu qui gonfle puis disparaît, et fumée.
#[derive(Component)]
pub(crate) struct Explosion {
    pub(crate) age: f32,
}

#[derive(Component)]
pub(crate) struct Smoke {
    pub(crate) age: f32,
    pub(crate) drift: Vec3,
}

#[derive(Resource)]
pub(crate) struct FxAssets {
    pub(crate) boom_mesh: Handle<Mesh>,
    pub(crate) boom_mat: Handle<StandardMaterial>,
    pub(crate) smoke_mesh: Handle<Mesh>,
    pub(crate) smoke_mat: Handle<StandardMaterial>,
}

pub(crate) fn spawn_smoke(commands: &mut Commands, fx: &FxAssets, pos: Vec3, drift: Vec3) {
    commands.spawn((
        Mesh3d(fx.smoke_mesh.clone()),
        MeshMaterial3d(fx.smoke_mat.clone()),
        Transform::from_translation(pos),
        Smoke { age: 0.0, drift },
    ));
}

/// Anime les boules de feu et la fumée, puis les retire.
pub(crate) fn animate_fx(
    time: Res<Time>,
    mut commands: Commands,
    mut booms: Query<(Entity, &mut Explosion, &mut Transform), Without<Smoke>>,
    mut smokes: Query<(Entity, &mut Smoke, &mut Transform), Without<Explosion>>,
) {
    let dt = time.delta_secs();
    for (e, mut boom, mut tf) in &mut booms {
        boom.age += dt;
        if boom.age > 0.35 {
            commands.entity(e).despawn();
        } else {
            tf.scale = Vec3::splat(1.0 + boom.age * 14.0);
        }
    }
    for (e, mut smoke, mut tf) in &mut smokes {
        smoke.age += dt;
        if smoke.age > 1.6 {
            commands.entity(e).despawn();
        } else {
            tf.translation += smoke.drift * dt;
            smoke.drift *= (-1.5 * dt).exp();
            tf.translation.y += 0.8 * dt;
            tf.scale = Vec3::splat(0.6 + smoke.age * 1.4);
        }
    }
}

/// État visible de chaque voiture (locale ou distante) : clignote pendant
/// l'invulnérabilité, fume du moteur quand elle est hors service.
#[derive(Component)]
pub(crate) struct CarStatus(pub(crate) f32);

pub(crate) fn car_fx(
    time: Res<Time>,
    mut commands: Commands,
    fx: Res<FxAssets>,
    mut puff_timer: Local<f32>,
    mut q: Query<(&Transform, &CarStatus, &mut Visibility)>,
) {
    let t = time.elapsed_secs();
    *puff_timer += time.delta_secs();
    let puff = *puff_timer > 0.07;
    if puff {
        *puff_timer = 0.0;
    }
    for (tf, status, mut vis) in &mut q {
        // Clignotement : cachée une moitié du temps, 5 fois par seconde
        let hidden = status.0 == STATUS_IMMUNE && (t * 5.0).fract() < 0.5;
        let want = if hidden { Visibility::Hidden } else { Visibility::Inherited };
        if *vis != want {
            *vis = want;
        }
        if status.0 == STATUS_DEAD && puff {
            // Le moteur est à l'avant (z local négatif), sous le capot
            let engine = tf.transform_point(Vec3::new(0.0, 1.05, -1.4));
            let wobble = Vec3::new((t * 7.3).sin() * 0.3, 1.2, (t * 5.1).cos() * 0.3);
            spawn_smoke(&mut commands, &fx, engine, wobble);
        }
    }
}
