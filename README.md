# Récidive

Jeu de tir en arène, médiéval et vu de dessus, en Rust/Bevy. Au fond d'un
donjon, un archer qui vise à la souris affronte l'Araignée géante. Elle
rôde autour de lui, lui fait face et fond sur lui ; elle revient sans cesse : après chaque victoire,
elle mue en fonction de la façon dont vous l'avez abattue. Pas de vies, une
bougie : chaque blessure en consume 10 s, chaque Araignée abattue en rend 20,
chaque potion ramassée 10.
Quand la bougie s'éteint, la partie est finie.

La salle (1600 × 1200) est plus grande que la vue (960 × 720, davantage sur un écran large) : la
caméra suit l'archer. Une flèche au bord de l'écran montre l'Araignée quand
elle est hors champ ; à chaque mue, elle redescend du plafond au bout de son
fil, près de l'archer, et ne peut pas être touchée pendant la descente.

À chaque mue, l'Araignée change de titre (Araignée des caves, Tisseuse,
Veuve, Mygale, Reine des toiles, Mère des couvées, Arachné ancienne, Fléau
des royaumes) et de teinte ; ses pattes s'allongent et son abdomen se couvre
de marques (sablier, puis chevrons).

## Lancer

```sh
cargo run --release
```

Aucun paquet système n'est nécessaire : le son passe par `pw-cat` ou
`aplay` (sans eux, le jeu est muet) ; ni manette, ni Wayland natif
(le jeu passe par X11, y compris via XWayland).

## Commandes

| Action           | Touches                                         |
|------------------|-------------------------------------------------|
| Se déplacer      | ZQSD (AZERTY) / WASD (QWERTY), ou flèches        |
| Viser            | souris                                          |
| Tirer            | clic gauche (maintenu)                          |
| Pas lent         | clic droit ou Maj (resserre aussi la volée)     |
| Changer d'arme   | Espace, E ou molette                            |
| Plein écran      | F11 (Échap pour en sortir)                      |
| Pause / quitter  | P / Échap                                       |
| Couper la musique / les bruitages | M / B                          |

### Mode développeur

```sh
cargo run --release -- --dev      # ou RECIDIVE_DEV=1 cargo run --release
```

La touche **T** ajoute 15 s à la bougie, au-delà de sa taille normale si
besoin. Les parties en mode développeur ne comptent pas pour le record.

Deux armes : l'**arc** (volée de cinq flèches, couvre large ; la plus forte
de près ou au pas lent, quand toute la volée touche) et l'**arbalète** (deux
carreaux serrés et rapides ; la meilleure de loin, en pleine course).

## Potions et bombes

Un objet apparaît près de l'archer toutes les 8 s environ (jusqu'à 15 s au
fil des mues) et disparaît au bout de 14 s : une potion, puis une bombe tirée
au hasard, et ainsi de suite. Tout se déclenche dès qu'on le ramasse.

- **Potion** (fiole rose) : +10 s de bougie, soit une blessure effacée.
- **Explosion** (bombe à mèche) : efface les tirs ennemis à 330 px à la
  ronde, abîme tous les membres à portée (pas le corps) et protège l'archer
  pendant 1,5 s.
- **Pluie de flèches** (trois flèches) : une centaine de flèches convergent
  sur l'Araignée, de tous les côtés.
- **Givre** (cristal bleu) : paralyse l'Araignée pendant 4 s.

Entre deux combats et pendant la descente de l'Araignée, les bombes restent
au sol sans se déclencher.

## L'Araignée

Un corps (l'abattre achève l'Araignée), entouré de pattes, et d'autres
membres reliés par des tendons. Trancher un membre fait tomber tout ce qui y
est rattaché ; les pattes, elles, ne portent rien.

| Membre       | Rôle                                                          |
|--------------|---------------------------------------------------------------|
| Patte        | ne crache rien ; plus elle en a, plus elle court vite. Huit au départ, poussent par paires. Seule la hanche est vulnérable |
| Carapace     | ne crache rien, arrête les traits                             |
| Crochet      | venin visé, en gerbe à partir de la 4e mue                    |
| Sac d'œufs   | éclot en couronne d'araignées minuscules                      |
| Filière      | fil de soie tendu qui annonce le tir, puis jet très rapide    |

Privée de tout ce qui crache, l'Araignée crache elle-même du sang en spirale.

## Mutations

Entre deux combats, l'écran liste ce qui a changé. Règles (`src/sim/genome.rs`) :

- les membres **tranchés** repoussent plus durs ;
- le membre qui vous a **le plus blessé** se multiplie (les pattes, par
  paires) ; si vous n'avez rien pris, l'Araignée crache plus souvent et fait
  pousser l'arme qu'elle a le moins ;
- victoire en moins de 20 s : corps épaissi et une carapace de plus ;
- arme préférée : l'arc lui fait écarter ses membres, l'arbalète pousser des carapaces ;
- distance préférée : la coller (moins de 200 px) appelle des sacs d'œufs,
  la tenir à distance des filières ;
- toutes les trois mues, ses crachats filent plus vite.

L'Araignée est plafonnée à 26 membres : au-delà, elle durcit au lieu de grandir.
Les mues sont infinies et la difficulté monte sans fin, mais son apparence
cesse d'évoluer après la 8e mue (« Fléau des royaumes »).

## Architecture

- `src/sim/` : la simulation, en Rust pur (dépend seulement de `glam`),
  déterministe à graine égale et testée sans fenêtre (`cargo test`).
- `src/main.rs` : la couche Bevy. Elle lit le clavier, fait avancer la
  simulation à pas fixe (60 Hz) et affiche le HUD.
- `src/audio/` : le son, synthétisé sans aucun fichier : des danses
  médiévales à 6/8, une par mue, et les bruitages. `src/sound.rs` le joue sur ordinateur,
  `src/sound_web.rs` et `web/synth*` dans le navigateur.
- `src/render.rs` : le dessin vectoriel aux gizmos, vu de dessus (dalles,
  torches, toiles, bougie, archer, l'Araignée et ses projectiles).
