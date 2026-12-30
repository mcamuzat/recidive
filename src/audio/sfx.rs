//! Les bruitages : chaque `Sound` de la simulation devient quelques voix.

use super::voice::{Tone, Wave};
use crate::sim::Sound;
use crate::sim::rng::Rng;

/// Délai minimal entre deux occurrences d'un même son, en secondes : le tir
/// continu ou une pluie d'impacts ne doivent pas couvrir le reste.
pub fn cooldown(sound: Sound) -> f32 {
    match sound {
        Sound::Arrow | Sound::Bolt => 0.08,
        Sound::Flesh | Sound::Chitin => 0.07,
        Sound::Silk => 0.04,
        Sound::Blood => 0.1,
        Sound::Venom | Sound::Hatch | Sound::Severed => 0.05,
        Sound::Switch
        | Sound::SilkTaut
        | Sound::Lunge
        | Sound::Descent
        | Sound::Hurt
        | Sound::SpiderDown
        | Sound::Potion
        | Sound::Blast
        | Sound::Volley
        | Sound::Frost
        | Sound::Toll
        | Sound::CandleOut => 0.0,
    }
}

/// Un choc sourd, qui plonge dans le grave.
fn thud(from: f32, decay: f32, gain: f32) -> Tone {
    Tone::new(Wave::Sine, from, decay, gain).glide(from * 0.3, decay * 1.2)
}

/// Un souffle : du bruit dont le filtre glisse d'une coupure à l'autre.
fn breath(from: f32, to: f32, length: f32, gain: f32) -> Tone {
    Tone::new(Wave::Noise, 14_000.0, length * 0.6, gain)
        .filter(from, to, 0.3)
        .length(length)
}

/// Une cloche : des partiels qui ne tombent pas juste.
fn bell(freq: f32, decay: f32, gain: f32, out: &mut Vec<Tone>) {
    for (ratio, level) in [(1.0, 1.0), (2.76, 0.45), (5.4, 0.2)] {
        out.push(Tone::new(
            Wave::Sine,
            freq * ratio,
            decay / ratio.sqrt(),
            gain * level,
        ));
    }
}

pub fn tones(sound: Sound, rng: &mut Rng, out: &mut Vec<Tone>) {
    let pan = rng.range(-0.35, 0.35);
    // Une hauteur un peu différente à chaque fois : moins mécanique.
    let vary = rng.range(0.92, 1.08);
    match sound {
        // La corde qui claque, puis la volée qui siffle.
        Sound::Arrow => {
            out.push(
                Tone::new(Wave::Triangle, 330.0 * vary, 0.03, 0.10)
                    .glide(190.0, 0.05)
                    .length(0.12),
            );
            out.push(breath(5_000.0 * vary, 1_800.0, 0.09, 0.05));
        }
        // Un déclic de bois, plus sec.
        Sound::Bolt => {
            out.push(thud(420.0 * vary, 0.02, 0.12));
            out.push(breath(3_000.0 * vary, 900.0, 0.05, 0.08));
        }
        Sound::Switch => {
            for (freq, delay) in [(620.0, 0.0), (930.0, 0.06)] {
                out.push(Tone::new(Wave::Triangle, freq, 0.03, 0.14).delay(delay));
            }
        }
        Sound::Flesh => out.push(breath(1_600.0 * vary, 400.0, 0.07, 0.16).pan(pan)),
        // Le trait ricoche sur la carapace.
        Sound::Chitin => out.push(
            Tone::new(Wave::Square, 1_500.0 * vary, 0.018, 0.045)
                .filter(4_500.0, 1_800.0, 0.4)
                .pan(pan),
        ),
        // Un craquement humide.
        Sound::Severed => {
            for i in 0..3 {
                out.push(
                    breath(4_500.0 * vary, 500.0, 0.09, 0.28)
                        .delay(i as f32 * 0.035)
                        .pan(pan),
                );
            }
            out.push(thud(170.0 * vary, 0.12, 0.45));
        }
        Sound::Venom => out.push(
            Tone::new(Wave::Saw, 520.0 * vary, 0.06, 0.10)
                .glide(180.0, 0.12)
                .filter(1_800.0, 600.0, 0.6)
                .length(0.2)
                .pan(pan),
        ),
        // Des œufs qui éclatent en grappe.
        Sound::Hatch => {
            for i in 0..5 {
                out.push(
                    Tone::new(Wave::Sine, rng.range(500.0, 1_100.0), 0.025, 0.12)
                        .glide(1_500.0, 0.05)
                        .delay(i as f32 * 0.03)
                        .pan(rng.range(-0.5, 0.5)),
                );
            }
        }
        // Le fil se tend : il monte pendant les 0,9 s d'annonce.
        Sound::SilkTaut => out.push(
            Tone::new(Wave::Triangle, 420.0, 3.0, 0.13)
                .glide(1_250.0, 0.9)
                .attack(0.3)
                .length(0.9)
                .pan(pan),
        ),
        Sound::Silk => out.push(breath(7_000.0, 2_500.0, 0.06, 0.13).pan(pan)),
        Sound::Blood => out.push(
            Tone::new(Wave::Sine, 240.0 * vary, 0.04, 0.13)
                .glide(120.0, 0.07)
                .pan(pan),
        ),
        // Elle siffle avant de fondre sur l'archer.
        Sound::Lunge => {
            out.push(breath(2_500.0, 7_000.0, 0.6, 0.22).attack(0.12));
            out.push(
                Tone::new(Wave::Saw, 95.0, 0.3, 0.16)
                    .glide(150.0, 0.5)
                    .filter(900.0, 500.0, 0.5)
                    .length(0.7),
            );
        }
        // Le fil qui se dévide du plafond.
        Sound::Descent => {
            out.push(
                Tone::new(Wave::Triangle, 900.0, 3.0, 0.10)
                    .glide(210.0, 1.5)
                    .attack(0.1)
                    .length(1.5),
            );
            out.push(thud(120.0, 0.2, 0.6).delay(1.55));
        }
        Sound::Hurt => {
            out.push(thud(260.0, 0.18, 0.65));
            out.push(
                Tone::new(Wave::Saw, 480.0, 0.2, 0.2)
                    .glide(110.0, 0.35)
                    .filter(2_500.0, 400.0, 0.5)
                    .length(0.5),
            );
        }
        // Un râle, la chute, puis les cloches de la victoire.
        Sound::SpiderDown => {
            out.push(
                Tone::new(Wave::Saw, 330.0, 0.6, 0.28)
                    .glide(45.0, 1.1)
                    .filter(3_000.0, 250.0, 0.6)
                    .length(1.4),
            );
            out.push(breath(5_000.0, 200.0, 1.0, 0.35));
            out.push(thud(150.0, 0.4, 0.8).delay(0.25));
            for (i, freq) in [440.0, 554.4, 659.3].into_iter().enumerate() {
                let first = out.len();
                bell(freq, 0.7, 0.13, out);
                for tone in &mut out[first..] {
                    tone.delay = 0.7 + i as f32 * 0.14;
                }
            }
        }
        // Trois gorgées qui montent, puis un tintement de verre.
        Sound::Potion => {
            for (i, freq) in [392.0, 523.3, 659.3].into_iter().enumerate() {
                out.push(
                    Tone::new(Wave::Sine, freq * 0.8, 0.06, 0.2)
                        .glide(freq, 0.05)
                        .delay(i as f32 * 0.08),
                );
            }
            out.push(Tone::new(Wave::Sine, 1_568.0, 0.25, 0.1).delay(0.24));
        }
        // Des dizaines de cordes qui claquent, puis la pluie qui siffle.
        Sound::Volley => {
            for i in 0..12 {
                let delay = i as f32 * 0.09;
                let side = rng.range(-0.6, 0.6);
                out.push(
                    Tone::new(Wave::Triangle, rng.range(260.0, 400.0), 0.03, 0.12)
                        .glide(170.0, 0.05)
                        .length(0.12)
                        .delay(delay)
                        .pan(side),
                );
                out.push(breath(6_000.0, 1_500.0, 0.16, 0.08).delay(delay).pan(side));
            }
        }
        // La glace qui prend : des tintements qui descendent, un craquement.
        Sound::Frost => {
            for (i, freq) in [2_637.0, 2_093.0, 1_760.0, 1_318.5].into_iter().enumerate() {
                out.push(
                    Tone::new(Wave::Sine, freq, 0.3, 0.11)
                        .delay(i as f32 * 0.07)
                        .pan(i as f32 * 0.3 - 0.45),
                );
            }
            out.push(breath(9_000.0, 2_500.0, 0.6, 0.16).attack(0.05));
            out.push(thud(210.0, 0.12, 0.35).delay(0.3));
        }
        // La déflagration, puis le grondement sous la voûte.
        Sound::Blast => {
            out.push(breath(9_000.0, 300.0, 0.5, 0.45));
            out.push(thud(180.0, 0.35, 0.8));
            out.push(breath(700.0, 120.0, 1.3, 0.4).delay(0.08));
        }
        Sound::Toll => bell(392.0, 0.3, 0.16, out),
        // Un dernier souffle, et le glas.
        Sound::CandleOut => {
            out.push(breath(3_000.0, 250.0, 0.9, 0.35).attack(0.15));
            bell(98.0, 1.6, 0.4, out);
        }
    }
}
