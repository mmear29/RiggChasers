//! Le « crayon » du HUD : dessine avec les coordonnées de la maquette
//! (1920 x 1080), à la bonne taille sur n'importe quel écran. On l'accroche
//! d'abord à un bord ou un coin de l'écran (`at`), puis on dessine.

use crate::*;
use bevy_egui::egui::{self, epaint, Color32, FontFamily, Pos2, Stroke, Vec2 as V2};
use std::sync::Arc;

/// Polices du HUD : chiffres et titres, puis texte du chat (licence libre
/// OFL, à côté des fichiers)
const TITLE_FONT: &str = "hud_titre";
const TEXT_FONT: &str = "hud_texte";
/// Celle des menus
const MENU_FONT: &str = "menus";

pub(crate) fn menu_font() -> FontFamily {
    FontFamily::Name(MENU_FONT.into())
}

/// Contour bleu marine de tout ce qui est écrit
pub(crate) const NAVY: Color32 = Color32::from_rgb(0x14, 0x26, 0x4A);
pub(crate) const WHITE: Color32 = Color32::WHITE;

/// Ajoute les polices du HUD à egui ; faux tant qu'elles ne sont pas prêtes
/// (elles arrivent à l'image suivante)
pub(crate) fn hud_fonts_ready(ctx: &egui::Context) -> bool {
    let title = FontFamily::Name(TITLE_FONT.into());
    if ctx.fonts(|f| f.families().contains(&title)) {
        return true;
    }
    let mut defs = egui::FontDefinitions::default();
    let fallback = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    for (name, bytes) in [
        (TITLE_FONT, include_bytes!("../../assets/fonts/SairaStencilOne-Regular.ttf").as_slice()),
        (TEXT_FONT, include_bytes!("../../assets/fonts/SairaCondensed-SemiBold.ttf").as_slice()),
        (MENU_FONT, include_bytes!("../../assets/fonts/DejaVuSans-Bold.ttf").as_slice()),
    ] {
        defs.font_data.insert(name.into(), Arc::new(egui::FontData::from_static(bytes)));
        // (signes absents de la police, comme ∞ : ceux d'egui)
        let list = std::iter::once(name.to_string()).chain(fallback.iter().cloned()).collect();
        defs.families.insert(FontFamily::Name(name.into()), list);
    }
    ctx.set_fonts(defs);
    false
}

/// Format du texte du chat, à la taille `size` (déjà mise à l'échelle)
pub(crate) fn chat_format(size: f32, color: Color32) -> egui::TextFormat {
    egui::TextFormat { font_id: egui::FontId::new(size, FontFamily::Name(TEXT_FONT.into())), color, italics: true, ..Default::default() }
}

/// Couleur `t` (0 à 1) d'un dégradé
pub(crate) fn blend(colors: &[Color32], t: f32) -> Color32 {
    let t = t.clamp(0.0, 0.9999) * (colors.len() - 1) as f32;
    let i = t as usize;
    colors[i].lerp_to_gamma(colors[i + 1], t.fract())
}

/// Écriture : taille, couleur, place (0 : commence là, 0,5 : centrée, 1 : finit là)
#[derive(Clone, Copy)]
pub(crate) struct Ink {
    pub(crate) size: f32,
    pub(crate) color: Color32,
    pub(crate) align: f32,
    /// Épaisseur du contour
    pub(crate) edge: f32,
    pub(crate) spacing: f32,
    /// Couleur du contour
    pub(crate) rim: Color32,
}

pub(crate) fn ink(size: f32, color: Color32) -> Ink {
    Ink { size, color, align: 0.0, edge: 2.0, spacing: 0.0, rim: NAVY }
}

impl Ink {
    pub(crate) fn mid(self) -> Self {
        Ink { align: 0.5, ..self }
    }
    pub(crate) fn end(self) -> Self {
        Ink { align: 1.0, ..self }
    }
    pub(crate) fn edge(self, edge: f32) -> Self {
        Ink { edge, ..self }
    }
}

pub(crate) struct Pen {
    pub(crate) painter: egui::Painter,
    screen: egui::Rect,
    /// Points d'écran par point de maquette
    pub(crate) s: f32,
    origin: Pos2,
    /// Opacité de ce qu'on dessine
    pub(crate) fade: f32,
}

impl Pen {
    pub(crate) fn new(ctx: &egui::Context) -> Self {
        let screen = ctx.screen_rect();
        let s = (screen.width() / 1920.0).min(screen.height() / 1080.0) * HUD_SCALE.get();
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("hud")));
        Pen { painter, screen, s, origin: screen.min, fade: 1.0 }
    }

    /// Même crayon, dans une part de l'écran (multijoueur local)
    pub(crate) fn in_view(ctx: &egui::Context, part: Rect, zoom: f32) -> Self {
        let mut pen = Pen::new(ctx);
        let (at, size) = (pen.screen.min, pen.screen.size());
        let corner = |p: Vec2| at + size * V2::new(p.x, p.y);
        pen.screen = egui::Rect::from_min_max(corner(part.min), corner(part.max));
        pen.painter = pen.painter.with_clip_rect(pen.screen);
        pen.s = (pen.screen.width() / 1920.0).min(pen.screen.height() / 1080.0) * zoom;
        pen.origin = pen.screen.min;
        pen
    }

    /// Crayon de la maquette tactile : son coin haut gauche, et sa taille
    pub(crate) fn canvas(ctx: &egui::Context, origin: Vec2, s: f32) -> Self {
        Pen { origin: Pos2::new(origin.x, origin.y), s, ..Pen::new(ctx) }
    }

    /// Le même crayon, qui dessine une partie de la maquette 1920 x 1080 dans
    /// celle-ci : son point `from` arrive ici en `to`, agrandi `k` fois
    pub(crate) fn lens(&self, from: (f32, f32), to: (f32, f32), k: f32) -> Self {
        let s = self.s * k;
        Pen { painter: self.painter.clone(), screen: self.screen, s, origin: self.p(to.0, to.1) - V2::new(from.0, from.1) * s, fade: 1.0 }
    }

    /// S'accroche à un coin ou un bord : 0 à gauche (en haut), 0,5 au
    /// milieu, 1 à droite (en bas)
    pub(crate) fn at(&mut self, x: f32, y: f32) {
        self.origin = self.screen.min + self.screen.size() * V2::new(x, y) - V2::new(1920.0 * x, 1080.0 * y) * self.s;
    }

    /// Décale ce qu'on dessine ensuite (points de maquette)
    pub(crate) fn shift(&mut self, x: f32, y: f32) {
        self.origin += V2::new(x, y) * self.s;
    }

    /// Point de la maquette -> point de l'écran
    pub(crate) fn p(&self, x: f32, y: f32) -> Pos2 {
        self.origin + V2::new(x, y) * self.s
    }

    /// Largeur de l'écran, en points de maquette
    pub(crate) fn view_width(&self) -> f32 {
        self.screen.width() / self.s
    }

    /// Hauteur de l'écran -> hauteur dans la maquette
    pub(crate) fn to_y(&self, y: f32) -> f32 {
        (y - self.origin.y) / self.s
    }

    fn c(&self, color: Color32) -> Color32 {
        if self.fade >= 1.0 { color } else { color.gamma_multiply(self.fade) }
    }

    pub(crate) fn rect(&self, x: f32, y: f32, w: f32, h: f32, round: f32, color: Color32) {
        self.painter.rect_filled(egui::Rect::from_min_size(self.p(x, y), V2::new(w, h) * self.s), round * self.s, self.c(color));
    }

    pub(crate) fn disc(&self, x: f32, y: f32, r: f32, color: Color32) {
        self.painter.circle_filled(self.p(x, y), r * self.s, self.c(color));
    }

    pub(crate) fn ring(&self, x: f32, y: f32, r: f32, width: f32, color: Color32) {
        self.painter.circle_stroke(self.p(x, y), r * self.s, Stroke::new(width * self.s, self.c(color)));
    }

    /// Part (0 à 1) d'un cercle, depuis le haut, dans le sens des aiguilles
    pub(crate) fn arc(&self, x: f32, y: f32, r: f32, width: f32, share: f32, color: Color32) {
        if share >= 0.999 {
            return self.ring(x, y, r, width, color);
        }
        let n = (share * 48.0).ceil().max(1.0) as usize;
        if share > 0.0 {
            let pts: Vec<(f32, f32)> = (0..=n)
                .map(|k| {
                    let a = share * TAU * k as f32 / n as f32;
                    (x + r * a.sin(), y - r * a.cos())
                })
                .collect();
            self.line(&pts, width, color, false);
        }
    }

    pub(crate) fn line(&self, pts: &[(f32, f32)], width: f32, color: Color32, closed: bool) {
        let points: Vec<Pos2> = pts.iter().map(|(x, y)| self.p(*x, *y)).collect();
        let stroke = Stroke::new(width * self.s, self.c(color));
        self.painter.add(if closed { epaint::PathShape::closed_line(points, stroke) } else { epaint::PathShape::line(points, stroke) });
    }

    /// Forme pleine, sans creux
    pub(crate) fn shape(&self, pts: &[(f32, f32)], color: Color32) {
        let points = pts.iter().map(|(x, y)| self.p(*x, *y)).collect();
        self.painter.add(epaint::PathShape::convex_polygon(points, self.c(color), Stroke::NONE));
    }

    /// Cœur centré en (x, y)
    pub(crate) fn heart(&self, x: f32, y: f32, k: f32, full: bool) {
        // une moitié (creux du haut, tour, pointe), et l'autre en miroir
        let curve = |a: V2, b: V2, c: V2, d: V2, t: f32| {
            let u = 1.0 - t;
            a * (u * u * u) + b * (3.0 * u * u * t) + c * (3.0 * u * t * t) + d * (t * t * t)
        };
        let v = V2::new;
        let mut half: Vec<V2> = (0..6).map(|i| curve(v(0.0, -7.0), v(0.0, -9.0), v(3.0, -14.0), v(9.0, -14.0), i as f32 / 6.0)).collect();
        half.extend((0..=8).map(|i| curve(v(9.0, -14.0), v(20.0, -14.0), v(22.0, 4.0), v(0.0, 18.0), i as f32 / 8.0)));
        let fill = if full { Color32::from_rgb(0xFF, 0x2E, 0x6E) } else { NAVY };
        for side in [1.0, -1.0] {
            let pts: Vec<(f32, f32)> = half.iter().map(|q| (x + q.x * side * k, y + q.y * k)).collect();
            self.shape(&pts, fill);
        }
        self.line(&[(x, y - 6.0 * k), (x, y + 16.0 * k)], 1.6 * k, fill, false);
        let around: Vec<(f32, f32)> = half.iter().map(|q| (x + q.x * k, y + q.y * k)).chain(half.iter().rev().skip(1).map(|q| (x - q.x * k, y + q.y * k))).collect();
        self.line(&around[..around.len() - 1], 3.0 * k, WHITE, true);
    }

    /// Barre à cases : fond marine, dégradé sur la partie pleine
    pub(crate) fn cells(&self, (x, y, w, h): (f32, f32, f32, f32), n: usize, share: f32, colors: &[Color32]) {
        self.rect(x, y, w, h, 4.0, NAVY);
        let step = (w - 6.0) / n as f32;
        let full = (share * n as f32).round() as usize;
        // (il reste quelque chose : au moins une case)
        let full = if share > 0.0 { full.max(1) } else { 0 };
        for k in 0..n {
            let color = if k < full { blend(colors, k as f32 / n as f32) } else { Color32::from_rgb(0x2D, 0x43, 0x73) };
            self.rect(x + 3.0 + k as f32 * step, y + 3.0, step - 2.0, h - 6.0, 1.0, color);
        }
    }

    fn layout(&self, text: &str, ink: Ink, family: &'static str, italics: bool) -> Arc<egui::Galley> {
        let format = egui::TextFormat {
            font_id: egui::FontId::new(ink.size * self.s, FontFamily::Name(family.into())),
            extra_letter_spacing: ink.spacing * self.s,
            color: Color32::PLACEHOLDER,
            italics,
            ..Default::default()
        };
        self.painter.layout_job(egui::text::LayoutJob::single_section(text.to_string(), format))
    }

    /// Texte penché, sans contour, centré en (x, y)
    pub(crate) fn tilted(&self, x: f32, y: f32, text: &str, ink: Ink, angle: f32) {
        let galley = self.layout(text, ink, TITLE_FONT, false);
        let turn = egui::emath::Rot2::from_angle(angle);
        let at = self.p(x, y) - turn * (galley.size() * 0.5);
        let color = self.c(ink.color);
        self.painter.add(epaint::TextShape::new(at, galley, color).with_override_text_color(color).with_angle(angle));
    }

    /// Rectangle en dégradé de haut en bas : (hauteur de 0 à 1, couleur)
    pub(crate) fn shade(&self, (x, y, w, h): (f32, f32, f32, f32), steps: &[(f32, Color32)]) {
        let mut mesh = epaint::Mesh::default();
        for (i, (t, color)) in steps.iter().enumerate() {
            for side in [x, x + w] {
                mesh.colored_vertex(self.p(side, y + h * t), self.c(*color));
            }
            if i > 0 {
                let n = i as u32 * 2;
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n - 1, n, n + 1);
            }
        }
        self.painter.add(mesh);
    }

    /// Largeur d'un texte, en points de maquette
    pub(crate) fn width(&self, text: &str, ink: Ink) -> f32 {
        self.layout(text, ink, TITLE_FONT, true).size().x / self.s
    }

    /// Pareil, pour les petites lettres droites
    pub(crate) fn letters_width(&self, text: &str, ink: Ink) -> f32 {
        self.layout(text, ink, TEXT_FONT, false).size().x / self.s
    }

    /// Écrit avec un contour ; `y` est la ligne sur laquelle posent les
    /// lettres. Renvoie la largeur.
    pub(crate) fn text(&self, x: f32, y: f32, text: &str, ink: Ink) -> f32 {
        let galley = self.layout(text, ink, TITLE_FONT, true);
        self.put(x, y, galley, ink)
    }

    /// Petites lettres droites (initiales de la carte)
    pub(crate) fn letters(&self, x: f32, y: f32, text: &str, ink: Ink) {
        let galley = self.layout(text, ink, TEXT_FONT, false);
        self.put(x, y, galley, ink);
    }

    fn put(&self, x: f32, y: f32, galley: Arc<egui::Galley>, ink: Ink) -> f32 {
        let base = galley.rows.first().and_then(|r| r.glyphs.first()).map_or(0.0, |g| g.pos.y);
        let w = galley.size().x;
        let at = self.p(x, y) - V2::new(w * ink.align, base);
        let write = |offset: V2, color: Color32| {
            self.painter.add(epaint::TextShape::new(at + offset, galley.clone(), color).with_override_text_color(color));
        };
        if ink.edge > 0.0 {
            // (au moins un point d'écran, pour rester lisible en petit)
            let e = (ink.edge * self.s).max(1.0);
            write(V2::new(0.0, e * 1.9), self.c(Color32::from_black_alpha(110)));
            for k in 0..8 {
                write(V2::angled(k as f32 * TAU / 8.0) * e, self.c(ink.rim));
            }
        }
        write(V2::ZERO, self.c(ink.color));
        w / self.s
    }

    /// Icône en pixels (18 cases de côté) : sa taille est arrondie pour que
    /// toutes les cases aient la même largeur à l'écran
    /// Une image posée dans ce rectangle (coin haut gauche, taille)
    pub(crate) fn picture(&self, (x, y, w, h): (f32, f32, f32, f32), id: egui::TextureId) {
        let rect = egui::Rect::from_min_max(self.p(x, y), self.p(x + w, y + h));
        self.painter.image(id, rect, egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), self.c(WHITE));
    }

    pub(crate) fn icon(&self, x: f32, y: f32, size: f32, id: egui::TextureId) {
        let ppp = self.painter.ctx().pixels_per_point();
        let px = (size * self.s * ppp / 18.0).round().max(1.0) * 18.0;
        let snap = |v: f32| ((v * ppp - px * 0.5).round()) / ppp;
        let c = self.p(x, y);
        let rect = egui::Rect::from_min_size(Pos2::new(snap(c.x), snap(c.y)), V2::splat(px / ppp));
        self.painter.image(id, rect, egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), self.c(WHITE));
    }
}
