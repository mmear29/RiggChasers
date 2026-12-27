// Dessine les ciels « lune », « grenier », « colisee » et « lagon », au même format que ciels.c et
// ciels3d.c : un cube de 6 faces empilées (+X -X +Y -Y +Z -Z), l'astre peint à
// l'azimut 0, tout en gros pixels.
//
//   rustc --edition 2021 -O outils/ciels_simples.rs -o ciels_simples.exe
//   ./ciels_simples.exe lune cube 1280 sortie.png     (lune_espace : sans le sol)
//   ./ciels_simples.exe lune vue 560 210 azimut hauteur champ sortie.png
//
// Les PNG écrits ne sont pas compressés : les passer dans
// outils/png_compresse.py, puis les ranger dans assets/skies/.
// Hauteur de l'astre : la même que `elevation` dans world/sky.rs.
use std::io::Write;

type V = [f32; 3];
fn add(a: V, b: V) -> V { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn mul(a: V, k: f32) -> V { [a[0] * k, a[1] * k, a[2] * k] }
fn dot(a: V, b: V) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn norm(a: V) -> V { mul(a, 1.0 / dot(a, a).sqrt()) }
fn mix(a: V, b: V, t: f32) -> V { add(mul(a, 1.0 - t), mul(b, t)) }
fn ss(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn rgb(h: u32) -> V { [((h >> 16) & 255) as f32 / 255.0, ((h >> 8) & 255) as f32 / 255.0, (h & 255) as f32 / 255.0] }
fn rnd(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393).wrapping_add((y as u32).wrapping_mul(668265263)).wrapping_add((z as u32).wrapping_mul(2147483647)).wrapping_add(1013904223);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177); h ^= h >> 16; h = h.wrapping_mul(2654435761); h ^= h >> 15;
    (h & 0xffffff) as f32 / 16777216.0
}
fn noise(x: f32, y: f32, z: f32) -> f32 {
    let (i, j, k) = (x.floor(), y.floor(), z.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (a, b, c) = (s(x - i), s(y - j), s(z - k));
    let mut sum = 0.0;
    for n in 0..8 {
        let w = |bit: i32, t: f32| if n & bit != 0 { t } else { 1.0 - t };
        sum += rnd(i as i32 + (n & 1), j as i32 + ((n >> 1) & 1), k as i32 + (n >> 2)) * w(1, a) * w(2, b) * w(4, c);
    }
    sum
}
fn fbm(p: V, o: i32) -> f32 {
    let (mut s, mut a, mut t, mut q) = (0.0, 0.5, 0.0, p);
    for _ in 0..o { s += a * noise(q[0], q[1], q[2]); t += a; a *= 0.5; q = [q[0] * 2.0 + 17.0, q[1] * 2.0 + 5.0, q[2] * 2.0 + 31.0]; }
    s / t
}
/// Direction : azimut (degrés, + = droite de l'astre), hauteur
fn dirp(az: f32, el: f32) -> V { let (a, e) = (az.to_radians(), el.to_radians()); [-a.sin() * e.cos(), e.sin(), a.cos() * e.cos()] }
fn azel(d: V) -> (f32, f32) { ((-d[0]).atan2(d[2]).to_degrees(), d[1].clamp(-1.0, 1.0).asin().to_degrees()) }
/// Case d'un disque pixelisé face à `p`, en rayons
fn disque(d: V, p: V, rad: f32, cells: f32) -> Option<(f32, f32)> {
    let c = dot(d, p);
    if c < 0.4 { return None; }
    let r = norm([-p[2], 0.0, p[0]]);
    let u = [-r[2] * p[1], r[2] * p[0] - r[0] * p[2], r[0] * p[1]];
    let u = if u[1] < 0.0 { mul(u, -1.0) } else { u };
    let s = rad.to_radians().tan() / cells;
    Some((((dot(d, r) / c / s).floor() + 0.5) / cells, ((dot(d, u) / c / s).floor() + 0.5) / cells))
}
/// Petits carrés semés sur le cube (étoiles)
fn grains(d: V, g: f32, dens: f32, salt: i32, size: f32) -> Option<f32> {
    let a = [d[0].abs(), d[1].abs(), d[2].abs()];
    let m = a[0].max(a[1]).max(a[2]);
    let (f, p, q) = if a[0] == m { ((d[0] > 0.0) as i32, d[1], d[2]) } else if a[1] == m { (2 + (d[1] > 0.0) as i32, d[0], d[2]) } else { (4 + (d[2] > 0.0) as i32, d[0], d[1]) };
    let (x, y) = (p / m * g, q / m * g);
    let (i, j) = (x.floor(), y.floor());
    let r = |s: i32| rnd(i as i32, j as i32, salt + s + f);
    if r(0) > dens { return None; }
    ((x - i - 0.2 - 0.6 * r(20)).abs() < size && (y - j - 0.2 - 0.6 * r(40)).abs() < size).then(|| r(60))
}

fn lune(d: V) -> V { ciel_lune(d, true) }
/// Le même ciel vu de l'espace, sans montagnes ni sol : des étoiles tout autour (circuit en sphère)
fn lune_espace(d: V) -> V { ciel_lune(d, false) }

fn ciel_lune(d: V, sol: bool) -> V {
    let sun = dirp(0.0, 27.0);
    let mut c = mix(rgb(0x05060d), rgb(0x0a0d1c), ss(0.5, 0.0, d[1]));
    // voie lactée
    let band = dot(d, norm([0.5, 0.55, -0.67]));
    let q = |v: f32| (v * 90.0).floor() / 90.0;
    let dust = fbm([q(d[0]) * 5.0, q(d[1]) * 5.0, q(d[2]) * 5.0], 4);
    c = add(c, mul(mix(rgb(0x2b3566), rgb(0x6b4a78), dust), (1.0 - (band.abs() / 0.30).min(1.0)).powi(2) * ss(0.35, 0.75, dust) * 0.9));
    for (g, dens, s, size) in [(70.0, 0.20, 100, 0.10), (34.0, 0.13, 300, 0.085), (14.0, 0.10, 500, 0.06)] {
        if let Some(b) = grains(d, g, dens, s, size) {
            c = mix(c, if b < 0.2 { rgb(0x9fc4ff) } else if b > 0.85 { rgb(0xffd9a0) } else { rgb(0xffffff) }, 0.45 + 0.55 * b);
        }
    }
    // soleil : blanc et net, sans atmosphère
    let g = dot(d, sun).min(1.0).acos().to_degrees();
    c = add(c, mul(rgb(0xfff4dc), 0.55 * (-g / 5.0).exp()));
    if disque(d, sun, 3.4, 7.0).is_some_and(|(i, j)| i * i + j * j < 1.03) { c = rgb(0xffffff); }
    // la Terre, éclairée du côté du soleil
    for (at, rad, cells) in [(dirp(-62.0, 24.0), 13.5_f32, 34.0_f32)] {
        let e = dot(d, at).min(1.0).acos().to_degrees();
        if e > rad { c = add(c, mul(rgb(0x4d9dff), 0.5 * (-(e - rad) / 1.6).exp())); }
        if let Some((i, j)) = disque(d, at, rad, cells) {
            let r2 = i * i + j * j;
            if r2 < 1.0 {
                let z = (1.0 - r2).sqrt();
                let (x, y) = (i * 0.92 + j * 0.39, -i * 0.39 + j * 0.92);
                let land = fbm([x * 1.9 + 4.0, y * 1.9 + 2.0, z * 1.9], 4);
                let sea = mix(rgb(0x0b3a8c), rgb(0x1f74cf), z);
                let mut s = if land > 0.54 { mix(rgb(0x3f8f45), rgb(0xb39a5c), ss(0.56, 0.68, land)) } else { sea };
                if y.abs() > 0.86 { s = rgb(0xf2f7ff); }
                let cloud = fbm([x * 2.6 + 9.0, y * 5.5, z * 2.0 + 3.0], 4);
                s = mix(s, rgb(0xffffff), if cloud > 0.56 { 0.85 } else { 0.0 });
                let light = ((i * 0.62 + j * 0.10 + z * 0.75) * 7.0).floor() / 7.0;
                c = mix(rgb(0x04060f), s, (0.10 + light).clamp(0.05, 1.0));
                c = mix(c, rgb(0x78b8ff), ss(0.80, 1.0, r2) * 0.45 * light.clamp(0.0, 1.0));
            }
        }
    }
    if !sol { return c; }
    // montagnes à l'horizon, en marches
    let (az, el) = azel(d);
    for (k, (tall, wide, tone)) in [(7.5, 11.0, 0x4d4f5a), (4.6, 7.0, 0x6f717d)].into_iter().enumerate() {
        let step = 0.55;
        let a = (az / step).floor();
        // (le tour se referme : bruit pris sur un cercle)
        let t = (a * step).to_radians();
        let r = 360.0 / wide / 6.283;
        let h = tall * (fbm([t.cos() * r + 7.0 * k as f32, t.sin() * r, 3.0 + k as f32], 3) * 1.7 - 0.45);
        let h = (h / step).floor() * step;
        if el < h {
            let edge = h - el;
            let shade = 0.50 + 0.5 * (t.cos() * 0.5 + 0.5) + 0.16 * (rnd(a as i32, (el / step).floor() as i32, 40 + k as i32) - 0.5);
            c = mul(rgb(tone), shade * if edge < step { 1.25 } else { 1.0 });
        }
    }
    if d[1] < -0.0005 { c = rgb(0x6e6f79); }
    c
}

/// Intérieur d'un grenier : on suit le regard jusqu'à un mur ou au toit
fn grenier(d: V) -> V {
    if d[1] < -0.0005 { return rgb(0x5d3f27); }
    // demi-longueur, demi-largeur, murs, pente
    let (hu, hv, wall, slope) = (420.0_f32, 200.0_f32, 34.0_f32, 0.72_f32);
    let (u, y, v) = (d[0], d[1].max(1e-4), d[2]);
    let mut best = (1e9_f32, 0);
    let mut hit = |t: f32, k: i32| if t > 0.0 && t < best.0 { best = (t, k); };
    if u.abs() > 1e-5 { hit(hu / u.abs(), 0); }
    if v.abs() > 1e-5 { hit(hv / v.abs(), 1); }
    hit((wall + hv * slope) / (y + v.abs() * slope), 2);
    let (t, kind) = best;
    let p = mul(d, t);
    let (along, up) = match kind { 0 => (p[2], p[1]), 1 => (p[0], p[1]), _ => (p[0], p[2].abs() * 1.23) };
    let board = (along / 7.0).floor();
    let side = kind * 2 + (if kind == 0 { u } else { v } > 0.0) as i32;
    let row = ((up + 60.0 * rnd(board as i32, side, 3)) / 70.0).floor();
    let mut c = mul(rgb(0x6a4527), 0.62 + 0.30 * rnd(board as i32, row as i32, side) + 0.16 * (noise(along * 0.9, up * 0.09, side as f32) - 0.5));
    if along - board * 7.0 < 0.5 || (up + 60.0 * rnd(board as i32, side, 3)).rem_euclid(70.0) < 0.6 { c = mul(c, 0.45); }
    // chevrons et poutres
    let beam = p[0].rem_euclid(60.0);
    let beamed = (kind != 0 && beam < 4.5) || (kind == 2 && (p[2].abs() - 100.0).abs() < 2.5) || (kind == 2 && p[2].abs() < 3.0) || (kind == 1 && (p[1] - wall).abs() < 2.5);
    if beamed { c = mul(rgb(0x3f2716), 0.8 + 0.3 * rnd((p[0] / 3.0).floor() as i32, (p[1] / 3.0).floor() as i32, 7)); }
    c = mul(c, 0.55 + 0.45 * (-t / 420.0).exp() + 0.25 * d[1]);
    // la lucarne, du côté du soleil
    let sun = dirp(0.0, 48.0);
    let g = dot(d, sun).min(1.0).acos().to_degrees();
    c = add(c, mul(rgb(0xffc878), 0.42 * (-g / 16.0).exp()));
    if let Some((i, j)) = disque(d, sun, 7.0, 14.0) {
        if i.abs() < 1.0 && j.abs() < 0.8 {
            c = if i.abs() < 0.08 || j.abs() < 0.08 || i.abs() > 0.88 || j.abs() > 0.68 { rgb(0x8a6a48) } else { mix(rgb(0xffe9b8), rgb(0xcfe6ff), ss(-0.4, 0.8, j)) };
        }
    }
    c
}

/// Rome antique, fin d'après-midi : grands nuages dorés, collines, temples,
/// aqueduc et volcan au loin
fn colisee(d: V) -> V {
    let sun = dirp(0.0, 44.0);
    let (az, el) = azel(d);
    if d[1] < -0.0005 { return rgb(0xb98f58); }
    let band = (el / 1.5).floor() * 1.5;
    let mut c = mix(rgb(0xf7dba6), rgb(0x9cc4dc), ss(1.0, 20.0, band));
    c = mix(c, rgb(0x2f6cb8), ss(14.0, 75.0, band));
    let g = dot(d, sun).min(1.0).acos().to_degrees();
    c = add(c, mul(rgb(0xffd890), 0.42 * (-g / 11.0).exp()));
    if disque(d, sun, 4.2, 7.0).is_some_and(|(i, j)| i * i + j * j < 1.05) { return rgb(0xfffbe6); }
    // nuages en gros pavés, éclairés du côté du soleil
    if d[1] > 0.02 {
        let h = 1.0 / (d[1] + 0.16);
        let q = |v: f32| (v * h / 0.045).floor() * 0.045;
        let (x, z) = (q(d[0]), q(d[2]));
        let at = |x: f32, z: f32| fbm([x * 1.35 + 11.0, z * 1.35 + 4.0, 2.0], 5);
        let n = at(x, z);
        if n > 0.53 {
            let lit = n - at(x + sun[0] * 0.22, z + sun[2] * 0.22);
            let k = ((lit * 9.0 + 0.55).clamp(0.0, 1.0) * 4.0).floor() / 4.0;
            let cloud = mix(rgb(0xcf9f86), rgb(0xfff4da), k);
            c = mix(c, cloud, ss(0.53, 0.58, n) * 0.95 * ss(0.02, 0.16, d[1]));
        }
    }
    // le volcan qui fume
    let far = |a: f32| (az - a + 540.0).rem_euclid(360.0) - 180.0;
    let step = 0.5;
    let (a, e) = ((az / step).floor() * step, (el / step).floor() * step);
    let v = far(-105.0).abs();
    let v = (v / step).floor() * step;
    let cone = if v < 2.0 { 13.0 } else { 14.6 - v * 0.62 - 1.2 * (v * 0.35).min(1.6) };
    let drift = far(-105.0) - (e - 12.0) * 0.55;
    if e > 12.0 && e < 34.0 {
        let puff = noise(drift * 0.35 + 9.0, e * 0.35, 5.0);
        if drift.abs() < 1.5 + (e - 12.0) * 0.30 * (0.5 + puff) { c = mix(c, mix(rgb(0x8d7b7a), rgb(0xe9c9a2), puff), 0.8 * ss(34.0, 20.0, e)); }
    }
    if e < cone { c = mix(rgb(0x7f8aa6), rgb(0xa59aa4), ss(13.0, 0.0, e)); }
    // collines, de la plus lointaine à la plus proche
    for (k, (tall, wide, tone)) in [(6.4, 26.0, 0x9aa0a8), (4.6, 17.0, 0x8c8f74), (3.0, 11.0, 0x6d7446)].into_iter().enumerate() {
        let t = a.to_radians();
        let r = 360.0 / wide / 6.283;
        let h = tall * (0.35 + 0.8 * fbm([t.cos() * r + 7.0 * k as f32, t.sin() * r, 3.0 + k as f32], 3));
        let h = (h / step).floor() * step;
        if e < h {
            c = mul(rgb(tone), 0.92 + 0.16 * (rnd((a / step) as i32, (e / step) as i32, 40 + k as i32) - 0.5) + if h - e <= step { 0.10 } else { 0.0 });
            c = mix(c, rgb(0xf2d3a0), 0.34 - 0.12 * k as f32);
        }
        // cyprès sur la crête du milieu
        if k == 1 && rnd((az / 0.9).floor() as i32, 5, 77) < 0.22 && (az / 0.9).rem_euclid(1.0) < 0.55 && e < h + 1.6 { c = rgb(0x3f4a2c); }
    }
    // aqueduc
    let q = far(110.0);
    if q.abs() < 34.0 && e < 7.0 && e >= 0.0 {
        let u = (q + 60.0).rem_euclid(3.4) / 3.4 - 0.5;
        let hole = |lo: f32, hi: f32| e >= lo && e < hi && u.abs() < 0.32 * (1.0 - ((e - lo) / (hi - lo)).powi(3)).max(0.0).sqrt();
        if !(hole(0.0, 4.0) || hole(4.5, 6.2)) { c = mul(rgb(0xd3ab78), 0.86 + 0.2 * rnd((q / step) as i32, (e / step) as i32, 60) + if e >= 6.5 { 0.1 } else { 0.0 }); }
    }
    // temples
    for (at, w, h) in [(-38.0_f32, 6.0_f32, 6.0_f32), (52.0, 5.0, 5.0), (-160.0, 7.0, 6.5), (170.0, 4.0, 4.5)] {
        let q = far(at);
        if q.abs() > w || e > h + 3.0 { continue; }
        let q = (q / 0.25).floor() * 0.25;
        if e < 1.0 || (e < h && (q + 50.0).rem_euclid(1.25) < 0.7) || (e >= h && e < h + 0.8) || (e >= h + 0.8 && q.abs() < (h + 3.0 - e) / 2.2 * w) {
            c = mul(rgb(0xf0dcb8), if e < h && e >= 1.0 { 0.92 } else { 1.0 });
        } else if e < h { c = rgb(0x9a7f60); }
    }
    c
}

/// Lagon : azur profond, gros cumulus blancs au ras de la mer, îles hautes au
/// loin. Sous l'horizon : la couleur de la mer du décor (`lagon.wgsl`, `HAZE`)
fn lagon(d: V) -> V {
    let sun = dirp(0.0, 50.0);
    let (az, el) = azel(d);
    let haze = rgb(0x9fdcec);
    if d[1] < -0.0005 { return mix(haze, rgb(0x2a9fc4), ss(0.0, 6.0, -el)); }
    let band = (el / 1.2).floor() * 1.2;
    let mut c = mix(haze, rgb(0x55b9ea), ss(0.0, 17.0, band));
    c = mix(c, rgb(0x1a78d6), ss(12.0, 48.0, band));
    c = mix(c, rgb(0x0d52b4), ss(45.0, 88.0, band));
    let g = dot(d, sun).min(1.0).acos().to_degrees();
    c = add(c, mul(rgb(0xfff2c8), 0.50 * (-g / 8.0).exp()));
    if disque(d, sun, 4.0, 7.0).is_some_and(|(i, j)| i * i + j * j < 1.05) { return rgb(0xfffdf0); }
    let far = |a: f32| (az - a + 540.0).rem_euclid(360.0) - 180.0;
    // voiles légers, très haut
    if d[1] > 0.12 {
        let h = 1.0 / (d[1] + 0.10);
        let q = |v: f32| (v * h / 0.04).floor() * 0.04;
        let n = fbm([q(d[0]) * 0.55 + 3.0, q(d[2]) * 2.6 + 8.0, 6.0], 5);
        c = mix(c, rgb(0xffffff), ss(0.56, 0.78, n) * 0.55 * ss(0.12, 0.35, d[1]));
    }
    // cumulus : des tas de boules à base plate, du plus lointain au plus proche
    for (k, (base, cells, big)) in [(2.2_f32, 26, 5.0_f32), (4.6, 15, 8.5), (10.0, 9, 11.0)].into_iter().enumerate() {
        let k = k as i32;
        let cells: i32 = cells;
        let step = [0.35, 0.5, 0.7][k as usize];
        let (a, e) = (((az / step).floor() + 0.5) * step, ((el / step).floor() + 0.5) * step);
        if e < base || e > base + big * 1.7 { continue; }
        let wide = 360.0 / cells as f32;
        let mut best: Option<(f32, f32)> = None;
        for n in -1..=cells {
            let r = |s: i32| rnd(n.rem_euclid(cells), s, 900 + k);
            if r(0) > 0.72 { continue; }
            let mid = -180.0 + (n as f32 + 0.2 + 0.6 * r(1)) * wide;
            let size = big * (0.45 + 0.65 * r(2));
            for b in 0..11 {
                let t = |s: i32| rnd(n.rem_euclid(cells) * 31 + b, s, 950 + k);
                let off = (t(1) - 0.5) * 2.0;
                let (x, y) = (off * size * 1.25, t(2) * size * 0.75 * (1.0 - off * off));
                let rad = size * (0.26 + 0.24 * t(3)) * (1.15 - 0.5 * off.abs());
                let (u, v) = (((a - mid + 540.0).rem_euclid(360.0) - 180.0 - x) / rad, (e - base - y) / rad);
                let r2 = u * u + v * v;
                if r2 < 1.0 {
                    // (éclairé par le haut, du côté du soleil)
                    let side = if far(0.0) > 0.0 { -1.0 } else { 1.0 };
                    let lit = 0.52 + 0.42 * v + 0.16 * u * side + 0.25 * ((e - base) / size);
                    let near = r2 - y / size * 0.4;
                    if best.is_none_or(|b| near < b.0) { best = Some((near, lit)); }
                }
            }
        }
        if let Some((_, lit)) = best {
            let lit = (lit.clamp(0.0, 1.0) * 5.0).floor() / 5.0;
            let cloud = mix(rgb(0x9cc3e0), rgb(0xffffff), ss(0.05, 0.75, lit));
            c = mix(c, cloud, [0.80, 0.93, 0.97][k as usize]);
        }
    }
    // îles hautes, bleuies par la distance, et leurs palmiers
    let step = 0.3;
    let (a, e) = ((az / step).floor() * step, (el / step).floor() * step);
    for (at, w, h, peak, fade) in [(-128.0_f32, 15.0_f32, 7.5_f32, 0.28_f32, 0.52_f32), (-104.0, 7.0, 3.0, 0.0, 0.62), (74.0, 11.0, 5.2, -0.3, 0.56), (38.0, 5.0, 1.6, 0.1, 0.70), (152.0, 12.0, 4.4, 0.35, 0.60)] {
        let q = (a - at + 540.0).rem_euclid(360.0) - 180.0;
        let u = q / w;
        if u.abs() >= 1.0 { continue; }
        // deux flancs doux et un piton
        let slope = (1.0 - u.abs()).powf(1.5) * 0.62 + 0.52 * (1.0 - ((u - peak) / 0.22).abs()).max(0.0).powf(0.7);
        let top = ((h * (slope + 0.16 * (noise(a * 0.9, at, 3.0) - 0.5))) / step).floor() * step;
        if e < top {
            let rock = ss(0.55, 0.85, e / h);
            let light = 0.80 + 0.36 * noise(a * 1.1 + e * 0.5, e * 0.9, at) + if top - e <= step { 0.08 } else { 0.0 };
            let land = mul(mix(rgb(0x3f9a58), rgb(0x6f8f7a), rock), light);
            c = mix(if e < step { rgb(0xf3e3b5) } else { land }, haze, fade * ss(9.0, 0.0, e).max(0.72));
        }
    }
    c
}

fn png(path: &str, w: usize, h: usize, px: &[u8]) {
    let mut table = [0u32; 256];
    for (n, t) in table.iter_mut().enumerate() { let mut c = n as u32; for _ in 0..8 { c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 }; } *t = c; }
    let mut raw = Vec::with_capacity((w * 4 + 1) * h);
    for y in 0..h { raw.push(0); raw.extend_from_slice(&px[y * w * 4..(y + 1) * w * 4]); }
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65535).collect();
    for (k, b) in blocks.iter().enumerate() { z.push((k + 1 == blocks.len()) as u8); z.extend((b.len() as u16).to_le_bytes()); z.extend((!(b.len() as u16)).to_le_bytes()); z.extend_from_slice(b); }
    let (mut a, mut b) = (1u32, 0u32);
    for x in &raw { a = (a + *x as u32) % 65521; b = (b + a) % 65521; }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut f = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    f.write_all(&[137, 80, 78, 71, 13, 10, 26, 10]).unwrap();
    let mut head = Vec::new(); head.extend((w as u32).to_be_bytes()); head.extend((h as u32).to_be_bytes()); head.extend([8, 6, 0, 0, 0]);
    for (kind, d) in [(b"IHDR", &head), (b"IDAT", &z), (b"IEND", &Vec::new())] {
        let mut c = kind.to_vec(); c.extend_from_slice(d);
        let crc = !c.iter().fold(!0u32, |s, x| table[((s ^ *x as u32) & 255) as usize] ^ (s >> 8));
        f.write_all(&(d.len() as u32).to_be_bytes()).unwrap(); f.write_all(&c).unwrap(); f.write_all(&crc.to_be_bytes()).unwrap();
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let shade: fn(V) -> V = match a[1].as_str() { "lune" => lune, "lune_espace" => lune_espace, "colisee" => colisee, "lagon" => lagon, _ => grenier };
    let cube = a[2] == "cube";
    let w: usize = a[3].parse().unwrap();
    let h = if cube { w * 6 } else { a[4].parse().unwrap() };
    let n = |k: usize| a.get(k).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
    let (az, el, fov) = (n(5), n(6), n(7));
    let fw = dirp(az, el);
    let (sa, ca) = az.to_radians().sin_cos();
    let (se, ce) = el.to_radians().sin_cos();
    let (ri, up): (V, V) = ([-ca, 0.0, -sa], [sa * se, ce, -ca * se]);
    let tf = (fov.to_radians() * 0.5).tan();
    let mut px = vec![255u8; w * h * 4];
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let rows = h.div_ceil(threads);
    std::thread::scope(|s| {
        for (t, part) in px.chunks_mut(rows * w * 4).enumerate() {
            s.spawn(move || {
                for (r, line) in part.chunks_mut(w * 4).enumerate() {
                    let y = t * rows + r;
                    for x in 0..w {
                        let mut sum = [0.0; 3];
                        for k in 0..9 {
                            let (fx, fy) = (x as f32 + ((k % 3) as f32 + 0.5) / 3.0, y as f32 + ((k / 3) as f32 + 0.5) / 3.0);
                            let d = if cube {
                                let f = y / w;
                                let (p, q) = (2.0 * fx / w as f32 - 1.0, 2.0 * (fy - (f * w) as f32) / w as f32 - 1.0);
                                let c = match f { 0 => [1.0, -q, -p], 1 => [-1.0, -q, p], 2 => [p, 1.0, q], 3 => [p, -1.0, -q], 4 => [p, -q, 1.0], _ => [-p, -q, -1.0] };
                                norm([c[0], c[1], -c[2]])
                            } else {
                                let (p, q) = ((2.0 * fx / w as f32 - 1.0) * tf, (1.0 - 2.0 * fy / h as f32) * tf * h as f32 / w as f32);
                                norm(add(fw, add(mul(ri, p), mul(up, q))))
                            };
                            sum = add(sum, shade(d));
                        }
                        for c in 0..3 { line[x * 4 + c] = ((sum[c] / 9.0).clamp(0.0, 1.0) * 255.0 + rnd(x as i32, y as i32, 3)) as u8; }
                    }
                }
            });
        }
    });
    png(&a[a.len() - 1], w, h, &px);
}
