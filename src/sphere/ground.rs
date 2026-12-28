//! Le sol de la sphère : un maillage lisse (un cube gonflé : aucun point
//! resserré aux pôles), et une matière qui y dessine zones et routes d'après la
//! direction de chaque point (`assets/shaders/sphere.wgsl`). Agrandi à la taille
//! voulue par son `Transform` : le rayon se règle en direct.

use crate::world::scenery::ground_texture;
use crate::*;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::render::render_resource::{AsBindGroup, ShaderRef, ShaderType};

/// Cases par côté de chaque face du cube, et par morceau de maillage
pub(super) const CELLS: usize = 128;
const CHUNK: usize = 32;

#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct SphereParams {
    /// Rayon, rayon des zones, demi-largeur des routes, carreau du sol (m)
    size: Vec4,
    /// Lignes : largeur, retrait des côtés, tiret, espace (m)
    lines: Vec4,
    /// Relief dessiné, contraste, carreau de la poussière (m)
    look: Vec4,
    green: Vec4,
    red: Vec4,
    line: Vec4,
    /// Terre labourée, au nord et au sud
    plowed: Vec4,
    plowed_wet: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct SphereExt {
    /// Asphalte, terre, boue, herbe : la même que la piste
    #[texture(100, dimension = "2d_array")]
    #[sampler(101)]
    detail: Handle<Image>,
    /// Poussière et petits cratères : le sol du décor de la lune
    #[texture(102)]
    #[sampler(103)]
    dust: Handle<Image>,
    #[uniform(104)]
    params: SphereParams,
    /// Les tuiles creusées (voir `ruts.rs`) : le sol lisse s'y efface
    #[texture(105)]
    pub(super) mask: Handle<Image>,
}

impl MaterialExtension for SphereExt {
    fn fragment_shader() -> ShaderRef {
        "shaders/sphere.wgsl".into()
    }
}

pub(crate) type SphereMaterial = ExtendedMaterial<StandardMaterial, SphereExt>;

/// Le sol entier (son `Transform` donne le rayon)
#[derive(Component)]
pub(crate) struct SphereGround(pub(super) Handle<SphereMaterial>);

fn params(dust: f32) -> SphereParams {
    let color = |k: &crate::config::knobs::KC| {
        let l = k.col().to_linear();
        Vec4::new(l.red, l.green, l.blue, 1.0)
    };
    SphereParams {
        size: Vec4::new(SPHERE_RADIUS.get(), SPHERE_ZONE_RADIUS.get(), SPHERE_ROAD_WIDTH.get() * 0.5, SOIL_TILE.get().max(0.1)),
        lines: Vec4::new(ROAD_LINE_WIDTH.get(), ROAD_SIDE_INSET.get(), ROAD_DASH_LEN.get(), ROAD_DASH_GAP.get()),
        look: Vec4::new(SOIL_BUMP.get(), SOIL_CONTRAST.get(), dust, 0.0),
        green: color(&SPHERE_GREEN),
        red: color(&SPHERE_RED),
        line: color(&GROUND_ROAD_LINE),
        plowed: color(&GROUND_PLOWED),
        plowed_wet: color(&GROUND_PLOWED_WET),
    }
}

/// Un morceau de la sphère de rayon 1 : la face `n` du cube (`a` × `b` = `n`)
fn patch([n, a, b]: [Vec3; 3], from: (usize, usize)) -> Mesh {
    let at = |i: usize, j: usize| {
        // (cases de même angle : à peu près de même taille partout)
        let t = |k: usize| ((k as f32 / CELLS as f32 * 2.0 - 1.0) * PI / 4.0).tan();
        (n + a * t(from.0 + i) + b * t(from.1 + j)).normalize()
    };
    let side = CHUNK + 1;
    let points: Vec<[f32; 3]> = (0..side * side).map(|k| at(k % side, k / side).to_array()).collect();
    let mut index = Vec::with_capacity(CHUNK * CHUNK * 6);
    for j in 0..CHUNK {
        for i in 0..CHUNK {
            let v = |x: usize, y: usize| ((j + y) * side + i + x) as u32;
            index.extend([v(0, 0), v(1, 0), v(1, 1), v(0, 0), v(1, 1), v(0, 1)]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, points.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_indices(Indices::U32(index))
}

/// Les six faces du cube : dehors, puis leurs deux côtés (même règle dans
/// `sphere.wgsl`)
pub(super) fn faces() -> [[Vec3; 3]; 6] {
    [Vec3::X, Vec3::Y, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Y, Vec3::NEG_Z].map(|n| {
        let a = Vec3::new(n.y, n.z, n.x);
        [n, a, n.cross(a)]
    })
}

/// Les facettes passent un peu sous la vraie sphère (de 2 cm au plus pour
/// 500 m) : on les remonte de la moitié
pub(super) fn lift() -> f32 {
    let cell = FRAC_PI_2 / CELLS as f32;
    1.0 + cell * cell / 8.0
}

fn scale() -> Vec3 {
    Vec3::splat(SPHERE_RADIUS.get() * lift())
}

pub(crate) fn spawn(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<SphereMaterial>, images: &mut Assets<Image>, g: &Graphics) {
    let (dust, tile) = ground_texture(crate::world::scenery::Theme::Moon);
    let neutral = images.add(crate::world::surface::layered(1, 4, &[128, 128, 128, 128].repeat(4)));
    let material = materials.add(ExtendedMaterial {
        base: StandardMaterial { perceptual_roughness: 0.95, reflectance: 0.1, ..default() },
        extension: SphereExt { detail: neutral, dust: images.add(dust), params: params(tile), mask: images.add(super::ruts::mask()) },
    });
    commands.spawn((Transform::from_scale(scale()), Visibility::default(), SphereGround(material.clone()), CircuitEntity)).with_children(|p| {
        for face in faces() {
            for k in 0..(CELLS / CHUNK) * (CELLS / CHUNK) {
                let from = (k % (CELLS / CHUNK) * CHUNK, k / (CELLS / CHUNK) * CHUNK);
                p.spawn((Mesh3d(meshes.add(g.static_mesh(patch(face, from)))), MeshMaterial3d(material.clone())));
            }
        }
    });
}

/// La planète à sa place ; réglages changés (F1), ou texture du sol arrivée : la sphère suit
pub(super) fn refresh(mut grounds: Query<(&SphereGround, &mut Transform)>, mut materials: ResMut<Assets<SphereMaterial>>, usual: Res<Assets<GroundMaterial>>, surface: Res<GroundSurface>) {
    let Ok((ground, mut tf)) = grounds.get_single_mut() else { return };
    // (la planète roule sous la voiture)
    let f = super::frame();
    *tf = Transform { translation: Vec3::new(f.at.x, -f.radius, f.at.y), rotation: f.perch.rotation().inverse(), scale: scale() };
    let Some(now) = materials.get(&ground.0) else { return };
    let detail = usual.get(&surface.material).filter(|_| surface.loaded()).map_or(now.extension.detail.clone(), |m| m.extension.detail.clone());
    let params = params(now.extension.params.look.z);
    if now.extension.params == params && now.extension.detail == detail {
        return;
    }
    if let Some(m) = materials.get_mut(&ground.0) {
        (m.extension.params, m.extension.detail) = (params, detail);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La sphère est fermée, et toutes ses faces regardent dehors
    #[test]
    fn la_sphere_est_fermee_et_tournee_vers_dehors() {
        let mut area = 0.0;
        for face in faces() {
            for k in 0..16 {
                let mesh = patch(face, (k % 4 * CHUNK, k / 4 * CHUNK));
                let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!() };
                let Some(Indices::U32(index)) = mesh.indices() else { panic!() };
                for t in index.chunks(3) {
                    let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(p[t[i] as usize]));
                    let n = (b - a).cross(c - a);
                    assert!(n.dot(a) > 0.0);
                    area += n.length() as f64 * 0.5;
                }
            }
        }
        assert!((area - 4.0 * std::f64::consts::PI).abs() < 0.01, "surface {area}");
    }
}
