//! HUD et commandes du téléphone, d'après les croquis de l'auteur. Couché : les
//! commandes par-dessus l'image. Debout : une console de jeu, l'image dans son
//! écran, à la couleur de la voiture (Garage) ou grise (page Graphismes).
//! `race_hud` décide quoi montrer ; ici, où et comment. Les places et les
//! doigts sont dans `player/touch.rs`.

use crate::player::touch::WHEEL_ROW;
use crate::ui::pen::*;
use crate::ui::race_hud::*;
use crate::ui::touch_keys::keyboard_height;
use crate::*;
use bevy_egui::egui::{self, epaint, Color32, Pos2, Stroke};

const DARK: Color32 = Color32::from_rgb(0x14, 0x16, 0x1D);
const UNLIT: Color32 = Color32::from_rgb(0x3A, 0x55, 0x90);
/// Images par seconde : violet cerclé de blanc, lisible sur tous les fonds
const VIOLET: Color32 = Color32::from_rgb(0x8A, 0x14, 0xD2);

/// Couleurs de la console
struct Shell {
    base: Color32,
    light: Color32,
    shadow: Color32,
    stripe: Option<Color32>,
    ink: Color32,
    button: Color32,
    button_light: Color32,
}

impl Shell {
    fn grey() -> Self {
        let base = Color32::from_rgb(0xC9, 0xC8, 0xC4);
        Shell {
            base,
            light: Color32::from_rgb(0xE4, 0xE3, 0xDF),
            shadow: Color32::from_rgb(0x9B, 0x9A, 0x97),
            stripe: None,
            ink: Color32::from_rgb(0x2B, 0x35, 0x66),
            button: Color32::from_rgb(0xA8, 0x23, 0x4F),
            button_light: Color32::from_rgb(0xD2, 0x43, 0x6F),
        }
    }

    fn car(base: Color32) -> Self {
        let bright = (base.r() as f32 * 0.3 + base.g() as f32 * 0.59 + base.b() as f32 * 0.11) / 255.0;
        Shell {
            base,
            light: base.lerp_to_gamma(WHITE, 0.35),
            shadow: base.lerp_to_gamma(Color32::BLACK, 0.35),
            // (bande sombre sur une voiture très claire)
            stripe: Some(if bright > 0.72 { Color32::from_rgb(0x2A, 0x2D, 0x38) } else { Color32::from_rgb(0xEC, 0xEA, 0xE4) }),
            ink: if bright > 0.55 { DARK } else { WHITE },
            button: Color32::from_rgb(0x23, 0x25, 0x2C),
            button_light: Color32::from_rgb(0x4A, 0x4D, 0x58),
        }
    }
}

/// Le HUD du téléphone pendant cette image
pub(crate) struct TouchHud<'a> {
    pub(crate) lay: TouchLayout,
    /// Crayon de la maquette tactile
    pub(crate) pen: Pen,
    state: &'a TouchState,
    shell: Shell,
    /// Opacité des commandes posées sur l'image
    alpha: f32,
}

/// Où écrire le chat
pub(crate) struct ChatSpot {
    pub(crate) pivot: egui::Align2,
    pub(crate) at: Pos2,
    pub(crate) width: f32,
    /// Taille des lettres (points d'écran)
    pub(crate) size: f32,
    pub(crate) lines: usize,
}

impl<'a> TouchHud<'a> {
    /// `paint` : couleur de la voiture ; sans elle, console grise
    pub(crate) fn new(ctx: &egui::Context, state: &'a TouchState, paint: Option<Color32>) -> Self {
        let screen = ctx.screen_rect();
        let lay = TouchLayout::new(Vec2::new(screen.width(), screen.height()));
        TouchHud {
            pen: Pen::canvas(ctx, lay.origin, lay.s),
            shell: paint.map_or_else(Shell::grey, Shell::car),
            alpha: if lay.portrait { 1.0 } else { TOUCH_OPACITY.get() },
            state,
            lay,
        }
    }

    /// Un crayon qui ne déborde pas de l'image du jeu
    fn inside(&self, mut pen: Pen) -> Pen {
        let r = self.lay.picture();
        pen.painter = pen.painter.with_clip_rect(egui::Rect::from_min_max(Pos2::new(r.min.x, r.min.y), Pos2::new(r.max.x, r.max.y)));
        pen
    }

    // ── Où va chaque morceau du HUD (point de la grande maquette -> ici) ──

    /// Vie et cœurs
    pub(crate) fn life(&self) -> Pen {
        if self.lay.portrait { self.pen.lens((792.0, 50.0), (24.0, 441.0), 0.9) } else { self.pen.lens((965.0, 50.0), (self.lay.size.x * 0.5, 32.0), 0.86) }
    }

    /// Classement, éliminations, événement : accroché en haut à droite
    pub(crate) fn news(&self, ranked: bool) -> Pen {
        if self.lay.portrait {
            self.inside(self.pen.lens((1870.0, 26.0), (PICTURE.max.x - 5.0, PICTURE.min.y + 5.0), if ranked { 0.47 } else { 0.6 }))
        } else {
            self.pen.lens((1870.0, 26.0), (self.lay.size.x - 206.0, 10.0), if ranked { 0.64 } else { 0.8 })
        }
    }

    /// Annonces en grand, au milieu de l'image (`y` : ligne de la maquette)
    pub(crate) fn banner(&self, y: f32) -> Pen {
        if self.lay.portrait {
            let k = (y - 540.0) / 1080.0 * 0.8 + 0.5;
            self.inside(self.pen.lens((960.0, y), (PICTURE.center().x, PICTURE.min.y + PICTURE.height() * k), 0.34))
        } else {
            self.pen.lens((960.0, y), (self.lay.size.x * 0.5, y / 1.5), 0.667)
        }
    }

    pub(crate) fn map(&self) -> Pen {
        let from = (MAP_CENTER.x, MAP_CENTER.y);
        if self.lay.portrait { self.pen.lens(from, (70.0, 536.0), 0.36) } else { self.pen.lens(from, (self.lay.size.x - 104.0, 86.0), 0.7) }
    }

    pub(crate) fn chat(&self, typing: bool) -> ChatSpot {
        let (lay, s) = (&self.lay, self.lay.s);
        let at = |x: f32, y: f32| self.pen.p(x, y);
        let above = lay.size.y - keyboard_height(lay) - 8.0;
        match (lay.portrait, typing) {
            (true, true) => ChatSpot { pivot: egui::Align2::LEFT_BOTTOM, at: at(10.0, above), width: 366.0 * s, size: 17.0 * s, lines: 3 },
            (true, false) => ChatSpot { pivot: egui::Align2::LEFT_BOTTOM, at: at(PICTURE.min.x + 5.0, PICTURE.max.y - 5.0), width: 200.0 * s, size: 14.0 * s, lines: 2 },
            (false, true) => ChatSpot { pivot: egui::Align2::CENTER_BOTTOM, at: at(lay.size.x * 0.5, above), width: 640.0 * s, size: 24.0 * s, lines: 3 },
            (false, false) => ChatSpot { pivot: egui::Align2::LEFT_CENTER, at: at(124.0, 306.0), width: 250.0 * s, size: 18.0 * s, lines: 2 },
        }
    }

    // ── La console ──

    pub(crate) fn draw_shell(&self) {
        if !self.lay.portrait {
            return;
        }
        let (pen, c) = (&self.pen, &self.shell);
        let screen = self.pen.painter.ctx().screen_rect();
        // (la coque a un trou : l'image du jeu, dessinée dessous)
        let hole = self.lay.picture();
        let hole = egui::Rect::from_min_max(Pos2::new(hole.min.x, hole.min.y), Pos2::new(hole.max.x, hole.max.y));
        let around = |inner: egui::Rect, outer: egui::Rect, color: Color32| {
            for r in [
                egui::Rect::from_min_max(outer.min, Pos2::new(outer.max.x, inner.min.y)),
                egui::Rect::from_min_max(Pos2::new(outer.min.x, inner.max.y), outer.max),
                egui::Rect::from_min_max(Pos2::new(outer.min.x, inner.min.y), Pos2::new(inner.min.x, inner.max.y)),
                egui::Rect::from_min_max(Pos2::new(inner.max.x, inner.min.y), Pos2::new(outer.max.x, inner.max.y)),
            ] {
                pen.painter.rect_filled(r, 0.0, color);
            }
        };
        around(hole, screen, c.base);
        // relief des bords, bande, vis du bas
        let (w, h) = (self.lay.size.x, self.lay.size.y);
        if let Some(stripe) = c.stripe {
            let top = pen.p(178.0, 478.0);
            pen.painter.rect_filled(egui::Rect::from_min_max(top, Pos2::new(pen.p(236.0, 0.0).x, screen.max.y)), 0.0, stripe);
            pen.painter.rect_filled(egui::Rect::from_min_max(Pos2::new(top.x, screen.min.y), pen.p(236.0, 12.0)), 0.0, stripe);
        }
        pen.painter.rect_stroke(screen, 0.0, Stroke::new(5.0 * pen.s, c.light), egui::StrokeKind::Inside);
        pen.painter.vline(screen.max.x - 3.0 * pen.s, screen.y_range(), Stroke::new(6.0 * pen.s, c.shadow));
        pen.painter.hline(screen.x_range(), screen.max.y - 3.0 * pen.s, Stroke::new(6.0 * pen.s, c.shadow));
        // cadre sombre de l'écran : ses coins ronds, puis le trou
        let frame = egui::Rect::from_min_max(pen.p(12.0, 12.0), pen.p(400.0, 478.0));
        let round = |v: f32| (v * pen.s) as u8;
        let corners = egui::CornerRadius { nw: round(26.0), ne: round(26.0), sw: round(26.0), se: round(58.0) };
        let clip = |r: egui::Rect| pen.painter.with_clip_rect(r);
        for part in [
            egui::Rect::from_min_max(frame.min, Pos2::new(frame.max.x, hole.min.y)),
            egui::Rect::from_min_max(Pos2::new(frame.min.x, hole.max.y), frame.max + egui::vec2(0.0, 4.0 * pen.s)),
            egui::Rect::from_min_max(Pos2::new(frame.min.x, hole.min.y), Pos2::new(hole.min.x, hole.max.y)),
            egui::Rect::from_min_max(Pos2::new(hole.max.x, hole.min.y), Pos2::new(frame.max.x, hole.max.y)),
        ] {
            clip(part).rect_filled(frame.translate(egui::vec2(0.0, 1.5 * pen.s)), corners, c.light);
            clip(part).rect_filled(frame, corners, Color32::from_rgb(0x36, 0x3A, 0x48));
        }
        pen.painter.rect_stroke(hole, 2.0 * pen.s, Stroke::new(4.0 * pen.s, DARK), egui::StrokeKind::Outside);
        pen.text(24.0, 470.0, "RING RACERS", Ink { edge: 0.0, spacing: 2.0, ..ink(13.0, Color32::from_rgb(0xA9, 0xB0, 0xC6)) });
        // petit écran bleu
        pen.rect(20.0, 491.5, 372.0, 92.0, 12.0, c.light);
        pen.rect(20.0, 490.0, 372.0, 92.0, 12.0, NAVY);
        pen.rect(20.0, 490.0, 372.0, 4.0, 3.0, DARK);
        // haut-parleur
        for k in 0..4 {
            let x = w - 70.0 + 13.0 * k as f32;
            pen.line(&[(x - 9.0, h - 52.0 - 5.0 * k as f32), (x + 5.0, h - 18.0 - 5.0 * k as f32)], 5.0, c.shadow, false);
        }
    }

    // ── Les commandes ──

    fn button(&self, c: Vec2, r: f32, on: bool, label: &str, size: f32) {
        let pen = &self.pen;
        let (a, s) = (self.alpha, &self.shell);
        // (écran couché : bleu nuit, comme le reste du HUD)
        let (deep, light) = if self.lay.portrait { (s.button, s.button_light) } else { (NAVY, Color32::from_rgb(0x2C, 0x48, 0x86)) };
        let y = c.y + if on { r * 0.05 } else { 0.0 };
        if self.lay.portrait {
            pen.disc(c.x, c.y + r * 0.13, r, Color32::from_black_alpha(120));
        }
        pen.disc(c.x, y, r, deep.gamma_multiply(a));
        pen.disc(c.x - r * 0.06, y - r * 0.08, r * 0.8, light.gamma_multiply(a * if on { 0.9 } else { 0.5 }));
        pen.ring(c.x, y, r, r * 0.06, if on { CYAN } else if self.lay.portrait { DARK } else { WHITE.gamma_multiply(a) });
        if !label.is_empty() {
            pen.text(c.x, y + size * 0.36, label, ink(size, WHITE).mid().edge(1.0));
        }
    }

    fn joystick(&self) {
        let (pen, (c, r), a) = (&self.pen, self.lay.stick, self.alpha);
        if self.lay.portrait {
            pen.disc(c.x, c.y + 2.0, r, self.shell.light);
        }
        pen.disc(c.x, c.y, r, if self.lay.portrait { DARK } else { DARK.gamma_multiply(a * 0.8) });
        pen.ring(c.x, c.y, r - 2.0, 3.0, Color32::from_rgb(0x55, 0x5B, 0x6E).gamma_multiply(a));
        // repères gauche et droite
        for way in [-1.0, 1.0] {
            let x = c.x + way * r * 0.82;
            pen.shape(&[(x + way * r * 0.1, c.y), (x, c.y - r * 0.09), (x, c.y + r * 0.09)], WHITE.gamma_multiply(a));
        }
        let at = c + self.state.stick * r * 0.42;
        let n = r * 0.53;
        pen.disc(at.x, at.y + n * 0.12, n, Color32::from_black_alpha((130.0 * a) as u8));
        pen.disc(at.x, at.y, n, Color32::from_rgb(0x3C, 0x40, 0x4C).gamma_multiply(a.max(0.5)));
        pen.disc(at.x, at.y, n * 0.76, Color32::from_rgb(0x2D, 0x30, 0x39).gamma_multiply(a.max(0.5)));
        pen.disc(at.x - n * 0.12, at.y - n * 0.16, n * 0.5, Color32::from_rgb(0x5B, 0x5F, 0x6E).gamma_multiply(a.max(0.5)));
    }

    /// Compteur de vitesse autour du bouton GAS, et le croissant DÉRAPE
    fn pedals(&self, kmh: f32) {
        const N: usize = 36;
        let (pen, (c, r), arc, a) = (&self.pen, self.lay.dial, self.lay.drift, self.alpha);
        // croissant : plus fin aux bouts
        let shape = |grow: f32, color: Color32| {
            let mut mesh = epaint::Mesh::default();
            let steps = 28;
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let angle = arc.from + (arc.to - arc.from) * t;
                let half = arc.thick * 0.5 * (1.0 - (2.0 * t - 1.0).abs().powi(6)).max(0.0).sqrt() * 0.35 + arc.thick * 0.325 + grow;
                for q in [arc.radius - half, arc.radius + half] {
                    let p = c + Vec2::from_angle(angle + (t - 0.5) * grow * 0.012) * q;
                    mesh.colored_vertex(pen.p(p.x, p.y), color);
                }
                if i > 0 {
                    let n = i as u32 * 2;
                    mesh.add_triangle(n - 2, n - 1, n);
                    mesh.add_triangle(n - 1, n, n + 1);
                }
            }
            pen.painter.add(mesh);
        };
        let drifting = self.state.held[1];
        let edge = if drifting { CYAN } else if self.lay.portrait { DARK } else { WHITE.gamma_multiply(a) };
        shape(2.5, edge);
        let fill = if self.lay.portrait { self.shell.button } else { NAVY };
        shape(-1.0, if drifting { fill.lerp_to_gamma(CYAN, 0.35) } else { fill.gamma_multiply(a.max(0.75)) });
        // « DÉRAPE » le long du croissant, lisible la tête droite
        let letters: Vec<char> = "DÉRAPE".chars().collect();
        let size = arc.thick * 0.5;
        let step = size * 0.72 / arc.radius;
        for (i, l) in letters.iter().enumerate() {
            let angle = (arc.from + arc.to) * 0.5 - (i as f32 - (letters.len() as f32 - 1.0) * 0.5) * step;
            let p = c + Vec2::from_angle(angle) * arc.radius;
            pen.tilted(p.x, p.y, &l.to_string(), ink(size, WHITE), angle - PI * 0.5);
        }
        // compteur : tout le tour, sauf du côté du croissant
        pen.disc(c.x, c.y, r, NAVY.gamma_multiply(if self.lay.portrait { 1.0 } else { a.max(0.72) }));
        let (from, sweep) = (arc.to + 0.16, TAU - (arc.to - arc.from) - 0.32);
        let lit = (kmh / HUD_SPEED_MAX.get().max(20.0)).clamp(0.0, 1.0) * N as f32;
        for k in 0..N {
            let angle = from + sweep * (k as f32 + 0.5) / N as f32;
            let (p, q) = (c + Vec2::from_angle(angle) * (self.lay.gas + (r - self.lay.gas) * 0.3), c + Vec2::from_angle(angle) * (r - (r - self.lay.gas) * 0.14));
            let color = if k as f32 + 0.5 <= lit { blend(&SPEED, k as f32 / (N - 1) as f32) } else { UNLIT.gamma_multiply(a) };
            pen.line(&[p.into(), q.into()], sweep * r / N as f32 * 0.55, color, false);
        }
        // GAS, et la vitesse dessus
        let g = self.lay.gas;
        self.button(c, g, self.state.held[0], "", 0.0);
        pen.text(c.x, c.y - g * 0.38, "GAS", ink(g * 0.27, ORANGE).mid().edge(1.0));
        pen.text(c.x, c.y + g * 0.27, &format!("{kmh:.0}"), ink(g * 0.7, WHITE).mid().edge(1.5));
        pen.text(c.x, c.y + g * 0.6, "KM/H", ink(g * 0.25, WHITE).mid().edge(1.0));
        let (b, br) = self.lay.brake;
        self.button(b, br, self.state.held[2], "FREIN", br * 0.48);
    }

    fn small_buttons(&self) {
        let (pen, a) = (&self.pen, self.alpha.max(0.6));
        for (what, c, size) in self.lay.small {
            let (w, h) = (size.x, size.y);
            let on = match what {
                Small::Wheels => self.state.held[3],
                Small::View => self.state.held[4],
                Small::Pause => self.state.held[5],
                Small::Chat | Small::Emote => false,
            };
            let name = match what {
                Small::Wheels => "ROUES",
                Small::View => "VUE",
                Small::Chat => "CHAT",
                Small::Emote => "EMOTE",
                Small::Pause => "",
            };
            if what == Small::Pause {
                pen.rect(c.x - w * 0.5, c.y - h * 0.5, w, h, h * 0.27, CYAN);
                pen.rect(c.x - w * 0.5 + 2.0, c.y - h * 0.5 + 2.0, w - 4.0, h - 4.0, h * 0.22, if on { UNLIT } else { NAVY });
                for x in [-0.12, 0.12] {
                    pen.rect(c.x + w * x - w * 0.055, c.y - h * 0.22, w * 0.11, h * 0.44, 1.0, WHITE);
                }
            } else if self.lay.portrait {
                // petits boutons penchés, leur nom dessous
                let tilt = -24f32.to_radians();
                let (d, down) = (Vec2::from_angle(tilt) * (w - h) * 0.5, Vec2::Y * 3.0);
                for (shift, color) in [(down, Color32::from_black_alpha(100)), (Vec2::ZERO, if on { CYAN } else { Color32::from_rgb(0x4B, 0x4E, 0x5B) })] {
                    let (p, q) = (c - d + shift, c + d + shift);
                    pen.line(&[p.into(), q.into()], h, color, false);
                    pen.disc(p.x, p.y, h * 0.5, color);
                    pen.disc(q.x, q.y, h * 0.5, color);
                }
                pen.tilted(c.x + 9.0, c.y + 20.0, name, ink(13.0, self.shell.ink), tilt);
            } else {
                pen.rect(c.x - w * 0.5, c.y - h * 0.5, w, h, h * 0.5, if on { CYAN } else { WHITE.gamma_multiply(a) });
                pen.rect(c.x - w * 0.5 + 2.0, c.y - h * 0.5 + 2.0, w - 4.0, h - 4.0, h * 0.5 - 2.0, NAVY);
                pen.text(c.x, c.y + h * 0.17, name, ink(h * 0.46, WHITE).mid().edge(0.0));
            }
        }
    }

    /// La roue des objets : on la fait tourner du doigt, on touche pour utiliser
    fn wheel(&self, inv: &Inventory, unlimited: bool, usable: bool, icons: &[egui::TextureId]) {
        let items = shown_items(inv, unlimited);
        if items.is_empty() {
            return;
        }
        let r = self.lay.wheel;
        let (x, y, w, h) = (r.min.x, r.min.y, r.width(), r.height());
        let row = h * WHEEL_ROW;
        let pen = &self.pen;
        if self.lay.portrait {
            pen.rect(x, y + 1.5, w, h, 14.0, self.shell.light);
        }
        let a = if self.lay.portrait { 1.0 } else { self.alpha.max(0.75) };
        pen.rect(x, y, w, h, 14.0, DARK.gamma_multiply(a));
        let edge = 4.0;
        let tone = |r: u8, g: u8, b: u8| Color32::from_rgb(r, g, b).gamma_multiply(a);
        let (night, mid, clear) = (tone(0x09, 0x0B, 0x10), tone(0x3A, 0x41, 0x57), tone(0x59, 0x63, 0x7F));
        pen.shade((x + edge, y + edge, w - edge * 2.0, h - edge * 2.0), &[(0.0, night), (0.28, mid), (0.5, clear), (0.72, mid), (1.0, night)]);
        let clip = egui::Rect::from_min_max(pen.p(x + edge, y + edge), pen.p(x + w - edge, y + h - edge));
        let mut inner = pen.lens((0.0, 0.0), (0.0, 0.0), 1.0);
        inner.painter = pen.painter.with_clip_rect(clip);
        // crans de la roue, qui défilent
        let notch = row / 5.0;
        let mut at = y - (self.state.wheel * row).rem_euclid(notch);
        while at < y + h {
            inner.rect(x, at, w, 1.6, 0.0, Color32::from_black_alpha(80));
            at += notch;
        }
        // l'objet choisi, au milieu
        let picked = inv.tier(items[(self.state.wheel.round().max(0.0) as usize).min(items.len() - 1)]);
        let c = r.center();
        let half = row * 0.55;
        pen.rect(x + 3.0, c.y - half, w - 6.0, half * 2.0, 11.0, if usable && picked > 1 { tier_color(picked) } else if usable { CYAN } else { Color32::from_rgb(0x7C, 0x88, 0xA4) });
        pen.rect(x + 6.0, c.y - half + 3.0, w - 12.0, half * 2.0 - 6.0, 9.0, NAVY);
        for (i, kind) in items.iter().enumerate() {
            let d = i as f32 - self.state.wheel;
            if d.abs() > 1.7 {
                continue;
            }
            let n = inv.count(*kind);
            let empty = n == 0 && !unlimited;
            inner.fade = (1.0 - 0.45 * d.abs()).max(0.2) * if empty { 0.4 } else { 1.0 };
            let size = w * (0.68 - 0.18 * d.abs().min(1.0));
            tier_icon(&inner, c.x, c.y + d * row, size, icons[held_look(inv, *kind).1], *kind, inv.tier(*kind));
            if inv.tier(*kind) > 0 {
                tier_gems(&inner, x + 12.0 + inv.tier(*kind) as f32 * 3.5, c.y + d * row - row * 0.4, 3.2, inv.tier(*kind));
            }
            if d.abs() < 0.5 && *kind != ItemKind::Ball {
                let count = item_count(inv, *kind, unlimited);
                inner.fade = 1.0;
                inner.text(x + w - 11.0, c.y + half - 9.0, &count, ink(w * 0.24, WHITE).end());
            }
        }
        let name = held_look(inv, items[(self.state.wheel.round().max(0.0) as usize).min(items.len() - 1)]).0;
        if self.lay.portrait {
            pen.text(c.x, y + h + 17.0, name, ink(14.5, WHITE).mid().edge(1.6));
        } else {
            pen.text(x - 10.0, c.y + 7.0, name, ink(20.0, WHITE).end());
        }
    }

    pub(crate) fn draw_controls(&self, kmh: f32, inv: Option<&Inventory>, unlimited: bool, usable: bool, icons: &[egui::TextureId]) {
        self.joystick();
        self.pedals(kmh);
        self.small_buttons();
        if let Some(inv) = inv {
            self.wheel(inv, unlimited, usable, icons);
        }
    }

    // ── Ce qui est écrit autrement que sur PC ──

    /// Un rival dans le haut de la console : pseudo, vies, couleur
    pub(crate) fn chip(&self, i: usize, n: usize, name: &str, lives: u8, color: Color32) {
        let pen = &self.pen;
        let step = (318.0 / n.max(1) as f32).min(64.0);
        let (x, w) = (76.0 + step * i as f32, step - 5.0);
        let dim = if lives == 0 { 0.4 } else { 1.0 };
        pen.rect(x, 20.0, w, 34.0, 8.0, color.gamma_multiply(dim));
        pen.rect(x, 20.0, w, 31.0, 8.0, NAVY);
        let base = ink(13.0, WHITE.gamma_multiply(dim)).mid().edge(0.0);
        let size = 13.0 * ((w - 6.0) / pen.width(name, base).max(1.0)).min(1.0);
        pen.text(x + w * 0.5, 35.0, name, Ink { size, ..base });
        hearts(pen, x + w * 0.5, 43.5, 0.24, 11.0, true, lives, 4);
    }

    /// Le petit écran bleu : essence (si le mode s'en sert), voxels, or, tour, zone
    pub(crate) fn lcd(&self, fuel: Option<FuelGauge>, voxels: f32, gold: &str, lap: &str, zone: (&str, Color32)) {
        let pen = &self.pen;
        if let Some(color) = fuel.and_then(|f| f.plate()) {
            pen.rect(134.0, 496.0, 126.0, 25.0, 6.0, color);
        }
        let percent = |v: f32| format!("{:.0} %", v * 100.0);
        let mut rows = vec![("Voxels", MINT, percent(voxels), WHITE), ("Gold", GOLD, gold.to_string(), WHITE)];
        if let Some(f) = fuel {
            rows.insert(0, (if f.alarmed() { "Réserve" } else { "Gas" }, f.ink(ORANGE), format!("{:.0} %", (f.share * 100.0).ceil()), f.ink(WHITE)));
        }
        // (deux lignes : au milieu de l'écran)
        let top = if rows.len() == 2 { 528.0 } else { 515.0 };
        for (i, (name, color, value, light)) in rows.iter().enumerate() {
            let y = top + 26.0 * i as f32;
            pen.text(140.0, y, name, ink(17.0, *color).edge(0.0));
            pen.text(255.0, y, value, ink(18.0, *light).end().edge(0.0));
        }
        pen.text(380.0, 520.0, &format!("Tour {lap}"), ink(25.0, WHITE).end().edge(0.0));
        for (i, word) in zone.0.split(' ').enumerate() {
            pen.text(380.0, 546.0 + 22.0 * i as f32, word, ink(19.0, zone.1).end().edge(0.0));
        }
    }

    /// Tour et zone sous la mini-carte (écran couché)
    pub(crate) fn lap(&self, lap: &str, zone: (&str, Color32)) {
        let x = self.lay.size.x - 104.0;
        self.pen.text(x, 183.0, &format!("Tour {lap}"), ink(20.0, WHITE).mid());
        self.pen.text(x, 207.0, zone.0, ink(21.0, zone.1).mid());
    }
}

/// Images par seconde, en haut de l'image du jeu
pub(crate) fn draw_fps(mut contexts: bevy_egui::EguiContexts, screen: Res<State<AppState>>, time: Res<Time<Real>>, mut frame: Local<f32>) {
    let dt = time.delta_secs();
    *frame += (dt - *frame) * (dt / 0.5).min(1.0);
    if *screen.get() != AppState::Playing || !TOUCH_FPS.get() || *frame <= 0.0 {
        return;
    }
    let Some(ctx) = contexts.try_ctx_mut().cloned().filter(hud_fonts_ready) else { return };
    let area = ctx.screen_rect();
    let lay = TouchLayout::new(Vec2::new(area.width(), area.height()));
    let pen = Pen::canvas(&ctx, lay.origin, lay.s);
    let (x, y, size) = if lay.portrait { (PICTURE.min.x + 8.0, PICTURE.min.y + 23.0, 20.0) } else { (lay.size.x * 0.5 - 52.0, 76.0, 25.0) };
    pen.text(x, y, &format!("{:.0} images/s", 1.0 / *frame), Ink { rim: WHITE, ..ink(size, VIOLET) });
}
