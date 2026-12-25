//! Interface : menus et HUD.

pub(crate) mod widgets;
pub(crate) mod menus;
pub(crate) mod car_select;
pub(crate) mod hud;
pub(crate) mod garage;
pub(crate) mod couch;
pub(crate) mod backdrop;
pub(crate) mod lobby;
pub(crate) mod overlay;
pub(crate) mod pen;
pub(crate) mod race_hud;
pub(crate) mod team_hud;
pub(crate) mod debug_menu;
pub(crate) mod pad_nav;

use crate::*;

pub(crate) struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Settings>()
            .insert_resource(Graphics::load())
            .init_resource::<menus::SettingsTab>()
            .init_resource::<menus::ConfigMenu>()
            .init_resource::<menus::NpcMenu>()
            .init_resource::<menus::ControlsTab>()
            // menus à la manette (après la souris : un appui de manette vaut un clic)
            .init_resource::<pad_nav::PadFocus>()
            .add_systems(PreUpdate, pad_nav::pad_menu_navigation.after(bevy::ui::UiSystem::Focus).after(crate::config::controls::read_actions))
            .add_systems(PostUpdate, pad_nav::pad_focus_highlight)
            .add_systems(Update, (apply_graphics, apply_lighting, apply_sky))
            .init_resource::<lobby::JoinAddress>()
            .add_systems(Update, lobby::join_ui.run_if(in_state(AppState::Join)))
            .add_systems(Update, lobby::lobby_ui.run_if(in_state(AppState::Lobby)))
            .add_systems(Startup, race_hud::load_item_icons)
            .add_systems(Update, race_hud::race_hud.after(GameSet::Hud).run_if(resource_exists::<bevy_egui::EguiUserTextures>))
            // Garage : personnaliser ses voitures
            .init_resource::<garage::GarageEdit>()
            .add_systems(OnEnter(AppState::Garage), garage::open_garage)
            .add_systems(OnExit(AppState::Garage), garage::close_garage)
            .add_systems(
                Update,
                (garage::garage_actions, garage::garage_turn, garage::garage_ui.after(rebuild_screen_ui)).chain().before(booth::update_booths).run_if(in_state(AppState::Garage)),
            )
            // Multijoueur local : le salon
            .add_systems(OnEnter(AppState::LocalLobby), couch::open_couch_lobby)
            .add_systems(OnExit(AppState::LocalLobby), couch::close_couch_lobby)
            .add_systems(
                Update,
                couch::couch_lobby
                    .before(booth::update_booths)
                    .before(crate::ai::manage_bots)
                    .run_if(in_state(AppState::LocalLobby))
                    .run_if(resource_exists::<bevy_egui::EguiUserTextures>),
            )
            // menu de debug (F1 pendant un essai de circuit)
            .init_resource::<debug_menu::DebugMenu>()
            .add_systems(PreUpdate, debug_menu::debug_menu_input_guard.after(bevy_egui::EguiPreUpdateSet::ProcessInput))
            .add_systems(Update, (debug_menu::debug_menu_key, debug_menu::debug_menu_end_of_test))
            .add_systems(Update, debug_menu::debug_menu_ui.after(debug_menu::debug_menu_key).run_if(resource_exists::<bevy_egui::EguiUserTextures>))
            .init_resource::<crate::editor::EditorTest>()
            .init_resource::<crate::editor::SelectedCircuit>()
            .init_resource::<SettingsReturn>()
            .add_systems(Startup, backdrop::setup_backdrop)
            .add_systems(Update, backdrop::scene_presence)
            .add_systems(Update, escape_menu)
            .add_systems(OnEnter(AppState::Settings), pause_on_settings)
            .add_systems(OnExit(AppState::Settings), resume_after_settings)
            .add_systems(Update, update_hud.in_set(GameSet::Hud))
            .add_systems(Update, (car_menu_buttons, toggle_hud_key))
            .add_systems(Update, (menu_actions, rebuild_screen_ui).chain());
    }
}
