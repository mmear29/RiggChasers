//! Objets à ramasser et à utiliser.

pub(crate) mod items;
pub(crate) mod visuals;

use crate::*;

pub(crate) struct ItemsPlugin;

impl Plugin for ItemsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (host_simulate_items, apply_booms).chain().in_set(GameSet::Items))
            .add_systems(Update, sync_item_visuals.in_set(GameSet::ItemVisuals));
    }
}
