//! Objets à ramasser et à utiliser.

pub(crate) mod flail;
pub(crate) mod items;
pub(crate) mod visuals;
#[allow(dead_code)] // (code produit par les dérivations de Bevy)
pub(crate) mod tar;
pub(crate) mod mine_model;
pub(crate) mod rocket_models;

use crate::*;

pub(crate) struct ItemsPlugin;

impl Plugin for ItemsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RecentBooms>()
            .init_resource::<VanishedRockets>()
            .init_resource::<flail::Flails>()
            .add_plugins(MaterialPlugin::<tar::TarMaterial> { prepass_enabled: false, shadows_enabled: false, ..default() })
            .add_systems(Startup, (setup_rocket_models, flail::load_flail))
            .add_systems(Update, flail::run_flails.after(GameSet::Physics).before(GameSet::VehicleVisuals).run_if(match_running))
            .add_systems(Update, flail::drop_flails.run_if(not(match_running)))
            .add_systems(Update, (test_rocket_launcher, host_simulate_items, detect_mine_triggers, apply_booms).chain().in_set(GameSet::Items))
            .add_systems(
                Update,
                (sync_item_visuals, tar::show_tar, sync_mine_visuals, rocket_bursts).chain().in_set(GameSet::ItemVisuals),
            )
            .add_systems(Update, tar::stick_tar.after(GameSet::ItemVisuals).after(GameSet::NetSend).before(crate::vehicle::tyres::dirty_tyres).run_if(world_running));
    }
}
