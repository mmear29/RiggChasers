//! Le pot d'échappement, le même pour toutes les voitures : une pièce comme
//! les portes (`PartKind::Echappement`), qui pend et bat quand la voiture
//! s'abîme, tombe au choc arrière de trop, et revient avec les soins. Sa
//! place vient du fichier de la voiture (`exhaust`), sinon du gabarit.
//!
//! La fumée qui en sort est dans fx/smoke.rs ; ici, les flammes du booster
//! (l'objet ou la plaque au sol) : une des trois animations de
//! fx/volutes.rs, tirée au sort à chaque allumage.

use crate::content::voxels::{tube, voxels_mesh, VoxelShape};
use crate::*;

const VOXEL: f32 = 0.03;
/// Longueur du pot (m), presque tout sous la caisse
const LENGTH: f32 = 0.6;

/// Centre et demi-tailles de la pièce (repère de la voiture)
pub(crate) fn exhaust_box(e: &ExhaustDef) -> (Vec3, Vec3) {
    (Vec3::new(e.center, e.y, e.z - LENGTH * 0.5), Vec3::new(e.x + e.size, e.size, LENGTH * 0.5))
}

/// Le pot, centré sur sa pièce : une sortie chromée de chaque côté, un tuyau
/// d'acier devant, et le silencieux qui les relie ; `paint` : sa couleur du Garage
fn exhaust_shape(e: &ExhaustDef, paint: Option<Color>) -> VoxelShape {
    let paint = paint.map(|c| c.to_linear().to_f32_array_no_alpha());
    let chrome: [f32; 3] = paint.unwrap_or([0.80, 0.82, 0.86]);
    let steel: [f32; 3] = paint.map_or([0.20, 0.20, 0.22], |c| c.map(|v| v * 0.45));
    let mut c = VoxelShape::default();
    let (front, back) = (-LENGTH * 0.5, LENGTH * 0.5);
    let mut sides = vec![e.x];
    if e.x > 0.01 {
        sides.push(-e.x);
        let across = [Vec3::new(-e.x, 0.0, front + 0.1), Vec3::new(e.x, 0.0, front + 0.1)];
        tube(&mut c, VOXEL, &across, e.size * 0.8, e.size * 0.3, |_, _| Some(steel));
    }
    for x in sides {
        let at = |z: f32| Vec3::new(x, 0.0, z);
        tube(&mut c, VOXEL, &[at(front), at(back - 0.16)], e.size * 0.62, e.size * 0.3, |_, _| Some(steel));
        // la sortie : un collier, puis le tube large et poli
        tube(&mut c, VOXEL, &[at(back - 0.24), at(back)], e.size, e.size * 0.66, |l, _| Some(if (0.05..0.08).contains(&l) { steel } else { chrome }));
    }
    c
}

pub(crate) fn spawn_exhaust_part(p: &mut ChildBuilder, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, def: &CarDef, paint: Option<Color>) -> Entity {
    let e = def.exhaust();
    let (center, half) = exhaust_box(&e);
    let mat = materials.add(StandardMaterial { base_color: Color::WHITE, metallic: 0.35, perceptual_roughness: 0.3, reflectance: 0.8, ..default() });
    let mut part = p.spawn((CarPart { kind: PartKind::Echappement, half }, Transform::from_translation(center), Visibility::default()));
    part.with_children(|b| {
        b.spawn((Mesh3d(meshes.add(voxels_mesh(&exhaust_shape(&e, paint), VOXEL))), MeshMaterial3d(mat), Transform::default()));
    });
    if let Some(hinge) = PanelHinge::for_part(PartKind::Echappement, center, half) {
        part.insert(hinge);
    }
    part.id()
}

/// Une flamme au bout d'un pot
#[derive(Component)]
pub(crate) struct BoostFlame {
    car: Entity,
    /// Sortie du pot (repère de la voiture)
    tip: Vec3,
    /// 0 : éteinte, 1 : à fond
    heat: f32,
    phase: f32,
}

/// Une flamme vacille (aussi celle des roquettes)
pub(crate) fn flicker(t: f32) -> f32 {
    0.93 + 0.07 * (t * 31.0).sin() * (t * 47.0).cos()
}

/// Allume, suit et éteint les flammes des voitures sous booster
#[allow(clippy::type_complexity)]
pub(crate) fn boost_flames(
    time: Res<Time>,
    mut commands: Commands,
    cars: Query<(Entity, &Transform, &CarModel, &CarStatus, Option<&ActiveEffects>, Option<&RemoteMotion>), (With<CarDamage>, Without<BoostFlame>)>,
    mut flames: Query<(Entity, &mut BoostFlame, &mut Volute, &mut Transform, &mut PointLight)>,
    mut lit: Local<HashSet<Entity>>,
    mut seed: Local<u32>,
) {
    let dt = time.delta_secs().min(0.05);
    let burning = |e: Entity| {
        cars.get(e).is_ok_and(|(_, _, _, status, fx, remote)| {
            let on = fx.map_or(remote.is_some_and(|m| m.boosting), |f| f.on_pad || f.boost.is_some());
            on && status.0 != STATUS_DEAD && status.0 != STATUS_OUT
        })
    };
    for (e, mut f, mut v, mut tf, mut light) in &mut flames {
        let on = burning(f.car);
        // s'allume d'un coup, s'éteint en se rétractant
        f.heat = if on { (f.heat + dt / 0.07).min(1.0) } else { f.heat - dt / ECHAP_FLAME_FADE.get().max(0.02) };
        let Some((_, car, ..)) = cars.get(f.car).ok().filter(|_| f.heat > 0.0) else {
            commands.entity(e).despawn();
            continue;
        };
        let k = f.heat * flicker(time.elapsed_secs() + f.phase);
        let tilt = ECHAP_FLAME_TILT.get().to_radians();
        v.pos = car.transform_point(f.tip);
        v.axis = car.rotation * Vec3::new(0.0, tilt.sin(), tilt.cos());
        let size = ECHAP_FLAME_SIZE.get() * (0.35 + 0.65 * k);
        v.size = (size, size);
        v.opacity = (f.heat * 2.0).min(1.0);
        tf.translation = v.pos + v.axis * size * 0.3;
        light.intensity = ECHAP_FLAME_LIGHT.get() * 1.0e6 * k * k;
    }
    let mut now = HashSet::new();
    for (e, _, model, ..) in &cars {
        if !burning(e) {
            continue;
        }
        now.insert(e);
        if lit.contains(&e) || flames.iter().any(|(_, f, ..)| f.car == e) {
            continue;
        }
        *seed ^= time.elapsed().subsec_micros();
        let kind = (rand01(&mut seed) * JETS as f32) as u8 % JETS;
        for tip in car_def(model.0).exhaust().tips() {
            let phase = rand01(&mut seed);
            commands.spawn((
                BoostFlame { car: e, tip, heat: 0.01, phase },
                Volute::jet(kind, phase),
                Transform::default(),
                PointLight { color: Color::srgb(1.0, 0.55, 0.2), intensity: 0.0, range: 9.0, shadows_enabled: false, ..default() },
            ));
        }
    }
    *lit = now;
}
