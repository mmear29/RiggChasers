//! Remise à zéro complète du monde à chaque nouvelle partie (et au retour
//! aux menus) : plus de débris, de traces, de boue creusée ni d'objets
//! posés ; camion et voitures reprennent leur place de départ.

use crate::*;

type Junk1 = Or<(
    With<Debris>,
    With<ShortLived>,
    With<LooseVoxel>,
    With<Trailing>,
    With<SkidMark>,
    With<MudBlob>,
    With<Explosion>,
    With<Smoke>,
)>;
type Junk2 = Or<(
    With<Spark>,
    With<OilVisual>,
    With<RocketVisual>,
    With<crate::camera::SpeedStreak>,
    With<RegenVoxel>,
    With<RegenFlash>,
    With<Volute>,
    With<BoomGlow>,
    With<BoomCloud>,
)>;

/// Détecte le changement de partie (`MatchSetup::epoch`) et nettoie tout.
/// Tourne juste après `manage_bots` (qui retire déjà les PNJ et ce qu'ils
/// avaient semé).
#[allow(clippy::too_many_arguments)]
pub(crate) fn reset_world_on_new_match(
    mut commands: Commands,
    setup: Res<MatchSetup>,
    mut last: Local<Option<u32>>,
    mut ground: ResMut<Ground>,
    mut net: ResMut<Net>,
    mut booms: ResMut<RecentBooms>,
    mut vanished: ResMut<VanishedRockets>,
    (mut smoke, mut mud, mut muddies): (ResMut<crate::fx::smoke_field::SmokeField>, ResMut<crate::fx::mud_lab::MudLab>, Query<(Entity, &mut crate::fx::mud_lab::Muddy)>),
    junk1: Query<Entity, (Junk1, Without<Parent>)>,
    junk2: Query<Entity, (Junk2, Without<Parent>)>,
    mut trucks: Query<(&mut Transform, &mut Truck, &mut SpinSpeed), Without<DrivenCar>>,
    mut ramps: Query<&mut TruckRamp>,
    mut cars: Query<(&mut DrivenCar, &mut CarDamage, &mut Health, &mut VehicleBody), With<LocalCar>>,
) {
    let epoch = setup.epoch;
    let first = last.is_none();
    if *last == Some(epoch) {
        return;
    }
    *last = Some(epoch);
    if first {
        return; // lancement du jeu : tout est déjà neuf
    }

    // débris, voxels, traces de pneus, boue projetée, fumées, objets...
    for e in junk1.iter().chain(junk2.iter()) {
        commands.entity(e).despawn_recursive();
    }
    net.oil.clear();
    net.rockets.clear();
    net.mines.clear();
    booms.0.clear();
    vanished.0.clear();
    smoke.clear();
    mud.wipe(&mut commands, &mut muddies);

    // sol : relief et couleur d'origine (plus d'ornières, de cratères, de sillons)
    let t = &mut ground.terrain;
    t.heights.clone_from(&t.original);
    t.wear.iter_mut().for_each(|w| *w = 0.0);
    t.dirty.iter_mut().for_each(|d| *d = u64::MAX);
    t.ruts.clear();
    t.side.clear();

    // le camion repart de sa place de départ
    for (mut tf, mut truck, mut spin) in &mut trucks {
        let start_u = layout().truck_u;
        let base = layout().truck_height(start_u);
        let (anchor, yaw, _, _) = truck_pose(start_u);
        *tf = Transform::from_translation(Vec3::new(anchor.x, base, anchor.y)).with_rotation(Quat::from_rotation_y(yaw));
        if in_sandbox() {
            tf.translation += Vec3::new(9000.0, -400.0, 9000.0);
        }
        truck.angle = start_u;
        truck.ramp_angles = [RAMP_REST_ANGLE.get(); 2];
        truck.base_y = base;
        truck.slope = 0.0;
        // (mode Chariot : il attend qu'on monte dessus)
        let speed = if active_mode().rules.win == WinRule::Convoy { 0.0 } else { TRUCK_SPEED.get() };
        truck.speed = speed;
        truck.oil_time = 0.0;
        truck.glue_time = 0.0;
        truck.wobble_phase = 0.0;
        truck.jump = None;
        spin.0 = speed;
    }
    for mut ramp in &mut ramps {
        ramp.angle = RAMP_REST_ANGLE.get();
        ramp.ang_vel = 0.0;
    }

    // la voiture du joueur : à neuf, et replacée sur la grille de départ
    // (les PNJ, eux, sont recréés à neuf par `manage_bots`)
    for (mut car, mut dmg, mut health, mut body) in &mut cars {
        car.placed_as = None;
        car.out = false;
        dmg.mask = 0;
        dmg.reset = true;
        *health = Health::default();
        body.vel = Vec3::ZERO;
        body.ang_vel = Vec3::ZERO;
    }
}
