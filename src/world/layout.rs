//! Tracé du circuit : forme de la piste (ligne centrale fermée), largeur,
//! zones, bosses, props... et format de fichier (JSON) des circuits.
//!
//! Tout le jeu raisonne en coordonnées « de piste » (u, r) :
//! - `u` (dans [0, TAU)) : position le long de la boucle, dans le sens de la
//!   course. Sur l'anneau d'origine, c'est exactement l'angle autour du centre.
//! - `r` : position en travers. `r = mid_r()` sur la ligne centrale,
//!   `inner_r()` et `outer_r()` sur les deux murs. Sur l'anneau, c'est le rayon.
//!
//! `mid_r()` vaut longueur / TAU : un écart de `du` le long de la piste fait
//! donc `du * mid_r()` mètres (comme sur un cercle), quelle que soit la forme.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use crate::*;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, LazyLock, OnceLock, RwLock};

// ───────────────────────────── Format de fichier ─────────────────────────────

/// Identifiant du format (premier champ des fichiers .json de circuit)
pub(crate) const CIRCUIT_FORMAT: &str = "ring_racers_circuit";
pub(crate) const CIRCUIT_VERSION: u32 = 1;
/// Dossier des circuits enregistrés (à côté des autres fichiers du jeu)
pub(crate) const CIRCUITS_DIR: &str = "assets/circuits";
/// Dossier des objets importables (.glb, .gltf, .obj)
pub(crate) const PROPS_DIR: &str = "assets/props";
/// Nom réservé du circuit de base (non modifiable, non supprimable)
/// Demi-largeur de piste la plus grande (m)
pub(crate) const HALF_WIDTH_MAX: f32 = 60.0;
pub(crate) const BASE_CIRCUIT_ID: &str = "base";
/// La planète (`src/sphere`) : elle aussi vient du code, sans fichier
pub(crate) const PLANET_CIRCUIT_ID: &str = "planete";

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct CircuitData {
    /// Toujours "ring_racers_circuit"
    pub(crate) format: String,
    /// Version du format (1)
    pub(crate) version: u32,
    /// Nom affiché
    pub(crate) name: String,
    /// Auteur : « pseudo#identifiant » du joueur qui l'a créé
    #[serde(default)]
    pub(crate) author: String,
    /// Forme de la piste
    pub(crate) shape: ShapeData,
    /// Largeur de la piste, d'un mur à l'autre (m)
    pub(crate) track_width: f32,
    /// Ligne de départ / arrivée : position le long de la boucle (0..1)
    pub(crate) start: f32,
    /// Position de départ du camion le long de son trajet (0..1)
    pub(crate) truck_start: f32,
    /// Zones de la piste, chacune entre sa ligne de début et sa ligne de fin
    pub(crate) zones: Vec<ZoneData>,
    /// Bosses (hauteur > 0) et creux (hauteur < 0)
    pub(crate) bumps: Vec<BumpData>,
    /// Décor : zones peintes (arbres...) et objets posés un par un
    pub(crate) props: PropsData,
    /// Piste retouchée au pinceau (ajouts, gomme), dans l'ordre (absent des
    /// circuits faits avant le pinceau)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) paint: Vec<TrackBrush>,
    /// Rayon (m) des raccords arrondis entre les traits du pinceau
    #[serde(default = "default_round")]
    pub(crate) paint_round: f32,
    /// Trajet du camion déplacé par d'autres routes : ses étapes, dans l'ordre
    /// (absent : il suit la piste d'origine)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) truck_via: Vec<TruckVia>,
    /// Stations essence posées sur la piste
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) stations: Vec<StationData>,
    /// Tremplins en voxels, sur la piste ou à côté
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) tremplins: Vec<TremplinData>,
    /// Boosters posés au sol
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) boosters: Vec<BoostPadData>,
    /// Ciel du circuit et sa lumière (`SkyDef::id`, ou "uni") ; absent :
    /// grand jour
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) sky: Option<String>,
    /// Circuit en forme de planète (`src/sphere`) : le reste ne compte pas
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) planet: bool,
    /// Terrain d'essai de la boue (`fx/mud_lab.rs`) : jamais dans un fichier
    #[serde(skip)]
    pub(crate) lab: bool,
    /// Bac à sable du menu (`src/sandbox`) : absent de la liste des circuits
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) sandbox: bool,
    /// Bac de saison : il remplace l'autre entre ces deux dates (jour, mois),
    /// comprises ; peut passer par le nouvel an
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) season: Option<[[u8; 2]; 2]>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct ShapeData {
    /// Forme de départ choisie dans l'éditeur ("anneau", "ovale"... ou
    /// "libre" pour un dessin à main levée). Seulement indicatif : c'est
    /// `points` qui fait foi.
    pub(crate) preset: String,
    /// Points de contrôle de la ligne centrale (x, z en mètres), dans le sens
    /// de la course ; la boucle se referme toute seule (courbe lisse qui passe
    /// par tous les points)
    pub(crate) points: Vec<[f32; 2]>,
}

/// Règle de jeu d'une zone
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) enum ZoneKind {
    /// On y reçoit les objets
    #[serde(rename = "verte")]
    Pickup,
    /// Rien de spécial
    #[serde(rename = "neutre")]
    Neutral,
    /// Seul endroit où l'on peut utiliser ses objets
    #[serde(rename = "rouge")]
    Use,
}

/// Revêtement du sol (chacun avec ses propriétés : mollesse, ornières, boue projetée...)
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) enum Soil {
    /// Terre et herbe
    #[serde(rename = "herbe")]
    Grass,
    /// Béton : rien ne s'y marque
    #[serde(rename = "beton")]
    Concrete,
    /// Boue : très molle
    #[serde(rename = "boue")]
    Mud,
}

impl Soil {
    pub(crate) const ALL: [Soil; 3] = [Soil::Grass, Soil::Concrete, Soil::Mud];
    pub(crate) fn index(self) -> usize {
        match self {
            Soil::Grass => 0,
            Soil::Concrete => 1,
            Soil::Mud => 2,
        }
    }
    pub(crate) fn label(self) -> &'static str {
        match self {
            Soil::Grass => "Terre + herbe",
            Soil::Concrete => "Béton",
            Soil::Mud => "Boue",
        }
    }
}

impl ZoneKind {
    pub(crate) const ALL: [ZoneKind; 3] = [ZoneKind::Pickup, ZoneKind::Neutral, ZoneKind::Use];
    pub(crate) fn label(self) -> &'static str {
        match self {
            ZoneKind::Pickup => "Verte (objets)",
            ZoneKind::Neutral => "Neutre",
            ZoneKind::Use => "Rouge (tir)",
        }
    }
    pub(crate) fn zone(self) -> Zone {
        match self {
            ZoneKind::Pickup => Zone::Pickup,
            ZoneKind::Neutral => Zone::Neutral,
            ZoneKind::Use => Zone::Use,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct ZoneData {
    pub(crate) kind: ZoneKind,
    pub(crate) soil: Soil,
    /// Ligne de début et ligne de fin, le long de la boucle (0..1). Une zone
    /// peut passer par la ligne de départ (fin < début).
    pub(crate) start: f32,
    pub(crate) end: f32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct BumpData {
    /// Centre le long de la boucle (0..1)
    pub(crate) at: f32,
    /// Décalage du centre en travers de la piste (m, 0 = milieu)
    pub(crate) offset: f32,
    /// Longueur dans le sens de la piste (m)
    pub(crate) length: f32,
    /// Largeur en travers (m)
    pub(crate) width: f32,
    /// Hauteur (m) : positive = bosse, négative = creux
    pub(crate) height: f32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub(crate) struct PropsData {
    /// Zones peintes au pinceau : les props y apparaissent (hors de la piste)
    pub(crate) painted: Vec<PaintStroke>,
    /// Objets posés un par un
    pub(crate) objects: Vec<PropObject>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct PaintStroke {
    /// "arbre", ou le chemin d'un modèle importé ("props/rocher.glb")
    pub(crate) prop: String,
    pub(crate) x: f32,
    pub(crate) z: f32,
    pub(crate) radius: f32,
    /// Props pour 100 m²
    pub(crate) density: f32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct PropObject {
    /// "arbre", ou le chemin d'un modèle importé ("props/rocher.glb")
    pub(crate) model: String,
    /// Position (x, hauteur au-dessus du sol, z)
    pub(crate) pos: [f32; 3],
    /// Rotation en degrés autour de x, y (vertical), z
    pub(crate) rot: [f32; 3],
    pub(crate) scale: f32,
    /// Collisions simples (world/solids.rs) ; aucune : on passe au travers
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) solids: Vec<SolidData>,
}

/// Le prop intégré au jeu
pub(crate) const PROP_TREE: &str = "arbre";

impl CircuitData {
    /// Le circuit d'origine : l'anneau (rayons 30 à 50 m)
    pub(crate) fn base() -> Self {
        let mut c = CircuitData::from_preset(ShapePreset::Ring, 1.0, 1.0);
        c.name = "Circuit de base".into();
        c.author = "Ring Racers".into();
        c.track_width = OUTER_R - INNER_R;
        c.start = 0.0;
        c.truck_start = TRUCK_START_ANGLE / TAU;
        c.zones = vec![
            ZoneData { kind: ZoneKind::Pickup, soil: Soil::Grass, start: 0.0, end: 0.25 },
            ZoneData { kind: ZoneKind::Neutral, soil: Soil::Concrete, start: 0.25, end: 0.5 },
            ZoneData { kind: ZoneKind::Use, soil: Soil::Mud, start: 0.5, end: 1.0 },
        ];
        let mid = (INNER_R + OUTER_R) / 2.0;
        c.bumps = vec![
            BumpData { at: BUMP_CENTER / TAU, offset: 0.0, length: BUMP_WIDTH * mid, width: 60.0, height: BUMP_HEIGHT },
            BumpData { at: DIP_CENTER / TAU, offset: 0.0, length: DIP_WIDTH * mid, width: 60.0, height: -DIP_DEPTH },
        ];
        // les 40 arbres d'origine, autour de l'anneau
        for i in 0..40 {
            let t = i as f32;
            let angle = t * 2.399_963;
            let radius = if i % 2 == 0 {
                OUTER_R + 8.0 + (t * 7.13).sin().abs() * 30.0
            } else {
                (INNER_R - 8.0) - (t * 3.7).cos().abs() * 16.0
            };
            c.props.objects.push(PropObject {
                model: PROP_TREE.into(),
                pos: [radius * angle.cos(), 0.0, radius * angle.sin()],
                rot: [0.0; 3],
                scale: 1.0,
                solids: Vec::new(),
            });
        }
        c
    }

    /// Un nouveau circuit à partir d'une forme de base (taille et étirement : 1 = normal)
    pub(crate) fn from_preset(preset: ShapePreset, size: f32, stretch: f32) -> Self {
        let points = preset.points(size, stretch).into_iter().map(|p| [p.x, p.y]).collect();
        CircuitData {
            format: CIRCUIT_FORMAT.into(),
            version: CIRCUIT_VERSION,
            name: "Nouveau circuit".into(),
            author: String::new(),
            shape: ShapeData { preset: preset.id().into(), points },
            track_width: 16.0,
            start: 0.0,
            truck_start: 0.3,
            zones: vec![
                ZoneData { kind: ZoneKind::Pickup, soil: Soil::Grass, start: 0.0, end: 0.25 },
                ZoneData { kind: ZoneKind::Neutral, soil: Soil::Concrete, start: 0.25, end: 0.5 },
                ZoneData { kind: ZoneKind::Use, soil: Soil::Mud, start: 0.5, end: 1.0 },
            ],
            bumps: Vec::new(),
            props: PropsData::default(),
            paint: Vec::new(),
            paint_round: PAINT_ROUND,
            truck_via: Vec::new(),
            stations: Vec::new(),
            tremplins: Vec::new(),
            boosters: Vec::new(),
            sky: None,
            planet: false,
            lab: false,
            sandbox: false,
            season: None,
        }
    }

    /// La planète : sa taille et ses zones sont des réglages (« Sphère »)
    pub(crate) fn planet() -> Self {
        let mut c = Self::from_preset(ShapePreset::Ring, 1.0, 1.0);
        (c.name, c.planet, c.sky) = ("Planète (ébauche)".into(), true, Some("lune".into()));
        c
    }

    /// Terrain d'essai de la boue : un disque de 128 m, presque plat, avec un
    /// îlot au milieu, un camion et un PNJ à l'arrêt, une station, un booster devant un
    /// tremplin et un coin d'herbe
    pub(crate) fn mud_lab() -> Self {
        let mut c = Self::from_preset(ShapePreset::Ring, 0.85, 1.0);
        (c.name, c.lab, c.track_width) = ("Essai de boue".into(), true, 60.0);
        c.zones = vec![
            ZoneData { kind: ZoneKind::Use, soil: Soil::Mud, start: 0.0, end: 0.88 },
            ZoneData { kind: ZoneKind::Use, soil: Soil::Grass, start: 0.88, end: 1.0 },
        ];
        // (le milieu du camion en face du départ)
        (c.start, c.truck_start) = (0.12, 0.08);
        c.tremplins = vec![TremplinData { x: -34.0, z: 0.0, yaw: 0.0, length: 7.0, width: 6.0, height: 1.3 }];
        c.boosters = vec![BoostPadData { x: -34.0, z: 18.0, yaw: 0.0, length: 5.0, width: 4.0 }];
        c.stations = vec![StationData { x: 0.0, z: -34.0, yaw: -90.0 }];
        c
    }

    /// Le fichier JSON : lisible (une ligne par point), valeurs arrondies au cm
    pub(crate) fn to_json(&self) -> String {
        let mut c = self.clone();
        let r2 = |v: f32| (v * 100.0).round() / 100.0;
        let r4 = |v: f32| (v * 10000.0).round() / 10000.0;
        for p in &mut c.shape.points {
            *p = [r2(p[0]), r2(p[1])];
        }
        c.track_width = r2(c.track_width);
        c.start = r4(c.start);
        c.truck_start = r4(c.truck_start);
        for z in &mut c.zones {
            z.start = r4(z.start);
            z.end = r4(z.end);
        }
        for b in &mut c.bumps {
            b.at = r4(b.at);
            b.offset = r2(b.offset);
            b.length = r2(b.length);
            b.width = r2(b.width);
            b.height = r2(b.height);
        }
        for s in &mut c.props.painted {
            s.x = r2(s.x);
            s.z = r2(s.z);
            s.radius = r2(s.radius);
            s.density = r2(s.density);
        }
        for o in &mut c.props.objects {
            o.pos = o.pos.map(r2);
            o.rot = o.rot.map(r2);
            o.scale = r2(o.scale);
            for s in &mut o.solids {
                s.pos = s.pos.map(r4);
                s.size = s.size.map(r4);
                s.yaw = r2(s.yaw);
            }
        }
        for b in &mut c.paint {
            b.x = r2(b.x);
            b.z = r2(b.z);
            b.radius = r2(b.radius);
            b.to = b.to.map(|p| p.map(r2));
            b.radius_to = b.radius_to.map(r2);
            b.ring = b.ring.map(r2);
        }
        c.paint_round = r2(c.paint_round);
        for v in &mut c.truck_via {
            v.from = v.from.map(r2);
            v.to = v.to.map(r2);
        }
        for s in &mut c.stations {
            s.x = r2(s.x);
            s.z = r2(s.z);
            s.yaw = r2(s.yaw);
        }
        for t in &mut c.tremplins {
            for v in [&mut t.x, &mut t.z, &mut t.yaw, &mut t.length, &mut t.width, &mut t.height] {
                *v = r2(*v);
            }
        }
        for b in &mut c.boosters {
            for v in [&mut b.x, &mut b.z, &mut b.yaw, &mut b.length, &mut b.width] {
                *v = r2(*v);
            }
        }
        compact_arrays(&serde_json::to_string_pretty(&c).unwrap_or_default())
    }

    pub(crate) fn from_json(text: &str) -> Result<Self, String> {
        let c: CircuitData = serde_json::from_str(text).map_err(|e| format!("fichier illisible : {e}"))?;
        if c.format != CIRCUIT_FORMAT {
            return Err(format!("ce n'est pas un circuit (format « {} »)", c.format));
        }
        if c.shape.points.len() < 4 {
            return Err("forme de piste incomplète (moins de 4 points)".into());
        }
        Ok(c)
    }
}

/// Remet sur une seule ligne les tableaux qui ne contiennent que des nombres
/// (« [12.5, -3.0] » plutôt qu'un nombre par ligne)
pub(crate) fn compact_arrays(json: &str) -> String {
    let chars: Vec<char> = json.chars().collect();
    let mut out = String::with_capacity(json.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '[' {
            // tableau simple ? (pas d'objet ni de tableau dedans, pas de texte)
            let mut j = i + 1;
            let mut simple = true;
            while j < chars.len() && chars[j] != ']' {
                if matches!(chars[j], '[' | '{' | '"') {
                    simple = false;
                    break;
                }
                j += 1;
            }
            if simple && j < chars.len() {
                let inner: String = chars[i + 1..j].iter().collect();
                let items: Vec<&str> = inner.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
                out.push('[');
                out.push_str(&items.join(", "));
                out.push(']');
                i = j + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

// ───────────────────────────── Circuits enregistrés ─────────────────────────────

/// Nom de fichier sûr tiré d'un nom de circuit
pub(crate) fn circuit_file_id(name: &str) -> String {
    let mut s: String = name
        .trim()
        .chars()
        .map(|c| match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' => c.to_ascii_lowercase(),
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' => 'e',
            'à' | 'â' | 'ä' | 'À' | 'Â' => 'a',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            _ => '_',
        })
        .collect();
    while s.contains("__") {
        s = s.replace("__", "_");
    }
    let s = s.trim_matches('_').to_string();
    if s.is_empty() || s == BASE_CIRCUIT_ID || s == PLANET_CIRCUIT_ID {
        "circuit".into()
    } else {
        s
    }
}

/// Liste des circuits disponibles : (identifiant, nom affiché). Le circuit de
/// base vient toujours en premier.
pub(crate) fn list_circuits() -> Vec<(String, String)> {
    let mut out = vec![(BASE_CIRCUIT_ID.to_string(), "Circuit de base".to_string()), (PLANET_CIRCUIT_ID.to_string(), CircuitData::planet().name)];
    let mut found = Vec::new();
    if let Ok(dir) = std::fs::read_dir(CIRCUITS_DIR) {
        for entry in dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let Some(id) = path.file_stem().and_then(|s| s.to_str()).map(|s| s.to_string()) else { continue };
            let data = std::fs::read_to_string(&path).ok().and_then(|t| CircuitData::from_json(&t).ok());
            // (les bacs à sable du menu ne se jouent pas : `src/sandbox`)
            if data.as_ref().is_some_and(|c| c.sandbox) {
                continue;
            }
            let name = data.map_or_else(|| format!("{id} (illisible)"), |c| c.name);
            found.push((id, name));
        }
    }
    found.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    out.extend(found);
    out
}

pub(crate) fn load_circuit(id: &str) -> Result<CircuitData, String> {
    if id == BASE_CIRCUIT_ID {
        return Ok(CircuitData::base());
    }
    if id == PLANET_CIRCUIT_ID {
        return Ok(CircuitData::planet());
    }
    let path = format!("{CIRCUITS_DIR}/{id}.json");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("impossible de lire {path} : {e}"))?;
    CircuitData::from_json(&text)
}

/// Enregistre un circuit (jamais par-dessus le circuit de base) ; renvoie son identifiant
pub(crate) fn save_circuit(id: &str, data: &CircuitData) -> Result<String, String> {
    let id = if id == BASE_CIRCUIT_ID || id == PLANET_CIRCUIT_ID || id.is_empty() { circuit_file_id(&data.name) } else { id.to_string() };
    std::fs::create_dir_all(CIRCUITS_DIR).map_err(|e| format!("impossible de créer {CIRCUITS_DIR} : {e}"))?;
    let path = format!("{CIRCUITS_DIR}/{id}.json");
    std::fs::write(&path, data.to_json()).map_err(|e| format!("impossible d'écrire {path} : {e}"))?;
    Ok(id)
}

pub(crate) fn delete_circuit(id: &str) -> Result<(), String> {
    if id == BASE_CIRCUIT_ID || id == PLANET_CIRCUIT_ID {
        return Err("ce circuit ne peut pas être supprimé".into());
    }
    let path = format!("{CIRCUITS_DIR}/{id}.json");
    std::fs::remove_file(&path).map_err(|e| format!("impossible de supprimer {path} : {e}"))
}

/// Modèles importables trouvés dans assets/props (chemins relatifs à assets/)
pub(crate) fn list_prop_models() -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(dir) = std::fs::read_dir(PROPS_DIR) {
        for entry in dir.flatten() {
            let path = entry.path();
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            if matches!(ext.as_str(), "glb" | "gltf" | "obj") {
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    out.push(format!("props/{name}"));
                }
            }
        }
    }
    out.sort();
    out
}

// ───────────────────────────── Formes de base ─────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ShapePreset {
    Ring,
    Oval,
    Stadium,
    Square,
    Rectangle,
    Triangle,
    Hexagon,
    LShape,
    UShape,
    Bean,
    Peanut,
    Clover,
    Star,
    Egg,
}

impl ShapePreset {
    pub(crate) const ALL: [ShapePreset; 14] = [
        ShapePreset::Ring,
        ShapePreset::Oval,
        ShapePreset::Stadium,
        ShapePreset::Square,
        ShapePreset::Rectangle,
        ShapePreset::Triangle,
        ShapePreset::Hexagon,
        ShapePreset::LShape,
        ShapePreset::UShape,
        ShapePreset::Bean,
        ShapePreset::Peanut,
        ShapePreset::Clover,
        ShapePreset::Star,
        ShapePreset::Egg,
    ];

    pub(crate) fn id(self) -> &'static str {
        match self {
            ShapePreset::Ring => "anneau",
            ShapePreset::Oval => "ovale",
            ShapePreset::Stadium => "stade",
            ShapePreset::Square => "carre",
            ShapePreset::Rectangle => "rectangle",
            ShapePreset::Triangle => "triangle",
            ShapePreset::Hexagon => "hexagone",
            ShapePreset::LShape => "forme_l",
            ShapePreset::UShape => "forme_u",
            ShapePreset::Bean => "haricot",
            ShapePreset::Peanut => "cacahuete",
            ShapePreset::Clover => "trefle",
            ShapePreset::Star => "etoile",
            ShapePreset::Egg => "oeuf",
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            ShapePreset::Ring => "Anneau",
            ShapePreset::Oval => "Ovale",
            ShapePreset::Stadium => "Stade",
            ShapePreset::Square => "Carré arrondi",
            ShapePreset::Rectangle => "Rectangle arrondi",
            ShapePreset::Triangle => "Triangle arrondi",
            ShapePreset::Hexagon => "Hexagone",
            ShapePreset::LShape => "Forme en L",
            ShapePreset::UShape => "Forme en U",
            ShapePreset::Bean => "Haricot",
            ShapePreset::Peanut => "Cacahuète",
            ShapePreset::Clover => "Trèfle",
            ShapePreset::Star => "Étoile douce",
            ShapePreset::Egg => "Œuf",
        }
    }

    /// Points de contrôle de la ligne centrale (sens de la course = sens des
    /// angles croissants, comme l'anneau d'origine). `size` : échelle
    /// générale ; `stretch` : étirement (x plus long si > 1).
    pub(crate) fn points(self, size: f32, stretch: f32) -> Vec<Vec2> {
        let r = 40.0;
        let radial = |f: &dyn Fn(f32) -> f32, n: usize| -> Vec<Vec2> {
            (0..n)
                .map(|i| {
                    let a = i as f32 / n as f32 * TAU;
                    Vec2::new(a.cos(), a.sin()) * f(a)
                })
                .collect()
        };
        let pts: Vec<Vec2> = match self {
            ShapePreset::Ring => radial(&|_| r, 64),
            ShapePreset::Oval => (0..64)
                .map(|i| {
                    let a = i as f32 / 64.0 * TAU;
                    Vec2::new(a.cos() * r * 1.45, a.sin() * r * 0.78)
                })
                .collect(),
            ShapePreset::Stadium => rounded_polygon(
                &[Vec2::new(-62.0, -30.0), Vec2::new(62.0, -30.0), Vec2::new(62.0, 30.0), Vec2::new(-62.0, 30.0)],
                29.5,
            ),
            ShapePreset::Square => rounded_polygon(
                &[Vec2::new(-42.0, -42.0), Vec2::new(42.0, -42.0), Vec2::new(42.0, 42.0), Vec2::new(-42.0, 42.0)],
                18.0,
            ),
            ShapePreset::Rectangle => rounded_polygon(
                &[Vec2::new(-65.0, -34.0), Vec2::new(65.0, -34.0), Vec2::new(65.0, 34.0), Vec2::new(-65.0, 34.0)],
                17.0,
            ),
            ShapePreset::Triangle => {
                let v: Vec<Vec2> = (0..3)
                    .map(|i| {
                        let a = -FRAC_PI_2 + i as f32 * TAU / 3.0;
                        Vec2::new(a.cos(), a.sin()) * 62.0
                    })
                    .collect();
                rounded_polygon(&v, 20.0)
            }
            ShapePreset::Hexagon => {
                let v: Vec<Vec2> = (0..6)
                    .map(|i| {
                        let a = i as f32 * TAU / 6.0;
                        Vec2::new(a.cos(), a.sin()) * 50.0
                    })
                    .collect();
                rounded_polygon(&v, 16.0)
            }
            ShapePreset::LShape => rounded_polygon(
                &[
                    Vec2::new(-50.0, -50.0),
                    Vec2::new(55.0, -50.0),
                    Vec2::new(55.0, 5.0),
                    Vec2::new(5.0, 5.0),
                    Vec2::new(5.0, 55.0),
                    Vec2::new(-50.0, 55.0),
                ],
                16.0,
            ),
            ShapePreset::UShape => rounded_polygon(
                &[
                    Vec2::new(-65.0, -45.0),
                    Vec2::new(65.0, -45.0),
                    Vec2::new(65.0, 45.0),
                    Vec2::new(25.0, 45.0),
                    Vec2::new(25.0, 0.0),
                    Vec2::new(-25.0, 0.0),
                    Vec2::new(-25.0, 45.0),
                    Vec2::new(-65.0, 45.0),
                ],
                14.0,
            ),
            ShapePreset::Bean => radial(&|a| r * 1.2 * (1.0 + 0.16 * a.cos() - 0.2 * (2.0 * a).cos()), 96),
            ShapePreset::Peanut => (0..96)
                .map(|i| {
                    let a = i as f32 / 96.0 * TAU;
                    let k = 1.0 + 0.32 * (2.0 * a).cos();
                    Vec2::new(a.cos() * r * 1.35 * k, a.sin() * r * 1.05 * k)
                })
                .collect(),
            ShapePreset::Clover => radial(&|a| r * 1.45 * (1.0 + 0.16 * (3.0 * a).cos()), 120),
            ShapePreset::Star => radial(&|a| r * 1.8 * (1.0 + 0.07 * (5.0 * a).cos()), 140),
            ShapePreset::Egg => radial(&|a| r * 1.1 * (1.0 + 0.22 * a.cos()), 80),
        };
        let sx = size * stretch.sqrt();
        let sz = size / stretch.sqrt();
        pts.into_iter().map(|p| Vec2::new(p.x * sx, p.y * sz)).collect()
    }
}

/// Polygone aux coins arrondis (rayon `corner`, réduit si un côté est trop
/// court), parcouru dans l'ordre des sommets. Marche aussi pour les coins
/// rentrants (forme en L, en U).
pub(crate) fn rounded_polygon(v: &[Vec2], corner: f32) -> Vec<Vec2> {
    let n = v.len();
    let mut out = Vec::new();
    for i in 0..n {
        let prev = v[(i + n - 1) % n];
        let p = v[i];
        let next = v[(i + 1) % n];
        let d1 = (prev - p).normalize();
        let d2 = (next - p).normalize();
        let cos = d1.dot(d2).clamp(-0.999, 0.999);
        let half = cos.acos() * 0.5;
        let mut t = corner / half.tan();
        t = t.min(0.45 * (prev - p).length()).min(0.45 * (next - p).length());
        let rc = t * half.tan();
        let t1 = p + d1 * t;
        let t2 = p + d2 * t;
        let c = p + (d1 + d2).normalize() * (rc / half.sin());
        // arc de t1 à t2 autour de c (par le plus court)
        let a1 = (t1 - c).y.atan2((t1 - c).x);
        let mut a2 = (t2 - c).y.atan2((t2 - c).x);
        let mut da = a2 - a1;
        da = (da + PI).rem_euclid(TAU) - PI;
        a2 = a1 + da;
        let steps = ((da.abs() * rc / 3.0).ceil() as usize).max(2);
        for k in 0..=steps {
            let a = a1 + (a2 - a1) * k as f32 / steps as f32;
            out.push(c + Vec2::new(a.cos(), a.sin()) * rc);
        }
        // côté droit jusqu'au coin suivant : quelques points intermédiaires
        let nxt = v[(i + 1) % n];
        let after = v[(i + 2) % n];
        let e1 = (p - nxt).normalize();
        let e2 = (after - nxt).normalize();
        let h2 = e1.dot(e2).clamp(-0.999, 0.999).acos() * 0.5;
        let t_next = (corner / h2.tan()).min(0.45 * (p - nxt).length()).min(0.45 * (after - nxt).length());
        let end = nxt + e1 * t_next;
        let len = t2.distance(end);
        let steps = (len / 6.0).floor() as usize;
        for k in 1..steps {
            out.push(t2.lerp(end, k as f32 / steps as f32));
        }
    }
    // (on retire les points en double)
    let mut clean: Vec<Vec2> = Vec::with_capacity(out.len());
    for p in out {
        if clean.last().is_none_or(|q: &Vec2| q.distance(p) > 0.5) {
            clean.push(p);
        }
    }
    if clean.len() > 2 && clean[0].distance(*clean.last().unwrap()) < 0.5 {
        clean.pop();
    }
    clean
}

/// Courbe fermée lisse (Catmull-Rom centripète) passant par tous les points,
/// échantillonnée finement
pub(crate) fn closed_spline(ctrl: &[Vec2], per_seg: usize) -> Vec<Vec2> {
    let n = ctrl.len();
    if n < 3 {
        return ctrl.to_vec();
    }
    let mut out = Vec::with_capacity(n * per_seg);
    for i in 0..n {
        let p0 = ctrl[(i + n - 1) % n];
        let p1 = ctrl[i];
        let p2 = ctrl[(i + 1) % n];
        let p3 = ctrl[(i + 2) % n];
        let t01 = p0.distance(p1).max(1e-3).sqrt();
        let t12 = p1.distance(p2).max(1e-3).sqrt();
        let t23 = p2.distance(p3).max(1e-3).sqrt();
        let m1 = (p2 - p1 + t12 * ((p1 - p0) / t01 - (p2 - p0) / (t01 + t12))) * 1.0;
        let m2 = (p2 - p1 + t12 * ((p3 - p2) / t23 - (p3 - p1) / (t12 + t23))) * 1.0;
        for k in 0..per_seg {
            let t = k as f32 / per_seg as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let p = (2.0 * t3 - 3.0 * t2 + 1.0) * p1
                + (t3 - 2.0 * t2 + t) * m1
                + (-2.0 * t3 + 3.0 * t2) * p2
                + (t3 - t2) * m2;
            out.push(p);
        }
    }
    out
}

/// Rééchantillonne une boucle fermée à pas régulier (le long de la courbe)
pub(crate) fn resample_loop(pts: &[Vec2], step: f32) -> Vec<Vec2> {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let mut cum = vec![0.0_f32; n + 1];
    for i in 0..n {
        cum[i + 1] = cum[i] + pts[i].distance(pts[(i + 1) % n]);
    }
    let total = cum[n];
    let count = ((total / step).round() as usize).max(8);
    let ds = total / count as f32;
    let mut out = Vec::with_capacity(count);
    let mut j = 0;
    for k in 0..count {
        let s = k as f32 * ds;
        while j + 1 < n && cum[j + 1] < s {
            j += 1;
        }
        let seg = (cum[j + 1] - cum[j]).max(1e-6);
        let t = ((s - cum[j]) / seg).clamp(0.0, 1.0);
        out.push(pts[j].lerp(pts[(j + 1) % n], t));
    }
    out
}

// ───────────────────────────── Tracé calculé ─────────────────────────────

/// Pas des points de la ligne centrale (m)
const SAMPLE_STEP: f32 = 0.25;
/// Taille des cases de la grille de recherche (m)
const GRID_CELL: f32 = 1.0;

/// Zone en coordonnées de piste
#[derive(Clone, Copy, Debug)]
pub(crate) struct ZoneSpan {
    pub(crate) kind: ZoneKind,
    pub(crate) soil: Soil,
    /// début et longueur (en u, radians)
    pub(crate) start: f32,
    pub(crate) len: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct BumpSpan {
    pub(crate) u: f32,
    pub(crate) offset: f32,
    pub(crate) length: f32,
    pub(crate) width: f32,
    pub(crate) height: f32,
}

#[derive(Clone)]
pub(crate) struct TrackLayout {
    pub(crate) data: CircuitData,
    /// Points de la ligne centrale, à pas régulier
    pts: Vec<Vec2>,
    /// Direction de la course en chaque point
    tan: Vec<Vec2>,
    /// Côté des `r` croissants (à gauche dans le sens de la course)
    nrm: Vec<Vec2>,
    /// Courbure signée (1/m, > 0 : la piste tourne vers la droite comme l'anneau)
    curv: Vec<f32>,
    ds: f32,
    pub(crate) length: f32,
    pub(crate) mid_r: f32,
    pub(crate) half_w: f32,
    pub(crate) zones: Vec<ZoneSpan>,
    pub(crate) bumps: Vec<BumpSpan>,
    pub(crate) start_u: f32,
    pub(crate) truck_u: f32,
    /// Grille du terrain : points le long de la piste, en travers, et nombre de morceaux de maillage
    pub(crate) na: usize,
    pub(crate) nr: usize,
    pub(crate) chunks: usize,
    grid_origin: Vec2,
    grid_w: usize,
    grid_h: usize,
    grid: Vec<u32>,
    /// Boîte englobante de la piste (murs compris)
    pub(crate) bounds: (Vec2, Vec2),
    /// Piste parfaitement circulaire (l'anneau) : calculs exacts et rapides
    /// (centre, rayon, angle du point u = 0, sens : +1 si les angles croissent)
    circle: Option<(Vec2, f32, f32, f32)>,
    /// Retouches au pinceau (None : aucune)
    pub(crate) mask: Option<Arc<PaintMask>>,
    /// Boîte englobante du ruban seul (sans la piste ajoutée)
    ribbon_bounds: (Vec2, Vec2),
    /// Réseau de routes (voir `net`)
    pub(crate) roads: OnceLock<RoadNet>,
    /// Trajet du camion (None : la ligne centrale), et mètres par radian de
    /// son tour (comme `mid_r` pour la piste)
    pub(crate) truck_path: Option<Arc<RoadLine>>,
    pub(crate) truck_r: f32,
    /// Planète (`src/sphere`) : un sol plat sans fin ni mur ; route, zones et
    /// trajet du camion s'y demandent à `sphere::frame()`
    pub(crate) open: bool,
    /// Collisions des objets importés, sur la piste ou à son bord
    pub(crate) solids: Vec<Solid>,
}

impl TrackLayout {
    pub(crate) fn build(data: &CircuitData) -> Self {
        let ctrl: Vec<Vec2> = data.shape.points.iter().map(|p| Vec2::new(p[0], p[1])).collect();
        let fine = closed_spline(&ctrl, 24);
        let pts = resample_loop(&fine, SAMPLE_STEP);
        let n = pts.len();
        let mut length = 0.0;
        for i in 0..n {
            length += pts[i].distance(pts[(i + 1) % n]);
        }
        let ds = length / n as f32;
        let tan: Vec<Vec2> = (0..n).map(|i| (pts[(i + 1) % n] - pts[(i + n - 1) % n]).normalize_or(Vec2::X)).collect();
        let nrm: Vec<Vec2> = tan.iter().map(|t| Vec2::new(t.y, -t.x)).collect();
        // courbure lissée (sur ~2 m de chaque côté)
        let span = ((2.0 / ds).round() as usize).max(1);
        let curv: Vec<f32> = (0..n)
            .map(|i| {
                let a = tan[(i + n - span) % n];
                let b = tan[(i + span) % n];
                let ang = (a.x * b.y - a.y * b.x).atan2(a.dot(b));
                ang / (2.0 * span as f32 * ds)
            })
            .collect();
        let mid_r = length / TAU;
        let half_w = (data.track_width * 0.5).clamp(3.0, HALF_WIDTH_MAX);
        let to_u = |f: f32| f.rem_euclid(1.0) * TAU;
        let (zones, bumps) = Self::spans(data);
        // grille du terrain : ~26 cm le long, 25 cm en travers
        let na = (((length / (TAU * 40.0 / 960.0)) / TERRAIN_CHUNK as f32).round() as usize).max(4) * TERRAIN_CHUNK;
        let nr = ((half_w * 2.0 / 0.25).round() as usize + 1).max(9);
        let mut lo = Vec2::splat(f32::MAX);
        let mut hi = Vec2::splat(f32::MIN);
        for (p, q) in pts.iter().zip(&nrm) {
            for s in [-1.0, 1.0] {
                let e = *p + *q * (half_w + 1.0) * s;
                lo = lo.min(e);
                hi = hi.max(e);
            }
        }
        let mut layout = TrackLayout {
            data: data.clone(),
            pts,
            tan,
            nrm,
            curv,
            ds,
            length,
            mid_r,
            half_w,
            zones,
            bumps,
            start_u: to_u(data.start),
            truck_u: to_u(data.truck_start),
            na,
            nr,
            chunks: na / TERRAIN_CHUNK,
            grid_origin: Vec2::ZERO,
            grid_w: 0,
            grid_h: 0,
            grid: Vec::new(),
            bounds: (lo, hi),
            circle: None,
            mask: None,
            ribbon_bounds: (lo, hi),
            roads: OnceLock::new(),
            truck_path: None,
            truck_r: mid_r,
            open: false,
            solids: Vec::new(),
        };
        layout.circle = layout.detect_circle();
        layout.build_grid();
        layout.mask = PaintMask::build(&layout, &data.paint).map(Arc::new);
        layout.extend_bounds();
        // (avant les routes, qui les contournent)
        layout.solids = solids_on_track(&layout);
        layout.refresh_truck_path();
        if data.planet {
            layout.wrap_planet();
        }
        layout
    }

    /// La planète : la route est le grand cercle que suit le camion, du pôle
    /// nord (u = 0) au pôle sud par la route rouge, retour par la verte. Hors
    /// de la route, on roule aussi.
    fn wrap_planet(&mut self) {
        let radius = SPHERE_RADIUS.get();
        let zone = (SPHERE_ZONE_RADIUS.get() / radius).clamp(0.0, FRAC_PI_2);
        (self.open, self.mid_r, self.truck_r, self.length) = (true, radius, radius, TAU * radius);
        self.half_w = SPHERE_ROAD_WIDTH.get() * 0.5;
        (self.start_u, self.truck_u) = (0.0, crate::sphere::TRUCK_START / radius);
        // (chaque route compte comme le pôle de sa couleur)
        self.zones = vec![
            ZoneSpan { kind: ZoneKind::Use, soil: Soil::Mud, start: zone, len: PI },
            ZoneSpan { kind: ZoneKind::Pickup, soil: Soil::Grass, start: PI + zone, len: PI },
        ];
        self.bumps.clear();
        (self.na, self.nr, self.chunks) = (TERRAIN_CHUNK, 2, 1);
    }

    /// La ligne centrale est-elle un cercle (à 1 cm près) ?
    fn detect_circle(&self) -> Option<(Vec2, f32, f32, f32)> {
        let n = self.pts.len() as f32;
        let c = self.pts.iter().fold(Vec2::ZERO, |a, p| a + *p) / n;
        let r = self.pts.iter().map(|p| p.distance(c)).sum::<f32>() / n;
        if self.pts.iter().any(|p| (p.distance(c) - r).abs() > 0.01) {
            return None;
        }
        let d0 = self.pts[0] - c;
        let a0 = d0.y.atan2(d0.x);
        let t0 = self.tan[0];
        let sign = if d0.x * t0.y - d0.y * t0.x > 0.0 { 1.0 } else { -1.0 };
        Some((c, r, a0, sign))
    }

    /// Zones et bosses en coordonnées de piste
    fn spans(data: &CircuitData) -> (Vec<ZoneSpan>, Vec<BumpSpan>) {
        let to_u = |f: f32| f.rem_euclid(1.0) * TAU;
        let zones = data
            .zones
            .iter()
            .map(|z| {
                let s = z.start.rem_euclid(1.0);
                let mut len = (z.end - z.start).rem_euclid(1.0);
                if len < 1e-4 && (z.end - z.start).abs() > 0.5 {
                    len = 1.0;
                }
                ZoneSpan { kind: z.kind, soil: z.soil, start: s * TAU, len: len * TAU }
            })
            .collect();
        let bumps = data
            .bumps
            .iter()
            .map(|b| BumpSpan { u: to_u(b.at), offset: b.offset, length: b.length.max(0.5), width: b.width.max(0.5), height: b.height })
            .collect();
        (zones, bumps)
    }

    /// Même forme (et même largeur), autres zones / bosses / départ
    pub(crate) fn with_data(&self, data: &CircuitData) -> TrackLayout {
        let mut l = self.clone();
        let (zones, bumps) = Self::spans(data);
        l.zones = zones;
        l.bumps = bumps;
        l.start_u = data.start.rem_euclid(1.0) * TAU;
        l.truck_u = data.truck_start.rem_euclid(1.0) * TAU;
        if data.paint != self.data.paint || data.paint_round != self.data.paint_round {
            l.mask = None;
            l.data.paint_round = data.paint_round;
            l.mask = PaintMask::build(&l, &data.paint).map(Arc::new);
            l.extend_bounds();
            l.roads = OnceLock::new();
        }
        // (les routes contournent les stations, et comptent les tremplins et
        // boosters à contresens)
        if data.stations != self.data.stations || data.tremplins != self.data.tremplins || data.boosters != self.data.boosters {
            l.roads = OnceLock::new();
        }
        let solids = |d: &CircuitData| d.props.objects.iter().filter(|o| !o.solids.is_empty()).cloned().collect::<Vec<_>>();
        let same_solids = solids(data) == solids(&self.data);
        if !same_solids {
            l.roads = OnceLock::new();
        }
        let same_way = data.truck_via == self.data.truck_via && (data.truck_via.is_empty() || l.roads.get().is_some());
        l.data = data.clone();
        if !same_solids || l.roads.get().is_none() {
            l.solids = solids_on_track(&l);
        }
        if !same_way {
            l.refresh_truck_path();
        }
        l
    }

    /// La boîte englobante couvre aussi la piste ajoutée au pinceau
    fn extend_bounds(&mut self) {
        self.bounds = self.ribbon_bounds;
        if let Some(m) = &self.mask {
            let (lo, hi) = m.bounds();
            self.bounds = (self.bounds.0.min(lo), self.bounds.1.max(hi));
        }
    }

    /// Grille de recherche : pour chaque case proche de la piste, le point de
    /// la ligne centrale le plus proche (les cases loin restent vides)
    fn build_grid(&mut self) {
        let margin = self.half_w + 30.0;
        let lo = self.bounds.0 - Vec2::splat(margin);
        let hi = self.bounds.1 + Vec2::splat(margin);
        let w = ((hi.x - lo.x) / GRID_CELL).ceil() as usize + 1;
        let h = ((hi.y - lo.y) / GRID_CELL).ceil() as usize + 1;
        let mut best = vec![f32::MAX; w * h];
        let mut idx = vec![u32::MAX; w * h];
        let reach = (margin / GRID_CELL).ceil() as i32;
        // un point sur 4 suffit (la recherche fine se fait autour)
        for i in (0..self.pts.len()).step_by(4) {
            let p = self.pts[i];
            let cx = ((p.x - lo.x) / GRID_CELL) as i32;
            let cy = ((p.y - lo.y) / GRID_CELL) as i32;
            for dy in -reach..=reach {
                let y = cy + dy;
                if y < 0 || y >= h as i32 {
                    continue;
                }
                for dx in -reach..=reach {
                    let x = cx + dx;
                    if x < 0 || x >= w as i32 {
                        continue;
                    }
                    let c = lo + Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * GRID_CELL;
                    let d = c.distance_squared(p);
                    if d > margin * margin {
                        continue;
                    }
                    let k = y as usize * w + x as usize;
                    if d < best[k] {
                        best[k] = d;
                        idx[k] = i as u32;
                    }
                }
            }
        }
        self.grid_origin = lo;
        self.grid_w = w;
        self.grid_h = h;
        self.grid = idx;
    }

    /// Index du point de la ligne centrale le plus proche (approximatif)
    fn coarse_index(&self, p: Vec2) -> usize {
        let x = ((p.x - self.grid_origin.x) / GRID_CELL).floor();
        let y = ((p.y - self.grid_origin.y) / GRID_CELL).floor();
        if x >= 0.0 && y >= 0.0 && (x as usize) < self.grid_w && (y as usize) < self.grid_h {
            let k = self.grid[y as usize * self.grid_w + x as usize];
            if k != u32::MAX {
                return k as usize;
            }
        }
        // loin de la piste : recherche grossière sur toute la boucle
        let mut best = (f32::MAX, 0);
        for i in (0..self.pts.len()).step_by(8) {
            let d = self.pts[i].distance_squared(p);
            if d < best.0 {
                best = (d, i);
            }
        }
        best.1
    }

    /// Coordonnées de piste (u, r) d'un point du monde (x, z)
    pub(crate) fn uv(&self, p: Vec2) -> (f32, f32) {
        if self.open {
            let (u, off) = crate::sphere::frame().truck_uv(p);
            return (u, self.mid_r + off);
        }
        if let Some((c, rad, a0, sign)) = self.circle {
            let d = p - c;
            let u = (sign * (d.y.atan2(d.x) - a0)).rem_euclid(TAU);
            // (côté des r croissants : l'extérieur si on tourne dans le sens des angles)
            return (u, self.mid_r + sign * (d.length() - rad));
        }
        let n = self.pts.len();
        // point le plus proche : on part de celui de la grille et on descend
        // vers le plus proche voisin (quelques pas suffisent)
        let mut i = self.coarse_index(p);
        let mut d = self.pts[i].distance_squared(p);
        for _ in 0..64 {
            let prev = (i + n - 1) % n;
            let next = (i + 1) % n;
            let dp = self.pts[prev].distance_squared(p);
            let dn = self.pts[next].distance_squared(p);
            if dp < d && dp <= dn {
                i = prev;
                d = dp;
            } else if dn < d {
                i = next;
                d = dn;
            } else {
                break;
            }
        }
        // projection sur l'un des deux morceaux qui touchent ce point
        let mut best = (f32::MAX, 0usize, 0.0f32);
        for s in [(i + n - 1) % n, i] {
            let a = self.pts[s];
            let ab = self.pts[(s + 1) % n] - a;
            let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
            let dd = (a + ab * t).distance_squared(p);
            if dd < best.0 {
                best = (dd, s, t);
            }
        }
        let (_, i, t) = best;
        let j = (i + 1) % n;
        let at = self.pts[i].lerp(self.pts[j], t);
        let nrm = self.nrm[i].lerp(self.nrm[j], t).normalize_or(self.nrm[i]);
        let off = (p - at).dot(nrm);
        let u = ((i as f32 + t) / n as f32 * TAU).rem_euclid(TAU);
        (u, self.mid_r + off)
    }

    /// Ligne centrale en `u` : (point, direction de la course, côté des r croissants, courbure)
    pub(crate) fn frame(&self, u: f32) -> (Vec2, Vec2, Vec2, f32) {
        if self.open {
            return crate::sphere::frame().truck_frame(u);
        }
        if let Some((c, rad, a0, sign)) = self.circle {
            let a = a0 + sign * u;
            let (sa, ca) = a.sin_cos();
            let out = Vec2::new(ca, sa);
            let tan = Vec2::new(-sa, ca) * sign;
            return (c + out * rad, tan, out * sign, sign / rad);
        }
        let n = self.pts.len();
        let f = u.rem_euclid(TAU) / TAU * n as f32;
        let i = (f.floor() as usize) % n;
        let j = (i + 1) % n;
        let t = f - f.floor();
        (
            self.pts[i].lerp(self.pts[j], t),
            self.tan[i].lerp(self.tan[j], t).normalize_or(self.tan[i]),
            self.nrm[i].lerp(self.nrm[j], t).normalize_or(self.nrm[i]),
            self.curv[i] + (self.curv[j] - self.curv[i]) * t,
        )
    }

    /// Point du monde en (u, r)
    pub(crate) fn point(&self, u: f32, r: f32) -> Vec2 {
        if self.open {
            return crate::sphere::frame().road_point(u, r - self.mid_r);
        }
        let (p, _, n, _) = self.frame(u);
        p + n * (r - self.mid_r)
    }

    /// Courbure (1/m, > 0 : virage à droite) de la trajectoire en (u, r)
    pub(crate) fn curvature(&self, u: f32, r: f32) -> f32 {
        let (_, _, _, k) = self.frame(u);
        let off = r - self.mid_r;
        k / (1.0 + k * off).max(0.2)
    }

    pub(crate) fn inner_r(&self) -> f32 {
        self.mid_r - self.half_w
    }
    pub(crate) fn outer_r(&self) -> f32 {
        self.mid_r + self.half_w
    }

    /// Rayon `r` d'une position de la grille du terrain
    pub(crate) fn terrain_r(&self, ir: usize) -> f32 {
        self.inner_r() + 2.0 * self.half_w * ir as f32 / (self.nr - 1) as f32
    }

    /// Hauteur de base du sol (bosses et creux), sans les petites irrégularités
    pub(crate) fn base_height(&self, u: f32, r: f32) -> f32 {
        let off = r - self.mid_r;
        let mut h = 0.0;
        for b in &self.bumps {
            let d = wrap_pi_f(u - b.u) * self.mid_r;
            if d.abs() >= b.length * 0.5 {
                continue;
            }
            let along = 0.5 * (1.0 + (d / (b.length * 0.5) * PI).cos());
            let t = (off - b.offset).abs() / (b.width * 0.5);
            let across = if t < 0.6 {
                1.0
            } else if t < 1.0 {
                0.5 * (1.0 + ((t - 0.6) / 0.4 * PI).cos())
            } else {
                0.0
            };
            h += b.height * along * across;
        }
        h
    }

    /// Zone de jeu en `u`
    pub(crate) fn zone_kind(&self, u: f32) -> Zone {
        let u = u.rem_euclid(TAU);
        for z in &self.zones {
            if (u - z.start).rem_euclid(TAU) < z.len {
                return z.kind.zone();
            }
        }
        Zone::Neutral
    }

    /// Ce qui reste (m) avant la fin de la zone de jeu où se trouve `u`
    pub(crate) fn zone_remaining(&self, u: f32) -> f32 {
        let u = u.rem_euclid(TAU);
        for z in &self.zones {
            let x = (u - z.start).rem_euclid(TAU);
            if x < z.len {
                return (z.len - x) * self.mid_r;
            }
        }
        f32::MAX
    }

    /// Part de chaque revêtement (herbe, béton, boue) en (u, r), fondus sur
    /// `ZONE_BLEND` mètres à chaque frontière (somme = 1)
    pub(crate) fn soil_mix(&self, u: f32, _r: f32) -> [f32; 3] {
        let u = u.rem_euclid(TAU);
        let mut w = [0.0_f32; 3];
        let mut covered = 0.0;
        for z in &self.zones {
            let x = (u - z.start).rem_euclid(TAU);
            // distance au bord le plus proche (m) : positive dedans, négative dehors
            // (une seule zone sur tout le tour : pas de bord)
            let d = if z.len > TAU - 1e-3 { f32::MAX } else if x <= z.len { x.min(z.len - x) } else { -(x - z.len).min(TAU - x) };
            let t = (0.5 + d * self.mid_r / ZONE_BLEND.get()).clamp(0.0, 1.0);
            let s = t * t * (3.0 - 2.0 * t);
            w[z.soil.index()] += s;
            covered += s;
        }
        // hors de toute zone : béton
        if covered < 1.0 {
            w[1] += 1.0 - covered;
        }
        let sum = w[0] + w[1] + w[2];
        if sum > 1e-6 {
            for v in &mut w {
                *v /= sum;
            }
        }
        w
    }

    /// Prochaine grosse bosse : distance (m, signée, dans le sens de la
    /// course) de `u` à son centre, ou None
    pub(crate) fn nearest_jump(&self, u: f32) -> Option<f32> {
        self.bumps
            .iter()
            .filter(|b| b.height > 0.9)
            .map(|b| wrap_pi_f(b.u - u) * self.mid_r)
            .min_by(|a, b| {
                // on préfère celle qui arrive (devant, ou à peine passée)
                let ka = if *a < -6.0 { a.abs() + 1000.0 } else { a.abs() };
                let kb = if *b < -6.0 { b.abs() + 1000.0 } else { b.abs() };
                ka.total_cmp(&kb)
            })
    }

    /// Problèmes de forme : virages trop serrés pour la largeur, morceaux de
    /// piste qui se touchent ou se croisent
    pub(crate) fn problems(&self) -> Vec<String> {
        // (bac à sable : une place, pas une piste ; elle se replie exprès)
        if self.data.sandbox {
            return Vec::new();
        }
        let mut out = Vec::new();
        if self.length < 60.0 {
            out.push(format!("Piste très courte ({:.0} m)", self.length));
        }
        let kmax = self.curv.iter().fold(0.0_f32, |m, k| m.max(k.abs()));
        let rmin = 1.0 / kmax.max(1e-6);
        if rmin < self.half_w + 1.5 {
            out.push(format!(
                "Virage très serré : rayon {:.1} m pour une demi-largeur de {:.1} m. La piste s'y chevauche : les bords repliés sont retirés automatiquement",
                rmin, self.half_w
            ));
        }
        // deux parties de la piste trop proches (ou qui se croisent)
        let n = self.pts.len();
        let step = ((2.0 / self.ds).round() as usize).max(1);
        let clear = self.half_w * 2.0 + 3.0;
        let apart = (clear * 2.5 / self.ds) as usize;
        let mut worst = f32::MAX;
        for i in (0..n).step_by(step) {
            for j in (i + apart..n).step_by(step) {
                if n - j + i < apart {
                    continue;
                }
                let d = self.pts[i].distance(self.pts[j]);
                worst = worst.min(d);
            }
        }
        if worst < clear {
            out.push(format!("Deux parties de la piste se touchent ou se croisent (écart {:.1} m)", worst));
        }
        out
    }
}

/// Angle ramené dans (-PI, PI]
pub(crate) fn wrap_pi_f(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

// ───────────────────────────── Tracé actif (global) ─────────────────────────────

static LAYOUT: LazyLock<RwLock<Arc<TrackLayout>>> = LazyLock::new(|| RwLock::new(Arc::new(TrackLayout::build(&CircuitData::base()))));

/// Change à chaque nouveau tracé
static LAYOUT_AGE: AtomicU32 = AtomicU32::new(1);

/// Le tracé du circuit en cours. Demandé des centaines de fois par PNJ et par
/// image : chaque cœur du processeur garde sa propre référence, sinon tous
/// attendent leur tour au même verrou
pub(crate) fn layout() -> Rc<Arc<TrackLayout>> {
    thread_local! {
        static MINE: RefCell<Option<(u32, Rc<Arc<TrackLayout>>)>> = const { RefCell::new(None) };
    }
    let age = LAYOUT_AGE.load(Ordering::Acquire);
    MINE.with_borrow_mut(|mine| match mine {
        Some((seen, lay)) if *seen == age => lay.clone(),
        _ => {
            let lay = Rc::new(LAYOUT.read().map(|l| l.clone()).unwrap_or_else(|e| e.into_inner().clone()));
            *mine = Some((age, lay.clone()));
            lay
        }
    })
}

/// Change de circuit (le monde doit ensuite être reconstruit : voir `rebuild`)
pub(crate) fn set_layout(l: Arc<TrackLayout>) {
    match LAYOUT.write() {
        Ok(mut g) => *g = l,
        Err(e) => *e.into_inner() = l,
    }
    LAYOUT_AGE.fetch_add(1, Ordering::Release);
}

/// Coordonnées de piste (u, r) d'un point du monde
pub(crate) fn track_uv(p: Vec2) -> (f32, f32) {
    layout().uv(p)
}
/// Position `r` en travers de la piste
pub(crate) fn track_r(p: Vec2) -> f32 {
    layout().uv(p).1
}
pub(crate) fn mid_r() -> f32 {
    layout().mid_r
}
/// Direction de la course en `u`
pub(crate) fn track_dir(u: f32) -> Vec2 {
    layout().frame(u).1
}
/// Position `r` d'une voie donnée en fraction de demi-largeur (-1 = mur
/// intérieur, 0 = milieu, 1 = mur extérieur)
pub(crate) fn lane_r(frac: f32) -> f32 {
    let l = layout();
    l.mid_r + frac * l.half_w
}
/// Cap (lacet) d'une voiture qui regarde dans le sens de la course en `u`
pub(crate) fn track_yaw(u: f32) -> f32 {
    let d = track_dir(u);
    (-d.x).atan2(-d.y)
}

impl TrackLayout {
    /// Le point (u, r) de la grille de piste est-il bien sur SA partie de
    /// piste ? Non quand la piste se chevauche (virage plus serré que la
    /// demi-largeur, deux parties de piste collées) : une autre partie de la
    /// ligne centrale est alors plus proche, et c'est elle qui « possède » ce
    /// morceau de sol.
    pub(crate) fn owns(&self, u: f32, r: f32) -> bool {
        if self.circle.is_some() {
            return true;
        }
        let (u2, r2) = self.uv(self.point(u, r));
        (r2 - r).abs() < 0.5 && wrap_pi_f(u2 - u).abs() * self.mid_r < 2.0
    }

    /// Ligne parallèle au centre (bord, mur, repère de zone) à la position
    /// `r`, de `u0` à `u0 + len`, découpée en `steps` pas. Là où la piste se
    /// chevauche, cette ligne passerait par-dessus l'autre partie de la piste
    /// (boucle du bord intérieur d'un virage trop serré...) : ces morceaux
    /// sont retirés. Renvoie les morceaux qui restent, chacun en (u, point).
    pub(crate) fn edge_runs(&self, u0: f32, len: f32, r: f32, steps: usize) -> Vec<Vec<(f32, Vec2)>> {
        let off = (r - self.mid_r).abs();
        let limit = off.min(self.half_w) - 0.25;
        let keep = |u: f32| self.circle.is_some() || off < 0.5 || (self.uv(self.point(u, r)).1 - self.mid_r).abs() >= limit;
        // frontière entre un point gardé `a` et un point retiré `b` (côté gardé)
        let boundary = |mut a: f32, mut b: f32| {
            for _ in 0..8 {
                let m = (a + b) * 0.5;
                if keep(m) {
                    a = m;
                } else {
                    b = m;
                }
            }
            a
        };
        let n = steps.max(2);
        let us: Vec<f32> = (0..=n).map(|k| u0 + len * k as f32 / n as f32).collect();
        let flags: Vec<bool> = us.iter().map(|u| keep(*u)).collect();
        let mut runs: Vec<Vec<(f32, Vec2)>> = Vec::new();
        let mut cur: Vec<(f32, Vec2)> = Vec::new();
        for k in 0..=n {
            if flags[k] {
                if cur.is_empty() && k > 0 {
                    let ub = boundary(us[k], us[k - 1]);
                    cur.push((ub, self.point(ub, r)));
                }
                cur.push((us[k], self.point(us[k], r)));
            } else if !cur.is_empty() {
                let ub = boundary(us[k - 1], us[k]);
                cur.push((ub, self.point(ub, r)));
                runs.push(std::mem::take(&mut cur));
            }
        }
        if !cur.is_empty() {
            runs.push(cur);
        }
        // tour complet coupé quelque part : le dernier morceau rejoint le premier
        if len >= TAU - 1e-4 && runs.len() > 1 && flags[0] && flags[n] {
            let mut last = runs.pop().unwrap_or_default();
            let first = runs.remove(0);
            last.extend(first.into_iter().skip(1));
            runs.insert(0, last);
        }
        runs.retain(|r| r.len() >= 2);
        runs
    }

    /// Distance signée (m) au bord de la piste, retouches au pinceau
    /// comprises (négative sur la piste), et zone de ce point
    pub(crate) fn map_point(&self, p: Vec2) -> (f32, Zone) {
        let (u, r) = self.uv(p);
        let zone = self.zone_xy(p, u);
        match self.mask.as_ref().filter(|k| k.touched(p)) {
            Some(mask) => (mask.sd(p), zone),
            None => ((r - self.mid_r).abs() - self.half_w, zone),
        }
    }

    /// Si `p` dépasse les murs (en gardant une marge `m`) : le point le plus
    /// proche dans la piste, et la normale du mur touché (vers l'extérieur
    /// de la piste)
    pub(crate) fn wall_clamp(&self, p: Vec2, m: f32) -> Option<(Vec2, Vec2)> {
        if self.open {
            return None;
        }
        // retouché au pinceau : le bord vient de la grille de peinture
        if let Some(mask) = self.mask.as_ref().filter(|k| k.touched(p)) {
            let sd = mask.sd(p);
            if sd <= -m {
                return None;
            }
            let out = mask.outward(p);
            return Some((p - out * (sd + m), out));
        }
        let (u, r) = self.uv(p);
        let (lo, hi) = (self.inner_r() + m, self.outer_r() - m);
        if r >= lo && r <= hi {
            return None;
        }
        let (_, _, n, _) = self.frame(u);
        let out = if r > hi { n } else { -n };
        Some((self.point(u, r.clamp(lo, hi)), out))
    }
}
