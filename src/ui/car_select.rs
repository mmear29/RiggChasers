//! Choix de la voiture (icônes cliquables).

use super::picker::{Choices, Pick};
use crate::*;

// ───────────────────────── Menu de choix de la voiture ─────────────────────────

#[derive(Component)]
pub(crate) struct CarMenu;

#[derive(Component)]
pub(crate) struct CarButton(pub(crate) u8, pub(crate) CarLook);

/// Écran « Nouvelle partie » : la partie (circuit, mode, manches, PNJ, pseudo),
/// puis la voiture, qui lance la course
pub(crate) fn spawn_car_menu(commands: &mut Commands, asset_server: &AssetServer, fonts: &HudFonts, choices: &Choices, pseudo: &str, mine: &[(u8, CarLook, Handle<Image>)]) {
    let tall = touch_portrait();
    let (setup, sel) = (choices.setup, choices.sel);
    menu_root(commands).insert(CarMenu).with_children(|root| {
        menu_title(root, fonts, "Nouvelle partie", 42.0);
        menu_columns(root, |row| {
            menu_column(row, fonts, "La partie", |c| {
                let circuit = sel.list.iter().find(|(id, _)| *id == sel.id).map_or("?", |(_, n)| n);
                menu_setting(c, fonts, "Circuit", circuit, MenuAction::OpenPick(Pick::Circuit));
                if let Some(m) = mode_to_play(&sel.mode) {
                    menu_setting(c, fonts, "Mode", &m.name, MenuAction::OpenPick(Pick::Mode));
                    menu_note(c, fonts, &m.description);
                    menu_setting(c, fonts, "Manches", &rounds_label(m.rules.rounds), MenuAction::OpenPick(Pick::Rounds));
                    if m.rules.win.optional_teams() {
                        menu_setting(c, fonts, "Équipes", if m.rules.by_team { "oui" } else { "chacun pour soi" }, MenuAction::ToggleTeams);
                    }
                }
                let bots = if setup.npc { setup.bots.to_string() } else { "aucun".into() };
                menu_setting(c, fonts, "PNJ", &bots, MenuAction::OpenPick(Pick::Bots));
                if setup.npc {
                    let level = match setup.difficulty {
                        Difficulty::Easy => "facile",
                        Difficulty::Average => "moyen",
                        Difficulty::Hard => "expert",
                    };
                    menu_setting(c, fonts, "Niveau des PNJ", level, MenuAction::CycleDifficulty);
                }
                menu_setting(c, fonts, "Pseudo", pseudo, MenuAction::OpenPick(Pick::Name));
            });
            menu_column(row, fonts, if tall { "Touche une voiture pour partir !" } else { "Clique sur une voiture pour partir !" }, |c| {
                let cards = |c: &mut ChildBuilder, build: &mut dyn FnMut(&mut ChildBuilder)| {
                    c.spawn(Node {
                        flex_wrap: FlexWrap::Wrap,
                        justify_content: JustifyContent::Center,
                        column_gap: Val::Px(10.0),
                        row_gap: Val::Px(10.0),
                        width: Val::Px(if tall { 456.0 } else { 800.0 }),
                        ..default()
                    })
                    .with_children(|row| build(row));
                };
                let (wide, icon) = if tall { (145.0, 112.0) } else { (125.0, 104.0) };
                cards(c, &mut |row| {
                    for (m, def) in cars().iter().enumerate() {
                        car_card(row, CarButton(m as u8, CarLook::default()), wide, |b| {
                            let size = Node { width: Val::Px(icon), height: Val::Px(icon), ..default() };
                            if def.icon.is_empty() {
                                // (pas d'icône : un aplat de la couleur de la voiture)
                                let c = def.paint;
                                b.spawn((size, BackgroundColor(Color::from(LinearRgba::rgb(c[0], c[1], c[2]))), BorderRadius::all(Val::Px(10.0))));
                            } else {
                                b.spawn((ImageNode::new(asset_server.load(def.icon.clone())), size));
                            }
                            b.spawn((Text::new(def.name.clone()), TextFont { font: fonts.bold.clone(), font_size: 20.0, ..default() }, TextColor(Color::WHITE), TextLayout::new_with_justify(JustifyText::Center)));
                        });
                    }
                });
                // celles du garage
                if !mine.is_empty() {
                    menu_note(c, fonts, "Mes voitures (Garage)");
                    cards(c, &mut |row| {
                        for (m, look, photo) in mine {
                            car_card(row, CarButton(*m, *look), wide, |b| {
                                b.spawn((ImageNode::new(photo.clone()), Node { width: Val::Px(107.0), height: Val::Px(73.0), ..default() }));
                                b.spawn((
                                    Text::new(look_name(*m, look)),
                                    TextFont { font: fonts.regular.clone(), font_size: 14.0, ..default() },
                                    TextColor(Color::WHITE),
                                    TextLayout::new_with_justify(JustifyText::Center),
                                ));
                            });
                        }
                    });
                }
            });
        });
        menu_button(root, fonts, "Retour", MenuAction::BackToModes);
    });
}

fn car_card(p: &mut ChildBuilder, car: CarButton, width: f32, build: impl FnOnce(&mut ChildBuilder)) {
    p.spawn((
        Button,
        Node {
            width: Val::Px(width),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            padding: UiRect::all(Val::Px(6.0)),
            border: UiRect::all(Val::Px(3.0)),
            ..default()
        },
        BorderColor(Color::srgba(1.0, 1.0, 1.0, 0.3)),
        BorderRadius::all(Val::Px(14.0)),
        BackgroundColor(MENU_BUTTON_BG),
        car,
    ))
    .with_children(build);
}

/// Survol / clic sur les icônes du menu. Au clic : on retire le menu et on
/// remplace l'apparence de notre voiture par le modèle choisi.
pub(crate) fn car_menu_buttons(
    mut commands: Commands,
    ui: Res<UiSounds>,
    mut choice: ResMut<CarChoice>,
    mut setup: ResMut<MatchSetup>,
    screen: Res<State<AppState>>,
    mut next_screen: ResMut<NextState<AppState>>,
    settings: Res<Settings>,
    models: Res<CarModels>,
    net: Res<Net>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut buttons: Query<(&Interaction, &CarButton, &mut BackgroundColor, &mut BorderColor), Changed<Interaction>>,
    mut local: Query<(Entity, &mut DrivenCar, &mut CarModel, &mut CarDamage, &mut PlayerProfile), With<LocalCar>>,
    (selected, mut active, mut mode): (Res<crate::editor::SelectedCircuit>, ResMut<ActiveCircuit>, ResMut<ActiveModeId>),
) {
    for (interaction, button, mut bg, mut border) in &mut buttons {
        match *interaction {
            Interaction::Hovered => {
                bg.0 = MENU_BUTTON_HOVER;
                border.0 = Color::WHITE;
                play_ui(&mut commands, &settings, &ui.hover, 0.35);
            }
            Interaction::None => {
                bg.0 = MENU_BUTTON_BG;
                border.0 = Color::srgba(1.0, 1.0, 1.0, 0.3);
            }
            Interaction::Pressed => {
                if *screen.get() != AppState::CarSelect {
                    continue;
                }
                play_ui(&mut commands, &settings, &ui.click, 0.6);
                choice.0 = Some(button.0);
                // le circuit choisi dans la liste (le monde est reconstruit s'il change)
                match load_circuit(&selected.id) {
                    Ok(data) => active.set(&selected.id, data),
                    Err(e) => warn!("Circuit {} : {e} (on garde le circuit actuel)", selected.id),
                }
                // et le mode choisi (avant que les vies soient distribuées)
                mode.set(&selected.mode);
                set_testing(false);
                setup.start_match(); // les PNJ éventuels prennent place sur la grille
                // Le menu disparaît avec le changement d'écran ; la partie démarre
                next_screen.set(AppState::Playing);
                if let Ok((entity, mut car, mut car_model, mut damage, mut profile)) = local.get_single_mut() {
                    prepare_local_car(&mut commands, entity, (&mut car, &mut car_model, &mut damage, &mut profile), &models, &mut meshes, &mut materials, button.0, button.1, net.my_index.unwrap_or(0));
                }
            }
        }
    }
}

/// Voiture locale prête pour une nouvelle partie : profil Joueur, voiture
/// neuve de ce modèle, retour sur la grille (solo, ou départ en réseau)
#[allow(clippy::too_many_arguments)]
pub(crate) fn prepare_local_car(
    commands: &mut Commands,
    entity: Entity,
    (car, car_model, damage, profile): (&mut DrivenCar, &mut CarModel, &mut CarDamage, &mut PlayerProfile),
    models: &CarModels,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    model: u8,
    look: CarLook,
    slot: u8,
) {
    // partie normale : profil Joueur
    profile.0 = ProfileKind::Joueur;
    // voiture neuve (son apparence est reconstruite juste après)
    *damage = CarDamage::default();
    car.placed_as = None; // partie neuve : retour sur la grille, 3 vies
    car.out = false;
    car_model.0 = model;
    let mut body = Handle::default();
    commands.entity(entity).insert(look).despawn_descendants().with_children(|p| {
        body = car_visuals(p, meshes, materials, models, model, (look, slot));
    });
    car.body = body;
}
