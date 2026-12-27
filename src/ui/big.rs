//! Les écrans faits avec egui (rejoindre, salle d'attente, pseudo), au style
//! des menus : écritures et bordures blanches, gros boutons.

use super::pen::menu_font;
use crate::*;
use bevy_egui::egui::{self, vec2, Color32, CornerRadius, FontId, Margin, RichText, Stroke};

pub(crate) const SOFT: Color32 = Color32::from_rgb(0xB4, 0xB8, 0xC4);
const BORDER: Color32 = Color32::from_rgba_premultiplied(77, 77, 77, 77);

pub(crate) fn theme(ui: &mut egui::Ui) {
    let style = ui.style_mut();
    style.override_font_id = Some(FontId::new(19.0, menu_font()));
    style.spacing.item_spacing = vec2(10.0, 10.0);
    style.spacing.button_padding = vec2(14.0, 8.0);
    let v = &mut style.visuals;
    v.override_text_color = Some(Color32::WHITE);
    v.extreme_bg_color = Color32::from_rgba_premultiplied(8, 10, 18, 235);
    v.selection.stroke = Stroke::new(2.0_f32, Color32::WHITE);
    let w = &mut v.widgets;
    for (look, fill, line) in [
        (&mut w.noninteractive, 0, BORDER),
        (&mut w.inactive, 20, BORDER),
        (&mut w.hovered, 64, Color32::WHITE),
        (&mut w.active, 90, Color32::WHITE),
        (&mut w.open, 64, Color32::WHITE),
    ] {
        look.weak_bg_fill = Color32::from_white_alpha(fill);
        look.bg_fill = Color32::from_white_alpha(fill);
        look.bg_stroke = Stroke::new(2.0_f32, line);
        look.corner_radius = CornerRadius::same(12);
        look.expansion = 0.0;
    }
}

/// Écriture à la police des menus
pub(crate) fn words(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(FontId::new(size, menu_font())).color(Color32::WHITE)
}

pub(crate) fn button(ui: &mut egui::Ui, text: &str, width: f32, on: bool) -> bool {
    let r = ui.add_enabled(on, egui::Button::new("").min_size(vec2(width, 54.0)));
    let color = if on { Color32::WHITE } else { SOFT };
    ui.painter().text(r.rect.center(), egui::Align2::CENTER_CENTER, text, FontId::new(24.0, menu_font()), color);
    r.clicked()
}

pub(crate) fn field<'a>(text: &'a mut String, hint: &str, width: f32) -> egui::TextEdit<'a> {
    egui::TextEdit::singleline(text)
        .hint_text(RichText::new(hint).font(FontId::new(20.0, menu_font())).color(SOFT))
        .font(FontId::new(24.0, menu_font()))
        .margin(Margin::symmetric(14, 12))
        .desired_width(width - 28.0)
}

/// Un réglage en un gros bouton : son nom à gauche, sa valeur à droite
pub(crate) fn setting(ui: &mut egui::Ui, name: &str, value: &str, width: f32, on: bool) -> bool {
    let r = ui.add_enabled(on, egui::Button::new("").min_size(vec2(width, 54.0)));
    let color = if on { Color32::WHITE } else { SOFT };
    let font = |size| FontId::new(size, menu_font());
    let p = ui.painter();
    let left = p.text(r.rect.left_center() + vec2(16.0, 0.0), egui::Align2::LEFT_CENTER, name, font(18.0), SOFT);
    // (une valeur trop longue rapetisse)
    let room = r.rect.width() - left.width() - 48.0;
    let size = |s: f32| p.layout_no_wrap(value.to_string(), font(s), color).size().x;
    let fit = 23.0 * (room / size(23.0).max(1.0)).min(1.0);
    p.text(r.rect.right_center() - vec2(16.0, 0.0), egui::Align2::RIGHT_CENTER, value, font(fit), color);
    r.clicked()
}

/// La page au milieu de l'écran ; elle défile si elle est trop haute
pub(crate) fn page(ctx: &egui::Context, id: &str, width: f32, add: impl FnOnce(&mut egui::Ui, f32)) {
    let screen = ctx.screen_rect();
    let width = width.min(screen.width() - 32.0);
    let frame = egui::Frame::new().fill(Color32::from_rgba_unmultiplied(8, 10, 20, 225)).stroke(Stroke::new(2.0_f32, BORDER)).corner_radius(18).inner_margin(Margin::same(14));
    egui::Area::new(egui::Id::new(id)).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).default_size(screen.size()).order(egui::Order::Foreground).show(ctx, |ui| {
        frame.show(ui, |ui| {
            theme(ui);
            ui.set_width(width);
            // (egui garde la première hauteur : la page doit pouvoir grandir)
            ui.set_max_height(screen.height() - 40.0);
            // (à la souris, la page défile à la molette : glisser sélectionne)
            egui::ScrollArea::vertical().max_height(screen.height() - 60.0).drag_to_scroll(touch_on()).show(ui, |ui| add(ui, width));
        });
    });
}
