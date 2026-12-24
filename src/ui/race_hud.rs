//! HUD de course « Rétro arcade » : rivaux, vie, objets, essence, voxels, or,
//! compteur de vitesse, mini-carte, zone, chat, éliminations, événement camion.
//! Dessiné avec le crayon de `ui/pen.rs`, aux mesures de la maquette
//! (1920 x 1080). Nouvel objet : une grille dans `outils/icones_objets.py`,
//! puis une ligne dans `item_look`.

use crate::ui::overlay::scoreboard_window;
use crate::ui::pen::*;
use crate::*;
use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy_egui::egui::{self, Color32};
use bevy_egui::EguiContexts;
use std::sync::Arc;

const CYAN: Color32 = Color32::from_rgb(0x35, 0xD6, 0xE6);
const PINK: Color32 = Color32::from_rgb(0xFF, 0x2E, 0x6E);
const GOLD: Color32 = Color32::from_rgb(0xFF, 0xD2, 0x3D);
const ORANGE: Color32 = Color32::from_rgb(0xFF, 0xA2, 0x1F);
/// Fond des cercles (les transparences paraissent plus claires en jeu que
/// dans la maquette : elles sont donc plus fortes ici)
const PLATE: Color32 = Color32::from_rgba_premultiplied(0x12, 0x22, 0x42, 226);
const MINT: Color32 = Color32::from_rgb(0x35, 0xE6, 0xA8);
/// Dégradés : notre vie, l'essence, les voxels, la vitesse
const LIFE: [Color32; 3] = [Color32::from_rgb(0x0B, 0x9A, 0x45), Color32::from_rgb(0x22, 0xD4, 0x5E), Color32::from_rgb(0xB6, 0xFF, 0x5C)];
const GAS: [Color32; 3] = [PINK, ORANGE, GOLD];
const VOXELS: [Color32; 3] = [Color32::from_rgb(0x1F, 0xA8, 0xA0), MINT, Color32::from_rgb(0xC8, 0xFF, 0x6A)];
const SPEED: [Color32; 4] = [CYAN, Color32::from_rgb(0x6F, 0x8C, 0xF0), Color32::from_rgb(0xFF, 0x2E, 0x9A), Color32::from_rgb(0xFF, 0x2E, 0x5E)];

/// Chat en partie : lignes affichées, durée d'affichage d'une ligne (s)
const CHAT_LINES: usize = 6;
const CHAT_SHOW_TIME: f32 = 12.0;
/// Mini-carte : centre et côté, dans la maquette
const MAP_CENTER: Vec2 = Vec2::new(1735.0, 871.0);
const MAP_SIZE: f32 = 206.0;

/// Nom affiché et image (`assets/textures/objets/`) d'un objet
fn item_look(kind: ItemKind) -> (&'static str, &'static str) {
    match kind {
        ItemKind::Booster => ("BOOSTER", "booster"),
        ItemKind::Oil => ("HUILE", "huile"),
        ItemKind::Rocket => ("ROQUETTE", "roquette"),
        ItemKind::Mine => ("MINE", "mine"),
        ItemKind::Shield => ("BOUCLIER", "bouclier"),
        ItemKind::Smoke => ("FUMÉE", "fumee"),
    }
}

/// Icônes des objets, dans l'ordre de `ITEM_ORDER`
#[derive(Resource)]
pub(crate) struct ItemIcons(Vec<Handle<Image>>);

pub(crate) fn load_item_icons(mut commands: Commands, assets: Res<AssetServer>) {
    let load = |kind: &ItemKind| {
        // (« au plus proche » : des carrés nets, pas de flou)
        assets.load_with_settings(format!("textures/objets/{}.png", item_look(*kind).1), |s: &mut ImageLoaderSettings| s.sampler = ImageSampler::nearest())
    };
    commands.insert_resource(ItemIcons(ITEM_ORDER.iter().map(load).collect()));
}

/// Tracé de la mini-carte, calculé une fois par circuit
pub(crate) struct MiniGeom {
    layout: Arc<TrackLayout>,
    /// Ligne centrale (mètres), et morceaux d'une même zone
    loop_line: Vec<Vec2>,
    runs: Vec<(Zone, Vec<Vec2>)>,
    /// Ligne de départ (bord intérieur, bord extérieur)
    start: (Vec2, Vec2),
    middle: Vec2,
    scale: f32,
}

impl MiniGeom {
    fn new(layout: Arc<TrackLayout>) -> Self {
        let n = 256;
        let angle = |k: usize| k as f32 / n as f32 * TAU;
        let loop_line: Vec<Vec2> = (0..n).map(|k| layout.point(angle(k), layout.mid_r)).collect();
        let mut runs: Vec<(Zone, Vec<Vec2>)> = Vec::new();
        for k in 0..n {
            let zone = layout.zone_kind(angle(k));
            if runs.last().is_none_or(|(z, _)| *z != zone) {
                runs.push((zone, vec![loop_line[k]]));
            }
            // (chaque morceau va jusqu'au premier point du suivant)
            runs.last_mut().unwrap().1.push(loop_line[(k + 1) % n]);
        }
        let (mut min, mut max) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        for p in &loop_line {
            min = min.min(*p);
            max = max.max(*p);
        }
        let size = (max - min).max(Vec2::splat(1.0));
        let start = (layout.point(layout.start_u, layout.inner_r()), layout.point(layout.start_u, layout.outer_r()));
        MiniGeom { layout, loop_line, runs, start, middle: (min + max) * 0.5, scale: MAP_SIZE / size.x.max(size.y) }
    }

    fn to_map(&self, p: Vec2) -> (f32, f32) {
        let q = (p - self.middle) * self.scale + MAP_CENTER;
        (q.x, q.y)
    }
}

/// Nom et couleurs (carte, texte) d'une zone
fn zone_look(z: Zone) -> (&'static str, Color32, Color32) {
    match z {
        Zone::Pickup => ("GREEN ZONE", Color32::from_rgb(0x1F, 0xB8, 0x6A), Color32::from_rgb(0x5C, 0xF0, 0x9A)),
        Zone::Neutral => ("NEUTRAL ZONE", Color32::from_rgb(0x8C, 0x98, 0xB0), Color32::from_rgb(0xD5, 0xDD, 0xEC)),
        Zone::Use => ("RED ZONE", PINK, Color32::from_rgb(0xFF, 0x5C, 0x8E)),
    }
}

/// Un point du monde est-il à l'écran (dans le champ de la caméra) ?
fn on_screen(cam: &Camera, cam_tf: &GlobalTransform, p: Vec3) -> bool {
    if (p - cam_tf.translation()).dot(*cam_tf.forward()) <= 0.0 {
        return false;
    }
    cam.world_to_ndc(cam_tf, p).is_some_and(|n| n.x.abs() <= 1.0 && n.y.abs() <= 1.0)
}

/// Couleur dominante d'une voiture (celle de sa place pour une voiture simple)
fn car_color(model: u8, slot: u8) -> Color32 {
    let def = car_def(model);
    let c = if def.prefix().is_some() { Color::linear_rgb(def.paint[0], def.paint[1], def.paint[2]) } else { color_for(slot) };
    let c = c.to_srgba();
    // (peintures très sombres : un peu éclaircies, pour rester lisibles en petit)
    let lift = |v: f32| (v.clamp(0.0, 1.0).powf(0.8) * 255.0) as u8;
    Color32::from_rgb(lift(c.red), lift(c.green), lift(c.blue))
}

/// Initiales des voitures qui partagent leur couleur avec une autre : une
/// lettre, ou deux si la première ne suffit pas
fn initials(cars: &[(Color32, String)]) -> Vec<String> {
    let first = |name: &str, n: usize| name.chars().filter(|c| c.is_alphanumeric()).take(n).collect::<String>();
    (0..cars.len())
        .map(|i| {
            let (color, name) = &cars[i];
            let same: Vec<&String> = cars.iter().enumerate().filter(|(j, c)| *j != i && c.0 == *color).map(|(_, c)| &c.1).collect();
            if same.is_empty() {
                return String::new();
            }
            let one = first(name, 1).to_uppercase();
            if same.iter().any(|n| first(n, 1).to_uppercase() == one) { one + &first(name, 2).chars().skip(1).collect::<String>() } else { one }
        })
        .collect()
}

/// Nom court d'un rival : « Bot Maëlo » s'écrit « Maëlo »
fn short_name(name: &str) -> &str {
    name.strip_prefix("Bot ").unwrap_or(name)
}

fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

/// Cœurs des vies restantes ; au-delà de `most`, ou sans limite, un cœur et un nombre
fn hearts(pen: &Pen, x: f32, y: f32, k: f32, step: f32, centered: bool, lives: u8, most: u8) {
    let max = active_mode().rules.lives.max(lives);
    if lives == LIVES_UNLIMITED || active_mode().rules.lives == 0 || max > most {
        let n = if lives == LIVES_UNLIMITED || active_mode().rules.lives == 0 { "∞".to_string() } else { lives.to_string() };
        let x = if centered { x - step * 0.6 } else { x };
        pen.heart(x, y, k, lives > 0);
        pen.text(x + step * 0.75, y + 11.0 * k + 1.0, &n, ink(29.0 * k + 2.0, WHITE));
        return;
    }
    let x0 = if centered { x - step * (max as f32 - 1.0) * 0.5 } else { x };
    for i in 0..max {
        pen.heart(x0 + step * i as f32, y, k, i < lives);
    }
}

/// Un rival : cercle de PV, point de sa couleur, pseudo, cœurs
fn draw_rival(pen: &mut Pen, x: f32, row: &ScoreEntry, color: Color32) {
    let y = 74.0;
    // (éliminé : estompé)
    pen.fade = if row.lives == 0 { 0.4 } else { 1.0 };
    pen.disc(x, y, 44.0, PLATE);
    pen.ring(x, y, 40.0, 7.0, NAVY);
    let share = row.hp as f32 / MAX_HP.get().max(1) as f32;
    pen.arc(x, y, 40.0, 7.0, share.min(1.0), if share > 0.5 { CYAN } else { PINK });
    pen.disc(x, 55.0, 7.6, WHITE);
    pen.disc(x, 55.0, 5.4, color);
    // le pseudo tient dans le cercle : plus petit, puis coupé
    let mut name = short_name(&row.name).to_string();
    let base = ink(15.5, WHITE).mid();
    let mut size = 15.5 * (66.0 / pen.width(&name, base).max(1.0)).min(1.0);
    if size < 11.0 {
        size = 11.0;
        while name.chars().count() > 3 && pen.width(&format!("{name}."), Ink { size, ..base }) > 68.0 {
            name.pop();
        }
        name.push('.');
    }
    pen.text(x, 80.0, &name, Ink { size, ..base });
    hearts(pen, x, 93.0, 0.36, 15.0, true, row.lives, 4);
    pen.fade = 1.0;
}

fn draw_life(pen: &Pen, health: &Health, lives: &Lives) {
    let max = MAX_HP.get().max(1);
    pen.cells((792.0, 37.0, 236.0, 26.0), 22, health.hp.max(0) as f32 / max as f32, &LIFE);
    pen.text(804.0, 57.0, &format!("{} PV", health.hp.max(0)), ink(19.0, WHITE));
    hearts(pen, 1054.0, 49.0, 0.74, 32.0, false, lives.0, 6);
}

/// Les objets du mode, toujours dans le même ordre ; l'objet choisi est
/// grossi dans un cercle, avec son nom dessous
fn draw_items(pen: &mut Pen, inv: &Inventory, unlimited: bool, icons: &[egui::TextureId]) {
    let rules = &active_mode().rules.items;
    let shown: Vec<(usize, ItemKind)> = ITEM_ORDER.iter().copied().enumerate().filter(|(_, k)| unlimited || rules.allows(*k)).collect();
    if shown.is_empty() {
        return;
    }
    let gap = |a: ItemKind, b: ItemKind| if a == inv.selected || b == inv.selected { 77.5 } else { 58.0 };
    let width: f32 = shown.windows(2).map(|w| gap(w[0].1, w[1].1)).sum();
    let mut x = 960.5 - width * 0.5;
    for (i, (index, kind)) in shown.iter().enumerate() {
        if i > 0 {
            x += gap(shown[i - 1].1, *kind);
        }
        let n = inv.count(*kind);
        let count = if unlimited { "∞".to_string() } else { n.to_string() };
        let empty = n == 0 && !unlimited;
        let id = icons[*index];
        if *kind == inv.selected {
            pen.disc(x, 136.5, 41.0, PLATE);
            pen.ring(x, 136.5, 43.0, 7.0, CYAN);
            pen.fade = if empty { 0.45 } else { 1.0 };
            pen.icon(x - 7.0, 133.0, 72.0, id);
            pen.fade = 1.0;
            pen.text(x + 19.5, 162.0, &count, ink(26.0, WHITE).mid());
            pen.text(x, 211.0, item_look(*kind).0, ink(22.0, WHITE).mid());
        } else {
            pen.fade = if empty { 0.45 } else { 1.0 };
            pen.icon(x, 114.0, 54.0, id);
            pen.fade = 1.0;
            pen.text(x, 156.0, &count, ink(18.5, WHITE).mid());
        }
    }
}

/// Éliminations, en haut à droite : la plus récente en bas
fn draw_feed(pen: &mut Pen, board: &Scoreboard) {
    for (i, (ev, age)) in board.feed.iter().enumerate() {
        // (la ligne s'efface pendant sa dernière seconde)
        pen.fade = (FEED_TIME - age).clamp(0.0, 1.0);
        let y = 67.0 + 34.0 * i as f32;
        let big = ink(22.0, WHITE).end();
        let red = ink(20.0, Color32::from_rgb(0xFF, 0x5C, 0x8E)).end();
        let (who, verb, color) = match ev.kind {
            DeathKind::Car => (short_name(&ev.killer), "élimine", WHITE),
            DeathKind::Truck => ("Camion", "élimine", GOLD),
            DeathKind::Alone => ("", "hors course", WHITE),
        };
        let mut x = 1854.0;
        if ev.kind == DeathKind::Alone {
            // « Malo  hors course »
            x -= pen.text(x, y, verb, red) + 16.0;
            pen.text(x, y, short_name(&ev.victim), big);
            continue;
        }
        x -= pen.text(x, y, short_name(&ev.victim), big) + 16.0;
        x -= pen.text(x, y, verb, red) + 16.0;
        pen.text(x, y, who, Ink { color, ..big });
    }
    pen.fade = 1.0;
}

/// Essence, voxels (réserve) et or, à gauche au-dessus du compteur
fn draw_gauges(pen: &Pen, voxels: usize) {
    let gauge = |y: f32, name: &str, color: Color32, share: f32, colors: &[Color32]| {
        pen.rect(49.0, y + 4.0, 50.0, 50.0, 7.0, NAVY);
        pen.text(104.0, y + 25.0, name, ink(18.0, color));
        pen.text(278.0, y + 28.0, &format!("{:.0} %", share * 100.0), ink(23.0, WHITE).end());
        pen.cells((104.0, y + 32.0, 174.0, 14.0), 14, share, colors);
    };
    gauge(656.0, "Gas", ORANGE, HUD_GAS.get() / 100.0, &GAS);
    // la pompe
    pen.line(&[(60.0, 672.0), (78.0, 672.0), (78.0, 698.0), (60.0, 698.0)], 3.5, ORANGE, true);
    pen.line(&[(78.0, 680.0), (83.0, 680.0), (83.0, 692.0), (84.0, 694.3), (86.0, 695.0), (88.0, 694.3), (89.0, 692.0), (89.0, 680.0), (84.0, 674.0)], 3.5, ORANGE, false);
    pen.rect(64.0, 677.0, 10.0, 6.0, 0.0, ORANGE);

    let bag = VOXEL_BAG_MAX.get();
    gauge(722.0, "Voxels", MINT, if bag == 0 { 0.0 } else { (voxels as f32 / bag as f32).min(1.0) }, &VOXELS);
    for (x, y) in [(60.0, 737.0), (76.0, 737.0), (60.0, 753.0), (76.0, 753.0)] {
        pen.rect(x, y, 12.0, 12.0, 2.0, MINT);
    }

    pen.disc(65.0, 816.0, 21.0, Color32::from_black_alpha(90));
    pen.disc(65.0, 814.0, 21.0, Color32::from_rgb(0xFF, 0xD7, 0x5E));
    pen.line(&[(56.0, 804.0), (65.0, 798.0), (74.0, 804.0), (74.0, 824.0), (65.0, 830.0), (56.0, 824.0)], 3.0, Color32::from_rgb(0x7A, 0x52, 0x00), true);
    pen.text(98.0, 809.0, "Gold", ink(15.5, GOLD));
    pen.text(98.0, 833.0, &thousands(HUD_GOLD.get()), ink(25.0, WHITE));
}

/// Compteur de vitesse : 30 barres en arc, de plus en plus longues
fn draw_speed(pen: &Pen, kmh: f32) {
    const N: usize = 30;
    let (cx, cy) = (171.8, 990.6);
    let max = HUD_SPEED_MAX.get().max(20.0);
    let at = |share: f32, r: f32| {
        let a = (191.0 - 148.0 * share).to_radians();
        (cx + r * a.cos(), cy - r * a.sin())
    };
    let lit = (kmh / max).clamp(0.0, 1.0) * N as f32;
    for k in 0..N {
        let (a, b) = ((k as f32 + 0.14) / N as f32, (k as f32 + 0.86) / N as f32);
        let long = |q: f32| 111.0 + 27.0 * q.powf(1.4);
        let color = if k as f32 + 0.5 <= lit { blend(&SPEED, k as f32 / (N - 1) as f32) } else { Color32::from_rgb(0x3A, 0x55, 0x90) };
        let bar = [at(a, 103.0), at(a, long(a)), at(b, long(b)), at(b, 103.0)];
        pen.line(&bar, 2.5, NAVY, true);
        pen.shape(&bar, color);
    }
    // un nombre tous les 40 km/h (moins souvent sur un compteur plus grand)
    let step = if max > 260.0 { 80.0 } else { 40.0 };
    let mut v = 0.0;
    while v <= max + 0.5 {
        let (x, y) = at(v / max, if v >= max - 1.0 { 82.0 } else { 88.0 });
        pen.text(x, y + 6.0, &format!("{v:.0}"), ink(17.5, WHITE).mid());
        v += step;
    }
    pen.text(cx + 6.0, cy + 26.0, &format!("{kmh:.0}"), ink(60.0, WHITE).mid().edge(3.0));
    pen.text(cx + 70.0, cy + 48.0, "KM/H", ink(19.0, WHITE).mid());
}

/// Une voiture sur la mini-carte
struct Dot {
    at: Vec2,
    color: Color32,
    letters: String,
}

fn draw_map(pen: &Pen, g: &MiniGeom, truck: Option<Vec2>, dots: &[Dot], me: Option<(Vec2, Color32)>) {
    let line = |pts: &[Vec2]| pts.iter().map(|p| g.to_map(*p)).collect::<Vec<_>>();
    let width = (g.layout.half_w * 2.0 * g.scale).clamp(7.0, 9.9);
    pen.line(&line(&g.loop_line), width + 9.0, WHITE, true);
    for (zone, pts) in &g.runs {
        pen.line(&line(pts), width, zone_look(*zone).1, false);
    }
    // ligne de départ : une barre qui dépasse de la piste
    let (a, b) = (Vec2::from(g.to_map(g.start.0)), Vec2::from(g.to_map(g.start.1)));
    let (mid, dir) = ((a + b) * 0.5, (b - a).normalize_or(Vec2::Y) * 13.0);
    pen.line(&[(mid - dir).into(), (mid + dir).into()], 7.0, WHITE, false);
    if let Some(p) = truck {
        let (x, y) = g.to_map(p);
        pen.rect(x - 13.5, y - 10.0, 27.0, 20.0, 6.5, WHITE);
        pen.rect(x - 12.0, y - 8.5, 24.0, 17.0, 5.0, Color32::from_rgb(0x3C, 0x7D, 0xFF));
        pen.letters(x, y + 5.4, "C", ink(15.5, WHITE).mid().edge(0.0));
    }
    for d in dots {
        let (x, y) = g.to_map(d.at);
        let r = if d.letters.is_empty() { 8.8 } else { 10.4 };
        pen.disc(x, y, r + 1.4, WHITE);
        pen.disc(x, y, r - 1.0, d.color);
        if !d.letters.is_empty() {
            pen.letters(x, y + 5.0, &d.letters, ink(if d.letters.chars().count() > 1 { 12.5 } else { 14.5 }, WHITE).mid().edge(0.6));
        }
    }
    if let Some((p, color)) = me {
        let (x, y) = g.to_map(p);
        pen.ring(x, y, 16.0, 2.8, CYAN);
        pen.disc(x, y, 12.2, WHITE);
        pen.disc(x, y, 9.8, color);
    }
}

/// Chat : fond noir, bordure fine, pseudo doré, message clair. Le cadre
/// grandit vers le haut. Renvoie son bord haut, dans la maquette.
fn draw_chat(ctx: &egui::Context, pen: &Pen, bottom: f32, chat: &mut Chat, opened: bool, say: impl FnOnce(&mut Chat, String)) -> Option<f32> {
    let n = chat.lines.len();
    let typing = chat.typing;
    let shown: Vec<ChatLine> = chat.lines.iter().skip(n.saturating_sub(CHAT_LINES)).filter(|(_, age)| typing || *age < CHAT_SHOW_TIME).map(|(l, _)| l.clone()).collect();
    if shown.is_empty() && !typing {
        return None;
    }
    let s = pen.s;
    let light = Color32::from_rgb(0xF4, 0xF7, 0xFB);
    let size = 23.0 * s;
    let area = egui::Area::new(egui::Id::new("game_chat")).pivot(egui::Align2::RIGHT_BOTTOM).fixed_pos(pen.p(1880.0, bottom)).constrain(false).show(ctx, |ui| {
        egui::Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(0x07, 0x09, 0x0F, 246))
            .stroke(egui::Stroke::new((1.5 * s).max(1.0), Color32::from_rgb(0x93, 0xA6, 0xC8)))
            .corner_radius(8.0 * s)
            .inner_margin(egui::Margin::symmetric((20.0 * s) as i8, (6.0 * s) as i8))
            .show(ui, |ui| {
                ui.set_width(304.0 * s);
                ui.spacing_mut().item_spacing.y = 4.0 * s;
                for l in &shown {
                    let mut job = egui::text::LayoutJob::default();
                    if l.from.is_empty() {
                        // annonce du jeu
                        job.append(&l.text, 0.0, chat_format(size * 0.87, Color32::from_rgb(0x9F, 0xE8, 0xF2)));
                    } else {
                        job.append(short_name(&l.from), 0.0, chat_format(size, GOLD));
                        job.append(&l.text, 9.0 * s, chat_format(size, light));
                    }
                    job.wrap.max_width = 304.0 * s;
                    ui.label(job);
                }
                if typing {
                    let edit = egui::TextEdit::singleline(&mut chat.draft)
                        .hint_text("Entrée : envoyer, Échap : annuler")
                        .font(chat_format(size, light).font_id)
                        .text_color(light)
                        .desired_width(f32::INFINITY)
                        .char_limit(CHAT_MAX_LEN);
                    ui.add(edit).request_focus();
                    if !opened && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        let text = std::mem::take(&mut chat.draft);
                        say(chat, text);
                        chat.typing = false;
                    } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        chat.draft.clear();
                        chat.typing = false;
                    }
                }
            });
    });
    Some(pen.to_y(area.response.rect.top()))
}

/// Ce que le joueur doit savoir tout de suite (sous les objets)
fn alert(body: &VehicleBody, health: &Health) -> Option<String> {
    if health.dead {
        let wait = (RESPAWN_DELAY.get() - health.dead_wait).max(0.0).ceil();
        Some(format!("Hors service : retour dans {wait:.0} s (Espace : tout de suite)"))
    } else if body.flipped {
        Some("Voiture retournée : Espace pour la remettre sur ses roues".into())
    } else if health.heal_blocked {
        Some("Plateau occupé !".into())
    } else {
        None
    }
}

type LocalData = (
    Entity,
    &'static GlobalTransform,
    &'static VehicleBody,
    &'static Health,
    &'static Lives,
    &'static Inventory,
    &'static RaceProgress,
    &'static CarModel,
    Option<&'static PlayerProfile>,
);

/// Voitures des autres : PNJ simulés ici, joueurs (et PNJ) en réseau
type Others<'w, 's> = (
    Query<'w, 's, (&'static GlobalTransform, &'static DrivenCar, &'static CarModel), Without<LocalCar>>,
    Query<'w, 's, (&'static GlobalTransform, &'static RemoteCar)>,
);

#[allow(clippy::too_many_arguments)]
pub(crate) fn race_hud(
    mut contexts: EguiContexts,
    (screen, settings, net): (Res<State<AppState>>, Res<Settings>, Res<Net>),
    (keys, actions): (Res<ButtonInput<KeyCode>>, Res<Actions>),
    (mut chat, board, lobby, identity): (ResMut<Chat>, Res<Scoreboard>, Res<Lobby>, Res<PlayerIdentity>),
    (icons, event): (Res<ItemIcons>, Res<TruckEvent>),
    local: Query<LocalData, With<LocalCar>>,
    (driven, remote): Others,
    carried: Query<&LooseVoxel, With<Trailing>>,
    truck: Query<&GlobalTransform, With<Truck>>,
    cam: Query<(&Camera, &GlobalTransform), (With<Camera3d>, Without<crate::world::station_lights::MirrorCamera>)>,
    mut geom: Local<Option<MiniGeom>>,
) {
    let state = *screen.get();
    if !matches!(state, AppState::Playing | AppState::GameOver) {
        chat.typing = false;
        return;
    }
    let ids: Vec<egui::TextureId> = icons.0.iter().map(|h| contexts.add_image(h.clone())).collect();
    let Some(ctx) = contexts.try_ctx_mut().cloned() else { return };
    let ctx = &ctx;
    if !hud_fonts_ready(ctx) {
        return;
    }
    let mut pen = Pen::new(ctx);
    let on = HUD_ON.get();

    // ── Les voitures : couleur, place, initiales ──
    let Ok((me, my_tf, body, health, lives, inv, race, model, profile)) = local.get_single() else { return };
    let my_index = net.my_index.unwrap_or(0);
    let my_color = car_color(model.0, my_index);
    let mut cars: Vec<(u8, Color32, Vec3)> = driven.iter().filter(|(_, d, _)| !d.out).map(|(t, d, m)| (d.slot, car_color(m.0, d.slot), t.translation())).collect();
    cars.extend(remote.iter().map(|(t, r)| (r.index, car_color(r.model, r.index), t.translation())));
    cars.sort_by_key(|c| c.0);

    if on && state == AppState::Playing {
        // ── En haut à gauche : les rivaux ──
        pen.at(0.0, 0.0);
        for (i, row) in board.rows.values().filter(|r| r.key != my_index).enumerate() {
            let color = cars.iter().find(|c| c.0 == row.key).map_or(Color32::GRAY, |c| c.1);
            draw_rival(&mut pen, 84.0 + 94.0 * i as f32, row, color);
        }
        // ── En haut au milieu : notre vie, les objets ──
        pen.at(0.5, 0.0);
        draw_life(&pen, health, lives);
        let unlimited = profile.map(|p| p.powers()).unwrap_or_default().items_unlimited;
        draw_items(&mut pen, inv, unlimited, &ids);
        if let Some(text) = alert(body, health) {
            pen.text(960.0, 268.0, &text, ink(26.0, GOLD).mid());
        }
        // ── À gauche en bas : essence, voxels, or, vitesse ──
        pen.at(0.0, 1.0);
        draw_gauges(&pen, carried.iter().filter(|lv| lv.owner == me).count());
        draw_speed(&pen, body.speed.abs() * 3.6);
    }
    if on {
        // ── En haut à droite : les éliminations ──
        pen.at(1.0, 0.0);
        draw_feed(&mut pen, &board);
    }

    // ── En bas à droite : carte, tour, zone, chat, camion ──
    pen.at(1.0, 1.0);
    if on && settings.show_minimap {
        let lay = layout();
        if geom.as_ref().is_none_or(|g| !Arc::ptr_eq(&g.layout, &lay)) {
            *geom = Some(MiniGeom::new(lay));
        }
        let name = |key: u8| board.rows.get(&key).map_or(String::new(), |r| short_name(&r.name).to_string());
        // (nous comptons aussi : un rival de notre couleur a son initiale)
        let mut known: Vec<(Color32, String)> = cars.iter().map(|c| (c.1, name(c.0))).collect();
        known.push((my_color, name(my_index)));
        let letters = initials(&known);
        // les autres voitures : seulement celles qu'on voit à l'écran
        let dots: Vec<Dot> = cam.get_single().map_or(Vec::new(), |(camera, cam_tf)| {
            cars.iter()
                .zip(letters)
                .filter(|(c, _)| on_screen(camera, cam_tf, c.2 + Vec3::Y * 0.6))
                .map(|(c, letters)| Dot { at: c.2.xz(), color: c.1, letters })
                .collect()
        });
        draw_map(&pen, geom.as_ref().unwrap(), truck.get_single().ok().map(|t| t.translation().xz()), &dots, Some((my_tf.translation().xz(), my_color)));
    }
    if on && state == AppState::Playing {
        let rules = &active_mode().rules;
        let laps = if rules.win == WinRule::Laps { format!("{}/{}", (race.laps + 1).min(rules.laps.max(1)), rules.laps) } else { (race.laps + 1).to_string() };
        let w = pen.text(1863.0, 990.0, &laps, ink(29.0, WHITE).end());
        pen.text(1863.0 - w - 14.0, 987.0, "Tour", ink(18.0, WHITE).end());
        let (zone, _, color) = zone_look(race.zone);
        pen.text(1735.0, 1042.0, zone, Ink { spacing: 1.0, ..ink(34.0, color).mid().edge(3.5) });
    }
    let bottom = if settings.show_minimap { 734.0 } else { 930.0 };
    let mut top = bottom - 94.0;
    if settings.show_chat {
        // Entrée ouvre le chat (cette même touche n'envoie rien)
        let opened = !chat.typing && keys.just_pressed(KeyCode::Enter) && state == AppState::Playing;
        if opened {
            chat.typing = true;
        }
        let authority = matches!(lobby.role, LobbyRole::None | LobbyRole::Host);
        if let Some(y) = draw_chat(ctx, &pen, bottom, &mut chat, opened, |chat, text| chat.say(authority, &identity.pseudo, &text)) {
            top = top.min(y);
        }
    } else {
        chat.typing = false;
    }
    if let Some(kind) = event.active.filter(|_| on && state == AppState::Playing) {
        let text = format!("Camion : {}, {:.0} s", kind.label().to_lowercase(), event.time_left.max(0.0).ceil());
        pen.text(1735.0, top - 34.0, &text, ink(22.0, GOLD).mid());
    }

    // ── Tableau des scores (tant que Tab est enfoncé) ──
    if actions.held(Action::Scores) && !chat.typing {
        scoreboard_window(ctx, &board);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initiales_seulement_pour_les_doublons() {
        let (a, b) = (Color32::RED, Color32::BLUE);
        let cars = |l: &[(Color32, &str)]| l.iter().map(|(c, n)| (*c, n.to_string())).collect::<Vec<_>>();
        assert_eq!(initials(&cars(&[(a, "Malo"), (b, "Gwenn")])), ["", ""]);
        assert_eq!(initials(&cars(&[(a, "Malo"), (a, "Gwenn"), (b, "Erwan")])), ["M", "G", ""]);
        assert_eq!(initials(&cars(&[(a, "Malo"), (a, "Morvan"), (a, "Gwenn")])), ["Ma", "Mo", "G"]);
    }

    #[test]
    fn milliers_separes() {
        assert_eq!(thousands(1250), "1 250");
        assert_eq!(thousands(64), "64");
        assert_eq!(thousands(1000000), "1 000 000");
    }
}
