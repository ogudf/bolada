//! Desenho: tudo vetorial, com brilho neon.
use crate::game::*;
use crate::base::*;
use crate::gfx::*;
use std::f32::consts::TAU;

fn alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

fn glow(p: Vec2, r: f32, c: Color) {
    draw_circle(p.x, p.y, r * 1.9, alpha(c, 0.07));
    draw_circle(p.x, p.y, r * 1.4, alpha(c, 0.14));
    draw_circle(p.x, p.y, r, c);
}

fn centered(text: &str, x: f32, y: f32, size: f32, color: Color) {
    let m = measure_text(text, size);
    let x = x - m.width / 2.0;
    draw_text(text, x + 2.0, y + 3.0, size, alpha(BLACK, color.a * 0.7));
    draw_text(text, x, y, size, color);
}

pub fn arena(g: &Game) {
    draw_rectangle(0.0, 0.0, W, H, Color::new(0.05, 0.04, 0.10, 1.0));
    // A grade acende com o combo.
    let heat = (g.combo as f32 / 40.0).min(1.0);
    let line = Color::new(0.25 + heat * 0.6, 0.22, 0.55 - heat * 0.25, 0.22 + heat * 0.15);
    let mut x = 0.0;
    while x <= W {
        draw_line(x, 0.0, x, H, 1.0, line);
        x += 64.0;
    }
    let mut y = 8.0;
    while y <= H {
        draw_line(0.0, y, W, y, 1.0, line);
        y += 64.0;
    }
    draw_rectangle_lines(0.0, 0.0, W, H, 6.0, alpha(line, 0.9));
}

fn enemy(e: &Enemy, player: Vec2, time: f32) {
    let c = e.kind.color();
    if e.spawn > 0.0 {
        // Aviso de onde vai aparecer.
        let t = (e.spawn / 0.8).min(1.0);
        draw_circle_lines(e.pos.x, e.pos.y, e.r * (1.0 + t * 1.5), 2.0, alpha(c, 1.0 - t * 0.6));
        return;
    }
    let body = if e.flash > 0.0 { WHITE } else { c };
    let look = (player - e.pos).normalize_or_zero();
    let wobble = 1.0 + (time * 9.0 + e.pos.x * 0.05).sin() * 0.06;
    let r = e.r * wobble;
    let (sides, rot) = match e.kind {
        Kind::Dasher => (3, look.y.atan2(look.x).to_degrees()),
        Kind::Shooter => (5, time * 60.0),
        Kind::Splitter | Kind::Mini => (6, -time * 40.0),
        Kind::Tank => (4, 45.0),
        Kind::Boss => (8, time * 25.0),
        _ => (24, 0.0),
    };
    draw_circle(e.pos.x, e.pos.y, r * 1.7, alpha(c, 0.10));
    draw_poly(e.pos.x, e.pos.y, sides, r * 1.12, rot, body);
    draw_poly_lines(e.pos.x, e.pos.y, sides, r * 1.12, rot, 3.0, alpha(WHITE, 0.5));
    if e.kind == Kind::Bomber && (time * 8.0).sin() > 0.0 {
        draw_circle(e.pos.x, e.pos.y, r * 0.5, RED);
    }
    if e.kind == Kind::Dasher && e.timer > 0.0 && e.timer < 0.5 {
        let end = e.pos + look * 220.0;
        draw_line(e.pos.x, e.pos.y, end.x, end.y, 3.0, alpha(c, 0.6));
    }
    // Olhinhos.
    let side = vec2(-look.y, look.x) * r * 0.33;
    for s in [side, -side] {
        let eye = e.pos + look * r * 0.3 + s;
        draw_circle(eye.x, eye.y, r * 0.22, WHITE);
        draw_circle(eye.x + look.x * r * 0.08, eye.y + look.y * r * 0.08, r * 0.11, BLACK);
    }
    if e.kind == Kind::Boss || (e.kind == Kind::Tank && e.hp < e.max_hp) {
        let w = e.r * 2.0;
        let (x, y) = (e.pos.x - e.r, e.pos.y - e.r - 20.0);
        draw_rectangle(x, y, w, 7.0, alpha(BLACK, 0.7));
        draw_rectangle(x, y, w * (e.hp / e.max_hp).max(0.0), 7.0, c);
    }
}

pub fn world(g: &Game, mouse: Vec2) {
    for r in &g.rings {
        let t = r.2 / 0.35;
        draw_circle_lines(r.0.x, r.0.y, r.1 * (1.0 - t * t), 10.0 * t, alpha(ORANGE, t));
        draw_circle(r.0.x, r.0.y, r.1 * (1.0 - t), alpha(ORANGE, t * 0.25));
    }
    for c in &g.corpses {
        draw_poly(c.pos.x, c.pos.y, 5, c.r, c.life * 900.0, alpha(c.color, c.life / 0.6));
    }
    for p in &g.particles {
        let t = p.life / p.max;
        draw_circle(p.pos.x, p.pos.y, p.size * t, alpha(p.color, t));
    }
    for h in &g.hearts {
        if h.1 > 2.0 || (h.1 * 8.0).sin() > 0.0 {
            heart(h.0, 1.2 + (g.time * 6.0).sin() * 0.15, PINK);
        }
    }
    for e in &g.enemies {
        enemy(e, g.pos, g.time);
    }
    for b in &g.bullets {
        glow(b.0, 7.0, if b.2 { SKYBLUE } else { Color::new(1.0, 0.4, 0.9, 1.0) });
    }

    // Correntes e bolas.
    for b in &g.balls {
        let speed = b.vel.length();
        let hot = speed >= HURT_SPEED;
        let color = if speed > 1300.0 {
            Color::new(1.0, 0.95, 0.6, 1.0)
        } else if hot {
            Color::new(1.0, 0.6, 0.15, 1.0)
        } else {
            Color::new(0.55, 0.58, 0.68, 1.0)
        };
        if hot {
            for (i, p) in b.trail.iter().enumerate() {
                let t = i as f32 / b.trail.len() as f32;
                draw_circle(p.x, p.y, g.ball_r * t, alpha(color, t * 0.28));
            }
        }
        let links = (b.pos.distance(g.pos) / 14.0) as i32;
        for i in 1..links {
            let p = g.pos.lerp(b.pos, i as f32 / links as f32);
            draw_circle_lines(p.x, p.y, 4.0, 2.0, Color::new(0.75, 0.75, 0.85, 0.8));
        }
        for i in 0..8 {
            let a = i as f32 * TAU / 8.0 + b.pos.x * 0.02 + b.pos.y * 0.015;
            let tip = b.pos + Vec2::from_angle(a) * g.ball_r * 1.35;
            let l = b.pos + Vec2::from_angle(a - 0.25) * g.ball_r * 0.9;
            let r = b.pos + Vec2::from_angle(a + 0.25) * g.ball_r * 0.9;
            draw_triangle(tip, l, r, color);
        }
        glow(b.pos, g.ball_r, color);
        draw_circle(b.pos.x - g.ball_r * 0.3, b.pos.y - g.ball_r * 0.3, g.ball_r * 0.25, alpha(WHITE, 0.6));
    }

    if !g.over {
        if g.charge > 0.0 {
            let t = (g.charge / 0.8).min(1.0);
            let dir = (mouse - g.pos).normalize_or_zero();
            let mut d = 70.0;
            while d < 120.0 + t * 260.0 {
                let p = g.pos + dir * d;
                draw_circle(p.x, p.y, 4.0, alpha(if t >= 1.0 { GOLD } else { WHITE }, 0.7));
                d += 24.0;
            }
        }
        let blink = g.invuln > 0.0 && (g.time * 25.0).sin() > 0.0;
        if !blink {
            glow(g.pos, PLAYER_R, SKYBLUE);
            let look = (mouse - g.pos).normalize_or_zero();
            let side = vec2(-look.y, look.x) * 5.0;
            for s in [side, -side] {
                let eye = g.pos + look * 5.0 + s;
                draw_circle(eye.x, eye.y, 4.0, WHITE);
                draw_circle(eye.x + look.x * 1.5, eye.y + look.y * 1.5, 2.0, BLACK);
            }
        }
        // Recarga do dash.
        if g.dash_cd > 0.0 {
            let w = 30.0 * (1.0 - g.dash_cd / g.dash_delay);
            draw_rectangle(g.pos.x - 15.0, g.pos.y + 22.0, w, 4.0, SKYBLUE);
        }
    }

    for l in &g.labels {
        let pop = 1.0 + (l.life - 0.75).max(0.0) * 3.0;
        centered(&l.text, l.pos.x, l.pos.y, (l.size * pop).round(), alpha(l.color, (l.life * 3.0).min(1.0)));
    }
}

fn heart(p: Vec2, s: f32, c: Color) {
    draw_circle(p.x - 6.0 * s, p.y - 3.0 * s, 7.0 * s, c);
    draw_circle(p.x + 6.0 * s, p.y - 3.0 * s, 7.0 * s, c);
    draw_triangle(p + vec2(-12.6, 0.0) * s, p + vec2(12.6, 0.0) * s, p + vec2(0.0, 13.0) * s, c);
}

pub fn hud(g: &Game, record: u32) {
    for i in 0..g.max_hp {
        let c = if i < g.hp { PINK } else { Color::new(0.3, 0.25, 0.35, 1.0) };
        heart(vec2(32.0 + i as f32 * 34.0, 30.0), 1.0, c);
    }
    centered(&format!("ONDA {}", g.wave), W / 2.0, 38.0, 34.0, LIGHTGRAY);
    let score = format!("{}", g.score);
    let m = measure_text(&score, 46.0);
    draw_text(&score, W - m.width - 20.0, 40.0, 46.0, WHITE);
    let best = format!("recorde {}", record.max(g.score));
    let m = measure_text(&best, 22.0);
    draw_text(&best, W - m.width - 20.0, 62.0, 22.0, GRAY);
    if g.combo >= 2 {
        let text = format!("COMBO {}  x{}", g.combo, g.multiplier());
        centered(&text, W / 2.0, H - 34.0, 36.0, GOLD);
        draw_rectangle(W / 2.0 - 90.0, H - 22.0, 180.0 * (g.combo_time / 2.8).clamp(0.0, 1.0), 6.0, GOLD);
    }
    if g.banner > 0.0 && g.choices.is_empty() {
        let a = g.banner.min(1.0);
        let boss = g.wave % 5 == 0;
        let text = if boss { "CHEFÃO!".to_string() } else { format!("ONDA {}", g.wave) };
        centered(&text, W / 2.0, 200.0, 90.0, alpha(if boss { RED } else { WHITE }, a));
        if g.wave == 1 {
            centered("Corra em círculos para girar a bola. Rápida, ela esmaga!", W / 2.0, 250.0, 30.0, alpha(LIGHTGRAY, a));
        }
    }
}

fn dim() {
    draw_rectangle(0.0, 0.0, W, H, Color::new(0.0, 0.0, 0.05, 0.72));
}

pub fn title(record: u32, t: f32, backend: &str) {
    draw_text(&format!("v{} · {backend}", env!("CARGO_PKG_VERSION")), 14.0, H - 14.0, 18.0, GRAY);
    let center = vec2(W / 2.0, 190.0);
    let ball = center + vec2((t * 2.2).cos() * 390.0, (t * 2.2).sin() * 110.0);
    for i in 1..30 {
        let p = center.lerp(ball, i as f32 / 30.0);
        draw_circle_lines(p.x, p.y, 4.0, 2.0, alpha(LIGHTGRAY, 0.45));
    }
    glow(ball, 26.0, ORANGE);
    centered("BOLADA", W / 2.0, 230.0, 150.0, GOLD);
    centered("Uma bola, uma corrente e muita gente no caminho.", W / 2.0, 290.0, 30.0, LIGHTGRAY);
    let lines = [
        "WASD / setas ....... mover (gire para dar velocidade à bola)",
        "Segurar clique / J ... rodar a bola; solte para ARREMESSAR na mira",
        "Espaço / Shift / clique direito ... dash (invencível)",
        "ESC pausa    M som    F tela cheia",
    ];
    for (i, l) in lines.iter().enumerate() {
        centered(l, W / 2.0, 400.0 + i as f32 * 38.0, 28.0, WHITE);
    }
    centered("CLIQUE ou ENTER para jogar", W / 2.0, 615.0, 42.0, alpha(SKYBLUE, 0.6 + (t * 4.0).sin() * 0.4));
    if record > 0 {
        centered(&format!("Recorde: {record}"), W / 2.0, 670.0, 28.0, GOLD);
    }
}

pub fn pause() {
    dim();
    centered("PAUSADO", W / 2.0, H / 2.0 - 20.0, 80.0, WHITE);
    centered("ESC continua   Q volta ao menu", W / 2.0, H / 2.0 + 40.0, 30.0, LIGHTGRAY);
}

pub fn card_rect(i: usize) -> Rect {
    Rect::new(150.0 + i as f32 * 340.0, 260.0, 300.0, 220.0)
}

pub fn upgrades(g: &Game, mouse: Vec2) {
    dim();
    centered("ONDA LIMPA!", W / 2.0, 150.0, 70.0, GOLD);
    centered("Escolha uma melhoria (clique ou 1, 2, 3)", W / 2.0, 200.0, 30.0, LIGHTGRAY);
    for (i, u) in g.choices.iter().enumerate() {
        let mut r = card_rect(i);
        let hover = r.contains(mouse);
        if hover {
            r.y -= 10.0;
        }
        let (name, desc) = u.info();
        draw_rectangle(r.x, r.y, r.w, r.h, if hover { Color::new(0.22, 0.17, 0.40, 1.0) } else { Color::new(0.12, 0.10, 0.22, 1.0) });
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 5.0, if hover { GOLD } else { SKYBLUE });
        let cx = r.x + r.w / 2.0;
        centered(&format!("{}", i + 1), cx, r.y + 55.0, 50.0, GRAY);
        centered(name, cx, r.y + 120.0, 36.0, WHITE);
        centered(desc, cx, r.y + 170.0, 20.0, LIGHTGRAY);
    }
}

pub fn game_over(g: &Game, new_record: bool) {
    dim();
    centered("FIM DE JOGO", W / 2.0, 250.0, 100.0, RED);
    centered(&format!("{} pontos", g.score), W / 2.0, 340.0, 60.0, WHITE);
    centered(&format!("Onda {}   Maior combo {}", g.wave, g.best_combo), W / 2.0, 395.0, 32.0, LIGHTGRAY);
    if new_record {
        centered("NOVO RECORDE!", W / 2.0, 455.0, 48.0, GOLD);
    }
    centered("ENTER ou R: mais uma!   ESC: pausa/menu", W / 2.0, 540.0, 34.0, SKYBLUE);
}
