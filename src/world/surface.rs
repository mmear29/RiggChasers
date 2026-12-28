//! Matière du sol de la piste : textures de détail (asphalte d'après une
//! photo d'enrobé, terre, boue, herbe), boue mouillée, et parallax occlusion
//! mapping en option (Paramètres > Graphismes). Purement visuel : la conduite
//! et les ornières (vrai relief, voir terrain.rs) n'en dépendent pas.
//!
//! La texture (assets/textures/sol.png) est dessinée par `outils/sols.c` ; le
//! mélange se fait dans assets/shaders/sol.wgsl.

use crate::*;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::render::render_resource::{AsBindGroup, Extent3d, ShaderRef, ShaderType, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension};

pub(crate) const GROUND_TEXTURE: &str = "textures/sol.png";
/// Nombre de sols dans la texture : asphalte, terre, boue, herbe
const LAYERS: u32 = 4;

#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct GroundParams {
    a: Vec4,
    b: Vec4,
    sky: Vec4,
    depth: Vec4,
    mud: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct GroundExt {
    #[texture(100, dimension = "2d_array")]
    #[sampler(101)]
    pub(crate) detail: Handle<Image>,
    #[uniform(102)]
    pub(crate) params: GroundParams,
}

impl MaterialExtension for GroundExt {
    fn fragment_shader() -> ShaderRef {
        "shaders/sol.wgsl".into()
    }
}

pub(crate) type GroundMaterial = ExtendedMaterial<StandardMaterial, GroundExt>;

/// Le matériau du sol (un seul, gardé d'un circuit à l'autre)
#[derive(Resource)]
pub(crate) struct GroundSurface {
    pub(crate) material: Handle<GroundMaterial>,
    /// Texture en cours de chargement (telle que dans le fichier)
    source: Option<Handle<Image>>,
}

impl GroundSurface {
    /// La texture est arrivée (ou n'arrivera pas)
    pub(crate) fn loaded(&self) -> bool {
        self.source.is_none()
    }
}

fn sampler() -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        // (le sol est vu de biais : sans ça, il serait flou au loin)
        anisotropy_clamp: 8,
        ..default()
    })
}

/// Tableau de textures (carrés de `size` pixels empilés, un par couche) avec toutes ses tailles réduites :
/// sans elles, le gravier scintillerait au loin
pub(crate) fn layered(size: u32, layers: u32, pixels: &[u8]) -> Image {
    let levels = size.ilog2() + 1;
    let bytes = (size * size * 4) as usize;
    let mut data = Vec::with_capacity(bytes * layers as usize * 4 / 3 + 64);
    for layer in pixels.chunks_exact(bytes) {
        let (mut s, mut cur) = (size as usize, layer.to_vec());
        loop {
            data.extend_from_slice(&cur);
            if s == 1 {
                break;
            }
            let h = s / 2;
            let mut next = vec![0u8; h * h * 4];
            for y in 0..h {
                for x in 0..h {
                    for c in 0..4 {
                        let at = |i: usize, j: usize| cur[((y * 2 + j) * s + x * 2 + i) * 4 + c] as u32;
                        next[(y * h + x) * 4 + c] = ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
                    }
                }
            }
            s = h;
            cur = next;
        }
    }
    let mut img = Image { asset_usage: RenderAssetUsages::RENDER_WORLD, ..default() };
    img.texture_descriptor.size = Extent3d { width: size, height: size, depth_or_array_layers: layers };
    img.texture_descriptor.dimension = TextureDimension::D2;
    img.texture_descriptor.format = TextureFormat::Rgba8Unorm;
    img.texture_descriptor.mip_level_count = levels;
    img.data = data;
    img.sampler = sampler();
    img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() });
    img
}

pub(crate) fn setup_ground_surface(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<GroundMaterial>>,
) {
    // en attendant la texture : un sol neutre et lisse
    let neutral = images.add(layered(1, LAYERS, &[128, 128, 128, 128].repeat(LAYERS as usize)));
    let material = materials.add(ExtendedMaterial {
        base: StandardMaterial {
            base_color: Color::WHITE, // la couleur vient des sommets
            perceptual_roughness: 0.95,
            ..default()
        },
        extension: GroundExt { detail: neutral, params: ground_params(false, None) },
    });
    let source = asset_server.load_with_settings(GROUND_TEXTURE, |s: &mut ImageLoaderSettings| {
        s.is_srgb = false;
        s.asset_usage = RenderAssetUsages::MAIN_WORLD;
    });
    commands.insert_resource(GroundSurface { material, source: Some(source) });
}

fn ground_params(parallax: bool, sky: Option<[f32; 3]>) -> GroundParams {
    let sky = sky.map_or_else(
        || {
            let c = SKY_COLOR.col().to_linear();
            Vec3::new(c.red, c.green, c.blue)
        },
        |c| {
            let c = Color::srgb(c[0], c[1], c[2]).to_linear();
            Vec3::new(c.red, c.green, c.blue)
        },
    );
    GroundParams {
        a: Vec4::new(SOIL_TILE.get().max(0.1), SOIL_BUMP.get(), SOIL_CONTRAST.get(), SOIL_WET.get()),
        b: Vec4::new(if SOIL_LIGHT.get() { 2.0 } else { parallax as u8 as f32 }, SOIL_POM_DEPTH.get(), SOIL_POM_DISTANCE.get().max(1.0), SOIL_POM_LAYERS.get().max(4) as f32),
        sky: sky.extend(SOIL_REFLECT.get()),
        // (les mêmes que dans outils/sols.c, pour un carreau de 1,6 m)
        depth: Vec4::new(0.022, 0.035, 0.045, 0.03),
        mud: (SOIL_MUD_SKY_COLOR.col().to_linear().to_vec3() * SOIL_MUD_SKY.get()).extend(1.0),
    }
}

/// Texture arrivée, réglages, ciel ou option parallax changés : le matériau suit
pub(crate) fn update_ground_surface(
    mut surface: ResMut<GroundSurface>,
    graphics: Res<Graphics>,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<GroundMaterial>>,
    mut last: Local<Option<GroundParams>>,
) {
    let mut new_image = None;
    if let Some(src) = surface.source.clone() {
        if let Some(img) = images.get(&src) {
            let s = img.width();
            if s.is_power_of_two() && img.height() == s * LAYERS && img.data.len() == (s * s * 4 * LAYERS) as usize {
                new_image = Some(layered(s, LAYERS, &img.data));
            } else {
                warn!("{GROUND_TEXTURE} : taille ou format inattendu, sol sans texture");
            }
            surface.source = None;
        } else if asset_server.load_state(&src).is_failed() {
            warn!("{GROUND_TEXTURE} introuvable : sol sans texture");
            surface.source = None;
        }
    }
    let params = ground_params(graphics.parallax, current_sky().map(|s| s.horizon));
    if new_image.is_none() && *last == Some(params) {
        return;
    }
    let new_image = new_image.map(|i| images.add(i));
    let Some(m) = materials.get_mut(&surface.material) else { return };
    if let Some(h) = new_image {
        m.extension.detail = h;
    }
    m.extension.params = params;
    *last = Some(params);
}
