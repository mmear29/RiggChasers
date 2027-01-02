//! Le monde : piste, relief, obstacles.

pub(crate) mod track;
pub(crate) mod layout;
pub(crate) mod terrain;
pub(crate) mod seam;
pub(crate) mod side_ruts;
pub(crate) mod ground;
pub(crate) mod decor;
pub(crate) mod reset;
pub(crate) mod booth;
pub(crate) mod booth_lights;
pub(crate) mod rooms;
pub(crate) mod build;
pub(crate) mod border;
pub(crate) mod paint;
pub(crate) mod roads;
pub(crate) mod sky;
pub(crate) mod scenery;
pub(crate) mod solids;
pub(crate) mod station;
#[allow(dead_code)] // (code produit par les dérivations de Bevy)
pub(crate) mod station_lights;
pub(crate) mod tremplin;
#[allow(dead_code)] // (code produit par les dérivations de Bevy)
pub(crate) mod boost_pad;
#[allow(dead_code)] // (code produit par les dérivations de Bevy)
pub(crate) mod surface;

use crate::*;

pub(crate) struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        booth::watch_pipelines(app);
        app.add_plugins(scenery::SceneryPlugin)
            .add_plugins(MaterialPlugin::<surface::GroundMaterial>::default())
            .add_plugins(MaterialPlugin::<boost_pad::BoostPadMaterial>::default())
            .add_systems(Update, boost_pad::update_boost_pads)
            .add_systems(Update, (solids::show_missing, solids::show_solids).run_if(in_state(AppState::Playing)))
            // (une fois toutes les voitures placées, les distantes aussi)
            .add_systems(Update, boost_pad::flare_boost_pads.after(GameSet::NetSend).before(GameSet::Hud))
            .add_plugins((MaterialPlugin::<station_lights::GlowMaterial>::default(), MaterialPlugin::<station_lights::GlassMaterial>::default()))
            .add_systems(Update, (station_lights::light_stations, station_lights::update_station_lamps, station_lights::detach_roofs, station_lights::fade_roofs.after(GameSet::Camera)).chain())
            // (après la caméra du joueur, avant le calcul des vues)
            .add_systems(
                PostUpdate,
                station_lights::update_mirror
                    .before(bevy::transform::TransformSystem::TransformPropagate)
                    .before(bevy::render::camera::CameraUpdateSystem),
            )
            .add_systems(PreStartup, surface::setup_ground_surface)
            .add_systems(Update, surface::update_ground_surface)
            .init_resource::<build::ActiveCircuit>()
            // studio 3D du Garage et vignettes des voitures
            .init_resource::<booth::Booths>()
            .init_resource::<booth::Thumbs>()
            .add_systems(Update, (booth::update_booths.run_if(crate::ui::loading::garage_covered), booth::take_thumbs, (booth_lights::update_show_lights, rooms::move_rooms).after(booth::update_booths)).after(GameSet::Hud))
            .add_systems(Update, build::apply_circuit.before(crate::ai::manage_bots).before(GameSet::Input))
            .add_systems(Update, build::rebuild_props.after(build::apply_circuit))
            .add_systems(Update, (refresh_ground_colors, carve_ruts, slam_marks, ramp_grooves, update_terrain_meshes, side_ruts::show_side_ruts).chain().in_set(GameSet::Terrain))
            .add_systems(Update, reset::reset_world_on_new_match.after(crate::ai::manage_bots).before(GameSet::Input).run_if(crate::ui::loading::not_held))
            .add_systems(Update, animate_grass.in_set(GameSet::Terrain).after(update_terrain_meshes))
            .add_event::<station::CarParked>()
            .add_event::<station::CarLeftStation>()
            .add_systems(Update, (station::detect_parking, station::announce_parking).chain().after(GameSet::Physics).run_if(in_state(AppState::Playing)));
    }
}
