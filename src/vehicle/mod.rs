//! Les voitures (hors physique).

pub(crate) mod visuals;
pub(crate) mod controls;
pub(crate) mod damage;
pub(crate) mod emotes;
pub(crate) mod exhaust;
pub(crate) mod hats;
pub(crate) mod ladder;
pub(crate) mod look;
pub(crate) mod lights;
pub(crate) mod repair;
pub(crate) mod scavenge;
pub(crate) mod models;
pub(crate) mod spawn;
pub(crate) mod panels;
#[allow(dead_code)] // (code produit par les dérivations de Bevy)
pub(crate) mod tyres;
pub(crate) mod rims;

use crate::*;

pub(crate) struct VehiclePlugin;

impl Plugin for VehiclePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CarChoice>()
            .init_resource::<look::PaintedMeshes>()
            .init_resource::<tyres::TyreMeshes>()
            .add_plugins(emotes::EmotePlugin)
            .add_plugins(MaterialPlugin::<tyres::TyreMaterial> { prepass_enabled: false, ..default() })
            .init_resource::<VoxelChipMaterials>().add_systems(
            Update,
            (update_wheel_suspension, update_wheel_rotation).chain().in_set(GameSet::VehicleVisuals),
        )
        .add_systems(Update, tyres::dirty_tyres.after(GameSet::Terrain))
        .add_systems(Update, (exhaust::boost_flames, crate::items::visuals::rocket_flames).after(GameSet::Camera).before(volutes::update_volutes))
        .add_systems(Update, (lights::toggle_lights, lights::update_car_lights.after(booth::update_booths), lights::update_beacons).chain().after(GameSet::NetReceive))
        // Allure du Garage : couleurs des pièces, chapeau (les modèles arrivent
        // entre Update et PostUpdate : repeints avant d'être vus)
        .add_systems(PostUpdate, (look::paint_parts, tyres::fit_tyres, tyres::fit_plain_wheels).before(bevy::render::view::VisibilitySystems::CalculateBounds))
        .add_systems(Update, (hats::sway_hats, hats::spin_propellers).after(GameSet::NetSend))
        .add_systems(Update, ladder::move_ladders.after(booth::update_booths))
        // Capot et portes sur charnières (voir `panels.rs`)
        .add_systems(Update, animate_panels.after(GameSet::Physics).before(apply_damage_mask).run_if(crate::sandbox::real_circuit))
        .add_systems(Update, crumple_panels.after(apply_dents).before(apply_damage_mask))
        // Dégâts visibles : bosses, vitres, pare-chocs (voir `damage.rs`)
        .add_systems(
            Update,
            (
                // (bac à sable : rien ne s'abîme)
                (local_damage_rules.after(emit_vehicle_events), apply_dents, impact_chips).run_if(crate::sandbox::real_circuit),
                full_restore,
                encode_damage_status,
                sync_remote_damage.after(GameSet::NetReceive),
                apply_damage_mask,
                (consume_carried_voxels, animate_voxel_repairs, relax_dents_while_healing, repair_parts, animate_part_repairs),
                (collect_voxels, trail_voxels, animate_restore_glow),
            )
                .chain()
                .after(GameSet::Physics)
                .before(GameSet::NetSend),
        );
    }
}
