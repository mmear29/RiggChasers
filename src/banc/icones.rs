//! Miniatures des voitures (`assets/icons/voiture_*.png`), photographiées dans
//! le vrai jeu : jantes, tracés et peintures y sont donc toujours justes.
//!
//! BANC_ICONES=dossier (avec BANC_FENETRE=1 BANC_ECRAN=garage) : une image par
//! voiture dans ce dossier, puis le programme s'arrête.

use super::env_or;
use crate::world::booth::{spawn_show_car, Preparing, ThumbCamera, Thumbs};
use crate::*;
use bevy::render::camera::RenderTarget;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};

/// Loin du studio et des vignettes
const PLACE: Vec3 = Vec3::new(0.0, 400.0, 1200.0);
/// Côté de la photo, puis de la miniature, et part de sa largeur que prend la voiture
const BIG: u32 = 1536;
const SMALL: u32 = 256;
const FILL: f32 = 0.86;

/// Recadre et réduit la photo : la voiture au milieu, toujours aussi large
fn shrink(pixels: &[u8]) -> Vec<u8> {
    let at = |x: usize, y: usize| -> [f32; 4] { std::array::from_fn(|k| pixels[(y * BIG as usize + x) * 4 + k] as f32) };
    let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
    for (n, p) in pixels.chunks(4).enumerate() {
        if p[3] > 40 {
            let v = Vec2::new((n as u32 % BIG) as f32, (n as u32 / BIG) as f32);
            (lo, hi) = (lo.min(v), hi.max(v));
        }
    }
    let (mid, step) = ((lo + hi) * 0.5, (hi - lo).max_element() / FILL / SMALL as f32);
    let mut out = Vec::new();
    for y in 0..SMALL {
        for x in 0..SMALL {
            // (moyenne de 8 x 8 points ; un point transparent ne compte pas dans la couleur)
            let mut sum = [0.0_f32; 4];
            for k in 0..64 {
                let inside = Vec2::new((k % 8) as f32 + 0.5, (k / 8) as f32 + 0.5) / 8.0;
                let p = mid + (Vec2::new(x as f32, y as f32) + inside - SMALL as f32 * 0.5) * step;
                if p.min_element() < 0.0 || p.max_element() >= BIG as f32 {
                    continue;
                }
                let c = at(p.x as usize, p.y as usize);
                (0..3).for_each(|i| sum[i] += c[i] * c[3]);
                sum[3] += c[3];
            }
            // (un peu plus clair et plus vif : une petite image sur fond sombre)
            let c = Vec3::new(sum[0], sum[1], sum[2]) / sum[3].max(1.0) * 1.15;
            let vivid = Vec3::splat(c.dot(Vec3::new(0.3, 0.6, 0.1))).lerp(c, 1.25);
            out.extend(vivid.to_array().map(|v| (v + 0.5) as u8));
            out.push((sum[3] / 64.0 + 0.5) as u8);
        }
    }
    out
}

fn picture(size: u32, data: Option<Vec<u8>>) -> Image {
    let size = Extent3d { width: size, height: size, depth_or_array_layers: 1 };
    match data {
        Some(d) => Image::new(size, TextureDimension::D2, d, TextureFormat::Rgba8UnormSrgb, default()),
        None => Image::new_fill(size, TextureDimension::D2, &[0; 4], TextureFormat::Rgba8UnormSrgb, default()),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn icons(
    mut commands: Commands,
    (time, preparing, models): (Res<Time<Real>>, Res<Preparing>, Res<CarModels>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    (mut exit, thumbs): (EventWriter<AppExit>, Res<Thumbs>),
    mut cam: Query<(&mut Camera, &mut Projection, &mut Transform), With<ThumbCamera>>,
    // (voiture, l'entité posée, temps depuis, image de la caméra)
    mut state: Local<(usize, Option<Entity>, f32, Option<Handle<Image>>)>,
) {
    let (n, car, wait, target) = &mut *state;
    // (le temps que les modèles arrivent, et que les vignettes du Garage soient prises)
    let Ok(mut cam) = cam.get_single_mut() else { return };
    if time.elapsed_secs() < 6.0 || thumbs.waiting() > 0 {
        return;
    }
    let target = target.get_or_insert_with(|| {
        let mut img = picture(BIG, None);
        img.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
        let image = images.add(img);
        image
    });
    // (la caméra des vignettes : la seule qui n'a pas le ciel derrière elle)
    let (yaw, pitch) = (38.0_f32.to_radians(), 24.0_f32.to_radians());
    let at = PLACE + Vec3::Y * 0.8;
    *cam.0 = Camera {
        order: -2,
        target: RenderTarget::Image(target.clone()),
        clear_color: ClearColorConfig::Custom(Color::NONE),
        is_active: true,
        ..default()
    };
    *cam.1 = Projection::Perspective(PerspectiveProjection { fov: 0.36, far: 60.0, ..default() });
    *cam.2 = Transform::from_translation(at + Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos()) * 16.0).looking_at(at, Vec3::Y);
    *wait += time.delta_secs().min(0.1);
    let count = models.parts.len();
    if let Some(e) = *car {
        if *wait < 2.0 || preparing.count() > 0 {
            return;
        }
        let file = format!("{}/{}", env_or("BANC_ICONES", ".".to_string()), car_def(*n as u8).icon.rsplit('/').next().unwrap_or("voiture.png"));
        commands.spawn(Screenshot::image(target.clone())).observe(move |shot: Trigger<ScreenshotCaptured>| {
            let small = picture(SMALL, Some(shrink(&shot.event().0.data)));
            println!("ICONE {file} {:?}", small.try_into_dynamic().map(|i| i.save(&file).is_ok()).unwrap_or(false));
        });
        // (la photo part à la fin de cette image : la voiture reste encore un peu)
        commands.entity(e).insert(Leaving(0));
        (*car, *wait) = (None, 0.0);
        *n += 1;
        return;
    }
    if *wait < 0.5 {
        return;
    }
    if *n >= count {
        exit.send(AppExit::Success);
        return;
    }
    let e = spawn_show_car(&mut commands, &mut meshes, &mut materials, &models, *n as u8, CarLook::default(), 0, Transform::from_translation(PLACE));
    (*car, *wait) = (Some(e), 0.0);
}

#[derive(Component)]
pub(super) struct Leaving(u8);

pub(super) fn leave(mut commands: Commands, mut q: Query<(Entity, &mut Leaving)>) {
    for (e, mut l) in &mut q {
        l.0 += 1;
        if l.0 > 5 {
            commands.entity(e).despawn_recursive();
        }
    }
}
