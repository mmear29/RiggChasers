//! Réseau : envoi/réception chaque frame, voitures distantes.

use crate::*;

/// Vitesse estimée d'une voiture distante (pour la force des collisions)
#[derive(Component)]
pub(crate) struct RemoteMotion {
    pub(crate) vel: Vec2,
    /// Sous booster (un choc avec elle projette)
    pub(crate) boosting: bool,
    /// Sous bouclier (on affiche la bulle)
    pub(crate) shielded: bool,
    /// Lâche de la fumée
    pub(crate) smoking: bool,
    /// Garée à la boutique : on passe à travers
    pub(crate) parked: bool,
    /// Accélère (elle brûle de l'essence)
    pub(crate) gas: bool,
    /// Ses roues arrière patinent (boue projetée)
    pub(crate) spinning: bool,
    /// Emote en cours (0 : aucune)
    pub(crate) emote: u8,
}

/// Reçoit tous les paquets arrivés (salle d'attente et partie). Tourne dès
/// que le port est ouvert, menus compris.
pub(crate) fn net_receive(mut net: ResMut<Net>, mut lobby: ResMut<Lobby>, mut chat: ResMut<Chat>, mut board: ResMut<Scoreboard>) {
    let net = &mut *net;
    let Some(socket) = net.socket.as_ref() else { return };
    let mut packets: Vec<(Vec<u8>, SocketAddr)> = Vec::new();
    // (assez grand pour un salon plein : un paquet trop long serait perdu)
    let mut buf = [0u8; 16384];
    for _ in 0..512 {
        match socket.recv_from(&mut buf) {
            Ok((n, from)) => packets.push((buf[..n].to_vec(), from)),
            Err(e) if e.kind() == ErrorKind::WouldBlock => break,
            Err(_) => continue, // ex. "connection reset" sous Windows
        }
    }
    for (data, from) in packets {
        if !handle_lobby_packet(net, &mut lobby, (&mut chat, &mut board), &data, from) {
            // paquets de partie : seulement d'un joueur connu (ou de l'hôte)
            let known = match net.role {
                Role::Host => net.peers.contains_key(&from),
                Role::Client(host) => from == host,
            };
            if known {
                handle_packet(net, &data, from);
            }
        }
    }
}

/// Nos tours bouclés, envoyés avec notre état
pub(crate) fn track_my_laps(mut net: ResMut<Net>, local: Query<&RaceProgress, With<LocalCar>>) {
    if let Ok(r) = local.get_single() {
        if net.my_laps != r.laps.min(255) as u8 {
            net.my_laps = r.laps.min(255) as u8;
        }
    }
}

/// (vraie heure : pendant le chargement, jeu en pause, les autres voitures
/// doivent déjà arriver)
pub(crate) fn net_send(time: Res<Time<Real>>, mut net: ResMut<Net>, mut laid: Local<(u64, u8)>) {
    let net = &mut *net;
    if !net.enabled || net.world == 0 {
        return;
    }
    if !net.send_timer.tick(time.delta()).just_finished() {
        return;
    }
    let mut my_state = net.my_state;
    my_state[9] = net.my_laps as f32;
    let role = net.role;

    match role {
        Role::Client(server) => {
            if net.my_index.is_some() {
                let mut m = vec![TAG_STATE, net.world];
                write_state(&mut m, &my_state);
                net.send(&m, server);
            }
        }
        Role::Host => {
            // (les joueurs silencieux sont retirés par la salle d'attente)

            let mut msg = vec![TAG_SNAPSHOT, net.world, 0]; // joueur 0 = l'hôte
            write_state(&mut msg, &my_state);
            for (&index, (state, _)) in net.remote.iter() {
                msg.push(index);
                write_state(&mut msg, state);
            }
            // les PNJ simulés par l'hôte, comme des joueurs
            for (&index, state) in net.bot_states.iter() {
                msg.push(index);
                write_state(&mut msg, state);
            }
            let mut items_msg = vec![TAG_ITEMS];
            items_msg.push(net.oil.len().min(255) as u8);
            for o in net.oil.iter().take(255) {
                items_msg.extend_from_slice(&o.id.to_le_bytes());
                let (pos, dir) = crate::sphere::to_wire_dir(o.pos, o.dir);
                for v in [pos.x, pos.y, dir.x, dir.y] {
                    items_msg.extend_from_slice(&v.to_le_bytes());
                }
                items_msg.push(o.kind as u8);
                items_msg.push((o.size * 50.0).round().clamp(1.0, 255.0) as u8);
            }
            items_msg.push(net.rockets.len().min(255) as u8);
            for r in net.rockets.iter().take(255) {
                items_msg.extend_from_slice(&r.id.to_le_bytes());
                let (pos, dir) = crate::sphere::to_wire_dir(r.pos, r.dir);
                items_msg.extend_from_slice(&pos.x.to_le_bytes());
                items_msg.extend_from_slice(&pos.y.to_le_bytes());
                items_msg.extend_from_slice(&dir.x.to_le_bytes());
                items_msg.extend_from_slice(&dir.y.to_le_bytes());
                items_msg.push(pack_rocket(r.style, r.tier));
            }
            // (les mines ne bougent pas : leur liste part quand elle change,
            // puis deux fois par seconde ; absente, les joueurs gardent la leur)
            let print = net.mines.iter().fold(net.mines.len() as u64 + 1, |h, m| h.wrapping_mul(0x0100_0000_01b3) ^ m.id as u64);
            *laid = if laid.0 == print { (print, (laid.1 + 1) % 15) } else { (print, 0) };
            let told = laid.1 < 3;
            if told {
                items_msg.push(net.mines.len().min(255) as u8);
            }
            for m in net.mines.iter().take(if told { 255 } else { 0 }) {
                items_msg.extend_from_slice(&m.id.to_le_bytes());
                let pos = crate::sphere::to_wire(m.pos).0;
                items_msg.extend_from_slice(&pos.x.to_le_bytes());
                items_msg.extend_from_slice(&pos.y.to_le_bytes());
                items_msg.push(m.owner);
            }

            for addr in net.peers.keys() {
                net.send(&msg, *addr);
                net.send(&items_msg, *addr);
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
    (ground, lobby, game): (Res<Ground>, Res<Lobby>, Res<TeamGame>),
    mut cars: Query<(
        Entity,
        &RemoteCar,
        &mut Transform,
        &mut CarSteer,
        &mut CarStatus,
        &mut RemoteMotion,
        &mut SpinSpeed,
        &mut CarLights,
        &CarLook,
    )>,
) {
    // Joueurs sans nouvelles depuis trop longtemps : on les oublie
    net.remote.retain(|_, (_, seen)| seen.elapsed() < TIMEOUT);

    // (éliminé : sa voiture n'est plus sur la piste, pour personne)
    let gone = |index: u8, s: &CarState| status_base(s[7]) == STATUS_OUT || game.out.contains(&index);
    let smooth = 1.0 - (-15.0 * time.delta_secs()).exp();
    let mut present: HashSet<u8> = HashSet::new();

    // (l'allure choisie au Garage, telle que le salon la connaît)
    let look_of = |index: u8| lobby.info.players.iter().find(|p| p.index == index).map_or(CarLook::default(), |p| CarLook::unpack(p.look));
    let dt = time.delta_secs().max(0.0001);
    for (entity, car, mut tf, mut car_steer, mut status, mut motion, mut spin_speed, mut lights, worn) in &mut cars {
        match net.remote.get(&car.index) {
            None => commands.entity(entity).despawn_recursive(),
            Some((s, _)) if gone(car.index, s) => commands.entity(entity).despawn_recursive(),
            Some((s, _)) => {
                // Ce joueur a changé de voiture : on la recrée avec le bon modèle
                let (model, boosting) = model_and_boost(s);
                motion.boosting = boosting;
                motion.shielded = state_shielded(s);
                motion.smoking = state_smoking(s);
                motion.parked = state_parked(s);
                motion.gas = state_gas(s);
                motion.spinning = state_spinning(s);
                motion.emote = state_emote(s);
                lights.set_if_neq(CarLights { wanted: Some(state_lights(s)) });
                // (dans le bac : ou l'a repeinte, à l'instant)
                if model != car.model || net.world == WORLD_SANDBOX && *worn != look_of(car.index) {
                    commands.entity(entity).despawn_recursive();
                    continue;
                }
                present.insert(car.index);
                // Position et rotation complètes (sauts, tonneaux...) transmises par le réseau
                let there = state_place(s);
                let target = there.translation;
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
                tf.rotation = tf.rotation.slerp(there.rotation, smooth);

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
                let target = (dyaw / dt * 0.35).clamp(-STEER_VIS_MAX.get(), STEER_VIS_MAX.get());
                car_steer.angle += (target - car_steer.angle) * (1.0 - (-8.0 * dt).exp());
            }
        }
    }

    // Nouveaux joueurs : on crée leur voiture
    for (&index, (s, _)) in net.remote.iter() {
        if present.contains(&index) || gone(index, s) {
            continue;
        }
        let transform = state_place(s);
        let (model, _) = model_and_boost(s);
        let look = look_of(index);
        let (entity, _) = spawn_car(
            &mut commands,
            &mut meshes,
            &mut materials,
            &models,
            model,
            (look, index),
            transform,
        );
        commands.entity(entity).insert((RemoteCar { index, model }, RemoteMotion { vel: Vec2::ZERO, boosting: false, shielded: false, smoking: false, parked: false, gas: false, spinning: false, emote: 0 }));
    }
}
