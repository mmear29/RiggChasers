//! Échelle du circuit : tout le tracé grandit ou rétrécit d'un bloc.
//!
//! On repart toujours du circuit tel qu'il était (`EditorState::base`) : aller
//! et venir avec le curseur n'abîme rien. Toute autre retouche devient le
//! nouveau point de départ (×1).

use super::*;
use crate::world::layout::HALF_WIDTH_MAX;
use crate::world::paint::{PAINT_CELL, PAINT_CELLS_MAX, PAINT_ROUND_MAX};

/// Cases du sol (le long x en travers) à ne pas dépasser en agrandissant
const SOIL_CELLS_MAX: f32 = 2_600_000.0;

/// Agrandissement d'un objet dont les tailles ont des limites : le même pour
/// toutes, sinon il changerait de forme (un tremplin deviendrait plus raide)
fn held(s: f32, sizes: &[(f32, (f32, f32))]) -> f32 {
    sizes.iter().fold(s, |k, (v, (lo, hi))| {
        let v = v.max(0.01);
        if s >= 1.0 { k.min((hi / v).max(1.0)) } else { k.max((lo / v).min(1.0)) }
    })
}

/// Le circuit `c` à une autre échelle (`size` : 1 = pareil) et étiré
/// (`stretch` : 1 = pareil), autour du milieu de son tracé. Seules les stations
/// (et les arbres) gardent leur taille.
pub(crate) fn scaled(c: &CircuitData, size: f32, stretch: f32) -> CircuitData {
    let mut c = c.clone();
    let mid = middle(&c);
    let by = Vec2::new(size * stretch.sqrt(), size / stretch.sqrt());
    let at = |x: f32, z: f32| mid + (Vec2::new(x, z) - mid) * by;
    let put = |x: &mut f32, z: &mut f32| (*x, *z) = at(*x, *z).into();
    // (étiré, ce qui suit une route tourne avec elle ; 0 = vers -Z)
    let turn = |yaw: f32| {
        if stretch == 1.0 {
            return yaw;
        }
        let (s, k) = yaw.to_radians().sin_cos();
        (s * by.x).atan2(k * by.y).to_degrees()
    };
    let before = (stretch != 1.0).then(|| bare(&c));
    for p in &mut c.shape.points {
        *p = at(p[0], p[1]).into();
    }
    c.track_width *= size;
    // (étiré, un virage ne prend plus la même part du tour : départ, zones et
    // bosses restent au même endroit du dessin)
    if let Some(before) = before {
        let after = bare(&c);
        let same = |f: &mut f32| {
            let p = before.point(*f * TAU, before.mid_r);
            *f = after.uv(at(p.x, p.y)).0 / TAU;
        };
        same(&mut c.start);
        if c.truck_via.is_empty() {
            same(&mut c.truck_start);
        }
        for z in &mut c.zones {
            // (une seule zone sur tout le tour : rien à déplacer)
            if (z.end - z.start).abs() < 0.999 {
                same(&mut z.start);
                same(&mut z.end);
            }
        }
        c.bumps.iter_mut().for_each(|b| same(&mut b.at));
    }
    for b in &mut c.bumps {
        for v in [&mut b.offset, &mut b.length, &mut b.width, &mut b.height] {
            *v *= size;
        }
    }
    for b in &mut c.paint {
        put(&mut b.x, &mut b.z);
        b.radius *= size;
        b.to = b.to.map(|p| at(p[0], p[1]).into());
        b.radius_to = b.radius_to.map(|r| r * size);
        b.ring = b.ring.map(|r| r * size);
    }
    c.paint_round = (c.paint_round * size).min(PAINT_ROUND_MAX);
    for v in &mut c.truck_via {
        v.from = at(v.from[0], v.from[1]).into();
        v.to = at(v.to[0], v.to[1]).into();
    }
    for s in &mut c.stations {
        put(&mut s.x, &mut s.z);
    }
    for t in &mut c.tremplins {
        put(&mut t.x, &mut t.z);
        t.yaw = turn(t.yaw);
        let k = held(size, &[(t.length, TREMPLIN_LENGTHS), (t.width, TREMPLIN_WIDTHS), (t.height, TREMPLIN_HEIGHTS)]);
        (t.length, t.width, t.height) = (t.length * k, t.width * k, t.height * k);
    }
    for b in &mut c.boosters {
        put(&mut b.x, &mut b.z);
        b.yaw = turn(b.yaw);
        let k = held(size, &[(b.length, BOOST_PAD_LENGTHS), (b.width, BOOST_PAD_WIDTHS)]);
        (b.length, b.width) = (b.length * k, b.width * k);
    }
    for s in &mut c.props.painted {
        put(&mut s.x, &mut s.z);
        s.radius *= size;
    }
    for o in &mut c.props.objects {
        (o.pos[0], o.pos[2]) = at(o.pos[0], o.pos[2]).into();
        if o.model != PROP_TREE {
            o.pos[1] *= size;
            o.scale = (o.scale * size).clamp(0.05, 20.0);
        }
    }
    c
}

/// La piste d'origine seule
fn bare(c: &CircuitData) -> TrackLayout {
    TrackLayout::build(&CircuitData { paint: Vec::new(), truck_via: Vec::new(), props: default(), ..c.clone() })
}

/// Milieu du tracé : il ne bouge pas
pub(crate) fn middle(c: &CircuitData) -> Vec2 {
    c.shape.points.iter().fold(Vec2::ZERO, |a, p| a + Vec2::from(*p)) / c.shape.points.len().max(1) as f32
}

/// Échelles permises : au-delà, la piste serait trop large, ou le sol et les
/// routes ajoutées trop lourds à calculer
pub(crate) fn range(lay: &TrackLayout) -> (f32, f32) {
    let width = lay.half_w * 2.0;
    let size = lay.bounds.1 - lay.bounds.0;
    let fits = |s: f32| {
        let painted = (size * s + Vec2::splat(20.0)) / PAINT_CELL;
        width * s <= HALF_WIDTH_MAX * 2.0
            && (lay.na * lay.nr) as f32 * s * s <= SOIL_CELLS_MAX
            && (lay.data.paint.is_empty() || painted.x * painted.y < PAINT_CELLS_MAX as f32)
    };
    let hi = (21..=80).rev().map(|k| k as f32 * 0.05).find(|s| fits(*s)).unwrap_or(1.0);
    ((6.0 / width).clamp(0.25, 1.0), hi)
}

impl EditorState {
    /// Le circuit d'aujourd'hui devient l'échelle 1
    pub(crate) fn reset_shape_base(&mut self) {
        self.base = self.data.clone();
        self.based = self.data.clone();
        (self.size, self.stretch, self.applied) = (1.0, 1.0, (1.0, 1.0));
    }

    /// Une retouche faite ailleurs : on repart d'elle
    pub(crate) fn follow_edits(&mut self) {
        if self.data != self.based {
            self.reset_shape_base();
        }
        if self.applied == (1.0, 1.0) && self.size == 1.0 {
            self.sizes = range(&self.layout);
        }
    }

    /// Met le circuit à l'échelle et à l'étirement choisis
    pub(crate) fn apply_scale(&mut self) {
        if self.applied != (self.size, self.stretch) {
            self.applied = (self.size, self.stretch);
            self.data = if self.applied == (1.0, 1.0) { self.base.clone() } else { scaled(&self.base, self.size, self.stretch) };
            self.based = self.data.clone();
        }
    }

    /// Pendant qu'on tire le curseur, l'image seule grandit (recalculer un
    /// grand circuit prend trop de temps) : de combien
    pub(crate) fn preview(&self) -> f32 {
        self.size / self.applied.0
    }
}

/// Curseur en bas de l'éditeur
pub(crate) fn scale_bar(ui: &mut egui::Ui, st: &mut EditorState) {
    if st.drag == Drag::None {
        st.follow_edits();
    }
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new("Échelle du circuit").strong());
        ui.spacing_mut().slider_width = 320.0;
        let (lo, hi) = st.sizes;
        let slider = egui::Slider::new(&mut st.size, lo..=hi).logarithmic(true).fixed_decimals(2).prefix("× ");
        ui.add(slider).on_hover_text("Agrandit ou réduit tout le circuit : piste, routes ajoutées, zones, bosses, tremplins, boosters, objets et trajet du camion. Les stations suivent mais gardent leur taille.");
        if ui.add_enabled(st.size != 1.0, egui::Button::new("× 1")).on_hover_text("Revenir à la taille de départ").clicked() {
            st.size = 1.0;
        }
        // (ni pendant qu'on tire, ni pendant qu'on tape un nombre)
        if !ui.input(|i| i.pointer.any_down()) && !typing(ui.ctx()) {
            st.apply_scale();
        }
        let k = st.preview();
        ui.label(format!("{:.0} m de long, {:.0} m de large", st.layout.length * k, st.layout.half_w * 2.0 * k));
        if st.size >= hi - 0.001 && hi < 4.0 {
            ui.label(egui::RichText::new("(le plus grand possible)").weak());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<(String, CircuitData)> {
        let mut out = vec![("base".to_string(), CircuitData::base())];
        for e in std::fs::read_dir(CIRCUITS_DIR).unwrap().flatten() {
            if let Ok(c) = CircuitData::from_json(&std::fs::read_to_string(e.path()).unwrap_or_default()) {
                out.push((e.file_name().to_string_lossy().into(), c));
            }
        }
        out
    }

    /// Plus grand : le même dessin, chaque point de route ajoutée encore sur la
    /// route ; les stations gardent leur taille, puis tout revient à l'identique
    #[test]
    fn un_circuit_agrandi_reste_le_meme() {
        for (name, c) in all() {
            let before = TrackLayout::build(&c);
            let s = range(&before).1.min(1.6);
            let (big, mid) = (scaled(&c, s, 1.0), middle(&c));
            let after = TrackLayout::build(&big);
            assert!((after.length / before.length - s).abs() < 0.01, "{name} : longueur");
            assert!((after.half_w / before.half_w - s).abs() < 0.01, "{name} : largeur");
            // le bord est au même endroit du dessin, route d'origine ou ajoutée
            let (lo, hi) = before.bounds;
            let (mut bad, mut seen) = (0, 0);
            for i in 0..120 {
                for j in 0..120 {
                    let p = lo + (hi - lo) * Vec2::new(i as f32 + 0.5, j as f32 + 0.5) / 120.0;
                    let on = |l: &TrackLayout, p: Vec2| l.edge_distance(p) < 0.0;
                    let near = before.edge_distance(p).abs() < 1.0;
                    if !near {
                        seen += 1;
                        bad += (on(&before, p) != on(&after, mid + (p - mid) * s)) as u32;
                    }
                }
            }
            assert!(bad * 200 <= seen, "{name} : {bad} points sur {seen} ont changé de côté");
            for (a, b) in c.boosters.iter().zip(&big.boosters) {
                // (à sa taille la plus grande, il n'ira pas plus loin)
                let k = held(s, &[(a.length, BOOST_PAD_LENGTHS), (a.width, BOOST_PAD_WIDTHS)]);
                assert!(k >= 1.0 && (b.length / a.length - k).abs() < 0.01 && (b.width / a.width - k).abs() < 0.01, "{name} : booster");
            }
            assert!(c.stations.iter().zip(&big.stations).all(|(a, b)| a.yaw == b.yaw), "{name}");
            let back = scaled(&big, 1.0 / s, 1.0);
            for (a, b) in c.paint.iter().zip(&back.paint) {
                assert!(a.start().distance(b.start()) < 0.01 && (a.radius - b.radius).abs() < 0.01, "{name} : retour");
            }
        }
    }

    /// Étiré : les bosses restent au même endroit du dessin
    #[test]
    fn etirer_ne_deplace_pas_les_bosses() {
        for (name, c) in all().into_iter().filter(|(_, c)| !c.sandbox) {
            let (wide, mid) = (scaled(&c, 1.0, 1.8), middle(&c));
            let (a, b) = (bare(&c), bare(&wide));
            let by = Vec2::new(1.8_f32.sqrt(), 1.0 / 1.8_f32.sqrt());
            for (p, q) in c.bumps.iter().map(|b| b.at).chain([c.start]).zip(wide.bumps.iter().map(|b| b.at).chain([wide.start])) {
                let (p, q) = (mid + (a.point(p * TAU, a.mid_r) - mid) * by, b.point(q * TAU, b.mid_r));
                assert!(p.distance(q) < 1.0, "{name} : {p} {q}");
            }
        }
    }

    /// Un tremplin à sa taille maximale ne devient pas plus raide
    #[test]
    fn un_tremplin_garde_sa_pente() {
        let mut c = CircuitData::base();
        c.tremplins = vec![TremplinData { x: 40.0, z: 0.0, yaw: 30.0, length: 12.0, width: 6.0, height: 2.0 }];
        for s in [0.25, 0.5, 2.0, 4.0] {
            let t = &scaled(&c, s, 1.0).tremplins[0];
            assert!((t.angle() - c.tremplins[0].angle()).abs() < 0.1, "x{s} : {}", t.angle());
        }
    }

    /// Le curseur va et vient sans rien perdre ; une retouche devient le départ
    #[test]
    fn le_curseur_ne_perd_rien() {
        let mut st = EditorState::default();
        let start = st.data.clone();
        for s in [1.5, 0.6, 2.0, 1.0] {
            st.size = s;
            st.apply_scale();
            st.follow_edits();
            assert_eq!(st.size, s);
        }
        assert!(st.data == start);
        st.size = 1.5;
        st.apply_scale();
        st.data.start = 0.3;
        st.follow_edits();
        assert!(st.size == 1.0 && st.data.track_width == start.track_width * 1.5);
    }
}
