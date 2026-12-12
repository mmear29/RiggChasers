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
}

/// Roue du camion avec sa propre suspension (voir `update_truck_wheels`).
#[derive(Component)]
pub(crate) struct TruckWheel {
    /// Position locale (x, z) de la roue sur le camion
    pub(crate) local_xz: Vec2,
    pub(crate) offset: f32,
    pub(crate) vel: f32,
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
            v_min: c - RAMP_STRIP_W / 2.0,
            v_max: c + RAMP_STRIP_W / 2.0,
            h_start: h_tip,
            h_end: TRUCK_BED_HEIGHT,
            thickness: RAMP_PHYS_THICK,
            solid: false,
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
        solid: false,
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
    });
    Obstacle {
        anchor: Vec2::new(TRUCK_RADIUS * angle.cos(), TRUCK_RADIUS * angle.sin()),
        yaw: PI - angle,
        half_width: hw,
        angular_velocity: TRUCK_SPEED / TRUCK_RADIUS,
        base_y,
        slope,
        base_vy: 0.0,
        slope_rate: 0.0,
        segments,
    }
}

/// Construit le camion bleu : rampe inclinée, plateau sur 4 roues, cabine sur
/// 2 roues et pare-brise. Tout est posé en coordonnées LOCALES, enfant d'une
/// entité parente dont `update_truck` fait tourner la position et
/// l'orientation chaque frame — donc pas besoin ici de calculer la moindre
/// direction dans le monde.
/// Le camion porte-voitures bleu modélisé en voxels dans Blender : la caisse
/// (plateau + cabine), une roue réutilisée 6 fois et une planche réutilisée 2 fois.
pub(crate) fn spawn_truck(commands: &mut Commands, asset_server: &AssetServer) {
    let body_scene: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/camion_caisse.glb"));
    let wheel_scene: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/camion_roue.glb"));
    let ramp_scene: Handle<Scene> = asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/camion_rampe.glb"));
    // Grosses roues, placées à l'extérieur de la caisse pour rester visibles.
    let wheel_r = TRUCK_WHEEL_R;
    let wheel_x = TRUCK_HALF_WIDTH + 0.17;
    // L'avant du camion (direction de marche) correspond aux z locaux
    // négatifs : u croissant <=> z = -u (cohérent avec le "forward" utilisé
    // partout ailleurs dans ce fichier pour une entité tournée de `yaw`).
    let cab_z = -(TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN / 2.0);
    // Le camion tourne en permanence sur un cercle de rayon TRUCK_RADIUS, vers
    // la droite (son cap diminue). Ses roues avant (cabine) gardent donc un
    // braquage constant : angle = atan(empattement / rayon), négatif = à droite.
    let rear_axle_z = -(TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.5); // milieu des 2 essieux du plateau
    let wheelbase = rear_axle_z - cab_z;
    let truck_steer = -(wheelbase / TRUCK_RADIUS).atan();

    let start_pos = Vec3::new(
        TRUCK_RADIUS * TRUCK_START_ANGLE.cos(),
        track_height(TRUCK_START_ANGLE),
        TRUCK_RADIUS * TRUCK_START_ANGLE.sin(),
    );

    commands
        .spawn((
            Transform::from_translation(start_pos)
                .with_rotation(Quat::from_rotation_y(PI - TRUCK_START_ANGLE)),
            Visibility::default(),
            SpinSpeed(TRUCK_SPEED),
            Truck {
                angle: TRUCK_START_ANGLE,
                ramp_angles: [RAMP_REST_ANGLE; 2],
                base_y: track_height(TRUCK_START_ANGLE),
                slope: 0.0,
            },
        ))
        .with_children(|p| {
            // La caisse : plateau et cabine (origine du modèle = bout arrière, au sol)
            p.spawn((SceneRoot(body_scene), Transform::default()));

            // Les deux rampes articulées (planches), une par côté
            for (index, side) in [-1.0_f32, 1.0].into_iter().enumerate() {
                p.spawn((
                    SceneRoot(ramp_scene.clone()),
                    ramp_transform(side, RAMP_REST_ANGLE),
                    TruckRamp { index, side, angle: RAMP_REST_ANGLE, ang_vel: 0.0 },
                ));
            }

            // 4 roues sous le plateau (deux essieux) et 2 sous la cabine
            let bed_axles = [-(TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.2), -(TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.8)];
            for (dz, steer) in [(bed_axles[0], 0.0), (bed_axles[1], 0.0), (cab_z, truck_steer)] {
                for sx in [-1.0_f32, 1.0] {
                    p.spawn((
                        SceneRoot(wheel_scene.clone()),
                        Transform::from_xyz(sx * wheel_x, wheel_r, dz),
                        TruckWheel { local_xz: Vec2::new(sx * wheel_x, dz), offset: 0.0, vel: 0.0 },
                        WheelRot { fixed_steer: steer, ..WheelRot::new(Quat::IDENTITY, false, wheel_r) },
                    ));
                }
            }
        });
}

/// Suspension indépendante des roues du camion, même principe que pour la
/// voiture : chaque roue regarde le relief de la piste exactement sous elle.
/// Le camion étant un long corps rigide incliné d'un bout à l'autre, ses
/// roues du milieu "pendent" dans le creux et se compriment sur la bosse.
/// (On n'utilise que le terrain : le camion ne roule pas sur lui-même.)
pub(crate) fn update_truck_wheels(
    time: Res<Time>,
    ground: Res<Ground>,
    truck_q: Query<(Entity, &Transform), (With<Truck>, Without<TruckWheel>)>,
    mut wheel_q: Query<(&Parent, &mut Transform, &mut TruckWheel)>,
) {
    let Ok((truck_entity, truck_tf)) = truck_q.get_single() else { return };
    let dt = time.delta_secs().min(0.05);
    for (parent, mut tf, mut wheel) in &mut wheel_q {
        if parent.get() != truck_entity {
            continue;
        }
        // Point de contact "au repos" de la roue (bas de roue), en monde
        let contact = truck_tf.transform_point(Vec3::new(wheel.local_xz.x, 0.0, wheel.local_xz.y));
        let ground_h = ground.terrain.height(contact.x, contact.z);
        let target = (ground_h - contact.y).clamp(-TRUCK_WHEEL_TRAVEL, TRUCK_WHEEL_TRAVEL);
        let a = TRUCK_WHEEL_K * (target - wheel.offset) - TRUCK_WHEEL_DAMP * wheel.vel;
        wheel.vel += a * dt;
        wheel.offset = (wheel.offset + wheel.vel * dt).clamp(-TRUCK_WHEEL_TRAVEL, TRUCK_WHEEL_TRAVEL);
        tf.translation.y = TRUCK_WHEEL_R + wheel.offset;
    }
}

/// Fait avancer le camion le long de la piste et tient `Obstacles` à jour
/// (seule l'entrée d'indice 0 est le camion pour l'instant).
pub(crate) fn update_truck(time: Res<Time>, mut ground: ResMut<Ground>, mut q: Query<(&mut Transform, &mut Truck)>) {
    let Ok((mut tf, mut truck)) = q.get_single_mut() else {
        return;
    };
    let dt = time.delta_secs().min(0.05);
    truck.angle = normalize_angle(truck.angle + (TRUCK_SPEED / TRUCK_RADIUS) * dt);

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

    // Petit lissage, pour que les irrégularités ne fassent pas trembler la caisse
    let k = 1.0 - (-12.0 * dt).exp();
    let (old_base, old_slope) = (truck.base_y, truck.slope);
    truck.base_y += (base - truck.base_y) * k;
    truck.slope += (slope - truck.slope) * k;
    let (base_y, body_slope) = (truck.base_y, truck.slope);

    if let Some(obs) = ground.obstacles.get_mut(0) {
        *obs = build_truck_obstacle(truck.angle, base_y, body_slope, truck.ramp_angles);
        if dt > 0.0 {
            obs.base_vy = (base_y - old_base) / dt;
            obs.slope_rate = (body_slope - old_slope) / dt;
        }
    }

    tf.translation = Vec3::new(probe.anchor.x, base_y, probe.anchor.y);
    tf.rotation = Quat::from_rotation_y(PI - truck.angle) * Quat::from_rotation_x(body_slope.atan());
}
