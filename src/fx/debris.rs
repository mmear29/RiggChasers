//! Débris : pièces détachées, éclats de verre et de peinture, voxels. Ils
//! volent, rebondissent, se posent sur la route et y restent
//! `DEBRIS_LIFETIME` secondes. Ils ne se posent jamais sur le camion : ceux
//! qui tombent dessus, ou que le camion rattrape sur la piste, sont chassés
//! sur le côté (les voxels qui suivent une voiture, dans son sac, ne sont pas
//! des débris et ne sont pas concernés).

use crate::*;

#[derive(Component)]
pub(crate) struct Debris {
    pub(crate) vel: Vec3,
    pub(crate) ang_vel: Vec3,
    pub(crate) age: f32,
    /// Demi-hauteur (pour le poser sur le sol)
    pub(crate) half_h: f32,
    pub(crate) resting: bool,
}

/// Débris éphémère (éclat de roquette) : disparaît au bout de `life`
/// secondes en rapetissant (`scale` : sa taille normale)
#[derive(Component)]
pub(crate) struct ShortLived {
    pub(crate) life: f32,
    pub(crate) scale: f32,
}

/// Véhicule d'où vient un débris (éclat de vitre, de peinture, voxel,
/// pare-choc...) : tout disparaît de la piste quand ce véhicule est remis à
/// neuf (100 PV ou réapparition)
#[derive(Component, Clone, Copy)]
pub(crate) struct DebrisOwner(pub(crate) Entity);

/// Petit générateur pseudo-aléatoire (0..1)
pub(crate) fn rand01(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*seed >> 8) as f32 / (1u32 << 24) as f32
}

/// Éclats de verre répartis dans une vitre (`tr` : sa place, `half` : sa taille)
pub(crate) fn spawn_glass_shards(
    commands: &mut Commands,
    fx: &FxAssets,
    tr: Transform,
    half: Vec3,
    car_vel: Vec3,
    count: u32,
    owner: Entity,
    seed: &mut u32,
) {
    for _ in 0..count {
        let local = Vec3::new(
            (rand01(seed) * 2.0 - 1.0) * half.x,
            (rand01(seed) * 2.0 - 1.0) * half.y.max(0.05),
            (rand01(seed) * 2.0 - 1.0) * half.z.max(0.05),
        );
        let pos = tr.transform_point(local);
        let out = (pos - tr.translation).normalize_or_zero();
        let vel = car_vel + out * (1.5 + rand01(seed) * 2.5) + Vec3::Y * (1.0 + rand01(seed) * 2.0);
        let rot = Quat::from_euler(EulerRot::XYZ, rand01(seed) * 6.0, rand01(seed) * 6.0, rand01(seed) * 6.0);
        let scale = 0.6 + rand01(seed) * 0.8;
        commands.spawn((
            Mesh3d(fx.shard_mesh.clone()),
            MeshMaterial3d(fx.glass_mat.clone()),
            Transform::from_translation(pos).with_rotation(rot).with_scale(Vec3::splat(scale)),
            Debris {
                vel,
                ang_vel: Vec3::new(rand01(seed) - 0.5, rand01(seed) - 0.5, rand01(seed) - 0.5) * 14.0,
                age: 0.0,
                half_h: 0.015 * scale,
                resting: false,
            },
            DebrisOwner(owner),
        ));
    }
}

/// Éclats de carrosserie (petits cubes de la couleur de la voiture)
pub(crate) fn spawn_chips(
    commands: &mut Commands,
    fx: &FxAssets,
    mat: Handle<StandardMaterial>,
    at: Vec3,
    base_vel: Vec3,
    count: u32,
    owner: Entity,
    seed: &mut u32,
) {
    for _ in 0..count {
        let ang = rand01(seed) * TAU;
        let vel = base_vel + Vec3::new(ang.cos(), 0.0, ang.sin()) * (1.0 + rand01(seed) * 3.0) + Vec3::Y * (1.5 + rand01(seed) * 3.0);
        let scale = 0.5 + rand01(seed);
        commands.spawn((
            Mesh3d(fx.chip_mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(at + Vec3::Y * 0.3).with_scale(Vec3::splat(scale)),
            Debris {
                vel,
                ang_vel: Vec3::new(rand01(seed) - 0.5, rand01(seed) - 0.5, rand01(seed) - 0.5) * 12.0,
                age: 0.0,
                half_h: 0.04 * scale,
                resting: false,
            },
            DebrisOwner(owner),
        ));
    }
}

/// Fait vivre les débris, puis les retire au bout de `DEBRIS_LIFETIME`
/// (et les plus anciens d'abord s'il y en a trop) ; jamais les voxels
/// ramassables
pub(crate) fn update_debris(
    time: Res<Time>,
    ground: Res<Ground>,
    mut commands: Commands,
    mut q: Query<(Entity, &mut Debris, &mut Transform, Option<&ShortLived>, Has<LooseVoxel>)>,
) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    let mut ages: Vec<(f32, Entity)> = Vec::new();
    for (e, mut d, mut tf, short, pickable) in &mut q {
        d.age += dt;
        let life = short.map_or(DEBRIS_LIFETIME, |s| s.life);
        // Les voxels qu'une voiture peut ramasser ne disparaissent jamais
        // d'eux-mêmes : ce sont ses PV. Ils ne sont retirés (avec tous ses
        // débris) que quand elle est remise à neuf, détruite puis réapparue,
        // ou éliminée (voir `apply_damage_mask`)
        if !pickable && d.age > life {
            commands.entity(e).despawn_recursive();
            continue;
        }
        if let Some(s) = short {
            // il rapetisse pendant sa dernière demi-seconde
            let left = ((life - d.age) / 0.5).min(1.0);
            tf.scale = Vec3::splat(s.scale * left);
        }
        // (les voxels qu'on peut ramasser ne sont jamais retirés pour faire de
        // la place : ce sont des PV à récupérer)
        if !pickable {
            ages.push((d.age, e));
        }
        // Dans l'emprise du camion : chassé sur le côté le plus proche
        for obs in &ground.obstacles {
            let (u, v) = obs.local(tf.translation.x, tf.translation.z);
            let (u0, u1) = obs.segments.iter().fold((f32::MAX, f32::MIN), |(a, b), s| (a.min(s.u_start), b.max(s.u_end)));
            let margin = d.half_h + 0.1;
            if u < u0 - margin || u > u1 + margin || v.abs() > obs.half_width + margin {
                continue;
            }
            if tf.translation.y > obs.base_y + obs.slope * u + TRUCK_DEBRIS_CLEAR_HEIGHT {
                continue; // encore bien au-dessus : il retombera à côté ou dessus
            }
            let side = if v >= 0.0 { 1.0 } else { -1.0 };
            let out = obs.anchor + obs.forward() * u + obs.right() * (side * (obs.half_width + margin + 0.05));
            tf.translation.x = out.x;
            tf.translation.z = out.y;
            // poussé par le flanc du camion qui passe
            let carried = Vec2::new(-out.y, out.x) * obs.angular_velocity;
            let push = obs.right() * (side * 2.5) + carried;
            d.vel = Vec3::new(push.x, d.vel.y.max(1.0), push.y);
            d.resting = false;
        }
        // (le sol de la piste seulement : jamais le camion)
        let floor = ground.terrain.height(tf.translation.x, tf.translation.z) + d.half_h;
        if d.resting {
            if tf.translation.y > floor + 0.05 {
                d.resting = false; // le sol s'est dérobé
                d.vel = Vec3::ZERO;
            } else {
                tf.translation.y = floor;
            }
            continue;
        }
        d.vel.y -= GRAVITY * dt;
        tf.translation += d.vel * dt;
        // les murs de bordure les renvoient sur la piste (on peut les ramasser)
        let flat = Vec2::new(tf.translation.x, tf.translation.z);
        let r = flat.length();
        let (r_min, r_max) = (INNER_R + 0.15, OUTER_R - 0.15);
        if (r > r_max || r < r_min) && r > 0.001 {
            let radial = flat / r;
            let k = r.clamp(r_min, r_max) / r;
            tf.translation.x *= k;
            tf.translation.z *= k;
            let vr = d.vel.x * radial.x + d.vel.z * radial.y;
            if (r > r_max && vr > 0.0) || (r < r_min && vr < 0.0) {
                d.vel.x -= radial.x * vr * 1.4;
                d.vel.z -= radial.y * vr * 1.4;
            }
        }
        let spin = d.ang_vel * dt;
        if spin.length_squared() > 0.0 {
            tf.rotation = (Quat::from_scaled_axis(spin) * tf.rotation).normalize();
        }
        if tf.translation.y < floor {
            tf.translation.y = floor;
            let rel = d.vel;
            d.vel = Vec3::new(rel.x * 0.55, (-rel.y * 0.3).max(0.0), rel.z * 0.55);
            d.ang_vel *= 0.6;
            if rel.length() < 1.2 {
                d.resting = true;
            }
        }
    }
    if ages.len() > DEBRIS_MAX {
        ages.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, e) in ages.iter().take(ages.len() - DEBRIS_MAX) {
            commands.entity(*e).despawn_recursive();
        }
    }
}

/// Aucun voxel ni débris ne se perd : celui qui passe sous le sol ou
/// derrière un mur de la piste (projeté, poussé par le camion, traîné dans le
/// sac d'une voiture...) est ramené aussitôt au point le plus proche de la
/// zone de jeu
pub(crate) fn keep_voxels_in_play_area(
    ground: Res<Ground>,
    mut q: Query<
        (&mut Transform, Option<&mut Debris>, Option<&mut Trailing>),
        Or<(With<Debris>, With<LooseVoxel>)>,
    >,
) {
    let (r_min, r_max) = (INNER_R + PLAY_AREA_MARGIN, OUTER_R - PLAY_AREA_MARGIN);
    for (mut tf, mut debris, mut trailing) in &mut q {
        let mut p = tf.translation;
        if !p.is_finite() {
            // perdu dans les calculs : posé sur la ligne de départ
            p = Vec3::new((r_min + r_max) * 0.5, 0.0, 0.0);
        }
        // entre les murs (la piste est un anneau : point le plus proche = même angle)
        let flat = Vec2::new(p.x, p.z);
        let r = flat.length();
        let mut moved = false;
        if r < r_min || r > r_max {
            let dir = if r > 1e-4 { flat / r } else { Vec2::X };
            let at = dir * r.clamp(r_min, r_max);
            p.x = at.x;
            p.z = at.y;
            moved = true;
            // plus d'élan vers le mur
            let kill = |v: &mut Vec3| {
                let vr = v.x * dir.x + v.z * dir.y;
                if (r > r_max && vr > 0.0) || (r < r_min && vr < 0.0) {
                    v.x -= dir.x * vr;
                    v.z -= dir.y * vr;
                }
            };
            if let Some(d) = debris.as_deref_mut() {
                kill(&mut d.vel);
            }
            if let Some(t) = trailing.as_deref_mut() {
                kill(&mut t.vel);
            }
        }
        // jamais sous le sol
        let half = debris.as_deref().map_or(VOXEL_SIZE * 0.5, |d| d.half_h);
        let floor = ground.terrain.height(p.x, p.z) + half;
        if p.y < floor - 0.01 {
            p.y = floor;
            moved = true;
            if let Some(d) = debris.as_deref_mut() {
                d.vel.y = d.vel.y.max(0.0);
            }
            if let Some(t) = trailing.as_deref_mut() {
                t.vel.y = t.vel.y.max(0.0);
            }
        }
        if moved {
            tf.translation = p;
        }
    }
}
