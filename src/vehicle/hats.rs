//! Les chapeaux du Garage : des modèles en voxels fabriqués par le code,
//! posés sur le toit. Ils ne comptent pas dans les collisions (choix de
//! l'auteur) : un chapeau peut donc traverser un mur ou le camion. Il
//! ballotte un peu avec les accélérations.

use crate::content::voxels::{voxels_mesh, VoxelShape};
use crate::*;

/// Noms des chapeaux, numérotés à partir de 1 (0 : aucun). Tout nouveau
/// chapeau s'ajoute à la fin. Certains se gagnent (`GIFTS`, content/levels.rs)
pub(crate) const HATS: [&str; 14] = ["Sorcière", "Cowboy", "Noël", "Haut-de-forme", "Chapeau de paille", "Couronne", "Viking", "Casquette à hélice", "Policier", "Pompier", "Cône de chantier", "Toque de chef", "Sombrero", "Canard de bain"];
const PROPELLER_HAT: u8 = 8;
/// La couronne : seulement pour les gagnants, pendant la fête (victory.rs). Elle
/// garde sa place dans la liste, sinon les chapeaux enregistrés se décaleraient
pub(crate) const CROWN: u8 = 6;

/// Un chapeau sur sa voiture, et son balancement
#[derive(Component, Default)]
pub(crate) struct CarHat {
    /// Inclinaison (avant-arrière, côté) et sa vitesse
    tilt: Vec2,
    swing: Vec2,
    last: Option<(Vec3, Vec3)>,
}

pub(crate) fn spawn_hat(p: &mut ChildBuilder, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, def: &CarDef, hat: u8) {
    if hat == 0 || hat as usize > HATS.len() {
        return;
    }
    let size = HAT_VOXEL.get();
    let mesh = voxels_mesh(&hat_cells(hat), size).translated_by(Vec3::Y * size * 0.5);
    let mat = materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.85, ..default() });
    p.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(mat.clone()), Transform::from_translation(def.hat_place()), CarHat::default())).with_children(|hat_e| {
        if hat == PROPELLER_HAT {
            let blades = voxels_mesh(&propeller_cells(), size).translated_by(Vec3::Y * size * 0.5);
            hat_e.spawn((Mesh3d(meshes.add(blades)), MeshMaterial3d(mat), Transform::from_xyz(0.0, size * 9.0, 0.0), HatPropeller));
        }
    });
}

/// L'hélice de la casquette : un maillage à part, qui tourne
#[derive(Component)]
pub(crate) struct HatPropeller;

fn propeller_cells() -> VoxelShape {
    let c = |r, g, b| Color::srgb_u8(r, g, b).to_linear().to_f32_array_no_alpha();
    let (red, yellow, hub) = (c(226, 40, 36), c(250, 200, 30), c(60, 64, 76));
    let mut cells = VoxelShape::new();
    for x in -8i32..=8 {
        let wide = if x.abs() > 4 { 1 } else { 0 };
        for z in -wide..=wide {
            cells.insert(IVec3::new(x, 0, z), if x > 0 { red } else { yellow });
        }
    }
    for y in 0..=1 {
        cells.insert(IVec3::new(0, y, 0), hub);
    }
    cells
}

/// L'hélice tourne avec la vitesse de la voiture (doucement à l'arrêt)
pub(crate) fn spin_propellers(time: Res<Time>, cars: Query<&SpinSpeed>, hats: Query<&Parent, With<CarHat>>, mut blades: Query<(&Parent, &mut Transform), With<HatPropeller>>) {
    for (parent, mut tf) in &mut blades {
        let speed = hats.get(parent.get()).ok().and_then(|car| cars.get(car.get()).ok()).map_or(0.0, |s| s.0);
        tf.rotate_local_y((1.5 + speed * HAT_PROPELLER_SPIN.get()) * time.delta_secs());
    }
}

/// Image d'un chapeau pour le Garage : de trois quarts, un peu d'en haut
pub(crate) fn hat_photo(hat: u8) -> Vec<u8> {
    let light = Vec3::new(0.55, 0.75, -0.36).normalize();
    let paint = |c: [f32; 4], n: Vec3| [c[0], c[1], c[2]].map(|v| v * (0.45 + 0.75 * n.dot(light).max(0.0)));
    let mut subjects: Vec<crate::content::pictures::Subject> = vec![(voxels_mesh(&hat_cells(hat), 1.0), &paint)];
    if hat == PROPELLER_HAT {
        subjects.push((voxels_mesh(&propeller_cells(), 1.0).translated_by(Vec3::Y * 9.0), &paint));
    }
    photo(&subjects, Quat::from_rotation_z(-0.42) * Quat::from_rotation_y(-1.0))
}

/// Les cases d'un chapeau : son dessous est à y = 0, l'avant vers -z
fn hat_cells(hat: u8) -> VoxelShape {
    let c = |r, g, b| Color::srgb_u8(r, g, b).to_linear().to_f32_array_no_alpha();
    let mut cells = VoxelShape::new();
    // un étage : disque (ou ellipse) autour de (cx, cz)
    let layer = |cells: &mut VoxelShape, y: i32, (cx, cz): (f32, f32), (rx, rz): (f32, f32), color: &dyn Fn(f32, f32) -> Option<[f32; 3]>| {
        let n = rx.max(rz).ceil() as i32 + 1;
        for x in -n + cx.round() as i32..=n + cx.round() as i32 {
            for z in -n + cz.round() as i32..=n + cz.round() as i32 {
                let (dx, dz) = (x as f32 - cx, z as f32 - cz);
                if (dx / rx).powi(2) + (dz / rz).powi(2) <= 1.0 {
                    if let Some(col) = color(dx, dz) {
                        cells.insert(IVec3::new(x, y, z), col);
                    }
                }
            }
        }
    };
    let ball = |cells: &mut VoxelShape, at: Vec3, r: f32, color: [f32; 3]| {
        let n = r.ceil() as i32 + 1;
        let m = at.round().as_ivec3();
        for x in -n..=n {
            for y in -n..=n {
                for z in -n..=n {
                    let cell = m + IVec3::new(x, y, z);
                    if cell.as_vec3().distance(at) <= r && cell.y >= 0 {
                        cells.insert(cell, color);
                    }
                }
            }
        }
    };
    match hat {
        1 => {
            // sorcière : large bord ondulé, cône cassé vers l'arrière
            let (cloth, fold) = (c(62, 38, 98), c(46, 27, 76));
            let (band, gold) = (c(232, 118, 20), c(250, 205, 60));
            for x in -12i32..=12 {
                for z in -12i32..=12 {
                    let (r, a) = (Vec2::new(x as f32, z as f32).length(), (z as f32).atan2(x as f32));
                    if r <= 11.3 + 0.6 * (a * 5.0).sin() {
                        let wave = if r > 8.0 { ((a * 3.0).sin() * 1.1).round() as i32 } else { 0 };
                        cells.insert(IVec3::new(x, 1 + wave.max(-1), z), if r > 10.0 { fold } else { cloth });
                        cells.insert(IVec3::new(x, 2 + wave.max(-1), z), cloth);
                    }
                }
            }
            for y in 1..=20 {
                let t = (y - 1) as f32 / 19.0;
                let r = 6.4 * (1.0 - t).powf(0.85) + 0.8;
                let lean = (t - 0.45).max(0.0).powi(2);
                let at = (lean * 9.0, lean * 20.0);
                let crease = y % 6 == 0 && y > 5;
                layer(&mut cells, y, at, (r, r), &|dx, dz| {
                    Some(if (3..=5).contains(&y) {
                        // boucle dorée, devant
                        if dz < -3.5 && dx.abs() <= 1.6 && !(y == 4 && dx.abs() < 0.6) { gold } else { band }
                    } else if crease { fold } else { cloth })
                });
            }
        }
        2 => {
            // cowboy : bord relevé sur les côtés, calotte creusée
            let (felt, shade) = (c(150, 92, 46), c(118, 70, 34));
            let (band, star) = (c(66, 34, 20), c(248, 206, 74));
            for x in -10i32..=10 {
                for z in -12i32..=12 {
                    let (fx, fz) = (x as f32 / 10.4, z as f32 / 11.8);
                    if fx * fx + fz * fz <= 1.0 {
                        let up = ((x.abs() as f32 - 5.5).max(0.0) * 0.95 * (1.0 - fz * fz * 0.6)) as i32;
                        let down = if z.abs() > 9 { -1 } else { 0 };
                        let y = 1 + up + down;
                        cells.insert(IVec3::new(x, y, z), felt);
                        // (pas de trou entre deux marches)
                        for k in 1..=(up > 0) as i32 {
                            cells.insert(IVec3::new(x, y - k, z), shade);
                        }
                    }
                }
            }
            for y in 1..=9 {
                let grow = 1.0 - 0.02 * (y as f32 - 1.0).powi(2) * 0.5;
                layer(&mut cells, y, (0.0, 0.0), (5.3 * grow, 6.6 * grow), &|dx, dz| {
                    // le creux du dessus, et les deux pincements de l'avant
                    if y >= 8 && dx.abs() < 1.4 && dz > -5.0 || (y >= 7 && dz < -3.0 && dx.abs() > 2.4) {
                        return None;
                    }
                    Some(if (2..=3).contains(&y) {
                        if dz < -4.8 && dx.abs() < 1.2 { star } else { band }
                    } else { felt })
                });
            }
        }
        3 => {
            // Noël : fourrure, bonnet qui retombe sur le côté, pompon
            let (red, dark) = (c(204, 22, 30), c(162, 12, 22));
            let fur = c(240, 240, 238);
            for k in 0..=40 {
                let t = k as f32 / 40.0;
                let at = Vec3::new(9.5 * t * t, 3.0 + 13.0 * (t * 2.35).sin(), 1.5 * t);
                ball(&mut cells, at, 5.9 * (1.0 - t) + 1.5, if k % 10 > 7 { dark } else { red });
            }
            for y in 0..=3 {
                let r = if (1..=2).contains(&y) { 7.4 } else { 6.8 };
                layer(&mut cells, y, (0.0, 0.0), (r, r), &|_, _| Some(fur));
            }
            ball(&mut cells, Vec3::new(10.6, 11.0, 1.6), 2.9, fur);
        }
        4 => {
            // haut-de-forme : noir, ruban rouge, un peu évasé
            let (black, shine) = (c(30, 30, 38), c(56, 56, 70));
            let ribbon = c(196, 26, 38);
            for y in 0..=1 {
                layer(&mut cells, y, (0.0, 0.0), (9.4 - y as f32 * 0.6, 9.4 - y as f32 * 0.6), &|_, _| Some(black));
            }
            for y in 2..=15 {
                let r = 5.7 + 0.9 * ((y as f32 - 8.0) / 7.0).max(0.0).powi(2);
                layer(&mut cells, y, (0.0, 0.0), (r, r), &|dx, dz| {
                    // un reflet de soie sur le côté
                    let silk = dx > 2.0 && dx < 3.6 && dz < 0.0;
                    Some(if (2..=4).contains(&y) { ribbon } else if silk { shine } else { black })
                });
            }
        }
        6 => {
            // couronne : cercle d'or, huit pointes, pierres et velours rouge
            let (gold, deep) = (c(250, 196, 40), c(206, 146, 20));
            let (velvet, ruby, sapphire, pearl) = (c(150, 18, 40), c(226, 20, 48), c(36, 96, 226), c(246, 244, 236));
            for y in 0..=8 {
                layer(&mut cells, y, (0.0, 0.0), (7.6, 7.6), &|dx, dz| {
                    let (r, a) = (Vec2::new(dx, dz).length(), (dz.atan2(dx) / TAU).rem_euclid(1.0));
                    if r < 5.9 {
                        // le velours, bombé
                        return ((y as f32) < 5.4 - r * r * 0.05).then_some(velvet);
                    }
                    let tooth = ((a * 8.0).fract() - 0.5).abs() * 2.0;
                    if y >= 4 && tooth > 1.12 - (y - 3) as f32 * 0.2 {
                        return None;
                    }
                    Some(match y {
                        0 | 3 => deep,
                        2 if tooth < 0.3 && r > 6.6 => if (a * 8.0) as i32 % 2 == 0 { ruby } else { sapphire },
                        8 => pearl,
                        _ => gold,
                    })
                });
            }
            for k in 0..8 {
                let a = (k as f32 + 0.5) / 8.0 * TAU;
                ball(&mut cells, Vec3::new(a.cos() * 6.8, 8.5, a.sin() * 6.8), 1.0, pearl);
            }
        }
        7 => {
            // viking : casque d'acier cerclé, deux grandes cornes
            let (steel, dark, rivet) = (c(150, 158, 172), c(92, 74, 52), c(236, 198, 92));
            for y in 0..=8 {
                let r = (7.0f32.powi(2) - (y as f32 * 0.78).powi(2)).max(0.5).sqrt();
                layer(&mut cells, y, (0.0, 0.0), (r, r), &|dx, dz| {
                    let a = (dz.atan2(dx) / TAU).rem_euclid(1.0);
                    let strap = dx.abs() < 1.1 || dz.abs() < 1.1;
                    Some(if y <= 1 {
                        if y == 1 && (a * 12.0).fract() < 0.28 { rivet } else { dark }
                    } else if strap { dark } else { steel })
                });
            }
            for side in [-1.0f32, 1.0] {
                for k in 0..=24 {
                    let t = k as f32 / 24.0;
                    let at = Vec3::new(side * (6.0 + 6.6 * (t * 1.9).sin()), 3.4 + 11.5 * t * t, -1.0 * t);
                    // (de l'ivoire à la pointe brune)
                    let tone = if t < 0.12 { rivet } else if t > 0.82 { c(120, 92, 62) } else { c(236, 226, 200) };
                    ball(&mut cells, at, 2.3 * (1.0 - t) + 0.6, tone);
                }
            }
        }
        PROPELLER_HAT => {
            // casquette : quartiers de couleur, visière devant, axe de l'hélice
            let quarters = [c(226, 40, 36), c(250, 200, 30), c(40, 130, 220), c(60, 170, 70)];
            let (visor, hub) = (c(40, 130, 220), c(60, 64, 76));
            for y in 0..=6 {
                let r = (6.6f32.powi(2) - (y as f32 * 0.98).powi(2)).max(1.0).sqrt();
                layer(&mut cells, y, (0.0, 0.0), (r, r), &|dx, dz| {
                    let a = ((dz.atan2(dx) / TAU).rem_euclid(1.0) * 8.0) as usize;
                    Some(quarters[a % 4])
                });
            }
            for x in -5i32..=5 {
                for z in -11i32..=-5 {
                    if (x as f32 / 5.6).powi(2) + ((z as f32 + 5.0) / 6.4).powi(2) <= 1.0 {
                        cells.insert(IVec3::new(x, if z < -9 { 0 } else { 1 }, z), visor);
                        cells.insert(IVec3::new(x, 0, z), visor);
                    }
                }
            }
            for y in 7..=8 {
                cells.insert(IVec3::new(0, y, 0), hub);
            }
        }
        9 => {
            // policier : casquette plate bleu nuit, relevée devant, plaque dorée
            let (navy, seam, band) = (c(26, 38, 84), c(18, 27, 62), c(20, 21, 27));
            let (visor, shine, gold, silver) = (c(16, 16, 20), c(62, 64, 76), c(250, 198, 50), c(214, 220, 230));
            for y in 0..=3 {
                layer(&mut cells, y, (0.0, 0.0), (7.0, 7.0), &|_, dz| {
                    // (le galon argenté fait tout le tour, la jugulaire dorée seulement devant)
                    Some(if y == 3 { silver } else if y == 1 && dz < -3.0 { gold } else { band })
                });
            }
            for x in -10i32..=10 {
                for z in -10i32..=10 {
                    let r = Vec2::new(x as f32, z as f32).length();
                    if r <= 9.9 {
                        // le dessous s'évase, le dessus monte vers l'avant et s'arrondit au bord
                        let lift = (1.0 - z as f32 * 0.17).max(0.0);
                        let low = 4.0 + (r - 7.0).max(0.0) * 0.8;
                        let high = 6.2 + lift * 1.2 - (r - 7.8).max(0.0) * 0.9;
                        for y in low.round() as i32..=high.round() as i32 {
                            cells.insert(IVec3::new(x, y, z), if r > 9.0 { seam } else { navy });
                        }
                    }
                }
            }
            for x in -7i32..=7 {
                for z in -12i32..=-4 {
                    let d = (x as f32 / 7.4).powi(2) + ((z as f32 + 4.5) / 7.6).powi(2);
                    if d <= 1.0 && Vec2::new(x as f32, z as f32).length() > 6.4 {
                        cells.insert(IVec3::new(x, if z < -9 { 0 } else { 1 }, z), if d > 0.78 { shine } else { visor });
                        cells.insert(IVec3::new(x, 0, z), visor);
                    }
                }
            }
            // la plaque : un écusson à pointe, cœur argenté
            for (y, wide) in [(3, 0), (4, 1), (5, 2), (6, 2), (7, 1)] {
                for x in -wide..=wide {
                    for z in if y < 5 { -9..=-7 } else { -10..=-8 } {
                        cells.insert(IVec3::new(x, y, z), if x == 0 && (5..=6).contains(&y) { silver } else { gold });
                    }
                }
            }
        }
        10 => {
            // pompier : casque rouge à crête, long couvre-nuque, écusson doré
            let (red, rib, trim) = (c(206, 22, 22), c(150, 12, 16), c(34, 30, 32));
            let (gold, white, flash) = (c(250, 194, 44), c(240, 240, 236), c(214, 240, 40));
            for x in -10i32..=10 {
                for z in -10i32..=14 {
                    let (fx, fz) = (x as f32 / 9.6, z as f32 / if z > 0 { 14.2 } else { 9.8 });
                    let d = fx * fx + fz * fz;
                    if d <= 1.0 {
                        let y = if z > 8 { 0 } else { 1 };
                        cells.insert(IVec3::new(x, y, z), if d > 0.84 { trim } else { red });
                        cells.insert(IVec3::new(x, y + 1, z), if d > 0.84 { rib } else { red });
                    }
                }
            }
            for y in 1..=10 {
                let k = (1.0 - ((y as f32 - 2.0).max(0.0) / 9.2).powi(2)).max(0.02).sqrt();
                layer(&mut cells, y, (0.0, 0.5), (7.2 * k, 8.4 * k), &|dx, dz| {
                    // huit nervures, et une bande qui brille sur les côtés et derrière
                    let a = (dz.atan2(dx) / TAU * 8.0).rem_euclid(1.0);
                    let edge = (dx / (7.2 * k)).powi(2) + (dz / (8.4 * k)).powi(2) > 0.6;
                    Some(if (3..=4).contains(&y) && edge && dz > -5.0 { flash } else if edge && !(0.12..=0.88).contains(&a) { rib } else { red })
                });
            }
            // la crête, du front à la nuque
            for z in -8i32..=9 {
                let t = (z as f32 - 0.5) / 8.9;
                let top = (2.0 + 10.4 * (1.0 - t * t).max(0.0).sqrt()).round() as i32;
                for y in 3..=top {
                    cells.insert(IVec3::new(0, y, z), if y >= top - 1 { gold } else { rib });
                }
            }
            // l'écusson, debout devant
            for (y, wide) in [(2, 1i32), (3, 2), (4, 3), (5, 3), (6, 3), (7, 3), (8, 2), (9, 1), (10, 0)] {
                for x in -wide..=wide {
                    let edge = x.abs() == wide || y == 2;
                    // (une flamme, et non une croix rouge : cet emblème-là est protégé)
                    let flame = match y {
                        3 => x == 0,
                        4 | 5 => x.abs() <= 1,
                        6 => x == 0 || x == 1,
                        7 | 8 => x == 0,
                        _ => false,
                    };
                    for z in -10..=-9 {
                        cells.insert(IVec3::new(x, y, z), if edge { gold } else if flame { if y <= 4 && x == 0 { gold } else { red } } else { white });
                    }
                }
            }
        }
        11 => {
            // cône de chantier : socle carré, deux bandes blanches qui brillent
            let (orange, dark, white) = (c(244, 92, 16), c(206, 66, 8), c(244, 244, 240));
            for x in -9i32..=9 {
                for z in -9i32..=9 {
                    if x.abs() + z.abs() <= 16 {
                        cells.insert(IVec3::new(x, 0, z), dark);
                        cells.insert(IVec3::new(x, 1, z), if x.abs().max(z.abs()) == 9 { dark } else { orange });
                    }
                }
            }
            for y in 2..=21 {
                let r = 6.6 - (y - 2) as f32 * 0.285;
                layer(&mut cells, y, (0.0, 0.0), (r, r), &|_, _| Some(if matches!(y, 6..=9 | 13..=15) { white } else { orange }));
            }
        }
        12 => {
            // toque de chef : bandeau droit, grosse bouffette plissée
            let (white, fold, band) = (c(246, 246, 244), c(206, 210, 220), c(232, 234, 238));
            for y in 0..=6 {
                layer(&mut cells, y, (0.0, 0.0), (6.8, 6.8), &|_, _| Some(if y == 0 || y == 6 { fold } else { band }));
            }
            for y in 7..=16 {
                let t = (y as f32 - 11.0) / 6.0;
                let r = 7.2 + 3.2 * (1.0 - t * t).max(0.0).sqrt();
                layer(&mut cells, y, (0.0, 0.0), (r, r), &|dx, dz| {
                    // neuf plis, creusés sur le tour
                    let (d, a) = (Vec2::new(dx, dz).length(), (dz.atan2(dx) / TAU * 9.0).rem_euclid(1.0));
                    let groove = (a - 0.5).abs() < 0.13;
                    if groove && d > r - 1.2 {
                        return None;
                    }
                    Some(if groove && d > r - 2.6 { fold } else { white })
                });
            }
        }
        13 => {
            // sombrero : bord immense qui remonte, frises de couleur
            let (straw, edge) = (c(226, 178, 84), c(170, 34, 40));
            let (red, green, gold) = (c(204, 34, 40), c(28, 134, 72), c(250, 206, 70));
            for x in -15i32..=15 {
                for z in -15i32..=15 {
                    let r = Vec2::new(x as f32, z as f32).length();
                    if r <= 15.0 {
                        let y = 1 + ((r - 9.0).max(0.0) * 0.62) as i32;
                        let a = ((z as f32).atan2(x as f32) / TAU * 20.0).rem_euclid(1.0);
                        let col = if r > 13.8 { edge } else if (10.4..12.2).contains(&r) { if a < 0.5 { green } else { red } } else { straw };
                        cells.insert(IVec3::new(x, y, z), col);
                        cells.insert(IVec3::new(x, y - 1, z), if r > 13.8 { edge } else { straw });
                    }
                }
            }
            for y in 2..=15 {
                let r = 6.4 - 3.6 * ((y as f32 - 2.0) / 13.0).powf(1.5);
                layer(&mut cells, y, (0.0, 0.0), (r, r), &|dx, dz| {
                    let a = (dz.atan2(dx) / TAU * 10.0).rem_euclid(1.0);
                    let zig = ((a - 0.5).abs() * 5.0) as i32;
                    Some(match y {
                        2 | 7 => red,
                        3..=6 => if y - 3 <= zig { green } else { gold },
                        _ => straw,
                    })
                });
            }
        }
        14 => {
            // canard de bain : corps, queue relevée, tête ronde et bec orange
            let (yellow, wing, beak, black, white) = (c(252, 208, 20), c(240, 180, 10), c(244, 108, 14), c(18, 18, 22), c(250, 250, 250));
            for y in 0..=10 {
                let k = (1.0 - ((y as f32 - 4.0) / 6.6).powi(2)).max(0.0).sqrt();
                layer(&mut cells, y, (0.0, 2.0), (8.2 * k, 10.2 * k), &|dx, dz| {
                    // (les ailes : une tache plus foncée sur les côtés)
                    let side = dx.abs() > 5.4 && ((dz - 1.0) / 5.0).powi(2) + ((y as f32 - 5.5) / 2.6).powi(2) < 1.0;
                    Some(if side { wing } else { yellow })
                });
            }
            for k in 0..=5 {
                ball(&mut cells, Vec3::new(0.0, 7.0 + k as f32 * 0.9, 9.6 + k as f32 * 0.7), 3.0 - k as f32 * 0.4, yellow);
            }
            ball(&mut cells, Vec3::new(0.0, 14.0, -4.0), 5.9, yellow);
            for x in -3i32..=3 {
                for z in -13i32..=-8 {
                    if (x as f32 / 3.6).powi(2) + ((z as f32 + 8.0) / 5.4).powi(2) <= 1.0 {
                        cells.insert(IVec3::new(x, 12, z), beak);
                        cells.insert(IVec3::new(x, if z < -11 { 14 } else { 13 }, z), beak);
                    }
                }
            }
            for side in [-1i32, 1] {
                for (y, z) in [(15, -9), (16, -9), (15, -8), (16, -8)] {
                    for out in 3..=4 {
                        cells.insert(IVec3::new(side * out, y, z), black);
                    }
                }
                cells.insert(IVec3::new(side * 3, 16, -10), white);
            }
        }
        _ => {
            // paille : tressage, ruban bleu, bord un peu effiloché
            let (straw, light, dark) = (c(222, 180, 96), c(238, 204, 128), c(190, 144, 66));
            let ribbon = c(36, 92, 176);
            let weave = |x: f32, z: f32, y: i32| {
                let (r, a) = (Vec2::new(x, z).length(), z.atan2(x));
                match ((r + y as f32).round() as i32 + ((a + PI) * 7.0) as i32).rem_euclid(3) {
                    0 => straw,
                    1 => light,
                    _ => dark,
                }
            };
            for y in 0..=1 {
                layer(&mut cells, y, (0.0, 0.0), (11.8, 11.8), &|dx, dz| {
                    let (r, a) = (Vec2::new(dx, dz).length(), dz.atan2(dx));
                    // (brins qui dépassent, ou qui manquent)
                    let edge = 10.9 + 0.9 * (a * 11.0).sin() * (a * 4.0).cos();
                    (r <= edge - y as f32 * 1.2).then(|| weave(dx, dz, y))
                });
            }
            for y in 2..=7 {
                let r = 6.2 - 0.06 * (y as f32 - 1.0).powi(2);
                layer(&mut cells, y, (0.0, 0.0), (r, r), &|dx, dz| Some(if (2..=3).contains(&y) { ribbon } else { weave(dx, dz, y) }));
            }
        }
    }
    // petites nuances d'un voxel à l'autre, comme sur les voitures
    for (at, col) in cells.iter_mut() {
        let h = (at.x.wrapping_mul(73_856_093) ^ at.y.wrapping_mul(19_349_663) ^ at.z.wrapping_mul(83_492_791)).rem_euclid(97) as f32 / 97.0;
        let k = 0.9 + 0.2 * h;
        *col = col.map(|v| (v * k).min(1.0));
    }
    cells
}

/// Le chapeau penche avec les accélérations de sa voiture, puis se redresse
pub(crate) fn sway_hats(time: Res<Time>, cars: Query<&Transform, Without<CarHat>>, mut hats: Query<(&mut CarHat, &Parent, &mut Transform)>) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 {
        return;
    }
    for (mut hat, parent, mut tf) in &mut hats {
        let Ok(car) = cars.get(parent.get()) else { continue };
        let vel = hat.last.map_or(Vec3::ZERO, |(at, _)| (car.translation - at) / dt);
        // (replacée ailleurs : pas une accélération)
        let before = hat.last.filter(|(at, _)| at.distance(car.translation) < 5.0).map_or(vel, |l| l.1);
        let push = car.rotation.inverse() * ((vel - before) / dt).clamp_length_max(40.0);
        hat.last = Some((car.translation, vel));
        let want = Vec2::new(push.z, push.x) * HAT_SWAY.get() * 0.01;
        let pull = (want - hat.tilt) * 140.0 - hat.swing * 9.0;
        hat.swing += pull * dt;
        let max = 0.35;
        hat.tilt = (hat.tilt + hat.swing * dt).clamp(Vec2::splat(-max), Vec2::splat(max));
        // (accélérer vers l'avant couche le chapeau vers l'arrière)
        tf.rotation = Quat::from_rotation_x(-hat.tilt.x) * Quat::from_rotation_z(hat.tilt.y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_hat_sits_on_the_roof() {
        for n in 1..=HATS.len() as u8 {
            let cells = hat_cells(n);
            assert!(cells.len() > 300, "chapeau {n} : {} voxels", cells.len());
            assert_eq!(cells.keys().map(|c| c.y).min(), Some(0), "chapeau {n}");
            assert!(cells.keys().all(|c| c.x.abs() <= 15 && c.z.abs() <= 15 && c.y <= 24), "chapeau {n} trop grand");
        }
    }
}
