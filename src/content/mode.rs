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
    /// Le premier à passer `hold_time` secondes sur le camion gagne
    #[serde(rename = "temps_camion")]
    TruckTime,
    /// Patate chaude : elle passe d'une voiture à l'autre au contact ; celui
    /// qui la porte quand elle explose est éliminé. Le dernier gagne
    #[serde(rename = "patate")]
    Potato,
    /// Baril d'essence : accélérer vide le réservoir (`tank` secondes) ; le
    /// baril le remplit à la station. Le dernier qui a de l'essence gagne
    #[serde(rename = "baril")]
    Barrel,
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
    /// Secondes à passer sur le camion (règle "temps_camion")
    #[serde(default = "hold_time")]
    pub(crate) hold_time: f32,
    /// Secondes avant que la patate explose (règle "patate")
    #[serde(default = "fuse")]
    pub(crate) fuse: f32,
    /// Secondes d'accélérateur dans un plein (règle "baril")
    #[serde(default = "tank")]
    pub(crate) tank: f32,
    /// En deux équipes (règles "temps_camion", "patate" et "baril" ; foot et
    /// chariot le sont toujours)
    #[serde(default)]
    pub(crate) by_team: bool,
    /// Manches au plus : 1, 3, 5 ou 7. Le premier à en gagner la majorité
    /// remporte la partie
    #[serde(default = "one")]
    pub(crate) rounds: u8,
    /// Objets reçus dans les zones vertes
    #[serde(default)]
    pub(crate) items: ItemRules,
    /// Boutique (Survie 2, voir `shop`) : les voxels se vendent sur le camion,
    /// et l'or achète des modificateurs à la station
    #[serde(default)]
    pub(crate) shop: bool,
    /// Les événements du camion (caisse, fumée, huile, invisible)
    #[serde(default = "yes")]
    pub(crate) truck_events: bool,
}

impl ModeRules {
    /// Se joue-t-il en deux équipes ?
    pub(crate) fn teams(&self) -> bool {
        matches!(self.win, WinRule::Goals | WinRule::Convoy) || self.by_team && self.win.optional_teams()
    }

    /// La partie est arbitrée par l'hôte (`teams`) : modes en équipes, à
    /// jauges, ou en plusieurs manches. Sinon chacun voit la fin tout seul
    /// (`game_flow`).
    pub(crate) fn refereed(&self) -> bool {
        self.rounds > 1 || !matches!(self.win, WinRule::Laps | WinRule::LastStanding)
    }

    /// Manches à gagner pour remporter la partie
    pub(crate) fn rounds_to_win(&self) -> u8 {
        self.rounds / 2 + 1
    }

    /// Règles d'origine d'une façon de gagner
    fn new(win: WinRule, items: ItemRules) -> Self {
        ModeRules {
            win,
            lives: 0,
            laps: 0,
            goals: five(),
            convoy_laps: three(),
            hold_time: hold_time(),
            fuse: fuse(),
            tank: tank(),
            by_team: false,
            rounds: 1,
            items,
            shop: false,
            truck_events: true,
        }
    }
}

impl WinRule {
    /// Se joue chacun pour soi ou en équipes, au choix
    pub(crate) fn optional_teams(self) -> bool {
        matches!(self, WinRule::TruckTime | WinRule::Potato | WinRule::Barrel)
    }
}

/// Nombres de manches proposés
pub(crate) const ROUNDS: [u8; 4] = [1, 3, 5, 7];

pub(crate) fn rounds_label(rounds: u8) -> String {
    if rounds <= 1 { "1 manche (BO1)".into() } else { format!("{rounds} manches (BO{rounds})") }
}

/// Choix faits dans les menus par-dessus le mode (rien : ce que dit le mode)
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(crate) struct MatchOptions {
    pub(crate) rounds: Option<u8>,
    pub(crate) by_team: Option<bool>,
}

static OPTIONS: RwLock<MatchOptions> = RwLock::new(MatchOptions { rounds: None, by_team: None });

pub(crate) fn match_options() -> MatchOptions {
    OPTIONS.read().map(|o| *o).unwrap_or_else(|e| *e.into_inner())
}

pub(crate) fn set_match_options(o: MatchOptions) {
    match OPTIONS.write() {
        Ok(mut g) => *g = o,
        Err(e) => *e.into_inner() = o,
    }
}

/// Le mode de la liste, avec les manches et les équipes choisies dans les menus
pub(crate) fn mode_to_play(id: &str) -> Option<ModeDef> {
    let mut m = modes().iter().find(|m| m.id == id).cloned()?;
    let o = match_options();
    m.rules.rounds = o.rounds.unwrap_or(m.rules.rounds);
    m.rules.by_team = o.by_team.unwrap_or(m.rules.by_team);
    Some(m.sanitized())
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
    /// (absent des modes écrits avant le fléau : permis)
    #[serde(default = "yes")]
    pub(crate) flail: bool,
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
            ItemKind::Flail => self.flail,
            // (elle ne se reçoit pas : on la ramasse)
            ItemKind::Ball => false,
        }
    }
}

impl Default for ItemRules {
    fn default() -> Self {
        ItemRules { booster: true, oil: true, rocket: true, mine: true, shield: true, smoke: true, flail: true }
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

fn one() -> u8 {
    1
}

fn hold_time() -> f32 {
    45.0
}

fn fuse() -> f32 {
    25.0
}

fn tank() -> f32 {
    180.0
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
        self.rules.hold_time = self.rules.hold_time.clamp(3.0, 600.0);
        self.rules.fuse = self.rules.fuse.clamp(5.0, 120.0);
        self.rules.tank = self.rules.tank.clamp(10.0, 1200.0);
        self.rules.rounds = ROUNDS.into_iter().find(|r| *r >= self.rules.rounds).unwrap_or(7);
        self.rules.by_team &= self.rules.win.optional_teams();
        if !matches!(self.rules.win, WinRule::Laps | WinRule::LastStanding) {
            // (la jauge ou l'équipe décide, jamais les vies)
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
            WinRule::TruckTime => format!("{:.0} s à passer sur le camion", self.rules.hold_time),
            WinRule::Potato => format!("la patate explose après {:.0} s", self.rules.fuse),
            WinRule::Barrel => format!("un plein = {:.0} s d'accélérateur", self.rules.tank),
        };
        let win = if self.rules.by_team { format!("2 équipes, {win}") } else { win };
        let win = if self.rules.rounds > 1 { format!("{win} · {}", rounds_label(self.rules.rounds)) } else { win };
        let lives = if self.rules.lives == 0 { "vies illimitées".to_string() } else { format!("{} vies", self.rules.lives) };
        let i = &self.rules.items;
        let items: Vec<&str> = [(i.booster, "booster"), (i.oil, "huile"), (i.rocket, "roquette"), (i.mine, "mine"), (i.shield, "bouclier"), (i.smoke, "fumée"), (i.flail, "fléau")].iter().filter(|x| x.0).map(|x| x.1).collect();
        let items = if items.is_empty() { "sans objets".to_string() } else { items.join(", ") };
        let shop = if self.rules.shop { " · boutique à la station" } else { "" };
        format!("{win} · {lives} · {items}{shop}")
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
    let none = ItemRules { booster: false, oil: false, rocket: false, mine: false, shield: false, smoke: false, flail: false };
    vec![
        new(
            "survie",
            "Survie",
            "Trois vies. Le dernier joueur encore en vie gagne.",
            ModeRules { lives: START_LIVES, ..ModeRules::new(WinRule::LastStanding, all) },
            ModeTuning::default(),
        ),
        new(
            "survie_2",
            "Survie 2",
            "Tiens une seconde sur le camion en zone rouge : tous tes voxels se vendent, en PV et en or. À la station, choisis des modificateurs. Le dernier en vie gagne.",
            ModeRules { lives: START_LIVES, shop: true, ..ModeRules::new(WinRule::LastStanding, all) },
            ModeTuning::default(),
        ),
        new(
            "course",
            "Course",
            "Le premier à boucler 5 tours gagne. Vies illimitées : on repart après chaque panne.",
            ModeRules { laps: 5, ..ModeRules::new(WinRule::Laps, all) },
            ModeTuning::default(),
        ),
        new(
            "course_pure",
            "Course pure",
            "5 tours, sans objets ni événements du camion : rien que le pilotage.",
            ModeRules { laps: 5, truck_events: false, ..ModeRules::new(WinRule::Laps, none) },
            ModeTuning::default(),
        ),
        new(
            "foot",
            "Foot",
            "En équipes. Ramasse la balle et garde-la une seconde sur le camion pour marquer. Tire-la pour faire une passe ; une explosion la fait lâcher.",
            ModeRules::new(WinRule::Goals, all),
            ModeTuning::default(),
        ),
        new(
            "chariot",
            "Chariot",
            "En équipes. Le camion n'avance que si ton équipe est seule dessus ; le chemin fait remplit votre barre.",
            ModeRules { truck_events: false, ..ModeRules::new(WinRule::Convoy, all) },
            ModeTuning::default(),
        ),
        new(
            "temps_camion",
            "Maître du camion",
            "Chaque seconde passée sur le camion remplit ta barre. Le premier à la remplir gagne : monte, et pousse les autres dehors.",
            ModeRules::new(WinRule::TruckTime, all),
            ModeTuning::default(),
        ),
        new(
            "patate",
            "Patate chaude",
            "Une patate tombe sur une voiture. Touche quelqu'un pour la lui refiler avant qu'elle explose : celui qui la porte est éliminé. Le dernier gagne.",
            ModeRules::new(WinRule::Potato, all),
            ModeTuning::default(),
        ),
        new(
            "baril",
            "Baril d'essence",
            "Accélérer vide ton réservoir. Attrape le baril et gare-toi une seconde dans une station pour faire le plein. Le dernier qui a de l'essence gagne.",
            ModeRules::new(WinRule::Barrel, all),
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
        if let Some(m) = mode_to_play(id) {
            if *active_mode() != m {
                set_active_mode(m);
                self.version += 1;
            }
            self.id = id.to_string();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manches_et_modes() {
        let mut m = builtin_modes().remove(0);
        for (asked, rounds, wins) in [(0, 1, 1), (2, 3, 2), (5, 5, 3), (9, 7, 4)] {
            m.rules.rounds = asked;
            m = m.sanitized();
            assert_eq!((m.rules.rounds, m.rules.rounds_to_win()), (rounds, wins));
        }
        // survie en plusieurs manches : arbitrée, et on garde ses vies
        assert!(m.rules.refereed() && m.rules.lives == START_LIVES && !m.rules.teams());
        // un mode écrit avant tout ça s'ouvre encore
        let old: ModeRules = serde_json::from_str(r#"{"win":"tours","lives":0,"laps":3}"#).unwrap();
        assert!(old.rounds == 1 && !old.refereed() && old.items.flail);
    }
}
