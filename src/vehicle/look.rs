//! L'allure d'une voiture : sa couleur, celle de chaque pièce qui se détache,
//! ses vitres et son chapeau (réglés dans le Garage, voir ui/garage.rs).
//! Purement visuel : la conduite et les collisions n'en savent rien.
//!
//! Les modèles gardent leurs fichiers : on refait seulement les couleurs de
//! leurs voxels, en gardant ombres et nuances. Une peinture remplace les
//! voxels de la couleur d'origine de la voiture (damiers, bandes, phares et
//! caoutchouc restent) ; une pièce sans peinture (pare-chocs noir, vitre,
//! pot) est teintée en entier quand on lui choisit une couleur.

use crate::*;
use bevy::render::mesh::VertexAttributeValues;
use serde::{Deserialize, Serialize};

pub(crate) const COLOR_COUNT: usize = 10;

/// Une peinture : 0 aucune (couleur d'origine), 1 à 10 une des couleurs du
/// jeu, et à partir de `FREE_TINT` une couleur libre (rouge, vert, bleu)
pub(crate) type Tint = u32;
const FREE_TINT: Tint = 1 << 24;

/// La peinture d'une couleur quelconque
pub(crate) fn free_tint(c: Color) -> Tint {
    let [r, g, b] = c.to_srgba().to_u8_array_no_alpha().map(u32::from);
    FREE_TINT | r << 16 | g << 8 | b
}

/// Les dix couleurs du jeu, les mêmes pour toutes les voitures (dans l'ordre
/// des numéros 1 à 10 ; 0 : couleur d'origine). Toute nouvelle couleur
/// s'ajoute à la fin, sinon les voitures enregistrées changeraient.
pub(crate) fn garage_color(n: Tint) -> Option<(&'static str, Color)> {
    Some(match n {
        1 => ("rouge", GARAGE_RED.col()),
        2 => ("orange", GARAGE_ORANGE.col()),
        3 => ("jaune", GARAGE_YELLOW.col()),
        4 => ("vert", GARAGE_GREEN.col()),
        5 => ("turquoise", GARAGE_TEAL.col()),
        6 => ("bleu", GARAGE_BLUE.col()),
        7 => ("violet", GARAGE_PURPLE.col()),
        8 => ("rose", GARAGE_PINK.col()),
        9 => ("blanc", GARAGE_WHITE.col()),
        10 => ("noir", GARAGE_BLACK.col()),
        _ if n >> 24 == 1 => ("sur mesure", Color::srgb_u8((n >> 16) as u8, (n >> 8) as u8, n as u8)),
        _ => return None,
    })
}

/// Les pièces qu'on peut peindre à part, dans l'ordre de `CarLook::parts`
pub(crate) const PAINTED_PARTS: [(PartKind, &str); 8] = [
    (PartKind::Capot, "Capot"),
    (PartKind::PorteGauche, "Porte gauche"),
    (PartKind::PorteDroite, "Porte droite"),
    (PartKind::PareChocAvant, "Pare-chocs avant"),
    (PartKind::PareChocArriere, "Pare-chocs arrière"),
    (PartKind::PareBrise, "Pare-brise"),
    (PartKind::Vitres, "Vitres"),
    (PartKind::Echappement, "Pot d'échappement"),
];

/// Les pneus, après les huit pièces
pub(crate) const TYRE_TARGET: usize = PAINTED_PARTS.len() + 1;
/// La carrosserie seule, sans les pièces qui se détachent
pub(crate) const SHELL_TARGET: usize = TYRE_TARGET + 1;
/// Le coffre, arrivé après les autres (`CarLook::trunk`)
pub(crate) const TRUNK_TARGET: usize = SHELL_TARGET + 1;

/// Ce que peint le pistolet sur cette pièce
pub(crate) fn target_of(kind: PartKind) -> usize {
    match kind {
        PartKind::Coffre => TRUNK_TARGET,
        _ => PAINTED_PARTS.iter().position(|(k, _)| *k == kind).map_or(SHELL_TARGET, |i| i + 1),
    }
}

/// Porte-t-il la peinture de la voiture ? (« Toute la voiture » le peint aussi ;
/// ni vitres, ni pot, ni pneus)
pub(crate) fn wears_paint(target: usize) -> bool {
    matches!(target, 0..=5 | SHELL_TARGET | TRUNK_TARGET)
}

/// Allure choisie pour une voiture (tout à zéro : comme sortie d'usine)
#[derive(Component, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[serde(default)]
pub(crate) struct CarLook {
    /// Couleur de la voiture entière
    pub(crate) body: Tint,
    /// Couleur de chaque pièce (0 : comme la voiture)
    pub(crate) parts: [Tint; 8],
    /// Couleur de la carrosserie seule (0 : comme la voiture)
    pub(crate) shell: Tint,
    /// Vitres peintes en couleur pleine (sinon : verre teinté)
    pub(crate) solid_glass: bool,
    /// Chapeau (0 : aucun), voir hats.rs
    pub(crate) hat: u8,
    /// Liseré des pneus (0 : aucun), voir tyres.rs
    pub(crate) tyre: Tint,
    /// Jante (0 : celle de la voiture, sinon place dans `RIMS` + 1)
    pub(crate) rim: u8,
    /// Couleur du coffre (0 : comme la voiture)
    pub(crate) trunk: Tint,
}

/// Couleur, huit pièces, vitres, chapeau, pneus, carrosserie, jante, coffre
pub(crate) type PackedLook = [Tint; 15];

impl CarLook {
    /// Ce qui vient d'un fichier ou du réseau : numéros inconnus remis à zéro
    pub(crate) fn sanitized(mut self) -> Self {
        let known = |n: Tint| if garage_color(n).is_some() { n } else { 0 };
        self.body = known(self.body);
        self.shell = known(self.shell);
        self.parts = self.parts.map(known);
        self.tyre = known(self.tyre);
        self.trunk = known(self.trunk);
        // (la couronne ne se choisit plus)
        self.hat = if self.hat as usize <= HATS.len() && self.hat != CROWN { self.hat } else { 0 };
        self.rim = if self.rim as usize <= RIMS.len() { self.rim } else { 0 };
        self
    }

    /// Pour le réseau
    pub(crate) fn pack(&self) -> PackedLook {
        let mut p = [0; 15];
        p[0] = self.body;
        p[1..9].copy_from_slice(&self.parts);
        p[9..].copy_from_slice(&[self.solid_glass as Tint, self.hat as Tint, self.tyre, self.shell, self.rim as Tint, self.trunk]);
        p
    }

    pub(crate) fn unpack(p: PackedLook) -> Self {
        let mut parts = [0; 8];
        parts.copy_from_slice(&p[1..9]);
        CarLook { body: p[0], parts, solid_glass: p[9] == 1, hat: p[10].min(255) as u8, tyre: p[11], shell: p[12], rim: p[13].min(255) as u8, trunk: p[14] }.sanitized()
    }

    /// Peint au Garage : 0 toute la voiture, puis les pièces, puis les pneus
    /// (`TYRE_TARGET`) et la carrosserie seule (`SHELL_TARGET`)
    pub(crate) fn paint_target(&mut self, t: usize, ink: Tint) {
        match t {
            // (tout ce qui porte la peinture de la voiture ; vitres, pot et
            // pneus gardent la leur)
            0 => {
                (self.body, self.shell, self.trunk) = (ink, 0, 0);
                self.parts[..5].fill(0);
            }
            TYRE_TARGET => self.tyre = ink,
            SHELL_TARGET => self.shell = ink,
            TRUNK_TARGET => self.trunk = ink,
            _ => self.parts[(t - 1).min(7)] = ink,
        }
    }

    /// Peinture propre à ce que désigne `paint_target` (0 : aucune)
    pub(crate) fn target(&self, t: usize) -> Tint {
        match t {
            0 => self.body,
            TYRE_TARGET => self.tyre,
            SHELL_TARGET => self.shell,
            TRUNK_TARGET => self.trunk,
            _ => self.parts[(t - 1).min(7)],
        }
    }

    pub(crate) fn part(&self, kind: PartKind) -> Tint {
        self.target(target_of(kind))
    }

    /// Couleur de carrosserie (linéaire) : éclats, voxels, carte et HUD.
    /// `slot` : couleur de place, pour la voiture d'origine non peinte.
    pub(crate) fn paint(&self, model: u8, slot: u8) -> Color {
        let def = car_def(model);
        match garage_color(if self.shell != 0 { self.shell } else { self.body }) {
            Some((_, c)) => c,
            None if def.is_voxel() => Color::linear_rgb(def.paint[0], def.paint[1], def.paint[2]),
            None => color_for(slot),
        }
    }

    pub(crate) fn paint_rgb(&self, model: u8, slot: u8) -> [f32; 3] {
        self.paint(model, slot).to_linear().to_f32_array_no_alpha()
    }
}

pub(crate) fn is_glass(kind: PartKind) -> bool {
    matches!(kind, PartKind::PareBrise | PartKind::Vitres)
}

/// À peindre : posé sur une pièce dont le modèle vient d'un fichier ; ses
/// maillages sont repeints dès qu'ils arrivent (`paint_parts`)
#[derive(Component, Clone, Copy)]
pub(crate) struct PartPaint {
    model: u8,
    kind: PartKind,
    look: CarLook,
}

impl PartPaint {
    pub(crate) fn new(model: u8, kind: PartKind, look: &CarLook) -> Option<Self> {
        (look.body != 0 || look.part(kind) != 0).then_some(PartPaint { model, kind, look: *look })
    }
}

/// Comment une pièce est repeinte
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Coat {
    /// Seulement les voxels de la couleur de la voiture
    Paint,
    /// Pareil, ou toute la pièce si elle n'a pas de peinture
    Whole,
    /// Verre : teinte sombre
    Glaze,
}

/// Maillages déjà repeints, partagés entre les voitures pareilles
#[derive(Resource, Default)]
pub(crate) struct PaintedMeshes {
    meshes: HashMap<(AssetId<Mesh>, [u8; 3], Coat), Handle<Mesh>>,
    solid_glass: Option<Handle<StandardMaterial>>,
}

/// Repeint les pièces qui viennent d'apparaître, avant qu'on les voie
#[allow(clippy::type_complexity)]
pub(crate) fn paint_parts(
    mut shapes: ParamSet<(Query<Entity, Added<Mesh3d>>, Query<(&mut Mesh3d, Option<&mut MeshMaterial3d<StandardMaterial>>)>)>,
    parents: Query<&Parent>,
    painted: Query<&PartPaint>,
    mut done: ResMut<PaintedMeshes>,
    mut waiting: Local<Vec<Entity>>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else { return };
    let added: Vec<Entity> = if painted.is_empty() { Vec::new() } else { shapes.p0().iter().collect() };
    let mut fresh = shapes.p1();
    if painted.is_empty() || (added.is_empty() && waiting.is_empty()) {
        waiting.clear();
        return;
    }
    let mut again = Vec::new();
    for e in std::mem::take(&mut *waiting).into_iter().chain(added) {
        let Some(p) = parents.iter_ancestors(e).find_map(|a| painted.get(a).ok()) else { continue };
        let Ok((mut mesh, mut mat)) = fresh.get_mut(e) else { continue };
        let own = p.look.part(p.kind);
        let Some((_, color)) = garage_color(if own != 0 { own } else { p.look.body }) else { continue };
        let glass = is_glass(p.kind);
        // (les phares et feux peints sur le modèle gardent leur couleur)
        let lamp = mat.as_ref().and_then(|m| materials.get(&m.0)).is_some_and(|m| m.metallic < 0.05 && m.perceptual_roughness < 0.5);
        if lamp {
            continue;
        }
        let coat = match (own != 0, glass && !p.look.solid_glass) {
            (false, _) => Coat::Paint,
            (true, false) => Coat::Whole,
            (true, true) => Coat::Glaze,
        };
        let key = (mesh.0.id(), color.to_srgba().to_u8_array_no_alpha(), coat);
        // (assez de maillages en réserve : les plus vieux ne servent plus)
        if done.meshes.len() > 160 {
            done.meshes.clear();
        }
        let handle = match done.meshes.get(&key) {
            Some(h) => h.clone(),
            None => {
                let Some(mut copy) = meshes.get(&mesh.0).cloned() else {
                    again.push(e);
                    continue;
                };
                let base = car_def(p.model).paint;
                if let Some(VertexAttributeValues::Float32x4(cols)) = copy.attribute_mut(Mesh::ATTRIBUTE_COLOR) {
                    recolor(cols, base, color.to_linear().to_f32_array_no_alpha(), coat);
                }
                let h = meshes.add(copy);
                done.meshes.insert(key, h.clone());
                h
            }
        };
        mesh.0 = handle;
        if let (true, true, Some(mat)) = (glass && own != 0, p.look.solid_glass, mat.as_mut()) {
            // couleur pleine : la même laque que la carrosserie
            let lacquer = done.solid_glass.get_or_insert_with(|| {
                materials.add(StandardMaterial { base_color: Color::WHITE, metallic: 0.2, perceptual_roughness: 0.3, ..default() })
            });
            mat.0 = lacquer.clone();
        }
    }
    *waiting = again;
}

pub(crate) fn luminance(c: [f32; 3]) -> f32 {
    c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722
}

/// Teinte (0 à 360) et saturation d'une couleur linéaire
fn hue_sat(c: [f32; 3]) -> (f32, f32) {
    let s = Color::linear_rgb(c[0].max(0.0), c[1].max(0.0), c[2].max(0.0)).to_srgba();
    let h: Hsva = s.into();
    (h.hue, h.saturation)
}

/// Reconnaît la peinture d'une voiture, dont la couleur d'origine est `base`
/// (linéaires), à la teinte d'un de ses voxels
pub(crate) fn is_paint(base: [f32; 3]) -> impl Fn([f32; 3]) -> bool {
    let (hue, sat) = hue_sat(base);
    let light = luminance(base).max(1e-4);
    move |c| {
        let (h, s) = hue_sat(c);
        // (peinture noire, blanche ou grise : on la reconnaît à sa clarté)
        if sat < 0.2 {
            return s < 0.2 && (0.4..2.5).contains(&(luminance(c) / light));
        }
        let d = (h - hue).abs();
        d.min(360.0 - d) < 28.0 && s > sat * 0.38
    }
}

/// Couleurs refaites d'un maillage : `base` est la peinture d'origine de la
/// voiture, `target` la nouvelle (linéaires)
fn recolor(cols: &mut [[f32; 4]], base: [f32; 3], target: [f32; 3], coat: Coat) {
    let rgb = |c: &[f32; 4]| [c[0], c[1], c[2]];
    let sat = hue_sat(base).1;
    let neutral = sat < 0.2;
    let is_paint = is_paint(base);
    let share = cols.iter().filter(|c| is_paint(rgb(c))).count() as f32 / cols.len().max(1) as f32;
    let whole = coat == Coat::Glaze || (coat == Coat::Whole && share < 0.08);
    // la nuance d'un voxel : plus clair ou plus sombre que la couleur de référence
    let mean = cols.iter().map(|c| luminance(rgb(c))).sum::<f32>() / cols.len().max(1) as f32;
    let reference = if whole { mean } else { luminance(base) }.max(1e-4);
    for c in cols.iter_mut() {
        let old = rgb(c);
        if !whole && !is_paint(old) {
            continue;
        }
        let shade = luminance(old) / reference;
        let shade = match (whole, coat) {
            // verre teinté : sombre, avec ses reflets
            (_, Coat::Glaze) => 0.42 * shade.clamp(0.5, 1.6),
            (true, _) => shade.clamp(0.6, 1.25),
            _ => shade,
        };
        // un dedans presque gris reste presque gris
        let gray = if whole || neutral { 0.0 } else { (1.0 - hue_sat(old).1 / sat.max(0.01)).clamp(0.0, 1.0) };
        let level = luminance(target);
        for k in 0..3 {
            c[k] = ((target[k] + (level - target[k]) * gray) * shade).clamp(0.0, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paint_keeps_checks_and_changes_the_rest() {
        let taxi = [0.73, 0.392, 0.004];
        let blue = [0.02, 0.1, 0.6];
        // peinture, damier noir, peinture à l'ombre
        let mut cols = vec![[0.73, 0.392, 0.004, 1.0], [0.01, 0.01, 0.01, 1.0], [0.365, 0.196, 0.002, 1.0]];
        recolor(&mut cols, taxi, blue, Coat::Paint);
        assert!((cols[0][2] - 0.6).abs() < 0.02 && cols[0][0] < 0.05);
        assert_eq!(cols[1], [0.01, 0.01, 0.01, 1.0]);
        assert!((cols[2][2] - 0.3).abs() < 0.02);
        // un pare-chocs noir : inchangé par la couleur de la voiture, teinté par la sienne
        let mut bumper = vec![[0.01, 0.01, 0.01, 1.0]; 4];
        recolor(&mut bumper, taxi, blue, Coat::Paint);
        assert_eq!(bumper[0][2], 0.01);
        recolor(&mut bumper, taxi, blue, Coat::Whole);
        assert!((bumper[0][2] - 0.6).abs() < 0.02);
    }

    #[test]
    fn unknown_numbers_are_dropped() {
        let look = CarLook { body: 200, parts: [3, 11, 0, 10, 0, 0, 0, 99], solid_glass: true, hat: 77, tyre: 11, shell: 5 << 24, rim: 200, trunk: 77 }.sanitized();
        assert_eq!(look, CarLook { body: 0, parts: [3, 0, 0, 10, 0, 0, 0, 0], solid_glass: true, hat: 0, tyre: 0, shell: 0, rim: 0, trunk: 0 });
        assert_eq!(CarLook::unpack(look.pack()), look);
        // voiture de police : le noir change, le blanc et l'étoile restent
        let black = [0.011, 0.011, 0.013];
        let mut police = [[0.012, 0.012, 0.0145, 1.0], [0.79, 0.81, 0.85, 1.0], [0.89, 0.51, 0.02, 1.0]];
        recolor(&mut police, black, [0.012, 0.07, 0.62], Coat::Paint);
        assert!(police[0][2] > police[0][0] * 3.0 && police[0][2] > 0.2);
        assert_eq!(police[1], [0.79, 0.81, 0.85, 1.0]);
        assert_eq!(police[2], [0.89, 0.51, 0.02, 1.0]);
        // une voiture enregistrée par une version plus ancienne s'ouvre
        assert_eq!(serde_json::from_str::<CarLook>("{\"body\":4}").unwrap(), CarLook { body: 4, ..default() });
    }

    #[test]
    fn free_colors_travel_and_paint_one_piece() {
        let ink = free_tint(Color::srgb_u8(12, 200, 77));
        assert_eq!(garage_color(ink).unwrap().1.to_srgba().to_u8_array_no_alpha(), [12, 200, 77]);
        let mut look = CarLook::default();
        look.paint_target(1, ink);
        look.paint_target(SHELL_TARGET, 3);
        look.paint_target(6, 2);
        look.paint_target(TRUNK_TARGET, 9);
        assert_eq!(CarLook::unpack(look.pack()), look);
        assert_eq!((look.part(PartKind::Capot), look.part(PartKind::Carrosserie), look.part(PartKind::PorteGauche)), (ink, 3, 0));
        assert_eq!(look.part(PartKind::Coffre), 9);
        // toute la voiture : la peinture est la même partout, le pare-brise garde la sienne
        look.paint_target(0, 7);
        assert_eq!(look, CarLook { body: 7, parts: [0, 0, 0, 0, 0, 2, 0, 0], ..default() });
    }
}
