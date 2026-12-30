//! Multijoueur local : de 2 à 4 joueurs sur le même écran, chacun avec sa
//! manette (ou un seul au clavier), sa voiture et sa part d'écran.
//!
//! Le joueur 1 est la voiture locale habituelle (`LocalCar`, place 0) ; les
//! invités (`Guest`) sont des voitures simulées ici comme celles des PNJ,
//! mais conduites par leur manette. Rien ne passe par le réseau. Le salon est
//! dans ui/couch.rs.

use crate::config::controls::*;
use crate::*;
use bevy::input::mouse::MouseWheel;
use bevy::render::camera::Viewport;
use bevy::window::PrimaryWindow;

pub(crate) const MAX_SEATS: usize = 4;

/// Place d'un joueur assis devant cet écran (0 : le joueur 1, ou le seul)
#[derive(Component, Clone, Copy)]
pub(crate) struct Seat(pub(crate) u8);

/// Joueur local 2, 3 ou 4 : sa voiture est créée à chaque partie
#[derive(Component)]
pub(crate) struct Guest;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum LocalDevice {
    Keyboard,
    Pad(Entity),
}

#[derive(Default)]
pub(crate) struct LocalSeat {
    pub(crate) device: Option<LocalDevice>,
    pub(crate) style: PadStyle,
    pub(crate) actions: Actions,
    /// Ses touches et réglages de manette : ceux du jeu au départ, puis ce
    /// qu'il change en pause. Oubliés en quittant le multijoueur local.
    pub(crate) controls: Controls,
    /// Voiture choisie au salon
    pub(crate) model: u8,
    pub(crate) look: CarLook,
    /// Équipe voulue (1 : bleue, 2 : rouge ; 0 : au choix du jeu)
    pub(crate) team: u8,
    /// Ligne du salon où il se trouve, et prêt ou non
    pub(crate) row: usize,
    pub(crate) ready: bool,
    /// Manette débranchée (on attend qu'il en prenne une)
    pub(crate) lost: bool,
    /// Éliminé : ce qu'il regarde (numéro dans la liste des vues possibles)
    pub(crate) watch: usize,
}

/// Joueurs locaux ; vide hors du multijoueur local
#[derive(Resource, Default)]
pub(crate) struct LocalPlay {
    pub(crate) seats: Vec<LocalSeat>,
    /// Joueur qui a ouvert le menu de pause : lui seul s'y promène, et ce
    /// sont ses touches qu'on y change
    pub(crate) menu: usize,
    /// Augmente quand un joueur change ses touches (le menu se redessine)
    pub(crate) edits: u32,
}

impl LocalPlay {
    pub(crate) fn on(&self) -> bool {
        !self.seats.is_empty()
    }

    /// Commandes d'un joueur (`usual` : celles du joueur seul)
    pub(crate) fn actions<'a>(&'a self, usual: &'a Actions, seat: u8) -> &'a Actions {
        self.seats.get(seat as usize).map_or(usual, |s| &s.actions)
    }

    /// Joueur dont on règle les touches dans les paramètres (aucun hors du
    /// multijoueur local : on règle alors celles du jeu)
    pub(crate) fn editing(&self) -> Option<&LocalSeat> {
        self.seats.get(self.menu)
    }

    /// Change des touches : celles du joueur qui a ouvert le menu, ou celles
    /// du jeu, qui sont alors enregistrées
    pub(crate) fn edit_controls(&mut self, usual: &mut ResMut<Controls>, change: impl FnOnce(&mut Controls)) {
        if let Some(seat) = self.seats.get_mut(self.menu) {
            change(&mut seat.controls);
            self.edits = self.edits.wrapping_add(1);
        } else {
            change(usual);
            usual.save();
        }
    }

    /// Parts de l'écran (à trois joueurs, la quatrième montre le camion)
    pub(crate) fn views(&self) -> usize {
        match self.seats.len() {
            0 | 1 => 1,
            2 => 2,
            _ => 4,
        }
    }
}

pub(crate) fn seat_name(seat: u8) -> String {
    format!("Joueur {}", seat + 1)
}

/// Part de l'écran de la vue `n` sur `views`, de 0 à 1
pub(crate) fn view_rect(views: usize, n: usize) -> Rect {
    let (x, y) = ((n % 2) as f32 * 0.5, (n / 2) as f32 * 0.5);
    match views {
        1 => Rect::new(0.0, 0.0, 1.0, 1.0),
        2 => Rect::new(0.0, n as f32 * 0.5, 1.0, n as f32 * 0.5 + 0.5),
        _ => Rect::new(x, y, x + 0.5, y + 0.5),
    }
}

/// Lit la manette de chaque joueur (après `read_actions`)
#[allow(clippy::too_many_arguments)]
pub(crate) fn read_seats(
    mut play: ResMut<LocalPlay>,
    (keys, mouse, mut wheel): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>, EventReader<MouseWheel>),
    pads: Query<(Entity, &Gamepad, Option<&Name>)>,
    screen: Res<State<AppState>>,
    time: Res<Time<Real>>,
    mut usual: ResMut<Actions>,
) {
    let scroll: f32 = wheel.read().map(|w| w.y).sum();
    if !play.on() || *screen.get() == AppState::LocalLobby {
        return; // (au salon, les manettes sont lues par ui/couch.rs)
    }
    let play = &mut *play;
    let now = time.elapsed_secs();
    // (en pause : seulement la manette du joueur qui a ouvert le menu)
    let in_menu = *screen.get() == AppState::Settings;
    if in_menu {
        usual.forget_menu();
    }
    let menu = play.menu;
    let taken: Vec<LocalDevice> = play.seats.iter().filter_map(|s| s.device).collect();
    // manette perdue : la première manette libre dont on appuie un bouton la
    // remplace (ou Entrée, pour finir au clavier)
    let mut free = pads
        .iter()
        .filter(|(e, p, _)| !taken.contains(&LocalDevice::Pad(*e)) && p.digital().get_just_pressed().next().is_some())
        .map(|(e, p, n)| (LocalDevice::Pad(e), PadStyle::guess(n.map_or("", |n| n.as_str()), p.vendor_id())))
        .collect::<Vec<_>>();
    if !taken.contains(&LocalDevice::Keyboard) && keys.just_pressed(KeyCode::Enter) {
        free.push((LocalDevice::Keyboard, PadStyle::default()));
    }
    for (n, seat) in play.seats.iter_mut().enumerate() {
        let missing = |d: Option<LocalDevice>| match d {
            None => true,
            Some(LocalDevice::Keyboard) => false,
            Some(LocalDevice::Pad(e)) => !pads.contains(e),
        };
        seat.lost = missing(seat.device);
        if seat.lost {
            if let Some((device, style)) = free.pop() {
                (seat.device, seat.style, seat.lost) = (Some(device), style, false);
                seat.actions = Actions::default();
                continue; // (cet appui ne fait rien d'autre)
            }
        }
        match seat.device {
            Some(LocalDevice::Keyboard) => seat.actions.read_keyboard(&keys, &mouse, scroll, &seat.controls),
            Some(LocalDevice::Pad(e)) => seat.actions.read_pad(pads.get(e).ok().map(|p| p.1), &seat.controls, now),
            None => seat.actions.read_pad(None, &seat.controls, now),
        }
        // menus : la manette de chacun peut les ouvrir et s'y promener
        if !in_menu || n == menu {
            usual.borrow_menu(&seat.actions);
        }
    }
}

// ───────────── Qui regarde quoi ─────────────

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) enum Watch {
    #[default]
    Nothing,
    /// Voiture suivie, et place de son joueur
    Car(Entity, u8),
    Truck,
}

/// Ce que montre chaque part d'écran
/// (2e valeur : choix du joueur seul, une fois éliminé)
#[derive(Resource, Default)]
pub(crate) struct Views(pub(crate) [Watch; MAX_SEATS], usize);

/// Chacun suit sa voiture ; éliminé, il choisit entre les voitures encore en
/// course et le camion (gauche / droite) ; la vue sans joueur suit le camion
#[allow(clippy::type_complexity)]
pub(crate) fn pick_views(
    screen: Res<State<AppState>>,
    (mut play, usual): (ResMut<LocalPlay>, Res<Actions>),
    mut views: ResMut<Views>,
    cars: Query<(Entity, Option<&Seat>, Option<&DrivenCar>, Option<&RemoteCar>), Or<(With<DrivenCar>, With<RemoteCar>)>>,
) {
    let mut seats = [None; MAX_SEATS];
    let mut racing: Vec<(u8, Entity)> = Vec::new();
    for (e, seat, car, remote) in &cars {
        let out = car.is_some_and(|c| c.out);
        if let Some(seat) = seat {
            seats[seat.0 as usize % MAX_SEATS] = Some((e, !out));
        }
        if let Some(slot) = car.map(|c| c.slot).or(remote.map(|r| r.index)).filter(|_| !out) {
            racing.push((slot, e));
        }
    }
    racing.sort();
    let mut options: Vec<Watch> = racing.into_iter().map(|(slot, e)| Watch::Car(e, slot)).collect();
    options.push(Watch::Truck);
    let playing = *screen.get() == AppState::Playing;
    // (dans un menu, ces boutons servent à autre chose)
    let step = |a: &Actions, at: usize| {
        let turn = if !playing {
            0
        } else if a.pad_nav.x > 0 || a.just(Action::SteerRight) || a.just(Action::NextItem) {
            1
        } else if a.pad_nav.x < 0 || a.just(Action::SteerLeft) || a.just(Action::PrevItem) {
            options.len() - 1
        } else {
            0
        };
        (at + turn) % options.len()
    };
    let count = play.views();
    let mut new = [Watch::Nothing; MAX_SEATS];
    for (n, view) in new.iter_mut().enumerate().take(count) {
        if let Some((e, true)) = seats[n] {
            *view = Watch::Car(e, n as u8);
            continue;
        }
        let alone = !play.on();
        let Some(seat) = play.seats.get_mut(n) else {
            // (seul : hors d'une partie arbitrée, c'est l'écran de fin)
            *view = match seats[n] {
                Some((e, _)) if alone && !active_mode().rules.refereed() => Watch::Car(e, n as u8),
                Some(_) if alone => {
                    views.1 = step(&usual, views.1);
                    options[views.1]
                }
                _ => Watch::Truck,
            };
            continue;
        };
        seat.watch = step(&seat.actions, seat.watch);
        *view = options[seat.watch];
    }
    if views.0 != new {
        views.0 = new;
    }
}

/// Une caméra par part d'écran, à sa place dans la fenêtre
pub(crate) fn manage_views(
    mut commands: Commands,
    play: Res<LocalPlay>,
    (screen, ret, victory): (Res<State<AppState>>, Res<SettingsReturn>, Res<Victory>),
    window: Query<&Window, With<PrimaryWindow>>,
    mut cams: Query<(Entity, &PlayerView, &mut Camera, &Transform)>,
) {
    let on = in_match(screen.get(), &ret) || *screen.get() == AppState::LocalLobby;
    // (danse du vainqueur : la même image pour tous, en grand)
    let views = if on && !victory.staged() && !in_sandbox() { play.views() } else { 1 };
    let size = window.get_single().map_or(UVec2::ZERO, |w| w.physical_size());
    // (téléphone debout : l'image du jeu est dans l'écran de la console)
    let factor = window.get_single().map_or(1.0, |w| w.scale_factor());
    let console = touch_portrait() && *screen.get() == AppState::Playing && !play.on() && size.min_element() >= 16;
    let place = |n: usize| {
        if console {
            let r = TouchLayout::new(size.as_vec2() / factor).picture();
            let (a, b) = ((r.min * factor).round().as_uvec2(), (r.max * factor).round().as_uvec2());
            return Some(Viewport { physical_position: a, physical_size: b.min(size) - a, depth: 0.0..1.0 });
        }
        if views == 1 || size.min_element() < 16 {
            return None;
        }
        let r = view_rect(views, n);
        let (a, b) = ((r.min * size.as_vec2()).round().as_uvec2(), (r.max * size.as_vec2()).round().as_uvec2());
        Some(Viewport { physical_position: a, physical_size: b - a, depth: 0.0..1.0 })
    };
    let same = |a: &Option<Viewport>, b: &Option<Viewport>| match (a, b) {
        (Some(a), Some(b)) => a.physical_position == b.physical_position && a.physical_size == b.physical_size,
        (a, b) => a.is_none() == b.is_none(),
    };
    let mut there = [false; MAX_SEATS];
    let mut from = Transform::default();
    for (e, view, mut cam, tf) in &mut cams {
        let n = view.0 as usize;
        if n >= views {
            commands.entity(e).despawn_recursive();
            continue;
        }
        there[n] = true;
        if n == 0 {
            from = *tf;
        }
        let want = place(n);
        if !same(&cam.viewport, &want) {
            cam.viewport = want;
        }
    }
    for (n, _) in there.iter().enumerate().filter(|(n, t)| *n < views && *n > 0 && !**t) {
        // (seule la première caméra efface l'image : sans anticrénelage, une
        // autre effacerait aussi la part des joueurs d'avant)
        commands.spawn((Camera3d::default(), Camera { order: n as isize, viewport: place(n), clear_color: ClearColorConfig::None, ..default() }, PlayerView(n as u8), from));
    }
}

/// Un joueur éliminé quitte la piste : sa voiture n'est plus là, pour personne
pub(crate) fn hide_eliminated(play: Res<LocalPlay>, mut cars: Query<(&DrivenCar, &mut Transform, &mut Visibility), With<Seat>>) {
    for (car, mut tf, mut vis) in &mut cars {
        let gone = car.out && (play.on() || active_mode().rules.refereed());
        if gone && *vis != Visibility::Hidden {
            tf.translation.y = -500.0;
        }
        vis.set_if_neq(if gone { Visibility::Hidden } else { Visibility::Inherited });
    }
}

pub(crate) struct CouchPlugin;

impl Plugin for CouchPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LocalPlay>()
            .init_resource::<Views>()
            .add_systems(PreUpdate, read_seats.after(read_actions).after(track_gamepads))
            .add_systems(Update, manage_views.before(GameSet::Camera).after(crate::ai::manage_bots))
            .add_systems(Update, (hide_eliminated, pick_views).chain().after(GameSet::VehicleVisuals).before(GameSet::Camera).run_if(world_running));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_cover_the_screen_once() {
        for views in [1, 2, 4] {
            let area: f32 = (0..views).map(|n| view_rect(views, n).size().element_product()).sum();
            assert!((area - 1.0).abs() < 1e-6);
            for a in 0..views {
                for b in 0..a {
                    let shared = view_rect(views, a).intersect(view_rect(views, b));
                    assert!(shared.is_empty());
                }
            }
        }
    }
}
