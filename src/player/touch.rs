//! Commandes tactiles (téléphone), écran couché ou debout. Conduite : elles se
//! présentent au jeu comme une manette, tout le reste ne voit pas la
//! différence. La roue des objets et la caméra passent par `TouchState`.
//! Le dessin est dans `ui/touch_hud.rs`, le clavier dans `ui/touch_keys.rs`.
//! Absentes du jeu sur PC ; le banc d'essai les montre avec `BANC_TACTILE=1`
//! (`BANC_CLICS` : des doigts).

use crate::config::playstation::DirectPad;
use crate::ui::race_hud::shown_items;
use crate::*;
use bevy::input::gamepad::{GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent, RawGamepadButtonChangedEvent, RawGamepadEvent};
use bevy::window::PrimaryWindow;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

/// Joue-t-on avec les doigts ?
pub(crate) fn touch_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| cfg!(target_os = "android") || (cfg!(feature = "banc") && std::env::var("BANC_TACTILE").is_ok_and(|v| v == "1")))
}

/// L'éditeur de circuit sur téléphone : retiré pour l'instant (demande de
/// l'auteur). `true` le remet dans le menu, rien d'autre à changer.
const PHONE_EDITOR: bool = false;

/// L'éditeur est-il proposé dans le menu ?
pub(crate) fn editor_on() -> bool {
    PHONE_EDITOR || !touch_on()
}

/// 0 : pas d'écran tactile ; 1 : écran couché ; 2 : écran debout
static WAY: AtomicU8 = AtomicU8::new(0);

/// Écran tactile tenu debout (la course est dans une « console »)
pub(crate) fn touch_portrait() -> bool {
    WAY.load(Ordering::Relaxed) == 2
}

/// Écran tactile tenu couché
pub(crate) fn touch_landscape() -> bool {
    WAY.load(Ordering::Relaxed) == 1
}

/// Le petit côté de l'écran compte pour autant de points, dans les menus et le
/// HUD : ils tiennent en 1280 x 720
const SHORT_SIDE: f32 = 720.0;
/// Écran debout : les menus y ont de gros boutons, presque aussi larges que lui
const UPRIGHT: f32 = 480.0;
/// (l'éditeur, lui, a besoin de place)
const WIDE_PAGE: f32 = 1240.0;

/// L'écran d'un téléphone a beaucoup de points, très petits : on les compte
/// autrement, pour que textes et boutons aient la bonne taille. Suit aussi le
/// téléphone quand on le tourne.
fn fit_screen(mut windows: Query<&mut Window, With<PrimaryWindow>>, screen: Res<State<AppState>>) {
    for mut w in &mut windows {
        let (x, y) = (w.resolution.physical_width() as f32, w.resolution.physical_height() as f32);
        if x.min(y) < 16.0 {
            continue;
        }
        let upright = y > x;
        WAY.store(1 + upright as u8, Ordering::Relaxed);
        // (fenêtre du banc d'essai : garder sa taille, sinon elle rétrécit sans fin)
        if !cfg!(target_os = "android") {
            continue;
        }
        let points = match screen.get() {
            AppState::Editor if upright => WIDE_PAGE,
            AppState::Playing => SHORT_SIDE,
            _ if upright => UPRIGHT,
            _ => SHORT_SIDE,
        };
        let scale = x.min(y) / points;
        if w.resolution.scale_factor_override() != Some(scale) {
            w.resolution.set_scale_factor_override(Some(scale));
        }
    }
}

// ───────────── Où est quoi ─────────────

/// Un petit bouton
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Small {
    Pause,
    /// Remettre la voiture sur ses roues
    Wheels,
    /// Remettre la caméra derrière la voiture
    View,
    Chat,
    Emote,
}

/// Le croissant DÉRAPE, autour du compteur : rayon (milieu), épaisseur, angles
/// (radians, 0 à droite, puis vers le bas)
#[derive(Clone, Copy)]
pub(crate) struct Crescent {
    pub(crate) radius: f32,
    pub(crate) thick: f32,
    pub(crate) from: f32,
    pub(crate) to: f32,
}

/// Place des commandes, en points de la maquette tactile : 720 de haut écran
/// couché, 412 x 915 écran debout
#[derive(Clone, Copy)]
pub(crate) struct TouchLayout {
    pub(crate) portrait: bool,
    /// Point de la fenêtre -> maquette
    pub(crate) origin: Vec2,
    pub(crate) s: f32,
    /// Taille de la maquette
    pub(crate) size: Vec2,
    pub(crate) stick: (Vec2, f32),
    /// Compteur : centre, rayon ; et le bouton GAS au milieu
    pub(crate) dial: (Vec2, f32),
    pub(crate) gas: f32,
    pub(crate) drift: Crescent,
    pub(crate) brake: (Vec2, f32),
    pub(crate) wheel: Rect,
    /// Petits boutons : milieu, taille
    pub(crate) small: [(Small, Vec2, Vec2); 5],
}

/// Écran debout : l'image du jeu dans la console (maquette)
pub(crate) const PICTURE: Rect = Rect { min: Vec2::new(24.0, 60.0), max: Vec2::new(388.0, 426.0) };
/// Hauteur d'une case de la roue des objets, par rapport à la roue
pub(crate) const WHEEL_ROW: f32 = 0.42;

impl TouchLayout {
    pub(crate) fn new(window: Vec2) -> Self {
        let v = Vec2::new;
        if window.y > window.x {
            let size = v(412.0, 915.0);
            let s = (window / size).min_element();
            return TouchLayout {
                portrait: true,
                origin: (window - size * s) * 0.5,
                s,
                size,
                stick: (v(86.0, 695.0), 77.0),
                dial: (v(328.0, 719.0), 79.0),
                gas: 50.0,
                drift: Crescent { radius: 103.0, thick: 42.0, from: 55f32.to_radians(), to: 139f32.to_radians() },
                brake: (v(281.0, 614.0), 29.0),
                wheel: Rect::from_center_size(v(207.0, 676.0), v(76.0, 160.0)),
                small: [
                    (Small::Pause, v(47.0, 37.0), v(42.0, 32.0)),
                    (Small::View, v(38.0, 846.0), v(40.0, 15.0)),
                    (Small::Wheels, v(93.0, 846.0), v(40.0, 15.0)),
                    (Small::Chat, v(148.0, 846.0), v(40.0, 15.0)),
                    // (de l'autre côté de la bande de la coque, où son nom se lit)
                    (Small::Emote, v(264.0, 848.0), v(40.0, 15.0)),
                ],
            };
        }
        let s = window.y / 720.0;
        let size = window / s;
        // (réglage « Taille des boutons » : ils grandissent depuis leur coin)
        let k = TOUCH_SIZE.get();
        let right = |x: f32, y: f32| v(size.x - x * k, size.y - y * k);
        let left = |x: f32, y: f32| v(x * k, size.y - y * k);
        TouchLayout {
            portrait: false,
            origin: Vec2::ZERO,
            s,
            size,
            stick: (left(175.0, 165.0), 118.0 * k),
            dial: (right(188.0, 190.0), 112.0 * k),
            gas: 74.0 * k,
            drift: Crescent { radius: 144.0 * k, thick: 54.0 * k, from: 0f32.to_radians(), to: 100f32.to_radians() },
            brake: (right(368.0, 105.0), 54.0 * k),
            wheel: Rect::from_corners(v(size.x - 150.0, 218.0), v(size.x - 24.0, (size.y - 312.0 * k).max(300.0))),
            small: [
                (Small::Pause, v(52.0, 48.0), v(66.0, 54.0)),
                (Small::Wheels, left(92.0, 326.0), v(118.0, 42.0)),
                (Small::View, left(222.0, 326.0), v(104.0, 42.0)),
                (Small::Chat, v(66.0, 306.0), v(92.0, 42.0)),
                (Small::Emote, left(350.0, 326.0), v(116.0, 42.0)),
            ],
        }
    }

    /// Point de la fenêtre -> maquette
    pub(crate) fn from_window(&self, p: Vec2) -> Vec2 {
        (p - self.origin) / self.s
    }

    /// L'image du jeu, en points de la fenêtre (tout l'écran s'il est couché)
    pub(crate) fn picture(&self) -> Rect {
        let r = if self.portrait { PICTURE } else { Rect::from_corners(Vec2::ZERO, self.size) };
        Rect::from_corners(self.origin + r.min * self.s, self.origin + r.max * self.s)
    }

    /// Un doigt à droite : gaz, dérapage, frein. Entre GAS et DÉRAPE, une
    /// bande appuie sur les deux à la fois.
    fn pedals(&self, p: Vec2) -> [bool; 3] {
        let (to, c) = (p - self.dial.0, self.drift);
        let (d, angle) = (to.length(), to.y.atan2(to.x));
        let margin = 14f32.to_radians();
        if (c.from - margin..=c.to + margin).contains(&angle) {
            [d < c.radius, d > self.gas * 0.8 && d < c.radius + c.thick * 1.1, false]
        } else {
            let brake = p.distance(self.brake.0) / self.brake.1;
            let gas = d / self.dial.1;
            [gas < 1.12 && gas <= brake, false, brake < 1.35 && brake < gas]
        }
    }
}

// ───────────── Les doigts ─────────────

/// Ce que tient un doigt, depuis qu'il est posé
#[derive(Clone, Copy, PartialEq, Debug)]
enum Grip {
    Stick,
    Pedals,
    /// Roue des objets : place de la roue quand le doigt s'est posé, a-t-il glissé
    Wheel(f32, bool),
    Small(Small),
    /// Ailleurs : tourne la caméra
    View(Vec2),
}

/// Boutons de la manette, dans l'ordre de `PADS`
const PADS: [Action; 5] = [Action::Accelerate, Action::Handbrake, Action::Brake, Action::Flip, Action::CameraReset];

/// Ce que font les doigts en ce moment
#[derive(Resource, Default)]
pub(crate) struct TouchState {
    pad: Option<Entity>,
    fingers: HashMap<u64, Grip>,
    /// Gaz, dérapage, frein, roues, vue, pause
    pub(crate) held: [bool; 6],
    /// Joystick : -1 (gauche) .. 1 (droite), et vers le bas
    pub(crate) stick: Vec2,
    /// Roue des objets : place (0 : premier objet), un doigt la tient
    pub(crate) wheel: f32,
    pub(crate) turning: bool,
    /// À faire à la prochaine image du jeu : objet choisi, utilisé
    pub(crate) select: Option<ItemKind>,
    pub(crate) use_item: bool,
    /// Caméra tournée au doigt depuis la dernière image
    pub(crate) orbit: Vec2,
    /// Le bouton du chat vient d'être touché
    pub(crate) chat: bool,
    /// Celui de l'emote aussi
    pub(crate) emote: bool,
}

pub(crate) struct TouchPlugin;

impl Plugin for TouchPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TouchState>();
        if touch_on() {
            app.add_systems(First, fit_screen).add_systems(PreUpdate, read_fingers.before(bevy::input::InputSystem));
        }
    }
}

/// Les doigts posés sur l'écran -> une manette, et `TouchState`
#[allow(clippy::too_many_arguments)]
fn read_fingers(
    mut commands: Commands,
    mut state: ResMut<TouchState>,
    (screen, chat, controls, play, time): (Res<State<AppState>>, Res<Chat>, Res<Controls>, Res<LocalPlay>, Res<Time<Real>>),
    windows: Query<&Window, With<PrimaryWindow>>,
    touches: Res<Touches>,
    cars: Query<(&Inventory, Option<&PlayerProfile>), With<LocalCar>>,
    mut raw: EventWriter<RawGamepadEvent>,
    mut connections: EventWriter<GamepadConnectionEvent>,
    mut buttons: EventWriter<RawGamepadButtonChangedEvent>,
    mut axes: EventWriter<RawGamepadAxisChangedEvent>,
) {
    let Some(entity) = state.pad else {
        let e = commands.spawn(DirectPad).id();
        let ev = GamepadConnectionEvent::new(e, GamepadConnection::Connected { name: "Écran tactile".into(), vendor_id: None, product_id: None });
        connections.send(ev.clone());
        raw.send(ev.into());
        state.pad = Some(e);
        return;
    };
    let Ok(window) = windows.get_single() else { return };
    let lay = TouchLayout::new(Vec2::new(window.width(), window.height()));
    let state = &mut *state;
    // (dans les menus, on touche directement leurs boutons)
    let active = *screen.get() == AppState::Playing && !chat.typing && !play.on();
    let items: Vec<ItemKind> = cars.get_single().map(|(inv, p)| shown_items(inv, p.map(|p| p.powers()).unwrap_or_default().items_unlimited)).unwrap_or_default();
    let chosen = cars.get_single().ok().and_then(|(inv, _)| items.iter().position(|k| *k == inv.selected));
    let last = items.len().saturating_sub(1) as f32;
    let row = lay.wheel.height() * WHEEL_ROW;

    let mut held = [false; 6];
    let mut stick = Vec2::ZERO;
    state.turning = false;
    if !active {
        state.fingers.clear();
        (state.orbit, state.use_item, state.select) = (Vec2::ZERO, false, None);
    }
    // (un doigt levé ou perdu n'est plus dans la liste)
    let down: HashMap<u64, Vec2> = touches.iter().filter(|_| active).map(|t| (t.id(), lay.from_window(t.position()))).collect();
    // doigts levés : un appui bref sur la roue utilise l'objet touché
    let lifted: Vec<u64> = state.fingers.keys().filter(|id| !down.contains_key(*id)).copied().collect();
    for id in lifted {
        let Some(Grip::Wheel(_, false)) = state.fingers.remove(&id) else { continue };
        let Some(at) = touches.get_released(id).map(|t| lay.from_window(t.position())) else { continue };
        let n = (state.wheel + (at.y - lay.wheel.center().y) / row).round().clamp(0.0, last) as usize;
        state.select = items.get(n).copied();
        state.use_item = state.select.is_some();
    }
    for (id, p) in &down {
        // doigt qui vient de se poser : que tient-il ?
        let grip = state.fingers.entry(*id).or_insert_with(|| {
            let near = |c: Vec2, size: Vec2, margin: f32| ((*p - c).abs() - size * 0.5).max_element() < margin;
            let small = lay.small.iter().filter(|(_, c, size)| near(*c, *size, if lay.portrait { 18.0 } else { 8.0 })).min_by(|a, b| a.1.distance(*p).total_cmp(&b.1.distance(*p)));
            if let Some((what, ..)) = small {
                state.chat |= *what == Small::Chat;
                state.emote |= *what == Small::Emote;
                Grip::Small(*what)
            } else if near(lay.wheel.center(), lay.wheel.size(), 6.0) {
                Grip::Wheel(state.wheel + (p.y - lay.wheel.center().y) / row, false)
            } else if p.distance(lay.stick.0) < lay.stick.1 * 1.4 {
                Grip::Stick
            } else if lay.pedals(*p).contains(&true) {
                Grip::Pedals
            } else {
                Grip::View(*p)
            }
        });
        match grip {
            Grip::Stick => stick = ((*p - lay.stick.0) / (lay.stick.1 * 0.72)).clamp_length_max(1.0),
            Grip::Pedals => {
                // (le doigt peut glisser d'une pédale à l'autre)
                for (h, on) in held.iter_mut().zip(lay.pedals(*p)) {
                    *h |= on;
                }
            }
            Grip::Wheel(from, moved) => {
                // la roue suit le doigt : vers le haut, l'objet suivant arrive
                let to = *from - (p.y - lay.wheel.center().y) / row;
                *moved |= (to - state.wheel).abs() > 0.22;
                if *moved {
                    state.turning = true;
                    state.wheel = to.clamp(-0.3, last + 0.3);
                    let n = state.wheel.round().clamp(0.0, last) as usize;
                    state.select = items.get(n).copied().filter(|_| chosen != Some(n));
                }
            }
            Grip::Small(what) => match what {
                Small::Wheels => held[3] = true,
                Small::View => held[4] = true,
                Small::Pause => held[5] = true,
                Small::Chat | Small::Emote => {}
            },
            Grip::View(from) => {
                // (écran debout : seulement sur l'image)
                if !lay.portrait || PICTURE.contains(*p) {
                    state.orbit += *p - *from;
                }
                *from = *p;
            }
        }
    }
    // la roue lâchée revient bien en face de l'objet choisi
    if let Some(n) = chosen.filter(|_| !state.turning && state.select.is_none()) {
        state.wheel += (n as f32 - state.wheel) * (time.delta_secs() * 14.0).min(1.0);
    }

    for (i, on) in held.iter().enumerate().filter(|(i, on)| **on != state.held[*i]) {
        // (la touche que le joueur a choisie pour cette action)
        let button = match PADS.get(i) {
            Some(a) => controls.pad[a.index()].into_iter().flatten().next(),
            None => Some(GamepadButton::Start),
        };
        let Some(button) = button else { continue };
        let ev = RawGamepadButtonChangedEvent::new(entity, button, *on as u8 as f32);
        raw.send(ev.into());
        buttons.send(ev);
    }
    if stick.x != state.stick.x {
        let ev = RawGamepadAxisChangedEvent::new(entity, GamepadAxis::LeftStickX, stick.x);
        raw.send(ev.into());
        axes.send(ev);
    }
    (state.held, state.stick) = (held, stick);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Entre GAS et DÉRAPE, un seul doigt appuie sur les deux ; au milieu de
    /// chacun, sur lui seul
    #[test]
    fn un_doigt_pour_gas_et_derape() {
        for window in [Vec2::new(1600.0, 720.0), Vec2::new(720.0, 1600.0)] {
            let lay = TouchLayout::new(window);
            let (c, a) = (lay.drift, (lay.drift.from + lay.drift.to) * 0.5);
            let at = |r: f32| lay.pedals(lay.dial.0 + Vec2::from_angle(a) * r);
            assert_eq!(at(0.0), [true, false, false]);
            assert_eq!(at(c.radius - c.thick * 0.5), [true, true, false]);
            assert_eq!(at(c.radius + c.thick * 0.3), [false, true, false]);
            assert_eq!(lay.pedals(lay.brake.0), [false, false, true]);
        }
    }

    /// Les commandes tiennent dans l'écran, même plus carré qu'un téléphone
    #[test]
    fn tout_tient_a_l_ecran() {
        for window in [Vec2::new(1600.0, 720.0), Vec2::new(1280.0, 720.0), Vec2::new(720.0, 1600.0), Vec2::new(720.0, 1280.0)] {
            let lay = TouchLayout::new(window);
            let all = Rect::from_corners(Vec2::ZERO, lay.size);
            for a in [lay.drift.from, lay.drift.to] {
                let edge = Vec2::from_angle(a) * (lay.drift.radius + lay.drift.thick * 0.5);
                assert!(all.contains(lay.dial.0 + edge), "{window}");
            }
            assert!(all.contains(lay.stick.0 + Vec2::new(-lay.stick.1, lay.stick.1)), "{window}");
            assert!(lay.wheel.max.y < lay.dial.0.y - lay.dial.1 || lay.wheel.max.x < lay.dial.0.x - lay.dial.1, "{window}");
        }
    }
}
