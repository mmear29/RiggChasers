//! Survie 2 (règle `shop` d'un mode) : on vend des voxels sur le plateau du
//! camion en zone rouge ; chacun soigne et rapporte de l'or. L'or gagné en
//! tout fait passer des paliers : chacun donne, à la station, une récompense à
//! choisir parmi trois. L'or qu'on a en poche achète des modificateurs dans un
//! arbre de compétences (`perks.rs`).
//!
//! Garé à la station (4 roues sur son sol, une seconde), on n'a plus de collisions, et l'écran de la
//! station s'ouvre (`screen.rs`). Sur un circuit sans station (la planète), il
//! s'ouvre sur le plateau du camion, à l'arrêt, s'il y a quelque chose à prendre.
//!
//! Chaque PC s'occupe de ses voitures (`Perks`) ; les modificateurs de toutes
//! voyagent (`TAG_PERKS`), et `perk(voiture, Stat)` les donne partout, en un
//! instant : l'effet d'une roquette dépend de qui l'a tirée. Tout repart de
//! zéro à chaque partie et à chaque manche.

pub(crate) mod beam;
pub(crate) mod loot;
pub(crate) mod perks;
pub(crate) mod prizes;
pub(crate) mod screen;

use crate::*;
pub(crate) use perks::Stat;
use perks::*;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

/// Or et modificateurs d'une voiture simulée ici
#[derive(Component, Clone, Debug, Default)]
pub(crate) struct Perks {
    /// En poche, et gagné depuis le début de la manche
    pub(crate) gold: f32,
    pub(crate) earned: f32,
    /// Modificateurs pris (un bit chacun, dans l'ordre de `PERKS`)
    pub(crate) taken: u64,
    /// Paliers dont on a pris la récompense
    pub(crate) claimed: u32,
    /// Récompenses proposées en ce moment
    pub(crate) offer: Vec<u8>,
    /// À la station (ou au comptoir du camion)
    pub(crate) parked: bool,
    /// Sans collisions : garée, ou repartie mais encore dans une autre voiture
    pub(crate) ghost: bool,
    /// Écran de la station ouvert, ou refermé jusqu'à ce qu'on reparte
    pub(crate) open: bool,
    pub(crate) left: bool,
    /// Ce qu'on regarde dans cet écran
    pub(crate) focus: screen::Focus,
    pub(crate) shown: u8,
    /// Dernier gain et son âge (s), et depuis quand un palier est passé (HUD)
    pub(crate) gain: (f32, f32),
    pub(crate) tier_age: f32,
    /// « Garde du corps » : temps de protection qu'il reste (s)
    guard: f32,
    /// Ventes faites, de 1 à 15 puis de nouveau 1 (0 : aucune)
    sales: u8,
    /// Primes déjà reçues (`prizes.rs`)
    prized: Option<u32>,
    kills: Option<u32>,
    life: bool,
    mending: f32,
    seed: u32,
    /// PNJ : temps avant son prochain choix (s)
    wait: f32,
}

impl Perks {
    pub(crate) fn earn(&mut self, gold: f32) {
        let before = self.tier();
        self.gold += gold;
        self.earned += gold;
        let fresh = if self.gain.1 < 1.2 { self.gain.0 } else { 0.0 };
        self.gain = (fresh + gold, 0.0);
        if self.tier() > before {
            self.tier_age = 0.0;
        }
    }

    /// Elle vend en ce moment : protégée, et encore un peu après
    pub(crate) fn selling(&mut self) {
        self.guard = SHOP_GUARD_TIME.get().max(0.1);
    }

    /// Un sac vendu : tout le circuit le voit (`beam.rs`)
    pub(crate) fn sold(&mut self) {
        self.sales = self.sales % 15 + 1;
    }

    /// Part des dégâts qu'elle ne prend pas
    fn armour(&self) -> f32 {
        total(self.taken, Stat::Armour) + if self.guard > 0.0 { total(self.taken, Stat::Guard) } else { 0.0 }
    }

    pub(crate) fn tier(&self) -> u32 {
        tier_of(self.earned)
    }

    /// Récompenses de palier à prendre
    pub(crate) fn pending(&self) -> u32 {
        if self.taken == EVERY { 0 } else { self.tier().saturating_sub(self.claimed) }
    }

    /// Chemin fait vers le palier suivant (0 à 1)
    pub(crate) fn progress(&self) -> f32 {
        let (from, to) = (tier_gold(self.tier()), tier_gold(self.tier() + 1));
        ((self.earned - from) / (to - from).max(1.0)).clamp(0.0, 1.0)
    }

    pub(crate) fn can_buy(&self, perk: usize) -> bool {
        reachable(self.taken, perk) && self.gold + 0.01 >= price(perk) as f32
    }

    /// A-t-elle quelque chose à faire à la station ?
    pub(crate) fn wants_shop(&self) -> bool {
        self.pending() > 0 || (0..PERKS.len()).any(|k| self.can_buy(k))
    }

    /// Prend une des trois récompenses du palier
    pub(crate) fn claim(&mut self, k: usize) -> bool {
        let Some(perk) = self.offer.get(k).copied().filter(|_| self.pending() > 0) else { return false };
        self.taken |= 1 << perk;
        self.claimed += 1;
        self.offer.clear();
        true
    }

    pub(crate) fn buy(&mut self, perk: usize) -> bool {
        if !self.can_buy(perk) {
            return false;
        }
        self.gold = (self.gold - price(perk) as f32).max(0.0);
        self.taken |= 1 << perk;
        true
    }

    /// Prépare les trois récompenses du prochain palier
    fn stock(&mut self) {
        if self.pending() > 0 && self.offer.iter().all(|k| has(self.taken, *k as usize)) {
            self.offer = draw_offer(self.taken, self.claimed + 1, &mut self.seed);
        }
    }
}

/// Tous les modificateurs pris
const EVERY: u64 = (1 << PERKS.len()) - 1;

// ───────────────────────── Vu de partout ─────────────────────────

static ON: AtomicBool = AtomicBool::new(false);
/// Modificateurs de chaque voiture (sa place dans la course) ; le dernier bit
/// dit qu'elle est garée
static BOOK: [AtomicU64; 256] = [const { AtomicU64::new(0) }; 256];
const PARKED: u64 = 1 << 63;
/// ... et quatre autres, combien de sacs elle a vendus (`Perks::sales`)
const SALES: u32 = 56;
/// Un écran de station est ouvert pour un joueur d'ici : Échap le ferme, et
/// Entrée y sert à choisir
static SCREEN: AtomicBool = AtomicBool::new(false);

/// Le mode en cours a-t-il une boutique ?
pub(crate) fn shop_on() -> bool {
    ON.load(Relaxed)
}

pub(crate) fn screen_open() -> bool {
    SCREEN.load(Relaxed)
}

/// Ce que ses modificateurs donnent à cette voiture (0 : rien)
pub(crate) fn perk(slot: u8, stat: Stat) -> f32 {
    match BOOK[slot as usize].load(Relaxed) & EVERY {
        0 => 0.0,
        taken => total(taken, stat),
    }
}

/// Combien de sacs cette voiture a vendus (de 1 à 15, puis de nouveau 1)
pub(crate) fn sales(slot: u8) -> u8 {
    (BOOK[slot as usize].load(Relaxed) >> SALES) as u8 & 15
}

/// Garée à la boutique : on passe à travers
pub(crate) fn parked(slot: u8) -> bool {
    BOOK[slot as usize].load(Relaxed) & PARKED != 0
}

/// Peut-elle vendre ses voxels, le camion étant dans cette zone ?
pub(crate) fn can_sell(slot: u8, zone: Zone) -> bool {
    zone == Zone::Use || perk(slot, Stat::SellAnywhere) > 0.0
}

/// Des modificateurs reçus du réseau (voiture, puis huit octets)
pub(crate) fn read_perks(body: &[u8]) -> Vec<(u8, u64)> {
    body.chunks_exact(9).map(|b| (b[0], u64::from_le_bytes(b[1..9].try_into().unwrap()) & (EVERY | 15 << SALES))).collect()
}

// ───────────────────────── Système ─────────────────────────

pub(crate) struct ShopPlugin;

impl Plugin for ShopPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_sounds)
            .add_systems(Update, open_book.after(crate::ai::manage_bots).before(GameSet::Input))
            .add_systems(
                Update,
                (park, earn_bounties, run_shop, bots_shop, screen::shop_keys.run_if(in_state(AppState::Playing)))
                    .chain()
                    .after(crate::world::station::detect_parking)
                    .before(GameSet::Hud)
                    .run_if(shop_on)
                    // (paramètres ouverts : en ligne, la partie continue)
                    .run_if(|screen: Res<State<AppState>>, ret: Res<SettingsReturn>| *screen.get() == AppState::Playing || ret.in_game(&screen)),
            )
            .add_systems(Update, screen::draw_shop.after(crate::ui::race_hud::race_hud).run_if(resource_exists::<bevy_egui::EguiUserTextures>))
            .add_systems(Update, prizes::share_prizes.after(GameSet::Items).before(GameSet::Hud).run_if(shop_on))
            .add_systems(Update, beam::sale_beams.after(run_shop).after(GameSet::NetReceive).before(GameSet::Hud).run_if(resource_exists::<FxAssets>))
            .add_systems(Update, (send_perks, loot::share_loot).in_set(GameSet::NetSend).run_if(shop_on))
            .add_systems(Update, loot::show_loot.after(GameSet::NetReceive).before(GameSet::Truck).run_if(resource_exists::<FxAssets>));
    }
}

#[derive(Resource)]
struct ShopSounds {
    tier: Handle<AudioSource>,
    take: Handle<AudioSource>,
}

fn load_sounds(mut commands: Commands, assets: Res<AssetServer>) {
    let sound = |f: &str| assets.load(asset_path(f));
    commands.insert_resource(ShopSounds { tier: sound("sounds/niveau.ogg"), take: sound("sounds/plein.ogg") });
}

/// Au début de chaque image : le mode a-t-il une boutique, tout est-il à
/// remettre à zéro, et les modificateurs de chacun
#[allow(clippy::type_complexity)]
fn open_book(setup: Res<MatchSetup>, mut net: ResMut<Net>, mut all: ParamSet<(Query<(&DrivenCar, &mut Perks, &mut Health)>, Query<&Perks, With<Seat>>)>, mut epoch: Local<u32>) {
    let screen = all.p1().iter().any(|p| p.open);
    let mut cars = all.p0();
    let on = setup.in_match && active_mode().rules.shop && !in_sandbox();
    let was = ON.swap(on, Relaxed);
    if *epoch != setup.epoch || was != on {
        *epoch = setup.epoch;
        net.perks.clear();
        SCREEN.store(false, Relaxed);
        for (car, mut perks, mut health) in &mut cars {
            let seed = setup.seed.unwrap_or_else(crate::ai::seed_from_clock);
            *perks = Perks { seed: seed.wrapping_add(car.slot as u32 + 1).wrapping_mul(2_654_435_761) | 1, gain: (0.0, 99.0), tier_age: 99.0, ..default() };
            health.armour = 0.0;
        }
        BOOK.iter().for_each(|b| b.store(0, Relaxed));
    }
    if !on {
        return;
    }
    for (slot, taken) in &net.perks {
        BOOK[*slot as usize].store(*taken, Relaxed);
    }
    SCREEN.store(screen, Relaxed);
    for (car, perks, mut health) in &mut cars {
        BOOK[car.slot as usize].store(perks.taken | (perks.sales as u64) << SALES | if perks.ghost { PARKED } else { 0 }, Relaxed);
        health.armour = perks.armour();
    }
}

/// Qui est garé à la station : plus de collisions tant qu'il y est, et encore
/// en repartant tant qu'il est dans une autre voiture
#[allow(clippy::type_complexity)]
fn park(
    active: Res<ActiveCircuit>,
    mut cars: Query<(Entity, &Transform, &DrivenCar, &Health, &VehicleBody, Option<&crate::world::station::ParkState>, &mut Perks)>,
    remotes: Query<(&Transform, &RemoteMotion), (With<RemoteCar>, Without<DrivenCar>)>,
    (mut stops, setup, time, ground): (Local<Option<(u32, usize, bool)>>, Res<MatchSetup>, Res<Time>, Res<Ground>),
) {
    // (stations utilisables : comptées une fois par circuit)
    let known = std::sync::Arc::as_ptr(&layout()) as usize;
    if stops.is_none_or(|s| (s.0, s.1) != (setup.epoch, known)) {
        *stops = Some((setup.epoch, known, !usable_stations(&active.data.stations).is_empty()));
    }
    let station = stops.is_some_and(|s| s.2);
    let solid: Vec<(Entity, Vec3)> = cars.iter().filter(|c| !c.2.out && !c.6.parked).map(|c| (c.0, c.1.translation)).collect();
    let far: Vec<Vec3> = remotes.iter().filter(|r| !r.1.parked).map(|r| r.0.translation).collect();
    for (e, tf, car, health, body, bay, mut perks) in &mut cars {
        let alive = !car.out && !health.dead && !body.flipped;
        let at_station = alive && bay.is_some_and(|b| b.parked);
        // (à l'arrêt par rapport au plateau)
        let still = ground.obstacles.first().is_some_and(|o| o.velocity_at(tf.translation.x, tf.translation.z).distance(body.vel.xz()) < 2.0);
        // (sans station sur le circuit : au camion, s'il y a quelque chose à prendre)
        let at_truck = alive && !station && health.healing && (perks.open || still) && (perks.open || perks.wants_shop());
        perks.parked = at_station || at_truck;
        let inside = |p: &Vec3| p.distance_squared(tf.translation) < 4.6 * 4.6;
        let stuck = perks.ghost && alive && (solid.iter().any(|(o, p)| *o != e && inside(p)) || far.iter().any(inside));
        perks.ghost = at_station || stuck;
        if !perks.parked {
            (perks.open, perks.left) = (false, false);
        }
        perks.gain.1 += time.delta_secs();
        perks.tier_age += time.delta_secs();
        perks.guard = (perks.guard - time.delta_secs()).max(0.0);
    }
}

/// Primes : une voiture éliminée par la nôtre, d'après le tableau des scores
fn earn_bounties(board: Res<Scoreboard>, event: Res<TruckEvent>, mut cars: Query<(&DrivenCar, &mut Perks)>) {
    for (car, mut perks) in &mut cars {
        let Some(kills) = board.rows.get(&car.slot).map(|r| r.kills as u32) else { continue };
        let new = kills.saturating_sub(perks.kills.unwrap_or(kills));
        perks.kills = Some(kills);
        let bounty = perk(car.slot, Stat::Bounty);
        if new > 0 && bounty > 0.0 {
            perks.earn(bounty * new as f32 * event.reward());
        }
    }
}

/// Récompenses prêtes, effets immédiats, soins à la station, sons
fn run_shop(
    time: Res<Time>,
    mut commands: Commands,
    (sounds, settings, listener): (Res<ShopSounds>, Res<Settings>, Res<Listener>),
    mut cars: Query<(Entity, &Transform, &DrivenCar, &mut Perks, &mut Health, &mut Lives, Has<Seat>)>,
    mut heard: Local<HashMap<Entity, (u64, u32)>>,
) {
    for (e, tf, car, mut perks, mut health, mut lives, player) in &mut cars {
        perks.stock();
        if !perks.life && total(perks.taken, Stat::ExtraLife) > 0.0 {
            perks.life = true;
            if lives.0 != LIVES_UNLIMITED && !car.out {
                lives.0 += 1;
            }
        }
        if perks.parked && perks.ghost {
            perks.mending += total(perks.taken, Stat::StationHeal) * time.delta_secs();
            if perks.mending >= 1.0 {
                health.mend(perks.mending as i32);
                perks.mending = perks.mending.fract();
            }
        }
        let now = (perks.taken, perks.tier());
        let was = heard.insert(e, now).unwrap_or(now);
        let g = SHOP_VOLUME.get() * settings.sfx_gain() * listener.gain_at(tf.translation);
        if now.0 & !was.0 != 0 {
            play_at(&mut commands, &sounds.take, 0.8 * g, 1.1);
        }
        if now.1 > was.1 && player {
            play_at(&mut commands, &sounds.tier, 0.7 * g, 1.0);
        }
    }
    heard.retain(|e, _| cars.contains(*e));
}

/// Un PNJ garé fait ses choix comme un joueur, un à la fois
fn bots_shop(time: Res<Time>, mut bots: Query<(&crate::ai::Bot, &DrivenCar, &mut Perks)>) {
    for (bot, car, mut perks) in &mut bots {
        if !perks.parked {
            perks.wait = SHOP_BOT_WAIT.get();
            continue;
        }
        perks.wait -= time.delta_secs();
        if perks.wait > 0.0 {
            continue;
        }
        perks.wait = SHOP_BOT_WAIT.get() * (0.7 + 0.6 * rand01(&mut perks.seed));
        // (bagarreur : objets ; prudent : survie et vente)
        let fierce = bot.profile.aggression;
        let taste = |k: usize, seed: &mut u32| {
            let own = match branch(k) {
                Branch::Item(ItemKind::Rocket | ItemKind::Mine | ItemKind::Flail | ItemKind::Booster) => 0.4 + fierce,
                Branch::Item(_) => 0.7,
                _ => 1.3 - fierce * 0.5,
            };
            force(k) as f32 * 0.6 + own + rand01(seed) * 0.8
        };
        if perks.pending() > 0 && !perks.offer.is_empty() {
            let offer = perks.offer.clone();
            let mut seed = perks.seed;
            let marks: Vec<f32> = offer.iter().map(|k| taste(*k as usize, &mut seed)).collect();
            perks.seed = seed;
            let best = (0..marks.len()).max_by(|a, b| marks[*a].total_cmp(&marks[*b])).unwrap_or(0);
            if perks.claim(best) {
                info!("{} (voiture {}) : palier {}, {}", bot.name, car.slot, perks.claimed, PERKS[offer[best] as usize].name);
            }
            continue;
        }
        let mut seed = perks.seed;
        let best = (0..PERKS.len()).filter(|k| perks.can_buy(*k)).map(|k| (taste(k, &mut seed), k)).max_by(|a, b| a.0.total_cmp(&b.0));
        perks.seed = seed;
        if let Some((_, k)) = best {
            if perks.buy(k) {
                info!("{} (voiture {}) : achète {} ({} or)", bot.name, car.slot, PERKS[k].name, price(k));
            }
        }
    }
}

/// Réseau : chacun envoie ceux de ses voitures, l'hôte ceux de tout le monde,
/// deux fois par seconde et à chaque changement
fn send_perks(time: Res<Time<Real>>, net: Res<Net>, cars: Query<(&DrivenCar, &Perks)>, mut state: Local<(f32, u64)>) {
    if !net.enabled || net.world == 0 || net.world == WORLD_SANDBOX {
        return;
    }
    let mut all: Vec<(u8, u64)> = cars.iter().filter(|c| c.0.placed_as.is_some()).map(|(c, p)| (c.slot, p.taken | (p.sales as u64) << SALES)).collect();
    if matches!(net.role, Role::Host) {
        all.extend(net.perks.iter().map(|(s, t)| (*s, *t)));
    }
    let print = all.iter().fold(0_u64, |h, (s, t)| h.wrapping_add((t ^ *s as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(*s as u32)));
    state.0 += time.delta_secs();
    if all.is_empty() || state.0 < 0.5 && state.1 == print {
        return;
    }
    *state = (0.0, print);
    let mut msg = vec![TAG_PERKS];
    for (slot, taken) in all {
        msg.push(slot);
        msg.extend_from_slice(&taken.to_le_bytes());
    }
    match net.role {
        Role::Host => net.peers.keys().for_each(|a| net.send(&msg, *a)),
        Role::Client(host) => net.send(&msg, host),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chaque branche s'ouvre du haut vers le bas, et tout s'atteint
    #[test]
    fn l_arbre_s_ouvre_en_entier() {
        let mut taken = 0_u64;
        for _ in 0..DEPTH {
            for k in 0..PERKS.len() {
                if reachable(taken, k) {
                    taken |= 1 << k;
                }
            }
        }
        assert_eq!(taken, EVERY);
        assert!(!reachable(0, 4), "le fond d'une branche ne s'ouvre pas d'emblée");
    }

    /// Récompenses de plus en plus fortes, trois différentes
    #[test]
    fn les_paliers_montent_en_force() {
        let mut seed = 5;
        let mut last = 0;
        for tier in 1..=10 {
            let offer = draw_offer(0, tier, &mut seed);
            assert_eq!(offer.len(), 3);
            assert!(offer.iter().all(|k| force(*k as usize) == tier_force(tier)));
            assert!((0..3).all(|a| (0..a).all(|b| branch(offer[a] as usize) != branch(offer[b] as usize))));
            assert!(tier_force(tier) >= last);
            last = tier_force(tier);
        }
        assert_eq!((tier_force(1), last), (1, 4));
        // (presque tout pris : on propose ce qui reste)
        assert_eq!(draw_offer(EVERY & !0b11, 1, &mut seed).len(), 2);
        assert!(draw_offer(EVERY, 9, &mut seed).is_empty());
    }

    #[test]
    fn l_or_achete_et_les_paliers_se_reclament() {
        let mut p = Perks { seed: 3, ..default() };
        p.earn(tier_gold(2));
        assert_eq!((p.tier(), p.pending()), (2, 2));
        p.stock();
        assert!(p.claim(1) && !p.claim(0));
        assert_eq!(p.pending(), 1);
        // (l'or dépensé ne fait pas reculer les paliers)
        let k = (0..PERKS.len()).step_by(DEPTH).find(|k| !has(p.taken, *k)).unwrap();
        let gold = p.gold;
        assert!(p.buy(k) && !p.buy(k));
        assert_eq!((gold - p.gold) as u32, price(k));
        assert_eq!(p.tier(), 2);
    }

    /// « Garde du corps » ne protège que pendant la vente et un peu après
    #[test]
    fn la_vente_est_gardee() {
        let guard = PERKS.iter().position(|p| p.first().0 == Stat::Guard).unwrap();
        let mut p = Perks { taken: 1 << guard, ..default() };
        assert_eq!(p.armour(), 0.0);
        p.selling();
        assert_eq!(p.armour(), PERKS[guard].first().1);
        assert_eq!(Perks { guard: 1.0, ..default() }.armour(), 0.0, "sans le modificateur, rien");
    }

    /// Les textes donnent les vrais réglages
    #[test]
    fn les_textes_sont_complets() {
        assert!(PERKS.iter().all(|p| !p.text().contains('{')));
        assert!(PERKS.iter().any(|p| p.text().contains(&format!("{} voxels", SHOP_BIG_SALE.get()))));
    }

    #[test]
    fn les_modificateurs_voyagent() {
        let mut msg = vec![7_u8];
        msg.extend_from_slice(&(PARKED | 0b1011).to_le_bytes());
        assert_eq!(read_perks(&msg), vec![(7, 0b1011)]);
        assert!(read_perks(&msg[..6]).is_empty());
    }
}
