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
    /// Les couleurs gardées par le joueur (0 : case vide)
    pub(crate) inks: [Tint; 4],
    /// Jantes gagnées, par leur nom dans `RIMS`, en plus de celles des voitures
    pub(crate) rims: Vec<String>,
    /// Chapeaux gagnés, par leur nom dans `HATS`, en plus des libres
    pub(crate) hats: Vec<String>,
    /// Emotes gagnées, par leur nom dans `EMOTES`, en plus des libres
    pub(crate) emotes: Vec<String>,
    /// Emote de la touche « Emote », et celle jouée quand on gagne (vide : la danse)
    pub(crate) emote: String,
    pub(crate) cheer: String,
    /// Fonds de garage gagnés, par leur nom dans `ROOMS`, en plus du salon
    pub(crate) rooms: Vec<String>,
    /// Celui qu'on a choisi (vide : le salon)
    pub(crate) room: String,
    /// Essai (Paramètres > Test) : tous les fonds, jusqu'à la fermeture du jeu
    #[serde(skip)]
    pub(crate) every_room: bool,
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
        g.inks = g.inks.map(|n| if garage_color(n).is_some() { n } else { 0 });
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

    /// Les jantes du joueur (places dans `RIMS`) : celles de ses voitures, et
    /// celles qu'il a gagnées
    pub(crate) fn owned_rims(&self) -> Vec<u8> {
        let cars: Vec<u8> = (0..car_count()).map(|m| rim_of(m, None)).collect();
        (0..RIMS.len() as u8).filter(|n| cars.contains(n) || self.rims.iter().any(|id| rim_index(id) == Some(*n))).collect()
    }

    /// A-t-on ce chapeau (0 : aucun, sinon sa place dans `HATS` + 1) ?
    pub(crate) fn has_hat(&self, hat: u8) -> bool {
        let Some(name) = (hat as usize).checked_sub(1).and_then(|h| HATS.get(h)) else { return hat == 0 };
        hat != CROWN && (gift_level(Gift::Hat(name)).is_none() || self.hats.iter().any(|h| h == name))
    }

    /// A-t-on cette emote (sa place dans `EMOTES` + 1) ?
    pub(crate) fn has_emote(&self, n: u8) -> bool {
        let Some(e) = (n as usize).checked_sub(1).and_then(|n| EMOTES.get(n)) else { return false };
        gift_level(Gift::Emote(e.id)).is_none() || self.emotes.iter().any(|id| id == e.id)
    }

    /// Celle qu'on joue en course, et celle de la victoire
    pub(crate) fn race_emote(&self) -> u8 {
        emote_index(&self.emote).filter(|n| self.has_emote(*n)).unwrap_or(DANCE)
    }

    pub(crate) fn cheer(&self) -> u8 {
        emote_index(&self.cheer).filter(|n| self.has_emote(*n)).unwrap_or(DANCE)
    }

    /// A-t-on ce fond de garage (sa place dans `ROOMS`) ?
    pub(crate) fn has_room(&self, n: u8) -> bool {
        ROOMS.get(n as usize).is_some_and(|r| n == 0 || self.every_room || self.rooms.iter().any(|id| id == r.id))
    }

    /// Celui qu'on a choisi
    pub(crate) fn room(&self) -> u8 {
        room_index(&self.room).filter(|n| self.has_room(*n)).unwrap_or(0)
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
        assert_eq!(g.inks, [0; 4]);
        // (une jante gagnée qui n'existe plus est ignorée)
        assert_eq!(Garage { rims: vec!["disparue".into()], ..default() }.owned_rims(), g.owned_rims());
        // (sans choix, ou une emote inconnue ou pas gagnée : la danse)
        assert_eq!((g.race_emote(), g.cheer()), (DANCE, DANCE));
        let e = Garage { emote: "dodo".into(), cheer: "donut".into(), emotes: vec!["donut".into()], ..default() };
        assert_eq!((e.race_emote(), e.cheer()), (DANCE, DONUT));
        // (un garage pas gagné, ou qui n'existe plus : le salon)
        assert_eq!((e.room(), Garage { room: "labo".into(), ..default() }.room(), Garage { room: "x".into(), rooms: vec!["x".into()], ..default() }.room()), (0, 0, 0));
        assert_eq!(Garage { room: "labo".into(), rooms: vec!["labo".into()], ..default() }.room(), 3);
        // (la couronne d'une ancienne voiture : sans chapeau)
        assert_eq!(CarLook { hat: CROWN, ..default() }.sanitized().hat, 0);
        assert_eq!(g.choices().len(), car_count() as usize + 1);
        let taxi = car_index("taxi").unwrap();
        assert_eq!(look_name(taxi, &CarLook { body: 1, hat: 2, ..default() }), "Taxi · rouge · cowboy");
    }
}
