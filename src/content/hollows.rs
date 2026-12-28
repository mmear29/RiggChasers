//! Ombres des creux, calculées d'avance (option graphique « Ombres des
//! creux ») : les angles rentrants, passages de roues et dessous d'un modèle
//! en voxels reçoivent moins de lumière.
//!
//! Le calcul se fait une seule fois, quand le modèle arrive : pour chaque
//! coin de voxel, on regarde ce qui bouche la vue tout autour. Le résultat
//! (1 : à découvert) est gardé dans la transparence de la couleur du sommet,
//! dont une matière opaque ne se sert pas. C'est `pbr_fragment`, un programme
//! de Bevy modifié au lancement (fx/halo.rs), qui assombrit : le coût à
//! l'image est presque nul, et l'option se coupe sans rien recalculer.

use crate::*;
use bevy::render::mesh::VertexAttributeValues;

/// Jusqu'où un voisin fait de l'ombre, en demi-voxels
const REACH: usize = 14;
const RAYS: usize = 20;
/// Sommets d'une face cachée entre deux voxels (vue si l'un est arraché)
const INSIDE: f32 = 0.6;
/// En dessous, le programme de la carte graphique ne va pas plus loin
const DARKEST: f32 = 0.2;

/// Cases pleines autour d'un modèle
struct Filled {
    lo: Vec3,
    size: f32,
    dims: IVec3,
    cells: Vec<bool>,
}

impl Filled {
    fn index(&self, p: Vec3) -> Option<usize> {
        let c = ((p - self.lo) / self.size).floor().as_ivec3();
        (c.cmpge(IVec3::ZERO).all() && c.cmplt(self.dims).all()).then(|| ((c.z * self.dims.y + c.y) * self.dims.x + c.x) as usize)
    }
    fn at(&self, p: Vec3) -> bool {
        self.index(p).is_some_and(|i| self.cells[i])
    }
}

/// Triangles d'un maillage : numéros des sommets
fn triangles(mesh: &Mesh) -> Vec<[usize; 3]> {
    let list: Vec<usize> = match mesh.indices() {
        Some(i) => i.iter().collect(),
        None => (0..mesh.count_vertices()).collect(),
    };
    list.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect()
}

fn vectors(mesh: &Mesh, id: bevy::render::mesh::MeshVertexAttribute) -> &[[f32; 3]] {
    match mesh.attribute(id) {
        Some(VertexAttributeValues::Float32x3(v)) => v,
        _ => &[],
    }
}

/// Directions réparties autour d'une normale, plus serrées vers elle
fn rays(n: Vec3) -> [Vec3; RAYS] {
    let (a, b) = n.any_orthonormal_pair();
    std::array::from_fn(|k| {
        let up = 1.0 - (k as f32 + 0.5) / RAYS as f32;
        let (s, c) = (k as f32 * 2.399_963 + 0.37).sin_cos();
        let flat = (1.0 - up).sqrt();
        n * up.sqrt() + (a * c + b * s) * flat
    })
}

/// Calcule les ombres des creux d'un modèle fait de cubes de `size` mètres,
/// peut-être en plusieurs maillages (un par matière). `floor` : le sol est à
/// la hauteur 0, il fait de l'ombre au bas du modèle.
pub(crate) fn shade_hollows(meshes: &mut [&mut Mesh], size: f32, floor: bool) {
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for m in meshes.iter() {
        for p in vectors(m, Mesh::ATTRIBUTE_POSITION) {
            (lo, hi) = (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p)));
        }
    }
    let dims = ((hi - lo) / size).ceil().as_ivec3() + 1;
    if lo.x > hi.x || dims.max_element() > 400 {
        return;
    }
    let mut full = Filled { lo, size, dims, cells: vec![false; (dims.x * dims.y * dims.z) as usize] };
    // derrière chaque face, il y a un voxel
    for m in meshes.iter() {
        let (pos, nrm) = (vectors(m, Mesh::ATTRIBUTE_POSITION), vectors(m, Mesh::ATTRIBUTE_NORMAL));
        if nrm.len() != pos.len() {
            continue;
        }
        for t in triangles(m) {
            let n = Vec3::from(nrm[t[0]]);
            if n.abs().max_element() < 0.99 {
                continue;
            }
            let q = t.map(|i| Vec3::from(pos[i]));
            let (u, v) = n.any_orthonormal_pair();
            let flat = q.map(|p| Vec2::new((p - lo).dot(u), (p - lo).dot(v)));
            let (a, b) = (flat[0].min(flat[1]).min(flat[2]) / size, flat[0].max(flat[1]).max(flat[2]) / size);
            let area = (flat[1] - flat[0]).perp_dot(flat[2] - flat[0]);
            for j in (a.y + 0.01).floor() as i32..(b.y - 0.01).ceil() as i32 {
                for i in (a.x + 0.01).floor() as i32..(b.x - 0.01).ceil() as i32 {
                    let p = (Vec2::new(i as f32, j as f32) + 0.5) * size;
                    let inside = (0..3).all(|k| (flat[(k + 1) % 3] - flat[k]).perp_dot(p - flat[k]) * area.signum() > -area.abs() * 0.01);
                    if inside {
                        let at = lo + u * p.x + v * p.y + n * ((q[0] - lo).dot(n) - size * 0.5);
                        if let Some(k) = full.index(at) {
                            full.cells[k] = true;
                        }
                    }
                }
            }
        }
    }
    // (les six directions d'un voxel, calculées une fois)
    let mut known: Vec<(Vec3, [Vec3; RAYS])> = Vec::new();
    for m in meshes.iter_mut() {
        let (pos, nrm) = (vectors(m, Mesh::ATTRIBUTE_POSITION), vectors(m, Mesh::ATTRIBUTE_NORMAL));
        if nrm.len() != pos.len() {
            continue;
        }
        let mut open = vec![1.0_f32; pos.len()];
        let mut hidden = vec![false; pos.len()];
        for t in triangles(m) {
            let q = t.map(|i| Vec3::from(pos[i]));
            // (un quart de la face, pas son milieu : la coupe passe par là)
            let mid = (q[0] + q[1] + q[2]) / 3.0;
            if full.at(mid + Vec3::from(nrm[t[0]]) * (size * 0.5)) {
                t.iter().for_each(|&i| hidden[i] = true);
            }
        }
        for i in 0..pos.len() {
            if hidden[i] {
                open[i] = INSIDE;
                continue;
            }
            let (p, n) = (Vec3::from(pos[i]), Vec3::from(nrm[i]));
            let dirs = match known.iter().find(|(k, _)| k.distance_squared(n) < 1e-4) {
                Some((_, d)) => *d,
                None => {
                    known.push((n, rays(n)));
                    known[known.len() - 1].1
                }
            };
            let from = p + n * (size * 0.04);
            let blocked: f32 = dirs
                .iter()
                .map(|d| (0..REACH).find(|k| {
                    let q = from + *d * (size * (0.3 + *k as f32 * 0.5));
                    (floor && q.y < 0.0) || full.at(q)
                }).map_or(0.0, |k| 1.0 - k as f32 / REACH as f32))
                .sum();
            open[i] = (1.0 - blocked / RAYS as f32).max(DARKEST);
        }
        if let Some(VertexAttributeValues::Float32x4(c)) = m.attribute_mut(Mesh::ATTRIBUTE_COLOR) {
            for (c, o) in c.iter_mut().zip(open) {
                // (une couleur transparente garde sa transparence)
                if c[3] > 0.999 {
                    c[3] = o;
                }
            }
        }
    }
}

/// Voitures et camion : leurs modèles viennent de fichiers, on les prépare
/// dès qu'ils arrivent, avant que quiconque les copie ou les repeigne.
/// (Pas la station : ses carrés sont réunis en grandes faces.)
pub(crate) fn shade_loaded_models(mut events: EventReader<AssetEvent<Mesh>>, assets: Res<AssetServer>, meshes: Option<ResMut<Assets<Mesh>>>) {
    let Some(mut meshes) = meshes else { return };
    let mut files: HashMap<String, Vec<AssetId<Mesh>>> = HashMap::new();
    for e in events.read() {
        let AssetEvent::Added { id } = e else { continue };
        let Some(path) = assets.get_path(*id) else { continue };
        let file = path.path().to_string_lossy().replace('\\', "/");
        if file.starts_with("models/") && !file.contains("station") {
            files.entry(file).or_default().push(*id);
        }
    }
    for (file, ids) in files {
        let mut parts: Vec<(AssetId<Mesh>, Mesh)> = ids.into_iter().filter_map(|id| meshes.get(id).cloned().map(|m| (id, m))).collect();
        // (roues et planches ne gardent pas leur place par rapport au sol)
        let floor = !file.contains("_roue") && !file.contains("_rampe");
        shade_hollows(&mut parts.iter_mut().map(|(_, m)| m).collect::<Vec<_>>(), VOXEL_SIZE, floor);
        for (id, m) in parts {
            meshes.insert(id, m);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::voxels::{voxels_mesh, VoxelShape};

    #[test]
    fn a_corner_is_darker_than_an_open_face() {
        // un sol de 9 x 9 cases et un mur au bord
        let mut cells = VoxelShape::default();
        for x in 0..9 {
            for z in 0..9 {
                cells.insert(IVec3::new(x, 0, z), [1.0; 3]);
                if x == 0 {
                    cells.extend((1..6).map(|y| (IVec3::new(0, y, z), [1.0; 3])));
                }
            }
        }
        let mesh = voxels_mesh(&cells, 0.1);
        let Some(VertexAttributeValues::Float32x4(col)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR) else { panic!() };
        let floor = |x: f32| {
            let (pos, nrm) = (vectors(&mesh, Mesh::ATTRIBUTE_POSITION), vectors(&mesh, Mesh::ATTRIBUTE_NORMAL));
            (0..pos.len()).filter(|&i| nrm[i][1] > 0.9 && pos[i][1] < 0.1 && (pos[i][0] - x).abs() < 0.01 && (pos[i][2] - 0.45).abs() < 0.02).map(|i| col[i][3]).next().unwrap()
        };
        assert!(floor(0.05) < 0.75, "contre le mur : {}", floor(0.05));
        assert!(floor(0.05) < floor(0.25) && floor(0.25) < floor(0.85));
        assert!(floor(0.85) > 0.97);
    }
}
