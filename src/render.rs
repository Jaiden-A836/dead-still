//! Draws the game into the screen buffer: the lit floor, everything on it,
//! the HUD, and the menus over it.

mod screens;

use crate::color::{ASH, BLACK, BLOOD, BONE, DIM, EMBER, FROST, GORE, RUST, Rgb, STEEL, VOID, rgb};
use crate::game::actors::Mind;
use crate::game::genome::{Attack, Quirk};
use crate::game::map::{Deco, Spike, Tile};
use crate::game::rarity::Rarity;
use crate::game::{Game, HUD_BOTTOM, HUD_TOP, Phase, TILE_COLS, TILE_ROWS};
use crate::math::Vec2;
use crate::term::screen::Screen;

/// The smallest terminal the game draws in.
pub const MIN_SIZE: (i32, i32) = (60, 20);

/// Draws the current frame.
pub fn draw(screen: &mut Screen, game: &mut Game, muted: bool) {
    screen.clear(VOID);
    let (w, h) = (screen.width(), screen.height());
    if w < MIN_SIZE.0 || h < MIN_SIZE.1 {
        screen.text_centered(h / 2, "the dark needs more room", BLOOD);
        screen.text_centered(
            h / 2 + 1,
            &format!("enlarge to {}×{}", MIN_SIZE.0, MIN_SIZE.1),
            ASH,
        );
        return;
    }
    game.screen = (w, h);
    game.view = (w / TILE_COLS, (h - HUD_TOP - HUD_BOTTOM) / TILE_ROWS);
    match game.phase {
        Phase::Title => {
            screens::title(screen, game, muted);
            return;
        }
        Phase::Playing | Phase::Paused | Phase::Choosing | Phase::Dead => {}
    }
    world(screen, game);
    grade(screen, game);
    hud(screen, game, muted);
    match game.phase {
        Phase::Paused => screens::paused(screen, muted),
        Phase::Choosing => screens::perks(screen, game),
        Phase::Dead => screens::dead(screen, game),
        Phase::Title | Phase::Playing => {}
    }
}

/// Screen cell for a world position: each tile is a block of cells, so the
/// fraction picks the cell inside it.
fn cell(corner: (f32, f32), shake: (i32, i32), pos: Vec2) -> (i32, i32) {
    (
        ((pos.x - corner.0) * TILE_COLS as f32).floor() as i32 + shake.0,
        ((pos.y - corner.1) * TILE_ROWS as f32).floor() as i32 + HUD_TOP + shake.1,
    )
}

/// Fills one tile's block of cells from `cell(dx, dy)`.
fn block(screen: &mut Screen, col: i32, row: i32, cell: impl Fn(i32, i32) -> (char, Rgb, Rgb)) {
    for dy in 0..TILE_ROWS {
        for dx in 0..TILE_COLS {
            let (g, fg, bg) = cell(dx, dy);
            screen.set(col + dx, row + dy, g, fg, bg);
        }
    }
}

/// The glyph one cell of a floor decoration shows, if any.
fn deco_cell(deco: Deco, dx: i32, dy: i32, at: (i32, i32), clock: f32) -> Option<(char, Rgb)> {
    let here = (dx, dy) == at;
    match deco {
        Deco::None => None,
        Deco::Bones => here.then_some(('%', BONE.scale(0.8))),
        Deco::Skull => here.then_some(('◘', BONE)),
        Deco::Rubble => here.then_some((':', rgb(130, 124, 116))),
        Deco::Web => (dx == 0 && dy == 0).then_some(('╳', rgb(190, 190, 200).scale(0.7))),
        Deco::Corpse => match (dx, dy) {
            (0, 1) => Some((',', rgb(150, 60, 56))),
            (1, 1) => Some(('▄', rgb(120, 76, 70))),
            (2, 1) => Some(('▓', rgb(150, 60, 56))),
            (3, 1) => Some(('°', rgb(210, 200, 180))),
            _ => None,
        },
        Deco::Candle => match (dx, dy) {
            (1, 0) => {
                let k = 0.8 + 0.2 * (clock * 14.0 + at.0 as f32).sin();
                Some(('¡', EMBER.scale(k)))
            }
            (1, 1) => Some(('╨', rgb(220, 210, 180))),
            _ => None,
        },
    }
}

/// Draws the floor and everything on it.
fn world(screen: &mut Screen, game: &mut Game) {
    let origin = game.camera_origin();
    let shift = game.camera_shift();
    let corner = game.camera_corner();
    let shake_only = game.fx.shake_offset();
    let shake = (shake_only.0 + shift.0, shake_only.1 + shift.1);
    let (vw, vh) = game.view;
    let theme = game.theme.clone();
    let clock = game.clock;
    for sy in 0..=vh {
        for sx in 0..=vw {
            let (x, y) = (origin.0 + sx, origin.1 + sy);
            let col = sx * TILE_COLS + shake.0;
            let row = sy * TILE_ROWS + HUD_TOP + shake.1;
            if !game.map.in_bounds(x, y) {
                continue;
            }
            let i = game.map.index(x, y);
            let light = game.light.at(x, y);
            let level = light.max_channel();
            let seen = game.map.seen[i];
            if level < 0.02 && !seen {
                continue;
            }
            let memory = if seen { 0.07 } else { 0.0 };
            let lit = |c: Rgb| -> Rgb { c.mul(light).add(c.scale(memory)) };
            let v = usize::from(game.map.variant[i]);
            let blood = game.map.blood[i];
            match game.map.tile(x, y) {
                Tile::Wall => {
                    let face = !game.map.is_wall(x, y + 1);
                    let base = if face { theme.wall } else { theme.wall_dark };
                    let g = theme.wall_glyphs[v % 3];
                    let c = lit(base.lerp(GORE, blood * 0.7));
                    block(screen, col, row, |_, _| (g, c, c.scale(0.3)));
                }
                Tile::Floor => {
                    let base = theme.floor.lerp(GORE, blood);
                    let bg = lit(base).scale(0.22);
                    let g = if blood > 0.35 {
                        ['·', ',', '∙'][v % 3]
                    } else {
                        theme.floor_glyphs[v % 4]
                    };
                    let g2 = if blood > 0.6 { '·' } else { ' ' };
                    let fg = lit(base.lerp(BLOOD, blood * 0.6));
                    let spot = (v % 4) as i32;
                    let deco = game.map.deco[i];
                    let deco_at = ((v >> 2) as i32 % 3 + 1, (v >> 4) as i32 % 2);
                    block(screen, col, row, |dx, dy| {
                        if let Some((dg, dc)) = deco_cell(deco, dx, dy, deco_at, clock) {
                            let c = if deco == Deco::Candle { dc } else { lit(dc) };
                            return (dg, c, bg);
                        }
                        if dx + dy * 2 == spot {
                            (g, fg, bg)
                        } else if (dx + dy * 3 + v as i32) % 5 == 0 {
                            (g2, lit(BLOOD), bg)
                        } else {
                            (' ', fg, bg)
                        }
                    });
                }
                Tile::Door => {
                    let wood = rgb(150, 100, 52);
                    let bg = lit(wood).scale(0.35);
                    block(screen, col, row, |dx, dy| {
                        if dx == 0 || dx == TILE_COLS - 1 {
                            ('█', lit(rgb(70, 60, 56)), bg)
                        } else if dx == 2 && dy == 1 {
                            ('●', lit(STEEL), bg)
                        } else {
                            (if dy == 0 { '▒' } else { '▓' }, lit(wood), bg)
                        }
                    });
                }
                Tile::DoorOpen => {
                    let wood = rgb(150, 100, 52);
                    let bg = lit(theme.floor).scale(0.22);
                    block(screen, col, row, |dx, _| {
                        if dx == 0 {
                            ('▌', lit(wood), bg)
                        } else {
                            (' ', bg, bg)
                        }
                    });
                }
                Tile::Crate => {
                    let wood = rgb(130, 92, 50);
                    let bg = lit(wood).scale(0.3);
                    block(screen, col, row, |dx, dy| {
                        if dy == 0 {
                            ('▀', lit(wood.scale(1.2)), bg)
                        } else if dx == 1 || dx == 2 {
                            ('╪', lit(wood), bg)
                        } else {
                            ('▒', lit(wood.scale(0.8)), bg)
                        }
                    });
                }
                Tile::Spikes => {
                    let bg = lit(theme.floor).scale(0.2);
                    let state = game.map.spike_state(x, y);
                    let blink = (clock * 12.0).sin() > 0.0;
                    block(screen, col, row, |dx, dy| match state {
                        Spike::Down => {
                            if (dx + dy) % 2 == 0 {
                                ('∙', lit(STEEL).scale(0.6), bg)
                            } else {
                                (' ', bg, bg)
                            }
                        }
                        Spike::Warn => {
                            if (dx + dy) % 2 == 0 {
                                (
                                    '^',
                                    if blink {
                                        lit(RUST)
                                    } else {
                                        lit(RUST).scale(0.5)
                                    },
                                    bg,
                                )
                            } else {
                                (' ', bg, bg)
                            }
                        }
                        Spike::Up => {
                            if dy == 1 || dx % 2 == 0 {
                                ('▲', lit(BONE), lit(GORE).scale(0.6))
                            } else {
                                (' ', bg, lit(GORE).scale(0.6))
                            }
                        }
                    });
                }
                Tile::Snare => {
                    let bg = lit(theme.floor).scale(0.2);
                    block(screen, col, row, |dx, dy| match (dx, dy) {
                        (1, 0) | (2, 1) => ('\\', lit(RUST), bg),
                        (2, 0) | (1, 1) => ('/', lit(RUST), bg),
                        _ => (' ', bg, bg),
                    });
                }
                Tile::Hatch => {
                    let pulse = 0.6 + 0.4 * (clock * 4.0).sin();
                    let c = BLOOD.scale(pulse).add(lit(theme.floor).scale(0.3));
                    block(screen, col, row, |_, _| {
                        ('▼', BONE.scale(pulse), c.scale(0.5))
                    });
                }
            }
        }
    }
    let at = |pos: Vec2| cell(corner, shake_only, pos);
    let level_at = |pos: Vec2| {
        let (tx, ty) = pos.tile();
        game.light.level(tx, ty)
    };

    for p in &game.pickups {
        let l = level_at(p.pos);
        if l < 0.1 {
            continue;
        }
        let (cx, cy) = at(p.pos);
        let spec = p.held.spec();
        let bob = (game.clock * 4.0 + p.pos.x).sin() > 0.0;
        let base = spec.color.lerp(
            p.held.rarity.color(),
            0.45 * (p.held.rarity.tier().min(2) as f32 / 2.0),
        );
        let c = if bob { base } else { base.scale(0.7) };
        if p.held.rarity > Rarity::Common {
            screen.put(cx, cy - 1, '·', p.held.rarity.color());
        }
        screen.put(cx, cy, spec.glyph, c.scale(l.clamp(0.4, 1.0)));
    }

    for s in &game.supplies {
        if level_at(s.pos) < 0.1 {
            continue;
        }
        let (cx, cy) = at(s.pos);
        let bob = (game.clock * 5.0 + s.pos.y).sin() > 0.0;
        let c = if bob {
            s.kind.color()
        } else {
            s.kind.color().scale(0.7)
        };
        screen.put(cx, cy, s.kind.glyph(), c);
    }

    // Wind-up warnings: aim lines and charge paths, drawn under the bodies.
    for e in &game.enemies {
        if e.windup <= 0.0 || level_at(e.pos) < 0.05 {
            continue;
        }
        let length = match e.g.attack {
            Attack::Charge => 9.0,
            Attack::Lunge => 5.0,
            Attack::Shoot | Attack::Spit => 6.0,
            _ => 0.0,
        };
        let mut d = 0.8;
        while d < length {
            let p = e.pos + e.aim * d;
            if game.map.is_wall(p.tile().0, p.tile().1) {
                break;
            }
            let (cx, cy) = at(p);
            let blink = (clock * 20.0).sin() > 0.0;
            screen.put(cx, cy, '·', if blink { BLOOD } else { GORE });
            d += 0.5;
        }
    }

    for p in &game.fx.particles {
        let l = if p.glow { 1.0 } else { level_at(p.pos) };
        if l < 0.06 {
            continue;
        }
        let (cx, cy) = at(p.pos);
        let c = p.color.scale(l.min(1.2) * (0.4 + 0.6 * p.fade()));
        screen.put(cx, cy, p.glyph(), c);
    }

    for t in &game.thrown {
        let (cx, cy) = at(t.pos);
        let spin = ['|', '/', '─', '\\'][(t.spin as usize) % 4];
        screen.put(cx, cy, spin, t.held.spec().color);
    }

    for e in &game.enemies {
        let spec = &e.g;
        let l = level_at(e.pos);
        let near = e.pos.distance(game.player.pos);
        let cloaked = e.g.has(Quirk::Cloaked);
        let hidden = if cloaked {
            near > 3.5 && e.flash <= 0.0 && e.windup <= 0.0 && l < 1.5
        } else {
            l < 0.12
        };
        let (cx, cy) = at(e.pos);
        if hidden {
            // Eyes in the dark, for things that are already hunting.
            if e.mind == Mind::Hunting && near < 14.0 && !cloaked {
                let blink = ((clock * 1.3 + e.phase * 7.0).sin()) > -0.8;
                if blink {
                    screen.put(cx, cy, '¨', rgb(150, 0, 0));
                }
            }
            continue;
        }
        let mut c = spec.color.scale(l.clamp(0.55, 1.3));
        let mut bg = screen.bg(cx, cy);
        if e.flash > 0.0 {
            c = BONE;
            bg = BLOOD;
        } else if e.windup > 0.0 {
            let blink = (clock * 22.0).sin() > 0.0;
            bg = if blink { BLOOD } else { GORE };
            c = BONE;
        } else if e.stun > 0.0 {
            c = c.scale(0.6);
        }
        let glyph = if e.g.boss {
            if (clock * 3.0).sin() > 0.0 { 'W' } else { 'M' }
        } else {
            spec.glyph
        };
        screen.set(cx, cy, glyph, c, bg);
        if e.g.boss {
            // A wider body, and a health bar overhead.
            screen.put(cx - 1, cy, '[', c);
            screen.put(cx + 1, cy, ']', c);
            let frac = e.hp as f32 / e.max_hp as f32;
            for k in 0..7 {
                let filled = (k as f32) < frac * 7.0;
                screen.put(
                    cx - 3 + k,
                    cy - 1,
                    if filled { '▬' } else { '─' },
                    if filled { BLOOD } else { DIM },
                );
            }
        } else if !e.held.is_fists() {
            let side = if e.aim.x >= 0.0 { 1 } else { -1 };
            let wspec = e.held.spec();
            screen.put(
                cx + side,
                cy,
                wspec.glyph,
                wspec.color.scale(l.clamp(0.5, 1.0)),
            );
        }
        if e.alert > 0.0 {
            screen.put(cx, cy - 1, '!', BLOOD);
        } else if e.g.rarity > Rarity::Common && !e.g.boss {
            let mark = if e.g.rarity >= Rarity::Epic {
                '◆'
            } else {
                '·'
            };
            screen.put(cx, cy - 1, mark, e.g.rarity.color());
        }
    }

    for b in &game.bullets {
        let (cx, cy) = at(b.pos);
        let glyph = match b.kind {
            crate::game::actors::BulletKind::Bile => '●',
            crate::game::actors::BulletKind::Bone => '◆',
            crate::game::actors::BulletKind::Pellet => '∙',
            crate::game::actors::BulletKind::Slug => '•',
        };
        screen.put(cx, cy, glyph, b.kind.color(b.from_player));
    }

    for beam in &game.beams {
        let t = beam.life / beam.max;
        let dir = (beam.to - beam.from).normalized();
        let len = beam.to.distance(beam.from);
        let glyph = beam_glyph(dir);
        let c = FROST.lerp(BONE, t).scale(0.4 + 0.6 * t);
        let mut d = 0.6;
        while d < len {
            let (cx, cy) = at(beam.from + dir * d);
            screen.put(cx, cy, glyph, c);
            d += 0.25;
        }
    }

    // The player.
    let p = &game.player;
    let (cx, cy) = at(p.pos);
    if p.alive {
        let blink = p.invulnerable() && (clock * 18.0).sin() > 0.0;
        let c = if blink { BLOOD } else { rgb(255, 255, 255) };
        // A bright body on a teal patch, so the player stands out from
        // every floor and enemy color.
        screen.set(cx, cy, '@', c, rgb(20, 110, 130));
        screen.put(cx - 1, cy, '‹', rgb(60, 200, 220));
        screen.put(cx + 1, cy, '›', rgb(60, 200, 220));
        if !p.held.is_fists() {
            let spec = p.held.spec();
            let hand = at(p.pos + p.aim * 0.6);
            if hand != (cx, cy) {
                screen.put(hand.0, hand.1, spec.glyph, spec.color);
            }
        }
        // A faint aim dot further out.
        let sight = at(p.pos + p.aim * 2.5);
        if screen.bg(sight.0, sight.1).max_channel() < 0.9 {
            screen.put(sight.0, sight.1, '·', EMBER.scale(0.55));
        }
    } else {
        screen.put(cx, cy, '%', BLOOD);
    }

    for f in &game.fx.floaters {
        let (fx, fy) = at(f.pos);
        let fade = f.life.min(1.0);
        let x = fx - f.text.chars().count() as i32 / 2;
        screen.text(x, fy - 1, &f.text, f.color.scale(0.4 + 0.6 * fade));
    }

    hatch_arrow(screen, game, origin);
}

/// The line glyph closest to a direction.
fn beam_glyph(dir: Vec2) -> char {
    let a = dir.angle().to_degrees().rem_euclid(180.0);
    if !(22.5..157.5).contains(&a) {
        '─'
    } else if (67.5..112.5).contains(&a) {
        '│'
    } else if a < 90.0 {
        '╲'
    } else {
        '╱'
    }
}

/// Points at the open hatch when it is off screen.
fn hatch_arrow(screen: &mut Screen, game: &Game, origin: (i32, i32)) {
    if !game.hatch_open {
        return;
    }
    let (vw, vh) = game.view;
    let (hx, hy) = game.map.hatch;
    let (sx, sy) = (hx - origin.0, hy - origin.1);
    if sx >= 0 && sy >= 0 && sx < vw && sy < vh {
        return;
    }
    let dir = Vec2::new(
        (hx - origin.0 - vw / 2) as f32,
        (hy - origin.1 - vh / 2) as f32,
    );
    let glyph = match (
        (dir.x / dir.length().max(1.0) * 1.9).round() as i32,
        (dir.y / dir.length().max(1.0) * 1.9).round() as i32,
    ) {
        (0, y) if y < 0 => '▲',
        (0, _) => '▼',
        (x, 0) if x > 0 => '►',
        (_, 0) => '◄',
        (x, y) if x > 0 && y > 0 => '↘',
        (x, _) if x > 0 => '↗',
        (_, y) if y > 0 => '↙',
        _ => '↖',
    };
    let cx = sx.clamp(1, vw - 2) * TILE_COLS;
    let cy = sy.clamp(1, vh - 2) * TILE_ROWS + HUD_TOP;
    let pulse = 0.6 + 0.4 * (game.clock * 5.0).sin();
    screen.set(cx, cy, glyph, BONE, BLOOD.scale(pulse));
}

/// Screen-wide color: frozen time drains and cools the world; pain reddens
/// the edges.
fn grade(screen: &mut Screen, game: &Game) {
    let frozen = (1.0 - game.time_scale).clamp(0.0, 1.0);
    let hurt = game.fx.hurt;
    let low = if game.player.hp == 1 && game.player.alive {
        0.25 + 0.15 * (game.clock * 6.0).sin()
    } else {
        0.0
    };
    let flash = game.fx.flash;
    let (w, h) = (screen.width() as f32, screen.height() as f32);
    let cold = rgb(150, 170, 210);
    screen.grade(|x, y, c| {
        if y < HUD_TOP || y >= h as i32 - HUD_BOTTOM {
            return c;
        }
        let mut c = c.desaturate(frozen * 0.55).lerp(c.mul(cold), frozen * 0.35);
        let dx = (x as f32 / w - 0.5) * 2.0;
        let dy = (y as f32 / h - 0.5) * 2.0;
        let edge = (dx * dx + dy * dy).sqrt().clamp(0.0, 1.4) / 1.4;
        let red = (hurt * 0.8 + low) * edge * edge;
        c = c.lerp(BLOOD, red);
        // Corners sink into black.
        c = c.scale(1.0 - edge.powi(3) * 0.5);
        if flash > 0.0 {
            c = c.lerp(BONE, flash * 0.5);
        }
        c
    });
}

/// Draws the status lines and banners.
fn hud(screen: &mut Screen, game: &Game, muted: bool) {
    let w = screen.width();
    let h = screen.height();
    screen.fill(0, 0, w, 1, BLACK);
    screen.fill(0, h - 1, w, 1, BLACK);
    let mut x = 1;
    x = screen.text(x, 0, &format!("DEPTH {}", game.depth), BLOOD);
    x = screen.text(x, 0, &format!(" · {}", game.theme.name), ASH) + 2;
    for i in 0..game.player.max_hp {
        let full = i < game.player.hp;
        screen.put(
            x,
            0,
            if full { '♥' } else { '♡' },
            if full { BLOOD } else { DIM },
        );
        x += 2;
    }
    x += 1;
    let held = game.player.held;
    let spec = held.spec();
    x = screen.text(x, 0, &held.name(), held.name_color()) + 1;
    if !held.weapon.is_melee() {
        let max = spec.ammo.max(held.ammo);
        if max <= 12 {
            for i in 0..max {
                screen.put(
                    x,
                    0,
                    if i < held.ammo { '▮' } else { '▯' },
                    if i < held.ammo { spec.color } else { DIM },
                );
                x += 1;
            }
        } else {
            x = screen.text(x, 0, &format!("{}/{}", held.ammo, spec.ammo), spec.color);
        }
    }
    let score = format!("{:>8}", group(game.score));
    let combo = if game.combo >= 2 {
        format!(" ×{}", game.combo)
    } else {
        String::new()
    };
    let right = format!("{score}{combo} ");
    let rx = w - right.chars().count() as i32;
    if rx > x + 1 {
        screen.text(rx, 0, &right, BONE);
        if game.combo >= 2 {
            let cx = rx + score.chars().count() as i32;
            screen.text(cx, 0, &combo, game.combo_color());
        }
    }

    // Bottom line: the time meter, what remains, and a whisper.
    let y = h - 1;
    let mut x = screen.text(1, y, "TIME ", ASH);
    let cells = 12;
    let filled = (game.time_scale * cells as f32).round() as i32;
    for i in 0..cells {
        let on = i < filled;
        let c = if on {
            FROST.lerp(BONE, game.time_scale)
        } else {
            DIM
        };
        screen.put(x + i, y, if on { '█' } else { '░' }, c);
    }
    x += cells + 2;
    let remaining = game.enemies.len();
    x = if game.hatch_open {
        screen.text(x, y, "the hatch is open ▼", BLOOD)
    } else {
        screen.text(x, y, &format!("{remaining} remain"), ASH)
    } + 2;
    if let Some((text, life)) = &game.whisper {
        let fade = life.min(1.5) / 1.5;
        screen.text(
            x,
            y,
            &format!("… {text}"),
            rgb(150, 120, 130).scale(fade.max(0.0)),
        );
    }
    if muted {
        screen.text(w - 7, y, "muted", DIM);
    }

    if let Some(b) = &game.banner {
        let fade = b.life.clamp(0.0, 1.0);
        let cy = (h - HUD_BOTTOM) / 3;
        let title = spaced(&b.title);
        screen.text_centered(cy, &title, BLOOD.scale(0.3 + 0.7 * fade));
        screen.text_centered(cy + 1, &b.subtitle, ASH.scale(fade));
    }
}

/// "DEPTH 3" → "D E P T H   3".
fn spaced(text: &str) -> String {
    let mut s = String::new();
    for (i, ch) in text.chars().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        s.push(ch);
    }
    s
}

/// 1234567 → "1,234,567".
pub fn group(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_thousands() {
        assert_eq!(group(0), "0");
        assert_eq!(group(1234), "1,234");
        assert_eq!(group(1_234_567), "1,234,567");
    }

    #[test]
    fn draws_every_phase_without_panicking() {
        let mut game = Game::new(9, crate::save::Record::default());
        let mut screen = Screen::new(true);
        screen.resize(100, 32);
        draw(&mut screen, &mut game, false);
        game.start_run();
        for phase in [Phase::Playing, Phase::Paused, Phase::Choosing, Phase::Dead] {
            game.phase = phase;
            game.offer = game
                .perks
                .offer(&mut crate::rng::Rng::new(1), 3, game.depth);
            draw(&mut screen, &mut game, true);
        }
        screen.resize(20, 10);
        draw(&mut screen, &mut game, false);
    }
}
