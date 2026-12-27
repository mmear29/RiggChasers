//! Événement « Essence » : une vieille borne sort du sol une dizaine de mètres
//! devant le camion, un peu sur le côté. Il freine, s'arrête pile à côté, fait
//! le plein en tremblotant, puis repart pendant qu'elle rentre sous terre.
//!
//! L'arrêt (place le long du circuit, et côté) est choisi par l'hôte ; tout le
//! reste s'en déduit chez chacun.

use crate::content::voxels::{tube, voxels_mesh, VoxelShape};
use crate::*;

/// Bouchon du réservoir, entre les roues du plateau et celles de la cabine
/// (distance depuis le bout des rampes)
const TANK: f32 = 9.1;
/// Écart entre l'axe du camion et la borne
const ASIDE: f32 = 3.0;
const PUMP_TOP: f32 = 2.45;
const HALF: f32 = 0.5;
const VOXEL: f32 = 0.05;

/// Où est la borne quand le camion s'arrête en `stop`, à droite (1) ou à
/// gauche (-1), et le cap du camion à cet endroit
fn pump_spot(stop: f32, side: f32) -> (Vec2, f32) {
    let (anchor, yaw, fwd, _) = truck_pose(stop);
    (anchor + fwd * TANK + Vec2::new(-fwd.y, fwd.x) * (side * ASIDE), yaw)
}

/// Longueur (m) que le camion parcourt jusqu'à l'arrêt
pub(crate) fn pump_way() -> f32 {
    PUMP_AHEAD.get() + TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN - TANK
}

/// Choisit l'arrêt : du côté où il y a de la place
pub(crate) fn choose_stop(angle: f32, ground: &Ground) -> (f32, f32) {
    let lay = layout();
    let stop = normalize_angle(angle + pump_way() / lay.truck_r);
    let free = |side: f32| {
        let p = pump_spot(stop, side).0;
        lay.edge_distance(p) < -HALF && !ground.obstacles.iter().skip(1).any(|o| o.top_at(p.x, p.y).is_some())
    };
    (stop, if !free(1.0) && free(-1.0) { -1.0 } else { 1.0 })
}

impl TruckEvent {
    /// Part de la borne sortie du sol (0 à 1)
    pub(crate) fn pump_out(&self) -> f32 {
        let rise = PUMP_RISE_TIME.get().max(0.05);
        let t = (self.age.min(self.time_left) / rise).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// Le camion doit s'arrêter, ou reste arrêté, à la borne
    pub(crate) fn pump_stop(&self) -> Option<f32> {
        self.pump.filter(|_| self.active == Some(TruckEventKind::Essence) && self.time_left > PUMP_RISE_TIME.get()).map(|p| p.0)
    }

    /// Le plein est en cours
    pub(crate) fn filling(&self) -> bool {
        self.parked && self.pump_stop().is_some()
    }
}

fn pump_shape() -> VoxelShape {
    const RED: Vec3 = Vec3::new(0.42, 0.022, 0.018);
    const CREAM: Vec3 = Vec3::new(0.70, 0.60, 0.42);
    const STEEL: Vec3 = Vec3::new(0.33, 0.34, 0.36);
    const DARK: Vec3 = Vec3::new(0.018, 0.018, 0.02);
    const STONE: Vec3 = Vec3::new(0.24, 0.23, 0.21);
    const WHITE: Vec3 = Vec3::new(0.85, 0.85, 0.80);
    let mut c = VoxelShape::default();
    let hash = |p: IVec3| ((p.x * 73 + p.y * 151 + p.z * 283).rem_euclid(17)) as f32 / 17.0;
    // (x : vers le camion)
    let mut fill = |lo: [i32; 3], hi: [i32; 3], color: Vec3, dirt: f32| {
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    let p = IVec3::new(x, y, z);
                    let low = (1.0 - y as f32 / 16.0).max(0.0) * dirt;
                    let color = color.lerp(Vec3::new(0.10, 0.06, 0.035), low * (0.4 + 0.6 * hash(p)));
                    c.insert(p, (color * (0.92 + 0.14 * hash(p * 3))).to_array());
                }
            }
        }
    };
    fill([-9, 0, -9], [9, 2, 9], STONE, 0.5);
    fill([-6, 3, -7], [6, 5, 7], STEEL, 0.8);
    fill([-6, 6, -7], [6, 21, 7], RED, 0.8);
    fill([-7, 22, -8], [7, 22, 8], STEEL, 0.0);
    fill([-6, 23, -7], [6, 35, 7], RED, 0.0);
    fill([-7, 36, -8], [7, 37, 8], CREAM, 0.0);
    // panneau crème et ses vis, devant et derrière
    for x in [-6, 6] {
        fill([x, 9, -5], [x, 19, 5], CREAM, 0.3);
        // cadran : litres et prix, chiffres noirs
        fill([x, 25, -5], [x, 33, 5], DARK, 0.0);
        fill([x, 30, -4], [x, 32, 4], WHITE, 0.0);
        fill([x, 26, -4], [x, 28, 4], WHITE, 0.0);
        for z in [-3, -1, 1, 3] {
            fill([x, 30, z], [x, 31, z], DARK, 0.0);
            fill([x, 27, z], [x, 28, z], DARK, 0.0);
        }
        // une goutte rouge sur le panneau
        for (y, w) in [(11, 1), (12, 2), (13, 2), (14, 1), (15, 1), (16, 0), (17, 0)] {
            fill([x, y, -w], [x, y, w], RED, 0.0);
        }
    }
    // support du pistolet sur le côté, et pied du globe
    fill([-1, 20, 8], [2, 25, 9], STEEL, 0.0);
    fill([-2, 38, -2], [2, 38, 2], STEEL, 0.0);
    c
}

/// Le globe lumineux du dessus
fn globe_shape() -> VoxelShape {
    let mut c = VoxelShape::default();
    for x in -5..=5_i32 {
        for y in -5..=5_i32 {
            for z in -5..=5_i32 {
                let r = ((x * x + y * y + z * z) as f32).sqrt();
                if r < 5.4 && r > 3.6 {
                    let band = y.abs() <= 1;
                    c.insert(IVec3::new(x, y, z), if band { [0.9, 0.05, 0.03] } else { [1.0, 0.86, 0.55] });
                }
            }
        }
    }
    c
}

/// Le tuyau, branché sur le réservoir du camion
fn hose_shape() -> VoxelShape {
    let mut c = VoxelShape::default();
    let end = Vec3::new(ASIDE - TRUCK_HALF_WIDTH + 0.12, 0.72, 0.0);
    let from = Vec3::new(0.3, 1.18, 0.0);
    let path: Vec<Vec3> = (0..=12)
        .map(|k| {
            let t = k as f32 / 12.0;
            from.lerp(end, t) - Vec3::Y * (0.55 * (1.0 - (2.0 * t - 1.0).powi(2)))
        })
        .collect();
    const SIZE: f32 = VOXEL * 0.8;
    tube(&mut c, SIZE, &path, 0.06, 0.0, |_, _| Some([0.012, 0.012, 0.014]));
    // pistolet
    tube(&mut c, SIZE, &[end - Vec3::X * 0.28, end], 0.085, 0.0, |_, _| Some([0.45, 0.46, 0.48]));
    c
}

/// La borne de l'événement en cours
#[derive(Component)]
pub(crate) struct Pump {
    at: Vec3,
    dust: f32,
}

#[derive(Component)]
pub(crate) struct PumpHose;

#[derive(Component)]
pub(crate) struct PumpVoice;

pub(crate) fn spawn_pump(commands: &mut Commands, (stop, side): (f32, f32), ground: &Ground, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) {
    let (p, yaw) = pump_spot(stop, side);
    let at = Vec3::new(p.x, ground.bare_height(p.x, p.y), p.y);
    let paint = materials.add(StandardMaterial { base_color: Color::WHITE, metallic: 0.1, perceptual_roughness: 0.5, ..default() });
    let glow = materials.add(StandardMaterial { base_color: Color::WHITE, unlit: true, ..default() });
    // (le devant, +x, regarde le camion)
    let turn = Quat::from_rotation_y(yaw + if side > 0.0 { PI } else { 0.0 });
    commands
        .spawn((
            Mesh3d(meshes.add(voxels_mesh(&pump_shape(), VOXEL))),
            MeshMaterial3d(paint.clone()),
            Transform::from_translation(at - Vec3::Y * PUMP_TOP).with_rotation(turn),
            Pump { at, dust: 0.0 },
            TruckEventThing,
        ))
        .with_children(|p| {
            p.spawn((Mesh3d(meshes.add(voxels_mesh(&globe_shape(), VOXEL))), MeshMaterial3d(glow), Transform::from_xyz(0.0, 2.17, 0.0)));
            p.spawn((Mesh3d(meshes.add(voxels_mesh(&hose_shape(), VOXEL * 0.8))), MeshMaterial3d(paint), Transform::default(), Visibility::Hidden, PumpHose));
        });
}

/// Monte et rentre la borne ; tuyau, poussière, bruit du plein et collision
#[allow(clippy::too_many_arguments)]
pub(crate) fn update_pump(
    time: Res<Time>,
    mut commands: Commands,
    ev: Res<TruckEvent>,
    sounds: Res<TruckSounds>,
    (settings, listener): (Res<Settings>, Res<Listener>),
    mut ground: ResMut<Ground>,
    mut pumps: Query<(Entity, &mut Pump, &mut Transform)>,
    mut hoses: Query<&mut Visibility, With<PumpHose>>,
    voices: Query<Entity, With<PumpVoice>>,
    mut smoke: SmokeMaker,
    (mut seed, mut moving): (Local<u32>, Local<bool>),
) {
    if ground.obstacles.iter().any(|o| o.passing) {
        ground.obstacles.retain(|o| !o.passing);
    }
    let Ok((entity, mut pump, mut tf)) = pumps.get_single_mut() else {
        *moving = false;
        return;
    };
    // (sphère : le repère à plat suit la voiture, la borne garde sa place)
    if let (true, Some((stop, side))) = (layout().open, ev.pump) {
        let (p, yaw) = pump_spot(stop, side);
        pump.at = Vec3::new(p.x, pump.at.y, p.y);
        tf.rotation = Quat::from_rotation_y(yaw + if side > 0.0 { PI } else { 0.0 });
    }
    let out = ev.pump_out();
    tf.translation = pump.at - Vec3::Y * ((1.0 - out) * PUMP_TOP);
    let moves = out < 0.999;
    if moves && !*moving {
        // (monte, puis rentre : le même grincement)
        play_at(&mut commands, &sounds.pump_rise, TRUCK_EVENT_VOLUME.get() * settings.sfx_gain() * listener.gain_at(pump.at), 1.0);
    }
    *moving = moves;
    // de la poussière au pied pendant qu'elle bouge
    pump.dust -= time.delta_secs();
    if moves && pump.dust <= 0.0 {
        pump.dust = 0.14;
        let turn = rand01(&mut seed) * TAU;
        let out = Vec3::new(turn.cos(), 0.0, turn.sin());
        smoke.puff(SmokeKind::Tire, pump.at + out * 0.6 + Vec3::Y * 0.1, out * 1.4 + Vec3::Y * 0.3, 0.5);
    }
    let filling = ev.filling();
    for mut vis in &mut hoses {
        vis.set_if_neq(if filling { Visibility::Inherited } else { Visibility::Hidden });
    }
    match voices.get_single() {
        Err(_) if filling => {
            let v = commands
                .spawn((
                    AudioPlayer::new(sounds.pump_fill.clone()),
                    PlaybackSettings::LOOP.with_volume(Volume::new(0.0)),
                    LoopVoice { base: PUMP_VOLUME.get() },
                    Transform::default(),
                    PumpVoice,
                ))
                .id();
            commands.entity(entity).add_child(v);
        }
        Ok(v) if !filling => commands.entity(v).despawn_recursive(),
        _ => {}
    }
    // ce que les voitures cognent (toujours en dernier dans la liste)
    let h = PUMP_TOP * out;
    if h > 0.05 {
        let yaw = tf.rotation.to_euler(EulerRot::YXZ).0;
        let fwd = Vec2::new(-yaw.sin(), -yaw.cos());
        ground.obstacles.push(Obstacle {
            anchor: pump.at.xz() - fwd * HALF,
            yaw,
            half_width: HALF,
            angular_velocity: 0.0,
            lin_vel: Vec2::ZERO,
            pivot: pump.at.xz(),
            base_y: pump.at.y,
            slope: 0.0,
            base_vy: 0.0,
            slope_rate: 0.0,
            segments: vec![ObstacleSegment { u_start: 0.0, u_end: HALF * 2.0, v_min: -HALF, v_max: HALF, h_start: h, h_end: h, thickness: h + 0.4, solid: true, inside: false }],
            carrier: false,
            passing: true,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_borne_monte_puis_rentre() {
        let total = PUMP_FILL_TIME.get() + PUMP_RISE_TIME.get();
        let mut ev = TruckEvent::default();
        (ev.active, ev.pump, ev.time_left) = (Some(TruckEventKind::Essence), Some((1.0, 1.0)), total);
        assert_eq!(ev.pump_out(), 0.0);
        ev.age = PUMP_RISE_TIME.get();
        assert!(ev.pump_out() > 0.999 && ev.pump_stop() == Some(1.0) && !ev.filling());
        ev.parked = true;
        ev.time_left = PUMP_RISE_TIME.get() * 0.5;
        assert!(ev.pump_stop().is_none() && !ev.filling() && (0.4..0.6).contains(&ev.pump_out()));
    }

    #[test]
    fn le_modele_tient_dans_sa_boite() {
        for at in pump_shape().keys() {
            let p = at.as_vec3() * VOXEL;
            assert!(p.x.abs() <= HALF && p.z.abs() <= HALF && p.y < PUMP_TOP, "{p}");
        }
    }
}
