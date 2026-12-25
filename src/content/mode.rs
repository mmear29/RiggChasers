//! Contrat « mode » : un mode de jeu ou un événement = un fichier
//! `assets/modes/<id>.json`.
//!
//! Un mode choisit des RÈGLES (comment on gagne, vies, objets permis,
//! événements du camion), quelques RÉGLAGES de jeu (dégâts, soins) et peut
//! REMPLACER des assets (sons...). Il marche sur n'importe quel circuit et
//! n'importe quelle voiture : il ne connaît ni l'un ni l'autre.
//!
//! Règle d'intégrité : un mode ne touche jamais à la physique de conduite.
//! Les réglages possibles sont une liste fermée (`ModeTuning`) ; un fichier
//! qui essaie d'en changer un autre est refusé.

use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock, RwLock};

pub(crate) const MODE_FORMAT: &str = "ring_racers_mode";
pub(crate) const MODE_VERSION: u32 = 1;
pub(crate) const MODES_DIR: &str = "assets/modes";
pub(crate) const DEFAULT_MODE_ID: &str = "survie";

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct ModeDef {
    pub(crate) format: String,
    pub(crate) version: u32,
    pub(crate) id: String,
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) description: String,
    #[serde(default)]
    pub(crate) author: String,
    pub(crate) rules: ModeRules,
    #[serde(default)]
    pub(crate) tuning: ModeTuning,
    /// Assets remplacés pendant ce mode : chemin d'origine -> chemin de
    /// remplacement (dans assets/), par ex. "sounds/roquette_bang.ogg" ->
    /// "modes/feu_artifice/bang.ogg"
    #[serde(default)]
    pub(crate) assets: BTreeMap<String, String>,
}

/// Comment on gagne
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum WinRule {
    /// Le dernier joueur encore en vie gagne
    #[serde(rename = "dernier_debout")]
    LastStanding,
    /// Le premier à boucler `laps` tours gagne
    #[serde(rename = "tours")]
    Laps,
    /// Foot en équipes : la première à `goals` points gagne
    #[serde(rename = "buts")]
    Goals,
    /// Chariot en équipes : la première à faire faire `convoy_laps` tours au
    /// camion gagne
    #[serde(rename = "chariot")]
    Convoy,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct ModeRules {
    pub(crate) win: WinRule,
    /// Vies au départ (0 = illimitées)
    pub(crate) lives: u8,
    /// Tours à faire (règle "tours")
    #[serde(default)]
    pub(crate) laps: u32,
    /// Points à marquer (règle "buts")
    #[serde(default = "five")]
    pub(crate) goals: u32,
    /// Tours de piste à faire faire au camion (règle "chariot")
    #[serde(default = "three")]
    pub(crate) convoy_laps: f32,
    /// Objets reçus dans les zones vertes
    #[serde(default)]
    pub(crate) items: ItemRules,
    /// Les événements du camion (caisse, fumée, huile)
    #[serde(default = "yes")]
    pub(crate) truck_events: bool,
}

impl ModeRules {
    /// Se joue-t-il en deux équipes ?
    pub(crate) fn teams(&self) -> bool {
        matches!(self.win, WinRule::Goals | WinRule::Convoy)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct ItemRules {
    pub(crate) booster: bool,
    pub(crate) oil: bool,
    pub(crate) rocket: bool,
    /// (absente des modes écrits avant la mine : permise)
    #[serde(default = "yes")]
    pub(crate) mine: bool,
    /// (absent des modes écrits avant le bouclier : permis)
    #[serde(default = "yes")]
    pub(crate) shield: bool,
    /// (absente des modes écrits avant la fumée : permise)
    #[serde(default = "yes")]
    pub(crate) smoke: bool,
}

impl ItemRules {
    pub(crate) fn allows(&self, kind: ItemKind) -> bool {
        match kind {
            ItemKind::Booster => self.booster,
            ItemKind::Oil => self.oil,
            ItemKind::Rocket => self.rocket,
            ItemKind::Mine => self.mine,
            ItemKind::Shield => self.shield,
            ItemKind::Smoke => self.smoke,
            // (elle ne se reçoit pas : on la ramasse)
            ItemKind::Ball => false,
        }
    }
}

impl Default for ItemRules {
    fn default() -> Self {
        ItemRules { booster: true, oil: true, rocket: true, mine: true, shield: true, smoke: true }
    }
}

/// Les seuls réglages qu'un mode peut changer (jamais la conduite)
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(deny_unknown_fields, default)]
pub(crate) struct ModeTuning {
    /// Dégâts d'une roquette (PV)
    pub(crate) rocket_damage: i32,
    /// Multiplicateur de tous les dégâts reçus
    pub(crate) damage_mult: f32,
    /// PV rendus par seconde sur le plateau du camion
    pub(crate) heal_per_sec: f32,
}

impl Default for ModeTuning {
    fn default() -> Self {
        ModeTuning { rocket_damage: ROCKET_DAMAGE, damage_mult: 1.0, heal_per_sec: TRUCK_HEAL_PER_SEC }
    }
}

fn yes() -> bool {
    true
}

fn five() -> u32 {
    5
}

fn three() -> f32 {
    3.0
}

impl ModeDef {
    /// Réglages ramenés dans des limites raisonnables
    pub(crate) fn sanitized(mut self) -> Self {
        let t = &mut self.tuning;
        t.rocket_damage = t.rocket_damage.clamp(0, 100);
        t.damage_mult = t.damage_mult.clamp(0.0, 4.0);
        t.heal_per_sec = t.heal_per_sec.clamp(0.0, 50.0);
        if self.rules.win == WinRule::Laps {
            self.rules.laps = self.rules.laps.clamp(1, 99);
        }
        self.rules.goals = self.rules.goals.clamp(1, 50);
        self.rules.convoy_laps = self.rules.convoy_laps.clamp(0.1, 50.0);
        if self.rules.teams() {
            // (en équipes, personne n'est éliminé)
            self.rules.lives = 0;
        }
        // (un remplacement ne peut viser qu'un fichier du jeu, pas sortir du dossier)
        self.assets.retain(|from, to| !from.contains("..") && !to.contains("..") && !to.starts_with('/') && !to.contains(':'));
        self
    }

    /// Le texte affiché pour les règles
    pub(crate) fn summary(&self) -> String {
        let win = match self.rules.win {
            WinRule::LastStanding => "dernier en vie".to_string(),
            WinRule::Laps => format!("premier à {} tours", self.rules.laps),
            WinRule::Goals => format!("2 équipes, première à {} points", self.rules.goals),
            WinRule::Convoy => format!("2 équipes, {} tours de camion", decimal(self.rules.convoy_laps)),
        };
        let lives = if self.rules.lives == 0 { "vies illimitées".to_string() } else { format!("{} vies", self.rules.lives) };
        let i = &self.rules.items;
        let items: Vec<&str> = [(i.booster, "booster"), (i.oil, "huile"), (i.rocket, "roquette"), (i.mine, "mine"), (i.shield, "bouclier"), (i.smoke, "fumée")].iter().filter(|x| x.0).map(|x| x.1).collect();
        let items = if items.is_empty() { "sans objets".to_string() } else { items.join(", ") };
        format!("{win} · {lives} · {items}")
    }

    #[allow(dead_code)] // (servira à l'éditeur de voitures et de modes)
    pub(crate) fn to_json(&self) -> String {
        compact_arrays(&serde_json::to_string_pretty(self).unwrap_or_default())
    }
}

/// « 3 », « 2,5 »
pub(crate) fn decimal(v: f32) -> String {
    let t = format!("{v:.1}");
    t.strip_suffix(".0").map_or(t.replace('.', ","), String::from)
}

/// Les modes livrés avec le jeu
pub(crate) fn builtin_modes() -> Vec<ModeDef> {
    let new = |id: &str, name: &str, description: &str, rules: ModeRules, tuning: ModeTuning| ModeDef {
        format: MODE_FORMAT.into(),
        version: MODE_VERSION,
        id: id.into(),
        name: name.into(),
        description: description.into(),
        author: "Ring Racers".into(),
        rules,
        tuning,
        assets: BTreeMap::new(),
    };
    let all = ItemRules::default();
    vec![
        new(
            "survie",
            "Survie",
            "Trois vies. Le dernier joueur encore en vie gagne.",
            ModeRules { win: WinRule::LastStanding, lives: START_LIVES, laps: 0, items: all, truck_events: true, goals: five(), convoy_laps: three() },
            ModeTuning::default(),
        ),
        new(
            "course",
            "Course",
            "Le premier à boucler 5 tours gagne. Vies illimitées : on repart après chaque panne.",
            ModeRules { win: WinRule::Laps, lives: 0, laps: 5, items: all, truck_events: true, goals: five(), convoy_laps: three() },
            ModeTuning::default(),
        ),
        new(
            "course_pure",
            "Course pure",
            "5 tours, sans objets ni événements du camion : rien que le pilotage.",
            ModeRules {
                win: WinRule::Laps,
                lives: 0,
                laps: 5,
                items: ItemRules { booster: false, oil: false, rocket: false, mine: false, shield: false, smoke: false },
                truck_events: false,
                goals: five(),
                convoy_laps: three(),
            },
            ModeTuning::default(),
        ),
        new(
            "foot",
            "Foot",
            "En équipes. Ramasse la balle et garde-la une seconde sur le camion pour marquer. Tire-la pour faire une passe ; une explosion la fait lâcher.",
            ModeRules { win: WinRule::Goals, lives: 0, laps: 0, items: all, truck_events: true, goals: five(), convoy_laps: three() },
            ModeTuning::default(),
        ),
        new(
            "chariot",
            "Chariot",
            "En équipes. Le camion n'avance que si ton équipe est seule dessus ; le chemin fait remplit votre barre.",
            ModeRules { win: WinRule::Convoy, lives: 0, laps: 0, items: all, truck_events: false, goals: five(), convoy_laps: three() },
            ModeTuning::default(),
        ),
    ]
}

/// Charge les modes : ceux du jeu (remplacés par leur fichier s'il existe),
/// puis les autres fichiers du dossier, triés par nom
pub(crate) fn load_modes() -> (Vec<ModeDef>, Vec<String>) {
    let mut modes = builtin_modes();
    let mut errors = Vec::new();
    let mut extra = Vec::new();
    for (id, text) in read_json_dir(MODES_DIR) {
        match serde_json::from_str::<ModeDef>(&text) {
            Ok(m) if m.format == MODE_FORMAT => {
                let mut m = m.sanitized();
                m.id = id.clone();
                match modes.iter_mut().find(|b| b.id == id) {
                    Some(b) => *b = m,
                    None => extra.push(m),
                }
            }
            Ok(_) => errors.push(format!("{MODES_DIR}/{id}.json : ce n'est pas un mode")),
            Err(e) => errors.push(format!("{MODES_DIR}/{id}.json : {e}")),
        }
    }
    extra.sort_by(|a, b| a.id.cmp(&b.id));
    modes.extend(extra);
    (modes, errors)
}

static MODES: LazyLock<RwLock<Arc<Vec<ModeDef>>>> = LazyLock::new(|| {
    let (modes, errors) = load_modes();
    for e in errors {
        warn!("Mode ignoré : {e}");
    }
    RwLock::new(Arc::new(modes))
});

static ACTIVE: LazyLock<RwLock<Arc<ModeDef>>> =
    LazyLock::new(|| RwLock::new(Arc::new(modes().iter().find(|m| m.id == DEFAULT_MODE_ID).cloned().unwrap_or_else(|| builtin_modes().remove(0)))));

/// Relit les fichiers des modes (après en avoir enregistré un)
pub(crate) fn reload_modes() {
    let (list, errors) = load_modes();
    for e in errors {
        warn!("Mode ignoré : {e}");
    }
    let list = Arc::new(list);
    match MODES.write() {
        Ok(mut g) => *g = list,
        Err(e) => *e.into_inner() = list,
    }
}

/// Tous les modes disponibles
pub(crate) fn modes() -> Arc<Vec<ModeDef>> {
    MODES.read().map(|m| m.clone()).unwrap_or_else(|e| e.into_inner().clone())
}

/// Le mode de la partie en cours
pub(crate) fn active_mode() -> Arc<ModeDef> {
    ACTIVE.read().map(|m| m.clone()).unwrap_or_else(|e| e.into_inner().clone())
}

/// Change de mode (au lancement d'une partie)
pub(crate) fn set_active_mode(m: ModeDef) {
    let m = Arc::new(m);
    match ACTIVE.write() {
        Ok(mut g) => *g = m,
        Err(e) => *e.into_inner() = m,
    }
}

/// Chemin réel d'un asset pendant le mode en cours (remplacé ou non)
pub(crate) fn asset_path(path: &str) -> String {
    active_mode().assets.get(path).cloned().unwrap_or_else(|| path.to_string())
}

/// Mode choisi pour la prochaine partie (liste de l'écran de choix)
#[derive(Resource)]
pub(crate) struct ActiveModeId {
    pub(crate) id: String,
    /// Change à chaque nouveau mode appliqué (les assets remplacés sont alors rechargés)
    pub(crate) version: u64,
}

impl Default for ActiveModeId {
    fn default() -> Self {
        ActiveModeId { id: DEFAULT_MODE_ID.into(), version: 0 }
    }
}

impl ActiveModeId {
    /// Joue ce mode, venu d'ailleurs que notre liste (partie en réseau : le
    /// mode de l'hôte, déjà vérifié)
    pub(crate) fn apply(&mut self, m: ModeDef) {
        self.id = m.id.clone();
        if *active_mode() != m {
            set_active_mode(m);
            self.version += 1;
        }
    }

    /// Joue ce mode (s'il existe ; sinon on garde le mode actuel)
    pub(crate) fn set(&mut self, id: &str) {
        if let Some(m) = modes().iter().find(|m| m.id == id) {
            if *active_mode() != *m {
                set_active_mode(m.clone());
                self.version += 1;
            }
            self.id = id.to_string();
        }
    }
}
