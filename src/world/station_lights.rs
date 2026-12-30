//! La vie de la station essence : enseigne jaune qui scintille, prix et pompes
//! verts, néons du plafond, et vitrine éclairée qui reflète la course.
//!
//! Le modèle Blender ne change pas : les lettres sont repérées dans son
//! maillage et recouvertes, le reste est ajouté devant. Purement visuel.
//!
//! La vitrine est un vrai miroir : une seconde caméra, placée derrière le
//! verre en face de celle du joueur, filme la scène à travers le cadre de la
//! vitre. Elle ne tourne que pour la station la plus proche, quand on voit sa
//! vitrine, et jamais en qualité basse. Le verre est sur la couche d'affichage
//! `GLASS_LAYER`, que cette caméra ignore (il ne peut pas se filmer lui-même).
//!
//! Repère du modèle : x = `a`, y = haut, z = -`b` (la boutique est en z négatif).

use crate::*;
use bevy::image::{ImageSampler, ImageSamplerDescriptor};
use bevy::pbr::{ExtendedMaterial, MaterialExtension, NotShadowCaster, NotShadowReceiver};
use bevy::render::camera::{RenderTarget, SubCameraView};
use bevy::render::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{AsBindGroup, Extent3d, ShaderRef, ShaderType, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::view::RenderLayers;

/// Couche d'affichage des vitrines : vue par le joueur, pas par le miroir
const GLASS_LAYER: usize = 1;
/// La vitre, dans le repère du modèle : x, y, et plan z
const GLASS_X: (f32, f32) = (-3.0, 1.0);
const GLASS_Y: (f32, f32) = (0.7, 2.7);
const GLASS_Z: f32 = -5.48;
/// Couleur des lettres dans le modèle (blanc cassé, linéaire)
const LETTER_PAINT: f32 = 0.7;
/// Les deux écrans du panneau des prix : centre y (x = 6.5, face z = 7.75)
const PRICE_ROWS: [(f32, &str); 2] = [(3.325, "1.89"), (2.575, "1.74")];

// ───────────────────────────── Matières ─────────────────────────────

#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct GlowParams {
    /// Couleur (linéaire) et force : enseigne, vert, néons, vitrine
    sign: Vec4,
    green: Vec4,
    neon: Vec4,
    window: Vec4,
    /// Vitesse et ampleur du scintillement, force des halos
    twinkle: Vec4,
}

/// Lettres, chiffres et halos. UV_0 = (tirage 0..1, sorte : 1 lettre,
/// 2 chiffre, 3 à 6 halo jaune, vert, néon, vitrine) ; UV_1 = distance au
/// bord de la source (0 dessus, 1 au bout du halo)
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct GlowExt {
    #[uniform(100)]
    params: GlowParams,
}

impl MaterialExtension for GlowExt {
    fn fragment_shader() -> ShaderRef {
        "shaders/station.wgsl".into()
    }
}

pub(crate) type GlowMaterial = ExtendedMaterial<StandardMaterial, GlowExt>;

#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct GlassParams {
    /// Lumière de la boutique (linéaire) et sa force
    window: Vec4,
    /// Force du reflet, grain, reflet en marche (0 ou 1)
    mirror: Vec4,
}

/// Le verre de la vitrine. UV_0 = place sur la vitre (0..1)
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct GlassExt {
    #[uniform(100)]
    params: GlassParams,
    #[texture(101)]
    #[sampler(102)]
    reflection: Handle<Image>,
}

impl MaterialExtension for GlassExt {
    fn fragment_shader() -> ShaderRef {
        "shaders/vitrine.wgsl".into()
    }
}

pub(crate) type GlassMaterial = ExtendedMaterial<StandardMaterial, GlassExt>;

fn linear(c: Color, w: f32) -> Vec4 {
    let l = c.to_linear();
    Vec4::new(l.red, l.green, l.blue, w)
}

fn glow_params() -> GlowParams {
    GlowParams {
        sign: linear(STATION_SIGN_COLOR.col(), STATION_SIGN_GLOW.get()),
        green: linear(STATION_GREEN_COLOR.col(), 1.0),
        neon: linear(STATION_NEON_COLOR.col(), 1.0),
        window: linear(STATION_WINDOW_COLOR.col(), 1.0),
        twinkle: Vec4::new(STATION_TWINKLE_SPEED.get(), STATION_TWINKLE.get(), STATION_HALO.get(), 0.0),
    }
}

fn glass_params(on: bool) -> GlassParams {
    GlassParams {
        window: linear(STATION_WINDOW_COLOR.col(), STATION_WINDOW_GLOW.get()),
        mirror: Vec4::new(STATION_MIRROR.get(), STATION_MIRROR_GRAIN.get(), on as u32 as f32, 0.0),
    }
}

// ───────────────────────────── Maillages ─────────────────────────────

/// Des rectangles lumineux
#[derive(Default)]
struct Quads {
    pos: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    edge: Vec<[f32; 2]>,
    index: Vec<u32>,
}

impl Quads {
    /// Rectangle de centre `c` et de demi-côtés `u` et `v` (normale u × v)
    fn quad(&mut self, c: Vec3, u: Vec3, v: Vec3, uv: [f32; 2], edge: [[f32; 2]; 4]) {
        let n = self.pos.len() as u32;
        let normal = u.cross(v).normalize_or_zero();
        for (k, p) in [c - u - v, c + u - v, c + u + v, c - u + v].into_iter().enumerate() {
            self.pos.push(p.into());
            self.normal.push(normal.into());
            self.uv.push(uv);
            self.edge.push(edge[k]);
        }
        self.index.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
    }

    /// Halo autour d'un rectangle : s'efface sur `r` mètres (`over` : aussi
    /// par-dessus le rectangle)
    fn halo(&mut self, c: Vec3, u: Vec3, v: Vec3, r: f32, uv: [f32; 2], over: bool) {
        let (du, dv) = (u.normalize_or_zero(), v.normalize_or_zero());
        for i in -1..=1 {
            for j in -1..=1 {
                if i == 0 && j == 0 && !over {
                    continue;
                }
                let (fi, fj) = (i as f32, j as f32);
                let side = |k: i32, half: Vec3, dir: Vec3| if k == 0 { half } else { dir * r * 0.5 };
                let centre = c + (u + du * r * 0.5) * fi + (v + dv * r * 0.5) * fj;
                // 0 côté source, 1 à l'extérieur
                let at = |k: i32, end: f32| if k == 0 { 0.0 } else { (1.0 + end * k as f32) * 0.5 };
                let e = |a: f32, b: f32| [at(i, a), at(j, b)];
                self.quad(centre, side(i, u, du), side(j, v, dv), uv, [e(-1.0, -1.0), e(1.0, -1.0), e(1.0, 1.0), e(-1.0, 1.0)]);
            }
        }
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normal)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.edge)
            .with_inserted_indices(Indices::U32(self.index))
    }
}

/// Tirage 0..1 toujours identique pour une même case de 25 cm
fn cell_dice(p: Vec3) -> f32 {
    let q = (p * 4.0).floor();
    (q.dot(Vec3::new(12.9898, 78.233, 37.719)).sin() * 43758.547).rem_euclid(1.0)
}

/// Les faces des lettres du toit, prises dans le maillage du modèle (des
/// carrés de 25 cm) : (centre, demi-côtés u et v, normale)
fn sign_faces(model: &Mesh) -> Vec<(Vec3, Vec3, Vec3, Vec3)> {
    let (Some(VertexAttributeValues::Float32x3(pos)), Some(VertexAttributeValues::Float32x3(normals))) =
        (model.attribute(Mesh::ATTRIBUTE_POSITION), model.attribute(Mesh::ATTRIBUTE_NORMAL))
    else {
        return vec![];
    };
    // (les couleurs arrivent en décimaux ou en entiers selon l'export)
    let white = |i: usize| match model.attribute(Mesh::ATTRIBUTE_COLOR) {
        Some(VertexAttributeValues::Float32x4(c)) => c[i][..3].iter().all(|v| *v > LETTER_PAINT),
        Some(VertexAttributeValues::Unorm16x4(c)) => c[i][..3].iter().all(|v| *v as f32 / 65535.0 > LETTER_PAINT),
        Some(VertexAttributeValues::Unorm8x4(c)) => c[i][..3].iter().all(|v| *v as f32 / 255.0 > LETTER_PAINT),
        _ => false,
    };
    let mut faces = vec![];
    for i in (0..pos.len().saturating_sub(3)).step_by(4) {
        if !white(i) {
            continue;
        }
        let p: Vec<Vec3> = pos[i..i + 4].iter().map(|p| Vec3::from(*p)).collect();
        let lo = p.iter().copied().fold(Vec3::MAX, Vec3::min);
        let hi = p.iter().copied().fold(Vec3::MIN, Vec3::max);
        let c = (lo + hi) * 0.5;
        // en relief devant l'auvent (7,25 × 5,25), à la hauteur du bandeau
        let out = (c.x.abs() > 7.26 && c.z.abs() < 5.0) || (c.z.abs() > 5.26 && c.z.abs() < 5.6 && c.x.abs() < 7.0);
        if !out || lo.y < 4.69 || hi.y > 6.5 {
            continue;
        }
        let n = Vec3::from(normals[i]);
        let half = (hi - lo) * 0.5;
        let u = if n.x.abs() > 0.5 { Vec3::Y * half.y } else { Vec3::X * half.x };
        let v = if n.z.abs() > 0.5 { Vec3::Y * half.y } else { Vec3::Z * half.z };
        let (u, v) = if u.cross(v).dot(n) < 0.0 { (v, u) } else { (u, v) };
        faces.push((c, u, v, n));
    }
    faces
}

/// Chiffres de 3 × 5 cases (une ligne par rangée, de haut en bas)
fn digit(c: char) -> [u8; 5] {
    match c {
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [7, 1, 7, 4, 7],
        '3' => [7, 1, 7, 1, 7],
        '4' => [5, 5, 7, 1, 1],
        '5' => [7, 4, 7, 1, 7],
        '6' => [7, 4, 7, 5, 7],
        '7' => [7, 1, 1, 1, 1],
        '8' => [7, 5, 7, 5, 7],
        '9' => [7, 5, 7, 1, 7],
        _ => [0, 0, 0, 0, 2],
    }
}

/// Tout ce qui brille (lettres, chiffres), et les halos autour
fn glow_meshes(model: &Mesh) -> (Mesh, Mesh) {
    let (mut lit, mut halo) = (Quads::default(), Quads::default());
    for (c, u, v, n) in sign_faces(model) {
        // (à un cheveu devant la peinture)
        lit.quad(c + n * 0.004, u, v, [cell_dice(c - n * 0.1), 1.0], [[0.0; 2]; 4]);
        // lueur sur le bandeau vert, autour de chaque case de face
        let front = (n.x.abs() > 0.5 && c.x.abs() > 7.45) || (n.z.abs() > 0.5 && c.z.abs() > 5.45);
        if front {
            halo.halo(c - n * 0.235, u, v, 0.55, [cell_dice(c - n * 0.1), 3.0], true);
        }
    }
    // prix
    for (y, text) in PRICE_ROWS {
        let cell = 0.036;
        // (le point ne prend qu'une colonne)
        let width = text.chars().map(|c| if c == '.' { 2.0 } else { 4.0 }).sum::<f32>() - 1.0;
        let mut x = 6.5 - width * cell * 0.5;
        for ch in text.chars() {
            let (cols, rows) = (if ch == '.' { 1 } else { 3 }, digit(ch));
            for (r, bits) in rows.into_iter().enumerate() {
                for k in 0..cols {
                    let bit = if ch == '.' { 1 } else { 2 - k };
                    if bits >> bit & 1 == 1 {
                        let c = Vec3::new(x + (k as f32 + 0.5) * cell, y + (2.0 - r as f32) * cell, 7.76);
                        lit.quad(c, Vec3::X * cell * 0.46, Vec3::Y * cell * 0.46, [0.5, 2.0], [[0.0; 2]; 4]);
                    }
                }
            }
            x += (cols as f32 + 1.0) * cell;
        }
        halo.halo(Vec3::new(6.5, y, 7.756), Vec3::X * 0.25, Vec3::Y * 0.125, 0.45, [0.5, 4.0], false);
    }
    // écrans des pompes, sur leurs deux faces
    for x in [-2.75, 2.75] {
        for side in [-1.0, 1.0] {
            halo.halo(Vec3::new(x, 1.825, side * 0.506), Vec3::X * 0.25 * side, Vec3::Y * 0.125, 0.4, [0.5, 4.0], true);
        }
    }
    // tubes du plafond (3 m × 50 cm), vus d'en dessous
    for (x, z) in NEONS {
        halo.halo(Vec3::new(x, 4.69, z), Vec3::X * 1.5, Vec3::Z * 0.25, 1.1, [0.5, 5.0], false);
    }
    // vitrine, sur la façade
    let (gx, gy) = ((GLASS_X.0 + GLASS_X.1) * 0.5, (GLASS_Y.0 + GLASS_Y.1) * 0.5);
    halo.halo(Vec3::new(gx, gy, GLASS_Z - 0.262), Vec3::X * 2.0, Vec3::Y, 0.7, [0.5, 6.0], false);
    (lit.mesh(), halo.mesh())
}

/// Taches de lumière au sol, sous les tubes et devant la vitrine : en qualité
/// basse, elles remplacent les lampes, que chaque point du sol autour de la
/// station devait calculer (20 ms par image sur un téléphone)
fn pool_mesh() -> Mesh {
    let mut q = Quads::default();
    let edge = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    for (x, z) in NEONS {
        q.quad(Vec3::new(x, 0.23, z), Vec3::Z * 2.6, Vec3::X * 3.4, [0.5, 7.0], edge);
    }
    let gx = (GLASS_X.0 + GLASS_X.1) * 0.5;
    q.quad(Vec3::new(gx, 0.235, GLASS_Z + 1.9), Vec3::Z * 1.9, Vec3::X * 3.0, [0.5, 8.0], edge);
    q.mesh()
}

/// Les taches de lumière d'une station (qualité basse)
#[derive(Component)]
pub(crate) struct StationPools;

/// Centre des tubes du plafond : un au-dessus de chaque place
const NEONS: [(f32, f32); 4] = [(-3.5, 2.25), (3.5, 2.25), (-3.5, -2.25), (3.5, -2.25)];

/// Le verre. (u va de droite à gauche : c'est le sens de l'image filmée
/// depuis l'autre côté)
fn glass_mesh() -> Mesh {
    let ((x0, x1), (y0, y1)) = (GLASS_X, GLASS_Y);
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[x0, y0, GLASS_Z], [x1, y0, GLASS_Z], [x1, y1, GLASS_Z], [x0, y1, GLASS_Z]])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[1.0, 1.0], [0.0, 1.0], [0.0, 0.0], [1.0, 0.0]])
        .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]))
}

// ───────────────────────────── Toit ─────────────────────────────

/// L'auvent de la station : tout ce qui est au-dessus de cette hauteur, dans
/// cette emprise (demi-longueur, demi-largeur), dans le repère du modèle
const ROOF: (f32, Vec2) = (4.65, Vec2::new(7.6, 5.6));
/// Pareil pour son enseigne et ses halos, qui débordent un peu
const ROOF_GLOW: (f32, Vec2) = (4.0, Vec2::new(8.4, 6.4));

/// Le toit d'une station, à part du reste : il s'efface quand on passe
/// dessous en vue de haut
#[derive(Component)]
pub(crate) struct StationRoof {
    alpha: f32,
}

/// Lettres et halos de l'auvent : cachés quand il s'efface
#[derive(Component)]
pub(crate) struct RoofGlow;

/// Coupe un maillage en deux : ce qui est sous l'auvent, et l'auvent
fn split_roof(model: &Mesh, (low, half): (f32, Vec2)) -> Option<(Mesh, Mesh)> {
    let Some(VertexAttributeValues::Float32x3(at)) = model.attribute(Mesh::ATTRIBUTE_POSITION) else { return None };
    let (mut body, mut roof) = (Vec::new(), Vec::new());
    let all: Vec<usize> = model.indices()?.iter().collect();
    for t in all.chunks_exact(3) {
        let up = t.iter().all(|i| at[*i][1] > low && at[*i][0].abs() < half.x && at[*i][2].abs() < half.y);
        if up { &mut roof } else { &mut body }.extend(t.iter().map(|i| *i as u32));
    }
    let part = |list| model.clone().with_inserted_indices(Indices::U32(list));
    Some((part(body), part(roof)))
}

/// Détache le toit de chaque station dès que son modèle est là
#[allow(clippy::type_complexity)]
pub(crate) fn detach_roofs(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    stations: Query<Entity, (With<StationEntity>, Without<StationRoof>)>,
    children: Query<&Children>,
    mut parts: Query<(&mut Mesh3d, &MeshMaterial3d<StandardMaterial>)>,
    (mut meshes, materials): (ResMut<Assets<Mesh>>, Option<ResMut<Assets<StandardMaterial>>>),
    mut cut: Local<Option<(Handle<Mesh>, Option<(Handle<Mesh>, Handle<Mesh>)>)>>,
) {
    let Some(mut materials) = materials.filter(|_| !stations.is_empty()) else { return };
    let (model, halves) = cut.get_or_insert_with(|| (asset_server.load(GltfAssetLabel::Primitive { mesh: 0, primitive: 0 }.from_asset(STATION_MODEL)), None));
    if halves.is_none() {
        let Some((body, roof)) = meshes.get(&*model).and_then(|m| split_roof(m, ROOF)) else { return };
        *halves = Some((meshes.add(body), meshes.add(roof)));
    }
    let Some((body, roof)) = halves else { return };
    for station in &stations {
        for e in children.iter_descendants(station) {
            let Ok((mut mesh, paint)) = parts.get_mut(e) else { continue };
            if mesh.0.id() != model.id() {
                continue;
            }
            let Some(own) = materials.get(&paint.0).cloned() else { continue };
            mesh.0 = body.clone();
            // (sa matière à lui : les stations ne s'effacent pas toutes ensemble)
            let own = materials.add(own);
            commands.entity(station).insert(StationRoof { alpha: 1.0 }).with_children(|p| {
                p.spawn((Mesh3d(roof.clone()), MeshMaterial3d(own)));
            });
            break;
        }
    }
}

/// Vue de haut : le toit s'efface quand la voiture suivie passe dessous
pub(crate) fn fade_roofs(
    time: Res<Time<Real>>,
    (orbits, views, screen, ret): (Res<crate::camera::CameraOrbits>, Res<Views>, Res<State<AppState>>, Res<SettingsReturn>),
    cars: Query<&Transform, (Or<(With<DrivenCar>, With<RemoteCar>)>, Without<StationRoof>)>,
    mut stations: Query<(&Transform, &mut StationRoof, &Children)>,
    parts: Query<&MeshMaterial3d<StandardMaterial>>,
    mut glows: Query<&mut Visibility, With<RoofGlow>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let Some(mut materials) = materials.filter(|_| !stations.is_empty()) else { return };
    let playing = in_match(screen.get(), &ret);
    let under: Vec<Vec3> = views
        .0
        .iter()
        .enumerate()
        .filter(|(n, _)| playing && orbits.top(*n))
        .filter_map(|(_, w)| if let Watch::Car(e, _) = w { cars.get(*e).ok().map(|t| t.translation) } else { None })
        .collect();
    let k = 1.0 - (-7.0 * time.delta_secs()).exp();
    for (tf, mut roof, children) in &mut stations {
        let back = tf.compute_affine().inverse();
        // (dès que la voiture touche le bord de l'auvent)
        let open = under.iter().map(|p| back.transform_point3(*p)).any(|p| p.y < ROOF.0 && p.x.abs() < ROOF.1.x + 1.0 && p.z.abs() < ROOF.1.y + 1.0);
        let goal = if open { STATION_ROOF_ALPHA.get().clamp(0.0, 1.0) } else { 1.0 };
        if roof.alpha == goal {
            continue;
        }
        let alpha = roof.alpha + (goal - roof.alpha) * k;
        roof.alpha = if (alpha - goal).abs() < 0.005 { goal } else { alpha };
        let mut signs = glows.iter_many_mut(children);
        while let Some(mut v) = signs.fetch_next() {
            v.set_if_neq(if roof.alpha > 0.7 { Visibility::Inherited } else { Visibility::Hidden });
        }
        for m in children.iter().filter_map(|c| parts.get(*c).ok()) {
            if let Some(m) = materials.get_mut(&m.0) {
                m.base_color.set_alpha(roof.alpha);
                m.alpha_mode = if roof.alpha < 1.0 { AlphaMode::Blend } else { AlphaMode::Opaque };
            }
        }
    }
}

// ───────────────────────────── Mise en place ─────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum LampKind {
    Sign,
    Pump,
    Price,
    Neon,
    Window,
}

/// Une lumière de la station
#[derive(Component)]
pub(crate) struct StationLamp(LampKind);

/// Le verre d'une station
#[derive(Component)]
pub(crate) struct StationGlass;

/// Station déjà équipée de ses lumières
#[derive(Component)]
pub(crate) struct StationLit;

/// La caméra du reflet (à exclure des recherches de LA caméra du jeu)
#[derive(Component)]
pub(crate) struct MirrorCamera;

/// Équipe les stations dès que leur modèle est chargé
#[allow(clippy::type_complexity)]
pub(crate) fn light_stations(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    stations: Query<Entity, (With<StationEntity>, Without<StationLit>)>,
    (mut meshes, images): (ResMut<Assets<Mesh>>, Option<ResMut<Assets<Image>>>),
    (mut glows, mut glasses): (ResMut<Assets<GlowMaterial>>, ResMut<Assets<GlassMaterial>>),
    mut model: Local<Option<Handle<Mesh>>>,
) {
    if stations.is_empty() {
        return;
    }
    let Some(mut images) = images else { return };
    let model = model.get_or_insert_with(|| asset_server.load(GltfAssetLabel::Primitive { mesh: 0, primitive: 0 }.from_asset(STATION_MODEL)));
    let Some((lit, halo)) = meshes.get(&*model).map(glow_meshes) else { return };
    let (Some((lit, sign)), Some((halo, aura))) = (split_roof(&lit, ROOF_GLOW), split_roof(&halo, ROOF_GLOW)) else { return };
    let (sign, aura) = (meshes.add(sign), meshes.add(aura));
    let (lit, halo, glass, pools) = (meshes.add(lit), meshes.add(halo), meshes.add(glass_mesh()), meshes.add(pool_mesh()));
    let extension = GlowExt { params: glow_params() };
    let flat = |alpha_mode| StandardMaterial { unlit: true, alpha_mode, ..default() };
    let lit_mat = glows.add(GlowMaterial { base: flat(AlphaMode::Opaque), extension: extension.clone() });
    let halo_mat = glows.add(GlowMaterial { base: flat(AlphaMode::Add), extension });
    // (une image noire par vitrine en attendant le premier reflet)
    for station in &stations {
        let reflection = images.add(mirror_image());
        let glass_mat = glasses.add(GlassMaterial { base: flat(AlphaMode::Opaque), extension: GlassExt { params: glass_params(false), reflection } });
        commands.entity(station).insert(StationLit).with_children(|p| {
            p.spawn((Mesh3d(lit.clone()), MeshMaterial3d(lit_mat.clone()), NotShadowCaster));
            p.spawn((Mesh3d(halo.clone()), MeshMaterial3d(halo_mat.clone()), NotShadowCaster, NotShadowReceiver));
            p.spawn((Mesh3d(sign.clone()), MeshMaterial3d(lit_mat.clone()), NotShadowCaster, RoofGlow));
            p.spawn((Mesh3d(aura.clone()), MeshMaterial3d(halo_mat.clone()), NotShadowCaster, NotShadowReceiver, RoofGlow));
            p.spawn((Mesh3d(pools.clone()), MeshMaterial3d(halo_mat.clone()), NotShadowCaster, NotShadowReceiver, Visibility::Hidden, StationPools));
            p.spawn((Mesh3d(glass.clone()), MeshMaterial3d(glass_mat), NotShadowCaster, RenderLayers::layer(GLASS_LAYER), StationGlass));
            let point = |kind, x, y, z, range| {
                (PointLight { intensity: 0.0, range, radius: 0.1, shadows_enabled: false, ..default() }, Transform::from_xyz(x, y, z), StationLamp(kind))
            };
            // l'enseigne éclaire son bandeau, des quatre côtés
            for (x, z) in [(-3.0, 6.5), (3.0, 6.5), (-3.0, -6.5), (3.0, -6.5), (8.5, 0.0), (-8.5, 0.0)] {
                p.spawn(point(LampKind::Sign, x, 5.4, z, 9.0));
            }
            for x in [-2.75, 2.75] {
                for z in [-0.95, 0.95] {
                    p.spawn(point(LampKind::Pump, x, 1.8, z, 5.0));
                }
            }
            p.spawn(point(LampKind::Price, 6.5, 2.9, 9.4, 8.0));
            let spot = |kind, range, angle: f32, at: Transform| {
                (
                    SpotLight { intensity: 0.0, range, radius: 0.2, outer_angle: angle, inner_angle: angle * 0.5, shadows_enabled: false, ..default() },
                    at,
                    StationLamp(kind),
                )
            };
            for (x, z) in NEONS {
                p.spawn(spot(LampKind::Neon, 9.0, 1.15, Transform::from_xyz(x, 4.65, z).looking_to(Vec3::NEG_Y, Vec3::X)));
            }
            // la lumière de la boutique sort par la vitrine, vers le sol
            p.spawn(spot(LampKind::Window, 11.0, 1.05, Transform::from_xyz(-1.0, 2.2, -5.9).looking_to(Vec3::new(0.0, -0.35, 1.0), Vec3::Y)));
        });
    }
}

/// Puissance des lumières : réglages, scintillement, et rien de loin
pub(crate) fn update_station_lamps(
    time: Res<Time<Real>>,
    graphics: Res<Graphics>,
    cam: Query<&GlobalTransform, (With<Camera3d>, With<PlayerView>, Without<MirrorCamera>)>,
    mut lamps: Query<(&StationLamp, &GlobalTransform, &mut Visibility, Option<&mut PointLight>, Option<&mut SpotLight>), Without<StationPools>>,
    mut pools: Query<&mut Visibility, With<StationPools>>,
    (mut glows, mut last): (ResMut<Assets<GlowMaterial>>, Local<Option<GlowParams>>),
) {
    let params = glow_params();
    if !lamps.is_empty() && last.replace(params) != Some(params) {
        for (_, m) in glows.iter_mut() {
            m.extension.params = params;
        }
    }
    let eyes: Vec<Vec3> = cam.iter().map(|t| t.translation()).collect();
    let low = graphics.low();
    for mut v in &mut pools {
        v.set_if_neq(if low { Visibility::Inherited } else { Visibility::Hidden });
    }
    let t = time.elapsed_secs() * STATION_TWINKLE_SPEED.get();
    for (lamp, at, mut vis, point, spot) in &mut lamps {
        let pos = at.translation();
        let (power, color) = match lamp.0 {
            LampKind::Sign => {
                // le même frémissement que les lettres, chaque lampe à son tour
                let p = pos.x * 1.7 + pos.z * 2.3;
                let shimmer = (t * 2.1 + p).sin() * 0.5 + (t * 5.3 + p * 1.9).sin() * 0.3 + (t * 9.7 + p * 0.6).sin() * 0.2;
                (STATION_SIGN_POWER.get() * (1.0 + 0.45 * STATION_TWINKLE.get() * shimmer).max(0.0), STATION_SIGN_COLOR.col())
            }
            LampKind::Pump => (STATION_GREEN_POWER.get(), STATION_GREEN_COLOR.col()),
            LampKind::Price => (STATION_GREEN_POWER.get() * 2.0, STATION_GREEN_COLOR.col()),
            LampKind::Neon => (STATION_NEON_POWER.get(), STATION_NEON_COLOR.col()),
            LampKind::Window => (STATION_WINDOW_POWER.get(), STATION_WINDOW_COLOR.col()),
        };
        // (qualité basse : aucune, voir `pool_mesh`)
        let on = power > 0.0 && !low && eyes.iter().any(|e| pos.distance(*e) < STATION_LIGHT_DISTANCE.get());
        vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
        // (réglage en millions de lumens, comme les phares)
        if let Some(mut l) = point {
            (l.intensity, l.color) = (power * 1.0e6, color);
        }
        if let Some(mut l) = spot {
            (l.intensity, l.color) = (power * 1.0e6, color);
        }
    }
}

// ───────────────────────────── Reflet ─────────────────────────────

/// Image où la caméra du reflet dessine (deux fois plus large que haute,
/// comme la vitre)
fn mirror_image() -> Image {
    let h = STATION_MIRROR_PIXELS.get().clamp(32.0, 2048.0) as u32;
    let size = Extent3d { width: h * 2, height: h, depth_or_array_layers: 1 };
    let mut img = Image::new_fill(size, TextureDimension::D2, &[0, 0, 0, 255], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    img.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
    img
}

/// Ce que doit filmer la caméra du reflet pour un œil placé en `eye` (repère
/// du modèle) : sa place, l'ouverture, la distance du verre et la découpe
/// qui tombe juste sur le cadre de la vitre. None : l'œil est derrière.
fn mirror_view(eye: Vec3) -> Option<(Vec3, PerspectiveProjection, SubCameraView)> {
    /// Précision de la découpe (points par mètre)
    const UNIT: f32 = 1000.0;
    let d = eye.z - GLASS_Z;
    if d < 0.2 {
        return None;
    }
    // la caméra regarde vers +z : sa droite est -x
    let (left, right) = (eye.x - GLASS_X.1, eye.x - GLASS_X.0);
    let (bottom, top) = (GLASS_Y.0 - eye.y, GLASS_Y.1 - eye.y);
    let half = left.abs().max(right.abs()).max(bottom.abs()).max(top.abs());
    let full = (half * 2.0 * UNIT).ceil().max(1.0);
    let half = full / (2.0 * UNIT);
    let view = SubCameraView {
        full_size: UVec2::splat(full as u32),
        offset: Vec2::new(left + half, half - top) * UNIT,
        size: UVec2::new(((right - left) * UNIT).round() as u32, ((top - bottom) * UNIT).round() as u32),
    };
    let projection = PerspectiveProjection { fov: 2.0 * (half / d).atan(), near: d, far: d + STATION_MIRROR_FAR.get(), ..default() };
    Some((Vec3::new(eye.x, eye.y, GLASS_Z - d), projection, view))
}

/// Place la caméra du reflet derrière la vitrine la plus proche qu'on voit
#[allow(clippy::type_complexity)]
pub(crate) fn update_mirror(
    mut commands: Commands,
    time: Res<Time<Real>>,
    graphics: Res<Graphics>,
    main: Query<(Entity, &Camera, &Transform, Has<RenderLayers>), (With<Camera3d>, With<PlayerView>, Without<MirrorCamera>)>,
    mut mirror: Query<(&mut Camera, &mut Transform, &mut Projection), With<MirrorCamera>>,
    stations: Query<&Transform, (With<StationEntity>, Without<MirrorCamera>, Without<Camera3d>)>,
    glasses: Query<(&Parent, &MeshMaterial3d<GlassMaterial>, &ViewVisibility), With<StationGlass>>,
    (materials, images): (Option<ResMut<Assets<GlassMaterial>>>, Option<ResMut<Assets<Image>>>),
    mut wait: Local<f32>,
) {
    let (Some(mut materials), Some(mut images)) = (materials, images) else { return };
    if glasses.is_empty() {
        for (mut cam, ..) in &mut mirror {
            cam.is_active = false;
        }
        return;
    }
    // les caméras des joueurs voient aussi les vitrines
    for (e, ..) in main.iter().filter(|m| !m.3) {
        commands.entity(e).insert(RenderLayers::from_layers(&[0, GLASS_LAYER]));
    }
    let Ok((mut cam, mut tf, mut proj)) = mirror.get_single_mut() else {
        commands.spawn((Camera3d::default(), Camera { is_active: false, order: -1, ..default() }, RenderLayers::layer(0), MirrorCamera));
        return;
    };
    let wanted = main.iter().any(|m| m.1.is_active) && STATION_MIRROR.get() > 0.0 && !graphics.low();
    let best = glasses
        .iter()
        .filter(|(.., seen)| wanted && seen.get())
        // (un seul reflet à la fois : pour le joueur le plus près d'une vitrine)
        .flat_map(|(parent, mat, _)| main.iter().map(move |m| (parent, mat, m.2)))
        .filter_map(|(parent, mat, main_tf)| {
            let station = *stations.get(parent.get()).ok()?;
            let eye = station.compute_affine().inverse().transform_point3(main_tf.translation);
            // (vue de haut : la vitre est sur la tranche, rien à y voir)
            if eye.y > 14.0 {
                return None;
            }
            let far = eye.distance(Vec3::new(-1.0, 1.7, GLASS_Z));
            let view = mirror_view(eye).filter(|_| far < STATION_MIRROR_DISTANCE.get())?;
            Some((far, station, view, mat.id()))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    // les réglages, et quelle vitrine reflète
    let chosen = best.as_ref().map(|b| b.3);
    let pixels = STATION_MIRROR_PIXELS.get().clamp(32.0, 2048.0) as u32;
    let mut target = None;
    for (_, mat, _) in &glasses {
        let on = chosen == Some(mat.id());
        let params = glass_params(on);
        let Some(m) = materials.get(mat.id()) else { continue };
        let resized = images.get(&m.extension.reflection).is_some_and(|i| i.height() != pixels);
        if m.extension.params != params || resized {
            let Some(m) = materials.get_mut(mat.id()) else { continue };
            m.extension.params = params;
            if resized {
                m.extension.reflection = images.add(mirror_image());
            }
        }
        if on {
            target = materials.get(mat.id()).map(|m| m.extension.reflection.clone());
        }
    }
    *wait -= time.delta_secs();
    let (Some((_, station, (eye, view, sub), _)), Some(target)) = (best, target) else {
        cam.is_active = false;
        return;
    };
    // (pas plus d'images par seconde que demandé : entre deux, l'image reste)
    cam.is_active = *wait <= 0.0;
    if !cam.is_active {
        return;
    }
    *wait = (*wait + 1.0 / STATION_MIRROR_HZ.get().max(1.0)).max(0.0);
    let same = matches!(&cam.target, RenderTarget::Image(h) if *h == target);
    if !same {
        cam.target = RenderTarget::Image(target);
    }
    cam.sub_camera_view = Some(sub);
    *proj = Projection::Perspective(view);
    *tf = station * Transform::from_translation(eye).looking_to(Vec3::Z, Vec3::Y);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::camera::CameraProjection;

    /// Un point vu dans la vitre doit tomber là où la loi du miroir le met :
    /// sur la droite entre le point et l'œil symétrique
    #[test]
    fn mirror_follows_the_law_of_reflection() {
        for eye in [Vec3::new(0.0, 3.0, 9.0), Vec3::new(-14.0, 5.0, 2.0), Vec3::new(6.0, 1.2, -4.0)] {
            let (at, proj, sub) = mirror_view(eye).unwrap();
            let clip = proj.get_clip_from_view_for_sub(&sub);
            let view = Transform::from_translation(at).looking_to(Vec3::Z, Vec3::Y).compute_matrix().inverse();
            // un point de la vitre choisi au hasard, et l'objet qu'on y voit
            for (gx, gy) in [(-2.5, 1.0), (0.4, 2.4), (-1.0, 1.7)] {
                let glass = Vec3::new(gx, gy, GLASS_Z);
                let seen = glass + (glass - at) * 3.0;
                let ndc = (clip * view).project_point3(seen);
                // place sur l'image (u vers la droite, v vers le bas) et uv du verre
                let uv = Vec2::new(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
                let want = Vec2::new((GLASS_X.1 - gx) / (GLASS_X.1 - GLASS_X.0), (GLASS_Y.1 - gy) / (GLASS_Y.1 - GLASS_Y.0));
                assert!(uv.distance(want) < 0.002, "œil {eye} : {uv} au lieu de {want}");
            }
        }
        assert!(mirror_view(Vec3::new(0.0, 2.0, -7.0)).is_none());
    }
}
