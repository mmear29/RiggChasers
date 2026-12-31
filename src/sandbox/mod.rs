//! Le bac à sable : un petit terrain vivant derrière le menu principal et le
//! salon en ligne. On y roule en attendant la partie, avec la même conduite
//! qu'ailleurs, vu du ciel ; les PNJ choisis y attendent, garés.
//!
//! C'est un circuit comme un autre (`CircuitData::sandbox`), donc modifiable
//! dans l'éditeur, mais absent de la liste des circuits. Pas de camion, ni
//! d'objets, ni de dégâts, ni de tours. Un bac peut avoir une saison : il
//! remplace l'autre entre ses deux dates.
//!
//! Le monde n'est construit qu'une fois l'écran de chargement affiché
//! (`ui/loading.rs`) ; il s'efface quand tout est prêt (`Sandbox::cover`). Le
//! bac reste en place pendant le Garage : on en revient aussitôt. L'option
//! graphique « Bac à sable » l'éteint : il ne reste alors qu'un fond uni.

pub(crate) mod choice;
mod online;
mod parked;

use crate::ui::loading::Needs;
use crate::*;
pub(crate) use choice::LobbyChoice;
pub(crate) use online::WORLD_SANDBOX;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

/// Le bac d'origine (nom du fichier sans .json)
pub(crate) const SANDBOX_ID: &str = "bac_a_sable";
/// Celui de l'hôte, en ligne
const HOSTED_ID: &str = "bac_de_l_hote";
/// Contenu du bac d'origine, au cas où le fichier manquerait
const ORIGINAL: &str = include_str!("../../assets/circuits/bac_a_sable.json");
/// Champ de vision de la vue du ciel (rad) : étroit, elle est presque à plat
pub(crate) const SKY_FOV: f32 = 0.6;
/// Images où le fond doit s'être montré avant de construire (l'image se fige)
const SHOWN: u32 = 5;
/// Images de suite où tout est prêt avant d'effacer le fond
const CALM: u32 = 6;
/// On n'attend jamais plus longtemps (s)
const PATIENCE: f32 = 30.0;

/// Le bac peut vivre derrière les menus (voir `warm_up`)
static ON: AtomicBool = AtomicBool::new(false);
/// Une page est ouverte par-dessus, ou l'on écrit : la voiture ne répond plus
static BUSY: AtomicBool = AtomicBool::new(false);

/// Le bac vit derrière cet écran
pub(crate) fn sandbox_shown(screen: &AppState, ret: &SettingsReturn) -> bool {
    ON.load(Ordering::Relaxed) && belongs(screen, ret)
}

/// Écrans derrière lesquels le bac a sa place
fn belongs(screen: &AppState, ret: &SettingsReturn) -> bool {
    match screen {
        AppState::Settings => !matches!(ret.0, AppState::Playing | AppState::GameOver),
        s => matches!(s, AppState::MainMenu | AppState::Lobby | AppState::Join | AppState::EditorMenu),
    }
}

/// Il est gardé tel quel le temps du Garage
pub(crate) fn sandbox_kept(screen: &AppState) -> bool {
    ON.load(Ordering::Relaxed) && *screen == AppState::Garage
}

/// Il se voit derrière l'accueil ou le salon
pub(crate) fn behind_home(screen: &AppState) -> bool {
    ON.load(Ordering::Relaxed) && matches!(screen, AppState::MainMenu | AppState::Lobby)
}

/// Le joueur tient sa voiture : en partie, ou dans le bac
pub(crate) fn at_wheel(screen: &AppState) -> bool {
    *screen == AppState::Playing || ON.load(Ordering::Relaxed) && !BUSY.load(Ordering::Relaxed) && matches!(screen, AppState::MainMenu | AppState::Lobby)
}

/// Les voitures vivent (sons, conduite) : en partie, ou dans le bac
pub(crate) fn cars_live(screen: &AppState, ret: &SettingsReturn) -> bool {
    *screen == AppState::Playing || sandbox_shown(screen, ret)
}

/// Le monde construit est un bac à sable
pub(crate) fn in_sandbox() -> bool {
    layout().data.sandbox
}

/// Condition de système : un vrai circuit, avec camion, objets et dégâts
pub(crate) fn real_circuit() -> bool {
    !in_sandbox()
}

pub(crate) fn set_busy(busy: bool) {
    BUSY.store(busy, Ordering::Relaxed);
}

// ───────────────────────────── Quel bac ─────────────────────────────

/// Aujourd'hui (jour, mois), à l'heure universelle
fn today() -> [u8; 2] {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400) as i64;
    // (calendrier : années commençant au 1er mars, par périodes de 400 ans)
    let z = days + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    [(doy - (153 * mp + 2) / 5 + 1) as u8, if mp < 10 { mp + 3 } else { mp - 9 } as u8]
}

/// Cette date est-elle dans la saison (qui peut passer par le nouvel an) ?
fn in_season([from, to]: [[u8; 2]; 2], day: [u8; 2]) -> bool {
    let n = |d: [u8; 2]| d[1] as u16 * 32 + d[0] as u16;
    if n(from) <= n(to) { (n(from)..=n(to)).contains(&n(day)) } else { n(day) >= n(from) || n(day) <= n(to) }
}

/// Tous les bacs à sable : (identifiant, contenu), celui d'origine d'abord
pub(crate) fn list_sandboxes() -> Vec<(String, CircuitData)> {
    let mut found: Vec<(String, CircuitData)> = std::fs::read_dir(CIRCUITS_DIR)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .filter_map(|p| {
            let data = std::fs::read_to_string(&p).ok().filter(|t| t.contains("\"sandbox\"")).and_then(|t| CircuitData::from_json(&t).ok())?;
            data.sandbox.then(|| (p.file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned()), data))
        })
        .collect();
    if !found.iter().any(|b| b.0 == SANDBOX_ID) {
        if let Some(data) = original_sandbox() {
            found.push((SANDBOX_ID.into(), data));
        }
    }
    found.sort_by_key(|b| (b.0 != SANDBOX_ID, b.0.clone()));
    found
}

/// Bac essayé depuis l'éditeur (son fichier) : il se montre, même hors saison,
/// jusqu'à ce qu'on rouvre l'éditeur ou qu'on ferme le jeu
static TRIED: Mutex<Option<String>> = Mutex::new(None);

pub(crate) fn try_sandbox(id: Option<String>) {
    if let Ok(mut t) = TRIED.lock() {
        *t = id;
    }
}

/// Le contenu d'origine, tel que livré avec le jeu
pub(crate) fn original_sandbox() -> Option<CircuitData> {
    CircuitData::from_json(ORIGINAL).ok()
}

/// Celui du jour : le premier dont c'est la saison, sinon celui d'origine
pub(crate) fn sandbox_of_the_day() -> (String, CircuitData) {
    let day = today();
    let mut all = list_sandboxes();
    let tried = TRIED.lock().ok().and_then(|t| t.clone());
    if let Some(n) = tried.and_then(|t| all.iter().position(|b| b.0 == t)) {
        return all.swap_remove(n);
    }
    let n = all.iter().position(|b| b.1.season.is_some_and(|s| in_season(s, day))).unwrap_or(0);
    all.swap_remove(n)
}

// ───────────────────────────── Vie du bac ─────────────────────────────

/// Où en est le bac, et le fond posé devant
#[derive(Resource)]
pub(crate) struct Sandbox {
    /// Images à attendre avant de construire
    wait: u32,
    /// Il est attendu (ni éteint, ni absent du banc) ; part déjà chargée
    expected: bool,
    pub(crate) share: f32,
    /// Fond : 1 opaque, 0 absent ; images de suite où tout est prêt
    veil: f32,
    calm: u32,
    time: f32,
    /// Part de l'écran où le bac doit tenir (0 à 1, y vers le bas)
    pub(crate) room: Rect,
    /// Téléphone : l'endroit du sol sous le doigt, vers où l'on roule
    pub(crate) goal: Option<Vec2>,
    /// En ligne, chez un joueur : celui de l'hôte
    pub(crate) hosted: Option<Arc<CircuitData>>,
}

impl Default for Sandbox {
    fn default() -> Self {
        Sandbox { wait: 0, expected: false, share: 0.0, veil: 1.0, calm: 0, time: 0.0, room: Rect::new(0.0, 0.0, 1.0, 1.0), goal: None, hosted: None }
    }
}

impl Sandbox {
    /// Le bac se voit (le fond s'efface, ou est parti)
    pub(crate) fn visible(&self) -> bool {
        self.wait == 0 && self.veil < 1.0
    }

    /// Écran de chargement de l'accueil : 1 opaque, 0 absent
    pub(crate) fn cover(&self, screen: &AppState) -> f32 {
        let home = matches!(screen, AppState::MainMenu | AppState::Lobby);
        if home && self.expected { self.veil } else { 0.0 }
    }

    /// À reconstruire, derrière l'écran de chargement (un autre bac, par exemple)
    pub(crate) fn reopen(&mut self) {
        self.share = 0.0;
        (self.wait, self.veil, self.calm, self.time) = (SHOWN, 1.0, 0, 0.0);
        ON.store(false, Ordering::Relaxed);
    }
}

/// On arrive dans les menus : le bac est à construire, sauf s'il est resté là
fn arrive(mut sandbox: ResMut<Sandbox>, active: Res<ActiveCircuit>, ground: Query<(), With<TerrainChunk>>) {
    if !active.data.sandbox || ground.is_empty() || !ON.load(Ordering::Relaxed) {
        sandbox.reopen();
    }
}

/// Une fois l'écran de chargement affiché, pose le bac du jour
#[allow(clippy::too_many_arguments)]
fn warm_up(
    mut sandbox: ResMut<Sandbox>,
    (screen, ret, graphics): (Res<State<AppState>>, Res<SettingsReturn>, Res<Graphics>),
    (mut active, mut setup, mut net): (ResMut<ActiveCircuit>, ResMut<MatchSetup>, ResMut<Net>),
    (mut picked, garage): (ResMut<CarChoice>, Res<Garage>),
    (lobby, choice): (Res<Lobby>, Res<LobbyChoice>),
    mut time: ResMut<Time<Virtual>>,
) {
    if !belongs(screen.get(), &ret) {
        return;
    }
    let expected = graphics.sandbox && allowed();
    if sandbox.expected != expected {
        sandbox.expected = expected;
    }
    if !expected {
        if ON.load(Ordering::Relaxed) || sandbox.veil < 1.0 {
            sandbox.reopen();
        }
        return;
    }
    if sandbox.wait == 0 {
        if !ON.load(Ordering::Relaxed) {
            // (option rallumée)
            sandbox.reopen();
        }
        return;
    }
    sandbox.wait -= 1;
    if sandbox.wait > 0 {
        return;
    }
    let (id, data) = match &sandbox.hosted {
        Some(d) if lobby.role == LobbyRole::Client => (HOSTED_ID.to_string(), (**d).clone()),
        _ => sandbox_of_the_day(),
    };
    active.set(&id, data);
    setup.open_sandbox();
    if !lobby.active() {
        (net.enabled, net.role, net.my_index) = (false, Role::Host, Some(0));
        net.remote.clear();
    }
    picked.0 = Some(choice.car(&garage).0);
    set_testing(false);
    time.unpause();
    ON.store(true, Ordering::Relaxed);
}

/// Le banc d'essai n'a pas de bac, sauf avec BANC_BAC=1
fn allowed() -> bool {
    #[cfg(feature = "banc")]
    return crate::banc::env_or("BANC_BAC", 0u8) == 1;
    #[cfg(not(feature = "banc"))]
    true
}

/// Le fond s'efface en fondu quand tout est prêt derrière lui
pub(crate) fn lift_veil(
    mut sandbox: ResMut<Sandbox>,
    (time, screen, ret): (Res<Time<Real>>, Res<State<AppState>>, Res<SettingsReturn>),
    needs: Needs,
    mut most: Local<usize>,
    mut backdrop: Query<(&mut BackgroundColor, &mut Visibility), With<MenuBackdrop>>,
) {
    let shown = sandbox_shown(screen.get(), &ret);
    if shown && sandbox.veil > 0.0 {
        sandbox.time += time.delta_secs();
        if sandbox.veil >= 1.0 {
            let share = needs.share(&mut most);
            sandbox.share = sandbox.share.max(share);
            // (BANC_LENT=s : pour photographier l'écran de chargement)
            #[cfg(feature = "banc")]
            let share = if sandbox.time < crate::banc::env_or("BANC_LENT", 0.0) { 0.0 } else { share };
            sandbox.calm = if share >= 0.9999 { sandbox.calm + 1 } else { 0 };
            if sandbox.calm >= CALM || sandbox.time > PATIENCE {
                info!("Bac à sable prêt en {:.1} s", sandbox.time);
                sandbox.veil = 0.999;
            }
        } else {
            sandbox.veil = (sandbox.veil - time.delta_secs() / SANDBOX_FADE.get().max(0.01)).max(0.0);
        }
    }
    // (en partie et au Garage : `scene_presence`)
    if racing(screen.get(), &ret) || in_studio(screen.get()) {
        return;
    }
    let alpha = if shown { sandbox.veil } else { 1.0 };
    for (mut color, mut vis) in &mut backdrop {
        vis.set_if_neq(if alpha > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
        if color.0.alpha() != alpha {
            color.0.set_alpha(alpha);
        }
    }
}

/// Pendant le Garage, le bac est toujours là, 400 m plus bas : on le cache
/// (sauf le soleil, qui y devient la lumière du studio, et les fumées en
/// images : un seul objet pour toutes, nuage de peinture compris)
#[allow(clippy::type_complexity)]
fn hide_behind_garage(
    screen: Res<State<AppState>>,
    mut roots: Query<(Entity, &mut Visibility, &Transform), (Without<Parent>, Without<Node>, Without<PlayerView>, Without<DirectionalLight>, Without<MeshMaterial3d<VoluteMaterial>>)>,
    mut hidden: Local<Vec<(Entity, Visibility)>>,
) {
    if sandbox_kept(screen.get()) {
        for (e, mut vis, tf) in &mut roots {
            if tf.translation.y < 200.0 && *vis != Visibility::Hidden {
                hidden.push((e, *vis));
                *vis = Visibility::Hidden;
            }
        }
    } else {
        for (e, before) in hidden.drain(..) {
            if let Ok((_, mut vis, _)) = roots.get_mut(e) {
                *vis = before;
            }
        }
    }
}

// ───────────────────────────── Places ─────────────────────────────

/// Places au sol : celles des joueurs, puis celles des PNJ
const PLACES: usize = MAX_PLAYERS * 2;

/// Où attend la voiture de cette place : les joueurs au milieu, face au haut
/// de l'image ; les PNJ (places d'après) en rang tout en haut, face à eux
pub(crate) fn sandbox_slot(lay: &Arc<TrackLayout>, slot: u8) -> (Vec2, f32) {
    thread_local! {
        static LAST: std::cell::RefCell<(usize, Vec<Vec2>)> = const { std::cell::RefCell::new((0, Vec::new())) };
    }
    let n = slot as usize % PLACES;
    let yaw = if n < MAX_PLAYERS { 0.0 } else { PI };
    LAST.with(|last| {
        let mut last = last.borrow_mut();
        let key = Arc::as_ptr(lay) as usize;
        if last.0 != key || last.1.is_empty() {
            *last = (key, places(lay));
        }
        (last.1[n.min(last.1.len() - 1)], yaw)
    })
}

/// Endroits plats, loin des murs et de ce qui est posé, à plus d'une voiture
/// les uns des autres : les mêmes chez tout le monde
fn places(lay: &TrackLayout) -> Vec<Vec2> {
    let d = &lay.data;
    let mut things: Vec<(Vec2, f32)> = Vec::new();
    things.extend(d.tremplins.iter().map(|t| (Vec2::new(t.x, t.z), Vec2::new(t.length, t.width).length() * 0.5)));
    things.extend(d.boosters.iter().map(|t| (Vec2::new(t.x, t.z), Vec2::new(t.length, t.width).length() * 0.5)));
    things.extend(d.stations.iter().map(|t| (Vec2::new(t.x, t.z), 11.0)));
    things.extend(lay.solids.iter().map(|s| (s.center, s.half.length())));
    things.extend(d.props.objects.iter().map(|o| (Vec2::new(o.pos[0], o.pos[2]), 1.5 * o.scale)));
    let height = |p: Vec2| {
        let (u, r) = lay.uv(p);
        lay.base_height(u, r)
    };
    let (lo, hi) = lay.bounds;
    // du plus exigeant au moins exigeant : un petit bac a quand même ses places
    let free = |p: Vec2, room: f32| {
        lay.edge_distance(p) < -room && things.iter().all(|(q, r)| q.distance(p) > r + room - 0.4) && [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().all(|v| (height(p + *v * 2.0) - height(p)).abs() < 0.2)
    };
    let mut spots = Vec::new();
    for room in [3.2, 2.4, 0.5] {
        spots.clear();
        let steps = ((hi - lo) / 0.8).ceil().min(Vec2::splat(160.0)).as_uvec2();
        for j in 0..=steps.y {
            for i in 0..=steps.x {
                let p = lo + Vec2::new(i as f32, j as f32) * 0.8;
                if free(p, room) {
                    spots.push(p);
                }
            }
        }
        if spots.len() >= 200 {
            break;
        }
    }
    let middle = (lo + hi) * 0.5;
    if spots.is_empty() {
        spots.push(lay.point(lay.start_u, lay.mid_r));
    }
    let top = spots.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    let mut taken: Vec<Vec2> = Vec::with_capacity(PLACES);
    for n in 0..PLACES {
        let far = |p: &Vec2| {
            if n < MAX_PLAYERS { (p.y - middle.y - 4.0).abs() * 1.4 + (p.x - middle.x).abs() } else { (p.y - top) * 3.0 + (p.x - middle.x).abs() }
        };
        let best = [5.4, 3.6, 0.0].iter().find_map(|gap| spots.iter().filter(|p| taken.iter().all(|t| t.distance(**p) >= *gap)).min_by(|a, b| far(a).total_cmp(&far(b))));
        taken.push(best.copied().unwrap_or(middle));
    }
    taken
}

/// Première place de grille d'un PNJ, dans le bac (le reste : des joueurs)
static FIRST_BOT: AtomicU8 = AtomicU8::new(MAX_PLAYERS as u8);

/// Place où attend la voiture de numéro `index`
pub(crate) fn waiting_place(lay: &Arc<TrackLayout>, index: u8) -> (Vec2, f32) {
    let first = FIRST_BOT.load(Ordering::Relaxed);
    sandbox_slot(lay, if index >= first { MAX_PLAYERS as u8 + index - first } else { index })
}

/// Après la conduite : aucun objet dans le bac, et une voiture retournée
/// revient sur ses roues, à la place libre la plus proche
pub(crate) fn look_after(c: &mut DriveItemItem, dt: f32, ground: &Ground, others: &[OtherCar]) {
    if *c.inv != Inventory::default() {
        *c.inv = Inventory::default();
    }
    if !c.body.flipped {
        c.car.upside_down = 0.0;
        return;
    }
    c.car.upside_down += dt;
    if c.car.upside_down < SANDBOX_UPRIGHT.get() && !c.controls.action {
        return;
    }
    c.car.upside_down = 0.0;
    let taken: Vec<Vec2> = others.iter().map(|o| o.pos.xz()).collect();
    let p = nearest_place(&layout(), c.tf.translation.xz(), &taken);
    let (h, yaw) = (ground_height_at(ground, p.x, p.y), c.body.yaw);
    place_car(&mut c.tf, &mut c.body, &mut c.trail, &mut c.race, Vec3::new(p.x, h + 0.3, p.y), yaw);
}

/// Une voiture garée, immobile depuis ce temps (s), n'est plus calculée...
const REST: f32 = 1.0;
/// ... tant que rien ne bouge à moins de cette distance (m)
const WAKE: f32 = 9.0;

/// Un PNJ garé se repose-t-il ? `still` : depuis quand il ne bouge plus (s)
pub(crate) fn at_rest(c: &DriveItemItem, still: &mut f32, dt: f32, others: &[OtherCar]) -> bool {
    let calm = c.car.placed_as == Some(c.car.slot) && !c.body.flipped && c.body.vel.length() < 0.05 && c.body.ang_vel.length() < 0.05;
    let near = others.iter().any(|o| o.vel.length() > 0.1 && o.pos.distance(c.tf.translation) < WAKE);
    *still = if calm && !near { *still + dt } else { 0.0 };
    *still > REST
}

/// Téléphone : les commandes qui mènent la voiture vers le doigt. Un doigt posé
/// tout près derrière la fait reculer ; arrivée dessous, elle freine
pub(crate) fn drive_towards(goal: Vec2, at: Vec3, body: &VehicleBody) -> VehicleControls {
    let to = goal - at.xz();
    let (far, ahead) = (to.length(), Vec2::new(-body.yaw.sin(), -body.yaw.cos()));
    let speed = body.vel.xz().dot(ahead);
    if far < 2.0 {
        return VehicleControls { brake: speed > 1.0, throttle: speed < -1.0, ..default() };
    }
    let off = crate::world::layout::wrap_pi_f((-to.x).atan2(-to.y) - body.yaw);
    let limit = (far * 1.3).min(SANDBOX_TOUCH_SPEED.get());
    // (le nez contre le mur : on recule en tournant, assez loin pour repartir)
    let lay = layout();
    let wall = |d: f32| lay.edge_distance(at.xz() + ahead * d) > -0.6;
    if off.abs() > 0.7 && wall(if speed < -0.3 { 8.0 } else { 3.4 }) && !wall(-3.4) {
        return VehicleControls { brake: speed > -4.0, steer: -off.signum(), ..default() };
    }
    if off.abs() > 2.1 && far < 9.0 {
        // (braquer à l'envers : l'arrière va vers le doigt)
        return VehicleControls { brake: -speed < limit * 0.6, steer: (-(PI - off.abs()) * off.signum() * 2.0).clamp(-1.0, 1.0), ..default() };
    }
    VehicleControls { throttle: speed < limit, brake: speed > limit + 3.0, steer: (off * 2.2).clamp(-1.0, 1.0), ..default() }
}

/// Écart avec une voiture déjà là (m) : sa longueur, et un peu plus
const CLEAR: f32 = 4.9;

/// Sa place, ou si quelqu'un y est la place libre la plus proche
pub(crate) fn free_place(lay: &Arc<TrackLayout>, index: u8, taken: &[Vec2]) -> (Vec2, f32) {
    let (own, yaw) = waiting_place(lay, index);
    if taken.iter().all(|t| t.distance(own) > CLEAR) { (own, yaw) } else { (nearest_place(lay, own, taken), yaw) }
}

/// La place libre la plus proche
fn nearest_place(lay: &Arc<TrackLayout>, at: Vec2, taken: &[Vec2]) -> Vec2 {
    let all = (0..PLACES as u8).map(|n| sandbox_slot(lay, n).0).filter(|p| taken.iter().all(|t| t.distance(*p) > CLEAR));
    all.min_by(|a, b| a.distance(at).total_cmp(&b.distance(at))).unwrap_or(at)
}

// ───────────────────────────── Caméra ─────────────────────────────

/// Vue du ciel, fixe : tout le bac tient dans `room` (part de l'écran)
pub(crate) fn from_above(lay: &TrackLayout, room: Rect, fov: f32, aspect: f32) -> Transform {
    let (lo, hi) = lay.bounds;
    let outline: Vec<Vec3> = if lay.data.paint.iter().all(|b| b.ring.is_none()) && lay.data.shape.points.len() >= 4 {
        // (le bord du ruban, et les coins du pinceau s'ils en sortent)
        let mut all: Vec<Vec2> = (0..64).map(|k| lay.point(k as f32 / 64.0 * TAU, lay.outer_r())).collect();
        let (a, b) = all.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
        if (lo - a).min_element() < -2.0 || (hi - b).max_element() > 2.0 {
            all.extend([lo, hi, Vec2::new(lo.x, hi.y), Vec2::new(hi.x, lo.y)]);
        }
        all.iter().map(|p| Vec3::new(p.x, 0.0, p.y)).collect()
    } else {
        [lo, hi, Vec2::new(lo.x, hi.y), Vec2::new(hi.x, lo.y)].map(|p| Vec3::new(p.x, 0.0, p.y)).to_vec()
    };
    let rotation = Quat::from_rotation_x(-SANDBOX_PITCH.get().clamp(20.0, 90.0).to_radians());
    let tan = (fov * 0.5).tan();
    let middle = (lo + hi) * 0.5;
    let mut eye = Vec3::new(middle.x, 0.0, middle.y) + rotation * Vec3::Z * 60.0;
    // (dans l'image : -1 à 1, y vers le haut)
    let goal = Rect::from_corners(Vec2::new(room.min.x * 2.0 - 1.0, 1.0 - room.max.y * 2.0), Vec2::new(room.max.x * 2.0 - 1.0, 1.0 - room.min.y * 2.0));
    for _ in 0..24 {
        let (mut a, mut b, mut depth) = (Vec2::MAX, Vec2::MIN, 0.0);
        for p in &outline {
            let v = rotation.inverse() * (*p - eye);
            let far = (-v.z).max(1.0);
            let q = Vec2::new(v.x / (far * tan * aspect), v.y / (far * tan));
            (a, b) = (a.min(q), b.max(q));
            depth += far / outline.len() as f32;
        }
        let grow = ((b - a) / goal.size().max(Vec2::splat(0.05))).max_element();
        let slide = (a + b) * 0.5 - goal.center();
        eye += rotation * Vec3::new(slide.x * depth * tan * aspect, slide.y * depth * tan, depth * (grow - 1.0));
    }
    Transform { translation: eye, rotation, scale: Vec3::ONE }
}

pub(crate) struct SandboxPlugin;

impl Plugin for SandboxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Sandbox>().insert_resource(LobbyChoice::load());
        for s in [AppState::MainMenu, AppState::Lobby, AppState::Join, AppState::EditorMenu] {
            app.add_systems(OnEnter(s), arrive);
        }
        app.add_systems(PreUpdate, (choice::follow_sky, warm_up).chain())
            .add_systems(Update, (online::follow_host, choice::wear_choice, parked::park_bots, online::share_sandbox).chain().after(crate::ai::manage_bots).after(apply_circuit).after(crate::world::reset::reset_world_on_new_match).before(GameSet::Input))
            .add_systems(Update, lift_veil.after(crate::ui::backdrop::scene_presence).run_if(resource_exists::<booth::Preparing>))
            .add_systems(Update, hide_behind_garage.after(crate::ui::backdrop::scene_presence).after(crate::player::couch::hide_eliminated));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_saisons_passent_le_nouvel_an() {
        let winter = [[15, 12], [5, 1]];
        for (day, inside) in [([14, 12], false), ([15, 12], true), ([31, 12], true), ([1, 1], true), ([5, 1], true), ([6, 1], false), ([1, 7], false)] {
            assert_eq!(in_season(winter, day), inside, "{day:?}");
        }
        assert!(in_season([[1, 10], [31, 10]], [31, 10]) && !in_season([[1, 10], [31, 10]], [1, 11]));
        let [d, m] = today();
        assert!((1..=31).contains(&d) && (1..=12).contains(&m));
    }

    #[test]
    fn chacun_a_sa_place_dans_chaque_bac() {
        for (id, data) in list_sandboxes() {
            let lay = Arc::new(TrackLayout::build(&data));
            let all: Vec<Vec2> = (0..PLACES as u8).map(|n| sandbox_slot(&lay, n).0).collect();
            for (i, p) in all.iter().enumerate() {
                assert!(lay.edge_distance(*p) < -2.0, "{id} : place {i} trop près du mur");
                assert!(all[..i].iter().all(|q| q.distance(*p) > 3.5), "{id} : place {i} sur une autre");
            }
        }
    }

    /// Au lagon, l'eau se voit tout autour du bac
    #[test]
    fn de_l_eau_autour_du_bac() {
        use crate::world::scenery::{ground_height, Theme};
        let lay = TrackLayout::build(&original_sandbox().unwrap());
        let (lo, hi) = lay.bounds;
        let middle = (lo + hi) * 0.5;
        for p in [Vec2::new(hi.x + 6.0, middle.y), Vec2::new(lo.x - 6.0, middle.y), Vec2::new(middle.x, hi.y + 6.0)] {
            let h = ground_height(Theme::Lagoon, &lay, p);
            assert!(h < LAGOON_LEVEL.get() - 0.5, "{p} : sol à {h} m, bord à {} m", lay.edge_distance(p));
        }
    }

    #[test]
    fn le_bac_tient_dans_sa_part_d_ecran() {
        let (_, data) = sandbox_of_the_day();
        let lay = TrackLayout::build(&data);
        let (fov, aspect) = (0.9_f32, 16.0 / 9.0);
        for room in [Rect::new(0.24, 0.05, 0.98, 0.87), Rect::new(0.0, 0.1, 1.0, 0.5)] {
            let cam = from_above(&lay, room, fov, aspect);
            for k in 0..64 {
                let p = lay.point(k as f32 / 64.0 * TAU, lay.outer_r());
                let v = cam.rotation.inverse() * (Vec3::new(p.x, 0.0, p.y) - cam.translation);
                let t = (fov * 0.5).tan() * -v.z;
                let at = Vec2::new(v.x / (t * aspect) * 0.5 + 0.5, 0.5 - v.y / t * 0.5);
                assert!(at.cmpge(room.min - 0.01).all() && at.cmple(room.max + 0.01).all(), "{at} hors de {room:?}");
            }
        }
    }
}
