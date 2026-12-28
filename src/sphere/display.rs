//! La courbure, à l'affichage seulement : le jeu calcule tout à plat, puis
//! chaque chose est dessinée posée sur la planète, penchée comme le sol sous
//! elle. La voiture, au point de contact, ne bouge pas d'un millimètre.

use super::ground::SphereGround;
use super::{curve, Frame};
use crate::fx::volutes::VoluteMaterial;
use crate::truck::ramps::ramp_transform;
use crate::*;
use bevy::math::Affine3A;

/// Milieu du camion, entre ses essieux arrière et celui de la cabine (m depuis
/// le bout des planches)
pub(crate) const MIDDLE: f32 = TRUCK_RAMP_LEN + (TRUCK_BED_LEN * 1.5 + TRUCK_CAB_LEN * 0.5) * 0.5;

/// Une chose posée sur le sol, et non : caméras, soleil, planète, interface, et
/// les volutes (un seul maillage, courbé dans `volutes.rs`)
type Standing = (Without<Parent>, Without<Camera>, Without<DirectionalLight>, Without<SphereGround>, Without<Node>, Without<MeshMaterial3d<VoluteMaterial>>);

/// Déplacement à appliquer autour du point à plat `p`, pour une voiture en `at`
fn bend(at: Vec2, radius: f32, p: Vec2) -> Affine3A {
    let d = p - at;
    let far = d.length();
    if far < 1e-4 {
        return Affine3A::IDENTITY;
    }
    let turn = Quat::from_axis_angle(Vec3::Y.cross(Vec3::new(d.x, 0.0, d.y) / far), far / radius);
    // (la planète est centrée sous la voiture)
    let center = Vec3::new(at.x, -radius, at.y);
    Affine3A::from_translation(center) * Affine3A::from_quat(turn) * Affine3A::from_translation(-Vec3::new(p.x, -radius, p.y))
}

/// Où l'on voit, depuis `eye`, ce qui est en `p` à plat ; rien si la planète le
/// cache. (Hors de la planète : `p`.)
pub(crate) fn sight(eye: Vec3, p: Vec3) -> Option<Vec3> {
    let Some((at, radius)) = curve() else { return Some(p) };
    let q = bend(at, radius, p.xz()).transform_point3(p);
    let (from, way) = (eye - Vec3::new(at.x, -radius, at.y), q - eye);
    // (le point du regard le plus proche du centre de la planète)
    let t = (-from.dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
    ((from + way * t).length() > radius - 0.3).then_some(q)
}

type Tree<'w, 's> = Query<'w, 's, (&'static Transform, Option<&'static Children>), With<Parent>>;

fn put(e: Entity, at: Affine3A, tree: &Tree, out: &mut Query<&mut GlobalTransform>) {
    let Ok((tf, children)) = tree.get(e) else { return };
    set(e, at * tf.compute_affine(), children, tree, out);
}

fn set(e: Entity, at: Affine3A, children: Option<&Children>, tree: &Tree, out: &mut Query<&mut GlobalTransform>) {
    if let Ok(mut g) = out.get_mut(e) {
        *g = GlobalTransform::from(at);
    }
    for c in children.into_iter().flatten() {
        put(*c, at, tree, out);
    }
}

/// Au début de l'image : les places dessinées redeviennent plates, comme le
/// calcul du jeu s'y attend (voxels arrachés, étincelles, mini-carte...)
#[allow(clippy::type_complexity)]
pub(super) fn flatten_everything(roots: Query<(Entity, &Transform, Option<&Children>), Standing>, tree: Tree, mut out: Query<&mut GlobalTransform>) {
    for (e, tf, children) in &roots {
        if tf.translation.y <= super::SKY_HIGH {
            set(e, tf.compute_affine(), children, &tree, &mut out);
        }
    }
}

/// Après le calcul habituel des places, avant de choisir ce qui est visible
#[allow(clippy::type_complexity)]
pub(super) fn curve_everything(
    roots: Query<(Entity, &Transform, Option<&Children>, Has<Truck>), Standing>,
    tree: Tree,
    parts: Query<(Option<&TruckRamp>, Has<TruckWheel>)>,
    mut out: Query<&mut GlobalTransform>,
) {
    let Some((at, radius)) = curve() else { return };
    for (e, tf, children, truck) in &roots {
        if tf.translation.y > super::SKY_HIGH {
            continue;
        }
        if !truck {
            set(e, bend(at, radius, tf.translation.xz()) * tf.compute_affine(), children, &tree, &mut out);
            continue;
        }
        // Le camion, long de 11 m, est posé par son milieu ; si la voiture est
        // dessus ou contre lui, par l'endroit où elle est (elle ne doit ni
        // flotter au-dessus du plateau, ni s'y enfoncer)
        let car = tf.compute_affine().inverse().transform_point3(Vec3::new(at.x, tf.translation.y, at.y));
        let end = TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN;
        let along = (-car.z).clamp(0.0, end);
        let gap = Vec2::new((car.x.abs() - TRUCK_HALF_WIDTH).max(0.0), -car.z - along).length();
        let u = MIDDLE + (along - MIDDLE) * (1.0 - gap / 8.0).clamp(0.0, 1.0);
        let flat = tf.compute_affine();
        let on = |p: Vec3| bend(at, radius, flat.transform_point3(p).xz()) * flat;
        let body = on(Vec3::NEG_Z * u);
        set(e, body, None, &tree, &mut out);
        for &c in children.into_iter().flatten() {
            let (Ok((ramp, wheel)), Ok((part, below))) = (parts.get(c), tree.get(c)) else { continue };
            if let Some(r) = ramp {
                // (la planche descend un peu plus, jusqu'au sol)
                let more = (u * u / (2.0 * radius) / TRUCK_RAMP_LEN).min(0.5);
                set(c, body * ramp_transform(r.side, r.angle + more).compute_affine(), below, &tree, &mut out);
            } else {
                put(c, if wheel { on(part.translation) } else { body }, &tree, &mut out);
            }
        }
    }
}

/// Place à plat d'un repère à l'autre, pour une chose posée ou en l'air ; rend
/// de combien elle a tourné
pub(crate) fn carry(tf: &mut Transform, from: &Frame, to: &Frame) -> f32 {
    let (p, yaw) = from.carry(tf.translation.xz(), to);
    (tf.translation.x, tf.translation.z) = (p.x, p.y);
    if yaw.abs() > 1e-7 {
        tf.rotation = (Quat::from_rotation_y(yaw) * tf.rotation).normalize();
    }
    yaw
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sphere::Perch;
    use bevy::math::Vec3A;

    /// Une chose dessinée est au bon endroit de la planète, droite sur le sol
    #[test]
    fn la_courbure_pose_les_choses_sur_la_planete() {
        let f = Frame { perch: Perch::new(Vec3::new(0.2, 0.9, 0.3), Vec3::X), at: Vec2::new(40.0, -10.0), radius: 250.0 };
        for d in [Vec2::ZERO, Vec2::new(5.0, 2.0), Vec2::new(-120.0, 90.0)] {
            let p = f.at + d;
            let g = bend(f.at, f.radius, p) * Affine3A::from_translation(Vec3::new(p.x, 1.5, p.y));
            // (du monde dessiné à la planète)
            let c = Vec3::new(f.at.x, -f.radius, f.at.y);
            let seen = f.perch.rotation() * (Vec3::from(g.translation) - c);
            let real = f.perch_at(p).up() * (f.radius + 1.5);
            assert!(seen.distance(real) < 0.01, "{d} : {seen} {real}");
            let up = f.perch.rotation() * Vec3::from(g.matrix3 * Vec3A::Y);
            assert!(up.distance(f.perch_at(p).up()) < 1e-4);
        }
    }
}
