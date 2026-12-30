//! Sortie audio de la version web. Le synthé tourne dans le fil audio du
//! navigateur (`web/synth.js`, qui charge `web/synth`) : ici, on ne fait
//! que lui passer les ordres, réduits à des nombres, par `recidiveAudio.send`
//! (défini dans `web/index.html`).

use bevy::prelude::Resource;
use recidive::audio::music::Cue;
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = recidiveAudio, js_name = send)]
    fn send_to_page(op: u32, a: f64, b: f64);
}

/// Les codes d'ordre, les mêmes que dans `web/synth.js`.
const CUE: u32 = 0;
const VOLUME: u32 = 1;

pub enum Order {
    Cue(Cue),
    Volume(f32),
}

#[derive(Resource)]
pub struct Audio;

impl Audio {
    pub fn send(&self, order: Order) {
        match order {
            Order::Cue(cue) => {
                let [kind, generation] = cue.code().map(f64::from);
                send_to_page(CUE, kind, generation);
            }
            Order::Volume(v) => send_to_page(VOLUME, f64::from(v), 0.0),
        }
    }
}

/// Le son démarre de lui-même au premier geste du joueur (règle des
/// navigateurs) : jusque-là, la page garde le morceau et le volume demandés.
pub fn start() -> Option<Audio> {
    Some(Audio)
}
