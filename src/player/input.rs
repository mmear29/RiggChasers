//! Actions du joueur local (clavier/souris ou manette, voir
//! `config/controls.rs`) -> commandes de sa voiture.

use crate::*;

pub(crate) fn keyboard_controls(
    actions: Res<Actions>,
    screen: Res<State<AppState>>,
    mut q: Query<&mut VehicleControls, With<LocalCar>>,
    chat: Res<Chat>,
) {
    let Ok(mut c) = q.get_single_mut() else { return };
    // Dans un menu (paramètres ouverts en pleine partie), ou en train
    // d'écrire dans le chat, on lâche tout
    if *screen.get() != AppState::Playing || chat.typing {
        *c = VehicleControls::default();
        return;
    }
    *c = VehicleControls {
        throttle: actions.held(Action::Accelerate),
        brake: actions.held(Action::Brake),
        steer: actions.steer,
        handbrake: actions.held(Action::Handbrake),
        action: actions.just(Action::Flip),
        use_item: actions.just(Action::UseItem),
        select_step: actions.just(Action::NextItem) as i32 - actions.just(Action::PrevItem) as i32,
        select: None,
    };
}
