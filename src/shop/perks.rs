//! Les modificateurs de Survie 2 : une table, et rien d'autre à écrire pour en
//! ajouter un qui se sert d'une `Stat` existante.
//!
//! Dix branches (une par objet, puis le gameplay général) de cinq
//! modificateurs, toujours rangés pareil : un de force 1 en haut, deux de
//! force 2 côte à côte, un de force 3, un de force 4 au fond. Aucun ne touche
//! à la conduite.

use crate::*;

/// Ce qu'un modificateur change. Les `f32` sont une part en plus (0,2 : +20 %),
/// sauf quand c'est écrit
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Stat {
    RocketDamage,
    RocketBlast,
    /// Plus de chances d'avoir une roquette double ou chercheuse
    RocketLuck,
    /// Objets en plus à chaque passage en zone verte (nombre)
    RocketCount,
    MineDamage,
    MineBlast,
    /// Rayon qui la déclenche
    MineReach,
    MineCount,
    /// Temps que la flaque reste sur la piste
    OilLife,
    OilSize,
    OilCount,
    ShieldTime,
    /// PV rendus en l'utilisant (nombre)
    ShieldHeal,
    SmokeTime,
    /// Secondes de protection en plus contre les chercheuses (nombre)
    SmokeCover,
    SmokeCount,
    /// Les chercheuses ne la voient jamais (0 ou 1)
    Unseen,
    BoostLuck,
    BoostCount,
    /// Tier le plus bas du booster reçu (nombre)
    BoostFloor,
    /// Dégâts d'une attaque au boost
    RamDamage,
    FlailDamage,
    FlailTime,
    FlailCount,
    /// Or par voxel
    SellGold,
    /// Vend aussi hors de la zone rouge (0 ou 1)
    SellAnywhere,
    /// Or en plus à chaque grosse vente (`SHOP_BIG_SALE` voxels ; nombre)
    Tip,
    /// Boosters offerts à chaque grosse vente (nombre)
    SaleBoost,
    /// Part des dégâts qu'on ne prend pas pendant la vente et un peu après
    Guard,
    PickupRadius,
    /// Voxels en plus dans le sac (nombre)
    BagSize,
    /// Or gagné par voiture éliminée (nombre)
    Bounty,
    /// Part des dégâts qu'on ne prend pas
    Armour,
    /// PV par voxel vendu
    HealGain,
    /// PV par seconde, garé à la station (nombre)
    StationHeal,
    /// Une vie de plus, une seule fois (0 ou 1)
    ExtraLife,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Branch {
    Item(ItemKind),
    /// Vente sur le camion, ramassage et or, résistance
    Truck,
    Loot,
    Body,
}

pub(crate) const BRANCHES: [Branch; 10] = [
    Branch::Item(ItemKind::Rocket),
    Branch::Item(ItemKind::Mine),
    Branch::Item(ItemKind::Oil),
    Branch::Item(ItemKind::Shield),
    Branch::Item(ItemKind::Smoke),
    Branch::Item(ItemKind::Booster),
    Branch::Item(ItemKind::Flail),
    Branch::Truck,
    Branch::Loot,
    Branch::Body,
];
/// Modificateurs par branche, et leur force (1 à 4)
pub(crate) const DEPTH: usize = 5;
const FORCES: [u8; DEPTH] = [1, 2, 2, 3, 4];

impl Branch {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Branch::Item(ItemKind::Rocket) => "Roquette",
            Branch::Item(ItemKind::Mine) => "Mine",
            Branch::Item(ItemKind::Oil) => "Huile",
            Branch::Item(ItemKind::Shield) => "Bouclier",
            Branch::Item(ItemKind::Smoke) => "Fumée",
            Branch::Item(ItemKind::Booster) => "Booster",
            Branch::Item(ItemKind::Flail) => "Fléau",
            Branch::Item(ItemKind::Ball) => "Balle",
            Branch::Truck => "Vente",
            Branch::Loot => "Butin",
            Branch::Body => "Survie",
        }
    }

    /// Une branche d'un objet que le mode interdit ne sert à rien
    pub(crate) fn useful(self) -> bool {
        match self {
            Branch::Item(k) => active_mode().rules.items.allows(k),
            _ => true,
        }
    }
}

pub(crate) struct Perk {
    pub(crate) name: &'static str,
    text: &'static str,
    gives: &'static [(Stat, f32)],
}

const fn p(name: &'static str, text: &'static str, gives: &'static [(Stat, f32)]) -> Perk {
    Perk { name, text, gives }
}

impl Perk {
    /// Ce qu'il fait, avec les réglages du moment ({sac}, {garde})
    pub(crate) fn text(&self) -> String {
        self.text.replace("{sac}", &SHOP_BIG_SALE.get().to_string()).replace("{garde}", &SHOP_GUARD_TIME.get().to_string())
    }

    /// Son effet principal
    pub(crate) fn first(&self) -> (Stat, f32) {
        self.gives[0]
    }
}

use Stat::*;

/// Dans l'ordre de `BRANCHES`, cinq par branche. Un modificateur peut être
/// remplacé par un autre à la même place ; sa place est son numéro
pub(crate) const PERKS: [Perk; BRANCHES.len() * DEPTH] = [
    // Roquette
    p("Poudre sèche", "Roquettes : +10 % de dégâts.", &[(RocketDamage, 0.10)]),
    p("Charge large", "Roquettes : souffle 20 % plus large.", &[(RocketBlast, 0.20)]),
    p("Bon arrivage", "Deux fois plus de chances d'avoir des roquettes doubles ou chercheuses.", &[(RocketLuck, 1.0)]),
    p("Deuxième tir", "Une roquette de plus à chaque zone verte.", &[(RocketCount, 1.0)]),
    p("Ogive", "Roquettes : +40 % de dégâts et souffle 30 % plus large.", &[(RocketDamage, 0.40), (RocketBlast, 0.30)]),
    // Mine
    p("Mine lestée", "Mines : +10 % de dégâts.", &[(MineDamage, 0.10)]),
    p("Gros souffle", "Mines : souffle 25 % plus large.", &[(MineBlast, 0.25)]),
    p("Paire de mines", "Une mine de plus à chaque zone verte.", &[(MineCount, 1.0)]),
    p("Bouton sensible", "Une roue qui passe à côté la déclenche aussi : rayon +60 %.", &[(MineReach, 0.60)]),
    p("Champ de mines", "Deux mines de plus, et +30 % de dégâts.", &[(MineCount, 2.0), (MineDamage, 0.30)]),
    // Huile
    p("Huile épaisse", "Tes flaques restent 25 % plus longtemps.", &[(OilLife, 0.25)]),
    p("Grande flaque", "Flaques 20 % plus grandes.", &[(OilSize, 0.20)]),
    p("Bidon de réserve", "Une huile de plus à chaque zone verte.", &[(OilCount, 1.0)]),
    p("Huile tenace", "Tes flaques restent 75 % plus longtemps.", &[(OilLife, 0.75)]),
    p("Marée noire", "Flaques 40 % plus grandes, qui restent deux fois plus longtemps.", &[(OilSize, 0.40), (OilLife, 1.0)]),
    // Bouclier
    p("Pile neuve", "Bouclier 10 % plus long.", &[(ShieldTime, 0.10)]),
    p("Grosse batterie", "Bouclier 25 % plus long.", &[(ShieldTime, 0.25)]),
    p("Bouclier soigneur", "Allumer le bouclier rend 6 PV.", &[(ShieldHeal, 6.0)]),
    p("Bouclier renforcé", "Bouclier 40 % plus long, qui rend 8 PV.", &[(ShieldTime, 0.40), (ShieldHeal, 8.0)]),
    p("Forteresse", "Bouclier 60 % plus long, qui rend 15 PV.", &[(ShieldTime, 0.60), (ShieldHeal, 15.0)]),
    // Fumée
    p("Fumée dense", "Traînée de fumée 20 % plus longue.", &[(SmokeTime, 0.20)]),
    p("Grosse réserve", "Traînée de fumée 40 % plus longue.", &[(SmokeTime, 0.40)]),
    p("Brouilleur", "Après ta fumée, 4 s de plus à l'abri des chercheuses.", &[(SmokeCover, 4.0)]),
    p("Deux fumigènes", "Une fumée de plus à chaque zone verte.", &[(SmokeCount, 1.0)]),
    p("Fantôme", "Les roquettes chercheuses ne te voient plus jamais. Fumée 60 % plus longue.", &[(Unseen, 1.0), (SmokeTime, 0.60)]),
    // Booster
    p("Pare-chocs lesté", "Attaque au boost : +10 % de dégâts.", &[(RamDamage, 0.10)]),
    p("Bélier", "Attaque au boost : +25 % de dégâts.", &[(RamDamage, 0.25)]),
    p("Bon carburant", "Deux fois plus de chances d'avoir un triple booster ou un booster à volonté.", &[(BoostLuck, 1.0)]),
    p("Bidon en plus", "Une charge de booster de plus à chaque zone verte.", &[(BoostCount, 1.0)]),
    p("Écrabouilleur", "Attaque au boost : +60 % de dégâts. Toujours au moins un triple booster.", &[(RamDamage, 0.60), (BoostFloor, 2.0)]),
    // Fléau
    p("Piques affûtées", "Fléau : +10 % de dégâts.", &[(FlailDamage, 0.10)]),
    p("Chaîne solide", "La boule reste accrochée 30 % plus longtemps.", &[(FlailTime, 0.30)]),
    p("Boule lourde", "Fléau : +25 % de dégâts.", &[(FlailDamage, 0.25)]),
    p("Boule de secours", "Un fléau de plus à chaque zone verte.", &[(FlailCount, 1.0)]),
    p("Boulet royal", "Fléau : +60 % de dégâts, accroché 60 % plus longtemps.", &[(FlailDamage, 0.60), (FlailTime, 0.60)]),
    // Vente
    p("Pourboire", "30 pièces d'or de plus à chaque vente d'au moins {sac} voxels.", &[(Tip, 30.0)]),
    p("Bon prix", "+15 % d'or par voxel.", &[(SellGold, 0.15)]),
    p("Garde du corps", "40 % de dégâts en moins pendant que tu vends, et {garde} s après.", &[(Guard, 0.40)]),
    p("Marché libre", "Tu vends sur le camion dans toutes les zones, pas seulement la rouge.", &[(SellAnywhere, 1.0)]),
    p("Roi du marché", "+40 % d'or par voxel, et un booster offert à chaque vente d'au moins {sac} voxels.", &[(SellGold, 0.40), (SaleBoost, 1.0)]),
    // Butin
    p("Aimant", "Tu ramasses les voxels 25 % plus loin.", &[(PickupRadius, 0.25)]),
    p("Grand sac", "30 voxels de plus dans le sac.", &[(BagSize, 30.0)]),
    p("Prime", "60 pièces d'or par voiture éliminée.", &[(Bounty, 60.0)]),
    p("Gros aimant", "Tu ramasses les voxels 60 % plus loin.", &[(PickupRadius, 0.60)]),
    p("Chasseur de primes", "200 pièces d'or par voiture éliminée, et 50 voxels de plus dans le sac.", &[(Bounty, 200.0), (BagSize, 50.0)]),
    // Survie
    p("Tôle épaisse", "5 % de dégâts en moins.", &[(Armour, 0.05)]),
    p("Bon mécano", "Chaque voxel vendu soigne 25 % de plus.", &[(HealGain, 0.25)]),
    p("Blindage", "10 % de dégâts en moins.", &[(Armour, 0.10)]),
    p("Atelier rapide", "Garé à la station, tu récupères 4 PV par seconde.", &[(StationHeal, 4.0)]),
    p("Seconde chance", "Une vie de plus, tout de suite, et 10 % de dégâts en moins.", &[(ExtraLife, 1.0), (Armour, 0.10)]),
];

pub(crate) fn branch(perk: usize) -> Branch {
    BRANCHES[perk / DEPTH]
}

pub(crate) fn force(perk: usize) -> u8 {
    FORCES[perk % DEPTH]
}

pub(crate) fn price(perk: usize) -> u32 {
    [&SHOP_PRICE_1, &SHOP_PRICE_2, &SHOP_PRICE_3, &SHOP_PRICE_4][force(perk) as usize - 1].get().max(0.0).round() as u32
}

/// Ceux qui ouvrent celui-ci (il en suffit d'un)
pub(crate) fn needs(perk: usize) -> Vec<usize> {
    let first = perk - perk % DEPTH;
    match perk % DEPTH {
        0 => vec![],
        1 | 2 => vec![first],
        3 => vec![first + 1, first + 2],
        _ => vec![first + 3],
    }
}

pub(crate) fn has(taken: u64, perk: usize) -> bool {
    taken >> perk & 1 != 0
}

/// Peut-on l'activer dans l'arbre (prix mis à part) ?
pub(crate) fn reachable(taken: u64, perk: usize) -> bool {
    let n = needs(perk);
    !has(taken, perk) && branch(perk).useful() && (n.is_empty() || n.iter().any(|k| has(taken, *k)))
}

/// Total de cette `Stat` chez qui a pris ces modificateurs
pub(crate) fn total(taken: u64, stat: Stat) -> f32 {
    PERKS.iter().enumerate().filter(|(i, _)| has(taken, *i)).flat_map(|(_, p)| p.gives).filter(|g| g.0 == stat).map(|g| g.1).sum()
}

/// Force de la récompense d'un palier (1, 2, 3...) : petite d'abord, puis de
/// plus en plus grosse
pub(crate) fn tier_force(tier: u32) -> u8 {
    (1 + tier.saturating_sub(1) / 2).min(4) as u8
}

/// Or gagné en tout pour atteindre ce palier (0 : le départ)
pub(crate) fn tier_gold(tier: u32) -> f32 {
    let n = tier as f32;
    SHOP_TIER_FIRST.get() * n + SHOP_TIER_STEP.get() * n * (n - 1.0) / 2.0
}

/// Palier atteint avec cet or
pub(crate) fn tier_of(earned: f32) -> u32 {
    (1..=PERKS.len() as u32).take_while(|t| earned >= tier_gold(*t) - 0.01).count() as u32
}

/// Trois récompenses au choix pour ce palier : de sa force, de branches
/// différentes ; s'il n'en reste pas assez, d'une force voisine
pub(crate) fn draw_offer(taken: u64, tier: u32, seed: &mut u32) -> Vec<u8> {
    let want = tier_force(tier) as i32;
    let mut offer: Vec<u8> = Vec::new();
    for gap in 0..4 {
        for other in [false, true] {
            // (d'abord des branches différentes)
            let mut pool: Vec<usize> = (0..PERKS.len()).filter(|k| !has(taken, *k) && branch(*k).useful() && (force(*k) as i32 - want).abs() == gap).collect();
            while offer.len() < 3 && !pool.is_empty() {
                let k = pool.swap_remove(((rand01(seed) * pool.len() as f32) as usize).min(pool.len() - 1));
                let same = offer.iter().any(|o| *o as usize / DEPTH == k / DEPTH);
                if !offer.contains(&(k as u8)) && (other || !same) {
                    offer.push(k as u8);
                }
            }
        }
    }
    offer
}
