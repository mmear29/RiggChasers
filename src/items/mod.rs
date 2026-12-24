//! Objets à ramasser et à utiliser.

pub(crate) mod items;
pub(crate) mod visuals;
pub(crate) mod mine_model;
pub(crate) mod rocket_models;

use crate::*;

pub(crate) struct ItemsPlugin;

impl Plugin for ItemsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RecentBooms>()
            .init_resource::<VanishedRockets>()
            .add_systems(Startup, setup_rocket_models)
            .add_systems(Update, (test_rocket_launcher, host_simulate_items, detect_mine_triggers, apply_booms).chain().in_set(GameSet::Items))
            .add_systems(
                Update,
                (sync_item_visuals, sync_mine_visuals, rocket_bursts).chain().in_set(GameSet::ItemVisuals),
            );
    }
}
