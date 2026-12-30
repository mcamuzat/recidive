//! Le génome de l'Araignée et ses mutations.
//!
//! Après chaque combat, [`evolve`] lit le journal du combat ([`FightLog`]) et
//! produit la mue suivante : ce que le joueur a tranché repousse plus dur, ce
//! qui l'a blessé se multiplie, et sa façon de chasser appelle une riposte.

use std::fmt;
use std::ops::{Index, IndexMut};

use super::player::Weapon;

/// Nature d'un membre de l'Araignée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PartKind {
    /// Le corps (céphalothorax) : l'abattre achève l'Araignée.
    Body,
    /// Plaque de chitine qui ne crache rien mais arrête les traits.
    Carapace,
    /// Crochet : crache du venin visé, puis en gerbe.
    Fang,
    /// Sac d'œufs : éclot en couronne d'araignées minuscules.
    EggSac,
    /// Filière : tend un fil de soie annoncé, puis le projette d'un coup.
    Spinneret,
    /// Patte : ne crache rien, rend l'Araignée plus vive. Pousse par paires.
    Leg,
}

impl PartKind {
    pub const ALL: [PartKind; 6] = [
        PartKind::Body,
        PartKind::Carapace,
        PartKind::Fang,
        PartKind::EggSac,
        PartKind::Spinneret,
        PartKind::Leg,
    ];

    /// Les membres qui poussent ou tombent (tout sauf le corps).
    pub const MODULES: [PartKind; 5] = [
        PartKind::Carapace,
        PartKind::Fang,
        PartKind::EggSac,
        PartKind::Spinneret,
        PartKind::Leg,
    ];

    fn index(self) -> usize {
        match self {
            PartKind::Body => 0,
            PartKind::Carapace => 1,
            PartKind::Fang => 2,
            PartKind::EggSac => 3,
            PartKind::Spinneret => 4,
            PartKind::Leg => 5,
        }
    }

    /// Nom affiché, au singulier avec son article.
    pub fn one(self) -> &'static str {
        match self {
            PartKind::Body => "le corps",
            PartKind::Carapace => "une carapace",
            PartKind::Fang => "un crochet",
            PartKind::EggSac => "un sac d'œufs",
            PartKind::Spinneret => "une filière",
            PartKind::Leg => "une paire de pattes",
        }
    }

    /// Phrase de mutation quand ce membre repousse plus dur.
    pub fn hardened(self) -> &'static str {
        match self {
            PartKind::Body => "le corps s'épaissit",
            PartKind::Carapace => "les carapaces durcissent",
            PartKind::Fang => "les crochets repoussent plus durs",
            PartKind::EggSac => "les sacs d'œufs repoussent plus épais",
            PartKind::Spinneret => "les filières repoussent plus dures",
            PartKind::Leg => "les pattes repoussent plus dures",
        }
    }

    /// Combien de membres pousse une mutation : les pattes vont par paires.
    pub fn growth_step(self) -> u32 {
        match self {
            PartKind::Leg => 2,
            PartKind::Body
            | PartKind::Carapace
            | PartKind::Fang
            | PartKind::EggSac
            | PartKind::Spinneret => 1,
        }
    }

    pub fn fires(self) -> bool {
        match self {
            PartKind::Fang | PartKind::EggSac | PartKind::Spinneret | PartKind::Body => true,
            PartKind::Carapace | PartKind::Leg => false,
        }
    }
}

/// Une valeur par nature de module.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PerKind<T>([T; 6]);

impl<T> PerKind<T> {
    pub fn from_fn(mut f: impl FnMut(PartKind) -> T) -> Self {
        Self(PartKind::ALL.map(&mut f))
    }
}

impl<T> Index<PartKind> for PerKind<T> {
    type Output = T;
    fn index(&self, kind: PartKind) -> &T {
        &self.0[kind.index()]
    }
}

impl<T> IndexMut<PartKind> for PerKind<T> {
    fn index_mut(&mut self, kind: PartKind) -> &mut T {
        &mut self.0[kind.index()]
    }
}

/// Ce que le génome dit d'une nature de module.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Trait {
    /// Nombre de membres de cette nature (ignoré pour le corps, toujours seul).
    pub count: u32,
    /// Multiplicateur de points de structure.
    pub toughness: f32,
}

/// Au-delà, l'Araignée devient illisible : elle durcit au lieu de grandir.
pub const MAX_MODULES: u32 = 26;

#[derive(Debug, Clone, PartialEq)]
pub struct Genome {
    pub generation: u32,
    pub traits: PerKind<Trait>,
    /// Multiplicateur de cadence de tir.
    pub fire_rate: f32,
    /// Multiplicateur de vitesse des projectiles.
    pub bullet_speed: f32,
    /// Écartement des membres autour du corps.
    pub spacing: f32,
}

impl Genome {
    /// La toute première Araignée : huit pattes, deux carapaces, deux crochets.
    pub fn first() -> Self {
        let traits = PerKind::from_fn(|kind| Trait {
            count: match kind {
                PartKind::Leg => 8,
                PartKind::Carapace | PartKind::Fang => 2,
                _ => 0,
            },
            toughness: 1.0,
        });
        Self {
            generation: 1,
            traits,
            fire_rate: 1.0,
            bullet_speed: 1.0,
            spacing: 1.0,
        }
    }

    /// Le titre de l'Araignée à ce stade de sa croissance.
    pub fn stage_name(&self) -> &'static str {
        match self.generation {
            0 | 1 => "Araignée des caves",
            2 => "Tisseuse",
            3 => "Veuve",
            4 => "Mygale",
            5 => "Reine des toiles",
            6 => "Mère des couvées",
            7 => "Arachné ancienne",
            _ => "Fléau des royaumes",
        }
    }

    pub fn module_count(&self) -> u32 {
        PartKind::MODULES
            .iter()
            .map(|&k| self.traits[k].count)
            .sum()
    }
}

/// Ce qui s'est passé pendant un combat, du point de vue de l'évolution.
#[derive(Debug, Clone, Default)]
pub struct FightLog {
    pub duration: f32,
    pub damage_by_kind: PerKind<f32>,
    pub destroyed_by_kind: PerKind<u32>,
    /// Quelle nature de module a touché le joueur (tir ou contact).
    pub hits_by_kind: PerKind<u32>,
    pub damage_bow: f32,
    pub damage_crossbow: f32,
    /// Temps passé dans la moitié haute de l'écran, près du boss.
    pub time_close: f32,
    /// Temps passé dans la moitié basse.
    pub time_far: f32,
}

impl FightLog {
    pub fn player_hits(&self) -> u32 {
        PartKind::ALL.iter().map(|&k| self.hits_by_kind[k]).sum()
    }

    pub fn record_damage(&mut self, kind: PartKind, weapon: Option<Weapon>, amount: f32) {
        self.damage_by_kind[kind] += amount;
        match weapon {
            Some(Weapon::Bow) => self.damage_bow += amount,
            Some(Weapon::Crossbow) => self.damage_crossbow += amount,
            None => {}
        }
    }
}

/// Une mutation, affichée entre deux combats.
#[derive(Debug, Clone, PartialEq)]
pub enum Mutation {
    /// Les modules de cette nature ont été détruits : ils reviennent plus durs.
    Reinforced(PartKind),
    /// Un module de plus de cette nature.
    Multiplied(PartKind),
    FasterFire,
    FasterBullets,
    WiderFrame,
    ThickerBody,
}

impl fmt::Display for Mutation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Mutation::Reinforced(k) => f.write_str(k.hardened()),
            Mutation::Multiplied(k) => write!(f, "il lui pousse {}", k.one()),
            Mutation::FasterFire => f.write_str("elle crache plus souvent"),
            Mutation::FasterBullets => f.write_str("ses crachats filent plus vite"),
            Mutation::WiderFrame => f.write_str("ses membres s'écartent"),
            Mutation::ThickerBody => f.write_str("le corps s'épaissit"),
        }
    }
}

/// En dessous, le combat est jugé trop rapide : le boss s'endurcit.
const FAST_KILL: f32 = 20.0;
/// Écart à partir duquel une préférence du joueur compte.
const PREFERENCE_RATIO: f32 = 1.5;

/// Produit le génome suivant et la liste des mutations qui l'expliquent.
pub fn evolve(genome: &Genome, log: &FightLog) -> (Genome, Vec<Mutation>) {
    let mut next = genome.clone();
    let mut mutations = Vec::new();
    next.generation += 1;

    // Croissance de fond, silencieuse : chaque génération est un peu plus dure.
    next.traits[PartKind::Body].toughness *= 1.10;
    for kind in PartKind::MODULES {
        next.traits[kind].toughness *= 1.05;
    }

    // Ce qui a été détruit revient plus solide.
    for kind in PartKind::MODULES {
        if log.destroyed_by_kind[kind] > 0 {
            next.traits[kind].toughness *= 1.3;
            mutations.push(Mutation::Reinforced(kind));
        }
    }

    // Ce qui a touché le joueur est multiplié ; s'il n'a rien pris, le boss
    // tire plus vite et ajoute l'arme qu'il possède le moins.
    let best_hitter = PartKind::ALL
        .into_iter()
        .filter(|&k| k != PartKind::Body && log.hits_by_kind[k] > 0)
        .max_by_key(|&k| log.hits_by_kind[k]);
    match best_hitter {
        Some(kind) => grow(&mut next, &mut mutations, kind),
        None => {
            next.fire_rate *= 1.12;
            mutations.push(Mutation::FasterFire);
            let rarest = [PartKind::Fang, PartKind::EggSac, PartKind::Spinneret]
                .into_iter()
                .min_by_key(|&k| next.traits[k].count)
                .expect("liste non vide");
            grow(&mut next, &mut mutations, rarest);
        }
    }

    // Victoire éclair : le cœur s'épaissit et se cache derrière un blindage.
    if log.duration < FAST_KILL {
        next.traits[PartKind::Body].toughness *= 1.4;
        mutations.push(Mutation::ThickerBody);
        grow(&mut next, &mut mutations, PartKind::Carapace);
    }

    // Riposte à l'arme préférée : l'éventail est moins efficace sur des
    // modules espacés, l'aiguille est arrêtée par les blindages.
    if log.damage_bow > log.damage_crossbow * PREFERENCE_RATIO {
        next.spacing *= 1.12;
        mutations.push(Mutation::WiderFrame);
    } else if log.damage_crossbow > log.damage_bow * PREFERENCE_RATIO {
        grow(&mut next, &mut mutations, PartKind::Carapace);
    }

    // Riposte à la position : les salves punissent le joueur qui colle le
    // boss, les lances celui qui reste au fond.
    if log.time_close > log.time_far * PREFERENCE_RATIO {
        grow(&mut next, &mut mutations, PartKind::EggSac);
    } else if log.time_far > log.time_close * PREFERENCE_RATIO {
        grow(&mut next, &mut mutations, PartKind::Spinneret);
    }

    if next.generation.is_multiple_of(3) {
        next.bullet_speed *= 1.06;
        mutations.push(Mutation::FasterBullets);
    }

    (next, mutations)
}

/// Ajoute un module, ou le renforce si le boss est déjà au maximum.
fn grow(genome: &mut Genome, mutations: &mut Vec<Mutation>, kind: PartKind) {
    let step = kind.growth_step();
    if genome.module_count() + step <= MAX_MODULES {
        genome.traits[kind].count += step;
        mutations.push(Mutation::Multiplied(kind));
    } else {
        genome.traits[kind].toughness *= 1.2;
        mutations.push(Mutation::Reinforced(kind));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slow_balanced_log() -> FightLog {
        FightLog {
            duration: 40.0,
            damage_bow: 100.0,
            damage_crossbow: 100.0,
            time_close: 10.0,
            time_far: 10.0,
            ..FightLog::default()
        }
    }

    #[test]
    fn every_generation_has_a_title() {
        let mut g = Genome::first();
        let mut seen = Vec::new();
        for generation in 1..=12 {
            g.generation = generation;
            assert!(!g.stage_name().is_empty());
            seen.push(g.stage_name());
        }
        seen.dedup();
        assert_eq!(seen.len(), 8, "un titre par stade jusqu'au dernier");
    }

    #[test]
    fn generation_always_advances() {
        let (next, _) = evolve(&Genome::first(), &slow_balanced_log());
        assert_eq!(next.generation, 2);
    }

    #[test]
    fn destroyed_modules_come_back_tougher() {
        let mut log = slow_balanced_log();
        log.destroyed_by_kind[PartKind::Fang] = 2;
        let g = Genome::first();
        let (next, mutations) = evolve(&g, &log);
        assert!(mutations.contains(&Mutation::Reinforced(PartKind::Fang)));
        assert!(next.traits[PartKind::Fang].toughness > g.traits[PartKind::Fang].toughness * 1.3);
        assert!(!mutations.contains(&Mutation::Reinforced(PartKind::Carapace)));
    }

    #[test]
    fn the_module_that_hit_most_is_multiplied() {
        let mut log = slow_balanced_log();
        log.hits_by_kind[PartKind::Fang] = 1;
        log.hits_by_kind[PartKind::EggSac] = 3;
        let mut g = Genome::first();
        g.traits[PartKind::EggSac].count = 1;
        let (next, mutations) = evolve(&g, &log);
        assert!(mutations.contains(&Mutation::Multiplied(PartKind::EggSac)));
        assert_eq!(next.traits[PartKind::EggSac].count, 2);
        assert_eq!(next.fire_rate, g.fire_rate);
    }

    #[test]
    fn a_flawless_fight_speeds_up_fire_and_adds_the_rarest_weapon() {
        let (next, mutations) = evolve(&Genome::first(), &slow_balanced_log());
        assert!(mutations.contains(&Mutation::FasterFire));
        assert!(next.fire_rate > 1.0);
        // Premier boss : ni salve ni lance ; la salve vient en premier.
        assert!(mutations.contains(&Mutation::Multiplied(PartKind::EggSac)));
    }

    #[test]
    fn a_fast_kill_thickens_the_core_and_adds_armor() {
        let mut log = slow_balanced_log();
        log.duration = 8.0;
        let (next, mutations) = evolve(&Genome::first(), &log);
        assert!(mutations.contains(&Mutation::ThickerBody));
        assert_eq!(next.traits[PartKind::Carapace].count, 3);
    }

    #[test]
    fn weapon_preference_triggers_a_counter() {
        let mut fan = slow_balanced_log();
        fan.damage_bow = 300.0;
        let (next, m) = evolve(&Genome::first(), &fan);
        assert!(m.contains(&Mutation::WiderFrame));
        assert!(next.spacing > 1.0);

        let mut needle = slow_balanced_log();
        needle.damage_crossbow = 300.0;
        let (next, m) = evolve(&Genome::first(), &needle);
        assert!(!m.contains(&Mutation::WiderFrame));
        assert_eq!(next.traits[PartKind::Carapace].count, 3);
    }

    #[test]
    fn position_preference_triggers_a_counter() {
        let mut close = slow_balanced_log();
        close.hits_by_kind[PartKind::Fang] = 1; // évite l'ajout « arme rare »
        close.time_close = 30.0;
        let (next, _) = evolve(&Genome::first(), &close);
        assert_eq!(next.traits[PartKind::EggSac].count, 1);
        assert_eq!(next.traits[PartKind::Spinneret].count, 0);

        let mut far = close.clone();
        far.time_close = 2.0;
        far.time_far = 30.0;
        let (next, _) = evolve(&Genome::first(), &far);
        assert_eq!(next.traits[PartKind::Spinneret].count, 1);
    }

    #[test]
    fn legs_grow_by_pairs() {
        let mut log = slow_balanced_log();
        log.hits_by_kind[PartKind::Leg] = 2;
        let g = Genome::first();
        let (next, mutations) = evolve(&g, &log);
        assert!(mutations.contains(&Mutation::Multiplied(PartKind::Leg)));
        assert_eq!(
            next.traits[PartKind::Leg].count,
            g.traits[PartKind::Leg].count + 2
        );
        assert_eq!(next.traits[PartKind::Leg].count % 2, 0);
    }

    #[test]
    fn module_count_is_capped() {
        let mut g = Genome::first();
        g.traits[PartKind::Carapace].count += MAX_MODULES - 2 - g.module_count();
        let mut log = slow_balanced_log();
        log.duration = 5.0;
        log.damage_crossbow = 500.0;
        log.time_close = 50.0;
        for _ in 0..10 {
            g = evolve(&g, &log).0;
            assert!(g.module_count() <= MAX_MODULES);
        }
    }
}
