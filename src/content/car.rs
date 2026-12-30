//! Contrat « voiture » : une voiture = un fichier `assets/cars/<id>.json`.
//!
//! Le fichier décrit l'apparence (modèle simple ou voxel en pièces .glb),
//! le gabarit (roues, caisse, toit : ce qui touche le sol et les autres) et
//! quelques détails (icône, couleur des éclats, roquette). Les réglages de
//! conduite (moteur, adhérence, masse...) ne sont PAS dans le fichier : ils
//! sont communs à toutes les voitures, pour que la sensation au volant soit
//! la même partout. Le gabarit est borné (voir `sanitized`) pour qu'aucune
//! voiture ne puisse tricher par sa forme.

use crate::vehicle::tyres::TyreStyle;
use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock, RwLock};

pub(crate) const CAR_FORMAT: &str = "ring_racers_car";
pub(crate) const CAR_VERSION: u32 = 1;
pub(crate) const CARS_DIR: &str = "assets/cars";

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct CarDef {
    pub(crate) format: String,
    pub(crate) version: u32,
    /// Identifiant unique (nom du fichier sans .json)
    pub(crate) id: String,
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) author: String,
    /// Icône du menu de choix (chemin dans assets/)
    #[serde(default)]
    pub(crate) icon: String,
    pub(crate) model: CarModelKind,
    pub(crate) wheels: WheelsDef,
    pub(crate) body: BoxDef,
    pub(crate) roof: RoofDef,
    /// Hauteur du centre de gravité (m)
    pub(crate) com_y: f32,
    /// Couleur (linéaire) des éclats de carrosserie
    pub(crate) paint: [f32; 3],
    /// Modèle de roquette tiré (0 rouge, 1 vert, 2 jaune)
    #[serde(default)]
    pub(crate) rocket_style: u8,
    /// Phares (absent : placés d'après la carrosserie)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) lights: Option<LightsDef>,
    /// Gyrophare (police, secours...)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) beacons: Vec<BeaconDef>,
    /// Pot d'échappement (absent : placé d'après la carrosserie)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) exhaust: Option<ExhaustDef>,
    /// Dessin des pneus (vehicle/tyres.rs) : route, crampons ou slick
    #[serde(default)]
    pub(crate) tyre: TyreStyle,
    /// Sa jante (vehicle/rims.rs) ; une autre peut être choisie au Garage
    #[serde(default)]
    pub(crate) rim: String,
    /// Où se pose le chapeau (absent : au milieu du toit)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) hat: Option<[f32; 3]>,
    /// Échelle coulissante (pompiers), voir vehicle/ladder.rs
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) ladder: Option<LadderDef>,
}

/// Échelle sur le toit, vers l'avant : hauteur et place (z) de son axe,
/// longueur du grand tronçon et jusqu'où va le petit, replié (m) ; une fois
/// sortie, de combien il glisse (m) et à quel angle elle se lève (degrés)
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub(crate) struct LadderDef {
    pub(crate) y: f32,
    pub(crate) z: f32,
    pub(crate) length: f32,
    pub(crate) tip: f32,
    pub(crate) reach: f32,
    pub(crate) angle: f32,
}

/// Pot d'échappement : une sortie de chaque côté (±x), ou une seule au milieu
/// (x = 0) ; hauteur, bout (z), rayon (m). La fumée et les flammes en sortent.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub(crate) struct ExhaustDef {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) z: f32,
    pub(crate) size: f32,
    /// Milieu des deux sorties (0 : celui de la voiture)
    #[serde(default, skip_serializing_if = "is_zero")]
    pub(crate) center: f32,
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

impl ExhaustDef {
    pub(crate) fn tips(&self) -> Vec<Vec3> {
        let at = |x: f32| Vec3::new(self.center + x, self.y, self.z);
        if self.x > 0.01 { vec![at(-self.x), at(self.x)] } else { vec![at(0.0)] }
    }
}

/// Phares avant et feux arrière ; couleurs propres à la voiture (sRGB, absent :
/// celles des réglages)
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub(crate) struct LightsDef {
    pub(crate) front: LampDef,
    pub(crate) rear: LampDef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) front_color: Option<[f32; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) rear_color: Option<[f32; 3]>,
    /// Verre des phares éteints (absent : gris clair)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) front_off: Option<[f32; 3]>,
    /// Doubles phares : un verre carré à chaque bout de la largeur
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) front_pair: bool,
}

/// Un feu de gyrophare : centre, demi-tailles (m), couleur (sRGB) ; les feux
/// pairs et impairs de la liste s'allument chacun leur tour
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub(crate) struct BeaconDef {
    pub(crate) center: [f32; 3],
    pub(crate) half: [f32; 3],
    pub(crate) color: [f32; 3],
}

/// Une paire de phares : centre (±x, y), face visible (z), taille (m)
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub(crate) struct LampDef {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) z: f32,
    pub(crate) width: f32,
    pub(crate) height: f32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(tag = "kind")]
pub(crate) enum CarModelKind {
    /// La voiture d'origine, faite de formes simples
    #[serde(rename = "simple")]
    Simple,
    /// Voiture voxel en pièces détachables : fichiers `<prefix>_<pièce>.glb`
    /// (carrosserie, parebrise, vitres, parechoc_av, parechoc_ar, capot,
    /// porte_g, porte_d) et `<prefix>_roue.glb` ; `parts` donne le centre et
    /// les demi-tailles de chaque pièce dans le repère de la voiture
    #[serde(rename = "voxel")]
    Voxel { prefix: String, parts: BTreeMap<String, PartGeom> },
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub(crate) struct PartGeom {
    pub(crate) center: [f32; 3],
    pub(crate) half: [f32; 3],
}

/// Roues : rayon, écart latéral (±x), position des essieux (avant = -z)
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub(crate) struct WheelsDef {
    pub(crate) radius: f32,
    pub(crate) x: f32,
    pub(crate) front_z: f32,
    pub(crate) rear_z: f32,
}

/// Boîte : demi-largeur, bas, haut, avant (z), arrière (z)
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub(crate) struct BoxDef {
    pub(crate) half_width: f32,
    pub(crate) bottom: f32,
    pub(crate) top: f32,
    pub(crate) front: f32,
    pub(crate) rear: f32,
}

/// Toit : demi-largeur, hauteur du haut, avant (z), arrière (z)
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
pub(crate) struct RoofDef {
    pub(crate) half_width: f32,
    pub(crate) top: f32,
    pub(crate) front: f32,
    pub(crate) rear: f32,
}

impl CarDef {
    pub(crate) fn is_voxel(&self) -> bool {
        matches!(self.model, CarModelKind::Voxel { .. })
    }

    /// Préfixe des fichiers .glb (voitures voxel)
    pub(crate) fn prefix(&self) -> Option<&str> {
        match &self.model {
            CarModelKind::Voxel { prefix, .. } => Some(prefix),
            CarModelKind::Simple => None,
        }
    }

    /// Centre et demi-tailles d'une pièce (voitures voxel)
    pub(crate) fn part(&self, kind: PartKind) -> (Vec3, Vec3) {
        if let CarModelKind::Voxel { parts, .. } = &self.model {
            if let Some(g) = parts.get(kind.file_suffix()) {
                return (Vec3::from(g.center), Vec3::from(g.half));
            }
        }
        // (pièce absente du fichier : une petite boîte au milieu de la caisse)
        let b = &self.body;
        (Vec3::new(0.0, (b.bottom + b.top) * 0.5, (b.front + b.rear) * 0.5), Vec3::splat(0.1))
    }

    /// A-t-elle cette pièce ? Seul le coffre peut manquer (4x4, monoplace...)
    pub(crate) fn has_part(&self, kind: PartKind) -> bool {
        match &self.model {
            CarModelKind::Voxel { parts, .. } => kind != PartKind::Coffre || parts.contains_key(kind.file_suffix()),
            _ => !kind.is_panel(),
        }
    }

    /// Gabarit physique (utilisé par la physique commune)
    pub(crate) fn dims(&self) -> CarDims {
        let w = &self.wheels;
        CarDims {
            wheel_r: w.radius,
            wheels: [(-w.x, w.front_z), (w.x, w.front_z), (-w.x, w.rear_z), (w.x, w.rear_z)],
            com_y: self.com_y,
            body: (self.body.half_width, self.body.bottom, self.body.top, self.body.front, self.body.rear),
            roof: (self.roof.half_width, self.roof.top, self.roof.front, self.roof.rear),
        }
    }

    /// Gabarit ramené dans des limites raisonnables : une voiture ne doit
    /// pas pouvoir gagner par sa forme (minuscule, immense, centre de
    /// gravité au ras du sol...)
    pub(crate) fn sanitized(mut self) -> Self {
        let w = &mut self.wheels;
        w.radius = w.radius.clamp(0.3, 0.8);
        w.x = w.x.clamp(0.6, 1.1);
        w.front_z = w.front_z.clamp(-2.0, -0.7);
        w.rear_z = w.rear_z.clamp(0.7, 2.0);
        let b = &mut self.body;
        b.half_width = b.half_width.clamp(0.6, 1.1);
        b.front = b.front.clamp(-2.6, -1.3);
        b.rear = b.rear.clamp(1.3, 2.6);
        b.bottom = b.bottom.clamp(0.05, 0.6);
        b.top = b.top.clamp(b.bottom + 0.3, 1.6);
        let r = &mut self.roof;
        r.half_width = r.half_width.clamp(0.3, b.half_width);
        r.top = r.top.clamp(b.top, 2.2);
        r.front = r.front.clamp(b.front, b.rear);
        r.rear = r.rear.clamp(r.front, b.rear);
        self.com_y = self.com_y.clamp(0.4, 0.9);
        self.rocket_style = self.rocket_style.min(ROCKET_STYLES as u8 - 1);
        if let Some(l) = &mut self.lights {
            for lamp in [&mut l.front, &mut l.rear] {
                lamp.x = lamp.x.clamp(0.0, 1.2);
                lamp.y = lamp.y.clamp(0.0, 2.5);
                lamp.z = lamp.z.clamp(-3.0, 3.0);
                lamp.width = lamp.width.clamp(0.03, 1.2);
                lamp.height = lamp.height.clamp(0.03, 1.0);
            }
        }
        if let Some(e) = &mut self.exhaust {
            // (il ne doit presque pas dépasser : il traverserait les murs)
            e.x = e.x.clamp(0.0, self.body.half_width - 0.1);
            let room = self.body.half_width - 0.1 - e.x;
            e.center = e.center.clamp(-room, room);
            e.y = e.y.clamp(self.body.bottom, self.roof.top);
            e.z = e.z.clamp(0.0, self.body.rear + 0.05);
            e.size = e.size.clamp(0.05, 0.2);
        }
        if let Some(h) = &mut self.hat {
            *h = [h[0].clamp(-1.0, 1.0), h[1].clamp(0.3, 2.5), h[2].clamp(-2.5, 2.5)];
        }
        if let Some(l) = &mut self.ladder {
            // (repliée, elle ne doit pas dépasser de la voiture)
            l.y = l.y.clamp(0.3, 2.5);
            l.z = l.z.clamp(-1.0, 2.6);
            l.length = l.length.clamp(0.3, l.z + 2.6);
            l.tip = l.tip.clamp(0.3, l.z + 2.6);
            l.reach = l.reach.clamp(0.0, l.length);
            l.angle = l.angle.clamp(0.0, 80.0);
        }
        self
    }

    /// Dessous du chapeau (repère de la voiture)
    pub(crate) fn hat_place(&self) -> Vec3 {
        self.hat.map_or(Vec3::new(0.0, self.roof.top, (self.roof.front + self.roof.rear) * 0.5), Vec3::from)
    }

    /// Pot d'échappement (à défaut : aux deux coins, en bas)
    pub(crate) fn exhaust(&self) -> ExhaustDef {
        self.exhaust.unwrap_or_else(|| {
            let b = &self.body;
            ExhaustDef { x: b.half_width * 0.6, y: b.bottom + 0.14, z: b.rear + 0.04, size: 0.11, center: 0.0 }
        })
    }

    /// Phares de la voiture (à défaut : aux coins de la carrosserie)
    pub(crate) fn lights(&self) -> LightsDef {
        self.lights.unwrap_or_else(|| {
            let b = &self.body;
            let at = |z: f32| LampDef { x: b.half_width * 0.66, y: b.bottom + (b.top - b.bottom) * 0.6, z, width: 0.3, height: 0.15 };
            LightsDef { front: at(b.front), rear: at(b.rear), front_color: None, rear_color: None, front_off: None, front_pair: false }
        })
    }

    #[allow(dead_code)] // (servira à l'éditeur de voitures et de modes)
    pub(crate) fn to_json(&self) -> String {
        compact_arrays(&serde_json::to_string_pretty(self).unwrap_or_default())
    }
}

/// Phares des voitures livrées avec le jeu : posés sur les voxels qui les
/// représentent
fn builtin_lights(id: &str) -> Option<LightsDef> {
    let lamp = |(x, y, z, width, height): (f32, f32, f32, f32, f32)| LampDef { x, y, z, width, height };
    let (front, rear) = match id {
        "origine" => ((0.55, 0.75, -1.8, 0.36, 0.17), (0.55, 0.75, 1.8, 0.36, 0.17)),
        "4x4" => ((0.6, 0.975, -2.25, 0.3, 0.15), (0.6, 1.125, 2.25, 0.3, 0.15)),
        "bolide" => ((0.525, 0.525, -2.1, 0.45, 0.15), (0.525, 0.675, 2.1, 0.45, 0.15)),
        "taxi" => ((0.45, 0.675, -1.65, 0.3, 0.15), (0.45, 0.825, 1.65, 0.3, 0.15)),
        _ => return None,
    };
    Some(LightsDef { front: lamp(front), rear: lamp(rear), front_color: None, rear_color: None, front_off: None, front_pair: false })
}

/// Les voitures livrées avec le jeu (et utilisées si leur fichier manque)
pub(crate) fn builtin_cars() -> Vec<CarDef> {
    let new = |id: &str, name: &str, icon: &str, model: CarModelKind, wheels: WheelsDef, body: BoxDef, roof: RoofDef, com_y: f32, paint: [f32; 3], rocket: u8| CarDef {
        format: CAR_FORMAT.into(),
        version: CAR_VERSION,
        id: id.into(),
        name: name.into(),
        author: "Ring Racers".into(),
        icon: icon.into(),
        model,
        wheels,
        body,
        roof,
        com_y,
        paint,
        rocket_style: rocket,
        lights: builtin_lights(id),
        beacons: Vec::new(),
        exhaust: None,
        hat: None,
        ladder: None,
        tyre: TyreStyle::default(),
        rim: match id {
            "bolide" => "turbine",
            "4x4" => "tout_terrain",
            "taxi" => "enjoliveur",
            _ => "cinq_branches",
        }
        .into(),
    };
    let voxel = |prefix: &str, parts: &[([f32; 3], [f32; 3])]| CarModelKind::Voxel {
        prefix: prefix.into(),
        parts: PartKind::ALL
            .iter()
            .zip(parts)
            .map(|(k, (c, h))| (k.file_suffix().to_string(), PartGeom { center: *c, half: *h }))
            .collect(),
    };
    let bx = |half_width: f32, bottom: f32, top: f32, front: f32, rear: f32| BoxDef { half_width, bottom, top, front, rear };
    let rf = |half_width: f32, top: f32, front: f32, rear: f32| RoofDef { half_width, top, front, rear };
    let wh = |radius: f32, x: f32, front_z: f32, rear_z: f32| WheelsDef { radius, x, front_z, rear_z };
    vec![
        new(
            "origine",
            "Origine",
            "icons/voiture_origine.png",
            CarModelKind::Simple,
            wh(WHEEL_RADIUS, 0.95, -1.2, 1.2),
            bx(0.9, 0.4, 1.0, -1.8, 1.8),
            rf(0.7, 1.45, -0.6, 1.0),
            COM_Y,
            [0.2, 0.3, 0.6],
            0,
        ),
        new(
            "bolide",
            "Bolide",
            "icons/voiture_bolide.png",
            voxel(
                "models/bolide",
                &[
                    ([0.0, 0.675, 0.0], [0.9, 0.525, 2.1]),
                    ([0.0, 0.975, -0.525], [0.6, 0.075, 0.075]),
                    ([0.075, 0.975, 0.15], [0.675, 0.075, 0.6]),
                    ([0.0, 0.225, -2.025], [0.9, 0.075, 0.075]),
                    ([0.0, 0.525, 1.95], [0.9, 0.375, 0.15]),
                    ([0.0, 0.525, -1.275], [0.75, 0.075, 0.675]),
                    ([-0.75, 0.45, 0.075], [0.15, 0.3, 0.675]),
                    ([0.825, 0.45, 0.075], [0.075, 0.3, 0.675]),
                ],
            ),
            wh(0.45, 0.825, -1.2, 1.35),
            bx(0.85, 0.15, 0.75, -2.1, 2.1),
            rf(0.65, 1.2, -0.6, 0.75),
            0.45,
            [0.462, 0.004, 0.003],
            0,
        ),
        new(
            "4x4",
            "4x4",
            "icons/voiture_4x4.png",
            voxel(
                "models/4x4",
                &[
                    ([0.0, 1.125, 0.0], [0.9, 0.825, 2.25]),
                    ([0.0, 1.5, -0.825], [0.6, 0.15, 0.075]),
                    ([0.0, 1.5, -0.225], [0.75, 0.15, 0.525]),
                    ([0.0, 0.525, -2.25], [0.9, 0.225, 0.15]),
                    ([0.0, 0.375, 2.175], [0.9, 0.075, 0.075]),
                    ([0.0, 0.975, -1.575], [0.75, 0.075, 0.675]),
                    ([-0.75, 0.9, -0.15], [0.15, 0.45, 0.45]),
                    ([0.75, 0.9, -0.15], [0.15, 0.45, 0.45]),
                ],
            ),
            wh(0.6, 0.9, -1.2, 1.35),
            bx(0.9, 0.3, 1.2, -2.35, 2.25),
            rf(0.75, 1.8, -0.9, 0.3),
            0.7,
            [0.025, 0.133, 0.02],
            1,
        ),
        new(
            "taxi",
            "Taxi",
            "icons/voiture_taxi.png",
            voxel(
                "models/taxi",
                &[
                    ([0.0, 0.975, 0.0], [0.75, 0.825, 1.65]),
                    ([0.0, 1.275, -0.675], [0.45, 0.225, 0.075]),
                    ([0.0, 1.275, 0.225], [0.6, 0.225, 0.825]),
                    ([0.0, 0.45, -1.5], [0.75, 0.3, 0.15]),
                    ([0.0, 0.45, 1.575], [0.75, 0.3, 0.075]),
                    ([0.0, 0.675, -1.125], [0.6, 0.075, 0.375]),
                    ([-0.6, 0.6, 0.075], [0.15, 0.45, 0.525]),
                    ([0.6, 0.6, 0.075], [0.15, 0.45, 0.525]),
                ],
            ),
            wh(0.45, 0.75, -0.9, 1.05),
            bx(0.75, 0.15, 0.9, -1.65, 1.65),
            rf(0.6, 1.7, -0.75, 1.05),
            0.6,
            [0.73, 0.392, 0.004],
            2,
        ),
    ]
}

/// Voitures qui ont changé d'identifiant : (ancien, nouveau). L'ancien reste
/// compris dans les sauvegardes ; son fichier, s'il traîne encore, est ignoré.
const RENAMED: [(&str, &str); 1] = [("bmw", "berline")];

/// Identifiant actuel d'une voiture
pub(crate) fn current_id(id: &str) -> &str {
    RENAMED.iter().find(|(old, _)| *old == id).map_or(id, |(_, new)| new)
}

/// Charge les voitures : celles du jeu (dans cet ordre), remplacées par leur
/// fichier s'il existe, puis les autres fichiers du dossier, triés par nom.
/// L'ordre donne le numéro de modèle utilisé en jeu et sur le réseau.
pub(crate) fn load_cars() -> (Vec<CarDef>, Vec<String>) {
    let mut cars = builtin_cars();
    let mut errors = Vec::new();
    let mut extra = Vec::new();
    for (id, text) in read_json_dir(CARS_DIR) {
        if current_id(&id) != id {
            continue;
        }
        match serde_json::from_str::<CarDef>(&text) {
            Ok(c) if c.format == CAR_FORMAT => {
                let mut c = c.sanitized();
                c.id = id.clone();
                match cars.iter_mut().find(|b| b.id == id) {
                    Some(b) => *b = c,
                    None => extra.push(c),
                }
            }
            Ok(_) => errors.push(format!("{CARS_DIR}/{id}.json : ce n'est pas une voiture")),
            Err(e) => errors.push(format!("{CARS_DIR}/{id}.json : {e}")),
        }
    }
    extra.sort_by(|a, b| a.id.cmp(&b.id));
    cars.extend(extra);
    cars.truncate(255);
    (cars, errors)
}

static CARS: LazyLock<RwLock<Arc<Vec<CarDef>>>> = LazyLock::new(|| {
    let (cars, errors) = load_cars();
    for e in errors {
        warn!("Voiture ignorée : {e}");
    }
    RwLock::new(Arc::new(cars))
});

/// Remplace la liste des voitures (partie en réseau : celles de l'hôte ; en
/// revenant aux menus : les nôtres). Voir aussi `CarsVersion`.
pub(crate) fn set_cars(list: Vec<CarDef>) {
    let list = Arc::new(list);
    match CARS.write() {
        Ok(mut g) => *g = list,
        Err(e) => *e.into_inner() = list,
    }
}

/// Change à chaque remplacement de la liste des voitures (les modèles 3D
/// sont alors rechargés)
#[derive(Resource, Default)]
pub(crate) struct CarsVersion(pub(crate) u64);

impl CarDef {
    /// Voiture jouable sur ce PC : une voiture voxel dont on n'a pas les
    /// modèles 3D (voiture de l'hôte) est dessinée en voiture simple, avec
    /// le même gabarit (même physique)
    pub(crate) fn playable_here(mut self) -> Self {
        if let Some(p) = self.prefix() {
            let path = std::path::Path::new("assets").join(format!("{p}_roue.glb"));
            if !path.exists() {
                warn!("Voiture {} : modèles 3D absents sur ce PC, dessinée en voiture simple", self.id);
                self.model = CarModelKind::Simple;
            }
        }
        self
    }
}

/// Toutes les voitures disponibles (index = numéro de modèle)
pub(crate) fn cars() -> Arc<Vec<CarDef>> {
    CARS.read().map(|c| c.clone()).unwrap_or_else(|e| e.into_inner().clone())
}

/// La voiture d'un numéro de modèle (la première si le numéro est inconnu)
pub(crate) fn car_def(model: u8) -> CarDef {
    let all = cars();
    all.get(model as usize).or_else(|| all.first()).cloned().expect("au moins une voiture")
}

pub(crate) fn car_count() -> u8 {
    cars().len().min(255) as u8
}

/// Numéro de modèle d'une voiture d'après son identifiant
pub(crate) fn car_index(id: &str) -> Option<u8> {
    let id = current_id(id);
    cars().iter().position(|c| c.id == id).map(|i| i as u8)
}

/// Gabarit physique d'un numéro de modèle
pub(crate) fn car_dims(model: u8) -> CarDims {
    let all = cars();
    all.get(model as usize).or_else(|| all.first()).map(|c| c.dims()).expect("au moins une voiture")
}

/// Contenu (identifiant, texte) des fichiers .json d'un dossier
pub(crate) fn read_json_dir(dir: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Some(id) = path.file_stem().and_then(|s| s.to_str()).map(|s| s.to_string()) else { continue };
            if let Ok(text) = std::fs::read_to_string(&path) {
                out.push((id, text));
            }
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une voiture renommée se retrouve sous son ancien identifiant
    #[test]
    fn renamed_cars_are_found() {
        for (old, new) in RENAMED {
            assert!(car_index(new).is_some() && car_index(old) == car_index(new), "{old}");
            assert!(!cars().iter().any(|c| c.id == old), "{old}");
        }
    }

    /// Chaque voiture du jeu : fichiers présents, gabarit dans les limites, et
    /// aucune pièce hors de ses boîtes de collision
    #[test]
    fn every_car_fits_its_boxes() {
        let (cars, errors) = load_cars();
        assert!(errors.is_empty(), "{errors:?}");
        for c in &cars {
            assert_eq!(*c, c.clone().sanitized(), "{} : gabarit hors limites", c.id);
            assert!(std::path::Path::new("assets").join(&c.icon).exists(), "{} : icône", c.id);
            let CarModelKind::Voxel { prefix, parts } = &c.model else { continue };
            let there = |name: &str| std::path::Path::new(&format!("assets/{prefix}_{name}.glb")).exists();
            assert!(there("roue"), "{} : roue", c.id);
            for k in PartKind::ALL {
                // (le coffre est facultatif, mais jamais oublié d'un côté)
                assert_eq!(there(k.file_suffix()), c.has_part(k), "{} : {}", c.id, k.file_suffix());
            }
            // (sans jante en métal, la roue garderait sa gomme en cubes : `fit_tyres`)
            let wheel = std::fs::read(format!("assets/{prefix}_roue.glb")).unwrap();
            let end = 20 + u32::from_le_bytes(wheel[12..16].try_into().unwrap()) as usize;
            let gltf: serde_json::Value = serde_json::from_slice(&wheel[20..end]).unwrap();
            let metal = gltf["meshes"][0]["primitives"].as_array().unwrap().iter().any(|p| {
                gltf["materials"][p["material"].as_u64().unwrap() as usize]["pbrMetallicRoughness"]["metallicFactor"].as_f64().unwrap_or(1.0) > 0.5
            });
            assert!(metal, "{} : jante sans métal", c.id);
            let (b, top) = (&c.body, c.roof.top.max(c.body.top));
            for (name, p) in parts {
                let over = [
                    p.center[0].abs() + p.half[0] - b.half_width,
                    p.center[1] + p.half[1] - top,
                    b.front - (p.center[2] - p.half[2]),
                    p.center[2] + p.half[2] - b.rear,
                ];
                // (une case de tolérance : gyrophare, pare-buffle, spoiler)
                assert!(over.iter().all(|o| *o <= 0.16), "{} : {name} dépasse de {over:?}", c.id);
            }
        }
    }
}
