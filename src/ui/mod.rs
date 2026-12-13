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
            .init_resource::<crate::editor::EditorTest>()
            .init_resource::<crate::editor::SelectedCircuit>()
            .init_resource::<SettingsReturn>()
            .add_systems(Update, escape_menu)
            .add_systems(OnEnter(AppState::Settings), pause_on_settings)
            .add_systems(OnExit(AppState::Settings), resume_after_settings)
            .add_systems(Update, update_hud.in_set(GameSet::Hud))
            .add_systems(Update, (update_hp_bar, car_menu_buttons, toggle_hud_key))
            .add_systems(Update, (menu_actions, rebuild_screen_ui).chain());
    }
}
