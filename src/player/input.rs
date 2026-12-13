//! Clavier et souris du joueur local -> commandes de sa voiture.

use crate::*;

/// (KeyCode = position physique : WASD sur QWERTY = ZQSD sur AZERTY)
pub(crate) fn keyboard_controls(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel_events: EventReader<MouseWheel>,
    screen: Res<State<AppState>>,
    mut q: Query<&mut VehicleControls, With<LocalCar>>,
) {
    // Molette : on lit TOUS les évènements de la frame, et on ne garde que
    // le sens global du défilement (bas = suivant, haut = précédent)
    let scroll: f32 = wheel_events.read().map(|e| e.y).sum();
    let Ok(mut c) = q.get_single_mut() else { return };
    // Dans un menu (paramètres ouverts en pleine partie), on lâche tout
    if *screen.get() != AppState::Playing {
        *c = VehicleControls::default();
        return;
    }
    let left = keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft);
    let right = keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight);
    *c = VehicleControls {
        throttle: keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp),
        brake: keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown),
        steer: (left as i32 - right as i32) as f32,
        handbrake: keys.pressed(KeyCode::Space),
        action: keys.just_pressed(KeyCode::Space),
        use_item: mouse.just_pressed(MouseButton::Left),
        select_step: if scroll < 0.0 {
            1
        } else if scroll > 0.0 {
            -1
        } else {
            0
        },
        select: if keys.just_pressed(KeyCode::Digit1) {
            Some(ItemKind::Booster)
        } else if keys.just_pressed(KeyCode::Digit2) {
            Some(ItemKind::Oil)
        } else if keys.just_pressed(KeyCode::Digit3) {
            Some(ItemKind::Rocket)
        } else {
            None
        },
    };
}
