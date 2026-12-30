//! L'Araignée : un arbre de membres autour de son corps.
//!
//! Chaque membre est rattaché à un parent plus proche du corps ; trancher un
//! membre détruit tout ce qui en dépend. Les pattes, posées en premier tout
//! autour du corps, ne portent jamais rien. La disposition est symétrique
//! (paires miroir de part et d'autre de l'axe vertical).

use glam::Vec2;

use super::genome::{Genome, PartKind};
use super::rng::Rng;
use super::{Bullet, HALF_H, HALF_W, Source};

/// Durée de la descente du plafond, au bout du fil, avant le combat.
pub const DESCENT: f32 = 1.6;
/// Demi-envergure maximale de la disposition des membres autour du corps.
const LAYOUT_HALF_W: f32 = 210.0;
/// Distance au mur que le corps ne franchit pas (les pattes dépassent).
const WALL_MARGIN: f32 = 90.0;
/// Vitesse de rotation vers l'archer (radians par seconde).
const TURN_RATE: f32 = 2.2;
/// Cycle de chasse : l'Araignée tourne autour de l'archer, puis fond sur lui.
const HUNT_CYCLE: f32 = 7.0;
const LUNGE: f32 = 1.3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpinneretState {
    Idle,
    /// Visée verrouillée : la ligne de tir est affichée avant la rafale.
    Charging {
        left: f32,
        dir: Vec2,
    },
    Firing {
        shots: u32,
        gap: f32,
        dir: Vec2,
    },
}

#[derive(Debug, Clone)]
pub struct Part {
    pub kind: PartKind,
    /// Position relative au corps.
    pub offset: Vec2,
    /// Index du parent ; toujours inférieur à l'index du module.
    pub parent: Option<usize>,
    pub radius: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub alive: bool,
    pub cooldown: f32,
    /// Éclair blanc quand le module est touché.
    pub flash: f32,
    pub spinneret: SpinneretState,
}

/// Résultat d'un impact sur l'Araignée.
#[derive(Debug, Clone, PartialEq)]
pub enum Hit {
    Damaged,
    /// Modules détruits : celui touché puis ceux qui en dépendaient.
    Destroyed(Vec<usize>),
    /// Le corps est tombé.
    Killed,
}

#[derive(Debug, Clone)]
pub struct Boss {
    pub pos: Vec2,
    /// Orientation : les décalages des membres sont exprimés dans un repère
    /// local où l'avant (la face) est −Y, tourné de cet angle.
    pub heading: f32,
    /// Angle autour de l'archer sur lequel l'Araignée cherche à se placer.
    orbit: f32,
    pub parts: Vec<Part>,
    pub generation: u32,
    pub time: f32,
    /// Temps restant de la descente : l'Araignée ne crache rien et ne peut
    /// pas être touchée tant qu'elle pend à son fil.
    pub descent: f32,
    /// Temps pendant lequel une bombe la laisse immobile et muette.
    pub stunned: f32,
    fire_rate: f32,
    bullet_speed: f32,
}

fn radius(kind: PartKind) -> f32 {
    match kind {
        PartKind::Body => 26.0,
        PartKind::Carapace => 19.0,
        PartKind::Fang => 13.0,
        PartKind::EggSac => 15.0,
        PartKind::Spinneret => 12.0,
        PartKind::Leg => 10.0,
    }
}

fn base_hp(kind: PartKind) -> f32 {
    match kind {
        PartKind::Body => 170.0,
        PartKind::Carapace => 45.0,
        PartKind::Fang => 18.0,
        PartKind::EggSac => 24.0,
        PartKind::Spinneret => 20.0,
        PartKind::Leg => 22.0,
    }
}

/// Angle préféré (degrés) côté droit ; -90° pointe vers le joueur.
fn preferred_angle(kind: PartKind) -> f32 {
    match kind {
        PartKind::Body => 0.0,
        PartKind::Carapace => -70.0,
        PartKind::Fang => -20.0,
        PartKind::EggSac => 20.0,
        PartKind::Spinneret => -45.0,
        PartKind::Leg => 0.0,
    }
}

/// Un module seul se place sur l'axe : devant (vers le joueur) ou derrière.
fn axis_angle(kind: PartKind) -> f32 {
    match kind {
        // Le sac d'œufs se porte sur l'abdomen, derrière le corps.
        PartKind::EggSac | PartKind::Leg => 90.0,
        _ => -90.0,
    }
}

const GAP: f32 = 5.0;

/// Les pattes d'abord, pour qu'elles entourent le corps au plus près.
const PLACEMENT_ORDER: [PartKind; 5] = [
    PartKind::Leg,
    PartKind::Carapace,
    PartKind::Fang,
    PartKind::EggSac,
    PartKind::Spinneret,
];

impl Boss {
    /// Assemble l'Araignée décrite par le génome.
    pub fn build(genome: &Genome, rng: &mut Rng, at: Vec2) -> Self {
        let mut boss = Self {
            pos: at,
            heading: 0.0,
            orbit: rng.range(0.0, std::f32::consts::TAU),
            parts: Vec::new(),
            generation: genome.generation,
            time: 0.0,
            descent: DESCENT,
            stunned: 0.0,
            fire_rate: genome.fire_rate,
            bullet_speed: genome.bullet_speed,
        };
        // mirror[i] : index du symétrique de i (lui-même s'il est sur l'axe).
        let mut mirror = Vec::new();
        boss.push_part(genome, rng, PartKind::Body, Vec2::ZERO, None);
        mirror.push(0);

        for kind in PLACEMENT_ORDER {
            let count = genome.traits[kind].count;
            for _ in 0..count / 2 {
                let Some(p) = boss.find_spot(kind, genome.spacing, rng, true) else {
                    continue;
                };
                let parent = boss.parent_for(p);
                boss.push_part(genome, rng, kind, p, Some(parent));
                let right = boss.parts.len() - 1;
                let left_p = Vec2::new(-p.x, p.y);
                boss.push_part(genome, rng, kind, left_p, Some(mirror[parent]));
                mirror.push(right + 1);
                mirror.push(right);
            }
            if count % 2 == 1
                && let Some(p) = boss.find_spot(kind, genome.spacing, rng, false)
            {
                let parent = boss.parent_for(p);
                boss.push_part(genome, rng, kind, p, Some(parent));
                mirror.push(boss.parts.len() - 1);
            }
        }
        boss
    }

    fn push_part(
        &mut self,
        genome: &Genome,
        rng: &mut Rng,
        kind: PartKind,
        offset: Vec2,
        parent: Option<usize>,
    ) {
        let hp = base_hp(kind) * genome.traits[kind].toughness;
        self.parts.push(Part {
            kind,
            offset,
            parent,
            radius: radius(kind),
            hp,
            max_hp: hp,
            alive: true,
            cooldown: rng.range(0.6, 2.0),
            flash: 0.0,
            spinneret: SpinneretState::Idle,
        });
    }

    /// Cherche une place libre, d'abord près du cœur et de l'angle préféré.
    fn find_spot(&self, kind: PartKind, spacing: f32, rng: &mut Rng, pair: bool) -> Option<Vec2> {
        let r = radius(kind);
        for ring in 0..14 {
            let dist = (radius(PartKind::Body) + r + 10.0 + ring as f32 * 24.0) * spacing;
            let candidates: Vec<f32> = if pair {
                (0..13)
                    .map(|step| {
                        let magnitude = ((step + 1) / 2) as f32 * 15.0;
                        let sign = if step % 2 == 0 { 1.0 } else { -1.0 };
                        preferred_angle(kind) + sign * magnitude + rng.range(-5.0, 5.0)
                    })
                    .collect()
            } else {
                vec![axis_angle(kind)]
            };
            for angle in candidates {
                let mut p = Vec2::from_angle(angle.to_radians()) * dist;
                if !pair {
                    p.x = 0.0;
                }
                let in_bounds = p.x.abs() < LAYOUT_HALF_W && p.y.abs() < 200.0;
                let clear_of_axis = !pair || p.x > r + GAP;
                if in_bounds
                    && clear_of_axis
                    && self.fits(p, r)
                    && (!pair || self.fits(Vec2::new(-p.x, p.y), r))
                {
                    return Some(p);
                }
            }
        }
        None
    }

    fn fits(&self, p: Vec2, r: f32) -> bool {
        self.parts
            .iter()
            .all(|o| p.distance(o.offset) > r + o.radius + GAP)
    }

    /// Le parent est le module déjà posé le plus proche, parmi ceux plus
    /// près du cœur : l'arbre pousse vers l'extérieur.
    fn parent_for(&self, p: Vec2) -> usize {
        let reach = p.length();
        self.parts
            .iter()
            .enumerate()
            .filter(|(_, o)| o.kind != PartKind::Leg && o.offset.length() < reach)
            .min_by(|(_, a), (_, b)| p.distance(a.offset).total_cmp(&p.distance(b.offset)))
            .map_or(0, |(i, _)| i)
    }

    pub fn world_pos(&self, idx: usize) -> Vec2 {
        self.pos + Vec2::from_angle(self.heading).rotate(self.parts[idx].offset)
    }

    /// Direction de la face de l'Araignée, en coordonnées du monde.
    pub fn facing(&self) -> Vec2 {
        Vec2::from_angle(self.heading).rotate(Vec2::NEG_Y)
    }

    /// L'Araignée est en train de fondre sur l'archer.
    pub fn lunging(&self) -> bool {
        self.descent <= 0.0 && self.stunned <= 0.0 && self.time % HUNT_CYCLE > HUNT_CYCLE - LUNGE
    }

    /// Nombre de fils de soie tendus, prêts à partir.
    pub fn taut_threads(&self) -> usize {
        self.parts
            .iter()
            .filter(|p| p.alive && matches!(p.spinneret, SpinneretState::Charging { .. }))
            .count()
    }

    pub fn alive_count(&self, kind: PartKind) -> usize {
        self.parts
            .iter()
            .filter(|p| p.alive && p.kind == kind)
            .count()
    }

    /// Le membre touché par un cercle ; s'il y en a plusieurs, celui le plus
    /// proche de `from` (l'archer), c'est-à-dire celui qui fait écran.
    pub fn hit_test(&self, p: Vec2, r: f32, from: Vec2) -> Option<usize> {
        if self.descent > 0.0 {
            return None;
        }
        (0..self.parts.len())
            .filter(|&i| self.parts[i].alive)
            .map(|i| (i, self.world_pos(i)))
            .filter(|&(i, at)| at.distance(p) < self.parts[i].radius + r)
            .min_by(|(_, a), (_, b)| a.distance(from).total_cmp(&b.distance(from)))
            .map(|(i, _)| i)
    }

    pub fn damage(&mut self, idx: usize, amount: f32) -> Hit {
        let part = &mut self.parts[idx];
        if !part.alive {
            return Hit::Damaged;
        }
        part.hp -= amount;
        part.flash = 0.06;
        if part.hp > 0.0 {
            return Hit::Damaged;
        }
        if idx == 0 {
            for p in &mut self.parts {
                p.alive = false;
            }
            return Hit::Killed;
        }
        part.alive = false;
        let mut destroyed = vec![idx];
        // Les parents précèdent toujours leurs enfants : une passe suffit.
        for i in idx + 1..self.parts.len() {
            let orphan = self.parts[i]
                .parent
                .is_some_and(|parent| !self.parts[parent].alive);
            if self.parts[i].alive && orphan {
                self.parts[i].alive = false;
                destroyed.push(i);
            }
        }
        Hit::Destroyed(destroyed)
    }

    /// Déplacement dans l'arène : l'Araignée tourne autour de l'archer à
    /// distance, fond sur lui à chaque cycle, et pivote pour lui faire face.
    /// Les pattes la rendent plus vive : lui en trancher la ralentit.
    fn hunt(&mut self, dt: f32, target: Vec2) {
        let legs = self.alive_count(PartKind::Leg) as f32;
        let mobility = 1.0 + 0.12 * legs;
        let lunging = self.lunging();
        // Elle change parfois de sens en tournant autour de sa proie.
        let sense = if (self.time * 0.13).sin() >= 0.0 {
            1.0
        } else {
            -1.0
        };
        self.orbit += sense * 0.35 * mobility * dt;
        let (distance, speed) = if lunging {
            (40.0, 170.0 * mobility)
        } else {
            (210.0 + 40.0 * (self.time * 0.3).sin(), 65.0 * mobility)
        };
        let limit = Vec2::new(HALF_W - WALL_MARGIN, HALF_H - WALL_MARGIN);
        let goal = (target + Vec2::from_angle(self.orbit) * distance).clamp(-limit, limit);
        let step = goal - self.pos;
        self.pos += step.clamp_length_max(speed * dt);
        self.pos = self.pos.clamp(-limit, limit);

        let to_target = target - self.pos;
        if to_target.length_squared() > 1.0 {
            let wanted = to_target.to_angle() + std::f32::consts::FRAC_PI_2;
            let delta = wrap_angle(wanted - self.heading);
            self.heading = wrap_angle(self.heading + delta.clamp(-TURN_RATE * dt, TURN_RATE * dt));
        }
    }

    pub fn update(&mut self, dt: f32, target: Vec2, out: &mut Vec<Bullet>) {
        self.time += dt;
        for part in &mut self.parts {
            part.flash = (part.flash - dt).max(0.0);
        }
        if self.descent > 0.0 {
            self.descent = (self.descent - dt).max(0.0);
            return;
        }
        if self.stunned > 0.0 {
            self.stunned = (self.stunned - dt).max(0.0);
            return;
        }
        self.hunt(dt, target);

        let desperate = !self
            .parts
            .iter()
            .any(|p| p.alive && p.kind.fires() && p.kind != PartKind::Body);
        let (fire_rate, speed, generation, time) = (
            self.fire_rate,
            self.bullet_speed,
            self.generation,
            self.time,
        );
        let (pos, turn) = (self.pos, Vec2::from_angle(self.heading));

        for part in self.parts.iter_mut().filter(|p| p.alive) {
            let origin = pos + turn.rotate(part.offset);
            let aim = (target - origin).normalize_or(Vec2::NEG_Y);
            part.cooldown -= dt * fire_rate;
            let source = Source::Boss(part.kind);
            match part.kind {
                PartKind::Fang if part.cooldown <= 0.0 => {
                    part.cooldown = 1.2;
                    let spread: &[f32] = if generation >= 4 {
                        &[-12.0, 0.0, 12.0]
                    } else {
                        &[0.0]
                    };
                    for &deg in spread {
                        let dir = Vec2::from_angle(deg.to_radians()).rotate(aim);
                        out.push(enemy(origin, dir * 200.0 * speed, 5.0, source));
                    }
                }
                PartKind::EggSac if part.cooldown <= 0.0 => {
                    part.cooldown = 2.8;
                    let n = (8 + 2 * generation).min(24);
                    for i in 0..n {
                        let angle = time * 0.9 + i as f32 * std::f32::consts::TAU / n as f32;
                        out.push(enemy(
                            origin,
                            Vec2::from_angle(angle) * 130.0 * speed,
                            6.0,
                            source,
                        ));
                    }
                }
                PartKind::Spinneret => match part.spinneret {
                    SpinneretState::Idle if part.cooldown <= 0.0 => {
                        part.spinneret = SpinneretState::Charging {
                            left: 0.9,
                            dir: aim,
                        };
                    }
                    SpinneretState::Idle => {}
                    SpinneretState::Charging { left, dir } => {
                        let left = left - dt;
                        part.spinneret = if left <= 0.0 {
                            SpinneretState::Firing {
                                shots: 8,
                                gap: 0.0,
                                dir,
                            }
                        } else {
                            SpinneretState::Charging { left, dir }
                        };
                    }
                    SpinneretState::Firing { shots, gap, dir } => {
                        let gap = gap - dt;
                        part.spinneret = if gap > 0.0 {
                            SpinneretState::Firing { shots, gap, dir }
                        } else {
                            out.push(enemy(origin, dir * 420.0 * speed, 4.0, source));
                            if shots > 1 {
                                SpinneretState::Firing {
                                    shots: shots - 1,
                                    gap: 0.045,
                                    dir,
                                }
                            } else {
                                part.cooldown = 3.4;
                                SpinneretState::Idle
                            }
                        };
                    }
                },
                // Privé de ses armes, le cœur tire lui-même en spirale.
                PartKind::Body if desperate && part.cooldown <= 0.0 => {
                    part.cooldown = 0.12;
                    let dir = Vec2::from_angle(time * 2.7);
                    for d in [dir, -dir] {
                        out.push(enemy(origin, d * 150.0 * speed, 6.0, source));
                    }
                }
                PartKind::Body
                | PartKind::Fang
                | PartKind::EggSac
                | PartKind::Carapace
                | PartKind::Leg => {}
            }
        }
    }
}

/// Ramène un angle dans ]−π, π].
fn wrap_angle(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let a = a.rem_euclid(TAU);
    if a > PI { a - TAU } else { a }
}

fn enemy(pos: Vec2, vel: Vec2, radius: f32, source: Source) -> Bullet {
    Bullet {
        pos,
        vel,
        radius,
        damage: 1.0,
        source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::genome::{FightLog, evolve};

    fn grown_genome(steps: usize) -> Genome {
        let mut g = Genome::first();
        let mut log = FightLog {
            duration: 10.0,
            damage_crossbow: 50.0,
            time_close: 30.0,
            ..FightLog::default()
        };
        log.destroyed_by_kind[PartKind::Fang] = 1;
        for _ in 0..steps {
            g = evolve(&g, &log).0;
        }
        g
    }

    #[test]
    fn layout_has_no_overlap_and_respects_the_tree() {
        for seed in 0..20 {
            let g = grown_genome(6);
            let boss = Boss::build(&g, &mut Rng::new(seed), Vec2::ZERO);
            assert_eq!(boss.parts[0].kind, PartKind::Body);
            for (i, a) in boss.parts.iter().enumerate() {
                if let Some(parent) = a.parent {
                    assert!(parent < i, "parent placé après l'enfant");
                }
                for b in &boss.parts[i + 1..] {
                    assert!(a.offset.distance(b.offset) > a.radius + b.radius);
                }
            }
        }
    }

    #[test]
    fn layout_is_mirror_symmetric() {
        let boss = Boss::build(&grown_genome(5), &mut Rng::new(3), Vec2::ZERO);
        for p in &boss.parts {
            let mirrored = Vec2::new(-p.offset.x, p.offset.y);
            assert!(
                boss.parts
                    .iter()
                    .any(|q| q.kind == p.kind && q.offset.distance(mirrored) < 1e-3),
                "pas de symétrique pour {:?}",
                p.kind
            );
        }
    }

    #[test]
    fn genome_counts_are_built() {
        let g = Genome::first();
        let boss = Boss::build(&g, &mut Rng::new(1), Vec2::ZERO);
        assert_eq!(boss.alive_count(PartKind::Carapace), 2);
        assert_eq!(boss.alive_count(PartKind::Fang), 2);
    }

    #[test]
    fn every_leg_finds_a_place_and_carries_nothing() {
        for seed in 0..30 {
            let boss = Boss::build(&grown_genome(8), &mut Rng::new(seed), Vec2::ZERO);
            let wanted = grown_genome(8).traits[PartKind::Leg].count as usize;
            assert_eq!(boss.alive_count(PartKind::Leg), wanted, "graine {seed}");
            for p in &boss.parts {
                if let Some(parent) = p.parent {
                    assert_ne!(boss.parts[parent].kind, PartKind::Leg);
                }
            }
        }
    }

    #[test]
    fn destroying_a_part_destroys_its_dependents() {
        let mut boss = Boss::build(&grown_genome(6), &mut Rng::new(5), Vec2::ZERO);
        let parent = (1..boss.parts.len())
            .find(|&i| boss.parts.iter().any(|p| p.parent == Some(i)))
            .expect("au moins un module porte un enfant");
        let hp = boss.parts[parent].hp;
        let Hit::Destroyed(list) = boss.damage(parent, hp + 1.0) else {
            panic!("le module aurait dû tomber");
        };
        assert!(list.len() > 1);
        for child in boss.parts.iter().filter(|p| p.parent == Some(parent)) {
            assert!(!child.alive);
        }
        assert!(boss.parts[0].alive);
    }

    #[test]
    fn destroying_the_core_kills_the_boss() {
        let mut boss = Boss::build(&Genome::first(), &mut Rng::new(1), Vec2::ZERO);
        let hp = boss.parts[0].hp;
        assert_eq!(boss.damage(0, hp), Hit::Killed);
        assert!(boss.parts.iter().all(|p| !p.alive));
    }

    #[test]
    fn a_descending_spider_cannot_be_hit() {
        let boss = Boss::build(&Genome::first(), &mut Rng::new(1), Vec2::ZERO);
        assert!(boss.descent > 0.0);
        assert_eq!(boss.hit_test(boss.pos, 50.0, Vec2::ZERO), None);
    }

    #[test]
    fn hit_test_prefers_the_part_facing_the_player() {
        let mut boss = Boss::build(&Genome::first(), &mut Rng::new(1), Vec2::ZERO);
        boss.descent = 0.0;
        let lowest = (0..boss.parts.len())
            .min_by(|&a, &b| boss.parts[a].offset.y.total_cmp(&boss.parts[b].offset.y))
            .unwrap();
        let p = boss.world_pos(lowest);
        let archer_below = boss.pos + Vec2::new(0.0, -1000.0);
        assert_eq!(boss.hit_test(p, 500.0, archer_below), Some(lowest));
    }

    #[test]
    fn the_spider_turns_to_face_the_archer_and_stays_in_the_arena() {
        let mut boss = Boss::build(&Genome::first(), &mut Rng::new(2), Vec2::ZERO);
        boss.descent = 0.0;
        let archer = Vec2::new(-200.0, -280.0);
        let mut out = Vec::new();
        for _ in 0..60 * 20 {
            boss.update(1.0 / 60.0, archer, &mut out);
            assert!(boss.pos.x.abs() <= HALF_W && boss.pos.y.abs() <= HALF_H);
        }
        let toward = (archer - boss.pos).normalize();
        assert!(
            boss.facing().dot(toward) > 0.95,
            "elle doit faire face à l'archer"
        );
    }

    #[test]
    fn rotation_moves_the_limbs_with_the_body() {
        let mut boss = Boss::build(&Genome::first(), &mut Rng::new(4), Vec2::ZERO);
        let i = boss.parts.len() - 1;
        let before = boss.world_pos(i) - boss.pos;
        boss.heading = std::f32::consts::FRAC_PI_2;
        let after = boss.world_pos(i) - boss.pos;
        assert!((before.length() - after.length()).abs() < 1e-3);
        assert!(before.dot(after).abs() < 1e-2 * before.length_squared());
    }

    #[test]
    fn boss_enters_then_fires() {
        let mut boss = Boss::build(&Genome::first(), &mut Rng::new(1), Vec2::ZERO);
        let mut out = Vec::new();
        for _ in 0..60 * 8 {
            boss.update(1.0 / 60.0, Vec2::new(0.0, -300.0), &mut out);
        }
        assert_eq!(boss.descent, 0.0);
        assert!(!out.is_empty());
    }

    #[test]
    fn a_boss_without_weapons_fires_from_its_core() {
        let mut boss = Boss::build(&Genome::first(), &mut Rng::new(1), Vec2::ZERO);
        boss.descent = 0.0;
        for i in 1..boss.parts.len() {
            if boss.parts[i].kind == PartKind::Fang {
                boss.parts[i].alive = false;
            }
        }
        let mut out = Vec::new();
        for _ in 0..60 {
            boss.update(1.0 / 60.0, Vec2::ZERO, &mut out);
        }
        assert!(out.iter().any(|b| b.source == Source::Boss(PartKind::Body)));
    }
}
