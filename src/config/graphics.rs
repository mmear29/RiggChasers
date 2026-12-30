//! Réglages graphiques (onglet « Graphismes » des paramètres), gardés sur le
//! PC dans `saves/graphismes.json`. Aucun ne touche au jeu lui-même (conduite,
//! collisions...) : seulement à ce qui est dessiné et à son coût.
//!
//! - J : plein écran (par défaut) ou fenêtre
//! - A : synchro écran (sinon, images illimitées)
//! - B : ombres, et ombres allégées (2 couches jusqu'à 90 m au lieu de 4
//!   couches jusqu'à 1 km)
//! - C : arbres simplifiés (un seul objet d'environ 100 triangles)
//! - D : distance d'affichage limitée pour le petit décor (arbres, herbe,
//!   traces de pneus)
//! - E : décor fixe gardé seulement en mémoire graphique
//! - G : relief du sol en parallax (world/surface.rs)
//! - H : fumées en volumes, en images ou en boules (fx/smoke.rs)
//! - S : boue simple, en voxels, lisse ou en nappes (fx/mud.rs, fx/mud_lab.rs)
//! - I : décor 3D autour du circuit (world/scenery)
//! - L : image HDR et halo lumineux (fx/halo.rs)
//! - M : ombres des creux, calculées d'avance (content/hollows.rs)
//! - N : reflets du ciel (fx/reflections.rs)
//! - O : couleurs propres à chaque ciel, P : flou de vitesse (fx/finish.rs)
//! - R : style néon (fx/neon.rs)
//! - Q : résolution automatique, sur PC (config/auto_res.rs)
//! - K : téléphone debout, couleur de la console (ui/touch_hud.rs)
//! - F : qualité (Basse / Moyenne / Haute) qui règle tout d'un coup, et
//!   anticrénelage

use crate::*;
use bevy::render::view::VisibilityRange;
use bevy::window::{MonitorSelection, PresentMode, PrimaryWindow, WindowMode};
use serde::{Deserialize, Serialize};

pub(crate) const GRAPHICS_FILE: &str = saves!("graphismes.json");

// (distances d'affichage et ombres allégées : réglages VIEW_DIST_*, SHADOW_*
// dans config/tuning.rs, modifiables dans le menu de debug)

#[derive(Resource, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(default)]
pub(crate) struct Graphics {
    /// J : plein écran (sinon, une fenêtre)
    pub(crate) fullscreen: bool,
    /// A : images synchronisées sur l'écran (sinon illimitées)
    pub(crate) vsync: bool,
    /// B : ombres du soleil
    pub(crate) shadows: bool,
    /// B : ombres allégées
    pub(crate) light_shadows: bool,
    /// C : arbres simplifiés
    pub(crate) simple_trees: bool,
    /// D : distance d'affichage limitée pour le petit décor
    pub(crate) view_distance: bool,
    /// E : décor fixe seulement en mémoire graphique (au prochain lancement de partie)
    pub(crate) gpu_only_meshes: bool,
    /// F : anticrénelage (MSAA x4)
    pub(crate) antialiasing: bool,
    /// G : relief du sol en parallax (cailloux, boue) près de la caméra
    pub(crate) parallax: bool,
    /// H : comment les fumées sont faites (fx/smoke.rs)
    pub(crate) smoke: SmokeSystem,
    /// S : comment la boue de tout le monde est dessinée chez moi (fx/mud_lab.rs)
    pub(crate) mud: MudStyle,
    /// I : décor 3D autour du circuit (ville, volcan, lune, grenier, colisée, lagon)
    pub(crate) scenery: bool,
    /// L : ce qui brille déborde de lumière (fx/halo.rs)
    pub(crate) halo: bool,
    /// M : angles rentrants et dessous plus sombres (content/hollows.rs)
    pub(crate) hollows: bool,
    /// N : le ciel se reflète sur ce qui brille (fx/reflections.rs)
    pub(crate) reflections: bool,
    /// O : teintes et contraste propres à chaque ciel (fx/finish.rs)
    pub(crate) grading: bool,
    /// P : bords flous à grande vitesse (fx/finish.rs)
    pub(crate) speed_blur: bool,
    /// Q : 3D plus petite quand le PC ne suit pas (config/auto_res.rs)
    pub(crate) auto_res: bool,
    /// R : style néon (fx/neon.rs) ; pas encore sur téléphone
    pub(crate) neon: bool,
    /// K : téléphone debout, console grise (sinon à la couleur de la voiture)
    pub(crate) grey_shell: bool,
    /// T : bac à sable vivant derrière les menus (`src/sandbox`)
    pub(crate) sandbox: bool,
    /// Version des réglages d'office (voir `load`) ; 0 : fichier plus ancien
    #[serde(default)]
    version: u8,
}

/// 1 : décor 3D aussi en qualité basse sur téléphone ; 2 : halo lumineux ;
/// 3 : ombres des creux et reflets du ciel ; 4 : couleurs du ciel, flou de
/// vitesse et résolution automatique ; 5 : boue
const VERSION: u8 = 5;

/// Niveaux de qualité : chacun règle toutes les options
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Quality {
    Basse,
    Moyenne,
    Haute,
}

impl Quality {
    pub(crate) const ALL: [Quality; 3] = [Quality::Basse, Quality::Moyenne, Quality::Haute];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Quality::Basse => "Basse",
            Quality::Moyenne => "Moyenne",
            Quality::Haute => "Haute",
        }
    }

    pub(crate) fn preset(self) -> Graphics {
        match self {
            Quality::Basse => Graphics {
                fullscreen: true,
                vsync: true,
                shadows: false,
                light_shadows: true,
                simple_trees: true,
                view_distance: true,
                gpu_only_meshes: true,
                antialiasing: false,
                parallax: false,
                smoke: SmokeSystem::Images,
                mud: MudStyle::Old,
                // (un téléphone l'affiche à une trentaine d'images par seconde)
                scenery: cfg!(target_os = "android"),
                halo: false,
                // (presque gratuit, même sur téléphone)
                hollows: true,
                reflections: false,
                grading: false,
                speed_blur: false,
                auto_res: !cfg!(target_os = "android"),
                sandbox: true,
                neon: false,
                grey_shell: false,
                version: VERSION,
            },
            Quality::Moyenne => Graphics {
                fullscreen: true,
                vsync: true,
                shadows: true,
                light_shadows: true,
                simple_trees: true,
                view_distance: true,
                gpu_only_meshes: true,
                antialiasing: true,
                parallax: false,
                smoke: if cfg!(target_os = "android") { SmokeSystem::Images } else { SmokeSystem::Volumes },
                mud: if cfg!(target_os = "android") { MudStyle::Old } else { MudStyle::Voxels },
                scenery: true,
                halo: !cfg!(target_os = "android"),
                hollows: true,
                reflections: !cfg!(target_os = "android"),
                grading: !cfg!(target_os = "android"),
                speed_blur: !cfg!(target_os = "android"),
                auto_res: !cfg!(target_os = "android"),
                sandbox: true,
                neon: false,
                grey_shell: false,
                version: VERSION,
            },
            Quality::Haute => Graphics {
                fullscreen: true,
                vsync: true,
                shadows: true,
                light_shadows: false,
                simple_trees: false,
                view_distance: false,
                gpu_only_meshes: true,
                antialiasing: true,
                parallax: true,
                smoke: if cfg!(target_os = "android") { SmokeSystem::Images } else { SmokeSystem::Volumes },
                mud: if cfg!(target_os = "android") { MudStyle::Old } else { MudStyle::Voxels },
                scenery: true,
                halo: !cfg!(target_os = "android"),
                hollows: true,
                reflections: !cfg!(target_os = "android"),
                grading: !cfg!(target_os = "android"),
                speed_blur: !cfg!(target_os = "android"),
                auto_res: !cfg!(target_os = "android"),
                sandbox: true,
                neon: false,
                grey_shell: false,
                version: VERSION,
            },
        }
    }
}

impl Default for Graphics {
    fn default() -> Self {
        // (un téléphone est bien moins puissant qu'un PC)
        if cfg!(target_os = "android") { Quality::Basse } else { Quality::Moyenne }.preset()
    }
}

impl Graphics {
    /// Niveau de qualité correspondant aux options (None : réglage perso)
    pub(crate) fn quality(&self) -> Option<Quality> {
        Quality::ALL.into_iter().find(|q| {
            let p = q.preset();
            // (plein écran, synchro, résolution, néon et console ne font pas
            // partie du niveau de qualité ; ni laquelle des trois belles boues)
            self.keep(p) == *self
        })
    }

    /// Ces options, avec le plein écran, la synchro et la console choisis
    fn keep(&self, p: Graphics) -> Graphics {
        let mud = if p.mud != MudStyle::Old && self.mud != MudStyle::Old { self.mud } else { p.mud };
        Graphics { mud, fullscreen: self.fullscreen, vsync: self.vsync, auto_res: self.auto_res, sandbox: self.sandbox, neon: self.neon, grey_shell: self.grey_shell, version: self.version, ..p }
    }

    /// Qualité basse : ni reflet de la vitrine, ni faisceaux des autres
    /// voitures. Un téléphone y reste, même si une option a été changée.
    pub(crate) fn low(&self) -> bool {
        match self.quality() {
            Some(q) => q == Quality::Basse,
            None => cfg!(target_os = "android"),
        }
    }

    /// Niveau suivant (en gardant le plein écran et la synchro choisis)
    pub(crate) fn next_quality(&mut self) {
        let next = match self.quality() {
            Some(Quality::Basse) => Quality::Moyenne,
            Some(Quality::Moyenne) => Quality::Haute,
            Some(Quality::Haute) | None => Quality::Basse,
        };
        *self = self.keep(next.preset());
    }

    /// Plein écran sans bordure, sur l'écran où est la fenêtre : on passe à
    /// une autre application sans que l'image saute
    pub(crate) fn window_mode(&self) -> WindowMode {
        // (le banc d'essai garde sa fenêtre)
        if self.fullscreen && !cfg!(feature = "banc") {
            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
        } else {
            WindowMode::Windowed
        }
    }

    pub(crate) fn load() -> Self {
        let mut g: Graphics = std::fs::read_to_string(GRAPHICS_FILE).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        if !g.smoke.fits() {
            g.smoke = SmokeSystem::Images;
        }
        if cfg!(target_os = "android") {
            g.mud = MudStyle::Old;
        }
        if g.version < VERSION {
            // (téléphone : le décor était coupé d'office, on le rallume une fois)
            g.scenery |= g.version < 1 && cfg!(target_os = "android");
            // ce qui n'existait pas : éteint pour qui avait choisi la qualité
            // basse (sauf les ombres des creux, qui ne coûtent presque rien)
            let old = g.version;
            if old < 3 {
                (g.hollows, g.reflections) = (true, false);
            }
            if old < 2 {
                g.halo = false;
            }
            g.mud = MudStyle::Old;
            if old < 4 {
                (g.grading, g.speed_blur, g.auto_res) = (false, false, !cfg!(target_os = "android"));
            }
            let rich = g.quality() != Some(Quality::Basse) && !cfg!(target_os = "android");
            if old < 4 {
                (g.grading, g.speed_blur) = (rich, rich);
            }
            if rich {
                g.mud = MudStyle::Voxels;
            }
            if old < 3 {
                g.reflections = rich;
            }
            if old < 2 {
                g.halo = rich;
            }
            g.version = VERSION;
        }
        g
    }

    pub(crate) fn save(&self) {
        let _ = std::fs::create_dir_all(saves!(""));
        if let Ok(t) = serde_json::to_string_pretty(self) {
            if let Err(e) = std::fs::write(GRAPHICS_FILE, t) {
                warn!("Réglages graphiques non enregistrés : {e}");
            }
        }
    }

    /// Maillage du décor fixe, avec l'usage mémoire choisi (option E)
    pub(crate) fn static_mesh(&self, mut mesh: Mesh) -> Mesh {
        mesh.asset_usage = self.static_usage();
        mesh
    }

    /// Les maillages du décor fixe : gardés aussi en mémoire principale, ou
    /// seulement en mémoire graphique (option E)
    pub(crate) fn static_usage(&self) -> bevy::render::render_asset::RenderAssetUsages {
        use bevy::render::render_asset::RenderAssetUsages;
        if self.gpu_only_meshes {
            RenderAssetUsages::RENDER_WORLD
        } else {
            RenderAssetUsages::default()
        }
    }
}

/// Petit décor qui disparaît au-delà de cette distance (m) de la caméra
/// quand l'option D est cochée
#[derive(Component, Clone, Copy)]
pub(crate) struct FarCull(pub(crate) &'static crate::config::knobs::KF);

/// Applique les réglages : fenêtre, soleil, caméra, distances d'affichage.
/// (Arbres simplifiés : voir `rebuild_props` ; mémoire : au prochain circuit.)
#[allow(clippy::too_many_arguments)]
pub(crate) fn apply_graphics(
    mut commands: Commands,
    g: Res<Graphics>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut lights: Query<(Entity, &mut DirectionalLight)>,
    cams: Query<Entity, With<Camera>>,
    new_cams: Query<(), Added<Camera>>,
    all_far: Query<(Entity, &FarCull)>,
    new_far: Query<(Entity, &FarCull), Added<FarCull>>,
    mut seen: Local<u64>,
) {
    // (soleil ou caméra qui viennent d'apparaître, ou réglage changé dans le
    // menu de debug : on applique tout de nouveau)
    let new_light = lights.iter_mut().any(|(_, l)| l.is_added());
    let generation = knobs_generation();
    let tuned = *seen != generation;
    *seen = generation;
    let all = g.is_changed() || !new_cams.is_empty() || new_light || tuned;
    if all {
        if g.is_changed() {
            g.save();
        }
        for mut w in &mut windows {
            let mode = if g.vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
            if w.present_mode != mode {
                w.present_mode = mode;
            }
            let mode = g.window_mode();
            if w.mode != mode {
                w.mode = mode;
            }
        }
        for (e, mut light) in &mut lights {
            light.shadows_enabled = g.shadows;
            let cfg = if g.light_shadows {
                bevy::pbr::CascadeShadowConfigBuilder {
                    num_cascades: SHADOW_CASCADES.get().clamp(1, 4),
                    maximum_distance: SHADOW_DISTANCE.get(),
                    first_cascade_far_bound: SHADOW_FIRST_CASCADE.get().min(SHADOW_DISTANCE.get() * 0.9),
                    ..default()
                }
            } else {
                bevy::pbr::CascadeShadowConfigBuilder::default()
            };
            commands.entity(e).try_insert(cfg.build());
        }
        // (toutes les caméras de la fenêtre : même anticrénelage pour la 3D et l'interface)
        for e in &cams {
            commands.entity(e).try_insert(if g.antialiasing { Msaa::Sample4 } else { Msaa::Off });
        }
    }
    // distances d'affichage : tout le petit décor si l'option change, sinon
    // seulement ce qui vient d'apparaître
    let fade = VIEW_FADE.get();
    let range = |d: f32| VisibilityRange { start_margin: 0.0..0.0, end_margin: (d - fade).max(0.0)..(d + fade), use_aabb: false };
    let mut set = |e: Entity, far: &FarCull| {
        if g.view_distance {
            commands.entity(e).try_insert(range(far.0.get()));
        } else {
            commands.entity(e).remove::<VisibilityRange>();
        }
    };
    if g.is_changed() || tuned {
        for (e, far) in &all_far {
            set(e, far);
        }
    } else {
        for (e, far) in &new_far {
            set(e, far);
        }
    }
}

/// Position du soleil (hauteur et direction en degrés : `SUN_ELEVATION`,
/// `SUN_AZIMUTH`), tourné vers le centre du circuit
pub(crate) fn sun_transform() -> Transform {
    // (ciel avec éclairage assorti : le soleil est à la hauteur de l'astre peint)
    let elevation = sky_light().and_then(|s| s.elevation).unwrap_or(SUN_ELEVATION.get());
    let (el, az) = (elevation.to_radians(), SUN_AZIMUTH.get().to_radians());
    let dir = Vec3::new(el.cos() * az.sin(), el.sin(), el.cos() * az.cos());
    Transform::from_translation(dir * 144.0).looking_at(Vec3::ZERO, if el.cos().abs() < 1e-3 { Vec3::Z } else { Vec3::Y })
}

/// Soleil, lumière ambiante et ciel : suivent leurs réglages (menu de debug,
/// config de la partie)
pub(crate) fn apply_lighting(
    mut seen: Local<Option<(u64, Option<&'static str>, bool, bool)>>,
    graphics: Res<Graphics>,
    mut sun: Query<(&mut DirectionalLight, &mut Transform)>,
    mut ambient: ResMut<AmbientLight>,
    mut sky: ResMut<ClearColor>,
    (screen, ret): (Res<State<AppState>>, Res<SettingsReturn>),
) {
    // hors partie : la lumière du studio (Garage, vignettes), toujours la même
    let studio = !in_match(screen.get(), &ret);
    // (le ciel change aussi avec le circuit)
    let generation = (knobs_generation(), sky_light().map(|s| s.id), studio, graphics.scenery);
    let new_sun = sun.iter_mut().any(|(l, _)| l.is_added());
    if *seen == Some(generation) && !new_sun {
        return;
    }
    *seen = Some(generation);
    if studio {
        for (mut light, mut tf) in &mut sun {
            light.illuminance = GARAGE_LIGHT.get();
            light.color = Color::srgb(1.0, 0.96, 0.9);
            *tf = Transform::from_xyz(4.0, 9.0, 7.0).looking_at(Vec3::ZERO, Vec3::Y);
        }
        ambient.color = Color::srgb(0.85, 0.9, 1.0);
        ambient.brightness = GARAGE_AMBIENT.get();
        return;
    }
    // ciel choisi : sa lumière se multiplie aux réglages
    let sky_def = sky_light();
    // (grenier : le jour entre surtout par ses fenêtres, posées avec le décor)
    let indoors = graphics.scenery && sky_def.is_some_and(|s| s.id == "grenier");
    let soft = indoors && crate::world::scenery::light_scenery();
    let (sun_part, ambient_part) = if soft { (ATTIC_LIGHT_SUN.get(), ATTIC_LIGHT_AMBIENT.get()) } else if indoors { (ATTIC_SUN.get(), ATTIC_AMBIENT.get()) } else { (1.0, 1.0) };
    let tint = |c: Color, t: Option<[f32; 3]>| {
        let (c, t) = (c.to_srgba(), t.unwrap_or([1.0; 3]));
        Color::srgb(c.red * t[0], c.green * t[1], c.blue * t[2])
    };
    for (mut light, mut tf) in &mut sun {
        light.illuminance = SUN_ILLUMINANCE.get() * sky_def.map_or(1.0, |s| s.sun) * sun_part;
        light.color = tint(SUN_COLOR.col(), sky_def.map(|s| if soft { [1.0, 0.90, 0.74] } else { s.sun_color }));
        *tf = sun_transform();
    }
    // (allégé : l'ambiance remplace aussi le jour des fenêtres, presque blanc)
    ambient.color = tint(AMBIENT_COLOR.col(), sky_def.map(|s| if soft { [1.0, 0.93, 0.86] } else { s.ambient_color }));
    ambient.brightness = AMBIENT_BRIGHTNESS.get() * sky_def.map_or(1.0, |s| s.ambient) * ambient_part;
    sky.0 = SKY_COLOR.col();
}
