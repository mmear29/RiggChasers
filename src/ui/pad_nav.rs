//! Menus à la manette : la croix (ou le stick gauche) déplace un cadre d'un
//! bouton à l'autre, le bouton du bas valide. Marche pour tous les boutons
//! des menus, sans rien changer à leur code : valider « appuie » sur le bouton
//! comme le ferait un clic de souris.

use crate::*;

#[derive(Resource, Default)]
pub(crate) struct PadFocus {
    pub(crate) entity: Option<Entity>,
    /// Où était le bouton choisi (pour retrouver le plus proche quand l'écran
    /// est reconstruit, par exemple après un changement d'onglet)
    last_pos: Option<Vec2>,
    /// Bouton « appuyé » à l'image d'avant (à relâcher)
    pressed: Option<Entity>,
}

/// Écrans faits de boutons (les autres : la partie, l'éditeur, « Rejoindre » ;
/// l'accueil a sa propre navigation, mais ses pages de choix sont des boutons)
fn menu_screen(s: AppState) -> bool {
    !matches!(s, AppState::Playing | AppState::Editor | AppState::Join | AppState::LocalLobby)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn pad_menu_navigation(
    actions: Res<Actions>,
    controls: Res<Controls>,
    rebinding: Res<Rebinding>,
    screen: Res<State<AppState>>,
    mut focus: ResMut<PadFocus>,
    mut buttons: Query<(Entity, &GlobalTransform, &ComputedNode, &InheritedVisibility, &mut Interaction), With<Button>>,
) {
    // l'appui de l'image d'avant est relâché
    if let Some(e) = focus.pressed.take() {
        if let Ok((.., mut i)) = buttons.get_mut(e) {
            if *i == Interaction::Pressed {
                *i = Interaction::None;
            }
        }
    }
    // (téléphone : on touche les boutons, pas de cadre à promener)
    if touch_on() || controls.device != InputDevice::Gamepad || !menu_screen(*screen.get()) || rebinding.busy() {
        return;
    }
    let list: Vec<(Entity, Vec2)> = buttons
        .iter()
        .filter(|(_, _, node, vis, _)| vis.get() && node.size().x > 0.0)
        .map(|(e, t, _, _, _)| (e, t.translation().truncate()))
        .collect();
    if list.is_empty() {
        focus.entity = None;
        return;
    }
    // bouton disparu (écran reconstruit) : le premier en haut à gauche
    let current = focus.entity.and_then(|e| list.iter().find(|(x, _)| *x == e).copied());
    let current = match current {
        Some(c) => c,
        None => {
            let first = match focus.last_pos {
                Some(p) => *list.iter().min_by(|a, b| a.1.distance(p).partial_cmp(&b.1.distance(p)).unwrap()).unwrap(),
                None => *list.iter().min_by(|a, b| (a.1.y, a.1.x).partial_cmp(&(b.1.y, b.1.x)).unwrap()).unwrap(),
            };
            focus.entity = Some(first.0);
            first
        }
    };
    focus.last_pos = Some(current.1);
    let dir = actions.pad_nav;
    if dir != IVec2::ZERO {
        // (à l'écran, y va vers le bas)
        let want = Vec2::new(dir.x as f32, -dir.y as f32);
        let best = list
            .iter()
            .filter(|(e, _)| *e != current.0)
            .filter_map(|(e, p)| {
                let d = *p - current.1;
                let along = d.dot(want);
                if along <= 1.0 {
                    return None;
                }
                let across = (d - want * along).length();
                // devant, et le moins de côté possible
                Some((*e, *p, along + across * 2.5))
            })
            .min_by(|a, b| a.2.partial_cmp(&b.2).unwrap());
        if let Some((e, p, _)) = best {
            focus.entity = Some(e);
            // (retenu tout de suite : l'écran peut être refait avant la suite)
            focus.last_pos = Some(p);
        }
    }
    if actions.pad_confirm {
        if let Some(e) = focus.entity {
            if let Ok((.., mut i)) = buttons.get_mut(e) {
                *i = Interaction::Pressed;
                focus.pressed = Some(e);
            }
        }
    }
}

/// Cadre autour du bouton choisi à la manette (dessiné après les effets de
/// survol des menus)
pub(crate) fn pad_focus_highlight(
    controls: Res<Controls>,
    focus: Res<PadFocus>,
    mut last: Local<Option<Entity>>,
    mut buttons: Query<(&Interaction, &mut BackgroundColor, &mut BorderColor), With<Button>>,
) {
    let now = if controls.device == InputDevice::Gamepad && !touch_on() { focus.entity } else { None };
    if *last != now {
        if let Some(old) = *last {
            if let Ok((i, mut bg, mut border)) = buttons.get_mut(old) {
                if *i == Interaction::None {
                    bg.0 = MENU_BUTTON_BG;
                    border.0 = Color::srgba(1.0, 1.0, 1.0, 0.3);
                }
            }
        }
        *last = now;
    }
    if let Some(e) = now {
        if let Ok((_, mut bg, mut border)) = buttons.get_mut(e) {
            if bg.0 != MENU_BUTTON_HOVER {
                bg.0 = MENU_BUTTON_HOVER;
            }
            if border.0 != Color::srgb(1.0, 0.85, 0.3) {
                border.0 = Color::srgb(1.0, 0.85, 0.3);
            }
        }
    }
}
