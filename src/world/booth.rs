//! Le « studio » : un petit garage en 3D, loin au-dessus du circuit, où une
//! voiture tourne sur un plateau. Sert à l'écran Garage, au salon du
//! multijoueur local (un studio par joueur) et aux vignettes des voitures
//! personnalisées. N'existe que hors partie.

use crate::content::voxels::{voxels_mesh, VoxelShape};
use crate::*;
use bevy::pbr::NotShadowCaster;
use bevy::render::camera::RenderTarget;
use bevy::render::render_resource::{Extent3d, PipelineCache, TextureDimension, TextureFormat, TextureUsages};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// Caméra d'un joueur : 0 pour le premier (et le seul, hors multijoueur
/// local). Toute recherche de LA caméra du jeu passe par ce composant.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct PlayerView(pub(crate) u8);

/// Centre du plateau du studio `n`
fn booth_at(n: usize) -> Vec3 {
    Vec3::new(n as f32 * 80.0, 400.0, 0.0)
}
/// Place d'une voiture sur le plateau du Garage (sans sa rotation)
pub(crate) fn turntable_top() -> Transform {
    Transform::from_translation(booth_at(0) + Vec3::Y * 0.12)
}
/// Là où l'on prend les vignettes
const THUMB_AT: Vec3 = Vec3::new(0.0, 400.0, 600.0);

/// Ces écrans montrent le studio
pub(crate) fn in_studio(screen: &AppState) -> bool {
    matches!(screen, AppState::Garage | AppState::LocalLobby)
}

/// Une voiture sur son plateau, et d'où on la regarde
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct BoothView {
    /// None : plateau vide
    pub(crate) car: Option<(u8, CarLook)>,
    /// Rotation du plateau (rad)
    pub(crate) yaw: f32,
    /// Hauteur du regard (rad) et distance (m)
    pub(crate) pitch: f32,
    pub(crate) distance: f32,
    /// Décale la voiture dans l'image (part de la hauteur de vue)
    pub(crate) lift: f32,
    /// Échelle sortie, de 0 à 1 (pompiers)
    pub(crate) ladder: f32,
    /// Fond du garage (place dans `ROOMS`)
    pub(crate) room: u8,
}

impl Default for BoothView {
    fn default() -> Self {
        BoothView { car: None, yaw: -0.6, pitch: 0.24, distance: 7.6, lift: 0.0, ladder: 0.0, room: 0 }
    }
}

#[derive(Resource, Default)]
pub(crate) struct Booths(pub(crate) Vec<BoothView>);

#[derive(Component)]
pub(crate) struct BoothRoom(usize, u8);
/// Le disque du plateau, ou la voiture dessus : tournent ensemble
#[derive(Component)]
pub(crate) struct OnTurntable(usize);
/// Le disque du plateau, et le garage auquel il va
#[derive(Component)]
pub(crate) struct Plate(u8);
#[derive(Component)]
pub(crate) struct BoothCar(pub(crate) u8, pub(crate) CarLook);

/// Monte et démonte les studios, change les voitures, place les caméras
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn update_booths(
    mut commands: Commands,
    screen: Res<State<AppState>>,
    booths: Res<Booths>,
    models: Res<CarModels>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    rooms: Query<(Entity, &BoothRoom)>,
    mut turning: Query<(Entity, &OnTurntable, (Option<&BoothCar>, Option<&Plate>), &mut Transform, Option<&mut LadderOut>), Without<PlayerView>>,
    mut cams: Query<(&PlayerView, &mut Transform, &mut Projection)>,
) {
    let on = in_studio(screen.get());
    let count = if on { booths.0.len() } else { 0 };
    for (e, room) in &rooms {
        // (parti, ou un autre fond choisi)
        if room.0 >= count || booths.0[room.0].room != room.1 {
            commands.entity(e).despawn_recursive();
        }
    }
    let mut shown = vec![false; count];
    for (e, on_table, (car, plate), mut tf, ladder) in &mut turning {
        let view = booths.0.get(on_table.0).filter(|_| on_table.0 < count);
        let keep = view.is_some_and(|v| car.is_none_or(|c| v.car == Some((c.0, c.1))) && plate.is_none_or(|p| p.0 == v.room));
        if !keep {
            commands.entity(e).despawn_recursive();
            continue;
        }
        if car.is_some() {
            shown[on_table.0] = true;
        }
        tf.rotation = Quat::from_rotation_y(view.map_or(0.0, |v| v.yaw));
        if let Some(mut l) = ladder {
            l.0 = view.map_or(0.0, |v| v.ladder);
        }
    }
    for (n, view) in booths.0.iter().enumerate().take(count) {
        if !rooms.iter().any(|(_, r)| (r.0, r.1) == (n, view.room)) {
            spawn_room(&mut commands, &mut meshes, &mut materials, n, view.room);
        }
        let at = booth_at(n);
        if let (Some((model, look)), false) = (view.car, shown[n]) {
            let tf = Transform::from_translation(at + Vec3::Y * 0.12).with_rotation(Quat::from_rotation_y(view.yaw));
            let e = spawn_show_car(&mut commands, &mut meshes, &mut materials, &models, model, look, n as u8, tf);
            commands.entity(e).insert((OnTurntable(n), BoothCar(model, look), LadderOut(view.ladder)));
        }
        for (cam, mut tf, mut proj) in &mut cams {
            if cam.0 as usize != n {
                continue;
            }
            let (s, c) = view.pitch.clamp(0.03, 1.2).sin_cos();
            let fov: f32 = if touch_portrait() { 1.35 } else { 0.8 };
            // (échelle sortie : on recule et on lève les yeux pour la voir en entier)
            let look_at = at + Vec3::Y * (0.95 + 0.75 * view.ladder);
            *tf = Transform::from_translation(look_at + Vec3::new(0.0, s, c) * view.distance * (1.0 + 0.2 * view.ladder)).looking_at(look_at, Vec3::Y);
            if let Projection::Perspective(p) = proj.as_mut() {
                // (téléphone debout : plus de champ, pour voir toute la voiture)
                p.fov = fov;
            }
            if touch_portrait() {
                // (décaler la caméra la mettrait sous le sol : elle vise plus bas)
                tf.rotate_local_x(-(2.0 * view.lift * (fov * 0.5).tan()).atan());
                continue;
            }
            let shift = view.lift * view.distance * 0.8;
            let up = tf.up();
            tf.translation -= up * shift;
        }
    }
}

/// Une voiture d'exposition : l'apparence seule, sans physique ni règles
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_show_car(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    models: &CarModels,
    model: u8,
    look: CarLook,
    slot: u8,
    tf: Transform,
) -> Entity {
    commands
        .spawn((tf, Visibility::default(), CarModel(model), look, SpinSpeed(0.0), CarSteer { angle: 0.0, last_yaw: 0.0 }, CarLights { wanted: Some(false) }, HeadlightColors::default()))
        .with_children(|p| {
            car_visuals(p, meshes, materials, models, model, (look, slot));
        })
        .id()
}

/// Le plateau tournant et le décor autour : ici le garage de salon (sol, murs,
/// enseigne, pneus et établi), les autres dans rooms.rs
fn spawn_room(commands: &mut Commands, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, n: usize, room: u8) {
    let at = booth_at(n);
    commands.spawn((
        OnTurntable(n),
        Plate(room),
        Transform::from_translation(at + Vec3::Y * 0.06),
        Mesh3d(meshes.add(if room == 0 { turntable_mesh() } else { super::rooms::plate_mesh(room) })),
        MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.5, metallic: 0.3, ..default() })),
    ));
    if room > 0 {
        commands.spawn((BoothRoom(n, room), Transform::from_translation(at), Visibility::default())).with_children(|p| {
            super::rooms::spawn_decor(p, meshes, materials, n, room);
            // (les deux autres sont en plein jour : ces spots n'y feraient que des taches au sol)
            if room == 1 {
                super::booth_lights::spawn_spots(p, n);
            }
        });
        return;
    }
    let mut mat = |r: u8, g: u8, b: u8, rough: f32, metal: f32| {
        materials.add(StandardMaterial { base_color: Color::srgb_u8(r, g, b), perceptual_roughness: rough, metallic: metal, ..default() })
    };
    let (floor_a, floor_b) = (mat(74, 78, 88, 0.22, 0.0), mat(62, 66, 77, 0.22, 0.0));
    let (wall, wall_low) = (mat(38, 51, 78, 0.95, 0.0), mat(24, 32, 52, 0.95, 0.0));
    let (stripe, steel, dark) = (mat(255, 186, 40, 0.7, 0.0), mat(120, 126, 138, 0.35, 0.7), mat(26, 28, 34, 0.9, 0.0));
    let (red, wood) = (mat(182, 34, 34, 0.5, 0.1), mat(150, 104, 62, 0.9, 0.0));
    let sign = materials.add(StandardMaterial { emissive: Color::srgb(1.0, 0.72, 0.2).to_linear() * 1.6, ..default() });

    let cube = meshes.add(Cuboid::from_length(1.0));
    let tyre = meshes.add(Cylinder::new(0.46, 0.3).mesh().resolution(12).build());
    let hub = meshes.add(Cylinder::new(0.22, 0.32).mesh().resolution(10).build());
    commands.spawn((BoothRoom(n, room), Transform::from_translation(at), Visibility::default())).with_children(|p| {
        let mut block = |x: f32, y: f32, z: f32, w: f32, h: f32, d: f32, m: &Handle<StandardMaterial>, flat: bool| {
            let mut e = p.spawn((Mesh3d(cube.clone()), MeshMaterial3d(m.clone()), Transform::from_xyz(x, y, z).with_scale(Vec3::new(w, h, d))));
            if flat {
                e.insert(NotShadowCaster);
            }
        };
        // sol en grandes dalles
        for i in -5i32..=5 {
            for k in -3i32..=5 {
                block(i as f32 * 2.4, -0.1, k as f32 * 2.4, 2.38, 0.2, 2.38, if (i + k) % 2 == 0 { &floor_a } else { &floor_b }, true);
            }
        }
        // murs : bas sombre, filet jaune, haut bleu
        for (x, z, w, d) in [(0.0, -7.2, 27.0, 0.3), (-13.0, 0.0, 0.3, 28.0), (13.0, 0.0, 0.3, 28.0)] {
            block(x, 0.9, z, w, 1.8, d, &wall_low, true);
            block(x, 1.87, z, w + 0.04, 0.14, d + 0.04, &stripe, true);
            block(x, 6.9, z, w, 10.0, d, &wall, true);
        }
        // établi, caisse à outils, étagère de bidons
        block(6.4, 0.95, -6.2, 3.8, 0.14, 1.2, &wood, false);
        for x in [4.7, 8.1] {
            block(x, 0.45, -6.2, 0.2, 0.9, 1.0, &dark, false);
        }
        block(5.5, 1.27, -6.2, 0.9, 0.5, 0.5, &red, false);
        block(5.5, 1.56, -6.2, 0.5, 0.08, 0.12, &steel, false);
        block(7.2, 1.2, -6.3, 0.35, 0.36, 0.35, &steel, false);
        block(7.7, 1.3, -6.2, 0.3, 0.56, 0.3, &stripe, false);
        // armoire
        block(-8.8, 1.3, -6.4, 1.7, 2.6, 1.0, &red, false);
        for y in [0.6, 1.2, 1.8, 2.3] {
            block(-8.8, y, -5.88, 1.4, 0.06, 0.06, &steel, true);
        }
        // piles de pneus
        for (x, z, count) in [(-6.2, -6.0, 4), (-5.0, -6.3, 3), (-5.5, -5.1, 1)] {
            for k in 0..count {
                let tf = Transform::from_xyz(x + (k as f32 * 2.3).sin() * 0.05, 0.16 + k as f32 * 0.31, z);
                p.spawn((Mesh3d(tyre.clone()), MeshMaterial3d(dark.clone()), tf));
                p.spawn((Mesh3d(hub.clone()), MeshMaterial3d(steel.clone()), tf));
            }
        }
        super::booth_lights::spawn_show_lights(p, meshes, materials, n);
        // enseigne en voxels
        let mesh = voxels_mesh(&letters("GARAGE"), 0.17);
        p.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(sign.clone()), Transform::from_xyz(0.0, 3.55, -6.95), NotShadowCaster));
    });
}

/// Le plateau, en voxels plats : métal, bord rayé jaune et noir
fn turntable_mesh() -> Mesh {
    let c = |r, g, b| Color::srgb_u8(r, g, b).to_linear().to_f32_array_no_alpha();
    let (steel, seam, yellow, black) = (c(104, 110, 122), c(78, 83, 94), c(250, 186, 40), c(24, 25, 30));
    let mut cells = VoxelShape::new();
    let n = 28i32;
    for x in -n..=n {
        for z in -n..=n {
            let (r, a) = (Vec2::new(x as f32, z as f32).length(), (z as f32).atan2(x as f32) / TAU + 0.5);
            if r > n as f32 + 0.3 {
                continue;
            }
            let color = if r > n as f32 - 2.2 {
                if (a * 24.0 + r * 0.12).fract() < 0.5 { yellow } else { black }
            } else if (x + z).rem_euclid(8) == 0 { seam } else { steel };
            cells.insert(IVec3::new(x, 0, z), color);
        }
    }
    voxels_mesh(&cells, 0.12)
}

/// Mot en voxels, centré, face à +z (lettres de l'enseigne seulement)
pub(super) fn letters(word: &str) -> VoxelShape {
    let glyph = |c: char| -> [&str; 7] {
        match c {
            'G' => [" ### ", "#   #", "#    ", "#  ##", "#   #", "#   #", " ### "],
            'A' => [" ### ", "#   #", "#   #", "#####", "#   #", "#   #", "#   #"],
            'R' => ["#### ", "#   #", "#   #", "#### ", "# #  ", "#  # ", "#   #"],
            'E' => ["#####", "#    ", "#    ", "#### ", "#    ", "#    ", "#####"],
            _ => ["     "; 7],
        }
    };
    let color = Color::srgb(1.0, 0.75, 0.25).to_linear().to_f32_array_no_alpha();
    let mut cells = VoxelShape::new();
    let width = word.chars().count() as i32 * 6 - 1;
    for (k, ch) in word.chars().enumerate() {
        for (row, line) in glyph(ch).iter().enumerate() {
            for (col, dot) in line.chars().enumerate() {
                if dot == '#' {
                    cells.insert(IVec3::new(k as i32 * 6 + col as i32 - width / 2, 6 - row as i32, 0), color);
                }
            }
        }
    }
    cells
}

// ───────────────────────────── Vignettes ─────────────────────────────

const THUMB_SIZE: UVec2 = UVec2::new(320, 220);

/// Photos des voitures personnalisées pour les menus, prises une par une
#[derive(Resource, Default)]
pub(crate) struct Thumbs {
    images: HashMap<(u8, CarLook), Handle<Image>>,
    queue: VecDeque<(u8, CarLook)>,
    /// Photo en cours : la voiture posée, et depuis combien d'images
    job: Option<(Entity, Handle<Image>, u32, f32)>,
    /// Photos déjà prises
    taken: u32,
    /// Images d'affilée où la carte graphique n'avait plus rien à préparer
    calm: u32,
}

/// Programmes que la carte graphique prépare encore (compté par le rendu)
#[derive(Resource, Clone, Default)]
pub(crate) struct Preparing(Arc<AtomicUsize>);

impl Preparing {
    pub(crate) fn count(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }
}

/// Branche ce compteur sur le rendu (absent des simulations sans fenêtre)
pub(crate) fn watch_pipelines(app: &mut App) {
    let count = Preparing::default();
    app.insert_resource(count.clone());
    if let Some(render) = app.get_sub_app_mut(bevy::render::RenderApp) {
        render.insert_resource(count).add_systems(bevy::render::Render, |cache: Res<PipelineCache>, count: Res<Preparing>| {
            count.0.store(cache.waiting_pipelines().count(), Ordering::Relaxed);
        });
    }
}

impl Thumbs {
    /// Photos qui restent à prendre
    pub(crate) fn waiting(&self) -> usize {
        self.queue.len() + self.job.is_some() as usize
    }

    /// La photo de cette voiture (vide un instant : elle se remplit seule)
    pub(crate) fn get(&mut self, images: &mut Assets<Image>, model: u8, look: CarLook) -> Handle<Image> {
        if let Some(h) = self.images.get(&(model, look)) {
            return h.clone();
        }
        let size = Extent3d { width: THUMB_SIZE.x, height: THUMB_SIZE.y, depth_or_array_layers: 1 };
        let mut img = Image::new_fill(size, TextureDimension::D2, &[0, 0, 0, 0], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
        img.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
        let h = images.add(img);
        self.images.insert((model, look), h.clone());
        self.queue.push_back((model, look));
        h
    }
}

#[derive(Component)]
pub(crate) struct ThumbCamera;

/// Prend les photos demandées (hors partie seulement)
#[allow(clippy::too_many_arguments)]
pub(crate) fn take_thumbs(
    mut commands: Commands,
    mut thumbs: ResMut<Thumbs>,
    screen: Res<State<AppState>>,
    ret: Res<SettingsReturn>,
    (version, server): (Res<CarsVersion>, Res<AssetServer>),
    models: Res<CarModels>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    (mut cam, time, preparing): (Query<(&mut Camera, &mut Projection), With<ThumbCamera>>, Res<Time<Real>>, Res<Preparing>),
) {
    // (autre liste de voitures : les numéros ne veulent plus dire la même chose)
    if version.is_changed() && !version.is_added() {
        thumbs.images.clear();
        thumbs.queue.clear();
    }
    let Ok((mut cam, mut lens)) = cam.get_single_mut() else {
        let eye = Vec3::new(3.4, 2.5, -4.9);
        commands.spawn((
            Camera3d::default(),
            Camera { order: -2, is_active: false, clear_color: ClearColorConfig::Custom(Color::NONE), ..default() },
            Projection::Perspective(PerspectiveProjection { fov: 0.62, far: 40.0, ..default() }),
            Transform::from_translation(THUMB_AT + eye).looking_at(THUMB_AT + Vec3::Y * 0.92, Vec3::Y),
            ThumbCamera,
        ));
        return;
    };
    // (le bac à sable a l'éclairage de son décor : pas de photo non plus)
    let match_on = in_match(screen.get(), &ret);
    let first = thumbs.taken < 2;
    // (PC lent : on attend que tout soit prêt, sinon la photo reste vide ;
    // sans dépasser une limite, au cas où un programme n'arriverait jamais)
    thumbs.calm = if preparing.0.load(Ordering::Relaxed) == 0 { thumbs.calm + 1 } else { 0 };
    let calm = thumbs.calm >= 8;
    if let Some((car, image, age, since)) = thumbs.job.as_mut() {
        *age += 1;
        *since += time.delta_secs().min(0.1);
        // (les pièces arrivent et se peignent à la première image ; on laisse
        // le temps à la carte graphique de recevoir maillages et textures ; et
        // pour les premières, de préparer ses programmes)
        if *age == 3 && !match_on {
            cam.target = RenderTarget::Image(image.clone());
            cam.is_active = true;
            // (Bevy garderait la forme de la fenêtre : photo écrasée)
            lens.set_changed();
        } else if *age > 10 && *since > if first { 1.5 } else { 0.25 } && (calm || *since > if first { 20.0 } else { 4.0 }) || match_on {
            cam.is_active = false;
            commands.entity(*car).despawn_recursive();
            thumbs.job = None;
            thumbs.taken += 1;
        }
        return;
    }
    if match_on {
        return;
    }
    let Some(&(model, look)) = thumbs.queue.front() else { return };
    let ready = models.parts.get(model as usize).and_then(|p| p.as_ref()).is_none_or(|p| p.iter().flatten().all(|h| server.is_loaded_with_dependencies(h)));
    if !ready {
        return;
    }
    thumbs.queue.pop_front();
    if let Some(image) = thumbs.images.get(&(model, look)).cloned() {
        let car = spawn_show_car(&mut commands, &mut meshes, &mut materials, &models, model, look, 0, Transform::from_translation(THUMB_AT));
        thumbs.job = Some((car, image, 0, 0.0));
    }
}
