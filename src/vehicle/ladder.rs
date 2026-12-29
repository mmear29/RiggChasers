//! Échelle coulissante (camion de pompiers) : repliée sur le toit pendant
//! toute la course, elle ne sort qu'au Garage et pour la danse de victoire
//! (sortie, elle n'a pas de collision : elle traverserait les murs).
//! Dimensions : champ `ladder` du fichier de la voiture.

use crate::content::voxels::{voxels_mesh, VoxelShape};
use crate::*;

/// À quel point l'échelle est sortie (0 à 1). Composant des voitures
/// d'exposition ; absent en course : elle reste repliée
#[derive(Component, Default)]
pub(crate) struct LadderOut(pub(crate) f32);

/// Le grand tronçon, qui se lève autour de sa tourelle
#[derive(Component)]
pub(crate) struct Ladder {
    angle: f32,
}

/// Le petit tronçon, qui glisse dans le grand
#[derive(Component)]
pub(crate) struct LadderTip {
    reach: f32,
}

pub(crate) fn spawn_ladder(p: &mut ChildBuilder, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, def: &CarDef) {
    let Some(l) = def.ladder else { return };
    let (big, tip) = ladder_cells(&l);
    // (les cases sont posées comme celles de la voiture : bords sur la grille)
    let mut mesh = |cells: &VoxelShape| Mesh3d(meshes.add(voxels_mesh(cells, VOXEL_SIZE).translated_by(Vec3::splat(VOXEL_SIZE * 0.5))));
    let metal = MeshMaterial3d(materials.add(StandardMaterial { metallic: 0.9, perceptual_roughness: 0.25, ..default() }));
    p.spawn((mesh(&big), metal.clone(), Transform::from_xyz(0.0, l.y, l.z), Ladder { angle: l.angle.to_radians() })).with_children(|b| {
        b.spawn((mesh(&tip), metal, Transform::default(), LadderTip { reach: l.reach }));
    });
}

/// Les deux tronçons, vers l'avant depuis l'axe (l'origine)
fn ladder_cells(l: &LadderDef) -> (VoxelShape, VoxelShape) {
    let cells = |m: f32| (m / VOXEL_SIZE).round() as i32;
    let (alu, chrome) = ([0.36, 0.38, 0.41], [0.62, 0.65, 0.70]);
    let (mut big, mut tip) = (VoxelShape::new(), VoxelShape::new());
    for x in 0..3 {
        for x in [x, -1 - x] {
            let rail = x == 2 || x == -3;
            for z in -cells(l.length)..0 {
                if rail {
                    big.insert(IVec3::new(x, 0, z), alu);
                    big.insert(IVec3::new(x, 1, z), alu);
                } else if z.rem_euclid(2) == 1 {
                    big.insert(IVec3::new(x, 0, z), alu);
                }
            }
            for z in -cells(l.tip)..-1 {
                if !rail && (x == 1 || x == -2 || z.rem_euclid(2) == 1) {
                    tip.insert(IVec3::new(x, 1, z), chrome);
                }
            }
        }
    }
    (big, tip)
}

/// Elle se lève d'abord, puis coulisse (angle et glissement, de 0 à 1)
fn unfold(out: f32) -> (f32, f32) {
    let smooth = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    (smooth(out / 0.6), smooth((out - 0.4) / 0.6))
}

pub(crate) fn move_ladders(cars: Query<&LadderOut>, mut ladders: Query<(&Ladder, &Parent, &mut Transform)>, mut tips: Query<(&LadderTip, &Parent, &mut Transform), Without<Ladder>>) {
    let out = |car: Entity| cars.get(car).map_or(0.0, |l| l.0);
    let mut slide = Vec::new();
    for (tip, big, mut tf) in &mut tips {
        let Ok((_, car, _)) = ladders.get(big.get()) else { continue };
        slide.push((big.get(), out(car.get())));
        let at = Vec3::NEG_Z * (tip.reach * unfold(out(car.get())).1);
        if tf.translation != at {
            tf.translation = at;
        }
    }
    for (e, out) in slide {
        let Ok((ladder, _, mut tf)) = ladders.get_mut(e) else { continue };
        let turn = Quat::from_rotation_x(ladder.angle * unfold(out).0);
        if tf.rotation != turn {
            tf.rotation = turn;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Repliée, l'échelle tient dans le gabarit de la voiture : elle ne
    /// traverse donc rien en course. Sortie, elle est bien plus haute.
    #[test]
    fn a_folded_ladder_stays_inside_the_car() {
        let list = load_cars().0;
        let cars: Vec<_> = list.iter().filter_map(|c| Some((c, c.ladder?))).collect();
        assert!(!cars.is_empty());
        for (c, l) in cars {
            let (big, tip) = ladder_cells(&l);
            for cell in big.keys().chain(tip.keys()) {
                let (lo, hi) = (cell.as_vec3() * VOXEL_SIZE + Vec3::new(0.0, l.y, l.z), (cell.as_vec3() + 1.0) * VOXEL_SIZE + Vec3::new(0.0, l.y, l.z));
                assert!(lo.x.abs().max(hi.x.abs()) <= c.roof.half_width + 0.01 && hi.y <= c.roof.top + 0.01, "{} : {cell}", c.id);
                assert!(lo.z >= c.roof.front - 0.01 && hi.z <= c.roof.rear + 0.01, "{} : {cell}", c.id);
            }
            assert_eq!((unfold(0.0), unfold(1.0)), ((0.0, 0.0), (1.0, 1.0)));
        }
    }
}
