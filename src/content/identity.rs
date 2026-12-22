//! Identité du joueur (en attendant les comptes Steam) : un identifiant
//! unique sur 64 bits (comme un SteamID, qui le remplacera) et un pseudo,
//! gardés sur le PC dans `saves/identite.json`. Les circuits et voitures créés
//! portent cet identifiant d'auteur.
//!
//! (À ne pas confondre avec le profil de jeu, `content/profile.rs` : ce que
//! le joueur a le droit de faire pendant une partie.)

use crate::*;
use serde::{Deserialize, Serialize};
use std::hash::{BuildHasher, Hasher};

pub(crate) const IDENTITY_FILE: &str = saves!("identite.json");
/// (ancien nom du fichier, relu une fois puis remplacé)
const OLD_IDENTITY_FILE: &str = saves!("profil.json");

#[derive(Resource, Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct PlayerIdentity {
    pub(crate) format: String,
    /// Identifiant unique (64 bits, écrit en hexadécimal)
    pub(crate) id: String,
    pub(crate) pseudo: String,
}

impl PlayerIdentity {
    /// Identité enregistrée, ou nouvelle identité (aussitôt enregistrée)
    pub(crate) fn load_or_create() -> Self {
        for (file, old) in [(IDENTITY_FILE, false), (OLD_IDENTITY_FILE, true)] {
            if let Ok(text) = std::fs::read_to_string(file) {
                if let Ok(mut p) = serde_json::from_str::<PlayerIdentity>(&text) {
                    p.pseudo = clean_pseudo(&p.pseudo);
                    if !p.id.is_empty() {
                        if old {
                            p.format = "ring_racers_identity".into();
                            p.save();
                            let _ = std::fs::remove_file(OLD_IDENTITY_FILE);
                        }
                        return p;
                    }
                }
            }
        }
        let id = random_u64();
        let p = PlayerIdentity {
            format: "ring_racers_identity".into(),
            id: format!("{id:016x}"),
            pseudo: format!("Pilote-{:04}", id % 10000),
        };
        p.save();
        p
    }

    pub(crate) fn save(&self) {
        if let Some(dir) = std::path::Path::new(IDENTITY_FILE).parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            if let Err(e) = std::fs::write(IDENTITY_FILE, text) {
                warn!("Identité non enregistrée : {e}");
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
