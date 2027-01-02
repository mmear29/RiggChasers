//! Écran « Garage » : la voiture tourne en 3D au milieu (world/booth.rs), les
//! réglages autour. À gauche, les six voitures enregistrées ; à droite, ce
//! qu'on peint, puis « Personnaliser » (jantes, chapeau, emotes, fond du
//! garage) ; en bas, le modèle et les couleurs. On choisit
//! une couleur, puis on touche ce qu'on veut peindre, sur la voiture ou dans
//! la liste (paintshop.rs). Glisser la souris (ou le stick droit) fait
//! tourner la voiture.

use super::paintshop::*;
use super::scroll::{scroll_bar, ScrollMemory, Scroller};
use crate::*;
use crate::fx::smoke_field::SmokeField;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{MouseMotion, MouseWheel};

/// Ce qu'on est en train de faire dans le garage
#[derive(Resource)]
pub(crate) struct GarageEdit {
    pub(crate) slot: usize,
    pub(super) model: u8,
    pub(super) look: CarLook,
    /// L'outil, et la couleur en main (0 : enlever la peinture)
    pub(super) tool: Tool,
    pub(super) tint: Tint,
    /// La même dans le nuancier : teinte (0 à 360), vivacité, clarté
    pub(super) hsv: [f32; 3],
    /// Nuancier ouvert ; le stick droit y choisit une couleur
    picker: bool,
    pub(super) on_picker: bool,
    /// Fenêtre des jantes ouverte : la voiture se met de côté
    rims: bool,
    /// Fenêtre des chapeaux ouverte
    hats: bool,
    /// Fenêtre des emotes ouverte : la voiture joue celle qu'on regarde
    emotes: bool,
    /// Fenêtre des fonds de garage ouverte
    rooms: bool,
    /// Emote regardée (place dans `EMOTES` + 1), et depuis quand elle joue (s)
    emote: u8,
    emote_time: f32,
    /// « Garder » : le prochain clic sur une des quatre cases y met la couleur
    keeping: bool,
    /// Coups de pistolet à montrer, et instant où la voiture change de couleur
    pub(super) sprays: Vec<Spray>,
    pub(super) blown: Vec<Blown>,
    /// La pipette vient de prendre une couleur : bruit à jouer
    pub(super) sipped: bool,
    /// Changements de cette voiture : à annuler, à rétablir, et son dernier état connu
    past: Vec<(u8, CarLook)>,
    future: Vec<(u8, CarLook)>,
    known: (u8, CarLook),
    pub(super) show_at: f32,
    /// Elle vient de changer : à enregistrer (voir `remember`)
    changed: bool,
    /// Un clic de plus à confirmer (vider la place)
    confirm: Option<GarageAction>,
    pub(super) note: String,
    /// Dernier geste sur la voiture (s) : elle reprend sa rotation après
    pub(super) touched: f32,
    /// Téléphone debout : page ouverte (0 voitures, 1 couleurs, 2 chapeaux,
    /// 3 jantes, 4 emotes, 5 fonds de garage)
    page: u8,
    /// Échelle des pompiers sortie
    pub(crate) ladder: bool,
}

impl Default for GarageEdit {
    fn default() -> Self {
        let mut edit = GarageEdit {
            slot: 0,
            model: 1,
            look: CarLook::default(),
            tool: Tool::Gun,
            tint: 0,
            hsv: [0.0, 1.0, 1.0],
            picker: false,
            rims: false,
            hats: false,
            emotes: false,
            rooms: false,
            emote: DANCE,
            emote_time: 0.0,
            on_picker: false,
            keeping: false,
            sprays: Vec::new(),
            blown: Vec::new(),
            sipped: false,
            past: Vec::new(),
            future: Vec::new(),
            known: (1, CarLook::default()),
            show_at: 0.0,
            changed: false,
            confirm: None,
            note: String::new(),
            touched: -10.0,
            page: 1,
            ladder: false,
        };
        edit.hold(6);
        edit
    }
}

impl GarageEdit {
    pub(crate) fn open(&mut self, garage: &Garage, slot: usize) {
        self.slot = slot;
        self.changed = false;
        self.show_at = 0.0;
        // (place vide : on part de la voiture affichée, sans rien perdre)
        if let Some((car, model)) = garage.cars.get(slot).and_then(|c| c.as_ref()).and_then(|c| Some((c, c.model()?))) {
            self.model = model;
            self.look = car.look;
        }
        // (une autre place : on repart de cette voiture-là)
        (self.past.clear(), self.future.clear());
        self.known = (self.model, self.look);
    }

    /// Retient ce qui vient de changer sur la voiture ; vrai s'il y avait du neuf
    fn note_change(&mut self) -> bool {
        let now = (self.model, self.look);
        if now == self.known {
            return false;
        }
        self.past.push(std::mem::replace(&mut self.known, now));
        if self.past.len() > UNDO_MOST {
            self.past.remove(0);
        }
        self.future.clear();
        self.changed = true;
        true
    }

    /// Annule (ou rétablit) le dernier changement ; faux s'il n'y en a pas
    fn step_back(&mut self, redo: bool) -> bool {
        let (from, to) = if redo { (&mut self.future, &mut self.past) } else { (&mut self.past, &mut self.future) };
        let Some(state) = from.pop() else { return false };
        to.push(self.known);
        self.known = state;
        (self.model, self.look) = state;
        // (tout de suite, sans nuage)
        self.show_at = 0.0;
        self.changed = true;
        true
    }
}

/// Changements gardés pour « annuler »
const UNDO_MOST: usize = 100;

/// Après les clics : chaque changement de la voiture peut s'annuler, et il est
/// gardé tout de suite, à sa place ; elle devient celle du bac à sable
pub(crate) fn remember(mut edit: ResMut<GarageEdit>, mut garage: ResMut<Garage>, mut choice: ResMut<LobbyChoice>) {
    // (l'interface ne se refait que s'il y a du neuf)
    let quiet = edit.bypass_change_detection();
    quiet.note_change();
    if !std::mem::take(&mut quiet.changed) {
        return;
    }
    edit.set_changed();
    let (slot, model) = (edit.slot, edit.model);
    if garage.cars.len() <= slot {
        garage.cars.resize(slot + 1, None);
    }
    garage.cars[slot] = Some(SavedCar::new(model, edit.look));
    if let Err(e) = garage.save() {
        edit.note = format!("Pas enregistrée : {e}");
    }
    choice.take_slot(slot, model);
}

#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub(crate) enum GarageAction {
    Slot(u8),
    Model(i8),
    Undo,
    Redo,
    /// Peindre ceci (ou en prendre la couleur, avec la pipette)
    Target(u8),
    Color(Tint),
    Tool(Tool),
    /// Ouvrir ou fermer le nuancier
    Picker,
    /// Une des quatre couleurs gardées : la prendre, ou y mettre la sienne
    Kept(u8),
    Keep,
    Glass,
    /// Ouvrir ou fermer la fenêtre des jantes
    Rims,
    /// Monter cette jante (place dans `RIMS`)
    Rim(u8),
    /// Ouvrir ou fermer la fenêtre des chapeaux
    Hats,
    Hat(u8),
    /// Ouvrir ou fermer la fenêtre des emotes
    Emotes,
    /// Regarder cette emote (place dans `EMOTES` + 1)
    Emote(u8),
    /// En faire celle de la course, ou celle de la victoire
    EmoteRace,
    EmoteCheer,
    /// Ouvrir ou fermer la fenêtre des fonds de garage
    Rooms,
    /// Prendre ce fond (place dans `ROOMS`)
    Room(u8),
    /// Sortir ou ranger l'échelle (pompiers)
    Ladder,
    Delete,
    Leave,
    /// Téléphone debout : changer de page
    Page(u8),
}

pub(crate) fn open_garage(
    mut commands: Commands,
    mut edit: ResMut<GarageEdit>,
    garage: Res<Garage>,
    mut booths: ResMut<Booths>,
    (assets, images): (Res<AssetServer>, Option<ResMut<Assets<Image>>>),
    mut field: ResMut<SmokeField>,
    choice: Res<LobbyChoice>,
) {
    if let Some(mut images) = images {
        commands.insert_resource(PaintImages::new(&mut images, &assets));
    }
    // (la voiture du bac à sable ; une voiture du jeu, pas encore à nous : sur
    // la première place vide, où son premier changement la gardera)
    let slot = choice.garage_slot(&garage).or_else(|| garage.cars.iter().position(|c| c.is_none())).unwrap_or(0);
    *edit = GarageEdit::default();
    (edit.model, edit.look) = choice.car(&garage);
    edit.open(&garage, slot);
    field.clear();
    booths.0 = vec![BoothView { room: garage.room(), ..default() }];
}

pub(crate) fn close_garage(mut commands: Commands, mut booths: ResMut<Booths>, mut field: ResMut<SmokeField>, puffs: Query<Entity, Or<(With<Volute>, With<Smoke>)>>) {
    booths.0.clear();
    field.clear();
    for e in &puffs {
        commands.entity(e).despawn();
    }
}

/// Les clics (et la manette : voir pad_nav.rs)
#[allow(clippy::too_many_arguments)]
pub(crate) fn garage_actions(
    mut commands: Commands,
    (time, ui, settings): (Res<Time<Real>>, Res<UiSounds>, Res<Settings>),
    (actions, keys, mut typed): (Res<Actions>, Res<ButtonInput<KeyCode>>, EventReader<KeyboardInput>),
    mut garage: ResMut<Garage>,
    mut edit: ResMut<GarageEdit>,
    (lobby, mut choice, mut next): (Res<Lobby>, ResMut<LobbyChoice>, ResMut<NextState<AppState>>),
    mut buttons: Query<(&Interaction, &GarageAction, &mut BackgroundColor), Changed<Interaction>>,
) {
    let mut clicked = (actions.pad_back || keys.any_just_pressed([KeyCode::Escape, KeyCode::KeyG])).then_some(GarageAction::Leave);
    // Ctrl+Z : annuler ; Ctrl+Maj+Z (ou Ctrl+Y) : rétablir. La lettre écrite,
    // et non la place de la touche : elle change d'un clavier à l'autre.
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    for k in typed.read().filter(|k| ctrl && k.state.is_pressed()) {
        clicked = match &k.logical_key {
            Key::Character(c) if c.eq_ignore_ascii_case("z") => Some(if shift { GarageAction::Redo } else { GarageAction::Undo }),
            Key::Character(c) if c.eq_ignore_ascii_case("y") => Some(GarageAction::Redo),
            _ => clicked,
        };
    }
    for (interaction, action, mut bg) in &mut buttons {
        match interaction {
            Interaction::Hovered => {
                bg.0 = if *action == GarageAction::Leave { BACK_HOVER } else { MENU_BUTTON_HOVER };
                play_ui(&mut commands, &settings, &ui.hover, 0.35);
            }
            Interaction::None => bg.0 = resting(*action),
            Interaction::Pressed => clicked = Some(*action),
        }
    }
    let Some(action) = clicked else { return };
    play_ui(&mut commands, &settings, &ui.click, 0.6);
    let confirmed = edit.confirm.take() == Some(action);
    let edit = &mut *edit;
    edit.note.clear();
    let keeping = std::mem::take(&mut edit.keeping);
    match action {
        GarageAction::Slot(n) => {
            // (vers une place vide, la voiture affichée reste : on en fait une autre)
            edit.open(&garage, n as usize);
            if garage.cars.get(n as usize).is_some_and(|c| c.is_some()) {
                choice.take_slot(n as usize, edit.model);
            }
        }
        GarageAction::Model(step) => {
            let n = car_count().max(1) as i32;
            edit.model = (edit.model as i32 + step as i32).rem_euclid(n) as u8;
        }
        GarageAction::Undo | GarageAction::Redo => {
            let redo = action == GarageAction::Redo;
            edit.note = match (edit.step_back(redo), redo) {
                (true, false) => "Changement annulé",
                (true, true) => "Changement rétabli",
                (false, false) => "Rien à annuler",
                (false, true) => "Rien à rétablir",
            }
            .into();
        }
        GarageAction::Target(t) => match edit.tool {
            Tool::Gun => edit.paint(t as usize, None, time.elapsed_secs()),
            Tool::Dropper => edit.take(t as usize),
        },
        GarageAction::Color(c) => {
            edit.hold(c);
            edit.tool = Tool::Gun;
        }
        GarageAction::Tool(t) => edit.tool = t,
        // (une seule fenêtre à la fois)
        GarageAction::Picker | GarageAction::Rims | GarageAction::Hats | GarageAction::Emotes | GarageAction::Rooms => {
            let mine = [GarageAction::Picker, GarageAction::Rims, GarageAction::Hats, GarageAction::Emotes, GarageAction::Rooms].map(|a| a == action);
            let mut all = [&mut edit.picker, &mut edit.rims, &mut edit.hats, &mut edit.emotes, &mut edit.rooms];
            all.iter_mut().zip(mine).for_each(|(open, mine)| **open = mine && !**open);
            edit.emote_time = 0.0;
        }
        GarageAction::Room(n) if !garage.has_room(n) => {}
        GarageAction::Room(n) => {
            let r = &ROOMS[n as usize];
            garage.room = r.id.to_string();
            edit.note = match garage.save() {
                Ok(()) => r.name.into(),
                Err(e) => format!("Pas enregistré : {e}"),
            };
        }
        GarageAction::Emote(n) => (edit.emote, edit.emote_time) = (n, 0.0),
        GarageAction::EmoteRace | GarageAction::EmoteCheer => {
            let e = &EMOTES[(edit.emote as usize).clamp(1, EMOTES.len()) - 1];
            if garage.has_emote(edit.emote) {
                let race = action == GarageAction::EmoteRace;
                *(if race { &mut garage.emote } else { &mut garage.cheer }) = e.id.to_string();
                edit.note = match garage.save() {
                    Ok(()) if race => format!("« {} » : ton emote en course", e.name),
                    Ok(()) => format!("« {} » : ton emote de victoire", e.name),
                    Err(e) => format!("Pas enregistré : {e}"),
                };
            }
        }
        GarageAction::Rim(n) if !garage.owned_rims().contains(&n) => {}
        // (la jante d'origine de la voiture reste 0 : allure « sortie d'usine »)
        GarageAction::Rim(n) => edit.look.rim = if n == rim_of(edit.model, None) { 0 } else { n + 1 },
        GarageAction::Keep if edit.tint == 0 => edit.note = "Choisis d'abord une couleur".into(),
        GarageAction::Keep => {
            edit.keeping = !keeping;
            if edit.keeping {
                edit.note = "Dans quelle case garder cette couleur ?".into();
            }
        }
        GarageAction::Kept(n) => {
            let n = n as usize % garage.inks.len();
            // (case vide : la couleur en main y va tout de suite)
            if (keeping || garage.inks[n] == 0) && edit.tint != 0 {
                garage.inks[n] = edit.tint;
                edit.note = match garage.save() {
                    Ok(()) => format!("Couleur gardée dans la case {}", n + 1),
                    Err(e) => format!("Pas gardée : {e}"),
                };
            } else if garage.inks[n] != 0 {
                edit.hold(garage.inks[n]);
                edit.tool = Tool::Gun;
            } else {
                edit.note = "Choisis d'abord une couleur".into();
            }
        }
        GarageAction::Glass => edit.look.solid_glass = !edit.look.solid_glass,
        GarageAction::Hat(h) if !garage.has_hat(h) => {}
        GarageAction::Hat(h) => edit.look.hat = h,
        GarageAction::Ladder => edit.ladder = !edit.ladder,
        GarageAction::Page(k) => (edit.page, edit.rims, edit.emotes, edit.rooms, edit.emote_time) = (k, k == 3, k == 4, k == 5, 0.0),
        GarageAction::Delete => {
            if garage.cars[edit.slot].is_none() {
                edit.note = "Cette place est déjà vide".into();
            } else if confirmed {
                let slot = edit.slot;
                garage.cars[slot] = None;
                edit.note = match garage.save() {
                    Ok(()) => format!("Place {} vidée", slot + 1),
                    Err(e) => format!("Pas enregistré : {e}"),
                };
            } else {
                edit.confirm = Some(action);
                edit.note = format!("Reclique pour vider la place {}", edit.slot + 1);
            }
        }
        GarageAction::Leave => next.set(if lobby.active() { AppState::Lobby } else { AppState::MainMenu }),
    }
}

/// Souris (glisser, molette) et stick droit : tourner la voiture, approcher
#[allow(clippy::too_many_arguments)]
pub(crate) fn garage_turn(
    (time, garage): (Res<Time<Real>>, Res<Garage>),
    (mouse, touches): (Res<ButtonInput<MouseButton>>, Res<Touches>),
    mut motion: EventReader<MouseMotion>,
    mut wheel: EventReader<MouseWheel>,
    actions: Res<Actions>,
    buttons: Query<&Interaction, With<Button>>,
    mut edit: ResMut<GarageEdit>,
    mut booths: ResMut<Booths>,
    (memory, window, panel): (Res<ScrollMemory>, Query<&Window, With<bevy::window::PrimaryWindow>>, Query<&ComputedNode, With<TallPanel>>),
    // (en train de la tourner, sa vitesse en rad/s, et où était le doigt)
    (mut dragging, mut spin, mut finger): (Local<bool>, Local<f32>, Local<Option<(u64, Vec2)>>),
) {
    let mut delta: Vec2 = motion.read().map(|m| m.delta).sum();
    // (téléphone : le doigt fait comme la souris. Tant qu'il est immobile, Bevy
    // répète son dernier déplacement : on le mesure donc ici)
    let now_at = touches.iter().next().map(|t| (t.id(), t.position()));
    let fingers = now_at.is_some();
    if let (Some(now), Some(was)) = (now_at, *finger) {
        delta += if now.0 == was.0 { now.1 - was.1 } else { Vec2::ZERO };
    }
    *finger = now_at;
    let zoom: f32 = wheel.read().map(|w| w.y.clamp(-1.0, 1.0)).sum();
    if mouse.just_pressed(MouseButton::Left) || mouse.just_pressed(MouseButton::Right) || touches.any_just_pressed() {
        *dragging = buttons.iter().all(|i| *i == Interaction::None) && !memory.held();
        // (la toucher l'arrête)
        if *dragging {
            *spin = 0.0;
        }
    }
    if !fingers && !mouse.pressed(MouseButton::Left) && !mouse.pressed(MouseButton::Right) {
        *dragging = false;
    }
    let (now, dt) = (time.elapsed_secs(), time.delta_secs().min(0.1));
    let Some(view) = booths.0.first_mut() else { return };
    view.room = garage.room();
    // (un coup de pistolet : la nouvelle couleur attend d'être cachée par la fumée)
    let other = view.car.is_none_or(|c| c.0 != edit.model);
    if view.car != Some((edit.model, edit.look)) && (other || now >= edit.show_at) {
        view.car = Some((edit.model, edit.look));
    }
    // BANC_ANGLE="hauteur,distance[,1]" : d'où l'on regarde ; 1 : sans voiture (banc d'essai)
    #[cfg(feature = "banc")]
    if let Ok(text) = std::env::var("BANC_ANGLE") {
        let a: Vec<f32> = text.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if let [pitch, distance, ..] = a[..] {
            (view.pitch, view.distance) = (pitch, distance);
            view.car = view.car.filter(|_| a.len() < 3);
        }
    }
    // (elle se range quand on passe à une voiture qui n'en a pas)
    if car_def(edit.model).ladder.is_none() {
        view.ladder = 0.0;
        edit.bypass_change_detection().ladder = false;
    }
    let step = dt / LADDER_TIME.get().max(0.05);
    view.ladder += (edit.ladder as u8 as f32 - view.ladder).clamp(-step, step);
    // (cadre de la manette sur le nuancier : le stick y choisit la couleur)
    let mut turn = if edit.on_picker { Vec2::ZERO } else { actions.camera * dt * Vec2::new(3.0, -1.2) };
    if *dragging {
        turn += delta * Vec2::new(0.009, 0.005);
        // vitesse de la main, sur les tout derniers instants : c'est elle qui
        // reste quand on lâche (rien si la main s'était arrêtée)
        *spin += (delta.x * 0.009 / dt.max(0.001) - *spin) * (1.0 - (-dt / 0.05).exp());
        let most = GARAGE_SPIN.get() * TAU;
        *spin = spin.clamp(-most, most);
    } else if *spin != 0.0 {
        // lancée : vite d'abord, puis de moins en moins
        turn.x += *spin * dt;
        *spin *= (-dt / GARAGE_SPIN_TIME.get().max(0.05)).exp();
        if spin.abs() < 0.03 || actions.camera.x != 0.0 {
            *spin = 0.0;
        }
    }
    if turn != Vec2::ZERO || zoom != 0.0 {
        edit.bypass_change_detection().touched = now;
    }
    view.yaw += turn.x;
    view.pitch = (view.pitch + turn.y).clamp(0.05, 1.0);
    view.distance = (view.distance - zoom * 0.5).clamp(5.0, 9.5);
    // (téléphone debout : la voiture est au milieu de la place libre, entre le
    // nom et les boutons, dont la hauteur change avec la page)
    if !touch_portrait() {
        view.lift = 0.06;
    } else if let (Ok(w), Ok(p)) = (window.get_single(), panel.get_single()) {
        let high = w.physical_height().max(1) as f32;
        let (top, bottom) = (0.16, 1.0 - 0.025 - p.size().y / high);
        let want = (0.5 - (top + bottom) * 0.5).clamp(0.0, 0.31);
        view.lift += (want - view.lift) * if p.size().y > 0.0 { 1.0 - (-9.0 * dt).exp() } else { 0.0 };
    }
    if edit.rims {
        // (de trois quarts, roues bien en vue ; on peut toujours la tourner)
        if now - edit.touched > 1.0 {
            let far = (RIM_YAW - view.yaw + PI).rem_euclid(TAU) - PI;
            view.yaw += far * (1.0 - (-5.0 * dt).exp());
        }
    } else if edit.emotes {
        // (de trois quarts : c'est elle qui bouge, pas le plateau)
        if now - edit.touched > 1.0 {
            let far = (EMOTE_YAW - view.yaw + PI).rem_euclid(TAU) - PI;
            view.yaw += far * (1.0 - (-4.0 * dt).exp());
        }
    } else if now - edit.touched > 4.0 {
        view.yaw += GARAGE_TURN.get() * dt;
    }
}

/// Angle de la voiture quand on choisit ses jantes
const RIM_YAW: f32 = -1.25;
/// Et quand on regarde ses emotes : de trois quarts face
const EMOTE_YAW: f32 = 2.45;

/// La voiture exposée joue l'emote regardée, encore et encore
#[allow(clippy::type_complexity)]
pub(crate) fn garage_emote(
    time: Res<Time<Real>>,
    (mut edit, booths): (ResMut<GarageEdit>, Res<Booths>),
    mut cars: Query<(&mut Transform, &BoothCar, &mut EmoteFx, &mut CarLights, &Children), Without<Wheel>>,
    mut wheels: Query<(&Wheel, &mut WheelRot, &mut Transform), Without<BoothCar>>,
    mut playing: Local<bool>,
) {
    let on = edit.emotes;
    // (fermée : une dernière fois, pour la reposer)
    if !on && !std::mem::replace(&mut *playing, false) {
        return;
    }
    *playing = on;
    let dt = time.delta_secs().min(0.05);
    let edit = edit.bypass_change_detection();
    edit.emote_time += dt;
    // (elle attend un peu avant de recommencer ; le dodo ne finit pas)
    let long = VICTORY_DANCE.get().max(1.0);
    if edit.emote_time > long + 2.0 && edit.emote != SLEEP {
        edit.emote_time = 0.0;
    }
    let beat = if on { (edit.emote_time - 0.3) / long * BEATS } else { 0.0 };
    let yaw = booths.0.first().map_or(0.0, |v| v.yaw);
    for (mut tf, car, mut fx, mut lights, children) in &mut cars {
        let def = car_def(car.0);
        let pose = emote_pose(edit.emote, beat, &def, false);
        pose_show_car((&def, &pose, booth::turntable_top(), yaw), dt, &mut tf, children, &mut wheels);
        fx.set_if_neq(if on { emote_effects(edit.emote, beat) } else { EmoteFx::default() });
        lights.set_if_neq(CarLights { wanted: Some(on && emote_lights(edit.emote, beat)) });
    }
}

const PANEL: Color = Color::srgba(0.03, 0.05, 0.10, 0.72);
/// Fond des boutons : assez sombre pour qu'on les lise devant l'anneau lumineux
const GARAGE_BUTTON: Color = Color::srgba(0.13, 0.15, 0.22, 0.8);
const GOLD: Color = Color::srgb(1.0, 0.85, 0.3);
/// « Retour au lobby » : la couleur du bouton JOUER
const BACK: Color = Color::srgb(0.21, 0.84, 0.90);
const BACK_HOVER: Color = Color::srgb(0.49, 0.92, 0.96);
const BACK_TEXT: Color = Color::srgb(0.05, 0.09, 0.19);
const KEPT: &str = "Tes changements sont gardés tout seuls et se voient aussitôt dans le bac à sable";

/// Fond d'un bouton que personne ne touche
fn resting(action: GarageAction) -> Color {
    if action == GarageAction::Leave { BACK } else { GARAGE_BUTTON }
}

/// Refait l'interface quand quelque chose change
#[allow(clippy::too_many_arguments)]
pub(crate) fn garage_ui(
    mut commands: Commands,
    fonts: Res<HudFonts>,
    garage: Res<Garage>,
    edit: Res<GarageEdit>,
    (controls, pad): (Res<Controls>, Res<ActivePad>),
    (mut thumbs, pics): (ResMut<Thumbs>, Res<PaintImages>),
    mut images: ResMut<Assets<Image>>,
    old: Query<Entity, With<ScreenUi>>,
    screen: Res<State<AppState>>,
    memory: Res<ScrollMemory>,
    mut way: Local<bool>,
) {
    let tall = touch_portrait();
    let turned = std::mem::replace(&mut *way, tall) != tall;
    if !old.is_empty() && !turned && !screen.is_changed() && !garage.is_changed() && !edit.is_changed() && !controls.is_changed() {
        return;
    }
    for e in &old {
        commands.entity(e).despawn_recursive();
    }
    let f = &*fonts;
    if tall {
        tall_garage(&mut commands, f, &garage, &edit, &pics, &mut thumbs, &mut images, memory.at(PIECES));
        return;
    }
    let look = &edit.look;
    let column = |side: UiRect, width: f32, gap: f32| {
        (
            Node {
                position_type: PositionType::Absolute,
                top: side.top,
                left: side.left,
                right: side.right,
                bottom: side.bottom,
                width: Val::Px(width),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(gap),
                padding: UiRect::all(Val::Px(9.0)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderRadius::all(Val::Px(12.0)),
        )
    };
    commands
        .spawn((
            Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
            BackgroundColor(Color::NONE),
            GlobalZIndex(10),
            ScreenUi,
        ))
        .with_children(|root| {
            // ── À gauche : les six places, le nuancier ou les jantes ──
            root.spawn(column(UiRect { left: Val::Px(16.0), top: Val::Px(16.0), right: Val::Auto, bottom: Val::Auto }, if edit.rims || edit.hats || edit.emotes || edit.rooms { 372.0 } else { 216.0 }, 5.0)).with_children(|c| {
                if edit.rims || edit.hats || edit.emotes || edit.rooms {
                    let (title, close) = if edit.rims {
                        ("Mes jantes", GarageAction::Rims)
                    } else if edit.hats {
                        ("Mes chapeaux", GarageAction::Hats)
                    } else if edit.rooms {
                        ("Mes garages", GarageAction::Rooms)
                    } else {
                        ("Mes emotes", GarageAction::Emotes)
                    };
                    c.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|r| {
                        label(r, f, title, 20.0, Color::WHITE);
                        button(r, close, 40.0, 30.0, false, JustifyContent::Center, |b| label(b, f, "×", 20.0, Color::WHITE));
                    });
                    c.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(6.0), row_gap: Val::Px(6.0), ..default() }).with_children(|g| {
                        if edit.rims {
                            rim_cards(g, f, &pics, &garage, &edit, (84.0, 96.0));
                        } else if edit.hats {
                            hat_cards(g, f, &pics, &garage, look, (84.0, 96.0));
                        } else if edit.rooms {
                            room_cards(g, f, &pics, &garage, (174.0, 172.0));
                        } else {
                            emote_cards(g, f, &pics, &garage, &edit, (84.0, 96.0));
                        }
                    });
                    if edit.rooms {
                        room_about(c, f, &garage, 354.0);
                    }
                    if edit.emotes {
                        let (key, pad_key) = (controls.keyboard[Action::Emote.index()], controls.pad[Action::Emote.index()]);
                        let key = if controls.device == InputDevice::Gamepad {
                            pad_key.iter().flatten().next().map(|b| format!("{}, appui long", pad.style.button(*b)))
                        } else {
                            key.iter().flatten().next().map(|k| k.label())
                        };
                        emote_choice(c, f, &garage, &edit, key, (354.0, 44.0));
                    }
                    return;
                }
                if edit.picker {
                    label(c, f, "Ma couleur", 20.0, Color::WHITE);
                    spawn_picker(c, &pics, edit.hsv, 196.0, 170.0);
                    c.spawn((
                        Node { height: Val::Px(44.0), border: UiRect::all(Val::Px(1.0)), ..default() },
                        BackgroundColor(garage_color(edit.tint).map_or(Color::NONE, |c| c.1)),
                        BorderColor(Color::srgba(1.0, 1.0, 1.0, 0.6)),
                        BorderRadius::all(Val::Px(6.0)),
                        TintShown,
                    ));
                    small(c, f, "Choisis la teinte sur la barre, puis la nuance dans le carré.", 14.0, 196.0);
                    button(c, GarageAction::Picker, 196.0, 38.0, false, JustifyContent::Center, |b| label(b, f, "Mes voitures", 16.0, Color::WHITE));
                    return;
                }
                label(c, f, "Mes voitures", 20.0, Color::WHITE);
                for (n, car) in garage.cars.iter().enumerate() {
                    let car = car.as_ref().and_then(|s| Some((s.model()?, s.look)));
                    button(c, GarageAction::Slot(n as u8), 196.0, 66.0, edit.slot == n, JustifyContent::FlexStart, |b| {
                        label(b, f, &(n + 1).to_string(), 18.0, if edit.slot == n { GOLD } else { Color::srgba(1.0, 1.0, 1.0, 0.6) });
                        match car {
                            Some((model, look)) => {
                                b.spawn((ImageNode::new(thumbs.get(&mut images, model, look)), Node { width: Val::Px(84.0), height: Val::Px(57.0), ..default() }));
                                small(b, f, &look_name(model, &look), 13.0, 72.0);
                            }
                            None => small(b, f, "Vide", 15.0, 100.0),
                        }
                    });
                }
            });
            // ── À droite : ce qu'on peint, puis ce qu'on ajoute ──
            let side = Node { position_type: PositionType::Absolute, right: Val::Px(16.0), top: Val::Px(16.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(8.0), ..default() };
            let panel = || {
                let node = Node { width: Val::Px(236.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(3.0), padding: UiRect::all(Val::Px(8.0)), ..default() };
                (node, BackgroundColor(PANEL), BorderRadius::all(Val::Px(12.0)))
            };
            root.spawn(side).with_children(|side| {
            side.spawn(panel()).with_children(|c| {
                label(c, f, if edit.tool == Tool::Gun { "Peindre" } else { "Prendre la couleur" }, 20.0, Color::WHITE);
                for k in targets(edit.model) {
                    button(c, GarageAction::Target(k as u8), 216.0, 22.0, false, JustifyContent::SpaceBetween, |b| {
                        label(b, f, target_name(k), 14.0, Color::WHITE);
                        swatch(b, garage_color(look.target(k)).map(|c| c.1), 34.0, 14.0);
                    });
                }
                button(c, GarageAction::Glass, 216.0, 22.0, false, JustifyContent::Center, |b| {
                    label(b, f, if look.solid_glass { "Vitres : couleur pleine" } else { "Vitres : teintées" }, 14.0, Color::WHITE);
                });
            });
            side.spawn(panel()).with_children(|c| {
                label(c, f, "Personnaliser", 20.0, Color::WHITE);
                let hat = (look.hat as usize).checked_sub(1).filter(|h| *h < HATS.len());
                let (rim, emote, place) = (rim_of(edit.model, Some(look)) as usize, garage.race_emote() as usize - 1, garage.room() as usize);
                let room = ROOMS[place].name;
                let room = room.strip_prefix("Garage de ").or(room.strip_prefix("Garage ")).unwrap_or(room);
                let all = [
                    (GarageAction::Rims, edit.rims, "Jantes", RIMS[rim].name, Some(&pics.rims[rim])),
                    (GarageAction::Hats, edit.hats, "Chapeau", hat.map_or("aucun", |h| HATS[h]), hat.map(|h| &pics.hats[h])),
                    (GarageAction::Emotes, edit.emotes, "Emotes", EMOTES[emote].name, Some(&pics.emotes[emote])),
                    (GarageAction::Rooms, edit.rooms, "Garage", room, Some(&pics.rooms[place])),
                ];
                c.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(6.0), row_gap: Val::Px(6.0), ..default() }).with_children(|g| {
                    for (action, open, title, name, image) in all {
                        custom(g, f, action, open, (title, name), image);
                    }
                });
            });
            });
            // ── En bas : modèle et couleurs ──
            root.spawn(Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(14.0),
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(7.0),
                ..default()
            })
            .with_children(|c| {
                row(c, |r| {
                    step_button(r, &edit, &pics, false, (50.0, 38.0));
                    r.spawn(Node { width: Val::Px(10.0), ..default() });
                    button(r, GarageAction::Model(-1), 50.0, 38.0, false, JustifyContent::Center, |b| label(b, f, "◀", 20.0, Color::WHITE));
                    let faint = Color::srgba(1.0, 1.0, 1.0, 0.75);
                    let state = if !edit.note.is_empty() {
                        (edit.note.clone(), GOLD)
                    } else {
                        (format!("Place {}", edit.slot + 1), faint)
                    };
                    let title = Node { width: Val::Px(430.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)), ..default() };
                    r.spawn((title, BackgroundColor(PANEL), BorderRadius::all(Val::Px(8.0)))).with_children(|b| {
                        label(b, f, &look_name(edit.model, look), 23.0, Color::WHITE);
                        label(b, f, &state.0, 14.0, state.1);
                    });
                    button(r, GarageAction::Model(1), 50.0, 38.0, false, JustifyContent::Center, |b| label(b, f, "▶", 20.0, Color::WHITE));
                    r.spawn(Node { width: Val::Px(10.0), ..default() });
                    step_button(r, &edit, &pics, true, (50.0, 38.0));
                });
                row(c, |r| {
                    tool_buttons(r, f, &edit, &pics, 42.0);
                    button(r, GarageAction::Color(0), 118.0, 42.0, edit.tint == 0, JustifyContent::Center, |b| label(b, f, "Sans peinture", 14.0, Color::WHITE));
                    for n in 1..=COLOR_COUNT as Tint {
                        button(r, GarageAction::Color(n), 46.0, 42.0, edit.tint == n, JustifyContent::Center, |b| swatch(b, garage_color(n).map(|c| c.1), 32.0, 28.0));
                    }
                    button(r, GarageAction::Picker, 62.0, 42.0, edit.picker, JustifyContent::Center, |b| rainbow(b, &pics, 46.0, 28.0));
                    r.spawn(Node { width: Val::Px(6.0), ..default() });
                    for (n, tint) in garage.inks.iter().enumerate() {
                        let chosen = edit.keeping || *tint != 0 && edit.tint == *tint;
                        button(r, GarageAction::Kept(n as u8), 46.0, 42.0, chosen, JustifyContent::Center, |b| swatch(b, garage_color(*tint).map(|c| c.1), 32.0, 28.0));
                    }
                    button(r, GarageAction::Keep, 74.0, 42.0, edit.keeping, JustifyContent::Center, |b| label(b, f, "Garder", 14.0, Color::WHITE));
                });
                row(c, |r| {
                    button(r, GarageAction::Delete, 150.0, 40.0, false, JustifyContent::Center, |b| label(b, f, "Vider la place", 16.0, Color::WHITE));
                    back_button(r, f, 408.0, 40.0, controls.device != InputDevice::Gamepad);
                    if car_def(edit.model).ladder.is_some() {
                        button(r, GarageAction::Ladder, 150.0, 40.0, edit.ladder, JustifyContent::Center, |b| label(b, f, ladder_name(&edit), 16.0, Color::WHITE));
                    } else {
                        r.spawn(Node { width: Val::Px(150.0), ..default() });
                    }
                });
                let hint = if controls.device == InputDevice::Gamepad {
                    let what = if edit.picker { "tourner la voiture, ou choisir la nuance quand le cadre est dessus" } else { "tourner la voiture" };
                    format!("Stick droit : {what} · {} : retour", pad.style.button(GamepadButton::East))
                } else {
                    let click = if edit.tool == Tool::Gun { "la peindre" } else { "prendre sa couleur" };
                    format!("Cliquer une pièce : {click} · glisser : tourner la voiture · molette : s'approcher · Ctrl+Z : annuler · Ctrl+Maj+Z : rétablir")
                };
                // (un fond sombre : certains garages sont tout blancs)
                let help = Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::axes(Val::Px(12.0), Val::Px(2.0)), ..default() };
                c.spawn((help, BackgroundColor(PANEL), BorderRadius::all(Val::Px(8.0)))).with_children(|c| {
                    label(c, f, KEPT, 14.0, Color::WHITE);
                    label(c, f, &hint, 13.0, Color::srgba(1.0, 1.0, 1.0, 0.7));
                });
            });
            spawn_pointer(root, f, if edit.tool == Tool::Gun { pics.gun.clone() } else { pics.dropper.clone() }, garage_color(edit.tint).map(|c| c.1).filter(|_| edit.tool == Tool::Gun));
        });
}

/// La liste des pièces à peindre, qui défile (téléphone debout)
const PIECES: &str = "pièces";

/// Le bas du Garage sur téléphone debout : la voiture se centre au-dessus
#[derive(Component)]
pub(crate) struct TallPanel;

/// Téléphone debout : le nom en haut, la voiture dessous, et en bas trois pages
/// de gros boutons
fn tall_garage(commands: &mut Commands, f: &HudFonts, garage: &Garage, edit: &GarageEdit, pics: &PaintImages, thumbs: &mut Thumbs, images: &mut Assets<Image>, scrolled: f32) {
    const WIDE: f32 = 448.0;
    // (deux colonnes, et la barre de défilement)
    const PIECE: f32 = 212.0;
    let look = &edit.look;
    let mid = JustifyContent::Center;
    let grid = |p: &mut ChildBuilder, build: &mut dyn FnMut(&mut ChildBuilder)| {
        p.spawn(Node { width: Val::Px(WIDE), flex_wrap: FlexWrap::Wrap, justify_content: mid, column_gap: Val::Px(8.0), row_gap: Val::Px(8.0), ..default() }).with_children(|g| build(g));
    };
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                padding: UiRect::vertical(Val::Px(26.0)),
                ..default()
            },
            BackgroundColor(Color::NONE),
            GlobalZIndex(10),
            ScreenUi,
        ))
        .with_children(|root| {
            // ── En haut : le modèle, puis annuler et rétablir ──
            root.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(10.0), ..default() }).with_children(|top| {
            row(top, |r| {
                button(r, GarageAction::Model(-1), 66.0, 66.0, false, mid, |b| label(b, f, "◀", 28.0, Color::WHITE));
                let state = if !edit.note.is_empty() {
                    (edit.note.clone(), GOLD)
                } else {
                    (format!("Place {}", edit.slot + 1), Color::WHITE)
                };
                let title = Node { width: Val::Px(304.0), min_height: Val::Px(66.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, justify_content: mid, padding: UiRect::all(Val::Px(6.0)), ..default() };
                r.spawn((title, BackgroundColor(PANEL), BorderRadius::all(Val::Px(10.0)))).with_children(|b| {
                    for (text, size, color) in [(look_name(edit.model, look), 20.0, Color::WHITE), (state.0, 14.0, state.1)] {
                        b.spawn((Text::new(text), TextFont { font: f.bold.clone(), font_size: size, ..default() }, TextColor(color), TextLayout::new_with_justify(JustifyText::Center)));
                    }
                });
                button(r, GarageAction::Model(1), 66.0, 66.0, false, mid, |b| label(b, f, "▶", 28.0, Color::WHITE));
            });
            top.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() }).with_children(|r| {
                step_button(r, edit, pics, false, (66.0, 58.0));
                step_button(r, edit, pics, true, (66.0, 58.0));
            });
            });
            // ── En bas : la page ouverte, puis les boutons de toujours ──
            let panel = Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(12.0), padding: UiRect::all(Val::Px(10.0)), ..default() };
            root.spawn((panel, BackgroundColor(PANEL), BorderRadius::all(Val::Px(14.0)), TallPanel)).with_children(|c| {
                match edit.page {
                    0 => grid(c, &mut |g| {
                        for (n, car) in garage.cars.iter().enumerate() {
                            let car = car.as_ref().and_then(|s| Some((s.model()?, s.look)));
                            button(g, GarageAction::Slot(n as u8), 220.0, 92.0, edit.slot == n, JustifyContent::FlexStart, |b| {
                                label(b, f, &(n + 1).to_string(), 20.0, if edit.slot == n { GOLD } else { Color::WHITE });
                                match car {
                                    Some((model, look)) => {
                                        b.spawn((ImageNode::new(thumbs.get(images, model, look)), Node { width: Val::Px(96.0), height: Val::Px(65.0), ..default() }));
                                        small(b, f, &look_name(model, &look), 14.0, 74.0);
                                    }
                                    None => small(b, f, "Vide", 18.0, 100.0),
                                }
                            });
                        }
                    }),
                    1 => {
                        grid(c, &mut |g| {
                            tool_buttons(g, f, edit, pics, 54.0);
                            button(g, GarageAction::Color(0), 130.0, 54.0, edit.tint == 0, mid, |b| label(b, f, "Sans peinture", 15.0, Color::WHITE));
                            button(g, GarageAction::Picker, 130.0, 54.0, edit.picker, mid, |b| rainbow(b, pics, 108.0, 32.0));
                            for n in 1..=COLOR_COUNT as Tint {
                                button(g, GarageAction::Color(n), 82.0, 48.0, edit.tint == n, mid, |b| swatch(b, garage_color(n).map(|c| c.1), 60.0, 32.0));
                            }
                            for (n, tint) in garage.inks.iter().enumerate() {
                                let chosen = edit.keeping || *tint != 0 && edit.tint == *tint;
                                button(g, GarageAction::Kept(n as u8), 82.0, 48.0, chosen, mid, |b| swatch(b, garage_color(*tint).map(|c| c.1), 60.0, 32.0));
                            }
                            button(g, GarageAction::Keep, 82.0, 48.0, edit.keeping, mid, |b| label(b, f, "Garder", 16.0, Color::WHITE));
                        });
                        if edit.picker {
                            c.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(10.0), ..default() }).with_children(|c| spawn_picker(c, pics, edit.hsv, WIDE, 200.0));
                        }
                        let pieces = |g: &mut ChildBuilder| {
                            for k in targets(edit.model) {
                                button(g, GarageAction::Target(k as u8), PIECE, 42.0, false, JustifyContent::SpaceBetween, |b| {
                                    label(b, f, target_name(k), 15.0, Color::WHITE);
                                    swatch(b, garage_color(look.target(k)).map(|c| c.1), 30.0, 22.0);
                                });
                            }
                            button(g, GarageAction::Glass, PIECE, 42.0, false, mid, |b| label(b, f, if look.solid_glass { "Vitres pleines" } else { "Vitres teintées" }, 16.0, Color::WHITE));
                            if car_def(edit.model).ladder.is_some() {
                                button(g, GarageAction::Ladder, PIECE, 42.0, edit.ladder, mid, |b| label(b, f, ladder_name(edit), 16.0, Color::WHITE));
                            }
                        };
                        if !edit.picker {
                            // (trois lignes et demie : la dernière, coupée, dit qu'il y en a d'autres)
                            const VIEW: f32 = 3.0 * 50.0 + 22.0;
                            let count = targets(edit.model).len() + 1 + car_def(edit.model).ladder.is_some() as usize;
                            let whole = count.div_ceil(2) as f32 * 50.0 - 8.0;
                            c.spawn(Node { width: Val::Px(WIDE), column_gap: Val::Px(8.0), ..default() }).with_children(|r| {
                                r.spawn((
                                    Node { width: Val::Px(PIECE * 2.0 + 8.0), height: Val::Px(VIEW), flex_wrap: FlexWrap::Wrap, align_content: AlignContent::FlexStart, column_gap: Val::Px(8.0), row_gap: Val::Px(8.0), overflow: Overflow::scroll_y(), ..default() },
                                    ScrollPosition { offset_y: scrolled, ..default() },
                                    Scroller(PIECES),
                                ))
                                .with_children(|g| pieces(g));
                                scroll_bar(r, PIECES, VIEW, whole);
                            });
                        }
                    }
                    3 => grid(c, &mut |g| {
                        rim_cards(g, f, pics, garage, edit, (106.0, 108.0));
                    }),
                    4 => {
                        grid(c, &mut |g| emote_cards(g, f, pics, garage, edit, (106.0, 108.0)));
                        emote_choice(c, f, garage, edit, None, (WIDE, 56.0));
                    }
                    5 => {
                        grid(c, &mut |g| room_cards(g, f, pics, garage, (220.0, 128.0)));
                        room_about(c, f, garage, WIDE);
                    }
                    _ => grid(c, &mut |g| hat_cards(g, f, pics, garage, look, (106.0, 108.0))),
                }
                // (sous la page : ils ne bougent pas quand elle change de hauteur)
                row(c, |r| {
                    for (k, name) in ["Voitures", "Couleurs", "Chapeaux", "Jantes", "Emotes", "Garages"].iter().enumerate() {
                        button(r, GarageAction::Page(k as u8), 69.6, 54.0, edit.page == k as u8, mid, |b| label(b, f, name, 12.5, if edit.page == k as u8 { GOLD } else { Color::WHITE }));
                    }
                });
                row(c, |r| {
                    button(r, GarageAction::Delete, 128.0, 60.0, false, mid, |b| label(b, f, "Vider", 20.0, Color::WHITE));
                    back_button(r, f, 312.0, 60.0, false);
                });
            });
        });
}

/// Une jante, un chapeau ou une emote à choisir : son image, puis son nom. On
/// ne montre que ce qu'on a (le reste à gagner est dans la page Progression)
fn card(p: &mut ChildBuilder, f: &HudFonts, image: Option<&Handle<Image>>, name: &str, action: GarageAction, chosen: bool, (width, height): (f32, f32)) {
    button(p, action, width, height, chosen, JustifyContent::Center, |b| {
        b.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(3.0), ..default() }).with_children(|c| {
            if let Some(image) = image {
                c.spawn((ImageNode::new(image.clone()), Node { width: Val::Px(height - 40.0), height: Val::Px(height - 40.0), ..default() }));
            }
            c.spawn((
                Text::new(name),
                TextFont { font: f.bold.clone(), font_size: 11.0, ..default() },
                TextColor(if chosen { GOLD } else { Color::WHITE }),
                TextLayout::new_with_justify(JustifyText::Center),
                Node { max_width: Val::Px(width - 8.0), ..default() },
            ));
        });
    });
}

fn rim_cards(p: &mut ChildBuilder, f: &HudFonts, pics: &PaintImages, garage: &Garage, edit: &GarageEdit, size: (f32, f32)) {
    let (owned, on) = (garage.owned_rims(), rim_of(edit.model, Some(&edit.look)));
    for (n, rim) in RIMS.iter().enumerate().filter(|r| owned.contains(&(r.0 as u8))) {
        card(p, f, Some(&pics.rims[n]), rim.name, GarageAction::Rim(n as u8), on as usize == n, size);
    }
}

fn hat_cards(p: &mut ChildBuilder, f: &HudFonts, pics: &PaintImages, garage: &Garage, look: &CarLook, size: (f32, f32)) {
    card(p, f, None, "Sans chapeau", GarageAction::Hat(0), look.hat == 0, size);
    // (la couronne : seulement pendant la fête de la victoire)
    for (n, name) in HATS.iter().enumerate().filter(|h| h.0 as u8 + 1 != CROWN && garage.has_hat(h.0 as u8 + 1)) {
        let hat = n as u8 + 1;
        card(p, f, Some(&pics.hats[n]), name, GarageAction::Hat(hat), look.hat == hat, size);
    }
}

fn emote_cards(p: &mut ChildBuilder, f: &HudFonts, pics: &PaintImages, garage: &Garage, edit: &GarageEdit, size: (f32, f32)) {
    for (n, e) in EMOTES.iter().enumerate().filter(|e| garage.has_emote(e.0 as u8 + 1)) {
        let k = n as u8 + 1;
        card(p, f, Some(&pics.emotes[n]), e.name, GarageAction::Emote(k), edit.emote == k, size);
    }
}

fn room_cards(p: &mut ChildBuilder, f: &HudFonts, pics: &PaintImages, garage: &Garage, size: (f32, f32)) {
    for (n, r) in ROOMS.iter().enumerate().filter(|r| garage.has_room(r.0 as u8)) {
        card(p, f, Some(&pics.rooms[n]), r.name, GarageAction::Room(n as u8), garage.room() as usize == n, size);
    }
}

/// Le garage choisi en une phrase, et s'il en reste à gagner
fn room_about(p: &mut ChildBuilder, f: &HudFonts, garage: &Garage, width: f32) {
    small(p, f, ROOMS[garage.room() as usize].about, 14.0, width);
    if (0..ROOMS.len() as u8).any(|n| !garage.has_room(n)) {
        small(p, f, "D'autres garages se gagnent en montant de niveau : voir la page Progression.", 13.0, width);
    }
}

/// Ce que fait l'emote regardée, et deux boutons : en course, à la victoire
fn emote_choice(p: &mut ChildBuilder, f: &HudFonts, garage: &Garage, edit: &GarageEdit, key: Option<String>, (width, height): (f32, f32)) {
    let k = edit.emote.clamp(1, EMOTES.len() as u8);
    let e = &EMOTES[k as usize - 1];
    p.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(8.0), width: Val::Px(width), margin: UiRect::top(Val::Px(6.0)), ..default() }).with_children(|c| {
        small(c, f, e.about, 14.0, width);
        let race = key.map_or("En course".to_string(), |key| format!("En course ({key})"));
        for (action, name, on) in [(GarageAction::EmoteRace, race.as_str(), garage.race_emote() == k), (GarageAction::EmoteCheer, "Quand je gagne", garage.cheer() == k)] {
            button(c, action, width, height, on, JustifyContent::SpaceBetween, |b| {
                label(b, f, name, 16.0, if on { GOLD } else { Color::WHITE });
                label(b, f, if on { "choisie" } else { "choisir" }, 14.0, if on { GOLD } else { Color::srgba(1.0, 1.0, 1.0, 0.65) });
            });
        }
    });
}

/// Un bouton de « Personnaliser » : ce que c'est, son image, et ce qu'on a choisi
fn custom(p: &mut ChildBuilder, f: &HudFonts, action: GarageAction, open: bool, (title, name): (&str, &str), image: Option<&Handle<Image>>) {
    button(p, action, 106.0, 55.0, open, JustifyContent::Center, |b| {
        b.spawn(Node { width: Val::Px(92.0), flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), ..default() }).with_children(|c| {
            c.spawn(Node { height: Val::Px(32.0), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|r| {
                label(r, f, title, 13.5, if open { GOLD } else { Color::WHITE });
                if let Some(image) = image {
                    r.spawn((ImageNode::new(image.clone()), Node { width: Val::Px(32.0), height: Val::Px(32.0), flex_shrink: 0.0, ..default() }));
                }
            });
            // (une ligne : un nom trop long est coupé)
            c.spawn(Node { width: Val::Px(92.0), height: Val::Px(15.0), overflow: Overflow::clip(), ..default() }).with_children(|n| label(n, f, name, 11.0, Color::srgba(1.0, 1.0, 1.0, 0.75)));
        });
    });
}

/// « Retour au lobby », avec sa touche au clavier
fn back_button(p: &mut ChildBuilder, f: &HudFonts, width: f32, height: f32, key: bool) {
    button(p, GarageAction::Leave, width, height, false, JustifyContent::Center, |b| {
        label(b, f, "Retour au lobby", 21.0, BACK_TEXT);
        if key {
            let cap = Node { width: Val::Px(22.0), height: Val::Px(24.0), margin: UiRect::left(Val::Px(6.0)), justify_content: JustifyContent::Center, align_items: AlignItems::Center, border: UiRect::all(Val::Px(1.5)), ..default() };
            b.spawn((cap, BorderColor(BACK_TEXT), BorderRadius::all(Val::Px(4.0)))).with_children(|c| label(c, f, "G", 14.0, BACK_TEXT));
        }
    });
}

fn ladder_name(edit: &GarageEdit) -> &'static str {
    if edit.ladder { "Ranger l'échelle" } else { "Sortir l'échelle" }
}

/// Annuler (ou rétablir) : pâle quand il n'y a rien à faire
fn step_button(p: &mut ChildBuilder, edit: &GarageEdit, pics: &PaintImages, redo: bool, (width, height): (f32, f32)) {
    let (action, image, any) = if redo { (GarageAction::Redo, &pics.redo, !edit.future.is_empty()) } else { (GarageAction::Undo, &pics.undo, !edit.past.is_empty()) };
    button(p, action, width, height, false, JustifyContent::Center, |b| {
        let faint = Color::WHITE.with_alpha(if any { 1.0 } else { 0.25 });
        b.spawn((ImageNode::new(image.clone()).with_color(faint), Node { width: Val::Px(30.0), height: Val::Px(30.0), flex_shrink: 0.0, ..default() }));
    });
}

/// Le pistolet, avec la couleur en main, et la pipette
fn tool_buttons(p: &mut ChildBuilder, f: &HudFonts, edit: &GarageEdit, pics: &PaintImages, height: f32) {
    let icon = |b: &mut ChildBuilder, image: &Handle<Image>| {
        b.spawn((ImageNode::new(image.clone()), Node { width: Val::Px(36.0), height: Val::Px(36.0), flex_shrink: 0.0, ..default() }));
    };
    button(p, GarageAction::Tool(Tool::Gun), 88.0, height, edit.tool == Tool::Gun, JustifyContent::Center, |b| {
        icon(b, &pics.gun);
        match garage_color(edit.tint) {
            Some((_, c)) => {
                b.spawn((Node { width: Val::Px(26.0), height: Val::Px(26.0), border: UiRect::all(Val::Px(1.0)), ..default() }, BackgroundColor(c), BorderColor(Color::WHITE), BorderRadius::all(Val::Px(13.0)), TintShown));
            }
            None => label(b, f, "×", 24.0, Color::WHITE),
        }
    });
    button(p, GarageAction::Tool(Tool::Dropper), 52.0, height, edit.tool == Tool::Dropper, JustifyContent::Center, |b| icon(b, &pics.dropper));
}

/// L'arc-en-ciel du bouton qui ouvre le nuancier
fn rainbow(p: &mut ChildBuilder, pics: &PaintImages, width: f32, height: f32) {
    p.spawn((ImageNode::new(pics.hue.clone()), Node { width: Val::Px(width), height: Val::Px(height), flex_shrink: 0.0, ..default() }, BorderRadius::all(Val::Px(5.0))));
}

fn row(p: &mut ChildBuilder, build: impl FnOnce(&mut ChildBuilder)) {
    p.spawn(Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: Val::Px(6.0), ..default() }).with_children(build);
}

fn label(p: &mut ChildBuilder, f: &HudFonts, text: &str, size: f32, color: Color) {
    p.spawn((Text::new(text), TextFont { font: f.bold.clone(), font_size: size, ..default() }, TextColor(color), TextLayout::new_with_no_wrap()));
}

/// Petit texte qui passe à la ligne
fn small(p: &mut ChildBuilder, f: &HudFonts, text: &str, size: f32, width: f32) {
    p.spawn((
        Text::new(text),
        TextFont { font: f.regular.clone(), font_size: size, ..default() },
        TextColor(Color::WHITE),
        Node { width: Val::Px(width), ..default() },
    ));
}

/// Pastille de couleur (sans couleur : un simple cadre)
fn swatch(p: &mut ChildBuilder, color: Option<Color>, width: f32, height: f32) {
    p.spawn((
        Node { width: Val::Px(width), height: Val::Px(height), flex_shrink: 0.0, border: UiRect::all(Val::Px(1.0)), ..default() },
        BackgroundColor(color.unwrap_or(Color::NONE)),
        BorderColor(Color::srgba(1.0, 1.0, 1.0, if color.is_some() { 0.6 } else { 0.35 })),
        BorderRadius::all(Val::Px(5.0)),
    ));
}

fn button(p: &mut ChildBuilder, action: GarageAction, width: f32, height: f32, chosen: bool, justify: JustifyContent, build: impl FnOnce(&mut ChildBuilder)) {
    p.spawn((
        Button,
        Node {
            width: Val::Px(width),
            height: Val::Px(height),
            justify_content: justify,
            align_items: AlignItems::Center,
            column_gap: Val::Px(6.0),
            padding: UiRect::horizontal(Val::Px(8.0)),
            border: UiRect::all(Val::Px(2.0)),
            ..default()
        },
        BorderColor(if chosen { GOLD } else { Color::srgba(1.0, 1.0, 1.0, 0.3) }),
        BorderRadius::all(Val::Px(8.0)),
        BackgroundColor(resting(action)),
        action,
    ))
    .with_children(build);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_are_undone_and_redone_in_order() {
        let mut e = GarageEdit { known: (1, CarLook::default()), ..default() };
        assert!(!e.note_change() && !e.step_back(false) && !e.step_back(true));
        e.look.paint_target(0, 3);
        assert!(e.note_change());
        e.look.hat = 2;
        assert!(e.note_change() && !e.note_change());
        e.model = 4;
        assert!(e.note_change());
        assert!(e.step_back(false) && e.model == 1 && e.look.hat == 2);
        assert!(e.step_back(false) && e.look.hat == 0 && e.look.body == 3);
        assert!(e.step_back(true) && e.look.hat == 2);
        // un nouveau changement : ce qui était annulé est oublié, le reste s'annule encore
        e.look.rim = 1;
        assert!(e.note_change() && !e.step_back(true));
        assert!(e.step_back(false) && e.step_back(false) && e.step_back(false) && !e.step_back(false));
        assert_eq!((e.model, e.look), (1, CarLook::default()));
        // (rien de neuf : revenir en arrière n'est pas un changement)
        assert!(!e.note_change() && e.future.len() == 3);
    }
}
