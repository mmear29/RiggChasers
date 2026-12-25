//! Éléments d'interface réutilisables (fond de menu, titre, bouton).

use crate::*;

/// Largeur des boutons et des lignes de réglage des menus
const MENU_WIDTH: f32 = 340.0;

pub(crate) fn menu_root<'a>(commands: &'a mut Commands) -> EntityCommands<'a> {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: Val::Px(10.0),
            // on laisse libre le haut de l'écran (barre de vie, vies)
            padding: UiRect::top(Val::Px(56.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.03, 0.04, 0.08, 0.82)),
        GlobalZIndex(10),
        ScreenUi,
    ))
}

/// Rangée de colonnes côte à côte (menus chargés comme les paramètres)
pub(crate) fn menu_columns(p: &mut ChildBuilder, build: impl FnOnce(&mut ChildBuilder)) {
    p.spawn(Node {
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::FlexStart,
        column_gap: Val::Px(28.0),
        margin: UiRect::bottom(Val::Px(6.0)),
        ..default()
    })
    .with_children(build);
}

/// Une colonne de boutons, avec un petit intitulé en haut
pub(crate) fn menu_column(p: &mut ChildBuilder, fonts: &HudFonts, heading: &str, build: impl FnOnce(&mut ChildBuilder)) {
    p.spawn(Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: Val::Px(10.0),
        ..default()
    })
    .with_children(|c| {
        c.spawn((
            Text::new(heading),
            TextFont { font: fonts.bold.clone(), font_size: 20.0, ..default() },
            TextColor(Color::srgba(1.0, 1.0, 1.0, 0.8)),
        ));
        build(c);
    });
}

pub(crate) fn menu_title(p: &mut ChildBuilder, fonts: &HudFonts, text: &str, size: f32) {
    p.spawn((
        Text::new(text),
        TextFont { font: fonts.bold.clone(), font_size: size, ..default() },
        TextColor(Color::WHITE),
        Node { margin: UiRect::bottom(Val::Px(6.0)), ..default() },
    ));
}

/// Phrase sous toute la page (hors des colonnes) : sur une seule ligne
pub(crate) fn menu_line(p: &mut ChildBuilder, fonts: &HudFonts, text: &str) {
    note_of_width(p, fonts, text, 1100.0);
}

pub(crate) fn menu_note(p: &mut ChildBuilder, fonts: &HudFonts, text: &str) {
    note_of_width(p, fonts, text, MENU_WIDTH + 20.0);
}

fn note_of_width(p: &mut ChildBuilder, fonts: &HudFonts, text: &str, width: f32) {
    p.spawn((
        Text::new(text),
        TextFont { font: fonts.regular.clone(), font_size: 17.0, ..default() },
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.65)),
        TextLayout::new_with_justify(JustifyText::Center),
        // (les longues notes passent à la ligne au lieu de déborder des colonnes)
        Node { max_width: Val::Px(width), ..default() },
    ));
}

pub(crate) fn menu_button(p: &mut ChildBuilder, fonts: &HudFonts, label: &str, action: MenuAction) {
    p.spawn((
        Button,
        Node {
            width: Val::Px(MENU_WIDTH),
            padding: UiRect::axes(Val::Px(18.0), Val::Px(10.0)),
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

/// Ligne de réglage : libellé, bouton -, valeur en %, bouton +
pub(crate) fn menu_volume_row(
    p: &mut ChildBuilder,
    fonts: &HudFonts,
    label: &str,
    value: f32,
    minus: MenuAction,
    plus: MenuAction,
) {
    p.spawn(Node {
        width: Val::Px(MENU_WIDTH),
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        ..default()
    })
    .with_children(|row| {
        row.spawn((
            Text::new(label),
            TextFont { font: fonts.bold.clone(), font_size: 22.0, ..default() },
            TextColor(Color::WHITE),
            Node { width: Val::Px(110.0), ..default() },
        ));
        small_button(row, fonts, "-", minus);
        row.spawn((
            Text::new(format!("{:.0} %", value * 100.0)),
            TextFont { font: fonts.bold.clone(), font_size: 22.0, ..default() },
            TextColor(Color::WHITE),
            TextLayout::new_with_justify(JustifyText::Center),
            Node { width: Val::Px(70.0), justify_content: JustifyContent::Center, ..default() },
        ));
        small_button(row, fonts, "+", plus);
    });
}

fn small_button(p: &mut ChildBuilder, fonts: &HudFonts, label: &str, action: MenuAction) {
    p.spawn((
        Button,
        Node {
            width: Val::Px(44.0),
            height: Val::Px(40.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(2.0)),
            ..default()
        },
        BorderColor(Color::srgba(1.0, 1.0, 1.0, 0.3)),
        BorderRadius::all(Val::Px(10.0)),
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

/// Petit bouton de taille libre (cases des touches dans Paramètres > Contrôles)
pub(crate) fn menu_chip(p: &mut ChildBuilder, fonts: &HudFonts, label: &str, width: f32, active: bool, action: MenuAction) {
    p.spawn((
        Button,
        Node {
            width: Val::Px(width),
            height: Val::Px(28.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(if active { 2.0 } else { 1.0 })),
            ..default()
        },
        BorderColor(if active { Color::srgb(1.0, 0.85, 0.3) } else { Color::srgba(1.0, 1.0, 1.0, 0.3) }),
        BorderRadius::all(Val::Px(6.0)),
        BackgroundColor(if active { MENU_BUTTON_HOVER } else { MENU_BUTTON_BG }),
        action,
    ))
    .with_children(|b| {
        b.spawn((
            Text::new(label),
            TextFont { font: fonts.regular.clone(), font_size: 14.0, ..default() },
            TextColor(Color::WHITE),
        ));
    });
}

/// Colonne serrée (lignes de touches)
pub(crate) fn menu_column_tight(p: &mut ChildBuilder, fonts: &HudFonts, heading: &str, build: impl FnOnce(&mut ChildBuilder)) {
    p.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: Val::Px(5.0), ..default() }).with_children(|c| {
        c.spawn((
            Text::new(heading),
            TextFont { font: fonts.bold.clone(), font_size: 18.0, ..default() },
            TextColor(Color::srgba(1.0, 1.0, 1.0, 0.8)),
        ));
        build(c);
    });
}

/// Ligne « libellé : [case] [case] » (une action et ses deux entrées)
pub(crate) fn menu_bind_row(p: &mut ChildBuilder, fonts: &HudFonts, label: &str, chips: [(String, bool, MenuAction); 2]) {
    p.spawn(Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: Val::Px(6.0), ..default() }).with_children(|row| {
        row.spawn((
            Text::new(label),
            TextFont { font: fonts.bold.clone(), font_size: 15.0, ..default() },
            TextColor(Color::WHITE),
            Node { width: Val::Px(158.0), ..default() },
        ));
        for (text, active, action) in chips {
            menu_chip(row, fonts, &text, 104.0, active, action);
        }
    });
}

/// Ligne de réglage avec une valeur écrite : libellé, -, valeur, +
pub(crate) fn menu_value_row(p: &mut ChildBuilder, fonts: &HudFonts, label: &str, value: &str, minus: MenuAction, plus: MenuAction) {
    p.spawn(Node { width: Val::Px(320.0), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() })
        .with_children(|row| {
            row.spawn((
                Text::new(label),
                TextFont { font: fonts.bold.clone(), font_size: 15.0, ..default() },
                TextColor(Color::WHITE),
                Node { width: Val::Px(150.0), ..default() },
            ));
            menu_chip(row, fonts, "-", 40.0, false, minus);
            row.spawn((
                Text::new(value),
                TextFont { font: fonts.bold.clone(), font_size: 16.0, ..default() },
                TextColor(Color::WHITE),
                Node { width: Val::Px(70.0), justify_content: JustifyContent::Center, ..default() },
            ));
            menu_chip(row, fonts, "+", 40.0, false, plus);
        });
}

/// Choix d'une liste déroulante : plus petit qu'un bouton de menu
pub(crate) fn menu_option(p: &mut ChildBuilder, fonts: &HudFonts, label: &str, action: MenuAction) {
    p.spawn((
        Button,
        Node {
            width: Val::Px(MENU_WIDTH),
            height: Val::Px(34.0),
            justify_content: JustifyContent::FlexStart,
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(Val::Px(14.0)),
            margin: UiRect::vertical(Val::Px(1.0)),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BorderColor(Color::srgba(1.0, 1.0, 1.0, 0.3)),
        BorderRadius::all(Val::Px(6.0)),
        BackgroundColor(MENU_BUTTON_BG),
        action,
    ))
    .with_children(|b| {
        b.spawn((
            Text::new(label),
            TextFont { font: fonts.regular.clone(), font_size: 19.0, ..default() },
            TextColor(Color::WHITE),
        ));
    });
}

/// Rangée d'onglets (l'onglet ouvert est marqué)
pub(crate) fn menu_tabs(p: &mut ChildBuilder, fonts: &HudFonts, tabs: &[(&str, MenuAction, bool)]) {
    p.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(10.0), ..default() }).with_children(|row| {
        for (label, action, active) in tabs {
            row.spawn((
                Button,
                Node {
                    min_width: Val::Px(170.0),
                    padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
                    justify_content: JustifyContent::Center,
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BorderColor(if *active { Color::WHITE } else { Color::srgba(1.0, 1.0, 1.0, 0.3) }),
                BorderRadius::all(Val::Px(10.0)),
                BackgroundColor(if *active { MENU_BUTTON_HOVER } else { MENU_BUTTON_BG }),
                *action,
            ))
            .with_children(|b| {
                b.spawn((
                    Text::new(if *active { format!("▸ {label}") } else { label.to_string() }),
                    TextFont { font: fonts.bold.clone(), font_size: 22.0, ..default() },
                    TextColor(Color::WHITE),
                ));
            });
        }
    });
}
