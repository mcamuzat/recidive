//! Dessin vectoriel, vu de dessus : le sol d'une salle de donjon, l'archer,
//! et l'Araignée, dont la teinte, les marques et la taille des pattes
//! changent à chaque mue.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;

use recidive::sim::boss::{Boss, DESCENT, Part, SpinneretState};
use recidive::sim::genome::PartKind;
use recidive::sim::pickup::{Bomb, FADING, Pickup, PickupKind};
use recidive::sim::player::{INVULNERABLE, Weapon};
use recidive::sim::{
    BLAST_RADIUS, BLAST_TIME, Blast, Bullet, Game, HALF_H, HALF_W, MAX_CLOCK, Mode, Source, Tint,
};

pub const BACKGROUND: Color = Color::srgb(0.05, 0.045, 0.055);
const FLAGSTONE: Color = Color::srgb(0.2, 0.19, 0.22);
const WALL: Color = Color::srgb(0.38, 0.35, 0.4);
const COBWEB: Color = Color::srgb(0.75, 0.75, 0.8);
const WAX: Color = Color::srgb(0.92, 0.87, 0.72);
const FLAME: Color = Color::srgb(1.0, 0.68, 0.22);
const GOLD: Color = Color::srgb(0.92, 0.8, 0.42);
const STEEL: Color = Color::srgb(0.7, 0.76, 0.86);
const CLOTH: Color = Color::srgb(0.35, 0.55, 0.38);
const BONE: Color = Color::srgb(0.9, 0.86, 0.72);
const VENOM: Color = Color::srgb(0.55, 1.0, 0.3);
const SILK: Color = Color::srgb(0.95, 0.95, 1.0);
const BLOOD: Color = Color::srgb(0.85, 0.08, 0.12);
const POTION: Color = Color::srgb(1.0, 0.35, 0.65);
const ICE: Color = Color::srgb(0.45, 0.85, 1.0);
const IRON: Color = Color::srgb(0.3, 0.32, 0.38);
const GLASS: Color = Color::srgb(0.75, 0.9, 1.0);
pub const WARNING: Color = Color::srgb(1.0, 0.3, 0.3);

/// Teinte de la chitine selon la mue : brun des caves, ocre, gris, rouille,
/// sang, pourpre, puis l'indigo des très vieilles araignées.
fn hide(generation: u32) -> [f32; 3] {
    const STAGES: [[f32; 3]; 8] = [
        [0.62, 0.55, 0.45],
        [0.7, 0.6, 0.4],
        [0.55, 0.52, 0.6],
        [0.78, 0.5, 0.32],
        [0.85, 0.32, 0.28],
        [0.75, 0.25, 0.48],
        [0.58, 0.32, 0.75],
        [0.45, 0.45, 0.85],
    ];
    STAGES[(generation.max(1) as usize - 1).min(STAGES.len() - 1)]
}

fn rgb(c: [f32; 3]) -> Color {
    Color::srgb(c[0], c[1], c[2])
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// Couleur d'un membre : la chitine de l'Araignée, nuancée selon sa nature.
fn part_color(kind: PartKind, generation: u32) -> Color {
    let skin = hide(generation);
    rgb(match kind {
        PartKind::Body | PartKind::Leg => skin,
        PartKind::Carapace => mix(skin, [0.25, 0.22, 0.25], 0.4),
        PartKind::Fang => mix(skin, [0.55, 1.0, 0.3], 0.35),
        PartKind::EggSac => mix(skin, [0.95, 0.95, 1.0], 0.6),
        PartKind::Spinneret => mix(skin, [0.95, 0.95, 1.0], 0.35),
    })
}

/// La portion de la salle affichée à l'écran.
pub struct Viewport {
    pub center: Vec2,
    pub half: Vec2,
}

pub fn draw_scene(gizmos: &mut Gizmos, game: &Game, t: f32, view: &Viewport) {
    draw_floor(gizmos, t);

    for item in &game.pickups.items {
        draw_pickup(gizmos, item, t);
        draw_offscreen_marker(gizmos, item.pos, pickup_color(item.kind), view);
    }
    if let Some(blast) = &game.blast {
        draw_blast(gizmos, blast);
    }

    let generation = game.generation();
    if let Some(boss) = &game.boss {
        if boss.descent > 0.0 {
            draw_descent(gizmos, boss, view, t);
        }
        draw_spider(gizmos, boss, game.player.pos);
        if boss.frozen > 0.0 {
            draw_frost(gizmos, boss, t);
        }
        draw_offscreen_marker(
            gizmos,
            boss.pos,
            part_color(PartKind::Body, generation),
            view,
        );
    }
    for b in &game.bullets {
        draw_projectile(gizmos, b, generation);
    }
    for s in &game.sparks {
        let color = match s.tint {
            Tint::Player => GOLD,
            Tint::Frost => ICE,
            Tint::Part(kind) => part_color(kind, generation),
        };
        gizmos.line_2d(
            s.pos,
            s.pos - s.vel * 0.03,
            color.with_alpha(s.life / s.max_life),
        );
    }
    if matches!(game.mode, Mode::Fight | Mode::Interlude { .. }) {
        draw_archer(gizmos, game, t);
    }
    draw_candle(gizmos, game.clock, t, view);
}

fn pickup_color(kind: PickupKind) -> Color {
    match kind {
        PickupKind::Potion => POTION,
        PickupKind::Bomb(Bomb::Blast) => FLAME,
        PickupKind::Bomb(Bomb::Volley) => GOLD,
        PickupKind::Bomb(Bomb::Frost) => ICE,
    }
}

/// Un cristal de givre à six branches barbelées.
fn draw_snowflake(gizmos: &mut Gizmos, at: Vec2, radius: f32, rotation: f32, color: Color) {
    for k in 0..6 {
        let dir = Vec2::from_angle(rotation + k as f32 * TAU / 6.0);
        gizmos.line_2d(at, at + dir * radius, color);
        let fork = at + dir * radius * 0.6;
        for side in [-1.0, 1.0] {
            let barb = Vec2::from_angle(side * PI / 4.0).rotate(dir);
            gizmos.line_2d(fork, fork + barb * radius * 0.35, color);
        }
    }
}

/// La gangue de givre qui paralyse l'Araignée ; elle clignote avant de céder.
fn draw_frost(gizmos: &mut Gizmos, boss: &Boss, t: f32) {
    if boss.frozen < 1.0 && (t * 10.0) as i32 % 2 == 0 {
        return;
    }
    polygon(gizmos, boss.pos, 92.0, 6, 0.0, ICE.with_alpha(0.8));
    polygon(gizmos, boss.pos, 84.0, 6, FRAC_PI_2, ICE.with_alpha(0.4));
    draw_snowflake(gizmos, boss.pos, 84.0, 0.0, ICE.with_alpha(0.5));
    for part in (1..boss.parts.len()).filter(|&i| boss.parts[i].alive) {
        let r = boss.parts[part].radius * 0.8;
        draw_snowflake(gizmos, boss.world_pos(part), r, 0.3, ICE);
    }
}

/// Une fiole ou une bombe au sol, dans un halo ; elle clignote avant de
/// disparaître.
fn draw_pickup(gizmos: &mut Gizmos, item: &Pickup, t: f32) {
    if item.left < FADING && (t * 8.0) as i32 % 2 == 0 {
        return;
    }
    let at = |x: f32, y: f32| item.pos + Vec2::new(x, y);
    let halo = 25.0 + (t * 4.0).sin() * 3.0;
    gizmos.circle_2d(item.pos, halo, pickup_color(item.kind).with_alpha(0.45));
    match item.kind {
        PickupKind::Potion => {
            let neck = [at(-3.0, 13.0), at(-3.0, 5.0)];
            let belly = [
                at(-10.0, -7.0),
                at(-7.0, -11.0),
                at(7.0, -11.0),
                at(10.0, -7.0),
            ];
            let back = [at(3.0, 5.0), at(3.0, 13.0)];
            gizmos.linestrip_2d(neck.into_iter().chain(belly).chain(back), GLASS);
            gizmos.line_2d(at(-5.0, 13.0), at(5.0, 13.0), GOLD);
            // Le philtre, qui remplit le bas de la fiole.
            for k in 0..5 {
                let y = -9.0 + k as f32 * 2.5;
                let half = 8.5 - (k as f32 - 1.0).max(0.0) * 1.4;
                gizmos.line_2d(at(-half, y), at(half, y), POTION);
            }
        }
        PickupKind::Bomb(Bomb::Blast) => {
            // Une boule de fonte pleine, son reflet, et la mèche allumée.
            let ball = at(-2.0, -3.0);
            for k in 1..=6 {
                gizmos.circle_2d(ball, k as f32 * 2.0, IRON);
            }
            gizmos.circle_2d(ball, 13.0, STEEL);
            gizmos.linestrip_2d([at(-9.0, 0.0), at(-7.5, 3.0), at(-4.5, 5.0)], Color::WHITE);
            let tip = at(12.0, 15.0);
            gizmos.linestrip_2d([at(6.0, 7.0), at(8.0, 13.0), tip], BONE);
            let spark = 4.0 + (t * 25.0).sin();
            for k in 0..4 {
                let ray = Vec2::from_angle(k as f32 * PI / 4.0) * spark;
                gizmos.line_2d(tip - ray, tip + ray, FLAME);
            }
        }
        PickupKind::Bomb(Bomb::Volley) => {
            // Trois flèches côte à côte, celle du milieu devant.
            for (x, tip) in [(-9.0, 9.0), (0.0, 15.0), (9.0, 9.0)] {
                draw_arrow(gizmos, at(x, tip), Vec2::Y, 25.0);
            }
        }
        PickupKind::Bomb(Bomb::Frost) => draw_snowflake(gizmos, item.pos, 15.0, FRAC_PI_2, ICE),
    }
}

/// Une flèche : hampe, pointe et empennage.
fn draw_arrow(gizmos: &mut Gizmos, tip: Vec2, dir: Vec2, length: f32) {
    let (side, tail) = (dir.perp(), tip - dir * length);
    gizmos.line_2d(tail, tip, BONE);
    let barbs = tip - dir * 6.0;
    gizmos.linestrip_2d([barbs + side * 3.5, tip, barbs - side * 3.5], STEEL);
    for s in [-3.0, 3.0] {
        gizmos.line_2d(tail + dir * 4.0, tail + side * s, GOLD);
    }
}

/// L'onde de choc de l'explosion, jusqu'à la limite de sa portée.
fn draw_blast(gizmos: &mut Gizmos, blast: &Blast) {
    let progress = 1.0 - blast.left / BLAST_TIME;
    // Vive au départ, elle ralentit en atteignant sa portée.
    let reach = BLAST_RADIUS * (1.0 - (1.0 - progress).powi(3));
    let alpha = 1.0 - progress;
    for (scale, color) in [(1.0, FLAME), (0.93, GOLD), (0.8, FLAME), (0.55, WARNING)] {
        gizmos
            .circle_2d(blast.pos, reach * scale, color.with_alpha(alpha * scale))
            .resolution(64);
    }
}

/// L'Araignée descend du plafond au bout de son fil : le fil part du haut de
/// l'écran, et un cercle qui se resserre marque où elle va toucher le sol.
fn draw_descent(gizmos: &mut Gizmos, boss: &Boss, view: &Viewport, t: f32) {
    let top = Vec2::new(boss.pos.x, view.center.y + view.half.y + 20.0);
    let sway = Vec2::new((t * 3.0).sin() * 3.0, 0.0);
    gizmos.line_2d(top, boss.pos + sway, SILK.with_alpha(0.7));
    let progress = 1.0 - boss.descent / DESCENT;
    gizmos.circle_2d(
        boss.pos,
        160.0 - 100.0 * progress,
        WARNING.with_alpha(0.25 + 0.4 * progress),
    );
}

/// Une flèche au bord de l'écran indique l'Araignée quand elle est hors champ.
fn draw_offscreen_marker(gizmos: &mut Gizmos, at: Vec2, color: Color, view: &Viewport) {
    let rel = at - view.center;
    let inset = view.half - 26.0;
    if rel.x.abs() < inset.x && rel.y.abs() < inset.y {
        return;
    }
    let dir = rel.normalize_or(Vec2::Y);
    // Point du rayon centre → Araignée qui touche le cadre intérieur.
    let reach = (inset.x / dir.x.abs().max(1e-6)).min(inset.y / dir.y.abs().max(1e-6));
    let tip = view.center + dir * reach;
    let side = dir.perp() * 9.0;
    gizmos.linestrip_2d(
        [
            tip - dir * 16.0 + side,
            tip,
            tip - dir * 16.0 - side,
            tip - dir * 16.0 + side,
        ],
        color,
    );
    gizmos.circle_2d(tip - dir * 26.0, 5.0, color.with_alpha(0.6));
}

/// Pseudo-aléa fixe pour placer fissures et ossements sans état.
fn hash(i: u32) -> f32 {
    let x = i.wrapping_mul(2_654_435_761) ^ 0x5bd1_e995;
    (x.wrapping_mul(x ^ (x >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}

/// Dallage en quinconce, murs, torches, toiles dans les coins, ossements.
fn draw_floor(gizmos: &mut Gizmos, t: f32) {
    let (w, h) = (64.0, 48.0);
    let rows = (2.0 * HALF_H / h) as i32 + 1;
    for row in 0..rows {
        let y = -HALF_H + row as f32 * h;
        gizmos.line_2d(Vec2::new(-HALF_W, y), Vec2::new(HALF_W, y), FLAGSTONE);
        let shift = if row % 2 == 0 { 0.0 } else { w / 2.0 };
        let mut x = -HALF_W + shift;
        while x < HALF_W {
            gizmos.line_2d(Vec2::new(x, y), Vec2::new(x, y + h), FLAGSTONE);
            // Une fissure sur une dalle sur cinq.
            let id = (row as u32) * 97 + ((x + HALF_W) as u32);
            if hash(id) < 0.2 {
                let a = Vec2::new(x + hash(id + 1) * w, y + hash(id + 2) * h);
                let b = a + Vec2::new(hash(id + 3) * 18.0 - 9.0, hash(id + 4) * 14.0 - 7.0);
                let c = b + Vec2::new(hash(id + 5) * 14.0 - 7.0, hash(id + 6) * 10.0 - 5.0);
                gizmos.linestrip_2d([a, b, c], FLAGSTONE.with_alpha(0.7));
            }
            x += w;
        }
    }

    let half = Vec2::new(HALF_W, HALF_H);
    gizmos.rect_2d(Isometry2d::IDENTITY, half * 2.0 - 4.0, WALL);
    gizmos.rect_2d(
        Isometry2d::IDENTITY,
        half * 2.0 - 14.0,
        WALL.with_alpha(0.4),
    );

    let corners = [
        Vec2::new(-1.0, 1.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(-1.0, -1.0),
        Vec2::new(1.0, -1.0),
    ];
    for (k, corner) in corners.into_iter().enumerate() {
        draw_cobweb(
            gizmos,
            corner * (half - 7.0),
            corner,
            70.0 + 25.0 * hash(k as u32 + 40),
        );
    }

    // Torches fixées aux murs latéraux, vues d'en haut : un halo qui vacille.
    let mut torches = Vec::new();
    let mut y = -HALF_H + 150.0;
    while y < HALF_H - 100.0 {
        torches.extend([Vec2::new(-HALF_W + 9.0, y), Vec2::new(HALF_W - 9.0, y)]);
        y += 300.0;
    }
    let mut x = -HALF_W + 200.0;
    while x < HALF_W - 100.0 {
        torches.extend([Vec2::new(x, HALF_H - 9.0), Vec2::new(x, -HALF_H + 9.0)]);
        x += 400.0;
    }
    for (k, at) in torches.into_iter().enumerate() {
        let flicker = 1.0 + 0.12 * (t * 11.0 + k as f32 * 1.7).sin();
        gizmos.circle_2d(at, 4.0, FLAME);
        gizmos.circle_2d(at, 16.0 * flicker, FLAME.with_alpha(0.18));
        gizmos.circle_2d(at, 34.0 * flicker, FLAME.with_alpha(0.06));
    }

    // Restes d'anciens visiteurs.
    for k in 0..16 {
        let at = Vec2::new(
            (hash(k + 200) - 0.5) * 1.6 * HALF_W,
            (hash(k + 300) - 0.5) * 1.5 * HALF_H,
        );
        let dir = Vec2::from_angle(hash(k + 400) * TAU);
        gizmos.line_2d(at - dir * 9.0, at + dir * 9.0, BONE.with_alpha(0.3));
        for end in [at - dir * 9.0, at + dir * 9.0] {
            gizmos.circle_2d(end + dir.perp() * 2.0, 2.0, BONE.with_alpha(0.3));
            gizmos.circle_2d(end - dir.perp() * 2.0, 2.0, BONE.with_alpha(0.3));
        }
    }
}

/// Toile tendue dans un coin : rayons puis fils concentriques.
fn draw_cobweb(gizmos: &mut Gizmos, corner: Vec2, outward: Vec2, size: f32) {
    let inward = -outward;
    let rays: Vec<Vec2> = (0..6)
        .map(|k| {
            let a = k as f32 / 5.0 * FRAC_PI_2;
            Vec2::new(inward.x * a.cos(), inward.y * a.sin())
        })
        .collect();
    for ray in &rays {
        gizmos.line_2d(corner, corner + *ray * size, COBWEB.with_alpha(0.22));
    }
    for ring in 1..=4 {
        let d = size * ring as f32 / 4.5;
        // Les fils s'affaissent légèrement entre deux rayons.
        let points = rays
            .iter()
            .enumerate()
            .map(|(k, ray)| corner + *ray * d * if k % 2 == 0 { 1.0 } else { 0.9 });
        gizmos.linestrip_2d(points, COBWEB.with_alpha(0.16));
    }
}

/// Le temps restant, sous forme de bougie qui se consume.
fn draw_candle(gizmos: &mut Gizmos, clock: f32, t: f32, view: &Viewport) {
    // Ancrée à l'écran, pas à la salle.
    let base = view.center + Vec2::new(-view.half.x + 26.0, -view.half.y + 60.0);
    let height = 220.0 * (clock / MAX_CLOCK).clamp(0.0, 1.0);
    let wax = if clock < 15.0 { WARNING } else { WAX };
    gizmos.rect_2d(
        base + Vec2::new(0.0, height / 2.0),
        Vec2::new(10.0, height.max(1.0)),
        wax.with_alpha(0.8),
    );
    gizmos.line_2d(
        base + Vec2::new(-10.0, 0.0),
        base + Vec2::new(10.0, 0.0),
        GOLD,
    );
    if clock > 0.0 {
        let wick = base + Vec2::new(0.0, height);
        let sway = (t * 9.0).sin() * 1.5;
        let tip = wick + Vec2::new(sway, 14.0 + (t * 23.0).sin() * 2.0);
        gizmos.linestrip_2d(
            [
                wick + Vec2::new(-4.0, 3.0),
                tip,
                wick + Vec2::new(4.0, 3.0),
                wick + Vec2::new(-4.0, 3.0),
            ],
            FLAME,
        );
        gizmos.circle_2d(wick + Vec2::new(0.0, 7.0), 10.0, FLAME.with_alpha(0.15));
    }
}

/// L'archer vu de dessus, tourné vers la visée : cape, épaules, capuche, arme.
fn draw_archer(gizmos: &mut Gizmos, game: &Game, t: f32) {
    let p = &game.player;
    if p.invulnerable > 0.0 && (t * 12.0) as i32 % 2 == 0 {
        return;
    }
    let c = p.pos;
    // Repère local : +Y pointe vers la visée.
    let turn = Vec2::from_angle(p.facing.to_angle() - FRAC_PI_2);
    let at = |x: f32, y: f32| c + turn.rotate(Vec2::new(x, y));
    let heading = Rot2::radians(p.facing.to_angle() - FRAC_PI_2);
    gizmos.linestrip_2d(
        [
            at(-10.0, 0.0),
            at(-7.0, -14.0),
            at(7.0, -14.0),
            at(10.0, 0.0),
        ],
        CLOTH,
    );
    gizmos.ellipse_2d(Isometry2d::new(c, heading), Vec2::new(11.0, 6.0), STEEL);
    gizmos.circle_2d(at(0.0, 1.0), 5.0, CLOTH);
    let facing = p.facing.to_angle() - FRAC_PI_2;
    match p.weapon {
        Weapon::Bow => {
            centered_arc(gizmos, at(0.0, 9.0), facing, PI * 0.75, 13.0, GOLD);
            let end = Vec2::from_angle(FRAC_PI_2 + PI * 0.375) * 13.0;
            gizmos.line_2d(
                at(end.x, 9.0 + end.y),
                at(-end.x, 9.0 + end.y),
                STEEL.with_alpha(0.6),
            );
            gizmos.line_2d(at(0.0, 9.0 + end.y), at(0.0, 25.0), BONE);
        }
        Weapon::Crossbow => {
            gizmos.line_2d(at(0.0, 2.0), at(0.0, 21.0), GOLD);
            centered_arc(gizmos, at(0.0, 13.0), facing, PI * 0.6, 11.0, STEEL);
        }
    }
    gizmos.circle_2d(c, 3.0, Color::WHITE);
    if p.invulnerable > INVULNERABLE - 0.3 {
        gizmos.circle_2d(
            c,
            30.0 * (INVULNERABLE - p.invulnerable) / 0.3,
            GOLD.with_alpha(0.5),
        );
    }
}

/// Réticule de visée, à la place du curseur système.
pub fn draw_crosshair(gizmos: &mut Gizmos, at: Vec2, weapon: Weapon) {
    let color = GOLD.with_alpha(0.85);
    let radius = match weapon {
        Weapon::Bow => 11.0,
        Weapon::Crossbow => 7.0,
    };
    gizmos.circle_2d(at, radius, color);
    for dir in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
        gizmos.line_2d(at + dir * (radius - 4.0), at + dir * (radius + 5.0), color);
    }
}

fn draw_projectile(gizmos: &mut Gizmos, b: &Bullet, generation: u32) {
    let dir = b.vel.normalize_or(Vec2::Y);
    let side = dir.perp();
    match b.source {
        Source::Volley => draw_arrow(gizmos, b.pos + dir * 6.0, dir, 20.0),
        Source::Player(Weapon::Bow) => {
            let tip = b.pos + dir * 6.0;
            gizmos.line_2d(b.pos - dir * 10.0, tip, BONE.with_alpha(0.85));
            gizmos.linestrip_2d(
                [
                    tip - dir * 4.0 + side * 2.5,
                    tip,
                    tip - dir * 4.0 - side * 2.5,
                ],
                STEEL,
            );
        }
        Source::Player(Weapon::Crossbow) => {
            let tip = b.pos + dir * 5.0;
            for s in [-0.8, 0.8] {
                gizmos.line_2d(b.pos - dir * 7.0 + side * s, tip + side * s, STEEL);
            }
            gizmos.linestrip_2d(
                [
                    tip - dir * 4.0 + side * 3.0,
                    tip + dir * 2.0,
                    tip - dir * 4.0 - side * 3.0,
                ],
                GOLD,
            );
        }
        Source::Boss(PartKind::Fang) => {
            gizmos.circle_2d(b.pos, b.radius, VENOM);
            gizmos.circle_2d(b.pos, b.radius * 0.4, Color::srgb(0.85, 1.0, 0.6));
            gizmos.line_2d(
                b.pos - dir * b.radius,
                b.pos - dir * b.radius * 2.4,
                VENOM.with_alpha(0.5),
            );
        }
        Source::Boss(PartKind::EggSac) => {
            // Une araignée minuscule, pattes en croix qui gigotent.
            let color = part_color(PartKind::Leg, generation);
            gizmos.circle_2d(b.pos, b.radius * 0.55, color);
            let wiggle = ((b.pos.x + b.pos.y) * 0.15).sin() * 0.3;
            for k in 0..4 {
                let leg = Vec2::from_angle(wiggle + PI / 4.0 + k as f32 * FRAC_PI_2);
                gizmos.line_2d(
                    b.pos + leg * b.radius * 0.5,
                    b.pos + leg * b.radius * 1.5,
                    color,
                );
            }
        }
        Source::Boss(PartKind::Spinneret) => {
            gizmos.line_2d(b.pos - dir * 12.0, b.pos + dir * 4.0, SILK);
            gizmos.circle_2d(b.pos, b.radius * 0.6, SILK.with_alpha(0.7));
        }
        Source::Boss(PartKind::Body) => {
            gizmos.circle_2d(b.pos, b.radius, BLOOD);
            gizmos.circle_2d(b.pos, b.radius * 0.4, Color::srgb(0.3, 0.0, 0.02));
        }
        Source::Boss(kind @ (PartKind::Carapace | PartKind::Leg)) => {
            gizmos.circle_2d(b.pos, b.radius, part_color(kind, generation));
        }
    }
}

fn draw_spider(gizmos: &mut Gizmos, boss: &Boss, target: Vec2) {
    let generation = boss.generation;
    let body = boss.world_pos(0);
    // Tendons de chitine vers le parent ; les pattes partent du corps même.
    for (i, part) in boss.parts.iter().enumerate() {
        if let (true, Some(parent), false) = (part.alive, part.parent, part.kind == PartKind::Leg) {
            let (from, to) = (boss.world_pos(parent), boss.world_pos(i));
            let color = part_color(part.kind, generation).with_alpha(0.5);
            let n = (from.distance(to) / 8.0) as usize;
            for k in 1..n {
                gizmos.circle_2d(from.lerp(to, k as f32 / n as f32), 2.5, color);
            }
        }
    }
    let pose = Pose {
        heading: boss.heading,
        time: boss.time,
        generation,
    };
    // Les pattes passent sous le corps.
    for (i, part) in boss.parts.iter().enumerate() {
        if part.alive && part.kind == PartKind::Leg {
            draw_leg(gizmos, part, i, boss.world_pos(i), body, &pose);
        }
    }
    for (i, part) in boss.parts.iter().enumerate() {
        if part.alive && part.kind != PartKind::Leg {
            draw_limb(gizmos, part, boss.world_pos(i), target, &pose);
        }
    }
}

/// Ce que tous les membres partagent pour se dessiner.
struct Pose {
    /// Orientation de l'Araignée (repère local : la face vers −Y).
    heading: f32,
    time: f32,
    generation: u32,
}

impl Pose {
    fn turn(&self) -> Vec2 {
        Vec2::from_angle(self.heading)
    }

    fn rot(&self) -> Rot2 {
        Rot2::radians(self.heading)
    }
}

/// Une patte articulée : hanche sur le corps, fémur, genou, tibia, griffe.
/// Elle se balance en marchant ; les pattes paires et impaires alternent.
fn draw_leg(gizmos: &mut Gizmos, part: &Part, index: usize, hip: Vec2, body: Vec2, pose: &Pose) {
    let color = if part.flash > 0.0 {
        Color::WHITE
    } else {
        part_color(PartKind::Leg, pose.generation)
    };
    let dir = (hip - body).normalize_or(Vec2::X);
    // Le sens du repli se lit dans le repère de l'Araignée, pas de l'écran.
    let local = Vec2::from_angle(-pose.heading).rotate(dir);
    let reach = 1.0 + 0.04 * pose.generation.min(10) as f32;
    let (femur, tibia) = (30.0 * reach, 38.0 * reach);
    let phase = if index.is_multiple_of(2) { 0.0 } else { PI };
    let swing = (pose.time * 6.0 + phase).sin() * 0.22;
    // Les pattes avant se replient vers l'avant, les pattes arrière vers l'arrière.
    let bend = local.x.signum() * if local.y < 0.0 { -0.6 } else { 0.6 };
    let base = dir.to_angle() + swing;
    let knee = hip + Vec2::from_angle(base) * femur;
    let claw = knee + Vec2::from_angle(base + bend) * tibia;

    gizmos.line_2d(body + dir * 18.0, hip, color);
    let thickness = (knee - hip).perp().normalize_or_zero() * 1.2;
    for o in [thickness, -thickness] {
        gizmos.line_2d(hip + o, knee + o, color);
    }
    gizmos.line_2d(knee, claw, color);
    gizmos.circle_2d(knee, 3.0, color);
    // Poils raides le long du tibia.
    let along = (claw - knee).normalize_or_zero();
    for k in 1..4 {
        let at = knee.lerp(claw, k as f32 / 4.0);
        gizmos.line_2d(
            at,
            at + (along.perp() * local.x.signum() + along) * 4.0,
            color.with_alpha(0.5),
        );
    }
    gizmos.line_2d(claw, claw + Vec2::from_angle(base + bend * 1.6) * 6.0, BONE);
    // La hanche est la partie vulnérable.
    let health = (part.hp / part.max_hp).clamp(0.0, 1.0);
    gizmos.circle_2d(hip, part.radius, color);
    gizmos.circle_2d(
        hip,
        part.radius * 0.5 * health.max(0.2),
        color.with_alpha(0.45),
    );
}

fn draw_limb(gizmos: &mut Gizmos, part: &Part, at: Vec2, target: Vec2, pose: &Pose) {
    let color = if part.flash > 0.0 {
        Color::WHITE
    } else {
        part_color(part.kind, pose.generation)
    };
    let inner = color.with_alpha(0.45);
    let health = (part.hp / part.max_hp).clamp(0.0, 1.0);
    let r = part.radius;
    let aim = (target - at).normalize_or(Vec2::NEG_Y);
    let turn = pose.turn();
    let local = |x: f32, y: f32| at + turn.rotate(Vec2::new(x, y));
    match part.kind {
        PartKind::Body => draw_body(gizmos, at, r, aim, pose, color, health),
        PartKind::Carapace => {
            // Plaque de chitine hexagonale, arête centrale et stries.
            polygon(gizmos, at, r, 6, FRAC_PI_2 + pose.heading, color);
            gizmos.line_2d(local(0.0, r), local(0.0, -r), inner);
            let w = r * 0.6 * health.max(0.2);
            for k in [-0.45, 0.45] {
                gizmos.line_2d(local(-w, k * r), local(w, k * r), inner);
            }
        }
        PartKind::Fang => {
            // Crochet recourbé vers l'archer, une goutte de venin au bout.
            let side = aim.perp();
            let root = at - aim * r * 0.6;
            let tip = at + aim * r * 1.4;
            gizmos.linestrip_2d(
                [
                    root - side * r * 0.5,
                    at + aim * r * 0.5 + side * r * 0.5,
                    tip,
                ],
                color,
            );
            gizmos.linestrip_2d([root + side * r * 0.5, at + aim * r * 0.3, tip], color);
            let drip = 2.0 + (pose.time * 4.0).sin().abs() * 1.5;
            gizmos.circle_2d(tip + aim * 3.0, drip * health.max(0.4), VENOM);
        }
        PartKind::EggSac => {
            // Cocon de soie qui palpite, prêt à éclore.
            let pulse = 1.0 + (pose.time * 2.5).sin() * 0.06;
            gizmos.ellipse_2d(
                Isometry2d::new(at, pose.rot()),
                Vec2::new(r, r * 0.85) * pulse,
                color,
            );
            for k in -2..=2 {
                let x = k as f32 * r * 0.35;
                gizmos.line_2d(
                    local(x - r * 0.3, -r * 0.6),
                    local(x + r * 0.3, r * 0.6),
                    inner,
                );
            }
            gizmos.circle_2d(at, r * 0.45 * health.max(0.2), inner);
        }
        PartKind::Spinneret => {
            let dir = match part.spinneret {
                SpinneretState::Charging { dir, .. } | SpinneretState::Firing { dir, .. } => dir,
                SpinneretState::Idle => aim,
            };
            let side = dir.perp() * r * 0.6;
            let back = at - dir * r * 0.7;
            gizmos.linestrip_2d(
                [back + side, at + dir * r * 1.3, back - side, back + side],
                color,
            );
            gizmos.circle_2d(at + dir * r * 1.3, 2.5 * health.max(0.4), SILK);
            if let SpinneretState::Charging { left, dir } = part.spinneret {
                // Le fil tendu, qui frémit, annonce le jet de soie.
                let alpha = 0.2 + 0.6 * (1.0 - left / 0.9);
                let sway = (pose.time * 20.0).sin() * 2.0;
                for k in 0..40 {
                    let s = 16.0 + k as f32 * 30.0;
                    let wobble = dir.perp() * sway * (k as f32 * 0.7).sin();
                    gizmos.line_2d(
                        at + dir * s + wobble,
                        at + dir * (s + 16.0) + wobble,
                        SILK.with_alpha(alpha),
                    );
                }
            }
        }
        PartKind::Leg => {}
    }
}

/// Le corps : abdomen en arrière, céphalothorax, huit yeux tournés vers
/// l'archer, chélicères ; les marques de l'abdomen se multiplient à chaque mue.
fn draw_body(
    gizmos: &mut Gizmos,
    at: Vec2,
    r: f32,
    aim: Vec2,
    pose: &Pose,
    color: Color,
    health: f32,
) {
    let turn = pose.turn();
    let local = |x: f32, y: f32| at + turn.rotate(Vec2::new(x, y));
    let breath = 1.0 + (pose.time * 2.0).sin() * 0.04;
    // Dans le repère local, l'abdomen est derrière la face (+Y).
    let ay = r * 1.75;
    gizmos.ellipse_2d(
        Isometry2d::new(local(0.0, ay), pose.rot()),
        Vec2::new(r * 1.15, r * 1.45) * breath,
        color,
    );
    // Marques : un sablier dès la 3e mue, puis des chevrons à partir de la 5e.
    let mark = BLOOD.with_alpha(0.85);
    if pose.generation >= 3 {
        let (hx, hy) = (r * 0.35, r * 0.45);
        let hourglass = [(-hx, hy), (hx, hy), (-hx, -hy), (hx, -hy), (-hx, hy)];
        gizmos.linestrip_2d(hourglass.map(|(x, y)| local(x, ay + y)), mark);
    }
    for k in 0..pose.generation.saturating_sub(4).min(3) {
        let y = ay + r * (0.85 + 0.22 * k as f32);
        gizmos.linestrip_2d(
            [
                local(-r * 0.6, y - r * 0.2),
                local(0.0, y),
                local(r * 0.6, y - r * 0.2),
            ],
            mark,
        );
    }

    gizmos.ellipse_2d(
        Isometry2d::new(at, pose.rot()),
        Vec2::new(r, r * 0.9),
        color,
    );
    gizmos.ellipse_2d(
        Isometry2d::new(at, pose.rot()),
        Vec2::new(r * 0.7, r * 0.6) * health.max(0.15),
        color.with_alpha(0.4),
    );
    // Poils autour du céphalothorax.
    for k in 0..14 {
        let d = Vec2::from_angle(k as f32 * TAU / 14.0);
        let edge = local(d.x * r, d.y * r * 0.9);
        gizmos.line_2d(edge, edge + turn.rotate(d) * 4.0, color.with_alpha(0.5));
    }
    // Chélicères, vers l'avant (−Y local).
    for side in [-1.0, 1.0] {
        let (x, y) = (side * r * 0.3, -r * 0.8);
        gizmos.linestrip_2d(
            [
                local(x, y),
                local(x + side * 4.0, y - 8.0),
                local(x - side, y - 14.0),
            ],
            BONE,
        );
    }
    // Huit yeux : deux grands au centre, les autres en arc. Ils rougeoient
    // d'autant plus que le corps est blessé.
    let glow = rgb(mix([1.0, 0.85, 0.2], [1.0, 0.15, 0.1], 1.0 - health));
    let eyes = [
        (0.17, -0.5, 0.15),
        (0.42, -0.42, 0.09),
        (0.25, -0.28, 0.08),
        (0.5, -0.18, 0.07),
    ];
    for (x, y, size) in eyes {
        for side in [-1.0, 1.0] {
            let eye = local(side * x * r, y * r);
            gizmos.circle_2d(eye, size * r, glow);
            gizmos.circle_2d(eye + aim * size * r * 0.4, size * r * 0.35, glow);
        }
    }
}

/// Arc d'ouverture `span` centré sur la direction `facing` (radians depuis +Y,
/// sens antihoraire) ; les gizmos, eux, font partir l'arc de +Y.
fn centered_arc(
    gizmos: &mut Gizmos,
    center: Vec2,
    facing: f32,
    span: f32,
    radius: f32,
    color: Color,
) {
    let start = Isometry2d::new(center, Rot2::radians(facing - span / 2.0));
    gizmos.arc_2d(start, span, radius, color);
}

/// Polygone régulier, premier sommet à l'angle `rotation`.
fn polygon(
    gizmos: &mut Gizmos,
    center: Vec2,
    radius: f32,
    sides: u32,
    rotation: f32,
    color: Color,
) {
    let points = (0..=sides)
        .map(|i| center + Vec2::from_angle(rotation + i as f32 * TAU / sides as f32) * radius);
    gizmos.linestrip_2d(points, color);
}
