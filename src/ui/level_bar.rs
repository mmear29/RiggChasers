//! La barre de points de l'écran de fin (partie en solo) : elle se remplit,
//! passe les niveaux, et montre ce qu'on vient de gagner puis le prochain
//! cadeau. Les règles sont dans content/levels.rs.

use crate::*;

const GOLD: Color = Color::srgb(1.0, 0.85, 0.3);
const DIM: Color = Color::srgba(1.0, 1.0, 1.0, 0.7);
/// Temps (s) avant que la barre ne parte
const WAIT: f32 = 0.5;

/// Les morceaux que `fill_level_bar` tient à jour
#[derive(Component, Clone, Copy, PartialEq)]
pub(crate) enum BarPart {
    /// Le rempli : sa largeur, et l'éclat d'un niveau passé
    Fill,
    /// « Niveau 2 » à gauche, « Niveau 3 » à droite, « 40 / 140 » dessous
    Level,
    Next,
    Points,
    /// Ligne du cadeau gagné (cachée tant qu'il n'y en a pas), son image, son texte
    WonRow,
    WonImage,
    WonText,
    NextImage,
    NextText,
}

pub(crate) fn spawn_level_bar(p: &mut ChildBuilder, f: &HudFonts, gain: &Gain) {
    let width = if touch_portrait() { menu_width() } else { 620.0 };
    let text = |p: &mut ChildBuilder, s: String, size: f32, color: Color| {
        p.spawn((Text::new(s), TextFont { font: f.bold.clone(), font_size: size, ..default() }, TextColor(color))).id()
    };
    let line = || Node { width: Val::Percent(100.0), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, column_gap: Val::Px(12.0), ..default() };
    p.spawn((
        Node {
            width: Val::Px(width),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: Val::Px(9.0),
            padding: UiRect::axes(Val::Px(18.0), Val::Px(14.0)),
            margin: UiRect::bottom(Val::Px(10.0)),
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(Color::srgba(0.05, 0.08, 0.16, 0.92)),
        BorderRadius::all(Val::Px(14.0)),
    ))
    .with_children(|c| {
        c.spawn(line()).with_children(|r| {
            text(r, gain.why.clone(), if touch_portrait() { 17.0 } else { 19.0 }, DIM);
            if gain.points > 0 {
                text(r, format!("+{} points", gain.points), 24.0, GOLD);
            }
        });
        c.spawn(line()).with_children(|r| {
            r.spawn((Text::default(), TextFont { font: f.bold.clone(), font_size: 20.0, ..default() }, TextColor(Color::WHITE), BarPart::Level));
            r.spawn((Text::default(), TextFont { font: f.bold.clone(), font_size: 16.0, ..default() }, TextColor(DIM), BarPart::Points));
            r.spawn((Text::default(), TextFont { font: f.bold.clone(), font_size: 20.0, ..default() }, TextColor(DIM), BarPart::Next));
        });
        c.spawn((
            Node { width: Val::Percent(100.0), height: Val::Px(26.0), border: UiRect::all(Val::Px(3.0)), ..default() },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
            BorderColor(Color::srgba(1.0, 1.0, 1.0, 0.75)),
            BorderRadius::all(Val::Px(13.0)),
        ))
        .with_children(|b| {
            b.spawn((Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(GOLD), BorderRadius::all(Val::Px(10.0)), BarPart::Fill));
        });
        for (row, image, words, size) in [(Some(BarPart::WonRow), BarPart::WonImage, BarPart::WonText, 72.0), (None, BarPart::NextImage, BarPart::NextText, 52.0)] {
            let won = row.is_some();
            let mut r = c.spawn((
                Node {
                    width: Val::Percent(100.0),
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(14.0),
                    padding: UiRect::all(Val::Px(6.0)),
                    display: if won { Display::None } else { Display::Flex },
                    ..default()
                },
                BackgroundColor(if won { Color::srgba(1.0, 0.85, 0.3, 0.16) } else { Color::NONE }),
                BorderRadius::all(Val::Px(10.0)),
            ));
            if let Some(row) = row {
                r.insert(row);
            }
            r.with_children(|r| {
                r.spawn((ImageNode::default(), Node { width: Val::Px(size), height: Val::Px(size), flex_shrink: 0.0, ..default() }, image));
                r.spawn((
                    Text::default(),
                    TextFont { font: f.bold.clone(), font_size: if won { 20.0 } else { 16.0 }, ..default() },
                    TextColor(if won { GOLD } else { DIM }),
                    Node { width: Val::Px(width - size - 62.0), ..default() },
                    words,
                ));
            });
        }
    });
}

/// La barre avance ; à chaque niveau passé, un éclat, un petit air et le cadeau
#[allow(clippy::type_complexity)]
pub(crate) fn fill_level_bar(
    mut commands: Commands,
    (time, victory, settings): (Res<Time<Real>>, Res<Victory>, Res<Settings>),
    (mut now, sounds, images, garage): (ResMut<MatchPoints>, Option<Res<UiSounds>>, Option<ResMut<Assets<Image>>>, Res<Garage>),
    mut parts: Query<(&BarPart, &mut Node, Option<&mut Text>, Option<&mut ImageNode>, Option<&mut BackgroundColor>)>,
    // (éclat du dernier niveau passé, de 1 à 0)
    mut flash: Local<f32>,
) {
    let (Some(gain), Some(mut images), false) = (now.gain.as_mut(), images, victory.running()) else { return };
    if parts.is_empty() {
        return;
    }
    let dt = time.delta_secs().min(0.1);
    gain.age += dt;
    let t = ((gain.age - WAIT) / LEVEL_BAR_TIME.get().max(0.05)).clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - t).powi(2);
    // (la barre glisse entre deux points entiers)
    let got = gain.points as f32 * eased;
    let track = gain.before.plus(got as u32);
    let cost = level_cost(track.level);
    let full = (track.points as f32 + got.fract()) / cost as f32;
    if track.level > gain.shown {
        gain.shown = track.level;
        *flash = 1.0;
        if let Some(sounds) = &sounds {
            play_ui(&mut commands, &settings, &sounds.level, LEVEL_VOLUME.get());
        }
    }
    *flash = (*flash - dt / 0.8).max(0.0);
    let won: Vec<Gift> = GIFTS.iter().filter(|g| g.0 > gain.before.level && g.0 <= track.level).map(|g| g.1)
        // (un garage tombé : en dernier, c'est lui qu'on montre)
        .chain(gain.drops.iter().filter(|d| d.0 <= track.level).map(|d| d.1))
        .collect();
    let next = next_gift(track.level, &garage);
    for (part, mut node, text, image, back) in &mut parts {
        let write = |s: String| {
            if let Some(mut t) = text {
                if t.0 != s {
                    t.0 = s;
                }
            }
        };
        let show = |gift: Option<Gift>, level: u32| {
            // (`rect` sert de repère : l'image ne change qu'avec le niveau)
            let Some(mut i) = image else { return };
            let mark = Some(Rect::new(0.0, 0.0, 128.0, 128.0 + level as f32 * 1e-3));
            if let (Some(g), true) = (gift, i.rect != mark) {
                i.image = gift_picture(&mut images, g);
                i.rect = mark;
            }
        };
        match part {
            BarPart::Fill => {
                node.width = Val::Percent(full.clamp(0.0, 1.0) * 100.0);
                if let Some(mut b) = back {
                    b.0 = GOLD.mix(&Color::WHITE, *flash);
                }
            }
            BarPart::Level => write(format!("Niveau {}", track.level)),
            BarPart::Next => write(format!("Niveau {}", track.level + 1)),
            BarPart::Points => write(format!("{} / {cost}", track.points)),
            BarPart::WonRow => node.display = if track.level > gain.before.level { Display::Flex } else { Display::None },
            BarPart::WonImage => {
                node.display = if won.is_empty() { Display::None } else { Display::Flex };
                show(won.last().copied(), track.level);
            }
            BarPart::WonText => {
                let gifts = won.iter().map(|g| g.label()).collect::<Vec<_>>().join(", ");
                let gifts = if won.is_empty() { "Bravo !".into() } else { format!("Gagné : {gifts}. À essayer au Garage !") };
                write(format!("Niveau {} ! {gifts}", track.level));
            }
            BarPart::NextImage => {
                node.display = if next.is_none() { Display::None } else { Display::Flex };
                show(next.map(|g| g.2), track.level);
            }
            BarPart::NextText => write(match next {
                Some((from, to, g)) if from == to => {
                    let maybe = next_drop(track.level, &garage).map_or(String::new(), |g| format!(". Et peut-être : {} !", g.label()));
                    format!("Prochain cadeau, au niveau {to} : {}{maybe}", g.label())
                }
                Some((from, to, g)) if from > track.level + 1 => format!("À gagner entre les niveaux {from} et {to} : {}", g.label()),
                Some((_, to, g)) => format!("Peut tomber à chaque niveau, jusqu'au {to} : {}", g.label()),
                None => "Tu as gagné tous les cadeaux. D'autres arriveront !".into(),
            }),
        }
    }
}
