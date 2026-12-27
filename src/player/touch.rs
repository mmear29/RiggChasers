//! Commandes tactiles (téléphone) : des boutons ronds par-dessus la course.
//! Ils se présentent au jeu comme une manette : tout le reste (conduite,
//! objets, menus) ne voit pas la différence. Absents du jeu sur PC ; le banc
//! d'essai les montre avec `BANC_TACTILE=1` (`BANC_CLICS` : des doigts).

use crate::*;
use crate::config::playstation::DirectPad;
use crate::ui::pen::{NAVY, WHITE};
use bevy::input::gamepad::{GamepadConnection, GamepadConnectionEvent, RawGamepadButtonChangedEvent, RawGamepadEvent};
use bevy::window::PrimaryWindow;
use bevy_egui::egui::{self, Color32, Pos2, Stroke};
use bevy_egui::EguiContexts;

/// Ce que fait un bouton : une action du jeu, ou la pause
#[derive(Clone, Copy, PartialEq)]
enum Does {
    Act(Action),
    Pause,
}

/// Un bouton : place depuis le bord gauche (positif) ou droit (négatif), et
/// depuis le haut (positif) ou le bas (négatif), rayon, pour un écran de 720
/// points de haut
struct Knob {
    does: Does,
    at: (f32, f32),
    radius: f32,
    label: &'static str,
}

const fn knob(does: Does, x: f32, y: f32, radius: f32, label: &'static str) -> Knob {
    Knob { does, at: (x, y), radius, label }
}

const KNOBS: [Knob; 11] = [
    knob(Does::Act(Action::SteerLeft), 290.0, -120.0, 78.0, "◀"),
    knob(Does::Act(Action::SteerRight), 470.0, -120.0, 78.0, "▶"),
    knob(Does::Act(Action::Accelerate), -315.0, -120.0, 82.0, "GAZ"),
    knob(Does::Act(Action::Brake), -490.0, -100.0, 66.0, "FREIN"),
    knob(Does::Act(Action::Handbrake), -450.0, -245.0, 54.0, "DÉRAPE"),
    knob(Does::Act(Action::UseItem), -300.0, -290.0, 62.0, "OBJET"),
    knob(Does::Act(Action::NextItem), -415.0, -365.0, 42.0, "SUIV."),
    knob(Does::Act(Action::Detach), -575.0, -225.0, 40.0, "LÂCHE"),
    knob(Does::Act(Action::Flip), 290.0, -260.0, 42.0, "ROUES"),
    knob(Does::Act(Action::CameraReset), 400.0, -260.0, 42.0, "VUE"),
    knob(Does::Pause, 350.0, 45.0, 34.0, "II"),
];

#[derive(Resource, Default)]
struct TouchPad {
    entity: Option<Entity>,
    held: [bool; KNOBS.len()],
    /// Durée d'une image, lissée
    frame: f32,
}

pub(crate) struct TouchPlugin;

impl Plugin for TouchPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TouchPad>()
            .add_systems(PreUpdate, press_knobs.before(bevy::input::InputSystem))
            .add_systems(Update, draw_knobs);
    }
}

/// Centre d'un bouton dans une fenêtre de cette taille
fn center(k: &Knob, size: Vec2, scale: f32) -> Vec2 {
    let side = |v: f32, len: f32| if v < 0.0 { len + v * scale } else { v * scale };
    Vec2::new(side(k.at.0, size.x), side(k.at.1, size.y))
}

fn scale(size: Vec2) -> f32 {
    size.y / 720.0 * TOUCH_SIZE.get()
}

/// Les doigts posés sur l'écran -> les boutons de la manette
#[allow(clippy::too_many_arguments)]
fn press_knobs(
    mut commands: Commands,
    mut pad: ResMut<TouchPad>,
    (screen, chat, controls): (Res<State<AppState>>, Res<Chat>, Res<Controls>),
    windows: Query<&Window, With<PrimaryWindow>>,
    touches: Res<Touches>,
    mut raw: EventWriter<RawGamepadEvent>,
    mut connections: EventWriter<GamepadConnectionEvent>,
    mut buttons: EventWriter<RawGamepadButtonChangedEvent>,
) {
    let Some(entity) = pad.entity else {
        let e = commands.spawn(DirectPad).id();
        let ev = GamepadConnectionEvent::new(
            e,
            GamepadConnection::Connected { name: "Écran tactile".into(), vendor_id: None, product_id: None },
        );
        connections.send(ev.clone());
        raw.send(ev.into());
        pad.entity = Some(e);
        return;
    };
    let Ok(window) = windows.get_single() else { return };
    let size = Vec2::new(window.width(), window.height());
    let s = scale(size);
    // (dans les menus, on touche directement leurs boutons)
    let active = *screen.get() == AppState::Playing && !chat.typing;
    let mut held = [false; KNOBS.len()];
    if active {
        for f in touches.iter().map(|t| t.position()) {
            // le bouton le plus proche, avec un peu de marge ; un doigt peut
            // glisser d'un bouton à l'autre
            let near = KNOBS
                .iter()
                .enumerate()
                .map(|(i, k)| (i, center(k, size, s).distance(f) / (k.radius * s)))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((i, _)) = near.filter(|n| n.1 < 1.25) {
                held[i] = true;
            }
        }
    }
    for (i, k) in KNOBS.iter().enumerate().filter(|(i, _)| held[*i] != pad.held[*i]) {
        // (la touche que le joueur a choisie pour cette action)
        let button = match k.does {
            Does::Act(a) => controls.pad[a.index()].into_iter().flatten().next(),
            Does::Pause => Some(GamepadButton::Start),
        };
        let Some(button) = button else { continue };
        let ev = RawGamepadButtonChangedEvent::new(entity, button, held[i] as u8 as f32);
        raw.send(ev.into());
        buttons.send(ev);
    }
    pad.held = held;
}

fn draw_knobs(mut contexts: EguiContexts, screen: Res<State<AppState>>, time: Res<Time<Real>>, mut pad: ResMut<TouchPad>) {
    let dt = time.delta_secs();
    pad.frame += (dt - pad.frame) * (dt / 0.5).min(1.0);
    if *screen.get() != AppState::Playing {
        return;
    }
    let Some(ctx) = contexts.try_ctx_mut() else { return };
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::new("tactile")));
    let area = ctx.screen_rect();
    let size = Vec2::new(area.width(), area.height());
    let s = scale(size);
    let alpha = TOUCH_OPACITY.get();
    let ink = |c: Color32, a: f32| c.gamma_multiply(a);
    for (k, held) in KNOBS.iter().zip(pad.held) {
        let c = center(k, size, s);
        let at = Pos2::new(c.x, c.y);
        painter.circle(
            at,
            k.radius * s,
            ink(if held { WHITE } else { NAVY }, alpha * if held { 0.9 } else { 0.7 }),
            Stroke::new(3.0 * s, ink(WHITE, alpha)),
        );
        let font = egui::FontId::proportional(k.radius * s * if k.label.chars().count() > 2 { 0.42 } else { 0.7 });
        painter.text(at, egui::Align2::CENTER_CENTER, k.label, font, ink(if held { NAVY } else { WHITE }, (alpha + 0.3).min(1.0)));
    }
    if TOUCH_FPS.get() && pad.frame > 0.0 {
        let text = format!("{:.0} images/s", 1.0 / pad.frame);
        painter.text(Pos2::new(350.0 * s, 95.0 * s), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(18.0 * s), WHITE);
    }
}
