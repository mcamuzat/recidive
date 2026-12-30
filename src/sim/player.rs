//! L'archer du joueur et ses deux armes.

use glam::Vec2;

use super::{Bullet, HALF_H, HALF_W, Source};

/// Les deux armes, échangées en cours de partie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weapon {
    /// Volée de cinq flèches : couvre large, et la plus forte des deux armes
    /// quand toute la volée touche (de près, ou au pas lent).
    Bow,
    /// Deux carreaux serrés, rapides et lourds : concentre les dégâts.
    Crossbow,
}

impl Weapon {
    pub fn other(self) -> Self {
        match self {
            Weapon::Bow => Weapon::Crossbow,
            Weapon::Crossbow => Weapon::Bow,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Weapon::Bow => "ARC",
            Weapon::Crossbow => "ARBALÈTE",
        }
    }
}

pub const HITBOX: f32 = 3.0;
const SPEED: f32 = 330.0;
const FOCUS_SPEED: f32 = 140.0;
const MARGIN: f32 = 14.0;
/// Durée d'invulnérabilité après un coup.
pub const INVULNERABLE: f32 = 2.0;

#[derive(Debug, Clone)]
pub struct Player {
    pub pos: Vec2,
    pub weapon: Weapon,
    pub cooldown: f32,
    pub invulnerable: f32,
    /// Direction visée (vers le curseur).
    pub facing: Vec2,
}

impl Player {
    pub fn new() -> Self {
        Self {
            pos: Vec2::new(0.0, -HALF_H * 0.4),
            weapon: Weapon::Bow,
            cooldown: 0.0,
            invulnerable: 0.0,
            facing: Vec2::Y,
        }
    }

    /// Tourne l'archer vers le point visé ; s'il est dessus, garde l'ancienne visée.
    pub fn aim_at(&mut self, point: Vec2) {
        self.facing = (point - self.pos).normalize_or(self.facing);
    }

    pub fn update(&mut self, dt: f32, axis: Vec2, focus: bool) {
        let speed = if focus { FOCUS_SPEED } else { SPEED };
        let dir = axis.clamp_length_max(1.0);
        self.pos += dir * speed * dt;
        self.pos = self.pos.clamp(
            Vec2::new(-HALF_W + MARGIN, -HALF_H + MARGIN),
            Vec2::new(HALF_W - MARGIN, HALF_H - MARGIN),
        );
        self.cooldown = (self.cooldown - dt).max(0.0);
        self.invulnerable = (self.invulnerable - dt).max(0.0);
    }

    /// Tire dans la direction visée si l'arme est prête ; le mode lent
    /// resserre la volée.
    pub fn fire(&mut self, focus: bool, out: &mut Vec<Bullet>) {
        if self.cooldown > 0.0 {
            return;
        }
        let source = Source::Player(self.weapon);
        match self.weapon {
            Weapon::Bow => {
                self.cooldown = 0.09;
                let step = if focus { 3.0_f32 } else { 8.0 };
                for i in -2..=2 {
                    let spread = Vec2::from_angle((step * i as f32).to_radians());
                    out.push(Bullet {
                        pos: self.pos + self.facing * 10.0,
                        vel: spread.rotate(self.facing) * 620.0,
                        radius: 4.0,
                        damage: 1.7,
                        source,
                    });
                }
            }
            Weapon::Crossbow => {
                self.cooldown = 0.05;
                for side in [-5.0, 5.0] {
                    out.push(Bullet {
                        pos: self.pos + self.facing * 12.0 + self.facing.perp() * side,
                        vel: self.facing * 900.0,
                        radius: 3.0,
                        damage: 1.6,
                        source,
                    });
                }
            }
        }
    }
}

impl Default for Player {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_inside_the_playfield() {
        let mut p = Player::new();
        for _ in 0..600 {
            p.update(1.0 / 60.0, Vec2::new(-1.0, -1.0), false);
        }
        assert!(p.pos.x >= -HALF_W && p.pos.y >= -HALF_H);
    }

    #[test]
    fn focus_moves_slower() {
        let (mut a, mut b) = (Player::new(), Player::new());
        a.update(0.1, Vec2::X, false);
        b.update(0.1, Vec2::X, true);
        assert!(a.pos.x > b.pos.x);
    }

    #[test]
    fn diagonal_is_not_faster() {
        let (mut a, mut b) = (Player::new(), Player::new());
        a.update(0.1, Vec2::X, false);
        b.update(0.1, Vec2::new(1.0, 1.0), false);
        let start = Player::new().pos;
        assert!((b.pos - start).length() <= (a.pos - start).length() + 1e-3);
    }

    #[test]
    fn shots_follow_the_aim() {
        let mut p = Player::new();
        p.aim_at(p.pos + Vec2::new(-50.0, 0.0));
        let mut out = Vec::new();
        p.weapon = Weapon::Crossbow;
        p.fire(false, &mut out);
        assert!(out.iter().all(|b| b.vel.x < 0.0 && b.vel.y.abs() < 1e-3));
        // Viser l'archer lui-même ne change pas sa visée.
        p.aim_at(p.pos);
        assert!(p.facing.x < -0.99);
    }

    #[test]
    fn weapons_respect_their_cooldown() {
        let mut p = Player::new();
        let mut out = Vec::new();
        p.fire(false, &mut out);
        p.fire(false, &mut out);
        assert_eq!(out.len(), 5);
        p.weapon = Weapon::Crossbow;
        p.cooldown = 0.0;
        p.fire(false, &mut out);
        assert_eq!(out.len(), 7);
    }

    #[test]
    fn a_full_volley_beats_the_crossbow_but_a_partial_one_does_not() {
        let per_second = |weapon, hits: usize| {
            let mut p = Player::new();
            p.weapon = weapon;
            let mut shots = Vec::new();
            p.fire(false, &mut shots);
            shots.iter().take(hits).map(|b| b.damage).sum::<f32>() / p.cooldown
        };
        let crossbow = per_second(Weapon::Crossbow, 2);
        assert!(per_second(Weapon::Bow, 5) > crossbow);
        assert!(per_second(Weapon::Bow, 3) < crossbow);
    }
}
