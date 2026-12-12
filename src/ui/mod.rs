//! Interface : menus et HUD.

pub(crate) mod widgets;
pub(crate) mod menus;
pub(crate) mod car_select;
pub(crate) mod hud;

use crate::*;

pub(crate) struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Settings>()
            .add_systems(Update, update_hud.in_set(GameSet::Hud))
            .add_systems(Update, (update_hp_bar, car_menu_buttons))
            .add_systems(Update, (menu_actions, rebuild_screen_ui).chain());
    }
}
