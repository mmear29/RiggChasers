//! Clavier de l'écran tactile, dessiné par le jeu : il s'ouvre dès qu'on écrit
//! (chat de la course et du salon, pseudo, adresse...). Ses touches arrivent
//! à egui comme celles d'un vrai clavier.

use crate::ui::pen::*;
use crate::*;
use bevy::window::PrimaryWindow;
use bevy_egui::egui::{self, Color32};
use bevy_egui::{EguiContexts, EguiInput};

/// Une touche : ce qu'elle écrit, seule et avec MAJ ; ou un nom spécial
/// (en plusieurs lettres). Largeur, en touches.
type Key = (&'static str, &'static str, f32);

const SHIFT: &str = "maj";
const ERASE: &str = "effacer";
const CLOSE: &str = "fermer";
const SEND: &str = "ok";

const ROWS: [&[Key]; 5] = [
    &[("1", "(", 1.0), ("2", ")", 1.0), ("3", ":", 1.0), ("4", "/", 1.0), ("5", "-", 1.0), ("6", "_", 1.0), ("7", "@", 1.0), ("8", "&", 1.0), ("9", "+", 1.0), ("0", "\"", 1.0)],
    &[("a", "A", 1.0), ("z", "Z", 1.0), ("e", "E", 1.0), ("r", "R", 1.0), ("t", "T", 1.0), ("y", "Y", 1.0), ("u", "U", 1.0), ("i", "I", 1.0), ("o", "O", 1.0), ("p", "P", 1.0)],
    &[("q", "Q", 1.0), ("s", "S", 1.0), ("d", "D", 1.0), ("f", "F", 1.0), ("g", "G", 1.0), ("h", "H", 1.0), ("j", "J", 1.0), ("k", "K", 1.0), ("l", "L", 1.0), ("m", "M", 1.0)],
    &[(SHIFT, SHIFT, 1.5), ("w", "W", 1.0), ("x", "X", 1.0), ("c", "C", 1.0), ("v", "V", 1.0), ("b", "B", 1.0), ("n", "N", 1.0), ("'", ";", 1.0), (ERASE, ERASE, 1.5)],
    &[(CLOSE, CLOSE, 1.3), ("é", "É", 0.8), ("è", "ê", 0.8), ("à", "â", 0.8), ("ç", "ù", 0.8), (" ", " ", 2.4), (",", "?", 0.8), (".", "!", 0.8), (SEND, SEND, 1.5)],
];

/// Hauteur du clavier, dans la maquette tactile
pub(crate) fn keyboard_height(lay: &TouchLayout) -> f32 {
    if lay.portrait { 300.0 } else { 330.0 }
}

/// Place d'une touche, dans la maquette tactile
fn places(lay: &TouchLayout) -> Vec<(Rect, Key)> {
    let height = keyboard_height(lay);
    // (écran couché : pas toute la largeur, les pouces n'iraient pas au milieu)
    let width = (lay.size.x - 8.0).min(1180.0);
    let (x0, y0) = ((lay.size.x - width) * 0.5, lay.size.y - height + 6.0);
    let (unit, row) = (width / 10.0, (height - 14.0) / ROWS.len() as f32);
    let mut all = Vec::new();
    for (j, keys) in ROWS.iter().enumerate() {
        let mut x = x0;
        for key in keys.iter() {
            let w = unit * key.2;
            all.push((Rect::new(x + 2.0, y0 + row * j as f32 + 2.0, x + w - 2.0, y0 + row * (j + 1) as f32 - 2.0), *key));
            x += w;
        }
    }
    all
}

#[derive(Resource, Default)]
pub(crate) struct TouchKeyboard {
    pub(crate) open: bool,
    shift: bool,
    /// Touche éclairée, et depuis combien de temps (s)
    lit: Option<(&'static str, f32)>,
    /// Effacer reste appuyé : temps avant la prochaine lettre
    again: f32,
}

/// Les doigts sur le clavier -> des touches pour egui (qui ne voit pas ces
/// doigts : sinon la case où l'on écrit se fermerait)
pub(crate) fn type_keys(
    mut board: ResMut<TouchKeyboard>,
    touches: Res<Touches>,
    time: Res<Time<Real>>,
    mut windows: Query<(&Window, &mut EguiInput), With<PrimaryWindow>>,
) {
    let Ok((window, mut input)) = windows.get_single_mut() else { return };
    if !board.open {
        board.shift = false;
        return;
    }
    let lay = TouchLayout::new(Vec2::new(window.width(), window.height()));
    let top = lay.size.y - keyboard_height(&lay);
    let below = |p: egui::Pos2| lay.from_window(Vec2::new(p.x, p.y)).y >= top;
    input.events.retain(|e| match e {
        egui::Event::PointerMoved(p) => !below(*p),
        egui::Event::PointerButton { pos, .. } | egui::Event::Touch { pos, .. } => !below(*pos),
        _ => true,
    });
    let keys = places(&lay);
    let under = |p: Vec2| {
        let p = lay.from_window(p);
        keys.iter().find(|(r, _)| r.inflate(2.0).contains(p)).map(|(_, k)| *k)
    };
    let dt = time.delta_secs();
    if let Some((_, age)) = &mut board.lit {
        *age += dt;
    }
    let mut hits: Vec<Key> = touches.iter_just_pressed().filter_map(|t| under(t.position())).collect();
    // effacer : se répète tant que le doigt reste
    if touches.iter().any(|t| !touches.just_pressed(t.id()) && under(t.position()).is_some_and(|k| k.0 == ERASE)) {
        board.again -= dt;
        if board.again <= 0.0 {
            board.again = 0.07;
            hits.push((ERASE, ERASE, 1.0));
        }
    } else {
        board.again = 0.45;
    }
    for (low, high, _) in hits {
        board.lit = Some((low, 0.0));
        let mut press = |key: egui::Key| {
            for pressed in [true, false] {
                input.events.push(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE });
            }
        };
        match low {
            SHIFT => board.shift = !board.shift,
            ERASE => press(egui::Key::Backspace),
            CLOSE => press(egui::Key::Escape),
            SEND => press(egui::Key::Enter),
            _ => {
                input.events.push(egui::Event::Text(if board.shift { high } else { low }.to_string()));
                board.shift = false;
            }
        }
    }
}

/// Dessine le clavier tant qu'on écrit quelque part
pub(crate) fn draw_keys(mut contexts: EguiContexts, mut board: ResMut<TouchKeyboard>, chat: Res<Chat>, screen: Res<State<AppState>>) {
    let Some(ctx) = contexts.try_ctx_mut().cloned().filter(hud_fonts_ready) else { return };
    let field = ctx.memory(|m| m.focused()).filter(|id| egui::widgets::text_edit::TextEditState::load(&ctx, *id).is_some());
    let playing = *screen.get() == AppState::Playing;
    board.open = if playing { chat.typing } else { field.is_some() };
    if !board.open {
        return;
    }
    let area = ctx.screen_rect();
    let lay = TouchLayout::new(Vec2::new(area.width(), area.height()));
    let mut pen = Pen::canvas(&ctx, lay.origin, lay.s);
    pen.painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("clavier")));
    let top = pen.p(0.0, lay.size.y - keyboard_height(&lay)).y;
    pen.painter.rect_filled(egui::Rect::from_min_max(egui::pos2(area.min.x, top), area.max), 0.0, Color32::from_rgb(0x0B, 0x12, 0x24));
    let keys = places(&lay);
    let base = keys[0].0.height() * 0.5;
    for (r, (low, high, _)) in &keys {
        let special = low.chars().count() > 1;
        let lit = board.lit.is_some_and(|(k, age)| k == *low && age < 0.12) || (*low == SHIFT && board.shift);
        let color = match *low {
            _ if lit => Color32::from_rgb(0x35, 0xD6, 0xE6),
            SEND => Color32::from_rgb(0x1F, 0x9A, 0x5A),
            _ if special => Color32::from_rgb(0x22, 0x36, 0x62),
            _ => Color32::from_rgb(0x36, 0x4D, 0x80),
        };
        pen.rect(r.min.x, r.min.y, r.width(), r.height(), 7.0, color);
        let c = r.center();
        let word = match *low {
            SHIFT => "MAJ",
            ERASE => "EFFACER",
            CLOSE => "FERMER",
            SEND if playing => "ENVOYER",
            SEND => "OK",
            " " => "ESPACE",
            _ if board.shift => high,
            _ => low,
        };
        let small = special || *low == " ";
        let plain = ink(if small { base * 0.62 } else { base }, WHITE).mid().edge(0.0);
        // (les mots tiennent dans leur touche)
        let size = plain.size * ((r.width() - 6.0) / pen.width(word, plain).max(1.0)).min(1.0);
        pen.letters(c.x, c.y + size * 0.36, word, Ink { size, ..plain });
        if !small && !board.shift && !low.chars().all(char::is_alphabetic) {
            // ce que donne MAJ, en petit
            pen.letters(r.max.x - 5.0, r.min.y + base * 0.5, high, ink(base * 0.45, Color32::from_rgb(0xA9, 0xB9, 0xDC)).end().edge(0.0));
        }
    }
    // salon : ce qu'on écrit, au-dessus du clavier qui le cache
    if *screen.get() == AppState::Lobby && !chat.draft.is_empty() {
        let y = lay.size.y - keyboard_height(&lay);
        let k = if lay.portrait { 0.62 } else { 1.0 };
        pen.rect(8.0, y - 44.0 * k, lay.size.x - 16.0, 40.0 * k, 8.0, NAVY);
        let mut text = chat.draft.clone();
        let line = ink(22.0 * k, WHITE).edge(0.0);
        while pen.width(&text, line) > lay.size.x - 50.0 && text.chars().count() > 1 {
            text.remove(0);
        }
        pen.letters(20.0, y - 16.0 * k, &text, line);
    }
}
