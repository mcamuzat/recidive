//! La musique, synthétisée de bout en bout : aucun fichier, aucune
//! bibliothèque audio. `Synth` produit des échantillons stéréo ; c'est au
//! programme de les envoyer à la carte son.

pub mod music;
pub mod voice;

use crate::sim::rng::Rng;
use music::{Cue, Music};
use voice::{Tone, Voice};

/// Au-delà, les voix les plus anciennes sont coupées.
const MAX_VOICES: usize = 64;
const GAIN: f32 = 0.6;

pub struct Synth {
    sample_rate: f32,
    music: Music,
    voices: Vec<Voice>,
    /// Volume, qui glisse vers sa cible.
    volume: f32,
    target: f32,
    /// Enveloppe du compresseur qui évite la saturation.
    level: f32,
    rng: Rng,
    pending: Vec<Tone>,
}

impl Synth {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate,
            music: Music::default(),
            voices: Vec::new(),
            volume: 1.0,
            target: 1.0,
            level: 0.0,
            rng: Rng::new(0x5eed),
            pending: Vec::new(),
        }
    }

    pub fn cue(&mut self, cue: Cue) {
        if self.music.set(cue) {
            // Le bourdon du morceau précédent ne doit pas traîner sous le nouveau.
            for voice in &mut self.voices {
                voice.release();
            }
        }
    }

    /// Musique pleine (1), atténuée (pause) ou coupée (0).
    pub fn set_volume(&mut self, volume: f32) {
        self.target = volume.clamp(0.0, 1.0);
    }

    /// Remplit `out` d'échantillons stéréo entrelacés, dans [−1, 1].
    pub fn render(&mut self, out: &mut [f32]) {
        let dt = 1.0 / self.sample_rate;
        for frame in out.as_chunks_mut::<2>().0 {
            self.music.tick(dt, &mut self.pending);
            for tone in self.pending.drain(..) {
                if self.voices.len() >= MAX_VOICES {
                    self.voices.remove(0);
                }
                let seed = self.rng.next_u64();
                self.voices.push(Voice::new(tone, seed));
            }
            self.volume += (self.target - self.volume) * 0.0005;

            let (mut left, mut right) = (0.0, 0.0);
            for v in &mut self.voices {
                let (l, r) = v.next(dt, self.sample_rate);
                left += l;
                right += r;
            }
            left *= GAIN * self.volume;
            right *= GAIN * self.volume;

            // Compresseur lent, puis écrêtage doux.
            let peak = left.abs().max(right.abs());
            let speed = if peak > self.level { 0.01 } else { 0.0001 };
            self.level += (peak - self.level) * speed;
            let gain = if self.level > 0.8 {
                0.8 / self.level
            } else {
                1.0
            };
            frame[0] = (left * gain).tanh();
            frame[1] = (right * gain).tanh();
        }
        self.voices.retain(|v| !v.finished());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 24_000.0;

    fn samples(synth: &mut Synth, seconds: f32) -> Vec<f32> {
        let mut buf = vec![0.0; (RATE * seconds) as usize * 2];
        for block in buf.chunks_mut(512) {
            synth.render(block);
        }
        assert!(buf.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        buf
    }

    fn energy(buf: &[f32]) -> f32 {
        buf.iter().map(|s| s * s).sum::<f32>() / buf.len() as f32
    }

    #[test]
    fn every_cue_is_heard_and_none_is_too_loud() {
        for cue in [
            Cue::Title,
            Cue::Moult,
            Cue::Over,
            Cue::Fight(1),
            Cue::Fight(4),
            Cue::Fight(12),
        ] {
            let mut synth = Synth::new(RATE);
            assert_eq!(energy(&samples(&mut synth, 0.1)), 0.0, "silence au départ");
            synth.cue(cue);
            let e = energy(&samples(&mut synth, 4.0));
            assert!((2e-4..0.12).contains(&e), "{cue:?} : énergie {e}");
        }
    }

    #[test]
    fn the_music_can_be_muted() {
        let mut synth = Synth::new(RATE);
        synth.cue(Cue::Fight(2));
        synth.set_volume(0.0);
        samples(&mut synth, 1.0);
        assert!(energy(&samples(&mut synth, 0.5)) < 1e-9);
    }

    /// À écouter : `RECIDIVE_RAW=dossier cargo test --release write_music --
    /// --ignored`, puis `pw-cat -p --raw --format s16 --rate 24000 --channels 2`.
    #[test]
    #[ignore = "écrit des fichiers son"]
    fn write_music() {
        let dir = std::env::var("RECIDIVE_RAW").expect("RECIDIVE_RAW : dossier de sortie");
        for (name, cue) in [
            ("titre", Cue::Title),
            ("mue", Cue::Moult),
            ("fin", Cue::Over),
            ("combat1", Cue::Fight(1)),
            ("combat2", Cue::Fight(2)),
            ("combat5", Cue::Fight(5)),
            ("combat9", Cue::Fight(9)),
        ] {
            let mut synth = Synth::new(RATE);
            synth.cue(cue);
            let bytes: Vec<u8> = samples(&mut synth, 30.0)
                .iter()
                .flat_map(|s| ((s * 32_000.0) as i16).to_le_bytes())
                .collect();
            std::fs::write(format!("{dir}/{name}.raw"), bytes).expect("écriture");
        }
    }
}
