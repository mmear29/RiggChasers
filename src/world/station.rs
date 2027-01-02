//! Station essence : un décor en voxels posé sur la piste (éditeur, onglet
//! « Déployables »), avec ses collisions (îlot, pompes, piliers, auvent,
//! boutique...) et une petite plateforme de 20 cm entourée de rampes.
//!
//! Une voiture est garée quand elle a les 4 roues sur cette plateforme, où
//! qu'elle soit, pendant une seconde (`holds`, évènements `CarParked` et
//! `CarLeftStation`). Une station posée hors de la piste est ignorée.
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
/// Les 4 places peintes au sol, (a0, a1, b0, b1) : là où visent les PNJ, rien
/// de plus (tout le sol de la station sert à se garer)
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
    /// Ce point est-il au-dessus de la plateforme (sans ses rampes) ?
    fn floor_at(&self, p: Vec2) -> bool {
        let (a, b) = self.local(p);
        (STATION_A.0 + RAMP..=STATION_A.1 - RAMP).contains(&a) && (STATION_B.0 + RAMP..=STATION_B.1 - RAMP).contains(&b)
    }
    /// Cette voiture a-t-elle ses 4 roues sur le sol de la station ?
    pub(crate) fn holds(&self, lay: &TrackLayout, car: &Transform, model: u8) -> bool {
        // (ni sur l'auvent, ni en train de sauter par-dessus)
        self.center().distance(car.translation.xz()) < 20.0
            && car.translation.y < station_base(lay, self) + STATION_PLATFORM + 2.0
            && car_dims(model).wheels.iter().all(|(wx, wz)| self.floor_at(car.transform_point(Vec3::new(*wx, 0.0, *wz)).xz()))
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

/// La station est-elle sur la piste ? (sinon on ne peut pas s'y garer)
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
        lay.truck_off(p) < TRUCK_HALF_WIDTH + 0.8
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

// ───────────────────────────── Se garer ─────────────────────────────

/// Une voiture vient de se garer : ses 4 roues sont sur le sol de la station
/// depuis `STATION_PARK_TIME`
#[derive(Event, Clone, Copy, Debug)]
pub(crate) struct CarParked {
    pub(crate) car: Entity,
    /// Numéro de la voiture (joueurs 0-7, PNJ ensuite)
    pub(crate) slot: u8,
    /// Station (index dans le circuit)
    pub(crate) station: usize,
}

/// La voiture garée est repartie (une roue au moins a quitté le sol de la station)
#[derive(Event, Clone, Copy, Debug)]
pub(crate) struct CarLeftStation {
    pub(crate) slot: u8,
    pub(crate) station: usize,
}

/// Où en est une voiture avec les stations
#[derive(Component, Default)]
pub(crate) struct ParkState {
    /// Station où sont ses 4 roues en ce moment
    pub(crate) inside: Option<usize>,
    /// Temps passé dessus
    pub(crate) since: f32,
    /// Garée (évènement envoyé)
    pub(crate) parked: bool,
}

/// Détecte les voitures garées : les 4 roues sur le sol d'une station, n'importe
/// où et dans n'importe quel sens, assez longtemps
#[allow(clippy::type_complexity)]
pub(crate) fn detect_parking(
    mut commands: Commands,
    time: Res<Time>,
    active: Res<ActiveCircuit>,
    mut cars: Query<(Entity, &Transform, &VehicleBody, &DrivenCar, &CarModel, Option<&mut ParkState>)>,
    mut parked: EventWriter<CarParked>,
    mut left: EventWriter<CarLeftStation>,
) {
    let lay = layout();
    let stations = &active.data.stations;
    // (stations hors de la piste : ignorées)
    let usable: Vec<bool> = stations.iter().map(|s| station_on_track(&lay, s)).collect();
    for (e, tf, body, car, model, state) in &mut cars {
        let Some(mut state) = state else {
            commands.entity(e).insert(ParkState::default());
            continue;
        };
        let inside = if body.flipped { None } else { (0..stations.len()).find(|k| usable[*k] && stations[*k].holds(&lay, tf, model.0)) };
        if inside != state.inside {
            if let (true, Some(station)) = (state.parked, state.inside) {
                left.send(CarLeftStation { slot: car.slot, station });
            }
            *state = ParkState { inside, ..default() };
        }
        let Some(station) = state.inside else { continue };
        state.since += time.delta_secs();
        if !state.parked && state.since >= STATION_PARK_TIME.get() {
            state.parked = true;
            parked.send(CarParked { car: e, slot: car.slot, station });
        }
    }
}

/// Un message dans le chat (et le journal) quand une voiture se gare
pub(crate) fn announce_parking(mut parked: EventReader<CarParked>, mut left: EventReader<CarLeftStation>, local: Query<(), With<LocalCar>>, mut chat: ResMut<Chat>) {
    for p in parked.read() {
        info!("Voiture {} garée à la station {}", p.slot, p.station + 1);
        if local.get(p.car).is_ok() {
            chat.system("Garé à la station");
        }
    }
    for p in left.read() {
        info!("Voiture {} repartie de la station {}", p.slot, p.station + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Toute la plateforme compte, dans tous les sens ; ni les rampes, ni le
    /// dessus de l'auvent
    #[test]
    fn the_whole_floor_is_a_parking() {
        let s = StationData { x: 12.0, z: -30.0, yaw: 35.0 };
        let lay = layout();
        let car = |a: f32, b: f32, turn: f32, up: f32| {
            let p = s.world(a, b);
            Transform::from_xyz(p.x, station_base(&lay, &s) + STATION_PLATFORM + 0.4 + up, p.y).with_rotation(Quat::from_rotation_y(turn))
        };
        for model in 0..cars().len() as u8 {
            // au milieu d'une place, à cheval sur deux, de travers, côté boutique
            for (a, b, turn) in [(2.75, 2.4, 0.0), (0.0, 2.4, 0.0), (-3.0, -3.9, 1.0), (0.0, -4.0, 2.5)] {
                assert!(s.holds(&lay, &car(a, b, s.psi() - FRAC_PI_2 + turn, 0.0), model), "voiture {model} en {a}, {b}");
            }
            // à cheval sur le bord, à côté, sur le toit
            for (a, b, up) in [(7.0, 2.4, 0.0), (0.0, -6.5, 0.0), (20.0, 0.0, 0.0), (0.0, 2.4, 6.5)] {
                assert!(!s.holds(&lay, &car(a, b, s.psi() - FRAC_PI_2, up), model), "voiture {model} en {a}, {b}");
            }
        }
    }
}
