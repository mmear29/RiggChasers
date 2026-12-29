//! Salon du multijoueur local : combien de joueurs, puis chacun prend une
//! manette et choisit sa voiture dans sa part d'écran. Le joueur 1 choisit
//! aussi le circuit, le mode et les PNJ, puis lance la partie. Tout se fait à
//! la manette (ou au clavier : flèches, Entrée, Échap).

use crate::config::controls::*;
use crate::ui::car_select::prepare_local_car;
use crate::ui::menus::MAX_SOLO_BOTS;
use crate::ui::pen::*;
use crate::*;
use bevy_egui::egui::{self, Color32};
use bevy_egui::EguiContexts;

const GOLD: Color32 = Color32::from_rgb(0xFF, 0xD2, 0x3F);
const MINT: Color32 = Color32::from_rgb(0x35, 0xE6, 0xA8);
const DIM: Color32 = Color32::from_rgb(0xC2, 0xCC, 0xE0);
const PLATE: Color32 = Color32::from_rgba_premultiplied(0x0C, 0x18, 0x30, 215);

/// Lignes de réglage : à tous, puis au joueur 1
const ROWS: [&str; 9] = ["Voiture", "Couleur", "Chapeau", "Équipe", "Circuit", "Mode", "Manches", "PNJ", "Niveau"];
const GUEST_ROWS: usize = 4;

fn rows_of(seat: usize) -> usize {
    if seat == 0 { ROWS.len() } else { GUEST_ROWS }
}

#[derive(Default)]
pub(crate) struct LobbyState {
    /// Nombre de joueurs surligné (premier écran)
    count: usize,
    /// Un lecteur par manette, prise ou non
    pads: HashMap<Entity, Actions>,
    /// Rotation du plateau de chacun
    yaw: [f32; MAX_SEATS],
}

/// Un appui dans le salon
struct Press {
    device: LocalDevice,
    style: PadStyle,
    nav: IVec2,
    ok: bool,
    back: bool,
    turn: f32,
}

/// Entre dans le salon (depuis le menu, ou après une partie : chacun garde sa
/// manette et sa voiture)
pub(crate) fn open_couch_lobby(mut play: ResMut<LocalPlay>) {
    for s in &mut play.seats {
        s.ready = false;
        s.lost = false;
    }
}

pub(crate) fn close_couch_lobby(mut booths: ResMut<Booths>) {
    booths.0.clear();
}

fn cycle(at: usize, step: i32, n: usize) -> usize {
    (at as i32 + step).rem_euclid(n.max(1) as i32) as usize
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn couch_lobby(
    mut commands: Commands,
    mut contexts: EguiContexts,
    mut play: ResMut<LocalPlay>,
    mut st: Local<LobbyState>,
    (keys, pads, controls, time): (Res<ButtonInput<KeyCode>>, Query<(Entity, &Gamepad, Option<&Name>)>, Res<Controls>, Res<Time<Real>>),
    (ui, settings, garage): (Res<UiSounds>, Res<Settings>, Res<Garage>),
    mut booths: ResMut<Booths>,
    mut next: ResMut<NextState<AppState>>,
    (mut sel, mut setup, mut net, mut choice): (ResMut<crate::editor::SelectedCircuit>, ResMut<MatchSetup>, ResMut<Net>, ResMut<CarChoice>),
    (mut circuit, mut mode): (ResMut<ActiveCircuit>, ResMut<ActiveModeId>),
    models: Res<CarModels>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut local: Query<(Entity, &mut DrivenCar, &mut CarModel, &mut CarDamage, &mut PlayerProfile), With<LocalCar>>,
) {
    let st = &mut *st;
    let (now, dt) = (time.elapsed_secs(), time.delta_secs().min(0.1));
    st.pads.retain(|e, _| pads.contains(*e));
    let mut presses: Vec<Press> = Vec::new();
    for (e, pad, name) in &pads {
        let a = st.pads.entry(e).or_default();
        a.read_pad(Some(pad), &controls, now);
        let style = PadStyle::guess(name.map_or("", |n| n.as_str()), pad.vendor_id());
        presses.push(Press { device: LocalDevice::Pad(e), style, nav: a.pad_nav, ok: a.pad_confirm || a.pad_menu, back: a.pad_back, turn: a.camera.x });
    }
    let hit = |k: &[KeyCode]| k.iter().any(|k| keys.just_pressed(*k)) as i32;
    presses.push(Press {
        device: LocalDevice::Keyboard,
        style: PadStyle::default(),
        nav: IVec2::new(hit(&[KeyCode::ArrowRight]) - hit(&[KeyCode::ArrowLeft]), hit(&[KeyCode::ArrowUp]) - hit(&[KeyCode::ArrowDown])),
        ok: hit(&[KeyCode::Enter, KeyCode::NumpadEnter]) > 0,
        back: keys.just_pressed(KeyCode::Escape),
        turn: 0.0,
    });
    let (mut moved, mut clicked) = (false, false);

    // ── Premier écran : combien de joueurs ? ──
    if !play.on() {
        booths.0 = vec![BoothView::default()];
        st.count = st.count.clamp(2, MAX_SEATS);
        let mut picked = false;
        let mut first = None;
        for p in &presses {
            let step = p.nav.x - p.nav.y;
            if step != 0 {
                st.count = (st.count as i32 + step).clamp(2, MAX_SEATS as i32) as usize;
                moved = true;
            }
            if p.ok {
                (picked, first) = (true, Some((p.device, p.style)));
            }
            if p.back {
                next.set(AppState::ModeSelect);
            }
        }
        if let Some(ctx) = contexts.try_ctx_mut().cloned().filter(hud_fonts_ready) {
            let (over, click) = draw_count(&ctx, st.count);
            if let Some(n) = over.filter(|n| *n != st.count) {
                (st.count, moved) = (n, true);
            }
            picked |= over.is_some() && click;
        }
        if picked {
            clicked = true;
            let choices = garage.choices();
            for n in 0..st.count {
                // (chacun une voiture différente pour commencer)
                let (model, look) = choices[cycle(n, 1, choices.len())];
                play.seats.push(LocalSeat { model, look, team: 1 + n as u8 % 2, controls: controls.clone(), ..default() });
            }
            // (celui qui a validé est le joueur 1)
            if let Some((device, style)) = first {
                (play.seats[0].device, play.seats[0].style) = (Some(device), style);
            }
        }
        sounds(&mut commands, &settings, &ui, moved, clicked);
        return;
    }

    // ── Chacun sa manette, sa voiture ──
    let play = &mut *play;
    let choices = garage.choices();
    let modes = modes();
    let mut launch = false;
    let mut leave = false;
    for p in &presses {
        let Some(n) = play.seats.iter().position(|s| s.device == Some(p.device)) else {
            if p.ok {
                if let Some(seat) = play.seats.iter_mut().find(|s| s.device.is_none()) {
                    (seat.device, seat.style, seat.ready) = (Some(p.device), p.style, false);
                    clicked = true;
                }
            } else if p.back && play.seats.iter().all(|s| s.device.is_none()) {
                leave = true;
            }
            continue;
        };
        st.yaw[n] += p.turn * 3.0 * dt;
        let everyone = play.seats.iter().all(|s| s.ready);
        let seat = &mut play.seats[n];
        if seat.ready {
            if p.back {
                (seat.ready, clicked) = (false, true);
            } else if p.ok && n == 0 && everyone {
                (launch, clicked) = (true, true);
            }
            continue;
        }
        if p.back {
            (seat.device, clicked) = (None, true);
            continue;
        }
        if p.ok {
            (seat.ready, clicked) = (true, true);
            continue;
        }
        if p.nav.y != 0 {
            seat.row = cycle(seat.row, -p.nav.y, rows_of(n));
            moved = true;
        }
        if p.nav.x == 0 {
            continue;
        }
        moved = true;
        let step = p.nav.x;
        match seat.row {
            0 => {
                let at = choices.iter().position(|c| *c == (seat.model, seat.look)).or_else(|| choices.iter().position(|c| c.0 == seat.model)).unwrap_or(0);
                (seat.model, seat.look) = choices[cycle(at, step, choices.len())];
            }
            1 => {
                // (couleur libre : on repart du début)
                let now = Some(seat.look.body as usize).filter(|n| *n <= COLOR_COUNT).unwrap_or(0);
                seat.look.paint_target(0, cycle(now, step, COLOR_COUNT + 1) as Tint);
            }
            // (les chapeaux pas encore gagnés sont sautés)
            2 => loop {
                seat.look.hat = cycle(seat.look.hat as usize, step, HATS.len() + 1) as u8;
                if garage.has_hat(seat.look.hat) {
                    break;
                }
            },
            // (chacun peut choisir ; sans effet dans un mode sans équipes)
            3 => seat.team = 3 - seat.team.clamp(1, 2),
            4 => {
                // (la planète roule sous une seule voiture : pas à plusieurs sur un écran)
                let list: Vec<_> = sel.list.iter().filter(|c| c.0 != PLANET_CIRCUIT_ID).collect();
                let at = list.iter().position(|(id, _)| *id == sel.id).unwrap_or(0);
                if let Some((id, _)) = list.get(cycle(at, step, list.len())).cloned().cloned() {
                    sel.id = id;
                }
            }
            5 => {
                // (les modes qui ont le choix y sont deux fois : seul, en équipes)
                let list: Vec<(&str, bool)> = modes.iter().flat_map(|m| std::iter::once((m.id.as_str(), false)).chain(m.rules.win.optional_teams().then_some((m.id.as_str(), true)))).collect();
                let teams = mode_to_play(&sel.mode).is_some_and(|m| m.rules.by_team);
                let at = list.iter().position(|m| *m == (sel.mode.as_str(), teams)).unwrap_or(0);
                let (id, teams) = list[cycle(at, step, list.len())];
                sel.mode = id.to_string();
                set_match_options(MatchOptions { by_team: Some(teams), ..match_options() });
            }
            6 => {
                let now = mode_to_play(&sel.mode).map_or(1, |m| m.rules.rounds);
                let at = ROUNDS.iter().position(|r| *r == now).unwrap_or(0);
                set_match_options(MatchOptions { rounds: Some(ROUNDS[cycle(at, step, ROUNDS.len())]), ..match_options() });
            }
            7 => {
                let count = cycle(if setup.npc { setup.bots as usize } else { 0 }, step, MAX_SOLO_BOTS as usize + 1) as u8;
                setup.npc = count > 0;
                if count > 0 {
                    setup.bots = count;
                }
            }
            _ => {
                setup.difficulty = match (setup.difficulty, step > 0) {
                    (Difficulty::Easy, true) | (Difficulty::Hard, false) => Difficulty::Average,
                    (Difficulty::Average, true) | (Difficulty::Easy, false) => Difficulty::Hard,
                    (Difficulty::Hard, true) | (Difficulty::Average, false) => Difficulty::Easy,
                }
            }
        }
    }
    // une manette débranchée rend sa place
    for s in &mut play.seats {
        if matches!(s.device, Some(LocalDevice::Pad(e)) if !pads.contains(e)) {
            (s.device, s.ready) = (None, false);
        }
    }

    // les voitures sur leurs plateaux
    booths.0.resize(play.views(), BoothView::default());
    for (n, view) in booths.0.iter_mut().enumerate() {
        let seat = play.seats.get(n);
        st.yaw[n] += GARAGE_TURN.get() * dt;
        view.car = seat.filter(|s| s.device.is_some()).map(|s| (s.model, s.look));
        view.yaw = st.yaw[n] - 0.6;
        view.distance = if play.seats.len() == 2 { 6.6 } else { 7.6 };
        view.lift = if n == 0 { 0.17 } else { 0.1 };
    }

    if let Some(ctx) = contexts.try_ctx_mut().cloned().filter(hud_fonts_ready) {
        let everyone = play.seats.iter().all(|s| s.ready);
        let chosen = mode_to_play(&sel.mode);
        for n in 0..play.views() {
            let mut pen = Pen::in_view(&ctx, view_rect(play.views(), n), 1.0);
            let Some(seat) = play.seats.get(n) else {
                pen.at(0.5, 0.5);
                pen.text(960.0, 520.0, "Ici, on suivra le camion", ink(48.0, WHITE).mid());
                pen.text(960.0, 580.0, "avec la grande carte du circuit", ink(34.0, DIM).mid());
                continue;
            };
            let value = |row: usize| -> String {
                match row {
                    // (sans la couleur ni le chapeau, écrits dessous)
                    0 => car_def(seat.model).name.clone(),
                    1 => garage_color(seat.look.body).map_or("d'origine", |c| c.0).to_string(),
                    2 => (seat.look.hat as usize).checked_sub(1).and_then(|h| HATS.get(h)).unwrap_or(&"aucun").to_string(),
                    3 if !chosen.as_ref().is_some_and(|m| m.rules.teams()) => "chacun pour soi".into(),
                    3 => team_wish_name(seat.team).to_string(),
                    4 => sel.list.iter().find(|(id, _)| *id == couch_circuit(&sel.id)).map_or("?".into(), |(_, n)| n.clone()),
                    5 => chosen.as_ref().map_or("?".into(), |m| if m.rules.by_team { format!("{} (équipes)", m.name) } else { m.name.clone() }),
                    6 => rounds_label(chosen.as_ref().map_or(1, |m| m.rules.rounds)),
                    7 if !setup.npc => "aucun".into(),
                    7 => setup.bots.to_string(),
                    _ => match setup.difficulty {
                        Difficulty::Easy => "facile".into(),
                        Difficulty::Average => "moyen".into(),
                        Difficulty::Hard => "expert".into(),
                    },
                }
            };
            draw_seat(&mut pen, seat, n, everyone, value);
        }
        let screen = ctx.screen_rect();
        let line = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("hud")));
        let stroke = egui::Stroke::new(4.0_f32, NAVY);
        line.hline(screen.x_range(), screen.center().y, stroke);
        if play.views() == 4 {
            line.vline(screen.center().x, screen.y_range(), stroke);
        }
    }
    sounds(&mut commands, &settings, &ui, moved, clicked);

    if leave {
        play.seats.clear();
    } else if launch {
        // pas de réseau : ce PC simule tout, le joueur 1 a la place 0
        net.enabled = false;
        net.role = Role::Host;
        net.my_index = Some(0);
        net.remote.clear();
        start_couch_match(&mut setup, &sel, &mut circuit, &mut mode);
        let (model, look) = (play.seats[0].model, play.seats[0].look);
        choice.0 = Some(model);
        if let Ok((entity, mut car, mut car_model, mut damage, mut profile)) = local.get_single_mut() {
            prepare_local_car(&mut commands, entity, (&mut car, &mut car_model, &mut damage, &mut profile), &models, &mut meshes, &mut materials, model, look, 0);
        }
        next.set(AppState::Playing);
    }
}

/// Le circuit choisi, sauf la planète, qui ne se joue pas en écran scindé
fn couch_circuit(id: &str) -> &str {
    if id == PLANET_CIRCUIT_ID { BASE_CIRCUIT_ID } else { id }
}

fn start_couch_match(setup: &mut MatchSetup, sel: &crate::editor::SelectedCircuit, circuit: &mut ActiveCircuit, mode: &mut ActiveModeId) {
    let id = couch_circuit(&sel.id);
    match load_circuit(id) {
        Ok(data) => circuit.set(id, data),
        Err(e) => warn!("Circuit {} : {e} (on garde le circuit actuel)", sel.id),
    }
    // (le mode avant que les vies soient distribuées)
    mode.set(&sel.mode);
    set_testing(false);
    setup.start_match();
}

fn sounds(commands: &mut Commands, settings: &Settings, ui: &UiSounds, moved: bool, clicked: bool) {
    if clicked {
        play_ui(commands, settings, &ui.click, 0.6);
    } else if moved {
        play_ui(commands, settings, &ui.hover, 0.35);
    }
}

/// « Combien de joueurs ? » : dessine les trois cartes ; rend celle sous la
/// souris, et si on clique
fn draw_count(ctx: &egui::Context, chosen: usize) -> (Option<usize>, bool) {
    let mut pen = Pen::in_view(ctx, view_rect(1, 0), 1.0);
    pen.at(0.5, 0.5);
    pen.rect(380.0, 250.0, 1160.0, 560.0, 28.0, PLATE);
    pen.text(960.0, 340.0, "Multijoueur local", ink(64.0, WHITE).mid().edge(3.5));
    pen.text(960.0, 400.0, "Combien de joueurs ?", ink(36.0, DIM).mid());
    let mouse = ctx.pointer_latest_pos().filter(|_| ctx.input(|i| i.pointer.delta() != egui::Vec2::ZERO || i.pointer.any_pressed()));
    let mut over = None;
    for n in 2..=MAX_SEATS {
        let (x, y, w, h) = (455.0 + (n - 2) as f32 * 350.0, 450.0, 310.0, 240.0);
        let on = n == chosen;
        pen.rect(x, y, w, h, 22.0, if on { GOLD } else { NAVY });
        pen.rect(x + 6.0, y + 6.0, w - 12.0, h - 12.0, 17.0, Color32::from_rgb(0x1B, 0x33, 0x60));
        pen.text(x + w * 0.5, y + 92.0, &n.to_string(), ink(84.0, if on { GOLD } else { WHITE }).mid().edge(3.5));
        // l'écran partagé, en petit
        for v in 0..if n == 2 { 2 } else { 4 } {
            let r = view_rect(if n == 2 { 2 } else { 4 }, v);
            let (a, s) = (r.min * Vec2::new(132.0, 74.0), r.size() * Vec2::new(132.0, 74.0));
            let color = if v < n { MINT } else { Color32::from_rgb(0x3C, 0x7D, 0xFF) };
            pen.rect(x + 89.0 + a.x + 2.0, y + 138.0 + a.y + 2.0, s.x - 4.0, s.y - 4.0, 5.0, color);
        }
        let (lo, hi) = (pen.p(x, y), pen.p(x + w, y + h));
        if mouse.is_some_and(|m| egui::Rect::from_min_max(lo, hi).contains(m)) {
            over = Some(n);
        }
    }
    pen.text(960.0, 765.0, "Gauche / droite pour choisir, valider pour continuer, retour pour quitter", ink(24.0, DIM).mid());
    (over, ctx.input(|i| i.pointer.primary_clicked()))
}

fn draw_seat(pen: &mut Pen, seat: &LocalSeat, n: usize, everyone: bool, value: impl Fn(usize) -> String) {
    let keyboard = seat.device == Some(LocalDevice::Keyboard);
    let button = |b: GamepadButton, key: &str| if keyboard { key.to_string() } else { seat.style.button(b).to_string() };
    pen.at(0.0, 0.0);
    pen.text(40.0, 78.0, &seat_name(n as u8), ink(60.0, WHITE).edge(3.5));
    if seat.device.is_none() {
        pen.at(0.5, 0.5);
        pen.rect(430.0, 440.0, 1060.0, 200.0, 26.0, PLATE);
        pen.text(960.0, 525.0, "Appuie sur Start (ou valider) de ta manette", ink(44.0, GOLD).mid().edge(3.0));
        pen.text(960.0, 595.0, "Sans manette : Entrée, pour jouer au clavier (un seul joueur)", ink(30.0, DIM).mid());
        return;
    }
    pen.at(0.5, 1.0);
    let rows = rows_of(n);
    let line = if rows > 8 { 49.0 } else { 54.0 };
    let top = 985.0 - rows as f32 * line;
    pen.rect(470.0, top - 14.0, 980.0, rows as f32 * line + 24.0, 22.0, PLATE);
    for row in 0..rows {
        let y = top + row as f32 * line;
        let on = row == seat.row && !seat.ready;
        if on {
            pen.rect(480.0, y - 2.0, 960.0, line - 4.0, 14.0, Color32::from_rgb(0x2A, 0x4C, 0x8C));
        }
        let color = if on { GOLD } else { WHITE };
        pen.text(505.0, y + 36.0, ROWS[row], ink(32.0, DIM));
        pen.text(1080.0, y + 36.0, &value(row), ink(34.0, color).mid());
        if on {
            for (x, d) in [(760.0, -1.0), (1405.0, 1.0)] {
                pen.shape(&[(x - 9.0 * d, y + 10.0), (x + 11.0 * d, y + 25.0), (x - 9.0 * d, y + 40.0)], GOLD);
            }
        }
    }
    let (ok, back) = (button(GamepadButton::South, "Entrée"), button(GamepadButton::East, "Échap"));
    let (text, color) = if !seat.ready {
        (format!("{ok} : prêt     {back} : rendre sa place"), DIM)
    } else if everyone && n == 0 {
        (format!("Tout le monde est prêt !   {ok} : lancer la partie"), GOLD)
    } else if everyone {
        ("Prêt ! Le joueur 1 lance la partie".to_string(), MINT)
    } else {
        (format!("Prêt ! On attend les autres     {back} : changer"), MINT)
    };
    pen.text(960.0, 1044.0, &text, ink(34.0, color).mid().edge(3.0));
}
