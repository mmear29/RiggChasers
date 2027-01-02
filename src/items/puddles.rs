//! Une flaque ne sert qu'une fois : une seconde après que la première voiture
//! qui a roulé dedans en est sortie, elle disparaît (`OIL_LINGER`). Qui y passe
//! entre-temps la subit aussi. L'hôte en décide, pour toutes les voitures ; la
//! liste des flaques est envoyée aux autres (`TAG_ITEMS`).

use crate::shop::prizes::{Blow, Strike};
use crate::*;

/// Celui qui vient de lâcher une flaque roule encore dessus : ses roues ne
/// comptent qu'après ce temps (s)
const LEAVE_MINE: f32 = 1.0;

/// Ce qui est arrivé à une flaque (chez l'hôte)
#[derive(Default, Clone, Debug)]
pub(crate) struct Wear {
    age: f32,
    /// Voitures qui ont une roue dedans
    inside: Vec<u8>,
    /// Temps depuis qu'une première voiture en est sortie (s)
    left: Option<f32>,
}

impl Wear {
    /// Image suivante, ces voitures étant dedans : qui vient d'y entrer, et
    /// est-elle finie ?
    fn pass(&mut self, owner: u8, mut now: Vec<u8>, dt: f32, linger: f32) -> (Vec<u8>, bool) {
        self.age += dt;
        if self.age < LEAVE_MINE {
            now.retain(|c| *c != owner);
        }
        let fresh = now.iter().filter(|c| !self.inside.contains(c)).copied().collect();
        if let Some(t) = &mut self.left {
            *t += dt;
        } else if self.inside.iter().any(|c| !now.contains(c)) {
            self.left = Some(0.0);
        }
        self.inside = now;
        (fresh, self.left.is_some_and(|t| t >= linger))
    }
}

/// Hôte : quelles voitures sont dans quelles flaques
pub(crate) fn wear_puddles(
    time: Res<Time>,
    mut net: ResMut<Net>,
    ground: Res<Ground>,
    cars: Query<(&Transform, &DrivenCar, &CarModel)>,
    remotes: Query<(&Transform, &RemoteCar, &RemoteMotion), Without<DrivenCar>>,
) {
    let dt = time.delta_secs();
    if net.oil.is_empty() || dt <= 0.0 || !matches!(net.role, Role::Host) {
        return;
    }
    let here = cars.iter().filter(|(_, c, _)| !c.out && c.placed_as.is_some() && !parked(c.slot)).map(|(t, c, m)| (t, c.slot, m.0));
    let all: Vec<(&Transform, u8, u8)> = here.chain(remotes.iter().filter(|r| !r.2.parked).map(|(t, c, _)| (t, c.index, c.model))).collect();
    let linger = OIL_LINGER.get();
    let net = &mut *net;
    let strikes = &mut net.strikes;
    net.oil.retain_mut(|o| {
        let inside = all.iter().filter(|(tf, _, model)| {
            // (planète : la flaque vue de cette voiture)
            let view = crate::sphere::around_far(tf.translation.xz());
            super::tar::rolls_on(o, &ground, tf, *model, |p, d| view.see_dir(p, d))
        });
        let (fresh, done) = o.wear.pass(o.owner, inside.map(|c| c.1).collect(), dt, linger);
        strikes.extend(fresh.into_iter().map(|victim| Strike { by: o.owner, victim, blow: Blow::Oil, key: o.id }));
        !done
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_puddle_dries_one_second_after_the_first_car_left() {
        let mut w = Wear::default();
        let step = |w: &mut Wear, cars: &[u8], t: f32| {
            let mut all = (Vec::new(), false);
            for _ in 0..(t * 20.0).round() as u32 {
                let (fresh, done) = w.pass(3, cars.to_vec(), 0.05, 1.0);
                all.0.extend(fresh);
                all.1 |= done;
            }
            all
        };
        // (celui qui la lâche est encore dessus ; personne d'autre pendant 5 s)
        assert_eq!(step(&mut w, &[3], 0.5), (vec![], false));
        assert_eq!(step(&mut w, &[], 5.0), (vec![], false));
        // une voiture entre, y reste, sort ; une autre passe pendant le délai
        assert_eq!(step(&mut w, &[7], 2.0), (vec![7], false));
        assert_eq!(step(&mut w, &[], 0.5), (vec![], false));
        assert_eq!(step(&mut w, &[9], 0.3), (vec![9], false));
        assert!(step(&mut w, &[], 0.4).1);
    }
}
