//! La simulation complète, indépendante de Bevy : un pas de temps fixe, des
//! entrées en paramètre, un état entièrement lisible pour l'affichage.

pub mod boss;
pub mod genome;
pub mod pickup;
pub mod player;
pub mod rng;

use glam::Vec2;

use boss::{Boss, Hit};
use genome::{FightLog, Genome, Mutation, PartKind, evolve};
use pickup::{Bomb, PickupKind, Pickups};
use player::{HITBOX, INVULNERABLE, Player, Weapon};
use rng::Rng;

/// Demi-dimensions de la salle ; l'origine est au centre. La salle est plus
/// grande que la fenêtre : la caméra suit l'archer.
pub const HALF_W: f32 = 800.0;
pub const HALF_H: f32 = 600.0;

/// Pas de simulation (60 Hz).
pub const DT: f32 = 1.0 / 60.0;
pub const START_CLOCK: f32 = 90.0;
pub const MAX_CLOCK: f32 = 99.9;
/// Temps perdu à chaque coup reçu : le chrono remplace les vies.
pub const HIT_PENALTY: f32 = 10.0;
/// Temps ajouté par la touche du mode développeur.
pub const DEV_TIME_BONUS: f32 = 15.0;
/// En mode développeur, la bougie peut dépasser sa taille normale.
const DEV_MAX_CLOCK: f32 = 999.0;
/// Temps regagné en abattant un boss.
pub const KILL_BONUS: f32 = 20.0;
/// Temps rendu par une potion : de quoi effacer une blessure.
pub const POTION_BONUS: f32 = 10.0;
/// Portée de l'explosion, autour de l'archer.
pub const BLAST_RADIUS: f32 = 330.0;
/// Durée d'affichage de l'explosion.
pub const BLAST_TIME: f32 = 0.45;
/// Dégâts à chaque membre pris dans l'explosion ; le corps n'en subit pas.
const BLAST_DAMAGE: f32 = 25.0;
/// Temps pendant lequel l'explosion protège l'archer.
const BLAST_SHIELD: f32 = 1.5;
/// Durée de la pluie de flèches, et cadence de ses salves.
const VOLLEY_TIME: f32 = 1.2;
const VOLLEY_GAP: f32 = 0.05;
const VOLLEY_ARROWS: usize = 4;
const VOLLEY_DAMAGE: f32 = 1.5;
/// Distance à l'Araignée d'où partent ces flèches.
const VOLLEY_DISTANCE: f32 = 240.0;
/// Temps pendant lequel le givre paralyse l'Araignée.
pub const FROST_TIME: f32 = 4.0;
/// Une cloche sonne chaque seconde en dessous de ce temps.
const TOLL_FROM: f32 = 10.0;
const INTERLUDE: f32 = 3.5;
/// Distance à l'archer à laquelle l'Araignée descend du plafond.
const DROP_DISTANCE: f32 = 280.0;
/// En deçà, l'archer est jugé « au contact » de l'Araignée.
const CLOSE_RANGE: f32 = 200.0;
/// Rayon autour du joueur dans lequel les tirs ennemis s'effacent après un coup.
const MERCY_RADIUS: f32 = 140.0;

/// L'état des commandes pour un pas de simulation.
#[derive(Debug, Clone, Copy, Default)]
pub struct Input {
    pub axis: Vec2,
    /// Point visé, en coordonnées de l'arène.
    pub aim: Vec2,
    pub fire: bool,
    pub focus: bool,
    /// Fronts montants : vrais pendant un seul pas.
    pub switch_weapon: bool,
    pub start: bool,
    pub pause: bool,
    /// Mode développeur seulement : ajoute du temps à la bougie.
    pub add_time: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Player(Weapon),
    /// Les flèches d'une bombe : elles ne comptent pour aucune des deux armes.
    Volley,
    Boss(PartKind),
}

impl Source {
    fn hostile(self) -> bool {
        matches!(self, Source::Boss(_))
    }
}

/// Ce qui s'entend. La simulation ne joue rien : elle liste les sons du pas
/// dans `Game::sounds`, et le programme les envoie au synthé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Arrow,
    Bolt,
    /// Changement d'arme.
    Switch,
    /// Un trait touche un membre, ou ricoche sur une carapace.
    Flesh,
    Chitin,
    /// Un membre est tranché.
    Severed,
    Venom,
    /// Un sac d'œufs éclot.
    Hatch,
    /// Le fil de soie se tend : le jet va partir.
    SilkTaut,
    Silk,
    /// Le sang craché par une Araignée désarmée.
    Blood,
    /// L'Araignée fond sur l'archer.
    Lunge,
    /// Elle descend du plafond.
    Descent,
    /// L'archer est blessé.
    Hurt,
    SpiderDown,
    /// L'archer boit une potion, ou déclenche une des trois bombes.
    Potion,
    Blast,
    Volley,
    Frost,
    /// Une cloche par seconde quand la bougie s'achève.
    Toll,
    CandleOut,
}

impl Sound {
    /// Tous les sons, dans l'ordre de leur code. La taille vient du dernier :
    /// en oublier un ne compile pas.
    pub const ALL: [Sound; Sound::CandleOut as usize + 1] = [
        Sound::Arrow,
        Sound::Bolt,
        Sound::Switch,
        Sound::Flesh,
        Sound::Chitin,
        Sound::Severed,
        Sound::Venom,
        Sound::Hatch,
        Sound::SilkTaut,
        Sound::Silk,
        Sound::Blood,
        Sound::Lunge,
        Sound::Descent,
        Sound::Hurt,
        Sound::SpiderDown,
        Sound::Potion,
        Sound::Blast,
        Sound::Volley,
        Sound::Frost,
        Sound::Toll,
        Sound::CandleOut,
    ];

    /// Le son que fait un membre qui crache.
    fn spat_by(kind: PartKind) -> Option<Self> {
        match kind {
            PartKind::Fang => Some(Sound::Venom),
            PartKind::EggSac => Some(Sound::Hatch),
            PartKind::Spinneret => Some(Sound::Silk),
            PartKind::Body => Some(Sound::Blood),
            PartKind::Carapace | PartKind::Leg => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Bullet {
    pub pos: Vec2,
    pub vel: Vec2,
    pub radius: f32,
    pub damage: f32,
    pub source: Source,
}

/// Couleur d'une étincelle : celle du joueur, du givre, ou celle d'un module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    Player,
    Frost,
    Part(PartKind),
}

#[derive(Debug, Clone)]
pub struct Spark {
    pub pos: Vec2,
    pub vel: Vec2,
    pub life: f32,
    pub max_life: f32,
    pub tint: Tint,
}

/// Une explosion en cours, pour l'affichage.
#[derive(Debug, Clone)]
pub struct Blast {
    pub pos: Vec2,
    pub left: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Mode {
    Title,
    Fight,
    /// Entre deux boss : les mutations du suivant sont affichées.
    Interlude {
        left: f32,
        mutations: Vec<Mutation>,
        kill_time: f32,
    },
    Over,
}

#[derive(Debug, Clone)]
pub struct Game {
    pub mode: Mode,
    pub paused: bool,
    pub player: Player,
    pub boss: Option<Boss>,
    pub genome: Genome,
    pub log: FightLog,
    pub bullets: Vec<Bullet>,
    pub sparks: Vec<Spark>,
    pub pickups: Pickups,
    pub blast: Option<Blast>,
    /// Temps restant de la pluie de flèches, et avant sa prochaine salve.
    volley_left: f32,
    volley_gap: f32,
    /// Les sons du dernier pas.
    pub sounds: Vec<Sound>,
    pub clock: f32,
    pub score: u64,
    pub best: u64,
    /// Amplitude du tremblement d'écran, en pixels.
    pub shake: f32,
    /// Mode développeur : la touche dédiée rallonge la bougie, et les
    /// parties ainsi aidées ne comptent pas pour le record.
    pub dev_mode: bool,
    rng: Rng,
}

impl Game {
    pub fn new(seed: u64) -> Self {
        Self {
            mode: Mode::Title,
            paused: false,
            player: Player::new(),
            boss: None,
            genome: Genome::first(),
            log: FightLog::default(),
            bullets: Vec::new(),
            sparks: Vec::new(),
            pickups: Pickups::default(),
            blast: None,
            volley_left: 0.0,
            volley_gap: 0.0,
            sounds: Vec::new(),
            clock: START_CLOCK,
            score: 0,
            best: 0,
            shake: 0.0,
            dev_mode: false,
            rng: Rng::new(seed),
        }
    }

    pub fn generation(&self) -> u32 {
        self.genome.generation
    }

    fn start_run(&mut self) {
        self.genome = Genome::first();
        self.clock = START_CLOCK;
        self.score = 0;
        self.player = Player::new();
        self.bullets.clear();
        self.pickups = Pickups::default();
        self.blast = None;
        self.volley_left = 0.0;
        self.paused = false;
        self.spawn_boss();
        self.mode = Mode::Fight;
    }

    fn spawn_boss(&mut self) {
        let at = self.drop_point();
        self.boss = Some(Boss::build(&self.genome, &mut self.rng, at));
        self.log = FightLog::default();
        self.sounds.push(Sound::Descent);
    }

    /// Où l'Araignée descend du plafond : devant l'archer, à bonne distance,
    /// dans la salle ; derrière lui s'il est collé au mur du fond.
    fn drop_point(&self) -> Vec2 {
        let limit = Vec2::new(HALF_W - 120.0, HALF_H - 120.0);
        let ahead = (self.player.pos + Vec2::new(0.0, DROP_DISTANCE)).clamp(-limit, limit);
        if ahead.distance(self.player.pos) >= DROP_DISTANCE * 0.8 {
            ahead
        } else {
            (self.player.pos - Vec2::new(0.0, DROP_DISTANCE)).clamp(-limit, limit)
        }
    }

    pub fn step(&mut self, dt: f32, input: &Input) {
        self.sounds.clear();
        self.update_sparks(dt);
        if matches!(self.mode, Mode::Title | Mode::Over) {
            if input.start {
                self.start_run();
            }
            return;
        }
        if self.dev_mode && input.add_time {
            self.clock = (self.clock + DEV_TIME_BONUS).min(DEV_MAX_CLOCK);
        }
        if input.pause {
            self.paused = !self.paused;
        }
        if self.paused {
            return;
        }

        self.shake = (self.shake - dt * 40.0).max(0.0);
        if let Some(blast) = &mut self.blast {
            blast.left -= dt;
        }
        self.blast.take_if(|b| b.left <= 0.0);
        self.player.update(dt, input.axis, input.focus);
        self.collect_pickups(dt);
        self.player.aim_at(input.aim);
        if input.switch_weapon {
            self.player.weapon = self.player.weapon.other();
            self.sounds.push(Sound::Switch);
        }
        if input.fire {
            let before = self.bullets.len();
            self.player.fire(input.focus, &mut self.bullets);
            if self.bullets.len() > before {
                self.sounds.push(match self.player.weapon {
                    Weapon::Bow => Sound::Arrow,
                    Weapon::Crossbow => Sound::Bolt,
                });
            }
        }

        if let Mode::Interlude { left, .. } = &mut self.mode {
            *left -= dt;
            let done = *left <= 0.0;
            self.move_bullets(dt);
            if done {
                self.spawn_boss();
                self.mode = Mode::Fight;
            }
            return;
        }
        self.rain_arrows(dt);
        self.fight_step(dt);
    }

    fn collect_pickups(&mut self, dt: f32) {
        let armed = self.boss.as_ref().is_some_and(|b| b.descent <= 0.0);
        for kind in self.pickups.collect(dt, self.player.pos, armed) {
            match kind {
                PickupKind::Potion => {
                    // Une bougie déjà rallongée (mode développeur) le reste.
                    let refilled = (self.clock + POTION_BONUS).min(MAX_CLOCK);
                    self.clock = self.clock.max(refilled);
                    self.sounds.push(Sound::Potion);
                }
                PickupKind::Bomb(Bomb::Blast) => self.explode(),
                PickupKind::Bomb(Bomb::Volley) => {
                    self.volley_left = VOLLEY_TIME;
                    self.volley_gap = 0.0;
                    self.sounds.push(Sound::Volley);
                }
                PickupKind::Bomb(Bomb::Frost) => self.freeze(),
            }
            burst(
                &mut self.sparks,
                &mut self.rng,
                self.player.pos,
                14,
                160.0,
                0.5,
                Tint::Player,
            );
        }
    }

    /// Dégage le chemin : efface les tirs alentour, abîme les membres à
    /// portée et protège l'archer.
    fn explode(&mut self) {
        let Some(boss) = self.boss.as_mut() else {
            return;
        };
        let at = self.player.pos;
        self.player.invulnerable = self.player.invulnerable.max(BLAST_SHIELD);
        self.blast = Some(Blast {
            pos: at,
            left: BLAST_TIME,
        });
        self.shake += 14.0;
        self.sounds.push(Sound::Blast);
        burst(
            &mut self.sparks,
            &mut self.rng,
            at,
            50,
            620.0,
            0.7,
            Tint::Player,
        );
        self.bullets
            .retain(|b| !b.source.hostile() || b.pos.distance(at) > BLAST_RADIUS);
        // Le corps, en tête de liste, est épargné : l'achever reste
        // l'affaire des flèches.
        for i in 1..boss.parts.len() {
            if boss.parts[i].alive
                && boss.world_pos(i).distance(at) < BLAST_RADIUS + boss.parts[i].radius
                && let Hit::Destroyed(list) = boss.damage(i, BLAST_DAMAGE)
            {
                self.score += 500 * list.len() as u64;
                sever(boss, &list, &mut self.log, &mut self.sparks, &mut self.rng);
            }
        }
    }

    /// Paralyse l'Araignée, où qu'elle soit dans la salle.
    fn freeze(&mut self) {
        let Some(boss) = self.boss.as_mut() else {
            return;
        };
        boss.frozen = FROST_TIME;
        self.sounds.push(Sound::Frost);
        burst(
            &mut self.sparks,
            &mut self.rng,
            boss.pos,
            60,
            300.0,
            0.9,
            Tint::Frost,
        );
    }

    /// La pluie de flèches : elles surgissent tout autour de l'Araignée et
    /// convergent sur elle, sans que l'archer ait à viser.
    fn rain_arrows(&mut self, dt: f32) {
        if self.volley_left <= 0.0 {
            return;
        }
        let Some(target) = self.boss.as_ref().map(|b| b.pos) else {
            return;
        };
        self.volley_left -= dt;
        self.volley_gap -= dt;
        if self.volley_gap > 0.0 {
            return;
        }
        self.volley_gap += VOLLEY_GAP;
        let room = Vec2::new(HALF_W, HALF_H);
        for _ in 0..VOLLEY_ARROWS {
            let around = Vec2::from_angle(self.rng.range(0.0, std::f32::consts::TAU));
            // Un peu de dispersion, pour toucher aussi les membres.
            let aside = around.perp() * self.rng.range(-45.0, 45.0);
            let pos = (target + around * VOLLEY_DISTANCE).clamp(-room, room);
            self.bullets.push(Bullet {
                pos,
                vel: (target + aside - pos).normalize_or(-around) * 620.0,
                radius: 4.0,
                damage: VOLLEY_DAMAGE,
                source: Source::Volley,
            });
        }
    }

    fn update_sparks(&mut self, dt: f32) {
        for s in &mut self.sparks {
            s.pos += s.vel * dt;
            s.vel *= 1.0 - 2.5 * dt;
            s.life -= dt;
        }
        self.sparks.retain(|s| s.life > 0.0);
    }

    fn move_bullets(&mut self, dt: f32) {
        for b in &mut self.bullets {
            b.pos += b.vel * dt;
        }
        let bounds = Vec2::new(HALF_W + 40.0, HALF_H + 40.0);
        self.bullets
            .retain(|b| b.pos.x.abs() < bounds.x && b.pos.y.abs() < bounds.y);
    }

    fn fight_step(&mut self, dt: f32) {
        self.log.duration += dt;
        let spider = self.boss.as_ref().map_or(Vec2::ZERO, |b| b.pos);
        if self.player.pos.distance(spider) < CLOSE_RANGE {
            self.log.time_close += dt;
        } else {
            self.log.time_far += dt;
        }

        let boss = self.boss.as_mut().expect("un boss est présent en combat");
        let (before, taut, lunging) = (self.bullets.len(), boss.taut_threads(), boss.lunging());
        boss.update(dt, self.player.pos, &mut self.bullets);
        for kind in PartKind::ALL {
            let spat = |b: &Bullet| b.source == Source::Boss(kind);
            if self.bullets[before..].iter().any(spat) {
                self.sounds.extend(Sound::spat_by(kind));
            }
        }
        if boss.taut_threads() > taut {
            self.sounds.push(Sound::SilkTaut);
        }
        if boss.lunging() && !lunging {
            self.sounds.push(Sound::Lunge);
        }
        self.move_bullets(dt);
        self.pickups
            .drop_on_schedule(dt, self.genome.generation, self.player.pos, &mut self.rng);

        let killed = self.resolve_player_shots();
        if !killed {
            self.resolve_enemy_contact();
        }

        let second = self.clock.ceil();
        self.clock -= dt;
        if self.clock > 0.0 && self.clock < TOLL_FROM && self.clock.ceil() < second {
            self.sounds.push(Sound::Toll);
        }
        if killed {
            self.on_kill();
        } else if self.clock <= 0.0 {
            self.clock = 0.0;
            if !self.dev_mode {
                self.best = self.best.max(self.score);
            }
            self.mode = Mode::Over;
            self.sounds.push(Sound::CandleOut);
        }
    }

    /// Applique les tirs du joueur au boss ; vrai si le cœur est tombé.
    fn resolve_player_shots(&mut self) -> bool {
        let Self {
            bullets,
            boss,
            log,
            sparks,
            sounds,
            score,
            shake,
            rng,
            player,
            ..
        } = self;
        let archer = player.pos;
        let boss = boss.as_mut().expect("un boss est présent en combat");
        let mut killed = false;
        let mut i = 0;
        while i < bullets.len() {
            let b = &bullets[i];
            let weapon = match b.source {
                Source::Player(weapon) => Some(weapon),
                Source::Volley => None,
                Source::Boss(_) => {
                    i += 1;
                    continue;
                }
            };
            let Some(idx) = boss.hit_test(b.pos, b.radius, archer) else {
                i += 1;
                continue;
            };
            let (kind, amount, at) = (boss.parts[idx].kind, b.damage, b.pos);
            bullets.swap_remove(i);
            log.record_damage(kind, weapon, amount);
            *score += (amount * 10.0) as u64;
            burst(sparks, rng, at, 2, 120.0, 0.18, Tint::Player);
            sounds.push(if kind == PartKind::Carapace {
                Sound::Chitin
            } else {
                Sound::Flesh
            });
            match boss.damage(idx, amount) {
                Hit::Damaged => {}
                Hit::Destroyed(list) => {
                    *score += 500 * list.len() as u64;
                    sever(boss, &list, log, sparks, rng);
                    *shake += 5.0;
                    sounds.push(Sound::Severed);
                }
                Hit::Killed => {
                    killed = true;
                    break;
                }
            }
        }
        killed
    }

    fn resolve_enemy_contact(&mut self) {
        if self.player.invulnerable > 0.0 {
            return;
        }
        let at = self.player.pos;
        let shot = self.bullets.iter().position(|b| {
            matches!(b.source, Source::Boss(_)) && b.pos.distance(at) < b.radius + HITBOX
        });
        let culprit = match shot {
            Some(i) => match self.bullets.swap_remove(i).source {
                Source::Boss(kind) => Some(kind),
                Source::Player(_) | Source::Volley => None,
            },
            None => self
                .boss
                .as_ref()
                .and_then(|boss| boss.hit_test(at, HITBOX, at).map(|i| boss.parts[i].kind)),
        };
        let Some(kind) = culprit else {
            return;
        };

        self.clock -= HIT_PENALTY;
        self.player.invulnerable = INVULNERABLE;
        self.log.hits_by_kind[kind] += 1;
        self.shake += 12.0;
        self.sounds.push(Sound::Hurt);
        burst(
            &mut self.sparks,
            &mut self.rng,
            at,
            30,
            320.0,
            0.8,
            Tint::Player,
        );
        let (sparks, rng) = (&mut self.sparks, &mut self.rng);
        self.bullets.retain(|b| {
            let cleared = matches!(b.source, Source::Boss(_)) && b.pos.distance(at) < MERCY_RADIUS;
            if cleared {
                burst(sparks, rng, b.pos, 1, 60.0, 0.3, Tint::Player);
            }
            !cleared
        });
    }

    fn on_kill(&mut self) {
        let boss = self.boss.take().expect("le boss vient de tomber");
        for i in 0..boss.parts.len() {
            let kind = boss.parts[i].kind;
            burst(
                &mut self.sparks,
                &mut self.rng,
                boss.world_pos(i),
                16,
                340.0,
                1.0,
                Tint::Part(kind),
            );
        }
        let kill_time = self.log.duration;
        self.score +=
            u64::from(boss.generation) * 1000 + ((60.0 - kill_time).max(0.0) * 50.0) as u64;
        self.clock = (self.clock + KILL_BONUS).min(MAX_CLOCK);
        self.volley_left = 0.0;
        self.bullets.retain(|b| !b.source.hostile());
        self.shake += 18.0;
        self.sounds.push(Sound::SpiderDown);

        let (next, mutations) = evolve(&self.genome, &self.log);
        self.genome = next;
        self.mode = Mode::Interlude {
            left: INTERLUDE,
            mutations,
            kill_time,
        };
    }
}

/// Les membres tranchés comptent pour la mue suivante et éclatent.
fn sever(boss: &Boss, list: &[usize], log: &mut FightLog, sparks: &mut Vec<Spark>, rng: &mut Rng) {
    for &part in list {
        let kind = boss.parts[part].kind;
        log.destroyed_by_kind[kind] += 1;
        burst(
            sparks,
            rng,
            boss.world_pos(part),
            24,
            260.0,
            0.7,
            Tint::Part(kind),
        );
    }
}

fn burst(
    sparks: &mut Vec<Spark>,
    rng: &mut Rng,
    pos: Vec2,
    n: usize,
    speed: f32,
    life: f32,
    tint: Tint,
) {
    for _ in 0..n {
        let dir = Vec2::from_angle(rng.range(0.0, std::f32::consts::TAU));
        let life = life * rng.range(0.5, 1.0);
        sparks.push(Spark {
            pos,
            vel: dir * speed * rng.range(0.3, 1.0),
            life,
            max_life: life,
            tint,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn started() -> Game {
        let mut g = Game::new(42);
        g.step(
            DT,
            &Input {
                start: true,
                ..Input::default()
            },
        );
        g
    }

    fn idle(game: &mut Game, seconds: f32) {
        for _ in 0..(seconds / DT) as usize {
            game.step(DT, &Input::default());
        }
    }

    #[test]
    fn start_input_begins_a_fight() {
        let g = started();
        assert_eq!(g.mode, Mode::Fight);
        assert!(g.boss.is_some());
        assert_eq!(g.clock, START_CLOCK);
    }

    #[test]
    fn the_clock_runs_during_a_fight() {
        let mut g = started();
        g.player.invulnerable = 100.0;
        idle(&mut g, 1.0);
        assert!((g.clock - (START_CLOCK - 1.0)).abs() < 0.05);
    }

    #[test]
    fn a_hit_costs_time_then_grants_invulnerability() {
        let mut g = started();
        let enemy_shot = |at: Vec2| Bullet {
            pos: at,
            vel: Vec2::ZERO,
            radius: 5.0,
            damage: 1.0,
            source: Source::Boss(PartKind::Fang),
        };
        let before = g.clock;
        g.bullets.push(enemy_shot(g.player.pos));
        g.step(DT, &Input::default());
        assert!((before - g.clock - HIT_PENALTY).abs() < 0.05);
        assert_eq!(g.log.hits_by_kind[PartKind::Fang], 1);

        let before = g.clock;
        g.bullets.push(enemy_shot(g.player.pos));
        g.step(DT, &Input::default());
        assert!(before - g.clock < 1.0, "invulnérable juste après un coup");
    }

    #[test]
    fn killing_the_core_evolves_the_next_boss() {
        let mut g = started();
        let boss = g.boss.as_mut().unwrap();
        // Le boss entre par le haut, hors de l'aire de jeu : on le pose dedans.
        boss.descent = 0.0;
        boss.pos = Vec2::new(0.0, 170.0);
        boss.parts[0].hp = 0.5;
        let core = boss.world_pos(0);
        g.bullets.push(Bullet {
            pos: core,
            vel: Vec2::ZERO,
            radius: 4.0,
            damage: 1.0,
            source: Source::Player(Weapon::Crossbow),
        });
        let before = g.clock;
        g.step(DT, &Input::default());
        assert!(matches!(g.mode, Mode::Interlude { .. }));
        assert_eq!(g.generation(), 2);
        assert!(g.clock > before);

        idle(&mut g, INTERLUDE + 0.1);
        assert_eq!(g.mode, Mode::Fight);
        assert_eq!(g.boss.as_ref().unwrap().generation, 2);
    }

    #[test]
    fn the_spider_drops_near_the_archer_even_against_a_wall() {
        for at in [
            Vec2::ZERO,
            Vec2::new(0.0, HALF_H - 20.0),
            Vec2::new(HALF_W - 20.0, -HALF_H + 20.0),
        ] {
            let mut g = Game::new(1);
            g.player.pos = at;
            let drop = g.drop_point();
            let d = drop.distance(at);
            assert!((200.0..=420.0).contains(&d), "chute à {d} px de l'archer");
            assert!(drop.x.abs() < HALF_W && drop.y.abs() < HALF_H);
        }
    }

    #[test]
    fn running_out_of_time_ends_the_game() {
        let mut g = started();
        g.clock = 0.01;
        g.score = 1234;
        g.player.invulnerable = 100.0;
        g.step(DT, &Input::default());
        assert_eq!(g.mode, Mode::Over);
        assert_eq!(g.best, 1234);
    }

    #[test]
    fn the_dev_time_key_only_works_in_dev_mode() {
        let add = Input {
            add_time: true,
            ..Input::default()
        };
        let mut g = started();
        g.player.invulnerable = 100.0;
        let before = g.clock;
        g.step(DT, &add);
        assert!(
            g.clock < before,
            "sans mode développeur, la touche est sans effet"
        );

        g.dev_mode = true;
        let before = g.clock;
        g.step(DT, &add);
        assert!((g.clock - (before + DEV_TIME_BONUS - DT)).abs() < 1e-3);
        // Au-delà de la bougie normale, mais pas sans fin.
        for _ in 0..200 {
            g.step(DT, &add);
        }
        assert!(g.clock > MAX_CLOCK && g.clock <= DEV_MAX_CLOCK);
    }

    #[test]
    fn dev_runs_do_not_set_the_record() {
        let mut g = started();
        g.dev_mode = true;
        g.score = 5000;
        g.clock = 0.01;
        g.player.invulnerable = 100.0;
        g.step(DT, &Input::default());
        assert_eq!(g.mode, Mode::Over);
        assert_eq!(g.best, 0);
    }

    #[test]
    fn a_fight_is_heard() {
        let mut g = started();
        assert_eq!(g.sounds, [Sound::Descent]);
        let mut heard = Vec::new();
        let mut listen = |g: &mut Game, input: &Input, seconds: f32| {
            for _ in 0..(seconds / DT) as usize {
                g.step(DT, input);
                heard.append(&mut g.sounds.clone());
            }
        };
        let fire = Input {
            fire: true,
            ..Input::default()
        };
        g.clock = MAX_CLOCK;
        listen(&mut g, &fire, 30.0);
        g.genome = Genome::first();
        g.clock = 3.0;
        g.player.invulnerable = 100.0;
        listen(&mut g, &Input::default(), 9.0);
        for sound in [
            Sound::Arrow,
            Sound::Flesh,
            Sound::Venom,
            Sound::Lunge,
            Sound::Hurt,
            Sound::Toll,
            Sound::CandleOut,
        ] {
            assert!(heard.contains(&sound), "{sound:?} jamais entendu");
        }
        assert_eq!(g.mode, Mode::Over);
        assert!(g.sounds.is_empty(), "le silence une fois la partie finie");
    }

    /// Un combat où l'Araignée est déjà au sol, à `distance` de l'archer.
    fn facing_the_spider(distance: f32) -> Game {
        let mut g = started();
        let boss = g.boss.as_mut().unwrap();
        boss.descent = 0.0;
        g.player.pos = Vec2::ZERO;
        boss.pos = Vec2::new(0.0, distance);
        g
    }

    fn put_down(g: &mut Game, kind: PickupKind, pos: Vec2) {
        let left = pickup::LIFETIME;
        g.pickups.items.push(pickup::Pickup { kind, pos, left });
    }

    #[test]
    fn a_potion_gives_time_back_without_overfilling() {
        let mut g = started();
        let at = g.player.pos;
        g.clock = 30.0;
        put_down(&mut g, PickupKind::Potion, at);
        g.step(DT, &Input::default());
        assert!((g.clock - (30.0 + POTION_BONUS - DT)).abs() < 1e-3);
        assert!(g.pickups.items.is_empty());
        assert!(g.sounds.contains(&Sound::Potion));

        g.clock = MAX_CLOCK - 1.0;
        put_down(&mut g, PickupKind::Potion, at);
        g.step(DT, &Input::default());
        assert!(g.clock <= MAX_CLOCK);
    }

    #[test]
    fn potions_and_bombs_both_appear_then_vanish() {
        let mut g = started();
        let (mut potions, mut bombs) = (0, 0);
        let mut seen = 0;
        for _ in 0..(60.0 / DT) as usize {
            g.player.invulnerable = 100.0;
            g.clock = 50.0;
            g.step(DT, &Input::default());
            if g.pickups.items.len() > seen {
                let item = g.pickups.items.last().unwrap();
                assert!(item.pos.x.abs() < HALF_W && item.pos.y.abs() < HALF_H);
                match item.kind {
                    PickupKind::Potion => potions += 1,
                    PickupKind::Bomb(_) => bombs += 1,
                }
            }
            seen = g.pickups.items.len();
        }
        assert!(
            potions >= 2 && bombs >= 2,
            "{potions} potions, {bombs} bombes"
        );
        assert!(seen <= 2, "les objets oubliés disparaissent");
    }

    fn take(g: &mut Game, bomb: Bomb) {
        let at = g.player.pos;
        put_down(g, PickupKind::Bomb(bomb), at);
        g.step(DT, &Input::default());
        assert!(g.pickups.items.is_empty(), "elle part dès qu'on la touche");
    }

    #[test]
    fn the_blast_clears_the_way_and_shields_the_archer() {
        let mut g = facing_the_spider(150.0);
        let shot = |x: f32, source| Bullet {
            pos: Vec2::new(x, 0.0),
            vel: Vec2::ZERO,
            radius: 5.0,
            damage: 1.0,
            source,
        };
        let venom = Source::Boss(PartKind::Fang);
        g.bullets = vec![
            shot(-60.0, venom),
            shot(-BLAST_RADIUS - 50.0, venom),
            shot(-200.0, Source::Player(Weapon::Bow)),
        ];
        let body = g.boss.as_ref().unwrap().parts[0].hp;
        take(&mut g, Bomb::Blast);
        assert_eq!(g.bullets.len(), 2, "seul le tir ennemi proche s'efface");
        let boss = g.boss.as_ref().unwrap();
        assert_eq!(boss.alive_count(PartKind::Leg), 0, "les pattes cèdent");
        assert_eq!(boss.parts[0].hp, body, "le corps est épargné");

        let clock = g.clock;
        idle(&mut g, 1.0);
        assert!(clock - g.clock < 1.1, "l'archer n'est pas blessé");
    }

    #[test]
    fn the_volley_hurts_the_spider_without_aiming() {
        let mut g = facing_the_spider(400.0);
        g.player.invulnerable = 100.0;
        let health = |g: &Game| -> f32 {
            let parts = &g.boss.as_ref().unwrap().parts;
            parts.iter().map(|p| p.hp.max(0.0)).sum()
        };
        let before = health(&g);
        take(&mut g, Bomb::Volley);
        idle(&mut g, 4.0);
        assert!(before - health(&g) > 80.0, "{} dégâts", before - health(&g));
        assert_eq!(g.log.damage_bow + g.log.damage_crossbow, 0.0);
        assert!(g.bullets.iter().all(|b| b.source != Source::Volley));
    }

    #[test]
    fn frost_paralyses_the_spider_for_a_while() {
        let mut g = facing_the_spider(400.0);
        take(&mut g, Bomb::Frost);
        let held = g.boss.as_ref().unwrap().pos;
        g.bullets.clear();
        idle(&mut g, FROST_TIME - 0.5);
        assert_eq!(g.boss.as_ref().unwrap().pos, held);
        assert!(g.bullets.is_empty(), "elle ne crache plus");
        idle(&mut g, 1.5);
        assert_ne!(g.boss.as_ref().unwrap().pos, held, "puis elle repart");
    }

    #[test]
    fn bombs_wait_for_the_spider_to_land() {
        let mut g = started();
        let at = g.player.pos;
        put_down(&mut g, PickupKind::Bomb(Bomb::Frost), at);
        g.step(DT, &Input::default());
        assert_eq!(g.pickups.items.len(), 1);
        idle(&mut g, 2.0);
        assert!(g.pickups.items.is_empty());
        assert!(g.boss.as_ref().unwrap().frozen > 0.0);
    }

    #[test]
    fn pause_freezes_the_clock() {
        let mut g = started();
        g.step(
            DT,
            &Input {
                pause: true,
                ..Input::default()
            },
        );
        let frozen = g.clock;
        idle(&mut g, 1.0);
        assert_eq!(g.clock, frozen);
    }

    #[test]
    fn same_seed_and_inputs_replay_identically() {
        let run = || {
            let mut g = started();
            let input = Input {
                axis: Vec2::new(0.3, 0.0),
                fire: true,
                ..Input::default()
            };
            for _ in 0..60 * 20 {
                g.step(DT, &input);
            }
            (g.score, g.clock, g.bullets.len(), g.player.pos)
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn a_player_who_just_shoots_eventually_kills_a_boss() {
        let mut g = started();
        g.player.invulnerable = f32::INFINITY;
        let input = Input {
            fire: true,
            ..Input::default()
        };
        for _ in 0..60 * 80 {
            g.step(DT, &input);
            if g.generation() > 1 {
                return;
            }
        }
        panic!("le premier boss doit tomber sous un tir continu");
    }
}
