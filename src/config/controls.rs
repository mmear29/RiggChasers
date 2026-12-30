//! Contrôles : clavier/souris ou manette, touches réassignables.
//!
//! Le jeu ne lit jamais une touche ou un bouton directement pour conduire : il
//! lit des ACTIONS (accélérer, freiner, utiliser l'objet...). Chaque action a
//! deux entrées au clavier/souris et deux sur la manette, réglables dans
//! Paramètres > Contrôles et gardées dans `saves/controles.json`.
//!
//! Manettes : Bevy les reconnaît par la base de correspondances SDL
//! (bibliothèque gilrs) et les présente toutes avec la même disposition :
//! quatre boutons (bas, droite, gauche, haut), deux gâchettes, deux sticks,
//! une croix... Une manette Xbox, PlayStation, Switch ou une manette générique
//! marchent donc avec le même code. Sous Windows, les manettes
//! PlayStation peuvent aussi être lues directement (config/playstation.rs). Seuls les NOMS affichés des boutons
//! changent selon la marque (A / Croix / B pour le bouton du bas).

use crate::*;
use bevy::input::gamepad::{GamepadConnection, GamepadConnectionEvent, GamepadRumbleIntensity, GamepadRumbleRequest};
use bevy::input::mouse::MouseWheel;
use crate::config::playstation::{DirectPad, PadRumble};
use serde::{Deserialize, Serialize};

const CONTROLS_FILE: &str = saves!("controles.json");

/// Ce que le joueur utilise pour jouer
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub(crate) enum InputDevice {
    #[default]
    KeyboardMouse,
    Gamepad,
}

/// Les actions réassignables
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Action {
    Accelerate,
    Brake,
    SteerLeft,
    SteerRight,
    Handbrake,
    Flip,
    UseItem,
    NextItem,
    PrevItem,
    CameraReset,
    Scores,
    // (les nouvelles actions s'ajoutent à la fin : les touches enregistrées
    // sont relues dans cet ordre)
    Lights,
    /// Lâcher la boule du fléau
    Detach,
    /// Jouer son emote (vehicle/emotes.rs) ; à la manette, un appui long
    Emote,
    /// Vue classique ou vue de haut (camera.rs)
    View,
}

pub(crate) const ACTIONS: [Action; 15] = [
    Action::Accelerate,
    Action::Brake,
    Action::SteerLeft,
    Action::SteerRight,
    Action::Handbrake,
    Action::Flip,
    Action::UseItem,
    Action::NextItem,
    Action::PrevItem,
    Action::CameraReset,
    Action::Scores,
    Action::Lights,
    Action::Detach,
    Action::Emote,
    Action::View,
];

impl Action {
    pub(crate) fn index(self) -> usize {
        ACTIONS.iter().position(|a| *a == self).unwrap_or(0)
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Action::Accelerate => "Accélérer",
            Action::Brake => "Freiner / reculer",
            Action::SteerLeft => "Tourner à gauche",
            Action::SteerRight => "Tourner à droite",
            Action::Handbrake => "Frein à main",
            Action::Flip => "Remettre sur roues",
            Action::UseItem => "Utiliser l'objet",
            Action::NextItem => "Objet suivant",
            Action::PrevItem => "Objet précédent",
            Action::CameraReset => "Recentrer la caméra",
            Action::Scores => "Scores (maintenir)",
            Action::Lights => "Phares",
            Action::Detach => "Lâcher le fléau",
            Action::Emote => "Emote (manette : long)",
            Action::View => "Changer de vue",
        }
    }
}

// ───────────── Entrées clavier / souris ─────────────

/// Une entrée du clavier ou de la souris
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum KbInput {
    Key(KeyCode),
    Mouse(MouseButton),
    WheelUp,
    WheelDown,
}

/// Touches qu'on peut assigner (et leur nom affiché). KeyCode = position
/// physique : la touche W d'un clavier QWERTY est le Z d'un AZERTY.
const KEYS: &[(KeyCode, &str)] = &[
    (KeyCode::KeyA, "Q"), (KeyCode::KeyB, "B"), (KeyCode::KeyC, "C"), (KeyCode::KeyD, "D"), (KeyCode::KeyE, "E"),
    (KeyCode::KeyF, "F"), (KeyCode::KeyG, "G"), (KeyCode::KeyH, "H"), (KeyCode::KeyI, "I"), (KeyCode::KeyJ, "J"),
    (KeyCode::KeyK, "K"), (KeyCode::KeyL, "L"), (KeyCode::KeyM, ","), (KeyCode::KeyN, "N"), (KeyCode::KeyO, "O"),
    (KeyCode::KeyP, "P"), (KeyCode::KeyQ, "A"), (KeyCode::KeyR, "R"), (KeyCode::KeyS, "S"), (KeyCode::KeyT, "T"),
    (KeyCode::KeyU, "U"), (KeyCode::KeyV, "V"), (KeyCode::KeyW, "Z"), (KeyCode::KeyX, "X"), (KeyCode::KeyY, "Y"),
    (KeyCode::KeyZ, "W"), (KeyCode::Semicolon, "M"),
    (KeyCode::Digit0, "0"), (KeyCode::Digit1, "1"), (KeyCode::Digit2, "2"), (KeyCode::Digit3, "3"), (KeyCode::Digit4, "4"),
    (KeyCode::Digit5, "5"), (KeyCode::Digit6, "6"), (KeyCode::Digit7, "7"), (KeyCode::Digit8, "8"), (KeyCode::Digit9, "9"),
    (KeyCode::ArrowUp, "Flèche haut"), (KeyCode::ArrowDown, "Flèche bas"), (KeyCode::ArrowLeft, "Flèche gauche"), (KeyCode::ArrowRight, "Flèche droite"),
    (KeyCode::Space, "Espace"), (KeyCode::Tab, "Tab"), (KeyCode::ShiftLeft, "Maj gauche"), (KeyCode::ShiftRight, "Maj droite"),
    (KeyCode::ControlLeft, "Ctrl gauche"), (KeyCode::ControlRight, "Ctrl droite"), (KeyCode::AltLeft, "Alt"), (KeyCode::AltRight, "Alt Gr"),
    (KeyCode::Enter, "Entrée"), (KeyCode::Backspace, "Retour arrière"), (KeyCode::CapsLock, "Verr. Maj"),
    (KeyCode::Numpad0, "Pavé 0"), (KeyCode::Numpad1, "Pavé 1"), (KeyCode::Numpad2, "Pavé 2"), (KeyCode::Numpad3, "Pavé 3"), (KeyCode::Numpad4, "Pavé 4"),
    (KeyCode::Numpad5, "Pavé 5"), (KeyCode::Numpad6, "Pavé 6"), (KeyCode::Numpad7, "Pavé 7"), (KeyCode::Numpad8, "Pavé 8"), (KeyCode::Numpad9, "Pavé 9"),
    (KeyCode::NumpadAdd, "Pavé +"), (KeyCode::NumpadSubtract, "Pavé -"), (KeyCode::NumpadEnter, "Pavé Entrée"),
    (KeyCode::Insert, "Inser"), (KeyCode::Delete, "Suppr"), (KeyCode::Home, "Début"), (KeyCode::End, "Fin"),
    (KeyCode::PageUp, "Page haut"), (KeyCode::PageDown, "Page bas"),
    (KeyCode::Comma, ";"), (KeyCode::Period, ":"), (KeyCode::Slash, "!"), (KeyCode::Quote, "ù"), (KeyCode::BracketLeft, "^"), (KeyCode::BracketRight, "$"),
    (KeyCode::Backslash, "*"), (KeyCode::Minus, ")"), (KeyCode::Equal, "="), (KeyCode::IntlBackslash, "<"),
];

const MOUSE: &[(MouseButton, &str, &str)] = &[
    (MouseButton::Left, "Left", "Clic gauche"),
    (MouseButton::Right, "Right", "Clic droit"),
    (MouseButton::Middle, "Middle", "Clic molette"),
    (MouseButton::Back, "Back", "Bouton souris 4"),
    (MouseButton::Forward, "Forward", "Bouton souris 5"),
];

impl KbInput {
    pub(crate) fn label(self) -> String {
        match self {
            KbInput::Key(k) => KEYS.iter().find(|(c, _)| *c == k).map(|(_, n)| n.to_string()).unwrap_or_else(|| format!("{k:?}")),
            KbInput::Mouse(m) => MOUSE.iter().find(|(b, _, _)| *b == m).map(|(_, _, n)| n.to_string()).unwrap_or_else(|| format!("{m:?}")),
            KbInput::WheelUp => "Molette haut".into(),
            KbInput::WheelDown => "Molette bas".into(),
        }
    }

    fn save(self) -> String {
        match self {
            KbInput::Key(k) => format!("{k:?}"),
            KbInput::Mouse(m) => format!("Souris{}", MOUSE.iter().find(|(b, _, _)| *b == m).map(|(_, s, _)| *s).unwrap_or("Left")),
            KbInput::WheelUp => "MoletteHaut".into(),
            KbInput::WheelDown => "MoletteBas".into(),
        }
    }

    fn load(s: &str) -> Option<KbInput> {
        match s {
            "MoletteHaut" => return Some(KbInput::WheelUp),
            "MoletteBas" => return Some(KbInput::WheelDown),
            _ => {}
        }
        if let Some(m) = s.strip_prefix("Souris") {
            return MOUSE.iter().find(|(_, n, _)| *n == m).map(|(b, _, _)| KbInput::Mouse(*b));
        }
        KEYS.iter().find(|(k, _)| format!("{k:?}") == s).map(|(k, _)| KbInput::Key(*k))
    }

    pub(crate) fn assignable_key(k: KeyCode) -> bool {
        KEYS.iter().any(|(c, _)| *c == k)
    }
}

// ───────────── Boutons de manette ─────────────

/// Boutons de manette qu'on peut assigner (disposition standard, par position)
const PAD_BUTTONS: &[(GamepadButton, &str)] = &[
    (GamepadButton::South, "South"),
    (GamepadButton::East, "East"),
    (GamepadButton::West, "West"),
    (GamepadButton::North, "North"),
    (GamepadButton::LeftTrigger, "LeftTrigger"),
    (GamepadButton::RightTrigger, "RightTrigger"),
    (GamepadButton::LeftTrigger2, "LeftTrigger2"),
    (GamepadButton::RightTrigger2, "RightTrigger2"),
    (GamepadButton::Select, "Select"),
    (GamepadButton::LeftThumb, "LeftThumb"),
    (GamepadButton::RightThumb, "RightThumb"),
    (GamepadButton::DPadUp, "DPadUp"),
    (GamepadButton::DPadDown, "DPadDown"),
    (GamepadButton::DPadLeft, "DPadLeft"),
    (GamepadButton::DPadRight, "DPadRight"),
];

/// Famille de manette, seulement pour nommer les boutons à l'écran
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum PadStyle {
    #[default]
    Xbox,
    PlayStation,
    Nintendo,
}

impl PadStyle {
    /// Devine la famille d'après le nom et le fabricant annoncés par la manette
    pub(crate) fn guess(name: &str, vendor: Option<u16>) -> PadStyle {
        let n = name.to_lowercase();
        if vendor == Some(0x054C) || ["dualsense", "dualshock", "playstation", "ps4", "ps5", "ps3", "sony"].iter().any(|w| n.contains(w)) {
            PadStyle::PlayStation
        } else if vendor == Some(0x057E) || ["nintendo", "pro controller", "switch", "joy-con"].iter().any(|w| n.contains(w)) {
            PadStyle::Nintendo
        } else {
            PadStyle::Xbox
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            PadStyle::Xbox => "Xbox (ou compatible)",
            PadStyle::PlayStation => "PlayStation",
            PadStyle::Nintendo => "Nintendo",
        }
    }

    /// Nom affiché d'un bouton
    pub(crate) fn button(self, b: GamepadButton) -> &'static str {
        use GamepadButton as B;
        match (self, b) {
            (PadStyle::PlayStation, B::South) => "Croix",
            (PadStyle::PlayStation, B::East) => "Rond",
            (PadStyle::PlayStation, B::West) => "Carré",
            (PadStyle::PlayStation, B::North) => "Triangle",
            (PadStyle::PlayStation, B::LeftTrigger) => "L1",
            (PadStyle::PlayStation, B::RightTrigger) => "R1",
            (PadStyle::PlayStation, B::LeftTrigger2) => "L2",
            (PadStyle::PlayStation, B::RightTrigger2) => "R2",
            (PadStyle::PlayStation, B::Select) => "Create",
            (PadStyle::PlayStation, B::Start) => "Options",
            (PadStyle::Nintendo, B::South) => "B",
            (PadStyle::Nintendo, B::East) => "A",
            (PadStyle::Nintendo, B::West) => "Y",
            (PadStyle::Nintendo, B::North) => "X",
            (PadStyle::Nintendo, B::LeftTrigger) => "L",
            (PadStyle::Nintendo, B::RightTrigger) => "R",
            (PadStyle::Nintendo, B::LeftTrigger2) => "ZL",
            (PadStyle::Nintendo, B::RightTrigger2) => "ZR",
            (PadStyle::Nintendo, B::Select) => "−",
            (PadStyle::Nintendo, B::Start) => "+",
            (_, B::South) => "A",
            (_, B::East) => "B",
            (_, B::West) => "X",
            (_, B::North) => "Y",
            (_, B::LeftTrigger) => "LB",
            (_, B::RightTrigger) => "RB",
            (_, B::LeftTrigger2) => "LT",
            (_, B::RightTrigger2) => "RT",
            (_, B::Select) => "Back / Vue",
            (_, B::Start) => "Start / Menu",
            (_, B::LeftThumb) => "Clic stick gauche",
            (_, B::RightThumb) => "Clic stick droit",
            (_, B::DPadUp) => "Croix haut",
            (_, B::DPadDown) => "Croix bas",
            (_, B::DPadLeft) => "Croix gauche",
            (_, B::DPadRight) => "Croix droite",
            _ => "?",
        }
    }
}

fn pad_save(b: GamepadButton) -> String {
    PAD_BUTTONS.iter().find(|(x, _)| *x == b).map(|(_, s)| s.to_string()).unwrap_or_default()
}

fn pad_load(s: &str) -> Option<GamepadButton> {
    PAD_BUTTONS.iter().find(|(_, n)| *n == s).map(|(b, _)| *b)
}

pub(crate) fn pad_assignable(b: GamepadButton) -> bool {
    PAD_BUTTONS.iter().any(|(x, _)| *x == b)
}

// ───────────── Réglages des contrôles ─────────────

/// Deux entrées par action, sur chaque appareil
pub(crate) type Slots<T> = [[Option<T>; 2]; ACTIONS.len()];

#[derive(Resource, Clone)]
pub(crate) struct Controls {
    pub(crate) device: InputDevice,
    pub(crate) keyboard: Slots<KbInput>,
    pub(crate) pad: Slots<GamepadButton>,
    /// Zone morte des sticks (0..0,5) : en dessous, le stick compte pour zéro
    pub(crate) deadzone: f32,
    /// Courbe de la direction (1 = linéaire ; plus haut = plus fin au centre)
    pub(crate) steer_curve: f32,
    /// Gâchettes : enfoncées au-delà de ce seuil (0..1)
    pub(crate) trigger_threshold: f32,
    pub(crate) rumble: bool,
    /// Force des vibrations (0..1)
    pub(crate) rumble_strength: f32,
    /// Vitesse de la caméra au stick droit
    pub(crate) camera_speed: f32,
    pub(crate) invert_camera_y: bool,
    /// Vue de haut, au lieu de la vue classique
    pub(crate) top_view: bool,
    /// Vue de haut : elle tourne avec la voiture, dont l'avant reste en haut
    pub(crate) top_turns: bool,
}

pub(crate) fn default_keyboard() -> Slots<KbInput> {
    use KbInput::*;
    use KeyCode as K;
    let mut s: Slots<KbInput> = Default::default();
    let mut set = |a: Action, x: Option<KbInput>, y: Option<KbInput>| s[a.index()] = [x, y];
    set(Action::Accelerate, Some(Key(K::KeyW)), Some(Key(K::ArrowUp)));
    set(Action::Brake, Some(Key(K::KeyS)), Some(Key(K::ArrowDown)));
    set(Action::SteerLeft, Some(Key(K::KeyA)), Some(Key(K::ArrowLeft)));
    set(Action::SteerRight, Some(Key(K::KeyD)), Some(Key(K::ArrowRight)));
    set(Action::Handbrake, Some(Key(K::Space)), None);
    set(Action::Flip, Some(Key(K::Space)), None);
    set(Action::UseItem, Some(Mouse(MouseButton::Left)), None);
    set(Action::NextItem, Some(WheelDown), None);
    set(Action::PrevItem, Some(WheelUp), None);
    set(Action::CameraReset, Some(Key(K::KeyC)), Some(Mouse(MouseButton::Middle)));
    set(Action::Scores, Some(Key(K::Tab)), None);
    set(Action::Lights, Some(Key(K::KeyL)), None);
    set(Action::Detach, Some(Mouse(MouseButton::Right)), None);
    set(Action::Emote, Some(Key(K::KeyE)), None);
    set(Action::View, Some(Key(K::KeyV)), None);
    s
}

pub(crate) fn default_pad() -> Slots<GamepadButton> {
    use GamepadButton as B;
    let mut s: Slots<GamepadButton> = Default::default();
    let mut set = |a: Action, x: Option<B>, y: Option<B>| s[a.index()] = [x, y];
    set(Action::Accelerate, Some(B::RightTrigger2), None);
    set(Action::Brake, Some(B::LeftTrigger2), None);
    set(Action::SteerLeft, Some(B::DPadLeft), None);
    set(Action::SteerRight, Some(B::DPadRight), None);
    set(Action::Handbrake, Some(B::East), None);
    set(Action::Flip, Some(B::North), None);
    set(Action::UseItem, Some(B::South), None);
    set(Action::NextItem, Some(B::RightTrigger), None);
    set(Action::PrevItem, Some(B::LeftTrigger), None);
    set(Action::CameraReset, Some(B::RightThumb), None);
    set(Action::Scores, Some(B::Select), None);
    set(Action::Lights, Some(B::DPadUp), None);
    set(Action::Detach, Some(B::LeftThumb), None);
    set(Action::Emote, Some(B::DPadLeft), None);
    set(Action::View, Some(B::DPadDown), None);
    s
}

impl Default for Controls {
    fn default() -> Self {
        Controls {
            device: InputDevice::KeyboardMouse,
            keyboard: default_keyboard(),
            pad: default_pad(),
            deadzone: 0.15,
            steer_curve: 1.5,
            trigger_threshold: 0.3,
            rumble: true,
            rumble_strength: 0.7,
            camera_speed: 1.0,
            invert_camera_y: false,
            top_view: false,
            top_turns: false,
        }
    }
}

/// Forme du fichier (entrées écrites en texte)
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct ControlsFile {
    device: InputDevice,
    clavier: Vec<[String; 2]>,
    manette: Vec<[String; 2]>,
    zone_morte: Option<f32>,
    courbe_direction: Option<f32>,
    seuil_gachettes: Option<f32>,
    vibrations: Option<bool>,
    force_vibrations: Option<f32>,
    vitesse_camera: Option<f32>,
    inverser_camera: Option<bool>,
    vue_de_haut: bool,
    vue_tourne: bool,
}

impl Controls {
    pub(crate) fn load() -> Controls {
        let mut c = Controls::default();
        let Ok(text) = std::fs::read_to_string(CONTROLS_FILE) else { return c };
        let Ok(f) = serde_json::from_str::<ControlsFile>(&text) else {
            warn!("{CONTROLS_FILE} illisible : contrôles par défaut");
            return c;
        };
        c.device = f.device;
        // (fichier d'avant une nouvelle action : elle garde sa touche par défaut)
        if f.clavier.len() <= ACTIONS.len() {
            for (i, pair) in f.clavier.iter().enumerate() {
                c.keyboard[i] = [KbInput::load(&pair[0]), KbInput::load(&pair[1])];
            }
        }
        if f.manette.len() <= ACTIONS.len() {
            for (i, pair) in f.manette.iter().enumerate() {
                c.pad[i] = [pad_load(&pair[0]), pad_load(&pair[1])];
            }
        }
        c.free_new_actions(f.clavier.len(), f.manette.len());
        let d = Controls::default();
        c.deadzone = f.zone_morte.unwrap_or(d.deadzone).clamp(0.0, 0.5);
        c.steer_curve = f.courbe_direction.unwrap_or(d.steer_curve).clamp(1.0, 3.0);
        c.trigger_threshold = f.seuil_gachettes.unwrap_or(d.trigger_threshold).clamp(0.05, 0.95);
        c.rumble = f.vibrations.unwrap_or(d.rumble);
        c.rumble_strength = f.force_vibrations.unwrap_or(d.rumble_strength).clamp(0.0, 1.0);
        c.camera_speed = f.vitesse_camera.unwrap_or(d.camera_speed).clamp(0.2, 3.0);
        c.invert_camera_y = f.inverser_camera.unwrap_or(d.invert_camera_y);
        (c.top_view, c.top_turns) = (f.vue_de_haut, f.vue_tourne);
        c
    }

    /// Fichier d'avant une nouvelle action (il n'en connaît que `keys` au
    /// clavier et `pads` à la manette) : sa touche d'office ne vole pas celle
    /// que le joueur a déjà donnée à une autre
    fn free_new_actions(&mut self, keys: usize, pads: usize) {
        for new in keys.max(1)..ACTIONS.len() {
            for slot in 0..2 {
                let taken = |x: &Option<KbInput>| x.is_some() && *x == self.keyboard[new][slot];
                if (0..keys).any(|old| self.keyboard[old].iter().any(taken) && !shared_ok(ACTIONS[old], ACTIONS[new])) {
                    self.keyboard[new][slot] = None;
                }
            }
        }
        for new in pads.max(1)..ACTIONS.len() {
            for slot in 0..2 {
                let taken = |x: &Option<GamepadButton>| x.is_some() && *x == self.pad[new][slot];
                if (0..pads).any(|old| self.pad[old].iter().any(taken) && !shared_on_pad(ACTIONS[old], ACTIONS[new])) {
                    self.pad[new][slot] = None;
                }
            }
        }
    }

    /// À la manette, l'emote est-elle sur un bouton qui sert aussi à tourner ?
    fn emote_shared(&self) -> bool {
        let steer = [Action::SteerLeft, Action::SteerRight].map(|a| self.pad[a.index()]).concat();
        self.pad[Action::Emote.index()].iter().flatten().any(|b| steer.contains(&Some(*b)))
    }

    pub(crate) fn save(&self) {
        let f = ControlsFile {
            device: self.device,
            clavier: self.keyboard.iter().map(|p| p.map(|x| x.map(|x| x.save()).unwrap_or_default())).collect(),
            manette: self.pad.iter().map(|p| p.map(|x| x.map(pad_save).unwrap_or_default())).collect(),
            zone_morte: Some(self.deadzone),
            courbe_direction: Some(self.steer_curve),
            seuil_gachettes: Some(self.trigger_threshold),
            vibrations: Some(self.rumble),
            force_vibrations: Some(self.rumble_strength),
            vitesse_camera: Some(self.camera_speed),
            inverser_camera: Some(self.invert_camera_y),
            vue_de_haut: self.top_view,
            vue_tourne: self.top_turns,
        };
        let _ = std::fs::create_dir_all(saves!(""));
        if let Err(e) = std::fs::write(CONTROLS_FILE, serde_json::to_string_pretty(&f).unwrap_or_default()) {
            warn!("{CONTROLS_FILE} : {e}");
        }
    }

    /// Assigne une entrée clavier/souris ; elle quitte les autres actions où
    /// elle servait déjà (sauf frein à main / remettre sur roues, qui
    /// partagent Espace)
    pub(crate) fn bind_keyboard(&mut self, action: Action, slot: usize, input: Option<KbInput>) {
        if let Some(x) = input {
            for (i, a) in ACTIONS.iter().enumerate() {
                if *a != action && !shared_ok(*a, action) {
                    for s in self.keyboard[i].iter_mut() {
                        if *s == Some(x) {
                            *s = None;
                        }
                    }
                }
            }
        }
        self.keyboard[action.index()][slot] = input;
    }

    pub(crate) fn bind_pad(&mut self, action: Action, slot: usize, input: Option<GamepadButton>) {
        if let Some(x) = input {
            for (i, a) in ACTIONS.iter().enumerate() {
                if *a != action && !shared_on_pad(*a, action) {
                    for s in self.pad[i].iter_mut() {
                        if *s == Some(x) {
                            *s = None;
                        }
                    }
                }
            }
        }
        self.pad[action.index()][slot] = input;
    }
}

/// Ces deux actions peuvent partager une entrée (Espace au clavier) : le frein
/// à main se tient, la remise sur roues ne sert que voiture retournée
fn shared_ok(a: Action, b: Action) -> bool {
    matches!((a, b), (Action::Handbrake, Action::Flip) | (Action::Flip, Action::Handbrake))
}

/// À la manette, l'emote (appui long) peut aussi partager la croix avec la
/// direction : elle ne part alors que voiture presque arrêtée
fn shared_on_pad(a: Action, b: Action) -> bool {
    let steers = |a: Action| matches!(a, Action::SteerLeft | Action::SteerRight);
    shared_ok(a, b) || a == Action::Emote && steers(b) || b == Action::Emote && steers(a)
}

// ───────────── Manette branchée ─────────────

/// La manette utilisée (la dernière branchée ou touchée)
#[derive(Resource, Default)]
pub(crate) struct ActivePad {
    pub(crate) entity: Option<Entity>,
    pub(crate) name: String,
    pub(crate) style: PadStyle,
    /// Nombre de manettes branchées
    pub(crate) count: usize,
}

/// Branchement / débranchement : une manette branchée devient l'appareil de
/// jeu ; plus aucune manette : retour au clavier et à la souris
pub(crate) fn track_gamepads(
    mut events: EventReader<GamepadConnectionEvent>,
    pads: Query<(Entity, &Gamepad, Option<&Name>)>,
    mut active: ResMut<ActivePad>,
    mut controls: ResMut<Controls>,
) {
    let mut gone = Vec::new();
    for ev in events.read() {
        match &ev.connection {
            GamepadConnection::Connected { name, vendor_id, .. } => {
                info!("Manette branchée : {name} (fabricant {vendor_id:04X?})");
                active.entity = Some(ev.gamepad);
                active.name = name.clone();
                active.style = PadStyle::guess(name, *vendor_id);
                controls.device = InputDevice::Gamepad;
            }
            GamepadConnection::Disconnected => {
                info!("Manette débranchée");
                gone.push(ev.gamepad);
            }
        }
    }
    let present: Vec<(Entity, String, Option<u16>)> = pads
        .iter()
        .filter(|(e, _, _)| !gone.contains(e))
        .map(|(e, g, n)| (e, n.map(|n| n.to_string()).unwrap_or_default(), g.vendor_id()))
        .collect();
    if active.count != present.len() {
        active.count = present.len();
    }
    // une autre manette dont on appuie un bouton devient la manette utilisée
    for (e, pad, name) in &pads {
        if Some(e) != active.entity && !gone.contains(&e) && pad.digital().get_just_pressed().next().is_some() {
            active.entity = Some(e);
            active.name = name.map(|n| n.to_string()).unwrap_or_default();
            active.style = PadStyle::guess(&active.name, pad.vendor_id());
        }
    }
    // la manette utilisée n'est plus là : une autre prend le relais, ou le clavier
    let valid = active.entity.is_some_and(|e| present.iter().any(|(p, _, _)| *p == e));
    if !valid {
        if let Some((e, name, vendor)) = present.first() {
            active.entity = Some(*e);
            active.style = PadStyle::guess(name, *vendor);
            active.name = name.clone();
        } else {
            if active.entity.is_some() {
                active.entity = None;
            }
            if controls.device == InputDevice::Gamepad {
                controls.device = InputDevice::KeyboardMouse;
            }
        }
    }
}

// ───────────── Actions de cette image ─────────────

/// L'état des actions pour cette image, quel que soit l'appareil
#[derive(Resource, Default)]
pub(crate) struct Actions {
    held: [bool; ACTIONS.len()],
    just: [bool; ACTIONS.len()],
    /// Direction : -1 (droite) .. 1 (gauche), analogique au stick
    pub(crate) steer: f32,
    /// Rotation de la caméra demandée au stick droit (x, y), -1..1
    pub(crate) camera: Vec2,
    /// Menus : bouton Start (ouvrir / fermer les paramètres)
    pub(crate) pad_menu: bool,
    /// Menus : bouton du bas (valider) et de droite (retour)
    pub(crate) pad_confirm: bool,
    pub(crate) pad_back: bool,
    /// Menus : direction choisie à la croix ou au stick (une fois, puis en répétition)
    pub(crate) pad_nav: IVec2,
    /// Répétition de cette direction : laquelle, et prochaine fois (s)
    repeat: (IVec2, f32),
    /// Bouton d'emote d'une manette : tenu depuis cet instant (s ; infini : déjà
    /// compté), et partagé avec la direction
    long_press: Option<f32>,
    pub(crate) emote_shared: bool,
}

/// Appui long de la manette (s)
const LONG_PRESS: f32 = 0.5;

impl Actions {
    pub(crate) fn held(&self, a: Action) -> bool {
        self.held[a.index()]
    }
    pub(crate) fn just(&self, a: Action) -> bool {
        self.just[a.index()]
    }
}

/// Stick avec zone morte et courbe
fn shape(v: f32, dead: f32, curve: f32) -> f32 {
    let a = v.abs();
    if a <= dead {
        return 0.0;
    }
    (((a - dead) / (1.0 - dead).max(0.01)).min(1.0)).powf(curve) * v.signum()
}

impl Actions {
    fn clear(&mut self) {
        *self = Actions { held: self.held, repeat: self.repeat, long_press: self.long_press, ..default() };
    }

    /// Clavier et souris (`scroll` : molette de cette image)
    pub(crate) fn read_keyboard(&mut self, keys: &ButtonInput<KeyCode>, mouse: &ButtonInput<MouseButton>, scroll: f32, controls: &Controls) {
        self.clear();
        self.held = [false; ACTIONS.len()];
        for (i, slots) in controls.keyboard.iter().enumerate() {
            for s in slots.iter().flatten() {
                let (h, j) = match s {
                    KbInput::Key(k) => (keys.pressed(*k), keys.just_pressed(*k)),
                    KbInput::Mouse(m) => (mouse.pressed(*m), mouse.just_pressed(*m)),
                    KbInput::WheelUp => (scroll > 0.0, scroll > 0.0),
                    KbInput::WheelDown => (scroll < 0.0, scroll < 0.0),
                };
                self.held[i] |= h;
                self.just[i] |= j;
            }
        }
        self.steer = self.held(Action::SteerLeft) as i32 as f32 - self.held(Action::SteerRight) as i32 as f32;
    }

    /// Une manette (absente : tout est relâché)
    /// L'emote à la manette : un appui long, qui ne compte qu'une fois
    fn hold_emote(&mut self, now: f32) {
        let e = Action::Emote.index();
        let since = self.held[e].then(|| self.long_press.unwrap_or(now));
        self.just[e] = since.is_some_and(|s| now - s >= LONG_PRESS);
        self.long_press = if self.just[e] { Some(f32::INFINITY) } else { since };
    }

    pub(crate) fn read_pad(&mut self, pad: Option<&Gamepad>, controls: &Controls, now: f32) {
        self.clear();
        let prev = std::mem::replace(&mut self.held, [false; ACTIONS.len()]);
        let Some(pad) = pad else {
            self.long_press = None;
            return;
        };
        let thr = controls.trigger_threshold;
        let down = |b: GamepadButton| pad.pressed(b) || pad.get(b).unwrap_or(0.0) >= thr;
        for (i, slots) in controls.pad.iter().enumerate() {
            let mut tapped = false;
            for b in slots.iter().flatten() {
                self.held[i] |= down(*b);
                // (appui et relâchement dans la même image : compte quand même)
                tapped |= pad.just_pressed(*b);
            }
            self.just[i] = (self.held[i] && !prev[i]) || tapped;
        }
        self.hold_emote(now);
        self.emote_shared = controls.emote_shared();
        let stick = shape(pad.get(GamepadAxis::LeftStickX).unwrap_or(0.0), controls.deadzone, controls.steer_curve);
        let digital = self.held(Action::SteerLeft) as i32 as f32 - self.held(Action::SteerRight) as i32 as f32;
        // (stick vers la droite = x positif = direction négative)
        self.steer = (digital - stick).clamp(-1.0, 1.0);
        let cx = shape(pad.get(GamepadAxis::RightStickX).unwrap_or(0.0), controls.deadzone, 1.0);
        let cy = shape(pad.get(GamepadAxis::RightStickY).unwrap_or(0.0), controls.deadzone, 1.0);
        self.camera = Vec2::new(cx, if controls.invert_camera_y { -cy } else { cy });
        self.pad_menu = pad.just_pressed(GamepadButton::Start);
        self.pad_confirm = pad.just_pressed(GamepadButton::South);
        self.pad_back = pad.just_pressed(GamepadButton::East);
        // navigation dans les menus : croix ou stick gauche, avec répétition
        let ls = pad.left_stick();
        let mut dir = IVec2::ZERO;
        if pad.pressed(GamepadButton::DPadUp) || ls.y > 0.6 {
            dir.y = 1;
        } else if pad.pressed(GamepadButton::DPadDown) || ls.y < -0.6 {
            dir.y = -1;
        } else if pad.pressed(GamepadButton::DPadLeft) || ls.x < -0.6 {
            dir.x = -1;
        } else if pad.pressed(GamepadButton::DPadRight) || ls.x > 0.6 {
            dir.x = 1;
        }
        // (un appui bref sur la croix compte même s'il est déjà relâché)
        let tap = [(GamepadButton::DPadUp, IVec2::Y), (GamepadButton::DPadDown, IVec2::NEG_Y), (GamepadButton::DPadLeft, IVec2::NEG_X), (GamepadButton::DPadRight, IVec2::X)]
            .into_iter()
            .find(|(b, _)| pad.just_pressed(*b))
            .map(|(_, d)| d);
        if let Some(d) = tap {
            self.pad_nav = d;
            self.repeat = (d, now + 0.35);
        } else if dir == IVec2::ZERO {
            self.repeat = (IVec2::ZERO, 0.0);
        } else if dir != self.repeat.0 {
            self.pad_nav = dir;
            self.repeat = (dir, now + 0.35);
        } else if now >= self.repeat.1 {
            self.pad_nav = dir;
            self.repeat.1 = now + 0.12;
        }
    }

    /// Menus : oublie les boutons de cette image
    pub(crate) fn forget_menu(&mut self) {
        (self.pad_menu, self.pad_confirm, self.pad_back, self.pad_nav) = (false, false, false, IVec2::ZERO);
    }

    /// Menus : ajoute les boutons d'une autre manette (multijoueur local)
    pub(crate) fn borrow_menu(&mut self, other: &Actions) {
        self.pad_menu |= other.pad_menu;
        self.pad_confirm |= other.pad_confirm;
        self.pad_back |= other.pad_back;
        if self.pad_nav == IVec2::ZERO {
            self.pad_nav = other.pad_nav;
        }
    }
}

/// Lit l'appareil choisi et remplit les actions
#[allow(clippy::too_many_arguments)]
pub(crate) fn read_actions(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: EventReader<MouseWheel>,
    pads: Query<&Gamepad>,
    active: Res<ActivePad>,
    controls: Res<Controls>,
    mut out: ResMut<Actions>,
    time: Res<Time<Real>>,
) {
    let scroll: f32 = wheel.read().map(|e| e.y).sum();
    match controls.device {
        InputDevice::KeyboardMouse => out.read_keyboard(&keys, &mouse, scroll, &controls),
        InputDevice::Gamepad => out.read_pad(active.entity.and_then(|e| pads.get(e).ok()), &controls, time.elapsed_secs()),
    }
}

// ───────────── Vibrations ─────────────

/// La voiture du joueur prend des dégâts : la manette vibre, d'autant plus
/// fort que le coup est gros
pub(crate) fn rumble_on_damage(
    controls: Res<Controls>,
    active: Res<ActivePad>,
    play: Res<LocalPlay>,
    direct: Query<(), With<DirectPad>>,
    cars: Query<(&Seat, &Health)>,
    mut last: Local<[Option<i32>; MAX_SEATS]>,
    mut rumble: EventWriter<GamepadRumbleRequest>,
    mut sony: EventWriter<PadRumble>,
) {
    for (n, last) in last.iter_mut().enumerate() {
        let hp = cars.iter().find(|(s, _)| s.0 as usize == n).map(|(_, h)| h.hp);
        let lost = last.zip(hp).map_or(0, |(l, hp)| l - hp);
        *last = hp;
        let controls = play.seats.get(n).map_or(&*controls, |s| &s.controls);
        if lost <= 0 || !controls.rumble {
            continue;
        }
        let pad = match play.seats.get(n) {
            Some(seat) => match seat.device {
                Some(LocalDevice::Pad(e)) => Some(e),
                _ => None,
            },
            None => active.entity.filter(|_| controls.device == InputDevice::Gamepad),
        };
        let Some(gamepad) = pad else { continue };
        let k = (lost as f32 / 20.0).clamp(0.2, 1.0) * controls.rumble_strength;
        let (strong, weak) = (k, (k * 1.3).min(1.0));
        let duration = Duration::from_millis((120.0 + 280.0 * k) as u64);
        // les manettes PlayStation ont leur propre système, les autres celui de Bevy
        sony.send(PadRumble { gamepad, duration, strong, weak });
        if !direct.contains(gamepad) {
            rumble.send(GamepadRumbleRequest::Add {
                gamepad,
                duration,
                intensity: GamepadRumbleIntensity { strong_motor: strong, weak_motor: weak },
            });
        }
    }
}

// ───────────── Réassignation ─────────────

/// On attend la nouvelle entrée d'une action (Paramètres > Contrôles)
#[derive(Resource, Default)]
pub(crate) struct Rebinding {
    /// (manette ?, action, case 0 ou 1)
    pub(crate) waiting: Option<(bool, Action, usize)>,
    /// Tout a été relâché depuis le clic : on peut écouter
    armed: bool,
    started: f32,
    /// On attendait encore au début de cette image (la touche qui termine
    /// l'attente ne doit rien faire d'autre)
    busy: bool,
}

impl Rebinding {
    pub(crate) fn busy(&self) -> bool {
        self.busy || self.waiting.is_some()
    }

    pub(crate) fn start(&mut self, pad: bool, action: Action, slot: usize, now: f32) {
        self.waiting = Some((pad, action, slot));
        self.armed = false;
        self.started = now;
    }
}

/// Capture la prochaine touche / le prochain bouton. Échap annule,
/// Retour arrière ou Suppr effacent la case ; 6 s sans rien : annulé.
#[allow(clippy::too_many_arguments)]
pub(crate) fn capture_rebinding(
    mut rebinding: ResMut<Rebinding>,
    mut controls: ResMut<Controls>,
    mut play: ResMut<LocalPlay>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: EventReader<MouseWheel>,
    pads: Query<&Gamepad>,
    active: Res<ActivePad>,
    time: Res<Time<Real>>,
) {
    let scroll: f32 = wheel.read().map(|e| e.y).sum();
    let waiting = rebinding.waiting.is_some();
    if rebinding.busy != waiting {
        rebinding.bypass_change_detection().busy = waiting;
    }
    let Some((pad, action, slot)) = rebinding.waiting else { return };
    let now = time.elapsed_secs();
    if now - rebinding.started > 6.0 || keys.just_pressed(KeyCode::Escape) {
        rebinding.waiting = None;
        return;
    }
    if !pad && (keys.just_pressed(KeyCode::Backspace) || keys.just_pressed(KeyCode::Delete)) {
        play.edit_controls(&mut controls, |c| c.bind_keyboard(action, slot, None));
        rebinding.waiting = None;
        return;
    }
    let own = match play.editing() {
        Some(seat) => match seat.device {
            Some(LocalDevice::Pad(e)) => Some(e),
            _ => None,
        },
        None => active.entity,
    };
    let gp = own.and_then(|e| pads.get(e).ok());
    if pad && gp.is_some_and(|g| g.just_pressed(GamepadButton::Start)) {
        rebinding.waiting = None;
        return;
    }
    // on attend que tout soit relâché (le clic ou le bouton qui a lancé l'attente)
    if !rebinding.armed {
        let busy = mouse.get_pressed().next().is_some() || keys.get_pressed().next().is_some() || gp.is_some_and(|g| g.digital().get_pressed().next().is_some());
        if !busy {
            rebinding.bypass_change_detection().armed = true;
        }
        return;
    }
    if pad {
        if keys.just_pressed(KeyCode::Backspace) || keys.just_pressed(KeyCode::Delete) {
            play.edit_controls(&mut controls, |c| c.bind_pad(action, slot, None));
        } else if let Some(b) = gp.and_then(|g| g.digital().get_just_pressed().copied().find(|b| pad_assignable(*b))) {
            play.edit_controls(&mut controls, |c| c.bind_pad(action, slot, Some(b)));
        } else {
            return;
        }
    } else {
        let input = keys
            .get_just_pressed()
            .copied()
            .find(|k| KbInput::assignable_key(*k))
            .map(KbInput::Key)
            .or_else(|| mouse.get_just_pressed().next().map(|m| KbInput::Mouse(*m)))
            .or(if scroll > 0.0 {
                Some(KbInput::WheelUp)
            } else if scroll < 0.0 {
                Some(KbInput::WheelDown)
            } else {
                None
            });
        let Some(input) = input else { return };
        play.edit_controls(&mut controls, |c| c.bind_keyboard(action, slot, Some(input)));
    }
    rebinding.waiting = None;
}

pub(crate) struct ControlsPlugin;

impl Plugin for ControlsPlugin {
    fn build(&self, app: &mut App) {
        let controls = Controls::load();
        // BANC_VUE=haut : vue de haut pour tout le monde (tourne : elle suit la voiture)
        #[cfg(feature = "banc")]
        let view = crate::banc::env_or("BANC_VUE", String::new());
        #[cfg(feature = "banc")]
        let controls = Controls { top_view: matches!(view.as_str(), "haut" | "tourne"), top_turns: view == "tourne", ..controls };
        app.insert_resource(controls)
            .init_resource::<ActivePad>()
            .init_resource::<Actions>()
            .init_resource::<Rebinding>()
            .add_event::<PadRumble>()
            // (après la lecture du clavier, de la souris et des manettes)
            .add_systems(
                PreUpdate,
                (track_gamepads, read_actions, capture_rebinding)
                    .chain()
                    .after(bevy::input::InputSystem)
                    .after(crate::ui::debug_menu::debug_menu_input_guard),
            )
            .add_systems(Update, rumble_on_damage);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// À la manette, l'emote part une seule fois, au bout d'une demi-seconde
    #[test]
    fn the_emote_wants_a_long_press() {
        let (mut a, e) = (Actions::default(), Action::Emote.index());
        let mut fired = Vec::new();
        for k in 0..200 {
            // (tenu 0,3 s, lâché, puis tenu 1,5 s)
            a.held[e] = (10..28).contains(&k) || (60..150).contains(&k);
            a.hold_emote(k as f32 / 60.0);
            if a.just[e] {
                fired.push(k);
            }
            a.clear();
        }
        assert_eq!(fired, [90]);
    }

    /// La croix gauche garde la direction ; ailleurs, une touche n'a qu'un rôle
    #[test]
    fn the_emote_shares_only_the_steering_cross() {
        let mut c = Controls::default();
        assert!(c.emote_shared());
        assert!(c.pad[Action::SteerLeft.index()].contains(&Some(GamepadButton::DPadLeft)));
        // (un ancien fichier où E et la croix gauche servent déjà à autre chose)
        let (old, e) = (Action::Emote.index(), Action::Emote.index());
        c.keyboard[Action::Handbrake.index()][1] = Some(KbInput::Key(KeyCode::KeyE));
        c.pad[Action::Handbrake.index()][1] = Some(GamepadButton::DPadLeft);
        c.free_new_actions(old, old);
        assert_eq!((c.keyboard[e][0], c.pad[e][0]), (None, None));
        assert_eq!(c.keyboard[Action::Handbrake.index()][1], Some(KbInput::Key(KeyCode::KeyE)));
        // (un fichier d'avant, sans rien de spécial : E sert à l'emote)
        let mut d = Controls::default();
        d.free_new_actions(old, old);
        assert!(d.keyboard[e][0].is_some() && d.pad[e][0].is_some());
    }
}
