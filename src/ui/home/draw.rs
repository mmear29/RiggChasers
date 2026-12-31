//! Le dessin de l'accueil, aux mesures de sa maquette : 1280 x 720 sur PC et
//! téléphone couché, 480 points de large debout.

use super::*;
use crate::ui::pen::{hud_fonts_ready, ink, Ink, Pen, WHITE};
use bevy::ecs::system::SystemParam;
use bevy_egui::egui::{Color32, Stroke, StrokeKind};
use bevy_egui::EguiContexts;

const DARK: Color32 = Color32::from_rgb(0x0C, 0x18, 0x30);
const CYAN: Color32 = Color32::from_rgb(0x35, 0xD6, 0xE6);
const GOLD: Color32 = Color32::from_rgb(0xFF, 0xD2, 0x3D);
const GREEN: Color32 = Color32::from_rgb(0x35, 0xE6, 0xA8);
const SOFT: Color32 = Color32::from_rgb(0xAE, 0xB9, 0xD2);
const RED: Color32 = Color32::from_rgb(0xFF, 0x8E, 0x72);
/// Largeur du menu, et hauteur où finit la vue du bac (maquette couchée)
const MENU: f32 = 268.0;
const SCENE_END: f32 = 620.0;

/// Rectangle de la maquette : coin haut gauche, taille
type R = (f32, f32, f32, f32);

fn plate() -> Color32 {
    Color32::from_rgba_unmultiplied(0x0C, 0x18, 0x30, 232)
}
fn thin() -> Color32 {
    Color32::from_white_alpha(64)
}

/// Tout ce que l'accueil montre
#[derive(SystemParam)]
pub(crate) struct Facts<'w> {
    settings: Res<'w, Settings>,
    me: Res<'w, PlayerIdentity>,
    levels: Res<'w, Levels>,
    garage: Res<'w, Garage>,
    choice: Res<'w, LobbyChoice>,
    setup: Res<'w, MatchSetup>,
    sel: Res<'w, crate::editor::SelectedCircuit>,
    controls: Res<'w, Controls>,
    pad: Res<'w, ActivePad>,
    actions: Res<'w, Actions>,
    sandbox: ResMut<'w, crate::sandbox::Sandbox>,
}

/// Aspect d'un bouton
#[derive(Clone, Copy, PartialEq)]
enum Look {
    /// Gris bleu, bord fin ; le même en choisi
    Plain,
    Chosen,
    /// JOUER, PRÊT, « Inviter un ami »
    Main,
    Go,
    Gold,
    /// Réglage de la partie
    Tile,
    Bare,
}

/// La planche à dessin : dessine un bouton et retient s'il est touché
struct Board<'a> {
    ui: &'a mut egui::Ui,
    pen: Pen,
    spots: Vec<(Do, egui::Rect)>,
    focus: Option<Do>,
    over: Option<Do>,
    hit: Option<Do>,
}

impl Board<'_> {
    fn area(&self, (x, y, w, h): R) -> egui::Rect {
        egui::Rect::from_min_max(self.pen.p(x, y), self.pen.p(x + w, y + h))
    }

    fn panel(&self, (x, y, w, h): R, fill: Color32, line: Color32, width: f32) {
        let r = self.area((x, y, w, h));
        self.pen.painter.rect_filled(r, 9.0 * self.pen.s, fill);
        self.pen.painter.rect_stroke(r, 9.0 * self.pen.s, Stroke::new(width * self.pen.s, line), StrokeKind::Inside);
    }

    /// Une fenêtre par-dessus le reste : les boutons d'avant ne répondent plus
    fn window(&mut self, r: R) {
        self.spots.clear();
        let area = self.area(r);
        self.ui.interact(area, egui::Id::new(("accueil fenêtre", r.0 as i32)), egui::Sense::CLICK);
        self.panel(r, Color32::from_rgba_unmultiplied(0x0C, 0x18, 0x30, 246), thin(), 1.5);
    }

    /// Fond d'un bouton ; rend la couleur de ce qu'on écrit dessus
    fn button(&mut self, r: R, act: Do, on: bool, look: Look) -> Color32 {
        let area = self.area(r);
        let mut lit = false;
        if on {
            let resp = self.ui.interact(area, egui::Id::new(("accueil", format!("{act:?}"))), egui::Sense::CLICK);
            lit = resp.hovered() || self.focus == Some(act);
            if resp.hovered() {
                self.over = Some(act);
            }
            if resp.clicked() {
                self.hit = Some(act);
            }
            self.spots.push((act, area));
        }
        let glow = Color32::from_white_alpha(if lit { 58 } else { 24 });
        let (fill, line, text) = match look {
            Look::Plain => (glow, if lit { WHITE } else { thin() }, WHITE),
            Look::Chosen => (Color32::from_rgba_unmultiplied(0xFF, 0xD2, 0x3D, 40), GOLD, GOLD),
            Look::Main => (if lit { Color32::from_rgb(0x7C, 0xEA, 0xF5) } else { CYAN }, WHITE, DARK),
            Look::Go => (if lit { Color32::from_rgb(0x86, 0xF5, 0xCE) } else { GREEN }, if lit { WHITE } else { GREEN }, DARK),
            Look::Gold => (if lit { Color32::from_rgba_unmultiplied(0x4A, 0x42, 0x30, 240) } else { plate() }, GOLD, GOLD),
            Look::Tile => (if lit { Color32::from_rgb(0x2C, 0x45, 0x7E) } else { Color32::from_rgb(0x14, 0x24, 0x4A) }, if lit { WHITE } else { thin() }, WHITE),
            Look::Bare => (Color32::TRANSPARENT, if lit { WHITE } else { Color32::TRANSPARENT }, WHITE),
        };
        if on {
            self.panel(r, fill, line, if matches!(look, Look::Main | Look::Gold | Look::Chosen) { 2.0 } else { 1.5 });
            // (à la manette, le bouton choisi se voit de loin)
            if self.focus == Some(act) {
                self.pen.painter.rect_stroke(area.expand(3.0 * self.pen.s), 12.0 * self.pen.s, Stroke::new(3.0 * self.pen.s, WHITE), StrokeKind::Middle);
            }
            text
        } else {
            self.panel(r, if look == Look::Tile { Color32::from_rgb(0x14, 0x24, 0x4A) } else { Color32::from_rgba_unmultiplied(0x2A, 0x36, 0x50, 220) }, Color32::from_white_alpha(34), 1.5);
            if look == Look::Tile { WHITE } else { SOFT }
        }
    }

    /// Texte dans une place : `align` 0 à gauche, 0,5 au milieu ; il rapetisse
    /// s'il est trop long
    fn write(&self, (x, y, w, h): R, text: &str, mut ink: Ink, title: bool) {
        ink.edge = 0.0;
        let wide = if title { self.pen.width(text, ink) } else { self.pen.letters_width(text, ink) };
        if wide > w {
            ink.size *= (w / wide).max(0.45);
        }
        let (px, py) = (x + w * ink.align, y + h * 0.5 + ink.size * 0.35);
        if title {
            self.pen.text(px, py, text, ink);
        } else {
            self.pen.letters(px, py, text, ink);
        }
    }

    /// Le texte coupé en lignes de cette largeur
    fn wrapped(&self, text: &str, ink: Ink, w: f32) -> Vec<String> {
        let mut lines = vec![String::new()];
        for word in text.split_whitespace() {
            let line = lines.last_mut().unwrap();
            let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if !line.is_empty() && self.pen.letters_width(&longer, ink) > w {
                lines.push(word.to_string());
            } else {
                *line = longer;
            }
        }
        lines
    }

    /// Texte sur plusieurs lignes ; rend sa hauteur
    fn paragraph(&self, (x, y, w): (f32, f32, f32), text: &str, ink: Ink, step: f32) -> f32 {
        let lines = self.wrapped(text, ink, w);
        for (n, l) in lines.iter().enumerate() {
            self.write((x, y + n as f32 * step, w, step), l, ink, false);
        }
        lines.len() as f32 * step
    }

    /// Bouton avec un titre en gros caractères
    fn big(&mut self, r: R, text: &str, size: f32, act: Do, on: bool, look: Look) {
        let c = self.button(r, act, on, look);
        self.write((r.0 + 8.0, r.1, r.2 - 16.0, r.3), text, ink(size, c).mid(), true);
    }

    /// Bouton avec un texte simple
    fn line(&mut self, r: R, text: &str, size: f32, act: Do, on: bool, look: Look, align: f32) {
        let c = self.button(r, act, on, look);
        self.write((r.0 + 16.0, r.1, r.2 - 32.0, r.3), text, Ink { align, ..ink(size, c) }, false);
    }

    /// Réglage : son nom en petit, sa valeur dessous
    fn tile(&mut self, r: R, name: &str, value: &str, act: Do, on: bool) {
        let c = self.button(r, act, on, Look::Tile);
        let (x, y, w, h) = r;
        self.write((x + 13.0, y + h * 0.1, w - 22.0, h * 0.4), name, ink(13.0, SOFT), false);
        self.write((x + 13.0, y + h * 0.44, w - 22.0, h * 0.44), value, ink(17.5, c), false);
    }

    /// Petite touche de clavier
    fn key(&self, x: f32, cy: f32, label: &str) {
        let w = (self.pen.letters_width(label, ink(13.0, WHITE)) + 12.0).max(21.0);
        let r = (x - w, cy - 10.0, w, 20.0);
        self.pen.painter.rect_stroke(self.area(r), 4.0 * self.pen.s, Stroke::new(1.5 * self.pen.s, SOFT), StrokeKind::Inside);
        self.write(r, label, ink(13.0, WHITE).mid(), false);
    }

    fn check(&self, x: f32, y: f32, k: f32, color: Color32) {
        self.pen.line(&[(x - 5.0 * k, y), (x - 1.5 * k, y + 4.0 * k), (x + 6.0 * k, y - 5.0 * k)], 2.6 * k, color, false);
    }

    fn arrow(&self, x: f32, y: f32, k: f32, way: Vec2, color: Color32) {
        let side = way.perp();
        let p = |a: Vec2| (x + a.x * k, y + a.y * k);
        self.pen.shape(&[p(way * 5.5), p(side * 6.0 - way * 4.5), p(-side * 6.0 - way * 4.5)], color);
    }

    fn bar(&self, (x, y, w, h): R, share: f32) {
        let r = self.area((x, y, w, h));
        let round = h * 0.5 * self.pen.s;
        self.pen.painter.rect_filled(r, round, Color32::from_black_alpha(150));
        let mut full = r.shrink(2.0 * self.pen.s);
        full.set_width(full.width() * share.clamp(0.0, 1.0));
        self.pen.painter.rect_filled(full, round, GOLD);
        self.pen.painter.rect_stroke(r, round, Stroke::new(1.5 * self.pen.s, WHITE), StrokeKind::Inside);
    }

    /// Fond d'un trait de couleur sous les écritures de la scène
    fn toast(&self, cx: f32, y: f32, w: f32, text: &str) {
        let size = self.pen.letters_width(text, ink(17.0, WHITE)).min(w - 32.0) + 32.0;
        self.panel((cx - size * 0.5, y, size, 34.0), plate(), RED, 1.5);
        self.write((cx - size * 0.5 + 16.0, y, size - 32.0, 34.0), text, ink(17.0, WHITE).mid(), false);
    }
}

/// Un nom à écrire au-dessus d'une voiture
struct Tag {
    at: (f32, f32),
    name: String,
    mine: bool,
    ready: bool,
}

type CarQuery<'w, 's> = Query<'w, 's, (&'static GlobalTransform, Has<LocalCar>, Option<&'static RemoteCar>, Option<&'static crate::ai::Bot>), Or<(With<LocalCar>, With<RemoteCar>, With<crate::ai::Bot>)>>;

#[allow(clippy::too_many_arguments)]
pub(crate) fn home_ui(
    mut commands: Commands,
    mut contexts: EguiContexts,
    (mut home, mut chat, lobby): (ResMut<Home>, ResMut<Chat>, Res<Lobby>),
    mut f: Facts,
    (picker, loading, screen, ret): (Res<Picker>, Res<crate::ui::loading::Loading>, Res<State<AppState>>, Res<SettingsReturn>),
    (server, mut images, sounds): (Res<AssetServer>, ResMut<Assets<Image>>, Res<UiSounds>),
    (cams, cars): (Query<(&Camera, &GlobalTransform, &PlayerView)>, CarQuery),
) {
    let Some(ctx) = contexts.try_ctx_mut().cloned() else { return };
    if !hud_fonts_ready(&ctx) {
        return;
    }
    let home = &mut *home;
    if home.skies.is_empty() {
        home.skies = SKIES.iter().map(|s| contexts.add_image(server.load(s.preview))).collect();
        home.gifts = vec![None; all_gifts().len()];
        home.emotes = vec![None; EMOTES.len()];
    }
    // (chaque image se calcule une fois : une seule par passage)
    let level = f.levels.solo.level;
    let gifts = all_gifts();
    let next = next_gift(level, &f.garage).and_then(|n| gifts.iter().position(|g| *g == n));
    let wanted = next.filter(|n| home.gifts[*n].is_none()).or_else(|| home.gifts.iter().position(|g| g.is_none() && home.page == Page::Progress));
    if let Some(n) = wanted {
        home.gifts[n] = Some(contexts.add_image(gift_picture(&mut images, gifts[n].2)));
    }
    let emote = (f.garage.race_emote() as usize).clamp(1, EMOTES.len()) - 1;
    if home.emotes[emote].is_none() {
        home.emotes[emote] = Some(contexts.add_image(emote_picture(&mut images, emote)));
    }

    let area = ctx.screen_rect();
    let tall = touch_portrait();
    let s = if tall { area.width() / 480.0 } else { (area.width() / 1280.0).min(area.height() / 720.0) };
    let (w, h) = (area.width() / s, area.height() / s);
    let room = if tall {
        let [top, bottom] = tall_scene(h);
        bevy::math::Rect::new(0.02, (top + 40.0) / h, 0.98, (bottom - 8.0) / h)
    } else {
        bevy::math::Rect::new((MENU + 14.0) / w, 26.0 / h, 1.0 - 8.0 / w, (h - 720.0 + SCENE_END) / h)
    };
    if f.sandbox.room != room {
        f.sandbox.room = room;
    }
    let mut goal = None;
    // (une page de choix ouverte, ou la partie qui se charge : rien d'autre)
    if picker.open.is_some() || loading.on() {
        home.typing = false;
        if f.sandbox.goal.is_some() {
            f.sandbox.goal = None;
        }
        return;
    }

    let facts = &mut f;
    let f = &*facts;
    let layer = egui::Area::new(egui::Id::new("accueil")).order(egui::Order::Middle).fixed_pos(area.min).constrain(false);
    let (hit, over, spots) = layer
        .show(&ctx, |ui| {
            ui.set_clip_rect(area);
            ui.set_min_size(egui::Vec2::ZERO);
            let mut pen = Pen::canvas(&ctx, Vec2::new(area.min.x, area.min.y), s);
            pen.painter = ui.painter().clone();
            let mut b = Board { ui, pen, spots: Vec::new(), focus: home.focus.filter(|_| home.pad), over: None, hit: None };
            // le doigt posé sur le sol : on y va (sous tout le reste aussi)
            let ground = b.ui.interact(area, egui::Id::new("accueil sol"), if touch_on() { egui::Sense::DRAG } else { egui::Sense::hover() });
            // les noms, sous tout le reste
            if f.sandbox.visible() && crate::sandbox::sandbox_shown(screen.get(), &ret) {
                if let Some((cam, at, _)) = cams.iter().find(|c| c.2 .0 == 0) {
                    let size = cam.logical_viewport_size().unwrap_or(Vec2::ONE);
                    if let Some(p) = ground.interact_pointer_pos().filter(|_| ground.is_pointer_button_down_on()) {
                        let p = Vec2::new((p.x - area.min.x) / area.width(), (p.y - area.min.y) / area.height()) * size;
                        goal = cam.viewport_to_world(at, p).ok().and_then(|r| r.intersect_plane(Vec3::ZERO, InfinitePlane3d::new(Vec3::Y)).map(|d| r.get_point(d).xz()));
                    }
                    let tags = cars.iter().filter_map(|(tf, mine, other, bot)| {
                        let p = cam.world_to_viewport(at, tf.translation() + Vec3::Y).ok()? / size;
                        let (name, ready) = car_tag(f, &lobby, mine, other, bot)?;
                        Some(Tag { at: (p.x * w, p.y * h), name, mine, ready })
                    });
                    draw_tags(&b, tags.collect());
                }
            }
            if tall {
                tall_page(&mut b, f, &lobby, home, &mut chat, (w, h));
            } else {
                wide_page(&mut b, f, &lobby, home, &mut chat, (w, h));
            }
            (b.hit, b.over, b.spots)
        })
        .inner;
    if facts.sandbox.goal != goal {
        facts.sandbox.goal = goal;
    }
    let f = &*facts;

    // ── Manette ──
    let on_pad = f.controls.device == InputDevice::Gamepad && !touch_on() && home.quiet == 0;
    let act = &f.actions;
    let mut hit = hit;
    let mut over = over;
    if home.quiet > 0 {
    } else if !on_pad {
        home.pad = false;
    } else if home.focus.is_none() {
        // (on arrive : le menu d'abord, sur JOUER)
        (home.pad, home.focus) = (true, Some(Do::Play));
    } else if home.pad {
        if !spots.iter().any(|p| Some(p.0) == home.focus) {
            home.focus = spots.first().map(|p| p.0);
        }
        let from = spots.iter().find(|p| Some(p.0) == home.focus).map(|p| p.1.center());
        if let (Some(from), true) = (from, act.pad_nav != IVec2::ZERO) {
            let way = egui::vec2(act.pad_nav.x as f32, -act.pad_nav.y as f32);
            let score = |r: &egui::Rect| {
                let d = r.center() - from;
                let ahead = d.dot(way);
                (ahead > 2.0).then(|| ahead + (d - way * ahead).length() * 2.2)
            };
            if let Some(best) = spots.iter().filter_map(|p| score(&p.1).map(|v| (v, p.0))).min_by(|a, b| a.0.total_cmp(&b.0)) {
                home.focus = Some(best.1);
            }
        }
        if act.pad_confirm {
            hit = home.focus;
        } else if home.page == Page::None && (act.held(Action::Accelerate) || act.pad_back) {
            home.pad = false;
        }
        over = home.focus;
    } else if act.pad_confirm {
        home.pad = true;
    }

    // ── Sons, adresses, demande ──
    if over != home.over {
        home.over = over;
        if over.is_some() {
            play_ui(&mut commands, &f.settings, &sounds.hover, 0.35);
        }
    }
    if let Some(d) = hit {
        play_ui(&mut commands, &f.settings, if matches!(d, Do::Sky(_) | Do::Ready) { &sounds.toggle } else { &sounds.click }, 0.6);
        if let (Do::Copy(n), Some((_, ip, vpn))) = (d, &home.address) {
            ctx.copy_text(if n == 0 { vpn.clone().unwrap_or_default() } else { ip.clone() });
        }
        if d == Do::CopyReport {
            ctx.copy_text(home.report.text.clone());
        }
        home.asked = Some(d);
    }
    let now = ctx.input(|i| i.time);
    if home.page == Page::Invite && home.address.as_ref().is_none_or(|a| now - a.0 > 3.0) {
        let ip = local_ip().map(|i| i.to_string()).unwrap_or_else(|| "?".into());
        let vpn = vpn_ip().map(|i| i.to_string()).filter(|v| *v != ip);
        home.address = Some((now, ip, vpn));
    }
}

/// Le nom d'une voiture du bac, et si son joueur est prêt
fn car_tag(f: &Facts, lobby: &Lobby, mine: bool, other: Option<&RemoteCar>, bot: Option<&crate::ai::Bot>) -> Option<(String, bool)> {
    if let Some(b) = bot {
        return Some((b.name.clone(), false));
    }
    if mine {
        return Some((f.me.pseudo.clone(), lobby.role == LobbyRole::Client && lobby.my_ready));
    }
    let n = other?.index;
    if let Some(p) = lobby.info.players.iter().find(|p| p.index == n) {
        return Some((p.pseudo.clone(), p.ready && n > 0));
    }
    let bot = (n as usize).checked_sub(MAX_PLAYERS)?;
    lobby.info.bot_names.get(bot).map(|b| (b.clone(), false))
}

fn draw_tags(b: &Board, mut tags: Vec<Tag>) {
    // (de haut en bas ; deux noms qui se touchent s'écartent)
    tags.sort_by(|a, c| a.at.1.total_cmp(&c.at.1).then(a.name.cmp(&c.name)));
    let mut put: Vec<R> = Vec::new();
    for t in &tags {
        let w = b.pen.letters_width(&t.name, ink(15.0, WHITE)) + if t.ready { 36.0 } else { 18.0 };
        let mut r = (t.at.0 - w * 0.5, t.at.1 - 50.0, w, 22.0);
        for q in &put {
            if (r.0 - q.0) < q.2 && (q.0 - r.0) < r.2 && (r.1 - q.1).abs() < 23.0 {
                r.1 = q.1 + 23.0;
            }
        }
        put.push(r);
        b.pen.painter.rect_filled(b.area(r), 5.0 * b.pen.s, plate());
        let line = if t.mine { CYAN } else { Color32::from_white_alpha(80) };
        b.pen.painter.rect_stroke(b.area(r), 5.0 * b.pen.s, Stroke::new(1.5 * b.pen.s, line), StrokeKind::Inside);
        b.write((r.0 + 9.0, r.1, w, 22.0), &t.name, ink(15.0, if t.mine { CYAN } else { WHITE }), false);
        if t.ready {
            b.check(r.0 + w - 16.0, r.1 + 11.0, 1.0, GREEN);
        }
    }
}

// ───────────────────────────── Morceaux ─────────────────────────────

/// Les réglages de la partie : nom, valeur, ce qu'on ouvre
fn match_tiles(f: &Facts, lobby: &Lobby) -> Vec<(&'static str, String, Do)> {
    let guest = matches!(lobby.role, LobbyRole::Client | LobbyRole::Joining);
    let mut all = Vec::new();
    if guest {
        all.push(("Mode", lobby.info.mode.clone(), Do::Nothing));
        all.push(("Circuit", lobby.info.circuit.clone(), Do::Nothing));
        if lobby.content_ready() {
            all.push(("Manches", rounds_label(active_mode().rules.rounds), Do::Nothing));
        }
        all.push(("PNJ", bots_label(lobby.info.bots), Do::Nothing));
        return all;
    }
    let online = lobby.role == LobbyRole::Host;
    let (mode, circuit) = if online { (&lobby.host_mode, &lobby.host_circuit) } else { (&f.sel.mode, &f.sel.id) };
    let mode = mode_to_play(mode);
    let name = f.sel.list.iter().find(|(id, _)| id == circuit).map_or("?".to_string(), |(_, n)| n.clone());
    all.push(("Mode", mode.as_ref().map_or("?".into(), |m| m.name.clone()), Do::Pick(Pick::Mode)));
    all.push(("Circuit", name, Do::Pick(Pick::Circuit)));
    if let Some(m) = &mode {
        all.push(("Manches", rounds_label(m.rules.rounds), Do::Pick(Pick::Rounds)));
        if m.rules.win.optional_teams() {
            all.push(("Équipes", if m.rules.by_team { "Oui" } else { "Chacun pour soi" }.into(), Do::Teams));
        }
    }
    let bots = if online { if lobby.host_npc { lobby.host_bot_count } else { 0 } } else if f.setup.npc { f.setup.bots } else { 0 };
    all.push(("PNJ", bots_label(bots), Do::Pick(Pick::Bots)));
    all
}

fn bots_label(n: u8) -> String {
    if n == 0 { "Aucun".into() } else { format!("{n} PNJ") }
}

/// Le gros bouton JOUER, avec dessous ce qu'on attend
fn play_button(b: &mut Board, lobby: &Lobby, r: R, size: f32) {
    let waiting = match lobby.role {
        LobbyRole::None => None,
        LobbyRole::Host => {
            let late: Vec<&str> = lobby.info.players.iter().filter(|p| p.index > 0 && !(p.ready && p.content)).map(|p| p.pseudo.as_str()).collect();
            (!all_ready(lobby)).then(|| if late.is_empty() { "On attend un joueur".into() } else { format!("On attend {}", late.join(", ")) })
        }
        _ if lobby.info.playing => Some("Une partie est en cours".to_string()),
        _ => Some("L'hôte lance la partie".to_string()),
    };
    let c = b.button(r, Do::Play, waiting.is_none(), Look::Main);
    let (x, y, w, h) = r;
    match waiting {
        None => b.write((x + 10.0, y, w - 20.0, h), "JOUER", ink(size, c).mid(), true),
        Some(why) => {
            b.write((x + 10.0, y + h * 0.06, w - 20.0, h * 0.55), "JOUER", ink(size * 0.8, c).mid(), true);
            b.write((x + 12.0, y + h * 0.58, w - 24.0, h * 0.34), &why, ink(14.0, c).mid(), false);
        }
    }
}

/// PRÊT : pour les joueurs invités ; l'hôte y voit combien le sont
fn ready_button(b: &mut Board, lobby: &Lobby, r: R) {
    match lobby.role {
        LobbyRole::Client if !lobby.content_ready() => {
            let got = (0..BLOB_KINDS).map(|k| lobby.progress(k)).sum::<f32>() / BLOB_KINDS as f32;
            b.big(r, &format!("REÇOIT {:.0} %", got * 100.0), 19.0, Do::Ready, false, Look::Go);
        }
        LobbyRole::Client if lobby.my_ready => {
            let c = b.button(r, Do::Ready, true, Look::Go);
            b.write((r.0 + 8.0, r.1, r.2 - 36.0, r.3), "PRÊT", ink(25.0, c).mid(), true);
            b.check(r.0 + r.2 - 26.0, r.1 + r.3 * 0.5, 1.6, c);
        }
        LobbyRole::Client => {
            b.button(r, Do::Ready, true, Look::Plain);
            b.panel(r, Color32::from_rgba_unmultiplied(0x35, 0xE6, 0xA8, 26), GREEN, 2.0);
            b.write((r.0 + 8.0, r.1, r.2 - 16.0, r.3), "PRÊT ?", ink(25.0, GREEN).mid(), true);
        }
        LobbyRole::Host if lobby.info.players.len() > 1 => {
            let (n, all) = (lobby.info.players.iter().filter(|p| p.index > 0 && p.ready).count(), lobby.info.players.len() - 1);
            b.big(r, &format!("PRÊTS {n}/{all}"), 22.0, Do::Ready, false, Look::Go);
        }
        _ => b.big(r, "PRÊT", 25.0, Do::Ready, false, Look::Go),
    }
}

fn invite_button(b: &mut Board, lobby: &Lobby, r: R) {
    match lobby.role {
        LobbyRole::Client | LobbyRole::Joining => b.big(r, "Quitter le salon", 18.0, Do::Leave, true, Look::Gold),
        LobbyRole::Host => b.big(r, &format!("Salon : {}/{MAX_PLAYERS}", lobby.info.players.len().max(1)), 18.0, Do::Invite, true, Look::Gold),
        LobbyRole::None => b.big(r, "+ Inviter un ami", 18.0, Do::Invite, true, Look::Gold),
    }
}

/// Voiture d'avant, nom, voiture d'après, emote (et l'équipe voulue)
fn car_row(b: &mut Board, f: &Facts, lobby: &Lobby, home: &Home, (x, y, w, h): R) {
    let gap = 8.0;
    let team = lobby.active() && lobby.info.teams;
    let (emote_w, team_w) = (h * 2.9, if team { h * 2.9 + gap } else { 0.0 });
    let name_w = w - 2.0 * h - emote_w - team_w - 3.0 * gap;
    let mut at = x;
    if team {
        let look = Look::Gold;
        b.line((at, y, team_w - gap, h), &format!("Équipe {}", team_wish_name(lobby.my_team)), 16.0, Do::Pick(Pick::Team), !lobby.info.playing, look, 0.5);
        at += team_w;
    }
    let dark = |b: &mut Board, r: R, act: Do| {
        b.panel(r, plate(), thin(), 1.5);
        b.button(r, act, true, Look::Plain)
    };
    let c = dark(b, (at, y, h, h), Do::Car(-1));
    b.arrow(at + h * 0.5, y + h * 0.5, 1.0, Vec2::NEG_X, c);
    at += h + gap;
    let c = dark(b, (at, y, name_w, h), Do::Pick(Pick::Car));
    let (model, look) = f.choice.car(&f.garage);
    b.write((at + 10.0, y, name_w - 20.0, h), &look_name(model, &look), ink(20.0, c).mid(), true);
    at += name_w + gap;
    let c = dark(b, (at, y, h, h), Do::Car(1));
    b.arrow(at + h * 0.5, y + h * 0.5, 1.0, Vec2::X, c);
    at += h + gap;
    let r = (at, y, emote_w, h);
    b.button(r, Do::Emote, true, Look::Gold);
    if let Some(Some(id)) = home.emotes.get((f.garage.race_emote() as usize).clamp(1, EMOTES.len()) - 1) {
        b.pen.picture((at + 6.0, y + 4.0, h - 8.0, h - 8.0), *id);
    }
    b.write((at + h, y, emote_w - h - 34.0, h), "Emote", ink(17.0, WHITE), false);
    if f.controls.device == InputDevice::KeyboardMouse && !touch_on() {
        if let Some(k) = f.controls.keyboard[Action::Emote.index()][0] {
            b.key(at + emote_w - 10.0, y + h * 0.5, &k.label());
        }
    }
}

/// Le niveau (carré jaune), le pseudo, la barre de points
fn level_row(b: &mut Board, f: &Facts, (x, y, w, h): R) {
    let t = &f.levels.solo;
    b.pen.rect(x, y, h, h, 9.0, GOLD);
    b.write((x + 4.0, y, h - 8.0, h), &t.level.to_string(), ink(h * 0.55, DARK).mid(), true);
    let (tx, tw) = (x + h + 12.0, w - h - 12.0);
    // (toucher son nom le change)
    b.button((tx - 6.0, y - 5.0, tw + 6.0, h * 0.5), Do::Pick(Pick::Name), true, Look::Bare);
    b.write((tx, y - 4.0, tw, h * 0.46), &f.me.pseudo, ink(18.0, WHITE), false);
    let cost = level_cost(t.level);
    b.bar((tx, y + h * 0.44, tw, 12.0), t.points as f32 / cost as f32);
    b.write((tx, y + h * 0.72, tw, h * 0.34), &format!("{} / {cost} points", t.points), ink(13.0, SOFT), false);
}

/// Bouton du décor, en haut à droite
fn sky_button(b: &mut Board, f: &Facts, home: &Home, right: f32, y: f32, h: f32) {
    let n = f.choice.sky_index();
    let text = format!("Décor : {}", SKIES[n].label);
    let tw = b.pen.letters_width(&text, ink(17.0, WHITE)).min(210.0);
    let pic = (h - 14.0) * 1.8;
    let w = tw + pic + 46.0;
    let r = (right - w, y, w, h);
    b.panel(r, plate(), thin(), 1.5);
    let c = b.button(r, Do::Skies, true, Look::Plain);
    b.pen.picture((r.0 + 7.0, y + 7.0, pic, h - 14.0), home.skies[n]);
    b.write((r.0 + pic + 16.0, y, tw + 1.0, h), &text, ink(17.0, c), false);
    b.arrow(r.0 + w - 17.0, y + h * 0.5, 1.0, Vec2::Y, c);
}

/// La liste des décors : dix cases, une seule cochée
fn sky_panel(b: &mut Board, f: &Facts, home: &Home, (x, y, w, row): R) {
    let now = f.choice.sky_index();
    b.window((x, y, w, 92.0 + row * SKIES.len() as f32));
    b.write((x + 14.0, y + 8.0, w - 70.0, 34.0), "Décor du bac à sable", ink(19.0, GOLD), true);
    close_cross(b, x + w - 42.0, y + 9.0, 32.0);
    for (n, sky) in SKIES.iter().enumerate() {
        let r = (x + 12.0, y + 48.0 + row * n as f32, w - 24.0, row - 3.0);
        let on = n == now;
        let c = b.button(r, Do::Sky(n as u8), true, if on { Look::Chosen } else { Look::Bare });
        let (cy, side) = (r.1 + r.3 * 0.5, 20.0);
        let case = (r.0 + 9.0, cy - side * 0.5, side, side);
        if on {
            b.pen.rect(case.0, case.1, side, side, 4.0, GOLD);
            b.check(case.0 + side * 0.5, cy + 0.5, 1.15, DARK);
        } else {
            b.pen.painter.rect_stroke(b.area(case), 4.0 * b.pen.s, Stroke::new(2.0 * b.pen.s, SOFT), StrokeKind::Inside);
        }
        let pic = (row - 11.0) * 1.9;
        b.pen.picture((r.0 + 38.0, r.1 + 4.0, pic, row - 11.0), home.skies[n]);
        b.write((r.0 + 48.0 + pic, r.1, w - pic - 82.0, r.3), sky.label, ink(17.0, if on { WHITE } else { c }), false);
    }
    b.write((x + 18.0, y + 52.0 + row * SKIES.len() as f32, w - 36.0, 28.0), "Chacun voit le décor qu'il a choisi", ink(14.0, SOFT), false);
}

fn close_cross(b: &mut Board, x: f32, y: f32, side: f32) {
    let c = b.button((x, y, side, side), Do::Close, true, Look::Plain);
    let (m, k) = (side * 0.5, side * 0.17);
    for d in [1.0, -1.0] {
        b.pen.line(&[(x + m - k, y + m - k * d), (x + m + k, y + m + k * d)], 2.5, c, false);
    }
}

/// Les messages du salon, et la case où l'on écrit
fn chat_panel(b: &mut Board, chat: &mut Chat, home: &mut Home, lobby: &Lobby, f: &Facts, (x, y, w, h): R) {
    b.panel((x, y, w, h), Color32::from_rgba_unmultiplied(0x0C, 0x18, 0x30, 205), thin(), 1.5);
    let s = b.pen.s;
    let lines = ((h - 52.0) / 21.0) as usize;
    let skip = chat.lines.len().saturating_sub(lines);
    for (n, (l, _)) in chat.lines.iter().skip(skip).enumerate() {
        let r = (x + 12.0, y + 8.0 + 21.0 * n as f32, w - 24.0, 21.0);
        if l.from.is_empty() {
            b.write(r, &l.text, ink(14.5, GOLD), false);
        } else {
            let who = b.pen.letters_width(&l.from, ink(15.0, WHITE)).min(w * 0.4);
            b.write((r.0, r.1, who + 1.0, r.3), &l.from, ink(15.0, CYAN), false);
            b.write((r.0 + who + 6.0, r.1, r.2 - who - 6.0, r.3), &l.text, ink(15.0, WHITE), false);
        }
    }
    let place = (x + 12.0, y + h - 40.0, w - 24.0, 30.0);
    let id = egui::Id::new("accueil chat");
    let hint = egui::RichText::new(if touch_on() { "Écrire un message" } else { "Entrée : écrire un message" }).color(SOFT);
    let font = egui::FontId::new(15.0 * s, egui::FontFamily::Name("hud_texte".into()));
    b.panel(place, Color32::from_rgb(0x08, 0x10, 0x22), if home.typing { CYAN } else { thin() }, 1.5);
    let edit = egui::TextEdit::singleline(&mut chat.draft).id(id).hint_text(hint).font(font).text_color(WHITE).frame(false).char_limit(CHAT_MAX_LEN).vertical_align(egui::Align::Center).margin(egui::Margin::symmetric((10.0 * s) as i8, 0));
    let area = b.area(place);
    let r = b.ui.put(area, edit);
    let enter = b.ui.input(|i| i.key_pressed(egui::Key::Enter));
    if r.lost_focus() {
        if enter {
            let text = std::mem::take(&mut chat.draft);
            chat.say(lobby.role == LobbyRole::Host, &f.me.pseudo, &text);
        }
    } else if enter && !home.typing && !touch_on() {
        r.request_focus();
    }
    home.typing = r.has_focus();
}

/// Notre adresse à donner, et qui est là
fn invite_page(b: &mut Board, home: &Home, lobby: &Lobby, (x, y, w, h): R) {
    b.window((x, y, w, h));
    b.write((x + 24.0, y + 14.0, w - 90.0, 44.0), "Inviter un ami", ink(27.0, GOLD), true);
    close_cross(b, x + w - 56.0, y + 18.0, 36.0);
    b.write((x + 24.0, y + 58.0, w - 48.0, 24.0), "Donne-lui cette adresse : il la tape dans « Rejoindre un ami ».", ink(16.0, SOFT), false);
    let (_, ip, vpn) = home.address.clone().unwrap_or_default();
    let mut at = y + 92.0;
    for (n, name, address) in [(0, "Ami à distance", vpn.clone()), (1, "Même maison", Some(ip))] {
        let Some(address) = address else { continue };
        b.panel((x + 24.0, at, w - 48.0, 58.0), Color32::from_rgb(0x14, 0x24, 0x4A), thin(), 1.5);
        b.write((x + 38.0, at + 6.0, w - 200.0, 18.0), name, ink(13.0, SOFT), false);
        b.write((x + 38.0, at + 24.0, w - 200.0, 28.0), &address, ink(22.0, WHITE), false);
        b.line((x + w - 146.0, at + 9.0, 110.0, 40.0), "Copier", 17.0, Do::Copy(n), true, Look::Plain, 0.5);
        at += 66.0;
    }
    if vpn.is_none() {
        b.write((x + 24.0, at, w - 48.0, 20.0), "Amis à distance : installez tous Tailscale (gratuit) et connectez-le,", ink(14.0, SOFT), false);
        b.write((x + 24.0, at + 18.0, w - 48.0, 20.0), "ton adresse s'affichera ici.", ink(14.0, SOFT), false);
        at += 44.0;
    }
    b.write((x + 24.0, at + 4.0, w - 48.0, 26.0), &format!("Dans le salon ({}/{MAX_PLAYERS})", lobby.info.players.len()), ink(17.0, WHITE), false);
    at += 34.0;
    for (n, p) in lobby.info.players.iter().enumerate() {
        let r = (x + 24.0 + (n % 2) as f32 * (w - 48.0) * 0.5, at + (n / 2) as f32 * 26.0, (w - 48.0) * 0.5 - 10.0, 24.0);
        let state = if p.index == 0 { "hôte" } else if !p.content { "reçoit la partie" } else if p.ready { "prêt" } else { "pas prêt" };
        b.write(r, &format!("{}  ·  {state}", p.pseudo), ink(16.0, if p.ready { GREEN } else { WHITE }), false);
    }
    b.line((x + 24.0, y + h - 60.0, 210.0, 42.0), "Fermer le salon", 17.0, Do::Leave, true, Look::Plain, 0.5);
    b.big((x + w - 234.0, y + h - 60.0, 210.0, 42.0), "Au bac à sable", 18.0, Do::Close, true, Look::Main);
}

/// Le jeu a planté la dernière fois : ce qui s'est passé, et le rapport à donner
fn report_page(b: &mut Board, home: &Home, (x, y, w, h): R) {
    b.window((x, y, w, h));
    b.write((x + 24.0, y + 14.0, w - 90.0, 44.0), "Le jeu a planté", ink(27.0, GOLD), true);
    close_cross(b, x + w - 56.0, y + 18.0, 36.0);
    let mut at = y + 64.0;
    let text = format!("La dernière fois ({}), le jeu s'est arrêté tout seul. Désolé ! Un rapport a été écrit pour comprendre pourquoi.", home.report.date);
    at += b.paragraph((x + 24.0, at, w - 48.0), &text, ink(16.0, WHITE), 22.0) + 12.0;
    let lines = b.wrapped(&home.report.what, ink(14.0, SOFT), w - 76.0);
    let tall = lines.len().min(4) as f32 * 19.0 + 20.0;
    b.panel((x + 24.0, at, w - 48.0, tall), Color32::from_rgb(0x08, 0x10, 0x22), thin(), 1.5);
    for (n, l) in lines.iter().take(4).enumerate() {
        b.write((x + 38.0, at + 10.0 + n as f32 * 19.0, w - 76.0, 19.0), l, ink(14.0, SOFT), false);
    }
    at += tall + 14.0;
    b.paragraph((x + 24.0, at, w - 48.0), "Envoie-le à l'auteur du jeu, avec ce que tu étais en train de faire. Il contient ton matériel, ton pseudo et ce que le jeu faisait. Rien n'est envoyé tout seul.", ink(15.0, SOFT), 21.0);
    if !home.report_note.is_empty() {
        b.write((x + 24.0, y + h - 92.0, w - 48.0, 22.0), home.report_note, ink(15.0, GREEN), false);
    }
    let (bw, by) = ((w - 72.0) / 3.0, y + h - 62.0);
    if cfg!(target_os = "android") {
        // (egui n'a pas le presse-papiers du téléphone : la feuille de partage)
        b.big((x + 24.0, by, bw * 2.0 + 12.0, 44.0), "Partager", 18.0, Do::ShowReport, true, Look::Main);
    } else {
        b.big((x + 24.0, by, bw, 44.0), "Copier", 18.0, Do::CopyReport, true, Look::Main);
        b.line((x + 36.0 + bw, by, bw, 44.0), "Voir le fichier", 17.0, Do::ShowReport, true, Look::Plain, 0.5);
    }
    b.line((x + 48.0 + bw * 2.0, by, bw, 44.0), "Fermer", 17.0, Do::Close, true, Look::Plain, 0.5);
}

/// Les cadeaux de chaque niveau
fn progress_page(b: &mut Board, home: &Home, f: &Facts, (x, y, w, h): R, columns: usize) {
    b.window((x, y, w, h));
    b.panel((x, y, w, h), DARK, thin(), 1.5);
    let t = &f.levels.solo;
    b.write((x + 28.0, y + 16.0, w - 160.0, 52.0), "Progression", ink(30.0, GOLD), true);
    b.line((x + w - 116.0, y + 22.0, 88.0, 40.0), "Retour", 17.0, Do::Close, true, Look::Plain, 0.5);
    let cost = level_cost(t.level);
    let left = cost.saturating_sub(t.points);
    let more = format!("encore {left} point{} pour le niveau {}", if left > 1 { "s" } else { "" }, t.level + 1);
    b.write((x + 28.0, y + 76.0, 80.0, 28.0), &format!("Niveau {}", t.level), ink(18.0, WHITE), false);
    let under = columns < 4;
    let more_w = b.pen.letters_width(&more, ink(17.0, WHITE));
    b.bar((x + 114.0, y + 82.0, w - 142.0 - if under { 0.0 } else { more_w + 18.0 }, 15.0), t.points as f32 / cost as f32);
    if under {
        b.write((x + 28.0, y + 102.0, w - 56.0, 24.0), &more, ink(16.0, SOFT), false);
    } else {
        b.write((x + w - 28.0 - more_w, y + 76.0, more_w + 1.0, 28.0), &more, ink(17.0, SOFT), false);
    }
    let top = y + if under { 134.0 } else { 120.0 };
    let gifts = all_gifts();
    let (gap, rows) = (12.0, gifts.len().div_ceil(columns));
    let cw = (w - 56.0 - gap * (columns - 1) as f32) / columns as f32;
    let ch = ((y + h - 26.0 - top - gap * (rows - 1) as f32) / rows as f32).min(150.0);
    let next = next_gift(t.level, &f.garage).and_then(|n| gifts.iter().position(|g| *g == n));
    for (n, (from, to, gift)) in gifts.iter().enumerate() {
        let r = (x + 28.0 + (n % columns) as f32 * (cw + gap), top + (n / columns) as f32 * (ch + gap), cw, ch);
        let won = *to <= t.level || from != to && gift.owned(&f.garage);
        // (un garage que chaque niveau peut maintenant donner)
        let maybe = from != to && t.level + 1 >= *from;
        let (state, color) = if won { ("Gagné", GREEN) } else if maybe { ("À trouver", GOLD) } else if next == Some(n) { ("Prochain", GOLD) } else { ("À gagner", SOFT) };
        let near = won || maybe || next == Some(n);
        b.panel(r, Color32::from_white_alpha(18), if near { color } else { thin() }, 2.0);
        b.write((r.0 + 12.0, r.1 + 7.0, cw * 0.55, 22.0), &if from == to { format!("Niveau {to}") } else if under { format!("Niv. {from}-{to}") } else { format!("Niveaux {from} à {to}") }, ink(15.0, WHITE), false);
        b.write((r.0 + cw * 0.55, r.1 + 7.0, cw * 0.45 - 12.0, 22.0), state, ink(14.0, color).end(), false);
        let side = (ch - 66.0).min(cw * 0.6);
        if let Some(id) = home.gifts[n] {
            let mut pen = b.pen.lens((0.0, 0.0), (0.0, 0.0), 1.0);
            pen.painter = b.pen.painter.clone();
            // (pas encore gagné : plus pâle)
            pen.fade = if near { 1.0 } else { 0.5 };
            pen.picture((r.0 + (cw - side) * 0.5, r.1 + 32.0, side, side), id);
        }
        b.write((r.0 + 8.0, r.1 + ch - 30.0, cw - 16.0, 24.0), &gift.short_label(), ink(16.0, WHITE).mid(), false);
    }
}

/// Ce qui ne va pas, ou ce qu'il faut savoir
fn message(lobby: &Lobby) -> Option<String> {
    if let Some(e) = &lobby.error {
        return Some(e.clone());
    }
    (lobby.role == LobbyRole::Client && lobby.info.playing && lobby.skip_epoch == Some(lobby.info.epoch)).then(|| "Une partie est en cours : tu joueras la suivante.".into())
}

// ───────────────────────────── Écran couché ─────────────────────────────

fn wide_page(b: &mut Board, f: &Facts, lobby: &Lobby, home: &mut Home, chat: &mut Chat, (w, h): (f32, f32)) {
    let online = lobby.active();
    // ── Menu ──
    b.pen.rect(0.0, 0.0, MENU, h, 0.0, DARK);
    b.pen.rect(MENU, 0.0, 4.0, h, 0.0, CYAN);
    b.write((26.0, 20.0, 230.0, 36.0), "RING", ink(34.0, WHITE), true);
    b.write((26.0, 54.0, 230.0, 36.0), "RACERS", ink(34.0, WHITE), true);
    play_button(b, lobby, (20.0, 107.0, 228.0, 63.0), 31.0);
    let mut y = 186.0;
    let mut entry = |b: &mut Board, text: &str, act: Do, on: bool, chosen: bool| {
        b.line((20.0, y, 228.0, 40.0), text, 18.0, act, on, if chosen { Look::Chosen } else { Look::Plain }, 0.0);
        if act == Do::Garage && f.controls.device == InputDevice::KeyboardMouse && !touch_on() {
            b.key(232.0, y + 20.0, "G");
        }
        y += 48.0;
    };
    if !touch_on() {
        entry(b, "Multijoueur local", Do::Local, !online, false);
    }
    entry(b, "Rejoindre un ami", Do::Join, !online, false);
    entry(b, "Garage", Do::Garage, true, false);
    entry(b, "Progression", Do::Progress, true, home.page == Page::Progress);
    if editor_on() {
        entry(b, "Éditeur", Do::Editor, !online, false);
    }
    entry(b, "Paramètres", Do::Settings, true, false);
    entry(b, "Quitter", Do::Quit, true, false);
    // ── Prochain cadeau, niveau ──
    let low = h - 720.0;
    if let Some((from, to, gift)) = next_gift(f.levels.solo.level, &f.garage) {
        let n = all_gifts().iter().position(|g| g.2 == gift).unwrap_or(0);
        let r = (14.0, low + 542.0, 240.0, 56.0);
        b.button(r, Do::Progress, true, Look::Bare);
        b.pen.rect(20.0, low + 548.0, 44.0, 44.0, 6.0, Color32::from_white_alpha(22));
        if let Some(id) = home.gifts[n] {
            b.pen.picture((22.0, low + 550.0, 40.0, 40.0), id);
        }
        b.write((74.0, low + 547.0, 176.0, 20.0), &if from == to { format!("Prochain cadeau, niveau {to}") } else { format!("À trouver, niveaux {from} à {to}") }, ink(13.5, SOFT), false);
        b.write((74.0, low + 567.0, 176.0, 24.0), &gift.short_label(), ink(18.0, GOLD), false);
    }
    level_row(b, f, (20.0, low + 621.0, 228.0, 48.0));
    b.write((20.0, low + 694.0, 228.0, 18.0), &format!("Version {}", crate::build_stamp()), ink(11.0, Color32::from_rgb(0x6E, 0x7A, 0x96)), false);

    // ── La partie, en bas ──
    let x0 = MENU + 20.0;
    let bar_w = (w - x0 - 16.0).min(1240.0);
    let bar = (x0 + (w - x0 - 16.0 - bar_w) * 0.5, h - 88.0, bar_w, 72.0);
    b.panel(bar, plate(), thin(), 1.5);
    let mut right = bar.0 + bar.2 - 9.0;
    invite_button(b, lobby, (right - 176.0, bar.1 + 9.0, 176.0, 54.0));
    right -= 183.0;
    ready_button(b, lobby, (right - 134.0, bar.1 + 9.0, 134.0, 54.0));
    right -= 141.0;
    let tiles = match_tiles(f, lobby);
    let tw = (right - bar.0 - 9.0) / tiles.len() as f32;
    for (n, (name, value, act)) in tiles.iter().enumerate() {
        b.tile((bar.0 + 9.0 + tw * n as f32, bar.1 + 9.0, tw - 7.0, 54.0), name, value, *act, *act != Do::Nothing);
    }

    // ── La voiture ──
    let middle = (x0 + w - 16.0) * 0.5;
    let row = if online && lobby.info.teams { 620.0 } else { 476.0 };
    car_row(b, f, lobby, home, (middle - row * 0.5, h - 140.0, row, 44.0));
    if home.focus.is_some() && f.controls.device == InputDevice::Gamepad && !touch_on() {
        let key = |k| f.pad.style.button(k);
        let help = if home.pad { format!("{} : rouler dans le bac", key(GamepadButton::RightTrigger2)) } else { format!("{} : menu", key(GamepadButton::South)) };
        let tw = b.pen.letters_width(&help, ink(15.0, WHITE)) + 22.0;
        b.panel((middle - tw * 0.5, h - 172.0, tw, 25.0), plate(), thin(), 1.0);
        b.write((middle - tw * 0.5, h - 172.0, tw, 25.0), &help, ink(15.0, WHITE).mid(), false);
    }

    // ── Le haut : messages, décor ──
    if online && f.settings.show_chat {
        chat_panel(b, chat, home, lobby, f, (x0, 16.0, 264.0, 134.0));
    } else {
        home.typing = false;
    }
    if let Some(m) = message(lobby) {
        b.toast(middle, 160.0, w - x0 - 40.0, &m);
    }
    if f.sandbox.visible() && home.page != Page::Skies {
        sky_button(b, f, home, w - 16.0, 16.0, 44.0);
    }
    match home.page {
        Page::None => {}
        Page::Skies => sky_panel(b, f, home, (w - 286.0, 16.0, 270.0, 41.0)),
        Page::Invite => invite_page(b, home, lobby, (middle - 290.0, h * 0.5 - 215.0, 580.0, 430.0)),
        Page::Report => report_page(b, home, (middle - 290.0, h * 0.5 - 180.0, 580.0, 360.0)),
        Page::Progress => {
            let pw = (w - x0 - 40.0).min(960.0);
            progress_page(b, home, f, (middle - pw * 0.5, h * 0.5 - 326.0, pw, 652.0), 4);
        }
    }
}

// ───────────────────────────── Téléphone debout ─────────────────────────────

/// Haut et bas de la vue du bac (téléphone debout)
fn tall_scene(h: f32) -> [f32; 2] {
    [84.0, h - 486.0]
}

fn tall_page(b: &mut Board, f: &Facts, lobby: &Lobby, home: &mut Home, chat: &mut Chat, (w, h): (f32, f32)) {
    let online = lobby.active();
    let [top, bottom] = tall_scene(h);
    let (x, full) = (14.0, w - 28.0);
    b.pen.rect(0.0, 0.0, w, top, 0.0, DARK);
    b.pen.rect(0.0, top, w, 3.0, 0.0, CYAN);
    b.pen.rect(0.0, bottom, w, h - bottom, 0.0, DARK);
    b.pen.rect(0.0, bottom, w, 3.0, 0.0, CYAN);
    // (sous l'encoche du téléphone)
    b.write((x + 4.0, 28.0, 220.0, 46.0), "RING RACERS", ink(27.0, WHITE), true);
    level_row(b, f, (w - 226.0, 31.0, 212.0, 42.0));
    if online && f.settings.show_chat {
        chat_panel(b, chat, home, lobby, f, (x, top + 12.0, 240.0, 118.0));
    } else {
        home.typing = false;
    }
    if f.sandbox.visible() {
        sky_button(b, f, home, w - 14.0, top + 12.0, 44.0);
    }
    let mut y = bottom + 14.0;
    car_row(b, f, lobby, home, (x, y, full, 50.0));
    y += 60.0;
    let tiles = match_tiles(f, lobby);
    let half = (full - 8.0) * 0.5;
    let rows = tiles.len().div_ceil(2);
    let th = if rows > 2 { 46.0 } else { 58.0 };
    for (n, (name, value, act)) in tiles.iter().enumerate() {
        let wide = if n + 1 == tiles.len() && n % 2 == 0 { full } else { half };
        b.tile((x + (n % 2) as f32 * (half + 8.0), y + (n / 2) as f32 * (th + 8.0), wide, th), name, value, *act, *act != Do::Nothing);
    }
    y += if rows > 2 { 162.0 } else { 132.0 };
    let guest = lobby.role == LobbyRole::Client;
    if online {
        play_button(b, lobby, (x, y, if guest { half * 0.8 } else { half * 1.2 }, 66.0), 30.0);
        let px = x + if guest { half * 0.8 } else { half * 1.2 } + 8.0;
        ready_button(b, lobby, (px, y, x + full - px, 66.0));
    } else {
        play_button(b, lobby, (x, y, full, 66.0), 34.0);
    }
    y += 76.0;
    invite_button(b, lobby, (x, y, half, 52.0));
    b.line((x + half + 8.0, y, half, 52.0), "Rejoindre un ami", 18.0, Do::Join, !online, Look::Plain, 0.5);
    y += 60.0;
    let four = (full - 24.0) / 4.0;
    for (n, (name, act)) in [("Garage", Do::Garage), ("Progression", Do::Progress), ("Paramètres", Do::Settings), ("Quitter", Do::Quit)].into_iter().enumerate() {
        let r = (x + (four + 8.0) * n as f32, y, four, 52.0);
        let c = b.button(r, act, true, Look::Plain);
        b.write((r.0 + 6.0, r.1, four - 12.0, 52.0), name, ink(17.0, c).mid(), false);
    }
    if let Some(m) = message(lobby) {
        b.toast(w * 0.5, bottom - 48.0, w - 24.0, &m);
    }
    match home.page {
        Page::None => {}
        Page::Skies => sky_panel(b, f, home, (w - 334.0, top + 12.0, 320.0, 54.0)),
        Page::Invite => invite_page(b, home, lobby, (8.0, h * 0.5 - 230.0, w - 16.0, 460.0)),
        Page::Report => report_page(b, home, (8.0, h * 0.5 - 190.0, w - 16.0, 380.0)),
        Page::Progress => progress_page(b, home, f, (6.0, 24.0, w - 12.0, h - 40.0), 3),
    }
}
