//! Interface : menus et HUD.

pub(crate) mod widgets;
pub(crate) mod scroll;
pub(crate) mod picker;
pub(crate) mod big;
pub(crate) mod menus;
pub(crate) mod car_select;
pub(crate) mod hud;
pub(crate) mod garage;
pub(crate) mod home;
pub(crate) mod level_bar;
pub(crate) mod paintshop;
pub(crate) mod couch;
pub(crate) mod backdrop;
pub(crate) mod loading;
pub(crate) mod lobby;
pub(crate) mod overlay;
pub(crate) mod pen;
pub(crate) mod race_hud;
pub(crate) mod numbers;
pub(crate) mod team_hud;
pub(crate) mod touch_hud;
pub(crate) mod touch_keys;
pub(crate) mod debug_menu;
pub(crate) mod debug_window;
pub(crate) mod pad_nav;

use crate::*;

pub(crate) struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Settings>()
            .insert_resource(Graphics::load())
            .init_resource::<menus::SettingsTab>()
            // pages qui défilent, et pages de choix (circuit, mode, pseudo...)
            .init_resource::<scroll::ScrollMemory>()
            .add_systems(Update, scroll::move_thumbs.after(garage::garage_ui))
            .add_systems(PreUpdate, (scroll::forget_scroll, scroll::scroll_menus).chain().after(bevy::ui::UiSystem::Focus).before(pad_nav::pad_menu_navigation))
            .init_resource::<picker::Picker>()
            .add_systems(Update, picker::pick_actions.after(menu_actions).before(rebuild_screen_ui).after(escape_menu))
            .add_systems(Update, picker::name_ui.after(rebuild_screen_ui).run_if(resource_exists::<bevy_egui::EguiUserTextures>))
            .init_resource::<menus::ControlsTab>()
            // menus à la manette (après la souris : un appui de manette vaut un clic)
            .init_resource::<pad_nav::PadFocus>()
            .add_systems(PreUpdate, pad_nav::pad_menu_navigation.after(bevy::ui::UiSystem::Focus).after(crate::config::controls::read_actions))
            .add_systems(PostUpdate, pad_nav::pad_focus_highlight)
            .add_systems(Update, widgets::darken_veil.after(rebuild_screen_ui))
            .add_systems(Update, (apply_graphics, apply_lighting, apply_sky))
            .init_resource::<lobby::JoinAddress>()
            .add_systems(Update, lobby::join_ui.run_if(in_state(AppState::Join)))
            // l'accueil : menu principal et salon en ligne
            .add_plugins(home::HomePlugin)
            // (avant le HUD : ils passent dessous)
            .add_systems(Update, numbers::car_numbers.after(GameSet::Hud).before(race_hud::race_hud).run_if(resource_exists::<bevy_egui::EguiUserTextures>))
            .add_systems(Update, race_hud::race_hud.after(GameSet::Hud).run_if(resource_exists::<bevy_egui::EguiUserTextures>))
            // écran de chargement (absent des simulations sans fenêtre)
            .init_resource::<loading::Loading>()
            .add_systems(PreUpdate, loading::hold_start.run_if(resource_exists::<bevy_egui::EguiUserTextures>))
            .add_systems(
                Update,
                (loading::watch_loading, loading::draw_loading).chain().after(race_hud::race_hud).run_if(resource_exists::<bevy_egui::EguiUserTextures>).run_if(resource_exists::<booth::Preparing>),
            )
            .add_systems(Update, loading::draw_home_loading.after(home::draw::home_ui).after(crate::sandbox::lift_veil).run_if(resource_exists::<bevy_egui::EguiUserTextures>))
            // téléphone : images par seconde et clavier
            .init_resource::<touch_keys::TouchKeyboard>()
            .add_systems(
                Update,
                (touch_hud::draw_fps.after(race_hud::race_hud), touch_keys::draw_keys.after(race_hud::race_hud).after(home::home_actions).after(lobby::join_ui))
                    .run_if(touch_on)
                    .run_if(resource_exists::<bevy_egui::EguiUserTextures>),
            )
            .add_systems(PreUpdate, touch_keys::type_keys.after(bevy_egui::EguiPreUpdateSet::ProcessInput).before(bevy_egui::EguiPreUpdateSet::BeginPass).run_if(touch_on))
            // écran de fin : la barre de points
            .add_systems(Update, level_bar::fill_level_bar.after(rebuild_screen_ui).run_if(in_state(AppState::GameOver)))
            // Garage : personnaliser ses voitures
            .init_resource::<garage::GarageEdit>()
            .add_systems(OnEnter(AppState::Garage), (garage::open_garage, loading::open_garage_loading))
            .init_resource::<loading::GarageLoading>()
            .add_systems(Update, loading::garage_loading.after(garage::garage_ui).run_if(resource_exists::<bevy_egui::EguiUserTextures>).run_if(resource_exists::<booth::Preparing>))
            .add_systems(OnExit(AppState::Garage), garage::close_garage)
            .add_systems(
                Update,
                ((garage::garage_actions, paintshop::use_tools, paintshop::pick_color, garage::remember).chain().run_if(loading::garage_ready), garage::garage_turn, (paintshop::spray_paint, paintshop::blow_paint).chain(), garage::garage_ui.after(rebuild_screen_ui)).chain().before(booth::update_booths).run_if(in_state(AppState::Garage)),
            )
            .add_systems(Update, garage::garage_emote.after(booth::update_booths).after(update_wheel_rotation).before(update_car_lights).run_if(in_state(AppState::Garage)))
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
            .add_systems(First, debug_window::debug_window.run_if(resource_exists::<bevy_egui::EguiUserTextures>))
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
            .add_systems(Update, toggle_hud_key)
            .add_systems(Update, (menu_actions, rebuild_screen_ui).chain());
    }
}
