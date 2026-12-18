//! `--capture PASTA`: desenha as telas sem janela, com o robô jogando. Usado para testar cada backend.
use crate::base::*;
use crate::game::{Game, H, W, bot};
use crate::gfx::Gpu;
use crate::scene::{Screen, compose};
use std::path::Path;

pub fn run(backends: wgpu::Backends, dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = backends;
    let mut gpu = pollster::block_on(Gpu::new(wgpu::Instance::new(desc), None, (W as u32, H as u32)))?;
    let mouse = vec2(W * 0.7, H * 0.4);
    let shot = |gpu: &mut Gpu, name: &str, screen: Screen, game: &Game| {
        compose(screen, game, mouse, 1234, true, 1.0, &gpu.backend);
        gpu.render();
        gpu.save_png(&dir.join(format!("{name}.png")))
    };

    srand(7);
    let mut game = Game::new();
    shot(&mut gpu, "menu", Screen::Title, &game)?;
    let play = |game: &mut Game| {
        game.hp = game.max_hp;
        let input = bot(game);
        game.update(input);
    };
    while game.choices.is_empty() {
        play(&mut game);
    }
    shot(&mut gpu, "melhorias", Screen::Playing, &game)?;
    game.choose(0);
    while game.wave < 5 || game.enemies.len() < 6 {
        if !game.choices.is_empty() {
            game.choose(0);
        }
        play(&mut game);
    }
    for _ in 0..200 {
        play(&mut game);
    }
    shot(&mut gpu, "jogo", Screen::Playing, &game)?;
    game.over = true;
    shot(&mut gpu, "fim", Screen::Playing, &game)?;
    println!("OK: backend {} desenhou 4 telas em {}", gpu.backend, dir.display());
    Ok(())
}
