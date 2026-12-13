//! Réseau : envoi/réception chaque frame, voitures distantes.

use crate::*;

/// Vitesse estimée d'une voiture distante (pour la force des collisions)
#[derive(Component)]
pub(crate) struct RemoteMotion {
    pub(crate) vel: Vec2,
    /// Sous booster (un choc avec elle projette)
    pub(crate) boosting: bool,
}

pub(crate) fn net_receive(mut net: ResMut<Net>) {
    let net = &mut *net;
    if !net.enabled {
        return;
    }
    let mut buf = [0u8; 2048];
    for _ in 0..256 {
        match net.socket.recv_from(&mut buf) {
            Ok((n, from)) => handle_packet(net, &buf[..n], from),
            Err(e) if e.kind() == ErrorKind::WouldBlock => break,
            Err(_) => continue, // ex. "connection reset" sous Windows
        }
    }
}

pub(crate) fn net_send(time: Res<Time>, mut net: ResMut<Net>) {
    let net = &mut *net;
    if !net.enabled {
        return;
    }
    if !net.send_timer.tick(time.delta()).just_finished() {
        return;
    }
    let my_state = net.my_state;
    let role = net.role;

    match role {
        Role::Client(server) => {
            let msg = match net.my_index {
                None => vec![TAG_HELLO],
                Some(_) => {
                    let mut m = vec![TAG_STATE];
                    write_state(&mut m, &my_state);
                    m
                }
            };
            let _ = net.socket.send_to(&msg, server);
        }
        Role::Host => {
            net.peers.retain(|_, p| p.last_seen.elapsed() < TIMEOUT);

            let mut msg = vec![TAG_SNAPSHOT, 0]; // joueur 0 = l'hôte
            write_state(&mut msg, &my_state);
            for (&index, (state, _)) in net.remote.iter() {
                msg.push(index);
                write_state(&mut msg, state);
            }
            let mut items_msg = vec![TAG_ITEMS];
            items_msg.push(net.oil.len().min(255) as u8);
            for o in net.oil.iter().take(255) {
                items_msg.extend_from_slice(&o.id.to_le_bytes());
                items_msg.extend_from_slice(&o.pos.x.to_le_bytes());
                items_msg.extend_from_slice(&o.pos.y.to_le_bytes());
            }
            items_msg.push(net.rockets.len().min(255) as u8);
            for r in net.rockets.iter().take(255) {
                items_msg.extend_from_slice(&r.id.to_le_bytes());
                items_msg.extend_from_slice(&r.pos.x.to_le_bytes());
                items_msg.extend_from_slice(&r.pos.y.to_le_bytes());
                items_msg.extend_from_slice(&r.dir.x.to_le_bytes());
                items_msg.extend_from_slice(&r.dir.y.to_le_bytes());
                items_msg.push(r.style);
            }

            for addr in net.peers.keys() {
                let _ = net.socket.send_to(&msg, addr);
                let _ = net.socket.send_to(&items_msg, addr);
            }
        }
    }
}

#[derive(Component)]
pub(crate) struct RemoteCar {
    pub(crate) index: u8,
    pub(crate) model: u8,
}

pub(crate) fn sync_remote_cars(
    mut commands: Commands,
    mut net: ResMut<Net>,
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    models: Res<CarModels>,
    ground: Res<Ground>,
    mut cars: Query<(
        Entity,
        &RemoteCar,
        &mut Transform,
        &mut CarSteer,
        &mut CarStatus,
        &mut RemoteMotion,
        &mut SpinSpeed,
    )>,
) {
    // Joueurs sans nouvelles depuis trop longtemps : on les oublie
    net.remote.retain(|_, (_, seen)| seen.elapsed() < TIMEOUT);

    let smooth = 1.0 - (-15.0 * time.delta_secs()).exp();
    let mut present: HashSet<u8> = HashSet::new();

    let dt = time.delta_secs().max(0.0001);
    for (entity, car, mut tf, mut car_steer, mut status, mut motion, mut spin_speed) in &mut cars {
        match net.remote.get(&car.index) {
            None => commands.entity(entity).despawn_recursive(),
            Some((s, _)) => {
                // Ce joueur a changé de voiture : on la recrée avec le bon modèle
                let (model, boosting) = model_and_boost(s);
                motion.boosting = boosting;
                if model != car.model {
                    commands.entity(entity).despawn_recursive();
                    continue;
                }
                present.insert(car.index);
                // Position et rotation complètes (sauts, tonneaux...) transmises par le réseau
                let target = Vec3::new(s[0], s[1], s[2]);
                let before = tf.translation;
                tf.translation = tf.translation.lerp(target, smooth);
                let v = Vec2::new(tf.translation.x - before.x, tf.translation.z - before.z) / dt;
                motion.vel = motion.vel.lerp(v, 0.3);
                // vitesse d'avancement (pour faire tourner les roues)
                let fwd = tf.rotation * Vec3::NEG_Z;
                let fwd = Vec2::new(fwd.x, fwd.z).normalize_or_zero();
                // (vitesse par rapport au sol sous la voiture : nulle si elle
                // est garée sur le camion qui roule)
                let (_, ground_vel, _) = ground_support_at(&ground, tf.translation.x, tf.translation.z);
                spin_speed.0 = (motion.vel - ground_vel).dot(fwd);
                status.0 = status_base(s[7]);
                let q = Quat::from_xyzw(s[3], s[4], s[5], s[6]).normalize();
                tf.rotation = tf.rotation.slerp(q, smooth);

                // Braquage estimé à partir de la vitesse de rotation du cap
                // (cap affiché, déjà lissé : évite les à-coups des paquets réseau).
                let shown_yaw = tf.rotation.to_euler(EulerRot::YXZ).0;
                let mut dyaw = shown_yaw - car_steer.last_yaw;
                if dyaw > PI {
                    dyaw -= TAU;
                } else if dyaw < -PI {
                    dyaw += TAU;
                }
                car_steer.last_yaw = shown_yaw;
                let target = (dyaw / dt * 0.35).clamp(-STEER_VIS_MAX, STEER_VIS_MAX);
                car_steer.angle += (target - car_steer.angle) * (1.0 - (-8.0 * dt).exp());
            }
        }
    }

    // Nouveaux joueurs : on crée leur voiture
    for (&index, (s, _)) in net.remote.iter() {
        if present.contains(&index) {
            continue;
        }
        let transform = Transform::from_xyz(s[0], s[1], s[2])
            .with_rotation(Quat::from_xyzw(s[3], s[4], s[5], s[6]).normalize());
        let (model, _) = model_and_boost(s);
        let (entity, _) = spawn_car(
            &mut commands,
            &mut meshes,
            &mut materials,
            &models,
            model,
            color_for(index),
            transform,
            false,
        );
        commands.entity(entity).insert((RemoteCar { index, model }, RemoteMotion { vel: Vec2::ZERO, boosting: false }));
    }
}
