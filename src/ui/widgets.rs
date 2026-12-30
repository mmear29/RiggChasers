//! Éléments d'interface réutilisables (fond de menu, titre, bouton).

use super::scroll::Scroller;
use crate::*;

/// Largeur des boutons et des lignes de réglage des menus (téléphone debout :
/// presque toute la largeur)
pub(crate) fn menu_width() -> f32 {
    if touch_portrait() { 430.0 } else { 360.0 }
}

/// Fond d'un menu, et sa page au milieu : elle défile si elle est trop haute
pub(crate) fn menu_root<'a>(commands: &'a mut Commands) -> EntityCommands<'a> {
    menu_page(commands, "page")
}

/// Fond d'une page de menu
#[derive(Component)]
pub(crate) struct PageVeil;

pub(crate) fn veil() -> Color {
    Color::srgba(0.03, 0.04, 0.08, 0.82)
}

/// Plus foncé sur le bac à sable, très coloré, sinon on lit mal
pub(crate) fn darken_veil(mut pages: Query<&mut BackgroundColor, With<PageVeil>>) {
    let alpha = if in_sandbox() { 0.94 } else { 0.82 };
    for mut c in &mut pages {
        if c.0.alpha() != alpha {
            c.0.set_alpha(alpha);
        }
    }
}

/// `name` : voir `Scroller`
pub(crate) fn menu_page<'a>(commands: &'a mut Commands, name: &'static str) -> EntityCommands<'a> {
    let page = commands
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(if touch_portrait() { 14.0 } else { 8.0 }),
            // (au milieu, ou collée en haut quand elle dépasse)
            margin: UiRect::vertical(Val::Auto),
            flex_shrink: 0.0,
            max_width: Val::Percent(100.0),
            ..default()
        })
        .id();
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                // on laisse libre le haut de l'écran (barre de vie, vies)
                padding: UiRect { top: Val::Px(if touch_portrait() { 40.0 } else { 24.0 }), bottom: Val::Px(10.0), ..default() },
                overflow: Overflow::scroll_y(),
                ..default()
            },
            (BackgroundColor(veil()), PageVeil),
            GlobalZIndex(10),
            ScreenUi,
            Scroller(name),
            ScrollPosition::default(),
        ))
        .add_child(page);
    commands.entity(page)
}

/// Rangée de colonnes côte à côte (menus chargés comme les paramètres)
pub(crate) fn menu_columns(p: &mut ChildBuilder, build: impl FnOnce(&mut ChildBuilder)) {
    p.spawn(Node {
        // (téléphone debout : les colonnes passent l'une sous l'autre)
        flex_direction: if touch_portrait() { FlexDirection::Column } else { FlexDirection::Row },
        align_items: if touch_portrait() { AlignItems::Center } else { AlignItems::FlexStart },
        column_gap: Val::Px(28.0),
        flex_shrink: 0.0,
        justify_content: JustifyContent::Center,
        row_gap: Val::Px(16.0),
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
        TextLayout::new_with_justify(JustifyText::Center),
        Node { margin: UiRect::bottom(Val::Px(6.0)), ..default() },
    ));
}

/// Phrase sous toute la page (hors des colonnes) : sur une seule ligne
pub(crate) fn menu_line(p: &mut ChildBuilder, fonts: &HudFonts, text: &str) {
    note_of_width(p, fonts, text, if touch_portrait() { 440.0 } else { 1100.0 });
}

pub(crate) fn menu_note(p: &mut ChildBuilder, fonts: &HudFonts, text: &str) {
    note_of_width(p, fonts, text, menu_width() + 20.0);
}

fn note_of_width(p: &mut ChildBuilder, fonts: &HudFonts, text: &str, width: f32) {
    p.spawn((
        Text::new(text),
        TextFont { font: fonts.regular.clone(), font_size: 17.0, ..default() },
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.65)),
        TextLayout::new_with_justify(JustifyText::Center),
        // (les longues notes passent à la ligne au lieu de déborder des colonnes)
        // (téléphone debout : largeur fixe, sinon leur hauteur est mal comptée)
        Node { max_width: Val::Px(width), width: if touch_portrait() { Val::Px(width) } else { Val::Auto }, ..default() },
    ));
}

pub(crate) fn menu_button(p: &mut ChildBuilder, fonts: &HudFonts, label: &str, action: MenuAction) {
    // (un long texte s'écrit plus petit : il tient sur une ligne)
    let size = ((menu_width() - 32.0) / (0.7 * label.chars().count().max(1) as f32)).clamp(17.0, 26.0);
    p.spawn((
        Button,
        Node {
            width: Val::Px(menu_width()),
            padding: UiRect::axes(Val::Px(12.0), Val::Px(if touch_portrait() { 13.0 } else { 10.0 })),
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
            TextFont { font: fonts.bold.clone(), font_size: size, ..default() },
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
        width: Val::Px(menu_width()),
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
            width: Val::Px(if touch_portrait() { 68.0 } else { 44.0 }),
            height: Val::Px(if touch_portrait() { 54.0 } else { 40.0 }),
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
            height: Val::Px(if touch_portrait() { 46.0 } else { 28.0 }),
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
    p.spawn(Node { width: Val::Px(if touch_portrait() { 400.0 } else { 320.0 }), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() })
        .with_children(|row| {
            row.spawn((
                Text::new(label),
                TextFont { font: fonts.bold.clone(), font_size: 15.0, ..default() },
                TextColor(Color::WHITE),
                Node { width: Val::Px(150.0), ..default() },
            ));
            menu_chip(row, fonts, "-", if touch_portrait() { 60.0 } else { 40.0 }, false, minus);
            row.spawn((
                Text::new(value),
                TextFont { font: fonts.bold.clone(), font_size: 16.0, ..default() },
                TextColor(Color::WHITE),
                Node { width: Val::Px(70.0), justify_content: JustifyContent::Center, ..default() },
            ));
            menu_chip(row, fonts, "+", if touch_portrait() { 60.0 } else { 40.0 }, false, plus);
        });
}

/// Un réglage en un gros bouton : son nom à gauche, sa valeur à droite
pub(crate) fn menu_setting(p: &mut ChildBuilder, fonts: &HudFonts, name: &str, value: &str, action: MenuAction) {
    // (une valeur longue s'écrit plus petit : elle tient sur une ligne)
    let room = menu_width() - 60.0 - 11.0 * name.chars().count() as f32;
    let size = (room / (0.68 * value.chars().count().max(1) as f32)).clamp(13.0, 23.0);
    p.spawn((
        Button,
        Node {
            width: Val::Px(menu_width()),
            height: Val::Px(if touch_portrait() { 58.0 } else { 48.0 }),
            padding: UiRect::horizontal(Val::Px(16.0)),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: Val::Px(10.0),
            flex_shrink: 0.0,
            border: UiRect::all(Val::Px(2.0)),
            ..default()
        },
        BorderColor(Color::srgba(1.0, 1.0, 1.0, 0.3)),
        BorderRadius::all(Val::Px(12.0)),
        BackgroundColor(MENU_BUTTON_BG),
        action,
    ))
    .with_children(|b| {
        b.spawn((Text::new(name), TextFont { font: fonts.regular.clone(), font_size: 18.0, ..default() }, TextColor(Color::srgba(1.0, 1.0, 1.0, 0.7)), TextLayout::new_with_no_wrap()));
        b.spawn((Text::new(value), TextFont { font: fonts.bold.clone(), font_size: size, ..default() }, TextColor(Color::WHITE), TextLayout::new_with_no_wrap()));
    });
}

/// Une ligne d'une page de choix : gros bouton, avec une explication dessous
pub(crate) fn menu_line_button(p: &mut ChildBuilder, fonts: &HudFonts, name: &str, note: &str, chosen: bool, action: MenuAction) {
    let width = if touch_portrait() { 440.0 } else { 620.0 };
    p.spawn((
        Button,
        Node {
            width: Val::Px(width),
            min_height: Val::Px(60.0),
            padding: UiRect::axes(Val::Px(18.0), Val::Px(9.0)),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(3.0),
            flex_shrink: 0.0,
            border: UiRect::all(Val::Px(2.0)),
            ..default()
        },
        BorderColor(if chosen { Color::WHITE } else { Color::srgba(1.0, 1.0, 1.0, 0.3) }),
        BorderRadius::all(Val::Px(12.0)),
        BackgroundColor(if chosen { MENU_BUTTON_HOVER } else { MENU_BUTTON_BG }),
        action,
    ))
    .with_children(|b| {
        let text = if chosen { format!("▸ {name}") } else { name.to_string() };
        b.spawn((Text::new(text), TextFont { font: fonts.bold.clone(), font_size: 24.0, ..default() }, TextColor(Color::WHITE)));
        if !note.is_empty() {
            b.spawn((Text::new(note), TextFont { font: fonts.regular.clone(), font_size: 16.0, ..default() }, TextColor(Color::srgba(1.0, 1.0, 1.0, 0.7))));
        }
    });
}

/// Rangée d'onglets (l'onglet ouvert est marqué)
pub(crate) fn menu_tabs(p: &mut ChildBuilder, fonts: &HudFonts, tabs: &[(&str, MenuAction, bool)]) {
    p.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(10.0), row_gap: Val::Px(8.0), flex_wrap: FlexWrap::Wrap, justify_content: JustifyContent::Center, ..default() }).with_children(|row| {
        for (label, action, active) in tabs {
            row.spawn((
                Button,
                Node {
                    min_width: Val::Px(170.0),
                    padding: UiRect::axes(Val::Px(14.0), Val::Px(if touch_portrait() { 12.0 } else { 6.0 })),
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
