//! Événement spécial « ×2 » : la lame de chasse-neige boulonnée devant la
//! cabine. Modèle en voxels fait par le code : deux panneaux d'acier creusés,
//! en pointe, rouillés, avec une rangée de dents en bas. Elle s'abaisse au
//! début de l'événement, puis suit le relief devant le camion.
//!
//! Une voiture prise franchement par la lame décolle, passe au-dessus du
//! camion, aspirée vers l'arrière, et retombe derrière. Chaque PC s'occupe de
//! ses propres voitures.

use crate::content::voxels::{voxels_mesh, VoxelShape};
use crate::*;

/// Avant de la cabine (distance depuis le bout des rampes)
const FRONT: f32 = TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN;
/// Demi-largeur et hauteur de la lame (m)
pub(crate) const PLOUGH_HALF: f32 = 1.95;
const HEIGHT: f32 = 1.15;
/// Écart entre la cabine et la pointe de la lame
const REACH: f32 = 1.35;
/// Place de la pointe : le panneau de gauche est plus étroit, comme sur la photo
const NOSE: f32 = -0.45;
const VOXEL: f32 = 0.05;
/// Temps (s) pour s'abaisser
const LOWERING: f32 = 0.7;

/// Avancée (m, depuis la cabine) de l'acier à cet endroit de la lame
fn steel_at(x: f32, y: f32) -> f32 {
    let back = if x < NOSE { (NOSE - x) * 0.34 } else { (x - NOSE) * 0.17 };
    let t = (y / HEIGHT).clamp(0.0, 1.0);
    // creuse : le bas et le haut avancent, le milieu est en retrait
    let hollow = 0.30 * (1.0 - (1.9 * t - 0.95).powi(2));
    REACH - 0.02 - back - hollow
}

/// Hasard fixe (0 à 1) d'une case
fn grain(a: i32, b: i32, n: u32) -> f32 {
    let mut x = (a as u32).wrapping_mul(0x9E37_79B9) ^ (b as u32).wrapping_mul(0x85EB_CA6B) ^ n.wrapping_mul(0xC2B2_AE35);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 13;
    (x & 0xFFFF) as f32 / 65535.0
}

/// Taches douces : hasard par carrés de `size` cases, fondu entre eux
fn stain(i: i32, j: i32, size: f32, n: u32) -> f32 {
    let (x, y) = (i as f32 / size, j as f32 / size);
    let (a, b) = (x.floor(), y.floor());
    let (u, v) = (x - a, y - b);
    let g = |p: f32, q: f32| grain((a + p) as i32, (b + q) as i32, n);
    let top = g(0.0, 0.0) * (1.0 - u) + g(1.0, 0.0) * u;
    let low = g(0.0, 1.0) * (1.0 - u) + g(1.0, 1.0) * u;
    top * (1.0 - v) + low * v
}

fn plough_shape() -> VoxelShape {
    const GREEN: Vec3 = Vec3::new(0.115, 0.135, 0.105);
    const RUST: Vec3 = Vec3::new(0.20, 0.055, 0.028);
    const DARK: Vec3 = Vec3::new(0.045, 0.043, 0.042);
    const BARE: Vec3 = Vec3::new(0.27, 0.27, 0.28);
    let mut c = VoxelShape::default();
    let cell = |x: f32, y: f32, ahead: f32| IVec3::new((x / VOXEL).round() as i32, (y / VOXEL).round() as i32, (-ahead / VOXEL).round() as i32);
    let (ni, nj) = ((PLOUGH_HALF / VOXEL) as i32, (HEIGHT / VOXEL) as i32);
    let nose = (NOSE / VOXEL).round() as i32;
    for i in -ni..=ni {
        for j in 0..=nj {
            let (x, y) = (i as f32 * VOXEL, j as f32 * VOXEL);
            let ahead = steel_at(x, y);
            // rouille par grandes taches, surtout en bas ; coulures verticales
            let rust = stain(i, j, 9.0, 1) * 0.7 + stain(i * 3, j, 14.0, 2) * 0.35 + 0.22 * (1.0 - y / HEIGHT) - 0.02;
            let mut color = GREEN.lerp(RUST, ((rust - 0.42) * 3.0).clamp(0.0, 1.0));
            // rayures : l'acier à nu
            if stain(i, j * 7, 6.0, 3) > 0.80 {
                color = color.lerp(BARE, 0.5);
            }
            // cadre : bord du haut, côtés, et la jointure des deux panneaux
            let frame = j >= nj - 1 || i.abs() >= ni - 1 || (i - nose).abs() <= 1;
            if frame {
                color = color.lerp(DARK, 0.6);
            }
            color *= 0.86 + 0.28 * grain(i, j, 4);
            // (l'acier a deux cases d'épaisseur, le cadre dépasse d'une)
            for k in if frame { -1..=2 } else { 0..=1 } {
                c.insert(cell(x, y, ahead - k as f32 * VOXEL), color.to_array());
            }
        }
        // dents : plaques d'usure boulonnées, séparées par une fente
        let tooth = (i + ni).rem_euclid(8);
        if tooth != 0 {
            for j in -1..=4 {
                let y = j as f32 * VOXEL;
                let worn = 0.8 + 0.4 * grain((i + ni) / 8, j, 5);
                let bolt = j == 3 && (tooth == 2 || tooth == 6);
                let color = if bolt { DARK } else if j <= 0 { BARE } else { BARE.lerp(RUST, 0.45) };
                for k in [-1, -2] {
                    c.insert(cell(i as f32 * VOXEL, y, steel_at(i as f32 * VOXEL, y.max(0.0)) - k as f32 * VOXEL), (color * worn).to_array());
                }
            }
        }
    }
    // nervures au dos, et les bras qui la tiennent au châssis
    let mut fill = |lo: Vec3, hi: Vec3, color: Vec3| {
        let (a, b) = ((lo / VOXEL).round().as_ivec3(), (hi / VOXEL).round().as_ivec3());
        for x in a.x..=b.x {
            for y in a.y..=b.y {
                for z in a.z..=b.z {
                    let shade = 0.85 + 0.3 * grain(x * 31 + z, y, 6);
                    c.entry(IVec3::new(x, y, z)).or_insert((color * shade).to_array());
                }
            }
        }
    };
    for s in [-1.0_f32, 1.0] {
        let x = s * 0.85;
        let end = steel_at(x, 0.45);
        // (x, y, z = -avancée) : bras du bas, vérin du haut
        fill(Vec3::new(x - 0.09, 0.3, -end), Vec3::new(x + 0.09, 0.5, 0.15), DARK);
        fill(Vec3::new(x - 0.05, 0.72, -steel_at(x, 0.77)), Vec3::new(x + 0.05, 0.82, 0.12), BARE);
        fill(Vec3::new(x - 0.12, 0.66, -0.12), Vec3::new(x + 0.12, 0.88, 0.12), DARK);
        for r in [1.55_f32, 0.35] {
            let x = s * r;
            fill(Vec3::new(x - 0.04, 0.1, -steel_at(x, 0.6)), Vec3::new(x + 0.04, HEIGHT - 0.1, -steel_at(x, 0.6) + 0.16), DARK);
        }
    }
    // traverse derrière la lame
    fill(Vec3::new(-1.0, 0.32, -0.42), Vec3::new(1.0, 0.48, -0.30), DARK);
    c
}

/// La lame, rangée sous le camion
#[derive(Component)]
pub(crate) struct Plough;

pub(crate) fn spawn_plough(commands: &mut Commands, truck: Entity, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) {
    let mat = materials.add(StandardMaterial { base_color: Color::WHITE, metallic: 0.3, perceptual_roughness: 0.55, ..default() });
    let e = commands
        .spawn((Mesh3d(meshes.add(voxels_mesh(&plough_shape(), VOXEL))), MeshMaterial3d(mat), Transform::from_xyz(0.0, 2.0, -FRONT), Plough, TruckEventThing))
        .id();
    commands.entity(truck).add_child(e);
}

/// Hauteur de la lame au-dessus de la ligne du camion : juste au-dessus du
/// relief devant lui, plus la descente du début (`age` de l'événement)
pub(crate) fn plough_height(old: Option<f32>, truck: &Truck, obs: &Obstacle, ground: &Ground, age: f32, dt: f32) -> f32 {
    let mut need = f32::MIN;
    for u in [FRONT + 0.6, FRONT + 1.0, FRONT + REACH] {
        for v in [-PLOUGH_HALF, -0.9, 0.0, 0.9, PLOUGH_HALF] {
            let p = obs.anchor + obs.forward() * u + obs.right() * v;
            need = need.max(ground.fixed_height(p.x, p.y) - truck.base_y - truck.slope * u);
        }
    }
    let raised = (1.0 - age / LOWERING).clamp(0.0, 1.0);
    let goal = (need + 0.12).clamp(-0.15, 1.3) + raised * raised * 1.4;
    let old = old.unwrap_or(goal);
    // (monte vite, redescend doucement)
    old + (goal - old) * (1.0 - (-dt * if goal > old { 30.0 } else { 9.0 }).exp())
}

/// Ce que les voitures cognent : la pointe, et les deux côtés en retrait
pub(crate) fn plough_segments(lift: f32) -> [ObstacleSegment; 3] {
    let top = lift + HEIGHT;
    [(-PLOUGH_HALF, -1.2, 0.17), (-1.2, 0.8, 0.0), (0.8, PLOUGH_HALF, 0.13)].map(|(v_min, v_max, back)| ObstacleSegment {
        u_start: FRONT,
        u_end: FRONT + REACH - back,
        v_min,
        v_max,
        h_start: top,
        h_end: top,
        thickness: HEIGHT - 0.02,
        solid: true,
        inside: false,
    })
}

pub(crate) fn pose_plough(trucks: Query<&Truck>, mut ploughs: Query<&mut Transform, With<Plough>>) {
    let Some(h) = trucks.get_single().ok().and_then(|t| t.plough) else { return };
    for mut tf in &mut ploughs {
        tf.translation.y = h;
    }
}

/// Une voiture en l'air à cause de la lame : depuis combien de temps, et si
/// elle est déjà aspirée vers l'arrière
#[derive(Default)]
pub(crate) struct Swept {
    age: f32,
    pulled: bool,
}

/// La lame percute, envoie en l'air et aspire vers l'arrière
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn plough_cars(
    time: Res<Time>,
    mut commands: Commands,
    ground: Res<Ground>,
    trucks: Query<&Truck>,
    (sounds, settings, listener): (Res<TruckSounds>, Res<Settings>, Res<Listener>),
    mut swept: Local<HashMap<Entity, Swept>>,
    mut cars: Query<(Entity, &Transform, &mut VehicleBody, &CarModel, &DrivenCar, &mut Health, &mut Lives, &mut ActiveEffects, &mut CarAudioState)>,
    mut impacts: EventWriter<VehicleImpact>,
) {
    let dt = time.delta_secs().min(0.05);
    let (Ok(truck), Some(obs)) = (trucks.get_single(), ground.obstacles.first()) else { return };
    if dt <= 0.0 {
        return;
    }
    let (fwd, right) = (obs.forward(), obs.right());
    for (e, tf, mut body, model, car, mut health, mut lives, mut effects, mut snd) in &mut cars {
        let p = tf.translation;
        let (u, v) = obs.local(p.x, p.z);
        // hauteur au-dessus du camion
        let above = p.y - obs.base_y - obs.slope * u;
        let push = obs.velocity_at(p.x, p.z);
        if let Some(s) = swept.get_mut(&e) {
            s.age += dt;
            if car.out || s.age > 2.5 || (s.pulled && u < -2.0) {
                // lâchée derrière : elle garde un peu de l'élan du camion
                let keep = push * 0.3;
                body.vel = Vec3::new(keep.x, 2.0, keep.y);
                swept.remove(&e);
                continue;
            }
            let high = PLOUGH_HEIGHT.get();
            s.pulled |= above > high * 0.85;
            // d'abord droit en l'air devant la lame, puis par-dessus le camion
            let along = if s.pulled { -PLOUGH_PULL.get() } else { 1.5 };
            let xz = push + fwd * along - right * (v * 2.5);
            let up = if s.pulled { (high - above) * 5.0 } else { PLOUGH_LIFT.get() };
            body.vel = Vec3::new(xz.x, up + obs.base_vy, xz.y);
            body.launched = 0.4;
            // (seuls les PV de la lame comptent, pas ceux de la chute)
            health.hit_cooldown = health.hit_cooldown.max(1.0);
            effects.ram_cooldown = effects.ram_cooldown.max(0.5);
            continue;
        }
        let Some(lift) = truck.plough else { continue };
        if car.out || car.placed_as.is_none() || health.immune > 0.0 {
            continue;
        }
        // emprise de la voiture dans le repère du camion
        let (hw, bottom, _, front, rear) = car_dims(model.0).body;
        let corners = [(-hw, front), (hw, front), (-hw, rear), (hw, rear)].map(|(x, z)| {
            let q = tf.transform_point(Vec3::new(x, bottom, z));
            (obs.local(q.x, q.z), q.y)
        });
        let least = |f: fn(&((f32, f32), f32)) -> f32| corners.iter().map(f).fold(f32::MAX, f32::min);
        let (near, low) = (least(|c| c.0 .0), least(|c| c.1));
        let (left, far) = (least(|c| c.0 .1), -least(|c| -c.0 .1));
        let speed = (push - body.vel.xz()).dot(fwd);
        let nose = FRONT + REACH;
        let caught = u > nose - 0.2 && near < nose + speed.max(0.0) * dt * 1.5 + 0.1 && left < PLOUGH_HALF && far > -PLOUGH_HALF;
        let level = low < obs.base_y + obs.slope * u + lift + HEIGHT;
        if !caught || !level || speed < PLOUGH_HIT_SPEED.get() || v.abs() > PLOUGH_HALF + 0.5 {
            continue;
        }
        swept.insert(e, Swept::default());
        let hit = Vec3::new(p.x, p.y + 0.5, p.z) - Vec3::new(fwd.x, 0.0, fwd.y) * (u - nose).min(2.5);
        let axis = Vec3::new(fwd.x, 0.0, fwd.y);
        // en vrille, le nez par-dessus la queue
        let side = if v >= 0.0 { 1.0 } else { -1.0 };
        body.ang_vel = Vec3::new(right.x, 0.0, right.y) * PLOUGH_SPIN.get() + axis * (side * 1.2);
        health.hit_by(KILLER_TRUCK);
        if health.damage(PLOUGH_DAMAGE.get()) {
            knock_out(&mut lives, &mut effects);
        }
        health.hit_cooldown = health.hit_cooldown.max(1.0);
        snd.impact = snd.impact.max(BIG_IMPACT_SPEED.get());
        impacts.send(VehicleImpact { entity: e, position: hit, normal: axis, speed: BIG_IMPACT_SPEED.get() * 2.0, kind: ImpactKind::Truck });
        commands.spawn(ShockwaveRequest { pos: hit, axis });
        play_at(&mut commands, &sounds.crate_hit, TRUCK_EVENT_VOLUME.get() * 1.4 * settings.sfx_gain() * listener.gain_at(hit), 0.7);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_lame_tient_dans_ses_blocs() {
        // (rien ne dépasse de ce que les voitures cognent, à 10 cm près)
        let blocks = plough_segments(0.0);
        for at in plough_shape().keys() {
            let p = at.as_vec3() * VOXEL;
            let (u, v) = (FRONT - p.z, p.x);
            if u < FRONT {
                continue; // (bras, dans la cabine)
            }
            assert!(blocks.iter().any(|b| v >= b.v_min - 0.1 && v <= b.v_max + 0.1 && u <= b.u_end + 0.1), "{p}");
            assert!(p.y <= HEIGHT + 0.06 && p.y >= -0.1);
        }
    }
}
