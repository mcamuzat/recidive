//! Ce qui se ramasse au sol pendant un combat : potions et bombes.

use glam::Vec2;

use super::rng::Rng;
use super::{HALF_H, HALF_W};

/// Durée de vie au sol, et fin de vie pendant laquelle l'objet clignote.
pub const LIFETIME: f32 = 14.0;
pub const FADING: f32 = 4.0;
/// Distance à laquelle l'archer ramasse un objet.
const REACH: f32 = 26.0;
/// Attente avant le premier objet d'une partie.
const FIRST_DROP: f32 = 8.0;
/// Distance au mur : un objet reste toujours accessible.
const WALL_MARGIN: f32 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickupKind {
    /// Rend du temps à la bougie.
    Potion,
    /// Se déclenche dès que l'archer la ramasse.
    Bomb(Bomb),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bomb {
    /// Explose autour de l'archer et dégage le chemin.
    Blast,
    /// Une pluie de flèches s'abat sur l'Araignée.
    Volley,
    /// Le givre paralyse l'Araignée.
    Frost,
}

impl Bomb {
    pub const ALL: [Bomb; 3] = [Bomb::Blast, Bomb::Volley, Bomb::Frost];
}

#[derive(Debug, Clone)]
pub struct Pickup {
    pub kind: PickupKind,
    pub pos: Vec2,
    pub left: f32,
}

/// Les objets au sol, et le rythme auquel ils apparaissent.
#[derive(Debug, Clone)]
pub struct Pickups {
    pub items: Vec<Pickup>,
    next_drop: f32,
    dropped: u32,
}

impl Default for Pickups {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            next_drop: FIRST_DROP,
            dropped: 0,
        }
    }
}

impl Pickups {
    /// Les objets se font plus rares au fil des mues, jusqu'à un plancher.
    fn interval(generation: u32) -> f32 {
        7.0 + generation.min(8) as f32
    }

    /// Fait apparaître un objet près de l'archer quand son heure est venue.
    pub fn drop_on_schedule(&mut self, dt: f32, generation: u32, archer: Vec2, rng: &mut Rng) {
        self.next_drop -= dt;
        if self.next_drop > 0.0 {
            return;
        }
        self.next_drop = Self::interval(generation);
        self.dropped += 1;
        // Une potion, puis une bombe au hasard, et ainsi de suite.
        let kind = if self.dropped.is_multiple_of(2) {
            let pick = (rng.unit() * Bomb::ALL.len() as f32) as usize;
            PickupKind::Bomb(Bomb::ALL[pick])
        } else {
            PickupKind::Potion
        };
        let away = Vec2::from_angle(rng.range(0.0, std::f32::consts::TAU));
        let limit = Vec2::new(HALF_W, HALF_H) - WALL_MARGIN;
        self.items.push(Pickup {
            kind,
            pos: (archer + away * rng.range(180.0, 320.0)).clamp(-limit, limit),
            left: LIFETIME,
        });
    }

    /// Fait vieillir les objets et rend ceux que l'archer vient de ramasser.
    /// Sans Araignée au sol (`armed` faux), les bombes attendent : elles
    /// partiraient pour rien.
    pub fn collect(&mut self, dt: f32, archer: Vec2, armed: bool) -> Vec<PickupKind> {
        let mut found = Vec::new();
        self.items.retain_mut(|item| {
            if !armed && matches!(item.kind, PickupKind::Bomb(_)) {
                return true;
            }
            item.left -= dt;
            let taken = item.pos.distance(archer) < REACH;
            if taken {
                found.push(item.kind);
            }
            !taken && item.left > 0.0
        });
        found
    }
}
