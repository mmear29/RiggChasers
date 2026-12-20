//! La vue de dessus de l'éditeur : dessin du circuit et manipulations à la souris.

use super::panels::zone_color;
use super::*;

type Pos2 = egui::Pos2;

const SOIL_FILL: [egui::Color32; 3] = [
    egui::Color32::from_rgb(70, 150, 60),
    egui::Color32::from_rgb(150, 150, 145),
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

fn interact(st: &mut EditorState, resp: &egui::Response, xf: &Xf) {
    let primary_pressed = resp.drag_started_by(egui::PointerButton::Primary) || resp.clicked_by(egui::PointerButton::Primary);
    let primary_down = resp.dragged_by(egui::PointerButton::Primary) || resp.is_pointer_button_down_on();
    let released = resp.drag_stopped() || resp.clicked();
    let Some(mouse_s) = resp.interact_pointer_pos().or(resp.hover_pos()) else {
        return;
    };
    let mouse = xf.w(mouse_s);
    let lay = st.layout.clone();
    let on_track = {
        let (_, off) = frac_at(&lay, mouse);
        off.abs() <= lay.half_w + 1.0
    };
    let px = 1.0 / xf.zoom; // un pixel en mètres

    // ── début d'une action ──
    if primary_pressed && st.drag == Drag::None {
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
                    if st.place_truck {
                        st.data.truck_start = f;
                        st.drag = Drag::TruckStart;
                    } else {
                        st.data.start = f;
                        st.drag = Drag::Start;
                    }
                }
            }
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
                let hit = st.data.bumps.iter().enumerate().find(|(_, b)| {
                    let along = wrap_pi_f((f - b.at) * TAU) * lay.mid_r;
                    along.abs() <= b.length * 0.5 && (off - b.offset).abs() <= b.width.min(lay.half_w * 2.0) * 0.5
                });
                if let Some((i, _)) = hit {
                    st.selected_bump = Some(i);
                    st.drag = Drag::Bump(i);
                } else if on_track {
                    let h = if st.new_bump_dip { -0.8 } else { 1.0 };
                    st.data.bumps.push(BumpData { at: f, offset: 0.0, length: 10.0, width: lay.half_w * 2.0 + 20.0, height: h });
                    st.selected_bump = Some(st.data.bumps.len() - 1);
                    st.drag = Drag::Bump(st.data.bumps.len() - 1);
                }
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
                        st.selected_object = Some(i);
                    } else {
                        st.data.props.objects.push(PropObject {
                            model: st.place_model.clone(),
                            pos: [mouse.x, 0.0, mouse.y],
                            rot: [0.0; 3],
                            scale: 1.0,
                        });
                        st.selected_object = Some(st.data.props.objects.len() - 1);
                    }
                    st.drag = Drag::Object(st.selected_object.unwrap_or(0));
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
            Drag::Start | Drag::TruckStart => {
                let (f, _) = frac_at(&lay, mouse);
                if st.drag == Drag::Start {
                    st.data.start = f;
                } else {
                    st.data.truck_start = f;
                }
            }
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
                        // (une bosse sur toute la largeur reste centrée)
                        if b.width < lay.half_w * 2.0 {
                            b.offset = off.clamp(-lay.half_w, lay.half_w);
                        }
                    }
                }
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
        st.drag = Drag::None;
    }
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
    // bords (murs), avec la couleur de la zone de jeu sur le bord extérieur ;
    // les morceaux de bord qui passeraient sur la piste (virage trop serré)
    // sont retirés, comme les murs en jeu
    for r in [lay.inner_r(), lay.outer_r()] {
        for run in lay.edge_runs(0.0, TAU, r, 400) {
            painter.add(egui::Shape::line(run.iter().map(|(_, p)| xf.s(*p)).collect(), line(2.0, egui::Color32::WHITE)));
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
    for (i, b) in lay.bumps.iter().enumerate() {
        let w = (b.width * 0.5).min(lay.half_w);
        let lo = (b.offset - w).max(-lay.half_w);
        let hi = (b.offset + w).min(lay.half_w);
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
        let selected = st.selected_bump == Some(i) && st.tool == Tool::Bumps;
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

    // ligne de départ (damier) et départ du camion
    {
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
        let (_, yaw, fwd, pivot) = truck_pose(lay.truck_u);
        let _ = yaw;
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
        let selected = st.selected_object == Some(i) && st.tool == Tool::Props;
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
