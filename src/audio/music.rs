//! La musique : des danses médiévales à 6/8, composées à partir du numéro de
//! la mue. Chaque Araignée a donc la sienne, toujours la même d'une partie à
//! l'autre, et plus la mue est avancée, plus elle est rapide et sombre.
//!
//! Un air a deux phrases de quatre mesures, A et B, jouées deux fois chacune
//! comme dans une estampie : la première fois avec une fin « ouverte », en
//! suspens, la seconde avec une fin « close », sur la tonique. En dessous : un
//! bourdon (tonique et quinte), un luth et un tambour sur cadre.
//!
//! Le pas de séquenceur est la croche ; une mesure en compte six.

use super::voice::{Tone, Wave, midi};
use crate::sim::rng::Rng;

/// Ce que la musique doit jouer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    Silence,
    Title,
    /// Le combat contre l'Araignée de cette mue.
    Fight(u32),
    /// Entre deux combats.
    Moult,
    Over,
}

impl Cue {
    /// Un morceau en deux nombres : la version web les fait passer du jeu au
    /// fil audio du navigateur, qui ne partage pas sa mémoire.
    pub fn code(self) -> [u32; 2] {
        match self {
            Cue::Silence => [0, 0],
            Cue::Title => [1, 0],
            Cue::Fight(generation) => [2, generation],
            Cue::Moult => [3, 0],
            Cue::Over => [4, 0],
        }
    }

    pub fn from_code([kind, generation]: [u32; 2]) -> Option<Self> {
        Some(match kind {
            0 => Cue::Silence,
            1 => Cue::Title,
            2 => Cue::Fight(generation),
            3 => Cue::Moult,
            4 => Cue::Over,
            _ => return None,
        })
    }
}

const STEPS: usize = 6;
const PHRASE_BARS: usize = 4;
/// Quatre mesures sans mélodie, puis A A B B.
const INTRO_BARS: u64 = 4;
const CYCLE_BARS: u64 = INTRO_BARS + 4 * PHRASE_BARS as u64;

const DORIAN: [i32; 7] = [0, 2, 3, 5, 7, 9, 10];
const AEOLIAN: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];
const PHRYGIAN: [i32; 7] = [0, 1, 3, 5, 7, 8, 10];

/// Rythmes d'une mesure de mélodie (« x » : une note commence).
const RHYTHMS: [[bool; STEPS]; 5] = [
    [true, false, true, true, false, true], // longue-brève, longue-brève
    [true, true, true, true, false, true],
    [true, false, true, true, true, true],
    [true, true, true, true, true, true],
    [true, false, false, true, false, true],
];
/// Les notes que le luth égrène, en degrés au-dessus de l'accord.
const LUTE: [i32; STEPS] = [0, 4, 7, 9, 7, 4];

/// Une phrase : par croche, un degré de la gamme, ou rien.
type Phrase = [[Option<i32>; STEPS]; PHRASE_BARS];

#[derive(Debug, Clone)]
struct Song {
    cue: Cue,
    /// Noires pointées par minute.
    bpm: f32,
    root: i32,
    scale: [i32; 7],
    /// Accords des trois premières mesures de chaque phrase.
    chords: [[i32; 3]; 2],
    phrases: [Phrase; 2],
}

fn pick<T: Copy>(rng: &mut Rng, items: &[T]) -> T {
    items[((rng.unit() * items.len() as f32) as usize).min(items.len() - 1)]
}

/// La note de l'accord (fondamentale, tierce, quinte) la plus proche.
fn nearest_chord_tone(degree: i32, chord: i32) -> i32 {
    [0, -1, 1, -2, 2]
        .into_iter()
        .map(|shift| degree + shift)
        .find(|d| matches!((d - chord).rem_euclid(7), 0 | 2 | 4))
        .unwrap_or(degree)
}

/// Une phrase qui marche par degrés voisins entre `low` et `low + 7`, posée
/// sur une note de l'accord à chaque temps fort.
fn compose(rng: &mut Rng, chords: [i32; 3], low: i32) -> Phrase {
    let mut phrase = [[None; STEPS]; PHRASE_BARS];
    // Les mesures 1 et 3 se répondent : même rythme.
    let (first, second) = (pick(rng, &RHYTHMS), pick(rng, &RHYTHMS));
    let mut degree = low + pick(rng, &[2, 4]);
    for (bar, rhythm) in [first, second, first].into_iter().enumerate() {
        for (s, &onset) in rhythm.iter().enumerate() {
            if !onset {
                continue;
            }
            degree += pick(rng, &[-2, -1, -1, 1, 1, 2]);
            if s == 0 {
                degree = nearest_chord_tone(degree, chords[bar]);
            }
            // On rebondit sur les bords de la tessiture.
            if degree < low {
                degree = low + 1;
            } else if degree > low + 7 {
                degree = low + 6;
            }
            phrase[bar][s] = Some(degree);
        }
    }
    // La cadence ; sa dernière note dépend de la fin, ouverte ou close.
    phrase[3] = [Some(2), None, Some(1), Some(0), None, None];
    phrase
}

impl Song {
    fn new(cue: Cue) -> Option<Self> {
        let (seed, bpm, scale) = match cue {
            Cue::Silence => return None,
            Cue::Title => (11, 58.0, DORIAN),
            Cue::Moult => (5, 66.0, PHRYGIAN),
            Cue::Over => (23, 46.0, AEOLIAN),
            Cue::Fight(generation) => (
                0xda_75e + u64::from(generation),
                112.0 + 5.0 * generation.saturating_sub(1).min(8) as f32,
                match generation {
                    0..=2 => DORIAN,
                    3..=5 => AEOLIAN,
                    _ => PHRYGIAN,
                },
            ),
        };
        let mut rng = Rng::new(seed);
        let mut chords = || [0, pick(&mut rng, &[0, 3, 6]), pick(&mut rng, &[3, 5, 6])];
        let chords = [chords(), chords()];
        let phrases = [
            compose(&mut rng, chords[0], 0),
            compose(&mut rng, chords[1], 3),
        ];
        Some(Self {
            cue,
            bpm,
            root: 45 + (rng.unit() * 6.0) as i32,
            scale,
            chords,
            phrases,
        })
    }

    fn step_seconds(&self) -> f32 {
        60.0 / self.bpm / 3.0
    }

    /// La fréquence d'un degré de la gamme (au-delà de 7 : octave suivante).
    fn freq(&self, degree: i32, octave: i32) -> f32 {
        let scale = self.scale[degree.rem_euclid(7) as usize];
        midi(self.root + 12 * (degree.div_euclid(7) + octave) + scale)
    }

    /// Les notes d'un pas du séquenceur.
    fn play(&self, step: u64, out: &mut Vec<Tone>) {
        let bar = step / STEPS as u64;
        let s = (step % STEPS as u64) as usize;
        let cycle_bar = bar % CYCLE_BARS;
        // La phrase en cours : (A ou B, mesure dans la phrase, fin close ?).
        let place = cycle_bar.checked_sub(INTRO_BARS).map(|b| {
            let b = b as usize;
            let (nth, bar) = (b / PHRASE_BARS, b % PHRASE_BARS);
            (nth / 2, bar, nth % 2 == 1)
        });
        let chord = match place {
            // Fin ouverte sur le degré VII, fin close sur la tonique.
            Some((_, 3, closed)) => {
                if closed {
                    0
                } else {
                    6
                }
            }
            Some((phrase, bar, _)) => self.chords[phrase][bar],
            None => 0,
        };

        self.drone(bar, s, out);
        match self.cue {
            Cue::Silence => {}
            Cue::Moult => {
                // Un cœur qui bat, l'Araignée se transforme.
                if s == 0 || s == 1 {
                    out.push(drum(if s == 0 { 0.7 } else { 0.45 }));
                }
            }
            Cue::Title | Cue::Over => {
                self.lute(chord, s, out);
                self.lead(place, s, out);
            }
            Cue::Fight(generation) => {
                self.lute(chord, s, out);
                self.lead(place, s, out);
                percussion(generation, bar, s, out);
            }
        }
    }

    /// Bourdon de vielle : tonique et quinte tenues deux mesures.
    fn drone(&self, bar: u64, s: usize, out: &mut Vec<Tone>) {
        if s != 0 || !bar.is_multiple_of(2) {
            return;
        }
        let hold = self.step_seconds() * STEPS as f32 * 2.0;
        for (degree, gain, pan) in [(0, 0.10, -0.3), (4, 0.06, 0.3)] {
            out.push(
                Tone::new(Wave::Saw, self.freq(degree, -1), hold * 4.0, gain)
                    .filter(500.0, 420.0, 0.2)
                    .attack(0.12)
                    .length(hold + 0.1)
                    .pan(pan),
            );
        }
    }

    fn lute(&self, chord: i32, s: usize, out: &mut Vec<Tone>) {
        // Le VII se joue sous la tonique plutôt qu'une septième au-dessus.
        let base = if chord >= 5 { chord - 7 } else { chord };
        let gain = if s.is_multiple_of(3) { 0.17 } else { 0.10 };
        out.push(
            Tone::new(Wave::Saw, self.freq(base + LUTE[s], 0), 0.16, gain)
                .filter(2_600.0, 500.0, 0.1)
                .length(0.6)
                .pan(-0.35),
        );
    }

    /// La mélodie : flûte à bec, ou chalemie nasillarde pour la phrase B des
    /// combats.
    fn lead(&self, place: Option<(usize, usize, bool)>, s: usize, out: &mut Vec<Tone>) {
        let Some((phrase, bar, closed)) = place else {
            return;
        };
        let notes = &self.phrases[phrase][bar];
        let Some(mut degree) = notes[s] else {
            return;
        };
        if bar == PHRASE_BARS - 1 && s == 3 && !closed {
            degree = 1;
        }
        let steps = notes[s + 1..].iter().take_while(|n| n.is_none()).count() + 1;
        let length = self.step_seconds() * steps as f32 * 0.92;
        let freq = self.freq(degree, 1);
        let tone = if phrase == 1 && matches!(self.cue, Cue::Fight(_)) {
            Tone::new(Wave::Saw, freq, length, 0.12).filter(2_400.0, 1_800.0, 0.45)
        } else {
            Tone::new(Wave::Triangle, freq, length, 0.24).filter(5_000.0, 3_500.0, 0.0)
        };
        let tone = tone.attack(0.015).length(length).pan(0.2);
        out.push(tone);
        // Un écho discret : la pierre du donjon.
        out.push(
            Tone {
                gain: tone.gain * 0.25,
                ..tone
            }
            .pan(-0.6)
            .delay(self.step_seconds() * 2.0),
        );
    }
}

/// Tambour sur cadre, plus serré à mesure que l'Araignée mue.
fn percussion(generation: u32, bar: u64, s: usize, out: &mut Vec<Tone>) {
    match s {
        0 => out.push(drum(0.75)),
        3 => out.push(drum(0.5)),
        2 | 5 => out.push(tap(0.16)),
        _ if generation >= 3 => out.push(tap(0.08)),
        _ => {}
    }
    // Un roulement à la fin de chaque phrase.
    if bar % 4 == 3 && s == 4 {
        out.push(drum(0.45));
    }
    // Des grelots à partir de la 5e mue.
    if generation >= 5 {
        out.push(
            Tone::new(
                Wave::Noise,
                15_000.0,
                0.02,
                if s.is_multiple_of(3) { 0.10 } else { 0.05 },
            )
            .filter(10_000.0, 8_000.0, 0.0)
            .pan(0.4),
        );
    }
}

fn drum(gain: f32) -> Tone {
    Tone::new(Wave::Sine, 125.0, 0.13, gain)
        .glide(62.0, 0.07)
        .length(0.45)
}

fn tap(gain: f32) -> Tone {
    Tone::new(Wave::Noise, 7_000.0, 0.03, gain)
        .filter(3_200.0, 1_400.0, 0.2)
        .pan(0.15)
}

/// Le séquenceur.
#[derive(Debug, Clone)]
pub struct Music {
    cue: Cue,
    song: Option<Song>,
    step: u64,
    /// Temps restant avant le prochain pas.
    wait: f32,
}

impl Default for Music {
    fn default() -> Self {
        Self {
            cue: Cue::Silence,
            song: None,
            step: 0,
            wait: 0.0,
        }
    }
}

impl Music {
    /// Change de morceau, et dit s'il a changé ; redemander le même ne le
    /// recommence pas.
    pub fn set(&mut self, cue: Cue) -> bool {
        let changed = cue != self.cue;
        if changed {
            *self = Self {
                cue,
                song: Song::new(cue),
                ..Self::default()
            };
        }
        changed
    }

    /// Avance d'un échantillon ; ajoute les notes du pas qui tombe.
    pub fn tick(&mut self, dt: f32, out: &mut Vec<Tone>) {
        let Some(song) = &self.song else {
            return;
        };
        self.wait -= dt;
        if self.wait <= 0.0 {
            song.play(self.step, out);
            self.step += 1;
            self.wait += song.step_seconds();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(generation: u32) -> Song {
        Song::new(Cue::Fight(generation)).expect("un morceau")
    }

    #[test]
    fn each_spider_keeps_its_own_tune() {
        assert_eq!(song(1).phrases, song(1).phrases);
        for generation in 1..30 {
            assert_ne!(song(generation).phrases, song(generation + 1).phrases);
        }
    }

    #[test]
    fn the_dance_speeds_up_with_each_moult() {
        assert!((1..9).all(|g| song(g).bpm < song(g + 1).bpm));
        assert_eq!(song(9).bpm, song(50).bpm, "sans devenir injouable");
    }

    #[test]
    fn strong_beats_rest_on_the_chord_and_notes_stay_in_range() {
        for generation in 1..60 {
            let song = song(generation);
            for (p, low) in [(0, 0), (1, 3)] {
                for bar in 0..3 {
                    let first = song.phrases[p][bar][0].expect("une note au temps fort");
                    let above = (first - song.chords[p][bar]).rem_euclid(7);
                    let edge = first == low + 1 || first == low + 6;
                    assert!(edge || matches!(above, 0 | 2 | 4));
                    for d in song.phrases[p][bar].iter().flatten() {
                        assert!((low..=low + 7).contains(d));
                    }
                }
            }
        }
    }

    #[test]
    fn cues_round_trip() {
        for cue in [
            Cue::Silence,
            Cue::Title,
            Cue::Fight(1),
            Cue::Fight(4_000_000_000),
            Cue::Moult,
            Cue::Over,
        ] {
            assert_eq!(Cue::from_code(cue.code()), Some(cue));
        }
        assert_eq!(Cue::from_code([9, 0]), None);
    }
}
