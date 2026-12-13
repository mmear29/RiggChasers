//! Objets (huile, roquettes...) : apparition, utilisation, explosions.

use crate::*;

/// Les trois objets ramassables dans la zone verte.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ItemKind {
    Booster,
    Oil,
    Rocket,
}

pub(crate) struct OilSlick {
    pub(crate) id: u32,
    pub(crate) pos: Vec2,
    pub(crate) spawned: Instant,
}

pub(crate) struct RocketObj {
    pub(crate) id: u32,
    pub(crate) pos: Vec2,
    pub(crate) dir: Vec2, // utilisé uniquement par l'hôte pour simuler la trajectoire
    pub(crate) spawned: Instant,
}

/// Crée une flaque d'huile (subtype 1) ou une roquette (subtype 2). Appelée
/// par l'hôte, que la demande vienne du réseau ou de son propre joueur.
pub(crate) fn spawn_item(net: &mut Net, subtype: u8, pos: Vec2, dir: Vec2) {
    let id = net.next_item_id;
    net.next_item_id = net.next_item_id.wrapping_add(1);
    match subtype {
        1 => net.oil.push(OilSlick { id, pos, spawned: Instant::now() }),
        2 => net.rockets.push(RocketObj {
            id,
            pos,
            dir: dir.normalize_or_zero(),
            spawned: Instant::now(),
        }),
        _ => {}
    }
}

/// Demande l'utilisation d'un objet qui crée un objet dans le monde (huile ou
/// roquette) : envoyée à l'hôte si on est client, ou traitée directement si
/// on est l'hôte soi-même.
pub(crate) fn request_item_use(net: &mut Net, subtype: u8, pos: Vec2, dir: Vec2) {
    match net.role {
        Role::Host => spawn_item(net, subtype, pos, dir),
        Role::Client(server) => {
            let mut msg = vec![TAG_USE_ITEM, subtype];
            msg.extend_from_slice(&pos.x.to_le_bytes());
            msg.extend_from_slice(&pos.y.to_le_bytes());
            msg.extend_from_slice(&dir.x.to_le_bytes());
            msg.extend_from_slice(&dir.y.to_le_bytes());
            let _ = net.socket.send_to(&msg, server);
        }
    }
}

/// Hôte uniquement : une roquette explose en `pos`. On la traite localement
/// et on prévient tous les clients, qui feront de même chez eux.
pub(crate) fn host_explode(net: &mut Net, pos: Vec2) {
    net.booms.push(pos);
    let mut msg = vec![TAG_BOOM];
    msg.extend_from_slice(&pos.x.to_le_bytes());
    msg.extend_from_slice(&pos.y.to_le_bytes());
    for addr in net.peers.keys() {
        let _ = net.socket.send_to(&msg, addr);
    }
}

/// Hôte uniquement : fait avancer les roquettes et supprime les objets expirés
/// ou sortis de la piste.
/// L'hôte décide seul des explosions : une roquette explose au contact d'un
/// mur, du camion ou de n'importe quelle voiture (sauf une voiture
/// invulnérable, que les roquettes traversent).
pub(crate) fn host_simulate_items(time: Res<Time>, mut net: ResMut<Net>, ground: Res<Ground>) {
    let net = &mut *net;
    if !matches!(net.role, Role::Host) {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    for r in net.rockets.iter_mut() {
        r.pos += r.dir * ROCKET_SPEED * dt;
    }
    // Voitures pouvant être touchées : la nôtre + celles des clients
    let mut cars: Vec<Vec2> = Vec::new();
    if net.my_state[7] != STATUS_IMMUNE {
        cars.push(Vec2::new(net.my_state[0], net.my_state[2]));
    }
    for (s, _) in net.remote.values() {
        if s[7] != STATUS_IMMUNE {
            cars.push(Vec2::new(s[0], s[2]));
        }
    }
    let now = Instant::now();
    let mut booms: Vec<Vec2> = Vec::new();
    net.rockets.retain(|r| {
        let radius = r.pos.length();
        let hit_wall = radius < INNER_R + 0.2 || radius > OUTER_R - 0.2;
        let hit_car = cars.iter().any(|c| c.distance(r.pos) < ROCKET_RADIUS);
        let hit_truck = ground.obstacles.iter().any(|o| o.top_at(r.pos.x, r.pos.y).is_some());
        if hit_wall || hit_car || hit_truck {
            booms.push(r.pos);
            false
        } else {
            now.duration_since(r.spawned) < ROCKET_LIFETIME
        }
    });
    for b in booms {
        host_explode(net, b);
    }
    net.oil.retain(|o| now.duration_since(o.spawned) < OIL_LIFETIME);
}

/// Traite les explosions (chez l'hôte comme chez les clients) : cratère dans
/// la boue, boule de feu, fumée, et dégâts si NOTRE voiture est dans le souffle.
pub(crate) fn apply_booms(
    mut commands: Commands,
    mut net: ResMut<Net>,
    mut ground: ResMut<Ground>,
    fx: Res<FxAssets>,
    mut q: Query<(&Transform, &mut VehicleBody, &mut Health, &mut Lives, &mut ActiveEffects), With<LocalCar>>,
) {
    if net.booms.is_empty() {
        return;
    }
    let booms: Vec<Vec2> = net.booms.drain(..).collect();
    for b in booms {
        ground.terrain.crater(b.x, b.y);
        let h = ground_height_at(&ground, b.x, b.y);
        commands.spawn((
            Mesh3d(fx.boom_mesh.clone()),
            MeshMaterial3d(fx.boom_mat.clone()),
            Transform::from_xyz(b.x, h + 0.6, b.y),
            Explosion { age: 0.0 },
        ));
        for k in 0..8 {
            let ang = k as f32 * TAU / 8.0;
            let drift = Vec3::new(ang.cos() * 1.5, 2.5, ang.sin() * 1.5);
            spawn_smoke(&mut commands, &fx, Vec3::new(b.x, h + 0.5, b.y), drift);
        }
        if let Ok((tf, mut body, mut health, mut lives, mut effects)) = q.get_single_mut() {
            let me = Vec2::new(tf.translation.x, tf.translation.z);
            if me.distance(b) < BLAST_RADIUS && health.can_take_damage() {
                if health.damage(ROCKET_DAMAGE) {
                    knock_out(&mut lives, &mut effects);
                }
                effects.stun = Some(Timer::from_seconds(STUN_DURATION, TimerMode::Once));
                // Le souffle soulève la voiture et la fait basculer : de quoi
                // partir en tonneau si l'explosion est sur le côté
                let away = (me - b).normalize_or_zero();
                body.vel = body.vel * 0.3 + Vec3::new(away.x * 6.0, 10.0, away.y * 6.0);
                body.ang_vel += Vec3::new(away.y, 0.0, -away.x) * 4.0;
            }
        }
    }
}
