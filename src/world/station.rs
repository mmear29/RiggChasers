//! Station essence : un décor en voxels posé sur la piste (éditeur, onglet
//! « Déployables »), avec ses collisions (îlot, pompes, piliers, auvent,
//! boutique...), une petite plateforme de 20 cm entourée de rampes, et 4
//! places de stationnement autour des deux pompes.
//!
//! Une voiture qui s'arrête les 4 roues dans une place déclenche l'évènement
//! `CarParked` (et `CarLeftBay` quand elle en sort) : la base pour de futures
//! règles (faire le plein, réparer...). Une station posée hors de la piste
//! est ignorée (ses places ne comptent pas).
//!
//! Le modèle (assets/models/station_essence.glb) vient de Blender
//! (sources_blender/stations_essence.blend, texte « rr_station_voxels.py ») :
//! les dimensions ci-dessous doivent rester celles du modèle. Repère de la
//! station : `a` dans le sens de circulation, `b` en travers (vers la
//! boutique), au niveau du sol de la piste.

use crate::*;
use serde::{Deserialize, Serialize};

/// Une station posée sur le circuit
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct StationData {
    pub(crate) x: f32,
    pub(crate) z: f32,
    /// Orientation (degrés) : 0 = la station regarde vers +x
    pub(crate) yaw: f32,
}

/// Modèle 3D de la station
pub(crate) const STATION_MODEL: &str = "models/station_essence.glb";
/// Hauteur de la plateforme (m)
pub(crate) const STATION_PLATFORM: f32 = 0.2;
/// Emprise : a dans [-8, 8], b dans [-7.5, 8.5]
pub(crate) const STATION_A: (f32, f32) = (-8.0, 8.0);
pub(crate) const STATION_B: (f32, f32) = (-7.5, 8.5);
/// Longueur des rampes tout autour de la plateforme (m)
const RAMP: f32 = 1.0;
/// Places de stationnement : (a0, a1, b0, b1), numérotées 1 à 4
pub(crate) const STATION_BAYS: [(f32, f32, f32, f32); 4] = [(-5.5, 0.0, 0.9, 3.9), (0.0, 5.5, 0.9, 3.9), (-5.5, 0.0, -3.9, -0.9), (0.0, 5.5, -3.9, -0.9)];

/// Blocs de collision posés sur la plateforme : (a0, a1, b0, b1, dessus, épaisseur),
/// hauteurs au-dessus de la plateforme
const STATION_BLOCKS: [(f32, f32, f32, f32, f32, f32); 12] = [
    // îlot (bordure rouge et blanche)
    (-5.5, 5.5, -0.75, 0.75, 0.25, 0.25),
    // deux pompes
    (-3.25, -2.25, -0.5, 0.5, 2.5, 2.5),
    (2.25, 3.25, -0.5, 0.5, 2.5, 2.5),
    // deux piliers
    (-5.25, -4.75, -0.25, 0.25, 4.5, 4.5),
    (4.75, 5.25, -0.25, 0.25, 4.5, 4.5),
    // auvent (on passe dessous)
    (-7.25, 7.25, -5.25, 5.25, 6.5, 2.0),
    // boutique (et son toit)
    (-3.75, 3.75, 5.5, 8.5, 3.5, 3.5),
    // totem des prix (et son panneau)
    (6.0, 7.0, -7.75, -7.0, 5.5, 5.5),
    // pile de pneus
    (-6.75, -5.75, 6.0, 7.0, 1.0, 1.0),
    // gonfleur
    (5.5, 6.0, 6.5, 6.75, 1.5, 1.5),
    // poubelles (sur l'îlot)
    (-4.75, -4.25, -0.25, 0.25, 1.0, 1.0),
    (4.25, 4.75, -0.25, 0.25, 1.0, 1.0),
];

impl StationData {
    pub(crate) fn center(&self) -> Vec2 {
        Vec2::new(self.x, self.z)
    }
    fn psi(&self) -> f32 {
        self.yaw.to_radians()
    }
    /// Directions monde (à plat) de +a et +b
    pub(crate) fn axes(&self) -> (Vec2, Vec2) {
        let (s, c) = self.psi().sin_cos();
        (Vec2::new(c, -s), Vec2::new(-s, -c))
    }
    /// Point du monde (x, z) d'un point (a, b) de la station
    pub(crate) fn world(&self, a: f32, b: f32) -> Vec2 {
        let (ea, eb) = self.axes();
        self.center() + ea * a + eb * b
    }
    /// Coordonnées (a, b) de la station d'un point du monde
    pub(crate) fn local(&self, p: Vec2) -> (f32, f32) {
        let (ea, eb) = self.axes();
        let d = p - self.center();
        (d.dot(ea), d.dot(eb))
    }
    /// Place (0..3) qui contient ce point, s'il y en a une
    pub(crate) fn bay_at(&self, p: Vec2) -> Option<usize> {
        let (a, b) = self.local(p);
        STATION_BAYS.iter().position(|(a0, a1, b0, b1)| a >= *a0 && a <= *a1 && b >= *b0 && b <= *b1)
    }
    /// Place où cette voiture a ses 4 roues, s'il y en a une
    pub(crate) fn bay_of(&self, car: &Transform, model: u8) -> Option<usize> {
        if self.center().distance(car.translation.xz()) > 20.0 {
            return None;
        }
        let bays = car_dims(model).wheels.map(|(wx, wz)| self.bay_at(car.transform_point(Vec3::new(wx, 0.0, wz)).xz()));
        bays[0].filter(|b| bays.iter().all(|x| *x == Some(*b)))
    }
    /// Milieu d'une place, et sens de la voiture qui s'y gare
    pub(crate) fn bay_middle(&self, bay: usize) -> (Vec2, Vec2) {
        let (a0, a1, b0, b1) = STATION_BAYS[bay % 4];
        (self.world((a0 + a1) * 0.5, (b0 + b1) * 0.5), self.axes().0)
    }
    /// Les 4 coins de l'emprise (pour l'éditeur)
    pub(crate) fn footprint(&self) -> [Vec2; 4] {
        let (a0, a1) = STATION_A;
        let (b0, b1) = STATION_B;
        [self.world(a0, b0), self.world(a1, b0), self.world(a1, b1), self.world(a0, b1)]
    }
    /// Orientation qui suit la piste en ce point (degrés)
    pub(crate) fn yaw_along(lay: &TrackLayout, p: Vec2) -> f32 {
        let (u, _) = lay.uv(p);
        let d = lay.frame(u).1;
        // +a = (cos ψ, -sin ψ) doit suivre la direction de la course
        (-d.y).atan2(d.x).to_degrees()
    }
}

/// Hauteur du sol de la piste sous la station
fn station_base(lay: &TrackLayout, s: &StationData) -> f32 {
    let (u, r) = lay.uv(s.center());
    lay.base_height(u, r)
}

/// La station est-elle sur la piste ? (sinon ses places sont ignorées)
pub(crate) fn station_on_track(lay: &TrackLayout, s: &StationData) -> bool {
    lay.drivable(s.center())
}

/// Les stations du circuit où l'on peut se garer
pub(crate) fn usable_stations(stations: &[StationData]) -> Vec<StationData> {
    let lay = layout();
    stations.iter().filter(|s| station_on_track(&lay, s)).cloned().collect()
}

/// Ce point est-il sous l'emprise d'une station ?
pub(crate) fn on_station(lay: &TrackLayout, p: Vec2) -> bool {
    lay.data.stations.iter().any(|s| {
        let (a, b) = s.local(p);
        a >= STATION_A.0 - 0.5 && a <= STATION_A.1 + 0.5 && b >= STATION_B.0 - 0.5 && b <= STATION_B.1 + 0.5
    })
}

/// La station déborde-t-elle sur le chemin du camion ?
pub(crate) fn station_on_truck_path(lay: &TrackLayout, s: &StationData) -> bool {
    let (a0, a1) = STATION_A;
    let (b0, b1) = STATION_B;
    (0..=8).flat_map(|i| (0..=8).map(move |j| (i, j))).any(|(i, j)| {
        let p = s.world(a0 + (a1 - a0) * i as f32 / 8.0, b0 + (b1 - b0) * j as f32 / 8.0);
        (lay.uv(p).1 - lay.mid_r).abs() < TRUCK_HALF_WIDTH + 0.8
    })
}

/// Les obstacles (sol + collisions) d'une station : la plateforme avec ses
/// rampes et ses blocs dans le sens `a`, et un second obstacle tourné de 90°
/// pour les rampes des deux côtés `b`
pub(crate) fn station_obstacles(lay: &TrackLayout, s: &StationData) -> [Obstacle; 2] {
    let base_y = station_base(lay, s);
    let (a0, a1) = STATION_A;
    let (b0, b1) = STATION_B;
    let p = STATION_PLATFORM;
    let seg = |u0: f32, u1: f32, v0: f32, v1: f32, h0: f32, h1: f32, thick: f32| ObstacleSegment {
        u_start: u0,
        u_end: u1,
        v_min: v0,
        v_max: v1,
        h_start: h0,
        h_end: h1,
        thickness: thick,
        solid: true,
        inside: false,
    };
    // plateforme et rampes : un sol, pas des blocs
    let floor = |s: ObstacleSegment| ObstacleSegment { solid: false, ..s };
    let psi = s.psi();
    // Obstacle « a » : avant = +a ; v = -b (voir `Obstacle::right`)
    let mut along = vec![
        floor(seg(a0, a0 + RAMP, -(b1 - RAMP), -(b0 + RAMP), 0.0, p, p)),
        floor(seg(a0 + RAMP, a1 - RAMP, -(b1 - RAMP), -(b0 + RAMP), p, p, p)),
        floor(seg(a1 - RAMP, a1, -(b1 - RAMP), -(b0 + RAMP), p, 0.0, p)),
    ];
    for (x0, x1, y0, y1, top, thick) in STATION_BLOCKS {
        along.push(seg(x0, x1, -y1, -y0, p + top, p + top, thick));
    }
    let a_obs = Obstacle {
        anchor: s.center(),
        yaw: psi - FRAC_PI_2,
        half_width: b1.abs().max(b0.abs()),
        angular_velocity: 0.0,
        lin_vel: Vec2::ZERO,
        pivot: s.center(),
        base_y,
        slope: 0.0,
        base_vy: 0.0,
        slope_rate: 0.0,
        segments: along,
        carrier: false,
        passing: false,
    };
    // Obstacle « b » : avant = +b, droite = +a (rampes des deux grands côtés ;
    // côté boutique, de part et d'autre de la boutique)
    let shop = (STATION_BLOCKS[6].0, STATION_BLOCKS[6].1);
    let across = vec![
        floor(seg(b0, b0 + RAMP, a0 + RAMP, a1 - RAMP, 0.0, p, p)),
        floor(seg(b1 - RAMP, b1, a0 + RAMP, shop.0, p, 0.0, p)),
        floor(seg(b1 - RAMP, b1, shop.1, a1 - RAMP, p, 0.0, p)),
    ];
    let b_obs = Obstacle {
        anchor: s.center(),
        // avant = +b = (-sin ψ, -cos ψ) : c'est le lacet ψ lui-même
        yaw: psi,
        half_width: a1.abs().max(a0.abs()),
        angular_velocity: 0.0,
        lin_vel: Vec2::ZERO,
        pivot: s.center(),
        base_y,
        slope: 0.0,
        base_vy: 0.0,
        slope_rate: 0.0,
        segments: across,
        carrier: false,
        passing: false,
    };
    [a_obs, b_obs]
}

/// Les obstacles de toutes les stations du circuit
pub(crate) fn all_station_obstacles(lay: &TrackLayout) -> Vec<Obstacle> {
    lay.data.stations.iter().flat_map(|s| station_obstacles(lay, s)).collect()
}

/// Une station dans la scène
#[derive(Component)]
pub(crate) struct StationEntity;

/// Pose les stations du circuit (modèle 3D)
pub(crate) fn spawn_stations(commands: &mut Commands, lay: &TrackLayout, asset_server: &AssetServer) {
    for s in &lay.data.stations {
        let y = station_base(lay, s);
        commands.spawn((
            SceneRoot(asset_server.load(GltfAssetLabel::Scene(0).from_asset(STATION_MODEL))),
            Transform::from_xyz(s.x, y, s.z).with_rotation(Quat::from_rotation_y(s.psi())),
            StationEntity,
            CircuitEntity,
        ));
    }
}

// ───────────────────────────── Places de stationnement ─────────────────────────────

/// Une voiture vient de s'arrêter les 4 roues dans une place
#[derive(Event, Clone, Copy, Debug)]
pub(crate) struct CarParked {
    pub(crate) car: Entity,
    /// Numéro de la voiture (joueurs 0-7, PNJ ensuite)
    pub(crate) slot: u8,
    /// Station (index dans le circuit) et place (0..3)
    pub(crate) station: usize,
    pub(crate) bay: usize,
}

/// La voiture garée est repartie (ou n'est plus entièrement dans sa place)
#[derive(Event, Clone, Copy, Debug)]
pub(crate) struct CarLeftBay {
    pub(crate) car: Entity,
    pub(crate) slot: u8,
    pub(crate) station: usize,
    pub(crate) bay: usize,
}

/// Où en est une voiture avec les places de stationnement
#[derive(Component, Default)]
pub(crate) struct ParkState {
    /// Place où sont ses 4 roues en ce moment (station, place)
    pub(crate) inside: Option<(usize, usize)>,
    /// Temps passé arrêtée dans cette place
    pub(crate) still: f32,
    /// Garée (évènement envoyé)
    pub(crate) parked: bool,
}

/// Détecte les voitures garées dans une place (les 4 roues dedans, à l'arrêt)
#[allow(clippy::type_complexity)]
pub(crate) fn detect_parking(
    mut commands: Commands,
    time: Res<Time>,
    active: Res<ActiveCircuit>,
    mut cars: Query<(Entity, &Transform, &VehicleBody, &DrivenCar, &CarModel, Option<&mut ParkState>)>,
    mut parked: EventWriter<CarParked>,
    mut left: EventWriter<CarLeftBay>,
) {
    let dt = time.delta_secs();
    let lay = layout();
    let stations = &active.data.stations;
    // (stations hors de la piste : ignorées)
    let usable: Vec<bool> = stations.iter().map(|s| station_on_track(&lay, s)).collect();
    for (e, tf, body, car, model, state) in &mut cars {
        let Some(mut state) = state else {
            commands.entity(e).insert(ParkState::default());
            continue;
        };
        let mut inside = None;
        if !stations.is_empty() && !body.flipped {
            let wheels: Vec<Vec2> = car_dims(model.0)
                .wheels
                .iter()
                .map(|(wx, wz)| {
                    let p = tf.transform_point(Vec3::new(*wx, 0.0, *wz));
                    Vec2::new(p.x, p.z)
                })
                .collect();
            for (si, s) in stations.iter().enumerate() {
                if !usable[si] || s.center().distance(wheels[0]) > 20.0 {
                    continue;
                }
                let bays: Vec<Option<usize>> = wheels.iter().map(|w| s.bay_at(*w)).collect();
                if let Some(b) = bays[0].filter(|b| bays.iter().all(|x| *x == Some(*b))) {
                    inside = Some((si, b));
                    break;
                }
            }
        }
        if inside != state.inside {
            if state.parked {
                if let Some((station, bay)) = state.inside {
                    left.send(CarLeftBay { car: e, slot: car.slot, station, bay });
                }
            }
            state.inside = inside;
            state.still = 0.0;
            state.parked = false;
        }
        let Some((station, bay)) = state.inside else { continue };
        let speed = Vec2::new(body.vel.x, body.vel.z).length();
        if speed < STATION_PARK_SPEED.get() {
            state.still += dt;
        } else {
            state.still = 0.0;
            if state.parked && speed > STATION_PARK_SPEED.get() * 3.0 {
                state.parked = false;
                left.send(CarLeftBay { car: e, slot: car.slot, station, bay });
            }
        }
        if !state.parked && state.still >= STATION_PARK_TIME.get() {
            state.parked = true;
            parked.send(CarParked { car: e, slot: car.slot, station, bay });
        }
    }
}

/// Pour l'instant : un message dans le chat (et le journal) quand une
/// voiture se gare ou repart
pub(crate) fn announce_parking(
    mut parked: EventReader<CarParked>,
    mut left: EventReader<CarLeftBay>,
    local: Query<(), With<LocalCar>>,
    mut chat: ResMut<Chat>,
) {
    for p in parked.read() {
        info!("Voiture {} garée : station {}, place {}", p.slot, p.station + 1, p.bay + 1);
        if local.get(p.car).is_ok() {
            chat.system(&format!("Garé à la station, place {}", p.bay + 1));
        }
    }
    for p in left.read() {
        info!("Voiture {} repartie de la station {}, place {}", p.slot, p.station + 1, p.bay + 1);
        if local.get(p.car).is_ok() {
            chat.system(&format!("Place {} libérée", p.bay + 1));
        }
    }
}
