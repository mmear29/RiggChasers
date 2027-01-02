//! Survie 2 : toucher une autre voiture rapporte de l'or. Une seule fois par
//! flaque, par roquette et par mine, même si plusieurs voitures sont touchées ;
//! à chaque coup de fléau et de booster.
//!
//! Chaque PC sait quand ses voitures sont touchées (`Health::hit_with`) et le
//! dit à l'hôte, plusieurs fois de suite pour qu'un message perdu ne coûte
//! rien ; l'hôte ne compte chaque coup qu'une fois. Il tient le total gagné par
//! chacun depuis le début et l'envoie : le PC de celui qui a touché lui donne
//! ce qu'il n'a pas encore eu.

use crate::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Blow {
    Oil,
    Rocket,
    Mine,
    Flail,
    Boost,
}

impl Blow {
    const ALL: [Blow; 5] = [Blow::Oil, Blow::Rocket, Blow::Mine, Blow::Flail, Blow::Boost];

    fn gold(self) -> u32 {
        if self == Blow::Boost { PRIZE_BOOST.get() } else { PRIZE_HIT.get() }.max(0) as u32
    }
}

/// Une voiture en a touché une autre. `key` : numéro de la flaque, de la
/// roquette ou de la mine, sinon du coup ; le même ne compte qu'une fois
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Strike {
    pub(crate) by: u8,
    pub(crate) victim: u8,
    pub(crate) blow: Blow,
    pub(crate) key: u32,
}

const STRIKES: u8 = 0;
const TOTALS: u8 = 1;
/// Un coup est redit à l'hôte pendant ce temps (s)
const REPEAT: f32 = 1.5;

fn write_strikes(list: impl Iterator<Item = Strike>) -> Vec<u8> {
    let mut msg = vec![TAG_PRIZES, STRIKES];
    for s in list {
        msg.extend_from_slice(&[s.by, s.victim, s.blow as u8]);
        msg.extend_from_slice(&s.key.to_le_bytes());
    }
    msg
}

/// Un message reçu : les coups d'un joueur (chez l'hôte, pour sa voiture
/// seulement), ou les totaux de l'hôte
pub(crate) fn receive(net: &mut Net, body: &[u8], from: std::net::SocketAddr) {
    let int = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    match (matches!(net.role, Role::Host), body.split_first()) {
        (true, Some((&STRIKES, rest))) => {
            let Some(peer) = net.peers.get(&from).map(|p| p.index) else { return };
            for b in rest.chunks_exact(7).filter(|b| b[1] == peer) {
                if let Some(blow) = Blow::ALL.get(b[2] as usize) {
                    net.strikes.push(Strike { by: b[0], victim: b[1], blow: *blow, key: int(&b[3..]) });
                }
            }
        }
        (false, Some((&TOTALS, rest))) => net.prizes.extend(rest.chunks_exact(5).map(|b| (b[0], int(&b[1..])))),
        _ => {}
    }
}

/// Coups déjà comptés (hôte), et ceux qu'on redit (joueur)
#[derive(Default)]
pub(crate) struct Ledger {
    epoch: u32,
    seen: HashSet<(Blow, u32)>,
    told: Vec<(Strike, f32)>,
    next: u32,
    timer: f32,
}

impl Ledger {
    /// Hôte : l'or que rapporte ce coup, s'il compte
    fn count(&mut self, s: Strike, mates: bool) -> Option<u32> {
        (s.by != s.victim && s.by < KILLER_TRUCK && !mates && self.seen.insert((s.blow, s.key))).then(|| s.blow.gold())
    }
}

pub(super) fn share_prizes(
    (time, setup, game): (Res<Time<Real>>, Res<MatchSetup>, Res<TeamGame>),
    mut net: ResMut<Net>,
    mut cars: Query<(&DrivenCar, &mut Health, &mut Perks)>,
    mut ledger: Local<Ledger>,
) {
    let net = &mut *net;
    let ledger = &mut *ledger;
    if ledger.epoch != setup.epoch {
        *ledger = Ledger { epoch: setup.epoch, next: ledger.next, ..default() };
    }
    let mut fresh: Vec<Strike> = Vec::new();
    for (car, mut health, _) in &mut cars {
        if health.blows.is_empty() {
            continue;
        }
        for (by, blow, id) in std::mem::take(&mut health.blows) {
            let key = id.unwrap_or_else(|| {
                ledger.next = ledger.next.wrapping_add(1) & 0xFF_FFFF;
                (car.slot as u32) << 24 | ledger.next
            });
            fresh.push(Strike { by, victim: car.slot, blow, key });
        }
    }
    let dt = time.delta_secs();
    ledger.timer += dt;
    match net.role {
        Role::Host => {
            fresh.append(&mut net.strikes);
            let mut news = false;
            for s in fresh {
                if let Some(gold) = ledger.count(s, game.mates(s.by, s.victim)) {
                    *net.prizes.entry(s.by).or_default() += gold;
                    news = true;
                    #[cfg(feature = "banc")]
                    println!("PRIME {:?} {} -> {} : {gold} or", s.blow, s.by, s.victim);
                }
            }
            // (tout le monde y figure : qui arrive sait d'où il part)
            for (car, ..) in &cars {
                net.prizes.entry(car.slot).or_default();
            }
            for peer in net.peers.values() {
                net.prizes.entry(peer.index).or_default();
            }
            if net.enabled && (news || ledger.timer > 0.25) {
                ledger.timer = 0.0;
                let mut msg = vec![TAG_PRIZES, TOTALS];
                for (slot, total) in &net.prizes {
                    msg.push(*slot);
                    msg.extend_from_slice(&total.to_le_bytes());
                }
                net.peers.keys().for_each(|a| net.send(&msg, *a));
            }
        }
        Role::Client(host) => {
            net.strikes.clear();
            let news = !fresh.is_empty();
            ledger.told.iter_mut().for_each(|s| s.1 += dt);
            ledger.told.retain(|s| s.1 < REPEAT);
            ledger.told.extend(fresh.into_iter().map(|s| (s, 0.0)));
            if !ledger.told.is_empty() && (news || ledger.timer > 0.1) {
                ledger.timer = 0.0;
                net.send(&write_strikes(ledger.told.iter().map(|s| s.0)), host);
            }
        }
    }
    for (car, _, mut perks) in &mut cars {
        let Some(total) = net.prizes.get(&car.slot).copied() else { continue };
        let won = total.saturating_sub(perks.prized.unwrap_or(total));
        if perks.prized != Some(total) {
            perks.prized = Some(total);
        }
        if won > 0 {
            perks.earn(won as f32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_coup_ne_compte_qu_une_fois() {
        let mut l = Ledger::default();
        let hit = |by, victim, blow, key| Strike { by, victim, blow, key };
        // la même flaque, deux voitures : une seule prime
        assert_eq!(l.count(hit(1, 2, Blow::Oil, 40), false), Some(5));
        assert_eq!(l.count(hit(1, 3, Blow::Oil, 40), false), None);
        // (une roquette peut avoir le même numéro qu'une flaque)
        assert_eq!(l.count(hit(1, 3, Blow::Rocket, 40), false), Some(5));
        assert_eq!(l.count(hit(1, 3, Blow::Boost, 7), false), Some(10));
        // ni soi-même, ni son équipe, ni le camion
        assert_eq!(l.count(hit(1, 1, Blow::Mine, 8), false), None);
        assert_eq!(l.count(hit(1, 2, Blow::Mine, 8), true), None);
        assert_eq!(l.count(hit(KILLER_TRUCK, 2, Blow::Oil, 9), false), None);
        assert_eq!(l.count(hit(1, 2, Blow::Mine, 8), false), Some(5));
    }

    #[test]
    fn les_coups_voyagent() {
        let s = Strike { by: 9, victim: 2, blow: Blow::Flail, key: 0x0200_0007 };
        let msg = write_strikes([s].into_iter());
        assert_eq!(msg.len(), 9);
        let b = &msg[2..];
        assert_eq!((b[0], b[1], Blow::ALL[b[2] as usize], u32::from_le_bytes([b[3], b[4], b[5], b[6]])), (9, 2, s.blow, s.key));
    }
}
