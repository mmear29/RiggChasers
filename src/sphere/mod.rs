//! Un circuit en forme de planète (500 m de diamètre), sur le dehors de
//! laquelle on roule : « Planète (ébauche) », dans la liste des circuits, ou
//! « Éditeur > Sphère (ébauche) » pour un essai (F1, touches 1 à 5).
//!
//! **Le jeu tourne tel quel, à plat** : conduite, PNJ, camion, objets, traces
//! et dégâts sont ceux des courses, sans une ligne de physique changée. Le
//! tracé est un sol sans fin ni mur (`TrackLayout::open`), et la planète roule
//! sous la voiture suivie : `Frame` (`frame.rs`) dit quel endroit de la sphère
//! est sous elle. Après chaque pas de conduite, `reframe` y reporte tout ce qui
//! est posé par terre ; et juste avant de dessiner, `display.rs` penche chaque
//! chose comme le sol sous elle. Ce qui se passe loin de la voiture suivie (un
//! PNJ, une roquette) se calcule vu de là-bas : `around` et `View`.

pub(crate) mod display;
pub(crate) mod frame;
pub(crate) mod ground;
pub(crate) mod ruts;

use crate::camera::CameraOrbits;
use crate::*;
use bevy::core_pipeline::Skybox;
use bevy::math::{DQuat, DVec3};
pub(crate) use frame::*;
use ground::SphereMaterial;
use std::sync::Arc;

/// Distance d'affichage (m) : la planète entière, vue de loin
const FAR: f32 = 4000.0;
/// Avance (m) du camion sur le pôle nord, au départ
pub(crate) const TRUCK_START: f32 = 60.0;
/// Plus loin que ça (m) de l'origine, le repère à plat y est ramené (au-delà,
/// les nombres perdent leurs millimètres)
const RECENTER: f32 = 2000.0;

// ───────────────────────────── Géométrie ─────────────────────────────

/// Repère posé sur la sphère (centrée à l'origine) : Y vers le ciel, le reste
/// à plat sur le sol. (En double précision : il avance de millimètres.)
#[derive(Clone, Copy, Debug)]
pub(crate) struct Perch(DQuat);

impl Perch {
    /// Posé dans la direction `up` depuis le centre, son avant (-Z) vers `ahead`
    pub(crate) fn new(up: Vec3, ahead: Vec3) -> Self {
        let up = up.as_dvec3().normalize_or(DVec3::Y);
        let ahead = ahead.as_dvec3();
        let ahead = (ahead - up * ahead.dot(up)).normalize_or(up.any_orthonormal_vector());
        Perch(DQuat::from_mat3(&bevy::math::DMat3::from_cols(ahead.cross(up), up, -ahead)))
    }
    pub(crate) fn up(&self) -> Vec3 {
        (self.0 * DVec3::Y).as_vec3()
    }
    pub(crate) fn rotation(&self) -> Quat {
        self.0.as_quat()
    }
    /// Avance de `step` mètres (x, z du repère) le long du sol, tout droit
    pub(crate) fn slide(&mut self, step: Vec2, radius: f32) {
        let d = DVec3::new(step.x as f64, 0.0, step.y as f64);
        let far = d.length();
        if far > 0.0 {
            let axis = DVec3::Y.cross(d / far);
            self.0 = (self.0 * DQuat::from_axis_angle(axis, far / radius.max(1.0) as f64)).normalize();
        }
    }
}

/// Où l'on est sur la sphère. Le dessin du sol (`assets/shaders/sphere.wgsl`)
/// suit la même règle : les changer ensemble.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Place {
    NorthPole,
    SouthPole,
    RedRoad,
    GreenRoad,
    Dust,
}

impl Place {
    /// La zone de jeu à cet endroit : une route compte comme le pôle de sa couleur
    pub(crate) fn zone(self) -> ZoneKind {
        match self {
            Place::NorthPole | Place::GreenRoad => ZoneKind::Pickup,
            Place::SouthPole | Place::RedRoad => ZoneKind::Use,
            Place::Dust => ZoneKind::Neutral,
        }
    }

    /// Part de chaque sol (herbe, asphalte, boue) : l'allure des traces
    pub(crate) fn soil(self) -> [f32; 3] {
        match self {
            Place::NorthPole => [1.0, 0.0, 0.0],
            Place::SouthPole => [0.0, 0.0, 1.0],
            _ => [0.0, 1.0, 0.0],
        }
    }
}

/// Distance (m, au sol) du pôle nord au point dans la direction `d`
pub(crate) fn from_north(d: Vec3, radius: f32) -> f32 {
    d.xz().length().atan2(d.y) * radius
}

/// Les deux routes sont les deux moitiés d'un même grand cercle, qui passe par
/// les pôles : la rouge du côté des x positifs, la verte en face
pub(crate) fn place_at(d: Vec3, radius: f32, zone: f32, half_road: f32) -> Place {
    let north = from_north(d, radius);
    if north < zone {
        Place::NorthPole
    } else if PI * radius - north < zone {
        Place::SouthPole
    } else if (d.z.clamp(-1.0, 1.0).asin() * radius).abs() < half_road {
        if d.x > 0.0 { Place::RedRoad } else { Place::GreenRoad }
    } else {
        Place::Dust
    }
}

fn here(d: Vec3) -> Place {
    place_at(d, SPHERE_RADIUS.get(), SPHERE_ZONE_RADIUS.get(), SPHERE_ROAD_WIDTH.get() * 0.5)
}

// ───────────────────────────── L'essai ─────────────────────────────

/// Demande un essai de la planète (menu Éditeur)
#[derive(Event)]
pub(crate) struct TryPlanet {
    pub(crate) bots: u8,
    /// Le terrain d'essai de la boue à la place
    pub(crate) mud: bool,
}

/// Partie d'essai sur la planète, comme celles de l'éditeur : F1 et touches de
/// test, puis retour au menu Éditeur
#[allow(clippy::type_complexity)]
fn start_trial(
    mut asked: EventReader<TryPlanet>,
    (mut active, mut net, mut choice, mut setup): (ResMut<ActiveCircuit>, ResMut<Net>, ResMut<CarChoice>, ResMut<MatchSetup>),
    mut test: ResMut<crate::editor::EditorTest>,
    mut next: ResMut<NextState<AppState>>,
    (mut commands, mut meshes, mut materials, models): (Commands, ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>, Res<CarModels>),
    mut me: Query<(Entity, (&mut DrivenCar, &mut CarModel, &mut CarDamage, &mut PlayerProfile), &CarLook), With<LocalCar>>,
) {
    let Some(asked) = asked.read().last() else { return };
    if asked.mud {
        active.set("essai_boue", CircuitData::mud_lab());
        crate::fx::mud_lab::plain_mode();
    } else {
        active.set(PLANET_CIRCUIT_ID, CircuitData::planet());
    }
    (net.enabled, net.role, net.my_index) = (false, Role::Host, Some(0));
    net.remote.clear();
    // la dernière voiture choisie (sinon la première des voitures en voxels)
    let wanted = choice.0.unwrap_or(1).min(car_count().saturating_sub(1));
    choice.0 = Some(wanted);
    if let Ok((e, (mut car, mut model, mut damage, mut profile), look)) = me.get_single_mut() {
        prepare_local_car(&mut commands, e, (&mut car, &mut model, &mut damage, &mut profile), &models, &mut meshes, &mut materials, wanted, *look, 0);
    }
    set_testing(true);
    *test = crate::editor::EditorTest(true, (setup.npc, setup.bots));
    (setup.npc, setup.bots) = (asked.bots > 0, asked.bots);
    setup.start_match();
    next.set(AppState::Playing);
}

/// Condition de système : une partie se joue sur la planète
pub(crate) fn on_planet(screen: Res<State<AppState>>, ret: Res<SettingsReturn>) -> bool {
    on() && in_match(screen.get(), &ret)
}

/// Pose la voiture à l'arrêt à un des endroits de l'essai (voir `Frame::spot`)
pub(crate) fn go_to(n: usize, ground: &Ground, tf: &mut Transform, body: &mut VehicleBody, trail: &mut SkidTrail) {
    let (p, yaw) = frame().spot(n, ground);
    body.place(tf, Vec3::new(p.x, 0.0, p.y), yaw);
    trail.prev = None;
}

/// Touches 1 à 5 de l'essai
#[allow(clippy::type_complexity)]
pub(crate) fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    (menu, chat): (Res<crate::ui::debug_menu::DebugMenu>, Res<Chat>),
    ground: Res<Ground>,
    mut me: Query<(&mut Transform, &mut VehicleBody, &mut SkidTrail, &Health), With<LocalCar>>,
) {
    if !testing() || menu.typing || chat.typing {
        return;
    }
    let to = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5].iter().position(|k| keys.just_pressed(*k));
    let (Some(n), Ok((mut tf, mut body, mut trail, health))) = (to, me.get_single_mut()) else { return };
    if !health.dead {
        go_to(n + 1, &ground, &mut tf, &mut body, &mut trail);
    }
}

// ───────────────────────────── À chaque image ─────────────────────────────

/// Taille changée (F1) : la voiture garde sa place, le camion aussi
fn resize(mut ground: ResMut<Ground>, mut seen: Local<Option<[f32; 3]>>) {
    let now = [SPHERE_RADIUS.get(), SPHERE_ZONE_RADIUS.get(), SPHERE_ROAD_WIDTH.get()];
    if seen.replace(now) == Some(now) {
        return;
    }
    set_frame(Some(Frame { radius: now[0], ..frame() }));
    let lay = Arc::new(TrackLayout::build(&layout().data));
    set_layout(lay.clone());
    ground.terrain = Terrain::new(lay);
}

/// Ce qui est posé par terre, avec son élan s'il en a un
type Thing<'a> = (&'a mut Transform, Option<&'a mut VehicleBody>, Option<&'a mut SkidTrail>, Option<&'a mut Debris>, Option<&'a mut Trailing>, Option<&'a mut crate::ai::Bot>, Option<&'a mut RemoteMotion>);
/// Tout, sauf ce qui n'est pas sur la planète (caméras, soleil, interface, studio)
type OnGround = (Without<Parent>, Without<Camera3d>, Without<DirectionalLight>, Without<ground::SphereGround>, Without<Node>);

/// Les voitures viennent de rouler : la planète tourne sous celle qu'on suit
/// d'autant, et tout ce qui est posé par terre suit la planète
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn reframe(
    views: Res<Views>,
    (me, trucks): (Query<Entity, With<LocalCar>>, Query<Entity, With<Truck>>),
    mut things: Query<Thing, OnGround>,
    mut cams: Query<&mut Transform, (With<Camera3d>, With<PlayerView>)>,
    mut volutes: Query<&mut Volute>,
    mut clouds: Query<&mut BoomCloud>,
    (mut crates, mut rockets): (Query<&mut TowCrate>, Query<&mut RocketVisual>),
    (mut booms, mut vanished, mut flails, mut game, mut mud): (ResMut<RecentBooms>, ResMut<VanishedRockets>, ResMut<crate::items::flail::Flails>, ResMut<TeamGame>, ResMut<crate::fx::mud_lab::MudLab>),
    (mut net, mut ground, mut smoke): (ResMut<Net>, ResMut<Ground>, ResMut<crate::fx::smoke_field::SmokeField>),
    orbits: Res<CameraOrbits>,
) {
    // la voiture suivie ; éliminé, celle qu'on regarde, ou le camion
    let seen = match views.0[0] {
        Watch::Car(e, _) => Some(e),
        Watch::Truck => trucks.get_single().ok(),
        Watch::Nothing => None,
    };
    let old = frame();
    let place = |e: Entity| things.get(e).ok().map(|t| (t.0.translation, t.1.map(|b| b.yaw))).filter(|(p, _)| p.y > -100.0);
    let Some((spot, yaw)) = seen.and_then(place).or_else(|| me.get_single().ok().and_then(place)) else { return };
    let step = spot.xz() - old.at;
    let mut new = old;
    new.perch.slide(step, old.radius);
    new.at = spot.xz();
    let far = new.at.length() > RECENTER;
    if far {
        // (retour à l'origine : la caméra suit)
        for mut c in &mut cams {
            c.translation -= Vec3::new(new.at.x, 0.0, new.at.y);
        }
        new.at = Vec2::ZERO;
    }
    let jump = step.length() > 5.0;
    if jump {
        // posée ailleurs : la caméra y va d'un coup
        for mut c in &mut cams {
            c.translation = Vec3::new(new.at.x, spot.y, new.at.y) + orbits.offset(0, yaw.unwrap_or(0.0));
        }
    }
    if far || jump {
        // (la fumée est rangée dans des cases qui ne bougent pas : perdue)
        smoke.clear();
    }
    if step == Vec2::ZERO && !far {
        return;
    }
    set_frame(Some(new));
    let point = |p: Vec3| {
        let (q, yaw) = old.carry(p.xz(), &new);
        (Vec3::new(q.x, p.y, q.y), yaw)
    };
    for (mut tf, body, trail, debris, trailing, bot, motion) in &mut things {
        if tf.translation.y > SKY_HIGH {
            continue;
        }
        let yaw = display::carry(&mut tf, &old, &new);
        let turn = Quat::from_rotation_y(yaw);
        if let Some(mut b) = body {
            carry_body(&mut b, yaw);
        }
        if let Some(prev) = trail.and_then(|t| t.into_inner().prev.as_mut()) {
            *prev = prev.map(|p| point(p).0);
        }
        if let Some(mut d) = debris {
            d.vel = turn * d.vel;
        }
        if let Some(mut t) = trailing {
            t.vel = turn * t.vel;
        }
        if let Some(mut m) = motion {
            m.vel = turned(m.vel, yaw);
        }
        if let Some(mut b) = bot {
            b.brain.carry(|p| old.carry(p, &new).0);
        }
    }
    for mut v in &mut volutes {
        v.pos = point(v.pos).0;
    }
    for mut c in &mut clouds {
        c.ground = point(c.ground).0;
    }
    for mut c in &mut crates {
        c.carry(|p| point(p).0);
    }
    for mut r in &mut rockets {
        r.carry(|p| point(p).0);
    }
    mud.carry(point);
    for f in &mut flails.list {
        f.carry(point);
    }
    for (tf, ..) in &mut vanished.0 {
        display::carry(tf, &old, &new);
    }
    let ball = &mut game.bypass_change_detection().ball;
    let (p, yaw) = point(ball.pos);
    (ball.pos, ball.vel) = (p, Quat::from_rotation_y(yaw) * ball.vel);
    let net = &mut *net;
    for o in &mut net.oil {
        let yaw;
        (o.pos, yaw) = old.carry(o.pos, &new);
        o.dir = turned(o.dir, yaw);
    }
    let spots = net.mines.iter_mut().map(|m| &mut m.pos).chain(net.booms.iter_mut().map(|b| &mut b.pos));
    for p in spots.chain(booms.0.iter_mut().map(|b| &mut b.0)) {
        *p = old.carry(*p, &new).0;
    }
    for (_, p, push) in &mut net.throws {
        let yaw;
        (*p, yaw) = old.carry(*p, &new);
        *push = turned(*push, yaw);
    }
    for (_, _, _, p, vel) in &mut net.flails {
        let (q, yaw) = point(*p);
        (*p, *vel) = (q, Quat::from_rotation_y(yaw) * *vel);
    }
    for r in &mut net.rockets {
        let yaw;
        (r.pos, yaw) = old.carry(r.pos, &new);
        r.dir = turned(r.dir, yaw);
    }
    for o in &mut ground.obstacles {
        old.carry_obstacle(o, &new);
    }
}

/// Au-dessus (m) : le studio du Garage, qui n'est pas sur la planète
pub(crate) const SKY_HIGH: f32 = 300.0;

/// La voiture change de repère : cap et vitesses tournent d'autant
pub(crate) fn carry_body(b: &mut VehicleBody, yaw: f32) {
    if yaw.abs() > 1e-7 {
        let q = Quat::from_rotation_y(yaw);
        b.yaw += yaw;
        b.rot = (q * b.rot).normalize();
        b.vel = q * b.vel;
        b.ang_vel = q * b.ang_vel;
    }
}

/// Pareil, avec sa place
pub(crate) fn carry_car(tf: &mut Transform, b: &mut VehicleBody, p: Vec2, yaw: f32) {
    (tf.translation.x, tf.translation.z) = (p.x, p.y);
    tf.rotation = (Quat::from_rotation_y(yaw) * tf.rotation).normalize();
    carry_body(b, yaw);
}

/// Rotation du ciel et du soleil : fixes (chaque face de la planète a son jour
/// et sa nuit), ou tournant avec la voiture (même lumière partout)
pub(crate) fn sky_turn() -> Quat {
    if !on() || SPHERE_SKY_FOLLOWS.get() { Quat::IDENTITY } else { frame().perch.rotation().inverse() }
}

fn sky_and_sun(mut cams: Query<(Option<&mut Skybox>, &mut Projection), (With<Camera3d>, With<PlayerView>)>, mut sun: Query<&mut Transform, With<DirectionalLight>>) {
    let turn = sky_turn();
    for mut tf in &mut sun {
        tf.rotation = turn * sun_transform().rotation;
    }
    for (sky, mut lens) in &mut cams {
        if let Some(mut s) = sky {
            s.rotation = turn * Quat::from_rotation_y(SUN_AZIMUTH.get().to_radians());
        }
        if let Projection::Perspective(p) = lens.bypass_change_detection() {
            if p.far != FAR {
                p.far = FAR;
                lens.set_changed();
            }
        }
    }
}

/// On vient de quitter la planète : tout redevient plat
fn leave(mut was: Local<bool>, mut cams: Query<&mut Projection, (With<Camera3d>, With<PlayerView>)>, mut placed: Query<&mut Transform, Without<Parent>>) {
    if std::mem::replace(&mut *was, on()) && !on() {
        for mut lens in &mut cams {
            if let Projection::Perspective(p) = &mut *lens {
                p.far = PerspectiveProjection::default().far;
            }
        }
        // (places recalculées sans la courbure)
        placed.iter_mut().for_each(|mut t| t.set_changed());
    }
}

pub(crate) struct SpherePlugin;

impl Plugin for SpherePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<SphereMaterial>::default())
            .add_event::<TryPlanet>()
            .add_systems(Update, start_trial.before(apply_circuit))
            .add_systems(Update, (controls, resize).chain().in_set(GameSet::Input).after(keyboard_controls).run_if(on_planet))
            .add_systems(Update, reframe.after(drive).in_set(GameSet::Physics).run_if(on_planet))
            .add_systems(Update, (sky_and_sun, ground::refresh, ruts::show).after(GameSet::Camera).after(apply_lighting).run_if(on_planet))
            .add_systems(PreUpdate, display::flatten_everything.run_if(on_planet))
            .add_systems(PostUpdate, leave.before(TransformSystem::TransformPropagate))
            .add_systems(
                PostUpdate,
                display::curve_everything
                    .after(TransformSystem::TransformPropagate)
                    .before(bevy::render::view::VisibilitySystems::CheckVisibility)
                    .before(bevy::pbr::SimulationLightSystems::UpdateLightFrusta)
                    .before(bevy::pbr::SimulationLightSystems::AssignLightsToClusters)
                    .run_if(on_planet),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Perch {
        /// Point du monde d'un point du repère (Y : hauteur au-dessus du sol)
        fn world(&self, p: Vec3, radius: f32) -> Vec3 {
            (self.0 * (p.as_dvec3() + DVec3::Y * radius as f64)).as_vec3()
        }
    }

    /// Tout droit depuis le pôle nord : pôle sud après un demi-tour, et retour
    /// au même point, dans le même sens, après un tour complet
    #[test]
    fn un_tour_ramene_au_depart() {
        let radius = 500.0;
        let mut p = Perch::new(Vec3::Y, Vec3::X);
        let start = p;
        let steps = 5000;
        let step = Vec2::new(0.0, -PI * radius / steps as f32);
        for k in 1..=steps * 2 {
            p.slide(step, radius);
            assert!(p.up().z.abs() < 1e-5, "sort du grand cercle");
            if k == steps {
                assert!(p.up().distance(Vec3::NEG_Y) < 1e-4);
            }
            if k == steps / 2 {
                assert!(p.up().distance(Vec3::X) < 1e-4, "côté de la route rouge");
            }
        }
        assert!(p.world(Vec3::ZERO, radius).distance(start.world(Vec3::ZERO, radius)) < 0.05);
        assert!(p.rotation().angle_between(start.rotation()) < 1e-3);
    }

    /// Rien de spécial aux pôles : un petit carré y fait la même taille
    /// qu'ailleurs, et l'on y revient au même endroit
    #[test]
    fn pas_de_deformation_aux_poles() {
        let radius = 500.0;
        for up in [Vec3::Y, Vec3::NEG_Y, Vec3::X, Vec3::new(0.3, 0.7, -0.5)] {
            let mut p = Perch::new(up, Vec3::new(0.2, 0.1, 0.9));
            let start = p.world(Vec3::ZERO, radius);
            for side in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
                let from = p.world(Vec3::ZERO, radius);
                p.slide(side * 10.0, radius);
                assert!((from.distance(p.world(Vec3::ZERO, radius)) - 10.0).abs() < 0.01);
            }
            assert!(p.world(Vec3::ZERO, radius).distance(start) < 0.02);
        }
    }

    #[test]
    fn zones_et_routes_a_leur_place() {
        let at = |d: Vec3| place_at(d.normalize(), 500.0, 100.0, 10.0);
        assert_eq!(at(Vec3::Y), Place::NorthPole);
        assert_eq!(at(Vec3::NEG_Y), Place::SouthPole);
        assert_eq!(at(Vec3::X), Place::RedRoad);
        assert_eq!(at(Vec3::NEG_X), Place::GreenRoad);
        assert_eq!(at(Vec3::new(1.0, 1.0, 0.01)), Place::RedRoad);
        assert_eq!(at(Vec3::new(-1.0, -1.0, -0.01)), Place::GreenRoad);
        assert_eq!(at(Vec3::Z), Place::Dust);
        assert_eq!(at(Vec3::new(1.0, 0.0, 0.03)), Place::Dust);
        // toute la boucle est verte d'un côté, rouge de l'autre
        assert_eq!(at(Vec3::NEG_X).zone(), at(Vec3::Y).zone());
        assert_eq!(at(Vec3::X).zone(), at(Vec3::NEG_Y).zone());
    }
}
