//! Pneus : gomme nuancée, crampons ou rainures en relief, liseré de couleur
//! (Garage), et terre qui s'y colle en roulant puis s'en va sur le dur.
//!
//! Seulement pour l'œil : le pneu dessiné a le rayon et la largeur de la roue
//! d'origine, dont la physique ne change pas. Les modèles `..._roue.glb` ne
//! donnent plus que cette taille : gomme et jante sont remplacées dès que la
//! roue apparaît (`fit_tyres`, jantes dans rims.rs). Le camion garde la sienne. Matière : assets/shaders/pneu.wgsl. Rien en réseau
//! pour la terre : chacun la calcule d'après l'endroit où roule la voiture.

use crate::*;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::render::mesh::VertexAttributeValues;
use bevy::render::render_resource::{AsBindGroup, ShaderRef, ShaderType};
use serde::{Deserialize, Serialize};

/// Dessin de la bande de roulement (champ `tyre` du fichier de la voiture)
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub(crate) enum TyreStyle {
    /// Pavés serrés
    #[default]
    Route,
    /// Gros blocs en quinconce
    Crampons,
    /// Presque lisse : deux rainures
    Slick,
    /// Trois rangées de gros pavés (camion)
    Camion,
}

#[derive(ShaderType, Clone, Copy, Debug, PartialEq)]
pub(crate) struct TyreParams {
    rubber: Vec4,
    stripe: Vec4,
    dirt: Vec4,
    /// Goudron (items/tar.rs) : couleur et quantité
    tar: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct TyreExt {
    #[uniform(100)]
    params: TyreParams,
}

impl MaterialExtension for TyreExt {
    fn fragment_shader() -> ShaderRef {
        "shaders/pneu.wgsl".into()
    }
}

pub(crate) type TyreMaterial = ExtendedMaterial<StandardMaterial, TyreExt>;

/// Sur chaque roue : l'état de son pneu
#[derive(Component)]
pub(crate) struct Tyre {
    material: Handle<TyreMaterial>,
    stripe: Vec4,
    /// Couleur (linéaire) et quantité (0 à 1) de terre
    dirt: Vec3,
    amount: f32,
    spin: f32,
    shown: TyreParams,
}

/// Pneus et jantes déjà fabriqués, partagés entre les roues pareilles
#[derive(Resource, Default)]
pub(crate) struct TyreMeshes {
    /// Camion : le pneu fait d'après son modèle
    truck: HashMap<(AssetId<Mesh>, TyreStyle), Handle<Mesh>>,
    tyres: HashMap<(TyreStyle, [u32; 3]), Handle<Mesh>>,
    rims: HashMap<(u8, [u32; 2], bool), Handle<Mesh>>,
    metal: Option<Handle<StandardMaterial>>,
}

impl TyreMeshes {
    /// Le pneu et la jante `n` d'une roue (rayon `r`, demi-largeur `half`)
    fn wheel(&mut self, meshes: &mut Assets<Mesh>, style: TyreStyle, (r, half): (f32, f32), n: u8, left: bool) -> (Handle<Mesh>, Handle<Mesh>) {
        // (au dixième de millimètre : mêmes roues, même maillage)
        let key = |v: f32| (v * 10_000.0).round() as u32;
        let hole = r * RIMS[n as usize].size;
        let tyre = self.tyres.entry((style, [r, half, hole].map(key))).or_insert_with(|| meshes.add(tyre_around(style, r, half, hole)));
        let rim = self.rims.entry((n, [r, half].map(key), left)).or_insert_with(|| meshes.add(rim_mesh(n, r, half, left)));
        (tyre.clone(), rim.clone())
    }

    fn metal(&mut self, materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
        self.metal.get_or_insert_with(|| materials.add(rim_metal())).clone()
    }
}

// ───────────────────────── Fabrication ─────────────────────────

/// Un tirage (0 à 1) toujours le même pour une même face
fn dice(a: i32, b: i32) -> f32 {
    let n = (a.wrapping_mul(374_761_393)).wrapping_add(b.wrapping_mul(668_265_263)) as u32;
    let n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    (n ^ (n >> 16)) as f32 / u32::MAX as f32
}

#[derive(Default)]
struct Shape {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    col: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}

impl Shape {
    /// Une face, ses coins dans le sens où on la voit de dehors ; `open` :
    /// part de lumière qui y arrive (ombres des creux)
    fn face(&mut self, corners: [Vec3; 4], shade: f32, open: [f32; 4], stripe: bool, soils: f32) {
        let n = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or_zero();
        let base = self.pos.len() as u32;
        for (p, o) in corners.into_iter().zip(open) {
            self.pos.push(p.to_array());
            self.nrm.push(n.to_array());
            self.col.push([shade, shade, shade, o]);
            self.uv.push([stripe as u8 as f32, soils]);
        }
        self.idx.extend([0, 1, 2, 0, 2, 3].map(|k| base + k));
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// Un rang de pavés : largeur (de x0 à x1, en part de la demi-largeur),
/// longueur (part de l'espace entre deux), décalage (part de cet espace)
type Row = (f32, f32, f32, f32);

impl TyreStyle {
    /// Profondeur des sculptures (m), pavés par tour pour un rayon de 1 m, rangs
    fn tread(self) -> (f32, f32, &'static [Row]) {
        match self {
            TyreStyle::Route => (0.035, 42.0, &[(-1.0, -0.4, 0.78, 0.0), (-0.3, 0.3, 0.78, 0.5), (0.4, 1.0, 0.78, 0.0)]),
            TyreStyle::Crampons => (0.075, 20.0, &[(-1.0, 0.12, 0.56, 0.0), (-0.12, 1.0, 0.56, 0.5)]),
            TyreStyle::Slick => (0.022, 54.0, &[(-1.0, -0.46, 1.0, 0.0), (-0.34, 0.34, 1.0, 0.0), (0.46, 1.0, 1.0, 0.0)]),
            TyreStyle::Camion => (0.06, 24.0, &[(-1.0, -0.42, 0.68, 0.0), (-0.32, 0.32, 0.68, 0.5), (0.42, 1.0, 0.68, 0.0)]),
        }
    }
}

/// La place de la jante, au milieu du flanc
enum Hub<'a> {
    /// Un trou rond de ce rayon (jantes de rims.rs)
    Round(f32),
    /// Les cases où est la jante d'un modèle (camion)
    Cells(&'a dyn Fn(f32, f32) -> bool),
}

/// Le pneu d'une roue couchée sur l'axe x : rayon `r`, demi-largeur `half`.
/// `hub` : là où est la jante, laissée libre.
fn tyre_shape(style: TyreStyle, r: f32, half: f32, hub: Hub) -> Shape {
    let mut s = Shape::default();
    let (depth, per_turn, rows) = style.tread();
    let count = (r / 0.075).round().max(4.0) as i32;
    let cell = r / count as f32;
    let under = r - depth;
    // ── Flancs, en voxels deux fois plus fins que ceux de la voiture ──
    let middle = |k: i32| (k as f32 + 0.5) * cell;
    let mut rim = if let Hub::Round(d) = hub { d } else { 0.0 };
    let free = |y: i32, z: i32| match hub {
        Hub::Round(d) => (middle(y).abs() + cell * 0.5).hypot(middle(z).abs() + cell * 0.5) <= d,
        Hub::Cells(f) => f(middle(y), middle(z)),
    };
    for y in -count..count {
        for z in -count..count {
            if free(y, z) && matches!(hub, Hub::Cells(_)) {
                rim = rim.max(middle(y).hypot(middle(z)));
            }
        }
    }
    let line = rim + (under - rim) * 0.55;
    for y in -count..count {
        for z in -count..count {
            let (cy, cz) = (middle(y), middle(z));
            let d = cy.hypot(cz);
            // (aucun coin ne dépasse de la roue)
            if (cy.abs() + cell * 0.5).hypot(cz.abs() + cell * 0.5) > r || d > under || free(y, z) {
                continue;
            }
            let stripe = (d - line).abs() < cell * 0.6;
            // (le bas du flanc, près de la jante, se salit en dernier)
            let far = ((d - rim) / (under - rim).max(0.01)).clamp(0.0, 1.0);
            let shade = 0.82 + 0.36 * dice(y * 31 + 7, z);
            let soils = (0.85 - 0.45 * far + 0.7 * (dice(z * 17 + 3, y) - 0.5)).clamp(0.08, 1.2);
            let open = |y: f32, z: f32| 1.0 - 0.45 * (1.0 - ((y.hypot(z) - rim) / (cell * 1.5)).clamp(0.0, 1.0));
            let (a, b) = ((cy - cell * 0.5, cz - cell * 0.5), (cy + cell * 0.5, cz + cell * 0.5));
            for x in [-half, half] {
                let mut q = [Vec3::new(x, a.0, a.1), Vec3::new(x, b.0, a.1), Vec3::new(x, b.0, b.1), Vec3::new(x, a.0, b.1)];
                if let Hub::Round(hole) = hub {
                    // (carré coupé en partant du coin le plus près du milieu,
                    // sinon une moitié se retourne au bord du trou)
                    let near = (0..4).min_by(|&i, &j| q[i].length_squared().total_cmp(&q[j].length_squared())).unwrap_or(0);
                    q.rotate_left(near);
                    // (les coins tombés dans le trou reviennent sur son bord)
                    for p in &mut q {
                        let out = (hole / p.y.hypot(p.z).max(0.001)).max(1.0);
                        (p.y, p.z) = (p.y * out, p.z * out);
                    }
                }
                if x < 0.0 {
                    q.swap(1, 3);
                }
                s.face(q, shade, q.map(|p| open(p.y, p.z)), stripe, soils);
            }
        }
    }
    // ── Fond des sculptures, tout autour ──
    let at = |x: f32, a: f32, d: f32| Vec3::new(x, a.sin() * d, a.cos() * d);
    let sides = 28;
    // (pneu bas : le raccord s'arrête à la jante)
    let foot = (under - cell * 1.6).max(if let Hub::Round(d) = hub { d } else { 0.0 });
    for k in 0..sides {
        let (a, b) = (k as f32 / sides as f32 * TAU, (k + 1) as f32 / sides as f32 * TAU);
        s.face([at(-half, a, under), at(half, a, under), at(half, b, under), at(-half, b, under)], 0.55, [0.7; 4], false, 0.1 + 0.3 * dice(k, 5));
        // (raccord avec les voxels du flanc, en escalier)
        for x in [-half, half] {
            let x = x * 0.985;
            let mut q = [at(x, a, foot), at(x, a, under), at(x, b, under), at(x, b, foot)];
            if x > 0.0 {
                q.swap(1, 3);
            }
            s.face(q, 0.8, [0.85; 4], false, 0.25 + 0.3 * dice(k, 9));
        }
    }
    // ── Pavés ──
    let n = (per_turn * r).round().max(6.0);
    for (row, &(x0, x1, long, shift)) in rows.iter().enumerate() {
        // (à peine plus large que le flanc : jamais deux faces confondues)
        let edge = |x: f32| x * half + if x.abs() > 0.99 { 0.004 * x.signum() } else { 0.0 };
        let (x0, x1) = (edge(x0), edge(x1));
        for k in 0..n as i32 {
            let turn = |t: f32| (k as f32 + shift + t) / n * TAU;
            let (a, b) = (turn(0.5 - long * 0.5), turn(0.5 + long * 0.5));
            // (le milieu d'un pavé plat est plus bas que ses coins : ce sont
            // les coins qui touchent le rayon de la roue)
            let low = under - cell * 0.45;
            let tint = 1.3 + 0.35 * dice(k * 3 + 1, row as i32) + if k % 2 == 0 { 0.08 } else { 0.0 };
            let soils = 0.05 + 0.85 * dice(k, row as i32 * 11 + 2);
            let (al, ah, bl, bh) = ((x0, a, low), (x0, a, r), (x0, b, low), (x0, b, r));
            let p = |c: (f32, f32, f32), right: bool| at(if right { x1 } else { c.0 }, c.1, c.2);
            s.face([p(ah, false), p(ah, true), p(bh, true), p(bh, false)], tint, [1.0; 4], false, soils);
            let deep = [0.55, 0.55, 0.95, 0.95];
            if long < 1.0 {
                s.face([p(al, false), p(al, true), p(ah, true), p(ah, false)], tint * 0.8, deep, false, soils * 0.7);
                s.face([p(bl, true), p(bl, false), p(bh, false), p(bh, true)], tint * 0.8, deep, false, soils * 0.7);
            }
            s.face([p(bl, false), p(al, false), p(ah, false), p(bh, false)], tint * 0.85, deep, false, soils);
            s.face([p(al, true), p(bl, true), p(bh, true), p(ah, true)], tint * 0.85, deep, false, soils);
        }
    }
    s
}

fn floats3(mesh: &Mesh, id: bevy::render::mesh::MeshVertexAttribute) -> &[[f32; 3]] {
    match mesh.attribute(id) {
        Some(VertexAttributeValues::Float32x3(v)) => v,
        _ => &[],
    }
}

/// Triangles d'un maillage tournés vers un côté de la roue (±x)
fn side_faces(mesh: &Mesh) -> Vec<[Vec3; 3]> {
    let (pos, nrm) = (floats3(mesh, Mesh::ATTRIBUTE_POSITION), floats3(mesh, Mesh::ATTRIBUTE_NORMAL));
    let idx: Vec<usize> = mesh.indices().map_or_else(|| (0..pos.len()).collect(), |i| i.iter().collect());
    idx.chunks_exact(3).filter(|t| nrm.get(t[0]).is_some_and(|n| n[0].abs() > 0.9)).map(|t| [0, 1, 2].map(|k| Vec3::from(pos[t[k]]))).collect()
}

/// Ce point (y, z) est-il devant ce triangle ?
fn covers(t: &[Vec3; 3], y: f32, z: f32) -> bool {
    let p = Vec2::new(y, z);
    let c = t.map(|v| Vec2::new(v.y, v.z));
    let s = [0, 1, 2].map(|k| (c[(k + 1) % 3] - c[k]).perp_dot(p - c[k]));
    s.iter().all(|v| *v >= -1e-6) || s.iter().all(|v| *v <= 1e-6)
}

/// Le pneu qui remplace la gomme d'un modèle : `rim` est sa jante
fn tyre_from(style: TyreStyle, rubber: &Mesh, rim: &Mesh) -> Mesh {
    let size = floats3(rubber, Mesh::ATTRIBUTE_POSITION).iter().fold(Vec3::ZERO, |m, p| m.max(Vec3::from(*p).abs()));
    let metal = side_faces(rim);
    let hub = |y: f32, z: f32| metal.iter().any(|t| covers(t, y, z));
    let mut s = tyre_shape(style, size.y, size.x, Hub::Cells(&hub));
    // (le fond d'un moyeu creux est en gomme : on le garde)
    for t in side_faces(rubber) {
        let m = (t[0] + t[1] + t[2]) / 3.0;
        if hub(m.y, m.z) {
            s.face([t[0], t[1], t[2], t[2]], 0.6, [0.8; 4], false, 2.0);
        }
    }
    s.mesh()
}

/// Le pneu autour d'une jante ronde de rayon `rim`
pub(crate) fn tyre_around(style: TyreStyle, r: f32, half: f32, rim: f32) -> Mesh {
    tyre_shape(style, r, half, Hub::Round(rim)).mesh()
}

// ───────────────────────── En jeu ─────────────────────────

fn matte() -> StandardMaterial {
    StandardMaterial { perceptual_roughness: 0.92, reflectance: 0.25, ..default() }
}

/// Change la gomme des roues qui viennent d'apparaître, avant qu'on les voie
#[allow(clippy::type_complexity)]
pub(crate) fn fit_tyres(
    mut commands: Commands,
    added: Query<Entity, (Added<Mesh3d>, With<MeshMaterial3d<StandardMaterial>>)>,
    shapes: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>)>,
    (parents, children): (Query<&Parent>, Query<&Children>),
    wheels: Query<&Transform, With<WheelRot>>,
    cars: Query<(&CarModel, Option<&CarLook>)>,
    mut made: ResMut<TyreMeshes>,
    assets: (Option<ResMut<Assets<Mesh>>>, Option<ResMut<Assets<StandardMaterial>>>, Option<ResMut<Assets<TyreMaterial>>>),
    mut waiting: Local<Vec<Entity>>,
) {
    let (Some(mut meshes), Some(mut materials), Some(mut tyres)) = assets else { return };
    let mut again = Vec::new();
    for e in std::mem::take(&mut *waiting).into_iter().chain(&added) {
        let Some(wheel) = parents.iter_ancestors(e).find(|a| wheels.contains(*a)) else { continue };
        let Ok((mesh, mat)) = shapes.get(e) else { continue };
        let Some(m) = materials.get(&mat.0) else {
            again.push(e);
            continue;
        };
        if m.metallic > 0.5 || m.perceptual_roughness < 0.8 {
            continue; // la jante
        }
        let car = parents.iter_ancestors(e).find_map(|a| cars.get(a).ok());
        let style = car.map_or(TyreStyle::Camion, |(m, _)| car_def(m.0).tyre);
        if let Some((model, look)) = car {
            // (seule la taille de la roue vient du modèle)
            let Some(rubber) = meshes.get(&mesh.0) else {
                again.push(e);
                continue;
            };
            let half = floats3(rubber, Mesh::ATTRIBUTE_POSITION).iter().fold(0.0, |m: f32, p| m.max(p[0].abs()));
            let left = wheels.get(wheel).is_ok_and(|t| t.translation.x < 0.0);
            let (shape, rim) = made.wheel(&mut meshes, style, (car_def(model.0).wheels.radius, half), rim_of(model.0, look), left);
            let metal = made.metal(&mut materials);
            let all: Vec<Entity> = parents.get(e).ok().and_then(|p| children.get(p.get()).ok()).map_or(Vec::new(), |all| all.iter().copied().filter(|c| *c != e).collect());
            let mut rims = all.into_iter().filter(|c| shapes.get(*c).is_ok_and(|s| materials.get(&s.1 .0).is_some_and(|m| m.metallic > 0.5)));
            if let Some(first) = rims.next() {
                commands.entity(first).insert((Mesh3d(rim), MeshMaterial3d(metal)));
            }
            let tyre = new_tyre(&mut tyres, look);
            commands.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().insert((Mesh3d(shape), MeshMaterial3d(tyre.material.clone())));
            commands.entity(wheel).insert(tyre);
            continue;
        }
        let key = (mesh.0.id(), style);
        let shape = match made.truck.get(&key) {
            Some(h) => h.clone(),
            None => {
                let rim = parents.get(e).ok().and_then(|p| children.get(p.get()).ok()).and_then(|all| {
                    all.iter().filter_map(|c| shapes.get(*c).ok()).find(|(_, m)| materials.get(&m.0).is_some_and(|m| m.metallic > 0.5)).map(|s| s.0 .0.clone())
                });
                let new = match (meshes.get(&mesh.0), rim.as_ref().and_then(|r| meshes.get(r))) {
                    (Some(rubber), Some(rim)) => tyre_from(style, rubber, rim),
                    // (modèle pas encore arrivé, ou roue sans jante reconnue :
                    // elle garde sa gomme)
                    (None, _) => {
                        again.push(e);
                        continue;
                    }
                    _ => continue,
                };
                let h = meshes.add(new);
                made.truck.insert(key, h.clone());
                h
            }
        };
        let tyre = new_tyre(&mut tyres, None);
        commands.entity(e).remove::<MeshMaterial3d<StandardMaterial>>().insert((Mesh3d(shape), MeshMaterial3d(tyre.material.clone())));
        commands.entity(wheel).insert(tyre);
    }
    *waiting = again;
}

fn new_tyre(tyres: &mut Assets<TyreMaterial>, look: Option<&CarLook>) -> Tyre {
    let stripe = look.and_then(|l| garage_color(l.tyre)).map_or(Vec4::ZERO, |(_, c)| c.to_linear().to_vec3().extend(1.0));
    let shown = TyreParams { rubber: rubber(), stripe, dirt: Vec4::ZERO, tar: Vec4::ZERO };
    let material = tyres.add(TyreMaterial { base: matte(), extension: TyreExt { params: shown } });
    Tyre { material, stripe, dirt: Vec3::ZERO, amount: 0.0, spin: 0.0, shown }
}

/// Voiture d'origine : ses roues sont faites ici, sans fichier
#[allow(clippy::type_complexity)]
pub(crate) fn fit_plain_wheels(
    mut commands: Commands,
    bare: Query<(Entity, &Parent, &Transform), Added<PlainTyre>>,
    cars: Query<(&CarModel, Option<&CarLook>)>,
    mut made: ResMut<TyreMeshes>,
    assets: (Option<ResMut<Assets<Mesh>>>, Option<ResMut<Assets<StandardMaterial>>>, Option<ResMut<Assets<TyreMaterial>>>),
) {
    let (Some(mut meshes), Some(mut materials), Some(mut tyres)) = assets else { return };
    for (e, parent, tf) in &bare {
        let (model, look) = cars.get(parent.get()).map_or((0, None), |(m, l)| (m.0, l));
        let tyre = new_tyre(&mut tyres, look);
        let (shape, rim) = made.wheel(&mut meshes, car_def(model).tyre, (WHEEL_RADIUS, PLAIN_HALF), rim_of(model, look), tf.translation.x < 0.0);
        let metal = made.metal(&mut materials);
        commands.entity(e).insert((Mesh3d(shape), MeshMaterial3d(tyre.material.clone()), tyre)).with_children(|w| {
            w.spawn((Mesh3d(rim), MeshMaterial3d(metal), Transform::default()));
        });
    }
}

/// Demi-largeur des roues de la voiture d'origine (m)
const PLAIN_HALF: f32 = 0.16;

/// Roue de la voiture d'origine : pneu et jante restent à poser
#[derive(Component)]
pub(crate) struct PlainTyre;

fn rubber() -> Vec4 {
    TYRE_COLOR.col().to_linear().to_vec3().extend(1.0)
}

/// Saleté d'un pneu après avoir roulé `rolled` m : (couleur, quantité).
/// `soils` : parts d'herbe, de dur et de boue sous la roue
fn soiled((dirt, amount): (Vec3, f32), soils: [f32; 3], rolled: f32, (grass, mud): (Vec3, Vec3)) -> (Vec3, f32) {
    // (l'herbe salit moins que la boue)
    let soft = soils[0] * 0.55 + soils[2];
    let most = TYRE_DIRT.get() * (soils[0] * 0.6 + soils[2]).min(1.0);
    let gain = 1.0 - (-rolled * soft / TYRE_DIRT_DISTANCE.get().max(0.1)).exp();
    let color = grass.lerp(mud, soils[2] / (soils[0] + soils[2]).max(0.001));
    let dirt = if amount < 0.01 { color } else { dirt.lerp(color, gain) };
    let amount = if most > amount { amount + (most - amount) * gain } else { amount };
    (dirt, amount * (-rolled * soils[1] / TYRE_CLEAN_DISTANCE.get().max(0.1)).exp())
}

/// La terre se colle aux pneus et s'en va, roue par roue
pub(crate) fn dirty_tyres(
    ground: Res<Ground>,
    mut wheels: Query<(&mut Tyre, &WheelRot, &Transform, &Parent)>,
    vehicles: Query<(&Transform, Option<&Tar>), Without<WheelRot>>,
    tyres: Option<ResMut<Assets<TyreMaterial>>>,
    screen: Res<State<AppState>>,
    ret: Res<SettingsReturn>,
) {
    let Some(mut tyres) = tyres else { return };
    let palette = ground_palette();
    let rubber = rubber();
    let racing = world_running(screen, ret);
    for (mut tyre, wheel, tf, parent) in &mut wheels {
        // (un tour de roue est compté de 0 à 2π)
        let turned = (wheel.spin - tyre.spin + PI).rem_euclid(TAU) - PI;
        tyre.bypass_change_detection().spin = wheel.spin;
        let rolled = turned.abs() * wheel.radius;
        if racing && rolled > 0.001 {
            if let Ok((car, _)) = vehicles.get(parent.get()) {
                let low = car.transform_point(tf.translation) - Vec3::Y * wheel.radius;
                // (en l'air ou sur le camion : rien ne se colle)
                if (low.y - ground.terrain.height(low.x, low.z)).abs() < 0.15 {
                    // herbe : de la terre du chemin, un peu verdie
                    let grass = palette[1].lerp(palette[0], 0.35);
                    let (dirt, amount) = soiled((tyre.dirt, tyre.amount), soil_mix_at(low.xz()), rolled, (grass * 0.7, palette[3] * TYRE_DIRT_SHADE.get()));
                    (tyre.dirt, tyre.amount) = (dirt, amount);
                }
            }
        }
        // (par petits pas : la matière n'est renvoyée que si ça se voit)
        let step = (tyre.amount * 40.0).round() / 40.0;
        let far = tyre.dirt.distance(tyre.shown.dirt.truncate()) > 0.02;
        let dirt = if far || step != tyre.shown.dirt.w { tyre.dirt.extend(step) } else { tyre.shown.dirt };
        let (tarred, color) = vehicles.get(parent.get()).ok().and_then(|v| v.1).map_or((0.0, Vec3::ZERO), |t| (t.amount(), t.paint()));
        let tar = color.extend((tarred * 40.0).round() / 40.0);
        let now = TyreParams { rubber, stripe: tyre.stripe, dirt, tar };
        if now != tyre.shown {
            tyre.shown = now;
            if let Some(m) = tyres.get_mut(&tyre.material) {
                m.extension.params = now;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le pneu ne dépasse jamais de la roue d'origine : rien ne traverse le sol
    #[test]
    fn tyres_keep_their_size() {
        for style in [TyreStyle::Route, TyreStyle::Crampons, TyreStyle::Slick, TyreStyle::Camion] {
            for r in [0.375, 0.45, 0.55, 0.6] {
                let s = tyre_shape(style, r, 0.15, Hub::Round(r * 0.7));
                let far = s.pos.iter().map(|p| p[1].hypot(p[2])).fold(0.0, f32::max);
                assert!((far - r).abs() < 0.001, "{style:?} {r} : {far}");
                assert!(s.pos.iter().all(|p| p[0].abs() <= 0.1545));
                // (la jante reste à découvert)
                assert!(s.pos.iter().all(|p| p[1].hypot(p[2]) > r * 0.7 - 0.001));
                assert!(s.pos.len() < 9000, "{style:?} {r} : {} sommets", s.pos.len());
                // chaque face regarde vers le dehors
                for f in s.idx.chunks_exact(3) {
                    let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(s.pos[f[k] as usize]));
                    let n = Vec3::from(s.nrm[f[0] as usize]);
                    assert!((b - a).cross(c - a).dot(n) > 0.0);
                    if n.x.abs() > 0.9 && a.x.abs() > 0.147 {
                        assert!(n.x * a.x > 0.0, "{style:?} : flanc à l'envers");
                    }
                }
            }
        }
    }

    #[test]
    fn mud_sticks_then_leaves() {
        let (g, m) = (Vec3::new(0.0, 1.0, 0.0), Vec3::new(1.0, 0.0, 0.0));
        let mut t = (Vec3::ZERO, 0.0);
        for _ in 0..400 {
            t = soiled(t, [0.0, 0.0, 1.0], 0.5, (g, m));
        }
        assert!(t.1 > TYRE_DIRT.get() * 0.8 && t.0.distance(m) < 0.05);
        for _ in 0..2000 {
            t = soiled(t, [0.0, 1.0, 0.0], 0.5, (g, m));
        }
        assert!(t.1 < 0.05);
    }
}
