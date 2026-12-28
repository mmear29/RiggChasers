//! Registre de contenu : tout ce qui se crée et s'échange (circuits,
//! voitures, modes) est un fichier, avec un format et une version, chargé
//! depuis `assets/`. Les briques ne se parlent qu'à travers ces contrats :
//! un mode marche avec n'importe quel circuit et n'importe quelle voiture.
//!
//! - circuits : `assets/circuits/*.json`  (world/layout.rs)
//! - voitures : `assets/cars/*.json`      (content/car.rs)
//! - modes    : `assets/modes/*.json`     (content/mode.rs)
//! - garage   : `saves/garage.json`       (content/garage.rs)
//! - joueur   : `saves/identite.json`     (content/identity.rs)
//!
//! Les profils de jeu (content/profile.rs : ce qu'un joueur a le droit de
//! faire en partie) ne sont volontairement PAS des fichiers.
//!
//! Plus tard, les mêmes fichiers pourront venir du Steam Workshop (un
//! élément du Workshop = un dossier de fichiers).

pub(crate) mod car;
pub(crate) mod garage;
pub(crate) mod voxels;
pub(crate) mod hollows;
pub(crate) mod identity;
pub(crate) mod mode;
pub(crate) mod profile;

use crate::*;

pub(crate) struct ContentPlugin;

impl Plugin for ContentPlugin {
    fn build(&self, app: &mut App) {
        // (les listes de voitures et de modes se chargent au premier usage)
        app.insert_resource(identity::PlayerIdentity::load_or_create())
            .insert_resource(garage::Garage::load())
            .init_resource::<mode::ActiveModeId>()
            .add_systems(Startup, report_content)
            .add_systems(Update, reload_mode_assets)
            .add_systems(Update, profile::swap_car_keys.run_if(in_state(AppState::Playing)));
    }
}

/// Résumé du contenu chargé, dans la console
fn report_content(profile: Res<identity::PlayerIdentity>) {
    let cars = car::cars();
    let modes = mode::modes();
    let folder = std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default();
    info!("Ring Racers {} ; dossier du jeu : {folder}", crate::build_stamp());
    info!(
        "Contenu : {} circuit(s), {} voiture(s) [{}], {} mode(s) [{}] ; joueur {}",
        list_circuits().len(),
        cars.len(),
        cars.iter().map(|c| c.id.as_str()).collect::<Vec<_>>().join(", "),
        modes.len(),
        modes.iter().map(|m| m.id.as_str()).collect::<Vec<_>>().join(", "),
        profile.author_tag()
    );
}

/// Nouveau mode : les sons qu'il remplace sont rechargés (les sons joués
/// ensuite utilisent les nouveaux fichiers)
fn reload_mode_assets(mut commands: Commands, mode: Res<mode::ActiveModeId>, mut last: Local<u64>, asset_server: Res<AssetServer>) {
    if *last == mode.version {
        return;
    }
    *last = mode.version;
    if mode.version == 0 {
        return; // (lancement : déjà chargés)
    }
    commands.insert_resource(load_car_sounds(&asset_server));
    insert_sfx(&mut commands, &asset_server);
}
