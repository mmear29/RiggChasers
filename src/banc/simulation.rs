//! Simulation accélérée, sans fenêtre : un PNJ (et un joueur simulé) jouent,
//! et le banc écrit dans la console ce qui se passe. Tout se choisit par des
//! variables d'environnement `SIM_...` (voir CLAUDE.md).

use crate::ai::{Bot, MatchSetup};
use crate::*;

pub(crate) fn env_or<T: std::str::FromStr>(k: &str, d: T) -> T {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
}

/// Le jeu complet, sans fenêtre, à 60 pas par seconde de jeu
pub(super) fn headless() -> App {
    let mut app = App::new();
    app.add_plugins(
            DefaultPlugins
                .set(WindowPlugin { primary_window: None, exit_condition: bevy::window::ExitCondition::DontExit, ..default() })
                .set(bevy::render::RenderPlugin {
                    render_creation: bevy::render::settings::WgpuSettings { backends: None, ..default() }.into(),
                    ..default()
                })
                .set(bevy::log::LogPlugin { level: bevy::log::Level::ERROR, ..default() })
                .disable::<bevy::winit::WinitPlugin>(),
        )
        .add_plugins(bevy::app::ScheduleRunnerPlugin::run_loop(Duration::ZERO))
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1.0 / 60.0)))
        .add_plugins(GamePlugin);
    app
}

pub(super) fn run() {
    let mut app = headless();
    app.add_systems(Update, sim_truck_specials.after(GameSet::Physics))
        .add_systems(Update, (truck_oil, count_items).after(GameSet::Physics))
        .add_systems(Update, (sim_control, sim_impacts, sim_trace, sim_trace2, sim_mask, sim_flap, sim_dump, sim_rfx, sim_state, sim_debris_truck, sim_bounds, sim_reverse, sim_voxrule, sim_truckev, sim_ram, sim_station, (sim_tremplin, sim_solid), sim_truck_jump, sim_paint, sim_booster).after(GameSet::Physics))
        .add_systems(Update, smoke_script.after(GameSet::NetReceive).before(GameSet::Items))
        .add_systems(Update, sim_reset.after(GameSet::Hud))
        .add_systems(Startup, sim_circuit)
        .add_systems(Update, sim_watch_end.after(crate::content::levels::count_points))
        .add_systems(Update, sim_player.in_set(GameSet::Input).after(keyboard_controls))
        .add_systems(Update, super::conduite::sim_conduite.in_set(GameSet::Input).after(sim_player))
        .add_systems(Update, sim_climb.in_set(GameSet::Input).after(sim_player))
        .add_systems(Update, sim_emotes.in_set(GameSet::Input).after(sim_player))
        .add_systems(Update, (sim_god, shop_log))
        .add_systems(Update, sim_killbot.after(GameSet::Physics))
        .add_systems(Update, sim_bot_idle.after(crate::ai::bot_think).before(GameSet::Physics))
        .add_systems(Last, (sim_census, sim_teams, sim_routes, sim_fuel));
    super::sound(&mut app);
    super::equilibre::plug(&mut app);
    app.run();
}

#[derive(Default)]
struct SimStats {
    heals: u32,
    on_truck_frames: u32,
    rockets: u32,
    boosts: u32,
    oils: u32,
    bot_deaths: u32,
    player_hits: i32,
    last_bot_hp: i32,
    last_player_hp: i32,
    last_inv: (u8, u8, u8),
    last_note: &'static str,
}

#[allow(clippy::too_many_arguments)]
fn sim_control(
    mut frame: Local<u32>,
    mut stats: Local<SimStats>,
    mut choice: ResMut<CarChoice>,
    mut net: ResMut<Net>,
    mut setup: ResMut<MatchSetup>,
    mut settings: ResMut<Settings>,
    mut next: ResMut<NextState<AppState>>,
    mut exit: EventWriter<AppExit>,
    ground: Res<Ground>,
    mut local: Query<(&mut DrivenCar, &mut CarModel, &mut Transform, &mut VehicleBody, &mut Health), (With<LocalCar>, Without<Bot>)>,
    mut bots: Query<(&Bot, &Transform, &VehicleBody, &mut Health, &Inventory, &RaceProgress, &DrivenCar, &Lives), Without<LocalCar>>,
    loose: Query<&LooseVoxel, Without<Trailing>>,
    trailing: Query<&LooseVoxel, With<Trailing>>,
) {
    *frame += 1;
    let f = *frame;
    super::forced_knobs();
    let frames: u32 = env_or("SIM_FRAMES", 3600);
    let scenario: String = env_or("SIM_SCENARIO", "race".to_string());
    if f == 2 {
        choice.0 = Some(env_or("SIM_PMODEL", 1u8));
        net.enabled = false;
        net.role = Role::Host;
        net.my_index = Some(0);
        setup.npc = true;
        setup.bots = env_or("SIM_PNJ", 1u8).clamp(1, crate::ai::MAX_TEST_BOTS);
        setup.seed = std::env::var("SIM_SEED").ok().and_then(|v| v.parse().ok());
        setup.difficulty = match env_or("SIM_LEVEL", 1u8) { 0 => Difficulty::Easy, 2 => Difficulty::Hard, _ => Difficulty::Average };
        setup.start_match();
        if scenario == "panels" { setup.difficulty = Difficulty::Hard; }
        settings.freeze_npcs = env_or("SIM_FREEZE", 0u8) == 1;
        settings.fast_truck_events = env_or("SIM_TRUCKEV", 0u8) == 1;
        // (ces options ne marchent que dans une partie de test)
        set_testing(settings.freeze_npcs || settings.fast_truck_events);
        next.set(AppState::Playing);
        if let Ok((mut d, mut m, ..)) = local.get_single_mut() {
            d.placed_as = None;
            m.0 = choice.0.unwrap();
        }
        return;
    }
    if scenario == "mine" && f > 200 && f % 240 == 0 {
        if let Ok((_, btf, ..)) = bots.get_single() {
            // une mine sous la future roue avant gauche du PNJ, 8 m devant lui
            let dims = car_dims(0);
            let (wx, wz) = dims.wheels[0];
            let p = btf.transform_point(Vec3::new(wx, 0.0, wz - env_or("SIM_MINE_AHEAD", 1.5f32)));
            let id = net.next_item_id;
            net.next_item_id += 1;
            net.mines.push(MineObj { id, pos: p.xz(), owner: 0 });
            println!("[{:6.2}s] MINE posée {:?} (mines: {})", f as f32 / 60.0, p.xz(), net.mines.len());
        }
    }
    if scenario == "truckmine" && f == 300 {
        if let Some(o) = ground.obstacles.first() {
            let t = TruckView::from_obstacle(o);
            println!("camion u_tip={:.1} u_end={:.1}", t.u_tip, t.u_end);
            for k in 0..3 {
                // sur la trajectoire du camion (il tourne avec l'anneau)
                let front = t.world(t.u_end, 0.0);
                let r = front.length();
                let a0 = front.y.atan2(front.x);
                let dir = if (Vec2::new(-front.y, front.x) / r).dot(t.fwd) > 0.0 { 1.0 } else { -1.0 };
                let a = a0 + dir * (4.0 + 8.0 * k as f32) / r;
                let p = Vec2::new(a.cos(), a.sin()) * r;
                let id = net.next_item_id;
                net.next_item_id += 1;
                net.mines.push(MineObj { id, pos: p, owner: 0 });
            }
            println!("[{:6.2}s] 3 MINES devant le camion", f as f32 / 60.0);
        }
    }
    if scenario == "truckmine" && f % 30 == 0 {
        let tv = ground.obstacles.first().map(TruckView::from_obstacle);
        let d: Vec<String> = net.mines.iter().map(|m| tv.map_or(String::new(), |t| format!("{:.1}|{:.1}|{}", t.local(m.pos).0 - t.u_end, t.local(m.pos).1, ground.obstacles[0].covers(m.pos.x, m.pos.y)))).collect();
        println!("[{:6.2}s] mines={} (devant le camion : {:?})", f as f32 / 60.0, net.mines.len(), d);
    }
    if scenario == "mine" && f % 30 == 0 {
        if let Ok((_, btf, _, bh, ..)) = bots.get_single() {
            println!("[{:6.2}s] PNJ hp={} pos={:?} mines={}", f as f32 / 60.0, bh.hp, btf.translation.xz(), net.mines.len());
        }
    }
    if scenario == "kill" && f > 200 && f % 120 == 0 {
        if let Ok((_, btf, ..)) = bots.get_single() {
            net.booms.push(Boom { pos: btf.translation.xz() + Vec2::X * 0.5, owner: env_or("SIM_AUTEUR", KILLER_NONE), mine: None, id: 0 });
            println!("[{:6.2}s] BOOM", f as f32 / 60.0);
        }
    }
    let Ok((bot, btf, bbody, mut bhealth, inv, race, bdriven, blives)) = bots.get_single_mut() else {
        if f % 120 == 0 { println!("[{:6.2}s] (plus de PNJ)", f as f32 / 60.0); }
        if f >= env_or("SIM_FRAMES", 3600u32) { exit.send(AppExit::Success); }
        return;
    };
    // scénarios
    if scenario == "kill" && f == 190 {
        bhealth.shield = env_or("SIM_KILL_SHIELD", 0.0f32);
    }
    if scenario == "kill" && f % 60 == 0 {
        println!("[{:6.2}s] PNJ hp={} shield={:.2}", f as f32 / 60.0, bhealth.hp, bhealth.shield);
    }
    if scenario == "heal" && f == 200 {
        bhealth.hp = 35;
    }
    // SIM_COFFRE=1 : elle a aussi perdu coffre et pot, à lui rendre sur le camion
    if scenario == "heal" && f == 260 && env_or("SIM_COFFRE", 0u8) == 1 {
        net.booms.push(Boom { pos: btf.transform_point(Vec3::new(0.0, 0.0, 2.8)).xz(), owner: KILLER_NONE, mine: None, id: 0 });
    }
    if scenario == "flap" && f == 200 {
        bhealth.hp = 56;
    }
    if scenario == "rocketfx" {
        let fw = Vec2::new(bbody.forward().x, bbody.forward().z).normalize_or_zero();
        if f == 300 {
            let p = btf.translation.xz();
            let a = p.y.atan2(p.x) + 0.5;
            let rp = Vec2::new(a.cos(), a.sin()) * 35.5;
            let tan = Vec2::new(-a.sin(), a.cos());
            let _ = fw;
            for st in 0..3u8 { spawn_item(&mut net, 2, rp + Vec2::new(a.cos(), a.sin()) * (st as f32 - 1.0) * 1.5, tan, st, KILLER_NONE); }
            println!("FIRE");
        }
        if f == 318 {
            let ps: Vec<Vec2> = net.rockets.iter().map(|r| r.pos).collect();
            net.rockets.clear();
            for p in ps { host_explode(&mut net, p, KILLER_NONE, 0); }
            println!("BOOM");
        }
    }
    if scenario == "flap2" {
        for (fr, hp) in [(200u32, 90), (800, 70), (1400, 50), (2000, 30), (2600, 10)] {
            if f == fr { bhealth.hp = hp; bhealth.immune = 0.0; println!("[{:6.2}s] PV -> {}", f as f32 / 60.0, hp); }
        }
    }
    if scenario == "panels" && f == 200 {
        bhealth.hp = 38;
    }
    if scenario == "panels2" {
        for (frame, off, name) in [(300u32, Vec3::new(-2.2, 0.0, 0.0), "gauche"), (500, Vec3::new(0.0, 0.0, -2.8), "avant"), (700, Vec3::new(2.2, 0.0, 0.0), "droite"), (900, Vec3::new(0.0, 0.0, 2.8), "arrière")] {
            if f == frame - 2 { bhealth.hp = 60; bhealth.immune = 0.0; }
            if f == frame {
                let p = btf.transform_point(off);
                net.booms.push(Boom { pos: p.xz(), owner: KILLER_NONE, mine: None, id: 0 });
                println!("[{:6.2}s] roquette côté {}", f as f32 / 60.0, name);
            }
        }
    }
    if scenario == "squat" || scenario == "squat_heal" {
        if let (Some(obs), Ok((_, _, mut ltf, mut lbody, _))) = (ground.obstacles.first(), local.get_single_mut()) {
            if f > 120 {
                let p = obs.anchor + obs.forward() * (TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.5);
                if f % 600 == 121 || f == 121 {
                    let top = obs.top_at(p.x, p.y).unwrap_or(0.0);
                    lbody.place(&mut ltf, Vec3::new(p.x, top + 0.05, p.y), obs.yaw);
                    let pv = Vec2::new(-p.y, p.x) * obs.angular_velocity;
                    lbody.vel = Vec3::new(pv.x, 0.0, pv.y);
                }
            }
        }
        if scenario == "squat_heal" && f == 200 {
            bhealth.hp = 35;
        }
    }
    // statistiques
    if bot.brain.note != stats.last_note {
        println!("[{:6.2}s] note: {}", f as f32 / 60.0, bot.brain.note);
        stats.last_note = bot.brain.note;
    }
    let now_inv = (inv.booster, inv.oil, inv.rocket);
    if race.zone != Zone::Use && (now_inv.0 < stats.last_inv.0 || now_inv.1 < stats.last_inv.1 || now_inv.2 < stats.last_inv.2) {
        println!("[{:6.2}s] OBJET-HORS-ZONE zone={:?} avant={:?} apres={:?} roquettes_en_vol={} huiles={}", f as f32 / 60.0, race.zone, stats.last_inv, now_inv, net.rockets.len(), net.oil.len());
    }
    if race.zone == Zone::Use {
        if now_inv.0 < stats.last_inv.0 { stats.boosts += 1; println!("[{:6.2}s] BOOST", f as f32 / 60.0); }
        if now_inv.1 < stats.last_inv.1 { stats.oils += 1; println!("[{:6.2}s] OIL", f as f32 / 60.0); }
        if now_inv.2 < stats.last_inv.2 { stats.rockets += 1; println!("[{:6.2}s] ROCKET", f as f32 / 60.0); }
    }
    stats.last_inv = now_inv;
    if bhealth.healing { stats.on_truck_frames += 1; }
    if bhealth.hp > stats.last_bot_hp && bhealth.healing { stats.heals += (bhealth.hp - stats.last_bot_hp) as u32; }
    if bhealth.hp == 0 && stats.last_bot_hp > 0 { stats.bot_deaths += 1; println!("[{:6.2}s] BOT DEAD", f as f32 / 60.0); }
    stats.last_bot_hp = bhealth.hp;
    if let Ok((.., lh)) = local.get_single() {
        if lh.hp < stats.last_player_hp { stats.player_hits += stats.last_player_hp - lh.hp; }
        stats.last_player_hp = lh.hp;
    }
    let every: u32 = env_or("SIM_EVERY", 60);
    if f % every == 0 {
        let p = btf.translation;
        let a = p.z.atan2(p.x).rem_euclid(TAU);
        let r = p.xz().length();
        let truck = ground.obstacles.first().map(|o| { let tv = TruckView::from_obstacle(o); let (u, v) = tv.local(p.xz()); (u, v) }).unwrap_or((0.0, 0.0));
        let bl = loose.iter().filter(|l| Some(l.owner) != None).count();
        let tr = trailing.iter().count();
        println!(
            "[{:6.2}s] goal={:?} a={:.2} r={:.1} y={:.2} spd={:.1} hp={} lives={} laps={} zone={:?} inv={:?} truck(u={:.1},v={:.2}) heal={} flip={} loose={} trail={} out={}",
            f as f32 / 60.0, bot.brain.goal, a, r, p.y, bbody.speed, bhealth.hp, blives.0, race.laps, race.zone, now_inv, truck.0, truck.1, bhealth.healing, bbody.flipped, bl, tr, bdriven.out
        );
    }
    if f >= frames {
        println!("STATS heal_hp={} truck_s={:.1} rockets={} boosts={} oils={} bot_deaths={} player_dmg={} bot_laps={}", stats.heals, stats.on_truck_frames as f32 / 60.0, stats.rockets, stats.boosts, stats.oils, stats.bot_deaths, stats.player_hits, race.laps);
        exit.send(AppExit::Success);
    }
}

/// SIM_GOD : le joueur simulé a le profil Dieu
fn sim_god(mut q: Query<(&mut PlayerProfile, &Inventory, &RaceProgress, &ActiveEffects), With<LocalCar>>, net: Res<Net>, mut last: Local<(u8, u8, u8, usize, usize, bool)>, mut f: Local<u32>) {
    *f += 1;
    for (mut p, inv, race, eff) in &mut q {
        if std::env::var("SIM_GOD").is_ok() {
            p.0 = ProfileKind::Dieu;
        }
        let now = (inv.booster, inv.oil, inv.rocket, net.rockets.len(), net.oil.len(), eff.boost.is_some());
        if now.3 > last.3 || now.4 > last.4 || (now.5 && !last.5) {
            println!("f{} JOUEUR-OBJET zone={:?} roquettes={} huiles={} boost={}", *f, race.zone, now.3, now.4, now.5);
        }
        *last = now;
    }
}

/// Joueur simulé : immobile ("idle"), ou il roule sur la voie extérieure ("drive")
pub(super) fn sim_player(mut q: Query<(&Transform, &VehicleBody, &mut VehicleControls, &ActiveEffects), With<LocalCar>>, ground: Res<Ground>, mut f: Local<u32>, mut net: ResMut<Net>) {
    let mode: String = env_or("SIM_PLAYER", "idle".to_string());
    let Ok((tf, body, mut c, eff)) = q.get_single_mut() else { return };
    *c = VehicleControls::default();
    *f += 1;
    if std::env::var("SIM_GOD").is_ok() && *f > 200 && *f % 90 == 0 {
        c.use_item = true;
        c.select = Some([ItemKind::Booster, ItemKind::Oil, ItemKind::Rocket][((*f / 90) % 3) as usize]);
    }
    if mode == "burn" {
        // 300..480 : frein à main + accélérateur, direction selon SIM_STEER
        if (300..480).contains(&*f) { c.throttle = true; c.handbrake = true; c.steer = env_or("SIM_STEER", 0.0f32); }
        if *f % 30 == 0 && (240..520).contains(&*f) {
            let fwd = body.forward();
            let rear = tf.translation + fwd * -1.2 + Vec3::new(-fwd.z, 0.0, fwd.x) * 0.95;
            let _ = rear;
            let dh: f32 = ground.terrain.heights.iter().zip(&ground.terrain.original).map(|(h, o)| (o - h).max(0.0)).sum();
            let deep = ground.terrain.heights.iter().zip(&ground.terrain.original).map(|(h, o)| o - h).fold(0.0f32, f32::max);
            println!("f{} BURN pos=({:.2},{:.2}) speed={:.2} yawrate={:.2} volume_creuse={:.2} plus_profond={:.3}", *f, tf.translation.x, tf.translation.z, body.speed, body.ang_vel.y, dh, deep);
        }
        return;
    }
    if mode == "donut" {
        // 300..480 : donut ; 480..600 : on relâche le frein à main, accélérateur gardé
        if (300..480).contains(&*f) { c.throttle = true; c.handbrake = true; c.steer = 1.0; }
        if (480..600).contains(&*f) { c.throttle = true; }
        if *f % 12 == 0 && (440..600).contains(&*f) {
            println!("f{} DONUT speed={:.1} kick={:.2} boost={}", *f, body.speed, eff.donut_kick, eff.boost.is_some());
        }
        return;
    }
    if mode == "ram" {
        c.throttle = true;
        return;
    }
    if mode == "reverse" {
        if *f > env_or("SIM_REV_AT", 260u32) { c.brake = true; c.steer = env_or("SIM_STEER", 0.0f32); }
        return;
    }
    if mode == "oilstraight" {
        c.throttle = body.speed < 22.0;
        if *f == 470 { let p = tf.translation.xz() + body.forward().xz().normalize_or_zero() * 8.0; spawn_item(&mut net, 1, p, Vec2::ZERO, env_or("SIM_HUILE", 0u8), KILLER_NONE); }
        if (470..700).contains(&*f) && *f % 4 == 0 { { let fw = body.forward().xz(); let vv = body.vel.xz(); let slip = fw.angle_to(vv); println!("f{} OILS speed={:.1} slip={:.2} wob={:.2} oil_time={:.2} colle={:.2} trouble={:.2}", *f, body.speed, slip, eff.oil_wobble, eff.oil_time, eff.glue_time, eff.dazzled); } }
        return;
    }
    if mode == "oil" && *f == 400 {
        let p = tf.translation.xz() + body.forward().xz().normalize_or_zero() * 12.0;
        spawn_item(&mut net, 1, p, Vec2::ZERO, 0, KILLER_NONE);
        println!("f{} OIL posée", *f);
    }
    if mode == "oil" && (390..620).contains(&*f) && *f % 6 == 0 {
        println!("f{} OILFX speed={:.1} yawrate={:.2} oil_time={:.2}", *f, body.speed, body.ang_vel.y, eff.oil_time);
    }
    if mode == "drive" || mode == "oil" {
        let pos = tf.translation.xz();
        let mut lane: f32 = env_or("SIM_PLANE", 45.0);
        if let Some(o) = ground.obstacles.first() {
            let t = TruckView::from_obstacle(o);
            let a = arc_signed(pos, t.world(t.u_tip, 0.0));
            let b = arc_signed(pos, t.world(t.u_end, 0.0));
            if a < 30.0 && b > -8.0 && (lane - 40.0).abs() < 4.0 { lane = 34.0; }
        }
        let a = track_angle(pos) + 12.0 / lane;
        let target = track_point(a, lane);
        c.steer = steer_towards(pos, body.forward().xz().normalize_or_zero(), target, 2.2, false);
        let to_bump = wrap_pi(BUMP_CENTER - track_angle(pos)) * 40.0;
        let v = if (-3.0..35.0).contains(&to_bump) { 20.0 } else { env_or("SIM_PSPEED", 26.0) };
        let (th, br) = speed_control(body.speed, v, 0.5);
        c.throttle = th;
        c.brake = br;
        if body.flipped { c.action = true; }
    }
}

fn sim_impacts(mut ev: EventReader<VehicleImpact>, bots: Query<(&Transform, &VehicleBody), With<Bot>>, time: Res<Time>) {
    if env_or("SIM_IMPACTS", 0u8) == 0 { ev.clear(); return; }
    for e in ev.read() {
        if env_or("SIM_IMPACTS", 0u8) == 2 { println!("   [{:.2}] IMPACT {:?} speed={:.1} point={:.2?} n={:.2?}", time.elapsed_secs(), e.kind, e.speed, e.position, e.normal); continue; }
        if let Ok((tf, b)) = bots.get(e.entity) {
            let up = b.rot * Vec3::Y;
            println!("   [{:.2}] IMPACT bot {:?} speed={:.1} up.y={:.2} angvel={:.2} pos={:.1?}", time.elapsed_secs(), e.kind, e.speed, up.y, Vec3::new(b.ang_vel.x,0.0,b.ang_vel.z).length(), tf.translation);
        }
    }
}

fn sim_trace(q: Query<(&Transform, &VehicleBody, &VehicleControls), With<Bot>>, mut f: Local<u32>) {
    *f += 1;
    let a0: u32 = env_or("SIM_TRACE_FROM", 0);
    let a1: u32 = env_or("SIM_TRACE_TO", 0);
    if *f < a0 || *f > a1 { return; }
    for (tf, b, c) in &q {
        let up = b.rot * Vec3::Y;
        let roll = b.ang_vel.dot(b.rot * Vec3::NEG_Z);
        let pitch = b.ang_vel.dot(b.rot * Vec3::X);
        println!("  f={} a={:.3} y={:.2} spd={:.1} vy={:.1} steer={:.2} th={} br={} up.y={:.2} roll={:.2} pitch={:.2} yawr={:.2}", *f, tf.translation.z.atan2(tf.translation.x), tf.translation.y, b.speed, b.vel.y, c.steer, c.throttle as u8, c.brake as u8, up.y, roll, pitch, b.ang_vel.y);
    }
}

fn sim_trace2(q: Query<(&Transform, &VehicleBody, &VehicleControls, &Bot, &ActiveEffects)>, pl: Query<&Transform, With<LocalCar>>, mut f: Local<u32>, ground: Res<Ground>, truck: Query<&Truck>) {
    *f += 1;
    let a0: u32 = env_or("SIM_T2_FROM", 0);
    let a1: u32 = env_or("SIM_T2_TO", 0);
    if *f < a0 || *f > a1 || *f % 3 != 0 { return; }
    let ppos = pl.get_single().map(|t| t.translation).unwrap_or_default();
    for (tf, b, c, bot, fx) in &q {
        let p = tf.translation;
        let (tu, tv) = ground.obstacles.first().map(|o| TruckView::from_obstacle(o).local(p.xz())).unwrap_or((0.0, 0.0));
        let hdg = ground.obstacles.first().map(|o| signed_angle(o.forward(), b.forward().xz().normalize_or_zero())).unwrap_or(0.0);
        let relv = ground.obstacles.first().map(|o| { let t = TruckView::from_obstacle(o); let rv = b.vel.xz() - t.vel_at(p.xz()); (rv.dot(t.fwd), rv.dot(t.right)) }).unwrap_or((0.0,0.0));
        print!(" oil_t={:.1}", truck.iter().next().map(|t| t.oil_time).unwrap_or(0.0));
        print!("  hdg={:.3} rel=({:.2},{:.2}) y={:.2}", hdg, relv.0, relv.1, p.y);
        println!("  t2 f={} a={:.3} r={:.1} spd={:.1} steer={:.2} th={} br={} goal={:?} dbg={:.2?} boost={} truck(u={:.1} v={:.1}) player: a={:.3} r={:.1} d={:.1}", *f, p.z.atan2(p.x), p.xz().length(), b.speed, c.steer, c.throttle as u8, c.brake as u8, bot.brain.goal, bot.brain.debug, fx.boost.is_some(), tu, tv, ppos.z.atan2(ppos.x), ppos.xz().length(), ppos.distance(p));
    }
}

fn sim_mask(q: Query<(&CarDamage, &Health, &CarModel), With<Bot>>, mut last: Local<u16>, time: Res<Time>) {
    for (d, h, m) in &q {
        if d.mask != *last {
            println!("[{:6.2}] MASK {:010b} -> {:010b} hp={} ({})", time.elapsed_secs(), *last, d.mask, h.hp, car_def(m.0).id);
            *last = d.mask;
        }
    }
}

fn sim_flap(q: Query<(&Transform, &PanelHinge, &CarPart)>, mut f: Local<u32>, mut maxa: Local<[f32; 8]>) {
    if env_or("SIM_FLAP", 0u8) == 0 { return; }
    *f += 1;
    for (i, (t, _, _)) in q.iter().enumerate().take(8) {
        maxa[i] = maxa[i].max(t.rotation.to_axis_angle().1);
    }
    if *f % 300 != 0 { return; }
    let v: Vec<String> = q.iter().enumerate().map(|(i, (_, h, p))| format!("{:?}=max{:.2}(k{:.2},plis{})", p.kind, maxa[i.min(7)], h.knock, h.crumples)).collect();
    println!("  FLAP {}", v.join(" "));
    *maxa = [0.0; 8];
}

fn sim_dump(
    mut f: Local<u32>,
    meshes: Res<Assets<Mesh>>,
    bots: Query<(Entity, &GlobalTransform), With<Bot>>,
    parts: Query<(Entity, &CarPart, &Parent)>,
    children: Query<&Children>,
    mq: Query<(&Mesh3d, &GlobalTransform)>,
) {
    let at: u32 = env_or("SIM_DUMP", 0u32);
    if at == 0 { return; }
    *f += 1;
    if *f != at { return; }
    let Ok((car, cgt)) = bots.get_single() else { return };
    let inv = cgt.affine().inverse();
    let mut out = String::new();
    let mut base = 1usize;
    for (pe, part, parent) in &parts {
        if parent.get() != car || !part.kind.is_sheet_metal() { continue; }
        for e in children.iter_descendants(pe) {
            let Ok((m3, gt)) = mq.get(e) else { continue };
            let Some(mesh) = meshes.get(&m3.0) else { continue };
            let Some(bevy::render::mesh::VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { continue };
            let cols = match mesh.attribute(Mesh::ATTRIBUTE_COLOR) { Some(bevy::render::mesh::VertexAttributeValues::Float32x4(c)) => c.clone(), _ => vec![[0.5,0.5,0.5,1.0]; pos.len()] };
            out += &format!("o {:?}\n", part.kind);
            for (p, c) in pos.iter().zip(&cols) {
                let w = inv.transform_point3(gt.transform_point(Vec3::from(*p)));
                out += &format!("v {} {} {} {} {} {}\n", w.x, w.y, w.z, c[0], c[1], c[2]);
            }
            let idx: Vec<usize> = mesh.indices().map(|i| i.iter().collect()).unwrap_or_default();
            for t in idx.chunks(3) { if t.len()==3 { out += &format!("f {} {} {}\n", t[0]+base, t[1]+base, t[2]+base); } }
            base += pos.len();
        }
    }
    std::fs::write(std::env::var("SIM_DUMP_FILE").unwrap_or("target/banc/dump.obj".into()), out).ok();
    println!("DUMPED");
}

fn sim_rfx(q: Query<&ShortLived>, t: Res<crate::fx::smoke_field::SmokeField>, r: Query<(&RocketVisual, &Transform)>, mut f: Local<u32>) {
    if env_or("SIM_SCENARIO", "race".to_string()) != "rocketfx" { return; }
    *f += 1;
    if *f % 5 == 0 && *f > 290 && *f < 700 {
        let rv: Vec<String> = r.iter().map(|(v, tf)| format!("{}:{:.1},{:.1},{:.1}", v.style, tf.translation.x, tf.translation.y, tf.translation.z)).collect();
        println!("f{} CHIPS {} TRAIL {} R {:?}", *f, q.iter().count(), t.brick_count(), rv);
    }
}

fn sim_state(screen: Res<State<AppState>>, outcome: Res<MatchOutcome>, debris: Query<&Transform, With<Debris>>, ground: Res<Ground>, mut f: Local<u32>) {
    *f += 1;
    if screen.is_changed() { println!("f{} ETAT {:?} gagné={}", *f, screen.get(), outcome.won); }
    if *f % 600 == 0 {
        let on_truck = debris.iter().filter(|t| ground.obstacles.iter().any(|o| o.top_at(t.translation.x, t.translation.z).is_some_and(|top| t.translation.y > top - 0.3))).count();
        println!("f{} DEBRIS total={} sur_camion={}", *f, debris.iter().count(), on_truck);
    }
}

fn sim_debris_truck(mut commands: Commands, fx: Res<FxAssets>, ground: Res<Ground>, debris: Query<&Transform, With<Debris>>, mut f: Local<u32>) {
    if env_or("SIM_SCENARIO", "race".to_string()) != "debris" { return; }
    *f += 1;
    let Some(o) = ground.obstacles.first() else { return };
    if *f == 300 {
        for k in 0..40 {
            let u = TRUCK_RAMP_LEN + (k % 10) as f32 * 0.9;
            let v = ((k / 10) as f32 - 1.5) * 0.4;
            let p = o.anchor + o.forward() * u + o.right() * v;
            let y = o.top_at(p.x, p.y).unwrap_or(0.0) + 1.5;
            commands.spawn((Mesh3d(fx.voxel_mesh.clone()), Transform::from_xyz(p.x, y, p.y), Debris { vel: Vec3::ZERO, ang_vel: Vec3::ZERO, age: 0.0, half_h: 0.07, resting: false }));
        }
        println!("DEBRIS lâchés sur le plateau");
    }
    if *f == 300 + 240 || *f == 300 + 900 {
        let mut inside = 0; let mut ys = Vec::new();
        for t in &debris {
            let (u, v) = o.local(t.translation.x, t.translation.z);
            let (u0, u1) = o.segments.iter().fold((f32::MAX, f32::MIN), |(a, b), s| (a.min(s.u_start), b.max(s.u_end)));
            if u >= u0 && u <= u1 && v.abs() <= o.half_width { inside += 1; }
            ys.push(t.translation.y - ground.terrain.height(t.translation.x, t.translation.z));
        }
        let maxy = ys.iter().cloned().fold(0.0_f32, f32::max);
        println!("f{} DEBRIS n={} dans_emprise={} hauteur_max_au_dessus_sol={:.2}", *f, debris.iter().count(), inside, maxy);
    }
}

fn sim_bounds(mut commands: Commands, fx: Res<FxAssets>, ground: Res<Ground>, q: Query<&Transform, With<Debris>>, mut f: Local<u32>) {
    if env_or("SIM_SCENARIO", "race".to_string()) != "bounds" { return; }
    *f += 1;
    if *f == 200 {
        for k in 0..60 {
            let a = k as f32 * 0.1;
            let r = if k % 2 == 0 { OUTER_R - 0.5 } else { INNER_R + 0.5 };
            let out = if k % 2 == 0 { 1.0 } else { -1.0 };
            let p = Vec3::new(a.cos() * r, if k % 3 == 0 { -3.0 } else { 1.0 }, a.sin() * r);
            let vel = Vec3::new(a.cos(), 0.3, a.sin()) * out * 40.0 + Vec3::Y * if k % 5 == 0 { -30.0 } else { 0.0 };
            commands.spawn((Mesh3d(fx.voxel_mesh.clone()), Transform::from_translation(p), Debris { vel, ang_vel: Vec3::ZERO, age: 0.0, half_h: 0.075, resting: false }));
        }
    }
    if *f == 202 || *f == 260 || *f == 500 {
        let bad = q.iter().filter(|t| { let r = t.translation.xz().length(); r < INNER_R || r > OUTER_R || t.translation.y < ground.terrain.height(t.translation.x, t.translation.z) - 0.02 }).count();
        println!("f{} BOUNDS n={} hors_zone={}", *f, q.iter().count(), bad);
    }
}

fn sim_reverse(
    mut q: Query<(&mut Transform, &mut VehicleBody, &mut DrivenCar, &mut CarSteer, &CarModel), With<LocalCar>>,
    ground: Res<Ground>,
    mut f: Local<u32>,
    mut last: Local<Vec<(f32, f32)>>,
) {
    if env_or("SIM_SCENARIO", "race".to_string()) != "reverse" { return; }
    *f += 1;
    let Ok((mut tf, mut body, _d, _s, model)) = q.get_single_mut() else { return };
    let Some(o) = ground.obstacles.first() else { return };
    let v0: f32 = env_or("SIM_V", 0.0f32);
    let yaw_off: f32 = env_or("SIM_YAW", 0.0f32);
    if *f == 150 {
        let u = TRUCK_RAMP_LEN + TRUCK_BED_LEN * env_or("SIM_UFRAC", 0.55f32);
        let p = o.anchor + o.forward() * u + o.right() * v0;
        let y = o.top_at(p.x, p.y).unwrap_or(0.0) + 0.3;
        body.place(&mut tf, Vec3::new(p.x, y, p.y), o.yaw + yaw_off);
        // emportée par le camion
        body.vel = Vec3::new(-p.y, 0.0, p.x) * o.angular_velocity;
        body.ang_vel = Vec3::Y * -o.angular_velocity;
        println!("PLACÉE sur le plateau u={u:.2} v={v0:.2} modèle={}", model.0);
    }
    if *f > 150 && *f % 6 == 0 && *f < 150 + 60 * 8 {
        let (u, v) = o.local(tf.translation.x, tf.translation.z);
        let gh = ground.terrain.height(tf.translation.x, tf.translation.z);
        println!("f{} REV u={:.2} v={:.2} y-sol={:.2} speed={:.2} pitch={:.2} modes={:?}", *f, u, v, tf.translation.y - gh, body.speed, (body.rot * Vec3::NEG_Z).y, body.contact_modes);
        last.push((u, body.speed));
    }
}

fn sim_voxrule(
    bots: Query<(Entity, &Health), With<Bot>>,
    loose: Query<&LooseVoxel>,
    trailing: Query<&LooseVoxel, With<Trailing>>,
    mut f: Local<u32>,
) {
    if env_or("SIM_VOXLOG", 0u8) == 0 { return; }
    *f += 1;
    if *f % 60 != 0 { return; }
    for (e, h) in &bots {
        let all = loose.iter().filter(|l| l.owner == e).count();
        let bag = trailing.iter().filter(|l| l.owner == e).count();
        println!("f{} VOX hp={} perdus={} voxels_au_sol+sac={} sac={} credit={:.1} soins={}", *f, h.hp, h.voxels_lost, all, bag, h.heal_credit, h.healing);
    }
}

fn sim_truckev(
    mut ev: ResMut<TruckEvent>,
    crates: Query<&Transform, With<TowCrate>>,
    smoke: Res<crate::fx::smoke_field::SmokeField>,
    net: Res<Net>,
    ground: Res<Ground>,
    bots: Query<(&Transform, &Health), With<Bot>>,
    me: Query<(&Transform, &Health), With<LocalCar>>,
    mud: Query<(), With<MudBlob>>,
    cables: Query<&Transform, With<TowCable>>,
    mut worst: Local<f32>,
    mut f: Local<u32>,
) {
    if env_or("SIM_TRUCKEV", 0u8) == 0 { return; }
    if *f == 0 { *worst = 9.0; }
    for t in &cables {
        if t.translation == Vec3::ZERO { continue; }
        let dir = t.rotation * Vec3::Y;
        let l = t.scale.y;
        for i in 0..=10 {
            let p = t.translation + dir * l * (i as f32 / 10.0 - 0.5);
            let gap = p.y - ground.terrain.height(p.x, p.z);
            if gap < *worst { *worst = gap; }
        }
    }
    *f += 1;
    if *f == 100 { ev.count = env_or("SIM_EVCOUNT", 0u32); }
    if *f % env_or("SIM_EVEVERY", 60u32) != 0 { return; }
    let obs = ground.obstacles.first();
    let c = crates.get_single().ok().map(|t| {
        let d = obs.map_or(0.0, |o| { let h = o.anchor; (t.translation.xz() - h).length() });
        let up = t.rotation * Vec3::Y;
        let flat = [Vec3::X, Vec3::Y, Vec3::Z].iter().map(|a| (t.rotation * *a).y.abs()).fold(0.0f32, f32::max);
        let bump = ground.terrain.heights.iter().zip(&ground.terrain.original).map(|(h, o)| h - o).fold(0.0f32, f32::max);
        format!("caisse=({:.1},{:.1},{:.1}) dist_camion={:.1} haut=({:.2},{:.2},{:.2}) bosse_max={:.2} plat={:.2}", t.translation.x, t.translation.y, t.translation.z, d, up.x, up.y, up.z, bump, flat)
    });
    let b = bots.iter().next().map(|(t, h)| (t.translation.xz(), h.hp));
    let m = me.get_single().ok().map(|(t, h)| (t.translation.xz(), h.hp));
    if *f % 300 == 0 { println!("f{} CABLE pire_ecart_sol={:.3} morceaux={}", *f, *worst, cables.iter().count()); *worst = 9.0; }
    println!("f{} EV {:?} reste={:.0} prochain={:.0} {} fumee={} huile={} boue={} pnj={:?} moi={:?}", *f, ev.active, ev.time_left, ev.next_in, c.unwrap_or_default(), smoke.brick_count(), net.oil.len(), mud.iter().count(), b, m);
}

fn sim_station(
    mut me: Query<(&mut Transform, &mut VehicleBody, &Health), (With<LocalCar>, Without<Bot>)>,
    ground: Res<Ground>,
    active: Res<ActiveCircuit>,
    mut f: Local<u32>,
    mut parked: EventReader<CarParked>,
    mut left: EventReader<CarLeftStation>,
) {
    if env_or("SIM_SCENARIO", "race".to_string()) != "station" { return; }
    *f += 1;
    for p in parked.read() { println!("f{} GARE slot={} station={}", *f, p.slot, p.station); }
    for p in left.read() { println!("f{} PARTI slot={} station={}", *f, p.slot, p.station); }
    let Ok((mut tf, mut body, hp)) = me.get_single_mut() else { return };
    let Some(s) = active.data.stations.first().cloned() else { return };
    let yaw_car = |dir: Vec2| (-dir.x).atan2(-dir.y);
    let (ea, _) = s.axes();
    let lay = layout();
    // 1) garé de travers, à cheval sur deux places
    if *f == 200 {
        let p = s.world(0.0, 3.0);
        println!("station sur la piste={} sol station={:.2} sol piste={:.2}", station_on_track(&lay, &s), ground_height_at(&ground, p.x, p.y), ground.terrain.height(p.x, p.y));
        body.place(&mut tf, Vec3::new(p.x, ground_height_at(&ground, p.x, p.y) + 0.5, p.y), yaw_car(ea) + 0.4);
    }
    // 2) on repart en avançant, puis droit dans une pompe (de côté)
    if *f == 400 {
        let p = s.world(2.75, 4.5);
        let (_, eb) = s.axes();
        body.place(&mut tf, Vec3::new(p.x, ground_height_at(&ground, p.x, p.y) + 0.5, p.y), yaw_car(-eb));
        body.vel = Vec3::new(-eb.x, 0.0, -eb.y) * 8.0;
        println!("f{} vers la pompe à 8 m/s, PV {}", *f, hp.hp);
    }
    // 3) entrée par la rampe à 15 m/s dans le sens de circulation
    if *f == 600 {
        let p = s.world(-12.0, -6.0);
        body.place(&mut tf, Vec3::new(p.x, ground_height_at(&ground, p.x, p.y) + 0.5, p.y), yaw_car(ea));
        body.vel = Vec3::new(ea.x, 0.0, ea.y) * 15.0;
        println!("f{} par la rampe à 15 m/s, PV {}", *f, hp.hp);
    }
    if (200..900).contains(&*f) && (*f % 20 == 0 || (600..616).contains(&*f)) {
        let p = tf.translation;
        let (a, b) = s.local(p.xz());
        println!("f{} a={:.1} b={:.1} y-sol={:.2} sol={:.2} v={:.1} PV {}", *f, a, b, p.y - ground.terrain.height(p.x, p.z), ground_height_at(&ground, p.x, p.z), body.vel.xz().length(), hp.hp);
    }
}

/// Essais du booster au sol (`SIM_SCENARIO=booster`, `SIM_BOOSTER=...`) : de
/// face, de travers, à l'envers, en l'air au-dessus ; et l'objet booster au
/// même endroit, pour comparer les vitesses
fn sim_booster(
    mut me: Query<(&mut Transform, &mut VehicleBody, &mut Health, &mut ActiveEffects), (With<LocalCar>, Without<Bot>)>,
    ground: Res<Ground>,
    active: Res<ActiveCircuit>,
    mut halos: Query<&mut BoostPadHalo>,
    mut f: Local<u32>,
    mut m: Local<[f32; 9]>,
) {
    if env_or("SIM_SCENARIO", "race".to_string()) != "booster" { return; }
    let Some(b) = active.data.boosters.first().cloned() else { return };
    let l = b.size().0;
    // (nom, vitesse, cap par rapport aux flèches, départ u, v, hauteur, objet)
    let cases: [(&str, f32, f32, f32, f32, f32, bool); 10] = [
        ("à côté", 15.0, 0.0, -l * 0.5 - 4.0, 9.0, 0.05, false),
        ("objet booster", 15.0, 0.0, -l * 0.5, 9.0, 0.05, true),
        ("face 15 m/s", 15.0, 0.0, -l * 0.5 - 4.0, 0.0, 0.05, false),
        ("face 30 m/s", 30.0, 0.0, -l * 0.5 - 6.0, 0.0, 0.05, false),
        ("arrêté dessus", 0.0, 0.0, 0.0, 0.0, 0.05, false),
        ("biais 40°", 15.0, 40.0, 0.0, 0.0, 0.05, false),
        ("travers 90°", 10.0, 90.0, 0.0, 0.0, 0.05, false),
        ("à l'envers", 10.0, 180.0, l * 0.5 + 3.0, 0.0, 0.05, false),
        ("recule à contresens", -6.0, 0.0, l * 0.5 + 1.0, 0.0, 0.05, false),
        ("au-dessus en l'air", 25.0, 0.0, -l * 0.5 - 2.0, 0.0, 3.0, false),
    ];
    *f += 1;
    const SPAN: u32 = 110;
    if *f < 200 { return; }
    let (case, step) = (((*f - 200) / SPAN) as usize, (*f - 200) % SPAN);
    let Some((name, v, turn, u0, v0, up, item)) = cases.get(case).copied() else { return };
    let Ok((mut tf, mut body, mut hp, mut eff)) = me.get_single_mut() else { return };
    if step == 0 {
        hp.hp = 100;
        *eff = ActiveEffects::default();
        let yaw = b.yaw.to_radians() + f32::to_radians(turn);
        let p = b.world(u0, v0);
        body.place(&mut tf, Vec3::new(p.x, ground_height_at(&ground, p.x, p.y) + up, p.y), yaw);
        body.vel = Vec3::new(-yaw.sin(), 0.0, -yaw.cos()) * v;
        if item { eff.boost = Some(Timer::from_seconds(BOOST_DURATION.get(), TimerMode::Once)); }
        *m = [0.0; 9];
        // (rien ne reste de l'essai précédent)
        for mut h in &mut halos {
            h.heat.fill(0.0);
            h.last.clear();
        }
        return;
    }
    // le halo : éclat le plus fort, et plus grand écart entre son point le plus
    // vif et la voiture (tant qu'elle est entre les deux bouts)
    if let Some(h) = halos.iter().next() {
        let (k, top) = h.heat.iter().copied().enumerate().fold((0, 0.0), |a, x| if x.1 > a.1 { x } else { a });
        m[6] = m[6].max(top);
        if body.vel.xz().dot(b.axes().0) < -0.3 { m[8] = m[8].max(top); }
        let u = b.local(tf.translation.xz()).0;
        if top > 0.5 && u.abs() < l * 0.5 {
            m[7] = m[7].max(((k as f32 / 31.0 - 0.5) * l - u).abs());
        }
    }
    let dir = b.axes().0;
    let along = body.vel.xz().dot(dir);
    if eff.on_pad { m[0] += 1.0; m[4] = m[4].max(body.vel.y.abs()); }
    if step == 30 { m[1] = along; }
    if step == 60 { m[2] = along; }
    if step == 100 { m[3] = along; }
    if eff.boost.is_some() { m[5] += 1.0; }
    if step == SPAN - 1 {
        println!("BOOSTER {name:<19} sur la plaque {:>3} images, boost {:>3} images | vitesse dans le sens des flèches à 0,5 s {:>5.1}, 1 s {:>5.1}, 1,7 s {:>5.1} | secousse {:.2} PV {} | halo {:.2} ({:.2} à contresens), écart {:.2} m", m[0], m[5], m[1], m[2], m[3], m[4], hp.hp, m[6], m[8], m[7]);
    }
}

/// Essais du tremplin (`SIM_TREMPLIN="longueur,largeur,hauteur"`) : de face à
/// plusieurs vitesses, puis de côté et par l'arrière. Une ligne par essai.
/// `ecart` : hauteur de la voiture au-dessus de la planche pendant la montée
/// (une marche se verrait : grand écart entre mini et maxi) ; `secousse` :
/// plus forte variation de vitesse verticale d'une image à l'autre.
fn sim_tremplin(
    mut me: Query<(&mut Transform, &mut VehicleBody, &mut Health, &CarModel), (With<LocalCar>, Without<Bot>)>,
    ground: Res<Ground>,
    active: Res<ActiveCircuit>,
    mut f: Local<u32>,
    mut m: Local<[f32; 9]>,
) {
    if env_or("SIM_SCENARIO", "race".to_string()) != "tremplin" { return; }
    // (vitesse, cap par rapport à la montée en degrés, départ u, départ v)
    let Some(t) = active.data.tremplins.first().cloned() else { return };
    let (l, w, h) = t.size();
    let cases: [(&str, f32, f32, f32, f32); 12] = [
        ("face 4 m/s", 4.0, 0.0, -l * 0.5 - 4.0, 0.0),
        ("face 12 m/s", 12.0, 0.0, -l * 0.5 - 6.0, 0.0),
        ("face 20 m/s", 20.0, 0.0, -l * 0.5 - 8.0, 0.0),
        ("face 30 m/s", 30.0, 0.0, -l * 0.5 - 8.0, 0.0),
        ("face 40 m/s", 40.0, 0.0, -l * 0.5 - 8.0, 0.0),
        ("biais 20 m/s", 20.0, 15.0, -l * 0.5 - 8.0, 1.6),
        ("bord 15 m/s", 15.0, 0.0, -l * 0.5 - 6.0, w * 0.5),
        ("cote bas 10 m/s", 10.0, 90.0, -l * 0.35, w * 0.5 + 6.0),
        ("cote haut 10 m/s", 10.0, 90.0, l * 0.35, w * 0.5 + 6.0),
        ("cote haut 30 m/s", 30.0, 90.0, l * 0.35, w * 0.5 + 6.0),
        ("arriere 10 m/s", 10.0, 180.0, l * 0.5 + 6.0, 0.0),
        ("arriere 30 m/s", 30.0, 180.0, l * 0.5 + 6.0, 0.0),
    ];
    *f += 1;
    const SPAN: u32 = 150;
    if *f < 200 { return; }
    let (case, step) = (((*f - 200) / SPAN) as usize, (*f - 200) % SPAN);
    let Some((name, v, turn, u0, v0)) = cases.get(case).copied() else { return };
    let Ok((mut tf, mut body, mut hp, model)) = me.get_single_mut() else { return };
    let yaw = t.yaw.to_radians() + turn.to_radians();
    let dir = Vec2::new(-yaw.sin(), -yaw.cos());
    if step == 0 {
        hp.hp = 100;
        let p = t.world(u0, v0);
        body.place(&mut tf, Vec3::new(p.x, ground_height_at(&ground, p.x, p.y) + 0.05, p.y), yaw);
        body.vel = Vec3::new(dir.x, 0.0, dir.y) * v;
        *m = [f32::MAX, f32::MIN, 0.0, f32::MAX, 0.0, 0.0, 0.0, 0.0, 0.0];
        return;
    }
    let p = tf.translation;
    let (u, side) = t.local(p.xz());
    let deck = ground.obstacles.iter().skip(1).find_map(|o| o.top_at(p.x, p.z));
    let base = ground.terrain.height(p.x, p.z);
    if let Some(d) = deck.filter(|_| turn == 0.0 && u > -l * 0.5 + 2.5 && u < l * 0.5 - 2.0) {
        m[0] = m[0].min(p.y - d);
        m[1] = m[1].max(p.y - d);
        // secousse : seulement une fois les 4 roues sur la pente
        if m[7] > 0.0 { m[2] = m[2].max((body.vel.y - m[6]).abs()); }
        m[7] = 1.0;
        m[3] = m[3].min(body.vel.xz().length());
    }
    // coins de la caisse enfoncés dans le tremplin (sous la planche)
    for (c, half, wheel) in car_dims(model.0).collision_boxes() {
        if wheel { continue; }
        for q in Obb::from_local(tf.translation, tf.rotation, c, half).vertices() {
            let (qu, qv) = t.local(q.xz());
            if qu.abs() < l * 0.5 && qv.abs() < w * 0.5 {
                let into = ((qu / l + 0.5) * h + base - q.y).min(l * 0.5 - qu.abs()).min(w * 0.5 - qv.abs());
                m[8] = m[8].max(into);
            }
        }
    }
    m[4] = m[4].max(p.y - base);
    m[5] = m[5].max(1.0 - (tf.rotation * Vec3::Y).y);
    m[6] = body.vel.y;
    if env_or("SIM_DETAIL", 99usize) == case && step < 60 {
        println!("  {step} u={u:.2} v={side:.2} y={:.3} ecart={:.3} vy={:.2} vit={:.1}", p.y - base, deck.map_or(0.0, |d| p.y - d), body.vel.y, body.vel.xz().length());
    }
    if step == SPAN - 1 {
        let climb = if m[1] > f32::MIN { format!("ecart {:.3}..{:.3} secousse {:.2} vitesse mini {:.1}", m[0], m[1], m[2], m[3]) } else { "n'est pas monté".into() };
        println!("TREMPLIN {name:<17} {climb} | haut max {:.2} penche {:.0}° enfonce {:.2} fin u={u:.1} v={side:.1} PV {}{}", m[4], (1.0 - m[5]).clamp(-1.0, 1.0).acos().to_degrees(), m[8], hp.hp, if body.flipped { " RETOURNÉ" } else { "" });
    }
}

/// Chocs contre un objet importé (`SIM_SCENARIO=objet` avec `SIM_OBJETS`) :
/// `enfonce` : de combien (m) un coin de la caisse est entré dedans au pire ;
/// `traverse` : la voiture est ressortie de l'autre côté
fn sim_solid(
    mut me: Query<(&mut Transform, &mut VehicleBody, &mut Health, &CarModel), (With<LocalCar>, Without<Bot>)>,
    ground: Res<Ground>,
    mut f: Local<u32>,
    mut m: Local<[f32; 4]>,
) {
    if env_or("SIM_SCENARIO", "race".to_string()) != "objet" { return; }
    let lay = layout();
    let Some(s) = lay.solids.first().copied() else { return };
    // (vitesse, d'où l'on vient autour de l'objet, décalage, cap en plus)
    let cases: [(&str, f32, f32, f32, f32); 9] = [
        ("face 5 m/s", 5.0, 0.0, 0.0, 0.0),
        ("face 15 m/s", 15.0, 0.0, 0.0, 0.0),
        ("face 30 m/s", 30.0, 0.0, 0.0, 0.0),
        ("face 45 m/s", 45.0, 0.0, 0.0, 0.0),
        ("coin 20 m/s", 20.0, 0.0, 1.0, 0.0),
        ("biais 25 m/s", 25.0, 45.0, 0.0, 0.0),
        ("cote 25 m/s", 25.0, 90.0, 0.0, 0.0),
        ("en travers 20 m/s", 20.0, 0.0, 0.0, 90.0),
        ("arriere 15 m/s", 15.0, 180.0, 0.0, 180.0),
    ];
    *f += 1;
    const SPAN: u32 = 120;
    if *f < 200 { return; }
    let (case, step) = (((*f - 200) / SPAN) as usize, (*f - 200) % SPAN);
    let Some((name, v, from, off, turn)) = cases.get(case).copied() else { return };
    let Ok((mut tf, mut body, mut hp, model)) = me.get_single_mut() else { return };
    let yaw = s.yaw + from.to_radians();
    let dir = Vec2::new(-yaw.sin(), -yaw.cos());
    let side = Vec2::new(yaw.cos(), -yaw.sin());
    if step == 0 {
        hp.hp = 100;
        let p = s.center - dir * (s.half.length() + 5.0) + side * (off * s.half.y);
        body.place(&mut tf, Vec3::new(p.x, ground_height_at(&ground, p.x, p.y) + 0.05, p.y), yaw + turn.to_radians());
        body.vel = Vec3::new(dir.x, 0.0, dir.y) * v;
        *m = [0.0; 4];
        return;
    }
    let base = prop_height(&lay, s.foot);
    for (c, half, wheel) in car_dims(model.0).collision_boxes() {
        if wheel { continue; }
        for q in Obb::from_local(tf.translation, tf.rotation, c, half).vertices() {
            if q.y > base + s.bottom && q.y < base + s.top {
                m[0] = m[0].max((-s.distance(q.xz())).min(base + s.top - q.y));
            }
        }
    }
    m[1] = m[1].max((tf.translation.xz() - s.center).dot(dir));
    m[2] = m[2].max(tf.translation.y - base);
    if step == SPAN - 1 {
        let through = m[1] > s.half.length() + 1.0 && m[2] < s.top;
        println!("OBJET {name:<18} enfonce {:.2} m, haut max {:.2}, fin à {:.1} m du bord, PV {}{}{}", m[0], m[2], s.distance(tf.translation.xz()), hp.hp, if through { " (passé au-delà)" } else { "" }, if body.flipped { " RETOURNÉ" } else { "" });
    }
}

/// Lame de chasse-neige (`SIM_SCENARIO=lame`) : toutes les 6 s, notre voiture
/// est posée devant le camion, chaque fois autrement ; son vol est mesuré.
/// Borne (`SIM_SCENARIO=essence`) : l'arrêt et le départ du camion.
fn sim_truck_specials(
    truck: Query<&Truck>,
    mut me: Query<(&mut Transform, &mut VehicleBody, &mut Health, &mut Lives), With<LocalCar>>,
    ground: Res<Ground>,
    mut ev: ResMut<TruckEvent>,
    mut f: Local<u32>,
    // (plus haut, PV au départ, plus en arrière, passage le plus bas)
    mut m: Local<(f32, i32, f32, f32)>,
) {
    let what = env_or("SIM_SCENARIO", "race".to_string());
    if what != "lame" && what != "essence" { return; }
    *f += 1;
    let (Ok(truck), Some(obs), Ok((mut tf, mut body, mut hp, mut lives))) = (truck.get_single(), ground.obstacles.first(), me.get_single_mut()) else { return };
    if what == "essence" {
        if *f == 60 { ev.forced = Some(TruckEventKind::Essence); }
        if *f % 30 == 0 || (*f > 60 && *f < 200 && *f % 6 == 0) {
            println!("f{} {:?} reste={:.1} vitesse={:.2} place={:.2} arret={:?} gare={} borne={:.2} obstacles={}", *f, ev.active, ev.time_left, truck.speed, truck.angle * mid_r(), ev.pump.map(|p| p.0 * mid_r()), ev.parked, ev.pump_out(), ground.obstacles.len());
        }
        return;
    }
    if ev.active.is_none() { ev.forced = Some(TruckEventKind::Double); }
    if *f < 120 { return; }
    let (turn, t) = ((*f - 120) / 360, (*f - 120) % 360);
    let (u, v) = obs.local(tf.translation.x, tf.translation.z);
    if t == 0 {
        // à l'arrêt en long, en travers, de face, sur le bord, puis en fuite
        let (yaw, aside, speed) = [(0.0, 0.0, 0.0), (FRAC_PI_2, 0.4, 0.0), (PI, -0.6, 8.0), (0.3, 1.7, 0.0), (0.0, 0.0, 26.0)][turn as usize % 5];
        // (là où la lame passera dans une seconde)
        let (anchor, face, fwd, _) = truck_pose(truck.angle + truck.speed / layout().truck_r);
        let p = anchor + fwd * 15.0 + Vec2::new(-fwd.y, fwd.x) * aside;
        (hp.hp, hp.dead, hp.immune, lives.0) = (100, false, 0.0, 3);
        body.place(&mut tf, Vec3::new(p.x, ground_height_at(&ground, p.x, p.y) + 0.05, p.y), face + yaw);
        body.vel = body.forward() * speed;
        *m = (0.0, 100, 99.0, 99.0);
        return;
    }
    let above = tf.translation.y - obs.base_y - obs.slope * u;
    if v.abs() < 6.0 { m.0 = m.0.max(above); }
    m.2 = m.2.min(u);
    if (0.0..11.4).contains(&u) && v.abs() < 3.0 { m.3 = m.3.min(above); }
    if env_or("SIM_DETAIL", 0u8) == 1 && t % 4 == 0 && t < 240 {
        println!("  t{t} u={u:.1} v={v:.1} haut={above:.2} vit={:.1?} camion={:.1} PV {}", body.vel, truck.speed, hp.hp);
    }
    if t == 359 {
        println!("LAME essai {} : plus haut {:.1} m, au-dessus du camion au plus bas {:.1} m, derriere {:.1} m, PV {} -> {}", turn % 5, m.0, m.3, m.2, m.1, hp.hp);
    }
}

/// Emotes en course (`SIM_SCENARIO=emotes`, `SIM_PMODEL`) : notre voiture roule,
/// puis joue les quatre à la suite, une toutes les 8 s. Écrit combien elle s'est
/// déplacée depuis qu'elle est arrêtée, combien elle a tourné et ses PV perdus.
fn sim_emotes(
    (mut f, time): (Local<u32>, Res<Time>),
    (mut garage, mut touch): (ResMut<Garage>, ResMut<TouchState>),
    mut me: Query<(&mut VehicleControls, &VehicleBody, &CarModel, &Health, &EmoteFx, Option<&Emoting>), With<LocalCar>>,
    mut seen: Local<(Vec2, f32, f32, i32, u32)>,
) {
    if env_or("SIM_SCENARIO", "race".to_string()) != "emotes" { return; }
    let Ok((mut c, body, model, health, fx, playing)) = me.get_single_mut() else { return };
    *f += 1;
    let (turn, at) = (*f / 480, *f % 480);
    if turn == 0 { return; }
    let kind = (turn - 1) % EMOTES.len() as u32;
    *c = VehicleControls { throttle: at < 90, ..default() };
    if at == 100 {
        garage.emotes = EMOTES.iter().map(|e| e.id.to_string()).collect();
        garage.emote = EMOTES[kind as usize].id.into();
        touch.emote = true;
        *seen = (Vec2::ZERO, 0.0, 0.0, health.hp, 0);
    }
    if playing.is_some_and(|p| p.set) {
        seen.0 += body.vel.xz() * time.delta_secs();
        seen.1 = seen.1.max(seen.0.length());
        seen.2 += body.ang_vel.y * time.delta_secs();
        seen.4 += (fx.wire() > 0) as u32;
    }
    if at == 479 {
        println!("EMOTES {} {} : au plus {:.2} m, tour {:.0} degrés, {} PV perdus, vue des autres {} images, encore en cours {}", car_def(model.0).id, EMOTES[kind as usize].id, seen.1, seen.2.to_degrees(), seen.3 - health.hp, seen.4, playing.is_some());
    }
}

/// Montée sur le camion en marche (`SIM_SCENARIO=montee`, `SIM_PMODEL`) : la
/// voiture arrive derrière lui, plus ou moins bien alignée sur les planches et
/// plus ou moins vite, et garde sa ligne. Une ligne par vitesse, puis le total.
fn sim_climb(
    mut me: Query<(&mut Transform, &mut VehicleBody, &mut Health, &CarModel, &mut VehicleControls), With<LocalCar>>,
    ground: Res<Ground>,
    mut ev: ResMut<TruckEvent>,
    mut f: Local<u32>,
    // réussite et temps de chaque essai
    mut done: Local<Vec<Option<f32>>>,
    mut exit: EventWriter<AppExit>,
) {
    if env_or("SIM_SCENARIO", "race".to_string()) != "montee" { return; }
    const ASIDE: [f32; 9] = [-0.6, -0.45, -0.3, -0.15, 0.0, 0.15, 0.3, 0.45, 0.6];
    const FASTER: [f32; 4] = [2.0, 4.0, 7.0, 11.0];
    const SPAN: u32 = 330;
    *f += 1;
    ev.next_in = 100.0;
    let (Ok((mut tf, mut body, mut hp, model, mut c)), Some(o)) = (me.get_single_mut(), ground.obstacles.first()) else { return };
    if *f < 200 { return; }
    let (case, step) = (((*f - 200) / SPAN) as usize, (*f - 200) % SPAN);
    if case >= ASIDE.len() * FASTER.len() {
        let name = car_def(model.0).name;
        for (k, v) in FASTER.iter().enumerate() {
            let line: Vec<String> = done[k * ASIDE.len()..][..ASIDE.len()].iter().map(|t| t.map_or("  - ".into(), |t| format!("{t:4.1}"))).collect();
            println!("MONTEE {name:<9} +{v:>4.1} m/s : {}", line.join(" "));
        }
        println!("MONTEE {name:<9} réussies {} sur {}", done.iter().flatten().count(), done.len());
        exit.send(AppExit::Success);
        return;
    }
    let (aside, faster) = (ASIDE[case % ASIDE.len()], FASTER[case / ASIDE.len()]);
    let (fwd, right) = (o.forward(), o.right());
    if step == 0 {
        done.push(None);
        (hp.hp, hp.dead) = (100, false);
        let p = o.anchor - fwd * 7.0 + right * aside;
        body.place(&mut tf, Vec3::new(p.x, ground_height_at(&ground, p.x, p.y) + 0.05, p.y), o.yaw);
        let v = o.velocity_at(p.x, p.y) + fwd * faster;
        body.vel = Vec3::new(v.x, 0.0, v.y);
        return;
    }
    let (u, v) = o.local(tf.translation.x, tf.translation.z);
    let slip = (body.vel.xz() - o.velocity_at(tf.translation.x, tf.translation.z)).dot(fwd);
    let off = signed_angle(fwd, body.forward().xz().normalize_or_zero());
    // un joueur correct : il garde sa ligne et sa vitesse d'approche
    c.steer = ((v - aside) * 0.6 - off * 2.5).clamp(-1.0, 1.0);
    c.throttle = slip < faster && done[case].is_none();
    c.handbrake = done[case].is_some();
    if env_or("SIM_DETAIL", 99usize) == case && step % 6 == 0 {
        println!("  {step} u={u:.2} v={v:.2} y={:.2} écart de vitesse={slip:.1} cap={off:.2}", tf.translation.y - o.base_y);
    }
    let high = tf.translation.y - o.base_y - o.slope * u;
    if done[case].is_none() && u > TRUCK_RAMP_LEN + 1.5 && high > TRUCK_BED_HEIGHT - 0.3 {
        done[case] = Some(step as f32 / 60.0);
    }
}

/// Le camion prend un tremplin (`SIM_SCENARIO=camionsaut`), avec ou sans la
/// voiture du joueur sur son plateau (`SIM_PASSAGER=1`)
fn sim_truck_jump(
    truck: Query<(&Transform, &Truck)>,
    mut me: Query<(&mut Transform, &mut VehicleBody, &Health), (With<LocalCar>, Without<Truck>)>,
    ground: Res<Ground>,
    mut f: Local<u32>,
    mut m: Local<[f32; 6]>,
) {
    if env_or("SIM_SCENARIO", "race".to_string()) != "camionsaut" { return; }
    *f += 1;
    let (Ok((tf, truck)), Some(obs), Ok((mut ctf, mut body, hp))) = (truck.get_single(), ground.obstacles.first(), me.get_single_mut()) else { return };
    let rider = env_or("SIM_PASSAGER", 0u8) == 1;
    let p = obs.anchor + obs.forward() * (TRUCK_RAMP_LEN + TRUCK_BED_LEN * 0.5);
    if rider && (*f == 121 || (*f > 121 && *f % 600 == 0)) {
        body.place(&mut ctf, Vec3::new(p.x, obs.top_at(p.x, p.y).unwrap_or(0.0) + 0.05, p.y), obs.yaw);
        let v = obs.velocity_at(p.x, p.y);
        body.vel = Vec3::new(v.x, 0.0, v.y);
    }
    if rider && env_or("SIM_DETAIL", 0u8) == 2 {
        let (u, v) = obs.local(ctf.translation.x, ctf.translation.z);
        let up = ctf.rotation * Vec3::Y;
        println!("  f{} u={u:.2} v={v:.2} h={:.2} droit={:.2} vit={:.1?} vy camion={:.1} PV {}", *f, ctf.translation.y - obs.base_y - obs.slope * u, up.y, body.vel, obs.base_vy, hp.hp);
    }
    let Some(j) = truck.jump else {
        if m[0] > 0.0 {
            let (u, v) = obs.local(ctf.translation.x, ctf.translation.z);
            println!("[{:6.2}s] SAUT du camion : {:.2} s, garde mini {:.2}, plus haut {:.2}, saccade {:.2} m/image, pente {:.0}..{:.0}°{}", *f as f32 / 60.0, m[0] / 60.0, m[1], m[2], m[3], m[4], m[5],
                if rider { format!(" | voiture u={u:.1} v={v:.1} h={:.2} PV {}", ctf.translation.y - obs.top_at(ctf.translation.x, ctf.translation.z).unwrap_or(0.0), hp.hp) } else { String::new() });
        }
        *m = [0.0, f32::MAX, 0.0, 0.0, 0.0, 0.0];
        return;
    };
    m[0] += 1.0;
    let decks = truck_decks(&layout(), obs.anchor);
    // garde au sol du dessous de la caisse AFFICHÉE (négatif : elle s'enfonce)
    let mut low = f32::MAX;
    for i in 0..=37 {
        let u = TRUCK_RAMP_LEN + i as f32 * 0.2;
        let bottom = if u < TRUCK_RAMP_LEN + TRUCK_BED_LEN { TRUCK_BED_BOTTOM } else { 0.0 };
        let w = tf.transform_point(Vec3::new(0.0, bottom, -u));
        low = low.min(w.y - ground.terrain.height(w.x, w.z).max(deck_height(&decks, w.xz()).unwrap_or(f32::MIN)));
    }
    let mid = tf.transform_point(Vec3::new(0.0, 0.0, -6.5));
    let deg = truck.slope.atan().to_degrees();
    m[1] = m[1].min(low);
    m[2] = m[2].max(mid.y);
    m[3] = m[3].max((obs.base_vy + obs.slope_rate * 6.5).abs() / 60.0);
    m[4] = m[4].min(deg);
    m[5] = m[5].max(deg);
    if env_or("SIM_DETAIL", 0u8) == 1 && *f < 1500 {
        println!("  f{} h={:.2?} v={:.2?} pente={deg:.1} garde={low:.2} rampes={:.2?} voiture-plateau={:.2} PV {}", *f, j.h, j.v, truck.ramp_angles, ctf.translation.y - obs.top_at(ctf.translation.x, ctf.translation.z).unwrap_or(0.0), hp.hp);
    }
}

fn sim_paint(
    mut me: Query<(&mut Transform, &mut VehicleBody, &Health), (With<LocalCar>, Without<Bot>)>,
    ground: Res<Ground>,
    mut f: Local<u32>,
) {
    if env_or("SIM_SCENARIO", "race".to_string()) != "paint" { return; }
    *f += 1;
    let Ok((mut tf, mut body, hp)) = me.get_single_mut() else { return };
    let start = |deg: f32, r: f32| { let a = deg.to_radians(); Vec2::new(r * a.cos(), r * a.sin()) };
    let launch = |tf: &mut Transform, body: &mut VehicleBody, p: Vec2, dir: Vec2, v: f32| {
        body.place(tf, Vec3::new(p.x, ground_height_at(&ground, p.x, p.y) + 0.4, p.y), (-dir.x).atan2(-dir.y));
        body.vel = Vec3::new(dir.x, 0.0, dir.y) * v;
    };
    let a250 = 250f32.to_radians();
    let a210 = 210f32.to_radians();
    if *f == 200 { launch(&mut tf, &mut body, start(250.0, 42.0), -Vec2::new(a250.cos(), a250.sin()), 10.0); println!("GOMME : vers l'intérieur à 250°"); }
    if *f == 400 { launch(&mut tf, &mut body, start(210.0, 44.0), Vec2::new(a210.cos(), a210.sin()), 10.0); println!("ROUTE : vers l'extérieur à 210°"); }
    if *f > 200 && *f % 10 == 0 && *f < 650 {
        let p = tf.translation.xz();
        let lay = layout();
        println!("f{} r={:.1} bord={:.2} zone={:?} v={:.1} PV {} sol={:.2}", *f, p.length(), lay.edge_distance(p), zone_at_point(p), body.vel.xz().length(), hp.hp, ground.terrain.height(p.x, p.y));
    }
}

fn sim_ram(
    mut me: Query<(&mut Transform, &mut VehicleBody, &mut ActiveEffects, &Health), (With<LocalCar>, Without<Bot>)>,
    mut bot: Query<(&mut Transform, &mut VehicleBody, &mut Health, &mut ActiveEffects), (With<Bot>, Without<LocalCar>)>,
    ground: Res<Ground>,
    mut f: Local<u32>,
    waves: Query<(), With<Shockwave>>,
    bubbles: Query<(), With<ShieldBubble>>,
    pops: Query<(), With<ShieldPop>>,
    mut game: ResMut<crate::teams::TeamGame>,
    bot_slot: Query<&DrivenCar, With<Bot>>,
) {
    if env_or("SIM_SCENARIO", "race".to_string()) != "ram" { return; }
    *f += 1;
    let (Ok((mut mtf, mut mb, mut me_eff, mh)), Ok((mut btf, mut bb, mut bh, mut b_eff))) = (me.get_single_mut(), bot.get_single_mut()) else { return };
    let a0: f32 = 2.4;
    let lateral: f32 = env_or("SIM_RAM_OFF", 0.0f32);
    if *f == 300 {
        let r = 40.0;
        let p = Vec3::new(r * a0.cos(), 0.0, r * a0.sin());
        let h = ground_height_at(&ground, p.x, p.z);
        bb.place(&mut btf, Vec3::new(p.x, h + 0.2, p.z), std::f32::consts::PI - a0);
        let a1 = a0 - 12.0 / r;
        let rb = r + lateral;
        let q = Vec3::new(rb * a1.cos(), 0.0, rb * a1.sin());
        let hq = ground_height_at(&ground, q.x, q.z);
        let dir = (Vec3::new(p.x, 0.0, p.z) - Vec3::new(q.x, 0.0, q.z)).normalize();
        let yaw = (-dir.x).atan2(-dir.z);
        mb.place(&mut mtf, Vec3::new(q.x, hq + 0.2, q.z), yaw);
        let speed: f32 = env_or("SIM_RAM_SPEED", 28.0f32);
        mb.vel = dir * speed;
        if env_or("SIM_RAM_BOOST", 1u32) == 1 {
            me_eff.boost = Some(Timer::from_seconds(3.0, TimerMode::Once));
        }
        // le PNJ fonce aussi vers nous (face à face), au boost ou non
        let bot_speed: f32 = env_or("SIM_RAM_BOT_SPEED", 0.0f32);
        if bot_speed > 0.0 {
            bb.place(&mut btf, Vec3::new(p.x, h + 0.2, p.z), yaw + std::f32::consts::PI);
            bb.vel = -dir * bot_speed;
            if env_or("SIM_RAM_BOT_BOOST", 0u32) == 1 {
                b_eff.boost = Some(Timer::from_seconds(3.0, TimerMode::Once));
            }
        }
        bh.hp = env_or("SIM_RAM_BOT_HP", bh.hp);
        bh.shield = env_or("SIM_RAM_BOT_SHIELD", 0.0f32);
        // SIM_RAM_BALLE=1 (mode foot) : la voiture percutée porte la balle
        if env_or("SIM_RAM_BALLE", 0u8) == 1 {
            game.ball = crate::teams::ball::Ball { phase: crate::teams::ball::BallPhase::Carried, holder: bot_slot.single().slot, ..default() };
        }
        println!("RAM départ : moi {} PV, pnj {} PV", mh.hp, bh.hp);
    }
    if (*f > 300 && *f < 400 && (*f % 4 == 0 || std::env::var("SIM_RAM_ALL").is_ok())) || (655..700).contains(&*f) {
        if env_or("SIM_RAM_BALLE", 0u8) == 1 && *f % 8 == 0 {
            println!("f{} BALLE {:?} porteur={:?}", *f, game.ball.phase, game.carrier());
        }
        println!("f{} RAM dist={:.1} | pnj hp={} y={:.2} vy={:.1} v={:.1} | moi hp={} v={:.1} | ondes={} bulles={} pops={} shield={:.2}", *f, mtf.translation.distance(btf.translation), bh.hp, btf.translation.y - ground_height_at(&ground, btf.translation.x, btf.translation.z), bb.vel.y, bb.vel.xz().length(), mh.hp, mb.vel.xz().length(), waves.iter().count(), bubbles.iter().count(), pops.iter().count(), bh.shield);
    }
}

fn sim_reset(
    mut setup: ResMut<crate::ai::MatchSetup>,
    ground: Res<Ground>,
    net: Res<Net>,
    debris: Query<(), With<Debris>>,
    loose: Query<(), With<LooseVoxel>>,
    skids: Query<(), With<SkidMark>>,
    mud: Query<(), With<MudBlob>>,
    me: Query<(&Transform, &Health, &DrivenCar), With<LocalCar>>,
    bots: Query<&Transform, With<Bot>>,
    truck: Query<&Truck>,
    mut f: Local<u32>,
) {
    let at: u32 = env_or("SIM_RESET_AT", 0u32);
    if at == 0 { return; }
    *f += 1;
    if *f == at || *f == at - 1 || *f == at + 2 || *f == at + 60 {
        let vol: f32 = ground.terrain.heights.iter().zip(&ground.terrain.original).map(|(h, o)| (h - o).abs()).sum();
        let wear: f32 = ground.terrain.wear.iter().sum();
        let m = me.get_single().ok().map(|(t, h, d)| (t.translation, h.hp, d.placed_as));
        let b: Vec<Vec3> = bots.iter().map(|t| t.translation).collect();
        println!("f{} RESET debris={} voxels={} traces={} boue={} huile={} roquettes={} sol_modifie={:.1} usure={:.1} camion={:?} moi={:?} pnj={:?}", *f, debris.iter().count(), loose.iter().count(), skids.iter().count(), mud.iter().count(), net.oil.len(), net.rockets.len(), vol, wear, truck.get_single().ok().map(|t| t.angle), m, b);
    }
    if *f == at {
        setup.start_match();
    }
}

pub(super) fn sim_circuit(mut active: ResMut<ActiveCircuit>, mut mode: ResMut<ActiveModeId>) {
    if std::env::var("SIM_LIST").is_ok() {
        for c in cars().iter() { println!("VOITURE {} « {} » roue={} com={} roquette={}", c.id, c.name, c.wheels.radius, c.com_y, c.rocket_style); }
        for m in modes().iter() { println!("MODE-DISPO {} « {} » {} dégâts×{} sons={:?}", m.id, m.name, m.summary(), m.tuning.damage_mult, m.assets); }
        let (_, e1) = load_cars(); let (_, e2) = load_modes();
        for e in e1.iter().chain(&e2) { println!("REFUS {e}"); }
    }
    // SIM_MANCHES=3 et SIM_EQUIPES=1 : comme le choix fait dans les menus
    set_match_options(MatchOptions {
        rounds: Some(env_or("SIM_MANCHES", 0u8)).filter(|n| *n > 0),
        by_team: Some(env_or("SIM_EQUIPES", 0u8) > 0).filter(|t| *t),
    });
    if let Ok(m) = std::env::var("SIM_MODE") {
        mode.set(&m);
        // (SIM_PLEIN : secondes de gaz par plein ; SIM_TENIR : temps sur le camion ;
        // SIM_VIES, SIM_BUTS, SIM_TOURS : tours du chariot)
        let mut m = (*active_mode()).clone();
        m.rules.tank = env_or("SIM_PLEIN", m.rules.tank);
        m.rules.hold_time = env_or("SIM_TENIR", m.rules.hold_time);
        m.rules.lives = env_or("SIM_VIES", m.rules.lives);
        m.rules.goals = env_or("SIM_BUTS", m.rules.goals);
        m.rules.convoy_laps = env_or("SIM_TOURS", m.rules.convoy_laps);
        set_active_mode(m.sanitized());
        println!("MODE {} : {}", active_mode().name, active_mode().summary());
    }
    if let Ok(dir) = std::env::var("SIM_EXPORT_CONTENT") {
        std::fs::create_dir_all(format!("{dir}/cars")).unwrap();
        std::fs::create_dir_all(format!("{dir}/modes")).unwrap();
        for c in builtin_cars() {
            std::fs::write(format!("{dir}/cars/{}.json", c.id), c.to_json()).unwrap();
        }
        for m in builtin_modes() {
            std::fs::write(format!("{dir}/modes/{}.json", m.id), m.to_json()).unwrap();
        }
        println!("EXPORT CONTENU {dir}");
    }
    let Ok(c) = std::env::var("SIM_CIRCUIT") else { return };
    let mut data = if c == PLANET_CIRCUIT_ID {
        CircuitData::planet()
    } else if c.ends_with(".json") {
        CircuitData::from_json(&std::fs::read_to_string(&c).expect("fichier")).expect("circuit")
    } else {
        let p = ShapePreset::ALL.into_iter().find(|p| p.id() == c).expect("forme inconnue");
        CircuitData::from_preset(p, env_or("SIM_SIZE", 1.0f32), env_or("SIM_STRETCH", 1.0f32))
    };
    // des objets avec collisions, posés sur la piste : "modèle,échelle,rond (0
    // ou 1),position 0..1,décalage,lacet;..."
    if let Ok(s) = std::env::var("SIM_OBJETS") {
        let lay = TrackLayout::build(&data);
        for one in s.split(';').filter(|x| !x.is_empty()) {
            let v: Vec<&str> = one.split(',').map(str::trim).collect();
            let n = |k: usize, or: f32| v.get(k).map_or(or, |x| x.parse().expect("SIM_OBJETS"));
            let p = lay.point(n(3, 0.5) * TAU, lay.mid_r + n(4, 0.0));
            let solids = vec![solid_for(v[0], n(2, 0.0) > 0.0)];
            data.props.objects.push(PropObject { model: v[0].into(), pos: [p.x, 0.0, p.y], rot: [0.0, n(5, 0.0), 0.0], scale: n(1, 1.0), solids });
        }
        // (le fichier du circuit les garde)
        let again: CircuitData = serde_json::from_str(&data.to_json()).unwrap();
        assert_eq!(again.props.objects.last().map(|o| o.solids.len()), data.props.objects.last().map(|o| o.solids.len()));
    }
    // un tremplin en travers du circuit : "longueur,largeur,hauteur[,position 0..1,décalage,lacet ajouté]"
    if let Ok(s) = std::env::var("SIM_TREMPLIN") {
        let v: Vec<f32> = s.split(',').map(|x| x.trim().parse().expect("SIM_TREMPLIN")).collect();
        let lay = TrackLayout::build(&data);
        let get = |i: usize, d: f32| v.get(i).copied().unwrap_or(d);
        let p = lay.point(get(3, 0.6) * TAU, lay.mid_r + get(4, 0.0));
        let yaw = TremplinData::yaw_along(&lay, p) + get(5, 0.0);
        data.tremplins.push(TremplinData { x: p.x, z: p.y, yaw, length: v[0], width: v[1], height: v[2] });
        // (le fichier relu doit être le même, et un vieux fichier s'ouvrir)
        let again = CircuitData::from_json(&data.to_json()).expect("relecture");
        assert!(again.tremplins.len() == data.tremplins.len() && (again.tremplins[again.tremplins.len() - 1].length - v[0]).abs() < 0.01);
    }
    // un booster au sol : "longueur,largeur[,position 0..1,décalage,lacet ajouté]"
    if let Ok(s) = std::env::var("SIM_BOOSTER") {
        let v: Vec<f32> = s.split(',').map(|x| x.trim().parse().expect("SIM_BOOSTER")).collect();
        let lay = TrackLayout::build(&data);
        let get = |i: usize, d: f32| v.get(i).copied().unwrap_or(d);
        let p = lay.point(get(2, 0.6) * TAU, lay.mid_r + get(3, 0.0));
        data.boosters.push(BoostPadData { x: p.x, z: p.y, yaw: TremplinData::yaw_along(&lay, p) + get(4, 0.0), length: v[0], width: v[1] });
        let again = CircuitData::from_json(&data.to_json()).expect("relecture");
        assert!(again.boosters.len() == data.boosters.len() && (again.boosters[0].length - v[0]).abs() < 0.01);
    }
    if let Ok(w) = std::env::var("SIM_WIDTH") { data.track_width = w.parse().unwrap(); }
    if env_or("SIM_BUMP", 0u8) == 1 {
        data.bumps.push(BumpData { at: 0.27, offset: 0.0, length: 12.0, width: 60.0, height: 2.0 });
        data.bumps.push(BumpData { at: 0.75, offset: 0.0, length: 20.0, width: 60.0, height: -1.5 });
    }
    if let Ok(out) = std::env::var("SIM_EXPORT") {
        data.name = "Stade d'exemple".into();
        data.start = 0.02;
        data.truck_start = 0.32;
        data.zones = vec![
            ZoneData { kind: ZoneKind::Pickup, soil: Soil::Grass, start: 0.0, end: 0.22 },
            ZoneData { kind: ZoneKind::Neutral, soil: Soil::Concrete, start: 0.22, end: 0.47 },
            ZoneData { kind: ZoneKind::Use, soil: Soil::Mud, start: 0.47, end: 0.92 },
            ZoneData { kind: ZoneKind::Neutral, soil: Soil::Grass, start: 0.92, end: 1.0 },
        ];
        data.bumps = vec![
            BumpData { at: 0.3, offset: 0.0, length: 12.0, width: 40.0, height: 2.0 },
            BumpData { at: 0.62, offset: -3.5, length: 8.0, width: 8.0, height: 0.7 },
            BumpData { at: 0.68, offset: 3.5, length: 8.0, width: 8.0, height: 0.7 },
            BumpData { at: 0.8, offset: 0.0, length: 18.0, width: 40.0, height: -1.4 },
        ];
        // des arbres tout autour, et deux rochers
        for (x, z, r) in [(-95.0, 0.0, 14.0), (95.0, 0.0, 14.0), (0.0, -60.0, 20.0), (0.0, 62.0, 20.0), (0.0, 0.0, 12.0), (-40.0, 0.0, 9.0), (40.0, 0.0, 9.0)] {
            data.props.painted.push(PaintStroke { prop: PROP_TREE.into(), x, z, radius: r, density: 1.2 });
        }
        data.props.objects.push(PropObject { model: "props/rocher.obj".into(), pos: [-20.0, 0.0, 0.0], rot: [0.0, 30.0, 0.0], scale: 2.0, solids: Vec::new() });
        data.props.objects.push(PropObject { model: "props/rocher.obj".into(), pos: [22.0, 0.0, 3.0], rot: [0.0, -60.0, 0.0], scale: 1.4, solids: Vec::new() });
        std::fs::write(&out, data.to_json()).unwrap();
        println!("EXPORT {out}");
    }
    let lay = TrackLayout::build(&data);
    println!("CIRCUIT {} longueur={:.0} mid_r={:.1} problemes={:?}", c, lay.length, lay.mid_r, lay.problems());
    active.set("sim", data);
}

fn sim_watch_end(
    state: Res<State<AppState>>,
    (outcome, points): (Res<crate::game::MatchOutcome>, Res<MatchPoints>),
    me: Query<(&Lives, &RaceProgress), With<LocalCar>>,
    bots: Query<(&Lives, &RaceProgress), With<crate::ai::Bot>>,
    mut f: Local<u32>,
    mut done: Local<bool>,
) {
    *f += 1;
    if *f % 1000 == 0 {
        let m = me.get_single().ok().map(|(l, r)| (l.0, r.laps));
        let b: Vec<(u8, u32)> = bots.iter().map(|(l, r)| (l.0, r.laps)).collect();
        println!("f{} VIES/TOURS moi={:?} pnj={:?}", *f, m, b);
    }
    if *state.get() == AppState::GameOver && !*done {
        *done = true;
        println!("f{} FIN {} {:?} points={:?}", *f, if outcome.won { "gagné" } else { "perdu" }, outcome.text, points.gain.as_ref().map(|g| (g.points, g.why.clone())));
    }
}


/// Modes en équipe : ce qui change (balle, points), et un point toutes les 10 s
fn sim_teams(mut f: Local<u32>, game: Res<TeamGame>, ground: Res<Ground>, truck: Query<&Truck>, bots: Query<(&DrivenCar, &Bot)>, cars: Query<(&DrivenCar, &Transform, &VehicleBody, &Health, &CarModel)>, mut last: Local<Option<(u8, Option<u8>, [u32; 2], Option<u8>, Option<u8>, usize, u8, u32)>>, flails: Res<crate::items::flail::Flails>) {
    *f += 1;
    if !active_mode().rules.refereed() {
        return;
    }
    // SIM_AUTOUR=1 : place de chaque voiture dans le repère du camion (u, v, hauteur, vitesse)
    if *f % 60 == 0 && env_or("SIM_AUTOUR", 0u8) == 1 {
        let Some(t) = ground.obstacles.first().map(crate::ai::perception::TruckView::from_obstacle) else { return };
        let at: Vec<String> = cars.iter().filter(|c| t.anchor.distance(c.1.translation.xz()) < 25.0).map(|(d, tf, b, h, m)| {
            let (u, v) = t.local(tf.translation.xz());
            format!("{}m{}:({u:.1} {v:.1} h{:.2} {:.1}m/s cap{:.0}{}{})", d.slot, m.0, tf.translation.y - ground.terrain.height(tf.translation.x, tf.translation.z), b.speed, crate::ai::steering::signed_angle(t.fwd, b.forward().xz()).to_degrees(), if h.dead { " HS" } else { "" }, if b.flipped { " RETOURNEE" } else { "" })
        }).collect();
        // (bout de chaque rampe : hauteur au-dessus du sol)
        let tips = truck.single().ramp_angles.iter().zip([-1.0, 1.0]).map(|(a, side)| {
            let (tu, th) = crate::truck::ramps::ramp_tip(*a);
            let o = &ground.obstacles[0];
            let w = o.anchor + o.forward() * tu + o.right() * (side * RAMP_STRIP_X);
            o.base_y + o.slope * tu + th - ground.terrain.height(w.x, w.y)
        }).map(|h| format!("{h:.2}")).collect::<Vec<_>>().join("/");
        if *f == 300 {
            let (t, o) = (truck.single(), &ground.obstacles[0]);
            println!("CAMION angle {:.4} base {:.2}/{:.2} pente {:.3}/{:.3} rampes {:?} ancre {:?}", t.angle, t.base_y, o.base_y, t.slope, o.slope, t.ramp_angles, o.anchor);
            for k in 0..=22 {
                let w = o.anchor + o.forward() * (k as f32 * 0.5);
                print!("{:.2} ", ground.terrain.height(w.x, w.y));
            }
            println!();
        }
        println!("[{:6.1}s] AUTOUR rampes {tips} {}", *f as f32 / 60.0, at.join(" "));
    }
    let now = (game.ball.phase as u8, game.carrier(), game.goals, game.pusher(), game.winner, game.out.len(), game.series.round, flails.hits);
    if *last != Some(now) || *f % 600 == 0 {
        *last = Some(now);
        let goals: Vec<String> = bots.iter().map(|(d, b)| format!("{}{}:{:?}/{}", d.slot, if game.team(d.slot) == Some(0) { "B" } else { "R" }, b.brain.goal, b.brain.note)).collect();
        println!("[{:6.1}s] EQUIPES {:?} porteur={:?} points={:?} tours=[{:.2}, {:.2}] dessus={:?} camion={:.1} m/s gagnant={:?} jauges={:?} sortis={:?} manche={} gagnées={:?} champion={:?} boules={} coups={} | {}", *f as f32 / 60.0, game.ball.phase, game.carrier(), game.goals, game.laps[0], game.laps[1], game.riders, truck.single().speed, game.winner, game.gauge.iter().map(|(s, v)| format!("{s}:{v:.2}")).collect::<Vec<_>>(), game.out, game.series.round, game.series.wins, game.series.champion, flails.list.len(), flails.hits, goals.join("  "));
    }
}

/// Mode baril, toutes les 30 s et à chaque plein : par PNJ, essence, pleins,
/// secondes de gaz, distance, et part du temps sur le camion, à l'arrêt et
/// pour chacun de ses buts
#[allow(clippy::type_complexity)]
fn sim_fuel(
    game: Res<TeamGame>,
    ground: Res<Ground>,
    bots: Query<(&DrivenCar, &Bot, &VehicleBody, &VehicleControls, &Transform, &Health)>,
    mut seen: Local<std::collections::BTreeMap<u8, (f32, u32, [u32; 4], f32, std::collections::BTreeMap<String, u32>)>>,
    mut f: Local<u32>,
) {
    if active_mode().rules.win != WinRule::Barrel {
        return;
    }
    *f += 1;
    let truck = ground.obstacles.first().map(crate::ai::perception::TruckView::from_obstacle);
    for (d, bot, body, c, tf, h) in &bots {
        let e = seen.entry(d.slot).or_insert((1.0, 0, [0; 4], 0.0, default()));
        let fuel = game.gauge.get(&d.slot).copied().unwrap_or(1.0);
        if fuel > e.0 + 0.01 {
            e.1 += 1;
            println!("[{:6.1}s] PLEIN {} (il restait {:.0} %)", *f as f32 / 60.0, d.slot, e.0 * 100.0);
        }
        e.0 = fuel;
        let on = crate::ai::perception::truck_contact(truck.as_ref(), &ground, tf.translation).0;
        for (n, yes) in e.2.iter_mut().zip([true, crate::teams::uses_gas(c, body.speed), on, !on && body.speed.abs() < 1.0 && !h.dead]) {
            *n += yes as u32;
        }
        e.3 += if on { 0.0 } else { body.speed.abs() / 60.0 };
        // SIM_SUIVI=n : ce PNJ pas à pas ; 9 : celui qui porte le baril
        let who = env_or("SIM_SUIVI", 99u8);
        if *f % 15 == 0 && (who == d.slot || who == 9 && game.carrier() == Some(d.slot)) {
            let bay = usable_stations(&layout().data.stations).iter().flat_map(|s| (0..4).map(|b| s.bay_middle(b)).collect::<Vec<_>>()).map(|(b, a)| {
                let q = tf.translation.xz() - b;
                (q.dot(a), q.dot(Vec2::new(-a.y, a.x)), body.forward().xz().dot(a))
            }).min_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)));
            let cam = truck.map(|t| t.local(tf.translation.xz()));
            println!("[{:6.2}s] SUIVI {} en {:.0},{:.0} h{:.1} droit {:.1} bord {:.1} {:.1} m/s volant {:.2} gaz {} frein {} place {bay:.1?} baril {:.0?} camion {cam:.0?} {}", *f as f32 / 60.0, d.slot, tf.translation.x, tf.translation.z, tf.translation.y, tf.up().y, layout().edge_distance(tf.translation.xz()), body.speed, c.steer, c.throttle as u8, c.brake as u8, game.ball.pos, bot.brain.trace());
        }
        let goal = format!("{:?}", bot.brain.goal);
        *e.4.entry(goal.split('(').next().unwrap_or("").to_string()).or_default() += 1;
    }
    if *f % 1800 == 0 {
        for (slot, (fuel, fills, n, way, goals)) in seen.iter() {
            let part = |k: u32| 100.0 * k as f32 / n[0].max(1) as f32;
            let goals: Vec<String> = goals.iter().map(|(g, k)| format!("{g} {:.0}", part(*k))).collect();
            println!("[{:6.1}s] ESSENCE {slot} reste {:.0} % pleins {fills} en course {:.0} s gaz {:.0} s route {way:.0} m camion {:.0} % arrêt {:.0} % | {}", *f as f32 / 60.0, fuel * 100.0, n[0] as f32 / 60.0, n[1] as f32 / 60.0, part(n[2]), part(n[3]), goals.join(", "));
        }
    }
}

/// Survie 2 : BANC_OR=600 (or reçu à 1 s par notre voiture, et les PNJ avec
/// BANC_OR_PNJ), BANC_PRIS="0,1,5" (modificateurs déjà pris, par leur numéro),
/// et toutes les 30 s, une ligne BOUTIQUE par voiture : or, paliers,
/// modificateurs, passages à la station, temps sur le camion, part de chaque but ;
/// SIM_DETAIL=1 : une ligne VENTE par vente
#[allow(clippy::type_complexity)]
pub(super) fn shop_log(
    time: Res<Time>,
    state: Res<State<AppState>>,
    mut cars: Query<(&DrivenCar, &mut Perks, &mut Health, &Lives, &VehicleBody, Option<&crate::ai::Bot>, &Inventory)>,
    mut sales: Local<HashMap<u8, (f32, f32)>>,
    mut seen: Local<std::collections::BTreeMap<u8, (u32, u32, u32, bool, std::collections::BTreeMap<String, u32>)>>,
    mut clock: Local<f32>,
    (net, copies, loose): (Res<Net>, Query<&crate::shop::loot::LootCopy>, Query<(&LooseVoxel, Has<Trailing>)>),
) {
    if !shop_on() || *state.get() != AppState::Playing {
        return;
    }
    let before = *clock;
    *clock += time.delta_secs();
    for (car, mut perks, mut health, _, body, bot, inv) in &mut cars {
        // BANC_COUPS=s : notre voiture prend 20 dégâts toutes les s secondes
        let each = env_or("BANC_COUPS", 0.0_f32);
        if each > 0.0 && bot.is_none() && (before / each).floor() != (*clock / each).floor() {
            health.damage(20);
        }
        // BANC_VENTES=s : à mi-chemin entre deux coups, 24 PV et 240 d'or
        let each = env_or("BANC_VENTES", 0.0_f32);
        if each > 0.0 && bot.is_none() && (before / each + 0.5).floor() != (*clock / each + 0.5).floor() {
            health.mend(24);
            perks.earn(240.0);
            perks.sold();
        }
        if before < 1.0 && *clock >= 1.0 {
            let gold = env_or(if bot.is_some() { "BANC_OR_PNJ" } else { "BANC_OR" }, 0.0_f32);
            if gold > 0.0 {
                perks.earn(gold);
            }
            if bot.is_none() {
                for k in env_or("BANC_PRIS", String::new()).split(',').filter_map(|k| k.parse::<u32>().ok()) {
                    perks.taken |= 1 << k;
                }
                perks.claimed = env_or("BANC_PALIERS", perks.claimed);
            }
        }
        // SIM_DETAIL=1 : chaque vente d'un coup, et chaque changement de protection
        let was = sales.insert(car.slot, (perks.earned, health.armour)).unwrap_or((perks.earned, health.armour));
        if env_or("SIM_DETAIL", 0u8) == 1 && (perks.earned - was.0 > 0.5 || health.armour != was.1) {
            println!("[{:6.2}s] VENTE {} or +{:.0} booster {} (tier {}) protection {:.0} % PV {}", *clock, car.slot, perks.earned - was.0, inv.booster, inv.booster_tier, health.armour * 100.0, health.hp);
        }
        let e = seen.entry(car.slot).or_default();
        if let (true, Some(bot)) = (health.healing && env_or("SIM_DETAIL", 0u8) == 1 && e.0 % 60 == 0, bot) {
            println!("[{:5.1}s] SUR LE CAMION {} vitesse {:.1} garé {} à prendre {} : {}", *clock, car.slot, body.speed, perks.parked, perks.pending(), bot.brain.trace());
        }
        e.0 += 1;
        e.1 += health.healing as u32;
        e.2 += (perks.parked && !e.3) as u32;
        e.3 = perks.parked;
        if let Some(bot) = bot {
            *e.4.entry(format!("{:?}", bot.brain.goal).split('(').next().unwrap_or("").to_string()).or_default() += 1;
        }
    }
    // (en réseau : voxels d'ici, copies de ceux des autres, sacs)
    if net.enabled && (before / 3.0).floor() != (*clock / 3.0).floor() {
        let bags: Vec<(u8, usize)> = cars.iter().map(|c| (c.0.slot, loose.iter().filter(|l| l.1 && cars.get(l.0.owner).is_ok_and(|o| o.0.slot == c.0.slot)).count())).collect();
        println!("[{:5.1}s] VOXELS d'ici {} des autres {} sacs {bags:?} modificateurs reçus {:?}", *clock, loose.iter().filter(|l| !l.1).count(), copies.iter().count(), net.perks);
    }
    if (before / 30.0).floor() != (*clock / 30.0).floor() {
        for (car, perks, health, lives, ..) in &cars {
            let Some((n, truck, visits, _, goals)) = seen.get(&car.slot) else { continue };
            let part = |k: u32| 100.0 * k as f32 / (*n).max(1) as f32;
            let goals: Vec<String> = goals.iter().map(|(g, k)| format!("{g} {:.0}", part(*k))).collect();
            println!("[{:5.0}s] BOUTIQUE {} or {:.0} gagné {:.0} palier {} (à prendre {}) modificateurs {} station {visits} fois camion {:.0} % PV {} vies {} | {}", *clock, car.slot, perks.gold, perks.earned, perks.tier(), perks.pending(), perks.taken.count_ones(), part(*truck), health.hp, lives.0, goals.join(", "));
        }
    }
}

/// Circuits avec des routes ajoutées, toutes les 10 s : par PNJ, part du temps
/// passé hors de la piste d'origine, part du temps presque à l'arrêt et tours ;
/// pour le camion, écart le plus grand à son trajet, place libre la plus
/// petite sous lui et vitesse la plus basse.
fn sim_routes(
    bots: Query<(&DrivenCar, &Transform, &VehicleBody, &Health, &RaceProgress, &crate::ai::Bot, &VehicleControls)>,
    trucks: Query<&Truck>,
    mut seen: Local<HashMap<u8, (u32, u32)>>,
    mut worst: Local<(f32, f32, f32)>,
    mut f: Local<u32>,
) {
    let lay = layout();
    if lay.net().is_empty() {
        return;
    }
    *f += 1;
    if *f == 1 {
        *worst = (0.0, f32::MAX, f32::MAX);
    }
    for (d, tf, body, h, _, bot, c) in &bots {
        // SIM_SUIVI=1 : ce PNJ, quatre fois par seconde
        if env_or("SIM_SUIVI", 0u8) == d.slot && *f % 15 == 0 {
            println!("[{:6.2}s] SUIVI {:.0},{:.0} h{:.1} {:.1} m/s volant {:.2} gaz {} frein {} {}", *f as f32 / 60.0, tf.translation.x, tf.translation.z, tf.translation.y, body.speed, c.steer, c.throttle as u8, c.brake as u8, bot.brain.trace());
        }
        let e = seen.entry(d.slot).or_default();
        e.0 += ((track_r(tf.translation.xz()) - lay.mid_r).abs() > lay.half_w + 1.0) as u32;
        e.1 += (body.speed.abs() < 1.0 && !h.dead) as u32;
        if body.speed.abs() < 1.0 && !h.dead && *f % 180 == 0 {
            println!("[{:6.1}s] ARRET {} en {:.0},{:.0} cap {:?} retournée {}", *f as f32 / 60.0, d.slot, tf.translation.x, tf.translation.z, body.forward().xz(), body.flipped);
        }
    }
    if let Ok(t) = trucks.get_single() {
        let (anchor, _, fwd, _) = truck_pose(t.angle);
        for k in 0..=6 {
            let p = anchor + fwd * (k as f32 / 6.0 * (TRUCK_RAMP_LEN + TRUCK_BED_LEN + TRUCK_CAB_LEN));
            worst.0 = worst.0.max(lay.truck_off(p));
            worst.1 = worst.1.min(-lay.edge_distance(p));
        }
        if *f > 300 {
            worst.2 = worst.2.min(t.speed);
        }
    }
    if *f % 600 == 0 {
        let mut all: Vec<_> = bots.iter().map(|(d, _, _, _, race, _, _)| (d.slot, seen[&d.slot], race.laps)).collect();
        all.sort_by_key(|a| a.0);
        let part = |n: u32| n * 100 / *f;
        let all: Vec<String> = all.iter().map(|(s, (off, slow), laps)| format!("{s}: hors piste {}% arrêt {}% tours {laps}", part(*off), part(*slow))).collect();
        println!("[{:6.1}s] ROUTES {} | camion écart {:.2} place {:.2} vitesse min {:.1}", *f as f32 / 60.0, all.join(", "), worst.0, worst.1, worst.2);
    }
}

/// SIM_CENSUS=N : toutes les N images, inventaire de ce qui serait dessiné
fn sim_census(
    q: Query<(Entity, &Mesh3d, Option<&MeshMaterial3d<StandardMaterial>>, Has<bevy::pbr::NotShadowCaster>, Option<&Parent>)>,
    all: Query<Entity>,
    meshes: Res<Assets<Mesh>>,
    mats: Res<Assets<StandardMaterial>>,
    names: Query<&Name>,
    mut f: Local<u32>,
) {
    *f += 1;
    let every: u32 = env_or("SIM_CENSUS", 0);
    if every == 0 || *f % every != 0 { return; }
    use std::collections::HashMap;
    let mut by_mesh: HashMap<AssetId<Mesh>, (u32, usize)> = HashMap::new();
    let mut mat_ids = std::collections::HashSet::new();
    let mut tris = 0usize;
    let mut casters = 0u32;
    let mut casters_tris = 0usize;
    let mut blend = 0u32;
    let mut pairs = std::collections::HashSet::new();
    for (_, m, mat, nsc, _) in &q {
        let t = meshes.get(&m.0).map(|mm| mm.indices().map(|i| i.len()).unwrap_or(mm.count_vertices()) / 3).unwrap_or(0);
        tris += t;
        let e = by_mesh.entry(m.0.id()).or_insert((0, t));
        e.0 += 1;
        if let Some(mat) = mat { mat_ids.insert(mat.0.id()); pairs.insert((m.0.id(), mat.0.id())); if mats.get(&mat.0).is_some_and(|x| matches!(x.alpha_mode, AlphaMode::Blend)) { blend += 1; } }
        if !nsc { casters += 1; casters_tris += t; }
    }
    let _ = names;
    println!("f{} CENSUS entites={} maillages_dessines={} maillages_distincts={} materiaux_distincts={} lots(maillage+materiau)={} triangles={} ombres: {} objets / {} triangles, transparents={} ; assets: {} maillages, {} materiaux",
        *f, all.iter().count(), q.iter().count(), by_mesh.len(), mat_ids.len(), pairs.len(), tris, casters, casters_tris, blend, meshes.len(), mats.len());
    let mut v: Vec<_> = by_mesh.into_iter().collect();
    v.sort_by_key(|(_, (n, t))| std::cmp::Reverse(*n as usize * t.max(&1)));
    for (_, (n, t)) in v.iter().take(8) {
        println!("    {} x {} triangles = {}", n, t, *n as usize * t);
    }
}


/// SIM_BOT_IDLE=1 : le PNJ ne touche plus à ses commandes (mais sa physique tourne)
fn sim_bot_idle(mut q: Query<&mut VehicleControls, With<Bot>>) {
    if std::env::var("SIM_BOT_IDLE").is_ok() {
        for mut c in &mut q {
            *c = VehicleControls::default();
        }
    }
}


/// SIM_KILLBOT=1 : toutes les 90 images (après 200), le joueur élimine le PNJ
fn sim_killbot(mut q: Query<(&mut Health, &mut Lives, &mut ActiveEffects), With<Bot>>, mut f: Local<u32>) {
    if std::env::var("SIM_KILLBOT").is_err() { return; }
    *f += 1;
    if *f > 200 && *f % 90 == 0 {
        for (mut h, mut l, mut e) in &mut q {
            if h.dead { continue; }
            h.immune = 0.0;
            h.hit_by(0);
            if h.damage(500) { knock_out(&mut l, &mut e); }
            println!("f{} KILLBOT vies restantes {}", *f, l.0);
        }
    }
}

/// Objet fumée (`SIM_SCENARIO=fumee`, et `BANC_FUMEE=1` dans la fenêtre) :
/// notre voiture s'en sert à 1 s en roulant, un PNJ traverse le nuage à 6 s,
/// une roquette à 8 s, puis une explosion à 10 s. Écrit l'état du nuage.
#[allow(clippy::too_many_arguments)]
pub(crate) fn smoke_script(
    time: Res<Time>,
    state: Res<State<AppState>>,
    ground: Res<Ground>,
    field: Res<crate::fx::smoke_field::SmokeField>,
    (mut settings, mut graphics): (ResMut<Settings>, ResMut<Graphics>),
    mut net: ResMut<Net>,
    mut me: Query<(&Transform, &mut VehicleBody, &mut VehicleControls, &mut Inventory, &mut RaceProgress, &ActiveEffects), (With<LocalCar>, Without<Bot>)>,
    mut bots: Query<(&mut Transform, &mut VehicleBody, &mut Health), With<Bot>>,
    mut t: Local<f32>,
    mut start: Local<Option<(Vec3, f32)>>,
) {
    if *state.get() != AppState::Playing || env_or("SIM_SCENARIO", "race".to_string()) != "fumee" && env_or("BANC_FUMEE", 0u8) != 1 {
        return;
    }
    settings.freeze_npcs = true;
    set_testing(true);
    // BANC_FUMEES=images : sans les volumes, seule la trace au sol existe (sans
    // le signaler, sinon le choix serait enregistré pour les essais suivants)
    let images = env_or("BANC_FUMEES", String::new()) == "images";
    if env_or("SIM_SCENARIO", String::new()) == "fumee" {
        graphics.bypass_change_detection().smoke = if images { SmokeSystem::Images } else { SmokeSystem::Volumes };
    }
    let before = *t;
    *t += time.delta_secs();
    let now = *t;
    let at = |s: f32| before < s && now >= s;
    let Ok((tf, mut body, mut controls, mut inv, mut race, effects)) = me.get_single_mut() else { return };
    let speed = env_or("SIM_FUMEE_VITESSE", 10.0f32);
    if at(0.9) {
        *start = Some((tf.translation, yaw_of(&tf)));
    }
    let Some((p0, yaw)) = *start else { return };
    let fwd = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
    let right = Vec3::new(-fwd.z, 0.0, fwd.x);
    // l'objet, par le vrai chemin : ramassé, choisi, puis bouton
    if at(1.0) {
        inv.smoke = 1;
        race.zone = Zone::Use;
        controls.select = Some(ItemKind::Smoke);
        controls.use_item = true;
    }
    if (1.0..3.4).contains(&now) && speed > 0.0 {
        body.vel = fwd * speed + Vec3::Y * body.vel.y;
    }
    if at(1.1) {
        println!("[{now:5.2}s] objet utilisé : reste {}, fumée pendant {:.2} s ; départ {p0:?}, avant {fwd:?}", inv.smoke, effects.smoke_time);
    }
    // le milieu de la traînée
    let mid = p0 + fwd * speed * 1.0 + if speed > 0.0 { Vec3::ZERO } else { fwd * -3.0 };
    let height = |p: Vec3| Vec3::new(p.x, ground_height_at(&ground, p.x, p.z), p.z);
    if let Some((mut btf, mut bbody, mut bhp)) = bots.iter_mut().next() {
        bhp.immune = 5.0;
        if at(6.0) {
            let from = height(mid - right * 11.0);
            // (l'avant du PNJ vers la droite du nuage)
            bbody.place(&mut btf, from + Vec3::Y * 0.05, yaw - FRAC_PI_2);
        }
        if (6.0..7.1).contains(&now) {
            bbody.vel = right * 20.0 + Vec3::Y * bbody.vel.y;
        }
    }
    if at(8.0) {
        spawn_item(&mut net, 2, (mid - right * 12.0).xz(), right.xz(), 0, KILLER_NONE);
    }
    if at(10.0) {
        net.booms.push(Boom { pos: mid.xz(), owner: KILLER_NONE, mine: None, id: 0 });
    }
    if (now * 4.0).floor() != (before * 4.0).floor() && now > 1.0 {
        let c = height(mid);
        let d = |p: Vec3| field.density(height(p) + Vec3::Y * 0.9).min(9.9);
        println!(
            "[{now:5.2}s] volume {:6.0} m³, paquets {:4}, colonnes {:4}, densité au milieu {:.2}, à 3 m à droite {:.2}, à 6 m {:.2}, à 1,9 m de haut {:.2}, 3,5 m {:.2}, max {:.1}, {:.2} ms/pas",
            field.volume(), field.brick_count(), field.columns().len(), d(c), d(c + right * 3.0), d(c + right * 6.0), field.density(c + Vec3::Y * 1.9).min(9.9), field.density(c + Vec3::Y * 3.5).min(9.9), field.worst(), field.cost_ms
        );
    }
}

fn yaw_of(tf: &Transform) -> f32 {
    let f = tf.forward();
    (-f.x).atan2(-f.z)
}

/// Le camion roule sur une flaque (`SIM_SCENARIO=camionhuile`, `SIM_HUILE` :
/// 0 goudron, 1 multicolore, 2 collante) ; et ce que les voitures tirent au
/// sort en zone verte, en fin d'essai.
#[allow(clippy::type_complexity)]
fn truck_oil(mut f: Local<u32>, mut net: ResMut<Net>, truck: Query<&Truck>, cars: Query<(Entity, &Inventory)>, mut had: Local<HashMap<Entity, (bool, u32)>>, mut drawn: Local<[u32; 3]>) {
    if env_or("SIM_SCENARIO", "race".to_string()) != "camionhuile" { return; }
    *f += 1;
    let Ok(t) = truck.get_single() else { return };
    if *f == 300 {
        let a = t.angle + 22.0 / layout().truck_r;
        let (p, ..) = truck_pose(a);
        spawn_item(&mut net, 1, p, Vec2::ZERO, env_or("SIM_HUILE", 0u8), KILLER_NONE);
    }
    if (280..900).contains(&*f) && *f % 20 == 0 {
        println!("f{} CAMION vitesse={:.2} huile={:.2} colle={:.2}", *f, t.speed, t.oil_time, t.glue_time);
    }
    for (e, inv) in &cars {
        let now = (inv.oil > 0, inv.draws);
        if had.insert(e, now).is_some_and(|old| old.1 != now.1) { drawn[inv.oil_kind as usize] += 1; }
    }
    if *f % 1800 == 0 { println!("f{} TIRAGES normale={} multicolore={} collante={}", *f, drawn[0], drawn[1], drawn[2]); }
}

/// Une ligne OBJETS toutes les 30 s : roquettes tirées et boosters allumés par
/// toutes les voitures, pour chaque tier, et voitures touchées par une explosion
fn count_items(mut f: Local<u32>, net: Res<Net>, cars: Query<(Entity, &Inventory, &ActiveEffects)>, mut hits: EventReader<RocketHit>, mut last: Local<(u32, HashMap<Entity, f32>)>, mut n: Local<([u32; 3], [u32; 3], usize)>) {
    *f += 1;
    for r in net.rockets.iter().filter(|r| r.id >= last.0) {
        n.0[r.tier as usize - 1] += 1;
    }
    last.0 = net.next_item_id;
    for (e, inv, fx) in &cars {
        let left = fx.boost.as_ref().map_or(0.0, Timer::remaining_secs);
        if left > last.1.insert(e, left).unwrap_or(0.0) {
            n.1[inv.booster_tier.clamp(1, 3) as usize - 1] += 1;
        }
    }
    n.2 += hits.read().count();
    if *f % 1800 == 0 {
        println!("[{:5.0}s] OBJETS roquettes={:?} boosters={:?} touchees={}", *f as f32 / 60.0, n.0, n.1, n.2);
    }
}
