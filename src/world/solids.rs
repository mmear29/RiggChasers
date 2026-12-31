//! Collisions simples des objets importés dans un circuit : une ou plusieurs
//! formes (boîte ou rond) que l'auteur du circuit ajoute à un objet, dans
//! l'onglet « Décor » de l'éditeur. Sans elles, on passe au travers.
//!
//! Une forme suit son objet (place, rotation, échelle). Elle devient un
//! `Obstacle` ordinaire : voitures, roquettes, fléau, balle et fumée la
//! connaissent donc d'office. Les PNJ, les routes et la grille de départ la
//! contournent d'après `TrackLayout::solids`.

use crate::*;
use bevy::asset::LoadState;
use serde::{Deserialize, Serialize};

/// Une forme, dans le repère de l'objet (m, avant son échelle)
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct SolidData {
    /// Un rond (vu de dessus) au lieu d'une boîte ; son diamètre : `size[0]`
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) round: bool,
    /// Milieu (x, z) et dessous (y)
    pub(crate) pos: [f32; 3],
    /// Largeur (x), hauteur (y), longueur (z)
    pub(crate) size: [f32; 3],
    /// Rotation de plus que celle de l'objet (degrés)
    #[serde(default)]
    pub(crate) yaw: f32,
}

/// Formes permises par objet
pub(crate) const MOST_SOLIDS: usize = 12;

/// Une forme posée sur le circuit : une boîte droite
#[derive(Clone, Copy, Debug)]
pub(crate) struct Solid {
    pub(crate) center: Vec2,
    /// Comme le lacet d'une voiture (0 : vers -Z)
    pub(crate) yaw: f32,
    /// Demi-longueur (sens du lacet) et demi-largeur
    pub(crate) half: Vec2,
    /// Dessous et dessus, au-dessus du sol au pied de l'objet
    pub(crate) bottom: f32,
    pub(crate) top: f32,
    pub(crate) round: bool,
    /// Pied de l'objet
    pub(crate) foot: Vec2,
}

impl Solid {
    /// (`o` peut venir d'un fichier modifié à la main : tailles ramenées à du
    /// raisonnable)
    pub(crate) fn new(o: &PropObject, s: &SolidData) -> Solid {
        let ok = |v: f32| if v.is_finite() { v.clamp(-1000.0, 1000.0) } else { 0.0 };
        let rad = |v: f32| ok(v).to_radians();
        let scale = ok(o.scale).abs().max(0.001);
        let rot = Quat::from_euler(EulerRot::YXZ, rad(o.rot[1]), rad(o.rot[0]), rad(o.rot[2]));
        let own = Quat::from_rotation_y(rad(s.yaw));
        let mut half = Vec3::new(ok(s.size[0]).abs() * 0.5, ok(s.size[1]).abs(), ok(s.size[2]).abs() * 0.5);
        if s.round {
            half.z = half.x;
        }
        let at = Vec3::from(s.pos.map(ok));
        // les huit coins, à leur place ; objet penché : la boîte droite qui
        // les contient tous
        let yaw = rad(o.rot[1]) + rad(s.yaw);
        let (f, r) = (Vec2::new(-yaw.sin(), -yaw.cos()), Vec2::new(yaw.cos(), -yaw.sin()));
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        for k in 0..8 {
            let side = |bit: usize| if k >> bit & 1 == 1 { 1.0 } else { -1.0 };
            let corner = Vec3::new(half.x * side(0), if side(1) > 0.0 { half.y } else { 0.0 }, half.z * side(2));
            let p = rot * ((at + own * corner) * scale);
            let q = Vec3::new(p.xz().dot(f), p.y, p.xz().dot(r));
            (lo, hi) = (lo.min(q), hi.max(q));
        }
        let mid = (lo + hi) * 0.5;
        let foot = Vec2::new(ok(o.pos[0]), ok(o.pos[2]));
        let upright = (rot * Vec3::Y).y > 0.98;
        Solid {
            center: foot + f * mid.x + r * mid.z,
            yaw,
            half: Vec2::new((hi.x - lo.x) * 0.5, (hi.z - lo.z) * 0.5).max(Vec2::splat(0.05)),
            bottom: lo.y + ok(o.pos[1]),
            top: (hi.y + ok(o.pos[1])).max(lo.y + ok(o.pos[1]) + 0.05),
            round: s.round && upright,
            foot,
        }
    }

    /// Directions (à plat) de sa longueur et de sa largeur
    pub(crate) fn axes(&self) -> (Vec2, Vec2) {
        let (s, c) = self.yaw.sin_cos();
        (Vec2::new(-s, -c), Vec2::new(c, -s))
    }
    /// Distance (m) jusqu'à son bord ; négative dedans
    pub(crate) fn distance(&self, p: Vec2) -> f32 {
        let (f, r) = self.axes();
        let d = p - self.center;
        if self.round {
            return d.length() - self.half.x;
        }
        let q = Vec2::new(d.dot(f).abs(), d.dot(r).abs()) - self.half;
        q.max(Vec2::ZERO).length() + q.max_element().min(0.0)
    }
    /// Demi-largeur vue en travers d'une route (`out` : vers son bord)
    pub(crate) fn across(&self, out: Vec2) -> f32 {
        let (f, r) = self.axes();
        if self.round { self.half.x } else { f.dot(out).abs() * self.half.x + r.dot(out).abs() * self.half.y }
    }
    pub(crate) fn corners(&self) -> [Vec2; 4] {
        let (f, r) = self.axes();
        [(1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0)].map(|(a, b)| self.center + f * (self.half.x * a) + r * (self.half.y * b))
    }
    /// Points répartis sur son emprise, bords compris
    fn spots(&self) -> impl Iterator<Item = Vec2> + '_ {
        let (f, r) = self.axes();
        let n = |h: f32| ((h * 2.0).ceil() as i32).clamp(2, 24);
        let (a, b) = (n(self.half.x), n(self.half.y));
        (0..=a).flat_map(move |i| (0..=b).map(move |j| (i as f32 / a as f32 * 2.0 - 1.0, j as f32 / b as f32 * 2.0 - 1.0))).map(move |(x, y)| self.center + f * (self.half.x * x) + r * (self.half.y * y))
    }
    /// Une voiture peut-elle s'y cogner ? (ni au-dessus d'elle, ni un simple
    /// dallage sur lequel elle roule)
    pub(crate) fn blocks(&self) -> bool {
        self.bottom < 2.2 && self.top > 0.15
    }
    /// Déborde-t-elle sur le chemin du camion ? (il passe à travers)
    pub(crate) fn on_truck_path(&self, lay: &TrackLayout) -> bool {
        self.bottom < 4.0 && self.spots().any(|p| lay.drivable(p) && lay.truck_off(p) < TRUCK_HALF_WIDTH + 0.3)
    }

    fn obstacles(&self, lay: &TrackLayout) -> Vec<Obstacle> {
        let base_y = prop_height(lay, self.foot);
        // (posée par terre, elle s'enfonce : les ornières ne la déchaussent pas)
        let buried = if self.bottom < 0.4 { 1.5 } else { 0.0 };
        let block = |turn: f32, half: Vec2| Obstacle {
            anchor: self.center,
            yaw: self.yaw + turn,
            half_width: half.y,
            segments: vec![ObstacleSegment {
                u_start: -half.x,
                u_end: half.x,
                v_min: -half.y,
                v_max: half.y,
                h_start: self.top,
                h_end: self.top,
                thickness: self.top - self.bottom + buried,
                solid: true,
                inside: false,
            }],
            angular_velocity: 0.0,
            lin_vel: Vec2::ZERO,
            pivot: self.center,
            base_y,
            slope: 0.0,
            base_vy: 0.0,
            slope_rate: 0.0,
            carrier: false,
            passing: false,
        };
        if !self.round {
            return vec![block(0.0, self.half)];
        }
        // un rond : quatre rectangles croisés font exactement un octogone
        let a = self.half.x * 0.96;
        (0..4).map(|k| block(k as f32 * PI / 4.0, Vec2::new(a, a * (PI / 8.0).tan()))).collect()
    }
}

/// Toutes les formes d'un objet, posées
pub(crate) fn solids_of(o: &PropObject) -> impl Iterator<Item = Solid> + '_ {
    o.solids.iter().take(MOST_SOLIDS).map(move |s| Solid::new(o, s))
}

/// Celles du circuit qu'on peut toucher : au bord de la piste ou dessus
/// (les autres, derrière les murets, coûteraient du calcul pour rien)
pub(crate) fn solids_on_track(lay: &TrackLayout) -> Vec<Solid> {
    if lay.open {
        return Vec::new();
    }
    let near = |s: &Solid| {
        let grown = Solid { half: s.half + 0.8, ..*s };
        let found = grown.spots().any(|p| lay.drivable(p));
        found
    };
    lay.data.props.objects.iter().flat_map(solids_of).filter(near).collect()
}

/// Les obstacles de tous les objets du circuit
pub(crate) fn all_solid_obstacles(lay: &TrackLayout) -> Vec<Obstacle> {
    lay.solids.iter().flat_map(|s| s.obstacles(lay)).collect()
}

/// Un PNJ préfère tout, sauf le camion, à foncer dans un objet
pub(crate) const SOLID_COST: f32 = 1.5;

/// Ce que coûte la voie `lane` à un PNJ, à cause des objets qui l'occupent
/// devant lui
pub(crate) fn solid_lane_cost(pos: Vec2, lane: f32) -> f32 {
    let lay = layout();
    let mut cost = 0.0;
    for s in lay.solids.iter().filter(|s| s.blocks()) {
        let reach = s.half.length();
        let a = arc_signed(pos, s.center);
        if a < -reach || a > 40.0 + reach {
            continue;
        }
        let (u, r) = lay.uv(s.center);
        if (r - lane).abs() < s.across(lay.frame(u).2) + 1.6 {
            cost += 60.0 * SOLID_COST;
        }
    }
    cost
}

/// Une voiture passe-t-elle encore à côté de cette forme, en travers de la
/// piste ? (l'éditeur prévient)
pub(crate) fn way_past(lay: &TrackLayout, s: &Solid) -> bool {
    let u = lay.uv(s.center).0;
    let n = ((lay.outer_r() - lay.inner_r()) / 0.25) as i32;
    (0..=n).any(|k| {
        let p = lay.point(u, lay.inner_r() + k as f32 * 0.25);
        lay.edge_distance(p) < -1.1 && lay.solids.iter().filter(|s| s.blocks()).all(|s| s.distance(p) > 1.1)
    })
}

// ───────────────────────────── Taille d'un modèle ─────────────────────────────

/// Bornes d'un modèle importé (coins opposés, m), lues dans son fichier
pub(crate) fn model_bounds(model: &str) -> Option<(Vec3, Vec3)> {
    let path = std::path::Path::new("assets").join(model);
    let bytes = std::fs::read(path).ok()?;
    let bounds = if model.to_lowercase().ends_with(".obj") { obj_bounds(&String::from_utf8_lossy(&bytes)) } else { gltf_bounds(&bytes) };
    bounds.filter(|(lo, hi)| lo.is_finite() && hi.is_finite() && (*hi - *lo).min_element() >= 0.0)
}

fn obj_bounds(text: &str) -> Option<(Vec3, Vec3)> {
    let points = text.lines().filter_map(|l| {
        let mut n = l.strip_prefix("v ")?.split_whitespace().filter_map(|x| x.parse::<f32>().ok());
        Some(Vec3::new(n.next()?, n.next()?, n.next()?))
    });
    points.fold(None, |b: Option<(Vec3, Vec3)>, p| Some(b.map_or((p, p), |(lo, hi)| (lo.min(p), hi.max(p)))))
}

/// D'après les bornes de chaque morceau, que le fichier donne toujours
fn gltf_bounds(bytes: &[u8]) -> Option<(Vec3, Vec3)> {
    use serde_json::Value;
    let json = if bytes.starts_with(b"glTF") {
        let n = u32::from_le_bytes(bytes.get(12..16)?.try_into().ok()?) as usize;
        bytes.get(20..20usize.checked_add(n)?)?
    } else {
        bytes
    };
    let v: Value = serde_json::from_slice(json).ok()?;
    let nums = |x: &Value| -> Vec<f32> { x.as_array().into_iter().flatten().filter_map(|n| n.as_f64()).map(|n| n as f32).collect() };
    let list = |x: &Value| -> Vec<usize> { x.as_array().into_iter().flatten().filter_map(|n| n.as_u64()).map(|n| n as usize).collect() };
    let mut open: Vec<(usize, Mat4, u32)> = list(&v["scenes"][v["scene"].as_u64().unwrap_or(0) as usize]["nodes"]).into_iter().map(|n| (n, Mat4::IDENTITY, 0)).collect();
    let mut bounds: Option<(Vec3, Vec3)> = None;
    while let Some((n, above, deep)) = open.pop() {
        let node = &v["nodes"][n];
        let three = |name: &str, d: f32| <[f32; 3]>::try_from(nums(&node[name])).map_or(Vec3::splat(d), Vec3::from);
        let own = match <[f32; 16]>::try_from(nums(&node["matrix"])) {
            Ok(m) => Mat4::from_cols_array(&m),
            Err(_) => {
                let turn = <[f32; 4]>::try_from(nums(&node["rotation"])).map_or(Quat::IDENTITY, Quat::from_array);
                Mat4::from_scale_rotation_translation(three("scale", 1.0), turn, three("translation", 0.0))
            }
        };
        let place = above * own;
        for part in node["mesh"].as_u64().and_then(|m| v["meshes"][m as usize]["primitives"].as_array()).into_iter().flatten() {
            let Some(a) = part["attributes"]["POSITION"].as_u64() else { continue };
            let a = &v["accessors"][a as usize];
            let (Ok(lo), Ok(hi)) = (<[f32; 3]>::try_from(nums(&a["min"])), <[f32; 3]>::try_from(nums(&a["max"]))) else { continue };
            for k in 0..8 {
                let pick = |i: usize| if k >> i & 1 == 1 { hi[i] } else { lo[i] };
                let p = place.transform_point3(Vec3::new(pick(0), pick(1), pick(2)));
                bounds = Some(bounds.map_or((p, p), |(lo, hi)| (lo.min(p), hi.max(p))));
            }
        }
        // (un fichier abîmé pourrait tourner en rond)
        if deep < 32 {
            open.extend(list(&node["children"]).into_iter().map(|c| (c, place, deep + 1)));
        }
    }
    bounds
}

/// La forme proposée pour un modèle : à sa taille
pub(crate) fn solid_for(model: &str, round: bool) -> SolidData {
    let (lo, hi) = model_bounds(model).unwrap_or((Vec3::new(-0.5, 0.0, -0.5), Vec3::new(0.5, 1.0, 0.5)));
    let (mid, size) = ((lo + hi) * 0.5, hi - lo);
    let wide = (size.x + size.z) * 0.5;
    let r4 = |v: f32| (v * 10000.0).round() / 10000.0;
    SolidData { round, pos: [mid.x, lo.y, mid.z].map(r4), size: if round { [wide, size.y, wide] } else { size.to_array() }.map(r4), yaw: 0.0 }
}

// ───────────────────────────── À l'écran ─────────────────────────────

/// Un objet dont le fichier manque sur ce PC (circuit reçu d'un ami) : ses
/// collisions existent quand même, on les montre au lieu d'un mur invisible
#[derive(Component)]
pub(crate) struct Awaited {
    pub(crate) scene: Handle<Scene>,
    pub(crate) object: PropObject,
}

/// Une boîte dessinée à la place d'une forme
#[derive(Component)]
pub(crate) struct SolidView;

pub(crate) fn show_missing(
    mut commands: Commands,
    waiting: Query<(Entity, &Awaited)>,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (e, a) in &waiting {
        match server.load_state(&a.scene) {
            LoadState::Failed(_) => {
                warn!("Objet du circuit introuvable : {}", a.object.model);
                let grey = materials.add(StandardMaterial { base_color: Color::srgb(0.45, 0.46, 0.5), perceptual_roughness: 0.9, ..default() });
                for s in solids_of(&a.object) {
                    commands.spawn((view_of(&s, &mut meshes), MeshMaterial3d(grey.clone()), PropEntity, CircuitEntity));
                }
            }
            LoadState::Loaded => {}
            _ => continue,
        }
        commands.entity(e).remove::<Awaited>();
    }
}

fn view_of(s: &Solid, meshes: &mut Assets<Mesh>) -> (Mesh3d, Transform) {
    let tall = s.top - s.bottom;
    let mesh: Mesh = if s.round { Cylinder::new(s.half.x, tall).mesh().resolution(8).into() } else { Cuboid::new(s.half.y * 2.0, tall, s.half.x * 2.0).into() };
    let at = Vec3::new(s.center.x, prop_height(&layout(), s.foot) + s.bottom + tall * 0.5, s.center.y);
    (Mesh3d(meshes.add(mesh)), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(s.yaw)))
}

/// Réglage F1 « Voir les collisions » : les formes par-dessus les objets
/// (essai de circuit seulement)
pub(crate) fn show_solids(
    mut commands: Commands,
    views: Query<Entity, With<SolidView>>,
    active: Res<ActiveCircuit>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shown: Local<Option<u64>>,
) {
    let want = (PROP_SOLIDS_SHOWN.get() && (testing() || cfg!(feature = "banc"))).then_some(active.version);
    if *shown == want && (want.is_none() || !views.is_empty()) {
        return;
    }
    for e in &views {
        commands.entity(e).despawn();
    }
    *shown = want;
    if want.is_some() {
        let red = materials.add(StandardMaterial { base_color: Color::srgba(1.0, 0.25, 0.15, 0.4), alpha_mode: AlphaMode::Blend, unlit: true, ..default() });
        for s in &layout().solids {
            commands.spawn((view_of(s, &mut meshes), MeshMaterial3d(red.clone()), bevy::pbr::NotShadowCaster, SolidView, CircuitEntity));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(rot: [f32; 3], scale: f32) -> PropObject {
        PropObject { model: "props/rocher.obj".into(), pos: [10.0, 0.0, 5.0], rot, scale, solids: Vec::new() }
    }

    #[test]
    fn a_solid_follows_its_object() {
        let s = SolidData { round: false, pos: [1.0, 0.0, 0.0], size: [2.0, 3.0, 4.0], yaw: 0.0 };
        let p = Solid::new(&object([0.0; 3], 2.0), &s);
        assert!(p.center.distance(Vec2::new(12.0, 5.0)) < 1e-3, "{p:?}");
        assert!((p.half - Vec2::new(4.0, 2.0)).length() < 1e-3 && (p.top - 6.0).abs() < 1e-3 && p.bottom.abs() < 1e-3, "{p:?}");
        // tourné d'un quart de tour : son x part vers -Z
        let p = Solid::new(&object([0.0, 90.0, 0.0], 1.0), &s);
        assert!(p.center.distance(Vec2::new(10.0, 4.0)) < 1e-3, "{p:?}");
        // couché sur le côté : sa hauteur devient sa largeur
        let p = Solid::new(&object([0.0, 0.0, 90.0], 1.0), &SolidData { pos: [0.0; 3], ..s });
        assert!((p.half - Vec2::new(2.0, 1.5)).length() < 1e-3 && (p.top - 1.0).abs() < 1e-3 && (p.bottom + 1.0).abs() < 1e-3, "{p:?}");
    }

    #[test]
    fn what_we_see_is_what_we_hit() {
        // la boîte de collision couvre la même place que la forme, ni plus ni moins
        let lay = TrackLayout::build(&CircuitData::base());
        for (round, yaw) in [(false, 0.0), (false, 33.0), (true, 0.0), (true, 70.0)] {
            let s = Solid::new(&object([0.0, 25.0, 0.0], 1.0), &SolidData { round, pos: [0.0; 3], size: [3.0, 2.0, 5.0], yaw });
            let blocks = s.obstacles(&lay);
            let y = blocks[0].base_y + 1.0;
            for i in 0..2000 {
                let p = s.center + Vec2::from_angle(i as f32 * 2.4) * (i as f32 / 2000.0 * 5.0);
                let (hit, d) = (blocks.iter().any(|b| b.solid_at(p.x, p.y, y)), s.distance(p));
                if d < -0.15 {
                    assert!(hit, "trou en {p} ({round}, {yaw})");
                } else if d > 0.1 {
                    assert!(!hit, "mur invisible en {p} ({round}, {yaw})");
                }
            }
        }
    }

    #[test]
    fn sizes_come_from_the_file() {
        let (lo, hi) = obj_bounds("v 1 2 3\nvn 9 9 9\nv -1 0 5\n").unwrap();
        assert_eq!((lo, hi), (Vec3::new(-1.0, 0.0, 3.0), Vec3::new(1.0, 2.0, 5.0)));
        let gltf = r#"{"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"children":[1],"translation":[0,1,0]},{"mesh":0,"scale":[2,2,2]}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],"accessors":[{"min":[-1,0,-1],"max":[1,1,1]}]}"#;
        assert_eq!(gltf_bounds(gltf.as_bytes()).unwrap(), (Vec3::new(-2.0, 1.0, -2.0), Vec3::new(2.0, 3.0, 2.0)));
        assert!(gltf_bounds(b"glTFxx").is_none() && gltf_bounds(b"").is_none());
        // les modèles livrés avec le jeu se lisent
        for m in ["props/rocher.obj", "props/pump.glb"] {
            let (lo, hi) = model_bounds(m).expect(m);
            assert!((hi - lo).min_element() > 0.5 && (hi - lo).max_element() < 30.0, "{m} : {lo} {hi}");
        }
    }

    #[test]
    fn old_files_and_untouched_ones_stay_the_same() {
        let old = r#"{"model":"arbre","pos":[1.0,0.0,2.0],"rot":[0.0,0.0,0.0],"scale":1.0}"#;
        let o: PropObject = serde_json::from_str(old).unwrap();
        assert!(o.solids.is_empty());
        assert_eq!(serde_json::to_string(&o).unwrap(), old);
    }
}
