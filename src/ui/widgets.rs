//! Éléments d'interface réutilisables (fond de menu, titre, bouton).

use crate::*;

pub(crate) fn menu_root<'a>(commands: &'a mut Commands) -> EntityCommands<'a> {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: Val::Px(16.0),
            ..default()
        },
        BackgroundColor(Color::srgba(0.03, 0.04, 0.08, 0.82)),
        GlobalZIndex(10),
        ScreenUi,
    ))
}

pub(crate) fn menu_title(p: &mut ChildBuilder, fonts: &HudFonts, text: &str, size: f32) {
    p.spawn((
        Text::new(text),
        TextFont { font: fonts.bold.clone(), font_size: size, ..default() },
        TextColor(Color::WHITE),
        Node { margin: UiRect::bottom(Val::Px(14.0)), ..default() },
    ));
}

pub(crate) fn menu_note(p: &mut ChildBuilder, fonts: &HudFonts, text: &str) {
    p.spawn((
        Text::new(text),
        TextFont { font: fonts.regular.clone(), font_size: 17.0, ..default() },
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.65)),
    ));
}

pub(crate) fn menu_button(p: &mut ChildBuilder, fonts: &HudFonts, label: &str, action: MenuAction) {
    p.spawn((
        Button,
        Node {
            width: Val::Px(300.0),
            padding: UiRect::axes(Val::Px(18.0), Val::Px(12.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            column_gap: Val::Px(12.0),
            border: UiRect::all(Val::Px(2.0)),
            ..default()
        },
        BorderColor(Color::srgba(1.0, 1.0, 1.0, 0.3)),
        BorderRadius::all(Val::Px(12.0)),
        BackgroundColor(MENU_BUTTON_BG),
        action,
    ))
    .with_children(|b| {
        b.spawn((
            Text::new(label),
            TextFont { font: fonts.bold.clone(), font_size: 26.0, ..default() },
            TextColor(Color::WHITE),
        ));
    });
}
