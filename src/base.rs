//! Tipos básicos e sorteio, sem depender de motor nenhum.
pub use glam::{Vec2, vec2};
use std::cell::Cell;

#[derive(Clone, Copy, Debug)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}
impl Color {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Color {
        Color { r, g, b, a }
    }
}
pub const WHITE: Color = Color::new(1.0, 1.0, 1.0, 1.0);
pub const BLACK: Color = Color::new(0.0, 0.0, 0.0, 1.0);
pub const LIGHTGRAY: Color = Color::new(0.78, 0.78, 0.78, 1.0);
pub const GRAY: Color = Color::new(0.51, 0.51, 0.51, 1.0);
pub const GOLD: Color = Color::new(1.0, 0.80, 0.0, 1.0);
pub const ORANGE: Color = Color::new(1.0, 0.63, 0.0, 1.0);
pub const PINK: Color = Color::new(1.0, 0.43, 0.76, 1.0);
pub const RED: Color = Color::new(0.90, 0.16, 0.22, 1.0);
pub const SKYBLUE: Color = Color::new(0.40, 0.75, 1.0, 1.0);

#[derive(Clone, Copy)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn contains(&self, p: Vec2) -> bool {
        p.x >= self.x && p.x <= self.x + self.w && p.y >= self.y && p.y <= self.y + self.h
    }
}

thread_local!(static SEED: Cell<u64> = const { Cell::new(0x9E37_79B9_7F4A_7C15) });

pub fn srand(seed: u64) {
    SEED.set(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) | 1);
}
fn next() -> u64 {
    let mut x = SEED.get();
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    SEED.set(x);
    x
}

pub trait Sample {
    fn sample(lo: Self, hi: Self) -> Self;
}
impl Sample for f32 {
    fn sample(lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * ((next() >> 40) as f32 / (1u64 << 24) as f32)
    }
}
impl Sample for usize {
    fn sample(lo: usize, hi: usize) -> usize {
        lo + (next() >> 16) as usize % (hi - lo)
    }
}
impl Sample for i32 {
    fn sample(lo: i32, hi: i32) -> i32 {
        lo + ((next() >> 16) % (hi - lo) as u64) as i32
    }
}
/// Sorteia em [lo, hi).
pub fn gen_range<T: Sample>(lo: T, hi: T) -> T {
    T::sample(lo, hi)
}
