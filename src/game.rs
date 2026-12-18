//! Simulação do jogo. Não desenha nem toca som: emite eventos, para poder ser testada sem janela.
use crate::audio::Sfx;
use crate::base::*;
use std::f32::consts::TAU;

pub const W: f32 = 1280.0;
pub const H: f32 = 720.0;
pub const DT: f32 = 1.0 / 120.0;
pub const PLAYER_R: f32 = 14.0;
/// Velocidade mínima da bola para machucar.
pub const HURT_SPEED: f32 = 320.0;

#[derive(Default, Clone, Copy)]
pub struct Input {
    pub dir: Vec2,
    pub aim: Vec2,
    pub reel: bool,
    pub dash: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Chaser,
    Dasher,
    Shooter,
    Splitter,
    Mini,
    Tank,
    Bomber,
    Boss,
}

impl Kind {
    /// (raio, vida, velocidade, pontos)
    fn stats(self) -> (f32, f32, f32, u32) {
        match self {
            Kind::Chaser => (15.0, 1.0, 105.0, 10),
            Kind::Dasher => (14.0, 2.0, 80.0, 25),
            Kind::Shooter => (17.0, 2.0, 75.0, 30),
            Kind::Splitter => (22.0, 3.0, 70.0, 30),
            Kind::Mini => (10.0, 0.5, 160.0, 8),
            Kind::Tank => (30.0, 9.0, 48.0, 80),
            Kind::Bomber => (18.0, 1.5, 95.0, 35),
            Kind::Boss => (62.0, 60.0, 55.0, 1000),
        }
    }
    pub fn color(self) -> Color {
        match self {
            Kind::Chaser => Color::new(1.0, 0.30, 0.40, 1.0),
            Kind::Dasher => Color::new(1.0, 0.62, 0.12, 1.0),
            Kind::Shooter => Color::new(0.72, 0.42, 1.0, 1.0),
            Kind::Splitter | Kind::Mini => Color::new(0.35, 0.95, 0.45, 1.0),
            Kind::Tank => Color::new(0.45, 0.62, 0.85, 1.0),
            Kind::Bomber => Color::new(1.0, 0.92, 0.25, 1.0),
            Kind::Boss => Color::new(1.0, 0.18, 0.72, 1.0),
        }
    }
}

pub struct Enemy {
    pub kind: Kind,
    pub pos: Vec2,
    pub vel: Vec2,
    pub hp: f32,
    pub max_hp: f32,
    pub r: f32,
    /// Relógio do comportamento (investida, tiro).
    pub timer: f32,
    pub flash: f32,
    pub immune: f32,
    pub spawn: f32,
}

/// Inimigo morto voando: atropela os outros.
pub struct Corpse {
    pub pos: Vec2,
    pub vel: Vec2,
    pub r: f32,
    pub color: Color,
    pub life: f32,
}

pub struct Particle {
    pub pos: Vec2,
    pub vel: Vec2,
    pub life: f32,
    pub max: f32,
    pub size: f32,
    pub color: Color,
}

pub struct Label {
    pub pos: Vec2,
    pub text: String,
    pub life: f32,
    pub size: f32,
    pub color: Color,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Upgrade {
    BigBall,
    Heavy,
    LongChain,
    Speed,
    Dash,
    Heart,
    Spikes,
    Twin,
    Blast,
}
const UPGRADES: [Upgrade; 9] = [
    Upgrade::BigBall,
    Upgrade::Heavy,
    Upgrade::LongChain,
    Upgrade::Speed,
    Upgrade::Dash,
    Upgrade::Heart,
    Upgrade::Spikes,
    Upgrade::Twin,
    Upgrade::Blast,
];

impl Upgrade {
    pub fn info(self) -> (&'static str, &'static str) {
        match self {
            Upgrade::BigBall => ("BOLÃO", "A bola fica maior"),
            Upgrade::Heavy => ("CHUMBO", "+35% de dano"),
            Upgrade::LongChain => ("CORRENTÃO", "Corrente mais longa"),
            Upgrade::Speed => ("TÊNIS NOVO", "Você corre mais"),
            Upgrade::Dash => ("REFLEXO", "Dash recarrega mais rápido"),
            Upgrade::Heart => ("CORAÇÃO", "+1 vida máxima e cura total"),
            Upgrade::Spikes => ("CAMINHO DE FOGO", "Seu dash queima inimigos"),
            Upgrade::Twin => ("BOLA GÊMEA", "Mais uma bola na corrente!"),
            Upgrade::Blast => ("DINAMITE", "Chance de explodir ao matar"),
        }
    }
}

pub struct Ball {
    pub pos: Vec2,
    pub vel: Vec2,
    pub trail: Vec<Vec2>,
}

pub struct Game {
    pub pos: Vec2,
    pub vel: Vec2,
    pub hp: i32,
    pub max_hp: i32,
    pub invuln: f32,
    pub dash_cd: f32,
    pub dash_time: f32,
    pub charge: f32,
    pub balls: Vec<Ball>,
    pub enemies: Vec<Enemy>,
    pub corpses: Vec<Corpse>,
    /// (posição, velocidade, rebatida pela bola)
    pub bullets: Vec<(Vec2, Vec2, bool)>,
    pub hearts: Vec<(Vec2, f32)>,
    pub particles: Vec<Particle>,
    pub labels: Vec<Label>,
    pub rings: Vec<(Vec2, f32, f32)>,
    pub ball_r: f32,
    pub damage: f32,
    pub chain: f32,
    pub speed: f32,
    pub dash_delay: f32,
    pub fire_dash: bool,
    pub blast: f32,
    pub score: u32,
    pub combo: u32,
    pub best_combo: u32,
    pub combo_time: f32,
    pub wave: u32,
    queue: Vec<Kind>,
    spawn_timer: f32,
    clear_timer: f32,
    pub banner: f32,
    pub shake: f32,
    pub freeze: f32,
    pub choices: Vec<Upgrade>,
    pub over: bool,
    pub sounds: Vec<Sfx>,
    pub time: f32,
}

fn rand_dir() -> Vec2 {
    let a = gen_range(0.0, TAU);
    vec2(a.cos(), a.sin())
}

impl Game {
    pub fn new() -> Game {
        let pos = vec2(W / 2.0, H / 2.0);
        let mut g = Game {
            pos,
            vel: Vec2::ZERO,
            hp: 5,
            max_hp: 5,
            invuln: 1.0,
            dash_cd: 0.0,
            dash_time: 0.0,
            charge: 0.0,
            balls: vec![Ball { pos: pos + vec2(100.0, 0.0), vel: Vec2::ZERO, trail: Vec::new() }],
            enemies: Vec::new(),
            corpses: Vec::new(),
            bullets: Vec::new(),
            hearts: Vec::new(),
            particles: Vec::new(),
            labels: Vec::new(),
            rings: Vec::new(),
            ball_r: 22.0,
            damage: 1.0,
            chain: 120.0,
            speed: 330.0,
            dash_delay: 1.3,
            fire_dash: false,
            blast: 0.0,
            score: 0,
            combo: 0,
            best_combo: 0,
            combo_time: 0.0,
            wave: 0,
            queue: Vec::new(),
            spawn_timer: 0.0,
            clear_timer: 0.0,
            banner: 0.0,
            shake: 0.0,
            freeze: 0.0,
            choices: Vec::new(),
            over: false,
            sounds: Vec::new(),
            time: 0.0,
        };
        g.next_wave();
        g
    }

    pub fn multiplier(&self) -> u32 {
        1 + (self.combo / 5).min(9)
    }

    fn next_wave(&mut self) {
        self.wave += 1;
        self.banner = 2.0;
        self.clear_timer = 0.0;
        self.sounds.push(Sfx::Wave);
        let w = self.wave;
        self.queue.clear();
        if w % 5 == 0 {
            for _ in 0..w / 5 {
                self.queue.push(Kind::Boss);
            }
            for _ in 0..w {
                self.queue.push(Kind::Chaser);
            }
        } else {
            for i in 0..6 + w * 3 {
                let roll = gen_range(0, 100);
                self.queue.push(match roll {
                    0..=13 if w >= 2 => Kind::Dasher,
                    14..=25 if w >= 3 => Kind::Shooter,
                    26..=37 if w >= 4 => Kind::Splitter,
                    38..=47 if w >= 6 => Kind::Bomber,
                    48..=54 if w >= 7 => Kind::Tank,
                    _ if i % 9 == 8 && w >= 3 => Kind::Bomber,
                    _ => Kind::Chaser,
                });
            }
        }
        // `pop` tira do fim: o chefe entra primeiro.
        self.queue.reverse();
        self.spawn_timer = 0.3;
    }

    pub fn choose(&mut self, i: usize) {
        let Some(&u) = self.choices.get(i) else { return };
        match u {
            Upgrade::BigBall => self.ball_r += 6.0,
            Upgrade::Heavy => self.damage *= 1.35,
            Upgrade::LongChain => self.chain += 35.0,
            Upgrade::Speed => self.speed += 40.0,
            Upgrade::Dash => self.dash_delay *= 0.72,
            Upgrade::Heart => {
                self.max_hp += 1;
                self.hp = self.max_hp;
            }
            Upgrade::Spikes => self.fire_dash = true,
            Upgrade::Twin => self.balls.push(Ball { pos: self.pos, vel: rand_dir() * 700.0, trail: Vec::new() }),
            Upgrade::Blast => self.blast += 0.18,
        }
        self.choices.clear();
        self.invuln = 1.5;
        self.sounds.push(Sfx::Pick);
        self.next_wave();
    }

    fn offer(&mut self) {
        let mut pool: Vec<Upgrade> = UPGRADES
            .iter()
            .copied()
            .filter(|&u| match u {
                Upgrade::Spikes => !self.fire_dash,
                Upgrade::Twin => self.balls.len() < 3,
                Upgrade::BigBall => self.ball_r < 46.0,
                _ => true,
            })
            .collect();
        while self.choices.len() < 3 && !pool.is_empty() {
            let i = gen_range(0, pool.len());
            self.choices.push(pool.swap_remove(i));
        }
    }

    pub fn burst(&mut self, pos: Vec2, color: Color, n: usize, speed: f32) {
        for _ in 0..n {
            if self.particles.len() > 1500 {
                break;
            }
            let life = gen_range(0.2, 0.65);
            self.particles.push(Particle {
                pos,
                vel: rand_dir() * gen_range(speed * 0.2, speed),
                life,
                max: life,
                size: gen_range(2.0, 6.0),
                color,
            });
        }
    }

    fn label(&mut self, pos: Vec2, text: String, size: f32, color: Color) {
        self.labels.push(Label { pos, text, life: 0.9, size, color });
    }

    fn spawn(&mut self, kind: Kind, pos: Vec2, delay: f32) {
        let (r, hp, _, _) = kind.stats();
        let hp = if kind == Kind::Boss { hp * (self.wave as f32 / 5.0) } else { hp * (1.0 + self.wave as f32 * 0.04) };
        self.enemies.push(Enemy {
            kind,
            pos,
            vel: Vec2::ZERO,
            hp,
            max_hp: hp,
            r,
            timer: gen_range(1.0, 2.5),
            flash: 0.0,
            immune: 0.0,
            spawn: delay,
        });
    }

    fn spawn_point(&self) -> Vec2 {
        let mut p = Vec2::ZERO;
        for _ in 0..20 {
            p = vec2(gen_range(60.0, W - 60.0), gen_range(90.0, H - 60.0));
            if p.distance(self.pos) > 320.0 {
                break;
            }
        }
        p
    }

    fn hurt_player(&mut self) {
        if self.invuln > 0.0 || self.dash_time > 0.0 || self.over {
            return;
        }
        self.hp -= 1;
        self.invuln = 1.3;
        self.combo = 0;
        self.shake = 18.0;
        self.freeze = 0.12;
        self.sounds.push(Sfx::Hurt);
        self.burst(self.pos, WHITE, 30, 450.0);
        if self.hp <= 0 {
            self.over = true;
            self.burst(self.pos, SKYBLUE, 150, 700.0);
        }
    }

    pub fn explode(&mut self, pos: Vec2, radius: f32, hurts_player: bool) {
        self.sounds.push(Sfx::Boom);
        self.shake = self.shake.max(14.0);
        self.rings.push((pos, radius, 0.35));
        self.burst(pos, ORANGE, 45, 600.0);
        for e in &mut self.enemies {
            if e.spawn <= 0.0 && e.pos.distance(pos) < radius + e.r {
                e.hp -= 3.0;
                e.flash = 0.12;
                e.vel += (e.pos - pos).normalize_or_zero() * 500.0;
            }
        }
        if hurts_player && self.pos.distance(pos) < radius {
            self.hurt_player();
        }
    }

    fn kill(&mut self, e: Enemy, impulse: Vec2) {
        self.combo += 1;
        self.best_combo = self.best_combo.max(self.combo);
        self.combo_time = 2.8;
        let points = e.kind.stats().3 * self.multiplier();
        self.score += points;
        self.label(e.pos, format!("+{points}"), 22.0 + self.multiplier() as f32 * 2.0, e.kind.color());
        let cheer = match self.combo {
            5 => Some("BOA!"),
            10 => Some("ARRASOU!"),
            20 => Some("DEMOLIÇÃO!"),
            35 => Some("INSANO!!"),
            50 => Some("LENDÁRIO!!!"),
            _ => None,
        };
        if let Some(c) = cheer {
            self.label(self.pos - vec2(0.0, 45.0), c.to_string(), 52.0, GOLD);
            self.sounds.push(Sfx::Pick);
        }
        self.sounds.push(Sfx::Kill);
        self.burst(e.pos, e.kind.color(), 14 + e.r as usize, 420.0);
        self.shake = self.shake.max(3.0 + e.r * 0.2);
        self.freeze = self.freeze.max(if e.r > 25.0 { 0.09 } else { 0.035 });
        self.corpses.push(Corpse {
            pos: e.pos,
            vel: impulse.clamp_length_max(1300.0),
            r: e.r * 0.8,
            color: e.kind.color(),
            life: 0.6,
        });
        if gen_range(0.0, 1.0) < 0.025 && self.hp < self.max_hp {
            self.hearts.push((e.pos, 8.0));
        }
        match e.kind {
            Kind::Splitter => {
                for i in 0..3 {
                    let d = Vec2::from_angle(i as f32 * TAU / 3.0);
                    self.spawn(Kind::Mini, e.pos + d * 30.0, 0.25);
                }
            }
            Kind::Bomber => self.explode(e.pos, 130.0, true),
            Kind::Boss => {
                self.explode(e.pos, 260.0, false);
                self.hearts.push((e.pos, 12.0));
                self.freeze = 0.35;
                self.shake = 30.0;
            }
            _ => {
                if gen_range(0.0, 1.0) < self.blast {
                    self.explode(e.pos, 100.0, false);
                }
            }
        }
    }

    pub fn update(&mut self, input: Input) {
        self.sounds.clear();
        if !self.choices.is_empty() {
            return;
        }
        if self.freeze > 0.0 {
            self.freeze -= DT;
            return;
        }
        self.time += DT;
        self.effects();
        if self.over {
            return;
        }
        self.move_player(input);
        self.move_balls(input);
        self.run_waves();
        self.move_enemies();
        self.collide();

        // Mortes (explosões podem matar mais gente, por isso o laço).
        while let Some(i) = self.enemies.iter().position(|e| e.hp <= 0.0) {
            let e = self.enemies.swap_remove(i);
            let v = e.vel * 1.6;
            self.kill(e, v);
        }

        if self.queue.is_empty() && self.enemies.is_empty() && !self.over {
            self.clear_timer += DT;
            if self.clear_timer > 1.2 {
                self.bullets.clear();
                self.offer();
            }
        }
    }

    fn effects(&mut self) {
        self.shake *= 0.93;
        self.banner -= DT;
        for p in &mut self.particles {
            p.pos += p.vel * DT;
            p.vel *= 0.96;
            p.life -= DT;
        }
        self.particles.retain(|p| p.life > 0.0);
        for l in &mut self.labels {
            l.pos.y -= 45.0 * DT;
            l.life -= DT;
        }
        self.labels.retain(|l| l.life > 0.0);
        for r in &mut self.rings {
            r.2 -= DT;
        }
        self.rings.retain(|r| r.2 > 0.0);
    }

    fn move_player(&mut self, input: Input) {
        self.invuln -= DT;
        self.dash_cd -= DT;
        self.combo_time -= DT;
        if self.combo_time <= 0.0 {
            self.combo = 0;
        }
        let dir = input.dir.normalize_or_zero();
        if input.dash && self.dash_cd <= 0.0 {
            let d = if dir != Vec2::ZERO { dir } else { (input.aim - self.pos).normalize_or_zero() };
            self.vel = d * 1100.0;
            self.dash_time = 0.17;
            self.dash_cd = self.dash_delay;
            self.sounds.push(Sfx::Dash);
        }
        if self.dash_time > 0.0 {
            self.dash_time -= DT;
            self.burst(self.pos, if self.fire_dash { ORANGE } else { SKYBLUE }, 2, 90.0);
            if self.fire_dash {
                let p = self.pos;
                for e in &mut self.enemies {
                    if e.spawn <= 0.0 && e.immune <= 0.0 && e.pos.distance(p) < e.r + 45.0 {
                        e.hp -= 2.0;
                        e.immune = 0.25;
                        e.flash = 0.12;
                    }
                }
            }
        } else {
            // Carregando o arremesso você anda mais devagar.
            let max = if input.reel { self.speed * 0.6 } else { self.speed };
            self.vel = self.vel.lerp(dir * max, 0.14);
        }
        self.pos += self.vel * DT;
        self.pos = self.pos.clamp(vec2(PLAYER_R, PLAYER_R), vec2(W - PLAYER_R, H - PLAYER_R));
    }

    fn move_balls(&mut self, input: Input) {
        let release = !input.reel && self.charge > 0.15;
        if release {
            let dir = (input.aim - self.pos).normalize_or_zero();
            let power = 900.0 + 1100.0 * self.charge.min(0.8) / 0.8;
            for (i, b) in self.balls.iter_mut().enumerate() {
                // Bolas extras saem em leque.
                let spread = [0.0, 0.3, -0.3][i % 3];
                b.vel = Vec2::from_angle(spread).rotate(dir) * power;
            }
            self.sounds.push(Sfx::Fling);
            self.shake = self.shake.max(7.0);
        }
        self.charge = if input.reel { self.charge + DT } else { 0.0 };

        let count = self.balls.len();
        for i in 0..count {
            let other: Vec<Vec2> = self.balls.iter().map(|b| b.pos).collect();
            let (pos, chain, r, time) = (self.pos, self.chain, self.ball_r, self.time);
            let b = &mut self.balls[i];
            let d = b.pos - pos;
            let dist = d.length();
            let n = d.normalize_or_zero();
            if input.reel {
                // Gira a bola em volta do jogador, cada vez mais rápido.
                let a = time * (9.0 + self.charge.min(0.8) * 14.0) + i as f32 * TAU / count as f32;
                let target = pos + Vec2::from_angle(a) * 52.0;
                let next = b.pos.lerp(target, 0.25);
                b.vel = (next - b.pos) / DT;
                b.vel = b.vel.clamp_length_max(1100.0);
                b.pos = next;
            } else {
                // Elástico: só puxa quando a corrente estica.
                if dist > chain {
                    b.vel -= n * (dist - chain) * 55.0 * DT;
                    // Estabiliza a órbita sem matar o giro.
                    b.vel -= n * b.vel.dot(n).max(0.0) * 1.6 * DT;
                }
                for (j, &o) in other.iter().enumerate() {
                    let sep = b.pos - o;
                    if i != j && sep.length() < r * 2.6 {
                        b.vel += sep.normalize_or_zero() * 900.0 * DT;
                    }
                }
                b.vel *= 1.0 - 0.55 * DT;
                b.vel = b.vel.clamp_length_max(2100.0);
                b.pos += b.vel * DT;
            }
            let mut bounced = false;
            if b.pos.x < r || b.pos.x > W - r {
                bounced = b.vel.x.abs() > 600.0;
                b.vel.x *= -0.8;
            }
            if b.pos.y < r || b.pos.y > H - r {
                bounced |= b.vel.y.abs() > 600.0;
                b.vel.y *= -0.8;
            }
            b.pos = b.pos.clamp(vec2(r, r), vec2(W - r, H - r));
            b.trail.push(b.pos);
            if b.trail.len() > 18 {
                b.trail.remove(0);
            }
            if bounced {
                let p = b.pos;
                self.shake = self.shake.max(4.0);
                self.sounds.push(Sfx::Clank);
                self.burst(p, LIGHTGRAY, 8, 250.0);
            }
        }
    }

    fn run_waves(&mut self) {
        self.spawn_timer -= DT;
        let cap = 14 + self.wave as usize * 2;
        if self.spawn_timer <= 0.0 && self.enemies.len() < cap {
            if let Some(kind) = self.queue.pop() {
                let p = self.spawn_point();
                self.spawn(kind, p, 0.8);
                // Vem em grupos.
                let group = self.queue.len() % 4 != 0;
                self.spawn_timer = if group { 0.12 } else { (1.6 - self.wave as f32 * 0.06).max(0.6) };
            }
        }
    }

    fn move_enemies(&mut self) {
        let target = self.pos;
        let haste = 1.0 + (self.wave as f32 * 0.025).min(0.5);
        let mut shots = Vec::new();
        let mut summons = Vec::new();
        for e in &mut self.enemies {
            e.flash -= DT;
            e.immune -= DT;
            if e.spawn > 0.0 {
                e.spawn -= DT;
                continue;
            }
            e.timer -= DT;
            let to = (target - e.pos).normalize_or_zero();
            let dist = target.distance(e.pos);
            let speed = e.kind.stats().2 * haste;
            let mut wish = to * speed;
            match e.kind {
                Kind::Dasher => {
                    if e.timer < -0.35 {
                        e.timer = gen_range(1.8, 2.8);
                    } else if e.timer < 0.0 {
                        wish = e.vel; // investida em linha reta
                        if wish.length() < 400.0 {
                            wish = to * 650.0;
                            e.vel = wish;
                        }
                    } else if e.timer < 0.5 {
                        wish = Vec2::ZERO; // aviso
                    }
                }
                Kind::Shooter => {
                    if dist < 260.0 {
                        wish = -to * speed;
                    } else if dist < 380.0 {
                        wish = vec2(-to.y, to.x) * speed;
                    }
                    if e.timer <= 0.0 {
                        e.timer = 2.4;
                        shots.push((e.pos, to * 250.0));
                    }
                }
                Kind::Boss => {
                    if e.timer <= 0.0 {
                        e.timer = 3.0;
                        let offset = gen_range(0.0, 1.0);
                        for i in 0..16 {
                            shots.push((e.pos, Vec2::from_angle((i as f32 + offset) * TAU / 16.0) * 210.0));
                        }
                        summons.push(e.pos);
                    }
                }
                _ => {}
            }
            e.vel = e.vel.lerp(wish, 0.06);
            e.pos += e.vel * DT;
            e.pos = e.pos.clamp(vec2(e.r, e.r), vec2(W - e.r, H - e.r));
        }
        for (p, v) in shots {
            self.bullets.push((p, v, false));
        }
        for p in summons {
            if self.enemies.len() < 30 {
                self.spawn(Kind::Mini, p, 0.3);
            }
        }
        // Inimigos não se empilham.
        for i in 0..self.enemies.len() {
            let (a, b) = self.enemies.split_at_mut(i + 1);
            let e = &mut a[i];
            for o in b {
                let d = e.pos - o.pos;
                let min = e.r + o.r;
                if d.length_squared() < min * min {
                    let push = d.normalize_or_zero() * (min - d.length()) * 0.2;
                    e.pos += push;
                    o.pos -= push;
                }
            }
        }
    }

    fn collide(&mut self) {
        // Bola contra inimigos.
        let mut hits = Vec::new();
        for b in &mut self.balls {
            let speed = b.vel.length();
            for e in &mut self.enemies {
                if e.spawn > 0.0 || e.immune > 0.0 || e.hp <= 0.0 || b.pos.distance(e.pos) > self.ball_r + e.r {
                    continue;
                }
                let n = (e.pos - b.pos).normalize_or_zero();
                if speed < HURT_SPEED {
                    e.vel += n * 60.0; // só empurra
                    continue;
                }
                let dmg = self.damage * speed / 550.0 * (self.ball_r / 22.0);
                e.hp -= dmg;
                e.immune = 0.22;
                e.flash = 0.12;
                e.vel = b.vel * if e.kind == Kind::Boss { 0.08 } else { 0.55 };
                // Alvos pesados ricocheteiam a bola.
                if e.hp > 0.0 && (e.kind == Kind::Boss || e.kind == Kind::Tank) {
                    b.vel = -n * speed * 0.6;
                } else {
                    b.vel *= 0.93;
                }
                hits.push((b.pos + n * self.ball_r, dmg, e.kind.color(), speed));
            }
        }
        for (p, dmg, color, speed) in hits {
            self.sounds.push(Sfx::Hit);
            self.burst(p, color, 7, speed * 0.3);
            self.shake = self.shake.max((speed / 200.0).min(9.0));
            self.freeze = self.freeze.max((speed / 40000.0).min(0.045));
            if dmg >= 2.5 {
                self.label(p, "POW!".to_string(), 30.0, WHITE);
            }
        }

        // Cadáveres voadores.
        for c in &mut self.corpses {
            c.pos += c.vel * DT;
            c.vel *= 0.975;
            c.life -= DT;
            if c.vel.length() > 250.0 {
                for e in &mut self.enemies {
                    if e.spawn <= 0.0 && e.immune <= 0.0 && c.pos.distance(e.pos) < c.r + e.r {
                        e.hp -= 1.0;
                        e.immune = 0.22;
                        e.flash = 0.12;
                        e.vel = c.vel * 0.6;
                        self.sounds.push(Sfx::Hit);
                    }
                }
            }
        }
        self.corpses.retain(|c| c.life > 0.0);

        // Tiros: a bola rebate de volta nos inimigos.
        let mut touched = false;
        for bullet in &mut self.bullets {
            bullet.0 += bullet.1 * DT;
            if !bullet.2 {
                if self.balls.iter().any(|b| b.pos.distance(bullet.0) < self.ball_r + 7.0) {
                    bullet.1 = -bullet.1 * 2.5;
                    bullet.2 = true;
                    self.sounds.push(Sfx::Clank);
                } else if bullet.0.distance(self.pos) < PLAYER_R + 5.0 && self.dash_time <= 0.0 {
                    touched = true;
                    bullet.0.x = -999.0;
                }
            } else {
                for e in &mut self.enemies {
                    if e.spawn <= 0.0 && bullet.0.distance(e.pos) < e.r + 7.0 {
                        e.hp -= 2.0;
                        e.flash = 0.12;
                        bullet.0.x = -999.0;
                        break;
                    }
                }
            }
        }
        self.bullets.retain(|b| b.0.x > -20.0 && b.0.x < W + 20.0 && b.0.y > -20.0 && b.0.y < H + 20.0);

        if self.enemies.iter().any(|e| e.spawn <= 0.0 && e.hp > 0.0 && e.pos.distance(self.pos) < e.r + PLAYER_R - 3.0) {
            touched = true;
        }
        if touched {
            self.hurt_player();
        }

        let mut healed = None;
        self.hearts.retain_mut(|h| {
            h.1 -= DT;
            if h.0.distance(self.pos) < PLAYER_R + 16.0 && self.hp < self.max_hp {
                healed = Some(h.0);
                return false;
            }
            h.1 > 0.0
        });
        if let Some(p) = healed {
            self.hp += 1;
            self.sounds.push(Sfx::Pick);
            self.label(p, "+VIDA".to_string(), 30.0, PINK);
        }
    }
}

/// Jogador automático, usado nos testes e na demonstração.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn bot(g: &Game) -> Input {
    let center = vec2(W / 2.0, H / 2.0);
    let around = Vec2::from_angle(g.time * 3.2);
    let nearest = g
        .enemies
        .iter()
        .min_by(|a, b| a.pos.distance(g.pos).total_cmp(&b.pos.distance(g.pos)))
        .map(|e| e.pos);
    Input {
        dir: around + (center - g.pos) / 250.0,
        aim: nearest.unwrap_or(center),
        reel: g.time % 2.0 < 0.6,
        dash: nearest.is_some_and(|p| p.distance(g.pos) < 60.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partidas_longas_sem_panico() {
        for seed in 0..8 {
            srand(seed + 1);
            let mut g = Game::new();
            for step in 0..120 * 600 {
                if !g.choices.is_empty() {
                    g.choose(step % g.choices.len());
                }
                if seed % 2 == 0 {
                    g.hp = g.max_hp; // metade dos testes é imortal, para chegar aos chefes
                }
                let input = bot(&g);
                g.update(input);
                assert!(g.pos.is_finite());
                assert!(g.balls.iter().all(|b| b.pos.is_finite()));
                if g.over {
                    break;
                }
            }
            println!("semente {seed}: onda {} pontos {} combo {} em {:.0}s fim={}", g.wave, g.score, g.best_combo, g.time, g.over);
            assert!(g.score > 0);
        }
    }

    #[test]
    fn arremesso_lanca_a_bola_na_mira() {
        let mut g = Game::new();
        let aim = g.pos + vec2(0.0, -300.0);
        for _ in 0..90 {
            g.update(Input { reel: true, aim, ..Default::default() });
        }
        g.update(Input { aim, ..Default::default() });
        assert!(g.balls[0].vel.y < -1500.0);
    }
}
