//! Les fonds du Garage : le garage de salon (celui du début, `spawn_room` dans
//! booth.rs), et ceux qui se gagnent avec les niveaux (`DROPS`,
//! content/levels.rs). Seulement pour l'œil : la voiture, son plateau et sa
//! lumière sont les mêmes partout, pour que ses couleurs restent justes.
//!
//! La caméra ne tourne jamais autour du plateau : elle regarde toujours vers
//! le mur du fond (-z). On ne construit donc que le sol, le fond et les côtés.
//!
//! Nouveau garage : une ligne à la FIN de `ROOMS`, une fonction de décor, ses
//! reflets dans `shine`, son image (`BANC_FOND`), et une ligne dans `DROPS`.

use super::scenery::kit::{dice, noise, rgb, Kit, Shape, Spot};
use crate::content::voxels::VoxelShape;
use crate::*;
use bevy::pbr::NotShadowCaster;
use std::f32::consts::FRAC_PI_4;

pub(crate) struct Room {
    /// Nom de fichier : il ne change jamais (sauvegardes)
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    pub(crate) about: &'static str,
    /// Son image dans les menus, 128 x 128
    image: &'static [u8],
}

pub(crate) const ROOMS: [Room; 4] = [
    Room { id: "salon", name: "Salon auto", about: "Le garage du début : tubes en nid d'abeille et carreaux propres.", image: include_bytes!("../../assets/textures/garages/salon.png") },
    Room { id: "miteux", name: "Garage miteux", about: "Tôles rouillées, néon qui grésille, et un rat qui a l'air chez lui.", image: include_bytes!("../../assets/textures/garages/miteux.png") },
    Room { id: "banlieue", name: "Garage de famille", about: "Une banlieue américaine : la porte ouverte sur l'allée, le panier de basket et le chien.", image: include_bytes!("../../assets/textures/garages/banlieue.png") },
    Room { id: "labo", name: "Garage du futur", about: "Blanc, lumineux, sans une poussière : deux bras robots, et une fusée derrière la vitre.", image: include_bytes!("../../assets/textures/garages/labo.png") },
];

/// Place dans `ROOMS` de ce garage (None : il n'existe pas ici)
pub(crate) fn room_index(id: &str) -> Option<u8> {
    ROOMS.iter().position(|r| r.id == id).map(|n| n as u8)
}

/// Les pixels de son image, 128 x 128 en RGBA
pub(crate) fn room_photo(n: usize) -> Vec<u8> {
    use bevy::image::{ImageSampler, ImageType};
    let img = Image::from_buffer(ROOMS[n].image, ImageType::Extension("png"), default(), true, ImageSampler::Default, RenderAssetUsages::MAIN_WORLD).expect("image de garage illisible");
    if img.data.len() == 128 * 128 * 4 { img.data } else { vec![90; 128 * 128 * 4] }
}

/// Hauteur des plafonds (m)
const TOP: f32 = 5.2;

/// Ce qui s'efface quand la caméra passe au-dessus (plafond et ce qui y pend)
#[derive(Component)]
pub(crate) struct RoomTop(usize);

/// Ce qui bouge dans un garage. Tout se calcule d'après l'heure : rien à garder
#[derive(Component, Clone, Copy)]
pub(crate) struct Moving(Act, Transform);

#[derive(Clone, Copy, PartialEq)]
enum Act {
    /// S'allume et s'éteint au hasard (néon fatigué)
    Flicker,
    /// Une goutte tombe du plafond dans son seau
    Drip,
    /// Le rat file le long du mur
    Rat,
    /// Une ampoule se balance au bout de son fil
    Swing,
    /// Une voiture passe dans la rue : son rang
    Pass(u8),
    /// Une bande du drapeau, plus ou moins loin du mât
    Flag(u8),
    /// L'arroseur tourne
    Sprinkle,
    /// La queue du chien
    Wag,
    /// Un morceau de bras robot : côté (-1 ou 1), et rang (0 : le pied)
    Arm(f32, u8),
    /// Tourne sur lui-même (hologramme)
    Spin,
    /// Une barre d'écran qui monte et descend
    Bar(u8),
    /// Un feu rouge qui clignote
    Blink,
    /// Une bouffée de vapeur au pied de la fusée
    Puff(u8),
}

/// Tout ce qui compose un décor avant d'en faire des objets
struct Stage {
    /// Meubles et objets : éclairés, avec leur ombre ; `bright` et `glow` aussi
    kit: Kit,
    /// Murs et dehors : éclairés, sans ombre portée
    shell: Shape,
    /// Sol, plus ou moins brillant
    floor: Shape,
    /// Métal et verre brillants
    shiny: Shape,
    /// Ciel et panneaux clairs, sans éclairage ni halo
    flat: Shape,
    /// Plafond
    top: Shape,
    top_flat: Shape,
    moving: Vec<(Act, Transform, Kit)>,
}

impl Stage {
    fn new() -> Self {
        Stage { kit: Kit::new(Vec2::ZERO), shell: default(), floor: default(), shiny: default(), flat: default(), top: default(), top_flat: default(), moving: Vec::new() }
    }
    fn mover(&mut self, act: Act, at: Vec3, build: impl FnOnce(&mut Kit)) {
        let mut kit = Kit::new(Vec2::ZERO);
        build(&mut kit);
        self.moving.push((act, Transform::from_translation(at), kit));
    }
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Une grande surface en cases de couleur (`u` puis `v` : une case) ; les cases
/// pareilles à la suite n'en font qu'une. None : un trou
fn sheet(s: &mut Shape, o: Vec3, u: Vec3, v: Vec3, (nu, nv): (i32, i32), normal: impl Fn(i32) -> Vec3, color: impl Fn(i32, i32) -> Option<Vec3>) {
    for i in 0..nu {
        let n = normal(i).normalize();
        let mut from = 0;
        while from < nv {
            let c = color(i, from);
            let mut to = from + 1;
            while to < nv && color(i, to) == c {
                to += 1;
            }
            if let Some(c) = c {
                let (a, b) = (o + u * i as f32 + v * from as f32, o + u * i as f32 + v * to as f32);
                s.face([a, a + u, b + u, b], n, [c.extend(1.0); 4], [[0.0; 2]; 4]);
            }
            from = to;
        }
    }
}

/// Une surface dont la couleur passe de l'une à l'autre (`v` : le sens du dégradé)
fn fade(s: &mut Shape, o: Vec3, u: Vec3, v: Vec3, normal: Vec3, steps: &[(f32, Vec3)]) {
    for w in steps.windows(2) {
        let ((a, ca), (b, cb)) = (w[0], w[1]);
        s.face([o + v * a, o + v * a + u, o + v * b + u, o + v * b], normal, [ca.extend(1.0), ca.extend(1.0), cb.extend(1.0), cb.extend(1.0)], [[0.0; 2]; 4]);
    }
}

/// Un plafond vu de dessous, sans éclairage : demi-largeur, début et fin ; sa
/// couleur au fond, puis au-dessus de la caméra
fn ceiling(s: &mut Shape, (w, back, front): (f32, f32, f32), near: Vec3, far: Vec3) {
    s.face([v(-w, TOP, back), v(w, TOP, back), v(w, TOP, front), v(-w, TOP, front)], Vec3::NEG_Y, [near, near, far, far].map(|c| c.extend(1.0)), [[0.0; 2]; 4]);
}

/// Un trait entre deux points
fn line(s: &mut Shape, a: Vec3, b: Vec3, wide: f32, color: Vec3) {
    let d = b - a;
    let side = if d.normalize_or(Vec3::Y).y.abs() > 0.99 { Vec3::X } else { d.cross(Vec3::Y).normalize() };
    s.beam((a + b) * 0.5, d * 0.5, side * wide * 0.5, d.cross(side).normalize() * wide * 0.5, color);
}

/// Un baril (ou un seau, un pneu) debout : rayon, hauteur, couleur selon la
/// hauteur (en cases) et l'angle
fn drum(k: &mut Kit, s: Spot, r: f32, high: f32, size: f32, hollow: bool, color: impl Fn(i32, i32) -> Vec3) {
    let (n, h) = ((r / size).ceil() as i32, (high / size).round().max(1.0) as i32);
    k.voxels(s.moved(0.0, size * 0.5, 0.0), size, IVec3::new(-n, 0, -n), IVec3::new(n, h - 1, n), |c| {
        let d = Vec2::new(c.x as f32, c.z as f32).length() * size;
        (d <= r && (!hollow || d > r - size * 1.6)).then(|| color(c.y, c.x * 7 + c.z))
    });
}

/// Une petite auto simple, longue de 4 m, tournée vers +x ; `kind` : 0 berline,
/// 1 bus scolaire, 2 camionnette
fn street_car(k: &mut Kit, s: Spot, kind: u8, paint: Vec3, wheels: bool) {
    let (glass, tyre, trim) = (rgb(0.16, 0.22, 0.28), rgb(0.07, 0.07, 0.08), rgb(0.72, 0.74, 0.76));
    let (long, high) = [(2.1, 0.62), (3.6, 1.95), (2.3, 0.72)][kind as usize % 3];
    k.cube(s, [-long, 0.35, -0.9], [long, 0.35 + high, 0.9], paint);
    match kind {
        1 => {
            k.cube(s, [long, 0.35, -0.8], [long + 1.0, 1.25, 0.8], paint);
            for x in 0..7 {
                let x = -3.3 + x as f32 * 0.95;
                k.cube(s, [x, 1.4, -0.93], [x + 0.7, 2.0, 0.93], glass);
            }
            for y in [0.75, 1.15] {
                k.cube(s, [-3.6, y, -0.92], [3.6, y + 0.08, 0.92], rgb(0.08, 0.08, 0.08));
            }
        }
        2 => {
            k.cube(s, [0.1, 1.07, -0.82], [1.35, 1.75, 0.82], paint);
            k.cube(s, [0.25, 1.15, -0.84], [1.38, 1.6, 0.84], glass);
            k.cube(s, [-2.2, 1.0, -0.72], [0.0, 1.08, 0.72], rgb(0.1, 0.1, 0.11));
        }
        _ => {
            k.cube(s, [-1.35, 0.97, -0.78], [0.85, 1.5, 0.78], paint);
            k.cube(s, [-1.4, 1.02, -0.72], [0.95, 1.4, 0.8], glass);
        }
    }
    for x in [-long + 0.02, long - 0.02] {
        k.cube(s, [x - 0.08, 0.35, -0.92], [x + 0.08, 0.55, 0.92], trim);
    }
    if wheels {
        for x in [-long * 0.62, long * 0.62] {
            for z in [-0.92, 0.72] {
                k.cube(s, [x - 0.34, 0.0, z], [x + 0.34, 0.68, z + 0.2], tyre);
                k.cube(s, [x - 0.16, 0.18, z - 0.02], [x + 0.16, 0.5, z + 0.22], trim);
            }
        }
    }
}

// ───────────────────────────── Le garage miteux ─────────────────────────────

fn shabby(st: &mut Stage) {
    const C: f32 = 0.15;
    const BACK: f32 = -6.3;
    let rust = [rgb(0.31, 0.16, 0.09), rgb(0.39, 0.2, 0.1), rgb(0.47, 0.26, 0.13), rgb(0.23, 0.12, 0.08)];
    let old = [rgb(0.30, 0.37, 0.35), rgb(0.34, 0.42, 0.39), rgb(0.26, 0.32, 0.31)];
    let (iron, dark, wood, grey) = (rgb(0.25, 0.2, 0.17), rgb(0.07, 0.065, 0.06), rgb(0.33, 0.24, 0.16), rgb(0.42, 0.41, 0.38));

    // ── le sol : béton fissuré, taches d'huile, flaque ──
    let spots = [(v(-3.9, 0.0, -1.8), 1.0), (v(4.3, 0.0, 0.4), 1.3), (v(1.4, 0.0, 4.4), 1.1), (v(-4.6, 0.0, 3.2), 0.8), (v(2.6, 0.0, -4.4), 0.7), (v(-1.2, 0.0, -4.6), 0.9)];
    let puddle = |p: Vec2| Vec2::new((p.x + 4.7) / 1.5, (p.y + 3.7) / 0.8).length() + (noise(p, 0.6, 31) - 0.5) * 0.7 < 1.0;
    let ground = |x: f32, z: f32, i: i32, j: i32| {
        let p = Vec2::new(x, z);
        // (dalles coulées de 2,7 m, joints noirs)
        if (i + 9) % 18 == 0 || (j + 4) % 18 == 0 {
            return rgb(0.12, 0.11, 0.1);
        }
        for (k, (s, r)) in spots.iter().enumerate() {
            let d = (p - s.xz()).length() / r + (noise(p, 0.5, 60 + k as i32) - 0.5) * 0.9;
            if d < 0.6 {
                return rgb(0.055, 0.05, 0.045);
            }
            if d < 1.0 {
                return rgb(0.15, 0.135, 0.12);
            }
        }
        let crack = (noise(p, 1.9, 7) - 0.5).abs();
        if crack < 0.016 && noise(p, 4.0, 9) > 0.42 {
            return rgb(0.09, 0.08, 0.07);
        }
        if noise(p, 1.2, 15) > 0.8 {
            return rgb(0.33, 0.24, 0.17);
        }
        let k = noise(p, 1.4, 3) * 0.7 + dice(i, j, 5) * 0.3;
        [rgb(0.25, 0.24, 0.22), rgb(0.29, 0.28, 0.255), rgb(0.33, 0.315, 0.285), rgb(0.37, 0.35, 0.315)][(k * 3.99) as usize]
    };
    let at = |i: i32, j: i32| (-8.1 + (i as f32 + 0.5) * C, BACK + (j as f32 + 0.5) * C);
    sheet(&mut st.floor, v(-8.1, 0.0, BACK), Vec3::X * C, Vec3::Z * C, (108, 112), |_| Vec3::Y, |i, j| {
        let (x, z) = at(i, j);
        (!puddle(Vec2::new(x, z))).then(|| ground(x, z, i, j))
    });
    sheet(&mut st.shiny, v(-8.1, 0.0, BACK), Vec3::X * C, Vec3::Z * C, (108, 40), |_| Vec3::Y, |i, j| {
        let (x, z) = at(i, j);
        puddle(Vec2::new(x, z)).then(|| rgb(0.09, 0.1, 0.095))
    });

    // ── les tôles : vieille peinture verte mangée par la rouille ──
    let wave = |i: i32| [-0.55, 0.0, 0.55, 0.0][i.rem_euclid(4) as usize];
    let plate = |i: i32, j: i32, salt: i32| {
        let p = Vec2::new(i as f32 * C, j as f32 * C);
        // (elle coule vers le bas, et part des joints et du sol)
        let run = noise(Vec2::new(p.x, p.y * 0.22), 0.45, salt);
        let eaten = noise(p, 1.7, salt + 1) * 0.65 + run * 0.45 + (0.9 - p.y).max(0.0) * 0.35 + if j % 17 < 2 { 0.12 } else { 0.0 };
        if eaten > 0.93 && noise(p, 0.4, salt + 2) > 0.6 && p.y > 1.2 {
            return None;
        }
        Some(if eaten > 0.62 {
            rust[(noise(p, 0.5, salt + 3) * 0.8 * 3.99 + dice(i, j / 2, salt) * 0.8) as usize % 4]
        } else if eaten > 0.55 {
            rgb(0.42, 0.36, 0.28)
        } else {
            old[(noise(p, 0.9, salt + 4) * 2.99) as usize]
        } * if j < 3 { 0.55 } else { 1.0 })
    };
    // (la fenêtre : entre ces colonnes et ces hauteurs)
    let window = |i: i32, j: i32| (18..37).contains(&i) && (15..28).contains(&j);
    sheet(&mut st.shell, v(-8.1, 0.0, BACK), Vec3::X * C, Vec3::Y * C, (108, 70), |i| v(wave(i), 0.0, 1.0), |i, j| if window(i, j) { None } else { plate(i, j, 100) });
    sheet(&mut st.shell, v(-8.0, 0.0, BACK), Vec3::Z * C, Vec3::Y * C, (110, 70), |i| v(1.0, 0.0, wave(i)), |i, j| plate(i, j, 200));
    sheet(&mut st.shell, v(8.0, 0.0, BACK), Vec3::Z * C, Vec3::Y * C, (110, 70), |i| v(-1.0, 0.0, wave(i)), |i, j| plate(i, j, 300));
    // le jour gris derrière les trous
    st.flat.quad([v(-9.0, 0.0, BACK - 0.5), v(9.0, 0.0, BACK - 0.5), v(9.0, 11.0, BACK - 0.5), v(-9.0, 11.0, BACK - 0.5)], [rgb(0.62, 0.66, 0.66).extend(1.0); 4]);
    for x in [-8.4, 8.4] {
        st.flat.quad([v(x, 0.0, -7.0), v(x, 0.0, 11.0), v(x, 11.0, 11.0), v(x, 11.0, -7.0)], [rgb(0.5, 0.54, 0.54).extend(1.0); 4]);
        st.flat.quad([v(x, 0.0, -7.0), v(x, 11.0, -7.0), v(x, 11.0, 11.0), v(x, 0.0, 11.0)], [rgb(0.5, 0.54, 0.54).extend(1.0); 4]);
    }
    let k = &mut st.kit;
    let o = Spot::new(Vec3::ZERO, 0.0);
    // poteaux et poutres rouillés
    for x in [-7.9, -5.9, 5.9, 7.9] {
        k.cube(o, [x - 0.09, 0.0, BACK], [x + 0.09, TOP, BACK + 0.2], iron);
    }
    for y in [2.0, 4.35] {
        k.cube(o, [-8.0, y, BACK], [-5.45, y + 0.12, BACK + 0.12], iron);
        k.cube(o, [-2.5, y, BACK], [8.0, y + 0.12, BACK + 0.12], iron);
    }

    // ── la fenêtre : un carreau cassé, un carton, deux planches clouées ──
    let (x0, x1, y0, y1) = (-5.4, -2.55, 2.25, 4.2);
    for (a, b) in [([x0, y0 - 0.1], [x1, y0 + 0.05]), ([x0, y1 - 0.05], [x1, y1 + 0.1]), ([x0 - 0.1, y0 - 0.1], [x0 + 0.05, y1 + 0.1]), ([x1 - 0.05, y0 - 0.1], [x1 + 0.1, y1 + 0.1])] {
        k.cube(o, [a[0], a[1], BACK - 0.05], [b[0], b[1], BACK + 0.16], wood * 0.8);
    }
    let (w, h) = ((x1 - x0) / 3.0, (y1 - y0) / 2.0);
    for c in 0..3 {
        for r in 0..2 {
            let (a, b) = (x0 + c as f32 * w, y0 + r as f32 * h);
            match (c, r) {
                (1, 1) => {
                    // (cassé : des éclats restent au bord)
                    for (p, q, s) in [([0.0, 0.0], [0.34, 0.0], [0.0, 0.5]), ([w, h], [w - 0.45, h], [w, h - 0.3]), ([w, 0.0], [w - 0.2, 0.0], [w, 0.4])] {
                        let [p, q, s] = [p, q, s].map(|p: [f32; 2]| v(a + p[0], b + p[1], BACK + 0.02));
                        st.shiny.quad([p, q, s, p], [rgb(0.42, 0.47, 0.46).extend(1.0); 4]);
                        st.shiny.quad([p, s, q, p], [rgb(0.42, 0.47, 0.46).extend(1.0); 4]);
                    }
                }
                (2, 0) => k.cube(o, [a, b, BACK - 0.02], [a + w, b + h, BACK + 0.03], rgb(0.5, 0.38, 0.24)),
                _ => {
                    // (vitre sale : plus claire au milieu)
                    let dirt = |i: i32, j: i32| 0.3 + 0.3 * noise(Vec2::new(i as f32, j as f32) * 0.13 + Vec2::new(c as f32 * 9.0, r as f32 * 5.0), 0.5, 44);
                    let (nu, nv) = (7, 7);
                    sheet(&mut st.flat, v(a, b, BACK + 0.01), Vec3::X * (w / nu as f32), Vec3::Y * (h / nv as f32), (nu, nv), |_| Vec3::Z, |i, j| {
                        let g = (dirt(i, j) * 12.0).round() / 12.0;
                        Some(rgb(g * 1.02, g * 1.05, g * 0.94))
                    });
                }
            }
        }
    }
    k.cube(o, [x0 + w - 0.03, y0, BACK - 0.02], [x0 + w + 0.03, y1, BACK + 0.07], wood);
    k.cube(o, [x0 + 2.0 * w - 0.03, y0, BACK - 0.02], [x0 + 2.0 * w + 0.03, y1, BACK + 0.07], wood);
    k.cube(o, [x0, y0 + h - 0.03, BACK - 0.02], [x1, y0 + h + 0.03, BACK + 0.07], wood);
    for (y, turn) in [(2.75, 0.2), (3.75, -0.13)] {
        let s = Spot::new(v((x0 + x1) * 0.5, y, BACK + 0.14), 0.0).tilted(Quat::from_rotation_z(turn));
        k.cube(s, [-1.75, -0.13, 0.0], [1.7, 0.13, 0.06], rgb(0.45, 0.35, 0.24));
        for x in [-1.6, 1.55] {
            k.cube(s, [x, -0.03, 0.06], [x + 0.06, 0.03, 0.09], iron);
        }
    }
    // le jour qui en tombe, plein de poussière
    for (a, b, p) in [(x0 + 0.1, x0 + w, 0.07), (x0 + w, x0 + 2.0 * w, 0.13), (x0 + 2.0 * w, x1 - 0.1, 0.04)] {
        let (c, z) = (rgb(0.85, 0.9, 0.8).extend(p), rgb(0.85, 0.9, 0.8).extend(0.0));
        for (y, q) in [(y1 - 0.1, 1.0), (y0 + h, 0.7)] {
            let c = c * Vec4::new(1.0, 1.0, 1.0, q);
            k.glow.quad([v(a, y, BACK + 0.2), v(b, y, BACK + 0.2), v(b + 2.3, 0.1, -2.6), v(a + 1.6, 0.1, -2.6)], [c, c, z, z]);
        }
    }

    // ── à gauche : barils, pneus, seau ──
    let stave = |salt: i32, paint: Vec3| {
        move |y: i32, a: i32| {
            if y == 0 || y == 5 || y == 9 { iron } else if dice(a, y, salt) > 0.62 { rust[(dice(a, y, salt + 1) * 3.99) as usize] } else { paint }
        }
    };
    drum(k, Spot::new(v(-6.6, 0.0, -5.3), 0.3), 0.46, 1.3, 0.13, false, stave(1, rgb(0.16, 0.25, 0.36)));
    drum(k, Spot::new(v(-5.55, 0.0, -5.6), 1.1), 0.46, 1.3, 0.13, false, stave(2, rgb(0.45, 0.13, 0.09)));
    drum(k, Spot::new(v(-6.3, 1.3, -5.45), 0.6), 0.3, 0.45, 0.1, true, |y, a| if dice(a, y, 8) > 0.6 { rust[1] } else { grey });
    // (celui-là est couché)
    drum(k, Spot::new(v(-6.9, 0.46, -3.6), 0.5).tilted(Quat::from_rotation_x(FRAC_PI_2)), 0.46, 1.3, 0.13, false, stave(3, rgb(0.5, 0.42, 0.14)));
    let tread = |y: i32, a: i32| if (y + a) % 3 == 0 { rgb(0.13, 0.12, 0.115) } else { rgb(0.085, 0.08, 0.075) };
    for (n, (x, y, z)) in [(-3.5, 0.0, -5.55), (-3.42, 0.3, -5.5), (-3.55, 0.6, -5.6)].into_iter().enumerate() {
        drum(k, Spot::new(v(x, y, z), n as f32 * 0.7), 0.5, 0.28, 0.1, true, tread);
    }
    drum(k, Spot::new(v(-4.45, 0.5, -5.9), 0.2).tilted(Quat::from_rotation_x(1.25)), 0.5, 0.28, 0.1, true, tread);
    drum(k, Spot::new(v(-4.75, 0.0, -3.9), 0.0), 0.27, 0.42, 0.09, true, |y, a| if dice(a, y, 12) > 0.75 { rust[2] } else { rgb(0.5, 0.52, 0.5) });

    // ── à droite : l'épave sur ses parpaings, à moitié bâchée ──
    let s = Spot::new(v(4.75, 0.28, -4.55), PI + 0.3);
    street_car(k, s, 0, rgb(0.42, 0.2, 0.11), false);
    for (n, (x, z)) in [(-1.3, -0.6), (-1.3, 0.6), (1.3, -0.6), (1.3, 0.6)].into_iter().enumerate() {
        k.cube(s, [x - 0.3, -0.28, z - 0.17], [x + 0.3, 0.1, z + 0.17], rgb(0.45, 0.44, 0.42) * if n % 2 == 0 { 1.0 } else { 0.85 });
        k.cube(s, [x - 0.31, 0.36, z * 1.5 - 0.02], [x + 0.31, 0.78, z * 1.5 + 0.02], dark);
    }
    for n in 0..26 {
        // (plaques de rouille et de vieille peinture)
        let (x, y, z) = (dice(n, 1, 71) * 3.8 - 1.95, 0.4 + dice(n, 2, 71) * 0.5, if n % 3 == 0 { 0.905 } else { -0.905 });
        let r = 0.08 + dice(n, 3, 71) * 0.16;
        k.cube(s, [x - r, y - r * 0.6, z - 0.01], [x + r, y + r * 0.6, z + 0.01], [rust[2], rust[0], rgb(0.5, 0.52, 0.45)][n as usize % 3]);
    }
    // (la bâche bleue, en marches)
    for (a, b, y) in [(-2.2, -1.3, 1.02), (-1.45, 0.1, 1.53)] {
        k.cube(s, [a, y, -0.98], [b, y + 0.05, 0.98], rgb(0.13, 0.25, 0.42));
        for z in [-0.98, 0.94] {
            for q in 0..4 {
                let (p, l) = (a + (b - a) * q as f32 / 4.0, 0.25 + dice(q, (y * 9.0) as i32, 5) * 0.4);
                k.cube(s, [p, y - l, z], [p + (b - a) / 4.0, y + 0.05, z + 0.04], rgb(0.11, 0.21, 0.36));
            }
        }
    }
    // étagère de fer penchée, pots de peinture et bidons
    let s = Spot::new(v(3.35, 0.0, -5.85), 0.0).tilted(Quat::from_rotation_z(-0.035));
    for x in [-0.95, 0.95] {
        for z in [-0.28, 0.28] {
            k.cube(s, [x - 0.04, 0.0, z - 0.04], [x + 0.04, 3.0, z + 0.04], iron);
        }
    }
    for (n, y) in [0.5, 1.3, 2.1, 2.9].into_iter().enumerate() {
        k.cube(s, [-0.98, y, -0.32], [0.98, y + 0.05, 0.32], iron * 1.25);
        for q in 0..5 {
            let c = dice(n as i32, q, 23);
            if c < 0.22 {
                continue;
            }
            let (x, r, h) = (-0.75 + q as f32 * 0.37, 0.1 + c * 0.06, 0.2 + dice(q, n as i32, 24) * 0.28);
            let paint = [rgb(0.5, 0.14, 0.1), rgb(0.2, 0.3, 0.4), rgb(0.55, 0.45, 0.16), rgb(0.42, 0.41, 0.38), rgb(0.2, 0.3, 0.18)][(c * 97.0) as usize % 5];
            k.cube(s, [x - r, y + 0.05, -r], [x + r, y + 0.05 + h, r], paint);
            k.cube(s, [x - r * 1.05, y + 0.05 + h * 0.35, -r * 1.05], [x + r * 1.05, y + 0.05 + h * 0.65, r * 1.05], rgb(0.6, 0.57, 0.48) * (0.6 + 0.4 * c));
        }
    }
    // planches et tuyaux appuyés au mur
    for (n, (x, lean)) in [(1.5, 0.12), (1.85, 0.09), (2.05, 0.15), (-1.9, -0.1), (-2.15, -0.14)].into_iter().enumerate() {
        let s = Spot::new(v(x, 0.0, BACK + 0.55), 0.0).tilted(Quat::from_rotation_x(-0.13) * Quat::from_rotation_z(lean));
        k.cube(s, [-0.09, 0.0, -0.03], [0.09, 2.3 + n as f32 * 0.22, 0.03], if n % 2 == 0 { wood } else { rust[1] });
    }
    // herbes dans les fissures, papiers et boulons
    for n in 0..34 {
        let (x, z) = (dice(n, 1, 90) * 15.0 - 7.5, if n % 2 == 0 { BACK + 0.25 + dice(n, 2, 90) * 0.5 } else { dice(n, 2, 90) * 11.0 - 5.0 });
        if v(x, 0.0, z).length() < 3.8 {
            continue;
        }
        let h = 0.1 + dice(n, 3, 90) * 0.28;
        if n % 4 == 3 {
            k.cube(Spot::new(v(x, 0.0, z), n as f32), [-0.12, 0.0, -0.09], [0.12, 0.015, 0.09], rgb(0.6, 0.57, 0.48));
        } else {
            for q in 0..3 {
                k.cube(Spot::new(v(x + q as f32 * 0.07, 0.0, z), n as f32 + q as f32).tilted(Quat::from_rotation_x(q as f32 * 0.25 - 0.25)), [-0.02, 0.0, -0.02], [0.02, h, 0.02], rgb(0.2, 0.32 + 0.1 * dice(n, q, 91), 0.12));
            }
        }
    }

    // ── le plafond : tôles, poutres, un trou, des fils et des toiles ──
    sheet(&mut st.top, v(-8.1, TOP, BACK), Vec3::X * 0.3, Vec3::Z * 0.3, (54, 56), |i| v(wave(i), -1.0, 0.0), |i, j| {
        let p = Vec2::new(i as f32, j as f32) * 0.3;
        let hole = (p - Vec2::new(12.0, 3.4)).length() + noise(p, 0.7, 6) * 0.9;
        (hole > 1.25).then(|| if noise(p, 1.5, 17) > 0.45 { rust[(dice(i, j, 18) * 3.99) as usize] * 0.6 } else { old[1] * 0.5 })
    });
    st.top_flat.quad([v(2.0, TOP + 0.6, -5.0), v(6.0, TOP + 0.6, -5.0), v(6.0, TOP + 0.6, -0.5), v(2.0, TOP + 0.6, -0.5)], [rgb(0.7, 0.75, 0.75).extend(1.0); 4]);
    for z in [-5.0, -2.2, 0.6, 3.4] {
        st.top.cube(v(-8.0, TOP - 0.3, z - 0.1), v(8.0, TOP - 0.02, z + 0.1), iron * 0.8);
    }
    for (a, b, sag) in [(v(-7.5, 5.0, -5.6), v(-1.0, 4.9, -5.2), 0.7), (v(-1.0, 4.9, -5.2), v(5.6, 5.0, -5.8), 0.9), (v(-6.8, 4.9, -2.2), v(-4.0, 4.9, -5.0), 0.5)] {
        let p = |t: f32| a.lerp(b, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t);
        for q in 0..10 {
            line(&mut st.top, p(q as f32 * 0.1), p((q + 1) as f32 * 0.1), 0.035, dark);
        }
    }
    // toiles d'araignée dans les coins
    let web = rgb(0.8, 0.82, 0.8);
    for (c, a, b) in [(v(-7.95, 5.1, BACK + 0.1), v(1.7, 0.0, 0.0), v(0.0, -1.5, 0.0)), (v(7.95, 5.1, BACK + 0.1), v(-1.7, 0.0, 0.0), v(0.0, -1.5, 0.0)), (v(-5.8, 5.0, BACK + 0.22), v(1.2, 0.0, 0.0), v(0.0, -1.0, 0.0))] {
        let ray = |n: i32| (a * (n as f32 / 4.0 * FRAC_PI_2).cos() + b * (n as f32 / 4.0 * FRAC_PI_2).sin()) * (0.85 + 0.15 * dice(n, 3, 41));
        let thread = |s: &mut Shape, p: Vec3, q: Vec3| {
            let side = (q - p).cross(Vec3::Z).normalize() * 0.008;
            s.quad([p - side, q - side, q + side, p + side], [web.extend(0.22); 4]);
        };
        for n in 0..=4 {
            thread(&mut st.kit.glow, c, c + ray(n));
            for r in [0.35, 0.6, 0.85].into_iter().filter(|_| n < 4) {
                thread(&mut st.kit.glow, c + ray(n) * r, c + ray(n + 1) * r);
            }
        }
    }

    // ── l'enseigne : deux lettres mortes, une qui grésille ──
    let k = &mut st.kit;
    k.cube(o, [-2.35, 2.95, BACK + 0.1], [2.75, 4.2, BACK + 0.2], rgb(0.12, 0.1, 0.09));
    let hot = rgb(1.0, 0.36, 0.16);
    let letter = |k: &mut Kit, n: usize, lit: bool| {
        let tilt = if n == 4 { 0.32 } else { 0.0 };
        let s = Spot::new(v(-1.75 + n as f32 * 0.78, 3.58 - tilt * 0.5, BACK + 0.28), 0.0).tilted(Quat::from_rotation_z(tilt));
        for c in booth::letters(&"GARAGE"[n..=n]).keys() {
            // (allumée : un rien plus grosse, elle recouvre l'éteinte)
            let (x, y, r) = (c.x as f32 * 0.115, (c.y as f32 - 3.0) * 0.125, if lit { 0.003 } else { 0.0 });
            let (lo, hi) = ([x - 0.045 - r, y - 0.063 - r, 0.0], [x + 0.045 + r, y + 0.063 + r, 0.07 + r]);
            if lit { k.light(s, lo, hi, hot) } else { k.cube(s, lo, hi, rgb(0.24, 0.13, 0.11)) }
        }
        if lit {
            k.glow.halo(s.p(0.0, 0.0, 0.12), Vec3::X * 0.8, Vec3::Y * 0.8, hot, 0.2);
        }
    };
    for n in 0..6 {
        letter(k, n, !matches!(n, 1 | 2 | 4));
    }
    st.mover(Act::Flicker, Vec3::ZERO, |k| letter(k, 2, true));

    // ── ce qui bouge ──
    st.mover(Act::Drip, v(-4.75, 4.9, -3.9), |k| k.cube(Spot::new(Vec3::ZERO, 0.0), [-0.025, -0.05, -0.025], [0.025, 0.05, 0.025], rgb(0.6, 0.7, 0.72)));
    st.mover(Act::Rat, v(0.0, 0.0, -4.95), |k| {
        let (o, fur) = (Spot::new(Vec3::ZERO, 0.0), rgb(0.27, 0.24, 0.22));
        k.cube(o, [-0.24, 0.05, -0.1], [0.16, 0.24, 0.1], fur);
        k.cube(o, [0.16, 0.08, -0.07], [0.34, 0.21, 0.07], fur * 1.15);
        k.cube(o, [0.34, 0.09, -0.03], [0.39, 0.14, 0.03], rgb(0.75, 0.45, 0.42));
        for z in [-0.08, 0.05] {
            k.cube(o, [0.14, 0.21, z], [0.2, 0.29, z + 0.04], rgb(0.62, 0.38, 0.36));
        }
        k.cube(o, [-0.62, 0.1, -0.015], [-0.24, 0.13, 0.015], rgb(0.62, 0.38, 0.36));
    });
    st.mover(Act::Swing, v(3.1, TOP - 0.3, -2.2), |k| {
        let o = Spot::new(Vec3::ZERO, 0.0);
        k.cube(o, [-0.012, -1.0, -0.012], [0.012, 0.0, 0.012], dark);
        k.cube(o, [-0.05, -1.1, -0.05], [0.05, -0.98, 0.05], rgb(0.3, 0.26, 0.2));
        k.light(o, [-0.07, -1.26, -0.07], [0.07, -1.1, 0.07], rgb(1.0, 0.82, 0.5));
        k.glow.halo(v(0.0, -1.18, 0.08), Vec3::X * 0.75, Vec3::Y * 0.75, rgb(1.0, 0.75, 0.4), 0.35);
    });
}

// ───────────────────── Le garage de banlieue américaine ─────────────────────

/// Une maison d'en face : couleur des murs et du toit, une fenêtre éclairée
fn house(st: &mut Stage, at: Vec3, wall: Vec3, roof: Vec3, door: Vec3, mirror: f32) {
    let s = Spot::new(at, 0.0);
    let (white, glass) = (rgb(0.93, 0.93, 0.9), rgb(0.3, 0.42, 0.5));
    let mut put = |lo: [f32; 3], hi: [f32; 3], c: Vec3| {
        let (a, b) = (v(lo[0] * mirror, lo[1], lo[2]), v(hi[0] * mirror, hi[1], hi[2]));
        st.shell.cube(s.at + a.min(b), s.at + a.max(b), c);
    };
    // (bardage : une planche sur deux un peu plus sombre)
    for y in 0..13 {
        let y = y as f32 * 0.3;
        put([-5.0, y, -6.0], [5.0, y + 0.3, 0.0 - (y / 0.3) % 2.0 * 0.03], wall * if (y / 0.3).round() as i32 % 2 == 0 { 1.0 } else { 0.92 });
    }
    // toit à deux pentes, face à la rue, en marches de bardeaux
    for n in 0..9 {
        let f = n as f32;
        put([-5.6, 3.9 + f * 0.27, -6.4 + f * 0.38], [5.6, 4.17 + f * 0.27, 0.5 - f * 0.38], roof * if n % 2 == 0 { 1.0 } else { 0.86 });
    }
    // garage accolé, avant-toit sur la porte
    put([5.0, 0.0, -5.0], [9.4, 2.9, 0.6], wall * 0.97);
    for n in 0..5 {
        let f = n as f32;
        put([4.8, 2.9 + f * 0.25, -5.2 + f * 0.5], [9.6, 3.15 + f * 0.25, 0.9 - f * 0.5], roof * if n % 2 == 0 { 0.95 } else { 0.84 });
    }
    put([5.6, 0.0, 0.58], [8.8, 2.3, 0.64], white);
    for y in 1..4 {
        put([5.6, y as f32 * 0.57, 0.63], [8.8, y as f32 * 0.57 + 0.05, 0.66], white * 0.75);
    }
    put([-0.9, 0.0, 0.0], [0.5, 2.5, 0.08], white);
    put([-0.7, 0.0, 0.06], [0.3, 2.3, 0.12], door);
    put([-2.0, 2.75, 0.0], [1.6, 2.95, 1.5], white);
    for x in [-1.9, 1.35] {
        put([x, 0.0, 1.25], [x + 0.18, 2.75, 1.43], white);
    }
    put([-2.0, 0.0, 0.0], [1.6, 0.25, 1.5], rgb(0.6, 0.58, 0.55));
    for (x, y) in [(-4.3, 1.1), (2.3, 1.1)] {
        put([x, y - 0.1, 0.0], [x + 1.9, y + 1.45, 0.07], white);
        for q in 0..2 {
            let a = x + 0.12 + q as f32 * 0.87;
            put([a, y, 0.05], [a + 0.79, y + 1.35, 0.1], glass);
        }
        for side in [x - 0.42, x + 1.95] {
            put([side, y - 0.05, 0.0], [side + 0.37, y + 1.4, 0.08], door);
        }
    }
    put([3.0, 5.0, -3.4], [3.9, 7.2, -2.5], rgb(0.55, 0.28, 0.22));
    for q in 0..7 {
        // (buissons)
        let x = -4.8 + q as f32 * 0.42 + if q > 3 { 4.2 } else { 0.0 };
        put([x, 0.0, 0.25], [x + 0.4, 0.55 + dice(q, 4, 9) * 0.3, 0.85], rgb(0.18, 0.4 + dice(q, 5, 9) * 0.08, 0.16));
    }
}

fn suburb(st: &mut Stage) {
    const BACK: f32 = -6.0;
    /// Porte ouverte : demi-largeur et hauteur
    const DOOR: (f32, f32) = (4.3, 3.95);
    let o = Spot::new(Vec3::ZERO, 0.0);
    let (white, cream, steel, dark, wood) = (rgb(0.9, 0.9, 0.87), rgb(0.83, 0.79, 0.7), rgb(0.62, 0.64, 0.67), rgb(0.1, 0.1, 0.11), rgb(0.66, 0.47, 0.3));

    // ── dehors : ciel, nuages, pelouse, allée, rue ──
    fade(&mut st.flat, v(-160.0, -12.0, -120.0), Vec3::X * 320.0, Vec3::Y * 90.0, Vec3::Z, &[(0.0, rgb(0.78, 0.9, 0.97)), (0.18, rgb(0.72, 0.87, 0.98)), (0.45, rgb(0.42, 0.7, 0.95)), (1.0, rgb(0.2, 0.5, 0.88))]);
    for (n, (x, y, r)) in [(-30.0, 21.0, 5.0), (9.0, 26.0, 6.5), (38.0, 19.0, 4.5), (-8.0, 17.0, 3.0), (-62.0, 25.0, 6.0)].into_iter().enumerate() {
        for q in 0..6 {
            let (dx, h) = ((q as f32 - 2.5) * r * 0.55, r * (0.35 + 0.35 * dice(n as i32, q, 61)));
            st.flat.cube(v(x + dx - r * 0.45, y - r * 0.15, -112.0 + q as f32 * 0.3), v(x + dx + r * 0.45, y + h, -110.0 + q as f32 * 0.3), rgb(0.98, 0.99, 1.0));
        }
    }
    let lawn = |i: i32, j: i32| {
        // (tondue en bandes)
        let base = if i.div_euclid(3) % 2 == 0 { rgb(0.3, 0.56, 0.2) } else { rgb(0.36, 0.63, 0.24) };
        if dice(i, j, 33) > 0.93 { rgb(0.42, 0.68, 0.3) } else { base }
    };
    sheet(&mut st.shell, v(-40.0, -0.02, -16.0), Vec3::X * 0.5, Vec3::Z * 0.5, (160, 20), |_| Vec3::Y, |i, j| (!(73..87).contains(&i)).then(|| lawn(i, j)));
    sheet(&mut st.shell, v(-3.5, 0.0, -16.0), Vec3::X * 7.0 / 4.0, Vec3::Z * 2.0, (4, 5), |_| Vec3::Y, |i, j| Some(if (i / 2 + j) % 2 == 0 { rgb(0.72, 0.71, 0.68) } else { rgb(0.68, 0.67, 0.645) }));
    for j in 1..5 {
        st.shell.cube(v(-3.5, 0.0, -16.03 + j as f32 * 2.0), v(3.5, 0.006, -15.97 + j as f32 * 2.0), rgb(0.5, 0.49, 0.47));
    }
    for (z0, z1, c) in [(-18.0, -16.0, rgb(0.76, 0.75, 0.72)), (-27.0, -18.0, rgb(0.27, 0.28, 0.3)), (-29.0, -27.0, rgb(0.76, 0.75, 0.72)), (-120.0, -29.0, rgb(0.33, 0.6, 0.22))] {
        st.shell.quad([v(-90.0, 0.0, z1), v(90.0, 0.0, z1), v(90.0, 0.0, z0), v(-90.0, 0.0, z0)], [c.extend(1.0); 4]);
    }
    for n in -14..14 {
        st.shell.cube(v(n as f32 * 4.0, 0.0, -22.6), v(n as f32 * 4.0 + 2.2, 0.012, -22.4), rgb(0.95, 0.75, 0.2));
    }
    // les maisons d'en face, leurs arbres, une barrière blanche
    house(st, v(-0.6, 0.0, -37.0), rgb(0.55, 0.7, 0.8), rgb(0.3, 0.31, 0.36), rgb(0.72, 0.18, 0.16), 1.0);
    house(st, v(-24.0, 0.0, -38.0), rgb(0.94, 0.85, 0.6), rgb(0.42, 0.27, 0.22), rgb(0.2, 0.35, 0.3), -1.0);
    house(st, v(24.0, 0.0, -38.0), rgb(0.72, 0.8, 0.66), rgb(0.33, 0.29, 0.28), rgb(0.9, 0.62, 0.2), 1.0);
    for (n, (x, z, h)) in [(-11.0, -33.0, 5.2), (13.5, -34.0, 6.0), (-15.0, -46.0, 8.5), (3.0, -50.0, 9.0), (17.0, -48.0, 8.0), (-34.0, -44.0, 9.0), (36.0, -46.0, 8.6)].into_iter().enumerate() {
        st.kit.cube(Spot::new(v(x, 0.0, z), 0.0), [-0.25, 0.0, -0.25], [0.25, h * 0.5, 0.25], rgb(0.38, 0.27, 0.18));
        st.kit.ball(Spot::new(v(x, h * 0.72, z), 0.0), Vec3::splat(h * 0.36), 0.5, |p| rgb(0.2, 0.44, 0.17) * (0.8 + 0.5 * dice((p.x * 2.0) as i32 + n as i32 * 31, (p.y * 2.0) as i32, (p.z * 2.0) as i32)));
    }
    for n in 0..44 {
        let x = -44.0 + n as f32 * 2.0;
        if (-3.0..12.0).contains(&x) {
            continue;
        }
        for q in 0..5 {
            let x = x + q as f32 * 0.4;
            st.shell.cube(v(x, 0.0, -29.6), v(x + 0.2, 1.0, -29.52), white);
        }
        st.shell.cube(v(x, 0.6, -29.66), v(x + 2.0, 0.72, -29.58), white);
    }
    // boîte aux lettres, panier de basket, vélo d'enfant couché
    let k = &mut st.kit;
    let s = Spot::new(v(-4.7, 0.0, -15.3), 0.0);
    k.cube(s, [-0.07, 0.0, -0.07], [0.07, 1.1, 0.07], white);
    k.cube(s, [-0.2, 1.1, -0.35], [0.2, 1.5, 0.35], rgb(0.2, 0.3, 0.5));
    k.cube(s, [0.2, 1.3, -0.1], [0.24, 1.75, 0.08], rgb(0.85, 0.15, 0.12));
    let s = Spot::new(v(3.95, 0.0, -11.2), 0.0);
    k.cube(s, [-0.07, 0.0, -0.07], [0.07, 3.3, 0.07], dark);
    k.cube(s, [-0.07, 3.1, 0.0], [0.07, 3.2, 0.7], dark);
    k.cube(s, [-0.8, 2.75, 0.65], [0.8, 3.75, 0.72], white);
    for (a, b) in [([-0.33, 2.95], [0.33, 3.0]), ([-0.33, 3.35], [0.33, 3.4]), ([-0.33, 2.95], [-0.28, 3.4]), ([0.28, 2.95], [0.33, 3.4])] {
        k.cube(s, [a[0], a[1], 0.72], [b[0], b[1], 0.74], rgb(0.85, 0.2, 0.14));
    }
    for q in 0..8 {
        let (a, b) = (q as f32 / 8.0 * TAU, (q + 1) as f32 / 8.0 * TAU);
        let at = |a: f32, r: f32, y: f32| s.p(a.cos() * r, y, 1.0 + a.sin() * r);
        let orange = rgb(0.95, 0.4, 0.1);
        line(&mut st.shell, at(a, 0.27, 2.92), at(b, 0.27, 2.92), 0.04, orange);
        line(&mut st.shell, at(a, 0.27, 2.9), at(b, 0.17, 2.5), 0.015, white);
        line(&mut st.shell, at(b, 0.27, 2.9), at(a, 0.17, 2.5), 0.015, white);
    }
    k.ball(Spot::new(v(2.9, 0.16, -9.4), 0.4), Vec3::splat(0.17), 0.05, |p| if p.x.abs() < 0.03 || p.y.abs() < 0.03 { dark } else { rgb(0.85, 0.42, 0.14) });
    // le drapeau, sur son mât
    let s = Spot::new(v(-6.35, 0.0, -14.4), 0.0);
    k.cube(s, [-0.05, 0.0, -0.05], [0.05, 4.7, 0.05], white);
    for n in 0..8u8 {
        st.mover(Act::Flag(n), v(-6.3 + n as f32 * 0.25, 3.5, -14.4), |k| {
            let o = Spot::new(Vec3::ZERO, 0.0);
            for r in 0..7 {
                let y = r as f32 * 0.15;
                let c = if n < 3 && r > 2 {
                    if (n as i32 + r) % 2 == 0 { white } else { rgb(0.12, 0.2, 0.45) }
                } else if r % 2 == 0 { rgb(0.78, 0.13, 0.16) } else { white };
                k.cube(o, [0.0, y, -0.015], [0.26, y + 0.15, 0.015], c);
            }
        });
    }

    // ── le garage : murs blancs, porte ouverte rangée sous le plafond ──
    let wall = |c: Vec3, j: i32| if j < 1 { rgb(0.45, 0.45, 0.44) } else { c };
    let h = 21;
    for (a, b) in [(-7.5, -DOOR.0), (DOOR.0, 7.5)] {
        sheet(&mut st.shell, v(a, 0.0, BACK), Vec3::X * (b - a), Vec3::Y * 0.5, (1, h), |_| Vec3::Z, |_, j| Some(wall(cream, j)));
    }
    st.shell.quad([v(-DOOR.0, DOOR.1, BACK), v(DOOR.0, DOOR.1, BACK), v(DOOR.0, h as f32 * 0.5, BACK), v(-DOOR.0, h as f32 * 0.5, BACK)], [cream.extend(1.0); 4]);
    for (x, n) in [(-7.5, Vec3::X), (7.5, Vec3::NEG_X)] {
        sheet(&mut st.shell, v(x, 0.0, BACK), Vec3::Z * 17.0, Vec3::Y * 0.5, (1, h), |_| n, |_, j| Some(wall(cream * 0.93, j)));
    }
    // (l'encadrement)
    st.shell.cube(v(-DOOR.0 - 0.22, 0.0, BACK - 0.25), v(-DOOR.0, DOOR.1 + 0.2, BACK + 0.06), white);
    st.shell.cube(v(DOOR.0, 0.0, BACK - 0.25), v(DOOR.0 + 0.22, DOOR.1 + 0.2, BACK + 0.06), white);
    st.shell.cube(v(-DOOR.0, DOOR.1, BACK - 0.25), v(DOOR.0, DOOR.1 + 0.2, BACK + 0.06), white);
    // sol peint, moucheté, avec un tapis en damier sous la voiture
    sheet(&mut st.floor, v(-7.5, 0.0, BACK), Vec3::X * 0.15, Vec3::Z * 0.15, (100, 110), |_| Vec3::Y, |i, j| {
        let p = Vec2::new(i as f32 * 0.15 - 7.42, j as f32 * 0.15 + BACK + 0.075);
        if p.abs().max_element() < 4.35 {
            let c = (p / 0.45).floor();
            return Some(if (c.x + c.y).rem_euclid(2.0) < 0.5 { rgb(0.86, 0.85, 0.82) } else { rgb(0.13, 0.13, 0.145) });
        }
        let d = dice(i, j, 77);
        Some(if d > 0.95 { rgb(0.75, 0.75, 0.74) } else if d < 0.05 { rgb(0.35, 0.36, 0.38) } else { rgb(0.55, 0.56, 0.575) })
    });

    // ── à gauche : l'établi et le mur d'outils ──
    let k = &mut st.kit;
    k.cube(o, [-7.45, 1.35, BACK], [-4.75, 3.35, BACK + 0.05], rgb(0.72, 0.56, 0.38));
    for i in 0..13 {
        for j in 0..9 {
            let (x, y) = (-7.3 + i as f32 * 0.2, 1.5 + j as f32 * 0.21);
            k.cube(o, [x, y, BACK + 0.04], [x + 0.03, y + 0.03, BACK + 0.055], rgb(0.38, 0.28, 0.18));
        }
    }
    let z = BACK + 0.06;
    let (red, blue, yellow, green) = (rgb(0.8, 0.16, 0.13), rgb(0.16, 0.36, 0.7), rgb(0.95, 0.72, 0.16), rgb(0.22, 0.5, 0.26));
    // marteau, scie, clés de plus en plus petites, tournevis, ruban, équerre
    k.cube(o, [-7.1, 2.1, z], [-7.02, 2.85, z + 0.05], wood * 0.8);
    k.cube(o, [-7.24, 2.8, z], [-6.88, 2.95, z + 0.07], steel);
    for q in 0..6 {
        k.cube(o, [-6.7 + q as f32 * 0.12, 2.75 + q as f32 * 0.012, z], [-6.58 + q as f32 * 0.12, 3.02 - q as f32 * 0.02, z + 0.02], steel * 1.15);
    }
    k.cube(o, [-6.02, 2.72, z], [-5.78, 3.06, z + 0.05], red);
    for q in 0..6 {
        let (x, l) = (-6.65 + q as f32 * 0.17, 0.62 - q as f32 * 0.07);
        k.cube(o, [x, 2.55 - l, z], [x + 0.045, 2.55, z + 0.03], steel);
        k.cube(o, [x - 0.03, 2.47, z], [x + 0.075, 2.58, z + 0.035], steel);
    }
    for (q, c) in [red, blue, yellow, green, red].into_iter().enumerate() {
        let x = -5.5 + q as f32 * 0.14;
        k.cube(o, [x, 2.75, z], [x + 0.08, 2.98, z + 0.06], c);
        k.cube(o, [x + 0.025, 2.45, z], [x + 0.055, 2.75, z + 0.03], steel);
    }
    k.cube(o, [-5.45, 1.9, z], [-5.05, 2.3, z + 0.06], yellow);
    k.cube(o, [-5.33, 2.02, z + 0.05], [-5.17, 2.18, z + 0.075], dark);
    let s = Spot::new(v(-6.05, 0.0, BACK + 0.55), 0.0);
    k.cube(s, [-1.35, 0.92, -0.5], [1.35, 1.02, 0.45], wood);
    for x in [-1.25, 1.13] {
        for z in [-0.4, 0.3] {
            k.cube(s, [x, 0.0, z], [x + 0.12, 0.92, z + 0.12], wood * 0.8);
        }
    }
    // (la servante rouge à tiroirs dessous, et sur l'établi : étau, radio, pots, perceuse)
    k.cube(s, [-0.95, 0.06, -0.35], [0.25, 0.86, 0.35], red);
    for q in 0..4 {
        let y = 0.14 + q as f32 * 0.19;
        k.cube(s, [-0.88, y, 0.34], [0.18, y + 0.14, 0.37], red * 0.8);
        k.cube(s, [-0.6, y + 0.06, 0.36], [-0.1, y + 0.09, 0.4], steel * 1.2);
    }
    k.cube(s, [-1.15, 1.02, -0.1], [-0.8, 1.3, 0.3], blue);
    k.cube(s, [-1.05, 1.24, 0.28], [-0.9, 1.34, 0.42], steel);
    k.cube(s, [-0.45, 1.02, -0.3], [0.15, 1.36, 0.0], rgb(0.3, 0.55, 0.52));
    for x in [-0.4, -0.02] {
        k.cube(s, [x, 1.08, 0.0], [x + 0.14, 1.26, 0.02], dark);
    }
    k.cube(s, [0.1, 1.36, -0.2], [0.12, 1.8, -0.18], steel);
    for (q, c) in [white, green, yellow].into_iter().enumerate() {
        k.cube(s, [0.45 + q as f32 * 0.27, 1.02, -0.3], [0.67 + q as f32 * 0.27, 1.3, -0.08], c);
        k.cube(s, [0.44 + q as f32 * 0.27, 1.27, -0.31], [0.68 + q as f32 * 0.27, 1.31, -0.07], steel);
    }

    // ── à droite : le frigo de papa, l'étagère à cartons ──
    let s = Spot::new(v(5.35, 0.0, BACK + 0.5), 0.0);
    let mint = rgb(0.5, 0.78, 0.7);
    k.cube(s, [-0.55, 0.08, -0.45], [0.55, 2.35, 0.35], mint);
    k.cube(s, [-0.5, 0.14, 0.35], [0.5, 1.55, 0.42], mint * 1.08);
    k.cube(s, [-0.5, 1.6, 0.35], [0.5, 2.3, 0.42], mint * 1.08);
    for y in [1.1, 1.68] {
        k.cube(s, [-0.42, y, 0.42], [-0.36, y + 0.36, 0.49], steel * 1.25);
    }
    // (aimants, dessin d'enfant)
    k.cube(s, [0.0, 0.85, 0.42], [0.38, 1.35, 0.43], white);
    k.cube(s, [0.08, 0.95, 0.43], [0.3, 1.1, 0.435], green);
    k.cube(s, [0.14, 1.1, 0.43], [0.26, 1.22, 0.435], red);
    k.cube(s, [0.28, 1.24, 0.43], [0.35, 1.31, 0.435], yellow);
    for (x, y, c) in [(-0.15, 1.95, red), (0.12, 2.1, blue), (0.3, 1.85, yellow)] {
        k.cube(s, [x, y, 0.42], [x + 0.1, y + 0.08, 0.45], c);
    }
    k.cube(s, [-0.4, 2.35, -0.35], [0.3, 2.75, 0.2], rgb(0.75, 0.6, 0.42));
    let s = Spot::new(v(6.75, 0.0, BACK + 0.45), 0.0);
    for x in [-0.7, 0.64] {
        for z in [-0.35, 0.3] {
            k.cube(s, [x, 0.0, z], [x + 0.06, 3.2, z + 0.06], steel * 0.9);
        }
    }
    for (n, y) in [0.2, 1.15, 2.1, 3.05].into_iter().enumerate() {
        k.cube(s, [-0.72, y, -0.38], [0.72, y + 0.05, 0.38], steel);
        for q in 0..2 {
            let (d, x) = (dice(n as i32, q, 51), -0.66 + q as f32 * 0.68);
            let (hh, c) = (0.45 + d * 0.3, [rgb(0.76, 0.6, 0.42), rgb(0.72, 0.56, 0.38), green * 1.2, rgb(0.35, 0.55, 0.8)][(d * 57.0) as usize % 4]);
            k.cube(s, [x, y + 0.05, -0.32], [x + 0.6, y + 0.05 + hh, 0.32], c);
            k.cube(s, [x + 0.24, y + 0.05, -0.33], [x + 0.36, y + 0.055 + hh, 0.33], rgb(0.88, 0.8, 0.62));
        }
    }
    // tondeuse, cannes de golf, glacière
    let s = Spot::new(v(6.55, 0.0, -3.7), -0.5);
    k.cube(s, [-0.42, 0.12, -0.5], [0.42, 0.42, 0.5], red);
    k.cube(s, [-0.2, 0.42, -0.25], [0.2, 0.72, 0.2], dark);
    for (x, z) in [(-0.48, -0.42), (0.36, -0.42), (-0.48, 0.3), (0.36, 0.3)] {
        k.cube(s, [x, 0.0, z - 0.1], [x + 0.12, 0.3, z + 0.2], dark);
    }
    for x in [-0.32, 0.28] {
        k.cube(s.moved(x, 0.3, 0.45).tilted(Quat::from_rotation_x(0.6)), [0.0, 0.0, 0.0], [0.04, 1.15, 0.04], steel);
    }
    let bar = s.moved(0.0, 0.3, 0.45).tilted(Quat::from_rotation_x(0.6));
    k.cube(bar, [-0.32, 1.12, 0.0], [0.32, 1.17, 0.05], dark);
    let s = Spot::new(v(-6.6, 0.0, -3.6), 0.35);
    k.cube(s, [-0.45, 0.0, -0.3], [0.45, 0.5, 0.3], blue);
    k.cube(s, [-0.47, 0.5, -0.32], [0.47, 0.62, 0.32], white);
    // vélo rouge accroché au mur de droite, planche de surf à gauche
    for (z, y) in [(-4.9, 2.6), (-3.65, 2.6)] {
        for q in 0..12 {
            let (a, b) = (q as f32 / 12.0 * TAU, (q + 1) as f32 / 12.0 * TAU);
            let at = |a: f32| v(7.3, y + a.sin() * 0.42, z + a.cos() * 0.42);
            line(&mut st.shell, at(a), at(b), 0.06, dark);
        }
    }
    let f = |z: f32, y: f32| v(7.3, y, z);
    for (a, b) in [(f(-4.9, 2.6), f(-4.6, 3.1)), (f(-4.6, 3.1), f(-3.85, 3.05)), (f(-4.35, 2.5), f(-3.85, 3.05)), (f(-4.6, 3.1), f(-4.35, 2.5)), (f(-4.9, 2.6), f(-4.35, 2.5)), (f(-3.85, 3.05), f(-3.65, 2.6)), (f(-3.85, 3.05), f(-3.95, 3.3))] {
        line(&mut st.shell, a, b, 0.06, red);
    }
    for q in 0..14 {
        let t = q as f32 / 13.0;
        let w = 0.3 * (1.0 - (t * 2.0 - 1.0).powi(4)).max(0.0).sqrt();
        let c = if (5..7).contains(&q) || q == 8 { red } else { rgb(0.97, 0.85, 0.5) };
        st.kit.cube(o, [-7.42, 1.2 + q as f32 * 0.17, -4.2 - w], [-7.34, 1.37 + q as f32 * 0.17, -4.2 + w], c);
    }

    // guirlande restée depuis Noël, au-dessus de la porte
    let bulbs = [rgb(1.0, 0.25, 0.2), rgb(1.0, 0.8, 0.25), rgb(0.3, 0.9, 0.4), rgb(0.35, 0.6, 1.0)];
    for n in 0..33 {
        let t = n as f32 / 32.0;
        let y = DOOR.1 + 0.42 - 0.16 * (1.0 - ((t * 4.0).fract() * 2.0 - 1.0).powi(2));
        let x = -DOOR.0 + t * DOOR.0 * 2.0;
        st.kit.light(o, [x - 0.03, y - 0.05, BACK + 0.08], [x + 0.03, y + 0.05, BACK + 0.14], bulbs[n % 4]);
        st.shell.cube(v(x, y + 0.05, BACK + 0.07), v(x + DOOR.0 / 16.0, y + 0.065, BACK + 0.09), rgb(0.12, 0.25, 0.14));
    }

    // ── le plafond : la porte rentrée sur ses rails, le moteur, deux tubes ──
    // (sans éclairage : le soleil n'atteint pas un plafond, il serait noir)
    let paint = |a: f32| rgb(0.74 * a, 0.72 * a, 0.67 * a);
    ceiling(&mut st.top_flat, (7.5, BACK, 11.0), paint(1.0), paint(0.72));
    for n in 0..4 {
        let z = BACK + 0.7 + n as f32 * 1.0;
        st.top_flat.cube(v(-DOOR.0, 4.42, z), v(DOOR.0, 4.5, z + 0.94), rgb(0.7, 0.7, 0.68));
        for q in 0..4 {
            let x = -DOOR.0 + 0.25 + q as f32 * 2.12;
            st.top_flat.cube(v(x, 4.4, z + 0.18), v(x + 1.75, 4.43, z + 0.76), rgb(0.63, 0.63, 0.61));
        }
    }
    for x in [-DOOR.0 - 0.1, DOOR.0 + 0.04] {
        st.top.cube(v(x, 4.35, BACK + 0.3), v(x + 0.06, 4.5, 2.0), steel);
    }
    st.top.cube(v(-0.04, 4.6, BACK + 0.2), v(0.04, 4.68, 1.0), steel);
    st.top.cube(v(-0.35, 4.55, -0.2), v(0.35, 4.85, 0.7), rgb(0.35, 0.36, 0.38));
    for x in [-5.9, 5.9] {
        st.top.cube(v(x - 0.25, 5.02, -5.0), v(x + 0.25, 5.18, -2.0), white);
        st.top_flat.cube(v(x - 0.16, 4.98, -4.9), v(x + 0.16, 5.03, -2.1), rgb(1.0, 0.98, 0.9));
    }

    // ── ce qui bouge ──
    for (n, (kind, c, z, way)) in [(0u8, rgb(0.75, 0.16, 0.14), -24.9, 1.0), (1, rgb(0.98, 0.72, 0.12), -20.2, -1.0), (2, rgb(0.2, 0.42, 0.62), -24.9, 1.0), (0, rgb(0.9, 0.9, 0.88), -20.2, -1.0)].into_iter().enumerate() {
        st.mover(Act::Pass(n as u8), v(0.0, 0.0, z), |k| street_car(k, Spot::new(Vec3::ZERO, if way > 0.0 { 0.0 } else { PI }), kind, c, true));
    }
    st.kit.cube(Spot::new(v(-5.6, 0.0, -11.5), 0.0), [-0.06, 0.0, -0.06], [0.06, 0.3, 0.06], green);
    st.mover(Act::Sprinkle, v(-5.6, 0.3, -11.5), |k| {
        for arm in 0..3 {
            let yaw = arm as f32 * TAU / 3.0;
            for q in 1..16 {
                // (le jet part en tournant : il se courbe vers l'arrière)
                let t = q as f32 / 15.0;
                let (r, y) = (t * 2.5, 2.6 * t * (1.0 - t) - 0.28 * t);
                let s = Spot::new(Quat::from_rotation_y(yaw - t * 0.5) * v(r, y, 0.0), yaw);
                let w = 0.025 + 0.02 * dice(q, arm, 3);
                k.light(s, [-w, -w, -w], [w, w, w], rgb(0.75, 0.88, 0.95));
            }
        }
    });
    let s = Spot::new(v(-2.75, 0.0, -8.0), -1.1);
    let (coat, pale) = (rgb(0.78, 0.55, 0.3), rgb(0.93, 0.83, 0.66));
    let k = &mut st.kit;
    k.cube(s, [-0.3, 0.0, -0.18], [0.02, 0.45, 0.18], coat);
    k.cube(s.moved(0.0, 0.1, 0.0).tilted(Quat::from_rotation_z(0.35)), [-0.14, 0.0, -0.15], [0.16, 0.72, 0.15], coat);
    for z in [-0.14, 0.05] {
        k.cube(s, [0.12, 0.0, z], [0.22, 0.45, z + 0.09], coat);
        k.cube(s, [0.12, 0.0, z], [0.3, 0.07, z + 0.09], pale);
    }
    k.cube(s, [-0.16, 0.72, -0.17], [0.2, 1.05, 0.17], coat);
    k.cube(s, [0.2, 0.74, -0.09], [0.4, 0.9, 0.09], pale);
    k.cube(s, [0.38, 0.84, -0.04], [0.43, 0.91, 0.04], dark);
    k.cube(s, [0.24, 0.68, -0.04], [0.38, 0.74, 0.04], rgb(0.9, 0.42, 0.45));
    for z in [-0.21, 0.15] {
        k.cube(s, [-0.1, 0.74, z], [0.06, 1.04, z + 0.06], coat * 0.7);
    }
    for z in [-0.12, 0.07] {
        k.cube(s, [0.19, 0.92, z], [0.21, 0.98, z + 0.05], dark);
    }
    st.moving.push((Act::Wag, Transform::from_translation(s.p(-0.3, 0.12, 0.0)).with_rotation(s.rot), {
        let mut k = Kit::new(Vec2::ZERO);
        k.cube(Spot::new(Vec3::ZERO, 0.0).tilted(Quat::from_rotation_z(-0.5)), [-0.5, -0.05, -0.05], [0.0, 0.05, 0.05], coat);
        k
    }));
}

// ─────────────────────────── Le garage du futur ───────────────────────────

/// Milieu du bras robot de ce côté, et longueurs de ses trois morceaux
const ARM: (Vec3, [f32; 3]) = (Vec3::new(4.75, 0.0, -2.9), [1.15, 1.75, 1.45]);

/// Où se trouve chaque morceau du bras à cet instant : pied, bras, avant-bras, main
fn arm_pose(side: f32, rank: u8, time: f32) -> Transform {
    let t = time * 0.35 + if side > 0.0 { 2.1 } else { 0.0 };
    // (il se penche vers la voiture, passe la main dessus, puis se redresse)
    let reach = 0.5 - 0.5 * (t).cos();
    let turn = 0.45 * (t * 1.7).sin() * reach;
    let base = Quat::from_rotation_y(if side > 0.0 { PI - 0.35 } else { 0.35 } + turn * side);
    let foot = v(ARM.0.x * side, 0.0, ARM.0.z);
    // (angles depuis la verticale, vers la voiture)
    let (a, b) = (-0.35 + 0.55 * reach, 1.15 + 0.75 * reach + 0.12 * (t * 2.3).sin());
    let shoulder = foot + Vec3::Y * ARM.1[0];
    let along = |q: f32| base * Quat::from_rotation_z(-q);
    let elbow = shoulder + along(a) * Vec3::Y * ARM.1[1];
    let wrist = elbow + along(b) * Vec3::Y * ARM.1[2];
    match rank {
        0 => Transform::from_translation(foot).with_rotation(base),
        1 => Transform::from_translation(shoulder).with_rotation(along(a)),
        2 => Transform::from_translation(elbow).with_rotation(along(b)),
        _ => Transform::from_translation(wrist).with_rotation(along(PI - 0.35)),
    }
}

/// Bouffées de vapeur au pied de la fusée
const PUFFS: u8 = 12;

fn lab(st: &mut Stage) {
    const BACK: f32 = -6.6;
    let o = Spot::new(Vec3::ZERO, 0.0);
    let (white, soft, grey, dark) = (rgb(0.86, 0.87, 0.89), rgb(0.78, 0.8, 0.83), rgb(0.55, 0.58, 0.62), rgb(0.09, 0.1, 0.12));
    let (blue, ice, orange) = (rgb(0.25, 0.7, 1.0), rgb(0.8, 0.94, 1.0), rgb(1.0, 0.45, 0.12));

    // ── le sol : grandes dalles brillantes, filets de lumière ──
    sheet(&mut st.floor, v(-9.6, 0.0, BACK), Vec3::X * 2.4, Vec3::Z * 2.4, (8, 8), |_| Vec3::Y, |i, j| Some(if (i + j) % 2 == 0 { rgb(0.71, 0.73, 0.76) } else { rgb(0.68, 0.7, 0.735) }));
    for i in 1..8 {
        st.shell.cube(v(-9.6 + i as f32 * 2.4 - 0.008, 0.0, BACK), v(-9.6 + i as f32 * 2.4 + 0.008, 0.003, 12.0), grey);
        st.shell.cube(v(-9.6, 0.0, BACK + i as f32 * 2.4 - 0.008), v(9.6, 0.003, BACK + i as f32 * 2.4 + 0.008), grey);
    }
    for x in [-5.75, 5.75] {
        st.kit.light(o, [x - 0.03, 0.0, BACK + 0.2], [x + 0.03, 0.012, 11.0], ice);
        st.kit.light(o, [x.min(3.9 * x.signum()), 0.0, -0.03], [x.max(3.9 * x.signum()), 0.012, 0.03], ice);
    }

    for q in 0..64 {
        let at = |q: i32| Quat::from_rotation_y(q as f32 / 64.0 * TAU) * v(3.62, 0.008, 0.0);
        line(&mut st.kit.bright, at(q), at(q + 1), 0.05, blue);
    }

    // ── les murs : panneaux blancs, plinthe lumineuse ──
    let high = 10.5;
    let pane = (4.7, 1.25, 4.35);
    let mut wall = |a: [f32; 2], b: [f32; 2], c: Vec3| st.shell.quad([v(a[0], a[1], BACK), v(b[0], a[1], BACK), v(b[0], b[1], BACK), v(a[0], b[1], BACK)], [c.extend(1.0); 4]);
    wall([-9.0, 0.0], [-pane.0, high], white);
    wall([pane.0, 0.0], [9.0, high], white);
    wall([-pane.0, 0.0], [pane.0, pane.1], white);
    wall([-pane.0, pane.2], [pane.0, high], white);
    for (x, n) in [(-9.0, Vec3::X), (9.0, Vec3::NEG_X)] {
        sheet(&mut st.shell, v(x, 0.0, BACK), Vec3::Z * 1.8, Vec3::Y * high, (10, 1), |_| n, |i, _| Some(if i % 2 == 0 { white } else { soft }));
    }
    for (x0, x1) in [(-9.0, -pane.0 - 0.5), (pane.0 + 0.5, 9.0)] {
        st.kit.light(o, [x0, 0.1, BACK], [x1, 0.15, BACK + 0.03], ice);
        st.shell.cube(v(x0, 2.55, BACK), v(x1, 2.56, BACK + 0.01), grey);
    }
    // l'encadrement de la baie, coins coupés, bord noir et filet bleu
    let (w, y0, y1) = pane;
    for (a, b) in [([-w - 0.16, y0 - 0.16], [w + 0.16, y0]), ([-w - 0.16, y1], [w + 0.16, y1 + 0.16]), ([-w - 0.16, y0], [-w, y1]), ([w, y0], [w + 0.16, y1])] {
        st.kit.cube(o, [a[0], a[1], BACK - 0.1], [b[0], b[1], BACK + 0.09], dark);
    }
    for (sx, sy, y) in [(-1.0, 1.0, y0), (1.0, 1.0, y0), (-1.0, -1.0, y1), (1.0, -1.0, y1)] {
        for q in 0..5 {
            let l = 0.5 - q as f32 * 0.1;
            let (a, b) = (v(sx * w, y + sy * q as f32 * 0.1, BACK - 0.08), v(sx * (w - l), y + sy * (q + 1) as f32 * 0.1, BACK + 0.08));
            st.kit.cube(o, a.min(b).to_array(), a.max(b).to_array(), dark);
        }
    }
    for x in [-w / 3.0, w / 3.0] {
        st.kit.cube(o, [x - 0.035, y0, BACK - 0.05], [x + 0.035, y1, BACK + 0.03], dark);
    }
    st.kit.light(o, [-w - 0.1, y0 - 0.22, BACK + 0.03], [w + 0.1, y0 - 0.19, BACK + 0.08], blue);
    // (un reflet pâle en biais sur la vitre)
    for (x, l) in [(-3.4, 0.7), (-2.4, 0.25), (2.0, 0.9)] {
        let (c, z) = (ice.extend(0.05), ice.extend(0.015));
        st.kit.glow.quad([v(x, y0, BACK), v(x + l, y0, BACK), v(x + l + 1.1, y1, BACK), v(x + 1.1, y1, BACK)], [z, z, c, c]);
    }

    // ── dehors : le soir sur le pas de tir ──
    fade(&mut st.flat, v(-90.0, -20.0, -100.0), Vec3::X * 180.0, Vec3::Y * 80.0, Vec3::Z, &[(0.0, rgb(0.95, 0.55, 0.3)), (0.27, rgb(0.93, 0.56, 0.36)), (0.31, rgb(0.72, 0.42, 0.46)), (0.38, rgb(0.32, 0.27, 0.48)), (0.5, rgb(0.1, 0.12, 0.29)), (1.0, rgb(0.03, 0.04, 0.12))]);
    for n in 0..170 {
        let (x, y) = (dice(n, 1, 5) * 90.0 - 45.0, 9.0 + dice(n, 2, 5) * 22.0);
        let r = 0.05 + dice(n, 3, 5).powi(3) * 0.12;
        st.flat.cube(v(x - r, y - r, -99.0), v(x + r, y + r, -98.9), Vec3::ONE * (0.35 + 0.65 * dice(n, 4, 5)));
    }
    st.flat.quad([v(-90.0, 0.0, BACK - 0.2), v(90.0, 0.0, BACK - 0.2), v(90.0, 0.0, -99.0), v(-90.0, 0.0, -99.0)], [rgb(0.1, 0.1, 0.14).extend(1.0), rgb(0.1, 0.1, 0.14).extend(1.0), rgb(0.4, 0.27, 0.28).extend(1.0), rgb(0.4, 0.27, 0.28).extend(1.0)]);
    // la fusée : corps blanc, bandes noires, ailerons orange, propulseurs
    let s = Spot::new(v(-1.2, 0.0, -56.0), 0.35);
    let k = &mut st.kit;
    k.cube(s, [-4.0, 0.0, -4.0], [4.0, 0.8, 4.0], rgb(0.38, 0.39, 0.43));
    let body = |k: &mut Kit, s: Spot, r: f32, tall: f32, nose: f32, size: f32, paint: &dyn Fn(f32) -> Vec3| {
        let (n, h) = ((r / size).ceil() as i32, ((tall + nose) / size) as i32);
        k.voxels(s, size, IVec3::new(-n, 0, -n), IVec3::new(n, h, n), |c| {
            let y = c.y as f32 * size;
            let wide = if y < tall { r } else { r * (1.0 - ((y - tall) / nose).powi(2)).max(0.0).sqrt() };
            (Vec2::new(c.x as f32, c.z as f32).length() * size <= wide).then(|| paint(y))
        });
    };
    body(k, s.moved(0.0, 1.3, 0.0), 0.95, 6.6, 1.7, 0.19, &|y| if (2.6..3.0).contains(&y) || (5.4..5.8).contains(&y) { dark } else if y > 7.4 { orange } else { rgb(0.93, 0.94, 0.95) });
    for x in [-1.35, 1.35] {
        body(k, s.moved(x, 1.0, 0.0), 0.48, 4.0, 0.9, 0.16, &|y| if (3.3..3.7).contains(&y) { dark } else { rgb(0.88, 0.89, 0.91) });
    }
    for q in 0..4 {
        let f = Spot::new(s.at, 0.35 + FRAC_PI_4 + q as f32 * FRAC_PI_2);
        for n in 0..5 {
            k.cube(f, [0.85, 1.2 + n as f32 * 0.35, -0.08], [1.9 - n as f32 * 0.2, 1.55 + n as f32 * 0.35, 0.08], orange);
        }
    }
    // la tour de lancement et ses passerelles, les projecteurs
    let s = Spot::new(v(3.0, 0.0, -57.0), 0.35);
    for (x, z) in [(-0.8, -0.8), (0.8, -0.8), (-0.8, 0.8), (0.8, 0.8)] {
        k.cube(s, [x - 0.1, 0.0, z - 0.1], [x + 0.1, 9.8, z + 0.1], rgb(0.72, 0.28, 0.18));
    }
    for n in 0..9 {
        let y = 0.8 + n as f32 * 1.05;
        k.cube(s, [-0.9, y, -0.9], [0.9, y + 0.12, 0.9], rgb(0.62, 0.24, 0.16));
    }
    for y in [3.9, 6.4] {
        k.cube(s, [-3.2, y, -0.25], [-0.8, y + 0.25, 0.25], rgb(0.62, 0.64, 0.68));
    }
    for (x, z, yaw) in [(-10.5, -50.0, 0.5), (10.0, -48.0, -0.5)] {
        let s = Spot::new(v(x, 0.0, z), yaw);
        k.cube(s, [-0.12, 0.0, -0.12], [0.12, 4.6, 0.12], grey * 0.6);
        k.light(s, [-0.7, 4.6, -0.1], [0.7, 5.1, 0.1], rgb(1.0, 0.96, 0.85));
        // (le faisceau vers la fusée)
        let to = v(-1.2, 5.0, -54.6);
        let from = s.p(0.0, 4.85, 0.0);
        let (c, z) = (rgb(1.0, 0.95, 0.8).extend(0.16), rgb(1.0, 0.95, 0.8).extend(0.02));
        k.glow.quad([from - Vec3::Y * 0.2, to - Vec3::Y * 2.6, to + Vec3::Y * 2.4, from + Vec3::Y * 0.2], [c, z, z, c]);
        k.glow.halo(from + Vec3::Z * 0.2, Vec3::X * 1.4, Vec3::Y * 1.4, rgb(1.0, 0.95, 0.8), 0.5);
    }
    // (au loin : hangar, réservoirs, lumières)
    st.flat.cube(v(-30.0, 0.0, -84.0), v(-17.0, 7.0, -74.0), rgb(0.13, 0.12, 0.18));
    for q in 0..6 {
        st.flat.cube(v(-29.0 + q as f32 * 1.9, 1.2, -73.9), v(-28.2 + q as f32 * 1.9, 1.7, -73.8), rgb(1.0, 0.85, 0.55));
    }
    k.ball(Spot::new(v(17.0, 1.9, -68.0), 0.0), Vec3::splat(2.0), 0.4, |_| rgb(0.6, 0.6, 0.66));
    k.ball(Spot::new(v(22.0, 1.7, -70.0), 0.0), Vec3::splat(1.8), 0.4, |_| rgb(0.55, 0.55, 0.62));

    // ── à gauche : l'astronaute dans sa vitrine ──
    let s = Spot::new(v(-6.35, 0.0, BACK + 1.0), 0.35);
    k.cube(s, [-0.75, 0.0, -0.75], [0.75, 0.25, 0.75], white);
    k.light(s, [-0.68, 0.25, -0.68], [0.68, 0.27, 0.68], ice);
    k.cube(s, [-0.75, 2.95, -0.75], [0.75, 3.1, 0.75], white);
    k.light(s, [-0.6, 2.93, -0.6], [0.6, 2.95, 0.6], ice);
    let suit = rgb(0.9, 0.9, 0.91);
    let b = s.moved(0.0, 0.27, 0.0);
    for x in [-0.3, 0.06] {
        k.cube(b, [x, 0.0, -0.16], [x + 0.24, 0.16, 0.24], grey);
        k.cube(b, [x, 0.16, -0.14], [x + 0.24, 0.92, 0.14], suit);
        k.cube(b, [x - 0.01, 0.5, -0.15], [x + 0.25, 0.56, 0.15], orange);
    }
    k.cube(b, [-0.36, 0.88, -0.2], [0.36, 1.62, 0.2], suit);
    k.cube(b, [-0.3, 0.98, -0.42], [0.3, 1.66, -0.2], soft);
    k.cube(b, [-0.17, 1.12, 0.2], [0.17, 1.36, 0.27], grey);
    for (x, c) in [(-0.12, orange), (-0.02, blue), (0.08, rgb(0.3, 0.9, 0.45))] {
        k.light(b, [x, 1.2, 0.27], [x + 0.05, 1.25, 0.28], c);
    }
    for x in [-0.58, 0.36] {
        k.cube(b, [x, 0.85, -0.13], [x + 0.22, 1.58, 0.13], suit);
        k.cube(b, [x + 0.01, 0.7, -0.1], [x + 0.21, 0.85, 0.12], grey);
    }
    k.cube(b, [-0.29, 1.66, -0.27], [0.29, 2.2, 0.25], suit);
    st.shiny.beam(b.p(0.0, 1.94, 0.26), b.rot * v(0.23, 0.0, 0.0), Vec3::Y * 0.17, b.rot * v(0.0, 0.0, 0.03), rgb(0.62, 0.38, 0.08));
    // (le verre : seulement ses arêtes et un reflet)
    for (x, z) in [(-0.72, -0.72), (0.72, -0.72), (-0.72, 0.72), (0.72, 0.72)] {
        k.cube(s, [x - 0.02, 0.25, z - 0.02], [x + 0.02, 2.95, z + 0.02], grey);
    }
    k.glow.quad([s.p(-0.5, 0.3, 0.73), s.p(-0.1, 0.3, 0.73), s.p(0.35, 2.9, 0.73), s.p(-0.05, 2.9, 0.73)], [ice.extend(0.06); 4]);

    // ── à droite : la table à hologramme ──
    let s = Spot::new(v(6.35, 0.0, BACK + 1.1), 0.0);
    k.cube(s, [-0.5, 0.0, -0.5], [0.5, 0.15, 0.5], soft);
    k.cube(s, [-0.3, 0.15, -0.3], [0.3, 0.85, 0.3], white);
    k.cube(s, [-0.65, 0.85, -0.65], [0.65, 1.0, 0.65], white);
    k.light(s, [-0.45, 1.0, -0.45], [0.45, 1.015, 0.45], blue);
    k.glow.quad([s.p(-0.4, 1.0, 0.0), s.p(0.4, 1.0, 0.0), s.p(0.95, 2.6, 0.0), s.p(-0.95, 2.6, 0.0)], [blue.extend(0.22), blue.extend(0.22), blue.extend(0.0), blue.extend(0.0)]);
    st.mover(Act::Spin, s.p(0.0, 1.95, 0.0), |k| {
        // (un globe en fils de lumière, et son anneau)
        let ring = |k: &mut Kit, r: f32, at: &dyn Fn(f32) -> Vec3, wide: f32, c: Vec3| {
            let n = 28;
            for q in 0..n {
                let (a, b) = (at(q as f32 / n as f32 * TAU) * r, at((q + 1) as f32 / n as f32 * TAU) * r);
                line(&mut k.bright, a, b, wide, c);
            }
        };
        for q in 0..4 {
            let turn = Quat::from_rotation_y(q as f32 * FRAC_PI_4);
            ring(k, 0.55, &|a| turn * v(a.cos(), a.sin(), 0.0), 0.012, blue);
        }
        for lat in [-0.8f32, -0.4, 0.0, 0.4, 0.8] {
            ring(k, 0.55, &|a| v(a.cos() * lat.cos(), lat.sin(), a.sin() * lat.cos()), 0.012, blue);
        }
        let tilt = Quat::from_rotation_x(0.4);
        ring(k, 0.85, &|a| tilt * v(a.cos(), 0.0, a.sin()), 0.02, orange);
    });

    // ── deux écrans, au-dessus de la vitrine et de la table ──
    let k = &mut st.kit;
    for (side, x) in [(0u8, -6.35), (1, 6.35)] {
        k.cube(o, [x - 1.15, 3.25, BACK], [x + 1.15, 4.65, BACK + 0.08], dark);
        for y in 0..4 {
            k.light(o, [x - 1.0, 3.42 + y as f32 * 0.33, BACK + 0.08], [x + 1.0, 3.425 + y as f32 * 0.33, BACK + 0.085], blue * 0.25);
        }
        for q in 0..9u8 {
            let c = if q % 4 == 3 { orange } else { blue };
            let mut b = Kit::new(Vec2::ZERO);
            b.light(o, [0.0, 0.0, 0.0], [0.13, 1.0, 0.01], c * 0.85);
            st.moving.push((Act::Bar(side * 20 + q), Transform::from_xyz(x - 0.97 + q as f32 * 0.22, 3.42, BACK + 0.09), b));
        }
    }

    // ── le plafond : trois longues nappes de lumière aux bords nets ──
    ceiling(&mut st.top_flat, (9.0, BACK, 12.0), rgb(0.8, 0.82, 0.85), rgb(0.7, 0.72, 0.76));
    for x in [-5.4, -1.8, 1.8, 5.4] {
        st.top_flat.cube(v(x - 0.62, TOP - 0.07, BACK + 0.7), v(x + 0.62, TOP - 0.02, 9.0), grey);
        st.top_flat.cube(v(x - 0.55, TOP - 0.1, BACK + 0.77), v(x + 0.55, TOP - 0.06, 8.9), rgb(0.97, 0.985, 1.0));
    }

    // ── ce qui bouge : les deux bras, le feu de la tour, la vapeur ──
    for side in [-1.0f32, 1.0] {
        st.mover(Act::Arm(side, 0), Vec3::ZERO, |k| {
            k.cube(o, [-0.55, 0.0, -0.55], [0.55, 0.14, 0.55], grey);
            k.light(o, [-0.57, 0.14, -0.57], [0.57, 0.16, 0.57], blue);
            k.cube(o, [-0.34, 0.14, -0.34], [0.34, 0.78, 0.34], white);
            k.cube(o, [-0.24, 0.78, -0.36], [0.24, 1.38, 0.36], soft);
        });
        st.mover(Act::Arm(side, 1), Vec3::ZERO, |k| {
            k.cube(o, [-0.19, -0.22, -0.24], [0.19, ARM.1[1] + 0.16, 0.24], white);
            k.cube(o, [-0.2, 0.35, -0.25], [0.2, 0.45, 0.25], orange);
            k.cube(o, [-0.23, -0.2, -0.42], [0.23, 0.2, 0.42], dark);
        });
        st.mover(Act::Arm(side, 2), Vec3::ZERO, |k| {
            k.cube(o, [-0.2, -0.2, -0.36], [0.2, 0.2, 0.36], dark);
            k.cube(o, [-0.13, 0.1, -0.15], [0.13, ARM.1[2], 0.15], white);
            k.cube(o, [-0.14, 0.85, -0.16], [0.14, 0.92, 0.16], orange);
        });
        st.mover(Act::Arm(side, 3), Vec3::ZERO, |k| {
            k.cube(o, [-0.14, -0.14, -0.17], [0.14, 0.14, 0.17], dark);
            k.cube(o, [-0.09, 0.14, -0.09], [0.09, 0.36, 0.09], grey);
            k.light(o, [-0.11, 0.36, -0.11], [0.11, 0.4, 0.11], blue);
            // (il balaie la voiture d'un éventail de lumière)
            let (c, z) = (blue.extend(0.3), blue.extend(0.0));
            k.glow.quad([v(-0.02, 0.4, -0.1), v(-0.02, 0.4, 0.1), v(0.0, 1.5, 0.6), v(0.0, 1.5, -0.6)], [c, c, z, z]);
        });
    }
    st.mover(Act::Blink, v(3.0, 10.0, -57.0), |k| {
        k.light(o, [-0.14, 0.0, -0.14], [0.14, 0.28, 0.14], rgb(1.0, 0.15, 0.1));
        k.glow.halo(v(0.0, 0.15, 0.3), Vec3::X * 1.3, Vec3::Y * 1.3, rgb(1.0, 0.15, 0.1), 0.8);
    });
    for n in 0..PUFFS {
        st.mover(Act::Puff(n), v(-1.2, 1.1, -53.6), |k| k.ball(Spot::new(Vec3::ZERO, 0.0), v(1.1, 0.6, 0.8), 0.2, |_| rgb(0.96, 0.93, 0.95)));
    }
}

// ─────────────────────────────── Le montage ───────────────────────────────

/// Monte le décor `room` dans le studio `n` (le garage de salon : booth.rs)
pub(super) fn spawn_decor(p: &mut ChildBuilder, meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>, n: usize, room: u8) {
    let st = decor(room);
    let mut mat = |m: StandardMaterial| materials.add(m);
    let flat = |alpha_mode| StandardMaterial { unlit: true, alpha_mode, ..default() };
    let matte = mat(StandardMaterial { perceptual_roughness: 0.9, reflectance: 0.15, ..default() });
    let (rough, sheen) = [(0.9, 0.15), (0.85, 0.2), (0.3, 0.3), (0.16, 0.45)][room as usize % 4];
    let floor = mat(StandardMaterial { perceptual_roughness: rough, reflectance: sheen, ..default() });
    let shiny = mat(StandardMaterial { perceptual_roughness: 0.08, reflectance: 0.6, ..default() });
    let bright = mat(crate::fx::halo::luminous(flat(AlphaMode::Opaque)));
    let plain = mat(flat(AlphaMode::Opaque));
    let glow = mat(StandardMaterial { cull_mode: None, ..flat(AlphaMode::Add) });
    let mut put = |p: &mut ChildBuilder, s: Shape, m: &Handle<StandardMaterial>, shade: bool, top: bool| {
        if s.index.is_empty() {
            return;
        }
        let mut e = p.spawn((Mesh3d(meshes.add(s.mesh())), MeshMaterial3d(m.clone()), Transform::default()));
        if !shade {
            e.insert(NotShadowCaster);
        }
        if top {
            e.insert(RoomTop(n));
        }
    };
    for (s, m, top) in [(st.shell, &matte, false), (st.floor, &floor, false), (st.shiny, &shiny, false), (st.flat, &plain, false), (st.top, &matte, true), (st.top_flat, &plain, true)] {
        put(p, s, m, false, top);
    }
    let (lit, light, halo) = st.kit.into_parts();
    lit.into_iter().for_each(|s| put(p, s, &matte, true, false));
    put(p, light, &bright, false, false);
    put(p, halo, &glow, false, false);
    for (act, tf, kit) in st.moving {
        let mut e = p.spawn((Moving(act, tf), tf, Visibility::default()));
        if act == Act::Swing {
            e.insert(RoomTop(n));
        }
        // (loin dehors, ou posé contre un mur : son ombre ne servirait à rien)
        let shade = matches!(act, Act::Arm(..) | Act::Rat);
        e.with_children(|p| {
            let (lit, light, halo) = kit.into_parts();
            lit.into_iter().for_each(|s| put(p, s, &matte, shade, false));
            put(p, light, &bright, false, false);
            put(p, halo, &glow, false, false);
        });
    }
}

fn decor(room: u8) -> Stage {
    let mut st = Stage::new();
    match room {
        1 => shabby(&mut st),
        2 => suburb(&mut st),
        _ => lab(&mut st),
    }
    st
}

/// Le plateau tournant de ces garages (celui du salon : booth.rs)
pub(super) fn plate_mesh(room: u8) -> Mesh {
    let c = |r: f32, g: f32, b: f32| rgb(r, g, b).to_array();
    let mut cells = VoxelShape::new();
    let n = 28i32;
    for x in -n..=n {
        for z in -n..=n {
            let (r, a) = (Vec2::new(x as f32, z as f32).length(), (z as f32).atan2(x as f32) / TAU + 0.5);
            if r > n as f32 + 0.3 {
                continue;
            }
            let edge = r > n as f32 - 2.2;
            let p = Vec2::new(x as f32, z as f32) * 0.12;
            let color = match room {
                // (tôle rouillée, bande jaune presque effacée)
                1 => {
                    let eaten = noise(p, 0.8, 5) * 0.7 + dice(x, z, 6) * 0.3;
                    if edge && (a * 24.0 + r * 0.12).fract() < 0.5 && eaten < 0.5 { c(0.62, 0.47, 0.13) } else if eaten > 0.6 { c(0.33, 0.19, 0.12) } else if eaten > 0.5 { c(0.26, 0.18, 0.14) } else { c(0.22, 0.21, 0.2) }
                }
                // (tôle larmée claire, bord rouge)
                2 if edge => c(0.7, 0.13, 0.12),
                2 if (x + z).rem_euclid(6) == 0 && (x - z).rem_euclid(6) < 3 => c(0.72, 0.74, 0.77),
                2 => c(0.55, 0.57, 0.6),
                // (disque blanc, deux cercles fins)
                _ if edge => c(0.9, 0.91, 0.93),
                _ if (r - 21.0).abs() < 0.6 => c(0.2, 0.5, 0.72),
                _ => c(0.7, 0.72, 0.75),
            };
            cells.insert(IVec3::new(x, 0, z), color);
        }
    }
    crate::content::voxels::voxels_mesh(&cells, 0.12)
}

/// Ce que la carrosserie voit dans cette direction (0 à 1), dans chaque garage ;
/// le salon : `ceiling_light`
pub(crate) fn shine(room: u8) -> Box<dyn Fn(Vec3) -> [f32; 3] + Send> {
    let band = |x: f32, half: f32, soft: f32| 1.0 - ((x.abs() - half) / soft).clamp(0.0, 1.0);
    match room {
        // deux vieux néons, et le jour gris de la fenêtre
        1 => Box::new(move |d: Vec3| {
            let part = if d.y >= 0.0 { 1.0 } else { 0.25 };
            let p = d / d.y.abs().max(0.05);
            let tubes = [-1.3, 1.5].iter().map(|x| band(p.x - x, 0.1, 0.06) * band(p.z - x * 0.4, 1.6, 0.1)).fold(0.0, f32::max);
            let pane = if d.z < -0.3 { band(d.x / -d.z + 0.6, 0.22, 0.04) * band(d.y / -d.z - 0.45, 0.14, 0.04) } else { 0.0 };
            [tubes + pane * 0.65 + 0.03, tubes * 0.93 + pane * 0.7 + 0.027, tubes * 0.78 + pane * 0.66 + 0.022].map(|v| v.min(1.0) * part)
        }),
        // la grande porte ouverte sur le ciel, deux tubes au plafond
        2 => Box::new(move |d: Vec3| {
            let part = if d.y >= 0.0 { 1.0 } else { 0.3 };
            let p = d / d.y.abs().max(0.05);
            let tubes = [-1.4, 1.4].iter().map(|x| band(p.x - x, 0.12, 0.05) * band(p.z, 1.3, 0.1)).fold(0.0, f32::max);
            let door = if d.z < -0.2 { band(d.x / -d.z, 0.8, 0.05) * band(d.y.abs() / -d.z - 0.25, 0.3, 0.06) } else { 0.0 };
            // (derrière la caméra : le reste de la maison, plus clair au milieu)
            let room = 0.05 + 0.1 * band(d.y - 0.25, 0.1, 0.25);
            [tubes + door * 0.62 + room, tubes + door * 0.78 + room, tubes * 0.95 + door * 0.9 + room * 0.9].map(|v| v.min(1.0) * part)
        }),
        // de longues nappes de lumière, et un horizon clair
        _ => Box::new(move |d: Vec3| {
            let part = if d.y >= 0.0 { 1.0 } else { 0.5 };
            let p = d / d.y.abs().max(0.05);
            let strips = [-1.8, -0.6, 0.6, 1.8].iter().map(|x| band(p.x - x, 0.19, 0.03) * band(p.z, 3.2, 0.1)).fold(0.0, f32::max);
            let line = band(d.y.abs() - 0.2, 0.025, 0.02) * 0.8;
            let v = strips.max(line).max(0.12);
            [v * 0.97, v * 0.99, v].map(|v| v.min(1.0) * part)
        }),
    }
}

/// Les mouvements, et les plafonds qui s'effacent sous la caméra
pub(crate) fn move_rooms(
    time: Res<Time<Real>>,
    cams: Query<(&PlayerView, &GlobalTransform)>,
    mut parts: Query<(&Moving, &mut Transform, &mut Visibility), Without<RoomTop>>,
    mut tops: Query<(&RoomTop, &mut Visibility, Option<(&Moving, &mut Transform)>)>,
) {
    let t = time.elapsed_secs_wrapped();
    for (top, mut vis, moving) in &mut tops {
        let above = cams.iter().any(|(v, tf)| v.0 as usize == top.0 && tf.translation().y > 400.0 + TOP - 0.25);
        vis.set_if_neq(if above { Visibility::Hidden } else { Visibility::Inherited });
        if let Some((m, mut tf)) = moving {
            *tf = m.1.with_rotation(Quat::from_rotation_z((t * 1.5).sin() * 0.09) * Quat::from_rotation_x((t * 1.13).sin() * 0.05));
        }
    }
    for (Moving(act, base), mut tf, mut vis) in &mut parts {
        let mut shown = true;
        *tf = match *act {
            Act::Flicker => {
                // (de longs moments allumé, puis quelques sursauts)
                let calm = noise(Vec2::new(t, 0.5), 1.7, 3) > 0.42;
                shown = calm || dice((t * 17.0) as i32, 4, 9) > 0.55;
                *base
            }
            Act::Drip => {
                let s = (t / 2.3).fract() * 2.3;
                let y = 0.5 * 9.8 * (s - 1.2).max(0.0).powi(2);
                shown = y < 4.6;
                // (avant de tomber, elle grossit au plafond)
                base.with_translation(base.translation - Vec3::Y * y).with_scale(Vec3::splat((s / 1.2).clamp(0.1, 1.0)))
            }
            Act::Rat => {
                let s = t % 13.0;
                let (go, back) = (s < 3.4, (6.5..9.9).contains(&s));
                shown = go || back;
                let x = if go { -7.6 + s * 4.5 } else { 7.6 - (s - 6.5) * 4.5 };
                let hop = (t * 22.0).sin();
                Transform::from_translation(base.translation + v(x, hop.abs() * 0.05, (x * 1.3).sin() * 0.12))
                    .with_rotation(Quat::from_rotation_y(if go { 0.0 } else { PI }) * Quat::from_rotation_z(hop * 0.12))
            }
            Act::Pass(n) => {
                // (chacune son tour, dans un sens puis dans l'autre)
                let s = (t + n as f32 * 6.5) % 26.0;
                let way = if n % 2 == 0 { 1.0 } else { -1.0 };
                let x = (s - 5.0) * [10.0, 7.0, 9.0, 11.0][n as usize % 4];
                shown = x.abs() < 55.0;
                base.with_translation(base.translation + Vec3::X * x * way)
            }
            Act::Flag(n) => {
                let far = n as f32 / 7.0;
                let wave = |far: f32| (t * 4.2 - far * 5.0).sin() * 0.26 * far;
                let turn = (wave(far + 0.1) - wave(far)) / 0.18;
                base.with_translation(base.translation + Vec3::Z * wave(far)).with_rotation(Quat::from_rotation_y(-turn.atan()))
            }
            Act::Sprinkle => base.with_rotation(Quat::from_rotation_y(t * 1.9)),
            Act::Wag => base.with_rotation(base.rotation * Quat::from_rotation_y((t * 9.0).sin() * 0.5 * (0.4 + 0.6 * noise(Vec2::new(t, 2.0), 2.0, 8)))),
            Act::Arm(side, rank) => arm_pose(side, rank, t),
            Act::Spin => base.with_rotation(Quat::from_rotation_y(t * 0.5)),
            Act::Bar(n) => base.with_scale(v(1.0, 0.08 + 0.95 * noise(Vec2::new(t * 0.9, n as f32 * 3.7), 1.0, n as i32), 1.0)),
            Act::Blink => {
                shown = (t * 0.8).fract() < 0.45;
                *base
            }
            Act::Puff(n) => {
                let s = (t * 0.16 + n as f32 / PUFFS as f32).fract();
                let side = if n % 2 == 0 { 1.0 } else { -1.0 };
                let grow = (s * PI).sin();
                base.with_translation(base.translation + v(side * (0.4 + s * 4.2), s * 0.5 - 0.2, dice(n as i32, 2, 2) * 1.5)).with_scale(Vec3::splat(grow.max(0.02) * 1.1))
            }
            Act::Swing => *base,
        };
        vis.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chaque garage a son image, rien de démesuré à dessiner, et les bras
    /// robots ne touchent jamais la voiture ni le sol
    #[test]
    fn rooms_are_sound() {
        for (n, r) in ROOMS.iter().enumerate() {
            assert_eq!(room_index(r.id), Some(n as u8));
            assert_eq!(room_photo(n).len(), 128 * 128 * 4, "{}", r.id);
        }
        for n in 1..ROOMS.len() as u8 {
            let st = decor(n);
            let faces = [&st.shell, &st.floor, &st.shiny, &st.flat, &st.top, &st.top_flat, &st.kit.bright, &st.kit.glow].iter().map(|s| s.index.len() / 3).sum::<usize>() + st.kit.into_lit().map(|s| s.index.len() / 3).sum::<usize>();
            println!("{} : {faces} triangles, {} pièces mobiles", ROOMS[n as usize].id, st.moving.len());
            assert!((500..90_000).contains(&faces));
            let light = shine(n);
            let seen: Vec<f32> = (0..900).map(|k| light(Quat::from_rotation_y(k as f32 * 0.7) * Vec3::new(1.0, (k % 30) as f32 * 0.08, 0.0).normalize())[1]).collect();
            assert!(seen.iter().any(|v| *v > 0.6) && seen.iter().filter(|v| **v < 0.2).count() > 300, "garage {n}");
        }
        for step in 0..4000 {
            for side in [-1.0, 1.0] {
                let hand = arm_pose(side, 3, step as f32 * 0.05);
                let tip = hand.transform_point(Vec3::Y * 0.4);
                for p in [hand.translation, tip, arm_pose(side, 2, step as f32 * 0.05).translation] {
                    // (une voiture tourne dans un rond de 2,6 m et fait 2,4 m avec son chapeau)
                    assert!(p.y > 0.3 && (p.xz().length() > 2.75 || p.y > 2.75), "bras à {p} (pas {step})");
                }
            }
        }
    }
}
