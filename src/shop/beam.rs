//! Survie 2 : une vente réussie lance dans le ciel une colonne de lumière,
//! deux rubans verts et deux dorés qui tournent en spirale, pour que tout le
//! circuit la voie. Chacun la dessine ; seul un petit compteur de ventes
//! voyage, avec les modificateurs (`sales`).

use crate::*;
use bevy::pbr::{NotShadowCaster, NotShadowReceiver};
use bevy::render::mesh::{Indices, PrimitiveTopology};
use bevy::render::render_asset::RenderAssetUsages;

const GREEN: [f32; 3] = [0.015, 0.80, 0.11];
const GOLD: [f32; 3] = [1.0, 0.47, 0.01];
/// Tours des rubans, du sol au sommet
const TURNS: f32 = 5.0;
const STEPS: usize = 180;
/// Le temps de monter, et de s'effacer (s)
const RISE: f32 = 0.45;
const FADE: f32 = 0.8;

#[derive(Component)]
pub(crate) struct Beam {
    car: u8,
    age: f32,
    /// 1 : les rubans et le cœur ; -1 : les cubes, qui tournent à l'envers
    turn: f32,
    glow: Handle<StandardMaterial>,
}

#[derive(Default)]
struct Shape {
    at: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    faces: Vec<u32>,
}

impl Shape {
    fn quad(&mut self, corners: [Vec3; 4], colors: [[f32; 4]; 4]) {
        let n = self.at.len() as u32;
        self.at.extend(corners.map(|c| c.to_array()));
        self.colors.extend(colors);
        self.faces.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
    }

    fn mesh(self) -> Mesh {
        let n = self.at.len();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n])
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.faces))
    }
}

/// Plus large en haut : on le voit de loin
fn radius(t: f32) -> f32 {
    1.5 + 2.2 * t
}

fn faint([r, g, b]: [f32; 3], a: f32) -> [f32; 4] {
    [r, g, b, a]
}

/// Ce qui tourne dans un sens : quatre rubans et un cœur pâle (1 de haut)
fn ribbons() -> Mesh {
    let mut s = Shape::default();
    let spot = |ang: f32, r: f32, y: f32| Vec3::new(ang.cos() * r, y, ang.sin() * r);
    for arm in 0..4 {
        let color = if arm % 2 == 0 { GREEN } else { GOLD };
        let start = arm as f32 * TAU / 4.0;
        // (fins et pâles en bas, pour voir la route à travers ; puis de plus
        // en plus larges, jusqu'à 3 % de la colonne)
        let edge = |k: usize, up: f32| {
            let t = k as f32 / STEPS as f32;
            let high = (t / 0.16).min(1.0);
            (spot(start + t * TURNS * TAU, radius(t), t + up * (0.008 + 0.024 * high)), (0.35 + 0.6 * high) * (1.0 - t).powf(0.5))
        };
        for k in 0..STEPS {
            let ((a, fa), (b, fb), (c, _), (d, _)) = (edge(k, 0.0), edge(k + 1, 0.0), edge(k + 1, 1.0), edge(k, 1.0));
            s.quad([a, b, c, d], [faint(color, fa), faint(color, fb), faint(color, fb), faint(color, fa)]);
        }
    }
    for side in 0..12 {
        let color = if side % 2 == 0 { GREEN } else { GOLD };
        let (a, b) = (side as f32 * TAU / 12.0, (side + 1) as f32 * TAU / 12.0);
        s.quad([spot(a, 0.8, 0.0), spot(b, 0.8, 0.0), spot(b, 1.6, 1.0), spot(a, 1.6, 1.0)], [faint(color, 0.07), faint(color, 0.07), faint(color, 0.16), faint(color, 0.16)]);
    }
    s.mesh()
}

/// Des cubes qui montent en spirale dans l'autre sens (1 de haut, `tall` en m)
fn sparks(tall: f32) -> Mesh {
    let mut s = Shape::default();
    let mut seed = 91;
    for k in 0..110 {
        let t = (k as f32 + rand01(&mut seed)) / 110.0;
        let (ang, r) = (-t * 11.0 * TAU, radius(t) + 0.5 + rand01(&mut seed) * 1.4);
        let c = Vec3::new(ang.cos() * r, t, ang.sin() * r);
        let size = (0.07 + 0.10 * rand01(&mut seed)) * (1.0 + 2.5 * t);
        let color = faint(if rand01(&mut seed) < 0.5 { GREEN } else { GOLD }, 1.0 - t * 0.7);
        let (x, y, z) = (Vec3::X * size, Vec3::Y * size / tall, Vec3::Z * size);
        for (n, u, v) in [(x, y, z), (-x, y, z), (z, x, y), (-z, x, y), (y, x, z), (-y, x, z)] {
            s.quad([c + n - u - v, c + n + u - v, c + n + u + v, c + n - u + v], [color; 4]);
        }
    }
    s.mesh()
}

#[derive(Default)]
pub(crate) struct Shapes(Option<(Handle<Mesh>, Handle<Mesh>)>);

/// Chaque nouvelle vente lance sa colonne, qui suit la voiture
pub(super) fn sale_beams(
    mut commands: Commands,
    time: Res<Time>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    here: Query<(&Transform, &DrivenCar), Without<Beam>>,
    there: Query<(&Transform, &RemoteCar), (Without<DrivenCar>, Without<Beam>)>,
    mut beams: Query<(Entity, &mut Beam, &mut Transform)>,
    (mut shapes, mut known): (Local<Shapes>, Local<HashMap<u8, u8>>),
) {
    let places: HashMap<u8, Vec3> = here.iter().map(|(t, c)| (c.slot, t.translation)).chain(there.iter().map(|(t, c)| (c.index, t.translation))).collect();
    let tall = SALE_BEAM_HEIGHT.get().max(1.0);
    for (slot, at) in &places {
        let now = if shop_on() { super::sales(*slot) } else { 0 };
        let was = known.insert(*slot, now).unwrap_or(now);
        if now == was || now == 0 || SALE_BEAM_TIME.get() <= 0.0 {
            continue;
        }
        let (ribbon, cubes) = shapes.0.get_or_insert_with(|| (meshes.add(ribbons()), meshes.add(sparks(tall)))).clone();
        for (mesh, turn) in [(ribbon, 1.0), (cubes, -1.0)] {
            let glow = materials.add(crate::fx::halo::luminous(StandardMaterial {
                base_color: Color::NONE,
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                cull_mode: None,
                double_sided: true,
                fog_enabled: false,
                ..default()
            }));
            commands.spawn((
                Mesh3d(mesh),
                MeshMaterial3d(glow.clone()),
                Transform::from_translation(*at).with_scale(Vec3::splat(0.001)),
                Beam { car: *slot, age: 0.0, turn, glow },
                // (la planète courbe les hauteurs : ne jamais le croire hors de la vue)
                (NotShadowCaster, NotShadowReceiver, bevy::render::view::NoFrustumCulling),
            ));
        }
    }
    let life = SALE_BEAM_TIME.get();
    let bright = SALE_BEAM_LIGHT.get();
    for (e, mut b, mut tf) in &mut beams {
        b.age += time.delta_secs();
        if b.age >= life || !shop_on() {
            commands.entity(e).despawn_recursive();
            continue;
        }
        if let Some(at) = places.get(&b.car) {
            tf.translation = *at - Vec3::Y * 0.3;
        }
        let up = 1.0 - (1.0 - (b.age / RISE).min(1.0)).powi(3);
        let end = ((life - b.age) / FADE.min(life * 0.5)).clamp(0.0, 1.0);
        // (elle s'élargit en s'effaçant)
        let wide = SALE_BEAM_WIDTH.get() * (0.5 + 0.5 * up) * (1.6 - 0.6 * end);
        tf.scale = Vec3::new(wide, tall * up.max(0.01), wide);
        tf.rotation = Quat::from_rotation_y(-b.turn * b.age * SALE_BEAM_SPIN.get());
        if let Some(m) = materials.get_mut(&b.glow) {
            m.base_color = Color::linear_rgba(bright, bright, bright, end);
        }
    }
}
