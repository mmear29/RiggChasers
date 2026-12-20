//! Chat : messages des joueurs et annonces du jeu (« La partie a débuté »...).
//! Hôte ou solo : les lignes sont ajoutées ici directement. Joueur d'une
//! partie en réseau : ses messages partent chez l'hôte (TAG_SAY) et toutes les
//! lignes reviennent de l'hôte (TAG_CHATLOG).

use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Lignes gardées (affichées dans le salon et en partie)
pub(crate) const CHAT_KEEP: usize = 40;
/// Longueur maximale d'un message
pub(crate) const CHAT_MAX_LEN: usize = 120;
/// Lignes renvoyées à chaque envoi de l'hôte (les plus récentes)
pub(crate) const CHAT_SYNC_LINES: usize = 8;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct ChatLine {
    pub(crate) seq: u32,
    /// Auteur (vide : annonce du jeu)
    pub(crate) from: String,
    pub(crate) text: String,
}

#[derive(Resource, Default)]
pub(crate) struct Chat {
    /// Lignes, et depuis combien de temps elles sont arrivées (s)
    pub(crate) lines: VecDeque<(ChatLine, f32)>,
    next_seq: u32,
    /// Joueur : nos messages pas encore confirmés par l'hôte (numéro, texte, envois)
    pub(crate) outbox: Vec<(u32, String, u8)>,
    next_id: u32,
    /// En train d'écrire (en partie : la voiture ne reçoit plus le clavier)
    pub(crate) typing: bool,
    pub(crate) draft: String,
}

impl Chat {
    /// Tout oublier (nouvelle partie en réseau)
    pub(crate) fn clear(&mut self) {
        *self = Chat::default();
    }

    fn push(&mut self, line: ChatLine) {
        self.lines.push_back((line, 0.0));
        while self.lines.len() > CHAT_KEEP {
            self.lines.pop_front();
        }
    }

    /// Hôte ou solo : ajoute une ligne
    pub(crate) fn add(&mut self, from: &str, text: &str) {
        self.next_seq += 1;
        let line = ChatLine { seq: self.next_seq, from: from.to_string(), text: clean_message(text) };
        info!("Chat : {}{}", if line.from.is_empty() { String::new() } else { format!("{} : ", line.from) }, line.text);
        self.push(line);
    }

    /// Hôte ou solo : annonce du jeu
    pub(crate) fn system(&mut self, text: &str) {
        self.add("", text);
    }

    /// Notre message : ajouté directement (hôte, solo) ou envoyé à l'hôte
    pub(crate) fn say(&mut self, authority: bool, me: &str, text: &str) {
        let text = clean_message(text);
        if text.is_empty() {
            return;
        }
        if authority {
            self.add(me, &text);
        } else {
            self.next_id += 1;
            self.outbox.push((self.next_id, text, 0));
        }
    }

    /// Joueur : lignes reçues de l'hôte (on ajoute celles qu'on n'a pas)
    pub(crate) fn receive(&mut self, lines: Vec<ChatLine>) {
        let last = self.lines.back().map_or(0, |(l, _)| l.seq);
        for l in lines.into_iter().filter(|l| l.seq > last) {
            // (notre message est revenu : plus besoin de le renvoyer)
            self.outbox.retain(|(_, t, _)| !(l.text == *t));
            self.next_seq = l.seq;
            self.push(l);
        }
    }

    /// Les dernières lignes, pour les envoyer aux joueurs
    pub(crate) fn recent(&self) -> Vec<ChatLine> {
        let n = self.lines.len();
        self.lines.iter().skip(n.saturating_sub(CHAT_SYNC_LINES)).map(|(l, _)| l.clone()).collect()
    }
}

/// Message nettoyé : une ligne, sans caractères de contrôle, longueur limitée
pub(crate) fn clean_message(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(CHAT_MAX_LEN).collect::<String>().trim().to_string()
}

pub(crate) fn age_chat(time: Res<Time>, mut chat: ResMut<Chat>) {
    let dt = time.delta_secs();
    for (_, age) in chat.lines.iter_mut() {
        *age += dt;
    }
}
