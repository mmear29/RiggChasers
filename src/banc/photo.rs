//! Photos prises par le jeu lui-même, HUD, chat et menus compris, même écran
//! éteint. (Les captures de Bevy sont prises avant le dessin d'egui.)
//!
//! Le temps d'une image, la fenêtre est remplacée par une texture à nous :
//! tout s'y dessine, egui compris, puis on la copie dans un fichier.

use crate::*;
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::view::{prepare_view_attachments, prepare_windows, ExtractedWindows};
use bevy::render::{Render, RenderApp, RenderSet};
use std::sync::Mutex;

/// Fichier à écrire à la prochaine image
static WANTED: Mutex<Option<String>> = Mutex::new(None);

pub(super) fn take(file: String) {
    println!("CAPTURE {file}");
    *WANTED.lock().unwrap() = Some(file);
}

#[derive(Resource, Default)]
struct Photo(Option<(Texture, TextureFormat, UVec2, String)>);

pub(super) fn plug(app: &mut App) {
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    render.init_resource::<Photo>();
    render.add_systems(Render, swap_window.in_set(RenderSet::ManageViews).after(prepare_windows).before(prepare_view_attachments).before(crate::config::last_pass::draw_aside));
    render.add_systems(Render, save_photo.in_set(RenderSet::Cleanup));
}

fn swap_window(mut windows: ResMut<ExtractedWindows>, device: Res<RenderDevice>, mut photo: ResMut<Photo>) {
    let mut wanted = WANTED.lock().unwrap();
    if wanted.is_none() {
        return;
    }
    // BANC_PHOTO_MENU=1 : la fenêtre du menu de debug détaché
    let other = std::env::var("BANC_PHOTO_MENU").is_ok();
    let id = if other { windows.windows.keys().copied().find(|w| Some(*w) != windows.primary) } else { windows.primary };
    let Some(id) = id else { return };
    let Some(window) = windows.windows.get_mut(&id) else { return };
    let (Some(format), true) = (window.swap_chain_texture_format, window.swap_chain_texture_view.is_some()) else { return };
    let format = format.add_srgb_suffix();
    let size = UVec2::new(window.physical_width, window.physical_height);
    let texture = device.create_texture(&TextureDescriptor {
        label: Some("photo du banc"),
        size: Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    window.swap_chain_texture_view = Some(texture.create_view(&TextureViewDescriptor::default()));
    photo.0 = wanted.take().map(|file| (texture, format, size, file));
}

fn save_photo(mut photo: ResMut<Photo>, device: Res<RenderDevice>, queue: Res<RenderQueue>) {
    let Some((texture, format, size, file)) = photo.0.take() else { return };
    // (la carte graphique veut des lignes multiples de 256 octets)
    let line = (size.x * 4).div_ceil(256) * 256;
    let buffer = device.create_buffer(&BufferDescriptor {
        label: Some("photo du banc"),
        size: (line * size.y) as u64,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        ImageCopyBuffer { buffer: &buffer, layout: ImageDataLayout { offset: 0, bytes_per_row: Some(line), rows_per_image: None } },
        Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(MapMode::Read, |_| {});
    device.poll(Maintain::Wait);
    let raw = slice.get_mapped_range();
    let blue_first = matches!(format, TextureFormat::Bgra8UnormSrgb | TextureFormat::Bgra8Unorm);
    let mut pixels = Vec::with_capacity((size.x * size.y * 4) as usize);
    for row in raw.chunks(line as usize) {
        for p in row[..(size.x * 4) as usize].chunks(4) {
            pixels.extend(if blue_first { [p[2], p[1], p[0], 255] } else { [p[0], p[1], p[2], 255] });
        }
    }
    let extent = Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 };
    let image = Image::new(extent, TextureDimension::D2, pixels, TextureFormat::Rgba8UnormSrgb, default());
    match image.try_into_dynamic().map(|i| i.save(&file)) {
        Ok(Ok(())) => {}
        e => println!("PHOTO ratée ({file}) : {e:?}"),
    }
}

/// BANC_PHOTOS="s,s" : photos à ces instants depuis le lancement, dans tous
/// les écrans (menus, salons...) ; le programme s'arrête après la dernière
pub(super) fn timed(time: Res<Time<Real>>, mut left: Local<Option<Vec<f32>>>, mut end: Local<f32>, mut exit: EventWriter<AppExit>) {
    let left = left.get_or_insert_with(|| super::env_or("BANC_PHOTOS", String::new()).split(',').filter_map(|s| s.trim().parse().ok()).collect());
    let t = time.elapsed_secs();
    if let Some(i) = left.iter().position(|s| t >= *s) {
        let at = left.remove(i);
        take(format!("{}/{}_{at}s.png", super::SHOTS_DIR, super::env_or("BANC_NOM", "photo".to_string())));
        *end = t + 0.6;
    } else if left.is_empty() && *end > 0.0 && t > *end {
        exit.send(AppExit::Success);
    }
}
