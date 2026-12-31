//! Lumières de salon auto du studio (Garage, salon du multijoueur local) :
//! tubes en nid d'abeille au plafond et au mur, spots et leurs faisceaux
//! derrière la voiture, anneau autour du plateau. Le plafond se reflète sur
//! la carrosserie (`ceiling_light`, lu par fx/reflections.rs). Lumière
//! blanche par défaut : elle ne change pas les couleurs du Garage.

use crate::*;
use bevy::pbr::NotShadowCaster;
use bevy::render::mesh::{Indices, PrimitiveTopology};

/// Hauteur du plafond de tubes, et taille d'un hexagone (centre à pointe, m)
const CEILING: f32 = 5.2;
const CELL: f32 = 1.25;
/// Largeur d'un tube (m)
const TUBE: f32 = 0.1;
/// Recul de la rampe de spots (m)
const BACK: f32 = -4.6;
/// Lumière d'un spot (lumens), quand le réglage vaut 1
const SPOT: f32 = 1_100_000.0;

/// Une lumière de salon, dans le studio `room`
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub(crate) struct ShowLight {
    kind: Kind,
    room: usize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Ceiling,
    Tube,
    Ring,
    Beam,
    Spot,
}

type Segment = (Vec2, Vec2);

/// Côtés des hexagones dont le centre est accepté, chacun une seule fois
fn honeycomb(size: f32, half: Vec2, keep: impl Fn(Vec2, i32, i32) -> bool) -> Vec<Segment> {
    let (dx, dy) = (size * 3f32.sqrt(), size * 1.5);
    let (nx, ny) = ((half.x / dx) as i32 + 1, (half.y / dy) as i32 + 1);
    let mut sides: Vec<Segment> = Vec::new();
    for j in -ny..=ny {
        for i in -nx..=nx {
            let c = Vec2::new((i as f32 + (j.rem_euclid(2)) as f32 * 0.5) * dx, j as f32 * dy);
            if c.x.abs() > half.x || c.y.abs() > half.y || !keep(c, i, j) {
                continue;
            }
            let corner = |k: i32| c + Vec2::from_angle((k as f32 + 0.5) * TAU / 6.0) * size;
            for k in 0..6 {
                let (a, b) = (corner(k), corner(k + 1));
                if !sides.iter().any(|(p, q)| ((*p + *q) - (a + b)).length() < 0.02) {
                    sides.push((a, b));
                }
            }
        }
    }
    sides
}

/// Le plafond, vu d'en haut (x, z) : quelques hexagones manquent, comme dans
/// un vrai salon
fn ceiling() -> Vec<Segment> {
    honeycomb(CELL, Vec2::new(7.6, 5.6), |_, i, j| (i * 5 + j * 3).rem_euclid(7) != 0)
}

/// Un tube par côté, en un seul maillage ; `at` place un point du dessin
fn tubes(sides: &[Segment], width: f32, at: impl Fn(Vec2) -> Vec3) -> Mesh {
    let mut all: Option<Mesh> = None;
    for (a, b) in sides {
        let (a, b) = (at(*a), at(*b));
        let tf = Transform::from_translation((a + b) * 0.5).with_rotation(Quat::from_rotation_arc(Vec3::X, (b - a).normalize()));
        let tube = Mesh::from(Cuboid::new((b - a).length() + width * 0.5, width, width)).transformed_by(tf);
        match &mut all {
            Some(m) => m.merge(&tube),
            None => all = Some(tube),
        }
    }
    all.unwrap_or_else(|| Cuboid::from_length(0.01).into())
}

/// Anneau posé par terre autour du plateau
fn ring_mesh(inner: f32, outer: f32) -> Mesh {
    Annulus::new(inner, outer).mesh().resolution(96).build().rotated_by(Quat::from_rotation_x(-FRAC_PI_2))
}

/// Faisceau vu de face (la caméra du studio regarde toujours vers -z) : plus
/// clair au milieu et près du spot, il s'éteint avant le sol
fn beam_mesh(from: Vec2, to: Vec2, spread: f32) -> Mesh {
    const ROWS: usize = 8;
    const COLS: usize = 8;
    let across = (to - from).normalize().perp();
    let (mut pos, mut normal, mut color, mut index) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for r in 0..=ROWS {
        let t = r as f32 / ROWS as f32;
        for c in 0..=COLS {
            let s = c as f32 / COLS as f32 * 2.0 - 1.0;
            let p = from.lerp(to, t) + across * s * (0.12 + (spread - 0.12) * t);
            pos.push([p.x, p.y, 0.0]);
            normal.push([0.0, 0.0, 1.0]);
            let k = (1.0 - s * s).powi(2) * (1.0 - t).powf(1.4);
            color.push([k, k, k, 1.0]);
            if r < ROWS && c < COLS {
                let i = (r * (COLS + 1) + c) as u32;
                let n = COLS as u32 + 1;
                index.extend([i, i + 1, i + n, i + 1, i + n + 1, i + n]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normal)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, color)
        .with_inserted_indices(Indices::U32(index))
}

/// Pose les lumières de salon dans le studio `room`
pub(crate) fn spawn_show_lights(p: &mut ChildBuilder, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, room: usize) {
    let tube = materials.add(StandardMaterial::default());
    let ring = materials.add(StandardMaterial::default());
    let beam = materials.add(StandardMaterial { unlit: true, alpha_mode: AlphaMode::Add, cull_mode: None, ..default() });
    let steel = materials.add(StandardMaterial { base_color: Color::srgb(0.07, 0.08, 0.1), perceptual_roughness: 0.6, ..default() });
    let mut lit = |p: &mut ChildBuilder, kind: Kind, mesh: Mesh, m: &Handle<StandardMaterial>, tf: Transform| {
        p.spawn((ShowLight { kind, room }, Mesh3d(meshes.add(mesh)), MeshMaterial3d(m.clone()), tf, NotShadowCaster));
    };
    lit(p, Kind::Ceiling, tubes(&ceiling(), TUBE, |q| Vec3::new(q.x, CEILING, q.y)), &tube, Transform::IDENTITY);
    // au mur, de part et d'autre de l'enseigne
    let wall = honeycomb(0.62, Vec2::new(8.4, 1.5), |c, i, j| c.x.abs() > 3.7 && (i * 3 + j).rem_euclid(5) != 0);
    lit(p, Kind::Tube, tubes(&wall, 0.07, |q| Vec3::new(q.x, 3.75 + q.y, -7.0)), &tube, Transform::IDENTITY);
    lit(p, Kind::Ring, ring_mesh(3.52, 3.6), &ring, Transform::from_xyz(0.0, 0.012, 0.0));
    // rampe de spots derrière la voiture : quatre faisceaux, deux vraies lumières
    let bar = meshes.add(Cuboid::from_length(1.0));
    let mut dark = |at: Vec3, size: Vec3, turn: f32| {
        p.spawn((Mesh3d(bar.clone()), MeshMaterial3d(steel.clone()), Transform::from_translation(at).with_rotation(Quat::from_rotation_z(turn)).with_scale(size), NotShadowCaster));
    };
    dark(Vec3::new(0.0, CEILING - 0.05, BACK), Vec3::new(12.0, 0.12, 0.12), 0.0);
    let beams = [(-4.6, -1.7), (-2.4, 0.4), (2.4, -0.4), (4.6, 1.7)];
    for (x, _) in beams {
        dark(Vec3::new(x, CEILING - 0.3, BACK), Vec3::new(0.32, 0.4, 0.32), if x < 0.0 { 0.35 } else { -0.35 });
    }
    for (k, (x, aim)) in beams.into_iter().enumerate() {
        let mesh = beam_mesh(Vec2::new(x, CEILING - 0.45), Vec2::new(aim, 0.3), 1.0);
        // (un peu décalés : ils se croisent sans clignoter)
        p.spawn((ShowLight { kind: Kind::Beam, room }, Mesh3d(meshes.add(mesh)), MeshMaterial3d(beam.clone()), Transform::from_xyz(0.0, 0.0, BACK + k as f32 * 0.02), NotShadowCaster));
    }
    spawn_spots(p, room);
}

/// Les deux vraies lumières, derrière la voiture : au salon et au garage miteux
pub(crate) fn spawn_spots(p: &mut ChildBuilder, room: usize) {
    for x in [-4.6, 4.6] {
        p.spawn((
            ShowLight { kind: Kind::Spot, room },
            SpotLight { intensity: 0.0, shadows_enabled: false, range: 14.0, radius: 0.1, outer_angle: 0.6, inner_angle: 0.25, ..default() },
            Transform::from_xyz(x, CEILING - 0.4, BACK).looking_at(Vec3::Y * 0.8, Vec3::Y),
        ));
    }
}

/// Force et couleur d'après les réglages ; le plafond s'efface quand la
/// caméra passe au-dessus
pub(crate) fn update_show_lights(
    graphics: Res<Graphics>,
    cams: Query<(&PlayerView, &Transform)>,
    mut lights: Query<(Ref<ShowLight>, &mut Visibility, Option<&mut SpotLight>, Option<&MeshMaterial3d<StandardMaterial>>)>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut last: Local<u64>,
) {
    if lights.is_empty() {
        return;
    }
    let Some(mut materials) = materials else { return };
    let changed = *last != knobs_generation();
    *last = knobs_generation();
    let (force, color) = (GARAGE_SHOW.get(), GARAGE_SHOW_COLOR.col());
    for (light, mut vis, spot, mat) in &mut lights {
        let above = light.kind == Kind::Ceiling && cams.iter().any(|(v, tf)| v.0 as usize == light.room && tf.translation.y > 400.0 + CEILING - 0.2);
        let costly = light.kind == Kind::Spot && graphics.low();
        vis.set_if_neq(if force <= 0.0 || above || costly { Visibility::Hidden } else { Visibility::Inherited });
        if !changed && !light.is_added() {
            continue;
        }
        if let Some(mut spot) = spot {
            (spot.color, spot.intensity) = (color, SPOT * force);
        }
        let Some(m) = mat.and_then(|m| materials.get_mut(&m.0)) else { continue };
        let c = color.to_linear();
        match light.kind {
            Kind::Beam => m.base_color = (c * (0.16 * force).min(1.0)).with_alpha(1.0).into(),
            // (presque sans halo : il passe derrière les boutons du Garage)
            Kind::Ring => (m.base_color, m.emissive) = (Color::BLACK, c * (0.55 * force)),
            _ => (m.base_color, m.emissive) = (color, c * (4.0 * force)),
        }
    }
}

/// Ce que la carrosserie voit dans cette direction : les tubes en voûte
/// jusqu'à l'horizon (on regarde la voiture presque de côté : elle ne
/// refléterait sinon que le mur sombre), de 0 à 1
pub(crate) fn ceiling_light() -> impl Fn(Vec3) -> f32 {
    let sides = honeycomb(CELL, Vec2::splat(8.0), |_, i, j| (i * 5 + j * 3).rem_euclid(7) != 0);
    move |d: Vec3| {
        // (sous l'horizon : le sol lustré renvoie la voûte)
        let part = if d.y >= 0.0 { 1.0 } else { 0.35 };
        let p = Vec2::new(d.x, d.z).normalize_or_zero() * (d.y.abs().min(1.0).acos() * 4.0);
        let near = sides.iter().map(|(a, b)| {
            let t = ((p - *a).dot(*b - *a) / (*b - *a).length_squared()).clamp(0.0, 1.0);
            (p - a.lerp(*b, t)).length()
        });
        let k = 1.0 - ((near.fold(f32::MAX, f32::min) - 0.1) / 0.06).clamp(0.0, 1.0);
        (0.02 + 0.98 * k) * part
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Aucun tube en double, et la carrosserie voit bien des tubes et du noir
    #[test]
    fn ceiling_is_a_honeycomb() {
        let sides = ceiling();
        assert!(sides.len() > 60);
        assert!(sides.iter().all(|(a, b)| ((*a - *b).length() - CELL).abs() < 0.01));
        let light = ceiling_light();
        let seen: Vec<f32> = (0..400).map(|k| light(Vec3::new((k % 20) as f32 * 0.1 - 1.0, 1.0, (k / 20) as f32 * 0.1 - 1.0).normalize())).collect();
        assert!(seen.iter().any(|v| *v > 0.9) && seen.iter().filter(|v| **v < 0.1).count() > 100);
    }
}
