//! Les deux cheminées chromées du camion, contre l'arrière de la cabine :
//! coude en bas, long tube dans son manchon percé de trous ronds, et bouche
//! recourbée vers l'arrière. Fabriquées en voxels par le code ; ce qui en
//! sort est dans fx/smoke.rs.

use crate::content::voxels::{tube, voxels_mesh, VoxelShape};
use crate::*;

/// Place du tube : écart au milieu du camion, distance depuis l'arrière. La
/// cabine laisse 30 cm de chaque côté dans sa boîte de collision : il y tient.
const STACK_X: f32 = 1.35;
const STACK_U: f32 = TRUCK_RAMP_LEN + TRUCK_BED_LEN + 0.36;
const STACK_R: f32 = 0.14;
const VOXEL: f32 = 0.04;

/// Bout des deux cheminées (repère du camion)
pub(crate) fn stack_tips() -> [Vec3; 2] {
    [-1.0_f32, 1.0].map(|s| Vec3::new(s * STACK_X, TRUCK_STACK_TOP.get(), -STACK_U + 0.34))
}

/// Ce que les voitures cognent au-dessus de la cabine : les deux tubes
pub(crate) fn stack_segments() -> [ObstacleSegment; 2] {
    let top = TRUCK_STACK_TOP.get() - 0.05;
    [-1.0_f32, 1.0].map(|s| ObstacleSegment {
        u_start: STACK_U - STACK_R,
        u_end: STACK_U + STACK_R,
        v_min: s * STACK_X - STACK_R,
        v_max: s * STACK_X + STACK_R,
        h_start: top,
        h_end: top,
        thickness: top - TRUCK_CAB_HEIGHT + 0.1,
        solid: true,
        inside: false,
    })
}

/// Une cheminée, posée à l'origine (`side` : -1 gauche, 1 droite)
fn stack_shape(side: f32) -> VoxelShape {
    const CHROME: [f32; 3] = [0.62, 0.64, 0.68];
    const BRIGHT: [f32; 3] = [0.88, 0.90, 0.93];
    const STEEL: [f32; 3] = [0.30, 0.31, 0.34];
    let mut c = VoxelShape::default();
    let top = TRUCK_STACK_TOP.get();
    let (foot, sleeve, end) = (0.78, 1.02, top - 0.42);
    // coude du bas : sort de la cabine, puis monte
    let elbow: Vec<Vec3> = (0..=6)
        .map(|k| {
            let a = k as f32 / 6.0 * FRAC_PI_2;
            Vec3::new(-side * 0.17 * (1.0 - a.sin()), foot - 0.17 * (a.cos() - 1.0) - 0.17, 0.0)
        })
        .chain([Vec3::new(0.0, sleeve + 0.1, 0.0)])
        .collect();
    tube(&mut c, VOXEL, &elbow, 0.10, 0.06, |_, _| Some(STEEL));
    // manchon percé : rangées de trous ronds en quinconce
    tube(&mut c, VOXEL, &[Vec3::Y * sleeve, Vec3::Y * end], STACK_R, 0.085, |l, a| {
        let long = end - sleeve;
        if l < 0.07 || l > long - 0.07 || (l - long * 0.5).abs() < 0.05 {
            return Some(BRIGHT); // colliers
        }
        let row = (l / 0.16).floor();
        let around = (a / TAU * 6.0 + row * 0.5).rem_euclid(1.0) - 0.5;
        let (dx, dy) = (around * TAU / 6.0 * STACK_R, (l / 0.16).fract() * 0.16 - 0.08);
        (dx.hypot(dy) > 0.046).then_some(CHROME)
    });
    // bouche recourbée vers l'arrière, polie
    let bend: Vec<Vec3> = [Vec3::Y * (end - 0.08)]
        .into_iter()
        .chain((0..=6).map(|k| {
            let a = k as f32 / 6.0 * 1.15;
            Vec3::new(0.0, end + 0.10 + 0.30 * a.sin(), 0.30 * (1.0 - a.cos()))
        }))
        .chain([Vec3::new(0.0, top + 0.02, 0.36)])
        .collect();
    tube(&mut c, VOXEL, &bend, 0.105, 0.07, |_, _| Some(BRIGHT));
    c
}

pub(crate) fn spawn_stacks(p: &mut ChildBuilder, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) {
    let mat = materials.add(StandardMaterial { base_color: Color::WHITE, metallic: 0.35, perceptual_roughness: 0.28, reflectance: 0.8, ..default() });
    for side in [-1.0_f32, 1.0] {
        p.spawn((
            Mesh3d(meshes.add(voxels_mesh(&stack_shape(side), VOXEL))),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(side * STACK_X, 0.0, -STACK_U),
        ));
    }
}
