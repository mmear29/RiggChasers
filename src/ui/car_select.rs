//! Choix de la voiture (icônes cliquables).

use crate::*;

// ───────────────────────── Menu de choix de la voiture ─────────────────────────

#[derive(Component)]
pub(crate) struct CarMenu;

#[derive(Component)]
pub(crate) struct CarButton(pub(crate) u8);

pub(crate) fn spawn_car_menu(commands: &mut Commands, asset_server: &AssetServer, fonts: &HudFonts, setup: &MatchSetup, online: bool) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(28.0),
                // (place en haut pour le choix du circuit, du mode et du pseudo)
                padding: UiRect::top(Val::Px(120.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.04, 0.08, 0.88)),
            GlobalZIndex(10),
            CarMenu,
            ScreenUi,
        ))
        .with_children(|root| {
            root.spawn((
                Text::new("Choisis ta voiture"),
                TextFont { font: fonts.bold.clone(), font_size: 44.0, ..default() },
                TextColor(Color::WHITE),
            ));
            // une carte par voiture du registre de contenu (plus petites s'il y en a beaucoup)
            let all = cars();
            let big = all.len() <= 5;
            let (card_w, icon) = if big { (210.0, 180.0) } else { (150.0, 120.0) };
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                flex_wrap: FlexWrap::Wrap,
                justify_content: JustifyContent::Center,
                column_gap: Val::Px(if big { 22.0 } else { 14.0 }),
                row_gap: Val::Px(14.0),
                max_width: Val::Px(1200.0),
                ..default()
            })
            .with_children(|row| {
                for (m, def) in all.iter().enumerate() {
                    row.spawn((
                        Button,
                        Node {
                            width: Val::Px(card_w),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            padding: UiRect::all(Val::Px(10.0)),
                            border: UiRect::all(Val::Px(3.0)),
                            ..default()
                        },
                        BorderColor(Color::srgba(1.0, 1.0, 1.0, 0.3)),
                        BorderRadius::all(Val::Px(14.0)),
                        BackgroundColor(MENU_BUTTON_BG),
                        CarButton(m as u8),
                    ))
                    .with_children(|b| {
                        if def.icon.is_empty() {
                            // (pas d'icône : un aplat de la couleur de la voiture)
                            let c = def.paint;
                            b.spawn((
                                Node { width: Val::Px(icon), height: Val::Px(icon), ..default() },
                                BackgroundColor(Color::from(LinearRgba::rgb(c[0], c[1], c[2]))),
                                BorderRadius::all(Val::Px(10.0)),
                            ));
                        } else {
                            b.spawn((
                                ImageNode::new(asset_server.load(def.icon.clone())),
                                Node { width: Val::Px(icon), height: Val::Px(icon), ..default() },
                            ));
                        }
                        b.spawn((
                            Text::new(def.name.clone()),
                            TextFont { font: fonts.bold.clone(), font_size: if big { 26.0 } else { 20.0 }, ..default() },
                            TextColor(Color::WHITE),
                        ));
                    });
                }
            });
            // Solo : affronter un PNJ, qui part à côté de nous sur la ligne
            if !online {
                root.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(16.0), ..default() }).with_children(|row| {
                    let mark = if setup.npc { "☑" } else { "☐" };
                    menu_button(row, fonts, &format!("{mark}  Affronter un PNJ"), MenuAction::ToggleNpc);
                    if setup.npc {
                        let level = match setup.difficulty {
                            Difficulty::Easy => "facile",
                            Difficulty::Average => "moyen",
                            Difficulty::Hard => "expert",
                        };
                        menu_button(row, fonts, &format!("Niveau : {level}"), MenuAction::CycleDifficulty);
                    }
                });
            }
            root.spawn((
                Text::new("Clique sur une voiture pour lancer la partie"),
                TextFont { font: fonts.regular.clone(), font_size: 20.0, ..default() },
                TextColor(Color::srgba(1.0, 1.0, 1.0, 0.7)),
            ));
            menu_button(root, fonts, "Retour", MenuAction::BackToModes);
        });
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
    mut local: Query<(Entity, &mut DrivenCar, &mut CarModel, &mut CarDamage), With<LocalCar>>,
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
                setup.start_match(); // les PNJ éventuels prennent place sur la grille
                // Le menu disparaît avec le changement d'écran ; la partie démarre
                next_screen.set(AppState::Playing);
                if let Ok((entity, mut car, mut car_model, mut damage)) = local.get_single_mut() {
                    // voiture neuve (son apparence est reconstruite juste après)
                    *damage = CarDamage::default();
                    car.placed_as = None; // partie neuve : retour sur la grille, 3 vies
                    car.out = false;
                    car_model.0 = button.0;
                    let color = color_for(net.my_index.unwrap_or(0));
                    let mut body = Handle::default();
                    commands.entity(entity).despawn_descendants().with_children(|p| {
                        body = car_visuals(p, &mut meshes, &mut materials, &models, button.0, color, true);
                    });
                    car.body = body;
                }
            }
        }
    }
}
