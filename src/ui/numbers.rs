//! Chiffres en voxels au-dessus des voitures : « -18 » en rouge (dégâts),
//! « +24 » en vert (soins) et « +52 » en doré (or). Ils apparaissent cube par
//! cube, montent un peu, puis se cassent et leurs cubes retombent.
//!
//! Rien n'est envoyé en réseau : chacun compare les PV (et l'or des voitures
//! simulées ici) d'une image à l'autre. Dessinés avec egui, sous le HUD, dans
//! chaque part d'écran.

use crate::config::knobs::KC;
use crate::*;
use bevy_egui::egui::{epaint, Color32, LayerId, Order, Pos2, Rect as EguiRect, Vec2 as V2};
use bevy_egui::{egui, EguiContexts};

const INK: Color32 = Color32::from_rgb(0x14, 0x10, 0x1C);

/// Des dégâts aussi rapprochés s'ajoutent au chiffre déjà affiché (s)
const MERGE: f32 = 0.35;
/// Un gain d'au moins autant d'un coup s'affiche tout de suite ; les petits
/// (soins PV par PV) sont réunis, au plus pendant `GATHER` secondes
const AT_ONCE: f32 = 5.0;
const GATHER: f32 = 1.0;
const QUIET: f32 = 0.3;

/// Dessin d'un signe : 5 lignes de 3 cases, de haut en bas
fn glyph(c: char) -> [u8; 5] {
    match c {
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [7, 1, 7, 4, 7],
        '3' => [7, 1, 7, 1, 7],
        '4' => [5, 5, 7, 1, 1],
        '5' => [7, 4, 7, 1, 7],
        '6' => [7, 4, 7, 5, 7],
        '7' => [7, 1, 1, 2, 2],
        '8' => [7, 5, 7, 5, 7],
        '9' => [7, 5, 7, 1, 7],
        '+' => [0, 2, 7, 2, 0],
        _ => [0, 0, 7, 0, 0],
    }
}

/// Ce qu'on sait d'une voiture : ses PV et son or à l'image d'avant, et les
/// petits gains pas encore affichés
#[derive(Default)]
struct Watched {
    hp: i32,
    earned: f32,
    heal: f32,
    gold: f32,
    /// Depuis le premier de ces gains, et depuis le dernier (s)
    since: (f32, f32),
}

impl Watched {
    /// Image suivante : (PV perdus, PV rendus, or gagné) à afficher maintenant
    fn follow(&mut self, hp: i32, earned: f32, dt: f32) -> (i32, i32, i32) {
        let (before, was) = (std::mem::replace(&mut self.hp, hp), std::mem::replace(&mut self.earned, earned));
        let lost = (before - hp).max(0);
        // (de 0 PV à 100 : une nouvelle vie, pas un soin)
        let heal = if before > 0 { (hp - before).max(0) as f32 } else { 0.0 };
        // (l'or repart de zéro à chaque manche)
        let gold = (earned - was).max(0.0);
        self.since = (self.since.0 + dt, self.since.1 + dt);
        if heal + gold > 0.0 {
            if self.heal + self.gold < 0.5 {
                self.since.0 = 0.0;
            }
            self.since.1 = 0.0;
            self.heal += heal;
            self.gold += gold;
        }
        if heal.max(gold) < AT_ONCE && self.since.0 < GATHER && self.since.1 < QUIET {
            return (lost, 0, 0);
        }
        // (les fractions d'or attendent le gain suivant)
        let shown = (self.heal.round(), self.gold.round());
        self.heal = 0.0;
        self.gold -= shown.1;
        (lost, shown.0 as i32, shown.1 as i32)
    }
}

/// Un groupe de chiffres au-dessus d'une voiture
struct Popup {
    car: u8,
    /// Nombre (avec son signe) et couleur
    items: Vec<(i32, Color32)>,
    age: f32,
    /// Un coup vient de s'y ajouter : il rebondit (temps depuis, s)
    bump: f32,
    /// Étage, quand d'autres sont déjà affichés
    floor: u8,
    at: Vec3,
    seed: u32,
}

#[derive(Default)]
pub(crate) struct Numbers {
    epoch: Option<u32>,
    cars: HashMap<u8, Watched>,
    popups: Vec<Popup>,
    seed: u32,
}

impl Numbers {
    fn add(&mut self, car: u8, at: Vec3, items: Vec<(i32, Color32)>) {
        let hit = items[0].0 < 0;
        if hit {
            if let Some(p) = self.popups.iter_mut().find(|p| p.car == car && p.items[0].0 < 0 && p.age < MERGE) {
                p.items[0].0 += items[0].0;
                p.bump = 0.0;
                return;
            }
        }
        let floor = (0..4).find(|f| !self.popups.iter().any(|p| p.car == car && p.floor == *f)).unwrap_or(0);
        self.seed = self.seed.wrapping_add(0x9E37_79B9);
        self.popups.push(Popup { car, items, age: 0.0, bump: 1.0, floor, at, seed: self.seed });
    }
}

type Cars<'w, 's> = Query<'w, 's, (&'static Transform, Option<(&'static DrivenCar, &'static Health, Option<&'static Perks>)>, Option<&'static RemoteCar>), Or<(With<DrivenCar>, With<RemoteCar>)>>;

#[allow(clippy::type_complexity)]
pub(crate) fn car_numbers(
    mut contexts: EguiContexts,
    time: Res<Time>,
    (screen, setup, board): (Res<State<AppState>>, Res<MatchSetup>, Res<Scoreboard>),
    cars: Cars,
    cams: Query<(&PlayerView, &Camera, &Transform), With<Camera3d>>,
    mut all: Local<Numbers>,
) {
    let epoch = Some(setup.epoch);
    if *screen.get() != AppState::Playing || !NUMBERS_ON.get() {
        *all = Numbers::default();
        return;
    }
    if all.epoch != epoch {
        *all = Numbers { epoch, seed: all.seed, ..default() };
    }
    let dt = time.delta_secs();
    let life = NUMBERS_TIME.get().max(0.1);
    for p in &mut all.popups {
        p.age += dt / life;
        p.bump += dt;
    }
    all.popups.retain(|p| p.age < 1.0);

    for (tf, driven, remote) in &cars {
        // (une voiture d'un autre PC : ses PV du tableau des scores, sans son or)
        let (car, hp, earned) = match (driven, remote) {
            (Some((d, ..)), _) if d.out || d.placed_as.is_none() => {
                all.cars.remove(&d.slot);
                continue;
            }
            (Some((d, h, perks)), _) => (d.slot, h.hp, perks.map_or(0.0, |p| p.earned)),
            (_, Some(r)) => match board.rows.get(&r.index) {
                Some(row) => (r.index, row.hp as i32, 0.0),
                None => continue,
            },
            _ => continue,
        };
        for p in all.popups.iter_mut().filter(|p| p.car == car) {
            p.at = tf.translation;
        }
        let Some(w) = all.cars.get_mut(&car) else {
            all.cars.insert(car, Watched { hp, earned, ..default() });
            continue;
        };
        let (lost, heal, gold) = w.follow(hp, earned, dt);
        if lost > 0 {
            all.add(car, tf.translation, vec![(-lost, paint(&NUMBERS_HIT))]);
        }
        let gains: Vec<_> = [(heal, &NUMBERS_HEAL), (gold, &NUMBERS_GOLD)].into_iter().filter(|g| g.0 > 0).map(|(n, c)| (n, paint(c))).collect();
        if !gains.is_empty() {
            all.add(car, tf.translation, gains);
        }
    }

    if all.popups.is_empty() || !HUD_ON.get() {
        return;
    }
    let Some(ctx) = contexts.try_ctx_mut() else { return };
    let painter = ctx.layer_painter(LayerId::new(Order::Background, egui::Id::new("hud")));
    // (au-dessus de la flèche d'équipe)
    let height = NUMBERS_HEIGHT.get() + if active_mode().rules.teams() { 0.8 } else { 0.0 };
    for (_, cam, cam_tf) in &cams {
        let Some(part) = part_of(cam, ctx.screen_rect()).filter(|_| cam.is_active) else { continue };
        let view = GlobalTransform::from(*cam_tf);
        let painter = painter.with_clip_rect(part);
        // (du plus loin au plus près)
        let mut list: Vec<(f32, &Popup, Pos2)> = all
            .popups
            .iter()
            .filter_map(|p| {
                let at = crate::sphere::display::sight(cam_tf.translation, p.at + Vec3::Y * height)?;
                let deep = (at - cam_tf.translation).dot(*cam_tf.forward());
                let ndc = cam.world_to_ndc(&view, at).filter(|_| deep > 0.5 && deep < NUMBERS_FAR.get())?;
                Some((deep, p, part.min + part.size() * V2::new(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5)))
            })
            .collect();
        list.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (deep, p, at) in list {
            // hauteur d'un chiffre, d'après la distance, toujours lisible
            let tall = (NUMBERS_SIZE.get() * cam.clip_from_view().y_axis.y * 0.5 / deep).clamp(0.028, 0.075) * part.height();
            painter.add(draw(p, at, tall / 5.0));
        }
    }
}

fn paint(c: &KC) -> Color32 {
    let c = c.col().to_srgba();
    Color32::from_rgb((c.red * 255.0) as u8, (c.green * 255.0) as u8, (c.blue * 255.0) as u8)
}

/// Dépasse un peu, puis revient
fn bounce(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0) - 1.0;
    if x <= -1.0 { 0.0 } else { 1.0 + 2.7 * x * x * x + 1.7 * x * x }
}

fn quad(mesh: &mut epaint::Mesh, corners: [(f32, f32); 4], color: Color32) {
    let n = mesh.vertices.len() as u32;
    for (x, y) in corners {
        mesh.colored_vertex(Pos2::new(x, y), color);
    }
    mesh.add_triangle(n, n + 1, n + 2);
    mesh.add_triangle(n, n + 2, n + 3);
}

/// Les cases des chiffres : (colonne, ligne, couleur, rang du nombre), et leur
/// largeur en cases
fn cells(items: &[(i32, Color32)]) -> (Vec<(f32, f32, Color32, usize)>, f32) {
    let (mut out, mut x) = (Vec::new(), 0.0);
    for (n, (value, color)) in items.iter().enumerate() {
        for c in format!("{value:+}").chars() {
            for (row, bits) in glyph(c).into_iter().enumerate() {
                out.extend((0..3).filter(|k| bits >> (2 - k) & 1 == 1).map(|k| (x + k as f32, row as f32, *color, n)));
            }
            x += 4.0;
        }
        x += 2.0;
    }
    (out, x - 3.0)
}

/// Tous les cubes d'un groupe ; `size` : côté d'un cube, `at` : milieu du bas
fn draw(p: &Popup, at: Pos2, size: f32) -> epaint::Mesh {
    let t = p.age;
    let hit = p.items[0].0 < 0;
    // plus le coup est gros, plus le chiffre est gros
    let grow = if hit { 0.9 + (-p.items[0].0).min(60) as f32 / 110.0 } else { 1.0 };
    let size = size * grow * (1.0 + 0.3 * (1.0 - p.bump / 0.15).clamp(0.0, 1.0));
    let (cells, width) = cells(&p.items);
    let rise = 3.0 * (1.0 - (1.0 - (t / 0.6).min(1.0)).powi(2)) + p.floor as f32 * 7.5;
    // dernier tiers : tout se casse
    let broken = ((t - 0.68) / 0.32).clamp(0.0, 1.0);
    let fall = broken * 0.5;
    let alpha = ((1.0 - t) / 0.12).min(1.0);
    let mut seed = p.seed;
    let cubes: Vec<(f32, f32, f32, Color32)> = cells
        .into_iter()
        .filter_map(|(x, y, color, n)| {
            let (a, b) = (rand01(&mut seed), rand01(&mut seed));
            let s = bounce((t - 0.004 * x - 0.05 * n as f32) / 0.16) * size * (1.0 - 0.45 * broken);
            let px = x - width * 0.5 + (a - 0.5) * 32.0 * fall;
            let py = y - 5.0 - rise - (8.5 + b * 16.0) * fall + 75.0 * fall * fall;
            (s > 0.0).then_some((at.x + px * size, at.y + py * size, s, if t < 0.08 { Color32::WHITE } else { color }))
        })
        .collect();
    let mut mesh = epaint::Mesh::default();
    let ink = INK.gamma_multiply(alpha);
    let edge = (size * 0.3).max(1.0);
    for &(x, y, s, _) in &cubes {
        let d = s * 0.42;
        quad(&mut mesh, [(x - edge, y - d - edge), (x + s + d + edge, y - d - edge), (x + s + d + edge, y + s + edge), (x - edge, y + s + edge)], ink);
    }
    let tone = |c: Color32, to: Color32, k: f32| c.lerp_to_gamma(to, k).gamma_multiply(alpha);
    for &(x, y, s, c) in &cubes {
        let d = s * 0.42;
        quad(&mut mesh, [(x, y), (x + d, y - d), (x + s + d, y - d), (x + s, y)], tone(c, Color32::WHITE, 0.5));
        quad(&mut mesh, [(x + s, y), (x + s + d, y - d), (x + s + d, y + s - d), (x + s, y + s)], tone(c, Color32::BLACK, 0.42));
    }
    for &(x, y, s, c) in &cubes {
        // (un trait plus sombre en bas et à droite : on compte les cubes)
        let line = (s * 0.13).max(0.5);
        quad(&mut mesh, [(x, y), (x + s, y), (x + s, y + s), (x, y + s)], tone(c, Color32::BLACK, 0.18));
        quad(&mut mesh, [(x, y), (x + s - line, y), (x + s - line, y + s - line), (x, y + s - line)], c.gamma_multiply(alpha));
    }
    mesh
}

/// Part de l'écran (en points d'egui) où dessine cette caméra
fn part_of(cam: &Camera, screen: EguiRect) -> Option<EguiRect> {
    let (rect, whole) = (cam.physical_viewport_rect()?, cam.physical_target_size()?.as_vec2().max(Vec2::ONE));
    let at = |p: UVec2| screen.min + screen.size() * V2::new(p.x as f32 / whole.x, p.y as f32 / whole.y);
    Some(EguiRect::from_min_max(at(rect.min), at(rect.max)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une vente d'un coup : PV et or ensemble, tout de suite
    #[test]
    fn la_vente_s_affiche_d_un_coup() {
        let mut w = Watched { hp: 60, ..default() };
        assert_eq!(w.follow(60, 0.0, 0.016), (0, 0, 0));
        assert_eq!(w.follow(84, 240.0, 0.016), (0, 24, 240));
        assert_eq!(w.follow(84, 240.0, 0.016), (0, 0, 0));
    }

    /// Les soins PV par PV : un chiffre par seconde, et aucun PV oublié
    #[test]
    fn les_petits_soins_sont_reunis() {
        let mut w = Watched { hp: 50, ..default() };
        let (mut hp, mut shown) = (50, Vec::new());
        for k in 0..240 {
            if k % 6 == 0 && hp < 80 {
                hp += 1;
            }
            let (lost, heal, _) = w.follow(hp, 0.0, 1.0 / 60.0);
            assert_eq!(lost, 0);
            if heal > 0 {
                shown.push(heal);
            }
        }
        assert_eq!(shown.iter().sum::<i32>(), 30);
        assert!(shown.len() <= 4, "{shown:?}");
    }

    /// Mort puis nouvelle vie : les PV perdus, jamais « +100 »
    #[test]
    fn une_nouvelle_vie_n_est_pas_un_soin() {
        let mut w = Watched { hp: 20, ..default() };
        assert_eq!(w.follow(0, 0.0, 0.016), (20, 0, 0));
        assert_eq!(w.follow(100, 0.0, 0.016), (0, 0, 0));
        assert_eq!(w.follow(100, 0.0, 2.0), (0, 0, 0));
    }

    /// Des coups très rapprochés s'additionnent ; un plus tard a son chiffre
    #[test]
    fn les_coups_rapproches_s_additionnent() {
        let mut n = Numbers::default();
        let hit = |v: i32| vec![(v, Color32::RED)];
        n.add(0, Vec3::ZERO, hit(-10));
        n.add(0, Vec3::ZERO, hit(-5));
        n.add(1, Vec3::ZERO, hit(-7));
        assert_eq!(n.popups.iter().map(|p| p.items[0].0).collect::<Vec<_>>(), [-15, -7]);
        n.popups[0].age = 0.6;
        n.add(0, Vec3::ZERO, hit(-20));
        assert_eq!((n.popups.len(), n.popups[2].floor), (3, 1));
    }
}
