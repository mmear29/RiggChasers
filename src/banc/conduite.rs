//! Scénario `conduite` : mesure la conduite en chiffres (accélération,
//! freinage, adhérence en virage, dérapage tenu), pour comparer deux configs
//! ou s'approcher d'une vraie voiture. Sur une grande ligne droite :
//! `SIM_SCENARIO=conduite SIM_CIRCUIT=stade SIM_SIZE=6 SIM_WIDTH=60`, avec
//! `BANC_CONFIG` et `SIM_PMODEL`. `SIM_DETAIL=1` : le dérapage pas à pas.

use super::simulation::env_or;
use crate::ai::steering::signed_angle;
use crate::*;

/// Début et longueur (m) de la plus longue ligne droite
fn straight() -> (f32, f32) {
    let lay = layout();
    const N: usize = 2000;
    let (mut best, mut start) = ((0.0, 0), 0);
    for k in 0..N * 2 {
        let u = k as f32 / N as f32 * TAU;
        if lay.curvature(u, lay.mid_r).abs() > 0.001 {
            start = k + 1;
        } else if (k - start) > best.1 && k - start < N {
            best = (start as f32 / N as f32 * TAU, k - start);
        }
    }
    (best.0, best.1 as f32 / N as f32 * lay.length)
}

const STEPS: [&str; 7] = ["accélération", "freinage", "virage 36 km/h", "virage 72 km/h", "virage 100 km/h", "frein en virage", "dérapage"];

#[derive(Default)]
pub(super) struct Run {
    frame: u32,
    from: Vec2,
    /// temps à 50, 100 km/h ; vitesse max ; sommes diverses
    m: [f32; 8],
}

pub(super) fn sim_conduite(
    mut me: Query<(&mut Transform, &mut VehicleBody, &mut VehicleControls, &mut Health, &CarModel), With<LocalCar>>,
    ground: Res<Ground>,
    mut run: Local<Run>,
    mut exit: EventWriter<AppExit>,
) {
    if env_or("SIM_SCENARIO", "race".to_string()) != "conduite" {
        return;
    }
    let Ok((mut tf, mut body, mut c, mut hp, model)) = me.get_single_mut() else { return };
    run.frame += 1;
    if run.frame < 200 {
        return;
    }
    // (durée de chaque essai, en images)
    const SPANS: [u32; 7] = [900, 420, 100, 100, 100, 70, 160];
    let (mut step, mut f) = (0, run.frame - 200);
    while step < SPANS.len() && f >= SPANS[step] {
        f -= SPANS[step];
        step += 1;
    }
    let Some(name) = STEPS.get(step) else {
        exit.send(AppExit::Success);
        return;
    };
    *c = VehicleControls::default();
    hp.hp = MAX_HP.get();
    hp.immune = 5.0; // (ni chocs, ni camion)
    let v0 = [0.0, 27.8, 10.0, 20.0, 27.8, 24.0, 19.0][step];
    if f == 0 {
        let (u, len) = straight();
        let lay = layout();
        if step == 0 {
            println!("CONDUITE config « {} », voiture {}, ligne droite {len:.0} m", config_in_use(), cars()[model.0 as usize].name);
        }
        // (les virages se font vers la gauche ou la droite : départ au bord extérieur)
        let p = lay.point(u + 8.0 / lay.length * TAU, lay.mid_r + if step >= 2 { lay.half_w * 0.75 } else { 0.0 });
        let d = lay.frame(u).1;
        body.place(&mut tf, Vec3::new(p.x, ground_height_at(&ground, p.x, p.y) + 0.02, p.y), (-d.x).atan2(-d.y));
        body.vel = Vec3::new(d.x, 0.0, d.y) * v0;
        run.from = p;
        run.m = [0.0; 8];
        return;
    }
    let t = f as f32 / 60.0;
    let v = body.vel.xz();
    let speed = v.length();
    let fwd = body.forward().xz().normalize_or_zero();
    // angle entre le nez et la trajectoire, et roulis
    let slip = if speed > 1.0 { signed_angle(v, fwd).to_degrees() } else { 0.0 };
    let roll = (tf.rotation * Vec3::X).y.asin().to_degrees().abs();
    let inside = layout().edge_distance(tf.translation.xz()) < -2.0;
    // volant : 1 = à gauche, -1 = à droite
    let (_, d, across, _) = layout().frame(track_angle(run.from));
    let inward = if Vec2::new(d.y, -d.x).dot(across) > 0.0 { -1.0 } else { 1.0 };
    // (pas plus de 4 s : ensuite la voiture arrive sur une bosse, puis dans le bord)
    if step == 1 || step == 0 && t < 4.0 {
        // (la caisse bascule : à l'accélération, au freinage ; roues restées en l'air)
        let nose = (tf.rotation * Vec3::NEG_Z).y.asin().to_degrees();
        run.m[4] = if step == 0 { run.m[4].max(nose) } else { run.m[4].min(nose) };
        if f == 20 || f == 35 || f == 50 { println!("    {:.2} s : nez {nose:.1}°, ressorts {:?}, vitesse {:.0} km/h", f as f32 / 60.0, body.wheel_offset.map(|o| (o * 100.0).round() as i32), speed * 3.6); }
        if f > 5 {
            let up = body.wheel_offset.iter().filter(|o| **o <= WHEEL_TRAVEL_MIN.get()).count() as f32;
            if up > 0.0 && run.m[5] == 0.0 { println!("    {t:.2} s : première roue en l'air, à {:.0} km/h", speed * 3.6); }
            run.m[5] += up;
        }
    }
    match step {
        0 => {
            c.throttle = true;
            let d = tf.translation.xz().distance(run.from);
            if speed >= 13.9 && run.m[0] == 0.0 { run.m[0] = t; }
            if speed >= 27.8 && run.m[1] == 0.0 { (run.m[1], run.m[3]) = (t, d); }
            if inside && d < straight().1 - 25.0 { run.m[2] = run.m[2].max(speed); } else { c.throttle = false; }
            if f == SPANS[0] - 1 {
                println!("  {name:<16} 0-50 km/h {:.1} s | 0-100 km/h {:.1} s en {:.0} m | au bout de la ligne droite {:.0} km/h | nez {:.1}°, roues en l'air {}", run.m[0], run.m[1], run.m[3], run.m[2] * 3.6, run.m[4], run.m[5]);
            }
        }
        1 => {
            c.brake = speed > 1.3 && run.m[0] == 0.0;
            if speed <= 1.3 && run.m[0] == 0.0 {
                (run.m[0], run.m[1]) = (t, tf.translation.xz().distance(run.from));
                println!("  {name:<16} 100-0 km/h en {:.1} s et {:.0} m | nez {:.1}°, roues en l'air {}", run.m[0], run.m[1], run.m[4], run.m[5]);
            }
        }
        2..=4 => {
            // volant à fond, vitesse tenue ; mesuré de 1 à 2 s
            c.steer = inward;
            c.throttle = speed < v0;
            if (30..90).contains(&f) {
                run.m[0] += speed * body.ang_vel.y.abs() / 60.0;
                run.m[1] = run.m[1].max(roll);
                run.m[2] = run.m[2].max(slip.abs());
                run.m[3] += 1.0;
                // accélération latérale vraie : d'après le changement de direction de la vitesse
                let was = Vec2::new(run.m[5], run.m[6]);
                if was.length() > 0.5 && speed > 0.5 { run.m[4] += signed_angle(was, v) * speed; run.m[7] += speed / 60.0; }
            }
            (run.m[5], run.m[6]) = (v.x, v.y);
            if f == 90 {
                let a = run.m[4].abs(); // (somme sur 1 s = moyenne en m/s²)
                println!("  {name:<16} {:.2} g de côté | rayon {:.0} m | nez/trajectoire {:.0}° | roulis {:.1}° | vitesse après 1,5 s {:.0} km/h{}", a / 9.81, run.m[7] * run.m[7] / a.max(0.1), run.m[2], run.m[1], speed * 3.6, if body.flipped { " RETOURNÉE" } else { "" });
            }
        }
        5 => {
            c.steer = inward;
            c.brake = f < 120 && speed > 3.0;
            if f == 60 {
                println!("  {name:<16} après 1 s : {:.0} km/h, a tourné de {:.0}°, nez/trajectoire {slip:.0}°", speed * 3.6, signed_angle(layout().frame(track_angle(run.from)).1, fwd).to_degrees().abs());
            }
        }
        _ => {
            // frein à main + gaz : on braque 0,35 s, on lâche le volant 0,8 s
            // (l'angle doit tenir), on contre-braque un peu, on relâche tout
            c.throttle = f < 150;
            c.handbrake = f < 100;
            c.steer = match f { 0..=20 => inward, 69..=76 => -inward, _ => 0.0 };
            if env_or("SIM_DETAIL", 0u8) == 1 && f % 6 == 0 && f <= 150 {
                println!("    {t:.1} s : {:.0} km/h, angle {slip:.0}°, rotation {:.2} rad/s, roulis {roll:.1}°", speed * 3.6, body.ang_vel.y);
            }
            match f {
                21 => run.m[0] = slip,
                68 => (run.m[1], run.m[2]) = (slip, body.ang_vel.y),
                82 => run.m[3] = slip,
                150 => println!("  {name:<16} braqué {:.0}° | volant lâché 0,8 s {:.0}° (rotation {:.2} rad/s) | contre-braqué {:.0}° | relâché 0,8 s {slip:.0}° à {:.0} km/h{}", run.m[0], run.m[1], run.m[2], run.m[3], speed * 3.6, if body.flipped { " RETOURNÉE" } else { "" }),
                _ => {}
            }
        }
    }
}
