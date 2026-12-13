//! Réseau : sockets, format des paquets, traitement des messages.

use crate::*;

#[derive(Clone, Copy)]
pub(crate) enum Role {
    Host,
    Client(SocketAddr),
}

pub(crate) struct Peer {
    pub(crate) index: u8,
    pub(crate) last_seen: Instant,
}

#[derive(Resource)]
pub(crate) struct Net {
    pub(crate) socket: UdpSocket,
    pub(crate) role: Role,
    pub(crate) my_index: Option<u8>,
    pub(crate) my_state: CarState,
    /// Hôte uniquement : les clients connectés
    pub(crate) peers: HashMap<SocketAddr, Peer>,
    pub(crate) next_index: u8,
    /// Les autres joueurs (index -> dernier état reçu)
    pub(crate) remote: HashMap<u8, (CarState, Instant)>,
    pub(crate) send_timer: Timer,
    /// Objets en jeu sur la piste : simulés par l'hôte, répliqués aux clients
    pub(crate) oil: Vec<OilSlick>,
    pub(crate) rockets: Vec<RocketObj>,
    pub(crate) next_item_id: u32,
    /// Explosions à traiter localement (cratère, effet, dégâts éventuels)
    pub(crate) booms: Vec<Vec2>,
    /// Réseau actif : seulement en partie multijoueur (rien n'est envoyé ni
    /// reçu dans les menus ou en solo)
    pub(crate) enabled: bool,
    /// Rôle donné au lancement (hôte, ou client avec `join <ip>`)
    pub(crate) launch_role: Role,
}

impl Net {
    pub(crate) fn new() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let (role, bind_addr) = match args.get(1).map(String::as_str) {
            Some("join") => {
                let host = args
                    .get(2)
                    .expect("usage : cargo run --release -- join <ip-de-l-hote>");
                let target = if host.contains(':') {
                    host.clone()
                } else {
                    format!("{host}:{PORT}")
                };
                let server: SocketAddr = target.parse().expect("adresse IP invalide");
                (Role::Client(server), "0.0.0.0:0".to_string())
            }
            _ => (Role::Host, format!("0.0.0.0:{PORT}")),
        };

        let socket = UdpSocket::bind(&bind_addr).expect("impossible d'ouvrir le port UDP");
        socket.set_nonblocking(true).expect("socket non bloquante");

        Net {
            socket,
            role,
            my_index: if matches!(role, Role::Host) { Some(0) } else { None },
            my_state: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            peers: HashMap::new(),
            next_index: 1,
            remote: HashMap::new(),
            send_timer: Timer::from_seconds(1.0 / SEND_HZ, TimerMode::Repeating),
            oil: Vec::new(),
            rockets: Vec::new(),
            next_item_id: 0,
            booms: Vec::new(),
            enabled: false,
            launch_role: role,
        }
    }
}

pub(crate) fn write_state(out: &mut Vec<u8>, s: &CarState) {
    for v in s {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

pub(crate) fn read_state(b: &[u8]) -> CarState {
    let f = |i: usize| f32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    [f(0), f(4), f(8), f(12), f(16), f(20), f(24), f(28), f(32)]
}

pub(crate) fn handle_packet(net: &mut Net, data: &[u8], from: SocketAddr) {
    let Some(&tag) = data.first() else { return };
    let body = &data[1..];
    let is_host = matches!(net.role, Role::Host);

    match (is_host, tag) {
        // ── Hôte : un client dit bonjour ──
        (true, TAG_HELLO) => {
            if !net.peers.contains_key(&from) {
                let index = net.next_index;
                net.next_index = net.next_index.wrapping_add(1).max(1);
                net.peers.insert(from, Peer { index, last_seen: Instant::now() });
            }
            let peer = net.peers.get_mut(&from).unwrap();
            peer.last_seen = Instant::now();
            let index = peer.index;
            let _ = net.socket.send_to(&[TAG_WELCOME, index], from);
        }
        // ── Hôte : un client envoie sa position ──
        (true, TAG_STATE) if body.len() >= 36 => {
            if let Some(peer) = net.peers.get_mut(&from) {
                peer.last_seen = Instant::now();
                let index = peer.index;
                net.remote.insert(index, (read_state(body), Instant::now()));
            }
        }
        // ── Client : l'hôte nous attribue un numéro ──
        (false, TAG_WELCOME) if !body.is_empty() => {
            net.my_index = Some(body[0]);
        }
        // ── Client : positions de tous les joueurs ──
        (false, TAG_SNAPSHOT) => {
            for chunk in body.chunks_exact(37) {
                let index = chunk[0];
                if Some(index) != net.my_index {
                    net.remote
                        .insert(index, (read_state(&chunk[1..]), Instant::now()));
                }
            }
        }
        // ── Hôte : un joueur utilise un objet (huile ou roquette) ──
        (true, TAG_USE_ITEM) if body.len() >= 17 => {
            let subtype = body[0];
            let f = |i: usize| f32::from_le_bytes(body[i..i + 4].try_into().unwrap());
            let pos = Vec2::new(f(1), f(5));
            let dir = Vec2::new(f(9), f(13));
            let style = body.get(17).copied().unwrap_or(0);
            spawn_item(net, subtype, pos, dir, style);
        }
        // ── Hôte : un joueur signale qu'il vient d'être touché par une roquette ──
        (true, TAG_HIT) if body.len() >= 4 => {
            let id = u32::from_le_bytes(body[0..4].try_into().unwrap());
            net.rockets.retain(|r| r.id != id);
        }
        // ── Client : une roquette a explosé ──
        (false, TAG_BOOM) if body.len() >= 8 => {
            let f = |i: usize| f32::from_le_bytes(body[i..i + 4].try_into().unwrap());
            net.booms.push(Vec2::new(f(0), f(4)));
        }
        // ── Client : liste à jour des flaques d'huile et des roquettes ──
        (false, TAG_ITEMS) => {
            let mut i = 0usize;
            let f = |b: &[u8], i: usize| f32::from_le_bytes(b[i..i + 4].try_into().unwrap());

            let Some(&oil_count) = body.get(i) else { return };
            i += 1;
            let mut oil = Vec::new();
            for _ in 0..oil_count {
                if body.len() < i + 12 {
                    break;
                }
                let id = u32::from_le_bytes(body[i..i + 4].try_into().unwrap());
                let pos = Vec2::new(f(body, i + 4), f(body, i + 8));
                oil.push(OilSlick { id, pos, spawned: Instant::now(), life: OIL_LIFETIME });
                i += 12;
            }
            net.oil = oil;

            let Some(&rocket_count) = body.get(i) else { return };
            i += 1;
            let mut rockets = Vec::new();
            for _ in 0..rocket_count {
                if body.len() < i + 21 {
                    break;
                }
                let id = u32::from_le_bytes(body[i..i + 4].try_into().unwrap());
                let pos = Vec2::new(f(body, i + 4), f(body, i + 8));
                let dir = Vec2::new(f(body, i + 12), f(body, i + 16));
                let style = body[i + 20];
                rockets.push(RocketObj { id, pos, dir, spawned: Instant::now(), style });
                i += 21;
            }
            net.rockets = rockets;
        }
        _ => {}
    }
}

/// État réseau d'une voiture : position, rotation complète, état
pub(crate) fn make_state(tf: &Transform, status: f32, model: u8) -> CarState {
    make_state_boost(tf, status, model, false)
}

/// Même chose, en disant si la voiture est sous booster (les autres doivent
/// le savoir : un choc au boost projette la voiture percutée). Codé dans la
/// valeur du modèle : modèle + `STATE_BOOST_FLAG`.
pub(crate) fn make_state_boost(tf: &Transform, status: f32, model: u8, boosting: bool) -> CarState {
    let p = tf.translation;
    let q = tf.rotation;
    let m = model as f32 + if boosting { STATE_BOOST_FLAG } else { 0.0 };
    [p.x, p.y, p.z, q.x, q.y, q.z, q.w, status, m]
}

/// Modèle de voiture et booster, d'après l'état réseau
pub(crate) fn model_and_boost(s: &CarState) -> (u8, bool) {
    let v = s[8].max(0.0);
    let boosting = v >= STATE_BOOST_FLAG;
    let m = if boosting { v - STATE_BOOST_FLAG } else { v };
    ((m as u8).min(car_count().saturating_sub(1)), boosting)
}

/// L'état réseau d'une voiture code aussi l'état de ses pièces :
/// statut + 10 × pièces (voir `CarDamage`). Statut seul :
pub(crate) fn status_base(s: f32) -> f32 {
    s.rem_euclid(10.0)
}

/// État des pièces codé dans le statut réseau d'une voiture
pub(crate) fn damage_mask_of(s: f32) -> u8 {
    ((s / 10.0).floor().max(0.0) as u8) & DMG_ALL
}
