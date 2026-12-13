//! Choix de la voiture (icônes cliquables).

use crate::*;

// ───────────────────────── Menu de choix de la voiture ─────────────────────────

#[derive(Component)]
pub(crate) struct CarMenu;

#[derive(Component)]
pub(crate) struct CarButton(pub(crate) u8);

pub(crate) fn spawn_car_menu(commands: &mut Commands, asset_server: &AssetServer, fonts: &HudFonts) {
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
            root.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(22.0),
                ..default()
            })
            .with_children(|row| {
                for m in 0..CAR_MODEL_COUNT {
                    row.spawn((
                        Button,
                        Node {
                            width: Val::Px(210.0),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            padding: UiRect::all(Val::Px(10.0)),
                            border: UiRect::all(Val::Px(3.0)),
                            ..default()
                        },
                        BorderColor(Color::srgba(1.0, 1.0, 1.0, 0.3)),
                        BorderRadius::all(Val::Px(14.0)),
                        BackgroundColor(MENU_BUTTON_BG),
                        CarButton(m),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            ImageNode::new(asset_server.load(CAR_ICONS[m as usize])),
                            Node { width: Val::Px(180.0), height: Val::Px(180.0), ..default() },
                        ));
                        b.spawn((
                            Text::new(CAR_MODEL_NAMES[m as usize]),
                            TextFont { font: fonts.bold.clone(), font_size: 26.0, ..default() },
                            TextColor(Color::WHITE),
                        ));
                    });
                }
            });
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
    screen: Res<State<AppState>>,
    mut next_screen: ResMut<NextState<AppState>>,
    settings: Res<Settings>,
    models: Res<CarModels>,
    net: Res<Net>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut buttons: Query<(&Interaction, &CarButton, &mut BackgroundColor, &mut BorderColor), Changed<Interaction>>,
    mut local: Query<(Entity, &mut LocalCar, &mut CarModel)>,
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
                // Le menu disparaît avec le changement d'écran ; la partie démarre
                next_screen.set(AppState::Playing);
                if let Ok((entity, mut car, mut car_model)) = local.get_single_mut() {
                    car.placed_as = None; // partie neuve : retour sur la grille, 3 vies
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
