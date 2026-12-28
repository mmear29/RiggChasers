//! Le goudron : la flaque que laisse l'objet « huile » (et le camion), les
//! voitures qu'il noircit et les traces qu'elles sèment ensuite.
//!
//! La glissade commence dès qu'une ROUE touche la flaque (`touches`) ; sa
//! force et sa durée sont dans `player/drive.rs`. Tout le reste est pour
//! l'œil, sans rien en réseau : la forme vient du numéro de la flaque, la même
//! chez tous, et chacun voit lui-même quelles voitures roulent dedans.

use crate::*;
use bevy::pbr::{ExtendedMaterial, MaterialExtension, NotShadowCaster};
use bevy::math::Affine3A;
use bevy::render::mesh::{MeshAabb, VertexAttributeValues};
use bevy::render::render_resource::{AsBindGroup, ShaderRef, ShaderType};

/// Côté d'un morceau de goudron (m)
const CELL: f32 = VOXEL_SIZE;
/// Épaisseur du bord, et du milieu
const THIN: f32 = 0.05;
const THICK: f32 = 0.09;
/// Une trace au sol : sa longueur (m), et combien de dessins de plus en plus
/// troués
const PIECE: f32 = 0.6;
const FADES: usize = 5;
/// ... et de dessins différents à chaque fois, pour ne pas se répéter
const KINDS: usize = 5;
/// Temps que met la flaque à s'étaler, puis à disparaître (s)
const SPREAD: f32 = 0.3;
const DRY: f32 = 0.6;

#[derive(ShaderType, Clone, Copy, Debug)]
pub(crate) struct TarParams {
    amount: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct TarExt {
    #[uniform(100)]
    params: TarParams,
}

impl MaterialExtension for TarExt {
    fn fragment_shader() -> ShaderRef {
        "shaders/goudron.wgsl".into()
    }
}

pub(crate) type TarMaterial = ExtendedMaterial<StandardMaterial, TarExt>;

fn material(amount: f32) -> TarMaterial {
    TarMaterial {
        // (plus lisse, il refléterait le ciel : gris, on ne le verrait plus sur la route)
        base: StandardMaterial { perceptual_roughness: 0.7, reflectance: 0.1, ..default() },
        extension: TarExt { params: TarParams { amount: Vec4::new(amount, TAR_EDGE_GLOW.get(), 0.0, 0.0) } },
    }
}

fn set_amount(materials: &mut Assets<TarMaterial>, handle: &Handle<TarMaterial>, amount: f32) {
    // (renvoyée à la carte graphique seulement si ça se voit)
    let amount = (amount * 40.0).round() / 40.0;
    if materials.get(handle).is_some_and(|m| m.extension.params.amount.x != amount) {
        if let Some(m) = materials.get_mut(handle) {
            m.extension.params.amount.x = amount;
        }
    }
}

// ───────────────────────── Formes ─────────────────────────

/// Un tirage (0 à 1) toujours le même pour les mêmes nombres
fn dice(a: i32, b: i32, seed: u32) -> f32 {
    let n = (a.wrapping_mul(374_761_393)).wrapping_add(b.wrapping_mul(668_265_263)) as u32 ^ seed.wrapping_mul(2_654_435_769);
    let n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    (n ^ (n >> 16)) as f32 / u32::MAX as f32
}

/// Couleurs (linéaires) : le goudron et les deux du bord
struct Colors([Vec3; 3]);

impl Colors {
    fn now() -> Self {
        Colors([&TAR_COLOR, &TAR_EDGE_A, &TAR_EDGE_B].map(|k| k.col().to_linear().to_vec3()))
    }

    fn black(&self, dice: f32) -> Vec3 {
        self.0[0] * (0.7 + 0.7 * dice)
    }

    /// Le bord, irisé : violet, bleu clair, ou violet sombre
    fn edge(&self, dice: f32) -> Vec3 {
        if dice < 0.4 { self.0[1] } else if dice < 0.65 { self.0[2] } else { self.0[1] * 0.22 }
    }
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
    /// Une face, ses coins dans le sens où on la voit de dehors ; `from` :
    /// quantité de goudron à partir de laquelle elle se voit
    fn face(&mut self, q: [Vec3; 4], c: Vec3, edge: bool, from: f32) {
        let n = (q[2] - q[0]).cross(q[3] - q[1]).normalize_or(Vec3::Y);
        let base = self.pos.len() as u32;
        for p in q {
            self.pos.push(p.to_array());
            self.nrm.push(n.to_array());
            self.col.push([c.x, c.y, c.z, 1.0]);
            self.uv.push([edge as u8 as f32, from]);
        }
        self.idx.extend([0, 1, 2, 0, 2, 3].map(|k| base + k));
    }

    /// Un pavé, seulement les faces voulues (+x, -x, +y, -y, +z, -z)
    fn block(&mut self, lo: Vec3, hi: Vec3, sides: [bool; 6], c: Vec3, edge: bool, from: f32) {
        let p = |x: u8, y: u8, z: u8| Vec3::new([lo.x, hi.x][x as usize], [lo.y, hi.y][y as usize], [lo.z, hi.z][z as usize]);
        let faces = [
            [p(1, 0, 0), p(1, 1, 0), p(1, 1, 1), p(1, 0, 1)],
            [p(0, 0, 0), p(0, 0, 1), p(0, 1, 1), p(0, 1, 0)],
            [p(0, 1, 0), p(0, 1, 1), p(1, 1, 1), p(1, 1, 0)],
            [p(0, 0, 0), p(1, 0, 0), p(1, 0, 1), p(0, 0, 1)],
            [p(0, 0, 1), p(1, 0, 1), p(1, 1, 1), p(0, 1, 1)],
            [p(0, 0, 0), p(0, 1, 0), p(1, 1, 0), p(1, 0, 0)],
        ];
        for (q, _) in faces.into_iter().zip(sides).filter(|f| f.1) {
            self.face(q, c, edge, from);
        }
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

/// Les cases d'une flaque et leur profondeur (0 au bord) : un milieu cabossé
/// qui couvre toute la zone où l'on glisse (`radius`), des bras éclaboussés
/// tout autour et des gouttes au bout
fn puddle(id: u32, radius: f32) -> HashMap<IVec2, f32> {
    let mut n = 0;
    let mut roll = |lo: f32, hi: f32| {
        n += 1;
        lo + (hi - lo) * dice(n, 7, id)
    };
    // (centre, rayon) de ronds qui se fondent les uns dans les autres
    let mut rounds = vec![(Vec2::ZERO, radius)];
    for k in 0..5 {
        let a = (k as f32 + roll(-0.35, 0.35)) / 5.0 * TAU;
        rounds.push((Vec2::from_angle(a) * radius * roll(0.55, 0.85), radius * roll(0.25, 0.45)));
    }
    let arms = 9;
    for k in 0..arms {
        let dir = Vec2::from_angle((k as f32 + roll(-0.3, 0.3)) / arms as f32 * TAU);
        let long = radius * roll(1.15, 1.6);
        for t in [0.6, 0.8, 1.0] {
            rounds.push((dir * long * t, radius * (0.29 - 0.17 * t)));
        }
        if roll(0.0, 1.0) < 0.75 {
            rounds.push((dir * long * roll(1.15, 1.25), radius * roll(0.05, 0.09)));
        }
    }
    let far = (radius * 2.2 / CELL).ceil() as i32;
    let mut cells = HashMap::new();
    for i in -far..far {
        for j in -far..far {
            let p = (Vec2::new(i as f32, j as f32) + 0.5) * CELL;
            let sum: f32 = rounds
                .iter()
                .map(|(c, r)| {
                    let q = r * r / (p.distance_squared(*c) + 0.002);
                    q * q * q.sqrt()
                })
                .sum();
            let sum = sum + 0.35 * (dice(i, j, id) - 0.5);
            if sum > 1.0 {
                cells.insert(IVec2::new(i, j), (sum.ln() / 3.2).min(1.0));
            }
        }
    }
    cells
}

/// Hauteur du sol à chaque coin de case
fn corners(cells: &HashMap<IVec2, f32>, height: impl Fn(Vec2) -> f32) -> HashMap<IVec2, f32> {
    let mut at = HashMap::new();
    for c in cells.keys() {
        for d in [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE] {
            at.entry(*c + d).or_insert_with(|| height((*c + d).as_vec2() * CELL));
        }
    }
    at
}

/// Le maillage d'une flaque, posé sur le relief
fn puddle_mesh(id: u32, radius: f32, cells: &HashMap<IVec2, f32>, floor: &HashMap<IVec2, f32>) -> Mesh {
    let colors = Colors::now();
    let mut s = Shape::default();
    let thick = |c: IVec2| cells.get(&c).map(|d| if *d > 0.2 { THICK } else { THIN });
    for (&c, _) in cells {
        let top = thick(c).unwrap_or(THIN);
        let border = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y].iter().any(|d| !cells.contains_key(&(c + *d)));
        let roll = dice(c.x, c.y, id ^ 0x55);
        let edge = border && roll < 0.8;
        let color = if edge { colors.edge(roll / 0.8) } else { colors.black(roll) };
        // (elle s'étale depuis le milieu, et sèche par les bras)
        let from = ((c.as_vec2() + 0.5).length() * CELL / (radius * 2.2)).min(0.9);
        let at = |d: IVec2, up: f32| {
            let k = c + d;
            Vec3::new(k.x as f32 * CELL, floor.get(&k).copied().unwrap_or(0.0) + up, k.y as f32 * CELL)
        };
        let (a, b, e, f) = (IVec2::ZERO, IVec2::Y, IVec2::ONE, IVec2::X);
        s.face([at(a, top), at(b, top), at(e, top), at(f, top)], color, edge, from);
        for (d, p, q) in [(IVec2::X, e, f), (IVec2::NEG_X, a, b), (IVec2::Y, b, e), (IVec2::NEG_Y, f, a)] {
            let next = thick(c + d);
            if next.is_none_or(|n| n < top) {
                let low = next.unwrap_or(-0.05);
                s.face([at(p, top), at(p, low), at(q, low), at(q, top)], color * 0.8, edge, from);
            }
        }
    }
    s.mesh()
}

/// Un morceau de trace de pneu, de plus en plus troué (`n` : `KINDS` dessins par degré)
fn track_mesh(n: usize) -> Mesh {
    let (fade, seed) = (n / KINDS, n as u32 * 3);
    let colors = Colors::now();
    let mut s = Shape::default();
    let (wide, long) = (2, (PIECE / CELL).round() as i32);
    for i in 0..wide {
        for j in 0..long {
            if dice(i, j, seed + 11) < fade as f32 / FADES as f32 * 0.95 {
                continue;
            }
            let roll = dice(i, j, seed + 240);
            let edge = roll < 0.07;
            let c = if edge { colors.edge(roll / 0.07) } else { colors.black(roll) };
            let lo = Vec3::new((i - 1) as f32 * CELL, -0.04, j as f32 * CELL - PIECE * 0.5);
            s.block(lo, lo + Vec3::new(CELL, 0.05, CELL), [true, true, true, false, true, true], c, edge, 0.0);
        }
    }
    s.mesh()
}

/// Ce qui colle à une pièce : une croûte sur ses voxels du bas. `at` place la
/// pièce dans le repère de la voiture ; `blocked` dit si une case (centre,
/// repère de la voiture) est occupée.
fn crust(mesh: &Mesh, original: Option<&DentOriginal>, at: Affine3A, seed: u32, blocked: &dyn Fn(Vec3) -> bool) -> Shape {
    let colors = Colors::now();
    let mut s = Shape::default();
    let e = 0.02;
    for (cell, shift) in voxels_of(mesh, original) {
        let lo = cell.as_vec3() * CELL;
        let mid = lo + CELL * 0.5;
        let p = at.transform_point3(mid);
        let sides = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z].map(|d| !blocked(at.transform_point3(mid + d * CELL)));
        if !sides.contains(&true) {
            continue;
        }
        // (par plaques : beaucoup en bas, presque rien à hauteur de capot)
        let q = p / CELL;
        let patch = 0.5 + 0.5 * (q.x * 0.9 + q.z * 0.75 + seed as f32).sin() * (q.z * 0.5 - q.y * 0.8).cos();
        let more = patch * TAR_BODY.get() - (0.12 + 0.13 * q.y.max(0.0));
        if more <= 0.0 {
            continue;
        }
        let roll = dice(cell.x * 31 + cell.y, cell.z * 17 + cell.y * 7, seed);
        // (le plus haut tombe en premier)
        let from = (0.75 - more * 1.1 + 0.25 * roll).clamp(0.02, 0.95);
        let glint = roll < 0.05;
        let c = if glint { colors.edge(roll / 0.05) } else { colors.black(roll) };
        s.block(lo + shift - e, lo + shift + CELL + e, sides, c, glint, from);
        // coulures
        if sides[3] && roll > 0.7 && p.y > 0.4 {
            let long = 0.1 + 0.6 * (roll - 0.7);
            let top = mid + shift - Vec3::Y * CELL * 0.5;
            let half = Vec3::new(0.04, 0.0, 0.04);
            s.block(top - half - Vec3::Y * long, top + half, [true; 6], colors.black(roll), false, from + 0.03);
        }
    }
    s
}

/// Les voxels d'un maillage, et de combien les chocs les ont déplacés
fn voxels_of(mesh: &Mesh, original: Option<&DentOriginal>) -> HashMap<IVec3, Vec3> {
    let mut out = HashMap::new();
    let (Some(VertexAttributeValues::Float32x3(pos)), Some(idx)) = (mesh.attribute(Mesh::ATTRIBUTE_POSITION), mesh.indices()) else { return out };
    let first = original.map_or(pos, |o| &o.0);
    let idx: Vec<usize> = idx.iter().collect();
    for t in idx.chunks_exact(3) {
        let [Some(a), Some(b), Some(c)] = [0, 1, 2].map(|k| first.get(t[k]).map(|p| Vec3::from(*p))) else { continue };
        let n = (b - a).cross(c - a).normalize_or_zero();
        let mid = (a + b + c) / 3.0;
        let cell = ((mid - n * CELL * 0.5) / CELL).floor().as_ivec3();
        out.entry(cell).or_insert_with(|| t.iter().map(|k| Vec3::from(pos[*k])).sum::<Vec3>() / 3.0 - mid);
    }
    out
}

/// Ce qui colle à une jante : des plaques sur ses deux côtés
fn hub_mesh(radius: f32, half: f32, seed: u32) -> Mesh {
    let colors = Colors::now();
    let mut s = Shape::default();
    let (size, reach) = (CELL * 0.5, radius * 0.72);
    let n = (reach / size).ceil() as i32;
    for y in -n..n {
        for z in -n..n {
            let mid = Vec2::new(y as f32 + 0.5, z as f32 + 0.5) * size;
            let roll = dice(y, z, seed);
            if mid.length() > reach || roll < 0.12 {
                continue;
            }
            let from = (0.15 + 0.8 * dice(z, y, seed + 3)).min(0.95);
            for side in [-1.0_f32, 1.0] {
                let x = side * (half - 0.01);
                let (lo, hi) = (x.min(x + side * 0.025), x.max(x + side * 0.025));
                s.block(
                    Vec3::new(lo, mid.x - size * 0.5, mid.y - size * 0.5),
                    Vec3::new(hi, mid.x + size * 0.5, mid.y + size * 0.5),
                    [side > 0.0, side < 0.0, true, true, true, true],
                    colors.black(roll),
                    false,
                    from,
                );
            }
        }
    }
    s.mesh()
}

// ───────────────────────── La flaque ─────────────────────────

#[derive(Component)]
pub(crate) struct OilVisual {
    pub(crate) id: u32,
    radius: f32,
    cells: HashMap<IVec2, f32>,
    floor: HashMap<IVec2, f32>,
    material: Handle<TarMaterial>,
    age: f32,
    /// Temps depuis qu'elle n'est plus dans la liste (elle sèche)
    gone: f32,
}

/// Une de ces roues touche-t-elle le goudron ? (`see` : la place d'une flaque
/// vue de cette voiture, pour la planète)
fn wheel_in(net: &Net, ground: &Ground, tf: &Transform, model: u8, see: impl Fn(Vec2) -> Vec2) -> bool {
    let near: Vec<Vec2> = net.oil.iter().map(|o| see(o.pos)).filter(|p| p.distance(tf.translation.xz()) < OIL_RADIUS.get() + 4.0).collect();
    !near.is_empty()
        && car_dims(model).wheels.iter().any(|(x, z)| {
            let p = tf.transform_point(Vec3::new(*x, 0.0, *z));
            // (ni en l'air, ni sur le plateau du camion)
            near.iter().any(|o| o.distance(p.xz()) < OIL_RADIUS.get()) && p.y - ground.fixed_height(p.x, p.z) < 0.35
        })
}

/// La voiture en cours de calcul (`drive_one`) roule-t-elle dans le goudron ?
pub(crate) fn touches(net: &Net, ground: &Ground, tf: &Transform, model: u8) -> bool {
    wheel_in(net, ground, tf, model, crate::sphere::seen)
}

/// Affiche les flaques de la liste synchronisée dans `Net`, et fait sécher
/// celles qui n'y sont plus
pub(crate) fn show_tar(
    mut commands: Commands,
    (net, ground, time): (Res<Net>, Res<Ground>, Res<Time>),
    mut meshes: ResMut<Assets<Mesh>>,
    materials: Option<ResMut<Assets<TarMaterial>>>,
    mut shown: Query<(Entity, &mut OilVisual, &mut Transform, &mut Mesh3d)>,
) {
    let Some(mut materials) = materials else { return };
    let dt = time.delta_secs();
    let mut seen: HashSet<u32> = HashSet::new();
    for (entity, mut v, mut tf, mut mesh) in &mut shown {
        let before = v.age;
        v.age += dt;
        let there = net.oil.iter().find(|o| o.id == v.id);
        if let Some(o) = there {
            seen.insert(v.id);
            (tf.translation.x, tf.translation.z) = (o.pos.x, o.pos.y);
        } else {
            v.gone += dt;
            if v.gone > DRY {
                commands.entity(entity).despawn_recursive();
                continue;
            }
        }
        set_amount(&mut materials, &v.material, (v.age / SPREAD).min(1.0) * (1.0 - v.gone / DRY));
        // le sol s'est creusé dessous : elle le suit
        if (before / 0.4).floor() != (v.age / 0.4).floor() {
            let at = *tf;
            let floor = corners(&v.cells, |p| height_from(&ground, &at, p));
            if floor.iter().any(|(k, h)| v.floor.get(k).is_none_or(|old| (old - h).abs() > 0.02)) {
                mesh.0 = meshes.add(puddle_mesh(v.id, v.radius, &v.cells, &floor));
                v.floor = floor;
            }
        }
    }
    for o in net.oil.iter().filter(|o| !seen.contains(&o.id)) {
        let radius = OIL_RADIUS.get();
        let cells = puddle(o.id, radius);
        let tf = Transform::from_xyz(o.pos.x, 0.0, o.pos.y);
        let floor = corners(&cells, |p| height_from(&ground, &tf, p));
        let material = materials.add(material(0.0));
        commands.spawn((
            Mesh3d(meshes.add(puddle_mesh(o.id, radius, &cells, &floor))),
            MeshMaterial3d(material.clone()),
            tf,
            NotShadowCaster,
            OilVisual { id: o.id, radius, cells, floor, material, age: 0.0, gone: 0.0 },
        ));
    }
}

fn height_from(ground: &Ground, tf: &Transform, p: Vec2) -> f32 {
    let w = tf.transform_point(Vec3::new(p.x, 0.0, p.y));
    ground.fixed_height(w.x, w.z)
}

// ───────────────────────── Ce qui colle ─────────────────────────

/// Sur chaque voiture, et sur le camion : le goudron ramassé
#[derive(Component, Default)]
pub(crate) struct Tar {
    /// Temps (s) avant d'être propre
    left: f32,
    /// Croûtes : (entité, pièce qu'elle suit, place du maillage sous la pièce)
    coats: Vec<(Entity, Entity, Affine3A)>,
    hubs: Vec<Entity>,
    material: Option<Handle<TarMaterial>>,
    /// Cabossée depuis : la croûte est à refaire
    stale: bool,
    wait: f32,
    /// Chemin (m) depuis la dernière trace posée
    rolled: f32,
    /// Traces déjà posées
    laid: i32,
}

impl Tar {
    /// Ce qui reste collé, de 0 à 1 : tout pendant un moment, puis ça s'en va
    pub(crate) fn amount(&self) -> f32 {
        (self.left / TAR_STICK_TIME.get().max(0.1) / 0.6).clamp(0.0, 1.0)
    }
}

#[derive(Component)]
pub(crate) struct TarCoat;

/// Traces au sol, de plus en plus trouées
#[derive(Default)]
pub(crate) struct Tracks(Option<(Vec<Handle<Mesh>>, Handle<TarMaterial>)>);

type TarCar<'a> = (Entity, &'a Transform, &'a CarModel, Option<&'a VehicleBody>, Option<&'a RemoteMotion>, &'a mut Tar);

/// Une voiture passe dans une flaque : elle se couvre de goudron, sème des
/// traces derrière elle, puis redevient propre
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn stick_tar(
    mut commands: Commands,
    (net, ground, time): (Res<Net>, Res<Ground>, Res<Time>),
    mut cars: Query<TarCar, (Without<Truck>, Without<TarCoat>)>,
    mut trucks: Query<(Entity, &Truck, &mut Tar)>,
    parts: Query<(&CarPart, &Parent)>,
    children: Query<&Children>,
    (spots, shapes): (Query<&Transform, Without<TarCoat>>, Shapes),
    mut coats: Query<&mut Transform, With<TarCoat>>,
    wheels: Query<(Entity, &WheelRot, &Parent)>,
    mut meshes: ResMut<Assets<Mesh>>,
    materials: Option<ResMut<Assets<TarMaterial>>>,
    (mut hits, mut blasts): (EventReader<VehicleImpact>, EventReader<RocketHit>),
    mut tracks: Local<Tracks>,
) {
    let Some(mut materials) = materials else { return };
    let dt = time.delta_secs();
    let hurt: HashSet<Entity> = hits.read().map(|h| h.entity).chain(blasts.read().map(|b| b.entity)).collect();
    for (car, tf, model, body, motion, mut tar) in &mut cars {
        let view = crate::sphere::around(tf.translation.xz());
        if TAR_STICK_TIME.get() > 0.0 && wheel_in(&net, &ground, tf, model.0, |p| view.see(p)) {
            tar.left = TAR_STICK_TIME.get();
        }
        if tar.left <= 0.0 {
            continue;
        }
        // (voiture remise à neuf : ses pièces ont été refaites, propres)
        if tar.hubs.iter().any(|h| coats.get(*h).is_err()) {
            *tar = Tar { material: tar.material.take(), ..default() };
            continue;
        }
        tar.left -= dt;
        tar.wait -= dt;
        tar.stale |= hurt.contains(&car);
        if tar.left <= 0.0 || (tar.stale && tar.wait <= 0.0) {
            for (e, ..) in std::mem::take(&mut tar.coats) {
                if coats.contains(e) {
                    commands.entity(e).despawn();
                }
            }
        }
        if tar.left <= 0.0 {
            clean_hubs(&mut commands, &mut tar);
            continue;
        }
        let shell = tar.material.get_or_insert_with(|| materials.add(material(1.0))).clone();
        set_amount(&mut materials, &shell, tar.amount());
        if tar.hubs.is_empty() {
            tar_hubs(&mut commands, car, &shell, &wheels, &children, &shapes, &mut meshes, &mut tar);
            tar.stale = true;
            tar.wait = 0.0;
        }
        if tar.stale && tar.wait <= 0.0 {
            (tar.stale, tar.wait) = (false, 0.4);
            tar.coats = coat(&mut commands, car, &shell, &parts, &children, &spots, &shapes, &mut meshes);
        }
        // la croûte suit sa pièce (capot, portes) et part avec elle
        tar.coats.retain(|(e, part, under)| {
            let held = parts.get(*part).is_ok_and(|(_, p)| p.get() == car);
            if !held {
                commands.entity(*e).despawn();
            } else if let (Ok(mut at), Ok(p)) = (coats.get_mut(*e), spots.get(*part)) {
                *at = Transform::from_matrix(Mat4::from(p.compute_affine() * *under));
            }
            held
        });
        // traces au sol
        let vel = body.map(|b| b.vel.xz()).or(motion.map(|m| m.vel)).unwrap_or(Vec2::ZERO);
        tar.rolled = (tar.rolled + vel.length() * dt).min(PIECE * 6.0);
        let way = vel.normalize_or_zero();
        while tar.rolled >= PIECE {
            tar.rolled -= PIECE;
            if way == Vec2::ZERO || TAR_TRACK_TIME.get() <= 0.0 {
                continue;
            }
            let fade = ((1.0 - tar.left / TAR_STICK_TIME.get().max(0.1)) * FADES as f32) as usize;
            let (shapes, mat) = tracks.0.get_or_insert_with(|| ((0..FADES * KINDS).map(|k| meshes.add(track_mesh(k))).collect(), materials.add(material(1.0))));
            for (x, z) in &car_dims(model.0).wheels[2..] {
                let p = tf.transform_point(Vec3::new(*x, 0.0, *z));
                let at = p.xz() - way * tar.rolled;
                if (p.y - ground.fixed_height(p.x, p.z)).abs() > 0.2 {
                    continue; // en l'air, ou sur le camion
                }
                tar.laid = tar.laid.wrapping_add(1);
                let kind = (dice(tar.laid, 3, car.index()) * KINDS as f32) as usize % KINDS;
                let height = |d: f32| ground.fixed_height(at.x + way.x * d, at.y + way.y * d);
                let (back, front) = (height(-PIECE * 0.5), height(PIECE * 0.5));
                commands.spawn((
                    Mesh3d(shapes[fade.min(FADES - 1) * KINDS + kind].clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_xyz(at.x, (back + front) * 0.5 + 0.03, at.y)
                        .with_rotation(Quat::from_rotation_y(way.x.atan2(way.y)) * Quat::from_rotation_x(-((front - back) / PIECE).atan())),
                    SkidMark { spawned: Instant::now(), life: Duration::from_secs_f32(TAR_TRACK_TIME.get()) },
                    NotShadowCaster,
                    FarCull(&VIEW_DIST_SMALL),
                ));
            }
        }
    }
    // le camion : seulement ses roues
    for (truck, state, mut tar) in &mut trucks {
        if state.oil_time > 0.0 && TAR_STICK_TIME.get() > 0.0 {
            tar.left = TAR_STICK_TIME.get();
        }
        if tar.left <= 0.0 {
            continue;
        }
        tar.left -= dt;
        if tar.left <= 0.0 {
            clean_hubs(&mut commands, &mut tar);
            continue;
        }
        let shell = tar.material.get_or_insert_with(|| materials.add(material(1.0))).clone();
        set_amount(&mut materials, &shell, tar.amount());
        if tar.hubs.is_empty() {
            tar_hubs(&mut commands, truck, &shell, &wheels, &children, &shapes, &mut meshes, &mut tar);
        }
    }
}

fn clean_hubs(commands: &mut Commands, tar: &mut Tar) {
    for e in tar.hubs.drain(..) {
        if let Some(c) = commands.get_entity(e) {
            c.despawn_recursive();
        }
    }
}

type Shapes<'w, 's> = Query<'w, 's, (&'static Mesh3d, Option<&'static DentOriginal>), Without<TarCoat>>;

/// Noircit les jantes de ce véhicule
#[allow(clippy::too_many_arguments)]
fn tar_hubs(
    commands: &mut Commands,
    vehicle: Entity,
    shell: &Handle<TarMaterial>,
    wheels: &Query<(Entity, &WheelRot, &Parent)>,
    children: &Query<&Children>,
    shapes: &Shapes,
    meshes: &mut Assets<Mesh>,
    tar: &mut Tar,
) {
    let mut done: Option<Handle<Mesh>> = None;
    for (wheel, rot, _) in wheels.iter().filter(|w| w.2.get() == vehicle) {
        let shape = done.get_or_insert_with(|| {
            // (demi-largeur : le point le plus à l'extérieur de la roue)
            let half = std::iter::once(wheel)
                .chain(children.iter_descendants(wheel))
                .filter_map(|e| meshes.get(&shapes.get(e).ok()?.0 .0)?.compute_aabb())
                .map(|b| b.center.x.abs() + b.half_extents.x)
                .filter(|x| *x < rot.radius)
                .fold(0.14, f32::max);
            meshes.add(hub_mesh(rot.radius, half, vehicle.index()))
        });
        let hub = commands.spawn((Mesh3d(shape.clone()), MeshMaterial3d(shell.clone()), Transform::default(), NotShadowCaster, TarCoat)).id();
        commands.entity(wheel).add_child(hub);
        tar.hubs.push(hub);
    }
}

/// Fabrique les croûtes des pièces d'une voiture : (entité, pièce, place du
/// maillage sous la pièce). Enfants de la VOITURE, pas des pièces : le code des
/// dégâts, qui cabosse et arrache tout ce qui est sous une pièce, les ignore.
#[allow(clippy::too_many_arguments)]
fn coat(
    commands: &mut Commands,
    car: Entity,
    shell: &Handle<TarMaterial>,
    parts: &Query<(&CarPart, &Parent)>,
    children: &Query<&Children>,
    spots: &Query<&Transform, Without<TarCoat>>,
    shapes: &Shapes,
    meshes: &mut Assets<Mesh>,
) -> Vec<(Entity, Entity, Affine3A)> {
    // (pièce, maillage, place sous la pièce, verre)
    let mut found = Vec::new();
    for part in children.get(car).into_iter().flatten() {
        let Ok((kind, _)) = parts.get(*part) else { continue };
        let mut todo = vec![(*part, Affine3A::IDENTITY)];
        while let Some((e, at)) = todo.pop() {
            if let Ok((mesh, original)) = shapes.get(e) {
                found.push((*part, mesh.0.clone(), original, at, is_glass(kind.kind)));
            }
            for c in children.get(e).into_iter().flatten() {
                if let Ok(t) = spots.get(*c) {
                    todo.push((*c, at * t.compute_affine()));
                }
            }
        }
    }
    let place = |part: Entity, under: Affine3A| spots.get(part).map_or(under, |t| t.compute_affine() * under);
    let key = |p: Vec3| (p / CELL * 2.0).round().as_ivec3();
    let mut full: HashSet<IVec3> = HashSet::new();
    for (part, mesh, original, under, _) in &found {
        let Some(m) = meshes.get(mesh) else { continue };
        let at = place(*part, *under);
        full.extend(voxels_of(m, *original).keys().map(|c| key(at.transform_point3((c.as_vec3() + 0.5) * CELL))));
    }
    let mut out = Vec::new();
    for (part, mesh, original, under, glass) in found {
        let Some(m) = meshes.get(&mesh).filter(|_| !glass) else { continue };
        let at = place(part, under);
        let s = crust(m, original, at, car.index(), &|p| full.contains(&key(p)));
        if s.idx.is_empty() {
            continue;
        }
        let shape = meshes.add(s.mesh());
        let e = commands.spawn((Mesh3d(shape), MeshMaterial3d(shell.clone()), Transform::from_matrix(Mat4::from(at)), NotShadowCaster, TarCoat)).id();
        commands.entity(car).add_child(e);
        out.push((e, part, under));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le dessin couvre toute la zone où l'on glisse, et ne va pas trop loin
    #[test]
    fn puddles_cover_the_slippery_part() {
        for radius in [0.8, 1.8, 4.0] {
            for id in 0..12 {
                let cells = puddle(id, radius);
                let far = (radius * 0.93 / CELL) as i32;
                for i in -far..far {
                    for j in -far..far {
                        let p = (Vec2::new(i as f32, j as f32) + 0.5) * CELL;
                        assert!(p.length() > radius * 0.93 || cells.contains_key(&IVec2::new(i, j)), "trou en {p} (flaque {id}, {radius} m)");
                    }
                }
                assert!(cells.keys().all(|c| c.as_vec2().length() * CELL < radius * 2.25 + 0.3));
                // difforme : des bras bien au-delà du milieu
                let splashes = cells.keys().filter(|c| c.as_vec2().length() * CELL > radius * 1.3).count();
                assert!(splashes as f32 > radius * 4.0, "{splashes} cases d'éclaboussures (flaque {id}, {radius} m)");
            }
        }
        assert_ne!(puddle(1, 1.8).len(), puddle(2, 1.8).len());
    }

    /// Toutes les faces regardent vers le dehors
    #[test]
    fn blocks_face_outwards() {
        let mut s = Shape::default();
        s.block(Vec3::splat(-1.0), Vec3::ONE, [true; 6], Vec3::ONE, false, 0.0);
        for (p, n) in s.pos.iter().zip(&s.nrm) {
            assert!(Vec3::from(*p).dot(Vec3::from(*n)) > 0.9);
        }
        let cells = puddle(3, 1.8);
        let m = puddle_mesh(3, 1.8, &cells, &corners(&cells, |_| 0.0));
        let Some(VertexAttributeValues::Float32x3(n)) = m.attribute(Mesh::ATTRIBUTE_NORMAL) else { panic!() };
        assert!(n.iter().all(|n| n[1] > -0.01) && n.iter().filter(|n| n[1] > 0.9).count() == cells.len() * 4);
    }

    /// La croûte colle au bas de la caisse, sans en faire le tour jusqu'au toit
    #[test]
    fn crust_stays_low() {
        let mesh = subdivided_box(Vec3::new(1.8, 1.8, 3.6), 12);
        let at = Affine3A::from_translation(Vec3::Y * 1.2);
        let s = crust(&mesh, None, at, 1, &|_| false);
        assert!(!s.idx.is_empty());
        assert!(s.pos.iter().all(|p| p[1] + 1.2 < 1.2 && p[0].abs() < 0.93));
    }
}
