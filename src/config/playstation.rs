//! Manettes PlayStation lues directement (USB et Bluetooth), sans passer par
//! l'interface de Windows que Bevy utilise : sur certains PC, elle n'annonce
//! aucune manette alors que la DualSense marche très bien.
//!
//! Un fil d'exécution cherche les manettes, un autre par manette écoute ses
//! messages. Le jeu les présente à Bevy comme n'importe quelle manette : tout
//! le reste (touches, menus, conduite) ne voit pas la différence. On ne lui
//! envoie que les vibrations (ni lumière, ni gâchettes, ni son).
//! Si Windows annonce aussi la manette, on lui laisse la place, sauf pour les
//! vibrations, qu'il ne sait pas faire sur une manette PlayStation.

use crate::*;

/// Une manette lue directement
#[derive(Component)]
pub(crate) struct DirectPad;

/// Fait vibrer une manette PlayStation (sans effet sur les autres)
#[derive(Event, Clone, Copy)]
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) struct PadRumble {
    pub(crate) gamepad: Entity,
    pub(crate) duration: std::time::Duration,
    /// Force du gros moteur (grave) et du petit (aigu), 0..1
    pub(crate) strong: f32,
    pub(crate) weak: f32,
}

pub(crate) struct PlayStationPlugin;

impl Plugin for PlayStationPlugin {
    #[cfg(not(windows))]
    fn build(&self, _: &mut App) {}

    #[cfg(windows)]
    fn build(&self, app: &mut App) {
        app.insert_resource(windows_pads::start())
            .add_systems(PreUpdate, windows_pads::feed.before(bevy::input::InputSystem))
            .add_systems(PostUpdate, windows_pads::rumble);
    }
}

#[cfg(windows)]
mod windows_pads {
    use super::{DirectPad, PadRumble};
    use bevy::input::gamepad::{
        GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent, RawGamepadButtonChangedEvent, RawGamepadEvent,
    };
    use bevy::prelude::*;
    use bevy::utils::HashMap;
    use std::collections::HashSet;
    use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
    use std::sync::{Arc, Mutex};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};
    use windows::core::PCWSTR;
    use windows::Win32::Devices::DeviceAndDriverInstallation::*;
    use windows::Win32::Devices::HumanInterfaceDevice::*;
    use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE};
    use windows::Win32::Storage::FileSystem::*;

    const SONY: u16 = 0x054C;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Model {
        Ps4,
        Ps5,
    }

    fn model(product: u16) -> Option<(Model, &'static str)> {
        match product {
            0x0CE6 => Some((Model::Ps5, "DualSense (PS5)")),
            0x0DF2 => Some((Model::Ps5, "DualSense Edge (PS5)")),
            0x05C4 | 0x09CC => Some((Model::Ps4, "DualShock 4 (PS4)")),
            _ => None,
        }
    }

    /// Ordre des boutons dans `PadState::buttons` (un bit chacun)
    const BUTTONS: [GamepadButton; 15] = [
        GamepadButton::West,
        GamepadButton::South,
        GamepadButton::East,
        GamepadButton::North,
        GamepadButton::LeftTrigger,
        GamepadButton::RightTrigger,
        GamepadButton::Select,
        GamepadButton::Start,
        GamepadButton::LeftThumb,
        GamepadButton::RightThumb,
        GamepadButton::Mode,
        GamepadButton::DPadUp,
        GamepadButton::DPadRight,
        GamepadButton::DPadDown,
        GamepadButton::DPadLeft,
    ];
    const AXES: [GamepadAxis; 4] = [GamepadAxis::LeftStickX, GamepadAxis::LeftStickY, GamepadAxis::RightStickX, GamepadAxis::RightStickY];
    const TRIGGERS: [GamepadButton; 2] = [GamepadButton::LeftTrigger2, GamepadButton::RightTrigger2];

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    struct PadState {
        /// Sticks : gauche x, y, droit x, y (128 = centre, 0 = gauche ou haut)
        sticks: [u8; 4],
        triggers: [u8; 2],
        buttons: u16,
    }

    impl PadState {
        const REST: PadState = PadState { sticks: [128; 4], triggers: [0; 2], buttons: 0 };

        /// Valeur d'un stick, -1..1, vers le haut et la droite en positif
        fn axis(&self, i: usize) -> f32 {
            let v = ((self.sticks[i] as f32 - 128.0) / 127.0).max(-1.0);
            if i % 2 == 1 { -v } else { v }
        }
    }

    /// Lit un message de la manette. `None` : un message d'un autre genre.
    fn parse(m: Model, bluetooth: bool, r: &[u8]) -> Option<PadState> {
        // où sont les sticks, les gâchettes et les boutons
        let (s, t, b) = match (m, *r.first()?, bluetooth) {
            (Model::Ps5, 0x01, false) => (1, 5, 8),
            (Model::Ps5, 0x31, true) => (2, 6, 9),
            (Model::Ps4, 0x01, false) => (1, 8, 5),
            (Model::Ps4, 0x11, true) => (3, 10, 7),
            // en Bluetooth, tant que personne ne demande plus : un message court
            // que la PS4 et la PS5 écrivent pareil
            (_, 0x01, true) => (1, 8, 5),
            _ => return None,
        };
        if r.len() < b.max(t) + 3 {
            return None;
        }
        let (b0, b1, b2) = (r[b] as u16, r[b + 1] as u16, r[b + 2] as u16);
        // croix : 0 = haut, puis dans le sens des aiguilles, 8 = relâchée
        let cross: u16 = match b0 & 0x0F {
            0 => 0b0001,
            1 => 0b0011,
            2 => 0b0010,
            3 => 0b0110,
            4 => 0b0100,
            5 => 0b1100,
            6 => 0b1000,
            7 => 0b1001,
            _ => 0,
        };
        // (L2 et R2 enfoncées, bits 2 et 3 de b1, sont lues par leur course)
        let buttons = (b0 >> 4) | (b1 & 0b11) << 4 | (b1 >> 4) << 6 | (b2 & 1) << 10 | cross << 11;
        Some(PadState { sticks: [r[s], r[s + 1], r[s + 2], r[s + 3]], triggers: [r[t], r[t + 1]], buttons })
    }

    /// Contrôle de fin de message en Bluetooth (CRC-32, précédé de l'octet 0xA2)
    fn crc(data: &[u8]) -> u32 {
        !std::iter::once(&0xA2).chain(data).fold(!0u32, |c, b| {
            (0..8).fold(c ^ *b as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 })
        })
    }

    /// Le message qui règle les deux moteurs. Il ne touche à rien d'autre.
    fn motors(m: Model, bluetooth: bool, seq: u8, strong: u8, weak: u8) -> Vec<u8> {
        let mut r = vec![0u8; if bluetooth { 78 } else if m == Model::Ps5 { 48 } else { 32 }];
        // `at` : début de la partie commune à l'USB et au Bluetooth
        let at = match (m, bluetooth) {
            (Model::Ps5, false) => {
                r[0] = 0x02;
                1
            }
            (Model::Ps5, true) => {
                r[..3].copy_from_slice(&[0x31, seq << 4, 0x10]);
                3
            }
            (Model::Ps4, false) => {
                r[0] = 0x05;
                1
            }
            (Model::Ps4, true) => {
                r[..2].copy_from_slice(&[0x11, 0xC4]);
                3
            }
        };
        // « je règle les moteurs », puis petit moteur, gros moteur
        let (flags, motor) = if m == Model::Ps5 { (0x03, at + 2) } else { (0x01, at + 3) };
        r[at] = flags;
        r[motor] = weak;
        r[motor + 1] = strong;
        if bluetooth {
            let c = crc(&r[..74]);
            r[74..].copy_from_slice(&c.to_le_bytes());
        }
        r
    }

    /// Une vibration demandée : durée, gros moteur, petit moteur
    type Shake = (Duration, u8, u8);

    /// Fait vibrer la manette à la demande, et l'arrête à temps
    fn shake(device: &Device, m: Model, bluetooth: bool, rx: &Receiver<Shake>) {
        // (Windows veut des messages de la taille annoncée par la manette)
        let size = output_size(device);
        let mut seq = 0u8;
        let mut set = |strong: u8, weak: u8| {
            let mut r = motors(m, bluetooth, seq, strong, weak);
            seq = (seq + 1) & 0x0F;
            r.resize(r.len().max(size), 0);
            unsafe { WriteFile(device.0, Some(&r), None, None) }.is_ok()
        };
        let mut end: Option<Instant> = None;
        loop {
            let order = match end {
                Some(t) => rx.recv_timeout(t.saturating_duration_since(Instant::now())),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match order {
                Ok((time, strong, weak)) => {
                    if !set(strong, weak) {
                        return;
                    }
                    end = Some(Instant::now() + time);
                }
                Err(e) => {
                    if end.take().is_some() && !set(0, 0) || e == RecvTimeoutError::Disconnected {
                        return;
                    }
                }
            }
        }
    }

    enum Msg {
        On { id: u32, product: u16, shaker: Option<(Sender<Shake>, JoinHandle<()>)> },
        State(u32, PadState),
        Off(u32),
    }

    struct Pad {
        product: u16,
        /// Dernier état reçu, et dernier état donné à Bevy
        state: PadState,
        given: PadState,
        /// `None` : Windows annonce déjà cette manette, on se tait
        entity: Option<Entity>,
        shaker: Option<(Sender<Shake>, JoinHandle<()>)>,
    }

    impl Drop for Pad {
        /// Fermeture du jeu : laisse le temps d'arrêter une vibration en cours
        fn drop(&mut self) {
            let Some((tx, thread)) = self.shaker.take() else { return };
            drop(tx);
            let start = Instant::now();
            while !thread.is_finished() && start.elapsed() < Duration::from_millis(100) {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }

    #[derive(Resource)]
    pub(super) struct DirectPads {
        rx: Mutex<Receiver<Msg>>,
        pads: HashMap<u32, Pad>,
    }

    /// Lance la recherche des manettes, toutes les 2 secondes
    pub(super) fn start() -> DirectPads {
        let (tx, rx) = channel();
        let started = std::thread::Builder::new().name("manettes".into()).spawn(move || {
            let open: Arc<Mutex<HashSet<Vec<u16>>>> = default();
            let mut next = 0;
            loop {
                for path in paths() {
                    if open.lock().unwrap().contains(&path) {
                        continue;
                    }
                    let Some((device, product, m)) = open_pad(&path) else { continue };
                    let bluetooth = String::from_utf16_lossy(&path).to_lowercase().contains("{00001124-");
                    let id = next;
                    next += 1;
                    // (un second accès pour les vibrations : la lecture occupe le premier)
                    let shaker = open_file(&path, GENERIC_WRITE.0).and_then(|out| {
                        let (tx, rx) = channel();
                        let thread = std::thread::Builder::new().name("vibrations".into());
                        Some((tx, thread.spawn(move || shake(&out, m, bluetooth, &rx)).ok()?))
                    });
                    if tx.send(Msg::On { id, product, shaker }).is_err() {
                        return;
                    }
                    open.lock().unwrap().insert(path.clone());
                    let (tx, open) = (tx.clone(), open.clone());
                    std::thread::spawn(move || {
                        listen(&device, m, bluetooth, id, &tx);
                        let _ = tx.send(Msg::Off(id));
                        open.lock().unwrap().remove(&path);
                    });
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
        if let Err(e) = started {
            warn!("Lecture directe des manettes PlayStation impossible : {e}");
        }
        DirectPads { rx: Mutex::new(rx), pads: default() }
    }

    /// Un appareil ouvert, refermé tout seul
    struct Device(HANDLE);
    // (une « poignée » de fichier Windows s'utilise depuis n'importe quel fil)
    unsafe impl Send for Device {}
    impl Drop for Device {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    /// Les chemins des appareils Sony branchés (terminés par un zéro)
    fn paths() -> Vec<Vec<u16>> {
        unsafe {
            let guid = HidD_GetHidGuid();
            let mut len = 0;
            if CM_Get_Device_Interface_List_SizeW(&mut len, &guid, PCWSTR::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
                return vec![];
            }
            let mut list = vec![0u16; len as usize];
            if CM_Get_Device_Interface_ListW(&guid, PCWSTR::null(), &mut list, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
                return vec![];
            }
            list.split(|c| *c == 0)
                .filter(|p| String::from_utf16_lossy(p).to_lowercase().contains("054c"))
                .map(|p| p.iter().copied().chain([0]).collect())
                .collect()
        }
    }

    /// Ouvre l'appareil, partagé avec les autres programmes
    fn open_file(path: &[u16], access: u32) -> Option<Device> {
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
        let handle = unsafe { CreateFileW(PCWSTR(path.as_ptr()), access, share, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) };
        handle.ok().map(Device)
    }

    /// Taille des messages que la manette attend
    fn output_size(device: &Device) -> usize {
        unsafe {
            let mut data = PHIDP_PREPARSED_DATA::default();
            if !HidD_GetPreparsedData(device.0, &mut data) {
                return 0;
            }
            let mut caps = HIDP_CAPS::default();
            let _ = HidP_GetCaps(data, &mut caps);
            let _ = HidD_FreePreparsedData(data);
            caps.OutputReportByteLength as usize
        }
    }

    /// Ouvre l'appareil en lecture si c'est bien une manette connue
    fn open_pad(path: &[u16]) -> Option<(Device, u16, Model)> {
        unsafe {
            let device = open_file(path, GENERIC_READ.0)?;
            let mut a = HIDD_ATTRIBUTES { Size: size_of::<HIDD_ATTRIBUTES>() as u32, ..default() };
            if !HidD_GetAttributes(device.0, &mut a) || a.VendorID != SONY {
                return None;
            }
            let (m, _) = model(a.ProductID)?;
            Some((device, a.ProductID, m))
        }
    }

    /// Écoute la manette jusqu'à ce qu'elle soit débranchée
    fn listen(device: &Device, m: Model, bluetooth: bool, id: u32, tx: &Sender<Msg>) {
        // (plus grand que tous les messages de ces manettes : 547 octets au plus)
        let mut buf = [0u8; 1024];
        let mut last = None;
        loop {
            let mut n = 0;
            if unsafe { ReadFile(device.0, Some(&mut buf), Some(&mut n), None) }.is_err() {
                return;
            }
            let state = parse(m, bluetooth, &buf[..n as usize]);
            if let Some(s) = state.filter(|_| state != last) {
                last = state;
                if tx.send(Msg::State(id, s)).is_err() {
                    return;
                }
            }
        }
    }

    /// Donne à Bevy ce que les manettes ont envoyé
    pub(super) fn feed(
        mut commands: Commands,
        mut direct: ResMut<DirectPads>,
        others: Query<&Gamepad, Without<DirectPad>>,
        windows: Query<&Window>,
        mut raw: EventWriter<RawGamepadEvent>,
        mut connections: EventWriter<GamepadConnectionEvent>,
        mut buttons: EventWriter<RawGamepadButtonChangedEvent>,
        mut axes: EventWriter<RawGamepadAxisChangedEvent>,
    ) {
        let DirectPads { rx, pads } = &mut *direct;
        // jeu en arrière-plan : la manette sert à autre chose
        let focused = windows.iter().any(|w| w.focused);
        let mut connect = |gamepad: Entity, connection: GamepadConnection| {
            let ev = GamepadConnectionEvent::new(gamepad, connection);
            connections.send(ev.clone());
            ev
        };
        let mut give = |raw: &mut EventWriter<RawGamepadEvent>, pad: &mut Pad, s: PadState| {
            let Some(e) = pad.entity else { return };
            let old = std::mem::replace(&mut pad.given, s);
            for (i, axis) in AXES.into_iter().enumerate().filter(|(i, _)| s.sticks[*i] != old.sticks[*i]) {
                let ev = RawGamepadAxisChangedEvent::new(e, axis, s.axis(i));
                raw.send(ev.into());
                axes.send(ev);
            }
            let mut button = |b: GamepadButton, v: f32| {
                let ev = RawGamepadButtonChangedEvent::new(e, b, v);
                raw.send(ev.into());
                buttons.send(ev);
            };
            for (i, b) in TRIGGERS.into_iter().enumerate().filter(|(i, _)| s.triggers[*i] != old.triggers[*i]) {
                button(b, s.triggers[i] as f32 / 255.0);
            }
            for (i, b) in BUTTONS.into_iter().enumerate().filter(|(i, _)| (s.buttons ^ old.buttons) >> i & 1 == 1) {
                button(b, (s.buttons >> i & 1) as f32);
            }
        };
        for msg in rx.get_mut().unwrap().try_iter() {
            match msg {
                Msg::On { id, product, shaker } => {
                    pads.insert(id, Pad { product, state: PadState::REST, given: PadState::REST, entity: None, shaker });
                }
                Msg::State(id, s) => {
                    let Some(pad) = pads.get_mut(&id) else { continue };
                    pad.state = s;
                    if focused {
                        // (chaque état compte, sinon un appui très bref se perdrait)
                        give(&mut raw, pad, s);
                    }
                }
                Msg::Off(id) => {
                    if let Some(e) = pads.remove(&id).and_then(|p| p.entity) {
                        raw.send(connect(e, GamepadConnection::Disconnected).into());
                    }
                }
            }
        }
        for pad in pads.values_mut() {
            let known = others.iter().any(|g| g.vendor_id() == Some(SONY) && g.product_id() == Some(pad.product));
            match (known, pad.entity) {
                (true, Some(e)) => {
                    pad.entity = None;
                    raw.send(connect(e, GamepadConnection::Disconnected).into());
                }
                (false, None) => {
                    let e = commands.spawn(DirectPad).id();
                    pad.entity = Some(e);
                    pad.given = PadState::REST;
                    let name = model(pad.product).map_or("Manette PlayStation", |(_, n)| n).to_string();
                    raw.send(connect(e, GamepadConnection::Connected { name, vendor_id: Some(SONY), product_id: Some(pad.product) }).into());
                }
                _ => {}
            }
            let s = if focused { pad.state } else { PadState::REST };
            if s != pad.given {
                give(&mut raw, pad, s);
            }
        }
    }

    /// Envoie les vibrations demandées par le jeu
    pub(super) fn rumble(mut events: EventReader<PadRumble>, direct: Res<DirectPads>, others: Query<&Gamepad, Without<DirectPad>>) {
        for ev in events.read() {
            let known = others.get(ev.gamepad).ok().filter(|g| g.vendor_id() == Some(SONY)).and_then(|g| g.product_id());
            let level = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
            // (lue directement, ou annoncée par Windows)
            for pad in direct.pads.values().filter(|p| p.entity.map_or(known == Some(p.product), |e| e == ev.gamepad)) {
                if let Some((tx, _)) = &pad.shaker {
                    let _ = tx.send((ev.duration, level(ev.strong), level(ev.weak)));
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn pressed(s: PadState) -> Vec<GamepadButton> {
            BUTTONS.into_iter().enumerate().filter(|(i, _)| s.buttons >> i & 1 == 1).map(|(_, b)| b).collect()
        }

        /// Le même geste (stick gauche à fond en haut à droite, R2 à fond, croix
        /// en bas à gauche, bouton Croix, R1, Options) dans les six formats
        #[test]
        fn same_gesture_in_every_format() {
            let sticks = [255, 0, 128, 128];
            let (b0, b1) = (0x25, 0x2A);
            let ps5 = [&sticks[..], &[0, 255, 7, b0, b1, 1, 0]].concat();
            let ps4 = [&sticks[..], &[b0, b1, 1, 0, 255, 0, 0]].concat();
            let cases = [
                (Model::Ps5, false, [&[0x01][..], &ps5].concat()),
                (Model::Ps5, true, [&[0x31, 0][..], &ps5].concat()),
                (Model::Ps5, true, [&[0x01][..], &ps4].concat()),
                (Model::Ps4, false, [&[0x01][..], &ps4].concat()),
                (Model::Ps4, true, [&[0x11, 0xC0, 0][..], &ps4].concat()),
                (Model::Ps4, true, [&[0x01][..], &ps4].concat()),
            ];
            use GamepadButton as B;
            for (m, bt, r) in cases {
                let s = parse(m, bt, &r).unwrap();
                assert_eq!((s.axis(0), s.axis(1), s.axis(2), s.axis(3)), (1.0, 1.0, 0.0, 0.0), "{m:?} {bt}");
                assert_eq!(s.triggers, [0, 255], "{m:?} {bt}");
                assert_eq!(pressed(s), [B::South, B::RightTrigger, B::Start, B::Mode, B::DPadDown, B::DPadLeft], "{m:?} {bt}");
            }
        }

        #[test]
        fn motor_messages() {
            // (valeur de contrôle connue du CRC-32 de « 123456789 », sans le 0xA2)
            let plain = |d: &[u8]| !d.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
            assert_eq!(plain(b"123456789"), 0xCBF4_3926);
            assert_eq!(crc(b"123456789"), plain(b"\xA2123456789"));
            assert_eq!(motors(Model::Ps5, false, 0, 200, 90)[..5], [0x02, 0x03, 0, 90, 200]);
            assert_eq!(motors(Model::Ps4, false, 0, 200, 90)[..6], [0x05, 0x01, 0, 0, 90, 200]);
            assert_eq!(motors(Model::Ps5, true, 3, 200, 90)[..7], [0x31, 0x30, 0x10, 0x03, 0, 90, 200]);
            assert_eq!(motors(Model::Ps4, true, 0, 200, 90)[..8], [0x11, 0xC4, 0, 0x01, 0, 0, 90, 200]);
        }

        #[test]
        fn rest_and_odd_messages() {
            // message réel d'une DualSense posée, en USB
            let r = [0x01, 0x7c, 0x83, 0x73, 0x81, 0, 0, 4, 8, 0, 0, 0];
            let s = parse(Model::Ps5, false, &r).unwrap();
            assert_eq!((s.triggers, s.buttons), ([0, 0], 0));
            assert!((0..4).all(|i| s.axis(i).abs() < 0.12));
            assert!(parse(Model::Ps5, false, &r[..6]).is_none());
            assert!(parse(Model::Ps5, false, &[0x05; 64]).is_none());
            assert!(parse(Model::Ps5, false, &[]).is_none());
        }
    }
}
