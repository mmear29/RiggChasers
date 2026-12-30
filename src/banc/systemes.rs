//! BANC_SYSTEMES=1 : combien de temps prend chaque système du jeu (ceux de
//! Bevy compris), les plus lents d'abord, toutes les 5 secondes. Il faut
//! compiler avec `--features mesure` : Bevy annonce alors le début et la fin de
//! chaque système.

use bevy::log::tracing_subscriber::{layer::Context, prelude::*, registry::LookupSpan, Layer, Registry};
use bevy::utils::tracing::{field, span, subscriber, Subscriber};
use bevy::utils::HashMap;
use std::cell::RefCell;
use std::sync::Mutex;
use std::time::Instant;

struct Name(String);

/// Le nom du système est dans le champ `name`
struct Read(Option<String>);

impl field::Visit for Read {
    fn record_str(&mut self, f: &field::Field, v: &str) {
        if f.name() == "name" {
            self.0 = Some(v.to_string());
        }
    }
    fn record_debug(&mut self, f: &field::Field, v: &dyn std::fmt::Debug) {
        if f.name() == "name" {
            self.0 = Some(format!("{v:?}"));
        }
    }
}

struct Watch {
    /// Nom : (secondes, fois), et le début de la mesure
    sums: Mutex<(HashMap<String, (f32, u32)>, Instant)>,
}

thread_local! {
    static STARTED: RefCell<Vec<Instant>> = const { RefCell::new(Vec::new()) };
}

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for Watch {
    fn on_new_span(&self, attrs: &span::Attributes<'_>, id: &span::Id, ctx: Context<'_, S>) {
        let mut read = Read(None);
        attrs.record(&mut read);
        if let (Some(name), Some(span)) = (read.0, ctx.span(id)) {
            let kind = if attrs.metadata().name() == "system" { "" } else { attrs.metadata().name() };
            span.extensions_mut().insert(Name(format!("{kind} {name}").trim().to_string()));
        }
    }
    fn on_enter(&self, _: &span::Id, _: Context<'_, S>) {
        STARTED.with(|s| s.borrow_mut().push(Instant::now()));
    }
    fn on_exit(&self, id: &span::Id, ctx: Context<'_, S>) {
        let Some(took) = STARTED.with(|s| s.borrow_mut().pop()).map(|t| t.elapsed().as_secs_f32()) else { return };
        let Some(span) = ctx.span(id) else { return };
        let ext = span.extensions();
        let Some(Name(name)) = ext.get::<Name>() else { return };
        let mut all = self.sums.lock().unwrap_or_else(|e| e.into_inner());
        match all.0.get_mut(name) {
            Some(s) => *s = (s.0 + took, s.1 + 1),
            None => {
                all.0.insert(name.clone(), (took, 1));
            }
        }
        if all.1.elapsed().as_secs_f32() < 5.0 {
            return;
        }
        let images = all.0.iter().filter(|(k, _)| k.contains("bot_think")).map(|(_, v)| v.1).max().unwrap_or(1).max(1) as f32;
        let mut list: Vec<_> = all.0.drain().collect();
        list.sort_by(|a, b| b.1 .0.total_cmp(&a.1 .0));
        println!("SYSTEMES {images} images en {:.1} s (ms par image)", all.1.elapsed().as_secs_f32());
        for (name, (secs, _)) in list.iter().take(28) {
            println!("  {:7.2}  {name}", secs * 1000.0 / images);
        }
        all.1 = Instant::now();
    }
}

pub(super) fn listen() {
    if super::env_or("BANC_SYSTEMES", 0u8) == 1 {
        let watch = Watch { sums: Mutex::new((HashMap::default(), Instant::now())) };
        let _ = subscriber::set_global_default(Registry::default().with(watch));
    }
}
