//! Identité du joueur (en attendant les comptes Steam) : un identifiant
//! unique sur 64 bits (comme un SteamID, qui le remplacera) et un pseudo,
//! gardés sur le PC dans `saves/profil.json`. Les circuits et voitures créés
//! portent cet identifiant d'auteur.

use crate::*;
use serde::{Deserialize, Serialize};
use std::hash::{BuildHasher, Hasher};

pub(crate) const PROFILE_FILE: &str = "saves/profil.json";

#[derive(Resource, Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct PlayerProfile {
    pub(crate) format: String,
    /// Identifiant unique (64 bits, écrit en hexadécimal)
    pub(crate) id: String,
    pub(crate) pseudo: String,
}

impl PlayerProfile {
    /// Profil enregistré, ou nouveau profil (aussitôt enregistré)
    pub(crate) fn load_or_create() -> Self {
        if let Ok(text) = std::fs::read_to_string(PROFILE_FILE) {
            if let Ok(mut p) = serde_json::from_str::<PlayerProfile>(&text) {
                p.pseudo = clean_pseudo(&p.pseudo);
                if !p.id.is_empty() {
                    return p;
                }
            }
        }
        let id = random_u64();
        let p = PlayerProfile {
            format: "ring_racers_profile".into(),
            id: format!("{id:016x}"),
            pseudo: format!("Pilote-{:04}", id % 10000),
        };
        p.save();
        p
    }

    pub(crate) fn save(&self) {
        if let Some(dir) = std::path::Path::new(PROFILE_FILE).parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            if let Err(e) = std::fs::write(PROFILE_FILE, text) {
                warn!("Profil non enregistré : {e}");
            }
        }
    }

    /// Signature d'auteur pour un contenu créé ("pseudo#identifiant")
    pub(crate) fn author_tag(&self) -> String {
        format!("{}#{}", self.pseudo, self.id)
    }
}

/// Pseudo propre : 2 à 20 caractères visibles
pub(crate) fn clean_pseudo(s: &str) -> String {
    let p: String = s.chars().filter(|c| !c.is_control()).take(20).collect::<String>().trim().to_string();
    if p.chars().count() < 2 {
        "Pilote".into()
    } else {
        p
    }
}

/// Nombre aléatoire sans dépendance (graine du système d'exploitation)
fn random_u64() -> u64 {
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    h.write_u32(std::process::id());
    h.finish()
}
