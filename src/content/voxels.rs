//! Petits modèles en voxels fabriqués par le code (roquettes, pots
//! d'échappement, cheminées du camion) : on remplit des cases, on en tire un
//! maillage.

use crate::*;

/// Cases remplies et leur couleur (linéaire)
pub(crate) type VoxelShape = HashMap<IVec3, [f32; 3]>;

/// Maillage des faces visibles ; la case (0, 0, 0) est centrée sur l'origine
pub(crate) fn voxels_mesh(cells: &VoxelShape, size: f32) -> Mesh {
    let (mut pos, mut nrm, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::<[f32; 4]>::new(), Vec::<u32>::new());
    let h = size * 0.5;
    for (&at, c) in cells {
        let center = at.as_vec3() * size;
        for d in [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z] {
            if cells.contains_key(&(at + d)) {
                continue;
            }
            let n = d.as_vec3();
            // deux axes de la face, tels que u × v = n (face vue de dehors)
            let u = if d.x != 0 { Vec3::Y } else if d.y != 0 { Vec3::Z } else { Vec3::X };
            let v = n.cross(u);
            let base = pos.len() as u32;
            for (su, sv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                pos.push((center + n * h + (u * su + v * sv) * h).to_array());
                nrm.push(n.to_array());
                col.push([c[0], c[1], c[2], 1.0]);
            }
            idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx));
    super::hollows::shade_hollows(&mut [&mut mesh], size, false);
    mesh
}

/// Tuyau creux le long de `path` (m) : `color(le long, angle)` donne la
/// couleur de la paroi (None : un trou), `le long` en mètres depuis le début.
/// Le dedans, sombre, ne se voit que par les trous et les bouts.
pub(crate) fn tube(cells: &mut VoxelShape, size: f32, path: &[Vec3], outer: f32, inner: f32, color: impl Fn(f32, f32) -> Option<[f32; 3]>) {
    const INSIDE: [f32; 3] = [0.006, 0.006, 0.007];
    let lo = path.iter().copied().reduce(Vec3::min).unwrap_or_default() - outer;
    let hi = path.iter().copied().reduce(Vec3::max).unwrap_or_default() + outer;
    let (a, b) = ((lo / size).floor().as_ivec3(), (hi / size).ceil().as_ivec3());
    for z in a.z..=b.z {
        for y in a.y..=b.y {
            for x in a.x..=b.x {
                let cell = IVec3::new(x, y, z);
                let p = cell.as_vec3() * size;
                // le morceau de tuyau le plus proche
                let (mut near, mut from) = ((f32::MAX, 0.0, 0.0), 0.0);
                for (n, w) in path.windows(2).enumerate() {
                    let (d, len) = ((w[1] - w[0]).normalize_or_zero(), w[0].distance(w[1]));
                    let t = (p - w[0]).dot(d);
                    // (bouts coupés net)
                    let ends = (n == 0 && t < 0.0) || (n + 2 == path.len() && t > len);
                    let off = p - (w[0] + d * t.clamp(0.0, len));
                    if !ends && off.length() < near.0 {
                        let u = if d.y.abs() > 0.7 { Vec3::X } else { Vec3::Y };
                        let u = (u - d * d.dot(u)).normalize();
                        near = (off.length(), from + t.clamp(0.0, len), off.dot(d.cross(u)).atan2(off.dot(u)));
                    }
                    from += len;
                }
                if near.0 > outer {
                    continue;
                }
                if near.0 <= inner {
                    // (juste une peau sombre, un peu en retrait des bouts)
                    if near.0 > inner - size * 1.5 || (near.1 > size * 2.0 && near.1 < size * 3.5) || (near.1 < from - size * 2.0 && near.1 > from - size * 3.5) {
                        if near.1 > size * 2.0 && near.1 < from - size * 2.0 {
                            cells.entry(cell).or_insert(INSIDE);
                        }
                    }
                } else if let Some(c) = color(near.1, near.2) {
                    cells.insert(cell, c);
                }
            }
        }
    }
}
