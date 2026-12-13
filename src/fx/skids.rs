//! Traces de pneus.

use crate::*;

/// Une trace de pneu posée au sol (atterrissage ou dérapage), disparaît après un moment.
#[derive(Component)]
pub(crate) struct SkidMark {
    pub(crate) spawned: Instant,
    /// Durée de vie (plus longue dans la boue)
    pub(crate) life: Duration,
}

/// Maillage et matériau des traces de pneus, créés une seule fois.
#[derive(Resource)]
pub(crate) struct SkidAssets {
    pub(crate) mesh: Handle<Mesh>,
    pub(crate) mat: Handle<StandardMaterial>,
    /// Traces creusées dans la boue (zone rouge) : terre noire mouillée
    pub(crate) mud_mat: Handle<StandardMaterial>,
}

/// Trace dans la boue ? (zone rouge, ou presque) : matériau, largeur et
/// durée de vie de la trace en ce point
fn skid_style(skid: &SkidAssets, p: Vec3) -> (Handle<StandardMaterial>, f32, Duration) {
    let a = p.z.atan2(p.x);
    let r = Vec2::new(p.x, p.z).length();
    if zone_mix(a, r)[2] > 0.5 {
        (skid.mud_mat.clone(), 1.35, Duration::from_secs_f32(MUD_SKID_LIFETIME))
    } else {
        (skid.mat.clone(), 1.0, SKID_LIFETIME)
    }
}

/// Pose une paire de traces de pneus (gauche/droite) autour d'un point.
/// La hauteur de chaque trace est prise sur le relief réel SOUS elle (piste
/// ou plateau du camion), légèrement au-dessus : avant, elle était calée sur
/// l'altitude de la caisse, qui au repos est un peu sous la route — les
/// traces étaient donc dessinées sous le bitume, invisibles.
pub(crate) fn spawn_skid_pair(
    commands: &mut Commands,
    skid: &SkidAssets,
    ground: &Ground,
    center: Vec3,
    right: Vec3,
    rotation: Quat,
) {
    for side in [-1.0_f32, 1.0] {
        let mut p = center + right * 0.85 * side;
        p.y = ground_height_at(ground, p.x, p.z) + 0.03;
        let (mat, wide, life) = skid_style(skid, p);
        commands.spawn((
            Mesh3d(skid.mesh.clone()),
            MeshMaterial3d(mat),
            Transform::from_translation(p)
                .with_rotation(rotation)
                .with_scale(Vec3::new(0.32 * wide, 1.0, 0.32 * wide)),
            SkidMark { spawned: Instant::now(), life },
        ));
    }
}

/// Pose un morceau de traînée continue entre deux points au sol : une bande
/// noire étirée de `a` à `b` et inclinée selon le relief. Mises bout à bout
/// frame après frame, ces bandes forment une trace de dérapage continue.
pub(crate) fn spawn_skid_strip(commands: &mut Commands, skid: &SkidAssets, ground: &Ground, a: Vec3, b: Vec3) {
    let ha = ground_height_at(ground, a.x, a.z);
    let hb = ground_height_at(ground, b.x, b.z);
    let dx = b.x - a.x;
    let dz = b.z - a.z;
    let len = (dx * dx + dz * dz).sqrt();
    if len < 0.01 {
        return;
    }
    // rotation_y(θ) envoie le +Z local sur (sin θ, 0, cos θ) : on aligne la
    // longueur de la bande sur le segment ; rotation_x(-p) relève +Z de p.
    let yaw = dx.atan2(dz);
    let pitch = ((hb - ha) / len).atan();
    let center = Vec3::new((a.x + b.x) / 2.0, (ha + hb) / 2.0 + 0.03, (a.z + b.z) / 2.0);
    let (mat, wide, life) = skid_style(skid, center);
    commands.spawn((
        Mesh3d(skid.mesh.clone()),
        MeshMaterial3d(mat),
        Transform::from_translation(center)
            .with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-pitch))
            // un léger recouvrement (+0.06) évite les jours entre deux bandes
            .with_scale(Vec3::new(0.3 * wide, 1.0, len + 0.06)),
        SkidMark { spawned: Instant::now(), life },
    ));
}

/// Retire les traces de pneus les plus anciennes, et garde les autres
/// collées au sol (qui peut s'être creusé d'ornières depuis leur pose).
pub(crate) fn despawn_old_skids(
    mut commands: Commands,
    ground: Res<Ground>,
    mut q: Query<(Entity, &SkidMark, &mut Transform)>,
) {
    let now = Instant::now();
    for (entity, mark, mut tf) in &mut q {
        if now.duration_since(mark.spawned) > mark.life {
            commands.entity(entity).despawn();
        } else {
            let p = tf.translation;
            tf.translation.y = ground_height_at(&ground, p.x, p.z) + 0.03;
        }
    }
}

/// Traînée de dérapage en cours derrière une voiture
#[derive(Component, Default)]
pub(crate) struct SkidTrail {
    /// Décompte avant la prochaine trace pendant un dérapage prolongé
    pub(crate) timer: f32,
    /// Dernier point posé, roue gauche et droite
    pub(crate) prev: Option<[Vec3; 2]>,
    /// Décompte avant la prochaine bouffée de fumée des pneus (donut)
    pub(crate) smoke_timer: f32,
}
