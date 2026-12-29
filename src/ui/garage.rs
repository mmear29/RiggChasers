//! Écran « Garage » : la voiture tourne en 3D au milieu (world/booth.rs), les
//! réglages autour. À gauche, les six voitures enregistrées ; à droite, ce
//! qu'on peint ; en bas, le modèle, les dix couleurs et les chapeaux.
//! Glisser la souris (ou le stick droit) fait tourner la voiture.

use crate::*;
use bevy::input::mouse::{MouseMotion, MouseWheel};

/// Ce qu'on est en train de faire dans le garage
#[derive(Resource)]
pub(crate) struct GarageEdit {
    pub(crate) slot: usize,
    model: u8,
    look: CarLook,
    /// Ce que peint la palette : 0 toute la voiture, puis les pièces
    target: usize,
    /// Un clic de plus à confirmer (quitter sans enregistrer, supprimer...)
    confirm: Option<GarageAction>,
    note: String,
    /// Dernier geste sur la voiture (s) : elle reprend sa rotation après
    touched: f32,
    /// Téléphone debout : page ouverte (0 voitures, 1 couleurs, 2 chapeaux)
    page: u8,
    /// Échelle des pompiers sortie
    pub(crate) ladder: bool,
}

impl Default for GarageEdit {
    fn default() -> Self {
        GarageEdit { slot: 0, model: 1, look: CarLook::default(), target: 0, confirm: None, note: String::new(), touched: -10.0, page: 1, ladder: false }
    }
}

impl GarageEdit {
    pub(crate) fn open(&mut self, garage: &Garage, slot: usize) {
        self.slot = slot;
        // (place vide : on part de la voiture affichée, sans rien perdre)
        if let Some((car, model)) = garage.cars.get(slot).and_then(|c| c.as_ref()).and_then(|c| Some((c, c.model()?))) {
            self.model = model;
            self.look = car.look;
        }
    }

    fn unsaved(&self, garage: &Garage) -> bool {
        match garage.cars.get(self.slot).and_then(|c| c.as_ref()) {
            Some(c) => *c != SavedCar::new(self.model, self.look),
            None => self.look != CarLook::default(),
        }
    }
}

#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub(crate) enum GarageAction {
    Slot(u8),
    Model(i8),
    Target(u8),
    Color(u8),
    Glass,
    Hat(u8),
    /// Sortir ou ranger l'échelle (pompiers)
    Ladder,
    Save,
    Delete,
    Leave,
    /// Téléphone debout : changer de page
    Page(u8),
}

pub(crate) fn open_garage(mut edit: ResMut<GarageEdit>, garage: Res<Garage>, mut booths: ResMut<Booths>) {
    let slot = garage.cars.iter().position(|c| c.is_some()).unwrap_or(0);
    *edit = GarageEdit::default();
    edit.open(&garage, slot);
    booths.0 = vec![BoothView::default()];
}

pub(crate) fn close_garage(mut booths: ResMut<Booths>) {
    booths.0.clear();
}

/// Les clics (et la manette : voir pad_nav.rs)
#[allow(clippy::too_many_arguments)]
pub(crate) fn garage_actions(
    mut commands: Commands,
    (ui, settings): (Res<UiSounds>, Res<Settings>),
    (actions, keys): (Res<Actions>, Res<ButtonInput<KeyCode>>),
    mut garage: ResMut<Garage>,
    mut edit: ResMut<GarageEdit>,
    mut next: ResMut<NextState<AppState>>,
    mut buttons: Query<(&Interaction, &GarageAction, &mut BackgroundColor), Changed<Interaction>>,
) {
    let mut clicked = (actions.pad_back || keys.just_pressed(KeyCode::Escape)).then_some(GarageAction::Leave);
    for (interaction, action, mut bg) in &mut buttons {
        match interaction {
            Interaction::Hovered => {
                bg.0 = MENU_BUTTON_HOVER;
                play_ui(&mut commands, &settings, &ui.hover, 0.35);
            }
            Interaction::None => bg.0 = GARAGE_BUTTON,
            Interaction::Pressed => clicked = Some(*action),
        }
    }
    let Some(action) = clicked else { return };
    play_ui(&mut commands, &settings, &ui.click, 0.6);
    let confirmed = edit.confirm.take() == Some(action);
    let edit = &mut *edit;
    edit.note.clear();
    let unsaved = edit.unsaved(&garage);
    match action {
        GarageAction::Slot(n) => {
            let filled = garage.cars.get(n as usize).is_some_and(|c| c.is_some());
            // (vers une place vide, la voiture affichée reste : rien à perdre)
            if n as usize != edit.slot && filled && unsaved && !confirmed {
                edit.confirm = Some(action);
                edit.note = "Voiture non enregistrée : reclique pour l'abandonner".into();
            } else {
                edit.open(&garage, n as usize);
            }
        }
        GarageAction::Model(step) => {
            let n = car_count().max(1) as i32;
            edit.model = (edit.model as i32 + step as i32).rem_euclid(n) as u8;
        }
        GarageAction::Target(t) => edit.target = t as usize,
        GarageAction::Color(c) => {
            let target = edit.target;
            *edit.look.target(target) = c;
        }
        GarageAction::Glass => edit.look.solid_glass = !edit.look.solid_glass,
        GarageAction::Hat(h) => edit.look.hat = h,
        GarageAction::Ladder => edit.ladder = !edit.ladder,
        GarageAction::Page(k) => edit.page = k,
        GarageAction::Save => {
            let slot = edit.slot;
            garage.cars[slot] = Some(SavedCar::new(edit.model, edit.look));
            edit.note = match garage.save() {
                Ok(()) => format!("Enregistrée à la place {}", slot + 1),
                Err(e) => format!("Pas enregistrée : {e}"),
            };
        }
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
        GarageAction::Leave => {
            if unsaved && !confirmed {
                edit.confirm = Some(action);
                edit.note = "Voiture non enregistrée : recommence pour quitter".into();
            } else {
                next.set(AppState::MainMenu);
            }
        }
    }
}

/// Souris (glisser, molette) et stick droit : tourner la voiture, approcher
#[allow(clippy::too_many_arguments)]
pub(crate) fn garage_turn(
    time: Res<Time<Real>>,
    (mouse, touches): (Res<ButtonInput<MouseButton>>, Res<Touches>),
    mut motion: EventReader<MouseMotion>,
    mut wheel: EventReader<MouseWheel>,
    actions: Res<Actions>,
    buttons: Query<&Interaction, With<Button>>,
    mut edit: ResMut<GarageEdit>,
    mut booths: ResMut<Booths>,
    mut dragging: Local<bool>,
) {
    let mut delta: Vec2 = motion.read().map(|m| m.delta).sum();
    // (téléphone : le doigt fait comme la souris)
    let fingers = touches.iter().next().is_some();
    delta += touches.iter().next().map_or(Vec2::ZERO, |t| t.delta());
    let zoom: f32 = wheel.read().map(|w| w.y.clamp(-1.0, 1.0)).sum();
    if mouse.just_pressed(MouseButton::Left) || mouse.just_pressed(MouseButton::Right) || touches.any_just_pressed() {
        *dragging = buttons.iter().all(|i| *i == Interaction::None);
    }
    if !fingers && !mouse.pressed(MouseButton::Left) && !mouse.pressed(MouseButton::Right) {
        *dragging = false;
    }
    let (now, dt) = (time.elapsed_secs(), time.delta_secs().min(0.1));
    let Some(view) = booths.0.first_mut() else { return };
    if view.car != Some((edit.model, edit.look)) {
        view.car = Some((edit.model, edit.look));
    }
    // (elle se range quand on passe à une voiture qui n'en a pas)
    if car_def(edit.model).ladder.is_none() {
        view.ladder = 0.0;
        edit.bypass_change_detection().ladder = false;
    }
    let step = dt / LADDER_TIME.get().max(0.05);
    view.ladder += (edit.ladder as u8 as f32 - view.ladder).clamp(-step, step);
    let mut turn = actions.camera * dt * Vec2::new(3.0, -1.2);
    if *dragging {
        turn += delta * Vec2::new(0.009, 0.005);
    }
    if turn != Vec2::ZERO || zoom != 0.0 {
        edit.bypass_change_detection().touched = now;
    }
    view.yaw += turn.x;
    view.pitch = (view.pitch + turn.y).clamp(0.05, 1.0);
    view.distance = (view.distance - zoom * 0.5).clamp(5.0, 9.5);
    // (téléphone debout : la voiture est au-dessus des boutons)
    view.lift = if touch_portrait() { 0.25 } else { 0.06 };
    if now - edit.touched > 4.0 {
        view.yaw += GARAGE_TURN.get() * dt;
    }
}

const PANEL: Color = Color::srgba(0.03, 0.05, 0.10, 0.72);
/// Fond des boutons : assez sombre pour qu'on les lise devant l'anneau lumineux
const GARAGE_BUTTON: Color = Color::srgba(0.13, 0.15, 0.22, 0.8);
const GOLD: Color = Color::srgb(1.0, 0.85, 0.3);

/// Refait l'interface quand quelque chose change
#[allow(clippy::too_many_arguments)]
pub(crate) fn garage_ui(
    mut commands: Commands,
    fonts: Res<HudFonts>,
    garage: Res<Garage>,
    edit: Res<GarageEdit>,
    (controls, pad): (Res<Controls>, Res<ActivePad>),
    mut thumbs: ResMut<Thumbs>,
    mut images: ResMut<Assets<Image>>,
    old: Query<Entity, With<ScreenUi>>,
    screen: Res<State<AppState>>,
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
        tall_garage(&mut commands, f, &garage, &edit, &mut thumbs, &mut images);
        return;
    }
    let look = &edit.look;
    let column = |side: UiRect, width: f32| {
        (
            Node {
                position_type: PositionType::Absolute,
                top: side.top,
                left: side.left,
                right: side.right,
                bottom: side.bottom,
                width: Val::Px(width),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                padding: UiRect::all(Val::Px(10.0)),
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
            // ── À gauche : les six places ──
            root.spawn(column(UiRect { left: Val::Px(16.0), top: Val::Px(16.0), right: Val::Auto, bottom: Val::Auto }, 216.0)).with_children(|c| {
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
            // ── À droite : ce qu'on peint ──
            root.spawn(column(UiRect { right: Val::Px(16.0), top: Val::Px(16.0), left: Val::Auto, bottom: Val::Auto }, 236.0)).with_children(|c| {
                label(c, f, "Peindre", 20.0, Color::WHITE);
                let line = |c: &mut ChildBuilder, k: usize, name: &str, color: u8| {
                    button(c, GarageAction::Target(k as u8), 216.0, 36.0, edit.target == k, JustifyContent::SpaceBetween, |b| {
                        label(b, f, name, 15.0, Color::WHITE);
                        swatch(b, garage_color(color).map(|c| c.1), 34.0, 20.0);
                    });
                };
                line(c, 0, "Toute la voiture", look.body);
                for (k, (kind, name)) in PAINTED_PARTS.iter().enumerate() {
                    if car_def(edit.model).is_voxel() || !matches!(kind, PartKind::Capot | PartKind::PorteGauche | PartKind::PorteDroite) {
                        line(c, k + 1, name, look.parts[k]);
                    }
                }
                line(c, TYRE_TARGET, "Liseré des pneus", look.tyre);
                button(c, GarageAction::Glass, 216.0, 36.0, false, JustifyContent::Center, |b| {
                    label(b, f, if look.solid_glass { "Vitres : couleur pleine" } else { "Vitres : teintées" }, 16.0, Color::WHITE);
                });
            });
            // ── En bas : modèle, couleurs, chapeaux ──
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
                    button(r, GarageAction::Model(-1), 50.0, 38.0, false, JustifyContent::Center, |b| label(b, f, "◀", 20.0, Color::WHITE));
                    let faint = Color::srgba(1.0, 1.0, 1.0, 0.75);
                    let state = if !edit.note.is_empty() {
                        (edit.note.clone(), GOLD)
                    } else if edit.unsaved(&garage) {
                        (format!("Place {} · pas encore enregistrée", edit.slot + 1), faint)
                    } else {
                        (format!("Place {}", edit.slot + 1), faint)
                    };
                    let title = Node { width: Val::Px(430.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)), ..default() };
                    r.spawn((title, BackgroundColor(PANEL), BorderRadius::all(Val::Px(8.0)))).with_children(|b| {
                        label(b, f, &look_name(edit.model, look), 23.0, Color::WHITE);
                        label(b, f, &state.0, 14.0, state.1);
                    });
                    button(r, GarageAction::Model(1), 50.0, 38.0, false, JustifyContent::Center, |b| label(b, f, "▶", 20.0, Color::WHITE));
                });
                let now = *look.clone().target(edit.target);
                row(c, |r| {
                    let origin = origin_name(edit.target);
                    button(r, GarageAction::Color(0), 152.0, 42.0, now == 0, JustifyContent::Center, |b| label(b, f, origin, 15.0, Color::WHITE));
                    for n in 1..=COLOR_COUNT as u8 {
                        button(r, GarageAction::Color(n), 46.0, 42.0, now == n, JustifyContent::Center, |b| swatch(b, garage_color(n).map(|c| c.1), 32.0, 28.0));
                    }
                });
                row(c, |r| {
                    let mut hat = |n: usize, name: &str| {
                        button(r, GarageAction::Hat(n as u8), 22.0 + 9.0 * name.chars().count().max(6) as f32, 34.0, look.hat as usize == n, JustifyContent::Center, |b| label(b, f, name, 14.0, Color::WHITE));
                    };
                    hat(0, "Sans chapeau");
                    for (n, name) in HATS.iter().enumerate() {
                        hat(n + 1, name);
                    }
                });
                row(c, |r| {
                    button(r, GarageAction::Save, 190.0, 42.0, false, JustifyContent::Center, |b| label(b, f, "Enregistrer", 20.0, GOLD));
                    if car_def(edit.model).ladder.is_some() {
                        button(r, GarageAction::Ladder, 190.0, 42.0, edit.ladder, JustifyContent::Center, |b| label(b, f, ladder_name(&edit), 17.0, Color::WHITE));
                    }
                    button(r, GarageAction::Delete, 170.0, 42.0, false, JustifyContent::Center, |b| label(b, f, "Vider la place", 17.0, Color::WHITE));
                    button(r, GarageAction::Leave, 140.0, 42.0, false, JustifyContent::Center, |b| label(b, f, "Retour", 20.0, Color::WHITE));
                });
                let hint = if controls.device == InputDevice::Gamepad {
                    format!("Stick droit : tourner la voiture · {} : retour", pad.style.button(GamepadButton::East))
                } else {
                    "Glisser la souris : tourner la voiture · molette : s'approcher".to_string()
                };
                label(c, f, &hint, 14.0, Color::srgba(1.0, 1.0, 1.0, 0.7));
            });
        });
}

/// Téléphone debout : le nom en haut, la voiture dessous, et en bas trois pages
/// de gros boutons
fn tall_garage(commands: &mut Commands, f: &HudFonts, garage: &Garage, edit: &GarageEdit, thumbs: &mut Thumbs, images: &mut Assets<Image>) {
    const WIDE: f32 = 448.0;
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
            // ── En haut : le modèle ──
            row(root, |r| {
                button(r, GarageAction::Model(-1), 66.0, 66.0, false, mid, |b| label(b, f, "◀", 28.0, Color::WHITE));
                let state = if !edit.note.is_empty() {
                    (edit.note.clone(), GOLD)
                } else if edit.unsaved(garage) {
                    (format!("Place {} · pas encore enregistrée", edit.slot + 1), Color::WHITE)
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
            // ── En bas : la page ouverte, puis les boutons de toujours ──
            let panel = Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(12.0), padding: UiRect::all(Val::Px(10.0)), ..default() };
            root.spawn((panel, BackgroundColor(PANEL), BorderRadius::all(Val::Px(14.0)))).with_children(|c| {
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
                            let mut line = |k: usize, name: &str, color: u8| {
                                button(g, GarageAction::Target(k as u8), 220.0, 50.0, edit.target == k, JustifyContent::SpaceBetween, |b| {
                                    label(b, f, name, 15.0, Color::WHITE);
                                    swatch(b, garage_color(color).map(|c| c.1), 30.0, 26.0);
                                });
                            };
                            line(0, "Toute la voiture", look.body);
                            for (k, (kind, name)) in PAINTED_PARTS.iter().enumerate() {
                                if car_def(edit.model).is_voxel() || !matches!(kind, PartKind::Capot | PartKind::PorteGauche | PartKind::PorteDroite) {
                                    line(k + 1, name, look.parts[k]);
                                }
                            }
                            line(TYRE_TARGET, "Pneus", look.tyre);
                            button(g, GarageAction::Glass, 220.0, 50.0, false, mid, |b| label(b, f, if look.solid_glass { "Vitres pleines" } else { "Vitres teintées" }, 16.0, Color::WHITE));
                            if car_def(edit.model).ladder.is_some() {
                                button(g, GarageAction::Ladder, 220.0, 50.0, edit.ladder, mid, |b| label(b, f, ladder_name(edit), 16.0, Color::WHITE));
                            }
                        });
                        let now = *look.clone().target(edit.target);
                        grid(c, &mut |g| {
                            let origin = origin_name(edit.target);
                            button(g, GarageAction::Color(0), WIDE, 50.0, now == 0, mid, |b| label(b, f, origin, 18.0, Color::WHITE));
                            for n in 1..=COLOR_COUNT as u8 {
                                button(g, GarageAction::Color(n), 82.0, 58.0, now == n, mid, |b| swatch(b, garage_color(n).map(|c| c.1), 60.0, 40.0));
                            }
                        });
                    }
                    _ => grid(c, &mut |g| {
                        for (n, name) in std::iter::once("Sans chapeau").chain(HATS).enumerate() {
                            let on = look.hat as usize == n;
                            button(g, GarageAction::Hat(n as u8), 220.0, 58.0, on, mid, |b| label(b, f, name, 17.0, if on { GOLD } else { Color::WHITE }));
                        }
                    }),
                }
                // (sous la page : ils ne bougent pas quand elle change de hauteur)
                row(c, |r| {
                    for (k, name) in ["Voitures", "Couleurs", "Chapeaux"].iter().enumerate() {
                        button(r, GarageAction::Page(k as u8), 145.0, 54.0, edit.page == k as u8, mid, |b| label(b, f, name, 19.0, if edit.page == k as u8 { GOLD } else { Color::WHITE }));
                    }
                });
                row(c, |r| {
                    button(r, GarageAction::Save, 178.0, 60.0, false, mid, |b| label(b, f, "Enregistrer", 21.0, GOLD));
                    button(r, GarageAction::Delete, 128.0, 60.0, false, mid, |b| label(b, f, "Vider", 20.0, Color::WHITE));
                    button(r, GarageAction::Leave, 128.0, 60.0, false, mid, |b| label(b, f, "Retour", 20.0, Color::WHITE));
                });
            });
        });
}

fn ladder_name(edit: &GarageEdit) -> &'static str {
    if edit.ladder { "Ranger l'échelle" } else { "Sortir l'échelle" }
}

/// Sans couleur choisie, ce que devient ce qu'on peint
fn origin_name(target: usize) -> &'static str {
    match target {
        0 => "D'origine",
        TYRE_TARGET => "Sans liseré",
        _ => "Comme la voiture",
    }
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
        BackgroundColor(GARAGE_BUTTON),
        action,
    ))
    .with_children(build);
}
