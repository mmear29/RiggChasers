//! Mode « Foot » : une balle tombe quelque part sur la piste. Rouler dessus
//! la range dans le sac ; elle devient un objet qu'on tire pour faire une
//! passe. Une explosion (même sous bouclier), une attaque au boost (sauf sous
//! bouclier) ou une panne la fait lâcher. La garder assez
//! longtemps sur le plateau du camion marque un point. Calculé par l'hôte.
//!
//! Le baril d'essence (`barrel.rs`) est la même chose : seuls changent les
//! délais, la taille, et l'endroit où le garder (`Player::scoring`).

use super::{Player, TeamGame};
use crate::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum BallPhase {
    /// Pas encore sur la piste
    #[default]
    Waiting,
    /// Libre : posée, qui roule ou en l'air
    Free,
    Carried,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Ball {
    pub(crate) phase: BallPhase,
    /// Temps (s) avant qu'elle arrive, ou temps passé sur le camion par le porteur
    pub(crate) timer: f32,
    pub(crate) pos: Vec3,
    pub(crate) vel: Vec3,
    /// Voiture qui la porte (`Carried`)
    pub(crate) holder: u8,
    /// Voiture qui vient de la lâcher, et temps avant qu'elle puisse la reprendre
    pub(crate) lock: (u8, f32),
}

/// Une passe demandée par une voiture : numéro, départ, élan
pub(crate) type Throw = (u8, Vec2, Vec2);

impl Ball {
    pub(crate) fn carrier(&self) -> Option<u8> {
        (self.phase == BallPhase::Carried).then_some(self.holder)
    }

    pub(crate) fn out(&self) -> bool {
        self.phase != BallPhase::Waiting
    }

    fn release(&mut self, pos: Vec3, vel: Vec3) {
        *self = Ball { phase: BallPhase::Free, timer: 0.0, pos, vel, holder: self.holder, lock: (self.holder, BALL_LOCK.get()) };
    }
}

fn barrel() -> bool {
    active_mode().rules.win == WinRule::Barrel
}

/// Temps (s) avant l'arrivée de la première balle, du baril ou de la patate
pub(crate) fn first_time(win: WinRule) -> f32 {
    match win {
        WinRule::Barrel => BARREL_FIRST.get(),
        WinRule::Potato => POTATO_FIRST.get(),
        _ => BALL_FIRST.get(),
    }
}

/// Diamètre (m) de ce qu'on ramasse dans ce mode
pub(crate) fn size() -> f32 {
    if barrel() { BARREL_SIZE.get() } else { BALL_SIZE.get() }
}

/// Temps (s) à garder la balle ou le baril au bon endroit
pub(crate) fn hold() -> f32 {
    if barrel() { BARREL_FILL_TIME.get() } else { BALL_SCORE_TIME.get() }
}

/// Un pas de jeu, vu de la balle (planète : elle peut être loin de la voiture
/// suivie, voir `sphere::View`)
#[allow(clippy::too_many_arguments)]
pub(crate) fn play_there(game: &mut TeamGame, cars: &[Player], throws: &[Throw], knocks: &[u8], booms: &[Boom], ground: &mut Ground, chat: &mut Chat, dt: f32, fill: f32) -> Option<u8> {
    let view = crate::sphere::around_far(game.ball.pos.xz());
    if view.same() {
        return play(game, cars, throws, knocks, booms, ground, chat, dt, fill);
    }
    let cars: Vec<Player> = cars
        .iter()
        .map(|c| {
            let mut c = *c;
            c.fwd = view.see_dir(c.pos.xz(), c.fwd).1;
            view.see_all(&mut c.pos, &mut c.vel);
            c
        })
        .collect();
    let throws: Vec<Throw> = throws
        .iter()
        .map(|(n, p, push)| {
            let (p, push) = view.see_dir(*p, *push);
            (*n, p, push)
        })
        .collect();
    let booms: Vec<Boom> = booms.iter().map(|b| Boom { pos: view.see(b.pos), ..*b }).collect();
    let won = view.over(ground, |ground| play(game, &cars, &throws, knocks, &booms, ground, chat, dt, fill));
    let ball = &mut game.ball;
    view.back_all(&mut ball.pos, &mut ball.vel);
    won
}

/// Un pas de jeu (`fill` : vitesse du plein) ; rend la voiture qui vient de marquer (ou de faire le plein)
#[allow(clippy::too_many_arguments)]
pub(crate) fn play(game: &mut TeamGame, cars: &[Player], throws: &[Throw], knocks: &[u8], booms: &[Boom], ground: &Ground, chat: &mut Chat, dt: f32, fill: f32) -> Option<u8> {
    game.ball.lock.1 = (game.ball.lock.1 - dt).max(0.0);
    match game.ball.phase {
        BallPhase::Waiting => {
            game.ball.timer -= dt;
            if game.ball.timer <= 0.0 {
                let at = free_spot(game, ground);
                let h = ground.fixed_height(at.x, at.y);
                game.ball = Ball { phase: BallPhase::Free, pos: Vec3::new(at.x, h + 9.0, at.y), holder: KILLER_NONE, lock: (KILLER_NONE, 0.0), ..default() };
                chat.system(if barrel() { "Le baril est sur la piste !" } else { "La balle est sur la piste !" });
            }
        }
        BallPhase::Free => {
            roll(&mut game.ball, ground, dt);
            let ball = game.ball;
            let reach = |c: &&Player| {
                let d = c.pos + Vec3::Y * 0.6 - ball.pos;
                let locked = ball.lock.1 > 0.0 && ball.lock.0 == c.slot;
                c.fit && !locked && !game.out.contains(&c.slot) && d.xz().length() < BALL_PICKUP.get() && d.y.abs() < 1.8
            };
            let near = |c: &&Player| (c.pos - ball.pos).length_squared();
            if let Some(c) = cars.iter().filter(reach).min_by(|a, b| near(a).total_cmp(&near(b))) {
                game.ball = Ball { phase: BallPhase::Carried, pos: c.pos, holder: c.slot, ..default() };
            }
        }
        BallPhase::Carried => {
            let holder = game.ball.holder;
            let Some(c) = cars.iter().find(|c| c.slot == holder && c.fit) else {
                // hors service, ou parti
                let (up, pos) = (Vec3::Y * 4.0, game.ball.pos + Vec3::Y * 1.6);
                game.ball.release(pos, up);
                return None;
            };
            game.ball.pos = c.pos;
            // une passe : la balle part devant, avec l'élan de la voiture
            if let Some((_, from, push)) = throws.iter().find(|t| t.0 == holder) {
                let from = Vec3::new(from.x, c.pos.y + 1.1, from.y);
                game.ball.release(from, Vec3::new(push.x, BALL_THROW_UP.get(), push.y));
                return None;
            }
            // une explosion tout près, ou une attaque au boost subie : elle
            // saute du sac
            let hit = knocks.contains(&holder) || booms.iter().any(|b| {
                let radius = if b.mine.is_some() { MINE_BLAST_RADIUS.get() } else { BLAST_RADIUS.get() };
                b.mine == Some(holder) || b.pos.distance(c.pos.xz()) < radius
            });
            if hit {
                let turn = game.rand() * TAU;
                let push = BALL_SCATTER.get();
                let vel = c.vel * 0.3 + Vec3::new(turn.cos() * push, push, turn.sin() * push);
                game.ball.release(c.pos + Vec3::Y * 1.6, vel);
                return None;
            }
            // assez longtemps sur le camion (ou dans la station) : c'est gagné
            game.ball.timer = if c.scoring { game.ball.timer + dt * fill } else { 0.0 };
            if game.ball.timer >= hold() {
                let wait = if barrel() { BARREL_RESPAWN.get() } else { BALL_RESPAWN.get() };
                game.ball = Ball { timer: wait, pos: c.pos, ..default() };
                return Some(holder);
            }
        }
    }
    None
}

/// Un endroit au hasard où l'on peut rouler, loin du camion et du décor
fn free_spot(game: &mut TeamGame, ground: &Ground) -> Vec2 {
    let lay = layout();
    let mut at = lay.point(lay.start_u, lay.mid_r);
    for _ in 0..80 {
        let u = game.rand() * TAU;
        let across = game.rand() * 1.5 - 0.75;
        let p = lay.point(u, lane_r(across));
        let clear = |o: &Obstacle| {
            let far = !o.carrier || o.anchor.distance(p) > 22.0;
            far && (0..9).all(|k| {
                let q = p + Vec2::new((k % 3) as f32 - 1.0, (k / 3) as f32 - 1.0) * 1.5;
                !o.covers(q.x, q.y)
            })
        };
        if lay.edge_distance(p) < -1.2 && ground.obstacles.iter().all(clear) {
            return p;
        }
        // (à défaut, au moins sur la piste)
        if lay.drivable(p) {
            at = p;
        }
    }
    at
}

/// Vol, rebonds et roulement de la balle libre
fn roll(ball: &mut Ball, ground: &Ground, dt: f32) {
    let r = size() * 0.5;
    let bounce = BALL_BOUNCE.get();
    ball.vel.y -= GRAVITY.get() * dt;
    let mut next = ball.pos + ball.vel * dt;
    // les murs de la piste
    if let Some((at, out)) = layout().wall_clamp(next.xz(), r + 0.1) {
        (next.x, next.z) = (at.x, at.y);
        let speed = ball.vel.xz().dot(out);
        if speed > 0.0 {
            let back = out * speed * (1.0 + bounce);
            ball.vel -= Vec3::new(back.x, 0.0, back.y);
        }
    }
    for o in &ground.obstacles {
        if !o.solid_at(next.x, next.z, next.y) {
            continue;
        }
        if o.carrier {
            // le camion la pousse sur le côté
            let right = o.right();
            let v = (next.xz() - o.anchor).dot(right);
            let side = if v >= 0.0 { 1.0 } else { -1.0 };
            let at = next.xz() + right * (side * (o.half_width + r + 0.1) - v);
            (next.x, next.z) = (at.x, at.y);
            let push = o.lin_vel * 0.5 + right * side * 5.0;
            ball.vel = Vec3::new(push.x, ball.vel.y.max(2.0), push.y);
        } else {
            // un décor : elle repart d'où elle vient
            (next.x, next.z) = (ball.pos.x, ball.pos.z);
            ball.vel = Vec3::new(-ball.vel.x * bounce, ball.vel.y, -ball.vel.z * bounce);
        }
    }
    let (floor, under, _) = ground_support_at_y(ground, next.x, next.z, next.y);
    if next.y < floor + r {
        next.y = floor + r;
        ball.vel.y = if ball.vel.y < -1.5 { -ball.vel.y * bounce } else { 0.0 };
        let slide = (-BALL_ROLL_DRAG.get() * dt).exp();
        let v = under + (ball.vel.xz() - under) * slide;
        (ball.vel.x, ball.vel.z) = (v.x, v.y);
    }
    ball.pos = next;
}
