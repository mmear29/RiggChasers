//! Effets visuels.

pub(crate) mod effects;
pub(crate) mod skids;

use crate::*;

pub(crate) struct FxPlugin;

impl Plugin for FxPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (despawn_old_skids, animate_fx, car_fx, animate_sparks, spawn_impact_sparks.after(GameSet::Physics), spawn_scrape_sparks.after(GameSet::Physics)));
    }
}
