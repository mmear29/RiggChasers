//! Actions du joueur local (clavier/souris ou manette, voir
//! `config/controls.rs`) -> commandes de sa voiture.

use crate::*;

pub(crate) fn keyboard_controls(
    (usual, play): (Res<Actions>, Res<LocalPlay>),
    screen: Res<State<AppState>>,
    mut q: Query<(&Seat, &mut VehicleControls)>,
    chat: Res<Chat>,
) {
    for (seat, mut c) in &mut q {
        // Dans un menu (paramètres ouverts en pleine partie), ou en train
        // d'écrire dans le chat, on lâche tout
        if *screen.get() != AppState::Playing || chat.typing {
            *c = VehicleControls::default();
            continue;
        }
        let actions = play.actions(&usual, seat.0);
        *c = VehicleControls {
            throttle: actions.held(Action::Accelerate),
            brake: actions.held(Action::Brake),
            steer: actions.steer,
            handbrake: actions.held(Action::Handbrake),
            action: actions.just(Action::Flip),
            use_item: actions.just(Action::UseItem),
            select_step: actions.just(Action::NextItem) as i32 - actions.just(Action::PrevItem) as i32,
            select: None,
            detach: actions.just(Action::Detach),
        };
    }
}
