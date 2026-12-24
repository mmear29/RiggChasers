//! Modèle de la mine, en voxels, d'après son icône : socle sombre, bande
//! jaune et noire (visible de côté et du dessus), plaque de métal clair et
//! gros bouton rouge. Le bouton est un maillage à part : il clignote.

use crate::content::voxels::{voxels_mesh, VoxelShape};
use crate::*;

/// Voxels du centre au bord
const HALF: i32 = 12;
/// Rayures jaunes sur le tour
const STRIPES: f32 = 9.0;

pub(crate) struct MineModel {
    /// Taille de la mine et part du bouton pour lesquelles il est fait
    pub(crate) look: (f32, f32),
    pub(crate) body: Handle<Mesh>,
    pub(crate) button: Handle<Mesh>,
}

impl MineModel {
    pub(crate) fn new(look: (f32, f32), meshes: &mut Assets<Mesh>) -> Self {
        let (body, button) = mine_cells(look.1);
        let size = look.0 / (HALF as f32 + 0.5);
        // (posée au sol : les cases sont centrées sur leur milieu)
        let lift = Vec3::Y * size * 0.5;
        Self {
            look,
            body: meshes.add(voxels_mesh(&body, size).translated_by(lift)),
            button: meshes.add(voxels_mesh(&button, size).translated_by(lift)),
        }
    }
}

/// Cases du corps et du bouton (couleurs de l'icône)
fn mine_cells(button_share: f32) -> (VoxelShape, VoxelShape) {
    let c = |r, g, b| Color::srgb_u8(r, g, b).to_linear().to_f32_array_no_alpha();
    let (dark, yellow) = (c(20, 23, 32), c(255, 190, 0));
    let (steel, edge) = (c(168, 182, 202), c(78, 90, 116));
    let (red, red_dark, shine) = (c(226, 12, 26), c(140, 4, 18), c(255, 200, 200));
    let (mut body, mut button) = (VoxelShape::new(), VoxelShape::new());
    let layer = |cells: &mut VoxelShape, y: i32, radius: f32, color: &dyn Fn(f32, f32) -> [f32; 3]| {
        for x in -HALF..=HALF {
            for z in -HALF..=HALF {
                let r = Vec2::new(x as f32, z as f32).length();
                if r <= radius + 0.3 {
                    cells.insert(IVec3::new(x, y, z), color(r, (z as f32).atan2(x as f32) / TAU));
                }
            }
        }
    };
    let rim = HALF as f32;
    layer(&mut body, 0, rim - 1.0, &|_, _| dark);
    for y in 1..=2 {
        // rayures penchées, comme sur un ruban de chantier
        layer(&mut body, y, rim, &|r, turn| if (turn * STRIPES + y as f32 * 0.22 - r * 0.12 + STRIPES * 2.0).fract() < 0.5 { yellow } else { dark });
    }
    let plate = rim - 2.6;
    layer(&mut body, 3, plate, &|r, _| if r > plate - 1.0 { edge } else { steel });
    let knob = (rim * button_share).min(plate - 1.0);
    layer(&mut button, 4, knob, &|_, _| red_dark);
    layer(&mut button, 5, knob, &|r, _| if r > knob - 1.0 { red_dark } else { red });
    layer(&mut button, 6, knob - 1.6, &|_, _| red);
    // petit reflet, comme sur l'icône
    for (x, z) in [(-3, -1), (-3, 0), (-2, -2), (-2, -1)] {
        if let Some(cell) = button.get_mut(&IVec3::new(x, 6, z)) {
            *cell = shine;
        }
    }
    (body, button)
}
