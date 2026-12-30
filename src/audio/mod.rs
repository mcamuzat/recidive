//! La musique et les bruitages, synthétisés de bout en bout : aucun fichier, aucune
//! bibliothèque audio. `Synth` produit des échantillons stéréo ; c'est au
//! programme de les envoyer à la carte son.

pub mod music;
pub mod sfx;
pub mod voice;

use crate::sim::Sound;
use crate::sim::rng::Rng;
use music::{Cue, Music};
use voice::{Tone, Voice};

/// Au-delà, les voix les plus anciennes sont coupées.
const MAX_VOICES: usize = 64;
const MUSIC_GAIN: f32 = 0.55;
const SFX_GAIN: f32 = 0.8;

pub struct Synth {
    sample_rate: f32,
    music: Music,
    voices: Vec<Voice>,
    sfx_voices: Vec<Voice>,
    /// Quand chaque son pourra être rejoué, en échantillons.
    ready_at: [u64; Sound::ALL.len()],
    /// Échantillons rendus depuis le début. Un entier : une horloge en `f32`
    /// cesserait d'avancer au bout de quelques minutes.
    clock: u64,
    /// Volume de la musique, qui glisse vers sa cible.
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
            sfx_voices: Vec::new(),
            ready_at: [0; Sound::ALL.len()],
            clock: 0,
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

    pub fn play(&mut self, sound: Sound) {
        let ready_at = &mut self.ready_at[sound as usize];
        if self.clock < *ready_at {
            return;
        }
        *ready_at = self.clock + (sfx::cooldown(sound) * self.sample_rate) as u64;
        let mut tones = Vec::new();
        sfx::tones(sound, &mut self.rng, &mut tones);
        for tone in tones {
            let seed = self.rng.next_u64();
            push_voice(&mut self.sfx_voices, Voice::new(tone, seed));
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
            self.clock += 1;
            self.music.tick(dt, &mut self.pending);
            for tone in self.pending.drain(..) {
                let seed = self.rng.next_u64();
                push_voice(&mut self.voices, Voice::new(tone, seed));
            }
            self.volume += (self.target - self.volume) * 0.0005;

            let (mut left, mut right) = (0.0, 0.0);
            for v in &mut self.voices {
                let (l, r) = v.next(dt, self.sample_rate);
                left += l;
                right += r;
            }
            left *= MUSIC_GAIN * self.volume;
            right *= MUSIC_GAIN * self.volume;
            for v in &mut self.sfx_voices {
                let (l, r) = v.next(dt, self.sample_rate);
                left += l * SFX_GAIN;
                right += r * SFX_GAIN;
            }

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
        self.sfx_voices.retain(|v| !v.finished());
    }
}

fn push_voice(voices: &mut Vec<Voice>, voice: Voice) {
    if voices.len() >= MAX_VOICES {
        voices.remove(0);
    }
    voices.push(voice);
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
    fn every_sound_is_heard_then_ends() {
        for (code, sound) in Sound::ALL.into_iter().enumerate() {
            assert_eq!(sound as usize, code);
            let mut synth = Synth::new(RATE);
            synth.play(sound);
            let peak = samples(&mut synth, 1.0)
                .into_iter()
                .fold(0.0, |peak: f32, s| peak.max(s.abs()));
            assert!((0.015..0.95).contains(&peak), "{sound:?} : crête {peak}");
            samples(&mut synth, 12.0);
            assert!(synth.sfx_voices.is_empty(), "{sound:?} ne finit pas");
        }
    }

    #[test]
    fn rapid_fire_is_rate_limited_but_never_stops() {
        let mut synth = Synth::new(RATE);
        synth.clock = RATE as u64 * 3_600;
        synth.play(Sound::Arrow);
        let once = synth.sfx_voices.len();
        synth.play(Sound::Arrow);
        assert_eq!(synth.sfx_voices.len(), once);
        samples(&mut synth, 0.5);
        synth.play(Sound::Arrow);
        assert_eq!(synth.sfx_voices.len(), once, "il rejoue après son délai");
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
