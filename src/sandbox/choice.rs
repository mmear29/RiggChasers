//! Ce que le joueur a choisi dans le menu et que le jeu retient : sa voiture,
//! et le décor de son bac à sable (chacun voit le sien, rien en réseau).

use crate::*;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU8, Ordering};

const LOBBY_FILE: &str = saves!("lobby.json");

/// Ciel montré derrière le bac (place dans `SKIES`) : celui que le joueur a
/// coché, dès qu'il est prêt
static SKY: AtomicU8 = AtomicU8::new(0);

/// Celui à montrer, si le monde est un bac à sable
pub(crate) fn picked_sky() -> Option<&'static SkyDef> {
    if in_sandbox() { SKIES.get(SKY.load(Ordering::Relaxed) as usize) } else { None }
}

/// Un autre décor est coché : son ciel se charge pendant qu'on voit encore
/// l'ancien, qui lui laisse la place d'un coup
pub(crate) fn follow_sky(choice: Res<LobbyChoice>, server: Option<Res<AssetServer>>, images: Option<ResMut<Assets<Image>>>, mut coming: Local<Option<(usize, Handle<Image>, u8)>>) {
    let wanted = choice.sky_index();
    if wanted == SKY.load(Ordering::Relaxed) as usize {
        // (gardé deux images de plus : le temps que `apply_sky` prenne le sien)
        if let Some((_, _, left)) = coming.as_mut() {
            *left = left.saturating_sub(1);
            if *left == 0 {
                *coming = None;
            }
        }
        return;
    }
    let (true, Some(server), Some(mut images)) = (in_sandbox(), server, images) else {
        // (personne ne regarde : tout de suite)
        SKY.store(wanted as u8, Ordering::Relaxed);
        return;
    };
    if coming.as_ref().is_none_or(|c| c.0 != wanted) {
        *coming = Some((wanted, server.load(SKIES[wanted].file), 3));
    }
    let Some((_, handle, _)) = coming.as_ref() else { return };
    let failed = matches!(server.get_load_state(handle.id()), Some(bevy::asset::LoadState::Failed(_)));
    if failed || crate::world::sky::sky_cube(&mut images, handle) {
        SKY.store(wanted as u8, Ordering::Relaxed);
    }
}

#[derive(Resource, Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub(crate) struct LobbyChoice {
    /// Identifiant du modèle (vide : la première voiture)
    car: String,
    /// Place au garage, si c'est une voiture du garage : ses retouches suivent
    slot: Option<usize>,
    /// Ciel choisi (`SkyDef::id` ; vide : celui du bac)
    pub(crate) sky: String,
}

impl LobbyChoice {
    pub(crate) fn load() -> Self {
        let text = std::fs::read_to_string(LOBBY_FILE).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub(crate) fn save(&self) {
        let _ = std::fs::create_dir_all(saves!(""));
        if let Ok(text) = serde_json::to_string_pretty(self) {
            if let Err(e) = std::fs::write(LOBBY_FILE, text) {
                warn!("Choix du menu non enregistrés : {e}");
            }
        }
    }

    /// Place du ciel choisi dans `SKIES`
    pub(crate) fn sky_index(&self) -> usize {
        SKIES.iter().position(|s| s.id == self.sky).unwrap_or(0)
    }

    /// La voiture choisie, telle qu'elle est maintenant au garage
    pub(crate) fn car(&self, garage: &Garage) -> (u8, CarLook) {
        if let Some(c) = self.slot.and_then(|s| garage.cars.get(s)).and_then(|c| c.as_ref()) {
            if let Some(m) = c.model() {
                return (m, c.look);
            }
        }
        (car_index(&self.car).unwrap_or(0), CarLook::default())
    }

    /// Toutes les voitures qu'on peut prendre : celles du jeu, puis celles du
    /// garage avec leur place
    pub(crate) fn cars(garage: &Garage) -> Vec<(Option<usize>, u8, CarLook)> {
        let mut all: Vec<_> = (0..car_count()).map(|m| (None, m, CarLook::default())).collect();
        all.extend(garage.cars.iter().enumerate().filter_map(|(s, c)| c.as_ref().and_then(|c| Some((Some(s), c.model()?, c.look)))));
        all
    }

    /// Place de la voiture choisie dans cette liste
    pub(crate) fn at(&self, garage: &Garage) -> usize {
        let (m, _) = self.car(garage);
        let all = Self::cars(garage);
        all.iter().position(|c| c.0 == self.slot && c.1 == m).or_else(|| all.iter().position(|c| c.0.is_none() && c.1 == m)).unwrap_or(0)
    }

    /// Prend la n-ième voiture de la liste (elle tourne en rond)
    pub(crate) fn take(&mut self, garage: &Garage, n: i32) {
        let all = Self::cars(garage);
        let (slot, model, _) = all[n.rem_euclid(all.len() as i32) as usize];
        (self.slot, self.car) = (slot, car_def(model).id.clone());
        self.save();
    }

    /// Sa place au garage, si c'est une voiture du garage
    pub(crate) fn garage_slot(&self, garage: &Garage) -> Option<usize> {
        self.slot.filter(|s| garage.cars.get(*s).is_some_and(|c| c.as_ref().is_some_and(|c| c.model().is_some())))
    }

    /// Banc d'essai : cette voiture-là, sans rien enregistrer
    #[cfg(feature = "banc")]
    pub(crate) fn borrow(&mut self, slot: Option<usize>, car: &str) {
        (self.slot, self.car) = (slot, car.into());
    }

    /// Prend la voiture de cette place du garage
    pub(crate) fn take_slot(&mut self, slot: usize, model: u8) {
        let car = car_def(model).id.clone();
        if (self.slot, &self.car) != (Some(slot), &car) {
            (self.slot, self.car) = (Some(slot), car);
            self.save();
        }
    }
}

/// Dans les menus, notre voiture est toujours celle qu'on a choisie, avec ses
/// dernières retouches du Garage. Elle garde sa place et sa vitesse.
#[allow(clippy::too_many_arguments)]
pub(crate) fn wear_choice(
    mut commands: Commands,
    (screen, active, choice, garage): (Res<State<AppState>>, Res<ActiveCircuit>, Res<LobbyChoice>, Res<Garage>),
    (mut picked, mut lobby, net): (ResMut<CarChoice>, ResMut<Lobby>, Res<Net>),
    models: Res<CarModels>,
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut local: Query<(Entity, &CarLook, (&mut DrivenCar, &mut CarModel, &mut CarDamage, &mut PlayerProfile, &mut Health)), With<LocalCar>>,
) {
    if matches!(screen.get(), AppState::Playing | AppState::GameOver | AppState::Editor | AppState::LocalLobby) {
        return;
    }
    let (model, look) = choice.car(&garage);
    if lobby.active() && !lobby.info.playing {
        let id = &car_def(model).id;
        if lobby.my_car != *id || lobby.my_look != look {
            (lobby.my_car, lobby.my_look) = (id.clone(), look);
        }
    }
    if !active.data.sandbox {
        return;
    }
    if picked.0 != Some(model) {
        picked.0 = Some(model);
    }
    let Ok((entity, worn, (mut car, mut now, mut damage, mut profile, mut health))) = local.get_single_mut() else { return };
    if now.0 == model && *worn == look && profile.0 == ProfileKind::Joueur {
        return;
    }
    let placed = car.placed_as;
    prepare_local_car(&mut commands, entity, (&mut car, &mut now, &mut damage, &mut profile), &models, &mut meshes, &mut materials, model, look, net.my_index.unwrap_or(0));
    car.placed_as = placed;
    *health = Health::default();
}
