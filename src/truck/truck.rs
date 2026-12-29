//! Le camion porte-voitures : trajet, pente, plateau, roues.

use crate::*;

#[derive(Component)]
pub(crate) struct Truck {
    pub(crate) angle: f32,
    /// Angle de chaque rampe (gauche, droite), vers le bas par rapport au
    /// plateau : mis à jour par `update_truck_ramps`, lu pour la physique.
    pub(crate) ramp_angles: [f32; 2],
    /// Hauteur à l'arrière (u = 0) et pente de la caisse, lissées dans le temps
    pub(crate) base_y: f32,
    pub(crate) slope: f32,
    /// Vitesse actuelle (m/s) : ralentit sur l'huile
    pub(crate) speed: f32,
    /// Temps restant à patiner après être passé sur une flaque d'huile
    pub(crate) oil_time: f32,
    /// Huile collante : temps restant à être retenu (s)
    pub(crate) glue_time: f32,
    /// Dernière huile touchée (pour ses roues)
    pub(crate) oil_kind: OilKind,
    /// Horloge de la chasse de l'arrière sur l'huile
    pub(crate) wobble_phase: f32,
    /// En train de prendre un tremplin (montée, vol, retombée)
    pub(crate) jump: Option<TruckJump>,
    /// Hauteur de la lame de chasse-neige (None : pas de lame)
    pub(crate) plough: Option<f32>,
}

/// Le camion sur un tremplin : hauteur et vitesse verticale au-dessus de ses
/// essieux arrière et de l'essieu de la cabine. Chaque bout suit la planche,
/// puis part en vol libre quand elle s'arrête : l'avant décolle et retombe
/// avant l'arrière.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TruckJump {
    pub(crate) h: [f32; 2],
    pub(crate) v: [f32; 2],
}

/// Roue du camion avec sa propre suspension (voir `update_truck_wheels`).
#[derive(Component)]
pub(crate) struct TruckWheel {
    /// Position locale (x, z) de la roue sur le camion
    pub(crate) local_xz: Vec2,
    pub(crate) offset: f32,
    pub(crate) vel: f32,
    /// Roue de la cabine : elle braque selon le virage
    pub(crate) steers: bool,
}

/// Pose du camion quand le milieu de ses essieux arrière est en `u` sur son
/// trajet (la ligne centrale, ou d'autres routes : `world/roads.rs`), et
/// l'essieu de la cabine aussi, plus loin : ancre (bout arrière des rampes),
/// cap, direction de l'avant, point de référence (milieu des essieux arrière)
pub(crate) fn truck_pose(u: f32) -> (Vec2, f32, Vec2, Vec2) {
    truck_pose_on(&layout(), u)
}

/// Pareil, sur un tracé donné (éditeur)
pub(crate) fn truck_pose_on(lay: &TrackLayout, u: f32) -> (Vec2, f32, Vec2, Vec2) {
    let rear_u = TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.5;
    if lay.open {
        let (anchor, yaw, p_rear) = crate::sphere::frame().truck_pose(u, rear_u);
        return (anchor, yaw, Vec2::new(-yaw.sin(), -yaw.cos()), p_rear);
    }
    let cab_u = TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN / 2.0;
    let (p_rear, along, _, _) = lay.truck_frame(u);
    let p_cab = lay.truck_frame(u + (cab_u - rear_u) / lay.truck_r).0;
    let fwd = (p_cab - p_rear).normalize_or(along);
    let anchor = p_rear - fwd * rear_u;
    let yaw = (-fwd.x).atan2(-fwd.y);
    (anchor, yaw, fwd, p_rear)
}

/// Mouvement du camion qui roule à `speed` en `u` : vitesse de son ancre et
/// vitesse de rotation (rad/s, > 0 dans le sens de l'anneau : le cap diminue).
/// Avec elles, la vitesse exacte de n'importe quel point du camion.
pub(crate) fn truck_motion(u: f32, speed: f32) -> (Vec2, f32) {
    let dt = 0.05;
    let (a1, y1, _, _) = truck_pose(u);
    if layout().open {
        return crate::sphere::frame().truck_motion(a1, speed);
    }
    let (a2, y2, _, _) = truck_pose(u + speed * dt / layout().truck_r);
    ((a2 - a1) / dt, -wrap_pi_f(y2 - y1) / dt)
}

/// Vitesse à laquelle il peut prendre les virages qui arrivent. Seulement sur
/// un trajet déplacé : ses carrefours sont bien plus serrés qu'un circuit.
fn turn_limit(u: f32) -> f32 {
    let lay = layout();
    if lay.truck_path.is_none() {
        return f32::MAX;
    }
    let bend = (0..=10).map(|k| lay.truck_frame(u + k as f32 * 2.0 / lay.truck_r).3.abs()).fold(0.0, f32::max);
    if bend < 0.05 { f32::MAX } else { (TRUCK_TURN_G.get() / bend).sqrt().max(3.0) }
}

/// Peut-on monter sur le camion là où il est ? Non s'il est perché sur une
/// bosse : trop penché, rampes trop raides ou qui ne touchent pas le sol
fn can_climb(truck: &Truck, ground: &Ground) -> bool {
    let Some(o) = ground.obstacles.first() else { return true };
    truck.slope.abs() < 0.2
        && truck.ramp_angles.iter().zip([-1.0, 1.0]).all(|(angle, side)| {
            let (u, h) = ramp_tip(*angle);
            let p = o.anchor + o.forward() * u + o.right() * (side * RAMP_STRIP_X);
            let gap = o.base_y + o.slope * u + h - ground.terrain.height(p.x, p.y);
            gap.abs() < 0.2 && angle + o.slope.atan() < 0.42
        })
}

pub(crate) fn build_truck_obstacle(angle: f32, base_y: f32, slope: f32, ramp_angles: [f32; 2]) -> Obstacle {
    let hw = TRUCK_HALF_WIDTH;
    let mut segments = Vec::new();
    // Les deux rampes étroites (gauche v<0, droite v>0), chacune avec son angle
    for (k, side) in [-1.0_f32, 1.0].into_iter().enumerate() {
        let (u_tip, h_tip) = ramp_tip(ramp_angles[k]);
        let c = side * RAMP_STRIP_X;
        segments.push(ObstacleSegment {
            u_start: u_tip,
            u_end: TRUCK_RAMP_LEN,
            v_min: c - ramp_strip_w() / 2.0,
            v_max: c + ramp_strip_w() / 2.0,
            h_start: h_tip,
            h_end: TRUCK_BED_HEIGHT,
            thickness: RAMP_PHYS_THICK,
            solid: true,
            inside: false,
            });
    }
    // Le plateau, plat, qu'on peut traverser
    segments.push(ObstacleSegment {
        u_start: TRUCK_RAMP_LEN,
        u_end: TRUCK_RAMP_LEN + TRUCK_BED_LEN,
        v_min: -hw,
        v_max: hw,
        h_start: TRUCK_BED_HEIGHT,
        h_end: TRUCK_BED_HEIGHT,
        thickness: TRUCK_BED_HEIGHT - TRUCK_BED_BOTTOM,
        solid: true,
        inside: false,
    });
    // La cabine : un bloc plein, aussi haut que la vraie cabine
    segments.push(ObstacleSegment {
        u_start: TRUCK_RAMP_LEN + TRUCK_BED_LEN,
        u_end: TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN,
        v_min: -hw,
        v_max: hw,
        h_start: TRUCK_CAB_HEIGHT,
        h_end: TRUCK_CAB_HEIGHT,
        thickness: TRUCK_CAB_HEIGHT,
        solid: true,
        inside: false,
    });
    segments.extend(super::stacks::stack_segments());
    let (anchor, yaw, _, _) = truck_pose(angle);
    let (lin_vel, angular_velocity) = truck_motion(angle, TRUCK_SPEED.get());
    Obstacle {
        anchor,
        yaw,
        half_width: hw,
        angular_velocity,
        lin_vel,
        pivot: anchor,
        base_y,
        slope,
        base_vy: 0.0,
        slope_rate: 0.0,
        segments,
        carrier: true,
        passing: false,
    }
}

/// Construit le camion bleu : rampe inclinée, plateau sur 4 roues, cabine sur
/// 2 roues et pare-brise. Tout est posé en coordonnées LOCALES, enfant d'une
/// entité parente dont `update_truck` fait tourner la position et
/// l'orientation chaque frame — donc pas besoin ici de calculer la moindre
/// direction dans le monde.
/// Le camion porte-voitures bleu modélisé en voxels dans Blender : la caisse
/// (plateau + cabine), une roue réutilisée 6 fois et une planche réutilisée 2 fois.
pub(crate) fn spawn_truck(commands: &mut Commands, asset_server: &AssetServer, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) {
    let start_u = layout().truck_u;
    let (anchor, yaw, _, _) = truck_pose(start_u);
    let start_pos = Vec3::new(anchor.x, layout().truck_height(start_u), anchor.y);

    commands
        .spawn((
            Transform::from_translation(start_pos).with_rotation(Quat::from_rotation_y(yaw)),
            Visibility::default(),
            SpinSpeed(TRUCK_SPEED.get()),
            Tar::default(),
            Truck {
                angle: start_u,
                ramp_angles: [RAMP_REST_ANGLE.get(); 2],
                base_y: layout().truck_height(start_u),
                slope: 0.0,
                speed: TRUCK_SPEED.get(),
                oil_time: 0.0,
                glue_time: 0.0,
                oil_kind: OilKind::Tar,
                wobble_phase: 0.0,
                jump: None,
                plough: None,
            },
        ))
        .with_children(|p| truck_model(p, asset_server, meshes, materials));
}

/// Le modèle du camion (caisse, cheminées, planches, roues), enfant de son
/// entité : origine au bout arrière, au sol, l'avant vers -Z
pub(crate) fn truck_model(p: &mut ChildBuilder, asset_server: &AssetServer, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) {
    let body_scene: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/camion_caisse.glb"));
    let wheel_scene: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/camion_roue.glb"));
    let ramp_scene: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/camion_rampe.glb"));
    // Grosses roues, placées à l'extérieur de la caisse pour rester visibles.
    let wheel_r = TRUCK_WHEEL_R.get();
    let wheel_x = TRUCK_HALF_WIDTH + 0.17;
    // L'avant du camion (direction de marche) correspond aux z locaux
    // négatifs : u croissant <=> z = -u (cohérent avec le "forward" utilisé
    // partout ailleurs dans ce fichier pour une entité tournée de `yaw`).
    let cab_z = -(TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN / 2.0);
    // Les roues avant (cabine) braquent selon la courbure de la piste (voir
    // `update_truck_wheels`)
    let truck_steer = 0.0;

    // La caisse : plateau et cabine (origine du modèle = bout arrière, au sol)
    p.spawn((SceneRoot(body_scene), Transform::default()));
    super::stacks::spawn_stacks(p, meshes, materials);

    // Les deux rampes articulées (planches), une par côté
    for (index, side) in [-1.0_f32, 1.0].into_iter().enumerate() {
        p.spawn((
            SceneRoot(ramp_scene.clone()),
            ramp_transform(side, RAMP_REST_ANGLE.get()),
            TruckRamp { index, side, angle: RAMP_REST_ANGLE.get(), ang_vel: 0.0, sparks: -1.0 },
        ));
    }

    // 4 roues sous le plateau (deux essieux) et 2 sous la cabine
    let bed_axles = [-(TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.2), -(TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.8)];
    for (dz, steer) in [(bed_axles[0], 0.0), (bed_axles[1], 0.0), (cab_z, truck_steer)] {
        for sx in [-1.0_f32, 1.0] {
            p.spawn((
                SceneRoot(wheel_scene.clone()),
                Transform::from_xyz(sx * wheel_x, wheel_r, dz),
                TruckWheel { local_xz: Vec2::new(sx * wheel_x, dz), offset: 0.0, vel: 0.0, steers: dz == cab_z },
                WheelRot { fixed_steer: steer, ..WheelRot::new(Quat::IDENTITY, false, wheel_r) },
            ));
        }
    }
}

/// Suspension indépendante des roues du camion, même principe que pour la
/// voiture : chaque roue regarde le relief de la piste exactement sous elle.
/// Le camion étant un long corps rigide incliné d'un bout à l'autre, ses
/// roues du milieu "pendent" dans le creux et se compriment sur la bosse.
/// (On n'utilise que le terrain : le camion ne roule pas sur lui-même.)
pub(crate) fn update_truck_wheels(
    time: Res<Time>,
    ground: Res<Ground>,
    truck_q: Query<(Entity, &Transform, &Truck), Without<TruckWheel>>,
    mut wheel_q: Query<(&Parent, &mut Transform, &mut TruckWheel, &mut WheelRot)>,
) {
    let Ok((truck_entity, truck_tf, truck)) = truck_q.get_single() else { return };
    let dt = time.delta_secs().min(0.05);
    // braquage des roues de la cabine : angle = atan(empattement × courbure), négatif = à droite
    let wheelbase = TRUCK_BED_LEN * 0.5 + TRUCK_CAB_LEN * 0.5;
    let lay = layout();
    let decks = truck_decks(&lay, truck_tf.translation.xz());
    let k = lay.truck_frame(truck.angle + wheelbase * 0.5 / lay.truck_r).3;
    let steer = -(wheelbase * k).atan();
    for (parent, mut tf, mut wheel, mut rot) in &mut wheel_q {
        if parent.get() != truck_entity {
            continue;
        }
        if wheel.steers {
            rot.fixed_steer = steer;
        }
        // Point de contact "au repos" de la roue (bas de roue), en monde
        let contact = truck_tf.transform_point(Vec3::new(wheel.local_xz.x, 0.0, wheel.local_xz.y));
        let ground_h = ground.terrain.height(contact.x, contact.z).max(deck_height(&decks, contact.xz()).unwrap_or(f32::MIN));
        let target = (ground_h - contact.y).clamp(-TRUCK_WHEEL_TRAVEL.get(), TRUCK_WHEEL_TRAVEL.get());
        let a = TRUCK_WHEEL_K.get() * (target - wheel.offset) - TRUCK_WHEEL_DAMP.get() * wheel.vel;
        wheel.vel += a * dt;
        wheel.offset = (wheel.offset + wheel.vel * dt).clamp(-TRUCK_WHEEL_TRAVEL.get(), TRUCK_WHEEL_TRAVEL.get());
        tf.translation.y = TRUCK_WHEEL_R.get() + wheel.offset;
    }
}

/// De combien (m) la caisse peut s'enfoncer un court instant : les
/// suspensions encaissent
const JUMP_SINK: f32 = 0.2;

/// Le camion prend un tremplin : monte dessus, décolle au bout et retombe.
/// Renvoie faux (sans rien changer) quand il roule normalement.
fn take_tremplin(truck: &mut Truck, ground: &Ground, probe: &Obstacle, (rear_u, cab_u): (f32, f32), clearance: &dyn Fn(f32) -> f32, dt: f32) -> bool {
    let decks = truck_decks(&layout(), probe.anchor);
    if decks.is_empty() && truck.jump.is_none() {
        return false;
    }
    let total = TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN;
    // le sol sous l'axe du camion : (u, hauteur), et s'il y a un tremplin
    let mut over = false;
    let steps = ((total - TRUCK_RAMP_LEN) / 0.2).ceil() as usize;
    let floor: Vec<(f32, f32)> = (0..=steps)
        .map(|i| {
            let u = TRUCK_RAMP_LEN + (total - TRUCK_RAMP_LEN) * i as f32 / steps as f32;
            let p = probe.anchor + probe.forward() * u;
            let h = ground.terrain.height(p.x, p.y);
            let deck = deck_height(&decks, p).filter(|d| *d > h);
            over |= deck.is_some();
            (u, deck.unwrap_or(h))
        })
        .collect();
    let mut jump = match truck.jump {
        Some(j) => j,
        None if over => TruckJump { h: [rear_u, cab_u].map(|u| truck.base_y + truck.slope * u), v: [0.0; 2] },
        None => return false,
    };
    // (penché, le camion tient moins de place à plat : le bas de sa cabine
    // commence plus tôt)
    let cos = 1.0 / truck.slope.hypot(1.0);
    // Remonte la ligne de caisse (deux bouts) juste ce qu'il faut pour que
    // rien ne passe sous le sol, à `sink` près
    let clear = |h: &mut [f32; 2], sink: f32| {
        for _ in 0..12 {
            let mut worst = (0.001, 0.0);
            for &(u, y) in &floor {
                let s = (u - rear_u) / (cab_u - rear_u);
                let miss = y - clearance(u / cos) - sink - (h[0] + (h[1] - h[0]) * s);
                if miss > worst.0 {
                    worst = (miss, s);
                }
            }
            if worst.0 <= 0.001 {
                break;
            }
            let (a, b) = ((1.0 - worst.1).max(0.0), worst.1.max(0.0));
            for (end, share) in [(0, a), (1, b)] {
                h[end] += worst.0 * share / (a * a + b * b);
            }
        }
    };
    let at = |u: f32| floor.iter().min_by(|a, b| (a.0 - u).abs().total_cmp(&(b.0 - u).abs())).map_or(0.0, |f| f.1);
    let axles = [0.2, 0.8].map(|k| at(TRUCK_RAMP_LEN + TRUCK_BED_LEN * k));
    let goal = [(axles[0] + axles[1]) * 0.5, at(cab_u)];
    let old = jump.h;
    let g = GRAVITY.get();
    let flying = [0, 1].map(|e| old[e] > goal[e] + 0.05);
    // En l'air, le camion se remet doucement à plat. Un seul bout en l'air :
    // l'autre, encore posé, le porte en partie, il tombe donc moins vite
    let pull = match flying {
        [true, true] => {
            let level = -TRUCK_JUMP_LEVEL.get() * (old[1] - old[0]) - 2.0 * TRUCK_JUMP_LEVEL.get().sqrt() * (jump.v[1] - jump.v[0]);
            [-g - level * 0.5, -g + level * 0.5]
        }
        _ => [-g * TRUCK_JUMP_NOSE.get(); 2],
    };
    let mut free = [0.0; 2];
    for e in 0..2 {
        // vol libre, ou posé : on suit la planche (ou le sol) d'assez près
        jump.v[e] += pull[e] * dt;
        free[e] = old[e] + jump.v[e] * dt;
        let follow = old[e] + (goal[e] - old[e]) * (1.0 - (-14.0 * dt).exp());
        jump.h[e] = follow.max(free[e]).max(goal[e] - JUMP_SINK);
    }
    clear(&mut jump.h, JUMP_SINK * 0.5);
    for e in 0..2 {
        if jump.h[e] > free[e] + 1e-4 {
            jump.v[e] = ((jump.h[e] - old[e]) / dt).min(TRUCK_JUMP_MAX_VY.get());
        }
    }
    truck.slope = (jump.h[1] - jump.h[0]) / (cab_u - rear_u);
    truck.base_y = jump.h[0] - truck.slope * rear_u;
    // reposé sur la piste, plus de tremplin dessous : conduite normale
    let down = (0..2).all(|e| jump.h[e] - goal[e] < 0.03);
    truck.jump = (over || !down).then_some(jump);
    true
}

/// Fait avancer le camion le long de la piste et tient `Obstacles` à jour
/// (seule l'entrée d'indice 0 est le camion pour l'instant).
pub(crate) fn update_truck(
    time: Res<Time>,
    mut ground: ResMut<Ground>,
    net: Res<Net>,
    settings: Res<Settings>,
    mut smoke: SmokeMaker,
    mut event: ResMut<TruckEvent>,
    (news, game): (Res<crate::teams::sync::HostNews>, Res<TeamGame>),
    mut smoke_timer: Local<f32>,
    mut q: Query<(&mut Transform, &mut Truck, &mut SpinSpeed)>,
) {
    let Ok((mut tf, mut truck, mut spin)) = q.get_single_mut() else {
        return;
    };
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return; // partie en pause
    }

    // ── Huile : une roue du camion sur une flaque, et il patine un moment ──
    {
        let probe = build_truck_obstacle(truck.angle, 0.0, 0.0, truck.ramp_angles);
        let wheels_u = [
            TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.2,
            TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.8,
            TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN / 2.0,
        ];
        let seen = crate::sphere::around(probe.anchor);
        let oil: Vec<(Vec2, f32, OilKind)> = net.oil.iter().flat_map(|o| o.spots(seen.see_dir(o.pos, o.dir)).into_iter().map(|(p, r)| (p, r, o.kind))).collect();
        for u in wheels_u {
            for side in [-1.0_f32, 1.0] {
                let p = probe.anchor + probe.forward() * u + probe.right() * (side * TRUCK_HALF_WIDTH);
                for (.., kind) in oil.iter().filter(|o| o.0.distance(p) < o.1 + 0.6) {
                    truck.oil_kind = *kind;
                    if kind.slides() {
                        truck.oil_time = TRUCK_OIL_TIME.get();
                    } else {
                        truck.glue_time = TRUCK_GLUE_TIME.get();
                    }
                }
            }
        }
    }
    // (en réseau, tout ça se décide chez l'hôte)
    let news = news.truck;
    if let Some(n) = news {
        truck.oil_time = n.oil_time + dt;
        truck.glue_time = n.glue_time + dt;
        truck.wobble_phase = n.wobble_phase - dt * TRUCK_WOBBLE_RATE;
    }
    truck.oil_time = (truck.oil_time - dt).max(0.0);
    truck.glue_time = (truck.glue_time - dt).max(0.0);
    let oily = truck.oil_time > 0.0;
    // (la mauve le retient un peu, sans jamais l'arrêter)
    let glued = truck.glue_time > 0.0;
    // (il accélère un peu pendant un événement)
    // (mode Chariot : il ne roule que poussé par une équipe)
    let mut convoy = (active_mode().rules.win == WinRule::Convoy).then(|| convoy::truck_wish(&game));
    if let Some(c) = convoy.as_mut().filter(|_| game.riders == [0, 0] && !can_climb(&truck, &ground)) {
        c.0 = CONVOY_CREEP.get();
    }
    let truck_r = layout().truck_r;
    let cruise = (convoy.map_or(TRUCK_SPEED.get(), |c| c.0) * event.speed()).min(turn_limit(truck.angle));
    let target_speed = if oily {
        cruise * TRUCK_OIL_SPEED_FACTOR.get()
    } else if glued {
        cruise * TRUCK_GLUE_SPEED.get()
    } else {
        cruise
    };
    // perd vite sa vitesse sur l'huile, la reprend doucement ensuite
    let rate = if oily || glued || truck.speed > turn_limit(truck.angle) { 3.0 } else { convoy.map_or(0.8, |c| c.1) };
    match news {
        // chez un joueur en réseau : on rejoint en douceur le camion de l'hôte
        // (trop loin : on saute à sa place)
        Some(n) => {
            let gap = wrap_pi_f(n.angle - truck.angle) * truck_r;
            if gap.abs() > 12.0 {
                truck.angle = normalize_angle(n.angle);
                truck.speed = n.speed;
            } else {
                let wish = n.speed + (gap * 2.0).clamp(-6.0, 6.0);
                truck.speed += (wish - truck.speed) * (1.0 - (-8.0 * dt).exp());
            }
        }
        None => match event.pump_stop() {
            // Essence : il freine d'un coup régulier jusqu'à la borne
            Some(stop) => {
                let left = wrap_pi_f(stop - truck.angle) * truck_r;
                if event.parked || left < 0.03 {
                    event.parked = true;
                    truck.speed = 0.0;
                } else {
                    let pace = cruise.max(5.0);
                    let brake = pace * (left / pump_way()).min(1.0).sqrt();
                    truck.speed = (truck.speed + 8.0 * dt).min(brake.max(0.4)).min(left / dt);
                }
            }
            None => truck.speed += (target_speed - truck.speed) * (1.0 - (-rate * dt).exp()),
        },
    }
    if news.is_some() {
        event.parked = event.pump_stop().is_some_and(|stop| truck.speed.abs() < 0.3 && (wrap_pi_f(stop - truck.angle) * truck_r).abs() < 0.5);
    }
    truck.wobble_phase += dt * TRUCK_WOBBLE_RATE;
    // Chasse de l'arrière : oscillation qui s'éteint avec le temps d'huile
    let wobble = TRUCK_OIL_WOBBLE.get() * (truck.oil_time / TRUCK_OIL_TIME.get()) * truck.wobble_phase.sin();
    // les roues patinent : elles tournent plus vite que le camion n'avance
    spin.0 = if oily && truck.speed > 0.5 { TRUCK_SPEED.get() * 1.6 } else { truck.speed };
    // Option de test « figer les PNJ » : camion figé sur place (il repart en
    // douceur ensuite)
    if settings.freeze_npcs && testing() || layout().data.lab {
        truck.speed = 0.0;
        truck.oil_time = 0.0;
        truck.glue_time = 0.0;
        spin.0 = 0.0;
        // (essai de boue : garé à sa place, même si le circuit vient de changer)
        if layout().data.lab {
            truck.angle = layout().truck_u;
        }
    }
    truck.angle = normalize_angle(truck.angle + (truck.speed / truck_r) * dt);

    // Le camion repose sur ses roues. On cherche la ligne de caisse
    // (hauteur à l'arrière + pente) qui passe par les essieux, puis on la
    // remonte juste assez pour qu'aucun point du dessous du camion (roues,
    // bout de rampe, bas du plateau, cabine) ne s'enfonce dans le sol.
    // Avant, on ne regardait que l'avant et l'arrière : au sommet de la
    // bosse, le milieu du camion passait sous le sol.
    let probe = build_truck_obstacle(truck.angle, 0.0, 0.0, truck.ramp_angles);
    let total_len = TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN;
    let ground_at = |u: f32| {
        let p = probe.anchor + probe.forward() * u;
        ground.terrain.height(p.x, p.y)
    };
    let axle_a = TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.2;
    let axle_b = TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.8;
    let axle_cab = TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN / 2.0;
    let rear_u = (axle_a + axle_b) / 2.0;
    let rear_h = ground_at(axle_a).max(ground_at(axle_b));
    let slope = (ground_at(axle_cab) - rear_h) / (axle_cab - rear_u);
    let mut base = rear_h - slope * rear_u;
    // Garde au sol du dessous de la caisse selon l'endroit (u) : le plateau
    // est surélevé, la cabine touche presque. Les rampes, articulées, ne
    // comptent pas : elles pivotent d'elles-mêmes au contact du sol.
    let clearance = |u: f32| {
        if u < TRUCK_RAMP_LEN + TRUCK_BED_LEN {
            TRUCK_BED_BOTTOM
        } else {
            0.0
        }
    };
    let mut lift = 0.0_f32;
    for k in 0..=((total_len / 0.5) as usize) {
        let u = (k as f32 * 0.5).min(total_len);
        if u < TRUCK_RAMP_LEN {
            continue;
        }
        lift = lift.max(ground_at(u) - clearance(u) - (base + slope * u));
    }
    for u in [axle_a, axle_b, axle_cab] {
        lift = lift.max(ground_at(u) - (base + slope * u));
    }
    base += lift;

    let (old_base, old_slope) = (truck.base_y, truck.slope);
    if !take_tremplin(&mut truck, &ground, &probe, (rear_u, axle_cab), &clearance, dt) {
        // Petit lissage, pour que les irrégularités ne fassent pas trembler la caisse
        let k = 1.0 - (-12.0 * dt).exp();
        truck.base_y += (base - truck.base_y) * k;
        truck.slope += (slope - truck.slope) * k;
    }
    let (base_y, body_slope) = (truck.base_y, truck.slope);

    // Chasse : tout le camion pivote autour de sa cabine (c'est l'arrière qui part)
    let cab = probe.anchor + probe.forward() * axle_cab;
    let rel = probe.anchor - cab;
    let (s, c) = wobble.sin_cos();
    // même sens de rotation que `Quat::from_rotation_y` sur (x, z)
    let anchor = cab + Vec2::new(rel.x * c + rel.y * s, -rel.x * s + rel.y * c);

    // la lame de chasse-neige suit le relief devant la cabine
    truck.plough = (event.active == Some(TruckEventKind::Double)).then(|| plough_height(truck.plough, &truck, &probe, &ground, event.age, dt));
    if let Some(obs) = ground.obstacles.get_mut(0) {
        *obs = build_truck_obstacle(truck.angle, base_y, body_slope, truck.ramp_angles);
        if let Some(lift) = truck.plough {
            obs.segments.extend(plough_segments(lift));
            obs.half_width = PLOUGH_HALF;
        }
        obs.anchor = anchor;
        obs.yaw += wobble;
        let (lin_vel, w) = truck_motion(truck.angle, truck.speed);
        obs.angular_velocity = w;
        obs.lin_vel = lin_vel;
        // (mouvement calculé sans la chasse sur l'huile, comme avant)
        obs.pivot = probe.anchor;
        if dt > 0.0 {
            obs.base_vy = (base_y - old_base) / dt;
            obs.slope_rate = (body_slope - old_slope) / dt;
        }
    }

    tf.translation = Vec3::new(anchor.x, base_y, anchor.y);
    let heading = probe.yaw + wobble;
    tf.rotation = Quat::from_rotation_y(heading) * Quat::from_rotation_x(body_slope.atan());
    if event.filling() {
        // il tremblote pendant le plein (seulement le modèle)
        let (t, k) = (time.elapsed_secs(), PUMP_SHAKE.get());
        tf.translation.y += k * (0.6 * (t * 71.0).sin() + 0.4 * (t * 113.0).sin());
        tf.rotation *= Quat::from_rotation_z(k * 0.35 * (t * 59.0).sin());
    }

    // Fumée des pneus arrière qui patinent sur l'huile
    *smoke_timer -= dt;
    if oily && *smoke_timer <= 0.0 {
        *smoke_timer = TIRE_SMOKE_INTERVAL.get() * 1.5;
        let fwd = Vec2::new(-heading.sin(), -heading.cos());
        let right = Vec2::new(-fwd.y, fwd.x);
        for side in [-1.0_f32, 1.0] {
            let p = anchor + fwd * (TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.5) + right * (side * (TRUCK_HALF_WIDTH + 0.17));
            let pos = Vec3::new(p.x, base_y + 0.3, p.y);
            smoke.puff(SmokeKind::Tire, pos, Vec3::new(-fwd.x, 0.4, -fwd.y), 1.0);
        }
    }
}
