//! Les tiers d'objets : 1 simple et commun, 2 plus rare et plus fort, 3 très
//! rare et très fort. Le tier est tiré au sort à chaque entrée en zone verte ;
//! un objet encore entier n'est jamais remplacé par un moins bon.
//!
//! - roquette : simple ; double (deux côte à côte) ; à tête chercheuse ;
//! - booster : simple ; triple (trois charges) ; sans fin pendant quelques
//!   secondes dès qu'on l'allume ;
//! - huile : ses trois sortes (`OilKind`), avec leurs propres chances.
//!
//! Chez l'hôte, la roquette chercheuse prend pour cible la voiture la plus en
//! face, tourne vers elle tant qu'aucun mur ne les sépare, et sinon suit la
//! piste jusqu'à elle. La fumée la brouille : elle ne vise pas une voiture
//! cachée et, si elle la visait déjà, elle la perd pour de bon et passe à côté.

use crate::*;

/// Tier tiré d'un nombre de 0 à 1 : 6, 3 et 1 chances sur 10 d'office
/// (`luck` : part de chances en plus pour les tiers 2 et 3)
pub(crate) fn draw_tier(roll: f32, luck: f32) -> u8 {
    let mut odds = [&TIER_ODDS_1, &TIER_ODDS_2, &TIER_ODDS_3].map(|k| k.get().max(0.0));
    odds[1] *= 1.0 + luck;
    odds[2] *= 1.0 + luck;
    let mut left = roll * odds.iter().sum::<f32>();
    for (n, chance) in odds.into_iter().enumerate() {
        if left < chance {
            return n as u8 + 1;
        }
        left -= chance;
    }
    1
}

/// Le modèle d'une roquette et son tier, dans un seul octet (réseau)
pub(crate) fn pack_rocket(style: u8, tier: u8) -> u8 {
    style & 15 | tier << 4
}

pub(crate) fn unpack_rocket(byte: u8) -> (u8, u8) {
    ((byte & 15).min(ROCKET_STYLES as u8 - 1), (byte >> 4).clamp(1, 3))
}

/// D'où partent les roquettes d'un tir : une, ou deux côte à côte
pub(crate) fn muzzles(pos: Vec2, dir: Vec2, tier: u8) -> Vec<Vec2> {
    if tier != 2 {
        return vec![pos];
    }
    let side = Vec2::new(-dir.y, dir.x).normalize_or_zero() * ROCKET_PAIR_GAP.get() * 0.5;
    let lay = layout();
    // (contre un mur, celle de ce côté part de plus près)
    [-side, side].map(|s| if lay.wall_clamp(pos + s, 0.4).is_some() { pos + s * 0.2 } else { pos + s }).to_vec()
}

/// Une voiture que la chercheuse peut viser
pub(crate) struct Prey {
    pub(crate) slot: u8,
    pub(crate) pos: Vec2,
    /// Cachée par sa fumée
    pub(crate) hidden: bool,
}

/// Temps (s) pendant lequel la fumée cache encore chaque voiture : tant
/// qu'elle en lâche, puis `FUMI_COVER` secondes
#[derive(Default)]
pub(crate) struct Cover(HashMap<u8, f32>);

impl Cover {
    pub(crate) fn pass(&mut self, dt: f32) {
        self.0.retain(|_, t| {
            *t -= dt;
            *t > 0.0
        });
    }

    /// Est-elle cachée ? (`smoking` : elle lâche de la fumée en ce moment)
    pub(crate) fn hides(&mut self, slot: u8, smoking: bool) -> bool {
        if smoking {
            self.0.insert(slot, FUMI_COVER.get() + perk(slot, Stat::SmokeCover));
        }
        smoking && FUMI_COVER.get() > 0.0 || self.0.contains_key(&slot) || perk(slot, Stat::Unseen) > 0.0
    }
}

/// Rien que la piste entre ces deux points (un point tous les 2 m)
fn open_way(from: Vec2, to: Vec2) -> bool {
    let lay = layout();
    let n = (from.distance(to) / 2.0).ceil().max(1.0) as i32;
    (1..n).all(|k| lay.wall_clamp(from.lerp(to, k as f32 / n as f32), 0.3).is_none())
}

/// Nouvelle direction d'une roquette chercheuse, au bout de `dt`
pub(crate) fn seek(r: &mut RocketObj, preys: &[Prey], game: &TeamGame, dt: f32) {
    // (planète : tout est vu de la roquette)
    let view = crate::sphere::around_far(r.pos);
    let range = HOMING_RANGE.get();
    let most = HOMING_TURN.get().to_radians() * dt;
    if let Some(t) = r.target {
        r.blind = r.blind.or(preys.iter().any(|p| p.slot == t && p.hidden).then_some(t));
    }
    if let Some(t) = r.blind {
        // brouillée : tout droit, en s'écartant de la voiture qu'elle visait
        r.target = None;
        if let Some(to) = preys.iter().find(|p| p.slot == t).map(|p| view.see(p.pos) - r.pos) {
            let off = r.dir.angle_to(to.normalize_or(r.dir));
            if to.length() < range && off.abs() < 1.2 {
                r.dir = Vec2::from_angle(if off > 0.0 { -most } else { most }).rotate(r.dir).normalize_or(r.dir);
            }
        }
        return;
    }
    let kept = r.target.and_then(|t| preys.iter().find(|p| p.slot == t)).map(|p| view.see(p.pos)).filter(|p| p.distance(r.pos) < range * 1.3);
    let goal = kept.or_else(|| {
        let cone = HOMING_CONE.get().to_radians();
        let best = preys
            .iter()
            .filter(|p| !p.hidden && p.slot != r.owner && !game.mates(p.slot, r.owner))
            .filter_map(|p| {
                let at = view.see(p.pos);
                let to = at - r.pos;
                let off = r.dir.angle_to(to.normalize_or(r.dir)).abs();
                (to.length() < range && off < cone).then_some((p.slot, at, to.length() * (1.0 + 2.0 * off)))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2))?;
        r.target = Some(best.0);
        Some(best.1)
    });
    if goal.is_none() {
        r.target = None;
    }
    let lay = layout();
    // un point à viser : la cible, ou un peu plus loin sur la piste
    let aim = match goal {
        Some(g) if lay.open || open_way(r.pos, g) => g,
        _ if lay.open => return,
        _ => {
            let (u, rr) = lay.uv(r.pos);
            let along = lay.frame(u).1;
            let way = if along.dot(r.dir) < 0.0 { -1.0 } else { 1.0 };
            let reach = (rr - lay.mid_r).clamp(-lay.half_w * 0.6, lay.half_w * 0.6);
            lay.point(u + way * 14.0 / lay.length * TAU, lay.mid_r + reach)
        }
    };
    let turn = r.dir.angle_to((aim - r.pos).normalize_or(r.dir)).clamp(-most, most);
    r.dir = Vec2::from_angle(turn).rotate(r.dir).normalize_or(r.dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_tiers_sortent_selon_leurs_chances() {
        let n = 1000;
        let all: Vec<u8> = (0..n).map(|k| draw_tier(k as f32 / n as f32, 0.0)).collect();
        let count = |t: u8| all.iter().filter(|x| **x == t).count();
        assert!(count(1) > count(2) && count(2) > count(3) && count(3) > 0);
    }

    #[test]
    fn modele_et_tier_tiennent_dans_un_octet() {
        for style in 0..ROCKET_STYLES as u8 {
            for tier in 1..=3 {
                assert_eq!(unpack_rocket(pack_rocket(style, tier)), (style, tier));
            }
        }
        assert_eq!(unpack_rocket(0), (0, 1));
    }

    /// Une chercheuse tirée à côté finit sur sa cible
    #[test]
    fn la_chercheuse_trouve_sa_cible() {
        let lay = layout();
        let from = lay.point(0.0, lay.mid_r);
        let (_, along, across, _) = lay.frame(0.0);
        let mut r = RocketObj { id: 0, pos: from, dir: (along + across * 0.4).normalize(), spawned: Instant::now(), style: 0, owner: 0, tier: 3, target: None, blind: None };
        let preys = [Prey { slot: 1, pos: lay.point(30.0 / lay.length * TAU, lay.mid_r), hidden: false }, Prey { slot: 0, pos: from, hidden: false }];
        let game = TeamGame::default();
        let mut near = f32::MAX;
        for _ in 0..90 {
            seek(&mut r, &preys, &game, 1.0 / 60.0);
            r.pos += r.dir * HOMING_SPEED.get() / 60.0;
            near = near.min(r.pos.distance(preys[0].pos));
        }
        assert_eq!(r.target, Some(1));
        assert!(near < ROCKET_RADIUS.get(), "passée à {near} m");
    }

    /// La fumée protège : jamais visée si elle est déjà cachée, et manquée si
    /// elle lâche sa fumée avec la roquette à ses trousses
    #[test]
    fn la_fumee_brouille_la_chercheuse() {
        let lay = layout();
        let from = lay.point(0.0, lay.mid_r);
        let along = lay.frame(0.0).1;
        let game = TeamGame::default();
        for smoke_at in [0, 12, 25] {
            let mut r = RocketObj { id: 0, pos: from, dir: along, spawned: Instant::now(), style: 0, owner: 0, tier: 3, target: None, blind: None };
            let mut prey = [Prey { slot: 1, pos: from + along * 38.0, hidden: false }];
            let mut near = f32::MAX;
            for k in 0..120 {
                prey[0].hidden = k >= smoke_at;
                seek(&mut r, &prey, &game, 1.0 / 60.0);
                r.pos += r.dir * HOMING_SPEED.get() / 60.0;
                near = near.min(r.pos.distance(prey[0].pos));
            }
            assert_eq!(r.target, None);
            assert!(smoke_at == 0 || near > ROCKET_RADIUS.get(), "fumée au pas {smoke_at} : passée à {near} m");
        }
    }
}
