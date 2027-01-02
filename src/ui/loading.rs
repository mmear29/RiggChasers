//! Écran de chargement : du clic sur « Jouer » jusqu'à ce que tout soit prêt
//! (piste, voitures, camion, station, ciel, décor, programmes de la carte
//! graphique). Il ne se montre que quand le circuit se construit : pas à la
//! manche suivante, ni en rejouant.
//!
//! Construire le circuit fige l'image un moment. On retient donc le départ
//! (`hold_start`) le temps que l'écran de chargement soit affiché ; ensuite la
//! partie se prépare derrière lui, jeu en pause.
//!
//! Départ commun : en réseau, chacun dit à l'hôte qu'il a fini, et personne
//! ne joue avant que l'hôte ait donné le départ (`Lobby::give_start`). En
//! multijoueur local, on attend les voitures et les vues de tous.
//!
//! Ensuite, et à chaque manche, la partie se montre, toujours figée : la caméra
//! descend du ciel en `START_HOLD` secondes (`descent`, lue par `camera.rs`),
//! un compte à rebours de `START_COUNT`, puis « GO !! » et on roule.

use super::pen::*;
use super::race_hud::{GOLD, ORANGE, PINK};
use crate::world::booth::Preparing;
use crate::world::surface::GroundSurface;
use crate::*;
use bevy::asset::{LoadState, UntypedAssetId};
use bevy::core_pipeline::Skybox;
use bevy::ecs::system::SystemParam;
use bevy::scene::SceneInstance;
use bevy_egui::egui::{self, Color32};

/// Images où l'écran doit avoir été dessiné avant de construire le circuit
const SHOWN: u32 = 3;
/// Images de suite où tout est prêt, avant de montrer la partie
const CALM: u32 = 12;
/// Images où le temps s'écoule encore au début d'une manche : voitures et
/// camion se remettent en place, ce qu'ils ne font pas quand il est arrêté
const SETTLE: u32 = 3;
/// Durée minimale (s) : sur un PC rapide, l'écran ne ferait que clignoter
const SHORTEST: f32 = 0.8;
/// On n'attend jamais plus longtemps (s) : un fichier abîmé ne doit pas
/// empêcher de jouer
const PATIENCE: f32 = 45.0;

#[derive(Default, Clone, Copy, PartialEq)]
enum Step {
    #[default]
    Off,
    /// Affiché, la partie n'a pas commencé (images déjà dessinées)
    Before(u32),
    /// La partie se prépare derrière (images de suite où tout est prêt)
    Behind(u32),
    /// Chargée par tous : on la voit, figée jusqu'à « GO !! » (temps passé, s)
    Count(f32),
    /// Partie : « GO !! » s'efface (temps passé, s)
    Go(f32),
}

#[derive(Resource, Default)]
pub(crate) struct Loading {
    step: Step,
    /// Temps passé (s), et part déjà chargée (0 à 1)
    time: f32,
    share: f32,
    /// Le plus de programmes en attente à la fois
    most: usize,
    /// Tout est prêt ici ; en réseau, on attend encore les autres
    ready: bool,
    /// Manche suivante ou partie rejouée : le circuit est déjà là, on attend
    /// sans écran de chargement (on voit le circuit du ciel)
    quick: bool,
    /// Images passées depuis le début de la manche (voir `SETTLE`)
    settled: u32,
    /// Partie dont le départ est donné ou en cours (`MatchSetup::epoch`)
    epoch: Option<u32>,
}

impl Loading {
    /// La partie n'a pas commencé : chargement ou compte à rebours
    pub(crate) fn on(&self) -> bool {
        !matches!(self.step, Step::Off | Step::Go(_))
    }
}

impl Loading {
    /// Place de la caméra avant le départ : 0 dans le ciel, 1 derrière la
    /// voiture ; rien : la caméra est à son joueur
    pub(crate) fn descent(&self) -> Option<f32> {
        match self.step {
            // (écran de chargement : d'abord la vue de la voiture, puis celle
            // du ciel, pour que la carte graphique prépare les deux)
            Step::Behind(calm) if self.quick || self.ready || calm >= CALM / 2 => Some(0.0),
            Step::Count(t) if t < START_HOLD.get() => Some(t / START_HOLD.get()),
            Step::Count(_) => Some(1.0),
            _ => None,
        }
    }
}

/// Condition de système : la partie n'est pas retenue par l'écran de
/// chargement (sinon elle se poserait sur le circuit d'avant)
pub(crate) fn not_held(loading: Res<Loading>) -> bool {
    !matches!(loading.step, Step::Before(_))
}

/// Condition de système : la partie a commencé (ni chargement, ni compte à
/// rebours)
pub(crate) fn started(loading: Res<Loading>) -> bool {
    !loading.on()
}

/// Retient l'entrée en partie jusqu'à ce que l'écran de chargement se voie
pub(crate) fn hold_start(mut loading: ResMut<Loading>, mut next: ResMut<NextState<AppState>>, screen: Res<State<AppState>>, ret: Res<SettingsReturn>) {
    // (le banc d'essai compte ses secondes depuis le départ : il s'en passe,
    // sauf BANC_CHARGEMENT=1)
    #[cfg(feature = "banc")]
    if std::env::var("BANC_CHARGEMENT").is_err() {
        return;
    }
    let wanted = match *next {
        NextState::Pending(s) => Some(s),
        NextState::Unchanged => None,
    };
    match (loading.step, wanted) {
        (Step::Off | Step::Go(_), Some(AppState::Playing)) if !racing(screen.get(), &ret) => {
            *loading = Loading { step: Step::Before(0), epoch: loading.epoch, ..default() };
            *next = NextState::Unchanged;
        }
        // (autre écran demandé entre-temps : partie annulée)
        (Step::Before(_), Some(s)) if s != AppState::Playing => loading.step = Step::Off,
        (Step::Before(n), _) if n >= SHOWN => {
            loading.step = Step::Behind(0);
            next.set(AppState::Playing);
        }
        (Step::Before(_), Some(_)) => *next = NextState::Unchanged,
        _ => {}
    }
}

/// Tout ce qu'une partie doit avoir chargé
#[derive(SystemParam)]
pub(crate) struct Needs<'w, 's> {
    server: Res<'w, AssetServer>,
    materials: Res<'w, Assets<StandardMaterial>>,
    surface: Res<'w, GroundSurface>,
    preparing: Res<'w, Preparing>,
    spawner: Res<'w, SceneSpawner>,
    chunks: Query<'w, 's, (), Or<(With<TerrainChunk>, With<crate::sphere::ground::SphereGround>)>>,
    cars: Query<'w, 's, (&'static DrivenCar, Has<LocalCar>, Has<Seat>)>,
    play: Res<'w, LocalPlay>,
    views: Query<'w, 's, Has<Skybox>, With<PlayerView>>,
    reflections: Query<'w, 's, (), (With<PlayerView>, With<crate::fx::reflections::ReflectionsComing>)>,
    scenes: Query<'w, 's, (&'static SceneRoot, Option<&'static SceneInstance>)>,
    meshes: Query<'w, 's, &'static Mesh3d>,
}

impl Needs<'_, '_> {
    fn arriving(&self, id: impl Into<UntypedAssetId>) -> bool {
        matches!(self.server.get_load_state(id), Some(LoadState::Loading))
    }

    /// Part prête (1 : tout). `most` : le plus de programmes vus en attente
    pub(crate) fn share(&self, most: &mut usize) -> f32 {
        // la piste, et toutes les voitures d'ici à leur place (celles de tous
        // les joueurs sur le même écran, chacun avec sa vue)
        let seats = self.cars.iter().filter(|c| c.2).count();
        let placed = self.cars.iter().all(|c| c.0.placed_as.is_some() || c.0.out) && self.cars.iter().any(|c| c.1);
        let track = !self.chunks.is_empty() && placed && seats >= self.play.seats.len() && self.views.iter().count() >= self.play.views();
        // le ciel, ses reflets, et les images de son décor, quel qu'il soit
        let sky = (current_sky().is_none() || self.views.iter().all(|s| s)) && self.reflections.is_empty() && !crate::world::scenery::images_arriving(&self.server);
        // voitures, camion, station, objets du circuit
        let (mut models, mut there) = (0, 0);
        for (root, instance) in &self.scenes {
            models += 1;
            let failed = matches!(self.server.get_load_state(root.0.id()), Some(LoadState::Failed(_)));
            there += (failed || instance.is_some_and(|i| self.spawner.instance_is_ready(**i))) as usize;
        }
        // textures et maillages lus dans des fichiers
        let images = self.surface.loaded()
            && !self.meshes.iter().any(|m| self.arriving(m.0.id()))
            && !self.materials.iter().any(|(_, m)| {
                [&m.base_color_texture, &m.emissive_texture, &m.normal_map_texture, &m.metallic_roughness_texture, &m.occlusion_texture].into_iter().flatten().any(|t| self.arriving(t.id()))
            });
        // programmes de la carte graphique
        let waiting = self.preparing.count();
        *most = waiting.max(*most);
        let programs = 1.0 - waiting as f32 / (*most).max(1) as f32;
        (track as u8 as f32 + sky as u8 as f32 + images as u8 as f32 + there as f32 / models.max(1) as f32 + programs) / 5.0
    }
}

/// Surveille le chargement, et rend la main quand tout est prêt
pub(crate) fn watch_loading(
    mut loading: ResMut<Loading>,
    needs: Needs,
    (real, mut time): (Res<Time<Real>>, ResMut<Time<Virtual>>),
    (screen, ret, net, mut lobby): (Res<State<AppState>>, Res<SettingsReturn>, Res<Net>, ResMut<Lobby>),
    (setup, mut game): (Res<MatchSetup>, ResMut<TeamGame>),
) {
    let online = net.enabled && lobby.active();
    // une manche ou une partie a commencé sur le même circuit : même départ
    let playing = racing(screen.get(), &ret) && setup.in_match;
    #[cfg(feature = "banc")]
    let playing = playing && std::env::var("BANC_CHARGEMENT").is_ok();
    if playing && loading.epoch != Some(setup.epoch) && !matches!(loading.step, Step::Before(_)) {
        let step = if let Step::Behind(_) = loading.step { loading.step } else { Step::Behind(0) };
        let quick = loading.quick || step != loading.step;
        *loading = Loading { step, epoch: Some(setup.epoch), quick, time: loading.time * !quick as u8 as f32, share: loading.share, most: loading.most, ready: false, settled: 0 };
    }
    if let Step::Count(t) = loading.step {
        if !racing(screen.get(), &ret) {
            // (renvoyé aux menus)
            loading.step = Step::Off;
            time.unpause();
            return;
        }
        let t = t + real.delta_secs();
        // (« Manche 2 » se lit pendant la descente, puis laisse la place)
        if t >= START_HOLD.get() && game.flash.is_some() {
            game.flash = None;
        }
        if t < START_HOLD.get() + START_COUNT.get() as f32 {
            loading.step = Step::Count(t);
            time.pause();
        } else {
            info!("GO : la partie commence");
            loading.step = Step::Go(0.0);
            // (menu ouvert : lui seul arrête le temps, et jamais en réseau)
            if online || *screen.get() != AppState::Settings {
                time.unpause();
            }
        }
        return;
    }
    if let Step::Go(t) = loading.step {
        let t = t + real.delta_secs();
        loading.step = if t < START_GO.get() { Step::Go(t) } else { Step::Off };
    }
    let Step::Behind(calm) = loading.step else {
        // (partie en réseau sans écran de chargement, comme une manche
        // suivante : personne ne doit nous attendre)
        if online && !loading.on() && racing(screen.get(), &ret) && !lobby.is_loaded() {
            lobby.set_loaded();
        }
        return;
    };
    loading.time += real.delta_secs();
    if !racing(screen.get(), &ret) {
        // (pas encore entré dans la partie, ou renvoyé aux menus)
        if loading.time > 2.0 {
            loading.step = Step::Off;
            time.unpause();
        }
        return;
    }
    loading.settled += 1;
    if loading.settled <= SETTLE {
        time.unpause();
    } else {
        time.pause();
    }
    let mut most = loading.most;
    let share = needs.share(&mut most);
    loading.most = most;
    loading.share = loading.share.max(share);
    let late = loading.time > PATIENCE;
    loading.step = if share >= 0.9999 { Step::Behind(calm + 1) } else { Step::Behind(0) };
    #[cfg(feature = "banc")]
    if loading.time < crate::banc::env_or("BANC_LENT", 0.0) {
        return;
    }
    if !loading.ready {
        if (calm < CALM || loading.time < SHORTEST && !loading.quick) && !late {
            return;
        }
        loading.ready = true;
        info!("Partie chargée en {:.1} s", loading.time);
    }
    if online {
        if !lobby.is_loaded() {
            lobby.set_loaded();
        }
        if !lobby.everyone_loaded() {
            return;
        }
        info!("Départ commun, {:.1} s après le début du chargement", loading.time);
    }
    if late && share < 0.9999 {
        warn!("Chargement : tout n'est pas arrivé après {PATIENCE:.0} s ({:.0} %), on joue quand même", share * 100.0);
    }
    loading.step = Step::Count(0.0);
}

/// « On attend ... » : ceux qui chargent encore
fn late_players(net: &Net, lobby: &Lobby) -> String {
    let me = net.my_index.unwrap_or(0);
    let late: Vec<&str> = lobby.info.players.iter().filter(|p| p.loading && p.index != me).map(|p| p.pseudo.as_str()).collect();
    if late.is_empty() { "On attend les autres joueurs".to_string() } else { format!("On attend {}", late.join(", ")) }
}

/// Compte à rebours, puis « GO !! » : l'écriture du HUD, au milieu de l'image
/// de chaque joueur (`views` : parts de l'écran)
fn draw_count(ctx: &egui::Context, step: Step, views: usize) {
    let (text, age, long, color) = match step {
        Step::Count(t) if t >= START_HOLD.get() => {
            let t = t - START_HOLD.get();
            let left = START_COUNT.get().saturating_sub(t as usize);
            let color = [GOLD, ORANGE, PINK][left.clamp(1, 3) - 1];
            (left.to_string(), t.fract(), 1.0, color)
        }
        Step::Go(t) => ("GO !!".to_string(), t, START_GO.get(), GOLD),
        _ => return,
    };
    if !hud_fonts_ready(ctx) {
        return;
    }
    let screen = ctx.screen_rect();
    // (téléphone debout : l'image du jeu n'occupe que le haut)
    let area = if touch_portrait() {
        let r = TouchLayout::new(Vec2::new(screen.width(), screen.height())).picture();
        egui::Rect::from_min_max(egui::pos2(r.min.x, r.min.y), egui::pos2(r.max.x, r.max.y))
    } else {
        screen
    };
    // il tombe en grand, se pose, puis s'efface en fin de seconde (tailles
    // rondes : chacune est une image de plus à dessiner pour egui)
    let drop = (1.0 - age / 0.16).max(0.0);
    let size = 340.0 * (1.0 + 0.9 * drop * drop);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("depart")));
    for n in 0..views {
        let r = view_rect(views, n);
        let middle = area.min + area.size() * egui::vec2(r.center().x, r.center().y);
        let s = (area.width() * r.width() / 1100.0).min(area.height() * r.height() / 1080.0) * START_SIZE.get();
        let mut pen = Pen::canvas(ctx, Vec2::new(middle.x, middle.y), s);
        pen.painter = painter.clone();
        pen.fade = (age / 0.08).min(1.0) * ((long - age) / 0.22).clamp(0.0, 1.0);
        // (au-dessus du milieu, où est la voiture)
        pen.text(0.0, -70.0, &text, ink((size / 34.0).round() * 34.0, color).mid().edge(14.0));
    }
}

/// L'écran lui-même : un fond uni, un mot, le nom du circuit et une barre
pub(crate) fn draw_loading(mut contexts: bevy_egui::EguiContexts, mut loading: ResMut<Loading>, active: Res<ActiveCircuit>, (net, lobby, screen, play): (Res<Net>, Res<Lobby>, Res<State<AppState>>, Res<LocalPlay>)) {
    if loading.step == Step::Off {
        return;
    }
    let Some(ctx) = contexts.try_ctx_mut().cloned() else { return };
    if loading.quick && matches!(loading.step, Step::Behind(_)) {
        // (manche suivante : on attend les autres devant le circuit)
        if loading.ready && net.enabled && hud_fonts_ready(&ctx) {
            let r = ctx.screen_rect();
            let pen = Pen::canvas(&ctx, Vec2::new(r.center().x, r.center().y), r.width().min(r.height()) / 720.0);
            pen.text(0.0, 0.0, &late_players(&net, &lobby), ink(34.0, WHITE).mid().edge(3.0));
        }
        return;
    }
    if matches!(loading.step, Step::Count(_) | Step::Go(_)) {
        // (menu ouvert pendant « GO !! » : pas par-dessus)
        if *screen.get() == AppState::Playing {
            draw_count(&ctx, loading.step, play.views());
        }
        return;
    }
    let area = ctx.screen_rect();
    // (par-dessus tout : HUD, clavier, menus)
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Debug, egui::Id::new("chargement")));
    painter.rect_filled(area, 0.0, NAVY);
    // (les polices arrivent une image plus tard, la toute première fois)
    if !hud_fonts_ready(&ctx) {
        return;
    }
    if let Step::Before(n) = &mut loading.step {
        *n += 1;
    }
    let s = area.width().min(area.height()) / 720.0;
    let mut pen = Pen::canvas(&ctx, Vec2::new(area.center().x, area.center().y), s);
    pen.painter = painter;
    let waiting = loading.ready && net.enabled;
    draw_bar(&pen, if waiting { "Prêt !" } else { "Chargement..." }, &active.data.name, loading.share);
    if waiting {
        pen.text(0.0, 116.0, &late_players(&net, &lobby), ink(24.0, WHITE).mid());
    }
}

/// Un mot, un nom, et la barre qui se remplit
fn draw_bar(pen: &Pen, title: &str, name: &str, share: f32) {
    pen.text(0.0, -30.0, title, ink(64.0, WHITE).mid());
    pen.text(0.0, 22.0, name, ink(30.0, GOLD).mid());
    const W: f32 = 480.0;
    pen.rect(-W * 0.5, 60.0, W, 18.0, 9.0, Color32::from_rgb(0x0C, 0x18, 0x30));
    let share = 0.04 + 0.96 * share;
    pen.rect(-W * 0.5, 60.0, W * share, 18.0, 9.0, blend(&[PINK, ORANGE, GOLD], share));
}

/// Le nom du jeu, en haut des écrans de chargement de l'accueil. Le logo (du
/// jeu ou de l'entreprise) viendra ici, à cette place
fn draw_logo(pen: &Pen) {
    pen.text(0.0, -150.0, "RING RACERS", Ink { spacing: 3.0, ..ink(96.0, WHITE) }.mid());
}

/// Au lancement, et au retour d'une partie : l'accueil se cache le temps que
/// son bac à sable soit prêt, puis apparaît en fondu
pub(crate) fn draw_home_loading(mut contexts: bevy_egui::EguiContexts, sandbox: Res<crate::sandbox::Sandbox>, screen: Res<State<AppState>>) {
    let cover = sandbox.cover(screen.get());
    if cover <= 0.0 {
        return;
    }
    let Some(ctx) = contexts.try_ctx_mut().cloned() else { return };
    let area = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Debug, egui::Id::new("chargement_accueil")));
    painter.rect_filled(area, 0.0, NAVY.gamma_multiply(cover));
    if !hud_fonts_ready(&ctx) {
        return;
    }
    let mut pen = Pen::canvas(&ctx, Vec2::new(area.center().x, area.center().y), area.width().min(area.height()) / 720.0);
    pen.painter = painter;
    pen.fade = cover;
    draw_logo(&pen);
    draw_bar(&pen, "Chargement...", "", sandbox.share);
}

// ───────────────────────────── Garage ─────────────────────────────

/// Écran de chargement du Garage : il le cache tant que la voiture, le décor et
/// les vignettes ne sont pas prêts, puis s'efface en fondu
#[derive(Resource, Default)]
pub(crate) struct GarageLoading {
    on: bool,
    /// Images dessinées, images de suite où tout est prêt, temps passé (s)
    frames: u32,
    calm: u32,
    time: f32,
    share: f32,
    /// Le plus de programmes, et de vignettes, en attente à la fois
    most: usize,
    photos: usize,
    /// Ce qu'il reste du fondu (1 : opaque)
    fade: f32,
}

/// Condition de système : on peut se servir du Garage
pub(crate) fn garage_ready(loading: Option<Res<GarageLoading>>) -> bool {
    loading.is_none_or(|l| !l.on)
}

/// Condition de système : l'écran de chargement se voit, on peut monter le
/// décor derrière lui (ce qui fige l'image un moment)
pub(crate) fn garage_covered(loading: Option<Res<GarageLoading>>) -> bool {
    loading.is_none_or(|l| !l.on || l.frames >= SHOWN)
}

pub(crate) fn open_garage_loading(mut loading: ResMut<GarageLoading>) {
    *loading = GarageLoading { on: true, fade: 1.0, ..default() };
}

pub(crate) fn garage_loading(
    mut contexts: bevy_egui::EguiContexts,
    mut l: ResMut<GarageLoading>,
    (time, screen, preparing): (Res<Time<Real>>, Res<State<AppState>>, Res<Preparing>),
    thumbs: Res<crate::world::booth::Thumbs>,
    children: Query<&Children>,
    scenes: Query<(&SceneRoot, Option<&SceneInstance>)>,
    car: Query<Entity, With<crate::world::booth::BoothCar>>,
    (server, spawner): (Res<AssetServer>, Res<SceneSpawner>),
    (graphics, views): (Res<Graphics>, Query<Has<bevy::pbr::environment_map::EnvironmentMapLight>, With<PlayerView>>),
) {
    if *screen.get() != AppState::Garage || l.fade <= 0.0 {
        return;
    }
    let Some(ctx) = contexts.try_ctx_mut().cloned() else { return };
    if l.on {
        l.time += time.delta_secs();
        // les pièces de la voiture exposée
        let (mut parts, mut there) = (0, 0);
        for (root, instance) in car.iter().flat_map(|c| children.iter_descendants(c)).filter_map(|e| scenes.get(e).ok()) {
            parts += 1;
            let failed = matches!(server.get_load_state(root.0.id()), Some(LoadState::Failed(_)));
            there += (failed || instance.is_some_and(|i| spawner.instance_is_ready(**i))) as usize;
        }
        let shining = !crate::fx::reflections::studio_shines(&graphics) || views.iter().all(|v| v);
        let built = !car.is_empty() && there == parts && shining;
        let waiting = preparing.count();
        l.most = l.most.max(waiting);
        let photos = thumbs.waiting();
        let ready = built && waiting == 0 && photos == 0;
        l.calm = if ready { l.calm + 1 } else { 0 };
        l.photos = l.photos.max(photos);
        let left = |now: usize, most: usize| 1.0 - now as f32 / most.max(1) as f32;
        let share = if built { 0.4 + 0.3 * left(waiting, l.most) + 0.3 * left(photos, l.photos) } else { 0.4 * there as f32 / parts.max(1) as f32 };
        l.share = l.share.max(share);
        // (jamais plus longtemps que ça, même si un fichier manque)
        if l.calm >= CALM || l.time > 20.0 {
            info!("Garage chargé en {:.1} s", l.time);
            l.on = false;
        }
    } else {
        l.fade -= time.delta_secs() / 0.25;
    }
    let area = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Debug, egui::Id::new("chargement_garage")));
    painter.rect_filled(area, 0.0, NAVY.gamma_multiply(l.fade.clamp(0.0, 1.0)));
    l.frames += 1;
    if !hud_fonts_ready(&ctx) {
        return;
    }
    let mut pen = Pen::canvas(&ctx, Vec2::new(area.center().x, area.center().y), area.width().min(area.height()) / 720.0);
    pen.painter = painter;
    pen.fade = l.fade.clamp(0.0, 1.0);
    draw_bar(&pen, "Chargement...", "Garage", l.share);
}
