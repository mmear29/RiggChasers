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
pub(crate) struct ScrollMemory {
    at: HashMap<&'static str, f32>,
    /// Un doigt (ou la souris) tient la page
    held: bool,
}

impl ScrollMemory {
    pub(crate) fn at(&self, page: &str) -> f32 {
        self.at.get(page).copied().unwrap_or(0.0)
    }

    pub(crate) fn held(&self) -> bool {
        self.held
    }
}

/// Le curseur d'une barre de défilement : sa page, la hauteur qu'on en voit et
/// sa hauteur entière
#[derive(Component)]
pub(crate) struct ScrollThumb(&'static str, f32, f32);

/// Barre de défilement à côté d'une page haute de `whole`, dont on voit `view`
pub(crate) fn scroll_bar(p: &mut ChildBuilder, page: &'static str, view: f32, whole: f32) {
    p.spawn((Node { width: Val::Px(8.0), height: Val::Px(view), ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.14)), BorderRadius::all(Val::Px(4.0)))).with_children(|b| {
        let high = Val::Percent((view / whole).min(1.0) * 100.0);
        b.spawn((Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: high, ..default() }, BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.75)), BorderRadius::all(Val::Px(4.0)), ScrollThumb(page, view, whole)));
    });
}

pub(crate) fn move_thumbs(memory: Res<ScrollMemory>, mut thumbs: Query<(&ScrollThumb, &mut Node)>) {
    for (t, mut node) in &mut thumbs {
        let top = Val::Percent(memory.at(t.0).clamp(0.0, (t.2 - t.1).max(0.0)) / t.2 * 100.0);
        if node.top != top {
            node.top = top;
        }
    }
}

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
        memory.at.clear();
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
        memory.held = false;
        return;
    };
    if name.is_added() {
        at.offset_y = memory.at(name.0);
        // (menu refait : ses boutons sont neufs)
        f.held = None;
        f.focus = None;
        return;
    }
    let dt = time.delta_secs().clamp(0.001, 0.1);
    let pos = touches.first_pressed_position().or_else(|| window.cursor_position());
    // (une liste qui n'occupe qu'un bout de l'écran ne défile que si on la touche)
    let area = Rect::from_center_size(place.translation().xy(), node.size());
    let inside = pos.is_some_and(|p| area.contains(p * window.scale_factor()));
    let pressed = inside && (mouse.just_pressed(MouseButton::Left) || touches.any_just_pressed());
    let released = mouse.just_released(MouseButton::Left) || touches.any_just_released();
    let mut shift = if inside { -turn } else { 0.0 };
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
    memory.at.insert(name.0, at.offset_y);
    memory.held = f.on;
}
