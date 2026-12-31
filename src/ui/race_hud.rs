//! HUD de course « Rétro arcade » : rivaux, vie, objets, essence, voxels, or,
//! compteur de vitesse, mini-carte, zone, chat, éliminations, événement camion.
//! Dessiné avec le crayon de `ui/pen.rs`, aux mesures de la maquette
//! (1920 x 1080). Nouvel objet : une grille dans `outils/icones_objets.py`,
//! puis une ligne dans `item_look`.

use crate::ui::overlay::scoreboard_window;
use crate::ui::pen::*;
use crate::ui::team_hud::*;
use crate::ui::touch_hud::{ChatSpot, TouchHud};
use crate::*;
use bevy::image::{ImageSampler, ImageType};
use bevy::render::render_asset::RenderAssetUsages;
use bevy_egui::egui::{self, Color32};
use bevy_egui::EguiContexts;
use std::sync::Arc;

pub(crate) const CYAN: Color32 = Color32::from_rgb(0x35, 0xD6, 0xE6);
pub(crate) const PINK: Color32 = Color32::from_rgb(0xFF, 0x2E, 0x6E);
pub(crate) const GOLD: Color32 = Color32::from_rgb(0xFF, 0xD2, 0x3D);
pub(crate) const ORANGE: Color32 = Color32::from_rgb(0xFF, 0xA2, 0x1F);
/// Fond des cercles (les transparences paraissent plus claires en jeu que
/// dans la maquette : elles sont donc plus fortes ici)
const PLATE: Color32 = Color32::from_rgba_premultiplied(0x12, 0x22, 0x42, 226);
pub(crate) const MINT: Color32 = Color32::from_rgb(0x35, 0xE6, 0xA8);
/// Dégradés : notre vie, l'essence, les voxels, la vitesse
const LIFE: [Color32; 3] = [Color32::from_rgb(0x0B, 0x9A, 0x45), Color32::from_rgb(0x22, 0xD4, 0x5E), Color32::from_rgb(0xB6, 0xFF, 0x5C)];
const GAS: [Color32; 3] = [PINK, ORANGE, GOLD];
const VOXELS: [Color32; 3] = [Color32::from_rgb(0x1F, 0xA8, 0xA0), MINT, Color32::from_rgb(0xC8, 0xFF, 0x6A)];
pub(crate) const SPEED: [Color32; 4] = [CYAN, Color32::from_rgb(0x6F, 0x8C, 0xF0), Color32::from_rgb(0xFF, 0x2E, 0x9A), Color32::from_rgb(0xFF, 0x2E, 0x5E)];

/// Chat en partie : lignes affichées, durée d'affichage d'une ligne (s)
const CHAT_LINES: usize = 6;
const CHAT_SHOW_TIME: f32 = 12.0;
/// Mini-carte : centre et côté, dans la maquette
pub(crate) const MAP_CENTER: Vec2 = Vec2::new(1735.0, 871.0);
const MAP_SIZE: f32 = 206.0;

/// Nom affiché et image (`assets/textures/objets/`) d'un objet
pub(crate) fn item_look(kind: ItemKind) -> (&'static str, &'static str) {
    match kind {
        ItemKind::Booster => ("BOOSTER", "booster"),
        ItemKind::Oil => ("HUILE", "huile"),
        ItemKind::Rocket => ("ROQUETTE", "roquette"),
        ItemKind::Mine => ("MINE", "mine"),
        ItemKind::Shield => ("BOUCLIER", "bouclier"),
        ItemKind::Smoke => ("FUMÉE", "fumee"),
        ItemKind::Flail => ("FLÉAU", "fleau"),
        ItemKind::Ball if active_mode().rules.win == WinRule::Barrel => ("BARIL", "baril"),
        ItemKind::Ball => ("BALLE", "balle"),
    }
}

/// Pareil pour l'objet que porte cette voiture : chaque huile a son nom et son
/// image, à la suite des autres dans `ItemIcons`
pub(crate) fn held_look(inv: &Inventory, kind: ItemKind) -> (&'static str, usize) {
    match (kind, inv.tier(kind)) {
        (ItemKind::Oil, 2) => ("HUILE MULTICOLORE", ITEM_ORDER.len() + 2),
        (ItemKind::Oil, 3) => ("HUILE COLLANTE", ITEM_ORDER.len() + 3),
        (ItemKind::Rocket, 2) => ("ROQUETTES DOUBLES", item_index(kind)),
        (ItemKind::Rocket, 3) => ("ROQUETTE CHERCHEUSE", item_index(kind)),
        (ItemKind::Booster, 2) => ("TRIPLE BOOSTER", item_index(kind)),
        (ItemKind::Booster, 3) => ("BOOSTER À VOLONTÉ", item_index(kind)),
        _ => (item_look(kind).0, item_index(kind)),
    }
}

/// Images qui suivent celles de `ITEM_ORDER`
const MORE_ICONS: [&str; 4] = ["baril", "patate", "huile_multicolore", "huile_collante"];

/// Images des objets, mises dans le programme lui-même : elles ne peuvent ni
/// manquer dans une copie du jeu, ni échouer à se charger
const ITEM_FILES: [(&str, &[u8]); 12] = [
    ("booster", include_bytes!("../../assets/textures/objets/booster.png")),
    ("huile", include_bytes!("../../assets/textures/objets/huile.png")),
    ("huile_multicolore", include_bytes!("../../assets/textures/objets/huile_multicolore.png")),
    ("huile_collante", include_bytes!("../../assets/textures/objets/huile_collante.png")),
    ("roquette", include_bytes!("../../assets/textures/objets/roquette.png")),
    ("mine", include_bytes!("../../assets/textures/objets/mine.png")),
    ("bouclier", include_bytes!("../../assets/textures/objets/bouclier.png")),
    ("fumee", include_bytes!("../../assets/textures/objets/fumee.png")),
    ("fleau", include_bytes!("../../assets/textures/objets/fleau.png")),
    ("balle", include_bytes!("../../assets/textures/objets/balle.png")),
    ("baril", include_bytes!("../../assets/textures/objets/baril.png")),
    ("patate", include_bytes!("../../assets/textures/objets/patate.png")),
];

/// Icônes des objets, dans l'ordre de `ITEM_ORDER`, puis de `MORE_ICONS`.
/// Données à egui comme les lettres du HUD : si le texte se voit, elles aussi
pub(crate) struct ItemIcons(Vec<egui::TextureHandle>);

impl ItemIcons {
    pub(crate) fn ids(&self) -> Vec<egui::TextureId> {
        self.0.iter().map(|t| t.id()).collect()
    }

    pub(crate) fn new(ctx: &egui::Context) -> ItemIcons {
        let names = ITEM_ORDER.iter().map(|k| if *k == ItemKind::Ball { "balle" } else { item_look(*k).1 }).chain(MORE_ICONS);
        ItemIcons(names.map(|n| ctx.load_texture(format!("objet {n}"), item_image(n), egui::TextureOptions::NEAREST)).collect())
    }
}

/// L'image d'un objet, prête pour egui
fn item_image(name: &str) -> egui::ColorImage {
    let (_, bytes) = ITEM_FILES.iter().find(|f| f.0 == name).expect("image d'objet absente de ITEM_FILES");
    let img = Image::from_buffer(bytes, ImageType::Extension("png"), default(), true, ImageSampler::nearest(), RenderAssetUsages::MAIN_WORLD).expect("image d'objet illisible");
    egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], &img.data)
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
    /// Circuit retouché au pinceau : image de la vraie piste, avec les routes
    /// ajoutées et sans les parties effacées
    picture: Option<egui::TextureHandle>,
}

/// Côté de cette image, et marge autour de la piste (points de maquette)
const PICTURE_PX: usize = 512;
const PICTURE_MARGIN: f32 = 12.0;

impl MiniGeom {
    fn new(layout: Arc<TrackLayout>, ctx: &egui::Context) -> Self {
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
        if layout.mask.is_some() {
            // la vraie piste : on la parcourt mètre par mètre
            (min, max) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            let (lo, hi) = layout.bounds;
            let steps = ((hi - lo) / 2.0).ceil().as_uvec2();
            for j in 0..=steps.y {
                for i in 0..=steps.x {
                    let p = lo + Vec2::new(i as f32, j as f32) * 2.0;
                    if layout.map_point(p).0 <= 0.0 {
                        min = min.min(p);
                        max = max.max(p);
                    }
                }
            }
        }
        let size = (max - min).max(Vec2::splat(1.0));
        let start = (layout.point(layout.start_u, layout.inner_r()), layout.point(layout.start_u, layout.outer_r()));
        let mut geom = MiniGeom { layout, loop_line, runs, start, middle: (min + max) * 0.5, scale: MAP_SIZE / size.x.max(size.y), picture: None };
        if geom.layout.open {
            (geom.middle, geom.scale) = (Vec2::ZERO, MAP_SIZE / (TAU * geom.layout.mid_r));
            geom.picture = Some(ctx.load_texture("mini_carte", geom.paint_planet(), egui::TextureOptions::LINEAR));
        } else if geom.layout.mask.is_some() {
            geom.picture = Some(ctx.load_texture("mini_carte", geom.paint_picture(), egui::TextureOptions::LINEAR));
        }
        geom
    }

    /// La piste vue de haut, une couleur par zone et un bord blanc
    fn paint_picture(&self) -> egui::ColorImage {
        let side = MAP_SIZE + 2.0 * PICTURE_MARGIN;
        let px = side / PICTURE_PX as f32;
        // (une piste étroite est un peu épaissie, pour rester lisible)
        let grow = ((7.0 - self.layout.half_w * 2.0 * self.scale) * 0.5).max(0.0);
        let mut image = egui::ColorImage::new([PICTURE_PX; 2], Color32::TRANSPARENT);
        for j in 0..PICTURE_PX {
            for i in 0..PICTURE_PX {
                let at = Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * px - Vec2::splat(side * 0.5);
                let (d, zone) = self.layout.map_point(at / self.scale + self.middle);
                let d = d * self.scale - grow;
                let cover = |edge: f32| ((edge - d) / px + 0.5).clamp(0.0, 1.0);
                let (white, track) = (cover(4.5), cover(0.0));
                if white > 0.0 {
                    let c = zone_look(zone).1;
                    let mix = |v: u8| 255.0 + (v as f32 - 255.0) * track;
                    image.pixels[j * PICTURE_PX + i] = Color32::from_rgba_unmultiplied(mix(c.r()) as u8, mix(c.g()) as u8, mix(c.b()) as u8, (white * 255.0) as u8);
                }
            }
        }
        image
    }

    /// Carte de la planète entière, vue de côté puis dépliée : le pôle nord en
    /// haut de la boucle, le sud en bas, la route rouge à droite et la verte à
    /// gauche. Le milieu et le bord sont les deux endroits les plus loin des
    /// routes ; les distances depuis le milieu sont les vraies.
    fn paint_planet(&self) -> egui::ColorImage {
        let side = MAP_SIZE + 2.0 * PICTURE_MARGIN;
        let px = side / PICTURE_PX as f32;
        let radius = self.layout.mid_r;
        let half_road = self.layout.half_w.max(3.5 / self.scale);
        let mut image = egui::ColorImage::new([PICTURE_PX; 2], Color32::TRANSPARENT);
        let place = |at: Vec2| {
            let (a, rho) = (at.x.atan2(-at.y), at.length() / self.scale / radius);
            let (up, out) = (rho.sin(), -rho.cos());
            crate::sphere::place_at(Vec3::new(a.sin() * up, a.cos() * up, out), radius, SPHERE_ZONE_RADIUS.get(), half_road)
        };
        for j in 0..PICTURE_PX {
            for i in 0..PICTURE_PX {
                let at = Vec2::new(i as f32 + 0.5, j as f32 + 0.5) * px - Vec2::splat(side * 0.5);
                let cover = |edge: f32| ((edge - at.length()) / px + 0.5).clamp(0.0, 1.0);
                let (white, inside) = (cover(MAP_SIZE * 0.5 + 3.5), cover(MAP_SIZE * 0.5));
                if white <= 0.0 {
                    continue;
                }
                // (bords adoucis : quatre points par pixel)
                let mut c = Vec3::ZERO;
                for k in [Vec2::new(-0.25, -0.25), Vec2::new(0.25, -0.25), Vec2::new(-0.25, 0.25), Vec2::new(0.25, 0.25)] {
                    let p = place(at + k * px);
                    let color = if p == crate::sphere::Place::Dust { Color32::from_rgb(0x4A, 0x55, 0x70) } else { zone_look(p.zone().zone()).1 };
                    c += Vec3::new(color.r() as f32, color.g() as f32, color.b() as f32) * 0.25;
                }
                let c = Vec3::splat(255.0).lerp(c, inside);
                image.pixels[j * PICTURE_PX + i] = Color32::from_rgba_unmultiplied(c.x as u8, c.y as u8, c.z as u8, (white * 255.0) as u8);
            }
        }
        image
    }

    fn to_map(&self, p: Vec2) -> (f32, f32) {
        let p = if self.layout.open {
            let (u, r) = self.layout.uv(p);
            Vec2::new(u.sin(), -u.cos()) * (r - self.layout.mid_r + self.layout.mid_r * FRAC_PI_2)
        } else {
            p
        };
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
    // (derrière l'horizon de la planète : non)
    let Some(p) = crate::sphere::display::sight(cam_tf.translation(), p) else { return false };
    if (p - cam_tf.translation()).dot(*cam_tf.forward()) <= 0.0 {
        return false;
    }
    cam.world_to_ndc(cam_tf, p).is_some_and(|n| n.x.abs() <= 1.0 && n.y.abs() <= 1.0)
}

/// Couleur dominante d'une voiture (celle de sa place pour une voiture simple)
fn car_color(model: u8, look: &CarLook, slot: u8) -> Color32 {
    let c = look.paint(model, slot).to_srgba();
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
pub(crate) fn hearts(pen: &Pen, x: f32, y: f32, k: f32, step: f32, centered: bool, lives: u8, most: u8) {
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

/// Rivaux affichés en haut à gauche, au plus (une partie en ligne tient dedans)
const RIVALS_SHOWN: usize = 9;

/// Un rival : cercle de PV, point de sa couleur, pseudo, cœurs
fn draw_rival(pen: &mut Pen, x: f32, row: &ScoreEntry, color: Color32, team: Option<Color32>) {
    let y = 74.0;
    // (éliminé : estompé)
    pen.fade = if row.lives == 0 { 0.4 } else { 1.0 };
    if let Some(c) = team {
        pen.disc(x, y, 48.5, c);
    }
    pen.disc(x, y, 44.0, if team.is_some() { NAVY } else { PLATE });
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

/// L'image de ce qu'on se dispute dans ce mode : balle, baril ou patate
fn ball_icon(icons: &[egui::TextureId]) -> egui::TextureId {
    icons[item_index(ItemKind::Ball)]
}

/// Les objets du mode, toujours dans le même ordre
pub(crate) fn shown_items(inv: &Inventory, unlimited: bool) -> Vec<ItemKind> {
    let rules = &active_mode().rules.items;
    ITEM_ORDER.iter().copied().filter(|k| if *k == ItemKind::Ball { inv.ball > 0 } else { unlimited || rules.allows(*k) }).collect()
}

/// Place de l'image d'un objet dans `ItemIcons`
pub(crate) fn item_index(kind: ItemKind) -> usize {
    if kind == ItemKind::Ball {
        return match active_mode().rules.win {
            WinRule::Potato => ITEM_ORDER.len() + 1,
            WinRule::Barrel => ITEM_ORDER.len(),
            _ => ITEM_ORDER.len() - 1,
        };
    }
    ITEM_ORDER.iter().position(|k| *k == kind).unwrap_or(0)
}

/// Les objets du mode ; l'objet choisi est
/// grossi dans un cercle, avec son nom dessous
/// Couleur d'un tier : gris clair, violet, or
pub(crate) fn tier_color(tier: u8) -> Color32 {
    match tier {
        3 => GOLD,
        2 => Color32::from_rgb(0xB0, 0x6B, 0xFF),
        _ => Color32::from_rgb(0xC4, 0xD0, 0xE2),
    }
}

/// Un à trois losanges : le tier, lisible même sans les couleurs
pub(crate) fn tier_gems(pen: &Pen, x: f32, y: f32, size: f32, tier: u8) {
    for k in 0..tier {
        let c = x + (k as f32 - (tier - 1) as f32 * 0.5) * size * 2.3;
        let gem = |r: f32| [(c, y - r), (c + r, y), (c, y + r), (c - r, y)];
        pen.shape(&gem(size + size * 0.45), NAVY);
        pen.shape(&gem(size), tier_color(tier));
    }
}

/// L'image d'un objet selon son tier : les mêmes images, doublées pour deux
/// roquettes, avec un viseur pour la chercheuse
pub(crate) fn tier_icon(pen: &Pen, x: f32, y: f32, size: f32, id: egui::TextureId, kind: ItemKind, tier: u8) {
    match (kind, tier) {
        (ItemKind::Rocket, 2) => {
            pen.icon(x - size * 0.17, y + size * 0.03, size * 0.86, id);
            pen.icon(x + size * 0.17, y + size * 0.03, size * 0.86, id);
        }
        (ItemKind::Rocket, 3) => {
            pen.icon(x, y, size * 0.92, id);
            let (cx, cy, r) = (x + size * 0.25, y - size * 0.22, size * 0.17);
            for (width, color) in [(size * 0.12, NAVY), (size * 0.055, PINK)] {
                pen.ring(cx, cy, r, width, color);
                for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                    pen.line(&[(cx + dx * r * 0.55, cy + dy * r * 0.55), (cx + dx * r * 1.5, cy + dy * r * 1.5)], width, color, false);
                }
            }
        }
        _ => pen.icon(x, y, size, id),
    }
}

/// Ce qui est écrit à côté d'un objet : combien il en reste
pub(crate) fn item_count(inv: &Inventory, kind: ItemKind, unlimited: bool) -> String {
    match kind {
        ItemKind::Ball => String::new(),
        ItemKind::Booster if inv.booster_time > 0.0 => format!("{:.0} s", inv.booster_time.ceil()),
        _ if unlimited || inv.tier(kind) == 3 && kind == ItemKind::Booster => "∞".to_string(),
        ItemKind::Booster if inv.booster > 1 => format!("×{}", inv.booster),
        ItemKind::Rocket if inv.tier(kind) == 2 => "×2".to_string(),
        _ => inv.count(kind).to_string(),
    }
}

fn draw_items(pen: &mut Pen, inv: &Inventory, unlimited: bool, icons: &[egui::TextureId]) {
    let shown = shown_items(inv, unlimited);
    if shown.is_empty() {
        return;
    }
    let gap = |a: ItemKind, b: ItemKind| if a == inv.selected || b == inv.selected { 77.5 } else { 58.0 };
    let width: f32 = shown.windows(2).map(|w| gap(w[0], w[1])).sum();
    let mut x = 960.5 - width * 0.5;
    for (i, kind) in shown.iter().enumerate() {
        if i > 0 {
            x += gap(shown[i - 1], *kind);
        }
        let n = inv.count(*kind);
        let count = item_count(inv, *kind, unlimited);
        let tier = inv.tier(*kind);
        let empty = n == 0 && !unlimited;
        let (name, icon) = held_look(inv, *kind);
        let id = icons[icon];
        if *kind == inv.selected {
            pen.disc(x, 136.5, 41.0, PLATE);
            if tier > 1 {
                // (un halo de sa couleur, plus fort au tier 3)
                for (r, a) in [(50.0, 0.32), (55.0, 0.16)] {
                    pen.ring(x, 136.5, r, 6.0, tier_color(tier).gamma_multiply(a * (tier - 1) as f32));
                }
            }
            pen.ring(x, 136.5, 43.0, 7.0, if tier > 1 { tier_color(tier) } else { CYAN });
            if *kind == ItemKind::Booster && inv.booster_time > 0.0 {
                // le temps qu'il reste, en vidant l'anneau
                pen.ring(x, 136.5, 43.0, 7.0, NAVY);
                pen.arc(x, 136.5, 43.0, 7.0, inv.booster_time / BOOST_FREE_TIME.get().max(0.1), GOLD);
            }
            pen.fade = if empty { 0.45 } else { 1.0 };
            tier_icon(pen, x - 7.0, 133.0, 72.0, id, *kind, tier);
            pen.fade = 1.0;
            if tier > 0 {
                tier_gems(pen, x, 94.0, 6.0, tier);
            }
            pen.text(x + 19.5, 162.0, &count, ink(26.0, WHITE).mid());
            pen.text(x, 211.0, name, ink(22.0, WHITE).mid());
        } else {
            pen.fade = if empty { 0.45 } else { 1.0 };
            if tier > 1 {
                pen.disc(x, 114.0, 28.0, PLATE);
                pen.ring(x, 114.0, 28.0, 3.5, tier_color(tier));
            }
            tier_icon(pen, x, 114.0, if tier > 1 { 46.0 } else { 54.0 }, id, *kind, tier);
            if tier > 0 {
                tier_gems(pen, x, 85.0, 4.2, tier);
            }
            pen.fade = 1.0;
            pen.text(x, 156.0, &count, ink(18.5, WHITE).mid());
        }
    }
}

/// Éliminations, en haut à droite : la plus récente en bas
fn draw_feed(pen: &mut Pen, board: &Scoreboard, top: f32) {
    for (i, (ev, age)) in board.feed.iter().enumerate() {
        // (la ligne s'efface pendant sa dernière seconde)
        pen.fade = (FEED_TIME - age).clamp(0.0, 1.0);
        let y = top + 67.0 + 34.0 * i as f32;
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

/// La jauge d'essence (mode Baril)
#[derive(Clone, Copy)]
pub(crate) struct FuelGauge {
    /// Ce qui reste (pendant un plein, elle remonte)
    pub(crate) share: f32,
    /// Plein en cours
    filling: bool,
    /// 0 : tout va bien ; 1 : réserve ; 2 : bientôt la panne
    alarm: u8,
    /// Heure de l'écran (s), pour les animations
    time: f32,
}

/// Rouge de l'alerte
const ALARM: Color32 = Color32::from_rgb(0xFF, 0x2A, 0x2A);

impl FuelGauge {
    fn new(left: f32, fill: f32, time: f32) -> Self {
        let least = BARREL_ALERT.get() / 100.0;
        let filling = fill > 0.0;
        let alarm = if filling || left > least { 0 } else { 1 + (left <= least * 0.4) as u8 };
        Self { share: left + (1.0 - left) * fill, filling, alarm, time }
    }
    pub(crate) fn alarmed(&self) -> bool {
        self.alarm > 0
    }
    /// Battement, de 0 à 1 (deux fois plus vite tout à la fin)
    pub(crate) fn beat(&self) -> f32 {
        0.5 - 0.5 * (self.time * TAU * 1.6 * self.alarm.max(1) as f32).cos()
    }
    /// Couleur de ce qui est écrit
    pub(crate) fn ink(&self, usual: Color32) -> Color32 {
        if self.alarmed() { blend(&[ALARM, WHITE], self.beat() * 0.7) } else { usual }
    }
    /// Fond qui bat derrière la jauge
    pub(crate) fn plate(&self) -> Option<Color32> {
        if self.filling {
            Some(GOLD.gamma_multiply(0.15 + 0.35 * self.beat()))
        } else {
            // (presque opaque : sur l'herbe, un rouge transparent vire à l'orange)
            self.alarmed().then(|| blend(&[Color32::from_rgb(0x38, 0x08, 0x16), Color32::from_rgb(0xD8, 0x18, 0x20)], self.beat()).gamma_multiply(0.88))
        }
    }

    fn draw(&self, pen: &Pen) {
        let beat = self.beat();
        if let Some(color) = self.plate() {
            pen.rect(42.0, 653.0, 246.0, 64.0, 12.0, color);
        }
        // en alerte, la pompe tremble
        let shake = if self.alarmed() { (self.time * 55.0).sin() * 1.3 * self.alarm as f32 * beat } else { 0.0 };
        let color = self.ink(ORANGE);
        let moved = |points: &[(f32, f32)]| points.iter().map(|p| (p.0 + shake, p.1)).collect::<Vec<_>>();
        pen.rect(49.0, 660.0, 50.0, 50.0, 7.0, NAVY);
        pen.line(&moved(&[(60.0, 672.0), (78.0, 672.0), (78.0, 698.0), (60.0, 698.0)]), 3.5, color, true);
        pen.line(&moved(&[(78.0, 680.0), (83.0, 680.0), (83.0, 692.0), (84.0, 694.3), (86.0, 695.0), (88.0, 694.3), (89.0, 692.0), (89.0, 680.0), (84.0, 674.0)]), 3.5, color, false);
        pen.rect(64.0 + shake, 677.0, 10.0, 6.0, 0.0, color);
        pen.text(104.0, 681.0, if self.alarmed() { "RÉSERVE" } else { "Gas" }, ink(18.0, color));
        pen.text(278.0, 684.0, &format!("{:.0} %", (self.share * 100.0).ceil()), ink(23.0, self.ink(WHITE)).end());
        if !self.alarmed() {
            pen.cells((104.0, 688.0, 174.0, 14.0), 14, self.share, &GAS);
            return;
        }
        // Les cases rouges battent, la dernière s'éteint et se rallume ; une
        // lueur parcourt les cases vides
        const N: usize = 14;
        let full = if self.share > 0.0 { ((self.share * N as f32).round() as usize).max(1) } else { 0 };
        let wave = (self.time * 0.8 * self.alarm as f32).fract() * (N + 4) as f32 - 2.0;
        pen.rect(104.0, 688.0, 174.0, 14.0, 4.0, NAVY);
        let step = 168.0 / N as f32;
        for k in 0..N {
            let empty = Color32::from_rgb(0x3A, 0x1E, 0x3C);
            let color = if k + 1 == full {
                if beat > 0.45 { blend(&[ALARM, WHITE], (beat - 0.45) * 1.2) } else { empty }
            } else if k < full {
                blend(&[Color32::from_rgb(0xB0, 0x10, 0x18), ALARM], beat)
            } else {
                blend(&[empty, ALARM], (1.0 - (k as f32 - wave).abs() / 2.0).max(0.0) * 0.6)
            };
            pen.rect(107.0 + k as f32 * step, 691.0, step - 2.0, 8.0, 1.0, color);
        }
    }
}

/// Essence (seulement si le mode s'en sert), voxels (réserve) et or, à gauche
/// au-dessus du compteur
fn draw_gauges(pen: &Pen, voxels: f32, fuel: Option<FuelGauge>, purse: Option<&Purse>) {
    if let Some(f) = fuel {
        f.draw(pen);
    }
    let gauge = |y: f32, name: &str, color: Color32, share: f32, colors: &[Color32]| {
        pen.rect(49.0, y + 4.0, 50.0, 50.0, 7.0, NAVY);
        pen.text(104.0, y + 25.0, name, ink(18.0, color));
        pen.text(278.0, y + 28.0, &format!("{:.0} %", share * 100.0), ink(23.0, WHITE).end());
        pen.cells((104.0, y + 32.0, 174.0, 14.0), 14, share, colors);
    };

    gauge(722.0, "Voxels", MINT, voxels, &VOXELS);
    for (x, y) in [(60.0, 737.0), (76.0, 737.0), (60.0, 753.0), (76.0, 753.0)] {
        pen.rect(x, y, 12.0, 12.0, 2.0, MINT);
    }

    pen.disc(65.0, 816.0, 21.0, Color32::from_black_alpha(90));
    pen.disc(65.0, 814.0, 21.0, Color32::from_rgb(0xFF, 0xD7, 0x5E));
    pen.line(&[(56.0, 804.0), (65.0, 798.0), (74.0, 804.0), (74.0, 824.0), (65.0, 830.0), (56.0, 824.0)], 3.0, Color32::from_rgb(0x7A, 0x52, 0x00), true);
    pen.text(98.0, 809.0, "Gold", ink(15.5, GOLD));
    match purse {
        Some(p) => p.draw(pen),
        None => {
            pen.text(98.0, 833.0, &thousands(HUD_GOLD.get()), ink(25.0, WHITE));
        }
    }
}

/// L'or de Survie 2 : en poche, chemin vers le palier suivant, récompenses qui
/// attendent à la station, dernier gain
pub(crate) struct Purse {
    pub(crate) gold: usize,
    tier: u32,
    progress: f32,
    pub(crate) waiting: u32,
    gain: (f32, f32),
    tier_age: f32,
    time: f32,
}

impl Purse {
    fn new(p: &Perks, time: f32) -> Self {
        Purse { gold: p.gold as usize, tier: p.tier(), progress: p.progress(), waiting: p.pending(), gain: p.gain, tier_age: p.tier_age, time }
    }

    fn draw(&self, pen: &Pen) {
        // le nombre grossit un instant à chaque vente
        let pop = 1.0 + 0.25 * (1.0 - self.gain.1 / 0.18).max(0.0);
        pen.text(98.0, 833.0, &thousands(self.gold), ink(25.0 * pop, if pop > 1.0 { GOLD } else { WHITE }));
        // la barre jusqu'au palier suivant : pleine de lumière quand il passe
        let fresh = (1.0 - self.tier_age / 2.5).max(0.0);
        let beat = 0.5 + 0.5 * (self.time * 7.0).sin();
        if self.waiting > 0 {
            pen.rect(174.0, 794.0, 114.0, 46.0, 9.0, blend(&[Color32::from_rgb(0x4A, 0x36, 0x00), Color32::from_rgb(0xD8, 0x9A, 0x08)], beat * (0.45 + 0.55 * fresh)).gamma_multiply(0.92));
        }
        let name = if self.waiting > 1 { format!("Palier {} ×{}", self.tier, self.waiting) } else { format!("Palier {}", self.tier) };
        pen.text(278.0, 811.0, &name, ink(16.5, if self.waiting > 0 { blend(&[GOLD, WHITE], beat) } else { MINT }).end());
        pen.cells((180.0, 818.0, 98.0, 14.0), 8, if self.waiting > 0 && fresh > 0.0 { 1.0 } else { self.progress }, &[GOLD, ORANGE, PINK]);
        if self.gain.1 < 1.2 && self.gain.0 >= 1.0 {
            let up = self.gain.1 * 14.0;
            let shown = ink(24.0, GOLD.gamma_multiply(((1.2 - self.gain.1) * 3.0).min(1.0)));
            pen.text(300.0, 830.0 - up, &format!("+{:.0}", self.gain.0), shown);
        }
    }

    /// Le conseil affiché au milieu, quand une récompense attend
    fn note(&self) -> Option<String> {
        (self.waiting > 0 && self.tier_age < 6.0).then(|| format!("Palier {} atteint : ta récompense t'attend à la station !", self.tier))
    }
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

fn draw_map(pen: &Pen, g: &MiniGeom, truck: Option<Vec2>, dots: &[Dot], me: Option<(Vec2, Color32)>, ball: Option<(Vec2, egui::TextureId)>) {
    let line = |pts: &[Vec2]| pts.iter().map(|p| g.to_map(*p)).collect::<Vec<_>>();
    if let Some(picture) = &g.picture {
        let side = MAP_SIZE + 2.0 * PICTURE_MARGIN;
        pen.picture((MAP_CENTER.x - side * 0.5, MAP_CENTER.y - side * 0.5, side, side), picture.id());
    } else {
        let width = (g.layout.half_w * 2.0 * g.scale).clamp(7.0, 9.9);
        pen.line(&line(&g.loop_line), width + 9.0, WHITE, true);
        for (zone, pts) in &g.runs {
            pen.line(&line(pts), width, zone_look(*zone).1, false);
        }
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
    if let Some((p, icon)) = ball {
        // (juste au-dessus du point, pour voir aussi qui la porte)
        let (x, y) = g.to_map(p);
        pen.icon(x, y - 15.0, 34.0, icon);
    }
}

/// Chat : fond noir, bordure fine, pseudo doré, message clair. Le cadre
/// grandit vers le haut. Renvoie son bord haut, dans la maquette.
fn draw_chat(ctx: &egui::Context, pen: &Pen, spot: ChatSpot, chat: &mut Chat, opened: bool, say: impl FnOnce(&mut Chat, String)) -> Option<f32> {
    let n = chat.lines.len();
    let typing = chat.typing;
    let shown: Vec<ChatLine> = chat.lines.iter().skip(n.saturating_sub(spot.lines)).filter(|(_, age)| typing || *age < CHAT_SHOW_TIME).map(|(l, _)| l.clone()).collect();
    if shown.is_empty() && !typing {
        return None;
    }
    let s = pen.s;
    let light = Color32::from_rgb(0xF4, 0xF7, 0xFB);
    let size = spot.size;
    let area = egui::Area::new(egui::Id::new("game_chat")).pivot(spot.pivot).fixed_pos(spot.at).constrain(false).show(ctx, |ui| {
        egui::Frame::NONE
            .fill(Color32::from_rgba_unmultiplied(0x07, 0x09, 0x0F, 246))
            .stroke(egui::Stroke::new((1.5 * s).max(1.0), Color32::from_rgb(0x93, 0xA6, 0xC8)))
            .corner_radius(8.0 * s)
            .inner_margin(egui::Margin::symmetric((20.0 * s) as i8, (6.0 * s) as i8))
            .show(ui, |ui| {
                ui.set_width(spot.width);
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
                    job.wrap.max_width = spot.width;
                    ui.label(job);
                }
                if typing {
                    let edit = egui::TextEdit::singleline(&mut chat.draft)
                        .hint_text(if touch_on() { "Ton message" } else { "Entrée : envoyer, Échap : annuler" })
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
    // (téléphone : le bouton ROUES)
    let key = if touch_on() { "ROUES" } else { "Espace" };
    if health.dead {
        let wait = (RESPAWN_DELAY.get() - health.dead_wait).max(0.0).ceil();
        Some(format!("Hors service : retour dans {wait:.0} s ({key} : tout de suite)"))
    } else if body.flipped {
        Some(format!("Voiture retournée : {key} pour la remettre sur ses roues"))
    } else if health.heal_blocked {
        Some("Plateau occupé !".into())
    } else {
        None
    }
}

/// Tour en cours, nom et couleur de la zone
fn lap_and_zone(race: &RaceProgress) -> (String, (&'static str, Color32)) {
    let rules = &active_mode().rules;
    let lap = if rules.win == WinRule::Laps { format!("{}/{}", (race.laps + 1).min(rules.laps.max(1)), rules.laps) } else { (race.laps + 1).to_string() };
    let (zone, _, color) = zone_look(race.zone);
    (lap, (zone, color))
}

/// Une voiture simulée ici (joueurs, PNJ)
type CarData = (
    Entity,
    &'static GlobalTransform,
    &'static DrivenCar,
    &'static VehicleBody,
    &'static Health,
    &'static Lives,
    &'static Inventory,
    &'static RaceProgress,
    (&'static CarModel, &'static CarLook),
    Option<&'static PlayerProfile>,
);

/// Une voiture sur la carte : numéro, couleur, place
struct Shown {
    key: u8,
    color: Color32,
    at: Vec3,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn race_hud(
    mut contexts: EguiContexts,
    (screen, settings, play, views): (Res<State<AppState>>, Res<Settings>, Res<LocalPlay>, Res<Views>),
    (keys, actions, mut fingers, graphics): (Res<ButtonInput<KeyCode>>, Res<Actions>, ResMut<TouchState>, Res<Graphics>),
    (mut chat, board, lobby, identity): (ResMut<Chat>, Res<Scoreboard>, Res<Lobby>, Res<PlayerIdentity>),
    (event, game, victory): (Res<TruckEvent>, Res<TeamGame>, Res<Victory>),
    (driven, local): (Query<CarData>, Query<(), With<LocalCar>>),
    remote: Query<(&GlobalTransform, &RemoteCar, &CarLook)>,
    (carried, perks): (Query<&LooseVoxel, With<Trailing>>, Query<&Perks>),
    truck: Query<&GlobalTransform, With<Truck>>,
    cams: Query<(&PlayerView, &Camera, &GlobalTransform), With<Camera3d>>,
    (mut geom, mut icons): (Local<Option<MiniGeom>>, Local<Option<ItemIcons>>),
) {
    let state = *screen.get();
    if !matches!(state, AppState::Playing | AppState::GameOver) {
        chat.typing = false;
        return;
    }
    let Some(ctx) = contexts.try_ctx_mut().cloned() else { return };
    let ctx = &ctx;
    if !hud_fonts_ready(ctx) {
        return;
    }
    // le vainqueur est fêté : seulement son annonce
    if victory.running() && state == AppState::GameOver {
        chat.typing = false;
        let color = victory.winner.as_ref().and_then(|w| {
            let own = driven.iter().find(|c| c.2.slot == w.0).map(|c| car_color(c.8 .0 .0, c.8 .1, w.0));
            if victory.crew.is_some() {
                return Some(team_ink(w.0));
            }
            own.or(remote.iter().find(|r| r.1.index == w.0).map(|r| car_color(r.1.model, r.2, w.0)))
        });
        draw_winner(ctx, &victory, color.unwrap_or(Color32::WHITE));
        return;
    }
    // (à plusieurs sur l'écran, scores et cartes recouvriraient les boutons)
    if play.on() && state == AppState::GameOver {
        chat.typing = false;
        return;
    }
    let ids: Vec<egui::TextureId> = icons.get_or_insert_with(|| ItemIcons::new(ctx)).ids();
    let on = HUD_ON.get();
    let playing = state == AppState::Playing;
    let lay = layout();
    if geom.as_ref().is_none_or(|g| !Arc::ptr_eq(&g.layout, &lay)) {
        let t = Instant::now();
        *geom = Some(MiniGeom::new((*lay).clone(), ctx));
        debug!("Mini-carte dessinée en {:.0?}", t.elapsed());
    }
    let geom = geom.as_ref().unwrap();

    // ── Les voitures : couleur, place, initiales ──
    let mut cars: Vec<Shown> = driven
        .iter()
        .filter(|c| !c.2.out)
        .map(|(_, tf, car, .., (model, look), _)| Shown { key: car.slot, color: car_color(model.0, look, car.slot), at: tf.translation() })
        .collect();
    cars.extend(remote.iter().map(|(tf, r, look)| Shown { key: r.index, color: car_color(r.model, look, r.index), at: tf.translation() }));
    cars.sort_by_key(|c| c.key);
    let name = |key: u8| match board.rows.get(&key) {
        // (joueurs locaux : leur numéro)
        Some(r) if play.on() && !r.bot => (key + 1).to_string(),
        r => r.map_or(String::new(), |r| short_name(&r.name).to_string()),
    };
    let letters = initials(&cars.iter().map(|c| (c.color, name(c.key))).collect::<Vec<_>>());
    // (camion invisible : pas sur la carte non plus)
    let truck = truck.get_single().ok().filter(|_| !event.ghost()).map(|t| t.translation().xz());
    let split = play.views();
    // (seul sur ce PC : le numéro de notre voiture, même éliminée)
    let solo = driven.iter().find(|c| c.2.placed_as.is_some() && local.contains(c.0)).map(|c| c.2.slot);
    let mut chat_top = None;
    // (en équipes, la carte montre la couleur des équipes)
    let teams = active_mode().rules.teams();
    let shade = |key: u8, color: Color32| game.team(key).filter(|_| teams).map_or(color, team_ink);

    // téléphone : les mêmes informations, placées autrement (ui/touch_hud.rs)
    let tapped = std::mem::take(&mut fingers.chat);
    let paint = solo.and_then(|s| cars.iter().find(|c| c.key == s)).map(|c| c.color);
    let touch = (touch_on() && playing && !play.on()).then(|| TouchHud::new(ctx, &fingers, paint.filter(|_| !graphics.grey_shell)));
    if let Some(t) = &touch {
        t.draw_shell();
    }

    for n in 0..split {
        let mut pen = if play.on() { Pen::in_view(ctx, view_rect(split, n), LOCAL_HUD_SCALE.get()) } else { Pen::new(ctx) };
        let watched = match views.0[n] {
            Watch::Car(e, _) => driven.get(e).ok(),
            _ => None,
        };
        let refereed = active_mode().rules.refereed();
        if watched.is_none() && !play.on() && !refereed {
            return;
        }
        let me = watched.as_ref().map(|c| c.2.slot);
        // les autres voitures : seulement celles qu'on voit à l'écran (toutes
        // sur la grande carte de la vue du camion)
        let cam = cams.iter().find(|c| c.0 .0 as usize == n);
        let dots: Vec<Dot> = cars
            .iter()
            .zip(&letters)
            .filter(|(c, _)| Some(c.key) != me)
            .filter(|(c, _)| watched.is_none() || me.is_some_and(|m| game.mates(m, c.key)) || cam.is_some_and(|(_, cam, tf)| on_screen(cam, tf, c.at + Vec3::Y * 0.6)))
            .map(|(c, letters)| Dot { at: c.at.xz(), color: shade(c.key, c.color), letters: letters.clone() })
            .collect();

        if let Some(t) = &touch {
            // commandes : toujours là, même HUD coupé
            let car = watched.as_ref().filter(|_| me == solo);
            let powers = car.and_then(|c| c.9).map(|p| p.powers()).unwrap_or_default();
            let usable = car.is_some_and(|c| powers.items_anywhere || c.7.zone == Zone::Use || c.6.selected == ItemKind::Ball);
            t.draw_controls(car.map_or(0.0, |c| c.3.speed.abs() * 3.6), car.map(|c| c.6), powers.items_unlimited, usable, &ids);
        }
        if let Some((e, _, _, body, health, lives, inv, .., profile)) = watched.as_ref().filter(|_| on && playing) {
            // ── En haut à gauche : les rivaux ──
            // (nombreux sur une petite part d'écran : plus petits, pour ne pas
            // passer sous les objets)
            let mut rivals: Vec<&ScoreEntry> = board.rows.values().filter(|r| Some(r.key) != me).collect();
            // (essai avec une foule de PNJ : ceux qui roulent encore, et un nombre)
            let hidden = rivals.len().saturating_sub(RIVALS_SHOWN);
            if hidden > 0 {
                rivals.sort_by_key(|r| r.lives == 0);
                rivals.truncate(RIVALS_SHOWN);
            }
            let (zoom, others) = (pen.s, rivals.len() + (hidden > 0) as usize);
            let row = 130.0 + 94.0 * others.saturating_sub(1) as f32;
            match &touch {
                // (à droite du bouton de pause)
                Some(t) => pen = t.pen.lens((36.0, 26.0), (100.0, 8.0), ((t.lay.size.x * 0.5 - 285.0) / row).min(0.82)),
                None => {
                    let room = pen.view_width() * 0.5 - 215.0;
                    pen.s *= (room / row).min(1.0);
                    pen.at(0.0, 0.0);
                }
            }
            for (i, row) in rivals.iter().enumerate() {
                let color = cars.iter().find(|c| c.key == row.key).map_or(Color32::GRAY, |c| c.color);
                let team = game.team(row.key).filter(|_| teams).map(team_ink);
                match touch.as_ref().filter(|t| t.lay.portrait) {
                    Some(t) => t.chip(i, others, short_name(&row.name), row.lives, team.unwrap_or(color)),
                    None => draw_rival(&mut pen, 84.0 + 94.0 * i as f32, row, color, team),
                }
            }
            if hidden > 0 && !touch.as_ref().is_some_and(|t| t.lay.portrait) {
                pen.text(84.0 + 94.0 * RIVALS_SHOWN as f32, 84.0, &format!("+{hidden}"), ink(28.0, WHITE).mid());
            }
            // ── En haut au milieu : notre vie, les objets ──
            pen.s = zoom;
            pen.at(0.5, 0.0);
            draw_life(touch.as_ref().map(|t| t.life()).as_ref().unwrap_or(&pen), health, lives);
            let unlimited = profile.map(|p| p.powers()).unwrap_or_default().items_unlimited;
            if touch.is_none() {
                draw_items(&mut pen, inv, unlimited, &ids);
            }
            let purse = shop_on().then(|| perks.get(*e).ok()).flatten().map(|p| Purse::new(p, (ctx.input(|i| i.time) % 1000.0) as f32));
            if let Some(text) = alert(body, health).or_else(|| purse.as_ref().and_then(Purse::note)) {
                touch.as_ref().map(|t| t.banner(268.0)).as_ref().unwrap_or(&pen).text(960.0, 268.0, &text, ink(26.0, GOLD).mid());
            }
            // ── À gauche en bas : essence, voxels, or, vitesse ──
            pen.at(0.0, 1.0);
            // (mode Baril : la vraie essence ; elle remonte pendant le plein)
            let fuel = (active_mode().rules.win == WinRule::Barrel).then(|| {
                let f = me.and_then(|m| game.gauge.get(&m).copied()).unwrap_or(1.0);
                let fill = if me.is_some() && game.carrier() == me { (game.ball.timer / crate::teams::ball::hold().max(0.05)).clamp(0.0, 1.0) } else { 0.0 };
                FuelGauge::new(f, fill, (ctx.input(|i| i.time) % 1000.0) as f32)
            });
            let voxels = (carried.iter().filter(|lv| lv.owner == *e).count() as f32 / bag_size(me.unwrap_or(0)).max(1) as f32).min(1.0);
            match &touch {
                Some(t) if t.lay.portrait => {
                    let (lap, zone) = lap_and_zone(watched.as_ref().unwrap().7);
                    let gold = match &purse {
                        Some(p) if p.waiting > 0 => format!("{} !", thousands(p.gold)),
                        p => thousands(p.as_ref().map_or(HUD_GOLD.get(), |p| p.gold)),
                    };
                    t.lcd(fuel, voxels, &gold, &lap, zone);
                }
                Some(t) => {
                    draw_gauges(&t.pen.lens((42.0, 653.0), (18.0, 106.0), 0.88), voxels, fuel, purse.as_ref());
                    let (lap, zone) = lap_and_zone(watched.as_ref().unwrap().7);
                    t.lap(&lap, zone);
                }
                None => {
                    draw_gauges(&pen, voxels, fuel, purse.as_ref());
                    draw_speed(&pen, body.speed.abs() * 3.6);
                }
            }
        }
        // ── En haut à droite : les éliminations ──
        let mut news = 0.0;
        if on {
            pen.at(1.0, 0.0);
            if let Some(t) = &touch {
                pen = t.news(refereed);
            }
            let rules = &active_mode().rules;
            let top = if !refereed {
                0.0
            } else if matches!(rules.win, WinRule::Goals | WinRule::Convoy) {
                draw_teams(&pen, &game, me);
                team_panel(rules.rounds)
            } else {
                let rows: Vec<RankCar> = board
                    .rows
                    .values()
                    .map(|r| RankCar {
                        slot: r.key,
                        name: short_name(&r.name).to_string(),
                        color: cars.iter().find(|c| c.key == r.key).map_or(Color32::GRAY, |c| c.color),
                        laps: r.laps,
                        lives: r.lives,
                        hp: r.hp as i32,
                    })
                    .collect();
                draw_ranking(&mut pen, &game, &rows, me.or((!play.on()).then_some(solo).flatten()))
            };
            draw_feed(&mut pen, &board, top);
            news = top + 67.0 + 34.0 * board.feed.iter().count() as f32;
            if refereed {
                pen.at(0.5, 0.0);
                if let Some(t) = &touch {
                    pen = t.banner(340.0);
                }
                draw_flash(&mut pen, &game, me);
            }
        }

        if on && playing && event.active == Some(TruckEventKind::Double) {
            pen.at(0.5, 0.0);
            if let Some(t) = &touch {
                pen = t.banner(470.0);
            }
            draw_special(&mut pen, event.age);
        }

        // ── En bas à droite : carte, tour, zone, chat, camion ──
        pen.at(1.0, 1.0);
        if on && settings.show_minimap {
            let mine = watched.as_ref().and_then(|c| Some((c.1.translation().xz(), shade(c.2.slot, cars.iter().find(|s| s.key == c.2.slot)?.color))));
            // la balle, où qu'elle soit
            let ball = (refereed && game.ball.out()).then(|| (game.ball.pos.xz(), ball_icon(&ids)));
            if watched.is_none() {
                // vue du camion : la même carte, en grand
                let zoom = pen.s;
                pen.s *= LOCAL_MAP_SCALE.get();
                pen.at(1.0, 1.0);
                pen.shift(0.0, 95.0);
                draw_map(&pen, geom, truck, &dots, mine, ball);
                pen.s = zoom;
                pen.at(1.0, 1.0);
            } else {
                draw_map(touch.as_ref().map(|t| t.map()).as_ref().unwrap_or(&pen), geom, truck, &dots, mine, ball);
            }
        }
        if let Some((.., race, _, _)) = watched.as_ref().filter(|_| on && playing && touch.is_none()) {
            let (laps, (zone, color)) = lap_and_zone(race);
            let w = pen.text(1863.0, 990.0, &laps, ink(29.0, WHITE).end());
            pen.text(1863.0 - w - 14.0, 987.0, "Tour", ink(18.0, WHITE).end());
            pen.text(1735.0, 1042.0, zone, Ink { spacing: 1.0, ..ink(34.0, color).mid().edge(3.5) });
        }
        let bottom = if settings.show_minimap { 734.0 } else { 930.0 };
        let mut top = bottom - 94.0;
        if settings.show_chat && !play.on() {
            // Entrée ouvre le chat (cette même touche n'envoie rien)
            // (à la station, Entrée sert à choisir)
            let opened = !chat.typing && !crate::shop::screen_open() && (keys.just_pressed(KeyCode::Enter) || tapped) && playing;
            if opened {
                chat.typing = true;
            }
            let authority = matches!(lobby.role, LobbyRole::None | LobbyRole::Host);
            let spot = match &touch {
                Some(t) => t.chat(chat.typing),
                None => ChatSpot { pivot: egui::Align2::RIGHT_BOTTOM, at: pen.p(1880.0, bottom), width: 304.0 * pen.s, size: 23.0 * pen.s, lines: CHAT_LINES },
            };
            chat_top = draw_chat(ctx, &pen, spot, &mut chat, opened, |chat, text| chat.say(authority, &identity.pseudo, &text));
        } else {
            chat.typing = false;
        }
        if let Some(y) = chat_top {
            top = top.min(y);
        }
        if let Some(kind) = event.active.filter(|_| on && playing && watched.is_some()) {
            let text = format!("Camion : {}, {:.0} s", kind.label().to_lowercase(), event.countdown().ceil());
            match &touch {
                // (sous les éliminations)
                Some(t) => {
                    t.news(refereed).text(1854.0, news, &text, ink(22.0, GOLD).end());
                }
                None => {
                    pen.text(1735.0, top - 34.0, &text, ink(22.0, GOLD).mid());
                }
            }
        }
        if play.on() && playing {
            seat_notes(&mut pen, &play, &board, n, views.0[n]);
        } else if playing && refereed && solo.is_some() && me != solo && game.winner.is_none() {
            // éliminé de la manche : on regarde les autres
            let who = match views.0[n] {
                Watch::Car(_, s) => board.name(s),
                _ => "le camion".into(),
            };
            pen.at(0.5, 1.0);
            if let Some(t) = &touch {
                pen = t.banner(970.0);
            }
            pen.text(960.0, 970.0, "Tu es éliminé", ink(40.0, GOLD).mid().edge(3.5));
            pen.text(960.0, 1020.0, &format!("Tu regardes {who}  -  gauche / droite pour changer"), ink(24.0, WHITE).mid());
        }
    }
    if split > 1 && playing {
        // (traits entre les joueurs)
        let screen = ctx.screen_rect();
        let line = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("hud")));
        let stroke = egui::Stroke::new(4.0_f32, NAVY);
        line.hline(screen.x_range(), screen.center().y, stroke);
        if split == 4 {
            line.vline(screen.center().x, screen.y_range(), stroke);
        }
    }

    // ── Tableau des scores (tant que Tab est enfoncé) ──
    let asked = actions.held(Action::Scores) || play.seats.iter().any(|s| s.actions.held(Action::Scores));
    if asked && !chat.typing {
        scoreboard_window(ctx, &board, &game);
    }
}

/// Multijoueur local : numéro du joueur, ce qu'il regarde une fois éliminé,
/// manette débranchée
fn seat_notes(pen: &mut Pen, play: &LocalPlay, board: &Scoreboard, n: usize, watch: Watch) {
    pen.at(0.5, 1.0);
    let Some(seat) = play.seats.get(n) else {
        pen.text(960.0, 1040.0, "Le camion", ink(26.0, WHITE).mid());
        return;
    };
    match watch {
        Watch::Car(_, s) if s as usize == n => {
            pen.text(960.0, 1048.0, &seat_name(n as u8), ink(24.0, WHITE).mid());
        }
        _ => {
            let who = match watch {
                Watch::Car(_, s) if (s as usize) < play.seats.len() => seat_name(s),
                Watch::Car(_, s) => board.name(s),
                _ => "le camion".into(),
            };
            pen.text(960.0, 970.0, &format!("{} : éliminé", seat_name(n as u8)), ink(40.0, GOLD).mid().edge(3.5));
            pen.text(960.0, 1020.0, &format!("Tu regardes {who}  -  gauche / droite pour changer"), ink(24.0, WHITE).mid());
        }
    }
    if seat.lost {
        pen.at(0.5, 0.5);
        pen.text(960.0, 520.0, "Manette débranchée", ink(48.0, GOLD).mid().edge(3.5));
        pen.text(960.0, 575.0, "Appuie sur un bouton d'une manette libre (ou Entrée)", ink(26.0, WHITE).mid());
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

#[cfg(test)]
mod icon_tests {
    use super::*;

    /// Chaque objet a son image, carrée et pas vide
    #[test]
    fn chaque_objet_a_son_icone() {
        for name in ITEM_ORDER.iter().map(|k| item_look(*k).1).chain(MORE_ICONS) {
            let img = item_image(name);
            assert_eq!(img.size[0], img.size[1], "{name}");
            assert!(img.pixels.iter().filter(|p| p.a() > 200).count() > 100, "{name}");
        }
    }
}
