//! Pages des menus plus hautes que l'écran : elles défilent (molette, doigt ou
//! souris qui glisse, manette). Dans une telle page, un bouton ne réagit que
//! quand on le relâche : on peut donc la faire glisser en partant d'un bouton.

use crate::*;

/// Une page qui défile. Son nom sert à la retrouver au même endroit quand le
/// menu est refait (après un clic sur une option).
#[derive(Component)]
pub(crate) struct Scroller(pub(crate) &'static str);

/// Où en est chaque page de l'écran ouvert
#[derive(Resource, Default)]
pub(crate) struct ScrollMemory(HashMap<&'static str, f32>);

/// Glissé (en points) à partir duquel ce n'est plus un clic
const SLIP: f32 = 12.0;

#[derive(Default)]
pub(crate) struct Finger {
    /// Bouton sous le doigt, qui réagira au relâché
    held: Option<Entity>,
    /// Bouton qui vient de réagir (à relâcher à l'image suivante)
    fired: Option<Entity>,
    start: Vec2,
    last: Vec2,
    on: bool,
    slipping: bool,
    /// Élan (points par seconde)
    speed: f32,
    focus: Option<Entity>,
}

pub(crate) fn forget_scroll(screen: Res<State<AppState>>, mut memory: ResMut<ScrollMemory>) {
    if screen.is_changed() {
        memory.0.clear();
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn scroll_menus(
    (mouse, touches, time): (Res<ButtonInput<MouseButton>>, Res<Touches>, Res<Time<Real>>),
    mut wheel: EventReader<bevy::input::mouse::MouseWheel>,
    window: Query<&Window, With<bevy::window::PrimaryWindow>>,
    mut memory: ResMut<ScrollMemory>,
    focus: Res<super::pad_nav::PadFocus>,
    mut pages: Query<(Entity, Ref<Scroller>, &mut ScrollPosition, &ComputedNode, &GlobalTransform), Without<Button>>,
    parents: Query<&Parent>,
    mut buttons: Query<(Entity, &mut Interaction, &GlobalTransform, &ComputedNode), With<Button>>,
    mut finger: Local<Finger>,
) {
    let f = &mut *finger;
    if let Some(e) = f.fired.take() {
        if let Ok((_, mut i, ..)) = buttons.get_mut(e) {
            i.set_if_neq(Interaction::None);
        }
    }
    let turn: f32 = wheel
        .read()
        .map(|w| match w.unit {
            bevy::input::mouse::MouseScrollUnit::Line => w.y * 70.0,
            bevy::input::mouse::MouseScrollUnit::Pixel => w.y,
        })
        .sum();
    let Ok(window) = window.get_single() else { return };
    // (une seule page qui défile à la fois)
    let Some((page, name, mut at, node, place)) = pages.iter_mut().next() else {
        *f = Finger::default();
        return;
    };
    if name.is_added() {
        at.offset_y = memory.0.get(name.0).copied().unwrap_or(0.0);
        // (menu refait : ses boutons sont neufs)
        f.held = None;
        f.focus = None;
        return;
    }
    let dt = time.delta_secs().clamp(0.001, 0.1);
    let pos = touches.first_pressed_position().or_else(|| window.cursor_position());
    let pressed = mouse.just_pressed(MouseButton::Left) || touches.any_just_pressed();
    let released = mouse.just_released(MouseButton::Left) || touches.any_just_released();
    let mut shift = -turn;
    if let (true, Some(p)) = (pressed, pos) {
        *f = Finger { start: p, last: p, on: true, focus: f.focus, ..default() };
        for (e, mut i, ..) in &mut buttons {
            if *i == Interaction::Pressed && parents.iter_ancestors(e).any(|a| a == page) {
                *i = Interaction::Hovered;
                f.held = Some(e);
            }
        }
    } else if let (true, Some(p)) = (f.on && !released, pos) {
        if p.distance(f.start) > SLIP {
            f.slipping = true;
            f.held = None;
        }
        if f.slipping {
            let d = f.last.y - p.y;
            shift += d;
            f.speed = f.speed.lerp(d / dt, 0.35);
        }
        f.last = p;
    }
    if released {
        f.on = false;
        if let Some((e, mut i, ..)) = f.held.take().and_then(|e| buttons.get_mut(e).ok()) {
            *i = Interaction::Pressed;
            f.fired = Some(e);
        }
    }
    if !f.on && f.speed.abs() > 20.0 {
        shift += f.speed * dt;
        f.speed *= (-4.0 * dt).exp();
    }
    // manette : le bouton choisi reste en vue
    if f.focus != focus.entity {
        f.focus = focus.entity;
        if let Some((.., tf, size)) = focus.entity.filter(|e| parents.iter_ancestors(*e).any(|a| a == page)).and_then(|e| buttons.get(e).ok()) {
            let gap = (tf.translation().y - place.translation().y, (node.size().y - size.size().y) * 0.5 - 12.0);
            let out = gap.0 - gap.0.clamp(-gap.1.max(0.0), gap.1.max(0.0));
            shift += out * node.inverse_scale_factor();
        }
    }
    if shift != 0.0 {
        at.offset_y = (at.offset_y + shift).max(0.0);
    }
    // (la mise en page a remis à sa place un défilement trop grand)
    memory.0.insert(name.0, at.offset_y);
}
