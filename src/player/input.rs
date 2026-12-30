//! Actions du joueur local (clavier/souris ou manette, voir
//! `config/controls.rs`) -> commandes de sa voiture.

use crate::*;

pub(crate) fn keyboard_controls(
    (usual, play): (Res<Actions>, Res<LocalPlay>),
    screen: Res<State<AppState>>,
    mut q: Query<(&Seat, &mut VehicleControls, &Transform, &VehicleBody)>,
    sandbox: Res<crate::sandbox::Sandbox>,
    chat: Res<Chat>,
    mut touch: ResMut<crate::player::touch::TouchState>,
    loading: Res<crate::ui::loading::Loading>,
) {
    // (figé jusqu'à « GO !! » : un objet touché trop tôt ne part pas ensuite)
    if loading.on() {
        touch.select = None;
        touch.use_item = false;
    }
    for (seat, mut c, tf, body) in &mut q {
        // Dans un menu (paramètres ouverts en pleine partie), ou en train
        // d'écrire dans le chat, ou avant le départ, on lâche tout
        if !at_wheel(screen.get()) || chat.typing || loading.on() {
            *c = VehicleControls::default();
            continue;
        }
        // (bac à sable, sur téléphone : elle va vers le doigt)
        if let Some(goal) = sandbox.goal.filter(|_| in_sandbox()) {
            *c = crate::sandbox::drive_towards(goal, tf.translation, body);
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
        // (roue des objets de l'écran tactile ; le fléau touché de nouveau :
        // on lâche la boule)
        if let Some(kind) = touch.select.take() {
            c.select = Some(kind);
            c.use_item |= touch.use_item;
            c.detach |= touch.use_item && kind == ItemKind::Flail;
            touch.use_item = false;
        }
    }
}
