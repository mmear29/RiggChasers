//! L'écran de la station : la récompense d'un palier (trois cartes), puis
//! l'arbre de compétences, et la liste de ses modificateurs. Un écran par
//! joueur d'ici, dans sa part d'écran.
//!
//! Dessiné avec le crayon du HUD, sur une maquette de 1920 x 1080 (480 x 1067
//! sur un téléphone debout). Tout ce qu'on peut choisir est une `Spot` : la
//! souris, le doigt, les touches et la manette s'en servent de la même façon.
//! L'arbre a trois aspects (`SHOP_TREE_LOOK`) : des colonnes, une étoile, ou
//! une branche à la fois.

use super::perks::*;
use super::*;
use crate::ui::pen::*;
use crate::ui::race_hud::{item_index, ItemIcons, CYAN, GOLD, MINT, PINK};
use bevy_egui::egui::{self, vec2, Color32, Stroke};
use bevy_egui::EguiContexts;

/// Ce que le joueur regarde
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Focus {
    /// Une des trois récompenses du palier
    Offer(u8),
    /// Un modificateur de l'arbre
    Node(u8),
    /// Une branche (aspect « une branche à la fois »)
    Branch(u8),
    Leave,
}

impl Default for Focus {
    fn default() -> Self {
        Focus::Node(0)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Look {
    Columns,
    Star,
    One,
    /// Téléphone debout
    Tall,
}

fn look() -> Look {
    match SHOP_TREE_LOOK.get() {
        _ if touch_portrait() => Look::Tall,
        // (téléphone couché : trop petite, les colonnes)
        2 if !touch_on() => Look::Star,
        3 => Look::One,
        _ => Look::Columns,
    }
}

/// Un endroit qu'on peut choisir : son milieu et ses demi-côtés
#[derive(Clone, Copy, Debug)]
struct Spot {
    focus: Focus,
    at: Vec2,
    half: Vec2,
}

const VIOLET: Color32 = Color32::from_rgb(0xB5, 0x7B, 0xFF);
const PALE: Color32 = Color32::from_rgb(0xC4, 0xD2, 0xEA);
const PANEL: Color32 = Color32::from_rgb(0x0A, 0x12, 0x26);
const TILE: Color32 = Color32::from_rgb(0x18, 0x28, 0x4C);
const DIM: Color32 = Color32::from_rgb(0x2D, 0x43, 0x73);

/// Couleur d'une force : pâle, cyan, violet, or
fn force_ink(force: u8) -> Color32 {
    [PALE, CYAN, VIOLET, GOLD][force.clamp(1, 4) as usize - 1]
}

fn boxed(focus: Focus, (x, y, w, h): (f32, f32, f32, f32)) -> Spot {
    Spot { focus, at: Vec2::new(x + w * 0.5, y + h * 0.5), half: Vec2::new(w, h) * 0.5 }
}

/// Place d'un modificateur dans l'arbre
fn node_spot(look: Look, k: usize) -> Spot {
    let (b, d) = (k / DEPTH, k % DEPTH);
    // (les deux de force 2 sont côte à côte)
    let side = [0.0, -1.0, 1.0, 0.0, 0.0][d];
    let row = force(k) as usize - 1;
    let r = [27.0, 26.0, 31.0, 37.0][row];
    let round = |at: Vec2| Spot { focus: Focus::Node(k as u8), at, half: Vec2::splat(r) };
    match look {
        Look::Columns => round(Vec2::new(156.0 + 132.0 * b as f32 + side * 31.0, [345.0, 475.0, 610.0, 760.0][row])),
        Look::Star => {
            let turn = b as f32 / BRANCHES.len() as f32 * TAU + side * 0.15;
            let far = [118.0, 181.0, 242.0, 316.0][row];
            round(Vec2::new(750.0 + 1.78 * far * turn.sin(), 503.0 - far * turn.cos()))
        }
        Look::One => {
            let (x, y) = ([675.0, 440.0, 940.0, 675.0, 675.0][d], [178.0, 340.0, 340.0, 502.0, 664.0][d]);
            boxed(Focus::Node(k as u8), (x, y, 470.0, 140.0))
        }
        Look::Tall => boxed(Focus::Node(k as u8), (14.0, 262.0 + 118.0 * d as f32, 452.0, 110.0)),
    }
}

fn branch_spot(look: Look, b: usize) -> Spot {
    let focus = Focus::Branch(b as u8);
    match look {
        Look::Tall => boxed(focus, (14.0 + 91.0 * (b % 5) as f32, 128.0 + 64.0 * (b / 5) as f32, 86.0, 58.0)),
        _ => boxed(focus, (90.0, 172.0 + 68.0 * b as f32, 310.0, 62.0)),
    }
}

fn leave_spot(look: Look) -> Spot {
    match look {
        Look::Tall => boxed(Focus::Leave, (14.0, 994.0, 452.0, 58.0)),
        _ => boxed(Focus::Leave, (1570.0, 64.0, 260.0, 60.0)),
    }
}

fn offer_spot(look: Look, k: usize) -> Spot {
    match look {
        Look::Tall => boxed(Focus::Offer(k as u8), (14.0, 236.0 + 206.0 * k as f32, 452.0, 196.0)),
        _ => boxed(Focus::Offer(k as u8), (125.0 + 430.0 * k as f32, 300.0, 390.0, 560.0)),
    }
}

/// Tout ce qu'on peut choisir en ce moment
fn spots(p: &Perks, look: Look) -> Vec<Spot> {
    let mut all = vec![leave_spot(look)];
    if p.pending() > 0 {
        all.extend((0..p.offer.len()).map(|k| offer_spot(look, k)));
        return all;
    }
    if matches!(look, Look::One | Look::Tall) {
        all.extend((0..BRANCHES.len()).map(|b| branch_spot(look, b)));
        all.extend((0..DEPTH).map(|d| node_spot(look, p.shown as usize * DEPTH + d)));
    } else {
        all.extend((0..PERKS.len()).map(|k| node_spot(look, k)));
    }
    all
}

impl Perks {
    fn look_at(&mut self, focus: Focus) {
        self.focus = focus;
        match focus {
            Focus::Node(k) => self.shown = k / DEPTH as u8,
            Focus::Branch(b) => self.shown = b,
            _ => {}
        }
    }

    /// Où regarder en ouvrant, ou après un choix
    fn look_ahead(&mut self) {
        let next = if self.pending() > 0 {
            Focus::Offer(1.min(self.offer.len().saturating_sub(1)) as u8)
        } else {
            let here = self.shown as usize * DEPTH;
            let near = (here..here + DEPTH).chain(0..PERKS.len()).find(|k| self.can_buy(*k));
            Focus::Node(near.or((0..PERKS.len()).find(|k| reachable(self.taken, *k))).unwrap_or(0) as u8)
        };
        self.look_at(next);
    }

    /// Le joueur valide ce qu'il regarde
    fn choose(&mut self) {
        match self.focus {
            Focus::Offer(k) => {
                if self.claim(k as usize) {
                    self.stock();
                    self.look_ahead();
                }
            }
            Focus::Node(k) => {
                self.buy(k as usize);
            }
            Focus::Branch(b) => self.look_at(Focus::Node(b * DEPTH as u8)),
            Focus::Leave => self.leave(),
        }
    }

    fn leave(&mut self) {
        (self.open, self.left) = (false, true);
    }
}

/// Le plus proche dans cette direction (x vers la droite, y vers le haut),
/// comme dans les menus
fn step(all: &[Spot], from: Focus, dir: IVec2) -> Option<Focus> {
    let at = all.iter().find(|s| s.focus == from)?.at;
    let want = Vec2::new(dir.x as f32, -dir.y as f32);
    all.iter()
        .filter(|s| s.focus != from)
        .filter_map(|s| {
            let d = s.at - at;
            let along = d.dot(want);
            (along > 4.0).then(|| (s.focus, along + (d - want * along).length() * 2.2))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|b| b.0)
}

/// Ouvre l'écran d'un joueur garé, et lit ses touches ou sa manette
pub(super) fn shop_keys(
    keys: Res<ButtonInput<KeyCode>>,
    (usual, play, controls, chat): (Res<Actions>, Res<LocalPlay>, Res<Controls>, Res<Chat>),
    victory: Res<Victory>,
    mut cars: Query<(&Seat, &mut Perks)>,
) {
    let look = look();
    for (seat, mut p) in &mut cars {
        if victory.running() {
            p.open = false;
            continue;
        }
        if p.parked && !p.open && !p.left {
            p.open = true;
            p.stock();
            p.look_ahead();
            continue; // (la touche qui a servi à se garer ne choisit rien)
        }
        if !p.open || chat.typing {
            continue;
        }
        let a = play.actions(&usual, seat.0);
        let keyboard = match play.seats.get(seat.0 as usize) {
            Some(s) => s.device == Some(LocalDevice::Keyboard),
            None => controls.device == InputDevice::KeyboardMouse,
        };
        let hit = |list: &[KeyCode]| keyboard && list.iter().any(|k| keys.just_pressed(*k));
        let mut dir = a.pad_nav;
        if keyboard {
            let on = |action: Action, key: KeyCode| (a.just(action) || keys.just_pressed(key)) as i32;
            dir.x += on(Action::SteerRight, KeyCode::ArrowRight) - on(Action::SteerLeft, KeyCode::ArrowLeft);
            dir.y += on(Action::Accelerate, KeyCode::ArrowUp) - on(Action::Brake, KeyCode::ArrowDown);
        }
        // (le palier a pu passer, ou sa récompense être prise, entre-temps)
        let all = spots(&p, look);
        if !all.iter().any(|s| s.focus == p.focus) {
            p.look_ahead();
        }
        if dir != IVec2::ZERO {
            if let Some(next) = step(&all, p.focus, dir) {
                p.look_at(next);
            }
        }
        if a.pad_back || hit(&[KeyCode::Escape, KeyCode::Backspace]) {
            p.leave();
        } else if a.pad_confirm || hit(&[KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]) {
            p.choose();
        }
    }
}

// ───────────────────────── Dessin ─────────────────────────

/// Texte à la ligne dans une largeur ; rend le bas du texte
fn wrapped(pen: &Pen, (x, y, w): (f32, f32, f32), text: &str, ink: Ink) -> f32 {
    let (mut line, mut y) = (String::new(), y);
    for word in text.split(' ') {
        let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if !line.is_empty() && pen.letters_width(&longer, ink) > w {
            pen.letters(x, y, &line, ink);
            y += ink.size * 1.18;
            line = word.to_string();
        } else {
            line = longer;
        }
    }
    pen.letters(x, y, &line, ink);
    y
}

fn frame(pen: &Pen, s: &Spot, round: f32, width: f32, color: Color32) {
    let rect = egui::Rect::from_min_max(pen.p(s.at.x - s.half.x, s.at.y - s.half.y), pen.p(s.at.x + s.half.x, s.at.y + s.half.y));
    pen.painter.rect_stroke(rect, round * pen.s, Stroke::new(width * pen.s, color), egui::StrokeKind::Middle);
}

fn fill(pen: &Pen, s: &Spot, round: f32, color: Color32) {
    pen.rect(s.at.x - s.half.x, s.at.y - s.half.y, s.half.x * 2.0, s.half.y * 2.0, round, color);
}

/// Image d'une branche : celle de l'objet, ou un petit dessin
fn emblem(pen: &Pen, x: f32, y: f32, size: f32, b: Branch, icons: &[egui::TextureId]) {
    let k = size / 40.0;
    match b {
        Branch::Item(kind) => pen.icon(x, y, size, icons[item_index(kind)]),
        // un camion, vu de côté
        Branch::Truck => {
            pen.rect(x - 18.0 * k, y - 4.0 * k, 24.0 * k, 12.0 * k, 2.0 * k, MINT);
            pen.rect(x + 7.0 * k, y - 11.0 * k, 11.0 * k, 19.0 * k, 3.0 * k, PINK);
            pen.rect(x + 11.0 * k, y - 8.0 * k, 6.0 * k, 6.0 * k, 1.0 * k, Color32::from_rgb(0xBF, 0xEE, 0xFF));
            for wheel in [-11.0, 12.0] {
                pen.disc(x + wheel * k, y + 10.0 * k, 5.0 * k, NAVY);
                pen.disc(x + wheel * k, y + 10.0 * k, 2.4 * k, PALE);
            }
        }
        // trois voxels et une pièce
        Branch::Loot => {
            for (dx, dy) in [(-15.0, 2.0), (-2.0, 2.0), (-8.5, -11.0)] {
                pen.rect(x + dx * k, y + dy * k, 11.5 * k, 11.5 * k, 2.0 * k, MINT);
            }
            coin(pen, x + 11.0 * k, y - 4.0 * k, 8.5 * k);
        }
        Branch::Body => pen.heart(x, y, k * 0.85, true),
    }
}

fn coin(pen: &Pen, x: f32, y: f32, r: f32) {
    pen.disc(x, y + r * 0.1, r, Color32::from_rgb(0x9A, 0x6A, 0x08));
    pen.disc(x, y, r, Color32::from_rgb(0xFF, 0xD7, 0x5E));
    pen.ring(x, y, r * 0.62, r * 0.14, Color32::from_rgb(0xB9, 0x82, 0x10));
}

/// Losanges de la force
fn gems(pen: &Pen, x: f32, y: f32, r: f32, force: u8) {
    let first = x - (force as f32 - 1.0) * r * 1.35;
    for k in 0..force {
        let cx = first + k as f32 * r * 2.7;
        let gem = |r: f32| [(cx, y - r), (cx + r, y), (cx, y + r), (cx - r, y)];
        pen.shape(&gem(r + 2.0), NAVY);
        pen.shape(&gem(r), force_ink(force));
    }
}

/// Ce qu'il donne, en deux ou trois signes
pub(crate) fn tag(perk: usize) -> String {
    let (stat, v) = PERKS[perk].first();
    match stat {
        Stat::RocketLuck | Stat::BoostLuck => format!("x{:.0}", v + 1.0),
        Stat::RocketCount | Stat::MineCount | Stat::OilCount | Stat::SmokeCount | Stat::BoostCount | Stat::FlailCount | Stat::BagSize => format!("+{v:.0}"),
        Stat::ShieldHeal | Stat::StationHeal => format!("+{v:.0} PV"),
        Stat::SmokeCover => format!("+{v:.0} s"),
        Stat::Bounty | Stat::Tip => format!("+{v:.0}"),
        Stat::Unseen | Stat::SellAnywhere => "∞".into(),
        Stat::ExtraLife => "+1 vie".into(),
        Stat::Armour | Stat::Guard => format!("-{:.0}%", v * 100.0),
        _ => format!("+{:.0}%", v * 100.0),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Taken,
    /// À portée, et assez d'or
    Buy,
    /// À portée, mais trop cher
    Poor,
    Locked,
}

fn state(p: &Perks, k: usize) -> Step {
    if has(p.taken, k) {
        Step::Taken
    } else if p.can_buy(k) {
        Step::Buy
    } else if reachable(p.taken, k) {
        Step::Poor
    } else {
        Step::Locked
    }
}

struct Art<'a> {
    icons: &'a [egui::TextureId],
    /// Horloge des battements
    time: f32,
}

impl Art<'_> {
    fn beat(&self) -> f32 {
        0.5 + 0.5 * (self.time * 5.0).sin()
    }

    /// Un rond de l'arbre
    fn node(&self, pen: &Pen, p: &Perks, s: &Spot, k: usize) {
        let (color, r, st) = (force_ink(force(k)), s.half.x, state(p, k));
        let seen = p.focus == s.focus;
        if seen {
            pen.disc(s.at.x, s.at.y, r + 11.0, Color32::from_white_alpha(46));
            pen.ring(s.at.x, s.at.y, r + 9.0, 4.0, WHITE);
        }
        let (body, rim) = match st {
            Step::Taken => (color.gamma_multiply(0.55), color),
            Step::Buy => (TILE, blend(&[color, WHITE], self.beat() * 0.6)),
            Step::Poor => (TILE, color.gamma_multiply(0.65)),
            Step::Locked => (Color32::from_rgb(0x12, 0x1C, 0x34), DIM),
        };
        // (plein : les traits s'arrêtent au bord)
        pen.disc(s.at.x, s.at.y, r, TILE);
        pen.disc(s.at.x, s.at.y, r, body);
        let mut faint = pen.lens((0.0, 0.0), (0.0, 0.0), 1.0);
        faint.fade = if st == Step::Locked { 0.35 } else { 1.0 };
        emblem(&faint, s.at.x, s.at.y - 3.0, r * 1.15, branch(k), self.icons);
        pen.ring(s.at.x, s.at.y, r, if st == Step::Taken { 5.0 } else { 3.5 }, rim);
        if st == Step::Taken {
            tick(pen, s.at.x + r * 0.72, s.at.y - r * 0.72, 10.0);
        }
        faint.text(s.at.x, s.at.y + r + 13.0, &tag(k), ink(17.0, if st == Step::Locked { PALE } else { WHITE }).mid());
    }

    /// Une grande case : image, nom, effet, prix
    fn tile(&self, pen: &Pen, p: &Perks, s: &Spot, k: usize) {
        let (color, st, perk) = (force_ink(force(k)), state(p, k), &PERKS[k]);
        let seen = p.focus == s.focus;
        let (x, y) = (s.at.x - s.half.x, s.at.y - s.half.y);
        let h = s.half.y * 2.0;
        fill(pen, s, 14.0, if st == Step::Taken { color.gamma_multiply(0.30) } else { TILE });
        let rim = match st {
            Step::Taken => color,
            Step::Buy => blend(&[color, WHITE], self.beat() * 0.6),
            Step::Poor => color.gamma_multiply(0.6),
            Step::Locked => DIM,
        };
        let mut faint = pen.lens((0.0, 0.0), (0.0, 0.0), 1.0);
        faint.fade = if st == Step::Locked { 0.45 } else { 1.0 };
        let small = h < 120.0;
        let (big, text) = if small { (20.0, 17.0) } else { (25.0, 21.0) };
        emblem(&faint, x + h * 0.36, s.at.y - h * 0.10, h * 0.42, branch(k), self.icons);
        gems(&faint, x + h * 0.36, y + h * 0.80, 5.0, force(k));
        faint.text(x + h * 0.72, y + big * 1.4, perk.name, ink(big, color));
        wrapped(&faint, (x + h * 0.72, y + big * 1.4 + text * 1.25, s.half.x * 2.0 - h * 0.72 - 14.0), &perk.text(), ink(text, WHITE).edge(0.0));
        let right = s.at.x + s.half.x - 14.0;
        match st {
            Step::Taken => tick(pen, right - 8.0, y + 20.0, 12.0),
            Step::Locked => lock(pen, right - 8.0, y + 20.0),
            _ => {
                let w = pen.text(right, y + big * 1.4, &price(k).to_string(), ink(big * 0.95, if st == Step::Buy { GOLD } else { PINK }).end());
                coin(pen, right - w - 14.0, y + big * 1.05, 9.0);
            }
        }
        frame(pen, s, 14.0, if seen { 6.0 } else { 3.0 }, if seen { WHITE } else { rim });
    }

    /// Une récompense de palier
    fn card(&self, pen: &Pen, p: &Perks, s: &Spot, k: usize, look: Look) {
        let (color, perk, seen) = (force_ink(force(k)), &PERKS[k], p.focus == s.focus);
        let (x, y) = (s.at.x - s.half.x, s.at.y - s.half.y);
        let (w, h) = (s.half.x * 2.0, s.half.y * 2.0);
        if seen {
            let glow = Spot { half: s.half + 12.0, ..*s };
            fill(pen, &glow, 30.0, color.gamma_multiply(0.25 + 0.15 * self.beat()));
        }
        fill(pen, s, 20.0, TILE);
        if look == Look::Tall {
            pen.rect(x, y, 128.0, h, 20.0, color.gamma_multiply(0.22));
            emblem(pen, x + 64.0, y + h * 0.42, 74.0, branch(k), self.icons);
            gems(pen, x + 64.0, y + h * 0.80, 7.0, force(k));
            pen.text(x + 144.0, y + 40.0, perk.name, ink(26.0, color));
            pen.letters(x + 144.0, y + 64.0, &branch(k).name().to_uppercase(), ink(16.0, PALE).edge(0.0));
            wrapped(pen, (x + 144.0, y + 94.0, w - 160.0), &perk.text(), ink(20.0, WHITE).edge(0.0));
        } else {
            pen.shade((x + 3.0, y + 20.0, w - 6.0, 230.0), &[(0.0, color.gamma_multiply(0.32)), (1.0, Color32::TRANSPARENT)]);
            pen.disc(s.at.x, y + 130.0, 84.0, NAVY);
            pen.ring(s.at.x, y + 130.0, 84.0, 6.0, color);
            emblem(pen, s.at.x, y + 130.0, 100.0, branch(k), self.icons);
            gems(pen, s.at.x, y + 246.0, 9.0, force(k));
            pen.letters(s.at.x, y + 292.0, &branch(k).name().to_uppercase(), ink(21.0, PALE).mid().edge(0.0));
            let base = ink(36.0, color).mid();
            let size = 36.0 * ((w - 30.0) / pen.width(perk.name, base).max(1.0)).min(1.0);
            pen.text(s.at.x, y + 340.0, perk.name, Ink { size, ..base });
            wrapped(pen, (s.at.x, y + 386.0, w - 50.0), &perk.text(), ink(25.0, WHITE).mid().edge(0.0));
            if seen {
                pen.rect(x + 60.0, y + h - 68.0, w - 120.0, 48.0, 24.0, color);
                pen.text(s.at.x, y + h - 35.0, "CHOISIR", ink(25.0, NAVY).mid().edge(0.0));
            }
        }
        frame(pen, s, 20.0, if seen { 7.0 } else { 3.0 }, if seen { WHITE } else { color.gamma_multiply(0.7) });
    }
}

fn tick(pen: &Pen, x: f32, y: f32, r: f32) {
    pen.disc(x, y, r, Color32::from_rgb(0x12, 0x9A, 0x4E));
    pen.line(&[(x - r * 0.5, y), (x - r * 0.1, y + r * 0.42), (x + r * 0.55, y - r * 0.4)], r * 0.28, WHITE, false);
}

fn lock(pen: &Pen, x: f32, y: f32) {
    pen.arc(x, y - 4.0, 6.0, 3.0, 1.0, DIM);
    pen.rect(x - 9.0, y - 3.0, 18.0, 14.0, 3.0, DIM);
}

/// Traits qui relient les modificateurs, colorés quand le chemin est ouvert
fn links(pen: &Pen, p: &Perks, look: Look, list: impl Iterator<Item = usize>) {
    for k in list {
        let to = node_spot(look, k);
        for n in needs(k) {
            let from = node_spot(look, n);
            let (open, both) = (has(p.taken, n), has(p.taken, n) && has(p.taken, k));
            let color = if both { force_ink(force(k)) } else if open { PALE.gamma_multiply(0.75) } else { DIM };
            // (grandes cases : de bord à bord)
            let gap = if look == Look::One { from.half.y } else { 0.0 };
            pen.line(&[(from.at.x, from.at.y + gap), (to.at.x, to.at.y - gap)], if both { 7.0 } else { 4.0 }, color, false);
        }
    }
}

/// L'écran de chaque joueur garé
pub(super) fn draw_shop(
    mut contexts: EguiContexts,
    (screen, play, views, time): (Res<State<AppState>>, Res<LocalPlay>, Res<Views>, Res<Time<Real>>),
    controls: Res<Controls>,
    mut cars: Query<(Entity, &Seat, &DrivenCar, &mut Perks)>,
    mut icons: Local<Option<ItemIcons>>,
) {
    if *screen.get() != AppState::Playing || !shop_on() {
        return;
    }
    let Some(ctx) = contexts.try_ctx_mut().cloned() else { return };
    if !hud_fonts_ready(&ctx) {
        return;
    }
    let ids = icons.get_or_insert_with(|| ItemIcons::new(&ctx)).ids();
    let art = Art { icons: &ids, time: time.elapsed_secs() % 1000.0 };
    let look = look();
    let split = play.views();
    for n in 0..split {
        let Watch::Car(e, _) = views.0[n] else { continue };
        let Ok((_, seat, car, mut p)) = cars.get_mut(e) else { continue };
        if !p.open {
            continue;
        }
        let part = view_rect(split, n);
        let area = ctx.screen_rect();
        let (w, h) = (area.width() * part.width(), area.height() * part.height());
        let corner = Vec2::new(area.min.x + area.width() * part.min.x, area.min.y + area.height() * part.min.y);
        let size = if look == Look::Tall { Vec2::new(480.0, 1067.0) } else { Vec2::new(1920.0, 1080.0) };
        let s = (w / size.x).min(h / size.y);
        let mut pen = Pen::canvas(&ctx, corner + (Vec2::new(w, h) - size * s) * 0.5, s);
        let clip = egui::Rect::from_min_size(egui::pos2(corner.x, corner.y), vec2(w, h));
        pen.painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::new(("boutique", n)))).with_clip_rect(clip);
        pen.painter.rect_filled(clip, 0.0, Color32::from_black_alpha(130));

        // Souris et doigt (à plusieurs sur l'écran : seulement qui joue au clavier)
        let mouse = play.seats.get(seat.0 as usize).is_none_or(|s| s.device == Some(LocalDevice::Keyboard)) && controls.device == InputDevice::KeyboardMouse || touch_on();
        if mouse {
            let (at, moved, click) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.delta() != egui::Vec2::ZERO, i.pointer.primary_clicked()));
            if let Some(q) = at.filter(|_| moved || click).map(|q| Vec2::new((q.x - pen.p(0.0, 0.0).x) / s, (q.y - pen.p(0.0, 0.0).y) / s)) {
                let under = spots(&p, look).into_iter().find(|s| (q - s.at).abs().cmple(s.half + 4.0).all());
                if let Some(spot) = under {
                    let already = p.focus == spot.focus;
                    // (une branche ne s'ouvre qu'au clic)
                    if !matches!(spot.focus, Focus::Branch(_)) || click {
                        p.look_at(spot.focus);
                    }
                    // (au doigt : on touche pour lire, on retouche pour prendre)
                    let direct = !touch_on() || already || matches!(spot.focus, Focus::Leave);
                    if click && direct && !matches!(spot.focus, Focus::Branch(_)) {
                        p.choose();
                    }
                }
            }
            if !p.open {
                continue;
            }
        }
        draw_page(&pen, &p, car.slot, look, &art, mouse && !touch_on());
    }
}

fn draw_page(pen: &Pen, p: &Perks, slot: u8, look: Look, art: &Art, keyboard: bool) {
    let tall = look == Look::Tall;
    let all = spots(p, look);
    let page = if tall { boxed(Focus::Leave, (4.0, 4.0, 472.0, 1059.0)) } else { boxed(Focus::Leave, (60.0, 36.0, 1800.0, 1008.0)) };
    fill(pen, &page, 26.0, PANEL);
    frame(pen, &page, 26.0, 4.0, CYAN.gamma_multiply(0.7));

    // ── En haut : titre, paliers, or ──
    let (tier, next) = (p.tier(), tier_gold(p.tier() + 1));
    let left = format!("encore {:.0} or avant le palier {}", (next - p.earned).max(0.0).ceil(), tier + 1);
    if tall {
        pen.text(20.0, 44.0, "STATION", ink(32.0, GOLD));
        let w = pen.text(458.0, 44.0, &format!("{:.0}", p.gold.floor()), ink(30.0, WHITE).end());
        coin(pen, 458.0 - w - 20.0, 34.0, 13.0);
        pen.cells((18.0, 66.0, 444.0, 18.0), 24, p.progress(), &[MINT, CYAN, VIOLET]);
        pen.text(20.0, 108.0, &format!("Palier {tier}"), ink(18.0, MINT));
        pen.letters(460.0, 106.0, &left, ink(17.0, PALE).end().edge(0.0));
    } else {
        pen.text(96.0, 113.0, "STATION", ink(56.0, GOLD));
        pen.text(440.0, 82.0, &format!("Palier {tier}"), ink(27.0, MINT));
        pen.letters(1100.0, 80.0, &left, ink(22.0, PALE).end().edge(0.0));
        pen.cells((440.0, 94.0, 660.0, 26.0), 33, p.progress(), &[MINT, CYAN, VIOLET]);
        coin(pen, 1190.0, 96.0, 25.0);
        pen.text(1228.0, 111.0, &format!("{:.0}", p.gold.floor()), ink(44.0, WHITE));
        pen.rect(90.0, 142.0, 1740.0, 3.0, 1.0, DIM);
    }
    let leave = leave_spot(look);
    let seen = p.focus == Focus::Leave;
    fill(pen, &leave, 16.0, if seen { PINK } else { TILE });
    frame(pen, &leave, 16.0, if seen { 5.0 } else { 3.0 }, if seen { WHITE } else { PINK });
    pen.text(leave.at.x, leave.at.y + 10.0, "REPARTIR", ink(27.0, WHITE).mid());

    // ── La récompense d'un palier, ou l'arbre ──
    if p.pending() > 0 {
        let more = p.pending() - 1;
        let title = format!("PALIER {} !", p.claimed + 1);
        let sub = if more > 0 { format!("Choisis une récompense (encore {more} après celle-ci)") } else { "Choisis une récompense".into() };
        if tall {
            pen.text(240.0, 172.0, &title, ink(42.0, GOLD).mid());
            pen.letters(240.0, 206.0, &sub, ink(21.0, WHITE).mid().edge(0.0));
        } else {
            pen.text(750.0, 222.0, &title, ink(60.0, GOLD).mid());
            pen.letters(750.0, 264.0, &sub, ink(27.0, WHITE).mid().edge(0.0));
        }
        for (k, perk) in p.offer.iter().enumerate() {
            art.card(pen, p, &offer_spot(look, k), *perk as usize, look);
        }
    } else {
        draw_tree(pen, p, look, art, &all);
    }

    // ── Ses modificateurs ──
    let mine: Vec<usize> = (0..PERKS.len()).filter(|k| has(p.taken, *k)).collect();
    if tall {
        // (au téléphone, seulement leurs images)
        let step = (440.0 / mine.len().max(1) as f32).min(38.0);
        let y = 912.0;
        pen.letters(20.0, y - 20.0, &format!("MES MODIFICATEURS ({})", mine.len()), ink(17.0, MINT).edge(0.0));
        for (i, k) in mine.iter().enumerate() {
            let x = 36.0 + step * i as f32;
            pen.disc(x, y + 14.0, 17.0, force_ink(force(*k)).gamma_multiply(0.45));
            emblem(pen, x, y + 12.0, 22.0, branch(*k), art.icons);
            pen.letters(x, y + 44.0, &tag(*k), ink(12.5, WHITE).mid().edge(0.0));
        }
        return;
    }
    pen.rect(1440.0, 166.0, 390.0, 846.0, 18.0, Color32::from_rgb(0x10, 0x1B, 0x36));
    pen.text(1635.0, 208.0, "MES MODIFICATEURS", ink(25.0, MINT).mid());
    if mine.is_empty() {
        wrapped(pen, (1635.0, 262.0, 330.0), "Rien pour l'instant. Tout ce que tu prends ici reste jusqu'à la fin de la manche.", ink(22.0, PALE).mid().edge(0.0));
    }
    // (de plus en plus serrés ; au-delà de 32, sur deux colonnes)
    let columns = if mine.len() > 32 { 2 } else { 1 };
    let rows = mine.len().div_ceil(columns);
    let step = (776.0 / rows.max(1) as f32).min(48.0);
    let size = (step * 0.52).min(22.0);
    for (i, k) in mine.iter().enumerate() {
        let (x, y) = (1452.0 + 188.0 * (i / rows) as f32, 246.0 + step * (i % rows) as f32);
        emblem(pen, x + step * 0.42, y, step * 0.68, branch(*k), art.icons);
        pen.letters(x + step * 0.95, y + size * 0.36, PERKS[*k].name, ink(size, force_ink(force(*k))).edge(0.0));
        if columns == 1 {
            pen.letters(1818.0, y + size * 0.36, &tag(*k), ink(size, WHITE).end().edge(0.0));
        }
    }
    let _ = slot;
    let hint = if keyboard { "Flèches ou souris : regarder · Entrée ou clic : prendre · Échap : repartir" } else { "Croix : regarder · bouton du bas : prendre · bouton de droite : repartir" };
    if !touch_on() {
        pen.letters(750.0, 1032.0, hint, ink(19.0, PALE.gamma_multiply(0.8)).mid().edge(0.0));
    }
}

fn draw_tree(pen: &Pen, p: &Perks, look: Look, art: &Art, all: &[Spot]) {
    let nodes = || all.iter().filter_map(|s| if let Focus::Node(k) = s.focus { Some((s, k as usize)) } else { None });
    match look {
        Look::Columns => {
            // une bande par force, de haut en bas
            for (row, (y, h)) in [(296.0, 118.0), (418.0, 132.0), (554.0, 134.0), (692.0, 152.0)].into_iter().enumerate() {
                pen.rect(90.0, y, 1320.0, h, 12.0, force_ink(row as u8 + 1).gamma_multiply(0.07));
            }
            for (b, kind) in BRANCHES.iter().enumerate() {
                let x = 156.0 + 132.0 * b as f32;
                let on = p.shown as usize == b;
                pen.rect(x - 62.0, 166.0, 124.0, 122.0, 14.0, if on { DIM } else { TILE });
                let mut faint = pen.lens((0.0, 0.0), (0.0, 0.0), 1.0);
                faint.fade = if kind.useful() { 1.0 } else { 0.3 };
                emblem(&faint, x, 212.0, 60.0, *kind, art.icons);
                faint.text(x, 274.0, kind.name(), ink(20.0, WHITE).mid());
            }
        }
        Look::Star => {
            for (far, row) in [(316.0, 4), (242.0, 3), (181.0, 2), (118.0, 1)] {
                let round: Vec<(f32, f32)> = (0..64).map(|k| k as f32 / 64.0 * TAU).map(|a| (750.0 + 1.78 * far * a.sin(), 503.0 - far * a.cos())).collect();
                pen.line(&round, 2.0, force_ink(row).gamma_multiply(0.22), true);
            }
            for (b, kind) in BRANCHES.iter().enumerate() {
                let turn = b as f32 / BRANCHES.len() as f32 * TAU;
                let at = |far: f32| (750.0 + 1.78 * far * turn.sin(), 503.0 - far * turn.cos());
                let (hub, root) = (at(63.0), at(118.0));
                pen.line(&[hub, root], 4.0, if has(p.taken, b * DEPTH) { force_ink(1) } else { DIM }, false);
                pen.disc(hub.0, hub.1, 19.0, if p.shown as usize == b { DIM } else { TILE });
                emblem(pen, hub.0, hub.1, 28.0, *kind, art.icons);
            }
            pen.text(750.0, 512.0, BRANCHES[p.shown as usize].name(), ink(24.0, WHITE).mid());
        }
        Look::One | Look::Tall => {
            for (b, kind) in BRANCHES.iter().enumerate() {
                let s = branch_spot(look, b);
                let (on, seen) = (p.shown as usize == b, p.focus == s.focus);
                let count = (b * DEPTH..(b + 1) * DEPTH).filter(|k| has(p.taken, *k)).count();
                let buy = (b * DEPTH..(b + 1) * DEPTH).any(|k| p.can_buy(k));
                fill(pen, &s, 12.0, if on { DIM } else { TILE });
                let (x, y) = (s.at.x - s.half.x, s.at.y);
                if look == Look::Tall {
                    emblem(pen, s.at.x - 14.0, y, 38.0, *kind, art.icons);
                    pen.text(s.at.x + 36.0, y + 20.0, &count.to_string(), ink(18.0, if count > 0 { MINT } else { PALE }).end());
                } else {
                    emblem(pen, x + 38.0, y, 44.0, *kind, art.icons);
                    pen.text(x + 74.0, y + 9.0, kind.name(), ink(26.0, WHITE));
                    pen.text(x + 296.0, y + 8.0, &format!("{count}/{DEPTH}"), ink(20.0, if count > 0 { MINT } else { PALE }).end());
                }
                if buy {
                    pen.disc(s.at.x + s.half.x - 8.0, y - s.half.y + 8.0, 6.0, blend(&[GOLD, WHITE], art.beat()));
                }
                if seen || on {
                    frame(pen, &s, 12.0, if seen { 5.0 } else { 3.0 }, if seen { WHITE } else { CYAN });
                }
            }
            if look == Look::One {
                links(pen, p, look, nodes().map(|n| n.1));
            }
            for (s, k) in nodes() {
                art.tile(pen, p, s, k);
            }
            if look == Look::One {
                pen.letters(910.0, 850.0, "Chaque modificateur ouvre celui d'en dessous.", ink(21.0, PALE).mid().edge(0.0));
            }
            return;
        }
    }
    links(pen, p, look, nodes().map(|n| n.1));
    for (s, k) in nodes() {
        art.node(pen, p, s, k);
    }

    // ── En bas : ce qu'on regarde ──
    pen.rect(90.0, 880.0, 1320.0, 126.0, 18.0, TILE);
    let Focus::Node(k) = p.focus else { return };
    let (k, y) = (k as usize, 880.0);
    let (color, st) = (force_ink(force(k)), state(p, k));
    emblem(pen, 154.0, y + 50.0, 70.0, branch(k), art.icons);
    gems(pen, 154.0, y + 104.0, 7.0, force(k));
    pen.text(222.0, y + 48.0, PERKS[k].name, ink(35.0, color));
    wrapped(pen, (222.0, y + 82.0, 800.0), &PERKS[k].text(), ink(25.0, WHITE).edge(0.0));
    match st {
        Step::Taken => {
            tick(pen, 1150.0, y + 63.0, 20.0);
            pen.text(1184.0, y + 74.0, "ACTIF", ink(32.0, MINT));
        }
        Step::Locked => {
            let which = needs(k).iter().map(|n| PERKS[*n].name).collect::<Vec<_>>().join(" ou ");
            let why = if branch(k).useful() { format!("Il faut d'abord : {which}") } else { "Objet absent de ce mode".into() };
            wrapped(pen, (1230.0, y + 58.0, 330.0), &why, ink(23.0, PALE).mid().edge(0.0));
        }
        _ => {
            let buy = st == Step::Buy;
            pen.rect(1060.0, y + 26.0, 326.0, 74.0, 37.0, if buy { GOLD } else { DIM });
            let w = pen.text(1276.0, y + 74.0, &price(k).to_string(), ink(32.0, if buy { NAVY } else { PALE }).edge(0.0));
            let _ = w;
            coin(pen, 1254.0, y + 63.0, 14.0);
            pen.text(1232.0, y + 73.0, if buy { "ACTIVER" } else { "TROP CHER" }, ink(26.0, if buy { NAVY } else { PALE }).end().edge(0.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// À la manette, on atteint tout, sous chaque aspect ; et rien ne se
    /// chevauche ni ne sort de la page
    #[test]
    fn tout_s_atteint_aux_touches() {
        for look in [Look::Columns, Look::Star, Look::One, Look::Tall] {
            for reward in [false, true] {
                let mut p = Perks { seed: 9, ..default() };
                if reward {
                    p.earn(tier_gold(1));
                    p.stock();
                }
                p.look_ahead();
                let mut seen: Vec<Focus> = vec![p.focus];
                let mut next = 0;
                while next < seen.len() {
                    p.look_at(seen[next]);
                    next += 1;
                    let all = spots(&p, look);
                    for d in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
                        if let Some(f) = step(&all, p.focus, d).filter(|f| !seen.contains(f)) {
                            seen.push(f);
                        }
                    }
                }
                let wanted = spots(&p, look);
                for s in &wanted {
                    assert!(seen.contains(&s.focus), "{:?} hors d'atteinte ({look:?})", s.focus);
                    let size = if look == Look::Tall { Vec2::new(480.0, 1067.0) } else { Vec2::new(1920.0, 1080.0) };
                    assert!((s.at - s.half).cmpge(Vec2::ZERO).all() && (s.at + s.half).cmple(size).all());
                }
                for (i, a) in wanted.iter().enumerate() {
                    for b in &wanted[..i] {
                        assert!((a.at - b.at).abs().cmpge(a.half + b.half - 1.0).any(), "{:?} sur {:?} ({look:?})", a.focus, b.focus);
                    }
                }
            }
        }
    }
}
