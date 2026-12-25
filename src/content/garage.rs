//! Le garage du joueur : jusqu'à six voitures personnalisées (modèle, couleurs,
//! chapeau), gardées dans `saves/garage.json`. L'écran est dans ui/garage.rs.

use crate::*;
use serde::{Deserialize, Serialize};

pub(crate) const GARAGE_FILE: &str = saves!("garage.json");
pub(crate) const GARAGE_SLOTS: usize = 6;

/// Une voiture enregistrée
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct SavedCar {
    /// Identifiant du modèle (le numéro peut changer, pas lui)
    pub(crate) car: String,
    #[serde(default)]
    pub(crate) look: CarLook,
}

impl SavedCar {
    pub(crate) fn new(model: u8, look: CarLook) -> Self {
        SavedCar { car: car_def(model).id.clone(), look }
    }

    /// Numéro du modèle (None : ce modèle n'est pas dans le jeu en cours)
    pub(crate) fn model(&self) -> Option<u8> {
        car_index(&self.car)
    }
}

#[derive(Resource, Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub(crate) struct Garage {
    format: String,
    /// Places 1 à 6 (vide : `null`)
    pub(crate) cars: Vec<Option<SavedCar>>,
}

impl Garage {
    pub(crate) fn load() -> Self {
        let text = std::fs::read_to_string(GARAGE_FILE).unwrap_or_default();
        let mut g = serde_json::from_str::<Garage>(&text).unwrap_or_else(|e| {
            if !text.is_empty() {
                // (on garde le fichier abîmé à côté : la prochaine sauvegarde l'écraserait)
                warn!("{GARAGE_FILE} illisible ({e}) : garage vide, ancien fichier gardé dans garage_abime.json");
                let _ = std::fs::write(saves!("garage_abime.json"), &text);
            }
            Garage::default()
        });
        g.format = "ring_racers_garage".into();
        g.cars.resize(GARAGE_SLOTS, None);
        for c in g.cars.iter_mut().flatten() {
            c.look = c.look.sanitized();
        }
        g
    }

    pub(crate) fn save(&self) -> Result<(), String> {
        let _ = std::fs::create_dir_all(saves!(""));
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(GARAGE_FILE, text).map_err(|e| format!("{GARAGE_FILE} : {e}"))
    }

    /// Toutes les voitures qu'on peut choisir : celles du jeu, puis celles du
    /// garage (dont le modèle existe)
    pub(crate) fn choices(&self) -> Vec<(u8, CarLook)> {
        let mut all: Vec<(u8, CarLook)> = (0..car_count()).map(|m| (m, CarLook::default())).collect();
        all.extend(self.cars.iter().flatten().filter_map(|c| Some((c.model()?, c.look))));
        all
    }
}

/// Nom affiché : « Taxi · rouge », « Bolide · bleu · cowboy »...
pub(crate) fn look_name(model: u8, look: &CarLook) -> String {
    let mut s = car_def(model).name.clone();
    if let Some((c, _)) = garage_color(look.body) {
        s = format!("{s} · {c}");
    }
    if let Some(h) = (look.hat as usize).checked_sub(1).and_then(|h| HATS.get(h)) {
        s = format!("{s} · {}", if *h == "Noël" { h.to_string() } else { h.to_lowercase() });
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_and_odd_garage_files_open() {
        let g: Garage = serde_json::from_str(r#"{"cars":[null,{"car":"taxi"},{"car":"inconnue","look":{"body":3}}]}"#).unwrap();
        assert_eq!(g.choices().len(), car_count() as usize + 1);
        let taxi = car_index("taxi").unwrap();
        assert_eq!(look_name(taxi, &CarLook { body: 1, hat: 2, ..default() }), "Taxi · rouge · cowboy");
    }
}
