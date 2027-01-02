//! Reflets du ciel (option graphique du même nom) : peinture, vitres, chrome
//! et flaques renvoient l'image du ciel du circuit, nette sur ce qui est
//! lisse, floue sur ce qui est rugueux.
//!
//! Bevy sait le faire avec un cube d'images de plus en plus floues ; on le
//! fabrique ici d'après le ciel affiché, à côté du jeu, en une fraction de
//! seconde. La lumière ambiante, elle, reste celle des réglages : le ciel
//! n'éclaire pas, il se reflète.

use crate::*;
use bevy::core_pipeline::Skybox;
use bevy::pbr::environment_map::EnvironmentMapLight;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension};
use bevy::tasks::{block_on, poll_once, AsyncComputeTaskPool, Task};

/// Côté des faces du cube le plus net, et nombre de cubes (256, 128... 4)
const SIDE: usize = 256;
const LEVELS: usize = 7;
/// Part du ciel renvoyée, du plus lisse au plus rugueux : l'herbe, le béton et
/// le caoutchouc n'en reçoivent pas (ils deviendraient laiteux)
const SHARE: [f32; LEVELS] = [1.0, 1.0, 0.75, 0.15, 0.0, 0.0, 0.0];

/// Part du ciel qui reste dans son image retournée, sous l'horizon
const UPSIDE: f32 = 0.5;

/// Images à attendre avant de poser un cube tout neuf : tant que la carte
/// graphique ne l'a pas reçu, Bevy fait comme s'il n'y avait aucun reflet
const SENT: u32 = 3;

type Face = Vec<[f32; 3]>;
type Cube = [Face; 6];

/// Les reflets du studio (Garage) : ses lumières, calculées une fois par garage
#[derive(Default)]
struct Studio {
    task: Option<(u8, Task<Vec<u8>>)>,
    maps: HashMap<u8, Handle<Image>>,
}

/// Le ciel dont les reflets sont prêts, ou en cours de calcul
#[derive(Default)]
pub(crate) struct Reflected {
    sky: Option<AssetId<Image>>,
    task: Option<Task<Vec<u8>>>,
    map: Option<Handle<Image>>,
    /// Images passées depuis qu'il est prêt (voir `SENT`)
    age: u32,
    /// Cube noir : le ciel n'ajoute pas de lumière ambiante
    black: Option<Handle<Image>>,
    studio: Studio,
}

/// Les vrais reflets de cette caméra se calculent encore : elle en porte des
/// noirs en attendant. Avoir des reflets ou non change tous les programmes de
/// la carte graphique ; les poser en pleine partie les ferait tous refaire, et
/// en DirectX 12 le sol et les voitures disparaissaient plusieurs secondes.
/// L'écran de chargement attend aussi les vrais (`Needs`).
#[derive(Component)]
pub(crate) struct ReflectionsComing;

/// Le studio a des reflets (l'écran de chargement du Garage les attend)
pub(crate) fn studio_shines(graphics: &Graphics) -> bool {
    graphics.reflections && GARAGE_SHOW.get() > 0.0 && GARAGE_SHINE.get() > 0.0
}

fn studio_cube(room: u8) -> Cube {
    let cube = |light: &dyn Fn(Vec3) -> [f32; 3]| std::array::from_fn(|f| (0..SIDE * SIDE).map(|i| light(direction(f, i % SIDE, i / SIDE, SIDE))).collect());
    if room > 0 {
        return cube(&crate::world::rooms::shine(room));
    }
    let light = crate::world::booth_lights::ceiling_light();
    cube(&|d| [light(d); 3])
}

/// Direction du milieu d'un carreau (faces dans l'ordre +X -X +Y -Y +Z -Z)
fn direction(face: usize, x: usize, y: usize, side: usize) -> Vec3 {
    let u = (x as f32 + 0.5) / side as f32 * 2.0 - 1.0;
    let v = (y as f32 + 0.5) / side as f32 * 2.0 - 1.0;
    match face {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    }
    .normalize()
}

/// Le même cube, deux fois plus petit
fn halved(cube: &Cube) -> Cube {
    let side = (cube[0].len() as f32).sqrt() as usize;
    let h = side / 2;
    std::array::from_fn(|f| {
        (0..h * h)
            .map(|i| {
                let (x, y) = (i % h * 2, i / h * 2);
                let at = |a: usize, b: usize| Vec3::from(cube[f][(y + b) * side + x + a]);
                ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) * 0.25).to_array()
            })
            .collect()
    })
}

/// Toutes les tailles, de plus en plus floues : face par face, chaque face
/// avec toutes ses tailles (l'ordre attendu par la carte graphique)
fn blurred(sharp: Cube) -> Vec<u8> {
    let mut sizes = vec![sharp];
    for k in 1..LEVELS {
        sizes.push(halved(&sizes[k - 1]));
    }
    // les flous se calculent d'après le cube de 32 : 6144 carreaux suffisent
    let source: Vec<(Vec3, Vec3)> = (0..6).flat_map(|f| (0..32 * 32).map(move |i| (f, i))).map(|(f, i)| (direction(f, i % 32, i / 32, 32), Vec3::from(sizes[3][f][i]))).collect();
    let levels: Vec<Cube> = (0..LEVELS)
        .map(|k| {
            // (les plus nets : la réduction suffit)
            if k < 2 {
                return sizes[k].clone();
            }
            let side = SIDE >> k;
            let a = (k as f32 / (LEVELS - 1) as f32).powi(4);
            std::array::from_fn(|f| {
                (0..side * side)
                    .map(|i| {
                        let n = direction(f, i % side, i / side, side);
                        let (mut sum, mut total) = (Vec3::ZERO, 0.0);
                        for (l, c) in &source {
                            let facing = n.dot(*l);
                            if facing > 0.0 {
                                let nh = (0.5 + facing * 0.5).min(1.0);
                                let w = facing / (nh * (a - 1.0) + 1.0).powi(2);
                                (sum, total) = (sum + *c * w, total + w);
                            }
                        }
                        (sum / total.max(1e-6)).to_array()
                    })
                    .collect()
            })
        })
        .collect();
    let mut data = Vec::new();
    for f in 0..6 {
        for (level, share) in levels.iter().zip(SHARE) {
            for c in &level[f] {
                let s = Color::linear_rgb(c[0] * share, c[1] * share, c[2] * share).to_srgba().to_u8_array_no_alpha();
                data.extend([s[0], s[1], s[2], 255]);
            }
        }
    }
    data
}

/// Sous l'horizon, le ciel peint montre un sol vif (herbe, lave) qui
/// teindrait chrome et peinture : presque gris, et plus sombre
fn below(c: Vec3, up: f32) -> Vec3 {
    let k = ((0.12 - up) / 0.2).clamp(0.0, 1.0);
    let gray = Vec3::splat(c.dot(Vec3::new(0.2126, 0.7152, 0.0722)));
    c.lerp(c.lerp(gray, 0.8) * 0.15, k)
}

/// Le ciel plus contrasté : nuages, soleil et néons brillent, le reste
/// s'efface. Sinon un ciel clair pose un voile pâle sur toutes les couleurs
fn contrasted(cube: &mut Cube) {
    let light = |c: &[f32; 3]| Vec3::from(*c).dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let above: Vec<f32> = (0..6).flat_map(|f| (0..SIDE * SIDE).map(move |i| (f, i))).filter(|(f, i)| direction(*f, i % SIDE, i / SIDE, SIDE).y > 0.12).map(|(f, i)| light(&cube[f][i])).collect();
    let mean = above.iter().sum::<f32>() / above.len().max(1) as f32;
    for c in cube.iter_mut().flatten() {
        let gain = (light(c) / mean.max(1e-4)).powf(1.6).min(2.0) * 0.75;
        *c = c.map(|v| (v * gain).min(1.0));
    }
    // sous l'horizon : le ciel retourné, atténué. La caméra regarde de haut,
    // les vitres et les côtés d'une voiture ne verraient sinon que le sol
    for f in [0, 1, 4, 5] {
        for y in SIDE / 2..SIDE {
            for x in 0..SIDE {
                cube[f][y * SIDE + x] = cube[f][(SIDE - 1 - y) * SIDE + x].map(|v| v * UPSIDE);
            }
        }
    }
    for i in 0..SIDE * SIDE {
        cube[3][i] = cube[2][(SIDE - 1 - i / SIDE) * SIDE + i % SIDE].map(|v| v * UPSIDE);
    }
}

/// Le ciel réduit à des faces de `SIDE` pixels (None : format inattendu)
fn reduced(img: &Image) -> Option<Cube> {
    let side = img.width() as usize;
    if side < SIDE || img.data.len() != side * side * 6 * 4 {
        return None;
    }
    let linear: Vec<f32> = (0..=255u8).map(|v| Srgba::gamma_function(v as f32 / 255.0)).collect();
    // (seize points par carreau : assez pour des couleurs justes)
    const N: usize = 4;
    Some(std::array::from_fn(|f| {
        (0..SIDE * SIDE)
            .map(|i| {
                let mut sum = Vec3::ZERO;
                for k in 0..N * N {
                    let x = ((i % SIDE) * N + k % N) * side / (SIDE * N);
                    let y = ((i / SIDE) * N + k / N) * side / (SIDE * N);
                    let at = ((f * side + y) * side + x) * 4;
                    sum += Vec3::new(linear[img.data[at] as usize], linear[img.data[at + 1] as usize], linear[img.data[at + 2] as usize]);
                }
                below(sum / (N * N) as f32, direction(f, i % SIDE, i / SIDE, SIDE).y).to_array()
            })
            .collect()
    }))
}

fn cube_image(side: usize, levels: usize, data: Vec<u8>) -> Image {
    let mut img = Image { asset_usage: RenderAssetUsages::RENDER_WORLD, ..default() };
    img.texture_descriptor.size = Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 6 };
    img.texture_descriptor.dimension = TextureDimension::D2;
    img.texture_descriptor.format = TextureFormat::Rgba8UnormSrgb;
    img.texture_descriptor.mip_level_count = levels as u32;
    img.data = data;
    img.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor::linear());
    img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    img
}

/// Les reflets suivent le ciel affiché derrière chaque vue du jeu (pas dans
/// les menus ni le Garage, qui a sa propre lumière)
pub(crate) fn update_reflections(
    mut commands: Commands,
    graphics: Res<Graphics>,
    images: Option<ResMut<Assets<Image>>>,
    cams: Query<(Entity, Option<&Skybox>, Option<&EnvironmentMapLight>), With<PlayerView>>,
    mut state: Local<Reflected>,
    (screen, ret, booths, garage): (Res<State<AppState>>, Res<SettingsReturn>, Res<Booths>, Res<Garage>),
) {
    let Some(mut images) = images else { return };
    // (créé dès le lancement : la carte graphique doit l'avoir avant la partie)
    let black = state.black.get_or_insert_with(|| images.add(cube_image(1, 1, [0, 0, 0, 255].repeat(6)))).clone();
    // le Garage : préparé dès le menu, pour être là quand on y entre
    let room = booths.0.first().map_or(garage.room(), |v| v.room);
    if !state.studio.maps.contains_key(&room) && studio_shines(&graphics) {
        let (of, task) = state.studio.task.get_or_insert_with(|| (room, AsyncComputeTaskPool::get().spawn(async move { blurred(studio_cube(room)) })));
        let of = *of;
        if let Some(data) = block_on(poll_once(task)) {
            let map = images.add(cube_image(SIDE, LEVELS, data));
            state.studio.maps.insert(of, map);
            state.studio.task = None;
        }
    }
    if crate::world::booth::in_studio(screen.get()) && studio_shines(&graphics) {
        let Some(specular_map) = state.studio.maps.get(&room).cloned() else { return };
        let intensity = GARAGE_SHINE.get() * GARAGE_SHOW.get() * 1500.0;
        for (e, _, lit) in &cams {
            if lit.is_none_or(|l| l.specular_map != specular_map || l.intensity != intensity) {
                commands.entity(e).insert(EnvironmentMapLight { diffuse_map: black.clone(), specular_map: specular_map.clone(), intensity, rotation: Quat::IDENTITY }).remove::<ReflectionsComing>();
            }
        }
        return;
    }
    let force = SKY_REFLECT.get();
    let sky = cams.iter().find_map(|(_, s, _)| s);
    if !graphics.reflections || force <= 0.0 || (sky.is_none() && current_sky().is_none()) || !world_running(screen, ret) {
        for (e, _, lit) in &cams {
            if lit.is_some() {
                commands.entity(e).remove::<(EnvironmentMapLight, ReflectionsComing)>();
            }
        }
        return;
    }
    // des reflets noirs, jusqu'aux vrais (voir `ReflectionsComing`)
    for (e, own, lit) in &cams {
        if lit.is_none() || (own.is_none() && lit.is_some_and(|l| l.specular_map != black)) {
            commands.entity(e).insert((EnvironmentMapLight { diffuse_map: black.clone(), specular_map: black.clone(), intensity: 0.0, rotation: Quat::IDENTITY }, ReflectionsComing));
        }
    }
    let Some(sky) = sky else { return };
    if state.sky != Some(sky.image.id()) {
        let Some(image) = images.get(&sky.image) else { return };
        let Some(mut cube) = reduced(image) else {
            // (format inattendu : pas de reflets, et personne ne les attend)
            for (e, ..) in &cams {
                commands.entity(e).remove::<ReflectionsComing>();
            }
            return;
        };
        state.sky = Some(sky.image.id());
        state.map = None;
        state.task = Some(AsyncComputeTaskPool::get().spawn(async move {
            contrasted(&mut cube);
            blurred(cube)
        }));
    }
    if let Some(data) = state.task.as_mut().and_then(|t| block_on(poll_once(t))) {
        state.task = None;
        state.map = Some(images.add(cube_image(SIDE, LEVELS, data)));
        state.age = 0;
    }
    state.age = state.age.saturating_add(1);
    if state.age <= SENT {
        return;
    }
    let Some(specular_map) = state.map.clone() else { return };
    for (e, sky, lit) in &cams {
        let Some(sky) = sky else { continue };
        let intensity = sky.brightness * force;
        if lit.is_none_or(|l| l.specular_map != specular_map || l.intensity != intensity || l.rotation != sky.rotation) {
            commands.entity(e).insert(EnvironmentMapLight { diffuse_map: black.clone(), specular_map: specular_map.clone(), intensity, rotation: sky.rotation }).remove::<ReflectionsComing>();
        }
    }
}

/// Ce qu'on fait briller sur un véhicule, avec sa matière d'origine
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Shiny {
    Paint,
    Glass,
    Chrome,
}

/// Peinture, vitre ou chrome ? (None : pneu, plastique mat, phare)
fn shiny(m: &StandardMaterial) -> Option<Shiny> {
    if m.unlit || m.emissive != LinearRgba::BLACK || m.perceptual_roughness > 0.45 {
        None
    } else if m.metallic > 0.6 {
        Some(Shiny::Chrome)
    } else if m.perceptual_roughness <= 0.1 {
        Some(Shiny::Glass)
    } else {
        // (un verre de phare éteint n'a pas de métal)
        (m.metallic >= 0.05 || m.perceptual_roughness >= 0.35).then_some(Shiny::Paint)
    }
}

/// Reflet et rugosité d'une matière vernie : `(reflectance, rugosité)`. La
/// force va de 0 (matière d'origine) à 2
fn polished(kind: Shiny, (reflect, rough): (f32, f32)) -> (f32, f32) {
    let (force, shine, smooth) = match kind {
        Shiny::Paint => (CAR_SHINE.get(), 1.25, 0.1),
        Shiny::Glass => (GLASS_SHINE.get(), 1.6, 0.03),
        Shiny::Chrome => (GLASS_SHINE.get(), reflect, 0.06),
    };
    // (l'éclat suit la force, le poli s'arrête à 1)
    (reflect + (shine - reflect).max(0.0) * force, rough + (smooth - rough).min(0.0) * force.min(1.0))
}

/// Vernis des voitures et du camion : tant que le ciel se reflète, leurs
/// peintures, vitres et chromes le renvoient mieux. Sans reflets (option
/// éteinte, menus, Garage), ils reprennent leur matière d'origine.
#[allow(clippy::type_complexity)]
pub(crate) fn polish_vehicles(
    fresh: Query<(Entity, &MeshMaterial3d<StandardMaterial>), Changed<MeshMaterial3d<StandardMaterial>>>,
    parents: Query<&Parent>,
    vehicles: Query<(), Or<(With<CarModel>, With<Truck>)>>,
    cams: Query<(), (With<PlayerView>, With<EnvironmentMapLight>, Without<ReflectionsComing>)>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut known: Local<HashMap<AssetId<StandardMaterial>, (Shiny, (f32, f32))>>,
    mut last: Local<(bool, f32, f32)>,
) {
    let Some(mut materials) = materials else { return };
    let now = (!cams.is_empty(), CAR_SHINE.get(), GLASS_SHINE.get());
    let mut todo = Vec::new();
    for (e, mat) in &fresh {
        let id = mat.id();
        if known.contains_key(&id) || !parents.iter_ancestors(e).any(|a| vehicles.contains(a)) {
            continue;
        }
        if let Some((kind, m)) = materials.get(id).and_then(|m| Some((shiny(m)?, m))) {
            known.insert(id, (kind, (m.reflectance, m.perceptual_roughness)));
            todo.push(id);
        }
    }
    if *last != now {
        *last = now;
        known.retain(|id, _| materials.contains(*id));
        todo = known.keys().copied().collect();
    } else if !now.0 {
        return;
    }
    for id in todo {
        let (kind, before) = known[&id];
        let after = if now.0 { polished(kind, before) } else { before };
        if let Some(m) = materials.get_mut(id) {
            (m.reflectance, m.perceptual_roughness) = after;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les matières des modèles sont reconnues ; pneus et phares ne brillent pas
    #[test]
    fn only_paint_glass_and_chrome_shine() {
        let kind = |metallic, perceptual_roughness| shiny(&StandardMaterial { metallic, perceptual_roughness, ..default() });
        assert_eq!(kind(0.2, 0.3), Some(Shiny::Paint));
        assert_eq!(kind(0.3, 0.05), Some(Shiny::Glass));
        assert_eq!(kind(0.9, 0.2), Some(Shiny::Chrome));
        assert_eq!(kind(0.0, 0.9), None);
        assert_eq!(kind(0.0, 0.3), None);
    }

    /// Un ciel tout uni reste de sa couleur
    #[test]
    fn a_plain_sky_stays_plain() {
        let data = blurred(std::array::from_fn(|_| vec![[0.25, 0.5, 1.0]; SIDE * SIDE]));
        assert_eq!(data.len(), 6 * 4 * (0..LEVELS).map(|k| (SIDE >> k) * (SIDE >> k)).sum::<usize>());
        // (les deux plus grandes tailles de la première face)
        let first = data[..4].to_vec();
        assert!(data[..4 * (SIDE * SIDE * 5 / 4)].chunks(4).all(|c| c.iter().zip(&first).all(|(a, b)| a.abs_diff(*b) <= 1)));
    }
}
