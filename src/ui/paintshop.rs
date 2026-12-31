//! L'atelier de peinture du Garage : le pistolet (on touche une pièce de la
//! voiture, elle prend la couleur choisie dans un nuage de cette couleur), la
//! pipette (on prend la couleur qu'on touche) et le nuancier. Rien ici ne
//! change la conduite : voir vehicle/look.rs pour ce qui est peint.

use super::garage::GarageEdit;
use super::pad_nav::PadFocus;
use crate::vehicle::hats::CarHat;
use crate::world::booth::BoothCar;
use crate::*;
use bevy::ecs::system::SystemParam;
use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::render::mesh::VertexAttributeValues;
use bevy::render::primitives::Aabb;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui::RelativeCursorPosition;
use bevy::window::{CursorLeft, PrimaryWindow};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Tool {
    #[default]
    Gun,
    Dropper,
}

/// Nom de ce qu'on peint
pub(super) fn target_name(t: usize) -> &'static str {
    match t {
        0 => "Toute la voiture",
        TYRE_TARGET => "Liseré des pneus",
        SHELL_TARGET => "Carrosserie",
        TRUNK_TARGET => "Coffre",
        _ => PAINTED_PARTS[(t - 1).min(7)].1,
    }
}

/// Ce que la liste du Garage propose de peindre sur cette voiture
pub(super) fn targets(model: u8) -> Vec<usize> {
    let def = car_def(model);
    let has = |k: PartKind| def.has_part(k).then_some(target_of(k));
    let shell = def.is_voxel().then_some(SHELL_TARGET);
    let rest = PAINTED_PARTS[1..].iter().filter_map(|(k, _)| has(*k));
    std::iter::once(0).chain(shell).chain(has(PartKind::Capot)).chain(has(PartKind::Coffre)).chain(rest).chain([TYRE_TARGET]).collect()
}

/// Un coup de pistolet à montrer
pub(super) struct Spray {
    target: usize,
    /// Là où l'on a touché la voiture
    at: Option<Vec3>,
    tint: Tint,
}

/// Une bouffée qui attend son tour : la couleur gagne la voiture de proche en proche
pub(super) struct Blown {
    wait: f32,
    at: Vec3,
    vel: Vec3,
    size: f32,
    life: f32,
    tint: Color,
}

/// Part de la durée du nuage où la nouvelle couleur apparaît : il cache tout
const REVEAL: f32 = 0.42;

impl GarageEdit {
    /// Prend cette peinture en main
    pub(super) fn hold(&mut self, tint: Tint) {
        self.tint = tint;
        if let Some((_, c)) = garage_color(tint) {
            let c = Hsva::from(c);
            // (un gris n'a pas de teinte : le nuancier garde la sienne)
            let hue = if c.saturation > 0.01 { c.hue } else { self.hsv[0] };
            self.hsv = [hue, c.saturation, c.value];
        }
    }

    /// Un coup de pistolet
    pub(super) fn paint(&mut self, target: usize, at: Option<Vec3>, now: f32) {
        self.look.paint_target(target, self.tint);
        self.sprays.push(Spray { target, at, tint: self.tint });
        (self.show_at, self.touched) = (now + SPRAY_TIME.get() * REVEAL, now);
    }

    /// La pipette sur une ligne de la liste
    pub(super) fn take(&mut self, target: usize) {
        let own = match self.look.target(target) {
            0 if target != TYRE_TARGET => self.look.body,
            n => n,
        };
        let def = car_def(self.model);
        let painted = matches!(target, 0..=3 | SHELL_TARGET | TRUNK_TARGET) && def.is_voxel();
        if own != 0 {
            self.hold(own);
        } else if painted {
            self.hold(free_tint(linear(def.paint)));
        } else {
            self.note = "Touche cette pièce sur la voiture pour prendre sa couleur".into();
            return;
        }
        self.sip();
    }

    /// La pipette vient de prendre une couleur : petit bruit, et on repasse au pistolet
    fn sip(&mut self) {
        (self.tool, self.sipped) = (Tool::Gun, true);
        self.note = "Couleur prise".into();
    }
}

fn linear(c: [f32; 3]) -> Color {
    Color::linear_rgb(c[0], c[1], c[2])
}

// ───────────────────────── Ce qu'on touche ─────────────────────────

/// La voiture sur le plateau, avec ses maillages
#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub(crate) struct ShownCar<'w, 's> {
    cars: Query<'w, 's, (Entity, &'static BoothCar)>,
    children: Query<'w, 's, &'static Children>,
    parents: Query<'w, 's, &'static Parent>,
    kinds: Query<'w, 's, (Option<&'static CarPart>, Has<WheelRot>, Has<CarHat>)>,
    shapes: Query<'w, 's, (&'static GlobalTransform, &'static Mesh3d, Option<&'static Aabb>, Option<&'static MeshMaterial3d<StandardMaterial>>)>,
    meshes: Res<'w, Assets<Mesh>>,
    materials: Res<'w, Assets<StandardMaterial>>,
}

struct Hit {
    /// None : le chapeau, qui ne se peint pas
    target: Option<usize>,
    at: Vec3,
    /// La peinture qu'y prendrait la pipette
    tint: Tint,
}

fn positions(mesh: &Mesh) -> Option<(&[[f32; 3]], Vec<usize>)> {
    let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { return None };
    Some((pos, mesh.indices()?.iter().collect()))
}

/// Où cette droite entre dans une boîte et en sort
fn crosses(b: &Aabb, o: Vec3, d: Vec3) -> bool {
    let (lo, hi) = ((Vec3::from(b.min()) - o) / d, (Vec3::from(b.max()) - o) / d);
    lo.min(hi).max_element() <= lo.max(hi).min_element()
}

/// Distance (en longueurs de `d`) d'un triangle vu de face
fn meets(t: [Vec3; 3], o: Vec3, d: Vec3) -> Option<f32> {
    let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
    let n = e1.cross(e2);
    let det = -d.dot(n);
    if det <= 1e-9 {
        return None;
    }
    let ao = o - t[0];
    let across = ao.cross(d);
    let (u, v, far) = (e2.dot(across) / det, -e1.dot(across) / det, ao.dot(n) / det);
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 0.0).then_some(far)
}

/// Cette couleur vue (linéaire) est-elle cette peinture, plus claire ou plus sombre ?
fn same_paint(seen: [f32; 3], paint: Color) -> bool {
    let p = paint.to_linear().to_f32_array_no_alpha();
    let unit = |c: [f32; 3]| Vec3::from(c) / Vec3::from(c).max_element().max(1e-3);
    (0.15..3.0).contains(&(luminance(seen) / luminance(p).max(1e-3))) && unit(seen).distance(unit(p)) < 0.12
}

impl ShownCar<'_, '_> {
    /// Ce que peint le pistolet sur ce morceau (None : rien, c'est un chapeau)
    fn target_of(&self, e: Entity) -> Option<usize> {
        for a in std::iter::once(e).chain(self.parents.iter_ancestors(e)) {
            match self.kinds.get(a) {
                Ok((Some(p), _, _)) => return Some(target_of(p.kind)),
                Ok((_, true, _)) => return Some(TYRE_TARGET),
                Ok((_, _, true)) => return None,
                _ => {}
            }
        }
        // (phares, échelle : avec la carrosserie)
        Some(SHELL_TARGET)
    }

    fn cast(&self, ray: Ray3d) -> Option<Hit> {
        let (car, shown) = self.cars.iter().next()?;
        let mut best: Option<(f32, Entity, usize)> = None;
        for e in self.children.iter_descendants(car) {
            let Ok((tf, mesh, aabb, _)) = self.shapes.get(e) else { continue };
            let back = tf.affine().inverse();
            let (o, d) = (back.transform_point3(ray.origin), back.transform_vector3(*ray.direction));
            if aabb.is_some_and(|b| !crosses(b, o, d)) {
                continue;
            }
            let Some((pos, idx)) = self.meshes.get(&mesh.0).and_then(positions) else { continue };
            for t in idx.chunks_exact(3) {
                if let Some(far) = meets([0, 1, 2].map(|k| Vec3::from(pos[t[k]])), o, d) {
                    if best.is_none_or(|b| far < b.0) {
                        best = Some((far, e, t[0]));
                    }
                }
            }
        }
        let (far, e, vertex) = best?;
        let (model, look) = (shown.0, shown.1);
        let mut target = self.target_of(e);
        // (voiture d'origine : une seule caisse)
        if target == Some(SHELL_TARGET) && !car_def(model).is_voxel() {
            target = Some(0);
        }
        Some(Hit { target, at: ray.get_point(far), tint: self.tint_at(e, vertex, target, model, &look) })
    }

    fn tint_at(&self, e: Entity, vertex: usize, target: Option<usize>, model: u8, look: &CarLook) -> Tint {
        let shape = self.shapes.get(e).ok();
        let Some(material) = shape.and_then(|s| s.3).and_then(|m| self.materials.get(&m.0)) else {
            // le pneu, qui a sa propre matière
            return if look.tyre != 0 { look.tyre } else { free_tint(TYRE_COLOR.col()) };
        };
        let mut seen = material.base_color.to_linear().to_f32_array_no_alpha();
        if let Some(VertexAttributeValues::Float32x4(c)) = shape.and_then(|s| self.meshes.get(&s.1 .0)).and_then(|m| m.attribute(Mesh::ATTRIBUTE_COLOR)) {
            for (s, c) in seen.iter_mut().zip(c[vertex]) {
                *s *= c;
            }
        }
        // (les cases d'une même peinture sont un peu plus claires ou plus
        // sombres : on prend la peinture elle-même)
        if let Some(t) = target.filter(|t| *t != TYRE_TARGET) {
            let ours = match look.target(t) {
                0 => look.body,
                n => n,
            };
            let def = car_def(model);
            match garage_color(ours) {
                Some((_, c)) if same_paint(seen, c) => return ours,
                None if def.is_voxel() && is_paint(def.paint)(seen) => return free_tint(linear(def.paint)),
                _ => {}
            }
        }
        free_tint(linear(seen))
    }

    /// Les cases à découvert de ce qu'on peint : leur place et leur côté
    fn surface(&self, target: usize) -> Vec<(Vec3, Vec3)> {
        let mut all = Vec::new();
        let Some((car, _)) = self.cars.iter().next() else { return all };
        for e in self.children.iter_descendants(car) {
            let Ok((tf, mesh, ..)) = self.shapes.get(e) else { continue };
            let Some(part) = self.target_of(e) else { continue };
            if part != target && !(target == 0 && wears_paint(part)) {
                continue;
            }
            let Some((pos, idx)) = self.meshes.get(&mesh.0).and_then(positions) else { continue };
            // (deux faces au même endroit : l'intérieur, qu'on ne voit pas)
            let mut faces: HashMap<IVec3, (Vec3, Vec3, u32)> = HashMap::new();
            for t in idx.chunks_exact(6) {
                let p = |k: usize| Vec3::from(pos[t[k]]);
                let middle = (0..6).map(p).sum::<Vec3>() / 6.0;
                let side = (p(1) - p(0)).cross(p(2) - p(0));
                faces.entry((middle * 200.0).round().as_ivec3()).or_insert((middle, side, 0)).2 += 1;
            }
            all.extend(faces.into_values().filter(|f| f.2 == 1).map(|f| (tf.transform_point(f.0), tf.affine().transform_vector3(f.1).normalize_or_zero())));
        }
        all
    }
}

// ───────────────────────── Pistolet et pipette ─────────────────────────

/// L'outil qui suit la souris au-dessus de la voiture, et le nom de la pièce
#[derive(Component)]
pub(crate) struct ToolPointer;
#[derive(Component)]
pub(crate) struct ToolName;

pub(super) fn spawn_pointer(p: &mut ChildBuilder, f: &HudFonts, icon: Handle<Image>, tint: Option<Color>) {
    p.spawn((Node { position_type: PositionType::Absolute, align_items: AlignItems::Center, column_gap: Val::Px(6.0), ..default() }, Visibility::Hidden, ZIndex(5), ToolPointer)).with_children(|b| {
        b.spawn((ImageNode::new(icon), Node { width: Val::Px(36.0), height: Val::Px(36.0), ..default() }));
        b.spawn((
            Node { width: Val::Px(14.0), height: Val::Px(14.0), border: UiRect::all(Val::Px(1.0)), ..default() },
            BackgroundColor(tint.unwrap_or(Color::NONE)),
            BorderColor(Color::WHITE),
            BorderRadius::all(Val::Px(7.0)),
            TintShown,
        ));
        b.spawn((Text::new(""), TextFont { font: f.bold.clone(), font_size: 16.0, ..default() }, TextColor(Color::WHITE), TextLayout::new_with_no_wrap(), ToolName));
    });
}

/// Un clic (ou un doigt) sur la voiture, sans la faire tourner : on la peint,
/// ou on prend sa couleur
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn use_tools(
    time: Res<Time<Real>>,
    (mouse, touches, controls): (Res<ButtonInput<MouseButton>>, Res<Touches>, Res<Controls>),
    (mut moves, mut left): (EventReader<CursorMoved>, EventReader<CursorLeft>),
    windows: Query<(Entity, &Window), With<PrimaryWindow>>,
    cams: Query<(&Camera, &GlobalTransform), With<PlayerView>>,
    buttons: Query<&Interaction, With<Button>>,
    shown: ShownCar,
    mut edit: ResMut<GarageEdit>,
    mut pointer: Query<(&mut Node, &mut Visibility), With<ToolPointer>>,
    mut names: Query<&mut Text, With<ToolName>>,
    (mut cursor, mut press, mut seen): (Local<Option<Vec2>>, Local<Option<(Vec2, bool)>>, Local<(Vec2, f32, Option<&'static str>)>),
) {
    let Ok((window, screen)) = windows.get_single() else { return };
    let now = time.elapsed_secs();
    if cursor.is_none() {
        *cursor = screen.cursor_position();
    }
    if let Some(m) = moves.read().filter(|m| m.window == window).last() {
        *cursor = Some(m.position);
    }
    if left.read().any(|l| l.window == window) {
        *cursor = None;
    }
    let finger = touches.iter().next().map(|t| t.position()).or(touches.iter_just_released().next().map(|t| t.position()));
    let at = finger.or(*cursor);
    let free = buttons.iter().all(|i| *i == Interaction::None);
    let started = mouse.just_pressed(MouseButton::Left) || touches.any_just_pressed();
    if started {
        *press = at.filter(|_| free).map(|p| (p, true));
    }
    // (au-delà, on fait tourner la voiture)
    let slack = if finger.is_some() { 14.0 } else { 6.0 };
    if let (Some((from, still)), Some(p)) = (press.as_mut(), at) {
        *still &= from.distance(p) < slack;
    }
    let look_at = |p: Vec2| {
        let (cam, tf) = cams.get_single().ok()?;
        shown.cast(cam.viewport_to_world(tf, p).ok()?)
    };
    let done = mouse.just_released(MouseButton::Left) || touches.any_just_released();
    if done {
        if let (Some((_, true)), Some(p)) = (press.take(), at) {
            if let Some(hit) = look_at(p) {
                edit.note.clear();
                match (edit.tool, hit.target) {
                    (Tool::Dropper, _) => {
                        edit.hold(hit.tint);
                        edit.sip();
                        edit.touched = now;
                    }
                    (Tool::Gun, Some(t)) => edit.paint(t, Some(hit.at), now),
                    (Tool::Gun, None) => edit.note = "Un chapeau ne se peint pas".into(),
                }
            }
        }
    }
    // l'outil sous la souris (dix fois par seconde suffisent : la voiture tourne)
    let Ok((mut node, mut vis)) = pointer.get_single_mut() else { return };
    let mouse_only = !touch_on() && finger.is_none() && controls.device != InputDevice::Gamepad;
    let turning = press.is_some_and(|p| !p.1);
    let Some(p) = at.filter(|_| mouse_only && free && !turning) else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    if seen.0 != p || now > seen.1 {
        *seen = (p, now + 0.1, look_at(p).map(|h| h.target.map_or("Chapeau", target_name)));
    }
    let Some(name) = seen.2 else {
        vis.set_if_neq(Visibility::Hidden);
        return;
    };
    vis.set_if_neq(Visibility::Inherited);
    (node.left, node.top) = (Val::Px(p.x + 14.0), Val::Px(p.y + 10.0));
    for mut t in &mut names {
        if t.0 != name {
            t.0 = name.into();
        }
    }
}

// ───────────────────────── La fumée de peinture ─────────────────────────

/// Prépare le nuage de chaque coup de pistolet, et joue les bruits des outils
#[allow(clippy::too_many_arguments)]
pub(crate) fn spray_paint(
    mut commands: Commands,
    (graphics, settings, ui): (Res<Graphics>, Res<Settings>, Res<UiSounds>),
    shown: ShownCar,
    mut edit: ResMut<GarageEdit>,
    mut seed: Local<u32>,
) {
    let whole = SPRAY_TIME.get();
    if edit.sipped {
        edit.bypass_change_detection().sipped = false;
        play_ui(&mut commands, &settings, &ui.dropper, DROPPER_VOLUME.get());
    }
    for s in std::mem::take(&mut edit.bypass_change_detection().sprays) {
        play_ui(&mut commands, &settings, &ui.spray, SPRAY_VOLUME.get());
        let places = shown.surface(s.target);
        if whole <= 0.01 || places.is_empty() {
            continue;
        }
        let from = s.at.unwrap_or_else(|| places.iter().map(|p| p.0).sum::<Vec3>() / places.len() as f32);
        let most = if s.target == 0 { 260.0 } else { 100.0 };
        let share = SPRAY_AMOUNT.get() * if graphics.low() { 0.5 } else { 1.0 };
        let count = ((places.len() as f32 * 0.6).clamp(30.0, most) * share) as usize;
        let tint = garage_color(s.tint).map_or(Color::srgb(0.85, 0.87, 0.9), |c| c.1);
        for _ in 0..count {
            let (at, side) = places[(rand01(&mut seed) * places.len() as f32) as usize % places.len()];
            let drift = Vec3::new(rand01(&mut seed), rand01(&mut seed), rand01(&mut seed)) * 2.0 - 1.0;
            let size = SPRAY_SIZE.get() * (0.8 + 0.4 * rand01(&mut seed));
            // la couleur part de l'endroit touché et gagne le reste
            let wait = (at.distance(from) * 0.09).min(0.2) * whole;
            let vel = side * 0.5 + drift * 0.3 - Vec3::Y * 0.7;
            edit.bypass_change_detection().blown.push(Blown { wait, at: at + side * 0.12, vel, size, life: whole * (0.72 + 0.1 * drift.x), tint });
        }
    }
}

/// Lâche les bouffées dont c'est le tour : la même fumée que dans le jeu
/// (volumes, images ou boules, selon l'option « Fumées »)
pub(crate) fn blow_paint(time: Res<Time>, mut edit: ResMut<GarageEdit>, mut smoke: SmokeMaker) {
    let dt = time.delta_secs();
    edit.bypass_change_detection().blown.retain_mut(|b| {
        b.wait -= dt;
        if b.wait <= 0.0 {
            smoke.paint(b.at, b.vel, b.size, b.life, b.tint);
        }
        b.wait > 0.0
    });
}

// ───────────────────────── Le nuancier ─────────────────────────

/// Ce qu'on tire du doigt : le carré (vivacité, clarté) ou la barre des teintes
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PickerArea {
    Square,
    Hue,
}

/// Le repère posé sur une de ces zones
#[derive(Component)]
pub(crate) struct PickerMark(PickerArea);

/// Pastille qui montre toujours la couleur en main
#[derive(Component)]
pub(crate) struct TintShown;

/// Images de l'atelier : le nuancier, les outils
#[derive(Resource, Default)]
pub(crate) struct PaintImages {
    square: Handle<Image>,
    pub(super) hue: Handle<Image>,
    pub(super) gun: Handle<Image>,
    pub(super) dropper: Handle<Image>,
    pub(super) undo: Handle<Image>,
    pub(super) redo: Handle<Image>,
    /// Une image par jante, une par chapeau
    pub(super) rims: Vec<Handle<Image>>,
    pub(super) hats: Vec<Handle<Image>>,
    pub(super) emotes: Vec<Handle<Image>>,
    /// Fonds de garage
    pub(super) rooms: Vec<Handle<Image>>,
    /// Teinte pour laquelle le carré est dessiné
    drawn: f32,
}

const SQUARE: (usize, usize) = (48, 32);

fn picture((w, h): (usize, usize), color: impl Fn(f32, f32) -> Hsva) -> Vec<u8> {
    let at = |n: usize, of: usize| n as f32 / (of.max(2) - 1) as f32;
    (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| Srgba::from(color(at(x, w), at(y, h))).to_u8_array()).collect()
}

fn square_picture(hue: f32) -> Vec<u8> {
    picture(SQUARE, |x, y| Hsva::hsv(hue, x, 1.0 - y))
}

impl PaintImages {
    pub(super) fn new(images: &mut Assets<Image>, assets: &AssetServer) -> Self {
        let rims = (0..RIMS.len()).map(|n| rim_picture(images, n)).collect();
        let hats = (0..HATS.len()).map(|n| hat_picture(images, n)).collect();
        let emotes = (0..EMOTES.len()).map(|n| emote_picture(images, n)).collect();
        let rooms = (0..ROOMS.len()).map(|n| crate::content::pictures::room_picture(images, n)).collect();
        let mut add = |(w, h): (usize, usize), data: Vec<u8>| {
            let size = Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 };
            images.add(Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default()))
        };
        let icon = |name: &str| assets.load_with_settings(format!("textures/objets/{name}.png"), |s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest());
        PaintImages {
            square: add(SQUARE, square_picture(0.0)),
            hue: add((96, 1), picture((96, 1), |x, _| Hsva::hsv(x * 359.9, 1.0, 1.0))),
            gun: icon("pistolet"),
            dropper: icon("pipette"),
            undo: icon("annuler"),
            redo: icon("retablir"),
            rims,
            hats,
            emotes,
            rooms,
            drawn: 0.0,
        }
    }
}

/// Le carré et la barre, larges de `width`
pub(super) fn spawn_picker(p: &mut ChildBuilder, pics: &PaintImages, hsv: [f32; 3], width: f32, height: f32) {
    let mut area = |kind: PickerArea, image: &Handle<Image>, height: f32| {
        p.spawn((
            Button,
            Node { width: Val::Px(width), height: Val::Px(height), border: UiRect::all(Val::Px(2.0)), overflow: Overflow::clip(), ..default() },
            BorderColor(Color::srgba(1.0, 1.0, 1.0, 0.3)),
            BackgroundColor(Color::NONE),
            RelativeCursorPosition::default(),
            kind,
        ))
        .with_children(|b| {
            b.spawn((ImageNode::new(image.clone()), Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }));
            let (left, top) = mark_place(kind, hsv);
            let (w, h, margin, round) = match kind {
                PickerArea::Square => (16.0, 16.0, UiRect { left: Val::Px(-8.0), top: Val::Px(-8.0), ..default() }, 8.0),
                PickerArea::Hue => (8.0, height - 4.0, UiRect::left(Val::Px(-4.0)), 2.0),
            };
            b.spawn((
                Node { position_type: PositionType::Absolute, left, top, width: Val::Px(w), height: Val::Px(h), margin, border: UiRect::all(Val::Px(2.0)), ..default() },
                BorderColor(Color::WHITE),
                BorderRadius::all(Val::Px(round)),
                Outline::new(Val::Px(1.0), Val::ZERO, Color::BLACK),
                PickerMark(kind),
            ));
        });
    };
    area(PickerArea::Square, &pics.square, height);
    area(PickerArea::Hue, &pics.hue, 30.0);
}

fn mark_place(kind: PickerArea, hsv: [f32; 3]) -> (Val, Val) {
    match kind {
        PickerArea::Square => (Val::Percent(hsv[1] * 100.0), Val::Percent((1.0 - hsv[2]) * 100.0)),
        PickerArea::Hue => (Val::Percent(hsv[0] / 3.6), Val::ZERO),
    }
}

/// Tirer dans le nuancier (souris, doigt, ou stick droit quand le cadre de la
/// manette est dessus). L'écran n'est refait qu'une fois la couleur choisie.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn pick_color(
    time: Res<Time<Real>>,
    (actions, controls, focus): (Res<Actions>, Res<Controls>, Res<PadFocus>),
    mut edit: ResMut<GarageEdit>,
    areas: Query<(Entity, &PickerArea, &Interaction, &RelativeCursorPosition)>,
    mut marks: Query<(&PickerMark, &mut Node)>,
    mut swatches: Query<&mut BackgroundColor, With<TintShown>>,
    (mut pics, mut images): (ResMut<PaintImages>, ResMut<Assets<Image>>),
    mut held: Local<bool>,
) {
    let pad = controls.device == InputDevice::Gamepad && !touch_on();
    let mut hsv = edit.hsv;
    let mut pulled = false;
    let mut on_area = false;
    for (e, area, state, cursor) in &areas {
        if pad {
            on_area |= focus.entity == Some(e);
            if focus.entity == Some(e) && actions.camera != Vec2::ZERO {
                let d = actions.camera * time.delta_secs().min(0.05) * 0.8;
                match area {
                    PickerArea::Square => (hsv[1], hsv[2]) = ((hsv[1] + d.x).clamp(0.0, 1.0), (hsv[2] + d.y).clamp(0.0, 1.0)),
                    PickerArea::Hue => hsv[0] = (hsv[0] + d.x * 200.0).clamp(0.0, 359.9),
                }
                pulled = true;
            }
        } else if let (Interaction::Pressed, Some(at)) = (state, cursor.normalized) {
            let at = at.clamp(Vec2::ZERO, Vec2::ONE);
            match area {
                PickerArea::Square => (hsv[1], hsv[2]) = (at.x, 1.0 - at.y),
                PickerArea::Hue => hsv[0] = at.x * 359.9,
            }
            pulled = true;
        }
    }
    edit.bypass_change_detection().on_picker = on_area;
    if pulled {
        let edit = edit.bypass_change_detection();
        edit.hsv = hsv;
        edit.tint = free_tint(Hsva::hsv(hsv[0], hsv[1], hsv[2]).into());
        for (mark, mut node) in &mut marks {
            (node.left, node.top) = mark_place(mark.0, hsv);
        }
        for mut s in &mut swatches {
            s.0 = garage_color(edit.tint).map_or(Color::NONE, |c| c.1);
        }
    }
    if std::mem::replace(&mut *held, pulled) && !pulled {
        edit.set_changed();
    }
    // (le carré change avec la teinte)
    if pics.drawn != hsv[0] {
        if let Some(img) = images.get_mut(&pics.square) {
            img.data = square_picture(hsv[0]);
            pics.drawn = hsv[0];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_face_is_the_one_in_front() {
        let t = [Vec3::new(-1.0, -1.0, 0.0), Vec3::new(1.0, -1.0, 0.0), Vec3::new(0.0, 1.0, 0.0)];
        // vu de face, de dos, à côté
        assert_eq!(meets(t, Vec3::Z * 3.0, Vec3::NEG_Z), Some(3.0));
        assert_eq!(meets(t, Vec3::NEG_Z * 3.0, Vec3::Z), None);
        assert_eq!(meets(t, Vec3::new(2.0, 0.0, 3.0), Vec3::NEG_Z), None);
        assert!(meets(t, Vec3::new(0.3, -0.4, 3.0), Vec3::NEG_Z).is_some());
    }

    #[test]
    fn a_shade_of_a_paint_is_that_paint() {
        let red = GARAGE_RED.col();
        let c = red.to_linear().to_f32_array_no_alpha();
        assert!(same_paint(c.map(|v| v * 0.8), red));
        assert!(!same_paint([0.02, 0.02, 0.02], red));
        assert!(!same_paint(GARAGE_BLUE.col().to_linear().to_f32_array_no_alpha(), red));
    }

    #[test]
    fn holding_a_color_moves_the_picker() {
        let mut edit = GarageEdit::default();
        edit.hold(free_tint(Color::srgb(0.0, 1.0, 0.0)));
        assert!((edit.hsv[0] - 120.0).abs() < 1.0 && edit.hsv[1] > 0.99);
        // un gris garde la teinte d'avant
        edit.hold(free_tint(Color::srgb(0.5, 0.5, 0.5)));
        assert!((edit.hsv[0] - 120.0).abs() < 1.0 && edit.hsv[1] < 0.01);
        // la pipette sur une ligne : la peinture d'origine de la voiture
        edit.model = car_index("taxi").unwrap();
        edit.take(1);
        assert_eq!(edit.tint, free_tint(linear(car_def(edit.model).paint)));
    }
}
