//! La célébration du vainqueur, vue par tous les joueurs à la fin de la partie :
//! l'annonce « WINNER » et son pseudo, puis sa voiture danse sur un podium,
//! sous les confettis ; ensuite seulement vient l'écran de fin. En équipes,
//! toutes les voitures de l'équipe gagnante défilent entre deux rangs de
//! perdants (victory/parade.rs), puis jouent leur emote sur le tapis.
//!
//! Chaque gagnant porte la couronne, à la place de son chapeau. Un joueur
//! danse, ou joue l'emote de victoire choisie au Garage (vehicle/emotes.rs) ;
//! en réseau, elle vient du salon (`LobbyPlayer::cheer`).
//!
//! `game_flow` (game.rs) désigne le vainqueur ; en réseau, c'est l'hôte, et les
//! autres l'apprennent par `TAG_NEWS`. Tout le reste est calculé chez chacun.
//! Les voitures montrées sont des copies neuves, sans physique ni collision :
//! les vraies sont cachées, et la course s'arrête (`celebrating`), donc rien ne
//! peut les traverser. On fête à l'endroit dégagé le plus proche.

mod parade;

use crate::content::voxels::{voxels_mesh, VoxelShape};
use crate::teams::DRAW;
use crate::*;
use bevy::pbr::NotShadowCaster;
use parade::{line_up, march, pick_route, salute, Guard, Rank, Route, PARADE_BEATS};

/// Rayon du podium (m) : la plus longue voiture y tient, même en tournant
const PODIUM: f32 = 3.15;
/// Hauteur de son dessus au-dessus du point le plus haut du sol dessous
const PODIUM_STEP: f32 = 0.3;

#[derive(Resource, Default)]
pub(crate) struct Victory {
    /// Numéro et nom de la voiture qui a gagné (en équipes : de l'équipe)
    pub(crate) winner: Option<(u8, String)>,
    /// En équipes : les voitures des gagnants, et leurs pseudos
    pub(crate) crew: Option<(Vec<u8>, String)>,
    /// Voitures cachées pendant la fête, car on en montre une copie : les
    /// gagnants, et en équipes les perdants aussi
    hidden: Vec<u8>,
    epoch: Option<u32>,
    /// Temps depuis le début de l'annonce (s), à la vraie heure
    age: f32,
    stage: Option<Stage>,
    /// Passée par le joueur, ou rien à montrer
    skipped: bool,
    /// En équipes : temps ajouté après le défilé pour les emotes (s ; 0 : tous
    /// les gagnants ont la danse, que le défilé remplace)
    encore: f32,
}

/// Où l'on fête, d'où on le regarde, et les voitures montrées
struct Stage {
    scene: Scene,
    cars: Vec<(Entity, CarDef, Part)>,
}

/// Ce que fait une voiture montrée
enum Part {
    /// Sa place dans la file, et son emote de victoire
    Winner(Rank, u8),
    /// Dans la haie d'honneur
    Guard(Guard),
}

enum Scene {
    /// Milieu du dessus du podium, et direction de la caméra au début (rad)
    Podium { top: Vec3, angle: f32 },
    Parade(Route),
}

impl Victory {
    /// L'annonce ou la danse est en cours : ni menu, ni HUD
    pub(crate) fn running(&self) -> bool {
        self.winner.is_some() && !self.skipped && self.age < VICTORY_TITLE.get() + self.long() + self.encore
    }

    /// Durée de la danse, ou du défilé (s)
    fn long(&self) -> f32 {
        if self.crew.is_some() { VICTORY_PARADE.get() } else { VICTORY_DANCE.get() }
    }

    /// Part de la danse ou du défilé déjà passée (sous 0 : pendant l'annonce)
    fn share(&self) -> f32 {
        (self.age - VICTORY_TITLE.get()) / self.long().max(0.5)
    }

    /// En équipes : où en sont les emotes, après le défilé (temps, 0 à `BEATS`)
    fn encore_beat(&self) -> f32 {
        if self.encore > 0.0 { (self.age - VICTORY_TITLE.get() - self.long() - 0.3) / (self.encore - 0.3).max(0.5) * BEATS } else { 0.0 }
    }

    /// Le podium est en place (la danse finie, il reste derrière le menu)
    pub(crate) fn staged(&self) -> bool {
        self.stage.is_some()
    }

    /// Vainqueur de cette partie-là (en réseau : ce que l'hôte annonce)
    pub(crate) fn winner_of(&self, epoch: u32) -> Option<u8> {
        self.winner.as_ref().filter(|_| self.epoch == Some(epoch) && self.crew.is_none()).map(|w| w.0)
    }

    /// Pour l'annonce (ui/team_hud.rs) : temps depuis son début
    pub(crate) fn age(&self) -> f32 {
        self.age
    }

    /// Fin de partie : `slot` a gagné (rien si l'on ne veut pas de danse)
    pub(crate) fn celebrate(&mut self, epoch: u32, slot: u8, name: String) {
        if self.winner.is_none() && slot != DRAW {
            *self = Victory { winner: Some((slot, name)), epoch: Some(epoch), skipped: VICTORY_DANCE.get() <= 0.0, ..default() };
        }
    }

    /// Fin d'une partie en équipes : toute l'équipe `team` défile
    pub(crate) fn celebrate_team(&mut self, epoch: u32, team: u8, game: &TeamGame, board: &Scoreboard) {
        if self.winner.is_none() && team != DRAW {
            let crew: Vec<u8> = game.teams.iter().filter(|(_, t)| **t == team).map(|(slot, _)| *slot).collect();
            let names: Vec<String> = crew.iter().map(|s| board.name(*s)).collect();
            let winner = Some((team, format!("Équipe {}", crate::teams::TEAM_NAMES[team as usize % crate::teams::TEAM_COUNT])));
            *self = Victory { winner, crew: Some((crew, names.join("  ·  "))), epoch: Some(epoch), skipped: VICTORY_PARADE.get() <= 0.0, ..default() };
        }
    }

    /// Place de la caméra et point qu'elle regarde
    pub(crate) fn shot(&self, aspect: f32) -> Option<(Vec3, Vec3)> {
        let (top, angle) = match &self.stage.as_ref()?.scene {
            Scene::Podium { top, angle } => (*top, *angle),
            Scene::Parade(route) => {
                let (eye, seen) = route.shot(self.share());
                return Some((seen + (eye - seen) * (1.45 / aspect).clamp(1.0, 1.7), seen));
            }
        };
        let seen = top + Vec3::Y * 1.25;
        let turn = swing(self.age);
        // (image étroite : plus loin, pour voir toute la voiture)
        let back = VICTORY_CAM.get() * (1.45 / aspect).clamp(1.0, 2.2);
        Some((eye(top, angle + turn, back), seen))
    }
}

/// Condition de système : la course est arrêtée pour le vainqueur
pub(crate) fn celebrating(victory: Res<Victory>, setup: Res<MatchSetup>) -> bool {
    victory.winner.is_some() && victory.epoch == Some(setup.epoch) && !(victory.skipped && victory.stage.is_none())
}

/// Emote de victoire de cette voiture. Un PNJ danse.
fn cheer_of(slot: u8, here: bool, garage: &Garage, lobby: &Lobby) -> u8 {
    #[cfg(feature = "banc")]
    if let Some(n) = std::env::var("BANC_FETES").ok().and_then(|v| v.split(',').nth(slot as usize)?.trim().parse().ok()) {
        return n;
    }
    if here {
        return garage.cheer();
    }
    let known = lobby.active().then(|| lobby.info.players.iter().find(|p| p.index == slot)).flatten();
    known.map_or(DANCE, |p| p.cheer.clamp(DANCE, EMOTES.len() as u8))
}

/// La caméra va et vient lentement autour du podium (rad)
const SWING: f32 = 0.9;
fn swing(age: f32) -> f32 {
    SWING * (0.5 - 0.5 * (age * PI / 8.0).cos())
}

fn eye(top: Vec3, angle: f32, back: f32) -> Vec3 {
    top + Vec3::new(angle.sin() * back, back * 0.34, angle.cos() * back)
}

/// Une voiture montrée, qui danse ou défile
#[derive(Component)]
pub(crate) struct Dancer;
/// Ce qui n'existe que pour la danse
#[derive(Component)]
pub(crate) struct VictoryProp;
/// Podium ou morceau de tapis, qui sort de terre jusqu'à cette place
#[derive(Component)]
pub(crate) struct Podium(Vec3);

#[derive(Component)]
pub(crate) struct Confetto {
    at: Vec3,
    vel: Vec3,
    /// Départ (s après le début de la danse), et graine de son vol
    start: f32,
    seed: f32,
}

type RealCar<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static Transform,
        &'static CarModel,
        &'static CarLook,
        Option<&'static DrivenCar>,
        Option<&'static RemoteCar>,
        Has<LocalCar>,
    ),
    (Or<(With<DrivenCar>, With<RemoteCar>)>, Without<Dancer>),
>;

/// Fait avancer la célébration : la monte, la laisse passer, la démonte quand
/// on quitte l'écran de fin
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn run_victory(
    mut commands: Commands,
    (time, screen, ret, setup): (Res<Time<Real>>, Res<State<AppState>>, Res<SettingsReturn>, Res<MatchSetup>),
    mut victory: ResMut<Victory>,
    (keys, mouse, pads, touches): (Res<ButtonInput<KeyCode>>, Res<ButtonInput<MouseButton>>, Query<&Gamepad>, Res<Touches>),
    (ground, models): (Res<Ground>, Res<CarModels>),
    (mut meshes, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    (cars, seats): (RealCar, Query<&Seat>),
    (garage, lobby): (Res<Garage>, Res<Lobby>),
    cams: Query<(&PlayerView, &Transform), With<Camera3d>>,
    props: Query<Entity, With<VictoryProp>>,
    (sounds, settings, graphics): (Res<TruckSounds>, Res<Settings>, Res<Graphics>),
    mut kept: Local<Option<PartyKit>>,
) {
    let on = in_match(screen.get(), &ret) || (*screen.get() == AppState::Settings && ret.0 == AppState::GameOver);
    if victory.winner.is_some() && (victory.epoch != Some(setup.epoch) || !on) {
        *victory = Victory::default();
    }
    if victory.winner.is_none() {
        for e in &props {
            commands.entity(e).despawn_recursive();
        }
        return;
    }
    if *screen.get() != AppState::GameOver {
        return; // (paramètres ouverts : elle attend)
    }
    let dt = time.delta_secs().min(0.25);
    if victory.stage.is_none() {
        if victory.skipped {
            return;
        }
        let crew = match (&victory.crew, &victory.winner) {
            (Some((crew, _)), _) => crew.clone(),
            (_, winner) => winner.iter().map(|w| w.0).collect(),
        };
        let key = |c: &(Entity, &Transform, &CarModel, &CarLook, Option<&DrivenCar>, Option<&RemoteCar>, bool)| c.4.map(|d| d.slot).or(c.5.map(|r| r.index));
        // (dans l'ordre des numéros ; qui vient de quitter la partie manque)
        let winners: Vec<_> = crew.iter().filter_map(|slot| Some((*slot, cars.iter().find(|c| key(c) == Some(*slot))?))).collect();
        let Some((_, winner)) = winners.first() else {
            // (plus personne à fêter : seulement l'écran de fin)
            victory.skipped = true;
            return;
        };
        // (planète : loin de la voiture suivie, le plat s'étire ; on danse
        // donc près d'elle)
        let around = cars.iter().find(|c| c.6).filter(|_| layout().open).unwrap_or(*winner).1.translation.xz();
        let kit = kept.get_or_insert_with(|| PartyKit::new(&mut meshes, &mut materials));
        let mut hidden = crew.clone();
        let count = (if graphics.low() { VICTORY_CONFETTI.get() / 3 } else { VICTORY_CONFETTI.get() }).max(0);
        let mut papers = kit.colors.clone();
        let mut confetti = Vec::new();
        let defs: Vec<CarDef> = winners.iter().map(|(_, c)| car_def(c.2 .0)).collect();
        let cheers: Vec<u8> = winners.iter().map(|(slot, c)| cheer_of(*slot, seats.contains(c.0), &garage, &lobby)).collect();
        let mut encore = 0.0;
        let mut shown: Vec<_> = Vec::new();
        let scene = if victory.crew.is_some() {
            if cheers.iter().any(|c| *c != DANCE) {
                encore = VICTORY_DANCE.get();
            }
            let (ranks, file, half) = line_up(&defs, encore > 0.0 && cheers.contains(&DONUT));
            let floor = |p: Vec2| ground.fixed_height(p.x, p.y);
            let route = pick_route(&layout(), &ground.obstacles, floor, around, (file, half));
            // les perdants, dans l'ordre de leurs numéros
            let mut losers: Vec<_> = cars.iter().filter_map(|c| Some((key(&c)?, c))).filter(|(slot, _)| !crew.contains(slot)).collect();
            losers.sort_by_key(|l| l.0);
            hidden.extend(losers.iter().map(|l| l.0));
            let theirs: Vec<CarDef> = losers.iter().map(|(_, c)| car_def(c.2 .0)).collect();
            let guards = route.guards(&layout(), &ground.obstacles, floor, &theirs);
            shown.extend(winners.iter().zip(defs).zip(ranks).zip(&cheers).map(|(((w, def), rank), cheer)| (*w, def, Part::Winner(rank, *cheer))));
            shown.extend(losers.into_iter().zip(theirs).zip(guards).filter_map(|((l, def), g)| Some((l, def, Part::Guard(g?)))));
            let color = team_color(victory.winner.as_ref().map_or(0, |w| w.0));
            for (at, mesh) in route.cloth(color) {
                commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(kit.paint.clone()), Transform::from_translation(at - Vec3::Y * 3.0), Podium(at), VictoryProp));
            }
            // (confettis : la couleur de l'équipe, doré et blanc)
            let team = materials.add(StandardMaterial { base_color: color, unlit: true, cull_mode: None, ..default() });
            papers = vec![team.clone(), kit.colors[0].clone(), team, kit.colors[5].clone()];
            confetti.extend((0..count).map(|n| Confetto::along(n, &route)));
            Scene::Parade(route)
        } else {
            // (une voiture détruite attend sous le sol)
            let others: Vec<Vec2> = cars.iter().filter(|c| c.0 != winner.0 && c.1.translation.y > -100.0).map(|c| c.1.translation.xz()).collect();
            let top = pick_place(&ground, around, &others);
            let from = cams.iter().find(|c| c.0 .0 == 0).map_or(top + Vec3::Z, |c| c.1.translation);
            let angle = pick_angle(&ground, top, &others, (from.x - top.x).atan2(from.z - top.z));
            commands.spawn((Mesh3d(kit.podium.clone()), MeshMaterial3d(kit.paint.clone()), Transform::from_translation(top - Vec3::Y * 3.0), Podium(top), VictoryProp));
            confetti.extend((0..count).map(|n| Confetto::new(n, count, top, angle)));
            shown.extend(winners.iter().zip(defs).zip(&cheers).map(|((w, def), cheer)| (*w, def, Part::Winner(Rank::default(), *cheer))));
            Scene::Podium { top, angle }
        };
        let mut dancers = Vec::new();
        for ((slot, c), def, part) in shown {
            let tf = Transform::from_translation(c.1.translation.with_y(-50.0));
            // (la couronne remplace le chapeau des gagnants)
            let hat = if matches!(part, Part::Winner(..)) { CROWN } else { c.3.hat };
            let car = spawn_show_car(&mut commands, &mut meshes, &mut materials, &models, c.2 .0, CarLook { hat, ..*c.3 }, slot, tf);
            commands.entity(car).insert((Dancer, VictoryProp, LadderOut(0.0), CarStatus(STATUS_OK), CarLights { wanted: Some(true) }));
            dancers.push((car, def, part));
        }
        for (n, confetto) in confetti.into_iter().enumerate() {
            commands.spawn((
                Mesh3d(kit.paper.clone()),
                MeshMaterial3d(papers[n % papers.len()].clone()),
                Transform::from_scale(Vec3::ZERO),
                NotShadowCaster,
                confetto,
                VictoryProp,
            ));
        }
        play_at(&mut commands, &sounds.special, VICTORY_VOLUME.get() * settings.sfx_gain(), 1.0);
        victory.hidden = hidden;
        victory.encore = encore;
        victory.stage = Some(Stage { scene, cars: dancers });
        return;
    }
    let (before, was) = (victory.age, victory.share());
    victory.age += dt;
    let title = VICTORY_TITLE.get();
    let loud = VICTORY_VOLUME.get() * settings.sfx_gain();
    if victory.running() && before < title && victory.age >= title {
        let (music, beats) = if victory.crew.is_some() { (&sounds.parade, 6.0) } else { (&sounds.victory, 4.0) };
        play_at(&mut commands, music, loud, beats / victory.long().max(0.5));
    }
    let second = title + victory.long() + 0.3;
    if victory.encore > 0.0 && victory.running() && before < second && victory.age >= second {
        play_at(&mut commands, &sounds.victory, loud, 4.0 / (victory.encore - 0.3).max(0.5));
    }
    // défilé : les voitures klaxonnent chacune leur tour, puis toutes ensemble
    if let (Some(_), Some(stage), true) = (&victory.crew, &victory.stage, victory.running()) {
        let beat = |share: f32| (share * PARADE_BEATS).floor() as i32;
        let (now, count) = (beat(victory.share()), stage.cars.iter().filter(|c| matches!(c.2, Part::Winner(..))).count());
        if now != beat(was) && now >= 0 && (now as f32) < PARADE_BEATS {
            for n in 0..count.min(5) {
                if now as f32 >= PARADE_BEATS - 1.0 || now % 2 == 1 && (now / 2) as usize % count == n {
                    play_at(&mut commands, &sounds.beep, loud * 0.6 / if now as f32 >= PARADE_BEATS - 1.0 { count.min(5) as f32 } else { 1.0 }, [1.0, 1.26, 0.84, 1.5, 1.12][n]);
                }
            }
        }
    }
    // (pas tout de suite : on appuie encore sur les touches de conduite)
    let press = keys.any_just_pressed([KeyCode::Escape, KeyCode::Enter, KeyCode::Space])
        || mouse.just_pressed(MouseButton::Left)
        || touches.any_just_pressed()
        || pads.iter().any(|p| p.any_just_pressed([GamepadButton::South, GamepadButton::East, GamepadButton::Start]));
    if press && victory.running() && victory.age > title.max(1.0) {
        victory.age = victory.age.max(title + victory.long() + victory.encore);
    }
}

/// Milieu du dessus du podium : l'endroit dégagé et plat le plus proche
fn pick_place(ground: &Ground, center: Vec2, others: &[Vec2]) -> Vec3 {
    let lay = layout();
    let clear = |p: Vec2| {
        lay.wall_clamp(p, PODIUM + 0.6).is_none()
            && others.iter().all(|o| o.distance(p) > PODIUM + 3.2)
            && ground.obstacles.iter().all(|o| {
                let (u, v) = o.local(p.x, p.y);
                let (lo, hi) = o.segments.iter().fold((f32::MAX, f32::MIN), |(a, b), s| (a.min(s.u_start), b.max(s.u_end)));
                Vec2::new((lo - u).max(u - hi).max(0.0), (v.abs() - o.half_width).max(0.0)).length() > PODIUM + 1.0
            })
    };
    // (le plus bas et le plus haut du sol sous le podium)
    let relief = |p: Vec2| {
        (0..24).map(|k| p + Vec2::from_angle(k as f32 * TAU / 12.0) * PODIUM * if k < 12 { 1.0 } else { 0.5 }).chain([p]).map(|q| ground.fixed_height(q.x, q.y)).fold((f32::MAX, f32::MIN), |(a, b), h| (a.min(h), b.max(h)))
    };
    let mut best = (f32::MAX, center);
    for ring in 0..=20 {
        let r = ring as f32 * 3.0;
        for k in 0..if ring == 0 { 1 } else { 16 } {
            let p = center + Vec2::from_angle(k as f32 * TAU / 16.0) * r;
            if !clear(p) {
                continue;
            }
            let (lo, hi) = relief(p);
            // (loin des murs si possible : la caméra tourne autour)
            let score = r * 0.2 + (hi - lo) * 6.0 + if lay.wall_clamp(p, 8.0).is_some() { 2.0 } else { 0.0 };
            if score < best.0 {
                best = (score, p);
            }
        }
    }
    let p = best.1;
    Vec3::new(p.x, relief(p).1 + PODIUM_STEP, p.y)
}

/// D'où regarder : le côté sans mur, camion ni voiture devant, le plus proche de `now`
fn pick_angle(ground: &Ground, top: Vec3, others: &[Vec2], now: f32) -> f32 {
    let lay = layout();
    let cost = |angle: f32| {
        let mut bad = 0.0;
        for k in 0..5 {
            let e = eye(top, angle + SWING * k as f32 / 4.0, VICTORY_CAM.get());
            bad += lay.wall_clamp(e.xz(), 0.6).is_some() as u8 as f32;
            for m in 1..=6 {
                let p = top.lerp(e, m as f32 / 6.0);
                // (une voiture : gênante surtout tout près de la caméra)
                bad += others.iter().filter(|o| o.distance(p.xz()) < 2.8 && p.y < top.y + 3.0).count() as f32 * if m >= 4 { 1.0 } else { 0.3 };
                bad += (ground_height_at(ground, p.x, p.z) > p.y - 0.4) as u8 as f32 * 0.5;
            }
        }
        bad
    };
    (0..24)
        .map(|k| now + (k as f32 / 24.0 - 0.5) * TAU)
        .map(|a| (cost(a) + (a - now).abs() * 0.05, a))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(now, |b| b.1)
}

/// Les vraies voitures des gagnants se cachent, et tout s'immobilise : moteurs,
/// roues, moteurs du camion (les systèmes de conduite ne tournent plus)
#[allow(clippy::type_complexity)]
pub(crate) fn still_world(
    victory: Res<Victory>,
    mut cars: Query<(&mut Visibility, Option<&DrivenCar>, Option<&RemoteCar>, Option<&mut CarStatus>), (Or<(With<DrivenCar>, With<RemoteCar>)>, Without<Dancer>)>,
    mut bodies: Query<&mut VehicleBody>,
    mut spins: Query<(&mut SpinSpeed, Option<&mut RearWheelSpin>), Without<Dancer>>,
    mut effects: Query<&mut ActiveEffects>,
    mut motions: Query<&mut RemoteMotion>,
) {
    if victory.stage.is_none() {
        return;
    }
    for (mut vis, driven, remote, status) in &mut cars {
        if driven.map(|d| d.slot).or(remote.map(|r| r.index)).is_some_and(|s| victory.hidden.contains(&s)) {
            vis.set_if_neq(Visibility::Hidden);
            // (cachée, elle ne doit pas fumer non plus)
            if let Some(mut s) = status {
                s.0 = STATUS_OK;
            }
        }
    }
    // (flammes du booster et fumée : elles resteraient allumées)
    for mut e in &mut effects {
        (e.boost, e.on_pad, e.donut_kick, e.smoke_time) = (None, false, 0.0, 0.0);
    }
    for mut m in &mut motions {
        m.boosting = false;
    }
    for mut b in &mut bodies {
        (b.vel, b.speed) = (Vec3::ZERO, 0.0);
    }
    for (mut s, rear) in &mut spins {
        s.0 = 0.0;
        if let Some(mut r) = rear {
            r.0 = 0.0;
        }
    }
}

// ───────────── La danse ─────────────

/// Pose les voitures, leurs roues, leur échelle, et le podium ou le tapis
#[allow(clippy::type_complexity)]
pub(crate) fn dance_car(
    time: Res<Time<Real>>,
    victory: Res<Victory>,
    mut cars: Query<(&mut Transform, &mut LadderOut, &mut CarLights, &mut EmoteFx, &Children), With<Dancer>>,
    mut wheels: Query<(&Wheel, &mut WheelRot, &mut Transform), Without<Dancer>>,
    mut podiums: Query<(&Podium, &mut Transform), (Without<Dancer>, Without<Wheel>)>,
) {
    let Some(stage) = &victory.stage else { return };
    // le podium sort de terre pendant l'annonce, avec la voiture dessus
    let rise = smooth(victory.age / (VICTORY_TITLE.get() * 0.6).max(0.1));
    let sunk = Vec3::Y * PODIUM_STEP * 1.5 * (1.0 - rise);
    for (place, mut p) in &mut podiums {
        p.translation = place.0 - sunk;
    }
    let (share, late) = (victory.share(), victory.encore_beat());
    let pairs = stage.cars.iter().any(|c| matches!(c.2, Part::Winner(r, _) if r.across != 0.0));
    for (n, (e, def, part)) in stage.cars.iter().enumerate() {
        let Ok((mut tf, mut ladder, mut lights, mut fx, children)) = cars.get_mut(*e) else { continue };
        // (passée d'un bouton, ou finie : elle continue à se balancer)
        let mut around = EmoteFx::default();
        let (at, pose, yaw, blink) = match (&stage.scene, part) {
            (Scene::Podium { top, angle }, part) => {
                let beat = share * BEATS;
                let kind = if let Part::Winner(_, kind) = part { *kind } else { DANCE };
                let (pose, blink) = (emote_pose(kind, beat, def, false), emote_lights(kind, beat));
                around = emote_effects(kind, beat);
                // (au repos, elle regarde un peu à côté de la caméra)
                (Transform::from_translation(*top), pose, angle + PI + SWING * 0.5 + 0.55, blink)
            }
            (Scene::Parade(route), Part::Guard(g)) => {
                // (elle est déjà au sol : elle ne sort pas de terre avec le tapis)
                let bow = route.passing(g.s, share);
                (Transform::from_translation(sunk) * g.at, salute(def, bow), 0.0, bow < 0.1 || (share * PARADE_BEATS * 2.0 + n as f32 * 0.37).fract() < 0.5)
            }
            (Scene::Parade(route), Part::Winner(rank, kind)) => {
                let (at, speed, bend) = route.car(def, *rank, share);
                let beat = share * PARADE_BEATS;
                let mut pose = if beat > 0.0 { march(beat, n) } else { Pose::default() };
                pose.steer = (-bend * (def.wheels.rear_z - def.wheels.front_z)).clamp(-0.5, 0.5);
                pose.spin = [speed / victory.long().max(0.5) / def.wheels.radius; 2];
                let mut blink = beat <= 0.0 || beat > PARADE_BEATS || (beat + n as f32 * 0.5).fract() < 0.6;
                // arrêtées au bout du tapis, chacune joue son emote (la danse,
                // elle, a déjà eu lieu : elle encourage les autres)
                if late > 0.0 && *kind == DANCE {
                    let on = window(late, 0.0, BEATS, 0.6);
                    pose.lift += 0.05 * ((late * PI).sin().abs() - 0.4) * on;
                    pose.lean += 0.075 * (late * PI).sin() * on;
                } else if late > 0.0 {
                    let (k, march) = (smooth(late / 0.6), pose);
                    pose = emote_pose(*kind, late, def, pairs);
                    pose.lift += march.lift * (1.0 - k);
                    pose.lean += march.lean * (1.0 - k);
                    pose.ladder = march.ladder;
                    around = emote_effects(*kind, late);
                    blink = emote_lights(*kind, late);
                }
                (at, pose, 0.0, blink)
            }
        };
        pose_show_car((def, &pose, Transform::from_translation(-sunk) * at, yaw), time.delta_secs().min(0.05), &mut tf, children, &mut wheels);
        ladder.0 = pose.ladder;
        lights.set_if_neq(CarLights { wanted: Some(blink) });
        fx.set_if_neq(around);
    }
}

// ───────────── Podium et confettis ─────────────

/// Maillages et matières de la fête, gardés d'une partie à l'autre
pub(crate) struct PartyKit {
    podium: Handle<Mesh>,
    paint: Handle<StandardMaterial>,
    paper: Handle<Mesh>,
    colors: Vec<Handle<StandardMaterial>>,
}

impl PartyKit {
    fn new(meshes: &mut Assets<Mesh>, materials: &mut Assets<StandardMaterial>) -> Self {
        let color = |c: Color| StandardMaterial { base_color: c, unlit: true, cull_mode: None, ..default() };
        let list = [(1.0, 0.82, 0.2), (0.95, 0.2, 0.22), (0.2, 0.55, 1.0), (0.25, 0.85, 0.4), (1.0, 0.45, 0.8), (0.96, 0.96, 0.96)];
        PartyKit {
            podium: meshes.add(podium_mesh()),
            paint: materials.add(StandardMaterial { perceptual_roughness: 0.6, ..default() }),
            paper: meshes.add(Rectangle::new(0.13, 0.19)),
            colors: list.iter().map(|(r, g, b)| materials.add(color(Color::srgb(*r, *g, *b)))).collect(),
        }
    }
}

/// Un disque en damier noir et blanc, au bord doré ; l'origine est au milieu
/// de son dessus, et il descend assez pour qu'on ne voie jamais dessous
fn podium_mesh() -> Mesh {
    const CELL: f32 = 0.15;
    let (white, black, gold, side) = ([0.75, 0.76, 0.78], [0.012, 0.013, 0.016], [0.85, 0.50, 0.04], [0.03, 0.035, 0.05]);
    let n = (PODIUM / CELL) as i32;
    let mut cells = VoxelShape::new();
    for x in -n..n {
        for z in -n..n {
            let r = Vec2::new(x as f32 + 0.5, z as f32 + 0.5).length() * CELL;
            if r > PODIUM {
                continue;
            }
            for y in -20..0 {
                // (rien au milieu : cela ne se voit pas)
                if y < -1 && r < PODIUM - 0.5 {
                    continue;
                }
                let tile = (x.div_euclid(4) + z.div_euclid(4)).rem_euclid(2) == 0;
                let c = if r > PODIUM - 0.3 && y >= -2 { gold } else if y < -1 { side } else if tile { white } else { black };
                cells.insert(IVec3::new(x, y, z), c);
            }
        }
    }
    voxels_mesh(&cells, CELL).translated_by(Vec3::splat(CELL * 0.5))
}

impl Confetto {
    /// Deux canons, de chaque côté du podium : une salve quand la danse
    /// commence, une autre au saut
    fn new(n: i32, count: i32, top: Vec3, angle: f32) -> Self {
        let mut seed = 0x9E37_79B9u32 ^ (n as u32).wrapping_mul(2_654_435_761);
        let mut r = || rand01(&mut seed);
        let side = if n % 2 == 0 { 1.0 } else { -1.0 };
        let across = Vec3::new(angle.cos(), 0.0, -angle.sin()) * side;
        let depth = Vec3::new(angle.sin(), 0.0, angle.cos());
        let aim = -across * (1.0 + 4.0 * r()) + depth * (r() - 0.5) * 6.0 + Vec3::Y * (9.0 + 6.0 * r());
        let start = if n < count / 2 { 0.0 } else { 0.62 } + 0.12 * r();
        Confetto { at: top + across * (PODIUM + 0.4), vel: aim, start, seed: r() * 100.0 }
    }

    /// Défilé : lancés des deux bords du tapis, tout du long, un peu partout
    /// et tout le temps
    fn along(n: i32, route: &Route) -> Self {
        let mut seed = 0x51F1_5EEDu32 ^ (n as u32).wrapping_mul(2_654_435_761);
        let mut r = || rand01(&mut seed);
        let (at, across) = route.cannon(0.08 + 0.9 * r(), if n % 2 == 0 { 1.0 } else { -1.0 });
        let vel = across * (1.0 + 3.0 * r()) + Vec3::new(r() - 0.5, 0.0, r() - 0.5) * 3.0 + Vec3::Y * (8.0 + 6.0 * r());
        // (une dernière salve à l'arrivée)
        let start = if n % 4 == 0 { 0.9 + 0.05 * r() } else { 0.75 * r() };
        Confetto { at, vel, start, seed: r() * 100.0 }
    }
}

pub(crate) fn fly_confetti(time: Res<Time<Real>>, victory: Res<Victory>, ground: Res<Ground>, mut q: Query<(&mut Confetto, &mut Transform)>) {
    let dt = time.delta_secs().min(0.05);
    let long = victory.long();
    let now = victory.age - VICTORY_TITLE.get();
    for (mut c, mut tf) in &mut q {
        let age = now - c.start * long;
        if age < 0.0 {
            continue;
        }
        // lancé fort, vite freiné par l'air, il redescend en voletant
        let flutter = Vec3::new((age * 3.1 + c.seed).sin(), 0.0, (age * 2.7 + c.seed * 1.7).cos()) * 0.7;
        let fall = Vec3::NEG_Y * (1.3 + 0.5 * (c.seed * 3.0).sin()) + flutter;
        let pull = 1.0 - (-2.6 * dt).exp();
        c.vel = c.vel.lerp(fall, pull);
        let floor = ground_height_at(&ground, c.at.x, c.at.z) + 0.03;
        if c.at.y > floor || c.vel.y > 0.0 {
            let step = c.vel * dt;
            c.at += step;
            tf.rotation = Quat::from_euler(EulerRot::XYZ, age * 5.0 + c.seed, age * 3.7 + c.seed * 2.0, age * 2.3);
        } else {
            c.at.y = floor;
            tf.rotation = Quat::from_rotation_y(c.seed) * Quat::from_rotation_x(-FRAC_PI_2);
        }
        tf.translation = c.at;
        tf.scale = Vec3::ONE;
    }
}

pub(crate) struct VictoryPlugin;

/// Mines, flaques et roquettes de la course finie : rien ne doit dépasser du
/// tapis ni du podium, et l'annonce de l'arbitre ne revient pas ensuite
fn clear_items(mut game: ResMut<TeamGame>, mut items: Query<&mut Visibility, Or<(With<crate::items::visuals::MineVisual>, With<crate::items::visuals::RocketVisual>, With<crate::items::tar::OilVisual>)>>) {
    if game.flash.is_some() {
        game.flash = None;
    }
    for mut v in &mut items {
        v.set_if_neq(Visibility::Hidden);
    }
}

impl Plugin for VictoryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Victory>()
            // la course s'arrête pendant qu'on fête le vainqueur
            .configure_sets(Update, (GameSet::Input, GameSet::Truck, GameSet::Items, GameSet::Physics).run_if(not(celebrating)))
            .add_systems(Update, run_victory.after(crate::game::game_flow).before(GameSet::VehicleVisuals))
            .add_systems(Update, (dance_car, fly_confetti).after(update_wheel_rotation).after(run_victory).before(GameSet::Camera).before(move_ladders))
            .add_systems(Update, clear_items.after(GameSet::ItemVisuals).run_if(celebrating))
            .add_systems(PostUpdate, still_world.before(bevy::render::view::VisibilitySystems::VisibilityPropagate));
    }
}
