//! Les planches articulées à l'arrière du camion.

use crate::*;

/// Position (u, h) du bout d'une rampe, dans le repère du camion (u le long
/// du camion, h au-dessus de sa ligne de base), pour un angle donné.
pub(crate) fn ramp_tip(angle: f32) -> (f32, f32) {
    (
        TRUCK_RAMP_LEN - RAMP_STRIP_LEN * angle.cos(),
        TRUCK_BED_HEIGHT - RAMP_STRIP_LEN * angle.sin(),
    )
}

/// Largeur des planches (m) : celle du modèle voxel, élargie
pub(crate) fn ramp_strip_w() -> f32 {
    0.75 * RAMP_WIDTH_SCALE.get()
}

/// Une des deux rampes articulées du camion (côté -1 = gauche, +1 = droite)
#[derive(Component)]
pub(crate) struct TruckRamp {
    pub(crate) index: usize,
    pub(crate) side: f32,
    pub(crate) angle: f32,
    pub(crate) ang_vel: f32,
    /// Étincelles en attente (elles sortent une par une)
    pub(crate) sparks: f32,
}

/// Transform local d'une rampe pour un angle donné : la planche (modèle
/// voxel dont l'origine est la charnière, s'étendant vers l'arrière, dessus
/// à hauteur de la charnière) pivote autour de l'arrière du plateau.
/// rotation_x(a) envoie +Z local (vers l'arrière) sur (0, -sin a, cos a) : vers le bas.
pub(crate) fn ramp_transform(side: f32, angle: f32) -> Transform {
    let hinge = Vec3::new(side * RAMP_STRIP_X, TRUCK_BED_HEIGHT, -TRUCK_RAMP_LEN);
    Transform::from_translation(hinge)
        .with_rotation(Quat::from_rotation_x(angle))
        .with_scale(Vec3::new(RAMP_WIDTH_SCALE.get(), 1.0, 1.0))
}

/// Physique propre à chaque rampe : un levier articulé qui tombe sous son
/// propre poids, et dont le bout ne peut pas s'enfoncer dans le sol. Quand
/// le camion passe une bosse, le sol soulève les rampes ; dans un creux,
/// elles retombent et se balancent un peu avant de se reposer.
pub(crate) fn update_truck_ramps(
    time: Res<Time>,
    ground: Res<Ground>,
    mut truck_q: Query<(Entity, &Transform, &mut Truck), Without<TruckRamp>>,
    mut ramps: Query<(&Parent, &mut Transform, &mut TruckRamp)>,
    cars: Query<(&Transform, &CarModel), (Without<TruckRamp>, Without<Truck>)>,
    mut commands: Commands,
    fx: Res<FxAssets>,
    mut seed: Local<u32>,
) {
    let Ok((truck_entity, truck_tf, mut truck)) = truck_q.get_single_mut() else { return };
    // Caisses des voitures (dans le repère du camion) qui peuvent se trouver
    // SOUS une planche : la planche ne doit jamais les traverser, elle se pose
    // dessus et se soulève avec elles.
    let truck_inv = truck_tf.compute_affine().inverse();
    let car_boxes: Vec<(Transform, CarDims)> = cars
        .iter()
        .map(|(ctf, m)| (*ctf, car_dims(m.0)))
        .collect();
    let dt = time.delta_secs().min(0.05);
    let decks = truck_decks(&layout(), truck_tf.translation.xz());
    let pitch = truck.slope.atan(); // caisse inclinée vers le haut à l'avant = rampes plus basses
    for (parent, mut tf, mut ramp) in &mut ramps {
        if parent.get() != truck_entity {
            continue;
        }
        // Gravité : couple maximal quand la planche est horizontale dans le
        // monde, nul quand elle pend à la verticale (barre articulée à un bout).
        let world_angle = ramp.angle + pitch;
        let alpha = 1.5 * GRAVITY.get() / RAMP_STRIP_LEN * world_angle.cos() - RAMP_DAMP.get() * ramp.ang_vel;
        ramp.ang_vel += alpha * dt;
        ramp.angle = (ramp.angle + ramp.ang_vel * dt).clamp(-0.4, 1.45);

        // Le bout de la planche ne traverse pas le sol : s'il est dessous, on
        // cherche (par dichotomie) l'angle où il touche juste le sol.
        let side = ramp.side;
        let tip_gap = |a: f32| {
            let gap = |along: f32| {
                let s = RAMP_STRIP_LEN * along;
                let w = truck_tf.transform_point(Vec3::new(side * RAMP_STRIP_X, TRUCK_BED_HEIGHT - s * a.sin(), -TRUCK_RAMP_LEN + s * a.cos()));
                // (au-dessus d'un tremplin que le camion prend : sa planche)
                (w.y - ground.terrain.height(w.x, w.z), deck_height(&decks, w.xz()).map_or(f32::MAX, |d| w.y - d))
            };
            let tip = gap(1.0);
            // en passant le sommet, c'est le milieu de la planche qui frotte
            [0.25, 0.5, 0.75].iter().fold(tip.0.min(tip.1), |m, s| m.min(gap(*s).1))
        };
        // La planche traverse-t-elle la caisse d'une voiture placée dessous ?
        // (on teste des points de la planche, sur sa longueur et sa largeur)
        let cx = side * RAMP_STRIP_X;
        let hinge = Vec3::new(cx, TRUCK_BED_HEIGHT, -TRUCK_RAMP_LEN);
        let hits_car = |a: f32| {
            let dir = Vec3::new(0.0, -a.sin(), a.cos()); // le long de la planche
            let nrm = Vec3::new(0.0, a.cos(), a.sin()); // perpendiculaire, vers le haut
            for (ctf, dims) in &car_boxes {
                // Seule une voiture vraiment SOUS la planche la soulève : son
                // centre doit être sous la planche (pas devant son bout, ni
                // posé dessus). Une voiture qui arrive vers le bout de la
                // rampe, même s'il flotte un peu au-dessus du sol, ne la fait
                // plus jamais sauter.
                let d = truck_inv.transform_point3(ctf.translation) - hinge;
                let along = d.dot(dir);
                if d.dot(nrm) > -0.5 || along < 0.3 || along > RAMP_STRIP_LEN - 0.3 {
                    continue;
                }
                let inv_rot = ctf.rotation.inverse();
                let (hw, bot, top, zf, zr) = dims.body;
                let (rw, ry, rf, rr) = dims.roof;
                for i in 1..=8 {
                    let s_len = RAMP_STRIP_LEN * i as f32 / 8.0;
                    for dx in [-0.5_f32, 0.0, 0.5] {
                        let local = hinge + dir * s_len + Vec3::X * (dx * ramp_strip_w()) - nrm * RAMP_PHYS_THICK;
                        let world = truck_tf.transform_point(local);
                        let q = inv_rot * (world - ctf.translation);
                        let in_body = q.x.abs() < hw && q.y > bot && q.y < top && q.z > zf.min(zr) && q.z < zf.max(zr);
                        let in_roof = q.x.abs() < rw && q.y >= top && q.y < ry && q.z > rf.min(rr) && q.z < rf.max(rr);
                        if in_body || in_roof {
                            return true;
                        }
                    }
                }
            }
            false
        };
        let ok = |a: f32| tip_gap(a) >= 0.0 && !hits_car(a);
        if !ok(ramp.angle) {
            // on remonte la planche (angle plus petit = bout plus haut) jusqu'à
            // une position libre, puis on affine par dichotomie
            let mut hi = ramp.angle;
            let mut lo = ramp.angle;
            let mut found = false;
            while lo > -0.4 {
                lo = (lo - 0.05).max(-0.4);
                if ok(lo) {
                    found = true;
                    break;
                }
                hi = lo;
            }
            if found {
                for _ in 0..12 {
                    let mid = (lo + hi) / 2.0;
                    if ok(mid) {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
            }
            ramp.angle = lo;
            // planche lourde : elle se pose et reste posée, sans rebond
            ramp.ang_vel = 0.0;
        }
        // Elle racle un tremplin : des étincelles, et une gerbe quand elle
        // tape le haut de la planche avant de retomber
        let hinge_w = |s: f32| truck_tf.transform_point(Vec3::new(side * RAMP_STRIP_X, TRUCK_BED_HEIGHT - s * ramp.angle.sin(), -TRUCK_RAMP_LEN + s * ramp.angle.cos()));
        let touch = (1..=8)
            .map(|k| hinge_w(RAMP_STRIP_LEN * k as f32 / 8.0))
            .filter_map(|w| deck_height(&decks, w.xz()).map(|d| (w, d)))
            .find(|(w, d)| w.y - d < 0.06);
        match touch {
            Some((w, d)) if truck.speed > 1.0 => {
                let back = truck_tf.rotation * Vec3::new(0.0, 1.5, truck.speed * 0.45);
                // (près du bout du tremplin : il n'y en a plus un mètre devant)
                let ahead = w + truck_tf.rotation * Vec3::NEG_Z;
                let edge = deck_height(&decks, ahead.xz()).is_none();
                if ramp.sparks < 0.0 && edge {
                    spark_burst(&mut commands, &fx, w.with_y(d + 0.05), back, TRUCK_SPARKS.get() as usize, &mut seed);
                    ramp.sparks = 0.0;
                }
                ramp.sparks = ramp.sparks.min(1.0) + TRUCK_SPARKS.get() * dt * if edge { 4.0 } else { 0.8 };
                if ramp.sparks >= 1.0 {
                    let across = truck_tf.rotation * Vec3::X * ((rand01(&mut seed) - 0.5) * ramp_strip_w());
                    spark_burst(&mut commands, &fx, w.with_y(d + 0.05) + across, back, ramp.sparks as usize, &mut seed);
                    ramp.sparks = 0.0;
                }
            }
            // (négatif : la prochaine touche au bout fera une gerbe)
            _ => ramp.sparks = -1.0,
        }
        *tf = ramp_transform(ramp.side, ramp.angle);
        truck.ramp_angles[ramp.index] = ramp.angle;
    }
}
