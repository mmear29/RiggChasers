//! Fichiers de config : un jeu de valeurs pour les réglages (voir
//! `config/tuning.rs`), enregistré dans `assets/configs/<nom>.json`.
//!
//! - La config « Par défaut » est celle du code (depuis le 24/12/2026, les
//!   valeurs de « CT3 Smokes ; roquettes ») : elle n'est pas un fichier,
//!   on ne peut ni la modifier ni la supprimer.
//! - Un fichier ne garde que les valeurs qui diffèrent de la config par
//!   défaut : un réglage ajouté plus tard au jeu prend sa valeur par défaut.
//! - Les parties se jouent avec la config choisie dans Paramètres > Général.
//!   En réseau, c'est celle de l'hôte, envoyée à tous les joueurs : tout le
//!   monde joue avec les mêmes lois.
//! - Pendant un essai de circuit (éditeur), on joue avec le « brouillon » du
//!   menu de debug (F1) : modifié en direct, enregistrable sous un nom.

use crate::config::knobs::*;
use crate::config::tuning::knob_list;
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex, MutexGuard};

pub(crate) const CONFIG_FORMAT: &str = "ring_racers_config";
pub(crate) const CONFIG_VERSION: u32 = 1;
pub(crate) const CONFIGS_DIR: &str = "assets/configs";
/// Nom affiché de la config du code
pub(crate) const DEFAULT_CONFIG: &str = "Par défaut (CT3)";
/// Config choisie pour les parties (gardée d'un lancement à l'autre)
const CHOICE_FILE: &str = saves!("config_jeu.json");
/// Taille maximale d'un fichier de config (aussi celle reçue de l'hôte)
pub(crate) const CONFIG_MAX_BYTES: usize = 64 << 10;

/// Valeurs qui diffèrent de la config par défaut (nom du réglage -> valeur)
pub(crate) type Overrides = BTreeMap<String, serde_json::Value>;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub(crate) struct ConfigFile {
    pub(crate) format: String,
    pub(crate) version: u32,
    /// Nom affiché (le nom du fichier en est tiré)
    pub(crate) name: String,
    /// Version du jeu qui l'a enregistrée
    #[serde(default)]
    pub(crate) game_version: String,
    pub(crate) values: Overrides,
}

impl ConfigFile {
    pub(crate) fn new(name: &str, values: Overrides) -> Self {
        ConfigFile { format: CONFIG_FORMAT.into(), version: CONFIG_VERSION, name: name.into(), game_version: GAME_VERSION.into(), values }
    }

    pub(crate) fn from_json(text: &str) -> Result<Self, String> {
        if text.len() > CONFIG_MAX_BYTES {
            return Err("fichier trop gros".into());
        }
        let c: ConfigFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if c.format != CONFIG_FORMAT {
            return Err("ce n'est pas un fichier de config".into());
        }
        Ok(c)
    }

    pub(crate) fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

struct State {
    /// Config choisie pour les parties ("" = par défaut)
    selected: String,
    /// Brouillon du menu de debug (essai de circuit)
    draft: Option<Overrides>,
    /// Config dont le brouillon est parti, et ses valeurs
    draft_base: String,
    base_values: Overrides,
    /// Config de l'hôte (partie en réseau, côté joueur) : nom et valeurs
    host: Option<(String, Overrides)>,
    /// Essai de circuit en cours (depuis l'éditeur)
    testing: bool,
    /// Nom de la config de la partie en cours
    in_use: String,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| {
    Mutex::new(State { selected: String::new(), draft: None, draft_base: String::new(), base_values: Overrides::new(), host: None, testing: false, in_use: DEFAULT_CONFIG.into() })
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

// ───────────── Valeurs ─────────────

/// Valeurs actuelles qui diffèrent de la config par défaut
pub(crate) fn snapshot() -> Overrides {
    knob_list().iter().filter(|e| e.modified()).map(|e| (e.key.to_string(), e.knob.value().to_json())).collect()
}

/// Remet tout à la config par défaut, puis applique ces valeurs (ramenées
/// dans leur plage). Renvoie les avertissements (réglage inconnu...).
pub(crate) fn apply_overrides(values: &Overrides) -> Vec<String> {
    let mut warnings = Vec::new();
    for e in knob_list() {
        if !values.contains_key(e.key) {
            e.reset();
        }
    }
    for (key, v) in values {
        match (find_knob(key), KnobVal::from_json(v)) {
            (Some(e), Some(val)) => {
                if !e.knob.set_value(&val, e.min, e.max) {
                    warnings.push(format!("{key} : valeur de la mauvaise sorte, ignorée"));
                }
            }
            (None, _) => warnings.push(format!("{key} : ce réglage n'existe plus, ignoré")),
            (_, None) => warnings.push(format!("{key} : valeur illisible, ignorée")),
        }
    }
    warnings
}

// ───────────── Fichiers ─────────────

/// Nom de fichier tiré du nom affiché (lettres, chiffres, - et _)
pub(crate) fn config_id(name: &str) -> String {
    name.trim()
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect::<String>()
        .trim_matches('_')
        .to_lowercase()
}

static LIST_CACHE: Mutex<Option<(Instant, Vec<(String, String)>)>> = Mutex::new(None);

fn forget_list() {
    *LIST_CACHE.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Les configs enregistrées : (identifiant, nom affiché), triées par nom
/// (relu au plus une fois par seconde : les menus l'appellent à chaque image)
pub(crate) fn list_configs() -> Vec<(String, String)> {
    let mut cache = LIST_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, list)) = cache.as_ref() {
        if at.elapsed() < Duration::from_secs(1) {
            return list.clone();
        }
    }
    let list = read_config_list();
    *cache = Some((Instant::now(), list.clone()));
    list
}

fn read_config_list() -> Vec<(String, String)> {
    let mut list: Vec<(String, String)> = read_json_dir(CONFIGS_DIR)
        .into_iter()
        .filter_map(|(id, text)| ConfigFile::from_json(&text).ok().map(|c| (id, if c.name.trim().is_empty() { String::new() } else { c.name })))
        .map(|(id, name)| {
            let name = if name.is_empty() { id.clone() } else { name };
            (id, name)
        })
        .collect();
    list.sort_by_key(|(_, n)| n.to_lowercase());
    list
}

pub(crate) fn load_config(id: &str) -> Result<ConfigFile, String> {
    let path = format!("{CONFIGS_DIR}/{id}.json");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{path} : {e}"))?;
    ConfigFile::from_json(&text).map_err(|e| format!("{path} : {e}"))
}

/// Le nom est-il libre, réservé ou déjà pris ?
pub(crate) fn check_config_name(name: &str) -> Result<String, String> {
    let id = config_id(name);
    if name.trim().is_empty() || id.is_empty() {
        return Err("Donne un nom à la config".into());
    }
    if name.trim().chars().count() > 40 {
        return Err("Nom trop long (40 caractères au plus)".into());
    }
    if ["par_défaut", "par_defaut", "défaut", "defaut", "default"].contains(&id.as_str()) {
        return Err("Ce nom est réservé à la config par défaut".into());
    }
    Ok(id)
}

/// Enregistre ces valeurs sous ce nom (remplace la config du même nom)
pub(crate) fn save_config(name: &str, values: &Overrides) -> Result<String, String> {
    let id = check_config_name(name)?;
    std::fs::create_dir_all(CONFIGS_DIR).map_err(|e| e.to_string())?;
    let path = format!("{CONFIGS_DIR}/{id}.json");
    std::fs::write(&path, ConfigFile::new(name.trim(), values.clone()).to_json()).map_err(|e| format!("{path} : {e}"))?;
    forget_list();
    info!("Config enregistrée : {path} ({} valeur(s) changée(s))", values.len());
    Ok(id)
}

/// Enregistre ces valeurs dans une config qui existe déjà : même fichier, même nom
pub(crate) fn update_config(id: &str, values: &Overrides) -> Result<(), String> {
    if id.is_empty() {
        return Err("La config par défaut ne peut pas être modifiée : enregistre sous un nouveau nom".into());
    }
    let path = format!("{CONFIGS_DIR}/{id}.json");
    std::fs::write(&path, ConfigFile::new(&config_label(id), values.clone()).to_json()).map_err(|e| format!("{path} : {e}"))?;
    forget_list();
    info!("Config enregistrée : {path} ({} valeur(s) changée(s))", values.len());
    Ok(())
}

pub(crate) fn delete_config(id: &str) -> Result<(), String> {
    if id.is_empty() {
        return Err("La config par défaut ne peut pas être supprimée".into());
    }
    let path = format!("{CONFIGS_DIR}/{id}.json");
    std::fs::remove_file(&path).map_err(|e| format!("{path} : {e}"))?;
    forget_list();
    let mut st = state();
    if st.selected == id {
        st.selected.clear();
        save_choice("");
    }
    if st.draft_base == id {
        st.draft_base.clear();
        st.base_values.clear();
    }
    Ok(())
}

/// Nom affiché d'une config ("" = par défaut)
pub(crate) fn config_label(id: &str) -> String {
    if id.is_empty() {
        return DEFAULT_CONFIG.into();
    }
    list_configs().into_iter().find(|(i, _)| i == id).map(|(_, n)| n).unwrap_or_else(|| id.to_string())
}

fn overrides_of(id: &str) -> Result<Overrides, String> {
    if id.is_empty() {
        Ok(Overrides::new())
    } else {
        load_config(id).map(|c| c.values)
    }
}

// ───────────── Config choisie pour les parties ─────────────

#[derive(Serialize, Deserialize, Default)]
struct Choice {
    #[serde(default)]
    config: String,
}

fn save_choice(id: &str) {
    let _ = std::fs::create_dir_all(saves!(""));
    let _ = std::fs::write(CHOICE_FILE, serde_json::to_string_pretty(&Choice { config: id.into() }).unwrap_or_default());
}

/// Au lancement du jeu : config choisie la dernière fois
pub(crate) fn init_configs() {
    let id = std::fs::read_to_string(CHOICE_FILE).ok().and_then(|t| serde_json::from_str::<Choice>(&t).ok()).map(|c| c.config).unwrap_or_default();
    let id = if id.is_empty() || load_config(&id).is_ok() {
        id
    } else {
        warn!("Config « {id} » introuvable : config par défaut");
        String::new()
    };
    state().selected = id.clone();
    if let Ok(values) = overrides_of(&id) {
        for w in apply_overrides(&values) {
            warn!("Config {id} : {w}");
        }
    }
}

/// Config choisie pour les parties ("" = par défaut)
pub(crate) fn selected_config() -> String {
    state().selected.clone()
}

/// Choisit la config des prochaines parties
pub(crate) fn select_config(id: &str) {
    state().selected = id.to_string();
    save_choice(id);
}

/// Valeurs de la config choisie (pour l'envoyer aux joueurs, en réseau)
pub(crate) fn selected_config_file() -> ConfigFile {
    let id = selected_config();
    match overrides_of(&id) {
        Ok(v) => ConfigFile::new(&config_label(&id), v),
        Err(e) => {
            warn!("Config {id} : {e} ; config par défaut envoyée");
            ConfigFile::new(DEFAULT_CONFIG, Overrides::new())
        }
    }
}

// ───────────── Début de partie ─────────────

/// Essai de circuit (éditeur) commencé ou fini
pub(crate) fn set_testing(on: bool) {
    state().testing = on;
    TESTING.store(on, Relaxed);
}

static TESTING: AtomicBool = AtomicBool::new(false);

/// Partie de test (essai de circuit lancé de l'éditeur) ? Les touches et les
/// options de test ne marchent que là.
pub(crate) fn testing() -> bool {
    TESTING.load(Relaxed)
}

/// Partie en réseau (joueur) : la config de l'hôte remplace la nôtre
pub(crate) fn set_host_config(host: Option<(String, Overrides)>) {
    state().host = host;
}

/// Nom de la config de la partie en cours
pub(crate) fn config_in_use() -> String {
    state().in_use.clone()
}

/// Une partie commence : on applique ses lois (brouillon pendant un essai,
/// config de l'hôte en réseau, sinon la config choisie)
pub(crate) fn on_match_start() {
    let mut st = state();
    let mut fresh = false;
    let (label, values) = if st.testing {
        if st.draft.is_none() {
            let id = st.selected.clone();
            let values = overrides_of(&id).unwrap_or_default();
            st.draft = Some(values.clone());
            st.draft_base = id;
            fresh = true;
        }
        ("Brouillon du menu de debug".to_string(), st.draft.clone().unwrap_or_default())
    } else if let Some((name, values)) = &st.host {
        (format!("{name} (config de l'hôte)"), values.clone())
    } else {
        let id = st.selected.clone();
        match overrides_of(&id) {
            Ok(v) => (config_label_unlocked(&id), v),
            Err(e) => {
                warn!("Config {id} : {e} ; partie avec la config par défaut");
                (DEFAULT_CONFIG.to_string(), Overrides::new())
            }
        }
    };
    for w in apply_overrides(&values) {
        warn!("Config « {label} » : {w}");
    }
    if fresh {
        // (relues des réglages : un fichier écrit autrement paraîtrait modifié)
        st.base_values = snapshot();
    }
    info!("Partie jouée avec la config « {label} » ({} valeur(s) changée(s))", values.len());
    st.in_use = label;
}

// (même chose que `config_label`, sans reprendre le verrou)
fn config_label_unlocked(id: &str) -> String {
    if id.is_empty() {
        DEFAULT_CONFIG.into()
    } else {
        list_configs().into_iter().find(|(i, _)| i == id).map(|(_, n)| n).unwrap_or_else(|| id.to_string())
    }
}

// ───────────── Brouillon du menu de debug ─────────────

/// Une valeur vient de changer dans le menu : le brouillon suit
pub(crate) fn draft_changed() {
    let snap = snapshot();
    state().draft = Some(snap);
}

/// Config dont le brouillon est parti ("" = par défaut)
pub(crate) fn draft_base() -> String {
    state().draft_base.clone()
}

/// Le brouillon diffère-t-il de sa config de départ ?
pub(crate) fn draft_dirty() -> bool {
    let snap = snapshot();
    state().base_values != snap
}

/// Repart d'une config : appliquée tout de suite, elle devient le brouillon
pub(crate) fn load_into_draft(id: &str) -> Result<Vec<String>, String> {
    let values = overrides_of(id)?;
    let warnings = apply_overrides(&values);
    let snap = snapshot();
    let mut st = state();
    st.draft = Some(snap.clone());
    st.base_values = snap;
    st.draft_base = id.to_string();
    Ok(warnings)
}

/// Le brouillon vient d'être enregistré sous ce nom (ou sa config de départ
/// supprimée : "") : il en devient la base, avec ces valeurs
pub(crate) fn set_draft_base(id: &str, values: Overrides) {
    let mut st = state();
    st.draft_base = id.to_string();
    st.base_values = values;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une config rechargée s'enregistre à nouveau dans le même fichier,
    /// même si son nom affiché ne donne pas son nom de fichier
    #[test]
    fn une_config_rechargee_se_reenregistre() {
        let id = "essai_automatique_a_effacer";
        let path = format!("{CONFIGS_DIR}/{id}.json");
        std::fs::write(&path, ConfigFile::new("Mon essai ; à moi", Overrides::new()).to_json()).unwrap();
        forget_list();
        let mut values = load_config(id).unwrap().values;
        values.insert("FLAIL_TOW_TIME".into(), serde_json::json!(7.0));
        let saved = update_config(id, &values);
        let read = load_config(id);
        let _ = std::fs::remove_file(&path);
        forget_list();
        saved.unwrap();
        let read = read.unwrap();
        assert_eq!((read.name.as_str(), read.values), ("Mon essai ; à moi", values));
        assert!(update_config("", &Overrides::new()).is_err());
    }
}
