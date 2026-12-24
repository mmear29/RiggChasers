//! Effets visuels : explosions, fumée, état des voitures.

use crate::*;

/// Effets visuels : boule de feu qui gonfle puis disparaît, et fumée.
#[derive(Component)]
pub(crate) struct Explosion {
    pub(crate) age: f32,
    /// Taille de la boule de feu (1 : roquette)
    pub(crate) size: f32,
}

/// Une boule de fumée (option « boules », voir smoke.rs)
#[derive(Component)]
pub(crate) struct Smoke {
    pub(crate) age: f32,
    pub(crate) life: f32,
    pub(crate) drift: Vec3,
    /// Taille à la fin de sa vie
    pub(crate) size: f32,
}

#[derive(Resource)]
pub(crate) struct FxAssets {
    pub(crate) boom_mesh: Handle<Mesh>,
    pub(crate) boom_mat: Handle<StandardMaterial>,
    pub(crate) smoke_mesh: Handle<Mesh>,
    /// Étincelles des chocs violents
    pub(crate) spark_mesh: Handle<Mesh>,
    pub(crate) spark_mat: Handle<StandardMaterial>,
    /// Pare-brise fêlé, éclats de verre et de carrosserie
    pub(crate) cracked_glass_mat: Handle<StandardMaterial>,
    pub(crate) glass_mat: Handle<StandardMaterial>,
    pub(crate) shard_mesh: Handle<Mesh>,
    pub(crate) chip_mesh: Handle<Mesh>,
    /// Voxel arraché à une carrosserie
    pub(crate) voxel_mesh: Handle<Mesh>,
    /// Réparation : éclair et étincelles quand un voxel se remet en place
    pub(crate) regen_flash_mat: Handle<StandardMaterial>,
    pub(crate) regen_spark_mat: Handle<StandardMaterial>,
    /// Peinture de chaque modèle (0 = voiture d'origine, puis voxel)
    pub(crate) chip_mats: Vec<Handle<StandardMaterial>>,
}

/// Une étincelle : petit éclat lumineux projeté, qui retombe et s'éteint
#[derive(Component)]
pub(crate) struct Spark {
    pub(crate) age: f32,
    pub(crate) life: f32,
    pub(crate) vel: Vec3,
}

/// Gerbe d'étincelles aux chocs violents contre le camion ou une autre voiture
pub(crate) fn spawn_impact_sparks(
    mut commands: Commands,
    fx: Res<FxAssets>,
    mut impacts: EventReader<VehicleImpact>,
    mut seed: Local<u32>,
) {
    for hit in impacts.read() {
        if !matches!(hit.kind, ImpactKind::Truck | ImpactKind::Car) || hit.speed < SPARK_SPEED.get() {
            continue;
        }
        // plus le choc est violent, plus il y a d'étincelles, et plus elles vont vite
        let count = (8.0 + (hit.speed - SPARK_SPEED.get()) * 2.5).min(40.0) as u32;
        let power = (hit.speed / SPARK_SPEED.get()).min(2.5);
        for _ in 0..count {
            let mut rnd = || {
                // petit générateur pseudo-aléatoire (suffisant pour des étincelles)
                *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (*seed >> 8) as f32 / (1u32 << 24) as f32
            };
            let ang = rnd() * TAU;
            let up = 0.3 + rnd() * 0.9;
            let speed = (3.0 + rnd() * 5.0) * power;
            let dir = Vec3::new(ang.cos(), up, ang.sin()).normalize();
            let life = 0.25 + rnd() * 0.35;
            commands.spawn((
                Mesh3d(fx.spark_mesh.clone()),
                MeshMaterial3d(fx.spark_mat.clone()),
                Transform::from_translation(hit.position + Vec3::Y * 0.4),
                Spark { age: 0.0, life, vel: dir * speed },
            ));
        }
    }
}

/// Flancs qui frottent : un jet continu d'étincelles au point de contact,
/// projetées vers l'arrière du glissement (comme une meuleuse), plus dense
/// quand on frotte vite
pub(crate) fn spawn_scrape_sparks(
    time: Res<Time>,
    mut commands: Commands,
    fx: Res<FxAssets>,
    mut scrapes: EventReader<VehicleScrape>,
    mut seed: Local<u32>,
    mut budget: Local<f32>,
) {
    let dt = time.delta_secs().min(0.05);
    let mut any = false;
    for s in scrapes.read() {
        any = true;
        // environ 40 étincelles par seconde à 5 m/s, jusqu'à 120
        *budget += (s.speed * 8.0).min(120.0) * dt;
        while *budget >= 1.0 {
            *budget -= 1.0;
            let mut rnd = || {
                *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (*seed >> 8) as f32 / (1u32 << 24) as f32
            };
            let back = -s.dir * (2.0 + rnd() * 3.0) * (s.speed / 6.0).clamp(0.6, 2.0);
            let out = s.normal * (rnd() * 2.0);
            let up = Vec3::Y * (1.0 + rnd() * 2.5);
            let side = Vec3::new(rnd() - 0.5, 0.0, rnd() - 0.5) * 1.5;
            let along = s.dir * ((rnd() - 0.5) * 0.8);
            commands.spawn((
                Mesh3d(fx.spark_mesh.clone()),
                MeshMaterial3d(fx.spark_mat.clone()),
                Transform::from_translation(s.position + along),
                Spark { age: 0.0, life: 0.15 + rnd() * 0.25, vel: back + out + up + side },
            ));
        }
    }
    if !any {
        *budget = 0.0;
    }
}

/// Les étincelles volent, retombent, rapetissent et disparaissent
pub(crate) fn animate_sparks(time: Res<Time>, mut commands: Commands, mut q: Query<(Entity, &mut Spark, &mut Transform)>) {
    let dt = time.delta_secs().min(0.05);
    for (e, mut spark, mut tf) in &mut q {
        spark.age += dt;
        if spark.age >= spark.life {
            commands.entity(e).despawn();
            continue;
        }
        spark.vel.y -= 18.0 * dt;
        tf.translation += spark.vel * dt;
        // étiré dans le sens de la course, de plus en plus petit
        let k = 1.0 - spark.age / spark.life;
        if spark.vel.length_squared() > 1e-4 {
            tf.look_to(spark.vel, Vec3::Y);
        }
        tf.scale = Vec3::new(k, k, 1.0 + spark.vel.length() * 0.06);
    }
}

/// Gerbe d'étincelles qui part de `pos` autour de `dir` (m/s)
pub(crate) fn spark_burst(commands: &mut Commands, fx: &FxAssets, pos: Vec3, dir: Vec3, count: usize, seed: &mut u32) {
    for _ in 0..count {
        let w = Vec3::new(rand01(seed) - 0.5, rand01(seed) * 0.8 - 0.1, rand01(seed) - 0.5) * (3.0 + dir.length());
        commands.spawn((
            Mesh3d(fx.spark_mesh.clone()),
            MeshMaterial3d(fx.spark_mat.clone()),
            Transform::from_translation(pos),
            Spark { age: 0.0, life: 0.2 + rand01(seed) * 0.4, vel: dir * (0.4 + rand01(seed) * 0.8) + w },
            bevy::pbr::NotShadowCaster,
        ));
    }
}

/// Anime les boules de feu (option « boules »), puis les retire.
pub(crate) fn animate_fx(time: Res<Time>, mut commands: Commands, mut booms: Query<(Entity, &mut Explosion, &mut Transform)>) {
    let dt = time.delta_secs();
    for (e, mut boom, mut tf) in &mut booms {
        boom.age += dt;
        if boom.age > 0.35 {
            commands.entity(e).despawn();
        } else {
            tf.scale = Vec3::splat((1.0 + boom.age * 14.0) * boom.size);
        }
    }
}

/// État visible de chaque voiture (locale ou distante) : elle clignote
/// pendant l'invulnérabilité ; son moteur fume quand il lui reste peu de PV
/// (voir smoke.rs)
#[derive(Component)]
pub(crate) struct CarStatus(pub(crate) f32);

pub(crate) fn car_fx(time: Res<Time>, mut q: Query<(&CarStatus, &mut Visibility)>) {
    let t = time.elapsed_secs();
    for (status, mut vis) in &mut q {
        // Clignotement : cachée une moitié du temps, 5 fois par seconde
        let hidden = status.0 == STATUS_IMMUNE && (t * 5.0).fract() < 0.5;
        vis.set_if_neq(if hidden { Visibility::Hidden } else { Visibility::Inherited });
    }
}
