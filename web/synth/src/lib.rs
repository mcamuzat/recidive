//! Le synthé de Récidive dans le fil audio du navigateur. `web/synth.js`
//! instancie ce module et appelle ces fonctions : des nombres en entrée, un
//! pointeur vers les échantillons en sortie, rien d'autre.

use std::cell::RefCell;

use recidive::audio::Synth;
use recidive::audio::music::Cue;
use recidive::sim::Sound;

struct State {
    synth: Synth,
    /// Échantillons stéréo entrelacés du dernier bloc rendu.
    out: Vec<f32>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with(f: impl FnOnce(&mut State)) {
    STATE.with_borrow_mut(|state| {
        if let Some(state) = state {
            f(state);
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn synth_new(sample_rate: f32) {
    STATE.set(Some(State {
        synth: Synth::new(sample_rate),
        out: Vec::new(),
    }));
}

#[unsafe(no_mangle)]
pub extern "C" fn synth_play(code: u32) {
    if let Some(&sound) = Sound::ALL.get(code as usize) {
        with(|s| s.synth.play(sound));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn synth_cue(kind: u32, generation: u32) {
    if let Some(cue) = Cue::from_code([kind, generation]) {
        with(|s| s.synth.cue(cue));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn synth_volume(volume: f32) {
    with(|s| s.synth.set_volume(volume));
}

/// Rend `frames` échantillons stéréo et rend l'adresse du premier, dans la
/// mémoire du module. L'adresse vaut jusqu'à l'appel suivant.
#[unsafe(no_mangle)]
pub extern "C" fn synth_render(frames: u32) -> *const f32 {
    let mut ptr = std::ptr::null();
    with(|s| {
        s.out.resize(frames as usize * 2, 0.0);
        s.synth.render(&mut s.out);
        ptr = s.out.as_ptr();
    });
    ptr
}
