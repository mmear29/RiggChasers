# Jouer à distance entre amis

Le jeu passe par **Tailscale**, un réseau privé gratuit (jusqu'à 6 personnes).
Il n'y a rien à ouvrir sur la box.

## Une seule fois

1. **L'hôte** crée un compte sur https://tailscale.com, installe Tailscale et se connecte.
2. Il invite ses amis dans son réseau : page « Users » de son compte sur le site, bouton d’invitation.
3. **Chaque ami** ouvre l'invitation, installe Tailscale et se connecte.

## À chaque partie

1. Tout le monde vérifie que Tailscale est « Connected » (icône près de l'horloge).
2. **L'hôte** : « Jouer », puis « Créer une partie ». La salle d'attente affiche
   « Amis à distance (Tailscale) : 100.x.x.x ». Bouton « Copier », puis l'envoyer aux amis.
3. **Les amis** : « Jouer », puis « Rejoindre », coller l'adresse, « Rejoindre ».
4. Chacun choisit sa voiture (et son équipe), clique « Prêt », et l'hôte lance.

## Si ça ne marche pas

- Tout le monde doit avoir **la même version du jeu**.
- Au premier lancement, Windows demande l'autorisation du pare-feu : l'hôte doit
  accepter, y compris pour les réseaux publics (Windows range parfois Tailscale parmi eux).
- Dans la même maison, Tailscale est inutile : prendre l'adresse « réseau local ».
- ZeroTier marche aussi (gratuit jusqu'à 10 appareils) : l'hôte donne alors
  l'adresse que ZeroTier lui affiche, le jeu ne la montre pas.

## Donner le jeu à un ami

Compiler avec `cargo build --release`, puis envoyer un dossier avec
`target/release/ring_racers.exe` et le dossier `assets` à côté.
Rien d'autre à installer : la bibliothèque de Visual C++ est dans le jeu.
