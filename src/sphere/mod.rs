//! Ébauche : un circuit en forme de sphère (500 m de diamètre), sur le dehors
//! de laquelle on roule. À part du reste : ni circuit enregistré, ni partie.
//! On y entre par « Éditeur > Sphère (ébauche) ».
//!
//! **Le jeu tourne tel quel, à plat** : la conduite, le camion et ses
//! événements, les traces, les dégâts sont ceux des courses, sans une ligne de
//! physique changée. Le tracé est un sol sans fin ni mur (`TrackLayout::open`),
//! et la planète roule sous la voiture : `Frame` (`frame.rs`) dit quel endroit
//! de la sphère est sous elle. Après chaque pas de conduite, `reframe` y
//! reporte tout ce qui est posé par terre ; et juste avant de dessiner,
//! `display.rs` penche chaque chose comme le sol sous elle.
//!
//! Pas encore là : PNJ, objets, ornières, réseau, mini-carte, éditeur.

pub(crate) mod display;
pub(crate) mod frame;
pub(crate) mod ground;

use crate::camera::CameraOrbits;
use crate::*;
use bevy::core_pipeline::Skybox;
use bevy::math::{DQuat, DVec3};
use bevy_egui::{egui, EguiContexts};
pub(crate) use frame::*;
use ground::SphereMaterial;
use std::sync::Arc;

/// Le ciel de la lune, sans son sol peint : sur une petite planète, on voit
/// sous l'horizon (dessiné par `outils/ciels_simples.rs`, « lune_espace »)
const SKY: &str = "skies/lune_espace.png";
/// Distance d'affichage (m) : la planète entière, vue de loin
const FAR: f32 = 4000.0;
/// Avance (m) du camion sur le pôle nord, au départ
const TRUCK_START: f32 = 60.0;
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
    fn label(self) -> &'static str {
        match self {
            Place::NorthPole => "Pôle nord",
            Place::SouthPole => "Pôle sud",
            Place::RedRoad => "Route rouge",
            Place::GreenRoad => "Route verte",
            Place::Dust => "Hors piste",
        }
    }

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

// ───────────────────────────── L'essai en cours ─────────────────────────────

/// Tout ce qui appartient à la sphère (retiré en sortant)
#[derive(Component)]
pub(crate) struct SphereEntity;

#[derive(Resource)]
pub(crate) struct SphereRun {
    sky: Handle<Image>,
    /// Le tracé, le mode et le choix de voiture d'avant, rendus en sortant
    before: (Arc<TrackLayout>, Arc<ModeDef>, Option<u8>),
}

/// Un sol plat sans fin ni mur ; le camion y suit les deux routes
fn open_layout(radius: f32) -> Arc<TrackLayout> {
    let mut c = CircuitData::from_preset(ShapePreset::Ring, 1.0, 1.0);
    c.name = "Sphère (ébauche)".into();
    c.zones = vec![ZoneData { kind: ZoneKind::Neutral, soil: Soil::Concrete, start: 0.0, end: 1.0 }];
    c.sky = Some("lune".into());
    let mut lay = TrackLayout::build(&c);
    (lay.open, lay.truck_r, lay.truck_u) = (true, radius, TRUCK_START / radius);
    Arc::new(lay)
}

/// Le mode de l'essai : événements du camion, vies infinies, pas d'objets
fn mode() -> ModeDef {
    let mut m = (*active_mode()).clone();
    m.rules.win = WinRule::LastStanding;
    (m.rules.lives, m.rules.rounds, m.rules.by_team, m.rules.truck_events) = (0, 1, false, true);
    m.rules.items = ItemRules { booster: false, oil: false, rocket: false, mine: false, shield: false, smoke: false, flail: false };
    m.tuning = ModeTuning::default();
    m
}

type MyCar<'a> = (&'a mut DrivenCar, &'a mut CarModel, &'a mut CarDamage, &'a mut PlayerProfile);

#[allow(clippy::too_many_arguments)]
fn enter(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    (mut grounds, mut images): (ResMut<Assets<SphereMaterial>>, ResMut<Assets<Image>>),
    (models, server, graphics): (Res<CarModels>, Res<AssetServer>, Res<Graphics>),
    (mut choice, mut net, mut setup, mut ground): (ResMut<CarChoice>, ResMut<Net>, ResMut<MatchSetup>, ResMut<Ground>),
    mut me: Query<(Entity, MyCar, &CarLook), With<LocalCar>>,
) {
    // (réglages de la config choisie, et menu F1 comme dans un essai de circuit)
    set_testing(true);
    on_match_start();
    let run = SphereRun { sky: server.load(SKY), before: (layout(), active_mode(), choice.0) };
    let radius = SPHERE_RADIUS.get();
    set_frame(Some(Frame { perch: Perch::new(Vec3::Y, Vec3::X), at: Vec2::ZERO, radius }));
    let lay = open_layout(radius);
    set_layout(lay.clone());
    set_active_mode(mode());
    ground.terrain = Terrain::new(lay.clone());
    ground.obstacles.truncate(1);
    if let Some(truck) = ground.obstacles.first_mut() {
        *truck = build_truck_obstacle(lay.truck_u, 0.0, 0.0, [RAMP_REST_ANGLE.get(); 2]);
    }
    // seul sur la planète
    (net.enabled, net.role, net.my_index) = (false, Role::Host, Some(0));
    // la dernière voiture choisie (sinon la première des voitures en voxels)
    let wanted = choice.0.unwrap_or(1).min(car_count().saturating_sub(1));
    choice.0 = Some(wanted);
    if let Ok((e, (mut car, mut model, mut damage, mut profile), look)) = me.get_single_mut() {
        prepare_local_car(&mut commands, e, (&mut car, &mut model, &mut damage, &mut profile), &models, &mut meshes, &mut materials, wanted, *look, 0);
    }
    // (tout remis à neuf : camion au départ, plus de débris, de traces ni de PNJ)
    setup.end_match();
    ground::spawn(&mut commands, &mut meshes, &mut grounds, &mut images, &graphics);
    commands.insert_resource(run);
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn leave(
    mut commands: Commands,
    run: Option<Res<SphereRun>>,
    ours: Query<Entity, Or<(With<SphereEntity>, With<TruckEventThing>)>>,
    mut cams: Query<(Entity, &mut Projection), (With<Camera3d>, With<PlayerView>)>,
    (mut choice, mut setup, mut ground, mut event, mut heal): (ResMut<CarChoice>, ResMut<MatchSetup>, ResMut<Ground>, ResMut<TruckEvent>, ResMut<HealSlot>),
    mut me: Query<(&mut DrivenCar, &mut Transform, &mut VehicleBody, &mut CarAudioState, &mut Health), With<LocalCar>>,
    mut placed: Query<&mut Transform, (Without<Parent>, Without<LocalCar>)>,
) {
    for e in &ours {
        commands.entity(e).despawn_recursive();
    }
    set_frame(None);
    if let Some(run) = run {
        set_layout(run.before.0.clone());
        set_active_mode((*run.before.1).clone());
        choice.0 = run.before.2;
    }
    commands.remove_resource::<SphereRun>();
    set_testing(false);
    *event = TruckEvent::default();
    heal.1 = 1.0;
    ground.obstacles.truncate(1);
    // (traces, débris, fumées et flaques retirés, camion remis à sa place)
    setup.end_match();
    for (e, mut lens) in &mut cams {
        commands.entity(e).remove::<Skybox>();
        if let Projection::Perspective(p) = &mut *lens {
            p.far = PerspectiveProjection::default().far;
        }
    }
    for (mut car, mut tf, mut body, mut snd, mut health) in &mut me {
        car.placed_as = None;
        let (pos, yaw) = start_slot(0);
        body.place(&mut tf, pos, yaw);
        *snd = CarAudioState::default();
        *health = Health::default();
    }
    // (places recalculées sans la courbure)
    placed.iter_mut().for_each(|mut t| t.set_changed());
}

// ───────────────────────────── À chaque image ─────────────────────────────

/// Pose la voiture à l'arrêt à un des endroits de l'essai (voir `Frame::spot`)
pub(crate) fn go_to(n: usize, ground: &Ground, tf: &mut Transform, body: &mut VehicleBody, trail: &mut SkidTrail) {
    let (p, yaw) = frame().spot(n, ground);
    body.place(tf, Vec3::new(p.x, 0.0, p.y), yaw);
    trail.prev = None;
}

/// Touches de l'essai (la conduite passe par les commandes du jeu)
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn controls(
    keys: Res<ButtonInput<KeyCode>>,
    actions: Res<Actions>,
    menu: Res<crate::ui::debug_menu::DebugMenu>,
    ground: Res<Ground>,
    mut setup: ResMut<MatchSetup>,
    mut next: ResMut<NextState<AppState>>,
    mut me: Query<(&mut Transform, &mut VehicleBody, &mut SkidTrail, &Health, &mut VehicleControls), With<LocalCar>>,
) {
    if keys.just_pressed(KeyCode::Escape) || actions.pad_menu {
        next.set(AppState::EditorMenu);
    }
    let Ok((mut tf, mut body, mut trail, health, mut c)) = me.get_single_mut() else { return };
    if menu.typing {
        *c = VehicleControls::default();
    }
    let mut to = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5].iter().position(|k| keys.just_pressed(*k)).map(|n| n + 1).filter(|_| !menu.typing);
    // (« Relancer » du menu F1 : ici, tout à neuf au pôle nord, sans partie)
    if setup.in_match {
        setup.end_match();
        to = Some(1);
    }
    if let Some(n) = to.filter(|_| !health.dead) {
        go_to(n, &ground, &mut tf, &mut body, &mut trail);
    }
}

/// Rayon changé (F1) : la voiture garde sa place, le camion aussi
fn resize(mut ground: ResMut<Ground>) {
    let radius = SPHERE_RADIUS.get();
    if frame().radius != radius {
        set_frame(Some(Frame { radius, ..frame() }));
        let lay = open_layout(radius);
        set_layout(lay.clone());
        ground.terrain = Terrain::new(lay);
    }
}

/// La voiture vient de rouler : la planète tourne sous elle d'autant, et tout
/// ce qui est posé par terre suit la planète
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn reframe(
    mut me: Query<(&mut Transform, &VehicleBody, &mut SkidTrail), With<LocalCar>>,
    mut things: Query<&mut Transform, (Without<Parent>, Without<LocalCar>, Without<Camera3d>, Without<DirectionalLight>, Without<ground::SphereGround>, Without<Node>)>,
    mut cams: Query<&mut Transform, (With<Camera3d>, With<PlayerView>, Without<LocalCar>)>,
    mut volutes: Query<&mut Volute>,
    mut crates: Query<&mut TowCrate>,
    (mut net, mut ground, mut smoke): (ResMut<Net>, ResMut<Ground>, ResMut<crate::fx::smoke_field::SmokeField>),
    orbits: Res<CameraOrbits>,
) {
    let Ok((mut tf, body, mut trail)) = me.get_single_mut() else { return };
    let old = frame();
    let step = tf.translation.xz() - old.at;
    let mut new = old;
    new.perch.slide(step, old.radius);
    new.at = tf.translation.xz();
    let far = new.at.length() > RECENTER;
    if far {
        // (retour à l'origine : la caméra suit, la fumée est perdue)
        for mut c in &mut cams {
            c.translation -= Vec3::new(new.at.x, 0.0, new.at.y);
        }
        new.at = Vec2::ZERO;
        (tf.translation.x, tf.translation.z) = (0.0, 0.0);
        trail.prev = None;
        smoke.clear();
    }
    if step.length() > 5.0 {
        // posée ailleurs : la caméra y va d'un coup
        for mut c in &mut cams {
            c.translation = tf.translation + orbits.offset(0, body.yaw);
        }
    }
    if step == Vec2::ZERO && !far {
        return;
    }
    set_frame(Some(new));
    for mut t in &mut things {
        display::carry(&mut t, &old, &new);
    }
    let point = |p: Vec3| {
        let q = old.carry(p.xz(), &new).0;
        Vec3::new(q.x, p.y, q.y)
    };
    for mut v in &mut volutes {
        v.pos = point(v.pos);
    }
    for mut c in &mut crates {
        c.carry(point);
    }
    for o in &mut net.oil {
        o.pos = old.carry(o.pos, &new).0;
    }
    for o in &mut ground.obstacles {
        let yaw;
        (o.anchor, yaw) = old.carry(o.anchor, &new);
        o.yaw += yaw;
        o.pivot = old.carry(o.pivot, &new).0;
    }
}

/// Ciel et soleil : fixes (chaque face de la planète a son jour et sa nuit),
/// ou tournant avec la voiture (même lumière partout)
fn sky_and_sun(
    mut commands: Commands,
    run: Res<SphereRun>,
    mut images: ResMut<Assets<Image>>,
    mut cams: Query<(Entity, Option<&Skybox>, &mut Projection), (With<Camera3d>, With<PlayerView>)>,
    mut sun: Query<&mut Transform, With<DirectionalLight>>,
) {
    let turn = if SPHERE_SKY_FOLLOWS.get() { Quat::IDENTITY } else { frame().perch.rotation().inverse() };
    for mut tf in &mut sun {
        tf.rotation = turn * sun_transform().rotation;
    }
    let ready = sky_cube(&mut images, &run.sky);
    let brightness = SKY_BRIGHTNESS.get() * 1000.0;
    let rotation = turn * Quat::from_rotation_y(SUN_AZIMUTH.get().to_radians());
    for (e, now, mut lens) in &mut cams {
        if let Projection::Perspective(p) = &mut *lens {
            p.far = FAR;
        }
        if ready && now.is_none_or(|s| s.image != run.sky || s.brightness != brightness || s.rotation != rotation) {
            commands.entity(e).insert(Skybox { image: run.sky.clone(), brightness, rotation });
        }
    }
}

/// Où l'on est, à quelle vitesse, dans quel état, et les touches de l'essai
fn hud(mut contexts: EguiContexts, ground: Res<Ground>, event: Res<TruckEvent>, me: Query<(&VehicleBody, &Health), With<LocalCar>>) {
    let (Some(ctx), Ok((body, health))) = (contexts.try_ctx_mut(), me.get_single()) else { return };
    let f = frame();
    let (d, radius) = (f.perch.up(), f.radius);
    let north = from_north(d, radius);
    let text = |s: String, size: f32| egui::RichText::new(s).size(size).color(egui::Color32::WHITE);
    let back = egui::Frame::NONE.fill(egui::Color32::from_black_alpha(150)).corner_radius(8.0).inner_margin(12.0);
    egui::Area::new("sphere_infos".into()).anchor(egui::Align2::LEFT_BOTTOM, [16.0, -16.0]).interactable(false).show(ctx, |ui| {
        back.show(ui, |ui| {
            ui.label(text(format!("{:.0} km/h", body.vel.length() * 3.6), 30.0).strong());
            let state = match health {
                h if h.dead => " : hors service".into(),
                h if h.healing && h.hp < MAX_HP.get() => " : réparation".into(),
                _ => String::new(),
            };
            ui.label(text(format!("{} PV sur {}{state}", health.hp.max(0), MAX_HP.get()), 20.0).strong());
            let place = here(d);
            let zone = match place.zone() {
                ZoneKind::Pickup => "zone verte",
                ZoneKind::Use => "zone rouge",
                ZoneKind::Neutral => "zone neutre",
            };
            ui.label(text(format!("{} : {zone}", place.label()), 20.0));
            ui.label(text(format!("Pôle nord à {north:.0} m, pôle sud à {:.0} m", PI * radius - north), 15.0));
            if let Some(t) = ground.obstacles.first() {
                let p = t.anchor + t.forward() * display::MIDDLE;
                ui.label(text(format!("Camion à {:.0} m : {}", f.distance(f.at, p), f.place(p).label().to_lowercase()), 15.0));
            }
            if let Some(kind) = event.active {
                ui.label(text(format!("Événement : {} ({:.0} s)", kind.label(), event.time_left.max(0.0)), 15.0));
            }
            ui.label(text("1 pôle nord   2 pôle sud   3 route rouge   4 route verte   5 camion".into(), 13.0));
            ui.label(text("Pavé numérique 1 à 6 : événement du camion".into(), 13.0));
            ui.label(text("Retournée : touche de remise sur roues   F1 réglages   Échap quitter".into(), 13.0));
        });
    });
}

pub(crate) struct SpherePlugin;

impl Plugin for SpherePlugin {
    fn build(&self, app: &mut App) {
        let on = in_state(AppState::Sphere).and(resource_exists::<SphereRun>);
        app.add_plugins(MaterialPlugin::<SphereMaterial>::default())
            .add_systems(OnEnter(AppState::Sphere), enter)
            .add_systems(OnExit(AppState::Sphere), leave)
            .add_systems(Update, (controls, resize).chain().in_set(GameSet::Input).after(keyboard_controls).run_if(on.clone()))
            .add_systems(Update, reframe.after(drive).in_set(GameSet::Physics).run_if(on.clone()))
            .add_systems(Update, (sky_and_sun, ground::refresh).after(GameSet::Camera).after(apply_lighting).run_if(on.clone()))
            .add_systems(Update, hud.after(GameSet::Physics).run_if(on.clone()).run_if(resource_exists::<bevy_egui::EguiUserTextures>))
            .add_systems(
                PostUpdate,
                display::curve_everything
                    .after(TransformSystem::TransformPropagate)
                    .before(bevy::render::view::VisibilitySystems::CheckVisibility)
                    .before(bevy::pbr::SimulationLightSystems::UpdateLightFrusta)
                    .before(bevy::pbr::SimulationLightSystems::AssignLightsToClusters)
                    .run_if(on),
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
