//! La vue de dessus de l'éditeur : dessin du circuit et manipulations à la souris.

use super::panels::zone_color;
use super::strokes::{hand, Snap, StrokeAct, StrokeTool};
use super::*;

type Pos2 = egui::Pos2;

const SOIL_FILL: [egui::Color32; 3] = [
    egui::Color32::from_rgb(70, 150, 60),
    egui::Color32::from_rgb(70, 70, 75),
    egui::Color32::from_rgb(130, 50, 35),
];

struct Xf {
    rect: egui::Rect,
    center: Vec2,
    zoom: f32,
}

impl Xf {
    fn s(&self, p: Vec2) -> Pos2 {
        self.rect.center() + egui::vec2((p.x - self.center.x) * self.zoom, (p.y - self.center.y) * self.zoom)
    }
    fn w(&self, s: Pos2) -> Vec2 {
        let d = s - self.rect.center();
        self.center + Vec2::new(d.x / self.zoom, d.y / self.zoom)
    }
}

pub(crate) fn canvas(ui: &mut egui::Ui, st: &mut EditorState) {
    let (response, painter) = ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
    let rect = response.rect;
    if st.view.fit_pending && rect.width() > 10.0 {
        let (lo, hi) = st.layout.bounds;
        let size = (hi - lo) + Vec2::splat(30.0);
        st.view.zoom = (rect.width() / size.x).min(rect.height() / size.y).clamp(0.3, 40.0);
        st.view.center = (lo + hi) * 0.5;
        st.view.fit_pending = false;
    }
    // zoom à la molette, autour du curseur
    if let Some(hover) = response.hover_pos() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.0 {
            let xf = Xf { rect, center: st.view.center, zoom: st.view.zoom };
            let before = xf.w(hover);
            st.view.zoom = (st.view.zoom * (1.0 + scroll * 0.0015)).clamp(0.3, 60.0);
            let xf = Xf { rect, center: st.view.center, zoom: st.view.zoom };
            st.view.center += before - xf.w(hover);
        }
    }
    // déplacer la vue : clic droit ou molette glissés
    if response.dragged_by(egui::PointerButton::Secondary) || response.dragged_by(egui::PointerButton::Middle) {
        let d = response.drag_delta();
        st.view.center -= Vec2::new(d.x, d.y) / st.view.zoom;
    }
    let xf = Xf { rect, center: st.view.center, zoom: st.view.zoom };

    interact(st, &response, &xf);
    draw(st, &painter, &xf, response.hover_pos());
}

/// Position le long de la boucle (0..1) d'un point
fn frac_at(lay: &TrackLayout, p: Vec2) -> (f32, f32) {
    let (u, r) = lay.uv(p);
    (u / TAU, r - lay.mid_r)
}

/// Ce que la souris attraperait dans l'onglet « Camion »
enum TruckGrab {
    Truck,
    Via(usize),
    /// Le trajet, en ce point
    Path(Vec2),
}

fn truck_grab(lay: &TrackLayout, mouse: Vec2, px: f32) -> Option<TruckGrab> {
    let vias = lay.net().via_spots(&lay.data.truck_via, lay.truck_path.as_deref());
    if let Some(k) = vias.iter().position(|p| p.is_some_and(|p| p.distance(mouse) < 10.0 * px)) {
        return Some(TruckGrab::Via(k));
    }
    let (anchor, _, fwd, _) = truck_pose_on(lay, lay.truck_u);
    let d = mouse - anchor;
    let (along, side) = (d.dot(fwd), d.dot(Vec2::new(-fwd.y, fwd.x)));
    if (-4.0 * px..TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN + 4.0 * px).contains(&along) && side.abs() < TRUCK_HALF_WIDTH + 4.0 * px {
        return Some(TruckGrab::Truck);
    }
    let (u, off) = lay.truck_uv(mouse);
    (off.abs() < (12.0 * px).max(2.0)).then(|| TruckGrab::Path(lay.truck_frame(u).0))
}

/// Le trajet du camion tiré jusqu'à la souris, recalculé en direct
fn pull_truck_path(st: &mut EditorState, mouse: Vec2) {
    let from = match st.drag {
        Drag::TruckPath(p) => p,
        Drag::TruckVia(k) => st.layout.net().via_spots(&st.data.truck_via, st.layout.truck_path.as_deref())[k].unwrap_or(mouse),
        _ => return,
    };
    // (pas encore tiré, ou la souris n'a pas bougé)
    if st.reroute.is_none() && mouse.distance(from) < 1.0 || st.reroute.as_ref().is_some_and(|(at, _)| *at == mouse) {
        return;
    }
    let (net, vias) = (st.layout.net(), &st.data.truck_via);
    let made = match st.drag {
        Drag::TruckVia(k) => net.move_via(vias, k, mouse),
        _ => net.add_via(vias, TruckVia { from: from.into(), to: mouse.into() }),
    };
    st.reroute = Some((mouse, made.map(|v| Arc::new(st.layout.rerouted(v)))));
}

const TRUCK_BLUE: egui::Color32 = egui::Color32::from_rgb(66, 133, 244);

/// Trajet du camion : discret d'habitude, épais et manipulable dans son onglet
fn draw_truck_path(st: &EditorState, painter: &egui::Painter, xf: &Xf) {
    let lay = &st.layout;
    let open = st.tool == Tool::Truck;
    if !open && lay.truck_path.is_none() {
        return;
    }
    let trace = |l: &TrackLayout, width: f32, color: egui::Color32| {
        let n = ((l.truck_r * TAU / 1.0) as usize).clamp(200, 3000);
        let mut pts: Vec<Pos2> = (0..n).map(|k| xf.s(l.truck_frame(k as f32 / n as f32 * TAU).0)).collect();
        pts.push(pts[0]);
        painter.add(egui::Shape::line(pts, egui::Stroke::new(width, color)));
    };
    if !open {
        trace(lay, 2.0, TRUCK_BLUE.gamma_multiply(0.7));
        return;
    }
    // les routes par où il peut passer
    for (a, b) in lay.net().side_segments() {
        painter.line_segment([xf.s(a), xf.s(a.lerp(b, 0.6))], egui::Stroke::new(2.0_f32, egui::Color32::from_rgba_unmultiplied(160, 200, 255, 150)));
    }
    let dot = |p: Vec2, r: f32| {
        painter.circle(xf.s(p), r, egui::Color32::WHITE, egui::Stroke::new(2.5_f32, TRUCK_BLUE));
    };
    let pulling = matches!(st.drag, Drag::TruckPath(_) | Drag::TruckVia(_));
    let shown = match &st.reroute {
        Some((_, Ok(l))) if pulling => {
            // l'ancien reste visible, estompé
            trace(lay, 4.0, TRUCK_BLUE.gamma_multiply(0.35));
            l.clone()
        }
        _ => lay.clone(),
    };
    trace(&shown, 7.0, egui::Color32::from_rgb(20, 60, 150));
    trace(&shown, 4.5, TRUCK_BLUE);
    let meters = shown.truck_r * TAU;
    for k in 0..(meters / 25.0).max(4.0) as usize {
        let (p, d, _, _) = shown.truck_frame(k as f32 * 25.0 / shown.truck_r);
        let (tip, back) = (xf.s(p) + egui::vec2(d.x, d.y) * 6.0, xf.s(p) - egui::vec2(d.x, d.y) * 4.0);
        let side = egui::vec2(-d.y, d.x) * 5.0;
        painter.add(egui::Shape::convex_polygon(vec![tip, back + side, back - side], egui::Color32::WHITE, egui::Stroke::NONE));
    }
    for p in shown.net().via_spots(&shown.data.truck_via, shown.truck_path.as_deref()).into_iter().flatten() {
        dot(p, 6.0);
    }
    let Some(mouse) = st.mouse_world else { return };
    if pulling {
        dot(mouse, 7.0);
        if let Some((_, Err(why))) = &st.reroute {
            painter.text(xf.s(mouse) + egui::vec2(14.0, 0.0), egui::Align2::LEFT_CENTER, *why, egui::FontId::proportional(14.0), egui::Color32::from_rgb(255, 190, 90));
        }
    } else if st.drag == Drag::None {
        match truck_grab(lay, mouse, 1.0 / xf.zoom) {
            Some(TruckGrab::Path(p)) => {
                dot(p, 6.0);
                painter.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
            Some(_) => painter.ctx().set_cursor_icon(egui::CursorIcon::Grab),
            None => {}
        }
    }
}

fn interact(st: &mut EditorState, resp: &egui::Response, xf: &Xf) {
    let primary_pressed = resp.drag_started_by(egui::PointerButton::Primary) || resp.clicked_by(egui::PointerButton::Primary);
    let primary_down = resp.dragged_by(egui::PointerButton::Primary) || resp.is_pointer_button_down_on();
    let released = resp.drag_stopped() || resp.clicked();
    st.mouse_world = resp.hover_pos().map(|p| xf.w(p));
    let Some(mouse_s) = resp.interact_pointer_pos().or(resp.hover_pos()) else {
        return;
    };
    let mouse = xf.w(mouse_s);
    let lay = st.layout.clone();
    let shift = resp.ctx.input(|i| i.modifiers.shift);
    let px = 1.0 / xf.zoom; // un pixel en mètres

    // ── début d'une action ──
    if primary_pressed && st.drag == Drag::None {
        // (là où le bouton a été enfoncé : un glissé n'est reconnu qu'après
        // quelques pixels, la souris a déjà bougé)
        let mouse = resp.ctx.input(|i| i.pointer.press_origin()).map(|p| xf.w(p)).unwrap_or(mouse);
        // (piste retouchée au pinceau : la piste peinte compte, la gommée non)
        let on_track = if lay.mask.is_some() {
            lay.edge_distance(mouse) < 1.0
        } else {
            frac_at(&lay, mouse).1.abs() <= lay.half_w + 1.0
        };
        st.drag_last = mouse;
        match st.tool {
            Tool::Shape => {
                if st.freehand {
                    st.drawing = vec![mouse];
                    st.drag = Drag::Draw;
                } else {
                    let ctrl = &st.data.shape.points;
                    let near = ctrl
                        .iter()
                        .enumerate()
                        .map(|(i, p)| (i, Vec2::new(p[0], p[1]).distance(mouse)))
                        .min_by(|a, b| a.1.total_cmp(&b.1));
                    if let Some((i, d)) = near {
                        if d < 9.0 * px {
                            st.drag = Drag::Point(i);
                        }
                    }
                }
            }
            Tool::Start => {
                if on_track {
                    let (f, _) = frac_at(&lay, mouse);
                    st.data.start = f;
                    st.drag = Drag::Start;
                }
            }
            Tool::Truck => match truck_grab(&lay, mouse, px) {
                Some(TruckGrab::Truck) => st.drag = Drag::TruckStart,
                Some(TruckGrab::Via(k)) => st.drag = Drag::TruckVia(k),
                Some(TruckGrab::Path(p)) => st.drag = Drag::TruckPath(p),
                None => {}
            },
            Tool::Zones => {
                // poignées des lignes de début / fin
                let mut best: Option<(f32, usize, bool)> = None;
                for (i, z) in st.data.zones.iter().enumerate() {
                    for (is_start, f) in [(true, z.start), (false, z.end)] {
                        let p = lay.point(f * TAU, lay.mid_r);
                        let d = p.distance(mouse);
                        if d < 12.0 * px && best.is_none_or(|b| d < b.0) {
                            best = Some((d, i, is_start));
                        }
                    }
                }
                if let Some((_, i, is_start)) = best {
                    st.drag = Drag::ZoneEdge(i, is_start);
                    st.selected_zone = Some(i);
                } else if on_track {
                    let (f, _) = frac_at(&lay, mouse);
                    let u = f * TAU;
                    st.selected_zone = lay.zones.iter().position(|z| (u - z.start).rem_euclid(TAU) < z.len);
                }
            }
            Tool::Bumps => {
                let (f, off) = frac_at(&lay, mouse);
                let free = lay.mask.is_some();
                // poignées de taille de la bosse choisie
                let handle = st.selected_bump.filter(|_| st.selection.len() <= 1).and_then(|i| {
                    let b = st.data.bumps.get(i)?;
                    bump_handles(&lay, b).into_iter().find(|(p, _, _)| p.distance(mouse) < 10.0 * px).map(|(_, k, _)| (i, k))
                });
                let hit_bump = st.data.bumps.iter().position(|b| {
                    let along = wrap_pi_f((f - b.at) * TAU) * lay.mid_r;
                    let w = if free { b.width } else { b.width.min(lay.half_w * 2.0) };
                    along.abs() <= b.length * 0.5 && (off - b.offset).abs() <= w * 0.5
                });
                let hit_station = st.data.stations.iter().position(|s| station_contains(s, mouse));
                // (un tremplin est posé par-dessus le reste : il passe en premier)
                let hit_tremplin = st.data.tremplins.iter().rposition(|t| t.contains(mouse, 0.0));
                // (un booster est collé sur le tremplin : encore avant)
                let hit_booster = st.data.boosters.iter().rposition(|b| b.contains(mouse, 0.0));
                let hit = hit_booster.map(Sel::Booster).or(hit_tremplin.map(Sel::Tremplin)).or(hit_bump.map(Sel::Bump)).or(hit_station.map(Sel::Station));
                let grip = st.single_box().and_then(|s| {
                    let (_, k, _) = box_handles(st, s, px).into_iter().find(|(p, _, _)| p.distance(mouse) < 10.0 * px)?;
                    Some((s, k))
                });
                if let Some((s, k)) = grip {
                    st.drag = Drag::BoxHandle(s, k);
                } else if let Some((i, k)) = handle {
                    st.drag = Drag::BumpHandle(i, k);
                } else if let Some(sel) = hit {
                    pick(st, sel, shift);
                } else if shift {
                    st.drag = Drag::BoxSelect(mouse);
                } else if st.new_item == NewItem::Booster {
                    // (partout ; posé en relâchant la souris)
                    st.selection.clear();
                    st.selected_bump = None;
                    st.selected_station = None;
                    st.selected_tremplin = None;
                    st.selected_booster = None;
                    st.drag = Drag::NewBooster(mouse);
                } else if st.new_item == NewItem::Tremplin {
                    // (partout, même hors de la piste)
                    st.data.tremplins.push(TremplinData::new_at(&lay, mouse));
                    let i = st.data.tremplins.len() - 1;
                    st.selection = vec![Sel::Tremplin(i)];
                    set_primary(st, Sel::Tremplin(i));
                    st.drag = Drag::Tremplin(i);
                } else if on_track {
                    st.selection.clear();
                    st.selected_bump = None;
                    st.selected_station = None;
                    st.selected_tremplin = None;
                    st.selected_booster = None;
                    match st.new_item {
                        NewItem::Station => {
                            let yaw = StationData::yaw_along(&lay, mouse);
                            st.data.stations.push(StationData { x: mouse.x, z: mouse.y, yaw });
                            let i = st.data.stations.len() - 1;
                            st.selected_station = Some(i);
                            st.selection = vec![Sel::Station(i)];
                            st.drag = Drag::Station(i);
                        }
                        kind => {
                            let h = if kind == NewItem::Dip { -0.8 } else { 1.0 };
                            // (sur une route ajoutée au pinceau : une bosse à sa mesure)
                            let (offset, width) = if off.abs() > lay.half_w { (off, 10.0) } else { (0.0, lay.half_w * 2.0 + 20.0) };
                            st.data.bumps.push(BumpData { at: f, offset, length: 10.0, width, height: h });
                            let i = st.data.bumps.len() - 1;
                            st.selected_bump = Some(i);
                            st.selection = vec![Sel::Bump(i)];
                            st.drag = Drag::Bump(i);
                        }
                    }
                } else {
                    st.selection.clear();
                    st.selected_bump = None;
                    st.selected_station = None;
                    st.selected_tremplin = None;
                    st.selected_booster = None;
                }
            }
            Tool::Sky => {}
            Tool::Brush => {
                let from = st.snap_at(mouse, px).unwrap_or(Snap::free(mouse));
                match st.stroke_tool {
                    StrokeTool::Hand => {
                        st.hand_start = st.data.paint.len();
                        st.drag_last = from.at;
                        brush_at(st, from.at);
                        st.drag = Drag::Brush;
                    }
                    StrokeTool::Line => st.drag = Drag::Line,
                    StrokeTool::Circle => st.drag = Drag::Circle(from.at),
                }
                st.stroke_from = Some(from);
            }
            Tool::Props => match st.prop_mode {
                PropMode::Paint | PropMode::Erase => {
                    paint_at(st, mouse);
                    st.drag = Drag::Paint;
                }
                PropMode::Place => {
                    let near = st
                        .data
                        .props
                        .objects
                        .iter()
                        .enumerate()
                        .map(|(i, o)| (i, Vec2::new(o.pos[0], o.pos[2]).distance(mouse)))
                        .filter(|(_, d)| *d < (10.0 * px).max(1.5))
                        .min_by(|a, b| a.1.total_cmp(&b.1));
                    if let Some((i, _)) = near {
                        pick(st, Sel::Object(i), shift);
                    } else if shift {
                        st.drag = Drag::BoxSelect(mouse);
                    } else {
                        st.data.props.objects.push(PropObject {
                            model: st.place_model.clone(),
                            pos: [mouse.x, 0.0, mouse.y],
                            rot: [0.0; 3],
                            scale: 1.0,
                            solids: Vec::new(),
                        });
                        let i = st.data.props.objects.len() - 1;
                        st.selected_object = Some(i);
                        st.selection = vec![Sel::Object(i)];
                        st.drag = Drag::Object(i);
                    }
                }
            },
        }
    }

    // ── pendant ──
    if primary_down {
        let delta = mouse - st.drag_last;
        match st.drag {
            Drag::Draw => {
                if st.drawing.last().is_none_or(|p| p.distance(mouse) > 1.5) {
                    st.drawing.push(mouse);
                }
            }
            Drag::Point(i) => {
                if delta.length_squared() > 0.0 {
                    let mut pts: Vec<Vec2> = st.data.shape.points.iter().map(|p| Vec2::new(p[0], p[1])).collect();
                    let center = pts[i];
                    let rad = st.influence;
                    for p in pts.iter_mut() {
                        let d = p.distance(center);
                        let w = if rad < 0.01 {
                            if d < 1e-3 { 1.0 } else { 0.0 }
                        } else {
                            let t = (1.0 - d / rad).clamp(0.0, 1.0);
                            t * t * (3.0 - 2.0 * t)
                        };
                        *p += delta * w;
                    }
                    pts[i] = center + delta;
                    st.set_points(&pts);
                    st.data.shape.preset = "libre".into();
                }
            }
            Drag::Start => st.data.start = frac_at(&lay, mouse).0,
            Drag::TruckStart => st.data.truck_start = lay.truck_uv(mouse).0 / TAU,
            Drag::TruckPath(_) | Drag::TruckVia(_) => pull_truck_path(st, mouse),
            Drag::ZoneEdge(i, is_start) => {
                if let Some(z) = st.data.zones.get_mut(i) {
                    let (f, _) = frac_at(&lay, mouse);
                    if is_start {
                        z.start = f;
                    } else {
                        z.end = f;
                    }
                }
            }
            Drag::Bump(i) => {
                if let Some(b) = st.data.bumps.get_mut(i) {
                    if delta.length_squared() > 0.0 {
                        let (f, off) = frac_at(&lay, mouse);
                        b.at = f;
                        // (une bosse sur toute la largeur reste centrée ; avec
                        // le pinceau, elle peut aller sur une route ajoutée)
                        if lay.mask.is_some() {
                            if b.width < lay.half_w * 2.0 || off.abs() > lay.half_w {
                                b.offset = off;
                            }
                        } else if b.width < lay.half_w * 2.0 {
                            b.offset = off.clamp(-lay.half_w, lay.half_w);
                        }
                    }
                }
            }
            Drag::BumpHandle(i, kind) => {
                if let Some(b) = st.data.bumps.get_mut(i) {
                    let (f, off) = frac_at(&lay, mouse);
                    match kind {
                        BumpHandle::Length => {
                            let along = wrap_pi_f((f - b.at) * TAU) * lay.mid_r;
                            b.length = (2.0 * along.abs()).clamp(1.0, 120.0);
                        }
                        BumpHandle::Width => b.width = (2.0 * (off - b.offset).abs()).clamp(1.0, 200.0),
                    }
                }
            }
            Drag::BoxHandle(sel, kind) => {
                if delta.length_squared() > 0.0 {
                    pull_handle(st, sel, kind, mouse, px, shift);
                }
            }
            Drag::Station(i) => {
                if let Some(s) = st.data.stations.get_mut(i) {
                    s.x += delta.x;
                    s.z += delta.y;
                }
            }
            Drag::Tremplin(i) => {
                if let Some(t) = st.data.tremplins.get_mut(i) {
                    t.x += delta.x;
                    t.z += delta.y;
                }
            }
            Drag::Booster(i) => {
                if let Some(b) = st.data.boosters.get_mut(i) {
                    b.x += delta.x;
                    b.z += delta.y;
                }
            }
            Drag::Group => {
                if delta.length_squared() > 0.0 {
                    for s in st.selection.clone() {
                        st.move_sel(s, delta);
                    }
                }
            }
            Drag::Brush => {
                // un coup tous les 30 % du rayon, même si la souris va vite
                let spacing = (st.track_brush_radius * 0.3).max(0.3);
                let from = st.drag_last;
                let dist = mouse.distance(from);
                if dist < spacing {
                    return;
                }
                let n = (dist / spacing).floor() as usize;
                for k in 1..=n {
                    brush_at(st, from.lerp(mouse, (k as f32 * spacing / dist).min(1.0)));
                }
                st.drag_last = from.lerp(mouse, (n as f32 * spacing / dist).min(1.0));
                return;
            }
            Drag::Object(i) => {
                if let Some(o) = st.data.props.objects.get_mut(i) {
                    o.pos[0] += delta.x;
                    o.pos[2] += delta.y;
                }
            }
            Drag::Paint => {
                if mouse.distance(st.drag_last) > st.brush_radius * 0.4 {
                    paint_at(st, mouse);
                } else {
                    return; // (on garde le dernier point peint comme référence)
                }
            }
            _ => {}
        }
        st.drag_last = mouse;
    }

    // ── fin ──
    if released || !primary_down && st.drag != Drag::None {
        if st.drag == Drag::Draw {
            finish_drawing(st);
        }
        if matches!(st.drag, Drag::Point(_)) {
            st.reset_shape_base();
        }
        if matches!(st.drag, Drag::TruckPath(_) | Drag::TruckVia(_)) {
            // (un simple clic, sans tirer, ne change rien)
            if st.reroute.is_some() {
                pull_truck_path(st, mouse);
            }
            match st.reroute.take() {
                Some((_, Ok(l))) => {
                    st.message = format!("Trajet du camion recalculé : {:.0} m par tour", l.truck_r * TAU);
                    st.data.truck_via = l.data.truck_via.clone();
                    st.data.truck_start = l.data.truck_start;
                }
                Some((_, Err(why))) => st.message = why.into(),
                None => {}
            }
        }
        if let Drag::NewBooster(start) = st.drag {
            st.data.boosters.push(BoostPadData::drawn(&lay, start, mouse));
            let i = st.data.boosters.len() - 1;
            st.selection = vec![Sel::Booster(i)];
            set_primary(st, Sel::Booster(i));
            st.message = "Booster posé".into();
        }
        if matches!(st.drag, Drag::Line | Drag::Circle(_)) {
            let made = st.pulled(mouse, px, shift);
            st.message = match (made.is_empty(), st.stroke_tool) {
                (true, StrokeTool::Circle) => "Glisse depuis le centre pour tracer un cercle".into(),
                (true, _) => "Glisse d'un bout à l'autre pour tracer un trait".into(),
                _ => format!("{} : {:.0} m", if st.stroke_tool == StrokeTool::Circle { "Cercle" } else { "Trait" }, EditorState::stroke_length(&made)),
            };
            st.data.paint.extend(made);
            st.stroke_from = None;
        }
        if st.drag == Drag::Brush {
            // tracé à main levée fini : lissé, et accroché à ce qui est au bout
            let made: Vec<TrackBrush> = st.data.paint.split_off(st.hand_start.min(st.data.paint.len()));
            let pts: Vec<Vec2> = made.iter().map(|b| b.start()).collect();
            let from = st.stroke_from.take().unwrap_or(Snap::free(mouse));
            let end = if pts.len() > 3 { st.snap_at(mouse, px).filter(|s| s.at.distance(from.at) > 2.0) } else { None };
            let made: Vec<TrackBrush> = hand(&pts, from, end, st.track_brush_radius).into_iter().map(|b| st.dress(b)).collect();
            st.data.paint.extend(made);
        }
        if let Drag::BoxSelect(start) = st.drag {
            let (lo, hi) = (start.min(mouse), start.max(mouse));
            let inside = |p: Vec2| p.x >= lo.x && p.x <= hi.x && p.y >= lo.y && p.y <= hi.y;
            let mut sel = Vec::new();
            if st.tool == Tool::Bumps {
                sel.extend((0..st.data.bumps.len()).map(Sel::Bump));
                sel.extend((0..st.data.stations.len()).map(Sel::Station));
                sel.extend((0..st.data.tremplins.len()).map(Sel::Tremplin));
                sel.extend((0..st.data.boosters.len()).map(Sel::Booster));
            } else if st.tool == Tool::Props {
                sel.extend((0..st.data.props.objects.len()).map(Sel::Object));
            }
            let found: Vec<Sel> = sel.into_iter().filter(|s| st.sel_pos(*s).is_some_and(inside)).collect();
            for s in found {
                if !st.selection.contains(&s) {
                    st.selection.push(s);
                }
            }
            st.message = format!("{} élément(s) sélectionné(s)", st.selection.len());
        }
        st.drag = Drag::None;
    }
}

/// Choix d'un élément au clic : Maj l'ajoute (ou le retire) de la sélection ;
/// sinon il devient la sélection (et on peut le glisser), ou, s'il fait déjà
/// partie d'un groupe sélectionné, tout le groupe se déplace
fn pick(st: &mut EditorState, sel: Sel, shift: bool) {
    if shift {
        if let Some(k) = st.selection.iter().position(|s| *s == sel) {
            st.selection.remove(k);
        } else {
            st.selection.push(sel);
        }
        st.selected_bump = None;
        st.selected_station = None;
        st.selected_tremplin = None;
        st.selected_booster = None;
        st.selected_object = None;
        if st.selection.len() == 1 {
            set_primary(st, st.selection[0]);
        }
        return;
    }
    if st.selection.len() > 1 && st.selection.contains(&sel) {
        st.drag = Drag::Group;
        return;
    }
    st.selection = vec![sel];
    set_primary(st, sel);
    st.drag = match sel {
        Sel::Bump(i) => Drag::Bump(i),
        Sel::Object(i) => Drag::Object(i),
        Sel::Station(i) => Drag::Station(i),
        Sel::Tremplin(i) => Drag::Tremplin(i),
        Sel::Booster(i) => Drag::Booster(i),
    };
}

impl EditorState {
    /// Le tremplin, le booster ou la station choisi, seul
    fn single_box(&self) -> Option<Sel> {
        if self.selection.len() > 1 {
            return None;
        }
        self.selected_booster.map(Sel::Booster).or(self.selected_tremplin.map(Sel::Tremplin)).or(self.selected_station.map(Sel::Station))
    }
}

fn set_primary(st: &mut EditorState, sel: Sel) {
    st.selected_bump = None;
    st.selected_station = None;
    st.selected_tremplin = None;
    st.selected_booster = None;
    st.selected_object = None;
    match sel {
        Sel::Bump(i) => st.selected_bump = Some(i),
        Sel::Object(i) => st.selected_object = Some(i),
        Sel::Station(i) => st.selected_station = Some(i),
        Sel::Tremplin(i) => st.selected_tremplin = Some(i),
        Sel::Booster(i) => st.selected_booster = Some(i),
    }
}

/// Un coup de pinceau de piste
fn brush_at(st: &mut EditorState, at: Vec2) {
    let b = st.dress(TrackBrush::dab(at, st.track_brush_radius));
    st.data.paint.push(b);
}

/// Couleur du pinceau de piste
fn stroke_color(add: bool, zone: Option<ZoneKind>, alpha: u8) -> egui::Color32 {
    let c = match (add, zone) {
        (false, _) => egui::Color32::from_rgb(34, 70, 38),
        (true, None | Some(ZoneKind::Neutral)) => SOIL_FILL[1],
        (true, Some(ZoneKind::Pickup)) => SOIL_FILL[0],
        (true, Some(ZoneKind::Use)) => SOIL_FILL[2],
    };
    egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// Un coup de pinceau pas encore dans la piste
fn draw_brush(painter: &egui::Painter, xf: &Xf, b: &TrackBrush) {
    let c = stroke_color(b.add, b.zone, 255);
    let a = xf.s(b.start());
    if let Some(r) = b.ring {
        painter.circle_stroke(a, r * xf.zoom, egui::Stroke::new(b.radius * 2.0 * xf.zoom, c));
        return;
    }
    let (ra, rb) = (b.radius * xf.zoom, b.end_radius() * xf.zoom);
    painter.circle_filled(a, ra, c);
    if b.to.is_some() {
        let z = xf.s(b.end());
        painter.circle_filled(z, rb, c);
        let d = (z - a).normalized();
        let n = egui::vec2(-d.y, d.x);
        painter.add(egui::Shape::convex_polygon(vec![a + n * ra, z + n * rb, z - n * rb, a - n * ra], c, egui::Stroke::NONE));
    }
}

/// Image de la piste peinte : ajoutée, coloriée ou gommée
fn paint_picture(mask: &PaintMask, ctx: &egui::Context) -> egui::TextureHandle {
    let (lo, hi) = mask.bounds();
    let step = (((hi - lo).max_element() / PAINT_CELL / 2000.0).ceil() as usize).max(1);
    let (w, h, cells) = mask.picture(step);
    let mut image = egui::ColorImage::new([w, h], egui::Color32::TRANSPARENT);
    for (pixel, (state, zone, touched)) in image.pixels.iter_mut().zip(cells) {
        let zone = [None, Some(ZoneKind::Pickup), Some(ZoneKind::Neutral), Some(ZoneKind::Use)][zone as usize & 3];
        if state == CELL_EMPTY {
            if touched {
                *pixel = stroke_color(false, None, 255);
            }
        } else if state == CELL_ADDED || zone.is_some() {
            *pixel = stroke_color(true, zone, 255);
        }
    }
    ctx.load_texture("piste_peinte", image, egui::TextureOptions::LINEAR)
}

/// Un déployable à poignées : centre, axes (avant, droite), longueur, largeur,
/// et si sa taille se règle
fn box_of(st: &EditorState, s: Sel) -> Option<(Vec2, Vec2, Vec2, f32, f32, bool)> {
    match s {
        Sel::Tremplin(i) => st.data.tremplins.get(i).map(|t| (t.center(), t.axes().0, t.axes().1, t.size().0, t.size().1, true)),
        Sel::Booster(i) => st.data.boosters.get(i).map(|b| (b.center(), b.axes().0, b.axes().1, b.size().0, b.size().1, true)),
        Sel::Station(i) => st.data.stations.get(i).map(|s| (s.center(), s.axes().0, s.axes().1, STATION_A.1 - STATION_A.0, STATION_B.1 - STATION_B.0, false)),
        _ => None,
    }
}

/// Écart (pixels) entre le bord et ses poignées de taille, et longueur de la
/// tige de rotation
const GRIP_GAP: f32 = 10.0;
const TURN_STEM: f32 = 40.0;

/// Poignées d'un déployable : (position, poignée, direction)
fn box_handles(st: &EditorState, s: Sel, px: f32) -> Vec<(Vec2, BoxHandle, Vec2)> {
    let Some((c, f, r, l, w, sized)) = box_of(st, s) else { return Vec::new() };
    let mut out = vec![(c + f * (l * 0.5 + TURN_STEM * px), BoxHandle::Turn, f)];
    if sized {
        let (l, w) = (l * 0.5 + GRIP_GAP * px, w * 0.5 + GRIP_GAP * px);
        out.extend([(c + f * l, BoxHandle::Length, f), (c - f * l, BoxHandle::Length, -f), (c + r * w, BoxHandle::Width, r), (c - r * w, BoxHandle::Width, -r)]);
    }
    out
}

/// On tire une poignée : taille autour du centre, comme les bosses, ou
/// rotation (Maj : par pas de 15° ; aimantée au sens de la piste sinon)
fn pull_handle(st: &mut EditorState, s: Sel, kind: BoxHandle, mouse: Vec2, px: f32, shift: bool) {
    let Some((c, f, r, ..)) = box_of(st, s) else { return };
    let d = mouse - c;
    let r1 = |v: f32| (v * 10.0).round() / 10.0;
    let lay = st.layout.clone();
    let angle = |along: f32, straight: Vec2| {
        // (`along` : l'orientation qui suit la course ; `straight` : l'avant à 0°)
        let mut a = straight.perp_dot(d).atan2(straight.dot(d)).to_degrees();
        // (z vers le bas : les angles du jeu tournent dans l'autre sens)
        a = -a;
        if shift {
            a = (a / 15.0).round() * 15.0;
        } else {
            for quarter in 0..4 {
                let to = along + quarter as f32 * 90.0;
                let gap = (a - to + 180.0).rem_euclid(360.0) - 180.0;
                if gap.abs() < 4.0 {
                    a -= gap;
                }
            }
        }
        r1((a + 180.0).rem_euclid(360.0) - 180.0)
    };
    let (length, width) = (2.0 * (d.dot(f).abs() - GRIP_GAP * px), 2.0 * (d.dot(r).abs() - GRIP_GAP * px));
    let size = |l: &mut f32, w: &mut f32, ls: (f32, f32), ws: (f32, f32)| {
        match kind {
            BoxHandle::Length => *l = r1(length.clamp(ls.0, ls.1)),
            _ => *w = r1(width.clamp(ws.0, ws.1)),
        }
        format!("{:.1} × {:.1} m", *l, *w)
    };
    let turn = kind == BoxHandle::Turn;
    st.message = match s {
        Sel::Tremplin(i) => {
            let t = &mut st.data.tremplins[i];
            if turn {
                t.yaw = angle(TremplinData::yaw_along(&lay, c), Vec2::NEG_Y);
                format!("Tremplin : {:.0}°", t.yaw)
            } else {
                format!("Tremplin : {}", size(&mut t.length, &mut t.width, TREMPLIN_LENGTHS, TREMPLIN_WIDTHS))
            }
        }
        Sel::Booster(i) => {
            let b = &mut st.data.boosters[i];
            if turn {
                b.yaw = angle(TremplinData::yaw_along(&lay, c), Vec2::NEG_Y);
                format!("Booster : {:.0}°", b.yaw)
            } else {
                format!("Booster : {}", size(&mut b.length, &mut b.width, BOOST_PAD_LENGTHS, BOOST_PAD_WIDTHS))
            }
        }
        Sel::Station(i) => {
            let s = &mut st.data.stations[i];
            s.yaw = angle(StationData::yaw_along(&lay, c), Vec2::X);
            format!("Station : {:.0}°", s.yaw)
        }
        _ => return,
    };
}

/// Le point est-il sur l'emprise de la station ?
fn station_contains(s: &StationData, p: Vec2) -> bool {
    let (a, b) = s.local(p);
    a >= STATION_A.0 && a <= STATION_A.1 && b >= STATION_B.0 && b <= STATION_B.1
}

/// Poignées de taille d'une bosse : (position, poignée, direction de la flèche)
fn bump_handles(lay: &TrackLayout, b: &BumpData) -> [(Vec2, BumpHandle, Vec2); 4] {
    let u = b.at * TAU;
    let du = b.length * 0.5 / lay.mid_r;
    let r = lay.mid_r + b.offset;
    let (_, fwd, across, _) = lay.frame(u);
    [
        (lay.point(u + du, r), BumpHandle::Length, fwd),
        (lay.point(u - du, r), BumpHandle::Length, -fwd),
        (lay.point(u, r + b.width * 0.5), BumpHandle::Width, across),
        (lay.point(u, r - b.width * 0.5), BumpHandle::Width, -across),
    ]
}

fn paint_at(st: &mut EditorState, at: Vec2) {
    match st.prop_mode {
        PropMode::Paint => st.data.props.painted.push(PaintStroke {
            prop: st.brush_prop.clone(),
            x: at.x,
            z: at.y,
            radius: st.brush_radius,
            density: st.brush_density,
        }),
        PropMode::Erase => {
            let r = st.brush_radius;
            st.data.props.painted.retain(|s| Vec2::new(s.x, s.z).distance(at) > r);
            st.data.props.objects.retain(|o| Vec2::new(o.pos[0], o.pos[2]).distance(at) > r);
            st.selected_object = None;
        }
        PropMode::Place => {}
    }
}

/// Dessin à main levée terminé : la boucle se referme, et ses points sont
/// régularisés (un tous les 5 m) puis lissés
fn finish_drawing(st: &mut EditorState) {
    let pts = std::mem::take(&mut st.drawing);
    let mut len = 0.0;
    for w in pts.windows(2) {
        len += w[0].distance(w[1]);
    }
    if pts.len() < 10 || len < 60.0 {
        st.message = "Dessin trop court : trace une grande boucle (au moins 60 m)".into();
        return;
    }
    let mut ctrl = resample_loop(&pts, 5.0);
    super::panels::smooth_loop(&mut ctrl, 3);
    st.set_points(&ctrl);
    st.data.shape.preset = "libre".into();
    st.reset_shape_base();
    st.freehand = false;
    st.message = format!("Forme dessinée : {:.0} m", len);
}

// ───────────────────────────── Dessin ─────────────────────────────

/// Bandes dans la largeur pour peindre la piste (voir `fill_owners`)
const FILL_STRIPS: usize = 8;

/// Pour chaque coin des bandes de la piste peinte : appartient-il à sa partie
/// de piste ? (vide si la piste ne se chevauche nulle part : une seule bande).
/// Calculé une fois par tracé.
fn fill_owners(st: &mut EditorState, n: usize, step: usize) -> Arc<Vec<bool>> {
    if let Some((l, v)) = &st.fill_cache {
        if Arc::ptr_eq(l, &st.layout) {
            return v.clone();
        }
    }
    let lay = st.layout.clone();
    let cols = n.div_ceil(step) + 1;
    let mut v = Vec::with_capacity(cols * (FILL_STRIPS + 1));
    let mut any = false;
    for c in 0..cols {
        let a = ((c * step) % n) as f32 / n as f32 * TAU;
        for j in 0..=FILL_STRIPS {
            let r = lay.inner_r() + 2.0 * lay.half_w * j as f32 / FILL_STRIPS as f32;
            let own = lay.owns(a, r);
            any |= !own;
            v.push(own);
        }
    }
    let v = Arc::new(if any { v } else { Vec::new() });
    st.fill_cache = Some((lay, v.clone()));
    v
}

fn draw(st: &mut EditorState, painter: &egui::Painter, xf: &Xf, hover: Option<Pos2>) {
    let lay = st.layout.clone();
    let line = |w: f32, c: egui::Color32| egui::Stroke::new(w, c);
    // la piste, colorée selon le sol
    let n = lay.na.max(64);
    let step = (n / 400).max(1);
    let fold = fill_owners(st, n, step);
    let mut k = 0;
    while k < n {
        let a0 = k as f32 / n as f32 * TAU;
        let a1 = ((k + step) as f32 / n as f32) * TAU;
        let mix = lay.soil_mix((a0 + a1) * 0.5, lay.mid_r);
        let mut c = [0.0_f32; 3];
        for (s, w) in SOIL_FILL.iter().zip(mix) {
            c[0] += s.r() as f32 * w;
            c[1] += s.g() as f32 * w;
            c[2] += s.b() as f32 * w;
        }
        let fill = egui::Color32::from_rgb(c[0] as u8, c[1] as u8, c[2] as u8);
        // en bandes dans la largeur : là où la piste se chevauche (virage
        // très serré), les bandes qui appartiennent à l'autre partie de la
        // piste ne sont pas peintes deux fois
        let strips = if fold.is_empty() { 1 } else { FILL_STRIPS };
        for j in 0..strips {
            if !fold.is_empty() && !(fold[k / step * (FILL_STRIPS + 1) + j] || fold[k / step * (FILL_STRIPS + 1) + j + 1] || fold[(k / step + 1) * (FILL_STRIPS + 1) + j] || fold[(k / step + 1) * (FILL_STRIPS + 1) + j + 1]) {
                continue;
            }
            let r0 = lay.inner_r() + 2.0 * lay.half_w * j as f32 / strips as f32;
            let r1 = lay.inner_r() + 2.0 * lay.half_w * (j + 1) as f32 / strips as f32;
            let quad = vec![xf.s(lay.point(a0, r0)), xf.s(lay.point(a1, r0)), xf.s(lay.point(a1, r1)), xf.s(lay.point(a0, r1))];
            painter.add(egui::Shape::convex_polygon(quad, fill, egui::Stroke::NONE));
        }
        k += step;
    }
    // piste retouchée au pinceau : ajoutée (asphalte) et gommée (herbe)
    if let Some(mask) = lay.mask.clone() {
        if st.paint_picture.as_ref().is_none_or(|(l, _)| !Arc::ptr_eq(l, &lay)) {
            // (même peinture qu'avant, ailleurs un réglage a changé : l'image reste bonne)
            let same = st.paint_picture.take().filter(|(l, _)| l.mask.as_ref().is_some_and(|m| Arc::ptr_eq(m, &mask)));
            st.paint_picture = Some((lay.clone(), same.map_or_else(|| paint_picture(&mask, painter.ctx()), |(_, t)| t)));
        }
        if let Some((_, picture)) = &st.paint_picture {
            let (lo, hi) = mask.bounds();
            let uv = egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
            painter.image(picture.id(), egui::Rect::from_min_max(xf.s(lo), xf.s(hi)), uv, egui::Color32::WHITE);
        }
    }
    // coups de pinceau pas encore pris en compte (pendant le tracé)
    for b in st.data.paint.iter().skip(lay.data.paint.len()) {
        draw_brush(painter, xf, b);
    }
    // trait droit ou cercle en train d'être tiré
    let (px, shift) = (1.0 / xf.zoom, painter.ctx().input(|i| i.modifiers.shift));
    let pulled = st.mouse_world.map(|m| st.pulled(m, px, shift)).unwrap_or_default();
    for b in &pulled {
        draw_brush(painter, xf, b);
    }
    // bords (murs), avec la couleur de la zone de jeu sur le bord extérieur ;
    // les morceaux de bord qui passeraient sur la piste (virage trop serré)
    // sont retirés, comme les murs en jeu ; là où le pinceau est passé, ce
    // sont les murs de la piste peinte
    for r in [lay.inner_r(), lay.outer_r()] {
        for run in lay.edge_runs(0.0, TAU, r, 400) {
            let mut piece: Vec<Pos2> = Vec::new();
            for (_, p) in &run {
                if lay.mask.as_ref().is_some_and(|m| m.touched(*p)) {
                    if piece.len() > 1 {
                        painter.add(egui::Shape::line(std::mem::take(&mut piece), line(2.0, egui::Color32::WHITE)));
                    }
                    piece.clear();
                    continue;
                }
                piece.push(xf.s(*p));
            }
            if piece.len() > 1 {
                painter.add(egui::Shape::line(piece, line(2.0, egui::Color32::WHITE)));
            }
        }
    }
    if let Some(mask) = lay.mask.clone() {
        let lines = match &st.wall_cache {
            Some((l, v)) if Arc::ptr_eq(l, &st.layout) => v.clone(),
            _ => {
                let v = Arc::new(mask.wall_lines(0.0));
                st.wall_cache = Some((st.layout.clone(), v.clone()));
                v
            }
        };
        for l in lines.iter() {
            for w in l.windows(2) {
                if mask.wall_zone((w[0] + w[1]) * 0.5) {
                    painter.line_segment([xf.s(w[0]), xf.s(w[1])], line(2.0, egui::Color32::WHITE));
                }
            }
        }
    }
    for z in &lay.zones {
        let steps = ((z.len / TAU * 400.0).ceil() as usize).max(2);
        for run in lay.edge_runs(z.start, z.len, lay.outer_r() + 1.2, steps) {
            painter.add(egui::Shape::line(run.iter().map(|(_, p)| xf.s(*p)).collect(), line(4.0, zone_color(z.kind))));
        }
    }
    // ligne centrale
    let center: Vec<Pos2> = (0..=300).map(|k| xf.s(lay.point(k as f32 / 300.0 * TAU, lay.mid_r))).collect();
    painter.add(egui::Shape::dashed_line(&center, line(1.0, egui::Color32::from_white_alpha(90)), 6.0, 6.0));
    // sens de la course : quelques flèches
    for k in 0..8 {
        let u = (k as f32 + 0.5) / 8.0 * TAU;
        let (p, d, _, _) = lay.frame(u);
        let tip = xf.s(p + d * 3.0);
        let back = xf.s(p - d * 3.0);
        let side = egui::vec2(-(tip - back).y, (tip - back).x) * 0.35;
        painter.add(egui::Shape::convex_polygon(vec![tip, back + side, back - side], egui::Color32::from_white_alpha(120), egui::Stroke::NONE));
    }

    // bosses et creux
    let free = lay.mask.is_some();
    for (i, b) in lay.bumps.iter().enumerate() {
        // (une bosse « toute la largeur » reste dessinée sur la piste d'origine)
        let full = b.offset.abs() < 0.01 && b.width >= lay.half_w * 2.0;
        let (w, lo, hi) = if free && !full {
            (b.width * 0.5, b.offset - b.width * 0.5, b.offset + b.width * 0.5)
        } else {
            let w = (b.width * 0.5).min(lay.half_w);
            (w, (b.offset - w).max(-lay.half_w), (b.offset + w).min(lay.half_w))
        };
        let _ = w;
        let du = b.length * 0.5 / lay.mid_r;
        let mut poly = Vec::new();
        for k in 0..=8 {
            poly.push(xf.s(lay.point(b.u - du + 2.0 * du * k as f32 / 8.0, lay.mid_r + lo)));
        }
        for k in 0..=8 {
            poly.push(xf.s(lay.point(b.u + du - 2.0 * du * k as f32 / 8.0, lay.mid_r + hi)));
        }
        let (fill, edge_c) = if b.height >= 0.0 {
            (egui::Color32::from_rgba_unmultiplied(255, 170, 40, 110), egui::Color32::from_rgb(255, 190, 60))
        } else {
            (egui::Color32::from_rgba_unmultiplied(40, 120, 255, 110), egui::Color32::from_rgb(90, 160, 255))
        };
        let selected = st.tool == Tool::Bumps && (st.selected_bump == Some(i) || st.selection.contains(&Sel::Bump(i)));
        // (polygone pas forcément convexe dans les virages : contour + remplissage en bandes)
        for k in 0..8 {
            let q = vec![poly[k], poly[k + 1], poly[17 - k - 1], poly[17 - k]];
            painter.add(egui::Shape::convex_polygon(q, fill, egui::Stroke::NONE));
        }
        let mut outline = poly.clone();
        outline.push(poly[0]);
        painter.add(egui::Shape::line(outline, line(if selected { 3.0 } else { 1.5 }, edge_c)));
        let c = xf.s(lay.point(b.u, lay.mid_r + b.offset.clamp(lo, hi)));
        painter.text(c, egui::Align2::CENTER_CENTER, format!("{:+.1} m", b.height), egui::FontId::proportional(13.0), egui::Color32::WHITE);
    }

    // stations essence : emprise, îlot, places numérotées
    for (i, s) in lay.data.stations.iter().enumerate() {
        let selected = st.tool == Tool::Bumps && (st.selected_station == Some(i) || st.selection.contains(&Sel::Station(i)));
        let ok = station_on_track(&lay, s);
        let fp: Vec<Pos2> = s.footprint().iter().map(|p| xf.s(*p)).collect();
        let fill = if ok { egui::Color32::from_rgba_unmultiplied(30, 160, 60, 90) } else { egui::Color32::from_rgba_unmultiplied(200, 60, 60, 90) };
        painter.add(egui::Shape::convex_polygon(fp.clone(), fill, line(if selected { 3.0 } else { 1.5 }, egui::Color32::from_rgb(40, 200, 80))));
        let quad = |a0: f32, a1: f32, b0: f32, b1: f32| vec![xf.s(s.world(a0, b0)), xf.s(s.world(a1, b0)), xf.s(s.world(a1, b1)), xf.s(s.world(a0, b1))];
        painter.add(egui::Shape::convex_polygon(quad(-5.5, 5.5, -0.75, 0.75), egui::Color32::from_rgb(200, 60, 50), egui::Stroke::NONE));
        painter.add(egui::Shape::convex_polygon(quad(-3.75, 3.75, 5.5, 8.5), egui::Color32::from_rgb(230, 230, 225), egui::Stroke::NONE));
        for (k, (a0, a1, b0, b1)) in STATION_BAYS.iter().enumerate() {
            let mut q = quad(*a0, *a1, *b0, *b1);
            q.push(q[0]);
            painter.add(egui::Shape::line(q, line(1.0, egui::Color32::WHITE)));
            painter.text(xf.s(s.world((a0 + a1) * 0.5, (b0 + b1) * 0.5)), egui::Align2::CENTER_CENTER, format!("{}", k + 1), egui::FontId::proportional(12.0), egui::Color32::WHITE);
        }
        painter.text(xf.s(s.world(0.0, -5.8)), egui::Align2::CENTER_CENTER, "STATION", egui::FontId::proportional(13.0), egui::Color32::WHITE);
        // (sens de circulation)
        let tip = xf.s(s.world(9.5, 0.0));
        let back = xf.s(s.world(7.5, 0.0));
        let side = egui::vec2(-(tip - back).y, (tip - back).x) * 0.4;
        painter.add(egui::Shape::convex_polygon(vec![tip, back + side, back - side], egui::Color32::from_rgb(40, 200, 80), egui::Stroke::NONE));
    }

    // tremplins : emprise de plus en plus claire vers le sommet, flèche de montée
    for (i, t) in lay.data.tremplins.iter().enumerate() {
        let selected = st.tool == Tool::Bumps && (st.selected_tremplin == Some(i) || st.selection.contains(&Sel::Tremplin(i)));
        let (l, w, h) = t.size();
        let (l, w) = (l * 0.5, w * 0.5);
        const BANDS: usize = 8;
        for k in 0..BANDS {
            let (a, b) = (k as f32 / BANDS as f32, (k + 1) as f32 / BANDS as f32);
            let (u0, u1) = (l * (2.0 * a - 1.0), l * (2.0 * b - 1.0));
            let c = |x: f32, y: f32| (x + (y - x) * b) as u8;
            let fill = egui::Color32::from_rgb(c(70.0, 200.0), c(45.0, 110.0), c(35.0, 60.0));
            painter.add(egui::Shape::convex_polygon(vec![xf.s(t.world(u0, -w)), xf.s(t.world(u0, w)), xf.s(t.world(u1, w)), xf.s(t.world(u1, -w))], fill, egui::Stroke::NONE));
        }
        let mut edge: Vec<Pos2> = t.footprint().iter().map(|p| xf.s(*p)).collect();
        painter.add(egui::Shape::line(vec![edge[2], edge[3]], line(4.0, egui::Color32::from_rgb(217, 162, 30))));
        edge.push(edge[0]);
        painter.add(egui::Shape::line(edge, line(if selected { 3.0 } else { 1.5 }, if selected { egui::Color32::WHITE } else { egui::Color32::from_rgb(240, 150, 70) })));
        // (sens de la montée)
        let s = l.min(w);
        painter.add(egui::Shape::convex_polygon(vec![xf.s(t.world(s * 0.6, 0.0)), xf.s(t.world(-s * 0.4, s * 0.5)), xf.s(t.world(-s * 0.4, -s * 0.5))], egui::Color32::from_rgba_unmultiplied(255, 255, 255, 170), egui::Stroke::NONE));
        painter.text(xf.s(t.world(-l, 0.0)), egui::Align2::CENTER_CENTER, format!("{h:.1} m"), egui::FontId::proportional(13.0), egui::Color32::WHITE);
    }

    // boosters : plaque sombre, flèches dans le sens de la poussée ; et celui
    // qu'on est en train de tracer
    let drawing = match (st.drag, st.mouse_world) {
        (Drag::NewBooster(a), Some(m)) => Some(BoostPadData::drawn(&lay, a, m)),
        _ => None,
    };
    for (i, b) in lay.data.boosters.iter().chain(&drawing).enumerate() {
        let new = i >= lay.data.boosters.len();
        let selected = new || st.tool == Tool::Bumps && (st.selected_booster == Some(i) || st.selection.contains(&Sel::Booster(i)));
        let (l, w) = b.size();
        let mut edge: Vec<Pos2> = b.footprint().iter().map(|p| xf.s(*p)).collect();
        painter.add(egui::Shape::convex_polygon(edge.clone(), egui::Color32::from_rgb(45, 45, 52), egui::Stroke::NONE));
        // (autant de flèches qu'en jeu, à peu près)
        let n = ((l / 1.2) as usize).clamp(1, 32);
        let (arm, half) = ((w * 0.3).min(l * 0.3), w * 0.36);
        for k in 0..n {
            let tip = l * ((k as f32 + 0.5) / n as f32 - 0.5) + arm * 0.5;
            let pts = vec![xf.s(b.world(tip - arm, -half)), xf.s(b.world(tip, 0.0)), xf.s(b.world(tip - arm, half))];
            painter.add(egui::Shape::line(pts, line((0.3 * xf.zoom).clamp(1.0, 8.0), egui::Color32::from_rgb(255, 150, 40))));
        }
        edge.push(edge[0]);
        painter.add(egui::Shape::line(edge, line(if selected { 3.0 } else { 1.5 }, if selected { egui::Color32::WHITE } else { egui::Color32::from_rgb(240, 190, 40) })));
        if new {
            let low = b.footprint().iter().map(|p| xf.s(*p)).fold(xf.s(b.center()), |a, p| if p.y > a.y { p } else { a });
            painter.text(low + egui::vec2(0.0, 6.0), egui::Align2::CENTER_TOP, format!("{l:.1} × {w:.1} m"), egui::FontId::proportional(13.0), egui::Color32::WHITE);
        }
    }

    // ligne de départ (damier) et départ du camion ; ni l'une ni l'autre au bac à sable
    if !lay.data.sandbox {
        let a = lay.start_u;
        let p0 = lay.point(a, lay.inner_r());
        let p1 = lay.point(a, lay.outer_r());
        let cells = 10;
        for k in 0..cells {
            let q0 = p0.lerp(p1, k as f32 / cells as f32);
            let q1 = p0.lerp(p1, (k + 1) as f32 / cells as f32);
            let c = if k % 2 == 0 { egui::Color32::WHITE } else { egui::Color32::BLACK };
            painter.line_segment([xf.s(q0), xf.s(q1)], line(5.0, c));
        }
        painter.text(xf.s(lay.point(a, lay.outer_r() + 4.0)), egui::Align2::CENTER_CENTER, "Départ", egui::FontId::proportional(14.0), egui::Color32::WHITE);
        // camion : un rectangle bleu dans le sens de la course
        draw_truck_path(st, painter, xf);
        let (_, _, fwd, pivot) = truck_pose_on(&lay, lay.truck_u);
        let right = Vec2::new(-fwd.y, fwd.x);
        let rear = pivot - fwd * (TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.5);
        let len = TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN;
        let hw = TRUCK_HALF_WIDTH;
        let pts = vec![
            xf.s(rear - right * hw),
            xf.s(rear + fwd * len - right * hw),
            xf.s(rear + fwd * len + right * hw),
            xf.s(rear + right * hw),
        ];
        painter.add(egui::Shape::convex_polygon(pts, egui::Color32::from_rgb(40, 80, 220), line(1.0, egui::Color32::WHITE)));
        painter.text(xf.s(pivot + fwd * 3.0), egui::Align2::CENTER_CENTER, "Camion", egui::FontId::proportional(12.0), egui::Color32::WHITE);
    }

    // zones : lignes de début / fin, et leur nom
    if st.tool == Tool::Zones {
        for (i, z) in lay.zones.iter().enumerate() {
            let selected = st.selected_zone == Some(i);
            for (k, u) in [z.start, z.start + z.len].into_iter().enumerate() {
                let p0 = xf.s(lay.point(u, lay.inner_r()));
                let p1 = xf.s(lay.point(u, lay.outer_r()));
                painter.line_segment([p0, p1], line(if selected { 3.0 } else { 2.0 }, zone_color(z.kind)));
                let h = xf.s(lay.point(u, lay.mid_r));
                painter.circle(h, 7.0, if k == 0 { zone_color(z.kind) } else { egui::Color32::BLACK }, line(2.0, zone_color(z.kind)));
            }
            let mid = xf.s(lay.point(z.start + z.len * 0.5, lay.mid_r));
            painter.text(mid, egui::Align2::CENTER_CENTER, format!("{}\n{}", z.kind.label(), z.soil.label()), egui::FontId::proportional(14.0), egui::Color32::WHITE);
        }
    }

    // décor : zones peintes, props qui y apparaîtront, objets
    let strokes = &lay.data.props.painted;
    if st.scatter_cache.0 != *strokes {
        let mut pts = Vec::new();
        for (k, s) in strokes.iter().enumerate() {
            pts.extend(crate::world::build::scatter_points(&lay, s, k as u32).into_iter().map(|(p, _, _)| p));
        }
        st.scatter_cache = (strokes.clone(), pts);
    }
    for s in strokes {
        painter.circle_filled(xf.s(Vec2::new(s.x, s.z)), s.radius * xf.zoom, egui::Color32::from_rgba_unmultiplied(120, 255, 120, 18));
    }
    for p in &st.scatter_cache.1 {
        painter.circle_filled(xf.s(*p), (1.6 * xf.zoom).max(2.0), egui::Color32::from_rgb(25, 95, 35));
    }
    for (i, o) in lay.data.props.objects.iter().enumerate() {
        let p = xf.s(Vec2::new(o.pos[0], o.pos[2]));
        let selected = st.tool == Tool::Props && (st.selected_object == Some(i) || st.selection.contains(&Sel::Object(i)));
        if o.model == PROP_TREE {
            // (sur la piste : il n'apparaîtra pas en jeu)
            let hidden = crate::world::build::tree_on_track(&lay, Vec2::new(o.pos[0], o.pos[2]));
            let fill = if hidden { egui::Color32::from_rgba_unmultiplied(200, 60, 60, 90) } else { egui::Color32::from_rgb(25, 95, 35) };
            painter.circle(p, (2.0 * o.scale * xf.zoom).max(3.0), fill, line(if selected { 2.5 } else { 1.0 }, egui::Color32::WHITE));
        } else {
            let r = (1.5 * o.scale * xf.zoom).clamp(4.0, 60.0);
            let yaw = o.rot[1].to_radians();
            let d = egui::vec2(-yaw.sin(), -yaw.cos()) * r;
            painter.rect_filled(egui::Rect::from_center_size(p, egui::vec2(r * 1.4, r * 1.4)), 2.0, egui::Color32::from_rgb(150, 110, 70));
            painter.line_segment([p, p + d], line(2.0, egui::Color32::WHITE));
            if selected {
                painter.rect_stroke(egui::Rect::from_center_size(p, egui::vec2(r * 1.6, r * 1.6)), 2.0, line(2.5, egui::Color32::WHITE), egui::StrokeKind::Outside);
            }
            // ses collisions
            for s in solids_of(o) {
                let red = egui::Color32::from_rgb(255, 90, 70);
                let fill = egui::Color32::from_rgba_unmultiplied(255, 90, 70, if selected { 70 } else { 35 });
                if s.round {
                    painter.circle(xf.s(s.center), s.half.x * xf.zoom, fill, line(1.5, red));
                } else {
                    painter.add(egui::Shape::convex_polygon(s.corners().map(|c| xf.s(c)).to_vec(), fill, line(1.5, red)));
                }
            }
        }
    }

    // forme : points de contrôle
    if st.tool == Tool::Shape && !st.freehand {
        for p in &lay.data.shape.points {
            painter.circle(xf.s(Vec2::new(p[0], p[1])), 4.0, egui::Color32::WHITE, line(1.0, egui::Color32::BLACK));
        }
    }
    // dessin en cours
    if st.drawing.len() > 1 {
        let pts: Vec<Pos2> = st.drawing.iter().map(|p| xf.s(*p)).collect();
        painter.add(egui::Shape::line(pts, line(3.0, egui::Color32::YELLOW)));
        painter.line_segment([xf.s(*st.drawing.last().unwrap()), xf.s(st.drawing[0])], line(1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 0, 120)));
    }
    // poignées du tremplin, du booster ou de la station choisie
    if let Some(s) = st.single_box().filter(|_| st.tool == Tool::Bumps) {
        for (p, kind, dir) in box_handles(st, s, px) {
            let c = xf.s(p);
            let d = egui::vec2(dir.x, dir.y) * 9.0;
            if kind == BoxHandle::Turn {
                painter.line_segment([c - d * (TURN_STEM / 9.0), c], line(1.5, egui::Color32::from_white_alpha(160)));
                painter.circle(c, 8.0, egui::Color32::from_rgb(255, 210, 63), line(1.5, egui::Color32::BLACK));
                // (petit arc fléché : ça tourne)
                let arc: Vec<Pos2> = (0..=10).map(|k| c + egui::Vec2::angled(-2.6 + 4.4 * k as f32 / 10.0) * 4.2).collect();
                painter.add(egui::Shape::line(arc, line(1.6, egui::Color32::BLACK)));
            } else {
                let n = egui::vec2(-d.y, d.x) * 0.7;
                painter.add(egui::Shape::convex_polygon(vec![c + d, c - d * 0.3 + n, c - d * 0.3 - n], egui::Color32::WHITE, line(1.0, egui::Color32::BLACK)));
            }
        }
    }
    // poignées de taille de la bosse choisie (flèches à glisser)
    if st.tool == Tool::Bumps && st.selection.len() <= 1 {
        if let Some(b) = st.selected_bump.and_then(|i| st.data.bumps.get(i)) {
            for (p, _, dir) in bump_handles(&lay, b) {
                let c = xf.s(p);
                let d = egui::vec2(dir.x, dir.y) * 9.0;
                let n = egui::vec2(-d.y, d.x) * 0.7;
                painter.add(egui::Shape::convex_polygon(vec![c + d, c - d * 0.3 + n, c - d * 0.3 - n], egui::Color32::WHITE, line(1.0, egui::Color32::BLACK)));
            }
        }
    }
    // sélection en cours : un anneau autour de chaque élément
    if st.selection.len() > 1 {
        for s in &st.selection {
            if let Some(p) = st.sel_pos(*s) {
                painter.circle_stroke(xf.s(p), 11.0, line(2.0, egui::Color32::from_rgb(255, 230, 80)));
            }
        }
    }
    // rectangle de sélection
    if let (Drag::BoxSelect(start), Some(h)) = (st.drag, hover) {
        let r = egui::Rect::from_two_pos(xf.s(start), h);
        painter.rect_filled(r, 0.0, egui::Color32::from_rgba_unmultiplied(255, 230, 80, 25));
        painter.rect_stroke(r, 0.0, line(1.5, egui::Color32::from_rgb(255, 230, 80)), egui::StrokeKind::Inside);
    }
    // pinceau de piste
    if st.tool == Tool::Brush {
        if let Some(h) = hover {
            let c = match (st.stroke_act, st.stroke_zone) {
                (StrokeAct::Erase, _) => egui::Color32::from_rgb(255, 90, 90),
                (_, Some(z)) => zone_color(z),
                _ => egui::Color32::from_rgb(220, 220, 220),
            };
            let circle = st.stroke_tool == StrokeTool::Circle;
            // (disque plein : l'épaisseur du trait ne sert pas)
            if !(circle && st.circle_full) {
                painter.circle_stroke(h, st.track_brush_radius * xf.zoom, line(1.5, c));
            }
            // ce que l'aimant va accrocher
            let snap = st.snap_at(xf.w(h), px);
            for s in snap.iter().chain(st.stroke_from.iter().filter(|s| s.radius.is_some())) {
                let at = xf.s(s.at);
                let yellow = egui::Color32::from_rgb(255, 230, 80);
                if s.radius.is_some() {
                    painter.circle(at, 6.0, yellow, line(1.5, egui::Color32::BLACK));
                } else {
                    painter.circle_stroke(at, 6.0, line(2.5, yellow));
                }
            }
            if !pulled.is_empty() {
                let text = match (pulled[0].ring, st.stroke_tool) {
                    (Some(r), _) => format!("rayon {r:.1} m"),
                    (None, StrokeTool::Circle) => format!("rayon {:.1} m", pulled[0].radius),
                    _ => format!("{:.0} m", EditorState::stroke_length(&pulled)),
                };
                painter.text(h + egui::vec2(14.0, -14.0), egui::Align2::LEFT_BOTTOM, text, egui::FontId::proportional(15.0), egui::Color32::WHITE);
            }
        }
    }
    // pinceau
    if st.tool == Tool::Props && st.prop_mode != PropMode::Place {
        if let Some(h) = hover {
            let c = if st.prop_mode == PropMode::Erase { egui::Color32::from_rgb(255, 90, 90) } else { egui::Color32::from_rgb(160, 255, 160) };
            painter.circle_stroke(h, st.brush_radius * xf.zoom, line(1.5, c));
        }
    }
    // échelle
    let r = xf.rect;
    let meters = [5.0, 10.0, 20.0, 50.0, 100.0].into_iter().find(|m| m * xf.zoom > 80.0).unwrap_or(200.0);
    let a = Pos2::new(r.left() + 16.0, r.bottom() - 16.0);
    painter.line_segment([a, a + egui::vec2(meters * xf.zoom, 0.0)], line(3.0, egui::Color32::WHITE));
    painter.text(a + egui::vec2(0.0, -6.0), egui::Align2::LEFT_BOTTOM, format!("{meters} m"), egui::FontId::proportional(13.0), egui::Color32::WHITE);
}
